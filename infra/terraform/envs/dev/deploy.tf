# Role for deploy-dev.yml: send AWS-RunShellScript to the dev host through SSM
# and read the result, nothing else. Only the GitHub environment "dev" may use it.
# Exists only while the dev host does (same switch).

data "aws_caller_identity" "current" {}

locals {
  # Built, not looked up: the CI fence denies every OIDC provider action, reads included.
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
  count = local.switches.dev_host ? 1 : 0

  name                 = "${local.name}-deploy"
  description          = "GitHub Actions: deploy services to the dev host through SSM."
  assume_role_policy   = data.aws_iam_policy_document.deploy_trust.json
  max_session_duration = 3600
}

data "aws_iam_policy_document" "deploy" {
  count = local.switches.dev_host ? 1 : 0

  statement {
    sid     = "RunShellScriptOnDevHostOnly"
    effect  = "Allow"
    actions = ["ssm:SendCommand"]
    resources = [
      module.dev_host[0].instance_arn,
      "arn:aws:ssm:${var.region}::document/AWS-RunShellScript",
    ]
  }

  statement {
    sid       = "ReadCommandResults"
    effect    = "Allow"
    actions   = ["ssm:GetCommandInvocation", "ssm:ListCommandInvocations"]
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
  count = local.switches.dev_host ? 1 : 0

  name   = "ssm-deploy-dev-host"
  role   = aws_iam_role.deploy[0].id
  policy = data.aws_iam_policy_document.deploy[0].json
}