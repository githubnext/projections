provider "aws" {
  region = local.region
}

locals {
  region = "eu-west-1"
  azs    = ["eu-west-1a", "eu-west-1b"]
}

module "vpc" {
  source = "../../"

  name            = "complete"
  azs             = local.azs
  public_subnets  = ["10.0.0.0/24", "10.0.1.0/24"]
  private_subnets = ["10.0.10.0/24", "10.0.11.0/24"]

  enable_nat_gateway     = true
  one_nat_gateway_per_az = true
}

module "flow_log" {
  source = "../../modules/flow-log"

  vpc_id            = module.vpc.vpc_id
  retention_in_days = 30
}

module "endpoints" {
  source  = "terraform-aws-modules/vpc/aws//modules/vpc-endpoints"
  version = "~> 5.0"

  vpc_id = module.vpc.vpc_id
}

output "vpc_id" {
  value = module.vpc.vpc_id
}
