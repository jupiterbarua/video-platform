output "vpc_id" {
  value = module.network.vpc_id
}

output "dev_host_instance_id" {
  description = "Shell on the host: aws ssm start-session --target <id> --profile vip"
  value       = module.dev_host.instance_id
}

output "deploy_role_arn" {
  description = "Used by .github/workflows/deploy-dev.yml."
  value       = aws_iam_role.deploy.arn
}

output "cognito_user_pool_id" {
  value = module.cognito.user_pool_id
}

output "cognito_issuer_url" {
  value = module.cognito.issuer_url
}

output "cognito_web_client_id" {
  value = module.cognito.web_client_id
}
