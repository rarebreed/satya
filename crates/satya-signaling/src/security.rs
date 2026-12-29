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
    is_request_https,
};
use crate::state::SignalingAppState;

/// Maximum byte length for a live WebSocket chat message body (16 KiB).
pub const MAX_WS_CHAT_BODY_BYTES: usize = 16 * 1024;
/// Maximum byte length for a WebRTC SDP/ICE relay payload (64 KiB).
pub const MAX_WS_WEBRTC_PAYLOAD_BYTES: usize = 64 * 1024;

/// Extracts `(scheme, host[:port])` (lowercased) from an HTTP `Origin` header value.
fn origin_scheme_and_authority(origin_hdr: &str) -> Option<(&'static str, String)> {
    let trimmed = origin_hdr.trim().trim_end_matches('/');
    let (scheme, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        ("https", r)
    } else {
        ("http", trimmed.strip_prefix("http://")?)
    };
    let auth = rest.split('/').next()?;
    if auth.is_empty() || auth.contains('@') {
        None
    } else {
        Some((scheme, auth.to_ascii_lowercase()))
    }
}

/// Normalizes an HTTP `host[:port]` authority for `scheme`, stripping redundant default ports
/// (`:443` for `https`, `:80` for `http`).
fn normalize_authority_for_scheme(authority: &str, scheme: &str) -> String {
    let lower = authority.trim().to_ascii_lowercase();
    match scheme {
        "https" => lower.strip_suffix(":443").unwrap_or(&lower).to_string(),
        "http" => lower.strip_suffix(":80").unwrap_or(&lower).to_string(),
        _ => lower,
    }
}

fn resolve_request_authority(headers: &HeaderMap, uri_authority: Option<&str>) -> String {
    if crate::rate_limit::trusted_proxy_hops() > 0
        && let Some(xfh) = headers
            .get("x-forwarded-host")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(',').next())
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
    {
        return xfh;
    }
    if let Some(host) = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .map(|h| h.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
    {
        return host;
    }
    uri_authority
        .map(|a| a.trim().to_ascii_lowercase())
        .unwrap_or_default()
}

struct OriginCheckMessages {
    null_origin: &'static str,
    invalid_origin: &'static str,
    rejected: &'static str,
}

const WS_ORIGIN_MESSAGES: OriginCheckMessages = OriginCheckMessages {
    null_origin: "WebSocket Origin 'null' is forbidden",
    invalid_origin: "Invalid WebSocket Origin header",
    rejected: "Cross-origin WebSocket upgrade rejected",
};

const HTTP_ORIGIN_MESSAGES: OriginCheckMessages = OriginCheckMessages {
    null_origin: "Origin 'null' is forbidden",
    invalid_origin: "Invalid Origin header",
    rejected: "Cross-origin request rejected",
};

fn verify_origin_with_authority(
    headers: &HeaderMap,
    uri_authority: Option<&str>,
    msgs: &OriginCheckMessages,
) -> Result<(), (StatusCode, &'static str)> {
    let Some(raw_origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) else {
        // Non-browser clients (CLI/tests) typically omit `Origin`; when present, it must match.
        return Ok(());
    };
    let origin_clean = raw_origin.trim().trim_end_matches('/');
    if origin_clean.eq_ignore_ascii_case("null") {
        return Err((StatusCode::FORBIDDEN, msgs.null_origin));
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

    let Some((origin_scheme, origin_auth)) = origin_scheme_and_authority(origin_clean) else {
        return Err((StatusCode::FORBIDDEN, msgs.invalid_origin));
    };
    let host_auth = resolve_request_authority(headers, uri_authority);

    if !host_auth.is_empty()
        && normalize_authority_for_scheme(&origin_auth, origin_scheme)
            == normalize_authority_for_scheme(&host_auth, origin_scheme)
    {
        Ok(())
    } else {
        Err((StatusCode::FORBIDDEN, msgs.rejected))
    }
}

/// Validates the `Origin` header on WebSocket upgrades against the request `Host` / HTTP/2
/// `:authority` and optional `SATYA_ALLOWED_ORIGINS` allowlist.
pub fn verify_ws_origin(headers: &HeaderMap) -> Result<(), (StatusCode, &'static str)> {
    verify_origin_with_authority(headers, None, &WS_ORIGIN_MESSAGES)
}

/// Validates a cookie-authenticated HTTP request's `Origin` header against `Host`, HTTP/2
/// `:authority`, or trusted `X-Forwarded-Host` and optional `SATYA_ALLOWED_ORIGINS`.
pub fn verify_http_same_origin(
    headers: &HeaderMap,
    uri_authority: Option<&str>,
) -> Result<(), (StatusCode, &'static str)> {
    verify_origin_with_authority(headers, uri_authority, &HTTP_ORIGIN_MESSAGES)
}

/// Route-level Axum middleware rejecting cross-origin WebSocket upgrades before `WebSocketUpgrade` extraction.
pub async fn ws_origin_guard_middleware(req: Request, next: Next) -> Response {
    let uri_auth = req.uri().authority().map(|a| a.as_str());
    if let Err(err_resp) =
        verify_origin_with_authority(req.headers(), uri_auth, &WS_ORIGIN_MESSAGES)
    {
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
    let is_https = is_request_https(&state, req.headers());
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

/// Rewrites `/docs-assets/` image `src` attributes in rendered HTML to `base_url` when
/// cloud media hosting is configured, leaving local offline HTML untouched when `None`.
#[must_use]
pub fn rewrite_docs_asset_urls(html: &str, base_url: Option<&str>) -> String {
    let Some(base) = base_url
        .map(|s| s.trim().trim_end_matches('/'))
        .filter(|s| !s.is_empty())
    else {
        return html.to_string();
    };
    html.replace("src=\"/docs-assets/", &format!("src=\"{base}/"))
        .replace("src='/docs-assets/", &format!("src='{base}/"))
}

fn validate_docs_asset_rel_path(raw: &str) -> Result<&str, ApiError> {
    if raw.is_empty()
        || raw.starts_with('/')
        || raw.contains(['\0', '\\', '?', '#'])
        || !raw.bytes().all(|b| b.is_ascii_graphic())
    {
        return Err(ApiError::bad_request("Invalid docs asset path"));
    }
    for segment in raw.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(ApiError::bad_request("Invalid docs asset path"));
        }
    }
    Ok(raw)
}

fn docs_asset_content_type(ext_lower: &str) -> Option<&'static str> {
    match ext_lower {
        "webp" => Some("image/webp"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "png" => Some("image/png"),
        "gif" => Some("image/gif"),
        "avif" => Some("image/avif"),
        "json" => Some("application/json"),
        _ => None,
    }
}

/// Serves `docs/assets/` files locally with strict path/MIME checks, or redirects (`302 Found`)
/// to the configured public GCS/CDN media base URL when cloud media hosting is active.
pub async fn get_docs_asset_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(rel_path): Path<String>,
) -> Result<Response, ApiError> {
    let clean_rel = validate_docs_asset_rel_path(&rel_path)?;
    let remote_base = state.docs_assets_base_url();
    let prefer_local = state.storage.config().media.prefer_local;

    if remote_base.is_none() || prefer_local {
        let base_dir = PathBuf::from(crate::resolve_docs_assets_dir());
        if let Ok(canon_base) = std::fs::canonicalize(&base_dir)
            && let Ok(canon_target) = std::fs::canonicalize(canon_base.join(clean_rel))
            && canon_target.starts_with(&canon_base)
            && canon_target.is_file()
        {
            let ext = canon_target
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let content_type = docs_asset_content_type(&ext)
                .ok_or_else(|| ApiError::not_found("Documentation asset not found"))?;
            let bytes = tokio::fs::read(&canon_target)
                .await
                .map_err(|_| ApiError::not_found("Documentation asset not found"))?;
            return Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, content_type)
                .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
                .header(header::CACHE_CONTROL, "public, max-age=86400")
                .body(axum::body::Body::from(bytes))
                .map_err(|e| ApiError::internal(format!("Failed to build asset response: {e}")));
        }
    }

    if let Some(base) = remote_base {
        let location = format!("{base}/{clean_rel}");
        return Response::builder()
            .status(StatusCode::FOUND)
            .header(header::LOCATION, location)
            .header(header::CACHE_CONTROL, "public, max-age=3600")
            .body(axum::body::Body::empty())
            .map_err(|e| ApiError::internal(format!("Failed to build redirect response: {e}")));
    }

    Err(ApiError::not_found("Documentation asset not found"))
}
