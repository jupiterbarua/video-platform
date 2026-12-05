variable "name" {
  description = "Name prefix, e.g. vip-dev."
  type        = string
}

variable "cidr_block" {
  description = "VPC range, a /16 (10.10.0.0/16 dev, 10.20.0.0/16 staging, 10.30.0.0/16 prod)."
  type        = string

  validation {
    condition     = can(cidrhost(var.cidr_block, 0)) && endswith(var.cidr_block, "/16")
    error_message = "cidr_block must be a valid /16."
  }
}

variable "az_count" {
  description = "Number of availability zones: 1 for dev, 2 for staging, 3 for prod."
  type        = number
  default     = 1

  validation {
    condition     = var.az_count >= 1 && var.az_count <= 3
    error_message = "az_count must be 1, 2 or 3."
  }
}

variable "create_private_subnets" {
  description = "Create private (EKS) and data (RDS) subnets. Off for dev."
  type        = bool
  default     = false
}

variable "nat_gateway" {
  description = "One NAT gateway for the private subnets. Costs an hourly fee plus data; off for dev."
  type        = bool
  default     = false
}

variable "map_public_ip_on_launch" {
  description = "Give instances in public subnets a public IP (needed for internet access without NAT)."
  type        = bool
  default     = false
}
