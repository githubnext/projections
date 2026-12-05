variable "name" {
  description = "Name given to every resource"
  type        = string
}

variable "cidr" {
  description = "The VPC's IPv4 CIDR block"
  type        = string
  default     = "10.0.0.0/16"
}

variable "azs" {
  description = "Availability zones for the subnets"
  type        = list(string)
}

variable "private_subnets" {
  description = "Private subnet CIDR blocks, one per availability zone"
  type        = list(string)
  default     = []
}

variable "public_subnets" {
  description = "Public subnet CIDR blocks, one per availability zone"
  type        = list(string)
  default     = []
}

variable "enable_nat_gateway" {
  description = "Route private subnets to the internet through one NAT gateway"
  type        = bool
  default     = false
}

variable "one_nat_gateway_per_az" {
  description = "Create one NAT gateway in each availability zone instead of a single one"
  type        = bool
  default     = false
}

variable "tags" {
  description = "Tags added to every resource"
  type        = map(string)
  default     = {}
}
