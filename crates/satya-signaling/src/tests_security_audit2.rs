//! Regression test suite for Security Audit #2 (PQC TLS 1.3, VaultCipher encryption at rest,
//! cross-session NPC composite isolation, admin/bridge revocation, webhook monotonicity, SSRF,
//! strict CSP, and external image blocking).

use crate::ai_client::is_ssrf_blocked_ip;
use crate::player_ai_api::validate_ai_player_service_url;
use crate::test_support::TestHarness;
use crate::tls::{pqc_crypto_provider, require_pqc_from_env};
use axum::http::StatusCode;
use satya_rules_book::format_inline_markdown;
use satya_schema::{
    AccountRole, MessageVisibility, SessionMode, SessionNpcEntry, SessionRole,
    TtrpgMechanicsEvent, sanitize_portrait_url, subjects,
};
use satya_session_store::{
    VaultCipher, query_session_npc_rows, upsert_session_npc_row,
};
use serde_json::json;
use sqlx::Row;
use std::net::IpAddr;
use std::sync::Mutex;

static TLS_ENV_MUTEX: Mutex<()> = Mutex::new(());

struct EnvRestoreGuard {
    key: &'static str,
    prev: Option<String>,
}

impl EnvRestoreGuard {
    fn set(key: &'static str, val: &str) -> Self {
        let prev = std::env::var(key).ok();
        // SAFETY: Serialized across tests in this module via `TLS_ENV_MUTEX`.
        unsafe { std::env::set_var(key, val) };
        Self { key, prev }
    }
}

impl Drop for EnvRestoreGuard {
    fn drop(&mut self) {
        // SAFETY: Serialized across tests in this module via `TLS_ENV_MUTEX`.
        unsafe {
            match &self.prev {
                Some(v) => std::env::set_var(self.key, v),
                None => std::env::remove_var(self.key),
            }
        }
    }
}

#[test]
fn pqc_tls_require_pqc_strips_classical_kx_groups() {
    let _lock = TLS_ENV_MUTEX.lock().expect("lock TLS env mutex");

    let default_provider = pqc_crypto_provider();
    assert_eq!(
        default_provider.kx_groups.first().map(|g| g.name()),
        Some(rustls::NamedGroup::X25519MLKEM768),
        "default provider must prioritize X25519MLKEM768"
    );
    assert!(
        default_provider.kx_groups.len() > 1,
        "default pq-preferred mode keeps classical fallback groups"
    );
    assert!(
        default_provider
            .cipher_suites
            .iter()
            .all(|cs| cs.version() == &rustls::version::TLS13),
        "only TLS 1.3 cipher suites may be enabled"
    );

    let _guard = EnvRestoreGuard::set("SATYA_TLS_REQUIRE_PQC", "1");
    assert!(require_pqc_from_env());
    let strict_provider = pqc_crypto_provider();
    assert!(
        !strict_provider.kx_groups.is_empty(),
        "strict PQC mode must retain X25519MLKEM768"
    );
    assert!(
        strict_provider
            .kx_groups
            .iter()
            .all(|g| g.name() == rustls::NamedGroup::X25519MLKEM768
                || format!("{:?}", g.name()).contains("MLKEM")),
        "SATYA_TLS_REQUIRE_PQC=1 must strip classical-only kx groups"
    );
}

#[test]
fn vault_cipher_aes256gcm_rotation_aad_and_tamper_rejection() {
    let disabled = VaultCipher::disabled();
    assert!(!disabled.is_enabled());
    assert_eq!(
        disabled
            .encrypt_field("gm_documents", "doc-1", "plain")
            .unwrap(),
        "plain"
    );

    let k1_secret = b"audit2-vault-master-key-k1-32bytes!!";
    let k2_secret = b"audit2-vault-master-key-k2-32bytes!!";
    let c1 = VaultCipher::from_keys("k1", k1_secret, &[]).expect("k1 cipher");
    assert!(c1.is_enabled());

    let enc = c1
        .encrypt_field("gm_documents", "doc-1", "Top Secret GM Note")
        .expect("encrypt");
    assert!(enc.starts_with("enc:v1:k1:"));
    assert!(!enc.contains("Top Secret"));
    assert_eq!(
        c1.decrypt_field("gm_documents", "doc-1", &enc)
            .expect("decrypt"),
        "Top Secret GM Note"
    );

    // Wrong row_id or table AAD must fail authentication
    assert!(c1.decrypt_field("gm_documents", "doc-2", &enc).is_err());
    assert!(c1.decrypt_field("gm_memories", "doc-1", &enc).is_err());

    // Tampered ciphertext must fail AEAD verification
    let mut tampered_bytes = enc.as_bytes().to_vec();
    let last = tampered_bytes.len() - 2;
    tampered_bytes[last] = if tampered_bytes[last] == b'A' {
        b'B'
    } else {
        b'A'
    };
    let tampered = String::from_utf8(tampered_bytes).unwrap();
    assert!(c1.decrypt_field("gm_documents", "doc-1", &tampered).is_err());

    // Legacy unencrypted plaintext passes through cleanly when reading
    assert_eq!(
        c1.decrypt_field("gm_documents", "doc-1", "legacy unencrypted body")
            .expect("legacy plaintext"),
        "legacy unencrypted body"
    );

    // Rotate active key to k2 while retaining k1 in previous keys
    let c2 = VaultCipher::from_keys("k2", k2_secret, &[("k1", k1_secret)]).expect("k2 cipher");
    assert_eq!(
        c2.decrypt_field("gm_documents", "doc-1", &enc)
            .expect("rotated cipher decrypts k1 envelope"),
        "Top Secret GM Note"
    );
    let enc_k2 = c2
        .encrypt_field("gm_documents", "doc-1", "Rotated Secret")
        .expect("encrypt k2");
    assert!(enc_k2.starts_with("enc:v1:k2:"));
    assert!(c1.decrypt_field("gm_documents", "doc-1", &enc_k2).is_err());
}

#[tokio::test]
async fn cross_session_npc_composite_pk_and_gm_only_mechanics_filtering() {
    let h = TestHarness::new("audit2_npc_iso").await;
    let (_, gm_a) = h
        .register_and_login("aud2_gm_a", "StrongPass-2026!", "GM Alpha", Some(AccountRole::Gm))
        .await;
    let (_, gm_b) = h
        .register_and_login("aud2_gm_b", "StrongPass-2026!", "GM Beta", Some(AccountRole::Gm))
        .await;
    let (_, player_a) = h
        .register_and_login(
            "aud2_player_a",
            "StrongPass-2026!",
            "Player Alpha",
            Some(AccountRole::User),
        )
        .await;

    h.create_session(&gm_a, "aud2-sess-a", "pw-alpha", SessionRole::Gm, false)
        .await;
    h.create_session(&gm_b, "aud2-sess-b", "pw-beta", SessionRole::Gm, false)
        .await;

    let pool = h.state.auth.db_pool();
    let npc_alpha = SessionNpcEntry {
        character_id: "dr_bandajara".to_string(),
        character_name: "Bandajara Alpha".to_string(),
        callsign_or_role: "Medic".to_string(),
        age_years: 42,
        public_summary: "Alpha summary".to_string(),
        apparent_condition: "Steady".to_string(),
        is_persistent: true,
        gm_secret_dossier: Some("Secret Alpha".to_string()),
        ..Default::default()
    };
    let npc_beta = SessionNpcEntry {
        character_id: "dr_bandajara".to_string(),
        character_name: "Bandajara Beta".to_string(),
        callsign_or_role: "Broker".to_string(),
        age_years: 44,
        public_summary: "Beta summary".to_string(),
        apparent_condition: "Guarded".to_string(),
        is_persistent: true,
        gm_secret_dossier: Some("Secret Beta".to_string()),
        ..Default::default()
    };

    upsert_session_npc_row(pool, "aud2-sess-a", "", &gm_a.user_id, &npc_alpha, 100)
        .await
        .expect("upsert alpha");
    upsert_session_npc_row(pool, "aud2-sess-b", "", &gm_b.user_id, &npc_beta, 200)
        .await
        .expect("upsert beta");

    // Both sessions keep their distinct NPC rows under the shared character_id
    let a_player_view = query_session_npc_rows(pool, "aud2-sess-a", Some(&gm_a.user_id), false)
        .await
        .expect("query alpha");
    assert_eq!(a_player_view.len(), 1);
    assert_eq!(a_player_view[0].character_name, "Bandajara Alpha");
    assert_eq!(a_player_view[0].gm_secret_dossier, None);

    let b_gm_view = query_session_npc_rows(pool, "aud2-sess-b", Some(&gm_b.user_id), true)
        .await
        .expect("query beta");
    assert_eq!(b_gm_view.len(), 1);
    assert_eq!(b_gm_view[0].character_name, "Bandajara Beta");
    assert_eq!(b_gm_view[0].gm_secret_dossier.as_deref(), Some("Secret Beta"));

    // GmOnly mechanics event is filtered out of player DB history replay
    let meta = h
        .state
        .storage
        .registry()
        .build_metadata(
            h.state.next_seq(),
            subjects::TTRPG_MECHANICS,
            1,
            "aud2-sess-a",
            SessionMode::Ttrpg,
        )
        .expect("build metadata");
    let mech = TtrpgMechanicsEvent::evaluate_satya_task(
        meta,
        gm_a.as_participant(SessionRole::Gm, Some("GM")),
        Vec::new(),
        "Stealth".to_string(),
        12,
        2,
        vec![4, 8],
        None,
        0,
        0.0,
    );
    h.state
        .auth
        .record_mechanics_event_to_db("aud2-sess-a", &mech, MessageVisibility::GmOnly)
        .await;

    let (_, player_mech) = h
        .state
        .auth
        .load_visible_events_from_db("aud2-sess-a", &player_a.user_id, SessionRole::Player, true)
        .await;
    assert!(
        player_mech.is_empty(),
        "Player must not see GmOnly mechanics events"
    );

    let (_, gm_mech) = h
        .state
        .auth
        .load_visible_events_from_db("aud2-sess-a", &gm_a.user_id, SessionRole::Gm, true)
        .await;
    assert_eq!(gm_mech.len(), 1);
}

#[tokio::test]
async fn last_admin_demotion_blocked_and_bridge_tokens_revoked_on_reset_or_demotion() {
    let h = TestHarness::new("audit2_admin_bridge").await;
    let (admin_auth, _admin_user) = h.authenticate("gm_sean", "satya-truth-2026").await;

    // Attempting to demote the sole remaining Admin account fails with 409 Conflict
    let (demote_self_status, demote_self_body) = h
        .json_request(
            "POST",
            "/api/admin/users/role",
            Some(&admin_auth.auth_token),
            Some(json!({ "username": "gm_sean", "account_role": "USER" })),
        )
        .await;
    assert_eq!(
        demote_self_status,
        StatusCode::CONFLICT,
        "demoting last Admin must be rejected: {}",
        String::from_utf8_lossy(&demote_self_body)
    );

    // Demoting a GM to User revokes active AI bridge tokens
    let (_gm2_auth, gm2_user) = h
        .register_and_login("aud2_gm_two", "StrongPass-2026!", "GM Two", Some(AccountRole::Gm))
        .await;
    let (bridge_tok_demote, _) = h
        .state
        .ai_agent_bridge
        .issue_token("aud2-bridge-1", &gm2_user.user_id, 600)
        .await;
    assert!(
        h.state
            .ai_agent_bridge
            .verify_token_any_session(&bridge_tok_demote)
            .await
            .is_some()
    );

    let (demote_gm_status, _) = h
        .json_request(
            "POST",
            "/api/admin/users/role",
            Some(&admin_auth.auth_token),
            Some(json!({ "username": "aud2_gm_two", "account_role": "USER" })),
        )
        .await;
    assert_eq!(demote_gm_status, StatusCode::OK);
    assert!(
        h.state
            .ai_agent_bridge
            .verify_token_any_session(&bridge_tok_demote)
            .await
            .is_none(),
        "demoting user to USER must revoke active AI bridge tokens"
    );

    // Completing password reset revokes active AI bridge tokens
    let rec_auth = h
        .state
        .auth
        .register_user_with_email(
            "aud2_rec_gm",
            "StrongPass-2026!",
            "Recovery GM",
            Some("aud2-rec@example.com"),
        )
        .await
        .expect("register_user_with_email");

    let (bridge_tok_reset, _) = h
        .state
        .ai_agent_bridge
        .issue_token("aud2-bridge-2", &rec_auth.user_id, 600)
        .await;
    assert!(
        h.state
            .ai_agent_bridge
            .verify_token_any_session(&bridge_tok_reset)
            .await
            .is_some()
    );

    let (req_st, _) = h
        .json_request(
            "POST",
            "/api/auth/recovery/request",
            None,
            Some(json!({ "identifier": "aud2-rec@example.com" })),
        )
        .await;
    assert_eq!(req_st, StatusCode::OK);

    let body_text: String = sqlx::query("SELECT body_text FROM email_outbox ORDER BY rowid DESC LIMIT 1")
        .fetch_one(h.state.auth.db_pool())
        .await
        .expect("outbox row")
        .try_get("body_text")
        .expect("body_text");
    let tok_start = body_text.find("satya_rst_").expect("reset token in email");
    let raw_rst: String = body_text[tok_start..]
        .split_whitespace()
        .next()
        .unwrap()
        .to_string();

    let (conf_st, _) = h
        .json_request(
            "POST",
            "/api/auth/recovery/confirm",
            None,
            Some(json!({ "token": raw_rst, "new_password": "BrandNew-StrongPass-2026!" })),
        )
        .await;
    assert_eq!(conf_st, StatusCode::OK);
    assert!(
        h.state
            .ai_agent_bridge
            .verify_token_any_session(&bridge_tok_reset)
            .await
            .is_none(),
        "completing password reset must revoke active AI bridge tokens"
    );
}

#[cfg(feature = "cloud")]
#[tokio::test]
async fn cloud_webhook_replay_and_out_of_order_protection() {
    use crate::billing::process_stripe_webhook_event;
    use satya_schema::{AccountEntitlementsResponse, PlanTier};

    let h = TestHarness::new("audit2_webhook_mono").await;
    h.state.auth.set_cloud_mode(true);
    let (gm_auth, _) = h.authenticate("host_elena", "satya-truth-2026").await;

    let upgrade_evt = json!({
        "id": "evt_aud2_upgrade_1",
        "type": "customer.subscription.updated",
        "created": 2_000_000_000_i64,
        "data": {
            "object": {
                "id": "sub_aud2_1",
                "status": "active",
                "current_period_end": 2_002_592_000_i64,
                "metadata": {
                    "username": "host_elena",
                    "plan_tier": "PRO"
                }
            }
        }
    });
    let first = process_stripe_webhook_event(&h.state, &upgrade_evt)
        .await
        .expect("first upgrade");
    assert_ne!(first["status"], "duplicate");

    // Replaying the exact event_id returns duplicate without reprocessing
    let replay = process_stripe_webhook_event(&h.state, &upgrade_evt)
        .await
        .expect("replay");
    assert_eq!(replay["status"], "duplicate");

    // Older out-of-order cancellation event must NOT downgrade newer PRO state
    let stale_cancel_evt = json!({
        "id": "evt_aud2_stale_cancel_1",
        "type": "customer.subscription.deleted",
        "created": 1_000_000_000_i64,
        "data": {
            "object": {
                "id": "sub_aud2_1",
                "status": "canceled",
                "metadata": {
                    "username": "host_elena",
                    "plan_tier": "PRO"
                }
            }
        }
    });
    let stale = process_stripe_webhook_event(&h.state, &stale_cancel_evt)
        .await
        .expect("stale event");
    assert_eq!(stale["status"], "stale_ignored");

    let (ent_st, ent): (_, AccountEntitlementsResponse) = h
        .get_json("/api/billing/entitlements", Some(&gm_auth.auth_token))
        .await;
    assert_eq!(ent_st, StatusCode::OK);
    assert_eq!(ent.plan_tier, PlanTier::Pro);
}

#[tokio::test]
async fn ssrf_csp_and_external_image_blocking() {
    // SSRF: IPv6-mapped metadata, NAT64, 6to4, self-port, and non-loopback origins blocked
    assert!(is_ssrf_blocked_ip(
        "::ffff:127.0.0.1".parse::<IpAddr>().unwrap(),
        false
    ));
    assert!(is_ssrf_blocked_ip(
        "::ffff:169.254.169.254".parse::<IpAddr>().unwrap(),
        true
    ));
    assert!(is_ssrf_blocked_ip(
        "64:ff9b::127.0.0.1".parse::<IpAddr>().unwrap(),
        true
    ));
    assert!(is_ssrf_blocked_ip(
        "2002:7f00:1::".parse::<IpAddr>().unwrap(),
        true
    ));
    assert!(validate_ai_player_service_url("http://127.0.0.1:3000", &[]).is_err());
    assert!(validate_ai_player_service_url("https://[::ffff:169.254.169.254]:8080", &[]).is_err());
    assert!(validate_ai_player_service_url("https://evil.example:8080", &[]).is_err());

    // CSP omits 'unsafe-eval' and keeps 'wasm-unsafe-eval' + frame-ancestors 'none'
    let h = TestHarness::new("audit2_csp_img").await;
    let resp = h
        .request(
            axum::http::Request::builder()
                .method("GET")
                .uri("/")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let csp = resp
        .headers()
        .get("content-security-policy")
        .and_then(|v| v.to_str().ok())
        .expect("CSP header present");
    assert!(csp.contains("'wasm-unsafe-eval'"));
    assert!(!csp.contains("'unsafe-eval'"));
    assert!(csp.contains("frame-ancestors 'none'"));

    // External image URLs blocked on token portraits and Markdown rendering
    assert_eq!(sanitize_portrait_url("https://evil.example/a.png"), None);
    assert_eq!(
        sanitize_portrait_url("/assets/hero.png"),
        Some("/assets/hero.png".to_string())
    );
    assert_eq!(
        sanitize_portrait_url("/docs-assets/hero.png"),
        Some("/docs-assets/hero.png".to_string())
    );

    let md_out = format_inline_markdown("![tracker](https://evil.example/pixel.png)");
    assert!(!md_out.contains("<img"));
    assert!(!md_out.contains("https://evil.example/pixel.png"));

    // Deeply nested Markdown does not panic / overflow stack
    let deep = format!("{}hi{}", "**".repeat(32), "**".repeat(32));
    let rendered = format_inline_markdown(&deep);
    assert!(rendered.contains("hi"));
}
