# Dev deployment (Docker Compose on vip-dev-host)

Until Argo CD runs on the dev host (Phase 4), dev is updated like this:

```
merge to main → build.yml pushes core-api:<sha> to ECR
             → deploy-dev.yml (GitHub environment `dev`, role vip-dev-deploy)
             → SSM Run Command on vip-dev-host: deploy.sh
             → docker compose pull && up -d → waits for /readyz
```

GitHub never connects to the host and the host has no open ports. The role
`vip-dev-deploy` may only send commands to this one instance.

| File | On the host | Purpose |
| --- | --- | --- |
| `docker-compose.yml` | `/opt/vip/docker-compose.yml` | core-api from ECR + PostgreSQL 17 (data in the `pgdata` volume) |
| `deploy.sh` | run once per deployment | Writes the compose file and `.env`, pulls, restarts, checks readiness |
| – | `/opt/vip/.env` (mode 600) | Image tag, registry, PostgreSQL password (generated on the first deployment, never in Git) |

## Deploy by hand

GitHub → Actions → **deploy-dev** → **Run workflow**. Leave the tag empty for the newest
image in ECR, or enter a commit SHA to roll back to that version.

If the host is stopped (outside 08:00–20:00 on weekdays), the workflow skips with a
warning. Start the host first:

```bash
aws ec2 start-instances --instance-ids i-09441251c603d1aa1 --profile vip
```

## Call the API from your laptop

The API listens on `127.0.0.1:8080` on the host only. Forward it through SSM:

```bash
aws ssm start-session --target i-09441251c603d1aa1 --profile vip \
  --document-name AWS-StartPortForwardingSession \
  --parameters 'portNumber=["8080"],localPortNumber=["8080"]'
# in a second terminal:
curl localhost:8080/healthz
curl localhost:8080/readyz
```

## On the host

```bash
aws ssm start-session --target i-09441251c603d1aa1 --profile vip
sudo -i
cd /opt/vip
docker compose ps
docker compose logs --tail 50 core-api
grep CORE_API_TAG .env        # which version runs
```
