//! Count-Up Tick Combat Tracker (`1 Tick = 0.25s`) state, tactical context, and patch DTOs.

use crate::events::MessageVisibility;
use crate::serde_defaults::default_public_visibility;
use serde::{Deserialize, Serialize};
use std::ops::{Deref, DerefMut};

/// Per-combatant tactical stance, Triad, weapon, and targeting configuration shared between
/// live [`CombatantTickEntry`] rows and [`UpdateCombatTrackerRequest`] patches.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatantTacticalState {
    /// Active melee Combat Posture code (`"aggressive"`, `"neutral"`, `"defensive"`, `"disengaging"`).
    #[serde(default)]
    pub posture: Option<String>,
    /// Active Ground Role (`"standing"`, `"neutral_ground"`, `"top"`, `"bottom"`).
    #[serde(default)]
    pub ground_role: Option<String>,
    /// Active Opening (*Suki*) tier (`"none"`, `"minor"`, `"clean"`).
    #[serde(default)]
    pub opening_tier: Option<String>,
    /// Active psychological Morale state (`"high"`, `"steady"`, `"rage"`, `"wavering"`, `"broken"`, `"panic"`).
    #[serde(default)]
    pub morale_state: Option<String>,
    /// Effective Coolness Under Fire rank (`0..=6`) in the active domain.
    #[serde(default)]
    pub effective_cuf_n: Option<u8>,
    /// Canonical `CombatTechniqueId` code for the combatant's planned or committed move.
    #[serde(default)]
    pub active_technique: Option<String>,
    /// Planned or committed Tactical Triad **Tempo** allocation.
    #[serde(default)]
    pub triad_t: Option<i32>,
    /// Planned or committed Tactical Triad **Control** allocation.
    #[serde(default)]
    pub triad_c: Option<i32>,
    /// Planned or committed Tactical Triad **Force** allocation.
    #[serde(default)]
    pub triad_f: Option<i32>,
    /// Remaining Post-Action Guard (`PAG`) after Commitment Exposure.
    #[serde(default)]
    pub post_action_guard: Option<i32>,
    /// Structural Commitment Exposure incurred by the current move.
    #[serde(default)]
    pub commitment_exposure: Option<i32>,
    /// Canonical `MeleeWeaponId` code when armed for close quarters.
    #[serde(default)]
    pub melee_weapon_id: Option<String>,
    /// Canonical `WeaponGripMode` code (`"one_handed"`, `"two_handed"`, `"half_sword_ricasso"`).
    #[serde(default)]
    pub weapon_grip: Option<String>,
    /// Canonical `CANONICAL_FIREARM_PRESETS` ID for ranged engagement.
    #[serde(default)]
    pub firearm_preset_id: Option<String>,
    /// Currently focused primary opponent `entity_id` (empty string clears in update patches).
    #[serde(default)]
    pub primary_target_id: Option<String>,
}

impl CombatantTacticalState {
    /// Returns `true` when any per-combatant tactical field is populated.
    #[must_use]
    pub const fn any_set(&self) -> bool {
        self.posture.is_some()
            || self.ground_role.is_some()
            || self.opening_tier.is_some()
            || self.morale_state.is_some()
            || self.effective_cuf_n.is_some()
            || self.active_technique.is_some()
            || self.triad_t.is_some()
            || self.triad_c.is_some()
            || self.triad_f.is_some()
            || self.post_action_guard.is_some()
            || self.commitment_exposure.is_some()
            || self.melee_weapon_id.is_some()
            || self.weapon_grip.is_some()
            || self.firearm_preset_id.is_some()
            || self.primary_target_id.is_some()
    }

    /// Merges non-`None` sanitized patch fields from `patch` into `self`.
    pub fn apply_patch_sanitized(&mut self, patch: &Self) {
        if let Some(ref p) = patch.posture {
            self.posture = Some(p.clone());
        }
        if let Some(ref g) = patch.ground_role {
            self.ground_role = Some(g.clone());
        }
        if let Some(ref o) = patch.opening_tier {
            self.opening_tier = Some(o.clone());
        }
        if let Some(ref m) = patch.morale_state {
            self.morale_state = Some(m.clone());
        }
        if let Some(cuf) = patch.effective_cuf_n {
            self.effective_cuf_n = Some(cuf.min(6));
        }
        if let Some(ref tech) = patch.active_technique {
            self.active_technique = Some(tech.clone());
        }
        if let Some(tt) = patch.triad_t {
            self.triad_t = Some(tt.max(0));
        }
        if let Some(tc) = patch.triad_c {
            self.triad_c = Some(tc.max(0));
        }
        if let Some(tf) = patch.triad_f {
            self.triad_f = Some(tf.max(0));
        }
        if let Some(pag) = patch.post_action_guard {
            self.post_action_guard = Some(pag.max(0));
        }
        if let Some(exp) = patch.commitment_exposure {
            self.commitment_exposure = Some(exp.max(0));
        }
        if let Some(ref mw) = patch.melee_weapon_id {
            self.melee_weapon_id = (!mw.trim().is_empty()).then(|| mw.clone());
        }
        if let Some(ref grip) = patch.weapon_grip {
            self.weapon_grip = Some(grip.clone());
        }
        if let Some(ref fw) = patch.firearm_preset_id {
            self.firearm_preset_id = Some(fw.clone());
        }
        if let Some(ref pt) = patch.primary_target_id {
            let trimmed = pt.trim();
            self.primary_target_id = (!trimmed.is_empty()).then(|| trimmed.to_string());
        }
    }

    /// Returns a freshly sanitized copy suitable for newly inserted combatants.
    #[must_use]
    pub fn sanitized_clone(&self) -> Self {
        let mut out = Self::default();
        out.apply_patch_sanitized(self);
        out
    }
}

/// Shared table-wide Combat Tab & Measure/Range state across [`CombatTrackerState`] and [`UpdateCombatTrackerRequest`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatTableContext {
    /// Shared table Combat Tab mode (`"melee"` or `"ranged"`).
    #[serde(default)]
    pub combat_mode: Option<String>,
    /// Active close-quarters Measure Band (`"out_of_measure"` .. `"ground_dominant"`).
    #[serde(default)]
    pub measure_band: Option<String>,
    /// Shared ranged engagement distance in meters.
    #[serde(default)]
    pub ranged_distance_m: Option<i32>,
    /// Shared ranged target cover external difficulty modifier (`0`, `2`, `4`, `6`).
    #[serde(default)]
    pub ranged_cover_mod: Option<i32>,
}

impl CombatTableContext {
    /// Returns `true` when all table-wide context fields are unset.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.combat_mode.is_none()
            && self.measure_band.is_none()
            && self.ranged_distance_m.is_none()
            && self.ranged_cover_mod.is_none()
    }

    /// Applies non-`None` sanitized table context fields from `patch`.
    /// Switching `combat_mode` clears stale cross-mode fields (`ranged_distance_m`/`ranged_cover_mod`
    /// on `"melee"`, `measure_band` on `"ranged"`) unless explicitly provided in `patch`.
    pub fn apply_patch(&mut self, patch: &Self) {
        if let Some(ref mode) = patch.combat_mode {
            let trimmed = mode.trim().to_ascii_lowercase();
            if trimmed == "melee" {
                if patch.ranged_distance_m.is_none() {
                    self.ranged_distance_m = None;
                }
                if patch.ranged_cover_mod.is_none() {
                    self.ranged_cover_mod = None;
                }
            } else if trimmed == "ranged" && patch.measure_band.is_none() {
                self.measure_band = None;
            }
            self.combat_mode = Some(mode.clone());
        }
        if let Some(ref measure) = patch.measure_band {
            self.measure_band = Some(measure.clone());
        }
        if let Some(dist_m) = patch.ranged_distance_m {
            self.ranged_distance_m = Some(dist_m.max(0));
        }
        if let Some(cov) = patch.ranged_cover_mod {
            self.ranged_cover_mod = Some(cov.max(0));
        }
    }
}

/// Per-combatant readiness and stance entry on the Satya Count-Up Tick timeline (`1 Tick = 0.25s`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatantTickEntry {
    pub entity_id: String,
    pub display_name: String,
    pub role_or_faction: String,
    pub ooda_score: i32,
    pub next_action_tick: u32,
    #[serde(default)]
    pub active_stance: Option<String>,
    #[serde(default)]
    pub fatigue_level: i32,
    #[serde(default)]
    pub wound_shock: i32,
    /// Optional tactical map X grid coordinate stub (`0..grid_width`).
    #[serde(default)]
    pub grid_x: Option<i32>,
    /// Optional tactical map Y grid coordinate stub (`0..grid_height`).
    #[serde(default)]
    pub grid_y: Option<i32>,
    /// Optional named tactical zone or cover position stub (e.g. `"Core Console"`, `"Entry Bulkhead"`).
    #[serde(default)]
    pub zone_label: Option<String>,
    /// Visibility tier of this combatant entry (`PUBLIC` default, or `GM_ONLY` for hidden foes).
    #[serde(default = "default_public_visibility")]
    pub visibility: MessageVisibility,
    /// True during sudden unoriented crisis / startle shock.
    #[serde(default)]
    pub is_unoriented_crisis: bool,
    /// True when the firearm is braced against cover/bipod/prone (`-3` Recoil `R`).
    #[serde(default)]
    pub ranged_braced: bool,
    /// Per-combatant tactical posture, triad, weapon, and focus target fields.
    #[serde(flatten)]
    pub tactical: CombatantTacticalState,
    /// Opponent `entity_id`s engaged in close-quarters melee (`1v1` or `1vMany`).
    #[serde(default)]
    pub engaged_opponent_ids: Vec<String>,
    /// Selected opponent `entity_id`s for ranged targeting.
    #[serde(default)]
    pub selected_target_ids: Vec<String>,
}

impl Deref for CombatantTickEntry {
    type Target = CombatantTacticalState;

    fn deref(&self) -> &Self::Target {
        &self.tactical
    }
}

impl DerefMut for CombatantTickEntry {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.tactical
    }
}

impl Default for CombatantTickEntry {
    fn default() -> Self {
        Self {
            entity_id: String::new(),
            display_name: String::new(),
            role_or_faction: String::new(),
            ooda_score: 10,
            next_action_tick: 1,
            active_stance: None,
            fatigue_level: 0,
            wound_shock: 0,
            grid_x: None,
            grid_y: None,
            zone_label: None,
            visibility: MessageVisibility::Public,
            is_unoriented_crisis: false,
            ranged_braced: false,
            tactical: CombatantTacticalState::default(),
            engaged_opponent_ids: Vec::new(),
            selected_target_ids: Vec::new(),
        }
    }
}

/// Authoritative Satya Count-Up Tick Combat Tracker state for a session (`1 Tick = 0.25s`, `1 Window = 20 Ticks = 5.0s`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatTrackerState {
    pub session_id: String,
    pub combat_active: bool,
    pub round: u32,
    pub tick: u32,
    #[serde(default)]
    pub combatants: Vec<CombatantTickEntry>,
    pub updated_at_us: i64,
    /// Shared table-wide Combat Tab mode, measure band, and ranged geometry.
    #[serde(flatten)]
    pub table: CombatTableContext,
}

impl Deref for CombatTrackerState {
    type Target = CombatTableContext;

    fn deref(&self) -> &Self::Target {
        &self.table
    }
}

impl DerefMut for CombatTrackerState {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.table
    }
}

impl Default for CombatTrackerState {
    fn default() -> Self {
        Self {
            session_id: String::new(),
            combat_active: false,
            round: 1,
            tick: 0,
            combatants: Vec::new(),
            updated_at_us: 0,
            table: CombatTableContext::default(),
        }
    }
}

/// HTTP request body for `POST /api/sessions/:session_id/combat` (or `/api/gm/sessions/:session_id/combat`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateCombatTrackerRequest {
    /// Tick delta to advance (`> 0` advances clock; `Some(0)` resets to Window 1, Tick 1; `None` keeps current tick).
    #[serde(default)]
    pub tick_delta: Option<i32>,
    #[serde(default)]
    pub combat_active: Option<bool>,
    #[serde(default)]
    pub entity_id: Option<String>,
    #[serde(default)]
    pub active_stance: Option<String>,
    #[serde(default)]
    pub next_action_tick: Option<u32>,
    #[serde(default)]
    pub fatigue_level: Option<i32>,
    #[serde(default)]
    pub wound_shock: Option<i32>,
    /// Optional tactical map X grid coordinate stub (`0..grid_width`).
    #[serde(default)]
    pub grid_x: Option<i32>,
    /// Optional tactical map Y grid coordinate stub (`0..grid_height`).
    #[serde(default)]
    pub grid_y: Option<i32>,
    /// Optional named tactical zone or cover position stub.
    #[serde(default)]
    pub zone_label: Option<String>,
    /// Table-wide Combat Tab mode, measure band, and ranged geometry updates.
    #[serde(flatten)]
    pub table: CombatTableContext,
    /// Combatant unoriented crisis flag.
    #[serde(default)]
    pub is_unoriented_crisis: Option<bool>,
    /// Whether the combatant's firearm is braced against cover/bipod/prone (`-3` Recoil `R`).
    #[serde(default)]
    pub ranged_braced: Option<bool>,
    /// Per-combatant tactical posture, triad, weapon, and focus target updates.
    #[serde(flatten)]
    pub tactical: CombatantTacticalState,
    /// Updated list of melee-engaged opponent `entity_id`s.
    #[serde(default)]
    pub engaged_opponent_ids: Option<Vec<String>>,
    /// Updated list of ranged-selected opponent `entity_id`s.
    #[serde(default)]
    pub selected_target_ids: Option<Vec<String>>,
    /// When `true`, removes all non-player combatants from the Combat Tracker and active map
    /// before applying the request, resetting active players to clean map coordinates and fresh ticks.
    #[serde(default)]
    pub reset_non_player_combatants: bool,
    /// Optional non-player `entity_id` to prune from the Combat Tracker and active map.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove_entity_id: Option<String>,
}

impl Deref for UpdateCombatTrackerRequest {
    type Target = CombatantTacticalState;

    fn deref(&self) -> &Self::Target {
        &self.tactical
    }
}

impl DerefMut for UpdateCombatTrackerRequest {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.tactical
    }
}

impl UpdateCombatTrackerRequest {
    /// Returns `true` when at least one per-combatant condition or tactical workbench field is present.
    #[must_use]
    pub fn has_self_tactical_or_condition_fields(&self) -> bool {
        self.fatigue_level.is_some()
            || self.wound_shock.is_some()
            || self.is_unoriented_crisis.is_some()
            || self.ranged_braced.is_some()
            || self.tactical.any_set()
            || self.engaged_opponent_ids.is_some()
            || self.selected_target_ids.is_some()
    }

    /// Returns `true` when this request updates only condition or per-combatant Combat Tab fields
    /// for an entity without mutating combat clock ticks, activation, table-wide geometry, or grid position.
    #[must_use]
    pub fn is_condition_only(&self) -> bool {
        self.entity_id.is_some()
            && self.tick_delta.is_none()
            && self.combat_active.is_none()
            && self.next_action_tick.is_none()
            && self.grid_x.is_none()
            && self.grid_y.is_none()
            && self.zone_label.is_none()
            && self.table.is_empty()
            && !self.reset_non_player_combatants
            && self.remove_entity_id.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_update_combat_tracker_self_target_sync_flags() {
        let req = UpdateCombatTrackerRequest {
            entity_id: Some("u-p1".to_string()),
            tactical: CombatantTacticalState {
                primary_target_id: Some("npc-1".to_string()),
                ..Default::default()
            },
            engaged_opponent_ids: Some(vec!["npc-1".to_string()]),
            selected_target_ids: Some(vec!["npc-1".to_string(), "npc-2".to_string()]),
            ..Default::default()
        };
        assert!(req.has_self_tactical_or_condition_fields());
        assert!(req.is_condition_only());
    }
}
