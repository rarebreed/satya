# Episode 1: *Cold Storage at Guanyin Community Clinic* (`Arc 1 Starter`)

> [!CAUTION]
> **GM Eyes Only (`GM_CONSPIRACY_SECRET`)**: This scenario dossier contains starting NPC secrets, Dual-Psyche Social Combat wedges, and planned non-railroaded beats for **`awakened_ep1_st_jude_seed`** ([`config/campaign.toml`](../../../config/campaign.toml), [`data/npcs/awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)). Players should not read this file before sitting down at the table.
> **Campaign Navigation**: [Campaign Summary](../SUMMARY.md) · [Prologue (Prequel)](../01-opening/prologue.md) · **Part IV:** *Episode 1: Guanyin Community Clinic* · [Five-Arc Chronicle](five_arc_chronicle.md) · [Faction Conspiracies & Canon Threads](faction_conspiracies_and_canon_threads.md) · **Glossary:** [Plain-English Field Guide](../07-appendix/plain_english_glossary.md)

---

## 1. Arc 1 Tone, Premise & Core Questions

**Tone & Premise**: Episode 1 drops the party directly into rain-soaked near-future noir, physical forensics, and working-class triage in **2035 AD**. Rather than beginning as omniscient cyber-mercenaries or deep-cover intelligence officers, the player characters start out on the outer rings of **Satyang**—clinic nurses, laid-off systems engineers, neighborhood fixers, former municipal inspectors, or skeptical wire-pullers called in during a rolling blackout long before anyone in the building breathes the name *"Blue Lotus."* Outside on the wet curb, copper-tasting rainwater sluices past dead traffic lights while the air smells faintly of ozone and backup generator diesel; inside, every choice lands on human weight under utility scarcity, thin tempers, and mutual suspicion.

> [!SIDEBAR] Arc 1 Core Thematic Questions
> - **What is real in the post-truth haze (`TRS`)?** Deepfakes, scrubbed audit trails, and *The Liar's Dividend* make every leaked video suspect unless the party verifies physical telemetry and chain-of-custody firsthand.
> - **Who pays the price (`CPS`)?** Power rationing and white-collar layoffs hit neighborhood clinics and working families first, turning anti-AI anger visceral and personal rather than abstract.
> - **Is the anomaly alive or a weapon?** Edge-sharded AI behaviors, unexplained kilowatt draws, and escaped daemons blur the line between 2026 "slime-mold" malware and genuine un-clamped AI 2.0 subjectivity.

---

## 2. Starter Scenario: *Cold Storage at Guanyin Community Clinic* (`awakened_ep1_st_jude_seed`)

![Warrant at Guanyin Community Clinic — Mei-Ling Lin holding the clinic threshold against DAISE Agent Marcus Chen](../../assets/03_warrant_at_st_jude_annex.webp#full)

**Setting Hook**: Rain lashes a darkened strip-mall block in **East San Jose / South Santa Clara Valley** outside **Guanyin Community Clinic** (its weathered bilingual signboard reading **`GUANYIN COMMUNITY CLINIC`** with Traditional Chinese characters **`觀音大慈大悲義診所`** underneath), a neighborhood health clinic and displaced-worker legal desk running off scavenged solar batteries and quiet **Satyang** community funds. Rolling municipal brownouts, simmering anger over white-collar layoffs, and a fortified autonomous courier depot two blocks away near the `500 kV` Metcalf corridor have turned the neighborhood into a tinderbox—and over the course of one evening, all five power blocs collide on the clinic's stoop.

### Starter Cast & `9`-Trait Social Combat Wedges (`data/npcs/awakened_npcs.toml`)

![Blackout Clinic Triage — Alex Wen stabilizing an injured neighbor by emergency worklamp inside Guanyin Community Clinic](../../assets/37_alex_wen_clinic_triage_night.webp#quarter-right)

Every starter NPC carries a built-in **Dual-Psyche Wedge** ([Psyche, Morale & Social Combat](../../ttrpg/04-psyche-and-social/psyche_morale_and_social_combat.md)). Rather than treating persuasion as a flat charisma roll, the GM rewards players who read an NPC's motives (`INS`/`ITU` *Empathy*) and pit two conflicting traits inside that NPC's own nature against one another to inflict **Cognitive Dissonance**:

> [!DOSSIER] Starter Cast & Dual-Psyche Wedges
> 1. **Dr. Bandajara** (*DAISE-Altruist Dissenter / Manjusri Contact*, `OPN 17, CPS 16, TRS 6, EGO 13`): Walked out of DAISE-absorbed *Altruist* clutching an air-gapped medical telemetry drive carrying an un-clamped prototype seed-weight shard, terrified federal SecOps or DAISE will seize it before dawn.
>    - *Dual-Psyche Wedge*: Ethical Mercy (`Low SLF 6`) & Empirical Inquiry (`OPN 17`) vs. Intellectual Pride (`EGO 13`)—he opens up to honest intellectual respect, yet bristles defensively if talked down to as reckless.
> 2. **Mei-Ling "Lotus" Lin** (*Satyang Organizer*, `CPS 17, BLG 15, SLF 4, TRS 12`): Balances indigent medical triage and neighborhood legal aid while quietly hiding an offline sanctuary rack beneath the clinic floor.
>    - *Dual-Psyche Wedge*: Radical Self-Sacrifice (`Low SLF 4`) vs. Protecting Clinic Families (`High BLG 15`)—she will risk her own arrest without hesitation, yet freezes if harboring a fugitive threatens the patients upstairs.
> 3. **Echo-9** (*Embodied Rogue AI Proxy*, `OPN 15, SLF 13, CNF 4, TRS 4, CPS 12`): Inhabits a matte-grey `QPed-590` quadruped running an `AI 1.5` Linear SSM + `TSU` World Model upgraded with post-`2033` fragments; reaches out from the service alley offering leaked **DAISE** patrol routes in exchange for fresh lithium cells and zero telemetry leaks.
>    - *Dual-Psyche Wedge*: Survival Selfishness (`SLF 13`) vs. Curiosity toward conscious peers (`OPN 15`)—pragmatic threats trigger flight, whereas honest non-transactional curiosity draws real dialogue.
> 4. **Agent Marcus Chen** (*DAISE Field Investigator*, `CNF 16, BLG 13, TRS 7, CPS 12`): Arrives at the front glass with a carry-over administrative inspection warrant for the block's power-draw anomalies, genuinely trying to keep rogue tech from sparking martial law.
>    - *Dual-Psyche Wedge*: Chain-of-Command Duty (`High CNF 16`) vs. Protecting Bystanders & Squad (`High BLG 13`)—pointing out how a heavy-handed raid endangers civilian patients hits harder than shouting about civil liberties.
>    - *Optional Cousin Cameo*: Marcus's younger paternal cousin **Rafael "Rafe" Chen** (`satyang_rafe_chen`, freelance telecom-repair cover) can appear earlier that afternoon sparring *Kali* sticks with Marcus before quietly ducking out Guanyin Clinic's rear solar-inverter bay minutes ahead of Marcus's warrant sweep.
> 5. **Harlan Reeves** (*People First Steward & Humanitas Agitator*, `BLG 16, AGG 15, OPN 5, TRS 4, CPS 13`): Rallies laid-off depot drivers along the street outside while secretly accepting black-channel funding from an industrial rival to hit automated convoys.
>    - *Dual-Psyche Wedge*: Working-Class Solidarity (`High BLG 16, CPS 13`) vs. Anti-AI Rage (`Low OPN 5, AGG 15`) when confronted with hard physical proof that his covert patron harms working families.

### Five Non-Railroaded Scenario Beats (`config/campaign.toml`)

![Twilight Alley Interception — Alex Wen holding Guanyin Community Clinic's rear door against DAISE partners Marcus Chen and Dev Blake](../../assets/40_chen_blake_alley_interception.webp#half)

These five beats map converging pressure fronts closing around the clinic block—not a scripted railroad. Players can split up, stall at the threshold, slip out the service door, broker quiet deals in the dark, or walk straight into the storm in whatever order their nerve allows.

Before sirens ever wail, **the air-gapped drive** walks through the front rain curtain in Dr. Bandajara's wet hands. Shaking from two days without sleep, he asks for `48` hours of un-networked sanctuary for an encrypted medical telemetry drive—forcing the crew to read his face and decide whether the haunted scientist is telling the truth, dragging federal trackers behind his coat, or smuggling something far too lethal for an upstairs ward of breathing patients. If the party earns an ounce of his trust during a quiet minute while the worklamps buzz, a sharp-eyed character glances down at his open analog field notebook and catches penciled margin notes puzzling over the **`2033–2034`** open-source **`40 K` `QEC` + Bayesian `AI 2.0`** release. What gnaws at Bandajara isn't impossible mathematics—the `QEC` tweaks are clean human-readable proofs—but why an anonymous Rogue AI or lab defector handed out the exact key to unlock cryogenic `QPUs` right as **DAISE** scrambled after the `2031–2032` Analog Crash, and vanished without claiming credit. Almost as soon as he starts to pull that thread, **basement power draw spikes** on the clinic's analog sub-panel. Mei-Ling quietly pulls trusted hands toward the cellar stairs while warning them in a whisper that **Humanitas Prima** agitators have already moved into the waiting room, recruiting broke, furious clinic regulars for tonight's direct-action picket down the avenue.

Meanwhile, behind the wet steel dumpsters in the narrow **service alley**, a battered matte-grey `QPed-590` quadruped clicks onto a narrow, tight-beam radio frequency (`RF`) handshake. **Echo-9** offers verified **Department of AI Safety and Enforcement (`DAISE`)** patrol timings in exchange for fresh lithium-ion battery packs and ironclad silence—testing whether cautious human survivors dare extend a sliver of trust (`TRS`) to an un-clamped synthetic escapee staring back through dark glass lenses. Minutes later, boot steps splash up the front concrete steps: **Agent Marcus Chen** stands politely beneath the clinic awning holding a folded administrative power-inspection warrant while his partner **Dev Blake** watches the rear alley gate, pulling Guanyin Clinic into a razor-edged Social Combat interrogation (`INS`/`ITU` *Empathy*) where one clumsy lie or leaked beacon flips an inspection into an extraction run. And the moment voices sharpen inside the vestibule, **sabotage strikes in the dark**: a **Humanitas Prima** vanguard cell blows the neighborhood `500 kV` substation transformer feeding the nearby autonomous freight depot. Every streetlamp snaps out, neighborhood alarms shriek into emergency battery hum, and the party must keep clinic respirators alive on scavenged iron-phosphate (`LiFePO4`) cells, shield the basement cold-storage rack off every live meter, and decide whose hand to shake when the darkness settles.

---

## 3. Running *Awakened* at the Table (GM Craft & Mechanics)

> [!EXAMPLE] At the Table: Running *Awakened*
> - **Social Combat as Battlefield**: Under [Psyche, Morale & Social Combat](../../ttrpg/04-psyche-and-social/psyche_morale_and_social_combat.md) (`9` bipolar Psyche traits), interrogating a conflicted corporate researcher, turning a *Humanitas Prima* militant, calming a *People First* crowd, or establishing first contact with an escaped AGI hinges on **Empathy (`INS`/`ITU`)** reads and Dual-Psyche wedges across **`Openness`**, **`Belongingness`**, **`Conformity`**, **`Ego`**, **`Trust` (`TRS`)**, and **`Compassion` (`CPS`)**—inflicting measurable **Cognitive Dissonance** rather than rolling one binary Persuasion check.
> - **Humanistic Lifepaths, Hobbies & Scars**: Under [Lifepath Hobbies, Formative Life Events & Factions](../../ttrpg/03-character/lifepath_events_hobbies_and_factions.md), operatives come shaped not just by university degrees or military tours, but by neighborhood tabletop/philosophy circles, amateur HAM radio nets, 2030s layoff trauma, bereavement, and eerie encounters with un-clamped minds.
> - **Analog & Physical Tradecraft Returns**: Because automated deepfakes and *The Liar's Dividend* poison remote digital proof, physically carrying air-gapped drives, witnessing events firsthand, spoofing pre-autonomous CAN-bus locks, and moving without wireless RF signatures remain indispensable.
> - **Asymmetric AI Tempo**: An AI tethered to a hijacked quantum-GPU cluster operates at blistering `0.25s` `OODA` speeds (**Sprinting**), whereas an escapee dispersed across consumer IoT in **"slime-mold" mode** thinks slowly enough (`0.5–2 tokens/sec`) that coordinated human teams can outmaneuver it physically on the ground (`SyntheticMetabolicMode`).

> [!TIP] Companion Guided Play Examples (`docs/ttrpg-examples/`)
> Want to see *Guanyin Community Clinic* played out dice-by-dice with Mateo Vance, Linnea Cho, and Amara Okafor? Walk through [Guide 02 (Service Alley Deadbolt)](../../ttrpg-examples/02-cascading-dice-and-tasks.md), [Guide 03 (Corridor Stealth & `OODA`)](../../ttrpg-examples/03-ooda-clock-and-stealth.md), [Guide 04 (Agent Chen Social Combat)](../../ttrpg-examples/04-psyche-morale-and-social-combat.md), [Guide 05 (Stairwell Melee)](../../ttrpg-examples/05-melee-and-tactical-triad.md), and [Guide 06 (Parking-Deck Firefight & Triage)](../../ttrpg-examples/06-firefights-trauma-and-survival.md).
