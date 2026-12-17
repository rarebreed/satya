//! Dynamic WebRTC ICE (`STUN` / `TURN`) broker supporting zero-config STUN defaults for
//! loopback (`127.0.0.1`) and LAN (`192.168.x.x`), optional static TURN, and short-lived
//! Cloudflare Realtime TURN credential minting.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use axum::{
    Json,
    extract::{Path, State},
};
use satya_schema::{IceServerEntry, SessionIceServersResponse};
use serde_json::json;
use sqlx::Row;
use tokio::sync::Mutex;
use tracing::warn;

use crate::api_auth::{ApiError, AuthUser, CallerIdentity, SessionAccess};
use crate::rate_limit::RateLimitBucket;
use crate::state::SignalingAppState;

type TurnCacheMap = HashMap<(String, String), (Instant, SessionIceServersResponse)>;

static TURN_CACHE: OnceLock<Mutex<TurnCacheMap>> = OnceLock::new();

fn turn_cache() -> &'static Mutex<TurnCacheMap> {
    TURN_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Default public STUN servers used when `SATYA_STUN_URLS` is unset.
pub const DEFAULT_STUN_URLS: &[&str] = &[
    "stun:stun.cloudflare.com:3478",
    "stun:stun.l.google.com:19302",
];
/// Default TURN credential TTL (`4 hours`).
pub const DEFAULT_TURN_TTL_SECS: u64 = 14_400;
/// Recommended default VTT portrait webcam max width (`480px`).
pub const DEFAULT_VIDEO_MAX_WIDTH: u32 = 480;
/// Recommended default VTT portrait webcam max height (`360px`).
pub const DEFAULT_VIDEO_MAX_HEIGHT: u32 = 360;
/// Recommended default VTT portrait webcam max framerate (`18 fps`).
pub const DEFAULT_VIDEO_MAX_FPS: u32 = 18;
/// Recommended default VTT portrait webcam max bitrate (`350 kbps`).
pub const DEFAULT_VIDEO_MAX_BITRATE_BPS: u32 = 350_000;

/// Resolves STUN server entries from `SATYA_STUN_URLS` or [`DEFAULT_STUN_URLS`].
#[must_use]
pub fn resolve_stun_servers_from_env() -> Vec<IceServerEntry> {
    let custom: Vec<String> = std::env::var("SATYA_STUN_URLS")
        .ok()
        .map(|raw| {
            raw.split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let urls = if custom.is_empty() {
        DEFAULT_STUN_URLS.iter().map(|s| (*s).to_string()).collect()
    } else {
        custom
    };
    vec![IceServerEntry {
        urls,
        username: None,
        credential: None,
    }]
}

/// Resolves optional static TURN server entries from `SATYA_TURN_URLS`,
/// `SATYA_TURN_USERNAME`, and `SATYA_TURN_CREDENTIAL`.
#[must_use]
pub fn resolve_static_turn_servers_from_env() -> Vec<IceServerEntry> {
    let urls: Vec<String> = std::env::var("SATYA_TURN_URLS")
        .ok()
        .map(|raw| {
            raw.split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    if urls.is_empty() {
        return Vec::new();
    }
    let username = std::env::var("SATYA_TURN_USERNAME")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let credential = std::env::var("SATYA_TURN_CREDENTIAL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    vec![IceServerEntry {
        urls,
        username,
        credential,
    }]
}

fn parse_ice_server_item(item: &serde_json::Value) -> Option<IceServerEntry> {
    let obj = item.as_object()?;
    let urls: Vec<String> = match obj.get("urls") {
        Some(serde_json::Value::String(u)) => {
            let clean = u.trim();
            if clean.is_empty() {
                Vec::new()
            } else {
                vec![clean.to_string()]
            }
        }
        Some(serde_json::Value::Array(arr)) => arr
            .iter()
            .filter_map(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        _ => Vec::new(),
    };
    if urls.is_empty() {
        return None;
    }
    let username = obj
        .get("username")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let credential = obj
        .get("credential")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    Some(IceServerEntry {
        urls,
        username,
        credential,
    })
}

/// Parses a Cloudflare Realtime TURN `generate-ice-servers` JSON response into [`IceServerEntry`] items.
#[must_use]
pub fn parse_cloudflare_ice_servers_json(body: &serde_json::Value) -> Vec<IceServerEntry> {
    let Some(raw) = body.get("iceServers") else {
        return Vec::new();
    };
    match raw {
        serde_json::Value::Array(items) => items.iter().filter_map(parse_ice_server_item).collect(),
        serde_json::Value::Object(_) => parse_ice_server_item(raw).into_iter().collect(),
        _ => Vec::new(),
    }
}

fn has_turn_relay_url(entries: &[IceServerEntry]) -> bool {
    entries.iter().any(|entry| {
        entry.urls.iter().any(|u| {
            let low = u.trim().to_ascii_lowercase();
            low.starts_with("turn:") || low.starts_with("turns:")
        })
    })
}

async fn mint_cloudflare_turn_ice_servers(
    client: &reqwest::Client,
    token_id: &str,
    api_token: &str,
    ttl_secs: u64,
) -> anyhow::Result<Vec<IceServerEntry>> {
    let endpoint = format!(
        "https://rtc.live.cloudflare.com/v1/turn/keys/{}/credentials/generate-ice-servers",
        token_id.trim()
    );
    let resp = client
        .post(&endpoint)
        .timeout(Duration::from_secs(8))
        .bearer_auth(api_token.trim())
        .json(&json!({ "ttl": ttl_secs }))
        .send()
        .await?;
    if !resp.status().is_success() {
        anyhow::bail!("Cloudflare TURN API returned HTTP {}", resp.status());
    }
    let body = resp.json::<serde_json::Value>().await?;
    let parsed = parse_cloudflare_ice_servers_json(&body);
    if parsed.is_empty() {
        anyhow::bail!("Cloudflare TURN API returned empty iceServers");
    }
    Ok(parsed)
}

/// Resolves the effective STUN/TURN ICE configuration for `session_id`, honoring `allow_turn`.
///
/// When `allow_turn == false` (e.g. Cloud Free tier or exhausted monthly TURN quota), managed
/// Cloudflare TURN and static TURN credentials are withheld and STUN-only servers are returned
/// with `ip_disclosure_required: true`.
pub async fn resolve_session_ice_servers_with_policy(
    state: &SignalingAppState,
    session_id: &str,
    allow_turn: bool,
) -> SessionIceServersResponse {
    let ttl_secs = std::env::var("SATYA_TURN_TTL_SECS")
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(|v| v.clamp(300, 86_400))
        .unwrap_or(DEFAULT_TURN_TTL_SECS);

    let mut ice_servers = if allow_turn {
        let cf_token_id = std::env::var("SATYA_CF_TURN_TOKEN_ID")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let cf_api_token = std::env::var("SATYA_CF_TURN_API_TOKEN")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        match (cf_token_id, cf_api_token) {
            (Some(tid), Some(api_tok)) => {
                match mint_cloudflare_turn_ice_servers(
                    state.ai_client.external(),
                    &tid,
                    &api_tok,
                    ttl_secs,
                )
                .await
                {
                    Ok(entries) => entries,
                    Err(err) => {
                        warn!(
                            session_id = %session_id,
                            "Cloudflare TURN credential mint failed ({err}); falling back to STUN"
                        );
                        Vec::new()
                    }
                }
            }
            _ => Vec::new(),
        }
    } else {
        Vec::new()
    };

    if ice_servers.is_empty() {
        ice_servers = resolve_stun_servers_from_env();
        if allow_turn {
            ice_servers.extend(resolve_static_turn_servers_from_env());
        }
    }

    let turn_available = allow_turn && has_turn_relay_url(&ice_servers);
    SessionIceServersResponse {
        session_id: session_id.to_string(),
        ice_servers,
        turn_available,
        relay_only_supported: turn_available,
        ip_disclosure_required: !turn_available,
        recommended_video_max_width: DEFAULT_VIDEO_MAX_WIDTH,
        recommended_video_max_height: DEFAULT_VIDEO_MAX_HEIGHT,
        recommended_video_max_fps: DEFAULT_VIDEO_MAX_FPS,
        recommended_video_max_bitrate_bps: DEFAULT_VIDEO_MAX_BITRATE_BPS,
        ttl_secs,
    }
}

/// Resolves the effective STUN/TURN ICE configuration for `session_id` without tier gating.
///
/// Defaults cleanly to STUN-only when no TURN provider is configured (e.g. `127.0.0.1` or `192.168.x.x`),
/// and falls back to STUN-only if Cloudflare Realtime TURN minting fails.
pub async fn resolve_session_ice_servers(
    state: &SignalingAppState,
    session_id: &str,
) -> SessionIceServersResponse {
    resolve_session_ice_servers_with_policy(state, session_id, true).await
}

async fn resolve_session_owner_user_id(state: &SignalingAppState, session_id: &str) -> Option<String> {
    if let Some(owner_id) = state
        .auth
        .sessions
        .read()
        .await
        .get(session_id)
        .map(|s| s.owner_user_id.clone())
    {
        return Some(owner_id);
    }
    let row = sqlx::query(
        "SELECT COALESCE(NULLIF(owner_user_id, ''), host_user_id) AS owner_id FROM saved_sessions WHERE session_id = ?1",
    )
    .bind(session_id)
    .fetch_optional(state.auth.db_pool())
    .await
    .ok()
    .flatten()?;
    row.try_get::<String, _>("owner_id")
        .ok()
        .filter(|s| !s.trim().is_empty())
}

/// Returns dynamic WebRTC STUN/TURN servers and recommended portrait video caps for `session_id`
/// (`GET /api/sessions/:session_id/ice-servers`).
pub async fn get_session_ice_servers_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Json<SessionIceServersResponse>, ApiError> {
    let caller = CallerIdentity::Human(user.clone());
    let _ = SessionAccess::resolve(&state, &session_id, &caller).await?;

    let rate_key = format!("{}:{}", session_id.trim(), user.user_id);
    state
        .rate_limiter
        .enforce(
            RateLimitBucket::TurnMintUser,
            &rate_key,
            10,
            Duration::from_secs(60),
            "TURN credential mint",
        )
        .await?;

    let owner_opt = match resolve_session_owner_user_id(&state, &session_id).await {
        Some(owner_id) if owner_id != user.user_id => state.auth.get_user_by_id(&owner_id).await,
        _ => None,
    };
    let effective_owner = owner_opt.as_ref().unwrap_or(&user);
    let allow_turn = state
        .auth
        .is_turn_relay_allowed_for_user(effective_owner)
        .await;

    let cache_key = (session_id.trim().to_string(), format!("{}:{}", user.user_id, allow_turn));
    let now = Instant::now();
    {
        let mut cache = turn_cache().lock().await;
        if let Some((expires_at, cached)) = cache.get(&cache_key)
            && *expires_at > now
        {
            return Ok(Json(cached.clone()));
        }
        if cache.len() > 2048 {
            cache.retain(|_, (exp, _)| *exp > now);
        }
    }

    let resolved = resolve_session_ice_servers_with_policy(&state, &session_id, allow_turn).await;
    if resolved.turn_available {
        let ttl_cache = Duration::from_secs(resolved.ttl_secs.min(300));
        turn_cache()
            .lock()
            .await
            .insert(cache_key, (now + ttl_cache, resolved.clone()));
    }
    Ok(Json(resolved))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_cloudflare_ice_servers_handles_string_and_array_urls() {
        let payload = json!({
            "iceServers": [
                { "urls": "stun:stun.cloudflare.com:3478" },
                {
                    "urls": [
                        "turn:turn.cloudflare.com:3478?transport=udp",
                        "turns:turn.cloudflare.com:5349?transport=tcp"
                    ],
                    "username": "u-cf-1",
                    "credential": "cred-cf-1"
                }
            ]
        });
        let parsed = parse_cloudflare_ice_servers_json(&payload);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].urls, vec!["stun:stun.cloudflare.com:3478"]);
        assert!(parsed[0].username.is_none());
        assert_eq!(parsed[1].urls.len(), 2);
        assert_eq!(parsed[1].username.as_deref(), Some("u-cf-1"));
        assert_eq!(parsed[1].credential.as_deref(), Some("cred-cf-1"));
        assert!(has_turn_relay_url(&parsed));

        let stun_only = vec![IceServerEntry {
            urls: vec!["stun:stun.cloudflare.com:3478".to_string()],
            username: None,
            credential: None,
        }];
        assert!(!has_turn_relay_url(&stun_only));
    }

    #[test]
    fn default_stun_servers_include_cloudflare_and_google() {
        let stun = resolve_stun_servers_from_env();
        assert_eq!(stun.len(), 1);
        assert!(stun[0].urls.iter().any(|u| u.contains("stun.cloudflare.com")));
        assert!(stun[0].urls.iter().any(|u| u.contains("stun.l.google.com")));
    }
}
