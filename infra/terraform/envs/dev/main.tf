# Dev environment: everything named vip-dev-*, tagged Environment = dev,
# own VPC 10.10.0.0/16, own state file (envs/dev/terraform.tfstate).
# Which resources exist is decided in switches.tf.

locals {
  environment = "dev"
  name        = "vip-${local.environment}"
}
 
# Always on (free): VPC, public subnets, and private + data subnets in two AZs.
# RDS needs data subnets in two AZs. No NAT gateway, so private subnets have no
# internet access, which is fine for a database.
module "network" {
  source = "../../modules/network"

  name                    = local.name
  cidr_block              = "10.10.0.0/16"
  az_count                = 2
  create_private_subnets  = true
  nat_gateway             = false # saves the NAT gateway's hourly fee
  map_public_ip_on_launch = false # the dev host asks for its own public IP
}

module "dev_host" {
  source = "../../modules/dev-host"
  count  = local.switches.dev_host ? 1 : 0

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

module "rds" {
  source = "../../modules/rds-postgres"
  count  = local.switches.rds ? 1 : 0

  name       = local.name
  vpc_id     = module.network.vpc_id
  subnet_ids = module.network.data_subnet_ids

  # Only the dev host may connect (when it exists).
  allowed_security_groups = local.switches.dev_host ? { dev_host = module.dev_host[0].security_group_id } : {}

  # Dev: quick to create and to delete, nothing to keep.
  backup_retention_days = 0
  skip_final_snapshot   = true
  deletion_protection   = false
  apply_immediately     = true
}

module "cognito" {
  source              = "../../modules/cognito"
  count               = local.switches.cognito ? 1 : 0
  allow_password_auth = true # dev: test logins with the AWS CLI
  name                = local.name
  deletion_protection = false # dev data is disposable
}

module "media_bucket" {
  source = "../../modules/media-bucket"
  count  = local.switches.media_bucket ? 1 : 0

  name              = local.name
  force_destroy     = true # dev: delete even with test videos inside
  expire_after_days = 14
}