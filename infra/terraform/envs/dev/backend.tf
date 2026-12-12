terraform {
  backend "s3" {
    key = "envs/dev/terraform.tfstate"
  }
}
