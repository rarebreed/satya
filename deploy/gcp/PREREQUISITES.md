# Satya Google Cloud Prerequisites & First-Boot Checklist

Complete this one-time checklist **before** running [`bootstrap-gce.sh`](bootstrap-gce.sh) or starting Step 1 of [`README.md`](README.md).

---

## 1. Google Cloud Account, Billing & Quotas

1. **Create a Google Cloud account & link billing** at <https://console.cloud.google.com/>.
   - Compute Engine and Cloud Storage require an active billing account (new accounts include trial credits).
2. **Create a dedicated GCP Project** with a globally unique Project ID (for example, `satya-prod-2026`).
   - [`bootstrap-gce.sh`](bootstrap-gce.sh) creates buckets named `${PROJECT_ID}-satya-analytics` and `${PROJECT_ID}-satya-backups`. Picking a unique project ID prevents global GCS bucket name collisions.
3. **Set a Billing Budget Alert** (*Billing -> Budgets & alerts*, e.g. $50 / $100 / $150) so you receive early notifications if egress or compute costs increase.
4. **Choose your GCE machine type (`MACHINE_TYPE`)**:
   - [`bootstrap-gce.sh`](bootstrap-gce.sh) defaults to `c3-standard-4` (4 vCPU, 16 GB RAM, 100 GB `pd-ssd`).
   - **Important for brand-new GCP accounts:** Trial or newly created accounts often have `0` quota for `C3` CPUs until you upgrade to a paid billing account or request a quota increase. To start cheaper and avoid quota blocks on Day 1, override `MACHINE_TYPE`:
     ```bash
     MACHINE_TYPE=e2-standard-4 PROJECT_ID=your-gcp-project-id ./deploy/gcp/bootstrap-gce.sh
     ```
     - `e2-standard-4` (4 vCPU / 16 GB RAM) handles Rust + Wasm container builds smoothly.
     - If you choose `e2-standard-2` (2 vCPU / 8 GB RAM), add a 4 GB swapfile on the VM before running `./deploy/gcp/install-quadlets.sh` so `cargo build --release` does not run out of memory.
5. **Close public port 22 on the default VPC:**
   - Fresh GCP projects include a `default-allow-ssh` firewall rule allowing `tcp:22` from `0.0.0.0/0`.
   - [`bootstrap-gce.sh`](bootstrap-gce.sh) creates `satya-allow-iap-ssh`, restricting SSH to Google Identity-Aware Proxy (`35.235.240.0/20`).
   - In *VPC Network -> Firewall*, delete or disable `default-allow-ssh` so port 22 is never exposed to the public internet.

---

## 2. Tooling to Run `bootstrap-gce.sh` (Windows & macOS/Linux)

[`bootstrap-gce.sh`](bootstrap-gce.sh) is a Bash script that uses the `gcloud` CLI:

- **Option A — Google Cloud Shell (recommended on Windows, zero local setup):**
  1. Open the Cloud Shell terminal icon (`>_`) in the top-right bar of the GCP Console.
  2. Upload or clone the repo (or just `deploy/gcp/bootstrap-gce.sh`) and run:
     ```bash
     chmod +x bootstrap-gce.sh
     PROJECT_ID=your-gcp-project-id REGION=us-central1 ZONE=us-central1-a ./bootstrap-gce.sh
     ```
- **Option B — Local Windows PC (Git Bash or WSL):**
  1. Install the Google Cloud CLI (<https://cloud.google.com/sdk/docs/install>).
  2. Authenticate once and confirm billing is attached:
     ```powershell
     gcloud auth login
     ```
  3. Run `./deploy/gcp/bootstrap-gce.sh` from Git Bash or WSL.

---

## 3. Domain Name & DNS

[`Caddyfile`](Caddyfile) configures Caddy v2 to issue TLS certificates automatically via ACME (Let's Encrypt / ZeroSSL) and negotiate **TLS 1.3 with post-quantum `X25519MLKEM768`**. This requires a real domain name (raw IP addresses cannot receive standard ACME certificates):

1. Register a domain (e.g., via Cloudflare Registrar or Porkbun).
2. Wait for `bootstrap-gce.sh` to print your **Static IP**.
3. Create a DNS `A` record (`app.yourdomain.com` -> `<STATIC_IP>`).
   - If you use Cloudflare for DNS, set the record to **DNS-Only (grey cloud)** so Caddy completes ACME HTTP-01 validation and terminates end-to-end post-quantum TLS 1.3 directly.

---

## 4. On-VM First-Boot Setup (Debian 13 + Rootless Podman)

After connecting via IAP (`gcloud compute ssh satya-prod-1 --zone=us-central1-a --tunnel-through-iap`):

1. **Install Git, Podman, rootless namespace helpers (`uidmap`, `passt`), and enable user lingering + rootless ports 80/443:**
   ```bash
   sudo apt-get update && sudo apt-get install -y git curl podman uidmap passt
   sudo loginctl enable-linger "$USER"
   echo 'net.ipv4.ip_unprivileged_port_start=80' | sudo tee /etc/sysctl.d/99-podman-ports.conf
   sudo sysctl --system
   ```
2. **Optional 4 GB swapfile (recommended if using an 8 GB RAM VM like `e2-standard-2`):**
   ```bash
   sudo fallocate -l 4G /swapfile
   sudo chmod 600 /swapfile
   sudo mkswap /swapfile
   sudo swapon /swapfile
   echo '/swapfile none swap sw 0 0' | sudo tee -a /etc/fstab
   ```
3. **Clone Satya on the VM:**
   - If your repository is **private**, generate an SSH key on the VM (`ssh-keygen -t ed25519 -N ""`), add `~/.ssh/id_ed25519.pub` under *GitHub Repo -> Settings -> Deploy keys* (read-only), and clone via `git clone git@github.com:<org>/<repo>.git`.
4. **Configure your production Admin username in [`storage.gcp.toml`](storage.gcp.toml):**
   - `Containerfile.server` copies `deploy/gcp/storage.gcp.toml` as `SATYA_STORAGE_CONFIG=/app/config/storage.gcp.toml`, where `seed_demo_accounts = false` and `bootstrap_admins = []` by default.
   - Set your account username before launching (e.g., `bootstrap_admins = ["your_admin_username"]`), then register that username in the web UI after launch.
5. **Create `~/.config/satya/satya.env`** (`chmod 600 ~/.config/satya/satya.env`) as documented in [`README.md`](README.md) and launch with `./deploy/gcp/install-quadlets.sh`.

---

## 5. External Services You Can Defer Until After Launch

None of these are required for your first live test deployment on GCP — leave them blank in `deploy/gcp/.env` until needed:

- **Cloudflare Realtime TURN (`SATYA_CF_TURN_TOKEN_ID`, `SATYA_CF_TURN_API_TOKEN`)**: Leave empty on Day 1; WebRTC defaults automatically to public STUN with the UI's IP-disclosure notice. Add Cloudflare TURN credentials later to unlock managed relay & "Hide IP (TURN)".
- **Outbound Email (`SATYA_EMAIL_API_KEY`)**: Only required once you set `enabled = true` under `[email]` in [`storage.gcp.toml`](storage.gcp.toml) (e.g., Resend for password resets and offline join-request alerts).
- **Paddle / Stripe Webhooks (`SATYA_PADDLE_WEBHOOK_SECRET`, `SATYA_STRIPE_WEBHOOK_SECRET`)**: Only required when enabling automated paid checkouts. During private testing you can either set `SATYA_CLOUD_MODE=0` (unrestricted self-hosted limits) or manually assign tiers / `.satyapack` entitlements as Admin via `POST /api/admin/billing/entitlements`.
