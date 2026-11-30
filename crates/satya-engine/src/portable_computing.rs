//! # Portable Computing, Edge AI Hosts & Air-Gap Physical Hacking Hardware (`07-engineering-and-tech`)
//!
//! Models realistic 2035 mobile compute form factors (`SmartGlassesHud` through
//! `PortablePelicanComputeNode`), thermal dissipation ceilings, NVMe storage density,
//! onboard AI 2.0 paradigm fit, OPSEC killswitches, and specialized physical bus interfaces
//! required to breach [`crate::electronic_warfare::SurveillanceNodeKind::AirGappedScadaEnclave`]
//! targets (`docs/ttrpg/07-engineering-and-tech/electronic_warfare_and_surveillance.md` §1 & §5).

use serde::{Deserialize, Serialize};

use crate::economy_gear::BlackMarketRestrictionClass;
use crate::engineering_design::{
    BuildOutcomeQuality, ProjectClockComplexity, PrototypeQuirkId, WorkshopFacilityTier,
};
use crate::loadout_carry::CarrySlotKind;
use crate::robotics_and_ai_design::canonical_ai_architecture_catalog;
use crate::{define_coded_enum, impl_static_catalog};

#[must_use]
const fn max_access_class(
    a: BlackMarketRestrictionClass,
    b: BlackMarketRestrictionClass,
) -> BlackMarketRestrictionClass {
    const fn rank(c: BlackMarketRestrictionClass) -> u8 {
        match c {
            BlackMarketRestrictionClass::Class1LicensedCivilian => 1,
            BlackMarketRestrictionClass::Class2LawEnforcementParamilitary => 2,
            BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto => 3,
            BlackMarketRestrictionClass::Class4StrategicStateSecret => 4,
        }
    }
    if rank(a) >= rank(b) { a } else { b }
}

define_coded_enum! {
    /// 2035 Portable Computing Form Factor governing thermal dissipation ceiling, unified RAM/VRAM,
    /// NVMe storage bays, physical interface ports, and carry concealment.
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum PortableComputeFormFactor [count = 5] {
        SmartGlassesHud => { code: "SMART_GLASSES_HUD", label: "AR Smart Glasses / Tactical HUD (3.5 W, 8 GB)" },
        HardenedSmartphone => { code: "HARDENED_SMARTPHONE", label: "Hardened Burner Smartphone (10 W, 48 GB)" },
        RuggedTacticalTablet => { code: "RUGGED_TABLET", label: "Rugged Tactical Field Tablet (30 W, 128 GB)" },
        #[default]
        FieldCyberDeckLaptop => { code: "FIELD_CYBER_DECK", label: "Field Cyber-Deck / Rugged Laptop (95 W, 256 GB)" },
        PortablePelicanComputeNode => { code: "PELICAN_COMPUTE_NODE", label: "Man-Portable Pelican Compute Cluster (450 W, 1 TB)" },
    }
}

/// Physical, thermal, memory, storage, interface-port, and cost baseline for a [`PortableComputeFormFactor`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PortableComputeFormFactorSpec {
    pub id: PortableComputeFormFactor,
    pub base_mass_kg: f64,
    pub length_cm: f64,
    pub thermal_cap_w: f64,
    pub base_battery_wh: f64,
    pub base_tops: f64,
    pub max_ram_gb: i32,
    pub max_storage_tb: i32,
    pub max_interface_ports: usize,
    pub default_carry_slot: CarrySlotKind,
    pub base_cost_usd: i32,
}

/// Canonical 5-entry Portable Computing Form Factor Catalog.
pub const PORTABLE_COMPUTE_FORM_FACTORS: [PortableComputeFormFactorSpec; 5] = [
    PortableComputeFormFactorSpec {
        id: PortableComputeFormFactor::SmartGlassesHud,
        base_mass_kg: 0.08,
        length_cm: 15.0,
        thermal_cap_w: 3.5,
        base_battery_wh: 4.0,
        base_tops: 30.0,
        max_ram_gb: 8,
        max_storage_tb: 1,
        max_interface_ports: 0,
        default_carry_slot: CarrySlotKind::WornOnBodyOrHead,
        base_cost_usd: 1_200,
    },
    PortableComputeFormFactorSpec {
        id: PortableComputeFormFactor::HardenedSmartphone,
        base_mass_kg: 0.21,
        length_cm: 15.5,
        thermal_cap_w: 10.0,
        base_battery_wh: 28.0,
        base_tops: 250.0,
        max_ram_gb: 48,
        max_storage_tb: 8,
        max_interface_ports: 1,
        default_carry_slot: CarrySlotKind::JacketOrShirtPocket,
        base_cost_usd: 950,
    },
    PortableComputeFormFactorSpec {
        id: PortableComputeFormFactor::RuggedTacticalTablet,
        base_mass_kg: 0.85,
        length_cm: 24.0,
        thermal_cap_w: 30.0,
        base_battery_wh: 85.0,
        base_tops: 800.0,
        max_ram_gb: 128,
        max_storage_tb: 32,
        max_interface_ports: 3,
        default_carry_slot: CarrySlotKind::ChestRigMagOrAdminPouch,
        base_cost_usd: 2_400,
    },
    PortableComputeFormFactorSpec {
        id: PortableComputeFormFactor::FieldCyberDeckLaptop,
        base_mass_kg: 2.10,
        length_cm: 32.0,
        thermal_cap_w: 95.0,
        base_battery_wh: 160.0,
        base_tops: 3_500.0,
        max_ram_gb: 256,
        max_storage_tb: 128,
        max_interface_ports: 6,
        default_carry_slot: CarrySlotKind::PackQuickAdminPocket,
        base_cost_usd: 4_800,
    },
    PortableComputeFormFactorSpec {
        id: PortableComputeFormFactor::PortablePelicanComputeNode,
        base_mass_kg: 8.50,
        length_cm: 52.0,
        thermal_cap_w: 450.0,
        base_battery_wh: 750.0,
        base_tops: 16_000.0,
        max_ram_gb: 1_024,
        max_storage_tb: 512,
        max_interface_ports: 8,
        default_carry_slot: CarrySlotKind::PackMainCompartment,
        base_cost_usd: 24_000,
    },
];

impl_static_catalog!(PortableComputeFormFactor => PortableComputeFormFactorSpec : PORTABLE_COMPUTE_FORM_FACTORS);

define_coded_enum! {
    /// Silicon accelerator module installed inside a portable computing unit.
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum ComputeAcceleratorTier [count = 4] {
        #[default]
        StandardSoc => { code: "STANDARD_SOC", label: "Standard CFET Mobile SoC (1.0x)" },
        CrossbarEdgeNpu => { code: "CROSSBAR_NPU", label: "Mixed-Signal Analog Crossbar NPU (2.4x TOPS, Local AI)" },
        FpgaHardwareFuzzer => { code: "FPGA_FUZZER", label: "Reconfigurable FPGA Protocol & Bitstream Fuzzer (-1 Tap/Hack)" },
        DualNpuFpgaSuite => { code: "DUAL_NPU_FPGA", label: "Dual Analog NPU + FPGA Side-Channel Suite (3.0x TOPS, -2 Hack)" },
    }
}

define_coded_enum! {
    /// Solid-state NVMe encrypted storage array capacity (clamped by form factor bay limits).
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum StorageCapacityTier [count = 6] {
        Storage1Tb => { code: "TB_1", label: "1 TB Hardware-Encrypted NVMe" },
        Storage4Tb => { code: "TB_4", label: "4 TB Hardware-Encrypted NVMe" },
        #[default]
        Storage16Tb => { code: "TB_16", label: "16 TB Dual-Channel NVMe Array" },
        Storage64Tb => { code: "TB_64", label: "64 TB High-Density NAND Vault" },
        Storage256Tb => { code: "TB_256", label: "256 TB U.2 RAID Exfiltration Array" },
        Storage512Tb => { code: "TB_512", label: "512 TB Datacenter-Mirror Suitcase Array" },
    }
}

impl StorageCapacityTier {
    #[must_use]
    pub const fn capacity_tb(self) -> i32 {
        match self {
            Self::Storage1Tb => 1,
            Self::Storage4Tb => 4,
            Self::Storage16Tb => 16,
            Self::Storage64Tb => 64,
            Self::Storage256Tb => 256,
            Self::Storage512Tb => 512,
        }
    }
}

define_coded_enum! {
    /// Specialized hardware interfaces required to physically plug into and exploit air-gapped
    /// SCADA, industrial, vehicular, optical, or cryptographic hardware systems.
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum PhysicalHackingInterfaceId [count = 10] {
        ScadaSerialRs485Modbus => { code: "RS485_MODBUS", label: "RS-485 / RS-232 / Modbus Industrial PLC Bridge" },
        VehicleDroneCanBusJ1939 => { code: "CAN_BUS_J1939", label: "CAN-Bus / J1939 Vehicle, Elevator & UGV Bus Tap" },
        IndustrialEthernetProfibusM12 => { code: "M12_PROFIBUS", label: "Rugged M12 EtherCAT / PROFINET Substation Adapter" },
        HardwareDebugJtagSwdUart => { code: "JTAG_SWD_UART", label: "Pogo-Pin JTAG / SWD / UART Firmware Debugger" },
        ChipOffSpiI2cFlashProgrammer => { code: "SPI_CHIP_OFF", label: "SOIC-8 / BGA Chip-Off SPI/I2C Flash Programmer" },
        InlineEthernetPoeTapImplant => { code: "INLINE_POE_TAP", label: "Passive Inline RJ45 / PoE Hardware Tap & Implant" },
        OpticalFiberBendCouplerTap => { code: "OPTICAL_BEND_TAP", label: "Non-Intrusive Optical Fiber Bend-Coupler Sniffer" },
        ThunderboltPcieDmaBridge => { code: "PCIE_DMA_BRIDGE", label: "Thunderbolt / PCIe Direct Memory Access (DMA) Bypass" },
        TempestEmPowerSideChannelProbe => { code: "TEMPEST_DPA_PROBE", label: "TEMPEST Near-Field EM & DPA Power Side-Channel Probe" },
        NfcSmartcardWiegandCloner => { code: "NFC_WIEGAND_CLONER", label: "NFC / Smartcard / Door Wiegand Bus Sniffer & Cloner" },
    }
}

/// Cost, mass, draw, and Delta_tool specification for a [`PhysicalHackingInterfaceId`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PhysicalHackingInterfaceSpec {
    pub id: PhysicalHackingInterfaceId,
    pub mass_kg: f64,
    pub power_draw_w: f64,
    pub grants_air_gap_tap: bool,
    pub hack_delta_tool: i32,
    pub cost_usd: i32,
    pub access_class: BlackMarketRestrictionClass,
}

/// Canonical 10-entry Air-Gap & Physical Bus Hacking Interface Catalog.
pub const PHYSICAL_HACKING_INTERFACE_CATALOG: [PhysicalHackingInterfaceSpec; 10] = [
    PhysicalHackingInterfaceSpec {
        id: PhysicalHackingInterfaceId::ScadaSerialRs485Modbus,
        mass_kg: 0.14,
        power_draw_w: 1.5,
        grants_air_gap_tap: true,
        hack_delta_tool: -1,
        cost_usd: 320,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
    },
    PhysicalHackingInterfaceSpec {
        id: PhysicalHackingInterfaceId::VehicleDroneCanBusJ1939,
        mass_kg: 0.12,
        power_draw_w: 1.5,
        grants_air_gap_tap: true,
        hack_delta_tool: -1,
        cost_usd: 380,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
    },
    PhysicalHackingInterfaceSpec {
        id: PhysicalHackingInterfaceId::IndustrialEthernetProfibusM12,
        mass_kg: 0.18,
        power_draw_w: 2.0,
        grants_air_gap_tap: true,
        hack_delta_tool: -1,
        cost_usd: 640,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
    },
    PhysicalHackingInterfaceSpec {
        id: PhysicalHackingInterfaceId::HardwareDebugJtagSwdUart,
        mass_kg: 0.10,
        power_draw_w: 2.0,
        grants_air_gap_tap: true,
        hack_delta_tool: -1,
        cost_usd: 450,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
    },
    PhysicalHackingInterfaceSpec {
        id: PhysicalHackingInterfaceId::ChipOffSpiI2cFlashProgrammer,
        mass_kg: 0.22,
        power_draw_w: 3.0,
        grants_air_gap_tap: true,
        hack_delta_tool: -1,
        cost_usd: 1_100,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
    },
    PhysicalHackingInterfaceSpec {
        id: PhysicalHackingInterfaceId::InlineEthernetPoeTapImplant,
        mass_kg: 0.16,
        power_draw_w: 2.5,
        grants_air_gap_tap: true,
        hack_delta_tool: -2,
        cost_usd: 1_450,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
    },
    PhysicalHackingInterfaceSpec {
        id: PhysicalHackingInterfaceId::OpticalFiberBendCouplerTap,
        mass_kg: 0.28,
        power_draw_w: 4.5,
        grants_air_gap_tap: true,
        hack_delta_tool: -2,
        cost_usd: 4_600,
        access_class: BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto,
    },
    PhysicalHackingInterfaceSpec {
        id: PhysicalHackingInterfaceId::ThunderboltPcieDmaBridge,
        mass_kg: 0.14,
        power_draw_w: 4.0,
        grants_air_gap_tap: true,
        hack_delta_tool: -2,
        cost_usd: 2_800,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
    },
    PhysicalHackingInterfaceSpec {
        id: PhysicalHackingInterfaceId::TempestEmPowerSideChannelProbe,
        mass_kg: 0.35,
        power_draw_w: 6.0,
        grants_air_gap_tap: true,
        hack_delta_tool: -2,
        cost_usd: 6_200,
        access_class: BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto,
    },
    PhysicalHackingInterfaceSpec {
        id: PhysicalHackingInterfaceId::NfcSmartcardWiegandCloner,
        mass_kg: 0.11,
        power_draw_w: 1.5,
        grants_air_gap_tap: true,
        hack_delta_tool: -1,
        cost_usd: 540,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
    },
];

impl_static_catalog!(PhysicalHackingInterfaceId => PhysicalHackingInterfaceSpec : PHYSICAL_HACKING_INTERFACE_CATALOG);

/// Complete engineering blueprint for a portable computing & air-gap hacking rig.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PortableComputeBlueprint {
    pub name: String,
    pub form_factor: PortableComputeFormFactor,
    pub accelerator: ComputeAcceleratorTier,
    pub storage: StorageCapacityTier,
    pub aux_battery_wh: f64,
    pub interfaces: Vec<PhysicalHackingInterfaceId>,
    pub hardware_killswitches: bool,
    pub crypto_zeroize_deadman: bool,
    pub emp_faraday_chassis: bool,
    pub workshop: WorkshopFacilityTier,
    pub complexity: ProjectClockComplexity,
    pub build_outcome: BuildOutcomeQuality,
}

/// Evaluated performance, thermal/power budget, local AI 2.0 fit, air-gap capability,
/// and OPSEC profile for [`PortableComputeBlueprint`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PortableComputeDesignEval {
    pub form_factor: PortableComputeFormFactor,
    pub effective_tops: f64,
    pub effective_ram_gb: i32,
    pub effective_storage_tb: i32,
    pub ports_used: usize,
    pub ports_max: usize,
    pub idle_power_w: f64,
    pub peak_load_power_w: f64,
    pub thermal_cap_w: f64,
    pub thermally_throttled: bool,
    pub total_battery_wh: f64,
    pub runtime_idle_min: f64,
    pub runtime_peak_min: f64,
    pub compatible_local_ai_models: Vec<String>,
    pub air_gap_scada_ready: bool,
    pub intrusion_delta_tool: i32,
    pub opsec_delta_tool: i32,
    pub emp_hardened: bool,
    pub total_mass_kg: f64,
    pub length_cm: f64,
    pub default_carry_slot: CarrySlotKind,
    pub estimated_cost_usd: i32,
    pub clock_target_successes: i32,
    pub access_class: BlackMarketRestrictionClass,
    pub quirks: Vec<PrototypeQuirkId>,
    pub warnings: Vec<String>,
}

/// Evaluates a [`PortableComputeBlueprint`] enforcing form-factor thermal, RAM, storage,
/// and physical port ceilings.
#[must_use]
pub fn evaluate_portable_compute_design(
    bp: &PortableComputeBlueprint,
) -> PortableComputeDesignEval {
    let ff = bp.form_factor.spec();
    let comp = bp.complexity.spec();
    let mut warnings = Vec::new();
    let mut quirks = Vec::new();

    let (acc_tops_mult, acc_w, acc_kg, acc_hack_bonus, acc_cost, acc_access) = match bp.accelerator
    {
        ComputeAcceleratorTier::StandardSoc => (
            1.0,
            0.0,
            0.0,
            0,
            0,
            BlackMarketRestrictionClass::Class1LicensedCivilian,
        ),
        ComputeAcceleratorTier::CrossbarEdgeNpu => (
            2.4,
            12.0,
            0.14,
            0,
            1_800,
            BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
        ),
        ComputeAcceleratorTier::FpgaHardwareFuzzer => (
            1.4,
            18.0,
            0.18,
            -1,
            2_600,
            BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
        ),
        ComputeAcceleratorTier::DualNpuFpgaSuite => (
            3.0,
            28.0,
            0.30,
            -2,
            5_800,
            BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto,
        ),
    };

    let req_tb = bp.storage.capacity_tb();
    let effective_storage_tb = req_tb.min(ff.max_storage_tb);
    if req_tb > ff.max_storage_tb {
        warnings.push(format!(
            "Requested {} TB storage exceeds {} bay ceiling ({} TB max); clamped.",
            req_tb,
            bp.form_factor.label(),
            ff.max_storage_tb
        ));
    }

    let ports_used = bp.interfaces.len();
    if ports_used > ff.max_interface_ports {
        warnings.push(format!(
            "{} physical interfaces exceed {} port bays ({} max); requires external hub or larger chassis.",
            ports_used,
            bp.form_factor.label(),
            ff.max_interface_ports
        ));
    }

    let mut iface_mass_kg = 0.0;
    let mut iface_w = 0.0;
    let mut iface_cost = 0;
    let mut best_iface_hack = 0i32;
    let mut air_gap_scada_ready = false;
    let mut access_class = acc_access;

    for &iface_id in &bp.interfaces {
        let s = iface_id.spec();
        iface_mass_kg += s.mass_kg;
        iface_w += s.power_draw_w;
        iface_cost += s.cost_usd;
        best_iface_hack = best_iface_hack.min(s.hack_delta_tool);
        air_gap_scada_ready |= s.grants_air_gap_tap;
        access_class = max_access_class(access_class, s.access_class);
    }

    let raw_peak_w = (ff.thermal_cap_w * 0.65) + acc_w + iface_w;
    let thermally_throttled = raw_peak_w > ff.thermal_cap_w + 1e-6;
    if thermally_throttled {
        warnings.push(format!(
            "Compute + interface load ({raw_peak_w:.1} W) exceeds {} thermal ceiling ({:.1} W); thermal throttling active.",
            bp.form_factor.label(),
            ff.thermal_cap_w
        ));
    }
    let peak_load_power_w = (raw_peak_w.min(ff.thermal_cap_w * 1.15) * 10.0).round() / 10.0;
    let idle_power_w = ((ff.thermal_cap_w * 0.18 + 1.2) * 10.0).round() / 10.0;

    let aux_wh = bp.aux_battery_wh.clamp(0.0, 1_500.0);
    let aux_bat_kg = aux_wh / 420.0;
    let total_battery_wh = ((ff.base_battery_wh + aux_wh) * 10.0).round() / 10.0;
    let runtime_idle_min =
        ((total_battery_wh / idle_power_w.max(0.5)) * 60.0 * 10.0).round() / 10.0;
    let runtime_peak_min =
        ((total_battery_wh / peak_load_power_w.max(0.5)) * 60.0 * 10.0).round() / 10.0;

    let effective_tops =
        (ff.base_tops * acc_tops_mult * if thermally_throttled { 0.75 } else { 1.0 }).round();
    let effective_ram_gb = ff.max_ram_gb;

    let mut compatible_local_ai_models = Vec::new();
    for ai in canonical_ai_architecture_catalog() {
        if ai.vram_gb_req <= effective_ram_gb
            && f64::from(ai.power_draw_w) <= ff.thermal_cap_w * 1.25
        {
            compatible_local_ai_models.push(ai.name.to_string());
        }
    }

    let opsec_delta_tool =
        -i32::from(bp.hardware_killswitches) - i32::from(bp.crypto_zeroize_deadman);
    let intrusion_delta_tool =
        (best_iface_hack + acc_hack_bonus + if air_gap_scada_ready { -1 } else { 0 }).clamp(-4, 0);

    if bp.build_outcome == BuildOutcomeQuality::RushedOrBreached {
        quirks.push(PrototypeQuirkId::ThermalDriftBarrel);
        if bp.workshop == WorkshopFacilityTier::FieldBenchImprovised {
            quirks.push(PrototypeQuirkId::ProprietaryPartsOnly);
        }
    }

    let emp_mass = if bp.emp_faraday_chassis { 0.25 } else { 0.0 };
    let emp_cost = if bp.emp_faraday_chassis { 900 } else { 0 };
    let opsec_cost = (if bp.hardware_killswitches { 280 } else { 0 })
        + if bp.crypto_zeroize_deadman { 420 } else { 0 };
    let storage_cost = effective_storage_tb * 95;
    let aux_bat_cost = (aux_wh * 4.5).round() as i32;

    let total_mass_kg =
        ((ff.base_mass_kg + acc_kg + iface_mass_kg + aux_bat_kg + emp_mass) * 100.0).round()
            / 100.0;
    let estimated_cost_usd = (((ff.base_cost_usd + acc_cost + storage_cost + aux_bat_cost) as f64)
        * (1.0 + 0.15 * (comp.parts_cost_multiplier - 1.0)))
        .round() as i32
        + iface_cost
        + emp_cost
        + opsec_cost;

    PortableComputeDesignEval {
        form_factor: bp.form_factor,
        effective_tops,
        effective_ram_gb,
        effective_storage_tb,
        ports_used,
        ports_max: ff.max_interface_ports,
        idle_power_w,
        peak_load_power_w,
        thermal_cap_w: ff.thermal_cap_w,
        thermally_throttled,
        total_battery_wh,
        runtime_idle_min,
        runtime_peak_min,
        compatible_local_ai_models,
        air_gap_scada_ready,
        intrusion_delta_tool,
        opsec_delta_tool,
        emp_hardened: bp.emp_faraday_chassis,
        total_mass_kg,
        length_cm: ff.length_cm,
        default_carry_slot: ff.default_carry_slot,
        estimated_cost_usd,
        clock_target_successes: comp.target_successes,
        access_class,
        quirks,
        warnings,
    }
}
