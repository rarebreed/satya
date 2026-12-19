//! Canonical `2d20xN` Cascade task resolution rule enums shared across
//! `satya-schema`, `satya-engine-core`, `satya-signaling`, `satya-web`, and `satya-py`.

crate::define_flexible_wire_enum! {
    /// Carry-over propagation rule governing how `mod_{n+1}` is calculated from step `n` in the `2d20xN` Cascade.
    ///
    /// Origin: `docs/ttrpg/01-foundation/probability_and_calibration.md` (§2.1–§2.2),
    /// `docs/ttrpg/01-foundation/mathematical_notation_glossary.md` (§2.1), and
    /// `docs/ttrpg/02-core-mechanics/cascading_d20_and_tasks.md` (§3.1–§3.2).
    #[derive(Default)]
    pub enum CarryMode [count = 3] {
        /// 1-step Markov memory (`mod_{n+1}` depends only on whether step `n` rolled over or under `C`).
        #[default]
        MarkovStep => ("markov_step", "Markov Step"),
        /// Compounding momentum (`mod_{n+1} = mod_n + step_mod`).
        CumulativeSnowball => ("cumulative_snowball", "Cumulative Snowball"),
        /// Exact difference carry (`mod_{n+1} = Y_n - C`, or `C - Y_n` when `invert_feedback = true`).
        LinearMargin => ("linear_margin", "Linear Margin"),
    }
}

impl CarryMode {
    /// Computes the carry-over modifier $\text{mod}_{n+1}$ propagated from step $n$.
    #[inline]
    pub const fn next_mod(
        self,
        mod_n: i32,
        yn: i32,
        characteristic_c: i32,
        eff_over: i32,
        eff_under: i32,
        sign: i32,
    ) -> i32 {
        let step_delta = if yn > characteristic_c {
            eff_over
        } else if yn < characteristic_c {
            eff_under
        } else {
            0
        };
        match self {
            Self::MarkovStep => step_delta,
            Self::CumulativeSnowball => mod_n + step_delta,
            Self::LinearMargin => sign * (yn - characteristic_c),
        }
    }
}

crate::define_flexible_wire_enum! {
    /// Botch / complication evaluation rule for cascading `2d20xN` resolution.
    ///
    /// Origin: `docs/ttrpg/01-foundation/probability_and_calibration.md` (§2, §4.3),
    /// `docs/ttrpg/01-foundation/mathematical_notation_glossary.md` (§2.1–§2.2), and
    /// `docs/ttrpg/02-core-mechanics/cascading_d20_and_tasks.md` (§3.2–§4.1).
    #[derive(Default)]
    pub enum BotchRule [count = 3] {
        /// Monotonic / Anti-Paradox rule: when `successes == 0`, failure severity is determined by the closest pair
        /// to `C_eff` across all `N` pairs, using a `2 * max(2, K / 5)` clean-miss buffer (`8` pts on `2d20`) before
        /// `max(2, K / 5)`-point (`4`-pt) tiers (`0..=5`).
        #[default]
        ClosestMiss => ("closest_miss", "Closest Miss"),
        /// Skill-buffered physical dice bound breach: `Y_n > 2K + N` (in Roll-Under) or `Y_n < 2 - N` (in Roll-Over).
        CeilingBreach => ("ceiling_breach", "Ceiling Breach"),
        /// Relative overrun: `Y_n > C_eff + K` (in Roll-Under) or `Y_n < C_eff - K` (in Roll-Over).
        OverrunK => ("overrun_k", "Overrun K"),
    }
}

impl BotchRule {
    /// Resolves effective botch severity from `(succ, raw_botch, min_miss_tier)`.
    #[inline]
    pub const fn effective_botches(self, succ: i32, raw_botch: i32, min_miss_tier: i32) -> i32 {
        if matches!(self, Self::ClosestMiss) && succ == 0 {
            min_miss_tier
        } else {
            raw_botch
        }
    }
}

crate::define_flexible_wire_enum! {
    /// Tie-breaking and margin-interaction rule for Contested Cascade Task Resolution.
    ///
    /// Origin: `docs/ttrpg/01-foundation/probability_and_calibration.md` (§6.1–§6.3) and
    /// `docs/ttrpg/02-core-mechanics/cascading_d20_and_tasks.md` (§4.1–§4.2, §5).
    #[derive(Default)]
    pub enum ContestedTieRule [count = 3] {
        /// Recommended Hybrid Rule: positive ties succeed at a grazing cost; GM botches rescue player clean misses and cushion player botches into `CleanFailure` when `ΔM >= 0`.
        #[default]
        HybridSignedMargin => ("hybrid_signed_margin", "Hybrid Signed Margin"),
        /// Strict Signed Margin ($M_P > M_{GM}$): positive ties fail; GM botches still rescue player clean misses.
        StrictSignedMargin => ("strict_signed_margin", "Strict Signed Margin"),
        /// Active Player Wins Positive Ties ($S_P \ge S_{GM} \ge 1$).
        ActivePlayerWinsTies => ("active_player_wins_ties", "Active Player Wins Ties"),
    }
}

crate::define_flexible_wire_enum! {
    /// Wire-level GM resistance mode requested for a roll (`tiered_single_pair`, `full_cascade`, or `uncontested`).
    #[derive(Default)]
    pub enum RollResistanceMode [count = 3] {
        /// Default 1-pair tiered GM resistance roll ($\text{TN}_{GM} = 21 - \Delta_{\text{ext}}$).
        #[default]
        TieredSinglePair => ("tiered_single_pair", "Tiered Single Pair"),
        /// Full multi-pair cascade for active NPC opponents.
        FullCascade => ("full_cascade", "Full Cascade"),
        /// Uncontested self-roll (`"uncontested"` or `"none"`).
        Uncontested => ("uncontested", "Uncontested", aliases: ["none"]),
    }
}
