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
  default     = "t4g.small"
}

variable "host_always_on" {
  description = "Keep the dev host running at night and on weekends (costs more)."
  type        = bool
  default     = false
}