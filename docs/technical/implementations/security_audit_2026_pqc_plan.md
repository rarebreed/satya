# Satya Security Audit #2 (2026) — Post-Quantum Cryptography & Full-Stack Hardening Report

## 1. Threat Model & Post-Quantum Rationale ("Harvest Now, Decrypt Later")

Following joint cybersecurity guidance from the NSA/CSS and industry AI/security advisories encouraging migration to post-quantum cryptography (PQC), adversaries capable of recording encrypted TLS sessions or exfiltrating encrypted database snapshots today ("Harvest Now, Decrypt Later") pose a multi-year confidentiality risk to session traffic, GM Vault secrets, and account recovery communications.

Audit #2 expanded across all **17 Rust workspace crates**, the **Python AI services (`src/satya_ml/`)**, **TOML runtime configurations (`config/`)**, **GCP Docker deployments (`deploy/gcp/`)**, **CI/CD supply-chain automation (`.github/workflows/security.yml`)**, and **adversarial Rust, Python, and Playwright E2E regression suites**.

---

## 2. Approved Architectural Decisions

1. **TLS 1.3 Post-Quantum Hybrid Key Exchange (`X25519MLKEM768`)**:
   - Server & Rust outbound clients (`satya-signaling`) use `aws-lc-rs` with `pqc_crypto_provider()` prioritizing `X25519MLKEM768` and 256-bit TLS 1.3 AEAD suites (`TLS13_AES_256_GCM_SHA384`, `TLS13_CHACHA20_POLY1305_SHA256`), stripping classical TLS 1.2 cipher suites.
   - Public edges default to PQ-preferred (`X25519MLKEM768` with `X25519` fallback) for broad client compatibility, while setting `SATYA_TLS_REQUIRE_PQC=1` strips all classical-only key exchange groups.
   - Python internal/external HTTP clients (`src/satya_ml/signaling_client.py`, `src/satya_ml/ai_gm/models.py`) enforce `ssl.TLSVersion.TLSv1_3` minimum and configure `set_groups("X25519MLKEM768:X25519")` best-effort when supported by the OpenSSL build.
2. **Application-Layer Encryption at Rest (`VaultCipher`)**:
   - Sensitive SQLite columns (`gm_documents.sanitized_content`, `gm_memories.content`, and `email_outbox.body_text`) are encrypted using `satya_session_store::VaultCipher` backed by `aws-lc-rs` AES-256-GCM and HKDF-SHA256 key derivation (`enc:v1:<kid>:<12B_nonce_b64url>:<ciphertext_and_tag_b64url>`) with `"{table}:{row_id}"` Additional Authenticated Data (AAD) binding.
   - Keys are supplied via `SATYA_VAULT_MASTER_KEY` and `SATYA_VAULT_KEY_ID` (default `"k1"`), with zero-downtime key rotation supported via `SATYA_VAULT_PREVIOUS_KEYS`. Legacy plaintext values without `enc:v1:` decrypt transparently for backward compatibility.
3. **GCP Deployment & Container Isolation**:
   - `satya-ai-gm` is isolated onto a dedicated `ai_gm_data` Docker volume with no access to the signaling `users.db` volume, running on Debian 13 Trixie with `cap_drop: [ALL]`, `no-new-privileges:true`, resource limits, `.dockerignore`, and pinned runtime dependencies (`deploy/gcp/requirements-ai-gm.txt`).
4. **Continuous Vulnerability Scanning in GitHub Actions**:
   - Zero-cost GitHub-native security pipeline (`cargo-audit`, `cargo-deny`, `osv-scanner`, `pip-audit`, Semgrep with custom `.semgrep/satya-security.yml` rules, CodeQL for Rust & Python, Trivy filesystem & IaC scanning, Gitleaks, and Dependabot) paired with an optional secret-gated Snyk step (running when `SNYK_TOKEN` is configured).
5. **External Image Exfiltration Controls**:
   - Arbitrary external `http://` / `https://` image URLs are stripped/blocked from tactical map token `portrait_url` fields (`satya-schema`) and chat/rules Markdown rendering (`satya-rules-book`), permitting only same-origin paths (`/api/characters/`, `/assets/`, `/docs-assets/`, `/maps/`, `/pkg/`) and validated raster `data:image/(png|jpeg|webp);base64,` URIs.

---

## 3. Remediations by Wave

### Wave 1 — Network-Facing Crates, Persistence & Deployment (`satya-signaling`, `satya-session-store`, `deploy/gcp/`)
- **Cryptographic Hardening**: Upgraded crypto provider in `crates/satya-signaling/src/tls.rs` and `crates/satya-session-store/src/crypto.rs` (`aws-lc-rs`, `subtle::ConstantTimeEq` via `ct_eq_str`, HKDF-SHA256 `VaultCipher`).
- **Recovery & Session Binding**: Moved account recovery reset tokens from query parameters to URL fragments (`/#reset_token=...`) in `email_notifier.rs`, redacted stored outbox bodies via `VaultCipher`, and enforced AI agent bridge revocation (`revoke_user_tokens`) on password reset (`confirm_password_reset_handler`) and user demotion (`admin_set_user_role_handler`).
- **RBAC, IDOR & Data Isolation**:
  - Updated `session_npcs` schema and `crates/satya-session-store/src/npcs_store.rs` to use composite `(session_id, character_id)` primary keys, eliminating cross-session overwrite races on shared starter NPCs such as `dr_bandajara`.
  - Enforced owner/session membership checks across characters, campaigns, GM vaults, and `GmOnly` mechanics history replay (`load_visible_events_from_db`).
  - Blocked demotion of the sole remaining `Admin` account (`set_user_account_role`, HTTP `409 Conflict`).
  - Added transactional webhook deduplication (`record_webhook_event_in_tx`) and timestamp monotonicity (`upsert_subscription_in_tx`) for Stripe & Paddle billing webhooks (`--features cloud`).
- **SSRF & WebSocket Bridge Protection**: Configured `AiServiceClient` with `reqwest::redirect::Policy::none()`, `Version::TLS_1_3`, `SafeDnsResolver` (`is_ssrf_blocked_ip` blocking IPv4-mapped IPv6, NAT64 `64:ff9b::/96`, 6to4 `2002::/16`, link-local metadata `169.254.169.254`, CGNAT, and private ranges), self-port blocking in `validate_ai_player_service_url`, and origin/frame/TTL checks on `/ws/ai-agent`.
- **Deployment Hardening**: Updated `deploy/gcp/{docker-compose.yml,Dockerfile.server,Dockerfile.ai-gm,Caddyfile,bootstrap-gce.sh,requirements-ai-gm.txt}` and `.dockerignore` *(static configuration/container hardening; not executed under live Docker daemon in this workspace)*.

### Wave 2 — Python AI Services, RAG & Configuration (`src/satya_ml/`, `config/`)
- **FastAPI Bridges & State Isolation (`agent_server.py`, `ai_player/{server,graph}.py`)**: Added strict identifier slug validation (`validate_identifier_slug`) on `session_id` and `player_user_id`, bounded LRU `SessionLockPool(max_locks=2048)`, `response_started` guard in `BodySizeLimitMiddleware` preventing duplicate `413` responses, schema-driven tool argument injection overriding LLM-spoofed `session_id`/`player_user_id`, and live-LLM (`chat_model is None`) stripping of `net_successes` in `player_tool_node`.
- **AI GM Prompt Injection, OOC Gate & Lance Isolation (`ai_gm/{tools,tool_registry,graph,maps}.py`)**: Escaped XML attributes and `</untrusted_player_document>`/`</campaign_setting_brief>` delimiters in `format_gm_document_block`; blocked `co_pilot`/`GM_WHISPER` dispatch without a bound `human_gm_id`; required non-empty `clean_sid` before reading `chat-events.lance` in `query_campaign_lore` (filtering rows by `session_id`); restricted `resolve_bound_tools(is_ooc=True)` and `tool_execution_node` strictly to `OOC_READONLY_TOOL_NAMES` during `OUT_OF_CHARACTER` turns; stripped `override_successes` when `chat_model is None`; enforced `is_relative_to()` + sanitized `session_id`/`map_id` in `_write_map_svg_file` and `inspect_tactical_map`.
- **TLS, SSRF & Secret Scrubbing (`signaling_client.py`, `ai_gm/{models,bridge_client,telemetry,ollama_runner}.py`)**: Added `encode_path_segment` and `build_signaling_url`, TLS 1.3 + best-effort PQC `X25519MLKEM768:X25519` policy, isolated CA-free cert pinning for loopback, `validate_model_id`, `_validate_base_url_safety` (blocking non-loopback `http://`, IPv6-mapped/private/metadata hosts, and cloud loopback proxy ports), `http_to_ws_bridge_url` non-loopback `ws://` rejection, expanded `redact_sensitive_text` (`sk-`, `sk-ant-`, `AIza`, `satya_`, `whsec_`, `pk_/rk_`, `x-goog-api-key`), switched `is_ollama_running` from `urllib` to `httpx`, and isolated `ollama serve` env via `_sanitized_ollama_base_env()`.
- **Checkpoints, RAG, Debug UI & TOML Config**: Rejected `"pickle"` deserializer tags in `SqliteCheckpointSaver._safe_loads_typed`; bounded `session_store.py` `_LockedStore`; set fail-closed `caller_role="player"` default and `_ALLOWED_CORPORA` allowlist in `satya_ml.rag.hybrid_index`; replaced deterministic debug dashboard cookie with random `secrets.token_urlsafe(32)` tracked in `_DEBUG_SESSIONS` (256 max, 8h TTL, revoked on `/debug/auth/logout`), added `/debug/auth` per-IP rate limiting and strict `same-origin` CSRF, omitted local `trace_dir`/`log_file`/`source_log_file` paths from debug APIs; removed hardcoded `"iggy"` credentials from `config/storage.toml` and `deploy/gcp/storage.gcp.toml`.

### Wave 3 — Frontend Wasm/SSR, Schema, Storage & PyO3 FFI
- **Strict CSP & XSS / Tracking Controls**:
  - Removed `'unsafe-eval'` from `Content-Security-Policy` `script-src` in `crates/satya-signaling/src/security.rs` (retaining `'wasm-unsafe-eval'`).
  - Removed Google Drive dynamic `Function::new_with_args` evaluation and `window._satyaGoogleAccessToken` globals from `crates/satya-web/src/wasm_client/gm_docs_google.rs`, replacing them with pure `web_sys`/`js_sys` calls.
  - Added `sanitize_token_color_hex` (`^#[0-9a-fA-F]{6|8}$`) in `crates/satya-map-art/src/tokens.rs`, `sanitize_portrait_url` external `https://` blocking in `crates/satya-schema/src/tactical_map_dto.rs`, and `is_safe_markdown_image_url` + `MAX_MARKDOWN_INLINE_DEPTH = 16` recursion limit in `crates/satya-rules-book/src/rules_book_html.rs`.
- **Client Token, Character Vault & WebRTC Hardening (`crates/satya-web/src/wasm_client/`)**:
  - Stopped persisting `join_token` in browser `localStorage`; added `#reset_token=` fragment parsing with immediate `history.replaceState` URL scrubbing in `auth_session.rs`.
  - Validated `sha256_hex` (`64` hex digits), HTML-escaped short hashes, and URL-encoded resource IDs in `character_sheet_vault.rs`.
  - Stored WebRTC `Closure` handles inside `PeerEntry` for clean teardown, added `has_p2p_ip_consent_or_safe_transport()` gating mesh initiation and SDP offer/answer handling, and added `is_valid_sdp_payload` + typed `IceCandidatePayload` validation in `webrtc.rs`.
  - Gated demo Google Docs endpoints (`gdoc-demo*`, `gsheet-demo*`) in `crates/satya-signaling/src/gm_docs.rs`.
- **Avro, DTO Redaction, Storage & PyO3 FFI**:
  - Added `apache_avro::max_allocation_bytes(4 MiB)` and `MAX_AVRO_FRAME_BYTES` (`8 MiB`) in `crates/satya-schema/src/registry.rs`, custom redacted `Debug` implementations across token/secret DTOs, and `GmRollRequest::validate_bounds()`.
  - Enforced `ConversionBudget { max_depth: 64, remaining_nodes: 50_000 }` and `MAX_PY_FFI_JSON_BYTES` (`4 MiB`) across `crates/satya-py/src/{py_bridge,schema_py}.rs`.
  - Hardened `crates/satya-storage/src/lib.rs` (redacted `Debug`, env-resolved Iggy credentials, opt-in `SATYA_S3_ALLOW_HTTP=1`, `validate_relative_storage_path` + `resolve_safe_local_topic_path` traversal/NUL checks, 32 MiB WAL log rotation, and `anonymize_framed_event_for_gdpr`).

### Wave 4 — CI Scanning Stack
- `.github/workflows/security.yml` (SHA-pinned actions: `rustsec/audit-check`, `cargo-deny`, Google `osv-scanner`, Python `pip-audit`, Semgrep SAST, CodeQL Rust+Python, Trivy, Gitleaks, plus optional secret-gated Snyk step)
- `deny.toml` (RustSec advisory & license policy)
- `.github/dependabot.yml` (weekly Cargo, pip, Docker, and GitHub Actions updates)
- `.semgrep/satya-security.yml` (custom invariants banning TLS 1.2 feature flags, unverified SSL, `unsafe-eval`, `Function::new_with_args`, unsafe pickle deserialization, and `shell=True`)

---

## 4. Observed Verification Results

### Rust Crates & Wasm
- `pixi run cargo test --offline -p satya-session-store`: **6 passed, 0 failed** (default and `--features cloud`).
- `pixi run cargo test --offline -p satya-signaling`: **60 passed, 0 failed** (default); **61 passed, 0 failed** (`--features cloud`), re-verified after the `satya-storage` path-validation fix.
- `pixi run cargo test --offline -p satya-signaling tests_security_audit2`: **5 passed, 0 failed** (default); **6 passed, 0 failed** (`--features cloud`).
- `pixi run cargo clippy --offline -p satya-session-store -p satya-signaling --all-targets -- -D warnings`: **0 errors, 0 warnings** (default and `--features cloud`).
- `pixi run check-wasm` & `pixi run check-wasm-e2e`: **0 errors, 0 warnings**.
- `pixi run cargo clippy --offline -p satya-py --no-default-features --all-targets -- -D warnings`: **0 errors, 0 warnings**; `pixi run build-py` built `_native.pyd`.
- Targeted crate tests:
  - `satya-schema`: **21 passed, 0 failed**
  - `satya-map-art`: **19 passed, 0 failed**
  - `satya-rules-book`: **6 passed, 0 failed**
  - `satya-storage`: **4 passed, 1 pre-existing untouched failure** (`lib.rs:1430` expects `ollama` while `config/ai.toml` configures `google_genai`)
  - `satya-web`: **84 passed, 1 ignored, 1 pre-existing untouched failure** (`map_hover_inspect.rs:633`)
  - `satya-web-ssr`: **14 passed, 1 pre-existing untouched failure** (`tests_ssr.rs:427`)

### Python AI Services & PyO3 FFI
- `pixi run pytest -vv tests/test_security_audit2_ml.py`: **10 passed, 0 failed**.
- Targeted Wave 2 regression suites: **40 passed, 0 failed** across `tests/test_security_ml.py`, `tests/test_ai_debug_dashboard.py`, `tests/test_awakened_part1_and_hybrid_rag.py`, `tests/test_checkpoint_persistence.py`, `tests/test_wave1_regressions.py`, and `tests/test_opportunities_9axis_ai_gm_and_player.py`, plus `test_ai_gm_tools_npc_rules_map_and_byok_config` (**1 passed**). *(Earlier full Python suite also flagged 2 pre-existing untouched failures: `tests/test_satya_ml.py:73` expecting 14 `.avsc` schemas vs 19 on disk, and `tests/test_wave2_regressions.py:864` exact prompt string match.)*
- `pixi run pyrefly check src/satya_ml`: **0 new errors** (only 3 pre-existing untouched errors at `ai_gm/graph.py:2068`, `ai_player/graph.py:578`, and `texture_gen/seamless.py:117`).

### Playwright End-to-End Browser Verification
- `pixi run -e e2e build-server-e2e` and `pixi run -e e2e build-wasm-e2e`: compiled cleanly.
- `pixi run -e e2e pytest -vv e2e/test_security_wave4_audit2.py e2e/test_security_wave3.py`: **5 passed, 0 failed** (`test_security_wave4_audit2.py`: 3/3 passed; `test_security_wave3.py`: 2/2 passed).
