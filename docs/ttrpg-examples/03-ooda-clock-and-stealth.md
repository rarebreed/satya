# Guide 03: The `0.25s` Count-Up Clock, `OODA` & Multi-Sensory Stealth

> **Reference Chapters**: [Action Economy, OODA Loop & Time Scales](../ttrpg/02-core-mechanics/action_economy_and_ooda.md) · [Stealth, Passive Awareness & Active Observation](../ttrpg/02-core-mechanics/stealth_awareness_and_investigation.md) · [Characteristics & Derived Metrics](../ttrpg/03-character/characteristics_and_aptitudes.md)

---

## 1. Leaving Turn-Based Habits at the Door

With the steel service door eased open, cold conditioned air washes out across the crew's boots. Ahead stretches a windowless cinderblock corridor leading toward the cold-storage server bay. A single emergency status light hums weakly fifty feet down the hall.

"Okay," Sam says, reaching for a single `d20`. "Let's roll Initiative—and on my turn I'll take one Move action down the hall and ready an attack."

Maya holds up a hand with a laugh. "Leave *D&D*'s 6-second turn carousel in the parking lot! In *Satya*, nobody waits patiently in a circle while everyone else freezes for six seconds. Time runs on a **continuous `0.25`-second Count-Up Tick Clock**."

She slides a long strip of cardstock across the center of the table, numbered cleanly from `0` to `40`, and places three colored glass beads beside it: red for Mateo, blue for Linnea, green for Amara.

"Don't panic—you don't track Ticks while walking down an empty hallway," Maya adds. "Right now we stay in normal **Narrative Time**. We only drop beads onto this Tick strip the *instant* split-second timing decides who shoots, ducks, interrupts, or gets caught first."

### 1.1 The Four Time Benchmarks Every Player Should Memorize

Maya taps the margin of her cardstock strip:

| Unit | Ticks | Real Time | What Happens at That Pace |
| :--- | :---: | :---: | :--- |
| **`1 Tick`** | `1` | **`0.25 seconds`** | Visual reaction latency (`250 ms`); dropping an item; a single shouted word; pulling a trigger already on target. |
| **`1 Second`** | `4` | **`1.00 second`** | A snap-jab, a quick sidestep, or `~7.5 m` of full-tilt sprinting. |
| **`1 Tactical Window`** | `20` | **`5.00 seconds`** | One cycle on the Combat Tracker—usually `2–3` crisp exchanges. |
| **`1 Minute`** | `240` | **`60.0 seconds`** | Arterial/venous bleed ticks, holding breath underwater, and longer lock/hack sequences. |

> [!TIP]
> **GM Coaching — Running the Paper Tick Strip Effortlessly**
> Never pre-roll `20` turns ahead. Keep a strip numbered `1–40` (or reuse `1–20` looping like a clock face) and simply call out: **"Clock is on Tick 6—who's lowest?"** Whoever holds the lowest Tick moves their bead forward by their action's **Effective Time Cost ([TC](../ttrpg/02-core-mechanics/action_economy_and_ooda.md "Time Cost — how many 0.25-second Ticks an action consumes after your speed and decision modifiers"))**, and play advances smoothly to whoever is lowest next. In the Satya [CARPG](../ttrpg/SUMMARY.md "Computer-Assisted Roleplaying Game — optional digital companion") software, the Combat Tracker advances this exact strip automatically.

---

## 2. Multi-Sensory Stealth in the Blacked-Out Corridor (`Observe`)

![Blacked-Out Corridor Stealth — Amara signaling quiet stillness beside coolant pipes in emergency red light as Mateo and Linnea freeze mid-step](../assets/162_blacked_out_corridor_stealth_style_c.webp)

"Before anyone draws a bead on a clock," Maya says, "we have to see if the night patrol catches you slipping past the generator hall. How fast are you moving down this corridor, what's on the floor, and what's in your hands?"

Devon checks Amara's gear weight (`< 13.2 kg` -> **Encumbrance Tier 0**). "Amara moves ahead slowly—silent heel-to-toe."

"Good," Maya nods. "That's **Stealth Creep** (`18%` of sprint speed, about `0.34 m/Tick` or `1.35 m/s`—so forty feet takes roughly ten seconds). Moving at **Stealth Creep** gives **`+0` penalty** to your *Stealth* check. If someone tries a faster **Combat Glide** (`0.65 m/Tick`), that adds **`+4` $\Delta_{\text{ext}}$** to *Stealth*, and **Running** adds **`+8`**!"

Sam glances at Mateo's sling bag. "What about gear clatter?"

"Every **Encumbrance Tier above Tier 1** adds **`+2` $\Delta_{\text{ext}}$** to *Stealth*," Maya tells him. "Mateo dropped his heavy duffel by the fence, so he's wearing light patrol gear (`Tier 1`)—zero noise penalty."

### 2.1 Passive Awareness (`0` Ticks) vs. Active Observation (`6` Ticks) & The Alertness Ladder

"Watch how *Satya* keeps guards realistic instead of turning every rent-a-cop into an all-seeing radar dish," Maya says, pointing to her guard notes:

1. **Background Passive Awareness (`0` Ticks, free)**:
   - Unalerted guards don't get their full combat skill dice! Behind the screen, an off-guard sentry uses **General Awareness ([AWR](../ttrpg/02-core-mechanics/stealth_awareness_and_investigation.md "General Awareness — passive alertness score: floor((max(Sight, Hearing) + Focus + Intuition) / 3)"))** (`floor((max(Sight, Hearing) + Focus + Intuition) / 3)`), rolled with **only `1` pair** because they're on a **Routine Bored Patrol (`+2` easier for you)**—plus **Watch Duty Fatigue** (`+1` per 2 hours on shift, up to `+4` on an 8-hour graveyard watch!).
2. **Active Observation (`6` Ticks / `1.5s` Room Sweep)**:
   - Spending **`6` Ticks** lets an observer isolate **one specific sensory channel** (Sight, Hearing, Touch, Smell, Taste, or Intuition), unlock their **full *Observation* pairs**, and bring **Night-Vision Goggles ([NVG](../ttrpg/02-core-mechanics/stealth_awareness_and_investigation.md "Night-Vision Goggles — Gen 3+ light amplification that cuts moonlight darkness penalties from +6 down to +1"))** or **Thermal Optics ([FLIR](../ttrpg/02-core-mechanics/stealth_awareness_and_investigation.md "Forward-Looking Infrared — thermal imaging that sees body heat straight through darkness and smoke unless thermally baffled"))** to bear.
3. **The 4-Stage Alertness Ladder (`Level 0 -> 1 -> 2 -> 3`)**:
   - Guards don't flip straight from "clueless" to "opening fire with pinpoint accuracy":
     - **`Level 0` (Unaware)**: Suffers a massive **`+8` to `+12` Tick Surprise Freeze** if ambushed.
     - **`Level 1` (Suspicious)**: Triggered by a **Grazing Tie** or **Floor Breach**! Shifts to High Alert (`-2` harder for you, full active dice) with a **`+4` Freeze**—and *only* an **Extraordinary Success** (`ΔM >= +3`) calms them back down to `Level 0`.
     - **`Level 2` (Searching)**: Triggered by a **Clean Failure**—calls backup and sweeps chokepoints (`+0` Freeze).
     - **`Level 3` (Compromised)**: Triggered by a **Botch**—full combat clock engaged!

### 2.2 Four Distinct Sensory & Digital Channels

Maya pulls out her dice cup to resolve the corridor infiltration across distinct channels:

1. **Sight (`SIG / FOC`) — Darkness, Flashlights & Thermal**:
   - The power outage leaves the corridor in **near-total indoor darkness** (`+6` penalty against a guard's `SIG` check—or **`-6` bonus** to the infiltrators' *Stealth*! Complete pitch-black darkness is `+10` / `-10`, where Gen 3+ `NVG` still suffers `+4` while `FLIR` sees heat clearly at `+0` unless you wear a thermal-baffled cloak!).
   - Suddenly, a pale beam sweeps across the far T-junction. "A patrol guard is checking doors with a tactical flashlight!" Maya warns. "Inside that narrow beam, lighting drops to `+0`—*but* waving an active flashlight across a dark hall gives **you** a **`-6` bonus** to spot *him* from fifty feet away!"
2. **Hearing (`HEA / FOC`) — Broken Glass vs. Air-Conditioner Hum**:
   - "Amara spots dry drywall dust and a broken fluorescent tube right by the stairwell door," Maya narrates. "Walking across **broken glass or a metal grate** adds **`+6` noise penalty**, *but* the basement **[HVAC](../ttrpg/02-core-mechanics/stealth_awareness_and_investigation.md "Heating, Ventilation, and Air Conditioning — steady mechanical airflow humming in the corridor") hum** gives **`-2` ambient noise mask** (`+4` net on the glass). Devon, roll Amara's *Stealth* (`KIN 12 / FOC 10 -> C_P = 11`, `TN_P = 20`, `N = 3` pairs)."
   - Devon rolls: `14 + 9 = 23 > 20` (`+6`), `10 + 7 + 6 = 23 > 20` (`+6`), `11 + 8 + 6 = 25 > 20` -> **`S_P = 3` Successes!**
   - Behind the screen, the bored guard on hour 4 of his shift (`AWR 10`, `N = 1` pair, `+2` bored + `+2` watch fatigue + `-4` net glass/HVAC = `TN_GM = 21`) rolls `13 + 9 = 22 > 21` -> `S_GM = 1`. Amara beats him `3` to `1`—her soft moccasins step right over every shard without moving him off `Level 0 Unaware`!
3. **Digital / Radio Hygiene & Smell (`OLF / INS`)**:
   - Maya checks their gear before they round the corner: *"Did everyone seal their phones in **Faraday pouches**?"* Elena and Sam nod quickly—leaving an active smartphone or Bluetooth wearable broadcasting adds **`+4`** against radio sweeps and **auto-pings 2035 checkpoints** whenever your `Heat >= 3`!
   - Then Maya turns to Devon: "You don't even have to roll—with Amara's **Smell (`OLF 12`)**, the recycled vent draft carries warm **gun-cleaning solvent and stale menthol smoke** right around the stairwell corner. Someone's stationed *inside* the stairwell landing, not just walking the hall!"
4. **Intuition (`ITU / INS`) — The Sixth-Sense Warning**:
   - As Elena's Linnea steps up beside Mateo, Maya checks Linnea's high **Intuition (`14`) & Insight (`15`)** (`C_P = floor(29/2) = 14`, `TN_P = 17`, *Observation* `N=1`) privately against a shifting vibration in the corridor.
   - Elena rolls `12 + 9 = 21 > 17` (`1` success) right as a second door clicks behind them. *"You don't hear boots yet,"* Maya whispers to Elena, *"but the hair on the back of Linnea's neck stands straight up. Someone on the far side of the cold-storage fire door just touched the panic bar."*

*(Looking for how to shake a street tail, slip past facial recognition in disguise, or verify a forged security clip? Those tradecraft rules are walked through step by step in **[Guide 07](07-tradecraft-contacts-cover-and-investigation.md)**.)*

---

## 3. Entering the Clock: 4-Pillar `OODA` & "Quick Thinking" (`D_cog`)

![Entering the OODA Clock at Tick 1 — Linnea and Mateo shifting weight into reaction as a startled contractor pushes open the basement fire door thirty feet ahead](../assets/163_fire_door_ooda_entry_tick1_style_c.webp)

*Click-clack.* The heavy steel fire door swings inward thirty feet ahead! A startled *Translucent* security contractor steps straight into the corridor holding a flashlight and a belted baton.

"Everyone—onto the Tick strip!" Maya calls out. "Let's calculate where each of you enters the clock using **Boyd's 4-Pillar [OODA Loop](../ttrpg/02-core-mechanics/action_economy_and_ooda.md "Observe, Orient, Decide, Act — military decision cycle governing who acts first and how fast you pivot")**."

### 3.1 How Your Mind and Body Set Your Starting Tick

Maya writes the two quick formulas on the corner of the map:

$$D_{\text{cog}} = \left\lfloor \frac{\max(\text{ANA}, \text{CRE}) + \text{FOC}}{2} \right\rfloor, \qquad \text{OODA} = \left\lfloor \frac{\text{ITU} + \text{INS} + D_{\text{cog}} + \text{SPD}}{4} \right\rfloor$$

$$\text{Tick}_{\text{start}} = \max(1,\; 15 - \text{OODA} - \text{Awareness Margin} - \text{Orient}_{\text{skill}}) + \text{Freeze} + \text{Startle}_{\text{CUF}}$$

"Look at the four letters of **O-O-D-A**," Maya points out while everyone checks their sheet:
- **Observe (`ITU`)**: Spotting the danger first.
- **Orient (`INS` + Domain Skill + [CUF](../ttrpg/04-psyche-and-social/psyche_morale_and_social_combat.md#35-crisis-composure--coolness-under-fire-cuf "Crisis Composure / Coolness Under Fire — stress inoculation (0–6; training capped at 1)"))**: Understanding what that shadow actually means—combining innate `INS` with **Domain Skill Pattern Recognition** (`+floor(N / 2)`, up to `+3`), gated by `CUF` (`0` or `1`) during unexpected crises and degraded if Morale falters.
- **Decide ([D_cog](../ttrpg/02-core-mechanics/action_economy_and_ooda.md "Quick Thinking — average of highest Analysis/Creativity and Focus, shaving Decide Ticks"): `ANA` or `CRE` + `FOC`)**: **"Quick Thinking"**—choosing a move fast without freezing!
- **Act (`SPD`)**: Physical muscle snap.

Watch how the glass beads land on the paper strip *(because the crew already heard the door click and prepared, nobody suffers unexpected crisis startle—though in a zero-warning ambush, an unblooded character at `CUF 0` eats **`+4` Startle Ticks** and `CUF 1` eats **`+2`**, while `CUF 2+` never flinches)*:

1. **Elena (Linnea Cho, `CUF 0`)** — `SPD 10`, `ANA 13 / CRE 12 / FOC 13 -> D_cog = 13`, `ITU 14`, `INS 15`:
   $$\text{OODA} = \left\lfloor \frac{14 + 15 + 13 + 10}{4} \right\rfloor = \left\lfloor \frac{52}{4} \right\rfloor = \mathbf{13} \implies \text{Tick}_{\text{start}} = 15 - 13 = \mathbf{Tick\ 2}$$
   *(Notice Elena's jaw drop: because she spotted the door click first, Linnea's sharp Intuition `14`, Insight `15`, and Quick Thinking `13` put the non-combatant ethicist **ahead** of Mateo on a planned entry—whereas in a sudden gunfight ambush, her untested `CUF 0` would tack on **`+4` Startle Ticks**!)*
2. **Sam (Mateo Vance, `CUF 2` *Lethal Violence*)** — `SPD 14`, `ANA 13 / CRE 10 / FOC 12 -> D_cog = 12`, `ITU 13`, `INS 12`:
   $$\text{OODA} = \left\lfloor \frac{13 + 12 + 12 + 14}{4} \right\rfloor = \left\lfloor \frac{51}{4} \right\rfloor = \mathbf{12} \implies \text{Tick}_{\text{start}} = 15 - 12 = \mathbf{Tick\ 3}$$
3. **Devon (Amara Okafor, `CUF 2` *Catastrophe/Medical* $\to$ `CUF 1` *Violence*)** — `SPD 10`, `D_cog = 10`, `ITU 10`, `INS 14`:
   $$\text{OODA} = \left\lfloor \frac{10 + 14 + 10 + 10}{4} \right\rfloor = \mathbf{11} \implies \text{Tick}_{\text{start}} = 15 - 11 = \mathbf{Tick\ 4}$$
4. **The Startled Guard (`Level 0` Unaware — Ambushed, `CUF 0`)**:
   - Base `OODA 9` would put him on `Tick 6`—**but** because Amara smelled him coming and Linnea read the door click while he walked blind out of bright breakroom light into darkness, he eats **`+4` Surprise Freeze** plus **`+4` unblooded `CUF 0` Startle Ticks**!
   - Maya drops his bead all the way back at **`Tick 14`** (`6 + 4 + 4` Ticks = `2.0 seconds` of *"Wait—who's there?!"* confusion).

---

## 4. Two-Component Time Costs: Why `D_cog` Beats Raw Muscle

"Wait," Sam says, studying the Base Time Cost (`Base TC`) column. "Why does an action show two numbers in parentheses, like `8 (5 + 3)`?"

"Because *Satya* splits every action's Base Time Cost into **Decision Ticks (`TC_decide`)** plus **Execution Ticks (`TC_act`)**!" Maya explains:

$$\text{Base TC} = \text{TC}_{\text{decide}} + \text{TC}_{\text{act}}$$

- **Drilled Reflexes (`TC_decide = 1–2`)**: A jab, a parry, or dropping an empty magazine uses muscle memory (`Orient -> Act`), bypassing long deliberation. Even better, once a skill reaches **`N >= 4`**, **Skill Reflex Compression** shaves `-1 Tick` off `TC_decide` (`-2 Ticks` at `N >= 6`)—though during a **sudden unoriented crisis**, `CUF 0` caps compression at `0` and `CUF 1` caps it at `1`, so a tournament martial artist (`N = 5, CUF 0`) executes effortlessly in a sanctioned ring yet hesitates on the opening exchange of a real street ambush!
- **Complex or Improvised Decisions (`TC_decide = 3–6`)**: Scanning a chaotic room, faking out a defender, clearing a mystery jam, or improvising an environmental trick forces your brain to think—and **Quick Thinking (`D_cog`)** shaves **`-1 Tick` per `+2` points above `10`**:
  $$\Delta\text{TC}_{\text{decide}} = -\left\lfloor \frac{D_{\text{cog}} - 10}{2} \right\rfloor$$

### 4.1 Quick Thinking vs. Pure Physical Speed (Worked Contrast)

"Here's why you never dump Analysis, Creativity, or Focus just to max out Speed," Maya illustrates on her scratchpad.

Suppose on **Tick 2**, a heavy magnetic fire-door lock is about to slam shut, and **Linnea (`D_cog 13`, `SPD 10`)** wants to jam a folding aluminum doorstop/fire extinguisher under the closer arm (**Improvise Environmental Action**: `Base TC = 8`, split into **`5 Decide + 3 Act`**).

- **Linnea (`D_cog 13`)**:
  $$\Delta\text{TC}_{\text{decide}} = -\left\lfloor \frac{13 - 10}{2} \right\rfloor = \mathbf{-1\text{ Tick}}$$
  Her effective time cost is `(5 - 1) + 3 = 7 Ticks` (`Tick 2 + 7 = Tick 9`!).
- **Compare a Sharp Tactician (`D_cog 16, SPD 10`) vs. a Slow-Thinking Athlete (`D_cog 8, SPD 15`)** doing that exact same `8-Tick` improvisation:
  - **Sharp Tactician (`D_cog 16`)**: Shaves `-3` off `TC_decide` (`5 - 3 = 2` Decide + `3` Act) = **`5 Ticks` (`1.25s`)**!
  - **Slow Athlete (`D_cog 8, SPD 15`)**: Hesitates `+1` on `TC_decide` (`5 + 1 = 6` Decide) while shaving `-2` physical Ticks off `TC_act` (`3 - 2 = 1` Act) = **`7 Ticks` (`1.75s`)**!
  - **Result**: The Quick Thinker finishes **`0.5 seconds` faster** despite having `5` less physical Speed!

---

## 5. Declaration vs. Completion & Mid-Action `OODA` Pivots

Back at the corridor, Maya walks the beads forward tick by tick!

- **Tick 2 (Linnea — Lowest Bead!)**: Elena decides Linnea doesn't want a gunshot echoing down a clinic annex. She starts a **Deliberate Active Room Scan (`Base TC 6 = 5 Decide + 1 Act`)** on the startled guard's badge, belt, and radio mic (`-1` Decide from `D_cog 13` -> **`5 Ticks`**, finishing on **`Tick 7`**). Maya moves the blue bead to `7`.
- **Tick 3 (Mateo — Next Lowest Bead!)**: Sam checks the strip: the guard is frozen until `Tick 14`.
  - "Mateo slips forward six meters in a quiet **Combat Glide** and grabs the guard's radio lapel mic before he can yell," Sam says.
  - Maya estimates the fast glide + grab (`Base TC = 10` ticks total, finishing on **`Tick 13`**). Sam slides the red bead to `13`.
- **Tick 4 (Amara)**: Devon keeps Amara crouched low (`Cover` / `Ready` posture, **`TC 4`** -> **`Tick 8`**) watching the far stairwell corner where she smelled tobacco smoke!

### 5.1 The Surprise Interruption at `Tick 6` (`OODA Reset`)

Maya counts up: `"Tick 5... Tick 6!"`

Suddenly, the stairwell door behind Amara rattles open! A *second* guard—the smoker Amara smelled—steps out holding a cup of coffee and locks eyes on Mateo mid-stride down the hall (`Tick 6`)!

Sam freezes. "Wait—Mateo isn't done gliding toward Guard #1 until `Tick 13`! Is he stuck walking helplessly in the open for another `7` Ticks?!"

"Never!" Maya shakes her head. "In *Satya*, you can **abort any in-progress action on the spot** and pivot to a new reaction—like diving behind a heavy cryo-freezer cart or drawing your Glock. You only pay the **`OODA Reset Penalty`** to dump your old plan and lock onto the new threat:"

$$\text{OODA Reset Ticks} = \text{clamp}\!\left(7 - \left\lfloor \frac{D_{\text{cog}} + \text{ITU} + \text{Orient}_{\text{skill}} + N_{\text{CUF}}}{5} \right\rfloor + \Delta\text{Pivot}_{\text{morale}},\; 1,\; 5\right)$$

Sam runs Mateo's numbers (`D_cog 12`, `ITU 13`, *Pistols / Street* `N = 4 -> +2` Orient, `CUF 2`, **Steady** Morale):
1. Add Quick Thinking, Intuition, Domain Skill Orient, and `CUF`: `12 + 13 + 2 + 2 = 29`.
2. Divide by `5`: `floor(29 / 5) = 5`.
3. Subtract from `7` (`+0` Steady Morale, clamped `1–5` Ticks):
   $$\text{OODA Reset} = 7 - 5 = \mathbf{2\text{ Ticks}}\text{ (`0.50s`)!}$$

"Mateo dumps his old plan in **half a second (`Tick 6 -> Tick 8`)**," Maya announces, "and immediately drops behind the steel freezer cart (**Drop Behind Cover: `3 Ticks`** -> finished by **`Tick 11`**)!"

"Compare what happens if a tunnel-visioned green guard (`D_cog 7, ITU 7, N = 0, CUF 0` -> `14`, $\lfloor 14/5 \rfloor = 2$) tries to pivot mid-swing," Maya adds. "He burns **`7 - 2 = 5 Ticks` (`1.25s`)** just getting his brain out of gear—and if he's **Wavering** (`+1`), **Broken** (`+2`), **Enraged** (`+2` tunnel vision), or **Panicked** (locked at `5`), his pivot stalls out completely! When both minds and bodies run on the same `0.25`-second clock, conditioned composure, skill, and clear thinking keep you alive."

- **Tick 7 (Linnea finishes her Scan!)**: Linnea's blue bead lands right on `Tick 7`. From her quick read, Maya whispers to Elena: *"Guard #1 isn't some hardened mercenary—his hand is shaking near a cheap plastic zip-tie pouch, and his *Translucent* contractor patch looks three weeks old. He's terrified."*

### 5.2 Wait—What Slows Ticks Down? (Action Slowdown Multiplier, Morale & Reflexes)

"Quick question before we jump into the server room," Devon checks. "What if Amara was exhausted (**Fatigue Level `2`**) and wounded (**Wound Shock `1`**)—does her `10-Tick` sprint or tourniquet still take `10 Ticks`?"

"No—that's where your **action slowdown multiplier** bites hard," Maya explains:

$$\text{Slowdown Multiplier} = 1.0 + (0.10 \times \text{Fatigue Level}) + (0.25 \times \text{Wound Shock}) + \Delta_{\text{encumbrance}}$$

- **Fatigue `2` (`+0.20`) + Wound Shock `1` (`+0.25`)** puts your body at **`1.45×`**! A crisp `10-Tick` (`2.5s`) action suddenly stretches to **`round(10 × 1.45) = 15 Ticks` (`3.75s`)**—while draining **`-6`** off your Tactical Pool so you can't easily buy that time back with `Tempo`!
- **Psychological States Slow the Mind (`D_cog`, `Orient` & Pivots)**: **Wavering** (`-2` `D_cog` & `Orient`, `+1` Pivot), **Broken** (`-4` `D_cog` & `Orient`, `+1` drilled hesitation, `+2` Pivot), and **Panic** (`-6`, Pivot locked `5`) bog down cognitive processing without multiplying raw muscle twitch—while **Rage** creates asymmetric **tunnel vision** (`0` $D_{\text{cog}}$ loss straight ahead, yet **`-4` `Orient` and `+2` Pivot** against flankers or feints).
- Conversely, **drilled mastery (`N >= 4`)** unlocks Boyd's *Implicit Guidance & Control* shortcut, shaving **`-1` Decide Tick** (`-2` at `N >= 6`, once past any unblooded `CUF 0–1` shock gate) down to the reflex floor so practiced hands keep moving smoothly even under chaos.

### 5.3 Table Cheat Sheet: Watching the Beads Move (`Tick 1` $\to$ `Tick 14`)

Here is exactly how Maya's `0–40` paper strip looked across those `3.5 seconds` so you can picture it on your own table:

| Current Clock | Lowest Bead | Who Acts / Finishes | Action & Effective Cost | Bead Moves To |
| :---: | :---: | :--- | :--- | :---: |
| `Tick 2` | Blue | **Linnea** enters (`OODA 13`) | Starts *Active Room Scan* (`5 Ticks`) | `Tick 7` |
| `Tick 3` | Red | **Mateo** enters (`OODA 12`) | Starts *Combat Glide + Mic Grab* (`10 Ticks`) | `Tick 13` |
| `Tick 4` | Green | **Amara** enters (`OODA 11`) | Takes *Overwatch / Ready* on stairwell (`4 Ticks`) | `Tick 8` |
| `Tick 6` | Interrupt! | Guard #2 opens stairwell! | **Mateo aborts (`2-Tick` OODA Reset)** -> *Drop Behind Cover* (`3 Ticks`) | `Tick 11` |
| `Tick 7` | Blue | **Linnea** finishes Scan | Spots Guard #1's nervous contractor badge & shaking hand | `Tick 7` (Next move) |
| `Tick 8` | Green | **Amara** ready trigger | Steps smoothly to intercept Guard #2 before he drops his coffee! | `Tick 14` |
| `Tick 14` | Black | **Guard #1** (`Tick 6 + 8` freeze) | Finally finishes blinking out of bright light—too late! | — |

---

> **Next Step**: **[Guide 04: Psyche, Friction, Morale & Social Combat](04-psyche-morale-and-social-combat.md)** — Inside the cold-storage vault, the party corners lead engineer Dr. Marcus Hale—and Elena fights a full tactical battle using words, empathy, and **Cognitive Dissonance** instead of bullets!
