//! One-Shot Leptos Server-Side Rendered (SSR) HTML Shell, Views, and Stylesheets for Satya.
//!
//! Renders the initial HTML document (`SatyaApp`), mounts CSS themes/layouts inline, and emits
//! the minimal [`WASM_BOOTSTRAP_LOADER`] that boots the `satya-web` WebAssembly client (`/pkg/satya_web.js`).

pub mod views_gate;
pub mod views_header;
pub mod views_notebook;
pub mod views_notebook_docs;
pub mod views_notebook_gm;
pub mod views_notebook_map;
pub mod views_workspace;

#[cfg(test)]
mod tests_contracts;
#[cfg(test)]
mod tests_ssr;

pub use views_gate::*;
pub use views_notebook::*;
pub use views_workspace::*;

use leptos::prelude::*;

/// Minimal ES module loader that restores saved appearance attributes from `localStorage`,
/// provides instant pre-hydration `window.satya*Appearance*` bindings, and boots `/pkg/satya_web.js`.
pub const WASM_BOOTSTRAP_LOADER: &str = r#"
const SATYA_APPEARANCE_SPEC = [
    ["theme", "data-theme", "menu-theme-select", "obsidian"],
    ["style", "data-style", "menu-style-select", "default"],
    ["density", "data-density", "menu-density-select", "default"],
    ["corners", "data-corners", "menu-corners-select", "default"],
    ["font", "data-font", "menu-font-select", "sans"],
    ["font_size", "data-font-size", "menu-font-size-select", "default"],
];
function satyaSyncAppearance(save) {
    const r = document.documentElement;
    for (const [k, attr, selId, defVal] of SATYA_APPEARANCE_SPEC) {
        const el = document.getElementById(selId);
        let val = save && el ? el.value : null;
        if (!val) {
            try { val = localStorage.getItem("satya.appearance." + k); } catch (_) {}
        }
        val = val || defVal;
        r.setAttribute(attr, val);
        if (el) el.value = val;
        if (save) {
            try { localStorage.setItem("satya.appearance." + k, val); } catch (_) {}
        }
    }
    const activeTheme = r.getAttribute("data-theme") || "obsidian";
    for (const btn of document.querySelectorAll(".theme-swatch-btn")) {
        const isAct = btn.id === "btn-theme-swatch-" + activeTheme;
        btn.classList.toggle("active", isAct);
        btn.setAttribute("aria-pressed", isAct ? "true" : "false");
    }
    const tabCb = document.getElementById("menu-tab-icons-toggle");
    let showTabIcons = save && tabCb ? (tabCb.checked ? "true" : "false") : null;
    if (!showTabIcons) {
        try { showTabIcons = localStorage.getItem("satya.appearance.tab_icons"); } catch (_) {}
    }
    showTabIcons = showTabIcons === "false" ? "false" : "true";
    r.setAttribute("data-tab-icons", showTabIcons);
    if (tabCb) tabCb.checked = showTabIcons !== "false";
    if (save) {
        try { localStorage.setItem("satya.appearance.tab_icons", showTabIcons); } catch (_) {}
    }
    const advCb = document.getElementById("menu-advanced-roller-controls");
    let advRoller = save && advCb ? (advCb.checked ? "true" : "false") : null;
    if (!advRoller) {
        try { advRoller = localStorage.getItem("satya.settings.advanced_roller"); } catch (_) {}
    }
    advRoller = advRoller === "true" ? "true" : "false";
    r.setAttribute("data-advanced-roller", advRoller);
    if (advCb) advCb.checked = advRoller === "true";
}
window.satyaToggleAppearanceSettings = () => {
    const p = document.getElementById("menu-appearance-settings-panel");
    if (p) p.style.display = p.style.display === "none" ? "flex" : "none";
};
window.satyaCloseRecoveryPanel = () => {
    const p = document.getElementById("auth-recovery-panel");
    if (p) p.style.display = "none";
    for (const id of ["recovery-token", "recovery-new-password", "recovery-confirm-password"]) {
        const el = document.getElementById(id);
        if (el) el.value = "";
    }
    const fb = document.getElementById("auth-recovery-feedback");
    if (fb) fb.textContent = "";
};
window.satyaToggleRecoveryPanel = () => {
    const p = document.getElementById("auth-recovery-panel");
    if (!p) return;
    const isHidden = p.style.display === "none" || p.style.display === "";
    if (isHidden) {
        p.style.display = "flex";
        const ident = document.getElementById("recovery-identifier");
        if (ident && !ident.value.trim()) {
            const em = document.getElementById("auth-email");
            const un = document.getElementById("auth-username");
            const prefill = (em && em.value.trim()) || (un && un.value.trim()) || "";
            if (prefill) ident.value = prefill;
        }
        const fb = document.getElementById("auth-recovery-feedback");
        if (fb) fb.textContent = "";
    } else {
        window.satyaCloseRecoveryPanel();
    }
};
window.satyaToggleTabIcons = () => satyaSyncAppearance(true);
window.satyaApplyAppearanceSettings = () => satyaSyncAppearance(true);
window.satyaSelectThemePreset = (t) => {
    const el = document.getElementById("menu-theme-select");
    if (el) el.value = t;
    satyaSyncAppearance(true);
};
window.satyaResetAppearanceSettings = () => {
    for (const [, , selId, defVal] of SATYA_APPEARANCE_SPEC) {
        const el = document.getElementById(selId);
        if (el) el.value = defVal;
    }
    const tabCb = document.getElementById("menu-tab-icons-toggle");
    if (tabCb) tabCb.checked = true;
    satyaSyncAppearance(true);
};
satyaSyncAppearance(false);
const SATYA_PKG_VER = "__SATYA_PKG_VER__";
const satyaPkgQuery = SATYA_PKG_VER && !SATYA_PKG_VER.startsWith("__") ? "?v=" + SATYA_PKG_VER : "";
import("/pkg/satya_web.js" + satyaPkgQuery)
    .then((mod) => mod.default({ module_or_path: "/pkg/satya_web_bg.wasm" + satyaPkgQuery }))
    .then(() => satyaSyncAppearance(false))
    .catch((err) => console.warn("Satya Wasm module init:", err));
"#;

/// Renders a homogeneous SSR `<option>` list from `(value, label, selected)` triples.
pub(crate) fn render_option_list<I>(items: I) -> impl IntoView
where
    I: IntoIterator<Item = (&'static str, &'static str, bool)>,
{
    items
        .into_iter()
        .map(|(val, label, sel)| view! { <option value=val selected=sel>{label}</option> })
        .collect_view()
}

/// Renders the full-stack Leptos application shell for Satya WebRTC, Chat & Avro Telemetry.
pub fn render_satya_app_html() -> String {
    SatyaApp().to_html()
}

/// Root Leptos component rendering the Satya WebRTC, Chat, TTRPG Mechanics, and Avro Inspector UI.
#[component]
pub fn SatyaApp() -> impl IntoView {
    let app_styles = concat!(
        include_str!("styles_themes.css"),
        "\n",
        include_str!("styles.css"),
        "\n",
        include_str!("styles_stages.css"),
        "\n",
        include_str!("styles_notebook.css")
    );

    view! {
        <!DOCTYPE html>
        <html
            lang="en"
            data-theme="obsidian"
            data-style="default"
            data-density="default"
            data-corners="default"
            data-font="sans"
            data-font-size="default"
            data-tab-icons="true"
        >
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <title>"SATYA // WebRTC, TTRPG & Meeting Event Streaming Platform"</title>
                <link rel="icon" type="image/svg+xml" href="/assets/icons/satya-lotus.svg"/>
                <link rel="preconnect" href="https://fonts.googleapis.com"/>
                <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin="anonymous"/>
                <link
                    rel="stylesheet"
                    href="https://fonts.googleapis.com/css2?family=Antonio:wght@400;600;700&family=Black+Ops+One&family=Chakra+Petch:wght@400;600;700&family=Courier+Prime:wght@400;700&family=Limelight&family=Share+Tech+Mono&display=swap"
                />
                <style inner_html=app_styles></style>
            </head>
            <body>
                <div class="app-shell">
                    <HeaderBar/>
                    <main class="workspace-grid">
                        <AuthAndSessionGate/>
                        <ActiveSessionWorkspace/>
                    </main>
                    <TutorialWizardModal/>
                </div>
                <script type="module" inner_html=WASM_BOOTSTRAP_LOADER></script>
            </body>
        </html>
    }
}
