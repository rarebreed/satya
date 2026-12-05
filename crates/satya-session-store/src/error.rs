//! Typed store and domain validation error definitions for [`satya_session_store`].

use thiserror::Error;

/// Canonical typed error returned by `satya-session-store` persistence and authorization operations.
#[derive(Debug, Error)]
pub enum StoreError {
    /// Requested entity or session record does not exist.
    #[error("{0}")]
    NotFound(String),

    /// Caller authentication failed or token/password was invalid or expired.
    #[error("{0}")]
    Unauthorized(String),

    /// Authenticated caller lacks privileges or ownership for the target resource.
    #[error("{0}")]
    Forbidden(String),

    /// Request conflicts with current persisted resource state (duplicate key or stale status).
    #[error("{0}")]
    Conflict(String),

    /// Account or resource quota limit reached.
    #[error("{0}")]
    QuotaExceeded(String),

    /// Caller supplied malformed input, out-of-range parameters, or unsafe paths/URLs.
    #[error("{0}")]
    Validation(String),

    /// Document or content upload violated safety/guardrail filters (`422 Unprocessable Entity`).
    #[error("{0}")]
    SafetyRejected(String),

    /// SQLite persistence or serialization failure.
    #[error("Database error: {0}")]
    Db(#[from] sqlx::Error),

    /// Unexpected internal error.
    #[error("{0}")]
    Internal(#[from] anyhow::Error),
}

impl StoreError {
    /// Classifies an [`anyhow::Error`] message emitted by legacy helpers into the appropriate
    /// HTTP-mappable [`StoreError`] variant.
    #[must_use]
    pub fn classify_anyhow(err: anyhow::Error) -> Self {
        let msg = err.to_string();
        if msg.starts_with("Quota exceeded:") {
            Self::QuotaExceeded(msg)
        } else if msg.contains("does not exist") || msg.contains("not found") {
            Self::NotFound(msg)
        } else if msg.contains("Only ")
            || msg.contains("cannot ")
            || msg.contains("Cannot ")
            || msg.contains("not an active participant")
            || msg.contains("belongs to another session")
        {
            Self::Forbidden(msg)
        } else if msg.contains("already ") || msg.contains("exists") {
            Self::Conflict(msg)
        } else {
            Self::Validation(msg)
        }
    }
}

/// Typed validation and content-safety error returned by [`crate::sanitize_and_guard_gm_document`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GmDocSanitizeError {
    /// Title was empty after trimming control characters.
    #[error("Document title cannot be empty")]
    EmptyTitle,

    /// Upload contained NUL bytes indicating binary content instead of UTF-8 text/Markdown/CSV.
    #[error("Binary file uploads are not permitted; only UTF-8 text, Markdown, or CSV is allowed")]
    BinaryNotPermitted,

    /// Raw text exceeded [`crate::MAX_GM_DOC_BYTES`].
    #[error("Document exceeds maximum allowed size of {max_bytes} bytes (32 KB)")]
    TooLarge {
        /// Maximum permitted byte length.
        max_bytes: usize,
    },

    /// Content matched a prohibited adult/explicit safety marker.
    #[error("Document rejected by Satya safety filter: adult or explicit content is not permitted")]
    SafetyFilter,

    /// Body became empty after stripping HTML/script tags and control characters.
    #[error("Document body is empty after stripping non-text elements")]
    EmptyAfterSanitize,
}

impl From<GmDocSanitizeError> for StoreError {
    fn from(err: GmDocSanitizeError) -> Self {
        match err {
            GmDocSanitizeError::SafetyFilter => Self::SafetyRejected(err.to_string()),
            other => Self::Validation(other.to_string()),
        }
    }
}
