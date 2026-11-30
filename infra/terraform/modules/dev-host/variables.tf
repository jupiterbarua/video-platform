variable "name" {
  description = "Name prefix, e.g. vip-dev."
  type        = string
}

variable "vpc_id" {
  type = string
}

variable "subnet_id" {
  description = "A public subnet (the host reaches the internet through its public IP)."
  type        = string
}

variable "instance_type" {
  description = "Graviton instance type. t4g.small (2 GiB) is enough for Docker Compose; use t4g.large for k3s (Phase 4)."
  type        = string
  default     = "t4g.small"

  validation {
    condition     = can(regex("^[a-z0-9]+g[a-z]*\\.", var.instance_type))
    error_message = "Use a Graviton (arm64) type such as t4g.small: images are built for arm64."
  }
}

variable "root_volume_gb" {
  type    = number
  default = 30
}

variable "compose_version" {
  description = "Docker Compose plugin release installed on first boot."
  type        = string
  default     = "v5.8.1"
}

variable "working_hours" {
  description = "Start and stop times (EventBridge Scheduler cron). null = always on."
  type = object({
    timezone   = string
    start_cron = string
    stop_cron  = string
  })
  default = {
    timezone   = "Europe/Berlin"
    start_cron = "cron(0 8 ? * MON-FRI *)"
    stop_cron  = "cron(0 20 * * ? *)"
  }
}
