//! Left 11-Pane Tabbed Notebook UI (`Maps`, `Dice`, `Models`, `Character Sheet`,
//! `Character Wizard`, `Equipment`, `NPCs`, `Combat`, `Rules`,
//! `Campaign`, and `Apache Iggy`) handlers and HTML formatters.

use crate::wasm_client::chat_and_ttrpg::{append_system_notice, satya_update_cascade_preview};
pub use crate::wasm_client::combat_tracker::*;
use crate::wasm_client::dom::{
    document, escape_html, escape_js_single_quoted_attr, fetch_json, get_element, input_value,
    roll_browser_die_i64, select_value, set_class, set_display, set_html, set_input_value,
    set_select_value, set_text,
};
pub use crate::wasm_client::gm_docs::*;
use crate::wasm_client::state::{with_state, with_state_mut};
use crate::wasm_client::telemetry::satya_refresh_metrics;
use crate::wasm_client::webrtc::{send_ws_packet, sync_workspace_drawers_dom};
use satya_schema::{
    CampaignLoreCatalogResponse, CampaignLoreChapterDocument, ChannelContext, ClientWsPacket,
    GmMapUpdateRequest, LoreVisibility, MessageVisibility, Participant, SessionRole, WgpuDiceSpec,
};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;

pub use satya_ui_core::notebook_views::{
    default_3d_model_stage_html, default_rules_book_chapter_html, format_3d_model_stage_html,
    format_rules_chapter_html,
};
pub use satya_ui_core::ttrpg_state::{
    NotebookTab, ReaderSourceMode, is_session_gm_role, resolve_notebook_tab_target,
};

/// Shows or hides the `Apache Iggy, Topics & PyLance` tab (`#tab-btn-iggy`) based on the
/// `Settings -> Advanced` opt-in toggle (`SatyaWasmState::show_iggy_tab`).
pub(crate) fn sync_iggy_tab_visibility() {
    let enabled = with_state(|st| st.show_iggy_tab);
    set_display("tab-btn-iggy", if enabled { "inline-flex" } else { "none" });
    if !enabled && with_state(|st| st.active_notebook_tab == NotebookTab::Iggy) {
        satya_select_notebook_tab("maps".to_string());
    }
}

/// Switches the active view inside the 11-pane Left Tabbed Notebook (`#tabletop-canvas-card`).
#[wasm_bindgen]
pub fn satya_select_notebook_tab(tab_id: String) {
    let target = with_state(|st| NotebookTab::resolve(&tab_id, st.show_iggy_tab));

    with_state_mut(|st| {
        st.active_notebook_tab = target;
    });

    for tab in NotebookTab::ALL {
        let is_active = tab == target;
        let btn_id = tab.btn_id();
        let pane_id = tab.pane_id();
        set_class(
            btn_id,
            if is_active {
                "notebook-tab active"
            } else {
                "notebook-tab"
            },
        );
        if let Some(btn) = get_element(btn_id) {
            let _ = btn.set_attribute("aria-selected", if is_active { "true" } else { "false" });
        }
        set_display(pane_id, if is_active { "flex" } else { "none" });
        set_class(
            pane_id,
            if is_active {
                "notebook-pane active"
            } else {
                "notebook-pane"
            },
        );
    }

    match target {
        NotebookTab::Maps => {
            crate::wasm_client::map_3d::refresh_map_dom_and_wgpu();
            let should_sync_session_map =
                with_state(|st| st.session_id.is_some() && st.auth_token.is_some())
                    && crate::wasm_client::map_3d::with_map_ui(|ui| ui.map.map_id == "map-starter");
            if should_sync_session_map {
                crate::wasm_client::map_3d::sync_session_map_from_server(false);
            }
        }
        NotebookTab::Model => crate::wasm_client::model_3d_wgpu::sync_3d_model_viewer_from_dom(),
        NotebookTab::Iggy => satya_refresh_metrics(),
        NotebookTab::Combat => {
            refresh_combat_tracker();
            crate::wasm_client::ttrpg_drawer_triad::satya_update_drawer_triad_preview();
        }
        NotebookTab::Docs => satya_refresh_gm_documents(),
        NotebookTab::Npcs => crate::wasm_client::npcs::satya_refresh_npcs_tab(),
        NotebookTab::Character => {
            crate::wasm_client::character_sheet::render_character_sheet();
            crate::wasm_client::character_sheet_vault::refresh_character_vault(false);
        }
        NotebookTab::Wizard => crate::wasm_client::wizard::render_character_wizard(),
        NotebookTab::Equipment => {
            crate::wasm_client::equipment_builder::render_equipment_builder();
        }
        NotebookTab::Dice => {
            crate::wasm_client::dice_3d::ensure_pair_palette_loaded_and_synced_dom();
            crate::wasm_client::dice_3d::sync_dice_material_from_dom_and_render();
            crate::wasm_client::dice_3d::sync_dice_camera_from_dom_and_render();
        }
        NotebookTab::Rules => {}
    }
}

/// Updates the 3D WebGPU dice material (base color, numeral ink color, and opacity/translucency)
/// when the color pickers or opacity range slider change.
#[wasm_bindgen]
pub fn satya_update_dice_material() {
    crate::wasm_client::dice_3d::sync_dice_material_from_dom_and_render();
}

/// Applies a preset 3D dice material (`"translucent_sapphire"`, `"amber_resin"`, `"emerald_glass"`,
/// `"crimson_ruby"`, `"amethyst_void"`, or `"obsidian_opaque"`) and updates the WebGPU canvas.
#[wasm_bindgen]
pub fn satya_select_dice_material_preset() {
    crate::wasm_client::dice_3d::apply_dice_material_preset_from_dom();
}

/// Updates the 8-pair `2d20` color palette and toggle flags from DOM inputs and re-renders.
#[wasm_bindgen]
pub fn satya_update_dice_pair_palette() {
    crate::wasm_client::dice_3d::sync_dice_pair_palette_from_dom_and_render();
}

/// Randomizes the 8 `2d20` color pairs and re-renders the 3D WebGPU dice canvas.
#[wasm_bindgen]
pub fn satya_randomize_dice_pair_colors() {
    crate::wasm_client::dice_3d::randomize_dice_pair_palette_and_render();
}

/// Resets the 8 `2d20` color pairs to the default high-contrast palette and re-renders.
#[wasm_bindgen]
pub fn satya_reset_dice_pair_colors() {
    crate::wasm_client::dice_3d::reset_dice_pair_palette_and_render();
}

/// Updates the 3D WebGPU dice camera viewing angle (`#dice-camera-yaw`, `#dice-camera-pitch`) and
/// zoom (`#dice-camera-zoom`) from the toolbar controls and immediately re-renders the canvas.
#[wasm_bindgen]
pub fn satya_update_dice_camera() {
    crate::wasm_client::dice_3d::sync_dice_camera_from_dom_and_render();
}

/// Pans the 3D WebGPU dice tray camera across the floor plane by `(dx, dz)` and re-renders.
#[wasm_bindgen]
pub fn satya_pan_dice_camera(dx: f32, dz: f32) {
    crate::wasm_client::dice_3d::pan_dice_camera_and_render(dx, dz);
}

/// Resets the 3D WebGPU dice tray camera orbit angle, pan offset, and zoom factor to defaults.
#[wasm_bindgen]
pub fn satya_reset_dice_camera() {
    crate::wasm_client::dice_3d::reset_dice_camera_and_render();
}

/// Triggers a quick 3D dice roll from the `3D Dice` notebook tab and updates the 3D dice tray readout.
#[wasm_bindgen]
pub fn satya_quick_3d_dice_roll(notation: String) {
    if with_state(crate::wasm_client::state::SatyaWasmState::is_active_observer) {
        append_system_notice(
            "Observers are in read-only spectator mode and cannot broadcast dice rolls.",
        );
        return;
    }
    let cmd_str = format!("/roll {notation}");
    let Ok(Some(crate::chat_cmd::ChatCommand::Roll { expr_raw, pipeline })) =
        crate::chat_cmd::parse_chat_command(&cmd_str)
    else {
        return;
    };
    let Ok(outcome) = pipeline.evaluate_with_roller(&expr_raw, roll_browser_die_i64) else {
        return;
    };

    let actor = with_state(|st| st.self_participant.clone()).unwrap_or_else(|| {
        Participant::human(
            "u-local",
            "local_operator",
            "Local Operator",
            SessionRole::Player,
        )
    });
    let outcomes: Vec<i32> = outcome
        .initial_dice
        .iter()
        .map(|d| d.value as i32)
        .collect();
    let seed = (js_sys::Math::random() * 1_000_000.0).floor() as i64;
    let spec = WgpuDiceSpec {
        dice_notation: notation.clone(),
        physics_seed: seed,
        outcomes,
        visibility: MessageVisibility::Public,
    };
    render_wgpu_dice_roll(&actor, &spec);

    if !send_ws_packet(&ClientWsPacket::SendChat {
        visibility: MessageVisibility::Public,
        recipient_user_ids: Vec::new(),
        channel_context: ChannelContext::OutOfCharacter,
        body: outcome.summary.clone(),
        composition_time_ms: 120,
    }) {
        append_system_notice(&outcome.summary);
    }
}


/// Updates the `3D Model` notebook tab stage when `#model-preset-select`, `#model-render-mode`, or `#model-tint-color` changes.
#[wasm_bindgen]
pub fn satya_update_3d_model_view() {
    let preset = select_value("model-preset-select");
    let mode = select_value("model-render-mode");
    let (html, pill) = format_3d_model_stage_html(&preset, &mode);
    set_text("model-telemetry-pill", &pill);
    if let Some(stage) = get_element("model-preview-stage") {
        stage.set_inner_html(&html);
    }
    crate::wasm_client::model_3d_wgpu::sync_3d_model_viewer_from_dom();
}

/// Populates the Center-Bottom Die Roller (`#ttrpg-drawer`) with a skill preset clicked in the
/// `Character Sheet/Status` notebook tab and recalculates the exact Four-Factor Cascade preview.
#[wasm_bindgen]
pub fn satya_load_skill_preset(skill_name: String, skill_level: i32, control_c: i32) {
    let was_collapsed = with_state_mut(|st| {
        let pane = st
            .layout
            .pane_mut(crate::wasm_client::workspace_drawers::FloatingPaneKind::Ttrpg);
        let prev = pane.collapsed;
        pane.collapsed = false;
        prev
    });
    if was_collapsed {
        sync_workspace_drawers_dom();
    }
    set_input_value("ttrpg-skill", &skill_name);
    set_input_value("ttrpg-skill-level", &skill_level.clamp(1, 10).to_string());
    set_input_value("ttrpg-control-c", &control_c.clamp(1, 20).to_string());
    set_text("char-stat-control", &control_c.clamp(1, 20).to_string());
    satya_update_cascade_preview();
}

/// Formats an HTML snippet of tactical token chips (`label (x, y)`) for `#tabletop-token-list`.
pub fn format_tactical_tokens_html(map: &GmMapUpdateRequest) -> String {
    if map.tokens.is_empty() {
        return r#"<span class="pill pill-muted">No tokens on map</span>"#.to_string();
    }
    map.tokens
        .iter()
        .map(|tok| {
            let vis_suffix = if tok.visibility != MessageVisibility::Public {
                format!(" · {:?}", tok.visibility)
            } else {
                String::new()
            };
            format!(
                r#"<span class="pill pill-active">{} ({}, {}){}</span>"#,
                escape_html(&tok.label),
                tok.x,
                tok.y,
                vis_suffix
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Renders an incoming [`GmMapUpdateRequest`] into the `#tabletop-canvas-card` 3D/2D WebGPU diorama, SVG fallback, and token bar.
pub fn render_map_updated(map: &GmMapUpdateRequest) {
    crate::wasm_client::map_3d::handle_server_session_map_broadcast(map);
}

/// Formats an HTML snippet of 3D physics dice cubes and roll notation for `#wgpu-dice-readout`,
/// using `palette` to group and color-code multi-`2d20` pairs (`4d20`..`16d20`) when enabled.
pub fn format_wgpu_dice_roll_html_with_palette(
    actor: &Participant,
    spec: &WgpuDiceSpec,
    palette: &crate::wasm_client::dice_3d::DicePairPaletteConfig,
) -> String {
    let (kind, _) = crate::wasm_client::dice_3d::parse_dice_notation_kind(
        &spec.dice_notation,
        spec.outcomes.len(),
    );
    let total = spec.outcomes.len();
    let cubes: String = if palette.pair_colors_enabled
        && crate::wasm_client::dice_3d::DicePairPaletteConfig::is_multi_2d20_roll(kind, total)
    {
        spec.outcomes
            .chunks(2)
            .enumerate()
            .map(|(pair_idx, chunk)| {
                let pair_num = pair_idx + 1;
                let (base_hex, ink_hex) = palette
                    .resolve_pair_hex_for_die(pair_idx * 2, kind, total)
                    .unwrap_or(("#0ea5e9", "#f8fafc"));
                let pair_cubes: String = chunk
                    .iter()
                    .map(|val| {
                        format!(
                            r#"<span class="dice-cube" style="background:{base_hex};color:{ink_hex};border-color:{base_hex}">{val}</span>"#
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("");
                format!(
                    r#"<span class="dice-pair-group"><span class="dice-pair-tag">P{pair_num}</span>{pair_cubes}</span>"#
                )
            })
            .collect::<Vec<_>>()
            .join("")
    } else {
        spec.outcomes
            .iter()
            .map(|val| format!(r#"<span class="dice-cube">{val}</span>"#))
            .collect::<Vec<_>>()
            .join("")
    };
    format!(
        r#"<span><strong>{}</strong> rolled <span class="mono">{}</span>:</span> {cubes}"#,
        escape_html(&actor.display_name),
        escape_html(&spec.dice_notation),
    )
}

/// Formats an HTML snippet of 3D physics dice cubes and roll notation for `#wgpu-dice-readout`.
pub fn format_wgpu_dice_roll_html(actor: &Participant, spec: &WgpuDiceSpec) -> String {
    format_wgpu_dice_roll_html_with_palette(
        actor,
        spec,
        &crate::wasm_client::dice_3d::DicePairPaletteConfig::default(),
    )
}

/// Renders an incoming [`WgpuDiceSpec`] into `#wgpu-dice-readout` and spawns the 3D WebGPU trajectory on `#wgpu-dice-canvas`.
pub fn render_wgpu_dice_roll(actor: &Participant, spec: &WgpuDiceSpec) {
    crate::wasm_client::dice_3d::spawn_wgpu_dice_scene(spec);
    let palette = crate::wasm_client::dice_3d::current_dice_pair_palette();
    let html = format_wgpu_dice_roll_html_with_palette(actor, spec, &palette);
    if let Some(readout) = get_element("wgpu-dice-readout") {
        readout.set_inner_html(&html);
    }
    if let (Some(doc), Some(hist)) = (document(), get_element("wgpu-dice-history-list"))
        && let Ok(row) = doc.create_element("div")
    {
        row.set_class_name("dice-history-item");
        row.set_inner_html(&html);
        let _ = hist.prepend_with_node_1(&row);
    }
}


fn scroll_and_highlight_anchor(anchor: &str) {
    let trimmed = anchor.trim();
    if trimmed.is_empty() {
        return;
    }
    if let Some(el) = get_element(trimmed) {
        el.scroll_into_view();
        let prev = el.class_name();
        if !prev
            .split_whitespace()
            .any(|c| c == "archivist-jump-highlight")
        {
            let next = if prev.trim().is_empty() {
                "archivist-jump-highlight".to_string()
            } else {
                format!("{prev} archivist-jump-highlight")
            };
            el.set_class_name(&next);
        }
    }
}

fn render_rules_chapters_dropdown(selected: &str) {
    let html: String = satya_rules_book::list_rules_chapters()
        .into_iter()
        .enumerate()
        .map(|(idx, ch)| {
            let sel = if ch.chapter_id == selected {
                " selected"
            } else {
                ""
            };
            format!(
                r#"<option value="{}"{sel}>{}. {}</option>"#,
                escape_html(&ch.chapter_id),
                idx + 1,
                escape_html(&ch.title),
            )
        })
        .collect();
    set_html("rules-chapter-select", &html);
}

fn render_campaign_lore_chapters_dropdown(selected: &str) {
    let chapters = with_state(|st| st.campaign_lore_catalog.clone());
    if chapters.is_empty() {
        set_html(
            "rules-chapter-select",
            r#"<option value="">No Campaign Lore chapters loaded for current clearance</option>"#,
        );
        return;
    }
    let eff_selected = if chapters.iter().any(|c| c.relative_path == selected) {
        selected.to_string()
    } else {
        chapters[0].relative_path.clone()
    };
    let html: String = chapters
        .iter()
        .enumerate()
        .map(|(idx, ch)| {
            let sel = if ch.relative_path == eff_selected {
                " selected"
            } else {
                ""
            };
            let vis_tag = if ch.visibility == LoreVisibility::Public {
                ""
            } else {
                " [GM]"
            };
            format!(
                r#"<option value="{}"{sel}>{}. {}{}</option>"#,
                escape_html(&ch.relative_path),
                idx + 1,
                escape_html(&ch.title),
                vis_tag,
            )
        })
        .collect();
    set_html("rules-chapter-select", &html);
    set_select_value("rules-chapter-select", &eff_selected);
}

/// Fetches the role- and Spoiler-Shield-filtered Campaign Lore catalog and updates `#rules-chapter-select`
/// if Campaign Lore mode is active.
pub(crate) fn refresh_campaign_lore_catalog() {
    let ctx = with_state(|st| {
        (
            st.session_id.clone(),
            st.auth_token.clone(),
            st.solo_spoiler_shield,
        )
    });
    spawn_local(async move {
        let (url, tok_opt) = match ctx {
            (Some(sid), Some(tok), shielded) => {
                let q = if shielded { "?spoiler_shield=true" } else { "" };
                (format!("/api/sessions/{sid}/lore{q}"), Some(tok))
            }
            _ => ("/api/campaign/lore".to_string(), None),
        };
        if let Ok(resp) =
            fetch_json::<(), CampaignLoreCatalogResponse>("GET", &url, tok_opt.as_deref(), None)
                .await
        {
            let active_mode = with_state_mut(|st| {
                st.campaign_pack_name = resp.pack_name.clone();
                st.campaign_lore_catalog = resp.chapters;
                st.reader_source_mode
            });
            if active_mode == ReaderSourceMode::CampaignLore {
                render_campaign_lore_chapters_dropdown("");
            }
        }
    });
}

fn load_campaign_lore_chapter_and_scroll(rel_path: String, anchor: String) {
    let clean_path = rel_path
        .split('#')
        .next()
        .unwrap_or(&rel_path)
        .trim()
        .to_string();
    if clean_path.is_empty() {
        return;
    }
    let ctx = with_state(|st| {
        (
            st.session_id.clone(),
            st.auth_token.clone(),
            st.solo_spoiler_shield,
        )
    });
    spawn_local(async move {
        let encoded: String = js_sys::encode_uri_component(&clean_path).into();
        let (url, tok_opt) = match ctx {
            (Some(sid), Some(tok), shielded) => {
                let shield_q = if shielded { "&spoiler_shield=true" } else { "" };
                (
                    format!("/api/sessions/{sid}/lore/chapter?path={encoded}{shield_q}"),
                    Some(tok),
                )
            }
            _ => (format!("/api/campaign/lore/chapter?path={encoded}"), None),
        };
        match fetch_json::<(), CampaignLoreChapterDocument>("GET", &url, tok_opt.as_deref(), None)
            .await
        {
            Ok(doc) => {
                set_select_value("rules-chapter-select", &doc.summary.relative_path);
                let pill = format!(
                    "{} · {} ({} sections · {})",
                    doc.summary.part,
                    doc.summary.relative_path,
                    doc.summary.headings.len(),
                    doc.summary.visibility
                );
                set_text("rules-chapter-pill", &pill);
                if let Some(vp) = get_element("rules-book-viewport") {
                    vp.set_inner_html(&doc.rendered_html);
                    if anchor.trim().is_empty() {
                        vp.set_scroll_top(0);
                    }
                }
                scroll_and_highlight_anchor(&anchor);
            }
            Err(err) => {
                set_text("rules-chapter-pill", &format!("Lore restricted: {err}"));
            }
        }
    });
}

/// Switches the active source inside `#notebook-pane-rules` between `"RULES"` (24-Ch. TTRPG Rules Book)
/// and `"CAMPAIGN_LORE"` (Awakened Campaign Lore chapters).
#[wasm_bindgen]
pub fn satya_select_reader_source(source: String) {
    let raw = if source.trim().is_empty() {
        select_value("rules-lore-source-select")
    } else {
        set_select_value("rules-lore-source-select", &source);
        source
    };
    let mode = ReaderSourceMode::from_code_str(&raw).unwrap_or_default();
    with_state_mut(|st| {
        st.reader_source_mode = mode;
    });
    if mode == ReaderSourceMode::CampaignLore {
        let first_path = with_state(|st| {
            st.campaign_lore_catalog
                .first()
                .map(|c| c.relative_path.clone())
        });
        render_campaign_lore_chapters_dropdown(first_path.as_deref().unwrap_or(""));
        if let Some(path) = first_path {
            load_campaign_lore_chapter_and_scroll(path, String::new());
        } else {
            refresh_campaign_lore_catalog();
            load_campaign_lore_chapter_and_scroll(
                "docs/campaign/03-minds-and-factions/major_and_minor_characters.md".to_string(),
                String::new(),
            );
        }
    } else {
        render_rules_chapters_dropdown("tasks");
        satya_select_rules_chapter("tasks".to_string());
    }
}

/// Opens a specific canonical Rules Book chapter in `#notebook-pane-rules` and scrolls/highlights `anchor`.
#[wasm_bindgen]
pub fn satya_open_rules_section(chapter_id: String, anchor: String) {
    with_state_mut(|st| {
        st.reader_source_mode = ReaderSourceMode::Rules;
    });
    set_select_value("rules-lore-source-select", ReaderSourceMode::Rules.as_str());
    render_rules_chapters_dropdown(&chapter_id);
    satya_select_notebook_tab("rules".to_string());
    satya_select_rules_chapter(chapter_id);
    scroll_and_highlight_anchor(&anchor);
}

/// Opens a Campaign Lore chapter in `#notebook-pane-rules` and scrolls/highlights `anchor`.
#[wasm_bindgen]
pub fn satya_open_campaign_lore_section(rel_path: String, anchor: String) {
    with_state_mut(|st| {
        st.reader_source_mode = ReaderSourceMode::CampaignLore;
    });
    set_select_value(
        "rules-lore-source-select",
        ReaderSourceMode::CampaignLore.as_str(),
    );
    let clean_path = rel_path
        .split('#')
        .next()
        .unwrap_or(&rel_path)
        .trim()
        .to_string();
    render_campaign_lore_chapters_dropdown(&clean_path);
    refresh_campaign_lore_catalog();
    satya_select_notebook_tab("rules".to_string());
    load_campaign_lore_chapter_and_scroll(clean_path, anchor);
}

/// Switches the displayed chapter in the `Rules & Lore` notebook tab (`#rules-book-viewport`).
#[wasm_bindgen]
pub fn satya_select_rules_chapter(chapter_id: String) {
    let active_mode = with_state(|st| st.reader_source_mode);
    let chosen = if chapter_id.trim().is_empty() {
        select_value("rules-chapter-select")
    } else {
        set_select_value("rules-chapter-select", &chapter_id);
        chapter_id
    };
    if active_mode == ReaderSourceMode::CampaignLore {
        load_campaign_lore_chapter_and_scroll(chosen, String::new());
        return;
    }
    let (html, pill) = format_rules_chapter_html(&chosen);
    set_text("rules-chapter-pill", &pill);
    if let Some(vp) = get_element("rules-book-viewport") {
        vp.set_inner_html(&html);
        vp.set_scroll_top(0);
    }
}

/// Searches across all 24 canonical Satya TTRPG Rules Book chapters and renders clickable hits
/// inside `#rules-search-results`.
#[wasm_bindgen]
pub fn satya_search_rules_book() {
    let query = input_value("rules-search-input");
    let Some(results_el) = get_element("rules-search-results") else {
        return;
    };
    if query.trim().is_empty() {
        results_el.set_inner_html("");
        set_display("rules-search-results", "none");
        return;
    }
    let hits = satya_rules_book::search_rules_book(&query, 8);
    if hits.is_empty() {
        results_el.set_inner_html(&format!(
            r#"<div class="pill pill-muted">No rules sections matched "{}"</div>"#,
            escape_html(query.trim())
        ));
        set_display("rules-search-results", "flex");
        return;
    }
    let items: String = hits
        .iter()
        .map(|hit| {
            let anchor = satya_rules_book::slugify_heading(&hit.section_heading);
            format!(
                r#"<div class="gm-doc-card rules-search-hit"><div class="gm-doc-header"><button type="button" class="btn-chip" onclick="window.satyaOpenRulesSection('{}', '{}')">{}</button><span class="mono">{}</span></div><div class="gm-doc-preview">{}</div></div>"#,
                escape_js_single_quoted_attr(&hit.chapter_id),
                escape_js_single_quoted_attr(&anchor),
                escape_html(&hit.chapter_title),
                escape_html(&hit.section_heading),
                escape_html(&hit.snippet),
            )
        })
        .collect::<Vec<_>>()
        .join("");
    results_el.set_inner_html(&items);
    set_display("rules-search-results", "flex");
}
