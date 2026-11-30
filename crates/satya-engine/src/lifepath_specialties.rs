//! Canonical Stage 5 Career Specialty, Military Service Grade, Term Duration Policy & Skill Curricula
//! (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.6).
//!
//! Companion module to [`crate::lifepath_catalog`] holding [`MilitaryServiceGrade`] (3 grade tracks),
//! [`CareerSpecialty`] (40 specialties), per-branch/per-grade specialty matrices, variable 2-year vs. 4-year
//! [`TermDurationPolicy`], role titles, and grade-aware skill curricula.

use serde::{Deserialize, Serialize};

use crate::define_coded_enum;
use crate::lifepath_catalog::{CareerEchelonTier, CareerEconomicProfile, CareerTermTrack};
use crate::skills_trees::SkillAccessTier;

/// Maximum number of Stage 5 adult career/education terms permitted (`2` or `4` years each).
pub const MAX_CAREER_TERMS: usize = 6;

/// Maximum cumulative Stage 5 adult years (`20` years -> max starting age `38`).
pub const MAX_ADULT_CAREER_YEARS: u32 = 20;

/// Term duration rule for a Stage 5 [`CareerTermTrack`] and [`CareerSpecialty`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TermDurationPolicy {
    /// Fixed mandatory duration (`2` years for Graduate School; `4` years for Undergrad, Med/Law, Aviation, Nuclear, Submarine, SIGINT, Orbital, SOF).
    Fixed(u8),
    /// Flexible `2`-year or `4`-year term with a canonical default (`2` or `4`).
    Flexible2Or4 { default_years: u8 },
}

impl TermDurationPolicy {
    /// Default duration in years (`2` or `4`) when no explicit override is provided.
    #[must_use]
    pub const fn default_years(self) -> u8 {
        match self {
            Self::Fixed(y) => y,
            Self::Flexible2Or4 { default_years } => default_years,
        }
    }

    /// Valid durations (`&[2]`, `&[4]`, or `&[2, 4]`) allowed by this policy.
    #[must_use]
    pub const fn allowed_years(self) -> &'static [u8] {
        match self {
            Self::Fixed(2) => &[2],
            Self::Fixed(_) => &[4],
            Self::Flexible2Or4 { .. } => &[2, 4],
        }
    }

    /// True if the player can freely toggle between `2` and `4` years.
    #[must_use]
    pub const fn is_flexible(self) -> bool {
        matches!(self, Self::Flexible2Or4 { .. })
    }

    /// Resolve a requested duration (`Some(2)` or `Some(4)`) against this policy.
    #[must_use]
    pub const fn clamp_years(self, requested: Option<u8>) -> u8 {
        match (self, requested) {
            (Self::Fixed(y), _) => y,
            (Self::Flexible2Or4 { .. }, Some(2)) => 2,
            (Self::Flexible2Or4 { .. }, Some(4)) => 4,
            (Self::Flexible2Or4 { default_years }, _) => default_years,
        }
    }
}

define_coded_enum! {
    /// Commissioned, Warrant, or Enlisted military service grade tier
    /// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.6.2).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum MilitaryServiceGrade [count = 3] {
        EnlistedNco => {
            code: "ENLISTED_NCO",
            label: "Enlisted / NCO (E-1 to E-9)",
            aliases: ["ENLISTED", "NCO"],
        },
        WarrantOfficer => {
            code: "WARRANT_OFFICER",
            label: "Warrant Officer (WO1 to CW5 / CWO)",
            aliases: ["WARRANT", "WO", "CWO"],
        },
        CommissionedOfficer => {
            code: "COMMISSIONED_OFFICER",
            label: "Commissioned Officer (O-1 to O-6 — 4-yr Degree Req)",
            aliases: ["OFFICER", "COMMISSIONED"],
        },
    }
}

define_coded_enum! {
    /// Sub-branch, Academic Major, Military MOS/Rating/AFSC/AOC Specialty, or Security Specialization inside a Stage 5 [`CareerTermTrack`]
    /// (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.6).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum CareerSpecialty [count = 40] {
        // === University Undergraduate (6 Majors, 4-year terms) ===
        StemEngineeringHardScience => {
            code: "STEM_ENGINEERING",
            label: "STEM — Engineering, Physics, Math & Computer Science",
            aliases: ["STEM", "ENGINEERING"],
        },
        PreMedLifeSciences => {
            code: "PRE_MED",
            label: "Pre-Med & Life Sciences (Biology, Organic Chem, Anatomy)",
            aliases: ["PREMED", "LIFE_SCIENCES"],
        },
        PreLawPoliticalScience => {
            code: "PRE_LAW",
            label: "Pre-Law, Political Science & Jurisprudence Prep",
            aliases: ["PRELAW", "POLITICAL_SCIENCE"],
        },
        HumanitiesPhilosophyArts => {
            code: "HUMANITIES_ARTS",
            label: "Humanities, Philosophy, Ethics, Sociology & Fine Arts",
            aliases: ["HUMANITIES", "ARTS", "PHILOSOPHY"],
        },
        AgricultureForestryVetSci => {
            code: "AGRICULTURE_FORESTRY",
            label: "Agriculture, Agronomy, Forestry & Pre-Veterinary Science",
            aliases: ["AGRICULTURE", "FORESTRY", "AGRONOMY"],
        },
        EconomicsBusinessPolicy => {
            code: "ECONOMICS_POLICY",
            label: "Economics, Quantitative Finance, Business & Public Policy",
            aliases: ["ECONOMICS", "BUSINESS", "FINANCE"],
        },

        // === Graduate School (4 Tracks, 2-year terms) ===
        MastersStemApplied => {
            code: "MASTERS_STEM",
            label: "Master's (M.S.) — Engineering, AI, Hard Sciences or Agronomy (2 yr)",
            aliases: ["MS_STEM"],
        },
        MastersHumanitiesPolicyMba => {
            code: "MASTERS_HUMANITIES_MBA",
            label: "Master's (M.A. / M.P.P. / M.B.A.) — Humanities, Policy or Management (2 yr)",
            aliases: ["MA_MPP_MBA", "MBA"],
        },
        DoctoralPhdStem => {
            code: "PHD_STEM",
            label: "Doctoral (Ph.D.) — Hard Science, AI, Engineering or Biotech (2 yr/term)",
            aliases: ["DOCTORAL_STEM"],
        },
        DoctoralPhdHumanitiesSocial => {
            code: "PHD_HUMANITIES",
            label: "Doctoral (Ph.D.) — Philosophy, Ethics, Economics or Social Science (2 yr/term)",
            aliases: ["DOCTORAL_HUMANITIES"],
        },

        // === Medical, Law & Veterinary Professional Schools (4 Tracks, 4-year terms) ===
        MedicalSchoolMd => {
            code: "MEDICAL_SCHOOL_MD",
            label: "Medical School (M.D. / D.O.) — Clinical Sciences & Diagnostics (4 yr)",
            aliases: ["MD", "MEDICAL_SCHOOL"],
        },
        MedicalInternshipResidency => {
            code: "MEDICAL_RESIDENCY",
            label: "Medical Internship & Clinical / Surgical Residency (4 yr)",
            aliases: ["RESIDENCY", "INTERNSHIP"],
        },
        LawSchoolJdClerkship => {
            code: "LAW_SCHOOL_JD",
            label: "Law School (J.D.), Bar Admission & Judicial Clerkship (4 yr)",
            aliases: ["JD", "LAW_SCHOOL"],
        },
        VeterinarySchoolDvm => {
            code: "VETERINARY_SCHOOL_DVM",
            label: "Veterinary Medical School (D.V.M.) — Animal Surgery & Zoonotics (4 yr)",
            aliases: ["DVM", "VET_SCHOOL"],
        },

        // === Military Service MOS / Ratings / AFSC / AOC (20 Specialties across 6 Services) ===
        MilCombatArms => {
            code: "MIL_COMBAT_ARMS",
            label: "Combat Arms — Infantry, Armor & Cavalry Recon",
            aliases: ["COMBAT_ARMS", "INFANTRY"],
        },
        MilArtilleryFireSupport => {
            code: "MIL_ARTILLERY",
            label: "Artillery, Air Defense & Fire Support",
            aliases: ["ARTILLERY", "FIRE_SUPPORT"],
        },
        MilCombatEngineering => {
            code: "MIL_ENGINEERING",
            label: "Combat Engineering, Bridging & Breaching",
            aliases: ["COMBAT_ENGINEERING", "SAPPER"],
        },
        MilMechanicsOrdnance => {
            code: "MIL_MECHANICS_ORDNANCE",
            label: "Mechanics, Vehicle/Machinery Maintenance & Armorer (91B/91F, 3521/2111, MM/EN, MK, 2T3)",
            aliases: ["MECHANICS", "ORDNANCE", "ARMORER", "MIL_MECHANICS"],
        },
        MilSigintEwCyber => {
            code: "MIL_SIGINT_EW",
            label: "SIGINT, Electronic Warfare & Cyber Operations (4 yr)",
            aliases: ["SIGINT", "EW", "MIL_CYBER"],
        },
        MilHumintCiPsyops => {
            code: "MIL_HUMINT_CI",
            label: "HUMINT, Counter-Intelligence & PsyOps (35M/35L, 0211, 1830, 1N7)",
            aliases: ["HUMINT", "PSYOPS", "COUNTER_INTEL_MIL"],
        },
        MilMedicalCorps => {
            code: "MIL_MEDICAL",
            label: "Military Medical (Enlisted: 68W Medic / HM-8404 Corpsman / 4N0 / HS · Officer: M.D. Medical Corps)",
            aliases: ["MIL_MEDIC", "CORPSMAN"],
        },
        MilAviation => {
            code: "MIL_AVIATION",
            label: "Military Aviation — Pilots (Officer/WO) & Aircrew/Maintainers (Enlisted) (4 yr)",
            aliases: ["AVIATION", "PILOT"],
        },
        MilNavySurfaceLine => {
            code: "MIL_NAVY_SURFACE",
            label: "Surface Line / Cutter Seamanship & Maritime Operations",
            aliases: ["SURFACE_LINE", "NAVY_LINE"],
        },
        MilNavySubmarine => {
            code: "MIL_NAVY_SUBMARINE",
            label: "Submarine Force — Subsurface Warfare & Sonar (4 yr)",
            aliases: ["SUBMARINE", "SUB_FORCE"],
        },
        MilNavyNuclearPower => {
            code: "MIL_NAVY_NUCLEAR",
            label: "Naval Nuclear Power & Reactor Engineering (4 yr)",
            aliases: ["NUCLEAR_POWER", "NAVY_NUKE"],
        },
        MilAerospaceMaintenanceEng => {
            code: "MIL_AEROSPACE_ENG",
            label: "Aerospace Engineering, Avionics & Launch Systems (4 yr)",
            aliases: ["AEROSPACE_ENG", "AVIONICS"],
        },
        MilSecurityForces => {
            code: "MIL_SECURITY_FORCES",
            label: "Military Police, Security Forces & Investigations (31B/CID, 5811, MA, 3P0/OSI)",
            aliases: ["SECURITY_FORCES", "MILITARY_POLICE", "CID", "NCIS", "OSI"],
        },
        MilMaritimeEnforcementSar => {
            code: "MIL_MARITIME_SAR",
            label: "Maritime Interdiction, Law Enforcement & Search and Rescue",
            aliases: ["MARITIME_SAR", "COAST_GUARD_SAR"],
        },
        MilEodDivingCbrn => {
            code: "MIL_EOD_DIVING_CBRN",
            label: "EOD, Navy Diver & CBRN Defense (89D/74D, 2336, ND/EOD, 3E8)",
            aliases: ["EOD", "NAVY_DIVER", "CBRN"],
        },
        MilLogisticsSupply => {
            code: "MIL_LOGISTICS_SUPPLY",
            label: "Logistics, Quartermaster, Supply & Transport (88M/92Y/90A, 04xx, LS, 2G, SK)",
            aliases: ["LOGISTICS", "QUARTERMASTER", "SUPPLY_CORPS"],
        },
        MilJagLegal => {
            code: "MIL_JAG_LEGAL",
            label: "JAG Legal Corps (Officer: J.D. Req) & Military Paralegal (27A/27D, 4402, 2500/LN, 51J/5J0)",
            aliases: ["JAG", "MIL_LEGAL", "PARALEGAL"],
        },
        MilOrbitalOperations => {
            code: "MIL_ORBITAL_OPS",
            label: "Orbital Warfare, Space Domain Awareness & Satellite Control (4 yr)",
            aliases: ["ORBITAL_OPS", "SATELLITE_OPS"],
        },
        MilSpacecraftFlight => {
            code: "MIL_SPACECRAFT_FLIGHT",
            label: "Spacecraft Helm, Orbital Rendezvous & Zero-G EVA Crew (4 yr)",
            aliases: ["SPACECRAFT_FLIGHT", "ORBITAL_EVA"],
        },
        MilSpecialOperations => {
            code: "MIL_SPECIAL_OPERATIONS",
            label: "Special Operations (Rangers/SF, SEALs, PJ/CCT, Raiders, MSRT, Orbital SOF — 4 yr)",
            aliases: ["SPECIAL_OPERATIONS", "SOF", "SPEC_OPS"],
        },

        // === Unified Security, Law Enforcement, Intelligence & PMC (6 Specialties) ===
        LePatrolDetective => {
            code: "LE_PATROL_DETECTIVE",
            label: "Law Enforcement — Patrol, Detective Bureau & Forensics",
            aliases: ["PATROL_DETECTIVE", "DETECTIVE"],
        },
        LeSwatFederalTactical => {
            code: "LE_SWAT_FEDERAL",
            label: "Law Enforcement — Federal Special Agent (FBI / DAISE) & Tactical SWAT (4-yr Degree Req)",
            aliases: ["SWAT", "FEDERAL_AGENT", "DAISE_TACTICAL"],
        },
        IntelAnalystSigint => {
            code: "INTEL_ANALYST_SIGINT",
            label: "Intelligence — Strategic Analyst, OSINT & Counter-Intel (CIA / NSA / DIA — 4-yr Degree Req)",
            aliases: ["INTEL_ANALYST", "COUNTER_INTEL"],
        },
        IntelClandestineOps => {
            code: "INTEL_CLANDESTINE",
            label: "Intelligence — Clandestine Field Case Officer (CIA DO — 4-yr Degree Req)",
            aliases: ["CLANDESTINE_OPS", "CASE_OFFICER"],
        },
        CorporateSecOpsExecProtection => {
            code: "CORPORATE_SECOPS",
            label: "Corporate SecOps & Executive Protection",
            aliases: ["EXEC_PROTECTION", "SECOPS"],
        },
        PrivateMilitaryContractor => {
            code: "PRIVATE_MILITARY_CONTRACTOR",
            label: "Private Military Contractor (PMC) / Mercenary Unit",
            aliases: ["PMC", "MERCENARY"],
        },
    }
}

/// Military service branch flavor helper for Special Operations & Aviation titles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MilitaryServiceFlavor {
    Army,
    Navy,
    AirForce,
    Marines,
    CoastGuard,
    SpaceForce,
}

impl CareerTermTrack {
    #[must_use]
    pub(crate) const fn military_flavor(self) -> Option<MilitaryServiceFlavor> {
        match self {
            Self::MilitaryArmy => Some(MilitaryServiceFlavor::Army),
            Self::MilitaryNavy => Some(MilitaryServiceFlavor::Navy),
            Self::MilitaryAirForce => Some(MilitaryServiceFlavor::AirForce),
            Self::MilitaryMarines => Some(MilitaryServiceFlavor::Marines),
            Self::MilitaryCoastGuard => Some(MilitaryServiceFlavor::CoastGuard),
            Self::MilitarySpaceForce => Some(MilitaryServiceFlavor::SpaceForce),
            _ => None,
        }
    }

    /// True if this track is one of the 6 Military Service branches.
    #[must_use]
    pub const fn is_military_service(self) -> bool {
        self.military_flavor().is_some()
    }

    /// True if this track is Higher Education or a Professional Med/Law/Vet school.
    #[must_use]
    pub const fn is_higher_education(self) -> bool {
        matches!(
            self,
            Self::UniversityUndergraduate | Self::GraduateSchool | Self::MedicalAndLawProfessional
        )
    }

    /// UI/documentation cluster label for grouping Stage 5 tracks.
    #[must_use]
    pub const fn cluster_label(self) -> &'static str {
        match self {
            Self::UniversityUndergraduate
            | Self::GraduateSchool
            | Self::MedicalAndLawProfessional => "Higher Education & Professional Schools",
            Self::MilitaryArmy
            | Self::MilitaryNavy
            | Self::MilitaryAirForce
            | Self::MilitaryMarines
            | Self::MilitaryCoastGuard
            | Self::MilitarySpaceForce => "Military Services (6 Branches)",
            Self::SecurityEnforcementIntelligence => {
                "Security, Law Enforcement, Intelligence & PMC"
            }
            Self::CorporateManagementFinancePolicy
            | Self::JournalismMediaPerformingArts
            | Self::GrassrootsActivismHumanitarianNgo
            | Self::CybersecurityAiRedTeaming
            | Self::OrganizedCrimeCartelSyndicate
            | Self::BlueCollarTradesMerchantMarine
            | Self::RuralAgrarianFrontierRanger => {
                "Corporate, Civic, Cyber, Trades, Rural & Underworld"
            }
        }
    }

    /// Valid [`MilitaryServiceGrade`] options for this track (`&[]` for civilian/LE/intel/higher-ed tracks).
    #[must_use]
    pub const fn available_service_grades(self) -> &'static [MilitaryServiceGrade] {
        use MilitaryServiceGrade::*;
        match self {
            Self::MilitaryArmy
            | Self::MilitaryNavy
            | Self::MilitaryMarines
            | Self::MilitaryCoastGuard => &[EnlistedNco, WarrantOfficer, CommissionedOfficer],
            Self::MilitaryAirForce | Self::MilitarySpaceForce => {
                &[EnlistedNco, CommissionedOfficer]
            }
            _ => &[],
        }
    }

    /// Resolves `requested` against `self.available_service_grades()`, defaulting to [`MilitaryServiceGrade::EnlistedNco`].
    #[must_use]
    pub fn resolve_service_grade(
        self,
        requested: Option<MilitaryServiceGrade>,
    ) -> Option<MilitaryServiceGrade> {
        let valid = self.available_service_grades();
        if valid.is_empty() {
            return None;
        }
        match requested {
            Some(g) if valid.contains(&g) => Some(g),
            _ => Some(valid[0]),
        }
    }

    /// Valid [`CareerSpecialty`] choices for `(self, grade)` (`docs/ttrpg/03-character/lifepaths_and_economy.md` §1.6).
    #[must_use]
    pub fn available_specialties_for_grade(
        self,
        grade: Option<MilitaryServiceGrade>,
    ) -> &'static [CareerSpecialty] {
        use CareerSpecialty::*;
        use MilitaryServiceGrade::*;
        let resolved_grade = self.resolve_service_grade(grade);
        match (self, resolved_grade) {
            (Self::MilitaryArmy, Some(WarrantOfficer)) => &[
                MilAviation,
                MilCombatArms,
                MilArtilleryFireSupport,
                MilCombatEngineering,
                MilMechanicsOrdnance,
                MilSigintEwCyber,
                MilHumintCiPsyops,
                MilSecurityForces,
                MilLogisticsSupply,
                MilSpecialOperations,
            ],
            (Self::MilitaryArmy, _) => &[
                MilCombatArms,
                MilArtilleryFireSupport,
                MilCombatEngineering,
                MilMechanicsOrdnance,
                MilSigintEwCyber,
                MilHumintCiPsyops,
                MilMedicalCorps,
                MilAviation,
                MilSecurityForces,
                MilEodDivingCbrn,
                MilLogisticsSupply,
                MilJagLegal,
                MilSpecialOperations,
            ],
            (Self::MilitaryMarines, Some(WarrantOfficer)) => &[
                MilCombatArms,
                MilArtilleryFireSupport,
                MilCombatEngineering,
                MilMechanicsOrdnance,
                MilSigintEwCyber,
                MilHumintCiPsyops,
                MilAviation,
                MilSecurityForces,
                MilEodDivingCbrn,
                MilLogisticsSupply,
            ],
            (Self::MilitaryMarines, Some(CommissionedOfficer)) => &[
                MilCombatArms,
                MilArtilleryFireSupport,
                MilCombatEngineering,
                MilSigintEwCyber,
                MilHumintCiPsyops,
                MilAviation,
                MilSecurityForces,
                MilLogisticsSupply,
                MilJagLegal,
                MilSpecialOperations,
            ],
            // Marine Corps has NO organic medical MOS/officers (supported by Navy Hospital Corpsmen)
            (Self::MilitaryMarines, _) => &[
                MilCombatArms,
                MilArtilleryFireSupport,
                MilCombatEngineering,
                MilMechanicsOrdnance,
                MilSigintEwCyber,
                MilHumintCiPsyops,
                MilAviation,
                MilSecurityForces,
                MilEodDivingCbrn,
                MilLogisticsSupply,
                MilJagLegal,
                MilSpecialOperations,
            ],
            (Self::MilitaryNavy, Some(WarrantOfficer)) => &[
                MilNavySurfaceLine,
                MilNavySubmarine,
                MilNavyNuclearPower,
                MilMechanicsOrdnance,
                MilSigintEwCyber,
                MilAviation,
                MilSecurityForces,
                MilEodDivingCbrn,
                MilLogisticsSupply,
                MilSpecialOperations,
            ],
            (Self::MilitaryNavy, _) => &[
                MilNavySurfaceLine,
                MilNavySubmarine,
                MilNavyNuclearPower,
                MilMechanicsOrdnance,
                MilSigintEwCyber,
                MilHumintCiPsyops,
                MilMedicalCorps,
                MilAviation,
                MilSecurityForces,
                MilEodDivingCbrn,
                MilLogisticsSupply,
                MilJagLegal,
                MilSpecialOperations,
            ],
            (Self::MilitaryCoastGuard, Some(WarrantOfficer)) => &[
                MilMaritimeEnforcementSar,
                MilNavySurfaceLine,
                MilMechanicsOrdnance,
                MilAviation,
                MilSigintEwCyber,
                MilSecurityForces,
                MilLogisticsSupply,
            ],
            (Self::MilitaryCoastGuard, Some(CommissionedOfficer)) => &[
                MilMaritimeEnforcementSar,
                MilNavySurfaceLine,
                MilMechanicsOrdnance,
                MilAviation,
                MilSigintEwCyber,
                MilLogisticsSupply,
                MilJagLegal,
                MilSpecialOperations,
            ],
            (Self::MilitaryCoastGuard, _) => &[
                MilMaritimeEnforcementSar,
                MilNavySurfaceLine,
                MilMechanicsOrdnance,
                MilAviation,
                MilSigintEwCyber,
                MilMedicalCorps,
                MilLogisticsSupply,
                MilSpecialOperations,
            ],
            (Self::MilitaryAirForce, Some(CommissionedOfficer)) => &[
                MilAviation,
                MilSigintEwCyber,
                MilHumintCiPsyops,
                MilAerospaceMaintenanceEng,
                MilSecurityForces,
                MilMedicalCorps,
                MilLogisticsSupply,
                MilJagLegal,
                MilSpecialOperations,
            ],
            (Self::MilitaryAirForce, _) => &[
                MilAviation,
                MilSigintEwCyber,
                MilHumintCiPsyops,
                MilAerospaceMaintenanceEng,
                MilMechanicsOrdnance,
                MilSecurityForces,
                MilMedicalCorps,
                MilEodDivingCbrn,
                MilLogisticsSupply,
                MilJagLegal,
                MilSpecialOperations,
            ],
            (Self::MilitarySpaceForce, _) => &[
                MilOrbitalOperations,
                MilSigintEwCyber,
                MilAerospaceMaintenanceEng,
                MilSpacecraftFlight,
                MilSpecialOperations,
            ],
            _ => self.available_specialties(),
        }
    }

    /// Valid [`CareerSpecialty`] choices for this track (`&[]` for un-split Cluster D tracks).
    #[must_use]
    pub const fn available_specialties(self) -> &'static [CareerSpecialty] {
        use CareerSpecialty::*;
        match self {
            Self::UniversityUndergraduate => &[
                StemEngineeringHardScience,
                PreMedLifeSciences,
                PreLawPoliticalScience,
                HumanitiesPhilosophyArts,
                AgricultureForestryVetSci,
                EconomicsBusinessPolicy,
            ],
            Self::GraduateSchool => &[
                MastersStemApplied,
                MastersHumanitiesPolicyMba,
                DoctoralPhdStem,
                DoctoralPhdHumanitiesSocial,
            ],
            Self::MedicalAndLawProfessional => &[
                MedicalSchoolMd,
                MedicalInternshipResidency,
                LawSchoolJdClerkship,
                VeterinarySchoolDvm,
            ],
            Self::MilitaryArmy => &[
                MilCombatArms,
                MilArtilleryFireSupport,
                MilCombatEngineering,
                MilMechanicsOrdnance,
                MilSigintEwCyber,
                MilHumintCiPsyops,
                MilMedicalCorps,
                MilAviation,
                MilSecurityForces,
                MilEodDivingCbrn,
                MilLogisticsSupply,
                MilJagLegal,
                MilSpecialOperations,
            ],
            Self::MilitaryMarines => &[
                MilCombatArms,
                MilArtilleryFireSupport,
                MilCombatEngineering,
                MilMechanicsOrdnance,
                MilSigintEwCyber,
                MilHumintCiPsyops,
                MilAviation,
                MilSecurityForces,
                MilEodDivingCbrn,
                MilLogisticsSupply,
                MilJagLegal,
                MilSpecialOperations,
            ],
            Self::MilitaryNavy => &[
                MilNavySurfaceLine,
                MilNavySubmarine,
                MilNavyNuclearPower,
                MilMechanicsOrdnance,
                MilSigintEwCyber,
                MilHumintCiPsyops,
                MilMedicalCorps,
                MilAviation,
                MilSecurityForces,
                MilEodDivingCbrn,
                MilLogisticsSupply,
                MilJagLegal,
                MilSpecialOperations,
            ],
            Self::MilitaryAirForce => &[
                MilAviation,
                MilSigintEwCyber,
                MilHumintCiPsyops,
                MilAerospaceMaintenanceEng,
                MilMechanicsOrdnance,
                MilSecurityForces,
                MilMedicalCorps,
                MilEodDivingCbrn,
                MilLogisticsSupply,
                MilJagLegal,
                MilSpecialOperations,
            ],
            Self::MilitaryCoastGuard => &[
                MilMaritimeEnforcementSar,
                MilNavySurfaceLine,
                MilMechanicsOrdnance,
                MilAviation,
                MilSigintEwCyber,
                MilMedicalCorps,
                MilLogisticsSupply,
                MilSpecialOperations,
            ],
            Self::MilitarySpaceForce => &[
                MilOrbitalOperations,
                MilSigintEwCyber,
                MilAerospaceMaintenanceEng,
                MilSpacecraftFlight,
                MilSpecialOperations,
            ],
            Self::SecurityEnforcementIntelligence => &[
                LePatrolDetective,
                LeSwatFederalTactical,
                IntelAnalystSigint,
                IntelClandestineOps,
                CorporateSecOpsExecProtection,
                PrivateMilitaryContractor,
            ],
            Self::CorporateManagementFinancePolicy
            | Self::JournalismMediaPerformingArts
            | Self::GrassrootsActivismHumanitarianNgo
            | Self::CybersecurityAiRedTeaming
            | Self::OrganizedCrimeCartelSyndicate
            | Self::BlueCollarTradesMerchantMarine
            | Self::RuralAgrarianFrontierRanger => &[],
        }
    }

    /// Default [`CareerSpecialty`] for tracks with sub-branches.
    #[must_use]
    pub const fn default_specialty(self) -> Option<CareerSpecialty> {
        let specs = self.available_specialties();
        if specs.is_empty() {
            None
        } else {
            Some(specs[0])
        }
    }

    /// Resolves `requested` against `self.available_specialties_for_grade(grade)`, falling back to grade default.
    #[must_use]
    pub fn resolve_specialty_for_grade(
        self,
        grade: Option<MilitaryServiceGrade>,
        requested: Option<CareerSpecialty>,
    ) -> Option<CareerSpecialty> {
        let valid = self.available_specialties_for_grade(grade);
        if valid.is_empty() {
            return None;
        }
        match requested {
            Some(s) if valid.contains(&s) => Some(s),
            _ => Some(valid[0]),
        }
    }

    /// Resolves `requested` against `self.available_specialties()`, falling back to `self.default_specialty()`.
    #[must_use]
    pub fn resolve_specialty(self, requested: Option<CareerSpecialty>) -> Option<CareerSpecialty> {
        self.resolve_specialty_for_grade(self.resolve_service_grade(None), requested)
    }

    /// Variable or fixed term-duration policy for `(self, grade, specialty)`.
    #[must_use]
    pub fn term_duration_policy_for_grade(
        self,
        grade: Option<MilitaryServiceGrade>,
        spec: Option<CareerSpecialty>,
    ) -> TermDurationPolicy {
        let resolved_grade = self.resolve_service_grade(grade);
        let resolved = self.resolve_specialty_for_grade(resolved_grade, spec);
        if self.is_military_service()
            && resolved_grade == Some(MilitaryServiceGrade::CommissionedOfficer)
        {
            return TermDurationPolicy::Fixed(4);
        }
        match self {
            Self::UniversityUndergraduate => TermDurationPolicy::Fixed(4),
            Self::GraduateSchool => TermDurationPolicy::Fixed(2),
            Self::MedicalAndLawProfessional => TermDurationPolicy::Fixed(4),
            _ => match resolved {
                Some(
                    CareerSpecialty::MilSigintEwCyber
                    | CareerSpecialty::MilHumintCiPsyops
                    | CareerSpecialty::MilAviation
                    | CareerSpecialty::MilNavySubmarine
                    | CareerSpecialty::MilNavyNuclearPower
                    | CareerSpecialty::MilAerospaceMaintenanceEng
                    | CareerSpecialty::MilEodDivingCbrn
                    | CareerSpecialty::MilOrbitalOperations
                    | CareerSpecialty::MilSpacecraftFlight
                    | CareerSpecialty::MilSpecialOperations
                    | CareerSpecialty::LeSwatFederalTactical
                    | CareerSpecialty::IntelAnalystSigint
                    | CareerSpecialty::IntelClandestineOps,
                ) => TermDurationPolicy::Fixed(4),
                Some(CareerSpecialty::PrivateMilitaryContractor) => {
                    TermDurationPolicy::Flexible2Or4 { default_years: 2 }
                }
                _ => TermDurationPolicy::Flexible2Or4 { default_years: 4 },
            },
        }
    }

    /// Variable or fixed term-duration policy for `(self, specialty)` (default grade).
    #[must_use]
    pub fn term_duration_policy_for(self, spec: Option<CareerSpecialty>) -> TermDurationPolicy {
        self.term_duration_policy_for_grade(self.resolve_service_grade(None), spec)
    }
}

/// `[Access]` tags granted for `(track, specialty)`.
#[must_use]
pub(crate) fn granted_access_tags_for_track_specialty(
    track: CareerTermTrack,
    spec: Option<CareerSpecialty>,
) -> &'static [SkillAccessTier] {
    let resolved = track.resolve_specialty(spec);
    match track {
        CareerTermTrack::UniversityUndergraduate
        | CareerTermTrack::GraduateSchool
        | CareerTermTrack::MedicalAndLawProfessional
        | CareerTermTrack::CorporateManagementFinancePolicy => &[
            SkillAccessTier::Academic,
            SkillAccessTier::VocationalLicensed,
        ],
        CareerTermTrack::MilitaryArmy
        | CareerTermTrack::MilitaryNavy
        | CareerTermTrack::MilitaryAirForce
        | CareerTermTrack::MilitaryMarines
        | CareerTermTrack::MilitaryCoastGuard
        | CareerTermTrack::MilitarySpaceForce => match resolved {
            Some(CareerSpecialty::MilJagLegal | CareerSpecialty::MilMedicalCorps) => &[
                SkillAccessTier::Restricted,
                SkillAccessTier::Academic,
                SkillAccessTier::VocationalLicensed,
            ],
            _ => &[
                SkillAccessTier::Restricted,
                SkillAccessTier::VocationalLicensed,
            ],
        },
        CareerTermTrack::SecurityEnforcementIntelligence => match resolved {
            Some(CareerSpecialty::IntelClandestineOps) => &[
                SkillAccessTier::Restricted,
                SkillAccessTier::Illicit,
                SkillAccessTier::VocationalLicensed,
            ],
            _ => &[
                SkillAccessTier::Restricted,
                SkillAccessTier::VocationalLicensed,
            ],
        },
        CareerTermTrack::CybersecurityAiRedTeaming => &[
            SkillAccessTier::VocationalLicensed,
            SkillAccessTier::Illicit,
        ],
        CareerTermTrack::OrganizedCrimeCartelSyndicate => &[SkillAccessTier::Illicit],
        CareerTermTrack::JournalismMediaPerformingArts
        | CareerTermTrack::GrassrootsActivismHumanitarianNgo
        | CareerTermTrack::BlueCollarTradesMerchantMarine
        | CareerTermTrack::RuralAgrarianFrontierRanger => &[SkillAccessTier::VocationalLicensed],
    }
}

/// Socio-economic profile for `(track, specialty)`.
#[must_use]
pub(crate) fn economic_profile_for_track_specialty(
    track: CareerTermTrack,
    spec: Option<CareerSpecialty>,
) -> CareerEconomicProfile {
    let resolved = track.resolve_specialty(spec);
    match (track, resolved) {
        (CareerTermTrack::UniversityUndergraduate, Some(CareerSpecialty::PreMedLifeSciences)) => {
            CareerEconomicProfile {
                requires_tuition_wealth_min: Some(6),
                high_status_institutional: false,
                requires_clean_clearance: false,
                underworld_or_grassroots: false,
                target_wealth_tier: 5,
                target_institutional_status: 6,
                street_cred_gain: 0,
                heat_gain: 0,
                contact_role: "Pre-Med Advisor / Teaching Lab PI",
                base_contact_reach: 2,
            }
        }
        (
            CareerTermTrack::UniversityUndergraduate,
            Some(
                CareerSpecialty::PreLawPoliticalScience | CareerSpecialty::HumanitiesPhilosophyArts,
            ),
        ) => CareerEconomicProfile {
            requires_tuition_wealth_min: Some(6),
            high_status_institutional: true,
            requires_clean_clearance: false,
            underworld_or_grassroots: false,
            target_wealth_tier: 5,
            target_institutional_status: 7,
            street_cred_gain: 0,
            heat_gain: 0,
            contact_role: "Policy Fellow / Ethics Seminar Chair",
            base_contact_reach: 2,
        },
        (
            CareerTermTrack::UniversityUndergraduate,
            Some(CareerSpecialty::AgricultureForestryVetSci),
        ) => CareerEconomicProfile {
            requires_tuition_wealth_min: Some(5),
            high_status_institutional: false,
            requires_clean_clearance: false,
            underworld_or_grassroots: false,
            target_wealth_tier: 5,
            target_institutional_status: 5,
            street_cred_gain: 1,
            heat_gain: 0,
            contact_role: "Extension Agronomist / Forestry Station Lead",
            base_contact_reach: 2,
        },
        (
            CareerTermTrack::UniversityUndergraduate,
            Some(CareerSpecialty::EconomicsBusinessPolicy),
        ) => CareerEconomicProfile {
            requires_tuition_wealth_min: Some(6),
            high_status_institutional: true,
            requires_clean_clearance: false,
            underworld_or_grassroots: false,
            target_wealth_tier: 6,
            target_institutional_status: 7,
            street_cred_gain: 0,
            heat_gain: 0,
            contact_role: "Policy Think-Tank Mentor / Economics Chair",
            base_contact_reach: 2,
        },
        (CareerTermTrack::UniversityUndergraduate, _) => CareerEconomicProfile {
            requires_tuition_wealth_min: Some(6),
            high_status_institutional: false,
            requires_clean_clearance: false,
            underworld_or_grassroots: false,
            target_wealth_tier: 6,
            target_institutional_status: 6,
            street_cred_gain: 0,
            heat_gain: 0,
            contact_role: "Faculty Lab Advisor / Tech Incubator Alum",
            base_contact_reach: 2,
        },
        (
            CareerTermTrack::GraduateSchool,
            Some(CareerSpecialty::DoctoralPhdStem | CareerSpecialty::DoctoralPhdHumanitiesSocial),
        ) => CareerEconomicProfile {
            requires_tuition_wealth_min: Some(5),
            high_status_institutional: true,
            requires_clean_clearance: false,
            underworld_or_grassroots: false,
            target_wealth_tier: 6,
            target_institutional_status: 7,
            street_cred_gain: 0,
            heat_gain: 0,
            contact_role: "Doctoral Advisor / Grant Review Chair",
            base_contact_reach: 3,
        },
        (CareerTermTrack::GraduateSchool, _) => CareerEconomicProfile {
            requires_tuition_wealth_min: Some(6),
            high_status_institutional: true,
            requires_clean_clearance: false,
            underworld_or_grassroots: false,
            target_wealth_tier: 6,
            target_institutional_status: 7,
            street_cred_gain: 0,
            heat_gain: 0,
            contact_role: "Graduate Thesis Advisor / Industry Cohort Peer",
            base_contact_reach: 2,
        },
        (
            CareerTermTrack::MedicalAndLawProfessional,
            Some(CareerSpecialty::LawSchoolJdClerkship),
        ) => CareerEconomicProfile {
            requires_tuition_wealth_min: Some(7),
            high_status_institutional: true,
            requires_clean_clearance: true,
            underworld_or_grassroots: false,
            target_wealth_tier: 7,
            target_institutional_status: 8,
            street_cred_gain: 0,
            heat_gain: 0,
            contact_role: "Appellate Judge / Senior Litigation Partner",
            base_contact_reach: 3,
        },
        (
            CareerTermTrack::MedicalAndLawProfessional,
            Some(CareerSpecialty::VeterinarySchoolDvm),
        ) => CareerEconomicProfile {
            requires_tuition_wealth_min: Some(6),
            high_status_institutional: true,
            requires_clean_clearance: false,
            underworld_or_grassroots: false,
            target_wealth_tier: 6,
            target_institutional_status: 6,
            street_cred_gain: 0,
            heat_gain: 0,
            contact_role: "Regional Veterinary Surgeon / Biosecurity Officer",
            base_contact_reach: 2,
        },
        (CareerTermTrack::MedicalAndLawProfessional, _) => CareerEconomicProfile {
            requires_tuition_wealth_min: Some(7),
            high_status_institutional: true,
            requires_clean_clearance: true,
            underworld_or_grassroots: false,
            target_wealth_tier: 7,
            target_institutional_status: 7,
            street_cred_gain: 0,
            heat_gain: 0,
            contact_role: "Attending Trauma Surgeon / Hospital Chief",
            base_contact_reach: 3,
        },
        (t, Some(CareerSpecialty::MilSpecialOperations)) if t.is_military_service() => {
            CareerEconomicProfile {
                requires_tuition_wealth_min: None,
                high_status_institutional: true,
                requires_clean_clearance: true,
                underworld_or_grassroots: false,
                target_wealth_tier: 6,
                target_institutional_status: 7,
                street_cred_gain: 1,
                heat_gain: 0,
                contact_role: "JSOC Operations Warrant / Special Warfare Handler",
                base_contact_reach: 3,
            }
        }
        (
            t,
            Some(
                CareerSpecialty::MilAviation
                | CareerSpecialty::MilNavyNuclearPower
                | CareerSpecialty::MilNavySubmarine
                | CareerSpecialty::MilOrbitalOperations
                | CareerSpecialty::MilSpacecraftFlight,
            ),
        ) if t.is_military_service() => CareerEconomicProfile {
            requires_tuition_wealth_min: None,
            high_status_institutional: true,
            requires_clean_clearance: true,
            underworld_or_grassroots: false,
            target_wealth_tier: 6,
            target_institutional_status: 7,
            street_cred_gain: 0,
            heat_gain: 0,
            contact_role: match resolved {
                Some(CareerSpecialty::MilNavyNuclearPower | CareerSpecialty::MilNavySubmarine) => {
                    "Submarine Chief of the Boat / Naval Reactor Inspector"
                }
                Some(
                    CareerSpecialty::MilOrbitalOperations | CareerSpecialty::MilSpacecraftFlight,
                ) => "Space Operations Flight Director / Orbital Wing Lead",
                _ => "Squadron Flight Lead / Wing Maintenance Chief",
            },
            base_contact_reach: 3,
        },
        (t, Some(CareerSpecialty::MilJagLegal | CareerSpecialty::MilMedicalCorps))
            if t.is_military_service() =>
        {
            CareerEconomicProfile {
                requires_tuition_wealth_min: None,
                high_status_institutional: true,
                requires_clean_clearance: true,
                underworld_or_grassroots: false,
                target_wealth_tier: 6,
                target_institutional_status: 7,
                street_cred_gain: 0,
                heat_gain: 0,
                contact_role: match resolved {
                    Some(CareerSpecialty::MilJagLegal) => {
                        "JAG Staff Judge Advocate / Military Tribunal Counsel"
                    }
                    _ if t == CareerTermTrack::MilitaryNavy => {
                        "Senior Chief Hospital Corpsman (HMCS / FMF) / Fleet Surgeon"
                    }
                    _ => "Brigade Medical Chief / Combat Trauma Instructor",
                },
                base_contact_reach: 3,
            }
        }
        (t, Some(CareerSpecialty::MilHumintCiPsyops | CareerSpecialty::MilEodDivingCbrn))
            if t.is_military_service() =>
        {
            CareerEconomicProfile {
                requires_tuition_wealth_min: None,
                high_status_institutional: true,
                requires_clean_clearance: true,
                underworld_or_grassroots: false,
                target_wealth_tier: 6,
                target_institutional_status: 7,
                street_cred_gain: 1,
                heat_gain: 0,
                contact_role: match resolved {
                    Some(CareerSpecialty::MilHumintCiPsyops) => {
                        "Counter-Intelligence Case Officer / HUMINT Handler"
                    }
                    _ if t == CareerTermTrack::MilitaryNavy => {
                        "Master Navy Diver / EOD Mobile Unit Chief"
                    }
                    _ => "EOD / CBRN Response Team Lead",
                },
                base_contact_reach: 3,
            }
        }
        (t, Some(CareerSpecialty::MilLogisticsSupply | CareerSpecialty::MilMechanicsOrdnance))
            if t.is_military_service() =>
        {
            CareerEconomicProfile {
                requires_tuition_wealth_min: None,
                high_status_institutional: false,
                requires_clean_clearance: true,
                underworld_or_grassroots: false,
                target_wealth_tier: 5,
                target_institutional_status: 6,
                street_cred_gain: 1,
                heat_gain: 0,
                contact_role: match resolved {
                    Some(CareerSpecialty::MilMechanicsOrdnance) => {
                        "Motor Pool Chief / Ordnance Armorer Warrant"
                    }
                    _ => "Battalion Quartermaster / Supply Corps Logistician",
                },
                base_contact_reach: 3,
            }
        }
        (t, _) if t.is_military_service() => CareerEconomicProfile {
            requires_tuition_wealth_min: None,
            high_status_institutional: false,
            requires_clean_clearance: true,
            underworld_or_grassroots: false,
            target_wealth_tier: 5,
            target_institutional_status: 6,
            street_cred_gain: 1,
            heat_gain: 0,
            contact_role: match t {
                CareerTermTrack::MilitaryNavy => "Chief Petty Officer / Fleet Quartermaster",
                CareerTermTrack::MilitaryAirForce => "Flight Chief / Air Logistics Dispatcher",
                CareerTermTrack::MilitaryMarines => "Gunnery Sergeant / MEU Armorer",
                CareerTermTrack::MilitaryCoastGuard => {
                    "Cutter Boatswain's Mate / Maritime SAR Coordinator"
                }
                CareerTermTrack::MilitarySpaceForce => {
                    "Telemetry Watch Officer / Launch Systems Lead"
                }
                _ => "Platoon Sergeant / Arms Quartermaster",
            },
            base_contact_reach: 2,
        },
        (
            CareerTermTrack::SecurityEnforcementIntelligence,
            Some(CareerSpecialty::LePatrolDetective | CareerSpecialty::LeSwatFederalTactical),
        ) => CareerEconomicProfile {
            requires_tuition_wealth_min: None,
            high_status_institutional: true,
            requires_clean_clearance: true,
            underworld_or_grassroots: false,
            target_wealth_tier: 5,
            target_institutional_status: 7,
            street_cred_gain: 0,
            heat_gain: 0,
            contact_role: "Precinct Detective / Forensic Lab Supervisor",
            base_contact_reach: 2,
        },
        (
            CareerTermTrack::SecurityEnforcementIntelligence,
            Some(CareerSpecialty::IntelAnalystSigint | CareerSpecialty::IntelClandestineOps),
        ) => CareerEconomicProfile {
            requires_tuition_wealth_min: None,
            high_status_institutional: true,
            requires_clean_clearance: true,
            underworld_or_grassroots: false,
            target_wealth_tier: 6,
            target_institutional_status: 8,
            street_cred_gain: 1,
            heat_gain: 0,
            contact_role: "Desk Handler / Signals Station Liaison",
            base_contact_reach: 3,
        },
        (
            CareerTermTrack::SecurityEnforcementIntelligence,
            Some(CareerSpecialty::CorporateSecOpsExecProtection),
        ) => CareerEconomicProfile {
            requires_tuition_wealth_min: None,
            high_status_institutional: true,
            requires_clean_clearance: true,
            underworld_or_grassroots: false,
            target_wealth_tier: 7,
            target_institutional_status: 7,
            street_cred_gain: 0,
            heat_gain: 0,
            contact_role: "SecOps Watch Commander / Executive Security Director",
            base_contact_reach: 3,
        },
        (
            CareerTermTrack::SecurityEnforcementIntelligence,
            Some(CareerSpecialty::PrivateMilitaryContractor),
        ) => CareerEconomicProfile {
            requires_tuition_wealth_min: None,
            high_status_institutional: false,
            requires_clean_clearance: true,
            underworld_or_grassroots: false,
            target_wealth_tier: 7,
            target_institutional_status: 5,
            street_cred_gain: 1,
            heat_gain: 0,
            contact_role: "PMC Contract Broker / Overseas Armory Logistician",
            base_contact_reach: 3,
        },
        (CareerTermTrack::CorporateManagementFinancePolicy, _) => CareerEconomicProfile {
            requires_tuition_wealth_min: Some(6),
            high_status_institutional: true,
            requires_clean_clearance: false,
            underworld_or_grassroots: false,
            target_wealth_tier: 8,
            target_institutional_status: 8,
            street_cred_gain: 0,
            heat_gain: 0,
            contact_role: "Corporate VP / Regulatory Lobbyist",
            base_contact_reach: 3,
        },
        (CareerTermTrack::JournalismMediaPerformingArts, _) => CareerEconomicProfile {
            requires_tuition_wealth_min: None,
            high_status_institutional: false,
            requires_clean_clearance: false,
            underworld_or_grassroots: true,
            target_wealth_tier: 5,
            target_institutional_status: 5,
            street_cred_gain: 1,
            heat_gain: 0,
            contact_role: "Investigative Editor / Producer",
            base_contact_reach: 2,
        },
        (CareerTermTrack::GrassrootsActivismHumanitarianNgo, _) => CareerEconomicProfile {
            requires_tuition_wealth_min: None,
            high_status_institutional: false,
            requires_clean_clearance: false,
            underworld_or_grassroots: true,
            target_wealth_tier: 4,
            target_institutional_status: 4,
            street_cred_gain: 2,
            heat_gain: 0,
            contact_role: "Mutual-Aid Director / Union Organizer",
            base_contact_reach: 2,
        },
        (CareerTermTrack::CybersecurityAiRedTeaming, _) => CareerEconomicProfile {
            requires_tuition_wealth_min: None,
            high_status_institutional: false,
            requires_clean_clearance: false,
            underworld_or_grassroots: true,
            target_wealth_tier: 6,
            target_institutional_status: 5,
            street_cred_gain: 1,
            heat_gain: 0,
            contact_role: "Zero-Day Broker / Red-Team Lead",
            base_contact_reach: 2,
        },
        (CareerTermTrack::OrganizedCrimeCartelSyndicate, _) => CareerEconomicProfile {
            requires_tuition_wealth_min: None,
            high_status_institutional: false,
            requires_clean_clearance: false,
            underworld_or_grassroots: true,
            target_wealth_tier: 6,
            target_institutional_status: 2,
            street_cred_gain: 2,
            heat_gain: 1,
            contact_role: "Syndicate Fixer / Quartermaster",
            base_contact_reach: 2,
        },
        (CareerTermTrack::BlueCollarTradesMerchantMarine, _) => CareerEconomicProfile {
            requires_tuition_wealth_min: None,
            high_status_institutional: false,
            requires_clean_clearance: false,
            underworld_or_grassroots: false,
            target_wealth_tier: 5,
            target_institutional_status: 4,
            street_cred_gain: 1,
            heat_gain: 0,
            contact_role: "Port Master / Union Master Machinist",
            base_contact_reach: 2,
        },
        _ => CareerEconomicProfile {
            requires_tuition_wealth_min: None,
            high_status_institutional: false,
            requires_clean_clearance: false,
            underworld_or_grassroots: true,
            target_wealth_tier: 4,
            target_institutional_status: 4,
            street_cred_gain: 1,
            heat_gain: 0,
            contact_role: "County Warden / Frontier Bush Pilot",
            base_contact_reach: 2,
        },
    }
}

/// Role title for `(track, service_grade, specialty, echelon)`.
#[must_use]
pub(crate) fn echelon_role_title_for_track_grade_specialty(
    track: CareerTermTrack,
    grade: Option<MilitaryServiceGrade>,
    spec: Option<CareerSpecialty>,
    echelon: CareerEchelonTier,
) -> &'static str {
    use CareerEchelonTier::{EntryRank, MidSpecialist, SeniorLeadership};
    use CareerSpecialty::*;
    use MilitaryServiceGrade::*;
    let resolved_grade = track.resolve_service_grade(grade);
    let resolved = track.resolve_specialty_for_grade(resolved_grade, spec);
    if track.is_military_service() {
        return match (track, resolved_grade, resolved, echelon) {
            (_, Some(EnlistedNco), Some(MilSpecialOperations), EntryRank) => match track {
                CareerTermTrack::MilitaryNavy => "SEAL / SWCC Operator (SO / SB)",
                CareerTermTrack::MilitaryAirForce => "Pararescue (PJ) / Combat Controller (CCT)",
                CareerTermTrack::MilitaryMarines => "Marine Raider / Recon (0321 / 0372)",
                CareerTermTrack::MilitaryCoastGuard => "MSRT Operator (ME-MSRT)",
                CareerTermTrack::MilitarySpaceForce => "Orbital Special Tactics Specialist",
                _ => "Special Forces / Ranger NCO (18B/18C/18D/18E)",
            },
            (_, Some(EnlistedNco), Some(MilSpecialOperations), MidSpecialist) => match track {
                CareerTermTrack::MilitaryNavy => "Chief Special Warfare Operator (SOC)",
                CareerTermTrack::MilitaryAirForce => "Special Tactics Team Sergeant",
                CareerTermTrack::MilitaryMarines => "MARSOC Critical Skills Team Chief",
                CareerTermTrack::MilitaryCoastGuard => "MSRT Direct Action Petty Officer",
                CareerTermTrack::MilitarySpaceForce => "Orbital SOF NCO Lead",
                _ => "Special Forces ODA Team Sergeant (E-7/E-8)",
            },
            (_, Some(EnlistedNco), Some(MilSpecialOperations), SeniorLeadership) => {
                "SOF Senior Enlisted Advisor / Command Master Chief"
            }
            (_, Some(WarrantOfficer), Some(MilSpecialOperations), _) => {
                "SOF Warrant Officer (180A / 715X Assistant Detachment Commander)"
            }
            (_, Some(CommissionedOfficer), Some(MilSpecialOperations), EntryRank) => {
                "SOF Troop / ODA Commander (O-3)"
            }
            (_, Some(CommissionedOfficer), Some(MilSpecialOperations), _) => {
                "Special Operations Task Unit / Squadron Commander"
            }

            (
                CareerTermTrack::MilitaryNavy,
                Some(EnlistedNco),
                Some(MilMedicalCorps),
                EntryRank,
            ) => "Hospital Corpsman HM3 / FMF 8404 (Green-Side w/ Marines)",
            (
                CareerTermTrack::MilitaryNavy,
                Some(EnlistedNco),
                Some(MilMedicalCorps),
                MidSpecialist,
            ) => "HM1 / Special Amphibious Reconnaissance Corpsman (8427 SARC)",
            (
                CareerTermTrack::MilitaryNavy,
                Some(EnlistedNco),
                Some(MilMedicalCorps),
                SeniorLeadership,
            ) => "Senior Chief Hospital Corpsman (HMCS / Independent Duty)",
            (
                CareerTermTrack::MilitaryArmy,
                Some(EnlistedNco),
                Some(MilMedicalCorps),
                EntryRank,
            ) => "Combat Medic Specialist (68W)",
            (
                CareerTermTrack::MilitaryArmy,
                Some(EnlistedNco),
                Some(MilMedicalCorps),
                MidSpecialist,
            ) => "Senior Flight / Evacuation Medic NCO (68W F2)",
            (
                CareerTermTrack::MilitaryArmy,
                Some(EnlistedNco),
                Some(MilMedicalCorps),
                SeniorLeadership,
            ) => "Brigade Medical Sergeant First Class (68W)",
            (CareerTermTrack::MilitaryAirForce, Some(EnlistedNco), Some(MilMedicalCorps), _) => {
                "Aerospace Medical Service Craftsman (4N0X1)"
            }
            (CareerTermTrack::MilitaryCoastGuard, Some(EnlistedNco), Some(MilMedicalCorps), _) => {
                "Health Services Technician (HS / Independent Duty)"
            }
            (_, Some(CommissionedOfficer), Some(MilMedicalCorps), EntryRank) => {
                "Medical Corps Physician (O-3 M.D. — 61N / 2100 / 44X)"
            }
            (_, Some(CommissionedOfficer), Some(MilMedicalCorps), MidSpecialist) => {
                "Field Trauma Surgeon / Flight Surgeon (O-4 M.D.)"
            }
            (_, Some(CommissionedOfficer), Some(MilMedicalCorps), SeniorLeadership) => {
                "Fleet / Brigade Chief Medical Officer (O-5/O-6 M.D.)"
            }

            (CareerTermTrack::MilitaryCoastGuard, Some(EnlistedNco), Some(MilAviation), _) => {
                "Aviation Survival Technician / Rescue Swimmer (AST / AMT)"
            }
            (_, Some(EnlistedNco), Some(MilAviation), EntryRank) => {
                "Aviation Mechanic / Crew Chief Apprentice (15T / AD / 60xx / 2A)"
            }
            (_, Some(EnlistedNco), Some(MilAviation), _) => {
                "Flight Engineer / Lead Avionics NCO (15U / AW / 1A)"
            }
            (CareerTermTrack::MilitaryArmy, Some(WarrantOfficer), Some(MilAviation), EntryRank) => {
                "Warrant Officer Rotary-Wing Aviator (WO1 153A)"
            }
            (_, Some(WarrantOfficer), Some(MilAviation), MidSpecialist) => {
                "CW3 Instructor Pilot / Maintenance Test Pilot"
            }
            (_, Some(WarrantOfficer), Some(MilAviation), SeniorLeadership) => {
                "CW4 / CW5 Master Army Aviator"
            }
            (_, Some(CommissionedOfficer), Some(MilAviation), EntryRank) => {
                "Flight Officer / Wingman Aviator (15A / 1310 / 75xx / 11X)"
            }
            (_, Some(CommissionedOfficer), Some(MilAviation), MidSpecialist) => {
                "Flight Lead / Aircraft Commander (O-3)"
            }
            (_, Some(CommissionedOfficer), Some(MilAviation), SeniorLeadership) => {
                "Aviation Squadron Operations Commander (O-4/O-5)"
            }

            (_, Some(EnlistedNco), Some(MilMechanicsOrdnance), EntryRank) => {
                "Wheeled Vehicle Mechanic / Armorer (91B/91F / 3521/2111 / MM / MK)"
            }
            (_, Some(EnlistedNco), Some(MilMechanicsOrdnance), _) => {
                "Motor Pool Shop Foreman / Chief Armorer NCO"
            }
            (_, Some(WarrantOfficer), Some(MilMechanicsOrdnance), _) => {
                "Ordnance / Automotive Maintenance Warrant Officer (915A / 2110)"
            }
            (_, Some(CommissionedOfficer), Some(MilMechanicsOrdnance), _) => {
                "Ordnance & Maintenance Company Officer (91A / 21A)"
            }

            (_, Some(EnlistedNco), Some(MilJagLegal), _) => {
                "Military Paralegal Specialist (27D / 4421 / LN / 5J0)"
            }
            (_, Some(CommissionedOfficer), Some(MilJagLegal), EntryRank) => {
                "Judge Advocate Trial Counsel (J.D. — 27A / 4402 / 2500 / 51J)"
            }
            (_, Some(CommissionedOfficer), Some(MilJagLegal), _) => {
                "Staff Judge Advocate / Senior Military Counsel"
            }

            (_, Some(EnlistedNco), Some(MilHumintCiPsyops), _) => {
                "HUMINT Collector / Counter-Intel NCO (35M/35L / 0211 / 1N7)"
            }
            (_, Some(CommissionedOfficer), Some(MilHumintCiPsyops), _) => {
                "Military Counter-Intelligence / PsyOps Officer (35D / 0202 / 14N)"
            }
            (_, Some(EnlistedNco), Some(MilEodDivingCbrn), _) => {
                "EOD Tech / Navy Diver / CBRN Specialist (89D / ND / 2336 / 3E8)"
            }
            (_, Some(CommissionedOfficer), Some(MilEodDivingCbrn), _) => {
                "EOD / Salvage & CBRN Response Officer"
            }
            (_, Some(EnlistedNco), Some(MilLogisticsSupply), _) => {
                "Quartermaster / Logistics Specialist (88M/92Y / 04xx / LS / SK)"
            }
            (_, Some(CommissionedOfficer), Some(MilLogisticsSupply), _) => {
                "Supply Corps / Logistics Officer (90A / 3100 / 21R)"
            }

            (_, Some(EnlistedNco), Some(MilNavyNuclearPower), _) => {
                "Nuclear Power Reactor Machinist / Electrician (MMN / EMN / ETN)"
            }
            (_, Some(CommissionedOfficer), Some(MilNavyNuclearPower), _) => {
                "Naval Nuclear Reactor Propulsion Officer (1120 / 1220)"
            }
            (_, Some(EnlistedNco), Some(MilNavySubmarine), _) => {
                "Submarine Sonar / Fire Control Petty Officer (STS / FT)"
            }
            (_, Some(CommissionedOfficer), Some(MilNavySubmarine), _) => {
                "Submarine Warfare Diving / Executive Officer (1120)"
            }
            (_, Some(CommissionedOfficer), Some(MilOrbitalOperations | MilSpacecraftFlight), _) => {
                "Space Operations Commander / Flight Director (13S)"
            }
            (_, Some(EnlistedNco), Some(MilOrbitalOperations | MilSpacecraftFlight), _) => {
                "Space Systems / Telemetry Operator (5S0X1)"
            }

            (_, Some(WarrantOfficer), _, EntryRank) => "Warrant Officer One (WO1 / CWO2)",
            (_, Some(WarrantOfficer), _, MidSpecialist) => "Chief Warrant Officer Three (CW3)",
            (_, Some(WarrantOfficer), _, SeniorLeadership) => {
                "Master Chief Warrant Officer (CW4 / CW5)"
            }
            (_, Some(CommissionedOfficer), _, EntryRank) => {
                "Junior Commissioned Officer / Platoon Leader (O-1 / O-2)"
            }
            (_, Some(CommissionedOfficer), _, MidSpecialist) => {
                "Company / Division / Flight Commander (O-3)"
            }
            (_, Some(CommissionedOfficer), _, SeniorLeadership) => {
                "Field Grade Commander / Operations Officer (O-4 / O-5)"
            }
            (_, _, _, EntryRank) => "Enlisted Specialist (E-3 / E-4)",
            (_, _, _, MidSpecialist) => "Non-Commissioned / Petty Officer (E-5 / E-6)",
            (_, _, _, SeniorLeadership) => "Senior NCO / Chief Petty Officer (E-7 to E-9)",
        };
    }

    match (track, resolved, echelon) {
        (CareerTermTrack::UniversityUndergraduate, Some(StemEngineeringHardScience), EntryRank) => {
            "B.S. STEM Undergraduate"
        }
        (
            CareerTermTrack::UniversityUndergraduate,
            Some(StemEngineeringHardScience),
            MidSpecialist,
        ) => "Honors STEM Researcher / Teaching Assistant",
        (
            CareerTermTrack::UniversityUndergraduate,
            Some(StemEngineeringHardScience),
            SeniorLeadership,
        ) => "Senior Research Scholar / Lab Fellow",
        (CareerTermTrack::UniversityUndergraduate, Some(PreMedLifeSciences), EntryRank) => {
            "B.S. Pre-Med Undergraduate"
        }
        (CareerTermTrack::UniversityUndergraduate, Some(PreMedLifeSciences), MidSpecialist) => {
            "Biomedical Lab Researcher / Clinical Shadow"
        }
        (CareerTermTrack::UniversityUndergraduate, Some(PreMedLifeSciences), SeniorLeadership) => {
            "Honors Pre-Med Fellow"
        }
        (CareerTermTrack::UniversityUndergraduate, Some(PreLawPoliticalScience), EntryRank) => {
            "B.A. Pre-Law / PolSci Undergraduate"
        }
        (CareerTermTrack::UniversityUndergraduate, Some(PreLawPoliticalScience), MidSpecialist) => {
            "Policy Research Fellow / Debate Captain"
        }
        (
            CareerTermTrack::UniversityUndergraduate,
            Some(PreLawPoliticalScience),
            SeniorLeadership,
        ) => "Honors Constitutional Scholar",
        (CareerTermTrack::UniversityUndergraduate, Some(HumanitiesPhilosophyArts), EntryRank) => {
            "B.A. Humanities / Philosophy Scholar"
        }
        (
            CareerTermTrack::UniversityUndergraduate,
            Some(HumanitiesPhilosophyArts),
            MidSpecialist,
        ) => "Ethics & Arts Research Fellow",
        (
            CareerTermTrack::UniversityUndergraduate,
            Some(HumanitiesPhilosophyArts),
            SeniorLeadership,
        ) => "Senior Humanities Fellow",
        (CareerTermTrack::UniversityUndergraduate, Some(AgricultureForestryVetSci), EntryRank) => {
            "B.S. Agriculture / Forestry Undergraduate"
        }
        (
            CareerTermTrack::UniversityUndergraduate,
            Some(AgricultureForestryVetSci),
            MidSpecialist,
        ) => "Agronomy Extension Specialist",
        (
            CareerTermTrack::UniversityUndergraduate,
            Some(AgricultureForestryVetSci),
            SeniorLeadership,
        ) => "Lead Land & Ecological Researcher",
        (CareerTermTrack::UniversityUndergraduate, Some(EconomicsBusinessPolicy), EntryRank) => {
            "B.S. Economics / Business Undergraduate"
        }
        (
            CareerTermTrack::UniversityUndergraduate,
            Some(EconomicsBusinessPolicy),
            MidSpecialist,
        ) => "Quantitative Policy / Market Fellow",
        (
            CareerTermTrack::UniversityUndergraduate,
            Some(EconomicsBusinessPolicy),
            SeniorLeadership,
        ) => "Senior Economic Research Scholar",

        (CareerTermTrack::GraduateSchool, Some(MastersStemApplied), EntryRank) => {
            "M.S. Graduate Candidate"
        }
        (CareerTermTrack::GraduateSchool, Some(MastersStemApplied), MidSpecialist) => {
            "M.S. Graduate Research Fellow"
        }
        (CareerTermTrack::GraduateSchool, Some(MastersStemApplied), SeniorLeadership) => {
            "Lead M.S. Thesis Engineer"
        }
        (CareerTermTrack::GraduateSchool, Some(MastersHumanitiesPolicyMba), EntryRank) => {
            "M.A. / M.B.A. Graduate Candidate"
        }
        (CareerTermTrack::GraduateSchool, Some(MastersHumanitiesPolicyMba), MidSpecialist) => {
            "M.P.P. / M.B.A. Graduate Fellow"
        }
        (CareerTermTrack::GraduateSchool, Some(MastersHumanitiesPolicyMba), SeniorLeadership) => {
            "Senior Policy / Strategy Fellow"
        }
        (CareerTermTrack::GraduateSchool, Some(DoctoralPhdStem), EntryRank) => {
            "Ph.D. STEM Doctoral Student"
        }
        (CareerTermTrack::GraduateSchool, Some(DoctoralPhdStem), MidSpecialist) => {
            "Ph.D. Candidate / Lab Lead"
        }
        (CareerTermTrack::GraduateSchool, Some(DoctoralPhdStem), SeniorLeadership) => {
            "Postdoctoral Principal Investigator"
        }
        (CareerTermTrack::GraduateSchool, Some(DoctoralPhdHumanitiesSocial), EntryRank) => {
            "Ph.D. Humanities Doctoral Student"
        }
        (CareerTermTrack::GraduateSchool, Some(DoctoralPhdHumanitiesSocial), MidSpecialist) => {
            "Ph.D. Candidate / Ethics Lecturer"
        }
        (CareerTermTrack::GraduateSchool, Some(DoctoralPhdHumanitiesSocial), SeniorLeadership) => {
            "Postdoctoral Fellow / Chair"
        }

        (CareerTermTrack::MedicalAndLawProfessional, Some(MedicalSchoolMd), EntryRank) => {
            "M.D. Pre-Clinical Medical Student"
        }
        (CareerTermTrack::MedicalAndLawProfessional, Some(MedicalSchoolMd), MidSpecialist) => {
            "Clinical Clerkship Medical Student"
        }
        (CareerTermTrack::MedicalAndLawProfessional, Some(MedicalSchoolMd), SeniorLeadership) => {
            "Honors M.D. Graduate"
        }
        (
            CareerTermTrack::MedicalAndLawProfessional,
            Some(MedicalInternshipResidency),
            EntryRank,
        ) => "Medical Intern (PGY-1)",
        (
            CareerTermTrack::MedicalAndLawProfessional,
            Some(MedicalInternshipResidency),
            MidSpecialist,
        ) => "Surgical / Trauma Resident",
        (
            CareerTermTrack::MedicalAndLawProfessional,
            Some(MedicalInternshipResidency),
            SeniorLeadership,
        ) => "Chief Resident / Attending Physician",
        (CareerTermTrack::MedicalAndLawProfessional, Some(LawSchoolJdClerkship), EntryRank) => {
            "J.D. Law Student"
        }
        (CareerTermTrack::MedicalAndLawProfessional, Some(LawSchoolJdClerkship), MidSpecialist) => {
            "Judicial Law Clerk / Bar Counsel"
        }
        (
            CareerTermTrack::MedicalAndLawProfessional,
            Some(LawSchoolJdClerkship),
            SeniorLeadership,
        ) => "Senior Litigator / Constitutional Counsel",
        (CareerTermTrack::MedicalAndLawProfessional, Some(VeterinarySchoolDvm), EntryRank) => {
            "D.V.M. Veterinary Student"
        }
        (CareerTermTrack::MedicalAndLawProfessional, Some(VeterinarySchoolDvm), MidSpecialist) => {
            "Clinical Veterinary Intern"
        }
        (
            CareerTermTrack::MedicalAndLawProfessional,
            Some(VeterinarySchoolDvm),
            SeniorLeadership,
        ) => "Lead Veterinary Surgeon",

        (CareerTermTrack::SecurityEnforcementIntelligence, Some(LePatrolDetective), EntryRank) => {
            "Patrol Officer / Beat Investigator"
        }
        (
            CareerTermTrack::SecurityEnforcementIntelligence,
            Some(LePatrolDetective),
            MidSpecialist,
        ) => "Homicide / Cyber Detective",
        (
            CareerTermTrack::SecurityEnforcementIntelligence,
            Some(LePatrolDetective),
            SeniorLeadership,
        ) => "Detective Bureau Chief",
        (
            CareerTermTrack::SecurityEnforcementIntelligence,
            Some(LeSwatFederalTactical),
            EntryRank,
        ) => "Federal Special Agent (FBI / DAISE)",
        (
            CareerTermTrack::SecurityEnforcementIntelligence,
            Some(LeSwatFederalTactical),
            MidSpecialist,
        ) => "Senior Special Agent / Tactical Lead",
        (
            CareerTermTrack::SecurityEnforcementIntelligence,
            Some(LeSwatFederalTactical),
            SeniorLeadership,
        ) => "Special Agent in Charge / Task Force Commander",
        (CareerTermTrack::SecurityEnforcementIntelligence, Some(IntelAnalystSigint), EntryRank) => {
            "Intelligence Analyst (CIA / NSA / DIA)"
        }
        (
            CareerTermTrack::SecurityEnforcementIntelligence,
            Some(IntelAnalystSigint),
            MidSpecialist,
        ) => "Senior Threat & Counter-Intel Officer",
        (
            CareerTermTrack::SecurityEnforcementIntelligence,
            Some(IntelAnalystSigint),
            SeniorLeadership,
        ) => "Intelligence Directorate Chief",
        (
            CareerTermTrack::SecurityEnforcementIntelligence,
            Some(IntelClandestineOps),
            EntryRank,
        ) => "Operations Officer Trainee (CIA DO)",
        (
            CareerTermTrack::SecurityEnforcementIntelligence,
            Some(IntelClandestineOps),
            MidSpecialist,
        ) => "Clandestine Field Case Officer",
        (
            CareerTermTrack::SecurityEnforcementIntelligence,
            Some(IntelClandestineOps),
            SeniorLeadership,
        ) => "Chief of Station / Covert Handler",
        (
            CareerTermTrack::SecurityEnforcementIntelligence,
            Some(CorporateSecOpsExecProtection),
            EntryRank,
        ) => "Site Guard / Perimeter Specialist",
        (
            CareerTermTrack::SecurityEnforcementIntelligence,
            Some(CorporateSecOpsExecProtection),
            MidSpecialist,
        ) => "Executive Protection Detail Lead",
        (
            CareerTermTrack::SecurityEnforcementIntelligence,
            Some(CorporateSecOpsExecProtection),
            SeniorLeadership,
        ) => "Corporate SecOps Director",
        (
            CareerTermTrack::SecurityEnforcementIntelligence,
            Some(PrivateMilitaryContractor),
            EntryRank,
        ) => "PMC Rifleman / Convoy Escort",
        (
            CareerTermTrack::SecurityEnforcementIntelligence,
            Some(PrivateMilitaryContractor),
            MidSpecialist,
        ) => "PMC Tactical Team Lead",
        (
            CareerTermTrack::SecurityEnforcementIntelligence,
            Some(PrivateMilitaryContractor),
            SeniorLeadership,
        ) => "PMC Operations Commander",

        (CareerTermTrack::CorporateManagementFinancePolicy, _, EntryRank) => {
            "Liability-Sink Junior Analyst"
        }
        (CareerTermTrack::CorporateManagementFinancePolicy, _, MidSpecialist) => {
            "Director / Quantitative Strategist"
        }
        (CareerTermTrack::CorporateManagementFinancePolicy, _, SeniorLeadership) => {
            "VP / Executive Fast-Track"
        }
        (CareerTermTrack::JournalismMediaPerformingArts, _, EntryRank) => {
            "Stringer / Indie Performer"
        }
        (CareerTermTrack::JournalismMediaPerformingArts, _, MidSpecialist) => {
            "Investigative Beat Correspondent"
        }
        (CareerTermTrack::JournalismMediaPerformingArts, _, SeniorLeadership) => {
            "Senior Editor / Bureau Producer"
        }
        (CareerTermTrack::GrassrootsActivismHumanitarianNgo, _, EntryRank) => {
            "Clinic Volunteer / Field Organizer"
        }
        (CareerTermTrack::GrassrootsActivismHumanitarianNgo, _, MidSpecialist) => {
            "Relief Coordinator / Lead Mediator"
        }
        (CareerTermTrack::GrassrootsActivismHumanitarianNgo, _, SeniorLeadership) => {
            "Coalition Director / Envoy"
        }
        (CareerTermTrack::CybersecurityAiRedTeaming, _, EntryRank) => {
            "SOC Analyst / Bug-Bounty Hunter"
        }
        (CareerTermTrack::CybersecurityAiRedTeaming, _, MidSpecialist) => {
            "Red-Team Exploit Engineer"
        }
        (CareerTermTrack::CybersecurityAiRedTeaming, _, SeniorLeadership) => {
            "Zero-Day Cell Architect"
        }
        (CareerTermTrack::OrganizedCrimeCartelSyndicate, _, EntryRank) => {
            "Street Soldier / Wheelman / Runner"
        }
        (CareerTermTrack::OrganizedCrimeCartelSyndicate, _, MidSpecialist) => {
            "Crew Enforcer / White-Collar Launderer"
        }
        (CareerTermTrack::OrganizedCrimeCartelSyndicate, _, SeniorLeadership) => {
            "Syndicate Lieutenant / Capo"
        }
        (CareerTermTrack::BlueCollarTradesMerchantMarine, _, EntryRank) => {
            "Apprentice Tradesperson / Deckhand"
        }
        (CareerTermTrack::BlueCollarTradesMerchantMarine, _, MidSpecialist) => {
            "Journeyman Machinist / Chief Mate"
        }
        (CareerTermTrack::BlueCollarTradesMerchantMarine, _, SeniorLeadership) => {
            "Master Foreman / Port Chief Engineer"
        }
        _ => match echelon {
            EntryRank => "Field Hand / Trainee Tracker",
            MidSpecialist => "Licensed Frontier Ranger / Homesteader",
            SeniorLeadership => "District Game Warden / Caravan Master",
        },
    }
}

/// Canonical ordered curriculum & career skill list for `(track, service_grade, specialty)`.
/// Every returned ID exists in `crate::skills_catalog::CANONICAL_SKILL_TREES`.
#[must_use]
pub(crate) fn recommended_skills_for_track_grade_specialty(
    track: CareerTermTrack,
    grade: Option<MilitaryServiceGrade>,
    spec: Option<CareerSpecialty>,
) -> Vec<&'static str> {
    use CareerSpecialty::*;
    let resolved_grade = track.resolve_service_grade(grade);
    let resolved = track.resolve_specialty_for_grade(resolved_grade, spec);
    let mut skills: Vec<&'static str> = match (track, resolved) {
        // === Higher Education ===
        (CareerTermTrack::UniversityUndergraduate, Some(StemEngineeringHardScience)) => vec![
            "elementary_algebra_geometry",
            "trigonometry",
            "digital_ai_literacy",
            "calculus_linear_algebra",
            "statistics_probability",
            "programming_scripting",
            "classical_mechanics_physics",
            "algorithms_systems_architecture",
            "differential_equations_vector_calculus",
            "mechanical_structural_engineering",
            "electrical_power_systems",
            "thermodynamics_fluid_dynamics",
            "machine_learning_ai_engineering",
            "aerospace_naval_robotics_engineering",
            "micro_electronics_avionics_cyberware_tech",
        ],
        (CareerTermTrack::UniversityUndergraduate, Some(PreMedLifeSciences)) => vec![
            "general_biology_natural_history",
            "general_chemistry",
            "organic_analytical_chemistry",
            "anatomy_physiology",
            "microbiology_genetics_immunology",
            "first_aid_bls_cpr",
            "paramedic_combat_trauma_care",
            "nursing_patient_care",
            "pharmacology_toxicology",
            "statistics_probability",
            "psychology_behavioral_analysis_counseling",
        ],
        (CareerTermTrack::UniversityUndergraduate, Some(PreLawPoliticalScience)) => vec![
            "reading_comprehension",
            "writing_composition",
            "persuasion_fast_talk",
            "history_political_science",
            "rhetoric_oratory_debate",
            "research_archival_science",
            "philosophy_formal_logic_ethics",
            "sociology_anthropology_cultural_studies",
            "bureaucracy_administration_logistics",
            "negotiation_diplomacy",
        ],
        (CareerTermTrack::UniversityUndergraduate, Some(HumanitiesPhilosophyArts)) => vec![
            "reading_comprehension",
            "writing_composition",
            "persuasion_fast_talk",
            "history_political_science",
            "rhetoric_oratory_debate",
            "philosophy_formal_logic_ethics",
            "sociology_anthropology_cultural_studies",
            "research_archival_science",
            "foreign_language_specific",
            "drawing_painting_illustration",
            "music_theory_composition_sound_engineering",
        ],
        (CareerTermTrack::UniversityUndergraduate, Some(AgricultureForestryVetSci)) => vec![
            "general_biology_natural_history",
            "general_chemistry",
            "agriculture_agronomy_pastoralism",
            "ecology_forestry_soil_science",
            "animal_handling_husbandry_riding",
            "veterinary_medicine_livestock_care",
            "herbalism_ethnobotany_natural_remedies",
            "statistics_probability",
            "land_navigation_cartography",
            "automotive_small_engine_mechanics",
        ],
        (CareerTermTrack::UniversityUndergraduate, Some(EconomicsBusinessPolicy)) => vec![
            "elementary_algebra_geometry",
            "statistics_probability",
            "economics_finance_accounting",
            "history_political_science",
            "bureaucracy_administration_logistics",
            "persuasion_fast_talk",
            "negotiation_diplomacy",
            "rhetoric_oratory_debate",
            "digital_ai_literacy",
        ],

        // === Graduate School ===
        (CareerTermTrack::GraduateSchool, Some(MastersStemApplied)) => vec![
            "calculus_linear_algebra",
            "statistics_probability",
            "differential_equations_vector_calculus",
            "algorithms_systems_architecture",
            "machine_learning_ai_engineering",
            "mechanical_structural_engineering",
            "aerospace_naval_robotics_engineering",
            "microbiology_genetics_immunology",
            "ecology_forestry_soil_science",
            "nuclear_reactor_power_engineering",
            "research_archival_science",
        ],
        (CareerTermTrack::GraduateSchool, Some(MastersHumanitiesPolicyMba)) => vec![
            "research_archival_science",
            "statistics_probability",
            "economics_finance_accounting",
            "philosophy_formal_logic_ethics",
            "sociology_anthropology_cultural_studies",
            "bureaucracy_administration_logistics",
            "negotiation_diplomacy",
            "law_jurisprudence",
            "leadership_command",
        ],
        (CareerTermTrack::GraduateSchool, Some(DoctoralPhdStem)) => vec![
            "differential_equations_vector_calculus",
            "cryptography_quantum_computing",
            "machine_learning_ai_engineering",
            "quantum_relativity_nuclear_physics",
            "electromagnetism_optics",
            "thermodynamics_fluid_dynamics",
            "aerospace_naval_robotics_engineering",
            "genetics_biotech_cyber_implantation",
            "microbiology_genetics_immunology",
            "research_archival_science",
        ],
        (CareerTermTrack::GraduateSchool, Some(DoctoralPhdHumanitiesSocial)) => vec![
            "research_archival_science",
            "philosophy_formal_logic_ethics",
            "sociology_anthropology_cultural_studies",
            "linguistics_cryptanalysis_philology",
            "history_political_science",
            "economics_finance_accounting",
            "law_jurisprudence",
            "psychology_behavioral_analysis_counseling",
            "foreign_language_specific",
        ],

        // === Professional Med / Law / Vet ===
        (CareerTermTrack::MedicalAndLawProfessional, Some(MedicalSchoolMd)) => vec![
            "hygiene_basic_self_care",
            "first_aid_bls_cpr",
            "general_biology_natural_history",
            "general_chemistry",
            "organic_analytical_chemistry",
            "anatomy_physiology",
            "microbiology_genetics_immunology",
            "pharmacology_toxicology",
            "clinical_diagnosis_internal_medicine",
            "psychology_behavioral_analysis_counseling",
        ],
        (CareerTermTrack::MedicalAndLawProfessional, Some(MedicalInternshipResidency)) => vec![
            "first_aid_bls_cpr",
            "anatomy_physiology",
            "paramedic_combat_trauma_care",
            "nursing_patient_care",
            "pharmacology_toxicology",
            "clinical_diagnosis_internal_medicine",
            "trauma_orthopedic_general_surgery",
            "genetics_biotech_cyber_implantation",
            "forensics_crime_scene_investigation",
        ],
        (CareerTermTrack::MedicalAndLawProfessional, Some(LawSchoolJdClerkship)) => vec![
            "reading_comprehension",
            "writing_composition",
            "rhetoric_oratory_debate",
            "research_archival_science",
            "history_political_science",
            "philosophy_formal_logic_ethics",
            "law_jurisprudence",
            "negotiation_diplomacy",
            "bureaucracy_administration_logistics",
            "interrogation_counter_interrogation",
        ],
        (CareerTermTrack::MedicalAndLawProfessional, Some(VeterinarySchoolDvm)) => vec![
            "general_biology_natural_history",
            "general_chemistry",
            "anatomy_physiology",
            "animal_handling_husbandry_riding",
            "veterinary_medicine_livestock_care",
            "microbiology_genetics_immunology",
            "pharmacology_toxicology",
            "agriculture_agronomy_pastoralism",
            "ecology_forestry_soil_science",
        ],

        // === Military Services ===
        (t, Some(MilCombatArms)) if t.is_military_service() => vec![
            "manual_dexterity_tinkering",
            "brawling_unarmed_striking",
            "balance_footwork",
            "running_sprinting",
            "alertness_situational_awareness",
            "stealth_sneaking_hiding",
            "first_aid_bls_cpr",
            "long_guns_rifles_carbines_shotguns",
            "pistols_handguns",
            "tactical_carbine_cqb",
            "fully_automatic_burst_weapons",
            "heavy_weapons_mounted_gunnery_atgms",
            "persuasion_fast_talk",
            "leadership_command",
            "small_unit_tactics_cqb_doctrine",
            "land_navigation_cartography",
            "camouflage_concealment",
            "driving_wheeled_tracked",
        ],
        (t, Some(MilArtilleryFireSupport)) if t.is_military_service() => vec![
            "manual_dexterity_tinkering",
            "arithmetic",
            "elementary_algebra_geometry",
            "trigonometry",
            "alertness_situational_awareness",
            "long_guns_rifles_carbines_shotguns",
            "heavy_weapons_mounted_gunnery_atgms",
            "indirect_fire_mortars_artillery",
            "land_navigation_cartography",
            "driving_wheeled_tracked",
            "tactical_drone_uas_operations",
            "bureaucracy_administration_logistics",
            "persuasion_fast_talk",
            "leadership_command",
        ],
        (t, Some(MilCombatEngineering)) if t.is_military_service() => vec![
            "manual_dexterity_tinkering",
            "arithmetic",
            "elementary_algebra_geometry",
            "general_chemistry",
            "carpentry_woodworking",
            "masonry_construction",
            "metalworking_machining_blacksmithing",
            "electrical_power_systems",
            "demolitions_explosive_ordnance_eod",
            "long_guns_rifles_carbines_shotguns",
            "driving_wheeled_tracked",
            "persuasion_fast_talk",
            "leadership_command",
            "small_unit_tactics_cqb_doctrine",
        ],
        (t, Some(MilSigintEwCyber)) if t.is_military_service() => vec![
            "digital_ai_literacy",
            "elementary_algebra_geometry",
            "programming_scripting",
            "electrical_power_systems",
            "electronic_warfare_sigint_comms",
            "cybersecurity_network_intrusion",
            "surveillance_reconnaissance_countersurveillance",
            "strategic_intelligence_analysis",
            "tactical_drone_uas_operations",
            "foreign_language_specific",
            "pistols_handguns",
        ],
        (t, Some(MilHumintCiPsyops)) if t.is_military_service() => vec![
            "empathy_social_perception",
            "persuasion_fast_talk",
            "deception_bluff",
            "interrogation_counter_interrogation",
            "surveillance_reconnaissance_countersurveillance",
            "foreign_language_specific",
            "strategic_intelligence_analysis",
            "disguise_impersonation",
            "psychology_behavioral_analysis_counseling",
            "alertness_situational_awareness",
            "stealth_sneaking_hiding",
            "pistols_handguns",
        ],
        (t, Some(MilMedicalCorps)) if t.is_military_service() => {
            if resolved_grade == Some(MilitaryServiceGrade::CommissionedOfficer) {
                vec![
                    "clinical_diagnosis_internal_medicine",
                    "pharmacology_toxicology",
                    "trauma_orthopedic_general_surgery",
                    "anatomy_physiology",
                    "microbiology_genetics_immunology",
                    "paramedic_combat_trauma_care",
                    "first_aid_bls_cpr",
                    "persuasion_fast_talk",
                    "leadership_command",
                    "bureaucracy_administration_logistics",
                ]
            } else if t == CareerTermTrack::MilitaryNavy {
                vec![
                    "swimming_diving",
                    "long_guns_rifles_carbines_shotguns",
                    "tactical_carbine_cqb",
                    "first_aid_bls_cpr",
                    "general_biology_natural_history",
                    "anatomy_physiology",
                    "paramedic_combat_trauma_care",
                    "nursing_patient_care",
                    "land_navigation_cartography",
                    "pistols_handguns",
                    "hygiene_basic_self_care",
                ]
            } else {
                vec![
                    "first_aid_bls_cpr",
                    "general_biology_natural_history",
                    "anatomy_physiology",
                    "paramedic_combat_trauma_care",
                    "nursing_patient_care",
                    "land_navigation_cartography",
                    "pistols_handguns",
                    "hygiene_basic_self_care",
                ]
            }
        }
        (t, Some(MilAviation)) if t.is_military_service() => {
            if resolved_grade == Some(MilitaryServiceGrade::EnlistedNco) {
                let mut crew = vec![
                    "electrical_power_systems",
                    "micro_electronics_avionics_cyberware_tech",
                    "automotive_small_engine_mechanics",
                    "metalworking_machining_blacksmithing",
                    "tactical_drone_uas_operations",
                    "alertness_situational_awareness",
                    "digital_ai_literacy",
                    "manual_dexterity_tinkering",
                ];
                if t == CareerTermTrack::MilitaryCoastGuard {
                    crew.extend([
                        "swimming_diving",
                        "scuba_combat_diving",
                        "first_aid_bls_cpr",
                        "paramedic_combat_trauma_care",
                    ]);
                }
                crew
            } else if matches!(
                t,
                CareerTermTrack::MilitaryArmy | CareerTermTrack::MilitaryCoastGuard
            ) {
                vec![
                    "driving_wheeled_tracked",
                    "elementary_algebra_geometry",
                    "trigonometry",
                    "piloting_rotary_wing_helicopter",
                    "piloting_fixed_wing_rotary",
                    "tactical_drone_uas_operations",
                    "micro_electronics_avionics_cyberware_tech",
                    "land_navigation_cartography",
                    "alertness_situational_awareness",
                    "manual_dexterity_tinkering",
                    "pistols_handguns",
                ]
            } else {
                vec![
                    "driving_wheeled_tracked",
                    "elementary_algebra_geometry",
                    "trigonometry",
                    "piloting_fixed_wing_rotary",
                    "piloting_rotary_wing_helicopter",
                    "tactical_drone_uas_operations",
                    "micro_electronics_avionics_cyberware_tech",
                    "land_navigation_cartography",
                    "alertness_situational_awareness",
                    "manual_dexterity_tinkering",
                    "pistols_handguns",
                ]
            }
        }
        (t, Some(MilMechanicsOrdnance)) if t.is_military_service() => {
            let mut mech = vec![
                "manual_dexterity_tinkering",
                "arithmetic",
                "elementary_algebra_geometry",
                "automotive_small_engine_mechanics",
                "metalworking_machining_blacksmithing",
                "electrical_power_systems",
                "armourer_gunsmithing",
                "micro_electronics_avionics_cyberware_tech",
                "driving_wheeled_tracked",
                "carpentry_woodworking",
                "long_guns_rifles_carbines_shotguns",
                "pistols_handguns",
            ];
            if matches!(
                t,
                CareerTermTrack::MilitaryNavy | CareerTermTrack::MilitaryCoastGuard
            ) {
                mech.extend(["small_boat_seamanship", "naval_shiphandling_navigation"]);
            }
            mech
        }
        (t, Some(MilEodDivingCbrn)) if t.is_military_service() => {
            let mut eod = vec![
                "manual_dexterity_tinkering",
                "elementary_algebra_geometry",
                "general_chemistry",
                "organic_analytical_chemistry",
                "electrical_power_systems",
                "demolitions_explosive_ordnance_eod",
                "tactical_drone_uas_operations",
                "micro_electronics_avionics_cyberware_tech",
                "first_aid_bls_cpr",
                "pistols_handguns",
            ];
            if t == CareerTermTrack::MilitaryNavy {
                eod.extend([
                    "swimming_diving",
                    "scuba_combat_diving",
                    "small_boat_seamanship",
                ]);
            }
            eod
        }
        (t, Some(MilLogisticsSupply)) if t.is_military_service() => {
            let mut log = vec![
                "bureaucracy_administration_logistics",
                "driving_wheeled_tracked",
                "automotive_small_engine_mechanics",
                "economics_finance_accounting",
                "negotiation_diplomacy",
                "persuasion_fast_talk",
                "land_navigation_cartography",
                "digital_ai_literacy",
                "long_guns_rifles_carbines_shotguns",
                "pistols_handguns",
            ];
            if matches!(
                t,
                CareerTermTrack::MilitaryNavy | CareerTermTrack::MilitaryCoastGuard
            ) {
                log.extend(["small_boat_seamanship", "naval_shiphandling_navigation"]);
            }
            log
        }
        (t, Some(MilJagLegal)) if t.is_military_service() => vec![
            "reading_comprehension",
            "writing_composition",
            "persuasion_fast_talk",
            "law_jurisprudence",
            "rhetoric_oratory_debate",
            "research_archival_science",
            "negotiation_diplomacy",
            "interrogation_counter_interrogation",
            "bureaucracy_administration_logistics",
            "history_political_science",
            "philosophy_formal_logic_ethics",
        ],
        (t, Some(MilNavySurfaceLine)) if t.is_military_service() => vec![
            "swimming_diving",
            "manual_dexterity_tinkering",
            "elementary_algebra_geometry",
            "small_boat_seamanship",
            "naval_shiphandling_navigation",
            "electrical_power_systems",
            "heavy_weapons_mounted_gunnery_atgms",
            "pistols_handguns",
            "long_guns_rifles_carbines_shotguns",
            "bureaucracy_administration_logistics",
            "persuasion_fast_talk",
            "leadership_command",
        ],
        (t, Some(MilNavySubmarine)) if t.is_military_service() => vec![
            "swimming_diving",
            "scuba_combat_diving",
            "manual_dexterity_tinkering",
            "elementary_algebra_geometry",
            "trigonometry",
            "small_boat_seamanship",
            "naval_shiphandling_navigation",
            "electrical_power_systems",
            "submarine_sonar_subsurface_ops",
            "electronic_warfare_sigint_comms",
            "pistols_handguns",
        ],
        (t, Some(MilNavyNuclearPower)) if t.is_military_service() => vec![
            "elementary_algebra_geometry",
            "trigonometry",
            "calculus_linear_algebra",
            "classical_mechanics_physics",
            "manual_dexterity_tinkering",
            "electrical_power_systems",
            "thermodynamics_fluid_dynamics",
            "nuclear_reactor_power_engineering",
            "small_boat_seamanship",
            "naval_shiphandling_navigation",
            "submarine_sonar_subsurface_ops",
        ],
        (t, Some(MilAerospaceMaintenanceEng)) if t.is_military_service() => vec![
            "manual_dexterity_tinkering",
            "elementary_algebra_geometry",
            "trigonometry",
            "electrical_power_systems",
            "metalworking_machining_blacksmithing",
            "automotive_small_engine_mechanics",
            "micro_electronics_avionics_cyberware_tech",
            "tactical_drone_uas_operations",
            "orbital_satellite_systems_ops",
            "bureaucracy_administration_logistics",
        ],
        (t, Some(MilSecurityForces)) if t.is_military_service() => vec![
            "alertness_situational_awareness",
            "brawling_unarmed_striking",
            "pistols_handguns",
            "long_guns_rifles_carbines_shotguns",
            "tactical_carbine_cqb",
            "fully_automatic_burst_weapons",
            "grappling_wrestling_submissions",
            "persuasion_fast_talk",
            "leadership_command",
            "small_unit_tactics_cqb_doctrine",
            "surveillance_reconnaissance_countersurveillance",
            "driving_wheeled_tracked",
            "law_jurisprudence",
        ],
        (t, Some(MilMaritimeEnforcementSar)) if t.is_military_service() => vec![
            "swimming_diving",
            "scuba_combat_diving",
            "first_aid_bls_cpr",
            "paramedic_combat_trauma_care",
            "small_boat_seamanship",
            "naval_shiphandling_navigation",
            "pistols_handguns",
            "long_guns_rifles_carbines_shotguns",
            "tactical_carbine_cqb",
            "interrogation_counter_interrogation",
            "law_jurisprudence",
        ],
        (t, Some(MilOrbitalOperations)) if t.is_military_service() => vec![
            "digital_ai_literacy",
            "elementary_algebra_geometry",
            "trigonometry",
            "calculus_linear_algebra",
            "classical_mechanics_physics",
            "astronomy_astrophysics_orbital_mechanics",
            "orbital_satellite_systems_ops",
            "electronic_warfare_sigint_comms",
            "strategic_intelligence_analysis",
            "cybersecurity_network_intrusion",
        ],
        (t, Some(MilSpacecraftFlight)) if t.is_military_service() => vec![
            "elementary_algebra_geometry",
            "trigonometry",
            "calculus_linear_algebra",
            "classical_mechanics_physics",
            "astronomy_astrophysics_orbital_mechanics",
            "driving_wheeled_tracked",
            "piloting_fixed_wing_rotary",
            "spacecraft_orbital_helm",
            "balance_footwork",
            "jumping_leaping",
            "acrobatics_tumbling_parkour",
            "zero_g_eva_operations",
            "orbital_satellite_systems_ops",
        ],
        (t, Some(MilSpecialOperations)) if t.is_military_service() => vec![
            "long_guns_rifles_carbines_shotguns",
            "pistols_handguns",
            "tactical_carbine_cqb",
            "first_aid_bls_cpr",
            "paramedic_combat_trauma_care",
            "persuasion_fast_talk",
            "leadership_command",
            "small_unit_tactics_cqb_doctrine",
            "fully_automatic_burst_weapons",
            "precision_marksmanship_sniping",
            "stealth_sneaking_hiding",
            "camouflage_concealment",
            "alertness_situational_awareness",
            "land_navigation_cartography",
            "brawling_unarmed_striking",
            "balance_footwork",
            "martial_arts_striking",
            "grappling_wrestling_submissions",
            "short_blades_knife_fighting",
            "demolitions_explosive_ordnance_eod",
            "tactical_drone_uas_operations",
            "heavy_weapons_mounted_gunnery_atgms",
            "interrogation_counter_interrogation",
            "foreign_language_specific",
            "swimming_diving",
            "climbing_scaling",
            "manual_dexterity_tinkering",
        ],

        // === Unified Security, Law Enforcement, Intelligence & PMC ===
        (CareerTermTrack::SecurityEnforcementIntelligence, Some(LePatrolDetective)) => vec![
            "alertness_situational_awareness",
            "empathy_social_perception",
            "persuasion_fast_talk",
            "intimidation_coercion",
            "brawling_unarmed_striking",
            "balance_footwork",
            "grappling_wrestling_submissions",
            "pistols_handguns",
            "long_guns_rifles_carbines_shotguns",
            "driving_wheeled_tracked",
            "high_speed_pursuit_evasive_driving",
            "interrogation_counter_interrogation",
            "surveillance_reconnaissance_countersurveillance",
            "forensics_crime_scene_investigation",
            "law_jurisprudence",
            "bureaucracy_administration_logistics",
        ],
        (CareerTermTrack::SecurityEnforcementIntelligence, Some(LeSwatFederalTactical)) => vec![
            "manual_dexterity_tinkering",
            "alertness_situational_awareness",
            "brawling_unarmed_striking",
            "balance_footwork",
            "pistols_handguns",
            "long_guns_rifles_carbines_shotguns",
            "tactical_carbine_cqb",
            "fully_automatic_burst_weapons",
            "precision_marksmanship_sniping",
            "grappling_wrestling_submissions",
            "persuasion_fast_talk",
            "leadership_command",
            "small_unit_tactics_cqb_doctrine",
            "surveillance_reconnaissance_countersurveillance",
            "interrogation_counter_interrogation",
            "forensics_crime_scene_investigation",
            "law_jurisprudence",
            "tactical_drone_uas_operations",
        ],
        (CareerTermTrack::SecurityEnforcementIntelligence, Some(IntelAnalystSigint)) => vec![
            "reading_comprehension",
            "writing_composition",
            "digital_ai_literacy",
            "research_archival_science",
            "history_political_science",
            "foreign_language_specific",
            "strategic_intelligence_analysis",
            "electronic_warfare_sigint_comms",
            "programming_scripting",
            "cybersecurity_network_intrusion",
            "surveillance_reconnaissance_countersurveillance",
            "interrogation_counter_interrogation",
        ],
        (CareerTermTrack::SecurityEnforcementIntelligence, Some(IntelClandestineOps)) => vec![
            "alertness_situational_awareness",
            "stealth_sneaking_hiding",
            "deception_bluff",
            "empathy_social_perception",
            "persuasion_fast_talk",
            "intimidation_coercion",
            "manual_dexterity_tinkering",
            "pistols_handguns",
            "concealed_draw_street_shooting",
            "foreign_language_specific",
            "surveillance_reconnaissance_countersurveillance",
            "interrogation_counter_interrogation",
            "camouflage_concealment",
            "disguise_impersonation",
            "lockpicking_physical_intrusion",
            "streetwise_underworld_etiquette",
            "strategic_intelligence_analysis",
            "forgery_counterfeiting_document_alteration",
        ],
        (CareerTermTrack::SecurityEnforcementIntelligence, Some(CorporateSecOpsExecProtection)) => {
            vec![
                "manual_dexterity_tinkering",
                "alertness_situational_awareness",
                "stealth_sneaking_hiding",
                "brawling_unarmed_striking",
                "balance_footwork",
                "first_aid_bls_cpr",
                "pistols_handguns",
                "long_guns_rifles_carbines_shotguns",
                "tactical_carbine_cqb",
                "grappling_wrestling_submissions",
                "surveillance_reconnaissance_countersurveillance",
                "driving_wheeled_tracked",
                "high_speed_pursuit_evasive_driving",
                "paramedic_combat_trauma_care",
                "persuasion_fast_talk",
                "leadership_command",
                "small_unit_tactics_cqb_doctrine",
                "tactical_drone_uas_operations",
            ]
        }
        (CareerTermTrack::SecurityEnforcementIntelligence, Some(PrivateMilitaryContractor)) => {
            vec![
                "manual_dexterity_tinkering",
                "brawling_unarmed_striking",
                "alertness_situational_awareness",
                "first_aid_bls_cpr",
                "pistols_handguns",
                "long_guns_rifles_carbines_shotguns",
                "tactical_carbine_cqb",
                "fully_automatic_burst_weapons",
                "heavy_weapons_mounted_gunnery_atgms",
                "persuasion_fast_talk",
                "leadership_command",
                "small_unit_tactics_cqb_doctrine",
                "paramedic_combat_trauma_care",
                "driving_wheeled_tracked",
                "high_speed_pursuit_evasive_driving",
                "tactical_drone_uas_operations",
                "foreign_language_specific",
            ]
        }

        // === Cluster D: Corporate, Civic, Cyber, Underworld, Trades, Rural ===
        (CareerTermTrack::CorporateManagementFinancePolicy, _) => vec![
            "elementary_algebra_geometry",
            "digital_ai_literacy",
            "statistics_probability",
            "economics_finance_accounting",
            "bureaucracy_administration_logistics",
            "persuasion_fast_talk",
            "negotiation_diplomacy",
            "leadership_command",
            "rhetoric_oratory_debate",
            "law_jurisprudence",
        ],
        (CareerTermTrack::JournalismMediaPerformingArts, _) => vec![
            "writing_composition",
            "persuasion_fast_talk",
            "charm_rapport",
            "deception_bluff",
            "empathy_social_perception",
            "sketching_doodling",
            "digital_ai_literacy",
            "photography_cinematography_digital_media",
            "singing_vocal_rhythm",
            "musical_instrument_specific",
            "acting_stagecraft_mimicry",
            "research_archival_science",
            "rhetoric_oratory_debate",
        ],
        (CareerTermTrack::GrassrootsActivismHumanitarianNgo, _) => vec![
            "empathy_social_perception",
            "persuasion_fast_talk",
            "first_aid_bls_cpr",
            "deception_bluff",
            "streetwise_underworld_etiquette",
            "negotiation_diplomacy",
            "foreign_language_specific",
            "psychology_behavioral_analysis_counseling",
            "sociology_anthropology_cultural_studies",
            "rhetoric_oratory_debate",
            "philosophy_formal_logic_ethics",
        ],
        (CareerTermTrack::CybersecurityAiRedTeaming, _) => vec![
            "digital_ai_literacy",
            "elementary_algebra_geometry",
            "statistics_probability",
            "programming_scripting",
            "algorithms_systems_architecture",
            "cybersecurity_network_intrusion",
            "electronic_warfare_sigint_comms",
            "cryptography_quantum_computing",
            "machine_learning_ai_engineering",
            "tactical_drone_uas_operations",
            "alertness_situational_awareness",
            "stealth_sneaking_hiding",
            "surveillance_reconnaissance_countersurveillance",
            "manual_dexterity_tinkering",
            "lockpicking_physical_intrusion",
        ],
        (CareerTermTrack::OrganizedCrimeCartelSyndicate, _) => vec![
            "manual_dexterity_tinkering",
            "brawling_unarmed_striking",
            "balance_footwork",
            "intimidation_coercion",
            "deception_bluff",
            "empathy_social_perception",
            "stealth_sneaking_hiding",
            "alertness_situational_awareness",
            "streetwise_underworld_etiquette",
            "black_market_smuggling_fencing",
            "pistols_handguns",
            "concealed_draw_street_shooting",
            "short_blades_knife_fighting",
            "fully_automatic_burst_weapons",
            "lockpicking_physical_intrusion",
            "driving_wheeled_tracked",
            "sleight_of_hand_pickpocketing_palming",
            "interrogation_counter_interrogation",
            "armourer_gunsmithing",
        ],
        (CareerTermTrack::BlueCollarTradesMerchantMarine, _) => vec![
            "manual_dexterity_tinkering",
            "arithmetic",
            "elementary_algebra_geometry",
            "driving_wheeled_tracked",
            "automotive_small_engine_mechanics",
            "metalworking_machining_blacksmithing",
            "electrical_power_systems",
            "carpentry_woodworking",
            "masonry_construction",
            "small_boat_seamanship",
            "naval_shiphandling_navigation",
            "nuclear_reactor_power_engineering",
            "armourer_gunsmithing",
            "micro_electronics_avionics_cyberware_tech",
            "piloting_fixed_wing_rotary",
        ],
        _ => vec![
            "foraging_campcraft",
            "stealth_sneaking_hiding",
            "alertness_situational_awareness",
            "manual_dexterity_tinkering",
            "first_aid_bls_cpr",
            "general_biology_natural_history",
            "agriculture_agronomy_pastoralism",
            "ecology_forestry_soil_science",
            "animal_handling_husbandry_riding",
            "hunting_trapping_field_butchery",
            "wilderness_survival_biome_specific",
            "herbalism_ethnobotany_natural_remedies",
            "veterinary_medicine_livestock_care",
            "long_guns_rifles_carbines_shotguns",
            "archery_bows_crossbows",
            "land_navigation_cartography",
            "camouflage_concealment",
            "automotive_small_engine_mechanics",
            "carpentry_woodworking",
            "driving_wheeled_tracked",
            "small_boat_seamanship",
        ],
    };

    // Branch-specific Special Operations augmentations
    if resolved == Some(MilSpecialOperations) {
        match track {
            CareerTermTrack::MilitaryNavy | CareerTermTrack::MilitaryCoastGuard => {
                for extra in ["scuba_combat_diving", "small_boat_seamanship"] {
                    if !skills.contains(&extra) {
                        skills.push(extra);
                    }
                }
            }
            CareerTermTrack::MilitarySpaceForce => {
                for extra in ["zero_g_eva_operations", "orbital_satellite_systems_ops"] {
                    if !skills.contains(&extra) {
                        skills.push(extra);
                    }
                }
            }
            CareerTermTrack::MilitaryAirForce => {
                for extra in [
                    "piloting_fixed_wing_rotary",
                    "electronic_warfare_sigint_comms",
                ] {
                    if !skills.contains(&extra) {
                        skills.push(extra);
                    }
                }
            }
            _ => {}
        }
    }

    // Commissioned Officer command, staff logistics & leadership overlay
    if track.is_military_service()
        && resolved_grade == Some(MilitaryServiceGrade::CommissionedOfficer)
    {
        for cmd_skill in [
            "persuasion_fast_talk",
            "leadership_command",
            "bureaucracy_administration_logistics",
        ] {
            if !skills.contains(&cmd_skill) {
                skills.push(cmd_skill);
            }
        }
    }

    skills
}
