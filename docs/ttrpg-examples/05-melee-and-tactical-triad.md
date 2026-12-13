# Guide 05: Close-Quarters Melee & The Tactical Triad (`Tempo · Control · Force`)

> **Reference Chapters**: [Combat Architecture, Tactical Triad & Pools](../ttrpg/05-combat/tactical_triad_and_pools.md) · [Melee Combat & Close-Quarters Tactics](../ttrpg/05-combat/melee_combat.md)

---

## 1. Scene Opening: Nose-to-Nose in the Concrete Stairwell

Linnea clutches the cold-storage cartridge against her chest as the crew pushes through the stairwell fire door toward the underground garage.

Halfway down the concrete landing stands **Kovacs**, a broad-shouldered *Translucent* night-shift supervisor (`91 kg`), blocking the iron handrail with a heavy **expandable steel baton (`Reach 2`)** drawn at his side. He sees three silhouettes in the stairwell red glow and slams his hand onto the security lock behind him.

Sam immediately reaches for Mateo's holster. "I pull my `9mm` and shoot him!"

"Hold on," Elena whispers urgently, pointing to the concrete ceiling. "Fire an unsuppressed gunshot inside an echo-chamber concrete stairwell and every security unit on the block hears it—plus your `Heat 2` jumps straight to a police tactical manhunt!"

"Good catch," Maya nods. "And Kovacs isn't pulling a pistol either—he wants to keep things quiet until backup arrives, or drop Mateo cleanly. Sam, let's learn *Satya*'s **Tactical Triad (`Tempo`, `Control`, `Force`)** right here in close quarters."

---

## 2. Demystifying "Envelope & Fill" (Setup Takes 60 Seconds)

Sam blinks at the combat section of his sheet. "Wait—do I have to calculate `P_base` from scratch before every single punch?"

"No!" Maya laughs. "You compute your **Envelope** *once* at Session Zero and write it at the top of your scratchpad. It only changes if you get tired or wounded."

Let's watch Sam verify **Mateo Vance's** Unarmed Strike Envelope (*Boxing, Kickboxing & Striking* `N = 3`, governed by **Speed / Kinesthesis**):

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

Behind her screen, Maya writes down **Kovacs** (*Riot Batons & Impact Weapons* `N = 2`, `FOR 14 / KIN 11 -> C_skill = 12`, `OODA 10 -> C_combat = 11`, **`P_base = 17`**, **`B = 5`**, Ceilings **`T_max 10 / C_max 11 / F_max 14`**, `POW = 14.0`, `MMF = 13.0`, `FT = 16`).

### 2.1 Technique (*What* You Do) vs. Triad (*How* You Do It)

"Notice why *Satya* doesn't have forty confusing feats like *Power Attack*, *Defensive Expertise*, or *Flurry of Blows*," Maya explains. "Every exchange splits into **two clean choices**:

1. **Pick a Combat Technique**: *What* biomechanics you use (`Punch`, `Kick`, `Elbow`, `Swing`, `Thrust`, `Parry`, `Block`, `Grab`, `Throw`, `Dodge`, `Root`). That sets your `Reach`, Base Time Cost ([TC](../ttrpg/02-core-mechanics/action_economy_and_ooda.md "Time Cost — 0.25-second Ticks an action takes")), and `POW` multiplier.
2. **Split Your `21` Pool Points Across `T / C / F`**: *How* you throw it!
   - Throw a **`Punch`** (`Base TC 7`, `1.00× POW`) with **`11 Tempo / 8 Control / 2 Force` (`TC`)** and it becomes a lightning-fast, guarded range-finding **jab**!
   - Throw that *exact same* **`Punch`** with **`3 Tempo / 4 Control / 11 Force` (`Pure F`)** and it becomes a wide-open, bone-rattling **haymaker**!"

> [!TIP]
> **GM Coaching — Secret Simultaneous Allocation**
> In a duel, both the player and the GM privately scribble three numbers (`T / C / F`) on scrap paper (or click three sliders in the [CARPG](../ttrpg/SUMMARY.md "Computer-Assisted Roleplaying Game — optional digital companion")) before flipping them over on the Tick clock! That single habit creates thrilling mind-games: *"Is he going all-out Force so I can parry-trap him, or throwing a fast jab to interrupt my wind-up?"*

---

## 3. Four Stairwell Exchanges (Every Melee Rule in Action)

Maya drops the red bead (`Mateo`: `OODA 12 -> Tick 3`) and a black bead (`Kovacs`: `OODA 10 -> Tick 5`) onto the paper Tick strip. Linnea and Amara hold the upper stair landing to keep clear of Kovacs's baton arc.

### 3.1 Exchange 1: Interrupting a Telegraphed Wind-Up on the Clock

- **Tick 3 (Mateo)**: Sam steps down two concrete stairs into engagement edge (`Reach 2`, baton distance) and sizes up Kovacs (`Probe` / ready step: **`3 Ticks`**, moving Mateo's bead to **`Tick 6`**).
- **Tick 5 (Kovacs — Goes Big Early!)**: Kovacs sees an "alley punk" stepping down toward him and tries to end the fight in one brutal baton crack!
  - Maya secretly writes Kovacs's allocation for an armed **`Swing`** (`Base TC = Baton 8 + 1 Swing = 9`, `1.25× POW`, **`-1 Guard`**):
    **`2 Tempo / 4 Control / 11 Force`** (`2 + 4 + 11 = 17`).
  - Look at the Tick math! Kovacs dumped `Tempo` down to `2` (`-3` below his neutral baseline `B = 5`):
    $$\text{Effective TC} = 9 - (2 - 5) = 9 + 3 = \mathbf{12\text{ Ticks}}$$
  - Kovacs begins pulling his heavy steel baton way back over his shoulder on `Tick 5`—**his blow won't actually land until `Tick 5 + 12 = Tick 17`!** Maya pushes the black bead to `17`.

- **Tick 6 (Mateo — Interrupts Mid-Wind-Up!)**:
  - Sam's eyes go wide when Maya announces `Tick 17`. "Wait—Kovacs won't finish swinging for another *eleven ticks* (`2.75 seconds`)?! And he only put `4` in Control (`-1` for `Swing` = `3` effective Guard)!"
  - "Exactly!" Maya grins. "Because he telegraphed a massive haymaker, Mateo's clock lands on **`Tick 6`** while Kovacs's arm is still cocked back behind his ear! What do you commit?"
  - Sam scribbles **`11 Tempo / 8 Control / 2 Force`** (`11 + 8 + 2 = 21`) on a fast **`Punch` (`Jab`, `Base TC 7`, `1.00× POW`)** stepping cleanly into `Reach 1`!
  - Compute Mateo's `Effective TC` (baseline `B = 7`):
    $$\text{Effective TC} = \max\big(2,\; 7 - (11 - 7)\big) = 7 - 4 = \mathbf{3\text{ Ticks}}\text{ (`0.75s`)!}$$
  - **Resolution on `Tick 6 + 3 = Tick 9` (`8` Ticks BEFORE `Tick 17`!)**:
    - Control Differential: Mateo's `C_att = 8` vs. Kovacs's exposed `C_def = 3` (`4 - 1 Swing`) gives Mateo **`-5` $\Delta_{\text{ext}}$** (`TN_GM = 21 - (-5) = 26`, though stepping inside a `Reach 2` baton adds `+2` Reach step = net `-3 -> TN_GM = 24`)!
    - Sam rolls `3` pairs (`C_skill = 13 -> TN_P = 31 - 13 = 18`): `13 + 9 = 22 > 18` (`+6`), `10 + 7 + 6 = 23 > 18` (`+6`), `8 + 7 + 6 = 21 > 18` -> **`S_P = 3` Successes!** Maya rolls `17 <= 24` (`S_GM = 0`).
    - **Result (Extraordinary Success, `ΔM = +3`)**: Because Sam only put `2` into `Force`, Strike Impact is light:
      $$\text{Strike Impact} = 15.4 \times 1.00 \times \left(\frac{2}{7}\right) = \mathbf{4.4}$$
      *(Plus `+1` for `ΔM = 3`: snaps Kovacs's head back into the concrete wall for a **`Tier 2` Facial Bruise / `Stunned` Check**—interrupting Kovacs's telegraphed swing completely and bumping the black bead to `Tick 14` with **Wound Shock `+1`**, reducing his effective pool to $P_{\text{eff}} = 15$!)*

---

### 3.2 Exchange 2: `Parry` & Seizing the Initiative (`C_def > C_att`)

"Whoa, that felt just like an actual boxing match!" Sam grins.

"Wait until you see what happens when the heavier guy tries to bully back," Maya warns.

- **Tick 14 (Kovacs — Reckless `TF` Blitz)**: Embarrassed and bleeding from a split lip (**Wound Shock `1`** -> $P_{\text{eff}} = 15$, `B = 5`, **`1.25×` action slowdown**), Kovacs lunges straight down the steps with a desperate **`Tempo + Force` (`TF`) `Swing`** (`Base TC = 9 × 1.25 ≈ 11` Ticks):
  **`6 Tempo / 3 Control / 6 Force`** (`6 + 3 + 6 = 15`; `11 - (6 - 5) = 10 Ticks` -> lands `Tick 24`, with effective Attack Control `3 - 1 Swing = 2`!).
- **Mateo (`Tick 9` $\to$ Ready / Counter on `Tick 14`)**: Sam sees Kovacs lunging straight down the stairs with his elbow flying wide (`Low Control = 2`). Instead of trading punches with a `91 kg` guard, Sam picks an **Intercept `Parry`** (`Base TC 6`, **`+3 Guard`**, **`2×` Seize-the-Initiative ticks**!):
  Sam allocates **`6 Tempo / 12 Control / 3 Force`** (`6 + 12 + 3 = 21`).
  - Mateo's Defense Control = `12 + 3 (Parry) =` **`15`**!
- **Resolution at `Tick 24`**:
  - Kovacs (`N = 2`, `C = 12 -> TN_P = 19`) suffers a brutal **`+13` Control penalty** (`15 - 2 = +13 -> TN_GM = 21 - 13 = 8` on Maya's defense/parry, or opposed `S_P = 0` vs. Mateo's `S_def = 3`!). Kovacs whiffs completely as Mateo slaps the forearm inside the baton's handle and redirects Kovacs's momentum straight past him!
  - **Seizing the Initiative (`C_def > C_att`)**:
    Look at the rule when an attacker misses a defender with higher `Control`:
    - Control Advantage: `C_def 15 - C_att 2 = 13` (applied by exchange scale—and **`Parry` DOUBLES (`2×`) the recovery ticks** Kovacs suffers on the clock!).
    - Kovacs stumbles past Mateo with his back half-turned against the stair landing—pushed forward **`+8` extra recovery ticks** (all the way to `Tick 32`) while Mateo is already free on **`Tick 20`** (`14 + 6`)!

---

### 3.3 Exchange 3: Clinch Polarity Flip (`Reach 0`) & *Kuzushi* `Throw` vs. `Root`

"Kovacs's back is practically facing you on the landing," Maya narrates, "and his baton is jammed awkwardly behind your hip!"

- **Remember the Reach Polarity Flip**: When Kovacs held `Reach 2` at standoff distance, Mateo had to step inside (`+2 Δ_ext`). **Now that Mateo is chest-to-chest in `Reach 0` Clinch**, the polarity **flips**: Kovacs's long `Reach 2` steel baton is crowded uselessly (`+4 Δ_ext` to Kovacs!), while unarmed elbows, knees, and throws work at `100%` efficiency!
- **Tick 20 (Mateo — `Grab` into *Kuzushi* `Throw`)**:
  - Sam switches to **Wrestling, Judo & [BJJ](../ttrpg/05-combat/melee_combat.md "Brazilian Jiu-Jitsu — close-range grappling and joint-lock martial art") Grappling (`N = 2`, `KIN 12 / FOR 11 -> C_skill = 11`, `C_combat = floor((11+12)/2) = 11`, `P_base = 11 + 6 = 17`, `B = 5`)** to execute a **`Throw`** (`Base TC 9`, `0.85× POW`, `Guard +1`, `Root +1`).
  - Sam allocates **`4 Tempo / 8 Control / 5 Force`** (`4 + 8 + 5 = 17`; `Effective TC = 9 - (4 - 5) = 10 Ticks`).
  - *"Wait—Kovacs weighs `91 kg` (`MMF = 13.0`)," Sam checks. "Can Mateo actually throw a guy fourteen kilos heavier than him?"*
  - "Let's check **Effective Root**!" Maya points out:
    $$\text{Effective Root} = F_{\text{def}} + \text{MMF}_{\text{def}}$$
    - If Kovacs had planted his feet in a **`Root` maneuver (`+4 Root + floor(C/2)`)** with `Force 6`, his Effective Root would be a brick-wall `6 + 13 + 4 = 23+`!
    - **Instead**, Kovacs just stumbled forward off-balance from his `Control 2` lunge (`Effective Control = 2`, compromised Root!). Mateo's **`Control 8` (*Kuzushi* leverage!) + `Force 5`** converts the `+6` Control gap into pure rotational torque!
  - Sam rolls `N = 2` pairs (`TN_P = 31 - 11 = 20`) against Maya's staggered defense (`-6` Control edge -> `TN_GM = 27`): `15 + 11 = 26 > 20` (`+6`), `10 + 6 + 6 = 22 > 20` (`2` Successes vs. `0`) -> **Clean Success**!
  - **Result**: Mateo pivots his hip under Kovacs's center of mass and slams all `91 kg` of the supervisor flat onto the concrete steps (`0.85 × 15.4 × (5/5) ≈ 13.1` Blunt Impact -> **Tier 2/3 Rib & Back Shock**, **`Prone` (`-4 T_max`, `8 Ticks` just to stand up)**, and the baton skitters down the stairwell)!

---

### 3.4 Exchange 4: Watching `Exertion Marks` vs. `Fatigue Threshold`

Before Mateo grabs the baton and leaps down the last flight of stairs, Maya asks Sam to check one final column on his scratchpad: **Exertion Marks**.

"Look back at the three allocations Sam just ran," Maya says:
- **Exchange 1 (`11 Tempo / 8 Control / 2 Force`)**: Mateo's `Tempo 11` exceeded **`50%` of his Tempo Cap (`14 / 2 = 7`)**, while his `Force 2` stayed below `50%` of `F_max 11` (`5.5`). That adds **`+1` Exertion Mark** (`1 / 17 FT`).
- **Exchange 2 (`6 Tempo / 12 Control / 3 Force`)**: Neither `Tempo` (`6 <= 7`) nor `Force` (`3 <= 5.5`) exceeded `50%` of ceiling! Investing into **Control** cost **`0` Exertion Marks**—you conserved breath!
- **All-Out Blitz Warning**: If Sam had redlined *both* `Tempo > 7` AND `Force > 5.5` (say `10 Tempo / 2 Control / 9 Force`), every swing would pile on **`+2` Exertion Marks**! Once Marks hit **`FT = 17`**, Mateo gains **`+1` Fatigue Level** (`-2 Pool`, `+10% TC`, `+2 Δ_int`)—slowly draining his pool until an opponent with lower raw strength takes him apart cleanly!

### 3.5 Fighting Outnumbered, Shields, High Ground & Smashing Objects

"Quick question before we hit the garage," Devon checks. "What if *two* more guards had piled down into that stairwell behind Kovacs?"

Maya flips open her Tactical Triad summary card to show four close-quarters modifiers:

- **Fighting Outnumbered (Attention Tax)**: Facing `M >= 2` active foes at once trims **`-2` Tactical Pool per extra attacker** (capped at **`-6`** against `4+` foes)—*unless* you pin your back to a wall or hold a narrow doorway chokepoint, which cuts the tax by **`+2`** (so two foes in a narrow stairwell impose **`0` tax**!). You split whatever pool remains into separate `T / C / F` stacks against each foe.
- **Flanking (`> 90°`) & High Ground (`±1.5 m`)**: Catching someone from their blind side slashes their **`Control Cap` by `-4`** and adds **`+4` $\Delta_{\text{ext}}$** against active parries or dodges. Fighting from **1.5+ meters uphill** (like the upper stair steps!) grants **`-2` $\Delta_{\text{ext}}$** and **`+1` melee Reach** striking downward—while fighting uphill costs **`+2` $\Delta_{\text{ext}}$**.
- **Riot Shields, `Keep-Out` Polearms & Icepicks**:
  - A **Clear Riot Shield (`3.2 kg`)** (`Guard +4, Block +4`) stops fists, bricks, and knives (**`PR 5` Edged**, [Protection Rating](../ttrpg/05-combat/ranged_combat_and_armor.md "Protection Rating — armor resistance value that blocks attacks with lower Penetration")) but lets `9mm` bullets punch right through (**`PR 1` Ballistic**). A heavy **Ballistic Breacher Shield (`9.8 kg`)** (`Guard +4, Block +6`) stops handguns and standard rifle ball (**`PR 6` Ballistic**) while letting you fire a pistol one-handed past the viewport.
  - Trying to close past a **`Keep-Out` polearm** (like a long Bo Staff) imposes **at least `+4` $\Delta_{\text{ext}}$** unless you beat the defender's `Tempo`—whereas a narrow **Stiletto / Icepick (`+3 Pen`)** slips straight through soft Kevlar weave gaps (**`PR_Icepick`**)!
- **Smashing Locks, Cameras & Doors (Structural Integrity, [SI](../ttrpg/05-combat/tactical_triad_and_pools.md "Structural Integrity — durability points on inanimate objects before they break"))**:
  - Instead of arbitrary "object Hit Points," inanimate targets sit in four size tiers: **Small (`+4` to hit, `SI 2` — padlock, camera lens)**, **Medium (`+2`, `SI 4` — deadbolt, door hinge, drone rotor)**, **Large (`+0`, `SI 8` — timber door, car panel)**, and **Fortified (`-2`, `SI 14` — concrete pillar, engine block)**. Any hit whose Penetration beats the barrier's `PR` chips off `max(1, Impact - PR)` points of `SI`.

"No wonder boxing coaches tell you to stop throwing wild haymakers in Round 1," Sam says, sliding his red bead off the stairwell strip as Mateo scoops Kovacs's keycard and races toward the parking garage.

---

## 4. Pocket Cheat Sheet: The Six Tactical Triad Archetypes

Keep this mini-card by your dice whenever splitting $P_{\text{eff}} = T + C + F$ in melee:

| Triad Stance | Pool Bias | Classic Real-World Move | Signature Strength & Vulnerability |
| :--- | :--- | :--- | :--- |
| **`TC` (The Probe)** | High **Tempo + Control**, Low Force | Fast boxing jab, stop-thrust, parry-riposte | Finishes fast (`Low TC`), tight `Guard`, `0`–`1` Exertion—but light impact and low `Root`. |
| **`TF` (The Blitz)** | High **Tempo + Force**, Low Control | Lunging overhand, flying knee, bull-rush | Beats slow foes with full `POW`—but exposes `Guard` (`Low C`), begging to get parried (`2×`)! |
| **`CF` (The Finisher)** | High **Control + Force**, Low Tempo | Planted liver hook, hip throw, joint lock | High precision, devastating `POW`, unshakable `Root`—slow on the clock (`High TC`). |
| **Pure `T`** | `60%+` **Tempo** | Full disengage, desperate sprint, snap dodge | Maximum evasion (`+floor(T/2)` vs. hits) and speed—zero stopping power. |
| **Pure `C`** | `60%+` **Control** | Tight high-guard shell, counter-trap wait | Virtually untouchable (`0` Exertion); forces careless attackers to Seize-Initiative stumble. |
| **Pure `F`** | `60%+` **Force** | Telegraphing haymaker, heavy shield slam | Crushes static blocks—wildly slow and wide open to fast counter-jabs. |

---

## 5. Bonus Live Play-Through: Watching the Stairwell Fight on a Battlemap (`Tick 0` $\to$ `Tick 44`)

If you want to see **every single moving piece working together at once**—[OODA](../ttrpg/02-core-mechanics/action_economy_and_ooda.md "Observe, Orient, Decide, Act — reaction score setting starting Tick") entry, battlemap positions, live `Exertion Marks` crossing into `Fatigue Level 1`, bruised limbs, and a backup guard bursting through the door—here is how Maya's table actually played out the full `11`-second brawl on the St. Jude B1 Stairwell map (`12m × 8m`).

*(For this full run, imagine Mateo and Kovacs both enter the stairwell already breathing hard from the corridor chase—so Mateo starts at `Exertion 14 / 17` and Kovacs starts at `Exertion 14 / 16` instead of `0`, letting us watch Fatigue hit live mid-fight!)*

### Setting the Map & Opening Beads (`Tick 0` $\to$ `Tick 6`)

Maya unfolds the **St. Jude Annex B1 Stairwell Landing** map: on the left sits the open steel fire door leading out of the cryogenic server vault (`x = 4m`), in the center runs the concrete stairwell flight, and on the right (`x = 9m`) sits a locked steel service door down to the parking garage.

- **Linnea (`OODA 13 -> Tick 2`)** and **Amara (`OODA 11 -> Tick 4`)** kneel near the top of the landing (`(4.8, 2.3)` and `(4.8, 5.6)`), keeping the cold-storage cartridge safe and holding Amara's loud rifle silent unless things turn lethal.
- **Mateo (`OODA 12 -> Tick 3`)** steps down two concrete steps from `(6.5, 3.8)` to `(7.3, 3.8)` on **`Tick 3`** to measure Kovacs's baton range (`Probe`, `3 Ticks -> Tick 6`).
- **Kovacs (`OODA 10 -> Tick 5`)** sees an unarmed "street kid" stepping into his space and decides to end the fight right there with one crushing overhead baton **Swing** (`Base TC 9`). He commits **`2 Tempo / 4 Control / 11 Force`** (dumping his `Guard` down to `3` and stretching his wind-up to **`12 Ticks`**, landing on **`Tick 17`**!). Because `Force 11` exceeds half his `14` cap, Kovacs ticks up to **`Exertion 15 / 16`**.

At **`Tick 6`**, Maya calls out: *"Lowest bead is Mateo on `Tick 6`—Kovacs's baton is still pulled way back behind his ear until `Tick 17`!"* Sam immediately commits **`11 Tempo / 8 Control / 2 Force`** (`+1` Exertion -> `15 / 17`) on a snapping **`3-Tick` Jab**, driving forward inside Kovacs's baton reach to land on **`Tick 9`**.

![Guide 05 Tick 6 Battlemap — Mateo steps inside Kovacs's baton wind-up for a 3-Tick interrupt jab](../assets/playthroughs/guide05_tick06_interrupt.png)

### Ticks `9` $\to$ `20`: Bloodied Lip, Forearm Bruise & Double Fatigue!

- **`Tick 9` (Mateo's Jab Lands!)**: Sam rolls `3` pairs (`TN_P = 18`): `13 + 9 = 22` (`+6`), `10 + 7 + 6 = 23` (`+6`), and `8 + 7 + 6 = 21` (`3` Successes vs. Maya's `0` -> **Extraordinary Success**!). Even with light `Force 2`, the crisp interrupt (`5.4` Impact) snaps Kovacs's head back against the cinderblock wall—inflicting a **`Tier 2` Facial Shock**, **`+1` Wound Shock** (`Pool 17 -> 15`, `1.25×` slowdown), and **spoiling Kovacs's `Tick 17` haymaker**, bumping him to **`Tick 14`**.
- **`Tick 9 -> Tick 13` (Mateo Presses — And Pays for Overextending)**:
  - Seeing Kovacs rocked, Sam pushes for a quick follow-up body hook (`10 Tempo / 8 Control / 3 Force`, **`4 Ticks`**, landing **`Tick 13`**; `Tempo 10 > 7` adds `+1` Exertion -> `16 / 17`).
  - Desperate, Kovacs jams the steel shaft of his baton across his ribs in a **Grazing Tie (`1` vs. `1`)**! Mateo's hook lands lightly, *but* the baton shaft cracks painfully across Mateo's blocking left forearm (`Raw 3`, `1d20 = 16`):
    - **Damage Taken (Mateo)**: **Tier 1 Forearm Bruise**, trimming **`F_max` by `-2` (`11 -> 9`)**. Mateo passes his [WSR](../ttrpg/06-health-and-survival/health_and_trauma.md "Wound Shock Resistance — saving roll against trauma shock") save cleanly (`14 + 9 = 23 > 14`), taking `0` Wound Shock.
    - **Live Fatigue Trigger (Mateo hits `17 / 17`!)**: That bruising collision adds Mateo's `17th` Exertion Mark—triggering **`Fatigue Level 1`**! His Tactical Pool drops **`-2` (`21 -> 19`)**, actions slow **`1.10×`**, stumble carry widens by `+2` (`-6 -> -8`), and his Exertion tracker resets to **`0 / 17`**.
- **`Tick 14` (Kovacs's Reckless Blitz & Fatigue Trigger)**:
  - Furious and spitting blood (`WS 1`, `Pool 15`, `1.25×` slowdown), Kovacs lunges down the steps with **`6 Tempo / 3 Control / 6 Force`** (`10` Ticks -> lands **`Tick 24`**, `Attack Control = 2`).
  - That fast lunge (`Tempo 6 > 5`) pushes Kovacs to **`16 / 16` Exertion**—hitting **`Fatigue Level 1`** too! His Pool drops to **`13 / 17`**, slowdown climbs to **`1.35×`**, and Exertion resets **`0 / 16`**.
- **`Tick 14 -> Tick 20` (Mateo's `Parry` Trap)**:
  - Sam sees Kovacs barreling in with sloppy `Control 2` and a bruised arm of his own (`Pool 19`, `F_max 9`). Instead of burning more stamina, Sam puts **`5 Tempo / 12 Control / 2 Force`** (`5 + 12 + 2 = 19`, **`0` Exertion Marks!**) into a **`Parry`** (`6 Ticks -> Tick 20`, **`Guard = 12 + 3 = 15`**!).
  - At `Tick 20`, Kovacs's `Attack 2` collides with Mateo's `Guard 15`. Mateo cleanly deflects the baton past his shoulder—and **`Parry`'s `2×` Seize-the-Initiative rule** sends Kovacs stumbling forward **`+8` extra Ticks (`Tick 24 -> Tick 32`)**, off-balance with his back exposed in `Reach 0` Clinch!

![Guide 05 Tick 20 Battlemap — Mateo's Guard 15 Parry redirects Kovacs past him into Clinch](../assets/playthroughs/guide05_tick20_parry_clinch.png)

### Ticks `20` $\to$ `44`: *Kuzushi* Hip Throw & Backup at the Door

- **`Tick 20 -> Tick 30` (Clinch & *Kuzushi* `Throw`)**:
  - Chest-to-chest in `Reach 0`, Kovacs's long baton is jammed uselessly (`+4` penalty). Sam switches to **Grappling** (`P_base 17 - 2 Fatigue = 15`, `B = 5`, `TN_P = 20`) and allocates **`4 Tempo / 7 Control / 4 Force`** (`0` Exertion Marks, `Effective TC = 10 -> Tick 30`) for a hip **`Throw`**.
  - On `Tick 30`, Sam rolls `2` pairs (`15 + 11 = 26 > 20`, `10 + 6 + 6 = 22 > 20` -> **`2` vs. `0` Clean Success**). Mateo pivots his hip under Kovacs's center of gravity and slams all `91 kg` flat onto the concrete (`10.5` Blunt Impact -> **`Tier 3` Rib & Lumbar Shock**)!
  - **Kovacs Drops Hard**: **Wound Shock jumps to `3`** (`Pool 9 / 17`), he hits the deck **`Prone`** (`-4 T_max`, `8` Ticks just to stand), fails his `WSR` save (`Stunned` `8` Ticks), and his baton clatters across the floor to `(9.8, 5.5)`.

![Guide 05 Tick 30 Battlemap — Mateo throws Kovacs Prone onto the landing as backup guard Bauer arrives](../assets/playthroughs/guide05_tick30_kuzushi_throw.png)

- **`Tick 31 -> Tick 44` (Chokepoint Stand & Clean Exit)**:
  - Right on **`Tick 25 -> Tick 31`**, a second guard (**Bauer**, holding a Stun Baton) unlocks the garage door at `(9.5, 6.4)` and rushes onto the lower landing!
  - Because Mateo holds the **narrow stairwell chokepoint (`+2` Outnumbered relief -> `0` Attention Tax against 2 foes)** and stands **`1` meter uphill (`-2` high-ground edge)**, Bauer hesitates when Amara steps onto the landing behind Mateo with her carbine leveled! Mateo kicks the heavy steel fire door wedge shut in Bauer's face (`Tick 37`), giving the whole crew clean cover to slip out the upper garage stairwell onto the rain-swept parking deck by **`Tick 44` (`11.00 seconds`)** with **zero gunshots fired**.

| Combatant | Starting State | End State (`Tick 44`) | Injuries, Ceilings & Fatigue |
| :--- | :--- | :--- | :--- |
| **Mateo Vance** | `21/21` Pool · `Exert 14/17` · `WS 0` | **`19/21` Pool** · `Fatigue 1` (`0/17`) · `WS 0` | **Tier 1 Left Forearm Bruise** (`F_max 11 -> 9`), `1.10×` slowdown, `+2 Δ_int`. Zero `Heat` added! |
| **Kovacs** *(SecOps)* | `17/17` Pool · `Exert 14/16` · `WS 0` | **`9/17` Pool** · `Fatigue 1` · **`WS 3 · Prone`** | **Tier 2 Jaw + Tier 3 Rib/Back Shock**, `Stunned`, baton dropped, out of fight. |
| **Amara & Linnea** | `21` / `13` Pool · Fresh | Full Pools · `0` Shots Fired | Cold-storage cartridge secured; zero gunshots fired indoors. |

---

> **Next Step**: **[Guide 06: Firefights, Ballistics, Zero-HP Trauma & Survival](06-firefights-trauma-and-survival.md)** — Rain, gunsmoke, Kevlar vs. Behind-Armor Blunt Trauma, weapon jams, suppression morale, `10.0`-Unit bleeding, a `6`-second tourniquet under fire, vehicle chases, and surviving the aftermath!
