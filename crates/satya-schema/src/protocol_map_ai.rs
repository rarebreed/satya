//! Tactical map state, AI GM / AI Player turn triggers, rules search, NPC, and storage metrics DTOs.
//!
//! Companion to [`crate::protocol`], re-exported flatly via `pub use crate::protocol_map_ai::*;`.

use crate::character::CharacterSheetRecord;
use crate::events::{
    AiGmOperatingMode, AiGmTurnStatus, ChannelContext, ChatMessageEvent, CombatStance, LogLevel,
    McpToolInvocationRecord, MessageVisibility, OutcomeTier, TokenPlacement,
};
use crate::protocol::{
    AiProviderKind, CombatTrackerState, GmMemoryNoteRecord, ai_provider_default_on_empty,
    default_true_flag,
};
use crate::tactical_map_dto::*;
use crate::types::{Participant, SessionMode, SessionRole};
use crate::world_clocks_dto::SessionWorldLedger;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub(crate) fn default_control_c() -> i32 {
    10
}

pub(crate) fn default_skill_level_n() -> usize {
    3
}

/// HTTP request body for `POST /api/gm/sessions/:session_id/roll`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GmRollRequest {
    /// Display name of the NPC or environmental hazard performing the check.
    pub actor_display_name: String,
    /// Optional target participant `user_id`s affected by the roll.
    #[serde(default)]
    pub target_user_ids: Vec<String>,
    /// Name of the Satya skill being tested.
    pub skill_name: String,
    /// Controlling Characteristic $C \in [1, 20]$ (shifts $\text{TN}_{\text{eff}} = 31 - C + \Delta_{\text{ext}}$; also accepts `control_c`).
    #[serde(default = "default_control_c", alias = "control_c")]
    pub attribute_tn: i32,
    /// Skill Level $N \in [1, 10]$ (number of `2d20` pairs rolled; also accepts `skill_level` or `skill_level_n`).
    #[serde(
        default = "default_skill_level_n",
        alias = "skill_level",
        alias = "skill_level_n"
    )]
    pub pool_size: usize,
    /// Known Player Tool Modifier $\Delta_{\text{tool}} \in [-4, +12]$ (shifts $\text{TN}_P = 31 - C_P + \Delta_{\text{tool}}$).
    #[serde(default, alias = "delta_tool", alias = "tool_mod")]
    pub known_tool_mod: i32,
    /// External Task Modifier $\Delta_{\text{ext}} \in [-10, +16]$ (shifts $\text{TN}_{GM} = 21 - \Delta_{\text{ext}}$ in contested mode; also accepts `external_mod` or `delta_ext`).
    #[serde(default, alias = "external_mod", alias = "delta_ext")]
    pub difficulty_rating: i32,
    /// Optional Internal Character Modifier $\Delta_{\text{int}} \in [-2, +10]$ (defaults to `fatigue_level` when omitted).
    #[serde(default)]
    pub internal_mod: Option<i32>,
    /// Optional over-target step carry $\delta_{\text{over}}$ (`6` standard, `8` when boosted by Extraordinary `KNO -> PHY` synergy).
    #[serde(default)]
    pub delta_over: Option<i32>,
    /// Optional GM resistance mode (`"tiered_single_pair"` default, `"full_cascade"`, or `"uncontested"`).
    #[serde(default, with = "crate::wire_enum::option_coded_enum_serde")]
    pub gm_resistance_mode: Option<crate::roll_rules::RollResistanceMode>,
    /// Optional contested tie-breaking rule (`"hybrid_signed_margin"` default, `"strict_signed_margin"`, or `"active_player_wins_ties"`).
    #[serde(default, with = "crate::wire_enum::option_coded_enum_serde")]
    pub tie_rule: Option<crate::roll_rules::ContestedTieRule>,
    /// Optional cascade carry-over mode (`"markov_step"`, `"cumulative_snowball"`, or `"linear_margin"`).
    #[serde(default, with = "crate::wire_enum::option_coded_enum_serde")]
    pub carry_mode: Option<crate::roll_rules::CarryMode>,
    /// Optional botch severity rule (`"closest_miss"`, `"ceiling_breach"`, or `"overrun_k"`).
    #[serde(default, with = "crate::wire_enum::option_coded_enum_serde")]
    pub botch_rule: Option<crate::roll_rules::BotchRule>,
    /// Optional Satya combat stance.
    #[serde(default)]
    pub combat_stance: Option<CombatStance>,
    /// Accumulated internal penalty / fatigue level $\Delta_{\text{int}}$ of the acting NPC.
    #[serde(default, alias = "delta_int")]
    pub fatigue_level: i32,
    /// Accumulated wound shock index of the acting NPC.
    #[serde(default)]
    pub wound_shock_index: f32,
    /// Optional canonical combat action/technique code from `COMBAT_TECHNIQUE_CATALOG` (e.g. `"punch"`, `"snap_shot"`).
    #[serde(default)]
    pub combat_technique: Option<String>,
    /// Optional Tactical Triad Tempo (`T`) pool allocation.
    #[serde(default)]
    pub tempo_pool: Option<i32>,
    /// Optional Tactical Triad Control (`C`) pool allocation.
    #[serde(default)]
    pub control_pool: Option<i32>,
    /// Optional Tactical Triad Force (`F`) pool allocation.
    #[serde(default)]
    pub force_pool: Option<i32>,
    /// Optional adjudication notes.
    #[serde(default)]
    pub notes: Option<String>,
    /// Optional visibility override (`PUBLIC` default, or `GM_ONLY` for hidden NPC checks).
    #[serde(default)]
    pub visibility: Option<MessageVisibility>,
}

impl GmRollRequest {
    /// Validates numeric bounds (`attribute_tn`, `pool_size`, `target_user_ids`) to prevent resource exhaustion.
    pub fn validate_bounds(&self) -> Result<(), String> {
        if !(1..=30).contains(&self.attribute_tn) {
            return Err(format!("attribute_tn {} out of bounds (1..=30)", self.attribute_tn));
        }
        if self.pool_size > 20 {
            return Err(format!("pool_size {} exceeds max 20", self.pool_size));
        }
        if self.target_user_ids.len() > 64 {
            return Err(format!("target_user_ids len {} exceeds max 64", self.target_user_ids.len()));
        }
        Ok(())
    }
}

fn is_zero_i32(v: &i32) -> bool {
    *v == 0
}

fn default_faraday_attenuation_db() -> u8 {
    80
}

fn default_sensor_fov_deg() -> i32 {
    90
}

fn default_sensor_range_cm() -> i32 {
    1200
}

fn default_visibility_public() -> MessageVisibility {
    MessageVisibility::Public
}

/// Enclosed copper-mesh / `ReinforcedConcrete` RF attenuation zone severing remote AI uplinks (`Ch. 24`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapFaradayZone {
    pub zone_id: String,
    pub label: String,
    #[serde(default)]
    pub floor_index: i32,
    pub x0_cm: i32,
    pub y0_cm: i32,
    pub x1_cm: i32,
    pub y1_cm: i32,
    #[serde(default = "default_faraday_attenuation_db")]
    pub attenuation_db: u8,
    #[serde(default = "default_true_flag")]
    pub forces_severed_faraday_reflex: bool,
}

impl MapFaradayZone {
    /// Returns `true` when `(x_m, y_m)` on `floor_index` lies inside this Faraday enclosure.
    #[must_use]
    pub fn contains_point_m(&self, x_m: f32, y_m: f32, floor_index: i32) -> bool {
        if self.floor_index != floor_index {
            return false;
        }
        let x_min = (self.x0_cm.min(self.x1_cm) as f32) / 100.0;
        let x_max = (self.x0_cm.max(self.x1_cm) as f32) / 100.0;
        let y_min = (self.y0_cm.min(self.y1_cm) as f32) / 100.0;
        let y_max = (self.y0_cm.max(self.y1_cm) as f32) / 100.0;
        x_m >= x_min && x_m <= x_max && y_m >= y_min && y_m <= y_max
    }

    /// Returns a copy translated by `(dx_cm, dy_cm)`.
    #[must_use]
    pub fn translated(&self, dx_cm: i32, dy_cm: i32) -> Self {
        let mut out = self.clone();
        out.x0_cm += dx_cm;
        out.x1_cm += dx_cm;
        out.y0_cm += dy_cm;
        out.y1_cm += dy_cm;
        out
    }

    /// Mirrors this zone across X (`flip_x = true`) or Y (`flip_x = false`), preserving `x0 <= x1, y0 <= y1`.
    #[must_use]
    pub fn mirrored(&self, span_w_cm: i32, span_h_cm: i32, flip_x: bool) -> Self {
        let mut out = self.clone();
        if flip_x {
            let a = span_w_cm - self.x1_cm;
            let b = span_w_cm - self.x0_cm;
            out.x0_cm = a.min(b);
            out.x1_cm = a.max(b);
        } else {
            let a = span_h_cm - self.y1_cm;
            let b = span_h_cm - self.y0_cm;
            out.y0_cm = a.min(b);
            out.y1_cm = a.max(b);
        }
        out
    }
}

crate::define_wire_enum! {
    /// Canonical 7-entry 2035 Physical & Cyber Surveillance Node Catalog
    /// (`docs/ttrpg/07-engineering-and-tech/electronic_warfare_and_surveillance.md` §1.1).
    #[repr(usize)]
    #[derive(Default, PartialOrd, Ord)]
    pub enum SurveillanceNodeKind [count = 7] {
        #[default]
        #[serde(
            rename = "ALPR_TRAFFIC_CAMERA",
            alias = "ALPR",
            alias = "TRAFFIC_CAM",
            alias = "DOME_CAMERA",
            alias = "SECURITY_CAMERA",
            alias = "CCTV"
        )]
        AlprTrafficCamera => (
            "ALPR_TRAFFIC_CAMERA",
            "ALPR Traffic & Intersection PTZ Camera",
            aliases: ["ALPR", "TRAFFIC_CAM", "DOME_CAMERA", "SECURITY_CAMERA", "CCTV"]
        ),
        #[serde(
            rename = "BIOMETRIC_GAIT_CHECKPOINT",
            alias = "BIOMETRIC_CHECKPOINT",
            alias = "GAIT_SCANNER",
            alias = "BIOMETRIC_FACIAL_GAIT_CHECKPOINT"
        )]
        BiometricFacialGaitCheckpoint => (
            "BIOMETRIC_GAIT_CHECKPOINT",
            "Biometric Facial & Gait Security Gantry",
            aliases: ["BIOMETRIC_CHECKPOINT", "GAIT_SCANNER", "BIOMETRIC_FACIAL_GAIT_CHECKPOINT"]
        ),
        #[serde(
            rename = "IMSI_STINGRAY",
            alias = "IMSI_CATCHER",
            alias = "STINGRAY",
            alias = "IMSI_CELL_SITE_SIMULATOR"
        )]
        ImsiCellSiteSimulator => (
            "IMSI_STINGRAY",
            "IMSI/BLE Cellular Catcher Node",
            aliases: ["IMSI_CATCHER", "STINGRAY", "IMSI_CELL_SITE_SIMULATOR"]
        ),
        #[serde(
            rename = "ACOUSTIC_GUNSHOT_ARRAY",
            alias = "SHOTSPOTTER",
            alias = "ACOUSTIC_ARRAY",
            alias = "COVERT_MIC",
            alias = "PASSIVE_ACOUSTIC_GUNSHOT_ARRAY"
        )]
        PassiveAcousticGunshotArray => (
            "ACOUSTIC_GUNSHOT_ARRAY",
            "Passive Acoustic Triangulation Array",
            aliases: ["SHOTSPOTTER", "ACOUSTIC_ARRAY", "COVERT_MIC", "PASSIVE_ACOUSTIC_GUNSHOT_ARRAY"]
        ),
        #[serde(
            rename = "THERMAL_PERIMETER_NODE",
            alias = "THERMAL_PERIMETER",
            alias = "FLIR_SENTRY",
            alias = "THERMAL_PERIMETER_TURRET",
            alias = "THERMAL_MOTION_PERIMETER_TURRET"
        )]
        ThermalMotionPerimeterTurret => (
            "THERMAL_PERIMETER_NODE",
            "Perimeter LWIR Thermal & Motion Sentry",
            aliases: ["THERMAL_PERIMETER", "FLIR_SENTRY", "THERMAL_PERIMETER_TURRET", "THERMAL_MOTION_PERIMETER_TURRET"]
        ),
        #[serde(
            rename = "RF_SPECTRUM_DF",
            alias = "RF_DF",
            alias = "SPECTRUM_ANALYZER",
            alias = "RF_SPECTRUM_DIRECTION_FINDER"
        )]
        RfSpectrumDirectionFinder => (
            "RF_SPECTRUM_DF",
            "RF Spectrum Direction-Finding Sensor Array",
            aliases: ["RF_DF", "SPECTRUM_ANALYZER", "RF_SPECTRUM_DIRECTION_FINDER"]
        ),
        #[serde(
            rename = "AIR_GAPPED_SCADA",
            alias = "AIR_GAP_SCADA",
            alias = "SCADA_ENCLAVE",
            alias = "AIR_GAPPED_SCADA_ENCLAVE"
        )]
        AirGappedScadaEnclave => (
            "AIR_GAPPED_SCADA",
            "Air-Gapped Industrial SCADA / Vault Enclave",
            aliases: ["AIR_GAP_SCADA", "SCADA_ENCLAVE", "AIR_GAPPED_SCADA_ENCLAVE"]
        ),
    }
}

impl SurveillanceNodeKind {
    pub const COUNT: usize = 7;

    #[must_use]
    pub const fn as_code(self) -> &'static str {
        self.as_str()
    }

    #[must_use]
    pub fn from_code(raw: &str) -> Option<Self> {
        Self::from_code_str(raw)
    }
}

/// Active 2035 surveillance sensor node (`ALPR`, biometric gait checkpoint, acoustic gunshot array, SCADA, turret).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapSurveillanceNode {
    pub node_id: String,
    pub label: String,
    pub node_kind_code: SurveillanceNodeKind,
    #[serde(default)]
    pub floor_index: i32,
    pub x_cm: i32,
    pub y_cm: i32,
    #[serde(default)]
    pub facing_deg: i32,
    #[serde(default = "default_sensor_fov_deg")]
    pub fov_deg: i32,
    #[serde(default = "default_sensor_range_cm")]
    pub range_cm: i32,
    #[serde(default = "default_true_flag")]
    pub powered: bool,
    #[serde(default = "default_visibility_public")]
    pub visibility: MessageVisibility,
}

impl MapSurveillanceNode {
    /// Returns a copy translated by `(dx_cm, dy_cm)`.
    #[must_use]
    pub fn translated(&self, dx_cm: i32, dy_cm: i32) -> Self {
        let mut out = self.clone();
        out.x_cm += dx_cm;
        out.y_cm += dy_cm;
        out
    }

    /// Mirrors node coordinates and facing yaw across X (`flip_x = true`) or Y (`flip_x = false`).
    #[must_use]
    pub fn mirrored(&self, span_w_cm: i32, span_h_cm: i32, flip_x: bool) -> Self {
        let mut out = self.clone();
        let yaw = self.facing_deg.rem_euclid(360);
        if flip_x {
            out.x_cm = span_w_cm - self.x_cm;
            out.facing_deg = (360 - yaw).rem_euclid(360);
        } else {
            out.y_cm = span_h_cm - self.y_cm;
            out.facing_deg = (180 - yaw).rem_euclid(360);
        }
        out
    }
}

/// HTTP request body for `POST /api/gm/sessions/:session_id/map` (and `ServerWsPacket::MapUpdated` state).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GmMapUpdateRequest {
    /// Unique identifier for the tactical map.
    pub map_id: String,
    /// Human-readable map title.
    pub title: String,
    /// URL or `data:image/svg+xml` fallback URI for the tactical map.
    pub image_url: String,
    /// Tactical grid width in cells (`1 cell = 1.0m` by default).
    pub grid_width: i32,
    /// Tactical grid height in cells (`1 cell = 1.0m` by default).
    pub grid_height: i32,
    /// Active character and NPC token coordinates on the grid.
    #[serde(default)]
    pub tokens: Vec<TokenPlacement>,
    /// Optional terrain, cover, or environmental hazard notes.
    #[serde(default)]
    pub notes: Option<String>,
    /// Physical cell edge scale in centimeters (`100 cm = 1.00 m`).
    #[serde(default = "default_cell_size_cm")]
    pub cell_size_cm: i32,
    /// Optional procedural sector preset identifier (`"orbital_airlock"`, `"docking_bay"`, etc.).
    #[serde(default)]
    pub theme_preset: Option<String>,
    /// Optional deterministic procedural generation seed.
    #[serde(default)]
    pub seed: Option<i64>,
    /// Optional legacy row-major terrain/cover tiles (empty for tile-free continuous vector maps).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tiles: Vec<TacticalTileKind>,
    /// Optional 3D `.glb` miniature model, color, facing, and pose overrides per `entity_id`.
    #[serde(default)]
    pub token_visuals: Vec<TokenVisualSpec>,
    /// Thin walls, doors, and windows on cell-boundary edges (empty for legacy cell-wall maps).
    #[serde(default)]
    pub wall_edges: Vec<MapWallEdge>,
    /// Multi-cell props whose mechanical footprint is already stamped into `tiles`.
    #[serde(default)]
    pub props: Vec<MapPropPlacement>,
    /// Smooth continuous vector ground splines and organic polygons (`AsphaltRoad`, `CreekChannel`, `MulchZone`, `GardenBedZone`, etc.).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub surfaces: Vec<MapSurfaceFeature>,
    /// Multi-level architectural floors (`B1`, `1F`, `2F`, `Roof`) when present.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub floors: Vec<MapFloorLevel>,
    /// Currently active floor index (`0` = Ground / `1F`, `-1` = `B1`, `1` = `2F`).
    #[serde(default)]
    pub active_floor: i32,
    /// Macro-world stitched sector cells (`(sector_x, sector_y)`, bounds, zoning & `N/S/E/W` border profiles).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub world_sectors: Vec<WorldSectorCell>,
    /// Optional Editor Mode base floor pattern override for the active floor (`"hardwood"`, `"grass_lush"`, etc.).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground_floor_override: Option<String>,
    /// Optional Editor Mode base ground color tint RGB override for the active floor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground_tint_rgb: Option<[u8; 3]>,
    /// Additive ambient lighting $\Delta_{\text{ext}}$ (`0` standard, `+3` blackout / low-light).
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub ambient_light_delta_ext: i32,
    /// Faraday-shielded sub-basements, copper-mesh rooms, or enclosures (`Ch. 24`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub faraday_zones: Vec<MapFaradayZone>,
    /// Fixed 2035 surveillance cameras, ALPR poles, biometric checkpoints, and acoustic arrays (`Ch. 24`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub surveillance_nodes: Vec<MapSurveillanceNode>,
}

impl Default for GmMapUpdateRequest {
    fn default() -> Self {
        Self {
            map_id: "map-default".to_string(),
            title: "Tactical Sector".to_string(),
            image_url: String::new(),
            grid_width: 20,
            grid_height: 14,
            tokens: Vec::new(),
            notes: None,
            cell_size_cm: default_cell_size_cm(),
            theme_preset: None,
            seed: None,
            tiles: Vec::new(),
            token_visuals: Vec::new(),
            wall_edges: Vec::new(),
            props: Vec::new(),
            surfaces: Vec::new(),
            floors: Vec::new(),
            active_floor: 0,
            world_sectors: Vec::new(),
            ground_floor_override: None,
            ground_tint_rgb: None,
            ambient_light_delta_ext: 0,
            faraday_zones: Vec::new(),
            surveillance_nodes: Vec::new(),
        }
    }
}

impl GmMapUpdateRequest {
    /// Physical tactical scale unit in meters (`1.0` default).
    #[must_use]
    pub fn cell_size_m(&self) -> f32 {
        (self.cell_size_cm.max(25) as f32) / 100.0
    }

    /// Physical board width and height in centimeters.
    #[must_use]
    pub fn board_size_cm(&self) -> (i32, i32) {
        let s = self.cell_size_cm.max(25);
        (self.grid_width.max(1) * s, self.grid_height.max(1) * s)
    }

    /// Physical board width and height in meters.
    #[must_use]
    pub fn board_size_m(&self) -> (f32, f32) {
        let (w_cm, h_cm) = self.board_size_cm();
        (w_cm as f32 / 100.0, h_cm as f32 / 100.0)
    }

    /// Looks up the legacy [`TacticalTileKind`] at `(x, y)` (`Floor` when `tiles` is empty or out of range).
    #[must_use]
    pub fn tile_at(&self, x: i32, y: i32) -> TacticalTileKind {
        if x < 0 || y < 0 || x >= self.grid_width || y >= self.grid_height {
            return TacticalTileKind::FullWall;
        }
        let idx = (y * self.grid_width + x) as usize;
        self.tiles
            .get(idx)
            .copied()
            .unwrap_or(TacticalTileKind::Floor)
    }

    /// Looks up the [`TokenVisualSpec`] for `entity_id`, if present.
    #[must_use]
    pub fn visual_for(&self, entity_id: &str) -> Option<&TokenVisualSpec> {
        self.token_visuals.iter().find(|v| v.entity_id == entity_id)
    }

    /// Authoritative continuous center coordinate `(x_cm, y_cm)` for `tok`, falling back to the
    /// center of `(tok.x, tok.y)` when no sub-meter coordinate override is set on its visual spec.
    #[must_use]
    pub fn token_pos_cm(&self, tok: &TokenPlacement) -> (i32, i32) {
        let cell_cm = self.cell_size_cm.max(25);
        let vis = self.visual_for(&tok.entity_id);
        let x_cm = vis
            .and_then(|v| v.pos_x_cm)
            .unwrap_or(tok.x * cell_cm + cell_cm / 2);
        let y_cm = vis
            .and_then(|v| v.pos_y_cm)
            .unwrap_or(tok.y * cell_cm + cell_cm / 2);
        (x_cm, y_cm)
    }

    /// Authoritative continuous center coordinate `(x_m, y_m)` in meters for `tok`.
    #[must_use]
    pub fn token_pos_m(&self, tok: &TokenPlacement) -> (f32, f32) {
        let (x_cm, y_cm) = self.token_pos_cm(tok);
        (x_cm as f32 / 100.0, y_cm as f32 / 100.0)
    }

    /// Synchronizes both continuous centimeter coordinates (`pos_x_cm`, `pos_y_cm` on
    /// [`TokenVisualSpec`]) and legacy integer meter indices (`tok.x`, `tok.y` on [`TokenPlacement`])
    /// for `entity_id` so Avro v1 logs and UI stay consistent.
    pub fn set_token_pos_cm(&mut self, entity_id: &str, x_cm: i32, y_cm: i32) {
        let cell_cm = self.cell_size_cm.max(25);
        let max_gx = (self.grid_width - 1).max(0);
        let max_gy = (self.grid_height - 1).max(0);
        let gx = (x_cm / cell_cm).clamp(0, max_gx);
        let gy = (y_cm / cell_cm).clamp(0, max_gy);
        if let Some(tok) = self.tokens.iter_mut().find(|t| t.entity_id == entity_id) {
            tok.x = gx;
            tok.y = gy;
        }
        if let Some(vis) = self
            .token_visuals
            .iter_mut()
            .find(|v| v.entity_id == entity_id)
        {
            vis.pos_x_cm = Some(x_cm);
            vis.pos_y_cm = Some(y_cm);
        } else {
            self.token_visuals.push(TokenVisualSpec {
                entity_id: entity_id.to_string(),
                pos_x_cm: Some(x_cm),
                pos_y_cm: Some(y_cm),
                ..Default::default()
            });
        }
    }

    /// Resolves the stitched [`WorldSectorCell`] covering continuous coordinate `(x_cm, y_cm)`.
    #[must_use]
    pub fn sector_at_cm(&self, x_cm: i32, y_cm: i32) -> Option<&WorldSectorCell> {
        if self.world_sectors.is_empty() {
            return None;
        }
        let (bw_cm, bh_cm) = self.board_size_cm();
        if x_cm < 0 || y_cm < 0 || x_cm > bw_cm || y_cm > bh_cm {
            return None;
        }
        let clamped_x = x_cm.min(bw_cm.saturating_sub(1)).max(0);
        let clamped_y = y_cm.min(bh_cm.saturating_sub(1)).max(0);
        let cell_cm = self.cell_size_cm.max(25);
        self.world_sectors
            .iter()
            .rev()
            .find(|c| c.contains_cm(clamped_x, clamped_y, cell_cm))
    }

    /// Resolves the stitched [`WorldSectorCell`] covering metric position `(x_m, y_m)`.
    #[must_use]
    pub fn sector_at_m(&self, x_m: f32, y_m: f32) -> Option<&WorldSectorCell> {
        if !x_m.is_finite() || !y_m.is_finite() {
            return None;
        }
        let x_cm = (x_m * 100.0).floor() as i32;
        let y_cm = (y_m * 100.0).floor() as i32;
        self.sector_at_cm(x_cm, y_cm)
    }

    /// Returns a role-filtered copy stripping `GM_ONLY` tokens (and orphaned `token_visuals`),
    /// `GM_ONLY` surveillance nodes, and GM-private `notes` when `role` is a non-GM player or observer.
    #[must_use]
    pub fn filtered_for_role(&self, role: SessionRole) -> Self {
        if role.is_gm_or_co_gm() {
            return self.clone();
        }
        let mut filtered = self.clone();
        filtered.notes = None;
        filtered
            .tokens
            .retain(|tok| tok.visibility != MessageVisibility::GmOnly);
        let visible_ids: HashSet<&str> = filtered
            .tokens
            .iter()
            .map(|t| t.entity_id.as_str())
            .collect();
        filtered
            .token_visuals
            .retain(|v| visible_ids.contains(v.entity_id.as_str()));
        filtered
            .surveillance_nodes
            .retain(|node| node.visibility != MessageVisibility::GmOnly);
        filtered
    }

    /// Returns the props placed on `floor_index`, handling both single-floor (`floors.is_empty()`)
    /// and multi-floor battlemaps uniformly.
    #[must_use]
    pub fn props_on_floor(&self, floor_index: i32) -> &[MapPropPlacement] {
        if self.floors.is_empty() {
            &self.props
        } else {
            self.floors
                .iter()
                .find(|f| f.floor_index == floor_index)
                .map_or(self.props.as_slice(), |f| f.props.as_slice())
        }
    }
}

crate::define_wire_enum! {
    /// Event category triggering an AI Game Master turn (`POST /internal/ai-gm/events`).
    #[derive(Default)]
    pub enum AiTurnTriggerKind [count = 3] {
        #[default]
        Chat => ("CHAT", "Chat"),
        Mechanics => ("MECHANICS", "Mechanics"),
        ScenarioBeat => ("SCENARIO_BEAT", "Scenario Beat"),
    }
}

/// Webhook payload dispatched from `satya-signaling` to the Python LangGraph service
/// at `POST /internal/ai-gm/events`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiGmTurnTriggerRequest {
    /// Active session room identifier.
    pub session_id: String,
    /// Session business mode (`TTRPG`).
    pub session_mode: SessionMode,
    /// Operating mode (`AUTONOMOUS` for `TTRPG_AI_GM`, `CO_PILOT` for `TTRPG_GM_AI`).
    pub operating_mode: AiGmOperatingMode,
    /// `user_id` of the human Game Master if operating in `CO_PILOT` mode.
    pub human_gm_user_id: Option<String>,
    /// `event_id` or `message_id` of the triggering chat message or mechanics roll.
    pub trigger_event_id: String,
    /// Triggering event category (`"CHAT"`, `"MECHANICS"`, or `"SCENARIO_BEAT"`).
    pub trigger_kind: AiTurnTriggerKind,
    /// Human [`Participant`] who triggered the AI GM turn.
    pub trigger_actor: Participant,
    /// Visibility of the triggering message (`PUBLIC`, `PRIVATE`, `GM_ONLY`).
    pub visibility: MessageVisibility,
    /// Optional semantic channel context of the triggering message (`IN_CHARACTER`, `OUT_OF_CHARACTER`, etc.).
    #[serde(default)]
    pub channel_context: Option<ChannelContext>,
    /// Formatted text of the player's or GM's action/roll.
    pub context_text: String,
    /// Current session roster snapshot.
    pub roster: Vec<Participant>,
    /// Configured LLM provider (`"ollama"`, `"google_genai"`, `"openai"`, `"anthropic"`).
    #[serde(default, with = "ai_provider_default_on_empty")]
    pub provider: AiProviderKind,
    /// Configured reasoning model ID.
    pub model_id: String,
    /// Optional multimodal vision model ID.
    pub vision_model_id: Option<String>,
    /// Sampling temperature.
    pub temperature: f32,
    /// Persona identifier.
    pub persona_id: String,
    /// Optional custom LLM base URL.
    pub base_url: Option<String>,
    /// Optional 32-character lowercase hex W3C `trace_id` correlating this turn across Rust and Python.
    #[serde(default)]
    pub trace_id: Option<String>,
    /// Optional 16-character lowercase hex caller `span_id` from `satya-signaling`.
    #[serde(default)]
    pub parent_span_id: Option<String>,
    /// Optional upstream data artifact lineage ID (`trigger_event_id`).
    #[serde(default)]
    pub lineage_id: Option<String>,
}

/// Client-side view model of per-topic Apache Iggy & Avro storage metrics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TopicMetricsView {
    /// Apache Iggy topic name.
    pub topic: String,
    /// Numeric topic identifier.
    pub topic_id: u32,
    /// Configured storage sink backend (`"local"` or `"s3"`).
    pub storage_backend: String,
    /// Target filesystem path or `s3://` URI prefix.
    pub destination_uri: String,
    /// Total number of events ingested into this topic.
    pub total_messages_ingested: u64,
    /// Number of events currently buffered in memory awaiting batch flush.
    pub buffered_messages: usize,
    /// Total number of `.avro` Object Container batch files flushed for this topic.
    pub flushed_batches_count: u64,
    /// Highest Apache Iggy offset persisted to an `.avro` batch file, if any.
    pub last_flushed_offset: Option<u64>,
    /// Active Avro schema version number for this topic.
    pub active_schema_version: u16,
    /// Hex-encoded `CRC-64-AVRO` fingerprint of the active schema.
    pub active_schema_fingerprint_hex: String,
}

/// Wrapper response returned by `GET /api/storage/metrics`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StorageMetricsViewResponse {
    /// Metrics snapshots for all configured Apache Iggy topics.
    pub topics: Vec<TopicMetricsView>,
}

/// Metadata summary for a single chapter in the Satya TTRPG Rules Book (`docs/ttrpg/`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulesChapterSummary {
    /// Canonical chapter slug identifier (e.g. `"satya_d20_rules"`, `"tasks"`, `"combat"`, `"melee_combat"`).
    pub chapter_id: String,
    /// Book part/section grouping label (e.g. `"Part II: Core 2d20xN Cascade Resolution & Probability"`).
    pub part: String,
    /// Human-readable chapter title.
    pub title: String,
    /// Relative path inside `docs/ttrpg/` (e.g. `"combat/melee_combat.md"`).
    pub relative_path: String,
    /// Concise summary of the rules covered in this chapter.
    pub description: String,
    /// Top-level `##` and `###` section headings extracted from the chapter markdown.
    #[serde(default)]
    pub headings: Vec<String>,
}

/// Full Satya TTRPG Rules Book chapter payload returned by `GET /api/rules/:chapter_id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulesChapterDocument {
    /// Chapter metadata summary.
    pub summary: RulesChapterSummary,
    /// Raw canonical Markdown source of the chapter.
    pub markdown: String,
    /// Pre-rendered safe HTML representation of the chapter for direct display in web clients.
    pub rendered_html: String,
}

/// Ranked section match returned when searching across the Satya TTRPG Rules Book (`GET /api/rules?q=...`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulesSearchHit {
    /// Canonical chapter slug identifier where the match occurred.
    pub chapter_id: String,
    /// Human-readable title of the matching chapter.
    pub chapter_title: String,
    /// Relative file path inside `docs/ttrpg/`.
    pub relative_path: String,
    /// Heading of the specific section that matched the query.
    pub section_heading: String,
    /// Markdown excerpt of the matching section.
    pub snippet: String,
    /// Relevance score computed from keyword and heading hits.
    pub score: usize,
}

/// HTTP response body returned by `GET /api/rules` listing all chapters and optional search hits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulesBookCatalogResponse {
    /// Ordered list of all canonical chapters in the Satya TTRPG Rules Book.
    pub chapters: Vec<RulesChapterSummary>,
    /// Ranked section search hits when a `?q=` query parameter was supplied.
    #[serde(default)]
    pub search_hits: Vec<RulesSearchHit>,
}

fn default_npc_career_terms() -> usize {
    2
}

/// HTTP request body for `POST /api/sessions/:session_id/npcs/generate` (and `/api/gm/sessions/:session_id/npcs/generate`).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GenerateNpcRequest {
    /// Free-text description of the NPC (e.g., `"Terry is a kind general MD, but needs to feel like she belongs"`).
    pub prompt: String,
    /// Optional explicit name override.
    #[serde(default)]
    pub name_override: Option<String>,
    /// Optional archetype code (`"AUTO"`, `"MEDICAL_DOCTOR"`, `"COMBAT_SOLDIER"`, `"DETECTIVE_INVESTIGATOR"`, etc.).
    #[serde(default)]
    pub template: Option<String>,
    /// Number of 4-year adult career terms (`1..=4`, default `2`).
    #[serde(default = "default_npc_career_terms")]
    pub career_terms: usize,
    /// Optional deterministic seed (`0` hashes `prompt`).
    #[serde(default)]
    pub seed: u64,
    /// Optional extra GM-only secret note to attach to the NPC dossier.
    #[serde(default)]
    pub gm_secret_notes: Option<String>,
    /// Whether to persist the generated NPC and its GM memory note across restarts (`default = true`).
    #[serde(default = "default_true_flag")]
    pub is_persistent: bool,
    /// Optional campaign tag override scoping the persistent NPC memory.
    #[serde(default)]
    pub campaign_tag: Option<String>,
}

impl std::fmt::Debug for GenerateNpcRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GenerateNpcRequest")
            .field("prompt_len", &self.prompt.len())
            .field("name_override", &self.name_override)
            .field("template", &self.template)
            .field("career_terms", &self.career_terms)
            .field("seed", &self.seed)
            .field("gm_secret_notes", &self.gm_secret_notes.as_ref().map(|_| "[REDACTED]"))
            .field("is_persistent", &self.is_persistent)
            .field("campaign_tag", &self.campaign_tag)
            .finish()
    }
}

/// Role-filtered NPC summary entry returned in [`SessionNpcsResponse`] and [`GenerateNpcResponse`].
///
/// Players receive only the public fields (`character_id`, `character_name`, `callsign_or_role`,
/// `age_years`, `public_summary`, `apparent_condition`), whereas Game Masters and Solo-Mode players
/// also receive `gm_character`, `psyche_summary`, `top_skills`, and `gm_secret_dossier`.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SessionNpcEntry {
    pub character_id: String,
    pub character_name: String,
    pub callsign_or_role: String,
    pub age_years: i32,
    pub public_summary: String,
    pub apparent_condition: String,
    #[serde(default)]
    pub is_persistent: bool,
    /// Populated only for `GM` or in Solo / AI-GM mode (`None` for non-GM players when a human GM runs the table).
    #[serde(default)]
    pub gm_character: Option<crate::character::CharacterSheetRecord>,
    /// Populated only for `GM` or in Solo / AI-GM mode.
    #[serde(default)]
    pub psyche_summary: Vec<String>,
    /// Populated only for `GM` or in Solo / AI-GM mode (`"Skill Name (N=3)"`).
    #[serde(default)]
    pub top_skills: Vec<String>,
    /// Populated only for `GM` or in Solo / AI-GM mode.
    #[serde(default)]
    pub gm_secret_dossier: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disposition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faction_id: Option<String>,
    /// Populated only for `GM` or in Solo / AI-GM mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub immediate_agenda: Option<String>,
    /// Populated only for `GM` or in Solo / AI-GM mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub core_drive: Option<String>,
    /// Populated only for `GM` or in Solo / AI-GM mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dual_psyche_wedge_hint: Option<String>,
}

impl std::fmt::Debug for SessionNpcEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionNpcEntry")
            .field("character_id", &self.character_id)
            .field("character_name", &self.character_name)
            .field("callsign_or_role", &self.callsign_or_role)
            .field("is_persistent", &self.is_persistent)
            .field("gm_secret_dossier", &self.gm_secret_dossier.as_ref().map(|_| "[REDACTED]"))
            .field("disposition", &self.disposition)
            .field("faction_id", &self.faction_id)
            .finish()
    }
}

/// Request body to patch an existing NPC's live disposition, condition, or notes.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UpdateSessionNpcRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disposition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apparent_condition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub immediate_agenda: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gm_secret_dossier_append: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_persistent: Option<bool>,
}

impl std::fmt::Debug for UpdateSessionNpcRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateSessionNpcRequest")
            .field("disposition", &self.disposition)
            .field("apparent_condition", &self.apparent_condition)
            .field("public_summary", &self.public_summary)
            .field("immediate_agenda", &self.immediate_agenda.as_ref().map(|_| "[REDACTED]"))
            .field("gm_secret_dossier_append", &self.gm_secret_dossier_append.as_ref().map(|_| "[REDACTED]"))
            .field("is_persistent", &self.is_persistent)
            .finish()
    }
}

/// Request body to load a canonical campaign starter NPC (`data/npcs/*.toml`) into the active session.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoadStarterNpcRequest {
    pub npc_id: String,
    #[serde(default = "default_true_flag")]
    pub is_persistent: bool,
    #[serde(default)]
    pub campaign_tag: Option<String>,
}

/// HTTP response body for `POST /api/sessions/:session_id/npcs/generate` and `/npcs/load-starter`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GenerateNpcResponse {
    pub npc: SessionNpcEntry,
    #[serde(default)]
    pub gm_memory: Option<GmMemoryNoteRecord>,
}

/// HTTP response body for `GET /api/sessions/:session_id/npcs`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionNpcsResponse {
    pub session_id: String,
    pub campaign_tag: String,
    pub viewer_can_see_gm_secrets: bool,
    pub npcs: Vec<SessionNpcEntry>,
    #[serde(default)]
    pub campaign_pack: String,
    #[serde(default)]
    pub campaign_npcs: Vec<SessionNpcEntry>,
}

fn default_max_rally_turns() -> u32 {
    2
}

/// Configuration for spawning or updating an autonomous AI Player (`satya_ml.ai_player`) in a session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiPlayerConfig {
    /// Unique `user_id` for the AI Player (e.g. `"ai-player-1"`).
    #[serde(default)]
    pub user_id: Option<String>,
    /// Display or character name shown in the session roster and chat (`"Kaelen Voss (AI Player)"`).
    #[serde(default)]
    pub display_name: Option<String>,
    /// Optional bound `character_id` from the session's character sheets.
    #[serde(default)]
    pub character_id: Option<String>,
    /// Playstyle or persona directive guiding the AI Player's decisions.
    #[serde(default)]
    pub persona_prompt: Option<String>,
    /// Optional LLM provider override (`"ollama"`, `"google_genai"`, `"openai"`, `"anthropic"`).
    #[serde(default, with = "crate::wire_enum::option_coded_enum_serde")]
    pub provider: Option<AiProviderKind>,
    /// Optional reasoning model override.
    #[serde(default)]
    pub model_id: Option<String>,
    /// Optional custom service URL for the AI Player worker (defaults to `ai_gm.service_url` or `SATYA_AI_PLAYER_URL`).
    #[serde(default)]
    pub service_url: Option<String>,
    /// Whether the AI Player automatically submits a turn when awaited by `party_turn_gate_node` or after a GM scene beat.
    #[serde(default = "default_true_flag")]
    pub auto_respond: bool,
    /// Maximum consecutive AI Player <-> AI GM rally exchanges before pausing for human input (`default = 2`).
    #[serde(default = "default_max_rally_turns")]
    pub max_rally_turns: u32,
}

/// HTTP request body for `POST /api/sessions/:session_id/ai-players/step` to trigger an AI Player turn.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepAiPlayerRequest {
    /// Target AI Player `user_id` (or `"all"` / omitted to step the first active AI Player).
    #[serde(default)]
    pub user_id: Option<String>,
    /// Optional custom prompt or tactical instruction for this step.
    #[serde(default)]
    pub prompt: Option<String>,
    /// Whether this AI Player turn should also trigger the AI GM upon completion (`default = true`).
    #[serde(default = "default_true_flag")]
    pub auto_trigger_gm: bool,
}

/// HTTP request body for `POST /api/player-ai/sessions/:session_id/chat` called by `satya_ml.ai_player`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerAiChatRequest {
    pub user_id: String,
    #[serde(default)]
    pub display_name: Option<String>,
    pub visibility: MessageVisibility,
    #[serde(default)]
    pub recipient_user_ids: Vec<String>,
    pub channel_context: ChannelContext,
    pub body: String,
    #[serde(default = "default_true_flag")]
    pub auto_trigger_gm: bool,
}

/// HTTP request body for `POST /api/player-ai/sessions/:session_id/roll` called by `satya_ml.ai_player`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerAiRollRequest {
    pub user_id: String,
    #[serde(default)]
    pub actor_display_name: Option<String>,
    #[serde(alias = "skill_name")]
    pub check_category: String,
    #[serde(default = "default_control_c", alias = "control_c")]
    pub attribute_tn: i32,
    #[serde(default = "default_skill_level_n", alias = "pool_size")]
    pub skill_rank: usize,
    #[serde(default, alias = "external_mod")]
    pub difficulty_mod: i32,
    #[serde(default)]
    pub internal_mod: i32,
    #[serde(default)]
    pub combat_technique: Option<String>,
    #[serde(default)]
    pub tempo_pool: Option<i32>,
    #[serde(default)]
    pub control_pool: Option<i32>,
    #[serde(default)]
    pub force_pool: Option<i32>,
    #[serde(default)]
    pub notes: Option<String>,
}

/// HTTP request body for `POST /api/player-ai/sessions/:session_id/door` called by `satya_ml.ai_player`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerAiDoorRequest {
    pub user_id: String,
    pub cell_x: i32,
    pub cell_y: i32,
    pub side: EdgeSide,
}

/// HTTP request body for `POST /api/sessions/:session_id/ai-players/rally` to pause/resume or adjust autonomous rally caps.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateAiRallyRequest {
    #[serde(default)]
    pub paused: Option<bool>,
    #[serde(default)]
    pub max_rally_rounds: Option<u32>,
    #[serde(default)]
    pub reset_counter: Option<bool>,
}

/// Single turn-scoped log entry piggybacked onto [`GmTrajectoryReportRequest`] for batch ingestion into `system-logs` (Topic 9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GmSessionLogEntry {
    /// Log severity level (`INFO`, `WARN`, `ERROR`, etc.).
    pub level: LogLevel,
    /// Optional 16-character hex W3C `span_id`.
    #[serde(default)]
    pub span_id: Option<String>,
    /// Optional 16-character hex caller `parent_span_id`.
    #[serde(default)]
    pub parent_span_id: Option<String>,
    /// Optional data artifact lineage ID produced or inspected at this step.
    #[serde(default)]
    pub lineage_id: Option<String>,
    /// Upstream data artifact lineage IDs consumed at this step.
    #[serde(default)]
    pub parent_lineage_ids: Vec<String>,
    /// Complete formatted plain-text log line prefixed with `[session=...] [trace=... span=...<-...] [lineage=...<-...]`.
    pub log_line: String,
}

fn default_ruleset_id() -> String {
    "satya-d20".to_string()
}

/// Request payload for `POST /api/gm/sessions/:session_id/trajectory`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GmTrajectoryReportRequest {
    /// Unique UUIDv7 identifier for the completed LangGraph turn.
    pub turn_id: String,
    /// 32-character hex W3C `trace_id`.
    pub trace_id: String,
    /// Operating mode (`AUTONOMOUS` or `CO_PILOT`).
    pub operating_mode: AiGmOperatingMode,
    /// Triggering participant.
    pub trigger_actor: Participant,
    /// `event_id` or `message_id` that triggered the turn.
    pub trigger_event_id: String,
    /// Summary of the triggering action.
    pub trigger_summary: String,
    /// LLM provider identifier.
    #[serde(default, with = "ai_provider_default_on_empty")]
    pub llm_provider: AiProviderKind,
    /// Reasoning model ID.
    pub reasoning_model_id: String,
    /// Optional vision model ID.
    #[serde(default)]
    pub vision_model_id: Option<String>,
    /// Ruleset engine ID (e.g. `"satya-d20"`).
    #[serde(default = "default_ruleset_id")]
    pub ruleset_engine_id: String,
    /// Ordered tool invocations executed during the turn.
    #[serde(default)]
    pub tool_invocations: Vec<McpToolInvocationRecord>,
    /// RAG/lore sources consulted.
    #[serde(default)]
    pub rag_sources_used: Vec<String>,
    /// Emitted event IDs.
    #[serde(default)]
    pub emitted_event_ids: Vec<String>,
    /// Prompt token count.
    #[serde(default)]
    pub prompt_tokens: i32,
    /// Completion token count.
    #[serde(default)]
    pub completion_tokens: i32,
    /// Cached token count.
    #[serde(default)]
    pub cached_tokens: i32,
    /// Total turn latency in milliseconds.
    #[serde(default)]
    pub total_turn_latency_ms: i64,
    /// Completion status of the turn.
    pub turn_status: AiGmTurnStatus,
    /// Bounded batch of turn-scoped `INFO`/`WARN`/`ERROR` log entries to persist to `system-logs` (Topic 9).
    #[serde(default)]
    pub turn_logs: Vec<GmSessionLogEntry>,
}

/// Player-visible context snapshot returned by `GET /api/player-ai/sessions/:session_id/context`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerAiSessionContextResponse {
    pub session_id: String,
    pub player_user_id: String,
    pub player_display_name: String,
    pub persona_prompt: String,
    pub roster: Vec<Participant>,
    pub character_sheet: Option<CharacterSheetRecord>,
    pub combat_tracker: Option<CombatTrackerState>,
    pub active_map: Option<GmMapUpdateRequest>,
    pub public_npcs: Vec<SessionNpcEntry>,
    pub world_ledger: SessionWorldLedger,
    pub recent_messages: Vec<ChatMessageEvent>,
}

/// Typed response returned by `POST /api/player-ai/sessions/:session_id/roll`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerAiRollResponse {
    pub status: String,
    pub event_id: String,
    pub session_id: String,
    pub player_user_id: String,
    pub actor_display_name: String,
    pub check_category: String,
    pub combat_technique: Option<String>,
    pub effective_tn: i32,
    pub rolled_pairs: Vec<(i32, i32)>,
    pub successes_counted: i32,
    pub signed_margin: i32,
    pub degree_of_success: OutcomeTier,
    pub effective_tc: Option<i32>,
    pub next_action_tick: Option<u32>,
    pub notes: Option<String>,
}

/// Webhook payload dispatched from `satya-signaling` to `POST /internal/ai-player/events`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiPlayerTurnTriggerRequest {
    pub session_id: String,
    pub player_user_id: String,
    pub player_display_name: String,
    pub persona_prompt: String,
    pub roster: Vec<Participant>,
    pub character_sheet: Option<CharacterSheetRecord>,
    pub combat_tracker: Option<CombatTrackerState>,
    pub active_map: Option<GmMapUpdateRequest>,
    pub content: String,
    pub auto_trigger_gm: bool,
    pub provider: AiProviderKind,
    pub model_id: String,
}
