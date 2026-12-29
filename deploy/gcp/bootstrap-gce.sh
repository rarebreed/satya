#!/usr/bin/env bash
# Provision Stage 1 Google Cloud infrastructure for Satya:
# - Dedicated least-privilege GCE service account
# - Private GCS buckets (Avro analytics lake + Litestream SQLite backups)
# - Static external IP + HTTPS/HTTP3 firewall rules (SSH via IAP only)
# - GCE VM (c3-standard-4 / pd-ssd)
#
# Usage:
#   PROJECT_ID=my-satya-project REGION=us-central1 ZONE=us-central1-a ./deploy/gcp/bootstrap-gce.sh

set -euo pipefail

PROJECT_ID="${PROJECT_ID:?Set PROJECT_ID}"
REGION="${REGION:-us-central1}"
ZONE="${ZONE:-us-central1-a}"
MACHINE_TYPE="${MACHINE_TYPE:-c3-standard-4}"
VM_NAME="${VM_NAME:-satya-prod-1}"
SA_NAME="${SA_NAME:-satya-vm-sa}"
SA_EMAIL="${SA_NAME}@${PROJECT_ID}.iam.gserviceaccount.com"
ANALYTICS_BUCKET="${ANALYTICS_BUCKET:-${PROJECT_ID}-satya-analytics}"
BACKUP_BUCKET="${BACKUP_BUCKET:-${PROJECT_ID}-satya-backups}"
MEDIA_BUCKET="${MEDIA_BUCKET:-${PROJECT_ID}-satya-media}"
STATIC_IP_NAME="${STATIC_IP_NAME:-satya-prod-ip}"

gcloud config set project "${PROJECT_ID}"

echo "==> Enabling required GCP APIs..."
gcloud services enable compute.googleapis.com storage.googleapis.com secretmanager.googleapis.com

echo "==> Creating least-privilege service account ${SA_EMAIL}..."
if ! gcloud iam service-accounts describe "${SA_EMAIL}" >/dev/null 2>&1; then
  gcloud iam service-accounts create "${SA_NAME}" \
    --display-name="Satya Production VM Service Account"
fi

echo "==> Creating private GCS buckets..."
for bucket in "${ANALYTICS_BUCKET}" "${BACKUP_BUCKET}"; do
  if ! gcloud storage buckets describe "gs://${bucket}" >/dev/null 2>&1; then
    gcloud storage buckets create "gs://${bucket}" \
      --location="${REGION}" \
      --uniform-bucket-level-access \
      --public-access-prevention
  fi
  gcloud storage buckets add-iam-policy-binding "gs://${bucket}" \
    --member="serviceAccount:${SA_EMAIL}" \
    --role="roles/storage.objectAdmin"
done

echo "==> Creating public read-only GCS media bucket (docs/assets/)..."
if ! gcloud storage buckets describe "gs://${MEDIA_BUCKET}" >/dev/null 2>&1; then
  gcloud storage buckets create "gs://${MEDIA_BUCKET}" \
    --location="${REGION}" \
    --uniform-bucket-level-access
fi
gcloud storage buckets add-iam-policy-binding "gs://${MEDIA_BUCKET}" \
  --member="allUsers" \
  --role="roles/storage.objectViewer"
gcloud storage buckets add-iam-policy-binding "gs://${MEDIA_BUCKET}" \
  --member="serviceAccount:${SA_EMAIL}" \
  --role="roles/storage.objectAdmin"
CORS_TMP="$(mktemp)"
cat > "${CORS_TMP}" <<'EOF'
[
  {
    "origin": ["*"],
    "method": ["GET", "HEAD"],
    "responseHeader": ["Content-Type", "Cache-Control"],
    "maxAgeSeconds": 3600
  }
]
EOF
gcloud storage buckets update "gs://${MEDIA_BUCKET}" --cors-file="${CORS_TMP}"
rm -f "${CORS_TMP}"

echo "==> Reserving static external IP ${STATIC_IP_NAME}..."
if ! gcloud compute addresses describe "${STATIC_IP_NAME}" --region="${REGION}" >/dev/null 2>&1; then
  gcloud compute addresses create "${STATIC_IP_NAME}" --region="${REGION}"
fi
STATIC_IP="$(gcloud compute addresses describe "${STATIC_IP_NAME}" --region="${REGION}" --format='value(address)')"

echo "==> Creating firewall rules (HTTP/HTTPS/HTTP3 only; SSH restricted to IAP)..."
if ! gcloud compute firewall-rules describe satya-allow-web >/dev/null 2>&1; then
  gcloud compute firewall-rules create satya-allow-web \
    --allow=tcp:80,tcp:443,udp:443 \
    --target-tags=satya-web \
    --source-ranges=0.0.0.0/0 \
    --description="Allow HTTP/HTTPS/HTTP3 traffic to Satya Caddy edge"
fi

if ! gcloud compute firewall-rules describe satya-allow-iap-ssh >/dev/null 2>&1; then
  gcloud compute firewall-rules create satya-allow-iap-ssh \
    --allow=tcp:22 \
    --target-tags=satya-web \
    --source-ranges=35.235.240.0/20 \
    --description="Allow SSH strictly through Google Identity-Aware Proxy"
fi

echo "==> Creating GCE VM ${VM_NAME} (${MACHINE_TYPE})..."
if ! gcloud compute instances describe "${VM_NAME}" --zone="${ZONE}" >/dev/null 2>&1; then
  gcloud compute instances create "${VM_NAME}" \
    --zone="${ZONE}" \
    --machine-type="${MACHINE_TYPE}" \
    --image-family=debian-13 \
    --image-project=debian-cloud \
    --boot-disk-type=pd-ssd \
    --boot-disk-size=100GB \
    --address="${STATIC_IP}" \
    --tags=satya-web \
    --service-account="${SA_EMAIL}" \
    --scopes=https://www.googleapis.com/auth/cloud-platform
fi

echo ""
echo "Provisioning complete!"
echo "  Static IP        : ${STATIC_IP}"
echo "  Analytics Bucket : gs://${ANALYTICS_BUCKET}"
echo "  Backup Bucket    : gs://${BACKUP_BUCKET}"
echo "  Media Bucket     : gs://${MEDIA_BUCKET}"
echo "  Media Base URL   : https://storage.googleapis.com/${MEDIA_BUCKET}/docs-assets"
echo ""
echo "Next steps:"
echo "  1. Point DNS A record for app.yourdomain.com -> ${STATIC_IP} (DNS-Only / grey cloud if using Cloudflare)."
echo "  2. SSH via IAP: gcloud compute ssh ${VM_NAME} --zone=${ZONE} --tunnel-through-iap"
echo "  3. Install rootless Podman (podman uidmap passt), clone Satya, create ~/.config/satya/satya.env, and run:"
echo "     ./deploy/gcp/install-quadlets.sh"
