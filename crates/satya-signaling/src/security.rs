//! Shared HTTP/WebSocket security guards, WebSocket Origin checks, authenticated
//! `/maps/*` asset handler, HTTP security headers middleware, and re-exports of
//! canonical input validators from [`satya_session_store::validation`].

use std::path::PathBuf;
use std::sync::Arc;

use axum::{
    extract::{Path, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};

pub use satya_session_store::validation::{
    MAX_PASSWORD_BYTES, MAX_PASSWORD_CHARS, MIN_ACCOUNT_PASSWORD_CHARS, parse_http_origin,
    validate_account_password, validate_and_normalize_username, validate_api_key_header_safe,
    validate_description, validate_display_name, validate_password_upper_bound,
    validate_provider_base_url, validate_safe_resource_id, validate_session_slug, validate_title,
};

use crate::api_auth::{
    ApiError, AuthUser, ContentDispositionKind, SafeAssetMime, attachment_response,
};
use crate::rate_limit::trusted_proxy_hops;
use crate::state::SignalingAppState;

/// Maximum byte length for a live WebSocket chat message body (16 KiB).
pub const MAX_WS_CHAT_BODY_BYTES: usize = 16 * 1024;
/// Maximum byte length for a WebRTC SDP/ICE relay payload (64 KiB).
pub const MAX_WS_WEBRTC_PAYLOAD_BYTES: usize = 64 * 1024;

/// Extracts `host[:port]` authority (lowercased) from an HTTP `Origin` header value.
fn origin_authority(origin_hdr: &str) -> Option<String> {
    let trimmed = origin_hdr.trim().trim_end_matches('/');
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))?;
    let auth = rest.split('/').next()?;
    if auth.is_empty() || auth.contains('@') {
        None
    } else {
        Some(auth.to_ascii_lowercase())
    }
}

/// Validates the `Origin` header on WebSocket upgrades against the request `Host` header
/// and optional `SATYA_ALLOWED_ORIGINS` allowlist.
pub fn verify_ws_origin(headers: &HeaderMap) -> Result<(), (StatusCode, &'static str)> {
    let Some(raw_origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) else {
        // Non-browser clients (CLI/tests) typically omit `Origin`; when present, it must match.
        return Ok(());
    };
    let origin_clean = raw_origin.trim().trim_end_matches('/');
    if origin_clean.eq_ignore_ascii_case("null") {
        return Err((
            StatusCode::FORBIDDEN,
            "WebSocket Origin 'null' is forbidden",
        ));
    }

    if let Ok(allowed_env) = std::env::var("SATYA_ALLOWED_ORIGINS") {
        let allowed_match = allowed_env
            .split(',')
            .map(|s| s.trim().trim_end_matches('/'))
            .filter(|s| !s.is_empty())
            .any(|allowed| allowed.eq_ignore_ascii_case(origin_clean));
        if allowed_match {
            return Ok(());
        }
    }

    let Some(origin_auth) = origin_authority(origin_clean) else {
        return Err((StatusCode::FORBIDDEN, "Invalid WebSocket Origin header"));
    };
    let host_auth = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .map(|h| h.trim().to_ascii_lowercase())
        .unwrap_or_default();

    if !host_auth.is_empty() && origin_auth == host_auth {
        Ok(())
    } else {
        Err((
            StatusCode::FORBIDDEN,
            "Cross-origin WebSocket upgrade rejected",
        ))
    }
}

/// Route-level Axum middleware rejecting cross-origin WebSocket upgrades before `WebSocketUpgrade` extraction.
pub async fn ws_origin_guard_middleware(req: Request, next: Next) -> Response {
    if let Err(err_resp) = verify_ws_origin(req.headers()) {
        return err_resp.into_response();
    }
    next.run(req).await
}

/// Axum middleware applying defense-in-depth HTTP security headers (CSP, nosniff, X-Frame-Options,
/// Referrer-Policy, Permissions-Policy, COOP, and HSTS when TLS is active).
pub async fn security_headers_middleware(
    State(state): State<Arc<SignalingAppState>>,
    req: Request,
    next: Next,
) -> Response {
    let forwarded_https = trusted_proxy_hops() > 0
        && req
            .headers()
            .get("x-forwarded-proto")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("https"));
    let is_https = state.tls_enabled || forwarded_https;
    let no_cache_asset = req.uri().path() == "/" || req.uri().path().starts_with("/pkg/");

    let mut resp = next.run(req).await;
    let headers = resp.headers_mut();
    if no_cache_asset {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    }
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        header::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static(
            "camera=(self), microphone=(self), geolocation=(), payment=(), usb=()",
        ),
    );
    headers.insert(
        header::HeaderName::from_static("cross-origin-opener-policy"),
        HeaderValue::from_static("same-origin-allow-popups"),
    );
    headers.insert(
        header::HeaderName::from_static("content-security-policy"),
        HeaderValue::from_static(
            "default-src 'self'; \
             script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval' 'unsafe-eval' https://accounts.google.com https://apis.google.com; \
             style-src 'self' 'unsafe-inline' https://fonts.googleapis.com; \
             font-src 'self' https://fonts.gstatic.com; \
             img-src 'self' data: blob: https:; \
             media-src 'self' mediastream: blob:; \
             connect-src 'self' ws: wss: https://www.googleapis.com https://accounts.google.com; \
             frame-src https://accounts.google.com https://docs.google.com; \
             frame-ancestors 'none'; \
             object-src 'none'; \
             base-uri 'self'; \
             form-action 'self'",
        ),
    );
    if is_https {
        headers.insert(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000; includeSubDomains"),
        );
    }
    resp
}

/// Authenticated, path-traversal-safe static file handler for `GET /maps/*file`.
///
/// Replaces public `ServeDir::new("data/maps")` so map assets require a valid bearer token
/// and SVGs are never served inline without `nosniff`.
pub async fn get_data_map_asset_handler(
    _user: AuthUser,
    Path(rel_path): Path<String>,
) -> Result<Response, ApiError> {
    let trimmed = rel_path.trim().trim_start_matches('/');
    if trimmed.is_empty()
        || trimmed.contains('\0')
        || trimmed.contains('\\')
        || trimmed.contains("..")
    {
        return Err(ApiError::bad_request("Invalid map asset path"));
    }

    let base_dir = PathBuf::from("data").join("maps");
    let canon_base =
        std::fs::canonicalize(&base_dir).map_err(|_| ApiError::not_found("Map asset not found"))?;
    let candidate = canon_base.join(trimmed);
    let canon_target = std::fs::canonicalize(&candidate)
        .map_err(|_| ApiError::not_found("Map asset not found"))?;
    if !canon_target.starts_with(&canon_base) || !canon_target.is_file() {
        return Err(ApiError::forbidden("Access denied"));
    }

    let bytes = tokio::fs::read(&canon_target)
        .await
        .map_err(|_| ApiError::not_found("Map asset not found"))?;

    let ext = canon_target
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let (content_type, disposition) = match ext.as_str() {
        "png" => (SafeAssetMime::Png.as_str(), ContentDispositionKind::Inline),
        "jpg" | "jpeg" => (SafeAssetMime::Jpeg.as_str(), ContentDispositionKind::Inline),
        "webp" => (SafeAssetMime::Webp.as_str(), ContentDispositionKind::Inline),
        "json" => ("application/json", ContentDispositionKind::Attachment),
        "svg" => ("image/svg+xml", ContentDispositionKind::Attachment),
        _ => (
            "application/octet-stream",
            ContentDispositionKind::Attachment,
        ),
    };
    let filename = canon_target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("asset");

    Ok(attachment_response(
        content_type,
        disposition,
        filename,
        bytes,
    ))
}
