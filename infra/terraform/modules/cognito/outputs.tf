output "user_pool_id" {
  value = aws_cognito_user_pool.recruiters.id
}

output "user_pool_arn" {
  value = aws_cognito_user_pool.recruiters.arn
}

output "issuer_url" {
  description = "JWT issuer; services verify tokens against <issuer_url>/.well-known/jwks.json."
  value       = "https://${aws_cognito_user_pool.recruiters.endpoint}"
}

output "web_client_id" {
  value = aws_cognito_user_pool_client.web.id
}
