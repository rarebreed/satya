import marimo

__generated_with = "0.25.2"
app = marimo.App(width="full")


@app.cell
def _():
    import pathlib
    import sys

    import marimo as mo
    import plotly.graph_objects as go
    from plotly.subplots import make_subplots

    repo_root = pathlib.Path(__file__).resolve().parent.parent
    src_dir = repo_root / "src"
    if src_dir.exists() and str(src_dir) not in sys.path:
        sys.path.insert(0, str(src_dir))

    from satya_ml.dice_probabilities import (
        compute_contested_cascade_odds,
        compute_stats,
        paired_list_cascade_pmfs,
        paired_list_signed_margin_pmfs,
        plot_cascade_final_pair_and_trap,
        plot_clt_sum_pools,
        plot_contested_bimodality_preservation,
        plot_contested_difficulty_sweep,
        plot_exploding_dice,
        plot_four_factor_task_comparison,
        plot_multiplicative_lognormal,
        plot_order_statistics_and_chaos,
        plot_paired_list_watershed,
        plot_positive_vs_negative_feedback,
        plot_signed_margin_spectrum,
        plot_success_counting_and_satya_d20,
        sarle_bimodal_threshold,
        using_satya_py_backend,
    )

    return (
        compute_contested_cascade_odds,
        compute_stats,
        go,
        make_subplots,
        mo,
        paired_list_signed_margin_pmfs,
        plot_cascade_final_pair_and_trap,
        plot_clt_sum_pools,
        plot_contested_bimodality_preservation,
        plot_contested_difficulty_sweep,
        plot_exploding_dice,
        plot_four_factor_task_comparison,
        plot_multiplicative_lognormal,
        plot_order_statistics_and_chaos,
        plot_paired_list_watershed,
        plot_positive_vs_negative_feedback,
        plot_signed_margin_spectrum,
        plot_success_counting_and_satya_d20,
        sarle_bimodal_threshold,
        using_satya_py_backend,
    )


@app.cell
def _(mo, using_satya_py_backend):
    backend_badge = (
        "Rust `satya_py` PyO3 Extension Active (`crates/satya-py`)"
        if using_satya_py_backend()
        else "Pure-Python DP Engine (`src/satya_ml/dice_probabilities.py`)"
    )
    mo.md(f"""
    # Satya CARPG: Dice Mechanics & Probability Distribution Topologies

    > **Active Probability Engine**: {backend_badge}

    This reactive **Marimo** notebook progresses from general dice distribution topologies through the single-side cascade into Satya's **final canonical Always-Contested `2d20xN` + 1-Pair Tiered GM Resistance** system (`docs/ttrpg/01-foundation/probability_and_calibration.md`), showing how mechanics alter the **actual probability distribution family** (skewness, kurtosis, modality, and tail behavior) rather than merely shifting a Gaussian bell curve.

    All probability distributions are computed **exactly** (zero Monte Carlo sampling noise) via combinatorial and dynamic-programming engines in `crates/satya-engine` (`satya_py`) / `src/satya_ml/dice_probabilities.py` and rendered interactively with **Plotly**.
    """)
    return


@app.cell
def _(mo, plot_clt_sum_pools):
    mo.vstack(
        [
            mo.md(
                """
                ## 1. Additive & Negative Dice Pools: Why the Central Limit Theorem Forces a Bell Curve
                - **$1\\text{d}6$**: Flat **Uniform** distribution ($\\text{kurtosis} = -1.27$).
                - **$2\\text{d}6$**: Symmetric **Triangular** distribution ($\\text{kurtosis} = -0.63$).
                - **$4\\text{d}6$ and $3\\text{d}6 - 2\\text{d}6$ (Negative Dice)**: Rapidly converge to a **Gaussian (Normal)** distribution ($\\text{skewness} = 0$, $\\text{excess kurtosis} \\to 0$).
                """
            ),
            mo.ui.plotly(plot_clt_sum_pools()),
        ]
    )
    return


@app.cell
def _(mo, plot_success_counting_and_satya_d20):
    mo.vstack(
        [
            mo.md(
                """
                ## 2. Success-Counting Pools ($N\\text{d}K \\ge T$) & Legacy Roll-Under d20 Pool
                - **Small Pool + Extreme Target Number ($p = 0.2$ or $p = 0.8$)**: Strongly skewed (Poisson-like).
                - **Moderate/Large Pool ($12\\text{d}10 \\ge 6$)**: Collapses back into a symmetric Gaussian bell curve.
                - **Right Subplot (Legacy / Comparative Roll-Under d20 Pool)**: Pre-cascade benchmark (`d20 <= TN` with natural `1` = **2 successes**), shown for comparison against Satya's final `2d20xN` roll-over cascade below.
                """
            ),
            mo.ui.plotly(plot_success_counting_and_satya_d20()),
        ]
    )
    return


@app.cell
def _(mo, plot_exploding_dice):
    mo.vstack(
        [
            mo.md(
                """
                ## 3. Exploding Dice: Geometric Staircases & Gumbel Extreme Value Tails
                - **Left Subplot (Single Exploding d6)**: Introduces strong **positive skewness**, an exponentially decaying right tail, and zero-probability gaps at multiples of $6$ ($6, 12, 18\\dots$).
                - **Right Subplot (Keep-Highest of $N$ Exploding Dice)**: Converges to a permanently asymmetric **Gumbel (Extreme Value Type I)** distribution.
                """
            ),
            mo.ui.plotly(plot_exploding_dice()),
        ]
    )
    return


@app.cell
def _(mo, plot_order_statistics_and_chaos):
    mo.vstack(
        [
            mo.md(
                """
                ## 4. Non-Additive Selection: Discrete Beta Order Statistics & Bimodal U-Curves
                - **Left Subplot (Roll $5\\text{d}20$, Keep $k$-th Die)**: Maps to a discretized $\\text{Beta}(k, N-k+1)$ distribution bounded on $1..20$.
                - **Right Subplot (Center-Distance & Median-Gated Selection)**:
                  - **Focused (`closest` to $10.5$)**: Sharp tent peak in the middle.
                  - **Chaotic (`furthest` from $10.5$)**: Inverts the bell curve into a **bimodal U-shaped distribution** where $1$ and $20$ are the dominant peaks.
                  - **Median-Gated $3\\text{d}20$**: Uses the middle die as a gate between $\\max$ and $\\min$, creating **two distinct humps** with a valley in the middle.
                """
            ),
            mo.ui.plotly(plot_order_statistics_and_chaos()),
        ]
    )
    return


@app.cell
def _(mo, plot_paired_list_watershed):
    mo.vstack(
        [
            mo.md(
                """
                ## 5. Cascade Mechanics Tutorial (`2d6` Illustration): Characteristic $C$ as a Bimodal Repeller
                Two lists of $N$ dice are rolled ($A_1\\dots A_N$ and $B_1\\dots B_N$; illustrated here on `2d6` with $C=7$ before scaling to `2d20`). At each index $n$, the paired sum $Y_n = A_n + B_n + \\text{mod}_n$ is compared to threshold $C$:
                - If $Y_n < C$, we **subtract** $\\delta_{\\text{under}}$ from pair $n+1$ (pushing $n+1$ *further under* $C$).
                - If $Y_n > C$, we **add** $\\delta_{\\text{over}}$ to pair $n+1$ (pushing $n+1$ *further over* $C$).
                """
            ),
            mo.ui.plotly(plot_paired_list_watershed(num_pairs=5, sides=6)),
        ]
    )
    return


@app.cell
def _(mo, plot_cascade_final_pair_and_trap):
    mo.vstack(
        [
            mo.md(
                """
                ## 6. Cascade Final Value ($Y_N$) & The Linear Margin Trap (`2d6` Tutorial)
                - **Left Subplot**: Non-linear step carry ($\\pm 4$) splits the final pair $Y_N$ into **two distinct humps** straddling $C=7$.
                - **Right Subplot (The Linear Margin Trap)**: Carrying the exact linear margin $(Y_n - C)$ yields **Lévy's Arcsine U-curve** for success counts (gold bars), but telescopes into a Gaussian bell curve if you only inspect the final value $Y_N$ (red line).
                """
            ),
            mo.ui.plotly(plot_cascade_final_pair_and_trap(num_pairs=5, sides=6)),
        ]
    )
    return


@app.cell
def _(mo, plot_positive_vs_negative_feedback):
    mo.vstack(
        [
            mo.md(
                """
                ## 7. Flipping the Rule (`invert_feedback=True`, `2d6` Tutorial): Recoil Spike & Homeostatic Attractor
                When rolling **under** $C$ adds $+\\delta$ to step $n+1$ and rolling **over** $C$ subtracts $-\\delta$ from step $n+1$, $C$ flips from a **Bimodal Repeller** into a **Homeostatic Attractor**:
                - **Left Subplot**: Streaks are suppressed, compressing success counts into a razor-sharp **Sub-Binomial Spike**.
                - **Right Subplot**: In `cumulative_snowball` mode, $C=11$ acts like a magnet, pulling the $2\\text{d}6$ peak away from $7$ and locking it directly onto $C=11$!
                """
            ),
            mo.ui.plotly(plot_positive_vs_negative_feedback(num_pairs=5, sides=6)),
        ]
    )
    return


@app.cell
def _(mo, plot_multiplicative_lognormal):
    mo.vstack(
        [
            mo.md(
                """
                ## 8. Multiplicative Dice Pools ($d_1 \\times d_2 \\times d_3$): Log-Normal Heavy Tails
                Multiplying dice invokes the **Multiplicative Central Limit Theorem ($\\to$ Log-Normal)**, compressing low rolls and stretching a heavy tail to the right.
                """
            ),
            mo.ui.plotly(plot_multiplicative_lognormal()),
        ]
    )
    return


@app.cell(hide_code=True, expand_output=True)
def _(mo, plot_four_factor_task_comparison):
    mo.vstack(
        [
            mo.md(
                """
                ## 9. Uncontested Baseline Four-Factor Cascade ($2\\text{d}20\\times N$, Roll-Over)
                Uses the **Canonical Satya Universal Target $T_0 = 31$ on $2\\text{d}20$** ($K = 20$, average roll $21$, human median $C = 10$, $\\delta_{\\text{over}} = +6$, $\\delta_{\\text{under}} = 6 + \\Delta_{\\text{int}}$), where each pair succeeds when:
                $$A_n + B_n + \\text{Carry}_n > \\text{TN}_{\\text{eff}} \\;\\; (\\text{with } \\text{TN}_{\\text{eff}} = 31 - C + \\Delta_{\\text{ext}})$$
                - **Rolling OVER $\\text{TN}_{\\text{eff}}$ (Success)**: Score $+1$ Success and **add $+\\delta_{\\text{over}}$ (`+6`)** to pair $n+1$.
                - **Rolling UNDER $\\text{TN}_{\\text{eff}}$ (Miss)**: Score $0$ Successes and **subtract $-\\delta_{\\text{under}}$ (`-4` to `-16`)** from pair $n+1$.
                """
            ),
            mo.ui.plotly(
                plot_four_factor_task_comparison(
                    characteristic_c=10,
                    external_mod=0,
                    sides=20,
                    num_pairs=5,
                )
            ),
        ]
    )
    return


@app.cell(hide_code=True, expand_output=True)
def _(mo, plot_signed_margin_spectrum):
    mo.vstack(
        [
            mo.md(
                """
                ## 10. Degrees of Failure & Success: Full `-N` to `+N` Signed Outcome Spectrum (`2d20`)
                - **Anti-Paradox Closest-Miss Rule (`8`-point $2 \\times K/5 = 8$ Clean-Miss Buffer + `4`-point tiers below $\\text{TN}_{\\text{eff}}$ when `Successes == 0`)**:
                  Failure severity is determined by **how close the character's *best* pair got to $\\text{TN}_{\\text{eff}}$** across all $N$ pairs ($Y_{\\text{best}} = \\max_n Y_n$). Missing by `0–7` points (`~1σ` of `2d20`) is a **Clean Miss (`0`)**, and rolling more pairs $N$ strictly decreases both overall failure probability and botch severity.
                - **Skill-Buffered Floor Breach (`Y_n < 2 - N`)**: Skill $N$ absorbs up to $N$ points of negative carry before a stumble triggers a floor breach (`raw_botches`). Fresh Masters ($N \\ge 6$) never randomly floor-breach, whereas fatigue/wounds ($\\Delta_{\\text{int}} > 0$) re-introduce complication risk (`SuccessWithComplication`) if the cascade still scores at least `1` success.
                """
            ),
            mo.ui.plotly(
                plot_signed_margin_spectrum(
                    characteristic_c=10,
                    external_mod=0,
                    sides=20,
                    num_pairs=5,
                )
            ),
        ]
    )
    return


@app.cell(hide_code=True, expand_output=True)
def _(
    mo,
    plot_contested_bimodality_preservation,
    plot_contested_difficulty_sweep,
):
    mo.vstack(
        [
            mo.md(
                """
                ## 11. Final `2d20xN` Always-Contested System: 1-Pair Tiered GM Resistance & Epistemic Fog of War
                In Satya's final resolution architecture ([Section 6 of `probability_and_calibration.md`](docs/ttrpg/01-foundation/probability_and_calibration.md)), **every task is contested** to preserve epistemic fog of war:
                - **Player Rolls Against Known Personal Target ($\\text{TN}_P$)**: $\\text{TN}_P = 31 - C_P + \\Delta_{\\text{tool}}$ (incorporating known tool/loadout modifiers $\\Delta_{\\text{tool}}$, never hidden task difficulty).
                - **GM Secretly Rolls 1-Pair Tiered Resistance Against Hidden $\\text{TN}_{GM}$**: $\\text{TN}_{GM} = 21 - \\Delta_{\\text{ext}}$, using **`4`-point ($K/5 = 4$) over-tiers** (`S_GM` for beating $\\text{TN}_{GM}$) and a symmetric **`8`-point Clean-Miss buffer** before `4`-point under-botches (`B_GM` when missing by `8+` points).
                - **Net-Margin Botch Gate (`ΔM < 0`) & 1-Pair Tiered Shape**: A losing player botch/breach only becomes `BotchFailure` when net margin $\\Delta M = M_P - M_{GM} < 0$; a larger GM botch cushions minor slips into `CleanFailure`. In `CumulativeSnowball` (`N_P=5, C_P=10`), uncontested player outcomes are starkly bimodal (`BC = 0.744`), while `1-Pair Tiered GM` produces a smooth unimodal plateau (`BC = 0.437`) without the `3-Pair Full GM` `+2` peak-cancellation spike (`BC = 0.491`), driving the **7-Way `HybridSignedMargin` Matrix**.
                """
            ),
            mo.ui.plotly(plot_contested_bimodality_preservation()),
            mo.ui.plotly(plot_contested_difficulty_sweep()),
        ]
    )
    return


@app.cell
def _(mo):
    c_skill_slider = mo.ui.slider(
        start=1, stop=10, step=1, value=3, label="Player Skill Level (N_P Pairs)"
    )
    c_control_slider = mo.ui.slider(
        start=1, stop=20, step=1, value=10, label="Player Controlling Characteristic (C_P)"
    )
    c_internal_slider = mo.ui.slider(
        start=-2, stop=10, step=1, value=0, label="Internal Modifier (Delta_int -> -delta_under = -(6 + Delta_int))"
    )
    c_tool_slider = mo.ui.slider(
        start=-4, stop=8, step=1, value=0, label="Known Tool / Loadout Mod (Delta_tool -> shifts TN_P)"
    )
    c_external_slider = mo.ui.slider(
        start=-10, stop=16, step=1, value=0, label="Hidden External Difficulty (Delta_ext -> shifts TN_GM)"
    )
    c_gm_mode_dropdown = mo.ui.dropdown(
        options={
            "1-Pair Tiered GM Resistance (Default)": "tiered_single_pair",
            "Active NPC Full Cascade": "full_cascade",
        },
        value="1-Pair Tiered GM Resistance (Default)",
        label="GM Resistance Mode",
    )
    c_gm_pairs_slider = mo.ui.slider(
        start=1, stop=8, step=1, value=3, label="Active NPC Skill Pairs (N_GM, used in Full Cascade)"
    )
    c_gm_step_slider = mo.ui.slider(
        start=2, stop=6, step=1, value=4, label="GM Over/Under Tier Step Size (Default = 4)"
    )
    c_carry_mode_dropdown = mo.ui.dropdown(
        options=["markov_step", "cumulative_snowball", "linear_margin"],
        value="markov_step",
        label="Cascade Carry Mode",
    )
    c_tie_rule_dropdown = mo.ui.dropdown(
        options={
            "Hybrid Signed Margin (Canonical 7-Way)": "hybrid_signed_margin",
            "Strict Signed Margin": "strict_signed_margin",
            "Active Player Wins Ties": "active_player_wins_ties",
        },
        value="Hybrid Signed Margin (Canonical 7-Way)",
        label="Contested Tie Rule",
    )

    mo.vstack(
        [
            mo.md("## 12. Reactive Always-Contested `2d20xN` Sandbox (Canonical Final System)"),
            mo.hstack(
                [
                    mo.vstack(
                        [
                            mo.md("**Player Factors (`TN_P = 31 - C_P + Delta_tool`)**"),
                            c_skill_slider,
                            c_control_slider,
                            c_internal_slider,
                            c_tool_slider,
                        ]
                    ),
                    mo.vstack(
                        [
                            mo.md("**GM Resistance (`TN_GM = 21 - Delta_ext`)**"),
                            c_external_slider,
                            c_gm_mode_dropdown,
                            c_gm_pairs_slider,
                            c_gm_step_slider,
                        ]
                    ),
                    mo.vstack(
                        [
                            mo.md("**Resolution Rules**"),
                            c_carry_mode_dropdown,
                            c_tie_rule_dropdown,
                        ]
                    ),
                ],
                justify="space-around",
            ),
        ]
    )
    return (
        c_carry_mode_dropdown,
        c_control_slider,
        c_external_slider,
        c_gm_mode_dropdown,
        c_gm_pairs_slider,
        c_gm_step_slider,
        c_internal_slider,
        c_skill_slider,
        c_tie_rule_dropdown,
        c_tool_slider,
    )


@app.cell(hide_code=True)
def _(
    c_carry_mode_dropdown,
    c_control_slider,
    c_external_slider,
    c_gm_mode_dropdown,
    c_gm_pairs_slider,
    c_gm_step_slider,
    c_internal_slider,
    c_skill_slider,
    c_tie_rule_dropdown,
    c_tool_slider,
    compute_contested_cascade_odds,
    go,
    make_subplots,
    mo,
    sarle_bimodal_threshold,
):
    c_tn_p = 31 - c_control_slider.value + c_tool_slider.value
    c_tn_gm = 21 - c_external_slider.value
    c_delta_under = 6 + c_internal_slider.value
    c_odds = compute_contested_cascade_odds(
        player_skill_n=c_skill_slider.value,
        player_control_c=c_control_slider.value,
        player_internal_mod=c_internal_slider.value,
        player_known_tool_mod=c_tool_slider.value,
        gm_pairs=c_gm_pairs_slider.value,
        hidden_external_difficulty=c_external_slider.value,
        tie_rule=c_tie_rule_dropdown.value,
        carry_mode=c_carry_mode_dropdown.value,
        gm_mode=c_gm_mode_dropdown.value,
        gm_over_tier_step=c_gm_step_slider.value,
    )

    c_margin_pmf = c_odds["net_signed_margin_pmf"]
    c_xs = sorted(c_margin_pmf.keys())
    c_ys = [c_margin_pmf[m] * 100 for m in c_xs]
    c_colors = [
        "#fb7185" if m < 0 else ("#fbbf24" if m == 0 else ("#34d399" if m <= 2 else "#38bdf8"))
        for m in c_xs
    ]

    c_outcomes = [
        ("Extraordinary", c_odds["prob_extraordinary_success"] * 100, "#38bdf8"),
        ("Clean Win", c_odds["prob_clean_success"] * 100, "#34d399"),
        ("Floor Breach", c_odds["prob_floor_breach_partial"] * 100, "#a78bfa"),
        ("Grazing Tie", c_odds["prob_grazing_tie_partial"] * 100, "#fbbf24"),
        ("Lucky Break", c_odds["prob_lucky_break_partial"] * 100, "#f472b6"),
        ("Clean Fail", c_odds["prob_clean_failure"] * 100, "#94a3b8"),
        ("Botch Fail", c_odds["prob_botch_failure"] * 100, "#fb7185"),
    ]

    fig_contested = make_subplots(
        rows=1,
        cols=2,
        subplot_titles=(
            f"Net Signed Margin Delta M = M_P - M_GM (TN_P={c_tn_p} vs. TN_GM={c_tn_gm})",
            "7-Way Contested Outcome Breakdown (%)",
        ),
    )
    fig_contested.add_trace(
        go.Bar(
            x=c_xs,
            y=c_ys,
            name="Net Margin (%)",
            marker_color=c_colors,
        ),
        row=1,
        col=1,
    )
    fig_contested.add_trace(
        go.Bar(
            x=[name for name, _, _ in c_outcomes],
            y=[val for _, val, _ in c_outcomes],
            name="Outcome Share (%)",
            marker_color=[col for _, _, col in c_outcomes],
        ),
        row=1,
        col=2,
    )
    fig_contested.update_xaxes(
        title_text="Net Signed Margin (Rose <0, Amber 0, Emerald +1..2, Cyan >=+3)",
        dtick=1,
        row=1,
        col=1,
    )
    fig_contested.update_yaxes(title_text="Probability (%)", row=1, col=1)
    fig_contested.update_xaxes(title_text="Contested Outcome Kind", row=1, col=2)
    fig_contested.update_yaxes(title_text="Probability (%)", row=1, col=2)
    fig_contested.update_layout(
        template="plotly_dark",
        paper_bgcolor="#0f172a",
        plot_bgcolor="#1e293b",
        font=dict(color="#e2e8f0"),
        height=460,
        showlegend=False,
    )

    c_stats = c_odds["net_margin_stats"]
    c_bc = c_odds["bimodality_coefficient"]
    bc_thresh = sarle_bimodal_threshold()
    c_bc_tag = (
        f"Bimodal (> {bc_thresh:.3f})"
        if c_bc > bc_thresh
        else f"Unimodal / Peaked (<= {bc_thresh:.3f})"
    )

    mo.vstack(
        [
            mo.md(
                f"""
                **Contested Resolution Summary (`TN_P = {c_tn_p}`, `TN_GM = {c_tn_gm}`, `delta_over = +6`, `delta_under = -{c_delta_under}`):**
                - **Total Win (`All Wins + Partials`)**: `{c_odds['prob_total_win'] * 100:.2f}%` | **Clean + Extraordinary Win**: `{c_odds['prob_clean_or_extraordinary_win'] * 100:.2f}%` (`Extraordinary`: `{c_odds['prob_extraordinary_success'] * 100:.2f}%`, `Clean`: `{c_odds['prob_clean_success'] * 100:.2f}%`)
                - **Partial Successes**: `{c_odds['prob_partial_success'] * 100:.2f}%` (`GrazingTie`: `{c_odds['prob_grazing_tie_partial'] * 100:.2f}%`, `LuckyBreak`: `{c_odds['prob_lucky_break_partial'] * 100:.2f}%`, `FloorBreach`: `{c_odds['prob_floor_breach_partial'] * 100:.2f}%`)
                - **Clean Failure**: `{c_odds['prob_clean_failure'] * 100:.2f}%` | **Botch Failure**: `{c_odds['prob_botch_failure'] * 100:.2f}%`
                - **Net Margin Moments (`Delta M`)** — Mean: `{c_stats['mean']:+.2f}` | Std: `{c_stats['std']:.2f}` | Skewness: `{c_stats['skewness']:+.2f}` | Excess Kurtosis: `{c_stats['excess_kurtosis']:+.2f}` | **Sarle's BC**: `{c_bc:.3f}` *({c_bc_tag})*
                """
            ),
            mo.ui.plotly(fig_contested),
        ]
    )
    return


@app.cell
def _(mo):
    num_pairs_slider = mo.ui.slider(
        start=1, stop=8, step=1, value=3, label="1. Skill — Chain Length (N Pairs)"
    )
    characteristic_slider = mo.ui.slider(
        start=1, stop=20, step=1, value=10, label="2. Controlling Characteristic (C — Higher is Better!)"
    )
    internal_mod_slider = mo.ui.slider(
        start=-2, stop=10, step=1, value=0, label="3. Internal Character Mod (Fatigue / Shock -> adds to miss penalty)"
    )
    external_mod_slider = mo.ui.slider(
        start=-10, stop=16, step=1, value=0, label="4. External Task Mod (Difficulty -> raises TN_eff)"
    )
    delta_over_slider = mo.ui.slider(
        start=0, stop=10, step=1, value=6, label="Cascade Bonus: delta_over (Added to n+1 when > TN_eff)"
    )
    delta_under_slider = mo.ui.slider(
        start=0, stop=10, step=1, value=6, label="Base Cascade Penalty: delta_under (Subtracted from n+1 when < TN_eff)"
    )
    die_sides_dropdown = mo.ui.dropdown(
        options={
            "d6 (2d6 avg=7, Fixed T_0=14)": 6,
            "d8 (2d8 avg=9, Fixed T_0=18)": 8,
            "d10 (2d10 avg=11, Fixed T_0=22)": 10,
            "d12 (2d12 avg=13, Fixed T_0=26)": 12,
            "d20 (2d20 avg=21, Canonical Satya T_0=31)": 20,
        },
        value="d20 (2d20 avg=21, Canonical Satya T_0=31)",
        label="Die Size (dK)",
    )
    mode_dropdown = mo.ui.dropdown(
        options=["markov_step", "cumulative_snowball", "linear_margin"],
        value="markov_step",
        label="Propagation Mode",
    )
    botch_rule_dropdown = mo.ui.dropdown(
        options={
            "Closest Miss (8-pt buffer + 4-pt tiers — Anti-Paradox)": "closest_miss",
            "Skill-Buffered Floor/Ceiling Breach (Y_n < 2 - N or > 2K + N)": "ceiling_breach",
            "Overrun Margin (|Y_n - TN| > K)": "overrun_k",
        },
        value="Closest Miss (8-pt buffer + 4-pt tiers — Anti-Paradox)",
        label="Botch / Failure Severity Rule",
    )
    margin_agg_dropdown = mo.ui.dropdown(
        options={
            "Piecewise (+Successes if >0, else -Botches)": "piecewise_zero_floor",
            "Net Difference (Successes - Botches)": "net_difference",
        },
        value="Piecewise (+Successes if >0, else -Botches)",
        label="Signed Margin Formula",
    )
    roll_under_checkbox = mo.ui.checkbox(
        value=False, label="Legacy Roll-Under Mode (Unchecked = Standard Roll-Over!)"
    )
    invert_feedback_checkbox = mo.ui.checkbox(
        value=False, label="Invert Feedback (Recoil / Attractor Mode)"
    )

    mo.vstack(
        [
            mo.md("## 13. Exploratory Single-Side (Uncontested) Mechanics Sandbox"),
            mo.hstack(
                [
                    mo.vstack(
                        [
                            mo.md("**4 Task Factors**"),
                            num_pairs_slider,
                            characteristic_slider,
                            internal_mod_slider,
                            external_mod_slider,
                        ]
                    ),
                    mo.vstack(
                        [
                            mo.md("**Cascade Step Levers (`delta_over` / `delta_under`)**"),
                            delta_over_slider,
                            delta_under_slider,
                            die_sides_dropdown,
                        ]
                    ),
                    mo.vstack(
                        [
                            mo.md("**Resolution & Botch Rules**"),
                            mode_dropdown,
                            botch_rule_dropdown,
                            margin_agg_dropdown,
                            roll_under_checkbox,
                            invert_feedback_checkbox,
                        ]
                    ),
                ],
                justify="space-around",
            ),
        ]
    )
    return (
        botch_rule_dropdown,
        characteristic_slider,
        delta_over_slider,
        delta_under_slider,
        die_sides_dropdown,
        external_mod_slider,
        internal_mod_slider,
        invert_feedback_checkbox,
        margin_agg_dropdown,
        mode_dropdown,
        num_pairs_slider,
        roll_under_checkbox,
    )


@app.cell(hide_code=True)
def _(
    botch_rule_dropdown,
    characteristic_slider,
    compute_stats,
    delta_over_slider,
    delta_under_slider,
    die_sides_dropdown,
    external_mod_slider,
    go,
    internal_mod_slider,
    invert_feedback_checkbox,
    make_subplots,
    margin_agg_dropdown,
    mo,
    mode_dropdown,
    num_pairs_slider,
    paired_list_signed_margin_pmfs,
    roll_under_checkbox,
):
    sides_k = die_sides_dropdown.value
    fixed_t0 = 31 if sides_k == 20 else (2 * sides_k + 2)
    if roll_under_checkbox.value:
        # Roll-Under: Y_n < C - Ext
        threshold_eff = characteristic_slider.value - external_mod_slider.value
        eff_delta_over = max(0, delta_under_slider.value + internal_mod_slider.value)
        eff_delta_under = delta_over_slider.value
        threshold_label = f"C_eff={threshold_eff}"
    else:
        # Roll-Over (Default): (Y_n + C - Ext > T_0) <=> (Y_n > T_0 - C + Ext)
        threshold_eff = fixed_t0 - characteristic_slider.value + external_mod_slider.value
        eff_delta_over = delta_over_slider.value
        eff_delta_under = max(0, delta_under_slider.value + internal_mod_slider.value)
        threshold_label = f"TN_eff={threshold_eff} (T_0={fixed_t0} - C={characteristic_slider.value} + Ext={external_mod_slider.value})"

    res_live = paired_list_signed_margin_pmfs(
        num_pairs=num_pairs_slider.value,
        sides=sides_k,
        characteristic_c=threshold_eff,
        delta_over=eff_delta_over,
        delta_under=eff_delta_under,
        mode=mode_dropdown.value,
        count_under_as_success=roll_under_checkbox.value,
        invert_feedback=invert_feedback_checkbox.value,
        botch_rule=botch_rule_dropdown.value,
        margin_aggregation=margin_agg_dropdown.value,
    )

    m_stats = compute_stats(res_live.signed_margin_pmf)
    y_stats = compute_stats(res_live.final_pair_value_pmf)

    margin_xs = list(range(-max(5, num_pairs_slider.value), num_pairs_slider.value + 1))
    margin_ys = [res_live.signed_margin_pmf.get(m, 0.0) * 100 for m in margin_xs]
    bar_colors = [
        "#fb7185" if m < 0 else ("#fbbf24" if m == 0 else "#34d399")
        for m in margin_xs
    ]

    fig_live = make_subplots(
        rows=1,
        cols=2,
        subplot_titles=(
            f"Signed Margin (-{max(5, num_pairs_slider.value)}..+{num_pairs_slider.value}) | {threshold_label}",
            f"Final Pair Effective Value Y_{num_pairs_slider.value} (Higher = Better in Roll-Over)",
        ),
    )
    fig_live.add_trace(
        go.Bar(
            x=margin_xs,
            y=margin_ys,
            name="Signed Margin (%)",
            marker_color=bar_colors,
        ),
        row=1,
        col=1,
    )
    fig_live.add_trace(
        go.Bar(
            x=list(res_live.final_pair_value_pmf.keys()),
            y=[v * 100 for v in res_live.final_pair_value_pmf.values()],
            name="Final Pair Y_N (%)",
            marker_color="#38bdf8",
        ),
        row=1,
        col=2,
    )
    fig_live.update_xaxes(
        title_text="Net Signed Margin (Red <0 = Botch Failure, Amber 0 = Clean Miss, Green >0 = Success)",
        dtick=1,
        row=1,
        col=1,
    )
    fig_live.update_yaxes(title_text="Probability (%)", row=1, col=1)
    fig_live.update_xaxes(title_text="Final Pair Value (Y_N)", row=1, col=2)
    fig_live.update_yaxes(title_text="Probability (%)", row=1, col=2)
    fig_live.update_layout(
        template="plotly_dark",
        paper_bgcolor="#0f172a",
        plot_bgcolor="#1e293b",
        font=dict(color="#e2e8f0"),
        height=460,
        showlegend=False,
    )

    mo.vstack(
        [
            mo.md(
                f"""
                **Outcome Breakdown (`{threshold_label}`, `delta_over = +{eff_delta_over}`, `delta_under = -{eff_delta_under}`):**
                - **Total Success (`>= +1`)**: `{res_live.prob_any_success * 100:.1f}%` *(including **Success at a Cost / Complication**: `{res_live.prob_success_with_complication * 100:.1f}%`)*
                - **Clean Failure (`0` — No Success, No Botch)**: `{res_live.prob_clean_failure * 100:.1f}%`
                - **Botch / Setback Failure (`<= -1` — Severe/Catastrophic)**: `{res_live.prob_botch_failure * 100:.1f}%`
                - **Signed Margin Moments** — Mean: `{m_stats.mean:+.2f}` | Std: `{m_stats.std:.2f}` | Skewness: `{m_stats.skewness:+.2f}` | Excess Kurtosis: `{m_stats.excess_kurtosis:+.2f}`
                """
            ),
            mo.ui.plotly(fig_live),
        ]
    )
    return


if __name__ == "__main__":
    app.run()
