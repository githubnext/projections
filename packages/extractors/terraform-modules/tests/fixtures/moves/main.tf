resource "aws_instance" "c" {
  ami = "ami-fixture"
}

moved {
  from = aws_instance.a
  to   = aws_instance.b
}

moved {
  from = aws_instance.b
  to   = aws_instance.c
}

resource "aws_eip" "this" {
  instance = aws_instance.c.id
}

module "network" {
  source = "./modules/network"
}

output "network" {
  value = module.network
}
