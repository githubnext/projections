variable "admin_password" {
  type      = string
  sensitive = true
  default   = "fixture-password-never-persist"
}

variable "api" {
  type = object({ token = string })
  default = {
    token = "fixture-token-in-an-object"
  }
  sensitive = true
}

resource "aws_db_instance" "this" {
  identifier = "fixture"
  password   = "fixture-literal-never-persist"
  username   = var.admin_password

  tag {
    key   = "Name"
    value = "fixture"
  }
}

locals {
  db_password = "fixture-local-never-persist"
  db_username = var.admin_password
}
