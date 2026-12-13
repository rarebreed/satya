//! # Martial Arts Style Curricula & Skill Level (`N`) Technique Prerequisites (`05-combat`, `03-character`)
//!
//! Ensures fighters do not know every specialized technique at `Skill N = 1` and models
//! real-world martial style specialization (`Boxing`, `Wrestling`, `Karate`, `Muay Thai`,
//! `Judo/Sambo`, `BJJ`, `Silat Harimau/Buaya`, `Dumog/Kali FMA`, `MMA/CQC`, `Armed Blades`):
//! - **In-Curriculum (`skill_n >= req_n`)**: Full execution with zero penalty.
//! - **Basic Physical Moves Out-of-Style**: Allowed as **Improvised** (`+4` $\Delta_{\text{ext}}$,
//!   `+2` `TC_decide`, `+2` Exposure).
//! - **Technical Mastery Moves** (`Parry`, `Feint`, `Throw`, `Trap`, `Lock`, `Disarm`):
//!   **Hard Technical Gate** requiring style training at the curriculum `N`.
//! - **Ground-Trained Styles** (`Wrestling`, `Judo/Sambo`, `BJJ`, `Silat Harimau/Buaya`, `Dumog/FMA`, `MMA/CQC`):
//!   Waive the standard `-4` Prone `Tempo Cap` penalty in `GroundNeutral` and `GroundAdvantage`.

use serde::{Deserialize, Serialize};

use crate::combat_techniques::CombatTechniqueId;
use crate::melee_engagement::MeasureBand;
use satya_engine_core::primitives::StaticCatalog;
use satya_engine_core::{define_coded_enum, impl_static_catalog};

define_coded_enum! {
    /// Canonical 11 Martial Arts & Close-Quarters Style Curricula (`docs/ttrpg/05-combat/melee_combat.md` §4.2).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
    #[serde(rename_all = "snake_case")]
    #[repr(usize)]
    pub enum MartialStyleId [count = 11] {
        /// Untrained / street brawling (`brawling_unarmed_striking`).
        #[default]
        BrawlingStreet => {
            code: "brawling_street",
            label: "Brawling & Street Fighting",
            aliases: ["brawling", "street", "street_fighting"]
        },
        /// Western Boxing (`martial_arts_striking`).
        Boxing => {
            code: "boxing",
            label: "Boxing (Sweet Science)",
            aliases: ["western_boxing"]
        },
        /// Karate / Taekwondo (`martial_arts_striking`).
        KarateTaekwondo => {
            code: "karate_taekwondo",
            label: "Karate / Taekwondo",
            aliases: ["karate", "taekwondo", "tkd"]
        },
        /// Muay Thai / Kickboxing (`martial_arts_striking`).
        MuayThaiKickboxing => {
            code: "muay_thai_kickboxing",
            label: "Muay Thai / Kickboxing",
            aliases: ["muay_thai", "kickboxing", "nak_muay"]
        },
        /// Folkstyle / Freestyle / Greco-Roman Wrestling (`grappling_wrestling_submissions`).
        WrestlingFolkstyleGreco => {
            code: "wrestling_folkstyle_greco",
            label: "Wrestling (Folkstyle / Greco-Roman)",
            aliases: ["wrestling", "folkstyle", "greco"]
        },
        /// Judo / Sambo (`grappling_wrestling_submissions`).
        JudoSambo => {
            code: "judo_sambo",
            label: "Judo / Sambo",
            aliases: ["judo", "sambo"]
        },
        /// Brazilian Jiu-Jitsu (`grappling_wrestling_submissions`).
        BrazilianJiuJitsu => {
            code: "brazilian_jiu_jitsu",
            label: "Brazilian Jiu-Jitsu (BJJ)",
            aliases: ["bjj", "jiu_jitsu", "jiujitsu"]
        },
        /// Silat Harimau / Silat Buaya (`systematized_martial_arts`).
        SilatHarimauBuaya => {
            code: "silat_harimau_buaya",
            label: "Silat Harimau / Silat Buaya",
            aliases: ["silat", "harimau", "buaya", "silat_buaya", "silat_harimau"]
        },
        /// Dumog / Kali / Eskrima FMA (`systematized_martial_arts`).
        DumogKaliFma => {
            code: "dumog_kali_fma",
            label: "Dumog / Kali / Eskrima (FMA)",
            aliases: ["dumog", "kali", "eskrima", "fma"]
        },
        /// Mixed Martial Arts / Lethal CQC (`systematized_martial_arts` / `lethal_cqc`).
        MmaCqcHybrid => {
            code: "mma_cqc_hybrid",
            label: "MMA / Lethal CQC Hybrid",
            aliases: ["mma", "cqc", "lethal_cqc"]
        },
        /// Armed Fencing, Long Blades, Knives & Polearms (`swords_fencing_long_blades` / `short_blades_knife_fighting` / `blunt_impact_weapons_polearms`).
        ArmedFencingBlades => {
            code: "armed_fencing_blades",
            label: "Armed Fencing, Blades & Polearms",
            aliases: ["fencing", "blades", "knife_fighting", "polearms"]
        },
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

/// Static curriculum entry for one [`MartialStyleId`] (`docs/ttrpg/05-combat/melee_combat.md` §4.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MartialStyleCurriculum {
    pub id: MartialStyleId,
    pub name: &'static str,
    /// Canonical Tree 5 governing skill ID in `skills_catalog.rs`.
    pub governing_skill_id: &'static str,
    /// Whether this style trains active floor fighting (`GroundNeutral`/`GroundAdvantage` prone Tempo waiver).
    pub ground_trained: bool,
    /// `(CombatTechniqueId, min_skill_n)` unlocks for this style.
    pub techniques: &'static [(CombatTechniqueId, usize)],
}

/// Evaluation of a character's access to a specific [`CombatTechniqueId`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TechniqueSkillAccessResult {
    pub style: MartialStyleId,
    pub technique: CombatTechniqueId,
    pub status: TechniqueAccessStatus,
    pub allowed: bool,
    pub required_skill_n: usize,
    pub delta_ext_penalty: i32,
    pub tc_decide_penalty: i32,
    pub exposure_penalty: i32,
    pub reason: Option<String>,
}

/// Canonical 11-Style Martial Arts Curriculum Table (`docs/ttrpg/05-combat/melee_combat.md` §4.2).
pub const MARTIAL_STYLE_CURRICULA: [MartialStyleCurriculum; 11] = [
    MartialStyleCurriculum {
        id: MartialStyleId::BrawlingStreet,
        name: "Brawling & Street Fighting",
        governing_skill_id: "brawling_unarmed_striking",
        ground_trained: false,
        techniques: &[
            (CombatTechniqueId::Punch, 1),
            (CombatTechniqueId::Push, 1),
            (CombatTechniqueId::Grab, 1),
            (CombatTechniqueId::HeadButt, 1),
            (CombatTechniqueId::Block, 1),
            (CombatTechniqueId::Dodge, 1),
            (CombatTechniqueId::Escape, 1),
            (CombatTechniqueId::Root, 1),
            (CombatTechniqueId::Kick, 2),
            (CombatTechniqueId::Elbow, 2),
            (CombatTechniqueId::Takedown, 2),
        ],
    },
    MartialStyleCurriculum {
        id: MartialStyleId::Boxing,
        name: "Boxing (Sweet Science)",
        governing_skill_id: "martial_arts_striking",
        ground_trained: false,
        techniques: &[
            (CombatTechniqueId::Punch, 1),
            (CombatTechniqueId::Block, 1),
            (CombatTechniqueId::Dodge, 1),
            (CombatTechniqueId::Probe, 1),
            (CombatTechniqueId::Parry, 2),
            (CombatTechniqueId::Feint, 2),
            (CombatTechniqueId::Escape, 2),
            (CombatTechniqueId::Trap, 3),
            (CombatTechniqueId::Push, 3),
        ],
    },
    MartialStyleCurriculum {
        id: MartialStyleId::KarateTaekwondo,
        name: "Karate / Taekwondo",
        governing_skill_id: "martial_arts_striking",
        ground_trained: false,
        techniques: &[
            (CombatTechniqueId::Punch, 1),
            (CombatTechniqueId::Kick, 1),
            (CombatTechniqueId::Block, 1),
            (CombatTechniqueId::Probe, 1),
            (CombatTechniqueId::Dodge, 1),
            (CombatTechniqueId::Parry, 2),
            (CombatTechniqueId::Feint, 2),
            (CombatTechniqueId::Root, 2),
            (CombatTechniqueId::Elbow, 3),
            (CombatTechniqueId::Knee, 3),
            (CombatTechniqueId::Push, 3),
        ],
    },
    MartialStyleCurriculum {
        id: MartialStyleId::MuayThaiKickboxing,
        name: "Muay Thai / Kickboxing",
        governing_skill_id: "martial_arts_striking",
        ground_trained: false,
        techniques: &[
            (CombatTechniqueId::Punch, 1),
            (CombatTechniqueId::Kick, 1),
            (CombatTechniqueId::Block, 1),
            (CombatTechniqueId::Probe, 1),
            (CombatTechniqueId::Knee, 2),
            (CombatTechniqueId::Elbow, 2),
            (CombatTechniqueId::Grab, 2),
            (CombatTechniqueId::Parry, 2),
            (CombatTechniqueId::Dodge, 2),
            (CombatTechniqueId::Feint, 2),
            (CombatTechniqueId::Throw, 3),
            (CombatTechniqueId::Push, 3),
            (CombatTechniqueId::Trap, 3),
            (CombatTechniqueId::Root, 3),
        ],
    },
    MartialStyleCurriculum {
        id: MartialStyleId::WrestlingFolkstyleGreco,
        name: "Wrestling (Folkstyle / Greco-Roman)",
        governing_skill_id: "grappling_wrestling_submissions",
        ground_trained: true,
        techniques: &[
            (CombatTechniqueId::Grab, 1),
            (CombatTechniqueId::Takedown, 1),
            (CombatTechniqueId::Push, 1),
            (CombatTechniqueId::Root, 1),
            (CombatTechniqueId::Escape, 1),
            (CombatTechniqueId::Throw, 2),
            (CombatTechniqueId::Probe, 2),
            (CombatTechniqueId::Feint, 2),
            (CombatTechniqueId::Dodge, 2),
            (CombatTechniqueId::Trap, 3),
            (CombatTechniqueId::Disarm, 3),
        ],
    },
    MartialStyleCurriculum {
        id: MartialStyleId::JudoSambo,
        name: "Judo / Sambo",
        governing_skill_id: "grappling_wrestling_submissions",
        ground_trained: true,
        techniques: &[
            (CombatTechniqueId::Grab, 1),
            (CombatTechniqueId::Push, 1),
            (CombatTechniqueId::Root, 1),
            (CombatTechniqueId::Escape, 1),
            (CombatTechniqueId::Throw, 2),
            (CombatTechniqueId::Takedown, 2),
            (CombatTechniqueId::Probe, 2),
            (CombatTechniqueId::Parry, 2),
            (CombatTechniqueId::Lock, 3),
            (CombatTechniqueId::Feint, 3),
            (CombatTechniqueId::Trap, 3),
        ],
    },
    MartialStyleCurriculum {
        id: MartialStyleId::BrazilianJiuJitsu,
        name: "Brazilian Jiu-Jitsu (BJJ)",
        governing_skill_id: "grappling_wrestling_submissions",
        ground_trained: true,
        techniques: &[
            (CombatTechniqueId::Grab, 1),
            (CombatTechniqueId::Escape, 1),
            (CombatTechniqueId::Root, 1),
            (CombatTechniqueId::Block, 1),
            (CombatTechniqueId::Lock, 2),
            (CombatTechniqueId::Trap, 2),
            (CombatTechniqueId::Probe, 2),
            (CombatTechniqueId::Takedown, 2),
            (CombatTechniqueId::Throw, 3),
            (CombatTechniqueId::Feint, 3),
            (CombatTechniqueId::Push, 3),
        ],
    },
    MartialStyleCurriculum {
        id: MartialStyleId::SilatHarimauBuaya,
        name: "Silat Harimau / Silat Buaya",
        governing_skill_id: "systematized_martial_arts",
        ground_trained: true,
        techniques: &[
            (CombatTechniqueId::Punch, 1),
            (CombatTechniqueId::Elbow, 1),
            (CombatTechniqueId::Dodge, 1),
            (CombatTechniqueId::Root, 1),
            (CombatTechniqueId::Probe, 1),
            (CombatTechniqueId::Kick, 2),
            (CombatTechniqueId::Knee, 2),
            (CombatTechniqueId::Parry, 2),
            (CombatTechniqueId::Trap, 2),
            (CombatTechniqueId::Takedown, 2),
            (CombatTechniqueId::Escape, 2),
            (CombatTechniqueId::Throw, 3),
            (CombatTechniqueId::Lock, 3),
            (CombatTechniqueId::Disarm, 3),
            (CombatTechniqueId::Feint, 3),
            (CombatTechniqueId::Thrust, 3),
            (CombatTechniqueId::Swing, 3),
        ],
    },
    MartialStyleCurriculum {
        id: MartialStyleId::DumogKaliFma,
        name: "Dumog / Kali / Eskrima (FMA)",
        governing_skill_id: "systematized_martial_arts",
        ground_trained: true,
        techniques: &[
            (CombatTechniqueId::Grab, 1),
            (CombatTechniqueId::Push, 1),
            (CombatTechniqueId::Punch, 1),
            (CombatTechniqueId::Thrust, 1),
            (CombatTechniqueId::Swing, 1),
            (CombatTechniqueId::Block, 1),
            (CombatTechniqueId::Probe, 1),
            (CombatTechniqueId::Elbow, 2),
            (CombatTechniqueId::Knee, 2),
            (CombatTechniqueId::Parry, 2),
            (CombatTechniqueId::Trap, 2),
            (CombatTechniqueId::Root, 2),
            (CombatTechniqueId::Escape, 2),
            (CombatTechniqueId::Takedown, 2),
            (CombatTechniqueId::Disarm, 3),
            (CombatTechniqueId::Lock, 3),
            (CombatTechniqueId::Throw, 3),
            (CombatTechniqueId::Feint, 3),
            (CombatTechniqueId::HeadButt, 3),
        ],
    },
    MartialStyleCurriculum {
        id: MartialStyleId::MmaCqcHybrid,
        name: "MMA / Lethal CQC Hybrid",
        governing_skill_id: "systematized_martial_arts",
        ground_trained: true,
        techniques: &[
            (CombatTechniqueId::Punch, 1),
            (CombatTechniqueId::Grab, 1),
            (CombatTechniqueId::Block, 1),
            (CombatTechniqueId::Dodge, 1),
            (CombatTechniqueId::Probe, 1),
            (CombatTechniqueId::Escape, 1),
            (CombatTechniqueId::Root, 1),
            (CombatTechniqueId::Kick, 2),
            (CombatTechniqueId::Elbow, 2),
            (CombatTechniqueId::Knee, 2),
            (CombatTechniqueId::Takedown, 2),
            (CombatTechniqueId::Parry, 2),
            (CombatTechniqueId::Feint, 2),
            (CombatTechniqueId::Throw, 3),
            (CombatTechniqueId::Lock, 3),
            (CombatTechniqueId::Trap, 3),
            (CombatTechniqueId::Disarm, 3),
            (CombatTechniqueId::Push, 3),
            (CombatTechniqueId::HeadButt, 3),
        ],
    },
    MartialStyleCurriculum {
        id: MartialStyleId::ArmedFencingBlades,
        name: "Armed Fencing, Blades & Polearms",
        governing_skill_id: "swords_fencing_long_blades",
        ground_trained: false,
        techniques: &[
            (CombatTechniqueId::Thrust, 1),
            (CombatTechniqueId::Swing, 1),
            (CombatTechniqueId::Block, 1),
            (CombatTechniqueId::Probe, 1),
            (CombatTechniqueId::Dodge, 1),
            (CombatTechniqueId::Parry, 2),
            (CombatTechniqueId::Feint, 2),
            (CombatTechniqueId::Root, 2),
            (CombatTechniqueId::Trap, 3),
            (CombatTechniqueId::Disarm, 3),
            (CombatTechniqueId::Push, 3),
        ],
    },
];

impl_static_catalog!(MartialStyleId => MartialStyleCurriculum : MARTIAL_STYLE_CURRICULA);

/// Returns all 11 canonical [`MartialStyleCurriculum`] entries.
#[must_use]
pub const fn canonical_martial_styles() -> &'static [MartialStyleCurriculum] {
    MartialStyleId::CATALOG
}

/// Evaluates whether a single [`MartialStyleId`] at `skill_n` unlocks `technique`
/// (`docs/ttrpg/05-combat/melee_combat.md` §4.2).
#[must_use]
pub fn evaluate_technique_skill_access(
    style: MartialStyleId,
    skill_n: usize,
    technique: CombatTechniqueId,
) -> TechniqueSkillAccessResult {
    let curriculum = style.spec();
    let tech_spec = technique.spec();
    let found_req = curriculum
        .techniques
        .iter()
        .find(|(t, _)| *t == technique)
        .map(|(_, req_n)| *req_n);

    if let Some(req_n) = found_req {
        if skill_n >= req_n {
            return TechniqueSkillAccessResult {
                style,
                technique,
                status: TechniqueAccessStatus::Unlocked,
                allowed: true,
                required_skill_n: req_n,
                delta_ext_penalty: 0,
                tc_decide_penalty: 0,
                exposure_penalty: 0,
                reason: None,
            };
        }
        if tech_spec.is_technical_gate {
            return TechniqueSkillAccessResult {
                style,
                technique,
                status: TechniqueAccessStatus::LockedRequiresTraining,
                allowed: false,
                required_skill_n: req_n,
                delta_ext_penalty: 0,
                tc_decide_penalty: 0,
                exposure_penalty: 0,
                reason: Some(format!(
                    "{} requires {} at N >= {req_n} (current N = {skill_n}).",
                    technique.label(),
                    curriculum.name
                )),
            };
        }
        return TechniqueSkillAccessResult {
            style,
            technique,
            status: TechniqueAccessStatus::ImprovisedPenalty,
            allowed: true,
            required_skill_n: req_n,
            delta_ext_penalty: 4,
            tc_decide_penalty: 2,
            exposure_penalty: 2,
            reason: Some(format!(
                "{} attempted below {} N >= {req_n}: Improvised (+4 Δ_ext, +2 TC_decide, +2 Exposure).",
                technique.label(),
                curriculum.name
            )),
        };
    }

    if tech_spec.is_technical_gate {
        TechniqueSkillAccessResult {
            style,
            technique,
            status: TechniqueAccessStatus::LockedRequiresTraining,
            allowed: false,
            required_skill_n: tech_spec.min_skill_n.max(2),
            delta_ext_penalty: 0,
            tc_decide_penalty: 0,
            exposure_penalty: 0,
            reason: Some(format!(
                "{} is not in {} curriculum (requires specialized style training).",
                technique.label(),
                curriculum.name
            )),
        }
    } else {
        TechniqueSkillAccessResult {
            style,
            technique,
            status: TechniqueAccessStatus::ImprovisedPenalty,
            allowed: true,
            required_skill_n: tech_spec.min_skill_n,
            delta_ext_penalty: 4,
            tc_decide_penalty: 2,
            exposure_penalty: 2,
            reason: Some(format!(
                "{} is outside {} curriculum: Improvised (+4 Δ_ext, +2 TC_decide, +2 Exposure).",
                technique.label(),
                curriculum.name
            )),
        }
    }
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
