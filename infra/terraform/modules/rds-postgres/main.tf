# Managed PostgreSQL (RDS) in the private data subnets.
#
# - Not reachable from the internet; only the security groups passed in
#   allowed_security_groups may connect on port 5432.
# - The master password is created and kept by RDS in Secrets Manager
#   (manage_master_user_password), so it never appears in Terraform code or state.
# - Dev: single AZ, no backups, no final snapshot, so it can be destroyed quickly.

terraform {
  required_version = ">= 1.10.0"

  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 6.0"
    }
  }
}

# RDS needs subnets in at least two availability zones, even for a single-AZ database.
resource "aws_db_subnet_group" "this" {
  name        = "${var.name}-postgres"
  description = "Data subnets for ${var.name}-postgres."
  subnet_ids  = var.subnet_ids

  tags = { Name = "${var.name}-postgres" }
}

resource "aws_security_group" "db" {
  name        = "${var.name}-postgres"
  description = "PostgreSQL: inbound 5432 only from the allowed security groups."
  vpc_id      = var.vpc_id

  tags = { Name = "${var.name}-postgres" }
}

# One rule per allowed security group. The map keys (e.g. "dev_host") are known
# when planning, even if the security group IDs are only known after apply.
resource "aws_vpc_security_group_ingress_rule" "postgres" {
  for_each = var.allowed_security_groups

  security_group_id            = aws_security_group.db.id
  description                  = "PostgreSQL from ${each.key}"
  referenced_security_group_id = each.value
  ip_protocol                  = "tcp"
  from_port                    = 5432
  to_port                      = 5432
}

resource "aws_db_instance" "this" {
  identifier     = "${var.name}-postgres"
  engine         = "postgres"
  engine_version = var.engine_version
  instance_class = var.instance_class

  allocated_storage = var.allocated_storage_gb
  storage_type      = "gp3"
  storage_encrypted = true

  db_name                     = var.db_name
  username                    = var.master_username
  manage_master_user_password = true

  db_subnet_group_name   = aws_db_subnet_group.this.name
  vpc_security_group_ids = [aws_security_group.db.id]
  publicly_accessible    = false
  multi_az               = var.multi_az

  backup_retention_period   = var.backup_retention_days
  skip_final_snapshot       = var.skip_final_snapshot
  final_snapshot_identifier = var.skip_final_snapshot ? null : "${var.name}-postgres-final"
  deletion_protection       = var.deletion_protection
  copy_tags_to_snapshot     = true

  auto_minor_version_upgrade   = true
  apply_immediately            = var.apply_immediately
  performance_insights_enabled = false

  tags = { Name = "${var.name}-postgres" }
}