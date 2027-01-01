# Guide 07: Contacts, Cover Identities, Safehouses, Urban Tails & Forensics

> **Reference Chapters**: [Stealth, Awareness & Investigation](../ttrpg/02-core-mechanics/stealth_awareness_and_investigation.md) · [Lifepaths, Contacts, Cover & Heat](../ttrpg/03-character/lifepaths_and_economy.md)

---

## 1. Scene Opening: The Morning After Guanyin Community Clinic

Dawn breaks gray and wet over Seattle. Mateo Vance is slumped across the back seat of his bullet-scarred sedan with an emergency [CAT](../ttrpg/06-health-and-survival/health_and_trauma.md "Combat Application Tourniquet — stops severe limb bleeding in 6 seconds") tourniquet cinched tight above his right thigh wound and two cracked ribs wrapped under his vest. His `9mm` brass and the parking-deck shootout just pushed his **Operational Heat from `2` to `4`** (*Detective Task Force & Facial-Recognition Alerts*).

"We can't walk Mateo into Harborview ER with a fresh `5.56mm` thigh hole," Elena says, glancing at the dashboard clock. "And we definitely can't drive straight to our workshop if a patrol drone caught our license plate."

Maya opens her tradecraft tracker. "Exactly. Today you learn the four systems that keep an underground crew alive *between* firefights: **Contacts**, **Cover Identities**, **Urban Tail Craft & Safehouses**, and **2035 Forensics**."

---

## 2. Calling In a Contact Favor (`Reach`, `Trust`, `Exposure`)

Sam checks Mateo's Lifepath sheet. "Remember my *Neighborhood Clinic / Trade Steward* contact from Stage 1, plus my *Satyang* clinic referral? Let's call Dr. Reyes—an off-the-books trauma nurse practitioner who patches up dockworkers without filing gunshot reports."

Maya writes three simple numbers on an index card for **Dr. Reyes**:
- **Reach (`2` out of `4`)**: Local municipal clinic and grey-market medical supply access (can handle a `Moderate` surgical favor!).
- **Trust (`3` out of `5`)**: Professional respect—she won't turn Mateo in, *unless* his Heat threatens her clinic.
- **Exposure (`1` out of `5`)**: Lightly flagged by medical board auditors once before.

"Emergency sterile bullet extraction and antibiotics at 6:00 AM is a **Moderate Favor (`+4` base difficulty)**," Maya says. "Watch how the contact check works before Sam rolls **Streetwise (`SAV 13 / BEA 11 -> C = 12, TN_P = 19`, `N = 3` pairs)**:"

$$\Delta_{\text{ext, favor}} = \text{Favor Base} - 2(\text{Trust} - 2) + \text{Exposure} + \max(0, \text{Heat} - 2) + 4 \cdot \max(0, \text{Required Reach} - \text{Reach})$$

Plug in the numbers:
1. **Moderate Favor Base**: **`+4`**
2. **Trust (`3`)**: `-2 × (3 - 2) =` **`-2`** *(earns `-2` per point above `2`!)*
3. **Exposure (`1`)**: **`+1`**
4. **Mateo's Operational Heat (`4`)**: `+(4 - 2) =` **`+2`** *(your hot trail scares cautious contacts!)*
5. **Reach Gap (`2` required vs. `2` actual)**: **`0`** *(asking a `Reach 1` street kid for a `Reach 3` passport would add `+4` per missing tier!)*
- **Total Hidden Difficulty**: **`+4 - 2 + 1 + 2 = +5`** ($\text{TN}_{GM} = 21 - 5 = \mathbf{16}$)!

Sam rolls his `3` pairs (`TN_P = 19`): `12 + 8 = 20 > 19` (`+6`), `7 + 6 + 6 = 19 <= 19` (`-6`), `15 + 10 - 6 = 19 <= 19` -> **`S_P = 1` Success**.
Behind the screen, Maya rolls `10 + 7 = 17 > 16` -> **`S_GM = 1` Success**!

"**Grazing Tie (`1` vs. `1`)**!" Maya announces. "Dr. Reyes agrees to meet you at a veterinary back-entrance—**but** she's nervous about your Heat (`+1` Contact Exposure -> `Exposure 2`) and demands **either `1.5×` her usual fee (`$1,200`) OR an open reciprocal favor** to be called in later!"
*(Maya notes: an **Extraordinary Success** would have cut her fee to `0.75×` with `0` extra Exposure, while a **Botch** would have burned the contact outright—spiking Exposure by `+3` and adding `+2` Heat!)*

---

## 3. Layered Cover Identities & "Hiding in Plain Sight"

![Commuter Rail Social Stealth & SDR — Linnea and Amara blend among morning rail riders while quietly clocking a grey autonomous courier van pacing outside](../assets/173_commuter_rail_sdr_tail_style_b.webp)

While Mateo rests on a cot in the back room under broad-spectrum antibiotics, Linnea and Amara need to cross downtown Seattle by commuter rail to pick up a diagnostic workstation from **Dr. Priya Nair**, a former *Altruist* researcher who quietly left the company after Linnea's whistleblowing leak.

"Wait," Devon asks, looking at the station turnstiles. "Mateo's `Heat 4` triggers facial-recognition alerts, and Linnea's `Heat 1` flags corporate portals. How do **Cover Identities** protect us—and why are there *four* tiers of fake IDs?"

Maya taps the **Cover Identity (`Tier 1–4`)** table:

| Cover Tier | Cost (`[Access]`) | Shielding (`PR_id`) | Biometric? | Flag / Burn Limit | Clean Burn Relief |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **Tier 1 (Flash Pass)** | `\$600` (`Class I`) | **`+2`** | No | Flag `4` / Burn `6` | `-2 Heat` |
| **Tier 2 (Clean Alias)** | `\$3,500` (`Class II`) | **`+4`** | No | Flag `6` / Burn `9` | `-4 Heat` |
| **Tier 3 (Deep Legend)** | `\$18,000` (`Class III`) | **`+6`** | **Yes** | Flag `6` / Burn `9` | `-4 Heat` |
| **Tier 4 (State / Sovereign)** | `\$85,000` (`Class IV`) | **`+8`** | **Yes** | Flag `7` / Burn `10` | `-6 Heat` |

"Look at the trap right there in column 4," Maya warns Elena:
- **Linnea holds a `Tier 2` Clean Alias (`PR_id = 4`, Non-Biometric)** from her grassroots organizing days.
  - Against a **Casual Visual Check (`+0`)** or **Basic Database Scan (`+4`)**, her `Tier 2` ID subtracts `-4` from the check smoothly (`+4 - 4 = 0`).
  - **HOWEVER**, if she walks straight into a **Biometric Iris & Gait Checkpoint (`+8`)**, any **Non-Biometric (`Tier 1–2`)** cover suffers an **extra `+6` penalty** (`+8 + 6 - 4 = +10` net)! Only **`Tier 3–4` Biometric Legends** survive iris and gait scanners cleanly.
- **Amara (`Heat 0`)** doesn't even need a forged passport—she slips past the turnstiles using **Social Stealth ("Hiding in Plain Sight")**:
  - Wearing a rented **courier windbreaker and safety vest (`Authentic Uniform: -2` $\Delta_{\text{ext}}$)** while carrying a clipboard blends straight past busy commuters—rolling *Con Artistry / Etiquette* (`BEA 12 / CRE 10 -> C = 11`, `TN_P = 20`) instead of creeping behind pillars! *(Just never walk into a lobby visibly armed or bloodied—that slaps `+8` onto your check, and no fake badge can stop a guard from challenging you!)*
- **Clean-Burning a Cover**: Later, if Linnea realizes Guanyin Clinic's cameras tagged her `Tier 2` alias, she can **burn that alias early** before investigators cross-link it to her real fingerprints, shedding **`-4` Heat** cleanly (or half that if already cross-linked!).

---

## 4. Shaking a Tail (`SDR`) & Returning Hot to a Faraday Safehouse

After meeting **Dr. Priya Nair** at a rainy library annex, Amara notices a matte-gray autonomous courier van matching their pace two blocks back.

"I think we picked up a tail," Devon says. "Do I roll *Stealth* once and lose them?"

"Urban counter-surveillance is a **3-Leg Surveillance Detection Route ([SDR](../ttrpg/02-core-mechanics/stealth_awareness_and_investigation.md "Surveillance Detection Route — multi-leg urban counter-tail path designed to force watchers to expose themselves"))**," Maya explains. "Each leg takes `15–30 minutes` using *Surveillance* (`FOC/SIG`, or defaulting from *Observation* at `+4`)—and you have to pick **how** you're watching:"

- **`Loose Tail` (`-2` risk of spooking them, `+4` harder to track)**: Keeps distance across multiple transit transfers so professional watchers don't realize you spotted them.
- **`Tight Tail` (`+4` risk of burning them, `-2` easier to track)**: Hard corner-stops and double-backs—fast, *but* any **Grazing Tie** or **Floor Breach** alerts the tail immediately!

Devon rolls Amara's *Observation* (`SIG 14 / FOC 10 -> C = 12`, defaulting `+4` -> `TN_P = 23`, `N = 1`) cleanly on Leg 1 (`18 + 9 = 27 > 23` -> **Clean Success**), confirming the gray van ran two impossible left-turn loops. Rather than confronting it, Amara steers the crew through a crowded Pike Place stairwell cut-through and ducks into Priya's **Hardened Faraday Workshop Safehouse** (`SQM 6`, `$8,500/mo`, Reinforced Locks `+6`, **Full Faraday Shielding**).

### 4.1 Returning Hot: The Safehouse Compromise Check

Because Mateo carries **`Heat 4`**, Maya calls for a **Safehouse Compromise Check** when they arrive:
- **Heat Pressure**: `+2` per point of Heat above `3` (`Heat 4 -> +2`).
- **Tailed Penalty**: `+4` if you didn't shake a tail (`0` here because Amara confirmed they broke contact!).
- **Unshielded Electronics**: `+4` if carrying hot phones—**completely negated (`0`)** because Priya's workshop is Faraday-shielded (`-4` Safehouse Modifier!).
- Net hidden difficulty: **`+2 - 4 = -2`** (`TN_GM = 23`). Sam rolls Mateo's *Stealth* (`KIN 12 / FOC 12 -> C = 12`, `TN_P = 19`, `N = 1`): `14 + 8 = 22 > 19` (`1` vs. Maya's `0`).
- **Outcome (`Secure Undetected`)**: The workshop stays clean! *(Had Sam rolled a **Grazing Tie**, it would be **Watched**—giving `15 minutes` to pack out; a **Clean Failure** leaves **`5 minutes` to flee out the bolt-hole** and forces abandoning the safehouse; a **Botch** means **Raid Imminent in `2 minutes`**!)*

---

## 5. Rain Trace Decay & 2035 Synth-Media Deepfake Audits

![Dr. Priya Nair's Deepfake Audit — Comparing forensic telemetry waveforms on ruggedized tablets inside her Faraday-meshed workshop](../assets/174_priya_nair_deepfake_audit_style_b.webp)

Inside the quiet, RF-shielded workshop, Priya sets two encrypted tablets on the workbench. One displays the local news bulletin already circulating across Seattle feeds: *"EX-SYNDICATE GUNMAN MATEO VANCE CAUGHT ON CLINIC CCTV EXECUTING UNARMED NIGHT GUARD."*

Sam stares at the screen. "Wait—Mateo didn't shoot Kovacs! We left him bruised on the stairs with zero gunshots!"

"Welcome to 2035," Priya says calmly, pulling up the frame telemetry. "Two separate investigative clocks matter right now:"

1. **Physical Forensic Trace Decay**:
   - Out on the rain-lashed Guanyin Clinic parking deck, every **`6 hours` of driving rain adds `+4` $\Delta_{\text{ext}}$** to physical forensic recovery (capped at **`+12`**, compared to just `+1 / 24h` indoors!). By morning, tire tracks and shoe prints outside are washed nearly blank, *though* brass casings inside the covered garage still hold unless swept.
2. **2035 [Synth-Media](../ttrpg/02-core-mechanics/stealth_awareness_and_investigation.md "Synthetic Media Audit — forensic detection of AI-generated video, voice, and telemetry deepfakes") Deepfake Audit (*DFIR* or *AI 2.0 Synth-Media*, `ANA 16 / INS 13 -> C = 14`, `TN_P = 17`)**:
   - Checking a deepfake on a tiny smartphone imposes **`+4` $\Delta_{\text{tool}}$**; running it on Priya's **calibrated forensic workstation** grants **`-2` $\Delta_{\text{tool}}$** (`TN_P = 17 - 2 = 15`)!
   - Priya rolls her `4` pairs against the corporate forger's hidden Net Margin (`2`):
     - Pair 1: `11 + 8 = 19 > 15` (`+6`), Pair 2: `9 + 7 + 6 = 22 > 15` (`+6`), Pair 3: `12 + 6 + 6 = 24 > 15` (`+6`), Pair 4: `10 + 9 + 6 = 25 > 15` -> **`4` Successes (`ΔM = +2` Clean Success)**—wait, Elena points out Linnea assisting with `KNO -> PHY` / workstation cross-check (`-2` $\Delta_{\text{ext}}$) pushes Net Margin to **`+3` (Extraordinary Success)**!
   - **Result**: Not only does Priya prove the clip's lighting vectors contradict the annex's emergency strobes (**Clean Success**), her **Extraordinary Success** extracts the **hidden generator watermark, model family, and origin server rack ID**—pointing straight to a *Translucent* black-budget relay hub across town!

---

> **Next Step**: **[Guide 08: Workshops, Custom Hardware, Drones, AI Co-Design & Cyber-Prosthetics](08-engineering-workshops-and-custom-gear.md)** — Inside Priya's Commercial CNC Machine Shop, the crew designs suppressed custom hardware, builds a stealth tilt-rotor drone, audits AI-written code for Verification Debt, and debates clinical cyber-prosthetics!
