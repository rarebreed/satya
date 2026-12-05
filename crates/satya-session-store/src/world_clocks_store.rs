//! Session World Clocks, Operational `Heat` (`0-10`), and Jurisdiction [`satya_schema::EconomicTier`]
//! persistence helpers shared between HTTP endpoints and Omnisearch.

use chrono::Utc;
use satya_campaign::{apply_world_ledger_update, seed_default_world_ledger};
use satya_maps::SectorPreset;
use satya_maps::map_gen_zoning::default_zoning_and_tier;
use satya_schema::{SessionWorldLedger, UpdateWorldLedgerRequest, WorldLedgerUpdateResponse};
use sqlx::Row;

use crate::AuthAndSessionManager;

/// Loads the persistent [`SessionWorldLedger`] for `session_id`, seeding canonical
/// campaign-pack faction clocks and map jurisdiction defaults if absent.
///
/// Falls back to `ctx.campaign_tag` (then `session_id`) when seeding `campaign_tag`, matching
/// session campaign continuity across linked chapters.
pub async fn get_or_init_world_ledger(
    auth: &AuthAndSessionManager,
    campaign_pack: &str,
    session_id: &str,
) -> SessionWorldLedger {
    let sid = session_id.trim();
    let pool = auth.db_pool();

    if let Ok(Some(row)) =
        sqlx::query("SELECT ledger_json FROM session_world_ledger WHERE session_id = ?1")
            .bind(sid)
            .fetch_optional(pool)
            .await
    {
        let raw_json: String = row.try_get("ledger_json").unwrap_or_default();
        if let Ok(ledger) = serde_json::from_str::<SessionWorldLedger>(&raw_json) {
            return ledger;
        }
    }

    let gm_ctx_opt = auth.get_session_gm_context(sid).await;
    let (pack_id, pack_spec) = satya_campaign::resolve_campaign_pack_spec(Some(campaign_pack));
    let default_preset =
        SectorPreset::from_code_str(&pack_spec.default_sector_preset).unwrap_or_default();
    let (campaign_tag, sector_preset) = match gm_ctx_opt {
        Some((ctx, _)) => {
            let preset = ctx
                .active_map
                .as_ref()
                .and_then(|m| m.theme_preset.as_deref())
                .and_then(SectorPreset::from_code_str)
                .unwrap_or(default_preset);
            let tag = ctx
                .campaign_tag
                .filter(|s| !s.trim().is_empty())
                .or_else(|| {
                    ctx.active_map
                        .as_ref()
                        .map(|m| m.map_id.clone())
                        .filter(|s| !s.trim().is_empty())
                })
                .unwrap_or_else(|| sid.to_string());
            (tag, preset)
        }
        None => (sid.to_string(), default_preset),
    };

    let (zoning, tier) = default_zoning_and_tier(sector_preset);
    let mut ledger = seed_default_world_ledger(sid, &campaign_tag, &pack_id, tier, zoning);
    ledger.updated_at_us = Utc::now().timestamp_micros();

    if let Ok(encoded) = serde_json::to_string(&ledger) {
        let _ = sqlx::query(
            r#"
            INSERT INTO session_world_ledger (session_id, ledger_json, updated_at_us)
            VALUES (?1, ?2, ?3)
            ON CONFLICT(session_id) DO NOTHING
            "#,
        )
        .bind(sid)
        .bind(encoded)
        .bind(ledger.updated_at_us)
        .execute(pool)
        .await;
    }

    ledger
}

/// Applies `req` to `session_id`'s [`SessionWorldLedger`], persists the updated snapshot,
/// and returns [`WorldLedgerUpdateResponse`] with any triggered world alerts.
pub async fn update_world_ledger(
    auth: &AuthAndSessionManager,
    campaign_pack: &str,
    session_id: &str,
    req: &UpdateWorldLedgerRequest,
) -> WorldLedgerUpdateResponse {
    let sid = session_id.trim();
    let mut ledger = get_or_init_world_ledger(auth, campaign_pack, sid).await;
    let triggered_events = apply_world_ledger_update(&mut ledger, req);
    ledger.updated_at_us = Utc::now().timestamp_micros();

    if let Ok(encoded) = serde_json::to_string(&ledger) {
        let _ = sqlx::query(
            r#"
            INSERT INTO session_world_ledger (session_id, ledger_json, updated_at_us)
            VALUES (?1, ?2, ?3)
            ON CONFLICT(session_id) DO UPDATE SET
                ledger_json   = excluded.ledger_json,
                updated_at_us = excluded.updated_at_us
            "#,
        )
        .bind(sid)
        .bind(encoded)
        .bind(ledger.updated_at_us)
        .execute(auth.db_pool())
        .await;
    }

    WorldLedgerUpdateResponse {
        ledger,
        triggered_events,
    }
}
