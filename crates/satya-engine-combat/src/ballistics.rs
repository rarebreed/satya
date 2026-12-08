//! # Granular Firearm Engineering, Ammunition Physics & Terminal Ballistics (`05-combat`)
//!
//! Canonical Rust implementation of `docs/ttrpg/05-combat/ranged_combat_and_armor.md` §3–§7:
//! - **§3.1–§3.2 Ammunition Physics**: Cartridge chemical energy $E_{\text{chem}}$ (§3.1.1, line 127),
//!   barrel efficiency $\eta_{\text{bbl}}$ (§3.1.2, line 136), action gas retention $\eta_{\text{action}}$ (§3.1.3, line 153),
//!   and aerodynamic energy retention $E_k(d) = E_{\text{muzzle}} e^{-d/D_{\text{decay}}}$ (§3.1.4, line 168).
//! - **§3.3 & §5.1–§5.2 Firearm Subsystems**: Feed reliability (§3.3, lines 178–191), operating action mechanics
//!   (§5.1, lines 287–298), recoil impulse & center of gravity (§5.2.1–§5.2.2, lines 302–329), and barrel length,
//!   quality & mounting (§5.2.3–§5.2.4, lines 331–354).
//! - **§4.1–§4.2 Terminal Ballistics**: Logarithmic Kinetic Energy Index $I_{\text{KE}}$ (§4.1.1, lines 206–222),
//!   Caliber Crush Index $I_{\text{cal}}$ (§4.1.2, lines 224–228), Inverse-Accuracy Projectile Wobble / Yaw
//!   $W_{\text{yaw}}$ (§4.1.3, lines 230–250), Raw Ballistic Impact (§4.2, line 255), and Base Armor Penetration (§4.2, line 263).
//! - **§6.1–§6.2 Reliability, Tolerances, Jam Clearance & Strip Time**: Machining tolerance $\tau_{\text{tol}}$ vs.
//!   accuracy/reliability tradeoff (§6.1, lines 358–375) and malfunction thresholds (§6.2, lines 377–400).

use satya_engine_core::{define_coded_enum, impl_static_catalog};
use satya_schema::MaterialClass;
use serde::{Deserialize, Serialize};

define_coded_enum! {
    /// Operational firearm category for UI grouping, holster/sling defaults, and tactical classification.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum FirearmCategory [count = 11] {
        PocketBackupPistol => { code: "POCKET_PISTOL", label: "Pocket / Backup Pistols" },
        ServiceTacticalPistol => { code: "SERVICE_PISTOL", label: "Service & Tactical Handguns" },
        Revolver => { code: "REVOLVER", label: "Revolvers" },
        PdwSmg => { code: "PDW_SMG", label: "PDWs & Submachine Guns" },
        AssaultCarbineRifle => { code: "ASSAULT_CARBINE", label: "Assault Rifles & Carbines" },
        BullpupCarbine => { code: "BULLPUP_CARBINE", label: "Bullpup Carbines" },
        ShotgunBreacher => { code: "SHOTGUN", label: "Shotguns & Breachers" },
        BattleRifleDmr => { code: "BATTLE_RIFLE_DMR", label: "Battle Rifles & DMRs" },
        PrecisionSniper => { code: "PRECISION_SNIPER", label: "Precision & Long-Range Rifles" },
        SquadAutomaticLmg => { code: "LMG_SAW", label: "Squad Automatic / LMGs" },
        AntiMaterielHeavy => { code: "ANTI_MATERIEL", label: "Anti-Materiel Rifles" },
    }
}

define_coded_enum! {
    /// Canonical Ammunition Caliber identifiers (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §3.2 Table;
    /// `docs/ttrpg/05-combat/arsenal_explosives_and_tactical_gear.md` §1).
    #[repr(usize)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum AmmoCaliberId [count = 24] {
        /// `.22 LR` Subsonic/High-Velocity Rimfire (`5.6 mm`, `40 gr` bullet, `1.8 gr` powder, $L_{\text{opt}} = 40\text{ cm}$, $E_{\text{chem}} = 180\text{ J}$).
        Rimfire22Lr => { code: "rimfire22_lr", label: ".22 LR Rimfire (5.6mm)" },
        /// `.380 ACP (9×17mm Short)` (`9.0 mm`, `95 gr` bullet, `3.2 gr` powder, $L_{\text{opt}} = 9.5\text{ cm}$, $E_{\text{chem}} = 275\text{ J}$).
        Acp380 => { code: "acp380", label: ".380 ACP (9x17mm Short)" },
        /// `9×19mm Parabellum` (`9.0 mm`, `124 gr` bullet, `5.2 gr` powder, $L_{\text{opt}} = 12\text{ cm}$, $E_{\text{chem}} = 515\text{ J}$).
        Parabellum9x19 => { code: "parabellum9x19", label: "9x19mm Parabellum" },
        /// `.45 ACP` (`11.43 mm`, `230 gr` bullet, `5.6 gr` powder, $L_{\text{opt}} = 12.7\text{ cm}$, $E_{\text{chem}} = 505\text{ J}$).
        Acp45 => { code: "acp45", label: ".45 ACP (11.43x23mm)" },
        /// `10mm Auto` (`10.0 mm`, `180 gr` bullet, `9.2 gr` powder, $L_{\text{opt}} = 12.7\text{ cm}$, $E_{\text{chem}} = 880\text{ J}$).
        Auto10mm => { code: "auto10mm", label: "10mm Auto (10x25mm)" },
        /// `4.6×30mm HK AP` (`4.6 mm`, `31 gr` bullet, `6.8 gr` powder, $L_{\text{opt}} = 18\text{ cm}$, $E_{\text{chem}} = 520\text{ J}$).
        Hk46x30 => { code: "hk46x30", label: "4.6x30mm HK AP" },
        /// `5.7×28mm` (`5.7 mm`, `40 gr` bullet, `7.2 gr` powder, $L_{\text{opt}} = 26\text{ cm}$, $E_{\text{chem}} = 540\text{ J}$).
        Fn57x28 => { code: "fn57x28", label: "5.7x28mm FN" },
        /// `.357 Magnum` (`9.1 mm`, `158 gr` bullet, `14.5 gr` powder, $L_{\text{opt}} = 15\text{ cm}$, $E_{\text{chem}} = 980\text{ J}$).
        Magnum357 => { code: "magnum357", label: ".357 Magnum" },
        /// `.300 AAC Blackout Subsonic` (`7.62 mm`, `220 gr` bullet, `10.5 gr` powder, $L_{\text{opt}} = 22.9\text{ cm}$, $E_{\text{chem}} = 680\text{ J}$).
        Blackout300Subsonic => { code: "blackout300_subsonic", label: ".300 BLK Subsonic (220gr)" },
        /// `.300 AAC Blackout Supersonic` (`7.62 mm`, `110 gr` bullet, `19.5 gr` powder, $L_{\text{opt}} = 22.9\text{ cm}$, $E_{\text{chem}} = 1840\text{ J}$).
        Blackout300Supersonic => { code: "blackout300_supersonic", label: ".300 BLK Supersonic (110gr)" },
        /// `5.56×45mm NATO` (`5.56 mm`, `62 gr` bullet, `27.0 gr` powder, $L_{\text{opt}} = 50.8\text{ cm}$, $E_{\text{chem}} = 1795\text{ J}$).
        Nato556x45 => { code: "nato556x45", label: "5.56x45mm NATO" },
        /// `7.62×39mm` (`7.62 mm`, `123 gr` bullet, `25.5 gr` powder, $L_{\text{opt}} = 41.5\text{ cm}$, $E_{\text{chem}} = 2100\text{ J}$).
        Soviet762x39 => { code: "soviet762x39", label: "7.62x39mm M43" },
        /// `6.5mm Creedmoor` (`6.72 mm`, `140 gr` bullet, `42.5 gr` powder, $L_{\text{opt}} = 61\text{ cm}$, $E_{\text{chem}} = 3165\text{ J}$).
        Creedmoor65 => { code: "creedmoor65", label: "6.5mm Creedmoor" },
        /// `7.62×51mm NATO (.308)` (`7.62 mm`, `147 gr` bullet, `45.0 gr` powder, $L_{\text{opt}} = 56\text{ cm}$, $E_{\text{chem}} = 3350\text{ J}$).
        Nato762x51 => { code: "nato762x51", label: "7.62x51mm NATO (.308)" },
        /// `12-Gauge (2¾" 00 Buck / Slug)` (`18.5 mm`, `437 gr` payload, `32.0 gr` powder, $L_{\text{opt}} = 51\text{ cm}$, $E_{\text{chem}} = 3150\text{ J}$).
        Gauge12 => { code: "gauge12", label: "12-Gauge (18.5mm)" },
        /// `.338 Lapua Magnum` (`8.6 mm`, `250 gr` bullet, `90.0 gr` powder, $L_{\text{opt}} = 69\text{ cm}$, $E_{\text{chem}} = 6600\text{ J}$).
        Lapua338 => { code: "lapua338", label: ".338 Lapua Magnum" },
        /// `.50 BMG (12.7×99mm)` (`12.7 mm`, `660 gr` bullet, `235.0 gr` powder, $L_{\text{opt}} = 91\text{ cm}$, $E_{\text{chem}} = 18050\text{ J}$).
        Bmg50 => { code: "bmg50", label: ".50 BMG (12.7x99mm)" },
        /// `6.5×22mm Caseless Micro-Impulse` (`2035`, `6.5 mm`, `78 gr` bullet, `6.2 gr` propellant, $L_{\text{opt}} = 14\text{ cm}$, $E_{\text{chem}} = 610\text{ J}$).
        Caseless65x22Micro => { code: "caseless65x22_micro", label: "6.5x22mm Caseless Micro (2035)" },
        /// `6.8×43mm Polymer-Cased Telescoped (CT)` (`2035`, `6.8 mm`, `135 gr` bullet, `44.0 gr` powder, $L_{\text{opt}} = 46\text{ cm}$, $E_{\text{chem}} = 3450\text{ J}$).
        PolymerTelescoped68x43 => { code: "polymer_telescoped68x43", label: "6.8x43mm Polymer CT (2035)" },
        /// `4.8×34mm Sabot Tungsten Flechette` (`2035`, `4.8 mm`, `28 gr` dart, `9.5 gr` powder, $L_{\text{opt}} = 24\text{ cm}$, $E_{\text{chem}} = 720\text{ J}$).
        Flechette48x34Sabot => { code: "flechette48x34_sabot", label: "4.8x34mm Sabot Flechette (2035)" },
        /// `9×39mm AP Composite Subsonic` (`2035`, `9.0 mm`, `255 gr` bullet, `12.8 gr` powder, $L_{\text{opt}} = 24\text{ cm}$, $E_{\text{chem}} = 890\text{ J}$).
        Subsonic9x39Whisper => { code: "subsonic9x39_whisper", label: "9x39mm AP Subsonic (2035)" },
        /// `18.5mm Caseless Programmable Breacher` (`2035`, `18.5 mm`, `380 gr` payload, `30.0 gr` propellant, $L_{\text{opt}} = 42\text{ cm}$, $E_{\text{chem}} = 2950\text{ J}$).
        Shotgun185CaselessSmart => { code: "shotgun185_caseless_smart", label: "18.5mm Caseless Breacher (2035)" },
        /// `8.6×70mm ETC Plasma-Ignited Precision` (`2035`, `8.6 mm`, `285 gr` bullet, `105.0 gr` propellant, $L_{\text{opt}} = 66\text{ cm}$, $E_{\text{chem}} = 8200\text{ J}$).
        Etc86x70HyperVel => { code: "etc86x70_hyper_vel", label: "8.6x70mm ETC Hyper-Vel (2035)" },
        /// `.40 S&W (10×22mm)` (`10.2 mm`, `180 gr` bullet, `6.8 gr` propellant, $L_{\text{opt}} = 12.0\text{ cm}$, $E_{\text{chem}} = 620\text{ J}$).
        Sw40 => { code: "sw40", label: ".40 S&W (10x22mm)" },
    }
}

define_coded_enum! {
    /// Canonical Firearm Feed Mechanism (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §3.3 Table, lines 178–191).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum WeaponFeedType [count = 6] {
        /// Detachable Box Magazine (`Rel +0`, Reload `12–16 Ticks`).
        DetachableBoxMagazine => { code: "detachable_box_magazine", label: "Detachable Box Magazine (Rel +0)" },
        /// High-Capacity Drum or Helical Magazine (`Rel -2`, Reload `20 Ticks`).
        DrumOrHelical => { code: "drum_or_helical", label: "Drum / Helical High-Cap Mag (Rel -2)" },
        /// Disintegrating-Link Belt-Fed (`Rel +0` braced, Reload `32 Ticks` solo / `14 Ticks` crew).
        BeltFed => { code: "belt_fed", label: "Belt-Fed Disintegrating Link" },
        /// Under-Barrel or Stock Tubular Magazine (`Rel +0`, Reload `6 Ticks` per shell, dynamic CoG).
        TubularMagazine => { code: "tubular_magazine", label: "Tubular Magazine (Shell-by-Shell)" },
        /// Revolving Cylinder (`Rel +1`, Reload `8 Ticks`/rd or `14 Ticks` speedloader).
        RevolvingCylinder => { code: "revolving_cylinder", label: "Revolving Cylinder (Rel +1)" },
        /// Single-Shot Breech or Fixed Internal Magazine (`Rel +1..+2`).
        SingleOrInternalFixed => { code: "single_or_internal_fixed", label: "Single-Shot / Internal Fixed (Rel +1)" },
    }
}

impl WeaponFeedType {
    /// Feed mechanism contribution to Weapon Reliability ($\text{Rel}_{\text{feed}}$, `ranged_combat_and_armor.md` §3.3 & §6.1 line 361).
    #[must_use]
    pub const fn reliability_mod(self) -> i32 {
        match self {
            Self::DetachableBoxMagazine | Self::BeltFed | Self::TubularMagazine => 0,
            Self::DrumOrHelical => -2,
            Self::RevolvingCylinder | Self::SingleOrInternalFixed => 1,
        }
    }
}

define_coded_enum! {
    /// Canonical Firearm Action Mechanism (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §3.1.3 lines 153–164 & §5.1 Table lines 287–298).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum FirearmActionType [count = 13] {
        /// Rotating-lug manual Bolt-Action ($\eta_{\text{action}} = 1.00$, $\Delta\text{Acc} = +1.5$, $\text{Rel} = +2$, $\Delta R = 0$).
        BoltAction => { code: "bolt_action", label: "Manual Bolt-Action (Acc +1.5, Rel +2)" },
        /// Single-Action (`SA`) hammer-fired locked breech ($\eta_{\text{action}} = 0.99$, $\Delta\text{Acc} = +1.0$, $\text{Rel} = +1$, $\Delta R = 0$).
        SingleAction => { code: "single_action", label: "Single-Action (SA) Locked Breech (Acc +1.0)" },
        /// Striker-fired tilting-barrel locked breech ($\eta_{\text{action}} = 0.99$, $\Delta\text{Acc} = 0.0$, $\text{Rel} = +1$, $\Delta R = 0$).
        StrikerFired => { code: "striker_fired", label: "Striker-Fired Tilting Barrel (Rel +1)" },
        /// Direct Impingement (`DI`) internal gas piston ($\eta_{\text{action}} = 0.97$, $\Delta\text{Acc} = +0.5$, $\text{Rel} = 0$, $\Delta R = -1$).
        DirectImpingement => { code: "direct_impingement", label: "Direct Impingement (DI) Gas (Acc +0.5, R -1)" },
        /// Short-Stroke Gas Piston ($\eta_{\text{action}} = 0.97$, $\Delta\text{Acc} = 0.0$, $\text{Rel} = +1$, $\Delta R = 0$).
        ShortStrokeGasPiston => { code: "short_stroke_gas_piston", label: "Short-Stroke Gas Piston (Rel +1)" },
        /// Long-Stroke Gas Piston ($\eta_{\text{action}} = 0.97$, $\Delta\text{Acc} = -0.5$, $\text{Rel} = +2$, $\Delta R = +1$).
        LongStrokeGasPiston => { code: "long_stroke_gas_piston", label: "Long-Stroke Gas Piston (Rel +2)" },
        /// Manual Pump-Action ($\eta_{\text{action}} = 0.99$, $\Delta\text{Acc} = 0.0$, $\text{Rel} = +2$, $\Delta R = 0$).
        PumpAction => { code: "pump_action", label: "Manual Pump-Action (Rel +2)" },
        /// Delayed Blowback ($\eta_{\text{action}} = 0.95$, $\Delta\text{Acc} = 0.0$, $\text{Rel} = 0$, $\Delta R = 0$).
        DelayedBlowback => { code: "delayed_blowback", label: "Delayed Blowback (Roller / Radial)" },
        /// Open-Bolt or Sear-Conversion Auto-Switch ($\eta_{\text{action}} = 0.95$, $\Delta\text{Acc} = -1.5$, $\text{Rel} = -1$, $\Delta R = 0$).
        OpenBoltOrAutoSwitch => { code: "open_bolt_or_auto_switch", label: "Open-Bolt / Auto-Switch (Acc -1.5, Rel -1)" },
        /// Double/Single-Action Revolver with Cylinder Gap ($\eta_{\text{action}} = 0.92$, $\Delta\text{Acc} = +0.5$, $\text{Rel} = +2$, $\Delta R = 0$).
        RevolverCylinderGap => { code: "revolver_cylinder_gap", label: "Revolver Cylinder Gap (Rel +2)" },
        /// `2035` Caseless Electric-Primed Rotary Breech ($\eta_{\text{action}} = 1.00$, $\Delta\text{Acc} = +1.0$, $\text{Rel} = 0$, $\Delta R = -1$).
        CaselessElectricRotaryBreech => { code: "caseless_electric_rotary_breech", label: "2035 Caseless Electric Rotary Breech" },
        /// `2035` Balanced Counter-Recoil Gas Piston ($\eta_{\text{action}} = 0.97$, $\Delta\text{Acc} = +0.5$, $\text{Rel} = +1$, $\Delta R = -2$).
        BalancedCounterRecoilPiston => { code: "balanced_counter_recoil_piston", label: "2035 Balanced Counter-Recoil Piston (R -2)" },
        /// `2035` Electrothermal-Chemical (`ETC`) Plasma Bolt ($\eta_{\text{action}} = 1.02$, $\Delta\text{Acc} = +1.5$, $\text{Rel} = 0$, $\Delta R = 0$).
        ElectrothermalPlasmaBolt => { code: "electrothermal_plasma_bolt", label: "2035 ETC Plasma Bolt (Acc +1.5, +2% E)" },
    }
}

impl FirearmActionType {
    /// Propellant gas retention factor $\eta_{\text{action}} \in [0.92, 1.02]$ (`ranged_combat_and_armor.md` §3.1.3 Table, lines 155–164).
    #[must_use]
    pub const fn gas_efficiency_factor(self) -> f64 {
        match self {
            Self::BoltAction | Self::CaselessElectricRotaryBreech => 1.00,
            Self::ElectrothermalPlasmaBolt => 1.02,
            Self::SingleAction | Self::StrikerFired | Self::PumpAction => 0.99,
            Self::DirectImpingement
            | Self::ShortStrokeGasPiston
            | Self::LongStrokeGasPiston
            | Self::BalancedCounterRecoilPiston => 0.97,
            Self::DelayedBlowback | Self::OpenBoltOrAutoSwitch => 0.95,
            Self::RevolverCylinderGap => 0.92,
        }
    }

    /// Action contribution to Intrinsic Accuracy ($\Delta\text{Acc}_{\text{action}}$, `ranged_combat_and_armor.md` §5.1 Table, lines 289–298).
    #[must_use]
    pub const fn accuracy_mod(self) -> f64 {
        match self {
            Self::BoltAction | Self::ElectrothermalPlasmaBolt => 1.5,
            Self::SingleAction | Self::CaselessElectricRotaryBreech => 1.0,
            Self::DirectImpingement
            | Self::RevolverCylinderGap
            | Self::BalancedCounterRecoilPiston => 0.5,
            Self::StrikerFired
            | Self::ShortStrokeGasPiston
            | Self::PumpAction
            | Self::DelayedBlowback => 0.0,
            Self::LongStrokeGasPiston => -0.5,
            Self::OpenBoltOrAutoSwitch => -1.5,
        }
    }

    /// Action contribution to Weapon Reliability ($\text{Rel}_{\text{action}}$, `ranged_combat_and_armor.md` §5.1 Table, lines 289–298).
    #[must_use]
    pub const fn reliability_mod(self) -> i32 {
        match self {
            Self::BoltAction
            | Self::LongStrokeGasPiston
            | Self::PumpAction
            | Self::RevolverCylinderGap => 2,
            Self::SingleAction
            | Self::StrikerFired
            | Self::ShortStrokeGasPiston
            | Self::BalancedCounterRecoilPiston => 1,
            Self::DirectImpingement
            | Self::DelayedBlowback
            | Self::CaselessElectricRotaryBreech
            | Self::ElectrothermalPlasmaBolt => 0,
            Self::OpenBoltOrAutoSwitch => -1,
        }
    }

    /// Action reciprocating-mass contribution to Base Single-Shot Recoil ($\Delta R_{\text{action}}$, `ranged_combat_and_armor.md` §5.1 lines 294–297 & §5.2.1 line 308).
    #[must_use]
    pub const fn recoil_mod(self) -> i32 {
        match self {
            Self::BalancedCounterRecoilPiston => -2,
            Self::DirectImpingement | Self::CaselessElectricRotaryBreech => -1,
            Self::LongStrokeGasPiston => 1,
            Self::BoltAction
            | Self::SingleAction
            | Self::StrikerFired
            | Self::ShortStrokeGasPiston
            | Self::PumpAction
            | Self::DelayedBlowback
            | Self::OpenBoltOrAutoSwitch
            | Self::RevolverCylinderGap
            | Self::ElectrothermalPlasmaBolt => 0,
        }
    }
}

define_coded_enum! {
    /// Barrel mounting method (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §5.2.4, lines 346–354).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum BarrelMountingType [count = 3] {
        /// Non-free-floated barrel (handguard, sling swivel, or gas/mag tube touches barrel: `-0.5` Acc).
        ClampedNonFreeFloated => { code: "clamped_non_free_floated", label: "Clamped / Non-Free-Floated (-0.5 Acc)" },
        /// Standard pistol tilting/fixed barrel (`0.0` Acc).
        StandardPistolMount => { code: "standard_pistol_mount", label: "Standard Pistol Tilting/Fixed Mount (0.0 Acc)" },
        /// Free-floating barrel cantilevered only from the receiver barrel nut (`+1.0` Acc).
        FreeFloating => { code: "free_floating", label: "Free-Floating Cantilevered Barrel (+1.0 Acc)" },
    }
}

impl BarrelMountingType {
    /// Mounting contribution to Intrinsic Accuracy ($\Delta\text{Acc}_{\text{mount}}$, `ranged_combat_and_armor.md` §5.2.4, lines 348–350).
    #[must_use]
    pub const fn accuracy_mod(self) -> f64 {
        match self {
            Self::ClampedNonFreeFloated => -0.5,
            Self::StandardPistolMount => 0.0,
            Self::FreeFloating => 1.0,
        }
    }
}

define_coded_enum! {
    /// Muzzle attachment (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §3.1.2 Table, lines 142–149).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum MuzzleDeviceType [count = 4] {
        /// Unthreaded crown or simple thread protector (`0%` energy shift, `0` Recoil).
        BareCrown => { code: "bare_crown", label: "Bare Crown / Thread Protector" },
        /// Standard birdcage or prong flash hider (`0%` energy shift, `-1` Recoil).
        FlashHider => { code: "flash_hider", label: "Flash Hider (-1 Recoil)" },
        /// Baffled muzzle brake or compensator (`-1%` velocity/energy, `-2` Recoil, `+2` side concussion).
        MuzzleBrakeCompensator => { code: "muzzle_brake_compensator", label: "Muzzle Brake / Compensator (-2 Recoil)" },
        /// Sound suppressor / silencer (`+2%` freebore velocity boost, `-1` Recoil, `-8` to `-12` acoustic signature).
        SoundSuppressor => { code: "sound_suppressor", label: "Sound Suppressor (-1 Recoil, -8..-12 HEA)" },
    }
}

impl MuzzleDeviceType {
    /// Velocity/energy efficiency shift ($\Delta\eta_{\text{muzzle}}$, `ranged_combat_and_armor.md` §3.1.2 Table, lines 144–149).
    #[must_use]
    pub const fn energy_efficiency_delta(self) -> f64 {
        match self {
            Self::BareCrown | Self::FlashHider => 0.0,
            Self::MuzzleBrakeCompensator => -0.01,
            Self::SoundSuppressor => 0.02,
        }
    }

    /// Recoil reduction modifier ($\Delta R_{\text{muzzle}}$, `ranged_combat_and_armor.md` §3.1.2 Table, lines 144–149).
    #[must_use]
    pub const fn recoil_mod(self) -> i32 {
        match self {
            Self::BareCrown => 0,
            Self::FlashHider | Self::SoundSuppressor => -1,
            Self::MuzzleBrakeCompensator => -2,
        }
    }
}

define_coded_enum! {
    /// Center of Gravity relative to the chamber and firing-hand fulcrum (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §5.2.2 Table, lines 315–329).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum CenterOfGravityProfile [count = 4] {
        /// Rear-biased Bullpup (`8–15 cm` behind chamber: `-0.5` Acc, `-1` Snap `TC`, `0` Recoil).
        RearBullpup => { code: "rear_bullpup", label: "Rear Bullpup (-0.5 Acc, -1 Snap TC)" },
        /// Chamber-centered / in-line neutral (`+0.5` Acc, `-1` Recoil).
        ChamberNeutral => { code: "chamber_neutral", label: "Chamber-Neutral (+0.5 Acc, -1 Recoil)" },
        /// Moderate forward bias (`5–14 cm` ahead of chamber: `+0.0` off-hand Acc, `-1` Recoil, `+1` Snap `TC`).
        ModerateForward => { code: "moderate_forward", label: "Moderate Forward (-1 Recoil, +1 Snap TC)" },
        /// Extreme front-heavy / overhung (`15+ cm` ahead or heavy drum: `-1.0` off-hand Acc, `-1` Recoil, `+2` Snap `TC`).
        ExtremeFrontHeavyOverhung => { code: "extreme_front_heavy_overhung", label: "Extreme Front-Heavy (-1.0 Acc, +2 Snap TC)" },
    }
}

impl CenterOfGravityProfile {
    /// Accuracy contribution ($\Delta\text{Acc}_{\text{CoG}}$, `ranged_combat_and_armor.md` §5.2.2 Table, lines 318–323).
    #[must_use]
    pub const fn accuracy_mod(self) -> f64 {
        match self {
            Self::RearBullpup => -0.5,
            Self::ChamberNeutral => 0.5,
            Self::ModerateForward => 0.0,
            Self::ExtremeFrontHeavyOverhung => -1.0,
        }
    }

    /// Recoil modifier ($\Delta R_{\text{CoG}}$, `ranged_combat_and_armor.md` §5.2.2 Table, lines 318–323).
    #[must_use]
    pub const fn recoil_mod(self) -> i32 {
        match self {
            Self::RearBullpup => 0,
            Self::ChamberNeutral | Self::ModerateForward | Self::ExtremeFrontHeavyOverhung => -1,
        }
    }
}

/// Physical and ballistic specification of a cartridge (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §3.1–§3.2, lines 121–176).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AmmunitionProfile {
    pub caliber_id: AmmoCaliberId,
    pub name: &'static str,
    pub caliber_mm: f64,
    pub bullet_mass_grains: f64,
    pub powder_charge_grains: f64,
    pub optimal_barrel_cm: f64,
    pub reference_muzzle_energy_j: f64,
    pub energy_decay_scale_m: f64,
    pub expansion_factor: f64,
    /// Sectional density & penetrator bonus ($\text{SD}_{\text{bonus}} + \Delta\text{Pen}_{\text{ammo}}$, §4.2 line 263).
    pub sectional_density_pen_bonus: i32,
    /// Ammunition manufacturing consistency ($Q_{\text{ammo}} \in [-1.5, +1.0]$, §3 Item 5 line 111 & §5.2.4 line 354).
    pub ammo_quality_q: f64,
    /// Whether this is a high-aspect-ratio spitzer that yaws early in soft tissue ($\Delta W_{\text{spitzer}} = +1$, §4.1.3 line 240).
    pub is_spitzer_early_yaw: bool,
}

impl AmmunitionProfile {
    /// Overrides load name and terminal behavior while inheriting base caliber geometry and propellant physics.
    #[must_use]
    pub const fn with_load(
        mut self,
        name: &'static str,
        expansion_factor: f64,
        sectional_density_pen_bonus: i32,
        ammo_quality_q: f64,
        is_spitzer_early_yaw: bool,
    ) -> Self {
        self.name = name;
        self.expansion_factor = expansion_factor;
        self.sectional_density_pen_bonus = sectional_density_pen_bonus;
        self.ammo_quality_q = ammo_quality_q;
        self.is_spitzer_early_yaw = is_spitzer_early_yaw;
        self
    }

    /// Overrides projectile grain weight, powder charge, barrel reference, and aerodynamic decay scale.
    #[must_use]
    pub const fn with_ballistics(
        mut self,
        caliber_mm: f64,
        bullet_mass_grains: f64,
        powder_charge_grains: f64,
        optimal_barrel_cm: f64,
        reference_muzzle_energy_j: f64,
        energy_decay_scale_m: f64,
    ) -> Self {
        self.caliber_mm = caliber_mm;
        self.bullet_mass_grains = bullet_mass_grains;
        self.powder_charge_grains = powder_charge_grains;
        self.optimal_barrel_cm = optimal_barrel_cm;
        self.reference_muzzle_energy_j = reference_muzzle_energy_j;
        self.energy_decay_scale_m = energy_decay_scale_m;
        self
    }
}

macro_rules! caliber_entry {
    (
        $id:ident, $name:literal,
        $mm:expr, $b_gr:expr, $p_gr:expr, $opt_cm:expr,
        $e_j:expr, $dec_m:expr, $exp:expr, $sd:expr, $aq:expr, $spitz:expr $(,)?
    ) => {
        AmmunitionProfile {
            caliber_id: AmmoCaliberId::$id,
            name: $name,
            caliber_mm: $mm,
            bullet_mass_grains: $b_gr,
            powder_charge_grains: $p_gr,
            optimal_barrel_cm: $opt_cm,
            reference_muzzle_energy_j: $e_j,
            energy_decay_scale_m: $dec_m,
            expansion_factor: $exp,
            sectional_density_pen_bonus: $sd,
            ammo_quality_q: $aq,
            is_spitzer_early_yaw: $spitz,
        }
    };
}

/// Canonical 24-entry baseline cartridge physics catalog (`ranged_combat_and_armor.md` §3.2).
pub const AMMO_CALIBER_CATALOG: [AmmunitionProfile; 24] = [
    caliber_entry!(
        Rimfire22Lr,
        ".22 LR Rimfire",
        5.6,
        40.0,
        1.8,
        40.0,
        180.0,
        130.0,
        1.0,
        0,
        0.0,
        false
    ),
    caliber_entry!(
        Acp380,
        ".380 ACP (9x17mm)",
        9.0,
        95.0,
        3.2,
        9.5,
        275.0,
        140.0,
        1.0,
        0,
        0.0,
        false
    ),
    caliber_entry!(
        Parabellum9x19,
        "9x19mm Parabellum",
        9.0,
        124.0,
        5.2,
        12.0,
        515.0,
        180.0,
        1.0,
        0,
        0.0,
        false
    ),
    caliber_entry!(
        Acp45, ".45 ACP", 11.43, 230.0, 5.6, 12.7, 505.0, 170.0, 1.0, 0, 0.0, false
    ),
    caliber_entry!(
        Auto10mm,
        "10mm Auto",
        10.0,
        180.0,
        9.2,
        12.7,
        880.0,
        210.0,
        1.0,
        1,
        0.0,
        false
    ),
    caliber_entry!(
        Hk46x30,
        "4.6x30mm HK",
        4.6,
        31.0,
        6.8,
        18.0,
        520.0,
        240.0,
        1.0,
        2,
        0.0,
        true
    ),
    caliber_entry!(
        Fn57x28,
        "5.7x28mm FN",
        5.7,
        40.0,
        7.2,
        26.0,
        540.0,
        260.0,
        1.0,
        2,
        0.0,
        true
    ),
    caliber_entry!(
        Magnum357,
        ".357 Magnum",
        9.1,
        158.0,
        14.5,
        15.0,
        980.0,
        230.0,
        1.0,
        1,
        0.0,
        false
    ),
    caliber_entry!(
        Blackout300Subsonic,
        ".300 AAC Blackout Subsonic",
        7.62,
        220.0,
        10.5,
        22.9,
        680.0,
        320.0,
        1.0,
        2,
        0.0,
        false
    ),
    caliber_entry!(
        Blackout300Supersonic,
        ".300 AAC Blackout Supersonic",
        7.62,
        110.0,
        19.5,
        22.9,
        1840.0,
        460.0,
        1.0,
        2,
        0.0,
        true
    ),
    caliber_entry!(
        Nato556x45,
        "5.56x45mm NATO",
        5.56,
        62.0,
        27.0,
        50.8,
        1795.0,
        520.0,
        1.0,
        2,
        0.0,
        true
    ),
    caliber_entry!(
        Soviet762x39,
        "7.62x39mm",
        7.62,
        123.0,
        25.5,
        41.5,
        2100.0,
        420.0,
        1.0,
        2,
        0.0,
        false
    ),
    caliber_entry!(
        Creedmoor65,
        "6.5mm Creedmoor",
        6.72,
        140.0,
        42.5,
        61.0,
        3165.0,
        950.0,
        1.0,
        3,
        0.0,
        true
    ),
    caliber_entry!(
        Nato762x51,
        "7.62x51mm NATO",
        7.62,
        147.0,
        45.0,
        56.0,
        3350.0,
        820.0,
        1.0,
        2,
        0.0,
        true
    ),
    caliber_entry!(
        Gauge12,
        "12-Gauge (2-3/4 in)",
        18.5,
        437.0,
        32.0,
        51.0,
        3150.0,
        140.0,
        1.35,
        1,
        0.0,
        false
    ),
    caliber_entry!(
        Lapua338,
        ".338 Lapua Magnum",
        8.6,
        250.0,
        90.0,
        69.0,
        6600.0,
        1350.0,
        1.0,
        4,
        0.0,
        true
    ),
    caliber_entry!(
        Bmg50,
        ".50 BMG (12.7x99mm)",
        12.7,
        660.0,
        235.0,
        91.0,
        18050.0,
        1700.0,
        1.0,
        5,
        0.0,
        false
    ),
    caliber_entry!(
        Caseless65x22Micro,
        "6.5x22mm Caseless Micro-Impulse",
        6.5,
        78.0,
        6.2,
        14.0,
        610.0,
        240.0,
        1.2,
        2,
        0.5,
        false
    ),
    caliber_entry!(
        PolymerTelescoped68x43,
        "6.8x43mm Polymer-Cased Telescoped (CT)",
        6.8,
        135.0,
        44.0,
        46.0,
        3450.0,
        880.0,
        1.15,
        3,
        0.5,
        true
    ),
    caliber_entry!(
        Flechette48x34Sabot,
        "4.8x34mm Sabot Tungsten Flechette",
        4.8,
        28.0,
        9.5,
        24.0,
        720.0,
        380.0,
        1.0,
        4,
        0.5,
        true
    ),
    caliber_entry!(
        Subsonic9x39Whisper,
        "9x39mm AP Composite Subsonic",
        9.0,
        255.0,
        12.8,
        24.0,
        890.0,
        340.0,
        1.15,
        3,
        0.5,
        false
    ),
    caliber_entry!(
        Shotgun185CaselessSmart,
        "18.5mm Caseless Programmable Breacher",
        18.5,
        380.0,
        30.0,
        42.0,
        2950.0,
        160.0,
        1.30,
        2,
        0.5,
        false
    ),
    caliber_entry!(
        Etc86x70HyperVel,
        "8.6x70mm ETC Plasma-Ignited Precision",
        8.6,
        285.0,
        105.0,
        66.0,
        8200.0,
        1650.0,
        1.15,
        5,
        1.0,
        false
    ),
    caliber_entry!(
        Sw40,
        ".40 S&W (10x22mm)",
        10.2,
        180.0,
        6.8,
        12.0,
        620.0,
        190.0,
        1.45,
        1,
        0.0,
        false
    ),
];

impl_static_catalog!(AmmoCaliberId => AmmunitionProfile : AMMO_CALIBER_CATALOG);

define_coded_enum! {
    /// Production era of a firearm design (`Modern2025` vs. `NearFuture2035`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "snake_case")]
    pub enum FirearmEra {
        #[default]
        Modern2025 => { code: "modern_2025", label: "2025 Standard" },
        NearFuture2035 => { code: "near_future_2035", label: "2035 Awakened" },
    }
}

/// Complete granular engineering profile for a Firearm (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §3, §5–§7).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GranularFirearmSpec {
    pub name: &'static str,
    #[serde(default)]
    pub era: FirearmEra,
    pub ammo: AmmunitionProfile,
    pub feed_type: WeaponFeedType,
    pub capacity_rounds: i32,
    pub action_type: FirearmActionType,
    pub unloaded_weight_kg: f64,
    pub loaded_weight_kg: f64,
    pub overall_length_cm: f64,
    pub barrel_length_cm: f64,
    /// Barrel quality modifier ($Q_{\text{bbl}} \in [-2.0, +1.5]$, §5.2.4).
    pub barrel_quality_q: f64,
    pub barrel_mounting: BarrelMountingType,
    pub muzzle_device: MuzzleDeviceType,
    pub center_of_gravity: CenterOfGravityProfile,
    /// Machining tolerance ($\tau_{\text{tol}} \in [-1.5, +1.5]$: positive boosts `Acc` and reduces `Rel`, §6.1).
    pub tolerance_tau: f64,
    /// Manufacturing & coating quality ($Q_{\text{mfg}} \in [-2, +2]$, §6.1).
    pub manufacturing_quality_q: i32,
    pub clear_jam_minor_ticks: i32,
    pub clear_jam_major_ticks: i32,
    pub strip_time_ticks: i32,
    pub cost_usd: i32,
}

satya_engine_core::impl_catalog_logistics!(GranularFirearmSpec, mass: unloaded_weight_kg, cost: cost_usd);

impl GranularFirearmSpec {
    /// Classifies this firearm into its canonical [`FirearmCategory`] from physical geometry, action, feed, and caliber.
    #[must_use]
    pub const fn category(&self) -> FirearmCategory {
        if matches!(self.ammo.caliber_id, AmmoCaliberId::Bmg50) {
            return FirearmCategory::AntiMaterielHeavy;
        }
        if matches!(self.feed_type, WeaponFeedType::BeltFed) {
            return FirearmCategory::SquadAutomaticLmg;
        }
        if matches!(
            self.ammo.caliber_id,
            AmmoCaliberId::Gauge12 | AmmoCaliberId::Shotgun185CaselessSmart
        ) {
            return FirearmCategory::ShotgunBreacher;
        }
        if matches!(self.feed_type, WeaponFeedType::RevolvingCylinder) {
            return FirearmCategory::Revolver;
        }
        if self.overall_length_cm <= 18.0 {
            return FirearmCategory::PocketBackupPistol;
        }
        if self.overall_length_cm < 35.0 {
            return FirearmCategory::ServiceTacticalPistol;
        }
        if matches!(
            self.ammo.caliber_id,
            AmmoCaliberId::Lapua338 | AmmoCaliberId::Etc86x70HyperVel
        ) || (matches!(self.action_type, FirearmActionType::BoltAction)
            && self.overall_length_cm >= 100.0)
        {
            return FirearmCategory::PrecisionSniper;
        }
        if matches!(
            self.ammo.caliber_id,
            AmmoCaliberId::Hk46x30
                | AmmoCaliberId::Fn57x28
                | AmmoCaliberId::Parabellum9x19
                | AmmoCaliberId::Caseless65x22Micro
                | AmmoCaliberId::Flechette48x34Sabot
        ) && self.overall_length_cm < 58.0
        {
            return FirearmCategory::PdwSmg;
        }
        if matches!(self.center_of_gravity, CenterOfGravityProfile::RearBullpup) {
            return FirearmCategory::BullpupCarbine;
        }
        if matches!(
            self.ammo.caliber_id,
            AmmoCaliberId::Nato762x51 | AmmoCaliberId::Creedmoor65
        ) || (matches!(self.ammo.caliber_id, AmmoCaliberId::PolymerTelescoped68x43)
            && self.overall_length_cm >= 90.0)
        {
            return FirearmCategory::BattleRifleDmr;
        }
        FirearmCategory::AssaultCarbineRifle
    }
}

/// Complete physics-derived combat output for a [`GranularFirearmSpec`] at a target range $d$
/// (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §3–§6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GranularBallisticsEvaluation {
    pub barrel_efficiency_eta: f64,
    pub action_efficiency_eta: f64,
    pub muzzle_energy_joules: f64,
    pub impact_energy_joules: f64,
    pub ke_index: i32,
    pub caliber_crush_index: i32,
    /// Intrinsic Weapon Accuracy rating $\text{Acc} \in [-4, +4]$ (§5.2.4, line 354).
    pub accuracy_acc: i32,
    pub wobble_yaw_factor: i32,
    pub raw_ballistic_impact: i32,
    pub base_armor_pen: i32,
    pub base_recoil_r: i32,
    /// Net Mechanical Reliability rating $\text{Rel} \in [-4, +4]$ (§6.1, line 361).
    pub reliability_rel: i32,
    /// CQB Overall Length crowding penalty in Clinch / tight corridors ($\max(0, \lfloor (\text{OAL} - 50)/20 \rfloor)$, §5.2.2, line 325).
    pub cqb_length_crowding_penalty: i32,
    pub clear_jam_minor_ticks: i32,
    pub clear_jam_major_ticks: i32,
    pub strip_time_ticks: i32,
}

/// Computes the reference Cartridge Chemical Energy ($E_{\text{chem}}$ in Joules) at optimal barrel length $L_{\text{opt}}$
/// from projectile mass $m_{\text{proj}}$ (grains) and propellant charge $m_{\text{prop}}$ (grains)
/// (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §3.1.1, line 127):
/// $$E_{\text{chem}} = 105.0 \cdot m_{\text{prop}} \cdot \left(\frac{m_{\text{proj}}}{m_{\text{proj}} + 2.2 \cdot m_{\text{prop}}}\right)$$
#[must_use]
pub fn compute_cartridge_chem_energy_joules(
    bullet_mass_grains: f64,
    powder_charge_grains: f64,
) -> f64 {
    let m_proj = bullet_mass_grains.max(0.0);
    let m_prop = powder_charge_grains.max(0.0);
    let denom = m_proj + 2.2 * m_prop;
    if denom <= 0.0 {
        0.0
    } else {
        105.0 * m_prop * (m_proj / denom)
    }
}

/// Evaluates the complete internal/external/terminal ballistics, accuracy, recoil, and reliability
/// of a [`GranularFirearmSpec`] at target distance `distance_m` (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §3–§6).
pub fn evaluate_granular_firearm_ballistics(
    spec: &GranularFirearmSpec,
    distance_m: f64,
) -> GranularBallisticsEvaluation {
    let ratio = (spec.barrel_length_cm / spec.ammo.optimal_barrel_cm).max(0.1);
    let barrel_efficiency_eta =
        (1.0 + 0.35 * ratio.ln()).clamp(0.60, 1.15) + spec.muzzle_device.energy_efficiency_delta();
    let action_efficiency_eta = spec.action_type.gas_efficiency_factor();
    let muzzle_energy_joules =
        spec.ammo.reference_muzzle_energy_j * barrel_efficiency_eta * action_efficiency_eta;
    let d = distance_m.max(0.0);
    let impact_energy_joules =
        muzzle_energy_joules * (-d / spec.ammo.energy_decay_scale_m.max(1.0)).exp();

    let ke_index = (1.85 * (1.0 + impact_energy_joules / 150.0).ln())
        .round()
        .clamp(1.0, 9.0) as i32;
    let caliber_crush_index = ((spec.ammo.caliber_mm * spec.ammo.expansion_factor) / 4.5)
        .round()
        .clamp(1.0, 4.0) as i32;

    let acc_barrel_len = if spec.barrel_length_cm < 9.0 {
        -1.5
    } else if spec.barrel_length_cm <= 25.0 {
        -0.5
    } else if spec.barrel_length_cm <= 44.0 {
        0.0
    } else if spec.barrel_length_cm <= 55.0 {
        0.5
    } else {
        1.0
    };
    let acc_weight = if spec.overall_length_cm < 35.0 {
        if spec.loaded_weight_kg < 0.65 {
            -0.5
        } else if spec.loaded_weight_kg > 1.3 {
            0.5
        } else {
            0.0
        }
    } else if spec.loaded_weight_kg < 2.4 {
        -0.5
    } else if spec.loaded_weight_kg >= 4.5 {
        0.5
    } else {
        0.0
    };
    let raw_acc = spec.action_type.accuracy_mod()
        + acc_weight
        + spec.center_of_gravity.accuracy_mod()
        + acc_barrel_len
        + spec.barrel_quality_q
        + spec.barrel_mounting.accuracy_mod()
        + spec.tolerance_tau
        + spec.ammo.ammo_quality_q;
    let accuracy_acc = raw_acc.round().clamp(-4.0, 4.0) as i32;

    let spitzer_bonus = i32::from(spec.ammo.is_spitzer_early_yaw && impact_energy_joules >= 800.0);
    let wobble_yaw_factor = ((1 - accuracy_acc).max(0) + spitzer_bonus).clamp(0, 3);

    let raw_ballistic_impact = ke_index + caliber_crush_index + wobble_yaw_factor;
    let base_armor_pen = (ke_index + spec.ammo.sectional_density_pen_bonus
        - caliber_crush_index.div_euclid(2)
        - wobble_yaw_factor.div_euclid(2))
    .max(1);

    let impulse_num = 0.025 * spec.ammo.bullet_mass_grains + 0.14 * spec.ammo.powder_charge_grains;
    let weight_sqrt = spec.loaded_weight_kg.max(0.3).sqrt();
    let base_recoil_r = ((impulse_num / weight_sqrt).round() as i32
        + spec.action_type.recoil_mod()
        + spec.center_of_gravity.recoil_mod()
        + spec.muzzle_device.recoil_mod())
    .max(1);

    let ammo_rel_mod = if spec.ammo.ammo_quality_q < -1.0
        || (spec.ammo.ammo_quality_q <= -0.5 && spec.tolerance_tau >= 1.0)
    {
        -1
    } else {
        0
    };
    let reliability_rel = (spec.action_type.reliability_mod() + spec.feed_type.reliability_mod()
        - (spec.tolerance_tau.round() as i32)
        + spec.manufacturing_quality_q
        + ammo_rel_mod)
        .clamp(-4, 4);

    let cqb_length_crowding_penalty = if spec.overall_length_cm > 50.0 {
        ((spec.overall_length_cm - 50.0) / 20.0).floor() as i32
    } else {
        0
    };

    GranularBallisticsEvaluation {
        barrel_efficiency_eta,
        action_efficiency_eta,
        muzzle_energy_joules,
        impact_energy_joules,
        ke_index,
        caliber_crush_index,
        accuracy_acc,
        wobble_yaw_factor,
        raw_ballistic_impact,
        base_armor_pen,
        base_recoil_r,
        reliability_rel,
        cqb_length_crowding_penalty,
        clear_jam_minor_ticks: spec.clear_jam_minor_ticks,
        clear_jam_major_ticks: spec.clear_jam_major_ticks,
        strip_time_ticks: spec.strip_time_ticks,
    }
}

macro_rules! firearm_preset {
    (
        $id:literal, $era:ident, $name:literal,
        ($cal:ident, $aname:literal, ($mm:expr, $b_gr:expr, $p_gr:expr, $opt_cm:expr, $e_j:expr, $dec_m:expr), ($exp:expr, $sd:expr, $aq:expr, $spitz:expr) $(,)?),
        $spec:tt
    ) => {
        firearm_preset!(
            @build $id, $era, $name,
            AmmoCaliberId::$cal.spec().with_load($aname, $exp, $sd, $aq, $spitz).with_ballistics($mm, $b_gr, $p_gr, $opt_cm, $e_j, $dec_m),
            $spec
        )
    };
    (
        $id:literal, $era:ident, $name:literal,
        ($cal:ident, $aname:literal, $exp:expr, $sd:expr, $aq:expr, $spitz:expr),
        $spec:tt
    ) => {
        firearm_preset!(
            @build $id, $era, $name,
            AmmoCaliberId::$cal.spec().with_load($aname, $exp, $sd, $aq, $spitz),
            $spec
        )
    };
    (
        @build $id:literal, $era:ident, $name:literal,
        $ammo:expr,
        ($feed:ident, $cap:expr, $act:ident, $u_kg:expr, $l_kg:expr, $oal_cm:expr, $bbl_cm:expr, $bq:expr, $mnt:ident, $muz:ident, $cog:ident, $tau:expr, $mq:expr, $j_min:expr, $j_maj:expr, $strp:expr, $cost:expr)
    ) => {
        (
            $id,
            GranularFirearmSpec {
                name: $name,
                era: FirearmEra::$era,
                ammo: $ammo,
                feed_type: WeaponFeedType::$feed,
                capacity_rounds: $cap,
                action_type: FirearmActionType::$act,
                unloaded_weight_kg: $u_kg,
                loaded_weight_kg: $l_kg,
                overall_length_cm: $oal_cm,
                barrel_length_cm: $bbl_cm,
                barrel_quality_q: $bq,
                barrel_mounting: BarrelMountingType::$mnt,
                muzzle_device: MuzzleDeviceType::$muz,
                center_of_gravity: CenterOfGravityProfile::$cog,
                tolerance_tau: $tau,
                manufacturing_quality_q: $mq,
                clear_jam_minor_ticks: $j_min,
                clear_jam_major_ticks: $j_maj,
                strip_time_ticks: $strp,
                cost_usd: $cost,
            },
        )
    };
}

/// Canonical preset ranged firearms for operator equipment loadouts and ballistics benchmarks.
pub const CANONICAL_FIREARM_PRESETS: &[(&str, GranularFirearmSpec)] = &[
    firearm_preset!(
        "hk416_carbine_556",
        Modern2025,
        "HK416A5 Tactical Carbine (5.56x45mm)",
        (Nato556x45, "5.56x45mm NATO M855A1", 1.15, 2, 0.5, true),
        (
            DetachableBoxMagazine,
            30,
            ShortStrokeGasPiston,
            3.12,
            3.60,
            80.5,
            36.8,
            1.0,
            FreeFloating,
            FlashHider,
            ChamberNeutral,
            0.5,
            2,
            6,
            18,
            36,
            2800
        )
    ),
    firearm_preset!(
        "sig_p320_9mm",
        Modern2025,
        "SIG P320 / M18 Sidearm (9x19mm)",
        (Parabellum9x19, "9x19mm +P JHP (124 gr)", 1.5, 0, 0.5, false),
        (
            DetachableBoxMagazine,
            17,
            StrikerFired,
            0.76,
            0.98,
            18.8,
            9.9,
            0.5,
            StandardPistolMount,
            BareCrown,
            ChamberNeutral,
            0.0,
            1,
            5,
            14,
            20,
            750
        )
    ),
    firearm_preset!(
        "mp7_pdw_57",
        Modern2025,
        "MP7A2 / P90 Suppressed PDW (5.7x28mm)",
        (Fn57x28, "5.7x28mm SS190 AP", 1.0, 3, 0.5, true),
        (
            DetachableBoxMagazine,
            40,
            ShortStrokeGasPiston,
            1.90,
            2.30,
            41.5,
            18.0,
            1.0,
            FreeFloating,
            SoundSuppressor,
            RearBullpup,
            0.5,
            2,
            6,
            16,
            30,
            2200
        )
    ),
    firearm_preset!(
        "akm_762x39",
        Modern2025,
        "Kalashnikov AKM Assault Rifle (7.62x39mm)",
        (Soviet762x39, "7.62x39mm M43 FMJ", 1.0, 2, 0.0, false),
        (
            DetachableBoxMagazine,
            30,
            LongStrokeGasPiston,
            3.30,
            4.10,
            88.0,
            41.5,
            0.0,
            ClampedNonFreeFloated,
            BareCrown,
            ModerateForward,
            -1.0,
            1,
            8,
            20,
            32,
            950
        )
    ),
    firearm_preset!(
        "benelli_m4_12ga",
        Modern2025,
        "Benelli M4 Combat Shotgun (12-Gauge)",
        (
            Gauge12,
            "12-Gauge 00 Buck / Breaching Slug",
            1.35,
            1,
            0.5,
            false
        ),
        (
            TubularMagazine,
            7,
            ShortStrokeGasPiston,
            3.82,
            4.25,
            88.5,
            47.0,
            0.5,
            ClampedNonFreeFloated,
            BareCrown,
            ModerateForward,
            0.0,
            2,
            7,
            18,
            40,
            1950
        )
    ),
    firearm_preset!(
        "scar_h_762x51",
        Modern2025,
        "FN SCAR-H / Mk17 Battle Rifle (7.62x51mm)",
        (
            Nato762x51,
            "7.62x51mm NATO M80A1 EPR (147 gr)",
            1.15,
            2,
            0.5,
            true
        ),
        (
            DetachableBoxMagazine,
            20,
            ShortStrokeGasPiston,
            3.72,
            4.35,
            96.5,
            50.8,
            1.0,
            FreeFloating,
            FlashHider,
            ChamberNeutral,
            0.5,
            2,
            6,
            18,
            34,
            3400
        )
    ),
    firearm_preset!(
        "ai_atx_65cm",
        Modern2025,
        "Accuracy Int'l AT-X Precision Rifle (6.5mm CM)",
        (
            Creedmoor65,
            "6.5mm Creedmoor 140gr Match OTM",
            (6.72, 140.0, 42.5, 56.0, 3165.0, 950.0),
            (1.4, 3, 1.0, false),
        ),
        (
            DetachableBoxMagazine,
            10,
            BoltAction,
            5.40,
            5.80,
            112.0,
            61.0,
            1.5,
            FreeFloating,
            MuzzleBrakeCompensator,
            ChamberNeutral,
            1.0,
            2,
            6,
            20,
            80,
            5200
        )
    ),
    firearm_preset!(
        "ruger_mk4_suppressed_22lr",
        Modern2025,
        "Ruger Mk IV Integrally Suppressed Covert (.22 LR)",
        (
            Rimfire22Lr,
            ".22 LR Subsonic 40gr Lead Solid",
            1.0,
            0,
            0.5,
            false
        ),
        (
            DetachableBoxMagazine,
            10,
            SingleAction,
            0.95,
            1.05,
            28.0,
            14.0,
            0.5,
            StandardPistolMount,
            SoundSuppressor,
            ChamberNeutral,
            0.5,
            1,
            6,
            16,
            24,
            1150
        )
    ),
    firearm_preset!(
        "walther_ppk_380",
        Modern2025,
        "Walther PPK/S Pocket Backup (.380 ACP)",
        (Acp380, ".380 ACP 95gr JHP", 1.35, 0, 0.0, false),
        (
            DetachableBoxMagazine,
            7,
            DelayedBlowback,
            0.59,
            0.68,
            15.5,
            8.3,
            0.0,
            StandardPistolMount,
            BareCrown,
            ChamberNeutral,
            0.0,
            1,
            6,
            16,
            24,
            680
        )
    ),
    firearm_preset!(
        "glock20_10mm",
        Modern2025,
        "Glock 20 Gen5 Heavy Duty / Backcountry (10mm Auto)",
        (
            Auto10mm,
            "10mm Auto 180gr Full-Power JHP",
            1.45,
            1,
            0.5,
            false
        ),
        (
            DetachableBoxMagazine,
            15,
            StrikerFired,
            0.87,
            1.15,
            20.5,
            11.7,
            0.5,
            StandardPistolMount,
            BareCrown,
            ChamberNeutral,
            0.0,
            1,
            8,
            20,
            28,
            720
        )
    ),
    firearm_preset!(
        "mp7a2_46x30",
        Modern2025,
        "HK MP7A2 Personal Defense Weapon (4.6x30mm)",
        (
            Hk46x30,
            "4.6x30mm DM11 AP (31gr Steel Penetrator)",
            1.0,
            3,
            0.5,
            true
        ),
        (
            DetachableBoxMagazine,
            40,
            ShortStrokeGasPiston,
            1.90,
            2.25,
            41.5,
            18.0,
            1.0,
            FreeFloating,
            SoundSuppressor,
            ChamberNeutral,
            0.5,
            2,
            6,
            18,
            32,
            2450
        )
    ),
    firearm_preset!(
        "honey_badger_300blk_sub",
        Modern2025,
        "Q Honey Badger Integrally Suppressed (.300 BLK Sub)",
        (
            Blackout300Subsonic,
            ".300 AAC Blackout 220gr Subsonic OTM",
            1.25,
            2,
            0.5,
            false
        ),
        (
            DetachableBoxMagazine,
            30,
            DirectImpingement,
            2.05,
            2.65,
            64.0,
            17.8,
            1.0,
            FreeFloating,
            SoundSuppressor,
            ChamberNeutral,
            0.5,
            2,
            8,
            22,
            48,
            3300
        )
    ),
    firearm_preset!(
        "mcx_rattler_300blk_super",
        Modern2025,
        "SIG MCX Rattler LT Short Carbine (.300 BLK Super)",
        (
            Blackout300Supersonic,
            ".300 AAC Blackout 110gr TAC-TX Supersonic",
            1.35,
            2,
            0.5,
            true
        ),
        (
            DetachableBoxMagazine,
            30,
            ShortStrokeGasPiston,
            2.70,
            3.20,
            60.0,
            22.9,
            1.0,
            FreeFloating,
            FlashHider,
            ChamberNeutral,
            0.5,
            2,
            8,
            22,
            44,
            2950
        )
    ),
    firearm_preset!(
        "saiga12_mag_shotgun",
        Modern2025,
        "Saiga-12K Mag-Fed Semi-Auto Shotgun (12-Gauge)",
        (
            Gauge12,
            "12-Gauge 00 Buck / Breaching Slug",
            1.35,
            1,
            0.0,
            false
        ),
        (
            DetachableBoxMagazine,
            10,
            LongStrokeGasPiston,
            3.60,
            4.45,
            94.0,
            48.0,
            0.0,
            ClampedNonFreeFloated,
            BareCrown,
            ModerateForward,
            -0.5,
            1,
            8,
            22,
            36,
            1450
        )
    ),
    firearm_preset!(
        "m249_saw_556",
        Modern2025,
        "FN M249 SAW Squad Automatic Weapon (5.56x45mm)",
        (Nato556x45, "5.56x45mm NATO M855A1 Belt", 1.15, 2, 0.0, true),
        (
            BeltFed,
            200,
            OpenBoltOrAutoSwitch,
            7.50,
            10.20,
            104.0,
            46.5,
            0.5,
            ClampedNonFreeFloated,
            FlashHider,
            ModerateForward,
            -0.5,
            1,
            12,
            34,
            90,
            6200
        )
    ),
    firearm_preset!(
        "trg42_338_lapua",
        Modern2025,
        "Sako TRG-42 Long-Range Precision (.338 Lapua)",
        (
            Lapua338,
            ".338 Lapua Magnum 250gr Scenar / AP",
            1.15,
            4,
            1.0,
            false
        ),
        (
            DetachableBoxMagazine,
            5,
            BoltAction,
            5.80,
            6.40,
            120.0,
            69.0,
            1.5,
            FreeFloating,
            MuzzleBrakeCompensator,
            ChamberNeutral,
            1.0,
            2,
            6,
            20,
            80,
            7800
        )
    ),
    firearm_preset!(
        "barrett_m107_50bmg",
        Modern2025,
        "Barrett M107A1 Anti-Materiel Rifle (.50 BMG)",
        (Bmg50, ".50 BMG 660gr M33 / Mk211 API", 1.0, 5, 0.5, false),
        (
            DetachableBoxMagazine,
            10,
            ShortStrokeGasPiston,
            13.50,
            15.20,
            144.8,
            73.7,
            1.0,
            FreeFloating,
            MuzzleBrakeCompensator,
            ModerateForward,
            0.5,
            2,
            10,
            32,
            120,
            13500
        )
    ),
    firearm_preset!(
        "kestrel_c65_caseless_micro",
        NearFuture2035,
        "Kestrel C65 Caseless Pocket Micro (6.5x22mm Caseless)",
        (
            Caseless65x22Micro,
            "6.5x22mm Caseless 78gr Copper-Core",
            1.2,
            2,
            0.5,
            false
        ),
        (
            DetachableBoxMagazine,
            14,
            CaselessElectricRotaryBreech,
            0.44,
            0.52,
            14.2,
            7.8,
            0.5,
            StandardPistolMount,
            BareCrown,
            ChamberNeutral,
            0.5,
            2,
            7,
            18,
            22,
            1450
        )
    ),
    firearm_preset!(
        "sable_whisper_22_sleeve",
        NearFuture2035,
        "Sable-22 Carbon Sleeve-Gun (.22 LR Subsonic)",
        (
            Rimfire22Lr,
            ".22 LR 40gr Segmented Subsonic",
            1.15,
            0,
            0.5,
            false
        ),
        (
            DetachableBoxMagazine,
            10,
            SingleAction,
            0.50,
            0.58,
            17.5,
            9.2,
            0.5,
            StandardPistolMount,
            SoundSuppressor,
            ChamberNeutral,
            0.5,
            2,
            6,
            16,
            18,
            1280
        )
    ),
    firearm_preset!(
        "hk_usp45_tactical",
        Modern2025,
        "HK USP45 Tactical Suppressed Sidearm (.45 ACP)",
        (
            Acp45,
            ".45 ACP +P 230gr Bonded JHP",
            (11.43, 230.0, 5.6, 12.7, 505.0, 165.0),
            (1.55, 0, 0.5, false),
        ),
        (
            DetachableBoxMagazine,
            12,
            SingleAction,
            0.86,
            1.12,
            21.8,
            12.9,
            0.5,
            StandardPistolMount,
            SoundSuppressor,
            ChamberNeutral,
            0.0,
            2,
            6,
            16,
            22,
            1350
        )
    ),
    firearm_preset!(
        "chiappa_rhino_357",
        Modern2025,
        "Chiappa Rhino 40DS Low-Bore Revolver (.357 Magnum)",
        (
            Magnum357,
            ".357 Magnum 158gr Semi-Jacketed HP",
            (9.1, 158.0, 14.5, 15.0, 980.0, 215.0),
            (1.45, 1, 0.5, false),
        ),
        (
            RevolvingCylinder,
            6,
            RevolverCylinderGap,
            0.85,
            1.05,
            21.6,
            10.2,
            0.5,
            StandardPistolMount,
            BareCrown,
            ChamberNeutral,
            0.5,
            2,
            4,
            12,
            30,
            1180
        )
    ),
    firearm_preset!(
        "aegis_p9_smart_sidearm",
        NearFuture2035,
        "Aegis P9 Counter-Mass Smart Sidearm (9x19mm)",
        (
            Parabellum9x19,
            "9x19mm +P+ 115gr Copper Monolithic",
            (9.0, 115.0, 6.1, 12.0, 590.0, 195.0),
            (1.45, 1, 0.5, false),
        ),
        (
            DetachableBoxMagazine,
            19,
            BalancedCounterRecoilPiston,
            0.74,
            0.94,
            19.6,
            11.4,
            1.0,
            StandardPistolMount,
            FlashHider,
            ChamberNeutral,
            0.5,
            2,
            6,
            16,
            20,
            1650
        )
    ),
    firearm_preset!(
        "vanguard_x65_caseless_pistol",
        NearFuture2035,
        "Vanguard X65 High-Cap Caseless Service Pistol (6.5x22mm)",
        (
            Caseless65x22Micro,
            "6.5x22mm Caseless 78gr AP-Tip",
            1.2,
            2,
            0.5,
            false
        ),
        (
            DetachableBoxMagazine,
            25,
            CaselessElectricRotaryBreech,
            0.70,
            0.86,
            19.8,
            12.5,
            1.0,
            StandardPistolMount,
            BareCrown,
            ChamberNeutral,
            0.5,
            2,
            7,
            18,
            22,
            2100
        )
    ),
    firearm_preset!(
        "kodiak_m35_10mm_comp",
        NearFuture2035,
        "Kodiak M35 Integral-Comp Heavy Pistol (10mm Auto)",
        (
            Auto10mm,
            "10mm Auto 180gr Hard-Cast Penetrator",
            1.25,
            2,
            0.5,
            false
        ),
        (
            DetachableBoxMagazine,
            18,
            BalancedCounterRecoilPiston,
            1.02,
            1.28,
            22.5,
            13.2,
            1.0,
            StandardPistolMount,
            MuzzleBrakeCompensator,
            ChamberNeutral,
            0.5,
            2,
            7,
            18,
            26,
            1850
        )
    ),
    firearm_preset!(
        "spectre_f48_flechette_pdw",
        NearFuture2035,
        "Spectre F48 Sabot Flechette PDW (4.8x34mm)",
        (
            Flechette48x34Sabot,
            "4.8x34mm Tungsten Sabot Flechette",
            1.0,
            4,
            0.5,
            true
        ),
        (
            DetachableBoxMagazine,
            50,
            BalancedCounterRecoilPiston,
            1.52,
            1.85,
            39.0,
            21.0,
            1.0,
            FreeFloating,
            SoundSuppressor,
            ChamberNeutral,
            0.5,
            2,
            6,
            18,
            30,
            3600
        )
    ),
    firearm_preset!(
        "hornet_c65_caseless_smg",
        NearFuture2035,
        "Hornet C65 Folding Caseless Briefcase SMG (6.5x22mm)",
        (
            Caseless65x22Micro,
            "6.5x22mm Caseless 78gr Duty",
            1.2,
            2,
            0.5,
            false
        ),
        (
            DrumOrHelical,
            60,
            CaselessElectricRotaryBreech,
            1.65,
            2.05,
            36.5,
            16.5,
            0.5,
            FreeFloating,
            SoundSuppressor,
            ChamberNeutral,
            0.5,
            2,
            8,
            22,
            32,
            3100
        )
    ),
    firearm_preset!(
        "manta_9mm_counter_smg",
        NearFuture2035,
        "Manta-9 Balanced Counter-Mass Suppressed SMG (9x19mm)",
        (
            Parabellum9x19,
            "9x19mm Subsonic 147gr Match JHP",
            (9.0, 147.0, 4.5, 12.0, 445.0, 175.0),
            (1.45, 0, 0.5, false),
        ),
        (
            DetachableBoxMagazine,
            35,
            BalancedCounterRecoilPiston,
            2.05,
            2.45,
            49.5,
            19.0,
            1.0,
            FreeFloating,
            SoundSuppressor,
            ChamberNeutral,
            0.5,
            2,
            6,
            16,
            26,
            2750
        )
    ),
    firearm_preset!(
        "voss_m32_ngsw_68ct",
        NearFuture2035,
        "Voss M32 NGSW Polymer-CT Assault Carbine (6.8x43mm CT)",
        (
            PolymerTelescoped68x43,
            "6.8x43mm Polymer-CT 135gr Tungsten-Core",
            1.15,
            3,
            0.5,
            true
        ),
        (
            DetachableBoxMagazine,
            25,
            BalancedCounterRecoilPiston,
            2.95,
            3.45,
            78.0,
            38.0,
            1.0,
            FreeFloating,
            SoundSuppressor,
            ChamberNeutral,
            0.5,
            2,
            6,
            18,
            34,
            4800
        )
    ),
    firearm_preset!(
        "kestrel_b68_bullpup_ct",
        NearFuture2035,
        "Kestrel B68 Forward-Eject Bullpup Carbine (6.8x43mm CT)",
        (
            PolymerTelescoped68x43,
            "6.8x43mm Polymer-CT 135gr EPR",
            1.15,
            3,
            0.5,
            true
        ),
        (
            DetachableBoxMagazine,
            25,
            ShortStrokeGasPiston,
            2.75,
            3.25,
            66.0,
            44.0,
            1.0,
            FreeFloating,
            FlashHider,
            RearBullpup,
            0.5,
            2,
            7,
            20,
            38,
            4400
        )
    ),
    firearm_preset!(
        "as35_wraith_9x39_sub",
        NearFuture2035,
        "AS-35 Wraith Integrally Suppressed Carbine (9x39mm Subsonic)",
        (
            Subsonic9x39Whisper,
            "9x39mm AP-Composite 255gr Subsonic",
            1.15,
            3,
            0.5,
            false
        ),
        (
            DetachableBoxMagazine,
            30,
            BalancedCounterRecoilPiston,
            2.35,
            2.85,
            68.0,
            24.0,
            1.0,
            FreeFloating,
            SoundSuppressor,
            ChamberNeutral,
            0.5,
            2,
            6,
            18,
            32,
            3900
        )
    ),
    firearm_preset!(
        "aegis_f48_hyper_carbine",
        NearFuture2035,
        "Aegis F48 Hyper-Velocity Flechette Carbine (4.8x34mm)",
        (
            Flechette48x34Sabot,
            "4.8x34mm Tungsten Sabot Long-Dart",
            1.0,
            4,
            0.5,
            true
        ),
        (
            DetachableBoxMagazine,
            45,
            BalancedCounterRecoilPiston,
            2.45,
            2.95,
            71.0,
            34.0,
            1.0,
            FreeFloating,
            MuzzleBrakeCompensator,
            ChamberNeutral,
            0.5,
            2,
            6,
            18,
            32,
            4100
        )
    ),
    firearm_preset!(
        "rem870_mcs_breacher_12ga",
        Modern2025,
        "Remington 870 MCS Entry Breacher (12-Gauge Pump)",
        (
            Gauge12,
            "12-Gauge 00 Buck / Breaching Slug",
            1.35,
            1,
            0.0,
            false
        ),
        (
            TubularMagazine,
            4,
            PumpAction,
            2.55,
            2.90,
            62.0,
            35.5,
            0.0,
            ClampedNonFreeFloated,
            BareCrown,
            ModerateForward,
            -0.5,
            1,
            5,
            16,
            28,
            880
        )
    ),
    firearm_preset!(
        "cerberus_s18_caseless_shotgun",
        NearFuture2035,
        "Cerberus S18 Caseless Bullpup Combat Shotgun (18.5mm)",
        (
            Shotgun185CaselessSmart,
            "18.5mm Caseless Programmable Tungsten/Slug",
            1.30,
            2,
            0.5,
            false
        ),
        (
            DetachableBoxMagazine,
            14,
            CaselessElectricRotaryBreech,
            3.05,
            3.65,
            69.0,
            42.0,
            0.5,
            FreeFloating,
            MuzzleBrakeCompensator,
            RearBullpup,
            0.5,
            2,
            7,
            20,
            36,
            4600
        )
    ),
    firearm_preset!(
        "halberd_dmr_68ct",
        NearFuture2035,
        "Halberd M33 Suppressed Squad DMR (6.8x43mm CT)",
        (
            PolymerTelescoped68x43,
            "6.8x43mm Polymer-CT 135gr Match AP",
            1.15,
            3,
            1.0,
            true
        ),
        (
            DetachableBoxMagazine,
            20,
            ShortStrokeGasPiston,
            3.65,
            4.25,
            95.0,
            50.8,
            1.5,
            FreeFloating,
            SoundSuppressor,
            ChamberNeutral,
            0.5,
            2,
            6,
            18,
            34,
            5900
        )
    ),
    firearm_preset!(
        "solaris_m34_65cm_dmr",
        NearFuture2035,
        "Solaris M34 Carbon Semi-Auto Match DMR (6.5mm CM)",
        (
            Creedmoor65,
            "6.5mm Creedmoor 140gr Match ELD-M",
            (6.72, 140.0, 42.5, 56.0, 3165.0, 950.0),
            (1.4, 3, 1.0, false),
        ),
        (
            DetachableBoxMagazine,
            20,
            BalancedCounterRecoilPiston,
            3.95,
            4.60,
            101.0,
            55.8,
            1.5,
            FreeFloating,
            MuzzleBrakeCompensator,
            ChamberNeutral,
            1.0,
            2,
            6,
            18,
            36,
            5400
        )
    ),
    firearm_preset!(
        "nemesis_etc_86_precision",
        NearFuture2035,
        "Nemesis-86 ETC Plasma-Ignited Precision Rifle (8.6x70mm ETC)",
        (
            Etc86x70HyperVel,
            "8.6x70mm ETC 285gr Depleted-Alloy AP",
            1.15,
            5,
            1.0,
            false
        ),
        (
            DetachableBoxMagazine,
            8,
            ElectrothermalPlasmaBolt,
            5.40,
            6.10,
            118.0,
            68.0,
            1.5,
            FreeFloating,
            MuzzleBrakeCompensator,
            ChamberNeutral,
            1.0,
            2,
            8,
            24,
            72,
            14800
        )
    ),
    firearm_preset!(
        "valkyrie_lmg_68ct",
        NearFuture2035,
        "Valkyrie-L Polymer-Belt Assault LMG (6.8x43mm CT)",
        (
            PolymerTelescoped68x43,
            "6.8x43mm Polymer-CT 135gr Linked Belt",
            1.15,
            3,
            0.5,
            true
        ),
        (
            BeltFed,
            120,
            BalancedCounterRecoilPiston,
            5.20,
            6.90,
            92.0,
            46.0,
            1.0,
            FreeFloating,
            FlashHider,
            ModerateForward,
            0.0,
            2,
            10,
            28,
            68,
            8900
        )
    ),
    firearm_preset!(
        "titan_etc_50_bullpup",
        NearFuture2035,
        "Titan-50 ETC Carbon Bullpup Anti-Materiel Rifle (.50 BMG)",
        (Bmg50, ".50 BMG 660gr Mk211 API / Sabot", 1.0, 5, 1.0, false),
        (
            DetachableBoxMagazine,
            6,
            ElectrothermalPlasmaBolt,
            9.60,
            10.80,
            112.0,
            74.0,
            1.5,
            FreeFloating,
            MuzzleBrakeCompensator,
            RearBullpup,
            0.5,
            2,
            10,
            28,
            96,
            19500
        )
    ),
    // ── Expanded 9x19mm, .40 S&W, 10mm Auto, 5.7x28mm & 4.8x34mm Sidearms ────────
    firearm_preset!(
        "glock19_gen5_9mm",
        Modern2025,
        "Glock 19 Gen5 Compact Carry (9x19mm)",
        (Parabellum9x19, "9x19mm +P JHP (124 gr)", 1.5, 0, 0.5, false),
        (
            DetachableBoxMagazine,
            15,
            StrikerFired,
            0.67,
            0.86,
            18.5,
            10.2,
            0.5,
            StandardPistolMount,
            BareCrown,
            ChamberNeutral,
            0.0,
            1,
            5,
            14,
            18,
            620
        )
    ),
    firearm_preset!(
        "sig_p365_macro_9mm",
        Modern2025,
        "SIG P365 X-Macro Concealed Carry (9x19mm)",
        (Parabellum9x19, "9x19mm +P JHP (124 gr)", 1.5, 0, 0.5, false),
        (
            DetachableBoxMagazine,
            17,
            StrikerFired,
            0.61,
            0.81,
            16.8,
            7.9,
            0.5,
            StandardPistolMount,
            MuzzleBrakeCompensator,
            ChamberNeutral,
            0.0,
            1,
            5,
            14,
            20,
            820
        )
    ),
    firearm_preset!(
        "cz_shadow2_9mm",
        Modern2025,
        "CZ Shadow 2 Competition / Duty (9x19mm)",
        (
            Parabellum9x19,
            "9x19mm 124gr NATO Match FMJ",
            1.0,
            1,
            1.0,
            false
        ),
        (
            DetachableBoxMagazine,
            19,
            SingleAction,
            1.33,
            1.56,
            21.7,
            12.0,
            1.5,
            FreeFloating,
            BareCrown,
            ChamberNeutral,
            1.0,
            2,
            6,
            16,
            22,
            1350
        )
    ),
    firearm_preset!(
        "beretta_92x_rdo_9mm",
        Modern2025,
        "Beretta 92X RDO Tactical (9x19mm)",
        (Parabellum9x19, "9x19mm +P JHP (124 gr)", 1.5, 0, 0.5, false),
        (
            DetachableBoxMagazine,
            18,
            SingleAction,
            0.94,
            1.17,
            21.7,
            11.9,
            0.5,
            StandardPistolMount,
            BareCrown,
            ChamberNeutral,
            0.5,
            1,
            5,
            15,
            20,
            890
        )
    ),
    firearm_preset!(
        "voss_s9_integral_whisper",
        NearFuture2035,
        "Voss S9 Integral Whisper Pistol (9x19mm)",
        (
            Parabellum9x19,
            "9x19mm 147gr Subsonic JHP",
            (9.0, 147.0, 4.2, 12.0, 410.0, 170.0),
            (1.45, 0, 0.5, false),
        ),
        (
            DetachableBoxMagazine,
            15,
            BalancedCounterRecoilPiston,
            0.98,
            1.19,
            24.8,
            13.5,
            1.0,
            StandardPistolMount,
            SoundSuppressor,
            ChamberNeutral,
            0.5,
            2,
            6,
            16,
            26,
            2350
        )
    ),
    firearm_preset!(
        "spectre_p9_micro_smart",
        NearFuture2035,
        "Spectre P9 Caseless-Link Micro Carry (9x19mm)",
        (
            Parabellum9x19,
            "9x19mm +P+ 115gr AP-Core",
            (9.0, 115.0, 5.8, 12.0, 560.0, 190.0),
            (1.15, 1, 0.5, false),
        ),
        (
            DetachableBoxMagazine,
            14,
            BalancedCounterRecoilPiston,
            0.56,
            0.74,
            15.8,
            8.6,
            0.5,
            StandardPistolMount,
            MuzzleBrakeCompensator,
            ChamberNeutral,
            0.5,
            2,
            6,
            16,
            24,
            1780
        )
    ),
    firearm_preset!(
        "glock22_gen5_40sw",
        Modern2025,
        "Glock 22 Gen5 Law Enforcement (.40 S&W)",
        (Sw40, ".40 S&W 180gr Bonded JHP", 1.45, 1, 0.5, false),
        (
            DetachableBoxMagazine,
            15,
            StrikerFired,
            0.81,
            1.07,
            20.4,
            11.4,
            0.5,
            StandardPistolMount,
            BareCrown,
            ChamberNeutral,
            0.0,
            1,
            6,
            15,
            20,
            660
        )
    ),
    firearm_preset!(
        "hk_p30l_40sw",
        Modern2025,
        "HK P30L V3 Tactical (.40 S&W)",
        (Sw40, ".40 S&W 180gr Bonded JHP", 1.45, 1, 0.5, false),
        (
            DetachableBoxMagazine,
            13,
            SingleAction,
            0.84,
            1.07,
            19.6,
            11.3,
            1.0,
            StandardPistolMount,
            BareCrown,
            ChamberNeutral,
            0.5,
            2,
            6,
            16,
            24,
            980
        )
    ),
    firearm_preset!(
        "sentinel_m40_compensated",
        NearFuture2035,
        "Sentinel M40 Dual-Stage Comp (.40 S&W)",
        (
            Sw40,
            ".40 S&W 165gr High-Vel Penetrator",
            (10.2, 165.0, 7.4, 12.0, 690.0, 205.0),
            (1.25, 2, 0.5, false),
        ),
        (
            DetachableBoxMagazine,
            16,
            BalancedCounterRecoilPiston,
            0.86,
            1.12,
            21.2,
            12.2,
            1.0,
            FreeFloating,
            MuzzleBrakeCompensator,
            ChamberNeutral,
            0.5,
            2,
            6,
            16,
            24,
            1950
        )
    ),
    firearm_preset!(
        "talon_c40_compact_carry",
        NearFuture2035,
        "Talon C40 Subcompact Carbon Backup (.40 S&W)",
        (Sw40, ".40 S&W 180gr Bonded JHP", 1.45, 1, 0.5, false),
        (
            DetachableBoxMagazine,
            11,
            BalancedCounterRecoilPiston,
            0.58,
            0.78,
            16.4,
            8.8,
            0.5,
            StandardPistolMount,
            MuzzleBrakeCompensator,
            ChamberNeutral,
            0.5,
            1,
            6,
            16,
            22,
            1520
        )
    ),
    firearm_preset!(
        "fn510_tactical_10mm",
        Modern2025,
        "FN 510 Tactical Suppressor-Ready (10mm Auto)",
        (
            Auto10mm,
            "10mm Auto 180gr Full-Power JHP",
            1.45,
            1,
            0.5,
            false
        ),
        (
            DetachableBoxMagazine,
            22,
            StrikerFired,
            0.91,
            1.24,
            21.1,
            12.0,
            0.5,
            StandardPistolMount,
            BareCrown,
            ChamberNeutral,
            0.5,
            1,
            7,
            18,
            24,
            1120
        )
    ),
    firearm_preset!(
        "sig_p220_legion_10mm",
        Modern2025,
        "SIG P220 Legion SAO Heavy Steel (10mm Auto)",
        (
            Auto10mm,
            "10mm Auto 200gr Hard-Cast Bear Load",
            (10.0, 200.0, 9.4, 12.7, 920.0, 220.0),
            (1.0, 2, 0.5, false),
        ),
        (
            DetachableBoxMagazine,
            8,
            SingleAction,
            1.25,
            1.42,
            22.4,
            12.7,
            1.0,
            StandardPistolMount,
            BareCrown,
            ChamberNeutral,
            1.0,
            2,
            6,
            16,
            24,
            1650
        )
    ),
    firearm_preset!(
        "valkyrie_k10_rail_pistol",
        NearFuture2035,
        "Valkyrie K10 Electrothermal Heavy Pistol (10mm Auto)",
        (
            Auto10mm,
            "10mm Auto 180gr Plasma-Ignited AP",
            (10.0, 180.0, 9.6, 12.7, 1020.0, 235.0),
            (1.15, 2, 1.0, false),
        ),
        (
            DetachableBoxMagazine,
            16,
            ElectrothermalPlasmaBolt,
            1.05,
            1.32,
            23.2,
            13.4,
            1.5,
            FreeFloating,
            MuzzleBrakeCompensator,
            ChamberNeutral,
            1.0,
            2,
            8,
            20,
            30,
            3450
        )
    ),
    firearm_preset!(
        "lynx_10_compact_woods",
        NearFuture2035,
        "Lynx-10 Titanium Compact Woodsman (10mm Auto)",
        (
            Auto10mm,
            "10mm Auto 180gr Full-Power JHP",
            1.45,
            1,
            0.5,
            false
        ),
        (
            DetachableBoxMagazine,
            12,
            BalancedCounterRecoilPiston,
            0.74,
            0.98,
            17.9,
            9.8,
            0.5,
            StandardPistolMount,
            MuzzleBrakeCompensator,
            ChamberNeutral,
            0.5,
            2,
            7,
            18,
            26,
            2150
        )
    ),
    firearm_preset!(
        "fn_fiveseven_mk3_57",
        Modern2025,
        "FN Five-seveN Mk3 MRD Sidearm (5.7x28mm)",
        (Fn57x28, "5.7x28mm SS190 AP", 1.0, 3, 0.5, false),
        (
            DetachableBoxMagazine,
            20,
            DelayedBlowback,
            0.62,
            0.76,
            20.8,
            12.2,
            0.5,
            StandardPistolMount,
            BareCrown,
            ChamberNeutral,
            0.5,
            1,
            6,
            15,
            20,
            1350
        )
    ),
    firearm_preset!(
        "ruger_57_tactical_57",
        Modern2025,
        "Ruger-5.7 Pro Field Sidearm (5.7x28mm)",
        (
            Fn57x28,
            "5.7x28mm SS197SR V-Max (40 gr)",
            (5.7, 40.0, 6.8, 26.0, 495.0, 240.0),
            (1.35, 1, 0.5, false),
        ),
        (
            DetachableBoxMagazine,
            20,
            DelayedBlowback,
            0.69,
            0.84,
            21.9,
            12.5,
            0.5,
            StandardPistolMount,
            BareCrown,
            ChamberNeutral,
            0.0,
            1,
            6,
            15,
            20,
            860
        )
    ),
    firearm_preset!(
        "needle_x57_stealth_pistol",
        NearFuture2035,
        "Needle X57 Whisper AP Sidearm (5.7x28mm)",
        (
            Fn57x28,
            "5.7x28mm SB193 Subsonic / SS190 Hybrid",
            (5.7, 48.0, 7.0, 26.0, 520.0, 250.0),
            (1.05, 3, 0.5, false),
        ),
        (
            DetachableBoxMagazine,
            22,
            BalancedCounterRecoilPiston,
            0.82,
            0.98,
            25.4,
            13.2,
            1.0,
            FreeFloating,
            SoundSuppressor,
            ChamberNeutral,
            0.5,
            2,
            6,
            16,
            26,
            2650
        )
    ),
    firearm_preset!(
        "wasp_m57_micro_ap",
        NearFuture2035,
        "Wasp M57 Subcompact Ceramic-Frame AP (5.7x28mm)",
        (Fn57x28, "5.7x28mm SS190 AP", 1.0, 3, 0.5, false),
        (
            DetachableBoxMagazine,
            15,
            BalancedCounterRecoilPiston,
            0.51,
            0.64,
            17.4,
            9.5,
            0.5,
            StandardPistolMount,
            BareCrown,
            ChamberNeutral,
            0.5,
            2,
            6,
            15,
            22,
            1890
        )
    ),
    firearm_preset!(
        "stiletto_f48_dart_pistol",
        NearFuture2035,
        "Stiletto F48 Anti-Armor Flechette Pistol (4.8x34mm)",
        (
            Flechette48x34Sabot,
            "4.8x34mm Tungsten Sabot Flechette",
            1.0,
            4,
            0.5,
            true
        ),
        (
            DetachableBoxMagazine,
            16,
            CaselessElectricRotaryBreech,
            0.78,
            0.95,
            21.6,
            13.0,
            1.0,
            FreeFloating,
            MuzzleBrakeCompensator,
            ChamberNeutral,
            1.0,
            2,
            7,
            18,
            26,
            3100
        )
    ),
];

/// Returns `true` when `id` is one of the near-future 2035 firearm designs.
#[must_use]
pub fn firearm_preset_is_2035(id: &str) -> bool {
    lookup_firearm_preset(id).is_some_and(|s| s.era == FirearmEra::NearFuture2035)
}

/// Looks up a canonical firearm preset by its slug ID (`"hk416_carbine_556"`, `"sig_p320_9mm"`, etc.).
#[must_use]
pub fn lookup_firearm_preset(id: &str) -> Option<&'static GranularFirearmSpec> {
    CANONICAL_FIREARM_PRESETS
        .iter()
        .find(|(pid, _)| *pid == id)
        .map(|(_, spec)| spec)
}

/// Static ballistic resistance profile for one [`MaterialClass`] (`docs/ttrpg/05-combat/ranged_combat_and_armor.md` §8.3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaterialBallisticProfile {
    pub material: MaterialClass,
    /// Barrier Penetration Resistance (`0..=10`) on the same integer scale as [`GranularBallisticsEvaluation::base_armor_pen`].
    pub barrier_pr: i32,
    /// Stronger internal structural member `PR` (`Some(3)` for `2×4` wood studs inside `Drywall`; `Some(5)` for `Appliance` compressors).
    pub stud_or_frame_pr: Option<i32>,
    /// Probability (`0..=100`) that a random shot through this material strikes its internal stud/frame.
    pub stud_hit_chance_pct: u8,
    /// Approximate kinetic energy shed (Joules) when perforating a standard thickness of this material.
    pub energy_loss_joules: f64,
    /// Post-barrier projectile tumble / keyholing added (`0..=2`).
    pub wobble_added: i32,
    /// Granular/fibrous media (`Brick`, `ConcreteBlock`, `Earth`, `LiveWood`, `ReinforcedConcrete`) penalize
    /// ultra-light `< 60 gr` low-momentum PDW darts by `-2 Pen`.
    pub is_granular_medium: bool,
}

macro_rules! mat_profiles {
    ($( $mat:ident: pr $pr:literal, frame $fpr:expr, pct $pct:literal, loss $ej:literal J, yaw $yaw:literal, granular $gran:ident );+ $(;)?) => {
        /// Ballistic barrier table in [`MaterialClass::ALL`] declaration order (indexed by `mat as usize`).
        pub const MATERIAL_BALLISTIC_PROFILES: [MaterialBallisticProfile; MaterialClass::ALL.len()] = [
            $(MaterialBallisticProfile {
                material: MaterialClass::$mat,
                barrier_pr: $pr,
                stud_or_frame_pr: $fpr,
                stud_hit_chance_pct: $pct,
                energy_loss_joules: $ej as f64,
                wobble_added: $yaw,
                is_granular_medium: $gran,
            }),+
        ];
    };
}

mat_profiles! {
    Drywall:            pr 1,  frame Some(3), pct 10, loss 80 J,   yaw 0, granular false;
    Brick:              pr 6,  frame None,    pct 0,  loss 1550 J, yaw 2, granular true;
    ConcreteBlock:      pr 6,  frame None,    pct 0,  loss 1600 J, yaw 2, granular true;
    ReinforcedConcrete: pr 9,  frame None,    pct 0,  loss 3400 J, yaw 2, granular true;
    Glass:              pr 1,  frame None,    pct 0,  loss 60 J,   yaw 1, granular false;
    SolidWood:          pr 3,  frame None,    pct 0,  loss 380 J,  yaw 1, granular false;
    WoodFurniture:      pr 2,  frame None,    pct 0,  loss 190 J,  yaw 1, granular false;
    Upholstery:         pr 1,  frame None,    pct 0,  loss 90 J,   yaw 0, granular false;
    SheetSteel:         pr 3,  frame None,    pct 0,  loss 410 J,  yaw 1, granular false;
    ArmorSteel:         pr 10, frame None,    pct 0,  loss 4200 J, yaw 2, granular false;
    Appliance:          pr 3,  frame Some(5), pct 25, loss 450 J,  yaw 1, granular false;
    Ceramic:            pr 2,  frame None,    pct 0,  loss 210 J,  yaw 1, granular false;
    Earth:              pr 7,  frame None,    pct 0,  loss 2100 J, yaw 2, granular true;
    Foliage:            pr 0,  frame None,    pct 0,  loss 5 J,    yaw 0, granular false;
    LiveWood:           pr 7,  frame None,    pct 0,  loss 2000 J, yaw 2, granular true;
    VehicleBody:        pr 3,  frame None,    pct 0,  loss 420 J,  yaw 1, granular false;
}

/// Ballistic resistance profile for `material`.
#[must_use]
pub const fn material_ballistic_profile(
    material: MaterialClass,
) -> &'static MaterialBallisticProfile {
    &MATERIAL_BALLISTIC_PROFILES[material as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_granular_firearm_ballistics_akm_vs_65_creedmoor_and_tolerance_tradeoff() {
        let akm_chem = compute_cartridge_chem_energy_joules(123.0, 25.5);
        assert!((akm_chem - 1841.3).abs() < 5.0);

        let akm = GranularFirearmSpec {
            name: "Kalashnikov AKM (7.62x39mm)",
            era: FirearmEra::Modern2025,
            ammo: AmmunitionProfile {
                caliber_id: AmmoCaliberId::Soviet762x39,
                name: "7.62x39mm FMJ",
                caliber_mm: 7.62,
                bullet_mass_grains: 123.0,
                powder_charge_grains: 25.5,
                optimal_barrel_cm: 41.5,
                reference_muzzle_energy_j: 2100.0,
                energy_decay_scale_m: 420.0,
                expansion_factor: 1.0,
                sectional_density_pen_bonus: 2,
                ammo_quality_q: 0.0,
                is_spitzer_early_yaw: false,
            },
            feed_type: WeaponFeedType::DetachableBoxMagazine,
            capacity_rounds: 30,
            action_type: FirearmActionType::LongStrokeGasPiston,
            unloaded_weight_kg: 3.30,
            loaded_weight_kg: 4.10,
            overall_length_cm: 88.0,
            barrel_length_cm: 41.5,
            barrel_quality_q: 0.0,
            barrel_mounting: BarrelMountingType::ClampedNonFreeFloated,
            muzzle_device: MuzzleDeviceType::BareCrown,
            center_of_gravity: CenterOfGravityProfile::ModerateForward,
            tolerance_tau: -1.0,
            manufacturing_quality_q: 1,
            clear_jam_minor_ticks: 8,
            clear_jam_major_ticks: 20,
            strip_time_ticks: 32,
            cost_usd: 950,
        };

        let creedmoor_rifle = GranularFirearmSpec {
            name: "Accuracy Int'l AT-X (6.5mm Creedmoor)",
            era: FirearmEra::Modern2025,
            ammo: AmmunitionProfile {
                caliber_id: AmmoCaliberId::Creedmoor65,
                name: "6.5mm Creedmoor Match OTM",
                caliber_mm: 6.72,
                bullet_mass_grains: 140.0,
                powder_charge_grains: 42.5,
                optimal_barrel_cm: 56.0,
                reference_muzzle_energy_j: 3165.0,
                energy_decay_scale_m: 950.0,
                expansion_factor: 1.4,
                sectional_density_pen_bonus: 3,
                ammo_quality_q: 1.0,
                is_spitzer_early_yaw: false,
            },
            feed_type: WeaponFeedType::DetachableBoxMagazine,
            capacity_rounds: 10,
            action_type: FirearmActionType::BoltAction,
            unloaded_weight_kg: 5.40,
            loaded_weight_kg: 5.80,
            overall_length_cm: 112.0,
            barrel_length_cm: 61.0,
            barrel_quality_q: 1.5,
            barrel_mounting: BarrelMountingType::FreeFloating,
            muzzle_device: MuzzleDeviceType::MuzzleBrakeCompensator,
            center_of_gravity: CenterOfGravityProfile::ChamberNeutral,
            tolerance_tau: 1.0,
            manufacturing_quality_q: 2,
            clear_jam_minor_ticks: 6,
            clear_jam_major_ticks: 20,
            strip_time_ticks: 80,
            cost_usd: 5200,
        };

        let akm_15m = evaluate_granular_firearm_ballistics(&akm, 15.0);
        assert!(akm_15m.accuracy_acc < 0);
        assert!(akm_15m.wobble_yaw_factor >= 2);
        assert_eq!(akm_15m.caliber_crush_index, 2);
        assert_eq!(akm_15m.reliability_rel, 4);
        assert!(akm_15m.raw_ballistic_impact >= 9);

        let akm_400m = evaluate_granular_firearm_ballistics(&akm, 400.0);
        let cm_400m = evaluate_granular_firearm_ballistics(&creedmoor_rifle, 400.0);
        assert_eq!(cm_400m.action_efficiency_eta, 1.00);
        assert_eq!(cm_400m.accuracy_acc, 4);
        assert_eq!(cm_400m.wobble_yaw_factor, 0);
        assert!(cm_400m.impact_energy_joules > 2.0 * akm_400m.impact_energy_joules);
        assert!(cm_400m.base_armor_pen >= 7);
        assert!(akm_400m.base_armor_pen <= 4);
    }
}
