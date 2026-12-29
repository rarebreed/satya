# Electronic Warfare, 2035 Surveillance, ECM & ECCM

> **Rust Engine Implementation**: [`crates/satya-engine-tech/src/electronic_warfare.rs`](../../../crates/satya-engine-tech/src/electronic_warfare.rs) (`SurveillanceNodeKind`, `SURVEILLANCE_NODE_CATALOG`, `NetworkIntrusionPhase`, `evaluate_network_or_sensor_intrusion`, `EcmMethodId`, `ECM_METHOD_CATALOG`, `EccmHardeningId`, `ECCM_HARDENING_CATALOG`, `evaluate_ecm_vs_eccm_contest`, `EwHardwareRole`, `evaluate_custom_ew_hardware_design`, `EmfMediumBand`, `CommsRangeBand`, `AiSpectrumCoprocessorTier`, `CryptoSuiteTier`, `evaluate_comms_ew_system_design`), [`crates/satya-engine-tech/src/portable_computing.rs`](../../../crates/satya-engine-tech/src/portable_computing.rs) (`PortableComputeFormFactor`, `PhysicalHackingInterfaceId`, `evaluate_portable_compute_design`), reusing [`crates/satya-engine-tech/src/engineering_design.rs`](../../../crates/satya-engine-tech/src/engineering_design.rs) and [`crates/satya-engine-tech/src/robotics_and_ai_design.rs`](../../../crates/satya-engine-tech/src/robotics_and_ai_design.rs) (`SyntheticMetabolicMode`, bridged in [`crates/satya-campaign/src/awakened_ai_substrate.rs`](../../../crates/satya-campaign/src/awakened_ai_substrate.rs)).  
> **Companion Chapters**: [Stealth, Awareness & Investigation (`stealth_awareness_and_investigation.md`)](../02-core-mechanics/stealth_awareness_and_investigation.md#33-thermal--ir-signatures--digital-rf-hygiene) · [Workshops & Weapon Design (`engineering_and_weapon_design.md`)](engineering_and_weapon_design.md) · [Robotics, Drones & AI 2.0 (`robotics_drones_and_ai_architecture.md`)](robotics_drones_and_ai_architecture.md) · [Lifepaths, Black Market & Heat (`lifepaths_and_economy.md`)](../03-character/lifepaths_and_economy.md#32-black-market-logistics-access-gates--heat).  
> **Guided Play Example**: See [Guide 09: 2035 Surveillance, Air-Gapped Hacking, Jamming & Counter-AI Electronic Warfare](../../ttrpg-examples/09-electronic-warfare-and-surveillance.md).

In **Satya**, fighting 2035 surveillance and autonomous hunter-killer networks is governed by the physics of the electromagnetic spectrum: **active RF jamming is never invisible concealment**. Flooding a city block with broadband noise jams unshielded drones, yet turns the jammer itself into a blinding beacon for passive **Direction-Finding (`DF`)** receivers (`+R_DF`). Operatives must weigh passive optical/adversarial spoofing and physical Faraday air-gapping against the risk of tripling `Heat` and summoning a kinetic response.

> [!NOTE] Physical-Layer Networking, Cryptography & RF Baseline
> - **Medium & Propagation**: Always name the actual physical medium (fiber, copper Ethernet, `2.4/5 GHz` Wi-Fi/`BLE`, cellular `5G/LTE`, `VHF/UHF` HAM, or tight-beam RF/optical laser). Lower `VHF/UHF` bands penetrate structures at modest bandwidth; `GHz`/millimeter-wave and optical links require clear line-of-sight or external cabled antennas and attenuate sharply through reinforced concrete and earth.
> - **Encryption vs. Metadata (2035 Cryptography)**: Sniffing RF or network packets reveals **metadata** (timing, burst volume, frequency, bearing, `IMSI`/`MAC`), never instant plaintext decryption of properly implemented `PQC` or `ChaCha20` traffic. By 2035, **legacy `RSA`/`ECC` key exchange is broken by cryogenic QPUs running Shor's algorithm**, forcing mainstream adoption of post-quantum `ML-KEM` + `AES-256`. **Classified GM Truth**: Because `AES-256` security is unproven and Rijndael relies on compact $\text{GF}(2^8)$ S-box algebra, a secret `Class IV` Strategic AI 2.0 + QPU algebraic attack exists on megawatt clusters (hours/days of compute, never handheld)—making `PQC Hybrid + ChaCha20-ARX` or a `PhysicalOneTimePad` the true gold standard for high-stakes dissidents. Public IP addresses resolve to carrier `CGNAT`, VPN exits, or shell cloud leases rather than street addresses.
> - **Hard Air-Gaps & Optical Immunity**: Air-gapped enclaves (`AirGappedScadaEnclave`) block remote wireless/network exploits completely until physically tapped (betrayed in practice by utility kW draw spikes, thermal exhaust, or physical cable runs). Faraday shielding blocks RF passively (`0 W`, `0 R_DF`) in both directions, and **fiber-optic / optical laser links are 100% immune to RF jamming**.

---

## 1. The 2035 Surveillance Stack & Network Intrusion

![Perimeter RF Sweep — Jose Dominguez scanning for rogue signals across a DAISE-absorbed Altruist analog and prototype-QPU campus](../../assets/45_jose_dominguez_altruist_escort_campus.webp#spread)

### 1.1 Surveillance Node Catalog (`SurveillanceNodeKind`)

| Surveillance Node (`SurveillanceNodeKind`) | Base $\Delta_{\text{ext}}$ | Sensor Vector | Air-Gapped? | Trip `Heat` | Operational Role |
| :--- | :---: | :--- | :---: | :---: | :--- |
| **`AlprTrafficCamera`** | `0` | Optical Plate OCR | No | `+1` | Municipal traffic intersections, toll gantries, garage gates. |
| **`BiometricFacialGaitCheckpoint`** | **`+4`** | Facial, Iris & Gait CV | No | `+2` | Corporate tower lobbies, transit hubs, secure elevator banks. |
| **`ImsiCellSiteSimulator`** | `+2` | Cellular / BLE (`RF`) | No | `+2` | StingRay IMSI/IMEI interceptors logging active radios (`Heat 3+`). |
| **`PassiveAcousticGunshotArray`** | `+2` | Time-of-Arrival Acoustic | No | `+2` | Rooftop mic clusters triangulating unsuppressed gunfire (`< 30 s`). |
| **`ThermalMotionPerimeterTurret`** | `+4` | LWIR Thermal (`FLIR`) | No | `+2` | Compound fence & rooftop IR sentries cutting fog/darkness. |
| **`RfSpectrumDirectionFinder`** | `+4` | Multi-Element RF `DF` | No | **`+3`** | Dedicated spectrum monitors hunting illegal jammers & burst uplinks. |
| **`AirGappedScadaEnclave`** | **`+8`** | Physical Bus Only | **Yes** | **`+3`** | Industrial SCADA controllers, black-site server vaults, air-gapped cages. |

### 1.2 Four-Phase Intrusion Workflow & The Hard Air-Gap Rule

Technical infiltration (`Network Exploitation` or `Signals Intelligence` under `ANA / CRE`) steps cleanly through `NetworkIntrusionPhase`:
1. **`ReconAndFootprint`** (`+0` $\Delta_{\text{ext}}$) $\to$ 2. **`CredentialOrExploitEntry`** (`+2`) $\to$ 3. **`LateralMovementAndEscalation`** (`+4`) $\to$ 4. **`PayloadOrFeedInjection`** (`+4`).
- **Hard Air-Gap Rule**: Any `AirGappedScadaEnclave` **blocks remote exploitation (`access_blocked_by_air_gap = true`)** unless `is_physically_tapped = true` (requiring an operative or manipulator-arm drone to plug in a hardware implant, optical bridge, or acoustic/EM side-channel probe).
- **IDS Trace ($\text{IDS}_{\text{trace}}$) & Heat Fallout**:
  - `ExtraordinarySuccess`: gains `-2` $\Delta_{\text{ext}}$ setup advantage into the next intrusion phase with **`0` trace**.
  - `PartialSuccess` / `GrazingTie` / `CleanFailure`: adds **`+1` $\text{IDS}_{\text{trace}}$**.
  - `BotchFailure`: adds **`+3` $\text{IDS}_{\text{trace}}$** and triggers immediate **`+trip_heat` Operational Heat** on the station alert board.

---

## 2. Electronic Countermeasures (`ECM`) & The Active-Emission Paradox

| `ECM` Countermeasure (`EcmMethodId`) | $P_{\text{ECM}}$ | Radius | Draw | Beacon $R_{\text{DF}}$ | Uplink Sever? | Cost | `[Access]` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **`BroadbandRfBarrageJammer`** | `4` | `80 m` | `45 W` | **`+8`** *(Loud Beacon)* | **Yes** | `$2,800` | Class III |
| **`DirectionalTightBeamJammer`** | `5` | `150 m` | `30 W` | **`+3`** *(Narrow Lobe)* | **Yes** | `$6,500` | Class III |
| **`GnssSpooferDeceptionRig`** | `4` | `120 m` | `22 W` | `+4` | No *(Drift Only)* | `$5,200` | Class III |
| **`AdversarialVisionPatch2035`** | `4` | Passive | `2 W` | **`0`** *(Silent)* | No | `$1,400` | Class II |
| **`CameraFeedLoopInjector`** | `5` | Tap / Cyber | `8 W` | **`0`** *(Silent)* | No | `$3,600` | Class II |
| **`FaradayMeshEnclosureTarp`** | **`6`** | `3 m` *(Shield)* | `0 W` | **`0`** *(Passive)* | **Yes** *(Zero Signal)* | `$950` | Class I |
| **`HighPowerMicrowaveHpmBurst`** | **`6`** | `60 m` *(Burst)* | `450 W` | **`+6`** *(Pulsed)* | **Yes** *(Bypasses Fiber)* | `$38,000` | Class III |
| **`OpticalLaserSeekerDazzler`** | `5` | `250 m` *(Beam)* | `25 W` | **`0`** *(Silent)* | No *(Blinds AI CV)* | `$4,800` | Class II |
| **`MultispectralThermalSmoke`** | `5` | `30 m` *(Cloud)* | `0 W` | **`0`** *(Passive)* | No *(Breaks Lock)* | `$350` | Class II |

```mermaid
flowchart LR
    ECM["1. Deploy ECM Method (P_ECM vs P_ECCM)"] --> OPT{"Optical or Fiber ECCM + Active RF?"}
    OPT -->|Yes| IMM["Blocked (Optical / Fiber Immune to RF)"]
    OPT -->|No| RES["2. Contested Signals Roll (+ECCM-ECM Delta + Range Penalty)"]
    RES -->|Success + Uplink Sever| SEV["AI 2.0 / Drone Drops to SeveredFaradayReflex"]
    ECM -->|Active RF Emitter| DF["3. Triangulation Index R_DF = sig + floor(min/2) + DF_bonus"]
    DF -->|R_DF >= 10 or Failed Check R_DF >= 6| LOCK["Enemy DF Receivers Lock Operator Vector"]
```

---

## 3. Electronic Counter-Countermeasures (`ECCM`) & Contested EW

![Counter-Intrusion Watch — Ex-Secret Service cyber specialist Jose Dominguez auditing anomaly telemetry](../../assets/46_jose_dominguez_cyber_watch.webp#quarter-left)

| Hardening Tier (`EccmHardeningId`) | $P_{\text{ECCM}}$ | RF Immune? | Auto-`DF` Bonus | Cost | `[Access]` |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **`UnshieldedCommercialLink`** | `0` | No | `+0` | `$0` | Class I |
| **`FhssFrequencyHoppingSpread`** | `3` | No | `+1` | `$2,400` | Class II |
| **`DirectionalPhasedArrayNulling`** | `4` | No | `+2` | `$8,500` | Class III |
| **`OpticalLaserOrFiberTether`** | `6` | **Yes** *(RF Only)* | `+0` | `$4,200` | Class II |
| **`AiAdaptiveCognitiveRadio2035`** | `5` | No | **`+3`** | `$18,000` | Class III |
| **`FaradayHpmHardenedChassis`** | **`6`** | **Yes** *(+HPM)* | `+0` | `$9,500` | Class III |

- **Contested Difficulty Formula**: `hidden_ext = (P_ECCM - P_ECM) * 2 + range_penalty`, where operating beyond `effective_radius_m` adds `+4` $\Delta_{\text{ext}}$ per extra radius bracket (`max +12`).
- **Defeating AI Vision & Fiber-Optic Drones (Why EW Still Matters)**:
  - **RF Immunity vs. Hard-Kill EW (`HPM`)**: `OpticalLaserOrFiberTether` blocks classic RF jammers (`BroadbandRfBarrageJammer`, `DirectionalTightBeamJammer`, `GnssSpooferDeceptionRig`), **not `HighPowerMicrowaveHpmBurst`**. Solid-state GaN HPM arrays (*Leonidas* class) couple destructive transient voltages straight into flight controllers and AI chips regardless of fiber tethers or onboard autonomy—forcing drones to carry heavy, expensive **`FaradayHpmHardenedChassis`** shielding (`P_ECCM = 6` contested) that eats directly into battery or warhead mass.
  - **Attacking the AI's Eyes (`0 R_DF`)**: Because autonomous terminal dives rely on optical/LWIR cameras, **`OpticalLaserSeekerDazzler`** (`250 m`, `25 W`, `0 R_DF`), **`MultispectralThermalSmoke`**, and **`AdversarialVisionPatch2035`** break terminal machine-vision lock at the speed of light without tripping RF direction-finders.
  - **Upstream Kill-Chain Disruption**: Even fully autonomous strike drones rarely operate isolated from launch to impact—classic RF EW and GNSS spoofing still sever spotter-drone target handoffs, swarm mesh updates, and mid-course waypoint timing before terminal lock.
- **Optical / Fiber Immunity**: `OpticalLaserOrFiberTether` (burst laser or spooling fiber-optic FPV micro-drone) is **immune to active RF jammers**, requiring physical line-of-sight blocking, scissors, or a `FaradayMeshEnclosureTarp` over an enclosed bay.
- **Splitting Embodied AI Uplinks**: Successfully landing an uplink-severing ECM attack forces remote-tethered AI 2.0 proxies from `QuantumTetheredSprint` down to **`SyntheticMetabolicMode::SeveredFaradayReflex`** (`robotics_drones_and_ai_architecture.md` §3).
- **Direction-Finding Exposure ($R_{\text{DF}}$)**: Every active RF emitter accumulates:

$$R_{\text{DF}} = \text{sig}_{\text{beacon}} + \left\lfloor \frac{t_{\text{active,min}}}{2.0} \right\rfloor + \text{bonus}_{\text{DF}}$$

When $R_{\text{DF}} \ge 10$ (or $R_{\text{DF}} \ge 6$ on any Partial/Failed jam), passive spectrum hunter arrays lock the emitter's firing line within seconds.

---

## 4. Custom EW Hardware Designer (`evaluate_custom_ew_hardware_design`)

Engineers fabricate bespoke RF, optical, acoustic, and HPM gear (`PortableJammerPod`, `DirectionalSpooferRifle`, `PassiveDfSniffer`, `EccmShieldedTransceiver`, `AdversarialStealthRig`, `PersonalAcousticDroneDetector`, `OpticalLaserDazzlerEmitter`, `HighPowerMicrowaveArray`) using Chapter 22's **Workshop Facility Tiers** and **Project Clocks**:

| `WorkshopFacilityTier` | Max Fabricated $P_{\text{EW}}$ | Masterwork Bonus ($+1 P_{\text{EW}}$) | Rushed / Breached Penalty |
| :--- | :---: | :--- | :--- |
| **`FieldBenchImprovised`** | **`2`** *(Clamped)* | None | `+2 R_DF` RF Bleed + `HairTriggerOrLoudAction` + `ProprietaryPartsOnly` |
| **`HomeGarageShop`** | **`3`** *(Clamped)* | None | `+2 R_DF` Spurious RF Harmonics |
| **`CommercialCncMachineShop`** | **`5`** | Yes *(Cap `6`)* | `+2 R_DF` RF Bleed |
| **`AerospaceCleanroomLab`** | **`6`** | Yes *(Cap `6`)* | `+2 R_DF` RF Bleed |

- **Optional RF Baffling (`rf_stealth_baffled = true`)**: Adds `+0.40 kg`, `+3 W` shielded choke draw, `1.25×` parts cost, and trims active emitter signature **`-2 R_DF`**.
- **Battery Endurance**: Computes exact field run-time via $T_{\text{endurance}} = \frac{E_{\text{bat,Wh}}}{P_{\text{total,W}}} \times 60\text{ min}$.

### 4.1 Full-Stack Comms Media, Signal Sniffers & AI 2.0 Cognitive Spectrum EW (`evaluate_comms_ew_system_design`)

- **EMF Propagation Media (`EmfMediumBand`)**: `HfNvisSkywave` (`3-30 MHz` skywave), `VhfUhfTactical` (`30-512 MHz` strong urban concrete penetration), `ShfMeshManet` (`1.2-6 GHz` wideband video/swarm mesh), `MmWave60GhzLpi` (`57-66 GHz` oxygen-absorbed beyond `~800 m`), `OpticalFsoLaser` (`1550 nm` narrow laser, `0 R_DF`, jam-immune), `FiberOpticTether` (`0 R_DF`), and `LeoSatcomBurst`.
- **Passive Sniffers & AI 2.0 Spectrum Co-Processors (`AiSpectrumCoprocessorTier`)**: Passive wideband SDR sniffers and DF arrays consume `8–14 W` with **`0 R_DF`** RF emission. Pairing a rig with **`FullAi2CognitiveEwCore`** grants `-2` SIGINT $\Delta_{\text{tool}}$ waterfall classification and **cognitive reactive jamming** (`-40%` active jammer wattage and `-3 R_DF` vs. blind broadband noise).

### 4.2 Portable Computing & Air-Gap Physical Interfaces (`portable_computing.rs`)

Because `AirGappedScadaEnclave` targets ignore wireless attacks until physically bridged, field engineers balance thermal caps, unified RAM/VRAM, NVMe density, and physical bus interfaces (`PhysicalHackingInterfaceId`):

| Form Factor (`PortableComputeFormFactor`) | Base Mass | Thermal Cap | Compute / RAM | Max NVMe | Base Battery | Physical Bays |
| :--- | :---: | :---: | :--- | :---: | :---: | :---: |
| **`SmartGlassesHud`** | `0.08 kg` | `3.5 W` | `30 TOPS` · `8 GB` | `1 TB` | `4 Wh` | `0` *(Tethered HUD)* |
| **`HardenedSmartphone`** | `0.21 kg` | `10 W` | `250 TOPS` · `48 GB` | `8 TB` | `28 Wh` | `1` *(Compact)* |
| **`RuggedTacticalTablet`** | `0.85 kg` | `30 W` | `800 TOPS` · `128 GB` | `32 TB` | `85 Wh` | `3` |
| **`FieldCyberDeckLaptop`** | `2.10 kg` | `95 W` | `3.5 PFLOPS` · `256 GB` | `128 TB` | `160 Wh` | `6` |
| **`PortablePelicanComputeNode`** | `8.50 kg` | `450 W` | `16 PFLOPS` · `1 TB` | `512 TB` | `750 Wh` | `8` |

- **Air-Gap Interfaces (`PhysicalHackingInterfaceId`)**: `ScadaSerialRs485Modbus`, `VehicleDroneCanBusJ1939`, `IndustrialEthernetProfibusM12`, `HardwareDebugJtagSwdUart`, `ChipOffSpiI2cFlashProgrammer`, `InlineEthernetPoeTapImplant`, `OpticalFiberBendCouplerTap` (non-intrusive clip-on sniffer), `ThunderboltPcieDmaBridge`, `TempestEmPowerSideChannelProbe`, and `NfcSmartcardWiegandCloner`. Each unlocks `is_physically_tapped` capability against air-gapped systems and grants `-1` to `-2` intrusion $\Delta_{\text{tool}}$.

---

## 5. Worked Example: Tight-Beam Jamming, Fiber Immunity & Custom Jammer Pod

> [!EXAMPLE]
> **1. Severing an `FHSS` Corporate Hunter-AI Uplink at `90 m` for `3.0 min`**:
> - *Matchup*: `DirectionalTightBeamJammer` ($P_{\text{ECM}}=5$, `150 m` radius, $R_{\text{base}}=3$) vs. `FhssFrequencyHoppingSpread` ($P_{\text{ECCM}}=3$, `+1` DF bonus).
> - *Result*: Within range (`90 m <= 150 m`, `0` range penalty), Net Advantage **`+2`** (`hidden_ext = -4`). On a Clean Win: **`target_uplink_severed = true`**, dropping the drone/AI substrate into **`SyntheticMetabolicMode::SeveredFaradayReflex`**. Triangulation index $R_{\text{DF}} = 3 + \lfloor 3/2 \rfloor + 1 = \mathbf{5}$—below lock thresholds (`triangulation_lock_triggered = false`).
>
> **2. Contrast — Broadband Barrage vs. `AiAdaptiveCognitiveRadio2035` (`110 m`, `4 min`) & Fiber FPV**:
> - *Broadband (`80 m` radius)* at `110 m` suffers `+4` range attenuation and drives $R_{\text{DF}} = 8 + \lfloor 4/2 \rfloor + 3 = \mathbf{13} \ge 10$, **immediately locking the operator's position (`triangulation_lock_triggered = true`)**.
> - *Fiber / Optical Drone (`OpticalLaserOrFiberTether`)*: Active RF jamming is **blocked (`blocked_by_optical_or_fiber_immunity = true`)**.
>
> **3. Designing a Baffled `PortableJammerPod` (`CommercialCncMachineShop`, `CustomSubassembly`, Masterwork)**:
> - Requesting `P_EW = 4` (`<= 5` CNC ceiling) with `MasterworkExtraordinary` yields **`effective_ew_power = 5`**, baffled signature **`R_DF = 4`** (`6 - 2`), **`58.0 W`** draw, **`124.1 min`** endurance on a `120 Wh` pack, mass `3.55 kg`, cost **`$6,497`** (`Class III`).
