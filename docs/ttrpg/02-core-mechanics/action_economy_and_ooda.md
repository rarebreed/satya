# Action Economy, OODA Loops, The Count-Up Tick Clock & Multi-Sensory Perception

> **Rust Engine Implementation**: [`crates/satya-engine-core/src/action_economy.rs`](../../../crates/satya-engine-core/src/action_economy.rs) (`ActionTimeScale`, `OodaPhase`, `ClockActorEntry`, `compute_action_time_factor`, `compute_effective_tick_cost`, `evaluate_full_ooda_cycle`, `evaluate_ooda_interrupt_pivot`, `resolve_clock_tie_break`) and [`crates/satya-engine-core/src/action_catalog_stealth.rs`](../../../crates/satya-engine-core/src/action_catalog_stealth.rs) (`ActionClockCategory`, `BaseActionSpec`, `SensoryChannel`, `ConcealmentTier`, `NoiseSignatureTier`, `CANONICAL_BASE_ACTIONS`, `evaluate_stealth_detection`).  
> **Guided Play Example**: See [Guide 03: The `0.25s` Count-Up Clock, `OODA` & Multi-Sensory Stealth](../../ttrpg-examples/03-ooda-clock-and-stealth.md).

This chapter defines the canonical **Action Economy, Temporal Resolution, and Multi-Sensory Perception System** for **Satya**. Unlike traditional tabletop systems that slice time into rigid, alternating 6-second turns where every participant receives an identical bundle of "1 Standard Action + 1 Move Action + 1 Bonus Action," Satya resolves time on a continuous **Count-Up Tick Clock**.

Every physical, mental, perceptual, and communicative act consumes a concrete number of **Ticks (`TC`)**. Crucially, Satya does **not** treat action speed as purely physical muscle twitch or visual nerve latency: in John Boyd's **OODA Loop (`Observe` $\to$ `Orient` $\to$ `Decide` $\to$ `Act`)**, the bottleneck in real-world engagements is just as often **cognitive processing and decision synthesis ("Quick Thinking")** as it is physical movement. Every action on the clock is therefore governed by both **Cognitive Decision Speed (`D_cog`: `ANA`, `CRE`, `FOC`)** and **Biomechanical Execution Speed (`SPD`, `DEX`, `KIN`, `FOR`, and Tactical `Tempo` $T$)**, scaled by the character's current **Health, Fatigue, and Encumbrance State (`action_time_factor`)** (for a complete reference of all mathematical variables and subscripts, see the **[Mathematical Notation, Variables & Formula Glossary](../01-foundation/mathematical_notation_glossary.md)**).

---

## 1. Temporal Calibration: Ticks, Seconds & Minutes

To bridge micro-level tactical exchanges (gunfights, blade duels, vehicular evasions) and macro-level scene tracking (hemorrhaging, breath-holding, lockpicking, security response timers), Satya anchors the **Tick** to human neuromuscular and visual reaction latency (**`250 milliseconds`**):

| Time Unit | Tick Equivalent | Real-World / Narrative Benchmark |
| :--- | :---: | :--- |
| **`1 Tick`** | **`1 Tick`** | **`0.25 Seconds` (`250 ms`)** — Human visual OODA reaction latency; dropping a held object; a single syllable or trigger break. |
| **`1 Second`** | **`4 Ticks`** | **`1.00 Second`** — A fast snap-jab, a 1-step sidestep, or `7.5 meters` of sprinting at average human `SPD 10`. |
| **`1 Tactical Window`** | **`20 Ticks`** | **`5.00 Seconds`** — One standard HUD cycle on the Satya Combat Tracker (`Round` marker advances every `20 Ticks`); typically encompasses `2–3` brisk exchanges. |
| **`1 Minute`** | **`240 Ticks`** | **`60.0 Seconds` (`12` Tactical Windows)** — Standard interval for **Venous Hemorrhage** ticks, **Asphyxiation / Breath-Holding** checks, and short technical tasks. |
| **`15 Minutes`** | **`3,600 Ticks`** | **Scene / Post-Combat Recovery Window** — Short rest interval for catching breath (`-1` `fatigue_level`), applying field dressings, or conducting a room search. |
| **`1 Hour`** | **`14,400 Ticks`** | **Overland / Investigation Interval** — Standard interval for overland march distance, surgical procedures, and environmental exposure (`Temperature` / `Hydration`). |

```mermaid
flowchart LR
    T1["<b>1 Tick = 0.25s</b><br/>(250 ms OODA Latency)"] -->|"× 4"| S1["<b>4 Ticks = 1 Second</b><br/>Fast Jab / Snap Shot (4–7 Ticks)"]
    S1 -->|"× 5"| W1["<b>20 Ticks = 5 Seconds</b><br/>1 Tactical HUD Window<br/>Standard Actions (8–12 Ticks)"]
    W1 -->|"× 12"| M1["<b>240 Ticks = 1 Minute</b><br/>Sustained Tasks, Bleed &<br/>Breath-Holding Intervals"]
```

---

## 2. The Full OODA Loop: "Quick Thinking" (`TC_decide`) vs. Physical Execution (`TC_act`)

![OODA Quarter-Second Read — Plainclothes operative spotting an armed silhouette in a brushed-steel column reflection while already shifting toward the stairwell exit bar](../../assets/116_ooda_quarter_second_read_style_c.webp#half)

In traditional RPGs, a character with high physical `Speed` or `Dexterity` acts faster at *everything*, even when the situation requires complex tactical judgment or rapid improvisation. In **Satya**, every action on the timeline passes through **two distinct latency phases** mapped across the character's 25 Characteristics (see [Character Characteristics & Aptitudes](../03-character/characteristics_and_aptitudes.md)):

> **See this in play**: [Guide 03 — Entering the Clock & Two-Component Time Costs (`D_cog`)](../../ttrpg-examples/03-ooda-clock-and-stealth.md#3-entering-the-clock-4-pillar-ooda--quick-thinking-d_cog).

```mermaid
flowchart LR
    subgraph Cog["1. Cognitive Phase: 'Quick Thinking' (TC_decide)"]
        Obs["<b>Observe</b><br/>ITU · SIG · HEA · TAC<br/>Sensory Intake & Threat Detection"]
        Ori["<b>Orient</b><br/>INS · MEM<br/>Pattern Recognition & Context"]
        Dec["<b>Decide (D_cog)</b><br/>max(ANA, CRE) · FOC<br/>Tactical Calculation or Snap Improvisation"]
        Obs --> Ori --> Dec
    end

    subgraph Bio["2. Biomechanical Phase: Physical Execution (TC_act)"]
        Act["<b>Act</b><br/>SPD · DEX · KIN · FOR<br/>Neuromuscular Firing & Motor Execution"]
    end

    Dec -->|"Motor Command"| Act
    Ori -.->|"Implicit Guidance & Control<br/>(Drilled Skill N ≥ 4 Shortcut)"| Act
```

### 2.1 Mapping OODA Phases to Satya Characteristics

1. **Cognitive Phase (`Observe` $\to$ `Orient` $\to$ `Decide`) — "Quick Thinking" ($\text{TC}_{\text{decide}}$)**:
   - **Observe (`ITU`, `SIG`, `HEA`, `TAC`)**: Raw sensory intake and pre-conscious threat detection (`ITU` serves as the canonical **Observe** pillar in `OODA`).
   - **Orient (`INS`, `MEM` + Domain Skill + `CUF` & Morale)**: Situational synthesis—reading an opponent's body language, intent, or feint (`INS` serves as the canonical **Orient** pillar in `OODA`), recalling doctrine (`MEM`), and applying **Domain Skill Pattern Recognition (`+floor(N/2)` up to `+3`)** from relevant tactical, martial, or technical skills. During an unoriented lethal or catastrophic crisis, effective Orient edge is **gated by [Crisis Composure / Coolness Under Fire (`CUF`)](../04-psyche-and-social/psyche_morale_and_social_combat.md#35-crisis-composure--coolness-under-fire-cuf)** (`N_cuf = 0..1`) and degraded by **Wavering / Rage / Broken / Panic** morale states.
   - **Decide ($D_{\text{cog}}$: `ANA`, `CRE`, `FOC`)**:
     - **`ANA` (Analysis)**: Rapid tactical geometry, calculating risk/reward, and selecting the optimal target, angle, or counter-move.
     - **`CRE` (Creativity)**: Snap improvisation when a plan breaks down—spotting an unorthodox environmental interaction or lateral solution on the fly.
     - **`FOC` (Focus)**: Attentional concentration and filtering out battlefield chaos to lock onto a course of action ($D_{\text{cog}} = \lfloor(\max(\text{ANA}, \text{CRE}) + \text{FOC}) / 2\rfloor$ serves as the canonical **Decide** pillar in `OODA`).
2. **Biomechanical Phase (`Act`) — Physical Execution ($\text{TC}_{\text{act}}$)**:
   - **Act (`SPD`, `DEX`, `KIN`, `FOR`)**: Neuromuscular twitch speed (`SPD` serves as the canonical **Act** pillar in `OODA`), fine manual coordination (`DEX`), whole-body agility (`KIN`), and overcoming weapon or body inertia (`FOR`).

### 2.2 The Cognitive Decision Score ($D_{\text{cog}}$ — "Quick Thinking")

Parallel to a character's physical **Speed (`SPD`)** and **Motor Tempo ($T$)**, Satya defines a character's **Cognitive Decision Score ($D_{\text{cog}}$)** as the **Decide** pillar of the OODA loop (without double-counting `INS`, which already governs the **Orient** pillar):

$$\text{Cognitive Decision Score } (D_{\text{cog}}) = \left\lfloor \frac{\max(\text{ANA}, \text{CRE}) + \text{FOC}}{2} \right\rfloor$$

- **Why $\max(\text{ANA}, \text{CRE}) + \text{FOC}$ Governs the `Decide` (`D`) Pillar**:
  - It pairs attentional concentration (`FOC`) with two distinct archetypes of real-world "quick thinkers":
    1. **The Cold Tactical Calculator (`ANA`)**: The chessmaster, engineer, or fire-team leader who instantly computes geometry, ballistics, and odds.
    2. **The Instinctive Improviser (`CRE`)**: The street-smart operative or unorthodox brawler who invents a lateral play on the spot when conventional doctrine fails.
- **How `D_cog` Shaves Decision Ticks ($\Delta\text{TC}_{\text{decide}}$)**:
  $$\Delta\text{TC}_{\text{decide}} = -\left\lfloor \frac{D_{\text{cog}} - 10}{2} \right\rfloor$$
  - For every **+2 points of $D_{\text{cog}}$ above `10`**, a character shaves **`-1 Tick` (`0.25s`)** off the cognitive decision component ($\text{TC}_{\text{decide}}$) of any non-reflexive or complex tactical action (down to a minimum floor of `1 Tick`, or `0 Ticks` for drilled reflexes).
  - Conversely, a slow or rattled thinker ($D_{\text{cog}} < 10$) suffers **`+1 Tick` per 2 points below `10`** on complex/novel decisions as they hesitate to process changing conditions.

### 2.3 Two-Component Action Cost Formula ($\text{Base TC} = \text{TC}_{\text{decide}} + \text{TC}_{\text{act}}$)

Instead of treating an action's Base Time Cost (`Base TC`) as a single monolithic physical block, Satya splits `Base TC` into **Decision Ticks ($\text{TC}_{\text{decide}}$)** and **Execution Ticks ($\text{TC}_{\text{act}}$)**:

$$\text{Base TC} = \text{TC}_{\text{decide}} + \text{TC}_{\text{act}}$$

$$\text{Effective TC} = \max\!\Big(2,\; \text{round}\big(\text{Base TC} \times \text{action\_time\_factor}\big) - (T - B) + \Delta\text{TC}_{\text{decide}}\Big)$$
*(where $\Delta\text{TC}_{\text{decide}} = 0$ for standard drilled reflex exchanges and $\Delta\text{TC}_{\text{decide}} = -\lfloor(D_{\text{cog}} - 10)/2\rfloor$ for complex, tactical, or improvised actions; or `min floor 1` for purely mental/perceptual micro-actions).*

1. **Drilled / Reflexive Actions (Low $\text{TC}_{\text{decide}} = 1\text{–}2\text{ Ticks}$, High $\text{TC}_{\text{act}}$)**:
   - A practiced boxing jab, parry, or speed-reload uses Boyd's *"Implicit Guidance & Control"* pathway (`Orient` $\to$ `Act`), bypassing slow conscious deliberation ($\Delta\text{TC}_{\text{decide}} = 0$).
   - **Skill Level ($N$) Reflex Compression & `CUF` Stress Gate**: Higher skill proficiency ($N$) converts conscious `Decide` ticks into conditioned muscle memory, reducing $\text{TC}_{\text{decide}}$ by **`-1 Tick` at $N \ge 4$** and **`-2 Ticks` at $N \ge 6$** (to a floor of `0–1 Tick`). However, during a sudden **unoriented crisis** (ambush, surprise gunfire, unexpected street knife), an unblooded combatant (`CUF 0`) or drill-only trainee (`CUF 1`) has their effective reflex compression **capped at `CUF`** (`0` at `CUF 0`, max `1` at `CUF 1`) until they orient—so a tournament martial artist (`Hand Striking N = 5, CUF 0`) executes effortlessly inside a sanctioned ring, yet hesitates on the opening exchange of a real street ambush.
2. **Complex, Novel & Tactical Actions (High $\text{TC}_{\text{decide}} = 3\text{–}8\text{ Ticks}$, Low-to-Moderate $\text{TC}_{\text{act}}$)**:
   - Re-assessing a shifting battlefield, improvising an environmental trap or dirty trick, redirecting an aborted action mid-stream, issuing a coordinated squad command, or operating unfamiliar equipment ($\Delta\text{TC}_{\text{decide}} = -\lfloor(D_{\text{cog}} - 10)/2\rfloor$).
   - **Where "Quick Thinking" Beats Raw Muscle Speed**:
     - Suppose a **Sharp Tactician (`D_cog 16`, `SPD 10`)** and a **Slow-Thinking Athlete (`D_cog 8`, `SPD 15`)** both face an unexpected structural collapse or ambush requiring a novel tactical improvisation (`Base TC = 8`: $\text{TC}_{\text{decide}} = 5$, $\text{TC}_{\text{act}} = 3$).
     - The **Sharp Tactician** shaves `-3 Ticks` off $\text{TC}_{\text{decide}}$ ($5 - 3 = 2\text{ decision ticks}$) + $3\text{ physical ticks} = \mathbf{5\text{ Ticks total}}$ (`1.25s`).
     - The **Slow Athlete** suffers `+1 Tick` on $\text{TC}_{\text{decide}}$ ($5 + 1 = 6\text{ decision ticks}$) and shaves `-2 Ticks` off $\text{TC}_{\text{act}}$ ($3 - 2 = 1\text{ physical tick}$) $= \mathbf{7\text{ Ticks total}}$ (`1.75s`).
     - **Result**: The Quick Thinker acts **`2 Ticks` (`0.5s`) earlier** despite having `5` points less physical `SPD`!

---

## 3. How the Continuous Count-Up Clock Works

1. **Entering the Clock (`Starting Tick` via 4-Pillar `OODA`, Domain Skill & `CUF`)**:
   - When a time-sensitive scene or combat begins, each participant calculates their static **4-Pillar OODA Initiative** (used as the baseline readiness score so skill $N$ is never double-counted in $P_{\text{base}}$), where each term corresponds directly to one phase of Boyd's loop — **O**bserve (`ITU`), **O**rient (`INS`), **D**ecide ($D_{\text{cog}}$), and **A**ct (`SPD`):
     $$\text{OODA} = \left\lfloor \frac{\text{ITU} + \text{INS} + D_{\text{cog}} + \text{SPD}}{4} \right\rfloor \quad \text{where} \quad D_{\text{cog}} = \left\lfloor \frac{\max(\text{ANA}, \text{CRE}) + \text{FOC}}{2} \right\rfloor$$
   - Aware, ready participants enter the clock with a **Domain Skill Orient Edge** ($\text{Orient}_{\text{skill}} = \min(3, \lfloor N_{\text{domain}}/2 \rfloor)$, capped at `CUF` during an unblooded crisis):
     $$\text{Tick}_{\text{start}} = \max(1,\; 15 - \text{OODA} - \text{Awareness Margin} - \text{Orient}_{\text{skill}}) + \text{Freeze} + \text{Startle}_{\text{CUF}}$$
   - **Surprise / Ambush Penalty & Unblooded Startle (`CUF`)**: An unaware or ambushed character adds **`+8` to `+12` Ticks** (`2.0–3.0 seconds` of startle/OODA orientation freeze) reduced by Quick Thinking $\lfloor(D_{\text{cog, eff}} - 10)/2\rfloor$, **Discipline (`DIS`)**, **Effective `CUF` ($N_{\text{CUF}}$)**, and $\text{Orient}_{\text{skill}}$. Additionally, on initial exposure to a live lethal or catastrophic shock, an unblooded character (`CUF 0`) suffers **`+4` Startle Ticks** (or **`+2` Ticks** at training-capped `CUF 1`, `0` at `CUF >= 2`)—explaining why a brave raw recruit (`DIS 14, CUF 0`) still flinches in their first firefight while a seasoned veteran (`CUF 3, Tactics N = 4`) snaps straight into action.
2. **Lowest Tick Acts Next**:
   - The clock counts upward (`Tick 1, 2, 3, ...`). Whoever is currently at the **lowest Tick** declares and initiates their action.
   - Ties on the same Tick are resolved simultaneously (or ordered by higher `OODA`, then $D_{\text{cog}}$, then `SPD`).
3. **Action Resolution & Clock Advancement**:
   - When a character on $\text{Tick}_{\text{current}}$ executes an action with an **Effective Tick Cost (`Effective TC`)**, their action resolves and advances their personal clock marker to:
     $$\text{Tick}_{\text{next}} = \text{Tick}_{\text{current}} + \text{Effective TC}$$
4. **Declaration vs. Completion & Interrupts**:
   - Actions have a **Decision & Wind-Up Phase** ($\text{TC}_{\text{decide}}$ + first half of $\text{TC}_{\text{act}}$) and a **Release / Recovery Phase** (remaining $\text{TC}_{\text{act}}$).
   - If Combatant A begins a slow, low-`Tempo` haymaker on `Tick 3` that takes `12 Ticks` (completing on `Tick 15`), and Combatant B on `Tick 5` executes a fast `5-Tick` stop-thrust or snap-shot (completing on `Tick 10`), Combatant B's strike **lands first on Tick 10** and can **interrupt or spoil** Combatant A's wind-up!

### 3.1 Quick Reference: Engine Combat Stances (`CombatStance`)
In `satya-engine` (`crates/satya-engine-core/src/dice_probabilities.rs`), six canonical stance presets summarize common action time costs (`TC`):
- **`POWER`** (`TC = 14` / `3.50s`): Heavy, high-impact melee or ordnance strike; slower recovery.
- **`RANGED_AIMED`** (`TC = 12` / `3.00s`): Deliberate sighted fire; grants accuracy at higher tick cost.
- **`MANEUVER`** (`TC = 11` / `2.75s`): Mobile tactical engagement, flanking, or repositioning during an exchange.
- **Unstanced / Standard Action** (`TC = 10` / `2.50s`): Default skill check or interaction.
- **`STABILITY`** (`TC = 9` / `2.25s`): Braced, defensive posture prioritizing guard and low tick recovery.
- **`RANGED_SNAP`** (`TC = 7` / `1.75s`): Fast reactive snapshot at reduced time cost.

---

## 4. Base Action Time Costs (`Base TC = TC_decide + TC_act`) Reference Catalog

### 4.1 Unarmed Martial Arts, Armed Melee & Ranged Combat Techniques (`CombatTechniqueId`)

See **[Melee Combat (`melee_combat.md` §3)](../05-combat/melee_combat.md#3-canonical-unarmed-martial-arts--armed-melee-techniques-combattechniqueid)** and **[Ranged Combat (`ranged_combat_and_armor.md` §2.1)](../05-combat/ranged_combat_and_armor.md#21-ranged-shot-actions-5--ranged-maneuvers--bracing-4)** for the full 30-entry `COMBAT_TECHNIQUE_CATALOG` and how each move interacts with the **Tactical Triad (`Tempo`, `Control`, `Force`)**:

| Action / Technique (`CombatTechniqueId`) | Category | Base `TC` (`Decide + Act`) | Real-Time Equiv. | Notes & Governing `TCF` Mechanics |
| :--- | :--- | :---: | :---: | :--- |
| **Drop Held Object / Release Grip** | Reflexive | **`1`** (`1 + 0`) | `0.25s` | Pure neural release; free of `action_time_factor` unless fingers are cramped. |
| **Unarmed `Head Butt` (Clinch Crown)** | Unarmed Strike (`Reach 0`) | **`5`** (`1 + 4`) | `1.25s` | Clinch-only cranial strike (`0.95× POW`, `+1 Root`, `+2` facial Daze $\Delta_{\text{int}}$). |
| **Unarmed `Elbow` Strike** | Unarmed Strike (`Reach 0–1`) | **`6`** (`1 + 5`) | `1.50s` | Compact close/clinch slash (`1.15× POW`, `+1 Guard`). |
| **Unarmed `Punch` / `Knee` Strike** | Unarmed Strike (`Reach 0–1`) | **`7`** (`1 + 6`) | `1.75s` | `Punch` (`1.00× POW`, jab to haymaker via `TCF`); `Knee` (`1.25× POW`, `+2` trauma in Clinch). |
| **Unarmed `Kick` (Teep / Calf / Roundhouse)** | Unarmed Strike (`Reach 1–2`) | **`9`** (`2 + 7`) | `2.25s` | Longest unarmed reach (`1.35× POW`, `-1 Guard`, `-2 Root` while on one leg). |
| **Armed Melee `Thrust` vs. `Swing`** | Armed Strike (`Reach 1–4`) | **`Wpn - 1`** vs. **`Wpn + 1`** | `1.75–2.75s` | `Thrust`: `-1` `Base TC`, `+1 Guard`, `+1 Pen`; `Swing`: `+1` `Base TC`, `-1 Guard`, `1.25× POW`. |
| **Control: `Grab` / `Trap` / `Push`** | Control (`Reach 0–2`) | **`7`** (`1–2 + 5–6`) | `1.75s` | `Grab` (Clinch entry, unarmed); `Trap` (limb/weapon bind, `+1 Guard`); `Push` (frame break vs. `Root`). |
| **Control: `Disarm` / `Takedown` / `Throw` / `Lock`** | Control (`Reach 0–2`) | **`8–9`** (`2 + 6–7`) | `2.0–2.25s` | `Disarm` (`TC 8`, unarmed/armed); `Takedown`, `Throw` (*Kuzushi* vs. `Root`), `Lock` (submission) `TC 9`. |
| **Intercept: `Block` vs. `Parry`** | Intercept (`Reach 0–4`) | **`6`** (`1–2 + 4–5`) | `1.50s` | `Block`: `+2 Guard`, absorbs $\lfloor F/2 \rfloor$ impact; `Parry`: `+3 Guard`, `2×` Seize Initiative ticks. |
| **Maneuver: `Dodge` / `Root` / `Escape` / `Probe` / `Feint`** | Maneuver (`Reach 0–4`) | **`5–7`** (`1–3 + 2–5`) | `1.25–1.75s` | `Probe` (`2+3`, `0` Exertion in `Neutral`) & `Feint` (`3+2`) create Openings; `Dodge` (`6`), `Root` (`6`), `Escape` (`7`). |
| **Ranged `Snap Shot` (Hip-Fire / Point-Shoot)** | Ranged Shot | **`6`** (`1 + 5`) | `1.50s` | Fast CQB reaction; ignores positive `Acc` and adds `+2` $\Delta_{\text{ext}}$ point-shoot penalty. |
| **Ranged `Combat Sighted Shot` / `Double-Tap` / `Suppressive`** | Ranged Shot | **`9`** (`2 + 7`) | `2.25s` | Eye-level sight picture (`+0` $\Delta R$), `Double-Tap` (`+2` $\Delta R$), or `Suppressive Zone` (`+4` $\Delta R$, $\Delta_{\text{morale}} = \lfloor F/2 \rfloor$). |
| **Ranged `Deliberate Aimed Shot`** | Ranged Shot | **`12`** (`4 + 8`) | `3.00s` | $D_{\text{cog}}$ compresses `TC_decide = 4`; unlocks full positive `Acc` + Optic and `-2` $\Delta_{\text{ext}}$ aim bonus. |
| **Ranged `Brace / Rest Weapon` / `Cover Peek` / `Bounding` / `Overwatch`** | Ranged Maneuver | **`4–10`** | `1.00–2.50s` | `Brace` (`TC 5`, `-3` $R_{\text{eff}}$), `Cover Peek` (`TC 8`, `+3 Guard`), `Bounding` (`TC 10`, `+3` $\Delta R$), `Overwatch` (`TC 4`). |

### 4.2 Weapon Handling, Gear Manipulation & Reloads

| Action | Base `TC` (`Decide + Act`) | Real-Time Equiv. | Governing Skill / Characteristic & Modifiers |
| :--- | :---: | :---: | :--- |
| **Draw Pistol from Open / Speed Holster** | **`5`** (`1 + 4`) | `1.25s` | Reduced by `1 tick` per `+2` of `SPD` above `10` (min `2 ticks`). |
| **Draw Weapon from Concealment or Slung Back** | **`8`** (`1 + 7`) | `2.0s` | *Sleight of Hand* or Weapon Skill `N >= 4` reduces by `-2 ticks`. |
| **Switch Fire Selector / Activate Weapon Light/Optic** | **`2`** (`1 + 1`) | `0.5s` | Can be combined with Draw or Aim for `+1 tick`. |
| **Speed Reload (Drop Magazine, Insert Fresh Mag)** | **`10`** (`1 + 9`) | `2.5s` | Drilled motor sequence; Weapon Skill `N >= 4` + `DEX` reduces to `6–7 ticks`. |
| **Tactical Reload (Retain Partial Magazine)** | **`14`** (`2 + 12`) | `3.5s` | Stows partial magazine rather than dropping it on the ground. |
| **Revolver / Internal Tube Magazine Reload (Per Round)** | **`4 / rd`** (`0 + 4`) | `1.0s / rd` | `6 ticks` (`1.5s`) total if using a speedloader or stripper clip. |
| **Diagnose & Clear Simple Malfunction ("Tap, Rack")** | **`8`** (`3 + 5`) | `2.0s` | `TC_decide = 3` (diagnosing misfire via `D_cog` / Weapon `N`) + `TC_act = 5` (`DEX`). |
| **Diagnose & Clear Complex Jam (Double-Feed)** | **`20–32`** (`6 + 14–26`) | `5.0–8.0s` | `D_cog` shaves diagnosis ticks; `DEX` shaves stripping/clearing ticks. |
| **Retrieve Item from Tactical Vest / Belt Pouch** | **`6`** (`1 + 5`) | `1.5s` | Immediate access webbing. |
| **Retrieve Item from Closed Backpack / Rucksack** | **`24–40`** (`4 + 20–36`) | `6.0–10.0s` | Requires slinging pack off shoulder and searching compartment. |

### 4.3 Movement, Posture & Tactical Environment Actions

| Action | Base `TC` (`Decide + Act`) | Real-Time Equiv. | Notes & Governing Mechanics |
| :--- | :---: | :---: | :--- |
| **Step / Pivot Facing (`90°–180°` Rotation)** | **`2`** (`1 + 1`) | `0.5s` | Included free in any `Tempo >= 4` combat maneuver. |
| **Drop to Prone / Duck Behind Cover** | **`3`** (`1 + 2`) | `0.75s` | Immediate gravity drop; imposes `-4` to `Tempo Cap` while prone. |
| **Stand Up from Crouching / Kneeling** | **`3`** (`0 + 3`) | `0.75s` | Costs `+2 ticks` if heavily encumbered (`Tier 3+`). |
| **Stand Up from Prone (`Kip-Up` vs. Standard)** | **`8`** *(or `4`)* (`1 + 7/3`) | `2.0s` *(or `1.0s`)* | Standard rise is `8 ticks`; `KIN >= 14` acrobatic rise takes `4 ticks`. |
| **Vault Low Obstacle / Dive Through Window** | **`6`** (`2 + 4`) | `1.5s` | Path judgment (`D_cog`/`KIN`) + athletic leap (`SPD/FOR`). |
| **Improvise Environmental Action / Dirty Trick** | **`8`** (`5 + 3`) | `2.0s` | **High `TC_decide = 5`**: kicking a brazier, cutting a chandelier rope, ricochet (`D_cog` shaves up to `3 ticks`). |
| **Open Unlocked Door & Pie Corner** | **`6`** (`2 + 4`) | `1.5s` | Or `4 ticks` (`1.0s`) to kick/shoulder-breach (`FOR/MAS`). |
| **Apply Emergency Combat Tourniquet (CAT)** | **`24`** (`4 + 20`) | `6.0s` | Locate arterial bleed (`4`) + windlass tightening (`20`, *First Aid* `DEX/FOC`). |
| **Administer Auto-Injector (Epi / Analgesic / Stim)** | **`8`** (`2 + 6`) | `2.0s` | `6 ticks` draw + `2 ticks` injection through clothing. |

### 4.4 Cognitive, Perceptual (`OODA`), & Communication Actions

| Action | Base `TC` (`Decide + Act`) | Real-Time Equiv. | Governing Characteristic (`C`) |
| :--- | :---: | :---: | :--- |
| **Snap Threat Assessment / Glance Check** | **`2`** (`2 + 0`) | `0.5s` | `SIG / ITU` (`OODA` check; reduced to `1 tick` if `D_cog >= 14` or `ITU >= 14`). |
| **Deliberate Tactical Scan ("Read the Room")** | **`6`** (`5 + 1`) | `1.5s` | `SIG / FOC` or `HEA / FOC`; `D_cog` shaves `-1` to `-3 ticks` off scan synthesis. |
| **Read Opponent's Stance / Psyche (`Empathy` / `Tactics`)** | **`4`** (`4 + 0`) | `1.0s` | `INS / ANA`; estimates opponent's Morale state or `TCF` commitment (`min 1 tick`). |
| **Formulate Coordinated Squad Order / Tactical Plan** | **`6`** (`4 + 2`) | `1.5s` | `ANA / ELO` (`4 ticks` tactical synthesis reduced by `D_cog` + `2 ticks` callout). |
| **Shout Brief Warning / Tactical Callout (1–4 words)** | **`2`** (`1 + 1`) | `0.5s` | Can be performed concurrently with physical actions at `+0 TC`. |
| **Complex Verbal Order / Social Combat Exchange** | **`12–24`** (`6 + 6–18`) | `3.0–6.0s` | Argument formulation (`D_cog`: `ANA/CRE/INS`) + verbal delivery (`ELO/PRE`). |

---

## 5. How Characteristics, Quick Thinking (`D_cog`), Health & State Modify Action Costs

In Satya, two characters performing the exact same action rarely take the same number of ticks. Action speed is dynamically shaped by **four mechanical layers**:

```mermaid
flowchart TD
    Base["<b>1. Two-Component Base Cost (Base TC)</b><br/>TC_decide (Cognitive/OODA) + TC_act (Biomechanical)<br/>(e.g. Tactical Aimed Shot = 4 Decide + 8 Act = 12 Ticks)"]
    CogMod["<b>2. 'Quick Thinking' & Skill Reflex Compression</b><br/>TC_decide_eff = max(0..1, TC_decide - floor((D_cog - 10)/2) - Skill_Reflex)<br/>(Mental Fatigue, Concussion & Panic degrade D_cog)"]
    PhysMod["<b>3. Physical Tempo & Health/Encumbrance Scaling</b><br/>TC_act_eff = round(TC_act × action_time_factor) - (Tempo - B)<br/>(Physical Fatigue, Wound Shock & Gear Load scale TC_act)"]
    Final["<b>4. Effective Action Cost (Effective TC)</b><br/>Effective TC = max(1, TC_decide_eff + TC_act_eff)"]

    Base --> CogMod
    Base --> PhysMod
    CogMod --> Final
    PhysMod --> Final
```

### 5.1 Layer 1: Systemic Health, Fatigue & Encumbrance (`action_time_factor`)

Physical exhaustion, systemic trauma shock, heavy gear load, and neurological status conditions degrade both physical execution and mental processing (detailed in [Health, Anatomical Trauma, Fatigue & Mental Conditions](../06-health-and-survival/health_and_trauma.md), [Movement, Encumbrance & Vehicles](../06-health-and-survival/movement_encumbrance_and_vehicles.md), and [Environmental Hazards, Survival & Field Pharmacology](../06-health-and-survival/environmental_hazards_and_survival.md)):

$$\text{action\_time\_factor} = 1.0 + (0.10 \times \text{fatigue\_level}) + (0.25 \times \text{wound\_shock\_index}) + \Delta_{\text{enc}} + \Delta_{\text{status}}$$

| Degrading Condition | Multiplier Added to `action_time_factor` | Cognitive vs. Physical Impact |
| :--- | :---: | :--- |
| **Per Level of `fatigue_level` (`1–5`)** | **`+0.10` (`+10%`)** per level | Slows both `TC_decide` and `TC_act` (`+30%` at `Fatigue 3`). |
| **Per Tier of `wound_shock_index` (`1–4`)** | **`+0.25` (`+25%`)** per tier | Pain/hypovolemia slows both `TC_decide` and `TC_act` (`+50%` at `Shock 2`). |
| **Encumbrance Tier 2 (`Tactical Load`)** | **`+0.10` (`+10%`)** | Applies to **physical `TC_act` only** (does not slow pure `TC_decide` thinking). |
| **Encumbrance Tier 3 (`Heavy Load`)** | **`+0.25` (`+25%`)** | Applies to **physical `TC_act` only**. |
| **Encumbrance Tier 4 (`Overloaded`)** | **`+0.50` (`+50%`)** | Applies to **physical `TC_act` only**. |
| **`Concussed` / `Dazed` / `Acute Mental Shock`** | **`+0.25` to `+0.50`** + **`-4` to `D_cog`** | Directly attacks **Quick Thinking (`TC_decide`)**, adding `+2` to `+4` decision ticks. |

> [!IMPORTANT]
> **Compounding Fatigue + Shock**:
> A combatant at **`Fatigue 2` (`+0.20`)** and **`Wound Shock 2` (`+0.50`)** operates at **`action_time_factor = 1.70`**. A `10-tick` strike now costs **`17 ticks`** (`4.25 seconds`), AND their Effective Tactical Pool ($P_{\text{eff}}$) has shrunk by **`-8` points**, making it impossible to buy those ticks back with `Tempo`!

### 5.2 Layer 2: Cognitive Speed ("Quick Thinking" $D_{\text{cog}}$ & Skill Reflex Compression)

Before physical execution begins, the character's mind must complete the `Observe` $\to$ `Orient` $\to$ `Decide` phase ($\text{TC}_{\text{decide}}$):

$$\text{TC}_{\text{decide, eff}} = \max\!\left(\text{TC}_{\text{floor}},\; \text{round}\big(\text{TC}_{\text{decide}} \times \text{mental\_time\_factor}\big) - \left\lfloor \frac{D_{\text{cog}} - 10}{2} \right\rfloor - \Delta\text{TC}_{\text{skill}}\right)$$

- **Quick Thinking Offset ($\lfloor(D_{\text{cog}} - 10)/2\rfloor$)**: Driven by $\lfloor(\max(\text{ANA}, \text{CRE}) + \text{FOC}) / 2\rfloor$, adjusted by Concussion/Daze (`-4`) and active **Morale State**. Shaves `-1 Tick` per `2` points of effective $D_{\text{cog}}$ above `10` (`-1` at `12`, `-2` at `14`, `-3` at `16`, `-4` at `18`).
- **Skill Reflex Compression ($\Delta\text{TC}_{\text{skill}}$)**: For drilled techniques within a trained skill (`N >= 4` shaves `-1 Tick`, `N >= 6` shaves `-2 Ticks`), training compresses conscious `Decide` time down to a conditioned reflex floor ($\text{TC}_{\text{floor}} = 0\text{ or }1$), gated by `CUF` during an unoriented crisis (`0` at `CUF 0`, `1` at `CUF 1`, full at `CUF >= 2`).

#### 5.2.1 Psychological & Morale Impact on OODA (`MoraleState`)

Psychological and morale states directly alter **Cognitive Processing (`D_cog`, `Orient`, `TC_decide`, and `OODA Reset`)** without artificially multiplying pure physical muscle twitch (`TC_act`):

| Morale State | $D_{\text{cog}}$ Mod | `Orient` (`INS`) Mod | Drilled `TC_decide` Hesitation | `OODA` Reset Pivot Delta | Cognitive & Tactical Effect |
| :--- | :---: | :---: | :---: | :---: | :--- |
| **`High` / Conviction Surge** | **`+2`** | **`+1`** | `0` | **`-1 Tick`** | Flow state; reads threats early and adapts effortlessly. |
| **`Steady`** | `0` | `0` | `0` | `0` | Baseline composed OODA loop. |
| **`Wavering`** *(Shaken / Suppressed)* | **`-2`** | **`-2`** | `0` | **`+1 Tick`** | Doubt slows tactical improvisation and mid-action pivots; drilled reflexes remain intact. |
| **`Broken`** | **`-4`** | **`-4`** | **`+1 Tick`** | **`+2 Ticks`** | Cognitive narrowing; even drilled cover/disengage actions hesitate slightly. |
| **`Panic`** | **`-6`** | **`-6`** | **`+2 Ticks`** | **Locked `5 Ticks`** | Amygdala hijack; cannot pivot out of flight without external rally or intervention. |
| **`Rage`** *(Asymmetric Tunnel Vision)* | **`0`** | **`-4`** | `0` | **`+2 Ticks`** | **Fast forward, blind sideways**: retains full `D_cog` for straight-line aggression, but tunnel vision degrades situational `Orient` and slows reaction to flankers, traps, or feints! |

### 5.3 Layer 3: Combat & Athletic Physical Execution (`Tempo` $T$ & `SPD`)

Once the decision is made, **Speed (`SPD`)** defines the character's **Tempo Ceiling ($T_{\max} = \text{SPD} - \text{Leg Wounds}$)**, and the points allocated to **Tempo ($T$)** relative to their neutral baseline ($B = \lfloor P_{\text{base}} / 3 \rfloor$) directly shave or add ticks to the action (see [Tactical Triad & Combat Pools](../05-combat/tactical_triad_and_pools.md)):

$$\text{Effective TC}_{\text{combat}} = \max\!\Big(2,\; \text{round}\big(\text{Base TC} \times \text{action\_time\_factor}\big) - (T - B) + \Delta\text{TC}_{\text{decide}}\Big)$$

- **Drilled vs. Complex Combat Actions**: For standard drilled combat strikes and reloads, $\Delta\text{TC}_{\text{decide}} = 0$ (resolved directly via $\max(2, \text{round}(\text{Base TC} \times \text{action\_time\_factor}) - (T - B))$). Whenever a combatant performs a tactical scan, feint, ballistic calculation, malfunction clearance, environmental improvisation, or mid-action OODA pivot, $\Delta\text{TC}_{\text{decide}} = -\lfloor(D_{\text{cog}} - 10)/2\rfloor$ applies!
- **Leg / Hip / Ankle Wounds**: Directly slash $T_{\max}$. If a character's $T_{\max}$ is slashed below their baseline $B$ (e.g., $B = 8$, but a shattered knee locks $T_{\max} = 2$), they are **forced** to take a negative $(T - B)$ offset—automatically adding **`+6 ticks`** to every movement or melee action!

### 5.4 Layer 4: Non-Combat Physical, Technical & Mental Actions (`Characteristic Speed Scaling`)

When performing a non-combat action on the clock (such as picking a lock under fire, hacking a keypad, performing emergency triage, or analyzing a sensor readout) where the Combat Tactical Pool is not split into `TCF`:

1. **Dual Cognitive + Motor Speed Offset ($\Delta\text{TC}_{\text{decide}} + \Delta\text{TC}_{\text{act}}$)**:
   - **Cognitive Component ($\text{TC}_{\text{decide}}$)**: Adjusted by **Quick Thinking** $-\lfloor(D_{\text{cog}} - 10)/2\rfloor$.
   - **Manual / Physical Component ($\text{TC}_{\text{act}}$)**: Adjusted by $-\lfloor(C_{\text{motor}} - 10)/2\rfloor$, where $C_{\text{motor}}$ is **`DEX`** (for fine manual tasks like lockpicking, surgery, electronics, reloads) or **`SPD`/`KIN`** (for gross athletic tasks).
   - **Purely Mental / Analytical Tasks** (cryptography, tactical calculation, diagnostics, recall): `100%` of the action is $\text{TC}_{\text{decide}}$, governed by $D_{\text{cog}}$ ($\lfloor(\max(\text{ANA}, \text{CRE}) + \text{FOC}) / 2\rfloor$) and ignoring physical `Encumbrance` penalties.
2. **Extraordinary Success Time Compression**:
   - Every cascade success beyond the first (`total_successes >= 2`) on a timed task reduces the task's remaining duration by **`-15%` per extra success** (up to `-45%` at `4+` successes).

### 5.5 Aborting or Changing a Committed Action (`OODA Reset / Action Pivot`)

![Mid-Action OODA Pivot — Fast-thinking defender stepping off-line to redirect a guard's raised flashlight mid-swing while backup freezes behind the doorway](../../assets/117_mid_action_ooda_pivot_style_c.webp#half)

What happens if a character starts a `12-tick` aimed shot or heavy melee swing on `Tick 2` (scheduled to finish on `Tick 14`), but on `Tick 6` an enemy bursts through a side door with a shotgun?

> **See this in play**: [Guide 03 — The Surprise Interruption at `Tick 6` (`OODA Reset`)](../../ttrpg-examples/03-ooda-clock-and-stealth.md#51-the-surprise-interruption-at-tick-6-ooda-reset).

- A character is never locked into suicidal inaction: on any Tick, they may **abort their in-progress action** and pivot to a new reaction (e.g., diving behind cover or firing a snap-shot).
- **The `OODA` Reset Penalty (Where `D_cog`, `ITU`, Skill `Orient`, `CUF` & Morale Shine)**:
  Abandoning a committed motor program mid-execution, dumping the old mental plan, and orienting to a new threat costs a **Pivot Penalty** governed by **Quick Thinking ($D_{\text{cog}}$)**, **Intuition (`ITU`)**, **Contextual Orient** ($\text{Orient}_{\text{skill}} + N_{\text{CUF}}$), and active **Morale State** (clamped `1–5` Ticks; `Panic` locked at `5` Ticks):
  $$\text{OODA Reset Ticks} = \text{clamp}\!\left(7 - \left\lfloor \frac{D_{\text{cog}} + \text{ITU} + \text{Orient}_{\text{skill}} + N_{\text{CUF}}}{5} \right\rfloor + \Delta\text{Pivot}_{\text{morale}},\; 1,\; 5\right)$$
  - **Adaptive Genius / High-Speed Operator ($D_{\text{cog}} = 15, \text{ITU} = 15$, baseline)**: Pivots in **`1 tick` (`0.25s`)**—almost zero hesitation between aborting the old action and initiating the new response.
  - **Average Combatant ($D_{\text{cog}} = 10, \text{ITU} = 10$, baseline)**: Pivots in **`3 ticks` (`0.75s`)**.
  - **Sluggish, Tunnel-Visioned, or Concussed Combatant ($D_{\text{cog}} = 6, \text{ITU} = 6$, baseline)**: Takes **`5 ticks` (`1.25s`)** just to mentally dump their old plan and re-orient before their new action's ticks begin counting.

---

## 6. Multi-Sensory Perception, Stealth & Illumination (`Observe` Phase)

![Slicing the Pie — An operative peeking around a concrete utility corner with an inspection mirror as a patrol quadruped rounds the corridor](../../assets/28_ooda_corridor_slicing_pie.webp#column)

> **See this in play**: [Guide 03 — Multi-Sensory Stealth in the Blacked-Out Corridor (`Observe`)](../../ttrpg-examples/03-ooda-clock-and-stealth.md#2-multi-sensory-stealth-in-the-blacked-out-corridor-observe).  
> **Complete Stealth, Awareness & Investigation Reference**: See **[Stealth, Passive Awareness, Active Observation & Investigation (`stealth_awareness_and_investigation.md`)](stealth_awareness_and_investigation.md)** for full Passive (`0 Ticks`, `AWR`) vs. Active (`6 Ticks`) rules, Attention States & Watch Fatigue, the 4-stage Alertness Ladder, Acoustic/Thermal/RF/Social Stealth, Tail Craft (`SDR`), and Forensic Trace Decay.

Because Satya models **six distinct Sensory Characteristics (`SIG`, `HEA`, `TAC`, `OLF`, `TAS`, `ITU`)** rather than a single generic "Perception" stat, the OODA `Observe` phase operates in two clock regimes:

1. **Background Passive Awareness (`0 Ticks`, GM-Hidden)**:
   - Unalerted guards and bystanders use their derived General Awareness score $\text{AWR} = \lfloor(\max(\text{SIG}, \text{HEA}) + \text{FOC} + \text{ITU})/3\rfloor$ with degraded dice pairs (`N = 1` when `Distracted` or `RoutinePatrolBored`, or $\lfloor N/2 \rfloor$ when `VigilantWatch`) plus Watch Duty Fatigue (`+1` per `2 hrs`, max `+4`).
2. **Deliberate Active Observation (`6 Ticks` / `1.5s` `ActiveScanRoomOrSectorSweep`)**:
   - Spending **`6 Ticks`** (`ActiveScanRoomOrSectorSweep`) lets an observer commit to a specific sensory channel (`SIG/FOC`, `HEA/FOC`, `TAC/FOC`, `OLF/INS`, `TAS/INS`, `ITU/INS`), unlock their **full *Observation* / *Surveillance* skill pairs $N$**, and bring electro-optical sensors (**`Gen3PlusNvg`** or **`ThermalFlir`**) to bear.
   - Any **`GrazingTieSuccess`** or **`SuccessWithFloorBreach`** by a sneaking infiltrator advances the observer along the **4-Stage Alertness Ladder (`Level 0 Unaware` $\to$ `Level 1 Suspicious` [`+4` Surprise Freeze] $\to$ `Level 2 Searching` $\to$ `Level 3 Compromised`)** rather than triggering instant all-knowing combat (`evaluate_alertness_transition`).
