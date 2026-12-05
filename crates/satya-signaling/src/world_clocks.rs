//! Persistent Session World Clocks, Operational `Heat` (`0-10`), and Jurisdiction [`EconomicTier`]
//! HTTP endpoints (`GET`/`POST /api/sessions/:session_id/world-ledger` and
//! `/api/gm/sessions/:session_id/world-ledger`).
//!
//! Ensures:
//! - Persistence and seeding live in [`satya_session_store::world_clocks_store`].
//! - Non-GM players only receive `player_visible` clocks and `active_incidents` (secrets redacted),
//!   and `spoiler_shield=true` lets `SoloGm` view the player-safe redacted state.

use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use satya_campaign::filter_world_ledger_for_viewer;
use satya_schema::{SessionWorldLedger, UpdateWorldLedgerRequest, WorldLedgerUpdateResponse};
pub use satya_session_store::{get_or_init_world_ledger, update_world_ledger};

use crate::api_auth::{ApiError, CallerIdentity, SessionAccess, SpoilerShieldQuery};
use crate::state::SignalingAppState;

/// Fetches the role-filtered [`SessionWorldLedger`] for `session_id`
/// (`GET /api/sessions/:session_id/world-ledger` or `/api/gm/sessions/:session_id/world-ledger`).
pub async fn get_session_world_ledger_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    Query(shield): Query<SpoilerShieldQuery>,
    caller: CallerIdentity,
) -> Result<Json<SessionWorldLedger>, ApiError> {
    let sid = session_id.trim();
    let access = SessionAccess::resolve(&state, sid, &caller).await?;
    let can_see_gm = access.can_view_gm_secrets(shield.spoiler_shield);
    let ledger = get_or_init_world_ledger(&state.auth, &state.campaign_pack, sid).await;
    Ok(Json(filter_world_ledger_for_viewer(&ledger, can_see_gm)))
}

/// Mutates `session_id`'s Operational Heat, jurisdiction tier, or faction progress clocks
/// (`POST /api/sessions/:session_id/world-ledger` or `/api/gm/sessions/:session_id/world-ledger`).
pub async fn update_session_world_ledger_handler(
    State(state): State<Arc<SignalingAppState>>,
    Path(session_id): Path<String>,
    caller: CallerIdentity,
    Json(req): Json<UpdateWorldLedgerRequest>,
) -> Result<Json<WorldLedgerUpdateResponse>, ApiError> {
    let sid = session_id.trim();
    let access = SessionAccess::resolve(&state, sid, &caller).await?;
    access.require_gm_manager().map_err(|_| {
        ApiError::forbidden(
            "Only the Game Master or Solo Host can mutate world clocks and Operational Heat",
        )
    })?;

    let updated = update_world_ledger(&state.auth, &state.campaign_pack, sid, &req).await;
    Ok(Json(updated))
}
