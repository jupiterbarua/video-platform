variable "region" {
  type    = string
  default = "eu-central-1"
}

variable "aws_profile" {
  description = "AWS CLI profile for laptop runs. null in CI, where the role credentials come from the workflow."
  type        = string
  default     = null
}

variable "project" {
  type    = string
  default = "video-platform"
}

variable "host_instance_type" {
  description = "Dev host size. t4g.small is enough for Docker Compose."
  type        = string
  default     = "t4g.medium"
}

variable "host_always_on" {
  description = "Keep the dev host running at night and on weekends (costs more)."
  type        = bool
  default     = false
}
variable "github_repository" {
  description = "Repo as GitHub writes it in the OIDC token: owner@OWNER_ID/repo@REPO_ID."
  type        = string
  default     = "jupiterbarua@28349947/video-platform@1466612512"
}

variable "bedrock_model_id" {
  description = "Bedrock model for question generation: the EU inference profile of Claude Haiku 4.5."
  type        = string
  default     = "eu.anthropic.claude-haiku-4-5-20251001-v1:0"
}