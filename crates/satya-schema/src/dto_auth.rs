//! Authentication, account recovery, role, Google Drive OAuth status, and WebRTC ICE DTOs.

use crate::billing_dto::PlanTier;
use serde::{Deserialize, Serialize};

/// HTTP request body for `POST /api/auth/register`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegisterRequest {
    /// Desired unique account username.
    pub username: String,
    /// Plaintext account password (hashed with Argon2id on the server).
    pub password: String,
    /// Initial display or character name.
    pub display_name: String,
    /// Optional unique email address for offline GM notifications and directory lookup.
    #[serde(default)]
    pub email: Option<String>,
}

/// HTTP request body for `POST /api/auth/login`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoginRequest {
    /// Account username to authenticate.
    pub username: String,
    /// Account password to verify against the stored Argon2id hash.
    pub password: String,
}

/// HTTP request body for `POST /api/auth/logout`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LogoutRequest {
    /// Optional active `session_id` to associate with the logout lifecycle event.
    pub session_id: Option<String>,
    /// Optional reason string recorded in [`crate::events::SessionLifecycleEvent`].
    pub reason: Option<String>,
}

/// HTTP request body for `POST /api/auth/recovery/request`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AccountRecoveryRequest {
    /// Registered email address or username (with optional leading `@`).
    pub identifier: String,
}

/// Uniform anti-enumeration HTTP response for `POST /api/auth/recovery/request`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AccountRecoveryResponse {
    /// Status string (always `"accepted"` on valid input).
    pub status: String,
    /// Human-readable confirmation message.
    pub message: String,
}

/// HTTP request body for `POST /api/auth/recovery/confirm`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PasswordResetConfirmRequest {
    /// Single-use password reset token delivered via recovery email.
    pub token: String,
    /// New account password meeting platform password policy.
    pub new_password: String,
}

/// HTTP response body returned after a successful `POST /api/auth/recovery/confirm`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PasswordResetConfirmResponse {
    /// Status string (`"reset"`).
    pub status: String,
    /// Canonical lowercase username of the recovered account.
    pub username: String,
    /// Human-readable confirmation message.
    pub message: String,
}

crate::define_wire_enum! {
    /// Platform-wide account role controlling administrative APIs while preserving universal
    /// quota-governed campaign and session ownership.
    #[derive(Default)]
    pub enum AccountRole {
        /// Standard authenticated user who owns campaigns/sessions (subject to quotas) and can search/join others.
        #[default]
        User => ("USER", "User"),
        /// Game Master / Host account authorized to create campaigns and sessions (subject to quotas).
        Gm => ("GM", "Game Master"),
        /// Platform administrator with expanded quotas plus Apache Iggy Inspector and RBAC administration.
        Admin => ("ADMIN", "Administrator"),
    }
}

impl AccountRole {
    /// Returns the uppercase database string representation (`"USER"`, `"GM"`, or `"ADMIN"`).
    #[must_use]
    pub const fn as_db_str(self) -> &'static str {
        self.as_str()
    }

    /// Parses a database role string (`"ADMIN"`, `"GM"`, or `"USER"`) into an [`AccountRole`].
    #[must_use]
    pub fn from_db_str(raw: &str) -> Self {
        Self::from_code_str(raw).unwrap_or_default()
    }

    /// Returns `true` when this account role is authorized to create campaigns and host sessions.
    ///
    /// All authenticated account roles (`USER`, `GM`, `ADMIN`) can own campaigns and sessions,
    /// governed by per-user quotas and rate limits; `ADMIN` remains reserved for Iggy/RBAC tools.
    #[must_use]
    pub const fn can_host_sessions(self) -> bool {
        matches!(self, Self::User | Self::Gm | Self::Admin)
    }
}

/// HTTP response body returned upon successful user registration or login.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuthSuccessResponse {
    /// Bearer token authorizing subsequent session creation, join, leave, or logout calls.
    pub auth_token: String,
    /// Persistent UUIDv7 identifier of the authenticated user account.
    pub user_id: String,
    /// Canonical lowercase username of the authenticated user account.
    pub username: String,
    /// Default display name associated with the user account.
    pub display_name: String,
    /// Platform-level account role (`USER`, `GM`, or `ADMIN`).
    #[serde(default)]
    pub account_role: AccountRole,
    /// Billing plan tier (`FREE`, `PRO`, or `GUILD`), independent of authorization role.
    #[serde(default)]
    pub plan_tier: PlanTier,
    /// Optional email address associated with the caller's own account (never exposed to other users).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}

/// HTTP request body for `POST /api/auth/google` linking an authenticated user's Google identity
/// and optional ephemeral `drive.file` access token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoogleAuthLinkRequest {
    /// Opaque Google OIDC subject identifier (`sub`) or local dev Google identifier.
    pub google_sub: String,
    /// Optional display label for the linked Google identity (never broadcast to other players).
    #[serde(default)]
    pub google_display_hint: Option<String>,
    /// Optional short-lived OAuth 2.0 `drive.file` access token held strictly in memory.
    #[serde(default)]
    pub access_token: Option<String>,
}

/// HTTP response body for `POST /api/auth/google` and `GET /api/auth/google/status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoogleAuthStatusResponse {
    /// Authenticated Satya `user_id`.
    pub user_id: String,
    /// Whether a Google identity is linked to this Satya account.
    pub google_linked: bool,
    /// Opaque Google subject identifier (`sub`), if linked.
    pub google_sub: Option<String>,
    /// Whether an active in-memory `drive.file` access token is available for single-file Picker imports.
    pub has_ephemeral_drive_token: bool,
    /// Enforced OAuth scope (`"https://www.googleapis.com/auth/drive.file"`).
    pub enforced_scope: String,
    /// Optional server-configured Google Cloud OAuth 2.0 Web Client ID for `drive.file`.
    #[serde(default)]
    pub google_oauth_client_id: Option<String>,
    /// Optional server-configured Google Picker API Key for `google.picker.PickerBuilder`.
    #[serde(default)]
    pub google_picker_api_key: Option<String>,
}

/// Single WebRTC ICE server descriptor (`stun:`, `turn:`, or `turns:`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IceServerEntry {
    /// One or more STUN/TURN URIs for this ICE server entry.
    pub urls: Vec<String>,
    /// Optional short-lived TURN username.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    /// Optional short-lived TURN credential.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential: Option<String>,
}

/// Response returned by `GET /api/sessions/:session_id/ice-servers`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionIceServersResponse {
    /// Session ID these ICE credentials are scoped to.
    pub session_id: String,
    /// Ordered list of STUN and optional TURN servers for `RTCPeerConnection`.
    pub ice_servers: Vec<IceServerEntry>,
    /// `true` when at least one `turn:` or `turns:` relay server is included.
    pub turn_available: bool,
    /// `true` when the client may enforce `iceTransportPolicy: "relay"` to hide its IP address.
    pub relay_only_supported: bool,
    /// `true` when only direct P2P STUN is configured and public-host peers should acknowledge IP visibility.
    pub ip_disclosure_required: bool,
    /// Recommended maximum portrait video width in pixels.
    pub recommended_video_max_width: u32,
    /// Recommended maximum portrait video height in pixels.
    pub recommended_video_max_height: u32,
    /// Recommended maximum video framerate in frames per second.
    pub recommended_video_max_fps: u32,
    /// Recommended maximum video sender bitrate in bits per second.
    pub recommended_video_max_bitrate_bps: u32,
    /// Credential lifetime in seconds.
    pub ttl_secs: u64,
}
