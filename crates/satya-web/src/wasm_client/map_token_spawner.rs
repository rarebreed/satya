//! Battlemap Miniature Spawner, Visibility Toggle, Removal & Character-Sheet Sync (`map_token_spawner`).
//!
//! Bridges the Maps tab (`#map-token-spawner-panel`), the Character Sheet (`Battlemap Miniature`),
//! and the NPC List (`Place on Battlemap`) so GMs and players can place PCs, Session NPCs, and
//! quick Ally / Enemy / Hidden GM-Only templates onto any floor of the active tactical map.

use crate::wasm_client::dom::{
    escape_html, escape_js_single_quoted_attr, input_value, select_value, set_button_disabled,
    set_class, set_display, set_html, set_input_value, set_select_value, set_text,
    slugify_identifier,
};
use crate::wasm_client::map_2d_camera::local_user_can_author_map;
use crate::wasm_client::map_3d::{
    TacticalMapUiState, mark_map_wgpu_dirty, refresh_map_dom_and_wgpu, with_map_ui,
    with_map_ui_mut,
};
use crate::wasm_client::map_3d_input::{
    local_user_is_observer_in_session, post_move_token_if_in_session,
};
use crate::wasm_client::state::with_state;
use satya_maps::tactical_map_geom::resolve_token_destination_cm;
use satya_maps::tactical_map_ops::find_unblocked_spawn_pos_cm;
use satya_schema::{
    CharacterSheetRecord, GmMapUpdateRequest, MessageVisibility, MoveMapTokenRequest, Participant,
    SessionNpcEntry, SessionRole, TokenPlacement, TokenStanceKind, TokenVisualSpec,
    infer_token_model_preset_str,
};
use wasm_bindgen::prelude::*;

pub use satya_ui_core::map_ui::{PendingTokenSpawn, SpawnFactionRole};

/// Borrowed session/character/NPC catalog inputs used to build `#map-spawn-source-select`.
pub struct SpawnSourceCatalog<'a> {
    pub can_author: bool,
    pub is_observer: bool,
    pub local_user_id: Option<&'a str>,
    pub active_sheet_id: &'a str,
    pub active_sheet_name: &'a str,
    pub active_sheet_empty: bool,
    pub active_sheet_spec: (String, String, Option<String>),
    pub roster: &'a [Participant],
    pub vault_characters: &'a [CharacterSheetRecord],
    pub session_npcs: &'a [SessionNpcEntry],
}

fn quick_template_spec(key: &str) -> Option<(SpawnFactionRole, PendingTokenSpawn)> {
    match key.trim() {
        "tpl:ally" => Some((
            SpawnFactionRole::AllyNpc,
            PendingTokenSpawn {
                entity_id: None,
                label: "Allied Operative".to_string(),
                model_preset: "civilian_rifle".to_string(),
                color_hex: SpawnFactionRole::AllyNpc.default_color_hex().to_string(),
                portrait_url: None,
                visibility: MessageVisibility::Public,
                is_template: true,
            },
        )),
        "tpl:enemy" => Some((
            SpawnFactionRole::EnemyNpc,
            PendingTokenSpawn {
                entity_id: None,
                label: "Hostile Guard".to_string(),
                model_preset: "secops_sentry".to_string(),
                color_hex: SpawnFactionRole::EnemyNpc.default_color_hex().to_string(),
                portrait_url: None,
                visibility: MessageVisibility::Public,
                is_template: true,
            },
        )),
        "tpl:hidden_enemy" => Some((
            SpawnFactionRole::EnemyNpc,
            PendingTokenSpawn {
                entity_id: None,
                label: "Hidden Ambush".to_string(),
                model_preset: "secops_sentry".to_string(),
                color_hex: SpawnFactionRole::EnemyNpc.default_color_hex().to_string(),
                portrait_url: None,
                visibility: MessageVisibility::GmOnly,
                is_template: true,
            },
        )),
        "tpl:civilian" => Some((
            SpawnFactionRole::NeutralNpc,
            PendingTokenSpawn {
                entity_id: None,
                label: "Civilian".to_string(),
                model_preset: "civilian_unarmed".to_string(),
                color_hex: SpawnFactionRole::NeutralNpc.default_color_hex().to_string(),
                portrait_url: None,
                visibility: MessageVisibility::Public,
                is_template: true,
            },
        )),
        "tpl:drone" => Some((
            SpawnFactionRole::EnemyNpc,
            PendingTokenSpawn {
                entity_id: None,
                label: "Security Android".to_string(),
                model_preset: "android_security".to_string(),
                color_hex: "#ef4444".to_string(),
                portrait_url: None,
                visibility: MessageVisibility::Public,
                is_template: true,
            },
        )),
        _ => None,
    }
}

/// Formats grouped `<optgroup>` options for `#map-spawn-source-select`.
#[must_use]
pub fn format_spawn_source_options_html(
    cat: &SpawnSourceCatalog<'_>,
    selected_key: &str,
) -> String {
    if cat.is_observer {
        return r#"<option value="">Observer mode (read-only)</option>"#.to_string();
    }

    let opt = |val: &str, text: &str| {
        let sel = if selected_key == val { " selected" } else { "" };
        format!(
            r#"<option value="{}"{sel}>{}</option>"#,
            escape_html(val),
            escape_html(text)
        )
    };

    let mut char_opts = String::new();
    if !cat.active_sheet_empty {
        let key = format!("char:{}", cat.active_sheet_id);
        let label = format!("Active Sheet: {}", cat.active_sheet_name);
        char_opts.push_str(&opt(&key, &label));
    }
    for p in cat.roster {
        if matches!(p.role, SessionRole::AiGm | SessionRole::Observer) {
            continue;
        }
        if !cat.can_author && cat.local_user_id != Some(p.user_id.as_str()) {
            continue;
        }
        let key = format!("roster:{}", p.user_id);
        let label = format!("Player: {}", p.display_name);
        char_opts.push_str(&opt(&key, &label));
    }
    if cat.can_author {
        for rec in cat.vault_characters {
            if !cat.active_sheet_empty && rec.character_id == cat.active_sheet_id {
                continue;
            }
            let key = format!("vault:{}", rec.character_id);
            let label = format!("Vault: {}", rec.character_name);
            char_opts.push_str(&opt(&key, &label));
        }
    }

    let mut out = String::new();
    if !char_opts.is_empty() {
        out.push_str(&format!(
            r#"<optgroup label="Characters (Party &amp; Vault)">{char_opts}</optgroup>"#
        ));
    }

    if cat.can_author && !cat.session_npcs.is_empty() {
        let mut npc_opts = String::new();
        for npc in cat.session_npcs {
            let key = format!("npc:{}", npc.character_id);
            let disp_tag = npc
                .disposition
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|d| format!(" [{d}]"))
                .unwrap_or_default();
            let label = format!("{} ({}){disp_tag}", npc.character_name, npc.callsign_or_role);
            npc_opts.push_str(&opt(&key, &label));
        }
        out.push_str(&format!(
            r#"<optgroup label="Session NPCs">{npc_opts}</optgroup>"#
        ));
    }

    if cat.can_author {
        let mut tpl_opts = String::new();
        for (val, text) in [
            ("tpl:ally", "Allied Operative (Ally)"),
            ("tpl:enemy", "Hostile Guard (Enemy)"),
            ("tpl:hidden_enemy", "Hidden Ambush (GM Only Enemy)"),
            ("tpl:civilian", "Civilian / Bystander (Neutral)"),
            ("tpl:drone", "Security Android / Drone (Enemy)"),
        ] {
            tpl_opts.push_str(&opt(val, text));
        }
        out.push_str(&format!(
            r#"<optgroup label="Quick Templates">{tpl_opts}</optgroup>"#
        ));
    }

    if out.is_empty() {
        out.push_str(r#"<option value="">Select or load a character first</option>"#);
    }
    out
}

/// Resolves a source key (`char:*`, `roster:*`, `vault:*`, `npc:*`, `tpl:*`) into `(SpawnFactionRole, PendingTokenSpawn)`.
#[must_use]
pub fn resolve_spawn_source_spec(
    cat: &SpawnSourceCatalog<'_>,
    source_key: &str,
) -> Option<(SpawnFactionRole, PendingTokenSpawn)> {
    let key = source_key.trim();
    if let Some(cid) = key.strip_prefix("char:") {
        if cat.active_sheet_empty || cid != cat.active_sheet_id {
            return None;
        }
        let eid = cat
            .local_user_id
            .filter(|uid| cat.roster.iter().any(|p| p.user_id == *uid))
            .map(str::to_string)
            .unwrap_or_else(|| cid.to_string());
        let (preset, color, portrait) = cat.active_sheet_spec.clone();
        return Some((
            SpawnFactionRole::PartyPc,
            PendingTokenSpawn {
                entity_id: Some(eid),
                label: cat.active_sheet_name.to_string(),
                model_preset: preset,
                color_hex: color,
                portrait_url: portrait,
                visibility: MessageVisibility::Public,
                is_template: false,
            },
        ));
    }
    if let Some(uid) = key.strip_prefix("roster:") {
        let part = cat.roster.iter().find(|p| p.user_id == uid)?;
        if !cat.can_author && cat.local_user_id != Some(uid) {
            return None;
        }
        let bound_vault = part
            .character_id
            .as_deref()
            .and_then(|cid| cat.vault_characters.iter().find(|c| c.character_id == cid));
        let (preset, color, portrait) = if cat.local_user_id == Some(uid) && !cat.active_sheet_empty
        {
            cat.active_sheet_spec.clone()
        } else if let Some(rec) = bound_vault {
            rec.resolved_miniature_spec("valkyrie_rig", SpawnFactionRole::PartyPc.default_color_hex())
        } else {
            (
                "valkyrie_rig".to_string(),
                SpawnFactionRole::PartyPc.default_color_hex().to_string(),
                None,
            )
        };
        return Some((
            SpawnFactionRole::PartyPc,
            PendingTokenSpawn {
                entity_id: Some(part.user_id.clone()),
                label: part.display_name.clone(),
                model_preset: preset,
                color_hex: color,
                portrait_url: portrait,
                visibility: MessageVisibility::Public,
                is_template: false,
            },
        ));
    }
    if let Some(cid) = key.strip_prefix("vault:") {
        if !cat.can_author {
            return None;
        }
        let rec = cat.vault_characters.iter().find(|c| c.character_id == cid)?;
        let (preset, color, portrait) =
            rec.resolved_miniature_spec("", SpawnFactionRole::PartyPc.default_color_hex());
        return Some((
            SpawnFactionRole::PartyPc,
            PendingTokenSpawn {
                entity_id: Some(rec.character_id.clone()),
                label: rec.character_name.clone(),
                model_preset: preset,
                color_hex: color,
                portrait_url: portrait,
                visibility: MessageVisibility::Public,
                is_template: false,
            },
        ));
    }
    if let Some(cid) = key.strip_prefix("npc:") {
        if !cat.can_author {
            return None;
        }
        let npc = cat.session_npcs.iter().find(|n| n.character_id == cid)?;
        return Some(resolve_npc_spawn_spec(npc));
    }
    if key.starts_with("tpl:") && cat.can_author {
        return quick_template_spec(key);
    }
    None
}

/// Converts a [`SessionNpcEntry`] into a ready-to-place `(SpawnFactionRole, PendingTokenSpawn)`.
#[must_use]
pub fn resolve_npc_spawn_spec(npc: &SessionNpcEntry) -> (SpawnFactionRole, PendingTokenSpawn) {
    let faction = SpawnFactionRole::from_disposition(npc.disposition.as_deref());
    let default_col = faction.default_color_hex();
    let (preset, color, portrait) = if let Some(sheet) = npc.gm_character.as_ref() {
        sheet.resolved_miniature_spec("", default_col)
    } else {
        let inferred = infer_token_model_preset_str(
            &format!("{} {}", npc.character_name, npc.callsign_or_role),
            false,
        );
        (inferred.to_string(), default_col.to_string(), None)
    };
    (
        faction,
        PendingTokenSpawn {
            entity_id: Some(npc.character_id.clone()),
            label: npc.character_name.clone(),
            model_preset: preset,
            color_hex: color,
            portrait_url: portrait,
            visibility: MessageVisibility::Public,
            is_template: false,
        },
    )
}

fn next_unique_template_id_and_label(
    map: &satya_schema::GmMapUpdateRequest,
    base_label: &str,
) -> (String, String) {
    let slug = slugify_identifier(base_label, "token");
    let prefix = format!("npc-{slug}");
    let mut n = 1usize;
    let eid = loop {
        let candidate = format!("{prefix}-{n}");
        if !map.tokens.iter().any(|t| t.entity_id == candidate) {
            break candidate;
        }
        n += 1;
    };
    let clean_label = if base_label.trim().is_empty() {
        "NPC Token".to_string()
    } else {
        base_label.trim().to_string()
    };
    let same_name_count = map
        .tokens
        .iter()
        .filter(|t| {
            t.label == clean_label || t.label.starts_with(&format!("{clean_label} #"))
        })
        .count();
    let final_label = if same_name_count == 0 {
        clean_label
    } else {
        format!("{clean_label} #{}", same_name_count + 1)
    };
    (eid, final_label)
}

/// Spawns or updates a miniature on `ui.map`'s active floor, selecting it and returning a
/// synchronized [`MoveMapTokenRequest`].
pub fn apply_spawn_token_local(
    ui: &mut TacticalMapUiState,
    spawn: &PendingTokenSpawn,
    target_m: Option<(f32, f32)>,
) -> MoveMapTokenRequest {
    ui.ensure_vector_scene_populated();
    let (eid, final_label) = if let Some(explicit) = spawn
        .entity_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        && !spawn.is_template
    {
        let lbl = if spawn.label.trim().is_empty() {
            explicit.to_string()
        } else {
            spawn.label.trim().to_string()
        };
        (explicit.to_string(), lbl)
    } else {
        next_unique_template_id_and_label(&ui.map, &spawn.label)
    };

    let occupied_m: Vec<(f32, f32)> = ui
        .map
        .tokens
        .iter()
        .filter(|t| t.entity_id != eid && ui.map.token_floor(&t.entity_id) == ui.map.active_floor)
        .map(|t| ui.map.token_pos_m(t))
        .collect();

    let (bw_m, bh_m) = ui.map.board_size_m();
    let pref_cm = target_m.map_or_else(
        || ((bw_m * 50.0).round() as i32, (bh_m * 50.0).round() as i32),
        |(xm, ym)| ((xm * 100.0).round() as i32, (ym * 100.0).round() as i32),
    );
    let (px_cm, py_cm) = if target_m.is_some() {
        resolve_token_destination_cm(&ui.map, &eid, pref_cm.0, pref_cm.1)
            .unwrap_or_else(|_| find_unblocked_spawn_pos_cm(&ui.map, pref_cm.0, pref_cm.1, &occupied_m))
    } else {
        find_unblocked_spawn_pos_cm(&ui.map, pref_cm.0, pref_cm.1, &occupied_m)
    };

    let cell_cm = ui.map.cell_size_cm.max(25);
    let gx = (px_cm / cell_cm).clamp(0, (ui.map.grid_width - 1).max(0));
    let gy = (py_cm / cell_cm).clamp(0, (ui.map.grid_height - 1).max(0));
    let preset = if spawn.model_preset.trim().is_empty() {
        "civilian_unarmed".to_string()
    } else {
        spawn.model_preset.trim().to_string()
    };
    let color = satya_schema::tactical_map_dressing_dto::parse_hex_rgb(&spawn.color_hex)
        .map(satya_schema::tactical_map_dressing_dto::format_rgb_hex)
        .unwrap_or_else(|| "#38bdf8".to_string());
    let active_floor = ui.map.active_floor;
    let elev_cm = ui.map.floor_elevation_cm(active_floor);
    let facing_deg = if color == SpawnFactionRole::EnemyNpc.default_color_hex() {
        270
    } else {
        90
    };

    if let Some(tok) = ui.map.tokens.iter_mut().find(|t| t.entity_id == eid) {
        tok.label = final_label.clone();
        tok.x = gx;
        tok.y = gy;
        tok.visibility = spawn.visibility;
    } else {
        ui.map.tokens.push(TokenPlacement {
            entity_id: eid.clone(),
            label: final_label.clone(),
            x: gx,
            y: gy,
            visibility: spawn.visibility,
        });
    }

    if let Some(vis) = ui.map.token_visuals.iter_mut().find(|v| v.entity_id == eid) {
        vis.model_preset = preset.clone();
        vis.color_hex = color.clone();
        vis.floor_index = active_floor;
        vis.elevation_cm = elev_cm;
        vis.pos_x_cm = Some(px_cm);
        vis.pos_y_cm = Some(py_cm);
        if spawn.portrait_url.is_some() {
            vis.portrait_url = spawn.portrait_url.clone();
        }
    } else {
        ui.map.token_visuals.push(TokenVisualSpec {
            entity_id: eid.clone(),
            model_preset: preset.clone(),
            color_hex: color.clone(),
            facing_deg,
            elevation_cm: elev_cm,
            floor_index: active_floor,
            stance_pose: TokenStanceKind::Standing,
            portrait_url: spawn.portrait_url.clone(),
            pos_x_cm: Some(px_cm),
            pos_y_cm: Some(py_cm),
        });
    }

    ui.selected_entity_id = Some(eid.clone());
    ui.recompute_overlays();

    MoveMapTokenRequest {
        entity_id: eid,
        label: Some(final_label),
        to_x: gx,
        to_y: gy,
        to_x_cm: Some(px_cm),
        to_y_cm: Some(py_cm),
        to_floor: Some(active_floor),
        facing_deg: Some(facing_deg),
        model_preset: Some(preset),
        color_hex: Some(color),
        stance_pose: Some(TokenStanceKind::Standing),
        portrait_url: spawn.portrait_url.clone(),
        visibility: Some(spawn.visibility),
        remove: false,
    }
}

/// Removes `entity_id` from `ui.map`, picks a fallback selection on the active floor, and returns
/// the [`MoveMapTokenRequest`] with `remove: true`.
pub fn apply_remove_token_local(
    ui: &mut TacticalMapUiState,
    entity_id: &str,
) -> Option<MoveMapTokenRequest> {
    let idx = ui.map.tokens.iter().position(|t| t.entity_id == entity_id)?;
    let removed = ui.map.tokens.remove(idx);
    ui.map.token_visuals.retain(|v| v.entity_id != entity_id);
    if ui.selected_entity_id.as_deref() == Some(entity_id) {
        ui.selected_entity_id = ui
            .map
            .tokens
            .iter()
            .find(|t| ui.map.token_floor(&t.entity_id) == ui.map.active_floor)
            .or_else(|| ui.map.tokens.first())
            .map(|t| t.entity_id.clone());
    }
    ui.recompute_overlays();
    Some(MoveMapTokenRequest {
        entity_id: removed.entity_id,
        label: None,
        to_x: removed.x,
        to_y: removed.y,
        to_x_cm: None,
        to_y_cm: None,
        to_floor: None,
        facing_deg: None,
        model_preset: None,
        color_hex: None,
        stance_pose: None,
        portrait_url: None,
        visibility: None,
        remove: true,
    })
}

/// Returns `true` when Click-to-Place miniature mode is currently armed.
#[must_use]
pub fn is_token_click_place_armed() -> bool {
    with_map_ui(|ui| ui.pending_token_spawn.is_some())
}

/// Cancels armed Click-to-Place miniature mode and refreshes spawner DOM controls.
pub fn cancel_token_click_place_mode() {
    let changed = with_map_ui_mut(|ui| ui.pending_token_spawn.take().is_some());
    if changed {
        sync_map_token_spawner_dom();
    }
}

fn with_spawn_catalog<R>(f: impl FnOnce(&SpawnSourceCatalog<'_>) -> R) -> R {
    let can_author = local_user_can_author_map();
    let is_observer = local_user_is_observer_in_session();
    with_state(|st| {
        let local_uid = st.user.as_ref().map(|u| u.user_id.as_str());
        let active_id = if st.character_sheet.character_id.trim().is_empty() {
            format!("char-{}", st.character_sheet.preset_id)
        } else {
            st.character_sheet.character_id.clone()
        };
        let active_spec = st.character_sheet.resolved_miniature_spec(
            "valkyrie_rig",
            SpawnFactionRole::PartyPc.default_color_hex(),
        );
        let cat = SpawnSourceCatalog {
            can_author,
            is_observer,
            local_user_id: local_uid,
            active_sheet_id: &active_id,
            active_sheet_name: &st.character_sheet.character_name,
            active_sheet_empty: st.character_sheet.is_unselected(),
            active_sheet_spec: active_spec,
            roster: &st.roster,
            vault_characters: &st.character_sheet.saved_vault_list,
            session_npcs: &st.session_npcs,
        };
        f(&cat)
    })
}

fn apply_resolved_spawn_to_form(faction: SpawnFactionRole, spec: &PendingTokenSpawn) {
    set_input_value("map-spawn-label-input", &spec.label);
    set_select_value("map-spawn-faction-select", faction.as_str());
    set_select_value("map-spawn-model-select", &spec.model_preset);
    set_input_value("map-spawn-color-input", &spec.color_hex);
    set_select_value(
        "map-spawn-visibility-select",
        if spec.visibility == MessageVisibility::GmOnly {
            "GM_ONLY"
        } else {
            "PUBLIC"
        },
    );
}

fn build_pending_spawn_from_form() -> PendingTokenSpawn {
    let source_key = select_value("map-spawn-source-select");
    let resolved = with_spawn_catalog(|cat| resolve_spawn_source_spec(cat, &source_key));
    let can_author = local_user_can_author_map();

    let raw_label = input_value("map-spawn-label-input");
    let raw_faction = SpawnFactionRole::from_slug(&select_value("map-spawn-faction-select"));
    let raw_model = select_value("map-spawn-model-select");
    let raw_color = input_value("map-spawn-color-input");
    let raw_vis = select_value("map-spawn-visibility-select");

    let visibility = if can_author && raw_vis.eq_ignore_ascii_case("GM_ONLY") {
        MessageVisibility::GmOnly
    } else {
        MessageVisibility::Public
    };
    let color_hex = satya_schema::tactical_map_dressing_dto::parse_hex_rgb(&raw_color)
        .map(satya_schema::tactical_map_dressing_dto::format_rgb_hex)
        .unwrap_or_else(|| raw_faction.default_color_hex().to_string());

    if let Some((_, mut base)) = resolved {
        if !raw_label.trim().is_empty() {
            base.label = raw_label.trim().to_string();
        }
        if !raw_model.trim().is_empty() {
            base.model_preset = raw_model;
        }
        base.color_hex = color_hex;
        base.visibility = visibility;
        base
    } else {
        let label = if raw_label.trim().is_empty() {
            "Miniature".to_string()
        } else {
            raw_label.trim().to_string()
        };
        let model_preset = if raw_model.trim().is_empty() {
            infer_token_model_preset_str(&label, visibility == MessageVisibility::GmOnly)
                .to_string()
        } else {
            raw_model
        };
        PendingTokenSpawn {
            entity_id: None,
            label,
            model_preset,
            color_hex,
            portrait_url: None,
            visibility,
            is_template: true,
        }
    }
}

/// Formats the active-floor token roster for `#map-active-tokens-list` with select and 1-click remove controls.
#[must_use]
pub fn format_map_active_tokens_list_html(
    map: &GmMapUpdateRequest,
    selected_entity_id: Option<&str>,
    can_remove: bool,
) -> String {
    let active_floor = map.active_floor;
    let tokens: Vec<&TokenPlacement> = map
        .tokens
        .iter()
        .filter(|t| map.token_floor(&t.entity_id) == active_floor)
        .collect();
    if tokens.is_empty() {
        return r#"<span class="stat-note">No miniatures on this floor.</span>"#.to_string();
    }
    let mut out = String::new();
    for tok in tokens {
        let is_sel = selected_entity_id == Some(tok.entity_id.as_str());
        let sel_cls = if is_sel { " is-selected" } else { "" };
        let eid_attr = escape_js_single_quoted_attr(&tok.entity_id);
        let label_html = escape_html(&tok.label);
        let rem_btn = if can_remove {
            format!(
                r#"<button type="button" class="btn-chip map-token-remove-x" title="Remove miniature from map" onclick="window.satyaRemoveMapTokenById('{eid_attr}')">×</button>"#
            )
        } else {
            String::new()
        };
        out.push_str(&format!(
            r#"<div class="map-active-token-row{sel_cls}"><button type="button" class="btn-chip map-token-select-btn" onclick="window.satyaSelectMapTokenById('{eid_attr}')">{label_html} ({},{})</button>{rem_btn}</div>"#,
            tok.x, tok.y
        ));
    }
    out
}

/// Synchronizes `#map-token-spawner-panel` visibility, source dropdown options, and GM-only buttons.
pub fn sync_map_token_spawner_dom() {
    let can_author = local_user_can_author_map();
    let is_observer = local_user_is_observer_in_session();
    let (panel_open, click_armed, has_selected, selected_id, map_snapshot) = with_map_ui(|ui| {
        (
            ui.token_spawner_open,
            ui.pending_token_spawn.is_some(),
            ui.selected_entity_id
                .as_deref()
                .is_some_and(|id| ui.map.tokens.iter().any(|t| t.entity_id == id)),
            ui.selected_entity_id.clone(),
            ui.map.clone(),
        )
    });

    set_display(
        "btn-map-add-token-toggle",
        if is_observer { "none" } else { "inline-flex" },
    );
    set_display(
        "btn-map-remove-token",
        if can_author && !is_observer {
            "inline-flex"
        } else {
            "none"
        },
    );
    set_button_disabled("btn-map-remove-token", !has_selected);
    set_html(
        "map-active-tokens-list",
        &format_map_active_tokens_list_html(
            &map_snapshot,
            selected_id.as_deref(),
            can_author && !is_observer,
        ),
    );
    set_display(
        "map-token-visibility-wrap",
        if can_author && !is_observer {
            "inline-flex"
        } else {
            "none"
        },
    );
    set_display(
        "map-spawn-visibility-wrap",
        if can_author && !is_observer {
            "inline-flex"
        } else {
            "none"
        },
    );
    set_display(
        "map-token-spawner-panel",
        if panel_open && !is_observer {
            "flex"
        } else {
            "none"
        },
    );

    if panel_open && !is_observer {
        let cur_sel = select_value("map-spawn-source-select");
        let opts_html = with_spawn_catalog(|cat| {
            let fallback = if !cat.active_sheet_empty {
                format!("char:{}", cat.active_sheet_id)
            } else if cat.can_author {
                "tpl:enemy".to_string()
            } else {
                cat.local_user_id
                    .map(|uid| format!("roster:{uid}"))
                    .unwrap_or_default()
            };
            let eff_sel = if cur_sel.trim().is_empty() {
                fallback
            } else {
                cur_sel.clone()
            };
            format_spawn_source_options_html(cat, &eff_sel)
        });
        set_html("map-spawn-source-select", &opts_html);
    }

    set_text(
        "btn-map-spawn-click-mode",
        if click_armed {
            "Cancel Click-Place (Esc)"
        } else {
            "Click Map to Place"
        },
    );
    set_class(
        "btn-map-spawn-click-mode",
        if click_armed {
            "btn btn-sm btn-accent"
        } else {
            "btn btn-sm btn-secondary"
        },
    );
    set_text(
        "map-spawn-status-hint",
        if click_armed {
            "Click anywhere on the map canvas to place this miniature (Esc to cancel)."
        } else {
            ""
        },
    );
}

/// Toggles the `#map-token-spawner-panel` drawer inside the Maps tab.
#[wasm_bindgen]
pub fn satya_toggle_map_token_spawner() {
    if local_user_is_observer_in_session() {
        return;
    }
    let opened = with_map_ui_mut(|ui| {
        ui.token_spawner_open = !ui.token_spawner_open;
        if !ui.token_spawner_open {
            ui.pending_token_spawn = None;
        }
        ui.token_spawner_open
    });
    if opened {
        crate::wasm_client::map_3d::set_map_controls_drawer_open(true, false);
    }
    sync_map_token_spawner_dom();
    if opened {
        satya_select_map_spawn_source();
    }
}

/// Populates the spawner inputs from the currently selected `#map-spawn-source-select` option.
#[wasm_bindgen]
pub fn satya_select_map_spawn_source() {
    let source_key = select_value("map-spawn-source-select");
    if let Some((faction, spec)) =
        with_spawn_catalog(|cat| resolve_spawn_source_spec(cat, &source_key))
    {
        apply_resolved_spawn_to_form(faction, &spec);
    }
}

/// Updates `#map-spawn-color-input` to match the chosen alignment in `#map-spawn-faction-select`.
#[wasm_bindgen]
pub fn satya_spawn_faction_changed() {
    let faction = SpawnFactionRole::from_slug(&select_value("map-spawn-faction-select"));
    set_input_value("map-spawn-color-input", faction.default_color_hex());
}

/// Immediately spawns the configured miniature onto an unobstructed spot on the active floor.
#[wasm_bindgen]
pub fn satya_spawn_map_token_now() {
    if local_user_is_observer_in_session() {
        return;
    }
    let spec = build_pending_spawn_from_form();
    let req = with_map_ui_mut(|ui| {
        ui.pending_token_spawn = None;
        apply_spawn_token_local(ui, &spec, None)
    });
    mark_map_wgpu_dirty();
    refresh_map_dom_and_wgpu();
    post_move_token_if_in_session(req);
}

/// Arms or cancels Click-to-Place miniature mode using the current spawner form values.
#[wasm_bindgen]
pub fn satya_toggle_map_click_place_mode() {
    if local_user_is_observer_in_session() {
        return;
    }
    let already_armed = is_token_click_place_armed();
    if already_armed {
        cancel_token_click_place_mode();
        return;
    }
    let spec = build_pending_spawn_from_form();
    with_map_ui_mut(|ui| {
        ui.token_spawner_open = true;
        ui.pending_token_spawn = Some(spec);
    });
    sync_map_token_spawner_dom();
}

/// Removes the currently selected miniature from the active tactical map (GM / Solo / offline).
#[wasm_bindgen]
pub fn satya_remove_selected_map_token() {
    if !local_user_can_author_map() || local_user_is_observer_in_session() {
        return;
    }
    let req_opt = with_map_ui_mut(|ui| {
        let sel_id = ui.selected_entity_id.clone()?;
        apply_remove_token_local(ui, &sel_id)
    });
    let Some(req) = req_opt else {
        return;
    };
    mark_map_wgpu_dirty();
    refresh_map_dom_and_wgpu();
    post_move_token_if_in_session(req);
}

/// Selects a miniature token by `entity_id` from `#map-active-tokens-list`.
#[wasm_bindgen]
pub fn satya_select_map_token_by_id(entity_id: String) {
    let eid = entity_id.trim();
    if eid.is_empty() {
        return;
    }
    let selected = with_map_ui_mut(|ui| {
        if ui.map.tokens.iter().any(|t| t.entity_id == eid) {
            ui.selected_entity_id = Some(eid.to_string());
            ui.recompute_overlays();
            true
        } else {
            false
        }
    });
    if selected {
        mark_map_wgpu_dirty();
        refresh_map_dom_and_wgpu();
    }
}

/// Removes a miniature token by `entity_id` directly from `#map-active-tokens-list` (GM / Solo / offline).
#[wasm_bindgen]
pub fn satya_remove_map_token_by_id(entity_id: String) {
    if !local_user_can_author_map() || local_user_is_observer_in_session() {
        return;
    }
    let eid = entity_id.trim();
    if eid.is_empty() {
        return;
    }
    let Some(req) = with_map_ui_mut(|ui| apply_remove_token_local(ui, eid)) else {
        return;
    };
    mark_map_wgpu_dirty();
    refresh_map_dom_and_wgpu();
    post_move_token_if_in_session(req);
}

/// Places a Session or Campaign NPC miniature onto the active battlemap and focuses the Maps tab.
#[wasm_bindgen]
pub fn satya_place_npc_on_battlemap(character_id: String) {
    if !local_user_can_author_map() || local_user_is_observer_in_session() {
        return;
    }
    let cid = character_id.trim();
    if cid.is_empty() {
        return;
    }
    let npc_opt = with_state(|st| {
        st.session_npcs
            .iter()
            .find(|n| n.character_id == cid)
            .or_else(|| st.campaign_npcs.iter().find(|n| n.character_id == cid))
            .cloned()
    });
    let Some(npc) = npc_opt else {
        return;
    };
    let (_, spec) = resolve_npc_spawn_spec(&npc);
    let req = with_map_ui_mut(|ui| apply_spawn_token_local(ui, &spec, None));
    crate::wasm_client::notebook::satya_select_notebook_tab("maps".to_string());
    mark_map_wgpu_dirty();
    refresh_map_dom_and_wgpu();
    post_move_token_if_in_session(req);
}

/// Places or updates the currently loaded Character Sheet's miniature on the active battlemap.
#[wasm_bindgen]
pub fn satya_place_active_character_on_map() {
    if local_user_is_observer_in_session() {
        return;
    }
    let spawn_opt = with_state(|st| {
        if st.character_sheet.is_unselected() {
            return None;
        }
        let eid = st
            .user
            .as_ref()
            .filter(|u| {
                st.session_id.is_some() && st.roster.iter().any(|p| p.user_id == u.user_id)
            })
            .map(|u| u.user_id.clone())
            .unwrap_or_else(|| {
                if st.character_sheet.character_id.trim().is_empty() {
                    format!("char-{}", st.character_sheet.preset_id)
                } else {
                    st.character_sheet.character_id.clone()
                }
            });
        let (preset, color, portrait) = st.character_sheet.resolved_miniature_spec(
            "valkyrie_rig",
            SpawnFactionRole::PartyPc.default_color_hex(),
        );
        Some(PendingTokenSpawn {
            entity_id: Some(eid),
            label: st.character_sheet.character_name.clone(),
            model_preset: preset,
            color_hex: color,
            portrait_url: portrait,
            visibility: MessageVisibility::Public,
            is_template: false,
        })
    });
    let Some(spec) = spawn_opt else {
        return;
    };
    let req = with_map_ui_mut(|ui| apply_spawn_token_local(ui, &spec, None));
    crate::wasm_client::notebook::satya_select_notebook_tab("maps".to_string());
    mark_map_wgpu_dirty();
    refresh_map_dom_and_wgpu();
    post_move_token_if_in_session(req);
}

/// Live-syncs the active Character Sheet's assigned `miniature_preset`, `miniature_color_hex`, and
/// `portrait_url` onto any matching token currently placed on the battlemap.
pub fn sync_active_character_miniature_to_map() {
    let char_info = with_state(|st| {
        if st.character_sheet.is_unselected() {
            return None;
        }
        let (preset, color, portrait) = st.character_sheet.resolved_miniature_spec(
            "valkyrie_rig",
            SpawnFactionRole::PartyPc.default_color_hex(),
        );
        Some((
            st.character_sheet.character_id.clone(),
            st.user.as_ref().map(|u| u.user_id.clone()),
            preset,
            color,
            portrait,
        ))
    });
    let Some((cid, uid_opt, preset, color, portrait)) = char_info else {
        return;
    };

    let sync_req = with_map_ui_mut(|ui| {
        let tok = ui
            .map
            .tokens
            .iter()
            .find(|t| {
                (!cid.trim().is_empty() && t.entity_id == cid)
                    || uid_opt
                        .as_deref()
                        .is_some_and(|uid| !uid.is_empty() && t.entity_id == uid)
            })
            .cloned()?;
        let (px_cm, py_cm) = ui.map.token_pos_cm(&tok);
        let tok_fl = ui.map.token_floor(&tok.entity_id);
        let mut stance = TokenStanceKind::Standing;
        if let Some(vis) = ui
            .map
            .token_visuals
            .iter_mut()
            .find(|v| v.entity_id == tok.entity_id)
        {
            vis.model_preset = preset.clone();
            vis.color_hex = color.clone();
            if portrait.is_some() {
                vis.portrait_url = portrait.clone();
            }
            stance = vis.stance_pose;
        } else {
            ui.map.token_visuals.push(TokenVisualSpec {
                entity_id: tok.entity_id.clone(),
                model_preset: preset.clone(),
                color_hex: color.clone(),
                facing_deg: 90,
                elevation_cm: ui.map.floor_elevation_cm(tok_fl),
                floor_index: tok_fl,
                stance_pose: stance,
                portrait_url: portrait.clone(),
                pos_x_cm: Some(px_cm),
                pos_y_cm: Some(py_cm),
            });
        }
        Some(MoveMapTokenRequest {
            entity_id: tok.entity_id,
            label: Some(tok.label),
            to_x: tok.x,
            to_y: tok.y,
            to_x_cm: Some(px_cm),
            to_y_cm: Some(py_cm),
            to_floor: None,
            facing_deg: None,
            model_preset: Some(preset),
            color_hex: Some(color),
            stance_pose: Some(stance),
            portrait_url: portrait,
            visibility: Some(tok.visibility),
            remove: false,
        })
    });

    if let Some(req) = sync_req {
        mark_map_wgpu_dirty();
        refresh_map_dom_and_wgpu();
        post_move_token_if_in_session(req);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wasm_client::character_sheet::CharacterSheetState;

    fn sample_catalog<'a>(
        can_author: bool,
        is_observer: bool,
        roster: &'a [Participant],
        vault: &'a [CharacterSheetRecord],
        npcs: &'a [SessionNpcEntry],
    ) -> SpawnSourceCatalog<'a> {
        SpawnSourceCatalog {
            can_author,
            is_observer,
            local_user_id: Some("u-p1"),
            active_sheet_id: "char-p1",
            active_sheet_name: "Vex Reyes",
            active_sheet_empty: false,
            active_sheet_spec: (
                "sniper_rifle".to_string(),
                "#22c55e".to_string(),
                Some("/api/characters/char-p1/assets/tok-1".to_string()),
            ),
            roster,
            vault_characters: vault,
            session_npcs: npcs,
        }
    }

    #[test]
    fn test_spawn_source_catalog_roles_and_resolution() {
        let roster = vec![
            Participant::human("u-gm", "gm", "GM", SessionRole::Gm),
            Participant::human("u-p1", "p1", "Player 1", SessionRole::Player),
            Participant::human("u-p2", "p2", "Player 2", SessionRole::Player),
        ];
        let vault = vec![CharacterSheetRecord {
            character_id: "char-vault-2".to_string(),
            character_name: "Kira Solis".to_string(),
            miniature_preset: Some("civilian_handgun".to_string()),
            miniature_color_hex: Some("#f59e0b".to_string()),
            ..CharacterSheetRecord::default()
        }];
        let npcs = vec![SessionNpcEntry {
            character_id: "npc-doc".to_string(),
            character_name: "Dr. Bandajara".to_string(),
            callsign_or_role: "Lead Researcher".to_string(),
            disposition: Some("HOSTILE".to_string()),
            ..Default::default()
        }];

        let gm_cat = sample_catalog(true, false, &roster, &vault, &npcs);
        let gm_html = format_spawn_source_options_html(&gm_cat, "npc:npc-doc");
        assert!(gm_html.contains("char:char-p1"));
        assert!(gm_html.contains("roster:u-p2"));
        assert!(gm_html.contains("vault:char-vault-2"));
        assert!(gm_html.contains(r#"value="npc:npc-doc" selected"#));
        assert!(gm_html.contains("tpl:hidden_enemy"));

        let (npc_fac, npc_spec) = resolve_spawn_source_spec(&gm_cat, "npc:npc-doc").unwrap();
        assert_eq!(npc_fac, SpawnFactionRole::EnemyNpc);
        assert_eq!(npc_spec.color_hex, "#f87171");

        let player_cat = sample_catalog(false, false, &roster, &vault, &npcs);
        let player_html = format_spawn_source_options_html(&player_cat, "");
        assert!(player_html.contains("char:char-p1"));
        assert!(player_html.contains("roster:u-p1"));
        assert!(!player_html.contains("roster:u-p2"));
        assert!(!player_html.contains("npc:npc-doc"));
        assert!(!player_html.contains("tpl:enemy"));

        let obs_cat = sample_catalog(false, true, &roster, &vault, &npcs);
        let obs_html = format_spawn_source_options_html(&obs_cat, "");
        assert!(obs_html.contains("Observer mode"));
    }

    #[test]
    fn test_spawn_templates_click_place_removal_and_sheet_sync() {
        let mut ui = TacticalMapUiState::default();
        let initial_count = ui.map.tokens.len();

        let (_, tpl_enemy) = quick_template_spec("tpl:enemy").unwrap();
        let r1 = apply_spawn_token_local(&mut ui, &tpl_enemy, None);
        let r2 = apply_spawn_token_local(&mut ui, &tpl_enemy, Some((6.5, 5.5)));
        assert_eq!(ui.map.tokens.len(), initial_count + 2);
        assert_ne!(r1.entity_id, r2.entity_id);
        assert_eq!(r1.label.as_deref(), Some("Hostile Guard"));
        assert_eq!(r2.label.as_deref(), Some("Hostile Guard #2"));
        assert_eq!(ui.selected_entity_id.as_deref(), Some(r2.entity_id.as_str()));

        // Hidden GM-only template
        let (_, tpl_hidden) = quick_template_spec("tpl:hidden_enemy").unwrap();
        let r3 = apply_spawn_token_local(&mut ui, &tpl_hidden, Some((8.5, 4.5)));
        assert_eq!(r3.visibility, Some(MessageVisibility::GmOnly));

        // Removal selects fallback remaining token
        let rem = apply_remove_token_local(&mut ui, &r3.entity_id).unwrap();
        assert!(rem.remove);
        assert!(!ui.map.tokens.iter().any(|t| t.entity_id == r3.entity_id));
        assert!(ui.selected_entity_id.is_some());

        // Active tokens roster formats select + 1-click remove buttons with JS escaping
        let roster_html = format_map_active_tokens_list_html(
            &ui.map,
            ui.selected_entity_id.as_deref(),
            true,
        );
        assert!(roster_html.contains("satyaSelectMapTokenById("));
        assert!(roster_html.contains("satyaRemoveMapTokenById("));
        let player_roster_html = format_map_active_tokens_list_html(
            &ui.map,
            ui.selected_entity_id.as_deref(),
            false,
        );
        assert!(!player_roster_html.contains("satyaRemoveMapTokenById("));

        // Character Sheet miniature resolution integrates with spawner
        let mut sheet = CharacterSheetState::from_preset("sara_valkyrie");
        sheet.miniature_preset = Some("soldier_rifle".to_string());
        sheet.miniature_color_hex = Some("#10b981".to_string());
        let (preset, color, _) = sheet.resolved_miniature_spec("valkyrie_rig", "#38bdf8");
        assert_eq!(preset, "soldier_rifle");
        assert_eq!(color, "#10b981");
    }
}
