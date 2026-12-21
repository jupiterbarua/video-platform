# On/off switches for the dev environment.
#
# To create or delete a resource, change its value here in a pull request.
# The plan comment shows exactly what will be created or destroyed; merging applies it.
# The network is always on (it is free). To delete everything at once, run the
# terraform-dev-destroy workflow in GitHub Actions.
locals {
  switches = {
    dev_host     = false  # EC2 t4g.medium: ~0.04 USD/hour while running; stops 20:00, starts 08:00 Mon–Fri
    rds          = false # RDS PostgreSQL db.t4g.micro: ~0.02 USD/hour + storage, runs 24/7 while on
    cognito      = true  # recruiter login: free at this size
    media_bucket = false # S3 bucket for videos: cents at test size
  }
}