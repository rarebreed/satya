# Probability, Distribution Topology & `2d20` Calibration in Satya

> **Rust Engine Implementation**: [`crates/satya-engine-core/src/dice_probabilities.rs`](../../../crates/satya-engine-core/src/dice_probabilities.rs) (`CarryMode`, `compute_stats`, `paired_list_signed_margin_pmfs`, `paired_list_cascade_pmfs`) and [`crates/satya-engine-core/src/contested_cascade.rs`](../../../crates/satya-engine-core/src/contested_cascade.rs) (`GmResistanceMode`, `ContestedTieRule`, `contested_2d20_cascade_pmfs`).  
> **Guided Play Example**: See [Guide 02: Cascading `2d20` Dice, Fog of War & Always-Contested Tasks](../../ttrpg-examples/02-cascading-dice-and-tasks.md).

Dice are a tool to inject uncertainty, risk, and surprise into a roleplaying game. Whenever a character attempts an action where the outcome is uncertain and meaningful, the game's resolution engine must answer two questions:
1. **Did the character succeed or fail?**
2. **By how much?** (Did they barely scrape by, achieve a masterwork triumph, fail cleanly, or suffer a catastrophic botch?)

Most tabletop RPGs answer these questions using one of two classic probability distributions:
- **Flat Uniform Rolls (`1d20 + Modifier` vs. Target Number):** Every number on the die is equally likely. Modifiers simply shift the win/loss cutoff linearly, producing "swingy" outcomes where mastery only shifts a flat threshold.
- **Additive Bell Curves (`3d6` or `NdK` Summed Pools):** By the Central Limit Theorem (CLT), summing independent dice rapidly converges to a symmetric **Gaussian (normal) bell curve**. Modifiers only shift the mean ($\mu$) or scale the variance ($\sigma^2$); the fundamental shape of the curve never changes.

In **Satya**—a Computer-Assisted RPG (CARPG)—we want the **shape (topology) of the probability distribution itself** (its skewness, modality, and tail behavior) to reflect the narrative reality of the task. A master performing a routine task, a novice attempting a desperate gamble, and an exhausted veteran fighting through injury should not just sit at different points on the same bell curve—they should experience fundamentally different probability distributions.

This chapter details the mathematical foundation and calibration rationale behind Satya's **`2d20xN` Cascade Mechanic** (for definitions of all mathematical variables and subscripts such as $\text{TN}_P$, $\text{TN}_{GM}$, $C_P$, $\delta_{\text{over}}$, and $\delta_{\text{under}}$, see the **[Mathematical Notation, Variables & Formula Glossary](mathematical_notation_glossary.md)**; for the step-by-step gameplay procedure, task gates, and worked examples, see **[Core `2d20xN` Cascade & Task Resolution](../02-core-mechanics/cascading_d20_and_tasks.md)**).

---

## 1. Mathematical Structure of the `2d20xN` Cascade Process

![Cascading 2d20 Momentum Roll — Two contrasting pairs of matte 20-sided dice resting across olive-grey felt beside stacked brass tally tokens and an analog stopwatch](../../assets/113_cascading_2d20_momentum_style_b.webp#half)

Instead of rolling a single die or summing an independent pool, a task roll in Satya consists of $N$ sequential **pairs** of 20-sided dice (`K = 20`), where **$N \in [1, 8]$ is the character's Skill Level**:
$$\text{List A} = (A_1, A_2, \dots, A_N), \qquad \text{List B} = (B_1, B_2, \dots, B_N)$$

At each step $n \in \{1, \dots, N\}$, the unmodified pair sum $X_n = A_n + B_n$ ranges from **$2$ to $40$**, forming a discrete triangular probability mass function (PMF) centered at its exact 50% mean of **$21$**.

### 1.1 Midpoint-Anchored Roll-Over Targets ($\text{TN}_P$ and Hidden $\text{TN}_{GM}$)
Because each step sums **two** `d20` dice ($K = 20$, mean $21$) while a character's Controlling Characteristic $C_P$ (**Control of the Player**) is measured on a `1–20` scale (with the human population average at **$C_P = 10$**), the base target is anchored at $1.5K + 1 = 31$ so that an average character ($C_P = 10$) using standard equipment ($\Delta_{\text{tool}} = 0$, **Known Tool Modifier**) needs the exact `2d20` midpoint of **$21$**:

$$\text{TN}_P = (1.5K + 1) - C_P + \Delta_{\text{tool}} = 31 - C_P + \Delta_{\text{tool}}$$

where:
- **$\text{TN}_P$ (`Target Number of the Player`):** The known roll-over threshold the player's pair total $Y_n$ must beat at each step $n$.
- **$C_P$ (`Controlling Characteristic of the Player`):** The player's governing attribute (`1–20` scale; higher $C_P$ lowers $\text{TN}_P$).
- **$\Delta_{\text{tool}}$ (`Known Tool & Loadout Modifier`):** Equipment bonus or penalty known to the player before rolling (`-4` smart-rig to `+8` improvised).

To preserve **epistemic fog of war** (see [Section 6](#6-always-contested-task-resolution--the-1-pair-tiered-gm-resistance-rule)), **Hidden External Task Difficulty ($\Delta_{\text{ext}}$)** does **not** shift the player's target number $\text{TN}_P$. Instead, the player always rolls their sequential cascade against their known personal target $\text{TN}_P$, while the Game Master secretly rolls an opposing **GM Resistance Roll** ($X_{GM} = A_{GM} + B_{GM}$) against the **Target Number of the Game Master ($\text{TN}_{GM}$)**:

$$\text{TN}_{GM} = 21 - \Delta_{\text{ext}} \qquad \left(\text{equivalent to an opposing GM Controller } C_{GM} = 10 + \Delta_{\text{ext}}\right)$$

*(When evaluating uncontested baseline curves or known-difficulty benchmarks in Sections 4–5, $\text{TN}_{\text{eff}} = 31 - C + \Delta_{\text{ext}}$ denotes the **Effective Uncontested Target Number** on a single-side roll).*

### 1.2 State Transition & Carry-Over Topology (`markov_step` vs. `cumulative_snowball`)
The pairs are evaluated sequentially from $n = 1$ to $N$ using the effective pair total $Y_n = A_n + B_n + \text{Carry}_n$ against $\text{TN}_{\text{eff}}$ (starting with $\text{Carry}_1 = 0$):

```mermaid
flowchart LR
    P1["Pair 1: Y₁ = A₁ + B₁"] --> C1{"Y₁ ≥ TN_eff?"}
    C1 -- "Yes (+1 Success)" --> Over["Carry = +δ_over (+6)"]
    C1 -- "No (0 Successes)" --> Under["Carry = -δ_under (-4 to -16)"]
    Over --> P2["Pair 2: Y₂ = A₂ + B₂ + Carry"]
    Under --> P2
    P2 --> C2{"Y₂ ≥ TN_eff?"}
    C2 -- "Yes (+1 Success)" --> NextOver["Next Carry = +δ_over"]
    C2 -- "No (0 Successes)" --> NextUnder["Next Carry = -δ_under"]
```

Satya supports two primary state-transition modes in [`paired_list_signed_margin_pmfs`](../../../src/satya_ml/dice_probabilities.py) and [`crates/satya-engine-core/src/dice_probabilities.rs`](../../../crates/satya-engine-core/src/dice_probabilities.rs):
- **Single-Step Markov Carry (`markov_step` / `CarryMode::MarkovStep` — Standard Resolution):**
  Pair $n$ receives a single $+\delta_{\text{over}}$ (`+6`) if Pair $n-1$ succeeded, or a single $-\delta_{\text{under}}$ ($-(6 + \Delta_{\text{int}})$) if Pair $n-1$ failed. Mathematically, this forms a **first-order Markov chain** over `{Success, Failure}` states. It allows a skilled character who misses Pair 1 to fight through the $-\delta_{\text{under}}$ penalty on Pair 2 or 3, recover their footing, and flip the cascade back into positive $+\delta_{\text{over}}$ momentum.
- **Cumulative Snowball Carry (`cumulative_snowball` / `CarryMode::CumulativeSnowball` — High-Stakes Resolution):**
  Carry-over compounds across every step ($\text{Carry}_{n+1} = \text{Carry}_n \pm \delta$, yielding `+6, +12, +18...` on streaks of success, or `-6, -12, -18...` on streaks of failure). This splits the probability distribution into a stark **bimodal (U-shaped) distribution** where early momentum snowballs into effortless mastery and early failure locks out recovery.

---

## 2. Eliminating the "Skilled Botch Paradox"

![Watchmaker Mastery — Steady weathered hands seating a delicate brass escapement wheel under a jeweler's loupe without random catastrophic slips](../../assets/114_watchmaker_mastery_no_botch_style_c.webp#quarter-left)

In many dice-pool RPGs (such as classic *World of Darkness* or *Shadowrun* variants), rolling more dice for higher skill accidentally increases the probability of rolling `1`s—penalizing masters for rolling more dice. Satya eliminates this paradox through two complementary mathematical properties of `BotchRule`:

1. **Monotonic Worst-Case Recovery (`closest_miss` / `BotchRule::ClosestMiss` — Default):**
   - A botch failure **only occurs when `total_successes == 0`**.
   - Severity is determined by the character's **best attempt across all $N$ pairs**, $Y_{\text{best}} = \max(Y_1, \dots, Y_N)$, using a symmetric **`8`-point ($2 \times K/5 = 8$, `~1σ` of `2d20`) Clean-Miss Buffer** before $4$-point ($K/5 = 4$) botch tiers below $\text{TN}_{\text{eff}}$:
     - If $\text{TN}_{\text{eff}} - 7 \le Y_{\text{best}} < \text{TN}_{\text{eff}}$ (missing by $0\text{–}7$ points), the result is **`0` (Clean Failure / Near Miss)**.
     - Every additional $4$-point tier starting at $8+$ points below $\text{TN}_{\text{eff}}$ adds `-1` botch severity (`8–11` $\to$ `-1`, `12–15` $\to$ `-2`, …, `24+` $\to$ `-5`).
   - **Proof of Monotonicity:** Because $\max(Y_1, \dots, Y_N, Y_{N+1}) \ge \max(Y_1, \dots, Y_N)$ for every realization of $Y_{N+1}$, adding another skill pair $N \to N+1$ **strictly decreases** both overall failure probability and botch severity across every tier.
2. **Skill-Buffered Floor Breach (`ceiling_breach` & `SuccessWithComplication`):**
   - Because two `d20` dice have a physical minimum sum of $2$ and Skill $N$ absorbs up to $N$ points of negative stumble carry, an adjusted pair total $Y_n = A_n + B_n + \text{Carry}_n$ triggers a **Floor Breach (`raw_botches += 1`)** only when **$Y_n < 2 - N$**.
   - A fresh Grandmaster ($N \ge 6$, threshold $2 - N \le -4$) never suffers random floor breaches ($Y_n \ge 2 - 6 = -4$), whereas fatigue, wounds, or strain ($\Delta_{\text{int}} > 0$) push $-\delta_{\text{under}}$ down to `-16` (`min Y_n = -14`), re-introducing genuine floor-breach risk when compromised.
   - When `total_successes >= 1` **and** `raw_botches >= 1`, the cascade produces **`SuccessWithComplication` (`OutcomeTier::PartialSuccess`)**—modeling a skilled operator who recovers from a severe stumble to complete the task, but suffers strain, noise, or equipment wear from the floor-breach step.

---

## 3. Orthogonal Roles of the Four Task Factors

Rather than inventing arbitrary target numbers for different tasks (e.g., *"Picking this lock is TN 15, shooting at 100m is TN 28"*), Satya uses a **single universal baseline target** ($\text{TN}_0 = 21$ at average $C = 10$) and separates every check into four factors, each governing a distinct topological property of the PMF:

| Task Factor | Game Variable | Mathematical Role in the Cascade | Effect on the Probability Distribution |
| :--- | :--- | :--- | :--- |
| **1. Skill Level** *(or raw Attribute check at $N=1$)* | $N \in [1, 8]$ | Number of `2d20` pairs rolled by the player | Expands the right tail (`+1` to `+N` successes), increases `E[Margin]`, and provides extra Markov steps to recover from an early miss. |
| **2. Controlling Characteristic** *(or composite $\lfloor(C_1+C_2)/2\rfloor$)* | $C_P \in [1, 20]$ | Shifts player's personal target $\text{TN}_P = 31 - C_P + \Delta_{\text{tool}}$ | Shifts the player's success threshold on **every pair** simultaneously (including Pair 1, before any carry penalty can trigger). |
| **3. Internal Character Modifiers** *(Fatigue, Wound Shock, Dissonance)* | $\Delta_{\text{int}} \in [-2, +10]$ | Increases failure penalty: $\delta_{\text{under}} = 6 + \Delta_{\text{int}}$ | **Zero penalty on Pair 1**; if the character succeeds immediately, fatigue never slows them down. If they miss Pair 1, recovery becomes drastically harder and floor-breach risk spikes. |
| **4a. Known Tool / Loadout Modifier** *(Smart-Optics, Masterwork vs. Improvised Kit)* | $\Delta_{\text{tool}} \in [-4, +8]$ | Shifts player's known target $\text{TN}_P = 31 - C_P + \Delta_{\text{tool}}$ | Transparently adjusts the player's personal target based on gear the character knows they are holding. |
| **4b. Hidden External Difficulty** *(Lock Quality, Countermeasures, Weather, Hazard Severity)* | $\Delta_{\text{ext}} \in [-10, +16]$ | Shifts the GM's hidden resistance target $\text{TN}_{GM} = 21 - \Delta_{\text{ext}}$ | Shifts the opposing GM resistance distribution (`S_GM` and `B_GM`) without revealing the obstacle's true rating to the player. |

---

## 4. Core Calibration Decisions for `K = 20`

### 4.1 Why `K = 20` Over `K = 10` or `K = 100`?
Combinatorial sweeps across $K \in \{10, 20, 100\}$ demonstrate that when $C = 0.5K$ and $\delta = 0.3K$ are scaled proportionally to $K$, the cascade probabilities are **nearly scale-invariant** (differing by `< 1.6%` between `d10` and `d20`).
We chose **`K = 20`** because:
- It provides **twice the granularity of `K = 10`** for differentiating character attributes ($4\dots 18$ vs. $2\dots 9$) and fine-grained environmental/equipment modifiers ($\pm 1, \pm 2$) without saturating the scale.
- It avoids the two-digit mental arithmetic bloat of summing `2d100` pairs (`2..200`), keeping `2d20` sums (`2..40`) fast and intuitive.

### 4.2 Controlling Characteristic ($C$) Calibration Table
- **Theoretical Scale:** `1` to `20` (mapped linearly from the underlying `0.0–100.0` spectrum)
- **Playable Human Range:** **`4` to `18`** (`1–3` is severely impaired; `19–20` is augmented/transhuman)
- **Population Average:** **`C = 10`** (sets $\text{TN}_{\text{eff}} = 21$ at $\Delta_{\text{ext}} = 0$)

| Characteristic $C$ | Narrative Tier | Base $\text{TN}_{\text{eff}}$ ($\Delta_{\text{ext}}=0$) | Pair 1 Success Chance (`2d20`) | Skill $N=3$ Success Chance (`markov_step`) |
|---:|:---|---:|---:|---:|
| **4** | Feeble / Severely Impaired (Playable Min) | 27 | 22.75% | 33.95% |
| **6** | Weak / Below Average | 25 | 30.00% | 45.87% |
| **8** | Slightly Below Average | 23 | 38.25% | 58.18% |
| **10** | **Human Average** | **21** | **47.50%** | **70.10%** |
| **12** | Capable / Above Average | 19 | 57.25% | 80.38% |
| **14** | Gifted / Exceptional | 17 | 66.00% | 88.14% |
| **16** | Heroic / Elite | 15 | 73.75% | 93.58% |
| **18** | Peak Human (Playable Max) | 13 | 80.50% | 96.93% |

### 4.3 Skill Level ($N$) Calibration Table
Skill levels across the population follow a **positively skewed (right-skewed) pyramid**: most people have little formal training (`1–3`), seasoned professionals sit at `4–5`, and true grandmasters (`8`) are rare.

| Skill Level $N$ | Narrative Tier | `P(Succ >= 1)` ($C=10, \delta=\pm 6$) | `P(BotchFail)` (`closest_miss`) | `P(Succ+Botch)` *(Complication)* | Expected Margin `E[Margin]` |
|---:|:---|---:|---:|---:|---:|
| **1** | Untrained / Novice Talent (`TAL`) | 47.50% | 19.50% | 0.00% | +0.17 |
| **2** | Apprentice / Dabbler | 60.68% | 8.34% | 0.00% | +0.85 |
| **3** | **Competent / Journeyman (Trained Avg)** | **70.10%** | **3.56%** | **0.32%** | **+1.40** |
| **4** | **Professional (Operative Avg)** | **77.25%** | **1.52%** | **0.44%** | **+1.90** |
| **5** | **Veteran / Specialist** | **82.69%** | **0.65%** | **0.26%** | **+2.40** |
| **6** | Expert | 86.83% | 0.28% | 0.00% | +2.88 |
| **7** | Master | 89.98% | 0.12% | 0.00% | +3.37 |
| **8** | **Grandmaster (Standard Max)** | **92.37%** | **0.05%** | **0.00%** | **+3.85** |
| **10** | Mythic Cap | 95.59% | 0.01% | 0.00% | +4.81 |

### 4.4 Cascade Step Sizes ($\delta_{\text{over}}, \delta_{\text{under}}$) & Internal Modifiers ($\Delta_{\text{int}}$)
- **Baseline Success Bonus ($\delta_{\text{over}}$):** **`+6`** ($0.3K$, with complementary `KNO` $\to$ `PHY` setup synergy boosting $\delta_{\text{over}}$ to **`+8`**).
  - *Mathematical Note:* In `markov_step`, changing $\delta_{\text{over}}$ (`+4` to `+10`) does **not** alter `P(Succ >= 1)` because $\delta_{\text{over}}$ only triggers *after* the first success is already achieved. Instead, higher $\delta_{\text{over}}$ increases **expected total successes (`E[Margin]`)** and insulates the character against subsequent floor-breach complications (`P(Succ+Botch)`).
- **Baseline Failure Penalty ($\delta_{\text{base}}$):** **`6`** ($0.3K$).
- **Internal Character Penalty Modifier ($\Delta_{\text{int}} \in [-2, +10]$):** Added directly to $\delta_{\text{under}} = 6 + \Delta_{\text{int}}$, giving a total $-\delta_{\text{under}}$ range of **`-4` (Focused / Conviction Surge) to `-16` (Critically Exhausted / Agonized)**:

| Internal State | $\Delta_{\text{int}}$ | Total $-\delta_{\text{under}}$ | Skill $N=3$ `P(Succ>=1)` | Skill $N=3$ `P(BotchFail)` | Skill $N=5$ `P(Succ>=1)` | Skill $N=8$ `P(Succ>=1)` |
|:---|---:|---:|---:|---:|---:|---:|
| **Focused / Conviction Surge** | -2 | **-4** | 75.26% | 2.25% | 88.23% | 96.14% |
| **Fresh (Standard Baseline)** | 0 | **-6** | **70.10%** | **3.56%** | **82.69%** | **92.37%** |
| **Winded / Distracted** | +4 | **-10** | 60.78% | 7.44% | 69.84% | 79.67% |
| **Battered / Shaken** | +6 | **-12** | 56.96% | 9.56% | 63.50% | 71.50% |
| **Exhausted / Agonized (Max)** | +10 | **-16** | **51.66%** | **13.60%** | **53.57%** | **56.29%** |

---

## 5. Control ($C$) vs. Skill ($N$): Sensitivity Analysis

A foundational design question is how natural capability (**Controlling Characteristic $C$**) compares to training (**Skill Level $N$**) in determining task outcomes. Below is the exact 2D probability matrix for `P(Succ >= 1)` in `markov_step` ($\delta_{\text{over}} = +6, \delta_{\text{under}} = -6, \Delta_{\text{ext}} = 0$):

| Control $C$ | $\text{TN}_{\text{eff}}$ | Skill $N=1$ | Skill $N=2$ | Skill $N=3$ | Skill $N=4$ | Skill $N=5$ | Skill $N=6$ | Skill $N=7$ | Skill $N=8$ | **Skill Swing ($N=1\dots 8$)** |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **4 (Min)** | 27 | 22.75% | 28.71% | **33.95%** | 38.80% | 43.30% | 47.46% | 51.32% | 54.90% | **`+32.15%`** |
| **6** | 25 | 30.00% | 38.62% | **45.87%** | 52.25% | 57.88% | 62.85% | 67.23% | 71.09% | **`+41.09%`** |
| **8** | 23 | 38.25% | 49.42% | **58.18%** | 65.42% | 71.40% | 76.35% | 80.44% | 83.83% | **`+45.58%`** |
| **10 (Avg)** | 21 | **47.50%** | **60.68%** | **70.10%** | **77.25%** | **82.69%** | **86.83%** | **89.98%** | **92.37%** | **`+44.87%`** |
| **12** | 19 | 57.25% | 71.30% | **80.38%** | 86.58% | 90.82% | 93.72% | 95.71% | 97.06% | **`+39.81%`** |
| **14** | 17 | 66.00% | 80.11% | **88.14%** | 92.92% | 95.78% | 97.48% | 98.50% | 99.10% | **`+33.10%`** |
| **16** | 15 | 73.75% | 87.14% | **93.58%** | 96.79% | 98.40% | 99.20% | 99.60% | 99.80% | **`+26.05%`** |
| **18 (Max)** | 13 | 80.50% | 92.36% | **96.93%** | 98.76% | 99.50% | 99.80% | 99.92% | 99.97% | **`+19.47%`** |
| **Control Swing ($C=4\dots 18$)** | **$-14$ TN** | **`+57.75%`** | **`+63.65%`** | **`+62.98%`** | **`+59.96%`** | **`+56.20%`** | **`+52.34%`** | **`+48.60%`** | **`+45.07%`** | *(Playable $C$ span)* |

### Key Design Takeaways
1. **Control ($C$) Dominates `P(Succ >= 1)` Across the Full Range (`+62.98%` vs. `+44.87%`):**
   Because $C$ lowers $\text{TN}_{\text{eff}}$ on **Pair 1** (before any $-\delta_{\text{under}}$ penalty exists) as well as every subsequent pair, a character with low Control ($C = 4 \implies \text{TN}_{\text{eff}} = 27$) who misses Pair 1 faces an effective target of $27 + 6 = 33$ on Pair 2 (only a `7.0%` chance per recovery roll). Even a Grandmaster ($N = 8$) with $C = 4$ only achieves `54.90%` `P(Succ >= 1)`.
2. **Early Skill Ranks ($N = 1 \to 3$) Give the Largest Per-Point Boost (`+13.18%` and `+9.42%`):**
   At $C = 10$, buying the first rank of training ($N = 1 \to 2$) jumps success odds by **`+13.18%`**, and $N = 2 \to 3$ adds **`+9.42%`**, whereas $+1$ to Control $C$ adds **`+5.55%`**. Beyond $N = 5$, extra skill ranks show diminishing returns on `P(Succ >= 1)`.
3. **Skill ($N$) Controls the Ceiling of Excellence (`E[Margin]`):**
   A naturally gifted novice ($C = 18, N = 1$) has an **`80.50%`** chance of getting `1` success, but has a **`0%` chance** of ever scoring `2+` successes (`E[Margin] = +0.69`). A trained specialist ($C = 10, N = 5$) has a similar **`82.69%`** chance of succeeding, but averages **`+2.35` successes** and can chain up to **`+5` masterwork successes**.

---

## 6. Always-Contested Task Resolution & The 1-Pair Tiered GM Resistance Rule

![Epistemic Fog of War — Player rolling known 2d20 pairs in warm lamp light opposite a matte referee screen concealing the GM's single opposing roll](../../assets/115_fog_of_war_gm_screen_style_c.webp#half)

A core pillar of Satya's design philosophy is **Epistemic Fog of War**: a player knows their own capability ($N_P, C_P$), internal state ($\Delta_{\text{int}}$), and equipment ($\Delta_{\text{tool}}$), so they can feel how smoothly or clumsily their own execution went—but they should **never know for certain whether a high roll was enough to beat an unknown obstacle, or whether a `0`-success miss was rescued by an environmental flaw**.

> **See this in play**: [Guide 02 — The Heart of Satya: Known `TN_P` vs. Hidden `TN_GM`](../../ttrpg-examples/02-cascading-dice-and-tasks.md#3-the-heart-of-satya-known-tn_p-vs-hidden-tn_gm) walks through a live lock-bypass check showing both sides of the GM screen.

### 6.1 Why 1-Pair Tiered GM Resistance Beats Convolving Two Multi-Pair Cascades

If the GM rolled an independent multi-pair cascade ($N_{GM} = 3$) against the player's cascade ($N_P = 5$), the net margin $\Delta M = M_P - M_{GM}$ would be the **cross-correlation (convolution of $P_P(m)$ with $P_{GM}(-m)$)** of two multi-step distributions:
- **Variance Inflation & Skewness Cancellation:** Because $\text{Var}(M_P - M_{GM}) = \text{Var}(M_P) + \text{Var}(M_{GM})$ and the third central moment subtracts ($\mu_3(M_P - M_{GM}) = \mu_3(M_P) - \mu_3(M_{GM})$), a symmetric multi-pair GM cascade cancels out the player's negative skewness and pulls the net distribution back toward a Gaussian bell curve.
- **Valley In-Filling in High-Stakes (`CumulativeSnowball`) Mode:** In uncontested `CumulativeSnowball` ($N_P = 5, C_P = 10$), the player's distribution is starkly bimodal (**Sarle's Bimodality Coefficient $\text{BC} = 0.744 > 0.555$**, skewness `-0.037`), with peaks at `0` and `+5` separated by a deep bimodal valley. If the GM also rolls a bimodal $N_{GM} = 3$ cascade (peaks at `0` and `+3`), then **`Player High (+5) - GM High (+3) = +2`** and **`Player Low (0) - GM Low (0) = 0`** dump probability mass directly into an artificial `+2` spike inside the valley—collapsing $\text{BC}$ from **`0.744` down to `0.491`**!

By contrast, when the GM rolls a **Single `2d20` Pair (`1-Pair Tiered GM Resistance`)** for environmental and passive tasks:
- The GM's single `2d20` roll is a compact, unimodal triangular distribution with no multi-step carry-over (`BC = 0.437`, negative skewness `-0.077`), avoiding the `3-Pair Full GM` `+2` peak-cancellation spike.
- It preserves exact `4`-point diagonal shift-invariance across difficulty tiers while requiring only **one hidden `2d20` roll** from the GM.

### 6.2 The Canonical 4-Point Over-Tier & 8-Point-Buffered Under-Botch Formula (`TieredSinglePair { step_size: 4 }`)

If a single-pair GM roll only ever generated `0` or `1` success, it would saturate on **Challenging ($\Delta_{\text{ext}} = +4$)** and **Hard ($\Delta_{\text{ext}} = +8$)** tasks once $\Delta_{\text{ext}}$ is moved off the player's target number—because a competent player ($N_P = 3$ pairs, $C_P = 10$) rolling against their personal $\text{TN}_P = 21$ achieves `2+` successes **`48.00%`** of the time, which a binary `0/1` GM roll could never beat!

To give the GM's single `2d20` roll ($X_{GM} = A_{GM} + B_{GM}$, where $A_{GM}, B_{GM} \in [1, 20]$ are the GM's two `d20` dice) full multi-success scaling and symmetric `8`-point (`~1σ`) botch depth against $\text{TN}_{GM} = 21 - \Delta_{\text{ext}}$:
- **GM Resistance Successes ($S_{GM}$ — Over-Tiers of `4` Points):**
  When the GM's hidden `2d20` sum $X_{GM} = A_{GM} + B_{GM}$ beats $\text{TN}_{GM}$ ($X_{GM} > \text{TN}_{GM}$ in strict mode, or $\ge$ in roll-over), let $S_{GM}$ be the **GM's Success Count**, $B_{GM}$ be the **GM's Botch Count**, and $M_{GM}$ be the **GM's Signed Margin**:
  $$S_{GM} = 1 + \left\lfloor \frac{X_{GM} - \text{TN}_{GM} - 1}{4} \right\rfloor, \qquad B_{GM} = 0, \qquad M_{GM} = +S_{GM}$$
  - Rolling $1\text{–}4$ points over $\text{TN}_{GM}$ scores **`1` GM Success** ($S_{GM} = 1, M_{GM} = +1$).
  - Rolling $5\text{–}8$ points over $\text{TN}_{GM}$ scores **`2` GM Successes** ($S_{GM} = 2, M_{GM} = +2$).
  - Rolling $9\text{–}12$ points over $\text{TN}_{GM}$ scores **`3` GM Successes** ($S_{GM} = 3, M_{GM} = +3$, and so on, up to `5+` on extreme difficulties).
- **GM Clean `0` or Environmental Botch ($B_{GM}$ — Symmetric `8`-Point Clean Buffer + `4`-Point Under-Tiers):**
  When $X_{GM} \le \text{TN}_{GM}$:
  $$S_{GM} = 0, \qquad B_{GM} = \begin{cases} 0 & \text{if } \text{TN}_{GM} - X_{GM} < 8 \\ \min\!\left(5,\; 1 + \left\lfloor \dfrac{\text{TN}_{GM} - X_{GM} - 8}{4} \right\rfloor\right) & \text{if } \text{TN}_{GM} - X_{GM} \ge 8 \end{cases}, \qquad M_{GM} = -B_{GM}$$
  - Missing by $0\text{–}7$ points ($\text{TN}_{GM} - 7 \le X_{GM} \le \text{TN}_{GM}$) is a **GM Clean `0`** ($B_{GM} = 0, M_{GM} = 0$).
  - Missing by $8+$ points ($\text{TN}_{GM} - X_{GM} \ge 8$) is a **GM Botch** ($B_{GM} \in [1, 5], M_{GM} \in [-1, -5]$), representing an unexpected weak spot, structural flaw, or momentary lapse in the obstacle!

### 6.3 The 7-Way Contested Outcome Matrix (`ContestedTieRule::HybridSignedMargin`)

Comparing the **Player's cascade result $(S_P, B_P, M_P)$**—where $S_P$ is Player Success Count, $B_P$ is Player Skill-Buffered Floor-Breach Count, and $M_P$ is Player Signed Margin—against the **GM's hidden roll $(S_{GM}, B_{GM}, M_{GM})$** with **Net Contested Signed Margin $\Delta M = M_P - M_{GM}$** yields seven distinct narrative and mechanical outcomes (`ContestedOutcomeKind`):

| Contested Outcome (`ContestedOutcomeKind`) | `OutcomeTier` | Mathematical Condition | Narrative & Mechanical Meaning |
| :--- | :--- | :--- | :--- |
| **1. `ExtraordinarySuccess`** | `EXTRAORDINARY_SUCCESS` | $S_P > S_{GM}$, $\Delta M \ge +3$, and $(B_P = 0 \text{ or } M_{GM} < 0)$ | **Masterwork Triumph:** Decisive victory (`-15%` duration per net success above 1, silent execution, bonus yield, or `-4` $\Delta_{\text{ext}}$ setup synergy). Note that a GM botch ($M_{GM} < 0$) boosts $\Delta M = S_P - (-B_{GM}) = S_P + B_{GM}$ and cancels a player floor breach! |
| **2. `CleanSuccess`** | `SUCCESS` | $S_P > S_{GM}$, $1 \le \Delta M \le 2$, and $(B_P = 0 \text{ or } M_{GM} < 0)$ | **Clean Professional Execution:** The player cleanly overcomes the obstacle's resistance with no complication. |
| **3. `SuccessWithFloorBreach`** | `PARTIAL_SUCCESS` | $S_P > S_{GM}$, $B_P \ge 1$, and $M_{GM} \ge 0$ | **Success with Stumble Complication:** The player out-rolled the GM's successes, but suffered an uncancelled Skill-buffered floor breach ($Y_n < 2 - N_P$) during their cascade (tool wear, noise, or `+2` $\Delta_{\text{int}}$ strain). |
| **4. `GrazingTieSuccess`** | `PARTIAL_SUCCESS` | $S_P = S_{GM} \ge 1$ | **Positive Tie (Success at a Minor Cost):** Both the player and the obstacle pushed to the same positive tier ($1\text{–}1$, $2\text{–}2$, $3\text{–}3$). The player succeeds by the skin of their teeth, incurring `+25%` Tick Cost (`TC`), minor noise, or reduced effect. |
| **5. `LuckyBreakSuccess`** | `PARTIAL_SUCCESS` | $S_P = 0, M_P = 0$ (Player Clean Miss) **and** $M_{GM} < 0$ (GM Botch) | **GM Botch Rescues Player Near-Miss:** The player stalled (`0` successes, `0` botches), **but** the environment/obstacle critically failed (a corroded lock pin sheared in their favor, a guard glanced away at a notification). The player scrapes through by sheer luck! |
| **6. `CleanFailure`** | `FAILURE` | $(S_P < S_{GM}, M_P \ge 0, B_P = 0)$ **or** $(M_P = 0 \text{ and } M_{GM} = 0)$ **or** $((M_P < 0 \text{ or } B_P \ge 1) \text{ and } \Delta M \ge 0)$ | **Clean Failure / Cushioned Slip:** The obstacle held firm without catastrophic fallout—including when a player botch or floor breach is cushioned by a larger GM botch ($\Delta M \ge 0$); time (`TC`) is spent. |
| **7. `BotchFailure`** | `CRITICAL_FAILURE` | $(M_P < 0 \text{ or } (S_P < S_{GM} \text{ and } B_P \ge 1))$ **and** $\Delta M < 0$ | **Catastrophic Botch:** The player failed to overcome the obstacle, botched (or suffered a floor breach on a failed attempt), **and** finished net-negative against the GM ($\Delta M < 0$). |

### 6.4 Calibration Sweep Across Skill Levels ($N_P = 1 \dots 8$, $C_P = 10, \Delta_{\text{ext}} = 0$)

Below is the exact combinatorial distribution for an average character ($C_P = 10 \implies \text{TN}_P = 21$) against a Standard Benchmark obstacle ($\Delta_{\text{ext}} = 0 \implies \text{TN}_{GM} = 21$) under the **1-Pair Tiered GM Resistance Rule (`4`-pt over-tiers, `8`-pt clean-miss buffer)**:

| Skill $N_P$ | Uncontested `P(S>=1)` | **Contested `TotalWin%`** *(All Wins + Partials)* | **`CleanWin%`** ($S_P > S_{GM}$, No Breach) | **`ExtrWin%`** ($\Delta M \ge +3$) | **`GrazeTie%`** ($S_P = S_{GM} \ge 1$) | **`LuckyBrk%`** ($M_P=0, M_{GM}<0$) | **`FlrBrch%`** ($S_P>S_{GM}, B_P\ge 1$) | `CleanFail%` | `BotchFail%` | Expected Net `E[ΔM]` |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **1** | 47.50% | **39.69%** | **24.94%** | 4.28% | 8.31% | 6.44% | 0.00% | 43.51% | 16.81% | -0.55 |
| **2** | 60.68% | **53.25%** | **37.99%** | 9.14% | 9.22% | 6.04% | 0.00% | 39.44% | 7.31% | +0.13 |
| **3 (Avg)** | **70.10%** | **63.14%** | **48.58%** | **19.87%** | **9.31%** | **5.14%** | **0.11%** | **33.42%** | **3.44%** | **+0.68** |
| **4** | 77.25% | **70.69%** | **57.46%** | 28.86% | 8.92% | 4.14% | 0.17% | 27.69% | 1.62% | +1.19 |
| **5** | 82.69% | **76.45%** | **64.93%** | 37.22% | 8.16% | 3.25% | 0.11% | 22.87% | 0.68% | +1.68 |
| **6** | 86.83% | **80.98%** | **71.09%** | 44.99% | 7.38% | 2.51% | 0.00% | 18.79% | 0.23% | +2.17 |
| **7** | 89.98% | **84.63%** | **76.07%** | 52.05% | 6.63% | 1.93% | 0.00% | 15.28% | 0.10% | +2.65 |
| **8 (Max)** | 92.37% | **87.57%** | **80.21%** | 58.36% | 5.88% | 1.48% | 0.00% | 12.38% | 0.04% | +3.14 |

### 6.5 Diagonal Shift-Invariance & Epistemic Uncertainty Table

Because Satya's difficulty tiers ($\Delta_{\text{ext}} \in \{-8, -4, 0, +4, +8, +12, +16\}$) and the GM's over/under tiers (`4` points) use the **exact same 4-point quantum**, shifting difficulty by one tier ($\Delta_{\text{ext}} \to \Delta_{\text{ext}} + 4$) shifts the GM's entire success distribution by **exactly one column (`diagonal shift-invariance`)**:

| Hidden Difficulty Tier | $\Delta_{\text{ext}}$ | Hidden $\text{TN}_{GM}$ | `P(GM >= 1)` *(Threatens $S_P=1$)* | `P(GM >= 2)` *(Threatens $S_P=2$)* | `P(GM >= 3)` *(Threatens $S_P=3$)* | `P(GM >= 4)` | `P(GM >= 5)` | `P(GM Botch < 0)` *(Rescues $M_P=0$!)* | $N_P=3, C_P=10$ **`CleanWin%`** | $N_P=3, C_P=10$ **`TotalWin%`** |
| :--- |---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Trivial / Routine** | `-8` | `29` | 16.50% | 7.00% | 1.50% | 0.00% | 0.00% | **52.50%** | 64.41% | 82.05% |
| **Easy** | `-4` | `25` | 30.00% | 16.50% | 7.00% | 1.50% | 0.00% | **34.00%** | 57.89% | 73.47% |
| **Standard Benchmark** | **`0`** | **`21`** | **47.50%** | **30.00%** | **16.50%** | **7.00%** | **1.50%** | **19.50%** | **48.58%** | **63.14%** |
| **Challenging** | `+4` | `17` | 66.00% | 47.50% | 30.00% | 16.50% | 7.00% | **9.00%** | 37.15% | 51.06% |
| **Hard** | `+8` | `13` | 80.50% | 66.00% | 47.50% | 30.00% | 16.50% | **2.50%** | 25.35% | 37.89% |
| **Extreme** | `+12` | `9` | 91.00% | 80.50% | 66.00% | 47.50% | 30.00% | **0.00%** | 15.07% | 25.41% |
| **Heroic** | `+16` | `5` | 97.50% | 91.00% | 80.50% | 66.00% | 47.50% | **0.00%** | 7.58% | 15.10% |

This guarantees **bidirectional epistemic uncertainty** on every roll:
1. **Even when the player rolls all `3` out of `3` successes ($S_P = 3$):** They still face a **`16.50%`** chance of a tie/loss on a Standard task, **`30.00%`** on a Challenging task, **`47.50%`** on a Hard task, and **`66.00%`** on an Extreme task.
2. **Even when the player rolls `0` successes (a Clean Near-Miss, $M_P = 0$):** They are **not guaranteed to fail**—there is a **`19.50%`** chance on a Standard task (`34.00%` on Easy, `9.00%` on Challenging) that the GM's hidden roll botches ($M_{GM} < 0$), rescuing them with a `LuckyBreakSuccess`!

---

## 7. Codebase & Interactive Simulation Tools

- **Exact Combinatorial & DP Engine (Python, PyO3 & Rust):**
  - Python & PyO3 (`satya_py`): [`src/satya_ml/dice_probabilities.py`](../../../src/satya_ml/dice_probabilities.py) & [`crates/satya-py-core/src/dice_py.rs`](../../../crates/satya-py-core/src/dice_py.rs)
  - Rust Game Engine Crate (`satya-engine`): [`crates/satya-engine-core/src/dice_probabilities.rs`](../../../crates/satya-engine-core/src/dice_probabilities.rs)
- **Interactive Marimo Notebooks & Rules Book:** [`notebooks/dice_probability_distributions.py`](../../../notebooks/dice_probability_distributions.py) & [`notebooks/satya_rules_book.py`](../../../notebooks/satya_rules_book.py) (`pixi run notebook` / `pixi run rules-book`)
