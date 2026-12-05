# `satya-session-store` Agent Coding & Architecture Rules

Activate [`satya-rust-workspace`](../../.agents/skills/satya-rust-workspace/SKILL.md) before modifying `crates/satya-session-store`.

1. **Zero HTTP/WS Runtime Dependencies**:
   - `satya-session-store` is strictly transport-agnostic (`no axum`, `tower`, `hyper`, or `reqwest`). It owns SQLite persistence, Argon2id user authentication & sessions, HMAC/SHA-256 character auditing, upload content-safety sanitization, and typed domain errors (`StoreError`, `GmDocSanitizeError`).
2. **Module Responsibility Map (`crates/satya-session-store/src/`)**:
   - **Errors, Crypto & Validation**: `error.rs` (`StoreError`, `GmDocSanitizeError`), `crypto.rs` (`sha256_hex`, `hmac_sha256_hex`, `ct_eq_str`, `hash_secret*`, `verify_secret*`, base64 helpers), `validation.rs` (username/password/slug/resource-ID validation, SSRF-hardened `validate_provider_base_url` / `parse_http_origin`, Google Doc/Sheet extractors & `sanitize_and_guard_gm_document`), `portable_bundle.rs` (`slugify`, `write_local_bundle`).
   - **Unified SQLite Schema & Codecs**: `db.rs` (`init_schema` creating all tables/migrations at startup, `DbEnum`, `SessionHistoryEventKind`, `SqliteRowExt`). Never add runtime `CREATE TABLE IF NOT EXISTS` DDL inside request handlers.
   - **Auth, Sessions & Replay**: `auth.rs` (`AuthAndSessionManager`, `UserAccount`, `ProtectedSession`, `SessionAiGmVault`, recovery tokens, Google ephemeral OAuth tokens), `sessions.rs` (`CreateSessionParams`, `ProvisionCampaignSessionParams`, session lifecycle), `session_store.rs` (SQLite session metadata, AI player persistence, lazy rehydration, history replay, DB enum codecs), `session_export.rs` (`resolve_authorized_member_role`, transcript formatting, `.satyasession` snapshot export/import).
   - **Vault & World State Stores**: `gm_vault.rs` (`GmVaultRecord` trait unifying `GmDocumentRecord` & `GmMemoryNoteRecord` CRUD/persistence, `CombatTrackerState` persistence/viewer filtering), `npcs_store.rs` (`session_npcs` CRUD/redaction/dedup/cascade deletion), `campaigns_store.rs` (`allocate_unique_*`, transactional `decide_join_request_tx`, directory/purge helpers), `world_clocks_store.rs` (`get_or_init_world_ledger`, `update_world_ledger`), `character_store.rs` (`.satyachar` SQLite store, HMAC legality stamping, character asset blobs), `map_vault_store.rs` (`saved_maps` CRUD + Iggy event logging).
3. **Ephemeral Secrets & Security Invariants**:
   - Never persist BYOK LLM API keys or Google `drive.file` access tokens to SQLite, `.satyasession` snapshots, or Apache Iggy logs.
   - Compare campaign tags case-insensitively (`COLLATE NOCASE`) and strip `service_url` fields when importing portable `.satyasession` bundles.
