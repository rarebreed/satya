# Guide 05: Close-Quarters Melee & The Tactical Triad (`Tempo · Control · Force`)

> **Reference Chapters**: [Combat Architecture, Tactical Triad & Pools](../ttrpg/05-combat/tactical_triad_and_pools.md) · [Melee Combat & Close-Quarters Tactics](../ttrpg/05-combat/melee_combat.md) · [Hierarchical Skill Trees 5–8 (Combat & Martial Styles)](../ttrpg/03-character/skills_trees_tactical_and_social.md#36-tree-5-combat--unarmed-melee-firearms--heavy-ordnance-combat-athletic-technical)

---

## 1. Scene Opening: Nose-to-Nose in the Concrete Stairwell

![Stairwell Standoff — Mateo in Neutral guard facing burly security supervisor Kovacs with his steel baton while Linnea clutches the cold-storage cartridge above](../assets/166_stairwell_nose_to_nose_style_c.webp)

Linnea clutches the cold-storage cartridge against her chest as the crew pushes through the stairwell fire door toward the underground garage.

Halfway down the concrete landing stands **Kovacs**, a tall, broad-shouldered *Translucent* night-shift supervisor (`1.90 m`, `91 kg`), blocking the iron handrail with a heavy **expandable steel baton (`Reach 2`)** held forward at his side. He sees three silhouettes in the stairwell red glow and slams his hand onto the security lock behind him.

Sam immediately reaches for Mateo's holster. "I pull my `9mm` and shoot him!"

"Hold on," Elena whispers urgently, pointing to the concrete ceiling. "Fire an unsuppressed gunshot inside an echo-chamber concrete stairwell and every security unit on the block hears it—plus your `Heat 2` jumps straight to a police tactical manhunt!"

"Good catch," Maya nods. "And Kovacs isn't pulling a pistol either—he wants to drop Mateo cleanly before backup unlocks the lower door. Sam, instead of trading static 'I swing, you swing' turns, let's walk through *Satya*'s full melee system right here at **`OuterEdge` (*Maai*)**: **Style Curricula**, **Effective Reach**, **Combat Postures**, **Probing for *Suki* Openings**, **Commitment Exposure**, and the **Tactical Triad (`Tempo`, `Control`, `Force`)**."

---

## 2. Demystifying "Envelope & Fill" (Setup Takes 60 Seconds)

Sam blinks at the combat section of his sheet. "Wait—do I have to calculate `P_base` from scratch before every single punch?"

"No!" Maya laughs. "You compute your **Envelope** *once* at Session Zero and write it at the top of your scratchpad. It only changes if you get tired or wounded."

Let's watch Sam verify **Mateo Vance's** primary Striking Envelope (**[Hand Striking](../ttrpg/03-character/skills_trees_tactical_and_social.md#36-tree-5-combat--unarmed-melee-firearms--heavy-ordnance-combat-athletic-technical "Hand Striking — Tree 5 Pillar skill for boxing, elbows, and close-in hand defense") `N = 3`**, alongside *Kicking & Full-Limb* `N = 2`, both governed by **Speed / Kinesthesis**, `HGT = 1.78 m`, `MAS = 77 kg`):

1. **Skill Controller ($C_{\text{skill}}$)**:
   $$C_{\text{skill}} = \left\lfloor \frac{\text{SPD } 14 + \text{KIN } 12}{2} \right\rfloor = \mathbf{13}$$
2. **Combat Readiness ($C_{\text{combat}}$)**: Average $C_{\text{skill}}$ with Mateo's **[OODA](../ttrpg/02-core-mechanics/action_economy_and_ooda.md "Observe, Orient, Decide, Act — reaction score setting how fast you enter and pivot") (`12`)**:
   $$C_{\text{combat}} = \left\lfloor \frac{13 + 12}{2} \right\rfloor = \mathbf{12}$$
3. **Base Tactical Pool ($P_{\text{base}}$)** ("Your **Fill**") & **Neutral Baseline ($B$)**:
   $$P_{\text{base}} = C_{\text{combat}} + (3 \times N) = 12 + (3 \times 3) = \mathbf{21\text{ points}}$$
   $$B = \left\lfloor \frac{P_{\text{base}}}{3} \right\rfloor = \left\lfloor \frac{21}{3} \right\rfloor = \mathbf{7\text{ per aspect}}$$
   *(At fresh baseline—zero Fatigue, zero Wound Shock, `Steady` morale—your Effective Pool stays **$P_{\text{eff}} = 21$**).*
4. **Aspect Ceilings** ("Your **Envelope**"):
   - **Tempo Cap ($T_{\max}$)**: `SPD` = **`14`**
   - **Control Cap ($C_{\max}$)**: `max(KIN 12, DEX 13)` = **`13`**
   - **Force Cap ($F_{\max}$)**: `FOR` = **`11`**
5. **Derived Physical Benchmarks**:
   - **Striking Power ([POW](../ttrpg/03-character/characteristics_and_aptitudes.md "Power — striking impact factor: (Force × Speed) / 10"))**: $(\text{FOR } 11 \times \text{SPD } 14) / 10 = \mathbf{15.4}$
   - **Rooted Momentum ([MMF](../ttrpg/05-combat/melee_combat.md "Rooted Momentum Factor — weight-adjusted stability against throws and shoves"))**: $(77\text{ kg} / 70\text{ kg}) \times 14 = \mathbf{15.4}$
   - **Fatigue Threshold ([FT](../ttrpg/05-combat/tactical_triad_and_pools.md "Fatigue Threshold — exertion marks before Fatigue sets in"))**: $\text{FIT } 12 + \lfloor \text{DIS } 11 / 2 \rfloor = \mathbf{17}$
   - **Quick Thinking ([D_cog](../ttrpg/02-core-mechanics/action_economy_and_ooda.md "Quick Thinking — average of highest Analysis/Creativity and Focus, shaving Decide Ticks"))**: $\lfloor(\text{ANA } 13 + \text{FOC } 12) / 2\rfloor = \mathbf{12}$

*(Mateo also cross-trained **Standing Clinch & Throws `N = 2`** [`FOR 11 / KIN 12 -> C_skill = 11`, `C_combat = 11`, **`P_base = 17`**, **`B = 5`**, `TN_P = 20`] plus **Ground Fighting & Submissions `N = 1`** under his *Wrestling* curriculum, granting him the **Ground Trained** perk whenever he switches to dedicated grappling.)*

Behind her screen, Maya writes down **Kovacs** (**[Armed Weaponry](../ttrpg/03-character/skills_trees_tactical_and_social.md#36-tree-5-combat--unarmed-melee-firearms--heavy-ordnance-combat-athletic-technical "Armed Weaponry — Tree 5 Pillar skill covering blades, sticks, batons, and polearms") `N = 2`**, `SPD 10 / DEX 14 -> C_skill = 12`, `OODA 10 -> C_combat = 11`, **`P_base = 17`**, **`B = 5`**, Ceilings **`T_max 10 / C_max 14 / F_max 14`**, `POW = 14.0`, `MMF = 13.0`, `FT = 16`, `DIS 10`, `AGG 15`, `EGO 14`, `HGT = 1.90 m`, `MAS = 91 kg`).

---

### 2.1 The 6 Training Pillar Skills, Style Curricula & Technique Gates

Before picking a move, Sam asks a smart question: "Wait—can Mateo just throw a flying armbar (`Lock`) or strip Kovacs's baton (`Disarm`) whenever he wants?"

"Not automatically," Maya answers, tapping the **[Tree 5 Combat Skill Table](../ttrpg/03-character/skills_trees_tactical_and_social.md#36-tree-5-combat--unarmed-melee-firearms--heavy-ordnance-combat-athletic-technical)** and the **[6-Pillar Style Builder & 17-Preset Matrix](../ttrpg/05-combat/melee_combat.md#43-pillar-driven-martial-style-builder-weapon-ergonomic-familiarity--n--13-curricula)**. "In *Satya*, melee training isn't a single generic 'Martial Arts' bucket—instead, Tree 5 splits into **6 Training Pillar Skills** (`Tier 1`, `Difficulty 2`, all branching directly off *Balance & Footwork* `N >= 1` with zero *Brawling* tax), so you **pay strictly for the aspects you actually train**:"

1. **Hand Striking** (`SPD/KIN`) — `N=1` Core: `Punch`, `Block`, `Dodge`, `Probe` · `N=2` Mastery: `Parry`, `Feint`, `Elbow`
2. **Kicking & Full-Limb** (`SPD/KIN`) — `N=1` Core: `Kick`, `Block`, `Dodge`, `Probe` · `N=2` Mastery: `Knee`, `Elbow`, `Root`
3. **Standing Clinch & Throws** (`FOR/KIN`) — `N=1` Core: `Grab`, `Push`, `Takedown`, `Root`, `Escape` · `N=2` Mastery: `Throw`, `Feint`, `HeadButt`
4. **Ground Fighting & Submissions** (`KIN/FOR`) — `N=1` Core: `Grab`, `Escape`, `Root`, `Lock` *(plus **Ground Trained** on Day 1!)* · `N=2` Mastery: `Trap`, `Takedown`, `Feint`
5. **Trapping, Binds & Counters** (`KIN/DEX`) — `N=1` Core: `Parry`, `Trap`, `Probe` · `N=2` Mastery: `Counter`, `Disarm`, `Feint`
6. **Armed Weaponry** (`SPD/DEX`) — `N=1` Core: `Thrust`, `Swing`, `Block`, `Parry`, `Probe`, `Dodge` · `N=2` Mastery: `Feint`, `Trap`, `Counter`, `Disarm`, `Push`, `Root` *(plus trained weapon families)*

"Each of the **17 canonical Martial Style Curricula**—or a custom style you build—picks which Pillars, weapon families, and signature Day-1 (`N = 1`) moves your art emphasizes," Maya adds. "A pure *Boxer* only pays for `2` pillars (*Hand Striking* + *Trapping*), upright *Kali/Eskrima* pays for `3` (*Armed Weaponry*, *Trapping*, *Hand Striking*) with **zero** grappling cost, and an *MMA / CQC* fighter pays for `5`. Any move you try is one of three tiers:"

- **`Unlocked`**: In your trained Pillars/style at the required rank—clean, full-speed execution (`0` penalty), and at `N >= 4` / `N >= 6` you start compressing decision ticks too (once past any unblooded `CUF 0–1` shock gate).
- **`Improvised` (`+4 Δ_ext`, `+2 TC_decide`, `+2 Commitment Exposure`)**: Basic physical moves outside your trained Pillars or above your rank (`Punch`, `Kick`, `Elbow`, `Knee`, `HeadButt`, `Grab`, `Push`, `Takedown`, `Block`, `Dodge`, `Escape`, `Root`, `Probe`, `Thrust`, `Swing`) can still be attempted clumsily—but you telegraph the wind-up and expose your chin.
- **`Locked` (Hard Technical Gate)**: Technical mastery moves—**`Parry`**, **`Counter`**, **`Feint`**, **`Throw`**, **`Trap`**, **`Lock`**, and **`Disarm`**—*cannot be improvised* without training a Pillar/curriculum that grants them at the required `N`.

Here is how the 6-Pillar trees shape the stairwell matchup:

- **Mateo** *(Cross-trained *Muay Thai* + *Wrestling* + street boxing)*:
  - ***Muay Thai* Curriculum** (*Hand Striking* `N = 3`, *Kicking & Full-Limb* `N = 2`): Unlocks `Punch`, `Knee`, `Kick`, `Block`, `Dodge`, `Probe` (`N=1`) and `Parry`, `Feint`, `Elbow`, `Root` (`N=2`).
  - ***Wrestling* Curriculum** (*Standing Clinch & Throws* `N = 2`, *Ground Fighting* `N = 1`): Unlocks `Grab`, `Takedown`, `Push`, `Root`, `Escape` (`N=1`) and `Throw`, `Feint`, `HeadButt` (`N=2`), while `Ground Fighting N = 1` grants the **`Ground Trained`** perk (waives the `-4` Prone `Tempo Cap` penalty in `GroundNeutral` and `GroundAdvantage`, though the *Wrestling* curriculum omits `Lock`).
  - **Universal *Brawling* (`N = 2`)**: Reinforces `HeadButt`.
  - *Still **`Locked`** for Mateo*: **`Disarm`** and **`Counter`** (require *Trapping, Binds & Counters* `N = 2` or *Armed Weaponry* `N = 2`) and **`Lock`** (requires a submission *Ground Fighting* curriculum such as *BJJ* `N = 1` or *Judo / Dumog / Silat Harimau / MMA* `N = 2`).
- **Kovacs** *(Custom *SecOps Baton & Shield* style + street brawling)*:
  - ***SecOps Baton & Shield* Curriculum** (*Armed Weaponry* `N = 2`, trained in *Sticks & Batons* and *Shields* at `Neutral` balance): Unlocks `Thrust`, `Swing`, `Block`, `Parry`, `Probe`, `Dodge` (`N=1`) and `Feint`, `Trap`, `Counter`, `Disarm`, `Push`, `Root` (`N=2`), plus universal *Brawling* (`N = 2`). **Zero *Ground Fighting* (`Not Ground Trained`)!**
- **Linnea** *(Zero Pillar training — universal *Brawling* `N = 1` & *Balance & Footwork* `N = 1`)*:
  - Cleanly knows `Grab`, `Push`, `Takedown`, `Root`, `Escape`, `Punch`, `HeadButt`, `Block`, `Dodge`, `Probe`. If Linnea ever tries a `Kick`, she eats the **`Improvised`** penalty (`+4 Δ_ext`, `+2 TC_decide`, `+2 Exposure`), and `Parry` or `Throw` are **`Locked`**.

*(**2-Axis Weapon Familiarity — Weapon Family × Balance Profile**: Armed styles also track what blade/haft balance they trained—`Thruster`, `Slasher`, `Chopper`, `HybridCutThrust`, or `Neutral`. Picking up an unfamiliar balance inside a trained family incurs **`Balance Shift`** [`+1 Δ_ext`, plus `+1 TC_act` when shifting to/from a forward-heavy `Chopper`], waived at **`N >= 3`** in broad arts like FMA, Silat, HEMA, Savate, and MMA/CQC while remaining permanent in narrow sport styles like Foil/Épée, Sabre, and Kendo; adjacent families trigger **`Ergonomic Cousin`** [`+2 Δ_ext`, `+1 TC_act`], and unrelated classes trigger **`Foreign`** [`+4 Δ_ext`, `+2 TC_decide`, `+1 Exposure`].)*

---

### 2.2 Effective Reach ($R_{\text{eff}}$), Measure Ladder, Combat Postures & Commitment Exposure

Maya draws a seven-step line across the scratchpad. "Forget 'everyone starts 5 feet apart.' Here are the **four rules** that turn melee into real fencing, boxing, and grappling:"

1. **Effective Reach ($R_{\text{eff}}$)**: Height (`HGT`), body awareness (`KIN`), and elevation feed straight into reach:
   $$R_{\text{eff}} = (2 \times R_{\text{tier}}) + \text{height\_reach\_edge} + \text{kin\_reach\_edge} + \text{elevation\_bonus}$$
   where $\text{height\_reach\_edge} = \text{trunc}((\text{HGT} - 1.75\text{ m}) / 0.15\text{ m})$ and $\text{kin\_reach\_edge} = \lfloor(\text{KIN} - 10)/4\rfloor$.
   - **Kovacs** (`1.90 m -> +1 HGT`, `KIN 11 -> 0`) holding an expandable baton (`Reach 2`): **$R_{\text{eff}} = 2(2) + 1 + 0 = \mathbf{5}$**.
   - **Mateo** (`1.78 m -> 0 HGT`, `KIN 12 -> 0`): `Punch` (`Reach 1`) gives **$R_{\text{eff}} = \mathbf{2}$**, while a `Kick` (`Reach 2`) reaches **$R_{\text{eff}} = \mathbf{4}$**.
2. **7-State Standing + Ground Measure Ladder (`MeasureBand`)**: Every melee pair sits on one shared rung:
   `OutOfMeasure` $\leftrightarrow$ **`OuterEdge` (*Maai*)** $\leftrightarrow$ **`Pocket`** $\leftrightarrow$ **`Clinch`** $\leftrightarrow$ **`GroundNeutral`** *(Guard / Scramble)* $\leftrightarrow$ **`GroundAdvantage`** *(Side Control / Pin)* $\leftrightarrow$ **`GroundDominant`** *(Full Mount / Back Control)*.
3. **Active Combat Postures (`CombatPostureMode`)**: Fighters don't swing blindly—they adopt one of four Postures (folded **free (`0 Ticks`)** into any `Maneuver`, or **`2 Ticks`** standalone, `1 Tick` if $D_{\text{cog}} \ge 14$ or $N \ge 4$):
   - **`Neutral`** *(Mateo's starting stance)*: `+1 Guard`, `+2 Probe/Feint` Engagement, **`0` Exertion** on `Probe`/`Feint`, and holds an **Armed Reflex Counter**.
   - **`Aggressive`** *(Kovacs's starting stance)*: `+2 Engage`, `-1 Attack TC`, `+1 Root`, **`-2 Guard`**, **`+1` Exertion** on Strikes/Controls, and **no Reflex Counter** *(forced in `Rage`)*.
   - **`Defensive`**: `+3 Guard`, `+2 Root`, `+2 Attack TC`, **`-1` Exertion** *(recovers `1` Mark on clean defense)*, and holds an **Armed Reflex Counter**.
   - **`Disengaging`**: `+3 Disengage`, `+1 Guard` (`0` in `Panic`), `-1 Root`, strikes disallowed *(forced in `Panic`)*.
4. **Technique (*What*) vs. Triad (*How*) & Commitment Exposure**:
   Every exchange splits into **two choices**—picking your **`CombatTechniqueId`** (`Punch`, `Probe`, `Parry`, `Throw`, `Swing`, etc., which sets `Base TC = TC_decide + TC_act`, `POW` multiplier, and `BaseCommit`) and splitting $P_{\text{eff}}$ across **`T / C / F`**:
   $$\text{Exposure} = \text{BaseCommit}(\text{Tech}) + \max(0,\; F - B) + \Delta_{\text{naked}} \qquad (\text{halved on }\texttt{Clean}\text{ Opening; }\mathbf{0}\text{ for Intercept/Maneuver})$$
   $$\text{Post-Action Guard} = \max\big(0,\; C + \text{Guard}_{\text{tech}} + \text{Guard}_{\text{wpn}} + \text{Guard}_{\text{posture}} - \text{Exposure}\big)$$
   That single equation stops "high-`Control` haymakers" from granting free defense: offensive `Control` helps you *land*, while overcommitting `Force` (`F > B`) or swinging **Naked** (`+2` $\Delta_{\text{naked}}$ with `OpeningTier::None` against a poised defender) strips your `Post-Action Guard` toward **`0`**!

> [!TIP]
> **GM Coaching — Secret Simultaneous Allocation**
> In a duel, both the player and the GM privately scribble three numbers (`T / C / F`) on scrap paper (or click three sliders in the [CARPG](../ttrpg/SUMMARY.md "Computer-Assisted Roleplaying Game — optional digital companion")) before flipping them over on the Tick clock! That single habit creates thrilling mind-games: *"Is he probing calmly in `Neutral`, or throwing an `Aggressive` haymaker whose `Post-Action Guard` collapses to `0`?"*

---

## 3. Four Stairwell Exchanges (Every Melee Rule in Action)

Maya drops the red bead (`Mateo`: `OODA 12 -> Tick 3`, **`Neutral`**) and a black bead (`Kovacs`: `OODA 10 -> Tick 5`, **`Aggressive`**) onto the paper Tick strip at **`OuterEdge` (*Maai*)**. Linnea and Amara hold the upper stair landing clear of Kovacs's baton arc.

### 3.1 Exchange 1: Probing at `OuterEdge`, *Suki* (`Clean` Opening) & Commitment Exposure Collapse

![Three-Tick Interrupt Jab — Mateo stepping inside Kovacs's cocked baton wind-up to land a crisp left jab onto his chin](../assets/167_three_tick_interrupt_jab_style_c.webp)

Sam eyeballs Kovacs's baton (`R_eff = 5`) from the steps. "Can I just sprint in and throw a knockout `Punch` (`R_eff = 2`) right on `Tick 3`?"

"You *can* try," Maya smiles, "but at `OuterEdge` your shorter `Punch` (`2 < 5`) triggers a **`ReachBlitzStopHit`**—Kovacs gets an immediate interrupting `Clean` Counter-Opening (`TC_decide = 0`, `-2 TC`) straight onto your jaw before your fist arrives, and `Elbow`/`Knee`/`Grab`/`Throw` can't even reach from `OuterEdge`! What do trained boxers actually do at the edge of range?"

"Snap a **Probe**!" Sam grins.

- **Tick 3 (Mateo — `Neutral` `Probe` at `OuterEdge`)**:
  - `Probe` (`Base TC 5`: `2 Decide + 3 Act`, `Guard +2`, `0.35× POW`, **`BaseCommit 0`**) is `Unlocked` via *Hand Striking* `N = 1` and costs **`0` Exertion Marks** in `Neutral` (as long as `Tempo` and `Force` stay at or below `75%` of cap).
  - Sam allocates **`8 Tempo / 11 Control / 2 Force`** (`8 + 11 + 2 = 21`).
  - Quick Thinking ($D_{\text{cog}} = 12 \implies \Delta\text{TC}_{\text{decide}} = -1$) trims `Decide` from `2 -> 1`, and `Tempo 8 - B 7 = +1` trims `Act` from `3 -> 2`:
    $$\text{Effective TC} = \max(2,\; 1 + 2) = \mathbf{3\text{ Ticks}}\text{ (`Tick 3 -> Tick 6`)}$$
  - **`Post-Action Guard`**: `11 (C) + 2 (Probe) + 1 (Neutral) - 0 (Exposure) =` **`14`**!
  - Sam rolls `3` pairs (`TN_P = 18`) against Kovacs's awkward baton check (`2` net successes vs. `0`): Mateo steps cleanly past the baton tip into **`Pocket`**, tags Kovacs's lead shoulder, and creates a **`Clean` Opening (*Suki*)**!

- **Tick 5 (Kovacs — `Aggressive` Naked Baton `Swing`)**:
  - Stung at `OuterEdge`, Kovacs (`Aggressive`: `-2 Guard, -1 Attack TC, +1 Exertion`) tries to end the fight in one brutal overhead **`Swing`** (`Base TC = Baton 8 + 1 Swing = 9` [`2 Decide + 7 Act`], `1.20 × 1.25 = 1.50× POW`, `Guard -1`, Baton `Guard +2`, `BaseCommit 3`) with **`OpeningTier::None`** (a **Naked Attack**)!
  - Maya secretly writes **`2 Tempo / 4 Control / 11 Force`** (`2 + 4 + 11 = 17`, `B = 5`):
    $$\text{Effective TC} = 2\text{ Decide} + \big(7 - (2 - 5)\big)\text{ Act} - 1\text{ (Aggressive)} = \mathbf{11\text{ Ticks}}\text{ (`Tick 5 -> Tick 16`!)}$$
  - Look at Kovacs's **Commitment Exposure**:
    - Pre-exposure Guard: `4 (C) - 1 (Swing) + 2 (Baton) - 2 (Aggressive) = 3`.
    - $\text{Exposure} = 3\text{ (Swing)} + (11 - 5)\text{ (Force overextension)} + 2\text{ (Naked vs. poised)} = \mathbf{11}$.
    - **`Post-Action Guard`** $= \max(0,\; 3 - 11) = \mathbf{0}$! Kovacs's chin and ribs are wide open while his baton sits cocked behind his ear until **`Tick 16`**.

- **Tick 6 (Mateo — Reflex Cash-In on `Clean` Opening *Suki*)**:
  - Mateo's bead lands on **`Tick 6`** with a **`Clean` Opening**: reflexes take over (**`TC_decide -> 0`**, **`-2 Total TC`**, **`-4 Δ_ext`**, and **Exposure halved**!).
  - Sam commits **`9 Tempo / 9 Control / 3 Force`** (`21` pts) into a `Punch` (`Base TC 7`: `1 Decide + 6 Act`, `1.00× POW`, `BaseCommit 2`):
    $$\text{TC}_{\text{act}} = 6 - (9 - 7) = 4,\qquad \text{Effective TC} = \max\big(2,\; (1 + 4) - 2\text{ (Clean)}\big) = \mathbf{3\text{ Ticks}}\text{ (`Tick 6 -> Tick 9`!)}$$
    $$\text{Exposure} = \left\lfloor \frac{2\text{ (Punch)} + 0 + 0}{2} \right\rfloor = \mathbf{1} \implies \text{Post-Action Guard} = 9 + 1\text{ (Neutral)} - 1 = \mathbf{9}$$
  - **Resolution on `Tick 9` (`7` Ticks BEFORE `Tick 16`!)**:
    - Against Kovacs's `Post-Action Guard 0` (`C_att 9` gap!) and `-4` $\Delta_{\text{ext}}$ (`Clean` Opening), Sam rolls `3` pairs (`TN_P = 18`): `13 + 9 = 22` (`+6`), `10 + 7 + 6 = 23` (`+6`), `8 + 7 + 6 = 21` -> **`3` Successes vs. `0` (Extraordinary Success, `ΔM = +3`)**!
    - Light impact ($\text{Strike Impact} = 15.4 \times 1.00 \times (3 / 7) = \mathbf{6.6}$, plus `+1` for `ΔM = 3`) snaps Kovacs's head back into the cinderblock wall: **`Tier 2` Facial Bruise / `Stunned` Check**, **`+1` Wound Shock** (`Pool 17 -> 15`, `1.25×` slowdown), spoiling Kovacs's `Tick 16` swing and bumping him to **`Tick 14`**!

---

### 3.2 Exchange 2: `Parry`, Armed `Reflex Counter` & Seizing the Initiative (`C_def > C_att`)

![Guard 14 Parry & Check — Mateo redirecting Kovacs's furious baton attack on the concrete landing to seize the initiative](../assets/168_guard14_parry_into_clinch_style_c.webp)

"Whoa—because I probed first, I didn't eat a Stop-Hit, *and* my `Clean` Opening turned a `3`-Force jab into a clean interrupt while keeping `Guard 9`!" Sam grins.

"Now watch what happens when the heavier guy loses his temper," Maya warns.

- **Tick 14 (Kovacs — `Rage` Morale $\to$ Forced `Aggressive` Naked `TF` Blitz)**:
  - Humiliated and spitting blood (`EGO 14`, `AGG 15`), Kovacs fails a `DIS 10` Morale Check and enters **`Rage`** (`+2` Pool -> `15 + 2 = 17`, **forced `Aggressive` posture**, must allocate $F \ge \lfloor 17 / 2 \rfloor = 8$ and $C \le \lfloor 17 / 4 \rfloor = 4$—plus OODA tunnel vision **`-4 Orient` / `+2` Pivot**!).
  - With `WS 1` (`1.25×` slowdown), Kovacs lunges with a Naked **`Swing`** at **`6 Tempo / 3 Control / 8 Force`** (`17` pts):
    - `Effective TC`: `2 Decide + (round(7 × 1.25) - (6 - 5) = 8 Act) - 1 Aggressive = 9 Ticks` (`Tick 14 -> Tick 23`).
    - `Exposure`: `3 (Swing) + (8 - 5) + 2 (Naked) = 8` vs. pre-exposure Guard `3 - 1 + 2 - 2 = 2` $\implies$ **`Post-Action Guard = 0`**!
- **Tick 14 (Mateo — `Neutral` Intercept `Parry`)**:
  - `Parry` (`Base TC 6`: `2 Decide + 4 Act`, **`Guard +3`**, `BaseCommit 0`, **`2×` Seize-the-Initiative ticks**) is **`Unlocked`** via *Hand Striking* `N = 2` (`N = 3` held).
  - Sam allocates **`7 Tempo / 12 Control / 2 Force`** (`21` pts, **`0` Exertion Marks**, `Effective TC = 6 Ticks -> Tick 20`). Mateo's Defense Guard = `12 + 3 (Parry) + 1 (Neutral) =` **`16`**!
- **Resolution**:
  - Kovacs (`N = 2`, `TN_P = 19`) crashes straight into Mateo's `Guard 16` (`Δ_ext = +13`) and whiffs completely (`0` vs. `3` Successes).
  - That triggers **two simultaneous payoffs**:
    1. **Seizing the Initiative (`Parry 2×`)**: `Guard_def 16 > PostActionGuard_att 0` with **`Parry`'s `2×` multiplier** sends Kovacs stumbling forward **`+8` extra recovery ticks** (`Tick 23 -> Tick 31`)!
    2. **Armed Reflex Counter (`NakedAttackCounter`)**: Because Kovacs threw a Naked Attack (`OpeningTier::None`) into an armed `Neutral` defender and missed, Mateo automatically earns an immediate **`Clean` Reflex Counter-Opening (`TC_decide = 0`, `-2 TC`, `-4 Δ_ext`, halved Exposure)**!
    - *(GM Note — **Check-Counter on Grazes**: Even if a reckless naked attack grazes by `1` net success with `Exposure >= 4` and `Guard_def > PostActionGuard_att`, an armed `Neutral` or `Defensive` defender STILL earns a `Minor` Counter-Opening to fire an immediate check-hook!)*

---

### 3.3 Exchange 3: Clinch Polarity Flip, Curriculum Gates, *Kuzushi* `Throw` & Ground Measure

![Kuzushi Hip Throw — Mateo launching Kovacs airborne onto the concrete landing as the baton skitters free toward arriving backup](../assets/169_kuzushi_hip_throw_landing_style_c.webp)

"Kovacs just stumbled past you with his back half-turned against the stair landing," Maya narrates, "so you step straight inside into **`Clinch`**!"

- **Clinch Measure Rules & Reach Polarity Flip**: Inside chest-to-chest **`Clinch`**, the reach advantage flips completely: standing **`Kick`** is disallowed, Reach `3+` **`Swing`** is disallowed (`Thrust` takes `+4` crowding $\Delta_{\text{ext}}$), while **`Elbow`, `Knee`, `HeadButt`, `Throw`, `Lock`**, and knives dominate.
- **Checking the Curriculum Gate (`Disarm` / `Lock` vs. `Throw`)**:
  - *"Can I strip his baton (`Disarm`) or sink a standing rear-naked choke (`Lock`)?"* Sam asks.
  - Maya taps Mateo's Pillar sheet: "**`Disarm`** requires *Trapping, Binds & Counters* `N = 2` or *Armed Weaponry* `N = 2`, and **`Lock`** requires a submission *Ground Fighting* curriculum (like *BJJ* `N = 1` or *Judo / Dumog / Silat Harimau / MMA* `N = 2`—not your *Wrestling* curriculum!). **`Throw`**, though, is **`Unlocked`** at *Standing Clinch & Throws* `N = 2`!"
- **Tick 20 (Mateo — `Clean` Counter-Opening *Kuzushi* `Throw`)**:
  - Sam switches to **Standing Clinch & Throws (`N = 2`, *Wrestling* curriculum, `P_base = 17`, `B = 5`, `TN_P = 20`)** to execute a **`Throw`** (`Base TC 9`: `2 Decide + 7 Act`, `0.85× POW`, `Guard +1`, `Root +1`, `BaseCommit 3`) using his **`Clean` Counter-Opening**:
  - Sam allocates **`4 Tempo / 8 Control / 5 Force`** (`4 + 8 + 5 = 17`, `0` Exertion Marks). `Clean` Opening collapses `TC_decide -> 0`, `TC_act = 7 - (4 - 5) = 8`, and shaves `-2` Total TC $\implies$ **`Effective TC = 8 Ticks` (`Tick 20 -> Tick 28`)** with Exposure halved (`3 / 2 = 1`)!
  - *"Wait—Kovacs weighs `91 kg` (`MMF = 13.0`)," Sam checks. "Can Mateo throw a guy fourteen kilos heavier?"*
  - "Check **Effective Root**!" Maya points out:
    $$\text{Effective Root} = F_{\text{def}} + \text{MMF}_{\text{def}}$$
    If Kovacs had braced in a **`Root` maneuver (`+4 + floor(C/2)`)**, his Root would be an unmovable `23+`. Instead, Kovacs stumbled out of an overcommitted `Control 3` (`Post-Action Guard 0`) blitz! Mateo's **`Control 8` (*Kuzushi* leverage) + `Force 5`** + **`Clean` Opening (`-4 Δ_ext`)** converts that gap into pure rotational torque.
  - Sam rolls `N = 2` pairs (`15 + 11 = 26 > 20`, `10 + 6 + 6 = 22 > 20` -> **`2` vs. `0` Clean Success**): Mateo pivots his hip under Kovacs's center of mass and slams all `91 kg` flat onto the concrete (`0.85 × 15.4 × (5 / 5) ≈ 13.1` Blunt Impact -> **Tier 2/3 Rib & Back Shock**, baton skitters down the steps)!
- **Unified Ground Measure & `Ground Trained` Perk**:
  - The `Throw` drops the fight from **`Clinch` $\to$ `GroundNeutral` (`Prone`)**:
    - **Kovacs** only trained *Armed Weaponry* (*SecOps Baton & Shield*) and *Brawling* (**not `Ground Trained`**), so he suffers the full **`-4` Prone `Tempo Cap` penalty** (`T_max 10 -> 6`) plus `+1` ground strike penalty!
    - **Mateo** holds *Ground Fighting* `N = 1` (*Wrestling* curriculum — **`Ground Trained`**), which **waives that `-4` Prone `Tempo Cap` penalty** in **`GroundNeutral`** (Guard / Scramble, where `Escape` stands up to `Pocket`) and **`GroundAdvantage`** (Side Control / Pin: `-2` $\Delta_{\text{ext}}$ Top, `+2` Bottom, restricting Bottom to `Escape`, `Root`, `Trap`, `Grab`, `Push`, `Maneuver`/`Intercept`, or `Lock` only off a Counter-Opening). One pass further into **`GroundDominant`** (Full Mount / Back Control: `-4/+4`) gives Top a persistent **`Clean` Opening** while Bottom cannot strike or `Lock` until `Escape` downgrades position!

---

### 3.4 Exchange 4: Watching `Exertion Marks` vs. `Fatigue Threshold`

Before Mateo scoops the baton and sprints for the garage, Maya asks Sam to check one final column on his scratchpad: **Exertion Marks**, including how **Combat Posture** shapes stamina!

- **`Neutral` `Probe` (`Tick 3`, `8T / 11C / 2F`)**: Because `Probe` and `Feint` stay in `Neutral` with `Tempo <= 75%` of `T_max` and `Force <= 75%` of `F_max`, it adds **`0` Exertion Marks** (`0 / 17 FT`).
- **`Clean` `Punch` (`Tick 6`, `9T / 9C / 3F`)**: `Tempo 9` exceeded `50%` of `T_max 14` (`7`), while `Force 3` stayed below `5.5` $\implies$ **`+1` Exertion Mark** (`1 / 17 FT`).
- **`Neutral` `Parry` (`Tick 14`, `7T / 12C / 2F`) & `Throw` (`Tick 20`, `4T / 8C / 5F`)**: Investing into **Control** kept both `Tempo` and `Force` at or below `50%` of cap $\implies$ **`0` Exertion Marks**!
- **Why `Aggressive` Burns Fighters Out**: Look at Kovacs's raging `TF` swing (`6T / 3C / 8F`): `Tempo 6 > 5` (`+1`), `Force 8 > 7` (`+1`), **plus `+1` from `Aggressive` Strikes/Controls** = **`+3` Exertion Marks** in a single lunge! By contrast, shifting into **`Defensive`** trims **`-1` Exertion** (and recovers `1` Mark on a clean defense). Once Marks hit **`FT`** (`17` for Mateo, `16` for Kovacs), the fighter takes **`Fatigue Level 1`** (`-2 Pool`, `+10% TC`, `+2 Δ_int`).

---

### 3.5 Fighting Outnumbered, Cornered, Shields, High Ground & Smashing Objects

"Quick question before we hit the garage," Devon checks. "What if *two* more guards had piled onto that landing behind Kovacs?"

Maya flips open her Tactical Triad summary card to show five close-quarters modifiers:

- **Fighting Outnumbered (Attention Tax)**: Facing `M >= 2` active foes at once trims **`-2` Tactical Pool per extra attacker** (capped at **`-6`** against `4+` foes)—*unless* you pin your back to a wall or hold a narrow doorway chokepoint, which cuts the tax by **`+2`** (so two foes in a narrow stairwell impose **`0` tax**!). You split whatever pool remains into separate `T / C / F` stacks against each foe.
- **Cornered / On the Ropes**: Backing a defender into a concrete wall or stairwell rail prevents them from **`Disengage`**-ing outward from `Pocket` or `Clinch` and imposes **`-2` evasive mobility**!
- **Flanking (`> 90°`) & High Ground (`±1.5 m`)**: Catching someone from their blind side slashes their **`Control Cap` by `-4`** and adds **`+4` $\Delta_{\text{ext}}$** against active parries or dodges. Fighting from **1.5+ meters uphill** (like the upper stair steps!) grants **`-2` $\Delta_{\text{ext}}$** and **`+1` Reach edge** inside $R_{\text{eff}}$—while fighting uphill costs **`+2` $\Delta_{\text{ext}}$**.
- **Riot Shields, `Keep-Out` Polearms & Icepicks**:
  - A **Clear Riot Shield (`3.2 kg`)** (`Guard +4, Block +4`) stops fists, bricks, and knives (**`PR 5` Edged**, [Protection Rating](../ttrpg/05-combat/ranged_combat_and_armor.md "Protection Rating — armor resistance value that blocks attacks with lower Penetration")) but lets `9mm` bullets punch right through (**`PR 1` Ballistic**). A heavy **Ballistic Breacher Shield (`9.8 kg`)** (`Guard +4, Block +6`) stops handguns and standard rifle ball (**`PR 6` Ballistic**) while letting you fire a pistol one-handed past the viewport.
  - Trying to close past a **`Keep-Out` polearm** (like a long Bo Staff or Spear) imposes **at least `+4` $\Delta_{\text{ext}}$** unless you beat the defender's `Tempo`—whereas a narrow **Stiletto / Icepick (`+3 Pen`)** slips straight through soft Kevlar weave gaps (**`PR_Icepick`**)!
- **Grip Switching & Cut / Impale / Crush Damage Profiles**:
  - **Grip Modes (`0 Ticks` inside a `Maneuver` / `1 Tick` standalone)**: Drop a hand-and-a-half *Katana* or *Bastard Longsword* to **`OneHanded`** (`-0.25× POW`, `+1 TC`, `-1 Guard`), brace a *Dadao / Kampilan* **`TwoHanded`** (`+0.15× POW`, `+1 Guard`), or choke onto a *Longsword*'s ricasso (**`HalfSwordRicasso`**: Reach `3 -> 2`, `Thruster` balance, `Icepick Pen 4` thrust, `+1 Guard`, `+2 Trap`).
  - **Anatomical Wound Tracks (`resolve_melee_wound`)**: **`Cutting`** (`Cut`) drives tendon/arterial bleed (`-2` Limb Cap; forward-heavy Choppers transfer full `BABT`), **`Impaling` / `Icepick`** drives **`+2` Core/Vital Trauma + Organ Perforation**, and **`Blunt`** (`Crush`) deals **`0` bleed** while slamming **full `BABT`** and **Fracture / Neurogenic Shock (`+1` Shock)** through soft vests!
- **Smashing Locks, Cameras & Doors (Structural Integrity, [SI](../ttrpg/05-combat/tactical_triad_and_pools.md "Structural Integrity — durability points on inanimate objects before they break"))**:
  - Inanimate targets sit in four size tiers: **Small (`+4` to hit, `SI 2` — padlock, camera lens)**, **Medium (`+2`, `SI 4` — deadbolt, door hinge, drone rotor)**, **Large (`+0`, `SI 8` — timber door, car panel)**, and **Fortified (`-2`, `SI 14` — concrete pillar, engine block)**. Any hit whose Penetration beats the barrier's `PR` chips off `max(1, Impact - PR)` points of `SI`.

---

## 4. Pocket Cheat Sheets: Postures, Openings, Style Gates & Tactical Triad Archetypes

> [!TIP]
> **Printable 5-Page Tabletop Melee & OODA Kit (`tabletop-melee-kit.html`)**
> Playing around a physical kitchen table? Open **[Satya Tabletop Melee & OODA Kit](tabletop-melee-kit.html)** in any browser and print at 100% scale (US Letter or A4) for a shared `1–40` Tick Strip + 7-Rung Measure Ladder, foldable two-sided *Suki* and Morale tokens, a per-fighter `T / C / F` Bead Mat & Posture Pad, a 3-disc nested brass-brad **Satya Melee & Morale Wheel**, a highlighter-ready 22-Technique card, Page 4's nested **20-Tick OODA Slide-Rule Clock & Pocket Morale Dials**, and Page 5's **22×7 Measure Legality Matrix, Effective Reach Ruler & Guard-Exposure Slide-Rule**.

Keep these three quick-reference tables by your dice whenever running close-quarters melee:

### 4.1 Active Combat Postures (`CombatPostureMode`)

| Posture | Guard / Root | Engage / Disengage | Attack `TC` | Exertion Mod | Armed Reflex Counter | Morale Rule |
| :--- | :---: | :---: | :---: | :---: | :---: | :--- |
| **`Aggressive`** | `-2` / `+1` | `+2` / `-1` | `-1` | `+1` on Strikes/Controls | No | `High`, `Steady`, `Rage` (**Forced** in `Rage`) |
| **`Neutral`** | `+1` / `0` | `0` / `0` (`+2` `Probe`/`Feint`) | `0` | `0` on `Probe`/`Feint` | **Yes** *(Stop-Hit & Naked Counter)* | `High`, `Steady`, `Wavering` |
| **`Defensive`** | `+3` / `+2` | `-2` / `+1` | `+2` | `-1` *(recovers `1` on clean defense)* | **Yes** *(amplifies Counter)* | `High`, `Steady`, `Wavering`, `Broken` |
| **`Disengaging`** | `+1` (`0` Panic) / `-1` | `-3` / `+3` | Strikes disallowed | `0` | No | All except `Rage` (**Forced** in `Panic`) |

### 4.2 Openings (*Suki*) & Martial Style Access Gates

| State / Tier | How You Earn / Trigger It | Mechanical Effect |
| :--- | :--- | :--- |
| **Opening: `None`** | Default vs. poised foe | Throwing a `Strike`/`Control` incurs **`+2` $\Delta_{\text{ext}}$**, **`+2` Exposure**, and arms defender's **`NakedAttackCounter`**. |
| **Opening: `Minor`** | `1` net success on `Probe`/`Feint`, Engagement `+2..+3`, or Check-Counter | Removes Naked penalty; grants **`-1` `TC`** and **`-2` $\Delta_{\text{ext}}$**. |
| **Opening: `Clean` (*Suki*)** | `2+` net successes on `Probe`/`Feint`, Engagement `+4+`, `GroundDominant` Top, or `ReachBlitz`/`NakedAttack` miss | Reflexes take over: **`TC_decide -> 0`**, **`-2` Total `TC`**, **`-4` $\Delta_{\text{ext}}$**, **halves Exposure**. |
| **Style: `Unlocked`** | Style matches and `skill_n >= req_n` | Full clean execution (`0` penalty). |
| **Style: `Improvised`** | Basic physical move outside style or below `N` | Legal with **`+4` $\Delta_{\text{ext}}$**, **`+2` `TC_decide`**, **`+2` Exposure**. |
| **Style: `Locked`** | `Parry`, `Counter`, `Feint`, `Throw`, `Trap`, `Lock`, `Disarm` without required style `N` | **Hard Technical Gate**—cannot be attempted until trained. |
| **Weapon: `BalanceShift`** | Same trained family, unfamiliar `BalanceProfile` (`N < 3` or narrow sport style) | **`+1` $\Delta_{\text{ext}}$** (plus **`+1` `TC_act`** if either trained/held is a `Chopper`); waived at **`N >= 3`** in broad arts. |
| **Weapon: `ErgonomicCousin`** | Untrained adjacent `WeaponErgonomicFamily` | **`+2` $\Delta_{\text{ext}}$**, **`+1` `TC_act`**. |
| **Weapon: `Foreign`** | Unrelated `WeaponErgonomicFamily` | **`+4` $\Delta_{\text{ext}}$**, **`+2` `TC_decide`**, **`+1` Exposure**. |

### 4.3 The Six Tactical Triad Archetypes ($P_{\text{eff}} = T + C + F$)

| Triad Stance | Pool Bias | Classic Real-World Move | Signature Strength & Vulnerability |
| :--- | :--- | :--- | :--- |
| **`TC` (The Probe)** | High **Tempo + Control**, Low Force | Fast boxing jab, `Probe`, parry-riposte | Finishes fast (`Low TC`), keeps high `Post-Action Guard`, `0`–`1` Exertion—light impact and low `Root`. |
| **`TF` (The Blitz)** | High **Tempo + Force**, Low Control | Lunging overhand, flying knee, bull-rush | Beats slow foes with full `POW`—high `Exposure` collapses `Post-Action Guard`, begging for a `Parry` (`2×`) + `Reflex Counter`! |
| **`CF` (The Finisher)** | High **Control + Force**, Low Tempo | Planted liver hook, *Kuzushi* throw, joint lock | High precision, devastating `POW`, unshakable `Root`—slow on the clock (`High TC`). |
| **Pure `T`** | `60%+` **Tempo** | Full disengage, desperate sprint, snap dodge | Maximum evasion (`+floor(T/2)` vs. hits) and speed—zero stopping power. |
| **Pure `C`** | `60%+` **Control** | Tight high-guard shell, counter-trap wait | Virtually untouchable (`0` Exertion); punishes naked attacks with Seize-Initiative & Counters. |
| **Pure `F`** | `60%+` **Force** | Telegraphing haymaker, heavy shield slam | Crushes static blocks—wildly slow and strips `Post-Action Guard` to `0`. |

---

## 5. Bonus Live Play-Through: Watching the Stairwell Fight on a Battlemap (`Tick 0` $\to$ `Tick 44`)

If you want to see **every single moving piece working together at once**—`OODA` entry, `OuterEdge` probing, `Commitment Exposure`, live `Exertion Marks` crossing into `Fatigue Level 1`, `Rage` Morale, `NakedAttackCounter`, `GroundNeutral`, and a backup guard bursting through the door—here is how Maya's table played out the full `11`-second brawl on the Guanyin Clinic B1 Stairwell map (`12m × 8m`).

*(For this full run, imagine Mateo and Kovacs both enter the stairwell already breathing hard from the corridor chase—so Mateo starts at `Exertion 14 / 17` and Kovacs starts at `Exertion 14 / 16` instead of `0`, letting us watch Fatigue trigger live mid-fight!)*

### Setting the Map & Opening Beads (`Tick 0` $\to$ `Tick 6`)

Maya unfolds the **Guanyin Community Clinic B1 Stairwell Landing** map: on the left sits the open steel fire door leading out of the cryogenic server vault (`x = 4m`), in the center runs the concrete stairwell flight, and on the right (`x = 9m`) sits a locked steel service door down to the parking garage.

- **Linnea (`OODA 13 -> Tick 2`)** and **Amara (`OODA 11 -> Tick 4`)** kneel near the top of the landing (`(4.8, 2.3)` and `(4.8, 5.6)`), keeping the cold-storage cartridge safe and holding Amara's loud rifle silent unless things turn lethal.
- **Mateo (`OODA 12 -> Tick 3`, `Neutral` Posture)** steps down two concrete steps from `(6.5, 3.8)` to `(7.3, 3.8)` at **`OuterEdge`** (`R_eff = 2` vs. Kovacs's baton `R_eff = 5`). Rather than eating a `ReachBlitzStopHit`, Sam snaps a `0`-Exertion **`Probe`** (`8T / 11C / 2F`, `Effective TC = 3 -> Tick 6`, `Post-Action Guard = 14`), scoring `2` net successes to slip into **`Pocket`** with a **`Clean` Opening (*Suki*)**!
- **Kovacs (`OODA 10 -> Tick 5`, `Aggressive` Posture)** tries to end the brawl immediately with an **`Aggressive` Naked Baton `Swing`** (`2T / 4C / 11F`, `Effective TC = 11 -> Tick 16`). His **`Commitment Exposure = 11`** collapses his **`Post-Action Guard` to `0`**, while `Force 11` (`+1`) + `Aggressive` (`+1`) pushes him to **`16 / 16` Exertion**—triggering **`Fatigue Level 1`** (`Pool 17 -> 15`, `1.10×` slowdown, Exertion resets `0 / 16`)!

At **`Tick 6`**, Maya calls out: *"Lowest bead is Mateo on `Tick 6` with a `Clean` Opening—and Kovacs's `Post-Action Guard` is `0` with his baton still cocked behind his ear until `Tick 16`!"* Sam immediately commits **`9 Tempo / 9 Control / 3 Force`** (`+1` Exertion -> `15 / 17`) on a `Clean`-Opening **`3-Tick` Jab** (`TC_decide -> 0`, `-2` TC, Exposure halved to `1` -> `Guard 9`), landing on **`Tick 9`**.

![Guide 05 Tick 6 Battlemap — Mateo steps inside Kovacs's baton wind-up for a 3-Tick interrupt jab](../assets/playthroughs/guide05_tick06_interrupt.webp)

### Ticks `9` $\to$ `20`: Bloodied Lip, Forearm Bruise, `Rage` & Armed `Reflex Counter`

- **`Tick 9` (Mateo's Jab Lands!)**: Against `Post-Action Guard 0` and `-4` $\Delta_{\text{ext}}$ (`Clean`), Sam rolls `3` pairs (`TN_P = 18`): `13 + 9 = 22` (`+6`), `10 + 7 + 6 = 23` (`+6`), and `8 + 7 + 6 = 21` (`3` vs. `0` -> **Extraordinary Success**!). The crisp interrupt (`6.6 + 1 = 7.6` Impact) snaps Kovacs's head into the cinderblock wall—inflicting a **`Tier 2` Facial Shock**, **`+1` Wound Shock** (`Pool 15 -> 13`, `1.35×` combined slowdown), and **spoiling Kovacs's `Tick 16` haymaker**, bumping him to **`Tick 14`**.
- **`Tick 9 -> Tick 13` (Mateo Presses — And Pays for Overextending)**:
  - Seeing Kovacs rocked, Sam pushes a quick follow-up body hook (`10T / 8C / 3F`, `4 Ticks -> Tick 13`; `Tempo 10 > 7` adds `+1` Exertion -> `16 / 17`).
  - Desperate, Kovacs jams the steel baton shaft across his ribs in a **Grazing Tie (`1` vs. `1`)**! Mateo's hook lands lightly, *but* the baton cracks across Mateo's blocking left forearm (`Raw 3`, `1d20 = 16`):
    - **Damage Taken (Mateo)**: **Tier 1 Forearm Bruise**, trimming **`F_max` by `-2` (`11 -> 9`)**. Mateo passes his [WSR](../ttrpg/06-health-and-survival/health_and_trauma.md "Wound Shock Resistance — saving roll against trauma shock") save (`14 + 9 = 23 > 14`, `0` Wound Shock).
    - **Live Fatigue Trigger (Mateo hits `17 / 17`!)**: That collision adds Mateo's `17th` Exertion Mark—triggering **`Fatigue Level 1`** (`Pool 21 -> 19`, `1.10×` slowdown, `+2 Δ_int`, Exertion resets `0 / 17`).
- **`Tick 14` (Kovacs Enters `Rage`)**:
  - Furious (`EGO 14`, `AGG 15`), Kovacs fails `DIS 10` and slips into **`Rage`** (`+2` Pool -> `13 + 2 = 15`, **forced `Aggressive`**, must put `F >= 7, C <= 3`, plus **`-4` `Orient` / `+2` Pivot** tunnel vision). He lunges down the steps with **`5 Tempo / 2 Control / 8 Force`** (`1.35×` slowdown -> `10 Ticks -> Tick 24`, `Post-Action Guard = 0`, `+2` Exertion -> `2 / 16`).
- **`Tick 14 -> Tick 20` (Mateo's `Neutral` `Parry` Trap)**:
  - Sam keeps Mateo in **`Neutral`** (`Pool 19`, `F_max 9`) and spends **`7 Tempo / 10 Control / 2 Force`** (`0` Exertion Marks!) on a **`Parry`** (`6 Ticks -> Tick 20`, **`Guard = 10 + 3 + 1 = 14`**).
  - Kovacs whiffs completely against `Guard 14`. Mateo triggers **both** **`Parry`'s `2×` Seize-the-Initiative** (staggering Kovacs `+8` ticks to `Tick 32`) **and `NakedAttackCounter`**—granting Mateo a fresh **`Clean` Reflex Counter-Opening** as they crash chest-to-chest into **`Clinch`**!

![Guide 05 Tick 20 Battlemap — Mateo's Guard 14 Parry redirects Kovacs past him into Clinch](../assets/playthroughs/guide05_tick20_parry_clinch.webp)

### Ticks `20` $\to$ `44`: *Kuzushi* Hip Throw into `GroundNeutral` & Backup at the Door

- **`Tick 20 -> Tick 30` (Clinch & *Kuzushi* `Throw`)**:
  - Inside `Clinch`, Kovacs's baton is crowded, while `Disarm` and `Lock` are `Locked` by Mateo's style gates—so Sam switches to **Standing Clinch & Throws (`N = 2`, *Wrestling* curriculum, `P_base 17 - 2 Fatigue = 15`, `B = 5`, `TN_P = 20`, `Ground Trained`)** and cashes in his **`Clean` Counter-Opening** on a **`Throw`** (`3 Tempo / 8 Control / 4 Force`, `0` Exertion Marks, `Effective TC = 10 -> Tick 30`, Exposure halved to `1`).
  - On `Tick 30`, Sam rolls `2` pairs (`15 + 11 = 26 > 20`, `10 + 6 + 6 = 22 > 20` -> **`2` vs. `0` Clean Success**). Mateo pivots his hip under Kovacs's center of gravity and slams all `91 kg` flat onto the concrete (`10.5` Blunt Impact -> **`Tier 3` Rib & Lumbar Shock**)!
  - **Kovacs Drops into `GroundNeutral` (`Prone`)**: **Wound Shock jumps to `3`** (`Pool 9 / 17`), not being `Ground Trained` imposes the full **`-4` Prone `T_max` penalty**, he fails `WSR` (`Stunned` `8` Ticks), and his baton clatters across the floor to `(9.8, 5.5)`.

![Guide 05 Tick 30 Battlemap — Mateo throws Kovacs Prone onto the landing as backup guard Bauer arrives](../assets/playthroughs/guide05_tick30_kuzushi_throw.webp)

- **`Tick 31 -> Tick 44` (Chokepoint Stand & Clean Exit)**:
  - Right on **`Tick 25 -> Tick 31`**, a second guard (**Bauer**, holding a Stun Baton) unlocks the garage door at `(9.5, 6.4)` and rushes onto the lower landing!
  - Because Mateo holds the **narrow stairwell chokepoint (`+2` Outnumbered relief -> `0` Attention Tax against 2 foes)** and stands **`1` meter uphill (`-2` high-ground edge)**, Bauer hesitates when Amara steps onto the landing behind Mateo with her carbine leveled! Mateo kicks the heavy steel fire door wedge shut in Bauer's face (`Tick 37`), giving the whole crew clean cover to slip out the upper garage stairwell onto the rain-swept parking deck by **`Tick 44` (`11.00 seconds`)** with **zero gunshots fired**.

| Combatant | Starting State | End State (`Tick 44`) | Injuries, Ceilings & Fatigue |
| :--- | :--- | :--- | :--- |
| **Mateo Vance** | `21/21` Pool · `Neutral` · `Exert 14/17` | **`19/21` Pool** · `Fatigue 1` (`0/17`) · `WS 0` | **Tier 1 Left Forearm Bruise** (`F_max 11 -> 9`), `1.10×` slowdown, `+2 Δ_int`. Zero `Heat` added! |
| **Kovacs** *(SecOps)* | `17/17` Pool · `Aggressive` · `Exert 14/16` | **`9/17` Pool** · `Fatigue 1` · **`WS 3 · GroundNeutral`** | **Tier 2 Jaw + Tier 3 Rib/Back Shock**, `-4 T_max` Prone (untrained), `Stunned`, baton dropped. |
| **Amara & Linnea** | `21` / `13` Pool · Fresh | Full Pools · `0` Shots Fired | Cold-storage cartridge secured; zero gunshots fired indoors. |

---

## 6. Melee Combat FAQ (Coming From *D&D*, *Pathfinder* & Other `d20` Systems)

If you have played *Dungeons & Dragons*, *Pathfinder*, or other turn-based `d20` games for years, your muscle memory will ask smart questions during your first couple of *Satya* fights. Here are the thirteen most common questions new players ask around the table—and why *Satya*'s design creates sharper tactics and better storytelling:

### "Where is my Haymaker (or Power Attack feat)?"

In *D&D*, throwing a haymaker is a named feat (`-5 to hit, +10 damage`). In *Satya*, **Technique (*What*) and Triad Allocation (*How*) are separate dials**:
- **How to throw one**: Choose **`Punch`** (or pick the heavier **`Unarmed (Haymaker / High Kick / Throw)`** profile: `1.25× POW`, `Base TC 10`, `Guard -1`), dump most of your Tactical Pool into **`Force`** (`TF` Blitz or `Pure F` Haymaker), and pull back on `Tempo` and `Control`.
- **Why it is a real gamble**: Every point of `Force` above baseline `B` scales strike impact ($\text{POW} \times \text{Tech} \times \text{Wpn} \times (F / B)$)—**but also adds `+1` Commitment Exposure**, stripping your `Post-Action Guard` toward `0`, while starving `Tempo` makes your wind-up slow (`10–12` Ticks = `2.5–3.0` seconds).
- **When to actually use it**: Thrown **naked** (`Opening::None`) against a poised fighter, a haymaker begs to be interrupted or parried (`2×` Seize-the-Initiative). Cash it in *after* you earn a **`Clean` Opening (*Suki*)** (which halves Exposure and chops `-2` Ticks off the wind-up) or against a staggered, cornered foe!
- **Why *Satya* Is Better (Game Dynamics & Storytelling)**: A `d20` Power Attack feat turns a fight into pure math ("is enemy AC <= 14? always press the `-5/+10` macro"). In *Satya*, overcommitting `Force` physically drops your shoulders and telegraphs the punch—so players actually *set up* a haymaker with a jab or feint first, and the story matches the dice: *"I dropped him off-balance with the body probe, then loaded everything into a cross before he could bring his guard back up."*

### "How do I do a feat like Barbarian Rage?"

*Satya* has no magical "press a button twice a day for resistance to bludgeoning" class ability. Instead, pushing past human limits happens through two grounded psychological mechanics ([Guide 04: Psyche, Morale & Social Combat](04-psyche-morale-and-social-combat.md)):
1. **`Rage` (Morale State)**: When a high-`AGG` or proud (`EGO`) fighter takes pain, humiliation, or sees an ally hurt and fails a `DIS` Morale check, adrenaline floods the nervous system. **`Rage` grants `+2` Tactical Pool and ignores `-2` of Wound Shock**—**but** locks you into **`Aggressive` posture**, forces **`Force >= floor(P_eff / 2)`**, caps **`Control <= floor(P_eff / 4)`**, and inflicts **`-4` `Orient` / `+2` OODA Pivot** tunnel vision. You hit like a truck and shrug off hesitation, while burning `Exertion Marks` fast and leaving your jaw open to a calm `Parry` + `Reflex Counter`.
2. **Conviction Surge** *(Once per Scene / Session)*: Want a *controlled* heroic second wind instead of blind fury (holding a doorway so teammates escape, fighting past `Fatigue` on principle)? Trigger a **Conviction Surge** anchored to your Psyche (e.g., `BLG >= 14` or `SLF <= 6` grants **`+2` Tactical Pool** and **`-2` to `-4`** easier Morale checks) *without* sacrificing your `Control`!
- **Why *Satya* Is Better (Game Dynamics & Storytelling)**: Seeing red isn't a risk-free DPS stance—it actually narrows your vision and makes you sloppier (`Control <= 25%`), so clever defenders can bait an arrogant brawler into losing his temper while heroic characters earn genuine moral surges tied to *who they care about*, not a class level chart.

### "How did my opponent attack me twice before I could do anything once?!"

Forget "Round 1: everyone gets one Action and one Move regardless of what they swing." *Satya* runs on a continuous **`0.25`-second Count-Up Tick Clock**:
- Higher **`OODA`** puts you onto the clock earlier (`Start Tick = max(1, 15 - OODA)`).
- Fast, controlled moves finish in **`3–5` Ticks** (`0.75s–1.25s`), whereas low-`Tempo`, max-`Force` haymakers or heavy sledgehammers take **`10–12+` Ticks** (`2.5s–3.0s+`). A crisp `3`-Tick `Probe` (`Tick 3 -> 6`) plus a `Clean`-Opening `3`-Tick jab (`Tick 6 -> 9`) genuinely lands *twice* before an `11`-Tick haymaker finishes cocking (`Tick 5 -> 16`)!
- On top of timing, getting rocked mid-wind-up **spoils** your action backward on the clock, and missing into a **`Parry`** staggers you `+6` to `+8` recovery Ticks (`2×` Seize-the-Initiative).
- **Table Fix**: Don't open with a `2`-`Tempo` bombshell! Keep **`Tempo >= B`**, lead with a fast **`Probe`** or **`Parry`**, and save slow `Force` finishers for when you hold the initiative!
- **Why *Satya* Is Better (Game Dynamics & Storytelling)**: Fixed `d20` turns make a `4.5 kg` sledgehammer and a flicked pocketknife swing at the exact same speed. On *Satya*'s `0.25s` clock, you feel the real panic of a boxer stepping inside a wild barroom haymaker and popping two crisp shots into your ribs before your arm even comes down.

### "Why shouldn't I just stay in `Aggressive` posture all the time?"

In many `d20` games, an "always-on damage buff" stance is optimal if you can stomach `-2 AC`. In *Satya*, Postures form a real-world tactical triangle (**`Neutral` beats `Aggressive` · `Aggressive` pressures `Defensive` · `Defensive` outlasts `Neutral`**):
- Staying `Aggressive` gives **`-2` Guard**, adds **`+1` Exertion Mark** to every Strike or Control, and gives up your **Armed Reflex Counter**.
- Against a calm **`Neutral`** fighter, an `Aggressive` Naked Attack adds **`+2` $\Delta_{\text{ext}}$** and **`+2` Exposure** on top of `-2` Guard—collapsing your `Post-Action Guard` to **`0`** and gifting the defender free **`Clean` Counter-Openings (`TC_decide -> 0`, `-2 TC`, `-4 Δ_ext`)** while emptying your stamina (`Fatigue Level 1`) in four exchanges.
- **When to go `Aggressive`**: Switch into it (**`0` Ticks inside any `Maneuver`**, or `2` Ticks standalone) to **crack a turtle in `Defensive`** or **finish a `Wavering` / `Broken` / `Stunned` opponent** who cannot counter.
- **Why *Satya* Is Better (Game Dynamics & Storytelling)**: Instead of picking a "permanent offense aura" at Session Zero, Posture shifts moment to moment like real ring craft—fighters test each other in `Neutral`, turtle in `Defensive` when rocked, and surge into `Aggressive` the instant they smell blood.

### "Why should I care whether I `Thrust` or `Swing` my knife (or sword)?"

In *D&D*, a dagger always deals `1d4` piercing no matter how you hold it. In *Satya*, **attack mode changes speed, safety, armor defeat, reach legality, and the actual wound you inflict** (`resolve_melee_wound`):
- **Tempo vs. Power**: **`Thrust`** shaves **`-1` Base TC**, adds **`+1 Guard`**, carries only **`BaseCommit 1`**, and punches **`+1 Pen`** into armor gaps; **`Swing`** costs **`+1` Base TC** more, swings at **`1.25× POW`**, drops **`Guard -1`**, and exposes you at **`BaseCommit 3`**.
- **Anatomical Damage Track**:
  - **`Swing` (`Cutting`)**: Slashes muscle and vessels—escalates bleed (**`+1+` Grade**, hitting `Grade 4 Arterial` on Tier 2+ neck/thigh/forearm), trims **`-2` extra Limb Ceiling**, and forward-heavy **`Chopper`** blades (machetes, *kukris*, *kampilan*, *dadao*, axes) punch **full `BABT`** through soft Kevlar!
  - **`Thrust` (`Impaling` / `Icepick`)**: Inflicts **`+2` Effective Trauma** and **Internal Organ Perforation** on Core/Vital hits (`Grade 3+` visceral bleed); needle points (**`IcepickOrFlechette`** on a Stiletto, Rapier, or half-sworded Longsword) test **`PR_Icepick`**, splitting right through woven soft Kevlar (`PR 1`)!
- **Space & Blade Limits**: Inside **`Clinch`**, Reach `3+` **`Swing`** is disallowed because you don't have room to arc a long blade; a curved **`Karambit`** cannot `Thrust` (`Cut` + `+2 Trap`), while a **`Rapier / Foil / Stiletto`** cannot `Swing`.
- **Why *Satya* Is Better (Game Dynamics & Storytelling)**: Choosing *how* to use steel suddenly matters to the story: slashing someone's weapon forearm strips their strength and bleeds them out, gripping a bastard sword by the ricasso turns a cavalry cut into an armor-gap stiletto thrust, and cramped stairwells naturally choke long swings down to close-in thrusts and pommel strikes.

### "Why can't I kick my opponent while he has grabbed me?"

Because *Satya* tracks real **Standing + Ground Measure (`MeasureBand`)**: once a `Grab` connects, the fight moves from `Pocket` into chest-to-chest **`Clinch`** (and a `Takedown` or `Throw` puts it on the mat in **`GroundNeutral`**). A standing **`Kick` (`Reach 2`)** physically needs room to chamber your hip and extend a shin—tied up chest-to-chest or pinned in Guard, you cannot load a clean kick (`Kick` is legally disallowed in `Clinch` and `GroundNeutral`+).
- Instead, **`Clinch`** is where **`Knee` (`+2` Clinch trauma)**, **`Elbow` (`+1` Guard)**, **`HeadButt`**, **`Throw`**, **`Lock`**, and **`ShortBlades`** dominate! Want to throw kicks again? Win a **`Push`** or **`Escape`** first to shove back into **`Pocket`**.
- **Why *Satya* Is Better (Game Dynamics & Storytelling)**: In *D&D*, "Grappled" just sets your speed to `0` while everyone keeps swinging greatswords and roundhouse kicks inside phone-booth distance. In *Satya*, closing into a clinch genuinely *changes the weapons that work*—giving smaller grapplers or knife fighters a realistic answer to a taller kicker or polearm guard!

### "Where are Armor Class (AC) and Hit Points (HP)?"

- **No static AC**: Armor does not make you harder to touch. Evasion comes from **`Dodge`**, **`Parry`**, and **`Post-Action Guard`**, while worn armor tests **`PR` (Protection Rating)** vs. **`BABT` (Behind-Armor Blunt Trauma)** on impact. A heavy steel mace or baton (`Blunt`) won't cut Kevlar—yet still transfers **full `BABT`** to crack ribs underneath!
- **No HP pool**: Hits land on concrete anatomical **Hit Locations** (`Head`, `Neck`, `Torso`, `Limbs`), driving **Wound Shock** (shrinking your Tactical Pool and slowing your Ticks), **Limb Ceiling Penalties** (an injured shoulder lowers `F_max`/`C_max`), and **`10.0`-Unit Blood Volume** hemorrhage.
- **Why *Satya* Is Better (Game Dynamics & Storytelling)**: Nobody ever sighs, *"Ugh, I rolled a 14 and missed his breastplate again"*—you hit the Kevlar, hear the ceramic plate crack, or bruise the ribs underneath; and every wound changes *how* you fight right away (protecting a damaged sword arm, pressing a tourniquet onto a bleeding forearm) instead of feeling nothing until `1 -> 0 HP`.

### "Where are Opportunity Attacks and the 5-Foot Step?"

You don't need grid-tile opportunity triggers because **`OuterEdge`, `Keep-Out`, and `NakedAttackCounter`** model spacing directly:
- Rushing blindly past a longer baton, sword, or spear at **`OuterEdge`** triggers a **`ReachBlitzStopHit`** (`Clean` counter before your fist arrives); long polearms/staves also impose **`+4` $\Delta_{\text{ext}}$ `Keep-Out`**.
- Stepping back safely without eating a free shot means adopting **`Disengaging` posture (`+3 Disengage`)** or winning a **`Dodge` / `Escape`**—unless your opponent pins you **Cornered** against a concrete wall!
- **Why *Satya* Is Better (Game Dynamics & Storytelling)**: Instead of everyone standing completely frozen next to enemies out of fear of "provoking an Opportunity Attack," movement feels fluid and spatial: spears create scary perimeter denial (`Keep-Out`), footwork (`Probe` / `Dodge`) lets you slip angles cleanly, and backing someone into a stairwell rail makes walls genuinely terrifying.

### "Do I need a feat or separate skill just to use a different sword or knife?"

No! *Satya* collapses weapon-skill taxes into one unified **`Armed Weaponry`** skill (one of the **6 Training Pillar Skills**—*Hand Striking*, *Kicking & Full-Limb*, *Standing Clinch & Throws*, *Ground Fighting & Submissions*, *Trapping, Binds & Counters*, and *Armed Weaponry*, all `Diff 2` directly under *Balance & Footwork* with zero *Brawling* tax, feeding into Tier-2 *Lethal CQC*), paired with a smooth **4-tier, 2-axis Weapon Familiarity** ladder (**Weapon Family × Balance Profile**) instead of *D&D*'s binary *"proficient / non-proficient"*:
- **`Trained` (`0` penalty)**: Same ergonomic family and trained balance (`Thruster`, `Slasher`, `Chopper`, `HybridCutThrust`, or `Neutral`).
- **`Balance Shift` (`+1 Δ_ext`, plus `+1 TC_act` if either trained/held is a `Chopper`)**: Same family, unfamiliar weight balance—for example, a Sabre fencer (`Slasher`) picking up a Foil (`Thruster`), or an `N = 1` FMA practitioner (`HybridCutThrust` *kris*) grabbing a *kampilan* (`Chopper`). Broad systematized arts (FMA, Silat, HEMA, Savate, CQC) waive `Balance Shift` across the whole family at **`N >= 3`**, while narrow sport arts (Foil/Épée, Sabre, Kendo) keep it.
- **`Ergonomic Cousin` (`+2 Δ_ext`, `+1 TC_act`)** / **`Foreign` (`+4 Δ_ext`, `+2 TC_decide`, `+1 Exposure`)**: Unfamiliar family jump (e.g., 2H Katana → 1H Sabre = Cousin; Katana → Sledgehammer = Foreign).
- **Why *Satya* Is Better (Game Dynamics & Storytelling)**: Picking up a fallen enemy's weapon in a desperate scramble never turns a trained martial artist into an instant amateur (`-4 non-proficiency`), nor does it erase weapon character: a sabre fencer *can* fight cleanly with a rapier or pipe wrench (`+1 Δ_ext` or `+2 Δ_ext`), and you actually feel the shift in weight distribution and blade balance in the prose!

### "Where is my 'Flanking (+2)' or 'Sneak Attack'?"

- **Flanking (`> 90°`)**: Catching a defender past their shoulder angle cuts their active **`Control Cap` by `-4`** and imposes **`+4` $\Delta_{\text{ext}}$** against active parries or dodges (`§3.5`).
- **Ambush / Blindside (*Suki*)**: Any character—not just a "Rogue class"—who catches a target unaware, feints them open, or pins them in `GroundDominant` earns a **`Clean` Opening (`TC_decide -> 0`, `-2 TC`, `-4 Δ_ext`, halved Exposure)** and can aim a `Thrust` or needle `Icepick` right into an unarmored gap (`PR_Icepick`, `+2` Core/Vital trauma, internal organ perforation).
- **Why *Satya* Is Better (Game Dynamics & Storytelling)**: Goodbye, silly 5-foot-square "conga lines of flanking"! Flanking works because real human peripheral vision and guard geometry break down past `90°`, turning two-on-one teamwork into genuine narrative setups (*"Amara steps to his blind right while Mateo pins his baton arm on the left"*).

### "Can I just stand there and trade blows like a Fighter tank until someone hits `0` HP?"

Try trading blind `TF` swings every exchange and two things drop you fast even before an arterial bleed starts:
- **`Exertion Marks` → `Fatigue`**: Every high-`Tempo` or high-`Force` exchange (especially in `Aggressive`) ticks closer to `FT` (`Fatigue Level 1` strips `-2` Pool, `+10%` TC, `+2 Δ_int`).
- **Shock, Caps & Morale**: Even blocked or non-penetrating hits build **Wound Shock** (`-2` Pool, `+25%` TC per tier), bruised limbs slash `F_max`/`C_max`, and taking heavy trauma forces **`DIS` Morale checks** toward **`Wavering`** or **`Broken`**.
- **Why *Satya* Is Better (Game Dynamics & Storytelling)**: Static `d20` slugfests often feel identical on Round 1 and Round 6 until the final blow drops someone from `6 HP -> 0 HP`. In *Satya*, Exchange 1 is sharp and explosive, Exchange 3 turns heavy-breathing and desperate (`Neutral` / `Defensive` to catch breath), and fights end realistically through exhaustion, broken composure, disarms, or tactical retreat—not just death to `0 HP`.

### "Where is my Critical Hit (`Natural 20` = double damage)?"

Big finishers in *Satya* don't wait on a random 5% lottery roll:
- **`2d20xN` Cascading Momentum & Margin ($\Delta M$)**: Hitting early in your `N`-pair cascade carries **`+6` bonus** into subsequent pairs, turning earned precision (`Control` + low $\Delta_{\text{ext}}$) into multi-pair **`Extraordinary Success` (`ΔM >= 3`)**, which boosts impact, escalates Wound Tier, and punctures deeper—while desperate overreach risks **`Botch`** or **`Floor Breach`**.
- **Setup Multipliers**: Combining a **`Clean` Opening (*Suki*)**, an unguarded opponent (`Post-Action Guard 0`), high `Force`, and a lethal hit location naturally delivers fight-ending trauma.
- **Why *Satya* Is Better (Game Dynamics & Storytelling)**: Crits feel *earned* rather than purely lucky. When you knock someone's head into a cinderblock wall or slam a `91 kg` guard onto concrete, everyone at the table saw you earn that blowout via your `Probe`, `Parry`, or *Kuzushi* read.

### "Why doesn't my Shield just give me a flat `+2 AC`?"

Shields in *Satya* are heavy physical barriers, not passive jewelry (`§3.5`, `melee_combat.md` §4.1):
- **Active Guard & Absorption**: Both shields add **`Guard +4`** and massive **`Block` force absorption (`+4` Polycarbonate Riot Shield / `+6` NIJ III Breacher Shield)** across your front arc.
- **Edged vs. Ballistic Split & Mass**: A **`3.20 kg` Clear Polycarbonate Riot Shield** stops knives, bottles, and bats cleanly (**`PR 5` Edged**), **but `9mm`+ gunfire punches straight through (`PR 1` Ballistic)**; a **`9.80 kg` NIJ III Breacher Shield** stops handguns and standard `5.56mm`/`7.62×39mm` FMJ (**`PR 6` Ballistic/Edged, `BTD 6`**) while letting you fire a pistol one-handed past the viewport, at real carrying weight!
- **Why *Satya* Is Better (Game Dynamics & Storytelling)**: Holding a riot shield feels completely different from hiding behind an armored steel breacher shield—you absorb brawls effortlessly, feel vulnerable to flanking angles or rifle caliber escalation, and must physically angle your shield wall down tight corridors.

---

> **Next Step**: **[Guide 06: Firefights, Ballistics, Zero-HP Trauma & Survival](06-firefights-trauma-and-survival.md)** — Rain, gunsmoke, Kevlar vs. Behind-Armor Blunt Trauma, weapon jams, suppression morale, `10.0`-Unit bleeding, a `6`-second tourniquet under fire, vehicle chases, and surviving the aftermath!
