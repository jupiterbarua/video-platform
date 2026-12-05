# One VPC per environment (ADR 0009: ranges 10.10/16 dev, 10.20/16 staging, 10.30/16 prod).
#
# Subnets per availability zone:
#   public  /24  – load balancer, NAT gateway, or the dev EC2 instance
#   private /20  – EKS nodes and pods (VPC CNI gives every pod a VPC address)
#   data    /24  – RDS
# Dev uses one AZ and only the public subnet, without a NAT gateway.

terraform {
  required_version = ">= 1.10.0"

  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 6.0"
    }
  }
}

data "aws_region" "current" {}

data "aws_availability_zones" "available" {
  state = "available"
}

locals {
  azs = slice(data.aws_availability_zones.available.names, 0, var.az_count)

  # 10.x.0.0/16 → public 10.x.0-2.0/24, private 10.x.16/32/48.0/20, data 10.x.64-66.0/24
  public_cidrs  = [for i, _ in local.azs : cidrsubnet(var.cidr_block, 8, i)]
  private_cidrs = [for i, _ in local.azs : cidrsubnet(var.cidr_block, 4, i + 1)]
  data_cidrs    = [for i, _ in local.azs : cidrsubnet(var.cidr_block, 8, 64 + i)]
}

resource "aws_vpc" "this" {
  cidr_block           = var.cidr_block
  enable_dns_support   = true
  enable_dns_hostnames = true

  tags = { Name = "${var.name}-vpc" }
}

resource "aws_internet_gateway" "this" {
  vpc_id = aws_vpc.this.id

  tags = { Name = "${var.name}-igw" }
}

# --- public ---------------------------------------------------------------

resource "aws_subnet" "public" {
  for_each = { for i, az in local.azs : az => local.public_cidrs[i] }

  vpc_id                  = aws_vpc.this.id
  availability_zone       = each.key
  cidr_block              = each.value
  map_public_ip_on_launch = var.map_public_ip_on_launch

  tags = { Name = "${var.name}-public-${each.key}", Tier = "public" }
}

resource "aws_route_table" "public" {
  vpc_id = aws_vpc.this.id

  route {
    cidr_block = "0.0.0.0/0"
    gateway_id = aws_internet_gateway.this.id
  }

  tags = { Name = "${var.name}-public" }
}

resource "aws_route_table_association" "public" {
  for_each = aws_subnet.public

  subnet_id      = each.value.id
  route_table_id = aws_route_table.public.id
}

# --- private and data (staging, prod) -------------------------------------

resource "aws_subnet" "private" {
  for_each = var.create_private_subnets ? { for i, az in local.azs : az => local.private_cidrs[i] } : {}

  vpc_id            = aws_vpc.this.id
  availability_zone = each.key
  cidr_block        = each.value

  tags = { Name = "${var.name}-private-${each.key}", Tier = "private" }
}

resource "aws_subnet" "data" {
  for_each = var.create_private_subnets ? { for i, az in local.azs : az => local.data_cidrs[i] } : {}

  vpc_id            = aws_vpc.this.id
  availability_zone = each.key
  cidr_block        = each.value

  tags = { Name = "${var.name}-data-${each.key}", Tier = "data" }
}

resource "aws_eip" "nat" {
  count = var.create_private_subnets && var.nat_gateway ? 1 : 0

  domain = "vpc"
  tags   = { Name = "${var.name}-nat" }
}

resource "aws_nat_gateway" "this" {
  count = var.create_private_subnets && var.nat_gateway ? 1 : 0

  allocation_id = aws_eip.nat[0].id
  subnet_id     = aws_subnet.public[local.azs[0]].id

  tags       = { Name = "${var.name}-nat" }
  depends_on = [aws_internet_gateway.this]
}

resource "aws_route_table" "private" {
  count = var.create_private_subnets ? 1 : 0

  vpc_id = aws_vpc.this.id
  tags   = { Name = "${var.name}-private" }
}

resource "aws_route" "private_nat" {
  count = var.create_private_subnets && var.nat_gateway ? 1 : 0

  route_table_id         = aws_route_table.private[0].id
  destination_cidr_block = "0.0.0.0/0"
  nat_gateway_id         = aws_nat_gateway.this[0].id
}

resource "aws_route_table_association" "private" {
  for_each = merge(aws_subnet.private, { for az, s in aws_subnet.data : "data-${az}" => s })

  subnet_id      = each.value.id
  route_table_id = aws_route_table.private[0].id
}

# --- S3 gateway endpoint ----------------------------------------------------
# Free. Keeps S3 traffic (videos) inside AWS and off any NAT gateway.

resource "aws_vpc_endpoint" "s3" {
  vpc_id            = aws_vpc.this.id
  service_name      = "com.amazonaws.${data.aws_region.current.region}.s3"
  vpc_endpoint_type = "Gateway"
  route_table_ids   = concat([aws_route_table.public.id], aws_route_table.private[*].id)

  tags = { Name = "${var.name}-s3" }
}
