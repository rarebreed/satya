//! Canonical Character Sheet, Multimodal Asset, Anti-Cheat Provenance, and Avro Event types
//! (`com.satya.events.CharacterSheetEvent`, `schema_id = 11` v1 / `schema_id = 12` v2 / `schema_id = 13` v3 / `schema_id = 18` v4 / `schema_id = 19` v5, topic `character-sheets`).

use crate::types::{EventMetadata, Participant};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::fmt;
use std::ops::Deref;
use std::str::FromStr;

/// Error returned when constructing a [`SkillId`] from an empty or control-character string.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid skill id '{0}': must be non-empty and free of control characters")]
pub struct InvalidSkillId(pub String);

/// Validated, wire-transparent skill identifier key (`BTreeMap<SkillId, ...>`).
///
/// Guarantees a trimmed, non-empty, control-character-free skill slug while preserving
/// exact JSON/Avro string wire encoding and ergonomic `Borrow<str>` lookups.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SkillId(String);

impl SkillId {
    /// Validate and construct a [`SkillId`] from any string slice or owned string.
    pub fn new(raw: impl AsRef<str>) -> Result<Self, InvalidSkillId> {
        let trimmed = raw.as_ref().trim();
        if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
            return Err(InvalidSkillId(raw.as_ref().to_string()));
        }
        Ok(Self(trimmed.to_string()))
    }

    /// Construct a [`SkillId`] from a non-empty static skill slug (panics on invalid literals).
    #[must_use]
    pub fn from_static(raw: &'static str) -> Self {
        Self::new(raw).expect("static SkillId literal must be non-empty without control chars")
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    #[must_use]
    pub fn into_inner(self) -> String {
        self.0
    }
}

impl Deref for SkillId {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl AsRef<str> for SkillId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for SkillId {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SkillId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for SkillId {
    type Err = InvalidSkillId;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl TryFrom<String> for SkillId {
    type Error = InvalidSkillId;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl TryFrom<&str> for SkillId {
    type Error = InvalidSkillId;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<SkillId> for String {
    fn from(value: SkillId) -> Self {
        value.0
    }
}

impl PartialEq<str> for SkillId {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for SkillId {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

impl PartialEq<String> for SkillId {
    fn eq(&self, other: &String) -> bool {
        &self.0 == other
    }
}

impl Serialize for SkillId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for SkillId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Self::new(raw).map_err(serde::de::Error::custom)
    }
}

/// Lifecycle or portability operation recorded by a [`CharacterSheetEvent`] on the `character-sheets` topic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CharacterEventType {
    #[default]
    CharacterCreated,
    CharacterUpdated,
    CharacterExported,
    CharacterImported,
    CharacterBoundToSession,
    CharacterAssetUploaded,
}

/// Multimodal asset classification attached to a character sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CharacterAssetKind {
    #[default]
    PortraitImage,
    TacticalToken,
    DossierPdf,
    #[serde(rename = "MODEL_3D_GLB", alias = "MODEL3D_GLB")]
    Model3dGlb,
}

impl CharacterAssetKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PortraitImage => "PORTRAIT_IMAGE",
            Self::TacticalToken => "TACTICAL_TOKEN",
            Self::DossierPdf => "DOSSIER_PDF",
            Self::Model3dGlb => "MODEL_3D_GLB",
        }
    }

    #[must_use]
    pub fn from_code_str(s: &str) -> Self {
        match s.trim().to_ascii_uppercase().as_str() {
            "TACTICAL_TOKEN" | "TOKEN" => Self::TacticalToken,
            "DOSSIER_PDF" | "PDF" => Self::DossierPdf,
            "MODEL_3D_GLB" | "GLB" | "MODEL_3D" => Self::Model3dGlb,
            _ => Self::PortraitImage,
        }
    }
}

/// Metadata reference to a multimodal asset attached to a [`CharacterSheetRecord`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterAssetRef {
    pub asset_id: String,
    pub asset_kind: CharacterAssetKind,
    pub filename: String,
    pub mime_type: String,
    pub sha256_hex: String,
    pub size_bytes: i64,
    pub created_at_us: i64,
}

/// Two-layer anti-cheat & ruleset legality status for a character sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CharacterVerificationStatus {
    /// Signed by a Satya server authority AND passes all `satya-engine` Lifepath/SP/DAG legality checks.
    #[default]
    VerifiedOfficial,
    /// Created offline or customized without a matching server key, but passes 100% of `satya-engine` Lifepath/SP/DAG legality checks.
    LegalCustom,
    /// Cryptographic signature invalid OR violates `satya-engine` characteristic, SP budget, or 4-gate skill DAG constraints.
    TamperedOrOverBudget,
}

impl CharacterVerificationStatus {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::VerifiedOfficial => "VERIFIED_OFFICIAL",
            Self::LegalCustom => "LEGAL_CUSTOM",
            Self::TamperedOrOverBudget => "TAMPERED_OR_OVER_BUDGET",
        }
    }

    #[must_use]
    pub fn from_code_str(s: &str) -> Self {
        match s.trim().to_ascii_uppercase().as_str() {
            "VERIFIED_OFFICIAL" => Self::VerifiedOfficial,
            "LEGAL_CUSTOM" => Self::LegalCustom,
            _ => Self::TamperedOrOverBudget,
        }
    }
}

/// Serializable 35-characteristic profile (`1..=20` scale including 6-trait Social `sav`/`bea`/`wrm` and 9-trait Psyche `trs`/`cps`, plus `hgt_m` and `mas_kg`)
/// stored inside [`CharacterSheetRecord`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterCharacteristicsRecord {
    pub spd: i32,
    pub for_stat: i32,
    pub dex: i32,
    pub kin: i32,
    pub hlt: i32,
    pub fit: i32,
    pub hgt_m: f64,
    pub mas_kg: f64,
    pub mem: i32,
    pub ana: i32,
    pub ins: i32,
    pub cre: i32,
    pub dis: i32,
    pub foc: i32,
    pub com: i32,
    pub pre: i32,
    pub elo: i32,
    /// Social Savvy (`1..=20`, default `10`: cognitive empathy and reading rooms/subtext).
    #[serde(default = "default_ten")]
    pub sav: i32,
    /// Bearing (`1..=20`, default `10`: non-verbal composure, poker face, social blending).
    #[serde(default = "default_ten")]
    pub bea: i32,
    /// Warmth (`1..=20`, default `10`: disarming approachability and rapport).
    #[serde(default = "default_ten")]
    pub wrm: i32,
    pub sig: i32,
    pub hea: i32,
    pub tac: i32,
    pub olf: i32,
    pub tas: i32,
    pub itu: i32,
    pub ego: i32,
    pub slf: i32,
    pub opn: i32,
    pub blg: i32,
    pub ext: i32,
    pub cnf: i32,
    pub agg: i32,
    /// Trust (`1..=20`, equilibrium `10`: Zero-Trust/Suspicious vs. Open-Handed/Trusting).
    #[serde(default = "default_ten")]
    pub trs: i32,
    /// Compassion (`1..=20`, equilibrium `10`: Utilitarian/Ruthless vs. Merciful/Pacifistic).
    #[serde(default = "default_ten")]
    pub cps: i32,
}

fn default_ten() -> i32 {
    10
}

fn default_five() -> i32 {
    5
}

impl Default for CharacterCharacteristicsRecord {
    fn default() -> Self {
        Self {
            spd: 10,
            for_stat: 10,
            dex: 10,
            kin: 10,
            hlt: 10,
            fit: 10,
            hgt_m: 1.75,
            mas_kg: 70.0,
            mem: 10,
            ana: 10,
            ins: 10,
            cre: 10,
            dis: 10,
            foc: 10,
            com: 10,
            pre: 10,
            elo: 10,
            sav: 10,
            bea: 10,
            wrm: 10,
            sig: 10,
            hea: 10,
            tac: 10,
            olf: 10,
            tas: 10,
            itu: 10,
            ego: 10,
            slf: 10,
            opn: 10,
            blg: 10,
            ext: 10,
            cnf: 10,
            agg: 10,
            trs: 10,
            cps: 10,
        }
    }
}

macro_rules! impl_characteristic_accessors {
    (
        core: [ $( ($code:literal => $field:ident) ),+ $(,)? ],
        psyche: [ $( ($pcode:literal => $pfield:ident) ),+ $(,)? ]
    ) => {
        impl CharacterCharacteristicsRecord {
            /// Raises a core or psyche characteristic field to at least `min_val` by case-insensitive code
            /// (supporting `"STR"`/`"FOR"`, `"OPN"`..`"CPS"`). Returns `true` if `code` matched.
            pub fn bump_min_by_code(&mut self, code: &str, min_val: i32) -> bool {
                let norm = code.trim().to_ascii_uppercase();
                let target = match norm.as_str() {
                    "STR" | "FOR" => &mut self.for_stat,
                    $($code => &mut self.$field,)+
                    $($pcode => &mut self.$pfield,)+
                    _ => return false,
                };
                *target = (*target).max(min_val);
                true
            }

            /// Sets a 9-axis psyche characteristic field by case-insensitive code (`"opn"`..`"cps"`),
            /// clamped to `1..=20`. Returns `true` if `code` matched.
            pub fn set_psyche_by_code(&mut self, code: &str, val: i32) -> bool {
                let norm = code.trim().to_ascii_uppercase();
                let clamped = val.clamp(1, 20);
                match norm.as_str() {
                    $($pcode => {
                        self.$pfield = clamped;
                        true
                    })+
                    _ => false,
                }
            }
        }
    };
}

impl_characteristic_accessors! {
    core: [
        ("SPD" => spd),
        ("DEX" => dex),
        ("KIN" => kin),
        ("HLT" => hlt),
        ("FIT" => fit),
        ("MEM" => mem),
        ("ANA" => ana),
        ("INS" => ins),
        ("CRE" => cre),
        ("DIS" => dis),
        ("FOC" => foc),
        ("COM" => com),
        ("PRE" => pre),
        ("ELO" => elo),
        ("SAV" => sav),
        ("BEA" => bea),
        ("WRM" => wrm),
        ("SIG" => sig),
        ("HEA" => hea),
        ("TAC" => tac),
        ("OLF" => olf),
        ("TAS" => tas),
        ("ITU" => itu),
    ],
    psyche: [
        ("EGO" => ego),
        ("SLF" => slf),
        ("OPN" => opn),
        ("BLG" => blg),
        ("EXT" => ext),
        ("CNF" => cnf),
        ("AGG" => agg),
        ("TRS" => trs),
        ("CPS" => cps),
    ]
}

/// Serializable 9-domain aptitude profile (`-2..=+3`) stored inside [`CharacterSheetRecord`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct CharacterAptitudesRecord {
    pub apt_qnt: i32,
    pub apt_lng: i32,
    pub apt_bio: i32,
    pub apt_mec: i32,
    pub apt_cmp: i32,
    pub apt_kin: i32,
    pub apt_fin: i32,
    pub apt_art: i32,
    pub apt_soc: i32,
}

/// Per-zone anatomical trauma record (`1..=13`) stored inside [`CharacterSheetRecord`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnatomicalZoneRecord {
    pub location_code: String,
    pub wound_tier: i32,
    pub bone_status: String,
    pub bleed_grade: i32,
}

fn default_one() -> i32 {
    1
}

/// Persistent placement record for an item carried on the character sheet (weapon, armor, gear, or custom item).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarriedEquipmentRecord {
    pub item_kind: String,
    pub item_id: String,
    pub carry_slot: String,
    #[serde(default)]
    pub container_id: Option<String>,
    #[serde(default = "default_one")]
    pub quantity: i32,
    #[serde(default)]
    pub custom_name: Option<String>,
    #[serde(default)]
    pub custom_mass_grams: Option<i32>,
    #[serde(default)]
    pub notes: Option<String>,
}

/// Complete persistent Character Sheet record (`com.satya.types.CharacterSheetRecord`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterSheetRecord {
    pub character_id: String,
    pub owner_user_id: String,
    pub version: i32,
    pub character_name: String,
    pub callsign_or_role: String,
    pub age_years: i32,
    pub origin_label: String,
    pub campaign_sqm: i32,
    pub operational_heat: i32,
    pub granted_access_tags: Vec<String>,
    pub stage_history: Vec<String>,
    pub characteristics: CharacterCharacteristicsRecord,
    pub aptitudes: CharacterAptitudesRecord,
    pub skills: BTreeMap<SkillId, i32>,
    pub equipped_ranged_ids: Vec<String>,
    pub equipped_melee_codes: Vec<String>,
    pub equipped_armor_codes: Vec<String>,
    pub field_gear_ids: Vec<String>,
    pub hit_zones: Vec<AnatomicalZoneRecord>,
    pub fatigue_level: i32,
    pub exertion_marks: i32,
    pub wound_shock_index: i32,
    pub blood_units_lost: f64,
    pub active_status_conditions: Vec<String>,
    pub morale_state: String,
    pub mental_trauma: Option<String>,
    pub social_composure_lost: i32,
    pub social_wound: Option<String>,
    pub psyche_drift_marks: i32,
    pub notes: Option<String>,
    /// Optional JSON-serialized `LifepathBuildConfig` for full deterministic SP ledger auditing.
    pub lifepath_config_json: Option<String>,
    #[serde(default)]
    pub assets: Vec<CharacterAssetRef>,
    #[serde(default)]
    pub verification_status: CharacterVerificationStatus,
    #[serde(default = "default_true")]
    pub sp_budget_valid: bool,
    #[serde(default = "default_true")]
    pub dag_prereqs_valid: bool,
    #[serde(default)]
    pub audit_violations: Vec<String>,
    #[serde(default)]
    pub content_sha256: String,
    #[serde(default)]
    pub server_signature_hex: Option<String>,
    #[serde(default)]
    pub updated_at_us: i64,
    /// Optional canonical faction identifier (e.g., `"SATYANG"`, `"BIG_TECH"`, `"HUMANITAS_PRIMA"`, `"GOVERNMENT_DAISE"`, `"ROGUE_AI"`, `"PLUTONOMY"`).
    #[serde(default)]
    pub faction_id: Option<String>,
    /// Optional canonical faction sub-archetype code (e.g., `"SATYANG_MANJUSRI"`, `"BIG_TECH_EXECUTIVE_HAWK"`).
    #[serde(default)]
    pub faction_archetype: Option<String>,
    /// Institutional Status (`1..=10`, default `5`: civic/corporate/legal standing & clearance).
    #[serde(default = "default_five")]
    pub institutional_status: i32,
    /// Street & Subculture Cred (`0..=5`, default `0`: underworld, union, and grassroots credibility).
    #[serde(default)]
    pub street_cred: i32,
    /// Debt Tier (`0..=3`, default `0`: 0=DebtFree, 1=Manageable, 2=Heavy, 3=Predatory).
    #[serde(default)]
    pub debt_tier: i32,
    /// Load-bearing rigs, holsters, plate carriers, and backpacks carried by the operator.
    #[serde(default)]
    pub load_bearing_ids: Vec<String>,
    /// Per-item carry slot, container, quantity, and custom item metadata.
    #[serde(default)]
    pub carried_equipment: Vec<CarriedEquipmentRecord>,
    /// Assigned tactical miniature preset slug (from `TOKEN_FIGURE_PRESETS`, `TOKEN_LEGACY_3D_RIG_OPTIONS`, or `"custom_glb"`).
    #[serde(default)]
    pub miniature_preset: Option<String>,
    /// Assigned default tactical miniature `#RRGGBB` tint color.
    #[serde(default)]
    pub miniature_color_hex: Option<String>,
}

fn default_true() -> bool {
    true
}

impl Default for CharacterSheetRecord {
    fn default() -> Self {
        Self {
            character_id: String::new(),
            owner_user_id: String::new(),
            version: 1,
            character_name: "Unnamed Operator".to_string(),
            callsign_or_role: "Field Specialist".to_string(),
            age_years: 28,
            origin_label: "Working-Class Standard (SQM 4)".to_string(),
            campaign_sqm: 5,
            operational_heat: 0,
            granted_access_tags: vec!["UNIVERSAL".to_string()],
            stage_history: Vec::new(),
            characteristics: CharacterCharacteristicsRecord::default(),
            aptitudes: CharacterAptitudesRecord::default(),
            skills: BTreeMap::new(),
            equipped_ranged_ids: Vec::new(),
            equipped_melee_codes: Vec::new(),
            equipped_armor_codes: Vec::new(),
            field_gear_ids: Vec::new(),
            hit_zones: Vec::new(),
            fatigue_level: 0,
            exertion_marks: 0,
            wound_shock_index: 0,
            blood_units_lost: 0.0,
            active_status_conditions: Vec::new(),
            morale_state: "STEADY".to_string(),
            mental_trauma: None,
            social_composure_lost: 0,
            social_wound: None,
            psyche_drift_marks: 0,
            notes: None,
            lifepath_config_json: None,
            assets: Vec::new(),
            verification_status: CharacterVerificationStatus::VerifiedOfficial,
            sp_budget_valid: true,
            dag_prereqs_valid: true,
            audit_violations: Vec::new(),
            content_sha256: String::new(),
            server_signature_hex: None,
            updated_at_us: 0,
            faction_id: None,
            faction_archetype: None,
            institutional_status: 5,
            street_cred: 0,
            debt_tier: 0,
            load_bearing_ids: Vec::new(),
            carried_equipment: Vec::new(),
            miniature_preset: None,
            miniature_color_hex: None,
        }
    }
}

/// Borrowed character fields needed to resolve a battlemap miniature specification.
#[derive(Debug, Clone, Copy)]
pub struct CharacterMiniatureInput<'a> {
    pub character_id: &'a str,
    pub character_name: &'a str,
    pub callsign_or_role: &'a str,
    pub miniature_preset: Option<&'a str>,
    pub miniature_color_hex: Option<&'a str>,
    pub assets: &'a [CharacterAssetRef],
}

/// Resolves `(model_preset, color_hex, portrait_url)` from character identity, assigned miniature
/// overrides, and uploaded multimodal assets without duplicating resolution rules across crates.
#[must_use]
pub fn resolve_character_miniature_spec(
    input: CharacterMiniatureInput<'_>,
    fallback_preset: &str,
    fallback_color: &str,
) -> (String, String, Option<String>) {
    let latest_glb = input
        .assets
        .iter()
        .rev()
        .find(|a| a.asset_kind == CharacterAssetKind::Model3dGlb);

    let preset = input
        .miniature_preset
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| latest_glb.map(|_| "custom_glb".to_string()))
        .unwrap_or_else(|| {
            let fb = fallback_preset.trim();
            if !fb.is_empty() {
                fb.to_string()
            } else {
                crate::tactical_map_dto::infer_token_model_preset_str(
                    &format!("{} {}", input.character_name, input.callsign_or_role),
                    false,
                )
                .to_string()
            }
        });

    let color = input
        .miniature_color_hex
        .and_then(crate::tactical_map_dressing_dto::parse_hex_rgb)
        .map(crate::tactical_map_dressing_dto::format_rgb_hex)
        .unwrap_or_else(|| fallback_color.to_string());

    let cid = input.character_id.trim();
    let portrait_url = if cid.is_empty() {
        None
    } else {
        input
            .assets
            .iter()
            .rev()
            .find(|a| a.asset_kind == CharacterAssetKind::TacticalToken)
            .or_else(|| {
                input
                    .assets
                    .iter()
                    .rev()
                    .find(|a| a.asset_kind == CharacterAssetKind::PortraitImage)
            })
            .filter(|a| !a.asset_id.trim().is_empty())
            .map(|a| format!("/api/characters/{cid}/assets/{}", a.asset_id))
    };

    (preset, color, portrait_url)
}

impl CharacterSheetRecord {
    /// Returns the preferred `/api/characters/{id}/assets/{asset_id}` URL for 2D battlemap token
    /// rendering, favoring `TacticalToken` over `PortraitImage`.
    #[must_use]
    pub fn preferred_token_portrait_url(&self) -> Option<String> {
        let (_, _, url) = self.resolved_miniature_spec("", "#38bdf8");
        url
    }

    /// Returns the most recently attached 3D `.glb` miniature asset, if any.
    #[must_use]
    pub fn latest_glb_asset(&self) -> Option<&CharacterAssetRef> {
        self.assets
            .iter()
            .rev()
            .find(|a| a.asset_kind == CharacterAssetKind::Model3dGlb)
    }

    /// Resolves `(model_preset, color_hex, portrait_url)` for placing or spawning this character
    /// onto a tactical battlemap.
    #[must_use]
    pub fn resolved_miniature_spec(
        &self,
        fallback_preset: &str,
        fallback_color: &str,
    ) -> (String, String, Option<String>) {
        resolve_character_miniature_spec(
            CharacterMiniatureInput {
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
}

/// Avro event (`schema_id = 11` v1 / `schema_id = 12` v2 / `schema_id = 13` v3) emitted to the `character-sheets` topic on every character create,
/// update, export, import, session bind, and multimodal asset upload.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterSheetEvent {
    pub metadata: EventMetadata,
    pub character_event_type: CharacterEventType,
    pub actor: Participant,
    pub character: CharacterSheetRecord,
}

/// Request payload for `POST /api/characters`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveCharacterRequest {
    pub character: CharacterSheetRecord,
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub bind_to_session: bool,
}

/// Response payload returned by `POST /api/characters` and `POST /api/characters/import`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveCharacterResponse {
    pub character: CharacterSheetRecord,
    pub local_file_path: String,
    pub satyachar_base64: String,
}

/// Summary item returned in `GET /api/characters`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterSummaryItem {
    pub character_id: String,
    pub character_name: String,
    pub callsign_or_role: String,
    pub age_years: i32,
    pub origin_label: String,
    pub version: i32,
    pub verification_status: CharacterVerificationStatus,
    pub asset_count: usize,
    pub updated_at_us: i64,
}

/// Response payload for `GET /api/characters`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterListResponse {
    pub local_directory: String,
    pub characters: Vec<CharacterSheetRecord>,
}

/// Request payload for `POST /api/characters/import`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportCharacterRequest {
    pub satyachar_base64: String,
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub bind_to_session: bool,
}

/// Request payload for `POST /api/characters/:id/bind-session`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BindCharacterSessionRequest {
    pub session_id: String,
}

/// Request payload for `POST /api/characters/:id/assets`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UploadCharacterAssetRequest {
    pub asset_kind: CharacterAssetKind,
    pub filename: String,
    pub mime_type: String,
    pub data_base64: String,
    #[serde(default)]
    pub session_id: Option<String>,
}
