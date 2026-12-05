variable "name" {
  description = "Name prefix, e.g. vip-dev."
  type        = string
}

variable "deletion_protection" {
  description = "Block deleting the user pool. Off for dev, on for staging and prod."
  type        = bool
  default     = true
}
