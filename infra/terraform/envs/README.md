# Environments

One folder per environment. Each is a small stack that uses the modules in
`../modules` with its own settings, its own state file and its own CI roles.

| Folder | State key | CI roles | Status |
| --- | --- | --- | --- |
| `dev/` | `envs/dev/terraform.tfstate` | `github-terraform-plan-dev`, `github-terraform-apply-dev` | Sprint 2 |
| `staging/` | `envs/staging/terraform.tfstate` | `…-plan-staging`, `…-apply-staging` | Sprint 3 |
| `prod/` | `envs/prod/terraform.tfstate` | `…-plan-prod`, `…-apply-prod` (approval) | Sprint 4 |

Rule (ADR 0009): every resource name starts with `vip-<env>-`, and every resource is
tagged `Environment = <env>`. The CI roles are fenced by these names.

## How changes are applied

1. Open a pull request that changes `envs/dev` or a module.
2. `terraform-dev.yml` runs `terraform plan` with the read-only role and posts the plan
   as a comment on the pull request.
3. Review the plan, merge.
4. `terraform-dev.yml` runs `terraform apply` with `github-terraform-apply-dev` in the
   GitHub environment `dev`.

## Running from the laptop (only when needed)

```bash
cd infra/terraform/envs/dev
cp terraform.tfvars.example terraform.tfvars        # aws_profile = "vip"
terraform init -backend-config=../../bootstrap/backend.hcl
terraform plan
```

Prefer applying through CI, so the state history matches the pull requests.

## dev

| Resource | Name | Notes |
| --- | --- | --- |
| VPC | `vip-dev-vpc` | 10.10.0.0/16, 1 AZ, one public subnet, no NAT gateway, S3 gateway endpoint |
| EC2 instance | `vip-dev-host` | t4g.small, Amazon Linux 2023 arm64, Docker + Compose, 30 GB gp3 encrypted, IMDSv2 only, **no inbound ports** |
| Instance role | `vip-dev-host` | SSM Session Manager + ECR read-only |
| Schedules | `vip-dev-host-start`, `vip-dev-host-stop` | Start 08:00 Mon–Fri, stop 20:00 daily (Europe/Berlin) |
| Cognito user pool | `vip-dev-recruiters` | E-mail login, admin-created users only (invite-only), optional TOTP MFA, `custom:company_id` |
| Cognito app client | `vip-dev-recruiter-web` | Public client for the web app: SRP login + refresh tokens |
| IAM role | `vip-dev-deploy` | GitHub `deploy-dev.yml` (environment `dev` only): SSM Run Command on the dev host, nothing else. See `deploy/dev/README.md` |

Get a shell on the host (no SSH, no open port):

```bash
aws ssm start-session --target <dev_host_instance_id> --profile vip
```

This needs the Session Manager plugin for the AWS CLI on your laptop.
