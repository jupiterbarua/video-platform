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
  description = "Every resource name starts with this, e.g. vip-dev-..."
  type        = string
  default     = "vip"
}

variable "noncurrent_version_days" {
  description = "How long old versions of state files are kept."
  type        = number
  default     = 90
}

variable "github_repository" {
  description = "Repo as GitHub writes it in the OIDC token: owner@OWNER_ID/repo@REPO_ID."
  type        = string

  validation {
    condition     = can(regex("^[A-Za-z0-9_.-]+(@[0-9]+)?/[A-Za-z0-9_.-]+(@[0-9]+)?$", var.github_repository))
    error_message = "Use owner@OWNER_ID/repo@REPO_ID, or owner/repo."
  }
}

variable "services" {
  description = "One ECR repository per service."
  type        = list(string)
  default     = ["core-api", "ai-service", "question-video-generator", "interview-operator"]
}

variable "images_to_keep" {
  type    = number
  default = 50
}

variable "budget_alert_emails" {
  description = "Who gets the budget alert emails. A list, even for one address."
  type        = list(string)
}

variable "budget_limits_usd" {
  description = "Monthly budgets: the whole account, and per environment (by the Environment tag)."
  type        = map(number)
  default = {
    account = 250
    dev     = 30
    staging = 60
    prod    = 150
  }
}

variable "activate_cost_allocation_tag" {
  description = "Activate the Environment tag for billing, so budgets and Cost Explorer can split costs by environment. AWS only accepts a tag it has seen on a resource; it was activated in December 2026."
  type        = bool
  default     = true
}