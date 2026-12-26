//! Interactive Character Sheet & Anatomical/Physiological/Psyche Status Tracker state and
//! `#[wasm_bindgen]` handlers for the `#notebook-pane-character` tab.
//!
//! Companion modules re-exported flatly here:
//! - [`crate::wasm_client::character_sheet_views`]: Top summary, all 35 Characteristics, 9 Domain Aptitudes,
//!   10 Derived Metrics, Tactical Pool Envelope, Innate Talents Table, and Trained Skills Table.
//! - [`crate::wasm_client::character_sheet_equip_views`]: Ranged Firearms (with live Ballistics),
//!   Melee Weapons, Armor Profiles, and Field Gear / Ergonomic Encumbrance tables.
//! - [`crate::wasm_client::character_sheet_status_views`]: Human-shaped Anatomical Hit Location SVG diagram,
//!   13-zone physical status editor, Damage/Fatigue/Psyche trackers, and writable Operator Field Notes.
//! - [`crate::wasm_client::character_sheet_record`]: `CharacterSheetRecord` conversion & offline `.satyachar` framing.
//! - [`crate::wasm_client::character_sheet_vault`]: Vault API sync, `.satyachar` file picker, and multimodal assets.

use std::cell::RefCell;

pub use crate::wasm_client::character_sheet_equip_views::*;
pub use crate::wasm_client::character_sheet_record::*;
pub use crate::wasm_client::character_sheet_status_views::*;
pub use crate::wasm_client::character_sheet_vault::*;
pub use crate::wasm_client::character_sheet_views::*;
use crate::wasm_client::chat_and_ttrpg::append_system_notice;
use crate::wasm_client::dom::{
    get_element, input_value, roll_browser_die_i32, select_value, set_class, set_html,
    set_select_value, set_text,
};
use crate::wasm_client::dom_tooltip::{
    TooltipClampSpec, reposition_floating_tooltip_dom, sync_floating_tooltip_dom,
};

pub use satya_ui_core::character_state::{
    AnatomicalZoneState, CarriedItemEntry, CarryItemKey, CarryPlacementState, CharacterSheetState,
    CustomCarriedItem, default_melee_length_cm, format_character_vault_dropdown_options_html,
};

thread_local! {
    /// Cached `(zone_key, html, est_h)` for the active equipment hotspot hover card so `mousemove`
    /// only repositions coordinates instead of rebuilding the full loadout model on every pixel.
    static EQUIP_HOVER_CACHE: RefCell<Option<(String, String, f64)>> = const { RefCell::new(None) };
}
use crate::wasm_client::state::{with_state, with_state_mut};
use satya_engine::{StructuredAmmoId, resolve_hit_location_d20};
pub use satya_engine::{
    BoneFractureStatus, CANONICAL_FIREARM_PRESETS, EXPANDED_FIELD_GEAR_CATALOG, FieldGearItem,
    LOAD_BEARING_CATALOG, lookup_field_gear_preset, lookup_firearm_preset,
};
use wasm_bindgen::prelude::*;


/// Synchronizes `#char-sheet-status-pill`, `#char-sheet-preset-select`, and
/// `#btn-char-sheet-vault-toggle` from thread-local state without rebuilding the stage HTML.
pub fn sync_character_sheet_toolbar_dom() {
    let (pill_text, is_bound, vault_open, dropdown_opts, selected_id) = with_state(|st| {
        let sheet = &st.character_sheet;
        let selected_id = if !sheet.is_unselected()
            && sheet
                .saved_vault_list
                .iter()
                .any(|c| c.character_id == sheet.character_id)
        {
            sheet.character_id.clone()
        } else {
            String::new()
        };
        (
            sheet.format_status_pill_text(),
            sheet.is_session_bound(),
            sheet.vault_panel_open,
            format_character_vault_dropdown_options_html(sheet),
            selected_id,
        )
    });
    set_text("char-sheet-status-pill", &pill_text);
    set_class(
        "char-sheet-status-pill",
        if is_bound {
            "pill pill-active"
        } else {
            "pill pill-muted"
        },
    );
    set_html("char-sheet-preset-select", &dropdown_opts);
    set_select_value("char-sheet-preset-select", &selected_id);
    let (vault_btn_text, vault_btn_cls) = if !is_bound {
        ("Character Vault", "btn btn-sm btn-accent")
    } else if vault_open {
        ("Hide Character Vault", "btn btn-sm btn-accent")
    } else {
        ("Character Vault", "btn btn-sm btn-secondary")
    };
    set_text("btn-char-sheet-vault-toggle", vault_btn_text);
    set_class("btn-char-sheet-vault-toggle", vault_btn_cls);
}

/// Re-renders `#char-sheet-stage-container` and the Character Sheet toolbar from thread-local state.
pub fn render_character_sheet() {
    EQUIP_HOVER_CACHE.with(|c| *c.borrow_mut() = None);
    let notes_dom = input_value("char-sheet-notes-textarea");
    with_state_mut(|st| {
        if get_element("char-sheet-notes-textarea").is_some() {
            st.character_sheet.notes = notes_dom;
        }
    });
    let html = with_state(|st| format_character_sheet_html(&st.character_sheet));
    sync_character_sheet_toolbar_dom();
    if let Some(el) = get_element("char-sheet-stage-container") {
        el.set_inner_html(&html);
    }
}

/// Synchronizes the Character Creation Wizard (`st.wizard`) into `st.character_sheet`.
pub fn apply_wizard_to_character_sheet(st: &mut crate::wasm_client::state::SatyaWasmState) {
    satya_ui_core::character_state::apply_wizard_into_character_sheet(
        &st.wizard,
        &mut st.character_sheet,
    );
}
/// Switches the visible section filter (`"ALL"`, `"STATS"`, `"SKILLS"`, `"EQUIPMENT"`, `"STATUS"`, `"NOTES"`) on the Character Sheet.
#[wasm_bindgen]
pub fn satya_char_sheet_set_section(section: String) {
    with_state_mut(|st| {
        st.character_sheet.section_filter = section.trim().to_ascii_uppercase();
    });
    render_character_sheet();
}

/// Updates the Skill Table tree filter (`"ALL"` or `"TREE_1"`..`"TREE_8"`) and trained-only toggle on the Character Sheet.
#[wasm_bindgen]
pub fn satya_char_sheet_set_skill_filter(tree_code: String, trained_only: bool) {
    with_state_mut(|st| {
        st.character_sheet.skill_tree_filter = tree_code.trim().to_ascii_uppercase();
        st.character_sheet.skills_trained_only = trained_only;
    });
    render_character_sheet();
}

/// Toggles whether the Universal Innate Talents table shows only talents with `N != 1` on the Character Sheet.
#[wasm_bindgen]
pub fn satya_char_sheet_set_talents_non_one_only(non_one_only: bool) {
    with_state_mut(|st| {
        st.character_sheet.talents_non_one_only = non_one_only;
    });
    render_character_sheet();
}

/// Selects one of the 13 anatomical hit zones (`0..13`) on the Human-Shaped Hit Location SVG or table.
#[wasm_bindgen]
pub fn satya_char_sheet_select_zone(zone_idx: usize) {
    with_state_mut(|st| {
        if zone_idx < 13 {
            st.character_sheet.selected_hit_zone = zone_idx;
        }
    });
    render_character_sheet();
}

/// Rolls `1d20` on the Master Anatomical Hit Location Table (`HIT_LOCATION_TABLE`) and selects that zone on the human diagram.
#[wasm_bindgen]
pub fn satya_char_sheet_roll_hit_location() {
    let roll = roll_browser_die_i32(20);
    let spec = resolve_hit_location_d20(roll);
    with_state_mut(|st| {
        st.character_sheet.last_hit_location_roll_d20 = Some(roll);
        st.character_sheet.selected_hit_zone = spec.id as usize;
    });
    render_character_sheet();
    append_system_notice(&format!(
        "Rolled 1d20 Hit Location = {} -> {} (Called Shot +{} Δ_ext): {}",
        roll, spec.name, spec.called_shot_delta_ext, spec.mechanical_notes
    ));
}

/// Updates the physical trauma state (`"wound_tier"`, `"bone_status"`, `"bleed_grade"`, `"stabilize_bleeds"`, `"clear_all"`) of an anatomical hit zone.
#[wasm_bindgen]
pub fn satya_char_sheet_update_zone(zone_idx: usize, field: String, value: String) {
    with_state_mut(|st| {
        st.character_sheet
            .apply_zone_mutation(zone_idx, &field, &value);
    });
    render_character_sheet();
    crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
    crate::wasm_client::character_sheet_vault::schedule_session_character_autosave();
}

/// Adjusts or sets Damage, Fatigue, Exertion, Blood Loss, Morale, or Psyche status fields on the Character Sheet.
#[wasm_bindgen]
pub fn satya_char_sheet_update_status(field: String, value: String) {
    if field.trim().eq_ignore_ascii_case("sync_to_roller") {
        crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
        return;
    }
    with_state_mut(|st| {
        st.character_sheet.apply_status_mutation(&field, &value);
    });
    render_character_sheet();
    crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
    crate::wasm_client::character_sheet_vault::schedule_session_character_autosave();
}

/// Modifies equipped Ranged Firearms, Melee Weapons, Armor Profiles, Load-Bearing Rigs, Field Gear, or Ballistic Range on the Character Sheet.
#[wasm_bindgen]
pub fn satya_char_sheet_modify_equipment(action: String, item_id: String) {
    let act = action.trim().to_ascii_lowercase();
    let resolved_id = if item_id.trim().is_empty() {
        match act.as_str() {
            "add_ranged" => select_value("char-add-ranged-select"),
            "add_melee" => select_value("char-add-melee-select"),
            "add_armor" => select_value("char-add-armor-select"),
            "add_gear" => select_value("char-add-gear-select"),
            "add_rig" => select_value("char-add-rig-select"),
            _ => String::new(),
        }
    } else {
        item_id.trim().to_string()
    };
    with_state_mut(|st| {
        st.character_sheet
            .apply_equipment_mutation(&act, &resolved_id);
    });
    render_character_sheet();
    crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
    crate::wasm_client::character_sheet_vault::schedule_session_character_autosave();
}

/// Shows or updates the floating equipment pop-up hover card (`#char-equip-hover-card`) for a body zone or container.
#[wasm_bindgen]
pub fn satya_char_sheet_hover_equip_zone(zone_key: String, client_x: f64, client_y: f64) {
    let cached = EQUIP_HOVER_CACHE.with(|c| {
        c.borrow()
            .as_ref()
            .filter(|(k, _, _)| k == &zone_key)
            .map(|(_, html, est_h)| (!html.is_empty(), *est_h))
    });
    if let Some((has_tip, est_h)) = cached {
        if has_tip {
            reposition_floating_tooltip_dom(
                "char-equip-hover-card",
                "char-equip-diagram-wrap",
                client_x,
                client_y,
                TooltipClampSpec {
                    offset_x_px: 14.0,
                    offset_y_px: 14.0,
                    est_width_px: 316.0,
                    est_height_px: est_h,
                    margin_px: 8.0,
                },
            );
        }
        return;
    }

    let tip =
        with_state(|st| format_equipment_zone_hover_card_html(&st.character_sheet, &zone_key));
    if let Some((html, est_h)) = tip {
        EQUIP_HOVER_CACHE.with(|c| *c.borrow_mut() = Some((zone_key, html.clone(), est_h)));
        sync_floating_tooltip_dom(
            "char-equip-hover-card",
            "char-equip-diagram-wrap",
            true,
            client_x,
            client_y,
            &html,
            TooltipClampSpec {
                offset_x_px: 14.0,
                offset_y_px: 14.0,
                est_width_px: 316.0,
                est_height_px: est_h,
                margin_px: 8.0,
            },
        );
    } else {
        EQUIP_HOVER_CACHE.with(|c| *c.borrow_mut() = Some((zone_key, String::new(), 0.0)));
        sync_floating_tooltip_dom(
            "char-equip-hover-card",
            "char-equip-diagram-wrap",
            false,
            0.0,
            0.0,
            "",
            TooltipClampSpec::default(),
        );
    }
}

/// Hides the floating equipment pop-up hover card (`#char-equip-hover-card`).
#[wasm_bindgen]
pub fn satya_char_sheet_clear_equip_hover() {
    EQUIP_HOVER_CACHE.with(|c| *c.borrow_mut() = None);
    sync_floating_tooltip_dom(
        "char-equip-hover-card",
        "char-equip-diagram-wrap",
        false,
        0.0,
        0.0,
        "",
        TooltipClampSpec::default(),
    );
}

/// Pins or clears a carry location / container on the Equipment Carry Figure and highlights matching rows.
#[wasm_bindgen]
pub fn satya_char_sheet_select_equip_zone(zone_key: String) {
    let trimmed = zone_key.trim();
    with_state_mut(|st| {
        if trimmed.is_empty() || st.character_sheet.selected_equip_zone.as_deref() == Some(trimmed)
        {
            st.character_sheet.selected_equip_zone = None;
            st.character_sheet.equip_zone_filter_tables = false;
        } else {
            st.character_sheet.selected_equip_zone = Some(trimmed.to_string());
        }
    });
    render_character_sheet();
}

/// Toggles table filtering to only rows stored at the currently pinned equipment carry location.
#[wasm_bindgen]
pub fn satya_char_sheet_toggle_equip_zone_filter() {
    with_state_mut(|st| {
        if st.character_sheet.selected_equip_zone.is_some() {
            st.character_sheet.equip_zone_filter_tables =
                !st.character_sheet.equip_zone_filter_tables;
        } else {
            st.character_sheet.equip_zone_filter_tables = false;
        }
    });
    render_character_sheet();
}

/// Updates the carry location slot, container rig/pack, or quantity of a carried item on the Character Sheet.
#[wasm_bindgen]
pub fn satya_char_sheet_update_carry(item_key: String, field: String, value: String) {
    with_state_mut(|st| {
        st.character_sheet
            .apply_carry_mutation(&item_key, &field, &value);
    });
    render_character_sheet();
    crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
    crate::wasm_client::character_sheet_vault::schedule_session_character_autosave();
}

/// Adds a user-authored custom item from the Equipment Loadout custom item inputs onto the Character Sheet.
#[wasm_bindgen]
pub fn satya_char_sheet_add_custom_item() {
    let name = input_value("char-custom-item-name");
    let mass_kg = input_value("char-custom-item-kg")
        .trim()
        .parse::<f64>()
        .unwrap_or(0.25);
    let slot_code = select_value("char-custom-item-slot");
    let container_code = select_value("char-custom-item-container");
    let notes = input_value("char-custom-item-notes");
    with_state_mut(|st| {
        st.character_sheet
            .add_custom_item(&name, mass_kg, &slot_code, &container_code, &notes);
    });
    render_character_sheet();
    crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
    crate::wasm_client::character_sheet_vault::schedule_session_character_autosave();
}

/// Saves or updates the writable Operator Field Notes (`#char-sheet-notes-textarea`) in [`CharacterSheetState`].
#[wasm_bindgen]
pub fn satya_char_sheet_save_notes(mode: String) {
    let current = input_value("char-sheet-notes-textarea");
    with_state_mut(|st| {
        if mode == "clear" {
            st.character_sheet.notes.clear();
        } else if mode == "stamp_status" {
            let pill = st.character_sheet.format_status_pill_text();
            st.character_sheet.notes = if current.trim().is_empty() {
                format!("[Status Log] {pill}")
            } else {
                format!("{}\n[Status Log] {pill}", current.trim_end())
            };
        } else {
            st.character_sheet.notes = current;
        }
    });
    if mode == "clear" || mode == "stamp_status" {
        render_character_sheet();
    }
    if mode != "input" {
        crate::wasm_client::character_sheet_vault::schedule_session_character_autosave();
    }
}

/// Updates the assigned battlemap miniature figure preset and default tint color on the active
/// Character Sheet, triggers Vault autosave, and live-syncs any matching map token.
#[wasm_bindgen]
pub fn satya_char_sheet_update_miniature() {
    let raw_preset = select_value("char-mini-preset-select");
    let raw_color = input_value("char-mini-color-input");
    let preset_opt = {
        let trimmed = raw_preset.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_string())
    };
    let color_opt = satya_schema::tactical_map_dressing_dto::parse_hex_rgb(&raw_color)
        .map(satya_schema::tactical_map_dressing_dto::format_rgb_hex);

    with_state_mut(|st| {
        st.character_sheet.miniature_preset = preset_opt;
        st.character_sheet.miniature_color_hex = color_opt;
    });
    render_character_sheet();
    crate::wasm_client::character_sheet_vault::schedule_session_character_autosave();
    crate::wasm_client::map_token_spawner::sync_active_character_miniature_to_map();
}

/// Opens the Character Vault & Multimodal Assets tray so the user can upload a `.png`/`.webp`
/// tactical token or `.glb` 3D miniature for the active character.
#[wasm_bindgen]
pub fn satya_char_sheet_open_assets_vault() {
    let should_refresh = with_state_mut(|st| {
        if st.character_sheet.is_session_bound() {
            st.character_sheet.vault_panel_open = true;
            true
        } else {
            false
        }
    });
    render_character_sheet();
    if should_refresh {
        crate::wasm_client::character_sheet_vault::refresh_character_vault(false);
    }
}

/// Toggles the inline firearm modification drawer for `ranged_id` in Section 4B.
#[wasm_bindgen]
pub fn satya_char_sheet_toggle_firearm_mods(ranged_id: String) {
    with_state_mut(|st| {
        st.character_sheet.toggle_firearm_mods_panel(&ranged_id);
    });
    render_character_sheet();
}

/// Updates muzzle device, loaded bullet construction, or rail accessory for an equipped firearm.
#[wasm_bindgen]
pub fn satya_char_sheet_update_firearm_mod(ranged_id: String, action: String, value: String) {
    with_state_mut(|st| {
        st.character_sheet
            .apply_firearm_mod_mutation(&ranged_id, &action, &value);
    });
    render_character_sheet();
    crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
    crate::wasm_client::character_sheet_vault::schedule_session_character_autosave();
}

/// Updates the structured ammunition builder fields (`"caliber"`, `"container"`, `"bullet"`, `"qty"`).
#[wasm_bindgen]
pub fn satya_char_sheet_update_ammo_picker(field: String, value: String) {
    with_state_mut(|st| {
        st.character_sheet.update_ammo_picker(&field, &value);
    });
    render_character_sheet();
}

/// Adds the currently selected structured ammunition packs to carried equipment.
#[wasm_bindgen]
pub fn satya_char_sheet_add_structured_ammo() {
    with_state_mut(|st| {
        let ammo_id = StructuredAmmoId {
            caliber: st.character_sheet.ammo_picker_caliber,
            container: st.character_sheet.ammo_picker_container,
            bullet: st.character_sheet.ammo_picker_bullet,
        };
        let qty = st.character_sheet.ammo_picker_qty;
        st.character_sheet.add_structured_ammo_pack(ammo_id, qty);
    });
    render_character_sheet();
    crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
    crate::wasm_client::character_sheet_vault::schedule_session_character_autosave();
}

/// Quick-adds 1 matching magazine / speedloader / shell card for an equipped firearm.
#[wasm_bindgen]
pub fn satya_char_sheet_quick_add_firearm_ammo(ranged_id: String) {
    with_state_mut(|st| {
        st.character_sheet.quick_add_ammo_for_firearm(&ranged_id);
    });
    render_character_sheet();
    crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
    crate::wasm_client::character_sheet_vault::schedule_session_character_autosave();
}
