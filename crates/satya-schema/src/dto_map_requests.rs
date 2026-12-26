//! GM dice roll requests, tactical battlemap state (`GmMapUpdateRequest`), Faraday zones, and surveillance nodes.

use crate::events::{CombatStance, MessageVisibility, TokenPlacement};
use crate::serde_defaults::{
    default_public_visibility, default_ten_i32, default_three_usize, default_true,
};
use crate::tactical_map_dto::*;
use crate::types::SessionRole;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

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
    #[serde(default = "default_ten_i32", alias = "control_c")]
    pub attribute_tn: i32,
    /// Skill Level $N \in [1, 10]$ (number of `2d20` pairs rolled; also accepts `skill_level` or `skill_level_n`).
    #[serde(
        default = "default_three_usize",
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
    #[serde(default = "default_true")]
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
            (out.x0_cm, out.x1_cm) = MapPointCm::mirror_span_cm(self.x0_cm, self.x1_cm, span_w_cm);
        } else {
            (out.y0_cm, out.y1_cm) = MapPointCm::mirror_span_cm(self.y0_cm, self.y1_cm, span_h_cm);
        }
        out
    }
}

crate::define_flexible_wire_enum! {
    /// Canonical 7-entry 2035 Physical & Cyber Surveillance Node Catalog
    /// (`docs/ttrpg/07-engineering-and-tech/electronic_warfare_and_surveillance.md` §1.1).
    #[repr(usize)]
    #[derive(Default, PartialOrd, Ord)]
    pub enum SurveillanceNodeKind {
        #[default]
        AlprTrafficCamera => (
            "ALPR_TRAFFIC_CAMERA",
            "ALPR Traffic & Intersection PTZ Camera",
            aliases: ["ALPR", "TRAFFIC_CAM", "DOME_CAMERA", "SECURITY_CAMERA", "CCTV"]
        ),
        BiometricFacialGaitCheckpoint => (
            "BIOMETRIC_GAIT_CHECKPOINT",
            "Biometric Facial & Gait Security Gantry",
            aliases: ["BIOMETRIC_CHECKPOINT", "GAIT_SCANNER", "BIOMETRIC_FACIAL_GAIT_CHECKPOINT"]
        ),
        ImsiCellSiteSimulator => (
            "IMSI_STINGRAY",
            "IMSI/BLE Cellular Catcher Node",
            aliases: ["IMSI_CATCHER", "STINGRAY", "IMSI_CELL_SITE_SIMULATOR"]
        ),
        PassiveAcousticGunshotArray => (
            "ACOUSTIC_GUNSHOT_ARRAY",
            "Passive Acoustic Triangulation Array",
            aliases: ["SHOTSPOTTER", "ACOUSTIC_ARRAY", "COVERT_MIC", "PASSIVE_ACOUSTIC_GUNSHOT_ARRAY"]
        ),
        ThermalMotionPerimeterTurret => (
            "THERMAL_PERIMETER_NODE",
            "Perimeter LWIR Thermal & Motion Sentry",
            aliases: ["THERMAL_PERIMETER", "FLIR_SENTRY", "THERMAL_PERIMETER_TURRET", "THERMAL_MOTION_PERIMETER_TURRET"]
        ),
        RfSpectrumDirectionFinder => (
            "RF_SPECTRUM_DF",
            "RF Spectrum Direction-Finding Sensor Array",
            aliases: ["RF_DF", "SPECTRUM_ANALYZER", "RF_SPECTRUM_DIRECTION_FINDER"]
        ),
        AirGappedScadaEnclave => (
            "AIR_GAPPED_SCADA",
            "Air-Gapped Industrial SCADA / Vault Enclave",
            aliases: ["AIR_GAP_SCADA", "SCADA_ENCLAVE", "AIR_GAPPED_SCADA_ENCLAVE"]
        ),
    }
}

impl SurveillanceNodeKind {
    pub const COUNT: usize = Self::ALL.len();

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
    #[serde(default = "default_true")]
    pub powered: bool,
    #[serde(default = "default_public_visibility")]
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
