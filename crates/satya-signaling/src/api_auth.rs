//! Shared Axum HTTP error mapping ([`ApiError`]), request authentication extractors,
//! consolidated session GM authorization ([`SessionAccess`]), and safe attachment helpers.

use std::sync::Arc;

use axum::{
    Json,
    body::Body,
    extract::FromRequestParts,
    http::{HeaderMap, HeaderValue, Method, StatusCode, header, request::Parts},
    response::{IntoResponse, Response},
};
use satya_schema::{AccountRole, Participant, ParticipantKind, SessionRole};
use satya_session_store::{
    GmDocSanitizeError, StoreError, UserAccount, ct_eq_str, sanitize_asset_filename,
};
use serde::Deserialize;
use serde_json::json;

use crate::gm_api::resolve_effective_gm_service_token;
use crate::state::SignalingAppState;

/// Canonical JSON HTTP error response returned across all `satya-signaling` endpoints.
#[derive(Debug)]
pub struct ApiError {
    /// HTTP status code returned to caller.
    pub status: StatusCode,
    /// Human-readable diagnostic stored under JSON `"error"`.
    pub message: String,
    /// Optional retry delay included as `"retry_after_secs"` on `429` rate-limit errors.
    pub retry_after_secs: Option<u64>,
}

impl ApiError {
    /// Constructs a JSON `{ "error": message }` response with `status`.
    #[must_use]
    pub fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
            retry_after_secs: None,
        }
    }

    /// `400 Bad Request` error.
    #[must_use]
    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, msg)
    }

    /// `401 Unauthorized` error.
    #[must_use]
    pub fn unauthorized(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::UNAUTHORIZED, msg)
    }

    /// `403 Forbidden` error.
    #[must_use]
    pub fn forbidden(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, msg)
    }

    /// `404 Not Found` error.
    #[must_use]
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, msg)
    }

    /// `409 Conflict` error.
    #[must_use]
    pub fn conflict(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, msg)
    }

    /// `413 Payload Too Large` error.
    #[must_use]
    pub fn payload_too_large(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::PAYLOAD_TOO_LARGE, msg)
    }

    /// `422 Unprocessable Entity` error (e.g. safety filter rejection).
    #[must_use]
    pub fn safety_rejected(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::UNPROCESSABLE_ENTITY, msg)
    }

    /// `429 Too Many Requests` error with optional `retry_after_secs` payload field.
    #[must_use]
    pub fn too_many_requests(msg: impl Into<String>, retry_after_secs: Option<u64>) -> Self {
        Self {
            status: StatusCode::TOO_MANY_REQUESTS,
            message: msg.into(),
            retry_after_secs,
        }
    }

    /// `500 Internal Server Error`.
    #[must_use]
    pub fn internal(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, msg)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        if let Some(secs) = self.retry_after_secs {
            let mut resp = (
                self.status,
                Json(json!({ "error": self.message, "retry_after_secs": secs })),
            )
                .into_response();
            if let Ok(val) = HeaderValue::from_str(&secs.to_string()) {
                resp.headers_mut().insert(header::RETRY_AFTER, val);
            }
            resp
        } else {
            (self.status, Json(json!({ "error": self.message }))).into_response()
        }
    }
}

impl From<StoreError> for ApiError {
    fn from(err: StoreError) -> Self {
        match err {
            StoreError::NotFound(m) => Self::not_found(m),
            StoreError::Unauthorized(m) => Self::unauthorized(m),
            StoreError::Forbidden(m) => Self::forbidden(m),
            StoreError::Conflict(m) => Self::conflict(m),
            StoreError::QuotaExceeded(m) => Self::too_many_requests(m, None),
            StoreError::Validation(m) => Self::bad_request(m),
            StoreError::SafetyRejected(m) => Self::safety_rejected(m),
            StoreError::Db(e) => Self::internal(format!("Database error: {e}")),
            StoreError::Internal(e) => Self::internal(e.to_string()),
        }
    }
}

impl From<GmDocSanitizeError> for ApiError {
    fn from(err: GmDocSanitizeError) -> Self {
        StoreError::from(err).into()
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(err: sqlx::Error) -> Self {
        StoreError::Db(err).into()
    }
}

/// Cookie name storing the `HttpOnly` bearer session token for browser clients.
pub const AUTH_COOKIE_NAME: &str = "satya_session";

/// Transport mechanism used to present the caller's authentication credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthTransport {
    /// Explicit `Authorization: Bearer <token>` header.
    Bearer,
    /// Browser `HttpOnly` `satya_session` cookie.
    Cookie,
}

/// Returns `true` when the incoming request arrived over TLS (native or trusted reverse proxy).
#[must_use]
pub fn is_request_https(state: &SignalingAppState, headers: &HeaderMap) -> bool {
    let forwarded_https = crate::rate_limit::trusted_proxy_hops() > 0
        && headers
            .get("x-forwarded-proto")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("https"));
    state.tls_enabled || forwarded_https
}

/// Builds a `Set-Cookie` header value setting the `HttpOnly` session cookie.
#[must_use]
pub fn build_auth_cookie_header(token: &str, max_age_secs: i64, is_https: bool) -> HeaderValue {
    let secure_attr = if is_https { "; Secure" } else { "" };
    let cookie = format!(
        "{AUTH_COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={}{secure_attr}",
        max_age_secs.max(0)
    );
    HeaderValue::from_str(&cookie)
        .unwrap_or_else(|_| HeaderValue::from_static("satya_session=; HttpOnly; Path=/; Max-Age=0"))
}

/// Builds a `Set-Cookie` header value clearing the `HttpOnly` session cookie.
#[must_use]
pub fn build_clear_auth_cookie_header(is_https: bool) -> HeaderValue {
    build_auth_cookie_header("", 0, is_https)
}

/// Extracts the `satya_session` cookie value from HTTP `Cookie` headers.
#[must_use]
pub fn extract_cookie_token(headers: &HeaderMap) -> Option<String> {
    for raw_hdr in headers.get_all(header::COOKIE) {
        let Ok(cookie_str) = raw_hdr.to_str() else {
            continue;
        };
        for part in cookie_str.split(';') {
            let trimmed = part.trim();
            if let Some(val) = trimmed.strip_prefix(AUTH_COOKIE_NAME)
                && let Some(raw_val) = val.strip_prefix('=')
            {
                let clean = raw_val.trim();
                if !clean.is_empty() {
                    return Some(clean.to_string());
                }
            }
        }
    }
    None
}

fn is_mutating_method(method: &Method) -> bool {
    !matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS)
}

fn verify_cookie_csrf(
    method: Option<&Method>,
    headers: &HeaderMap,
    uri_authority: Option<&str>,
) -> Result<(), ApiError> {
    let requires_csrf = method.is_none_or(is_mutating_method);
    if !requires_csrf {
        return Ok(());
    }
    let has_csrf_hdr = headers
        .get("x-satya-requested-with")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.trim() == "1");
    if !has_csrf_hdr {
        return Err(ApiError::forbidden(
            "Missing CSRF header for cookie-authenticated request",
        ));
    }
    if let Err((_, msg)) = crate::security::verify_http_same_origin(headers, uri_authority) {
        return Err(ApiError::forbidden(msg));
    }
    Ok(())
}

async fn verify_auth_from_parts(
    state: &SignalingAppState,
    method: Option<&Method>,
    headers: &HeaderMap,
    uri_authority: Option<&str>,
) -> Result<(UserAccount, String, AuthTransport), ApiError> {
    if let Some(auth_hdr) = headers.get(header::AUTHORIZATION).and_then(|h| h.to_str().ok()) {
        let user = state
            .auth
            .verify_auth_token(auth_hdr)
            .await
            .ok_or_else(|| ApiError::unauthorized("Invalid or expired auth token"))?;
        return Ok((user, auth_hdr.to_string(), AuthTransport::Bearer));
    }

    if let Some(cookie_tok) = extract_cookie_token(headers) {
        verify_cookie_csrf(method, headers, uri_authority)?;
        let user = state
            .auth
            .verify_auth_token(&cookie_tok)
            .await
            .ok_or_else(|| ApiError::unauthorized("Invalid or expired auth session"))?;
        return Ok((user, cookie_tok, AuthTransport::Cookie));
    }

    Err(ApiError::unauthorized("Missing Authorization credential"))
}

/// Verifies the bearer token or session cookie present in `headers` (convenience helper for multipart handlers).
pub async fn verify_bearer_user(
    state: &SignalingAppState,
    headers: &HeaderMap,
) -> Result<UserAccount, ApiError> {
    verify_auth_from_parts(state, None, headers, None)
        .await
        .map(|(u, _, _)| u)
}

/// Verifies the internal AI GM / AI Player service token from `headers`.
pub fn verify_ai_service_headers(
    state: &SignalingAppState,
    headers: &HeaderMap,
) -> Result<(), ApiError> {
    let expected = resolve_effective_gm_service_token(state)
        .ok_or_else(|| ApiError::unauthorized("AI GM service token is not configured"))?;
    let auth_hdr = headers
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .ok_or_else(|| ApiError::unauthorized("Missing Authorization header for GM service"))?;
    let clean = auth_hdr.strip_prefix("Bearer ").unwrap_or(auth_hdr).trim();
    if clean.is_empty() || !ct_eq_str(clean, &expected) {
        return Err(ApiError::unauthorized("Invalid AI GM service_token"));
    }
    Ok(())
}

/// Extracts the target `session_id` from session-scoped `/api/gm/sessions/:id/...`
/// or `/api/sessions/:id/...` paths (excluding non-session verbs like `create` or `resume`).
#[must_use]
pub fn extract_session_id_from_api_path(path: &str) -> Option<&str> {
    if let Some(rest) = path.strip_prefix("/api/gm/sessions/") {
        let sid = rest.split('/').next().unwrap_or("").trim();
        return (!sid.is_empty()).then_some(sid);
    }
    if let Some(rest) = path.strip_prefix("/api/sessions/") {
        let sid = rest.split('/').next().unwrap_or("").trim();
        if !sid.is_empty()
            && !matches!(
                sid,
                "create" | "join" | "leave" | "saved" | "resume" | "import"
            )
        {
            return Some(sid);
        }
    }
    None
}

/// Verifies either the global internal AI service token OR a session-scoped `satya_agent_*`
/// local AI GM bridge token strictly bound to the session ID in `path`.
pub async fn verify_ai_service_or_agent_headers(
    state: &SignalingAppState,
    headers: &HeaderMap,
    path: &str,
) -> Result<(), ApiError> {
    if verify_ai_service_headers(state, headers).is_ok() {
        return Ok(());
    }
    let auth_hdr = headers
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .ok_or_else(|| ApiError::unauthorized("Missing Authorization header for GM service"))?;
    let clean = auth_hdr.strip_prefix("Bearer ").unwrap_or(auth_hdr).trim();
    if !clean.starts_with("satya_agent_") {
        return Err(ApiError::unauthorized("Invalid AI GM service_token"));
    }
    let target_sid = extract_session_id_from_api_path(path).ok_or_else(|| {
        ApiError::forbidden("AI agent token can only access its bound session endpoints")
    })?;
    state
        .ai_agent_bridge
        .verify_token_for_session(clean, target_sid)
        .await?;
    Ok(())
}

/// Axum extractor authenticating any registered user via `Authorization: Bearer <token>`.
pub struct AuthUser(pub UserAccount);

#[axum::async_trait]
impl FromRequestParts<Arc<SignalingAppState>> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<SignalingAppState>,
    ) -> Result<Self, Self::Rejection> {
        let uri_auth = parts.uri.authority().map(|a| a.as_str());
        let (user, _, _) =
            verify_auth_from_parts(state, Some(&parts.method), &parts.headers, uri_auth).await?;
        Ok(Self(user))
    }
}

/// Axum extractor returning the authenticated [`UserAccount`], raw credential, and [`AuthTransport`].
pub struct AuthBearer {
    /// Verified user account.
    pub user: UserAccount,
    /// Raw `Authorization` header string or session cookie value (used by logout to revoke the specific token).
    pub header_value: String,
    /// Whether authentication arrived via `Authorization` header or `HttpOnly` cookie.
    pub transport: AuthTransport,
}

#[axum::async_trait]
impl FromRequestParts<Arc<SignalingAppState>> for AuthBearer {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<SignalingAppState>,
    ) -> Result<Self, Self::Rejection> {
        let uri_auth = parts.uri.authority().map(|a| a.as_str());
        let (user, header_value, transport) =
            verify_auth_from_parts(state, Some(&parts.method), &parts.headers, uri_auth).await?;
        Ok(Self {
            user,
            header_value,
            transport,
        })
    }
}

/// Axum extractor requiring `AccountRole::Admin`.
pub struct AdminUser(pub UserAccount);

#[axum::async_trait]
impl FromRequestParts<Arc<SignalingAppState>> for AdminUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<SignalingAppState>,
    ) -> Result<Self, Self::Rejection> {
        let uri_auth = parts.uri.authority().map(|a| a.as_str());
        let (user, _, _) =
            verify_auth_from_parts(state, Some(&parts.method), &parts.headers, uri_auth).await?;
        if user.account_role != AccountRole::Admin {
            return Err(ApiError::forbidden("Admin privilege required"));
        }
        Ok(Self(user))
    }
}

/// Axum extractor requiring GM or Admin privileges (`AccountRole::can_host_sessions`).
pub struct HostUser(pub UserAccount);

#[axum::async_trait]
impl FromRequestParts<Arc<SignalingAppState>> for HostUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<SignalingAppState>,
    ) -> Result<Self, Self::Rejection> {
        let uri_auth = parts.uri.authority().map(|a| a.as_str());
        let (user, _, _) =
            verify_auth_from_parts(state, Some(&parts.method), &parts.headers, uri_auth).await?;
        if !user.account_role.can_host_sessions() {
            return Err(ApiError::forbidden(
                "GM or Admin account role required to perform this action",
            ));
        }
        Ok(Self(user))
    }
}

/// Axum extractor enforcing internal AI GM / AI Player service authentication.
pub struct AiServiceAuth;

#[axum::async_trait]
impl FromRequestParts<Arc<SignalingAppState>> for AiServiceAuth {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<SignalingAppState>,
    ) -> Result<Self, Self::Rejection> {
        verify_ai_service_or_agent_headers(state, &parts.headers, parts.uri.path()).await?;
        Ok(Self)
    }
}

/// Caller authenticated via either the internal AI GM service token OR a human user bearer token.
#[derive(Debug, Clone)]
pub enum CallerIdentity {
    /// Verified Python LangGraph AI GM or AI Player service call.
    AiService,
    /// Verified human user call.
    Human(UserAccount),
}

impl CallerIdentity {
    /// Returns `true` when invoked via the trusted internal AI service token.
    #[must_use]
    pub fn is_ai_service(&self) -> bool {
        matches!(self, Self::AiService)
    }

    /// Returns the human [`UserAccount`] if `Human`, or `None` for `AiService`.
    #[must_use]
    pub fn human(&self) -> Option<&UserAccount> {
        match self {
            Self::Human(u) => Some(u),
            Self::AiService => None,
        }
    }

    /// Returns the acting `user_id` (`"ai_gm_service"` when invoked by the AI service).
    #[must_use]
    pub fn effective_user_id(&self) -> &str {
        match self {
            Self::Human(u) => &u.user_id,
            Self::AiService => "ai_gm_service",
        }
    }

    /// Returns the acting display name (`"AI Game Master"` when invoked by the AI service).
    #[must_use]
    pub fn effective_display_name(&self) -> &str {
        match self {
            Self::Human(u) => &u.display_name,
            Self::AiService => "AI Game Master",
        }
    }
}

#[axum::async_trait]
impl FromRequestParts<Arc<SignalingAppState>> for CallerIdentity {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<SignalingAppState>,
    ) -> Result<Self, Self::Rejection> {
        if verify_ai_service_or_agent_headers(state, &parts.headers, parts.uri.path())
            .await
            .is_ok()
        {
            return Ok(Self::AiService);
        }
        let uri_auth = parts.uri.authority().map(|a| a.as_str());
        let (user, _, _) =
            verify_auth_from_parts(state, Some(&parts.method), &parts.headers, uri_auth).await?;
        Ok(Self::Human(user))
    }
}

/// Single-lookup session roster & GM/spoiler authorization snapshot for HTTP handlers.
#[derive(Debug, Clone)]
pub struct SessionAccess {
    /// Live (or SQLite-rehydrated) participant roster snapshot.
    pub roster: Vec<Participant>,
    /// True if the session currently has at least one human `SessionRole::Gm`.
    pub has_human_gm: bool,
    /// True if the caller holds `AiService`, Human `Gm`, Human `Host`, or `SoloGm`.
    pub can_manage_gm_table: bool,
    /// Caller's [`Participant`] record when authenticated as a live human roster member.
    pub caller_participant: Option<Participant>,
}

impl SessionAccess {
    /// Resolves session membership and GM permissions in a single roster lookup (rehydrating
    /// from SQLite if the session is not currently loaded in memory).
    pub async fn resolve(
        state: &SignalingAppState,
        session_id: &str,
        caller: &CallerIdentity,
    ) -> Result<Self, ApiError> {
        let sid = session_id.trim();
        let mut roster = state.auth.get_session_roster(sid).await;
        if roster.is_empty() && state.auth.rehydrate_session_from_db(sid).await.is_some() {
            roster = state.auth.get_session_roster(sid).await;
        }
        if roster.is_empty() && caller.is_ai_service() {
            return Ok(Self {
                roster,
                has_human_gm: false,
                can_manage_gm_table: true,
                caller_participant: None,
            });
        }

        let has_human_gm = roster
            .iter()
            .any(|p| p.participant_kind == ParticipantKind::Human && p.role == SessionRole::Gm);

        match caller {
            CallerIdentity::AiService => Ok(Self {
                roster,
                has_human_gm,
                can_manage_gm_table: true,
                caller_participant: None,
            }),
            CallerIdentity::Human(user) => {
                if roster.is_empty() {
                    return Err(ApiError::not_found(format!("Session '{sid}' not found")));
                }
                let Some(part) = roster.iter().find(|p| p.user_id == user.user_id).cloned() else {
                    return Err(ApiError::forbidden(format!(
                        "Caller '{}' is not an active participant in session '{sid}'",
                        user.username
                    )));
                };
                let can_manage = part.role.is_human_gm_or_co_gm();
                Ok(Self {
                    roster,
                    has_human_gm,
                    can_manage_gm_table: can_manage,
                    caller_participant: Some(part),
                })
            }
        }
    }

    /// Requires GM/Co-GM/Host or AI service management authorization (`403 Forbidden` otherwise).
    pub fn require_gm_manager(&self) -> Result<(), ApiError> {
        if self.can_manage_gm_table {
            Ok(())
        } else {
            Err(ApiError::forbidden(
                "Only the session Game Master or Solo Co-GM can perform this action",
            ))
        }
    }

    /// Evaluates whether the caller can view GM secrets after applying optional `spoiler_shield`.
    ///
    /// Preserves Satya's Solo-Co-GM spoiler shield contract: pure human `Gm`/`Host` and `AiService`
    /// always view secrets unless `spoiler_shield == true` for a `SoloGm` or non-GM player.
    #[must_use]
    pub fn can_view_gm_secrets(&self, spoiler_shield: bool) -> bool {
        let Some(ref part) = self.caller_participant else {
            return self.can_manage_gm_table;
        };
        if !part.role.is_human_gm_or_co_gm() {
            return false;
        }
        if spoiler_shield && part.role == SessionRole::SoloGm {
            return false;
        }
        true
    }

    /// Returns `true` if `session_id` exists either in live memory or persisted `saved_sessions`.
    pub async fn session_exists(state: &SignalingAppState, session_id: &str) -> bool {
        let sid = session_id.trim();
        if sid.is_empty() {
            return false;
        }
        if state.auth.sessions.read().await.contains_key(sid) {
            return true;
        }
        state.auth.load_saved_session_meta_from_db(sid).await.is_some()
    }

    /// Checks whether `user` may orchestrate AI GM / AI Player configuration or turn stepping
    /// (`Gm`, `Host`, `SoloGm`, `Player`, or the persisted session host/owner or `Admin`).
    ///
    /// Always returns `false` when `session_id` does not exist.
    pub async fn can_orchestrate_ai_session(
        state: &SignalingAppState,
        session_id: &str,
        user: &UserAccount,
    ) -> bool {
        let sid = session_id.trim();
        let guard = state.auth.sessions.read().await;
        if let Some(session) = guard.get(sid) {
            if user.account_role == AccountRole::Admin {
                return true;
            }
            let has_human_gm = session.roster.values().any(|p| {
                p.participant_kind == ParticipantKind::Human
                    && matches!(
                        p.role,
                        SessionRole::Gm | SessionRole::Host | SessionRole::SoloGm
                    )
            });
            if let Some(part) = session.roster.get(&user.user_id) {
                if matches!(
                    part.role,
                    SessionRole::Gm | SessionRole::Host | SessionRole::SoloGm
                ) {
                    return true;
                }
                // Players/observers may only orchestrate AI GM in solo/GM-less rooms they host or own.
                return !has_human_gm
                    && (session.host_user_id == user.user_id
                        || session.owner_user_id == user.user_id);
            }
            return session.host_user_id == user.user_id || session.owner_user_id == user.user_id;
        }
        drop(guard);
        if let Some((host_uid, _, _, _)) = state.auth.load_saved_session_meta_from_db(sid).await {
            return host_uid == user.user_id || user.account_role == AccountRole::Admin;
        }
        false
    }
}

/// Shared query string parameter controlling Solo-Co-GM spoiler masking across NPC, Lore,
/// Combat Tracker, World Clocks, and Omnisearch endpoints.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct SpoilerShieldQuery {
    /// When `true`, Solo Co-GMs see only player-facing public lore/stats without secret spoilers.
    #[serde(default)]
    pub spoiler_shield: bool,
}

/// Validated MIME allowlist for multimodal character and map assets (blocks XSS/SVG/HTML upload).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafeAssetMime {
    Png,
    Jpeg,
    Webp,
    Gif,
    Pdf,
    Glb,
    OctetStream,
}

impl SafeAssetMime {
    /// Parses a caller-supplied MIME string against the strict safe asset allowlist.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "image/png" => Some(Self::Png),
            "image/jpeg" | "image/jpg" => Some(Self::Jpeg),
            "image/webp" => Some(Self::Webp),
            "image/gif" => Some(Self::Gif),
            "application/pdf" => Some(Self::Pdf),
            "model/gltf-binary" => Some(Self::Glb),
            "application/octet-stream" => Some(Self::OctetStream),
            _ => None,
        }
    }

    /// Canonical wire MIME string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
            Self::Gif => "image/gif",
            Self::Pdf => "application/pdf",
            Self::Glb => "model/gltf-binary",
            Self::OctetStream => "application/octet-stream",
        }
    }

    /// Whether this MIME type is safe to serve inline (`true`) vs forcing `attachment` download.
    ///
    /// PDFs are served as `attachment` so untrusted PDF scripts never execute on the app origin.
    #[must_use]
    pub const fn safe_inline(self) -> bool {
        !matches!(self, Self::OctetStream | Self::Pdf)
    }

    /// Verifies that `bytes` starts with the expected magic signature for this MIME type.
    #[must_use]
    pub fn matches_magic_bytes(self, bytes: &[u8]) -> bool {
        match self {
            Self::Png => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
            Self::Jpeg => bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF,
            Self::Webp => bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
            Self::Gif => bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"),
            Self::Pdf => bytes.starts_with(b"%PDF-"),
            Self::Glb => bytes.starts_with(b"glTF"),
            Self::OctetStream => true,
        }
    }
}

/// Typed `Content-Disposition` policy for HTTP file downloads and inline previews.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentDispositionKind {
    /// `inline; filename="..."`
    Inline,
    /// `attachment; filename="..."`
    Attachment,
}

impl ContentDispositionKind {
    fn as_prefix(self) -> &'static str {
        match self {
            Self::Inline => "inline",
            Self::Attachment => "attachment",
        }
    }
}

/// Builds a sanitized HTTP download/preview response with `Content-Type`,
/// `Content-Disposition`, and `X-Content-Type-Options: nosniff`.
#[must_use]
pub fn attachment_response(
    mime: &str,
    disposition: ContentDispositionKind,
    filename: &str,
    bytes: Vec<u8>,
) -> Response {
    let safe_name = sanitize_asset_filename(filename);
    let disp_hdr = format!("{}; filename=\"{safe_name}\"", disposition.as_prefix());
    Response::builder()
        .status(StatusCode::OK)
        .header(
            header::CONTENT_TYPE,
            HeaderValue::from_str(mime)
                .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
        )
        .header(
            header::CONTENT_DISPOSITION,
            HeaderValue::from_str(&disp_hdr)
                .unwrap_or_else(|_| HeaderValue::from_static("attachment")),
        )
        .header(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        )
        .body(Body::from(bytes))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}
