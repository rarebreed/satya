mod common;

use axum::http::StatusCode;
use common::TestHarness;
use satya_schema::{
    AccountEntitlementsResponse, PlanTier, SessionIceServersResponse, SessionMode, SessionRole,
    SubscriptionStatus,
};
use satya_session_store::{CreateSessionParams, hmac_sha256_hex};
use satya_signaling::billing::*;
use serde_json::json;

#[tokio::test]
async fn webhooks_upgrade_soft_downgrade_grant_packs_and_gate_turn_in_cloud_mode() {
        let h = TestHarness::new("satya_billing_http").await;
        h.state.auth.set_cloud_mode(true);

        // Log in as non-admin Free-tier GM (host_elena), Player (sara_valkyrie), and Admin (gm_sean)
        let (gm_auth, gm_user) = h.authenticate("host_elena", "satya-truth-2026").await;
        let (sara_auth, _) = h.authenticate("sara_valkyrie", "satya-truth-2026").await;
        let (admin_auth, _) = h.authenticate("gm_sean", "satya-truth-2026").await;
        let gm_tok = gm_auth.auth_token;
        let sara_tok = sara_auth.auth_token;
        let admin_tok = admin_auth.auth_token;
        assert_eq!(gm_user.account_role, satya_schema::AccountRole::Gm);

        // Create a session owned by Free-tier GM
        h.state
            .auth
            .create_session_with_params(
                &gm_user,
                CreateSessionParams {
                    session_id: "billing-room-1",
                    session_password: "secret-password",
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

        // Free tier in cloud mode: TURN disabled on GET /api/sessions/:id/ice-servers
        let (ice_status, ice_bytes) = h
            .json_request(
                "GET",
                "/api/sessions/billing-room-1/ice-servers",
                Some(&gm_tok),
                None,
            )
            .await;
        assert_eq!(ice_status, StatusCode::OK);
        let ice_free: SessionIceServersResponse = serde_json::from_slice(&ice_bytes).unwrap();
        assert!(!ice_free.turn_available);
        assert!(ice_free.ip_disclosure_required);

        // Non-admin caller cannot invoke /api/admin/billing/entitlements
        let (forbid_st, _) = h
            .json_request(
                "POST",
                "/api/admin/billing/entitlements",
                Some(&sara_tok),
                Some(json!({ "username": "host_elena", "plan_tier": "PRO" })),
            )
            .await;
        assert_eq!(forbid_st, StatusCode::FORBIDDEN);

        // Paddle subscription.activated upgrades host_elena to PRO
        let paddle_evt = json!({
            "event_id": "evt_paddle_pro_1",
            "event_type": "subscription.activated",
            "data": {
                "id": "sub_pad_1",
                "customer_id": "ctm_pad_1",
                "status": "active",
                "custom_data": {
                    "user_id": "u-demo-host-elena",
                    "plan_tier": "PRO"
                }
            }
        });
        let res1 = process_paddle_webhook_event(&h.state, &paddle_evt)
            .await
            .unwrap();
        assert_eq!(res1["status"], "processed");
        assert_eq!(res1["plan_tier"], "PRO");

        // Replaying same event_id is idempotently ignored
        let res_dup = process_paddle_webhook_event(&h.state, &paddle_evt)
            .await
            .unwrap();
        assert_eq!(res_dup["status"], "duplicate");

        // Verify GET /api/billing/entitlements reflects PRO + TURN allowed
        let (ent_st, ent_bytes) = h
            .json_request("GET", "/api/billing/entitlements", Some(&gm_tok), None)
            .await;
        assert_eq!(ent_st, StatusCode::OK);
        let ent: AccountEntitlementsResponse = serde_json::from_slice(&ent_bytes).unwrap();
        assert_eq!(ent.plan_tier, PlanTier::Pro);
        assert_eq!(ent.subscription_status, SubscriptionStatus::Active);
        assert!(ent.limits.turn_relay_allowed);
        assert_eq!(ent.limits.campaigns_limit, 15);

        // Stripe checkout.session.completed grants perpetual .satyapack entitlement
        let stripe_pack_evt = json!({
            "id": "evt_stripe_pack_1",
            "type": "checkout.session.completed",
            "data": {
                "object": {
                    "id": "cs_test_1",
                    "metadata": {
                        "username": "host_elena",
                        "pack_id": "awakened"
                    }
                }
            }
        });
        let stripe_res = process_stripe_webhook_event(&h.state, &stripe_pack_evt)
            .await
            .unwrap();
        assert_eq!(stripe_res["granted_pack_id"], "awakened");

        // Paddle cancellation soft-downgrades back to FREE while keeping pack entitlement
        let cancel_evt = json!({
            "event_id": "evt_paddle_cancel_1",
            "event_type": "subscription.canceled",
            "data": {
                "id": "sub_pad_1",
                "customer_id": "ctm_pad_1",
                "status": "canceled",
                "custom_data": {
                    "user_id": "u-demo-host-elena",
                    "plan_tier": "PRO"
                }
            }
        });
        process_paddle_webhook_event(&h.state, &cancel_evt)
            .await
            .unwrap();

        let (ent_st2, ent_bytes2) = h
            .json_request("GET", "/api/billing/entitlements", Some(&gm_tok), None)
            .await;
        assert_eq!(ent_st2, StatusCode::OK);
        let ent2: AccountEntitlementsResponse = serde_json::from_slice(&ent_bytes2).unwrap();
        assert_eq!(ent2.plan_tier, PlanTier::Free);
        assert_eq!(ent2.subscription_status, SubscriptionStatus::Canceled);
        assert!(!ent2.limits.turn_relay_allowed);
        assert_eq!(ent2.owned_packs.len(), 1);
        assert_eq!(ent2.owned_packs[0].pack_id, "awakened");

        // Admin endpoint updates tier & revokes pack
        let (adm_st, adm_bytes) = h
            .json_request(
                "POST",
                "/api/admin/billing/entitlements",
                Some(&admin_tok),
                Some(json!({
                    "username": "host_elena",
                    "plan_tier": "GUILD",
                    "subscription_status": "ACTIVE",
                    "revoke_pack_id": "awakened"
                })),
            )
            .await;
        assert_eq!(adm_st, StatusCode::OK);
        let adm_ent: AccountEntitlementsResponse = serde_json::from_slice(&adm_bytes).unwrap();
        assert_eq!(adm_ent.plan_tier, PlanTier::Guild);
        assert!(adm_ent.owned_packs.is_empty());

        // Signed raw-byte verification + processing end-to-end
        let secret = "whsec_raw_bytes";
        let ts = 1_797_185_000_i64;
        let raw_stripe = br#"{"id":"evt_signed_stripe_1","type":"checkout.session.completed","data":{"object":{"metadata":{"username":"sara_valkyrie","pack_id":"awakened"}}}}"#;
        let msg = [ts.to_string().as_bytes(), b".", raw_stripe].concat();
        let sig = hmac_sha256_hex(secret.as_bytes(), &msg);
        let stripe_out = verify_and_process_stripe_webhook(
            &h.state,
            secret,
            &format!("t={ts},v1={sig}"),
            raw_stripe,
            ts + 5,
        )
        .await
        .unwrap();
        assert_eq!(stripe_out["granted_pack_id"], "awakened");
    }

    #[cfg(feature = "cloud")]
    #[tokio::test]
    async fn cloud_webhook_routes_are_mounted_only_in_cloud_feature() {
        let h = TestHarness::new("satya_cloud_routes").await;
        let (st_p, _) = h
            .json_request("POST", "/api/billing/webhook/paddle", None, Some(json!({})))
            .await;
        assert_ne!(st_p, StatusCode::NOT_FOUND);
        let (st_s, _) = h
            .json_request("POST", "/api/billing/webhook/stripe", None, Some(json!({})))
            .await;
        assert_ne!(st_s, StatusCode::NOT_FOUND);
    }
