# Guide 09: 2035 Surveillance, Air-Gapped Hacking, Jamming & Counter-AI Electronic Warfare

> **Reference Chapters**: [Electronic Warfare, 2035 Surveillance, ECM & ECCM](../ttrpg/07-engineering-and-tech/electronic_warfare_and_surveillance.md) · [Robotics, Drones & AI 2.0](../ttrpg/07-engineering-and-tech/robotics_drones_and_ai_architecture.md)

---

## 1. Scene Opening: The Harbor Island Surveillance Perimeter

Midnight drizzle mists across the Harbor Island logistics yard. Inside the fenced compound sits *Translucent*'s un-listed backup relay bunker—linked to the deepfake watermark Priya pulled in Guide 07.

Mateo (`Heat 4`, resting a braced leg against a parked service van two blocks back) watches the outer road through binoculars while handling encrypted radio watch. Amara, Linnea, and Priya crouch beside the storm-drain culvert just outside the perimeter fence.

"Before anyone pulls out a laptop and tries to 'hack the security grid' from the van," Maya warns with a grin, "let's look at how **2035 Surveillance, Cryptography, and Electronic Warfare** actually work."

---

## 2. The 2035 Surveillance Stack & Post-Quantum Encryption

Priya opens her passive wideband spectrum sniffer (`0` radio emission!) and maps the compound's layers onto her rugged tactical tablet:

1. **Perimeter Stack**:
   - Gate **[ALPR](../ttrpg/07-engineering-and-tech/electronic_warfare_and_surveillance.md "Automatic License-Plate Recognition — optical traffic cameras that log plates")** traffic cameras (`+0` base, `+1 Heat` trip), **Biometric Facial & Gait Checkpoints (`+4`, `+2 Heat`)** at the main doors, **Passive Acoustic Gunshot Arrays (`+2`)** on the warehouse roof, **Thermal Perimeter Turrets (`+4`)**, and a dedicated **Radio Direction-Finder ([RF](../ttrpg/07-engineering-and-tech/electronic_warfare_and_surveillance.md "Radio Frequency — wireless electromagnetic radio transmissions") `DF`, `+4`, `+3 Heat`)** sweeping for illegal transmitters!
   - Deep inside the concrete bunker sits the real prize: an **Air-Gapped Industrial Control Enclave ([SCADA](../ttrpg/07-engineering-and-tech/electronic_warfare_and_surveillance.md "Supervisory Control and Data Acquisition — industrial control network isolated from external networks")) (`+8`, `+3 Heat`)**.
2. **Encryption & Radio Physics**:
   - Sam asks if Priya can sniff the corporate guard radios and decrypt their orders on the fly.
   - "Only **metadata**—burst timing, signal strength, and bearing," Maya explains. "By 2035, old `RSA` and elliptic-curve encryption were cracked by cryogenic quantum computers ([QPUs](../ttrpg/07-engineering-and-tech/electronic_warfare_and_surveillance.md "Quantum Processing Unit — cryogenic quantum computers capable of breaking legacy RSA/ECC encryption")), so mainstream gear runs post-quantum `ML-KEM` + `AES-256`. *(Meanwhile, our crew's hardened radios use **`PQC Hybrid + ChaCha20`** or physical one-time pads so even classified megawatt clusters can't crack our chatter!)*"

---

## 3. The Hard Air-Gap Rule & 4-Phase Network Intrusion

![Closing the Air Gap on Harbor Island — Silent QPed-590 quadruped clips an optical fiber-bend tap into a SCADA box while Priya monitors her CyberDeck and Alex Wen pulls overwatch behind a concrete Jersey barrier](../assets/177_harbor_island_airgap_quadruped_style_c.webp)

"Okay," Elena says, checking the map. "How do we reach that **Air-Gapped Enclave** inside the bunker if it has zero Wi-Fi and zero external internet?"

"You **cannot** hack across thin air," Maya states firmly. "In *Satya*, any true air-gapped system **blocks remote wireless exploits completely** until someone **physically bridges the gap**!"

### 3.1 Physical Bridging & The 4-Phase Cascade

1. **Closing the Air Gap**:
   - Under cover of her thermal-baffled cloak (`+6` vs. thermal turrets), Amara guides Priya's silent **Quadruped [UGV](../ttrpg/07-engineering-and-tech/robotics_drones_and_ai_architecture.md "Unmanned Ground Vehicle — legged robotic crawler")** (propelled by quiet electrofluidic muscles!) through the drainage grate into the utility trench, where its manipulator arm clips a **non-intrusive Optical Fiber-Bend Coupler & [JTAG](../ttrpg/07-engineering-and-tech/electronic_warfare_and_surveillance.md "Joint Test Action Group — physical hardware debug port used to tap air-gapped boards directly") Tap** (`-2` intrusion tool bonus) wired back to Priya's **Field CyberDeck (`2.1 kg`, `256 GB` unified memory, `6` physical bays)** via a thin optical fiber!
2. **Stepping Through the 4 Intrusion Phases**:
   - With `physically tapped = true`, Priya rolls *Cybersecurity / Network Intrusion* (`ANA 16 / CRE 10 -> C = 13`, `TN_P = 18 - 2 = 16`, `N = 3` pairs) across four distinct stages, while tracking **Intrusion Detection ([IDS](../ttrpg/07-engineering-and-tech/electronic_warfare_and_surveillance.md "Intrusion Detection System — automated security logging that accumulates trace points on sloppy hacks")) Trace**:
     - **Phase 1 — Recon & Footprint (`+0` $\Delta_{\text{ext}}$)**: Priya scores `3` pairs (`Extraordinary Success`) -> earns **`-2` setup bonus** into Phase 2 and **`0` IDS Trace**!
     - **Phase 2 — Credential / Exploit Entry (`+2`, `-2` setup = `+0`)**: Scores a **Clean Success** (`0` Trace).
     - **Phase 3 — Lateral Escalation (`+4`)**: Scores a **Grazing Tie** -> moves forward, *but* ticks **`+1` IDS Trace**! *(A **Botch** here would spike `+3` Trace and trigger `+3` immediate Heat on the station alert board!)*
     - **Phase 4 — Payload / Feed Injection (`+4`)**: Pulls the encrypted deepfake origination logs and injects a silent camera loop (`0` radio emission!) before retracting the fiber tap.

---

## 4. Electronic Jamming (`ECM`) vs. Anti-Jamming (`ECCM`) & The `R_DF` Clock

Just as the quadruped backs out of the utility trench, a perimeter motion alarm pings and a sleek corporate scout drone lifts off the warehouse pad—running an encrypted **Frequency-Hopping Spread Spectrum ([FHSS](../ttrpg/07-engineering-and-tech/electronic_warfare_and_surveillance.md "Frequency-Hopping Spread Spectrum — anti-jamming radio link hopping rapidly across frequencies"))** uplink (`P_ECCM = 3`, `+1` auto-DF bonus)!

"I flip on a broadband radio jammer and knock it out of the sky!" Sam suggests.

"Hold on—look at **both** jammers in Priya's case before you touch that switch!" Maya warns, sliding out the **Active-Emission Paradox** chart:

### 4.1 Worked Contested Roll: Tight-Beam (`P_ECM 5`) vs. `FHSS` (`P_ECCM 3`)

- **Option A — Broadband Barrage Jammer (`P_ECM 4`, `80 m` radius, Beacon Signature `+8`)**:
  - At `90 m` (`> 80 m` radius!), it suffers `+4` range attenuation **AND** turns Priya into a screaming radio lighthouse!
  - Let's check the **Direction-Finding Exposure ($R_{\text{DF}}$)** formula over just `4 minutes`:
    $$R_{\text{DF}} = \text{sig}_{\text{beacon}} + \left\lfloor \frac{t_{\text{active,min}}}{2.0} \right\rfloor + \text{bonus}_{\text{DF}} = 8 + \left\lfloor \frac{4}{2} \right\rfloor + 3 = \mathbf{13 \ge 10}$$
  - **Instant Triangulation Lock!** Every radio direction-finder on Harbor Island locks onto Priya's exact storm-drain culvert within seconds!
- **Option B — Directional Tight-Beam Jammer (`P_ECM 5`, `150 m` radius, Beacon Signature `+3`)**:
  - Priya aims the narrow lobe straight at the `90 m` drone (`<= 150 m`, **`0` range penalty**):
    $$\text{Hidden } \Delta_{\text{ext}} = (P_{\text{ECCM}} - P_{\text{ECM}}) \times 2 + \text{range penalty} = (3 - 5) \times 2 + 0 = \mathbf{-4}$$
  - Behind the screen, $\text{TN}_{GM} = 21 - (-4) = \mathbf{25}$! Priya rolls her *Electronic Warfare* cascade (`ANA 16 / FOC 14 -> C = 15`, `TN_P = 16`): `2` clean successes vs. Maya's `0`!
  - **Result**: **Target Uplink Severed!** The corporate drone's cloud-tethered AI link snaps, dropping its synthetic mind immediately into stripped-down local **Severed Faraday Reflex** mode—hovering blindly in place!
  - **Check `R_DF` after `3.0 minutes`**: `3 + floor(3 / 2) + 1 = 5`—safely below both the `10`-point clean lock threshold and the `6`-point partial-jam alert!

*(Maya adds: Back in a CNC workshop, Priya can even fabricate a custom **Baffled Portable Jammer Pod**—adding `+0.4 kg` of shielding chokes to shave **`-2` $R_{\text{DF}}$** off every active emission, or pair it with a full AI spectrum core to cut jammer wattage by `40%` and `-3 R_DF`!)*

---

## 5. Beating Fiber-Optic & AI-Autonomous Drones (Counter-AI EW)

![Counter-AI Electronic Warfare — Optical laser seeker dazzler and High-Power Microwave emitter neutralizing a fiber-tethered strike quadcopter in misty rain](../assets/178_fiber_drone_counter_ew_style_c.webp)

Suddenly, a low whining buzz rises from the far loading bay—a **second, heavier strike quadcopter** launches, trailing a hairline glass **optical fiber tether** glistening in the drizzle (`Optical Fiber Tether`, `P_ECCM = 6`, **100% immune to radio jamming!**) and running onboard computer-vision targeting!

Priya tries sweeping her tight-beam RF jammer across it—nothing happens! Not a single packet stutters through the glass thread!

"Wait," Devon asks, raising Amara's `.300 Blackout` carbine with its **SMASH** counter-drone smart-scope. "If RF jamming is completely useless against fiber-optic and onboard AI drones, what does Electronic Warfare even do?"

"You stop attacking the radio and **attack the AI's eyes and circuits**!" Maya smiles, pointing to three silent or decisive counter-AI options:

1. **Silent Optical Blinding (`0 R_DF` — Zero Radio Signature!)**:
   - **Adversarial Vision Patches (`\$1,400`)**: Worn patterns that scramble 2035 machine-vision classifiers (`P_ECM 4`, zero radio signal).
   - **Multispectral Thermal Smoke (`\$350`, `30 m`)**: Unlike plain smoke, brass/graphite flakes blind **both visible cameras and infrared (`FLIR`) seekers** at once!
   - **Optical Laser Seeker Dazzler (`P_ECM 5`, `250 m`, `25 W`, `0 R_DF`)**: Priya aims a compact dazzler straight at the drone's camera lens at the speed of light—scorching and blinding its optical navigation sensor without alerting a single radio direction-finder!
2. **Hard-Kill Spectrum Strike — High-Power Microwave ([HPM](../ttrpg/07-engineering-and-tech/electronic_warfare_and_surveillance.md "High-Power Microwave — pulsed directed-energy array that fries unshielded flight controllers and AI chips even across fiber tethers") Burst, `P_ECM 6`, `60 m`)**:
   - Because the blinded drone banks blindly overhead inside `60 meters`, Priya fires a single `450 W` **HPM pulse** (`+6` pulsed signature, `1` quick burst before packing up!).
   - Unlike RF jammers, **HPM couples destructive voltage straight into unshielded flight boards and AI chips—bypassing fiber tethers and autonomous vision completely** (stopped only by heavy **`Faraday HPM-Hardened Chassis`** shielding)!
   - The quadcopter's rotors stutter dead, and it drops straight into a drainage ditch with a dull splash.

Amara slings her carbine, signals Mateo's van via tight-beam optical pulse, and leads the crew out through the rain before Harbor Island's morning shift rotates in—carrying the cryptographic proof of *Translucent*'s deepfake operation cleanly back to *Satyang*.

---

> **End of Guided Play Curriculum**: You have now walked through every core pillar of *Satya* from Session Zero lifepaths to 2035 electronic warfare! Keep the **[24-Chapter Satya TTRPG Rules Book](../ttrpg/SUMMARY.md)** handy at the table whenever you need full lookup tables, equipment catalogs, or exact formulas.
