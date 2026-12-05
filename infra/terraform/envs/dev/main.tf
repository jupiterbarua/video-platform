# Dev environment (ADR 0009): everything named vip-dev-*, tagged Environment = dev,
# own VPC 10.10.0.0/16, own state file. One small EC2 instance runs the services with
# Docker Compose; PostgreSQL runs as a container there (no RDS in dev).

locals {
  environment = "dev"
  name        = "vip-${local.environment}"
}

module "network" {
  source = "../../modules/network"

  name                    = local.name
  cidr_block              = "10.10.0.0/16"
  az_count                = 1
  create_private_subnets  = false # no EKS or RDS in dev
  nat_gateway             = false # saves the NAT hourly fee
  map_public_ip_on_launch = false # the dev host asks for its own public IP
}

module "dev_host" {
  source = "../../modules/dev-host"

  name          = local.name
  vpc_id        = module.network.vpc_id
  subnet_id     = module.network.public_subnet_ids[0]
  instance_type = var.host_instance_type

  # Weekdays 08:00–20:00 Berlin time, unless host_always_on is set.
  working_hours = var.host_always_on ? null : {
    timezone   = "Europe/Berlin"
    start_cron = "cron(0 8 ? * MON-FRI *)"
    stop_cron  = "cron(0 20 * * ? *)"
  }
}

module "cognito" {
  source = "../../modules/cognito"

  name                = local.name
  deletion_protection = false # dev data is disposable
}
