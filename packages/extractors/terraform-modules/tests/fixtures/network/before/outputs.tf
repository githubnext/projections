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

output "nat_public_ips" {
  description = "The NAT gateway's public IP addresses"
  value       = aws_eip.nat[*].public_ip
}
