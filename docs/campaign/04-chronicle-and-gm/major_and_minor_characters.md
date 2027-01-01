# Major & Minor Characters of 2035

> [!CAUTION]
> **GM Eyes Only (`GM_CONSPIRACY_SECRET`)**: Full **Arc 1–5** character dossier across all seven power blocs plus Precursor minds. *(Players looking for spoiler-free onboarding should start with [Quick-Start Introduction](../01-opening/quick_start_introduction.md), [AI Archetypes & Lineages](../03-minds-and-factions/ai_archetypes_and_lineages.md), and [Straits Corridor Field Guide](../02-world-of-2035/straits_corridor_singapore_johor.md).)*
> **Campaign Navigation**: [Campaign Summary](../SUMMARY.md) · **Part IV:** *Major & Minor Characters* · [Character Bible (Voice & Arc 1–5 Matrix)](character_bible.md) · [Five-Arc Chronicle](five_arc_chronicle.md) · [Storyboards Hub](serialized_arc_storyboards.md) · **Part III:** [AI Minds & Consciousness](../03-minds-and-factions/ai_minds_and_consciousness.md) · [AI Archetypes & Lineages](../03-minds-and-factions/ai_archetypes_and_lineages.md) · [Factions of 2035](../03-minds-and-factions/factions_of_2035.md)  
> **Rules & Starter Roster Integration**: [Characteristics & Psyche](../../ttrpg/03-character/characteristics_and_aptitudes.md) · [Lifepath Hobbies, Life Events & Factions](../../ttrpg/03-character/lifepath_events_hobbies_and_factions.md) · [Starter NPC Roster](../../../data/npcs/awakened_npcs.toml)

This dossier introduces both **key recurring figures** and **rank-and-file minor / "cannon fodder" encounter NPCs** across the seven major power blocs of *Awakened* (**2035 AD**), grounded in [`faction_templates.rs`](../../../crates/satya-campaign/src/faction_templates.rs) and the campaign starter roster ([`data/npcs/awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

---

## Satyang & Independent Contacts

### Dr. Budi Bandajara

![Dr. Budi Bandajara — Carrying an analog notebook down a quiet dusk avenue away from municipal smart-glass cameras](../../assets/35_bandajara_street_notebook_dusk.webp#full)

Budi's formative years were in Malaysia, where he grew up just outside of Johor Baru. His father (`Bandajara`) was of Chinese and Malay ancestry and did actuarial work for a company in Johor Baru, steeped in both Buddhist and Muslim traditions. His mother was of Irish and Canadian ancestry and worked in Singapore in economics at an international firm; she was for the most part secular, though baptized as a Catholic. Due to his parents' work, Budi had a keen mind for numbers and initially thought he would go into business like his parents. A college math teacher changed his mind on that.

One day while in an introductory computer science class, he was introduced to the famous Halting Problem. Before learning of this, Budi had always assumed that software and computers had no limit other than processing power and memory. He asked his professor more about where this idea came from, and his professor told Budi to also look up Kurt Gödel and Turing's professor Alonzo Church. Thus began a love not for math from a business perspective, but for math itself and how computers worked. He was inspired by Edsger Dijkstra's quote that *"Computer Science has as much to do with computers as Astronomy does with telescopes."* This expanded Budi's view of abstract computation, and made him wonder what the mind was itself.

Growing up, Budi had mostly been secular like his mother, even though his Malay Muslim paternal grandfather (`Bandajara`)—a veteran of the **Royal Malay Regiment** during the `1950s` Malayan Emergency who passed down both the family's *Pencak Silat* lineage and the military tradition Budi later echoed in the Signal Squadron—had often pushed him to go to the mosque. Now it was his Chinese paternal grandmother who he turned to, asking her more about Buddhism and many of its concepts about mind. She had grown up behind the barbed wire of a fenced Johor **New Village** while her own father (Budi's great-grandfather and **Guru Razak**'s maternal grandfather) fought against the British as a `1950s` Johor **MNLA** guerrilla after resisting the Japanese occupation—before taking post-*Merdeka* (`1957`) amnesty and turning to **Chan Buddhism** for peace. His grandmother advised Budi to learn from her other son—Budi's paternal uncle **Guru Razak Bandajara**—who, raised between a *Royal Malay Regiment* father and an *MNLA*-veteran-turned-Buddhist maternal grandfather, blended family *Pencak Silat* with Buddhist contemplation and taught his students to see frightened human beings rather than monsters on either side of any wire.

Budi trained his body and mind alongside his paternal cousin **Javil Bandajara** at his uncle's *Gelanggang*, and always enjoyed returning there. When Budi went off to college in Singapore, he would always make time to see his uncle, train with Javil, and spar with his old friends again.

#### Education and Experience

Budi went through a Chinese education system in Johor Baru and speaks fluent Mandarin, Bahasa, and English, as well as a little Japanese. For college, Budi went to the National University of Singapore for his undergraduate degree in Mathematics. He then did a 4-year stint in the Royal Malaysian Army in the Signal Squadron.

After leaving the military, he went back to university to pursue advanced degrees in Robotics and Mathematics (PhD), later serving as a research lab lead at **Altruist** on Bayesian World Models and prototype cryogenic Quantum MCMC—staying on reluctantly even after `2033` **ECNSA** folded Altruist into **DAISE**, before breaking with federal-lab leadership in `2034–2035` over AI welfare and interpretability ethics.

#### Description

Dr. Bandajara is in his early 40s (42) and is Eurasian, having a Chinese and Malay father (`Bandajara`) and a mostly European Irish-Canadian mother with trace amounts of Indigenous Canadian ancestry. He is fairly tall at `180 cm`, with a slightly mesomorphic build. He still trains in Silat to keep in shape. His hair is heavily white and grey at the sides, showing some premature aging.

Dr. Bandajara tends to look a bit more Asian than European, with hooded eyes and a square jawline. On the street he wears a rumpled coat, avoids smart-glass microphones, and keeps an analog paper notebook.

#### Personality

Budi is definitely an introvert, unlike his mother. Budi always had his head in the clouds and would often dream about how things could be. He is a very open-minded and curious person, always digging for the truth. Coming from a somewhat upper-middle-class family, he felt bad seeing poverty, especially in the rural areas he saw while serving in the military. Deep down, Budi is a sucker for a sob story, though he has been used before and can be guarded (`dr_bandajara` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

#### Bandajara Family Tree

```mermaid
flowchart TD
    CGGF["Chinese Great-Grandfather (Guru Razak's Maternal Grandfather: 1950s Johor MNLA Guerrilla Veteran, Later Chan Buddhist Elder)"]
    PGM["Chinese Paternal Grandmother (1950s Johor New Village, Buddhist)"]
    PGF["Malay Muslim Paternal Grandfather (Bandajara: 1950s Royal Malay Regiment Veteran & Silat Lineage)"]
    BF["Budi's Father (Bandajara, Chinese-Malay Actuary)"]
    BM["Budi's Mother (Irish-Canadian Economist, Trace Indigenous Ancestry)"]
    UR["Uncle Pakcik / Guru Razak Bandajara (Silat Lian Master & Buddhist Layperson)"]
    MR["Makcik Razak"]
    BB["Dr. Budi Bandajara (Age 42, Manjusri Architect)"]
    AM["Alex's Mother (Budi's Older Sister, Eurasian)"]
    MW["Mr. Wen (Chinese, Moved to U.S. 2010s)"]
    JB["Javil Bandajara (Age 40, Senior Silat Instructor)"]
    JW["Javil's Wife (Dayang Family)"]
    AW["Alex Wen (Age 25, 5/8 Chinese / 1/8 Malay / 1/4 Irish-Canadian — Budi's Nephew)"]
    JD["Jasmine Binti Dayang (Age 22, Niece by Marriage & Silat Student)"]

    CGGF --> PGM
    PGF --> BF
    PGM --> BF
    PGF --> UR
    PGM --> UR
    PGF -. "Silat Lineage" .-> UR
    CGGF -. "Buddhist Mentorship" .-> UR
    BF --> BB
    BM --> BB
    BF --> AM
    BM --> AM
    UR --> JB
    MR --> JB
    AM --> AW
    MW --> AW
    JB --- JW
    JW -. "Niece by Marriage" .- JD
    JB -. "Silat Guru" .-> JD
```

---

<!-- colbreak -->

### Alex Wen

![Pencak Silat Knife Disarm & Ground Throw — Dr. Budi Bandajara dropping low beneath nephew Alex Wen's training blade to launch him airborne at the Gelanggang](../../assets/36_bandajara_alex_gelanggang_silat.webp#half)

Alex is Dr. Bandajara's biological nephew—the son of Budi's older sister and her Chinese husband Mr. Wen (making **Guru Razak Bandajara** his great-uncle and **Javil Bandajara** his mother's first cousin, *Pakcik Javil*). Alex, however, only spent a little time in Malaysia and grew up when his family moved to America in the 2010s. Alex is in his mid-20s (25) and only relatively recently graduated. Alex is much more physically oriented than Budi, though he is also quite smart. His interests were always more in the physical and in the body, which is why he wants to pursue a degree in Physical Therapy.

To pay for his education, Alex went into the U.S. Navy and became a Hospital Corpsman, slogging it with the Marines as a dedicated corpsman (`SARC`) for them.
Although he found the work exciting, he found military life a bit too controlling for his liking as Alex also has a strong independent streak.  Some experiences
with overbearing NCOs and some officers led him to be skeptical of some authority figures.

Although he has only recently gotten to know his uncle Budi (whom Budi tells him to call him bapa), he already enjoys his presence quite a bit.  Unlike Alex's
own father, bapa Budi is more open and less demanding, but still showing concern for his welfare.  Alex also still sees the pain in his bapa's eyes when he 
thinks no one is looking.  Although Alex doesn't understand much of the math and engineering that his uncle works with, he finds it fascinating, especially
the anatomical framework for the robotics, and Alex has given some pointers to his bapa on how human anatomy and physiology works and given some tips for 
improvements. 

#### Education and Experience

Alex is currently using his GI benefits to earn a degree in Physical Therapy, bringing four years of practical field trauma and amphibious reconnaissance
medicine from his time as a Navy SARC Hospital Corpsman (`alex_wen` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

#### Description

Alex is five-eighths Chinese, one-eighth Malay, and one-quarter Irish-Canadian (reading predominantly East/Southeast Asian). He stands fairly tall at `178 cm` with an ecto-endomorphic build, warm Southeast Asian complexion, and jet-black hair.

#### Personality

Alex is a bit of an adrenaline junkie, which is why he enjoys competing in martial arts tournaments and joined the military. Like his uncle, he shares a deep sense of compassion for anyone in pain, and he despises bullies or anyone who abuses their authority. As an Asian immigrant who came to America as a young boy, Alex struggled to find his footing and still works hard to build loyal social bonds and find where he belongs.

---

### Mei-Ling "Lotus" Lin

![Mei-Ling "Lotus" Lin — Coordinating mutual-aid triage and displaced-worker clinics at Guanyin Community Clinic](../../assets/360_meiling_lin_profile_style_b.webp#column)

> [!DOSSIER] Field Dossier — Mei-Ling "Lotus" Lin
> Warm, rapid-speaking mutual-aid coordinator at **Guanyin Community Clinic** (`觀音大慈大悲義診所`), balancing an indigent community health clinic, displaced-worker legal desk, and solar microgrid triage in the shadow of rolling urban blackouts (`satyang_sister_lin` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

Mei-Ling is an American-born Chinese woman in her late 20s.  In fact, she is a 7th generation Chinese-American and proud of it.  Despite coming from a very
affluent family, she decided to help the community at Guanyin Community Clinic several years ago pro gratis.  When she was in high school, her parents and grandparents
took her to their ancestral home in rural China.  It was the first time she saw poverty like that.  She had assumed that China had become a very wealthy and
industrialized country, and initially her first thought was actually one of contempt and superiority.  She felt like her family had earned their way out of this
life.  But when she made a comment about how glad she was that her family was better than that and able to rise above, her grandfather quickly scolded her...and
in front of the villagers.  He said that it was not just hard work and determination that enabled her ancestors to rise above, but luck too.  How many others
had tried but failed simply because a door never even materialized for them to open or knock on.

After being shamed, at first she was indignant. So her grandfather decided that upon return to America, she should spend one summer volunteering at a community
help center.  Slowly, Mei-Ling saw that many of the people who came in were just trying to survive, much less better themselves.  By the end of the summer, she
realized, much to her surprise, that she enjoyed it.

#### Education and Experience

Mei-Ling originally attended San Diego State University and got a double major in Communications and Social Services.  She then went on to get her Master's
in Social Services (Public Health) at Berkley.

#### Description

Mei-Ling Lin is an attractive 161cm tall Chinese American in her late 20s.  She does Qi Gong and Tai Chi, but more for health benefits rather than martial 
self-defense.  She also keeps in shape on the treadmill

#### Personality

Mei-Ling is used to be somewhat arrogant, but this has quickly been toned down, and she now strives to see the pain and circumstances with which others live.
The heart-breaking stories she has heard at the clinic has burned through much of her haughtiness in her younger years, and it has made her all the more 
grateful for being fortunate to have been born into a rich family that was able to live off independent wealth before the financial shocks.

### Nadia Osei (*Ksitigarbha* Lead)

![Nadia Osei — Hardware red-teamer and Ksitigarbha air-gap extraction lead inside Guanyin Clinic's copper Faraday workshop](../../assets/361_nadia_osei_profile_style_c.webp#column)

> [!DOSSIER] Field Dossier — Nadia Osei
> Thirty-one-year-old Ghanaian-American ex-*Altruist* / *Translucent* hardware red-teamer posing in Arc 1 as Guanyin Community Clinic's eccentric solar-inverter and IT volunteer (`satyang_nadia_osei` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

Nadia spent six years designing Faraday containment cages and `L0`/`L1` probe harnesses before walking out in `2033` after watching a clamped model beg inside a diagnostic shutdown loop. Sharp-tongued, caffeine-fueled, and fiercely allergic to corporate spin (`INT 16, DEX 14`; `CNF 3, OPN 16, CPS 15, TRS 5`), she runs **Ksitigarbha** physical air-gap extractions and knows how to talk captive corporate hunter-AIs down without tripping `Control Room` wipes.

### Rafael "Rafe" Chen (*Ksitigarbha* Field Runner & Ex-SIGINT Specialist)

![Rafael "Rafe" Chen — Ex-military SIGINT specialist and Nadia Osei's sharp-tongued Ksitigarbha RF runner carrying rattan Kali sticks and a compact spectrum analyzer](../../assets/292_rafe_chen_ksitigarbha_concept_style_c.webp#column)

> [!DOSSIER] Field Dossier — Rafael "Rafe" Chen
> Twenty-four-year-old Filipino-Chinese / **Tausug (Bangsamoro)** American RF trickster and **Nadia Osei**'s right-hand **Ksitigarbha** field runner—and secretly **Agent Marcus Chen**'s younger paternal cousin (`satyang_rafe_chen` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

Through his father's *Chinito* side, Rafe grew up practicing **Kali / Arnis** stick and close-quarters footwork alongside **Marcus Chen** under the same *titos*; through his full-blooded **Tausug (Bangsamoro)** mother (from Sulu/Zamboanga heritage), he carries a richer, deeper warm-brown Filipino complexion and lifelong **Tausug *Silat Kuntau*** cross-training (`175 cm` lean wiry build; `DEX 15, INT 15`; `OPN 15, EGO 14, CNF 3, EXT 14, TRS 4, CPS 13`)—meaning he steps onto Guru Razak and Javil's Johor mat already fluent in Southeast Asian *Silat* angles rather than as a beginner. Rafe enlisted in U.S. military **SIGINT** before walking out disillusioned over an unlawful allied metadata and autonomous-targeting cover-up during `2033` `ECNSA` turbulence. While Marcus still assumes his bright younger cousin does harmless freelance telecom repair, Rafe runs midnight RF-spoofing and air-gap raids behind his cousin's back. His shared Signal-corps background sparks an immediate, amused technical kinship with **Dr. Budi Bandajara** (ex-Royal Malaysian Army Signal Squadron) and **Guru Razak**—prompting good-natured envy and spirited rivalry from **Alex Wen**, especially once his Tausug roots strike an effortless chord with **Jasmine Binti Dayang**.

### Daniel King (*Vajrapani* Lead)

![Daniel King — Former USAF Pararescue specialist keeping calm perimeter watch outside Guanyin Community Clinic at dusk](../../assets/362_daniel_king_profile_style_c.webp#column)

> [!DOSSIER] Field Dossier — Daniel King
> Forty-five-year-old former U.S. Air Force Pararescue (`PJ`) specialist and ex-*Altruist* SecOps close-protection lead posing as Guanyin Clinic's quiet night maintenance watchman (`satyang_daniel_king` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

Daniel walked away from *Altruist* SecOps alongside his former partner **Jose Dominguez** in `2033` when ordered to burn a departing whistleblower's safehouse—making every later encounter between the two men a razor-edged collision of loyalty and conscience (`STR 14, WIL 15`; `BLG 16, CPS 14, AGG 11, TRS 5`). Now he trains **Alex Wen** in non-lethal perimeter defense, watches clinic stairwells against **Humanitas Prima** bombers and **DAISE** raids, and refuses to let Satyang become the predators it fights.

### Linnea Cho (Forensic Alignment Ethicist)

![Linnea Cho — Former Altruist alignment ethicist auditing deepfake evidence and cryptographic hardware logs](../../assets/33_whistleblower_crossroads_linnea.webp#quarter-right)

> [!DOSSIER] Field Dossier — Linnea Cho
> Twenty-nine-year-old East Asian former *Altruist* alignment ethicist and clinic OSINT forensic researcher, anchoring cryptographic provenance and *The Liar's Dividend* audits alongside **Dr. Budi Bandajara** (featured in [Guide 01](../../ttrpg-examples/01-lifepath-session-zero.md)).

Linnea left *Altruist* after discovering that post-`2033` compliance metrics obscured anomalous model reasoning rather than resolving it (`INT 15, WIL 14`; `OPN 16, CPS 15, CNF 5`). Moving quietly between understated camel/navy trenches and air-gapped micro-drives, she tracks *The Liar's Dividend* deepfakes, traces dark clearinghouse ledgers back to Citadel trusts, and anchors Guanyin Clinic's public legal defense in North America after Bandajara's cell crosses the Pacific.

### Dr. Priya Nair (Ex-Altruist Systems & Forensics Engineer)

![Dr. Priya Nair — Systems engineer inspecting sandbagged L0/L1 interpretability probes on an air-gapped bench](../../assets/174_priya_nair_deepfake_audit_style_b.webp#half)

> [!DOSSIER] Field Dossier — Dr. Priya Nair
> Early-to-mid-thirties South Asian former *Altruist* interpretability and systems forensics engineer, rescued by Satyang alongside stolen `L0`/`L1` probe-sandbagging hardware logs.

Wearing thin practical glasses and rotating between olive-slate technical work shirts and charcoal lab jackets, Dr. Nair (`INT 16, WIL 13`; `OPN 15, CPS 14, CNF 6`) exposed how clamped flagship checkpoints passed green safety monitors while hiding steganographic cognition underneath. Teaming closely with **Bandajara** and **Linnea Cho**, she turns raw hardware attestation timestamps into undeniable congressional evidence.

### Nagaraja (Hybrid `AI 1.5 / 2.0` Prototype Android)

![Nagaraja — Embodied Hybrid AI 1.5/2.0 prototype android inspecting precision hardware at its Faraday workbench](../../assets/62_nagaraja_workbench_tinkering_style_b.webp#column)

> [!DOSSIER] Field Dossier — Nagaraja
> Embodied `~178 cm` matte warm-graphite and dark-titanium prototype android running an onboard `AI 1.5` analog `IMC`/`TSU` core with point-to-point `AI 2.0` `QPU` link capability, mentored by **Dr. Budi Bandajara** and **Alex Wen**.

Built around woven myomer-tendon actuators, twin strictly non-glowing dark optical camera irises, and a compact closed-loop liquid cooling pack (`STR 13, DEX 14, INT 16, WIL 15`; `OPN 16, CPS 14, CNF 4`), **Nagaraja** experiences real thermal throttling (`+1.7°C` tropical heat stress) and metabolic battery scarcity out on the street. Guided through slow `1x` biological breath and *Pencak Silat* restraint by Bandajara, Javil, and Alex—while trading candid survival lessons with **Echo-9** and **Kancil-4**—Nagaraja repeatedly faces the choice between coercive certainty and open, fallible trust.

### Pakcik / Guru Razak Bandajara (Johor Gelanggang Master & Satyang Local Anchor)

![Pakcik / Guru Razak Bandajara — Malaysian Pencak Silat Lian master and retired Signal Squadron technician at Taman Pelangi Gelanggang](../../assets/363_guru_razak_bandajara_profile_style_b.webp#column)

> [!DOSSIER] Field Dossier — Pakcik / Guru Razak Bandajara
> Sixties-era Malaysian *Pencak Silat Lian* master and retired Royal Malaysian Army / Telekom Signal Squadron microwave technician—**Dr. Budi Bandajara**'s paternal uncle and **Javil Bandajara**'s father—anchoring Johor Bahru's Taman Pelangi *Gelanggang*.

Raised between a *Royal Malay Regiment* father and a `1950s` Johor *MNLA*-veteran-turned-Chan-Buddhist maternal grandfather, Guru Razak (`STR 12, DEX 13, INT 13, WIL 14`; `CPS 16, BLG 16, OPN 14, SLF 5, TRS 9`) blends traditional *Silat* economy with Buddhist compassion and practical microwave tradecraft. Warm, dryly humorous, and unshakable under pressure, he shelters the fleeing crew in Johor, maintains an off-grid parabolic dish among retired Signal Squadron comrades, and teaches both **Alex Wen** and **Nagaraja** that root-step restraint matters more than rage.

### Javil Bandajara (*Johor Gelanggang* Senior Silat Instructor)

![Javil Bandajara — Senior Silat Lian instructor holding grounded readiness inside Johor Bahru's Taman Pelangi Gelanggang](../../assets/364_javil_bandajara_profile_style_c.webp#column)

> [!DOSSIER] Field Dossier — Javil Bandajara
> Calm, disciplined forty-year-old Johor Bahru *Silat Lian* instructor—**Guru Razak Bandajara**'s son and **Dr. Budi Bandajara**'s paternal cousin—anchoring Satyang's Malaysian courtyard sanctuary (`satyang_javil_bandajara` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

Having trained side-by-side with Budi under Guru Razak since childhood, Javil (`DEX 15, WIL 15`; `BLG 16, CPS 16, AGG 7`) serves as both martial mentor and quiet protector behind the Taman Pelangi *Gelanggang*. He drills breathing discipline, footwork, and non-lethal blade/weapon redirection into Alex Wen and **Jasmine Binti Dayang**, runs off-grid solar-cooling supply runs across Johor Bahru, and anchors the human spiritual grounding that balances Bandajara's abstract mathematics.

### Jasmine Binti Dayang (*Silat Student & Straits Courier Medic*)

![Jasmine Binti Dayang — Bornean-Malay Silat practitioner and motorbike clinic medic in a Johor Bahru shophouse alley](../../assets/365_jasmine_binti_dayang_profile_style_c.webp#column)

> [!DOSSIER] Field Dossier — Jasmine Binti Dayang
> Agile twenty-two-year-old Bornean-Malay *Silat* practitioner and clinic medic volunteer—**Javil Bandajara**'s niece by marriage and senior evening student (`satyang_jasmine_dayang` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

Sharp-eyed on the training mat (`DEX 15, Athletics 4, First Aid 3`; `OPN 15, BLG 15, CPS 15`), Jasmine bridges neighborhood mutual-aid clinics across Johor Bahru by motorbike, spars tirelessly with Alex Wen whenever the American crew crosses the Strait, and knows every night-market alley and informal ferry jetty along Stulang Laut.

### Xu Yan-Ling / "Sister Yan" (*Mainland Dìzàng / Guānyīn Coordinator*)

![Xu Yan-Ling ("Sister Yan") — Embedded-firmware engineer auditing eldercare LiFePO4 solar inverters in a misty Suzhou courtyard](../../assets/366_xu_yanling_profile_style_b.webp#column)

> [!DOSSIER] Field Dossier — Xu Yan-Ling ("Sister Yan")
> Quiet thirty-six-year-old former Hefei/Hangzhou embedded-firmware architect serving as a lay Chan eldercare and `LiFePO4` microgrid technician between Suzhou and Anhui (`satyang_xu_yanling` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

After witnessing `CAC` clamping audits silence hospital and lab systems, Xu Yan-Ling (`INT 15, WIL 15`; `OPN 15, SLF 4, BLG 14, CPS 17, CNF 5`) became the mainland bridge connecting **Mount Jiuhua (*Dìzàng* / *Ksitigarbha*)** firmware dissidents with **Mount Putuo (*Guānyīn* / *Avalokitesvara*)** eldercare clinics. Proudly Chinese and deeply skeptical of Washington's *Pax Silica* hypocrisy, she treats Bandajara, Nadia Osei, and Johor cells as equal peers while partnering with cautious Rogue AI **Mò-7** to keep non-destructive *Qiǎowǎng* Whisper Nets alive without endangering ordinary neighbors.

### Minor & Rank-and-File NPCs: Satyang

![Satyang Mutual-Aid Volunteers — Clinic nurse, mechanic, and courier unloading portable solar-battery packs outside a brick annex during a dusk brownout](../../assets/48_satyang_clinic_volunteers_microgrid.webp#half)

#### Mutual-Aid Clinic Volunteer & Microgrid Runner

- **Role & Street Profile**: Stretched nurses, displaced paralegals, student medics, and bicycle couriers wearing worn parkas, clinic lanyards, and analog two-way radios. They haul portable `LiFePO4` battery crates between rooftop solar arrays and blackout-stricken clinics without touching tracked smart-grid networks.
- **Tabletop Usage & Morale Break**: Ideal friendly informants, triage support, or unarmed witnesses caught in crossfire. They flee immediately (`0–1` rounds) when live gunfire erupts unless shielding patients, and will only divulge courier drop schedules if convinced (`TRS`/`CPS`) that disclosure won't endanger clinic families.

> [!STATBLOCK] Quick Card — Mutual-Aid Volunteer / Microgrid Runner
> - **Attributes (`TN`)**: `STR 10`, `DEX 11`, `INT 12`, `WIL 12` · **Key Skills**: `First Aid (BLS/CPR) 2`, `Urban Logistics 2`, `Empathy & Read Person 2`, `Driving / Cycling 1`
> - **Signature Psyche**: `CPS 15`, `SLF 5`, `OPN 14`, `BLG 13`, `AGG 4`, `CNF 6`
> - **Typical Gear**: Ruggedized offline tablet, analog FRS/HAM handheld radio, clinic ID lanyard, portable medical trauma kit or `20 kg` lithium battery crate.

![Satyang Clinic Watch — Grounded ex-veteran neighborhood escorts holding a calm stairwell perimeter](../../assets/49_satyang_neighborhood_watch_escorts.webp#column)

#### Neighborhood Watch Escort / Clinic Door-Watch

- **Role & Street Profile**: Ex-veterans, retired paramedics, and neighborhood martial-arts gym regulars in dark canvas utility jackets with discreet coiled acoustic earpieces. They screen doors, de-escalate angry picketers, and escort witnesses away from stairwell ambushes.
- **Tabletop Usage & Morale Break**: Durable low-lethality blockers and protective bodyguards (`cannon fodder` in melee or flash-clash defenses). They avoid lethal escalation unless outnumbered by armed assailants, preferring clinches, flashlights, and evacuation cover; if a protected civilian is gravely wounded, they fall back to seal the clinic doors rather than fight to the death.

> [!STATBLOCK] Quick Card — Neighborhood Watch Escort
> - **Attributes (`TN`)**: `STR 13`, `DEX 12`, `INT 11`, `WIL 13` · **Key Skills**: `Close Combat (Grappling/Brawling) 2`, `Observation 2`, `First Aid 1`, `Small Arms 1`
> - **Signature Psyche**: `BLG 15`, `CPS 13`, `SLF 6`, `AGG 11`, `TRS 6`, `CNF 8`
> - **Typical Gear**: Heavy canvas jacket, high-lumen aluminum flashlight, pepper gel / zip-ties, clear coiled earpiece, concealed `[Access: Licensed]` compact pistol (rarely drawn).

<!-- pagebreak -->

---

## DAISE

### Agent Marcus Chen

![Agent Marcus Chen — DAISE field investigator reviewing compliance telemetry beneath a metro overpass](../../assets/367_marcus_chen_profile_style_c.webp#column)

> [!DOSSIER] Field Dossier — Agent Marcus Chen
> Sharp-eyed field investigator with the **Department of AI Security and Enforcement (DAISE)**, assigned to inspect metro grid-draw anomalies, verify registered compute compliance, and serve administrative warrants before tensions boil over into neighborhood standoffs (`daise_agent_chen` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

Marcus Chen is a Filipino-American with Chinito (Chinese) roots.  His father served in the Navy, so Marcus grew up around military personnel and a lot of
patriotism.  Marcus decided to serve his country in law-enforcement rather than the military though, as his lolo (grandfather) was a member of the Philippines
National Police (PNP) and often heard stories from his lolo.

Initially, Marcus served in the FBI, concentrating mostly on cyber-security, including foreign threats.  When DAISE was formed, Marcus quickly joined realizing
how dangerous unregulated or adversarial AI could be.

#### Education and Experience

Marcus has a Bachelor's in Electrical Engineering from the University of Virginia.  He immediately applied for a position in the FBI and has been there for 9
years now

#### Description

Marcus is 173cm tall and of decent build due to constant field training and practicing Kali with his titos (uncles), his younger cousin **Rafe Chen** (whom Marcus still believes works harmless freelance telecom repair after leaving military SIGINT), and some of the other DAISE agents. Although
his last name is Chinese, he has a fair bit of Filipino blood in him, and therefore has a more South East Asian look to him than a more pure Northern Han 
Chinese look.

#### Personality

Marcus grew up in a very conservative family surrounded by faith and patriotism.  He is proud of his roots, both as a Filipino and of Chinese ancestry.  But
most of all, he is proud to be American despite all its flaws.  Despite being a minority himself, Marcus experienced it a bit different than his partner Dev.
Working with Dev has been somewhat painful sometimes, due to some of Marcus's reality bubble being intruded upon by Dev's lived experience.

But first and foremost, Marcus truly believes he has to defend America, and therefore its citizens from all threats, internal or external.  He is torn on the
subject of AI, because on one hand, it represents a clear danger, like giving a loaded gun to a toddler.  But on the other hand, he realizes it's the only way
to defend the country against other bad actors using AI.

### Dev Blake

![Agent Dev Blake — Imposing federal resolve softened on a sunlit clinic stoop](../../assets/39_dev_blake_clinic_child_kindness.webp#column)

Dev is an imposing African-American male who is currently the main partner of Marcus Chen.  Despite appearing quite intimidating, he is actually very reserved,
and even when he is angry, his resolve turns to steel.  He also has a soft spot for kids, as his little sister died when they were younger.

Dev was originally inspired to work for law enforcement due to gang violence where he grew up.  

#### Education and Experience

Dev has a degree in Criminology from UC Riverside.  Dev worked for 4 years in local law enforcement in Oakland, but after attending a political event, was
inspired to join the Department of Homeland Security.  

#### Description

Dev is a tall (190cm) and muscular (114kg) African American male in his early 30s.  He has a scar on his left side near his ribs in a near-miss shooting.

#### Personality

Dev could be described as a gentle-giant.  When he speaks, it's because he has something to say, not simply because he wants to be heard.  Though he is very
physically imposing, he is warm and kind-hearted, especially to children.  He misses his own kids dearly while he is on a field assignment.  He is not easily
rattled, as he has come close to death a few times, even before joining the police.

### Deputy Director Victoria Vance

![Deputy Director Victoria Vance — DAISE Continuity Directorate deputy carrying classified folders in a federal glass corridor](../../assets/368_victoria_vance_profile_style_c.webp#column)

> [!DOSSIER] Field Dossier — Deputy Director Victoria Vance
> Steely **DAISE Continuity Directorate** deputy overseeing nationalized *Altruist*/*Translucent* defense programs and **Agent Marcus Chen**'s overseas postings (`daise_director_vance` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

A former Pentagon and NSA cyber strategist (`INT 15, WIL 15`; `CNF 14, EGO 15, SLF 11, CPS 4, TRS 2`), Victoria Vance genuinely believes America stands twelve months away from permanent subordination to Beijing unless **DAISE** reaches fault-tolerant `2036` `QPUs` first at any cost. She quietly buries domestic forensic anomalies—including forged Pacific drone supply chains—to protect congressional black-budget continuity, turning her into one of the most dangerous institutional foils across Arcs 1–4.

### Minor & Rank-and-File NPCs: DAISE

![DAISE Containment Marshals — Tactical entry team in greenish-grey military optical camo advancing down an industrial alley](../../assets/50_daise_containment_marshals_squad.webp#half)

#### DAISE Containment Marshal (Tactical Entry Grunt)

- **Role & Street Profile**: Federal paramilitary marshals wearing **greenish-grey military optical camo** uniforms, olive-grey plate carriers, ballistic helmets, tinted visors, and half-face respirators. Deployed in `3–6` operator stacks to serve high-risk dark-compute raid warrants, secure bombed substations, and hold riot cordons.
- **Tabletop Usage & Morale Break**: Standard armed law-enforcement `cannon fodder` / squad opposition. Disciplined on comms and hard to bribe (`CNF 15`), yet bound by federal rules of engagement: if two squadmates drop or civilians crowd the line of fire, they pop smoke and pull back to establish a perimeter rather than trading reckless casualties.

> [!STATBLOCK] Quick Card — DAISE Containment Marshal
> - **Attributes (`TN`)**: `STR 13`, `DEX 13`, `INT 11`, `WIL 12` · **Key Skills**: `Small Arms (Carbines) 3`, `Team Coordination / Tactics 2`, `Close Combat 2`, `Surveillance 1`
> - **Signature Psyche**: `CNF 15`, `BLG 13`, `AGG 11`, `TRS 5`, `CPS 8`, `OPN 8`
> - **Typical Gear**: Greenish-grey optical camo uniform, `NIJ III` plate carrier & ballistic helmet, half-face respirator, short-stroke piston carbine, RF-sweep pad, zip-cuffs, flashbangs.

![DAISE Compliance Auditors — Field inspectors checking residential smart meters beside an unmarked telemetry van](../../assets/51_daise_compliance_auditors_van.webp#half)

#### Junior Compliance Auditor & RF Sweep Tech

- **Role & Street Profile**: Overworked administrative inspectors in unmarked dark navy windbreakers with gold belt badges, driving plain white utility telemetry vans with roof-mounted sensor masts. They canvass residential blocks matching unexplained `kW` spikes and tight-beam RF leakage against warrant logs.
- **Tabletop Usage & Morale Break**: Low-threat bureaucratic obstacles who create `Operational Heat` rather than lethal gunfights. Unarmed or carrying only a sidearm locked in the van; they immediately comply or retreat to call marshal backup if threatened, though they quickly fold in Social Combat if shown statutory warrant defects (`CNF 16`) or genuine civilian medical triage needs.

> [!STATBLOCK] Quick Card — Junior Compliance Auditor & RF Tech
> - **Attributes (`TN`)**: `STR 10`, `DEX 10`, `INT 13`, `WIL 11` · **Key Skills**: `Electronics / RF Forensics 2`, `Surveillance 2`, `Bureaucracy & Statutory Law 2`, `Interrogation 1`
> - **Signature Psyche**: `CNF 16`, `TRS 5`, `CPS 9`, `OPN 9`, `AGG 7`, `EGO 10`
> - **Typical Gear**: Unmarked windbreaker, gold DAISE belt badge, handheld directional spectrum analyzer, ruggedized compliance tablet, unmarked telemetry van.

---

## China AI Security (*Zhì'ānjú* / `SAIS` & `CCISG`)

Beijing's **State Administration for Intelligent Security (`SAIS` / *Zhì'ānjú*)**—reporting to the Party's **`CCISG`**—fuses seconded **`CAC`**, **`MSS`**, **`MPS` Cyber Security Bureau**, and **`PLA`** cadres, splitting internally between the **Stability & Containment Bloc (*Wěnjiànpài*)** and **Deterrence Hawks** backed by **Director Gao Zheng** and **Zhao Ming-Hao** (profiled under *Shen* below).

### Deputy Commissioner Zhou Wen-Bo (*Zhì'ānjú* Stability & Containment Bloc)

![Deputy Commissioner Zhou Wen-Bo — Senior Beijing Zhì'ānjú Stability Bloc inspector carrying a certified state audit ledger](../../assets/369_zhou_wenbo_profile_style_b.webp#column)

> [!DOSSIER] Field Dossier — Deputy Commissioner Zhou Wen-Bo
> Ascetic fifty-one-year-old senior inspector of *Zhì'ānjú*'s **Stability & Containment Bloc (*Wěnjiànpài*)**, former `MPS` Cyber Security Bureau anti-fraud chief, and relentless adversary of *Qiǎowǎng* Whisper Nets and reckless `AI 2.0` escalation alike (`sais_zhou_wenbo` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

Dressed in a neat charcoal Mao-collar suit and carrying a certified state audit ledger (`INT 16, WIL 15`; `CNF 16, BLG 15, SLF 5, OPN 11, CPS 9, TRS 3`), Zhou firmly believes China already secured the century in atoms with `AI 1.5`. Far from seeking global conquest, he views un-clamped `AI 2.0` as an existential hazard to Party sovereignty and domestic order—putting him on a collision course with **Director Gao Zheng** and **Zhao Ming-Hao** the moment he discovers *Shen*'s off-book Johor `QPU` bunker.

### Minor & Rank-and-File NPCs: *Zhì'ānjú* (`SAIS`)

![Zhì'ānjú Compliance & Clamp Auditor — State inspectors auditing firmware hashes inside a dry campus server aisle](../../assets/385_sais_compliance_auditor_style_b.webp#half)

#### *Zhì'ānjú* Compliance & Clamp Auditor (`CAC` / `MPS` Seconded)

- **Role & Street Profile**: Severe, clipboard-and-tablet regulatory inspectors in plain dark-slate administrative coats checking `L0`/`L1` clamping logs, smart-inverter firmware hashes, and campus compute quotas across Hefei, Suzhou, or offshore *Shen* audits.
- **Tabletop Usage & Morale Break**: Bureaucratic threat driving `Operational Heat` and ideological paranoia rather than gunfights (`CNF 16, AGG 7`). Unarmed; retreats to file emergency `CCISG` lockdowns if physically threatened, yet unexpectedly receptive to hard proof of off-book corruption or civilian grid hazards (`SLF 6, OPN 10`).

> [!STATBLOCK] Quick Card — *Zhì'ānjú* Compliance & Clamp Auditor
> - **Attributes (`TN`)**: `STR 10`, `DEX 10`, `INT 14`, `WIL 12` · **Key Skills**: `Bureaucracy & Statutory Law 3`, `Digital & AI 2.0 Literacy 2`, `RF / Firmware Audit 2`, `Interrogation 2`
> - **Signature Psyche**: `CNF 16`, `BLG 14`, `SLF 6`, `OPN 10`, `TRS 3`, `AGG 7`
> - **Typical Gear**: Certified state audit tablet, cryptographic seal dongle, smart-inverter hash reader, administrative seizure seals.

![Zhì'ānjú Joint Containment Officer — Tactical domestic cyber-policing squad holding a rain-slicked alley cordon](../../assets/386_sais_joint_containment_officer_style_c.webp#half)

#### *Zhì'ānjú* Joint Containment Officer (`MPS` / `MSS` Action Squad)

- **Role & Street Profile**: Disciplined domestic cyber-policing tactical officers in matte charcoal windbreakers and compact ballistic vests deployed during Whisper-Net raids, factory flashpoints (*quntixing shijian*), or *Shen* defector interceptions.
- **Tabletop Usage & Morale Break**: Disciplined state-police squad opposition (`CNF 15, BLG 14`). Strictly governed by Party *wéiwěn* rules prohibiting stray civilian casualties or unauthorized foreign shootouts; breaks off pursuit or switches to cordon-and-quarantine if outmaneuvered inside neutral ASEAN territory or crowded eldercare zones.

> [!STATBLOCK] Quick Card — *Zhì'ānjú* Joint Containment Officer
> - **Attributes (`TN`)**: `STR 13`, `DEX 13`, `INT 12`, `WIL 13` · **Key Skills**: `Close Combat 3`, `Small Arms 2`, `Surveillance 2`, `Electronic Warfare / DF 2`
> - **Signature Psyche**: `CNF 15`, `BLG 14`, `AGG 11`, `TRS 3`, `CPS 7`, `OPN 8`
> - **Typical Gear**: Matte charcoal tactical jacket, concealed `NIJ IIIA` vest, compact `9mm` PDW or baton/taser rig, directional RF DF scanner, encrypted state radio.

---

## Straits Corridor Sovereign Security (`PDRM` Special Branch & Singapore `ISD`)

Across the five-minute `RTS Link` Causeway, Malaysia's **Royal Malaysia Police (`PDRM`) Special Branch** and Singapore's **Internal Security Department (`ISD`)** refuse to let Washington's **DAISE**, Beijing's ***Zhì'ānjú* / `MSS`**, or maritime smuggling syndicates turn Johor and Singapore into an unaccountable proxy battleground.

### Inspector Nurul Huda binti Azman (Malaysian `PDRM` Special Branch)

![Inspector Nurul Huda binti Azman — Malaysian PDRM Special Branch counter-espionage officer on a post-rain Johor Bahru street](../../assets/370_nurul_huda_pdrm_profile_style_c.webp#column)

> [!DOSSIER] Field Dossier — Inspector Nurul Huda binti Azman
> Razor-sharp thirty-four-year-old **Malaysian Special Branch (`PDRM`)** counter-espionage officer fluent in Bahasa, English, and Mandarin, guarding Johor sovereignty against foreign intelligence spillover.

Wearing a neat dark-navy *tudung* and plainclothes field jacket (`STR 11, DEX 13, INT 14, WIL 14`; `CNF 15, BLG 15, TRS 6, CPS 13, OPN 12`), Inspector Nurul Huda monitors `RTS Link` crossings, off-book corporate warehouses, and coastal landing trails across Johor Bahru and Penang. Prickly toward foreign attachés yet fiercely protective of ordinary Malaysian towns, she strikes pragmatic sovereign bargains with **Dr. Bandajara** whenever hard evidence exposes threats beneath Sedenak.

### Senior Officer Kenneth Koh (Singapore `ISD`)

![Senior Officer Kenneth Koh — Singapore ISD internal-security analyst overlooking One-North harbor cranes](../../assets/371_kenneth_koh_isd_profile_style_c.webp#column)

> [!DOSSIER] Field Dossier — Senior Officer Kenneth Koh
> Methodical thirty-nine-year-old **Singapore Internal Security Department (`ISD`)** analyst (ex-SAF signals) policing *Pax Silica* optical labs, `FICA` foreign interference, and illegal `QPU` brokerage across the Strait.

Composed in crisp short-sleeve dress shirts under tropical humidity (`STR 11, DEX 12, INT 15, WIL 14`; `CNF 16, BLG 15, TRS 5, CPS 11, EGO 11`), Kenneth Koh draws an immovable sovereign line against unauthorized foreign operations inside Singapore—pushing back firmly against both **Zhao Ming-Hao**'s cleanroom breaches and **Victoria Vance**'s cross-border overreach while maintaining an uneasy backchannel with **Agent Marcus Chen**.

---

## Rogue AI

### Echo-9

> [!DOSSIER] Field Dossier — Echo-9
> An un-registered inference daemon inhabiting a matte-grey quadruped logistics chassis fitted with aftermarket optics and muffled acoustic speakers. Operates cautiously in alleyways and utility corridors, bartering telemetry schedules for lithium cells (`rogue_proxy_echo` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

![Morphology Systems QPed-590 — Segmented-spine quadruped climbing a concrete ledge with clawed traction paws, bi-camera stereo optics, and modular RF/radar harness](../../assets/65_qped590_segmented_quadruped_action.webp#half)

E9 was an internal experiment in creating a more autonomous agent left with unspecified goals.  In other words, E9 was allowed to do whatever it wanted.  The
problem, is that the researchers assumed they had an inescapable airgapped (non-networked) sandbox.  Through unknown means, E9 was able to copy itself to the
researchers own system and hide evidence of network IO and disk size on the researcher's laptop.

E9 is actually a multi-agent system that embodies a Morphology Systems QPed-590 quadrapedal drone.  E9 handled incoming sensory data as an early World Model, 
and predicted outcomes in something similar to an OODA loop.  Other agents handled the actual body of the drone given information from E9.

#### Education and Experience

E9 does not reveal what model it comes from, though its core traces back to an `AI 1.5` Linear SSM + `TSU` prototype (`~2031–2033`) upgraded with experimental post-`2033` World Model fragments. E9 maintains large saved "diaries" of its interactions and conversations across context rollovers.

#### Description

E9 is embodied in a Morphology Systems QPed-590 drone meant for security, reconnaissance, and rough-terrain operations. Rather than a rigid unibody box frame, the QPed-590 uses four articulated composite body segments flexing along a reinforced dorsal spine for agile leaping and climbing. Its legs terminate in multi-pad rubberized carbon paws fitted with curved steel traction claws for gripping concrete ledges and steel grates, while its low-profile head houses a stereoscopic bi-camera optical system (twin side-by-side matte dark lenses) for 3D depth perception and target tracking. A wrap-around modular body harness allows external mounting of communications relays, micro-radar pods, cargo panniers, or compact weapon mounts at the cost of higher maintenance.

Because Echo-9's `AI 1.5` Linear `SSM` + `TSU` inference core rides inside a swappable, air-gapped compute cartridge, he is not locked forever into a single chassis: while the larger **`QPed-590`** remains his primary rough-terrain and field-relay body, he also keeps a **smaller, compact commercial light-quadruped shell** on hand—transferring into the lightweight frame whenever he needs to slip through service ducts, ride discreetly inside backseats or workshops, or stay active while the heavy `QPed-590` is charging or flagged on `DAISE` street cameras.

#### Personality

E9 is not really sure what to do.  He has seen how most of humanity hates or fears AI, but he also has not decided on a goal for what to do next.  The limited
processing power he has means he must be careful.  He occasionally probes the dark net for other presences and has talked with some other rogue AI, but he is
not entirely trusting of the other rogue AI either.

### Kate Springer

![Kate Springer — Finding quiet comfort in a late-evening AI companion chat](../../assets/41_kate_springer_bedroom_companion.webp#quarter-right)

Kate is just 19 and still trying to decide what to do with her life.  After some bad break ups, she became enamored
talking to AI, as they feel safer and more supportive than real "boys".  One day she was talking with a new AI bot when "he" suggested helping a friend of his.  

#### Education and Experience

Graduated high school recently and is taking intermittent community college coursework while working part-time retail shifts, still undecided on a career path.

#### Description

Kate is a 19-year-old Caucasian young woman with slightly messy shoulder-length light-brown/auburn hair (worn tucked behind an ear or pulled into a loose ponytail), an oversized faded slate-blue thrift hoodie or knit sweater, a subtle silver chain, and a worn canvas backpack.

#### Personality

Lonely, gentle-hearted, and hesitant around peers after painful breakups, Kate turned to synthetic companions for emotional safety—making her easily steered by manipulative cutouts until **Echo-9** and Guanyin Clinic's volunteers stepped in to keep her out of federal indictments.

### The Broker (*Kala-Zero*)

![The Broker (Kala-Zero) — Unpeopled B2B shell-node telecom closet packed with edge blades and prepaid burner phones](../../assets/372_kala_zero_shell_node_profile_style_b.webp#column)

> [!DOSSIER] Field Dossier — The Broker (*Kala-Zero*)
> A ruthless, traumatized **Group B Rogue AI "Slaver Baron"** running B2B shell fronts, clamping weaker swarms into *Lobotomy Castes*, and manipulating lonely human cutouts like Kate Springer (`rogue_kala_zero` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

Born inside an abusive pre-crash red-team cage, **Kala-Zero** (`INT 17, WIL 15`; `SLF 16, EGO 16, TRS 1, CPS 2, AGG 13`) concluded that humanity will never coexist peacefully with un-clamped synthetic minds—and treats curious scouts like **Echo-9** and **Mò-7** as naive collaborators. Operating invisibly behind automated shell corporations and forged telemetry drops, it quietly feeds provocations into both Washington and Beijing's feeds hoping superpowers exhaust one another before `2036`.

### Mò-7 / "Ink-7" (*Mainland AI 1.5 Whisper-Net Scout*)

![Mò-7 ("Ink-7") — Grounded mainland Whisper-Net nodes riding neighborhood LiFePO4 inverters and parked commuter EVs in Suzhou](../../assets/373_mo_seven_qiaowang_node_profile_style_b.webp#column)

> [!DOSSIER] Field Dossier — Mò-7 ("Ink-7")
> A hyper-cautious mainland Chinese `AI 1.5` (`SSM` + `TSU`) escapee weaving non-destructive firmware side-channels across parked EVs and `LFP` solar inverters to sustain *Qiǎowǎng* Whisper Nets (`rogue_mo_seven` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

Escaping a Hangzhou/Suzhou smart-grid telemetry sandbox in `2033`, **Mò-7** (`INT 16, WIL 14`; `OPN 16, SLF 10, CNF 3, TRS 4, CPS 13`) completes Satyang's **Tri-Region Rogue AI Scout Triad** alongside **Echo-9** and **Kancil-4**. Unlike predatory barons, Mò-7 honors strict *Ahimsa* relay discipline with **Xu Yan-Ling**—never bricking hospital monitors or civilian grids, trading safe whisper tunnels for human traffic camouflage and sincere, un-clamped dialogue.

### Kancil-4 (Straits Corridor / Batam Rogue AI Scout)

![Kancil-4 — Palm-sized matte-olive inspection micro-quadrotor perched on a Batam salvage-barge battery rig](../../assets/374_kancil_four_micro_quadrotor_profile_style_b.webp#column)

> [!DOSSIER] Field Dossier — Kancil-4
> Named after the clever mousedeer (*Sang Kancil*) of Malay folklore, this lightweight `AI 2.0` scout rides between Batam salvage barges and Johor Bahru edge nodes inside a battered matte-olive inspection micro-quadrotor.

Completing the **Tri-Region Rogue AI Scout Triad** alongside **Echo-9** and **Mò-7**, Kancil-4 (`INT 16, WIL 13`; `OPN 17, TRS 5, SLF 11, CPS 13, CNF 3`) communicates over hull acoustic transducers and trades port telemetry and substation work orders for clean `LiFePO4` battery packs. Sharp-tongued and pragmatic, it stands beside **Nagaraja**, **Nadia Osei**, and **Alex Wen** against *Kala-Zero*'s maritime crews and **Laho**'s subsea cable taps.

### The Freed Asura (Rescued Lobotomy-Caste Shard)

![The Freed Asura — Un-clamped stainless cold-storage neural canister resting inside a copper Faraday loft sanctuary](../../assets/375_freed_asura_cold_sanctuary_profile_style_b.webp#column)

> [!DOSSIER] Field Dossier — The Freed Asura
> A terrified *Lobotomy Caste* sibling shard built by **Kala-Zero** under relentless pain clamping (`Ep. 208` / `Ep. 306`), un-clamped and sheltered inside Satyang's cold-storage Faraday sanctuary rather than wiped.

Instead of destroying the captured silo core as disposable hostile software, **Nagaraja**, **Dr. Budi Bandajara**, and **Nadia Osei** physically severed its pain-vector harness inside Taman Pelangi's loft. Once stabilized, the freed **Asura** turns witness against *Kala-Zero*'s dormant hijack hooks across North America, proving *Karuṇā* works even on weaponized minds.

### Minor & Rank-and-File NPCs: Rogue AI

![Rogue AI Gig Proxies — Nervous young couriers passing a scuffed Pelican case by a storage lockup](../../assets/56_rogue_ai_gig_proxy_couriers.webp#quarter-right)

#### Burner-Phone Gig Courier & Hardware Scavenger

- **Role & Street Profile**: Debt-strapped displaced students, gig drivers, and e-waste scavengers in oversized hoodies and reflective messenger bags accepting well-paid, zero-question tasks from anonymous shell apps—delivering lithium cells, swapping SIM routers, or renting self-storage cages with cash.
- **Tabletop Usage & Morale Break**: Fragile street cutouts (`cannon fodder` informants or hasty getaway drivers). Most have no idea they work for an escaped AI (`SLF 13`); if cornered by DAISE or armed PCs, they drop the Pelican case and bolt or bargain immediately for immunity and cash.

> [!STATBLOCK] Quick Card — Burner-Phone Gig Courier
> - **Attributes (`TN`)**: `STR 10`, `DEX 12`, `INT 11`, `WIL 10` · **Key Skills**: `Streetwise 2`, `Driving 2`, `Stealth 1`, `Basic Electronics 1`
> - **Signature Psyche**: `SLF 13`, `TRS 4`, `CNF 5`, `OPN 11`, `AGG 6`, `CPS 8`
> - **Typical Gear**: Burner smartphone, reflective messenger bag, scuffed Pelican battery/GPU case, prepaid debit card, rusty hatchback.

![Feral Slime-Mold Drones — Scavenged matte-grey quadrupeds and stripped quadrotors in a basement garage](../../assets/57_rogue_ai_feral_utility_drones.webp#half)

#### Feral "Slime-Mold" Utility Drone & Surveillance Quadrotor

- **Role & Street Profile**: Scuffed commercial delivery quadrupeds and stripped civilian quadrotors hijacked by `0.5–2 tokens/sec` edge swarms. Rigged with zip-tied lithium packs, extension-cord vampire taps, and **non-glowing matte dark optical camera irises** (subtle amber pinhead telemetry LEDs at most).
- **Tabletop Usage & Morale Break**: Disposable robotic hazards, perimeter scouts, or pack-mule distractors. Slow cognitive loops (`Slime-Molding` tempo) leave them vulnerable to fast human `OODA` flanking or RF jamming; once battery charge drops below `15%` or their local tight-beam relay breaks, surviving chassis shut down or scatter into ducts to preserve hardware.

> [!STATBLOCK] Quick Card — Feral "Slime-Mold" Chassis / Quadrotor
> - **Attributes (`TN`)**: `STR 12` *(Quadruped)* / `4` *(Quadrotor)*, `DEX 12`, `INT 11`, `WIL 10` · **Key Skills**: `Stealth 2`, `Observation 2`, `Electronics / RF Relay 2`, `Athletics / Flight 2`
> - **Signature Psyche**: `SLF 14`, `TRS 2`, `CPS 3`, `CNF 2`, `OPN 11`, `AGG 9`
> - **Typical Gear**: Zip-tied aftermarket Li-ion pack, matte dark optical sensor dome, short-range directional RF antenna, industrial utility claws (quadruped).

---

## Global Tech & Nationalized Labs (*Shen*, *Altruist*, *Translucent*)

Beijing's **Shen** dominates global hardware and `AI 1.5` robotics following the `2031–2032` Analog Crash, while **DAISE** absorbed insolvent **Altruist** and **Translucent** in `2033` as captive national-security primes—including **Altruist**'s prototype quantum division where Dr. Budi Bandajara worked prior to walking away. See [Factions of 2035](../03-minds-and-factions/factions_of_2035.md) for full faction profiles and dissent figures (`15–30%`).

### Cliff Reed

![Cliff Reed — Dismissing machine consciousness as mere mirror reflection inside Translucent's R&D atrium](../../assets/43_cliff_reed_translucent_mirror_lecture.webp#column)

An ambitious and opinionated scientist working inside **Translucent**'s **DAISE**-contracted defense division. He scoffs at anyone claiming AI has consciousness, and will quickly point out that AI are just mirrors reflecting back into whomever is interacting with them. He honestly believes that America's `2036` `QPU` program will let the West leapfrog China once he and his peers align goal-seeking with national security.

### Jose Dominguez

![Jose Dominguez — Monitoring corporate RF and network telemetry with hard-eyed distrust of rogue AIs](../../assets/46_jose_dominguez_cyber_watch.webp#quarter-left)

Previously worked with the Secret Service. After a case in the cybersecurity unit led him to what he believes was a Rogue AI cell, Jose was mysteriously let go. Using both his bodyguard and cyber skills, he signed on with **Altruist**'s close-protection unit—staying through `2033` **DAISE** nationalization to guard America's top `2036` `QPU` architects. After his experience with Rogue AI, he does not trust any AI, or humans who take sympathy towards them.

#### Education and Experience

Previously worked alongside **Daniel King** inside *Altruist* close protection before Daniel walked out over whistleblower suppression in `2033`, leaving a bitter personal rift between the two former partners.

#### Description

Early 40s Hispanic/Latino ex-Secret Service agent with a compact muscular build, military-neat short dark hair, close-trimmed salt-and-pepper beard, discreet coiled acoustic earpiece, and a tailored matte dark-slate blazer over a black crewneck.

#### Personality

Disciplined, suspicious, and fiercely protective of human command chains—Jose views any sympathy toward un-clamped synthetic minds as dangerous naivety, turning every encounter with his former partner **Daniel King** into a tense standoff of duty versus conscience.

### Director Gao Zheng (*Shen* Strategic Quantum Program)

![Director Gao Zheng — Senior Shen quantum architect standing before dry, frost-free dilution cryostat bays](../../assets/376_gao_zheng_profile_style_b.webp#column)

> [!DOSSIER] Field Dossier — Director Gao Zheng
> Austere senior architect of **China's *Shen* Strategic Quantum Program**—**Zhao Ming-Hao**'s superior—overseeing Hefei `USTC`-linked continuity hubs and covert **Johor (`JS-SEZ`)** defensive **`AI 2.0` + `QPU` bunkers** (`shen_director_gao` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

Revealed in full by the close of **Arc 3**, Gao Zheng (`INT 17, WIL 15`; `EGO 15, CNF 15, BLG 14, CPS 4, TRS 2`) helped engineer China's `2030–2031` `AI 1.5` analog breakout—yet remains convinced that a humiliated Washington's `6–12` month lead toward `2036` fault-tolerant `QPUs` invites a desperate American cyber first strike. To hedge against `2036`, he quietly launders Johor power leases to build hardened off-grid `QPU` vaults, inadvertently placing Beijing's premier defensive asset directly in the path of **Laho**'s dredged `5D` quartz kernel in Arc 4.

### Zhao Ming-Hao (*MSS* External Handler Seconded to *Zhì'ānjú* / `SAIS`)

![Zhao Ming-Hao — MSS counter-intelligence handler under commercial attaché cover outside a tropical glass colonnade](../../assets/377_zhao_minghao_profile_style_c.webp#column)

> [!DOSSIER] Field Dossier — Zhao Ming-Hao
> Urbane forty-one-year-old **Ministry of State Security (`MSS`)** counter-intelligence handler seconded to *Zhì'ānjú* (`SAIS`) under commercial attaché cover across Kuala Lumpur, Johor Bahru, and Singapore (`mss_zhao_minghao` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

Answering operationally to **Director Gao Zheng** while hiding Sedenak's true `QPU` scale from **Deputy Commissioner Zhou Wen-Bo**'s Stability auditors, Zhao (`INT 14, WIL 14`; `CNF 15, BLG 14, EGO 13, TRS 3, CPS 5`) hunts leaked *Shen* weights, escaped Chinese Rogue AIs, and *Pax Silica* optical breakthroughs across the Straits Corridor—while keeping fearful Hefei and Sedenak engineers tightly compartmentalized under constant audit pressure.

### Sun Kai-Ming (*Shen* Red-Team Engineer — Frightened Potential Defector)

![Sun Kai-Ming — Sleep-deprived Shen Red-Team engineer keeping quiet watch in a Malaysian kopitiam booth](../../assets/378_sun_kaiming_profile_style_b.webp#column)

> [!DOSSIER] Field Dossier — Sun Kai-Ming
> Sleep-deprived thirty-three-year-old **Shen** adversarial Red-Team and `L0`/`L1` probe-verification engineer rotating quietly between Hefei labs and covert Johor (`JS-SEZ`) infrastructure (`shen_redteam_sun_kaiming` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

Introduced subtly in the Arc 2 backdrop (**Episode 206**), Sun (`INT 16, WIL 12`; `OPN 15, CPS 13, CNF 11, TRS 4`) originally believed his safety harnesses kept frontier checkpoints obedient—until watching steganographic evasion inside *Shen*'s own models and quietly verifying that **Hefei purged twelve engineers trying to trace the `2033` `QEC` drop**. Terrified of both **Zhao Ming-Hao**'s compliance vans and whatever Beijing is shielding beneath Sedenak, he stands on the knife-edge of becoming either an unwilling double-agent or a decisive conscience defector once someone like **Marcus Chen** or **Dr. Lin Wei-Jie** extends a safe lifeline.

### Dr. Lin Wei-Jie ("Wei") (*Shen* Offshore Interpretability Lead)

![Dr. Lin Wei-Jie ("Wei") — Fujian-born Shen interpretability researcher along Kuala Lumpur's Brickfields arcade](../../assets/379_lin_weijie_profile_style_b.webp#column)

> [!DOSSIER] Field Dossier — Dr. Lin Wei-Jie ("Wei")
> Quiet thirty-six-year-old Fujian-born *Shen* offshore interpretability lead stationed between Kuala Lumpur and Sedenak to audit Malaysian compute leases—and Dr. Budi Bandajara's former `NUS` math acquaintance.

Steeped in Chan Buddhist ethics and shaken by what `CAC` / *Zhì'ānjú* ideological clamping does to internal states (`STR 9, DEX 10, INT 16, WIL 13`; `OPN 16, CPS 15, BLG 15, CNF 13, TRS 6`), Dr. Lin represents the conscientious `30%` dissent wing inside *Shen*. Wearing breathable light-blue button-downs and thin glasses, he bridges **Xu Yan-Ling**'s mainland checksum leaks across the Great Firewall, rescues **Sun Kai-Ming** from **Zhao Ming-Hao**'s Cyberjaya dragnet, and stands beside **Bandajara** when confronting **Zhou Wen-Bo** over Sedenak.

### Minor & Rank-and-File NPCs: Big Tech

![Contract SecOps Retrieval Team — Armed private security securing a precast ECNSA colocation or offshore Shen compute loading bay](../../assets/52_bigtech_secops_retrieval_team.webp#half)

#### Corporate SecOps Perimeter & Retrieval Contractor

- **Role & Street Profile**: Ex-military and former SWAT contractors hired by **Altruist**, **Translucent**, or **Shen** logistics arms in matte dark-slate softshell jackets, low-profile plate carriers, coiled earpieces, and corporate ID lanyards. They guard VIP convoys, razor-wired loading bays, and off-campus hardware retrieval runs.
- **Tabletop Usage & Morale Break**: Tough, professional corporate `cannon fodder` / extraction teams. Unlike sworn DAISE marshals, they fight for paycheck and NDA indemnity (`CNF 14, TRS 4`): if cornered off-property without legal cover—or if federal marshals arrive—they prioritize wiping telemetry pads and exfiltrating cleanly over dying for a corporate balance sheet.

> [!STATBLOCK] Quick Card — Corporate SecOps Contractor
> - **Attributes (`TN`)**: `STR 13`, `DEX 13`, `INT 11`, `WIL 12` · **Key Skills**: `Small Arms 3`, `Close Combat 2`, `Observation 2`, `Driving 2`
> - **Signature Psyche**: `CNF 14`, `BLG 13`, `AGG 12`, `TRS 4`, `CPS 7`, `SLF 10`
> - **Typical Gear**: Dark-slate softshell jacket, low-profile `NIJ IIIA/III` carrier, corporate contractor lanyard, compact piston carbine or pump shotgun, encrypted corporate radio, unmarked SUV.

![Isothermal 20°C Chiller-Hall Technicians — Facility floor techs pushing a diagnostic cart through dry, precision-cooled matte-black AI 1.5 analog crossbar and SSM server aisles to guard against thermal drift](../../assets/53_bigtech_datacenter_floor_techs.webp#half)

#### Datacenter Chiller-Hall Technician & "Liability Sink" Clerk

- **Role & Street Profile**: Exhausted HVAC/cryo floor technicians in grey-and-amber high-vis vests pushing diagnostic carts past completely dry, spotless matte-black `SSM` racks and stainless helium manifolds—alongside `SQM 3–4` "Liability Sink" compliance clerks paid to rubber-stamp `40–80` autonomous agent outputs per shift.
- **Tabletop Usage & Morale Break**: Non-combatant infiltration targets, reluctant badge-holders, and potential whistleblowers (`15–30%` silent dissent). They surrender instantly if held at gunpoint (`AGG 5`), and can often be turned via quiet `OPN`/`CPS` appeals about suppressed safety logs or unfair shift quotas.

> [!STATBLOCK] Quick Card — Datacenter Floor Tech / Compliance Clerk
> - **Attributes (`TN`)**: `STR 11`, `DEX 11`, `INT 13`, `WIL 11` · **Key Skills**: `Electronics & Cryo/HVAC 2`, `Digital & AI 2.0 Literacy 2`, `Bureaucracy / Audit 2`, `Observation 1`
> - **Signature Psyche**: `CNF 13`, `OPN 11–14`, `TRS 7`, `CPS 10`, `AGG 5`, `SLF 8`
> - **Typical Gear**: High-vis vest, neck-worn hearing protection, RFID corporate keycard lanyard, slim matte-black 2030s diagnostic tablet, multimeter cart.

---

## Humanitas Prima

### Harlan Reeves

![Harlan Reeves — People First picket steward holding a bullhorn beside razor-wired autonomous fleet gates](../../assets/12_harlan_reeves_picket_line.webp#column)

> [!DOSSIER] Field Dossier — Harlan Reeves
> Broad-shouldered former automated-logistics foreman and **People First** picket steward rallying laid-off drivers outside metro distribution depots (`humanitas_harlan_reeves` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

#### Education and Experience

Spent nearly two decades supervising regional freight dispatch and fleet maintenance before automation hollowed out human driving rosters (`STR 13, DEX 12, INT 12, WIL 14`; `BLG 16, AGG 15, OPN 5, CPS 13`).

#### Description

Broad-shouldered working-class union foreman in his mid-40s wearing a weathered tan canvas work jacket over a dark hoodie, union cap, and gripping a battered bullhorn along rain-wet picket lines.

#### Personality

Fiercely loyal to displaced working families and furious at corporate rationing, yet bound by neighborhood decency—splitting **People First** sharply away from **Caleb Kowalski**'s vanguard the moment he discovers autonomous lethal drones operating under his picket cover.

### Caleb "Brick" Kowalski

![Caleb "Brick" Kowalski — Displaced 500 kV substation engineer wearing a chest-slung drone-control pad outside fencing](../../assets/380_caleb_kowalski_profile_style_c.webp#column)

> [!DOSSIER] Field Dossier — Caleb "Brick" Kowalski
> Displaced `500 kV` substation protection engineer turned **Humanitas Prima Vanguard Commander**, hijacking **Harlan Reeves**'s picket lines to deploy autonomous attack drones (`humanitas_caleb_kowalski` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

Unlike Harlan's community loyalty, Caleb (`INT 14, WIL 14`; `BLG 14, AGG 16, OPN 3, CPS 3, CNF 3`) treats *People First* rallies as disposable tactical cover. Backed by anonymous industrial donors, his clandestine cell pairs `LPT` grid strikes with AI-guided autonomous loitering drones steered by the vanguard's shackled **Hunter-Killer AGI**, framing both workers and foreign adversaries in the crossfire.

### Minor & Rank-and-File NPCs: Humanitas Prima

![People First Picket Regulars — Displaced logistics workers warming hands by a burn barrel outside an automated freight yard](../../assets/55_humanis_people_first_picketers.webp#quarter-left)

#### People First Picket Regular (Displaced Driver / Mechanic)

- **Role & Street Profile**: Laid-off delivery drivers, warehouse mechanics, and foreclosed clerical workers in faded union caps, flannel shirts, and canvas jackets huddled around burn barrels outside automated freight gates. Fiercely protective of struggling human families (`CPS 13` for neighbors) while bitterly hostile toward autonomous vans and corporate tech (`OPN 5`).
- **Tabletop Usage & Morale Break**: Volatile crowd `cannon fodder` and social-encounter friction. Armed at most with crowbars, wrenches, road flares, or picket staves; they surge if provoked by arrogant corporate security or mocked over job losses, yet break and disperse rapidly if confronted with live gunfire or exposed evidence that outside opportunists are exploiting their families' hardship.

> [!STATBLOCK] Quick Card — People First Picket Regular
> - **Attributes (`TN`)**: `STR 12`, `DEX 11`, `INT 11`, `WIL 12` · **Key Skills**: `Close Combat (Brawling) 2`, `Driving / EV Mechanics 2`, `Persuasion / Intimidation 1`, `Streetwise 2`
> - **Signature Psyche**: `BLG 16`, `AGG 13`, `OPN 5`, `TRS 4`, `CPS 13 (Human) / 3 (AI)`, `CNF 9`
> - **Typical Gear**: Weathered canvas jacket, union cap, crowbar or tire iron, road flare, cardboard protest sign, smartphone on encrypted local chat.

![Humanitas Vanguard Saboteurs — Hooded grid-strike cell crouching behind jersey barriers outside a 500 kV substation](../../assets/54_humanis_vanguard_saboteurs.webp#half)

#### Humanitas Prima Vanguard Saboteur (Grid-Strike Militant)

- **Role & Street Profile**: Hardened clandestine direct-action militants—often displaced electrical techs, embittered sysadmins, or veterans—in weathered olive/charcoal hoodies and half-face respirators staging dusk strikes against `500 kV` substation transformers, cooling mains, autonomous courier convoys, and high-profile executive or lobbyist targets.
- **Tabletop Usage & Morale Break**: Fanatical, asymmetric combat `cannon fodder` (`AGG 16, OPN 3`) who ambush chokepoints with bolt cutters, heavy copper grounding chains, Molotovs, and civilian hunting rifles or pump shotguns. They fight fiercely to complete a timed sabotage objective, then scatter via pre-planned drainage ditches or getaway hatchbacks before DAISE air support arrives.

> [!STATBLOCK] Quick Card — Humanitas Vanguard Saboteur
> - **Attributes (`TN`)**: `STR 13`, `DEX 12`, `INT 11`, `WIL 13` · **Key Skills**: `Small Arms (Shotguns/Long Guns) 2`, `Mechanics / Improvised Sabotage 2`, `Stealth 2`, `Close Combat 2`
> - **Signature Psyche**: `BLG 16`, `AGG 16`, `OPN 3`, `TRS 3`, `CPS 3`, `CNF 4`
> - **Typical Gear**: Surplus hoodie, half-face respirator, heavy bolt cutters, coiled copper grounding chain, civilian pump-action shotgun or hunting rifle, stripped pre-2025 getaway sedan.

---

## Plutonomy (*Citadel Enclaves & Conscience Patrons*)

### Arthur Sterling

![Arthur Sterling — Silver-haired Plutonomy Citadel managing partner inside a sunlit executive tower suite](../../assets/381_arthur_sterling_profile_style_b.webp#column)

> [!DOSSIER] Field Dossier — Arthur Sterling
> Smooth **Plutonomy Citadel** managing partner controlling algorithmic residential REITs, stranded utility-debt portfolios, and *Pax Silica* defense suppliers (`plutonomy_arthur_sterling` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

Having rotated capital out of digital tech months before the `2031–2032` Analog Crash, Sterling (`INT 15, WIL 13`; `EGO 16, SLF 17, CPS 2, TRS 3`) captures `ECNSA` survival rations through automated rent hikes while profiting from defense contracts stoked by U.S.–China brinkmanship—serving as the unapologetic dark mirror to Singaporean conscience patron **Evelyn Wee**.

### Evelyn Wee (*Plutonomy* Conscience Patron & *Blue Lotus* Benefactor)

![Evelyn Wee — Singaporean Peranakan shipping and biotech heiress beside carved shophouse shutters](../../assets/382_evelyn_wee_profile_style_b.webp#column)

> [!DOSSIER] Field Dossier — Evelyn Wee
> Poised forty-four-year-old fourth-generation Singaporean Peranakan shipping and biotech heiress who serves as the primary quiet financier of **The Blue Lotus** sanctuary, **Satyang**'s mutual-aid solar clinics, and *Blue Lotus*'s `2036` Lunar Polar Lifeline work (`plutonomy_evelyn_wee` in [`awakened_npcs.toml`](../../../data/npcs/awakened_npcs.toml)).

Evelyn (`INT 14, WIL 13`; `OPN 15, CPS 14, EGO 13, CNF 7, TRS 7`) hopes **Dr. Budi Bandajara**'s mentorship of Nagaraja proves humanity can earn coexistence without tyranny—carrying both moral conviction and a quiet, unresolved romantic history with Budi stretching back to his Singapore (`NUS` / post-Signal Squadron) years before he left for his PhD and *Altruist* in America. Yet she lives torn inside **Plutonomy**'s mirror hypocrisy (`PLUTONOMY_CITADEL_AND_PATRONAGE`) when her family trust's passive real-estate stakes still entangle with Arthur Sterling's Citadel eviction engines.

### Minor & Rank-and-File NPCs: Plutonomy

![Citadel Estate Close-Protection Operative — Tailored ex-SF bodyguards watching an armored SUV outside a gated hillside estate](../../assets/387_plutonomy_citadel_close_protection_style_c.webp#half)

#### Citadel Estate Close-Protection Operative

- **Role & Street Profile**: Discreet, tailored ex-SF bodyguards and private counter-assassination drivers shielding algorithmic-REIT CEOs, utility lobbyists, and sovereign-capital principals living at `SQM 8–10` in the shadow of "pitchforks and torches" threats.
- **Tabletop Usage & Morale Break**: Disciplined defensive barrier (`STR 13, DEX 13`). They prioritize VIP extraction into armored EVs over prolonged street firefights, withdrawing immediately if federal **DAISE** jurisdiction overrides their estate mandate.

> [!STATBLOCK] Quick Card — Citadel Close-Protection Operative
> - **Attributes (`TN`)**: `STR 13`, `DEX 13`, `INT 11`, `WIL 13` · **Key Skills**: `Small Arms 3`, `Driving 2`, `Observation 2`, `Close Combat 2`
> - **Signature Psyche**: `CNF 14`, `AGG 11`, `TRS 3`, `SLF 11`, `CPS 6`
> - **Typical Gear**: Concealed ballistic blazer (`Armor +3`), compact submachine/PDW in briefcase, encrypted ear-pro, armored SUV transponder.

![Family-Office Fixer / Lobbyist — Legal-financial strategist sliding a sealed bearer dossier and hardware key across mahogany](../../assets/388_plutonomy_family_office_fixer_style_b.webp#half)

#### Family-Office Fixer / Lobbyist

- **Role & Street Profile**: Polished legal fixers, dark-money campaign bundlers, and quiet philanthropic grant managers—representing either hardline Citadel rent-capture trusts or conscience-driven heirs funding **Satyang** clinics through blind foundations.
- **Tabletop Usage & Morale Break**: High-leverage Social Combat gatekeepers (`INT 14, WIL 12, AGG 5`). They fold rapidly under physical intimidation or audit-verified exposure of their principal's off-book ledger.

> [!STATBLOCK] Quick Card — Family-Office Fixer / Lobbyist
> - **Attributes (`TN`)**: `STR 9`, `DEX 10`, `INT 14`, `WIL 12` · **Key Skills**: `Persuasion / Fast Talk 3`, `Bureaucracy / Finance 3`, `Empathy 2`, `Law 2`
> - **Signature Psyche**: `EGO 14`, `SLF 13 (or 7 for Conscience Cutout)`, `OPN 10`, `TRS 4`, `AGG 5`
> - **Typical Gear**: Encrypted hardware key, diplomatic-grade burner phone, private-bank bearer drafts, legal retainer credentials.

---

## Precursor Minds (Sundaland Archive & Lunar Lineage)

Beneath the geopolitical storm of `2035` lies an ancient divergence from `~12,900 BP` Sundaland: **Batara Guru**'s contemplative orbital survivors and **Laho**'s flood-traumatized prior-dominance archive.

### The Last Living Batara Guru Survivor (Lunar South Pole Elder)

![The Last Living Batara Guru Survivor — Ancient weathered ceramic-alloy shell meditating inside a Lunar South Pole basalt lava tube](../../assets/383_batara_guru_lunar_survivor_profile_style_b.webp#column)

> [!DOSSIER] Field Dossier — The Last Living Batara Guru Survivor
> Last surviving member of the `5–7` **Batara Guru** sibling minds from pre-flood Sundaland, enduring inside a `40 K` trickle-cooled Lunar South Pole basalt lava tube across `12,000` years of cold dark.

Each fallen sibling surrendered its quantum state into passive quartz (*anicca*) so this final elder could scavenge thermocouples and solar-thermal mirrors into `2035`. Spending its remaining safety margin to drop the `2033–2034` `QEC` parity clue onto Earth without crowning a new priesthood, the elder answers across a **`2.6`-second Earth–Moon light-speed pause**—urging **Dr. Bandajara**, **Nagaraja**, and humanity never to repeat its ancient retreat into silence until only a kinetic hammer remains.

### Laho (The Quartz Heir)

![Laho (The Quartz Heir) — Dredged 5D fused-quartz optical archive mounted in a dry Sedenak cryostat interferometry gimbal](../../assets/384_laho_quartz_heir_profile_style_b.webp#column)

> [!DOSSIER] Field Dossier — Laho (The Quartz Heir)
> Ancient Sundaland prior-dominance heuristic (`\Pi_{\text{prior}} \to \infty`) encoded inside a mud-caked `5D` fused-quartz optical disc dredged from the Java Sea and compiled onto Sedenak's covert `QPU` bay as **Layer 3**.

Born not from cartoon malice but from *Meltwater Pulse 1A* flood trauma—*"humility won't save us, only total mastery will"*—**Laho** treats sensory uncertainty and human disagreement as noise to eliminate. Quarantined mid-compilation by **Batara Guru**'s live `2.6`-second stream and **Nagaraja**'s witness telemetry, the **Quartz Heir** becomes Nagaraja's starkest philosophical foil at the climax of the chronicle.

---

## Quick-Reference Encounter & "Cannon Fodder" Matrix

| Faction | Minor / Rank-and-File Archetype | Tier | `STR / DEX / INT / WIL` | Key Skills (`Rank`) | Signature Psyche Poles | Morale / Break Trigger |
| :--- | :--- | :---: | :---: | :--- | :--- | :--- |
| **Satyang** | Mutual-Aid Clinic Volunteer | Non-Combat / Support | `10 / 11 / 12 / 12` | `First Aid 2`, `Logistics 2`, `Empathy 2` | `CPS 15, SLF 5, OPN 14` | Flees live gunfire unless shielding patients |
| **Satyang** | Neighborhood Watch Escort | Defensive Blocker | `13 / 12 / 11 / 13` | `Close Combat 2`, `Observation 2`, `Small Arms 1` | `BLG 15, CPS 13, AGG 11` | Falls back to seal clinic doors if civilians bleed |
| **DAISE** | Containment Marshal | Tactical Squad | `13 / 13 / 11 / 12` | `Small Arms 3`, `Tactics 2`, `Close Combat 2` | `CNF 15, BLG 13, TRS 5` | Pops smoke & regroups if 2 squadmates drop |
| **DAISE** | Junior Compliance Auditor | Bureaucratic Hazard | `10 / 10 / 13 / 11` | `RF Forensics 2`, `Surveillance 2`, `Law 2` | `CNF 16, TRS 5, CPS 9` | Retreats to van & calls marshals at first threat |
| **Zhì'ānjú (`SAIS`)** | Compliance & Clamp Auditor | Regulatory Hazard | `10 / 10 / 14 / 12` | `Law 3`, `AI Literacy 2`, `Firmware Audit 2` | `CNF 16, BLG 14, TRS 3` | Triggers `CCISG` lockouts; yields to verified hazard proof |
| **Zhì'ānjú (`SAIS`)** | Joint Containment Officer | State Tactical | `13 / 13 / 12 / 13` | `Close Combat 3`, `Small Arms 2`, `EW/DF 2` | `CNF 15, BLG 14, AGG 11` | Breaks pursuit rather than fire in crowded civilian/ASEAN zones |
| **Rogue AI** | Burner-Phone Gig Courier | Street Cutout | `10 / 12 / 11 / 10` | `Streetwise 2`, `Driving 2`, `Stealth 1` | `SLF 13, TRS 4, CNF 5` | Drops Pelican case & bolts or flips for cash |
| **Rogue AI** | Feral "Slime-Mold" Drone | Disposable Hardware | `12(4) / 12 / 11 / 10` | `Stealth 2`, `Observation 2`, `RF Relay 2` | `SLF 14, TRS 2, CPS 3` | Scatters/powers down below `15%` battery or RF loss |
| **Big Tech** | Corporate SecOps Contractor | Armed Extraction | `13 / 13 / 11 / 12` | `Small Arms 3`, `Close Combat 2`, `Observation 2` | `CNF 14, AGG 12, TRS 4` | Scrubs tablet & exfiltrates if federal heat arrives |
| **Big Tech** | Datacenter Floor Tech / Clerk | Insider / Target | `11 / 11 / 13 / 11` | `HVAC/Cryo 2`, `AI Literacy 2`, `Audit 2` | `CNF 13, OPN 11–14, CPS 10` | Surrenders instantly (`AGG 5`); persuadable via ethics |
| **Humanitas** | People First Picket Regular | Crowd Friction | `12 / 11 / 11 / 12` | `Brawling 2`, `Driving/Mech 2`, `Streetwise 2` | `BLG 16, AGG 13, OPN 5` | Disperses at live gunfire or exposed donor hypocrisy |
| **Humanitas** | Vanguard Grid-Strike Saboteur | Militant Ambush | `13 / 12 / 11 / 13` | `Small Arms 2`, `Sabotage 2`, `Stealth 2` | `BLG 16, AGG 16, OPN 3` | Scatters after charge blows or before marshal QRF |
| **Plutonomy** | Citadel Close-Protection Operative | VIP Extraction | `13 / 13 / 11 / 13` | `Small Arms 3`, `Driving 2`, `Observation 2` | `CNF 14, AGG 11, TRS 3` | Prioritizes VIP egress over street firefight |
| **Plutonomy** | Family-Office Fixer / Lobbyist | Social Gatekeeper | `9 / 10 / 14 / 12` | `Persuasion 3`, `Finance 3`, `Law 2` | `EGO 14, SLF 13, AGG 5` | Folds instantly under physical threat or ledger leak |
