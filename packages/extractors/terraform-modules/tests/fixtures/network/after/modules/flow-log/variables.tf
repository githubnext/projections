variable "vpc_id" {
  description = "The VPC whose traffic is logged"
  type        = string
}

variable "traffic_type" {
  description = "ACCEPT, REJECT or ALL"
  type        = string
  default     = "ALL"

  validation {
    condition     = contains(["ACCEPT", "REJECT", "ALL"], var.traffic_type)
    error_message = "traffic_type must be ACCEPT, REJECT or ALL."
  }
}

variable "retention_in_days" {
  description = "Days to keep flow log events"
  type        = number
  default     = 90
}

variable "tags" {
  description = "Tags added to every resource"
  type        = map(string)
  default     = {}
}
