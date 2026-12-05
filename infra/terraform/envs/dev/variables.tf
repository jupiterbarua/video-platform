variable "region" {
  type    = string
  default = "eu-central-1"
}

variable "aws_profile" {
  description = "AWS CLI profile for laptop runs. null in CI, where the role credentials come from the environment."
  type        = string
  default     = null
}

variable "project" {
  type    = string
  default = "video-platform"
}

variable "github_repository" {
  description = "The app repository in GitHub's immutable OIDC subject format (owner@OWNER_ID/repo@REPO_ID)."
  type        = string
  default     = "jupiterbarua@28349947/video-platform@1466612512"
}

variable "host_instance_type" {
  description = "Dev host size. t4g.small for Docker Compose; t4g.large once k3s runs on it (Phase 4)."
  type        = string
  default     = "t4g.small"
}

variable "host_always_on" {
  description = "Keep the dev host running at night and on weekends (costs more)."
  type        = bool
  default     = false
}
