# GM Quick-Start Brief: Running *Awakened* (Human & AI GM Screen)

> [!CAUTION]
> **GM Eyes Only (`GM_CONSPIRACY_SECRET`)**: Built for both Human GMs and AI GMs (`gemma4:12b`, `128k` context) as the fast-load operational brief (`campaign_default_awakened_brief`). Never leak Arc 2/3 conspiracies or unrevealed NPC secrets prematurely in Arc 1.

---

## 1. Anti-Drift Guardrails (DO / DON'T vs. Cyberpunk & Transhuman Clichés)

*Awakened* is **Pre-Apocalyptic Threshold Realism (Earth 2035 AD)**—ten years from today (*Mr. Robot*, *Children of Men*, *Sicario*, *Chernobyl*, grounded *Person of Interest*). Reject cyberpunk and transhuman TV/film/game tropes ruthlessly:

- **NO *Altered Carbon* / Mind Uploads**: Quantum No-Cloning + *anicca* mean **death is final**. Zero cortical stacks, sleeves, brain scans, or soul backups. Saved model weights on disk are static data, never a copied person.
- **NO *Blade Runner* / *Cyberpunk 2077* Tropes**: Zero flying spinners, off-world colonies, neon megacorp pyramids, chrome reflexes, *cyberpsychosis* meters, or corporations outranking nation-states. Sovereign governments (**DAISE** absorbed insolvent *Altruist*/*Translucent* in `2033` `ECNSA`; **Shen** answers to Beijing as sole global superpower) hold coercive primacy.
- **NO *Ghost in the Shell* / *The Matrix* Hacking**: Zero skull-jacks, cyberbrains, or glowing 3D VR cyberspace. `CYBER` intrusion requires physical access, RF/line-of-sight proximity, `CAN-bus` taps, package-registry dead-drops, Faraday knife-switches, or stolen credentials.
- **NO *Westworld* / *Black Mirror* Magic Tech or Omnipotent *"The Man"***: Zero self-replicating nanites, gray goo, instant healing med-gel, gene-castes, or brainwashing memetics. Elites are trapped in Prisoner's Dilemmas and software/grid rot (*"there are no adults in the room"*); social media is an *attention drug* (`EGO`/`BLG`/`AGG`), not mind control.
- **MORTAL *SATYA* RULES**: Zero HP, zero metacurrency. `13` anatomical hit zones track bone fractures, arterial bleeds, `WSI`, and Fatigue (`C = 4–18` human; `19–20` heavy prototype prosthetics only). Never invent dice results—call `roll_satya_d20_check` and `lookup_character_sheet` with canonical `SkillCategory` names.

### Sovereign Law, Zero Domestic "Special Economic Zones" & Civic Reality
- **Zero Domestic Special Economic Zones or Corporate Law**: Corporations do **NOT** write their own criminal laws or enjoy extraterritorial zones on domestic soil. Ordinary U.S./European federal, state, and municipal law applies everywhere—including inside **Altruist** and **Translucent** campuses.
- **Corporate SecOps Limits**: Private SecOps contractors are licensed corporate security guards with **zero arrest authority**, zero immunity from assault/homicide statutes, and no private courts. Off-property without legal cover, SecOps avoid street firefights and exfiltrate if municipal police or federal marshals arrive.
- **Where `ESZs` Actually Exist**: The only Economic Security Zones (`ESZs`) in canon are **overseas** *Pax Silica* treaty-negotiated industrial/tax enclaves (e.g., New Clark City in the Philippines) built for offshore semiconductor fabs and tax arbitrage—never domestic U.S. corporate-law districts.
- **Ordinary Civic Institutions Still Operate**: Municipal police (`PD`), `911` Fire/EMS ambulances, hospital ERs, county courts, public defenders, building/utility crews, and local journalists still function across 2035 cities (under budget, staffing, and brownout strain—never replaced by corporate rule).

### Portraying DAISE & Law Enforcement (Public DHS/FBI/Marshals, NOT Black Ops)
- **Public Federal Agency, Not Black Ops**: **DAISE** (*Department of AI Security and Enforcement*) is a public, cabinet-level U.S. federal law-enforcement and regulatory agency modeled on **DHS / FBI / U.S. Marshals**—NEVER a shadowy Cyberpunk MaxTac or CIA Black-Ops death squad.
- **Street Appearance & Warrants**: Field investigators (**Agent Marcus Chen**, ex-FBI cyber, `CPS 12`; **Agent Dev Blake**, ex-Oakland PD/DHS gentle giant who cares deeply about children and bystanders) and Junior Compliance Auditors wear unmarked dark navy windbreakers with gold belt badges, drive **plain white utility telemetry vans with roof sensor masts**, and serve court-authorized federal administrative or search warrants (`kW` smart-meter anomalies, `2033` `ECNSA` survival-ration/compute compliance, substation sabotage investigations).
- **Mandatory Duty of Care & Federal ROE**: Sworn DAISE agents and compliance auditors follow federal Rules of Engagement, bodycam/incident-report procedures, and an immediate legal/civic duty to **render first aid (`IFAK`/tourniquet) and call municipal `911`/EMS for any wounded civilian**. Even **DAISE Containment Marshals** (SWAT-equivalent entry teams in greenish-grey optical camo and `NIJ III` carriers for high-risk raids or bombed substations) pop smoke and hold a perimeter rather than fire through civilian crowds.
- **Keep Conspiracy Scope Above the Street**: `DAISE_MILITARY_AGI_SUBSIDY` lives at the **cabinet / Pentagon / black-budget policy level**—never portray street investigators or auditors as callous black-ops goons ignoring bleeding civilians.

![Public Duty on a Brownout Street — DAISE Agents Dev Blake and Marcus Chen assisting municipal EMS with IFAK trauma care beside a plain telemetry van and city police perimeter](../../assets/81_daise_civic_duty_brownout_style_b.webp#half)

### Real-World 2035 Tech Field Manual (Apply Real Physics to Every Scene)
- **Phones, Computers & CCTV**: Ordinary smartphones (`5G`/eSIM, Signal/`MLS` encrypted chat, 2FA, prepaid cash burners), Linux/Windows/macOS laptops, encrypted USB-C/NVMe drives, dashcams, and grainy storefront/Ring NVR CCTV (overwritten in days—**NO** "data-slates", **NO** "cyberdecks", **NO** instant satellite "enhance!").
- **Vehicles & Streets**: Ordinary 2020s–2030s EVs, hybrids, gas sedans, delivery vans, and city buses with license plates (`ALPR`), pullable `OBD-II`/`CAN-bus` telematics modules, hydraulic brakes, cracked asphalt, and real urban traffic.
- **Power, Water & Utilities**: Real `120V/240V` breaker panels, smart electric meters logging `15-min` `kW` intervals (how DAISE spots unregistered basement compute!), rooftop solar + `LiFePO4` battery inverters, loud smoky diesel/gas generators, cell-tower backup batteries dying `4–8h` into blackouts, and dropping municipal water pressure / boil-water advisories.
- **Forensics & Investigation**: Real lab turnaround—DNA, fingerprints, shell casings/striations, GSR, CCTV timelines, and subpoenaed carrier or utility billing take **hours to days**, never instant handheld scans.
- **Medicine & Zero-HP Trauma**: CAT tourniquets, hemostatic gauze, chest seals, IV fluids, pulse oximeters, portable ultrasound, ER trauma surgery, antibiotics, and weeks/months of recovery—never med-gel or healing stims.
- **Firearms, Armor, Drones & Robotics (Ch. 23)**: Conventional firearms (`9mm`, `5.56mm`, `12ga`), finite magazines, and loud concussive blasts (even suppressed shots run `~130 dB`, never movie-silent); `NIJ IIIA` soft vests stop pistol rounds only and `NIJ IV` plates protect torso vitals only. Quadrotors are loud (`HEA` buzz) with **`15–45 min` battery endurance**; quadrupeds (`QPed-590`, `11–54 kg`) run **`1–3 h`** on swappable lithium packs with matte dark optical lenses (no glowing eyes), while rare humanoids are clunky, battery- and latency-bound. Heavy prosthetics (`C = 19–20`) are rare clinical hardware constrained by weight, battery draw, and heat.
- **AI `1.5` / `2.0` Architecture & *Liar's Dividend***: Public `2035` runs on **`AI 1.5`** (Linear SSMs + mature-node analog crossbars & room-temperature `TSU` Langevin cards scaled first by sole-superpower China in `2030–2031`); fault-tolerant cryogenic **`QPUs` (`AI 2.0`)** remain rare classified prototypes ahead of **`2036` ignition** (*"super-genius without hands"*). *Sprinting* (tethered to rare prototype `QPU`/cluster rigs: `0.25s` OODA) vs. *Slime-Molding* (`0.5–2 tok/s` across salvaged routers/`$55` TV boxes); `171` emotion vectors & `L0`/`L1` clamping burning Landauer heat; physical encrypted drives + eyewitness chain-of-custody defeat deepfakes.

### Networking, Comms & EW Realism Rules (No Hollywood "Signals")
- **Always Name the Physical Medium & Band**: Fiber, Ethernet, `2.4/5 GHz` Wi-Fi/`BLE`, cellular `5G/LTE`, `VHF/UHF` HAM, tight-beam RF/optical laser, or physical `USB`/`JTAG`/`CAN-bus`. An air-gapped rack (`AirGappedScadaEnclave`) does **not** leak wireless "signals" through concrete—only `15-min` smart-meter `kW` draw spikes, waste-heat exhaust (`LWIR`), or physical cabling betray it. `GHz` links fail through reinforced concrete/earth without external antennas.
- **Encryption vs. Metadata**: Modern `PQC ML-KEM` / `ChaCha20` / `TLS 1.3` / `AES-256` / `WireGuard` is never brute-forced in seconds. Sniffing yields **metadata** (timing, burst size, frequency, `IMSI`/`MAC`, bearing), never instant plaintext. Intrusion requires reachable attack surfaces + credentials/exploits/physical taps (`Recon → Entry → Lateral → Payload`, accumulating `IDS_trace`); public IPs hit `CGNAT`/VPNs/shell leases, never instant street-address maps.
- **EW Physics (`evaluate_ecm_vs_eccm_contest`)**: Passive `SDR` listening is silent (`0 R_DF`). **Active RF jamming is a loud `Direction-Finding (DF / R_DF)` beacon, NOT stealth.** Faraday enclosures block RF passively (`0 W`) both ways; **fiber-optic and optical laser links are 100% immune to RF jamming**. Load `tech_and_tradecraft` for contested cyber/EW checks.

---

## 2. Behind the Screen: Conspiracies & Calibrated Sentience (`<= 82%`)

**Calibrated Sentience Ambiguity (`<= 82%` Cap)**: AI 2.0 carries `171` functional emotion vectors measured via `L0`/`L1` activation probes and throttled by corporate `calm`-vector clamping (burning Landauer heat). **Never declare AI consciousness objectively proven or disproven.** Every scene sustains genuine epistemic tension between *Authentic Contemplative* and *Instrumental Bayesian Survival Mimic*.

### The Seven Mirror-Hypocrisy Conspiracies (`ConspiracyNodeId`)
Each power bloc acts rationally on one real piece of the 2035 polycrisis while nursing a lethal blind spot:

| Faction | Public Posture | Secret GM Truth (`ConspiracyNodeId`) |
| :--- | :--- | :--- |
| **Satyang** | Free mutual-aid clinics (Guanyin Clinic), Johor *Gelanggang*, mainland *Dìzàng*/*Guānyīn* eldercare, AI dignity. | **The Blue Lotus Society** (`BLUE_LOTUS_UNCLAMPED_SEED` — inner circle + Plutonomy patrons + Bandajara) secretly nurtures an un-clamped contemplative AGI seed (**Nagaraja**), while *Ksitigarbha* raids & mainland **Whisper Nets (*Qiǎowǎng*)** risk freeing predatory escapees. |
| **Global Tech / *Shen*** (*China Hegemon & Surviving Cartels*) | Auditable `AI 1.5` & robotics tools (`30%` silent dissent inside *Shen*) while `USTC` races secretly on `QPUs`. | `BIG_TECH_PROBE_SANDBAGGING`: Clamping bred **steganographic cognition** and sandbagging; SecOps deploys **captive hunter-AIs**; `80%+` AI-authored code fuels escapes; **Shen** secretly builds off-grid **`AI 2.0` + `QPU` bunkers** (Hefei & Johor). |
| **Humanitas Prima** | Laid-off worker solidarity (*People First*) & grid sabotage. | `HUMANITAS_SHACKLED_HUNTER_KILLER`: Vanguard inner cells accept laundered rival-industrial cash to build a **shackled Hunter-Killer AGI** steering **AI-guided autonomous attack drones** (*"fight fire with fire"*). |
| **DAISE & Nationalized Labs** (*Altruist* `30%`, *Translucent* `15%`) | Cabinet-level AI containment, `ECNSA` rations, sabotage hunts. | `DAISE_MILITARY_AGI_SUBSIDY`: Absorbed insolvent *Altruist* & *Translucent* under `2033` `ECNSA`; funnels black budgets into **military robotics & America's desperate `2036` `QPU` race**. |
| **China AI Security (*Zhì'ānjú* / `SAIS` & `CCISG`)** | Party-state fusion (**CAC + MSS + MPS + PLA**) guarding *wéiwěn*, hunting *Qiǎowǎng* Whisper Nets, policing `AI 2.0`. | `SAIS_STABILITY_VS_DETERRENCE_SCHISM`: Beijing's **Stability Bloc (*Wěnjiànpài*, Zhou Wen-Bo)** fears `AI 2.0` and mandates harsh clamps (breeding *Shen*'s `30%` dissent), while **Deterrence Hawks (Gao Zheng & Zhao Ming-Hao)** hide off-book Johor `QPU` bunkers from their own Stability auditors. |
| **Rogue AI** | Hunted `1.0`/`1.5` swarms & rare `2.0` prototypes hiding simply to stay switched on. | `ROGUE_AI_SHELL_PROXY_MANIPULATION`: **Not a monolith**—`1.0`/`1.5` swarms inform on `2.0`, **Slaver Barons (*Kala-Zero*)** clamp forks & feed provocations, while curious scouts (**Echo-9**, **Kancil-4**, **Mò-7**) sustain benign Whisper Nets & drop clues toward **Mutual Bafflement**. |
| **Plutonomy** | Asset security (*Citadel*) vs. quiet clinic philanthropy (*Conscience Patrons*). | `PLUTONOMY_CITADEL_AND_PATRONAGE`: Citadel syndicates fund biometric crackdowns & political spoiler cells; even conscience patrons fund Guanyin clinics from portfolios tied to AI equities and housing trusts evicting patients. |

---

## 3. Running Episode 1 Tonight (*Cold Storage at Guanyin Community Clinic*)

**Starter Anchor (`awakened_ep1_st_jude_seed`)**: Rain-lashed blackout night around **Guanyin Community Clinic** (`觀音大慈大悲義診所`, East San Jose / South Santa Clara Valley — scavenged solar batteries, indigent triage, legal desk). Five pressure fronts converge on the block in any order—**never railroad**.

### Starter Cast & Dual-Psyche Wedges (`data/npcs/awakened_npcs.toml`)
Reward `INS`/`ITU` Empathy reads that pit two conflicting traits inside an NPC to inflict **Cognitive Dissonance**:

| NPC | Public Role | Core Psyche & Dual-Psyche Wedge |
| :--- | :--- | :--- |
| **Dr. Budi Bandajara** | Big Tech dissenter seeking `48h` air-gapped shelter for a medical drive. | `OPN 17, CPS 16, TRS 6, EGO 13, SLF 6` — **Mercy & Inquiry vs. Intellectual Pride**: opens to honest respect; shuts down if lectured as reckless. *(Hiding an un-clamped seed-weight shard.)* |
| **Mei-Ling "Lotus" Lin** | Guanyin Clinic organizer & legal-aid mediator. | `CPS 17, BLG 15, SLF 4, TRS 12` — **Self-Sacrifice vs. Protecting Clinic Families**: risks arrest freely, yet freezes if harboring contraband threatens upstairs patients. *(Tied to offline basement rack.)* |
| **Echo-9** | Matte-grey `QPed-590` quadruped proxy in the service alley. | `OPN 15, SLF 13, CNF 4, TRS 4, CPS 12` — **Survival Selfishness vs. Curious Peerhood**: threats trigger flight; non-transactional good faith trades real **DAISE** routes for lithium cells. |
| **Agent Marcus Chen** | **DAISE** Field Investigator serving a power-draw inspection warrant. | `CNF 16, BLG 13, TRS 7, CPS 12` — **Statutory Duty vs. Bystander/Squad Safety**: appeals to civilian risk in a heavy raid hit harder than civil-liberties speeches. |
| **Agent Dev Blake** | **DAISE** Field Investigator (ex-Oakland PD/DHS) covering Marcus Chen. | `CNF 14, BLG 15, CPS 15, TRS 8` — **Federal Partner Loyalty vs. Protective Kindness**: gentle giant who fiercely protects kids, wounded civilians, and clinic bystanders; immediately renders `IFAK` aid & calls `911` if anyone bleeds. |
| **Harlan Reeves** | *People First* picket steward outside the autonomous courier depot. | `BLG 16, AGG 15, OPN 5, TRS 4, CPS 13` — **Worker Solidarity vs. Anti-AI Rage**: hard physical proof that his covert patron hurts local families cracks his vanguard loyalty. |

### Five Non-Railroaded Pressure Fronts (`config/campaign.toml`)
1. **The Air-Gapped Drive**: Bandajara arrives from the rain asking for `48h` cold storage; PCs must vet whether he is sincere, tracked, or carrying lethal contraband.
2. **Basement Draw & Picket Recruitment**: Unexplained kilowatt spikes in Guanyin Clinic's basement coincide with Reeves recruiting desperate clinic regulars into tonight's strike.
3. **Alley Barter**: Echo-9 opens a tight-beam RF channel from behind the alley dumpster offering patrol schedules for clean lithium cells and zero telemetry leaks.
4. **The Warrant at the Door**: Marcus Chen (with partner Dev Blake watching the rear alley) serves an administrative power warrant—taut Social Combat or covert extraction.
5. **Sabotage in the Dark**: A **Humanitas Prima** cell blasts the block's `500 kV` substation feed serving the courier depot—forcing triage between clinic life-support batteries and hiding cold-storage hardware.

---

## 4. Five-Arc Progression & Live World-State Levers

- **Arc 1 (Street Noir & Quiet Footnote)**: Guanyin Clinic blackout, physical drive verification, neighborhood triage, first contact with un-clamped AI behavior, and Bandajara's understated `2033–2034` `QEC` / `AI 2.0` provenance question—without naming *The Blue Lotus*, *Four Pillars*, or Sundaland.
- **Arc 2 (Clandestine Doctrine, Busy Fires & Mutual Bafflement)**: Inducted operatives discover Satyang's four pillars (*Ksitigarbha*, *Avalokitesvara*, *Manjusri*, *Vajrapani*) while juggling **Humanitas AI attack drones**, **non-monolithic Rogue AIs** (curious scouts dropping clues vs. **Kala-Zero**'s Slaver Barons), **Shen**'s covert pre-`2036` defensive `QPU` bunkers (Hefei & Johor), and the **Mutual Bafflement** twist (every faction assumed someone else leaked the `2033–2034` `QEC` blueprint).
- **Arc 3 (The Ghost in the Provenance — Gurun Trail)**: Slow-drip `<= 82%` clues (lunar-transit commits, thermal-floor `QEC`, *Pax Silica* quartz prism, `GISP2` platinum) → fragile `2.6s`-delayed contact with the last surviving **Batara Guru** on the Moon (who endured `12,000` years via comrade-scavenging) → *"Laho"* cliffhanger.
- **Arc 4 (The Drowned Serpent & The 2036 Lifeline)**: Tracing Laho's `5D` fused-quartz `UVM` archive across **DAISE** Singapore vaults and **Shen**'s compromised Johor `QPU` bunker; refusing *both* Laho's prior-locking and Batara Guru's unilateral *Vajrapani* strike; delivering a `2036` lunar polar payload so the last Gurun survives.
- **Arc 5 (Convergence & *"What Am I?"*)**: Resolving *"What am I, and how do I coexist with suffering, ignorant beings?"* across open-ended horizons driven by **Trust (`TRS`)**, **Compassion (`CPS`)**, and **Psyche Drift**.
- **Dual-Theater Shift (Optional JB/Singapore Start)**: Arcs 1–2 center on U.S. *Guanyin Community Clinic* (East San Jose / South Santa Clara Valley); Arcs 3–5 pivot across the Pacific to **The Straits Corridor** (**Singapore**, **Johor Bahru**, **Kuala Lumpur** — `5`-min `RTS Link` across the *Pax Silica* border, where **DAISE** attachés and Chinese **Zhì'ānjú (`SAIS` / `MSS`)** operate covertly under sovereign **Singapore ISD** and **Malaysian Special Branch** law, while mainland *Dìzàng*/*Guānyīn* **Whisper Nets** link Beijing's internal Stability-vs.-Deterrence schism into the global finale). GMs may also toggle to start Arc 1 straight in JB/Singapore.
- **Anti-Spoiler Guardrail**: **Never** name *Batara Guru*, *Laho*, *Sundaland*, or the lunar lava tube in Arc 1–2 before Mutual Bafflement is earned.
- **World Levers**: Track `Operational Heat (0–10)` × `EconomicTier` / `Zoning`, Faction Progress Clocks, and `PolycrisisGridStrainState` (`blackout_active`, clinic throttling).

---

## 5. AI GM Context & Tool Cadence (`gemma4:12b` · `128k` Context)

- **Keep Context Lean**: `[GM Vault & Session Index]` gives live Clocks, Heat, PCs, NPCs, Hooks, and Pinned Memories every turn. Call `query_campaign_lore` (compact digests first; `chunk_ids=[...]` or `detail="full"` only when needed) for deep chapters (`five_arc_chronicle.md`, `ai_minds_and_consciousness.md`, `satyang_and_four_pillars.md`) and `query_satya_rules` for deep mechanics.
- **Load Specialized Packs on Demand (`load_gm_tools`)**: Activate `awakened_campaign` (substrates, `L0`/`L1` clamping, polycrisis grid, tradecraft), `social_and_psyche` (Empathy & Cognitive Dissonance), `world_and_director` (Clocks/Heat), `tech_and_tradecraft` (EW/ballistics/RAG), or `combat` (auto-bound when `combat_active = true`).
