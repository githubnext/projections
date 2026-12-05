output "log_group_arn" {
  description = "The log group flow logs are written to"
  value       = aws_cloudwatch_log_group.this.arn
}
