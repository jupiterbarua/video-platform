# State: s3://vip-tfstate-645314607648/envs/dev/terraform.tfstate
# The github-terraform-*-dev roles may only touch envs/dev/* in the bucket.
#
# Laptop: terraform init -backend-config=../../bootstrap/backend.hcl
# CI:     bucket, region and locking are passed with -backend-config flags.
terraform {
  backend "s3" {
    key = "envs/dev/terraform.tfstate"
  }
}
