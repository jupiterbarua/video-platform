variable "region" {
  type    = string
  default = "eu-central-1"
}

variable "aws_profile" {
  description = "AWS CLI profile of your IAM user."
  type        = string
  default     = "vip"
}

variable "project" {
  type    = string
  default = "video-platform"
}

variable "name_prefix" {
  type    = string
  default = "vip"
}

variable "github_repository" {
  description = "Repo as GitHub writes it in the OIDC token: owner@OWNER_ID/repo@REPO_ID."
  type        = string

  validation {
    condition     = can(regex("^[A-Za-z0-9_.-]+(@[0-9]+)?/[A-Za-z0-9_.-]+(@[0-9]+)?$", var.github_repository))
    error_message = "Use owner@OWNER_ID/repo@REPO_ID, or owner/repo."
  }
}