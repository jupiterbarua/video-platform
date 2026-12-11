variable "name" {
  description = "Name prefix, e.g. vip-dev."
  type        = string
}

variable "vpc_id" {
  type = string
}

variable "subnet_ids" {
  description = "Data subnets in at least two availability zones."
  type        = list(string)

  validation {
    condition     = length(var.subnet_ids) >= 2
    error_message = "RDS needs subnets in at least two availability zones."
  }
}

variable "allowed_security_groups" {
  description = "Security groups that may connect on 5432, keyed by a fixed name, e.g. { dev_host = sg-... }."
  type        = map(string)
  default     = {}
}

variable "engine_version" {
  description = "PostgreSQL major version; AWS picks the newest minor version."
  type        = string
  default     = "17"
}

variable "instance_class" {
  description = "db.t4g.micro for dev; larger for staging and prod."
  type        = string
  default     = "db.t4g.micro"
}

variable "allocated_storage_gb" {
  type    = number
  default = 20
}

variable "db_name" {
  type    = string
  default = "video_platform"
}

variable "master_username" {
  type    = string
  default = "vip_admin"
}

variable "multi_az" {
  description = "Standby in a second AZ. Off for dev (doubles the cost)."
  type        = bool
  default     = false
}

variable "backup_retention_days" {
  description = "0 turns automated backups off (dev); 7 or more for staging and prod."
  type        = number
  default     = 7
}

variable "skip_final_snapshot" {
  description = "Delete without a final snapshot. true for dev only."
  type        = bool
  default     = false
}

variable "deletion_protection" {
  description = "Block deleting the database. Off for dev, on for staging and prod."
  type        = bool
  default     = true
}

variable "apply_immediately" {
  description = "Apply changes now instead of in the next maintenance window."
  type        = bool
  default     = false
}