# Satya TTRPG Melee Combat, Close-Quarters Tactics & The Tactical Triad

> **Rust Engine Implementation**: [`crates/satya-engine-combat/src/combat.rs`](../../../crates/satya-engine-combat/src/combat.rs) (`TacticalPoolEnvelope`, `WeaponErgonomicFamily`, `WeaponBalanceProfile`, `WeaponGripMode`, `evaluate_weapon_familiarity`, `MELEE_WEAPON_CATALOG`), [`crates/satya-engine-combat/src/combat_techniques.rs`](../../../crates/satya-engine-combat/src/combat_techniques.rs) (`CombatDomain`, `CombatMoveCategory`, `CombatTechniqueId`, `COMBAT_TECHNIQUE_CATALOG`, `evaluate_technique_with_triad`, `resolve_technique_exchange`), [`crates/satya-engine-combat/src/melee_damage.rs`](../../../crates/satya-engine-combat/src/melee_damage.rs) (`MeleeAttackModeSpec`, `MeleeWoundInput`, `resolve_melee_wound`), [`crates/satya-engine-combat/src/melee_engagement.rs`](../../../crates/satya-engine-combat/src/melee_engagement.rs) (`CombatPostureMode`, `MeasureBand`, `GroundRole`, `OpeningTier`, `resolve_melee_engagement_beat`), and [`crates/satya-engine-combat/src/martial_styles.rs`](../../../crates/satya-engine-combat/src/martial_styles.rs) (`StylePillarId`, `MartialStyleDefinition`, `build_martial_style`, `MartialStyleId`, `MARTIAL_STYLE_CURRICULA`, `evaluate_preset_style_access`).  
> **Guided Play Example**: See [Guide 05: Close-Quarters Melee & The Tactical Triad](../../ttrpg-examples/05-melee-and-tactical-triad.md).

Melee combat in **Satya** is fundamentally different from ranged firefights—not only in its physical mechanics of reach, leverage, balance (`Root`), and structural defense (`Guard`), but also in its psychological immediacy. This chapter builds directly upon the core combat engine, **[Mathematical Notation, Variables & Formula Glossary](../01-foundation/mathematical_notation_glossary.md)**, **[Count-Up Action Clock](../02-core-mechanics/action_economy_and_ooda.md)**, **[Morale System](../04-psyche-and-social/psyche_morale_and_social_combat.md)**, and **["Envelope & Fill" Tactical Pool Architecture ($P_{\text{base}} = C_{\text{combat}} + 3N$)](tactical_triad_and_pools.md)**.

---

## 1. Anatomy of a Melee Exchange

![The Stairwell Exchange — Control and Root trapping a lunging opponent's pistol wrist within 0.25 seconds](../../assets/07_stairwell_exchange_ooda_triad.webp#column)

Unlike traditional RPGs where two fighters stand toe-to-toe trading static "I swing / You swing" turns, a melee fight in Satya is a continuous, asymmetric contest for **distance (Reach)**, **timing (Tempo)**, **structural openings (Control / Guard)**, and **grounded kinetic power (Force / Root)**:

1. **Determine Psychological State & Combat Posture**: Establish each fighter's **Discipline (`DIS`)** composure, **Motivation ($\Delta_{\text{mot}}$)**, and active **Combat Posture (`CombatPostureMode`)** (*Aggressive*, *Neutral*, *Defensive*, or *Disengaging*; see §3.3 and **[Psyche, Morale & Social Combat](../04-psyche-and-social/psyche_morale_and_social_combat.md#3-psychological-state-of-combat-aggression--morale)**).
2. **Determine Awareness, Effective Reach ($R_{\text{eff}}$) & Measure (`MeasureBand`)**: Compare **OODA Initiative** ($\lfloor(\text{ITU} + \text{INS} + D_{\text{cog}} + \text{SPD})/4\rfloor$) and establish the current **Engagement Measure** across the unified Standing + Ground ladder (`OutOfMeasure`, `OuterEdge`, `Pocket`, `Clinch`, `GroundNeutral`, `GroundAdvantage`, `GroundDominant`), factoring in height (`HGT`), `KIN`, and weapon Reach.
3. **Probe, Contest Engagement & Hunt Openings (*Suki*)**: Rather than throwing a blind Tick-1 haymaker into an intact Guard, experienced fighters start in `Neutral`, contest **Engagement** (stepping inside `OuterEdge` or passing ground guard), and throw crisp **`Base TC 5` `Probe` / `Feint`** beats to create a **`Minor` or `Clean` Opening**—or hold an armed **Reflex Counter** to punish an opponent's naked lunge.
4. **Allocate the Tactical Pool ($P_{\text{eff}} = T + C + F$) & Resolve Exposure**: Each combatant distributes $P_{\text{eff}}$ across **Tempo (`T`)**, **Control (`C`)**, and **Force (`F`)**, bounded by **Aspect Ceilings ($T_{\max}, C_{\max}, F_{\max}$)** and **Morale Constraints**. Committed strikes incur **Commitment Exposure**, dropping **Post-Action Guard** unless backed by a `Clean` Opening.
5. **Resolve the Contested `2d20` Cascade & Reflex Counter Window**:
   - The attacker's **Tempo ($T$)**, **Posture**, **Opening (`TC_decide -> 0` on `Clean`)**, and Quick Thinking ($\Delta\text{TC}_{\text{decide}}$) set **Effective `TC`**.
   - **Control Differential ($\Delta_{\text{control}} = \text{Guard}_{\text{def}} - C_{\text{att}}$)**, **Measure/Reach**, and **Naked Attack** status shift $\Delta_{\text{ext}}$ on the attacker's `2d20` cascade roll.
   - If the attack misses—or grazes while heavily overexposed (`NakedAttackCounter`) or blitzes across `OuterEdge` (`ReachBlitzStopHit`)—an armed `Neutral`/`Defensive` defender earns an immediate **Reflex Counter-Opening** and imposes recovery ticks (`2×` on `Parry`)!

---

## 2. The Tactical Triad in Close Quarters (`Tempo`, `Control`, `Force` — `TCF`)

Every melee maneuver—whether a probing jab, a leg sweep, a joint lock, a parry-riposte, or a full-body tackle—is governed by how the fighter splits their Tactical Pool across the **Tactical Triad**:

- **Tempo (`T`) — *Speed, Footwork & Reach Transition***: How rapidly you execute the motion and step into or out of range. Governs Count-Up Action Cost (`TC`), interrupting slower attacks, closing or breaking engagement reach, and evasive slips.
- **Control (`C`) — *Precision, Leverage & Guard***: How accurately structured and protected your body is during the technique. Governs targeting vital gaps, securing joint locks/traps, parrying, and **Guard** (how little of your own centerline you leave exposed to a counterattack).
- **Force (`F`) — *Kinetic Power & Grounded Root***: How much mass, muscular commitment, and grounded stability are behind the move. Governs strike stopping power (`Magnitude`), crushing through blocks, and **Root** (resistance to throws, trips, sweeps, shoves, and takedowns).

> [!NOTE]
> **Design Evolution (Why 5 Aspects `GRAMS` Consolidated Into 3 `TCF`)**:
> Earlier drafts split the tactical pool across five aspects (`GRAMS`: *Guard*, *Root*, *Accuracy*, *Magnitude*, *Speed*). Consolidating into **Tempo, Control, and Force** resolves three structural overlaps:
> 1. **Resolving the `Root` Polarity Paradox**: Previously, high `Root` meant stable/immobile while low `Root` meant mobile (making mobility the result of spending *zero* points, while `Magnitude` and `Speed` also governed evasion distance). Now, grounded stability lives in **Force**, while evasive mobility lives in **Tempo**.
> 2. **Merging Posture Retention Into Execution**: Instead of taxing the pool twice for defensive posture (`Guard` vs. strikes and `Root` vs. throws), **Control** naturally combines precision with structural **Guard** (`DEX`/`KIN`/`SIG`/`FOC`), while **Force** combines impact power with grounded **Root** (`FOR`/`POW`/`MAS`).
> 3. **6 Distinct Tactical Archetypes Instead of 10 Overlapping Combos**: Splitting across 3 aspects yields a clean tactical triangle where every commitment creates a distinct strength and an intuitive vulnerability across both melee and ranged combat.

```mermaid
flowchart LR
    T["<b>TEMPO (T)</b><br/>(Speed & Footwork)<br/><i>SPD · OODA · FIT</i>"] -->|"Interrupts slow wind-ups<br/>on the Count-Up Clock"| F["<b>FORCE (F)</b><br/>(Power & Grounding / Root)<br/><i>FOR · POW · MAS</i>"]
    F -->|"Crushes through<br/>static guard & frame"| C["<b>CONTROL (C)</b><br/>(Precision & Guard)<br/><i>DEX · KIN · SIG · FOC</i>"]
    C -->|"Traps, parries &<br/>counters reckless speed"| T
```

---

### 2.1 Tempo *(Speed, Footwork & Reach)*

How quickly you pull off a maneuver and how rapidly you cover or yield ground is determined by how much **Tempo** you put behind it (`Ceiling:` $T_{\max} = \text{SPD} - \text{Leg Wounds}$). The higher this rating relative to your neutral baseline ($B = \lfloor P_{\text{base}} / 3 \rfloor$), the lower your **Count-Up Action Cost (`TC`)** and the harder it becomes for an opponent to react in time.

- **Melee Offense**: Fast exploratory jabs, feints, flurries, and lunges that beat slower attacks on the Count-Up Clock; stepping inside a spear/staff's reach or darting out of clinch range.
- **Reaction Defense & Footwork**: A quick reaction block, head slip, or sidestep is needed to defend a high-Tempo strike. High **Tempo** also powers evasive footwork and breaking contact when disengaging.

---

### 2.2 Control *(Precision, Limb Traps & Guard)*

**Control** (`Ceiling:` $C_{\max} = \max(\text{KIN}, \text{DEX}) - \text{Arm/Head Wounds}$) combines two inseparable halves of martial discipline: **Precision (Accuracy)** and **Guard (Structural Protection)**.

> **See this in play**: [Guide 05 — Exchange 2: `Parry`, Armed `Reflex Counter` & Seizing the Initiative (`C_def > C_att`)](../../ttrpg-examples/05-melee-and-tactical-triad.md#32-exchange-2-parry-armed-reflex-counter--seizing-the-initiative-c_def--c_att).

1. **Precision & Technical Leverage**:
   - Targeting anatomical weak points (chin, liver, carotid, unarmored joints; see **[Hit Locations](../06-health-and-survival/health_and_trauma.md#1-hit-locations--specificity-of-damage-effects)**) or threading a blade thrust past a shield.
   - Executing technical grappling transitions—wrist locks, kimuras, rear-naked chokes, disarms, and off-balancing setups (*Kuzushi*) that rely on body mechanics (`KIN`/`DEX`) rather than brute muscle.
   - Defensively, clean parrying, deflecting, or limb-trapping that redirects an incoming blow onto an angle where the attacker cannot follow up.
2. **Guard (Exposure vs. Protection & Seizing the Initiative)**:
   - **Guard** measures how open or vulnerable you leave yourself during and immediately after an action. Fighters who go all-out (dumping **Control** to maximize **Tempo** and **Force**) must expose their centerline—dropping their rear hand on a wide hook or over-committing their weight on a lunge.
   - **Seizing the Initiative**: Whenever an attacker misses their `2d20` cascade roll against a defender whose **Control ($C_{\text{def}}$)** exceeds the attacker's **Control ($C_{\text{att}}$)**, the defender traps, checks, or turns the attacker's overextension against them—imposing **$(C_{\text{def}} - C_{\text{att}})$ extra recovery ticks** on the attacker's clock (or draining that many points from the attacker's next Tactical Pool)!

---

### 2.3 Force *(Kinetic Impact & Grounded Root)*

**Force** (`Ceiling:` $F_{\max} = \text{FOR} - \text{Arm/Shoulder/Torso Wounds}$) measures how much physical mass, kinetic energy (`POW`), and grounded stability (`Root`) are committed to the action:

> **See this in play**: [Guide 05 — Exchange 3: Clinch Polarity Flip, Curriculum Gates, *Kuzushi* `Throw` & Ground Measure](../../ttrpg-examples/05-melee-and-tactical-triad.md#33-exchange-3-clinch-polarity-flip-curriculum-gates-kuzushi-throw--ground-measure).

1. **Impact & Stopping Power (`Magnitude`)**:
   - Scales the character's derived **Power ($\text{POW} = \frac{\text{FOR} \times \text{SPD}}{10}$)** according to commitment relative to baseline $B$:
     $$\text{Strike Impact} = \text{POW} \times \left(\frac{F}{B}\right)$$
   - A light range-finding jab ($F \ll B$) stings and disrupts vision or balance without risking exhaustion, whereas a planted haymaker or slam ($F > B$) transfers devastating structural trauma and wound shock.
   - Defensively, hard-blocking a heavy two-handed club or axe without giving ground requires matching its **Force** (or else using high **Control** + **Tempo** to parry/sidestep away from the line of force).
2. **Grounding & Balance (`Root`)**:
   - **Root** measures how hard it is to throw, trip, sweep, shove, or knock a fighter off balance:
     $$\text{Effective Root} = F + \text{MMF}, \qquad \text{where } \text{MMF} = \left(\frac{\text{MAS}}{70\text{ kg}}\right) \times \text{SPD}$$
   - Because points spent on movement (**Tempo**) cannot simultaneously be spent on **Force**, a flying kick or sprinting lunge (`Tempo + Force` or high `Tempo`) sacrifices either structure (`Control`) or planted balance, whereas a low, rooted stance (`Control + Force`) resists takedowns and sweeps at the cost of mobility (`Tempo`).

### 2.4 Guard-Retention vs. Commitment Exposure (`post_action_guard`)

Keeping the **3-axis Tactical Triad (`T / C / F`)** intact while preventing offensive `Control` from granting effortless defensive safety is solved by **Commitment Exposure** (`compute_commitment_exposure`):

- **Offensive Precision** still uses your allocated **`Control` (`C`)** when rolling to hit or execute a lock.
- **Post-Action Guard** measures how protected your centerline remains *after* you commit your limbs and weight:
  $$\text{Exposure} = \begin{cases} 0 & \text{if Intercept or Maneuver (hands stay home)} \\ \text{BaseCommit}(\text{Tech}) + \max(0,\; F - B) + \Delta_{\text{naked}} & \text{if Strike or Control} \end{cases}$$
  - **`BaseCommit`**: **`1`** for compact moves (`Elbow`, `Thrust`, `HeadButt`, `Grab`, `Trap`), **`2`** for standard (`Punch`, `Knee`, `Push`, `Disarm`, `Lock`), and **`3`** for high-commitment (`Kick`, `Swing`, `Takedown`, `Throw`).
  - **Naked Attack Penalty ($\Delta_{\text{naked}}$)**: **`+2`** when throwing a committed `Strike`/`Control` at a poised opponent with **`OpeningTier::None`**, or **`0`** when striking into a `Minor` or `Clean` Opening.
  - **Clean Opening Halving**: Striking into a **`Clean` Opening (*Suki*)** halves total Exposure ($\lfloor \text{Exposure} / 2 \rfloor$).
  - **Resulting Guard**:
    $$\text{Post-Action Guard} = \max\big(0,\; C + \text{Guard}_{\text{tech}} + \text{Guard}_{\text{wpn}} + \text{Guard}_{\text{posture}} - \text{Exposure}\big)$$
- **Why This Matters in Play**: A light `TC` probing jab (`F <= B`, `Neutral`) keeps high `Post-Action Guard` so you cannot be easily countered—while an `Aggressive` cold roundhouse kick or heavy `F > B` haymaker with no Opening strips `Post-Action Guard` toward `0`, exposing your chin and ribs to a lethal Reflex Counter!

---

## 3. Canonical Unarmed Martial Arts & Armed Melee Techniques (`CombatTechniqueId`)

![Pencak Silat Knife Disarm & Takedown — Dr. Budi Bandajara dropping low beneath Alex Wen's training blade to lever the wrist and launch a ground throw](../../assets/36_bandajara_alex_gelanggang_silat.webp#half)

In Satya, **what move you perform (`CombatTechniqueId`)** is orthogonal to **how you allocate your Tactical Pool ($P_{\text{eff}} = T + C + F$)**. Whether a `Punch` is a quick, guarded range-finding jab (`Tempo + Control`, low `Force`) or a wide-open knockout haymaker (`Force`, low `Tempo` and `Control`) is determined by your **Tactical Triad allotment**—while the **Technique** defines the move's biomechanical baseline (`Reach`, two-component `Base TC = TC_decide + TC_act`, `POW` leverage multiplier, and inherent `Guard` / `Root` modifiers):

### 3.1 Unarmed & Armed Melee Technique Catalog (`Control`, `Strike`, `Intercept`, `Maneuver`)

1. **`Control` Techniques (`Grab`, `Disarm`, `Takedown`, `Throw`, `Trap`, `Lock`, `Push`)**:
   - **Unarmed Martial Arts & Grappling**: Uses all `7` Control techniques.
   - **Armed Melee Combat**: Uses the weapon-applicable subset (**`Disarm`**, **`Push`**, and **`Trap` / Weapon Bind**), while `Grab`, `Takedown`, `Throw`, and `Lock` require unarmed/grappling hands.
   - **How `Control` Moves Interplay with `TCF`**: Even on a `Control`-category move, **Tempo ($T$)** governs entry speed (`Effective TC`), **Control ($C$)** governs technical leverage (*Kuzushi* off-balancing, joint alignment, and centerline Guard), and **Force ($F$)** provides the physical power to uproot the opponent's `Effective Root` ($F_{\text{def}} + \text{MMF}_{\text{def}}$) or torque a joint.
2. **`Strike` Techniques**:
   - **Unarmed Martial Arts (`5` Strikes)**: **`Punch`** (baseline `1.00× POW`, `Reach 1`, `Base TC 7`), **`Elbow`** (`1.15× POW`, `Reach 0–1`, `Base TC 6`, `+1 Guard`), **`Knee`** (`1.25× POW`, `Reach 0–1`, `Base TC 7`, `+2` trauma in Clinch), **`Kick`** (`1.35× POW`, `Reach 1–2`, `Base TC 9`, `-1 Guard`, `-2 Root` while on one leg), and **`Head Butt`** (`0.95× POW`, `Reach 0` Clinch only, `Base TC 5`, `+2` facial daze $\Delta_{\text{int}}$).
   - **Armed Melee (`2` Strikes — Weapon Mode Governed)**: **`Thrust`** (linear point/lunge/stab; `-1` faster `Base TC`, `+1 Guard`, `+1 Base Pen`; e.g., a **Lunge** is a `Tempo`-loaded `Thrust`, whereas a *Karambit* cannot `Thrust`), and **`Swing`** (arcing slash/cut/cleave/bludgeon; `+1` `Base TC`, `-1 Guard`, `1.25×` weapon `POW`; e.g., a *Rapier* or *Stiletto* cannot `Swing`).
3. **`Intercept` Techniques (`Block`, `Parry`, `Counter`)**:
   - **`Block`** (`Base TC 6`, `+2 Guard`, `+1 Root`): **Force + Control** hard structural frame or shield check; absorbs $\lfloor F_{\text{def}} / 2 \rfloor + \text{Weapon Block Bonus}$ incoming strike impact.
   - **`Parry`** (`Base TC 6`, `+3 Guard`): **Control + Tempo** deflection off-line; adds `+3` (plus weapon Guard bonus) to $C_{\text{def}}$, **doubles (`2×`) the recovery ticks** inflicted on the attacker when **Seizing the Initiative**, and earns a `Clean` **Riposte** Counter-Opening!
   - **`Counter`** (`Base TC 6`, `+2 Guard`, `+1 Root`): **Control + Tempo** technical reversal (*Winden* / Counter-Bind / Counter-Disarm); contests $C_{\text{def}} + T_{\text{def}} + \text{Trap Bonus}$ against an incoming `Trap` (Bind), `Disarm`, `Grab`, or `Throw` to break the bind/strip and seize a **`Clean` Reversal Opening**!
4. **`Maneuver` Techniques (`Feint`, `Dodge`, `Escape`, `Probe`, `Root`)**:
   - **`Feint`** (`Base TC 5`: `3 Decide + 2 Act`, `+1 Guard`): Uses Quick Thinking ($D_{\text{cog}}$) + `Control` + `Tempo` to fake an attack vector; each net success strips **`-2` Guard (`Control`)** from the defender and creates a **`Minor` (`1` success) or `Clean` (`2+` successes) Opening**.
   - **`Dodge`** (`Base TC 6`: `2 Decide + 4 Act`, `+1 Guard`, `-1 Root`): Uses `Tempo + Control` footwork to add $+\lfloor T_{\text{def}} / 2 \rfloor$ to attacker $\Delta_{\text{ext}}$ and contest Engagement Measure by `±1` step.
   - **`Escape`** (`Base TC 7`: `2 Decide + 5 Act`, `+1 Guard`): Uses $\max(T_{\text{def}}, F_{\text{def}}) + C_{\text{def}}$ to break a `Grab`, `Trap`, `Lock`, or ground pin and Disengage outward (`+1` step).
   - **`Probe`** (`Base TC 5`: `2 Decide + 3 Act`, `+2 Guard`, `0.35× POW`, **`0` Exertion in `Neutral`**): Brisk exploratory range-finding check ($D_{\text{cog}}$ compressed) that gauges the opponent, grants `-2` $\Delta_{\text{ext}}$, and creates a **`Minor` (`1` success) or `Clean` (`2+` successes) Opening**.
   - **`Root`** (`Base TC 6`: `1 Decide + 5 Act`, `+1 Guard`, **`+4 Root`**): Drops center of gravity (`Force + Control`), adding $+4 + \lfloor C / 2 \rfloor$ to `Effective Root` ($F + \text{MMF}$) to stuff incoming `Takedowns`, `Throws`, `Pushes`, and ground sweeps.

| Category | Technique (`CombatTechniqueId`) | Domain Availability | Reach | Base `TC` (`Decide + Act`) | `POW` Mult. | Guard / Root Mod | Primary `TCF` Interplay & Mechanical Effect |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :--- |
| **Control** | **`Grab`** *(Clinch Entry)* | Unarmed | `0–1` | **`7`** (`1 + 6`) | `0.00×` | `Guard +0`, `Root +1` | Establishes Clinch & grip; imposes `-2` $T_{\max}$ on target until `Escape`/`Push`. |
| **Control** | **`Disarm`** *(Weapon Strip)* | Unarmed & Armed | `0–2` | **`8`** (`2 + 6`) | `0.00×` | `Guard +0`, `Root +0` | Contests $C_{\text{att}} + \lfloor F_{\text{att}}/2 \rfloor$ vs. $C_{\text{def}} + F_{\text{def}}$ to strip held weapon. |
| **Control** | **`Takedown`** *(Leg Shoot / Sweep)* | Unarmed | `1–2` | **`9`** (`2 + 7`) | `0.50×` | `Guard -1`, `Root +1` | Drives $F_{\text{att}} + \Delta T + \Delta C$ vs. $\text{Root}_{\text{def}} \to$ **Prone (`+6` ticks, `-4` $T_{\max}$)**. |
| **Control** | **`Throw`** *(Kuzushi Projection)* | Unarmed | `0–1` | **`9`** (`2 + 7`) | `0.85×` | `Guard +1`, `Root +1` | Converts $\max(0, C_{\text{att}} - C_{\text{def, eff}})$ + blitz `Tempo` into throw leverage vs. `Root` $\to$ **Blunt + Prone**. |
| **Control** | **`Trap`** *(Limb / Weapon Bind)* | Unarmed & Armed | `0–2` | **`7`** (`2 + 5`) | `0.00×` | `Guard +1`, `Root +0` | Binds limb/weapon for 1 exchange; slashes target `Control` cap by $\max(1, C_{\text{att}} - C_{\text{def}})$. |
| **Control** | **`Lock`** *(Joint Lock / Choke)* | Unarmed | `0` | **`9`** (`2 + 7`) | `0.75×` | `Guard +0`, `Root +0` | Clinch/Ground submission; $C_{\text{att}}$ bypasses armor weave (`+4 Pen`) while $F_{\text{att}}$ slashes limb cap. |
| **Control** | **`Push`** *(Shove / Frame Break)* | Unarmed & Armed | `0–1` | **`7`** (`1 + 6`) | `0.25×` | `Guard +0`, `Root +1` | Contests $\text{Root}_{\text{att}} + \Delta C$ vs. $\text{Root}_{\text{def}}$; breaks Clinch (`+1..+2` Reach) or shoves. |
| **Strike** | **`Punch`** *(Jab / Cross / Hook)* | Unarmed | `1` | **`7`** (`1 + 6`) | **`1.00×`** | `Guard +0`, `Root +0` | Versatile hand strike: high `T` = fast jab (`4–5 ticks`); high `F` = knockout haymaker. |
| **Strike** | **`Elbow`** *(Close / Clinch Slash)* | Unarmed | `0–1` | **`6`** (`1 + 5`) | **`1.15×`** | `Guard +1`, `Root +0` | Compact close/clinch strike (`+1 Guard`); olecranon bone inflicts `+1` laceration/daze on head hit. |
| **Strike** | **`Knee`** *(Clinch / Step Piston)* | Unarmed | `0–1` | **`7`** (`1 + 6`) | **`1.25×`** | `Guard +0`, `Root -1` | Heavy piston strike (`+2` bonus trauma when kneeing in Clinch). |
| **Strike** | **`Kick`** *(Teep / Calf / Roundhouse)* | Unarmed | `1–2` | **`9`** (`2 + 7`) | **`1.35×`** | `Guard -1`, `Root -2` | Longest unarmed reach (`Reach 2`) & power (`1.35×`), but single-leg stance costs `-1 Guard, -2 Root`. |
| **Strike** | **`Head Butt`** *(Clinch Crown)* | Unarmed | `0` | **`5`** (`1 + 4`) | **`0.95×`** | `Guard +0`, `Root +1` | Fast Clinch-only (`Reach 0`) cranial strike; inflicts `+2` Daze $\Delta_{\text{int}}$; ignores hand traps. |
| **Strike** | **`Thrust`** *(Linear Point / Stab)* | **Armed Melee** | `Wpn` | **`Wpn - 1`** (`1 + Act`) | **`1.00×`** | `Guard +1`, `Root +0` | `-1` faster `Base TC`, `+1` centerline Guard, and `+1 Base Pen` vs. armor/gaps. |
| **Strike** | **`Swing`** *(Arcing Cut / Cleave)* | **Armed Melee** | `Wpn` | **`Wpn + 1`** (`2 + Act`) | **`1.25×`** | `Guard -1`, `Root +0` | `+1` `Base TC` and `-1 Guard`, but multiplies weapon `POW` by `1.25×` with `+1` guard-crush. |
| **Intercept** | **`Block`** *(Structural Frame)* | Unarmed & Armed | `0–4` | **`6`** (`1 + 5`) | `0.00×` | `Guard +2`, `Root +1` | Absorbs $\lfloor F_{\text{def}} / 2 \rfloor + \text{Weapon Block Bonus}$ incoming strike trauma. |
| **Intercept** | **`Parry`** *(Deflection / Riposte Setup)* | Unarmed & Armed | `0–4` | **`6`** (`2 + 4`) | `0.00×` | `Guard +3`, `Root +0` | `+3 Guard` (plus weapon Guard), **`2×` recovery ticks** on Seize Initiative, and `Clean` Riposte Opening. |
| **Intercept** | **`Counter`** *(Counter-Bind / Reversal)* | Unarmed & Armed | `0–4` | **`6`** (`2 + 4`) | `0.00×` | `Guard +2`, `Root +1` | Contests $C + T + \text{Trap Bonus}$ vs. `Trap`/`Disarm`/`Grab`/`Throw` $\to$ breaks bind & grants `Clean` Reversal. |
| **Maneuver** | **`Feint`** *(Deceptive Setup)* | Unarmed & Armed | `1–4` | **`5`** (`3 + 2`) | `0.00×` | `Guard +1`, `Root +0` | Brisk setup ($D_{\text{cog}}$ compressed); strips `-2 Guard`/hit & opens `Minor`/`Clean` *Suki*. |
| **Maneuver** | **`Dodge`** *(Evasive Slip / Pivot)* | All Domains | `0–4` | **`6`** (`2 + 4`) | `0.00×` | `Guard +1`, `Root -1` | Adds $+\lfloor T_{\text{def}} / 2 \rfloor$ to attacker $\Delta_{\text{ext}}$ and contests Engagement by `±1`. |
| **Maneuver** | **`Escape`** *(Break Clinch / Pin)* | Unarmed & Armed | `0–2` | **`7`** (`2 + 5`) | `0.00×` | `Guard +1`, `Root +0` | Contests $\max(T, F) + C$ vs. grappler to shed `Grab`/`Trap`/`Lock` & Disengage `+1` step. |
| **Maneuver** | **`Probe`** *(Range-Finding Read)* | Unarmed & Armed | `1–4` | **`5`** (`2 + 3`) | `0.35×` | `Guard +2`, `Root +0` | Brisk check (`0` Exertion in `Neutral`); creates `Minor`/`Clean` Opening for reflex cash-in. |
| **Maneuver** | **`Root`** *(Grounded Anchor)* | Unarmed & Armed | `0–4` | **`6`** (`1 + 5`) | `0.00×` | `Guard +1`, `Root +4` | Adds $+4 + \lfloor C / 2 \rfloor$ to `Effective Root` ($F + \text{MMF}$) against throws, takedowns & pushes. |

### 3.2 The Six Core Tactical Triad Allocations (`TC`, `TF`, `CF`, `Pure T/C/F`)

Once a fighter selects their **Technique** (`Punch`, `Kick`, `Thrust`, `Swing`, `Throw`, `Parry`, etc.), how they distribute $P_{\text{eff}} = T + C + F$ defines the execution archetype:

| Action Domain | **Tempo** *(Speed & Mobility)* | **Control** *(Precision & Guard)* | **Force** *(Power & Root)* |
| :--- | :--- | :--- | :--- |
| **Melee Offense** *(Strike, Control)* | Reduces Count-Up `TC`; interrupts slow wind-ups; closes/opens Reach; feints & flurries. | Targets vitals/armor gaps; secures joint locks & *Kuzushi*; maintains **Guard** against counters. | Scales strike impact (`POW`); breaks through blocks; powers throws, takedowns & shoves. |
| **Intercept Defense** *(Block, Parry)* | Reacts in time to fast strikes; powers quick parry redirections. | Parries, deflects, or traps limbs; creates `2×` counter-openings against low-Control foes. | Absorbs heavy impact on a `Block` ($\lfloor F/2 \rfloor$); **Roots** stance against charges & sweeps. |
| **Maneuver & Clinch** *(Feint, Dodge, Escape, Probe, Root)* | Powers `Dodge` evasion ($+\lfloor T/2 \rfloor$ $\Delta_{\text{ext}}$) and fast `Escape` / `Probe` footwork. | Drives `Feint` guard-stripping (`-2 Guard`/success), `Probe` reads, and `Root` stability ($+\lfloor C/2 \rfloor$). | Anchors `Root` stance ($F + \text{MMF} + 4$) and powers brute-force `Escape` breakouts. |

#### Paired Tactical Allocations (2 Primary Aspects, 1 Deliberate Vulnerability)

1. **`TC` — Tempo + Control *(Low Force — The Probe / Counter-Riposte)***:
   - *Execution*: Fast, accurate, tightly guarded strike or defensive trap, but light impact and unrooted—e.g., a boxer's weaving jab, a fencer's stop-thrust, a Muay Thai teep/calf check, or an Aikido/Wing Chun parry-and-trap.
   - *Strength*: Finishes in minimal ticks (`Low TC`), hits with high precision (`High C`), and keeps your Guard impenetrable so you cannot be countered.
   - *Vulnerability*: Deals light damage and lacks grounded mass (`Low F`); can be bulled through or clinched by a heavy opponent committing **Force**.
2. **`TF` — Tempo + Force *(Low Control — The Blitz / Lunging Rush)***:
   - *Execution*: Hitting hard and fast, but poorly guarded and imprecise—e.g., a lunging overhand, flying knee, blitzing tackle, or all-out flurry against a stunned opponent "on the ropes."
   - *Strength*: Beats slow defenders on the clock while delivering full kinetic `POW`.
   - *Vulnerability*: Leaves your **Guard** wide open (`Low C`). If a composed defender survives or parries the rush with high **Control**, they automatically **seize the initiative** and punish the exposed attacker.
3. **`CF` — Control + Force *(Low Tempo — The Finisher / Rooted Anchor)***:
   - *Execution*: Accurate, powerful, and deeply rooted/guarded, but slow on the Count-Up Clock—e.g., a planted liver hook/uppercut against an off-balance foe, a heavy Judo hip throw (*Harai Goshi*), a submission crank, or a braced two-handed weapon strike.
   - *Strength*: High accuracy, high impact/throw leverage, tight Guard, and maximum Root.
   - *Vulnerability*: High Count-Up Action Cost (`TC`) due to low **Tempo**; an agile opponent who is not pinned or stunned can interrupt it with a fast `TC` strike or step out of reach before it lands.

### 3.2 Focused Allocations (All-In Commitment)

- **Pure `T` — All-Out Tempo *(Sprint / Snap-Interrupt / Panic Retreat)***: Maximum speed and footwork to beat the clock or escape range, with zero stopping power (`Force`) and minimal structure (`Control`).
- **Pure `C` — All-Out Control *(High Shell Guard / Patient Counter-Wait)***: Sizing up the opponent, holding a tight defensive shell, and waiting purely to trap, parry, or sweep an incoming attack to steal the initiative.
- **Pure `F` — All-Out Force *(Wild Haymaker / Desperate Shove)***: Maximum physical commitment and impact, telegraphing the move (`Low Tempo`, adding wind-up ticks) and leaving yourself completely exposed (`Low Control`).

### 3.3 Active Combat Postures (`CombatPostureMode`) & Engagement

In real sparring—whether boxing, fencing, wrestling, BJJ, *Silat*, or *Dumog*—combatants rarely throw simultaneous blind swings. Instead, each fighter adopts an active **Combat Posture (`CombatPostureMode`)** that shapes their **Guard**, **Root**, **Engagement** bias (stepping closer/passing guard vs. creating space/escaping), **Exertion**, and readiness to fire a **Reflex Counter**:

- **Switching Posture**: Folded free (`0 Ticks`) into any `Maneuver` (`Probe`, `Feint`, `Dodge`, `Root`, `Escape`), or **`2 Ticks`** standalone (`1 Tick` if $D_{\text{cog}} \ge 14$ or Skill $N \ge 4$).

| Posture (`CombatPostureMode`) | Guard Mod | Root Mod | Engagement Bias (Engage / Disengage) | Attack `TC` Mod | Exertion Mod | Armed Reflex Counter | Morale Constraints |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| **`Aggressive`** *(Pressing / Smashing)* | **`-2`** | `+1` | Engage **`+2`** / Disengage `-1` | **`-1`** | **`+1`** on Strikes/Controls | No | Allowed: `High`, `Steady`, `Rage` (**Forced** in `Rage`) |
| **`Neutral`** *(Default — Probing / Framing)* | **`+1`** | `0` | `0` / `0` (**`+2`** on `Probe`/`Feint`) | `0` | `0` (**`0`** on `Probe`/`Feint`) | **Yes** *(Stop-Hit on Blitz & Naked Attack)* | Allowed: `High`, `Steady`, `Wavering` |
| **`Defensive`** *(Shelling / Buying Time)* | **`+3`** | **`+2`** | Engage `-2` / Disengage `+1` | **`+2`** | **`-1`** *(recovers `1` Mark on clean defense)* | **Yes** *(amplifies Seize Initiative & Counter)* | Allowed: `High`, `Steady`, `Wavering`, `Broken` |
| **`Disengaging`** *(Breaking Range / Scrambling)* | **`+1`** (`0` Panic) | `-1` | Engage `-3` / Disengage **`+3`** | Strikes disallowed | `0` | No | Allowed: all except `Rage` (**Forced** in `Panic`) |

```mermaid
flowchart LR
    N["<b>Neutral Posture</b><br/>Tight Guard (+1), 0-Exertion Probes<br/>Armed Reflex Counter"] -->|"Counters reckless Tick-1 lunges<br/>and Reach Blitzes"| A["<b>Aggressive Posture</b><br/>+2 Engage, -1 Attack TC<br/>Drives foes into corners or Mount"]
    A -->|"Corners & pressures shells<br/>to break passive stalls"| D["<b>Defensive Posture</b><br/>+3 Guard, +2 Root<br/>Conserves & recovers Exertion"]
    D -->|"Refuses baits & wears out<br/>patient timing traps"| N
```

- **Ground Posturing (BJJ, Wrestling, *Silat Buaya*, *Dumog*)**: The exact same four Postures govern floor exchanges:
  - **`Aggressive`** = smashing guard passes, pinning pressure, and ground-and-pound (`+2` to pass Guard $\to$ Side Control $\to$ Mount; risks diving straight into a bottom triangle, armbar, or *Buaya* sweep!).
  - **`Neutral`** = grip-fighting, framing, and setting traps (`Probe`/`Feint`/`Trap` to isolate a limb or break posture while holding an armed sweep/counter trigger).
  - **`Defensive`** = tight frames, tucked elbows, clam-shell survival (`+3` Guard, `+2` Root, recovers breath while conceding top progression unless countered).
  - **`Disengaging`** = shrimping, bridging, and technical stand-ups (`+3` Disengage to escape Mount $\to$ Guard $\to$ standing `Pocket`).

### 3.4 Probing, Openings (*Suki*) & Reflex Counters

Experienced martial artists do not pre-commit to *"I will land a knockout roundhouse kick on Tick 1."* They probe distance, watch their opponent's weight, and let **trained reflexes fire when an Opening (*Suki*) appears**:

1. **Opening Tiers (`OpeningTier`)**:
   - **`None` *(Closed / Poised)***: Opponent's Guard is intact. Launching a direct committed `Strike` or `Control` is a **Naked Attack** (`+2` $\Delta_{\text{ext}}$, `+2` Commitment Exposure, and arms the defender's Reflex Counter).
   - **`Minor` Opening** *(earned via `1` net success on `Probe`/`Feint`, winning an Engagement beat by `+2..+3`, or landing a low-exposure `TC` jab)*: Removes the Naked penalty, grants **`-1` `TC`**, and **`-2` $\Delta_{\text{ext}}$**.
   - **`Clean` Opening (*Suki*)** *(earned via `2+` net successes on `Probe`/`Feint`, winning Engagement by `+4+`, holding `GroundDominant` Top, or triggering a Reflex Counter)*: **Reflexes take over**—collapses **`TC_decide = 0`**, shaves **`-2` Total `TC`**, grants **`-4` $\Delta_{\text{ext}}$**, and **halves Commitment Exposure**!
2. **Three Reflex Counter / Stop-Hit Windows (`ReflexCounterTrigger`)**:
   - **`ReachBlitzStopHit`**: If a shorter-reach fighter attacks directly across `OuterEdge` without first winning an Engagement beat into `Pocket`, the longer fighter triggers an immediate **Stop-Hit** (`Clean` Counter-Opening, `TC_decide = 0`, `-2` `TC`) that intercepts the rush.
   - **`NakedAttackCounter`**: If an attacker throws a Naked Attack (`OpeningTier::None`) against an armed `Neutral` or `Defensive` defender and either **misses** (`Clean` Counter-Opening) **or grazes** (`net_successes == 1` with `Exposure >= 4` and `Guard_def > PostActionGuard_att` $\implies$ `Minor` Counter-Opening), the defender fires an immediate check-hook, stop-thrust, or hip-bump sweep!
   - **`OverextendedMissCounter`**: Any missed blow where `Guard_def > PostActionGuard_att` grants recovery ticks (`2×` on `Parry`) plus a `Minor` or `Clean` Counter-Opening.

---

## 4. Effective Reach ($R_{\text{eff}}$), Standing + Ground Measure & Melee Weapons (`33`-Entry Catalog)

![Silat Harimau Ground Fighting & Weapons — Dr. Budi Bandajara deflecting Alex Wen's rattan stick with a curved training karambit while executing a low sapuan floor sweep](../../assets/47_silat_harimau_ground_weapons.webp#half)

Unlike generic RPGs where weapons are differentiated only by a damage die (`1d6` vs. `1d8`), melee weapons, breaching tools, and shields in Satya (`MELEE_WEAPON_CATALOG` in `combat.rs`) have distinct **Weapon Ergonomic Families** (`WeaponErgonomicFamily` — overall grip & leverage class), **Balance Profiles** (`WeaponBalanceProfile`: `Thruster`, `Slasher`, `Chopper`, `HybridCutThrust`, `Neutral`), **Grip Modes** (`WeaponGripMode`: `OneHanded`, `TwoHanded`, `HalfSwordRicasso`), **Reach Tiers**, **Base Tick Costs (`TC`)**, **Guard / Trap / Disarm Modifiers**, **`POW` Multipliers**, and per-mode **Damage Profiles** (`Cutting`, `Impaling`, `IcepickOrFlechette`, or `Blunt`).

- **Switching Grip Mid-Fight (`WeaponGripMode`)**: Folded free (`0 Ticks`) into any `Maneuver` (`Probe`, `Feint`, `Dodge`, `Root`), or **`1 Tick`** standalone:
  - **Bastard / Hand-and-a-Half (`OneHanded` on `Katana / Miaodao` or `Bastard Longsword`)**: Leaves the off-hand free for a pistol, shield, *wakizashi*, or clinch grab at **`-0.25× POW` (`1.05×`)**, **`+1` `Base TC`**, **`-1` `Guard`**, shifting effective family to `OneHandedSwords` while keeping its `HybridCutThrust` or `Thruster` balance profile.
  - **Two-Handed Chopper Brace (`TwoHanded` on `Falchion / Chinese Dadao / Filipino Kampilan`)**: Bracing the extended pommel with the off-hand adds **`+0.15× POW` (`1.50×`)** and **`+1 Guard`**, shifting effective family to `TwoHandedSwords`.
  - **Half-Sword / Ricasso Grip (`HalfSwordRicasso` on `Bastard Longsword w/ Ricasso & Lugs`)**: Choking onto the dull ricasso behind the *Parierhaken* lugs shortens Reach (`3 -> 2`, eliminating Clinch crowding), keeps **`Thruster`** balance, upgrades `Thrust` to **`IcepickOrFlechette` (`Base Pen 4`)** for armor gaps, grants **`+1 Guard`, `+2 Trap (Bind)`, `+1 Disarm`**, and replaces `Swing` with a short **`Blunt` *Mordhau* pommel/crossguard strike (`0.95× POW`)**!

| `#` | Weapon / Shield (`MeleeWeaponId`) | Family · Balance | Reach | Base `TC` | Guard (`Block / Trap / Disarm`) | `POW` & Attack Modes (`Swing` / `Thrust`) | Mass / Operational Profile |
| :---: | :--- | :--- | :---: | :---: | :---: | :---: | :--- |
| `0` | **Unarmed (Jab / Low Kick / Clinch Knee)** | `Unarmed` · `Neutral` | `1` | `8` | `+0` | `1.00×` · `Crush` / — | `0.0 kg` · Compact blunt; targets jaw, liver shock, or calf ($-T_{\max}$). |
| `1` | **Unarmed (Haymaker / High Kick / Throw)** | `Unarmed` · `Neutral` | `1–2` | `10` | `-1` | `1.25×` · `Crush` / — | `0.0 kg` · High-commitment strike or throw vs. `Root`. |
| `2` | **Combat Knife / Tactical Dagger / Shiv** | `ShortBlades` · `HybridCutThrust` | `1` | `7` | `-1` | `1.00×` · `Cut (+2)` / `Impale (Pen 2)` | `0.35 kg` · Versatile straight blade; tendon cuts & deep thrusts. |
| `3` | **Expandable Baton / Tonfa / Club** | `SticksAndBatons` · `Neutral` | `2` | `8` | `+2` (`Trap +1`) | `1.20×` · `Crush` / `Crush (0.65×)` | `0.65 kg` · Collapsible law-enforcement shaft; wrist/clavicle fractures. |
| `4` | **Machete / Wakizashi / Tactical Blade** | `OneHandedSwords` · `Chopper` | `2–3` | `9` | `+1` | `1.15×` · `Cut (+4, Chopper BABT)` / `Impale (0.95×)` | `0.95 kg` · Forward-weighted chopping blade with secondary point. |
| `5` | **Two-Handed Staff / Spear / Shield (`Standard`)** | `PolearmsAndStaves` · `Neutral` | **`4`** | `10` | **`+3`** (`Blk +2, Trap +1`) | `1.20×` · `Crush` / `Impale (Pen 2)` | `3.40 kg` · **`Keep-Out`** (`+4` $\Delta_{\text{ext}}$ vs shorter reach). |
| `6` | **Brass Knuckles / Weighted Sap Gloves** | `Unarmed` · `Neutral` | `1` | `7` | `+0` | `1.15×` · `Crush (+1)` / — | `0.25 kg` · Concealable blunt multiplier; amplifies jaw/orbital fractures. |
| `7` | **Improvised Bottle / Brick / Mechanic Wrench** | `OneHandedHafted` · `Neutral` | `1` | `8` | `-1` | `1.10×` · `Crush (+1)` / — | `0.70 kg` · Unbalanced alley/garage impact (`Botch` shatters glass). |
| `8` | **Folding Pocket Knife / Box Cutter** | `ShortBlades` · `Neutral` | `1` | **`6`** | `-1` | `0.90×` · `Cut (+1)` / `Impale (0.75×)` | `0.12 kg` · Fast concealment utility slasher; shallow vs thick coats. |
| `9` | **Stiletto / Icepick / Narrow Armor-Gap Dirk** | `ShortBlades` · `Thruster` | `1` | **`6`** | `-1` | `0.95×` · — / **`Icepick (Pen 3)`** | `0.22 kg` · Thrust-only spike; parts Kevlar weave (`PR_Icepick`)! |
| `10` | **Tactical Tomahawk / Camp Hatchet** | `OneHandedHafted` · `Neutral` | `2` | `9` | `+0` (`Blk +1, Trap +1`) | `1.30×` · `Cut (+3, Chopper)` / `Impale (0.90×)` | `0.85 kg` · Tip-weighted hafted chopping edge + rear armor spike. |
| `11` | **Heavy Aircraft-Aluminum Flashlight / D-Cell Torch** | `SticksAndBatons` · `Neutral` | `1–2` | `8` | `+0` | `1.15×` · `Crush (+1)` / `Crush (0.65×)` | `0.85 kg` · Legal civilian club; blinding strobe flash (`+2 SIG` in dark). |
| `12` | **Aluminum Baseball Bat / Lead Pipe** | `TwoHandedHeavyHafted` · `Neutral` | `2` | `9` | `+0` (`Blk +1`) | `1.30×` · `Crush (+2)` / — | `1.10 kg` · Sweeping two-hand blunt arc; brutal `BABT` through soft armor. |
| `13` | **Hardened Steel Crowbar / Wrecking Prybar** | `TwoHandedHeavyHafted` · `Neutral` | `2` | `9` | `+1` (`Blk +1, Trap +1`) | `1.25×` · `Crush (+2)` / `Impale (0.85×)` | `1.80 kg` · Dual-use pry tool (`-2` door force) + hooked sweep. |
| `14` | **Two-Handed Sledgehammer / Fire Axe** | `TwoHandedHeavyHafted` · `Neutral` | `2–3` | `12` | `-1` (`Blk +1`) | **`1.60×`** · `Cut (+4, Chopper)` / `Crush (+4)` | `4.50 kg` · Massive inertia; shatters doors, studs, and clavicles (`BABT`). |
| `15` | **Halligan Entry & Breaching Bar** | `TwoHandedHeavyHafted` · `Neutral` | `2–3` | `11` | `+1` (`Blk +2, Trap +1`) | `1.45×` · `Crush (+3)` / `Impale (0.90×, Pen 3)` | `4.20 kg` · Firefighter fork/adze/pike leverages steel doors (`-4` pry). |
| `16` | **Katana / Miaodao (Hand-and-a-Half Curved Blade)** | `TwoHandedSwords` · `HybridCutThrust` | `3` | `9` | **`+2`** (`Blk +1, Trap +1`) | `1.30×` · `Cut (+4)` / `Impale (+3)` | `1.25 kg` · Supports **`OneHanded`** (*katate-uchi*: `1.05×`, `+1 TC`, `-1 Guard`). |
| `17` | **Heavy Kukri / Bolo Field Chopper** | `OneHandedSwords` · `Chopper` | `2` | `8` | `+0` | `1.25×` · `Cut (+3, Chopper)` / `Impale (0.85×)` | `0.75 kg` · Forward-curved chopping geometry; deep limb laceration. |
| `18` | **High-Voltage Stun Baton / Shock Prod** | `SticksAndBatons` · `Neutral` | `2` | `8` | `+1` | `1.05×` · `Crush (+2)` / `Crush (0.75×)` | `0.75 kg` · Conductive shock tip triggers `HLT` stun save (`-1` vs thick armor). |
| `19` | **Bo Staff / `1.8 m` Long Steel Rebar Pole** | `PolearmsAndStaves` · `Neutral` | `3–4` | `9` | **`+3`** (`Blk +2, Trap +1, Disarm +1`) | `1.15×` · `Crush` / `Crush (0.85×)` | `1.40 kg` · **`Keep-Out`** (`+4` $\Delta_{\text{ext}}$ vs entry) + agile two-ended sweeps. |
| `20` | **Clear Polycarbonate Riot Shield** | `Shields` · `Neutral` | `1–2` | `9` | **`+4`** (`Blk +4`) | `0.90×` · `Crush` / — | `3.20 kg` · Mobile cover (`PR 5` Edged, `PR 1` Ballistic, `BTD 4`). |
| `21` | **NIJ III/RF1 Ballistic Breacher Shield** | `Shields` · `Neutral` | `1–2` | `11` | **`+4`** (`Blk +6`) | `1.05×` · `Crush (+1)` / — | `9.80 kg` · Heavy steel/UHMWPE shield (`PR 6` Ballistic/Edged, `BTD 6`). |
| `22` | **Karambit (Curved Claw Retention Knife)** | `ShortBlades` · `Slasher` | `1` | **`6`** | `+0` (**`Trap +2, Disarm +1`**) | `0.95×` · `Cut (+2, +1 Bleed)` / **—** | `0.24 kg` · Curved retention ring; cannot `Thrust`, excels at trapping/hooking. |
| `23` | **Rattan Eskrima Stick / *La Canne* Walking Stick** | `SticksAndBatons` · `Neutral` | `2` | `7` | **`+2`** (`Trap +1, Disarm +1`) | `1.10×` · `Crush (+1)` / `Crush (0.65× punyo)` | `0.38 kg` · Ultra-fast light shaft; high-tempo wrist snaps & *punyo* jabs. |
| `24` | **1H Tactical Mace / War Hammer** | `OneHandedHafted` · `Neutral` | `2` | `9` | `+0` (`Blk +1`) | `1.35×` · `Crush (+3)` / `Impale (0.85×, Pen 2)` | `1.25 kg` · Tip-weighted steel head crushes through soft armor (`BABT`). |
| `25` | **Sabre / Scimitar / Cutlass (Slasher)** | `OneHandedSwords` · `Slasher` | `2–3` | `8` | **`+2`** (`Trap +1`) | `1.20×` · `Cut (+3, +1 Bleed)` / `Impale (+2, Pen 2)` | `0.85 kg` · Agile curved cavalry/dueling edge tuned for draw cuts. |
| `26` | **Rapier / Foil / Épée (Thrusting Blade)** | `OneHandedSwords` · `Thruster` | `3` | `7` | **`+2`** (`Trap +1, Disarm +1`) | `1.00×` · **—** / **`Icepick (Pen 3)`** | `0.95 kg` · Hilt-balanced thrust-only point; bypasses soft Kevlar weave (`PR_Icepick`). |
| `27` | **European Bastard / Longsword (w/ Ricasso & Lugs)** | `TwoHandedSwords` · `Thruster` | `3` | `9` | **`+2`** (`Blk +1, Trap +1, Disarm +1`) | `1.30×` · `Cut (+4)` / `Impale (+3)` | `1.40 kg` · Supports **`OneHanded`** AND **`HalfSwordRicasso`** (*Halbschwert*!). |
| `28` | **Chinese *Jian* / Straight Arming Sword (Thruster)** | `OneHandedSwords` · `Thruster` | `2–3` | `7` | **`+2`** (`Trap +1, Disarm +1`) | `1.10×` · `Cut (+2, Pen 1)` / `Impale (+3, Pen 2)` | `0.90 kg` · Hilt-balanced straight blade; needle point control + light perimeter cuts. |
| `29` | ***Kris* / *Keris* / *Ginunting* (Hybrid Cut-and-Thrust)** | `OneHandedSwords` · `HybridCutThrust` | `2` | `7` | `+1` (`Trap +1`) | `1.15×` · `Cut (+3, Pen 1)` / `Impale (+3, Pen 2)` | `0.75 kg` · Balanced SE Asian cut-and-thrust blade used in FMA and Silat. |
| `30` | **Falchion / Chinese *Dadao* / Filipino *Kampilan* (Chopper)** | `OneHandedSwords` · `Chopper` | `2–3` | `10` | `+1` (`Blk +1`) | **`1.35×`** · `Cut (+4, Pen 2, Chopper BABT)` / `Impale (0.85×)` | `1.35 kg` · Forward-weighted heavy blade; supports **`TwoHanded`** grip (`1.50×, +1 Guard`). |
| `31` | **Tactical / Winged Spear (Thruster Polearm)** | `PolearmsAndStaves` · `Thruster` | **`4–5`** | `9` | **`+2`** (`Blk +2, Trap +1`) | `1.25×` · `Crush (0.80×)` / `Impale (+3, Pen 3)` | `1.90 kg` · **`Keep-Out`** (`+4` $\Delta_{\text{ext}}$); point-forward corridor denial. |
| `32` | ***Naginata* / Poleaxe / Halberd (Chopper Polearm)** | `PolearmsAndStaves` · `Chopper` | **`4–5`** | `11` | **`+2`** (`Blk +2, Trap +2, Disarm +1`) | **`1.45×`** · `Cut (+4, Pen 2, Chopper BABT)` / `Impale (0.95×, Pen 2)` | `2.60 kg` · **`Keep-Out`** (`+4` $\Delta_{\text{ext}}$); cleaving polearm + hooking beak. |

> [!TIP]
> **Effective Reach ($R_{\text{eff}}$), Unified Standing + Ground Measure (`MeasureBand`) & Range-Constrained Legality**:
> 1. **True Effective Reach ($R_{\text{eff}}$)**: Stature (`HGT`) and body awareness (`KIN`) now feed directly into melee reach alongside weapon/technique tier (`compute_effective_melee_reach`):
>    $$R_{\text{eff}} = (2 \times R_{\text{tier}}) + \text{height\_reach\_edge} + \text{kin\_reach\_edge} + \text{elevation\_bonus}$$
>    where $\text{height\_reach\_edge} = \text{trunc}((\text{HGT} - 1.75\text{ m}) / 0.15\text{ m})$ and $\text{kin\_reach\_edge} = \lfloor(\text{KIN} - 10)/4\rfloor$. Thus a `1.95 m` unarmed boxer (`Punch` $R_{\text{tier}}=1 \implies R_{\text{eff}} = 3$) genuinely out-reaches a `1.60 m` boxer (`R_eff = 1`) at `OuterEdge`—**unless** the shorter boxer throws a **`Kick`** ($R_{\text{tier}}=2 \implies R_{\text{eff}} = 3$), matching that exact perimeter! Meanwhile a Reach-2 baton ($R_{\text{eff}} = 4$) still out-reaches the tall unarmed boxer, and superior `Tempo` can shave at most **half** of a Reach penalty (never erasing a `Keep-Out` spear to `0`).
> 2. **7-State Standing + Ground Measure Ladder (`MeasureBand`)**:
>    - **`OutOfMeasure`**: Out of range (`Maneuver`/`Intercept`/Ranged only; must Engage closer).
>    - **`OuterEdge` (*Maai*)**: Only strikes with $R_{\text{eff}} \ge \text{opponent outer } R_{\text{eff}}$ land cleanly; shorter strikes require winning an **Engagement** beat into `Pocket` or accepting a **`ReachBlitzStopHit`**. (`HeadButt`, `Lock`, `Elbow`, `Knee`, `Throw`, `Grab` cannot reach.)
>    - **`Pocket`**: Full standing exchange range (`HeadButt` and `Lock` require `Clinch`/Ground).
>    - **`Clinch`**: Inside chest-to-chest tie-up (`Kick` disallowed; Reach `3+` `Swing` disallowed and `Thrust` suffers `+4` $\Delta_{\text{ext}}$ crowding; `Elbow`, `Knee`, `HeadButt`, `Throw`, `Lock`, and knives dominate).
>    - **`GroundNeutral` *(Guard / Scramble / Silat Buaya)***: Standing `Kick`, `Takedown`, and Reach `3+` weapons disallowed; `Escape` can technical-stand-up to `Pocket`.
>    - **`GroundAdvantage` *(Side Control / Half-Guard / Pin)***: Top gets `-2` $\Delta_{\text{ext}}$; Bottom (`+2` $\Delta_{\text{ext}}$) is restricted to `Escape`, `Root`, `Trap`, `Grab`, `Push`, `Maneuver`/`Intercept` (or `Lock` only off a Counter-Opening).
>    - **`GroundDominant` *(Full Mount / Back Control)***: Top gets `-4` $\Delta_{\text{ext}}$ and persistent **`Clean` Opening**; Bottom (`+4` $\Delta_{\text{ext}}$) cannot strike or `Lock` until `Escape` downgrades position!
> 3. **Cornered / On the Ropes**: A cornered defender cannot `Disengage` outward from `Pocket`/`Clinch` and suffers `-2` evasive mobility.

### 4.1 Riot & Ballistic Shields (`shield_ballistic_protection`)

![Effective Reach & Ballistic Shield Standoff — Responder braced behind a polycarbonate-viewport ballistic shield facing a defender holding a hardwood staff at OuterEdge measure](../../assets/139_reach_measure_ballistic_shield_style_c.webp#half)

Actively bracing with a shield uses a **`Block`** (`Base TC 6`, adds `block_sweep_force_bonus` `+4` or `+6`!) or provides directional mobile cover (`PR_Edged / PR_Ballistic / BTD`) against attacks from your front arc:
- **Clear Polycarbonate Riot Shield (`3.20 kg`)**: Rated **`PR 5` Edged / `PR 1` Ballistic / `BTD 4`**—virtually impervious to bottles, bricks, batons, knives, and thrown projectiles during crowd control, **but perforated cleanly by firearms (`9mm`+) and heavy crossbows**.
- **NIJ III / RF1 Ballistic Breacher Shield (`9.80 kg`)**: Rated **`PR 6` Edged / `PR 6` Ballistic / `BTD 6`**—stops handgun rounds, `12-Gauge` buckshot/slugs, and standard `5.56mm` / `7.62×39mm` FMJ (`BABT` soaked cleanly by `BTD 6`), allowing one-handed *Tactical Handgun* fire through the viewport notch (`OODA` teamwork stack), while still vulnerable to armor-piercing rifle fire (`.308 M80A1`, `6.5CM`, `.338`+), grenades, and flanking (`§4.6` of `tactical_triad_and_pools.md`).

### 4.2 Cutting / Slashing, Impaling / Stabbing & Crushing / Impact Mechanics

Every landed melee attack resolves through **`resolve_melee_wound`** (`melee_damage.rs`), pairing the weapon's active mode (`Cutting`, `Impaling`, `IcepickOrFlechette`, or `Blunt`) against worn Armor (`PR` vs. `BABT`) and Satya's anatomical Hit Location tracks:

| Damage Type (`WeaponDamageType`) | Armor Interaction (`PR` vs. `BABT`) | Anatomical Trauma, Bleed & Status Profile |
| :--- | :--- | :--- |
| **`Cutting`** *(Slashing / Chopping)* | Tested vs. **`PR_Edged`**; stopped balanced cuts transfer half backface impulse (`floor(Impact/2) - BTD`), while **`heavy_chopper_babt`** weapons (axes, kukris, machetes) transfer **full** `BABT`. | **Laceration & Tendon Shear**: Penetrating hits escalate Hemorrhage by **`+1` Grade + weapon bleed bonus** (`Grade 4 Arterial` on Tier 2+ Neck, Thigh, Forearm, or Vitals), and extremity hits inflict **`-2` extra Limb Ceiling Penalty** from severed muscle/tendons. |
| **`Impaling`** *(Broad-Blade Stab)* | Tested vs. **`PR_Edged`**; stopped thrusts transfer minimal backface impulse (`floor(Impact/3) - BTD`). | **Deep Organ / Cavity Perforation**: Penetrating hits to Core/Vital zones (`Abdomen`, `Chest`, `Vital Thoracic`, `Neck`, `Head`) add **`+2` Effective Trauma**, set **Internal Organ Perforation**, and floor Hemorrhage at **`Grade 3 Visceral`** on Tier 2+ (`Grade 4` on Tier 3+ Neck/Vitals). |
| **`IcepickOrFlechette`** *(Needle Point)* | Tested vs. **`PR_Icepick`** (defeats soft Kevlar weave `PR 1`!); stopped by rigid plates (`PR 5–6`). | Same Core/Vital perforation as `Impaling` (`+2` Core Trauma), with narrow `Grade 1` superficial bleed on non-arterial limb grazes. |
| **`Blunt`** *(Crushing / Impact)* | **Never penetrates** (`0` Pen, `Grade 0` bleed except `Grade 1` scalp split on Tier 2+ Head); transfers **full** kinetic impact into **`BABT = max(0, Impact - BTD)`**, punishing soft vests (`BTD 1–2`). | **Fracture & Neurogenic Shock**: Tier 2+ hits add **`+1` Wound Shock** and trigger **Fracture / Dislocation** risk, plus **`Dazed` / `Stunned`** (Head), **`Nausea` / `Winded`** (Gut/Liver), **`Disarm` check** (Wrist), or **`Prone` check** (Knee). |

### 4.3 Pillar-Driven Martial Style Builder, Weapon Ergonomic Familiarity & `N = 1..3` Curricula

Instead of a closed list of styles, redundant weapon-skill taxes, or flat bucket prices that charge upright *Kali/Eskrima* the same as ground-trained *Silat Harimau*, Satya promotes the **6 Training Pillars** directly to `Tier 1, Diff 2` (`1.25x` SP) Tree 5 skills under *Balance & Footwork* (`N >= 1`), paired with **9 Weapon Ergonomic Families × 5 Balance Profiles** and **17 Canonical Curriculum Presets** (`MartialStyleDefinition` / `build_martial_style`):

1. **The 6 Training Pillar Skills (`StylePillarId` $\leftrightarrow$ Tree 5 Skills, each `Diff 2`)**:
   - **`HandStriking`** (`hand_striking`, `SPD/KIN`) — `Core (N=1)`: `Punch`, `Block`, `Dodge`, `Probe` · `Mastery (N=2)`: `Parry`, `Feint`, `Elbow`
   - **`KickingFullLimb`** (`kicking_full_limb`, `SPD/KIN`) — `Core (N=1)`: `Kick`, `Block`, `Dodge`, `Probe` · `Mastery (N=2)`: `Knee`, `Elbow`, `Root`
   - **`ClinchAndThrows`** (`clinch_and_throws`, `FOR/KIN`) — `Core (N=1)`: `Grab`, `Push`, `Takedown`, `Root`, `Escape` · `Mastery (N=2)`: `Throw`, `Feint`, `HeadButt`
   - **`GroundFighting`** (`ground_fighting`, `KIN/FOR`) — `Core (N=1)`: `Grab`, `Escape`, `Root`, `Lock` · `Mastery (N=2)`: `Trap`, `Takedown`, `Feint` · **Sets `ground_trained = true` at `N >= 1`**, waiving the `-4` Prone `Tempo Cap` penalty in `GroundNeutral`/`GroundAdvantage`
   - **`TrappingAndCounters`** (`trapping_and_counters`, `KIN/DEX`) — `Core (N=1)`: `Parry`, `Trap`, `Probe` · `Mastery (N=2)`: `Counter`, `Disarm`, `Feint`
   - **`ArmedWeaponry`** (`armed_melee_weaponry`, `SPD/DEX`) — `Core (N=1)`: `Thrust`, `Swing`, `Block`, `Parry`, `Probe`, `Dodge` · `Mastery (N=2)`: `Feint`, `Trap`, `Counter`, `Disarm`, `Push`, `Root` · Grants trained `WeaponErgonomicFamily` classes
2. **Direct Pillar Advancement & Curriculum Templates (`N = 1..3`)**:
   - **Pay Strictly for the Pillars You Train**: When advancing individual Pillar skills (`evaluate_pillar_skills_access`), `Core` techniques unlock at Pillar **`N = 1`** and `Mastery` techniques at Pillar **`N = 2`** (a specialist can focus SP into `Armed Weaponry N=3` while keeping `Hand Striking N=1`).
   - **Curriculum Templates (`MartialStyleId` / `MartialStyleDefinition`)**: Presets act as doctrine templates recommending **Primary** (`N = 2` target, `3` pts), **Secondary** (`N = 1` target, `2` pts), and **Tertiary** (`1` pt) pillar ratios, trained weapon families (`1st` family free with `ArmedWeaponry`, additional families unlocked as you broaden training), and up to **`2`** signature `N = 1` technique promotions (e.g., Judo `Throw`, Muay Thai `Knee`/`Punch`).
3. **2-Axis Weapon Familiarity (`WeaponErgonomicFamily` × `WeaponBalanceProfile` via `evaluate_weapon_familiarity`)**:
   Swords (`OneHandedSwords`, `TwoHandedSwords`), Polearms/Staves (`PolearmsAndStaves`), and Short Blades (`ShortBlades`) carry a sub-family balance profile (**`Thruster`**, **`Slasher`**, **`Chopper`**, **`HybridCutThrust`**, or **`Neutral`**), while `SticksAndBatons`, `OneHandedHafted`, `TwoHandedHeavyHafted`, `Shields`, and `Unarmed` remain **`Neutral`**:
   - **`Trained`**: Same family **and** trained balance profile (or any balance in a trained family at **`N >= 3`** when `broad_family_mastery_at_n3 = true`): **`0` penalty**.
   - **`BalanceShift`**: Same trained family with an unfamiliar balance profile while `N < 3` (or at all `N` for narrow sport styles where `broad_family_mastery_at_n3 = false`, such as Foil/Épée, Sabre, or Kendo): **`+1` $\Delta_{\text{ext}}$** (plus **`+1` `TC_act`** if either the trained focus or wielded blade is a forward-heavy **`Chopper`**). For example, a Sabre fencer (`Slasher`) picking up a Foil (`Thruster`), an `N = 1` FMA practitioner trained on a balanced *Kris* (`HybridCutThrust`) grabbing a *Kampilan* (`Chopper`), or an `N = 1` Silat staff fighter picking up a Spear (`Thruster`) or *Naginata* (`Chopper`) incurs `BalanceShift` until FMA/Silat/HEMA reach `N = 3`!
   - **`ErgonomicCousin` Family** (`+2` $\Delta_{\text{ext}}$, `+1` `TC_act`): `ShortBlades` $\leftrightarrow$ `OneHandedSwords`; `SticksAndBatons` $\leftrightarrow$ `OneHandedSwords` / `OneHandedHafted`; `OneHandedHafted` $\leftrightarrow$ `TwoHandedHeavyHafted` / `OneHandedSwords`; `OneHandedSwords` $\leftrightarrow$ `TwoHandedSwords`; `TwoHandedSwords` / `TwoHandedHeavyHafted` $\leftrightarrow$ `PolearmsAndStaves`.
   - **`Foreign` Balance Class**: **`+4` $\Delta_{\text{ext}}$, `+2` `TC_decide`, `+1` Commitment Exposure**.
4. **In-Curriculum vs. Improvised vs. Locked**:
   - **Basic Physical Moves Out-of-Style / Below `N`**: Allowed as **Improvised** (`+4` $\Delta_{\text{ext}}$, `+2` `TC_decide`, `+2` Exposure).
   - **Technical Mastery Moves** (`Parry`, `Counter`, `Feint`, `Throw`, `Trap`, `Lock`, `Disarm`): **Hard Technical Gate (`Locked`)** without curriculum access at the required `N`.

| Martial Style (`MartialStyleId`) | Lead Pillar Skill (Total Pillars) | Primary (`N=1` Core) | Secondary (`N=2` Core) / Tertiary | Trained Weapon Families & Balance Focus (`N>=3` Broad?) | Ground Trained |
| :--- | :--- | :--- | :--- | :--- | :---: |
| **`BrawlingStreet`** | *Brawling* (`TAL`, 3) | `HandStriking`, `ClinchAndThrows` (`HeadButt` @ `N=1`) | `KickingFullLimb` (`T`, excl. `Parry`/`Feint`/`Throw`) | `Unarmed` (`—`) | No |
| **`Boxing`** | *Hand Striking* (2) | `HandStriking` | `TrappingAndCounters` (excl. `Elbow`/`Disarm`) | `Unarmed` (`—`) | No |
| **`KarateTaekwondo`** | *Kicking & Full-Limb* (2) | `KickingFullLimb`, `HandStriking` | — | `Unarmed` (`—`) | No |
| **`MuayThaiKickboxing`** | *Kicking & Full-Limb* (3) | `KickingFullLimb` (`Punch`, `Knee` @ `N=1`) | `HandStriking`, `ClinchAndThrows` | `Unarmed` (`—`) | No |
| **`SavateLaCanne`** | *Kicking & Full-Limb* (3) | `KickingFullLimb`, `HandStriking` | `ArmedWeaponry` (excl. `Elbow`/`Knee`) | `Unarmed`, `SticksAndBatons`, `ShortBlades` (`HybridCutThrust`, `N>=3`) | No |
| **`WrestlingFolkstyleGreco`** | *Standing Clinch & Throws* (2) | `ClinchAndThrows` | `GroundFighting` (excl. `Lock`/`HeadButt`) | `Unarmed` (`—`) | **Yes** |
| **`JudoSambo`** | *Standing Clinch & Throws* (2) | `ClinchAndThrows` (`Throw` @ `N=1`) | `GroundFighting` (excl. `HeadButt`) | `Unarmed` (`—`) | **Yes** |
| **`BrazilianJiuJitsu`** | *Ground Fighting* (2) | `GroundFighting` | `ClinchAndThrows` (excl. `HeadButt`) | `Unarmed` (`—`) | **Yes** |
| **`DumogFilipinoGrappling`** | *Standing Clinch & Throws* (3) | `ClinchAndThrows` | `TrappingAndCounters`, `GroundFighting` | `Unarmed` (`—`) | **Yes** |
| **`KaliEskrimaFma`** | *Armed Weaponry* (3) | `ArmedWeaponry` | `TrappingAndCounters`, `HandStriking` | `Unarmed`, `SticksAndBatons`, `ShortBlades` (`Hybrid`), `OneHandedSwords` (`Hybrid`, `N>=3`) | No |
| **`SilatUpright`** *(Cimande/Setia Hati)* | *Hand Striking* (4) | `HandStriking`, `ArmedWeaponry` | `TrappingAndCounters`, `KickingFullLimb` (`T`) | `Unarmed`, `ShortBlades` (`Slasher`), `OneHandedSwords` (`Hybrid`), `PolearmsAndStaves` (`Neutral`, `N>=3`) | No |
| **`SilatHarimauBuaya`** | *Hand Striking* (4) | `HandStriking`, `ArmedWeaponry` | `GroundFighting`, `TrappingAndCounters` (`T`) | `Unarmed`, `ShortBlades` (`Slasher`), `OneHandedSwords` (`Hybrid`), `PolearmsAndStaves` (`Neutral`, `N>=3`) | **Yes** |
| **`FencingClassicalSport`** *(Foil / Épée)* | *Armed Weaponry* (2) | `ArmedWeaponry` (**Weapons-Only**) | `TrappingAndCounters` | `OneHandedSwords` (`Thruster` only — narrow) | No |
| **`FencingSabre`** | *Armed Weaponry* (2) | `ArmedWeaponry` (**Weapons-Only**) | `TrappingAndCounters` | `OneHandedSwords` (`Slasher` only — narrow) | No |
| **`KendoKenjutsu`** | *Armed Weaponry* (2) | `ArmedWeaponry` (**Weapons-Only**) | `TrappingAndCounters` | `TwoHandedSwords` (`HybridCutThrust` only — narrow) | No |
| **`HemaLongswordRingen`** | *Armed Weaponry* (3) | `ArmedWeaponry` | `ClinchAndThrows`, `TrappingAndCounters` | `Unarmed`, `ShortBlades` (`Hybrid`), `TwoHandedSwords` (`Thruster`, `N>=3`) | No |
| **`MmaCqcHybrid`** | *Hand Striking* (5) | `HandStriking`, `ClinchAndThrows` (`Kick` @ `N=1`) | `KickingFullLimb`, `GroundFighting`, `ArmedWeaponry` (`T`) | `Unarmed`, `ShortBlades` (`Hybrid`, `N>=3`) | **Yes** |

---

## 5. Worked Play Examples

For step-by-step table dialogue, exact `2d20xN` dice math, and a full `Tick 0` $\to$ `Tick 44` battlemap play-through demonstrating **Envelope & Fill**, **Martial Style Curriculum gates** (`Unlocked` / `Improvised` / `Locked`), **Effective Reach ($R_{\text{eff}}$)**, the **Standing + Ground Measure ladder**, **Combat Postures**, **Probing for *Suki* Openings**, **Commitment Exposure & Reflex Counters**, **`Parry` Seizing the Initiative**, ***Kuzushi* `Throw` into Ground Measure**, and **Exertion / Fatigue**, see **[Guide 05: Close-Quarters Melee & The Tactical Triad](../../ttrpg-examples/05-melee-and-tactical-triad.md)**.
