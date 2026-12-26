//! DOM role `<select>` synchronization backed by [`satya_ui_core::options`].

pub use satya_ui_core::options::*;

use crate::wasm_client::dom::{format_select_options_html, get_element};
use wasm_bindgen::JsCast;
use web_sys::HtmlSelectElement;

pub(crate) fn sync_role_options_for_mode(mode_raw: &str, default_role: Option<&str>) {
    let opts = role_options_for_mode(mode_raw);
    if let Some(role_sel) =
        get_element("session-role-select").and_then(|el| el.dyn_into::<HtmlSelectElement>().ok())
    {
        let prev = role_sel.value();
        let selected = if let Some(def) = default_role
            && opts.iter().any(|(val, _)| *val == def)
        {
            def
        } else if opts.iter().any(|(val, _)| *val == prev) {
            &prev
        } else {
            opts[0].0
        };
        role_sel.set_inner_html(&format_select_options_html(opts, selected));
        role_sel.set_value(selected);
    }
}
