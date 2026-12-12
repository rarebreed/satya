---
name: satya-transport-and-tls
description: >-
  Operational and debugging runbook for Satya native HTTPS (`mkcert` / rustls),
  LAN vs. loopback host binding (`satya-server` and Python AI GM/Player services),
  and `/ws/session` WebSocket reconnect/superseded-close troubleshooting. Activate
  when configuring TLS/LAN hosting or diagnosing HTTPS, `httpx`, or WebSocket errors.
---

# Satya Transport, Native TLS & WebSocket Runbook (`satya-transport-and-tls`)

---

## 1. Host Binding & Network Topologies

| Topology | `satya-server` (`SATYA_HOST` / `PORT`) | Python AI GM/Player (`SATYA_AI_GM_HOST`) | Required Callback Config |
| :--- | :--- | :--- | :--- |
| **Single-machine LAN HTTPS (Recommended)** | `SATYA_HOST=0.0.0.0` (binds both LAN IP and `127.0.0.1`) | Keep default `127.0.0.1` (`8090` / `8091`) | None — `satya-server` advertises loopback TLS + public leaf cert via `X-Satya-Signaling-{Tls,Port,Cert-B64}`. Keeps `/debug` off LAN. |
| **Single-machine specific LAN IP** | `SATYA_HOST=<LAN_IP>` (no `127.0.0.1` listener) | `127.0.0.1` | Set `SATYA_SIGNALING_URL=https://<LAN_IP>:3000` and `SSL_CERT_FILE=<mkcert-rootCA.pem>` on AI services (or switch to `SATYA_HOST=0.0.0.0`). |
| **Separate machines (Host A = signaling, Host B = AI)** | `SATYA_HOST=0.0.0.0` with `SATYA_TLS_CERT` + `SATYA_TLS_KEY` | Set `SATYA_AI_GM_HOST` on Host B behind TLS/VPN | Set `ai_gm.service_url` in `config/ai.toml` to Host B; set `SATYA_SIGNALING_URL=https://<Host A>:3000` + `SSL_CERT_FILE` + matching `SATYA_AI_GM_SERVICE_TOKEN` on Host B. |

---

## 2. Native HTTPS (`mkcert` / rustls) & Loopback Callback Pinning

- **Enable TLS on `satya-server`**: Set both `SATYA_TLS_CERT` and `SATYA_TLS_KEY` (PEM files). Setting only one fails fast at startup (`crates/satya-signaling/src/tls.rs`).
- **ALPN & `hyper-util` Timers**: `serve_https` negotiates `h2` + `http/1.1` ALPN so browser pages use HTTP/2 while `/ws/session` and `/ws/notifications` upgrade over HTTP/1.1. `build_auto_server_builder` attaches `TokioTimer::new()` to both `.http1()` (required whenever `header_read_timeout` is set) and `.http2()`.
- **Authenticated Loopback Leaf Pinning**: `satya-server` computes the base64 DER of the leaf cert (`build_tls_acceptor_bundle`) and sends it on authenticated `/internal/ai-*` calls (`AiServiceClient::set_signaling_tls_hint`). Python handlers wrap execution in `signaling_transport_scope(...)` *after* `verify_service_auth` (`src/satya_ml/signaling_client.py`).
- **Strict Non-Loopback Verification**: `VERIFY_X509_PARTIAL_CHAIN` leaf pinning is restricted strictly to `is_loopback_url(url)`; remote `https://` callbacks validate against `certifi`, the Windows `ROOT` store, or `SSL_CERT_FILE`.

---

## 3. Diagnostic Log Lookup Table

| Symptom / Log Signature | Root Cause | Resolution |
| :--- | :--- | :--- |
| `panicked at hyper.../time.rs: timeout header_read_timeout set, but no timer set` | `AutoServerBuilder` missing `TokioTimer::new()` on HTTP/1.1 (breaks `wss://` upgrades while HTTP/2 pages load). | Ensure `build_auto_server_builder` sets `.timer(TokioTimer::new())` on `.http1()` and `.http2()` (`crates/satya-signaling/src/tls.rs`). |
| `TLS handshake failed ... InvalidContentType` + `[publish_gm_response] Could not post GM reply` | Python AI service sent plain `http://` to an `https://` `satya-server`, or `httpx` lacked trust for the `mkcert` leaf cert. | Ensure `satya-server` sends `X-Satya-Signaling-*` hints, Python uses `signaling_transport_scope` + `signaling_client_kwargs`, or set `SATYA_SIGNALING_URL=https://...` + `SSL_CERT_FILE`. |
| ~2s WebSocket disconnect/reconnect loop + `rate_limit_bucket=session_resume` warnings | Same account connected from 2+ tabs/devices (displaced socket auto-reconnecting) or racing `connect_signaling_websocket` calls. | Use separate accounts per simultaneous device/tab. Server sends `WS_CLOSE_SUPERSEDED` (`4001`); client pauses auto-reconnect on `4001`, guards callbacks with `connect_generation`, and resets backoff only after `>= 10s` open. |
| `HTTPS connection error from <LAN_IP>: connection error` | Remote browser/client aborted or closed an HTTP/2 or WebSocket connection mid-flight (often secondary to a reconnect loop). | Resolve the upstream reconnect/TLS cause; occasional aborted browser requests are normal `DEBUG` logs. |
| `GET /debug/api/* 401 Unauthorized` on `serve-ai-gm` | Expected before unlocking `/debug` in the browser with `SATYA_AI_GM_SERVICE_TOKEN`. | Enter `SATYA_AI_GM_SERVICE_TOKEN` in the `/debug` unlock prompt; unrelated to session chat. |

---

## 4. Scoped Verification Commands

Run Rust Cargo commands sequentially via `pixi run` (`BypassSandbox: true` on Windows if `pixi` hits sandbox `Access is denied`):

- **Signaling TLS & AI bridge unit tests**:
  ```powershell
  pixi run cargo test --offline -p satya-signaling --lib tls::tests
  pixi run cargo test --offline -p satya-signaling --lib ai_client::tests
  ```
- **Client WebSocket classification & mandatory `wasm32` compile gates**:
  ```powershell
  pixi run cargo test --offline -p satya-web webrtc::tests
  pixi run check-wasm
  pixi run check-wasm-e2e
  ```
- **Python loopback HTTPS & certificate-pinning tests**:
  ```powershell
  $env:PYTHONPATH = 'src'; pixi run python -m pytest tests/test_signaling_tls.py
  ```
