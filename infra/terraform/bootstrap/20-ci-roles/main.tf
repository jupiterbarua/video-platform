# Looked up instead of typed in: the account ID, and the GitHub OIDC provider
# that already exists in the account (stack 10-foundation reads it the same way).
data "aws_caller_identity" "current" {}

data "aws_iam_openid_connect_provider" "github" {
  url = "https://token.actions.githubusercontent.com"
}

locals {
  repo         = var.github_repository
  state_bucket = "${var.name_prefix}-tfstate-${data.aws_caller_identity.current.account_id}"

  # Plan runs on every pull request and on main.
  plan_subjects = [
    "repo:${local.repo}:pull_request",
    "repo:${local.repo}:ref:refs/heads/main",
  ]

  # Apply runs only inside the GitHub Environment of the same name.
  # Key = environment name in AWS resource names; value = GitHub Environment name.
  environments = {
    dev     = "dev"
    staging = "staging"
    prod    = "production"
  }
}

# The same module three times: one plan role and one apply role per environment.
module "roles" {
  source   = "../../modules/github-terraform-roles"
  for_each = local.environments

  environment       = each.key
  name_prefix       = var.name_prefix
  state_bucket      = local.state_bucket
  oidc_provider_arn = data.aws_iam_openid_connect_provider.github.arn
  plan_subjects     = local.plan_subjects
  apply_subjects    = ["repo:${local.repo}:environment:${each.value}"]
}