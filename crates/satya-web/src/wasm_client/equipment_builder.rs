//! 4-Category Equipment Builder (`#notebook-pane-equipment`) state, presets, JSON export,
//! Character Sheet integration, and `#[wasm_bindgen]` handlers.
//!
//! Companion view formatter re-exported flatly here:
//! - [`crate::wasm_client::equipment_builder_views`]

use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::wasm_client::character_sheet::{
    CharacterSheetState, CustomCarriedItem, render_character_sheet,
};
use crate::wasm_client::dom::{prompt_save_bytes, set_html, set_text, slugify_identifier};
pub use crate::wasm_client::equipment_builder_views::*;
use crate::wasm_client::state::{with_state, with_state_mut};
use satya_engine::{
    AiArchitectureParadigm, AiSpectrumCoprocessorTier, AmmoCaliberId, AntennaFormFactor,
    AntiTankGuidanceKind, AntiTankLauncherClass, AntiTankWarheadKind, AntiTankWeaponBlueprint,
    BarrelMountingType, BuildOutcomeQuality, BulletConstructionKind, CarrySlotKind,
    CenterOfGravityProfile, CodedEnum, CommsEwSystemBlueprint, CommsRangeBand,
    ComputeAcceleratorTier, CryptoSuiteTier, CustomDroneBlueprint, CustomFirearmBlueprint,
    DroneActuatorKind, DroneChassisClass, DroneControlLinkMode, DroneCoolingSystemKind,
    DroneModuleId, DroneOpticsKind, DronePowerplantKind, EccmHardeningId, EmfMediumBand,
    EwHardwareRole, FirearmActionType, MuzzleDeviceType, PhysicalHackingInterfaceId,
    PortableComputeBlueprint, PortableComputeFormFactor, ProjectClockComplexity,
    StorageCapacityTier, WeaponAccessoryId, WeaponFeedType, WeaponMountSlot, WeaponPlatformSize,
    WeaponRailSystemKind, WorkshopFacilityTier, evaluate_anti_tank_weapon_design,
    evaluate_comms_ew_system_design, evaluate_custom_drone_design,
    evaluate_portable_compute_design, evaluate_weapon_with_rail_accessories,
};

/// Active sub-builder category inside `#notebook-pane-equipment`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EquipmentBuilderCategory {
    #[default]
    Weapons,
    Drones,
    CommsEw,
    PortableComputing,
}

impl EquipmentBuilderCategory {
    pub const ALL: [Self; 4] = [
        Self::Weapons,
        Self::Drones,
        Self::CommsEw,
        Self::PortableComputing,
    ];

    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Weapons => "weapons",
            Self::Drones => "drones",
            Self::CommsEw => "comms_ew",
            Self::PortableComputing => "computing",
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Weapons => "Weapons (Small Arms -> AT)",
            Self::Drones => "Drones (Tilt-Rotor / C-UAS / USV)",
            Self::CommsEw => "Comms / ECW / ECCW",
            Self::PortableComputing => "Portable Compute & Air-Gap",
        }
    }

    #[must_use]
    pub fn from_slug(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "drones" | "drone" => Self::Drones,
            "comms_ew" | "comms" | "ew" => Self::CommsEw,
            "computing" | "compute" | "hacking" | "portable_computing" => Self::PortableComputing,
            _ => Self::Weapons,
        }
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FabricationSettings {
    pub workshop: WorkshopFacilityTier,
    pub complexity: ProjectClockComplexity,
    pub build_outcome: BuildOutcomeQuality,
}

impl Default for FabricationSettings {
    fn default() -> Self {
        Self {
            workshop: WorkshopFacilityTier::CommercialCncMachineShop,
            complexity: ProjectClockComplexity::CustomSubassembly,
            build_outcome: BuildOutcomeQuality::CleanStandard,
        }
    }
}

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
                workshop: WorkshopFacilityTier::AerospaceCleanroomLab,
                complexity: ProjectClockComplexity::FullCustomPrototype,
                build_outcome: BuildOutcomeQuality::CleanStandard,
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
                workshop: WorkshopFacilityTier::CommercialCncMachineShop,
                complexity: ProjectClockComplexity::CustomSubassembly,
                build_outcome: BuildOutcomeQuality::CleanStandard,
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
                workshop: WorkshopFacilityTier::CommercialCncMachineShop,
                complexity: ProjectClockComplexity::FullCustomPrototype,
                build_outcome: BuildOutcomeQuality::CleanStandard,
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
                workshop: WorkshopFacilityTier::CommercialCncMachineShop,
                complexity: ProjectClockComplexity::CustomSubassembly,
                build_outcome: BuildOutcomeQuality::CleanStandard,
            },
            fab: FabricationSettings::default(),
        }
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
            workshop: self.fab.workshop,
            complexity: self.fab.complexity,
            build_outcome: self.fab.build_outcome,
        }
    }

    /// Applies shared workshop/complexity/outcome settings to the Anti-Tank, Drone, Comms/EW, and Compute blueprints.
    fn sync_shared_workshop(&mut self) {
        self.anti_tank.workshop = self.fab.workshop;
        self.anti_tank.complexity = self.fab.complexity;
        self.anti_tank.build_outcome = self.fab.build_outcome;
        self.drone.workshop = self.fab.workshop;
        self.drone.complexity = self.fab.complexity;
        self.drone.build_outcome = self.fab.build_outcome;
        self.comms_ew.workshop = self.fab.workshop;
        self.comms_ew.complexity = self.fab.complexity;
        self.comms_ew.build_outcome = self.fab.build_outcome;
        self.compute.workshop = self.fab.workshop;
        self.compute.complexity = self.fab.complexity;
        self.compute.build_outcome = self.fab.build_outcome;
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
        let FabricationSettings {
            workshop,
            complexity,
            build_outcome,
        } = self.fab;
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
                    workshop,
                    complexity,
                    build_outcome,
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
                    workshop,
                    complexity,
                    build_outcome,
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
                    workshop,
                    complexity,
                    build_outcome,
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
                    workshop,
                    complexity,
                    build_outcome,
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
                    workshop,
                    complexity,
                    build_outcome,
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
                    workshop,
                    complexity,
                    build_outcome,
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
                    workshop,
                    complexity,
                    build_outcome,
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
                    workshop,
                    complexity,
                    build_outcome,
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
                    workshop,
                    complexity,
                    build_outcome,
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
                    workshop,
                    complexity,
                    build_outcome,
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
                    workshop,
                    complexity,
                    build_outcome,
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
                    workshop,
                    complexity,
                    build_outcome,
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
                    workshop,
                    complexity,
                    build_outcome,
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
                    workshop,
                    complexity,
                    build_outcome,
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
                    workshop,
                    complexity,
                    build_outcome,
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
                    workshop,
                    complexity,
                    build_outcome,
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

/// Re-renders `#equip-builder-stage-container` and `#equip-builder-status-pill` from state.
pub fn render_equipment_builder() {
    let (html, pill_text) = with_state(|st| {
        let sum = st.equipment_builder.evaluate_active_summary();
        let pill = format!(
            "{} · {:.2} kg · ${} · {}",
            sum.sheet_category, sum.mass_kg, sum.cost_usd, sum.access_label
        );
        (format_equipment_builder_html(&st.equipment_builder), pill)
    });
    set_html("equip-builder-stage-container", &html);
    set_text("equip-builder-status-pill", &pill_text);
}

#[wasm_bindgen]
pub fn satya_equip_select_category(category_slug: String) {
    with_state_mut(|st| {
        st.equipment_builder.active_category = EquipmentBuilderCategory::from_slug(&category_slug);
    });
    set_text("equip-builder-feedback", "");
    render_equipment_builder();
}

#[wasm_bindgen]
pub fn satya_equip_load_preset(preset_id: String) {
    with_state_mut(|st| {
        st.equipment_builder.apply_preset(&preset_id);
    });
    set_text(
        "equip-builder-feedback",
        &format!("Loaded preset '{preset_id}'."),
    );
    render_equipment_builder();
}

#[wasm_bindgen]
pub fn satya_equip_update_field(field: String, value: String) {
    with_state_mut(|st| {
        st.equipment_builder.update_field(&field, &value);
    });
    render_equipment_builder();
}

#[wasm_bindgen]
pub fn satya_equip_toggle_option(group: String, code: String) {
    with_state_mut(|st| {
        st.equipment_builder.toggle_option(&group, &code);
    });
    render_equipment_builder();
}

#[wasm_bindgen]
pub fn satya_equip_add_to_character_sheet() {
    let added_name = with_state_mut(|st| {
        let equip = st.equipment_builder.clone();
        equip.add_current_to_character_sheet(&mut st.character_sheet)
    });
    render_character_sheet();
    set_text(
        "equip-builder-feedback",
        &format!("Added '{added_name}' to active Character Sheet carried equipment."),
    );
}

#[wasm_bindgen]
pub fn satya_equip_export_json() {
    let (filename, json) = with_state(|st| st.equipment_builder.export_active_json());
    wasm_bindgen_futures::spawn_local(async move {
        let ok = prompt_save_bytes(&filename, json.as_bytes()).await;
        set_text(
            "equip-builder-feedback",
            if ok {
                "Exported equipment blueprint JSON."
            } else {
                "Unable to download blueprint JSON in this environment."
            },
        );
    });
}
