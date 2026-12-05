# Work log

One short entry per work session: what I did, what I learned, what blocks me.
Newest first.

## 2026-12-05

- PR #6 merged: terraform-dev applied the dev environment from GitHub (19 resources):
  VPC, vip-dev-host, Cognito pool `eu-central-1_X8DFY8twy`. SSM session to the host
  works; Docker 25 + Compose v5.8.1 installed by user data.
- Started the dev deployment: role `vip-dev-deploy`, `deploy/dev` (Compose + deploy.sh),
  `deploy-dev.yml` (SSM Run Command after each image build).

## 2026-11-30 (evening)

- core-api skeleton merged; `build.yml` pushed the first image to ECR – the GitHub → AWS
  OIDC login works. Dependabot bumped sqlx to 0.9 and tower-http to 0.7.
- All GitHub Actions pinned to commit SHAs.
- Started Sprint 2: `envs/dev` (VPC, dev EC2 host, Cognito) and `terraform-dev.yml`
  (plan on pull requests, apply on merge with the dev roles).

## 2026-11-30

- Bootstrap applied: `10-foundation` (state bucket, ECR, GitHub OIDC, budgets) and
  `20-ci-roles` (plan/apply roles per environment). State of `10-foundation` migrated
  into the bucket.
- The account already had a GitHub OIDC provider (from `rust-app-practice`): imported it
  into Terraform instead of creating a second one.
- Fence policy fixed three times. Lessons: IAM resource ARNs can't use a wildcard for the
  service; IAM and S3 ARNs have an empty region part; IAM ARNs must start with a type
  such as `role/`, `policy/` or `instance-profile/`.
- GitHub repositories created after 15 July 2026 send an immutable OIDC subject:
  `repo:owner@OWNER_ID/repo@REPO_ID:…`. Trust policies changed to
  `jupiterbarua@28349947/video-platform@1466612512`.
- GitHub environments created: `dev`, `staging` (only `main`), `production` (only
  `main`, my approval).
- Cleanup: removed an accidental nested copy of the repo and moved the Free-plan docs
  into place.
- Next: core-api skeleton, Docker, CI workflows; then `envs/dev`.

## 2026-11-24

- Found out: enabling IAM Identity Center creates an AWS Organization, and on the Free
  plan that upgrades the account and makes the Free Tier credits expire.
- Changed the login plan: IAM user with MFA and one CLI access key (aws-vault) for now;
  normal upgrade to the paid plan before EKS; Identity Center after that (ADR 0009).

## 2026-11-21 (afternoon)

- Decided to start with a single AWS account (ADR 0009). Multi-account (ADR 0007)
  stays the target for prod before real candidate data.
- Rewrote the bootstrap: `10-foundation` (state, ECR, GitHub OIDC, budgets) and
  `20-ci-roles` (plan/apply roles per environment, fenced by name prefix).
- Learned: how AWS Organizations, OUs, SCPs and OrganizationAccountAccessRole work,
  and how Terraform separates environments with modules + one folder and state file each.

## 2026-11-21

- Created the repository layout, README and decision records 0001–0008.
- Wrote the first Terraform bootstrap (multi-account version).
