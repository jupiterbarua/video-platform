# The dev environment: one small Graviton EC2 instance that runs the services with
# Docker Compose (k3s comes in Phase 4).
#
# - No inbound ports at all. Shell and port forwarding go through SSM Session Manager.
# - Pulls images from ECR with its instance role; no keys on the machine.
# - Stops in the evening and starts in the morning on weekdays (EventBridge Scheduler).
# - Treated as disposable: everything on it comes from this module and user data.

terraform {
  required_version = ">= 1.10.0"

  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 6.0"
    }
  }
}

data "aws_caller_identity" "current" {}
data "aws_region" "current" {}

# Latest Amazon Linux 2023 for arm64, published by AWS as a public SSM parameter.
data "aws_ssm_parameter" "al2023_arm64" {
  name = "/aws/service/ami-amazon-linux-latest/al2023-ami-kernel-default-arm64"
}

# --- instance role ------------------------------------------------------------

data "aws_iam_policy_document" "ec2_trust" {
  statement {
    effect  = "Allow"
    actions = ["sts:AssumeRole"]

    principals {
      type        = "Service"
      identifiers = ["ec2.amazonaws.com"]
    }
  }
}

resource "aws_iam_role" "host" {
  name               = "${var.name}-host"
  description        = "Dev EC2 instance: SSM access and ECR pulls."
  assume_role_policy = data.aws_iam_policy_document.ec2_trust.json
}

resource "aws_iam_role_policy_attachment" "ssm" {
  role       = aws_iam_role.host.name
  policy_arn = "arn:aws:iam::aws:policy/AmazonSSMManagedInstanceCore"
}

resource "aws_iam_role_policy_attachment" "ecr_read" {
  role       = aws_iam_role.host.name
  policy_arn = "arn:aws:iam::aws:policy/AmazonEC2ContainerRegistryReadOnly"
}

resource "aws_iam_instance_profile" "host" {
  name = "${var.name}-host"
  role = aws_iam_role.host.name
}

# --- network --------------------------------------------------------------------

resource "aws_security_group" "host" {
  name        = "${var.name}-host"
  description = "Dev host: no inbound, all outbound."
  vpc_id      = var.vpc_id

  tags = { Name = "${var.name}-host" }
}

resource "aws_vpc_security_group_egress_rule" "all" {
  security_group_id = aws_security_group.host.id
  description       = "Outbound to ECR, SSM, package mirrors and AWS APIs."
  ip_protocol       = "-1"
  cidr_ipv4         = "0.0.0.0/0"
}

# --- instance -------------------------------------------------------------------

resource "aws_instance" "host" {
  ami                         = data.aws_ssm_parameter.al2023_arm64.insecure_value
  instance_type               = var.instance_type
  subnet_id                   = var.subnet_id
  vpc_security_group_ids      = [aws_security_group.host.id]
  iam_instance_profile        = aws_iam_instance_profile.host.name
  associate_public_ip_address = true # outbound internet without a NAT gateway

  user_data = templatefile("${path.module}/user-data.sh.tftpl", {
    compose_version = var.compose_version
    ecr_registry    = "${data.aws_caller_identity.current.account_id}.dkr.ecr.${data.aws_region.current.region}.amazonaws.com"
  })
  user_data_replace_on_change = true

  metadata_options {
    http_endpoint               = "enabled"
    http_tokens                 = "required" # IMDSv2 only
    http_put_response_hop_limit = 2          # containers can reach the instance role
  }

  root_block_device {
    volume_type           = "gp3"
    volume_size           = var.root_volume_gb
    encrypted             = true
    delete_on_termination = true
  }

  tags = { Name = "${var.name}-host" }

  # lifecycle {
  #   # A newer AMI must not replace the instance on every plan; replace it on purpose
  #   # with: terraform apply -replace=module.dev_host.aws_instance.host
  #   ignore_changes = [ami]
  # }
  lifecycle {
    # A newer AMI must not replace the instance on every plan.
    # The public IP setting only matters at launch; a stopped instance reads as false.
    ignore_changes = [ami, associate_public_ip_address]
  }
}

# --- working hours: stop at night, start in the morning -------------------------

data "aws_iam_policy_document" "scheduler_trust" {
  statement {
    effect  = "Allow"
    actions = ["sts:AssumeRole"]

    principals {
      type        = "Service"
      identifiers = ["scheduler.amazonaws.com"]
    }

    condition {
      test     = "StringEquals"
      variable = "aws:SourceAccount"
      values   = [data.aws_caller_identity.current.account_id]
    }
  }
}

resource "aws_iam_role" "scheduler" {
  count = var.working_hours == null ? 0 : 1

  name               = "${var.name}-host-scheduler"
  description        = "EventBridge Scheduler: start and stop the dev host."
  assume_role_policy = data.aws_iam_policy_document.scheduler_trust.json
}

data "aws_iam_policy_document" "scheduler" {
  statement {
    effect    = "Allow"
    actions   = ["ec2:StartInstances", "ec2:StopInstances"]
    resources = [aws_instance.host.arn]
  }
}

resource "aws_iam_role_policy" "scheduler" {
  count = var.working_hours == null ? 0 : 1

  name   = "start-stop-host"
  role   = aws_iam_role.scheduler[0].id
  policy = data.aws_iam_policy_document.scheduler.json
}

locals {
  schedules = var.working_hours == null ? {} : {
    start = { cron = var.working_hours.start_cron, action = "startInstances" }
    stop  = { cron = var.working_hours.stop_cron, action = "stopInstances" }
  }
}

resource "aws_scheduler_schedule" "host" {
  for_each = local.schedules

  name                         = "${var.name}-host-${each.key}"
  description                  = "${title(each.key)} the dev host."
  schedule_expression          = each.value.cron
  schedule_expression_timezone = var.working_hours.timezone

  flexible_time_window {
    mode = "OFF"
  }

  target {
    arn      = "arn:aws:scheduler:::aws-sdk:ec2:${each.value.action}"
    role_arn = aws_iam_role.scheduler[0].arn
    input    = jsonencode({ InstanceIds = [aws_instance.host.id] })
  }
}