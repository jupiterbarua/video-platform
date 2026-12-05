# Deploy role for GitHub Actions (deploy-dev.yml).
#
# Until Argo CD runs on the dev host (Phase 4), dev is updated with Docker Compose:
# GitHub asks the host through SSM Run Command to pull the new image and restart.
# This role can do exactly that – send AWS-RunShellScript to the dev host and read
# the result – and nothing else. Only jobs in the GitHub environment `dev` may use it.

data "aws_caller_identity" "current" {}

locals {
  # Built from the account ID instead of looked up: the CI fence denies every
  # *OpenIDConnectProvider* action, reads included.
  github_oidc_provider_arn = "arn:aws:iam::${data.aws_caller_identity.current.account_id}:oidc-provider/token.actions.githubusercontent.com"
}

data "aws_iam_policy_document" "deploy_trust" {
  statement {
    effect  = "Allow"
    actions = ["sts:AssumeRoleWithWebIdentity"]

    principals {
      type        = "Federated"
      identifiers = [local.github_oidc_provider_arn]
    }

    condition {
      test     = "StringEquals"
      variable = "token.actions.githubusercontent.com:aud"
      values   = ["sts.amazonaws.com"]
    }

    condition {
      test     = "StringEquals"
      variable = "token.actions.githubusercontent.com:sub"
      values   = ["repo:${var.github_repository}:environment:${local.environment}"]
    }
  }
}

resource "aws_iam_role" "deploy" {
  name                 = "${local.name}-deploy"
  description          = "GitHub Actions: deploy services to the dev host through SSM."
  assume_role_policy   = data.aws_iam_policy_document.deploy_trust.json
  max_session_duration = 3600
}

data "aws_iam_policy_document" "deploy" {
  statement {
    sid     = "RunShellScriptOnDevHostOnly"
    effect  = "Allow"
    actions = ["ssm:SendCommand"]
    resources = [
      module.dev_host.instance_arn,
      "arn:aws:ssm:${var.region}::document/AWS-RunShellScript",
    ]
  }

  statement {
    sid    = "ReadCommandResults"
    effect = "Allow"
    actions = [
      "ssm:GetCommandInvocation",
      "ssm:ListCommandInvocations",
    ]
    resources = ["*"]
  }

  statement {
    sid       = "FindHostAndImages"
    effect    = "Allow"
    actions   = ["ec2:DescribeInstances", "ecr:DescribeImages"]
    resources = ["*"]
  }
}

resource "aws_iam_role_policy" "deploy" {
  name   = "ssm-deploy-dev-host"
  role   = aws_iam_role.deploy.id
  policy = data.aws_iam_policy_document.deploy.json
}
