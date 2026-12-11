variable "name" {
  description = "Name prefix, e.g. vip-dev."
  type        = string
}

variable "force_destroy" {
  description = "Allow destroying the bucket while it still holds videos. true for dev only."
  type        = bool
  default     = false
}

variable "expire_after_days" {
  description = "Delete objects after this many days. null keeps them forever."
  type        = number
  default     = null
}

variable "cors_allowed_origins" {
  description = "Web app origins allowed to upload from the browser, e.g. https://dev.example.com. Empty = no CORS."
  type        = list(string)
  default     = []
}