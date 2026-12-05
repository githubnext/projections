output "vpc_id" {
  description = "The VPC's ID"
  value       = aws_vpc.this.id
}

output "public_subnets" {
  description = "Public subnet IDs"
  value       = aws_subnet.public[*].id
}

output "private_subnets" {
  description = "Private subnet IDs"
  value       = aws_subnet.private[*].id
}

output "natgw_ids" {
  description = "NAT gateway IDs, one per availability zone when one_nat_gateway_per_az is set"
  value       = aws_nat_gateway.this[*].id
}
