//! Canonical Lifepath Stage, Track, Gang, Rural Youth & Adult Career Term Specifications
//! (docs/ttrpg/03-character/lifepaths_and_economy.md §1.2–§1.6).
//!
//! Separated from [crate::lifepath_economy] so the static lifepath stage/track tables
//! and the chronological character generator each fit within a single agent read window.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::characteristics::{
    CharacterAptitudes, CharacterCharacteristics, compute_academic_study_controller,
};
use crate::define_coded_enum;
pub use crate::lifepath_specialties::*;
use crate::skills_trees::SkillAccessTier;

define_coded_enum! {
    /// Starting or attained Role Echelon within a Stage 5 Career Term (`EntryRank`, `MidSpecialist`, `SeniorLeadership`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum CareerEchelonTier [count = 3] {
        EntryRank => {
            code: "ENTRY_RANK",
            label: "Entry Rank / Apprentice / Junior",
            aliases: ["ENTRY", "ENLISTED"],
        },
        MidSpecialist => {
            code: "MID_SPECIALIST",
            label: "Mid-Tier Specialist / Junior Officer / Case Officer",
            aliases: ["MID", "SPECIALIST", "OFFICER"],
        },
        SeniorLeadership => {
            code: "SENIOR_LEADERSHIP",
            label: "Senior Leadership / Executive / Command",
            aliases: ["SENIOR", "LEADERSHIP", "EXECUTIVE"],
        },
    }
}

impl CareerEchelonTier {
    /// Additional Formal SP granted per 4-year term for higher role echelons (`0`, `+10`, `+20`).
    #[must_use]
    pub const fn formal_sp_bonus(self) -> usize {
        match self {
            Self::EntryRank => 0,
            Self::MidSpecialist => 10,
            Self::SeniorLeadership => 20,
        }
    }

    /// Bonus Contact Reach tier granted for senior leadership roles (`0`, `0`, `+1`).
    #[must_use]
    pub const fn contact_reach_bonus(self) -> u8 {
        match self {
            Self::EntryRank | Self::MidSpecialist => 0,
            Self::SeniorLeadership => 1,
        }
    }
}

define_coded_enum! {
    /// Tuition or patronage funding path used to enter a Stage 5 Career / Higher Education Term.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum CareerFundingMode [count = 5] {
        NotApplicable => {
            code: "NOT_APPLICABLE",
            label: "Direct Career / Salaried / No Tuition Gate",
        },
        SelfOrFamilyFunded => {
            code: "SELF_FAMILY_FUNDED",
            label: "Self / Family Wealth Funded (No New Debt)",
        },
        GiBillServiceFunded => {
            code: "GI_BILL_FUNDED",
            label: "GI Bill / State Service Tuition Waiver",
        },
        MeritScholarship => {
            code: "MERIT_SCHOLARSHIP",
            label: "Merit Scholarship (High C_study / Honors)",
        },
        DebtFunded => {
            code: "DEBT_FUNDED",
            label: "Student / Institutional Loan (+1 Debt Tier)",
        },
    }
}

/// Static Socio-Economic entry/exit profile for a Stage 5 [`CareerTermTrack`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CareerEconomicProfile {
    /// Minimum Wealth Tier (`1..=10`) to clear tuition without GI Bill, Merit Scholarship, or Debt.
    pub requires_tuition_wealth_min: Option<u8>,
    /// True if track favors Institutional Status (`Corporate`, `Law`, `Med`, `Intel`, `LawEnforcement`).
    pub high_status_institutional: bool,
    /// True if track imposes clearance/background friction when `operational_heat >= 3`.
    pub requires_clean_clearance: bool,
    /// True if track builds Street/Subculture Cred rather than corporate/civic standing.
    pub underworld_or_grassroots: bool,
    /// Target Wealth Tier (`1..=10`) this career pulls the character toward per term.
    pub target_wealth_tier: u8,
    /// Target Institutional Status (`1..=10`) this career pulls the character toward per term.
    pub target_institutional_status: u8,
    /// Street/Subculture Cred gain per successful term (`0..=2`).
    pub street_cred_gain: i8,
    /// Baseline Operational Heat change per term (`0` or `+1`).
    pub heat_gain: i8,
    /// Grounded Contact role generated on completing a term in this track.
    pub contact_role: &'static str,
    /// Base Reach tier (`1..=4`) of that contact.
    pub base_contact_reach: u8,
}

/// Inputs from prior Lifepath stages used to evaluate Stage 5 Career Term entry & starting echelon.
#[derive(Debug, Clone, Copy)]
pub struct CareerEntryContext<'a> {
    pub wealth_tier: u8,
    pub institutional_status: u8,
    pub street_cred: u8,
    pub current_heat: u8,
    pub academic_tree_frozen: bool,
    pub prior_tracks: &'a [CareerTermTrack],
    pub prior_honors_count: usize,
    pub service_grade: Option<MilitaryServiceGrade>,
    pub specialty: Option<CareerSpecialty>,
    pub prior_military_terms: usize,
    pub prior_military_successes: usize,
    pub prior_total_successes: usize,
    pub duration_years: u8,
    pub chars: &'a CharacterCharacteristics,
    pub aptitudes: &'a CharacterAptitudes,
    pub echelon_override: Option<CareerEchelonTier>,
}

/// Socio-economic evaluation of entering a specific Stage 5 Career Term (`Socio-Economic -> Lifepath`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CareerTermEntryEvaluation {
    pub resolved_service_grade: Option<MilitaryServiceGrade>,
    pub resolved_specialty: Option<CareerSpecialty>,
    pub duration_years: u8,
    pub age_start: u32,
    pub age_end: u32,
    pub formal_sp_granted: usize,
    pub experience_sp_granted: usize,
    pub funding_mode: CareerFundingMode,
    pub debt_added: u8,
    /// Net TN_edu modifier (`< 0` patronage/cred edge, `> 0` glass-ceiling or clearance friction).
    pub entry_tn_mod: i32,
    pub resolved_echelon: CareerEchelonTier,
    pub role_title: &'static str,
    pub entry_notes: String,
}

/// Outcome tier of an Educational Advancement Roll (`2d20` with $N = 2$ pairs)
/// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EducationalAdvancementTier {
    /// `0 Successes`: Stagnation / Remedial (`+0` levels in the subject).
    StagnationOrRemedial,
    /// `1 Success`: Standard Advancement (`+1` level in target node, or unlock next tier at $N = 1$).
    StandardAdvancement,
    /// `2+ Successes`: Honors / Accelerated Breakthrough (`+1` level in current node AND early unlock of next tier at $N = 1$, or `+2` levels split).
    HonorsAcceleratedBreakthrough,
}

/// Detailed result of evaluating a Lifepath Educational Advancement Roll
/// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EducationalAdvancementResult {
    pub c_study: i32,
    pub school_quality_modifier_sqm: i32,
    /// Clamped educational target number (`TN_edu = 31 - C_study + SQM`).
    pub tn_edu: i32,
    pub pair_sums: [i32; 2],
    pub successes: usize,
    pub outcome_tier: EducationalAdvancementTier,
    pub skill_levels_gained: usize,
    pub grants_early_tier_unlock: bool,
}

/// Evaluate a Lifepath Educational Advancement Roll (`N = 2` pairs of `2d20` against $\text{TN}_{\text{edu}} = 31 - C_{\text{study}} + \text{SQM}$)
/// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.2).
///
/// Each pair succeeds if `d1 + d2 >= tn_edu` (and is not a double-1 botch; double-20 counts as 2 successes).
#[must_use]
pub fn evaluate_educational_advancement_roll(
    dis: i32,
    c_mental: i32,
    aptitude_domain: i32,
    school_quality_modifier_sqm: i32,
    pair_rolls: [(i32, i32); 2],
) -> EducationalAdvancementResult {
    let c_study = compute_academic_study_controller(dis, c_mental, aptitude_domain);
    let tn_edu = (31 - c_study + school_quality_modifier_sqm).clamp(2, 40);

    let mut successes = 0usize;
    let mut pair_sums = [0i32; 2];

    for (idx, (d1, d2)) in pair_rolls.iter().copied().enumerate() {
        let c1 = d1.clamp(1, 20);
        let c2 = d2.clamp(1, 20);
        let sum = c1 + c2;
        pair_sums[idx] = sum;
        if c1 == 20 && c2 == 20 {
            successes += 2;
        } else if !(c1 == 1 && c2 == 1) && sum >= tn_edu {
            successes += 1;
        }
    }

    let (outcome_tier, skill_levels_gained, grants_early_tier_unlock) = match successes {
        0 => (EducationalAdvancementTier::StagnationOrRemedial, 0, false),
        1 => (EducationalAdvancementTier::StandardAdvancement, 1, false),
        _ => (
            EducationalAdvancementTier::HonorsAcceleratedBreakthrough,
            2,
            true,
        ),
    };

    EducationalAdvancementResult {
        c_study,
        school_quality_modifier_sqm,
        tn_edu,
        pair_sums,
        successes,
        outcome_tier,
        skill_levels_gained,
        grants_early_tier_unlock,
    }
}

pub(crate) fn evaluate_educational_advancement_with_override(
    dis: i32,
    c_mental: i32,
    aptitude_domain: i32,
    school_quality_modifier_sqm: i32,
    pair_rolls: [(i32, i32); 2],
    override_successes: Option<usize>,
) -> EducationalAdvancementResult {
    let mut eval = evaluate_educational_advancement_roll(
        dis,
        c_mental,
        aptitude_domain,
        school_quality_modifier_sqm,
        pair_rolls,
    );
    if let Some(ov) = override_successes {
        eval.successes = ov.min(2);
    }
    eval
}

define_coded_enum! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum Stage4Path [count = 3] {
        Path4AHighSchool => {
            code: "STAY_4A",
            label: "Path 4A: Formal High School (Ages 15–18)",
            aliases: ["PATH_4A", "HIGH_SCHOOL"],
        },
        Path4BStreetGang => {
            code: "DROPOUT_4B",
            label: "Path 4B: Urban Dropout / Street Gang (Ages 15–18)",
            aliases: ["PATH_4B", "STREET_GANG"],
        },
        Path4CRuralAgrarian => {
            code: "RURAL_4C",
            label: "Path 4C: Rural, Agrarian & Developing-Region Youth (Ages 15–18)",
            aliases: ["PATH_4C", "RURAL_AGRARIAN"],
        },
    }
}

define_coded_enum! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum HighSchoolTrack [count = 3] {
        StandardCollegePrep => {
            code: "STANDARD_COLLEGE_PREP",
            label: "Standard / College-Prep High School",
            subtitle: "[Access: Academic] Advances Algebra & Geometry, Trigonometry, General Chemistry, Classical Physics, Foreign Language & Driving.",
            aliases: ["STANDARD"],
        },
        ApHonorsStemMagnet => {
            code: "AP_HONORS_STEM",
            label: "AP / Honors / STEM Magnet Academy",
            subtitle: "[Access: Academic] (Req: Algebra >= 2, ANA >= 11, DIS >= 11; SQM -1 bonus) Unlocks Calculus, Statistics, Programming, Classical Physics & Chemistry at N=2.",
            aliases: ["AP_HONORS_STEM_MAGNET", "STEM"],
        },
        VocationalTechnical => {
            code: "VOCATIONAL_TECHNICAL",
            label: "Vocational / Technical High School",
            subtitle: "[Access: Academic + Vocational/Licensed] Unlocks Automotive Mechanics, Metalworking, Electrical Systems, Tinkering N=2 & Driving.",
            aliases: ["VOCATIONAL"],
        },
    }
}

define_coded_enum! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum StreetGangArchetype [count = 4] {
        ShooterEnforcer => {
            code: "SHOOTER_ENFORCER",
            label: "Shooter / Street Enforcer",
            subtitle: "Grants Streetwise N=2, Pistols N=2, Short Blades N=2, Intimidation N=2, plus Fully Automatic Weapons N=1 (if FOR >= 10).",
            aliases: ["SHOOTER"],
        },
        BoostWheelman => {
            code: "BOOST_WHEELMAN",
            label: "Boost / Wheelman & Tech Thief",
            subtitle: "Grants Streetwise N=2, Driving N=2, Lockpicking & Physical Intrusion N=2, Automotive Mechanics N=1.",
            aliases: ["WHEELMAN"],
        },
        RunnerLookout => {
            code: "RUNNER_LOOKOUT",
            label: "Runner / Lookout & Urban Burglar",
            subtitle: "Grants Streetwise N=2, Stealth N=2, Alertness N=2, Acrobatics/Parkour N=2, Sleight of Hand N=1.",
            aliases: ["RUNNER"],
        },
        BackAlleyCookModder => {
            code: "COOK_MODDER",
            label: "Back-Alley Cook / Street Gunsmith Modder",
            subtitle: "Grants Streetwise N=2, Armourer & Gunsmithing N=2, Pharmacology & Toxicology N=2.",
            aliases: ["BACK_ALLEY_COOK_MODDER"],
        },
    }
}

define_coded_enum! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum RuralYouthArchetype [count = 4] {
        SubsistenceHunterTrapper => {
            code: "SUBSISTENCE_HUNTER_TRAPPER",
            label: "Subsistence Hunter, Trapper & Bush Guide",
            subtitle: "[Access: Vocational/Licensed] Grants Foraging N=2, Hunting & Trapping N=2, Wilderness Survival N=2, Long Guns N=2, Archery N=1, Stealth N=2.",
            aliases: ["HUNTER_TRAPPER", "HUNTER"],
        },
        AgrarianHomesteaderMechanist => {
            code: "AGRARIAN_HOMESTEADER_MECHANIST",
            label: "Agrarian Homesteader & Rural Mechanist",
            subtitle: "[Access: Vocational/Licensed] Grants Agriculture & Agronomy N=2, Animal Handling N=1, Automotive & Small-Engine Mechanics N=2, Carpentry N=1, Driving N=1.",
            aliases: ["AGRARIAN_HOMESTEADER", "AGRARIAN"],
        },
        PastoralHerderOutrider => {
            code: "PASTORAL_HERDER_OUTRIDER",
            label: "Pastoral Herder, Stockman & Outrider",
            subtitle: "[Access: Vocational/Licensed] Grants Animal Handling & Riding N=2, Veterinary Care N=1, Herbalism & Ethnobotany N=1, First Aid N=1, Land Navigation N=1.",
            aliases: ["PASTORAL_HERDER", "PASTORAL"],
        },
        FrontierScoutMilitiaSmuggler => {
            code: "FRONTIER_SCOUT_MILITIA",
            label: "Frontier Scout, Border Smuggler & Village Militia",
            subtitle: "[Access: Vocational/Licensed + Illicit] Grants Long Guns N=2, Camouflage N=2, Stealth N=2, Alertness N=2, Land Navigation N=1.",
            aliases: ["FRONTIER_SCOUT_MILITIA_SMUGGLER", "FRONTIER_SCOUT"],
        },
    }
}

define_coded_enum! {
    /// Canonical Stage 5 Career, Higher Education, Military Service, or Security/Underworld Track
    /// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.6).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum CareerTermTrack [count = 17] {
        // === Higher Education & Professional Schools ===
        #[serde(
            alias = "UNIVERSITY_STEM",
            alias = "UNIVERSITY_UNDERGRADUATE_STEM",
            alias = "UNIV_HUMANITIES",
            alias = "UNIVERSITY_HUMANITIES_LAW_ETHICS"
        )]
        UniversityUndergraduate => {
            code: "UNIVERSITY_UNDERGRADUATE",
            label: "University Undergraduate (B.S. / B.A. — 4 yr)",
            aliases: [
                "UNIVERSITY_STEM",
                "UNIVERSITY_UNDERGRADUATE_STEM",
                "UNIV_HUMANITIES",
                "UNIVERSITY_HUMANITIES_LAW_ETHICS"
            ],
        },
        #[serde(alias = "MASTERS_PHD", alias = "GRAD_SCHOOL")]
        GraduateSchool => {
            code: "GRADUATE_SCHOOL",
            label: "Graduate School — Master's / Ph.D. (2 yr/term)",
            aliases: ["MASTERS_PHD", "GRAD_SCHOOL"],
        },
        #[serde(
            alias = "MEDICAL_SCHOOL",
            alias = "MEDICAL_SCHOOL_AND_RESIDENCY",
            alias = "LAW_SCHOOL"
        )]
        MedicalAndLawProfessional => {
            code: "PROFESSIONAL_MED_LAW",
            label: "Professional School — Medical, Residency, Law & Vet (4 yr)",
            aliases: [
                "MEDICAL_AND_LAW_PROFESSIONAL",
                "MEDICAL_SCHOOL",
                "MEDICAL_SCHOOL_AND_RESIDENCY",
                "LAW_SCHOOL"
            ],
        },

        // === Military Services (6 Branches) ===
        #[serde(
            alias = "ARMY",
            alias = "MILITARY_COMBAT_ARMS",
            alias = "MILITARY_COMBAT_ARMS_SPEC_OPS"
        )]
        MilitaryArmy => {
            code: "MILITARY_ARMY",
            label: "Military Service — Army (2 or 4 yr)",
            aliases: ["ARMY", "MILITARY_COMBAT_ARMS", "MILITARY_COMBAT_ARMS_SPEC_OPS"],
        },
        #[serde(alias = "NAVY")]
        MilitaryNavy => {
            code: "MILITARY_NAVY",
            label: "Military Service — Navy (2 or 4 yr)",
            aliases: ["NAVY"],
        },
        #[serde(alias = "AIR_FORCE", alias = "USAF")]
        MilitaryAirForce => {
            code: "MILITARY_AIR_FORCE",
            label: "Military Service — Air Force (2 or 4 yr)",
            aliases: ["AIR_FORCE", "USAF"],
        },
        #[serde(alias = "MARINES", alias = "USMC")]
        MilitaryMarines => {
            code: "MILITARY_MARINES",
            label: "Military Service — Marines (2 or 4 yr)",
            aliases: ["MARINES", "USMC"],
        },
        #[serde(alias = "COAST_GUARD", alias = "USCG")]
        MilitaryCoastGuard => {
            code: "MILITARY_COAST_GUARD",
            label: "Military Service — Coast Guard (2 or 4 yr)",
            aliases: ["COAST_GUARD", "USCG"],
        },
        #[serde(alias = "SPACE_FORCE", alias = "USSF")]
        MilitarySpaceForce => {
            code: "MILITARY_SPACE_FORCE",
            label: "Military Service — Space Force (4 yr)",
            aliases: ["SPACE_FORCE", "USSF"],
        },

        // === Unified Security, Law Enforcement, Intelligence & PMC ===
        #[serde(
            alias = "LAW_ENFORCEMENT_SWAT",
            alias = "LAW_ENFORCEMENT_SWAT_DETECTIVE",
            alias = "CORPORATE_SECOPS",
            alias = "CORPORATE_SEC_OPS_EXECUTIVE_PROTECTION",
            alias = "INTELLIGENCE_CLANDESTINE",
            alias = "INTELLIGENCE_SERVICE_CLANDESTINE"
        )]
        SecurityEnforcementIntelligence => {
            code: "SECURITY_ENFORCEMENT_INTEL",
            label: "Security, Law Enforcement, Intelligence & PMC",
            aliases: [
                "SECURITY_ENFORCEMENT_INTELLIGENCE",
                "LAW_ENFORCEMENT_SWAT",
                "LAW_ENFORCEMENT_SWAT_DETECTIVE",
                "CORPORATE_SECOPS",
                "CORPORATE_SEC_OPS_EXECUTIVE_PROTECTION",
                "INTELLIGENCE_CLANDESTINE",
                "INTELLIGENCE_SERVICE_CLANDESTINE"
            ],
        },

        // === Corporate, Civic, Cyber, Underworld, Trades & Rural ===
        #[serde(alias = "CORPORATE_MANAGEMENT_FINANCE_POLICY")]
        CorporateManagementFinancePolicy => {
            code: "CORPORATE_POLICY",
            label: "Corporate Management, Quantitative Finance & Policy",
            aliases: ["CORPORATE_MANAGEMENT_FINANCE_POLICY"],
        },
        #[serde(alias = "JOURNALISM_MEDIA_PERFORMING_ARTS")]
        JournalismMediaPerformingArts => {
            code: "JOURNALISM_MEDIA",
            label: "Journalism, Media, PR & Performing Arts",
            aliases: ["JOURNALISM_MEDIA_PERFORMING_ARTS"],
        },
        #[serde(alias = "GRASSROOTS_ACTIVISM_HUMANITARIAN_NGO")]
        GrassrootsActivismHumanitarianNgo => {
            code: "GRASSROOTS_NGO",
            label: "Grassroots Activism, Humanitarian NGO & Contemplative Ministry",
            aliases: ["GRASSROOTS_ACTIVISM_HUMANITARIAN_NGO"],
        },
        #[serde(alias = "CYBERSECURITY_AI_RED_TEAMING")]
        CybersecurityAiRedTeaming => {
            code: "CYBER_RED_TEAM",
            label: "Cybersecurity, AI Red-Teaming & Underground Collective",
            aliases: ["CYBERSECURITY_AI_RED_TEAMING"],
        },
        #[serde(alias = "ORGANIZED_CRIME_CARTEL_SYNDICATE")]
        OrganizedCrimeCartelSyndicate => {
            code: "ORGANIZED_CRIME_SYNDICATE",
            label: "Organized Crime / Cartel / Street Syndicate",
            aliases: ["ORGANIZED_CRIME_CARTEL_SYNDICATE"],
        },
        #[serde(alias = "BLUE_COLLAR_TRADES_MERCHANT_MARINE")]
        BlueCollarTradesMerchantMarine => {
            code: "BLUE_COLLAR_TRADES",
            label: "Blue-Collar Trades / Industrial Tech / Merchant Marine",
            aliases: ["BLUE_COLLAR_TRADES_MERCHANT_MARINE"],
        },
        #[serde(
            alias = "RURAL_AGRARIAN_FRONTIER_RANGER",
            alias = "RURAL_RANGER",
            alias = "AGRARIAN_RANGER"
        )]
        RuralAgrarianFrontierRanger => {
            code: "RURAL_AGRARIAN_RANGER",
            label: "Rural, Agrarian, Wilderness Guide & Frontier Ranger",
            aliases: ["RURAL_AGRARIAN_FRONTIER_RANGER", "RURAL_RANGER", "AGRARIAN_RANGER"],
        },
    }
}

impl CareerTermTrack {
    /// Parses either a current canonical track code or a legacy 14-track code, returning both
    /// the resolved [`CareerTermTrack`] and any implied legacy [`CareerSpecialty`].
    #[must_use]
    pub fn from_legacy_code_with_specialty(code: &str) -> Option<(Self, Option<CareerSpecialty>)> {
        let norm = code.trim().to_ascii_uppercase();
        let legacy_spec = match norm.as_str() {
            "UNIVERSITY_STEM" | "UNIVERSITY_UNDERGRADUATE_STEM" => {
                Some(CareerSpecialty::StemEngineeringHardScience)
            }
            "UNIV_HUMANITIES" | "UNIVERSITY_HUMANITIES_LAW_ETHICS" => {
                Some(CareerSpecialty::HumanitiesPhilosophyArts)
            }
            "MEDICAL_SCHOOL" | "MEDICAL_SCHOOL_AND_RESIDENCY" => {
                Some(CareerSpecialty::MedicalSchoolMd)
            }
            "LAW_SCHOOL" => Some(CareerSpecialty::LawSchoolJdClerkship),
            "MILITARY_COMBAT_ARMS" | "MILITARY_COMBAT_ARMS_SPEC_OPS" => {
                Some(CareerSpecialty::MilCombatArms)
            }
            "LAW_ENFORCEMENT_SWAT" | "LAW_ENFORCEMENT_SWAT_DETECTIVE" => {
                Some(CareerSpecialty::LeSwatFederalTactical)
            }
            "CORPORATE_SECOPS" | "CORPORATE_SEC_OPS_EXECUTIVE_PROTECTION" => {
                Some(CareerSpecialty::CorporateSecOpsExecProtection)
            }
            "INTELLIGENCE_CLANDESTINE" | "INTELLIGENCE_SERVICE_CLANDESTINE" => {
                Some(CareerSpecialty::IntelClandestineOps)
            }
            _ => None,
        };
        Self::from_code_str(&norm).map(|trk| (trk, legacy_spec))
    }

    /// Institutional `[Access]` tags granted upon entering `(self, specialty)`
    /// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.6).
    #[must_use]
    pub fn granted_access_tags_for(
        self,
        spec: Option<CareerSpecialty>,
    ) -> &'static [SkillAccessTier] {
        granted_access_tags_for_track_specialty(self, spec)
    }

    /// Institutional `[Access]` tags granted by this track's default specialty.
    #[must_use]
    pub fn granted_access_tags(self) -> &'static [SkillAccessTier] {
        self.granted_access_tags_for(self.default_specialty())
    }

    /// Maximum skill level advancement per term (`+1` for 2-yr terms, `+2` for 4-yr terms)
    /// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.6).
    #[must_use]
    pub const fn max_level_gain_for_duration(duration_years: u8) -> usize {
        if duration_years <= 2 { 1 } else { 2 }
    }

    /// Maximum skill level advancement (`+1` to `+2`) per 4-year term in a single node.
    #[must_use]
    pub const fn max_level_gain_per_term(self) -> usize {
        2
    }

    /// Governing characteristic and aptitude values (`(c_mental_or_career, apt_career)`) for term advancement rolls
    /// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.6).
    #[must_use]
    pub fn eval_controllers_for(
        self,
        spec: Option<CareerSpecialty>,
        chars: &CharacterCharacteristics,
        aptitudes: &CharacterAptitudes,
    ) -> (i32, i32) {
        use CareerSpecialty::*;
        let resolved = self.resolve_specialty(spec);
        match (self, resolved) {
            (Self::UniversityUndergraduate, Some(PreMedLifeSciences)) => {
                (chars.mem.max(chars.ana), aptitudes.apt_bio)
            }
            (
                Self::UniversityUndergraduate,
                Some(PreLawPoliticalScience | HumanitiesPhilosophyArts),
            ) => (
                chars.mem.max(chars.ins),
                aptitudes.apt_lng.max(aptitudes.apt_soc),
            ),
            (Self::UniversityUndergraduate, Some(AgricultureForestryVetSci)) => (
                chars.ins.max(chars.mem),
                aptitudes.apt_bio.max(aptitudes.apt_mec),
            ),
            (Self::UniversityUndergraduate, Some(EconomicsBusinessPolicy)) => (
                chars.ana.max(chars.elo),
                aptitudes.apt_qnt.max(aptitudes.apt_soc),
            ),
            (Self::UniversityUndergraduate, _) => {
                (chars.ana, aptitudes.apt_qnt.max(aptitudes.apt_cmp))
            }
            (
                Self::GraduateSchool,
                Some(MastersHumanitiesPolicyMba | DoctoralPhdHumanitiesSocial),
            ) => (
                chars.mem.max(chars.ins).max(chars.elo),
                aptitudes.apt_lng.max(aptitudes.apt_soc),
            ),
            (Self::GraduateSchool, _) => (
                chars.ana.max(chars.cre),
                aptitudes
                    .apt_qnt
                    .max(aptitudes.apt_cmp)
                    .max(aptitudes.apt_bio),
            ),
            (Self::MedicalAndLawProfessional, Some(LawSchoolJdClerkship)) => (
                chars.mem.max(chars.elo).max(chars.ana),
                aptitudes.apt_lng.max(aptitudes.apt_soc),
            ),
            (Self::MedicalAndLawProfessional, Some(VeterinarySchoolDvm)) => {
                (chars.mem.max(chars.ins), aptitudes.apt_bio)
            }
            (Self::MedicalAndLawProfessional, _) => (chars.mem.max(chars.ana), aptitudes.apt_bio),
            (t, Some(MilMedicalCorps)) if t.is_military_service() => {
                (chars.mem.max(chars.dex), aptitudes.apt_bio)
            }
            (t, Some(MilJagLegal)) if t.is_military_service() => (
                chars.mem.max(chars.elo).max(chars.ana),
                aptitudes.apt_lng.max(aptitudes.apt_soc),
            ),
            (t, Some(MilHumintCiPsyops)) if t.is_military_service() => (
                chars.ins.max(chars.elo).max(chars.sav),
                aptitudes.apt_soc.max(aptitudes.apt_lng),
            ),
            (
                t,
                Some(
                    MilSigintEwCyber
                    | MilOrbitalOperations
                    | MilNavyNuclearPower
                    | MilAerospaceMaintenanceEng
                    | MilEodDivingCbrn,
                ),
            ) if t.is_military_service() => (
                chars.ana.max(chars.foc),
                aptitudes
                    .apt_cmp
                    .max(aptitudes.apt_qnt)
                    .max(aptitudes.apt_mec),
            ),
            (t, Some(MilMechanicsOrdnance)) if t.is_military_service() => (
                chars.dex.max(chars.ana),
                aptitudes.apt_mec.max(aptitudes.apt_fin),
            ),
            (t, Some(MilLogisticsSupply)) if t.is_military_service() => (
                chars.ana.max(chars.ins).max(chars.elo),
                aptitudes.apt_qnt.max(aptitudes.apt_soc),
            ),
            (t, Some(MilAviation | MilSpacecraftFlight)) if t.is_military_service() => (
                chars.dex.max(chars.kin).max(chars.foc),
                aptitudes.apt_mec.max(aptitudes.apt_kin),
            ),
            (t, Some(MilSpecialOperations)) if t.is_military_service() => (
                chars.for_stat.max(chars.fit).max(chars.dex),
                aptitudes.apt_kin.max(aptitudes.apt_fin),
            ),
            (
                Self::MilitaryArmy
                | Self::MilitaryNavy
                | Self::MilitaryAirForce
                | Self::MilitaryMarines
                | Self::MilitaryCoastGuard
                | Self::MilitarySpaceForce,
                _,
            ) => (
                chars.for_stat.max(chars.dex),
                aptitudes.apt_fin.max(aptitudes.apt_kin),
            ),
            (Self::SecurityEnforcementIntelligence, Some(IntelAnalystSigint)) => (
                chars.ins.max(chars.ana),
                aptitudes.apt_cmp.max(aptitudes.apt_soc),
            ),
            (Self::SecurityEnforcementIntelligence, Some(IntelClandestineOps)) => (
                chars.ins.max(chars.elo).max(chars.sav).max(chars.bea),
                aptitudes.apt_soc.max(aptitudes.apt_cmp),
            ),
            (Self::SecurityEnforcementIntelligence, Some(CorporateSecOpsExecProtection)) => (
                chars.dis.max(chars.sig).max(chars.bea),
                aptitudes.apt_fin.max(aptitudes.apt_soc),
            ),
            (Self::SecurityEnforcementIntelligence, Some(PrivateMilitaryContractor)) => (
                chars.for_stat.max(chars.dex).max(chars.dis),
                aptitudes.apt_fin.max(aptitudes.apt_kin),
            ),
            (Self::SecurityEnforcementIntelligence, _) => (
                chars.ins.max(chars.sig).max(chars.sav),
                aptitudes.apt_soc.max(aptitudes.apt_fin),
            ),
            (Self::CorporateManagementFinancePolicy, _) => (
                chars.ana.max(chars.elo).max(chars.bea),
                aptitudes.apt_qnt.max(aptitudes.apt_soc),
            ),
            (Self::JournalismMediaPerformingArts, _) => (
                chars.cre.max(chars.elo).max(chars.sav),
                aptitudes
                    .apt_lng
                    .max(aptitudes.apt_soc)
                    .max(aptitudes.apt_aud),
            ),
            (Self::GrassrootsActivismHumanitarianNgo, _) => (
                chars.ins.max(chars.elo).max(chars.wrm),
                aptitudes.apt_soc.max(aptitudes.apt_bio),
            ),
            (Self::CybersecurityAiRedTeaming, _) => (
                chars.ana.max(chars.cre),
                aptitudes.apt_cmp.max(aptitudes.apt_qnt),
            ),
            (Self::OrganizedCrimeCartelSyndicate, _) => (
                chars.pre.max(chars.ins).max(chars.sav),
                aptitudes.apt_soc.max(aptitudes.apt_fin),
            ),
            (Self::BlueCollarTradesMerchantMarine, _) => {
                (chars.dex.max(chars.ana), aptitudes.apt_mec)
            }
            (Self::RuralAgrarianFrontierRanger, _) => (
                chars.ins.max(chars.sig.max(chars.fit)),
                aptitudes.apt_bio.max(aptitudes.apt_mec),
            ),
        }
    }

    /// Governing characteristic and aptitude values using this track's default specialty.
    #[must_use]
    pub fn eval_controllers(
        self,
        chars: &CharacterCharacteristics,
        aptitudes: &CharacterAptitudes,
    ) -> (i32, i32) {
        self.eval_controllers_for(self.default_specialty(), chars, aptitudes)
    }

    /// Canonical Socio-Economic Entry & Exit profile for `(self, specialty)`.
    #[must_use]
    pub fn economic_profile_for(self, spec: Option<CareerSpecialty>) -> CareerEconomicProfile {
        economic_profile_for_track_specialty(self, spec)
    }

    /// Canonical Socio-Economic Entry & Exit profile for this track's default specialty.
    #[must_use]
    pub fn economic_profile(self) -> CareerEconomicProfile {
        self.economic_profile_for(self.default_specialty())
    }

    /// Track-, grade-, and specialty-specific role title for a given [`CareerEchelonTier`].
    #[must_use]
    pub fn echelon_role_title_for_grade(
        self,
        grade: Option<MilitaryServiceGrade>,
        spec: Option<CareerSpecialty>,
        echelon: CareerEchelonTier,
    ) -> &'static str {
        echelon_role_title_for_track_grade_specialty(self, grade, spec, echelon)
    }

    /// Track- and specialty-specific role title for a given [`CareerEchelonTier`] (default grade).
    #[must_use]
    pub fn echelon_role_title_for(
        self,
        spec: Option<CareerSpecialty>,
        echelon: CareerEchelonTier,
    ) -> &'static str {
        self.echelon_role_title_for_grade(self.resolve_service_grade(None), spec, echelon)
    }

    /// Track-specific role title for a given [`CareerEchelonTier`] (default specialty).
    #[must_use]
    pub fn echelon_role_title(self, echelon: CareerEchelonTier) -> &'static str {
        self.echelon_role_title_for(self.default_specialty(), echelon)
    }

    /// Evaluates how entering Socio-Economic state (`wealth`, `institutional_status`, `street_cred`, `heat`)
    /// modifies tuition/debt, advancement TN, and starting Role Echelon for this Career Track, Grade & Specialty.
    #[must_use]
    pub fn evaluate_socioeconomic_entry(
        self,
        ctx: &CareerEntryContext<'_>,
    ) -> CareerTermEntryEvaluation {
        let resolved_service_grade = self.resolve_service_grade(ctx.service_grade);
        let resolved_specialty =
            self.resolve_specialty_for_grade(resolved_service_grade, ctx.specialty);
        let duration_years = self
            .term_duration_policy_for_grade(resolved_service_grade, resolved_specialty)
            .clamp_years(Some(ctx.duration_years));
        let mut ep = self.economic_profile_for(resolved_specialty);
        if resolved_service_grade == Some(MilitaryServiceGrade::CommissionedOfficer) {
            ep.target_wealth_tier = (ep.target_wealth_tier + 1).min(10);
            ep.target_institutional_status = (ep.target_institutional_status + 1).min(10);
        }
        let (c_career, apt_career) =
            self.eval_controllers_for(resolved_specialty, ctx.chars, ctx.aptitudes);
        let c_study = compute_academic_study_controller(ctx.chars.dis, c_career, apt_career);

        let has_military = ctx.prior_tracks.iter().any(|t| t.is_military_service());
        let has_degree = ctx.prior_tracks.iter().any(|t| t.is_higher_education());
        let same_track_count = ctx.prior_tracks.iter().filter(|&&t| t == self).count();

        let (funding_mode, debt_added) = match ep.requires_tuition_wealth_min {
            Some(min_w) => {
                if ctx.wealth_tier >= min_w {
                    (CareerFundingMode::SelfOrFamilyFunded, 0)
                } else if has_military {
                    (CareerFundingMode::GiBillServiceFunded, 0)
                } else if c_study >= 13 || ctx.prior_honors_count >= 1 {
                    (CareerFundingMode::MeritScholarship, 0)
                } else {
                    (CareerFundingMode::DebtFunded, 1)
                }
            }
            None => (CareerFundingMode::NotApplicable, 0),
        };

        let mut entry_tn_mod = 0i32;
        let mut notes = Vec::new();
        if funding_mode != CareerFundingMode::NotApplicable {
            notes.push(funding_mode.label().to_string());
        }

        if ep.high_status_institutional {
            if ctx.institutional_status >= 7 {
                entry_tn_mod -= 2;
                notes.push("Elite patronage (-2 TN)".to_string());
            } else if ctx.institutional_status <= 3 {
                entry_tn_mod += 2;
                notes.push("Glass-ceiling friction (+2 TN)".to_string());
            }
        }
        if ep.underworld_or_grassroots {
            if ctx.street_cred >= 2 {
                entry_tn_mod -= 2;
                notes.push("Street/community cred (-2 TN)".to_string());
            } else if ctx.institutional_status >= 8 && ctx.street_cred == 0 {
                entry_tn_mod += 2;
                notes.push("Outsider privilege distrust (+2 TN)".to_string());
            }
        }
        if ep.requires_clean_clearance && ctx.current_heat >= 3 {
            entry_tn_mod += 3;
            notes.push(format!(
                "Clearance scrutiny at Heat {} (+3 TN)",
                ctx.current_heat
            ));
        }

        let natural_echelon = match self {
            Self::UniversityUndergraduate => {
                if same_track_count >= 1
                    && (ctx.prior_tracks.len() >= 2 || ctx.institutional_status >= 7)
                {
                    CareerEchelonTier::SeniorLeadership
                } else if has_degree || same_track_count >= 1 {
                    CareerEchelonTier::MidSpecialist
                } else {
                    CareerEchelonTier::EntryRank
                }
            }
            Self::GraduateSchool | Self::MedicalAndLawProfessional => {
                if (same_track_count >= 1
                    || resolved_specialty == Some(CareerSpecialty::MedicalInternshipResidency)
                    || matches!(
                        resolved_specialty,
                        Some(
                            CareerSpecialty::DoctoralPhdStem
                                | CareerSpecialty::DoctoralPhdHumanitiesSocial
                        )
                    ))
                    && (ctx.prior_tracks.len() >= 2 || ctx.institutional_status >= 7)
                {
                    CareerEchelonTier::SeniorLeadership
                } else if has_degree || same_track_count >= 1 {
                    CareerEchelonTier::MidSpecialist
                } else {
                    CareerEchelonTier::EntryRank
                }
            }
            Self::CorporateManagementFinancePolicy => {
                if (has_degree || same_track_count >= 1)
                    && (ctx.institutional_status >= 7
                        || (ctx.chars.elo >= 12 && ctx.chars.bea >= 11))
                {
                    CareerEchelonTier::SeniorLeadership
                } else if has_degree || same_track_count >= 1 || ctx.institutional_status >= 6 {
                    CareerEchelonTier::MidSpecialist
                } else {
                    CareerEchelonTier::EntryRank
                }
            }
            t if t.is_military_service() => {
                if (same_track_count >= 1 || ctx.prior_military_terms >= 1)
                    && (resolved_service_grade == Some(MilitaryServiceGrade::CommissionedOfficer)
                        || has_degree
                        || ctx.institutional_status >= 7
                        || ctx.chars.pre >= 12
                        || resolved_specialty == Some(CareerSpecialty::MilSpecialOperations))
                {
                    CareerEchelonTier::SeniorLeadership
                } else if resolved_service_grade == Some(MilitaryServiceGrade::CommissionedOfficer)
                    || has_degree
                    || same_track_count >= 1
                    || ctx.prior_military_terms >= 1
                    || resolved_specialty == Some(CareerSpecialty::MilSpecialOperations)
                {
                    CareerEchelonTier::MidSpecialist
                } else {
                    CareerEchelonTier::EntryRank
                }
            }
            Self::SecurityEnforcementIntelligence => {
                if same_track_count >= 1
                    && (ctx.institutional_status >= 7 || ctx.chars.sav >= 12 || ctx.chars.bea >= 12)
                {
                    CareerEchelonTier::SeniorLeadership
                } else if has_degree
                    || same_track_count >= 1
                    || has_military
                    || ctx.institutional_status >= 6
                {
                    CareerEchelonTier::MidSpecialist
                } else {
                    CareerEchelonTier::EntryRank
                }
            }
            Self::OrganizedCrimeCartelSyndicate => {
                if (same_track_count >= 1 && ctx.street_cred >= 3)
                    || (ctx.wealth_tier >= 7 && ctx.chars.sav >= 11)
                {
                    CareerEchelonTier::SeniorLeadership
                } else if same_track_count >= 1
                    || ctx.street_cred >= 2
                    || (ctx.wealth_tier >= 6 && !ctx.academic_tree_frozen)
                {
                    CareerEchelonTier::MidSpecialist
                } else {
                    CareerEchelonTier::EntryRank
                }
            }
            _ => {
                if same_track_count >= 1
                    && (ctx.street_cred >= 3
                        || ctx.institutional_status >= 7
                        || ctx.chars.elo.max(ctx.chars.wrm) >= 13)
                {
                    CareerEchelonTier::SeniorLeadership
                } else if same_track_count >= 1
                    || has_degree
                    || ctx.street_cred >= 2
                    || ctx.institutional_status >= 6
                {
                    CareerEchelonTier::MidSpecialist
                } else {
                    CareerEchelonTier::EntryRank
                }
            }
        };
        let resolved_echelon = ctx.echelon_override.unwrap_or(natural_echelon);
        let role_title = self.echelon_role_title_for_grade(
            resolved_service_grade,
            resolved_specialty,
            resolved_echelon,
        );
        if notes.is_empty() {
            notes.push("Standard entry".to_string());
        }

        CareerTermEntryEvaluation {
            resolved_service_grade,
            resolved_specialty,
            duration_years,
            age_start: 0,
            age_end: 0,
            formal_sp_granted: 0,
            experience_sp_granted: 0,
            funding_mode,
            debt_added,
            entry_tn_mod,
            resolved_echelon,
            role_title,
            entry_notes: notes.join(" · "),
        }
    }

    /// Summary of entry prerequisites for `(self, specialty)` (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.6).
    #[must_use]
    pub fn entry_prereq_summary_for(self, spec: Option<CareerSpecialty>) -> &'static str {
        use CareerSpecialty::*;
        let resolved = self.resolve_specialty(spec);
        match (self, resolved) {
            (Self::UniversityUndergraduate, Some(StemEngineeringHardScience)) => {
                "High School Diploma (or GED), Trigonometry >= 2, ANA >= 11, DIS >= 10"
            }
            (Self::UniversityUndergraduate, Some(PreMedLifeSciences)) => {
                "High School Diploma (or GED), Biology >= 1, Reading >= 2, MEM >= 11, ANA >= 10, DIS >= 11"
            }
            (Self::UniversityUndergraduate, Some(AgricultureForestryVetSci)) => {
                "High School Diploma (or GED), Biology >= 1, INS >= 9, DIS >= 9"
            }
            (Self::UniversityUndergraduate, Some(EconomicsBusinessPolicy)) => {
                "High School Diploma (or GED), Algebra >= 2, ANA >= 10, ELO >= 10"
            }
            (Self::UniversityUndergraduate, _) => {
                "High School Diploma (or GED), Reading >= 2, Writing >= 2, MEM >= 10, INS >= 10"
            }
            (Self::GraduateSchool, _) => {
                "Academic Unfrozen + Prior University Degree (or ANA/MEM >= 12), DIS >= 11"
            }
            (Self::MedicalAndLawProfessional, Some(MedicalSchoolMd)) => {
                "Academic Unfrozen, Biology >= 2, Chemistry >= 1, MEM >= 12, ANA >= 11, DIS >= 12"
            }
            (Self::MedicalAndLawProfessional, Some(MedicalInternshipResidency)) => {
                "Medical School / Prior Degree (or Anatomy >= 2), MEM >= 12, DIS >= 12"
            }
            (Self::MedicalAndLawProfessional, Some(LawSchoolJdClerkship)) => {
                "Academic Unfrozen, Reading >= 3, Writing >= 2, MEM >= 11, ELO >= 10, DIS >= 11"
            }
            (Self::MedicalAndLawProfessional, Some(VeterinarySchoolDvm)) => {
                "Academic Unfrozen, Biology >= 2, Chemistry >= 1, INS >= 10, DIS >= 11"
            }
            (t, Some(MilSpecialOperations)) if t.is_military_service() => {
                "FOR >= 11, FIT >= 12, HLT >= 11, DIS >= 12, FOC >= 11 + >= 1 Prior Military Term with >= 2 Successes (Officer: 4-yr Degree)"
            }
            (t, Some(MilAviation | MilSpacecraftFlight)) if t.is_military_service() => {
                "Pilot (Officer/Army 153A WO): DEX >= 11, FOC >= 11, SIG >= 10, Trig >= 1 (Officer: 4-yr Degree) · Enlisted Crew/Maint: DEX >= 10, ANA >= 9"
            }
            (t, Some(MilMedicalCorps)) if t.is_military_service() => {
                "Enlisted Medic/Corpsman (68W/HM/4N0/HS): INS >= 10, DIS >= 10, HLT >= 10 · Officer Medical Corps: 4-yr Degree + M.D."
            }
            (t, Some(MilJagLegal)) if t.is_military_service() => {
                "Enlisted Paralegal: Academic Unfrozen, Reading >= 2, DIS >= 10 · Officer JAG: 4-yr Degree + Law School (J.D.)"
            }
            (t, Some(MilHumintCiPsyops)) if t.is_military_service() => {
                "INS >= 11, DIS >= 10, ELO >= 10, HLT >= 10 (Officer: 4-yr Degree)"
            }
            (t, Some(MilMechanicsOrdnance)) if t.is_military_service() => {
                "DEX >= 10, ANA >= 9, HLT >= 10 (Officer: 4-yr Degree; Warrant: Prior Military)"
            }
            (
                t,
                Some(
                    MilSigintEwCyber
                    | MilNavySubmarine
                    | MilNavyNuclearPower
                    | MilAerospaceMaintenanceEng
                    | MilEodDivingCbrn
                    | MilOrbitalOperations,
                ),
            ) if t.is_military_service() => {
                "ANA >= 11, DIS >= 11, FOC >= 10, HLT >= 10 (Officer: 4-yr Degree)"
            }
            (t, _) if t.is_military_service() => {
                "Enlisted: FOR >= 9, FIT >= 10, HLT >= 10 · Warrant: Prior Military · Officer: 4-yr Degree, DIS >= 11, PRE >= 10"
            }
            (Self::SecurityEnforcementIntelligence, Some(LeSwatFederalTactical)) => {
                "4-yr Bachelor's Degree (FBI / Federal / DAISE), Academic Unfrozen, FOR >= 10, FIT >= 10, DIS >= 11, SIG >= 11"
            }
            (Self::SecurityEnforcementIntelligence, Some(IntelAnalystSigint)) => {
                "4-yr Bachelor's Degree (CIA / NSA / DIA), Academic Unfrozen, ANA >= 11, INS >= 11, DIS >= 11"
            }
            (Self::SecurityEnforcementIntelligence, Some(IntelClandestineOps)) => {
                "4-yr Bachelor's Degree (CIA DO), Academic Unfrozen, INS >= 11, DIS >= 11, ELO >= 10"
            }
            (Self::SecurityEnforcementIntelligence, Some(CorporateSecOpsExecProtection)) => {
                "Military/Police Vet or Academy (FOR >= 10, DIS >= 11, SIG >= 11)"
            }
            (Self::SecurityEnforcementIntelligence, Some(PrivateMilitaryContractor)) => {
                "FOR >= 10, FIT >= 10, HLT >= 10, DIS >= 10"
            }
            (Self::SecurityEnforcementIntelligence, _) => "DIS >= 10, SIG >= 10, INS >= 10",
            (Self::CorporateManagementFinancePolicy, _) => {
                "High School Diploma (or University), Algebra >= 2, ANA >= 11, ELO >= 10"
            }
            (Self::JournalismMediaPerformingArts, _) => {
                "Writing >= 2 (or Artistic Portfolio), CRE >= 10 or ELO >= 10"
            }
            (Self::GrassrootsActivismHumanitarianNgo, _) => {
                "Any Origin (Empathy >= 1 or Persuasion >= 1, INS >= 10 or CPS >= 12)"
            }
            (Self::CybersecurityAiRedTeaming, _) => {
                "Programming >= 1 or Digital Literacy >= 1, ANA >= 11, CRE >= 10"
            }
            (Self::OrganizedCrimeCartelSyndicate, _) => {
                "Underworld recruitment or Juvenile Gang background (PRE >= 9 or INS >= 9)"
            }
            (Self::BlueCollarTradesMerchantMarine, _) => "Arithmetic >= 2, Manual Dexterity >= 1",
            (Self::RuralAgrarianFrontierRanger, _) => {
                "Foraging & Campcraft >= 2, Agriculture >= 1, or Animal Handling >= 1 (or FIT >= 9 & HLT >= 9)"
            }
            _ => "Standard career entry",
        }
    }

    /// Summary of entry prerequisites using this track's default specialty.
    #[must_use]
    pub fn entry_prereq_summary(self) -> &'static str {
        self.entry_prereq_summary_for(self.default_specialty())
    }

    /// Check whether a character natively meets the entry prerequisites for `(self, grade, specialty)`
    /// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.6).
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn check_entry_qualification_for_grade(
        self,
        grade: Option<MilitaryServiceGrade>,
        spec: Option<CareerSpecialty>,
        chars: &CharacterCharacteristics,
        skills: &BTreeMap<String, usize>,
        academic_tree_frozen: bool,
        prior_military_terms: usize,
        prior_military_successes: usize,
        has_undergrad_degree: bool,
        has_md_degree: bool,
        has_jd_degree: bool,
    ) -> (bool, String) {
        use CareerSpecialty::*;
        use MilitaryServiceGrade::*;
        let resolved_grade = self.resolve_service_grade(grade);
        let resolved = self.resolve_specialty_for_grade(resolved_grade, spec);
        let rank = |id: &str| skills.get(id).copied().unwrap_or(0);

        if self.is_military_service() {
            let grade_val = resolved_grade.unwrap_or(EnlistedNco);
            let trig = rank("trigonometry");
            let reading = rank("reading_comprehension");

            let (grade_ok, grade_note) = match (grade_val, self, resolved) {
                (CommissionedOfficer, _, Some(MilMedicalCorps)) => (
                    !academic_tree_frozen && has_undergrad_degree && has_md_degree,
                    format!(
                        "Officer Medical Corps requires 4-yr Degree ({has_undergrad_degree}) + M.D. ({has_md_degree})"
                    ),
                ),
                (CommissionedOfficer, _, Some(MilJagLegal)) => (
                    !academic_tree_frozen && has_undergrad_degree && has_jd_degree,
                    format!(
                        "Officer JAG Corps requires 4-yr Degree ({has_undergrad_degree}) + J.D. ({has_jd_degree})"
                    ),
                ),
                (CommissionedOfficer, _, _) => (
                    !academic_tree_frozen
                        && has_undergrad_degree
                        && chars.dis >= 11
                        && chars.pre >= 10,
                    format!(
                        "Officer Commission — 4-yr Degree: {has_undergrad_degree}, Academic Unfrozen: {}, DIS {} (>=11), PRE {} (>=10)",
                        !academic_tree_frozen, chars.dis, chars.pre
                    ),
                ),
                (WarrantOfficer, Self::MilitaryArmy, Some(MilAviation)) => (
                    true,
                    "Army 153A Warrant Aviator (Direct Street-to-Seat permitted)".to_string(),
                ),
                (WarrantOfficer, _, _) => (
                    prior_military_terms >= 1 && prior_military_successes >= 1,
                    format!(
                        "Warrant Gate — Prior Mil Terms: {prior_military_terms} (>=1), Prior Succ: {prior_military_successes} (>=1)"
                    ),
                ),
                (EnlistedNco, _, _) => (true, "Enlisted / NCO track".to_string()),
            };

            let (mos_ok, mos_note) = match (grade_val, resolved) {
                (_, Some(MilSpecialOperations)) => {
                    let chars_ok = chars.for_stat >= 11
                        && chars.fit >= 12
                        && chars.hlt >= 11
                        && chars.dis >= 12
                        && chars.foc >= 11;
                    let svc_ok = prior_military_terms >= 1 && prior_military_successes >= 2;
                    (
                        chars_ok && svc_ok,
                        format!(
                            "SOF Gate — FOR {} (>=11), FIT {} (>=12), HLT {} (>=11), DIS {} (>=12), FOC {} (>=11); Prior Mil Terms: {prior_military_terms} (>=1), Mil Succ: {prior_military_successes} (>=2)",
                            chars.for_stat, chars.fit, chars.hlt, chars.dis, chars.foc
                        ),
                    )
                }
                (CommissionedOfficer | WarrantOfficer, Some(MilAviation | MilSpacecraftFlight)) => {
                    let ok = chars.dex >= 11
                        && chars.foc >= 11
                        && chars.sig >= 10
                        && chars.hlt >= 10
                        && trig >= 1;
                    (
                        ok,
                        format!(
                            "Pilot Gate — DEX {} (>=11), FOC {} (>=11), SIG {} (>=10), HLT {} (>=10), Trig N={trig} (>=1)",
                            chars.dex, chars.foc, chars.sig, chars.hlt
                        ),
                    )
                }
                (EnlistedNco, Some(MilAviation | MilMechanicsOrdnance)) => (
                    chars.dex >= 10 && chars.ana >= 9 && chars.hlt >= 10,
                    format!(
                        "DEX {} (>=10), ANA {} (>=9), HLT {} (>=10)",
                        chars.dex, chars.ana, chars.hlt
                    ),
                ),
                (EnlistedNco, Some(MilSpacecraftFlight)) => (
                    chars.dex >= 11 && chars.foc >= 11 && chars.hlt >= 10 && trig >= 1,
                    format!(
                        "DEX {} (>=11), FOC {} (>=11), HLT {} (>=10), Trig N={trig} (>=1)",
                        chars.dex, chars.foc, chars.hlt
                    ),
                ),
                (EnlistedNco, Some(MilMedicalCorps)) => (
                    chars.ins >= 10 && chars.dis >= 10 && chars.hlt >= 10,
                    format!(
                        "Medic/Corpsman — INS {} (>=10), DIS {} (>=10), HLT {} (>=10)",
                        chars.ins, chars.dis, chars.hlt
                    ),
                ),
                (EnlistedNco, Some(MilJagLegal)) => (
                    !academic_tree_frozen && reading >= 2 && chars.dis >= 10,
                    format!(
                        "Paralegal — Academic Unfrozen: {}, Reading N={reading} (>=2), DIS {} (>=10)",
                        !academic_tree_frozen, chars.dis
                    ),
                ),
                (_, Some(MilHumintCiPsyops)) => (
                    chars.ins >= 11 && chars.dis >= 10 && chars.elo >= 10 && chars.hlt >= 10,
                    format!(
                        "INS {} (>=11), DIS {} (>=10), ELO {} (>=10), HLT {} (>=10)",
                        chars.ins, chars.dis, chars.elo, chars.hlt
                    ),
                ),
                (
                    _,
                    Some(
                        MilSigintEwCyber
                        | MilNavySubmarine
                        | MilNavyNuclearPower
                        | MilAerospaceMaintenanceEng
                        | MilEodDivingCbrn
                        | MilOrbitalOperations,
                    ),
                ) => (
                    chars.ana >= 11 && chars.dis >= 11 && chars.foc >= 10 && chars.hlt >= 10,
                    format!(
                        "ANA {} (>=11), DIS {} (>=11), FOC {} (>=10), HLT {} (>=10)",
                        chars.ana, chars.dis, chars.foc, chars.hlt
                    ),
                ),
                _ => (
                    chars.for_stat >= 9 && chars.fit >= 10 && chars.hlt >= 10,
                    format!(
                        "FOR {} (>=9), FIT {} (>=10), HLT {} (>=10)",
                        chars.for_stat, chars.fit, chars.hlt
                    ),
                ),
            };
            return (grade_ok && mos_ok, format!("{grade_note} · {mos_note}"));
        }

        match (self, resolved) {
            (Self::UniversityUndergraduate, Some(StemEngineeringHardScience)) => {
                let trig = rank("trigonometry");
                let ok = !academic_tree_frozen && trig >= 2 && chars.ana >= 11 && chars.dis >= 10;
                (
                    ok,
                    format!(
                        "Academic Unfrozen: {}, Trig N={trig} (req >=2), ANA {} (req >=11), DIS {} (req >=10)",
                        !academic_tree_frozen, chars.ana, chars.dis
                    ),
                )
            }
            (Self::UniversityUndergraduate, Some(PreMedLifeSciences)) => {
                let bio = rank("general_biology_natural_history");
                let reading = rank("reading_comprehension");
                let ok = !academic_tree_frozen
                    && bio >= 1
                    && reading >= 2
                    && chars.mem >= 11
                    && chars.ana >= 10
                    && chars.dis >= 11;
                (
                    ok,
                    format!(
                        "Academic Unfrozen: {}, Bio N={bio} (req >=1), Reading N={reading} (req >=2), MEM {} (req >=11), ANA {} (req >=10), DIS {} (req >=11)",
                        !academic_tree_frozen, chars.mem, chars.ana, chars.dis
                    ),
                )
            }
            (Self::UniversityUndergraduate, Some(AgricultureForestryVetSci)) => {
                let bio = rank("general_biology_natural_history");
                let ok = !academic_tree_frozen && bio >= 1 && chars.ins >= 9 && chars.dis >= 9;
                (
                    ok,
                    format!(
                        "Academic Unfrozen: {}, Bio N={bio} (req >=1), INS {} (req >=9), DIS {} (req >=9)",
                        !academic_tree_frozen, chars.ins, chars.dis
                    ),
                )
            }
            (Self::UniversityUndergraduate, Some(EconomicsBusinessPolicy)) => {
                let alg = rank("elementary_algebra_geometry");
                let ok = !academic_tree_frozen && alg >= 2 && chars.ana >= 10 && chars.elo >= 10;
                (
                    ok,
                    format!(
                        "Academic Unfrozen: {}, Algebra N={alg} (req >=2), ANA {} (req >=10), ELO {} (req >=10)",
                        !academic_tree_frozen, chars.ana, chars.elo
                    ),
                )
            }
            (Self::UniversityUndergraduate, _) => {
                let reading = rank("reading_comprehension");
                let writing = rank("writing_composition");
                let ok = !academic_tree_frozen
                    && reading >= 2
                    && writing >= 2
                    && chars.mem >= 10
                    && chars.ins >= 10;
                (
                    ok,
                    format!(
                        "Academic Unfrozen: {}, Reading N={reading} (req >=2), Writing N={writing} (req >=2), MEM {} (req >=10), INS {} (req >=10)",
                        !academic_tree_frozen, chars.mem, chars.ins
                    ),
                )
            }
            (Self::GraduateSchool, _) => {
                let ok = !academic_tree_frozen
                    && (has_undergrad_degree || chars.ana >= 12 || chars.mem >= 12)
                    && chars.dis >= 11;
                (
                    ok,
                    format!(
                        "Academic Unfrozen: {}, Prior Degree: {has_undergrad_degree} (or ANA/MEM >=12), DIS {} (req >=11)",
                        !academic_tree_frozen, chars.dis
                    ),
                )
            }
            (Self::MedicalAndLawProfessional, Some(MedicalSchoolMd)) => {
                let bio = rank("general_biology_natural_history");
                let chem = rank("general_chemistry");
                let ok = !academic_tree_frozen
                    && bio >= 1
                    && chem >= 1
                    && chars.mem >= 12
                    && chars.ana >= 11
                    && chars.dis >= 12;
                (
                    ok,
                    format!(
                        "Academic Unfrozen: {}, Bio N={bio}, Chem N={chem}, MEM {} (req >=12), ANA {} (req >=11), DIS {} (req >=12)",
                        !academic_tree_frozen, chars.mem, chars.ana, chars.dis
                    ),
                )
            }
            (Self::MedicalAndLawProfessional, Some(MedicalInternshipResidency)) => {
                let anat = rank("anatomy_physiology");
                let ok = !academic_tree_frozen
                    && (has_undergrad_degree || anat >= 2)
                    && chars.mem >= 12
                    && chars.dis >= 12;
                (
                    ok,
                    format!(
                        "Academic Unfrozen: {}, Medical/Pre-Med Degree: {has_undergrad_degree} (or Anatomy N={anat} >=2), MEM {} (req >=12), DIS {} (req >=12)",
                        !academic_tree_frozen, chars.mem, chars.dis
                    ),
                )
            }
            (Self::MedicalAndLawProfessional, Some(LawSchoolJdClerkship)) => {
                let reading = rank("reading_comprehension");
                let writing = rank("writing_composition");
                let ok = !academic_tree_frozen
                    && reading >= 3
                    && writing >= 2
                    && chars.mem >= 11
                    && chars.elo >= 10
                    && chars.dis >= 11;
                (
                    ok,
                    format!(
                        "Academic Unfrozen: {}, Reading N={reading} (req >=3), Writing N={writing} (req >=2), MEM {} (req >=11), ELO {} (req >=10), DIS {} (req >=11)",
                        !academic_tree_frozen, chars.mem, chars.elo, chars.dis
                    ),
                )
            }
            (Self::MedicalAndLawProfessional, Some(VeterinarySchoolDvm)) => {
                let bio = rank("general_biology_natural_history");
                let chem = rank("general_chemistry");
                let ok = !academic_tree_frozen
                    && bio >= 1
                    && chem >= 1
                    && chars.ins >= 10
                    && chars.dis >= 11;
                (
                    ok,
                    format!(
                        "Academic Unfrozen: {}, Bio N={bio}, Chem N={chem}, INS {} (req >=10), DIS {} (req >=11)",
                        !academic_tree_frozen, chars.ins, chars.dis
                    ),
                )
            }
            (Self::SecurityEnforcementIntelligence, Some(LeSwatFederalTactical)) => {
                let ok = !academic_tree_frozen
                    && has_undergrad_degree
                    && chars.for_stat >= 10
                    && chars.fit >= 10
                    && chars.dis >= 11
                    && chars.sig >= 11;
                (
                    ok,
                    format!(
                        "4-yr Bachelor's Degree Req (FBI / Federal / DAISE): {has_undergrad_degree}, Academic Unfrozen: {}, FOR {} (>=10), FIT {} (>=10), DIS {} (>=11), SIG {} (>=11)",
                        !academic_tree_frozen, chars.for_stat, chars.fit, chars.dis, chars.sig
                    ),
                )
            }
            (Self::SecurityEnforcementIntelligence, Some(IntelAnalystSigint)) => {
                let ok = !academic_tree_frozen
                    && has_undergrad_degree
                    && chars.ana >= 11
                    && chars.ins >= 11
                    && chars.dis >= 11;
                (
                    ok,
                    format!(
                        "4-yr Bachelor's Degree Req (CIA / NSA / DIA): {has_undergrad_degree}, Academic Unfrozen: {}, ANA {} (>=11), INS {} (>=11), DIS {} (>=11)",
                        !academic_tree_frozen, chars.ana, chars.ins, chars.dis
                    ),
                )
            }
            (Self::SecurityEnforcementIntelligence, Some(IntelClandestineOps)) => {
                let ok = !academic_tree_frozen
                    && has_undergrad_degree
                    && chars.ins >= 11
                    && chars.dis >= 11
                    && chars.elo >= 10;
                (
                    ok,
                    format!(
                        "4-yr Bachelor's Degree Req (CIA DO): {has_undergrad_degree}, Academic Unfrozen: {}, INS {} (>=11), DIS {} (>=11), ELO {} (>=10)",
                        !academic_tree_frozen, chars.ins, chars.dis, chars.elo
                    ),
                )
            }
            (Self::SecurityEnforcementIntelligence, Some(CorporateSecOpsExecProtection)) => {
                let ok = chars.for_stat >= 10 && chars.dis >= 11 && chars.sig >= 11;
                (
                    ok,
                    format!(
                        "FOR {} (req >=10), DIS {} (req >=11), SIG {} (req >=11)",
                        chars.for_stat, chars.dis, chars.sig
                    ),
                )
            }
            (Self::SecurityEnforcementIntelligence, Some(PrivateMilitaryContractor)) => {
                let ok =
                    chars.for_stat >= 10 && chars.fit >= 10 && chars.hlt >= 10 && chars.dis >= 10;
                (
                    ok,
                    format!(
                        "FOR {} (req >=10), FIT {} (req >=10), HLT {} (req >=10), DIS {} (req >=10)",
                        chars.for_stat, chars.fit, chars.hlt, chars.dis
                    ),
                )
            }
            (Self::SecurityEnforcementIntelligence, _) => {
                let ok = chars.dis >= 10 && chars.sig >= 10 && chars.ins >= 10;
                (
                    ok,
                    format!(
                        "DIS {} (req >=10), SIG {} (req >=10), INS {} (req >=10)",
                        chars.dis, chars.sig, chars.ins
                    ),
                )
            }
            (Self::CorporateManagementFinancePolicy, _) => {
                let alg = rank("elementary_algebra_geometry");
                let ok = !academic_tree_frozen && alg >= 2 && chars.ana >= 11 && chars.elo >= 10;
                (
                    ok,
                    format!(
                        "Academic Unfrozen: {}, Algebra N={alg} (req >=2), ANA {} (req >=11), ELO {} (req >=10)",
                        !academic_tree_frozen, chars.ana, chars.elo
                    ),
                )
            }
            (Self::JournalismMediaPerformingArts, _) => {
                let writing = rank("writing_composition");
                let ok = writing >= 2 && (chars.cre >= 10 || chars.elo >= 10);
                (
                    ok,
                    format!(
                        "Writing N={writing} (req >=2), CRE {} / ELO {} (req >=10)",
                        chars.cre, chars.elo
                    ),
                )
            }
            (Self::GrassrootsActivismHumanitarianNgo, _) => {
                let emp = rank("empathy_social_perception");
                let pers = rank("persuasion_fast_talk");
                let ok = (emp >= 1 || pers >= 1) && (chars.ins >= 10 || chars.cps >= 12);
                (
                    ok,
                    format!(
                        "Empathy N={emp} / Persuasion N={pers} (req >=1), INS {} (req >=10) or CPS {} (req >=12)",
                        chars.ins, chars.cps
                    ),
                )
            }
            (Self::CybersecurityAiRedTeaming, _) => {
                let prog = rank("programming_scripting");
                let lit = rank("digital_ai_literacy");
                let ok = (prog >= 1 || lit >= 1) && chars.ana >= 11 && chars.cre >= 10;
                (
                    ok,
                    format!(
                        "Programming N={prog} / Digital Lit N={lit} (req >=1), ANA {} (req >=11), CRE {} (req >=10)",
                        chars.ana, chars.cre
                    ),
                )
            }
            (Self::OrganizedCrimeCartelSyndicate, _) => {
                let ok = chars.pre >= 9 || chars.ins >= 9 || academic_tree_frozen;
                (
                    ok,
                    format!(
                        "PRE {} / INS {} (or Dropout/Street background)",
                        chars.pre, chars.ins
                    ),
                )
            }
            (Self::BlueCollarTradesMerchantMarine, _) => {
                let arith = rank("arithmetic");
                (arith >= 1, format!("Arithmetic N={arith} (req >=1)"))
            }
            _ => {
                let foraging = rank("foraging_campcraft");
                let ag = rank("agriculture_agronomy_pastoralism");
                let animal = rank("animal_handling_husbandry_riding");
                let ok =
                    foraging >= 2 || ag >= 1 || animal >= 1 || (chars.fit >= 9 && chars.hlt >= 9);
                (
                    ok,
                    format!(
                        "Foraging N={foraging}, Agriculture N={ag}, Animal Handling N={animal}, FIT {}/HLT {}",
                        chars.fit, chars.hlt
                    ),
                )
            }
        }
    }

    /// Check whether a character natively meets the entry prerequisites for `(self, specialty)` (default grade).
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn check_entry_qualification_for(
        self,
        spec: Option<CareerSpecialty>,
        chars: &CharacterCharacteristics,
        skills: &BTreeMap<String, usize>,
        academic_tree_frozen: bool,
        prior_military_terms: usize,
        prior_military_successes: usize,
        has_undergrad_degree: bool,
    ) -> (bool, String) {
        self.check_entry_qualification_for_grade(
            self.resolve_service_grade(None),
            spec,
            chars,
            skills,
            academic_tree_frozen,
            prior_military_terms,
            prior_military_successes,
            has_undergrad_degree,
            false,
            false,
        )
    }

    /// Check whether a character natively meets the entry prerequisites for this Career Track (default specialty).
    #[must_use]
    pub fn check_entry_qualification(
        self,
        chars: &CharacterCharacteristics,
        skills: &BTreeMap<String, usize>,
        academic_tree_frozen: bool,
    ) -> (bool, String) {
        self.check_entry_qualification_for(
            self.default_specialty(),
            chars,
            skills,
            academic_tree_frozen,
            0,
            0,
            false,
        )
    }

    /// Ordered list of canonical curriculum & career skills taught by `(self, grade, specialty)`
    /// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.6).
    #[must_use]
    pub fn recommended_skills_for_grade(
        self,
        grade: Option<MilitaryServiceGrade>,
        spec: Option<CareerSpecialty>,
    ) -> Vec<&'static str> {
        recommended_skills_for_track_grade_specialty(self, grade, spec)
    }

    /// Ordered list of canonical curriculum & career skills taught by `(self, specialty)` (default grade).
    #[must_use]
    pub fn recommended_skills_for(self, spec: Option<CareerSpecialty>) -> Vec<&'static str> {
        self.recommended_skills_for_grade(self.resolve_service_grade(None), spec)
    }

    /// Ordered list of canonical curriculum & career skills taught by this track's default specialty.
    #[must_use]
    pub fn recommended_skills(self) -> Vec<&'static str> {
        self.recommended_skills_for(self.default_specialty())
    }
}
