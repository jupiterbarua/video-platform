#!/bin/bash
# Runs ON the dev host as root, started by deploy-dev.yml through SSM Run Command.
# Expects: CORE_API_TAG (git SHA), ECR_REGISTRY, COMPOSE_B64 (compose file, base64)
set -euo pipefail

# : "${CORE_API_TAG:?}" "${ECR_REGISTRY:?}" "${COMPOSE_B64:?}"
: "${CORE_API_TAG:?}" "${ECR_REGISTRY:?}" "${COMPOSE_B64:?}" "${AWS_REGION:?}"
CONFIG_PATH=/vip-dev/core-api

APP_DIR=/opt/vip
install -d -m 0750 "$APP_DIR"
cd "$APP_DIR"

echo "$COMPOSE_B64" | base64 -d > docker-compose.yml

# Keep the database password across deployments; create it on the first one.
POSTGRES_PASSWORD=""
if [[ -f .env ]]; then
  POSTGRES_PASSWORD=$(grep -E '^POSTGRES_PASSWORD=' .env | cut -d= -f2- || true)
fi
if [[ -z "$POSTGRES_PASSWORD" ]]; then
  POSTGRES_PASSWORD=$(openssl rand -hex 24)
  echo "Generated a new PostgreSQL password (first deployment)."
fi

# core-api settings that Terraform keeps in SSM Parameter Store, read with the
# instance role. Each parameter becomes one NAME=value line in .env.
APP_CONFIG=$(aws ssm get-parameters-by-path --region "$AWS_REGION" --path "$CONFIG_PATH" \
  --query 'Parameters[].[Name,Value]' --output text \
  | awk -F'\t' '{ n = $1; sub(".*/", "", n); print n "=" $2 }')
echo "Loaded $(printf '%s' "$APP_CONFIG" | grep -c = || true) settings from $CONFIG_PATH"

umask 077
cat > .env <<EOF
ECR_REGISTRY=${ECR_REGISTRY}
CORE_API_TAG=${CORE_API_TAG}
POSTGRES_PASSWORD=${POSTGRES_PASSWORD}
AWS_REGION=${AWS_REGION}
${APP_CONFIG}
EOF

echo "Deploying core-api:${CORE_API_TAG}"
docker compose pull --quiet
docker compose up -d --remove-orphans

# Wait until the new version reports ready (database reachable).
for _ in $(seq 1 30); do
  if curl -fsS http://127.0.0.1:8080/readyz; then
    echo
    echo "core-api:${CORE_API_TAG} is ready."
    docker compose ps
    docker image prune -f >/dev/null
    exit 0
  fi
  sleep 2
done

echo "core-api did not become ready in 60 s. Last log lines:" >&2
docker compose logs --tail 50 core-api >&2
exit 1
