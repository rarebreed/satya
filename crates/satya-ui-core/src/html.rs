//! Pure-Rust HTML/SVG escaping, `<option>` & vault button formatting, Base64 encoding, and tooltip clamping (`satya-ui-core`).

/// Escapes `&`, `<`, `>`, `"`, and `'` characters in `raw` for safe HTML text and attribute interpolation.
pub use satya_schema::escape_html;

/// Escapes `raw` for safe interpolation inside a single-quoted JS string literal embedded in a
/// double-quoted HTML attribute (e.g. `onclick="window.satyaFoo('{escaped}')"`).
pub fn escape_js_single_quoted_attr(raw: &str) -> String {
    let js_escaped = raw
        .replace('\\', "\\\\")
        .replace('\'', "\\'")
        .replace('\n', "\\n")
        .replace('\r', "");
    js_escaped
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Normalizes an arbitrary display name into a lowercase ASCII `a-z0-9-` slug.
pub fn slugify_identifier(raw: &str, fallback: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_dash = false;
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        fallback.to_string()
    } else {
        out
    }
}

pub const EYE_OPEN_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z"/><circle cx="12" cy="12" r="3"/></svg>"#;

/// SVG icon markup for the "hide password" (slashed eye) toggle state.
pub const EYE_OFF_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M17.94 17.94A10.07 10.07 0 0 1 12 20c-7 0-11-8-11-8a18.45 18.45 0 0 1 5.06-5.94M9.9 4.24A9.12 9.12 0 0 1 12 4c7 0 11 8 11 8a18.5 18.5 0 0 1-2.16 3.19m-6.72-1.07a3 3 0 1 1-4.24-4.24"/><line x1="1" y1="1" x2="23" y2="23"/></svg>"#;

/// SVG icon markup for the top-bar hamburger menu button.
pub const HAMBURGER_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="3" y1="6" x2="21" y2="6"/><line x1="3" y1="12" x2="21" y2="12"/><line x1="3" y1="18" x2="21" y2="18"/></svg>"#;

/// SVG icon markup for the `IN_CHARACTER` chat input toggle button (character speech bubble).
pub const CTX_IC_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/><path d="M8 9h8"/><path d="M8 13h5"/></svg>"#;

/// SVG icon markup for the `OUT_OF_CHARACTER` chat input toggle button (brackets / OOC talk).
pub const CTX_OOC_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="16 18 22 12 16 6"/><polyline points="8 6 2 12 8 18"/></svg>"#;

/// SVG icon markup for the `GM_NARRATION` chat input toggle button (open book / tome).
pub const CTX_GM_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2 3h6a4 4 0 0 1 4 4v14a3 3 0 0 0-3-3H2z"/><path d="M22 3h-6a4 4 0 0 0-4 4v14a3 3 0 0 1 3-3h7z"/></svg>"#;

/// Renders HTML `<option>` tags from `(value, label)` pairs, marking `selected`.
pub fn format_select_options_html(options: &[(&str, &str)], selected: &str) -> String {
    let mut out = String::with_capacity(options.len() * 48);
    for (val, label) in options {
        let sel = if *val == selected { " selected" } else { "" };
        out.push_str(&format!(
            r#"<option value="{}"{sel}>{}</option>"#,
            escape_html(val),
            escape_html(label)
        ));
    }
    out
}

/// Renders persistence-toggle and optional delete buttons for mutable GM Vault items (`GM_ONLY` docs,
/// GM memories, and session NPCs) with caller-supplied button classes and delete label.
pub fn format_vault_item_actions_html(
    toggle_cb: Option<&str>,
    delete_cb: Option<&str>,
    item_id: &str,
    is_persistent: bool,
    toggle_btn_class: &str,
    delete_btn_class: &str,
    delete_label: &str,
) -> String {
    let js_id = escape_js_single_quoted_attr(item_id);
    let mut html = String::new();
    if let Some(t_cb) = toggle_cb {
        let next_persist = !is_persistent;
        let toggle_label = if is_persistent {
            "Unmark Persistent"
        } else {
            "Mark Persistent"
        };
        html.push_str(&format!(
            r#"<button type="button" class="{toggle_btn_class}" onclick="window.{t_cb}('{js_id}', {next_persist})">{toggle_label}</button>"#
        ));
    }
    if let Some(del_cb) = delete_cb {
        html.push_str(&format!(
            r#"<button type="button" class="{delete_btn_class}" onclick="window.{del_cb}('{js_id}')">{delete_label}</button>"#
        ));
    }
    html
}

const B64_CHARS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Pure Rust standard Base64 encoder for `.satyachar` and multimodal asset payloads.
#[must_use]
pub fn encode_base64_bytes(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 {
            u32::from(chunk[1])
        } else {
            0
        };
        let b2 = if chunk.len() > 2 {
            u32::from(chunk[2])
        } else {
            0
        };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_CHARS[((triple >> 18) & 0x3F) as usize] as char);
        out.push(B64_CHARS[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            B64_CHARS[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64_CHARS[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Layout constants for clamping a floating tooltip card inside its host container rect.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TooltipClampSpec {
    pub offset_x_px: f64,
    pub offset_y_px: f64,
    pub est_width_px: f64,
    pub est_height_px: f64,
    pub margin_px: f64,
}

impl Default for TooltipClampSpec {
    fn default() -> Self {
        Self {
            offset_x_px: 16.0,
            offset_y_px: 16.0,
            est_width_px: 290.0,
            est_height_px: 148.0,
            margin_px: 8.0,
        }
    }
}

/// Computes container-relative `(left_px, top_px)` clamped so an estimated tooltip stays inside `[0..w] x [0..h]`.
#[must_use]
pub fn clamp_tooltip_within_rect(
    cursor_x_px: f64,
    cursor_y_px: f64,
    container_width_px: f64,
    container_height_px: f64,
    spec: TooltipClampSpec,
) -> (f64, f64) {
    let min_x = spec.margin_px;
    let min_y = spec.margin_px;
    let max_x = (container_width_px - spec.est_width_px).max(min_x);
    let max_y = (container_height_px - spec.est_height_px).max(min_y);
    let left = (cursor_x_px + spec.offset_x_px).clamp(min_x, max_x);
    let top = (cursor_y_px + spec.offset_y_px).clamp(min_y, max_y);
    (left, top)
}

/// Pure host-testable toggle state pairing a persistent click/hotkey pin with a momentary hold key (e.g. `Alt`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StickyHoldToggle {
    pub pinned: bool,
    pub hold_active: bool,
}

impl StickyHoldToggle {
    #[must_use]
    pub const fn is_visible(self) -> bool {
        self.pinned || self.hold_active
    }

    pub fn toggle_pinned(&mut self) -> bool {
        self.pinned = !self.pinned;
        self.pinned
    }

    pub fn set_hold(&mut self, active: bool) -> bool {
        let changed = self.hold_active != active;
        self.hold_active = active;
        changed
    }
}
