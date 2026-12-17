//! Axum HTTP + WebSocket signaling server, session lifecycle orchestration,
//! targeted chat routing, durable session persistence/resume, and Apache Iggy Avro event ingestion for Satya.
//!
//! ## Module Structure
//! - [`auth`]: Persistent Argon2id SQLite user accounts, token verification, password-protected session state, and ephemeral BYOK vault.
//! - [`session_persistence`]: Durable SQLite session metadata/event history persistence, lazy session rehydration, visibility-filtered history replay, `.satyasession` snapshot export/import, and `.md`/`.json` transcript export.
//! - [`state`]: Shared [`SignalingAppState`], message target routing, WebSocket fanout, and session disconnect cleanup.
//! - [`http_handlers`]: Leptos SSR shell, `/api/auth/*` (register, login, logout), `/api/sessions/*` (create, join, leave), and `/api/storage/*` admin metrics/flush endpoints.
//! - [`gm_api`]: Backend AI Game Master REST endpoints (`/api/sessions/:id/gm-config`, `/api/gm/sessions/:id/*`), Co-Pilot vs. Autonomous trigger filters, and FastAPI LangGraph turn dispatch.
//! - [`gm_docs`]: `GM_ONLY` document sharing (`/api/sessions/:id/docs`), Google OAuth `drive.file` linking (`/api/auth/google`), HTML/image stripping, minor-safety filtering, and prompt-injection neutralization.
//! - [`ws`]: Full-duplex `/ws/session` WebSocket upgrade, real-time chat, WebRTC signaling relay, prosody telemetry, and TTRPG task resolution.

pub use satya_session_store as auth;
pub use satya_session_store::npcs_store;
pub use satya_session_store::{
    AccountRole, AuthAndSessionManager, AuthSuccessResponse, AuthTokenEntry, CreateSessionParams,
    IssuedPasswordReset, JoinTokenClaims, PasswordResetRequestOutcome, ProtectedSession,
    ProvisionCampaignSessionParams, SessionAiGmVault, SessionDisconnectSummary, StoreError,
    UserAccount,
};

pub mod ai_agent_bridge;
pub mod ai_client;
pub mod api_auth;
pub mod billing;
pub mod campaign_lore;
pub mod campaigns;
pub mod email_notifier;
pub mod gm_guardrails;
pub mod ice_broker;
pub mod world_clocks;
pub use world_clocks::*;
pub mod characters;
pub mod gm_api;
pub mod gm_docs;
pub mod gm_persistence;
pub mod http_handlers;
pub mod map_authoring_handlers;
pub mod map_handlers;
pub mod map_vault;
pub mod npcs;
pub mod omnisearch;
pub mod player_ai_api;
pub mod player_ai_spatial;
pub mod rate_limit;
pub mod security;
pub mod session_export;
pub mod session_persistence;
pub mod state;
pub mod tls;
pub mod ws;
pub mod ws_notifications;

pub use ai_agent_bridge::*;
pub use billing::*;
pub use campaigns::*;
pub use characters::*;
pub use email_notifier::*;
pub use gm_api::*;
pub use gm_docs::*;
pub use gm_guardrails::*;
pub use gm_persistence::*;
pub use ice_broker::*;
pub use http_handlers::*;
pub use map_handlers::*;
pub use map_vault::*;
pub use npcs::*;
pub use player_ai_api::*;
pub use rate_limit::*;
pub use security::*;
pub use session_export::*;
pub use session_persistence::*;
pub use state::*;
pub use ws::*;

use axum::{
    Router,
    routing::{delete, get, patch, post},
};
use std::sync::Arc;

fn resolve_static_dir(rel: &'static str, manifest_fallback: &'static str) -> &'static str {
    if std::path::Path::new(rel).exists() {
        rel
    } else {
        manifest_fallback
    }
}

pub(crate) fn resolve_pkg_dir() -> String {
    std::env::var("SATYA_PKG_DIR")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            resolve_static_dir("pkg", concat!(env!("CARGO_MANIFEST_DIR"), "/../../pkg")).to_string()
        })
}

/// Constructs the Axum [`Router`] with all HTTP REST endpoints, static `/pkg`, `/maps`, `/book`, `/campaign-book`, `/manuals-book`, `/ttrpg-examples-book`, `/assets`, and `/docs-assets` serving,
/// Backend GM REST endpoints (`/api/gm/sessions/:id/*`), and the `/ws/session` WebSocket upgrade route.
pub fn build_router(state: Arc<SignalingAppState>) -> Router {
    let pkg_dir = resolve_pkg_dir();

    let router = Router::new()
        .route("/", get(index_handler))
        .nest_service("/pkg", tower_http::services::ServeDir::new(pkg_dir))
        .route("/maps/*file", get(get_data_map_asset_handler))
        .nest_service("/book", tower_http::services::ServeDir::new("docs/book"))
        .nest_service(
            "/campaign-book",
            tower_http::services::ServeDir::new("docs/campaign-book"),
        )
        .nest_service(
            "/manuals-book",
            tower_http::services::ServeDir::new("docs/manuals-book"),
        )
        .nest_service(
            "/ttrpg-examples-book",
            tower_http::services::ServeDir::new("docs/ttrpg-examples-book"),
        )
        .nest_service(
            "/assets",
            tower_http::services::ServeDir::new(resolve_static_dir(
                "assets",
                concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"),
            )),
        )
        .nest_service(
            "/docs-assets",
            tower_http::services::ServeDir::new(resolve_static_dir(
                "docs/assets",
                concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/assets"),
            )),
        )
        .route("/api/rules", get(list_rules_handler))
        .route("/api/rules/:chapter_id", get(get_rules_chapter_handler))
        .route("/api/auth/register", post(register_handler))
        .route("/api/auth/login", post(login_handler))
        .route("/api/auth/logout", post(logout_handler))
        .route("/api/auth/logout-all", post(logout_all_handler))
        .route(
            "/api/auth/recovery/request",
            post(request_account_recovery_handler),
        )
        .route(
            "/api/auth/recovery/confirm",
            post(confirm_password_reset_handler),
        )
        .route("/api/auth/me", get(auth_me_handler))
        .route("/api/ws/ticket", post(issue_ws_ticket_handler))
        .route("/api/auth/profile", patch(update_profile_handler))
        .route("/api/auth/quotas", get(get_account_quotas_handler))
        .route("/api/billing/entitlements", get(get_account_entitlements_handler))
        .route(
            "/api/admin/billing/entitlements",
            post(admin_update_entitlement_handler),
        )
        .route("/api/admin/users/role", post(admin_set_user_role_handler))
        .route("/api/auth/google", post(google_auth_link_handler))
        .route("/api/auth/google/status", get(google_auth_status_handler))
        .route(
            "/api/campaigns",
            get(list_my_campaigns_handler).post(create_campaign_handler),
        )
        .route(
            "/api/campaigns/:campaign_id",
            patch(update_campaign_handler).delete(delete_campaign_handler),
        )
        .route(
            "/api/campaigns/:campaign_id/session-requests",
            post(create_campaign_session_request_handler),
        )
        .route("/api/directory/search", get(search_gm_directory_handler))
        .route("/api/sessions/:session_id", delete(delete_session_handler))
        .route(
            "/api/sessions/:session_id/join-requests",
            post(create_join_request_handler),
        )
        .route(
            "/api/join-requests/mine",
            get(list_my_join_requests_handler),
        )
        .route(
            "/api/join-requests/incoming",
            get(list_incoming_join_requests_handler),
        )
        .route(
            "/api/join-requests/:request_id/decide",
            post(decide_join_request_handler),
        )
        .route(
            "/api/join-requests/:request_id",
            delete(cancel_join_request_handler),
        )
        .route(
            "/ws/notifications",
            get(ws_notifications::ws_notifications_handler)
                .route_layer(axum::middleware::from_fn(ws_origin_guard_middleware)),
        )
        .route("/api/sessions/create", post(create_session_handler))
        .route("/api/sessions/join", post(join_session_handler))
        .route("/api/sessions/leave", post(leave_session_handler))
        .route("/api/sessions/saved", get(list_saved_sessions_handler))
        .route("/api/sessions/resume", post(resume_session_handler))
        .route(
            "/api/sessions/import",
            post(import_session_snapshot_handler),
        )
        .route(
            "/api/sessions/:session_id/export",
            get(export_session_snapshot_handler),
        )
        .route(
            "/api/sessions/:session_id/transcript",
            get(export_session_transcript_handler),
        )
        .route(
            "/api/sessions/:session_id/gm-config",
            post(update_session_gm_config_handler),
        )
        .route(
            "/api/sessions/:session_id/gm-config/verify",
            post(verify_session_gm_config_handler),
        )
        .route(
            "/api/sessions/:session_id/gm-config/usage",
            get(get_session_gm_usage_handler),
        )
        .route(
            "/api/sessions/:session_id/gm-config/guardrails",
            get(get_session_gm_guardrails_handler).post(update_session_gm_guardrails_handler),
        )
        .route(
            "/api/sessions/:session_id/ai-agent/token",
            post(issue_ai_agent_token_handler).delete(revoke_ai_agent_token_handler),
        )
        .route(
            "/api/sessions/:session_id/ai-agent/status",
            get(get_ai_agent_status_handler),
        )
        .route(
            "/api/sessions/:session_id/ice-servers",
            get(get_session_ice_servers_handler),
        )
        .route(
            "/ws/ai-agent",
            get(ws_ai_agent_handler)
                .route_layer(axum::middleware::from_fn(ws_origin_guard_middleware)),
        )
        .route(
            "/api/sessions/:session_id/docs",
            get(list_session_gm_docs_handler).post(submit_session_gm_doc_handler),
        )
        .route(
            "/api/sessions/:session_id/docs/:doc_id",
            delete(delete_session_gm_doc_handler),
        )
        .route(
            "/api/sessions/:session_id/docs/:doc_id/persist",
            post(toggle_session_gm_doc_persistence_handler),
        )
        .route(
            "/api/sessions/:session_id/memories",
            get(list_session_gm_memories_handler).post(upsert_session_gm_memory_handler),
        )
        .route(
            "/api/sessions/:session_id/memories/:memory_id",
            delete(delete_session_gm_memory_handler),
        )
        .route(
            "/api/sessions/:session_id/memories/:memory_id/persist",
            post(toggle_session_gm_memory_persistence_handler),
        )
        .route(
            "/api/sessions/:session_id/combat",
            get(get_session_combat_tracker_handler).post(update_session_combat_tracker_handler),
        )
        .route(
            "/api/sessions/:session_id/map",
            get(get_session_map_handler).post(session_generate_or_edit_map_handler),
        )
        .route(
            "/api/sessions/:session_id/map/move",
            post(session_move_map_token_handler),
        )
        .route(
            "/api/maps",
            get(list_saved_maps_handler).post(save_map_handler),
        )
        .route(
            "/api/maps/:map_id",
            get(get_saved_map_handler).delete(delete_saved_map_handler),
        )
        .route("/api/maps/:map_id/export", get(export_saved_map_handler))
        .route(
            "/api/sessions/:session_id/lookup",
            get(gm_omnisearch_lookup_handler),
        )
        .route(
            "/api/sessions/:session_id/lore",
            get(campaign_lore::list_session_lore_handler),
        )
        .route(
            "/api/sessions/:session_id/lore/chapter",
            get(campaign_lore::get_session_lore_chapter_handler),
        )
        .route(
            "/api/campaign/lore",
            get(campaign_lore::list_public_lore_handler),
        )
        .route(
            "/api/campaign/lore/chapter",
            get(campaign_lore::get_public_lore_chapter_handler),
        )
        .route(
            "/api/sessions/:session_id/npcs",
            get(list_session_npcs_handler),
        )
        .route(
            "/api/sessions/:session_id/npcs/generate",
            post(generate_session_npc_handler),
        )
        .route(
            "/api/sessions/:session_id/npcs/load-starter",
            post(load_starter_npc_handler),
        )
        .route(
            "/api/sessions/:session_id/npcs/:character_id",
            patch(update_session_npc_handler).delete(delete_session_npc_handler),
        )
        .route(
            "/api/gm/sessions/:session_id/context",
            get(gm_session_context_handler),
        )
        .route(
            "/api/gm/sessions/:session_id/memories",
            get(list_session_gm_memories_handler).post(upsert_session_gm_memory_handler),
        )
        .route(
            "/api/gm/sessions/:session_id/memories/:memory_id",
            delete(delete_session_gm_memory_handler),
        )
        .route(
            "/api/gm/sessions/:session_id/combat",
            get(get_session_combat_tracker_handler).post(update_session_combat_tracker_handler),
        )
        .route(
            "/api/gm/sessions/:session_id/lookup",
            get(gm_omnisearch_lookup_handler),
        )
        .route(
            "/api/gm/sessions/:session_id/npcs",
            get(list_session_npcs_handler),
        )
        .route(
            "/api/gm/sessions/:session_id/npcs/generate",
            post(generate_session_npc_handler),
        )
        .route(
            "/api/gm/sessions/:session_id/npcs/load-starter",
            post(load_starter_npc_handler),
        )
        .route(
            "/api/gm/sessions/:session_id/npcs/:character_id",
            patch(update_session_npc_handler).delete(delete_session_npc_handler),
        )
        .route(
            "/api/sessions/:session_id/world-ledger",
            get(get_session_world_ledger_handler).post(update_session_world_ledger_handler),
        )
        .route(
            "/api/gm/sessions/:session_id/world-ledger",
            get(get_session_world_ledger_handler).post(update_session_world_ledger_handler),
        )
        .route(
            "/api/gm/sessions/:session_id/chat",
            post(gm_session_chat_handler),
        )
        .route(
            "/api/gm/sessions/:session_id/roll",
            post(gm_session_roll_handler),
        )
        .route(
            "/api/gm/sessions/:session_id/map",
            post(gm_session_map_handler),
        )
        .route(
            "/api/gm/sessions/:session_id/trajectory",
            post(gm_session_trajectory_handler),
        )
        .route(
            "/api/sessions/:session_id/ai-players",
            get(list_session_ai_players_handler).post(upsert_session_ai_player_handler),
        )
        .route(
            "/api/sessions/:session_id/ai-players/step",
            post(step_session_ai_player_handler),
        )
        .route(
            "/api/sessions/:session_id/ai-players/rally",
            post(update_session_ai_rally_handler),
        )
        .route(
            "/api/sessions/:session_id/ai-gm/opening-scene",
            post(trigger_ai_gm_opening_scene_handler),
        )
        .route(
            "/api/sessions/:session_id/ai-players/:player_user_id",
            delete(remove_session_ai_player_handler),
        )
        .route(
            "/api/player-ai/sessions/:session_id/context",
            get(player_ai_session_context_handler),
        )
        .route(
            "/api/player-ai/sessions/:session_id/door",
            post(player_ai_session_door_handler),
        )
        .route(
            "/api/player-ai/sessions/:session_id/chat",
            post(player_ai_session_chat_handler),
        )
        .route(
            "/api/player-ai/sessions/:session_id/roll",
            post(player_ai_session_roll_handler),
        )
        .route(
            "/api/player-ai/sessions/:session_id/map/move",
            post(player_ai_move_map_token_handler),
        )
        .route(
            "/api/player-ai/sessions/:session_id/lookup",
            get(player_ai_public_lookup_handler),
        )
        .route("/api/storage/metrics", get(storage_metrics_handler))
        .route("/api/storage/flush", post(storage_flush_handler))
        .route(
            "/api/characters",
            get(list_characters_handler).post(save_character_handler),
        )
        .route("/api/characters/import", post(import_character_handler))
        .route(
            "/api/characters/:character_id/export",
            get(export_character_handler),
        )
        .route(
            "/api/characters/:character_id/bind-session",
            post(bind_character_session_handler),
        )
        .route(
            "/api/characters/:character_id/assets",
            post(upload_character_asset_handler),
        )
        .route(
            "/api/characters/:character_id/assets/:asset_id",
            get(get_character_asset_handler),
        )
        .route(
            "/ws/session",
            get(ws_session_handler)
                .route_layer(axum::middleware::from_fn(ws_origin_guard_middleware)),
        );

    #[cfg(feature = "cloud")]
    let router = router
        .route("/api/billing/webhook/paddle", post(paddle_webhook_handler))
        .route("/api/billing/webhook/stripe", post(stripe_webhook_handler));

    router
        .layer(axum::extract::DefaultBodyLimit::max(8 * 1024 * 1024))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            security_headers_middleware,
        ))
        .with_state(state)
}

#[cfg(test)]
pub mod test_support;
#[cfg(test)]
mod tests_campaigns;
#[cfg(test)]
mod tests_core;
#[cfg(test)]
mod tests_map;
#[cfg(test)]
mod tests_map_floors;
#[cfg(test)]
mod tests_persistence;
#[cfg(test)]
mod tests_security;
#[cfg(test)]
mod tests_security_audit2;

#[cfg(test)]
mod router_assets_tests {
    use crate::test_support::TestHarness;
    use axum::http::StatusCode;

    #[tokio::test]
    async fn static_assets_route_serves_baked_battlemap_webp_textures() {
        let h = TestHarness::new("satya_assets").await;

        let (status, bytes) = h
            .json_request(
                "GET",
                "/assets/textures/map2d/grass_meadow.webp",
                None,
                None,
            )
            .await;
        assert_eq!(status, StatusCode::OK);
        assert!(bytes.len() > 128 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP");

        for icon_uri in [
            "/assets/icons/satya-lotus.svg",
            "/assets/icons/satsang-temple.svg",
        ] {
            let (icon_status, icon_bytes) = h.json_request("GET", icon_uri, None, None).await;
            assert_eq!(icon_status, StatusCode::OK, "icon {icon_uri}");
            let icon_text = std::str::from_utf8(&icon_bytes).expect("valid UTF-8 SVG");
            assert!(
                icon_text.contains("<svg"),
                "expected <svg> markup for {icon_uri}"
            );
        }
    }
}
