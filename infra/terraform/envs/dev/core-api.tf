# What core-api needs from AWS in dev:
# - its configuration as SSM parameters under /vip-dev/core-api/ (read at deploy time)
# - permission for the dev host (instance role) to read them and to create recruiters in Cognito

locals {
  core_api_config = local.switches.cognito ? {
    COGNITO_USER_POOL_ID = module.cognito[0].user_pool_id
    COGNITO_CLIENT_ID    = module.cognito[0].web_client_id
    COGNITO_ISSUER       = module.cognito[0].issuer_url
  } : {}
}

resource "aws_ssm_parameter" "core_api" {
  for_each = local.core_api_config

  name  = "/${local.name}/core-api/${each.key}"
  type  = "String" # not secret: IDs and a URL
  value = each.value
}

data "aws_iam_policy_document" "host_core_api" {
  count = local.switches.dev_host && local.switches.cognito ? 1 : 0

  statement {
    sid     = "ReadCoreApiConfig"
    effect  = "Allow"
    actions = ["ssm:GetParametersByPath", "ssm:GetParameters"]
    resources = [
      "arn:aws:ssm:${var.region}:${data.aws_caller_identity.current.account_id}:parameter/${local.name}/core-api",
      "arn:aws:ssm:${var.region}:${data.aws_caller_identity.current.account_id}:parameter/${local.name}/core-api/*",
    ]
  }

  statement {
    sid       = "ManageRecruitersInOwnPool"
    effect    = "Allow"
    actions   = ["cognito-idp:AdminCreateUser", "cognito-idp:AdminGetUser"]
    resources = [module.cognito[0].user_pool_arn]
  }
}

resource "aws_iam_role_policy" "host_core_api" {
  count = local.switches.dev_host && local.switches.cognito ? 1 : 0

  name   = "core-api"
  role   = module.dev_host[0].role_name
  policy = data.aws_iam_policy_document.host_core_api[0].json
}