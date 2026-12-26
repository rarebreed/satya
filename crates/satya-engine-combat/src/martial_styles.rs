//! # Pillar-Driven Martial Style Builder, Curricula & Weapon Ergonomic Familiarity (`05-combat`, `03-character`)
//!
//! Replaces rigid closed style assumptions with a composable **6-Pillar Martial Style Builder**
//! (`HandStriking`, `KickingFullLimb`, `ClinchAndThrows`, `GroundFighting`, `TrappingAndCounters`, `ArmedWeaponry`)
//! plus **17 Canonical Presets** compiled from the same builder rules (`docs/ttrpg/05-combat/melee_combat.md` §4.3):
//! - **`N = 1` (Primary Pillar Fundamentals)**: Unlocks the defining techniques of a style's core pillars on Day 1
//!   (e.g., `FencingClassicalSport` / `FencingSabre` get `Thrust` + `Parry` at `N=1`; `JudoSambo` gets `Throw` at `N=1`;
//!   `KaliEskrimaFma` and `Silat` get weapon `Thrust`/`Swing`/`Parry` at `N=1`).
//! - **`N = 2` (Secondary Pillars & Tactical Depth)** / **`N = 3` (Tertiary Pillars & Mastery)**:
//!   Scales breadth and high-risk reversals (`Counter`, `Disarm`, `Lock`, cross-domain integration).
//! - **Opt-In Ground Fighting**: Only styles with `GroundFighting` (`Wrestling`, `Judo/Sambo`, `BJJ`, `Dumog`,
//!   `SilatHarimauBuaya`, `MmaCqcHybrid`) set `ground_trained = true` and waive the `-4` Prone `Tempo Cap` penalty;
//!   `SilatUpright` (*Cimande* / *Setia Hati*), `KaliEskrimaFma`, `Fencing`, `Kendo`, and `HEMA` stay upright (`false`).
//! - **2-Axis Weapon Familiarity ([`WeaponErgonomicFamily`] × [`WeaponBalanceProfile`])**: Styles declare trained
//!   weapon families, trained sub-balance profiles (`Thruster`, `Slasher`, `Chopper`, `HybridCutThrust`, `Neutral`),
//!   and whether `N >= 3` waives within-family `BalanceShift` (`0` trained, `+1 Δ_ext` / `+1 TC_act` if chopper shift,
//!   `+2 Δ_ext / +1 TC_act` cousin, `+4 Δ_ext / +2 TC_decide / +1 Exposure` foreign).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Deref, DerefMut};

use serde::{Deserialize, Serialize};

use crate::combat::{
    MeleeWeaponId, WeaponBalanceProfile, WeaponErgonomicFamily, WeaponFamiliarityResult,
    WeaponFamiliarityStatus, WeaponGripMode, evaluate_weapon_familiarity,
};
use crate::combat_techniques::CombatTechniqueId;
use crate::melee_engagement::MeasureBand;
use satya_engine_core::{define_coded_enum, impl_static_catalog};

define_coded_enum! {
    /// Modular combat training pillars used by the Martial Style Builder
    /// (`docs/ttrpg/05-combat/melee_combat.md` §4.3).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    #[repr(usize)]
    pub enum StylePillarId [count = 6] {
        /// Hand striking, tight guard, bob-and-weave, and elbow close work (`Punch`, `Block`, `Dodge`, `Probe` -> `Parry`, `Feint`, `Elbow`).
        HandStriking => {
            code: "hand_striking",
            label: "Hand Striking (Boxing / Panantukan)",
            aliases: ["hands", "boxing"]
        },
        /// Full-limb kicking, knee pistons, and kicking-range balance (`Kick`, `Block`, `Dodge`, `Probe` -> `Knee`, `Elbow`, `Root`).
        KickingFullLimb => {
            code: "kicking_full_limb",
            label: "Kicking & Full-Limb (Muay Thai / Karate / Savate)",
            aliases: ["kicking", "kicks"]
        },
        /// Standing collar-ties, sweeps, takedowns, and kuzushi throws (`Grab`, `Push`, `Takedown`, `Root`, `Escape` -> `Throw`, `Feint`, `HeadButt`).
        ClinchAndThrows => {
            code: "clinch_and_throws",
            label: "Standing Clinch & Throws (Wrestling / Judo / Dumog / Ringen)",
            aliases: ["clinch", "throws", "ringen"]
        },
        /// Floor fighting, guard retention, pins, and joint/choke submissions (`Grab`, `Escape`, `Root`, `Lock` -> `Trap`, `Takedown`, `Feint`; grants `ground_trained`).
        GroundFighting => {
            code: "ground_fighting",
            label: "Ground Fighting & Submissions (BJJ / Ne-waza / Harimau)",
            aliases: ["ground", "submissions", "ne_waza"]
        },
        /// Limb trapping, blade binds, disarms, and active counter-reversals (`Parry`, `Trap`, `Probe` -> `Counter`, `Disarm`, `Feint`).
        TrappingAndCounters => {
            code: "trapping_and_counters",
            label: "Trapping, Binds & Counters (Hubud / Winding / Silat)",
            aliases: ["trapping", "binds", "counters"]
        },
        /// Armed weapon mechanics across trained [`WeaponErgonomicFamily`] classes (`Thrust`, `Swing`, `Block`, `Parry`, `Probe`, `Dodge` -> `Feint`, `Trap`, `Counter`, `Disarm`, `Push`, `Root`).
        ArmedWeaponry => {
            code: "armed_weaponry",
            label: "Armed Weaponry (Blades, Sticks, Staves & Polearms)",
            aliases: ["armed", "weapons", "weaponry"]
        },
    }
}

define_coded_enum! {
    /// Priority tier of a [`StylePillarId`] inside a [`MartialStyleDefinition`] (`Primary`, `Secondary`, `Tertiary`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "snake_case")]
    #[repr(usize)]
    pub enum StylePillarTier [count = 3] {
        /// Core moves unlocked at `N = 1`, Mastery moves at `N = 2` (Budget cost: `3` pts).
        #[default]
        Primary => { code: "primary", label: "Primary Pillar (N=1 Core / N=2 Mastery, 3 pts)" },
        /// Core moves unlocked at `N = 2`, Mastery moves at `N = 3` (Budget cost: `2` pts).
        Secondary => { code: "secondary", label: "Secondary Pillar (N=2 Core / N=3 Mastery, 2 pts)" },
        /// Core moves unlocked at `N = 3` (Budget cost: `1` pt).
        Tertiary => { code: "tertiary", label: "Tertiary Pillar (N=3 Core Only, 1 pt)" },
    }
}

impl StylePillarId {
    /// Core techniques unlocked at the pillar's base tier (`1` Primary, `2` Secondary, `3` Tertiary).
    #[must_use]
    pub const fn core_techniques(self) -> &'static [CombatTechniqueId] {
        use CombatTechniqueId as T;
        match self {
            Self::HandStriking => &[T::Punch, T::Block, T::Dodge, T::Probe],
            Self::KickingFullLimb => &[T::Kick, T::Block, T::Dodge, T::Probe],
            Self::ClinchAndThrows => &[T::Grab, T::Push, T::Takedown, T::Root, T::Escape],
            Self::GroundFighting => &[T::Grab, T::Escape, T::Root, T::Lock],
            Self::TrappingAndCounters => &[T::Parry, T::Trap, T::Probe],
            Self::ArmedWeaponry => &[T::Thrust, T::Swing, T::Block, T::Parry, T::Probe, T::Dodge],
        }
    }

    /// Mastery techniques unlocked at `base_tier + 1` (`2` Primary, `3` Secondary; omitted for Tertiary).
    #[must_use]
    pub const fn mastery_techniques(self) -> &'static [CombatTechniqueId] {
        use CombatTechniqueId as T;
        match self {
            Self::HandStriking => &[T::Parry, T::Feint, T::Elbow],
            Self::KickingFullLimb => &[T::Knee, T::Elbow, T::Root],
            Self::ClinchAndThrows => &[T::Throw, T::Feint, T::HeadButt],
            Self::GroundFighting => &[T::Trap, T::Takedown, T::Feint],
            Self::TrappingAndCounters => &[T::Counter, T::Disarm, T::Feint],
            Self::ArmedWeaponry => &[T::Feint, T::Trap, T::Counter, T::Disarm, T::Push, T::Root],
        }
    }

    /// Canonical Tree 5 skill ID in `satya-engine-character::skills_catalog` for this pillar.
    #[must_use]
    pub const fn skill_id(self) -> &'static str {
        match self {
            Self::HandStriking => "hand_striking",
            Self::KickingFullLimb => "kicking_full_limb",
            Self::ClinchAndThrows => "clinch_and_throws",
            Self::GroundFighting => "ground_fighting",
            Self::TrappingAndCounters => "trapping_and_counters",
            Self::ArmedWeaponry => "armed_melee_weaponry",
        }
    }

    /// Resolves a Tree 5 pillar skill ID (or legacy melee bucket alias) to its [`StylePillarId`].
    #[must_use]
    pub fn from_skill_id(skill_id: &str) -> Option<Self> {
        let trimmed = skill_id.trim();
        if trimmed.eq_ignore_ascii_case("hand_striking")
            || trimmed.eq_ignore_ascii_case("martial_arts_striking")
        {
            Some(Self::HandStriking)
        } else if trimmed.eq_ignore_ascii_case("kicking_full_limb") {
            Some(Self::KickingFullLimb)
        } else if trimmed.eq_ignore_ascii_case("clinch_and_throws")
            || trimmed.eq_ignore_ascii_case("grappling_wrestling_submissions")
            || trimmed.eq_ignore_ascii_case("grappling_wrestling_clinch")
        {
            Some(Self::ClinchAndThrows)
        } else if trimmed.eq_ignore_ascii_case("ground_fighting") {
            Some(Self::GroundFighting)
        } else if trimmed.eq_ignore_ascii_case("trapping_and_counters")
            || trimmed.eq_ignore_ascii_case("systematized_martial_arts")
        {
            Some(Self::TrappingAndCounters)
        } else if trimmed.eq_ignore_ascii_case("armed_melee_weaponry")
            || trimmed.eq_ignore_ascii_case("armed_weaponry")
            || trimmed.eq_ignore_ascii_case("short_blades_knife_fighting")
            || trimmed.eq_ignore_ascii_case("swords_fencing_long_blades")
            || trimmed.eq_ignore_ascii_case("blunt_impact_weapons_polearms")
        {
            Some(Self::ArmedWeaponry)
        } else {
            None
        }
    }
}

/// Composable input recipe for the Pillar-Driven Martial Style Builder
/// (`docs/ttrpg/05-combat/melee_combat.md` §4.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MartialStyleDefinition {
    pub id: String,
    pub name: String,
    /// Lead Tree 5 Pillar skill ID (`hand_striking`, `kicking_full_limb`, `clinch_and_throws`,
    /// `ground_fighting`, `trapping_and_counters`, `armed_melee_weaponry`, or `brawling_unarmed_striking`).
    pub governing_skill_id: String,
    pub primary_pillars: Vec<StylePillarId>,
    pub secondary_pillars: Vec<StylePillarId>,
    pub tertiary_pillars: Vec<StylePillarId>,
    /// Trained [`WeaponErgonomicFamily`] classes (non-`Unarmed` entries require [`StylePillarId::ArmedWeaponry`]).
    pub weapon_families: Vec<WeaponErgonomicFamily>,
    /// Trained [`WeaponBalanceProfile`] sub-specializations per family (e.g. `(OneHandedSwords, Thruster)`).
    /// Families omitted from this list accept any balance profile within that trained family at `0` penalty.
    pub weapon_balance_focus: Vec<(WeaponErgonomicFamily, WeaponBalanceProfile)>,
    /// Whether `N >= 3` waives within-family `BalanceShift` penalties (`true` for systematized/broad arts like
    /// FMA, Silat, HEMA, Savate, CQC; `false` for narrow sport specialists like Foil/Épée, Sabre, and Kendo).
    pub broad_family_mastery_at_n3: bool,
    /// Up to `2` signature techniques belonging to selected pillars promoted to `N = 1` (e.g., Judo `Throw`).
    pub signature_n1_promotions: Vec<CombatTechniqueId>,
    /// Techniques explicitly excluded by the art's ruleset/doctrine (e.g., Wrestling excludes `Lock`; Boxing excludes `Elbow`).
    pub excluded_techniques: Vec<CombatTechniqueId>,
}

impl Default for MartialStyleDefinition {
    fn default() -> Self {
        Self {
            id: "custom_style".to_string(),
            name: "Custom Martial Style".to_string(),
            governing_skill_id: "hand_striking".to_string(),
            primary_pillars: vec![StylePillarId::HandStriking],
            secondary_pillars: Vec::new(),
            tertiary_pillars: Vec::new(),
            weapon_families: vec![WeaponErgonomicFamily::Unarmed],
            weapon_balance_focus: Vec::new(),
            broad_family_mastery_at_n3: true,
            signature_n1_promotions: Vec::new(),
            excluded_techniques: Vec::new(),
        }
    }
}

/// Recommended Tree 5 Pillar skill slot derived from a [`MartialStyleDefinition`] curriculum template.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PillarSkillSlot {
    pub pillar: StylePillarId,
    pub skill_id: String,
    pub tier: StylePillarTier,
    pub recommended_starter_n: usize,
}

/// Compiled output of [`build_martial_style`], containing derived technique unlocks,
/// recommended Tree 5 pillar skill slots, trained weapon families & balance sub-profiles,
/// ground-fighting capability, and curriculum point validation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledMartialStyle {
    pub id: String,
    pub name: String,
    pub governing_skill_id: String,
    pub pillar_skills: Vec<PillarSkillSlot>,
    pub ground_trained: bool,
    pub weapons_only: bool,
    pub trained_weapon_families: Vec<WeaponErgonomicFamily>,
    pub weapon_balance_focus: Vec<(WeaponErgonomicFamily, WeaponBalanceProfile)>,
    pub broad_family_mastery_at_n3: bool,
    pub techniques: Vec<(CombatTechniqueId, usize)>,
    pub budget_points: usize,
    pub budget_cap: usize,
    pub valid: bool,
    pub violations: Vec<String>,
}

/// Maximum curriculum breadth (`18` = all `6` Tree 5 Pillars at Primary cost `3`), since Option A
/// prices each Pillar directly via its own `Diff 2` skill in `skills_catalog.rs`.
#[must_use]
pub fn style_budget_cap_for_skill(_governing_skill_id: &str) -> usize {
    18
}

/// Compiles and validates a [`MartialStyleDefinition`] using the Pillar-Driven Style Builder rules
/// (`docs/ttrpg/05-combat/melee_combat.md` §4.3).
#[must_use]
pub fn build_martial_style(def: &MartialStyleDefinition) -> CompiledMartialStyle {
    let mut violations = Vec::new();
    let mut seen_pillars = BTreeSet::new();
    let mut tiered_pillars: Vec<(StylePillarId, StylePillarTier)> = Vec::new();

    for &(tier, list) in &[
        (StylePillarTier::Primary, &def.primary_pillars),
        (StylePillarTier::Secondary, &def.secondary_pillars),
        (StylePillarTier::Tertiary, &def.tertiary_pillars),
    ] {
        for &pillar in list {
            if !seen_pillars.insert(pillar) {
                violations.push(format!(
                    "Duplicate pillar '{}' across style tiers.",
                    pillar.label()
                ));
            } else {
                tiered_pillars.push((pillar, tier));
            }
        }
    }

    if def.primary_pillars.is_empty() {
        violations.push("A martial style must designate at least one Primary pillar.".to_string());
    }
    if def.signature_n1_promotions.len() > 2 {
        violations.push(format!(
            "At most 2 signature N=1 promotions are allowed (got {}).",
            def.signature_n1_promotions.len()
        ));
    }

    let has_armed_pillar = seen_pillars.contains(&StylePillarId::ArmedWeaponry);
    let has_strictly_unarmed_pillar = seen_pillars.iter().any(|&p| {
        matches!(
            p,
            StylePillarId::HandStriking
                | StylePillarId::KickingFullLimb
                | StylePillarId::ClinchAndThrows
                | StylePillarId::GroundFighting
        )
    });
    let has_unarmed_training = has_strictly_unarmed_pillar
        || def.weapon_families.contains(&WeaponErgonomicFamily::Unarmed);
    let armed_families: Vec<WeaponErgonomicFamily> = def
        .weapon_families
        .iter()
        .copied()
        .filter(|&f| f != WeaponErgonomicFamily::Unarmed)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    if !armed_families.is_empty() && !has_armed_pillar {
        violations.push(
            "Armed weapon families require the 'Armed Weaponry' pillar in the style definition."
                .to_string(),
        );
    }
    if has_armed_pillar && armed_families.is_empty() {
        violations.push(
            "The 'Armed Weaponry' pillar requires at least one armed WeaponErgonomicFamily."
                .to_string(),
        );
    }

    let pillar_cost =
        (3 * def.primary_pillars.len()) + (2 * def.secondary_pillars.len()) + def.tertiary_pillars.len();
    let extra_weapon_cost = armed_families.len().saturating_sub(1);
    let budget_points = pillar_cost + extra_weapon_cost;
    let budget_cap = style_budget_cap_for_skill(&def.governing_skill_id);
    if budget_points > budget_cap {
        violations.push(format!(
            "Style '{}' costs {budget_points} curriculum points, exceeding the {budget_cap}-point cap for '{}'.",
            def.name, def.governing_skill_id
        ));
    }

    let mut tech_map: BTreeMap<CombatTechniqueId, usize> = BTreeMap::new();
    let mut record_tech = |tech: CombatTechniqueId, req_n: usize| {
        tech_map
            .entry(tech)
            .and_modify(|existing| *existing = (*existing).min(req_n))
            .or_insert(req_n);
    };

    for &(pillar, tier) in &tiered_pillars {
        let core_n = match tier {
            StylePillarTier::Primary => 1,
            StylePillarTier::Secondary => 2,
            StylePillarTier::Tertiary => 3,
        };
        for &tech in pillar.core_techniques() {
            record_tech(tech, core_n);
        }
        if tier != StylePillarTier::Tertiary {
            for &tech in pillar.mastery_techniques() {
                record_tech(tech, core_n + 1);
            }
        }
    }

    for &sig in &def.signature_n1_promotions {
        if let Some(req_n) = tech_map.get_mut(&sig) {
            *req_n = 1;
        } else {
            violations.push(format!(
                "Signature promotion '{}' does not belong to any selected pillar.",
                sig.label()
            ));
        }
    }

    for excl in &def.excluded_techniques {
        tech_map.remove(excl);
    }

    let trained_balance_focus: Vec<(WeaponErgonomicFamily, WeaponBalanceProfile)> = def
        .weapon_balance_focus
        .iter()
        .copied()
        .filter(|(fam, _)| armed_families.contains(fam))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let mut trained_weapon_families = armed_families;
    if has_unarmed_training || trained_weapon_families.is_empty() {
        trained_weapon_families.insert(0, WeaponErgonomicFamily::Unarmed);
    }

    let pillar_skills = tiered_pillars
        .iter()
        .map(|&(pillar, tier)| PillarSkillSlot {
            pillar,
            skill_id: pillar.skill_id().to_string(),
            tier,
            recommended_starter_n: match tier {
                StylePillarTier::Primary => 2,
                StylePillarTier::Secondary | StylePillarTier::Tertiary => 1,
            },
        })
        .collect();

    CompiledMartialStyle {
        id: def.id.clone(),
        name: def.name.clone(),
        governing_skill_id: def.governing_skill_id.clone(),
        pillar_skills,
        ground_trained: seen_pillars.contains(&StylePillarId::GroundFighting),
        weapons_only: has_armed_pillar && !has_unarmed_training,
        trained_weapon_families,
        weapon_balance_focus: trained_balance_focus,
        broad_family_mastery_at_n3: def.broad_family_mastery_at_n3,
        techniques: tech_map.into_iter().collect(),
        budget_points,
        budget_cap,
        valid: violations.is_empty(),
        violations,
    }
}

define_coded_enum! {
    /// Canonical 17 Martial Arts & Close-Quarters Style Presets (`docs/ttrpg/05-combat/melee_combat.md` §4.3).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "snake_case")]
    #[repr(usize)]
    pub enum MartialStyleId [count = 17] {
        /// Untrained / street brawling (`brawling_unarmed_striking`).
        #[default]
        BrawlingStreet => {
            code: "brawling_street",
            label: "Brawling & Street Fighting",
            aliases: ["brawling", "street", "street_fighting"]
        },
        /// Western Boxing (`hand_striking`).
        Boxing => {
            code: "boxing",
            label: "Boxing (Sweet Science)",
            aliases: ["western_boxing"]
        },
        /// Karate / Taekwondo (`kicking_full_limb`).
        KarateTaekwondo => {
            code: "karate_taekwondo",
            label: "Karate / Taekwondo",
            aliases: ["karate", "taekwondo", "tkd"]
        },
        /// Muay Thai / Kickboxing (`kicking_full_limb`).
        MuayThaiKickboxing => {
            code: "muay_thai_kickboxing",
            label: "Muay Thai / Kickboxing",
            aliases: ["muay_thai", "kickboxing", "nak_muay"]
        },
        /// French Savate + La Canne / Cane & Knife (`kicking_full_limb`).
        SavateLaCanne => {
            code: "savate_la_canne",
            label: "Savate (Boxe Française & La Canne)",
            aliases: ["savate", "la_canne", "boxe_francaise"]
        },
        /// Folkstyle / Freestyle / Greco-Roman Wrestling (`clinch_and_throws`).
        WrestlingFolkstyleGreco => {
            code: "wrestling_folkstyle_greco",
            label: "Wrestling (Folkstyle / Greco-Roman)",
            aliases: ["wrestling", "folkstyle", "greco"]
        },
        /// Judo / Sambo (`clinch_and_throws`).
        JudoSambo => {
            code: "judo_sambo",
            label: "Judo / Sambo",
            aliases: ["judo", "sambo"]
        },
        /// Brazilian Jiu-Jitsu (`ground_fighting`).
        BrazilianJiuJitsu => {
            code: "brazilian_jiu_jitsu",
            label: "Brazilian Jiu-Jitsu (BJJ)",
            aliases: ["bjj", "jiu_jitsu", "jiujitsu"]
        },
        /// Filipino Dumog Stand-Up & Ground Grappling (`clinch_and_throws`).
        DumogFilipinoGrappling => {
            code: "dumog_filipino_grappling",
            label: "Dumog (Filipino Clinch & Grappling)",
            aliases: ["dumog"]
        },
        /// Kali / Eskrima / Arnis FMA Weapons-First (`armed_melee_weaponry`; non-ground).
        KaliEskrimaFma => {
            code: "kali_eskrima_fma",
            label: "Kali / Eskrima / Arnis (FMA)",
            aliases: ["kali", "eskrima", "arnis", "fma", "dumog_kali_fma"]
        },
        /// Upright Pencak Silat (*Cimande* / *Setia Hati* — blades, staves & striking; non-ground, lead `hand_striking`).
        SilatUpright => {
            code: "silat_upright",
            label: "Silat (Upright Cimande / Setia Hati)",
            aliases: ["silat", "cimande", "setia_hati"]
        },
        /// Ground-Fighting Silat (*Harimau* / *Buaya* — blades, staves, striking & ground sweeps, lead `hand_striking`).
        SilatHarimauBuaya => {
            code: "silat_harimau_buaya",
            label: "Silat Harimau / Silat Buaya (Ground-Trained)",
            aliases: ["harimau", "buaya", "silat_buaya", "silat_harimau"]
        },
        /// Classical & Sport Fencing — Foil & Épée Thruster (`armed_melee_weaponry`; Weapons-Only).
        FencingClassicalSport => {
            code: "fencing_classical_sport",
            label: "Fencing (Foil / Épée — Point Control, Weapons-Only)",
            aliases: ["fencing", "epee", "foil", "armed_fencing_blades"]
        },
        /// Classical & Sport Sabre Fencing — Agile Curved Edge (`armed_melee_weaponry`; Weapons-Only).
        FencingSabre => {
            code: "fencing_sabre",
            label: "Fencing (Sabre — Cut-and-Thrust, Weapons-Only)",
            aliases: ["sabre", "saber", "sabre_fencing"]
        },
        /// Japanese Kendo / Kenjutsu (`armed_melee_weaponry`; Weapons-Only 2H Sword).
        KendoKenjutsu => {
            code: "kendo_kenjutsu",
            label: "Kendo / Kenjutsu (2H Katana — Weapons-Only)",
            aliases: ["kendo", "kenjutsu", "iaido"]
        },
        /// HEMA Longsword + *Ringen* Grappling (`armed_melee_weaponry`; 2H Longsword, Dagger & Takedowns).
        HemaLongswordRingen => {
            code: "hema_longsword_ringen",
            label: "HEMA Longsword & Ringen",
            aliases: ["hema", "longsword", "ringen", "kunst_des_fechtens"]
        },
        /// Mixed Martial Arts / Lethal CQC Hybrid (`hand_striking` / `lethal_cqc`).
        MmaCqcHybrid => {
            code: "mma_cqc_hybrid",
            label: "MMA / Lethal CQC Hybrid",
            aliases: ["mma", "cqc", "lethal_cqc"]
        },
    }
}

impl MartialStyleId {
    /// Returns the canonical [`MartialStyleDefinition`] recipe for this preset so callers
    /// and the UI Style Builder can inspect or fork any preset directly.
    #[must_use]
    pub fn to_definition(self) -> MartialStyleDefinition {
        use CombatTechniqueId as T;
        use StylePillarId as P;
        use WeaponBalanceProfile as B;
        use WeaponErgonomicFamily as W;
        let spec = self.spec();
        match self {
            Self::BrawlingStreet => MartialStyleDefinition {
                id: self.as_str().to_string(),
                name: spec.name.to_string(),
                governing_skill_id: spec.governing_skill_id.to_string(),
                primary_pillars: vec![P::HandStriking, P::ClinchAndThrows],
                secondary_pillars: Vec::new(),
                tertiary_pillars: vec![P::KickingFullLimb],
                weapon_families: vec![W::Unarmed],
                weapon_balance_focus: Vec::new(),
                broad_family_mastery_at_n3: true,
                signature_n1_promotions: vec![T::HeadButt],
                excluded_techniques: vec![T::Parry, T::Feint, T::Throw],
            },
            Self::Boxing => MartialStyleDefinition {
                id: self.as_str().to_string(),
                name: spec.name.to_string(),
                governing_skill_id: spec.governing_skill_id.to_string(),
                primary_pillars: vec![P::HandStriking],
                secondary_pillars: vec![P::TrappingAndCounters],
                tertiary_pillars: Vec::new(),
                weapon_families: vec![W::Unarmed],
                weapon_balance_focus: Vec::new(),
                broad_family_mastery_at_n3: true,
                signature_n1_promotions: Vec::new(),
                excluded_techniques: vec![T::Elbow, T::Disarm],
            },
            Self::KarateTaekwondo => MartialStyleDefinition {
                id: self.as_str().to_string(),
                name: spec.name.to_string(),
                governing_skill_id: spec.governing_skill_id.to_string(),
                primary_pillars: vec![P::KickingFullLimb, P::HandStriking],
                secondary_pillars: Vec::new(),
                tertiary_pillars: Vec::new(),
                weapon_families: vec![W::Unarmed],
                weapon_balance_focus: Vec::new(),
                broad_family_mastery_at_n3: true,
                signature_n1_promotions: Vec::new(),
                excluded_techniques: Vec::new(),
            },
            Self::MuayThaiKickboxing => MartialStyleDefinition {
                id: self.as_str().to_string(),
                name: spec.name.to_string(),
                governing_skill_id: spec.governing_skill_id.to_string(),
                primary_pillars: vec![P::KickingFullLimb],
                secondary_pillars: vec![P::HandStriking, P::ClinchAndThrows],
                tertiary_pillars: Vec::new(),
                weapon_families: vec![W::Unarmed],
                weapon_balance_focus: Vec::new(),
                broad_family_mastery_at_n3: true,
                signature_n1_promotions: vec![T::Punch, T::Knee],
                excluded_techniques: vec![T::HeadButt],
            },
            Self::SavateLaCanne => MartialStyleDefinition {
                id: self.as_str().to_string(),
                name: spec.name.to_string(),
                governing_skill_id: spec.governing_skill_id.to_string(),
                primary_pillars: vec![P::KickingFullLimb, P::HandStriking],
                secondary_pillars: vec![P::ArmedWeaponry],
                tertiary_pillars: Vec::new(),
                weapon_families: vec![W::Unarmed, W::SticksAndBatons, W::ShortBlades],
                weapon_balance_focus: vec![(W::ShortBlades, B::HybridCutThrust)],
                broad_family_mastery_at_n3: true,
                signature_n1_promotions: Vec::new(),
                excluded_techniques: vec![T::Elbow, T::Knee],
            },
            Self::WrestlingFolkstyleGreco => MartialStyleDefinition {
                id: self.as_str().to_string(),
                name: spec.name.to_string(),
                governing_skill_id: spec.governing_skill_id.to_string(),
                primary_pillars: vec![P::ClinchAndThrows],
                secondary_pillars: vec![P::GroundFighting],
                tertiary_pillars: Vec::new(),
                weapon_families: vec![W::Unarmed],
                weapon_balance_focus: Vec::new(),
                broad_family_mastery_at_n3: true,
                signature_n1_promotions: Vec::new(),
                excluded_techniques: vec![T::Lock, T::HeadButt],
            },
            Self::JudoSambo => MartialStyleDefinition {
                id: self.as_str().to_string(),
                name: spec.name.to_string(),
                governing_skill_id: spec.governing_skill_id.to_string(),
                primary_pillars: vec![P::ClinchAndThrows],
                secondary_pillars: vec![P::GroundFighting],
                tertiary_pillars: Vec::new(),
                weapon_families: vec![W::Unarmed],
                weapon_balance_focus: Vec::new(),
                broad_family_mastery_at_n3: true,
                signature_n1_promotions: vec![T::Throw],
                excluded_techniques: vec![T::HeadButt],
            },
            Self::BrazilianJiuJitsu => MartialStyleDefinition {
                id: self.as_str().to_string(),
                name: spec.name.to_string(),
                governing_skill_id: spec.governing_skill_id.to_string(),
                primary_pillars: vec![P::GroundFighting],
                secondary_pillars: vec![P::ClinchAndThrows],
                tertiary_pillars: Vec::new(),
                weapon_families: vec![W::Unarmed],
                weapon_balance_focus: Vec::new(),
                broad_family_mastery_at_n3: true,
                signature_n1_promotions: Vec::new(),
                excluded_techniques: vec![T::HeadButt],
            },
            Self::DumogFilipinoGrappling => MartialStyleDefinition {
                id: self.as_str().to_string(),
                name: spec.name.to_string(),
                governing_skill_id: spec.governing_skill_id.to_string(),
                primary_pillars: vec![P::ClinchAndThrows],
                secondary_pillars: vec![P::TrappingAndCounters, P::GroundFighting],
                tertiary_pillars: Vec::new(),
                weapon_families: vec![W::Unarmed],
                weapon_balance_focus: Vec::new(),
                broad_family_mastery_at_n3: true,
                signature_n1_promotions: Vec::new(),
                excluded_techniques: Vec::new(),
            },
            Self::KaliEskrimaFma => MartialStyleDefinition {
                id: self.as_str().to_string(),
                name: spec.name.to_string(),
                governing_skill_id: spec.governing_skill_id.to_string(),
                primary_pillars: vec![P::ArmedWeaponry],
                secondary_pillars: vec![P::TrappingAndCounters, P::HandStriking],
                tertiary_pillars: Vec::new(),
                weapon_families: vec![W::Unarmed, W::SticksAndBatons, W::ShortBlades, W::OneHandedSwords],
                weapon_balance_focus: vec![
                    (W::ShortBlades, B::HybridCutThrust),
                    (W::OneHandedSwords, B::HybridCutThrust),
                ],
                broad_family_mastery_at_n3: true,
                signature_n1_promotions: Vec::new(),
                excluded_techniques: Vec::new(),
            },
            Self::SilatUpright => MartialStyleDefinition {
                id: self.as_str().to_string(),
                name: spec.name.to_string(),
                governing_skill_id: spec.governing_skill_id.to_string(),
                primary_pillars: vec![P::HandStriking, P::ArmedWeaponry],
                secondary_pillars: vec![P::TrappingAndCounters],
                tertiary_pillars: vec![P::KickingFullLimb],
                weapon_families: vec![W::Unarmed, W::ShortBlades, W::OneHandedSwords, W::PolearmsAndStaves],
                weapon_balance_focus: vec![
                    (W::ShortBlades, B::Slasher),
                    (W::OneHandedSwords, B::HybridCutThrust),
                    (W::PolearmsAndStaves, B::Neutral),
                ],
                broad_family_mastery_at_n3: true,
                signature_n1_promotions: Vec::new(),
                excluded_techniques: Vec::new(),
            },
            Self::SilatHarimauBuaya => MartialStyleDefinition {
                id: self.as_str().to_string(),
                name: spec.name.to_string(),
                governing_skill_id: spec.governing_skill_id.to_string(),
                primary_pillars: vec![P::HandStriking, P::ArmedWeaponry],
                secondary_pillars: vec![P::GroundFighting],
                tertiary_pillars: vec![P::TrappingAndCounters],
                weapon_families: vec![W::Unarmed, W::ShortBlades, W::OneHandedSwords, W::PolearmsAndStaves],
                weapon_balance_focus: vec![
                    (W::ShortBlades, B::Slasher),
                    (W::OneHandedSwords, B::HybridCutThrust),
                    (W::PolearmsAndStaves, B::Neutral),
                ],
                broad_family_mastery_at_n3: true,
                signature_n1_promotions: Vec::new(),
                excluded_techniques: Vec::new(),
            },
            Self::FencingClassicalSport => MartialStyleDefinition {
                id: self.as_str().to_string(),
                name: spec.name.to_string(),
                governing_skill_id: spec.governing_skill_id.to_string(),
                primary_pillars: vec![P::ArmedWeaponry],
                secondary_pillars: vec![P::TrappingAndCounters],
                tertiary_pillars: Vec::new(),
                weapon_families: vec![W::OneHandedSwords],
                weapon_balance_focus: vec![(W::OneHandedSwords, B::Thruster)],
                broad_family_mastery_at_n3: false,
                signature_n1_promotions: Vec::new(),
                excluded_techniques: Vec::new(),
            },
            Self::FencingSabre => MartialStyleDefinition {
                id: self.as_str().to_string(),
                name: spec.name.to_string(),
                governing_skill_id: spec.governing_skill_id.to_string(),
                primary_pillars: vec![P::ArmedWeaponry],
                secondary_pillars: vec![P::TrappingAndCounters],
                tertiary_pillars: Vec::new(),
                weapon_families: vec![W::OneHandedSwords],
                weapon_balance_focus: vec![(W::OneHandedSwords, B::Slasher)],
                broad_family_mastery_at_n3: false,
                signature_n1_promotions: Vec::new(),
                excluded_techniques: Vec::new(),
            },
            Self::KendoKenjutsu => MartialStyleDefinition {
                id: self.as_str().to_string(),
                name: spec.name.to_string(),
                governing_skill_id: spec.governing_skill_id.to_string(),
                primary_pillars: vec![P::ArmedWeaponry],
                secondary_pillars: vec![P::TrappingAndCounters],
                tertiary_pillars: Vec::new(),
                weapon_families: vec![W::TwoHandedSwords],
                weapon_balance_focus: vec![(W::TwoHandedSwords, B::HybridCutThrust)],
                broad_family_mastery_at_n3: false,
                signature_n1_promotions: Vec::new(),
                excluded_techniques: Vec::new(),
            },
            Self::HemaLongswordRingen => MartialStyleDefinition {
                id: self.as_str().to_string(),
                name: spec.name.to_string(),
                governing_skill_id: spec.governing_skill_id.to_string(),
                primary_pillars: vec![P::ArmedWeaponry],
                secondary_pillars: vec![P::ClinchAndThrows, P::TrappingAndCounters],
                tertiary_pillars: Vec::new(),
                weapon_families: vec![W::Unarmed, W::TwoHandedSwords, W::ShortBlades],
                weapon_balance_focus: vec![
                    (W::ShortBlades, B::HybridCutThrust),
                    (W::TwoHandedSwords, B::Thruster),
                ],
                broad_family_mastery_at_n3: true,
                signature_n1_promotions: Vec::new(),
                excluded_techniques: vec![T::HeadButt],
            },
            Self::MmaCqcHybrid => MartialStyleDefinition {
                id: self.as_str().to_string(),
                name: spec.name.to_string(),
                governing_skill_id: spec.governing_skill_id.to_string(),
                primary_pillars: vec![P::HandStriking, P::ClinchAndThrows],
                secondary_pillars: vec![P::KickingFullLimb, P::GroundFighting],
                tertiary_pillars: vec![P::ArmedWeaponry],
                weapon_families: vec![W::Unarmed, W::ShortBlades],
                weapon_balance_focus: vec![(W::ShortBlades, B::HybridCutThrust)],
                broad_family_mastery_at_n3: true,
                signature_n1_promotions: vec![T::Kick],
                excluded_techniques: Vec::new(),
            },
        }
    }
}

define_coded_enum! {
    /// Result of checking whether a fighter's style and skill level `N` unlocks a [`CombatTechniqueId`].
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "snake_case")]
    pub enum TechniqueAccessStatus [count = 3] {
        #[default]
        Unlocked => { code: "unlocked", label: "Unlocked (Trained in Curriculum)" },
        ImprovisedPenalty => { code: "improvised_penalty", label: "Improvised (+4 Δ_ext, +2 TC_decide, +2 Exposure)" },
        LockedRequiresTraining => { code: "locked_requires_training", label: "Locked (Requires Martial Style Training)" },
    }
}

/// Static curriculum entry for one [`MartialStyleId`] (`docs/ttrpg/05-combat/melee_combat.md` §4.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MartialStyleCurriculum {
    pub id: MartialStyleId,
    pub name: &'static str,
    /// Canonical Tree 5 governing skill ID in `skills_catalog.rs`.
    pub governing_skill_id: &'static str,
    /// Whether this style trains active floor fighting (`GroundNeutral`/`GroundAdvantage` prone Tempo waiver).
    pub ground_trained: bool,
    /// Trained [`WeaponErgonomicFamily`] classes for this style.
    pub weapon_families: &'static [WeaponErgonomicFamily],
    /// Trained [`WeaponBalanceProfile`] sub-specializations within armed families.
    pub weapon_balance_focus: &'static [(WeaponErgonomicFamily, WeaponBalanceProfile)],
    /// Whether `N >= 3` waives within-family `BalanceShift` penalties.
    pub broad_family_mastery_at_n3: bool,
    /// `(CombatTechniqueId, min_skill_n)` unlocks for this style.
    pub techniques: &'static [(CombatTechniqueId, usize)],
}

/// Shared technique unlock, penalty, weapon familiarity, and explanation payload embedded in
/// both [`TechniqueSkillAccessResult`] and [`PillarTechniqueAccessResult`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TechniqueAccessOutcome {
    pub technique: CombatTechniqueId,
    pub status: TechniqueAccessStatus,
    pub allowed: bool,
    pub required_skill_n: usize,
    pub delta_ext_penalty: i32,
    pub tc_decide_penalty: i32,
    pub tc_act_penalty: i32,
    pub exposure_penalty: i32,
    pub weapon_familiarity: WeaponFamiliarityStatus,
    pub reason: Option<String>,
}

/// Evaluation of a character's access to a specific [`CombatTechniqueId`] (and optional weapon familiarity).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TechniqueSkillAccessResult {
    pub style: MartialStyleId,
    pub style_name: String,
    #[serde(flatten)]
    pub outcome: TechniqueAccessOutcome,
}

impl Deref for TechniqueSkillAccessResult {
    type Target = TechniqueAccessOutcome;

    fn deref(&self) -> &Self::Target {
        &self.outcome
    }
}

impl DerefMut for TechniqueSkillAccessResult {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.outcome
    }
}

/// Canonical 17-Preset Martial Arts Curriculum Table (`docs/ttrpg/05-combat/melee_combat.md` §4.3).
/// Each entry mirrors `build_martial_style(&id.to_definition())`.
pub const MARTIAL_STYLE_CURRICULA: [MartialStyleCurriculum; 17] = {
    use CombatTechniqueId as T;
    use WeaponBalanceProfile as B;
    use WeaponErgonomicFamily as W;
    [
        MartialStyleCurriculum {
            id: MartialStyleId::BrawlingStreet,
            name: "Brawling & Street Fighting",
            governing_skill_id: "brawling_unarmed_striking",
            ground_trained: false,
            weapon_families: &[W::Unarmed],
            weapon_balance_focus: &[],
            broad_family_mastery_at_n3: true,
            techniques: &[
                (T::Grab, 1), (T::Push, 1), (T::Takedown, 1), (T::Root, 1), (T::Escape, 1),
                (T::Punch, 1), (T::HeadButt, 1), (T::Block, 1), (T::Dodge, 1), (T::Probe, 1),
                (T::Elbow, 2), (T::Kick, 3),
            ],
        },
        MartialStyleCurriculum {
            id: MartialStyleId::Boxing,
            name: "Boxing (Sweet Science)",
            governing_skill_id: "hand_striking",
            ground_trained: false,
            weapon_families: &[W::Unarmed],
            weapon_balance_focus: &[],
            broad_family_mastery_at_n3: true,
            techniques: &[
                (T::Punch, 1), (T::Block, 1), (T::Dodge, 1), (T::Probe, 1),
                (T::Trap, 2), (T::Parry, 2), (T::Feint, 2),
                (T::Counter, 3),
            ],
        },
        MartialStyleCurriculum {
            id: MartialStyleId::KarateTaekwondo,
            name: "Karate / Taekwondo",
            governing_skill_id: "kicking_full_limb",
            ground_trained: false,
            weapon_families: &[W::Unarmed],
            weapon_balance_focus: &[],
            broad_family_mastery_at_n3: true,
            techniques: &[
                (T::Punch, 1), (T::Kick, 1), (T::Block, 1), (T::Dodge, 1), (T::Probe, 1),
                (T::Elbow, 2), (T::Knee, 2), (T::Parry, 2), (T::Feint, 2), (T::Root, 2),
            ],
        },
        MartialStyleCurriculum {
            id: MartialStyleId::MuayThaiKickboxing,
            name: "Muay Thai / Kickboxing",
            governing_skill_id: "kicking_full_limb",
            ground_trained: false,
            weapon_families: &[W::Unarmed],
            weapon_balance_focus: &[],
            broad_family_mastery_at_n3: true,
            techniques: &[
                (T::Punch, 1), (T::Knee, 1), (T::Kick, 1), (T::Block, 1), (T::Dodge, 1), (T::Probe, 1),
                (T::Grab, 2), (T::Takedown, 2), (T::Push, 2), (T::Elbow, 2),
                (T::Escape, 2), (T::Root, 2),
                (T::Throw, 3), (T::Parry, 3), (T::Feint, 3),
            ],
        },
        MartialStyleCurriculum {
            id: MartialStyleId::SavateLaCanne,
            name: "Savate (Boxe Française & La Canne)",
            governing_skill_id: "kicking_full_limb",
            ground_trained: false,
            weapon_families: &[W::Unarmed, W::ShortBlades, W::SticksAndBatons],
            weapon_balance_focus: &[(W::ShortBlades, B::HybridCutThrust)],
            broad_family_mastery_at_n3: true,
            techniques: &[
                (T::Punch, 1), (T::Kick, 1), (T::Block, 1), (T::Dodge, 1), (T::Probe, 1),
                (T::Thrust, 2), (T::Swing, 2), (T::Parry, 2), (T::Feint, 2), (T::Root, 2),
                (T::Disarm, 3), (T::Trap, 3), (T::Push, 3), (T::Counter, 3),
            ],
        },
        MartialStyleCurriculum {
            id: MartialStyleId::WrestlingFolkstyleGreco,
            name: "Wrestling (Folkstyle / Greco-Roman)",
            governing_skill_id: "clinch_and_throws",
            ground_trained: true,
            weapon_families: &[W::Unarmed],
            weapon_balance_focus: &[],
            broad_family_mastery_at_n3: true,
            techniques: &[
                (T::Grab, 1), (T::Takedown, 1), (T::Push, 1), (T::Root, 1), (T::Escape, 1),
                (T::Throw, 2), (T::Feint, 2),
                (T::Trap, 3),
            ],
        },
        MartialStyleCurriculum {
            id: MartialStyleId::JudoSambo,
            name: "Judo / Sambo",
            governing_skill_id: "clinch_and_throws",
            ground_trained: true,
            weapon_families: &[W::Unarmed],
            weapon_balance_focus: &[],
            broad_family_mastery_at_n3: true,
            techniques: &[
                (T::Grab, 1), (T::Takedown, 1), (T::Throw, 1), (T::Push, 1), (T::Root, 1), (T::Escape, 1),
                (T::Lock, 2), (T::Feint, 2),
                (T::Trap, 3),
            ],
        },
        MartialStyleCurriculum {
            id: MartialStyleId::BrazilianJiuJitsu,
            name: "Brazilian Jiu-Jitsu (BJJ)",
            governing_skill_id: "ground_fighting",
            ground_trained: true,
            weapon_families: &[W::Unarmed],
            weapon_balance_focus: &[],
            broad_family_mastery_at_n3: true,
            techniques: &[
                (T::Grab, 1), (T::Lock, 1), (T::Escape, 1), (T::Root, 1),
                (T::Takedown, 2), (T::Trap, 2), (T::Push, 2), (T::Feint, 2),
                (T::Throw, 3),
            ],
        },
        MartialStyleCurriculum {
            id: MartialStyleId::DumogFilipinoGrappling,
            name: "Dumog (Filipino Clinch & Grappling)",
            governing_skill_id: "clinch_and_throws",
            ground_trained: true,
            weapon_families: &[W::Unarmed],
            weapon_balance_focus: &[],
            broad_family_mastery_at_n3: true,
            techniques: &[
                (T::Grab, 1), (T::Takedown, 1), (T::Push, 1), (T::Root, 1), (T::Escape, 1),
                (T::Throw, 2), (T::Trap, 2), (T::Lock, 2), (T::HeadButt, 2), (T::Parry, 2),
                (T::Feint, 2), (T::Probe, 2),
                (T::Disarm, 3), (T::Counter, 3),
            ],
        },
        MartialStyleCurriculum {
            id: MartialStyleId::KaliEskrimaFma,
            name: "Kali / Eskrima / Arnis (FMA)",
            governing_skill_id: "armed_melee_weaponry",
            ground_trained: false,
            weapon_families: &[W::Unarmed, W::ShortBlades, W::SticksAndBatons, W::OneHandedSwords],
            weapon_balance_focus: &[
                (W::ShortBlades, B::HybridCutThrust),
                (W::OneHandedSwords, B::HybridCutThrust),
            ],
            broad_family_mastery_at_n3: true,
            techniques: &[
                (T::Thrust, 1), (T::Swing, 1), (T::Block, 1), (T::Parry, 1), (T::Dodge, 1), (T::Probe, 1),
                (T::Disarm, 2), (T::Trap, 2), (T::Push, 2), (T::Punch, 2), (T::Counter, 2),
                (T::Feint, 2), (T::Root, 2),
                (T::Elbow, 3),
            ],
        },
        MartialStyleCurriculum {
            id: MartialStyleId::SilatUpright,
            name: "Silat (Upright Cimande / Setia Hati)",
            governing_skill_id: "hand_striking",
            ground_trained: false,
            weapon_families: &[W::Unarmed, W::ShortBlades, W::OneHandedSwords, W::PolearmsAndStaves],
            weapon_balance_focus: &[
                (W::ShortBlades, B::Slasher),
                (W::OneHandedSwords, B::HybridCutThrust),
                (W::PolearmsAndStaves, B::Neutral),
            ],
            broad_family_mastery_at_n3: true,
            techniques: &[
                (T::Punch, 1), (T::Thrust, 1), (T::Swing, 1), (T::Block, 1), (T::Parry, 1),
                (T::Dodge, 1), (T::Probe, 1),
                (T::Disarm, 2), (T::Trap, 2), (T::Push, 2), (T::Elbow, 2), (T::Counter, 2),
                (T::Feint, 2), (T::Root, 2),
                (T::Kick, 3),
            ],
        },
        MartialStyleCurriculum {
            id: MartialStyleId::SilatHarimauBuaya,
            name: "Silat Harimau / Silat Buaya (Ground-Trained)",
            governing_skill_id: "hand_striking",
            ground_trained: true,
            weapon_families: &[W::Unarmed, W::ShortBlades, W::OneHandedSwords, W::PolearmsAndStaves],
            weapon_balance_focus: &[
                (W::ShortBlades, B::Slasher),
                (W::OneHandedSwords, B::HybridCutThrust),
                (W::PolearmsAndStaves, B::Neutral),
            ],
            broad_family_mastery_at_n3: true,
            techniques: &[
                (T::Punch, 1), (T::Thrust, 1), (T::Swing, 1), (T::Block, 1), (T::Parry, 1),
                (T::Dodge, 1), (T::Probe, 1),
                (T::Grab, 2), (T::Disarm, 2), (T::Trap, 2), (T::Lock, 2), (T::Push, 2),
                (T::Elbow, 2), (T::Counter, 2), (T::Feint, 2), (T::Escape, 2), (T::Root, 2),
                (T::Takedown, 3),
            ],
        },
        MartialStyleCurriculum {
            id: MartialStyleId::FencingClassicalSport,
            name: "Fencing (Foil / Épée — Point Control, Weapons-Only)",
            governing_skill_id: "armed_melee_weaponry",
            ground_trained: false,
            weapon_families: &[W::OneHandedSwords],
            weapon_balance_focus: &[(W::OneHandedSwords, B::Thruster)],
            broad_family_mastery_at_n3: false,
            techniques: &[
                (T::Thrust, 1), (T::Swing, 1), (T::Block, 1), (T::Parry, 1), (T::Dodge, 1), (T::Probe, 1),
                (T::Disarm, 2), (T::Trap, 2), (T::Push, 2), (T::Counter, 2), (T::Feint, 2), (T::Root, 2),
            ],
        },
        MartialStyleCurriculum {
            id: MartialStyleId::FencingSabre,
            name: "Fencing (Sabre — Cut-and-Thrust, Weapons-Only)",
            governing_skill_id: "armed_melee_weaponry",
            ground_trained: false,
            weapon_families: &[W::OneHandedSwords],
            weapon_balance_focus: &[(W::OneHandedSwords, B::Slasher)],
            broad_family_mastery_at_n3: false,
            techniques: &[
                (T::Thrust, 1), (T::Swing, 1), (T::Block, 1), (T::Parry, 1), (T::Dodge, 1), (T::Probe, 1),
                (T::Disarm, 2), (T::Trap, 2), (T::Push, 2), (T::Counter, 2), (T::Feint, 2), (T::Root, 2),
            ],
        },
        MartialStyleCurriculum {
            id: MartialStyleId::KendoKenjutsu,
            name: "Kendo / Kenjutsu (2H Katana — Weapons-Only)",
            governing_skill_id: "armed_melee_weaponry",
            ground_trained: false,
            weapon_families: &[W::TwoHandedSwords],
            weapon_balance_focus: &[(W::TwoHandedSwords, B::HybridCutThrust)],
            broad_family_mastery_at_n3: false,
            techniques: &[
                (T::Thrust, 1), (T::Swing, 1), (T::Block, 1), (T::Parry, 1), (T::Dodge, 1), (T::Probe, 1),
                (T::Disarm, 2), (T::Trap, 2), (T::Push, 2), (T::Counter, 2), (T::Feint, 2), (T::Root, 2),
            ],
        },
        MartialStyleCurriculum {
            id: MartialStyleId::HemaLongswordRingen,
            name: "HEMA Longsword & Ringen",
            governing_skill_id: "armed_melee_weaponry",
            ground_trained: false,
            weapon_families: &[W::Unarmed, W::ShortBlades, W::TwoHandedSwords],
            weapon_balance_focus: &[
                (W::ShortBlades, B::HybridCutThrust),
                (W::TwoHandedSwords, B::Thruster),
            ],
            broad_family_mastery_at_n3: true,
            techniques: &[
                (T::Thrust, 1), (T::Swing, 1), (T::Block, 1), (T::Parry, 1), (T::Dodge, 1), (T::Probe, 1),
                (T::Grab, 2), (T::Disarm, 2), (T::Takedown, 2), (T::Trap, 2), (T::Push, 2),
                (T::Counter, 2), (T::Feint, 2), (T::Escape, 2), (T::Root, 2),
                (T::Throw, 3),
            ],
        },
        MartialStyleCurriculum {
            id: MartialStyleId::MmaCqcHybrid,
            name: "MMA / Lethal CQC Hybrid",
            governing_skill_id: "hand_striking",
            ground_trained: true,
            weapon_families: &[W::Unarmed, W::ShortBlades],
            weapon_balance_focus: &[(W::ShortBlades, B::HybridCutThrust)],
            broad_family_mastery_at_n3: true,
            techniques: &[
                (T::Grab, 1), (T::Takedown, 1), (T::Push, 1), (T::Punch, 1), (T::Kick, 1),
                (T::Block, 1), (T::Dodge, 1), (T::Escape, 1), (T::Probe, 1), (T::Root, 1),
                (T::Throw, 2), (T::Lock, 2), (T::Elbow, 2), (T::HeadButt, 2),
                (T::Parry, 2), (T::Feint, 2),
                (T::Knee, 3), (T::Trap, 3), (T::Thrust, 3), (T::Swing, 3),
            ],
        },
    ]
};

impl_static_catalog!(MartialStyleId => MartialStyleCurriculum : MARTIAL_STYLE_CURRICULA, id = id, fn = canonical_martial_styles);

#[allow(clippy::too_many_arguments)]
fn evaluate_access_parts(
    style_id: MartialStyleId,
    style_name: &str,
    techniques: &[(CombatTechniqueId, usize)],
    trained_families: &[WeaponErgonomicFamily],
    trained_balance_focus: &[(WeaponErgonomicFamily, WeaponBalanceProfile)],
    broad_family_mastery_at_n3: bool,
    skill_n: usize,
    technique: CombatTechniqueId,
    weapon_profile: Option<(WeaponErgonomicFamily, WeaponBalanceProfile)>,
) -> TechniqueSkillAccessResult {
    let tech_spec = technique.spec();
    let familiarity = weapon_profile
        .map(|(fam, bal)| {
            evaluate_weapon_familiarity(
                trained_families,
                trained_balance_focus,
                broad_family_mastery_at_n3,
                skill_n as i32,
                fam,
                bal,
            )
        })
        .unwrap_or(WeaponFamiliarityResult {
            weapon_family: WeaponErgonomicFamily::Unarmed,
            balance_profile: WeaponBalanceProfile::Neutral,
            status: WeaponFamiliarityStatus::Trained,
            delta_ext_penalty: 0,
            tc_act_penalty: 0,
            tc_decide_penalty: 0,
            exposure_penalty: 0,
        });

    let found_req = techniques
        .iter()
        .find(|(t, _)| *t == technique)
        .map(|(_, req_n)| *req_n);

    let (status, allowed, required_skill_n, base_dext, base_tcd, base_exp, mut reason) =
        if let Some(req_n) = found_req {
            if skill_n >= req_n {
                (
                    TechniqueAccessStatus::Unlocked,
                    true,
                    req_n,
                    0,
                    0,
                    0,
                    None,
                )
            } else if tech_spec.is_technical_gate {
                (
                    TechniqueAccessStatus::LockedRequiresTraining,
                    false,
                    req_n,
                    0,
                    0,
                    0,
                    Some(format!(
                        "{} requires {} at N >= {req_n} (current N = {skill_n}).",
                        technique.label(),
                        style_name
                    )),
                )
            } else {
                (
                    TechniqueAccessStatus::ImprovisedPenalty,
                    true,
                    req_n,
                    4,
                    2,
                    2,
                    Some(format!(
                        "{} attempted below {} N >= {req_n}: Improvised (+4 Δ_ext, +2 TC_decide, +2 Exposure).",
                        technique.label(),
                        style_name
                    )),
                )
            }
        } else if tech_spec.is_technical_gate {
            (
                TechniqueAccessStatus::LockedRequiresTraining,
                false,
                tech_spec.min_skill_n.max(2),
                0,
                0,
                0,
                Some(format!(
                    "{} is not in {} curriculum (requires specialized style training).",
                    technique.label(),
                    style_name
                )),
            )
        } else {
            (
                TechniqueAccessStatus::ImprovisedPenalty,
                true,
                tech_spec.min_skill_n,
                4,
                2,
                2,
                Some(format!(
                    "{} is outside {} curriculum: Improvised (+4 Δ_ext, +2 TC_decide, +2 Exposure).",
                    technique.label(),
                    style_name
                )),
            )
        };

    if allowed && familiarity.status != WeaponFamiliarityStatus::Trained {
        let fam_note = format!(
            "Weapon balance '{} ({})' is {} under {} (+{} Δ_ext, +{} TC_act, +{} TC_decide).",
            familiarity.weapon_family.label(),
            familiarity.balance_profile.label(),
            familiarity.status.label(),
            style_name,
            familiarity.delta_ext_penalty,
            familiarity.tc_act_penalty,
            familiarity.tc_decide_penalty,
        );
        reason = Some(match reason {
            Some(prev) => format!("{prev} {fam_note}"),
            None => fam_note,
        });
    }

    TechniqueSkillAccessResult {
        style: style_id,
        style_name: style_name.to_string(),
        outcome: TechniqueAccessOutcome {
            technique,
            status,
            allowed,
            required_skill_n,
            delta_ext_penalty: base_dext + familiarity.delta_ext_penalty,
            tc_decide_penalty: base_tcd + familiarity.tc_decide_penalty,
            tc_act_penalty: familiarity.tc_act_penalty,
            exposure_penalty: base_exp + familiarity.exposure_penalty,
            weapon_familiarity: familiarity.status,
            reason,
        },
    }
}

fn resolve_weapon_profile(
    weapon_id: Option<MeleeWeaponId>,
    weapon_grip: Option<WeaponGripMode>,
) -> Option<(WeaponErgonomicFamily, WeaponBalanceProfile)> {
    weapon_id.map(|wid| {
        let spec = wid.spec();
        spec.resolve_for_grip(weapon_grip)
            .map_or((spec.family, spec.balance_profile), |eff| {
                (eff.family, eff.balance_profile)
            })
    })
}

/// Evaluates whether a single [`MartialStyleId`] preset at `skill_n` unlocks `technique`
/// (`docs/ttrpg/05-combat/melee_combat.md` §4.3).
#[must_use]
pub fn evaluate_technique_skill_access(
    style: MartialStyleId,
    skill_n: usize,
    technique: CombatTechniqueId,
) -> TechniqueSkillAccessResult {
    evaluate_preset_style_access(style, skill_n, technique, None, None)
}

/// Evaluates whether a single [`MartialStyleId`] preset at `skill_n` unlocks `technique`
/// and checks 2-axis weapon familiarity ([`WeaponErgonomicFamily`] × [`WeaponBalanceProfile`])
/// when `weapon_id` is supplied.
#[must_use]
pub fn evaluate_preset_style_access(
    style: MartialStyleId,
    skill_n: usize,
    technique: CombatTechniqueId,
    weapon_id: Option<MeleeWeaponId>,
    weapon_grip: Option<WeaponGripMode>,
) -> TechniqueSkillAccessResult {
    let curriculum = style.spec();
    evaluate_access_parts(
        style,
        curriculum.name,
        curriculum.techniques,
        curriculum.weapon_families,
        curriculum.weapon_balance_focus,
        curriculum.broad_family_mastery_at_n3,
        skill_n,
        technique,
        resolve_weapon_profile(weapon_id, weapon_grip),
    )
}

/// Evaluates whether a custom [`CompiledMartialStyle`] at `skill_n` unlocks `technique`
/// and checks 2-axis weapon familiarity ([`WeaponErgonomicFamily`] × [`WeaponBalanceProfile`])
/// when `weapon_id` is supplied.
#[must_use]
pub fn evaluate_compiled_style_access(
    style: &CompiledMartialStyle,
    skill_n: usize,
    technique: CombatTechniqueId,
    weapon_id: Option<MeleeWeaponId>,
    weapon_grip: Option<WeaponGripMode>,
) -> TechniqueSkillAccessResult {
    let preset_id = MartialStyleId::from_code_str(&style.id).unwrap_or_default();
    evaluate_access_parts(
        preset_id,
        &style.name,
        &style.techniques,
        &style.trained_weapon_families,
        &style.weapon_balance_focus,
        style.broad_family_mastery_at_n3,
        skill_n,
        technique,
        resolve_weapon_profile(weapon_id, weapon_grip),
    )
}

/// Evaluates cross-trained technique access across multiple `(MartialStyleId, skill_n)` pairs,
/// returning the best access (`Unlocked` > `ImprovisedPenalty` > `LockedRequiresTraining`).
#[must_use]
pub fn evaluate_cross_trained_technique_access(
    styles: &[(MartialStyleId, usize)],
    technique: CombatTechniqueId,
) -> TechniqueSkillAccessResult {
    let mut best: Option<TechniqueSkillAccessResult> = None;
    for &(style, skill_n) in styles {
        let res = evaluate_technique_skill_access(style, skill_n, technique);
        if res.status == TechniqueAccessStatus::Unlocked {
            return res;
        }
        match &best {
            None => best = Some(res),
            Some(prev)
                if prev.status == TechniqueAccessStatus::LockedRequiresTraining
                    && res.status == TechniqueAccessStatus::ImprovisedPenalty =>
            {
                best = Some(res);
            }
            _ => {}
        }
    }
    best.unwrap_or_else(|| evaluate_technique_skill_access(MartialStyleId::BrawlingStreet, 1, technique))
}

/// Returns `true` if `style` trains active ground fighting and waives the standard `-4` Prone
/// `Tempo Cap` penalty when fighting in `GroundNeutral` or `GroundAdvantage`.
#[must_use]
pub const fn style_waives_prone_tempo_penalty(
    style: MartialStyleId,
    measure: MeasureBand,
) -> bool {
    style.spec().ground_trained
        && matches!(
            measure,
            MeasureBand::GroundNeutral | MeasureBand::GroundAdvantage
        )
}

/// Result of directly evaluating a character's trained Tree 5 Pillar skill ranks
/// (`hand_striking`, `kicking_full_limb`, `clinch_and_throws`, `ground_fighting`,
/// `trapping_and_counters`, `armed_melee_weaponry`) against a [`CombatTechniqueId`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PillarTechniqueAccessResult {
    pub governing_pillar: Option<StylePillarId>,
    pub governing_skill_id: Option<String>,
    pub governing_skill_n: usize,
    pub ground_trained: bool,
    #[serde(flatten)]
    pub outcome: TechniqueAccessOutcome,
}

impl Deref for PillarTechniqueAccessResult {
    type Target = TechniqueAccessOutcome;

    fn deref(&self) -> &Self::Target {
        &self.outcome
    }
}

impl DerefMut for PillarTechniqueAccessResult {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.outcome
    }
}

/// Evaluates whether a character's per-pillar Tree 5 skill ranks `(StylePillarId, N)` unlock
/// `technique` (Core at Pillar `N >= 1`, Mastery at Pillar `N >= 2` or `N >= 1` if in
/// `signature_n1_promotions`) and checks 2-axis weapon familiarity when `weapon_id` is supplied.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn evaluate_pillar_skills_access(
    pillar_ranks: &[(StylePillarId, usize)],
    trained_weapon_families: &[WeaponErgonomicFamily],
    trained_weapon_balance_focus: &[(WeaponErgonomicFamily, WeaponBalanceProfile)],
    broad_family_mastery_at_n3: bool,
    signature_n1_promotions: &[CombatTechniqueId],
    technique: CombatTechniqueId,
    weapon_id: Option<MeleeWeaponId>,
    weapon_grip: Option<WeaponGripMode>,
) -> PillarTechniqueAccessResult {
    let tech_spec = technique.spec();
    let ground_trained = pillar_ranks
        .iter()
        .any(|&(p, n)| p == StylePillarId::GroundFighting && n >= 1);
    let armed_n = pillar_ranks
        .iter()
        .filter(|&&(p, _)| p == StylePillarId::ArmedWeaponry)
        .map(|&(_, n)| n)
        .max()
        .unwrap_or(0);

    let familiarity = resolve_weapon_profile(weapon_id, weapon_grip)
        .map(|(fam, bal)| {
            evaluate_weapon_familiarity(
                trained_weapon_families,
                trained_weapon_balance_focus,
                broad_family_mastery_at_n3,
                armed_n as i32,
                fam,
                bal,
            )
        })
        .unwrap_or(WeaponFamiliarityResult {
            weapon_family: WeaponErgonomicFamily::Unarmed,
            balance_profile: WeaponBalanceProfile::Neutral,
            status: WeaponFamiliarityStatus::Trained,
            delta_ext_penalty: 0,
            tc_act_penalty: 0,
            tc_decide_penalty: 0,
            exposure_penalty: 0,
        });

    let mut best_match: Option<(StylePillarId, usize, usize)> = None;
    for &(pillar, n) in pillar_ranks {
        if n == 0 {
            continue;
        }
        let req_opt = if pillar.core_techniques().contains(&technique) {
            Some(1)
        } else if pillar.mastery_techniques().contains(&technique) {
            Some(if signature_n1_promotions.contains(&technique) {
                1
            } else {
                2
            })
        } else {
            None
        };
        let Some(req_n) = req_opt else {
            continue;
        };
        best_match = match best_match {
            None => Some((pillar, n, req_n)),
            Some((bp, bn, breq)) => {
                let cur_unlocked = n >= req_n;
                let best_unlocked = bn >= breq;
                let replace = match (cur_unlocked, best_unlocked) {
                    (true, false) => true,
                    (false, true) => false,
                    (true, true) => n > bn || (n == bn && req_n < breq),
                    (false, false) => {
                        let cur_gap = req_n - n;
                        let best_gap = breq - bn;
                        cur_gap < best_gap || (cur_gap == best_gap && n > bn)
                    }
                };
                if replace {
                    Some((pillar, n, req_n))
                } else {
                    Some((bp, bn, breq))
                }
            }
        };
    }

    let (
        governing_pillar,
        governing_skill_id,
        governing_skill_n,
        status,
        allowed,
        required_skill_n,
        base_dext,
        base_tcd,
        base_exp,
        mut reason,
    ) = match best_match {
        Some((pillar, n, req_n)) if n >= req_n => (
            Some(pillar),
            Some(pillar.skill_id().to_string()),
            n,
            TechniqueAccessStatus::Unlocked,
            true,
            req_n,
            0,
            0,
            0,
            None,
        ),
        Some((pillar, n, req_n)) if tech_spec.is_technical_gate => (
            Some(pillar),
            Some(pillar.skill_id().to_string()),
            n,
            TechniqueAccessStatus::LockedRequiresTraining,
            false,
            req_n,
            0,
            0,
            0,
            Some(format!(
                "{} requires {} at N >= {req_n} (current N = {n}).",
                technique.label(),
                pillar.label()
            )),
        ),
        Some((pillar, n, req_n)) => (
            Some(pillar),
            Some(pillar.skill_id().to_string()),
            n,
            TechniqueAccessStatus::ImprovisedPenalty,
            true,
            req_n,
            4,
            2,
            2,
            Some(format!(
                "{} attempted below {} N >= {req_n}: Improvised (+4 Δ_ext, +2 TC_decide, +2 Exposure).",
                technique.label(),
                pillar.label()
            )),
        ),
        None if tech_spec.is_technical_gate => (
            None,
            None,
            0,
            TechniqueAccessStatus::LockedRequiresTraining,
            false,
            tech_spec.min_skill_n.max(2),
            0,
            0,
            0,
            Some(format!(
                "{} requires training in a governing Pillar skill.",
                technique.label()
            )),
        ),
        None => (
            None,
            None,
            0,
            TechniqueAccessStatus::ImprovisedPenalty,
            true,
            tech_spec.min_skill_n,
            4,
            2,
            2,
            Some(format!(
                "{} is outside trained Pillars: Improvised (+4 Δ_ext, +2 TC_decide, +2 Exposure).",
                technique.label()
            )),
        ),
    };

    if allowed && familiarity.status != WeaponFamiliarityStatus::Trained {
        let fam_note = format!(
            "Weapon balance '{} ({})' is {} (+{} Δ_ext, +{} TC_act, +{} TC_decide).",
            familiarity.weapon_family.label(),
            familiarity.balance_profile.label(),
            familiarity.status.label(),
            familiarity.delta_ext_penalty,
            familiarity.tc_act_penalty,
            familiarity.tc_decide_penalty,
        );
        reason = Some(match reason {
            Some(prev) => format!("{prev} {fam_note}"),
            None => fam_note,
        });
    }

    PillarTechniqueAccessResult {
        governing_pillar,
        governing_skill_id,
        governing_skill_n,
        ground_trained,
        outcome: TechniqueAccessOutcome {
            technique,
            status,
            allowed,
            required_skill_n,
            delta_ext_penalty: base_dext + familiarity.delta_ext_penalty,
            tc_decide_penalty: base_tcd + familiarity.tc_decide_penalty,
            tc_act_penalty: familiarity.tc_act_penalty,
            exposure_penalty: base_exp + familiarity.exposure_penalty,
            weapon_familiarity: familiarity.status,
            reason,
        },
    }
}

/// Returns `true` when the character holds `ground_fighting >= 1` and fights in
/// `GroundNeutral` or `GroundAdvantage`, waiving the standard `-4` Prone `Tempo Cap` penalty.
#[must_use]
pub const fn pillar_skills_waive_prone_tempo_penalty(
    ground_fighting_n: usize,
    measure: MeasureBand,
) -> bool {
    ground_fighting_n >= 1
        && matches!(
            measure,
            MeasureBand::GroundNeutral | MeasureBand::GroundAdvantage
        )
}
