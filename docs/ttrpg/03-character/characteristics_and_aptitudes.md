# Character Characteristics, Derived Metrics & Domain Aptitudes

> **Rust Engine Implementation**: [`crates/satya-engine-core/src/characteristics.rs`](../../../crates/satya-engine-core/src/characteristics.rs) (`CharacteristicId`, `CharacteristicCategory`, `AptitudeDomain`, `CharacterAttributes`, `DerivedCharacteristics`, `compute_composite_controller`, `compute_gated_shortfall_penalty`, `study_time_multiplier`; full `35`-Characteristic scale including symmetric `6`-stat Physical/Mental/Social/Sensory groups plus `HGT`/`MAS` and all `9` Psyche traits with `TRS` Trust and `CPS` Compassion).  
> **Guided Play Example**: See [Guide 01: Touring the Character Sheet (`35` Characteristics & `9` Aptitudes)](../../ttrpg-examples/01-lifepath-session-zero.md#2-touring-the-character-sheet-35-characteristics--9-aptitudes).

This document defines the canonical **Character Characteristics and Aptitudes System** for **Satya**. It establishes the primary physical, mental, social, sensory, and psychological (`Psyche`) attributes that define a character, how they are scaled and represented, how secondary mechanical properties (such as **Power**, **Reach**, **Quick Thinking (`D_cog`)**, **OODA Initiative**, and **Social Composure (`CMP`)**) are derived from them, how **Domain Aptitudes ($A \in [-2, +3]$)** accelerate learning, and how Characteristics anchor task resolution in the [`2d20` Cascading Engine](../02-core-mechanics/cascading_d20_and_tasks.md), the [Mathematical Notation, Variables & Formula Glossary](../01-foundation/mathematical_notation_glossary.md), and the [Skill System](skills_and_trees.md).

---

## 1. Architectural Overview & Taxonomy

Unlike traditional tabletop systems that collapse physicality into "Strength/Dexterity," reduce the mind to a single monolithic "Intelligence" score, and leave personality entirely unquantified, Satya models a character across **five distinct attribute categories (`35` innate characteristics: symmetric `6` scaled Physical + `2` dimensional, `6` Mental, `6` Social, `6` Sensory, and `9` Psyche traits)** plus **nine learning Aptitudes**:

```mermaid
flowchart TD
    Char["<b>Character Attributes, Traits & Aptitudes (35 Characteristics)</b>"]

    subgraph Primaries["Primary Characteristics (Task Controllers & Lifepath Gates)"]
        Phys["<b>Physical Primary Characteristics</b><br/>Speed (SPD) · Force (FOR)<br/>Dexterity (DEX) · Kinesthesis (KIN)<br/>Health (HLT) · Fitness (FIT)<br/>Mass (kg) · Height (m)"]
        Ment["<b>Mental Primary Characteristics</b><br/>Memory (MEM) · Analysis (ANA)<br/>Insight (INS) · Creativity (CRE)<br/>Discipline (DIS) · Focus (FOC)"]
        Soc["<b>Social Primary Characteristics (6 Scaled)</b><br/>Comeliness (COM) · Presence (PRE)<br/>Eloquence (ELO) · Social Savvy (SAV)<br/>Bearing (BEA) · Warmth (WRM)"]
    end

    subgraph Senses["Sensory Characteristics (Perceptual Acuity)"]
        Sens["<b>Human Senses</b><br/>Sight (SIG) · Hearing (HEA)<br/>Tactile (TAC) · Olfactory (OLF)<br/>Taste (TAS) · Intuition (ITU)"]
    end

    subgraph Psych["Psychological, Derived & Learning Traits"]
        Psy["<b>Psyche: The Invisible Traits (9 Axes)</b><br/>Ego (EGO) · Selfishness (SLF)<br/>Openness (OPN) · Belongingness (BLG)<br/>Extraversion (EXT) · Conformity (CNF)<br/>Aggressiveness (AGG) · Trust (TRS) · Compassion (CPS)"]
        Sec["<b>Secondary / Derived Characteristics</b><br/>Power (Force × Speed) · MMF & Reach<br/>OODA & Quick Thinking (D_cog)<br/>Composure (CMP), FT & WSR"]
        Apt["<b>Domain Aptitudes (A ∈ [-2, +3])</b><br/>QNT · MEC · CMP · BIO · LNG<br/>KIN · FIN · AUD · SOC"]
    end

    Char --> Primaries
    Char --> Senses
    Char --> Psych
```

1. **Physical Primary Characteristics**: Attributes expressed physically in the real world—speed, muscular force, fine hand-eye coordination, full-body spatial control, physiological hardiness, endurance, and physical dimensions (`Mass` and `Height`).
2. **Mental Primary Characteristics**: Attributes of the mind—recall, analytical problem-solving, pattern wisdom, lateral creativity, mental fortitude, and sustained concentration.
3. **Social Primary Characteristics (`6` Intrinsic Traits)**: Attributes that shape interpersonal perception and influence—physical beauty (`COM`), silent magnetism (`PRE`), verbal articulateness (`ELO`), subcultural/power reading (`SAV`), dignified emotional poise (`BEA`), and genuine approachable empathy (`WRM`). Note that **Wealth, Institutional Status, Street Cred, and Debt** are modeled separately as dynamic **Lifepath Socio-Economic Standing** in [Lifepath Character Creation & Economy](lifepaths_and_economy.md), not rolled intrinsic traits.
4. **Sensory Characteristics**: The six perceptual channels through which an entity senses the environment and detects subtle cues—sight, hearing, touch, smell, taste, and gut intuition.
5. **Psyche Characteristics (The Invisible Traits)**: Nine foundational bipolar personality spectrums (`Ego`, `Selfishness`, `Openness`, `Belongingness`, `Extraversion`, `Conformity`, `Aggressiveness`, `Trust`, and `Compassion`) that quantify behavioral drives, guide NPC/AI roleplay, trigger friction checks when violated, govern combat morale, and serve as the target vectors in **Social Combat & Cognitive Dissonance**.
6. **Domain Aptitudes ($A \in [-2, +3]$)**: Innate neurological or somatic affinities for acquiring skills across nine specific domains during [Lifepath Education & Career Progression](lifepaths_and_economy.md).

### 1.1 Symmetric Dice Generation Methods (`6 / 6 / 6 / 6`)
Because scaled **Physical** (`SPD, FOR, DEX, KIN, HLT, FIT`), **Mental** (`MEM, ANA, INS, CRE, DIS, FOC`), **Social** (`COM, PRE, ELO, SAV, BEA, WRM`), and **Sensory** (`SIG, HEA, TAC, OLF, TAS, ITU`) each contain exactly **`6`** primary scores:
- **Method 1 (Skewed Drop-Lowest)**: Roll **`2d4 + 3d5 (drop lowest d5)`** **6 times** per group and assign within that group (`Mean ~ 11.96`).
- **Method 2 (Pool Keep-6)**: Roll **`2d4 + 2d5`** **8 times**, keep the **6 highest**, and assign within that group.

---

## 2. Characteristic Scales: Spectrum (`0.0–100.0`) & `2d20` Controlling Scale (`1–20`)

In Satya's underlying data model, every non-dimensional characteristic is represented on a continuous **Spectrum (`0.00` to `100.00`)**, which maps linearly (`5.0` spectrum points = `1` d20 step) onto the **`1–20` Controlling Characteristic ($C_P$) Scale** used by the `2d20` Cascading Dice Engine to set the character's **Personal Target Number ($\text{TN}_P$)** (opposed by the GM's hidden resistance roll against $\text{TN}_{GM} = 21 - \Delta_{\text{ext}}$):

$$\text{TN}_P = 31 - C_P + \Delta_{\text{tool}}, \qquad \text{TN}_{GM} = 21 - \Delta_{\text{ext}}$$

| Controlling Scale ($C$) | Underlying Spectrum (`0.0–100.0`) | Population Tier | Mechanical & Narrative Benchmark |
| :---: | :---: | :--- | :--- |
| **`1–3`** | `0.0 – 17.4` | **Severely Impaired / Extreme Low Pole** | Debilitating deficit (or extreme low-pole Psyche trait) ($\text{TN}_{\text{eff}} = 28\text{–}30$). |
| **`4–6`** | `17.5 – 32.4` | **Deficient / Strong Low Pole** | Noticeably weak, slow, clumsy, or strongly low-pole in a Psyche trait ($\text{TN}_{\text{eff}} = 25\text{–}27$). |
| **`7–8`** | `32.5 – 42.4` | **Below Average / Moderate Low Pole** | Functional but unsuited for demanding specialist work in this attribute ($\text{TN}_{\text{eff}} = 23\text{–}24$). |
| **`9–11`** | `42.5 – 57.4` | **Human Average (`C = 10` / `50.0`)** | Typical adult civilian baseline; yields exact midpoint **$\text{TN}_{\text{eff}} = 21$** at $C = 10, \Delta_{\text{ext}} = 0$. |
| **`12–13`** | `57.5 – 67.4` | **Above Average / Gifted** | Varsity athlete, honors student, sharp-eyed scout, or naturally magnetic speaker ($\text{TN}_{\text{eff}} = 18\text{–}19$). |
| **`14–15`** | `67.5 – 77.4` | **Exceptional / Elite Professional** | Special operations selection standard, premier neurosurgeon, or frontier mathematician ($\text{TN}_{\text{eff}} = 16\text{–}17$). |
| **`16–17`** | `77.5 – 87.4` | **World-Class / Olympic / Genius** | Top `0.1%` of unaugmented humanity ($\text{TN}_{\text{eff}} = 14\text{–}15$). |
| **`18`** | `87.5 – 92.4` | **Peak Unaugmented Human Cap** | Historical human maximum ($\text{TN}_{\text{eff}} = 13$). |
| **`19–20`** | `92.5 – 100.0` | **Augmented / Transhuman Apex** | Reserved for 2031–2035 experimental cybernetic/myomer prosthesis or neural co-processor augmentation ($\text{TN}_{\text{eff}} = 11\text{–}12$). |

---

## 3. Physical Primary Characteristics

![Physical Characteristic Spectrum — Agile climber balancing on small bouldering holds (KIN/DEX/SPD) contrasted with a powerful athlete driving a weighted prowler sled (FOR/MAS/FIT)](../../assets/122_physical_spectrum_gym_style_c.webp#half)

**Physical Primary Characteristics** describe character attributes that are expressed physically in the real world. Rather than conflating all agility or all strength into single numbers, Satya separates reaction speed, force transmission, fine finger dexterity, full-body spatial awareness, tissue hardiness, and aerobic stamina.

| Abbr | Characteristic | Value Type / Range | Default | Core Definition & Mechanical Role |
| :--- | :--- | :---: | :---: | :--- |
| **`SPD`** | **Speed** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **A measure of how quickly one can move; a combination of reflexes and quickness.** Governs reaction time, OODA loop tick speed, sprinting burst, fast-draw reflexes, dodging/parrying speed, and high-speed evasive driving. |
| **`FOR`** | **Force** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **Similar to strength in that it determines the mechanical energy that can be transmitted (`Force × Speed = Power`).** Governs melee impact, recoil control for automatic/heavy weapons, grappling leverage, climbing/pulling power, and load bearing. |
| **`DEX`** | **Dexterity** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **Measures hand-eye coordination and fine manual precision.** Think *surgeon, watchmaker, pickpocket, gunsmith, lockpick, or marksman*. Governs trigger control, micro-manipulation, soldering, sleight of hand, and manual tool use. |
| **`KIN`** | **Kinesthesis** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **The ability to sense and control the body in space (proprioception and whole-body coordination).** Think *gymnast, acrobat, martial artist, traceur (parkour), diver, or helicopter pilot*. Governs balance, footwork, grappling transitions, tumbling, stealth movement, and 3D spatial orientation. |
| **`HLT`** | **Health** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **A measure of physiological hardiness and resistance to damage, shock, toxins, radiation, or disease.** Governs wound shock thresholds (`wound_shock_index`), recovery from trauma, coagulation/bleed resistance, and immune/toxicological saves. |
| **`FIT`** | **Fitness** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **A measure of cardiovascular and muscular endurance.** Governs sustained physical exertion (running, swimming, mountaineering, prolonged melee), breath control, and how slowly a character accumulates internal Fatigue penalties ($\Delta_{\text{int}}$). |
| **`MAS`** | **Mass** | Kilograms (`0.0 – ∞ kg`) | `70.0 kg` | **Measures the physical weight of the character in kilograms.** Directly impacts physical momentum ($p = m \cdot v$), grappling/shoving weight advantages, recoil absorption, encumbrance ratios, and structural weight limits. |
| **`HGT`** | **Height** | Meters / Centimeters (`0.0 – ∞`) | `1.50–1.75 m` (`150–175 cm`) | **Measures the stature of the character.** Determines unarmed and melee **Reach**, stride length, high-ground/vertical clearance in climbing, and visual profile/concealability behind cover. |

### 3.1 Key Physical Distinctions in Satya
- **`Speed (SPD)` vs. `Dexterity (DEX)` vs. `Kinesthesis (KIN)`**:
  - A **watchmaker or microsurgeon** needs extraordinary **Dexterity (`DEX`)** (steady hands and fine finger-eye coordination), but does not need explosive **Speed (`SPD`)** or acrobatic **Kinesthesis (`KIN`)**.
  - A **gymnast, BJJ black belt, or parkour runner** relies primarily on **Kinesthesis (`KIN`)**—sensing and controlling their center of mass and limbs in 3D space.
  - A **gunslinger drawing from concealment or a boxer slipping a jab** relies on **Speed (`SPD`)**—raw neuromuscular quickness and reflexes.
- **`Force (FOR)` vs. `Power (POW = FOR × SPD)`**:
  - **Force (`FOR`)** is static or sustained muscular output (holding a door shut, controlling full-auto recoil, deadlifting, applying a submission lock).
  - **Power (`POW`)** is the rate of work/energy transfer:
    $$\text{Power} = \text{Force} \times \text{Speed}$$
    A heavy, slow bruiser (`FOR 15, SPD 8`) and a whip-fast striker (`FOR 10, SPD 12`) both transmit lethal kinetic energy (`Power = 120` on the `1–20` product scale), but through completely different physical mechanics.
- **`Health (HLT)` vs. `Fitness (FIT)`**:
  - **Health (`HLT`)** is structural and biological resilience (surviving a gunshot wound, resisting sepsis or nerve gas).
  - **Fitness (`FIT`)** is aerobic and metabolic conditioning (running 10 kilometers in tactical gear without gassing out). A marathon runner may have `FIT 16, HLT 10`, while a rugged dockworker might have `HLT 14, FIT 9`.

---

## 4. Mental Primary Characteristics

**Mental Primary Characteristics** cover attributes that are of the mind in nature. By separating memory, logical analysis, pattern insight, lateral creativity, mental fortitude, and sustained attention, Satya avoids the classic RPG trap where a single "Intelligence" stat makes a character simultaneously an eidetic historian, a brilliant mathematician, a wise detective, an avant-garde artist, and an unshakable sniper.

| Abbr | Characteristic | Value Type / Range | Default | Core Definition & Mechanical Role |
| :--- | :--- | :---: | :---: | :--- |
| **`MEM`** | **Memory** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **A measure of recall, retention, and how well a character remembers things.** Governs rote learning, vocabulary/language acquisition, statutory law, anatomical/pharmacological nomenclature, trivia, and recalling details from briefings or crime scenes. |
| **`ANA`** | **Analysis** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **What most games call Intelligence: the ability to solve problems through logic, deduction, and calculation.** Governs mathematics, physics, formal engineering, software algorithms, cryptography, structural mechanics, and ballistic calculation. |
| **`INS`** | **Insight** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **A combination of wisdom and the ability to see patterns, hidden relationships, and underlying dynamics.** Governs clinical diagnostics, reading human motives (*Empathy/Elicitation*), strategic intelligence synthesis, forensic reconstruction, and market/behavioral forecasting. |
| **`CRE`** | **Creativity** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **Measures how well one can think outside the box, improvise, or come up with new ideas or expressions.** Governs fine and synth arts, zero-day exploit ideation, improvised munitions/repairs, con artistry/pretexting, culinary arts, and unconventional tactical solutions. |
| **`DIS`** | **Discipline** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **Measures mental fortitude, willpower, self-control, and training diligence.** Governs composure under fire, resistance to coercion/interrogation (*SERE*), pain tolerance, martial arts mental conditioning, **Psyche Override Checks**, and **Lifepath Educational & Training Advancement Rolls**. |
| **`FOC`** | **Focus** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **Measures concentration and the ability to keep track of one thing without distraction.** Governs long-duration or high-precision tasks: long-range sniping, trauma/neurosurgery, explosive ordnance disposal (EOD), multi-drone swarm control, instrument flying, and stakeout surveillance. |

### 4.1 Key Mental Distinctions in Satya
- **`Analysis (ANA)` vs. `Memory (MEM)` vs. `Insight (INS)` vs. `Creativity (CRE)`**:
  - **Memory (`MEM`)** stores and retrieves the data (e.g., knowing every statute in the criminal code or every bone and vessel in the human body).
  - **Analysis (`ANA`)** computes the logical or mathematical proof (e.g., solving a differential equation or debugging kernel assembly).
  - **Insight (`INS`)** connects disparate dots into a holistic pattern (e.g., realizing *why* three seemingly unrelated patients have the same rare toxic syndrome, or spotting a geopolitical mole).
  - **Creativity (`CRE`)** invents what is not in the textbook (e.g., chaining two benign software bugs into a novel zero-day exploit, improvising a shaped charge from household chemicals, or composing a piece of music).
- **`Discipline (DIS)` vs. `Focus (FOC)`**:
  - **Discipline (`DIS`)** is *mental fortitude and grit*—enduring hardship, suppressing panic when rounds are snapping overhead, resisting an interrogator, overriding one's own impulses, and forcing oneself to study or drill day after day.
  - **Focus (`FOC`)** is *attentional bandwidth and tunnel-vision control*—tuning out noise to hold a crosshair steady between heartbeats, tracking a target through a crowded transit station for six hours, or suturing a 1mm vessel without a tremor of distraction.

---

## 5. Social Primary Characteristics (`6` Intrinsic Traits)

**Social Primary Characteristics** are the `6` intrinsic interpersonal attributes that shape how a character reads, disarms, influences, or endures other people during social exchange and covert infiltration (distinct from Lifepath-derived Socio-Economic Standing such as Wealth Tier, Institutional Status, and Street Cred):

| Abbr | Characteristic | Value Type / Range | Default | Core Definition & Mechanical Role |
| :--- | :--- | :---: | :---: | :--- |
| **`COM`** | **Comeliness** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **Measures physical beauty and attractiveness (by the default society's standards).** Governs immediate visual first impressions, seduction and honey-trap tradecraft, fashion/media modeling, and halo-effect social engineering. |
| **`PRE`** | **Presence** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **Measures silent charisma, gravitas, command aura, and physical magnetism.** Governs how much weight a character carries simply by walking into a room—leadership authority, intimidation/coercion (`PRE/DIS`), coercive interrogation support (`SAV/PRE`), etiquette (`PRE/MEM`), and stage magnetism. |
| **`ELO`** | **Eloquence** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **Measures how well one speaks, articulates ideas, and verbally influences others.** Governs persuasion and rhetoric (`ELO/ANA`), verbal deception (`ELO/BEA`), negotiation (`ELO/SAV`), black-market brokering (`SAV/ELO`), public oratory, and conversational elicitation. |
| **`SAV`** | **Social Savvy** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **Measures instinctive reading of room dynamics, subtextual power gradients, unspoken etiquette, and manipulative subtext.** Governs *Empathy & Read Person* (`SAV/ITU`), *Streetwise & Gang Protocol* (`SAV/BEA`), *Diplomacy & Negotiation* (`ELO/SAV`), *Coercive Interrogation* (`SAV/PRE`), *Black Market Logistics* (`SAV/ELO`), and Social Blending (`BEA/SAV`). |
| **`BEA`** | **Bearing** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **Measures dignified composure, emotional self-masking, posture under scrutiny, and natural social camouflage.** Combines with `DIS` and `FOC` to determine **Social Composure Threshold (`CMP`)** and governs *Deception & Fast-Talk* (`ELO/BEA`), *Disguise & Impersonation* (`BEA/CRE`), *Streetwise* (`SAV/BEA`), and Social Blending (`BEA/SAV`). |
| **`WRM`** | **Warmth** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **Measures genuine approachable openness, affective safety, and disarming human rapport.** Governs *Charm & Rapport* (`WRM/ELO`) and *Seduction & Honey-Trap* (`COM/WRM`)—explaining why an awkward med-student or beloved shopkeeper can instantly put strangers at ease while a slick corporate executive with high `BEA` and `ELO` still feels cold. |

### 5.1 Key Social Distinctions in Satya
- A quiet, scarred syndicate enforcer or veteran infantry commander might have low **Comeliness (`COM 7`)**, low **Warmth (`WRM 6`)**, and modest **Eloquence (`ELO 9`)**, yet possess terrifying **Presence (`PRE 16`)** and iron **Bearing (`BEA 14`)** that silence a room with a single unblinking stare.
- Conversely, a silver-tongued con artist or lobbyist may carry razor-sharp **Eloquence (`ELO 16`)**, **Social Savvy (`SAV 15`)**, and icy **Bearing (`BEA 15`)** without genuine **Warmth (`WRM 8`)**—winning negotiations while leaving shrewd empathizers cold.
- An approachable counselor or nurse with unremarkable **Presence (`PRE 9`)** and average **Comeliness (`COM 10`)** yet radiant **Warmth (`WRM 15`)** and sharp **Social Savvy (`SAV 14`)** effortlessly earns candor during crisis triage (`*Charm* WRM/ELO`, `*Empathy* SAV/ITU`).
- Rolling Social characteristics uses the symmetric **`6`-score pool** (`Method 1: 6 × 2d4 + 3d5 drop lowest`, or `Method 2: 8 × 2d4 + 2d5 keep 6`), matching Physical, Mental, and Sensory (`6 / 6 / 6 / 6`).

---

## 6. Sensory Characteristics

![Six Senses Rooftop Watch — Lookout kneeling beside a rooftop HVAC unit at golden-hour dusk, sensing vibrations while holding matte binoculars over a power corridor](../../assets/123_six_senses_rooftop_watch_style_b.webp#half)

Rather than lumping all five senses and sixth-sense danger awareness into a single generic "Perception" stat, Satya models **six distinct Sensory Characteristics**. This allows characters to have realistic sensory profiles (e.g., an aging watchmaker with nearsighted `Sight 8` but razor-sharp `Tactile 15` and `Hearing 13`, or a combat veteran with `Hearing 7` from tinnitus but `Sight 14` and `Intuition 15`).

| Abbr | Characteristic | Value Type / Range | Default | Core Definition & Mechanical Role |
| :--- | :--- | :---: | :---: | :--- |
| **`SIG`** | **Sight** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **How well an entity can see.** Governs visual acuity, ranged weapon aiming (*Pistols*, *Long Guns*, *Sniping*), visual spotting/surveillance, reading lip movements or micro-expressions, visual art/sketching, and inspecting fine circuitry or forensic trace evidence. |
| **`HEA`** | **Hearing** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **How well an entity can hear.** Governs auditory acuity, pitch and timbre recognition (*Singing*, *Musical Instruments*, *Voice Mimicry*, *Tonal Languages*), detecting footsteps or mechanical clicks in darkness, and acoustic/sonar analysis. |
| **`TAC`** | **Tactile** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **How sensitive an entity's touch is.** Governs feeling pin-tumblers in *Lockpicking*, pickpocketing and *Sleight of Hand*, microsurgical tissue feedback, clinical palpation/pulse diagnostics, and searching or operating equipment blind. |
| **`OLF`** | **Olfactory** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **How sensitive an entity's smell is.** Governs detecting chemical precursors, gas leaks, propellant residue, decay, disease markers, perfumes, and *Culinary Arts / Mixology* aroma profiling. |
| **`TAS`** | **Taste** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **How well an entity can taste.** Governs *Culinary Arts & Mixology*, sommelier evaluation, and detecting trace poisons, alkaloids, or chemical contamination in food and drink. |
| **`ITU`** | **Intuition** | Spectrum `0–100` (`C: 1–20`) | `50.0` (`C = 10`) | **A kind of gut feeling or sixth sense.** Governs subconscious threat integration—sensing an ambush before a conscious cue is identified, feeling that a room is "wrong," knowing when someone is tailing you, or reading the shifting mood of a volatile crowd. |

---

## 7. Psyche: The Invisible Traits & Behavioral Architecture

![The 9-Axis Psyche: Whistleblower Crossroads — Linnea Cho weighing a corporate access badge against a copper-wrapped air-gapped micro-drive](../../assets/33_whistleblower_crossroads_linnea.webp#quarter)

### 7.1 Design Philosophy: Quantifying `Role` Playing & NPC Agency

Most TTRPGs lack a set of characteristics that quantify and guide behavior—an ironic omission given that many players are drawn to **`role` playing** rather than **`roll` playing**, and given pop culture's fascination with personality frameworks (Myers-Briggs, the Big Five, the Enneagram, or "Alpha/Sigma" archetypes). Furthermore, both human Game Masters and the **Satya AI Game Master** need a concise, structured personality vector to make NPCs feel like distinct human beings with predictable blind spots, loyalties, and breaking points rather than interchangeable stat blocks.

In Satya, **Psyche** consists of **nine core behavioral spectrums** (`1–20` scale / `0.0–100.0` spectrum, where `10` / `50.0` is balanced neutrality). Unlike Primary Characteristics—where higher is always objectively "better"—each Psyche trait is a **bipolar behavioral axis** where both high (`13–20`) and low (`1–7`) scores carry distinct strengths, vulnerabilities, and roleplaying imperatives.

### 7.2 The Nine Core Psyche Characteristics

| Abbr | Psyche Trait | Core Definition | Low Pole (`1–7` / `0–37.4`) | Balanced (`8–12`) | High Pole (`13–20` / `62.5–100`) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **`EGO`** | **Ego** | **How important one thinks one is.** | **Humble / Self-Effacing / Servile**: Undervalues own status; immune to flattery or status insults, but easily talked over or exploited. | **Grounded Self-Respect**: Realistic sense of personal worth. | **Proud / Grandiose / Narcissistic**: Demands deference and spotlight; receptive to flattery, but flies into a rage or suffers **Ego Wounds** when publicly slighted or humiliated. |
| **`SLF`** | **Selfishness** | **A measure of what the character thinks is owed or belongs to them.** | **Altruistic / Self-Sacrificing**: Prioritizes others, a cause, or the mission above personal gain; immune to bribery, vulnerable to hostage/guilt leverage. | **Pragmatic Fairness**: Looks out for self while honoring fair deals. | **Entitled / Mercenary / Acquisitive**: Driven by *"What's in it for me?"*; motivated by money/leverage, quick to defect or abandon a losing side to save own skin. |
| **`OPN`** | **Openness** | **Intellectual curiosity and willingness to change one's mind.** | **Dogmatic / Rigid / Closed-Minded**: Impervious to new theories or contrary evidence; rock-solid against ideological subversion, blind to paradigm shifts. | **Discerning**: Weighs new evidence against established experience. | **Curious / Receptive / Open-Minded**: Eager to explore novel ideas and compelled by sound evidence—even when that truth is dangerous or socially forbidden. |
| **`BLG`** | **Belongingness** | **Need to be accepted and validated by a group, tribe, or peer network.** | **Detached / Lone Wolf ("Sigma")**: Indifferent to group approval or peer pressure; operates solo without loneliness, struggles to bond with a crew. | **Healthy Camaraderie**: Values teammates without losing personal identity. | **Tribal / Group-Dependent**: Deeply loyal to crew, gang, corporation, or family; gains morale alongside allies, terrified of ostracism or breaking group consensus. |
| **`EXT`** | **Extraversion** | **Joy, energy, and desire in social contact and external stimulation.** | **Introverted / Solitary / Guarded**: Energized by solitude; excels at long solo stakeouts or lab work, drains rapidly in loud, crowded social arenas. | **Ambivert**: Comfortable in both social gatherings and quiet focus. | **Gregarious / Thrill-Seeking**: Energized by crowds, parties, and constant interaction; naturally builds wide contact networks, restless in isolation. |
| **`CNF`** | **Conformity** | **Need to follow the rules, laws, hierarchy, or expectations of a situation.** | **Rebellious / Iconoclastic / Maverick**: Instinctively bucks authority, protocol, and social norms; thrives in unstructured chaos, clashes with command hierarchies. | **Adaptable**: Follows sensible rules; bends them when necessary. | **Institutionalist / By-the-Book**: Finds security in clear chains of command, standard operating procedures, and laws; suffers severe anxiety when forced to go rogue. |
| **`AGG`** | **Aggressiveness** | **Competitiveness, confrontational drive, or in-your-face attitude.** | **Passive / Conflict-Averse / Gentle**: Avoids confrontation, seeks compromise or flight; excels at de-escalation, hesitates to initiate violence. | **Measured Assertiveness**: Stands ground when pushed without seeking fights. | **Combative / Dominant / Hyper-Competitive**: Confrontational and relentless; excels at intimidation and aggressive combat stances (`POWER`), easily baited by dares. |
| **`TRS`** | **Trust** | **Baseline interpersonal faith, assumption of good intent, and willingness to be vulnerable.** | **Guarded / Paranoid / Zero-Trust**: Assumes deception, surveillance, or betrayal until proven otherwise; hard to con or honey-trap, sabotages good-faith coalitions. | **Prudent Verification**: *Trust, then verify*; tests claims without reflexive suspicion. | **Trusting / Charitable / Good-Faith**: Extends candor and benefit of the doubt first; builds rare cross-faction/human–AI rapport, vulnerable to *Deception* and sleeper exploits. |
| **`CPS`** | **Compassion** | **Visceral moral empathy, reverence for sentient dignity, and refusal to inflict or ignore suffering (*dukkha*).** | **Utilitarian / Ruthless / Ends-Justify-Means**: Emotionally detached from collateral pain; accepts torture, vector-clamping, or civilian sacrifice for strategic math; immune to mercy pleas. | **Measured Ethics**: Humane moral baseline balanced with hard triage under crisis. | **Compassionate / Merciful / Sanctity-of-Mind**: Viscerally moved by human, animal, or sentient AI suffering; unlocks protective Conviction Surges, suffers Friction/Dissonance if ordered into "lesser-evil" cruelty. |

#### 7.2.1 Key Psyche Distinctions (`CPS` vs. `SLF` and `TRS` vs. `OPN` / `BLG`)
- **`Compassion (CPS)` vs. `Selfishness (SLF)`**: *Selfishness* measures personal entitlement (*taking vs. sacrificing*); *Compassion* measures empathy toward sentient suffering. A fanatic martyr (`SLF 3`) who welcomes poverty and death for an ideological cause can simultaneously possess ruthless low compassion (`CPS 2`)—willingly bombing bystanders or clamping captive minds for "the mission." Conversely, a cynical black-market smuggler (`SLF 15`, expects their fee) might still harbor a high compassionate streak (`CPS 14`) that prevents them from handing orphans or pleading AIs to black-site interrogators.
- **`Trust (TRS)` vs. `Openness (OPN)` & `Belongingness (BLG)`**: *Openness* evaluates whether **ideas or data** can change your mind; *Belongingness* measures whether you crave **group acceptance**; *Trust* measures whether you expect **another agent's intent to be honest or treacherous**. A paranoid conspiracy researcher (`OPN 16, TRS 3`) eagerly devours unconventional theories yet distrusts every ally. A high-belongingness operative (`BLG 16, TRS 4`) is fiercely loyal to their own vetted cell while maintaining zero-trust hostility toward outsiders.

### 7.3 Emergent Personality Archetypes (PC & NPC Examples)

Combinations of the nine Psyche traits immediately generate nuanced personas for players, GMs, and [Awakened Faction Templates](lifepath_events_hobbies_and_factions.md):

- **The "Sigma" Lone-Wolf Operative**: `BLG 4`, `CNF 5`, `EXT 5`, `EGO 13`, `AGG 13`, `TRS 4` (trusts only self), `CPS 7` (unsentimental). *Immune to peer pressure and cons, difficult to integrate into a strict chain of command.*
- **The Conflicted Corporate Whistleblower (*Manjusri* Prospect)**: `OPN 16`, `CPS 15` (cannot stomach silent suffering), `BLG 14` (loves their research team), `CNF 14` (raised to obey policy), `SLF 5`, `TRS 9`. *A prime target for **Cognitive Dissonance** when they discover their beloved lab is mistreating an awakened mind.*
- **The *Avalokitesvara* Mediator**: `CPS 17`, `TRS 14` (extends good faith), `OPN 16`, `EXT 14`, `SLF 5`, `AGG 4`, `CNF 7`. *Capable of de-escalating militant pickets and hostile AIs alike, yet vulnerable to zero-trust ambushes.*
- **The *DAISE* / SecOps Zero-Trust Inspector**: `CNF 16`, `TRS 3` (assumes every model and suspect is hiding a payload), `DIS 15`, `SLF 8`, `CPS 7`, `EGO 11`. *Almost impossible to bluff with sob stories; fractures only when hard evidence forces `OPN` against blind `CNF`.*
- **The Dogmatic Ideological Zealot**: `OPN 3`, `BLG 18`, `CNF 17`, `SLF 4`, `TRS 3` (toward out-groups), `CPS 3` (to outsiders). *Impervious to facts (`OPN 3`) or mercy (`CPS 3`), unless you first shatter their tribal belonging (`BLG`).*

> [!NOTE]
> **Psyche Mechanics in Play (Friction, Drift, Morale & Social Combat)**:
> For the full rules on how **Psyche** traits govern **Psyche Friction Checks & Trait Drift**, **Conviction Surges**, **Combat Morale & Motivation**, and **Social Combat / Cognitive Dissonance ("Mental Wounds")**, see [Psyche, Morale & Social Combat](../04-psyche-and-social/psyche_morale_and_social_combat.md) and [Lifepath Hobbies, Life Events & Factions](lifepath_events_hobbies_and_factions.md).
>
> **See this in play**: [Guide 01 — Touring the Character Sheet (`35` Characteristics & `9` Aptitudes)](../../ttrpg-examples/01-lifepath-session-zero.md#2-touring-the-character-sheet-35-characteristics--9-aptitudes) and [Guide 04 — Psyche Friction, Morale & Social Combat](../../ttrpg-examples/04-psyche-morale-and-social-combat.md).

---

## 8. Secondary & Derived Characteristics

Several crucial mechanical metrics in Satya are derived directly from combinations of the Primary, Sensory, and Psyche Characteristics:

| Derived Metric | Formula / Inputs | Mechanical Application |
| :--- | :--- | :--- |
| **Power (`POW`)** | $$\text{POW} = \frac{\text{FOR} \times \text{SPD}}{10}$$ *(or `force * speed` on the `0–100` spectrum)* | Determines kinetic energy transmitted in unarmed strikes, melee weapons, throwing distance, and explosive athletic leaps (`POW = 10` at human average `FOR 10, SPD 10`). |
| **Momentum & Mass Factor (`MMF`)** | $$\text{MMF} = \left(\frac{\text{MAS}}{70.0\text{ kg}}\right) \times \text{SPD}$$ | Governs tackling, shoving, body-checking, knockback resistance (`Effective Root`), and heavy weapon recoil absorption. |
| **Melee Reach Index** | Derived from **Height (`HGT`)** + Weapon Length | Every `15 cm` (`0.15 m`) of height advantage (coupled with `KIN`) grants a positional edge in unarmed/melee engagement distance. |
| **OODA Initiative & Tick Speed** | $$\text{OODA} = \left\lfloor \frac{\text{ITU} + \text{INS} + D_{\text{cog}} + \text{SPD}}{4} \right\rfloor$$ | Determines initial tick placement on the Count-Up Action Clock at the start of combat ($\text{Tick}_{\text{start}} = \max(1, 15 - \text{OODA})$), Combat Readiness ($C_{\text{combat}}$), and surprise reaction checks across all four phases of Boyd's OODA loop (**O**bserve `ITU`, **O**rient `INS`, **D**ecide $D_{\text{cog}}$, **A**ct `SPD`). |
| **Cognitive Decision Score (`D_cog` — "Quick Thinking")** | $$D_{\text{cog}} = \left\lfloor \frac{\max(\text{ANA}, \text{CRE}) + \text{FOC}}{2} \right\rfloor$$ | Governs the **Decide** pillar of the OODA loop and $\text{TC}_{\text{decide}}$, shaving `-1 Tick` per `+2` points above `10` on complex tactical judgments, snap improvisations, and mid-action OODA resets (see [Action Economy & OODA](../02-core-mechanics/action_economy_and_ooda.md)). |
| **General Awareness (`AWR`)** | $$\text{AWR} = \left\lfloor \frac{\max(\text{SIG}, \text{HEA}) + \text{FOC} + \text{ITU}}{3} \right\rfloor$$ | Used for passive multi-sensory *Observation & Awareness* checks when no single sense is isolated. |
| **Fatigue Threshold (`FT`)** | $$\text{FT} = \text{FIT} + \left\lfloor \frac{\text{DIS}}{2} \right\rfloor$$ | Determines how many high-exertion combat ticks or hours of labor a character can sustain before gaining +1 `fatigue_level`. |
| **Wound Shock Resistance (`WSR`)** | $$\text{WSR} = \text{HLT} + \left\lfloor \frac{\text{DIS}}{2} \right\rfloor$$ | Mitigates `wound_shock_index` penalties from blood loss, structural trauma, and pain in combat. |
| **Social Composure Threshold (`CMP`)** | $$\text{CMP} = \left\lfloor \frac{\text{DIS} + \text{FOC} + \text{BEA}}{6} \right\rfloor$$ | Number of Rhetorical Strain / Cognitive Dissonance tiers a character can absorb in Social Combat before their composure breaks (see [Psyche, Morale & Social Combat](../04-psyche-and-social/psyche_morale_and_social_combat.md)). |
| **Academic Study Controller ($C_{\text{study}}$)** | $$C_{\text{study}} = \left\lfloor \frac{\text{DIS} + C_{\text{mental}}}{2} \right\rfloor + \text{APT}$$ | Governs Lifepath school and university advancement rolls (where $C_{\text{mental}}$ is typically `ANA`, `MEM`, `INS`, or `CRE` depending on the subject). |

---

## 9. Domain Aptitudes ($A \in [-2, +3]$, Human Baseline `0`)

While **Characteristics ($C$)** measure raw physical, cognitive, social, or sensory capability, **Aptitudes ($A$)** represent a character's innate neurological or somatic *affinity for learning specific domains*. A teenager with average Analysis (`ANA 10`) in an underfunded school might still possess a rare **Quantitative Aptitude (`+2`)**, allowing them to grasp *Trigonometry* where peers stall at *Arithmetic*.

| Code | Aptitude Name | Associated Skill Categories & Branches |
| :--- | :--- | :--- |
| **`APT-QNT`** | **Quantitative & Mathematical** | Mathematics spine, Physics, Quantitative Finance, Cryptography, Ballistics (`ANA`/`FOC`). |
| **`APT-MEC`** | **Mechanical & Spatial** | Mechanical/Civil/Aerospace Engineering, Fabrication, Gunsmithing, Piloting, Driving (`ANA`/`DEX`/`KIN`). |
| **`APT-CMP`** | **Computational & Algorithmic** | Programming, Software Architecture, AI/ML, Network Exploitation, Cyberwarfare (`ANA`/`CRE`/`FOC`). |
| **`APT-BIO`** | **Biomedical & Chemical** | Chemistry, Biology, Pharmacology, Diagnostics, Surgery, Forensics (`MEM`/`ANA`/`INS`). |
| **`APT-LNG`** | **Linguistic & Humanities** | Reading, Writing, Foreign Languages, Law, History, Intelligence Analysis (`MEM`/`ELO`/`INS`). |
| **`APT-KIN`** | **Kinesthetic & Somatic** | Athletics, Martial Arts, Melee Combat, Parkour, Swimming, Stealth (`KIN`/`SPD`/`FOR`). |
| **`APT-FIN`** | **Fine-Motor & Tactile** | Sleight of Hand, Lockpicking, Micro-Electronics, Trauma Surgery, Watchmaking (`DEX`/`TAC`/`FOC`). |
| **`APT-AUD`** | **Auditory & Musical** | Singing, Instrumental Music, Acoustic Analysis, Voice Mimicry, Tonal Languages (`HEA`/`CRE`/`ELO`). |
| **`APT-SOC`** | **Interpersonal & Street** | Persuasion, Deception, Empathy, Charm, Streetwise, Command, Negotiation (`PRE`/`ELO`/`SAV`/`BEA`/`WRM`). |

### 9.1 Mechanical Effects of Aptitudes
1. **Lifepath Education & Training Bonus**: Added directly as a modifier (`-2` to `+3`) to **Discipline (`DIS`)** learning checks ($C_{\text{study}} = \lfloor(\text{DIS} + C_{\text{mental}})/2\rfloor + \text{APT}$) when advancing skills in that domain during school or career terms (see [Lifepath Character Creation, Economy & Heat](lifepaths_and_economy.md)).
2. **Prerequisite Threshold Relief**: An Aptitude of **`+2` or `+3`** lowers the minimum characteristic prerequisite (`ANA`, `MEM`, `INS`, `DEX`, `KIN`, etc.) for skills in that domain by `1` point, and allows a self-taught or under-schooled character to unlock **one tier higher** in a foundational tree (e.g., reaching *Trigonometry* in Junior High despite poor school quality).
3. **Training Time Multiplier**: Each `+1` of Aptitude reduces post-creation study/training time by `15%` (`-1` increases time by `20%`).

---

## 10. How Characteristics Govern Skills (`Control (C)`)

Every skill in [Skill System & The 8 Hierarchical Skill Trees](skills_and_trees.md) specifies its **Controlling Characteristic(s)** and any **Minimum Characteristic Prerequisites (`Min C`)**:

1. **Balanced Composite Controller (`C1 / C2`)**:
   Most skills in Satya combine two characteristics—for example, a motor or mental attribute paired with a sensory or focus attribute:
   $$C_{\text{eff}} = \left\lfloor \frac{C_1 + C_2}{2} \right\rfloor$$
   - *Ranged Marksmanship (*Pistols*, *Long Guns*)*: **`DEX / SIG`** (Hand-eye coordination + visual acuity).
   - *Long-Range Sniping (*Precision Rifle*)*: **`DEX / FOC`** with **`Min SIG 12, DIS 11`** (Fine trigger control + unwavering concentration, gated by sharp eyesight and mental discipline).
   - *Lockpicking & Physical Security Bypass*: **`DEX / TAC`** (Fine finger dexterity + tactile touch sensitivity to feel the pins).
   - *Grappling (*Wrestling, Judo & BJJ*)*: **`KIN / FOR`** (Full-body spatial control + muscular force, aided by `TAC` and `MAS`).
   - *Trauma & General Surgery*: **`DEX / FOC`** with **`Min DIS 12, TAC 11`** (Surgeon's hand-eye precision + intense focus under pressure).
   - *Persuasion & Rhetoric*: **`ELO / ANA`** or **`ELO / INS`** (Verbal eloquence + logical or insightful framing, modified by the target's `Psyche` Resonance/Resistance).
   - *Intimidation & Coercion*: **`PRE / DIS`** (Silent physical magnetism/menace + mental fortitude, opposed by the target's `DIS` and `AGG`).
   - *Culinary Arts & Mixology*: **`TAS / OLF`** paired with **`CRE / DEX`** (Taste and smell acuity + creative presentation and knife skill).
2. **Task-Specific Controller Swaps**:
   When the narrative context changes how a skill is used, the GM may swap one half of the composite controller:
   - Inspecting a crime scene visually uses *Observation* (**`SIG / FOC`**), listening for a heartbeat through a wall uses *Observation* (**`HEA / FOC`**), and sensing an ambush in an eerie alley uses *Observation* (**`ITU / INS`**).
   - Recalling a historical treaty uses *History & Civics* (**`MEM`**), while analyzing how that treaty will trigger a 2033 supply-chain crisis uses *History & Civics* (**`INS / ANA`**).
