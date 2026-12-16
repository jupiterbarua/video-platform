#!/bin/bash
# Copies core-api settings from SSM Parameter Store into the cluster, and creates
# the Postgres password once. Run on the host as root after install-k3s.sh, and
# again whenever an SSM parameter changes:
#   sudo bash sync-config.sh
set -euo pipefail

AWS_REGION="eu-central-1"
NAMESPACE="vip"
CONFIG_PATH="/vip-dev/core-api"
KUBECTL="k3s kubectl -n ${NAMESPACE}"

# 1. ConfigMap core-api-config from every parameter under /vip-dev/core-api
#    (same source as deploy.sh for Docker Compose; one source of truth).
ENV_FILE=$(mktemp)
trap 'rm -f "${ENV_FILE}"' EXIT
aws ssm get-parameters-by-path --region "${AWS_REGION}" --path "${CONFIG_PATH}" \
  --query 'Parameters[].[Name,Value]' --output text \
  | awk -F'\t' '{ n = split($1, p, "/"); print p[n] "=" $2 }' > "${ENV_FILE}"
echo "AWS_REGION=${AWS_REGION}" >> "${ENV_FILE}"

${KUBECTL} create configmap core-api-config --from-env-file="${ENV_FILE}" \
  --dry-run=client -o yaml | ${KUBECTL} apply -f -
echo "core-api-config: $(wc -l < "${ENV_FILE}") settings"

# 2. Secret postgres with a random password, created only if it doesn't exist:
#    a new password would lock core-api out of the existing database.
if ! ${KUBECTL} get secret postgres >/dev/null 2>&1; then
  ${KUBECTL} create secret generic postgres \
    --from-literal=POSTGRES_PASSWORD="$(openssl rand -hex 24)"
  echo "postgres secret created"
else
  echo "postgres secret exists, left unchanged"
fi
