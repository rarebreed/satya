//! 4-Category Equipment Builder (`#notebook-pane-equipment`) state, presets, JSON export,
//! Character Sheet integration, and `#[wasm_bindgen]` handlers.
//!
//! Companion view formatter re-exported flatly here:
//! - [`crate::wasm_client::equipment_builder_views`]

use wasm_bindgen::prelude::*;

use crate::wasm_client::character_sheet::render_character_sheet;
use crate::wasm_client::dom::{prompt_save_bytes, set_html, set_text};
pub use crate::wasm_client::equipment_builder_views::*;
use crate::wasm_client::state::{with_state, with_state_mut};

pub use satya_ui_core::character_state::{
    EQUIPMENT_PRESETS, EquipmentBuilderCategory, EquipmentBuilderState, EquipmentSummaryTelemetry,
    EquipmentWeaponMode, FabricationSettings, FirearmBuilderDraft,
};

/// Re-renders `#equip-builder-stage-container` and `#equip-builder-status-pill` from state.
pub fn render_equipment_builder() {
    let (html, pill_text) = with_state(|st| {
        let sum = st.equipment_builder.evaluate_active_summary();
        let pill = format!(
            "{} · {:.2} kg · ${} · {}",
            sum.sheet_category, sum.mass_kg, sum.cost_usd, sum.access_label
        );
        (format_equipment_builder_html(&st.equipment_builder), pill)
    });
    set_html("equip-builder-stage-container", &html);
    set_text("equip-builder-status-pill", &pill_text);
}

#[wasm_bindgen]
pub fn satya_equip_select_category(category_slug: String) {
    with_state_mut(|st| {
        st.equipment_builder.active_category = EquipmentBuilderCategory::from_slug(&category_slug);
    });
    set_text("equip-builder-feedback", "");
    render_equipment_builder();
}

#[wasm_bindgen]
pub fn satya_equip_load_preset(preset_id: String) {
    with_state_mut(|st| {
        st.equipment_builder.apply_preset(&preset_id);
    });
    set_text(
        "equip-builder-feedback",
        &format!("Loaded preset '{preset_id}'."),
    );
    render_equipment_builder();
}

#[wasm_bindgen]
pub fn satya_equip_update_field(field: String, value: String) {
    with_state_mut(|st| {
        st.equipment_builder.update_field(&field, &value);
    });
    render_equipment_builder();
}

#[wasm_bindgen]
pub fn satya_equip_toggle_option(group: String, code: String) {
    with_state_mut(|st| {
        st.equipment_builder.toggle_option(&group, &code);
    });
    render_equipment_builder();
}

#[wasm_bindgen]
pub fn satya_equip_add_to_character_sheet() {
    let added_name = with_state_mut(|st| {
        let equip = st.equipment_builder.clone();
        equip.add_current_to_character_sheet(&mut st.character_sheet)
    });
    render_character_sheet();
    set_text(
        "equip-builder-feedback",
        &format!("Added '{added_name}' to active Character Sheet carried equipment."),
    );
}

#[wasm_bindgen]
pub fn satya_equip_export_json() {
    let (filename, json) = with_state(|st| st.equipment_builder.export_active_json());
    wasm_bindgen_futures::spawn_local(async move {
        let ok = prompt_save_bytes(&filename, json.as_bytes()).await;
        set_text(
            "equip-builder-feedback",
            if ok {
                "Exported equipment blueprint JSON."
            } else {
                "Unable to download blueprint JSON in this environment."
            },
        );
    });
}
