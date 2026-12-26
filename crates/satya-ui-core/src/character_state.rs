//! Pure-Rust Character Sheet, Character Creation Wizard, Lifepath Extensions, and
//! 4-Category Equipment Builder state models (`satya-ui-core`).

use std::collections::BTreeMap;

use crate::html::{escape_html, slugify_identifier};
use crate::wizard_views_stats::WIZ_DICE_ICON_SVG;
use satya_campaign::{FactionArchetypeId, FactionArchetypeSpec};
use satya_schema::{CharacterAssetKind, CharacterVerificationStatus};
pub use satya_engine::*;
use serde::Serialize;

// --- From character_sheet.rs ---
/// Canonical nominal melee weapon length (`cm`) derived from weapon mass (`kg`).
#[must_use]
pub fn default_melee_length_cm(mass_kg: f64) -> f64 {
    if mass_kg > 1.0 { 75.0 } else { 24.0 }
}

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

// --- From wizard.rs ---
/// Rolled score pool paired with a fixed-size `[Option<usize>; N]` slot assignment array.
#[derive(Debug, Clone)]
pub struct PoolAssignment<P, const N: usize> {
    pub pool: Option<P>,
    pub slots: [Option<usize>; N],
}

impl<P, const N: usize> Default for PoolAssignment<P, N> {
    fn default() -> Self {
        Self {
            pool: None,
            slots: [None; N],
        }
    }
}

impl<P, const N: usize> PoolAssignment<P, N> {
    pub fn assign_in_order(&mut self) {
        for (i, slot) in self.slots.iter_mut().enumerate() {
            *slot = Some(i);
        }
    }

    pub fn assign_randomly_with<F: FnMut(i32) -> i32>(&mut self, rng: &mut F) {
        self.assign_in_order();
        shuffle_slots_with(&mut self.slots, rng);
    }

    pub fn set_pool_in_order(&mut self, pool: P) {
        self.pool = Some(pool);
        self.assign_in_order();
    }

    pub fn set_pool_randomly_with<F: FnMut(i32) -> i32>(&mut self, pool: P, rng: &mut F) {
        self.pool = Some(pool);
        self.assign_randomly_with(rng);
    }

    pub fn clear_assignments(&mut self) {
        self.slots = [None; N];
    }

    pub fn clear_all(&mut self) {
        self.pool = None;
        self.slots = [None; N];
    }
}

/// Fisher-Yates shuffles `slots` in place using a `1..=sides` die callback.
fn shuffle_slots_with<F: FnMut(i32) -> i32>(slots: &mut [Option<usize>], rng: &mut F) {
    for i in (1..slots.len()).rev() {
        let roll = rng((i + 1) as i32);
        let j = (roll - 1).clamp(0, i as i32) as usize;
        slots.swap(i, j);
    }
}

satya_schema::define_wire_enum! {
    /// Display filter mode in Character Creation Wizard Step 5 (`Skills`).
    #[derive(Default)]
    pub enum WizardSkillViewMode {
        #[default]
        All => ("ALL", "Show All Skills (Trained, Unlockable & Locked)"),
        Trained => ("TRAINED", "Show Trained Skills Only (N >= 1)"),
        Unlockable => ("UNLOCKABLE", "Show Skills Ready to Advance (+1 Valid Now)"),
    }
}

/// Client-side state for the step-by-step Character Creation Wizard tab (`#notebook-pane-wizard`).
#[derive(Debug, Clone)]
pub struct CharacterWizardState {
    /// Active wizard step (`1` = Primary/Sensory .. `6` = Review & Apply).
    pub active_step: u8,
    pub character_name: String,
    pub roll_method: CharacteristicRollMethod,
    pub physical: PoolAssignment<CharacteristicGroupPool, 6>,
    pub height_mass_roll: Option<CorrelatedHeightMassRoll>,
    pub height_mass_manual_override: bool,
    pub mental: PoolAssignment<CharacteristicGroupPool, 6>,
    pub sensory: PoolAssignment<CharacteristicGroupPool, 6>,
    pub social: PoolAssignment<CharacteristicGroupPool, 6>,
    pub psyche: PoolAssignment<Vec<SingleCharacteristicRoll>, 9>,
    pub aptitude: PoolAssignment<AptitudePoolRoll, 9>,
    pub characteristics: CharacterCharacteristics,
    pub aptitudes: CharacterAptitudes,
    pub lifepath: LifepathBuildConfig,
    pub skills: BTreeMap<satya_schema::SkillId, usize>,
    pub skill_tree_filter: String,
    pub skill_view_mode: WizardSkillViewMode,
}

impl Default for CharacterWizardState {
    fn default() -> Self {
        let chars = CharacterCharacteristics::default();
        let apts = CharacterAptitudes::default();
        let lifepath = LifepathBuildConfig::default();
        let baseline = compute_lifepath_baseline_from_config(&lifepath, &chars, &apts);
        let mut skills = baseline.baseline_skills.clone();
        auto_allocate_career_and_elective_skills(&baseline, &lifepath, &chars, &apts, &mut skills);

        Self {
            active_step: 1,
            character_name: "New Operator".to_string(),
            roll_method: CharacteristicRollMethod::Method1DropLowestD5,
            physical: PoolAssignment::default(),
            height_mass_roll: None,
            height_mass_manual_override: false,
            mental: PoolAssignment::default(),
            sensory: PoolAssignment::default(),
            social: PoolAssignment::default(),
            psyche: PoolAssignment::default(),
            aptitude: PoolAssignment::default(),
            characteristics: chars,
            aptitudes: apts,
            lifepath,
            skills,
            skill_tree_filter: "ALL".to_string(),
            skill_view_mode: WizardSkillViewMode::All,
        }
    }
}

impl CharacterWizardState {
    /// Computes the current [`LifepathBaselineResult`] from `self.lifepath`, `self.characteristics`, and `self.aptitudes`.
    #[must_use]
    pub fn compute_lifepath_baseline(&self) -> LifepathBaselineResult {
        compute_lifepath_baseline_from_config(
            &self.lifepath,
            &self.characteristics,
            &self.aptitudes,
        )
    }

    /// Ensures `self.skills` respects the Stage 1–4 `baseline_skills` floor and clamps any skills that lost prerequisites.
    pub fn sync_lifepath_skills(&mut self) {
        let baseline = self.compute_lifepath_baseline();
        for (k, &v) in &baseline.baseline_skills {
            let entry = self.skills.entry(k.clone()).or_insert(0);
            if *entry < v {
                *entry = v;
            }
        }
    }

    /// Resets `self.skills` to the Stage 1–4 baseline and auto-allocates Career & Elective skill budgets.
    pub fn rebuild_and_auto_allocate_skills(&mut self) {
        let baseline = self.compute_lifepath_baseline();
        self.skills = baseline.baseline_skills.clone();
        auto_allocate_career_and_elective_skills(
            &baseline,
            &self.lifepath,
            &self.characteristics,
            &self.aptitudes,
            &mut self.skills,
        );
    }

    /// Returns a mutable slice of slot assignments for `group_slug` (`"physical"`, `"mental"`, `"sensory"`, `"social"`, `"psyche"`, `"aptitude"`).
    pub(crate) fn slots_mut(&mut self, group_slug: &str) -> Option<&mut [Option<usize>]> {
        match group_slug {
            "physical" => Some(&mut self.physical.slots),
            "mental" => Some(&mut self.mental.slots),
            "sensory" => Some(&mut self.sensory.slots),
            "social" => Some(&mut self.social.slots),
            "psyche" => Some(&mut self.psyche.slots),
            "aptitude" => Some(&mut self.aptitude.slots),
            _ => None,
        }
    }

    /// Returns `true` if `group_slug` currently holds a rolled score pool.
    #[must_use]
    pub fn has_pool(&self, group_slug: &str) -> bool {
        match group_slug {
            "physical" => self.physical.pool.is_some(),
            "mental" => self.mental.pool.is_some(),
            "sensory" => self.sensory.pool.is_some(),
            "social" => self.social.pool.is_some(),
            "psyche" => self.psyche.pool.is_some(),
            "aptitude" => self.aptitude.pool.is_some(),
            _ => false,
        }
    }

    /// Assigns sequential slots `0..len` to `group_slug`.
    pub fn assign_slots_in_order(&mut self, group_slug: &str) {
        if let Some(slots) = self.slots_mut(group_slug) {
            for (i, slot) in slots.iter_mut().enumerate() {
                *slot = Some(i);
            }
        }
    }

    /// Randomly shuffles all pool slots across traits in `group_slug` and synchronizes characteristics/aptitudes.
    /// Returns `false` if `group_slug` does not yet have a rolled pool.
    pub fn shuffle_slots_with<F: FnMut(i32) -> i32>(
        &mut self,
        group_slug: &str,
        rng: &mut F,
    ) -> bool {
        if !self.has_pool(group_slug) {
            return false;
        }
        self.assign_slots_in_order(group_slug);
        if let Some(slots) = self.slots_mut(group_slug) {
            shuffle_slots_with(slots, rng);
        }
        self.sync_from_slots();
        true
    }

    /// Synchronizes `self.characteristics` and `self.aptitudes` from currently assigned pool slots.
    pub fn sync_from_slots(&mut self) {
        for (pool_opt, slots, codes) in [
            (
                self.physical.pool.as_ref(),
                &self.physical.slots[..],
                &CharacteristicCode::PHYSICAL_SCALED[..],
            ),
            (
                self.mental.pool.as_ref(),
                &self.mental.slots[..],
                &CharacteristicCode::MENTAL_ALL[..],
            ),
            (
                self.sensory.pool.as_ref(),
                &self.sensory.slots[..],
                &CharacteristicCode::SENSORY_ALL[..],
            ),
            (
                self.social.pool.as_ref(),
                &self.social.slots[..],
                &CharacteristicCode::SOCIAL_ALL[..],
            ),
        ] {
            if let Some(pool) = pool_opt {
                for (idx, &code) in codes.iter().enumerate() {
                    if let Some(slot) = slots[idx]
                        && let Some(&val) = pool.kept_values.get(slot)
                    {
                        self.characteristics.set_scale(code, val);
                    }
                }
            }
        }

        if !self.height_mass_manual_override
            && let Some(ref mut hm) = self.height_mass_roll
        {
            hm.for_stat = self.characteristics.for_stat;
            let (hgt_m, bmi, mas_kg) = compute_correlated_height_mass(
                hm.height_roll.total,
                hm.build_roll.total,
                hm.for_stat,
            );
            hm.height_m = hgt_m;
            hm.bmi = bmi;
            hm.mass_kg = mas_kg;
            self.characteristics.hgt_m = hgt_m;
            self.characteristics.mas_kg = mas_kg;
        }
        if let Some(ref pool) = self.psyche.pool {
            for (idx, &code) in CharacteristicCode::PSYCHE_ALL.iter().enumerate() {
                if let Some(slot) = self.psyche.slots[idx]
                    && let Some(r) = pool.get(slot)
                {
                    self.characteristics.set_scale(code, r.total);
                }
            }
        }
        if let Some(ref pool) = self.aptitude.pool {
            for (idx, &code) in AptitudeCode::ALL.iter().enumerate() {
                if let Some(slot) = self.aptitude.slots[idx]
                    && let Some(&val) = pool.kept_values.get(slot)
                {
                    self.aptitudes.set(code, val);
                }
            }
        }
        self.sync_lifepath_skills();
    }

    /// Assigns or swaps `new_slot` for `char_idx` within `group_slug` and synchronizes characteristics/aptitudes.
    pub fn assign_slot(&mut self, group_slug: &str, char_idx: usize, new_slot: Option<usize>) {
        if let Some(slots) = self.slots_mut(group_slug) {
            assign_or_swap_slot(slots, char_idx, new_slot);
        }
        self.sync_from_slots();
    }

    /// Applies a manual Height (`1.40..=2.20 m`) and Mass (`40.0..=160.0 kg`) override.
    pub fn set_manual_height_mass(&mut self, hgt_m: f64, mas_kg: f64) {
        self.height_mass_manual_override = true;
        self.characteristics.hgt_m = hgt_m.clamp(1.40, 2.20);
        self.characteristics.mas_kg = mas_kg.clamp(40.0, 160.0);
    }

    /// Rolls a single characteristic group pool (`"physical"`, `"mental"`, `"sensory"`, or `"social"`) using `rng`,
    /// sorts kept scores descending, randomly assigns them across characteristics, and synchronizes characteristics.
    pub fn roll_group_with<F: FnMut(i32) -> i32>(&mut self, group_slug: &str, rng: &mut F) {
        let cat = match group_slug {
            "physical" => CharacteristicCategory::Physical,
            "mental" => CharacteristicCategory::Mental,
            "sensory" => CharacteristicCategory::Sensory,
            "social" => CharacteristicCategory::Social,
            _ => return,
        };
        let mut pool = roll_characteristic_group_pool(cat, self.roll_method, rng);
        pool.kept_values.sort_by(|a, b| b.cmp(a));
        match group_slug {
            "physical" => self.physical.set_pool_randomly_with(pool, rng),
            "mental" => self.mental.set_pool_randomly_with(pool, rng),
            "sensory" => self.sensory.set_pool_randomly_with(pool, rng),
            "social" => self.social.set_pool_randomly_with(pool, rng),
            _ => return,
        }
        self.sync_from_slots();
    }

    /// Rolls a 9-value `2d4 + 2d5` pool for the 9 Psyche characteristics, sorts descending by total,
    /// randomly assigns them across traits, and synchronizes characteristics.
    pub fn roll_psyche_pool_with<F: FnMut(i32) -> i32>(&mut self, rng: &mut F) {
        let mut rolls: Vec<SingleCharacteristicRoll> =
            (0..9).map(|_| roll_characteristic_2d4_2d5(rng)).collect();
        rolls.sort_by_key(|a| std::cmp::Reverse(a.total));
        self.psyche.set_pool_randomly_with(rolls, rng);
        self.sync_from_slots();
    }

    /// Rolls the `11 × 3d6 (drop 2 lowest -> 9 kept)` Domain Aptitude pool, sorts kept scores descending,
    /// randomly assigns them across the 9 domains, and synchronizes aptitudes.
    pub fn roll_aptitudes_with<F: FnMut(i32) -> i32>(&mut self, rng: &mut F) {
        let mut pool = roll_aptitude_pool_11_drop_2(rng);
        pool.kept_values.sort_by(|a, b| b.cmp(a));
        self.aptitude.set_pool_randomly_with(pool, rng);
        self.sync_from_slots();
    }

    /// Rolls correlated Height (`m`) and Mass (`kg`) using `rng`, clearing any manual override.
    pub fn roll_height_mass_with<F: FnMut(i32) -> i32>(&mut self, rng: &mut F) {
        self.height_mass_manual_override = false;
        let hm = roll_correlated_height_mass(self.characteristics.for_stat, rng);
        self.characteristics.hgt_m = hm.height_m;
        self.characteristics.mas_kg = hm.mass_kg;
        self.height_mass_roll = Some(hm);
    }

    /// Pure, host-testable Step 5 skill adjustment (`delta < 0` reduces by 1 down to Stage 1–4 school floor;
    /// `delta > 0` advances by 1 after validating `N <= 6`, all 4 DAG prerequisite gates, post-school term cap,
    /// and 5-factor Skill Point affordability).
    pub fn try_adjust_skill(&mut self, skill_id: &str, delta: i32) -> Result<usize, String> {
        let sk = skill_id.trim();
        if lookup_skill_node(sk).is_none() {
            return Err(format!("Unknown skill '{sk}'."));
        }
        let baseline = self.compute_lifepath_baseline();
        let cur_n = self.skills.get(sk).copied().unwrap_or(0);
        let floor_n = baseline.baseline_skills.get(sk).copied().unwrap_or(0);

        if delta == 0 {
            return Ok(cur_n);
        }
        let Ok(skill_key) = satya_schema::SkillId::new(sk) else {
            return Err(format!("Invalid skill id '{sk}'."));
        };
        if delta < 0 {
            if cur_n <= floor_n {
                return Err(format!(
                    "Cannot reduce '{sk}' below Stage 1–4 Lifepath floor (N={floor_n})."
                ));
            }
            let new_n = cur_n - 1;
            if new_n == 0 {
                self.skills.remove(sk);
            } else {
                self.skills.insert(skill_key, new_n);
            }
            return Ok(new_n);
        }

        let target_n = cur_n + 1;
        if target_n > 6 {
            return Err(format!("Skill '{sk}' cannot exceed maximum level N=6."));
        }
        let val = validate_skill_advancement(
            sk,
            target_n,
            &self.skills,
            &self.characteristics,
            &self.aptitudes,
            &baseline.granted_access_tags,
            baseline.academic_tree_frozen,
        );
        if !val.is_valid {
            let err_str = val
                .failures
                .iter()
                .map(|f| format!("{}: {}", f.code, f.detail))
                .collect::<Vec<_>>()
                .join(" | ");
            return Err(err_str);
        }
        let gained_post_school = cur_n.saturating_sub(floor_n);
        if gained_post_school >= baseline.max_post_school_gain_per_skill {
            return Err(format!(
                "Skill '{sk}' has reached the maximum post-school gain cap (+{} levels).",
                baseline.max_post_school_gain_per_skill
            ));
        }
        let ledger = compute_skill_allocation_sp_ledger(
            &baseline,
            &self.lifepath,
            &self.characteristics,
            &self.aptitudes,
            &self.skills,
        );
        let (step_bd, sp_affordable) = preview_next_skill_step_sp(
            sk,
            target_n,
            &self.lifepath,
            &ledger,
            &self.characteristics,
            &self.aptitudes,
        );
        if !sp_affordable {
            return Err(format!(
                "Advancing '{sk}' to N={target_n} costs {} SP ({}), but only {} SP remains (Formal {} SP, Experience {} SP).",
                step_bd.final_sp_cost,
                step_bd.training_mode.as_label(),
                ledger.total_sp_remaining,
                ledger.formal_sp_remaining,
                ledger.experience_sp_remaining
            ));
        }
        self.skills.insert(skill_key, target_n);
        Ok(target_n)
    }
}

/// Assigns `new_slot` to `target_idx` within `slots`, swapping with any other item that already held `new_slot`.
fn assign_or_swap_slot(slots: &mut [Option<usize>], target_idx: usize, new_slot: Option<usize>) {
    if target_idx >= slots.len() {
        return;
    }
    let prev_slot = slots[target_idx];
    if let Some(ns) = new_slot {
        for (idx, slot_ref) in slots.iter_mut().enumerate() {
            if idx != target_idx && *slot_ref == Some(ns) {
                *slot_ref = prev_slot;
                break;
            }
        }
    }
    slots[target_idx] = new_slot;
}

// --- From wizard_views_lifepath_extras.rs ---
fn parse_branch_code(val: &str) -> LifeEventChoiceBranch {
    match val.trim().to_ascii_uppercase().as_str() {
        "BRANCH_A" | "A" => LifeEventChoiceBranch::BranchA,
        "BRANCH_B" | "B" => LifeEventChoiceBranch::BranchB,
        _ => LifeEventChoiceBranch::DefaultPath,
    }
}

fn parse_optional_hobby(val: &str) -> Option<PersonalHobbyId> {
    let trimmed = val.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("NONE") {
        None
    } else {
        PersonalHobbyId::from_code_str(trimmed)
    }
}

fn parse_life_event_roll_input<F: FnMut(i32) -> i32>(val: &str, rng: &mut F) -> Option<i32> {
    let trimmed = val.trim();
    if trimmed.eq_ignore_ascii_case("ROLL") {
        Some((rng(20) + rng(20)).clamp(2, 40))
    } else if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("NONE") {
        None
    } else {
        trimmed.parse::<i32>().ok().map(|n| n.clamp(2, 40))
    }
}

/// Applies one of the 16 *Awakened* [`FactionArchetypeId`] templates (or `"NONE"` to clear)
/// onto [`CharacterWizardState`], updating Lifepath, Career Terms, Hobbies, Life Event, and 9 Psyche traits.
pub fn apply_faction_template_to_wizard(
    wiz: &mut CharacterWizardState,
    arch_code: &str,
) -> Option<FactionArchetypeSpec> {
    let trimmed = arch_code.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("NONE") {
        wiz.lifepath.faction_archetype = None;
        wiz.sync_lifepath_skills();
        return None;
    }
    let arch = FactionArchetypeId::from_code_str(trimmed)?;
    let spec = arch.spec();

    wiz.lifepath.faction_archetype = Some(arch.as_str().to_string());
    wiz.lifepath.origin_roll_2d20 = spec.origin_roll_2d20;
    wiz.lifepath.stage4_path_override = Some(spec.stage4_path);
    if let Some(hs) = spec.stage4a_hs_track {
        wiz.lifepath.stage4a_hs_track = hs;
    }
    wiz.lifepath.youth_hobby = spec.preferred_hobbies.first().copied();
    wiz.lifepath.adolescent_life_event_roll_2d20 = Some(spec.recommended_life_event_roll_2d20);
    wiz.lifepath.adolescent_life_event_choice = LifeEventChoiceBranch::DefaultPath;

    let off_duty_hobby = spec
        .preferred_hobbies
        .get(1)
        .or_else(|| spec.preferred_hobbies.first())
        .copied();
    let terms: Vec<CareerTermConfig> = spec
        .career_tracks
        .iter()
        .take(MAX_CAREER_TERMS)
        .enumerate()
        .map(|(idx, &(trk, specialty))| {
            let service_grade = trk.resolve_service_grade(None);
            let resolved_spec = trk.resolve_specialty_for_grade(service_grade, specialty);
            CareerTermConfig {
                track: trk,
                service_grade,
                specialty: resolved_spec,
                duration_years: Some(
                    trk.term_duration_policy_for_grade(service_grade, resolved_spec)
                        .default_years(),
                ),
                waiver_override: true,
                off_duty_hobby: if idx == 0 { off_duty_hobby } else { None },
                life_event_roll_2d20: if idx == 0 {
                    Some(spec.recommended_life_event_roll_2d20)
                } else {
                    None
                },
                ..CareerTermConfig::default()
            }
        })
        .collect();
    if !terms.is_empty() {
        wiz.lifepath.career_terms = terms;
    }

    wiz.psyche.clear_all();
    wiz.characteristics.set_psyche_profile(spec.psyche);
    wiz.rebuild_and_auto_allocate_skills();
    Some(spec)
}

/// Applies `"youth_hobby"`, `"adolescent_event_roll"`, or `"adolescent_event_choice"` onto `lp`.
pub fn apply_lifepath_extra_field<F: FnMut(i32) -> i32>(
    lp: &mut LifepathBuildConfig,
    field: &str,
    val: &str,
    rng: &mut F,
) -> bool {
    match field {
        "youth_hobby" => {
            lp.youth_hobby = parse_optional_hobby(val);
            true
        }
        "adolescent_event_roll" => {
            lp.adolescent_life_event_roll_2d20 = parse_life_event_roll_input(val, rng);
            lp.adolescent_life_event_choice = LifeEventChoiceBranch::DefaultPath;
            true
        }
        "adolescent_event_choice" => {
            lp.adolescent_life_event_choice = parse_branch_code(val);
            true
        }
        _ => false,
    }
}

/// Applies `"off_duty_hobby"`, `"life_event_roll"`, or `"life_event_choice"` onto a Career Term.
pub fn apply_career_term_extra_field<F: FnMut(i32) -> i32>(
    term: &mut CareerTermConfig,
    field: &str,
    val: &str,
    rng: &mut F,
) -> bool {
    match field {
        "off_duty_hobby" => {
            term.off_duty_hobby = parse_optional_hobby(val);
            true
        }
        "life_event_roll" => {
            term.life_event_roll_2d20 = parse_life_event_roll_input(val, rng);
            term.life_event_choice = LifeEventChoiceBranch::DefaultPath;
            true
        }
        "life_event_choice" => {
            term.life_event_choice = parse_branch_code(val);
            true
        }
        _ => false,
    }
}

fn format_hobby_options_html(selected: Option<PersonalHobbyId>, empty_label: &str) -> String {
    let none_sel = if selected.is_none() { " selected" } else { "" };
    let mut out = format!(r#"<option value="NONE"{none_sel}>{empty_label}</option>"#);
    for &hobby in &PersonalHobbyId::ALL {
        let spec = hobby.spec();
        let sel = if selected == Some(hobby) {
            " selected"
        } else {
            ""
        };
        let skills_hint = spec.signature_skill_ids.join(", ");
        out.push_str(&format!(
            r#"<option value="{code}"{sel} title="{skills_hint}">{label}</option>"#,
            code = hobby.as_str(),
            label = escape_html(hobby.label()),
            skills_hint = escape_html(&skills_hint),
        ));
    }
    out
}

fn format_life_event_select_and_branch_html(
    select_id: &str,
    choice_id: &str,
    roll_opt: Option<i32>,
    choice: LifeEventChoiceBranch,
    roll_onchange: &str,
    choice_onchange: &str,
    roll_btn_onclick: &str,
) -> String {
    let none_sel = if roll_opt.is_none() { " selected" } else { "" };
    let active_evt = roll_opt.map(FormativeLifeEventId::from_roll_2d20);
    let mut evt_opts =
        format!(r#"<option value="NONE"{none_sel}>-- None / Skip Event --</option>"#);
    for &ev in &FormativeLifeEventId::ALL {
        let rep_roll = ev.representative_roll_2d20();
        let sel = if active_evt == Some(ev) {
            " selected"
        } else {
            ""
        };
        evt_opts.push_str(&format!(
            r#"<option value="{rep_roll}"{sel}>{label}</option>"#,
            label = escape_html(ev.label()),
        ));
    }

    let detail_html = if let Some(roll) = roll_opt {
        let outcome = resolve_formative_life_event(roll, choice, false);
        let choice_html = if let Some((a_lbl, b_lbl)) = outcome.event_id.branch_labels() {
            let def_sel = if choice == LifeEventChoiceBranch::DefaultPath {
                " selected"
            } else {
                ""
            };
            let a_sel = if choice == LifeEventChoiceBranch::BranchA {
                " selected"
            } else {
                ""
            };
            let b_sel = if choice == LifeEventChoiceBranch::BranchB {
                " selected"
            } else {
                ""
            };
            format!(
                r#"<label for="{choice_id}">
                    <span>Moral / Coping Branch Choice</span>
                    <select id="{choice_id}" onchange="{choice_onchange}">
                        <option value="DEFAULT_PATH"{def_sel}>Default / Standard Resolution</option>
                        <option value="BRANCH_A"{a_sel}>{a_lbl}</option>
                        <option value="BRANCH_B"{b_sel}>{b_lbl}</option>
                    </select>
                </label>"#,
                a_lbl = escape_html(a_lbl),
                b_lbl = escape_html(b_lbl),
            )
        } else {
            String::new()
        };
        format!(
            r#"{choice_html}<div class="stat-note"><strong>{sum}</strong> — {hook}</div>"#,
            sum = escape_html(&outcome.summary_line),
            hook = escape_html(outcome.narrative_hook),
        )
    } else {
        String::new()
    };

    format!(
        r#"<div class="wiz-char-assign-card">
            <label for="{select_id}">
                <span>2d20 Formative Life Event</span>
                <select id="{select_id}" onchange="{roll_onchange}">
                    {evt_opts}
                </select>
            </label>
            <div class="btn-row-compact">
                <button type="button" class="btn wiz-roll-btn" onclick="{roll_btn_onclick}">
                    {WIZ_DICE_ICON_SVG}<span>Roll 2d20 Life Event</span>
                </button>
            </div>
            {detail_html}
        </div>"#
    )
}

/// Renders the optional *Awakened* 5-Faction Quick-Start Archetype selector at the top of Step 4.
#[must_use]
pub fn format_faction_quickstart_fieldset_html(st: &CharacterWizardState) -> String {
    let cur = st
        .lifepath
        .faction_archetype
        .as_deref()
        .and_then(FactionArchetypeId::from_code_str);
    let none_sel = if cur.is_none() { " selected" } else { "" };
    let mut opts =
        format!(r#"<option value="NONE"{none_sel}>-- Custom / Independent Lifepath --</option>"#);
    for &arch in &FactionArchetypeId::ALL {
        let sel = if cur == Some(arch) { " selected" } else { "" };
        opts.push_str(&format!(
            r#"<option value="{code}"{sel}>[{fac}] {label}</option>"#,
            code = arch.as_str(),
            fac = escape_html(arch.faction().as_str()),
            label = escape_html(arch.label()),
        ));
    }
    let summary_html = if let Some(arch) = cur {
        let spec = arch.spec();
        format!(
            r#"<div class="wiz-pool-readout">
                <strong>{role}</strong> · {fac} · <em>Wedge:</em> {wedge}
            </div>"#,
            role = escape_html(spec.default_callsign_or_role),
            fac = escape_html(spec.faction.label()),
            wedge = escape_html(spec.social_combat_wedge_hint),
        )
    } else {
        String::new()
    };
    let faction_count = satya_campaign::AwakenedFactionId::ALL.len();
    let arch_count = satya_campaign::FactionArchetypeId::ALL.len();
    format!(
        r#"<fieldset class="wiz-fieldset">
            <legend class="wiz-legend">
                <span>Awakened Faction Archetype Quick-Start (Optional)</span>
                <span class="pill pill-iggy">{faction_count} Factions · {arch_count} Archetypes · 9-Trait Psyche Blueprints</span>
            </legend>
            <label for="wiz-s4-faction-archetype">
                <span>Select Faction Sub-Archetype (Pre-fills Origin, Hobbies, Career &amp; 9 Psyche Traits)</span>
                <select
                    id="wiz-s4-faction-archetype"
                    onchange="window.satyaWizardApplyFactionTemplate(this.value)"
                >
                    {opts}
                </select>
            </label>
            {summary_html}
        </fieldset>"#
    )
}

/// Renders Stage 3 Youth Club/Hobby (`-15%` Experience SP) and Adolescent Formative Life Event cards.
#[must_use]
pub fn format_youth_hobby_and_event_cards_html(cfg: &LifepathBuildConfig) -> String {
    let hobby_opts =
        format_hobby_options_html(cfg.youth_hobby, "-- None (No Youth Club Selected) --");
    let hobby_note = if let Some(h) = cfg.youth_hobby {
        let sp = h.spec();
        format!(
            r#"<div class="stat-note"><strong>-15% Experience SP (N&lt;=3):</strong> {} · <strong>Contact:</strong> {}</div>"#,
            escape_html(&sp.signature_skill_ids.join(", ")),
            escape_html(sp.grounded_contact_role),
        )
    } else {
        r#"<div class="stat-note">Clubs unlock a -15% Experience SP discount (N&lt;=3, min 3 SP) and a grounded campaign contact.</div>"#.to_string()
    };

    let event_card = format_life_event_select_and_branch_html(
        "wiz-s3-life-event",
        "wiz-s3-life-event-choice",
        cfg.adolescent_life_event_roll_2d20,
        cfg.adolescent_life_event_choice,
        "window.satyaWizardUpdateLifepathField('adolescent_event_roll', this.value)",
        "window.satyaWizardUpdateLifepathField('adolescent_event_choice', this.value)",
        "window.satyaWizardUpdateLifepathField('adolescent_event_roll', 'ROLL')",
    );

    format!(
        r#"<div class="wiz-char-assign-card">
            <label for="wiz-s3-youth-hobby">
                <span>Youth Personal Hobby / Club / Subculture</span>
                <select
                    id="wiz-s3-youth-hobby"
                    onchange="window.satyaWizardUpdateLifepathField('youth_hobby', this.value)"
                >
                    {hobby_opts}
                </select>
            </label>
            {hobby_note}
        </div>
        {event_card}"#
    )
}

/// Renders per-Term Off-Duty Hobby and `2d20` Formative Life Event controls for Stage 5 Career Term `t_idx`.
#[must_use]
pub fn format_term_hobby_and_event_controls_html(t_idx: usize, term: &CareerTermConfig) -> String {
    let hobby_opts =
        format_hobby_options_html(term.off_duty_hobby, "-- None (No Off-Duty Hobby) --");
    let roll_onchange =
        format!("window.satyaWizardUpdateCareerTerm({t_idx}, 'life_event_roll', this.value)");
    let choice_onchange =
        format!("window.satyaWizardUpdateCareerTerm({t_idx}, 'life_event_choice', this.value)");
    let roll_btn_onclick =
        format!("window.satyaWizardUpdateCareerTerm({t_idx}, 'life_event_roll', 'ROLL')");
    let event_html = format_life_event_select_and_branch_html(
        &format!("wiz-career-event-{t_idx}"),
        &format!("wiz-career-event-choice-{t_idx}"),
        term.life_event_roll_2d20,
        term.life_event_choice,
        &roll_onchange,
        &choice_onchange,
        &roll_btn_onclick,
    );

    format!(
        r#"<label for="wiz-career-hobby-{t_idx}">
            <span>Off-Duty Hobby / Club (-15% Experience SP, N&lt;=3)</span>
            <select
                id="wiz-career-hobby-{t_idx}"
                onchange="window.satyaWizardUpdateCareerTerm({t_idx}, 'off_duty_hobby', this.value)"
            >
                {hobby_opts}
            </select>
        </label>
        {event_html}"#
    )
}

// --- From equipment_builder.rs ---
satya_schema::define_flexible_wire_enum! {
    /// Active sub-builder category inside `#notebook-pane-equipment`.
    #[derive(Default)]
    pub enum EquipmentBuilderCategory [count = 4] {
        #[default]
        Weapons => ("weapons", "Weapons (Small Arms -> AT)"),
        Drones => ("drones", "Drones (Tilt-Rotor / C-UAS / USV)", aliases: ["drone"]),
        CommsEw => ("comms_ew", "Comms / ECW / ECCW", aliases: ["comms", "ew"]),
        PortableComputing => ("computing", "Portable Compute & Air-Gap", aliases: ["compute", "hacking", "portable_computing"]),
    }
}

impl EquipmentBuilderCategory {
    #[must_use]
    pub const fn slug(self) -> &'static str {
        self.code()
    }

    #[must_use]
    pub fn from_slug(raw: &str) -> Self {
        Self::from_code_str(raw).unwrap_or_default()
    }
}

/// Sub-mode for the Weapons builder (ballistic firearms vs. man-portable anti-tank launchers).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EquipmentWeaponMode {
    #[default]
    Firearm,
    AntiTank,
}

/// Unified evaluated summary for any active equipment build across all 4 categories.
#[derive(Debug, Clone, PartialEq)]
pub struct EquipmentSummaryTelemetry {
    pub item_name: String,
    pub sheet_category: &'static str,
    pub mass_kg: f64,
    pub length_cm: f64,
    pub cost_usd: i32,
    pub access_label: &'static str,
    pub default_slot: CarrySlotKind,
    pub notes_summary: String,
}

/// Canonical preset descriptor `(id, category, label)` for quick-loading canonical builds.
pub const EQUIPMENT_PRESETS: &[(&str, EquipmentBuilderCategory, &str)] = &[
    (
        "wpn_service_9mm",
        EquipmentBuilderCategory::Weapons,
        "Weapon: Service 9mm Sidearm + Red Dot & Light",
    ),
    (
        "wpn_pistol_laser",
        EquipmentBuilderCategory::Weapons,
        "Weapon: 9mm Sidearm + RMR Red Dot & Under-Rail Laser",
    ),
    (
        "wpn_suppressed_300blk",
        EquipmentBuilderCategory::Weapons,
        "Weapon: Suppressed .300 BLK Carbine + LPVO & Thermal",
    ),
    (
        "wpn_carbine_cuas_smash",
        EquipmentBuilderCategory::Weapons,
        "Weapon: Counter-UAS 5.56 Carbine (M-LOK: SMASH + Laser + Foregrip)",
    ),
    (
        "wpn_amr_50bmg",
        EquipmentBuilderCategory::Weapons,
        "Weapon: .50 BMG Anti-Materiel Rifle + Smart AI Scope",
    ),
    (
        "wpn_atgm_top_attack",
        EquipmentBuilderCategory::Weapons,
        "Weapon: Soft-Launch Top-Attack Guided ATGM",
    ),
    (
        "drn_infantry_tiltrotor",
        EquipmentBuilderCategory::Drones,
        "Drone: Infantry Backpack Tilt-Rotor UAV (~1.3m, Vector/Edge-130)",
    ),
    (
        "drn_cuas_net_interceptor",
        EquipmentBuilderCategory::Drones,
        "Counter-Drone: 48 m/s Sprint Net-Snare Interceptor Quad",
    ),
    (
        "drn_cuas_mini_turret",
        EquipmentBuilderCategory::Drones,
        "Counter-Drone: Autonomous Bullfrog/Inferno Mini-Turret RWS",
    ),
    (
        "drn_maritime_usv",
        EquipmentBuilderCategory::Drones,
        "Drone: Coastal Maritime Recon / Strike USV",
    ),
    (
        "drn_mit_ehd_scout",
        EquipmentBuilderCategory::Drones,
        "Drone: MIT EHD Stealth Scout Quadruped + Air-Gap Tap",
    ),
    (
        "drn_penn_coillce_eod",
        EquipmentBuilderCategory::Drones,
        "Drone: Penn CoilLCE Precision EOD Quadruped (Fiber)",
    ),
    (
        "drn_ice_fixed_wing",
        EquipmentBuilderCategory::Drones,
        "Drone: Long-Endurance ICE Fixed-Wing Recon UAV",
    ),
    (
        "drn_heavy_vtol_armed",
        EquipmentBuilderCategory::Drones,
        "Drone: Heavy Armed Multirotor VTOL (Cognitive RF)",
    ),
    (
        "ew_hpm_counter_swarm",
        EquipmentBuilderCategory::CommsEw,
        "Counter-Drone EW: Vehicle High-Power Microwave (HPM) Burst Array",
    ),
    (
        "ew_acoustic_dazzler",
        EquipmentBuilderCategory::CommsEw,
        "Counter-Drone EW: Personal Acoustic Detector & Optical Laser Dazzler",
    ),
    (
        "ew_cognitive_manpack",
        EquipmentBuilderCategory::CommsEw,
        "Comms/EW: AI 2.0 Cognitive Manpack Sniffer & Jammer",
    ),
    (
        "ew_60ghz_lpi_bridge",
        EquipmentBuilderCategory::CommsEw,
        "Comms/EW: 60 GHz LPI mmWave P2P ChaCha20 Bridge",
    ),
    (
        "ew_fso_optical_link",
        EquipmentBuilderCategory::CommsEw,
        "Comms/EW: Zero-RF FSO Optical Laser + OTP Link",
    ),
    (
        "cmp_airgap_deck",
        EquipmentBuilderCategory::PortableComputing,
        "Compute: Air-Gap Field Cyber-Deck (FPGA + Dual NPU)",
    ),
    (
        "cmp_burner_phone",
        EquipmentBuilderCategory::PortableComputing,
        "Compute: Hardened Burner Phone + Killswitches",
    ),
    (
        "cmp_pelican_cluster",
        EquipmentBuilderCategory::PortableComputing,
        "Compute: Man-Portable Pelican AI 2.0 Compute Node",
    ),
];

/// Shared workshop tier, clock complexity, and build outcome across all builder categories.
pub type FabricationSettings = WorkshopBuildParams;

/// Custom firearm / anti-tank drafting fields for Category 1 of the Equipment Builder.
#[derive(Debug, Clone)]
pub struct FirearmBuilderDraft {
    pub mode: EquipmentWeaponMode,
    pub name: String,
    pub size: WeaponPlatformSize,
    pub caliber: AmmoCaliberId,
    pub bullet: BulletConstructionKind,
    pub handload_q: f64,
    pub action: FirearmActionType,
    pub feed: WeaponFeedType,
    pub capacity: i32,
    pub barrel_cm: f64,
    pub oal_cm: f64,
    pub unloaded_kg: f64,
    pub barrel_mount: BarrelMountingType,
    pub muzzle: MuzzleDeviceType,
    pub cog: CenterOfGravityProfile,
    pub tau: f64,
    pub barrel_q: f64,
    pub mfg_q: i32,
    pub eval_range_m: f64,
    pub rail_system: WeaponRailSystemKind,
    pub accessories: Vec<WeaponAccessoryId>,
}

/// Complete client state for the 4-category Equipment Builder (`#notebook-pane-equipment`).
#[derive(Debug, Clone)]
pub struct EquipmentBuilderState {
    pub active_category: EquipmentBuilderCategory,
    pub selected_preset_id: String,
    // --- Category 1: Weapons ---
    pub firearm: FirearmBuilderDraft,
    pub anti_tank: AntiTankWeaponBlueprint,
    // --- Category 2: Drones ---
    pub drone: CustomDroneBlueprint,
    // --- Category 3: Comms & EW ---
    pub comms_ew: CommsEwSystemBlueprint,
    // --- Category 4: Portable Computing ---
    pub compute: PortableComputeBlueprint,
    // --- Shared Fabrication Tier ---
    pub fab: FabricationSettings,
}

impl Default for EquipmentBuilderState {
    fn default() -> Self {
        let size = WeaponPlatformSize::Carbine;
        let d = size.defaults();
        Self {
            active_category: EquipmentBuilderCategory::Weapons,
            selected_preset_id: "wpn_suppressed_300blk".to_string(),
            firearm: FirearmBuilderDraft {
                mode: EquipmentWeaponMode::Firearm,
                name: "Suppressed .300 BLK Tactical Carbine".to_string(),
                size,
                caliber: AmmoCaliberId::Blackout300Subsonic,
                bullet: BulletConstructionKind::SubsonicHeavy,
                handload_q: 0.5,
                action: d.default_action,
                feed: d.default_feed,
                capacity: d.default_capacity,
                barrel_cm: 24.0,
                oal_cm: 68.0,
                unloaded_kg: 2.85,
                barrel_mount: d.barrel_mounting,
                muzzle: MuzzleDeviceType::SoundSuppressor,
                cog: CenterOfGravityProfile::ChamberNeutral,
                tau: 0.5,
                barrel_q: 1.0,
                mfg_q: 1,
                eval_range_m: 100.0,
                rail_system: d.default_rail_system,
                accessories: vec![
                    WeaponAccessoryId::Lpvo1To8VariableOptic,
                    WeaponAccessoryId::IrLaserDesignatorPeq,
                    WeaponAccessoryId::FoldingCollapsibleStock,
                ],
            },
            anti_tank: AntiTankWeaponBlueprint {
                name: "Soft-Launch Top-Attack Guided ATGM".to_string(),
                launcher: AntiTankLauncherClass::SoftLaunchTopAttackAtgm,
                warhead: AntiTankWarheadKind::TandemHeatEraDefeat,
                guidance: AntiTankGuidanceKind::ImagingIrFireAndForget,
                fab: WorkshopBuildParams {
                    workshop: WorkshopFacilityTier::AerospaceCleanroomLab,
                    complexity: ProjectClockComplexity::FullCustomPrototype,
                    build_outcome: BuildOutcomeQuality::CleanStandard,
                },
            },
            drone: CustomDroneBlueprint {
                name: "MIT EHD Quiet Scout Quadruped".to_string(),
                chassis: DroneChassisClass::LightScoutQuadruped,
                optics: DroneOpticsKind::UncooledLwirThermal,
                control_link: DroneControlLinkMode::AutonomousOnboardAi,
                rf_eccm_tier: EccmHardeningId::FhssFrequencyHoppingSpread,
                fiber_spool_km: 3.0,
                onboard_ai: Some(AiArchitectureParadigm::EdgeDistilledSlm),
                powerplant: DronePowerplantKind::SolidStateLiMetal2035,
                cooling: DroneCoolingSystemKind::PassiveHeatsinkAirflow,
                actuator: DroneActuatorKind::MitEhdElectrofluidicMuscles,
                modules: vec![
                    DroneModuleId::PassiveRfSnifferPod,
                    DroneModuleId::AirGapPhysicalTapProbe,
                ],
                extra_armor_pr: 0,
                emp_hardened: true,
                fab: default_fab(),
            },
            comms_ew: CommsEwSystemBlueprint {
                name: "AI 2.0 Cognitive Manpack EW & Sniffer".to_string(),
                primary_role: EwHardwareRole::PortableJammerPod,
                emf_medium: EmfMediumBand::ShfMeshManet,
                range_band: CommsRangeBand::UrbanSector10km,
                antenna: AntennaFormFactor::DirectionalYagi,
                requested_ew_power: 5,
                include_passive_sniffer: true,
                include_df_array: true,
                include_active_jammer: true,
                eccm_hardening: EccmHardeningId::AiAdaptiveCognitiveRadio2035,
                ai_coprocessor: AiSpectrumCoprocessorTier::FullAi2CognitiveEwCore,
                crypto_suite: CryptoSuiteTier::PqcHybridChaCha20Arx,
                tempest_shielded: true,
                rf_stealth_baffled: true,
                battery_wh: 220.0,
                fab: WorkshopBuildParams {
                    complexity: ProjectClockComplexity::FullCustomPrototype,
                    ..default_fab()
                },
            },
            compute: PortableComputeBlueprint {
                name: "Air-Gap Field Cyber-Deck".to_string(),
                form_factor: PortableComputeFormFactor::FieldCyberDeckLaptop,
                accelerator: ComputeAcceleratorTier::DualNpuFpgaSuite,
                storage: StorageCapacityTier::Storage64Tb,
                aux_battery_wh: 120.0,
                interfaces: vec![
                    PhysicalHackingInterfaceId::ScadaSerialRs485Modbus,
                    PhysicalHackingInterfaceId::InlineEthernetPoeTapImplant,
                    PhysicalHackingInterfaceId::TempestEmPowerSideChannelProbe,
                ],
                hardware_killswitches: true,
                crypto_zeroize_deadman: true,
                emp_faraday_chassis: true,
                fab: default_fab(),
            },
            fab: default_fab(),
        }
    }
}

fn default_fab() -> WorkshopBuildParams {
    WorkshopBuildParams {
        workshop: WorkshopFacilityTier::CommercialCncMachineShop,
        complexity: ProjectClockComplexity::CustomSubassembly,
        build_outcome: BuildOutcomeQuality::CleanStandard,
    }
}

impl EquipmentBuilderState {
    /// Materializes a [`CustomFirearmBlueprint`] synchronized with shared workshop/complexity settings.
    #[must_use]
    pub fn firearm_blueprint(&self) -> CustomFirearmBlueprint {
        let f = &self.firearm;
        CustomFirearmBlueprint {
            name: f.size.label(),
            caliber: f.caliber,
            bullet: f.bullet,
            handload_quality_q: f.handload_q,
            action_type: f.action,
            feed_type: f.feed,
            capacity_rounds: f.capacity,
            barrel_length_cm: f.barrel_cm,
            overall_length_cm: f.oal_cm,
            unloaded_weight_kg: f.unloaded_kg,
            barrel_mounting: f.barrel_mount,
            muzzle_device: f.muzzle,
            center_of_gravity: f.cog,
            requested_tolerance_tau: f.tau,
            requested_barrel_quality_q: f.barrel_q,
            requested_mfg_quality_q: f.mfg_q,
            fab: self.fab,
        }
    }

    /// Applies shared workshop/complexity/outcome settings to the Anti-Tank, Drone, Comms/EW, and Compute blueprints.
    fn sync_shared_workshop(&mut self) {
        self.anti_tank.fab = self.fab;
        self.drone.fab = self.fab;
        self.comms_ew.fab = self.fab;
        self.compute.fab = self.fab;
    }

    /// Applies platform-size defaults when the user picks a new weapon size class.
    pub fn apply_weapon_size_defaults(&mut self, size: WeaponPlatformSize) {
        self.firearm.size = size;
        if size == WeaponPlatformSize::AntiTankLauncher {
            self.firearm.mode = EquipmentWeaponMode::AntiTank;
            return;
        }
        self.firearm.mode = EquipmentWeaponMode::Firearm;
        let d = size.defaults();
        self.firearm.caliber = d.default_caliber;
        self.firearm.action = d.default_action;
        self.firearm.feed = d.default_feed;
        self.firearm.capacity = d.default_capacity;
        self.firearm.barrel_cm = d.barrel_length_cm;
        self.firearm.oal_cm = d.overall_length_cm;
        self.firearm.unloaded_kg = d.unloaded_weight_kg;
        self.firearm.barrel_mount = d.barrel_mounting;
        self.firearm.cog = d.center_of_gravity;
        self.firearm.rail_system = d.default_rail_system;
        let limits = self.firearm.rail_system.effective_slot_limits(size);
        let rail_spec = self.firearm.rail_system.spec();
        self.firearm.accessories.retain(|acc| {
            let s = acc.spec();
            let max_slots = limits[s.slot as usize];
            if max_slots == 0 {
                return false;
            }
            match s.slot {
                WeaponMountSlot::TopOptic | WeaponMountSlot::InlineThermal => {
                    !s.requires_long_rail
                        || (rail_spec.allows_long_rail && d.allows_long_rail_thermal)
                }
                WeaponMountSlot::SideRail => !s.requires_long_rail || rail_spec.allows_long_rail,
                WeaponMountSlot::Underbarrel => {
                    (!s.requires_long_rail || rail_spec.allows_long_rail)
                        && (!s.requires_underbarrel_ordnance || d.allows_underbarrel_ordnance)
                }
                WeaponMountSlot::Stock => true,
            }
        });
    }

    /// Evaluates the active category into unified [`EquipmentSummaryTelemetry`].
    #[must_use]
    pub fn evaluate_active_summary(&self) -> EquipmentSummaryTelemetry {
        match self.active_category {
            EquipmentBuilderCategory::Weapons => match self.firearm.mode {
                EquipmentWeaponMode::Firearm => {
                    let res = evaluate_weapon_with_rail_accessories(
                        &self.firearm_blueprint(),
                        self.firearm.size,
                        self.firearm.rail_system,
                        &self.firearm.accessories,
                        self.firearm.eval_range_m,
                    );
                    let b = &res.base.ballistics;
                    EquipmentSummaryTelemetry {
                        item_name: self.firearm.name.clone(),
                        sheet_category: "Custom Weapon",
                        mass_kg: res.total_loaded_mass_kg,
                        length_cm: res.folded_oal_cm,
                        cost_usd: res.total_cost_usd,
                        access_label: res.access_class.as_str(),
                        default_slot: self.firearm.size.defaults().default_carry_slot,
                        notes_summary: format!(
                            "{} | {} | KE {}J | Imp {} | Pen {} | Rec {} | Acc {} | Rel {} | Aim Δ{}",
                            self.firearm.size.label(),
                            self.firearm.caliber.label(),
                            b.impact_energy_joules.round() as i64,
                            b.raw_ballistic_impact,
                            b.base_armor_pen,
                            res.effective_recoil_r,
                            b.accuracy_acc,
                            b.reliability_rel,
                            res.combined_aim_delta_tool,
                        ),
                    }
                }
                EquipmentWeaponMode::AntiTank => {
                    let ev = evaluate_anti_tank_weapon_design(&self.anti_tank);
                    EquipmentSummaryTelemetry {
                        item_name: self.anti_tank.name.clone(),
                        sheet_category: "Anti-Tank Ordnance",
                        mass_kg: ev.total_mass_kg,
                        length_cm: ev.oal_cm,
                        cost_usd: ev.estimated_cost_usd,
                        access_label: ev.access_class.as_str(),
                        default_slot: CarrySlotKind::BackScabbardOrSling,
                        notes_summary: format!(
                            "{} | {} | Pen PR {} ({}mm RHA) | Blast {} | Range {}m | Backblast {}m",
                            self.anti_tank.launcher.label(),
                            self.anti_tank.warhead.label(),
                            ev.armor_pen_pr,
                            ev.rha_pen_mm,
                            ev.blast_trauma,
                            ev.effective_range_m.round() as i64,
                            ev.backblast_danger_m,
                        ),
                    }
                }
            },
            EquipmentBuilderCategory::Drones => {
                let ev = evaluate_custom_drone_design(&self.drone);
                EquipmentSummaryTelemetry {
                    item_name: self.drone.name.clone(),
                    sheet_category: "Drone / UGV",
                    mass_kg: ev.total_mass_kg,
                    length_cm: self.drone.chassis.spec().length_cm,
                    cost_usd: ev.total_cost_usd,
                    access_label: ev.access_class.as_str(),
                    default_slot: if ev.total_mass_kg <= 2.5 {
                        CarrySlotKind::PackMainCompartment
                    } else {
                        CarrySlotKind::BackScabbardOrSling
                    },
                    notes_summary: format!(
                        "{} | {} | {:.1} min | {:.1} m/s | PR {}/SI {} | HEA {:+} | R_DF {} | Obs Δ{}",
                        self.drone.chassis.label(),
                        self.drone.control_link.label(),
                        ev.endurance_min,
                        ev.effective_top_speed_mps,
                        ev.chassis_pr,
                        ev.structural_integrity_si,
                        ev.acoustic_hea_mod,
                        ev.rf_beacon_r_df,
                        ev.observe_delta_tool,
                    ),
                }
            }
            EquipmentBuilderCategory::CommsEw => {
                let ev = evaluate_comms_ew_system_design(&self.comms_ew);
                EquipmentSummaryTelemetry {
                    item_name: self.comms_ew.name.clone(),
                    sheet_category: "Comms/EW",
                    mass_kg: ev.total_mass_kg,
                    length_cm: 28.0,
                    cost_usd: ev.estimated_cost_usd,
                    access_label: ev.access_class.as_str(),
                    default_slot: if ev.total_mass_kg <= 1.2 {
                        CarrySlotKind::ChestRigMagOrAdminPouch
                    } else {
                        CarrySlotKind::PackMainCompartment
                    },
                    notes_summary: format!(
                        "{} | Range {:.0}m | RX {:.0}W / TX {:.0}W | ECM {} / ECCM {} | R_DF {} | SIGINT Δ{}",
                        self.comms_ew.emf_medium.label(),
                        ev.effective_range_m,
                        ev.idle_rx_power_w,
                        ev.active_tx_power_w,
                        ev.ecm_power,
                        ev.eccm_rating,
                        ev.rf_df_exposure,
                        ev.sigint_delta_tool,
                    ),
                }
            }
            EquipmentBuilderCategory::PortableComputing => {
                let ev = evaluate_portable_compute_design(&self.compute);
                EquipmentSummaryTelemetry {
                    item_name: self.compute.name.clone(),
                    sheet_category: "Portable Compute",
                    mass_kg: ev.total_mass_kg,
                    length_cm: ev.length_cm,
                    cost_usd: ev.estimated_cost_usd,
                    access_label: ev.access_class.as_str(),
                    default_slot: ev.default_carry_slot,
                    notes_summary: format!(
                        "{} | {:.0} TOPS / {} GB RAM / {} TB | {:.1} min peak | Air-Gap {} | Hack Δ{}",
                        self.compute.form_factor.label(),
                        ev.effective_tops,
                        ev.effective_ram_gb,
                        ev.effective_storage_tb,
                        ev.runtime_peak_min,
                        if ev.air_gap_scada_ready {
                            "READY"
                        } else {
                            "NO"
                        },
                        ev.intrusion_delta_tool,
                    ),
                }
            }
        }
    }

    /// Loads one of the canonical presets across any of the 4 equipment categories.
    pub fn apply_preset(&mut self, preset_id: &str) {
        self.selected_preset_id = preset_id.to_string();
        let fab = self.fab;
        match preset_id {
            "wpn_service_9mm" => {
                self.active_category = EquipmentBuilderCategory::Weapons;
                self.apply_weapon_size_defaults(WeaponPlatformSize::ServiceSidearm);
                self.firearm.name = "Custom 9x19mm Tactical Sidearm".to_string();
                self.firearm.bullet = BulletConstructionKind::HollowPointJhp;
                self.firearm.muzzle = MuzzleDeviceType::BareCrown;
                self.firearm.accessories = vec![
                    WeaponAccessoryId::MicroRedDotReflex,
                    WeaponAccessoryId::WeaponLightWhiteIr,
                ];
                self.firearm.eval_range_m = 25.0;
            }
            "wpn_pistol_laser" => {
                self.active_category = EquipmentBuilderCategory::Weapons;
                self.apply_weapon_size_defaults(WeaponPlatformSize::ServiceSidearm);
                self.firearm.name = "9x19mm Sidearm + RMR & Under-Rail Laser".to_string();
                self.firearm.bullet = BulletConstructionKind::HollowPointJhp;
                self.firearm.muzzle = MuzzleDeviceType::BareCrown;
                self.firearm.accessories = vec![
                    WeaponAccessoryId::MicroRedDotReflex,
                    WeaponAccessoryId::VisibleLaserPointer,
                ];
                self.firearm.eval_range_m = 25.0;
            }
            "wpn_suppressed_300blk" => {
                self.active_category = EquipmentBuilderCategory::Weapons;
                self.apply_weapon_size_defaults(WeaponPlatformSize::Carbine);
                self.firearm.name = "Suppressed .300 BLK Tactical Carbine".to_string();
                self.firearm.caliber = AmmoCaliberId::Blackout300Subsonic;
                self.firearm.bullet = BulletConstructionKind::SubsonicHeavy;
                self.firearm.barrel_cm = 24.0;
                self.firearm.oal_cm = 68.0;
                self.firearm.unloaded_kg = 2.85;
                self.firearm.muzzle = MuzzleDeviceType::SoundSuppressor;
                self.firearm.accessories = vec![
                    WeaponAccessoryId::Lpvo1To8VariableOptic,
                    WeaponAccessoryId::IrLaserDesignatorPeq,
                    WeaponAccessoryId::FoldingCollapsibleStock,
                ];
                self.firearm.eval_range_m = 100.0;
            }
            "wpn_carbine_cuas_smash" => {
                self.active_category = EquipmentBuilderCategory::Weapons;
                self.apply_weapon_size_defaults(WeaponPlatformSize::Carbine);
                self.firearm.name = "Counter-UAS 5.56mm Carbine (M-LOK Kitted)".to_string();
                self.firearm.bullet = BulletConstructionKind::MatchOtm;
                self.firearm.rail_system = WeaponRailSystemKind::MLokHandguardTopPicatinny;
                self.firearm.accessories = vec![
                    WeaponAccessoryId::SmartCounterUasOpticSmash2035,
                    WeaponAccessoryId::VisibleLaserPointer,
                    WeaponAccessoryId::WeaponLightWhiteIr,
                    WeaponAccessoryId::VerticalOrAngledForegrip,
                    WeaponAccessoryId::FoldingCollapsibleStock,
                ];
                self.firearm.eval_range_m = 150.0;
            }
            "wpn_amr_50bmg" => {
                self.active_category = EquipmentBuilderCategory::Weapons;
                self.apply_weapon_size_defaults(WeaponPlatformSize::AntiMaterielRifle);
                self.firearm.name = ".50 BMG Long-Range Anti-Materiel Rifle".to_string();
                self.firearm.bullet = BulletConstructionKind::ArmorPiercingAp;
                self.firearm.muzzle = MuzzleDeviceType::MuzzleBrakeCompensator;
                self.firearm.accessories = vec![
                    WeaponAccessoryId::SmartBallisticComputerScope2035,
                    WeaponAccessoryId::ClipOnThermalFlirWeaponSight,
                    WeaponAccessoryId::BipodOrShootingTripod,
                ];
                self.firearm.eval_range_m = 800.0;
            }
            "wpn_atgm_top_attack" => {
                self.active_category = EquipmentBuilderCategory::Weapons;
                self.firearm.size = WeaponPlatformSize::AntiTankLauncher;
                self.firearm.mode = EquipmentWeaponMode::AntiTank;
                self.anti_tank.name = "Soft-Launch Top-Attack Guided ATGM".to_string();
                self.anti_tank.launcher = AntiTankLauncherClass::SoftLaunchTopAttackAtgm;
                self.anti_tank.warhead = AntiTankWarheadKind::TandemHeatEraDefeat;
                self.anti_tank.guidance = AntiTankGuidanceKind::ImagingIrFireAndForget;
            }
            "drn_infantry_tiltrotor" => {
                self.active_category = EquipmentBuilderCategory::Drones;
                self.drone = CustomDroneBlueprint {
                    name: "Infantry Backpack Tilt-Rotor Recon UAV".to_string(),
                    chassis: DroneChassisClass::InfantryBackpackTiltRotor,
                    optics: DroneOpticsKind::UncooledLwirThermal,
                    control_link: DroneControlLinkMode::AutonomousOnboardAi,
                    rf_eccm_tier: EccmHardeningId::AiAdaptiveCognitiveRadio2035,
                    fiber_spool_km: 0.0,
                    onboard_ai: Some(AiArchitectureParadigm::EdgeDistilledSlm),
                    powerplant: DronePowerplantKind::SolidStateLiMetal2035,
                    cooling: DroneCoolingSystemKind::PassiveHeatsinkAirflow,
                    actuator: DroneActuatorKind::StandardAerialPropulsion,
                    modules: vec![
                        DroneModuleId::MeshRelayTransceiver,
                        DroneModuleId::PassiveAcousticDroneArray,
                    ],
                    extra_armor_pr: 0,
                    emp_hardened: true,
                    fab,
                };
            }
            "drn_cuas_net_interceptor" => {
                self.active_category = EquipmentBuilderCategory::Drones;
                self.drone = CustomDroneBlueprint {
                    name: "Satyang 48 m/s Sprint Net-Snare Interceptor".to_string(),
                    chassis: DroneChassisClass::CounterUasSprintInterceptor,
                    optics: DroneOpticsKind::DaylightEoCmos,
                    control_link: DroneControlLinkMode::AutonomousOnboardAi,
                    rf_eccm_tier: EccmHardeningId::FhssFrequencyHoppingSpread,
                    fiber_spool_km: 0.0,
                    onboard_ai: Some(AiArchitectureParadigm::EdgeDistilledSlm),
                    powerplant: DronePowerplantKind::SolidStateLiMetal2035,
                    cooling: DroneCoolingSystemKind::PassiveHeatsinkAirflow,
                    actuator: DroneActuatorKind::StandardAerialPropulsion,
                    modules: vec![DroneModuleId::CounterUasCaptureNetPod],
                    extra_armor_pr: 0,
                    emp_hardened: true,
                    fab,
                };
            }
            "drn_cuas_mini_turret" => {
                self.active_category = EquipmentBuilderCategory::Drones;
                self.drone = CustomDroneBlueprint {
                    name: "Autonomous Bullfrog/Inferno C-UAS Mini-Turret".to_string(),
                    chassis: DroneChassisClass::CounterUasMiniTurretRws,
                    optics: DroneOpticsKind::DualEoCooledThermalLrf,
                    control_link: DroneControlLinkMode::AutonomousOnboardAi,
                    rf_eccm_tier: EccmHardeningId::FaradayHpmHardenedChassis,
                    fiber_spool_km: 0.0,
                    onboard_ai: Some(AiArchitectureParadigm::RecurrentStateSpaceEdge),
                    powerplant: DronePowerplantKind::SolidStateLiMetal2035,
                    cooling: DroneCoolingSystemKind::LiquidMicroChannelLoop,
                    actuator: DroneActuatorKind::StandardAerialPropulsion,
                    modules: vec![
                        DroneModuleId::LightweightWeaponMount,
                        DroneModuleId::OpticalLaserDazzlerPod,
                        DroneModuleId::PassiveAcousticDroneArray,
                    ],
                    extra_armor_pr: 2,
                    emp_hardened: true,
                    fab,
                };
            }
            "drn_maritime_usv" => {
                self.active_category = EquipmentBuilderCategory::Drones;
                self.drone = CustomDroneBlueprint {
                    name: "Straits Corridor Maritime Recon / Strike USV".to_string(),
                    chassis: DroneChassisClass::MaritimeStrikeOrReconUsv,
                    optics: DroneOpticsKind::DualEoCooledThermalLrf,
                    control_link: DroneControlLinkMode::RfEncryptedFhss,
                    rf_eccm_tier: EccmHardeningId::AiAdaptiveCognitiveRadio2035,
                    fiber_spool_km: 0.0,
                    onboard_ai: Some(AiArchitectureParadigm::RecurrentStateSpaceEdge),
                    powerplant: DronePowerplantKind::HybridIceGeneratorElectric,
                    cooling: DroneCoolingSystemKind::LiquidMicroChannelLoop,
                    actuator: DroneActuatorKind::StandardAerialPropulsion,
                    modules: vec![
                        DroneModuleId::SatcomBurstRelay,
                        DroneModuleId::OpticalLaserDazzlerPod,
                        DroneModuleId::CounterUasMicroMissilePod,
                    ],
                    extra_armor_pr: 2,
                    emp_hardened: true,
                    fab,
                };
            }
            "drn_mit_ehd_scout" => {
                self.active_category = EquipmentBuilderCategory::Drones;
                self.drone = CustomDroneBlueprint {
                    name: "MIT EHD Quiet Scout Quadruped".to_string(),
                    chassis: DroneChassisClass::LightScoutQuadruped,
                    optics: DroneOpticsKind::UncooledLwirThermal,
                    control_link: DroneControlLinkMode::AutonomousOnboardAi,
                    rf_eccm_tier: EccmHardeningId::FhssFrequencyHoppingSpread,
                    fiber_spool_km: 3.0,
                    onboard_ai: Some(AiArchitectureParadigm::EdgeDistilledSlm),
                    powerplant: DronePowerplantKind::SolidStateLiMetal2035,
                    cooling: DroneCoolingSystemKind::PassiveHeatsinkAirflow,
                    actuator: DroneActuatorKind::MitEhdElectrofluidicMuscles,
                    modules: vec![
                        DroneModuleId::PassiveRfSnifferPod,
                        DroneModuleId::AirGapPhysicalTapProbe,
                    ],
                    extra_armor_pr: 0,
                    emp_hardened: true,
                    fab,
                };
            }
            "drn_penn_coillce_eod" => {
                self.active_category = EquipmentBuilderCategory::Drones;
                self.drone = CustomDroneBlueprint {
                    name: "Penn CoilLCE Precision EOD Quadruped".to_string(),
                    chassis: DroneChassisClass::QuadrupedGroundUgw,
                    optics: DroneOpticsKind::MultiSpectralLidarSlam,
                    control_link: DroneControlLinkMode::FlyByWireFiberTether,
                    rf_eccm_tier: EccmHardeningId::OpticalLaserOrFiberTether,
                    fiber_spool_km: 5.0,
                    onboard_ai: Some(AiArchitectureParadigm::RecurrentStateSpaceEdge),
                    powerplant: DronePowerplantKind::SolidStateLiMetal2035,
                    cooling: DroneCoolingSystemKind::LiquidMicroChannelLoop,
                    actuator: DroneActuatorKind::PennCoilLcePrecisionMuscles,
                    modules: vec![
                        DroneModuleId::ArticulatedManipulatorArm,
                        DroneModuleId::AirGapPhysicalTapProbe,
                    ],
                    extra_armor_pr: 2,
                    emp_hardened: true,
                    fab,
                };
            }
            "drn_ice_fixed_wing" => {
                self.active_category = EquipmentBuilderCategory::Drones;
                self.drone = CustomDroneBlueprint {
                    name: "Long-Endurance ICE Fixed-Wing Recon".to_string(),
                    chassis: DroneChassisClass::FixedWingReconUav,
                    optics: DroneOpticsKind::DualEoCooledThermalLrf,
                    control_link: DroneControlLinkMode::RfEncryptedFhss,
                    rf_eccm_tier: EccmHardeningId::AiAdaptiveCognitiveRadio2035,
                    fiber_spool_km: 0.0,
                    onboard_ai: None,
                    powerplant: DronePowerplantKind::MicroIceTwoStrokeGas,
                    cooling: DroneCoolingSystemKind::ForcedAirDuctedBlower,
                    actuator: DroneActuatorKind::StandardAerialPropulsion,
                    modules: vec![
                        DroneModuleId::SatcomBurstRelay,
                        DroneModuleId::PassiveRfSnifferPod,
                    ],
                    extra_armor_pr: 0,
                    emp_hardened: false,
                    fab,
                };
            }
            "drn_heavy_vtol_armed" => {
                self.active_category = EquipmentBuilderCategory::Drones;
                self.drone = CustomDroneBlueprint {
                    name: "Heavy Armed Multirotor VTOL".to_string(),
                    chassis: DroneChassisClass::HeavyCargoOrWeaponVtol,
                    optics: DroneOpticsKind::DualEoCooledThermalLrf,
                    control_link: DroneControlLinkMode::RfEncryptedFhss,
                    rf_eccm_tier: EccmHardeningId::DirectionalPhasedArrayNulling,
                    fiber_spool_km: 0.0,
                    onboard_ai: Some(AiArchitectureParadigm::RecurrentStateSpaceEdge),
                    powerplant: DronePowerplantKind::HybridIceGeneratorElectric,
                    cooling: DroneCoolingSystemKind::LiquidMicroChannelLoop,
                    actuator: DroneActuatorKind::StandardAerialPropulsion,
                    modules: vec![
                        DroneModuleId::LightweightWeaponMount,
                        DroneModuleId::MiniEcmJammerPod,
                    ],
                    extra_armor_pr: 2,
                    emp_hardened: true,
                    fab,
                };
            }
            "ew_hpm_counter_swarm" => {
                self.active_category = EquipmentBuilderCategory::CommsEw;
                self.comms_ew = CommsEwSystemBlueprint {
                    name: "Vehicle HPM Counter-Swarm Array (Leonidas Class)".to_string(),
                    primary_role: EwHardwareRole::HighPowerMicrowaveArray,
                    emf_medium: EmfMediumBand::ShfMeshManet,
                    range_band: CommsRangeBand::SquadTactical2km,
                    antenna: AntennaFormFactor::PhasedArrayPanel,
                    requested_ew_power: 6,
                    include_passive_sniffer: true,
                    include_df_array: false,
                    include_active_jammer: true,
                    eccm_hardening: EccmHardeningId::FaradayHpmHardenedChassis,
                    ai_coprocessor: AiSpectrumCoprocessorTier::FullAi2CognitiveEwCore,
                    crypto_suite: CryptoSuiteTier::PqcHybridChaCha20Arx,
                    tempest_shielded: true,
                    rf_stealth_baffled: true,
                    battery_wh: 1200.0,
                    fab,
                };
            }
            "ew_acoustic_dazzler" => {
                self.active_category = EquipmentBuilderCategory::CommsEw;
                self.comms_ew = CommsEwSystemBlueprint {
                    name: "Squad Acoustic Drone Detector + Optical Laser Dazzler".to_string(),
                    primary_role: EwHardwareRole::OpticalLaserDazzlerEmitter,
                    emf_medium: EmfMediumBand::OpticalFsoLaser,
                    range_band: CommsRangeBand::Personal100m,
                    antenna: AntennaFormFactor::OpticalTrackingGimbal,
                    requested_ew_power: 5,
                    include_passive_sniffer: false,
                    include_df_array: false,
                    include_active_jammer: false,
                    eccm_hardening: EccmHardeningId::OpticalLaserOrFiberTether,
                    ai_coprocessor: AiSpectrumCoprocessorTier::EdgeSpectrumClassifier,
                    crypto_suite: CryptoSuiteTier::PqcHybridChaCha20Arx,
                    tempest_shielded: true,
                    rf_stealth_baffled: true,
                    battery_wh: 160.0,
                    fab,
                };
            }
            "ew_cognitive_manpack" => {
                self.active_category = EquipmentBuilderCategory::CommsEw;
                self.comms_ew = CommsEwSystemBlueprint {
                    name: "AI 2.0 Cognitive Manpack EW & Sniffer".to_string(),
                    primary_role: EwHardwareRole::PortableJammerPod,
                    emf_medium: EmfMediumBand::ShfMeshManet,
                    range_band: CommsRangeBand::UrbanSector10km,
                    antenna: AntennaFormFactor::DirectionalYagi,
                    requested_ew_power: 5,
                    include_passive_sniffer: true,
                    include_df_array: true,
                    include_active_jammer: true,
                    eccm_hardening: EccmHardeningId::AiAdaptiveCognitiveRadio2035,
                    ai_coprocessor: AiSpectrumCoprocessorTier::FullAi2CognitiveEwCore,
                    crypto_suite: CryptoSuiteTier::PqcHybridChaCha20Arx,
                    tempest_shielded: true,
                    rf_stealth_baffled: true,
                    battery_wh: 220.0,
                    fab,
                };
            }
            "ew_60ghz_lpi_bridge" => {
                self.active_category = EquipmentBuilderCategory::CommsEw;
                self.comms_ew = CommsEwSystemBlueprint {
                    name: "60 GHz LPI mmWave P2P Bridge".to_string(),
                    primary_role: EwHardwareRole::EccmShieldedTransceiver,
                    emf_medium: EmfMediumBand::MmWave60GhzLpi,
                    range_band: CommsRangeBand::SquadTactical2km,
                    antenna: AntennaFormFactor::PhasedArrayPanel,
                    requested_ew_power: 4,
                    include_passive_sniffer: true,
                    include_df_array: false,
                    include_active_jammer: false,
                    eccm_hardening: EccmHardeningId::DirectionalPhasedArrayNulling,
                    ai_coprocessor: AiSpectrumCoprocessorTier::EdgeSpectrumClassifier,
                    crypto_suite: CryptoSuiteTier::PqcHybridChaCha20Arx,
                    tempest_shielded: true,
                    rf_stealth_baffled: true,
                    battery_wh: 120.0,
                    fab,
                };
            }
            "ew_fso_optical_link" => {
                self.active_category = EquipmentBuilderCategory::CommsEw;
                self.comms_ew = CommsEwSystemBlueprint {
                    name: "Zero-RF FSO Optical Laser + OTP Link".to_string(),
                    primary_role: EwHardwareRole::EccmShieldedTransceiver,
                    emf_medium: EmfMediumBand::OpticalFsoLaser,
                    range_band: CommsRangeBand::UrbanSector10km,
                    antenna: AntennaFormFactor::OpticalTrackingGimbal,
                    requested_ew_power: 5,
                    include_passive_sniffer: false,
                    include_df_array: false,
                    include_active_jammer: false,
                    eccm_hardening: EccmHardeningId::OpticalLaserOrFiberTether,
                    ai_coprocessor: AiSpectrumCoprocessorTier::None,
                    crypto_suite: CryptoSuiteTier::PhysicalOneTimePad,
                    tempest_shielded: true,
                    rf_stealth_baffled: true,
                    battery_wh: 140.0,
                    fab,
                };
            }
            "cmp_airgap_deck" => {
                self.active_category = EquipmentBuilderCategory::PortableComputing;
                self.compute = PortableComputeBlueprint {
                    name: "Air-Gap Field Cyber-Deck".to_string(),
                    form_factor: PortableComputeFormFactor::FieldCyberDeckLaptop,
                    accelerator: ComputeAcceleratorTier::DualNpuFpgaSuite,
                    storage: StorageCapacityTier::Storage64Tb,
                    aux_battery_wh: 120.0,
                    interfaces: vec![
                        PhysicalHackingInterfaceId::ScadaSerialRs485Modbus,
                        PhysicalHackingInterfaceId::InlineEthernetPoeTapImplant,
                        PhysicalHackingInterfaceId::TempestEmPowerSideChannelProbe,
                    ],
                    hardware_killswitches: true,
                    crypto_zeroize_deadman: true,
                    emp_faraday_chassis: true,
                    fab,
                };
            }
            "cmp_burner_phone" => {
                self.active_category = EquipmentBuilderCategory::PortableComputing;
                self.compute = PortableComputeBlueprint {
                    name: "GrapheneOS Hardened Burner Phone".to_string(),
                    form_factor: PortableComputeFormFactor::HardenedSmartphone,
                    accelerator: ComputeAcceleratorTier::CrossbarEdgeNpu,
                    storage: StorageCapacityTier::Storage4Tb,
                    aux_battery_wh: 0.0,
                    interfaces: vec![PhysicalHackingInterfaceId::NfcSmartcardWiegandCloner],
                    hardware_killswitches: true,
                    crypto_zeroize_deadman: true,
                    emp_faraday_chassis: false,
                    fab,
                };
            }
            "cmp_pelican_cluster" => {
                self.active_category = EquipmentBuilderCategory::PortableComputing;
                self.compute = PortableComputeBlueprint {
                    name: "Man-Portable Pelican AI 2.0 Cluster".to_string(),
                    form_factor: PortableComputeFormFactor::PortablePelicanComputeNode,
                    accelerator: ComputeAcceleratorTier::DualNpuFpgaSuite,
                    storage: StorageCapacityTier::Storage512Tb,
                    aux_battery_wh: 450.0,
                    interfaces: vec![
                        PhysicalHackingInterfaceId::ScadaSerialRs485Modbus,
                        PhysicalHackingInterfaceId::OpticalFiberBendCouplerTap,
                        PhysicalHackingInterfaceId::ThunderboltPcieDmaBridge,
                        PhysicalHackingInterfaceId::TempestEmPowerSideChannelProbe,
                    ],
                    hardware_killswitches: true,
                    crypto_zeroize_deadman: true,
                    emp_faraday_chassis: true,
                    fab,
                };
            }
            _ => {}
        }
        self.sync_shared_workshop();
    }

    fn set_coded<T: CodedEnum>(slot: &mut T, raw: &str) {
        if let Some(v) = T::from_code_str(raw) {
            *slot = v;
        }
    }

    fn set_clamped<T: std::str::FromStr + PartialOrd + Copy>(
        slot: &mut T,
        raw: &str,
        min: T,
        max: T,
    ) {
        if let Ok(v) = raw.parse::<T>() {
            *slot = if v.partial_cmp(&min).is_none_or(|o| o.is_lt()) {
                min
            } else if v > max {
                max
            } else {
                v
            };
        }
    }

    fn toggle_coded_in_vec<T: CodedEnum + PartialEq>(vec: &mut Vec<T>, code: &str) {
        if let Some(item) = T::from_code_str(code) {
            if let Some(pos) = vec.iter().position(|x| *x == item) {
                vec.remove(pos);
            } else {
                vec.push(item);
            }
        }
    }

    /// Unified field setter driven by `window.satyaEquipUpdateField(field, value)`.
    pub fn update_field(&mut self, field: &str, value: &str) {
        let trimmed = value.trim();
        match field {
            // Shared fabrication controls
            "workshop" => {
                Self::set_coded(&mut self.fab.workshop, trimmed);
                self.sync_shared_workshop();
            }
            "complexity" => {
                Self::set_coded(&mut self.fab.complexity, trimmed);
                self.sync_shared_workshop();
            }
            "build_outcome" => {
                Self::set_coded(&mut self.fab.build_outcome, trimmed);
                self.sync_shared_workshop();
            }
            // Weapons
            "weapon_mode" => {
                self.firearm.mode = if trimmed == "anti_tank" {
                    EquipmentWeaponMode::AntiTank
                } else {
                    EquipmentWeaponMode::Firearm
                };
            }
            "weapon_name" => {
                if self.firearm.mode == EquipmentWeaponMode::AntiTank {
                    self.anti_tank.name = trimmed.to_string();
                } else {
                    self.firearm.name = trimmed.to_string();
                }
            }
            "weapon_size" => {
                if let Some(s) = WeaponPlatformSize::from_code_str(trimmed) {
                    self.apply_weapon_size_defaults(s);
                }
            }
            "weapon_caliber" => Self::set_coded(&mut self.firearm.caliber, trimmed),
            "weapon_bullet" => Self::set_coded(&mut self.firearm.bullet, trimmed),
            "weapon_handload_q" => {
                Self::set_clamped(&mut self.firearm.handload_q, trimmed, -1.5, 1.0)
            }
            "weapon_action" => Self::set_coded(&mut self.firearm.action, trimmed),
            "weapon_feed" => Self::set_coded(&mut self.firearm.feed, trimmed),
            "weapon_capacity" => Self::set_clamped(&mut self.firearm.capacity, trimmed, 1, 250),
            "weapon_barrel_cm" => {
                Self::set_clamped(&mut self.firearm.barrel_cm, trimmed, 4.0, 110.0)
            }
            "weapon_oal_cm" => Self::set_clamped(&mut self.firearm.oal_cm, trimmed, 12.0, 160.0),
            "weapon_unloaded_kg" => {
                Self::set_clamped(&mut self.firearm.unloaded_kg, trimmed, 0.4, 20.0)
            }
            "weapon_barrel_mount" => Self::set_coded(&mut self.firearm.barrel_mount, trimmed),
            "weapon_muzzle" => Self::set_coded(&mut self.firearm.muzzle, trimmed),
            "weapon_cog" => Self::set_coded(&mut self.firearm.cog, trimmed),
            "weapon_tau" => Self::set_clamped(&mut self.firearm.tau, trimmed, -1.5, 1.5),
            "weapon_barrel_q" => Self::set_clamped(&mut self.firearm.barrel_q, trimmed, -2.0, 1.5),
            "weapon_mfg_q" => Self::set_clamped(&mut self.firearm.mfg_q, trimmed, -2, 2),
            "weapon_eval_range_m" => {
                Self::set_clamped(&mut self.firearm.eval_range_m, trimmed, 1.0, 2_500.0)
            }
            "weapon_rail_system" => Self::set_coded(&mut self.firearm.rail_system, trimmed),
            "at_launcher" => Self::set_coded(&mut self.anti_tank.launcher, trimmed),
            "at_warhead" => Self::set_coded(&mut self.anti_tank.warhead, trimmed),
            "at_guidance" => Self::set_coded(&mut self.anti_tank.guidance, trimmed),
            // Drones
            "drone_name" => self.drone.name = trimmed.to_string(),
            "drone_chassis" => Self::set_coded(&mut self.drone.chassis, trimmed),
            "drone_optics" => Self::set_coded(&mut self.drone.optics, trimmed),
            "drone_control_link" => Self::set_coded(&mut self.drone.control_link, trimmed),
            "drone_rf_eccm" => Self::set_coded(&mut self.drone.rf_eccm_tier, trimmed),
            "drone_fiber_km" => {
                Self::set_clamped(&mut self.drone.fiber_spool_km, trimmed, 0.5, 20.0)
            }
            "drone_onboard_ai" => {
                self.drone.onboard_ai = if trimmed == "NONE" || trimmed.is_empty() {
                    None
                } else {
                    AiArchitectureParadigm::from_code_str(trimmed)
                };
            }
            "drone_powerplant" => Self::set_coded(&mut self.drone.powerplant, trimmed),
            "drone_cooling" => Self::set_coded(&mut self.drone.cooling, trimmed),
            "drone_actuator" => Self::set_coded(&mut self.drone.actuator, trimmed),
            "drone_extra_pr" => Self::set_clamped(&mut self.drone.extra_armor_pr, trimmed, 0, 4),
            // Comms / EW
            "ew_name" => self.comms_ew.name = trimmed.to_string(),
            "ew_role" => Self::set_coded(&mut self.comms_ew.primary_role, trimmed),
            "ew_emf" => Self::set_coded(&mut self.comms_ew.emf_medium, trimmed),
            "ew_range" => Self::set_coded(&mut self.comms_ew.range_band, trimmed),
            "ew_antenna" => Self::set_coded(&mut self.comms_ew.antenna, trimmed),
            "ew_power" => Self::set_clamped(&mut self.comms_ew.requested_ew_power, trimmed, 1, 6),
            "ew_eccm" => Self::set_coded(&mut self.comms_ew.eccm_hardening, trimmed),
            "ew_ai" => Self::set_coded(&mut self.comms_ew.ai_coprocessor, trimmed),
            "ew_crypto" => Self::set_coded(&mut self.comms_ew.crypto_suite, trimmed),
            "ew_battery_wh" => {
                Self::set_clamped(&mut self.comms_ew.battery_wh, trimmed, 10.0, 2_000.0)
            }
            // Portable Computing
            "cmp_name" => self.compute.name = trimmed.to_string(),
            "cmp_form_factor" => Self::set_coded(&mut self.compute.form_factor, trimmed),
            "cmp_accelerator" => Self::set_coded(&mut self.compute.accelerator, trimmed),
            "cmp_storage" => Self::set_coded(&mut self.compute.storage, trimmed),
            "cmp_aux_bat_wh" => {
                Self::set_clamped(&mut self.compute.aux_battery_wh, trimmed, 0.0, 1_500.0)
            }
            _ => {}
        }
    }

    /// Toggles multi-select accessory/module/interface items or boolean flags.
    pub fn toggle_option(&mut self, group: &str, code: &str) {
        match group {
            "weapon_accessory" => Self::toggle_coded_in_vec(&mut self.firearm.accessories, code),
            "drone_module" => Self::toggle_coded_in_vec(&mut self.drone.modules, code),
            "drone_flag" => {
                if code == "emp_hardened" {
                    self.drone.emp_hardened = !self.drone.emp_hardened;
                }
            }
            "ew_flag" => match code {
                "sniffer" => {
                    self.comms_ew.include_passive_sniffer = !self.comms_ew.include_passive_sniffer
                }
                "df_array" => self.comms_ew.include_df_array = !self.comms_ew.include_df_array,
                "active_jammer" => {
                    self.comms_ew.include_active_jammer = !self.comms_ew.include_active_jammer
                }
                "tempest" => self.comms_ew.tempest_shielded = !self.comms_ew.tempest_shielded,
                "rf_baffled" => {
                    self.comms_ew.rf_stealth_baffled = !self.comms_ew.rf_stealth_baffled
                }
                _ => {}
            },
            "cmp_interface" => Self::toggle_coded_in_vec(&mut self.compute.interfaces, code),
            "cmp_flag" => match code {
                "killswitches" => {
                    self.compute.hardware_killswitches = !self.compute.hardware_killswitches
                }
                "zeroize" => {
                    self.compute.crypto_zeroize_deadman = !self.compute.crypto_zeroize_deadman
                }
                "emp" => self.compute.emp_faraday_chassis = !self.compute.emp_faraday_chassis,
                _ => {}
            },
            _ => {}
        }
    }

    /// Appends the currently built equipment item to `sheet.custom_items` and assigns its default carry slot.
    pub fn add_current_to_character_sheet(&self, sheet: &mut CharacterSheetState) -> String {
        let sum = self.evaluate_active_summary();
        let trimmed = if sum.item_name.trim().is_empty() {
            "Custom Built Hardware"
        } else {
            sum.item_name.trim()
        };
        let base_slug = slugify_identifier(trimmed, "built-gear");
        sheet.push_custom_item(
            CustomCarriedItem {
                id: base_slug,
                name: trimmed.to_string(),
                category: sum.sheet_category.to_string(),
                unit_mass_kg: sum.mass_kg.clamp(0.0, 200.0),
                length_cm: sum.length_cm.clamp(5.0, 250.0),
                notes: format!(
                    "{} · ${} · {}",
                    sum.notes_summary, sum.cost_usd, sum.access_label
                ),
            },
            sum.default_slot,
        );
        trimmed.to_string()
    }

    /// Serializes the active blueprint & evaluated spec to formatted JSON for export.
    #[must_use]
    pub fn export_active_json(&self) -> (String, String) {
        #[derive(Serialize)]
        struct BlueprintEnvelope<B, E> {
            category: &'static str,
            blueprint: B,
            evaluation: E,
        }

        let summary = self.evaluate_active_summary();
        let file_stem = slugify_identifier(&summary.item_name, "satya-equipment");
        let filename = format!("{file_stem}.json");
        let json = match self.active_category {
            EquipmentBuilderCategory::Weapons => match self.firearm.mode {
                EquipmentWeaponMode::Firearm => {
                    let bp = self.firearm_blueprint();
                    let ev = evaluate_weapon_with_rail_accessories(
                        &bp,
                        self.firearm.size,
                        self.firearm.rail_system,
                        &self.firearm.accessories,
                        self.firearm.eval_range_m,
                    );
                    serde_json::to_string_pretty(&BlueprintEnvelope {
                        category: "weapon_firearm",
                        blueprint: bp,
                        evaluation: ev,
                    })
                    .unwrap_or_default()
                }
                EquipmentWeaponMode::AntiTank => {
                    let ev = evaluate_anti_tank_weapon_design(&self.anti_tank);
                    serde_json::to_string_pretty(&BlueprintEnvelope {
                        category: "weapon_anti_tank",
                        blueprint: &self.anti_tank,
                        evaluation: ev,
                    })
                    .unwrap_or_default()
                }
            },
            EquipmentBuilderCategory::Drones => {
                let ev = evaluate_custom_drone_design(&self.drone);
                serde_json::to_string_pretty(&BlueprintEnvelope {
                    category: "drone",
                    blueprint: &self.drone,
                    evaluation: ev,
                })
                .unwrap_or_default()
            }
            EquipmentBuilderCategory::CommsEw => {
                let ev = evaluate_comms_ew_system_design(&self.comms_ew);
                serde_json::to_string_pretty(&BlueprintEnvelope {
                    category: "comms_ew",
                    blueprint: &self.comms_ew,
                    evaluation: ev,
                })
                .unwrap_or_default()
            }
            EquipmentBuilderCategory::PortableComputing => {
                let ev = evaluate_portable_compute_design(&self.compute);
                serde_json::to_string_pretty(&BlueprintEnvelope {
                    category: "portable_computing",
                    blueprint: &self.compute,
                    evaluation: ev,
                })
                .unwrap_or_default()
            }
        };
        (filename, json)
    }
}


/// Synchronizes a [`CharacterWizardState`] snapshot into `sheet` (pure state transform).
pub fn apply_wizard_into_character_sheet(
    wizard: &CharacterWizardState,
    sheet: &mut CharacterSheetState,
) {
    let mut wiz = wizard.clone();
    wiz.sync_lifepath_skills();
    let baseline = compute_lifepath_baseline_from_config(
        &wiz.lifepath,
        &wiz.characteristics,
        &wiz.aptitudes,
    );
    let slug = slugify_identifier(&wiz.character_name, "custom-wizard");
    sheet.character_id = format!("char-{slug}");
    sheet.preset_id = "custom_wizard".to_string();
    sheet.character_name = wiz.character_name.clone();
    let arch = wiz
        .lifepath
        .faction_archetype
        .as_deref()
        .and_then(FactionArchetypeId::from_code_str);
    sheet.faction_id = arch.map(|a| a.faction().as_str().to_string());
    sheet.faction_archetype = arch
        .map(|a| a.as_str().to_string())
        .or_else(|| wiz.lifepath.faction_archetype.clone());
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
    sheet.lifepath_config_json = serde_json::to_string(&wiz.lifepath).ok();
    sheet.characteristics = wiz.characteristics.clone();
    sheet.aptitudes = wiz.aptitudes.clone();
    sheet.skills = wiz.skills.clone();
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

/// Formats the Anti-Cheat Verification Badge HTML (`VERIFIED_OFFICIAL`, `LEGAL_CUSTOM`, `TAMPERED_OR_OVER_BUDGET`).
#[must_use]
pub fn format_verification_badge_html(sheet: &CharacterSheetState) -> String {
    format_verification_badge_with_id_html(sheet, Some("char-sheet-verification-badge"))
}

/// Formats the Anti-Cheat Verification Badge HTML with an optional `id` attribute so multiple
/// placements in the same DOM never collide on `id="char-sheet-verification-badge"`.
#[must_use]
pub fn format_verification_badge_with_id_html(
    sheet: &CharacterSheetState,
    elem_id: Option<&str>,
) -> String {
    let id_attr = match elem_id {
        Some(id) => format!(r#" id="{}""#, escape_html(id)),
        None => String::new(),
    };
    match sheet.verification_status {
        CharacterVerificationStatus::VerifiedOfficial => format!(
            r#"<span{id_attr} class="pill pill-active" title="Server HMAC-SHA256 verified and all Satya Engine budgets/DAG gates passed">Verified Official · Satya Signed</span>"#
        ),
        CharacterVerificationStatus::LegalCustom => format!(
            r#"<span{id_attr} class="pill pill-iggy" title="All Satya Engine Characteristic, Aptitude, SP Ledger, and Skill DAG gates passed">Legal Custom · Engine Audited</span>"#
        ),
        CharacterVerificationStatus::TamperedOrOverBudget => {
            let reason = if sheet.audit_violations.is_empty() {
                "Failed anti-cheat audit".to_string()
            } else {
                escape_html(&sheet.audit_violations.join(" | "))
            };
            format!(
                r#"<span{id_attr} class="pill pill-danger" title="{reason}">Tampered / Over-Budget</span>"#
            )
        }
    }
}

/// Formats the Character Persistence Vault, `.satyachar` Export/Import, and Multimodal Assets panel.
#[must_use]
pub fn format_character_vault_and_assets_html(sheet: &CharacterSheetState) -> String {
    let badge_html = format_verification_badge_html(sheet);
    let saved_opts: String = if sheet.saved_vault_list.is_empty() {
        r#"<option value="">-- Click 'Refresh Vault' or 'Save to Vault' --</option>"#.to_string()
    } else {
        sheet
            .saved_vault_list
            .iter()
            .map(|c| {
                let sel = if c.character_id == sheet.character_id {
                    " selected"
                } else {
                    ""
                };
                let v_tag = match c.verification_status {
                    CharacterVerificationStatus::VerifiedOfficial => "Verified",
                    CharacterVerificationStatus::LegalCustom => "Legal Custom",
                    CharacterVerificationStatus::TamperedOrOverBudget => "Tampered/Over-Budget",
                };
                format!(
                    r#"<option value="{id}"{sel}>{name} ({role} · {v_tag})</option>"#,
                    id = escape_html(&c.character_id),
                    name = escape_html(&c.character_name),
                    role = escape_html(&c.callsign_or_role),
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let violations_html = if sheet.audit_violations.is_empty() {
        String::new()
    } else {
        let items: String = sheet
            .audit_violations
            .iter()
            .map(|v| format!("<li>{}</li>", escape_html(v)))
            .collect::<Vec<_>>()
            .join("");
        format!(
            r#"<div class="feedback-box feedback-error"><strong>Anti-Cheat Audit Findings:</strong><ul>{items}</ul></div>"#
        )
    };

    let local_path_note = sheet
        .local_satya_file_path
        .as_deref()
        .map(|p| {
            format!(
                r#"<span class="pill pill-iggy" title="Saved to local home folder">Local File: {}</span>"#,
                escape_html(p)
            )
        })
        .unwrap_or_default();

    let feedback_html = if sheet.vault_feedback.trim().is_empty() {
        String::new()
    } else {
        format!(
            r#"<div id="char-sheet-vault-feedback" class="stat-note">{}</div>"#,
            escape_html(&sheet.vault_feedback)
        )
    };

    let assets_rows: String = if sheet.assets.is_empty() {
        r#"<tr><td colspan="5" class="subtitle">No multimodal assets attached yet. Upload a character portrait (PNG/WebP), tactical token, backstory PDF, or 3D miniature (`.glb`).</td></tr>"#.to_string()
    } else {
        sheet
            .assets
            .iter()
            .map(|a| {
                let kind_lbl = match a.asset_kind {
                    CharacterAssetKind::PortraitImage => "Portrait Image",
                    CharacterAssetKind::TacticalToken => "Tactical Token",
                    CharacterAssetKind::DossierPdf => "Backstory / Dossier PDF",
                    CharacterAssetKind::Model3dGlb => "3D Miniature (.glb)",
                };
                let kb = (a.size_bytes as f64) / 1024.0;
                let sha_short = a.sha256_hex.chars().take(12).collect::<String>();
                let cid_js =
                    crate::html::escape_js_single_quoted_attr(&sheet.character_id);
                let aid_js = crate::html::escape_js_single_quoted_attr(&a.asset_id);
                let fname_js = crate::html::escape_js_single_quoted_attr(&a.filename);
                format!(
                    r#"<tr>
                        <td><span class="pill pill-iggy">{kind_lbl}</span></td>
                        <td><strong>{fname}</strong></td>
                        <td class="mono">{mime} · {kb:.1} KB</td>
                        <td class="mono">{sha_short}…</td>
                        <td><button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaOpenCharacterAsset('{cid_js}', '{aid_js}', '{fname_js}')">Open / Download</button></td>
                    </tr>"#,
                    fname = escape_html(&a.filename),
                    mime = escape_html(&a.mime_type),
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let is_bound = sheet.is_session_bound();
    let staged_pill_html = if is_bound {
        String::new()
    } else {
        format!(
            r#"<span class="pill pill-muted">Staged: {} · Not Bound to Active Session</span>"#,
            escape_html(&sheet.character_name)
        )
    };
    let close_btn_html = if is_bound {
        r#"<button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaCharSheetToggleVault()">Close Vault</button>"#
            .to_string()
    } else {
        String::new()
    };
    let bind_btn_class = if is_bound {
        "btn btn-sm btn-secondary"
    } else {
        "btn btn-sm btn-accent"
    };

    format!(
        r#"<section id="char-sheet-vault-bar" class="char-sheet-section" aria-label="Character Persistence Vault, .satyachar Export/Import &amp; Multimodal Assets">
            <div class="char-section-header">
                <div>
                    <h3>Character Vault</h3>
                </div>
                <div class="btn-row-compact">
                    {staged_pill_html}
                    {badge_html}
                    {local_path_note}
                    {close_btn_html}
                </div>
            </div>

            {violations_html}

            <div class="char-tables-two-col">
                <div class="char-table-card">
                    <div class="char-table-title">
                        <span>Save, Export &amp; Import</span>
                        <span class="pill pill-muted">CharacterSheet v5 · CRC-64-AVRO + HMAC-SHA256</span>
                    </div>
                    <div class="model-controls-row">
                        <button type="button" id="char-sheet-save-vault-btn" class="btn btn-sm btn-accent" onclick="window.satyaCharSheetSaveToVault()">
                            Save to Vault &amp; ~/Satya
                        </button>
                        <button type="button" id="char-sheet-export-btn" class="btn btn-sm btn-secondary" onclick="window.satyaCharSheetExportFile()">
                            Export .satyachar File…
                        </button>
                        <button type="button" id="char-sheet-bind-session-btn" class="{bind_btn_class}" onclick="window.satyaCharSheetBindSession()">
                            Bind to Active Session
                        </button>
                    </div>
                    <div class="model-controls-row">
                        <label class="inline-label" for="char-sheet-import-file-input">
                            <span>Import <code>.satyachar</code> Bundle</span>
                            <input
                                id="char-sheet-import-file-input"
                                type="file"
                                accept=".satyachar,.bin,application/octet-stream"
                                onchange="window.satyaCharSheetImportFile()"
                            />
                        </label>
                    </div>
                    <div class="model-controls-row">
                        <label class="inline-label" for="char-sheet-vault-select">
                            <span>Saved Vault Characters</span>
                            <select id="char-sheet-vault-select">{saved_opts}</select>
                        </label>
                        <button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaCharSheetLoadSaved('')">Load &amp; Bind</button>
                        <button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaCharSheetRefreshVault()">Refresh Vault</button>
                    </div>
                    {feedback_html}
                </div>

                <div class="char-table-card">
                    <div class="char-table-title">
                        <span>Character Assets</span>
                        <span class="pill pill-muted">{asset_count} Attached</span>
                    </div>
                    <div class="model-controls-row">
                        <label class="inline-label" for="char-asset-kind-select">
                            <span>Asset Type</span>
                            <select id="char-asset-kind-select">
                                <option value="PORTRAIT_IMAGE">Portrait Image (PNG / WebP / JPEG)</option>
                                <option value="TACTICAL_TOKEN">Tactical Map Token (PNG / WebP)</option>
                                <option value="DOSSIER_PDF">Backstory / Character Dossier (PDF)</option>
                                <option value="MODEL_3D_GLB">3D Character Miniature (.glb)</option>
                            </select>
                        </label>
                        <input
                            id="char-asset-file-input"
                            type="file"
                            accept="image/*,application/pdf,.glb,.gltf"
                        />
                        <button type="button" class="btn btn-sm btn-accent" onclick="window.satyaCharSheetUploadAsset()">
                            + Upload Asset
                        </button>
                    </div>
                    <div class="char-table-scroll">
                        <table id="char-sheet-assets-table" class="char-data-table">
                            <thead>
                                <tr>
                                    <th>Type</th>
                                    <th>Filename</th>
                                    <th>Format &amp; Size</th>
                                    <th>SHA-256</th>
                                    <th>Action</th>
                                </tr>
                            </thead>
                            <tbody>{assets_rows}</tbody>
                        </table>
                    </div>
                </div>
            </div>
        </section>"#,
        asset_count = sheet.assets.len(),
    )
}
