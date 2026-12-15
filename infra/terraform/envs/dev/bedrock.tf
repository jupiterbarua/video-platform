# Question generation with Amazon Bedrock:
# - the model ID as configuration for core-api (read at deploy time like the Cognito values)
# - permission for the dev host to call exactly this model, nothing else in Bedrock

locals {
  # "eu.anthropic.claude-…" is an inference profile; the model behind it is "anthropic.claude-…".
  bedrock_foundation_model = trimprefix(var.bedrock_model_id, "eu.")
}

resource "aws_ssm_parameter" "bedrock_model_id" {
  name  = "/${local.name}/core-api/BEDROCK_MODEL_ID"
  type  = "String"
  value = var.bedrock_model_id
}

data "aws_iam_policy_document" "host_bedrock" {
  count = local.switches.dev_host ? 1 : 0

  statement {
    sid     = "InvokeQuestionModel"
    effect  = "Allow"
    actions = ["bedrock:InvokeModel"] # also covers the Converse API
    resources = [
      # the EU inference profile we call …
      "arn:aws:bedrock:${var.region}:${data.aws_caller_identity.current.account_id}:inference-profile/${var.bedrock_model_id}",
      # … and the model in every EU region the profile may route the request to
      "arn:aws:bedrock:eu-*::foundation-model/${local.bedrock_foundation_model}",
    ]
  }
}

resource "aws_iam_role_policy" "host_bedrock" {
  count = local.switches.dev_host ? 1 : 0

  name   = "bedrock"
  role   = module.dev_host[0].role_name
  policy = data.aws_iam_policy_document.host_bedrock[0].json
}