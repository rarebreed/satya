//! Satya `2d20xN` Cascade Task Drawer: live exact Contested & Uncontested
//! combinatorial/DP probability previews, searchable canonical skill combobox (`#ttrpg-skill-dropdown`),
//! and `ROLL_TTRPG_TASK` WebSocket submission.

use crate::wasm_client::dom::{
    get_element, input_value, select_value, set_display,
    set_html, set_input_value, set_text, toggle_element_display,
};
use crate::wasm_client::options::parse_combat_stance;
use crate::wasm_client::state::{SatyaWasmState, with_state, with_state_mut};
use crate::wasm_client::webrtc::{notify_ws_send_dropped, send_ws_packet};
use satya_schema::{BotchRule, CarryMode, ClientWsPacket};
use wasm_bindgen::prelude::*;
use web_sys::KeyboardEvent;

pub use satya_ui_core::cascade_views::*;

/// Toggles the collapsible Outcome Tier breakdown table (`#ttrpg-odds-table-wrap`) inside `#ttrpg-odds-readout`.
#[wasm_bindgen]
pub fn satya_toggle_ttrpg_odds_graph() {
    let expanded = with_state_mut(|st| {
        st.ttrpg_odds_table_expanded = !st.ttrpg_odds_table_expanded;
        st.ttrpg_odds_table_expanded
    });
    set_display(
        "ttrpg-odds-table-wrap",
        if expanded { "block" } else { "none" },
    );
    if let Some(btn) = get_element("btn-toggle-ttrpg-odds-table") {
        let _ = btn.set_attribute("aria-expanded", if expanded { "true" } else { "false" });
        let _ = btn.set_attribute(
            "title",
            if expanded {
                "Collapse Outcome Tier breakdown table"
            } else {
                "Expand Outcome Tier breakdown table"
            },
        );
        btn.set_text_content(Some(if expanded { "Hide ▴" } else { "Details ▾" }));
    }
}

/// Reads the current Cascade inputs in `#ttrpg-drawer` and updates `#ttrpg-odds-pill`
/// and `#ttrpg-odds-readout` with live exact Contested & Uncontested probabilities from `satya-engine`.
#[wasm_bindgen]
pub fn satya_update_cascade_preview() {
    let skill_level = input_value("ttrpg-skill-level")
        .parse::<usize>()
        .unwrap_or(3)
        .clamp(1, 10);
    let control_c = input_value("ttrpg-control-c")
        .parse::<i32>()
        .unwrap_or(12)
        .clamp(1, 20);
    let internal_mod = input_value("ttrpg-internal-mod")
        .parse::<i32>()
        .unwrap_or(0)
        .clamp(-2, 10);
    let tool_mod = input_value("ttrpg-tool-mod")
        .parse::<i32>()
        .unwrap_or(0)
        .clamp(-4, 12);
    let external_mod = input_value("ttrpg-external-mod")
        .parse::<i32>()
        .unwrap_or(0)
        .clamp(-10, 16);
    let mode_raw = select_value("ttrpg-carry-mode");
    let botch_raw = select_value("ttrpg-botch-rule");
    let table_expanded = with_state(|st| st.ttrpg_odds_table_expanded);
    let (pill_text, readout_text) =
        format_contested_cascade_odds_summary_ex(&CascadeOddsPreviewRequest {
            skill_level_n: skill_level,
            control_c,
            delta_tool: tool_mod,
            delta_ext: external_mod,
            delta_int: internal_mod,
            carry_mode_raw: &mode_raw,
            botch_rule_raw: &botch_raw,
            table_expanded,
        });
    set_text("ttrpg-odds-pill", &pill_text);
    set_html("ttrpg-odds-readout", &readout_text);
    crate::wasm_client::ttrpg_drawer_triad::satya_update_drawer_triad_preview();
}

fn set_ttrpg_skill_dropdown_open(open: bool, query: &str) {
    if open {
        let html = with_state(|st| format_ttrpg_skill_dropdown_html(query, &st.character_sheet));
        set_html("ttrpg-skill-dropdown", &html);
        set_display("ttrpg-skill-dropdown", "flex");
    } else {
        set_display("ttrpg-skill-dropdown", "none");
    }
    if let Some(inp) = get_element("ttrpg-skill") {
        let _ = inp.set_attribute("aria-expanded", if open { "true" } else { "false" });
    }
}

/// Filters `#ttrpg-skill-dropdown` live as the user types in `#ttrpg-skill`, and auto-syncs
/// `N` and `C` if the typed text exactly matches a canonical skill name or ID.
#[wasm_bindgen]
pub fn satya_filter_ttrpg_skill_dropdown() {
    let query = input_value("ttrpg-skill");
    set_ttrpg_skill_dropdown_open(true, &query);

    if let Some(spec) = satya_engine::lookup_skill_node(&query) {
        let (n, ctrl) = with_state(|st| {
            let n = st
                .character_sheet
                .skills
                .get(spec.id)
                .copied()
                .unwrap_or(0)
                .max(1);
            let ctrl = st
                .character_sheet
                .characteristics
                .compute_controller(spec.primary_char, spec.secondary_char);
            (n, ctrl)
        });
        set_input_value("ttrpg-skill-level", &n.clamp(1, 10).to_string());
        set_input_value("ttrpg-control-c", &ctrl.clamp(1, 20).to_string());
        satya_update_cascade_preview();
    }
}

/// Opens `#ttrpg-skill-dropdown` when `#ttrpg-skill` receives focus.
#[wasm_bindgen]
pub fn satya_open_ttrpg_skill_dropdown() {
    let query = input_value("ttrpg-skill");
    let effective_query = if satya_engine::lookup_skill_node(&query).is_some() {
        ""
    } else {
        query.as_str()
    };
    set_ttrpg_skill_dropdown_open(true, effective_query);
}

/// Toggles `#ttrpg-skill-dropdown` open or closed when `#btn-toggle-ttrpg-skill-dropdown` is clicked.
#[wasm_bindgen]
pub fn satya_toggle_ttrpg_skill_dropdown() {
    if let Some(opened) = toggle_element_display("ttrpg-skill-dropdown", "flex") {
        if opened {
            let html = with_state(|st| format_ttrpg_skill_dropdown_html("", &st.character_sheet));
            set_html("ttrpg-skill-dropdown", &html);
        }
        if let Some(inp) = get_element("ttrpg-skill") {
            let _ = inp.set_attribute("aria-expanded", if opened { "true" } else { "false" });
        }
    }
}

/// Selects a canonical skill from `#ttrpg-skill-dropdown` by its `skill_id`, populates `#ttrpg-skill`,
/// `#ttrpg-skill-level` (`N`), and `#ttrpg-control-c` (`C`) from the active Character Sheet, and closes the dropdown.
#[wasm_bindgen]
pub fn satya_select_ttrpg_skill(skill_id: String) {
    let Some(spec) = satya_engine::lookup_skill_node(&skill_id) else {
        set_ttrpg_skill_dropdown_open(false, "");
        return;
    };
    let (n, ctrl) = with_state(|st| {
        let n = st
            .character_sheet
            .skills
            .get(spec.id)
            .copied()
            .unwrap_or(0)
            .max(1);
        let ctrl = st
            .character_sheet
            .characteristics
            .compute_controller(spec.primary_char, spec.secondary_char);
        (n as i32, ctrl)
    });
    crate::wasm_client::notebook::satya_load_skill_preset(spec.name.to_string(), n, ctrl);
    set_ttrpg_skill_dropdown_open(false, "");
}

/// Handles keyboard shortcuts (`Escape` to close, `ArrowDown` to open, `Enter` to select top match)
/// inside `#ttrpg-skill`.
#[wasm_bindgen]
pub fn satya_ttrpg_skill_keydown(ev: KeyboardEvent) {
    let key = ev.key();
    if key == "Escape" {
        set_ttrpg_skill_dropdown_open(false, "");
    } else if key == "ArrowDown" {
        set_ttrpg_skill_dropdown_open(true, &input_value("ttrpg-skill"));
    } else if key == "Enter" {
        ev.prevent_default();
        let query = input_value("ttrpg-skill");
        let top_id = with_state(|st| {
            search_canonical_skills(&query, &st.character_sheet)
                .first()
                .map(|s| s.id.to_string())
        });
        if let Some(id) = top_id {
            satya_select_ttrpg_skill(id);
        } else {
            set_ttrpg_skill_dropdown_open(false, "");
        }
    }
}

/// Evaluates and emits a Satya `2d20xN` Cascade TTRPG task resolution event (`ROLL_TTRPG_TASK`) over the WebSocket.
#[wasm_bindgen]
pub fn satya_roll_task() {
    if with_state(SatyaWasmState::is_active_observer) {
        crate::wasm_client::chat_and_ttrpg::append_system_notice(
            "Observers are in read-only spectator mode and cannot roll TTRPG task checks.",
        );
        return;
    }
    let skill_raw = input_value("ttrpg-skill").trim().to_string();
    let skill_name = if skill_raw.is_empty() {
        "Athletics".to_string()
    } else {
        skill_raw
    };
    let drawer = crate::wasm_client::ttrpg_drawer_triad::TtrpgDrawerInputs::read_from_dom();
    let skill_level = drawer.skill_n;
    let control_c = drawer.control_c;
    let internal_mod = input_value("ttrpg-internal-mod")
        .parse::<i32>()
        .unwrap_or(0)
        .clamp(-2, 10);
    let known_tool_mod = input_value("ttrpg-tool-mod")
        .parse::<i32>()
        .unwrap_or(0)
        .clamp(-4, 12);
    let external_mod = input_value("ttrpg-external-mod")
        .parse::<i32>()
        .unwrap_or(0)
        .clamp(-10, 16);
    let carry_mode_raw = select_value("ttrpg-carry-mode");
    let carry_mode = Some(CarryMode::from_code_str(&carry_mode_raw).unwrap_or_default());
    let botch_rule_raw = select_value("ttrpg-botch-rule");
    let botch_rule = Some(BotchRule::from_code_str(&botch_rule_raw).unwrap_or_default());
    let combat_stance = parse_combat_stance(&select_value("ttrpg-stance"));
    let fatigue_level = drawer.fatigue;
    let wound_shock_index = drawer.wound_shock;
    let combat_technique = if drawer.technique_raw.trim().is_empty()
        || drawer.technique_raw.eq_ignore_ascii_case("non_combat")
        || drawer.technique_raw.eq_ignore_ascii_case("none")
    {
        None
    } else {
        Some(drawer.technique_raw)
    };
    let (tempo_pool, control_pool, force_pool) = if combat_technique.is_some() {
        (drawer.tempo, drawer.control, drawer.force)
    } else {
        (None, None, None)
    };

    satya_update_cascade_preview();

    if !send_ws_packet(&ClientWsPacket::RollTtrpgTask {
        skill_name,
        skill_level,
        control_c,
        internal_mod,
        known_tool_mod,
        external_mod,
        delta_over: None,
        gm_resistance_mode: None,
        tie_rule: None,
        carry_mode,
        botch_rule,
        combat_stance,
        fatigue_level,
        wound_shock_index,
        combat_technique,
        tempo_pool,
        control_pool,
        force_pool,
    }) {
        notify_ws_send_dropped("Task roll");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wasm_client::character_sheet::CharacterSheetState;

    #[test]
    fn test_search_canonical_skills_ranking_tokens_and_dropdown_html() {
        let mut sheet = CharacterSheetState::default();
        sheet.skills.clear();
        let target_spec = satya_engine::CANONICAL_SKILL_TREES
            .iter()
            .find(|s| s.skill_type != satya_engine::SkillType::Tal)
            .expect("canonical non-TAL skill exists");
        sheet
            .skills
            .insert(satya_schema::SkillId::from_static(target_spec.id), 4);

        // Empty query returns all canonical skills with trained skills ranked ahead of untrained
        let all = search_canonical_skills("", &sheet);
        assert_eq!(all.len(), satya_engine::CANONICAL_SKILL_TREES.len());
        assert_eq!(all[0].id, target_spec.id);

        // Prefix/name query prioritizes exact prefix + trained skill
        let prefix: String = target_spec.name.chars().take(4).collect();
        let filtered = search_canonical_skills(&prefix, &sheet);
        assert!(!filtered.is_empty());
        assert_eq!(filtered[0].id, target_spec.id);

        // Multi-token search across name + primary characteristic
        let multi_q = format!("{} {}", target_spec.name, target_spec.primary_char.as_str());
        let multi = search_canonical_skills(&multi_q, &sheet);
        assert!(multi.iter().any(|s| s.id == target_spec.id));

        // Non-matching query returns empty slice and empty-state HTML
        assert!(search_canonical_skills("zzzz_nonexistent_skill_999", &sheet).is_empty());
        let empty_html = format_ttrpg_skill_dropdown_html("zzzz <none>", &sheet);
        assert!(empty_html.contains("No canonical skills matched"));
        assert!(empty_html.contains("zzzz &lt;none&gt;"));

        // Matched dropdown HTML marks trained skill and wires satyaSelectTtrpgSkill
        let dd_html = format_ttrpg_skill_dropdown_html(target_spec.id, &sheet);
        assert!(dd_html.contains("is-trained"));
        assert!(dd_html.contains("N=4"));
        assert!(dd_html.contains(&format!(
            "window.satyaSelectTtrpgSkill('{}')",
            target_spec.id
        )));
    }

    #[test]
    fn test_format_contested_cascade_odds_summary_clamping_and_markup() {
        let (pill, html) =
            format_contested_cascade_odds_summary(3, 12, -2, 4, 1, "markov_step", "closest_miss");
        // TN_P = 31 - 12 + (-2) = 17; TN_GM = 21 - 4 = 17
        assert!(pill.contains("TN_P: 17 vs TN_GM: 17"));
        assert!(pill.contains("P(Win):"));
        assert!(pill.contains("P(Succ≥1):"));
        assert!(html.contains("Outcome Distribution Graph"));
        assert!(html.contains("Extraordinary Win"));
        assert!(html.contains("Total Success Rate"));

        // Out-of-bounds inputs clamp safely without panicking and fallback to defaults on unknown modes
        let (clamped_pill, clamped_html) =
            format_contested_cascade_odds_summary(99, 99, -99, 99, 99, "invalid", "invalid");
        assert!(clamped_pill.contains("TN_P:"));
        assert!(clamped_html.contains("10 × 2d20"));
    }

    #[test]
    fn test_outcome_distribution_graph_collapsible_table_states() {
        let (_, collapsed) = format_contested_cascade_odds_summary_ex(&CascadeOddsPreviewRequest {
            skill_level_n: 3,
            control_c: 12,
            delta_tool: 0,
            delta_ext: 0,
            delta_int: 0,
            carry_mode_raw: "markov_step",
            botch_rule_raw: "closest_miss",
            table_expanded: false,
        });
        assert!(collapsed.contains("ttrpg-odds-stacked-bar"));
        assert!(collapsed.contains(r#"id="btn-toggle-ttrpg-odds-table""#));
        assert!(collapsed.contains(r#"aria-expanded="false""#));
        assert!(collapsed.contains("Details ▾"));
        assert!(collapsed.contains(r#"id="ttrpg-odds-table-wrap""#));
        assert!(collapsed.contains(r#"style="display: none;""#));

        let (_, expanded) = format_contested_cascade_odds_summary_ex(&CascadeOddsPreviewRequest {
            skill_level_n: 3,
            control_c: 12,
            delta_tool: 0,
            delta_ext: 0,
            delta_int: 0,
            carry_mode_raw: "markov_step",
            botch_rule_raw: "closest_miss",
            table_expanded: true,
        });
        assert!(expanded.contains("ttrpg-odds-stacked-bar"));
        assert!(expanded.contains(r#"aria-expanded="true""#));
        assert!(expanded.contains("Hide ▴"));
        assert!(expanded.contains(r#"style="display: block;""#));
    }
}
