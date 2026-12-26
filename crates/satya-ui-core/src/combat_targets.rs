//! Pure, host-testable cross-tab resolver bridging Character Sheet equipment,
//! Tactical Map spatial geometry (`LoS`, distance, cover, elevation, facing arc),
//! Melee multi-opponent engagement tracking (`1v1` / `1vMany`), and Ranged
//! visible/aware target selection (`#notebook-pane-combat`).

use crate::character_state::{CarryItemKey, CharacterSheetState};
use crate::html::{escape_html, escape_js_single_quoted_attr};
use crate::map_ui::resolve_token_visual;
use crate::ttrpg_state::CombatWorkbenchState;
use satya_engine::{
    CANONICAL_FIREARM_PRESETS, CarrySlotKind, EffectiveReachInput, MELEE_WEAPON_CATALOG,
    MeasureBand, MeleeWeaponId, compute_effective_melee_reach,
    evaluate_granular_firearm_ballistics, lookup_firearm_preset,
};
use satya_maps::barrier_ballistics::{
    BallisticShotQuery, BarrierPenetrationVerdict, evaluate_ballistic_shot,
};
use satya_maps::tactical_map::{
    FacingAwarenessArc, TacticalSceneView, classify_relative_facing_arc, evaluate_los_continuous,
};
use satya_schema::{
    CombatantTickEntry, CoverGrade, GmMapUpdateRequest, MessageVisibility, Participant,
    SessionNpcEntry, TokenPlacement,
};
use std::collections::BTreeSet;

/// Single weapon option displayed in Combat / Map selectors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeaponChoiceEntry {
    pub id: String,
    pub label: String,
    pub map_label: String,
    pub access_ticks: i32,
    pub is_ready: bool,
}

/// Sheet-scoped or full-catalog weapon option list with stowage telemetry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedWeaponCatalog {
    pub choices: Vec<WeaponChoiceEntry>,
    pub scoped_to_sheet: bool,
    pub stowed_hidden_count: usize,
}

/// Returns `true` when a weapon's [`CarrySlotKind`] is stowed in a pack/bag and therefore
/// excluded from active combat selection until readied on the Character Sheet.
#[must_use]
pub const fn is_weapon_stowed(slot: CarrySlotKind) -> bool {
    slot.is_pack_slot()
}

/// Resolves the active [`CarrySlotKind`] for an item on `sheet`.
#[must_use]
pub fn resolve_weapon_carry_slot(
    sheet: &CharacterSheetState,
    key: CarryItemKey<'_>,
    fallback: CarrySlotKind,
) -> CarrySlotKind {
    sheet
        .carry_placements
        .get(&key.format_key())
        .map_or(fallback, |p| p.slot)
}

fn format_carry_readiness_tag(slot: CarrySlotKind) -> String {
    let ticks = slot.base_access_ticks();
    if ticks <= 0 {
        "Ready 0t".to_string()
    } else if matches!(
        slot,
        CarrySlotKind::SinglePointBungeeSling
            | CarrySlotKind::TwoPointTacticalSling
            | CarrySlotKind::BackScabbardOrSling
    ) {
        format!("Sling {ticks}t")
    } else if matches!(
        slot,
        CarrySlotKind::HolsterDropLegThigh
            | CarrySlotKind::HolsterOwbHipBelt
            | CarrySlotKind::HolsterChestPlateMount
            | CarrySlotKind::HolsterIwbAppendix
            | CarrySlotKind::HolsterShoulderRig
            | CarrySlotKind::HolsterIwbHipSmallOfBack
            | CarrySlotKind::HolsterAnkleCuff
    ) {
        format!("Holster {ticks}t")
    } else {
        format!("Draw {ticks}t")
    }
}

fn default_melee_carry_slot(wid: MeleeWeaponId) -> CarrySlotKind {
    let mass_kg = wid.mass_kg();
    if mass_kg <= 0.01 {
        CarrySlotKind::WornOnBodyOrHead
    } else if mass_kg <= 0.6 {
        CarrySlotKind::DutyBeltPouchOrClip
    } else {
        CarrySlotKind::BackScabbardOrSling
    }
}

/// Resolves available melee weapons for `#combat-melee-weapon`.
/// When a Character Sheet is loaded and `!show_all_catalog`, only `Unarmed` plus non-stowed
/// weapons equipped on the sheet are included (sorted with `InHandsReady` first).
#[must_use]
pub fn resolve_available_melee_weapons(
    sheet: &CharacterSheetState,
    show_all_catalog: bool,
) -> ScopedWeaponCatalog {
    let mut choices = vec![WeaponChoiceEntry {
        id: String::new(),
        label: "Unarmed (Natural Weapons)".to_string(),
        map_label: "Unarmed".to_string(),
        access_ticks: 0,
        is_ready: true,
    }];

    let scoped_to_sheet = !sheet.is_unselected() && !show_all_catalog;
    let mut stowed_hidden_count = 0usize;

    if scoped_to_sheet {
        let mut seen = BTreeSet::new();
        let mut sheet_entries = Vec::new();
        for &wid in &sheet.equipped_melee {
            if !seen.insert(wid.as_str()) {
                continue;
            }
            let slot = resolve_weapon_carry_slot(
                sheet,
                CarryItemKey::Melee(wid),
                default_melee_carry_slot(wid),
            );
            if is_weapon_stowed(slot) {
                stowed_hidden_count += 1;
                continue;
            }
            let spec = wid.spec();
            let ticks = slot.base_access_ticks();
            let tag = format_carry_readiness_tag(slot);
            sheet_entries.push(WeaponChoiceEntry {
                id: wid.as_str().to_string(),
                label: format!("{} (Rch {}-{} · {tag})", spec.name, spec.min_reach, spec.max_reach),
                map_label: spec.name.to_string(),
                access_ticks: ticks,
                is_ready: slot == CarrySlotKind::InHandsReady || ticks == 0,
            });
        }
        sheet_entries.sort_by(|a, b| {
            b.is_ready
                .cmp(&a.is_ready)
                .then(a.access_ticks.cmp(&b.access_ticks))
                .then(a.label.cmp(&b.label))
        });
        choices.extend(sheet_entries);
    } else {
        for spec in MELEE_WEAPON_CATALOG {
            choices.push(WeaponChoiceEntry {
                id: spec.id.as_str().to_string(),
                label: format!("{} (Rch {}-{})", spec.name, spec.min_reach, spec.max_reach),
                map_label: spec.name.to_string(),
                access_ticks: 0,
                is_ready: true,
            });
        }
    }

    ScopedWeaponCatalog {
        choices,
        scoped_to_sheet,
        stowed_hidden_count,
    }
}

/// Resolves available firearms for `#combat-firearm-preset` and `#map-weapon-select`.
/// When a Character Sheet is loaded and `!show_all_catalog`, only non-stowed firearms
/// equipped on the sheet are included (sorted with `InHandsReady` first).
#[must_use]
pub fn resolve_available_ranged_weapons(
    sheet: &CharacterSheetState,
    show_all_catalog: bool,
) -> ScopedWeaponCatalog {
    let scoped_to_sheet = !sheet.is_unselected() && !show_all_catalog;
    let mut stowed_hidden_count = 0usize;
    let mut choices = Vec::new();

    if scoped_to_sheet {
        let mut seen = BTreeSet::new();
        for raw_id in &sheet.equipped_ranged_ids {
            if !seen.insert(raw_id.as_str()) {
                continue;
            }
            let Some(eval) = sheet.evaluate_equipped_firearm(raw_id, 25.0) else {
                continue;
            };
            let fallback = sheet.default_ranged_carry(eval.folded_oal_cm).0;
            let slot = resolve_weapon_carry_slot(sheet, CarryItemKey::Ranged(raw_id), fallback);
            if is_weapon_stowed(slot) {
                stowed_hidden_count += 1;
                continue;
            }
            let ticks = slot.base_access_ticks();
            let tag = format_carry_readiness_tag(slot);
            let base_pen = eval.ballistics.base_armor_pen;
            let mod_tag = sheet
                .firearm_mods
                .get(raw_id)
                .filter(|m| !m.is_empty())
                .map(|m| {
                    let cnt = usize::from(m.muzzle_device.is_some())
                        + usize::from(m.ammo_load.is_some())
                        + m.accessories.len();
                    format!(" · {cnt} mod(s)")
                })
                .unwrap_or_default();
            choices.push(WeaponChoiceEntry {
                id: raw_id.clone(),
                label: format!("{}{} ({tag})", eval.effective_spec.name, mod_tag),
                map_label: format!(
                    "{}{} (Pen {base_pen} · {tag})",
                    eval.effective_spec.name, mod_tag
                ),
                access_ticks: ticks,
                is_ready: slot == CarrySlotKind::InHandsReady || ticks == 0,
            });
        }
        choices.sort_by(|a, b| {
            b.is_ready
                .cmp(&a.is_ready)
                .then(a.access_ticks.cmp(&b.access_ticks))
                .then(a.label.cmp(&b.label))
        });
    } else {
        for &(id, ref spec) in CANONICAL_FIREARM_PRESETS {
            let base_pen = evaluate_granular_firearm_ballistics(spec, 25.0).base_armor_pen;
            choices.push(WeaponChoiceEntry {
                id: id.to_string(),
                label: spec.name.to_string(),
                map_label: format!("{} (Pen {base_pen})", spec.name),
                access_ticks: 0,
                is_ready: true,
            });
        }
    }

    ScopedWeaponCatalog {
        choices,
        scoped_to_sheet,
        stowed_hidden_count,
    }
}

/// Formats `<option>` HTML for `#combat-melee-weapon`.
#[must_use]
pub fn format_melee_weapon_options_html(
    catalog: &ScopedWeaponCatalog,
    selected: Option<MeleeWeaponId>,
) -> String {
    let sel_code = selected.map(MeleeWeaponId::as_str).unwrap_or("");
    catalog
        .choices
        .iter()
        .map(|entry| {
            let sel = if entry.id == sel_code { " selected" } else { "" };
            format!(
                r#"<option value="{}"{sel}>{}</option>"#,
                escape_html(&entry.id),
                escape_html(&entry.label)
            )
        })
        .collect::<Vec<_>>()
        .join("")
}

/// Formats `<option>` HTML for `#combat-firearm-preset`.
#[must_use]
pub fn format_ranged_weapon_options_html(
    catalog: &ScopedWeaponCatalog,
    selected_id: &str,
) -> String {
    if catalog.choices.is_empty() {
        return r#"<option value="" disabled selected>No readied firearms on Character Sheet</option>"#
            .to_string();
    }
    let has_sel = catalog.choices.iter().any(|c| c.id == selected_id);
    catalog
        .choices
        .iter()
        .enumerate()
        .map(|(idx, entry)| {
            let is_sel = if has_sel {
                entry.id == selected_id
            } else {
                idx == 0
            };
            let sel = if is_sel { " selected" } else { "" };
            format!(
                r#"<option value="{}"{sel}>{}</option>"#,
                escape_html(&entry.id),
                escape_html(&entry.label)
            )
        })
        .collect::<Vec<_>>()
        .join("")
}

/// Formats `<option>` HTML for `#map-weapon-select`.
#[must_use]
pub fn format_map_weapon_options_html(
    catalog: &ScopedWeaponCatalog,
    selected_id: &str,
) -> String {
    if catalog.choices.is_empty() {
        return r#"<option value="" disabled selected>No readied firearms on Sheet</option>"#
            .to_string();
    }
    let has_sel = catalog.choices.iter().any(|c| c.id == selected_id);
    catalog
        .choices
        .iter()
        .enumerate()
        .map(|(idx, entry)| {
            let is_sel = if has_sel {
                entry.id == selected_id
            } else {
                idx == 0
            };
            let sel = if is_sel { " selected" } else { "" };
            format!(
                r#"<option value="{}"{sel}>{}</option>"#,
                escape_html(&entry.id),
                escape_html(&entry.map_label)
            )
        })
        .collect::<Vec<_>>()
        .join("")
}

/// Extracts the active character's `Crisis Composure / Coolness Under Fire (CUF)` rank (`0..=6`)
/// when a Character Sheet is loaded.
#[must_use]
pub fn extract_character_cuf_rank(sheet: &CharacterSheetState) -> Option<usize> {
    if sheet.is_unselected() {
        return None;
    }
    let cuf_id = satya_schema::SkillId::from_static("crisis_composure_coolness_under_fire");
    Some(sheet.skills.get(&cuf_id).copied().unwrap_or(0).min(6))
}

/// Coarse faction/relationship category for a Combat opponent candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TargetDispositionKind {
    Hostile,
    Neutral,
    Ally,
    PlayerPc,
}

impl TargetDispositionKind {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Hostile => "Hostile",
            Self::Neutral => "Neutral",
            Self::Ally => "Ally",
            Self::PlayerPc => "PC",
        }
    }

    #[must_use]
    pub const fn pill_class(self) -> &'static str {
        match self {
            Self::Hostile => "pill-danger",
            Self::Neutral => "pill-warn",
            Self::Ally | Self::PlayerPc => "pill-active",
        }
    }
}

/// Unified opponent snapshot combining Tactical Map geometry, LoS/Cover, Awareness Arc,
/// Melee engagement status, and Ranged selection status.
#[derive(Debug, Clone, PartialEq)]
pub struct CombatOpponentSnapshot {
    pub entity_id: String,
    pub display_name: String,
    pub disposition: TargetDispositionKind,
    pub on_map: bool,
    pub same_floor: bool,
    pub floor_label: String,
    pub distance_m: Option<f32>,
    pub elevation_diff_m: f64,
    pub has_los: bool,
    pub cover_grade: CoverGrade,
    pub cover_delta_ext: i32,
    pub ballistic_summary: Option<String>,
    pub ballistic_verdict: Option<BarrierPenetrationVerdict>,
    pub facing_arc: Option<FacingAwarenessArc>,
    pub is_gm_only_hidden: bool,
    pub is_visible_and_aware: bool,
    pub awareness_note: String,
    pub suggested_measure: Option<MeasureBand>,
    pub is_engaged_melee: bool,
    pub engaged_measure: MeasureBand,
    pub is_selected_ranged: bool,
    pub is_primary: bool,
    pub known_reach_index: Option<i32>,
    pub known_guard: Option<i32>,
    pub known_poised: Option<bool>,
}

/// Inputs for [`resolve_combat_targets`].
pub struct CombatTargetResolutionContext<'a> {
    pub map: &'a GmMapUpdateRequest,
    pub selected_map_entity_id: Option<&'a str>,
    pub self_participant: Option<&'a Participant>,
    pub roster: &'a [Participant],
    pub character_sheet: &'a CharacterSheetState,
    pub combatants: &'a [CombatantTickEntry],
    pub session_npcs: &'a [SessionNpcEntry],
    pub workbench: &'a CombatWorkbenchState,
    pub can_see_gm_secrets: bool,
    pub weapon_max_reach: i32,
}

/// Complete resolved acting token and opponent snapshots for Combat Tab rendering & auto-sync.
#[derive(Debug, Clone, PartialEq)]
pub struct CombatTargetResolution {
    pub self_token_id: Option<String>,
    pub self_label: String,
    pub self_pos_m: Option<(f32, f32)>,
    pub self_floor_label: Option<String>,
    pub opponents: Vec<CombatOpponentSnapshot>,
    pub auto_engage_ids: Vec<String>,
    pub auto_clear_disengaged_ids: Vec<String>,
}

/// Resolves which token on `map` represents the acting player's character.
#[must_use]
pub fn resolve_self_map_token<'a>(
    map: &'a GmMapUpdateRequest,
    self_participant: Option<&Participant>,
    sheet: &CharacterSheetState,
    selected_map_entity_id: Option<&str>,
) -> Option<&'a TokenPlacement> {
    if let Some(me) = self_participant {
        if let Some(tok) = map.tokens.iter().find(|t| t.entity_id == me.user_id) {
            return Some(tok);
        }
        if let Some(cid) = me.character_id.as_deref()
            && let Some(tok) = map.tokens.iter().find(|t| t.entity_id == cid)
        {
            return Some(tok);
        }
    }
    if !sheet.character_id.trim().is_empty()
        && let Some(tok) = map.tokens.iter().find(|t| t.entity_id == sheet.character_id)
    {
        return Some(tok);
    }
    if !sheet.character_name.trim().is_empty()
        && let Some(tok) = map
            .tokens
            .iter()
            .find(|t| t.label.eq_ignore_ascii_case(sheet.character_name.trim()))
    {
        return Some(tok);
    }
    if let Some(me) = self_participant
        && !me.display_name.trim().is_empty()
        && let Some(tok) = map
            .tokens
            .iter()
            .find(|t| t.label.eq_ignore_ascii_case(me.display_name.trim()))
    {
        return Some(tok);
    }
    selected_map_entity_id.and_then(|sel_id| {
        let candidate = map.tokens.iter().find(|t| t.entity_id == sel_id)?;
        // In offline/single-user preview, allow the selected non-NPC/public token to serve as acting PC
        let low = candidate.label.to_ascii_lowercase();
        let looks_hostile = candidate.visibility == MessageVisibility::GmOnly
            || low.contains("sentry")
            || low.contains("secops")
            || low.contains("hostile")
            || low.contains("enemy");
        (!looks_hostile).then_some(candidate)
    })
}

/// Maps continuous metric distance (`m`) and weapon reach tier to a canonical melee [`MeasureBand`].
#[must_use]
pub fn suggest_measure_band_from_distance_m(distance_m: f32, weapon_max_reach: i32) -> MeasureBand {
    if distance_m <= 0.75 {
        MeasureBand::Clinch
    } else if distance_m <= 1.65 {
        MeasureBand::Pocket
    } else if distance_m <= 2.20 + 0.35 * (weapon_max_reach.max(1) as f32) {
        MeasureBand::OuterEdge
    } else {
        MeasureBand::OutOfMeasure
    }
}

/// Maps [`CoverGrade`] and ballistic overmatch `effective_delta_ext` to the closest
/// `#combat-ranged-cover` option value (`0`, `2`, `3`, `4`, or `6`).
#[must_use]
pub fn cover_grade_to_ranged_cover_mod(
    grade: CoverGrade,
    ballistic_delta_ext: Option<i32>,
) -> i32 {
    if let Some(d) = ballistic_delta_ext
        && grade != CoverGrade::Blocked
    {
        return match d {
            i32::MIN..=0 => 0,
            1..=2 => 2,
            3 => 3,
            4 => 4,
            _ => 6,
        };
    }
    match grade {
        CoverGrade::Clear => 0,
        CoverGrade::Concealment => 3,
        CoverGrade::LowCover => 4,
        CoverGrade::HighCover | CoverGrade::Blocked => 6,
    }
}

fn classify_disposition(
    entity_id: &str,
    label: &str,
    token_color_hex: Option<&str>,
    token_vis: Option<MessageVisibility>,
    npc: Option<&SessionNpcEntry>,
    combatant: Option<&CombatantTickEntry>,
    roster: &[Participant],
) -> TargetDispositionKind {
    if let Some(disp) = npc.and_then(|n| n.disposition.as_deref()) {
        let low = disp.trim().to_ascii_lowercase();
        if low.contains("hostile") || low.contains("enemy") || low.contains("antag") {
            return TargetDispositionKind::Hostile;
        }
        if low.contains("ally") || low.contains("friendly") || low.contains("support") {
            return TargetDispositionKind::Ally;
        }
        if low.contains("neutral") || low.contains("civil") || low.contains("bystander") {
            return TargetDispositionKind::Neutral;
        }
    }
    if let Some(c) = combatant {
        let r = c.role_or_faction.to_ascii_lowercase();
        if r.contains("enemy") || r.contains("hostile") {
            return TargetDispositionKind::Hostile;
        }
        if r.contains("ally") || r.contains("friendly") {
            return TargetDispositionKind::Ally;
        }
        if r.contains("neutral") || r.contains("civil") {
            return TargetDispositionKind::Neutral;
        }
    }
    if roster
        .iter()
        .any(|p| p.user_id == entity_id && p.role.is_player_actor())
    {
        return TargetDispositionKind::PlayerPc;
    }
    if token_vis == Some(MessageVisibility::GmOnly) {
        return TargetDispositionKind::Hostile;
    }
    if let Some(hex) = token_color_hex {
        let h = hex.trim().to_ascii_lowercase();
        if h == "#f87171" || h == "#ef4444" {
            return TargetDispositionKind::Hostile;
        }
        if h == "#4ade80" || h == "#22c55e" {
            return TargetDispositionKind::Ally;
        }
        if h == "#f59e0b" || h == "#fbbf24" {
            return TargetDispositionKind::Neutral;
        }
    }
    let low = label.to_ascii_lowercase();
    if low.contains("sentry")
        || low.contains("secops")
        || low.contains("hostile")
        || low.contains("enemy")
        || low.contains("ambush")
        || low.contains("drone")
        || low.contains("daise")
    {
        TargetDispositionKind::Hostile
    } else if low.contains("ally") || low.contains("friendly") {
        TargetDispositionKind::Ally
    } else if low.contains("civilian") || low.contains("neutral") || low.contains("bystander") {
        TargetDispositionKind::Neutral
    } else if npc.is_some() || entity_id.starts_with("npc") || entity_id.starts_with("ai-") {
        TargetDispositionKind::Hostile
    } else {
        TargetDispositionKind::Neutral
    }
}

fn floor_short_label(floor_idx: i32) -> String {
    match floor_idx {
        0 => "1F".to_string(),
        n if n < 0 => format!("B{}", -n),
        n => format!("{}F", n + 1),
    }
}

struct AwarenessEvalInput {
    on_map: bool,
    same_floor: bool,
    is_gm_only_hidden: bool,
    has_los: bool,
    facing_arc: Option<FacingAwarenessArc>,
    is_engaged_melee: bool,
    manual_aware: bool,
    manual_unaware: bool,
}

fn evaluate_awareness(inp: AwarenessEvalInput) -> (bool, String) {
    if inp.manual_aware {
        return (true, "Marked Aware".to_string());
    }
    if inp.manual_unaware {
        return (false, "Marked Unaware".to_string());
    }
    if !inp.on_map {
        return (false, "Not on Map".to_string());
    }
    if !inp.same_floor {
        return (false, "Different Floor".to_string());
    }
    if inp.is_gm_only_hidden {
        return (false, "GM-Hidden".to_string());
    }
    if !inp.has_los {
        return (false, "LoS Blocked".to_string());
    }
    if inp.is_engaged_melee {
        return (true, "Engaged".to_string());
    }
    match inp.facing_arc {
        Some(FacingAwarenessArc::FocalFront) => (true, "Visible · Front Arc".to_string()),
        Some(FacingAwarenessArc::PeripheralFlank) => {
            (true, "Visible · Peripheral".to_string())
        }
        Some(FacingAwarenessArc::RearBlindspot) => (false, "Rear Blindspot".to_string()),
        None => (true, "Visible".to_string()),
    }
}

/// Resolves the acting character token, every opponent snapshot, and proximity auto-engage IDs.
#[must_use]
pub fn resolve_combat_targets(ctx: &CombatTargetResolutionContext<'_>) -> CombatTargetResolution {
    let self_tok = resolve_self_map_token(
        ctx.map,
        ctx.self_participant,
        ctx.character_sheet,
        ctx.selected_map_entity_id,
    );
    let self_token_id = self_tok.map(|t| t.entity_id.clone());
    let self_label = self_tok
        .map(|t| t.label.clone())
        .or_else(|| {
            (!ctx.character_sheet.character_name.trim().is_empty())
                .then(|| ctx.character_sheet.character_name.clone())
        })
        .or_else(|| ctx.self_participant.map(|p| p.display_name.clone()))
        .unwrap_or_else(|| "Acting Character".to_string());

    let self_pos_m = self_tok.map(|t| ctx.map.token_pos_m(t));
    let self_floor = self_tok.map(|t| ctx.map.token_floor(&t.entity_id));
    let self_floor_label = self_floor.map(floor_short_label);
    let self_elev_cm = self_tok
        .and_then(|t| ctx.map.visual_for(&t.entity_id).map(|v| v.elevation_cm))
        .unwrap_or_else(|| {
            self_floor
                .map(|fl| ctx.map.floor_elevation_cm(fl))
                .unwrap_or(0)
        });
    let self_facing_deg = self_tok
        .map(|t| resolve_token_visual(ctx.map, t).2)
        .unwrap_or(90.0);

    let scene_opt = self_floor.and_then(|fl| TacticalSceneView::from_map_floor(ctx.map, fl));
    let firearm = lookup_firearm_preset(&ctx.workbench.firearm_preset_id)
        .or_else(|| lookup_firearm_preset("hk416_carbine_556"));

    let mut seen_ids = BTreeSet::new();
    let mut opponents = Vec::new();
    let mut auto_engage_ids = Vec::new();
    let mut auto_clear_disengaged_ids = Vec::new();

    let match_npc = |eid: &str, name: &str| -> Option<&SessionNpcEntry> {
        ctx.session_npcs.iter().find(|n| {
            n.character_id == eid
                || (!name.trim().is_empty() && n.character_name.eq_ignore_ascii_case(name.trim()))
        })
    };
    let match_combatant = |eid: &str, name: &str| -> Option<&CombatantTickEntry> {
        ctx.combatants.iter().find(|c| {
            c.entity_id == eid
                || (!name.trim().is_empty() && c.display_name.eq_ignore_ascii_case(name.trim()))
        })
    };

    // 1. All map tokens except self
    for tok in &ctx.map.tokens {
        if self_token_id.as_deref() == Some(tok.entity_id.as_str()) {
            continue;
        }
        let is_gm_only_hidden = tok.visibility == MessageVisibility::GmOnly;
        if is_gm_only_hidden && !ctx.can_see_gm_secrets {
            continue;
        }
        if !seen_ids.insert(tok.entity_id.clone()) {
            continue;
        }

        let npc = match_npc(&tok.entity_id, &tok.label);
        let combatant = match_combatant(&tok.entity_id, &tok.label);
        let vis = ctx.map.visual_for(&tok.entity_id);
        let tok_floor = ctx.map.token_floor(&tok.entity_id);
        let same_floor = self_floor.is_some_and(|sf| sf == tok_floor);
        let tok_elev_cm = vis
            .map(|v| v.elevation_cm)
            .unwrap_or_else(|| ctx.map.floor_elevation_cm(tok_floor));
        let elevation_diff_m = f64::from(self_elev_cm - tok_elev_cm) / 100.0;

        let disposition = classify_disposition(
            &tok.entity_id,
            &tok.label,
            vis.map(|v| v.color_hex.as_str()),
            Some(tok.visibility),
            npc,
            combatant,
            ctx.roster,
        );

        let (distance_m, has_los, cover_grade, ballistic, facing_arc) =
            if same_floor && let (Some(sp), Some(scene)) = (self_pos_m, scene_opt.as_ref()) {
                let tp = ctx.map.token_pos_m(tok);
                let los = evaluate_los_continuous(scene, sp, tp);
                let bal = firearm.map(|f| {
                    evaluate_ballistic_shot(BallisticShotQuery {
                        scene,
                        attacker_m: sp,
                        target_m: tp,
                        firearm: f,
                        net_successes: 0,
                        hit_frame_or_stud: false,
                    })
                });
                let arc = classify_relative_facing_arc(sp, self_facing_deg, tp);
                (
                    Some(los.distance_m),
                    los.has_los,
                    los.cover_grade,
                    bal,
                    Some(arc),
                )
            } else {
                (None, false, CoverGrade::Blocked, None, None)
            };

        let cover_delta_ext = cover_grade_to_ranged_cover_mod(
            cover_grade,
            ballistic.as_ref().map(|b| b.effective_delta_ext),
        );
        let suggested_measure =
            distance_m.map(|d| suggest_measure_band_from_distance_m(d, ctx.weapon_max_reach));

        let was_manually_disengaged = ctx
            .workbench
            .manual_disengaged_entity_ids
            .contains(&tok.entity_id);
        let already_engaged = ctx
            .workbench
            .engaged_opponent_ids
            .iter()
            .any(|id| id == &tok.entity_id);
        if was_manually_disengaged && distance_m.is_none_or(|d| d > 2.20) {
            auto_clear_disengaged_ids.push(tok.entity_id.clone());
        }
        let will_auto_engage = !already_engaged
            && !was_manually_disengaged
            && same_floor
            && !is_gm_only_hidden
            && disposition == TargetDispositionKind::Hostile
            && distance_m.is_some_and(|d| d <= 1.65);
        if will_auto_engage {
            auto_engage_ids.push(tok.entity_id.clone());
        }
        let is_engaged_melee = already_engaged || will_auto_engage;
        let engaged_measure = ctx
            .workbench
            .engaged_measures
            .get(&tok.entity_id)
            .copied()
            .or(suggested_measure)
            .unwrap_or(MeasureBand::Pocket);

        let (is_visible_and_aware, awareness_note) = evaluate_awareness(AwarenessEvalInput {
            on_map: true,
            same_floor,
            is_gm_only_hidden,
            has_los,
            facing_arc,
            is_engaged_melee,
            manual_aware: ctx.workbench.manual_aware_entity_ids.contains(&tok.entity_id),
            manual_unaware: ctx
                .workbench
                .manual_unaware_entity_ids
                .contains(&tok.entity_id),
        });

        let (known_reach_index, known_guard, known_poised) =
            derive_known_opponent_stats(ctx.can_see_gm_secrets, disposition, npc, combatant);

        opponents.push(CombatOpponentSnapshot {
            entity_id: tok.entity_id.clone(),
            display_name: tok.label.clone(),
            disposition,
            on_map: true,
            same_floor,
            floor_label: floor_short_label(tok_floor),
            distance_m,
            elevation_diff_m,
            has_los,
            cover_grade,
            cover_delta_ext,
            ballistic_summary: ballistic.as_ref().map(|b| b.summary_label.clone()),
            ballistic_verdict: ballistic.as_ref().map(|b| b.verdict),
            facing_arc,
            is_gm_only_hidden,
            is_visible_and_aware,
            awareness_note,
            suggested_measure,
            is_engaged_melee,
            engaged_measure,
            is_selected_ranged: ctx
                .workbench
                .selected_ranged_target_ids
                .iter()
                .any(|id| id == &tok.entity_id),
            is_primary: ctx.workbench.primary_target_id.as_deref() == Some(tok.entity_id.as_str()),
            known_reach_index,
            known_guard,
            known_poised,
        });
    }

    // 2. Off-map combatants from CombatTracker
    for c in ctx.combatants {
        if self_token_id.as_deref() == Some(c.entity_id.as_str())
            || ctx
                .self_participant
                .is_some_and(|me| me.user_id == c.entity_id)
        {
            continue;
        }
        let is_gm_only_hidden = c.visibility == MessageVisibility::GmOnly;
        if is_gm_only_hidden && !ctx.can_see_gm_secrets {
            continue;
        }
        if !seen_ids.insert(c.entity_id.clone()) {
            continue;
        }
        // Skip if a map token already matched this combatant by display_name
        if opponents
            .iter()
            .any(|o| o.display_name.eq_ignore_ascii_case(&c.display_name))
        {
            continue;
        }
        let npc = match_npc(&c.entity_id, &c.display_name);
        let disposition = classify_disposition(
            &c.entity_id,
            &c.display_name,
            None,
            Some(c.visibility),
            npc,
            Some(c),
            ctx.roster,
        );
        let is_engaged_melee = ctx
            .workbench
            .engaged_opponent_ids
            .iter()
            .any(|id| id == &c.entity_id);
        let (is_visible_and_aware, awareness_note) = evaluate_awareness(AwarenessEvalInput {
            on_map: false,
            same_floor: false,
            is_gm_only_hidden,
            has_los: false,
            facing_arc: None,
            is_engaged_melee,
            manual_aware: ctx.workbench.manual_aware_entity_ids.contains(&c.entity_id),
            manual_unaware: ctx
                .workbench
                .manual_unaware_entity_ids
                .contains(&c.entity_id),
        });
        let (known_reach_index, known_guard, known_poised) =
            derive_known_opponent_stats(ctx.can_see_gm_secrets, disposition, npc, Some(c));

        opponents.push(CombatOpponentSnapshot {
            entity_id: c.entity_id.clone(),
            display_name: c.display_name.clone(),
            disposition,
            on_map: false,
            same_floor: false,
            floor_label: "Off-Map".to_string(),
            distance_m: None,
            elevation_diff_m: 0.0,
            has_los: false,
            cover_grade: CoverGrade::Clear,
            cover_delta_ext: 0,
            ballistic_summary: None,
            ballistic_verdict: None,
            facing_arc: None,
            is_gm_only_hidden,
            is_visible_and_aware,
            awareness_note,
            suggested_measure: None,
            is_engaged_melee,
            engaged_measure: ctx
                .workbench
                .engaged_measures
                .get(&c.entity_id)
                .copied()
                .unwrap_or(MeasureBand::Pocket),
            is_selected_ranged: ctx
                .workbench
                .selected_ranged_target_ids
                .iter()
                .any(|id| id == &c.entity_id),
            is_primary: ctx.workbench.primary_target_id.as_deref() == Some(c.entity_id.as_str()),
            known_reach_index,
            known_guard,
            known_poised,
        });
    }

    // 3. Session NPCs not yet on map or tracker
    for npc in ctx.session_npcs {
        if !seen_ids.insert(npc.character_id.clone()) {
            continue;
        }
        if opponents
            .iter()
            .any(|o| o.display_name.eq_ignore_ascii_case(&npc.character_name))
        {
            continue;
        }
        let disposition = classify_disposition(
            &npc.character_id,
            &npc.character_name,
            None,
            None,
            Some(npc),
            None,
            ctx.roster,
        );
        let is_engaged_melee = ctx
            .workbench
            .engaged_opponent_ids
            .iter()
            .any(|id| id == &npc.character_id);
        let (is_visible_and_aware, awareness_note) = evaluate_awareness(AwarenessEvalInput {
            on_map: false,
            same_floor: false,
            is_gm_only_hidden: false,
            has_los: false,
            facing_arc: None,
            is_engaged_melee,
            manual_aware: ctx
                .workbench
                .manual_aware_entity_ids
                .contains(&npc.character_id),
            manual_unaware: ctx
                .workbench
                .manual_unaware_entity_ids
                .contains(&npc.character_id),
        });
        let (known_reach_index, known_guard, known_poised) =
            derive_known_opponent_stats(ctx.can_see_gm_secrets, disposition, Some(npc), None);

        opponents.push(CombatOpponentSnapshot {
            entity_id: npc.character_id.clone(),
            display_name: npc.character_name.clone(),
            disposition,
            on_map: false,
            same_floor: false,
            floor_label: "Off-Map".to_string(),
            distance_m: None,
            elevation_diff_m: 0.0,
            has_los: false,
            cover_grade: CoverGrade::Clear,
            cover_delta_ext: 0,
            ballistic_summary: None,
            ballistic_verdict: None,
            facing_arc: None,
            is_gm_only_hidden: false,
            is_visible_and_aware,
            awareness_note,
            suggested_measure: None,
            is_engaged_melee,
            engaged_measure: ctx
                .workbench
                .engaged_measures
                .get(&npc.character_id)
                .copied()
                .unwrap_or(MeasureBand::Pocket),
            is_selected_ranged: ctx
                .workbench
                .selected_ranged_target_ids
                .iter()
                .any(|id| id == &npc.character_id),
            is_primary: ctx.workbench.primary_target_id.as_deref()
                == Some(npc.character_id.as_str()),
            known_reach_index,
            known_guard,
            known_poised,
        });
    }

    opponents.sort_by(|a, b| {
        b.is_engaged_melee
            .cmp(&a.is_engaged_melee)
            .then(b.is_visible_and_aware.cmp(&a.is_visible_and_aware))
            .then(a.disposition.cmp(&b.disposition))
            .then_with(|| {
                let da = a.distance_m.unwrap_or(f32::INFINITY);
                let db = b.distance_m.unwrap_or(f32::INFINITY);
                da.total_cmp(&db)
            })
            .then(a.display_name.cmp(&b.display_name))
    });

    CombatTargetResolution {
        self_token_id,
        self_label,
        self_pos_m,
        self_floor_label,
        opponents,
        auto_engage_ids,
        auto_clear_disengaged_ids,
    }
}

fn derive_known_opponent_stats(
    can_see_gm_secrets: bool,
    disposition: TargetDispositionKind,
    npc: Option<&SessionNpcEntry>,
    combatant: Option<&CombatantTickEntry>,
) -> (Option<i32>, Option<i32>, Option<bool>) {
    let allow_stats = can_see_gm_secrets || disposition == TargetDispositionKind::PlayerPc;
    if !allow_stats {
        return (None, None, None);
    }
    let reach = npc
        .and_then(|n| n.gm_character.as_ref())
        .map(|rec| {
            let hgt = if rec.characteristics.hgt_m > 0.5 {
                rec.characteristics.hgt_m
            } else {
                1.75
            };
            let kin = if rec.characteristics.kin > 0 {
                rec.characteristics.kin
            } else {
                10
            };
            let w_reach = rec
                .equipped_melee_codes
                .first()
                .and_then(|c| c.parse::<usize>().ok())
                .and_then(|idx| MeleeWeaponId::ALL.get(idx).copied())
                .map_or(1, |wid| wid.spec().max_reach);
            compute_effective_melee_reach(EffectiveReachInput {
                hgt_m: hgt,
                kin,
                weapon_or_tech_reach_tier: w_reach,
                elevation_diff_m: 0.0,
            })
            .effective_reach_index
        })
        .or_else(|| {
            combatant.and_then(|c| {
                c.melee_weapon_id
                    .as_deref()
                    .and_then(MeleeWeaponId::from_code_str)
                    .map(|wid| {
                        compute_effective_melee_reach(EffectiveReachInput {
                            hgt_m: 1.75,
                            kin: 10,
                            weapon_or_tech_reach_tier: wid.spec().max_reach,
                            elevation_diff_m: 0.0,
                        })
                        .effective_reach_index
                    })
            })
        });
    let guard = combatant.and_then(|c| c.post_action_guard.or(c.triad_c));
    let poised = combatant.map(|c| c.posture.as_deref() != Some("disengaging"));
    (reach, guard, poised)
}

/// Returns entity IDs for **"Select All Visible & Aware"** in Ranged Firefight mode.
/// Prioritizes visible & aware `Hostile` opponents; if none are Hostile, includes visible &
/// aware `Neutral` tokens (never auto-targeting `Ally` or `PlayerPc`).
#[must_use]
pub fn visible_aware_hostile_ids(opponents: &[CombatOpponentSnapshot]) -> Vec<String> {
    let hostiles: Vec<String> = opponents
        .iter()
        .filter(|o| o.is_visible_and_aware && o.disposition == TargetDispositionKind::Hostile)
        .map(|o| o.entity_id.clone())
        .collect();
    if !hostiles.is_empty() {
        return hostiles;
    }
    opponents
        .iter()
        .filter(|o| {
            o.is_visible_and_aware
                && !matches!(
                    o.disposition,
                    TargetDispositionKind::Ally | TargetDispositionKind::PlayerPc
                )
        })
        .map(|o| o.entity_id.clone())
        .collect()
}

/// Renders `#combat-melee-engagements-wrap`: engaged opponents (`1v1` / `1vMany`), flanking warnings,
/// and nearby engageable opponents from the active tactical map.
#[must_use]
pub fn format_melee_engagement_panel_html(res: &CombatTargetResolution) -> String {
    let self_badge = match (res.self_pos_m, res.self_floor_label.as_deref()) {
        (Some((x, y)), Some(fl)) => {
            format!("{} @ {fl} ({x:.1}m, {y:.1}m)", escape_html(&res.self_label))
        }
        _ => format!("{} (Not on Map)", escape_html(&res.self_label)),
    };

    let engaged: Vec<&CombatOpponentSnapshot> =
        res.opponents.iter().filter(|o| o.is_engaged_melee).collect();
    let nearby_or_avail: Vec<&CombatOpponentSnapshot> = res
        .opponents
        .iter()
        .filter(|o| !o.is_engaged_melee)
        .collect();

    let flanked = engaged.iter().any(|o| {
        matches!(
            o.facing_arc,
            Some(FacingAwarenessArc::PeripheralFlank | FacingAwarenessArc::RearBlindspot)
        )
    });
    let outnumber_warn = if engaged.len() >= 2 {
        format!(
            r#"<span class="pill pill-danger">Outnumbered 1v{} · Split Guard / Blindspot Risk</span>"#,
            engaged.len()
        )
    } else if flanked {
        r#"<span class="pill pill-warn">Flanked · Opponent in Peripheral/Blindspot</span>"#
            .to_string()
    } else {
        String::new()
    };

    let engaged_html = if engaged.is_empty() {
        r#"<span class="pill pill-muted">No active melee engagements · Engage a nearby foe below or move within 1.6m on Map.</span>"#.to_string()
    } else {
        engaged
            .iter()
            .map(|o| {
                let js_id = escape_js_single_quoted_attr(&o.entity_id);
                let mut cls = String::from("combat-target-chip is-engaged");
                if o.is_primary {
                    cls.push_str(" is-primary");
                }
                let dist_tag = o
                    .distance_m
                    .map(|d| format!("{d:.1}m"))
                    .unwrap_or_else(|| "Off-Map".to_string());
                let arc_tag = o
                    .facing_arc
                    .map(|a| format!(" · {}", a.label()))
                    .unwrap_or_default();
                let focus_tag = if o.is_primary {
                    r#"<span class="pill pill-active">Focus</span>"#
                } else {
                    ""
                };
                format!(
                    r#"<div class="{cls}">
                        <button type="button" class="combat-target-focus-btn" onclick="window.satyaCombatSelectPrimaryTarget('{js_id}')" title="Focus this opponent in the Melee workbench">
                            <strong>{}</strong>
                            <span class="pill {}">{}</span>
                            <span class="mono">{dist_tag} · {}{arc_tag}</span>
                            {focus_tag}
                        </button>
                        <button type="button" class="btn-chip" onclick="window.satyaCombatToggleMeleeEngage('{js_id}')" title="Disengage from melee">&times; Disengage</button>
                    </div>"#,
                    escape_html(&o.display_name),
                    o.disposition.pill_class(),
                    o.disposition.label(),
                    escape_html(o.engaged_measure.label()),
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let avail_html = if nearby_or_avail.is_empty() {
        String::new()
    } else {
        let chips: String = nearby_or_avail
            .iter()
            .take(8)
            .map(|o| {
                let js_id = escape_js_single_quoted_attr(&o.entity_id);
                let dist_tag = o
                    .distance_m
                    .map(|d| {
                        let m = o.suggested_measure.unwrap_or(MeasureBand::OutOfMeasure);
                        format!("{d:.1}m · {}", m.label())
                    })
                    .unwrap_or_else(|| o.floor_label.clone());
                let near_cls = if o.distance_m.is_some_and(|d| d <= 3.5) {
                    " is-nearby"
                } else {
                    ""
                };
                format!(
                    r#"<button type="button" class="btn-chip combat-nearby-btn{near_cls}" onclick="window.satyaCombatToggleMeleeEngage('{js_id}')" title="Engage {} in melee">
                        + Engage {} <span class="mono">({dist_tag})</span>
                    </button>"#,
                    escape_html(&o.display_name),
                    escape_html(&o.display_name),
                )
            })
            .collect::<Vec<_>>()
            .join("");
        format!(
            r#"<div class="combat-target-nearby"><span class="combat-sub-label">Nearby / Available:</span> {chips}</div>"#
        )
    };

    format!(
        r#"<div class="combat-target-header">
            <span><strong>Melee Engagements ({}):</strong> <span class="mono">{self_badge}</span></span>
            <div class="btn-row-compact">{outnumber_warn}<button type="button" class="btn-chip" onclick="window.satyaCombatSyncFromMap()" title="Refresh distances and Measure from Map">&#8634; Sync Map</button></div>
        </div>
        <div class="combat-target-list">{engaged_html}</div>
        {avail_html}"#,
        engaged.len(),
    )
}

/// Renders `#combat-ranged-targets-wrap`: visible/aware opponent selection, `"Select All Visible & Aware"`,
/// awareness toggles, and multi-target ballistic summary table.
#[must_use]
pub fn format_ranged_targets_panel_html(
    res: &CombatTargetResolution,
    firearm_id: &str,
    ranged_braced: bool,
    ranged_manual_dist: bool,
    ranged_manual_cov: bool,
) -> String {
    let visible_ids = visible_aware_hostile_ids(&res.opponents);
    let selected: Vec<&CombatOpponentSnapshot> = res
        .opponents
        .iter()
        .filter(|o| o.is_selected_ranged)
        .collect();
    let self_badge = match (res.self_pos_m, res.self_floor_label.as_deref()) {
        (Some((x, y)), Some(fl)) => {
            format!("{} @ {fl} ({x:.1}m, {y:.1}m)", escape_html(&res.self_label))
        }
        _ => format!("{} (Not on Map)", escape_html(&res.self_label)),
    };
    let override_pill = if ranged_manual_dist || ranged_manual_cov {
        r#"<span class="pill pill-warn">Manual Override Active</span>"#
    } else {
        r#"<span class="pill pill-active">Auto Map Range/Cover</span>"#
    };

    let list_html = if res.opponents.is_empty() {
        r#"<span class="pill pill-muted">No opponents detected on Map or Session Tracker.</span>"#
            .to_string()
    } else {
        res.opponents
            .iter()
            .map(|o| {
                let js_id = escape_js_single_quoted_attr(&o.entity_id);
                let checked = if o.is_selected_ranged { " checked" } else { "" };
                let mut cls = String::from("combat-target-chip");
                if o.is_primary {
                    cls.push_str(" is-primary");
                }
                if !o.is_visible_and_aware {
                    cls.push_str(" is-unaware");
                }
                let dist_tag = o
                    .distance_m
                    .map(|d| format!("{d:.1}m"))
                    .unwrap_or_else(|| o.floor_label.clone());
                let cov_cls = match o.cover_grade {
                    CoverGrade::Clear => "pill-active",
                    CoverGrade::Concealment | CoverGrade::LowCover | CoverGrade::HighCover => {
                        "pill-warn"
                    }
                    CoverGrade::Blocked => "pill-danger",
                };
                let aware_cls = if o.is_visible_and_aware {
                    "pill-active"
                } else {
                    "pill-muted"
                };
                let aware_lbl = if o.is_visible_and_aware {
                    "Aware"
                } else {
                    "Unaware"
                };
                format!(
                    r#"<div class="{cls}">
                        <input type="checkbox"{checked} onchange="window.satyaCombatToggleRangedTarget('{js_id}')" aria-label="Select target {}" />
                        <button type="button" class="combat-target-focus-btn" onclick="window.satyaCombatSelectPrimaryTarget('{js_id}')" title="Focus this target for Range &amp; Cover">
                            <strong>{}</strong>
                            <span class="pill {}">{}</span>
                            <span class="mono">{dist_tag}</span>
                            <span class="pill {cov_cls}">{} (+{})</span>
                            <span class="pill {aware_cls}">{}</span>
                        </button>
                        <button type="button" class="btn-chip" onclick="window.satyaCombatToggleTargetAwareness('{js_id}')" title="Toggle whether your character is aware of this opponent">{aware_lbl}</button>
                    </div>"#,
                    escape_html(&o.display_name),
                    escape_html(&o.display_name),
                    o.disposition.pill_class(),
                    o.disposition.label(),
                    escape_html(o.cover_grade.label()),
                    o.cover_delta_ext,
                    escape_html(&o.awareness_note),
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let summary_html = if selected.is_empty() {
        String::new()
    } else if let Some(spec) = lookup_firearm_preset(firearm_id) {
        let brace_note = if ranged_braced { "Braced" } else { "Unbraced" };
        let rows: String = selected
            .iter()
            .map(|o| {
                let dist = f64::from(o.distance_m.unwrap_or(25.0));
                let bal = evaluate_granular_firearm_ballistics(spec, dist);
                let focus = if o.is_primary { "★ " } else { "" };
                let verdict = o
                    .ballistic_summary
                    .as_deref()
                    .unwrap_or_else(|| o.cover_grade.label());
                format!(
                    r#"<tr>
                        <td><strong>{focus}{}</strong></td>
                        <td class="mono">{dist:.1}m</td>
                        <td class="mono">+{} ({})</td>
                        <td class="mono">Imp {} · Pen {}</td>
                        <td class="mono">Acc {:+} · CQB +{}</td>
                        <td>{}</td>
                    </tr>"#,
                    escape_html(&o.display_name),
                    o.cover_delta_ext,
                    escape_html(o.cover_grade.label()),
                    bal.raw_ballistic_impact,
                    bal.base_armor_pen,
                    bal.accuracy_acc,
                    bal.cqb_length_crowding_penalty,
                    escape_html(verdict),
                )
            })
            .collect::<Vec<_>>()
            .join("");
        format!(
            r#"<table class="metrics-table combat-ranged-summary-table">
                <thead>
                    <tr>
                        <th>Selected Target ({} · {brace_note})</th>
                        <th>Range</th>
                        <th>Cover &Delta;_ext</th>
                        <th>Ballistics</th>
                        <th>Acc / CQB</th>
                        <th>Barrier / LoS</th>
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>"#,
            escape_html(spec.name),
        )
    } else {
        String::new()
    };

    format!(
        r#"<div class="combat-target-header">
            <span><strong>Ranged Targets ({} sel · {} visible/aware):</strong> <span class="mono">{self_badge}</span></span>
            <div class="btn-row-compact">
                {override_pill}
                <button type="button" class="btn-chip" onclick="window.satyaCombatSelectAllVisibleRangedTargets()">Select All Visible &amp; Aware ({})</button>
                <button type="button" class="btn-chip" onclick="window.satyaCombatClearRangedTargets()">Clear</button>
                <button type="button" class="btn-chip" onclick="window.satyaCombatSyncFromMap()" title="Clear manual Range/Cover overrides and sync from Map">&#8634; Sync from Map</button>
            </div>
        </div>
        <div class="combat-target-list">{list_html}</div>
        {summary_html}"#,
        selected.len(),
        visible_ids.len(),
        visible_ids.len(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use satya_schema::{MapWallEdge, SessionRole, TokenVisualSpec, WallEdgeKind};

    #[test]
    fn test_sheet_weapon_filtering_excludes_stowed_and_respects_catalog_toggle() {
        let unselected = CharacterSheetState::empty();
        assert!(unselected.is_unselected());
        let cat_unselected = resolve_available_ranged_weapons(&unselected, false);
        assert!(!cat_unselected.scoped_to_sheet);
        assert_eq!(cat_unselected.choices.len(), CANONICAL_FIREARM_PRESETS.len());

        let mut sara = CharacterSheetState::from_preset("sara_valkyrie");
        assert!(!sara.is_unselected());
        sara.equipped_ranged_ids = vec![
            "hk416_carbine_556".to_string(),
            "sig_p320_9mm".to_string(),
        ];
        sara.equipped_melee = vec![
            MeleeWeaponId::FoldingPocketKnifeBoxCutter,
            MeleeWeaponId::TwoHandedStaffSpearRiotShield,
        ];
        sara.ensure_default_carry_placements();
        // Stow the HK416 in a backpack compartment and ready the P320 in hands
        sara.carry_placements.insert(
            CarryItemKey::Ranged("hk416_carbine_556").format_key(),
            crate::character_state::CarryPlacementState::new(
                CarrySlotKind::PackMainCompartment,
                None,
            ),
        );
        sara.carry_placements.insert(
            CarryItemKey::Ranged("sig_p320_9mm").format_key(),
            crate::character_state::CarryPlacementState::new(
                CarrySlotKind::InHandsReady,
                None,
            ),
        );
        // Stow the staff/spear in pack as well
        sara.carry_placements.insert(
            CarryItemKey::Melee(MeleeWeaponId::TwoHandedStaffSpearRiotShield).format_key(),
            crate::character_state::CarryPlacementState::new(
                CarrySlotKind::PackDeepBuried,
                None,
            ),
        );

        let ranged_scoped = resolve_available_ranged_weapons(&sara, false);
        assert!(ranged_scoped.scoped_to_sheet);
        assert_eq!(ranged_scoped.stowed_hidden_count, 1);
        assert_eq!(ranged_scoped.choices.len(), 1);
        assert_eq!(ranged_scoped.choices[0].id, "sig_p320_9mm");
        assert!(ranged_scoped.choices[0].label.contains("Ready 0t"));

        let melee_scoped = resolve_available_melee_weapons(&sara, false);
        assert!(melee_scoped.scoped_to_sheet);
        assert_eq!(melee_scoped.stowed_hidden_count, 1);
        // Unarmed + CombatKnifeDagger
        assert_eq!(melee_scoped.choices.len(), 2);
        assert_eq!(melee_scoped.choices[0].id, "");
        assert_eq!(
            melee_scoped.choices[1].id,
            MeleeWeaponId::FoldingPocketKnifeBoxCutter.as_str()
        );

        // Toggle "All Catalog" exposes everything
        let ranged_all = resolve_available_ranged_weapons(&sara, true);
        assert!(!ranged_all.scoped_to_sheet);
        assert_eq!(ranged_all.choices.len(), CANONICAL_FIREARM_PRESETS.len());

        // Loaded sheet with zero firearms shows explicit placeholder
        sara.equipped_ranged_ids.clear();
        let ranged_empty = resolve_available_ranged_weapons(&sara, false);
        assert!(ranged_empty.choices.is_empty());
        let html = format_ranged_weapon_options_html(&ranged_empty, "hk416_carbine_556");
        assert!(html.contains("No readied firearms on Character Sheet"));
    }

    #[test]
    fn test_map_los_awareness_melee_proximity_and_spoiler_guard() {
        let mut map = GmMapUpdateRequest {
            map_id: "test-arena".to_string(),
            title: "Test Arena".to_string(),
            grid_width: 20,
            grid_height: 14,
            cell_size_cm: 100,
            ..Default::default()
        };
        // Player at (5.5m, 7.5m) facing East (90 deg)
        map.tokens.push(TokenPlacement {
            entity_id: "u-sara".to_string(),
            label: "Sara".to_string(),
            x: 5,
            y: 7,
            visibility: MessageVisibility::Public,
        });
        map.token_visuals.push(TokenVisualSpec {
            entity_id: "u-sara".to_string(),
            facing_deg: 90,
            pos_x_cm: Some(550),
            pos_y_cm: Some(750),
            ..Default::default()
        });
        // Enemy 1: adjacent melee (6.8m, 7.5m -> 1.3m East, FocalFront)
        map.tokens.push(TokenPlacement {
            entity_id: "npc-close".to_string(),
            label: "Close Bruiser".to_string(),
            x: 6,
            y: 7,
            visibility: MessageVisibility::Public,
        });
        map.token_visuals.push(TokenVisualSpec {
            entity_id: "npc-close".to_string(),
            color_hex: "#f87171".to_string(),
            facing_deg: 270,
            pos_x_cm: Some(680),
            pos_y_cm: Some(750),
            ..Default::default()
        });
        // Enemy 2: front ranged (12.5m, 7.5m -> 7.0m East, FocalFront)
        map.tokens.push(TokenPlacement {
            entity_id: "npc-front".to_string(),
            label: "Front Rifleman".to_string(),
            x: 12,
            y: 7,
            visibility: MessageVisibility::Public,
        });
        map.token_visuals.push(TokenVisualSpec {
            entity_id: "npc-front".to_string(),
            color_hex: "#f87171".to_string(),
            facing_deg: 270,
            pos_x_cm: Some(1250),
            pos_y_cm: Some(750),
            ..Default::default()
        });
        // Enemy 3: rear blindspot (2.5m, 7.5m -> West behind Sara)
        map.tokens.push(TokenPlacement {
            entity_id: "npc-rear".to_string(),
            label: "Flanker Behind".to_string(),
            x: 2,
            y: 7,
            visibility: MessageVisibility::Public,
        });
        map.token_visuals.push(TokenVisualSpec {
            entity_id: "npc-rear".to_string(),
            color_hex: "#f87171".to_string(),
            facing_deg: 90,
            pos_x_cm: Some(250),
            pos_y_cm: Some(750),
            ..Default::default()
        });
        // Enemy 4: blocked behind full wall at x=15
        map.wall_edges.push(MapWallEdge {
            x: 15,
            y: 7,
            side: satya_schema::EdgeSide::West,
            kind: WallEdgeKind::Wall,
            material: Default::default(),
        });
        map.wall_edges.push(MapWallEdge {
            x: 15,
            y: 6,
            side: satya_schema::EdgeSide::West,
            kind: WallEdgeKind::Wall,
            material: Default::default(),
        });
        map.wall_edges.push(MapWallEdge {
            x: 15,
            y: 8,
            side: satya_schema::EdgeSide::West,
            kind: WallEdgeKind::Wall,
            material: Default::default(),
        });
        map.tokens.push(TokenPlacement {
            entity_id: "npc-walled".to_string(),
            label: "Walled Guard".to_string(),
            x: 16,
            y: 7,
            visibility: MessageVisibility::Public,
        });
        map.token_visuals.push(TokenVisualSpec {
            entity_id: "npc-walled".to_string(),
            color_hex: "#f87171".to_string(),
            facing_deg: 270,
            pos_x_cm: Some(1650),
            pos_y_cm: Some(750),
            ..Default::default()
        });
        // Enemy 5: GM-only hidden ambush
        map.tokens.push(TokenPlacement {
            entity_id: "npc-ambush".to_string(),
            label: "Hidden Ambush".to_string(),
            x: 9,
            y: 6,
            visibility: MessageVisibility::GmOnly,
        });

        let me = Participant::human("u-sara", "sara", "Sara", SessionRole::Player);
        let sheet = CharacterSheetState::from_preset("sara_valkyrie");
        let wb = CombatWorkbenchState::default();
        let combatants = vec![CombatantTickEntry {
            entity_id: "npc-close".to_string(),
            display_name: "Close Bruiser".to_string(),
            role_or_faction: "Enemy".to_string(),
            tactical: satya_schema::CombatantTacticalState {
                post_action_guard: Some(6),
                triad_c: Some(7),
                ..Default::default()
            },
            ..Default::default()
        }];

        // Player view: hidden GM_ONLY token excluded, numeric Guard redacted
        let res_player = resolve_combat_targets(&CombatTargetResolutionContext {
            map: &map,
            selected_map_entity_id: Some("u-sara"),
            self_participant: Some(&me),
            roster: std::slice::from_ref(&me),
            character_sheet: &sheet,
            combatants: &combatants,
            session_npcs: &[],
            workbench: &wb,
            can_see_gm_secrets: false,
            weapon_max_reach: 1,
        });
        assert_eq!(res_player.self_token_id.as_deref(), Some("u-sara"));
        assert_eq!(res_player.auto_engage_ids, vec!["npc-close".to_string()]);
        assert!(!res_player
            .opponents
            .iter()
            .any(|o| o.entity_id == "npc-ambush"));

        let close = res_player
            .opponents
            .iter()
            .find(|o| o.entity_id == "npc-close")
            .unwrap();
        assert!(close.known_guard.is_none());
        assert_eq!(close.suggested_measure, Some(MeasureBand::Pocket));

        let visible_ids = visible_aware_hostile_ids(&res_player.opponents);
        assert!(visible_ids.contains(&"npc-close".to_string()));
        assert!(visible_ids.contains(&"npc-front".to_string()));
        assert!(!visible_ids.contains(&"npc-rear".to_string()));
        assert!(!visible_ids.contains(&"npc-walled".to_string()));

        // Manually marking rear flanker Aware adds it to visible_aware_hostile_ids
        let mut wb_aware = wb.clone();
        wb_aware
            .manual_aware_entity_ids
            .insert("npc-rear".to_string());
        wb_aware.engaged_opponent_ids = vec!["npc-close".to_string(), "npc-rear".to_string()];
        wb_aware.selected_ranged_target_ids = vec!["npc-front".to_string()];
        let res_gm = resolve_combat_targets(&CombatTargetResolutionContext {
            map: &map,
            selected_map_entity_id: Some("u-sara"),
            self_participant: Some(&me),
            roster: std::slice::from_ref(&me),
            character_sheet: &sheet,
            combatants: &combatants,
            session_npcs: &[],
            workbench: &wb_aware,
            can_see_gm_secrets: true,
            weapon_max_reach: 1,
        });
        assert!(visible_aware_hostile_ids(&res_gm.opponents).contains(&"npc-rear".to_string()));
        let close_gm = res_gm
            .opponents
            .iter()
            .find(|o| o.entity_id == "npc-close")
            .unwrap();
        assert_eq!(close_gm.known_guard, Some(6));

        let melee_html = format_melee_engagement_panel_html(&res_gm);
        assert!(melee_html.contains("Outnumbered 1v2"));
        assert!(melee_html.contains("Close Bruiser"));
        assert!(melee_html.contains("Flanker Behind"));

        let ranged_html =
            format_ranged_targets_panel_html(&res_gm, "hk416_carbine_556", false, false, false);
        assert!(ranged_html.contains("Select All Visible &amp; Aware"));
        assert!(ranged_html.contains("Front Rifleman"));
        assert!(ranged_html.contains("7.0m"));
    }
}
