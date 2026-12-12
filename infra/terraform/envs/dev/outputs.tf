# Resources that are switched off show null.

output "vpc_id" {
  value = module.network.vpc_id
}

output "dev_host_instance_id" {
  description = "Shell on the host: aws ssm start-session --target <id> --profile vip"
  value       = one(module.dev_host[*].instance_id)
}

output "rds_address" {
  value = one(module.rds[*].address)
}

output "rds_master_user_secret_arn" {
  description = "Read the password: aws secretsmanager get-secret-value --secret-id <arn> --profile vip"
  value       = one(module.rds[*].master_user_secret_arn)
}

output "cognito_user_pool_id" {
  value = one(module.cognito[*].user_pool_id)
}

output "cognito_web_client_id" {
  value = one(module.cognito[*].web_client_id)
}

output "media_bucket_name" {
  value = one(module.media_bucket[*].bucket_name)
}