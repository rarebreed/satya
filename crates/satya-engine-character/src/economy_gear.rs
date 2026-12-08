//! Socioeconomic Origin, Campaign Upkeep (`SQM 1–10`), Black-Market `[Access]` Procurement,
//! Operational `Heat` (`0–10`), Contacts & Favors, Cover Identities, Safehouses, and Post-School
//! Skill Point (`SP`) Ledger & Study Progression
//! (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.1, §1.6–§1.7, §3.1–§3.5;
//! `docs/ttrpg/03-character/characteristics_and_aptitudes.md` §9.1.3).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use satya_engine_core::contested_cascade::{ContestedOutcomeKind, ContestedTieRule};
use satya_engine_core::primitives::{
    ContestedCheck, PlayerCheckInput, TieredSaveEval, TieredSaveInput,
};
use satya_engine_core::{define_coded_enum, impl_static_catalog};

define_coded_enum! {
    /// Socioeconomic Class from Stage 1 (`Ages 0–5`) (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.1).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum SocioeconomicClass [count = 6] {
        /// `2–7`: Destitute / Urban Underclass / War Zone (`SQM +4`, Dropout Risk `2–16`).
        DestituteUnderclassWarZone => {
            code: "DESTITUTE",
            label: "Destitute / Underclass / War Zone",
            aliases: ["DESTITUTE_UNDERCLASS_WAR_ZONE", "DESTITUTE_URBAN_UNDERCLASS"],
        },
        /// `8–14`: Working Poor / Inner-City Lower Class (`SQM +2`, Dropout Risk `2–13`).
        WorkingPoorLowerClass => {
            code: "WORKING_POOR",
            label: "Working Poor / Inner-City Lower Class",
            aliases: ["WORKING_POOR_LOWER_CLASS"],
        },
        /// `15–26`: Working / Lower-Middle Class (`SQM 0`, Dropout Risk `2–9`).
        WorkingMiddleClass => {
            code: "MIDDLE_CLASS",
            label: "Working / Middle Class",
            aliases: ["WORKING_MIDDLE_CLASS", "WORKING_LOWER_MIDDLE_CLASS"],
        },
        /// `27–33`: Professional / Middle Class (`SQM -2`, Dropout Risk `2–6`).
        ProfessionalUpperMiddleClass => {
            code: "UPPER_MIDDLE",
            label: "Professional / Upper-Middle Class",
            aliases: ["PROFESSIONAL_UPPER_MIDDLE_CLASS", "PROFESSIONAL_MIDDLE_CLASS"],
        },
        /// `34–38`: Upper-Middle / Technocratic Class (`SQM -4`, Dropout Risk `2–4`).
        AffluentElitePreparatory => {
            code: "AFFLUENT_PREP",
            label: "Affluent / Elite Preparatory",
            aliases: ["AFFLUENT_ELITE_PREPARATORY", "UPPER_MIDDLE_TECHNOCRATIC_CLASS"],
        },
        /// `39–40`: Wealthy / Corporate or Aristocratic Elite (`SQM -6`, Dropout Risk `2`).
        WealthyCorporateAristocraticElite => {
            code: "WEALTHY_ELITE",
            label: "Wealthy / Corporate or Aristocratic Elite",
            aliases: ["WEALTHY_CORPORATE_ARISTOCRATIC_ELITE"],
        },
    }
}

impl SocioeconomicClass {
    /// Representative `2d20` roll (`2..=40`) that maps to this Socioeconomic Class in [`resolve_socioeconomic_origin`]
    /// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.1).
    #[must_use]
    pub const fn representative_roll_2d20(self) -> i32 {
        match self {
            Self::DestituteUnderclassWarZone => 4,
            Self::WorkingPoorLowerClass => 8,
            Self::WorkingMiddleClass => 18,
            Self::ProfessionalUpperMiddleClass => 30,
            Self::AffluentElitePreparatory => 36,
            Self::WealthyCorporateAristocraticElite => 40,
        }
    }

    /// Default campaign Wealth / `SQM` tier (`1–10`) associated with this socioeconomic origin
    /// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.1, §3.1).
    #[must_use]
    pub const fn default_campaign_sqm(self) -> u8 {
        match self {
            Self::DestituteUnderclassWarZone => 2,
            Self::WorkingPoorLowerClass => 3,
            Self::WorkingMiddleClass => 5,
            Self::ProfessionalUpperMiddleClass => 6,
            Self::AffluentElitePreparatory => 8,
            Self::WealthyCorporateAristocraticElite => 9,
        }
    }

    /// Default starting Institutional Status (`1–10`) associated with this birth origin.
    #[must_use]
    pub const fn default_institutional_status(self) -> u8 {
        match self {
            Self::DestituteUnderclassWarZone => 2,
            Self::WorkingPoorLowerClass => 3,
            Self::WorkingMiddleClass => 4,
            Self::ProfessionalUpperMiddleClass => 6,
            Self::AffluentElitePreparatory => 7,
            Self::WealthyCorporateAristocraticElite => 9,
        }
    }

    /// Default starting Street & Subculture Cred (`0–5`) associated with this birth origin.
    #[must_use]
    pub const fn default_street_cred(self) -> u8 {
        match self {
            Self::DestituteUnderclassWarZone => 2,
            Self::WorkingPoorLowerClass => 1,
            Self::WorkingMiddleClass
            | Self::ProfessionalUpperMiddleClass
            | Self::AffluentElitePreparatory
            | Self::WealthyCorporateAristocraticElite => 0,
        }
    }

    /// Grounded childhood/family contact `(role_title, reach_tier, trust_level)` from birth origin.
    #[must_use]
    pub const fn origin_contact(self) -> (&'static str, u8, u8) {
        match self {
            Self::DestituteUnderclassWarZone => ("Mutual-Aid Clinic / Shelter Organizer", 1, 3),
            Self::WorkingPoorLowerClass => ("Neighborhood Union / Shop Steward", 1, 3),
            Self::WorkingMiddleClass => ("Municipal Clerk / Community Teacher", 2, 3),
            Self::ProfessionalUpperMiddleClass => ("Regional Professional / Alumni Peer", 2, 3),
            Self::AffluentElitePreparatory => ("Corporate Counsel / Prep Patron", 3, 3),
            Self::WealthyCorporateAristocraticElite => ("Executive Board / Family Fixer", 4, 3),
        }
    }
}

define_coded_enum! {
    /// Debt / Financial Leverage Tier (`0..=3`) tracked in a character's Socio-Economic Profile
    /// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §3.1).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum DebtTier [count = 4] {
        #[default]
        None => {
            code: "DEBT_FREE",
            label: "Debt-Free (0)",
            aliases: ["NONE", "0"],
        },
        Manageable => {
            code: "MANAGEABLE_DEBT",
            label: "Manageable Debt (1)",
            aliases: ["MANAGEABLE", "1"],
        },
        Heavy => {
            code: "HEAVY_DEBT",
            label: "Heavy / Indebted (2)",
            aliases: ["HEAVY", "2"],
        },
        Predatory => {
            code: "PREDATORY_DEBT",
            label: "Predatory / Syndicate Debt (3)",
            aliases: ["PREDATORY", "3"],
        },
    }
}

impl DebtTier {
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Manageable => 1,
            Self::Heavy => 2,
            Self::Predatory => 3,
        }
    }

    #[must_use]
    pub const fn from_u8(raw: u8) -> Self {
        match raw {
            0 => Self::None,
            1 => Self::Manageable,
            2 => Self::Heavy,
            _ => Self::Predatory,
        }
    }

    /// Discretionary Wealth Tier drag (`0` for None/Manageable, `1` for Heavy/Predatory).
    #[must_use]
    pub const fn wealth_drag(self) -> u8 {
        match self {
            Self::None | Self::Manageable => 0,
            Self::Heavy | Self::Predatory => 1,
        }
    }

    /// External check penalty ($\Delta_{\text{ext}}$) on formal credit, leasing, or background checks.
    #[must_use]
    pub const fn credit_check_delta_ext(self) -> i32 {
        match self {
            Self::None | Self::Manageable => 0,
            Self::Heavy | Self::Predatory => 2,
        }
    }

    /// Percentage of monthly liquid baseline consumed by debt service (`0%`, `15%`, `30%`, `45%`).
    #[must_use]
    pub const fn monthly_service_pct(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Manageable => 15,
            Self::Heavy => 30,
            Self::Predatory => 45,
        }
    }

    /// Adjusts the current debt tier by `delta` steps, clamped within `0..=3`.
    #[must_use]
    pub const fn add_steps(self, delta: i8) -> Self {
        let next = self.as_u8() as i16 + delta as i16;
        let clamped = if next < 0 {
            0
        } else if next > 3 {
            3
        } else {
            next as u8
        };
        Self::from_u8(clamped)
    }
}

/// Institutional Status specification (`1..=10`) governing civic/corporate deference & clearance
/// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §3.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InstitutionalStatusSpec {
    pub tier: u8,
    pub bracket_name: &'static str,
    pub clearance_summary: &'static str,
}

/// Look up the canonical Institutional Status (`1..=10`) specification.
#[must_use]
pub const fn lookup_institutional_status(tier: u8) -> InstitutionalStatusSpec {
    let clamped = if tier == 0 {
        1
    } else if tier > 10 {
        10
    } else {
        tier
    };
    match clamped {
        ..=2 => InstitutionalStatusSpec {
            tier: clamped,
            bracket_name: "Marginalized / Undocumented / Record-Flagged",
            clearance_summary: "Dismissed by bureaucracy; high scrutiny at corporate or municipal checkpoints.",
        },
        3..=4 => InstitutionalStatusSpec {
            tier: clamped,
            bracket_name: "Blue-Collar / Routine Civilian",
            clearance_summary: "Standard citizen standing; waits in regular queues without institutional weight.",
        },
        5..=6 => InstitutionalStatusSpec {
            tier: clamped,
            bracket_name: "Credentialed Professional / Mid-Rank Officer",
            clearance_summary: "Respected credentials, clean KYC, routine corporate/civic access.",
        },
        7..=8 => InstitutionalStatusSpec {
            tier: clamped,
            bracket_name: "Executive / Senior Counsel / Field-Grade Clearance",
            clearance_summary: "Boardroom, federal tribunal, and restricted-enclave deference.",
        },
        9.. => InstitutionalStatusSpec {
            tier: clamped,
            bracket_name: "Sovereign / C-Suite / Top-Secret Directorate",
            clearance_summary: "Diplomatic/corporate immunity channels and sovereign oversight weight.",
        },
    }
}

/// Street & Subculture Cred specification (`0..=5`) governing underground, union, and neighborhood trust
/// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §3.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StreetCredSpec {
    pub cred: u8,
    pub bracket_name: &'static str,
    pub summary: &'static str,
}

/// Look up the canonical Street & Subculture Cred (`0..=5`) specification.
#[must_use]
pub const fn lookup_street_cred(cred: u8) -> StreetCredSpec {
    let clamped = if cred > 5 { 5 } else { cred };
    match clamped {
        0 => StreetCredSpec {
            cred: 0,
            bracket_name: "Outsider / Unknown",
            summary: "No street or grassroots reputation; treated as a stranger or suit.",
        },
        1 => StreetCredSpec {
            cred: 1,
            bracket_name: "Recognized Local",
            summary: "Known face in a neighborhood, union hall, or precinct corner.",
        },
        2 => StreetCredSpec {
            cred: 2,
            bracket_name: "Vetted Operator / Trusted Organizer",
            summary: "Vouched for by fixers, clinic networks, or squad alumni.",
        },
        3 => StreetCredSpec {
            cred: 3,
            bracket_name: "Respected Shot-Caller / Cell Anchor",
            summary: "Name opens back-alley doors, safe harbors, and black-market introductions.",
        },
        4 => StreetCredSpec {
            cred: 4,
            bracket_name: "Regional Legend / Movement Pillar",
            summary: "Cross-district reputation across syndicates, unions, or underground cells.",
        },
        _ => StreetCredSpec {
            cred: 5,
            bracket_name: "Mythic / Untouchable Street Icon",
            summary: "Commanding underground credibility; hostile enforcers pause before moving.",
        },
    }
}

/// Concrete contact earned chronologically during Lifepath stages (Origin, Hobbies, Career Terms, Life Events).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EarnedLifepathContact {
    pub role_title: String,
    pub source_stage: String,
    pub reach_tier: u8,
    pub trust_level: u8,
}

/// Complete Dual-Standing Socio-Economic Profile generated by Lifepath creation
/// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1, §3.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SocioeconomicProfile {
    pub origin_class: SocioeconomicClass,
    /// Liquid Wealth / Lifestyle Tier (`1..=10`).
    pub wealth_tier: u8,
    /// Institutional Status (`1..=10`).
    pub institutional_status: u8,
    /// Street & Subculture Cred (`0..=5`).
    pub street_cred: u8,
    pub debt_tier: DebtTier,
    /// Discretionary Wealth Tier after Debt drag (`max(1, wealth_tier - debt_tier.wealth_drag())`).
    pub effective_wealth_tier: u8,
    pub earned_contacts: Vec<EarnedLifepathContact>,
}

impl Default for SocioeconomicProfile {
    fn default() -> Self {
        Self {
            origin_class: SocioeconomicClass::WorkingMiddleClass,
            wealth_tier: 5,
            institutional_status: 5,
            street_cred: 0,
            debt_tier: DebtTier::None,
            effective_wealth_tier: 5,
            earned_contacts: Vec::new(),
        }
    }
}

/// Complete Stage 1 Socioeconomic Origin specification (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SocioeconomicOriginSpec {
    pub class: SocioeconomicClass,
    pub label: &'static str,
    pub school_quality_modifier_sqm: i32,
    /// Eligible early-environment universal talent bonus choices (`+1` rank at Stage 1).
    pub early_environment_bonus_talents: &'static [&'static str],
    pub adolescent_dropout_risk_max_2d20: i32,
}

/// Resolve Stage 1 Socioeconomic Origin from a `2d20` roll (`2..=40`)
/// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.1).
#[must_use]
pub const fn resolve_socioeconomic_origin(roll_2d20: i32) -> SocioeconomicOriginSpec {
    match roll_2d20 {
        ..=7 => SocioeconomicOriginSpec {
            class: SocioeconomicClass::DestituteUnderclassWarZone,
            label: "Destitute / Underclass / War Zone",
            school_quality_modifier_sqm: 4,
            early_environment_bonus_talents: &[
                "alertness_situational_awareness",
                "stealth_sneaking_hiding",
                "brawling_unarmed_striking",
                "foraging_campcraft",
            ],
            adolescent_dropout_risk_max_2d20: 16,
        },
        8..=14 => SocioeconomicOriginSpec {
            class: SocioeconomicClass::WorkingPoorLowerClass,
            label: "Working Poor / Inner-City Lower Class",
            school_quality_modifier_sqm: 2,
            early_environment_bonus_talents: &[
                "alertness_situational_awareness",
                "intimidation_coercion",
                "deception_bluff",
                "manual_dexterity_tinkering",
            ],
            adolescent_dropout_risk_max_2d20: 13,
        },
        15..=26 => SocioeconomicOriginSpec {
            class: SocioeconomicClass::WorkingMiddleClass,
            label: "Working / Middle Class",
            school_quality_modifier_sqm: 0,
            early_environment_bonus_talents: &[
                "counting_basic_numeracy",
                "manual_dexterity_tinkering",
                "running_sprinting",
                "empathy_social_perception",
            ],
            adolescent_dropout_risk_max_2d20: 9,
        },
        27..=33 => SocioeconomicOriginSpec {
            class: SocioeconomicClass::ProfessionalUpperMiddleClass,
            label: "Professional / Upper-Middle Class",
            school_quality_modifier_sqm: -2,
            early_environment_bonus_talents: &[
                "counting_basic_numeracy",
                "persuasion_fast_talk",
                "sketching_doodling",
                "singing_vocal_rhythm",
            ],
            adolescent_dropout_risk_max_2d20: 6,
        },
        34..=38 => SocioeconomicOriginSpec {
            class: SocioeconomicClass::AffluentElitePreparatory,
            label: "Affluent / Elite Preparatory",
            school_quality_modifier_sqm: -4,
            early_environment_bonus_talents: &[
                "counting_basic_numeracy",
                "persuasion_fast_talk",
                "empathy_social_perception",
            ],
            adolescent_dropout_risk_max_2d20: 4,
        },
        39.. => SocioeconomicOriginSpec {
            class: SocioeconomicClass::WealthyCorporateAristocraticElite,
            label: "Wealthy / Corporate or Aristocratic Elite",
            school_quality_modifier_sqm: -6,
            early_environment_bonus_talents: &[
                "counting_basic_numeracy",
                "persuasion_fast_talk",
                "foreign_language_specific",
            ],
            adolescent_dropout_risk_max_2d20: 2,
        },
    }
}

/// Campaign Socioeconomic Status & Upkeep Tier (`SQM 1–10`)
/// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §3.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CampaignSqmSpec {
    /// Clamped campaign socioeconomic tier (`1..=10`).
    pub sqm_tier: u8,
    pub tier_name: &'static str,
    pub monthly_liquid_baseline_usd: u32,
    /// Daily internal fatigue penalty (`\Delta_int`) from unhoused exposure.
    pub unhoused_fatigue_delta_int: i32,
    pub school_quality_modifier: i32,
}

/// Look up the canonical Campaign `SQM 1–10` Upkeep & Lifestyle specification
/// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §3.1).
#[must_use]
pub const fn lookup_campaign_sqm(sqm_tier: u8) -> CampaignSqmSpec {
    match sqm_tier {
        ..=2 => CampaignSqmSpec {
            sqm_tier: if sqm_tier == 0 { 1 } else { sqm_tier },
            tier_name: "Destitute / Unhoused / Off-Grid Squat",
            monthly_liquid_baseline_usd: 400,
            unhoused_fatigue_delta_int: 1,
            school_quality_modifier: 4,
        },
        3..=4 => CampaignSqmSpec {
            sqm_tier,
            tier_name: "Working Class / Hustler",
            monthly_liquid_baseline_usd: 3_000,
            unhoused_fatigue_delta_int: 0,
            school_quality_modifier: 2,
        },
        5..=6 => CampaignSqmSpec {
            sqm_tier,
            tier_name: "Middle Class / Salaried Professional",
            monthly_liquid_baseline_usd: 9_000,
            unhoused_fatigue_delta_int: 0,
            school_quality_modifier: 0,
        },
        7..=8 => CampaignSqmSpec {
            sqm_tier,
            tier_name: "Affluent / Corporate Executive / Syndicate Boss",
            monthly_liquid_baseline_usd: 50_000,
            unhoused_fatigue_delta_int: 0,
            school_quality_modifier: -2,
        },
        9.. => CampaignSqmSpec {
            sqm_tier: if sqm_tier > 10 { 10 } else { sqm_tier },
            tier_name: "Ultra-High Net Worth / Sovereign Oligarch",
            monthly_liquid_baseline_usd: 500_000,
            unhoused_fatigue_delta_int: 0,
            school_quality_modifier: -4,
        },
    }
}

pub use satya_engine_core::primitives::BlackMarketRestrictionClass;

define_coded_enum! {
    /// Operational `Heat` & Law Enforcement Response Tier (`0–10`)
    /// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §3.2).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum OperationalHeatTier [count = 5] {
        /// `Heat 0`: Clean — no active warrants or heightened scrutiny.
        Heat0Clean => {
            code: "HEAT_0_CLEAN",
            label: "Heat 0: Clean",
            aliases: ["CLEAN"],
        },
        /// `Heat 1–2`: Local Beat Inquiry — routine patrol questions, minor surveillance.
        Heat1To2LocalBeatInquiry => {
            code: "HEAT_1_2_INQUIRY",
            label: "Heat 1–2: Local Beat Inquiry",
            aliases: ["HEAT_1_TO_2_LOCAL_BEAT_INQUIRY"],
        },
        /// `Heat 3–5`: Active Warrant / APB — `+4` $\Delta_{\text{ext}}$ to all legal/public social & travel checks.
        Heat3To5ActiveWarrantApb => {
            code: "HEAT_3_5_WARRANT",
            label: "Heat 3–5: Active Warrant / APB",
            aliases: ["HEAT_3_TO_5_ACTIVE_WARRANT_APB"],
        },
        /// `Heat 6–8`: Tactical Task Force / Strike Team — SWAT/military raids; legal `SQM` bank accounts frozen!
        Heat6To8TacticalTaskForce => {
            code: "HEAT_6_8_TASK_FORCE",
            label: "Heat 6–8: Tactical Task Force / Strike Team",
            aliases: ["HEAT_6_TO_8_TACTICAL_TASK_FORCE"],
        },
        /// `Heat 9–10`: Burned / National Manhunt — shoot-on-sight directives; total underground existence required.
        Heat9To10BurnedNationalManhunt => {
            code: "HEAT_9_10_BURNED",
            label: "Heat 9–10: Burned / National Manhunt",
            aliases: ["HEAT_9_TO_10_BURNED_NATIONAL_MANHUNT"],
        },
    }
}

/// Mechanical effects of a character's current Operational `Heat` (`0–10`)
/// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §3.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OperationalHeatStatus {
    /// Clamped operational heat score (`0..=10`).
    pub heat_score: u8,
    pub tier: OperationalHeatTier,
    /// External difficulty modifier (`\Delta_ext`) applied to legal/public social and travel checks.
    pub public_check_delta_ext: i32,
    pub legal_bank_accounts_frozen: bool,
    pub description: &'static str,
}

/// Evaluate the mechanical effects of Operational `Heat` (`0..=10`)
/// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §3.2).
#[must_use]
pub const fn evaluate_operational_heat(heat_score: u8) -> OperationalHeatStatus {
    let clamped = if heat_score > 10 { 10 } else { heat_score };
    match clamped {
        0 => OperationalHeatStatus {
            heat_score: 0,
            tier: OperationalHeatTier::Heat0Clean,
            public_check_delta_ext: 0,
            legal_bank_accounts_frozen: false,
            description: "Clean: No active warrants or heightened scrutiny.",
        },
        1..=2 => OperationalHeatStatus {
            heat_score: clamped,
            tier: OperationalHeatTier::Heat1To2LocalBeatInquiry,
            public_check_delta_ext: 1,
            legal_bank_accounts_frozen: false,
            description: "Local Beat Inquiry: Routine patrol questions and minor surveillance.",
        },
        3..=5 => OperationalHeatStatus {
            heat_score: clamped,
            tier: OperationalHeatTier::Heat3To5ActiveWarrantApb,
            public_check_delta_ext: 4,
            legal_bank_accounts_frozen: false,
            description: "Active Warrant / APB: Facial recognition alerts; +4 Delta_ext to legal/public social and travel checks.",
        },
        6..=8 => OperationalHeatStatus {
            heat_score: clamped,
            tier: OperationalHeatTier::Heat6To8TacticalTaskForce,
            public_check_delta_ext: 6,
            legal_bank_accounts_frozen: true,
            description: "Tactical Task Force / Strike Team: SWAT raids on known safehouses; legal SQM bank accounts frozen.",
        },
        9.. => OperationalHeatStatus {
            heat_score: clamped,
            tier: OperationalHeatTier::Heat9To10BurnedNationalManhunt,
            public_check_delta_ext: 10,
            legal_bank_accounts_frozen: true,
            description: "Burned / National Manhunt: Counter-terror / intelligence shoot-on-sight directives; total underground existence required.",
        },
    }
}

/// Summary of Lifepath exponential skill progression (`N in 0..=10`) from study hours
/// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.7; `docs/ttrpg/03-character/characteristics_and_aptitudes.md` §9.1.3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LifepathSkillProgression {
    pub raw_hours: f64,
    pub effective_hours: f64,
    pub skill_level_n: i32,
    pub next_level_n: i32,
    pub hours_to_next_level: f64,
    /// Cumulative effective hour thresholds for each rank `1..=10`.
    pub cumulative_thresholds: BTreeMap<i32, f64>,
}

fn round_1_dec(val: f64) -> f64 {
    (val * 10.0).round() / 10.0
}

/// Computes non-linear post-creation skill level $N \in [0, 10]$ from study hours using the
/// canonical Aptitude training time multiplier (`-15%` per `+1` APT, `+20%` per `-1` APT;
/// `docs/ttrpg/03-character/characteristics_and_aptitudes.md` §9.1.3).
///
/// Each rank $N \ge 1$ requires $100 \times 2^{N - 1} \times \text{difficulty\_multiplier} \times \text{aptitude\_time\_multiplier}$ hours.
#[must_use]
pub fn compute_lifepath_skill_progression(
    hours_studied: f64,
    difficulty_multiplier: f64,
    instruction_quality: f64,
    aptitude_bonus: i32,
) -> LifepathSkillProgression {
    let apt_time_mult =
        satya_engine_core::characteristics::compute_aptitude_training_time_multiplier(
            aptitude_bonus,
        );
    let eff_hours =
        (hours_studied.max(0.0) * instruction_quality.max(0.25)) / apt_time_mult.max(0.25);
    let diff = difficulty_multiplier.max(0.5);
    let mut cumulative_thresholds = BTreeMap::new();
    let mut cumulative = 0.0;
    let mut achieved_level = 0;

    for lvl in 1..=10 {
        let step_req = 100.0 * (2.0_f64.powi(lvl - 1)) * diff;
        cumulative += step_req;
        let rounded_cum = round_1_dec(cumulative);
        cumulative_thresholds.insert(lvl, rounded_cum);
        if eff_hours >= cumulative {
            achieved_level = lvl;
        }
    }

    let next_level = (achieved_level + 1).min(10);
    let next_threshold = cumulative_thresholds
        .get(&next_level)
        .copied()
        .unwrap_or(0.0);
    let hours_to_next = round_1_dec((next_threshold - eff_hours).max(0.0));

    LifepathSkillProgression {
        raw_hours: round_1_dec(hours_studied),
        effective_hours: round_1_dec(eff_hours),
        skill_level_n: achieved_level,
        next_level_n: next_level,
        hours_to_next_level: hours_to_next,
        cumulative_thresholds,
    }
}

// ============================================================================
// Phase 2 Expansion (§3.3–§3.5): Contacts & Favors, Cover Identities & Safehouses
// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §3.3–§3.5)
// ============================================================================

/// Campaign Contact profile (`docs/ttrpg/03-character/lifepaths_and_economy.md` §3.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ContactProfile {
    /// Institutional reach / `[Access]` breadth (`1` Street/Local .. `4` National/Boardroom/Agency).
    pub reach_access_tier: u8,
    /// Loyalty & reliability (`1` Transactional .. `5` Ride-or-Die).
    pub reliability_trust: u8,
    /// Current surveillance / compromise exposure (`0` Clean .. `5` Under Active Audit).
    pub exposure_burn_risk: u8,
}

/// Scope and political/logistical risk of a requested favor (`lifepaths_and_economy.md` §3.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FavorSeverityTier {
    /// Minor: tip-off, local introduction, or routine `[Access I]` lookup (`+0` $\Delta_{\text{ext}}$).
    Minor,
    /// Moderate: forged transit pass, `[Access II–III]` fencing, temporary safe harbor (`+4` $\Delta_{\text{ext}}$).
    Moderate,
    /// Major: scrubbing active arrest warrants, breaking into Class IV networks, high-risk exfil (`+8` $\Delta_{\text{ext}}$).
    Major,
}

impl FavorSeverityTier {
    /// Base hidden external difficulty ($\Delta_{\text{ext}}$) of the favor.
    #[must_use]
    pub const fn base_delta_ext(self) -> i32 {
        match self {
            Self::Minor => 0,
            Self::Moderate => 4,
            Self::Major => 8,
        }
    }
}

satya_engine_core::define_coded_enum! {
    /// Resolution outcome of requesting a favor from a campaign Contact (`lifepaths_and_economy.md` §3.3).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum ContactFavorOutcomeKind {
        GrantedCleanlyWithBonus => { code: "GRANTED_CLEANLY_WITH_BONUS", label: "Granted Cleanly With Bonus" },
        GrantedCleanly => { code: "GRANTED_CLEANLY", label: "Granted Cleanly" },
        GrantedWithReciprocalDebt => { code: "GRANTED_WITH_RECIPROCAL_DEBT", label: "Granted With Reciprocal Debt" },
        DeclinedContactIntact => { code: "DECLINED_CONTACT_INTACT", label: "Declined (Contact Intact)" },
        BurnedOrCompromised => { code: "BURNED_OR_COMPROMISED", label: "Burned or Compromised" },
    }
}

/// Detailed mechanical output of [`evaluate_contact_favor_request`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContactFavorEffect {
    pub outcome_kind: ContactFavorOutcomeKind,
    pub total_hidden_delta_ext: i32,
    pub favor_granted: bool,
    pub cost_multiplier: f64,
    pub reciprocal_favor_owed: bool,
    pub exposure_increase: u8,
    pub contact_burned: bool,
    pub caller_heat_added: u8,
    pub summary: &'static str,
}

/// Resolve a Contact Favor request using `1-Pair Tiered GM Resistance`
/// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §3.3).
/// Input parameters for [`evaluate_contact_favor_request`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContactFavorRequestInput<'a> {
    pub contact: ContactProfile,
    pub favor: FavorSeverityTier,
    pub required_reach_tier: u8,
    pub jurisdiction_heat: u8,
    pub check: PlayerCheckInput<'a>,
    pub gm_pair: (i32, i32),
    pub tie_rule: ContestedTieRule,
}

#[must_use]
pub fn evaluate_contact_favor_request(
    input: ContactFavorRequestInput<'_>,
) -> ContestedCheck<ContactFavorEffect> {
    let ContactFavorRequestInput {
        contact,
        favor,
        required_reach_tier,
        jurisdiction_heat,
        check,
        gm_pair,
        tie_rule,
    } = input;
    let trust_clamped = contact.reliability_trust.clamp(1, 5) as i32;
    let reliability_mod = -(trust_clamped - 2) * 2;
    let exposure_mod = contact.exposure_burn_risk.min(5) as i32;
    let heat_mod = if jurisdiction_heat >= 3 {
        (jurisdiction_heat.min(10) - 2) as i32
    } else {
        0
    };
    let reach_shortfall_mod = (required_reach_tier
        .clamp(1, 4)
        .saturating_sub(contact.reach_access_tier.clamp(1, 4))
        as i32)
        * 4;
    let total_hidden_delta_ext =
        favor.base_delta_ext() + reliability_mod + exposure_mod + heat_mod + reach_shortfall_mod;

    let eval = TieredSaveEval::run(TieredSaveInput {
        player: check,
        hidden_external_difficulty: total_hidden_delta_ext,
        tie_rule,
        gm_pair,
    });

    let effect = eval.classify_4way(
        |_| ContactFavorEffect {
            outcome_kind: ContactFavorOutcomeKind::GrantedCleanlyWithBonus,
            total_hidden_delta_ext,
            favor_granted: true,
            cost_multiplier: 0.75,
            reciprocal_favor_owed: false,
            exposure_increase: 0,
            contact_burned: false,
            caller_heat_added: 0,
            summary: "Trusted Priority Favor: delivered ahead of schedule at 0.75x fee with zero blowback.",
        },
        |roll| match roll.contested_kind {
            ContestedOutcomeKind::CleanSuccess => ContactFavorEffect {
                outcome_kind: ContactFavorOutcomeKind::GrantedCleanly,
                total_hidden_delta_ext,
                favor_granted: true,
                cost_multiplier: 1.0,
                reciprocal_favor_owed: false,
                exposure_increase: if favor == FavorSeverityTier::Major {
                    1
                } else {
                    0
                },
                contact_burned: false,
                caller_heat_added: 0,
                summary: "Favor Granted Cleanly: contact fulfills request at standard rate.",
            },
            _ => ContactFavorEffect {
                outcome_kind: ContactFavorOutcomeKind::GrantedWithReciprocalDebt,
                total_hidden_delta_ext,
                favor_granted: true,
                cost_multiplier: 1.5,
                reciprocal_favor_owed: true,
                exposure_increase: 1,
                contact_burned: false,
                caller_heat_added: 0,
                summary: "Favor Granted at Reciprocal Cost: requires 1.5x fee OR an open return favor owed.",
            },
        },
        |_| ContactFavorEffect {
            outcome_kind: ContactFavorOutcomeKind::DeclinedContactIntact,
            total_hidden_delta_ext,
            favor_granted: false,
            cost_multiplier: 1.0,
            reciprocal_favor_owed: false,
            exposure_increase: 1,
            contact_burned: false,
            caller_heat_added: 0,
            summary: "Politely Refused: heat or reach limits prevented delivery, but relationship stays intact (+1 exposure).",
        },
        |_| ContactFavorEffect {
            outcome_kind: ContactFavorOutcomeKind::BurnedOrCompromised,
            total_hidden_delta_ext,
            favor_granted: false,
            cost_multiplier: 1.5,
            reciprocal_favor_owed: false,
            exposure_increase: 3,
            contact_burned: true,
            caller_heat_added: 2,
            summary: "Contact Burned: surveillance flagged the outreach; contact severed or turned (+2 Heat)!",
        },
    );

    ContestedCheck::new(eval, effect)
}

define_coded_enum! {
    /// Four tiers of Layered Cover Identities & Paper Trails (`lifepaths_and_economy.md` §3.4).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    #[repr(usize)]
    pub enum CoverIdentityTier [count = 4] {
        /// Tier 1: Paper-Only Burnable ID (`$600`, `PR_id +2`, `Forgery N >= 1`).
        Tier1PaperOnlyBurnableId => {
            code: "COVER_TIER_1_PAPER",
            label: "Tier 1: Paper-Only / Burnable Local ID",
            aliases: ["TIER_1_PAPER_ONLY", "PAPER_ID"],
        },
        /// Tier 2: Database-Seeded Alias (`$3,500`, `PR_id +4`, `Forgery N >= 2`).
        Tier2DatabaseSeededAlias => {
            code: "COVER_TIER_2_DB_ALIAS",
            label: "Tier 2: Database-Seeded Commercial & Transit Alias",
            aliases: ["TIER_2_DATABASE_ALIAS", "DB_ALIAS"],
        },
        /// Tier 3: Deep Biometric / Credit Legend (`$18,000`, `PR_id +6`, `Forgery N >= 3`).
        Tier3DeepBiometricCreditLegend => {
            code: "COVER_TIER_3_BIOMETRIC",
            label: "Tier 3: Deep Biometric, Tax & Credit Legend",
            aliases: ["TIER_3_BIOMETRIC_LEGEND", "BIOMETRIC_COVER"],
        },
        /// Tier 4: State / Syndicate Ghost Cover (`$85,000`, `PR_id +8`, `Forgery N >= 4`).
        Tier4StateSyndicateGhostCover => {
            code: "COVER_TIER_4_GHOST",
            label: "Tier 4: Sovereign / Syndicate Black-Ops Ghost Cover",
            aliases: ["TIER_4_GHOST_COVER", "GHOST_COVER"],
        },
    }
}

/// Canonical specification for a Cover Identity tier (`lifepaths_and_economy.md` §3.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CoverIdentitySpec {
    pub tier: CoverIdentityTier,
    pub cost_usd: u32,
    pub access_class: BlackMarketRestrictionClass,
    pub forgery_n_min: usize,
    pub scrutiny_resistance_pr_id: i32,
    pub biometric_linked: bool,
    pub flag_heat_threshold: u8,
    pub burn_heat_threshold: u8,
    pub clean_burn_heat_shed: u8,
}

const COVER_IDENTITY_CATALOG_ARRAY: [CoverIdentitySpec; 4] = [
    CoverIdentitySpec {
        tier: CoverIdentityTier::Tier1PaperOnlyBurnableId,
        cost_usd: 600,
        access_class: BlackMarketRestrictionClass::Class1LicensedCivilian,
        forgery_n_min: 1,
        scrutiny_resistance_pr_id: 2,
        biometric_linked: false,
        flag_heat_threshold: 4,
        burn_heat_threshold: 6,
        clean_burn_heat_shed: 2,
    },
    CoverIdentitySpec {
        tier: CoverIdentityTier::Tier2DatabaseSeededAlias,
        cost_usd: 3_500,
        access_class: BlackMarketRestrictionClass::Class2LawEnforcementParamilitary,
        forgery_n_min: 2,
        scrutiny_resistance_pr_id: 4,
        biometric_linked: false,
        flag_heat_threshold: 6,
        burn_heat_threshold: 9,
        clean_burn_heat_shed: 4,
    },
    CoverIdentitySpec {
        tier: CoverIdentityTier::Tier3DeepBiometricCreditLegend,
        cost_usd: 18_000,
        access_class: BlackMarketRestrictionClass::Class3MilitaryOrdnanceFullAuto,
        forgery_n_min: 3,
        scrutiny_resistance_pr_id: 6,
        biometric_linked: true,
        flag_heat_threshold: 6,
        burn_heat_threshold: 9,
        clean_burn_heat_shed: 4,
    },
    CoverIdentitySpec {
        tier: CoverIdentityTier::Tier4StateSyndicateGhostCover,
        cost_usd: 85_000,
        access_class: BlackMarketRestrictionClass::Class4StrategicStateSecret,
        forgery_n_min: 4,
        scrutiny_resistance_pr_id: 8,
        biometric_linked: true,
        flag_heat_threshold: 7,
        burn_heat_threshold: 10,
        clean_burn_heat_shed: 6,
    },
];

impl_static_catalog!(CoverIdentityTier => CoverIdentitySpec : COVER_IDENTITY_CATALOG_ARRAY);

/// Canonical 4-tier Cover Identity reference catalog (`lifepaths_and_economy.md` §3.4).
pub const COVER_IDENTITY_CATALOG: &[CoverIdentitySpec] = &COVER_IDENTITY_CATALOG_ARRAY;

/// Return the full canonical 4-tier Cover Identity catalog.
#[must_use]
pub const fn canonical_cover_identity_catalog() -> &'static [CoverIdentitySpec] {
    COVER_IDENTITY_CATALOG
}

/// Checkpoint / authority inspection depth against a Cover Identity (`lifepaths_and_economy.md` §3.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CoverScrutinyLevel {
    /// Bouncer, hotel clerk, or glance at physical card (`+0` base).
    CasualVisualCheck,
    /// Police traffic stop, bank counter, or transit gate (`+4` base).
    DatabaseOrBorderTerminal,
    /// Federal/corporate iris-gait biometric cross-check (`+8` base; `+6` extra if cover is non-biometric).
    BiometricAuditOrFederalCrossCheck,
}

impl CoverScrutinyLevel {
    /// Base inspection difficulty ($\Delta_{\text{ext}}$).
    #[must_use]
    pub const fn delta_ext(self) -> i32 {
        match self {
            Self::CasualVisualCheck => 0,
            Self::DatabaseOrBorderTerminal => 4,
            Self::BiometricAuditOrFederalCrossCheck => 8,
        }
    }
}

/// Resolution output for a Cover Identity inspection or checkpoint test (`lifepaths_and_economy.md` §3.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverIdentityScrutinyEffect {
    pub tier: CoverIdentityTier,
    pub passed: bool,
    pub total_hidden_delta_ext: i32,
    pub cover_flagged: bool,
    pub cover_burned: bool,
    pub cover_heat_added: u8,
    pub personal_heat_bleed: u8,
    pub summary: &'static str,
}

/// Input parameters for [`evaluate_cover_identity_scrutiny`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoverIdentityScrutinyInput<'a> {
    pub tier: CoverIdentityTier,
    pub scrutiny: CoverScrutinyLevel,
    pub cover_heat: u8,
    pub check: PlayerCheckInput<'a>,
    pub gm_pair: (i32, i32),
    pub tie_rule: ContestedTieRule,
}

/// Evaluate passing a checkpoint, background check, or biometric terminal using a Cover Identity
/// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §3.4).
#[must_use]
pub fn evaluate_cover_identity_scrutiny(
    input: CoverIdentityScrutinyInput<'_>,
) -> ContestedCheck<CoverIdentityScrutinyEffect> {
    let CoverIdentityScrutinyInput {
        tier,
        scrutiny,
        cover_heat,
        check,
        gm_pair,
        tie_rule,
    } = input;
    let spec = tier.spec();
    let flagged_penalty = if cover_heat >= spec.flag_heat_threshold {
        4
    } else {
        0
    };
    let already_burned = cover_heat >= spec.burn_heat_threshold;
    let biometric_mismatch_penalty = if scrutiny
        == CoverScrutinyLevel::BiometricAuditOrFederalCrossCheck
        && !spec.biometric_linked
    {
        6
    } else {
        0
    };
    let total_hidden_delta_ext = scrutiny.delta_ext()
        + flagged_penalty
        + biometric_mismatch_penalty
        + if already_burned { 8 } else { 0 }
        - spec.scrutiny_resistance_pr_id;

    let eval = TieredSaveEval::run(TieredSaveInput {
        player: check,
        hidden_external_difficulty: total_hidden_delta_ext,
        tie_rule,
        gm_pair,
    });

    let is_extraordinary =
        eval.contested_roll.contested_kind == ContestedOutcomeKind::ExtraordinarySuccess;
    let effect = if already_burned && !is_extraordinary {
        CoverIdentityScrutinyEffect {
            tier,
            passed: false,
            total_hidden_delta_ext,
            cover_flagged: true,
            cover_burned: true,
            cover_heat_added: 4,
            personal_heat_bleed: 2,
            summary: "Burned Cover Detected: terminal immediately flagged dead alias; detain alert triggered!",
        }
    } else {
        eval.classify_4way(
            |_| CoverIdentityScrutinyEffect {
                tier,
                passed: true,
                total_hidden_delta_ext,
                cover_flagged: false,
                cover_burned: false,
                cover_heat_added: 0,
                personal_heat_bleed: 0,
                summary: "Verified Clean: cover legend cleared inspection with zero audit residue.",
            },
            |roll| match roll.contested_kind {
                ContestedOutcomeKind::CleanSuccess => CoverIdentityScrutinyEffect {
                    tier,
                    passed: true,
                    total_hidden_delta_ext,
                    cover_flagged: false,
                    cover_burned: false,
                    cover_heat_added: 0,
                    personal_heat_bleed: 0,
                    summary: "Passed Inspection: credentials accepted as authentic.",
                },
                _ => CoverIdentityScrutinyEffect {
                    tier,
                    passed: true,
                    total_hidden_delta_ext,
                    cover_flagged: true,
                    cover_burned: false,
                    cover_heat_added: 2,
                    personal_heat_bleed: 0,
                    summary: "Waved Through With Flag: checkpoint logged a secondary review (+2 Cover Heat).",
                },
            },
            |_| CoverIdentityScrutinyEffect {
                tier,
                passed: false,
                total_hidden_delta_ext,
                cover_flagged: true,
                cover_burned: false,
                cover_heat_added: 3,
                personal_heat_bleed: 1,
                summary: "Inspection Rejected: manual supervisor hold triggered (+3 Cover Heat, +1 Personal Heat).",
            },
            |_| CoverIdentityScrutinyEffect {
                tier,
                passed: false,
                total_hidden_delta_ext,
                cover_flagged: true,
                cover_burned: true,
                cover_heat_added: 5,
                personal_heat_bleed: 3,
                summary: "Biometric/Paper Trail Mismatch: cover burned and cross-linked (+3 Personal Heat)!",
            },
        )
    };

    ContestedCheck::new(eval, effect)
}

/// Outcome of proactively burning and discarding a Cover Identity (`lifepaths_and_economy.md` §3.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverBurnResult {
    pub tier: CoverIdentityTier,
    pub previous_personal_heat: u8,
    pub heat_shed: u8,
    pub new_personal_heat: u8,
    pub biometric_crosslinked: bool,
}

/// Proactively burn a Cover Identity before federal cross-linking to deflect pursuit Heat
/// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §3.4).
#[must_use]
pub const fn evaluate_cover_identity_burn(
    tier: CoverIdentityTier,
    current_personal_heat: u8,
    biometric_crosslinked: bool,
) -> CoverBurnResult {
    let spec = tier.spec();
    let heat_shed = if biometric_crosslinked {
        spec.clean_burn_heat_shed / 2
    } else {
        spec.clean_burn_heat_shed
    };
    let clamped_heat = if current_personal_heat > 10 {
        10
    } else {
        current_personal_heat
    };
    CoverBurnResult {
        tier,
        previous_personal_heat: clamped_heat,
        heat_shed,
        new_personal_heat: clamped_heat.saturating_sub(heat_shed),
        biometric_crosslinked,
    }
}

define_coded_enum! {
    /// Four tiers of Operational Safehouses & Bolt-Holes (`lifepaths_and_economy.md` §3.5).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    #[repr(usize)]
    pub enum SafehouseTier [count = 4] {
        /// Cash-only motel / off-grid squat (`$450/mo`, no Faraday, `+0` breach protection).
        OffGridSquatMotel => {
            code: "SAFEHOUSE_SQUAT_MOTEL",
            label: "Off-Grid Squat / Cash Motel",
            aliases: ["SQUAT_MOTEL", "TIER_1_SAFEHOUSE"],
        },
        /// Subleased shell apartment (`$2,400/mo`, `+4` lock breach, basic trauma kit `-2`).
        SubleasedShellApartment => {
            code: "SAFEHOUSE_SHELL_APT",
            label: "Subleased Shell Apartment",
            aliases: ["SHELL_APARTMENT", "TIER_2_SAFEHOUSE"],
        },
        /// Hardened Faraday workshop (`$8,500/mo`, Faraday RF shield, `+6` breach, `-2` workshop & medical).
        HardenedFaradayWorkshop => {
            code: "SAFEHOUSE_FARADAY_SHOP",
            label: "Hardened Faraday Workshop & Bolt-Hole",
            aliases: ["FARADAY_WORKSHOP", "TIER_3_SAFEHOUSE"],
        },
        /// Sovereign/corporate redoubt (`$35,000/mo`, Faraday RF shield, `+8` breach, `-4` workshop & surgical suite).
        SovereignCorporateRedoubt => {
            code: "SAFEHOUSE_REDOUBT",
            label: "Sovereign / Corporate Redoubt",
            aliases: ["CORPORATE_REDOUBT", "TIER_4_SAFEHOUSE"],
        },
    }
}

/// Canonical specification for a Safehouse tier (`lifepaths_and_economy.md` §3.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SafehouseSpec {
    pub tier: SafehouseTier,
    pub min_sqm_upkeep: u8,
    pub monthly_cost_usd: u32,
    pub physical_breach_delta_ext: i32,
    pub faraday_rf_shielded: bool,
    pub workshop_tool_delta_mod: i32,
    pub medical_stabilization_delta_mod: i32,
    pub compromise_resistance_bonus: i32,
}

const SAFEHOUSE_CATALOG_ARRAY: [SafehouseSpec; 4] = [
    SafehouseSpec {
        tier: SafehouseTier::OffGridSquatMotel,
        min_sqm_upkeep: 1,
        monthly_cost_usd: 450,
        physical_breach_delta_ext: 0,
        faraday_rf_shielded: false,
        workshop_tool_delta_mod: 0,
        medical_stabilization_delta_mod: 0,
        compromise_resistance_bonus: 0,
    },
    SafehouseSpec {
        tier: SafehouseTier::SubleasedShellApartment,
        min_sqm_upkeep: 4,
        monthly_cost_usd: 2_400,
        physical_breach_delta_ext: 4,
        faraday_rf_shielded: false,
        workshop_tool_delta_mod: 0,
        medical_stabilization_delta_mod: -2,
        compromise_resistance_bonus: 2,
    },
    SafehouseSpec {
        tier: SafehouseTier::HardenedFaradayWorkshop,
        min_sqm_upkeep: 6,
        monthly_cost_usd: 8_500,
        physical_breach_delta_ext: 6,
        faraday_rf_shielded: true,
        workshop_tool_delta_mod: -2,
        medical_stabilization_delta_mod: -2,
        compromise_resistance_bonus: 4,
    },
    SafehouseSpec {
        tier: SafehouseTier::SovereignCorporateRedoubt,
        min_sqm_upkeep: 8,
        monthly_cost_usd: 35_000,
        physical_breach_delta_ext: 8,
        faraday_rf_shielded: true,
        workshop_tool_delta_mod: -4,
        medical_stabilization_delta_mod: -4,
        compromise_resistance_bonus: 6,
    },
];

impl_static_catalog!(SafehouseTier => SafehouseSpec : SAFEHOUSE_CATALOG_ARRAY);

/// Canonical 4-tier Safehouse & Bolt-Hole reference catalog (`lifepaths_and_economy.md` §3.5).
pub const SAFEHOUSE_CATALOG: &[SafehouseSpec] = &SAFEHOUSE_CATALOG_ARRAY;

/// Return the full canonical 4-tier Safehouse catalog.
#[must_use]
pub const fn canonical_safehouse_catalog() -> &'static [SafehouseSpec] {
    SAFEHOUSE_CATALOG
}

satya_engine_core::define_coded_enum! {
    /// Compromise posture of a Safehouse after operatives return hot (`lifepaths_and_economy.md` §3.5).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum SafehouseCompromiseStatus {
        SecureUndetected => { code: "SECURE_UNDETECTED", label: "Secure / Undetected" },
        WatchedSurveillancePlanted => { code: "WATCHED_SURVEILLANCE_PLANTED", label: "Watched / Surveillance Planted" },
        CompromisedRaidImminent => { code: "COMPROMISED_RAID_IMMINENT", label: "Compromised / Raid Imminent" },
    }
}

/// Detailed result of [`evaluate_safehouse_compromise_check`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SafehouseCompromiseEffect {
    pub tier: SafehouseTier,
    pub status: SafehouseCompromiseStatus,
    pub total_hidden_delta_ext: i32,
    pub faraday_blocked_rf_leak: bool,
    pub warning_lead_min: i32,
    pub must_abandon: bool,
    pub summary: &'static str,
}

/// Input parameters for [`evaluate_safehouse_compromise_check`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SafehouseCompromiseInput<'a> {
    pub tier: SafehouseTier,
    pub returning_heat: u8,
    pub actively_tailed: bool,
    pub rf_hygiene_breached: bool,
    pub check: PlayerCheckInput<'a>,
    pub gm_pair: (i32, i32),
    pub tie_rule: ContestedTieRule,
}

/// Evaluate whether returning hot (`Heat >= 4`), trailed, or with active RF devices compromises
/// a Safehouse (`docs/ttrpg/03-character/lifepaths_and_economy.md` §3.5).
#[must_use]
pub fn evaluate_safehouse_compromise_check(
    input: SafehouseCompromiseInput<'_>,
) -> ContestedCheck<SafehouseCompromiseEffect> {
    let SafehouseCompromiseInput {
        tier,
        returning_heat,
        actively_tailed,
        rf_hygiene_breached,
        check,
        gm_pair,
        tie_rule,
    } = input;
    let spec = tier.spec();
    let heat_penalty = if returning_heat >= 4 {
        (returning_heat.min(10) - 3) as i32 * 2
    } else {
        0
    };
    let tail_penalty = if actively_tailed { 4 } else { 0 };
    let faraday_blocked_rf_leak = rf_hygiene_breached && spec.faraday_rf_shielded;
    let rf_penalty = if rf_hygiene_breached && !spec.faraday_rf_shielded {
        4
    } else {
        0
    };
    let total_hidden_delta_ext =
        heat_penalty + tail_penalty + rf_penalty - spec.compromise_resistance_bonus;

    let eval = TieredSaveEval::run(TieredSaveInput {
        player: check,
        hidden_external_difficulty: total_hidden_delta_ext,
        tie_rule,
        gm_pair,
    });

    let effect = eval.classify_4way(
        |_| SafehouseCompromiseEffect {
            tier,
            status: SafehouseCompromiseStatus::SecureUndetected,
            total_hidden_delta_ext,
            faraday_blocked_rf_leak,
            warning_lead_min: 0,
            must_abandon: false,
            summary: "Safehouse Cold & Secure: countersurveillance protocols scrubbed any pursuit vector.",
        },
        |roll| match roll.contested_kind {
            ContestedOutcomeKind::CleanSuccess => SafehouseCompromiseEffect {
                tier,
                status: SafehouseCompromiseStatus::SecureUndetected,
                total_hidden_delta_ext,
                faraday_blocked_rf_leak,
                warning_lead_min: 0,
                must_abandon: false,
                summary: "Safehouse Remains Uncompromised: no hostile spotters logged location.",
            },
            _ => SafehouseCompromiseEffect {
                tier,
                status: SafehouseCompromiseStatus::WatchedSurveillancePlanted,
                total_hidden_delta_ext,
                faraday_blocked_rf_leak,
                warning_lead_min: 15,
                must_abandon: false,
                summary: "Street Block Flagged: hostile scouts narrowed neighborhood; vacate before next daylight shift (15 min lead).",
            },
        },
        |_| SafehouseCompromiseEffect {
            tier,
            status: SafehouseCompromiseStatus::WatchedSurveillancePlanted,
            total_hidden_delta_ext,
            faraday_blocked_rf_leak,
            warning_lead_min: 5,
            must_abandon: true,
            summary: "Safehouse Surveilled: drones/van spotted ingress; 5 minutes to exfil via bolt-hole.",
        },
        |_| SafehouseCompromiseEffect {
            tier,
            status: SafehouseCompromiseStatus::CompromisedRaidImminent,
            total_hidden_delta_ext,
            faraday_blocked_rf_leak,
            warning_lead_min: 2,
            must_abandon: true,
            summary: "Compromised — Strike Team En Route: breach imminent in 2 minutes!",
        },
    );

    ContestedCheck::new(eval, effect)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_campaign_sqm_and_operational_heat() {
        let origin_7 = resolve_socioeconomic_origin(7);
        assert_eq!(
            origin_7.class,
            SocioeconomicClass::DestituteUnderclassWarZone
        );
        assert_eq!(origin_7.adolescent_dropout_risk_max_2d20, 16);

        let origin_14 = resolve_socioeconomic_origin(14);
        assert_eq!(origin_14.class, SocioeconomicClass::WorkingPoorLowerClass);
        assert_eq!(origin_14.adolescent_dropout_risk_max_2d20, 13);

        let origin_26 = resolve_socioeconomic_origin(26);
        assert_eq!(origin_26.class, SocioeconomicClass::WorkingMiddleClass);
        assert_eq!(origin_26.adolescent_dropout_risk_max_2d20, 9);

        let origin_33 = resolve_socioeconomic_origin(33);
        assert_eq!(
            origin_33.class,
            SocioeconomicClass::ProfessionalUpperMiddleClass
        );
        assert_eq!(origin_33.adolescent_dropout_risk_max_2d20, 6);

        let origin_38 = resolve_socioeconomic_origin(38);
        assert_eq!(
            origin_38.class,
            SocioeconomicClass::AffluentElitePreparatory
        );
        assert_eq!(origin_38.adolescent_dropout_risk_max_2d20, 4);

        let origin_39 = resolve_socioeconomic_origin(39);
        assert_eq!(
            origin_39.class,
            SocioeconomicClass::WealthyCorporateAristocraticElite
        );
        assert_eq!(origin_39.adolescent_dropout_risk_max_2d20, 2);

        let sqm1 = lookup_campaign_sqm(1);
        assert_eq!(sqm1.tier_name, "Destitute / Unhoused / Off-Grid Squat");
        assert_eq!(sqm1.monthly_liquid_baseline_usd, 400);
        assert_eq!(sqm1.unhoused_fatigue_delta_int, 1);

        let sqm4 = lookup_campaign_sqm(4);
        assert_eq!(sqm4.tier_name, "Working Class / Hustler");
        assert_eq!(sqm4.monthly_liquid_baseline_usd, 3_000);

        let sqm6 = lookup_campaign_sqm(6);
        assert_eq!(sqm6.tier_name, "Middle Class / Salaried Professional");
        assert_eq!(sqm6.monthly_liquid_baseline_usd, 9_000);

        let sqm8 = lookup_campaign_sqm(8);
        assert_eq!(
            sqm8.tier_name,
            "Affluent / Corporate Executive / Syndicate Boss"
        );
        assert_eq!(sqm8.monthly_liquid_baseline_usd, 50_000);

        let sqm10 = lookup_campaign_sqm(10);
        assert_eq!(sqm10.tier_name, "Ultra-High Net Worth / Sovereign Oligarch");
        assert_eq!(sqm10.monthly_liquid_baseline_usd, 500_000);

        let heat4 = evaluate_operational_heat(4);
        assert_eq!(heat4.tier, OperationalHeatTier::Heat3To5ActiveWarrantApb);
        assert_eq!(heat4.public_check_delta_ext, 4);
        assert!(!heat4.legal_bank_accounts_frozen);

        let heat7 = evaluate_operational_heat(7);
        assert!(heat7.legal_bank_accounts_frozen);
    }
}
