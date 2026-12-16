#!/bin/bash
# Installs k3s on the dev host and keeps an ECR pull secret fresh.
# Run once on the host as root (from an SSM session):
#   sudo bash install-k3s.sh
# Safe to run again: every step checks or overwrites its own result.
set -euo pipefail

K3S_VERSION="v1.34.13+k3s1"        # pinned; upgrade on purpose, never by accident
AWS_REGION="eu-central-1"
NAMESPACE="vip"

# --- k3s ----------------------------------------------------------------------
# config.yaml is read by k3s on every start; flags live here, not on the command line.
install -d -m 0755 /etc/rancher/k3s
cat > /etc/rancher/k3s/config.yaml <<'YAML'
write-kubeconfig-mode: "0600"      # kubeconfig readable by root only
node-name: dev-host
disable:
  - metrics-server                 # saves memory; Part 18 brings Prometheus
YAML

if ! command -v k3s >/dev/null || [[ "$(k3s --version)" != *"${K3S_VERSION}"* ]]; then
  curl -sfL https://get.k3s.io -o /tmp/get-k3s.sh
  INSTALL_K3S_VERSION="${K3S_VERSION}" sh /tmp/get-k3s.sh
fi

# Wait until the node is Ready (k3s needs ~30 s on first start).
for _ in $(seq 1 60); do
  [[ "$(k3s kubectl get node dev-host 2>/dev/null)" == *" Ready "* ]] && break
  sleep 5
done
k3s kubectl get node dev-host

# Our namespace exists before anything else goes into it.
k3s kubectl create namespace "${NAMESPACE}" --dry-run=client -o yaml | k3s kubectl apply -f -

# --- ECR pull secret ----------------------------------------------------------
# containerd in k3s can't use the Docker credential helper. ECR tokens live 12 hours,
# so a systemd timer writes a fresh imagePullSecret every 6 hours and at every boot.
# (Production clusters use the kubelet ECR credential provider instead.)
cat > /usr/local/bin/vip-ecr-secret <<EOF
#!/bin/bash
set -euo pipefail
ACCOUNT=\$(aws sts get-caller-identity --query Account --output text)
REGISTRY="\${ACCOUNT}.dkr.ecr.${AWS_REGION}.amazonaws.com"
k3s kubectl -n ${NAMESPACE} create secret docker-registry ecr-pull \\
  --docker-server="\${REGISTRY}" \\
  --docker-username=AWS \\
  --docker-password="\$(aws ecr get-login-password --region ${AWS_REGION})" \\
  --dry-run=client -o yaml | k3s kubectl apply -f -
echo "ecr-pull secret refreshed for \${REGISTRY}"
EOF
chmod 0755 /usr/local/bin/vip-ecr-secret

cat > /etc/systemd/system/vip-ecr-secret.service <<'UNIT'
[Unit]
Description=Refresh the ECR pull secret in k3s
After=k3s.service
Requires=k3s.service

[Service]
Type=oneshot
ExecStart=/usr/local/bin/vip-ecr-secret
UNIT

cat > /etc/systemd/system/vip-ecr-secret.timer <<'UNIT'
[Unit]
Description=Refresh the ECR pull secret every 6 hours and after boot

[Timer]
OnBootSec=2min
OnUnitActiveSec=6h

[Install]
WantedBy=timers.target
UNIT

systemctl daemon-reload
systemctl enable --now vip-ecr-secret.timer
systemctl start vip-ecr-secret.service

echo "k3s ready: $(k3s --version | head -1)"
