variable "name" {
  description = "Name prefix, e.g. vip-dev."
  type        = string
}

variable "deletion_protection" {
  description = "Block deleting the user pool. Off for dev, on for staging and prod."
  type        = bool
  default     = true
}

variable "allow_password_auth" {
  description = "Allow USER_PASSWORD_AUTH, so logins can be tested with the AWS CLI. Dev only; browsers use SRP."
  type        = bool
  default     = false
}