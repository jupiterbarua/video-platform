output "instance_id" {
  description = "Use with: aws ssm start-session --target <instance_id>"
  value       = aws_instance.host.id
}

output "instance_arn" {
  value = aws_instance.host.arn
}

output "role_name" {
  description = "Instance role; services on the host get AWS access through it."
  value       = aws_iam_role.host.name
}

output "security_group_id" {
  value = aws_security_group.host.id
}
