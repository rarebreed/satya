# Guide 06: Firefights, Ballistics, Zero-HP Trauma & Survival

> **Reference Chapters**: [Ballistics & Firearm Engineering](../ttrpg/05-combat/firearms_and_ballistics.md) · [Ranged Combat, Reliability & Armor](../ttrpg/05-combat/ranged_combat_and_armor.md) · [Expanded Arsenal, Explosives & Gear](../ttrpg/05-combat/arsenal_explosives_and_tactical_gear.md) · [Health, Trauma & Triage](../ttrpg/06-health-and-survival/health_and_trauma.md) · [Movement, Encumbrance & Vehicles](../ttrpg/06-health-and-survival/movement_encumbrance_and_vehicles.md) · [Environmental Hazards & Field Pharmacology](../ttrpg/06-health-and-survival/environmental_hazards_and_survival.md)

---

## 1. Scene Opening: The Rain-Lashed Parking Deck

The heavy garage exit bursts open onto a slick concrete parking deck. Driving coastal rain hammers the asphalt thirty-five meters from Mateo's parked, pre-autonomous sedan (**Wet Rain Pavement**: **`+1` $\Delta_{\text{ext}}$** on sprints, dodges, and vehicle braking!).

Two figures step out behind concrete support pillars near the exit ramp twenty meters away, cutting off the driveway:
- **Pursuer 1 (*Translucent* Security Rifleman)**: Wearing an overt **Lightweight [UHMWPE](../ttrpg/05-combat/ranged_combat_and_armor.md "Ultra-High-Molecular-Weight Polyethylene — lightweight rigid ballistic plate") Patrol Carrier ([PR](../ttrpg/05-combat/ranged_combat_and_armor.md "Protection Rating — armor resistance value compared against bullet Penetration") Ballistic `6`, [BTD](../ttrpg/05-combat/ranged_combat_and_armor.md "Blunt Trauma Damping — how well armor absorbs kinetic shock before bruising ribs") `4`)**, leveling a **`5.56×45mm` M4A1 Carbine** (`R_wpn = 3`, `Acc +2`, `Rel +1`, `Raw Impact 7`, `Base Pen 6`, `Wobble 1`).
- **Pursuer 2 (Hired Street Enforcer)**: Wearing a heavy synth-leather jacket (`PR_Ballistic = 1, BTD = 1`), holding a sear-modified **`"Switch"` Machine Pistol** with a bulky **`50-rd` drum** (`9×19mm`, `R_wpn = 4`, Full-Auto `R = 8`, `Acc -2`, **`Rel -2`**, `Clear Jam 12/28 Ticks`, `Raw Impact 7`, `Base Pen 2`, `Wobble 3`).

"Alright," Maya says, placing beads on the `0–40` Tick strip:
- **Linnea (`OODA 13 -> Tick 2`)** sprints behind a concrete stairwell wall to stay out of the crossfire (`Pure Tempo`).
- **Mateo (`OODA 12 -> Tick 3`)** draws his **Glock 19 Gen6 (`9×19mm` `124 gr` [JHP](../ttrpg/05-combat/firearms_and_ballistics.md "Jacketed Hollow Point — expands rapidly in soft tissue for high stopping power, but stops easily on body armor")**: `R_wpn = 3`, `Acc 0`, `Rel +2`, `Clear Jam 8/20`, `Raw Impact 7`, `Base Pen 1`) from an **inside-the-waistband concealed holster** (`5 Ticks` to draw—slower than a `3-Tick` drop-leg holster, *but* granted `+4` concealment earlier!) and ducks behind a thick concrete pillar wearing his **Concealable [NIJ](../ttrpg/05-combat/ranged_combat_and_armor.md "National Institute of Justice — ballistic body armor testing standard") IIIA Soft Vest (`PR_Ballistic = 4`, `BTD = 2`, covers Chest `[11–14]` & Abdomen `[8–10]`)**.
  - *Mateo's Pistols Envelope (`N = 4`, `DEX 13 / SIG 12 -> C_skill = 12`, `C_combat = 12`)*: **`P_base = 24`** (`B = 8`, `T_max 14`, Ranged `C_max = floor((13+12)/2) = 12`, `F_max 11`).
- **Amara (`OODA 11 -> Tick 4`)** drops behind a reinforced concrete parking bollard with her **semi-auto `5.56mm` patrol carbine** (*Long Guns* `N = 3`, `DEX 12 / SIG 14 -> C_skill = 13`, `C_combat = 12`, **`P_base = 21`**, `B = 7`, `T_max 10`, Ranged `C_max 13`, `F_max 11`).
  - *Wait—check Devon's pack weight!* Amara is lugging `35 kg` of trauma kits, tools, and extra hardware in a **`28L` clamshell assault pack** against her base carry limit `L_base = 13.2 kg` (**`2.65× L_base` = Encumbrance Tier 3!**), which currently slashes **`-6 T_max` (`10 -> 4`)**, adds **`+0.25` physical `TC`**, and **locks out sprinting**! *(Also note: carrying unslung rigid gear longer than `80 cm` bumps your effective encumbrance by `+1` tier for sneaking and climbing.)* She stays anchored behind the bollard for now.

---

## 2. Ranged Triad, Bracing, Recoil Climb & Weapon Jams

![Parking Deck Firefight — Alex Wen in tactical gear bracing over a parked SUV's engine block alongside Amara Okafor behind a heavy concrete pillar, returning carbine fire against distant upper-level security guards](../assets/170_parking_deck_alex_amara_firefight_style_c.webp)

### 2.1 Why Amara Braces First (`Brace: TC 5` $\to$ `Deliberate Aimed Shot: TC 12`)

**Tick 4 (Amara)**: Devon checks the **Ranged Maneuvers** table. "If Amara shoots right away off-hand while under heavy pack weight, she'll need to spend `Force` just to hold her recoil (`R = 3`). Can she brace her carbine across the top of that flat concrete bollard?"

"Smart play!" Maya approves. "**`Brace / Rest Weapon`** costs **`5 Ticks`** (`4 + 1` -> `5 × 1.25 ≈ 6` with Tier 3 load, finishing on **`Tick 10`**), adds **`+2 Guard`**, **`+3 Root`**, **`-1 Δ_ext`**, AND **slashes Effective Recoil $R_{\text{eff}}$ by `-3`!**"

$$R_{\text{eff}} = \max(0,\; R_{\text{wpn}} + \Delta R_{\text{mode}} - 3 \cdot \mathbb{I}_{\text{braced}}) = \max(0,\; 3 + 0 - 3) = \mathbf{0}$$

"Notice what just happened!" Maya points out as Devon preps Amara's follow-up **`Deliberate Aimed Shot` (`Base TC 12`: `4 Decide + 8 Act`)**:
- Because bracing reduced her Effective Recoil to **`0`**, Devon puts zero points into fighting recoil and pours **`12` points straight into `Control`** (**`4 Tempo / 12 Control / 5 Force`**—obeying her `T_max 4` ceiling under the heavy `35 kg` pack)!
- A **Deliberate Aimed Shot** unlocks full weapon Accuracy (`Acc`) plus **`-2 Δ_ext` aim bonus** (plus `-1` from Brace!), letting Amara line up a pinpoint shot past cover!

### 2.2 The `"Switch"` Gunner's Unbraced Burst & Drum Jam (`Rel -2`)

**Tick 5 (Pursuer 2 — `"Switch"` Machine Pistol)**: Behind Maya's screen, the hired gun steps out and hoses Mateo's pillar with a **`Suppressive Full-Auto Zone` burst (`Base TC 9`, Mode Recoil `+4 -> R_eff = 4 + 4 = 8`)**!

Look at how firearm physics catches sloppy gunfighting:
- With a modest pool (`P_base = 18`), he only allocates **`6 Tempo / 4 Control / 4 Force`**—Wait: `Force 4` is **`4` points short** of `R_eff = 8`!
- Compute **Unbraced Recoil Dispersion Penalty**:
  $$\Delta_{\text{ext, recoil}} = \max(0,\; R_{\text{eff}} - F) = 8 - 4 = \mathbf{+4}$$
  The lightweight `9mm` kicks upward wildly (`+4 Δ_ext`, plus `Acc -2`!) across the concrete wall.
- Maya rolls his `N = 3` cascade (`TN_P = 21`, Floor Breach `< 2 - 3 = -1`):
  - **Pair 1**: `7 + 6 = 13 <= 21` (Miss, `-6` carry).
  - **Pair 2**: `2 + 2 - 6 = -2 < -1` (**Floor Breach (`1`)!**).
  - **Pair 3**: `16 + 15 - 6 = 25 > 21` (**`1` stray tumbling bullet tags Mateo's pillar side — Success with Floor Breach!**).
- **Malfunction Check**: Because **Floor Breaches (`1`) exceed Weapon Reliability (`-2`)**, the `50-rd` drum feeds crookedly! One stray `9mm` round clips Mateo—**and the machine pistol stovepipes (`Minor Malfunction`: `12 Ticks` / `3.0s` just to tap-rack and clear!)**.

> [!TIP]
> **GM Coaching — Tolerance vs. Reliability Tells a Story**
> That single `Rel -2` number saved you from rolling separate jam tables every shot! Cheap street-modified drums (`Rel -2`) jam on *any* floor breach (`1 > -2`), duty Glocks (`Rel +2`) only jam if a combatant pushes through `3+` breaches, and rugged AKMs (`Rel +4`) chew through rain and mud untouched—while sacrificing the tight-tolerance `Acc +4` precision of match rifles!

### 2.3 Beyond Basic Rifles: Specialty Ammo, Less-Lethal, Optics & Indoor Blasts

While Amara lines up her shot, Devon asks how other 2035 hardware behaves in a skirmish like this. Maya points to three quick tactical trade-offs:

- **Specialty `12-Gauge` Loads & Silent / Less-Lethal Tools**: Shotguns change personality completely by shell—**`00` Buckshot** (`Impact 11`, `-2` close spread), **Rifled Slugs** (`Impact 10 / Pen 5`, crushing ribs with **`BABT 8`** through soft Kevlar), **Frangible Lock-Busters** (`Pen 6` vs. deadbolts with zero ricochet), or **Beanbags** (`Impact 7`, zero lethal penetration unless hitting the head under `5 m`). Meanwhile, **Bows (`PR_Edged`)** and **Crossbows (`PR_Icepick`)** bypass soft pistol vests quietly (`-9` to `-10 HEA`), and **Tasers / Pepper Spray / 40mm Sponge Rounds** force a **Health / Discipline incapacitation save** where a **Botch** triggers a full **`20-Tick` (`5.0s`) neuromuscular lockout**!
- **Optics Trade-Offs & [EMP](../ttrpg/05-combat/arsenal_explosives_and_tactical_gear.md "Electromagnetic Pulse — surge that disables unshielded powered optics and electronics")**: An etched **1–8× variable scope ([LPVO](../ttrpg/05-combat/arsenal_explosives_and_tactical_gear.md "Low-Power Variable Optic — 1–8× scope with etched glass that still works without batteries or after an EMP"))** (`-2` Aim / `-1` CQB) keeps working even after an electromagnetic surge, whereas a **2035 Smart Ballistic Scope** (`-4` Aim / `+2` CQB) or **Thermal Weapon Sight** loses electronic holdover if fried!
- **Enclosed-Room Blast Reflection (`1.5×`)**: Never toss a grenade indoors casually—walls reflect shockwaves by **`1.5×`** and add **`+4` to the Stun/Tinnitus save**, stretching an `M84` flashbang's blindness from `20 Ticks` outdoors up to **`32 Ticks` (`8.0 seconds`)** inside a small room!

---

## 3. Suppression & Morale Checks (`DIS` Under Fire)

Concrete dust explodes off the pillar inches from Linnea's face as the security rifleman (`Force = 6` -> **`Δ_morale = floor(6 / 2) = +3`**) opens up down the lane!

- **Linnea's Composure Check (Brave but Untested `CUF 0`)**:
  - Even hiding behind a wall, cracking supersonic `5.56mm` rounds force a **Suppression Morale Check**.
  - Linnea has strong willpower (`DIS 13`) plus **`+2` Motivation (`SLF 5`, shielding her crew)** $\implies C_{\text{morale}} = 15 \implies \text{TN}_P = 31 - 15 = \mathbf{16}$. Because she is **untested under live fire (`CUF 0`)**, she rolls **`N = 1` pair with `+2` $\Delta_{\text{int}}$** startle strain (widening a miss stumble to `-8`!).
  - Against Maya's hidden `TN_GM = 21 - 3 = 18`: Elena rolls `11 + 8 = 19 > 16` (`1` Success) vs. Maya's `15 <= 18` (`0`). Linnea stays **`Steady`**—and surviving tonight's firefight earns her first **Live Crisis Exposure Mark** toward `CUF 1`!
- **Wait—watch what happens to the `"Switch"` Gunner!**
  - Two seconds later, Amara's braced carbine round punches cleanly into the `"Switch"` gunner's thigh, while bullets snap overhead (`Δ_morale = +4`).
  - He has weak Discipline (`DIS 9`), mercenary motives (`SLF 14, BLG 7 -> -2` penalty, $\text{TN}_P = 24$), and training-only **`CUF 1`** (`1` pair). He fails cleanly once (`Steady -> Wavering`: **`-2` Pool**, **`Force <= Control`**, **`-2` `D_cog` / `Orient`**, **`+1` OODA Pivot**), then fails a second shock check (`Wavering -> Broken`: **`-4` Pool**, **active offensive `Force = 0`**, **`-4` `D_cog` / `Orient`**, **`+1` drilled hesitation**, **`+2` Pivot**)—dropping back behind a concrete pillar trying desperately to disengage!

---

## 4. Zero Hit Points: Armor (`PR` vs. `BABT`), Hit Locations & Hemorrhage

![BABT & Thigh Wound Behind Pillar A — Mateo slumped behind spalling concrete with a flattened 9mm slug crater in his Kevlar vest and a bleeding thigh wound](../assets/171_babt_and_thigh_wound_pillar_style_c.webp)

Now rewind three seconds to resolve those two bullets hitting **Mateo**—because **this is where *Satya* feels completely unlike any Hit-Point game.**

### 4.1 Hit 1: Stopped by Kevlar, Cracked by `BABT`

The `"Switch"` gunner's stray `9mm` [FMJ](../ttrpg/05-combat/firearms_and_ballistics.md "Full Metal Jacket — copper-clad lead bullet with reliable feeding and balanced barrier penetration") round (`Raw Impact = 7`, `Base Pen = 2`, `Wobble = 3`, `ΔM = +1`) strikes Mateo (`1d20` Hit Location = **`12` -> Chest / Ribcage**).

Sam gulps. "Wait—Mateo's wearing his Concealable **NIJ IIIA Soft Vest (`PR_Ballistic = 4`, `BTD = 2`)**, covering Chest `[11–14]`. Does he take zero damage?"

"Check **Penetration vs. [BABT](../ttrpg/05-combat/ranged_combat_and_armor.md "Behind-Armor Blunt Trauma — blunt rib and organ shock transmitted through flexible armor when a round stops")**!" Maya says, reading off the two-step rule:

1. **Effective Pen & Impact**:
   $$\text{Effective Pen} = 2 + \left\lfloor \frac{1}{2} \right\rfloor = \mathbf{2}, \qquad \text{Effective Raw Impact} = 7 + \left\lfloor \frac{1}{2} \right\rfloor = \mathbf{7}$$
2. **Compare $\text{Effective Pen (2)} \le \text{PR (4)}$**:
   - **The Kevlar weave catches the tumbling lead!** **Zero perforation and zero bleeding!**
   - **HOWEVER**, soft aramid bends inward into his chest wall, delivering **Behind-Armor Blunt Trauma (`BABT`)**:
     $$\text{BABT} = \max(0,\; \text{Effective Raw Impact} - \text{BTD}) = 7 - 2 = \mathbf{5}$$
3. **Result (`Trauma 5` = Tier 2 Moderate Structural Wound on Chest)**:
   - **Cracked Rib**: Mateo's **`Force Cap (F_max)` immediately drops by `-5`** (`11 -> 6`!).
   - **`+1` Wound Shock**: Shrinks his Tactical Pool by **`-2`** (`24 -> 22`) and slows all physical and mental actions by **`+25%` (`1.25×` slowdown)**!
   - **Immediate [WSR](../ttrpg/06-health-and-survival/health_and_trauma.md "Wound Shock Resistance — saving score combining Health and Discipline against trauma shock") Save (`HLT 12 / DIS 11 -> C_P = 11`, `TN_P = 20` vs. `TN_GM = 21 - 2 = 19`)**: Sam rolls `14 + 8 = 22 > 20` (`1` Success vs. `0`) -> Mateo stays upright, wheezing hard around a bruised sternum!

*(Meanwhile, Mateo fires back from **`Cover Peek` (`+3 Cover Guard`, `7 Tempo / 12 Control / 5 Force -> 22` Pool)**—landing two `9mm` JHP rounds into the `"Switch"` shooter's unarmored flank before he breaks!)*

---

### 4.2 Hit 2: Unarmored Thigh Wound, Shock & `10.0`-Unit Bleeding

Before the security rifleman backs down under Amara's suppressive fire, his **`5.56mm` M4A1 (`Raw Impact = 7`, `Base Pen = 6`)** snaps around the pillar with **`+2` Net Successes**:
- **Effective Impact = `7 + floor(2/2) = 8`**, **Effective Pen = `6 + 1 = 7`**.
- Maya rolls `1d20` for Hit Location: **`5` -> Right Thigh (`Femur / Femoral`)**!
- Mateo's soft executive vest only covers `[8–14]` (Abdomen & Chest)—his legs have **`PR = 0`**!

Watch the cascade of anatomical consequences hit Sam's scratchpad all at once:

1. **Tier 3 Severe Structural Wound (`Trauma 8`)**:
   - **Leg Ceiling Slashed**: Mateo's **`Tempo Cap (T_max)` immediately collapses by `-10` (`14 -> 4`)**! Because `T_max (4)` is now *below* his neutral baseline `B = 8`, every physical move automatically adds **`+4` extra Ticks**—and sprinting is **impossible**.
   - **Wound Shock Jumps by `+2` Tiers**: Total **Wound Shock** hits **`3`** (`-6` Tactical Pool -> `24 - 6 = 18` Pool; **`1.75×` action slowdown**!).
   - **Immediate `WSR` Consciousness Save (`TN_P = 20` vs. `TN_GM = 21 - 6 = 15`)**: Sam rolls `10 + 7 = 17 <= 20` (Clean Failure)! Mateo collapses to one knee (**`Stunned` for `8 Ticks`**, drops behind the pillar!).
2. **Grade 3 Major Venous Hemorrhage (`1.0 Unit per 20 Ticks` / `5 seconds`)**:
   - Every human carries **`10.0 Units`** (`~5.0 liters`) of circulating blood.
   - Left untended, Mateo loses **`1.0 Unit` every `5 seconds`**! Once he loses `2.0–3.0 Units` (`Class II`), he takes *another* `+1` Wound Shock and `+2` Fatigue; at `5.0+ Units` lost (`Class IV`), he falls **Unconscious** and suffers fatal cardiac arrest within `60` seconds!

---

## 5. Quick-Release Pack, `6`-Second Tourniquet & Vehicle Escape

Devon looks at the Tick strip in alarm: Amara is behind a bollard `10` meters away, carrying a `35 kg` **Encumbrance Tier 3** pack that stops her from sprinting—and Mateo is bleeding `1.0 Unit` every `20` Ticks!

### 5.1 `4-Tick` Quick-Release & `6`-Second `CAT` Tourniquet

1. **Drop the Heavy Pack (`4 Ticks` / `1.0s`)**:
   - "Amara hits the quick-release shoulder buckle on her `28L` clamshell pack!" Devon declares. *(Different bags drop at different speeds—a duffel drops in `2` Ticks, a sling in `3` Ticks, an assault pack in `4`, and a buckled daypack takes `6`!)*
   - Dropping `22 kg` leaves only her carbine and hip trauma pouch (`~13 kg <= L_base 13.2 kg` -> **Encumbrance Tier 0!**), instantly restoring **`T_max = 10`** and full sprint velocity:
     $$V_{\text{sprint}} = \big(4.0 + 0.35 \times 10\big) \times 1.0 = \mathbf{7.50\text{ m/s}} \quad (\mathbf{1.88\text{ m/Tick}})$$
   - Amara sprints `10` meters across the rain-slick lane into cover beside Mateo in **`~6 Ticks` (`1.5s`)** (`Pure Tempo`, while the security rifleman ducks away under the parking deck alarm!).
2. **Pull & Apply Emergency Combat Tourniquet ([CAT](../ttrpg/06-health-and-survival/health_and_trauma.md "Combat Application Tourniquet — windlass strap that stops severe limb bleeding in 24 Ticks (6 seconds)") — `4` Ticks Pouch + `24` Ticks Application)**:
   - Under cover, Amara snatches her tourniquet from her hip pouch (`4` Ticks) and rolls **First Aid (`N = 1`, `DEX 12 / DIS 12 -> C_P = 12`, `TN_P = 19`)** using a real **CAT Tourniquet (`Δ_tool = 0`)** against `TN_GM = 21` (`Δ_ext = 0`).
   - Devon rolls `13 + 9 = 22 > 19` (`1` Success vs. Maya's `19 <= 21` = `0`).
   - **Clean Success!** After `6.0` seconds (`24 Ticks`), the windlass clicks home above Mateo's thigh wound—clamping the hemorrhage cold at **`2.0 Units` lost** (`8.0 / 10.0 Units` remaining!).

### 5.2 Cover Materials, Vehicle Triad Getaway & Survival Realities

Linnea drags the sedan's rear door open while Amara helps a pale, shivering Mateo into the back seat (`+2` Fatigue from `Class II` blood loss, `Wound Shock 3`). As Linnea turns the ignition, the security rifleman snaps a last `5.56mm` round (`Raw Impact 7, Pen 6`) straight at the car door!

"Does hiding behind a car door stop rifle bullets like in movies?" Sam asks nervously.

"Nope—only the **front engine block (`PR_barrier = 9`)** stops rifle rounds!" Maya warns, checking the **2035 Vehicle & Barrier** profile for Mateo's **Midsize Civilian Sedan (`T/C/F 13 / 12 / 10`, `1,750 kg`, `205 km/h`)**:
- A **Car Door (`PR_barrier = 3`)** stops `9mm` handguns (`Pen 1–3 <= 3`), **but** is completely overmatched by `5.56mm` (`Pen 6 > 3`)!
- The bullet punches straight through the sheet metal with **Residual `Pen = 6 - 3 = 3` and `Impact = 7 - 3 = 4`**, smacking Mateo's door-side Kevlar vest (`PR 4 >= 3`) harmlessly as a dull thud instead of killing him!
- *(Lesson for players: crouch behind **engine blocks (`PR 9`)**, **concrete pillars (`PR 9`)**, or an **armored security truck's cabin (`PR 8`, glass `PR 6`)**, never sofas (`PR 1`), wooden desks (`PR 2`), or civilian car doors (`PR 3`)!)*

Linnea floors the sedan up the wet ramp (`+1` wet-pavement braking penalty!) as a security patrol truck screeches behind them!

"How do car chases—and shooting out of moving cars—work?" Elena asks quickly.

"Exact same **Tactical Triad**, plus real physics for vehicles and passengers!" Maya smiles:
- **Tempo (`T`)** pushes throttle and speed to open the **Chase Range Band** (`Close [15m] -> Medium [50m] -> Long [150m+] -> Lost Visual`).
- **Control (`C`)** threads the rain-slick concrete hairpin corner without spinning out.
- **Force (`F`)** holds traction (`Vehicle Root`) if someone tries a pursuit maneuver bump or clips a plastic bollard.
- **Firing From a Moving Car**: During an **evasive weave or active chase**, a shooter leaning out the window suffers **`+4` aim penalty**, **`+4` extra recoil**, and **Control capped at half `C_max`**—unless firing from a stabilized pintle mount (`+2 / +2`, uncapped).
- **Vehicle Component Shots & [EV](../ttrpg/06-health-and-survival/movement_encumbrance_and_vehicles.md "Electric Vehicle — powered by high-voltage lithium battery packs vulnerable to Thermal Runaway") Battery Fires**: Aiming specifically for **Tires** (`+4`, `PR 1` or Run-Flat `PR 2`) slashes `-4` Vehicle `Control Cap` per blown tire; punching an **Engine Block** (`+4`, `PR 9–10` gas / `PR 6` electric) drops Vehicle `Tempo Cap` to `0`; and perforating an **EV Lithium Battery Pack** (`+6`, `PR 5` armored tray) triggers a **`1,000°C+` Thermal Runaway in `8 Ticks` (`2.0 seconds`)**, flooding the cabin with toxic lithium fumes!

Elena splits `5 Tempo / 6 Control / 2 Force` (`Control` biased for the wet ramp curve!), hits `2` successes on *Driving*, and shoots cleanly out onto the dark, rain-swept arterial road—vanishing into Seattle's brownout traffic before the patrol truck rounds the gate.

---

### 5.3 What Happens Tomorrow Morning (Why Violence & Weather Have Weight)

As everyone packs up dice, Maya reminds them why violence, weather, and recovery have real weight before next week's session:

- **Multi-Week Healing & Daily Sepsis Saves**:
  - Mateo didn't lose "34 of 60 Hit Points" that vanish after an 8-hour nap. His **Tier 2 Cracked Rib** takes **`2–4 weeks`** to knit (`-5 F_max` until healed); his **Tier 3 Thigh Wound** requires sterile stitching at a trusted underground clinic and **`6–12 weeks` of rehabilitation** before he sprints normally again—AND his `9mm` casings in the garage raise citywide **Heat** (`Heat 2 -> 4`).
  - Worse, a dirty field bullet wound forces a **daily Health save against Contamination (`+4` $\Delta_{\text{ext}}$)**! Left untreated, **Stage 1 Localized Infection (`+2 Δ_int`, halts healing)** escalates into **Stage 2 Systemic Sepsis (`-3 FIT/HLT/FOC`, `+2` Fatigue floor)** and fatal **Stage 3 Septic Shock**—unless treated with **Broad-Spectrum Antibiotics (`-6` $\Delta_{\text{ext}}$ on Sepsis saves)**!
- **Field Pharmacology Trade-Offs (No Magic Healing Potions)**:
  - Before reaching the clinic, Amara can dose Mateo with a **Field Analgesic** (`8` Ticks, lasts `2 hours`), cutting **Wound Shock by `-2`**—*at the cost of `-3` to Focus, Analysis, and Speed* from sedation.
  - Conversely, a **Combat Stimulant** (`4` Ticks, lasts `4 hours`) suppresses `2` Fatigue Levels and boosts `OODA` & `FOC` by `+2`, followed by a brutal **`8`-hour crash** (`+2` Fatigue and `+2 Δ_int`); **Marksmanship Beta-Blockers** steady a sniper's or surgeon's hands (`-2 Δ_tool`) while capping sprint fitness (`-2 FIT`).
- **Environmental Hazards Always Obey Physics**:
  - **Cold & Dehydration**: Staying rain-soaked outside drops skin temperature into **Cold Stress (`-3 DEX/TAC`, `+2 Δ_int`)**, while forgetting to hydrate (`3–5 L/day`) pins a Fatigue floor sleep cannot erase.
  - **Falling & Breakfalls**: Jumping a `7-meter` two-story drop onto concrete without rolling inflicts **`Raw 7` (Tier 3 leg fracture!)**, whereas a conscious **Breakfall** (*Parkour / Acrobatics*) shaves **`1.5 meters` per net success**—and landing on an awning or car roof halves impact (`0.50×`).
  - **Fire, Smoke & High Voltage**: Open flame deals `Raw 4` every `4 Ticks` until smothered (`Drop & Roll` in `8 Ticks`), while toxic lithium smoke forces a **`HLT` save every `20 Ticks` (`+8` unmasked, `-6` with a respirator)**. Grabbing a live **`120–240V` wire** triggers **Tetanic Grip Lock** (`FOR/DIS` save to let go!), amplified `+4` if standing in rain puddles!

Next session, **Linnea and Amara** will carry the physical legwork while Mateo runs tactical overwatch, lock-prep, and street intel from a back brace and cane—making every bullet fired tonight echo straight into the story.

---

## 6. Bonus Live Play-Through: Watching the Parking-Deck Firefight on a Battlemap (`Tick 0` $\to$ `Tick 66`)

If you want to see how a real table tracks **every single firefighting rule together**—concealed holster draws, pack weight limits, recoil dispersion, weapon jams, Suppression Morale, armor [BABT](../ttrpg/05-combat/ranged_combat_and_armor.md "Behind-Armor Blunt Trauma — shockwave bruising ribs through flexible armor when a bullet stops"), `10.0`-Unit bleeding, and a `6`-second tourniquet rescue—here is the complete **`16.5`-second battlemap play-through** on the **Guanyin Community Clinic Parking Deck (`22m × 14m`)**.

*(For clarity, this continuous run starts fresh on the deck with Mateo's baseline `F_max 11` and `Fatigue 0`, matching the stats printed in Section 1 above.)*

### Opening Positions & Gear Checks (`Tick 0` $\to$ `Tick 4`)

Maya lays out the rain-lashed parking-deck map (**Wet Rain Pavement**: **`+1` $\Delta_{\text{ext}}$** on sprints, dodges, and vehicle braking). On the left sits the stairwell door they just burst through (`x = 3m`); twenty meters right near the exit ramp, two armed figures step out from beside a parked security pickup truck. Ahead near the top edge waits Mateo's maroon **Midsize Sedan** (`12.5, 2.5`), with a `PR 3` sheet-metal door and a `PR 9` engine block.

Everyone checks their starting Tick bead and gear limits:
- **Linnea (`OODA 13 -> Tick 2`)**: Immediately sprints away from the exit doorway (`Pure Tempo`, `6 Ticks -> Tick 8`) behind the concrete stairwell wall at `(2.8, 5.2)`, keeping the cold-storage drive out of the crossfire.
- **Mateo (`OODA 12 -> Tick 3`)**: Dives behind **Pillar A (`PR 9`, `(5.2, 4.5)`)** and reaches under his jacket for his **Glock 19 Gen6 (`9mm JHP`: `R_wpn 3`, `Rel +2`, `Impact 7 / Pen 1`)**. Because it sits in a concealed inside-the-waistband holster (`5 Ticks` draw vs. `3 Ticks` for an open thigh rig), his gun won't clear leather until **`Tick 8`**. His **NIJ IIIA Vest (`PR 4, BTD 2`)** shields his Chest and Abdomen, leaving his legs unarmored (`PR 0`).
- **Amara (`OODA 11 -> Tick 4`)**: Kneels behind a concrete parking bollard (**`PR 9`, `(5.7, 9.5)`**). Because she is still hauling `35 kg` of tools and medical packs (**Tier 3 Heavy Load**), her **`Tempo Cap` is crushed from `10` down to `4`**, all actions run **`1.25×` slower**, and she **cannot sprint**. Devon wisely uses **`Tick 4`** to **Brace** her `5.56mm` carbine across the top of the concrete bollard (`5 × 1.25 = 6 Ticks -> Tick 10`), wiping her effective recoil from `3` down to **`0`**!
- **The Hostiles**:
  - **Enforcer `E2` (`OODA 10 -> Tick 5`)**: Steps into the open at `(16.2, 9.8)` holding a cheap sear-modified **`"Switch"` Machine Pistol (`R_wpn 4`, Full-Auto `R_eff 8`, `Acc -2`, `Rel -2`, `Clear Jam 12t`)** in a synth-leather jacket (`PR 1`).
  - **Security Rifleman `R1` (`OODA 9 -> Tick 6`)**: Kneels behind **East Pillar 1 (`(18.3, 5.5)`)** wearing a rigid **UHMWPE Carrier (`PR 6, BTD 4`)** with a **`5.56mm` M4A1 (`R_wpn 3`, `Acc +2`, `Rel +1`, `Impact 7 / Pen 6`)**.

![Guide 06 Tick 4 Battlemap — Opening deployment behind Pillar A and Concrete Bollard](../assets/playthroughs/guide06_tick04_opening.webp)

### Ticks `5` $\to$ `16`: Unbraced Full-Auto, Armor `BABT` & The Thigh Shot

- **`Tick 5` (`E2` Sprays Wildly)**: Behind her screen, Maya has `E2` hose Mateo's pillar with an unbraced **`Suppressive Full-Auto` burst (`Base TC 9 -> Tick 14`)**, splitting his `18` Pool into **`6 Tempo / 4 Control / 4 Force`** (`+2` Exertion `2/15`). Because `Force 4` falls `4` points short of his `R_eff 8` full-auto kick, the muzzle climbs brutally (**`+4` recoil dispersion**, plus `Acc -2`!).
- **`Tick 6` (`R1` Opens Up & Forces a Morale Check)**: `R1` lines up his M4A1 (`8 Tempo / 8 Control / 4 Force`, `Force 4 >= R_eff 3`, `Base TC 10 - 2 = 8 -> Tick 14`, plus a `2-Tick` angle shift onto Mateo's pillar = **`Tick 16`**; `+1` Exertion `1/17`). Supersonic `5.56mm` rounds crack inches past Linnea's wall, forcing a **Suppression Morale Check (`Δ_morale +3`)**! Elena rolls Linnea's Discipline (`TN_P = 16` after her selfless shielding bonus): `11 + 8 = 19 > 16` (`1` vs. `0`)—Linnea keeps her nerve and stays **`Steady`**.
- **`Tick 8` (Mateo's `Cover Peek`)**: Glock in hand, Sam leans Mateo carefully around Pillar A (**`Cover Peek`: `+3 Cover Guard`, `Base TC 7`**) committing **`7 Tempo / 12 Control / 5 Force`** (`24` Pool, `TC 8 -> Tick 16`) toward `E2`.
- **`Tick 10` (Amara's Braced Aim)**: Brace complete (`R_eff = 0`, `-1 Δ_ext`), Devon lines up a **`Deliberate Aimed Shot`** (`Base TC 12 × 1.25 = 15 Ticks`) on `E2`. Respecting her Tier 3 **`T_max 4` ceiling**, Devon commits **`4 Tempo / 12 Control / 5 Force`** (`4 <= 4`, `12 <= 13`, `5 <= 11`, sum `21`, `+1` Exertion `1/19`), pushing completion to `15 - (4 - 7) = 18 Ticks` (**`Tick 28`**).
- **`Tick 14` (`E2` Hits Kevlar — And Jams!)**:
  - `E2` rolls `3` pairs (`TN_P = 21`, Floor Breach `< -1`): Pair 1 misses (`7 + 6 = 13`), Pair 2 crashes into a **Floor Breach (`2 + 2 - 6 = -2 < -1`)**, and Pair 3 recovers (`16 + 15 - 6 = 25 > 21`—a stray `9mm` tags Mateo's chest, `1d20 = 12`!)!
  - **Damage Taken (Mateo — `BABT 5` Cracked Rib)**: `Pen 2 <= PR 4`, so Mateo's Kevlar vest stops the bullet with **zero bleeding**—*but* the blunt impact punches through (`7 - BTD 2 = 5`, **`Tier 2` Cracked Rib**!). Mateo's **`Force Cap` drops `-5` (`11 -> 6`)**, he takes **`+1` Wound Shock** (`Pool 24 -> 22`, `1.25×` slowdown), and Sam passes his **`WSR` save (`14 + 8 = 22 > 20`)** to stay on his feet!
  - **Drum Jam (`E2`)**: Because `E2`'s `1` Floor Breach exceeds his drum's `Rel -2`, his `"Switch"` **Stovepipes**—forcing him out of the fight for **`12 Ticks` (`Tick 14 -> Tick 26`)** just to clear it!
- **`Tick 16` (Double Exchange — Mateo Clips `E2`, Then Takes a Rifle Round!)**:
  - Wincing around his bruised chest (`Pool 22`, `F_max 6`), Mateo trims `2` points from his Control (`7 Tempo / 10 Control / 5 Force`, `5 <= 6`) and puts **two `9mm` hollow-points** cleanly into `E2`'s unarmored flank (`+2` Wound Shock!).
  - At the exact same quarter-second, `R1`'s `5.56mm` round (`Impact 8, Pen 7`) catches Mateo's unprotected leg (`1d20 = 5` -> **Right Thigh, `PR 0`**!):
    - **Damage Taken (Mateo — `Tier 3` Thigh Perforation)**: Mateo's **`Tempo Cap` collapses `-10` (`14 -> 4`)** (making sprinting impossible), **Wound Shock jumps to `3`** (`Pool 18 / 24`, **`1.75×` action slowdown!**), Sam fails his `WSR` save (`10 + 7 = 17 <= 20` vs. `TN_GM = 15`), knocking Mateo **`Stunned` for `8 Ticks` (`Tick 16 -> Tick 24`)**, AND a **Grade 3 Hemorrhage** opens—draining **`1.0 Blood Unit` every `20 Ticks` (`Tick 36`, `Tick 56`, ...)**!

![Guide 06 Tick 16 Battlemap — E2 stovepipes while R1 tears Mateo's unarmored thigh and Amara lines up Tick 28](../assets/playthroughs/guide06_tick16_wounds_and_jam.webp)

### Ticks `26` $\to$ `66`: Breaking Morale, Pack Quick-Release & `6`-Second Triage

![6-Second CAT Tourniquet & Sedan Getaway — Amara drops her 22 kg pack to clamp Mateo's thigh behind a pillar while Linnea opens the bullet-dimpled sedan door](../assets/172_cat_tourniquet_sedan_escape_style_c.webp)

- **`Tick 28` (Amara Drops `E2`'s Morale)**: Just two Ticks after `E2` clears his jam, Amara's braced `5.56mm` carbine shot (`-3 Δ_ext` aim bonus, `Acc +2`) punches straight into `E2`'s thigh! Already bleeding and pinned under rifle fire (`Δ_morale +4`), `E2` fails his Discipline Morale check twice in succession (**`Steady -> Wavering -> Broken`**, locking his offensive **`Force = 0`**) and scrambles backward behind East Pillar 2 (`(17.7, 10.7)`).
- **`Tick 28 -> Tick 32` (`4-Tick` Pack Quick-Release)**: Seeing Mateo clutching a spurting thigh behind Pillar A, Devon hits the quick-release buckle on Amara's `28L` clamshell pack (`4` Ticks). Dropping `22 kg` sheds her Tier 3 penalty cleanly (**`Tier 0`**, restoring **`T_max = 10`** and **`1.88 m/Tick`** sprint speed!).
- **`Tick 32 -> Tick 38` (Rescue Sprint, `10 m`)**: Amara sprints across the rain-slick concrete (`Pure Tempo 10`, `6` Ticks), reaching Mateo at **`Tick 38`**. Mid-sprint on **`Tick 36`**, Mateo's thigh pumps out his first **`-1.0 Blood Unit`** (`9.0 / 10.0` Units left).
- **`Tick 38 -> Tick 66` (`CAT` Tourniquet Under Fire)**: Amara snatches her `CAT` tourniquet from her hip pouch (`4` Ticks -> `Tick 42`) and cinches the windlass down (`24` Ticks / `6.0 seconds` -> finishes **`Tick 66`**). Devon rolls *First Aid* (`TN_P = 19`): `13 + 9 = 22 > 19` (**Clean Success!**).
  - Along the way, **`Tick 56`** triggers Mateo's second bleed tick (**`8.0 / 10.0 Units` remaining** -> `Class II` blood loss inflicts **`+2` Fatigue Level**, trimming Mateo's pool to `16 / 24`)—and ten Ticks later at **`Tick 66`**, Amara's tourniquet locks tight, stopping the bleed cold!
- **`Tick 44` (Linnea's Door & The `PR 3` / `PR 4` Save)**: While Amara works the windlass, Linnea dashes to the Sedan (`(11.6, 3.1)`) and swings the rear door open as `R1` fires a parting `5.56mm` shot (`Impact 7, Pen 6`). The steel car door (`PR 3`) strips off half the round's energy (`Residual Pen 3, Impact 4`), and **Mateo's `PR 4` Kevlar vest catches the weakened slug with a dull thud** as Amara hauls him inside!
- **`Tick 66+`**: Elena takes the wheel, splits **`5 Tempo / 6 Control / 2 Force`** (`Control`-biased for the wet `+1` ramp curve!), beats `R1`'s heavier patrol truck (`T/C/F 13/11/15`), and vanishes into Seattle's brownout traffic.

![Guide 06 Tick 44 Battlemap — Pack dropped, Amara clamping CAT tourniquet, Linnea opening Sedan door](../assets/playthroughs/guide06_tick44_tourniquet_getaway.webp)

### End-of-Firefight Condition Summary

| Combatant | Starting State | End State (`Tick 66`) | Wounds, Ceilings & Blood Track |
| :--- | :--- | :--- | :--- |
| **Mateo Vance** | `24/24` Pool · `10.0 U` · `WS 0` | **`16/24` Pool** · **`8.0 / 10.0 U`** · **`WS 3`** | **Tier 2 Cracked Rib** (`F_max -> 6`), **Tier 3 Thigh** (`T_max -> 4`, `1.75×` slow), `Class II` blood loss (`+2` Fatigue), **Bleed Clamped**, `Heat 2 -> 4`. |
| **Amara Okafor** | `21/21` Pool · `Tier 3` (`35 kg`) | **`21/21` Pool** · **`Tier 0` (`13 kg`)** · `WS 0` | Dropped `22 kg` pack; `3/19` Exertion (`Lv 0`); `CAT` tourniquet applied cleanly. |
| **Linnea Cho** | `13/13` Pool · `Steady` | **`13/13` Pool** · `Steady` | Passed Suppression Morale (`+3`); Sedan (`T/C/F 13/12/10`) escapes cleanly. |
| **E2 & R1** *(Hostiles)* | `18` / `20` Pool · `Steady` | `E2` **Broken (`F = 0`, `WS 2`)** / `R1` Outpaced | `E2` jammed drum & broke under `5.56mm` fire; `R1` stopped at ramp. |

---

> **Next Step**: **[Guide 07: Contacts, Cover Identities, Safehouses, Urban Tails & Forensics](07-tradecraft-contacts-cover-and-investigation.md)** — The morning after Guanyin Community Clinic: calling in an underground surgeon, bluffing past a biometric checkpoint, shaking a tail, checking into a Faraday safehouse, and auditing a deepfake smear with Dr. Priya Nair!
