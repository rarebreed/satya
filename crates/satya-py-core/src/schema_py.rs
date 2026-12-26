//! Canonical PyO3 bindings for [`satya_schema`] & [`satya_config`] (`SchemaRegistry`,
//! flexible DTO normalization, typed Serde DTO validation, AI GM config/SSRF guards,
//! combat tracker patching, and core wire-enum code catalogs).

use std::collections::BTreeMap;
use std::path::PathBuf;

use pyo3::prelude::*;
use satya_config::{AiGmConfig, validate_provider_base_url_with_policy};
use satya_py_bridge::{
    PyJsonDict, PyJsonInput, define_wire_enum_registry, from_py_object, normalize_registry_key,
    parse_flexible_character_record, py_to_json_value, to_py_err, to_py_object,
};
use satya_schema::{
    AiGmTurnTriggerRequest, AnatomicalZoneRecord, CarriedEquipmentRecord, CharacterAptitudesRecord,
    CharacterAssetRef, CharacterCharacteristicsRecord, CharacterSheetRecord,
    CombatStance, CombatTrackerState, CombatantTickEntry, FactionClockRecord, GenerateNpcRequest,
    GmChatRequest, GmMapUpdateRequest, GmMemoryNoteRecord, GmRollRequest, GmSessionLogEntry,
    GmTrajectoryReportRequest, McpToolInvocationRecord, MoveMapTokenRequest, Participant,
    PiiFieldDescriptor, PlayerAiChatRequest, PlayerAiDoorRequest, PlayerAiRollRequest,
    RegisteredSchema, ScenarioDirectorConfig, SchemaRegistry, SessionNpcEntry, SessionWorldLedger,
    StepAiPlayerRequest, TokenPlacement, TokenVisualSpec, UpdateAiRallyRequest,
    UpdateCombatTrackerRequest, UpdateSessionNpcRequest, UpdateWorldLedgerRequest,
    UpsertGmMemoryRequest, is_campaign_default_id as schema_is_campaign_default_id,
};
use serde_json::Value;

fn find_avro_record_fields_in_value(
    node: &Value,
    target_name: Option<&str>,
    inherited_ns: Option<&str>,
) -> Option<Vec<String>> {
    match node {
        Value::Object(obj) => {
            let local_ns = obj
                .get("namespace")
                .and_then(Value::as_str)
                .or(inherited_ns);
            if let Some(ty) = obj.get("type") {
                if ty.as_str() == Some("record") {
                    let rec_name = obj.get("name").and_then(Value::as_str).unwrap_or("");
                    let full_name = match local_ns {
                        Some(ns) if !ns.is_empty() && !rec_name.is_empty() => {
                            format!("{ns}.{rec_name}")
                        }
                        _ => rec_name.to_string(),
                    };
                    let matches = match target_name {
                        None => true,
                        Some(want) => want == rec_name || want == full_name,
                    };
                    if matches && let Some(fields) = obj.get("fields").and_then(Value::as_array) {
                        return Some(
                            fields
                                .iter()
                                .filter_map(|f| {
                                    f.get("name").and_then(Value::as_str).map(str::to_string)
                                })
                                .collect(),
                        );
                    }
                    if let Some(fields) = obj.get("fields").and_then(Value::as_array) {
                        for field in fields {
                            if let Some(ft) = field.get("type")
                                && let Some(found) =
                                    find_avro_record_fields_in_value(ft, target_name, local_ns)
                            {
                                return Some(found);
                            }
                        }
                    }
                } else if let Some(found) =
                    find_avro_record_fields_in_value(ty, target_name, local_ns)
                {
                    return Some(found);
                }
            }
            for container_key in ["items", "values"] {
                if let Some(sub) = obj.get(container_key)
                    && let Some(found) =
                        find_avro_record_fields_in_value(sub, target_name, local_ns)
                {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(items) => {
            for item in items {
                if let Some(found) =
                    find_avro_record_fields_in_value(item, target_name, inherited_ns)
                {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

/// Python wrapper around [`satya_schema::SchemaRegistry`] providing `CRC-64-AVRO` fingerprinting,
/// Avro record inspection, and schema-driven GDPR PII manifest inspection.
#[pyclass(name = "SchemaRegistry")]
pub struct PySchemaRegistry {
    inner: SchemaRegistry,
}

impl PySchemaRegistry {
    fn lookup_schema(&self, subject_or_topic: &str, version: u16) -> PyResult<&RegisteredSchema> {
        if let Ok(reg) = self.inner.get_by_subject_version(subject_or_topic, version) {
            return Ok(reg);
        }
        let needle = subject_or_topic.trim();
        self.inner
            .all_schemas()
            .into_iter()
            .find(|r| {
                r.version == version
                    && (r.topic.eq_ignore_ascii_case(needle)
                        || r.subject.eq_ignore_ascii_case(needle))
            })
            .ok_or_else(|| {
                to_py_err(format!(
                    "Schema not found for subject or topic '{subject_or_topic}' version {version}"
                ))
            })
    }

    fn build_pii_manifest(&self) -> BTreeMap<String, Vec<PiiFieldDescriptor>> {
        let mut all_specs: BTreeMap<String, Vec<PiiFieldDescriptor>> = BTreeMap::new();
        for reg in self.inner.all_schemas() {
            let specs = reg.extract_pii_field_manifest();
            if !specs.is_empty() {
                all_specs.insert(format!("{}@v{}", reg.subject, reg.version), specs);
            }
        }
        all_specs
    }
}

#[pymethods]
impl PySchemaRegistry {
    /// Initializes a [`SchemaRegistry`] populated with all built-in Satya `.avsc` schemas.
    #[new]
    pub fn new() -> PyResult<Self> {
        let inner =
            SchemaRegistry::new_with_builtin_schemas().map_err(|e| to_py_err(e.to_string()))?;
        Ok(Self { inner })
    }

    /// Returns a list of `(subject, version, fingerprint_hex)` for all registered schemas.
    pub fn list_schemas(&self) -> Vec<(String, u16, String)> {
        let mut out: Vec<(String, u16, String)> = self
            .inner
            .all_schemas()
            .into_iter()
            .map(|s| (s.subject.clone(), s.version, s.fingerprint_hex()))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        out
    }

    /// Extracts all custom `satya.*` PII/GDPR field annotations across registered schemas as a JSON string.
    pub fn extract_pii_manifest(&self) -> PyResult<String> {
        serde_json::to_string_pretty(&self.build_pii_manifest()).map_err(|e| to_py_err(e.to_string()))
    }

    /// Extracts all custom `satya.*` PII/GDPR field annotations as a native Python dictionary.
    pub fn extract_pii_manifest_dict(&self, py: Python<'_>) -> PyResult<PyJsonDict> {
        to_py_object(py, &self.build_pii_manifest())
    }

    /// Returns the raw `.avsc` JSON string for `(subject, version)` (accepting either subject or topic name).
    #[pyo3(signature = (subject, version))]
    pub fn get_schema_json(&self, subject: &str, version: u16) -> PyResult<String> {
        Ok(self.lookup_schema(subject, version)?.raw_json.clone())
    }

    /// Extracts ordered field names for an Avro record inside `(subject, version)` (or the root record when `record_name` is omitted).
    #[pyo3(signature = (subject, version, record_name=None))]
    pub fn extract_record_fields(
        &self,
        subject: &str,
        version: u16,
        record_name: Option<&str>,
    ) -> PyResult<Vec<String>> {
        let reg = self.lookup_schema(subject, version)?;
        let root: Value = serde_json::from_str(&reg.raw_json)
            .map_err(|e| to_py_err(format!("Failed to parse Avro JSON for '{subject}': {e}")))?;
        let target = record_name.map(str::trim).filter(|s| !s.is_empty());
        find_avro_record_fields_in_value(&root, target, None).ok_or_else(|| {
            to_py_err(format!(
                "Avro record '{}' not found in '{subject}' v{version}",
                target.unwrap_or("<root>")
            ))
        })
    }
}

/// Normalizes a partial or full Python character mapping/JSON string into a canonical [`CharacterSheetRecord`] dict.
#[pyfunction]
#[pyo3(signature = (raw, index=0))]
pub fn normalize_character_sheet_record(
    py: Python<'_>,
    raw: PyJsonInput<'_>,
    index: usize,
) -> PyResult<PyJsonDict> {
    let val = py_to_json_value(&raw, "CharacterSheetRecord")?;
    let record = parse_flexible_character_record(val, index).map_err(to_py_err)?;
    to_py_object(py, &record)
}

/// Normalizes canonical or legacy combat stance strings into a canonical [`CombatStance`] code.
#[pyfunction]
#[pyo3(signature = (raw=None, default="STABILITY"))]
pub fn normalize_combat_stance(raw: Option<&str>, default: &str) -> PyResult<String> {
    let default_stance = CombatStance::from_code_str(default)
        .ok_or_else(|| to_py_err(format!("Unknown default combat stance '{default}'")))?;
    let Some(raw_str) = raw else {
        return Ok(default_stance.code().to_string());
    };
    let trimmed = raw_str.trim();
    if trimmed.is_empty() {
        return Ok(default_stance.code().to_string());
    }
    CombatStance::from_code_str(trimmed)
        .map(|s| s.code().to_string())
        .ok_or_else(|| {
            let valid: Vec<&str> = CombatStance::ALL.iter().map(|s| s.code()).collect();
            to_py_err(format!(
                "Unknown combat stance '{raw_str}'; expected one of: {}",
                valid.join(", ")
            ))
        })
}

/// Returns `true` when `entity_id` uses one of the built-in campaign-default ID prefixes.
#[pyfunction]
pub fn is_campaign_default_id(entity_id: &str) -> bool {
    schema_is_campaign_default_id(entity_id)
}

/// Applies an [`UpdateCombatTrackerRequest`] patch onto a [`CombatTrackerState`] dict cleanly.
#[pyfunction]
#[pyo3(signature = (tracker, patch))]
pub fn apply_combat_tracker_update(
    py: Python<'_>,
    tracker: PyJsonInput<'_>,
    patch: PyJsonInput<'_>,
) -> PyResult<PyJsonDict> {
    let mut state: CombatTrackerState = from_py_object(&tracker, "CombatTrackerState")?;
    let req: UpdateCombatTrackerRequest = from_py_object(&patch, "UpdateCombatTrackerRequest")?;
    if let Some(active) = req.combat_active {
        state.combat_active = active;
    }
    state.table.apply_patch(&req.table);
    if let Some(delta) = req.tick_delta {
        if delta <= 0 {
            state.round = 1;
            state.tick = 1;
            if req.combat_active.is_none() {
                state.combat_active = true;
            }
        } else {
            state.tick = state.tick.saturating_add(delta as u32);
            state.round = 1 + (state.tick / 20);
            state.combat_active = true;
        }
    }
    if let Some(ref eid) = req.entity_id {
        if let Some(entry) = state
            .combatants
            .iter_mut()
            .find(|c| c.entity_id == *eid || c.display_name.eq_ignore_ascii_case(eid))
        {
            if let Some(ref st) = req.active_stance {
                entry.active_stance = Some(st.clone());
            }
            if let Some(nt) = req.next_action_tick {
                entry.next_action_tick = nt.max(1);
            }
            if let Some(fat) = req.fatigue_level {
                entry.fatigue_level = fat.max(0);
            }
            if let Some(ws) = req.wound_shock {
                entry.wound_shock = ws.max(0);
            }
            if let Some(gx) = req.grid_x {
                entry.grid_x = Some(gx);
            }
            if let Some(gy) = req.grid_y {
                entry.grid_y = Some(gy);
            }
            if let Some(ref zl) = req.zone_label {
                entry.zone_label = Some(zl.clone());
            }
            entry.tactical.apply_patch_sanitized(&req.tactical);
            if let Some(crisis) = req.is_unoriented_crisis {
                entry.is_unoriented_crisis = crisis;
            }
            if let Some(br) = req.ranged_braced {
                entry.ranged_braced = br;
            }
            if let Some(ref engaged) = req.engaged_opponent_ids {
                entry.engaged_opponent_ids = engaged.clone();
            }
            if let Some(ref selected) = req.selected_target_ids {
                entry.selected_target_ids = selected.clone();
            }
        } else {
            let mut entry = CombatantTickEntry {
                entity_id: eid.clone(),
                display_name: eid.clone(),
                role_or_faction: "NPC".to_string(),
                ooda_score: 10,
                next_action_tick: req
                    .next_action_tick
                    .unwrap_or_else(|| state.tick.max(1))
                    .max(1),
                active_stance: req.active_stance.clone(),
                fatigue_level: req.fatigue_level.unwrap_or(0).max(0),
                wound_shock: req.wound_shock.unwrap_or(0).max(0),
                grid_x: req.grid_x,
                grid_y: req.grid_y,
                zone_label: req.zone_label.clone(),
                is_unoriented_crisis: req.is_unoriented_crisis.unwrap_or(false),
                ranged_braced: req.ranged_braced.unwrap_or(false),
                tactical: req.tactical.clone(),
                engaged_opponent_ids: req.engaged_opponent_ids.clone().unwrap_or_default(),
                selected_target_ids: req.selected_target_ids.clone().unwrap_or_default(),
                ..CombatantTickEntry::default()
            };
            entry.tactical.apply_patch_sanitized(&req.tactical);
            state.combatants.push(entry);
        }
    }
    to_py_object(py, &state)
}

/// Loads `config/ai.toml` (or `AiGmConfig::default()` if absent) using [`satya_config::AiGmConfig`].
#[pyfunction]
#[pyo3(signature = (path=None))]
pub fn load_ai_gm_config(py: Python<'_>, path: Option<&str>) -> PyResult<PyJsonDict> {
    let target = path
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("config").join("ai.toml"));
    let cfg = if target.exists() {
        AiGmConfig::load_from_file(&target).map_err(|e| {
            to_py_err(format!("Failed to parse {}: {e}", target.display()))
        })?
    } else {
        AiGmConfig::default()
    };
    to_py_object(py, &cfg)
}

/// Validates an LLM provider `base_url` against SSRF rules using [`satya_config::validate_provider_base_url_with_policy`],
/// returning `(is_custom_endpoint, normalized_url)`.
#[pyfunction]
#[pyo3(signature = (provider, raw_url, default_ollama_url="http://127.0.0.1:11434", allowed_provider_base_urls=None, allow_loopback_for_custom=true))]
pub fn validate_provider_base_url(
    provider: &str,
    raw_url: &str,
    default_ollama_url: &str,
    allowed_provider_base_urls: Option<Vec<String>>,
    allow_loopback_for_custom: bool,
) -> PyResult<(bool, String)> {
    let allowlist = allowed_provider_base_urls.unwrap_or_default();
    validate_provider_base_url_with_policy(
        provider,
        raw_url,
        default_ollama_url,
        &allowlist,
        allow_loopback_for_custom,
    )
    .map_err(to_py_err)
}

macro_rules! schema_dto_registry {
    (
        $( ($dto_name:literal, $Ty:ty $(=> $default:expr)?) ),+ $(,)?
    ) => {
        const SCHEMA_DTO_NAMES: &[&str] = &[
            $($dto_name,)+
        ];

        /// Returns a canonical default-populated Python dict for a supported [`satya_schema`] DTO struct.
        #[pyfunction]
        #[pyo3(signature = (dto_name))]
        pub fn schema_default_record(py: Python<'_>, dto_name: &str) -> PyResult<PyJsonDict> {
            let norm = normalize_registry_key(dto_name);
            $(
                $(
                    if norm == normalize_registry_key($dto_name) {
                        return to_py_object(py, &$default);
                    }
                )?
            )+
            Err(to_py_err(format!(
                "No default factory registered for schema DTO '{dto_name}'"
            )))
        }

        /// Strictly deserializes `payload` against the named [`satya_schema`] Rust DTO and returns the canonical dict.
        #[pyfunction]
        #[pyo3(signature = (dto_name, payload))]
        pub fn validate_schema_dto(
            py: Python<'_>,
            dto_name: &str,
            payload: PyJsonInput<'_>,
        ) -> PyResult<PyJsonDict> {
            let val = py_to_json_value(&payload, dto_name)?;
            let norm = normalize_registry_key(dto_name);
            $(
                if norm == normalize_registry_key($dto_name) {
                    let parsed: $Ty = serde_json::from_value(val)
                        .map_err(|e| to_py_err(format!("Invalid {dto_name}: {e}")))?;
                    return to_py_object(py, &parsed);
                }
            )+
            Err(to_py_err(format!(
                "Unknown schema DTO '{}'; expected one of: {}",
                dto_name,
                SCHEMA_DTO_NAMES.join(", ")
            )))
        }
    };
}

schema_dto_registry! {
    ("AiGmTurnTriggerRequest", AiGmTurnTriggerRequest => AiGmTurnTriggerRequest::default()),
    ("AnatomicalZoneRecord", AnatomicalZoneRecord),
    ("CarriedEquipmentRecord", CarriedEquipmentRecord),
    ("CharacterAptitudesRecord", CharacterAptitudesRecord => CharacterAptitudesRecord::default()),
    ("CharacterAssetRef", CharacterAssetRef),
    ("CharacterCharacteristicsRecord", CharacterCharacteristicsRecord => CharacterCharacteristicsRecord::default()),
    ("CharacterSheetRecord", CharacterSheetRecord => CharacterSheetRecord::default()),
    ("CombatTrackerState", CombatTrackerState => CombatTrackerState::default()),
    ("CombatantTickEntry", CombatantTickEntry),
    ("FactionClockRecord", FactionClockRecord),
    ("GenerateNpcRequest", GenerateNpcRequest),
    ("GmChatRequest", GmChatRequest),
    ("GmMapUpdateRequest", GmMapUpdateRequest => GmMapUpdateRequest::default()),
    ("GmMemoryNoteRecord", GmMemoryNoteRecord),
    ("GmRollRequest", GmRollRequest),
    ("GmSessionLogEntry", GmSessionLogEntry),
    ("GmTrajectoryReportRequest", GmTrajectoryReportRequest),
    ("McpToolInvocationRecord", McpToolInvocationRecord),
    ("MoveMapTokenRequest", MoveMapTokenRequest),
    ("Participant", Participant),
    ("PlayerAiChatRequest", PlayerAiChatRequest),
    ("PlayerAiDoorRequest", PlayerAiDoorRequest),
    ("PlayerAiRollRequest", PlayerAiRollRequest),
    ("ScenarioDirectorConfig", ScenarioDirectorConfig => ScenarioDirectorConfig::default()),
    ("SessionNpcEntry", SessionNpcEntry => SessionNpcEntry::default()),
    ("SessionWorldLedger", SessionWorldLedger),
    ("StepAiPlayerRequest", StepAiPlayerRequest => StepAiPlayerRequest::default()),
    ("TokenPlacement", TokenPlacement),
    ("TokenVisualSpec", TokenVisualSpec => TokenVisualSpec::default()),
    ("UpdateAiRallyRequest", UpdateAiRallyRequest => UpdateAiRallyRequest::default()),
    ("UpdateCombatTrackerRequest", UpdateCombatTrackerRequest => UpdateCombatTrackerRequest::default()),
    ("UpdateSessionNpcRequest", UpdateSessionNpcRequest => UpdateSessionNpcRequest::default()),
    ("UpdateWorldLedgerRequest", UpdateWorldLedgerRequest => UpdateWorldLedgerRequest::default()),
    ("UpsertGmMemoryRequest", UpsertGmMemoryRequest),
}

/// Returns the sorted list of canonical [`satya_schema`] DTO struct names supported by [`validate_schema_dto`].
#[pyfunction]
pub fn list_schema_dto_names() -> Vec<String> {
    SCHEMA_DTO_NAMES.iter().map(|s| (*s).to_string()).collect()
}

define_wire_enum_registry! {
    coded: [
        ("AccountRole", satya_schema::AccountRole),
        ("AcousticSurfaceKind", satya_engine::action_catalog_stealth::AcousticSurfaceKind),
        ("AcuteMentalTraumaTier", satya_engine::status_and_triage::AcuteMentalTraumaTier),
        ("AiArchitectureParadigm", satya_engine::robotics_and_ai_design::AiArchitectureParadigm),
        ("AiGmOperatingMode", satya_schema::AiGmOperatingMode),
        ("AiGmTurnStatus", satya_schema::AiGmTurnStatus),
        ("AiProviderKind", satya_schema::AiProviderKind),
        ("AiTurnTriggerKind", satya_schema::AiTurnTriggerKind),
        ("AlertnessLevel", satya_engine::action_catalog_stealth::AlertnessLevel),
        ("AmmoCaliberId", satya_engine::ballistics::AmmoCaliberId),
        ("AptitudeCode", satya_engine::characteristics::AptitudeCode),
        ("ArmorCoverageTier", satya_engine::engineering_design::ArmorCoverageTier),
        ("ArmorMaterialArchitecture", satya_engine::engineering_design::ArmorMaterialArchitecture),
        ("BeatPacingMode", satya_schema::BeatPacingMode),
        ("BlackMarketRestrictionClass", satya_engine::economy_gear::BlackMarketRestrictionClass),
        ("BotchRule", satya_engine::dice_probabilities::BotchRule),
        ("BulletConstructionKind", satya_engine::engineering_design::BulletConstructionKind),
        ("CanonicalActionId", satya_engine::action_catalog_stealth::CanonicalActionId),
        ("CareerSpecialty", satya_engine::lifepath_catalog::CareerSpecialty),
        ("CareerTermTrack", satya_engine::lifepath_catalog::CareerTermTrack),
        ("CarryMode", satya_engine::dice_probabilities::CarryMode),
        ("CascadeOutcomeKind", satya_engine::dice_probabilities::CascadeOutcomeKind),
        ("CenterDistanceMode", satya_engine::dice_pools::CenterDistanceMode),
        ("ChannelContext", satya_schema::ChannelContext),
        ("CharacterAssetKind", satya_schema::CharacterAssetKind),
        ("CharacterVerificationStatus", satya_schema::CharacterVerificationStatus),
        ("CharacteristicCode", satya_engine::characteristics::CharacteristicCode),
        ("ChassisHitZone", satya_engine::robotics_and_ai_design::ChassisHitZone),
        ("CombatBeatPolicy", satya_schema::CombatBeatPolicy),
        ("CombatDomain", satya_engine::combat_techniques::CombatDomain),
        ("CombatMoveCategory", satya_engine::combat_techniques::CombatMoveCategory),
        ("CombatMovementGait", satya_engine::environment_vehicles::CombatMovementGait),
        ("CombatPostureMode", satya_engine::melee_engagement::CombatPostureMode),
        ("CombatStance", satya_schema::CombatStance),
        ("CombatTechniqueId", satya_engine::combat_techniques::CombatTechniqueId),
        ("ContestedOutcomeKind", satya_engine::contested_cascade::ContestedOutcomeKind),
        ("ContestedTieRule", satya_engine::contested_cascade::ContestedTieRule),
        ("CoverGrade", satya_schema::CoverGrade),
        ("CoverIdentityTier", satya_engine::economy_gear::CoverIdentityTier),
        ("CyberAugmentId", satya_engine::robotics_and_ai_design::CyberAugmentId),
        ("DeliveryChannel", satya_schema::DeliveryChannel),
        ("DirectoryMembershipStatus", satya_schema::campaigns_dto::DirectoryMembershipStatus),
        ("DroneChassisClass", satya_engine::robotics_and_ai_design::DroneChassisClass),
        ("DroneModuleId", satya_engine::robotics_and_ai_design::DroneModuleId),
        ("EccmHardeningId", satya_engine::electronic_warfare::EccmHardeningId),
        ("EcmMethodId", satya_engine::electronic_warfare::EcmMethodId),
        ("EconomicTier", satya_schema::EconomicTier),
        ("EdgeSide", satya_schema::EdgeSide),
        ("EwHardwareRole", satya_engine::electronic_warfare::EwHardwareRole),
        ("ExplosiveOrdnanceId", satya_engine::explosives_and_arsenal::ExplosiveOrdnanceId),
        ("FieldDrugId", satya_engine::environmental_hazards::FieldDrugId),
        ("FormativeLifeEventId", satya_engine::lifepath_hobbies_events::FormativeLifeEventId),
        ("GmDocumentSource", satya_schema::GmDocumentSource),
        ("GmLookupSourceKind", satya_schema::GmLookupSourceKind),
        ("GmMemoryCategory", satya_schema::GmMemoryCategory),
        ("HemorrhageGrade", satya_engine::health_survival::HemorrhageGrade),
        ("HighSchoolTrack", satya_engine::lifepath_catalog::HighSchoolTrack),
        ("HitLocationId", satya_engine::health_survival::HitLocationId),
        ("IncidentSeverity", satya_schema::world_clocks_dto::IncidentSeverity),
        ("JoinRequestKind", satya_schema::JoinRequestKind),
        ("JoinRequestStatus", satya_schema::JoinRequestStatus),
        ("LogLevel", satya_schema::LogLevel),
        ("LoreVisibility", satya_schema::dto_gm_vault::LoreVisibility),
        ("MapContinuationDir", satya_schema::MapContinuationDir),
        ("MapScalePreset", satya_schema::MapScalePreset),
        ("MarginAggregation", satya_engine::dice_probabilities::MarginAggregation),
        ("MartialStyleId", satya_engine::martial_styles::MartialStyleId),
        ("MaterialClass", satya_schema::MaterialClass),
        ("McpServerTier", satya_schema::McpServerTier),
        ("MeleeChassisClass", satya_engine::engineering_design::MeleeChassisClass),
        ("MeleeErgonomicTuning", satya_engine::engineering_design::MeleeErgonomicTuning),
        ("MeleeMaterialGrade", satya_engine::engineering_design::MeleeMaterialGrade),
        ("MeleeWeaponId", satya_engine::combat::MeleeWeaponId),
        ("MilitaryServiceGrade", satya_engine::lifepath_catalog::MilitaryServiceGrade),
        ("MessageVisibility", satya_schema::MessageVisibility),
        ("MoraleState", satya_engine::combat::MoraleState),
        ("NetworkIntrusionPhase", satya_engine::electronic_warfare::NetworkIntrusionPhase),
        ("NonFirearmWeaponId", satya_engine::explosives_and_arsenal::NonFirearmWeaponId),
        ("ObserverAttentionState", satya_engine::action_catalog_stealth::ObserverAttentionState),
        ("OmnisearchScope", satya_schema::OmnisearchScope),
        ("OpeningTier", satya_engine::melee_engagement::OpeningTier),
        ("OperationalHeatTier", satya_engine::economy_gear::OperationalHeatTier),
        ("OutcomeTier", satya_schema::OutcomeTier),
        ("ParticipantKind", satya_schema::ParticipantKind),
        ("PersonalHobbyId", satya_engine::lifepath_hobbies_events::PersonalHobbyId),
        ("PhysiologicalStatusCondition", satya_engine::status_and_triage::PhysiologicalStatusCondition),
        ("PlanTier", satya_schema::PlanTier),
        ("ProjectClockComplexity", satya_engine::engineering_design::ProjectClockComplexity),
        ("PropKind", satya_schema::PropKind),
        ("PrototypeQuirkId", satya_engine::engineering_design::PrototypeQuirkId),
        ("PsycheTraitId", satya_engine::psyche_social::PsycheTraitId),
        ("RollResistanceMode", satya_schema::roll_rules::RollResistanceMode),
        ("RuralYouthArchetype", satya_engine::lifepath_catalog::RuralYouthArchetype),
        ("SafehouseTier", satya_engine::economy_gear::SafehouseTier),
        ("ScenarioDialId", satya_schema::ScenarioDialId),
        ("ScenarioFlowMode", satya_schema::ScenarioFlowMode),
        ("ScenarioPreset", satya_schema::ScenarioPreset),
        ("SessionMode", satya_schema::SessionMode),
        ("SessionRole", satya_schema::SessionRole),
        ("ShotgunLoadId", satya_engine::explosives_and_arsenal::ShotgunLoadId),
        ("SkillAccessTier", satya_engine::skills_trees::SkillAccessTier),
        ("SkillCategory", satya_engine::skills_trees::SkillCategory),
        ("SkillTreeId", satya_engine::skills_trees::SkillTreeId),
        ("SkillType", satya_engine::skills_trees::SkillType),
        ("SocialArenaKind", satya_engine::social_combat::SocialArenaKind),
        ("SocioeconomicClass", satya_engine::economy_gear::SocioeconomicClass),
        ("Stage4Path", satya_engine::lifepath_catalog::Stage4Path),
        ("StoreArchetype", satya_schema::StoreArchetype),
        ("StreetGangArchetype", satya_engine::lifepath_catalog::StreetGangArchetype),
        ("StylePillarId", satya_engine::martial_styles::StylePillarId),
        ("StylePillarTier", satya_engine::martial_styles::StylePillarTier),
        ("SubscriptionStatus", satya_schema::SubscriptionStatus),
        ("SurfaceFeatureKind", satya_schema::SurfaceFeatureKind),
        ("SurfaceShapeKind", satya_schema::SurfaceShapeKind),
        ("SurfaceTractionTier", satya_engine::environmental_hazards::SurfaceTractionTier),
        ("SurveillanceNodeKind", satya_schema::SurveillanceNodeKind),
        ("SyntheticMetabolicMode", satya_engine::robotics_and_ai_design::SyntheticMetabolicMode),
        ("TacticalOpticOrGearId", satya_engine::explosives_and_arsenal::TacticalOpticOrGearId),
        ("TacticalTileKind", satya_schema::TacticalTileKind),
        ("TokenFigurePreset", satya_schema::tactical_map_dto::TokenFigurePreset),
        ("TokenStanceKind", satya_schema::TokenStanceKind),
        ("ToolDependency", satya_engine::task_resolution::ToolDependency),
        ("ToolQualityTier", satya_engine::task_resolution::ToolQualityTier),
        ("TranscriptExportFormat", satya_schema::dto_gm_vault::TranscriptExportFormat),
        ("VehicleClass", satya_engine::environment_vehicles::VehicleClass),
        ("VehicleId", satya_engine::environment_vehicles::VehicleId),
        ("WallEdgeKind", satya_schema::WallEdgeKind),
        ("WeaponBalanceProfile", satya_engine::combat::WeaponBalanceProfile),
        ("WeaponDamageType", satya_engine::ranged_combat::WeaponDamageType),
        ("WeaponErgonomicFamily", satya_engine::combat::WeaponErgonomicFamily),
        ("WeaponFamiliarityStatus", satya_engine::combat::WeaponFamiliarityStatus),
        ("WeaponGripMode", satya_engine::combat::WeaponGripMode),
        ("WeaponRailSystemKind", satya_engine::engineering_design::WeaponRailSystemKind),
        ("WorkshopFacilityTier", satya_engine::engineering_design::WorkshopFacilityTier),
        ("WsTicketKind", satya_schema::WsTicketKind),
        ("ZoningContext", satya_schema::ZoningContext),
    ],
    custom: []
}

/// Registers [`PySchemaRegistry`], config/URL helpers, and `satya-schema` DTO helpers on `satya_py._core`.
pub fn register_schema_functions(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PySchemaRegistry>()?;
    m.add_function(wrap_pyfunction!(normalize_character_sheet_record, m)?)?;
    m.add_function(wrap_pyfunction!(normalize_combat_stance, m)?)?;
    m.add_function(wrap_pyfunction!(is_campaign_default_id, m)?)?;
    m.add_function(wrap_pyfunction!(apply_combat_tracker_update, m)?)?;
    m.add_function(wrap_pyfunction!(load_ai_gm_config, m)?)?;
    m.add_function(wrap_pyfunction!(validate_provider_base_url, m)?)?;
    m.add_function(wrap_pyfunction!(schema_default_record, m)?)?;
    m.add_function(wrap_pyfunction!(validate_schema_dto, m)?)?;
    m.add_function(wrap_pyfunction!(list_schema_dto_names, m)?)?;
    m.add_function(wrap_pyfunction!(list_wire_enum_codes, m)?)?;
    m.add_function(wrap_pyfunction!(list_wire_enum_names, m)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use satya_py_bridge::py_to_value;
    use serde_json::json;

    #[test]
    fn parse_flexible_character_handles_aliases_and_defaults() {
        let partial = json!({
            "character_id": "pc-linnea",
            "characteristics": {
                "for": 13,
                "str": 14,
                "mass_kg": 61.5,
                "trs": 4,
                "cps": 17
            },
            "aptitudes": {
                "apt_qnt": 2
            },
            "fatigue_tier": 2,
            "wound_shock_tier": 1,
            "youth_hobby": "CITIZEN_OSINT_DEEPFAKE",
            "faction_id": "",
            "faction_archetype": "SATYANG_MANJUSRI",
            "miniature_preset": "android_domestic",
            "miniature_color_hex": "#38bdf8",
            "notes": null
        });
        let rec = parse_flexible_character_record(partial, 3).unwrap();
        assert_eq!(rec.character_id, "pc-linnea");
        assert_eq!(rec.owner_user_id, "pc-linnea");
        assert_eq!(rec.character_name, "pc-linnea");
        assert_eq!(rec.characteristics.for_stat, 14);
        assert!((rec.characteristics.mas_kg - 61.5).abs() < 1e-6);
        assert_eq!(rec.characteristics.trs, 4);
        assert_eq!(rec.characteristics.cps, 17);
        assert_eq!(rec.aptitudes.apt_qnt, 2);
        assert_eq!(rec.fatigue_level, 2);
        assert_eq!(rec.wound_shock_index, 1);
        assert_eq!(rec.faction_id, None);
        assert_eq!(rec.faction_archetype.as_deref(), Some("SATYANG_MANJUSRI"));
        assert_eq!(rec.miniature_preset.as_deref(), Some("android_domestic"));
        assert_eq!(rec.miniature_color_hex.as_deref(), Some("#38bdf8"));
    }

    #[test]
    fn schema_py_registry_dto_validation_and_wire_enums_roundtrip() {
        Python::initialize();
        Python::attach(|py| {
            let reg = PySchemaRegistry::new().unwrap();
            let raw = reg.get_schema_json("character-sheets", 5).unwrap();
            assert!(raw.contains("CharacterSheetRecord"));
            let fields = reg
                .extract_record_fields("character-sheets", 5, Some("CharacterSheetRecord"))
                .unwrap();
            assert_eq!(fields.len(), 48);

            let def_char = schema_default_record(py, "CharacterSheetRecord").unwrap();
            let val_char =
                validate_schema_dto(py, "CharacterSheetRecord", def_char.bind(py).clone()).unwrap();
            assert_eq!(
                py_to_value(val_char.bind(py)).unwrap()["morale_state"],
                "STEADY"
            );

            let def_dir = schema_default_record(py, "ScenarioDirectorConfig").unwrap();
            assert_eq!(
                py_to_value(def_dir.bind(py)).unwrap()["flow_mode"],
                "hybrid"
            );

            assert_eq!(
                normalize_combat_stance(Some("aggressive"), "STABILITY").unwrap(),
                "POWER"
            );
            assert!(is_campaign_default_id("campaign_default_awakened_brief"));
            assert!(!list_schema_dto_names().is_empty());
            assert!(!list_wire_enum_codes("TokenFigurePreset").unwrap().is_empty());
        });
    }
}
