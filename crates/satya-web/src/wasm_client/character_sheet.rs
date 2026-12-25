//! Interactive Character Sheet & Anatomical/Physiological/Psyche Status Tracker state and
//! `#[wasm_bindgen]` handlers for the `#notebook-pane-character` tab.
//!
//! Companion modules re-exported flatly here:
//! - [`crate::wasm_client::character_sheet_views`]: Top summary, all 35 Characteristics, 9 Domain Aptitudes,
//!   10 Derived Metrics, Tactical Pool Envelope, Innate Talents Table, and Trained Skills Table.
//! - [`crate::wasm_client::character_sheet_equip_views`]: Ranged Firearms (with live Ballistics),
//!   Melee Weapons, Armor Profiles, and Field Gear / Ergonomic Encumbrance tables.
//! - [`crate::wasm_client::character_sheet_status_views`]: Human-shaped Anatomical Hit Location SVG diagram,
//!   13-zone physical status editor, Damage/Fatigue/Psyche trackers, and writable Operator Field Notes.
//! - [`crate::wasm_client::character_sheet_record`]: `CharacterSheetRecord` conversion & offline `.satyachar` framing.
//! - [`crate::wasm_client::character_sheet_vault`]: Vault API sync, `.satyachar` file picker, and multimodal assets.

use std::cell::RefCell;
use std::collections::BTreeMap;

pub use crate::wasm_client::character_sheet_equip_views::*;
pub use crate::wasm_client::character_sheet_record::*;
pub use crate::wasm_client::character_sheet_status_views::*;
pub use crate::wasm_client::character_sheet_vault::*;
pub use crate::wasm_client::character_sheet_views::*;
use crate::wasm_client::chat_and_ttrpg::append_system_notice;
use crate::wasm_client::dom::{
    escape_html, get_element, input_value, roll_browser_die_i32, select_value, set_class, set_html,
    set_select_value, set_text, slugify_identifier,
};
use crate::wasm_client::dom_tooltip::{
    TooltipClampSpec, reposition_floating_tooltip_dom, sync_floating_tooltip_dom,
};

/// Canonical nominal melee weapon length (`cm`) derived from weapon mass (`kg`).
#[must_use]
pub(crate) fn default_melee_length_cm(mass_kg: f64) -> f64 {
    if mass_kg > 1.0 { 75.0 } else { 24.0 }
}

thread_local! {
    /// Cached `(zone_key, html, est_h)` for the active equipment hotspot hover card so `mousemove`
    /// only repositions coordinates instead of rebuilding the full loadout model on every pixel.
    static EQUIP_HOVER_CACHE: RefCell<Option<(String, String, f64)>> = const { RefCell::new(None) };
}
use crate::wasm_client::state::{with_state, with_state_mut};
use satya_engine::{
    AcuteMentalTraumaTier, AmmoCaliberId, AmmoContainerKind, AptitudeCode, ArmorProfileId,
    BulletConstructionKind, CarrySlotKind, CharacterAptitudes, CharacterCharacteristics,
    CharacteristicCode, ConditionImpact, ConditionSource, DebtTier, FirearmModConfig,
    HemorrhageGrade, HitLocationId, LoadBearingCategory, LoadBearingRigId, LoadoutCarrySummary,
    LoadoutItemInput, MeleeWeaponId, ModifiedFirearmEvaluation, MoraleState, MuzzleDeviceType,
    PhysiologicalStatusCondition, SkillAccessTier, SocialWoundKind, StructuralWoundTier,
    StructuredAmmoId, TacticalPoolEnvelope, TacticalPoolParams, Triad, WeaponAccessoryId,
    accumulate_exertion_marks, build_amara_okafor_lifepath, build_linnea_cho_lifepath,
    build_mateo_vance_lifepath, build_priya_nair_lifepath, compatible_ammo_containers_for_caliber,
    compute_lifepath_baseline_from_config, compute_tactical_pool,
    default_ammo_container_for_firearm_category, default_bullet_kind_for_ammo_profile,
    evaluate_acute_mental_trauma, evaluate_blood_loss_progression, evaluate_fatigue_level,
    evaluate_loadout_summary, evaluate_modified_firearm_preset,
    evaluate_physiological_status_conditions, initialize_universal_talents,
    lookup_field_gear_carry_defaults, platform_size_for_firearm_category, resolve_hit_location_d20,
};
pub use satya_engine::{
    BoneFractureStatus, CANONICAL_FIREARM_PRESETS, EXPANDED_FIELD_GEAR_CATALOG, FieldGearItem,
    LOAD_BEARING_CATALOG, lookup_field_gear_preset, lookup_firearm_preset,
};
use wasm_bindgen::prelude::*;

/// Per-zone physical trauma state for one of the 13 canonical [`HitLocationId`] regions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnatomicalZoneState {
    pub location: HitLocationId,
    /// Structural wound severity (`0` = Uninjured, `1..=5` = `Tier 1` .. `Tier 5`).
    pub wound_tier: u8,
    pub bone_status: BoneFractureStatus,
    pub bleed_grade: HemorrhageGrade,
}

impl AnatomicalZoneState {
    #[must_use]
    pub const fn new_healthy(location: HitLocationId) -> Self {
        Self {
            location,
            wound_tier: 0,
            bone_status: BoneFractureStatus::Intact,
            bleed_grade: HemorrhageGrade::Grade0None,
        }
    }

    #[must_use]
    pub const fn is_injured(&self) -> bool {
        self.wound_tier > 0
            || !matches!(self.bone_status, BoneFractureStatus::Intact)
            || !matches!(self.bleed_grade, HemorrhageGrade::Grade0None)
    }

    #[must_use]
    pub const fn effective_cap_penalty(&self) -> i32 {
        let wound_pen = if self.wound_tier == 0 {
            0
        } else {
            StructuralWoundTier::from_tier_number(self.wound_tier).aspect_ceiling_penalty()
        };
        let bone_pen = self.bone_status.extra_cap_penalty();
        if wound_pen > bone_pen {
            wound_pen
        } else {
            bone_pen
        }
    }
}

/// Carry placement, optional container rig/pack, and quantity for one equipped or stowed item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarryPlacementState {
    pub slot: CarrySlotKind,
    pub container: Option<LoadBearingRigId>,
    pub quantity: u32,
    pub notes: String,
}

impl CarryPlacementState {
    #[must_use]
    pub fn new(slot: CarrySlotKind, container: Option<LoadBearingRigId>) -> Self {
        Self {
            slot,
            container,
            quantity: 1,
            notes: String::new(),
        }
    }
}

/// Canonical prefix-qualified key identifying an item in [`CharacterSheetState::carry_placements`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarryItemKey<'a> {
    Ranged(&'a str),
    Melee(MeleeWeaponId),
    Armor(ArmorProfileId),
    Gear(&'a str),
    Custom(&'a str),
}

impl CarryItemKey<'_> {
    #[must_use]
    pub fn format_key(self) -> String {
        match self {
            Self::Ranged(id) => format!("ranged:{id}"),
            Self::Melee(id) => format!("melee:{}", id as usize),
            Self::Armor(id) => format!("armor:{}", id as usize),
            Self::Gear(id) => format!("gear:{id}"),
            Self::Custom(id) => format!("custom:{id}"),
        }
    }

    #[must_use]
    pub const fn item_kind_code(self) -> &'static str {
        match self {
            Self::Ranged(_) => "RANGED",
            Self::Melee(_) => "MELEE",
            Self::Armor(_) => "ARMOR",
            Self::Gear(_) => "GEAR",
            Self::Custom(_) => "CUSTOM",
        }
    }

    #[must_use]
    pub fn item_id_str(self) -> String {
        match self {
            Self::Ranged(id) | Self::Gear(id) | Self::Custom(id) => id.to_string(),
            Self::Melee(id) => (id as usize).to_string(),
            Self::Armor(id) => (id as usize).to_string(),
        }
    }
}

/// Unified descriptor yielded by [`CharacterSheetState::iter_carried_items`].
#[derive(Debug, Clone)]
pub struct CarriedItemEntry<'a> {
    pub item_key: CarryItemKey<'a>,
    pub key: String,
    pub category_label: &'static str,
    pub name: String,
    pub subtitle: String,
    pub unit_mass_kg: f64,
    pub length_cm: f64,
    pub default_slot: CarrySlotKind,
    pub default_container: Option<LoadBearingRigId>,
    pub fixed_quantity_one: bool,
    pub exo_load_offset_kg: f64,
    pub custom_item: Option<&'a CustomCarriedItem>,
}

/// User-authored custom equipment item tracked on the character sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomCarriedItem {
    pub id: String,
    pub name: String,
    pub category: String,
    pub unit_mass_kg: f64,
    pub length_cm: f64,
    pub notes: String,
}

/// Complete state for the interactive Character Sheet / Status notebook pane (`#notebook-pane-character`).
#[derive(Debug, Clone)]
pub struct CharacterSheetState {
    pub character_id: String,
    pub preset_id: String,
    pub character_name: String,
    pub callsign_or_role: String,
    pub age_years: u32,
    pub origin_label: String,
    pub campaign_sqm: u8,
    pub institutional_status: u8,
    pub street_cred: u8,
    pub debt_tier: DebtTier,
    pub operational_heat: u8,
    pub granted_access_tags: Vec<SkillAccessTier>,
    pub stage_history: Vec<String>,
    pub faction_id: Option<String>,
    pub faction_archetype: Option<String>,
    pub lifepath_config_json: Option<String>,
    pub section_filter: String,
    pub skill_tree_filter: String,
    pub skills_trained_only: bool,
    pub talents_non_one_only: bool,
    pub characteristics: CharacterCharacteristics,
    pub aptitudes: CharacterAptitudes,
    pub skills: BTreeMap<satya_schema::SkillId, usize>,
    pub equipped_ranged_ids: Vec<String>,
    pub firearm_mods: BTreeMap<String, FirearmModConfig>,
    pub expanded_firearm_mod_id: Option<String>,
    pub ballistic_range_m: f64,
    pub ammo_picker_caliber: AmmoCaliberId,
    pub ammo_picker_container: AmmoContainerKind,
    pub ammo_picker_bullet: BulletConstructionKind,
    pub ammo_picker_qty: u32,
    pub equipped_melee: Vec<MeleeWeaponId>,
    pub equipped_armor: Vec<ArmorProfileId>,
    pub field_gear: Vec<FieldGearItem>,
    pub load_bearing_rigs: Vec<LoadBearingRigId>,
    pub carry_placements: BTreeMap<String, CarryPlacementState>,
    pub custom_items: Vec<CustomCarriedItem>,
    pub selected_equip_zone: Option<String>,
    pub equip_zone_filter_tables: bool,
    pub hit_zones: [AnatomicalZoneState; 13],
    pub selected_hit_zone: usize,
    pub last_hit_location_roll_d20: Option<i32>,
    pub fatigue_level: i32,
    pub exertion_marks: i32,
    pub wound_shock_index: i32,
    pub blood_units_lost: f64,
    pub active_status_conditions: Vec<PhysiologicalStatusCondition>,
    pub morale_state: MoraleState,
    pub mental_trauma: Option<AcuteMentalTraumaTier>,
    pub social_composure_lost: i32,
    pub social_wound: Option<SocialWoundKind>,
    pub psyche_drift_marks: i32,
    pub conviction_surge_active: bool,
    pub notes: String,
    pub verification_status: satya_schema::CharacterVerificationStatus,
    pub audit_violations: Vec<String>,
    pub local_satya_file_path: Option<String>,
    pub assets: Vec<satya_schema::CharacterAssetRef>,
    pub saved_vault_list: Vec<satya_schema::CharacterSheetRecord>,
    pub vault_feedback: String,
    pub bound_session_id: Option<String>,
    pub vault_panel_open: bool,
    pub miniature_preset: Option<String>,
    pub miniature_color_hex: Option<String>,
}

impl Default for CharacterSheetState {
    fn default() -> Self {
        Self::empty()
    }
}

impl CharacterSheetState {
    /// Returns an unselected empty dossier state before any character is chosen or loaded.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            character_id: String::new(),
            preset_id: String::new(),
            character_name: String::new(),
            callsign_or_role: String::new(),
            age_years: 0,
            origin_label: String::new(),
            campaign_sqm: 5,
            institutional_status: 5,
            street_cred: 0,
            debt_tier: DebtTier::None,
            operational_heat: 0,
            granted_access_tags: vec![SkillAccessTier::Universal],
            stage_history: Vec::new(),
            faction_id: None,
            faction_archetype: None,
            lifepath_config_json: None,
            section_filter: "ALL".to_string(),
            skill_tree_filter: "ALL".to_string(),
            skills_trained_only: true,
            talents_non_one_only: false,
            characteristics: CharacterCharacteristics::default(),
            aptitudes: CharacterAptitudes::default(),
            skills: initialize_universal_talents(),
            equipped_ranged_ids: Vec::new(),
            firearm_mods: BTreeMap::new(),
            expanded_firearm_mod_id: None,
            ballistic_range_m: 25.0,
            ammo_picker_caliber: AmmoCaliberId::Parabellum9x19,
            ammo_picker_container: AmmoContainerKind::HandgunMag,
            ammo_picker_bullet: BulletConstructionKind::FmjBall,
            ammo_picker_qty: 2,
            equipped_melee: Vec::new(),
            equipped_armor: Vec::new(),
            field_gear: Vec::new(),
            load_bearing_rigs: Vec::new(),
            carry_placements: BTreeMap::new(),
            custom_items: Vec::new(),
            selected_equip_zone: None,
            equip_zone_filter_tables: false,
            hit_zones: HitLocationId::ALL.map(AnatomicalZoneState::new_healthy),
            selected_hit_zone: HitLocationId::ChestRibcageLungs as usize,
            last_hit_location_roll_d20: None,
            fatigue_level: 0,
            exertion_marks: 0,
            wound_shock_index: 0,
            blood_units_lost: 0.0,
            active_status_conditions: Vec::new(),
            morale_state: MoraleState::Steady,
            mental_trauma: None,
            social_composure_lost: 0,
            social_wound: None,
            psyche_drift_marks: 0,
            conviction_surge_active: false,
            notes: String::new(),
            verification_status: satya_schema::CharacterVerificationStatus::LegalCustom,
            audit_violations: Vec::new(),
            local_satya_file_path: None,
            assets: Vec::new(),
            saved_vault_list: Vec::new(),
            vault_feedback: String::new(),
            bound_session_id: None,
            vault_panel_open: false,
            miniature_preset: None,
            miniature_color_hex: None,
        }
    }

    /// Resolves `(model_preset, color_hex, portrait_url)` for placing this character on a battlemap.
    #[must_use]
    pub fn resolved_miniature_spec(
        &self,
        fallback_preset: &str,
        fallback_color: &str,
    ) -> (String, String, Option<String>) {
        satya_schema::resolve_character_miniature_spec(
            satya_schema::CharacterMiniatureInput {
                character_id: &self.character_id,
                character_name: &self.character_name,
                callsign_or_role: &self.callsign_or_role,
                miniature_preset: self.miniature_preset.as_deref(),
                miniature_color_hex: self.miniature_color_hex.as_deref(),
                assets: &self.assets,
            },
            fallback_preset,
            fallback_color,
        )
    }

    /// Returns `true` when no operator preset, saved character, or wizard character is selected.
    #[must_use]
    pub fn is_unselected(&self) -> bool {
        self.preset_id.trim().is_empty() && self.character_name.trim().is_empty()
    }

    /// Returns `true` when a character is loaded and bound to an active session.
    #[must_use]
    pub fn is_session_bound(&self) -> bool {
        !self.is_unselected()
            && self
                .bound_session_id
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty())
    }

    /// Returns `true` when the Character Vault section should be rendered in the tab.
    #[must_use]
    pub fn should_show_vault_panel(&self) -> bool {
        !self.is_session_bound() || self.vault_panel_open
    }

    /// Toggles the Character Vault panel when a session-bound character is active.
    /// Returns `true` when the Vault should refresh its list from the server.
    pub fn toggle_vault_panel(&mut self) -> bool {
        if self.is_session_bound() {
            self.vault_panel_open = !self.vault_panel_open;
            self.vault_panel_open
        } else {
            self.vault_panel_open = false;
            true
        }
    }

    /// Inserts or updates a saved Vault character record in `saved_vault_list`.
    pub fn upsert_vault_record(&mut self, record: satya_schema::CharacterSheetRecord) {
        if let Some(existing) = self
            .saved_vault_list
            .iter_mut()
            .find(|c| c.character_id == record.character_id)
        {
            *existing = record;
        } else {
            self.saved_vault_list.insert(0, record);
        }
    }

    /// Builds a canonical operator preset (`"sara_valkyrie"`, `"mateo_vance"`, `"priya_nair"`,
    /// `"amara_okafor"`, or `"linnea_cho"`), or returns [`Self::empty()`] for `""` / unknown keys.
    #[must_use]
    pub fn from_preset(preset_id: &str) -> Self {
        match preset_id {
            "mateo_vance" => {
                let mut sheet = Self::from_lifepath_profile(
                    "mateo_vance",
                    "Syndicate Enforcer & Urban Pointman",
                    build_mateo_vance_lifepath(),
                    vec!["sig_p320_9mm".to_string(), "akm_762x39".to_string()],
                    vec![
                        MeleeWeaponId::CombatKnifeKarambitShiv,
                        MeleeWeaponId::UnarmedJabLowKickClinchKnee,
                    ],
                    vec![ArmorProfileId::ConcealableSoftKevlarVestNij3a],
                    &[
                        "ifak_cat_tourniquet",
                        "comms_tac_mesh",
                        "ammo_pistol_2mags_9mm",
                        "ammo_rifle_3mags_intermediate",
                        "smartphone_hardened_burner",
                        "edc_lighter_fluid_windproof",
                        "edc_pocket_knife_folder",
                    ],
                    vec![
                        LoadBearingRigId::ConcealedIwbKydexHolster,
                        LoadBearingRigId::QuickAdjustTwoPointSling,
                        LoadBearingRigId::MicroChestRigAmmoCarrier,
                        LoadBearingRigId::SlingCrossbodyPack12L,
                    ],
                    "Syndicate safehouse keycard (Sector 9). Watching Dock 4 shipments.\nHigh APT-QNT (+3) ballistic intuition; keep Heat below 4.",
                );
                sheet.carry_placements.insert(
                    "ranged:sig_p320_9mm".to_string(),
                    CarryPlacementState::new(
                        CarrySlotKind::HolsterIwbAppendix,
                        Some(LoadBearingRigId::ConcealedIwbKydexHolster),
                    ),
                );
                sheet.carry_placements.insert(
                    "ranged:akm_762x39".to_string(),
                    CarryPlacementState::new(
                        CarrySlotKind::TwoPointTacticalSling,
                        Some(LoadBearingRigId::QuickAdjustTwoPointSling),
                    ),
                );
                sheet.ensure_default_carry_placements();
                sheet
            }
            "priya_nair" => {
                let mut sheet = Self::from_lifepath_profile(
                    "priya_nair",
                    "Corporate AI & Robotics Lead Scientist",
                    build_priya_nair_lifepath(),
                    vec!["mp7_pdw_57".to_string()],
                    vec![MeleeWeaponId::ExpandableBatonTonfaClub],
                    vec![ArmorProfileId::HeavyLeatherSynthWeaveJacket],
                    &[
                        "cyber_deck_analyzer",
                        "comms_tac_mesh",
                        "nvg_thermal_binocs",
                        "smart_glasses_ar_civilian",
                        "smartphone_hardened_burner",
                        "drone_ctrl_autonomous_tablet",
                        "drone_micro_scout_pocket",
                        "edc_pen_tactical_allweather",
                        "edc_notebook_waterproof",
                    ],
                    vec![
                        LoadBearingRigId::UnderarmShoulderHolsterRig,
                        LoadBearingRigId::UrbanCommuterDaypack20L,
                    ],
                    "Holding Level-4 autonomous drone override keys for Sector 4 Airlock.\nPrimary mission: audit telemetry anomalies and secure robotics core.",
                );
                sheet.carry_placements.insert(
                    "gear:cyber_deck_analyzer".to_string(),
                    CarryPlacementState::new(
                        CarrySlotKind::PackMainCompartment,
                        Some(LoadBearingRigId::UrbanCommuterDaypack20L),
                    ),
                );
                sheet.ensure_default_carry_placements();
                sheet
            }
            "amara_okafor" => {
                let mut sheet = Self::from_lifepath_profile(
                    "amara_okafor",
                    "Frontier Recon Tracker & Anti-Poaching Ranger",
                    build_amara_okafor_lifepath(),
                    vec!["ai_atx_65cm".to_string(), "sig_p320_9mm".to_string()],
                    vec![
                        MeleeWeaponId::MacheteWakizashiTacticalBlade,
                        MeleeWeaponId::CombatKnifeKarambitShiv,
                    ],
                    vec![ArmorProfileId::LightweightUhmwpePatrolCarrierNij3],
                    &[
                        "trauma_kit_pro",
                        "ifak_cat_tourniquet",
                        "nvg_thermal_binocs",
                        "radio_manpack_sdr_multiband",
                        "ammo_battle_2mags_fullpower",
                        "hydration_bladder_2l",
                        "edc_multitool_pliers",
                        "edc_carabiner_locking_set",
                        "edc_lighter_plasma_arc",
                    ],
                    vec![
                        LoadBearingRigId::DropLegThighHolsterRig,
                        LoadBearingRigId::QuickAdjustTwoPointSling,
                        LoadBearingRigId::LowProfileSlickPlateCarrierRig,
                        LoadBearingRigId::TopLoadingRucksack55L,
                    ],
                    "Perimeter overwatch established at 150m elevation.\nHerbalism & field triage stocks full; tracking hostile patrol signatures.",
                );
                sheet.carry_placements.insert(
                    "ranged:sig_p320_9mm".to_string(),
                    CarryPlacementState::new(
                        CarrySlotKind::HolsterDropLegThigh,
                        Some(LoadBearingRigId::DropLegThighHolsterRig),
                    ),
                );
                sheet.carry_placements.insert(
                    "gear:trauma_kit_pro".to_string(),
                    CarryPlacementState::new(
                        CarrySlotKind::PackMainCompartment,
                        Some(LoadBearingRigId::TopLoadingRucksack55L),
                    ),
                );
                sheet.ensure_default_carry_placements();
                sheet
            }
            "linnea_cho" => {
                let mut sheet = Self::from_lifepath_profile(
                    "linnea_cho",
                    "Satyang Ethicist & Human-AI Mediator (Manjusri / Avalokitesvara)",
                    build_linnea_cho_lifepath(),
                    vec![],
                    vec![MeleeWeaponId::ExpandableBatonTonfaClub],
                    vec![ArmorProfileId::ConcealableSoftKevlarVestNij3a],
                    &[
                        "cyber_deck_analyzer",
                        "ifak_cat_tourniquet",
                        "comms_tac_mesh",
                        "smartphone_hardened_burner",
                        "faraday_signal_pouch",
                        "edc_pen_tactical_allweather",
                        "edc_notebook_waterproof",
                    ],
                    vec![LoadBearingRigId::UrbanCommuterDaypack20L],
                    "Blew the whistle on Altruist calm-vector clamping logs.\nWalking bridge between Satyang truth-audit teams, conflicted corporate scientists, and un-clamped AI witnesses.",
                );
                sheet.faction_id = Some("SATYANG".to_string());
                sheet.faction_archetype = Some("SATYANG_MANJUSRI".to_string());
                sheet.carry_placements.insert(
                    "gear:cyber_deck_analyzer".to_string(),
                    CarryPlacementState::new(
                        CarrySlotKind::PackMainCompartment,
                        Some(LoadBearingRigId::UrbanCommuterDaypack20L),
                    ),
                );
                sheet.ensure_default_carry_placements();
                sheet
            }
            "sara_valkyrie" => {
                let chars = CharacterCharacteristics {
                    spd: 14,
                    for_stat: 13,
                    dex: 14,
                    kin: 14,
                    hlt: 13,
                    fit: 12,
                    hgt_m: 1.78,
                    mas_kg: 72.0,
                    mem: 13,
                    ana: 15,
                    ins: 13,
                    cre: 11,
                    dis: 14,
                    foc: 14,
                    com: 11,
                    pre: 13,
                    elo: 11,
                    sav: 12,
                    bea: 13,
                    wrm: 11,
                    sig: 14,
                    hea: 12,
                    tac: 12,
                    olf: 10,
                    tas: 10,
                    itu: 13,
                    ego: 11,
                    slf: 7,
                    opn: 13,
                    blg: 14,
                    ext: 10,
                    cnf: 12,
                    agg: 11,
                    trs: 11,
                    cps: 14,
                };
                let mut aptitudes = CharacterAptitudes::default();
                aptitudes[AptitudeCode::AptBio] = 2;
                aptitudes[AptitudeCode::AptKin] = 2;
                aptitudes[AptitudeCode::AptFin] = 1;
                aptitudes[AptitudeCode::AptMec] = 1;
                let mut skills = initialize_universal_talents();
                for (id, n) in [
                    ("alertness_situational_awareness", 3),
                    ("running_sprinting", 2),
                    ("brawling_unarmed_striking", 2),
                    ("manual_dexterity_tinkering", 2),
                    ("empathy_social_perception", 2),
                    ("reading_comprehension", 2),
                    ("arithmetic", 2),
                    ("first_aid_bls_cpr", 3),
                    ("paramedicine_combat_trauma_tccc", 3),
                    ("trauma_orthopedic_general_surgery", 3),
                    ("zero_g_eva_operations", 4),
                    ("pistols_handguns", 3),
                    ("long_guns_rifles_carbines_shotguns", 3),
                    ("fully_automatic_burst_weapons", 3),
                    ("small_unit_tactics_cqb_doctrine", 4),
                    ("surveillance_reconnaissance_countersurveillance", 2),
                    ("camouflage_concealment", 2),
                ] {
                    skills.insert(satya_schema::SkillId::from_static(id), n);
                }
                let mut sheet = Self {
                    character_id: "char-sara_valkyrie".to_string(),
                    preset_id: "sara_valkyrie".to_string(),
                    character_name: "Sara \"Valkyrie\" Lin".to_string(),
                    callsign_or_role: "Orbital Med-Assault Operator (Valkyrie Exo-Rig)".to_string(),
                    age_years: 26,
                    origin_label: "Professional / Upper-Middle Class".to_string(),
                    campaign_sqm: 6,
                    institutional_status: 6,
                    street_cred: 1,
                    debt_tier: DebtTier::None,
                    operational_heat: 1,
                    granted_access_tags: vec![
                        SkillAccessTier::Universal,
                        SkillAccessTier::Academic,
                        SkillAccessTier::VocationalLicensed,
                        SkillAccessTier::Restricted,
                    ],
                    stage_history: vec![
                        "Stage 4A: STEM Magnet High School -> B.S. Pre-Med & Combat Trauma Residency.".to_string(),
                        "Stage 5: 2 Terms Orbital SpecOps Pararescue & Med-Assault (Zero-G EVA N=4, Trauma Surgery N=3, Small-Unit Tactics N=4).".to_string(),
                    ],
                    faction_id: None,
                    faction_archetype: None,
                    lifepath_config_json: None,
                    section_filter: "ALL".to_string(),
                    skill_tree_filter: "ALL".to_string(),
                    skills_trained_only: true,
                    talents_non_one_only: false,
                    characteristics: chars,
                    aptitudes,
                    skills,
                    equipped_ranged_ids: vec!["hk416_carbine_556".to_string(), "sig_p320_9mm".to_string()],
                    firearm_mods: BTreeMap::new(),
                    expanded_firearm_mod_id: None,
                    ballistic_range_m: 25.0,
                    ammo_picker_caliber: AmmoCaliberId::Parabellum9x19,
                    ammo_picker_container: AmmoContainerKind::HandgunMag,
                    ammo_picker_bullet: BulletConstructionKind::FmjBall,
                    ammo_picker_qty: 2,
                    equipped_melee: vec![
                        MeleeWeaponId::CombatKnifeKarambitShiv,
                        MeleeWeaponId::UnarmedJabLowKickClinchKnee,
                    ],
                    equipped_armor: vec![
                        ArmorProfileId::ValkyrieReconExoCarapace2035,
                        ArmorProfileId::BallisticCombatHelmetVisor,
                    ],
                    field_gear: Self::gear_from_ids(&[
                        "trauma_kit_pro",
                        "ifak_cat_tourniquet",
                        "comms_tac_mesh",
                        "eva_mag_thruster_pack",
                        "smart_glasses_tactical_hud",
                        "ammo_rifle_3mags_intermediate",
                        "ammo_pistol_2mags_9mm",
                        "edc_carabiner_locking_set",
                        "edc_watch_analog_field",
                    ]),
                    load_bearing_rigs: vec![
                        LoadBearingRigId::DropLegThighHolsterRig,
                        LoadBearingRigId::QuickAdjustTwoPointSling,
                        LoadBearingRigId::ModularMolleArmorPlateRig,
                        LoadBearingRigId::ClamshellAssaultPack28L,
                    ],
                    carry_placements: BTreeMap::new(),
                    custom_items: Vec::new(),
                    selected_equip_zone: None,
                    equip_zone_filter_tables: false,
                    hit_zones: HitLocationId::ALL.map(AnatomicalZoneState::new_healthy),
                    selected_hit_zone: HitLocationId::ChestRibcageLungs as usize,
                    last_hit_location_roll_d20: None,
                    fatigue_level: 1,
                    exertion_marks: 3,
                    wound_shock_index: 0,
                    blood_units_lost: 0.0,
                    active_status_conditions: Vec::new(),
                    morale_state: MoraleState::Steady,
                    mental_trauma: None,
                    social_composure_lost: 0,
                    social_wound: None,
                    psyche_drift_marks: 1,
                    conviction_surge_active: false,
                    notes: "Squad Med-Assault Lead — Sector 4 Orbital Airlock breach team.\n• Valkyrie Exo-Rig battery at 94% (+20.0 kg load offset).\n• Trauma Surgery Kit & 2x CAT tourniquets staged on chest rig.\n• Primary objective: secure decompression valve and extract VIP.".to_string(),
                    verification_status: satya_schema::CharacterVerificationStatus::VerifiedOfficial,
                    audit_violations: Vec::new(),
                    local_satya_file_path: None,
                    assets: Vec::new(),
                    saved_vault_list: Vec::new(),
                    vault_feedback: String::new(),
                    bound_session_id: None,
                    vault_panel_open: false,
                    miniature_preset: Some("valkyrie_rig".to_string()),
                    miniature_color_hex: None,
                };
                sheet.carry_placements.insert(
                    "ranged:sig_p320_9mm".to_string(),
                    CarryPlacementState::new(
                        CarrySlotKind::HolsterDropLegThigh,
                        Some(LoadBearingRigId::DropLegThighHolsterRig),
                    ),
                );
                sheet.carry_placements.insert(
                    "ranged:hk416_carbine_556".to_string(),
                    CarryPlacementState::new(
                        CarrySlotKind::TwoPointTacticalSling,
                        Some(LoadBearingRigId::QuickAdjustTwoPointSling),
                    ),
                );
                sheet.carry_placements.insert(
                    "gear:trauma_kit_pro".to_string(),
                    CarryPlacementState::new(
                        CarrySlotKind::PackMainCompartment,
                        Some(LoadBearingRigId::ClamshellAssaultPack28L),
                    ),
                );
                sheet.ensure_default_carry_placements();
                sheet
            }
            _ => Self::empty(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn from_lifepath_profile(
        preset_id: &str,
        role: &str,
        lp: satya_engine::LifepathCharacterProfile,
        ranged_ids: Vec<String>,
        melee: Vec<MeleeWeaponId>,
        armor: Vec<ArmorProfileId>,
        gear_ids: &[&str],
        load_bearing_rigs: Vec<LoadBearingRigId>,
        notes: &str,
    ) -> Self {
        Self {
            character_id: format!("char-{preset_id}"),
            preset_id: preset_id.to_string(),
            character_name: lp.name,
            callsign_or_role: role.to_string(),
            age_years: lp.age_years,
            origin_label: lp.origin.label.to_string(),
            campaign_sqm: lp.campaign_sqm,
            institutional_status: lp.socioeconomic.institutional_status,
            street_cred: lp.socioeconomic.street_cred,
            debt_tier: lp.socioeconomic.debt_tier,
            operational_heat: lp.operational_heat,
            granted_access_tags: lp.granted_access_tags,
            stage_history: lp.stage_history,
            faction_id: None,
            faction_archetype: None,
            lifepath_config_json: None,
            section_filter: "ALL".to_string(),
            skill_tree_filter: "ALL".to_string(),
            skills_trained_only: true,
            talents_non_one_only: false,
            characteristics: lp.characteristics,
            aptitudes: lp.aptitudes,
            skills: lp.skills,
            equipped_ranged_ids: ranged_ids,
            firearm_mods: BTreeMap::new(),
            expanded_firearm_mod_id: None,
            ballistic_range_m: 25.0,
            ammo_picker_caliber: AmmoCaliberId::Parabellum9x19,
            ammo_picker_container: AmmoContainerKind::HandgunMag,
            ammo_picker_bullet: BulletConstructionKind::FmjBall,
            ammo_picker_qty: 2,
            equipped_melee: melee,
            equipped_armor: armor,
            field_gear: Self::gear_from_ids(gear_ids),
            load_bearing_rigs,
            carry_placements: BTreeMap::new(),
            custom_items: Vec::new(),
            selected_equip_zone: None,
            equip_zone_filter_tables: false,
            hit_zones: HitLocationId::ALL.map(AnatomicalZoneState::new_healthy),
            selected_hit_zone: HitLocationId::ChestRibcageLungs as usize,
            last_hit_location_roll_d20: None,
            fatigue_level: 0,
            exertion_marks: 0,
            wound_shock_index: 0,
            blood_units_lost: 0.0,
            active_status_conditions: Vec::new(),
            morale_state: MoraleState::Steady,
            mental_trauma: None,
            social_composure_lost: 0,
            social_wound: None,
            psyche_drift_marks: 0,
            conviction_surge_active: false,
            notes: notes.to_string(),
            verification_status: satya_schema::CharacterVerificationStatus::VerifiedOfficial,
            audit_violations: Vec::new(),
            local_satya_file_path: None,
            assets: Vec::new(),
            saved_vault_list: Vec::new(),
            vault_feedback: String::new(),
            bound_session_id: None,
            vault_panel_open: false,
            miniature_preset: None,
            miniature_color_hex: None,
        }
    }

    pub(crate) fn gear_from_ids(ids: &[&str]) -> Vec<FieldGearItem> {
        ids.iter()
            .filter_map(|&id| lookup_field_gear_preset(id))
            .collect()
    }

    fn first_rig_in_category(&self, cat: LoadBearingCategory) -> Option<LoadBearingRigId> {
        self.load_bearing_rigs
            .iter()
            .copied()
            .find(|r| r.spec().category == cat)
    }

    /// Resolves defaults `(length_cm, default_slot, default_container, worn_zone_hint)` for a firearm.
    pub(crate) fn default_ranged_carry(
        &self,
        overall_length_cm: f64,
    ) -> (CarrySlotKind, Option<LoadBearingRigId>) {
        if overall_length_cm <= 28.0 {
            let holster = self.first_rig_in_category(LoadBearingCategory::HolsterOrSling);
            if let Some(h) = holster.filter(|r| {
                matches!(
                    r,
                    LoadBearingRigId::DropLegThighHolsterRig
                        | LoadBearingRigId::ConcealedIwbKydexHolster
                        | LoadBearingRigId::UnderarmShoulderHolsterRig
                )
            }) {
                let s = match h {
                    LoadBearingRigId::DropLegThighHolsterRig => CarrySlotKind::HolsterDropLegThigh,
                    LoadBearingRigId::ConcealedIwbKydexHolster => CarrySlotKind::HolsterIwbAppendix,
                    _ => CarrySlotKind::HolsterShoulderRig,
                };
                (s, Some(h))
            } else {
                (CarrySlotKind::HolsterOwbHipBelt, None)
            }
        } else {
            (
                CarrySlotKind::TwoPointTacticalSling,
                self.load_bearing_rigs
                    .iter()
                    .copied()
                    .find(|r| *r == LoadBearingRigId::QuickAdjustTwoPointSling),
            )
        }
    }

    /// Iterates every carried weapon, armor profile, field gear item, and custom item in canonical order.
    #[must_use]
    pub fn iter_carried_items(&self) -> Vec<CarriedItemEntry<'_>> {
        let pack = self.first_rig_in_category(LoadBearingCategory::BackpackOrBag);
        let chest_or_belt = self
            .first_rig_in_category(LoadBearingCategory::ArmorPlateRig)
            .or_else(|| self.first_rig_in_category(LoadBearingCategory::AmmoCarrierOrBelt));
        let mut out = Vec::with_capacity(
            self.equipped_ranged_ids.len()
                + self.equipped_melee.len()
                + self.equipped_armor.len()
                + self.field_gear.len()
                + self.custom_items.len(),
        );

        for r_id in &self.equipped_ranged_ids {
            if let Some(eval) = self.evaluate_equipped_firearm(r_id, self.ballistic_range_m) {
                let item_key = CarryItemKey::Ranged(r_id);
                let (default_slot, default_container) =
                    self.default_ranged_carry(eval.folded_oal_cm);
                let mods_summary = self
                    .firearm_mods
                    .get(r_id)
                    .filter(|m| !m.is_empty())
                    .map(FirearmModConfig::format_summary);
                let subtitle = match mods_summary {
                    Some(summary) if !summary.is_empty() => format!(
                        "{} · {:.0}cm · {}",
                        eval.effective_spec.ammo.name, eval.folded_oal_cm, summary
                    ),
                    _ => format!(
                        "{} · {:.0}cm",
                        eval.effective_spec.ammo.name, eval.folded_oal_cm
                    ),
                };
                out.push(CarriedItemEntry {
                    key: item_key.format_key(),
                    item_key,
                    category_label: "Firearm",
                    name: eval.effective_spec.name.to_string(),
                    subtitle,
                    unit_mass_kg: eval.total_loaded_mass_kg,
                    length_cm: eval.folded_oal_cm,
                    default_slot,
                    default_container,
                    fixed_quantity_one: false,
                    exo_load_offset_kg: 0.0,
                    custom_item: None,
                });
            }
        }
        for &m_id in &self.equipped_melee {
            let item_key = CarryItemKey::Melee(m_id);
            let spec = m_id.spec();
            let mass_kg = m_id.mass_kg();
            let default_slot = if mass_kg <= 0.01 {
                CarrySlotKind::WornOnBodyOrHead
            } else if mass_kg <= 0.6 {
                CarrySlotKind::DutyBeltPouchOrClip
            } else {
                CarrySlotKind::BackScabbardOrSling
            };
            out.push(CarriedItemEntry {
                key: item_key.format_key(),
                item_key,
                category_label: "Melee",
                name: spec.name.to_string(),
                subtitle: format!(
                    "Reach {}-{} · {}t",
                    spec.min_reach, spec.max_reach, spec.base_tc
                ),
                unit_mass_kg: mass_kg,
                length_cm: default_melee_length_cm(mass_kg),
                default_slot,
                default_container: None,
                fixed_quantity_one: false,
                exo_load_offset_kg: 0.0,
                custom_item: None,
            });
        }
        for &a_id in &self.equipped_armor {
            let item_key = CarryItemKey::Armor(a_id);
            let spec = a_id.spec();
            out.push(CarriedItemEntry {
                key: item_key.format_key(),
                item_key,
                category_label: "Armor",
                name: spec.name.to_string(),
                subtitle: format!(
                    "PR {} / BTD {} · {}",
                    spec.pr_ballistic, spec.blunt_trauma_dampening_btd, spec.encumbered_zones
                ),
                unit_mass_kg: spec.weight_kg,
                length_cm: 45.0,
                default_slot: CarrySlotKind::WornOnBodyOrHead,
                default_container: None,
                fixed_quantity_one: true,
                exo_load_offset_kg: spec.exo_load_offset_kg,
                custom_item: None,
            });
        }
        for g in &self.field_gear {
            let item_key = CarryItemKey::Gear(&g.id);
            let (def_len, default_slot, _) = lookup_field_gear_carry_defaults(&g.id);
            let default_container = if default_slot.is_pack_slot() {
                pack
            } else if matches!(
                default_slot,
                CarrySlotKind::ChestRigMagOrAdminPouch
                    | CarrySlotKind::PlateCarrierMollePouch
                    | CarrySlotKind::DutyBeltPouchOrClip
                    | CarrySlotKind::BandolierOrAmmoCarrier
            ) {
                chest_or_belt
            } else {
                None
            };
            out.push(CarriedItemEntry {
                key: item_key.format_key(),
                item_key,
                category_label: "Gear",
                name: g.name.clone(),
                subtitle: if g.tool_mod != 0 {
                    format!("{} · {:+} Δ_tool", g.category, g.tool_mod)
                } else {
                    g.category.clone()
                },
                unit_mass_kg: g.mass_kg,
                length_cm: def_len,
                default_slot,
                default_container,
                fixed_quantity_one: false,
                exo_load_offset_kg: 0.0,
                custom_item: None,
            });
        }
        for c_item in &self.custom_items {
            let item_key = CarryItemKey::Custom(&c_item.id);
            out.push(CarriedItemEntry {
                key: item_key.format_key(),
                item_key,
                category_label: "Custom",
                name: c_item.name.clone(),
                subtitle: if c_item.notes.is_empty() {
                    "Custom Carried Item".to_string()
                } else {
                    c_item.notes.clone()
                },
                unit_mass_kg: c_item.unit_mass_kg,
                length_cm: c_item.length_cm,
                default_slot: CarrySlotKind::CargoPantPocket,
                default_container: None,
                fixed_quantity_one: false,
                exo_load_offset_kg: 0.0,
                custom_item: Some(c_item),
            });
        }
        out
    }

    /// Inserts `item` with a deduplicated `id` (if needed) and initializes its [`CarryPlacementState`].
    pub fn push_custom_item(&mut self, mut item: CustomCarriedItem, slot: CarrySlotKind) -> String {
        let base_id = item.id.clone();
        let mut suffix = 2usize;
        while self.custom_items.iter().any(|c| c.id == item.id) {
            item.id = format!("{base_id}-{suffix}");
            suffix += 1;
        }
        let key = CarryItemKey::Custom(&item.id).format_key();
        let id = item.id.clone();
        self.custom_items.push(item);
        self.carry_placements
            .insert(key, CarryPlacementState::new(slot, None));
        id
    }

    /// Assigns sensible default [`CarryPlacementState`] entries for any equipped firearm, melee weapon,
    /// armor piece, field gear item, or custom item that does not yet have an explicit placement.
    pub fn ensure_default_carry_placements(&mut self) {
        let defaults: Vec<(String, CarrySlotKind, Option<LoadBearingRigId>)> = self
            .iter_carried_items()
            .into_iter()
            .map(|e| (e.key, e.default_slot, e.default_container))
            .collect();
        for (key, slot, container) in defaults {
            self.carry_placements
                .entry(key)
                .or_insert_with(|| CarryPlacementState::new(slot, container));
        }
    }

    /// Evaluates complete multi-container loadout weights, per-zone breakdown, overt/concealment
    /// signature, and quick-release pack-drop encumbrance relief via `satya_engine::evaluate_loadout_summary`.
    #[must_use]
    pub fn compute_loadout_summary(&self) -> LoadoutCarrySummary {
        let mut items = Vec::new();
        let mut exo_offset_kg = 0.0;

        for entry in self.iter_carried_items() {
            if matches!(entry.item_key, CarryItemKey::Melee(_)) && entry.unit_mass_kg <= 0.0 {
                continue;
            }
            let p = self.carry_placements.get(&entry.key);
            let slot = p.map(|x| x.slot).unwrap_or(entry.default_slot);
            let is_armor = matches!(entry.item_key, CarryItemKey::Armor(_));
            let is_worn_armor = is_armor && slot == CarrySlotKind::WornOnBodyOrHead;
            if is_worn_armor {
                exo_offset_kg += entry.exo_load_offset_kg;
            }
            items.push(LoadoutItemInput {
                unit_mass_kg: entry.unit_mass_kg,
                quantity: if entry.fixed_quantity_one {
                    1
                } else {
                    p.map_or(1, |x| x.quantity.max(1))
                },
                length_cm: entry.length_cm,
                slot,
                container: p.and_then(|x| x.container),
                counts_as_worn_armor: is_worn_armor,
            });
        }

        evaluate_loadout_summary(
            self.characteristics.mas_kg,
            self.characteristics.for_stat,
            &self.load_bearing_rigs,
            &items,
            exo_offset_kg,
        )
    }

    /// Computes localized `(Tempo, Control, Force)` ceiling penalties from all 13 anatomical hit zones.
    #[must_use]
    pub fn compute_anatomical_wound_cap_penalties(&self) -> Triad<i32> {
        let mut pen = Triad::ZERO;
        for z in &self.hit_zones {
            let cap_pen = z.effective_cap_penalty();
            if cap_pen > 0 {
                let spec = z.location.spec();
                if spec.slashes_tempo_cap {
                    pen.tempo = (pen.tempo + cap_pen).min(20);
                }
                if spec.slashes_control_cap {
                    pen.control = (pen.control + cap_pen).min(20);
                }
                if spec.slashes_force_cap {
                    pen.force = (pen.force + cap_pen).min(20);
                }
            }
        }
        pen
    }

    /// Collects all active non-zero [`HemorrhageGrade`] bleeds across the 13 anatomical hit zones.
    #[must_use]
    pub fn active_bleeds(&self) -> Vec<HemorrhageGrade> {
        self.hit_zones
            .iter()
            .filter_map(|z| (z.bleed_grade != HemorrhageGrade::Grade0None).then_some(z.bleed_grade))
            .collect()
    }

    /// Computes systemic wound shock contributed by anatomical wounds and blood loss, combined with `self.wound_shock_index`.
    #[must_use]
    pub fn effective_wound_shock_index(&self) -> i32 {
        let wsr = self
            .characteristics
            .compute_derived(0)
            .wsr_wound_shock_resistance;
        let zone_shock: i32 = self
            .hit_zones
            .iter()
            .filter(|z| z.wound_tier > 0)
            .map(|z| StructuralWoundTier::from_tier_number(z.wound_tier).wound_shock_added(wsr))
            .sum();
        let blood_eval =
            evaluate_blood_loss_progression(self.blood_units_lost, &self.active_bleeds(), 0);
        (self.wound_shock_index.max(zone_shock) + blood_eval.added_wound_shock_index).clamp(0, 5)
    }

    /// Computes effective Fatigue Level (`0..=5`) combining `self.fatigue_level` and hypovolemic blood loss fatigue.
    #[must_use]
    pub fn effective_fatigue_level(&self) -> i32 {
        let blood_eval =
            evaluate_blood_loss_progression(self.blood_units_lost, &self.active_bleeds(), 0);
        (self.fatigue_level + blood_eval.added_fatigue_level).clamp(0, 5)
    }

    /// Computes total carried items and powered exoskeleton offset via [`Self::compute_loadout_summary`].
    #[must_use]
    pub fn compute_encumbrance(&self) -> satya_engine::EncumbranceEvaluation {
        self.compute_loadout_summary().encumbrance
    }

    /// Computes aggregated [`ConditionImpact`] from active physiological status conditions, mental trauma, and encumbrance.
    #[must_use]
    pub fn compute_combined_condition_impact(&self) -> ConditionImpact {
        let phys = evaluate_physiological_status_conditions(&self.active_status_conditions)
            .to_condition_impact();
        let mut combined = phys.combine(self.compute_encumbrance().to_condition_impact());
        if let Some(mt) = self.mental_trauma {
            combined = combined.combine(
                evaluate_acute_mental_trauma(mt, false, self.characteristics.agg)
                    .to_condition_impact(),
            );
        }
        if let Some(sw) = self.social_wound {
            combined.delta_int += sw.delta_int();
        }
        if self.conviction_surge_active {
            combined.delta_int = (combined.delta_int - 6).max(-2);
            combined.tactical_pool_mod += 2;
        }
        combined
    }

    /// Computes total internal difficulty modifier $\Delta_{\text{int}}$ affecting `2d20` tasks.
    #[must_use]
    pub fn total_task_delta_int(&self) -> i32 {
        let fat_spec = evaluate_fatigue_level(self.effective_fatigue_level());
        let raw = fat_spec.delta_int
            + (2 * self.effective_wound_shock_index())
            + self.compute_combined_condition_impact().delta_int;
        if self.conviction_surge_active {
            raw.max(-2)
        } else {
            raw
        }
    }

    /// Computes the live [`TacticalPoolEnvelope`] (`P_eff / P_base`, `Tempo / Control / Force` caps) for this operator.
    #[must_use]
    pub fn compute_live_tactical_envelope(&self) -> TacticalPoolEnvelope {
        let c_dex_tac = self
            .characteristics
            .compute_controller(CharacteristicCode::DEX, Some(CharacteristicCode::TAC));
        compute_tactical_pool(&TacticalPoolParams {
            chars: self.characteristics.clone(),
            skill_c: c_dex_tac,
            skill_n: 3,
            is_ranged: true,
            fatigue_level: self.effective_fatigue_level(),
            wound_shock_index: self.effective_wound_shock_index(),
            wound_cap_penalties: self.compute_anatomical_wound_cap_penalties(),
            condition: self.compute_combined_condition_impact(),
            morale_state: self.morale_state,
        })
    }

    /// Formats the status pill text for `#char-sheet-status-pill`.
    #[must_use]
    pub fn format_status_pill_text(&self) -> String {
        if self.is_unselected() {
            return "No Character Selected".to_string();
        }
        if !self.is_session_bound() {
            return format!("{} · Not Bound to Session", self.character_name);
        }
        let derived = self.characteristics.compute_derived(0);
        let env = self.compute_live_tactical_envelope();
        let (fat, shock) = (
            self.effective_fatigue_level(),
            self.effective_wound_shock_index(),
        );
        let state_tag = if env.caps == Triad::ZERO {
            "INCAPACITATED"
        } else if shock >= 2 || fat >= 3 {
            "IMPAIRED"
        } else {
            "Combat Ready"
        };
        format!(
            "{} (Age {}) · {} · OODA {} · D_cog {} · Pool {}/{} · Fatigue {} · Shock {} · Δ_int {:+}",
            self.character_name,
            self.age_years,
            state_tag,
            derived.ooda_initiative,
            derived.d_cog_quick_thinking,
            env.p_eff,
            env.p_base,
            fat,
            shock,
            self.total_task_delta_int()
        )
    }

    /// Applies a pure anatomical hit-zone mutation (`"wound_tier"`, `"bone_status"`, `"bleed_grade"`,
    /// `"stabilize_bleeds"`, or `"clear_all"`).
    pub fn apply_zone_mutation(&mut self, zone_idx: usize, field: &str, value: &str) {
        let f = field.trim().to_ascii_lowercase();
        let v = value.trim();
        if f == "clear_all" {
            self.hit_zones = HitLocationId::ALL.map(AnatomicalZoneState::new_healthy);
            self.wound_shock_index = 0;
            self.blood_units_lost = 0.0;
            return;
        }
        if f == "stabilize_bleeds" {
            for z in &mut self.hit_zones {
                z.bleed_grade = HemorrhageGrade::Grade0None;
            }
            return;
        }
        let Some(zone) = self.hit_zones.get_mut(zone_idx) else {
            return;
        };
        self.selected_hit_zone = zone_idx;
        match f.as_str() {
            "wound_tier" => zone.wound_tier = v.parse::<u8>().unwrap_or(0).min(5),
            "bone_status" => zone.bone_status = BoneFractureStatus::from_code(v),
            "bleed_grade" => {
                zone.bleed_grade =
                    HemorrhageGrade::from_grade_number(v.parse::<i32>().unwrap_or(0));
            }
            _ => {}
        }
    }

    /// Applies a pure physiological, fatigue, blood-loss, morale, or psyche mutation onto `self`.
    pub fn apply_status_mutation(&mut self, field: &str, value: &str) {
        let f = field.trim().to_ascii_lowercase();
        let v = value.trim();
        let derived = self.characteristics.compute_derived(0);
        match f.as_str() {
            "fatigue_delta" => {
                self.fatigue_level =
                    (self.fatigue_level + v.parse::<i32>().unwrap_or(0)).clamp(0, 5);
            }
            "exertion_delta" => {
                let d = v.parse::<i32>().unwrap_or(0);
                if d <= -99 {
                    self.exertion_marks = 0;
                } else if d > 0 {
                    let prog = accumulate_exertion_marks(
                        self.exertion_marks,
                        d,
                        self.fatigue_level,
                        derived.ft_fatigue_threshold,
                    );
                    self.exertion_marks = prog.remaining_exertion_marks;
                    self.fatigue_level = prog.new_fatigue_level.clamp(0, 5);
                } else {
                    self.exertion_marks = (self.exertion_marks + d).max(0);
                }
            }
            "wound_shock_delta" => {
                self.wound_shock_index =
                    (self.wound_shock_index + v.parse::<i32>().unwrap_or(0)).clamp(0, 5);
            }
            "blood_loss_delta" => {
                self.blood_units_lost =
                    (self.blood_units_lost + v.parse::<f64>().unwrap_or(0.0)).clamp(0.0, 10.0);
            }
            "advance_bleed_ticks" => {
                let ticks = v.parse::<i32>().unwrap_or(20).max(1);
                let out = evaluate_blood_loss_progression(
                    self.blood_units_lost,
                    &self.active_bleeds(),
                    ticks,
                );
                self.blood_units_lost = out.total_units_lost;
            }
            "morale_state" => {
                if let Some(m) = MoraleState::from_code_str(v) {
                    self.morale_state = m;
                }
            }
            "mental_trauma" => {
                self.mental_trauma = AcuteMentalTraumaTier::from_code_str(v);
            }
            "social_wound" => {
                self.social_wound = SocialWoundKind::from_code_str(v);
            }
            "composure_delta" => {
                self.social_composure_lost = (self.social_composure_lost
                    + v.parse::<i32>().unwrap_or(0))
                .clamp(0, derived.cmp_social_composure_threshold);
            }
            "drift_delta" => {
                self.psyche_drift_marks =
                    (self.psyche_drift_marks + v.parse::<i32>().unwrap_or(0)).clamp(0, 10);
            }
            "toggle_surge" => self.conviction_surge_active = !self.conviction_surge_active,
            "toggle_condition" => {
                if let Some(cond) = PhysiologicalStatusCondition::from_code_str(v) {
                    if let Some(pos) = self
                        .active_status_conditions
                        .iter()
                        .position(|&c| c == cond)
                    {
                        self.active_status_conditions.remove(pos);
                    } else {
                        self.active_status_conditions.push(cond);
                    }
                }
            }
            _ => {}
        }
    }

    /// Applies a pure equipment loadout mutation (`"set_range"`, `"add_ranged"`, `"remove_ranged"`,
    /// `"add_melee"`, `"remove_melee"`, `"add_armor"`, `"remove_armor"`, `"add_gear"`, `"remove_gear"`,
    /// `"add_rig"`, `"remove_rig"`, `"remove_custom"`).
    pub fn apply_equipment_mutation(&mut self, action: &str, item_id: &str) {
        let act = action.trim().to_ascii_lowercase();
        let id = item_id.trim();
        match act.as_str() {
            "set_range" => {
                self.ballistic_range_m = id.parse::<f64>().unwrap_or(25.0).clamp(5.0, 1000.0);
            }
            "add_ranged" => {
                if lookup_firearm_preset(id).is_some()
                    && !self.equipped_ranged_ids.iter().any(|x| x == id)
                {
                    self.equipped_ranged_ids.push(id.to_string());
                    self.ensure_default_carry_placements();
                }
            }
            "remove_ranged" => {
                self.equipped_ranged_ids.retain(|x| x != id);
                self.firearm_mods.remove(id);
                if self.expanded_firearm_mod_id.as_deref() == Some(id) {
                    self.expanded_firearm_mod_id = None;
                }
                self.carry_placements
                    .remove(&CarryItemKey::Ranged(id).format_key());
            }
            "add_melee" => {
                if let Ok(idx) = id.parse::<usize>()
                    && let Some(&mw) = MeleeWeaponId::ALL.get(idx)
                    && !self.equipped_melee.contains(&mw)
                {
                    self.equipped_melee.push(mw);
                    self.ensure_default_carry_placements();
                }
            }
            "remove_melee" => {
                if let Ok(idx) = id.parse::<usize>()
                    && let Some(&mw) = MeleeWeaponId::ALL.get(idx)
                {
                    self.equipped_melee.retain(|&x| x != mw);
                    self.carry_placements
                        .remove(&CarryItemKey::Melee(mw).format_key());
                }
            }
            "add_armor" => {
                if let Ok(idx) = id.parse::<usize>()
                    && let Some(&ar) = ArmorProfileId::ALL.get(idx)
                    && !self.equipped_armor.contains(&ar)
                {
                    self.equipped_armor.push(ar);
                    self.ensure_default_carry_placements();
                }
            }
            "remove_armor" => {
                if let Ok(idx) = id.parse::<usize>()
                    && let Some(&ar) = ArmorProfileId::ALL.get(idx)
                {
                    self.equipped_armor.retain(|&x| x != ar);
                    self.carry_placements
                        .remove(&CarryItemKey::Armor(ar).format_key());
                }
            }
            "add_gear" => {
                if !self.field_gear.iter().any(|g| g.id == id)
                    && let Some(item) = lookup_field_gear_preset(id)
                {
                    self.field_gear.push(item);
                    self.ensure_default_carry_placements();
                }
            }
            "remove_gear" => {
                self.field_gear.retain(|g| g.id != id);
                self.carry_placements
                    .remove(&CarryItemKey::Gear(id).format_key());
            }
            "add_rig" => {
                if let Some(rig) = LoadBearingRigId::from_code_str(id)
                    && !self.load_bearing_rigs.contains(&rig)
                {
                    self.load_bearing_rigs.push(rig);
                }
            }
            "remove_rig" => {
                if let Some(rig) = LoadBearingRigId::from_code_str(id) {
                    self.load_bearing_rigs.retain(|&r| r != rig);
                    for p in self.carry_placements.values_mut() {
                        if p.container == Some(rig) {
                            p.container = None;
                        }
                    }
                    let removed_key = format!("pack:{}", rig.code());
                    if self.selected_equip_zone.as_deref() == Some(removed_key.as_str()) {
                        self.selected_equip_zone = None;
                        self.equip_zone_filter_tables = false;
                    }
                }
            }
            "remove_custom" => {
                self.custom_items.retain(|c| c.id != id);
                self.carry_placements
                    .remove(&CarryItemKey::Custom(id).format_key());
            }
            _ => {}
        }
    }

    /// Updates the carry location slot, container rig/pack, or quantity of a carried item key.
    pub fn apply_carry_mutation(&mut self, item_key: &str, field: &str, value: &str) {
        let key = item_key.trim();
        let f = field.trim().to_ascii_lowercase();
        let v = value.trim();
        self.ensure_default_carry_placements();
        let Some(p) = self.carry_placements.get_mut(key) else {
            return;
        };
        match f.as_str() {
            "slot" => {
                if let Some(slot) = CarrySlotKind::from_code_str(v) {
                    p.slot = slot;
                    if !slot.is_pack_slot()
                        && p.container.is_some_and(|r| {
                            r.spec().category == LoadBearingCategory::BackpackOrBag
                        })
                    {
                        p.container = None;
                    }
                }
            }
            "container" => {
                if v.is_empty() || v.eq_ignore_ascii_case("NONE") {
                    p.container = None;
                } else if let Some(rig) = LoadBearingRigId::from_code_str(v) {
                    p.container = Some(rig);
                    if rig.spec().category == LoadBearingCategory::BackpackOrBag
                        && !p.slot.is_pack_slot()
                    {
                        p.slot = CarrySlotKind::PackMainCompartment;
                    }
                }
            }
            "qty_delta" => {
                let d = v.parse::<i32>().unwrap_or(0);
                let next = (p.quantity as i32 + d).clamp(1, 99) as u32;
                p.quantity = next;
            }
            _ => {}
        }
    }

    /// Adds a custom user-defined item (with mass in kg, carry slot, optional container, and notes) to the loadout.
    pub fn add_custom_item(
        &mut self,
        name: &str,
        mass_kg: f64,
        slot_code: &str,
        container_code: &str,
        notes: &str,
    ) {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return;
        }
        let base_slug = slugify_identifier(trimmed, "item");
        let mut unique_id = base_slug.clone();
        let mut suffix = 2usize;
        while self.custom_items.iter().any(|c| c.id == unique_id) {
            unique_id = format!("{base_slug}-{suffix}");
            suffix += 1;
        }
        let slot =
            CarrySlotKind::from_code_str(slot_code).unwrap_or(CarrySlotKind::CargoPantPocket);
        let container = if container_code.trim().is_empty() {
            None
        } else {
            LoadBearingRigId::from_code_str(container_code)
        };
        let key = format!("custom:{unique_id}");
        self.custom_items.push(CustomCarriedItem {
            id: unique_id,
            name: trimmed.to_string(),
            category: "Custom".to_string(),
            unit_mass_kg: mass_kg.clamp(0.0, 200.0),
            length_cm: 16.0,
            notes: notes.trim().to_string(),
        });
        self.carry_placements
            .insert(key, CarryPlacementState::new(slot, container));
    }

    /// Evaluates an equipped firearm preset together with any user-configured modifications at `distance_m`.
    #[must_use]
    pub fn evaluate_equipped_firearm(
        &self,
        ranged_id: &str,
        distance_m: f64,
    ) -> Option<ModifiedFirearmEvaluation> {
        let base = lookup_firearm_preset(ranged_id)?;
        let mods = self.firearm_mods.get(ranged_id).cloned().unwrap_or_default();
        Some(evaluate_modified_firearm_preset(base, &mods, distance_m))
    }

    /// Toggles the inline firearm modification drawer for `ranged_id` in Section 4B.
    pub fn toggle_firearm_mods_panel(&mut self, ranged_id: &str) {
        let trimmed = ranged_id.trim();
        if trimmed.is_empty() || self.expanded_firearm_mod_id.as_deref() == Some(trimmed) {
            self.expanded_firearm_mod_id = None;
        } else {
            self.expanded_firearm_mod_id = Some(trimmed.to_string());
        }
    }

    /// Updates muzzle device, cartridge load, or rail accessories for an equipped firearm.
    pub fn apply_firearm_mod_mutation(&mut self, ranged_id: &str, action: &str, value: &str) {
        let id = ranged_id.trim();
        let Some(base) = lookup_firearm_preset(id) else {
            return;
        };
        let act = action.trim().to_ascii_lowercase();
        let val = value.trim();
        if act == "reset" {
            self.firearm_mods.remove(id);
            return;
        }

        let entry = self.firearm_mods.entry(id.to_string()).or_default();
        match act.as_str() {
            "muzzle" => {
                entry.muzzle_device = if val.eq_ignore_ascii_case("STOCK") || val.is_empty() {
                    None
                } else {
                    MuzzleDeviceType::from_code_str(val)
                };
            }
            "ammo_load" => {
                entry.ammo_load = if val.eq_ignore_ascii_case("STOCK") || val.is_empty() {
                    None
                } else {
                    BulletConstructionKind::from_code_str(val)
                };
            }
            "toggle_accessory" => {
                if let Some(acc) = WeaponAccessoryId::from_code_str(val) {
                    if let Some(pos) = entry.accessories.iter().position(|&x| x == acc) {
                        entry.accessories.remove(pos);
                    } else {
                        let platform = platform_size_for_firearm_category(base.category());
                        let rail = platform.defaults().default_rail_system;
                        let slot = acc.spec().slot;
                        let limit = rail.effective_slot_limits(platform)[slot as usize];
                        if limit == 1 {
                            entry.accessories.retain(|x| x.spec().slot != slot);
                        }
                        entry.accessories.push(acc);
                    }
                }
            }
            _ => {}
        }
        if entry.is_empty() {
            self.firearm_mods.remove(id);
        }
    }

    /// Updates the structured ammunition builder controls (`caliber`, `container`, `bullet`, `qty`).
    pub fn update_ammo_picker(&mut self, field: &str, value: &str) {
        let f = field.trim().to_ascii_lowercase();
        let v = value.trim();
        match f.as_str() {
            "caliber" => {
                if let Some(cal) = AmmoCaliberId::from_code_str(v) {
                    self.ammo_picker_caliber = cal;
                    let compat = compatible_ammo_containers_for_caliber(cal);
                    if !compat.contains(&self.ammo_picker_container)
                        && let Some(&first) = compat.first()
                    {
                        self.ammo_picker_container = first;
                    }
                }
            }
            "container" => {
                if let Some(cont) = AmmoContainerKind::from_code_str(v) {
                    let compat = compatible_ammo_containers_for_caliber(self.ammo_picker_caliber);
                    if compat.contains(&cont) {
                        self.ammo_picker_container = cont;
                    }
                }
            }
            "bullet" => {
                if let Some(bul) = BulletConstructionKind::from_code_str(v) {
                    self.ammo_picker_bullet = bul;
                }
            }
            "qty" => {
                self.ammo_picker_qty = v.parse::<u32>().unwrap_or(1).clamp(1, 20);
            }
            _ => {}
        }
    }

    /// Adds or increments a structured ammunition pack (`ammo:<caliber>:<container>:<bullet>`) in carried gear.
    pub fn add_structured_ammo_pack(&mut self, ammo_id: StructuredAmmoId, qty: u32) {
        let add_qty = qty.clamp(1, 99);
        let id_str = ammo_id.format_id();
        let key = CarryItemKey::Gear(&id_str).format_key();
        if self.field_gear.iter().any(|g| g.id == id_str) {
            self.ensure_default_carry_placements();
            if let Some(p) = self.carry_placements.get_mut(&key) {
                p.quantity = p.quantity.saturating_add(add_qty).clamp(1, 99);
            }
        } else if let Some(item) = lookup_field_gear_preset(&id_str) {
            self.field_gear.push(item);
            self.ensure_default_carry_placements();
            if let Some(p) = self.carry_placements.get_mut(&key) {
                p.quantity = add_qty;
            }
        }
    }

    /// Quick-adds 1 matching magazine / speedloader / shell card for an equipped firearm.
    pub fn quick_add_ammo_for_firearm(&mut self, ranged_id: &str) {
        let Some(spec) = lookup_firearm_preset(ranged_id) else {
            return;
        };
        let caliber = spec.ammo.caliber_id;
        let preferred_cont = default_ammo_container_for_firearm_category(spec.category());
        let compat = compatible_ammo_containers_for_caliber(caliber);
        let container = if compat.contains(&preferred_cont) {
            preferred_cont
        } else {
            compat.first().copied().unwrap_or(preferred_cont)
        };
        let bullet = self
            .firearm_mods
            .get(ranged_id)
            .and_then(|m| m.ammo_load)
            .unwrap_or_else(|| default_bullet_kind_for_ammo_profile(&spec.ammo));
        self.ammo_picker_caliber = caliber;
        self.ammo_picker_container = container;
        self.ammo_picker_bullet = bullet;
        self.add_structured_ammo_pack(
            StructuredAmmoId {
                caliber,
                container,
                bullet,
            },
            1,
        );
    }
}

/// Formats `<option>` elements for `#char-sheet-preset-select` from `saved_vault_list` only.
#[must_use]
pub fn format_character_vault_dropdown_options_html(sheet: &CharacterSheetState) -> String {
    let has_active_vault_match = !sheet.is_unselected()
        && sheet
            .saved_vault_list
            .iter()
            .any(|c| c.character_id == sheet.character_id);
    let default_sel = if has_active_vault_match {
        ""
    } else {
        " selected"
    };
    let mut html = format!(r#"<option value=""{default_sel}>Choose Character</option>"#);
    for c in &sheet.saved_vault_list {
        let sel = if has_active_vault_match && c.character_id == sheet.character_id {
            " selected"
        } else {
            ""
        };
        html.push_str(&format!(
            r#"<option value="{id}"{sel}>{name} ({role})</option>"#,
            id = escape_html(&c.character_id),
            name = escape_html(&c.character_name),
            role = escape_html(&c.callsign_or_role),
        ));
    }
    html
}

/// Synchronizes `#char-sheet-status-pill`, `#char-sheet-preset-select`, and
/// `#btn-char-sheet-vault-toggle` from thread-local state without rebuilding the stage HTML.
pub fn sync_character_sheet_toolbar_dom() {
    let (pill_text, is_bound, vault_open, dropdown_opts, selected_id) = with_state(|st| {
        let sheet = &st.character_sheet;
        let selected_id = if !sheet.is_unselected()
            && sheet
                .saved_vault_list
                .iter()
                .any(|c| c.character_id == sheet.character_id)
        {
            sheet.character_id.clone()
        } else {
            String::new()
        };
        (
            sheet.format_status_pill_text(),
            sheet.is_session_bound(),
            sheet.vault_panel_open,
            format_character_vault_dropdown_options_html(sheet),
            selected_id,
        )
    });
    set_text("char-sheet-status-pill", &pill_text);
    set_class(
        "char-sheet-status-pill",
        if is_bound {
            "pill pill-active"
        } else {
            "pill pill-muted"
        },
    );
    set_html("char-sheet-preset-select", &dropdown_opts);
    set_select_value("char-sheet-preset-select", &selected_id);
    let (vault_btn_text, vault_btn_cls) = if !is_bound {
        ("Character Vault", "btn btn-sm btn-accent")
    } else if vault_open {
        ("Hide Character Vault", "btn btn-sm btn-accent")
    } else {
        ("Character Vault", "btn btn-sm btn-secondary")
    };
    set_text("btn-char-sheet-vault-toggle", vault_btn_text);
    set_class("btn-char-sheet-vault-toggle", vault_btn_cls);
}

/// Re-renders `#char-sheet-stage-container` and the Character Sheet toolbar from thread-local state.
pub fn render_character_sheet() {
    EQUIP_HOVER_CACHE.with(|c| *c.borrow_mut() = None);
    let notes_dom = input_value("char-sheet-notes-textarea");
    with_state_mut(|st| {
        if get_element("char-sheet-notes-textarea").is_some() {
            st.character_sheet.notes = notes_dom;
        }
    });
    let html = with_state(|st| format_character_sheet_html(&st.character_sheet));
    sync_character_sheet_toolbar_dom();
    if let Some(el) = get_element("char-sheet-stage-container") {
        el.set_inner_html(&html);
    }
}

/// Synchronizes the Character Creation Wizard (`st.wizard`) into `st.character_sheet`.
pub fn apply_wizard_to_character_sheet(st: &mut crate::wasm_client::state::SatyaWasmState) {
    st.wizard.sync_lifepath_skills();
    let baseline = compute_lifepath_baseline_from_config(
        &st.wizard.lifepath,
        &st.wizard.characteristics,
        &st.wizard.aptitudes,
    );
    let sheet = &mut st.character_sheet;
    let slug = slugify_identifier(&st.wizard.character_name, "custom-wizard");
    sheet.character_id = format!("char-{slug}");
    sheet.preset_id = "custom_wizard".to_string();
    sheet.character_name = st.wizard.character_name.clone();
    let arch = st
        .wizard
        .lifepath
        .faction_archetype
        .as_deref()
        .and_then(satya_campaign::FactionArchetypeId::from_code_str);
    sheet.faction_id = arch.map(|a| a.faction().as_str().to_string());
    sheet.faction_archetype = arch
        .map(|a| a.as_str().to_string())
        .or_else(|| st.wizard.lifepath.faction_archetype.clone());
    sheet.callsign_or_role = match arch {
        Some(arch) => format!("{} ({})", arch.label(), baseline.origin.label),
        None => format!("Custom Lifepath Operator ({})", baseline.origin.label),
    };
    sheet.age_years = baseline.age_years;
    sheet.origin_label = baseline.origin.label.to_string();
    sheet.campaign_sqm = baseline.campaign_sqm;
    sheet.institutional_status = baseline.socioeconomic.institutional_status;
    sheet.street_cred = baseline.socioeconomic.street_cred;
    sheet.debt_tier = baseline.socioeconomic.debt_tier;
    sheet.operational_heat = baseline.operational_heat;
    sheet.granted_access_tags = baseline.granted_access_tags.clone();
    sheet.stage_history = baseline.stage_history.clone();
    sheet.lifepath_config_json = serde_json::to_string(&st.wizard.lifepath).ok();
    sheet.characteristics = st.wizard.characteristics.clone();
    sheet.aptitudes = st.wizard.aptitudes.clone();
    sheet.skills = st.wizard.skills.clone();
    let rec = sheet.to_character_sheet_record("local-operator");
    sheet.verification_status = rec.verification_status;
    sheet.audit_violations = rec.audit_violations;
    sheet.bound_session_id = None;
    sheet.vault_panel_open = false;
    sheet.vault_feedback = format!(
        "Synced '{}' from Character Wizard. Bind to the active session (or Save to Vault) to display the full sheet.",
        sheet.character_name
    );
}

/// Switches the visible section filter (`"ALL"`, `"STATS"`, `"SKILLS"`, `"EQUIPMENT"`, `"STATUS"`, `"NOTES"`) on the Character Sheet.
#[wasm_bindgen]
pub fn satya_char_sheet_set_section(section: String) {
    with_state_mut(|st| {
        st.character_sheet.section_filter = section.trim().to_ascii_uppercase();
    });
    render_character_sheet();
}

/// Updates the Skill Table tree filter (`"ALL"` or `"TREE_1"`..`"TREE_8"`) and trained-only toggle on the Character Sheet.
#[wasm_bindgen]
pub fn satya_char_sheet_set_skill_filter(tree_code: String, trained_only: bool) {
    with_state_mut(|st| {
        st.character_sheet.skill_tree_filter = tree_code.trim().to_ascii_uppercase();
        st.character_sheet.skills_trained_only = trained_only;
    });
    render_character_sheet();
}

/// Toggles whether the Universal Innate Talents table shows only talents with `N != 1` on the Character Sheet.
#[wasm_bindgen]
pub fn satya_char_sheet_set_talents_non_one_only(non_one_only: bool) {
    with_state_mut(|st| {
        st.character_sheet.talents_non_one_only = non_one_only;
    });
    render_character_sheet();
}

/// Selects one of the 13 anatomical hit zones (`0..13`) on the Human-Shaped Hit Location SVG or table.
#[wasm_bindgen]
pub fn satya_char_sheet_select_zone(zone_idx: usize) {
    with_state_mut(|st| {
        if zone_idx < 13 {
            st.character_sheet.selected_hit_zone = zone_idx;
        }
    });
    render_character_sheet();
}

/// Rolls `1d20` on the Master Anatomical Hit Location Table (`HIT_LOCATION_TABLE`) and selects that zone on the human diagram.
#[wasm_bindgen]
pub fn satya_char_sheet_roll_hit_location() {
    let roll = roll_browser_die_i32(20);
    let spec = resolve_hit_location_d20(roll);
    with_state_mut(|st| {
        st.character_sheet.last_hit_location_roll_d20 = Some(roll);
        st.character_sheet.selected_hit_zone = spec.id as usize;
    });
    render_character_sheet();
    append_system_notice(&format!(
        "Rolled 1d20 Hit Location = {} -> {} (Called Shot +{} Δ_ext): {}",
        roll, spec.name, spec.called_shot_delta_ext, spec.mechanical_notes
    ));
}

/// Updates the physical trauma state (`"wound_tier"`, `"bone_status"`, `"bleed_grade"`, `"stabilize_bleeds"`, `"clear_all"`) of an anatomical hit zone.
#[wasm_bindgen]
pub fn satya_char_sheet_update_zone(zone_idx: usize, field: String, value: String) {
    with_state_mut(|st| {
        st.character_sheet
            .apply_zone_mutation(zone_idx, &field, &value);
    });
    render_character_sheet();
    crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
    crate::wasm_client::character_sheet_vault::schedule_session_character_autosave();
}

/// Adjusts or sets Damage, Fatigue, Exertion, Blood Loss, Morale, or Psyche status fields on the Character Sheet.
#[wasm_bindgen]
pub fn satya_char_sheet_update_status(field: String, value: String) {
    if field.trim().eq_ignore_ascii_case("sync_to_roller") {
        crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
        return;
    }
    with_state_mut(|st| {
        st.character_sheet.apply_status_mutation(&field, &value);
    });
    render_character_sheet();
    crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
    crate::wasm_client::character_sheet_vault::schedule_session_character_autosave();
}

/// Modifies equipped Ranged Firearms, Melee Weapons, Armor Profiles, Load-Bearing Rigs, Field Gear, or Ballistic Range on the Character Sheet.
#[wasm_bindgen]
pub fn satya_char_sheet_modify_equipment(action: String, item_id: String) {
    let act = action.trim().to_ascii_lowercase();
    let resolved_id = if item_id.trim().is_empty() {
        match act.as_str() {
            "add_ranged" => select_value("char-add-ranged-select"),
            "add_melee" => select_value("char-add-melee-select"),
            "add_armor" => select_value("char-add-armor-select"),
            "add_gear" => select_value("char-add-gear-select"),
            "add_rig" => select_value("char-add-rig-select"),
            _ => String::new(),
        }
    } else {
        item_id.trim().to_string()
    };
    with_state_mut(|st| {
        st.character_sheet
            .apply_equipment_mutation(&act, &resolved_id);
    });
    render_character_sheet();
    crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
    crate::wasm_client::character_sheet_vault::schedule_session_character_autosave();
}

/// Shows or updates the floating equipment pop-up hover card (`#char-equip-hover-card`) for a body zone or container.
#[wasm_bindgen]
pub fn satya_char_sheet_hover_equip_zone(zone_key: String, client_x: f64, client_y: f64) {
    let cached = EQUIP_HOVER_CACHE.with(|c| {
        c.borrow()
            .as_ref()
            .filter(|(k, _, _)| k == &zone_key)
            .map(|(_, html, est_h)| (!html.is_empty(), *est_h))
    });
    if let Some((has_tip, est_h)) = cached {
        if has_tip {
            reposition_floating_tooltip_dom(
                "char-equip-hover-card",
                "char-equip-diagram-wrap",
                client_x,
                client_y,
                TooltipClampSpec {
                    offset_x_px: 14.0,
                    offset_y_px: 14.0,
                    est_width_px: 316.0,
                    est_height_px: est_h,
                    margin_px: 8.0,
                },
            );
        }
        return;
    }

    let tip =
        with_state(|st| format_equipment_zone_hover_card_html(&st.character_sheet, &zone_key));
    if let Some((html, est_h)) = tip {
        EQUIP_HOVER_CACHE.with(|c| *c.borrow_mut() = Some((zone_key, html.clone(), est_h)));
        sync_floating_tooltip_dom(
            "char-equip-hover-card",
            "char-equip-diagram-wrap",
            true,
            client_x,
            client_y,
            &html,
            TooltipClampSpec {
                offset_x_px: 14.0,
                offset_y_px: 14.0,
                est_width_px: 316.0,
                est_height_px: est_h,
                margin_px: 8.0,
            },
        );
    } else {
        EQUIP_HOVER_CACHE.with(|c| *c.borrow_mut() = Some((zone_key, String::new(), 0.0)));
        sync_floating_tooltip_dom(
            "char-equip-hover-card",
            "char-equip-diagram-wrap",
            false,
            0.0,
            0.0,
            "",
            TooltipClampSpec::default(),
        );
    }
}

/// Hides the floating equipment pop-up hover card (`#char-equip-hover-card`).
#[wasm_bindgen]
pub fn satya_char_sheet_clear_equip_hover() {
    EQUIP_HOVER_CACHE.with(|c| *c.borrow_mut() = None);
    sync_floating_tooltip_dom(
        "char-equip-hover-card",
        "char-equip-diagram-wrap",
        false,
        0.0,
        0.0,
        "",
        TooltipClampSpec::default(),
    );
}

/// Pins or clears a carry location / container on the Equipment Carry Figure and highlights matching rows.
#[wasm_bindgen]
pub fn satya_char_sheet_select_equip_zone(zone_key: String) {
    let trimmed = zone_key.trim();
    with_state_mut(|st| {
        if trimmed.is_empty() || st.character_sheet.selected_equip_zone.as_deref() == Some(trimmed)
        {
            st.character_sheet.selected_equip_zone = None;
            st.character_sheet.equip_zone_filter_tables = false;
        } else {
            st.character_sheet.selected_equip_zone = Some(trimmed.to_string());
        }
    });
    render_character_sheet();
}

/// Toggles table filtering to only rows stored at the currently pinned equipment carry location.
#[wasm_bindgen]
pub fn satya_char_sheet_toggle_equip_zone_filter() {
    with_state_mut(|st| {
        if st.character_sheet.selected_equip_zone.is_some() {
            st.character_sheet.equip_zone_filter_tables =
                !st.character_sheet.equip_zone_filter_tables;
        } else {
            st.character_sheet.equip_zone_filter_tables = false;
        }
    });
    render_character_sheet();
}

/// Updates the carry location slot, container rig/pack, or quantity of a carried item on the Character Sheet.
#[wasm_bindgen]
pub fn satya_char_sheet_update_carry(item_key: String, field: String, value: String) {
    with_state_mut(|st| {
        st.character_sheet
            .apply_carry_mutation(&item_key, &field, &value);
    });
    render_character_sheet();
    crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
    crate::wasm_client::character_sheet_vault::schedule_session_character_autosave();
}

/// Adds a user-authored custom item from the Equipment Loadout custom item inputs onto the Character Sheet.
#[wasm_bindgen]
pub fn satya_char_sheet_add_custom_item() {
    let name = input_value("char-custom-item-name");
    let mass_kg = input_value("char-custom-item-kg")
        .trim()
        .parse::<f64>()
        .unwrap_or(0.25);
    let slot_code = select_value("char-custom-item-slot");
    let container_code = select_value("char-custom-item-container");
    let notes = input_value("char-custom-item-notes");
    with_state_mut(|st| {
        st.character_sheet
            .add_custom_item(&name, mass_kg, &slot_code, &container_code, &notes);
    });
    render_character_sheet();
    crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
    crate::wasm_client::character_sheet_vault::schedule_session_character_autosave();
}

/// Saves or updates the writable Operator Field Notes (`#char-sheet-notes-textarea`) in [`CharacterSheetState`].
#[wasm_bindgen]
pub fn satya_char_sheet_save_notes(mode: String) {
    let current = input_value("char-sheet-notes-textarea");
    with_state_mut(|st| {
        if mode == "clear" {
            st.character_sheet.notes.clear();
        } else if mode == "stamp_status" {
            let pill = st.character_sheet.format_status_pill_text();
            st.character_sheet.notes = if current.trim().is_empty() {
                format!("[Status Log] {pill}")
            } else {
                format!("{}\n[Status Log] {pill}", current.trim_end())
            };
        } else {
            st.character_sheet.notes = current;
        }
    });
    if mode == "clear" || mode == "stamp_status" {
        render_character_sheet();
    }
    if mode != "input" {
        crate::wasm_client::character_sheet_vault::schedule_session_character_autosave();
    }
}

/// Updates the assigned battlemap miniature figure preset and default tint color on the active
/// Character Sheet, triggers Vault autosave, and live-syncs any matching map token.
#[wasm_bindgen]
pub fn satya_char_sheet_update_miniature() {
    let raw_preset = select_value("char-mini-preset-select");
    let raw_color = input_value("char-mini-color-input");
    let preset_opt = {
        let trimmed = raw_preset.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_string())
    };
    let color_opt = satya_schema::tactical_map_dressing_dto::parse_hex_rgb(&raw_color)
        .map(satya_schema::tactical_map_dressing_dto::format_rgb_hex);

    with_state_mut(|st| {
        st.character_sheet.miniature_preset = preset_opt;
        st.character_sheet.miniature_color_hex = color_opt;
    });
    render_character_sheet();
    crate::wasm_client::character_sheet_vault::schedule_session_character_autosave();
    crate::wasm_client::map_token_spawner::sync_active_character_miniature_to_map();
}

/// Opens the Character Vault & Multimodal Assets tray so the user can upload a `.png`/`.webp`
/// tactical token or `.glb` 3D miniature for the active character.
#[wasm_bindgen]
pub fn satya_char_sheet_open_assets_vault() {
    let should_refresh = with_state_mut(|st| {
        if st.character_sheet.is_session_bound() {
            st.character_sheet.vault_panel_open = true;
            true
        } else {
            false
        }
    });
    render_character_sheet();
    if should_refresh {
        crate::wasm_client::character_sheet_vault::refresh_character_vault(false);
    }
}

/// Toggles the inline firearm modification drawer for `ranged_id` in Section 4B.
#[wasm_bindgen]
pub fn satya_char_sheet_toggle_firearm_mods(ranged_id: String) {
    with_state_mut(|st| {
        st.character_sheet.toggle_firearm_mods_panel(&ranged_id);
    });
    render_character_sheet();
}

/// Updates muzzle device, loaded bullet construction, or rail accessory for an equipped firearm.
#[wasm_bindgen]
pub fn satya_char_sheet_update_firearm_mod(ranged_id: String, action: String, value: String) {
    with_state_mut(|st| {
        st.character_sheet
            .apply_firearm_mod_mutation(&ranged_id, &action, &value);
    });
    render_character_sheet();
    crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
    crate::wasm_client::character_sheet_vault::schedule_session_character_autosave();
}

/// Updates the structured ammunition builder fields (`"caliber"`, `"container"`, `"bullet"`, `"qty"`).
#[wasm_bindgen]
pub fn satya_char_sheet_update_ammo_picker(field: String, value: String) {
    with_state_mut(|st| {
        st.character_sheet.update_ammo_picker(&field, &value);
    });
    render_character_sheet();
}

/// Adds the currently selected structured ammunition packs to carried equipment.
#[wasm_bindgen]
pub fn satya_char_sheet_add_structured_ammo() {
    with_state_mut(|st| {
        let ammo_id = StructuredAmmoId {
            caliber: st.character_sheet.ammo_picker_caliber,
            container: st.character_sheet.ammo_picker_container,
            bullet: st.character_sheet.ammo_picker_bullet,
        };
        let qty = st.character_sheet.ammo_picker_qty;
        st.character_sheet.add_structured_ammo_pack(ammo_id, qty);
    });
    render_character_sheet();
    crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
    crate::wasm_client::character_sheet_vault::schedule_session_character_autosave();
}

/// Quick-adds 1 matching magazine / speedloader / shell card for an equipped firearm.
#[wasm_bindgen]
pub fn satya_char_sheet_quick_add_firearm_ammo(ranged_id: String) {
    with_state_mut(|st| {
        st.character_sheet.quick_add_ammo_for_firearm(&ranged_id);
    });
    render_character_sheet();
    crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
    crate::wasm_client::character_sheet_vault::schedule_session_character_autosave();
}
