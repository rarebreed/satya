//! Pure `CharacterSheetState` <-> [`satya_schema::CharacterSheetRecord`] conversion, anti-cheat
//! legality audit synchronization, and offline `.satyachar` Avro binary framing helpers.
//!
//! Extracted from [`crate::wasm_client::character_sheet_vault`] so record serialization,
//! `lifepath_config_json` round-tripping, and CRC-64-AVRO `.satyachar` binary encoding/decoding
//! are host-testable without browser `web-sys` APIs.

use crate::wasm_client::character_sheet::{
    AnatomicalZoneState, BoneFractureStatus, CarryPlacementState, CharacterSheetState,
    CustomCarriedItem,
};
use satya_engine::{
    AcuteMentalTraumaTier, ArmorProfileId, CarrySlotKind, CodedEnum, HemorrhageGrade,
    HitLocationId, LoadBearingRigId, MeleeWeaponId, MoraleState, PhysiologicalStatusCondition,
    SkillAccessTier, SocialWoundKind, aptitudes_from_record, aptitudes_to_record,
    characteristics_from_record, characteristics_to_record, verify_character_sheet_legality,
};
use satya_schema::{
    AnatomicalZoneRecord, CarriedEquipmentRecord, CharacterEventType, CharacterSheetEvent,
    CharacterSheetRecord, CharacterVerificationStatus, Participant, SchemaRegistry, SessionMode,
    SessionRole, subjects,
};

impl CharacterSheetState {
    /// Converts this live [`CharacterSheetState`] into the canonical [`CharacterSheetRecord`] for
    /// SQLite storage, `.satyachar` binary framing, and Apache Iggy `character-sheets` ingestion.
    #[must_use]
    pub fn to_character_sheet_record(&self, owner_user_id: &str) -> CharacterSheetRecord {
        let hit_zones = self
            .hit_zones
            .iter()
            .map(|z| AnatomicalZoneRecord {
                location_code: format!("ZONE_{}", z.location as usize),
                wound_tier: i32::from(z.wound_tier),
                bone_status: z.bone_status.code().to_string(),
                bleed_grade: z.bleed_grade.grade_number(),
            })
            .collect();

        let mut carried_equipment = Vec::new();
        let push_placement = |out: &mut Vec<CarriedEquipmentRecord>,
                              item_kind: &str,
                              item_id: &str,
                              key: &str| {
            let p = self.carry_placements.get(key);
            out.push(CarriedEquipmentRecord {
                item_kind: item_kind.to_string(),
                item_id: item_id.to_string(),
                carry_slot: p
                    .map(|x| x.slot.code().to_string())
                    .unwrap_or_else(|| CarrySlotKind::CargoPantPocket.code().to_string()),
                container_id: p.and_then(|x| x.container.map(|c| c.code().to_string())),
                quantity: p.map_or(1, |x| x.quantity.max(1) as i32),
                custom_name: None,
                custom_mass_grams: None,
                notes: p
                    .map(|x| x.notes.trim())
                    .filter(|s| !s.is_empty())
                    .map(str::to_string),
            });
        };
        for r_id in &self.equipped_ranged_ids {
            push_placement(&mut carried_equipment, "RANGED", r_id, &format!("ranged:{r_id}"));
        }
        for &m_id in &self.equipped_melee {
            let idx_str = format!("{}", m_id as usize);
            push_placement(
                &mut carried_equipment,
                "MELEE",
                &idx_str,
                &format!("melee:{idx_str}"),
            );
        }
        for &a_id in &self.equipped_armor {
            let idx_str = format!("{}", a_id as usize);
            push_placement(
                &mut carried_equipment,
                "ARMOR",
                &idx_str,
                &format!("armor:{idx_str}"),
            );
        }
        for g in &self.field_gear {
            push_placement(
                &mut carried_equipment,
                "GEAR",
                &g.id,
                &format!("gear:{}", g.id),
            );
        }
        for c_item in &self.custom_items {
            let key = format!("custom:{}", c_item.id);
            let p = self.carry_placements.get(&key);
            carried_equipment.push(CarriedEquipmentRecord {
                item_kind: "CUSTOM".to_string(),
                item_id: c_item.id.clone(),
                carry_slot: p
                    .map(|x| x.slot.code().to_string())
                    .unwrap_or_else(|| CarrySlotKind::CargoPantPocket.code().to_string()),
                container_id: p.and_then(|x| x.container.map(|c| c.code().to_string())),
                quantity: p.map_or(1, |x| x.quantity.max(1) as i32),
                custom_name: Some(c_item.name.clone()),
                custom_mass_grams: Some((c_item.unit_mass_kg * 1000.0).round() as i32),
                notes: (!c_item.notes.trim().is_empty()).then(|| c_item.notes.clone()),
            });
        }

        let mut rec = CharacterSheetRecord {
            character_id: if self.character_id.trim().is_empty() {
                format!("char-{}", self.preset_id)
            } else {
                self.character_id.clone()
            },
            owner_user_id: owner_user_id.to_string(),
            version: 1,
            character_name: self.character_name.clone(),
            callsign_or_role: self.callsign_or_role.clone(),
            age_years: self.age_years as i32,
            origin_label: self.origin_label.clone(),
            campaign_sqm: i32::from(self.campaign_sqm),
            institutional_status: i32::from(self.institutional_status),
            street_cred: i32::from(self.street_cred),
            debt_tier: i32::from(self.debt_tier.as_u8()),
            operational_heat: i32::from(self.operational_heat),
            granted_access_tags: self
                .granted_access_tags
                .iter()
                .map(|t| t.as_str().to_string())
                .collect(),
            stage_history: self.stage_history.clone(),
            faction_id: self.faction_id.clone(),
            faction_archetype: self.faction_archetype.clone(),
            characteristics: characteristics_to_record(&self.characteristics),
            aptitudes: aptitudes_to_record(&self.aptitudes),
            skills: self
                .skills
                .iter()
                .map(|(k, &v)| (k.clone(), v as i32))
                .collect(),
            equipped_ranged_ids: self.equipped_ranged_ids.clone(),
            equipped_melee_codes: self
                .equipped_melee
                .iter()
                .map(|&m| format!("{}", m as usize))
                .collect(),
            equipped_armor_codes: self
                .equipped_armor
                .iter()
                .map(|&a| format!("{}", a as usize))
                .collect(),
            field_gear_ids: self.field_gear.iter().map(|g| g.id.clone()).collect(),
            load_bearing_ids: self
                .load_bearing_rigs
                .iter()
                .map(|r| r.code().to_string())
                .collect(),
            carried_equipment,
            hit_zones,
            fatigue_level: self.fatigue_level,
            exertion_marks: self.exertion_marks,
            wound_shock_index: self.wound_shock_index,
            blood_units_lost: self.blood_units_lost,
            active_status_conditions: self
                .active_status_conditions
                .iter()
                .map(|&c| c.code().to_string())
                .collect(),
            morale_state: self.morale_state.as_str().to_string(),
            mental_trauma: self.mental_trauma.map(|mt| mt.code().to_string()),
            social_composure_lost: self.social_composure_lost,
            social_wound: self.social_wound.map(|sw| sw.code().to_string()),
            psyche_drift_marks: self.psyche_drift_marks,
            notes: Some(self.notes.clone()),
            lifepath_config_json: self.lifepath_config_json.clone(),
            assets: self.assets.clone(),
            verification_status: self.verification_status,
            sp_budget_valid: true,
            dag_prereqs_valid: true,
            audit_violations: self.audit_violations.clone(),
            content_sha256: String::new(),
            server_signature_hex: None,
            updated_at_us: 0,
        };
        let audit = verify_character_sheet_legality(&rec);
        rec.sp_budget_valid = audit.sp_budget_valid;
        rec.dag_prereqs_valid = audit.dag_prereqs_valid;
        rec.audit_violations = audit.violations;
        rec.verification_status = if !audit.is_legal {
            CharacterVerificationStatus::TamperedOrOverBudget
        } else if rec.server_signature_hex.is_some() {
            CharacterVerificationStatus::VerifiedOfficial
        } else {
            CharacterVerificationStatus::LegalCustom
        };
        rec
    }

    /// Hydrates this [`CharacterSheetState`] from an imported or vault-loaded [`CharacterSheetRecord`].
    pub fn apply_character_sheet_record(&mut self, rec: &CharacterSheetRecord) {
        self.character_id = rec.character_id.clone();
        self.preset_id = match rec.character_id.strip_prefix("char-") {
            Some(
                id @ ("sara_valkyrie" | "mateo_vance" | "priya_nair" | "amara_okafor"
                | "linnea_cho"),
            ) => id.to_string(),
            _ => "custom_wizard".to_string(),
        };
        self.character_name = rec.character_name.clone();
        self.callsign_or_role = rec.callsign_or_role.clone();
        self.age_years = rec.age_years.max(1) as u32;
        self.origin_label = rec.origin_label.clone();
        self.campaign_sqm = rec.campaign_sqm.clamp(0, 10) as u8;
        self.institutional_status = rec.institutional_status.clamp(1, 10) as u8;
        self.street_cred = rec.street_cred.clamp(0, 5) as u8;
        self.debt_tier = satya_engine::DebtTier::from_u8(rec.debt_tier.clamp(0, 3) as u8);
        self.operational_heat = rec.operational_heat.clamp(0, 10) as u8;
        self.granted_access_tags = rec
            .granted_access_tags
            .iter()
            .filter_map(|c| SkillAccessTier::from_code_str(c))
            .collect();
        self.stage_history = rec.stage_history.clone();
        self.faction_id = rec.faction_id.clone();
        self.faction_archetype = rec.faction_archetype.clone();
        self.characteristics = characteristics_from_record(&rec.characteristics);
        self.aptitudes = aptitudes_from_record(&rec.aptitudes);
        self.skills = rec
            .skills
            .iter()
            .map(|(k, &v)| (k.clone(), v.max(0) as usize))
            .collect();
        self.equipped_ranged_ids = rec.equipped_ranged_ids.clone();
        self.equipped_melee = rec
            .equipped_melee_codes
            .iter()
            .filter_map(|c| {
                c.parse::<usize>()
                    .ok()
                    .and_then(|idx| MeleeWeaponId::ALL.get(idx).copied())
            })
            .collect();
        self.equipped_armor = rec
            .equipped_armor_codes
            .iter()
            .filter_map(|c| {
                c.parse::<usize>()
                    .ok()
                    .and_then(|idx| ArmorProfileId::ALL.get(idx).copied())
            })
            .collect();
        let gear_refs: Vec<&str> = rec.field_gear_ids.iter().map(String::as_str).collect();
        self.field_gear = Self::gear_from_ids(&gear_refs);
        self.load_bearing_rigs = rec
            .load_bearing_ids
            .iter()
            .filter_map(|c| LoadBearingRigId::from_code_str(c))
            .collect();
        self.carry_placements.clear();
        self.custom_items.clear();
        self.selected_equip_zone = None;
        self.equip_zone_filter_tables = false;
        for ce in &rec.carried_equipment {
            let slot = CarrySlotKind::from_code_str(&ce.carry_slot)
                .unwrap_or(CarrySlotKind::CargoPantPocket);
            let container = ce
                .container_id
                .as_deref()
                .and_then(LoadBearingRigId::from_code_str);
            let mut placement = CarryPlacementState::new(slot, container);
            placement.quantity = ce.quantity.clamp(1, 99) as u32;
            placement.notes = ce.notes.clone().unwrap_or_default();
            let key = match ce.item_kind.trim().to_ascii_uppercase().as_str() {
                "RANGED" => format!("ranged:{}", ce.item_id),
                "MELEE" => format!("melee:{}", ce.item_id),
                "ARMOR" => format!("armor:{}", ce.item_id),
                "GEAR" => format!("gear:{}", ce.item_id),
                "CUSTOM" => {
                    self.custom_items.push(CustomCarriedItem {
                        id: ce.item_id.clone(),
                        name: ce
                            .custom_name
                            .clone()
                            .unwrap_or_else(|| ce.item_id.clone()),
                        category: "Custom".to_string(),
                        unit_mass_kg: f64::from(ce.custom_mass_grams.unwrap_or(100).max(0))
                            / 1000.0,
                        length_cm: 16.0,
                        notes: ce.notes.clone().unwrap_or_default(),
                    });
                    format!("custom:{}", ce.item_id)
                }
                _ => continue,
            };
            self.carry_placements.insert(key, placement);
        }
        self.ensure_default_carry_placements();
        self.notes = rec.notes.clone().unwrap_or_default();
        self.lifepath_config_json = rec.lifepath_config_json.clone();
        self.verification_status = rec.verification_status;
        self.audit_violations = rec.audit_violations.clone();
        self.assets = rec.assets.clone();

        self.fatigue_level = rec.fatigue_level.clamp(0, 5);
        self.exertion_marks = rec.exertion_marks.max(0);
        self.wound_shock_index = rec.wound_shock_index.clamp(0, 5);
        self.blood_units_lost = rec.blood_units_lost.clamp(0.0, 10.0);
        if let Some(m) = MoraleState::from_code_str(&rec.morale_state) {
            self.morale_state = m;
        }
        self.mental_trauma = rec
            .mental_trauma
            .as_deref()
            .and_then(AcuteMentalTraumaTier::from_code_str);
        self.social_composure_lost = rec.social_composure_lost.max(0);
        self.social_wound = rec
            .social_wound
            .as_deref()
            .and_then(SocialWoundKind::from_code_str);
        self.psyche_drift_marks = rec.psyche_drift_marks.clamp(0, 10);
        self.active_status_conditions = rec
            .active_status_conditions
            .iter()
            .filter_map(|c| PhysiologicalStatusCondition::from_code_str(c))
            .collect();

        self.hit_zones = HitLocationId::ALL.map(AnatomicalZoneState::new_healthy);
        for (idx, z_rec) in rec.hit_zones.iter().enumerate() {
            let target_idx = z_rec
                .location_code
                .strip_prefix("ZONE_")
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(idx);
            if let Some(zone) = self.hit_zones.get_mut(target_idx) {
                zone.wound_tier = z_rec.wound_tier.clamp(0, 5) as u8;
                zone.bone_status = BoneFractureStatus::from_code(&z_rec.bone_status);
                zone.bleed_grade = HemorrhageGrade::from_grade_number(z_rec.bleed_grade);
            }
        }
    }
}

/// Encodes a [`CharacterSheetRecord`] into a framed `.satyachar` Avro binary payload
/// (`Schema ID 13`, `v3` CRC-64-AVRO single-object framing) for offline local export.
pub fn encode_offline_satyachar_bytes(
    record: &CharacterSheetRecord,
    session_id: Option<&str>,
) -> Result<Vec<u8>, String> {
    let registry = SchemaRegistry::new_with_builtin_schemas().map_err(|e| e.to_string())?;
    let sid = session_id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("local-export");
    let metadata = registry
        .build_metadata(1, subjects::CHARACTER_SHEET, 4, sid, SessionMode::Ttrpg)
        .map_err(|e| e.to_string())?;
    let mut actor = Participant::human(
        &record.owner_user_id,
        &record.owner_user_id,
        &record.character_name,
        SessionRole::Player,
    );
    actor.character_id = Some(record.character_id.clone());
    let event = CharacterSheetEvent {
        metadata,
        character_event_type: CharacterEventType::CharacterExported,
        actor,
        character: record.clone(),
    };
    registry
        .encode_framed(subjects::CHARACTER_SHEET, 4, &event)
        .map_err(|e| e.to_string())
}

/// Decodes a framed `.satyachar` Avro binary payload and runs [`verify_character_sheet_legality`]
/// anti-cheat validation on the embedded [`CharacterSheetRecord`].
pub fn decode_offline_satyachar_bytes(bytes: &[u8]) -> Result<CharacterSheetRecord, String> {
    let registry = SchemaRegistry::new_with_builtin_schemas().map_err(|e| e.to_string())?;
    let (_, event) = registry
        .decode_framed::<CharacterSheetEvent>(bytes, None)
        .map_err(|e| e.to_string())?;
    let mut rec = event.character;
    let report = verify_character_sheet_legality(&rec);
    rec.sp_budget_valid = report.sp_budget_valid;
    rec.dag_prereqs_valid = report.dag_prereqs_valid;
    rec.audit_violations = report.violations;
    rec.verification_status = if report.is_legal {
        CharacterVerificationStatus::LegalCustom
    } else {
        CharacterVerificationStatus::TamperedOrOverBudget
    };
    Ok(rec)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wasm_client::character_sheet::apply_wizard_to_character_sheet;
    use crate::wasm_client::state::SatyaWasmState;

    #[test]
    fn test_character_sheet_bleed_progression_and_exertion_rollover() {
        let mut sheet = CharacterSheetState::from_preset("mateo_vance");
        assert_eq!(sheet.blood_units_lost, 0.0);
        assert_eq!(sheet.fatigue_level, 0);
        assert_eq!(sheet.exertion_marks, 0);

        // Apply Grade 4 Arterial Severance (1.0 Unit per 4 Ticks) to Thigh/Femoral and advance +20t
        let thigh_idx = HitLocationId::ThighFemur as usize;
        sheet.apply_zone_mutation(thigh_idx, "bleed_grade", "4");
        assert_eq!(
            sheet.hit_zones[thigh_idx].bleed_grade,
            HemorrhageGrade::Grade4ArterialSeverance
        );
        sheet.apply_status_mutation("advance_bleed_ticks", "20");
        assert!((sheet.blood_units_lost - 5.0).abs() < 1e-6);

        sheet.apply_zone_mutation(0, "stabilize_bleeds", "");
        assert!(sheet.active_bleeds().is_empty());
        sheet.apply_zone_mutation(0, "clear_all", "");
        assert_eq!(sheet.blood_units_lost, 0.0);

        // Accumulate FT + 2 exertion marks -> rolls over into +1 Fatigue Level with 2 remaining marks
        let ft = sheet
            .characteristics
            .compute_derived(0)
            .ft_fatigue_threshold;
        sheet.apply_status_mutation("exertion_delta", &(ft + 2).to_string());
        assert_eq!(sheet.fatigue_level, 1);
        assert_eq!(sheet.exertion_marks, 2);

        // Social wound canonical delta_int check (Doubt = +1, Strain = +2, Cognitive Dissonance = +4)
        let base_dint = sheet.compute_combined_condition_impact().delta_int;
        sheet.apply_status_mutation("social_wound", "DOUBT");
        assert_eq!(
            sheet.compute_combined_condition_impact().delta_int,
            base_dint + 1
        );
        sheet.apply_status_mutation("social_wound", "DISSONANCE");
        assert_eq!(
            sheet.compute_combined_condition_impact().delta_int,
            base_dint + 4
        );
    }

    #[test]
    fn test_character_sheet_equipment_mutations_update_encumbrance() {
        let mut sheet = CharacterSheetState::from_preset("priya_nair");
        let base_mass_kg = sheet.compute_encumbrance().raw_carried_mass_kg;

        // Benelli M4 (4.25 kg) + Riot Shield/Staff idx 5 (3.40 kg) + EVA Thruster Pack (4.50 kg) = +12.15 kg
        sheet.apply_equipment_mutation("add_ranged", "benelli_m4_12ga");
        sheet.apply_equipment_mutation("add_melee", "5");
        sheet.apply_equipment_mutation("add_gear", "eva_mag_thruster_pack");
        let loaded_mass_kg = sheet.compute_encumbrance().raw_carried_mass_kg;
        assert!((loaded_mass_kg - (base_mass_kg + 12.15)).abs() < 1e-6);

        // Removing the same three items restores exact baseline carried mass
        sheet.apply_equipment_mutation("remove_ranged", "benelli_m4_12ga");
        sheet.apply_equipment_mutation("remove_melee", "5");
        sheet.apply_equipment_mutation("remove_gear", "eva_mag_thruster_pack");
        assert!((sheet.compute_encumbrance().raw_carried_mass_kg - base_mass_kg).abs() < 1e-6);
    }

    #[test]
    fn test_wizard_handoff_lifepath_json_and_offline_satyachar_roundtrip() {
        let mut st = SatyaWasmState::default();
        st.wizard.character_name = "Kira \"Ghost\" Solis!".to_string();
        apply_wizard_to_character_sheet(&mut st);

        assert_eq!(st.character_sheet.character_id, "char-kira-ghost-solis");
        let lp_json = st
            .character_sheet
            .lifepath_config_json
            .clone()
            .expect("apply_wizard_to_character_sheet must serialize lifepath_config_json");
        assert!(lp_json.contains("origin_roll_2d20"));

        st.character_sheet
            .apply_status_mutation("toggle_condition", "TINNITUS");
        st.character_sheet
            .apply_status_mutation("mental_trauma", "TIER_2");
        st.character_sheet.characteristics.sav = 13;
        st.character_sheet.characteristics.bea = 14;
        st.character_sheet.characteristics.wrm = 12;
        st.character_sheet.institutional_status = 7;
        st.character_sheet.street_cred = 3;
        st.character_sheet.debt_tier = satya_engine::DebtTier::Heavy;

        let record = st.character_sheet.to_character_sheet_record("usr-kira");
        assert_eq!(
            record.lifepath_config_json.as_deref(),
            Some(lp_json.as_str())
        );

        let bytes = encode_offline_satyachar_bytes(&record, Some("sess-offline-1"))
            .expect("offline .satyachar encode must succeed");
        assert!(!bytes.is_empty());

        let decoded =
            decode_offline_satyachar_bytes(&bytes).expect("offline .satyachar decode must succeed");
        assert_eq!(decoded.character_name, "Kira \"Ghost\" Solis!");
        assert_eq!(decoded.characteristics.sav, 13);
        assert_eq!(decoded.characteristics.bea, 14);
        assert_eq!(decoded.characteristics.wrm, 12);
        assert_eq!(decoded.institutional_status, 7);
        assert_eq!(decoded.street_cred, 3);
        assert_eq!(decoded.debt_tier, 2);
        assert_eq!(
            decoded.lifepath_config_json.as_deref(),
            Some(lp_json.as_str())
        );
        assert_eq!(
            decoded.verification_status,
            CharacterVerificationStatus::LegalCustom
        );

        let mut restored = CharacterSheetState::default();
        restored.apply_character_sheet_record(&decoded);
        assert_eq!(restored.character_id, "char-kira-ghost-solis");
        assert_eq!(restored.characteristics.bea, 14);
        assert_eq!(restored.institutional_status, 7);
        assert_eq!(restored.street_cred, 3);
        assert_eq!(restored.debt_tier, satya_engine::DebtTier::Heavy);
        assert_eq!(
            restored.lifepath_config_json.as_deref(),
            Some(lp_json.as_str())
        );
        assert_eq!(
            restored.active_status_conditions,
            vec![PhysiologicalStatusCondition::Tinnitus]
        );
        assert_eq!(
            restored.mental_trauma,
            Some(AcuteMentalTraumaTier::Tier2PanicFightOrFlight)
        );
    }

    #[test]
    fn test_v4_equipment_carry_holsters_packs_and_custom_items_roundtrip() {
        let mut sheet = CharacterSheetState::from_preset("mateo_vance");
        sheet.apply_equipment_mutation("add_rig", "TOP_LOAD_RUCKSACK_55L");
        sheet.apply_carry_mutation(
            "ranged:sig_p320_9mm",
            "slot",
            "HOLSTER_DROP_LEG_THIGH",
        );
        sheet.apply_carry_mutation(
            "gear:ammo_rifle_3mags_intermediate",
            "qty_delta",
            "1",
        );
        sheet.add_custom_item(
            "Encrypted Dead-Drop Drive",
            0.35,
            "PACK_DEEP_BURIED",
            "TOP_LOAD_RUCKSACK_55L",
            "Air-gapped NVMe vault",
        );
        let summary = sheet.compute_loadout_summary();
        assert!(summary.has_pack_to_drop);
        assert!(
            summary.post_pack_drop_encumbrance.raw_carried_mass_kg
                < summary.encumbrance.raw_carried_mass_kg
        );

        let rec = sheet.to_character_sheet_record("usr-mateo");
        assert!(rec.load_bearing_ids.contains(&"TOP_LOAD_RUCKSACK_55L".to_string()));
        assert!(rec.carried_equipment.iter().any(|c| {
            c.item_kind == "CUSTOM"
                && c.custom_name.as_deref() == Some("Encrypted Dead-Drop Drive")
                && c.carry_slot == "PACK_DEEP_BURIED"
        }));

        let bytes = encode_offline_satyachar_bytes(&rec, Some("sess-v4"))
            .expect("v4 .satyachar encode must succeed");
        let decoded = decode_offline_satyachar_bytes(&bytes)
            .expect("v4 .satyachar decode must succeed");
        let mut restored = CharacterSheetState::default();
        restored.apply_character_sheet_record(&decoded);
        assert_eq!(restored.custom_items.len(), 1);
        assert_eq!(restored.custom_items[0].name, "Encrypted Dead-Drop Drive");
        assert_eq!(
            restored
                .carry_placements
                .get("ranged:sig_p320_9mm")
                .map(|p| p.slot),
            Some(CarrySlotKind::HolsterDropLegThigh)
        );
        assert_eq!(
            restored
                .carry_placements
                .get("gear:ammo_rifle_3mags_intermediate")
                .map(|p| p.quantity),
            Some(2)
        );
    }
}
