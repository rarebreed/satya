# Lifepath Character Creation, Socioeconomic Upkeep (`SQM`), Contacts, Cover Identities & `Heat`

> **Rust Engine Implementation**: [`crates/satya-engine-character/src/lifepath_economy.rs`](../../../crates/satya-engine-character/src/lifepath_economy.rs) (`LifepathStageId`, `SocioeconomicTier`, `CareerTermAdvancementInput`, `MonthlyUpkeepInput`, `BlackMarketAcquisitionInput`, `OperationalHeatState`), [`crates/satya-engine-character/src/economy_gear.rs`](../../../crates/satya-engine-character/src/economy_gear.rs) (`ContactProfile`, `FavorSeverityTier`, `CoverIdentityTier`, `COVER_IDENTITY_CATALOG`, `SafehouseTier`, `SAFEHOUSE_CATALOG`, `evaluate_operational_heat`, `evaluate_contact_favor_request`, `evaluate_cover_identity_scrutiny`, `evaluate_cover_identity_burn`, `evaluate_safehouse_compromise_check`), [`crates/satya-engine-character/src/lifepath_catalog.rs`](../../../crates/satya-engine-character/src/lifepath_catalog.rs), [`crates/satya-engine-character/src/lifepath_specialties.rs`](../../../crates/satya-engine-character/src/lifepath_specialties.rs) (`CareerSpecialty`, `TermDurationPolicy`), and [`crates/satya-engine-character/src/walkthroughs.rs`](../../../crates/satya-engine-character/src/walkthroughs.rs).  
> **Guided Play Examples**: See [Guide 01: Session Zero — Lifepaths, Characteristics, Economy & Heat](../../ttrpg-examples/01-lifepath-session-zero.md) and [Guide 07: Contacts, Cover Identities & Safehouses](../../ttrpg-examples/07-tradecraft-contacts-cover-and-investigation.md).

In **Satya**, characters are not assembled from an unconstrained point-buy shopping cart where an academic researcher can arbitrarily purchase *Heavy Machine Guns* or a street teen can buy *Aerospace Engineering* without knowing *Algebra*. Instead, characters are created chronologically through **Lifepath Stages**, and their ongoing campaign operations are grounded by their **Socioeconomic Tier (`SQM`)**, **Black-Market `[Access]` Procurement Gates**, and **Operational `Heat`**.

This chapter builds directly on [Character Characteristics & Aptitudes](characteristics_and_aptitudes.md), the skill prerequisites in [Skill System & The 8 Hierarchical Skill Trees](skills_and_trees.md), and the [Mathematical Notation, Variables & Formula Glossary](../01-foundation/mathematical_notation_glossary.md).

---

## 1. Chronological Lifepath Architecture

![Chronological Lifepaths Panorama — Public school yard and independent repair bay contrasted across an elevated commuter rail corridor against mid-rise corporate office parks](../../assets/124_chronological_lifepaths_2035_style_b.webp#spread)

At every lifepath stage, the character's **Socioeconomic Class**, **School Quality (`SQM`)**, **Discipline (`DIS`)**, **Mental Primary Characteristics (`ANA`, `MEM`, `INS`, `CRE`, `FOC`)**, **Aptitudes (`APT`)**, and **Life Events** determine which skill trees open and how high those skills advance:

> **See this in play**: [Guide 01 — Walking the Lifepaths Roll-by-Roll](../../ttrpg-examples/01-lifepath-session-zero.md#3-walking-the-lifepaths-roll-by-roll) walks through generating three complete characters across urban poor, middle-class academic, and rural frontier tracks.

```mermaid
flowchart LR
    S1["<b>Stage 1: Origin (Ages 0–5)</b><br/>Socioeconomic Class & SQM<br/>Characteristics & Aptitudes<br/>Baseline Talents (N=1)"]
    S2["<b>Stage 2: Elementary (Ages 6–11)</b><br/>School Quality Tier (SQM)<br/>Reading, Writing, Arithmetic<br/>Childhood Talents"]
    S3["<b>Stage 3: Junior High (Ages 12–14)</b><br/>DIS + Mental + APT Rolls<br/>Algebra/Trig Gate Check<br/>Adolescent Life Event Roll"]
    S4A["<b>Stage 4A: High School (Ages 15–18)</b><br/>Academic / STEM / Vocational Track<br/>Unlocks Trig, Calc, Physics, Chem, Coding"]
    S4B["<b>Stage 4B: Urban Dropout / Street (Ages 15–18)</b><br/>Academic Tree Freezes<br/>Unlocks [Access: Illicit] Gang / Street Skills"]
    S4C["<b>Stage 4C: Rural / Agrarian Youth (Ages 15–18)</b><br/>Academic Tree Freezes (Unless GED)<br/>Unlocks [Access: Vocational] Hunting, Livestock, Farming"]
    S5A["<b>Stage 5A: Higher Ed (Ages 18–22+)</b><br/>University / Med / Law / Trade Guild<br/>Unlocks [Access: Academic / Licensed]"]
    S5B["<b>Stage 5B: Restricted Service (Ages 18+)</b><br/>Military / Police / SWAT / Intel<br/>Unlocks [Access: Restricted] Combat & Ordnance"]
    S5C["<b>Stage 5C: Underworld / Civilian / Rural Career</b><br/>Syndicate / Blue-Collar / Frontier Ranger<br/>Advances Career Specializations"]

    S1 --> S2 --> S3
    S3 -- "Stays in School" --> S4A
    S3 -- "Urban Dropout (Age 15)" --> S4B
    S3 -- "Rural / Frontier Youth (Age 15)" --> S4C
    S4A --> S5A
    S4A --> S5B
    S4A --> S5C
    S4B -- "GED / Waiver" --> S5B
    S4B --> S5C
    S4C -- "GED / Enlistment" --> S5B
    S4C --> S5C
```

---

### 1.1 Stage 1: Socioeconomic Origin & School Quality (Ages 0–5)

The character's starting family background establishes their **Socioeconomic Class**, which sets the **School Quality Modifier (`SQM`)** for their K–12 education, seeds their initial **Dual-Standing Profile** (`Wealth Tier`, `Institutional Status`, `Street Cred`), grants an **Origin Contact**, and shifts adolescent crisis risk:

| Roll (`2d20`) | Socioeconomic Class | Starting Standing (`Wealth` / `InstStatus` / `StreetCred`) | School System Assigned & `SQM` | Early Exposure (`+1` / `N = 1`) & Origin Contact | Dropout Risk |
| :---: | :--- | :---: | :--- | :--- | :---: |
| **`2–7`** | **Destitute / Urban Underclass** | `W 2` · `Inst 2` · `Cred 2` | Blighted Public School (**`+4`** to $\text{TN}_{\text{edu}}$) | *Stealth*, *Observation*, or *Brawling* `+1` · *Shelter / Mutual-Aid Coordinator* | **High** (`2–16` = `30.0%`) |
| **`8–14`** | **Working Poor** | `W 3` · `Inst 3` · `Cred 1` | Low-Income Public School (**`+2`** to $\text{TN}_{\text{edu}}$) | *Brawling*, *Running*, or *Manual Dexterity* `+1` · *Neighborhood Clinic / Trade Steward* | **Elevated** (`2–13` = `19.5%`) |
| **`15–26`** | **Working / Lower-Middle Class** | `W 5` · `Inst 5` · `Cred 0` | Standard Municipal Public (**`0`** Baseline) | *Ground Vehicle*, *Manual Dexterity*, or *Digital Literacy* · *Local Municipal Foreman* | **Moderate** (`2–9` = `9.0%`) |
| **`27–33`** | **Professional Middle Class** | `W 6` · `Inst 6` · `Cred 0` | Suburban Magnet / Charter (**`-2`** to $\text{TN}_{\text{edu}}$) | *Digital Literacy* (`N = 1`) + Art/Athletic · *University / Clinic Advisor* | **Low** (`2–6` = `3.75%`) |
| **`34–38`** | **Upper-Middle / Technocratic** | `W 8` · `Inst 8` · `Cred 0` | STEM Prep Academy (**`-4`** to $\text{TN}_{\text{edu}}$) | *Digital Literacy* (`N = 2`), *Foreign Language* (`N = 1`) · *Corporate / Research Sponsor* | **Very Low** (`2–4` = `1.5%`) |
| **`39–40`** | **Wealthy / Corporate Elite** | `W 9` · `Inst 9` · `Cred 0` | Private Boarding + AI Tutors (**`-6`** to $\text{TN}_{\text{edu}}$) | *Foreign Language* (`N = 2`), *Persuasion* (`N = 2`), *Music* · *Boardroom / Legal Retainer* | **Minimal** (`2` = `0.25%`) |

#### Universal Childhood Baseline (Granted to All Characters at Age 5)
- **Native Language Speech**: `N = 2`
- **All Other Talents (`TAL`)**: `N = 1` (*Running*, *Jumping*, *Climbing*, *Swimming*, *Brawling*, *Throwing*, *Observation*, *Stealth*, *Charm & Rapport*, *Persuasion & Rhetoric*, *Deception & Fast-Talk*, *Intimidation & Coercion*, *Empathy & Read Person*, *Singing*, *Drawing*).

---

### 1.2 The Educational Advancement Roll Mechanic (`DIS` + Mental Characteristic + `APT`)

At the end of each schooling stage (Elementary, Junior High, High School, University), the character makes an **Educational Advancement Roll** for each core academic track (Literacy/Humanities, Mathematics, Science/Tech, and Electives) to see how many Skill Levels ($N$) they gain and whether they unlock the next node in the Skill Tree.

The roll uses the standard Satya `2d20` Cascading Engine (`N = 2` pairs representing multi-year study over the school stage), governed by a **Composite Study Characteristic ($C_{\text{study}}$)** combining **Discipline (`DIS`)** (or **Focus (`FOC`)**) with the track's primary Mental Characteristic ($C_{\text{mental}}$: **`ANA`** for Math/Physics/CS, **`MEM`** for Literacy/Law/Biology, **`INS`** for Social Sciences/Diagnostics, or **`CRE`** for Arts):

$$C_{\text{study}} = \left\lfloor \frac{\text{DIS} + C_{\text{mental}}}{2} \right\rfloor + \text{APT}_{\text{domain}}$$

$$\text{TN}_{\text{edu}} = 31 - C_{\text{study}} + \text{SQM}$$

- **Why Discipline (`DIS`) Is Equal to Raw Mental Ability ($C_{\text{mental}}$)**:
  A brilliant analytical thinker with `ANA 16` and terrible study habits (`DIS 6`) has $C_{\text{study}} = 11$, whereas a diligent student with `ANA 12`, `DIS 14`, and `APT +2` has $C_{\text{study}} = 15$ ($\text{TN}_{\text{edu}} = 16$ at a standard school).
- **Interpreting the Cascade Successes (`0` to `2` pairs rolled per stage)**:
  - **`0` Successes (Struggled / Barely Passed)**: The foundational skill advances by **`+0` levels** (or remains at its entry floor `N = 1`). Does **not** unlock the next advanced branch in the tree during this stage.
  - **`1` Success (Solid Academic Progress)**: Increases the current stage's target skill by **`+1` level** (or unlocks the stage's standard next node at `N = 1`).
  - **`2` Successes (Honor Roll / Accelerated Mastery)**: Increases the current skill by **`+1` level AND unlocks the next tier node in the Skill Tree at `N = 1` (or `+2` total levels)**—allowing a bright, disciplined student to jump ahead to *Algebra* or *Trigonometry* early!

---

### 1.3 Stage 2: Elementary School (Ages 6–11)

1. **Automatic Curriculum Grants (Entry Floor)**:
   Every child attending elementary school (even in a poor district) acquires the four foundational `KNO` roots at **`N = 1`**:
   - **Reading** (`N = 1`)
   - **Writing & Composition** (`N = 1`)
   - **Arithmetic** (`N = 1`)
   - **Digital & AI Literacy** (`N = 1` — ubiquitous by 2020–2031)
2. **Elementary Advancement Rolls (`N = 2` pairs of `2d20` vs. $\text{TN}_{\text{edu}}$)**:
   - **Literacy Roll (`DIS/MEM + APT-LNG`)**:
     - `0` Successes: *Reading* `N = 1`, *Writing* `N = 1` (Functional / rudimentary literacy).
     - `1` Success: *Reading* `N = 2`, *Writing* `N = 2`.
     - `2` Successes: *Reading* `N = 3`, *Writing* `N = 2`, *History & Civics* `N = 1`.
   - **Mathematics Roll (`DIS/ANA + APT-QNT`)**:
     - `0` Successes: *Arithmetic* remains `N = 1` (Struggles with fractions/long division).
     - `1` Success: *Arithmetic* advances to `N = 2` (Meets prerequisite for *Algebra & Geometry*).
     - `2` Successes: *Arithmetic* advances to `N = 3` AND unlocks **Algebra & Geometry** at `N = 1` in 6th grade!
   - **Playground / Recess Talent Development**:
     Pick **two** Talents (e.g., *Running*, *Brawling*, *Climbing*, *Observation*, *Singing*, *Drawing*, *Deception*) and increase one to `N = 2`.

---

### 1.4 Stage 3: Junior High / Middle School (Ages 12–14)

During Junior High (Grades 7–9, ages 12–14), students build on their Elementary foundation—and face the first **Adolescent Life Event Check**.

1. **Junior High Advancement Rolls (`N = 2` pairs of `2d20` vs. $\text{TN}_{\text{edu}}$)**:
   - **Mathematics Progression Roll (`DIS/ANA + APT-QNT`)**:
     - *If entering Junior High with Arithmetic `N = 1`*:
       - `0` Successes: *Arithmetic* stays `N = 1`.
       - `1` Success: *Arithmetic* reaches `N = 2`.
       - `2` Successes: *Arithmetic* reaches `N = 2` and unlocks *Algebra & Geometry* `N = 1`.
     - *If entering Junior High with Arithmetic `N >= 2`*:
       - Automatically unlocks **Algebra & Geometry** `N = 1`.
       - `0` Successes: *Algebra & Geometry* remains `N = 1`.
       - `1` Success: *Algebra & Geometry* advances to `N = 2`.
       - `2` Successes (Bright/Disciplined or High `APT-QNT`): *Algebra & Geometry* advances to `N = 2` AND unlocks **Trigonometry & Pre-Calculus** at `N = 1` (or `N = 2` if they already unlocked *Algebra* in Elementary School)!
   - **General Science Roll (`DIS/ANA + APT-QNT` or `DIS/MEM + APT-BIO`)**:
     - Requires *Reading* $\ge 2$ and *Arithmetic* $\ge 2$.
     - `0` Successes: *General Physical Science* `N = 1` OR *General Biology* `N = 1`.
     - `1` Success: *General Physical Science* `N = 1` AND *General Biology* `N = 1` (or one at `N = 2`).
     - `2` Successes: Both at `N = 2`.
   - **Literacy & Social Studies Roll (`DIS/MEM + APT-LNG`)**:
     - `1+` Successes: Raises *Reading* or *Writing* by `+1` (up to `N = 3`) and grants *History & Civics* `N = 1`.
2. **Adolescent Life Event Check (Age 14–15)**:
   Roll `2d20` against the character's Socioeconomic Class **Dropout / Crisis Risk Threshold** (or choose deliberately)—and roll on the full **`2d20` Formative Life Events Table** and choose an **Adolescent Hobby / Club** in [Lifepath Hobbies, Formative Life Events & Factions](lifepath_events_hobbies_and_factions.md):
   - If the crisis check falls within the Crisis range (e.g., `2–13` for Working Poor, or `2–16` for Underclass), a **Disruptive Life Event** occurs at age 15 (such as family eviction, incarceration of a parent, school expulsion, or neighborhood gang war), forcing or pressuring the character out of formal schooling!

---

### 1.5 Stage 4: Ages 15–18 — High School Track vs. Urban Street Gang vs. Rural / Developing-Region Youth

At age 15, the character's lifepath branches into one of three distinct adolescent paths depending on whether they remain in formal secondary education, drop out into an urban street gang, or transition into rural, agrarian, pastoral, or developing-region field work—all shaped further by the character's chosen **Hobby / Club** and **Life Events** ([Lifepath Hobbies, Life Events & Factions](lifepath_events_hobbies_and_factions.md)).

#### Path 4A: Formal High School (Ages 15–18)
Students who remain in High School select (or qualify for) one of three sub-tracks:
- **Standard / College-Prep Track**:
  - Advances *Algebra & Geometry* to `N = 2–3`, unlocks **Trigonometry & Pre-Calculus** (`N = 1–2`), **General Chemistry** (`N = 1–2`), **Classical Physics** (`N = 1–2`), **Foreign Language** (`N = 1–2`), and **Ground Vehicle Driving** (`N = 1`).
- **AP / Honors STEM Track** (Requires *Algebra & Geometry* $\ge 2$, `ANA >= 11`, `DIS >= 11`):
  - Advances **Trigonometry & Pre-Calculus** to `N = 3`, unlocks **Calculus & Linear Algebra** (`N = 1–2`), **Applied Statistics** (`N = 1–2`), **Programming Fundamentals** (`N = 1–2`), **Classical Physics** (`N = 2`), and **General Chemistry** (`N = 2`).
  - *Crucial Gate*: Completing this track (or University Layer 1) is the gateway to **all University Engineering, Hard Science, and AI/ML degrees**.
- **Vocational / Technical High School Track**:
  - Caps formal math at *Algebra & Geometry* (`N = 2`) or *Trigonometry* (`N = 1`), and grants `[Access: Vocational]` practical skills: **Basic Tool Use** (`N = 2`), **Automotive & EV Mechanics** (`N = 2`), **Basic Electronics** (`N = 2`), **Metalworking & Welding** (`N = 1–2`), or **Digital OS Administration** (`N = 2`).

#### Path 4B: Urban School Dropout & Street Gang / Underworld Path (Ages 15–18)
When an urban character drops out of school at age 15 and joins a street gang:
1. **Academic Tree Freeze**:
   - The character receives **zero access** to `[Access: Academic]` courses (*Calculus*, *Classical Physics*, *Organic Chemistry*, *Software Engineering*).
   - Their Mathematics Spine freezes permanently at whatever level they reached by age 15 (*Arithmetic* `N = 2`, *Algebra* `N = 1–2`, or at absolute best *Trigonometry* `N = 1–2` if they were exceptionally bright/disciplined in Junior High).
   - Because *Calculus & Linear Algebra* (`N >= 3`) is a mandatory prerequisite for *Mechanical Engineering*, *Electrical Engineering*, *Aerospace Engineering*, *Chemical Engineering*, *Machine Learning*, and *Quantum Physics*, **those scientific and engineering disciplines are locked out**.
2. **Exclusive Gang / Underworld Skill Grants (`[Access: Illicit]`)**:
   Instead of classroom subjects, surviving 3 years in a street gang (ages 15–18) grants direct access to the **Street Gang Skill Package** (advancing via survival/discipline rolls governed by `DIS`, `SPD`, `KIN`, and `DEX`):
   - **Mandatory Core Gang Grants**:
     - **Streetwise & Gang Protocol**: `N = 2`
     - **Brawling** (`TAL`): Advances from `N = 1` to `N = 2` (or unlocks **Street Fighting & Dirty Tricks** `N = 1`)
     - **Intimidation** (`TAL`) or **Deception** (`TAL`): Advances to `N = 2`
     - **Simple Melee Weapons (Knife/Club)**: `N = 1` (unlocks **Knife Fighting** `N = 1`)
   - **Gang Role Elective Specialization (Choose 1 or Roll by Role)**:
     - **Shooter / Enforcer**: Unlocks **Pistols & Revolvers** (`N = 2`), **Concealed Draw & Street Shooting** (`N = 1`), and—if `FOR >= 10`—grants `[Access: Illicit]` to **Fully Automatic Weapons** (`N = 1`, representing illegal auto-sears/Glock switches and submachine guns)!
     - **Boost / Wheelman / Tech Thief**: Unlocks **Lockpicking & Security Bypass** (`N = 1`), **Vehicle Hotwiring & Transponder Spoofing** (`N = 2`), **Ground Vehicle** (`N = 2`), and **High-Speed Pursuit & Evasive Driving** (`N = 1`).
     - **Runner / Lookout / Burglar**: Unlocks **Parkour & Urban Free-Running** (`N = 1–2`), **Stealth** (`N = 2`), **Observation** (`N = 2`), **Sleight of Hand** (`N = 1`), and **Black Market Logistics / Street Dealing** (`N = 1`).
     - **Back-Alley Cook / Modder** (Requires *Algebra* $\ge 1$ or *Basic Tool Use* $\ge 1$): Unlocks **Clandestine Narcotics Synthesis** (`N = 1–2`) or **Improvised Munitions & Street Weapon Mods** (`N = 1–2`).

#### Path 4C: Rural, Agrarian & Developing-Region Youth Path (Ages 15–18)
Not every adolescent who leaves formal schooling at age 15 is an urban gang member. In rural heartlands, pastoral steppe/savanna communities, mountain villages, and underdeveloped regions or nations where secondary schools are distant or families depend on youth labor, adolescents spend ages 15–18 working the land, tending livestock, hunting and trapping, repairing off-grid machinery, or patrolling frontier borders:
1. **Academic Tree Freeze Without Criminal `Heat`**:
   - Leaving classroom education after age 15 triggers the **Academic Tree Freeze** on `[Access: Academic]` university-prep courses (*Calculus*, *Organic Chemistry*, *Classical Physics*) unless the character later completes an Adult GED / Equivalency Waiver in Stage 5.
   - However, unlike Path 4B, Path 4C unlocks **`[Access: Vocational/Licensed]`**, starts at **`Operational Heat = 0`** (except for the *Frontier Scout / Border Smuggler* archetype at `Heat = 1`), and builds deep self-reliance in **Tree 3 (Biology, Agriculture, Veterinary & Ethnobotany)** and **Tree 7 (Survival, Hunting & Animal Handling)**.
2. **Mandatory Core Rural / Developing-Region Youth Grants**:
   - **Foraging & Campcraft** (`TAL`, `INS/OLF`): Advances to `N = 2`
   - **Wilderness Survival (Biome-Specific)** (`INS/HLT`): Unlocks at `N = 1`
   - **Manual Dexterity & Tinkering** (`TAL`, `DEX/TAC`): Advances to `N = 2`
3. **Rural & Developing-Region Youth Specialization Archetypes (Choose 1)**:
   - **Subsistence Hunter, Trapper & Bush Guide**:
     - Advances **Stealth** to `N = 2` and **Wilderness Survival (Biome-Specific)** to `N = 2`.
     - Unlocks **Hunting, Trapping & Field Butchery** (`SIG/INS`) at `N = 2`, **Long Guns (Rifles, Carbines & Shotguns)** (`DEX/SIG`) at `N = 2`, and **Archery, Bows & Crossbows** (`DEX/SIG`) at `N = 1`.
   - **Agrarian Homesteader & Rural Mechanist**:
     - Unlocks **Agriculture, Agronomy & Crop Husbandry** (`INS/FOR`) at `N = 2`, **Animal Handling, Husbandry & Riding** (`INS/KIN`) at `N = 1`, **Automotive & Small-Engine Mechanics** (`DEX/ANA`, tractors, generators, irrigation pumps, bush bikes) at `N = 2`, **Carpentry & Woodworking** (`DEX/FOR`) at `N = 1`, and **Driving (Wheeled & Tracked Vehicles)** (`DEX/SIG`) at `N = 1`.
   - **Pastoral Herder, Stockman & Outrider**:
     - Unlocks **Animal Handling, Husbandry & Riding** (`INS/KIN`) at `N = 2`, **First Aid (BLS / CPR)** (`DEX/MEM`) at `N = 1`, **Veterinary Medicine & Livestock Care** (`INS/DEX`) at `N = 1`, **Herbalism, Ethnobotany & Field Remedies** (`MEM/OLF`) at `N = 1`, and **Land Navigation & Cartography** (`ANA/SIG`) at `N = 1`.
   - **Frontier Scout, Border Smuggler & Village Militia**:
     - Unlocks both `[Access: Vocational/Licensed]` and `[Access: Illicit]`.
     - Advances **Alertness & Situational Awareness** to `N = 2` and **Stealth** to `N = 2`.
     - Unlocks **Camouflage & Concealment** (`INS/SIG`) at `N = 2`, **Long Guns (Rifles, Carbines & Shotguns)** (`DEX/SIG`) at `N = 2`, and **Land Navigation & Cartography** (`ANA/SIG`) at `N = 1`.

---

### 1.6 Stage 5: Adult Career & Higher Education Terms (Ages 18+, Variable `2`-Year & `4`-Year Terms)

Stage 5 organizes adult education, military service, security/intelligence, and civilian/underground careers into **`17` canonical Career Tracks** paired with **`35` specialized Majors, Military MOS Branches, and Security Roles** grouped across four clusters: **Higher Education & Professional Schools**, **Military Services (6 Branches)**, **Security, Law Enforcement, Intelligence & PMC**, and **Corporate, Civic, Cyber, Trades, Rural & Underworld**.

#### 1.6.0 Variable Term Durations (`2`-Year vs. `4`-Year Terms)

Real career milestones take different lengths of time: a Master's degree or short enlistment takes **`2` years**, whereas a Bachelor's degree, Medical School, Law School, Aviation pipeline, or Navy Nuclear/Submarine commitment takes **`4` years**. To prevent min-max exploits, **all per-term budgets and rank caps scale linearly per year**:

| Term Length | Eligible Tracks / Specialties | Formal Training SP (`FOC + INS`) | Echelon Bonus | Experience SP (`INS`) | Single-Skill Rank Cap | Age Added |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: |
| **`2` Years** | **Graduate School (M.S./M.A./M.B.A./Ph.D.)**, short military enlistments (Combat Arms, Artillery, Engineering, Medical Corps, Surface Line, Security Forces, Maritime SAR), PMC, Patrol/SecOps, & Civilian/Underworld tracks | **`80` base + `15` / success** (`80 / 95 / 110`) | `+0 / +5 / +10` | **`+30 SP`** | **`+1` / term** | `+2` yrs |
| **`4` Years** *(Mandatory or Standard)* | **University Undergraduate (6 Majors)**, **Medical School (M.D.)**, **Medical Internship & Residency**, **Law School (J.D.)**, **Veterinary School (D.V.M.)**, **Military Aviation / SIGINT / Submarine / Nuclear Power / Aerospace Eng. / Orbital Ops / Spacecraft Flight / Special Operations**, **SWAT / Federal Tactical**, **Intel / Clandestine**, & 4-yr contracts | **`160` base + `25` / success** (`160 / 185 / 210`) | `+0 / +10 / +20` | **`+60 SP`** | **`+2` / term** | `+4` yrs |

Characters may take up to **`6` terms** (capped at **`20` total adult years**, max starting age **`38`**)—for example, a 4-year B.S. + 2-year M.S. + 2-year Ph.D. reaches Age `26` with the exact same `SP` and rank cap (`+4`) as two 4-year terms.

#### 1.6.1 Cluster A: Higher Education & Professional Schools (`[Access: Academic]`)

| Track & Specialty / Major | Term Length | Entry Prerequisites | `[Access]` Tags Granted | Core Skills Taught & Advanced |
| :--- | :---: | :--- | :--- | :--- |
| **University Undergrad — STEM, Engineering & Hard Sciences** | `4` yrs | HS Diploma/GED, *Trig* $\ge 2$, `ANA >= 11, DIS >= 10` | `Academic`, `Vocational` | *Calculus*, *Diff. Equations*, *Statistics*, *Physics*, *Programming*, *Algorithms*, *Mech/Elec/Aero Eng.*, *ML/AI 2.0*. |
| **University Undergrad — Pre-Med & Life Sciences** | `4` yrs | HS Diploma/GED, *Bio* $\ge 1$, *Reading* $\ge 2$, `MEM >= 11, ANA >= 10, DIS >= 11` | `Academic`, `Vocational` | *General Biology*, *General & Organic Chemistry*, *Anatomy & Physiology*, *Microbiology & Genetics*, *First Aid*, *Paramedicine/TCCC*, *Nursing*, *Pharmacology*, *Statistics*, *Psychology*. |
| **University Undergrad — Pre-Law & Political Science** | `4` yrs | HS Diploma/GED, *Reading* $\ge 2$, *Writing* $\ge 2$, `MEM >= 10, INS >= 10` | `Academic`, `Vocational` | *History & Political Science*, *Rhetoric & Debate*, *Archival Research*, *Philosophy & Ethics*, *Sociology*, *Bureaucracy*, *Negotiation*. |
| **University Undergrad — Humanities, Philosophy & Arts** | `4` yrs | HS Diploma/GED, *Reading* $\ge 2$, *Writing* $\ge 2$, `MEM >= 10, INS >= 10` | `Academic`, `Vocational` | *Philosophy & Ethics*, *History & PolSci*, *Sociology & Anthropology*, *Foreign Languages*, *Writing*, *Drawing/Music*, *Archival Research*. |
| **University Undergrad — Agriculture, Forestry & Pre-Vet** | `4` yrs | HS Diploma/GED, *Bio* $\ge 1$, `INS >= 9, DIS >= 9` | `Academic`, `Vocational` | *Agriculture & Agronomy*, *Ecology, Forestry & Soil Science*, *Animal Handling*, *Veterinary Care*, *Herbalism*, *Statistics*, *Land Navigation*. |
| **University Undergrad — Economics, Business & Policy** | `4` yrs | HS Diploma/GED, *Algebra* $\ge 2$, `ANA >= 10, ELO >= 10` | `Academic`, `Vocational` | *Economics, Finance & Accounting*, *Statistics*, *Bureaucracy & Logistics*, *Negotiation*, *Rhetoric*, *Digital & AI Literacy*. |
| **Graduate School — Master's (`M.S.` / `M.A.` / `M.P.P.` / `M.B.A.`)** | `2` yrs | Academic Unfrozen, Prior Degree (or `ANA/MEM >= 12`), `DIS >= 11` | `Academic`, `Vocational` | *Diff. Equations*, *ML/AI*, *Microbiology*, *Ecology*, *Nuclear Eng.*, or *Economics*, *Ethics*, *Sociology*, *Law*, *Leadership*. |
| **Graduate School — Doctoral (`Ph.D.`, repeatable `2`-yr terms)** | `2` yrs | Academic Unfrozen, Prior Degree (or `ANA/MEM >= 12`), `DIS >= 11` | `Academic`, `Vocational` | *Quantum/Nuclear Physics*, *Cryptography*, *AI/Robotics*, *Biotech*, or *Linguistics*, *Philosophy*, *Clinical Psych*, *Law*. |
| **Professional — Medical School (`M.D.` / `D.O.`)** | `4` yrs | Academic Unfrozen, *Bio* $\ge 1$, *Chem* $\ge 1$, `MEM >= 12, ANA >= 11, DIS >= 12` | `Academic`, `Licensed` | *Anatomy & Physiology*, *Organic Chem*, *Microbiology*, *Pharmacology*, *Clinical Diagnostics*, *Psychiatry*. |
| **Professional — Medical Internship & Residency** | `4` yrs | Medical / Pre-Med Degree (or *Anatomy* $\ge 2$), `MEM >= 12, DIS >= 12` | `Academic`, `Licensed` | *Paramedicine/TCCC*, *Nursing*, *Clinical Diagnostics*, *Trauma & General Surgery*, *Genetics & Cyber-Implants*, *Forensics*. |
| **Professional — Law School (`J.D.`, Bar & Clerkship)** | `4` yrs | Academic Unfrozen, *Reading* $\ge 3$, *Writing* $\ge 2$, `MEM >= 11, ELO >= 10, DIS >= 11` | `Academic`, `Licensed` | *Law & Jurisprudence*, *Rhetoric & Debate*, *Archival Research*, *Negotiation*, *Bureaucracy*, *Investigative Elicitation*. |
| **Professional — Veterinary Medical School (`D.V.M.`)** | `4` yrs | Academic Unfrozen, *Bio* $\ge 1$, *Chem* $\ge 1$, `INS >= 10, DIS >= 11` | `Academic`, `Licensed` | *Veterinary Medicine*, *Animal Handling*, *Anatomy*, *Microbiology*, *Pharmacology*, *Agriculture*, *Ecology*. |

#### 1.6.2 Cluster B: Military Services (6 Branches, Enlisted / Warrant / Officer Grades, MOS Specialties & SOF)

Military service is broken down by **Service Branch** (**Army**, **Navy**, **Air Force**, **Marines**, **Coast Guard**, **Space Force**) and **Service Grade Track** (**Enlisted / NCO**, **Warrant Officer**, or **Commissioned Officer**), each granting **`[Access: Restricted]`** + `[Access: Vocational/Licensed]` (plus `[Access: Academic]` for JAG/Medical):

| Grade Tier | Applicable Branches | Entry Gate | Rank & Authority Progression |
| :--- | :--- | :--- | :--- |
| **Enlisted / NCO** | All 6 Services | HS / GED (`FOR >= 9, FIT >= 10, HLT >= 10`; higher `ANA/DIS/FOC` for Tech/Nuke/Sub/EOD/SIGINT) | `E-3/E-4` Specialist → `E-5/E-6` NCO / Petty Officer → `E-7–E-9` Senior NCO / Chief |
| **Warrant Officer** | Army, Marines, Navy, Coast Guard *(USAF/USSF have no WO corps)* | $\ge 1$ prior Military term with $\ge 1$ success — **Exception:** Army `153A` Warrant Aviators allow direct **"High School to Flight School"** entry | `WO1/CWO2` Technical Specialist → `CW3/CWO3` Senior Tech → `CW4–CW5` Master Technical Advisor |
| **Commissioned Officer** | All 6 Services (`4` yr mandatory) | **4-Year Bachelor's Degree** + `Academic Unfrozen` + `DIS >= 11, PRE >= 10` *(Medical Corps requires **M.D.**; JAG requires **J.D.**)* | `O-1/O-2` Junior Officer / Platoon Lead → `O-3` Company / Flight Commander → `O-4/O-5` Field Grade Commander |

- **Separated Enlisted vs. Officer Specialties & Service Realities**:
  - **Enlisted Medical vs. Officer Medical Corps**: Enlisted **Medics / Hospital Corpsmen** (*Army `68W`, USAF `4N0`, USCG `HS`*, and *Navy `HM-8404` / `8427` SARC*) train *First Aid*, *Anatomy*, *Paramedicine/TCCC*, and *Nursing* (plus *Swimming* and *Rifle/CQB* for Green-Side Navy Corpsmen serving with the **Marines, MARSOC, and SEALs**). **The Marine Corps has no organic medical MOS or Medical Officers**—Marines draw their combat medics exclusively from Navy Hospital Corpsmen! Commissioned **Medical Corps (`61N/2100/44X`)** requires a prior **M.D.** degree and focuses on *Internal Medicine* and *Trauma Surgery*.
  - **Enlisted Aircrew/Maintainers vs. Pilots**: Enlisted Aviation personnel (`15T/15U`, `60xx`, `AD/AE/AW`, `AMT/AST`, `1A/2A`) train *Avionics*, *Engine/Airframe Mechanics*, *Electrical Systems*, and *UAS* (plus *Rescue/SCUBA Diving* for USCG `AST`), whereas Fixed-Wing/Rotary Piloting is reserved for **Commissioned Pilot Officers** and **Army `153A` Warrant Officer Aviators**.

| Service Branch | Rank/Job Classification & Available Specialties (`Term Length`) | Signature Branch Skills Taught |
| :--- | :--- | :--- |
| **Army** | *Enlisted `MOS` / `WO` / Officer `AOC`*: *Combat Arms* (`11B/11A`, `2/4 yr`), *Artillery* (`13B/13A`, `2/4 yr`), *Combat Eng* (`12B/12A`, `2/4 yr`), *Mechanics/Armorer* (`91B/91F`, `2/4 yr`), *SIGINT/Cyber* (`35N/35A`, `4 yr`), *HUMINT/CI/PsyOps* (`35M/37F`, `4 yr`), *Medical* (`68W` / `M.D. 61N`), *Aviation* (`15T` Maint / `153A/15A` Pilot, `4 yr`), *MP/CID* (`31B/31D`, `2/4 yr`), *EOD/CBRN* (`89D/74D`, `4 yr`), *Logistics* (`88M/92Y`, `2/4 yr`), *JAG/Paralegal* (`27D/27A`), ***SOF (`18X/18A` Rangers/SF)*** (`4 yr` + Gate) | *Long Guns*, *Tactical Carbine*, *Heavy Weapons*, *Indirect Fire*, *Automotive/Armorer*, *Rotary Aviation (`153A`)*, *TCCC*, *EOD/CBRN*, *HUMINT*, *Small-Unit Tactics*. |
| **Marines** | *4-Digit `MOS` (No organic Medics — served by Navy `HM`)*: *Combat Arms* (`0311/0302`, `2/4 yr`), *Artillery* (`0811/0802`, `2/4 yr`), *Combat Eng* (`1371/1302`, `2/4 yr`), *Mechanics/Armorer* (`3521/2111`, `2/4 yr`), *SIGINT* (`26xx`, `4 yr`), *HUMINT/CI* (`0211/0204`, `4 yr`), *Aviation* (`60xx` Maint / `75xx` Pilot, `4 yr`), *MP/CID* (`5811/5803`, `2/4 yr`), *EOD/CBRN* (`2336`, `4 yr`), *Logistics* (`04xx/35xx`, `2/4 yr`), *Legal/JAG* (`4421/4402`), ***MARSOC/Recon (`0321/0372`)*** (`4 yr` + Gate) | *Long Guns*, *Tactical Carbine*, *Full-Auto*, *Heavy Weapons*, *Motor Pool/Armorer*, *VTOL/Rotary Aviation*, *CQC*, *HUMINT*, *Small-Unit Tactics*. |
| **Navy** | *Enlisted `Ratings` / `CWO` / Officer `Designators`*: *Surface Line* (`BM/1110`, `2/4 yr`), *Submarine* (`STS/1120`, `4 yr`), *Nuclear Power* (`MMN`, `4 yr`), *Mechanics/Machinist* (`MM/EN`, `2/4 yr`), *SIGINT/Cyber* (`CTR/1810`, `4 yr`), *HUMINT/CI* (`1830`, `4 yr`), *Medical (`HM-8404/SARC` / `M.D. 2100`)*, *Aviation* (`AD/AW` / `1310`, `4 yr`), *MA/NCIS* (`2/4 yr`), *Navy Diver/EOD* (`ND/EOD`, `4 yr`), *Logistics* (`LS/3100`, `2/4 yr`), *JAG/LN*, ***SEAL/SWCC (`SO/SB/1130`)*** (`4 yr` + Gate) | *Shiphandling*, *Submarine & Sonar*, *Nuclear Reactor Eng.*, *SCUBA & Combat Diving*, *HM-8404 FMF Trauma & Carbine*, *Armorer/Machining*, *Fixed/Rotary Aviation*, *EW/SIGINT*. |
| **Coast Guard** | *Enlisted `Ratings` / `CWO` / Officer `OSC` (No Officer M.D.)*: *Maritime Enforcement & SAR* (`ME`, `2/4 yr`), *Surface Line / Cutter* (`BM`, `2/4 yr`), *Machinery Tech* (`MK`, `2/4 yr`), *Aviation* (`AST` Rescue Swimmer / `AMT` / `AVI` Helo Pilot, `4 yr`), *Intel/SIGINT* (`IS/INT`, `4 yr`), *Health Services* (`HS`, Enlisted `2/4 yr`), *Logistics* (`SK`, `2/4 yr`), *JAG* (Officer), ***MSRT*** (`4 yr` + Gate) | *Small Boat & Shiphandling*, *SCUBA & Rescue Diving (`AST`)*, *Machinery Maint.*, *Tactical Carbine*, *Law & Interrogation*, *SAR Helicopter Aviation*, *EW/SIGINT*. |
| **Air Force** | *`AFSC` (`5`-char Enlisted / `4`-char Officer, No Warrant)*: *Aviation* (`1A/2A` Aircrew/Maint / `11X/18X` Pilot, `4 yr`), *SIGINT/Cyber* (`1N/1B4/17X`, `4 yr`), *HUMINT/Intel* (`1N7/14N`, `4 yr`), *Aerospace Eng/Avionics* (`62E/21A`, `4 yr`), *Vehicles/Maint* (`2T3`, `2/4 yr`), *SecFo/OSI* (`3P0/31P`, `2/4 yr`), *Medical* (`4N0` / `M.D. 44X`), *EOD/CBRN* (`3E8`, `4 yr`), *Logistics* (`2G/21R`, `2/4 yr`), *JAG/5J0*, ***Special Warfare (`PJ/CCT/19Z`)*** (`4 yr` + Gate) | *Fixed-Wing & RPA Aviation*, *Avionics*, *Tactical Drone/UAS*, *EW/SIGINT*, *Cyber Intrusion*, *Air Base CQB*, *EOD*, *TCCC (`PJ/4N0`)*, *Strategic Intelligence*. |
| **Space Force** | *`SFSC` (`5`-char Enlisted / `4`-char Officer, No Warrant)*: *Orbital Ops* (`5S/13S`, `4 yr`), *SIGINT/Orbital EW/Cyber* (`5C/5I/17S`, `4 yr`), *Aerospace Eng* (`62E`, `4 yr`), *Spacecraft Flight & EVA* (`4 yr`), ***Orbital SOF*** (`4 yr` + Gate) | *Orbital & Satellite Ops*, *Astrophysics & Orbital Mechanics*, *Spacecraft Helm*, *Zero-G/EVA Ops*, *EW/SIGINT*, *Strategic Intelligence*. |

- **Branch Entry Tiers**:
  - *Standard Enlisted Specialties*: `FOR >= 9, FIT >= 10, HLT >= 10` (`2` or `4` yrs; Mechanics `DEX >= 10, ANA >= 9`; Enlisted Medical `INS >= 10, DIS >= 10`).
  - *Technical / Nuclear / Submarine / SIGINT / EOD / Orbital (`4` yr mandatory)*: `ANA >= 11, DIS >= 11, FOC >= 10, HLT >= 10` (*HUMINT*: `INS >= 11, DIS >= 10, ELO >= 10`).
  - *Pilot Officer & Army `153A` Warrant (`4` yr mandatory)*: `DEX >= 11, FOC >= 11, SIG >= 10, HLT >= 10`, *Trigonometry* $\ge 1$ *(Commissioned Pilots also require a 4-yr Bachelor's degree)*.
  - *Warrant Officer*: Prior Military term (`>= 1` success), except Army `153A` Aviation which allows direct **Street-to-Seat** entry.
  - *Commissioned Officer (`4` yr mandatory)*: **4-Year Bachelor's Degree**, `Academic Unfrozen`, `DIS >= 11, PRE >= 10` *(Medical Corps adds **M.D.**; JAG Corps adds **J.D.**)*.
  - ***Special Operations Qualification Gate (All 6 Services, `4` yr mandatory)***: Requires **`FOR >= 11, FIT >= 12, HLT >= 11, DIS >= 12, FOC >= 11`** **AND** at least **`1` prior Military service term with `>= 2` cumulative advancement successes** (unlocking *Precision Rifle*, *SERE*, *Demolitions/EOD*, *Lethal CQC*, plus *SCUBA/Combat Diving* for Navy/Coast Guard or *Zero-G/EVA* for Space Force).

#### 1.6.3 Cluster C: Security, Law Enforcement, Intelligence & Private Military (Unified Track)

Law Enforcement, Intelligence Services, Corporate SecOps, and Private Military Contractors fall under one unified **Security, Law Enforcement, Intelligence & PMC** category with `6` distinct operational specialties:

| Specialty | Term Length | Entry Prerequisites | `[Access]` Tags Granted | Core Skills Taught & Advanced |
| :--- | :---: | :--- | :--- | :--- |
| **Law Enforcement — Municipal Patrol, Detective & Local SWAT** | `2` or `4` yrs | `DIS >= 10, SIG >= 10, INS >= 10` | `Restricted`, `Vocational` | *Pistols*, *Long Guns*, *Grappling*, *Pursuit Driving*, *Interrogation*, *Surveillance*, *Forensics*, *Criminal/Civil Law*, *Bureaucracy*. |
| **Law Enforcement — Federal Special Agent (FBI / DAISE) & Tactical SWAT** | `4` yrs | **4-Yr Bachelor's Degree**, `Academic Unfrozen`, `FOR >= 10, FIT >= 10, DIS >= 11, SIG >= 11` | `Restricted`, `Vocational` | *Tactical Carbine*, *Full-Auto*, *Precision Rifle*, *Small-Unit Tactics*, *Tactical UAS*, *Forensics*, *Law*, *Interrogation*. |
| **Intelligence — Strategic Analyst, OSINT & Counter-Intel (CIA / NSA / DIA)** | `4` yrs | **4-Yr Bachelor's Degree**, `Academic Unfrozen`, `ANA >= 11, INS >= 11, DIS >= 11` | `Restricted`, `Vocational` | *Strategic Intelligence*, *EW/SIGINT*, *Archival/OSINT Research*, *Foreign Languages*, *Cybersecurity*, *Surveillance*, *Interrogation*. |
| **Intelligence — Clandestine Field Case Officer (CIA DO)** | `4` yrs | **4-Yr Bachelor's Degree**, `Academic Unfrozen`, `INS >= 11, DIS >= 11, ELO >= 10` | `Restricted`, **`Illicit`**, `Vocational` | *Surveillance & Counter-Surveillance*, *Disguise*, *Forgery & Identity Washing*, *Concealed Draw*, *Lockpicking*, *Foreign Languages*, *Streetwise*. |
| **Corporate SecOps & Executive Protection** | `2` or `4` yrs | `FOR >= 10, DIS >= 11, SIG >= 11` | `Restricted`, `Vocational` | *Pistols*, *Tactical Carbine*, *Grappling*, *Evasive Driving*, *Surveillance*, *TCCC*, *Small-Unit Tactics*, *Tactical UAS*. |
| **Private Military Contractor (PMC) / Mercenary** | `2` or `4` yrs | `FOR >= 10, FIT >= 10, HLT >= 10, DIS >= 10` | `Restricted`, `Vocational` | *Tactical Carbine*, *Full-Auto*, *Heavy Weapons*, *Small-Unit Tactics*, *Evasive Driving*, *TCCC*, *Tactical UAS*, *Foreign Languages*. |

#### 1.6.4 Cluster D: Corporate, Civic, Cyber, Trades, Rural & Underworld (`2` or `4`-Year Terms)

| Career / Institution Path | Term Length | Entry Prerequisites | `[Access]` Tags Granted | Core Skills Taught & Advanced |
| :--- | :---: | :--- | :--- | :--- |
| **Corporate Management, Quantitative Finance & Policy** | `2` or `4` yrs | HS Diploma/University, *Algebra* $\ge 2$, `ANA >= 11, ELO >= 10` | `Academic`, `Vocational` | *Statistics*, *Economics & Finance*, *Bureaucracy*, *Negotiation*, *Leadership*, *Rhetoric*, *Law*. |
| **Journalism, Media, PR & Performing Arts** | `2` or `4` yrs | *Writing* $\ge 2$ (or Portfolio), `CRE >= 10` or `ELO >= 10` | `Vocational` | *Writing*, *Persuasion*, *Charm*, *Deception*, *Photography/Media*, *Music/Acting*, *Archival Research*, *Rhetoric*. |
| **Grassroots Activism, Humanitarian NGO & Contemplative Ministry** | `2` or `4` yrs | *Empathy* $\ge 1$ or *Persuasion* $\ge 1$, `INS >= 10` or `CPS >= 12` | `Vocational` | *Empathy*, *Persuasion*, *First Aid*, *Streetwise*, *Negotiation*, *Foreign Languages*, *Psychology*, *Sociology*, *Philosophy/Ethics*. |
| **Cybersecurity, AI Red-Teaming & Underground Collective** | `2` or `4` yrs | *Programming* $\ge 1$ or *Digital Lit* $\ge 1$, `ANA >= 11, CRE >= 10` | `Vocational`, **`Illicit`** | *Programming*, *Algorithms*, *Network Intrusion*, *EW/SIGINT*, *Cryptography*, *ML/AI 2.0*, *Tactical UAS*, *Lockpicking*. |
| **Organized Crime / Cartel / Street Syndicate** | `2` or `4` yrs | Underworld / Street Gang or `PRE >= 9` or `INS >= 9` | **`Illicit`** | *Streetwise*, *Black-Market Smuggling*, *Pistols*, *Concealed Draw*, *Full-Auto*, *Knife Fighting*, *Lockpicking*, *Hotwiring*, *Armourer*. |
| **Blue-Collar Trades / Industrial Tech / Merchant Marine** | `2` or `4` yrs | *Arithmetic* $\ge 1$ | `Vocational` | *Automotive Mechanics*, *Metalworking*, *Electrical Power*, *Carpentry*, *Masonry*, *Shiphandling*, *Nuclear Power Plant Ops*, *Avionics*. |
| **Rural, Agrarian, Wilderness Guide & Frontier Ranger** | `2` or `4` yrs | *Foraging* $\ge 2$, *Agriculture* $\ge 1$, or *Animal Handling* $\ge 1$ (or `FIT >= 9, HLT >= 9`) | `Vocational` | *Hunting & Trapping*, *Agriculture*, *Ecology & Forestry*, *Animal Handling*, *Wilderness Survival*, *Herbalism*, *Veterinary*, *Long Guns*, *Land Nav*. |

### 1.6.5 Bidirectional Lifepath ↔ Socio-Economic Loop (`Funding`, `Patronage` & `Career Echelons`)

Career entry and progression dynamically interact with the character's evolving **Dual-Standing Profile** (`Wealth`, `InstStatus`, `StreetCred`, `DebtTier`) and `Heat`:
1. **Socio-Economic State Modifies Career Entry (`Socio-Economic -> Lifepath`)**:
   - **Tuition & Funding Mode (`CareerFundingMode`)**: Higher-cost university, graduate, medical, law, veterinary, or policy tracks require **`Wealth >= 5–7`** for **Self/Family Paid** entry (`0` new debt). Characters below the threshold fund entry via **GI Bill / Service** (prior Military across any of the 6 branches), **Merit Scholarship** (`C_study >= 13` or prior Honors), or **Student / Institutional Debt** (`+1` `DebtTier`).
   - **Patronage, Street Cred & Clearance Friction (`entry_tn_mod`)**: High **Institutional Status (`Inst >= 7`)** grants **`-2` $\text{TN}_{\text{edu}}$** in institutional tracks via mentorship/patronage, while low standing imposes **`+2` glass-ceiling friction**; high **Street Cred (`Cred >= 2`)** grants **`-2` $\text{TN}_{\text{edu}}$** in *Organized Crime* and grassroots tracks; active **`Heat >= 3`** imposes **`+3` security-clearance vetting friction** on restricted gov/military/defense tracks.
   - **Three Role Echelons (`CareerEchelonTier`)**: Entering a track resolves—or allows player/GM override across—three seniority tiers (`EntryRank` `+0` Formal SP, `MidSpecialist` `+10` Formal SP, `SeniorLeadership` `+20` Formal SP per 4-yr term, halved for 2-yr terms), each carrying a specialty-specific role title (e.g., *M.D. Student -> Surgical Resident -> Attending Physician*, or *SEAL Operator -> SEAL Chief -> Troop Commander*).
2. **Term Completion Reshapes Socio-Economic Standing (`Lifepath -> Socio-Economic`)**:
   - Each term moves **`Wealth`** toward the specialty's target bracket (shifted by term successes vs. stagnation), converges **`InstStatus`**, accumulates **`StreetCred`** in military/subcultural/illicit tracks, pays down `1` Debt Tier if affluent surpluses (`Wealth >= 7`) remain, and mints an **Earned Contact** (plus hobby & life-event contacts).

---

### 1.7 Per-Term Skill Point (`SP`) Budgets & The 5-Factor Skill Cost Formula

Rather than treating every skill rank as a flat 1-for-1 point purchase—which would make learning to fly a helicopter (`Difficulty 5`) cost the same as learning to swim (`Difficulty 1`)—Stage 5 Career Terms and Post-School Advancement use a **Multi-Factor Skill Point (`SP`) Cost & Budget System**:

1. **Per-Term Skill Point (`SP`) Budgets (`2`-Year & `4`-Year Scaling)**:
   - **Youth / Young-Adult Experience Pool**: Every character begins Stage 5 with **`50 Experience SP`** representing **Adolescent Hobbies, Clubs & Subcultures**, street practice, and formative youth experience (see [Lifepath Hobbies, Life Events & Factions](lifepath_events_hobbies_and_factions.md)).
   - **Per `4`-Year Adult Career Term** (`+2` single-skill rank cap):
     - **Formal Training SP (`FOC + INS` Pool)**: **`160 Formal SP`** base + **`+25 Formal SP` per Term Advancement Roll success** (`0` successes = **`160`**, `1` success = **`185`**, `2` successes / Honors = **`210 Formal SP`**, plus Echelon `+0/+10/+20`).
     - **Practical Experience SP (`INS` Pool)**: **`+60 Experience SP`** per 4-year term.
   - **Per `2`-Year Adult Career Term** (`+1` single-skill rank cap):
     - **Formal Training SP (`FOC + INS` Pool)**: **`80 Formal SP`** base + **`+15 Formal SP` per Term Advancement Roll success** (`0` successes = **`80`**, `1` success = **`95`**, `2` successes / Honors = **`110 Formal SP`**, plus Echelon `+0/+5/+10`).
     - **Practical Experience SP (`INS` Pool)**: **`+30 Experience SP`** per 2-year term.
2. **The 5-Factor Skill Step Cost Formula ($\text{SP}(s, N)$)**:
   Advancing a skill $s$ by `1` level from $N - 1 \to N$ costs:
   $$\text{SP}(s, N) = \max\!\Big(3,\; \text{round}\big(\text{Base}(N) \times M_{\text{diff}}(s) \times M_{\text{ctrl}}(C_{\text{eff}}) \times M_{\text{apt}}(A) \times M_{\text{train}}(\text{mode}, \text{FOC}, \text{INS})\big)\Big)$$
   - **Factor 1 — Convex Target Level Scaling ($\text{Base}(N) = N^2 + N + 4$)**:
     - Advancing to $N = 1$ costs **`6 SP`** base; $N = 1 \to 2$ costs **`10 SP`** (cumulative `16 SP`); $N = 2 \to 3$ costs **`16 SP`** (cumulative `32 SP`); $N = 3 \to 4$ costs **`24 SP`** (cumulative `56 SP`); $N = 4 \to 5$ costs **`34 SP`** (cumulative `90 SP`).
   - **Factor 2 — Inherent Skill Difficulty Rating ($D \in \{1, 2, 3, 4, 5\}$)**:
     - **`Difficulty 1 (Basic)`**: `0.80x` (`TAL`) / `1.00x` (`PHY`/`KNO`, e.g., *Swimming & Diving*, *Climbing*, *Basic Cooking*).
     - **`Difficulty 2 (Standard)`**: `1.25x` (e.g., *Pistols & Handguns*, *Long Guns*, *Driving*, *Algebra & Geometry*).
     - **`Difficulty 3 (Complex)`**: `1.60x` (e.g., *Fully Automatic Weapons*, *Calculus & Linear Algebra*, *Paramedic Trauma Care*).
     - **`Difficulty 4 (Advanced)`**: `2.00x` (e.g., *Piloting (Fixed-Wing Aircraft)*, *Precision Marksmanship & Sniping*, *Demolitions & EOD*).
     - **`Difficulty 5 (Extreme)`**: `2.50x` (e.g., *Piloting (Rotary-Wing / Helicopter & VTOL)*, *Trauma, Orthopedic & General Surgery*, *Machine Learning & AI Engineering*).
   - **Factor 3 — Controlling Characteristic Modifier ($C_{\text{eff}} \in [1, 20]$)**:
     $$M_{\text{ctrl}}(C_{\text{eff}}) = \text{clamp}\big(1.0 - 0.04 \times (C_{\text{eff}} - 10),\; 0.65,\; 1.40\big)$$
     Each point of effective Controlling Characteristic above `10` reduces SP cost by **`-4%`** (and below `10` increases cost by **`+4%`**).
   - **Factor 4 — Governing Domain Aptitude ($A \in [-2, +3]$)**:
     $$M_{\text{apt}}(A) = \begin{cases} 1.0 - 0.15 A & A \ge 0 \\ 1.0 + 0.20 |A| & A < 0 \end{cases}$$
     (`+1 -> 0.85x`, `+2 -> 0.70x`, `+3 -> 0.55x`; `-1 -> 1.20x`, `-2 -> 1.40x`).
   - **Factor 5 — Training Mode (`FormalTraining` via `FOC + INS` vs. `Experience` via `INS`)**:
     - **Formal Training (`Career Pool`)**: Institutional instruction, simulators, and structured syllabi grant a **`0.85x`** base efficiency, modified by **`-3%` per point of Focus (`FOC`) above `10`** and **`-3%` per point of Insight (`INS`) above `10`**:
       $$M_{\text{train, formal}} = \text{clamp}\Big(0.85 \times \big(1.0 - 0.03(\text{FOC} - 10) - 0.03(\text{INS} - 10)\big),\; 0.45,\; 1.35\Big)$$
     - **Experience / Self-Study (`Elective / Street Pool`)**: Learning by trial-and-error without formal instruction uses a base of **`1.00x`** for physical/talent skills (`TAL`, `PHY`) and **`1.25x`** for theoretical/hybrid skills (`KNO`, `PHY/KNO`), modified by **`-2%` per point of Insight (`INS`) above `10`**:
       $$M_{\text{train, exp}} = \text{clamp}\Big(B_{\text{type}} \times \big(1.0 - 0.02(\text{INS} - 10)\big),\; 0.65,\; 1.60\Big)$$
3. **Worked Benchmark — *Swimming & Diving* (`Diff 1`) vs. *Piloting (Rotary-Wing / Helicopter & VTOL)* (`Diff 5`)**:
   - **Human Baseline (`all C = 10, APT = 0, FOC = 10, INS = 10`)**:
     - *Swimming & Diving* (`Difficulty 1`, `PHY`, `FIT/KIN`): **`5 SP`** (`N=1`), **`9 SP`** (`N=2`), **`14 SP`** (`N=3`) via Formal Training (**`28 SP`** cumulative for `N = 3`), or **`6 / 10 / 16 SP`** (**`32 SP`** cumulative) via Experience.
     - *Piloting (Rotary-Wing / Helicopter & VTOL)* (`Difficulty 5`, `PHY/KNO`, `KIN/DEX`): **`13 SP`** (`N=1`), **`21 SP`** (`N=2`), **`34 SP`** (`N=3`) via Formal Flight School (**`68 SP`** cumulative for `N = 3`, plus parent prerequisites), or **`19 / 31 / 50 SP`** (**`100 SP`** cumulative) via unassisted Experience.
   - **Gifted Army Aviator (`KIN = 15, DEX = 14 -> C_eff = 15`, `APT-KIN = +2`, `FOC = 14, INS = 13`)**:
     - $M_{\text{ctrl}}(15) = 0.80$, $M_{\text{apt}}(+2) = 0.70$, $M_{\text{train, formal}} = 0.85 \times 0.79 = 0.6715$.
     - *Helicopter Piloting* step costs drop to **`6 SP`** (`N=1`), **`9 SP`** (`N=2`), **`15 SP`** (`N=3`) (**`30 SP`** total for `N = 3`)!

---

> [!TIP]
> **Hobbies, Formative Life Events, 6-Faction Templates & Complete Walkthroughs**:
> Life is more than school and a résumé. For **Personal Hobbies & Subcultures** (`12` archetypes funded by `Experience SP`), the **`2d20` Formative Life Events Table** (injury, family bereavement, romance, AI layoff shock, whistleblower crossroads), **6-Faction Psyche & NPC Templates** (*Satyang, Big Tech, Humanitas Prima, DAISE, Rogue AI, Plutonomy*), and the complete worked walkthroughs of **Mateo Vance**, **Dr. Priya Nair**, **Amara Okafor**, and **Linnea Cho**, proceed to [Lifepath Hobbies, Formative Life Events & Factions](lifepath_events_hobbies_and_factions.md).

---

## 2. Campaign Economy, Upkeep (`SQM 1–10`), `[Access]` Procurement & `Heat`

![The Liability Sink — SQM 3 professionals surviving on automated sign-off quotas and overdue bills](../../assets/10_liability_sink_sqm3.webp#half)

Rather than forcing players to track every cup of coffee while ignoring how a street operative acquires a military-grade anti-materiel rifle, Satya uses a two-tier economic model anchored by the character's post-Lifepath **Socioeconomic / Material Tier (`SQM 1–10`)**:

> **See this in play**: [Guide 01 — Living in 2035: `SQM` Upkeep, `[Access]` Procurement & `Heat`](../../ttrpg-examples/01-lifepath-session-zero.md#4-living-in-2035-sqm-upkeep-access-procurement--heat).

### 3.1 Dual-Standing Socioeconomic Profile (`Wealth / SQM 1–10`, `InstStatus 1–10`, `StreetCred 0–5` & `Debt`)

Post-Lifepath standing splits material resources from social legitimacy along two independent status axes plus carrying debt:
- **Liquid Wealth / Lifestyle Tier (`SQM 1–10`)**: Baseline purchasing power. **Heavy (`2`)** or **Predatory (`3`)** debt imposes a **`-1` Wealth Drag** on discretionary spending: $\text{Effective Wealth} = \max(1, \text{Wealth} - \text{Drag})$.
- **Institutional Status (`InstStatus 1–10`, default `5`)**: Formal credentialed weight (credentials, creditworthiness, clearances, boardroom deference).
- **Street & Subculture Cred (`StreetCred 0–5`, default `0`)**: Informal underworld/activist reputation (respect on the street, union picket lines, or underground relays).

| `SQM` Tier | Socioeconomic Bracket | Monthly Liquid Baseline (`2032 Credits / USD`) | Routine Purchases (No Roll) | Lifestyle & Safe-House Quality |
| :---: | :--- | :---: | :--- | :--- |
| **`1–2`** | **Destitute / Unhoused / Off-Grid Squat** | `< $500 / mo` | Street food, transit token | Exposed to street hazards; starts days at `+1` $\Delta_{\text{int}}$ unless shelter found. |
| **`3–4`** | **Working Class / Hustler** | `$2,000 – $4,000 / mo` | Basic tools, civilian clothes, burner phone | Cramped apartment, shared garage, older economy vehicle. |
| **`5–6`** | **Middle Class / Salaried Professional** | `$6,000 – $12,000 / mo` | Commercial electronics, legal firearms, clinic visits | Secure apartment, reliable sedan/SUV, clean credit identity. |
| **`7–8`** | **Affluent / Corporate Executive / Syndicate Boss** | `$25,000 – $100,000 / mo` | High-end cyberdecks, private charters, bribes | Gated penthouse, biometric security, private retainers/lawyers. |
| **`9–10`** | **Ultra-High Net Worth / Sovereign Oligarch** | `$500,000+ / mo` | Private security teams, orbital berths, shell corps | Compound, private VTOL/yacht, diplomatic/corporate immunity channels. |

### 3.2 Black-Market Procurement (`[Access]` Gates) & Law Enforcement `Heat`

![Black-Market Access & Heat — Cautious broker sliding an unmarked parcel across a storage lockup table as an unmarked sedan rolls past the outer chain-link fence](../../assets/125_blackmarket_access_and_heat_style_c.webp#half)

1. **Legality & `[Access]` Procurement Gates**:
   - Money alone cannot buy restricted military ordnance, zero-day exploits, or Schedule-I combat stims at a retail store. Restricted items have an **`[Access]` Gate** (`Class I: Licensed`, `Class II: Illicit / Street`, `Class III: Syndicate / Paramilitary`, `Class IV: State Secret / Black-Ops`).
   - To locate and purchase a restricted item, the buyer must pass a **Black Market Logistics, Smuggling & Fencing (`SAV/ELO`)**, **Streetwise & Gang Protocol (`SAV/BEA`)**, or **Etiquette & Corporate Protocol (`PRE/MEM`)** cascade check with $\Delta_{\text{ext}}$ set by the item's `[Access]` class.
2. **Operational `Heat` & Digital Footprint (`0–10` Scale)**:
   - Leaving shell casings, biometric DNA, unlooped CCTV footage, loud unsuppressed gunfights, or dead law-enforcement officers generates **Operational `Heat`** in that jurisdiction:
     - **`Heat 1–2` (*Local Beat Inquiry*)**: Routine patrol awareness; basic disguise or alternate ID bypasses scrutiny.
     - **`Heat 3–5` (*Detective Task Force & APB*)**: Facial recognition alerts on public transit/cameras (`+4` $\Delta_{\text{ext}}$ to travel openly); known safe-houses surveilled.
     - **`Heat 6–8` (*Federal / Corporate Strike Team*)**: Active manhunt, frozen bank accounts (`SQM` temporarily locked to cash-in-hand), tactical SWAT/SecOps response within minutes of a spotted signature.
     - **`Heat 9–10` (*Burned / Most Wanted*)**: Shoot-on-sight or high-priority rendition; requires burning identity (*Forgery, Counterfeiting & Identity Washing* `DEX/CRE`) and relocating out of theater.

---

### 3.3 Contacts, Networks & Favors

Street brokers, corrupt clerks, clinic physicians, and intelligence handlers are tracked using three compact integers (`ContactProfile` in `economy_gear.rs`):

- **Reach / Access Tier (`1–4`)**: `1` (Street / Local Precinct), `2` (Municipal / Licensed Guild), `3` (Regional Syndicate / Federal / Military), `4` (National Boardroom / Sovereign Black-Ops). Calling a contact whose Reach falls short of `required_reach_tier` adds **`+4` $\Delta_{\text{ext}}$ per tier gap**.
- **Reliability / Trust (`1–5`)**: `1` (Strictly Transactional, `+2` $\Delta_{\text{ext}}$), `2` (Neutral Associate, `+0`), `3` (Dependable Ally, `-2`), `4` (Trusted Confidant, `-4`), `5` (Ride-or-Die, `-6`). Formula: `-(Trust - 2) * 2`.
- **Exposure / Burn Risk (`0–5`)**: Current heat resting directly on the contact (`+1` $\Delta_{\text{ext}}$ per point of exposure).

Calling in a favor uses **Black Market Logistics (`SAV/ELO`)**, **Streetwise (`SAV/BEA`)**, or **Persuasion / Etiquette (`ELO/PRE`)** via `evaluate_contact_favor_request` against hidden GM resistance:

$$\Delta_{\text{ext, favor}} = \text{Favor Base} - 2(\text{Trust} - 2) + \text{Exposure} + \max(0, \text{Heat} - 2) + 4 \cdot \max(0, \text{ReqReach} - \text{Reach})$$

| Favor Scope (`FavorSeverityTier`) | Base $\Delta_{\text{ext}}$ | Outcome by Contested `2d20` Result |
| :--- | :---: | :--- |
| **`Minor`** *(Tip-off, safe intro, `[Access I]` lookup)* | **`+0`** | **`ExtraordinarySuccess`**: Delivered early at **`0.75x` fee**, `0` exposure.<br/>**`CleanSuccess`**: Granted cleanly at `1.0x` fee (`+1` exposure on `Major` only). |
| **`Moderate`** *(Forged transit papers, `[Access II–III]` fencing, temp harbor)* | **`+4`** | **`GrazingTie` / `LuckyBreak` / `FloorBreach`**: Granted at **`1.5x` fee OR an open reciprocal favor owed** (`+1` exposure). |
| **`Major`** *(Scrubbing active warrants, Class IV exploit, hot exfil)* | **`+8`** | **`CleanFailure`**: Refused politely (`+1` exposure). **`BotchFailure`**: Surveillance flagged call—**contact burned** (`+3` exposure, **`+2` Personal `Heat`**)! |

---

### 3.4 Layered Cover Identities & Paper Trails

Living underground with `Operational Heat >= 3` requires compartmented aliases (`CoverIdentityTier`, `COVER_IDENTITY_CATALOG` in `economy_gear.rs`). Higher tiers absorb more scrutiny (**$\text{PR}_{\text{id}}$**) and let an operative shed Heat when cleanly abandoned (`evaluate_cover_identity_burn`):

| Cover Tier (`CoverIdentityTier`) | Cost (`USD`) | `[Access]` & Forgery $N_{\text{min}}$ | Scrutiny Resistance ($\text{PR}_{\text{id}}$) | Biometric Linked? | Flag / Burn Cover Heat | Clean Burn Heat Shed |
| :--- | :---: | :--- | :---: | :---: | :---: | :---: |
| **Tier 1: Paper-Only Burnable ID** | `$600` | `Class I` · *Forgery* `N >= 1` | **`+2`** (`-2` $\Delta_{\text{ext}}$) | No (`+6` on bio-scan) | `Flag >= 4` / `Burn >= 6` | **`-2 Heat`** |
| **Tier 2: Database-Seeded Alias** | `$3,500` | `Class II` · *Forgery* `N >= 2` | **`+4`** (`-4` $\Delta_{\text{ext}}$) | No (`+6` on bio-scan) | `Flag >= 6` / `Burn >= 9` | **`-4 Heat`** |
| **Tier 3: Deep Biometric / Credit Legend** | `$18,000` | `Class III` · *Forgery* `N >= 3` | **`+6`** (`-6` $\Delta_{\text{ext}}$) | **Yes** | `Flag >= 6` / `Burn >= 9` | **`-4 Heat`** |
| **Tier 4: State / Syndicate Ghost Cover** | `$85,000` | `Class IV` · *Forgery* `N >= 4` | **`+8`** (`-8` $\Delta_{\text{ext}}$) | **Yes** | `Flag >= 7` / `Burn >= 10` | **`-6 Heat`** |

- **Checkpoint Scrutiny Levels (`evaluate_cover_identity_scrutiny`)**:
  - `CasualVisualCheck` (`+0` base): Bouncer, hotel desk, routine glance.
  - `DatabaseOrBorderTerminal` (`+4` base): Police stop, commercial flight check-in, bank teller.
  - `BiometricAuditOrFederalCrossCheck` (`+8` base): Airport iris/gait scanner or corporate zero-trust gate (**adds `+6` penalty** to Tier 1/2 non-biometric aliases).
  - Using an already-flagged cover adds **`+4` $\Delta_{\text{ext}}$**; a burned cover automatically fails any terminal scan short of `ExtraordinarySuccess`. Proactively ditching a cover *before* biometric cross-linking sheds its full `Clean Burn` reduction from personal `Heat` (halved if biometrics already cross-linked).

---

### 3.5 Safehouses, Bolt-Holes & Compromise Checks

![Hardened Faraday Safehouse — Basement bolt-hole lined with fine copper Faraday mesh behind pegboard shelves, folding cot, corkboard city map, and packed go-bags](../../assets/126_faraday_safehouse_bolthole_style_b.webp#half)

Every clandestine crew needs physical refuge off primary tax/lease registries (`SafehouseTier`, `SAFEHOUSE_CATALOG` in `economy_gear.rs`):

| Safehouse Tier (`SafehouseTier`) | Upkeep (`SQM` / Monthly) | Physical Lock Breach ($\Delta_{\text{ext}}$) | Faraday RF Shield? | Workshop / Medical Mod ($\Delta_{\text{tool}}$) | Compromise Resistance |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **Off-Grid Squat / Cash Motel** | `SQM 1` · `$450 / mo` | `+0` | No | `+0` / `+0` | `+0` |
| **Subleased Shell Apartment** | `SQM 4` · `$2,400 / mo` | `+4` | No | `+0` / `-2` | **`-2`** $\Delta_{\text{ext}}$ |
| **Hardened Faraday Workshop** | `SQM 6` · `$8,500 / mo` | `+6` | **Yes** *(Blocks RF pings)* | **`-2` / `-2`** | **`-4`** $\Delta_{\text{ext}}$ |
| **Sovereign / Corporate Redoubt** | `SQM 8` · `$35,000 / mo` | `+8` | **Yes** *(Blocks RF pings)* | **`-4` / `-4`** | **`-6`** $\Delta_{\text{ext}}$ |

- **Returning Hot Compromise Check (`evaluate_safehouse_compromise_check`)**: Whenever an operative returns to a safehouse carrying **`Heat >= 4`** (`+2` per point above `Heat 3`), while **actively tailed (`+4`)**, or with unshielded electronics (`+4` unless the safehouse is **Faraday RF-shielded**), roll **Counter-Surveillance** or **Stealth**:
  - `CleanSuccess` / `ExtraordinarySuccess`: Location remains cold (`SecureUndetected`).
  - `GrazingTie` / `LuckyBreak` / `FloorBreach`: Hostile spotters narrowed the city block (`Watched`, `15 min` lead; prepare to relocate).
  - `CleanFailure`: Drones/van logged ingress—`5 minutes` to evacuate via bolt-hole (`must_abandon = true`).
  - `BotchFailure`: **`CompromisedRaidImminent`**—strike team inbound in **`2 minutes`**!
