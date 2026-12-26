//! Step 4 Lifepath extensions: *Awakened* Faction Quick-Start Templates,
//! Youth & Off-Duty Personal Hobbies (`-15%` club SP discount), and `2d20` Formative
//! Life Events with moral/coping Choice Branches.

use crate::wasm_client::dom::set_feedback;
use crate::wasm_client::state::with_state_mut;
use crate::wasm_client::wizard::render_character_wizard;
use wasm_bindgen::prelude::*;

pub use satya_ui_core::character_state::{
    apply_faction_template_to_wizard, format_faction_quickstart_fieldset_html,
    format_term_hobby_and_event_controls_html, format_youth_hobby_and_event_cards_html,
};

/// Applies an *Awakened* Faction Quick-Start Archetype (`"NONE"` or [`FactionArchetypeId`] code)
/// to Step 2 Psyche traits and Step 4 Lifepath/Careers/Hobbies in the Character Creation Wizard.
#[wasm_bindgen]
pub fn satya_wizard_apply_faction_template(arch_code: String) {
    let applied_label = with_state_mut(|st| {
        apply_faction_template_to_wizard(&mut st.wizard, &arch_code).map(|spec| {
            format!(
                "Applied Faction Archetype '{} ({})' — updated 9 Psyche traits, Lifepath, Hobbies & Career Tracks.",
                spec.id.label(),
                spec.faction.label(),
            )
        })
    });
    render_character_wizard();
    if let Some(msg) = applied_label {
        set_feedback("wizard-feedback", &msg, false);
    } else {
        set_feedback(
            "wizard-feedback",
            "Cleared Faction Archetype quick-start overlay (kept manual lifepath selections).",
            false,
        );
    }
}
