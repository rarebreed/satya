mod common;
use axum::{
    body::{Body, to_bytes},
    http::{HeaderMap, HeaderValue, Request, StatusCode, header},
};
use common::TestHarness;
use satya_schema::{
    AiGmProviderConfig, CharacterSheetRecord, GmMapUpdateRequest, GmMemoryCategory,
    GmMemoryNoteRecord, ImportSessionSnapshotRequest, ResumeSessionRequest, SaveCharacterRequest,
    SaveMapRequest, SessionHistorySnapshot, SessionMode, SessionRole, SessionSnapshotBundle,
    UpsertGmMemoryRequest,
};
use serde_json::json;
use sqlx::Row;
use tower::ServiceExt;

#[tokio::test]
async fn test_wave2_demo_seeding_disabled_uniform_login_error_and_password_policy() {
    let h = TestHarness::with_config("satya_sec_auth", |_, cfg| {
        cfg.auth.seed_demo_accounts = Some(false);
    })
    .await;
    let state = &h.state;
    let app = &h.app;

    // Demo accounts are NOT seeded when seed_demo_accounts = Some(false).
    assert!(
        state
            .auth
            .authenticate_user("gm_sean", "satya-truth-2026")
            .await
            .is_err()
    );

    // Registration rejects short passwords (< 8), oversized passwords (> 128), and invalid usernames.
    for (uname, pw, expected_status) in [
        ("ab", "strong-pass-1", StatusCode::BAD_REQUEST),
        ("bad user!", "strong-pass-1", StatusCode::BAD_REQUEST),
        ("valid_user", "short7", StatusCode::BAD_REQUEST),
        ("valid_user", &"a".repeat(129), StatusCode::BAD_REQUEST),
    ] {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/auth/register")
                    .header("Content-Type", "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&json!({
                            "username": uname,
                            "password": pw,
                            "display_name": "Sec Tester"
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), expected_status, "uname={uname}");
    }

    // Valid user registration works, and unknown user vs wrong password produce the exact same error.
    state
        .auth
        .register_user("alice_sec", "strong-pass-1", "Alice Sec")
        .await
        .unwrap();
    let err_unknown = state
        .auth
        .authenticate_user("no_such_user", "strong-pass-1")
        .await
        .unwrap_err()
        .to_string();
    let err_wrong_pw = state
        .auth
        .authenticate_user("alice_sec", "wrong-pass-1")
        .await
        .unwrap_err()
        .to_string();
    assert_eq!(err_unknown, "Invalid username or password");
    assert_eq!(err_wrong_pw, "Invalid username or password");
}

#[tokio::test]
async fn test_wave2_login_rate_limit_retry_after_and_xff_spoof_ignored() {
    let h = TestHarness::with_config("satya_sec_ratelimit", |_, cfg| {
        cfg.auth.seed_demo_accounts = Some(false);
        cfg.quotas.max_logins_per_username_per_min = 3;
        cfg.quotas.max_logins_per_ip_per_min = 100;
    })
    .await;
    let state = &h.state;
    let app = &h.app;

    state
        .auth
        .register_user("ratelimited_user", "strong-pass-1", "Rate Limited")
        .await
        .unwrap();

    // Even if client sends different X-Forwarded-For headers (trusted_proxy_hops == 0),
    // the per-username limiter kicks in and returns 429 + Retry-After.
    for i in 0..3 {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/auth/login")
                    .header("Content-Type", "application/json")
                    .header("X-Forwarded-For", format!("203.0.113.{}", i + 1))
                    .body(Body::from(
                        serde_json::to_vec(&json!({
                            "username": "ratelimited_user",
                            "password": "wrong-password"
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    }

    let resp4 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header("Content-Type", "application/json")
                .header("X-Forwarded-For", "203.0.113.99")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "username": "ratelimited_user",
                        "password": "wrong-password"
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp4.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(resp4.headers().get("retry-after").is_some());

    // Confirm extract_client_ip ignores X-Forwarded-For by default.
    let mut hdrs = HeaderMap::new();
    hdrs.insert("x-forwarded-for", HeaderValue::from_static("1.2.3.4"));
    let extracted = satya_signaling::rate_limit::extract_client_ip(
        &hdrs,
        Some("198.51.100.7".parse().unwrap()),
    );
    assert_eq!(extracted, "198.51.100.7");
}

#[tokio::test]
async fn test_wave2_token_expiry_logout_all_and_ws_ticket_origin_guards() {
    let h = TestHarness::with_config("satya_sec_tokens_ws", |_, cfg| {
        cfg.auth.seed_demo_accounts = Some(false);
    })
    .await;
    let state = &h.state;
    let app = &h.app;

    let reg1 = state
        .auth
        .register_user("tok_user", "strong-pass-1", "Token User")
        .await
        .unwrap();
    let login2 = state
        .auth
        .authenticate_user("tok_user", "strong-pass-1")
        .await
        .unwrap();
    let user = state
        .auth
        .verify_auth_token(&reg1.auth_token)
        .await
        .unwrap();
    let (join_tok, claims_participant, _) = state
        .auth
        .create_session_with_params(
            &user,
            satya_signaling::CreateSessionParams {
                session_id: "sec-ws-room",
                session_password: "room-pass",
                session_mode: SessionMode::Ttrpg,
                role: SessionRole::Gm,
                display_name_override: None,
                enable_ai_gm: false,
                campaign_id: None,
                title: None,
                is_discoverable: false,
                allow_join_requests: false,
            },
        )
        .await
        .unwrap();
    assert_eq!(claims_participant.user_id, user.user_id);

    // 1. Issue single-use WS ticket and verify missing/wrong/evil-origin rejection.
    let ticket_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/ws/ticket")
                .header("Authorization", format!("Bearer {}", reg1.auth_token))
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "kind": "session",
                        "join_token": join_tok,
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ticket_resp.status(), StatusCode::OK);
    let ticket_body: serde_json::Value =
        serde_json::from_slice(&to_bytes(ticket_resp.into_body(), usize::MAX).await.unwrap())
            .unwrap();
    let ticket = ticket_body["ticket"].as_str().unwrap().to_string();

    // Cross-origin upgrade attempt is rejected with 403 before consuming the ticket (or even with valid host).
    let evil_ws_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/ws/session?ticket={ticket}"))
                .header("Host", "127.0.0.1:3000")
                .header("Origin", "https://evil.example")
                .header("Connection", "upgrade")
                .header("Upgrade", "websocket")
                .header("Sec-WebSocket-Version", "13")
                .header("Sec-WebSocket-Key", "dGhlIHNhbXBsZSBub25jZQ==")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(evil_ws_resp.status(), StatusCode::FORBIDDEN);

    // Same-origin header verification passes `verify_ws_origin`.
    let mut same_origin_hdrs = HeaderMap::new();
    same_origin_hdrs.insert("host", HeaderValue::from_static("127.0.0.1:3000"));
    same_origin_hdrs.insert("origin", HeaderValue::from_static("http://127.0.0.1:3000"));
    assert!(satya_signaling::security::verify_ws_origin(&same_origin_hdrs).is_ok());

    // Direct ticket consumption succeeds once; replay returns 401.
    let (consumed_claims, _) = satya_signaling::ws::consume_ws_session_ticket(state, Some(&ticket))
        .await
        .expect("first WS ticket use should succeed");
    assert_eq!(consumed_claims.session_id, "sec-ws-room");
    let replay_err = satya_signaling::ws::consume_ws_session_ticket(state, Some(&ticket))
        .await
        .unwrap_err();
    assert_eq!(replay_err.0, StatusCode::UNAUTHORIZED);

    // 2. Expired join_token is rejected.
    {
        let mut jt_guard = state.auth.join_tokens.write().await;
        jt_guard.get_mut(&join_tok).unwrap().expires_at_us = 1;
    }
    assert!(state.auth.verify_join_token(&join_tok).await.is_none());

    // 3. POST /api/auth/logout-all revokes all active bearer tokens for that account.
    let logout_all_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/logout-all")
                .header("Authorization", format!("Bearer {}", reg1.auth_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(logout_all_resp.status(), StatusCode::OK);
    assert!(
        state
            .auth
            .verify_auth_token(&reg1.auth_token)
            .await
            .is_none()
    );
    assert!(
        state
            .auth
            .verify_auth_token(&login2.auth_token)
            .await
            .is_none()
    );

    // 4. Expired auth_token is rejected on verify.
    let login3 = state
        .auth
        .authenticate_user("tok_user", "strong-pass-1")
        .await
        .unwrap();
    {
        let token_hash = satya_session_store::hash_auth_token(&login3.auth_token);
        let mut at_guard = state.auth.auth_tokens.write().await;
        at_guard.get_mut(&token_hash).unwrap().expires_at_us = 1;
    }
    assert!(
        state
            .auth
            .verify_auth_token(&login3.auth_token)
            .await
            .is_none()
    );
}

#[tokio::test]
async fn test_wave2_security_headers_and_authenticated_maps_route() {
    let h = TestHarness::with_config("satya_sec_headers", |_, cfg| {
        cfg.auth.seed_demo_accounts = Some(false);
    })
    .await;
    let state = &h.state;
    let app = &h.app;

    let index_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(index_resp.status(), StatusCode::OK);
    let hdrs = index_resp.headers();
    assert_eq!(hdrs.get(header::X_CONTENT_TYPE_OPTIONS).unwrap(), "nosniff");
    assert_eq!(hdrs.get(header::X_FRAME_OPTIONS).unwrap(), "DENY");
    assert_eq!(hdrs.get(header::REFERRER_POLICY).unwrap(), "no-referrer");
    assert!(hdrs.get("permissions-policy").is_some());
    assert!(hdrs.get("cross-origin-opener-policy").is_some());
    assert!(hdrs.get("content-security-policy").is_some());
    assert_eq!(hdrs.get(header::CACHE_CONTROL).unwrap(), "no-cache");
    let index_html = String::from_utf8(
        to_bytes(index_resp.into_body(), 4 * 1024 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(!index_html.contains("__SATYA_PKG_VER__"));

    let pkg_js_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/pkg/satya_web.js")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    if pkg_js_resp.status() == StatusCode::OK {
        assert_eq!(
            pkg_js_resp.headers().get(header::CACHE_CONTROL).unwrap(),
            "no-cache"
        );
    }

    // Unauthenticated `/maps/*` is rejected with 401.
    let unauth_map = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/maps/sample.png")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth_map.status(), StatusCode::UNAUTHORIZED);

    // Authenticated traversal attempt returns 400.
    let reg = state
        .auth
        .register_user("map_reader", "strong-pass-1", "Map Reader")
        .await
        .unwrap();
    let trav_map = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/maps/..%2F..%2Fetc%2Fpasswd")
                .header("Authorization", format!("Bearer {}", reg.auth_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(trav_map.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_wave3_directory_privacy_join_request_discoverability_and_purge() {
    let h = TestHarness::with_config("satya_sec_privacy", |_, cfg| {
        cfg.auth.seed_demo_accounts = Some(false);
    })
    .await;
    let state = &h.state;
    let app = &h.app;

    let gm = state
        .auth
        .register_user("hidden_gm_owner", "strong-pass-1", "Hidden GM")
        .await
        .unwrap();
    let searcher = state
        .auth
        .register_user("searcher_user", "strong-pass-1", "Searcher")
        .await
        .unwrap();
    let hidden_user = state
        .auth
        .register_user("hidden_account_only", "strong-pass-1", "Hidden Account")
        .await
        .unwrap();

    // GM creates a private non-discoverable session.
    let gm_account = state.auth.verify_auth_token(&gm.auth_token).await.unwrap();
    state
        .auth
        .create_session_with_params(
            &gm_account,
            satya_signaling::auth::CreateSessionParams {
                session_id: "hidden-room",
                session_password: "secret-room-pw",
                session_mode: SessionMode::Ttrpg,
                role: SessionRole::Gm,
                display_name_override: None,
                enable_ai_gm: false,
                campaign_id: None,
                title: Some("Private Game".to_string()),
                is_discoverable: false,
                allow_join_requests: true,
            },
        )
        .await
        .unwrap();

    // Non-participant cannot submit a join request to a non-discoverable session (403).
    let jr_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/sessions/hidden-room/join-requests")
                .header("Authorization", format!("Bearer {}", searcher.auth_token))
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "requested_role": "PLAYER" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(jr_resp.status(), StatusCode::FORBIDDEN);

    // Directory search returns empty results for queries < 3 chars and wildcard-only strings.
    for query in ["ab", "%%%", "___"] {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri(format!(
                        "/api/directory/search?q={}",
                        query.replace('%', "%25")
                    ))
                    .header("Authorization", format!("Bearer {}", searcher.auth_token))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let q_body: serde_json::Value =
            serde_json::from_slice(&to_bytes(res.into_body(), usize::MAX).await.unwrap()).unwrap();
        assert_eq!(q_body["gms"].as_array().unwrap().len(), 0, "query={query}");
    }

    // Search for `hidden_account` (zero discoverable campaigns/sessions) is suppressed for others.
    let search_other = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/directory/search?q=hidden_account")
                .header("Authorization", format!("Bearer {}", searcher.auth_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(search_other.status(), StatusCode::OK);
    let body_other: serde_json::Value = serde_json::from_slice(
        &to_bytes(search_other.into_body(), usize::MAX)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(body_other["gms"].as_array().unwrap().len(), 0);

    // Search for own handle returns self.
    let search_self = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/directory/search?q=hidden_account")
                .header(
                    "Authorization",
                    format!("Bearer {}", hidden_user.auth_token),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(search_self.status(), StatusCode::OK);
    let body_self: serde_json::Value =
        serde_json::from_slice(&to_bytes(search_self.into_body(), usize::MAX).await.unwrap())
            .unwrap();
    assert_eq!(body_self["gms"].as_array().unwrap().len(), 1);

    // Non-persistent gm_memories + session_npcs purged when session is deleted.
    state
        .auth
        .upsert_session_gm_memory(
            "hidden-room",
            &gm.user_id,
            "Hidden GM",
            false,
            UpsertGmMemoryRequest {
                memory_id: Some("mem-ephemeral-1".to_string()),
                campaign_tag: None,
                category: GmMemoryCategory::SceneState,
                title: "Temp Note".to_string(),
                content: "Secret".to_string(),
                is_pinned: false,
                is_persistent: false,
            },
        )
        .await
        .unwrap();

    let del_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri("/api/sessions/hidden-room")
                .header("Authorization", format!("Bearer {}", gm.auth_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_resp.status(), StatusCode::OK);

    let mem_cnt: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM gm_memories WHERE memory_id = 'mem-ephemeral-1'")
            .fetch_one(state.auth.db_pool())
            .await
            .unwrap();
    assert_eq!(mem_cnt, 0);
}

#[tokio::test]
async fn test_wave3_fail_closed_service_token_ssrf_and_crlf_api_key_guards() {
    let h = TestHarness::with_config("satya_sec_ssrf", |_, cfg| {
        cfg.auth.seed_demo_accounts = Some(false);
        cfg.ai_gm.service_token = String::new();
        cfg.ai_gm.allow_dev_service_token_fallback = Some(false);
    })
    .await;
    let _state = &h.state;
    let app = &h.app;

    // Fail-closed: empty service_token + allow_dev_service_token_fallback = Some(false) rejects dev token.
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/gm/sessions/no-room/context")
                .header("Authorization", "Bearer satya_gm_secret_dev_token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    // BYOK API key CRLF injection guard.
    assert!(satya_signaling::security::validate_api_key_header_safe("sk-test\r\nEvil: 1").is_err());
    assert!(satya_signaling::security::validate_api_key_header_safe("sk-valid-key-123").is_ok());

    // BYOK SSRF guards.
    assert!(
        satya_signaling::security::validate_provider_base_url(
            "openai",
            "http://169.254.169.254/latest/meta-data",
            "http://127.0.0.1:11434",
            &[],
        )
        .is_err()
    );
    assert!(
        satya_signaling::security::validate_provider_base_url(
            "openai",
            "http://127.0.0.1:9000",
            "http://127.0.0.1:11434",
            &[],
        )
        .is_err()
    );
    assert!(
        satya_signaling::security::validate_provider_base_url(
            "openai",
            "https://api.openai.com/v1",
            "http://127.0.0.1:11434",
            &[],
        )
        .is_ok()
    );
    assert!(
        satya_signaling::security::validate_provider_base_url(
            "ollama",
            "http://127.0.0.1:11434",
            "http://127.0.0.1:11434",
            &[],
        )
        .is_ok()
    );

    // Self-port loopback SSRF guard for AI Player URLs.
    let port = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(3000);
    assert!(
        satya_signaling::player_ai_api::validate_ai_player_service_url(
            &format!("http://127.0.0.1:{port}"),
            &[],
        )
        .is_err()
    );
    assert!(
        satya_signaling::player_ai_api::validate_ai_player_service_url(
            "http://127.0.0.1:8091",
            &[]
        )
        .is_ok()
    );
}

#[tokio::test]
async fn test_wave4_path_traversal_unicode_panic_idor_observer_and_body_limit() {
    let h = TestHarness::with_config("satya_sec_wave4", |_, cfg| {
        cfg.auth.seed_demo_accounts = Some(false);
    })
    .await;
    let state = &h.state;
    let app = &h.app;

    let gm_a = state
        .auth
        .register_user("gm_wave4_a", "strong-pass-1", "GM A")
        .await
        .unwrap();
    let gm_b = state
        .auth
        .register_user("gm_wave4_b", "strong-pass-1", "GM B")
        .await
        .unwrap();
    let player_u = state
        .auth
        .register_user("player_wave4", "strong-pass-1", "Player W4")
        .await
        .unwrap();
    let gm_a_acc = state
        .auth
        .verify_auth_token(&gm_a.auth_token)
        .await
        .unwrap();
    let gm_b_acc = state
        .auth
        .verify_auth_token(&gm_b.auth_token)
        .await
        .unwrap();
    let player_acc = state
        .auth
        .verify_auth_token(&player_u.auth_token)
        .await
        .unwrap();

    // 1. Unicode 'İ' in HTML/media stripper must not panic.
    let (stripped, modified) = satya_signaling::gm_docs::strip_html_and_media_tags(
        "İstanbul <script>alert(1)</script> ok",
    );
    assert!(modified);
    assert!(stripped.contains("İstanbul"));
    assert!(!stripped.contains("alert"));

    // 2. Map Vault and Character Vault path traversal IDs are rejected with 400.
    let bad_map = GmMapUpdateRequest {
        map_id: "../../pwn".to_string(),
        ..Default::default()
    };
    let map_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/maps")
                .header("Authorization", format!("Bearer {}", gm_a.auth_token))
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&SaveMapRequest {
                        map: bad_map,
                        save_as_new: false,
                    })
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(map_res.status(), StatusCode::BAD_REQUEST);

    let bad_char = CharacterSheetRecord {
        character_id: "../../pwn".to_string(),
        character_name: "Trav".to_string(),
        ..Default::default()
    };
    let char_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters")
                .header("Authorization", format!("Bearer {}", gm_a.auth_token))
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&SaveCharacterRequest {
                        character: bad_char,
                        session_id: None,
                        bind_to_session: false,
                    })
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(char_res.status(), StatusCode::BAD_REQUEST);

    // 3. Cross-session GM memory IDOR: GM B cannot overwrite or delete GM A's memory_id.
    state
        .auth
        .create_session_with_params(
            &gm_a_acc,
            satya_signaling::CreateSessionParams {
                session_id: "room-a",
                session_password: "pw",
                session_mode: SessionMode::Ttrpg,
                role: SessionRole::Gm,
                display_name_override: None,
                enable_ai_gm: false,
                campaign_id: None,
                title: None,
                is_discoverable: false,
                allow_join_requests: false,
            },
        )
        .await
        .unwrap();
    state
        .auth
        .create_session_with_params(
            &gm_b_acc,
            satya_signaling::CreateSessionParams {
                session_id: "room-b",
                session_password: "pw",
                session_mode: SessionMode::Ttrpg,
                role: SessionRole::Gm,
                display_name_override: None,
                enable_ai_gm: false,
                campaign_id: None,
                title: None,
                is_discoverable: false,
                allow_join_requests: false,
            },
        )
        .await
        .unwrap();

    state
        .auth
        .upsert_session_gm_memory(
            "room-a",
            &gm_a.user_id,
            "GM A",
            false,
            UpsertGmMemoryRequest {
                memory_id: Some("mem-shared-probe".to_string()),
                campaign_tag: None,
                category: GmMemoryCategory::NpcSecret,
                title: "Owner A".to_string(),
                content: "Secret A".to_string(),
                is_pinned: false,
                is_persistent: true,
            },
        )
        .await
        .unwrap();

    assert!(
        state
            .auth
            .upsert_session_gm_memory(
                "room-b",
                &gm_b.user_id,
                "GM B",
                false,
                UpsertGmMemoryRequest {
                    memory_id: Some("mem-shared-probe".to_string()),
                    campaign_tag: None,
                    category: GmMemoryCategory::NpcSecret,
                    title: "Owner B Hijack".to_string(),
                    content: "Hijacked".to_string(),
                    is_pinned: false,
                    is_persistent: true,
                },
            )
            .await
            .is_err()
    );
    assert!(
        !state
            .auth
            .delete_session_gm_memory("room-b", Some(&gm_b.user_id), false, "mem-shared-probe")
            .await
            .unwrap()
    );
    let row = sqlx::query("SELECT title FROM gm_memories WHERE memory_id = 'mem-shared-probe'")
        .fetch_one(state.auth.db_pool())
        .await
        .unwrap();
    assert_eq!(row.try_get::<String, _>("title").unwrap(), "Owner A");

    // 4. Observer -> Player/GM escalation blocked on resume_session; AI player removal rejects human.
    state
        .auth
        .join_session(&player_acc, "room-a", "pw", SessionRole::Observer, None)
        .await
        .unwrap();
    assert!(
        state
            .auth
            .resume_session(
                &player_acc,
                &ResumeSessionRequest {
                    session_id: "room-a".to_string(),
                    session_password: Some("pw".to_string()),
                    join_token: None,
                    role: Some(SessionRole::Gm),
                    display_name: None,
                },
            )
            .await
            .is_err()
    );

    let rm_human_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!(
                    "/api/sessions/room-a/ai-players/{}",
                    player_u.user_id
                ))
                .header("Authorization", format!("Bearer {}", gm_a.auth_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rm_human_resp.status(), StatusCode::BAD_REQUEST);

    // 5. Snapshot import strips raw HTML from gm_memories and rejects oversized 8MiB+ HTTP bodies.
    let imported = state
        .auth
        .import_session_snapshot(
            &gm_a_acc,
            ImportSessionSnapshotRequest {
                bundle: SessionSnapshotBundle {
                    format_version: 1,
                    exported_at_us: 1,
                    session_id: "room-imported".to_string(),
                    session_mode: SessionMode::Ttrpg,
                    campaign_tag: "awakened".to_string(),
                    roster: Vec::new(),
                    active_map: None,
                    combat_tracker: None,
                    gm_documents: Vec::new(),
                    gm_memories: vec![GmMemoryNoteRecord {
                        memory_id: "mem-imp-1".to_string(),
                        session_id: "room-imported".to_string(),
                        campaign_tag: "room-imported".to_string(),
                        author_user_id: gm_a.user_id.clone(),
                        author_display_name: "GM A".to_string(),
                        category: GmMemoryCategory::SceneState,
                        title: "Scene".to_string(),
                        content: "Hello <img src=x onerror=alert(1)> world".to_string(),
                        is_pinned: false,
                        is_persistent: true,
                        updated_at_us: 1,
                    }],
                    session_characters: Vec::new(),
                    chat_events: Vec::new(),
                    mechanics_events: Vec::new(),
                    ai_players: Vec::new(),
                },
                session_id_override: Some("room-imported-sec".to_string()),
                session_password: "import-pw".to_string(),
                role: Some(SessionRole::Gm),
            },
        )
        .await
        .unwrap();
    assert!(imported.0.starts_with("join_"));
    let mem_content: String = sqlx::query_scalar(
        "SELECT content FROM gm_memories WHERE campaign_tag = 'room-imported-sec' LIMIT 1",
    )
    .fetch_one(state.auth.db_pool())
    .await
    .unwrap();
    assert!(!mem_content.contains("<img"));

    // Oversized body (> 8 MiB) rejected with 413 Payload Too Large.
    let big_body = vec![b'a'; 8 * 1024 * 1024 + 1024];
    let big_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header("Content-Type", "application/json")
                .body(Body::from(big_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(big_resp.status(), StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn test_account_recovery_email_username_reset_and_anti_enumeration() {
    let h = TestHarness::with_config("satya_sec_recovery", |_, cfg| {
        cfg.auth.seed_demo_accounts = Some(false);
        cfg.quotas.max_recovery_requests_per_ip_per_hour = 20;
        cfg.quotas.max_recovery_requests_per_identifier_per_hour = 3;
        cfg.quotas.max_recovery_requests_per_email_per_window = 2;
        cfg.quotas.recovery_email_window_mins = 60;
    })
    .await;
    let temp_dir = &h.temp_dir;
    let state = &h.state;
    let app = &h.app;

    let alice = state
        .auth
        .register_user_with_email(
            "alice_rec",
            "initial-pass-123",
            "Alice Rec",
            Some("alice@example.com"),
        )
        .await
        .unwrap();
    state
        .auth
        .register_user("bob_no_email", "initial-pass-123", "Bob NoEmail")
        .await
        .unwrap();

    // 1. Anti-enumeration: unknown email, unknown username, and user without email all return identical 200 OK and emit zero outbox rows.
    let mut expected_msg: Option<String> = None;
    for ident in [
        "missing@example.com",
        "no_such_user",
        "bob_no_email",
        "bad-email@",
    ] {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/auth/recovery/request")
                    .header("Content-Type", "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&json!({ "identifier": ident })).unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "ident={ident}");
        let body: serde_json::Value =
            serde_json::from_slice(&to_bytes(resp.into_body(), 64 * 1024).await.unwrap()).unwrap();
        assert_eq!(body["status"], "accepted");
        let msg = body["message"].as_str().unwrap().to_string();
        if let Some(ref prev) = expected_msg {
            assert_eq!(&msg, prev);
        } else {
            expected_msg = Some(msg);
        }
    }
    let outbox_before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM email_outbox")
        .fetch_one(state.auth.db_pool())
        .await
        .unwrap();
    assert_eq!(outbox_before, 0);

    // 2. Request recovery by email (1st email for alice@example.com) -> emits outbox email with @alice_rec & reset token; DB stores only SHA-256 hash.
    let resp_email = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/recovery/request")
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "identifier": "ALICE@EXAMPLE.COM" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_email.status(), StatusCode::OK);
    let body_email: serde_json::Value =
        serde_json::from_slice(&to_bytes(resp_email.into_body(), 64 * 1024).await.unwrap())
            .unwrap();
    assert_eq!(
        body_email["message"].as_str().unwrap(),
        expected_msg.as_deref().unwrap()
    );

    let outbox_row = sqlx::query(
        "SELECT to_email, subject, body_text FROM email_outbox ORDER BY rowid DESC LIMIT 1",
    )
    .fetch_one(state.auth.db_pool())
    .await
    .unwrap();
    let to_email: String = outbox_row.try_get("to_email").unwrap();
    let subject: String = outbox_row.try_get("subject").unwrap();
    let body_text: String = outbox_row.try_get("body_text").unwrap();
    assert_eq!(to_email, "alice@example.com");
    assert!(subject.contains("Account Recovery"));
    assert!(body_text.contains("@alice_rec"));
    let tok_start = body_text.find("satya_rst_").expect("missing reset token");
    let raw_token_1: String = body_text[tok_start..]
        .split_whitespace()
        .next()
        .unwrap()
        .to_string();
    assert!(body_text.contains(&format!("?reset_token={raw_token_1}")));

    let stored_hash: String = sqlx::query_scalar(
        "SELECT token_hash FROM password_reset_tokens WHERE user_id = ?1 AND used_at_us IS NULL",
    )
    .bind(&alice.user_id)
    .fetch_one(state.auth.db_pool())
    .await
    .unwrap();
    assert_ne!(stored_hash, raw_token_1);
    assert_eq!(
        stored_hash,
        satya_session_store::sha256_hex(raw_token_1.as_bytes())
    );

    // 3. Request recovery by @username (2nd email for alice@example.com, hits per-email cap=2) -> invalidates token_1 and issues raw_token_2.
    let resp_uname = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/recovery/request")
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "identifier": "@alice_rec" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_uname.status(), StatusCode::OK);
    let body_text_2: String =
        sqlx::query_scalar("SELECT body_text FROM email_outbox ORDER BY rowid DESC LIMIT 1")
            .fetch_one(state.auth.db_pool())
            .await
            .unwrap();
    let tok_start_2 = body_text_2.find("satya_rst_").unwrap();
    let raw_token_2: String = body_text_2[tok_start_2..]
        .split_whitespace()
        .next()
        .unwrap()
        .to_string();
    assert_ne!(raw_token_1, raw_token_2);

    // 3b. Persistent per-email window cap (max_recovery_requests_per_email_per_window = 2):
    // A 3rd request via a different alias ("alice_rec") still returns uniform 200 OK,
    // does NOT queue a 3rd email, and does NOT invalidate raw_token_2 (DoS protection).
    let resp_email_cap = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/recovery/request")
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "identifier": "alice_rec" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_email_cap.status(), StatusCode::OK);
    let outbox_count_after_cap: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM email_outbox")
        .fetch_one(state.auth.db_pool())
        .await
        .unwrap();
    assert_eq!(outbox_count_after_cap, 2);

    // Superseded token_1 must fail.
    let fail_superseded = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/recovery/confirm")
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "token": raw_token_1,
                        "new_password": "new-strong-pass-1"
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(fail_superseded.status(), StatusCode::BAD_REQUEST);

    // 4. Weak password fails 400 WITHOUT consuming raw_token_2.
    let weak_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/recovery/confirm")
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "token": raw_token_2,
                        "new_password": "short"
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(weak_resp.status(), StatusCode::BAD_REQUEST);

    // 5. Valid password reset with raw_token_2 (still intact after email cap block!) succeeds,
    // returns username, revokes prior bearer token, invalidates old password, and enables new login.
    let ok_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/recovery/confirm")
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "token": raw_token_2,
                        "new_password": "new-strong-pass-99"
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_resp.status(), StatusCode::OK);
    let ok_body: serde_json::Value =
        serde_json::from_slice(&to_bytes(ok_resp.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(ok_body["status"], "reset");
    assert_eq!(ok_body["username"], "alice_rec");

    // Prior bearer token must now be revoked.
    let me_after = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/auth/me")
                .header("Authorization", format!("Bearer {}", alice.auth_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(me_after.status(), StatusCode::UNAUTHORIZED);

    // Old password fails; new password succeeds.
    assert!(
        state
            .auth
            .authenticate_user("alice_rec", "initial-pass-123")
            .await
            .is_err()
    );
    assert!(
        state
            .auth
            .authenticate_user("alice_rec", "new-strong-pass-99")
            .await
            .is_ok()
    );

    // Replaying consumed raw_token_2 fails.
    let replay_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/recovery/confirm")
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "token": raw_token_2,
                        "new_password": "another-pass-99"
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(replay_resp.status(), StatusCode::BAD_REQUEST);

    // 6. Rate limiting on identifier spray (2 already sent for alice_rec; 3rd succeeds, 4th returns 429).
    let req3 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/recovery/request")
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "identifier": "alice_rec" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(req3.status(), StatusCode::OK);
    let req4 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/recovery/request")
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "identifier": "alice_rec" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(req4.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(req4.headers().get("retry-after").is_some());

    // 7. Verify dedicated `account-security` Iggy topic recorded and flushed events with zero plaintext secrets/emails/tokens.
    let metrics = state.storage.metrics_snapshot().await;
    let sec_metric = metrics
        .iter()
        .find(|m| m.topic == satya_schema::topics::ACCOUNT_SECURITY)
        .expect("account-security topic missing from metrics");
    assert!(
        sec_metric.total_messages_ingested >= 10,
        "expected >= 10 account-security events, got {}",
        sec_metric.total_messages_ingested
    );
    assert!(sec_metric.flushed_batches_count >= 1);

    let sec_topic_dir = temp_dir
        .join("data")
        .join("topics")
        .join("account-security");
    assert!(
        sec_topic_dir.exists(),
        "account-security topic directory missing"
    );
    let mut stack = vec![sec_topic_dir];
    let mut inspected_files = 0usize;
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.is_file() {
                let bytes = std::fs::read(&path).unwrap();
                let lossy = String::from_utf8_lossy(&bytes);
                assert!(
                    !lossy.contains("satya_rst_"),
                    "plaintext reset token leaked into {}",
                    path.display()
                );
                assert!(
                    !lossy.contains("alice@example.com"),
                    "plaintext email leaked into {}",
                    path.display()
                );
                assert!(
                    !lossy.contains("new-strong-pass-99"),
                    "plaintext password leaked into {}",
                    path.display()
                );
                inspected_files += 1;
            }
        }
    }
    assert!(
        inspected_files >= 1,
        "expected flushed .avro files under account-security"
    );
}

#[tokio::test]
async fn test_phase1_hashed_256bit_tokens_legacy_migration_and_zeroized_byok_debug() {
    let h = TestHarness::with_config("satya_phase1_tokens", |_, cfg| {
        cfg.auth.seed_demo_accounts = Some(false);
    })
    .await;
    let state = &h.state;
    let app = &h.app;

    // 1. Register -> 256-bit raw token returned, SHA-256 hash persisted in SQLite.
    let reg = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/register")
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "username": "pqc_gm",
                        "password": "strong-pass-value-1",
                        "display_name": "PQC GM"
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reg.status(), StatusCode::OK);
    let reg_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(reg.into_body(), 1024 * 1024).await.unwrap()).unwrap();
    let raw_tok = reg_json["auth_token"].as_str().unwrap().to_string();
    assert!(raw_tok.starts_with("satya_tok_"));
    assert!(
        raw_tok.len() >= 53,
        "expected 256-bit token, got {}",
        raw_tok.len()
    );

    let expected_hash = satya_session_store::hash_auth_token(&raw_tok);
    let stored_tokens: Vec<String> = sqlx::query_scalar("SELECT token FROM auth_tokens")
        .fetch_all(state.auth.db_pool())
        .await
        .unwrap();
    assert!(stored_tokens.contains(&expected_hash));
    assert!(!stored_tokens.contains(&raw_tok));

    // 2. Session join_token & WS ticket have 256-bit entropy.
    let create_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/sessions/create")
                .header("Authorization", format!("Bearer {raw_tok}"))
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "session_id": "pqc-room-1",
                        "session_password": "room-password-1",
                        "session_mode": "TTRPG",
                        "role": "GM",
                        "display_name": null,
                        "enable_ai_gm": true
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_resp.status(), StatusCode::OK);
    let create_json: serde_json::Value = serde_json::from_slice(
        &to_bytes(create_resp.into_body(), 1024 * 1024)
            .await
            .unwrap(),
    )
    .unwrap();
    let join_tok = create_json["join_token"].as_str().unwrap();
    assert!(join_tok.starts_with("join_") && join_tok.len() >= 48);

    let tick_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/ws/ticket")
                .header("Authorization", format!("Bearer {raw_tok}"))
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "kind": "session",
                        "join_token": join_tok
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tick_resp.status(), StatusCode::OK);
    let tick_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(tick_resp.into_body(), 1024 * 1024).await.unwrap())
            .unwrap();
    let ws_ticket = tick_json["ticket"].as_str().unwrap();
    assert!(ws_ticket.starts_with("wst_") && ws_ticket.len() >= 47);

    // 3. Zeroized BYOK vault redacts Debug output.
    let user_id = reg_json["user_id"].as_str().unwrap();
    state
        .auth
        .configure_session_ai_gm(
            "pqc-room-1",
            user_id,
            AiGmProviderConfig {
                provider: satya_schema::AiProviderKind::OpenAi,
                model_id: "gpt-4o-mini".to_string(),
                vision_model_id: None,
                temperature: 0.4,
                persona_id: "harsh-reality-arbiter".to_string(),
                base_url: None,
                api_key: Some("sk-super-secret-byok-987654".to_string()),
                clear_api_key: false,
            },
        )
        .await
        .unwrap();
    let (_, vault_opt) = state
        .auth
        .get_session_gm_context("pqc-room-1")
        .await
        .unwrap();
    let vault = vault_opt.unwrap();
    let dbg = format!("{vault:?}");
    assert!(dbg.contains("[REDACTED]"));
    assert!(!dbg.contains("sk-super-secret-byok-987654"));

    // 4. Legacy plaintext `satya_tok_*` rows in SQLite are migrated to SHA-256 hash on startup.
    let legacy_raw = "satya_tok_legacy_plain_row_123456";
    let now_us = chrono::Utc::now().timestamp_micros();
    sqlx::query(
        "INSERT INTO auth_tokens (token, user_id, created_at_us, expires_at_us) VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(legacy_raw)
    .bind(user_id)
    .bind(now_us)
    .bind(now_us + 3_600_000_000)
    .execute(state.auth.db_pool())
    .await
    .unwrap();

    let reloaded =
        satya_session_store::AuthAndSessionManager::new(&h.temp_dir, &state.storage.config().auth)
            .await
            .unwrap();
    assert!(reloaded.verify_auth_token(legacy_raw).await.is_some());
    let after_rows: Vec<String> = sqlx::query_scalar("SELECT token FROM auth_tokens")
        .fetch_all(reloaded.db_pool())
        .await
        .unwrap();
    assert!(!after_rows.contains(&legacy_raw.to_string()));
    assert!(after_rows.contains(&satya_session_store::hash_auth_token(legacy_raw)));
}

#[tokio::test]
async fn test_phase1_httponly_cookie_auth_and_csrf_protection() {
    let h = TestHarness::with_config("satya_phase1_cookies", |_, cfg| {
        cfg.auth.seed_demo_accounts = Some(false);
    })
    .await;
    let app = &h.app;

    // 1. Register sets HttpOnly SameSite=Lax cookie.
    let reg = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/register")
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "username": "cookie_user",
                        "password": "strong-pass-cookie-1",
                        "display_name": "Cookie User"
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reg.status(), StatusCode::OK);
    let set_cookie = reg
        .headers()
        .get(header::SET_COOKIE)
        .expect("missing Set-Cookie header")
        .to_str()
        .unwrap()
        .to_string();
    assert!(set_cookie.contains("satya_session=satya_tok_"));
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Lax"));
    assert!(set_cookie.contains("Path=/"));
    assert!(!set_cookie.contains("Max-Age="));
    assert!(!set_cookie.contains("Expires="));

    let secure_cookie = satya_signaling::api_auth::build_auth_cookie_header("satya_tok_test", true);
    let secure_cookie_str = secure_cookie.to_str().unwrap();
    assert!(secure_cookie_str.contains("; Secure"));
    assert!(!secure_cookie_str.contains("Max-Age="));
    assert!(!secure_cookie_str.contains("Expires="));

    let login = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "username": "cookie_user",
                        "password": "strong-pass-cookie-1"
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login.status(), StatusCode::OK);
    let login_cookie = login
        .headers()
        .get(header::SET_COOKIE)
        .expect("missing login Set-Cookie header")
        .to_str()
        .unwrap()
        .to_string();
    assert!(login_cookie.contains("satya_session=satya_tok_"));
    assert!(login_cookie.contains("HttpOnly"));
    assert!(!login_cookie.contains("Max-Age="));
    assert!(!login_cookie.contains("Expires="));

    let cookie_pair = login_cookie.split(';').next().unwrap().to_string();

    // 2. GET /api/auth/me with HttpOnly cookie succeeds and does NOT echo auth_token back into JS.
    let me_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/auth/me")
                .header(header::COOKIE, &cookie_pair)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(me_resp.status(), StatusCode::OK);
    let me_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(me_resp.into_body(), 1024 * 1024).await.unwrap()).unwrap();
    assert_eq!(me_json["username"], "cookie_user");
    assert_eq!(me_json["auth_token"], "");

    // 3. Mutating POST with cookie and NO X-Satya-Requested-With fails with 403 CSRF error.
    let csrf_missing = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/ws/ticket")
                .header(header::COOKIE, &cookie_pair)
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "kind": "notifications" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(csrf_missing.status(), StatusCode::FORBIDDEN);

    // 4. Cross-origin mutating POST with cookie fails with 403 even with CSRF header.
    let cross_origin = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/ws/ticket")
                .header(header::COOKIE, &cookie_pair)
                .header("X-Satya-Requested-With", "1")
                .header(header::HOST, "app.satya.example")
                .header(header::ORIGIN, "https://evil.example")
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "kind": "notifications" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cross_origin.status(), StatusCode::FORBIDDEN);

    // 5. Same-origin mutating POST with cookie + X-Satya-Requested-With succeeds.
    let valid_post = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/ws/ticket")
                .header(header::COOKIE, &cookie_pair)
                .header("X-Satya-Requested-With", "1")
                .header(header::HOST, "app.satya.example")
                .header(header::ORIGIN, "https://app.satya.example")
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "kind": "notifications" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(valid_post.status(), StatusCode::OK);

    // 5b. HTTP/2 `:authority` (no Host header) over HTTPS with matching Origin succeeds, including :443 normalization.
    let h2_same_origin = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("https://192.168.1.50:3000/api/ws/ticket")
                .header(header::COOKIE, &cookie_pair)
                .header("X-Satya-Requested-With", "1")
                .header(header::ORIGIN, "https://192.168.1.50:3000")
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "kind": "notifications" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(h2_same_origin.status(), StatusCode::OK);

    let h2_default_port = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("https://app.satya.example:443/api/ws/ticket")
                .header(header::COOKIE, &cookie_pair)
                .header("X-Satya-Requested-With", "1")
                .header(header::ORIGIN, "https://app.satya.example")
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "kind": "notifications" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(h2_default_port.status(), StatusCode::OK);

    let h2_cross_origin = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("https://192.168.1.50:3000/api/ws/ticket")
                .header(header::COOKIE, &cookie_pair)
                .header("X-Satya-Requested-With", "1")
                .header(header::ORIGIN, "https://evil.example")
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "kind": "notifications" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(h2_cross_origin.status(), StatusCode::FORBIDDEN);
    let h2_cross_body = String::from_utf8(
        to_bytes(h2_cross_origin.into_body(), 1024 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(h2_cross_body.contains("Cross-origin request rejected"));

    // 6. Logout via cookie clears Set-Cookie (Max-Age=0) and revokes the token.
    let logout_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/logout")
                .header(header::COOKIE, &cookie_pair)
                .header("X-Satya-Requested-With", "1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(logout_resp.status(), StatusCode::OK);
    let cleared = logout_resp
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap();
    assert!(cleared.contains("satya_session=;"));
    assert!(cleared.contains("Max-Age=0"));

    let me_after = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/auth/me")
                .header(header::COOKIE, &cookie_pair)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(me_after.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_phase2_ai_agent_bridge_session_isolation_and_turn_dispatch() {
    let h = TestHarness::with_config("satya_phase2_bridge", |_, cfg| {
        cfg.auth.seed_demo_accounts = Some(false);
        // Intentionally point service_url to an unreachable port to prove bridge dispatch intercepts it.
        cfg.ai_gm.service_url = "http://127.0.0.1:59997".to_string();
        cfg.ai_gm.fail_fast_when_offline = true;
    })
    .await;
    let state = &h.state;
    let app = &h.app;

    let gm_a = state
        .auth
        .register_user("bridge_gm_a", "strong-pass-a-1", "Bridge GM A")
        .await
        .unwrap();
    let gm_b = state
        .auth
        .register_user("bridge_gm_b", "strong-pass-b-1", "Bridge GM B")
        .await
        .unwrap();
    let player_a = state
        .auth
        .register_user("bridge_player_a", "strong-pass-p-1", "Bridge Player A")
        .await
        .unwrap();

    for (gm_tok, sid) in [
        (&gm_a.auth_token, "bridge-sess-a"),
        (&gm_b.auth_token, "bridge-sess-b"),
    ] {
        let cr = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/sessions/create")
                    .header("Authorization", format!("Bearer {gm_tok}"))
                    .header("Content-Type", "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&json!({
                            "session_id": sid,
                            "session_password": "room-pw-1",
                            "session_mode": "TTRPG",
                            "role": "GM",
                            "display_name": null,
                            "enable_ai_gm": true
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cr.status(), StatusCode::OK);
    }

    // Player joins bridge-sess-a and cannot mint a bridge token (403).
    let pj = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/sessions/join")
                .header("Authorization", format!("Bearer {}", player_a.auth_token))
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "session_id": "bridge-sess-a",
                        "session_password": "room-pw-1",
                        "role": "PLAYER",
                        "display_name": null
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pj.status(), StatusCode::OK);

    let player_mint = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/sessions/bridge-sess-a/ai-agent/token")
                .header("Authorization", format!("Bearer {}", player_a.auth_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(player_mint.status(), StatusCode::FORBIDDEN);

    // GM A mints a session-scoped agent token for bridge-sess-a.
    let mint_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/sessions/bridge-sess-a/ai-agent/token")
                .header("Authorization", format!("Bearer {}", gm_a.auth_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(mint_resp.status(), StatusCode::OK);
    let mint_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(mint_resp.into_body(), 1024 * 1024).await.unwrap())
            .unwrap();
    let agent_tok = mint_json["token"].as_str().unwrap().to_string();
    assert!(agent_tok.starts_with("satya_agent_") && agent_tok.len() >= 55);

    // Token A accesses bridge-sess-a GM endpoints -> 200 OK.
    let ctx_a = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/gm/sessions/bridge-sess-a/context")
                .header("Authorization", format!("Bearer {agent_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ctx_a.status(), StatusCode::OK);

    // Token A CANNOT access bridge-sess-b GM endpoints -> 403 Forbidden.
    let ctx_b = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/gm/sessions/bridge-sess-b/context")
                .header("Authorization", format!("Bearer {agent_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ctx_b.status(), StatusCode::FORBIDDEN);

    let chat_b = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/gm/sessions/bridge-sess-b/chat")
                .header("Authorization", format!("Bearer {agent_tok}"))
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "visibility": "PUBLIC",
                        "body": "hijack attempt"
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(chat_b.status(), StatusCode::FORBIDDEN);

    // Connected bridge socket receives TURN_TRIGGER without dialing HTTP service_url.
    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(8);
    let (cancel_tx, _cancel_rx) = tokio::sync::oneshot::channel::<()>();
    let _conn_id = state
        .ai_agent_bridge
        .register_socket("bridge-sess-a", tx, cancel_tx)
        .await;

    let status_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/sessions/bridge-sess-a/ai-agent/status")
                .header("Authorization", format!("Bearer {}", gm_a.auth_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(status_resp.status(), StatusCode::OK);
    let status_json: serde_json::Value = serde_json::from_slice(
        &to_bytes(status_resp.into_body(), 1024 * 1024)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(status_json["has_token"], true);
    assert_eq!(status_json["connected"], true);

    let (ctx, _) = state
        .auth
        .get_session_gm_context("bridge-sess-a")
        .await
        .unwrap();
    let ai_gm_part = ctx.ai_gm_participant.unwrap();
    let player_part = ctx
        .roster
        .iter()
        .find(|p| p.user_id == player_a.user_id)
        .unwrap()
        .clone();
    satya_signaling::gm_api::trigger_ai_gm_chat_reply(
        state,
        satya_signaling::gm_api::AiGmTurnTrigger {
            session_id: "bridge-sess-a",
            session_mode: SessionMode::Ttrpg,
            ai_gm: &ai_gm_part,
            triggering_player: &player_part,
            trigger_event_id: "ev-bridge-1",
            trigger_kind: satya_schema::AiTurnTriggerKind::Chat,
            visibility: satya_schema::MessageVisibility::Public,
            channel_context: Some(satya_schema::ChannelContext::InCharacter),
            context_text: "I inspect the vault door.",
            roster: &ctx.roster,
        },
    )
    .await;

    let pushed = rx
        .recv()
        .await
        .expect("expected TURN_TRIGGER frame on bridge");
    let pushed_json: serde_json::Value = serde_json::from_str(&pushed).unwrap();
    assert_eq!(pushed_json["type"], "TURN_TRIGGER");
    assert_eq!(pushed_json["payload"]["session_id"], "bridge-sess-a");
    assert_eq!(pushed_json["payload"]["trigger_event_id"], "ev-bridge-1");

    // Revoking the token immediately rejects subsequent GM requests (401).
    let del_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri("/api/sessions/bridge-sess-a/ai-agent/token")
                .header("Authorization", format!("Bearer {}", gm_a.auth_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_resp.status(), StatusCode::OK);

    let ctx_after = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/gm/sessions/bridge-sess-a/context")
                .header("Authorization", format!("Bearer {agent_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ctx_after.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_phase2_byok_guardrails_pause_cooldown_turn_and_spend_caps() {
    let h = TestHarness::with_config("satya_phase2_guardrails", |_, cfg| {
        cfg.auth.seed_demo_accounts = Some(false);
    })
    .await;
    let state = &h.state;
    let app = &h.app;

    let gm = state
        .auth
        .register_user("guard_gm", "strong-pass-g-1", "Guard GM")
        .await
        .unwrap();
    let player = state
        .auth
        .register_user("guard_player", "strong-pass-p-1", "Guard Player")
        .await
        .unwrap();

    let cr = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/sessions/create")
                .header("Authorization", format!("Bearer {}", gm.auth_token))
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "session_id": "guard-room-1",
                        "session_password": "room-pw-1",
                        "session_mode": "TTRPG",
                        "role": "GM",
                        "display_name": null,
                        "enable_ai_gm": true
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cr.status(), StatusCode::OK);

    // 1. Pause switch blocks dispatches.
    let pause_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/sessions/guard-room-1/gm-config/guardrails")
                .header("Authorization", format!("Bearer {}", gm.auth_token))
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "paused": true })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pause_resp.status(), StatusCode::OK);
    assert_eq!(
        state
            .ai_guardrails
            .check_and_record_turn("guard-room-1", &player.user_id, false, true)
            .await,
        Err(satya_signaling::gm_guardrails::AiGmGuardrailBlock::Paused)
    );

    // 2. Unpause + set max_turns=2, cooldown=60s, max_spend=0.50 USD.
    let cfg_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/sessions/guard-room-1/gm-config/guardrails")
                .header("Authorization", format!("Bearer {}", gm.auth_token))
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "paused": false,
                        "per_player_cooldown_secs": 60,
                        "max_turns_per_session": 2,
                        "max_spend_usd": 0.50
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cfg_resp.status(), StatusCode::OK);

    // First player trigger succeeds; immediate second player trigger hits cooldown.
    assert!(
        state
            .ai_guardrails
            .check_and_record_turn("guard-room-1", &player.user_id, false, true)
            .await
            .is_ok()
    );
    assert!(matches!(
        state
            .ai_guardrails
            .check_and_record_turn("guard-room-1", &player.user_id, false, true)
            .await,
        Err(satya_signaling::gm_guardrails::AiGmGuardrailBlock::PlayerCooldown { .. })
    ));

    // GM (orchestrator) bypasses player cooldown and uses turn 2, then turn 3 hits TurnCapReached.
    assert!(
        state
            .ai_guardrails
            .check_and_record_turn("guard-room-1", &gm.user_id, true, true)
            .await
            .is_ok()
    );
    assert_eq!(
        state
            .ai_guardrails
            .check_and_record_turn("guard-room-1", &gm.user_id, true, true)
            .await,
        Err(satya_signaling::gm_guardrails::AiGmGuardrailBlock::TurnCapReached { limit: 2 })
    );

    // 3. Raise turn cap, record 0.60 USD spend -> SpendCapReached blocks turn.
    let raise_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/sessions/guard-room-1/gm-config/guardrails")
                .header("Authorization", format!("Bearer {}", gm.auth_token))
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "max_turns_per_session": 100 })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(raise_resp.status(), StatusCode::OK);
    state
        .ai_guardrails
        .record_spend_usd("guard-room-1", 0.60, true)
        .await;
    assert!(matches!(
        state
            .ai_guardrails
            .check_and_record_turn("guard-room-1", &gm.user_id, true, true)
            .await,
        Err(satya_signaling::gm_guardrails::AiGmGuardrailBlock::SpendCapReached { .. })
    ));
}

#[tokio::test]
async fn test_phase3_ice_servers_endpoint_requires_membership_and_defaults_to_stun() {
    let h = TestHarness::with_config("satya_phase3_ice", |_, cfg| {
        cfg.auth.seed_demo_accounts = Some(false);
    })
    .await;
    let state = &h.state;
    let app = &h.app;

    let gm = state
        .auth
        .register_user("ice_gm", "strong-pass-ice-1", "ICE GM")
        .await
        .unwrap();
    let outsider = state
        .auth
        .register_user("ice_outsider", "strong-pass-ice-2", "ICE Outsider")
        .await
        .unwrap();

    let cr = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/sessions/create")
                .header("Authorization", format!("Bearer {}", gm.auth_token))
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "session_id": "ice-room-1",
                        "session_password": "room-pw-1",
                        "session_mode": "TTRPG",
                        "role": "GM",
                        "display_name": null,
                        "enable_ai_gm": false
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cr.status(), StatusCode::OK);

    // 1. Unauthenticated request -> 401.
    let unauth = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/sessions/ice-room-1/ice-servers")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    // 2. Authenticated non-member -> 403.
    let non_member = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/sessions/ice-room-1/ice-servers")
                .header("Authorization", format!("Bearer {}", outsider.auth_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(non_member.status(), StatusCode::FORBIDDEN);

    // 3. Session member -> 200 with STUN-only defaults and 360p portrait cap.
    let ok_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/sessions/ice-room-1/ice-servers")
                .header("Authorization", format!("Bearer {}", gm.auth_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_resp.status(), StatusCode::OK);
    let body: satya_schema::SessionIceServersResponse =
        serde_json::from_slice(&to_bytes(ok_resp.into_body(), 1024 * 1024).await.unwrap()).unwrap();
    assert_eq!(body.session_id, "ice-room-1");
    assert!(!body.turn_available);
    assert!(!body.relay_only_supported);
    assert!(body.ip_disclosure_required);
    assert_eq!(body.recommended_video_max_width, 480);
    assert_eq!(body.recommended_video_max_height, 360);
    assert_eq!(body.recommended_video_max_fps, 18);
    assert_eq!(body.recommended_video_max_bitrate_bps, 350_000);
    assert!(!body.ice_servers.is_empty());
    assert!(
        body.ice_servers[0]
            .urls
            .iter()
            .any(|u| u.starts_with("stun:"))
    );
}

#[tokio::test]
async fn test_docs_assets_remote_redirect_and_html_rewriting() {
    let h = TestHarness::with_config("satya_sec_docs_remote", |_, cfg| {
        cfg.media.docs_assets_base_url =
            Some("https://storage.googleapis.com/test-satya-media/docs-assets".to_string());
        cfg.media.prefer_local = false;
    })
    .await;
    let app = &h.app;

    let redir = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/docs-assets/07_stairwell_exchange_ooda_triad.webp")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(redir.status(), StatusCode::FOUND);
    assert_eq!(
        redir.headers().get(header::LOCATION).unwrap(),
        "https://storage.googleapis.com/test-satya-media/docs-assets/07_stairwell_exchange_ooda_triad.webp"
    );
    assert_eq!(
        redir.headers().get(header::CACHE_CONTROL).unwrap(),
        "public, max-age=3600"
    );

    for bad_uri in [
        "/docs-assets/..%2F..%2FCargo.toml",
        "/docs-assets/foo%3Fbar=1",
        "/docs-assets/foo%23frag",
    ] {
        let bad = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri(bad_uri)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad.status(), StatusCode::BAD_REQUEST, "uri={bad_uri}");
    }

    let rules_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/rules/melee_combat")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rules_resp.status(), StatusCode::OK);
    let rules_doc: satya_schema::RulesChapterDocument = serde_json::from_slice(
        &to_bytes(rules_resp.into_body(), 2 * 1024 * 1024)
            .await
            .unwrap(),
    )
    .unwrap();
    assert!(rules_doc.rendered_html.contains(
        r#"src="https://storage.googleapis.com/test-satya-media/docs-assets/07_stairwell_exchange_ooda_triad.webp""#
    ));
    assert!(!rules_doc.rendered_html.contains(r#"src="/docs-assets/"#));

    let lore_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/campaign/lore/chapter?path=docs/campaign/01-opening/quick_start_introduction.md")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(lore_resp.status(), StatusCode::OK);
    let lore_doc: satya_schema::CampaignLoreChapterDocument = serde_json::from_slice(
        &to_bytes(lore_resp.into_body(), 2 * 1024 * 1024)
            .await
            .unwrap(),
    )
    .unwrap();
    assert!(
        lore_doc
            .rendered_html
            .contains(r#"src="https://storage.googleapis.com/test-satya-media/docs-assets/"#)
    );
    assert!(!lore_doc.rendered_html.contains(r#"src="/docs-assets/"#));
}

#[tokio::test]
async fn test_docs_assets_local_offline_serving() {
    let h = TestHarness::with_config("satya_sec_docs_local", |_, cfg| {
        cfg.media.docs_assets_base_url = None;
        cfg.media.gcs_bucket = None;
    })
    .await;
    let app = &h.app;

    let manifest_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/docs-assets/manifest.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(manifest_resp.status(), StatusCode::OK);
    assert_eq!(
        manifest_resp.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    assert_eq!(
        manifest_resp
            .headers()
            .get(header::X_CONTENT_TYPE_OPTIONS)
            .unwrap(),
        "nosniff"
    );

    let rules_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/rules/melee_combat")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rules_resp.status(), StatusCode::OK);
    let rules_doc: satya_schema::RulesChapterDocument = serde_json::from_slice(
        &to_bytes(rules_resp.into_body(), 2 * 1024 * 1024)
            .await
            .unwrap(),
    )
    .unwrap();
    assert!(
        rules_doc
            .rendered_html
            .contains(r#"src="/docs-assets/07_stairwell_exchange_ooda_triad.webp""#)
    );
}

#[allow(dead_code)]
fn _keep_schema_import(_s: Option<SessionHistorySnapshot>, _c: Option<AiGmProviderConfig>) {}
