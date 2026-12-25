//! Pure HTML formatters for the Character Sheet (`#notebook-pane-character`):
//! - Top Operator Summary & Section Navigation
//! - All 32 Characteristics (Physical, Mental, Sensory, Social, 9 Psyche), 9 Domain Aptitudes & 10 Derived Stats
//! - Human-Readable Innate Talents (`TAL`) Table & Trained 8-Tree Skills (`PHY`, `KNO`, `PHY/KNO`) Table
//! - Section 4 Equipment Loadout re-exported from [`crate::wasm_client::character_sheet_equip_views`].

use crate::wasm_client::character_sheet::{
    CharacterSheetState, format_character_notes_and_lifepath_html,
    format_character_status_and_hit_locations_html, format_character_vault_and_assets_html,
    format_verification_badge_with_id_html,
};
pub use crate::wasm_client::character_sheet_equip_views::*;
use crate::wasm_client::dom::{escape_html, escape_js_single_quoted_attr};
use crate::wasm_client::wizard_views_skills::format_trained_skill_chips_html;
use satya_campaign::{AwakenedFactionId, FactionArchetypeId};
use satya_engine::{
    AptitudeCode, CANONICAL_SKILL_TREES, CharacteristicCode, PopulationTier, SkillTreeId,
    SkillType, compute_academic_study_controller, compute_aptitude_min_c_relief,
    compute_aptitude_training_time_multiplier, compute_stride_and_sprint_velocity,
    psyche_deviation, psyche_pole_descriptor,
};

/// Returns the initial SSR HTML for `#char-sheet-stage-container`.
#[must_use]
pub fn default_character_sheet_html() -> String {
    format_character_sheet_html(&CharacterSheetState::default())
}

fn render_table_card(title: &str, headers: &[&str], rows_html: &str) -> String {
    let ths: String = headers.iter().map(|h| format!("<th>{h}</th>")).collect();
    format!(
        r#"<div class="char-table-card"><div class="char-table-title">{title}</div><div class="char-table-scroll"><table class="char-data-table"><thead><tr>{ths}</tr></thead><tbody>{rows_html}</tbody></table></div></div>"#
    )
}

fn format_char_table_rows(
    sheet: &CharacterSheetState,
    codes: &[CharacteristicCode],
    delta_int: i32,
) -> String {
    codes
        .iter()
        .map(|&code| {
            let val = sheet.characteristics.get_scale(code);
            let base_tn = PopulationTier::base_tn(val);
            let eff_tn = (base_tn - delta_int).clamp(2, 39);
            let tier_lbl = PopulationTier::from_controlling_scale(val).label();
            let escaped_lbl = escape_js_single_quoted_attr(code.label());
            format!(
                r#"<tr><td><span class="wiz-char-code">{code_str}</span> <strong>{lbl}</strong></td><td class="mono"><strong>{val}</strong> / 20</td><td class="mono">TN {base_tn} <span class="stat-note">(Eff {eff_tn})</span></td><td><span class="stat-note">{tier_lbl}</span></td><td><button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaLoadSkillPreset('{escaped_lbl} Check', 1, {val})">Roll 1x2d20</button></td></tr>"#,
                code_str = code.as_str(),
                lbl = escape_html(code.label()),
            )
        })
        .collect::<Vec<_>>()
        .join("")
}

/// Formats the complete 32-Characteristic, 9-Aptitude, and 10-Derived-Metric section.
#[must_use]
pub fn format_all_characteristics_and_aptitudes_html(sheet: &CharacterSheetState) -> String {
    let c = &sheet.characteristics;
    let a = &sheet.aptitudes;
    let derived = c.compute_derived(0);
    let env = sheet.compute_live_tactical_envelope();
    let delta_int = sheet.total_task_delta_int();
    let sprint = compute_stride_and_sprint_velocity(c.spd, c.hgt_m);

    let phys_rows = format_char_table_rows(sheet, &CharacteristicCode::PHYSICAL_SCALED, delta_int);
    let ment_rows = format_char_table_rows(sheet, &CharacteristicCode::MENTAL_ALL, delta_int);
    let sens_rows = format_char_table_rows(sheet, &CharacteristicCode::SENSORY_ALL, delta_int);
    let soc_rows = format_char_table_rows(sheet, &CharacteristicCode::SOCIAL_ALL, delta_int);

    let psyche_rows: String = CharacteristicCode::PSYCHE_ALL
        .iter()
        .map(|&code| {
            let val = c.get_scale(code);
            let pole_desc = psyche_pole_descriptor(code, val);
            let dev = psyche_deviation(val);
            let gm_tn = 21 - dev;
            let friction_note = if val <= 7 {
                format!("Low Pole (Δ_psyche={dev}, GM Friction TN {gm_tn})")
            } else if val >= 13 {
                format!("High Pole (Δ_psyche={dev}, GM Friction TN {gm_tn})")
            } else {
                format!("Balanced Equilibrium (Δ_psyche={dev})")
            };
            format!(
                r#"<tr><td><span class="wiz-char-code">{code_str}</span> <strong>{lbl}</strong></td><td class="mono"><strong>{val}</strong> / 20</td><td><strong>{pole_desc}</strong></td><td class="mono">{friction_note}</td></tr>"#,
                code_str = code.as_str(),
                lbl = escape_html(code.label()),
            )
        })
        .collect::<Vec<_>>()
        .join("");

    let aptitude_rows: String = AptitudeCode::ALL
        .iter()
        .map(|&apt| {
            let score = a.get(apt);
            let min_c_rel = compute_aptitude_min_c_relief(score);
            let train_mult = compute_aptitude_training_time_multiplier(score);
            let badge_cls = if score > 0 {
                "pill pill-active"
            } else if score < 0 {
                "pill pill-danger"
            } else {
                "pill pill-muted"
            };
            let relief = if min_c_rel > 0 {
                "-1 Min C Relief (APT >= +2)"
            } else {
                "Standard Min C"
            };
            format!(
                r#"<tr><td><span class="wiz-char-code">{code}</span> <strong>{lbl}</strong></td><td><span class="{badge_cls}">{score:+}</span></td><td class="mono">{train_mult:.2}x SP / Time</td><td class="mono">{relief}</td></tr>"#,
                code = apt.as_str(),
                lbl = escape_html(apt.label()),
            )
        })
        .collect::<Vec<_>>()
        .join("");

    let c_study_qnt = compute_academic_study_controller(c.dis, c.ana, a.apt_qnt);
    let c_study_lng = compute_academic_study_controller(c.dis, c.mem, a.apt_lng);
    let c_study_bio = compute_academic_study_controller(c.dis, c.mem, a.apt_bio);

    let derived_cards = [
        (
            "OODA Initiative",
            format!("{}", derived.ooda_initiative),
            format!(
                "Start Tick = max(1, 15 - {}) = Tick {}",
                derived.ooda_initiative,
                (15 - derived.ooda_initiative).max(1)
            ),
        ),
        (
            "Quick Thinking (D_cog)",
            format!("{}", derived.d_cog_quick_thinking),
            format!(
                "floor((max(ANA {}, CRE {}) + FOC {})/2)",
                c.ana, c.cre, c.foc
            ),
        ),
        (
            "Striking Power (POW)",
            format!("{:.1}", derived.pow_striking_power),
            format!("(FOR {} × SPD {}) / 10.0", c.for_stat, c.spd),
        ),
        (
            "Momentum Factor (MMF)",
            format!("{:.1}", derived.mmf_momentum_factor),
            format!("({:.1} kg / 70.0) × SPD {}", c.mas_kg, c.spd),
        ),
        (
            "Melee Reach Index",
            format!("{:+}", derived.melee_reach_index),
            format!(
                "HGT {:.2}m ({:+}) + KIN {} · Sprint {:.1} m/s",
                c.hgt_m, derived.height_reach_edge, c.kin, sprint.v_sprint_m_per_sec
            ),
        ),
        (
            "General Awareness (AWR)",
            format!("{}", derived.awr_general_awareness),
            format!(
                "floor((max(SIG {}, HEA {}) + FOC {} + ITU {})/3)",
                c.sig, c.hea, c.foc, c.itu
            ),
        ),
        (
            "Fatigue Threshold (FT)",
            format!("{}", derived.ft_fatigue_threshold),
            format!(
                "FIT {} + floor(DIS {}/2) · Exertion {}/{}",
                c.fit, c.dis, sheet.exertion_marks, derived.ft_fatigue_threshold
            ),
        ),
        (
            "Wound Shock Res (WSR)",
            format!("{}", derived.wsr_wound_shock_resistance),
            format!("HLT {} + floor(DIS {}/2)", c.hlt, c.dis),
        ),
        (
            "Social Composure (CMP)",
            format!("{}", derived.cmp_social_composure_threshold),
            format!(
                "floor((DIS {} + FOC {} + BEA {})/6) · Lost {}/{}",
                c.dis,
                c.foc,
                c.bea,
                sheet.social_composure_lost,
                derived.cmp_social_composure_threshold
            ),
        ),
        (
            "Academic Study (C_study)",
            format!("QNT {c_study_qnt} · LNG {c_study_lng}"),
            format!("BIO {c_study_bio} · Base {}", derived.base_c_study),
        ),
        (
            "Tactical Pool (P_eff / P_base)",
            format!("{} / {}", env.p_eff, env.p_base),
            format!(
                "Neutral B={} · Time Factor {:.2}x",
                env.neutral_baseline_b, env.action_time_factor
            ),
        ),
        (
            "Triad Ceilings (T / C / F)",
            format!(
                "{} / {} / {}",
                env.tempo_cap, env.control_cap, env.force_cap
            ),
            format!("Morale: {} · Live Caps", env.morale_state.label()),
        ),
    ];

    let derived_html: String = derived_cards
        .iter()
        .map(|(lbl, val, note)| {
            format!(
                r#"<div class="char-stat-box"><span class="stat-label">{lbl}</span><span class="stat-value">{val}</span><span class="stat-note">{note}</span></div>"#
            )
        })
        .collect::<Vec<_>>()
        .join("");

    let hgt_scale = c.get_scale(CharacteristicCode::HGT);
    let mas_scale = c.get_scale(CharacteristicCode::MAS);
    let bmi = c.mas_kg / (c.hgt_m * c.hgt_m).max(1.0);
    let std_hdrs = &[
        "Characteristic",
        "Score",
        "Base / Eff TN",
        "Population Tier",
        "Roll",
    ];
    let cards_html = [
        render_table_card(
            &format!(
                "Physical Characteristics (6 Scaled + HGT {:.2}m &amp; MAS {:.1}kg)",
                c.hgt_m, c.mas_kg
            ),
            std_hdrs,
            &phys_rows,
        ),
        render_table_card(
            "Mental Characteristics (6 Cognitive &amp; Executive Scores)",
            std_hdrs,
            &ment_rows,
        ),
        render_table_card(
            "Sensory Characteristics (6 Perceptual Modalities)",
            std_hdrs,
            &sens_rows,
        ),
        render_table_card(
            "Social Characteristics (6 Interpersonal Scores)",
            std_hdrs,
            &soc_rows,
        ),
        render_table_card(
            "Psyche Profile (9 Bipolar Disposition Traits · Equilibrium = 10)",
            &[
                "Psyche Trait",
                "Score",
                "Active Pole Descriptor",
                "Deviation &amp; Friction TN",
            ],
            &psyche_rows,
        ),
        render_table_card(
            "9 Domain Aptitudes (APT-QNT .. APT-SOC · Range -2 to +3)",
            &[
                "Domain Aptitude",
                "Mod",
                "Training Multiplier",
                "Prerequisite Relief",
            ],
            &aptitude_rows,
        ),
    ]
    .join("");

    format!(
        r#"<section class="char-sheet-section" aria-label="All 35 Characteristics, 9 Domain Aptitudes &amp; 10 Derived Metrics">
            <div class="char-section-header">
                <h3>2. Complete 35-Characteristic Profile, 9 Domain Aptitudes &amp; 10 Derived Telemetry Metrics</h3>
                <span class="pill pill-iggy">HGT {hgt:.2} m (Scale {hgt_scale}) · MAS {mas:.1} kg (Scale {mas_scale} · BMI {bmi:.1})</span>
            </div>
            <div class="char-sheet-grid">{derived_html}</div>
            <div class="char-tables-two-col">{cards_html}</div>
        </section>"#,
        hgt = c.hgt_m,
        mas = c.mas_kg,
    )
}

/// Formats the human-readable **Innate Talents (`TAL`) Table** and **Trained Skills (`PHY`, `KNO`, `PHY/KNO`) Table**.
#[must_use]
pub fn format_talents_and_skills_tables_html(sheet: &CharacterSheetState) -> String {
    let c = &sheet.characteristics;
    let delta_int = sheet.total_task_delta_int();
    let selected_tree = SkillTreeId::from_code(&sheet.skill_tree_filter);

    let mut non_one_talent_count = 0usize;
    let talent_rows: String = CANONICAL_SKILL_TREES
        .iter()
        .filter(|spec| spec.skill_type == SkillType::Tal)
        .filter(|spec| selected_tree.is_none_or(|t| spec.tree == t))
        .filter_map(|spec| {
            let default_n = if spec.id == "native_language_speech" {
                2
            } else {
                1
            };
            let n = sheet.skills.get(spec.id).copied().unwrap_or(default_n).max(1);
            if n != 1 {
                non_one_talent_count += 1;
            }
            if sheet.talents_non_one_only && n == 1 {
                return None;
            }
            let ctrl = c.compute_controller(spec.primary_char, spec.secondary_char);
            let ctrl_formula = match spec.secondary_char {
                Some(sec) => format!("{}/{}", spec.primary_char.as_str(), sec.as_str()),
                None => spec.primary_char.as_str().to_string(),
            };
            let base_tn = PopulationTier::base_tn(ctrl);
            let eff_tn = (base_tn - delta_int).clamp(2, 39);
            let rank_badge = if n >= 2 {
                format!(r#"<span class="pill pill-active">N = {n} (Elevated)</span>"#)
            } else {
                r#"<span class="pill pill-muted">N = 1 (Innate)</span>"#.to_string()
            };
            let escaped_js = escape_js_single_quoted_attr(spec.name);
            Some(format!(
                r#"<tr><td><strong>{name}</strong></td><td><span class="stat-note">{tree_short}</span></td><td class="mono">{ctrl_formula} = <strong>{ctrl}</strong></td><td>{rank_badge}</td><td class="mono">TN {base_tn} <span class="stat-note">(Eff {eff_tn})</span></td><td><button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaLoadSkillPreset('{escaped_js}', {n}, {ctrl})">Load 2d20</button></td></tr>"#,
                name = escape_html(spec.name),
                tree_short = spec.tree.short_code(),
            ))
        })
        .collect::<Vec<_>>()
        .join("");

    let mut trained_skill_count = 0usize;
    let skill_rows: String = CANONICAL_SKILL_TREES
        .iter()
        .filter(|spec| spec.skill_type != SkillType::Tal)
        .filter(|spec| selected_tree.is_none_or(|t| spec.tree == t))
        .filter_map(|spec| {
            let n = sheet.skills.get(spec.id).copied().unwrap_or(0);
            if n >= 1 {
                trained_skill_count += 1;
            }
            if sheet.skills_trained_only && n == 0 {
                return None;
            }
            let ctrl = c.compute_controller(spec.primary_char, spec.secondary_char);
            let ctrl_formula = match spec.secondary_char {
                Some(sec) => format!("{}/{}", spec.primary_char.as_str(), sec.as_str()),
                None => spec.primary_char.as_str().to_string(),
            };
            let base_tn = PopulationTier::base_tn(ctrl);
            let eff_tn = (base_tn - delta_int).clamp(2, 39);
            let access_str: String = spec
                .allowed_access
                .iter()
                .map(|a| a.label())
                .collect::<Vec<_>>()
                .join("/");
            let n_badge = if n >= 1 {
                format!(r#"<span class="pill pill-active">N = {n} ({n}d20 Pairs)</span>"#)
            } else {
                r#"<span class="pill pill-muted">N = 0 (Untrained)</span>"#.to_string()
            };
            let roll_n = n.max(1);
            let escaped_js = escape_js_single_quoted_attr(spec.name);
            Some(format!(
                r#"<tr><td><strong>{name}</strong><div class="stat-note">[{access_str}] · {cats}</div></td><td><span class="wiz-char-code">{stype}</span> <span class="stat-note">{tree_code} · T{tier} · D{diff}</span></td><td class="mono">{ctrl_formula} = <strong>{ctrl}</strong></td><td>{n_badge}</td><td class="mono">TN {base_tn} <span class="stat-note">(Eff {eff_tn})</span></td><td><button type="button" class="btn btn-sm btn-accent" onclick="window.satyaLoadSkillPreset('{escaped_js}', {roll_n}, {ctrl})">Load 2d20</button></td></tr>"#,
                name = escape_html(spec.name),
                stype = spec.skill_type.as_str(),
                tree_code = spec.tree.short_code(),
                tier = spec.tier,
                diff = spec.difficulty,
                cats = spec
                    .categories
                    .iter()
                    .map(|cat| cat.label())
                    .collect::<Vec<_>>()
                    .join(", "),
            ))
        })
        .collect::<Vec<_>>()
        .join("");

    let total_skill_count = CANONICAL_SKILL_TREES
        .iter()
        .filter(|spec| spec.skill_type != SkillType::Tal)
        .count();
    let total_talent_count = CANONICAL_SKILL_TREES
        .iter()
        .filter(|spec| spec.skill_type == SkillType::Tal)
        .count();
    let skill_rows_final = if skill_rows.is_empty() {
        format!(
            r#"<tr><td colspan="6" class="stat-note">No trained skills match the selected tree filter. Switch to "All {total_skill_count} Skills" or use the Character Wizard tab to allocate skills.</td></tr>"#
        )
    } else {
        skill_rows
    };

    let tree_opts: String = std::iter::once(("ALL", "All 8 Skill Trees"))
        .chain(SkillTreeId::ALL.iter().map(|t| (t.short_code(), t.title())))
        .map(|(code, title)| {
            let sel = if sheet.skill_tree_filter.eq_ignore_ascii_case(code) {
                " selected"
            } else {
                ""
            };
            format!(
                r#"<option value="{code}"{sel}>{}</option>"#,
                escape_html(title)
            )
        })
        .collect::<Vec<_>>()
        .join("");

    let trained_sel = if sheet.skills_trained_only {
        " selected"
    } else {
        ""
    };
    let all_sel = if !sheet.skills_trained_only {
        " selected"
    } else {
        ""
    };
    let talent_rows_final = if talent_rows.is_empty() {
        r#"<tr><td colspan="6" class="stat-note">No innate talents with N ≠ 1 match the current tree filter. Uncheck the toggle above to show baseline N = 1 talents.</td></tr>"#.to_string()
    } else {
        talent_rows
    };
    let talents_non_one_checked = if sheet.talents_non_one_only {
        " checked"
    } else {
        ""
    };
    let chips_html = format_trained_skill_chips_html(c, &sheet.skills);

    format!(
        r#"<section class="char-sheet-section" aria-label="Innate Talents and Trained 8-Tree Skills Tables">
            <div class="char-section-header">
                <div>
                    <h3>3. Innate Talents (`TAL`) &amp; Trained 8-Tree Skills (`PHY`, `KNO`, `PHY/KNO`)</h3>
                    <span class="subtitle">Click any row's <strong>Load 2d20</strong> button to populate the Center-Bottom 2d20xN Cascade Die Roller.</span>
                </div>
                <div class="model-controls-row">
                    <label class="inline-label" for="char-sheet-tree-filter">
                        <span>Tree Filter</span>
                        <select id="char-sheet-tree-filter" onchange="window.satyaCharSheetSetSkillFilter(this.value, document.getElementById('char-sheet-skill-mode').value === 'TRAINED')">{tree_opts}</select>
                    </label>
                    <label class="inline-label" for="char-sheet-skill-mode">
                        <span>Display</span>
                        <select id="char-sheet-skill-mode" onchange="window.satyaCharSheetSetSkillFilter(document.getElementById('char-sheet-tree-filter').value, this.value === 'TRAINED')">
                            <option value="TRAINED"{trained_sel}>Trained Skills Only (N &gt;= 1)</option>
                            <option value="ALL"{all_sel}>All {total_skill_count} Skills (Include N = 0)</option>
                        </select>
                    </label>
                </div>
            </div>

            <div class="char-table-card">
                <div class="char-table-title">
                    <span>Trained Skills Table ({trained_skill_count} Trained Nodes)</span>
                    <span class="pill pill-active">Δ_int {delta_int:+} Applied to Eff TN</span>
                </div>
                <div class="char-table-scroll">
                    <table id="char-sheet-skills-table" class="char-data-table">
                        <thead>
                            <tr>
                                <th>Skill Name &amp; [Access]</th>
                                <th>Type / Tree / Tier</th>
                                <th>Controller (C)</th>
                                <th>Level (N)</th>
                                <th>Target Number (TN)</th>
                                <th>Action</th>
                            </tr>
                        </thead>
                        <tbody>{skill_rows_final}</tbody>
                    </table>
                </div>
            </div>

            <div class="char-table-card">
                <div class="char-table-title">
                    <span>Universal Innate Talents (`TAL` · {total_talent_count} Canonical Childhood Foundations)</span>
                    <span class="pill pill-iggy">Default N=1 (Native Speech N=2)</span>
                </div>
                <div class="char-table-toggle-row">
                    <label class="char-table-toggle-label" for="char-sheet-talents-non-one-only">
                        <input
                            id="char-sheet-talents-non-one-only"
                            type="checkbox"
                            {talents_non_one_checked}
                            onchange="window.satyaCharSheetSetTalentsNonOneOnly(this.checked)"
                        />
                        <span>Show only talents with N ≠ 1 ({non_one_talent_count})</span>
                    </label>
                </div>
                <div class="char-table-scroll">
                    <table id="char-sheet-talents-table" class="char-data-table">
                        <thead>
                            <tr>
                                <th>Innate Talent</th>
                                <th>Tree</th>
                                <th>Controller (C)</th>
                                <th>Rank (N)</th>
                                <th>Target Number (TN)</th>
                                <th>Action</th>
                            </tr>
                        </thead>
                        <tbody>{talent_rows_final}</tbody>
                    </table>
                </div>
            </div>

            <div class="roster-bar">
                <span class="roster-title">Quick-Roll Trained Skill Chips:</span>
                <div id="char-sheet-skills-chips" class="preset-users">{chips_html}</div>
            </div>
        </section>"#
    )
}

/// Renders the complete inner HTML of `#char-sheet-stage-container` based on [`CharacterSheetState`].
#[must_use]
pub fn format_character_sheet_html(sheet: &CharacterSheetState) -> String {
    if !sheet.is_session_bound() {
        if sheet.is_unselected() {
            let saved_opts: String = if sheet.saved_vault_list.is_empty() {
                r#"<option value="">-- Click 'Refresh Vault' to list saved characters --</option>"#
                    .to_string()
            } else {
                sheet
                    .saved_vault_list
                    .iter()
                    .map(|c| {
                        format!(
                            r#"<option value="{id}">{name} ({role})</option>"#,
                            id = escape_html(&c.character_id),
                            name = escape_html(&c.character_name),
                            role = escape_html(&c.callsign_or_role),
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("")
            };
            let feedback_html = if sheet.vault_feedback.trim().is_empty() {
                String::new()
            } else {
                format!(
                    r#"<div id="char-sheet-vault-feedback" class="stat-note">{}</div>"#,
                    escape_html(&sheet.vault_feedback)
                )
            };
            return format!(
                r#"<div class="char-sheet-shell">
                <section id="char-sheet-vault-bar" class="char-sheet-section" aria-label="Character Vault">
                    <div class="char-section-header">
                        <div>
                            <h3>Character Vault</h3>
                            <div class="subtitle">Select a saved character from the Operator Dossier dropdown or below to load and bind it to the active session, import a <code>.satyachar</code> file, or create a new character in the Character Wizard.</div>
                        </div>
                        <div class="btn-row-compact">
                            <span class="pill pill-muted">No Active Character</span>
                            <button type="button" class="btn btn-sm btn-accent" onclick="window.satyaSelectNotebookTab('wizard')">Open Character Wizard</button>
                        </div>
                    </div>
                    <div class="model-controls-row">
                        <label class="inline-label" for="char-sheet-vault-select">
                            <span>Saved Vault Characters</span>
                            <select id="char-sheet-vault-select">{saved_opts}</select>
                        </label>
                        <button type="button" class="btn btn-sm btn-accent" onclick="window.satyaCharSheetLoadSaved('')">Load &amp; Bind</button>
                        <button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaCharSheetRefreshVault()">Refresh Vault</button>
                    </div>
                    <div class="model-controls-row">
                        <label class="inline-label" for="char-sheet-import-file-input">
                            <span>Import <code>.satyachar</code> Bundle</span>
                            <input
                                id="char-sheet-import-file-input"
                                type="file"
                                accept=".satyachar,.bin,application/octet-stream"
                                onchange="window.satyaCharSheetImportFile()"
                            />
                        </label>
                    </div>
                    {feedback_html}
                </section>
            </div>"#
            );
        }
        return format!(
            r#"<div class="char-sheet-shell">{}</div>"#,
            format_character_vault_and_assets_html(sheet)
        );
    }

    let c = &sheet.characteristics;
    let derived = c.compute_derived(0);
    let control_dex_tac =
        c.compute_controller(CharacteristicCode::DEX, Some(CharacteristicCode::TAC));
    let max_ballistic_pr = sheet
        .equipped_armor
        .iter()
        .map(|a| a.spec().pr_ballistic)
        .max()
        .unwrap_or(0);
    let max_btd = sheet
        .equipped_armor
        .iter()
        .map(|a| a.spec().blunt_trauma_dampening_btd)
        .max()
        .unwrap_or(0);

    let sections = [
        ("ALL", "All Sections"),
        ("STATUS", "Status & Hit Locations"),
        ("STATS", "35 Characteristics & Aptitudes"),
        ("SKILLS", "Skills & Talents Tables"),
        ("EQUIPMENT", "Weapons, Armor & Gear"),
        ("NOTES", "Notes & Lifepath"),
    ];
    let nav_pills: String = sections
        .iter()
        .map(|&(code, label)| {
            let cls = if sheet.section_filter.eq_ignore_ascii_case(code) {
                "wiz-step-btn active"
            } else {
                "wiz-step-btn"
            };
            format!(
                r#"<button type="button" class="{cls}" onclick="window.satyaCharSheetSetSection('{code}')">{label}</button>"#
            )
        })
        .collect::<Vec<_>>()
        .join("");

    let show_all = sheet.section_filter == "ALL";
    let vault_html = if sheet.vault_panel_open {
        format_character_vault_and_assets_html(sheet)
    } else {
        String::new()
    };
    let status_html = if show_all || sheet.section_filter == "STATUS" {
        format_character_status_and_hit_locations_html(sheet)
    } else {
        String::new()
    };
    let stats_html = if show_all || sheet.section_filter == "STATS" {
        format_all_characteristics_and_aptitudes_html(sheet)
    } else {
        String::new()
    };
    let skills_html = if show_all || sheet.section_filter == "SKILLS" {
        format_talents_and_skills_tables_html(sheet)
    } else {
        String::new()
    };
    let equip_html = if show_all || sheet.section_filter == "EQUIPMENT" {
        format_equipment_weapons_and_armor_html(sheet)
    } else {
        String::new()
    };
    let notes_html = if show_all || sheet.section_filter == "NOTES" {
        format_character_notes_and_lifepath_html(sheet)
    } else {
        String::new()
    };
    let miniature_html = if show_all || sheet.section_filter == "STATUS" {
        format_character_miniature_bar_html(sheet)
    } else {
        String::new()
    };
    let badge_html =
        format_verification_badge_with_id_html(sheet, Some("char-sheet-banner-verification-badge"));
    let faction_pill_html = sheet
        .faction_archetype
        .as_deref()
        .and_then(FactionArchetypeId::from_code_str)
        .map(|arch| {
            format!(
                r#" <span class="pill pill-accent">{}</span>"#,
                escape_html(arch.label())
            )
        })
        .or_else(|| {
            sheet.faction_id.as_deref().map(|fid| {
                let lbl = AwakenedFactionId::from_code_str(fid).map_or(fid, |f| f.label());
                format!(
                    r#" <span class="pill pill-accent">{}</span>"#,
                    escape_html(lbl)
                )
            })
        })
        .unwrap_or_default();

    format!(
        r#"<div class="char-sheet-shell">
            {vault_html}
            <div class="char-dossier-banner">
                <div>
                    <div class="char-dossier-title">{name} <span class="pill pill-iggy">Age {age} · {origin}</span>{faction_pill_html} {badge_html}</div>
                    <div class="subtitle">{role}</div>
                </div>
                <div class="char-section-nav" role="navigation" aria-label="Character Sheet Section Filter">
                    {nav_pills}
                </div>
            </div>

            <div class="char-sheet-grid">
                <div class="char-stat-box">
                    <span class="stat-label">Control (C)</span>
                    <span id="char-stat-control" class="stat-value">{control_dex_tac}</span>
                    <span class="stat-note">DEX {dex} / TAC {tac} Composite</span>
                </div>
                <div class="char-stat-box">
                    <span class="stat-label">Speed (SPD)</span>
                    <span id="char-stat-spd" class="stat-value">{spd}</span>
                    <span class="stat-note">OODA {ooda} / Tempo Cap</span>
                </div>
                <div class="char-stat-box">
                    <span class="stat-label">Kinesthesia (KIN)</span>
                    <span id="char-stat-kin" class="stat-value">{kin}</span>
                    <span class="stat-note">Balance / Melee Control</span>
                </div>
                <div class="char-stat-box">
                    <span class="stat-label">Analysis (ANA)</span>
                    <span id="char-stat-ana" class="stat-value">{ana}</span>
                    <span class="stat-note">Quick Thinking (D_cog {dcog})</span>
                </div>
                <div class="char-stat-box">
                    <span class="stat-label">Discipline (DIS)</span>
                    <span id="char-stat-dis" class="stat-value">{dis}</span>
                    <span class="stat-note">FT {ft} / WSR {wsr} / CMP {cmp}</span>
                </div>
                <div class="char-stat-box">
                    <span class="stat-label">Armor Mitigation</span>
                    <span id="char-stat-armor" class="stat-value">PR {max_ballistic_pr} / BTD {max_btd}</span>
                    <span class="stat-note">Ballistic PR &amp; Blunt Dampening</span>
                </div>
            </div>

            {miniature_html}
            {status_html}
            {stats_html}
            {skills_html}
            {equip_html}
            {notes_html}
        </div>"#,
        name = escape_html(&sheet.character_name),
        age = sheet.age_years,
        origin = escape_html(&sheet.origin_label),
        role = escape_html(&sheet.callsign_or_role),
        dex = c.dex,
        tac = c.tac,
        spd = c.spd,
        ooda = derived.ooda_initiative,
        kin = c.kin,
        ana = c.ana,
        dcog = derived.d_cog_quick_thinking,
        dis = c.dis,
        ft = derived.ft_fatigue_threshold,
        wsr = derived.wsr_wound_shock_resistance,
        cmp = derived.cmp_social_composure_threshold,
    )
}

/// Formats the Battlemap Miniature assignment bar inside `#notebook-pane-character` so players
/// can choose a default figure, tint color, upload a 2D token / `.glb` asset, or place the
/// character directly onto the active tactical map.
#[must_use]
pub fn format_character_miniature_bar_html(sheet: &CharacterSheetState) -> String {
    let selected_preset = sheet.miniature_preset.as_deref().unwrap_or("");
    let (_, resolved_color, portrait_url) = sheet.resolved_miniature_spec("", "#38bdf8");
    let has_glb = sheet
        .assets
        .iter()
        .any(|a| a.asset_kind == satya_schema::CharacterAssetKind::Model3dGlb);

    let mut options_html = format!(
        r#"<option value=""{}>Auto (Infer from Role)</option>"#,
        if selected_preset.is_empty() {
            " selected"
        } else {
            ""
        }
    );
    for &group_label in satya_schema::TOKEN_FIGURE_GROUPS {
        let mut group_opts = String::new();
        for meta in satya_schema::TOKEN_FIGURE_PRESETS
            .iter()
            .filter(|m| m.group == group_label)
        {
            let sel = if selected_preset == meta.preset {
                " selected"
            } else {
                ""
            };
            group_opts.push_str(&format!(
                r#"<option value="{}"{sel}>{}</option>"#,
                escape_html(meta.preset),
                escape_html(meta.label),
            ));
        }
        options_html.push_str(&format!(
            r#"<optgroup label="{}">{group_opts}</optgroup>"#,
            escape_html(group_label)
        ));
    }
    let mut legacy_opts = String::new();
    for &(val, short_label, _) in satya_schema::TOKEN_LEGACY_3D_RIG_OPTIONS {
        let sel = if selected_preset == val {
            " selected"
        } else {
            ""
        };
        legacy_opts.push_str(&format!(
            r#"<option value="{}"{sel}>{}</option>"#,
            escape_html(val),
            escape_html(short_label),
        ));
    }
    let custom_sel = if selected_preset == "custom_glb" {
        " selected"
    } else {
        ""
    };
    legacy_opts.push_str(&format!(
        r#"<option value="custom_glb"{custom_sel}>Custom .glb</option>"#
    ));
    options_html.push_str(&format!(
        r#"<optgroup label="Legacy / 3D Rigs">{legacy_opts}</optgroup>"#
    ));

    let asset_badges = if portrait_url.is_some() && has_glb {
        r#"<span class="pill pill-active">2D Token Image + 3D .glb Attached</span>"#
    } else if portrait_url.is_some() {
        r#"<span class="pill pill-active">2D Token Image Attached</span>"#
    } else if has_glb {
        r#"<span class="pill pill-active">3D .glb Attached</span>"#
    } else {
        r#"<span class="pill pill-muted">Using Built-In Figure</span>"#
    };

    format!(
        r#"<section id="char-sheet-miniature-bar" class="char-sheet-section" aria-label="Battlemap Miniature Assignment">
            <div class="char-section-header">
                <div>
                    <h3>Battlemap Miniature</h3>
                </div>
                <div class="btn-row-compact">
                    {asset_badges}
                </div>
            </div>
            <div class="model-controls-row">
                <label class="inline-label" for="char-mini-preset-select">
                    <span>Figure</span>
                    <select id="char-mini-preset-select" onchange="window.satyaCharSheetUpdateMiniature()">{options_html}</select>
                </label>
                <label class="inline-label" for="char-mini-color-input">
                    <span>Default Tint</span>
                    <input
                        type="color"
                        id="char-mini-color-input"
                        class="dice-color-input"
                        value="{color}"
                        onchange="window.satyaCharSheetUpdateMiniature()"
                    />
                </label>
                <button type="button" id="btn-char-mini-place-map" class="btn btn-sm btn-accent" onclick="window.satyaPlaceActiveCharacterOnMap()">
                    Place / Update on Map
                </button>
                <button type="button" id="btn-char-mini-manage-assets" class="btn btn-sm btn-secondary" onclick="window.satyaCharSheetOpenAssetsVault()">
                    Upload Token / .glb Asset
                </button>
            </div>
        </section>"#,
        color = escape_html(&resolved_color),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extract_talents_table_section(html: &str) -> &str {
        let start = html
            .find(r#"id="char-sheet-talents-table""#)
            .expect("missing talents table");
        let rest = &html[start..];
        let end = rest.find("</table>").expect("missing closing table");
        &rest[..end]
    }

    #[test]
    fn test_talents_non_one_toggle_default_off_shows_all_talents() {
        let sheet = CharacterSheetState::from_preset("sara_valkyrie");
        assert!(!sheet.talents_non_one_only);
        let html = format_talents_and_skills_tables_html(&sheet);

        assert!(html.contains(r#"id="char-sheet-talents-non-one-only""#));
        assert!(html.contains("window.satyaCharSheetSetTalentsNonOneOnly(this.checked)"));

        let checkbox_start = html
            .find(r#"id="char-sheet-talents-non-one-only""#)
            .expect("missing toggle input");
        let checkbox_tag = &html[checkbox_start
            ..checkbox_start
                + html[checkbox_start..]
                    .find("/>")
                    .expect("missing closing />")];
        assert!(
            !checkbox_tag
                .split_whitespace()
                .any(|tok| tok == "checked")
        );

        let table = extract_talents_table_section(&html);
        assert!(table.contains("N = 1 (Innate)"));
        assert!(table.contains("N = 2 (Elevated)"));
    }

    #[test]
    fn test_talents_non_one_toggle_on_filters_out_n_equals_1() {
        let mut sheet = CharacterSheetState::from_preset("sara_valkyrie");
        sheet.talents_non_one_only = true;
        let html = format_talents_and_skills_tables_html(&sheet);

        let checkbox_start = html
            .find(r#"id="char-sheet-talents-non-one-only""#)
            .expect("missing toggle input");
        let checkbox_tag = &html[checkbox_start
            ..checkbox_start
                + html[checkbox_start..]
                    .find("/>")
                    .expect("missing closing />")];
        assert!(
            checkbox_tag
                .split_whitespace()
                .any(|tok| tok == "checked")
        );

        let table = extract_talents_table_section(&html);
        assert!(table.contains("Native Language Speech"));
        assert!(table.contains("N = 2 (Elevated)"));
        assert!(!table.contains("N = 1 (Innate)"));
    }

    #[test]
    fn test_talents_non_one_toggle_empty_state_when_all_talents_are_1() {
        let mut sheet = CharacterSheetState::from_preset("sara_valkyrie");
        for spec in CANONICAL_SKILL_TREES
            .iter()
            .filter(|s| s.skill_type == SkillType::Tal)
        {
            sheet.skills.insert(satya_schema::SkillId::from_static(spec.id), 1);
        }
        sheet.talents_non_one_only = true;
        let html = format_talents_and_skills_tables_html(&sheet);

        assert!(html.contains("Show only talents with N ≠ 1 (0)"));
        let table = extract_talents_table_section(&html);
        assert!(table.contains("No innate talents with N ≠ 1 match the current tree filter."));
        assert!(!table.contains("N = 1 (Innate)"));
    }
}
