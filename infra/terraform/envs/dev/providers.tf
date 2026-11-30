# CI: credentials from the github-terraform-plan-dev / -apply-dev role (aws_profile = null).
# Laptop: set aws_profile = "vip" in terraform.tfvars, or export AWS_PROFILE=vip.
provider "aws" {
  region  = var.region
  profile = var.aws_profile

  default_tags {
    tags = {
      Project     = var.project
      Environment = local.environment
      ManagedBy   = "terraform"
      Stack       = "envs/dev"
    }
  }
}
