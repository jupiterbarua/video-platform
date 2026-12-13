# Recruiter login (ADR 0004): one Cognito user pool per environment.
#
# - Users sign in with their e-mail address.
# - Self sign-up is off: accounts are created by core-api after it has checked an
#   invite code (invite-only, M1). The web app never creates users directly.
# - Each user carries custom:company_id, so services can read the company from the JWT.
# - The web app uses a public client (no secret) with SRP login and refresh tokens.

terraform {
  required_version = ">= 1.10.0"

  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 6.0"
    }
  }
}

resource "aws_cognito_user_pool" "recruiters" {
  name = "${var.name}-recruiters"

  username_attributes      = ["email"]
  auto_verified_attributes = ["email"]

  username_configuration {
    case_sensitive = false
  }

  admin_create_user_config {
    allow_admin_create_user_only = true
  }

  password_policy {
    minimum_length                   = 12
    require_lowercase                = true
    require_uppercase                = true
    require_numbers                  = true
    require_symbols                  = false
    temporary_password_validity_days = 3
  }

  mfa_configuration = "OPTIONAL"

  software_token_mfa_configuration {
    enabled = true
  }

  account_recovery_setting {
    recovery_mechanism {
      name     = "verified_email"
      priority = 1
    }
  }

  # Custom attributes cannot be changed or removed later, so choose carefully.
  schema {
    name                     = "company_id"
    attribute_data_type      = "String"
    mutable                  = true
    developer_only_attribute = false

    string_attribute_constraints {
      min_length = 1
      max_length = 64
    }
  }

  deletion_protection = var.deletion_protection ? "ACTIVE" : "INACTIVE"
}

resource "aws_cognito_user_pool_client" "web" {
  name         = "${var.name}-recruiter-web"
  user_pool_id = aws_cognito_user_pool.recruiters.id

  generate_secret = false # browser app: a secret could not be kept secret

  # explicit_auth_flows = [
  #   "ALLOW_USER_SRP_AUTH",
  #   "ALLOW_REFRESH_TOKEN_AUTH",
  # ]

  explicit_auth_flows = concat(
    ["ALLOW_USER_SRP_AUTH", "ALLOW_REFRESH_TOKEN_AUTH"],
    var.allow_password_auth ? ["ALLOW_USER_PASSWORD_AUTH"] : [],
  )
  
  prevent_user_existence_errors = "ENABLED"
  enable_token_revocation       = true

  access_token_validity  = 60
  id_token_validity      = 60
  refresh_token_validity = 30

  token_validity_units {
    access_token  = "minutes"
    id_token      = "minutes"
    refresh_token = "days"
  }

  read_attributes  = ["email", "email_verified", "custom:company_id"]
  write_attributes = ["email"]
}

