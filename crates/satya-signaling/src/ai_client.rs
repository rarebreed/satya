//! Pooled internal HTTP client shim re-exporting [`satya_ai_bridge::client`].

pub use satya_ai_bridge::client::*;

use satya_session_store::SessionAiGmVault;

use crate::state::SignalingAppState;

/// Resolves the active session AI provider configuration from `vault_opt` + `state.storage.config().ai_gm`.
#[must_use]
pub fn resolve_session_ai_provider_config(
    state: &SignalingAppState,
    vault_opt: Option<&SessionAiGmVault>,
) -> ResolvedAiProviderConfig {
    resolve_ai_provider_config(&state.storage.config().ai_gm, vault_opt)
}
