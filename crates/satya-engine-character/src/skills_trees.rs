//! Canonical 8 Hierarchical Skill Trees Catalog & DAG Validator
//! (`docs/ttrpg/03-character/skills_and_trees.md` Â§1.1â€“Â§1.5, Â§2.1â€“Â§2.4, Â§3.1â€“Â§3.9;
//! `docs/ttrpg/03-character/lifepaths_and_economy.md` Â§1.7.2â€“Â§1.7.3).
//!
//! Implements:
//! - `SkillTreeId` (Trees 1â€“8), `SkillType` (`TAL`, `PHY`, `KNO`, `PHY/KNO`), multi-tag `SkillCategory`,
//!   and `SkillAccessTier` (`Universal`, `Academic`, `VocationalLicensed`, `Restricted`, `Illicit`) (`docs/ttrpg/03-character/skills_and_trees.md` Â§1.1â€“Â§1.5)
//! - Universal Childhood Baseline initializer (`Native Language Speech` at $N = 2$; all other `TAL` skills at $N = 1$) (`docs/ttrpg/03-character/skills_and_trees.md` Â§2.1, Â§3.1)
//! - Complete 8-Tree DAG Registry covering all canonical nodes across Trees 1â€“8 (`docs/ttrpg/03-character/skills_and_trees.md` Â§3.2â€“Â§3.9)
//! - Prerequisite & Advancement Validator enforcing:
//!   1. `[Access]` Tag Gates (`Â§1.5`)
//!   2. Minimum Characteristic (`Min C`) Thresholds (with `-1` relief when linked Domain Aptitude $\ge +2$) (`Â§2.1`)
//!   3. Parent Skill Level Thresholds ($N_{\text{parent}} \ge X$, supporting both AND and OR parent groups) (`Â§2.2`)
//!   4. **Foundation Ceiling Rule**: $N_{\text{child}} \le N_{\text{parent}} + 2$ (`Â§2.3`)
//! - Tree & Sibling Defaulting Resolver (`+4` $\Delta_{\text{ext}}$ per tier step down-tree, `+4` sibling default, or `[No Default]` block) (`docs/ttrpg/03-character/skills_and_trees.md` Â§2.4)
//! - 5-Factor Skill Point (`SP`) Step Cost Calculator (`docs/ttrpg/03-character/lifepaths_and_economy.md` Â§1.7.2â€“Â§1.7.3)

use std::collections::BTreeMap;

use satya_schema::SkillId;
use serde::{Deserialize, Serialize};

use satya_engine_core::characteristics::{
    CharacterAptitudes, CharacterCharacteristics, compute_aptitude_min_c_relief,
    compute_aptitude_training_time_multiplier,
};

pub use crate::skills_catalog::*;
satya_engine_core::define_coded_enum! {
    /// Specific reason why a skill unlock or advancement was rejected by the DAG validator.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum SkillValidationErrorCode {
        UnknownSkill => { code: "UNKNOWN_SKILL", label: "Unknown Skill" },
        TalentFloorViolation => { code: "TALENT_FLOOR_VIOLATION", label: "Talent Floor Violation" },
        MissingAccessGate => { code: "MISSING_ACCESS_GATE", label: "Missing Access Gate" },
        MinCharacteristicShortfall => { code: "MIN_CHARACTERISTIC_SHORTFALL", label: "Minimum Characteristic Shortfall" },
        ParentPrereqShortfall => { code: "PARENT_PREREQ_SHORTFALL", label: "Parent Prerequisite Shortfall" },
        FoundationCeilingExceeded => { code: "FOUNDATION_CEILING_EXCEEDED", label: "Foundation Ceiling Exceeded" },
    }
}

impl PartialEq<&str> for SkillValidationErrorCode {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillValidationFailure {
    pub code: SkillValidationErrorCode,
    pub detail: String,
}

/// Result of validating whether a character can unlock or advance a skill node to `target_level`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillAdvancementValidation {
    pub skill_id: String,
    pub skill_name: String,
    pub target_level: usize,
    pub is_valid: bool,
    pub effective_controller_c: i32,
    pub aptitude_min_c_relief: i32,
    pub failures: Vec<SkillValidationFailure>,
}

fn skill_level_from_map(current_skills: &BTreeMap<SkillId, usize>, skill_id: &str) -> usize {
    let canonical = canonicalize_skill_id(skill_id);
    let direct = current_skills.get(canonical).copied().unwrap_or(0);
    let aliases: &[&str] = match canonical {
        "armed_melee_weaponry" => &[
            "short_blades_knife_fighting",
            "swords_fencing_long_blades",
            "blunt_impact_weapons_polearms",
            "armed_weaponry",
        ],
        "hand_striking" => &["martial_arts_striking"],
        "clinch_and_throws" => &[
            "grappling_wrestling_submissions",
            "grappling_wrestling_clinch",
        ],
        "trapping_and_counters" => &["systematized_martial_arts"],
        _ => &[],
    };
    aliases.iter().fold(direct, |acc, alias| {
        acc.max(current_skills.get(*alias).copied().unwrap_or(0))
    })
}

/// Validate whether a character meets all 4 canonical gates to learn or advance `skill_id` to `target_level`
/// (`docs/ttrpg/03-character/skills_and_trees.md` Â§1.5, Â§2.1â€“Â§2.3):
/// 1. **Academic Tree Freeze / `[Access]` Gate**: Character must hold at least one of the node's `allowed_access` tags
///    (`Universal` is always granted; if `academic_tree_frozen` is true, `Academic`-only nodes cannot be advanced above current level).
/// 2. **Minimum Characteristic (`Min C`) Threshold**: Checked against character's `1â€“20` scores, reduced by `-1` if the
///    node's governing Domain Aptitude is $\ge +2$.
/// 3. **Parent Skill Threshold**: $N_{\text{parent}} \ge X$ (with `AllOf` or `AnyOf` semantics).
/// 4. **Foundation Ceiling Rule**: $N_{\text{target}} \le N_{\text{parent}} + 2$.
#[must_use]
pub fn validate_skill_advancement(
    skill_id: &str,
    target_level: usize,
    current_skills: &BTreeMap<SkillId, usize>,
    characteristics: &CharacterCharacteristics,
    aptitudes: &CharacterAptitudes,
    granted_access_tags: &[SkillAccessTier],
    academic_tree_frozen: bool,
) -> SkillAdvancementValidation {
    let Some(spec) = lookup_skill_node(skill_id) else {
        return SkillAdvancementValidation {
            skill_id: skill_id.to_string(),
            skill_name: skill_id.to_string(),
            target_level,
            is_valid: false,
            effective_controller_c: 10,
            aptitude_min_c_relief: 0,
            failures: vec![SkillValidationFailure {
                code: SkillValidationErrorCode::UnknownSkill,
                detail: format!("Skill '{skill_id}' is not in the canonical 8-tree registry."),
            }],
        };
    };

    let mut failures = Vec::new();
    let effective_controller_c =
        characteristics.compute_controller(spec.primary_char, spec.secondary_char);
    let apt_score = aptitudes.get(spec.governing_aptitude());
    let min_c_relief = compute_aptitude_min_c_relief(apt_score);

    // 0. Talent floor check
    if spec.skill_type == SkillType::Tal && target_level == 0 {
        failures.push(SkillValidationFailure {
            code: SkillValidationErrorCode::TalentFloorViolation,
            detail: format!(
                "Talent '{}' (TAL) has a universal floor of N >= 1 and cannot be reduced to 0.",
                spec.name
            ),
        });
    }

    // 1. Access Tag Gate & Academic Tree Freeze check
    let current_level = skill_level_from_map(current_skills, spec.id);
    let is_universal = spec.allowed_access.contains(&SkillAccessTier::Universal);
    let has_matching_access = is_universal
        || spec.allowed_access.iter().any(|req| {
            if *req == SkillAccessTier::Academic && academic_tree_frozen {
                false
            } else {
                granted_access_tags.contains(req)
            }
        });

    if !has_matching_access && target_level > current_level {
        failures.push(SkillValidationFailure {
            code: SkillValidationErrorCode::MissingAccessGate,
            detail: format!(
                "Skill '{}' requires one of {:?} (Academic Frozen: {}).",
                spec.name, spec.allowed_access, academic_tree_frozen
            ),
        });
    }

    // 2. Minimum Characteristic (Min C) Threshold check (with APT >= +2 relief of -1)
    for &(char_code, required_min_c) in spec.min_chars {
        let effective_min_c = (required_min_c - min_c_relief).max(1);
        let actual_c = characteristics.get_scale(char_code);
        if actual_c < effective_min_c {
            failures.push(SkillValidationFailure {
                code: SkillValidationErrorCode::MinCharacteristicShortfall,
                detail: format!(
                    "Skill '{}' requires {} >= {} (actual: {}).",
                    spec.name,
                    char_code.as_str(),
                    effective_min_c,
                    actual_c
                ),
            });
        }
    }

    // 3. Parent Skill Threshold & 4. Foundation Ceiling (N_child <= N_parent + 2)
    if !spec.parent_prereqs.is_empty() {
        match spec.parent_mode {
            PrerequisiteMode::AllOf => {
                for &(parent_id, min_parent_n) in spec.parent_prereqs {
                    let parent_n = skill_level_from_map(current_skills, parent_id);
                    if parent_n < min_parent_n {
                        failures.push(SkillValidationFailure {
                            code: SkillValidationErrorCode::ParentPrereqShortfall,
                            detail: format!(
                                "Skill '{}' requires parent '{}' >= {} (actual: N={}).",
                                spec.name, parent_id, min_parent_n, parent_n
                            ),
                        });
                    } else if target_level > parent_n + 2 {
                        failures.push(SkillValidationFailure {
                            code: SkillValidationErrorCode::FoundationCeilingExceeded,
                            detail: format!(
                                "Foundation Ceiling violated: '{}' (target N={}) cannot exceed parent '{}' (N={}) + 2.",
                                spec.name, target_level, parent_id, parent_n
                            ),
                        });
                    }
                }
            }
            PrerequisiteMode::AnyOf => {
                let any_meets_min = spec
                    .parent_prereqs
                    .iter()
                    .any(|&(parent_id, min_parent_n)| {
                        skill_level_from_map(current_skills, parent_id) >= min_parent_n
                    });
                if !any_meets_min {
                    failures.push(SkillValidationFailure {
                        code: SkillValidationErrorCode::ParentPrereqShortfall,
                        detail: format!(
                            "Skill '{}' requires at least one parent prerequisite from {:?}.",
                            spec.name, spec.parent_prereqs
                        ),
                    });
                } else {
                    let max_qualifying_parent_n = spec
                        .parent_prereqs
                        .iter()
                        .filter_map(|&(parent_id, min_parent_n)| {
                            let n = skill_level_from_map(current_skills, parent_id);
                            if n >= min_parent_n { Some(n) } else { None }
                        })
                        .max()
                        .unwrap_or(0);
                    if target_level > max_qualifying_parent_n + 2 {
                        failures.push(SkillValidationFailure {
                            code: SkillValidationErrorCode::FoundationCeilingExceeded,
                            detail: format!(
                                "Foundation Ceiling violated: '{}' (target N={}) cannot exceed qualifying parent (N={}) + 2.",
                                spec.name, target_level, max_qualifying_parent_n
                            ),
                        });
                    }
                }
            }
        }
    }

    SkillAdvancementValidation {
        skill_id: spec.id.to_string(),
        skill_name: spec.name.to_string(),
        target_level,
        is_valid: failures.is_empty(),
        effective_controller_c,
        aptitude_min_c_relief: min_c_relief,
        failures,
    }
}

/// Result of resolving a Skill Tree Default when a character has $N = 0$ in a target skill
/// (`docs/ttrpg/03-character/skills_and_trees.md` Â§2.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillDefaultResolution {
    pub target_skill_id: String,
    pub can_attempt: bool,
    pub source_skill_id: Option<String>,
    pub effective_n: usize,
    /// External difficulty penalty $\Delta_{\text{ext}}$ (`0`, `+4`, or `+8`).
    pub default_penalty_delta_ext: i32,
    pub reason: String,
}

/// Resolve whether a character can attempt `target_skill_id` directly or by defaulting down-tree / across siblings
/// (`docs/ttrpg/03-character/skills_and_trees.md` Â§2.4).
///
/// - If the character already has $N \ge 1$ in `target_skill_id`, returns `effective_n = N` and `default_penalty_delta_ext = 0`.
/// - If $N = 0$ and `spec.defaultable == false` (`[No Default]`), the task is **Gated** (`can_attempt = false`).
/// - Otherwise searches immediate parent (`+4` $\Delta_{\text{ext}}$), trained sibling sharing a parent in the same tree
///   (`+4` $\Delta_{\text{ext}}$; preferred over an untrained $N = 1$ `TAL` parent when the sibling has $N \ge 2$),
///   or grandparent (`+8` $\Delta_{\text{ext}}$).
#[must_use]
pub fn resolve_skill_tree_default(
    target_skill_id: &str,
    current_skills: &BTreeMap<SkillId, usize>,
) -> SkillDefaultResolution {
    let Some(spec) = lookup_skill_node(target_skill_id) else {
        return SkillDefaultResolution {
            target_skill_id: target_skill_id.to_string(),
            can_attempt: false,
            source_skill_id: None,
            effective_n: 0,
            default_penalty_delta_ext: 0,
            reason: format!("Unknown skill '{target_skill_id}'."),
        };
    };

    let direct_n = skill_level_from_map(current_skills, spec.id);
    if direct_n >= 1 {
        return SkillDefaultResolution {
            target_skill_id: spec.id.to_string(),
            can_attempt: true,
            source_skill_id: Some(spec.id.to_string()),
            effective_n: direct_n,
            default_penalty_delta_ext: 0,
            reason: format!("Trained directly in '{}' at N={direct_n}.", spec.name),
        };
    }

    if !spec.defaultable {
        return SkillDefaultResolution {
            target_skill_id: spec.id.to_string(),
            can_attempt: false,
            source_skill_id: None,
            effective_n: 0,
            default_penalty_delta_ext: 0,
            reason: format!(
                "Skill '{}' is hard-gated [No Default] and cannot be attempted untrained (N=0).",
                spec.name
            ),
        };
    }

    // 1. Check immediate parents (1 tier step -> +4 Delta_ext)
    let mut best_parent: Option<(&str, usize)> = None;
    for &(parent_id, _) in spec.parent_prereqs {
        let p_n = skill_level_from_map(current_skills, parent_id);
        if p_n >= 1 && best_parent.is_none_or(|(_, best_n)| p_n > best_n) {
            best_parent = Some((parent_id, p_n));
        }
    }

    // 2. Check trained siblings sharing a parent in the same tree (+4 Delta_ext)
    let mut best_sibling: Option<(&str, usize)> = None;
    for node in CANONICAL_SKILL_TREES {
        if node.tree == spec.tree && node.id != spec.id {
            let sib_n = skill_level_from_map(current_skills, node.id);
            if sib_n >= 1 {
                let shares_parent = node
                    .parent_prereqs
                    .iter()
                    .any(|(p1, _)| spec.parent_prereqs.iter().any(|(p2, _)| p1 == p2));
                if shares_parent && best_sibling.is_none_or(|(_, best_n)| sib_n > best_n) {
                    best_sibling = Some((node.id, sib_n));
                }
            }
        }
    }

    if let Some((parent_id, parent_n)) = best_parent {
        let parent_is_untrained_tal = parent_n == 1
            && lookup_skill_node(parent_id).is_some_and(|p| p.skill_type == SkillType::Tal);
        if parent_is_untrained_tal
            && let Some((sib_id, sib_n)) = best_sibling
            && sib_n > parent_n
        {
            return SkillDefaultResolution {
                target_skill_id: spec.id.to_string(),
                can_attempt: true,
                source_skill_id: Some(sib_id.to_string()),
                effective_n: sib_n,
                default_penalty_delta_ext: 4,
                reason: format!(
                    "Sibling default from '{}' (N={sib_n}) with +4 Delta_ext.",
                    sib_id
                ),
            };
        }
        return SkillDefaultResolution {
            target_skill_id: spec.id.to_string(),
            can_attempt: true,
            source_skill_id: Some(parent_id.to_string()),
            effective_n: parent_n,
            default_penalty_delta_ext: 4,
            reason: format!(
                "Down-tree default from parent '{}' (N={parent_n}) with +4 Delta_ext.",
                parent_id
            ),
        };
    }

    if let Some((sib_id, sib_n)) = best_sibling {
        return SkillDefaultResolution {
            target_skill_id: spec.id.to_string(),
            can_attempt: true,
            source_skill_id: Some(sib_id.to_string()),
            effective_n: sib_n,
            default_penalty_delta_ext: 4,
            reason: format!(
                "Sibling default from '{}' (N={sib_n}) with +4 Delta_ext.",
                sib_id
            ),
        };
    }

    // 3. Check grandparents (2 tier steps -> +8 Delta_ext)
    for &(parent_id, _) in spec.parent_prereqs {
        if let Some(parent_spec) = lookup_skill_node(parent_id) {
            for &(gp_id, _) in parent_spec.parent_prereqs {
                let gp_n = skill_level_from_map(current_skills, gp_id);
                if gp_n >= 1 {
                    return SkillDefaultResolution {
                        target_skill_id: spec.id.to_string(),
                        can_attempt: true,
                        source_skill_id: Some(gp_id.to_string()),
                        effective_n: gp_n,
                        default_penalty_delta_ext: 8,
                        reason: format!(
                            "Down-tree default (2 steps) from '{}' (N={gp_n}) with +8 Delta_ext.",
                            gp_id
                        ),
                    };
                }
            }
        }
    }

    SkillDefaultResolution {
        target_skill_id: spec.id.to_string(),
        can_attempt: false,
        source_skill_id: None,
        effective_n: 0,
        default_penalty_delta_ext: 0,
        reason: format!(
            "No trained parent or sibling skill available to default into '{}'.",
            spec.name
        ),
    }
}

satya_engine_core::define_coded_enum! {
    /// Whether a skill step is acquired through **Formal Instruction** (`FOC` + `INS` institutional curriculum)
    /// or **Practical Experience / Self-Study** (`INS` elective / street practice)
    /// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.7.2).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub enum SkillTrainingMode [count = 2] {
        FormalTraining => { code: "FORMAL_TRAINING", label: "Formal Training (FOC + INS)" },
        Experience => { code: "EXPERIENCE", label: "Experience (INS)" },
    }
}

impl SkillTrainingMode {
    #[must_use]
    pub const fn as_label(self) -> &'static str {
        self.label()
    }
}

/// Full 5-factor breakdown of the Skill Point (`SP`) cost to advance a skill by 1 level to `target_level` ($N$)
/// (`docs/ttrpg/03-character/lifepaths_and_economy.md` Â§1.7.2â€“Â§1.7.3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillStepCostBreakdown {
    pub skill_id: String,
    pub target_level: usize,
    pub training_mode: SkillTrainingMode,
    /// Convex step base cost: $\text{Base}(N) = N^2 + N + 4$ (`6 / 10 / 16 / 24 / 34` for $N=1\dots 5$).
    pub base_level_sp: usize,
    pub difficulty_rating: u8,
    /// Difficulty multiplier ($0.80\times$ for D1 Tal, $1.00\times$ for D1 Phy/Kno, $1.25\times$ D2, $1.60\times$ D3, $2.00\times$ D4, $2.50\times$ D5).
    pub difficulty_multiplier: f64,
    /// Effective controlling characteristic $C_{\text{eff}} \in [1, 20]$ ($\lfloor(C_1 + C_2)/2\rfloor$ composite controller per `characteristics_and_aptitudes.md` Â§10.1).
    pub controller_c: i32,
    /// Controlling characteristic multiplier: $\text{clamp}(1.0 - 0.04 \times (C_{\text{eff}} - 10),\; 0.65,\; 1.40)$.
    pub controller_multiplier: f64,
    /// Governing Domain Aptitude score $A \in [-2, +3]$.
    pub aptitude_score: i32,
    pub aptitude_multiplier: f64,
    pub training_mode_multiplier: f64,
    pub final_sp_cost: usize,
}

/// Compute the 5-factor Skill Point (`SP`) cost to advance `skill_id` from `target_level - 1` to `target_level` ($N$)
/// (`docs/ttrpg/03-character/lifepaths_and_economy.md` Â§1.7.2â€“Â§1.7.3):
///
/// $$\text{SP}(s, N) = \max\!\Big(3,\; \text{round}\big(\text{Base}(N) \times M_{\text{diff}}(s) \times M_{\text{ctrl}}(C_{\text{eff}}) \times M_{\text{apt}}(A) \times M_{\text{train}}(\text{mode}, \text{FOC}, \text{INS})\big)\Big)$$
///
/// 1. **Convex Target Level Scaling**: $\text{Base}(N) = N^2 + N + 4$ (`6 SP` for $N=1$, `10 SP` for $N=2$, `16 SP` for $N=3$, `24 SP` for $N=4$, `34 SP` for $N=5$; cumulative `6 / 16 / 32 / 56 / 90`).
/// 2. **Inherent Skill Difficulty ($1\dots 5$)**:
///    - `Difficulty 1 (Basic)`: `0.80x` (`TAL`) / `1.00x` (`PHY`/`KNO`, e.g., *Swimming & Diving*)
///    - `Difficulty 2 (Standard)`: `1.25x` (e.g., *Pistols & Handguns*, *Ground Vehicle Operation*)
///    - `Difficulty 3 (Complex)`: `1.60x` (e.g., *Calculus*, *Fully Automatic Weapons*)
///    - `Difficulty 4 (Advanced)`: `2.00x` (e.g., *Fixed-Wing Aircraft*, *Precision Marksmanship*)
///    - `Difficulty 5 (Extreme)`: `2.50x` (e.g., *Piloting (Rotary-Wing / Helicopter & VTOL)*, *Trauma Surgery*)
/// 3. **Controlling Characteristic ($C_{\text{eff}}$)**:
///    $$M_{\text{ctrl}} = \text{clamp}\big(1.0 - 0.04 \times (C_{\text{eff}} - 10),\; 0.65,\; 1.40\big)$$
/// 4. **Governing Domain Aptitude ($A \in [-2, +3]$)**:
///    $$M_{\text{apt}} = \begin{cases} 1.0 - 0.15 A & A \ge 0 \\ 1.0 + 0.20 |A| & A < 0 \end{cases}$$
/// 5. **Training Mode (`FormalTraining` via `FOC` + `INS` vs `Experience` via `INS`)**:
///    - `FormalTraining`: $\text{clamp}\big(0.85 \times (1.0 - 0.03(\text{FOC} - 10) - 0.03(\text{INS} - 10)),\; 0.45,\; 1.35\big)$
///    - `Experience`: $\text{clamp}\big(B_{\text{type}} \times (1.0 - 0.02(\text{INS} - 10)),\; 0.65,\; 1.60\big)$, where $B_{\text{type}} = 1.00$ for `TAL`/`PHY` and $1.25$ for `KNO`/`PHY/KNO`.
#[must_use]
pub fn compute_skill_step_sp_cost(
    skill_id: &str,
    target_level: usize,
    training_mode: SkillTrainingMode,
    characteristics: &CharacterCharacteristics,
    aptitudes: &CharacterAptitudes,
) -> SkillStepCostBreakdown {
    let n = target_level.max(1);
    let base_level_sp = n * n + n + 4;

    let Some(spec) = lookup_skill_node(skill_id) else {
        return SkillStepCostBreakdown {
            skill_id: skill_id.to_string(),
            target_level: n,
            training_mode,
            base_level_sp,
            difficulty_rating: 2,
            difficulty_multiplier: 1.25,
            controller_c: 10,
            controller_multiplier: 1.0,
            aptitude_score: 0,
            aptitude_multiplier: 1.0,
            training_mode_multiplier: 1.0,
            final_sp_cost: base_level_sp,
        };
    };

    let difficulty_rating = spec.difficulty.clamp(1, 5);
    let difficulty_multiplier = spec.difficulty_multiplier();

    let controller_c = characteristics.compute_controller(spec.primary_char, spec.secondary_char);
    let controller_multiplier = (1.0 - 0.04 * f64::from(controller_c - 10)).clamp(0.65, 1.40);

    let aptitude_score = aptitudes.get(spec.governing_aptitude());
    let aptitude_multiplier = compute_aptitude_training_time_multiplier(aptitude_score);

    let foc = characteristics.foc.clamp(1, 20);
    let ins = characteristics.ins.clamp(1, 20);
    let training_mode_multiplier = match training_mode {
        SkillTrainingMode::FormalTraining => {
            let study_factor = 1.0 - 0.03 * f64::from(foc - 10) - 0.03 * f64::from(ins - 10);
            (0.85 * study_factor).clamp(0.45, 1.35)
        }
        SkillTrainingMode::Experience => {
            let type_base = match spec.skill_type {
                SkillType::Tal | SkillType::Phy => 1.00,
                SkillType::Kno | SkillType::PhyKno => 1.25,
            };
            let insight_factor = 1.0 - 0.02 * f64::from(ins - 10);
            (type_base * insight_factor).clamp(0.65, 1.60)
        }
    };

    let raw_sp = (base_level_sp as f64)
        * difficulty_multiplier
        * controller_multiplier
        * aptitude_multiplier
        * training_mode_multiplier;
    let final_sp_cost = (raw_sp.round().max(3.0)) as usize;

    SkillStepCostBreakdown {
        skill_id: spec.id.to_string(),
        target_level: n,
        training_mode,
        base_level_sp,
        difficulty_rating,
        difficulty_multiplier,
        controller_c,
        controller_multiplier,
        aptitude_score,
        aptitude_multiplier,
        training_mode_multiplier,
        final_sp_cost,
    }
}
