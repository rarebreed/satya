# Satya Stage 1 Google Cloud Deployment Runbook

> **New to Google Cloud?** Complete the one-time account, billing, VM quota, domain/DNS, and Debian first-boot checklist in [`PREREQUISITES.md`](PREREQUISITES.md) before starting Step 1 below.

This directory packages **Stage 1** cloud hosting for Satya on a single Google Compute Engine (GCE) VM:

- **Edge TLS**: Caddy v2 with automatic Let's Encrypt/ZeroSSL ACME certs, HTTP/3 (QUIC), zstd/gzip compression, **TLS 1.3 post-quantum hybrid `X25519MLKEM768`**, and header-scrubbed JSON access logs.
- **Core Server**: `satya-server` (`0.0.0.0:3000` behind Caddy) with `SATYA_TRUSTED_PROXY_HOPS=1`, `ulimit -c 0` (no core dumps), `nofile=65536`, `HttpOnly; Secure; SameSite=Lax` cookie auth, and SHA-256 hashed 256-bit tokens.
- **Event Lake**: Embedded Apache Iggy WAL flushing Snappy `.avro` micro-batches directly to **Google Cloud Storage** (`SATYA_STORAGE_BACKEND=gcs`).
- **Media Assets (`docs/assets/`)**: Public read-only GCS bucket (`SATYA_MEDIA_BUCKET` / `SATYA_DOCS_ASSETS_BASE_URL`) with direct HTML `<img src=...>` rewriting and `/docs-assets/*` `302` redirect fallback (keeping `docs/assets/` out of the container image).
- **Continuous SQLite Backups**: **Litestream** replicating `users.db` WAL changes every second to a private GCS backup bucket.
- **WebRTC**: Zero-config STUN default, or short-lived **Cloudflare Realtime TURN** credentials via `SATYA_CF_TURN_TOKEN_ID` + `SATYA_CF_TURN_API_TOKEN`.
- **Optional Hosted AI GM**: `satya-ai-gm` (`--with-ai-gm`) running on the private Podman network only (while GMs can also connect their own local AI GM over outbound `wss://.../ws/ai-agent`).

---

## 1. Provision GCP Infrastructure

```bash
export PROJECT_ID="your-gcp-project-id"
export REGION="us-central1"
export ZONE="us-central1-a"
chmod +x deploy/gcp/bootstrap-gce.sh
./deploy/gcp/bootstrap-gce.sh
```

Note the printed **Static IP**, **Analytics Bucket**, **Backup Bucket**, and **Media Bucket**.

To sync optimized WebP campaign/rules illustrations to the public media bucket from your dev machine:

```bash
export SATYA_MEDIA_BUCKET="your-gcp-project-id-satya-media"
pixi run push-docs-assets
```

---

## 2. Configure DNS

1. Register a domain (e.g. via Cloudflare Registrar or Porkbun).
2. Create an `A` record for `app.yourdomain.com` pointing to the GCE **Static IP**.
   - If using Cloudflare DNS in front of Caddy, set the record to **DNS-Only (grey cloud)** during initial ACME HTTP-01 issuance (or configure Caddy's `caddy-dns/cloudflare` plugin for DNS-01).

---

## 3. Configure Environment & Secrets on the VM

Connect over Google Identity-Aware Proxy (no public SSH port 22 exposed):

```bash
gcloud compute ssh satya-prod-1 --zone=us-central1-a --tunnel-through-iap
```

After completing the Debian 13 + rootless Podman setup in [`PREREQUISITES.md`](PREREQUISITES.md), clone the repo and create `~/.config/satya/satya.env` (`mkdir -p ~/.config/satya && chmod 600 ~/.config/satya/satya.env`):

```dotenv
SATYA_DOMAIN=app.yourdomain.com
SATYA_GCS_BUCKET=your-gcp-project-id-satya-analytics
SATYA_BACKUP_BUCKET=your-gcp-project-id-satya-backups
SATYA_MEDIA_BUCKET=your-gcp-project-id-satya-media
# Optional CDN custom domain overriding https://storage.googleapis.com/<bucket>/docs-assets:
# SATYA_DOCS_ASSETS_BASE_URL=https://media.yourdomain.com/docs-assets

# Generate with: openssl rand -hex 32
SATYA_AI_GM_SERVICE_TOKEN=replace-with-random-64-char-hex

# Optional: Cloudflare Realtime TURN ($0.05/GB, 1 TB/mo free)
SATYA_CF_TURN_TOKEN_ID=
SATYA_CF_TURN_API_TOKEN=

# Optional: Outbound email (Resend) for offline join-request / recovery alerts
SATYA_EMAIL_API_KEY=

# Cloud tiers & billing webhooks (--features cloud enabled by default in Containerfile.server)
SATYA_CLOUD_MODE=1
SATYA_PADDLE_WEBHOOK_SECRET=
SATYA_STRIPE_WEBHOOK_SECRET=
# Optional comma-separated campaign pack IDs requiring a .satyapack entitlement or Guild tier
SATYA_PAID_CAMPAIGN_PACKS=
```

Webhook routes active when built with `--features cloud`:
- `POST /api/billing/webhook/paddle` (verifies `Paddle-Signature: ts=...;h1=...`)
- `POST /api/billing/webhook/stripe` (verifies `Stripe-Signature: t=...,v1=...`)
- `GET /api/billing/entitlements` (authenticated caller tier, limits, monthly ledger, owned packs)
- `POST /api/admin/billing/entitlements` (Admin manual override & `.satyapack` grant/revoke)

Ensure `SATYA_STORAGE_BACKEND=gcs` uses the GCE VM's attached `satya-vm-sa` IAM credentials automatically (`object_store` GCP metadata auth requires no JSON key file).

---

## 4. Launch (Rootless Podman + Systemd Quadlets)

[`install-quadlets.sh`](install-quadlets.sh) builds the local container images from [`Containerfile.server`](Containerfile.server) (and [`Containerfile.ai-gm`](Containerfile.ai-gm) when `--with-ai-gm` is passed), installs the Quadlet units from [`quadlets/`](quadlets/) into `~/.config/containers/systemd/`, reloads systemd user units, and starts the services (persisting across VM reboots via `loginctl enable-linger`).

Without hosted Python AI GM (GMs bring local AI GM bridge or BYOK via hosted container later):

```bash
chmod +x deploy/gcp/install-quadlets.sh
./deploy/gcp/install-quadlets.sh
```

With hosted Python AI GM container (`--with-ai-gm`):

```bash
./deploy/gcp/install-quadlets.sh --with-ai-gm
```

Manage services with standard `systemd` user commands:

```bash
systemctl --user status satya-server.service caddy.service litestream.service
journalctl --user -u satya-server.service -f
podman ps
```

---

## 5. Post-Deploy Verification

1. **Verify Post-Quantum TLS 1.3 (`X25519MLKEM768`)**:
   ```bash
   openssl s_client -connect app.yourdomain.com:443 -servername app.yourdomain.com -groups X25519MLKEM768 </dev/null
   ```
   Confirm `Protocol: TLSv1.3` and `Negotiated TLS1.3 group: X25519MLKEM768`.
2. **Verify Litestream Replication**:
   ```bash
   journalctl --user -u litestream.service -n 30
   gcloud storage ls "gs://${SATYA_BACKUP_BUCKET}/sqlite/"
   ```
3. **Restore Drill (before opening to users)**:
   ```bash
   litestream restore -o /tmp/restored.db "gcs://${SATYA_BACKUP_BUCKET}/sqlite/users.db"
   ```
4. **Verify Avro GCS Flush**: Trigger an event or `/api/storage/flush` as Admin and confirm `.avro` objects appear in `gs://${SATYA_GCS_BUCKET}/raw/`.

---

## 6. When to Transition to Stage 2 (Multi-Instance Scale)

Move to Stage 2 (Cloud SQL PostgreSQL + Memorystore Valkey/Redis + GCLB session-sticky routing + Cloud Run AI GM workers) when:
- Sustained concurrency approaches **~500–1,000 concurrent users**, OR
- Zero-downtime rolling deploys are required, OR
- You need regional multi-zone failover.
