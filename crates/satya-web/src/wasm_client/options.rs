//! Pure Rust enum parsers, dropdown `<select>` option tables, and AI GM provider model defaults.

use crate::wasm_client::dom::{format_select_options_html, get_element};
use satya_schema::{ChannelContext, CombatStance, MessageVisibility, SessionMode, SessionRole};
use wasm_bindgen::JsCast;
use web_sys::HtmlSelectElement;

/// Parses a `<select>` option string (`"TTRPG"`, `"TTRPG_GM"`, `"TTRPG_GM_AI"`, `"TTRPG_AI_GM"`, or `"MEETING"`) into a [`SessionMode`].
pub fn parse_session_mode(raw: &str) -> SessionMode {
    let trimmed = raw.trim();
    if trimmed.to_ascii_uppercase().starts_with("TTRPG_") {
        return SessionMode::Ttrpg;
    }
    SessionMode::from_code_str(trimmed).unwrap_or(SessionMode::Ttrpg)
}

/// Returns `true` when the selected business mode option enables the AI GM
/// (`"TTRPG_GM_AI"`, `"TTRPG_AI_GM"`, or `"TTRPG_SOLO_AI_GM"`).
pub fn is_ai_gm_mode(raw: &str) -> bool {
    matches!(raw, "TTRPG_GM_AI" | "TTRPG_AI_GM" | "TTRPG_SOLO_AI_GM")
}

/// Parses a `<select>` option string into a [`SessionRole`].
pub fn parse_session_role(raw: &str) -> SessionRole {
    SessionRole::from_code_str(raw).unwrap_or(SessionRole::Player)
}

/// Parses a `<select>` option string into a [`MessageVisibility`].
pub fn parse_visibility(raw: &str) -> MessageVisibility {
    MessageVisibility::from_code_str(raw).unwrap_or(MessageVisibility::Public)
}

/// Parses a `<select>` option string into a [`ChannelContext`].
pub fn parse_channel_context(raw: &str) -> ChannelContext {
    ChannelContext::from_code_str(raw).unwrap_or(ChannelContext::InCharacter)
}

/// Parses a `<select>` option string into an optional Satya TTRPG [`CombatStance`].
///
/// Accepts both the 5 canonical [`CombatStance`] stance codes (`"MANEUVER"`, `"POWER"`,
/// `"STABILITY"`, `"RANGED_AIMED"`, `"RANGED_SNAP"`) and any of the 30 canonical
/// [`satya_engine::CombatTechniqueId`] technique codes (`"grab"`, `"punch"`, `"parry"`,
/// `"feint"`, `"thrust"`, `"swing"`, `"snap_shot"`, `"deliberate_aimed_shot"`, etc.).
pub fn parse_combat_stance(raw: &str) -> Option<CombatStance> {
    if let Some(stance) = CombatStance::from_code_str(raw) {
        return Some(stance);
    }
    let tech_id = satya_engine::CombatTechniqueId::from_code_str(raw)?;
    let spec = satya_engine::get_combat_technique_spec(tech_id);
    match spec.category {
        satya_engine::CombatMoveCategory::Strike => Some(CombatStance::Power),
        satya_engine::CombatMoveCategory::Intercept => Some(CombatStance::Stability),
        satya_engine::CombatMoveCategory::Control
        | satya_engine::CombatMoveCategory::Maneuver
        | satya_engine::CombatMoveCategory::RangedManeuver => Some(CombatStance::Maneuver),
        satya_engine::CombatMoveCategory::RangedShot => match tech_id {
            satya_engine::CombatTechniqueId::SnapShot
            | satya_engine::CombatTechniqueId::SuppressiveFullAuto => {
                Some(CombatStance::RangedSnap)
            }
            _ => Some(CombatStance::RangedAimed),
        },
    }
}

/// Supported AI Game Master / autonomous player model providers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AiProvider {
    GoogleGenAi,
    OpenAi,
    Anthropic,
    #[default]
    Ollama,
}

impl AiProvider {
    /// Parses a provider slug (`"google_genai"`, `"openai"`, `"anthropic"`, `"ollama"`).
    #[must_use]
    pub fn from_slug(provider: &str) -> Self {
        match provider.trim().to_ascii_lowercase().as_str() {
            "google_genai" | "google" | "gemini" => Self::GoogleGenAi,
            "openai" => Self::OpenAi,
            "anthropic" | "claude" => Self::Anthropic,
            _ => Self::Ollama,
        }
    }

    /// Canonical wire slug for this provider.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::GoogleGenAi => "google_genai",
            Self::OpenAi => "openai",
            Self::Anthropic => "anthropic",
            Self::Ollama => "ollama",
        }
    }

    /// Default recommended model identifier for this provider.
    #[must_use]
    pub const fn default_model(self) -> &'static str {
        match self {
            Self::GoogleGenAi => "gemini-4-hydrogen",
            Self::OpenAi => "gpt-4o",
            Self::Anthropic => "claude-3-7-sonnet-latest",
            Self::Ollama => "gemma4:12b",
        }
    }
}

/// Returns the default recommended model identifier for the given AI GM provider (`ollama`, `google_genai`, `openai`, `anthropic`).
pub fn default_model_for_provider(provider: &str) -> &'static str {
    AiProvider::from_slug(provider).default_model()
}

/// Static slice of `(value, label)` pairs used to populate `<select>` dropdown elements.
pub type SelectOptionSlice = &'static [(&'static str, &'static str)];

/// Canonical color theme options (`(theme_id, label)`) rendered in `Settings -> Appearance`.
pub const APPEARANCE_THEME_OPTIONS: SelectOptionSlice = &[
    ("obsidian", "Obsidian Default (Dark Slate & Cyan)"),
    ("amber-hud", "Amber Terminal / Tactical HUD"),
    ("parchment", "Solarized / Parchment Light"),
    ("cyberpunk", "Cyberpunk Neon / Midnight Synth"),
    ("ranger", "Forest / Ranger Green"),
    ("dusk-orange", "Dusk Orange (Autumn & Purple)"),
    ("nebula", "Cosmic Nebula (Purple, Orange & Bronze)"),
    ("navy-gold", "US Navy (Deep Navy & Gold)"),
    ("marine-corps", "US Marine Corps (Forest Green & Maroon)"),
    ("lcars", "Star Trek: TNG (LCARS Okudagram)"),
    ("mil-spec", "MIL-SPEC C4ISR (Olive Drab, Stencil & NVG)"),
    ("pulp-1930s", "1930s Pulp Noir (Art Deco, Sepia & Crimson)"),
    (
        "wehrmacht",
        "WW2 Wehrmacht (Feldgrau, Panzer Grey & Crimson)",
    ),
];

/// Canonical panel frame / structural layout style options (`(style_id, label)`).
pub const APPEARANCE_STYLE_OPTIONS: SelectOptionSlice = &[
    ("default", "Theme Default Frame"),
    ("mil-spec", "MIL-SPEC C4ISR (Stencil, Grid & Bezel)"),
    ("lcars", "Starfleet LCARS (Sweep Elbows & Pills)"),
    ("pulp", "1930s Pulp Dossier (Art Deco Double-Rule)"),
    ("wehrmacht", "Command Bunker (Stark Trim & Top-Bar)"),
];

/// Canonical UI density / spacing presets (`(density_id, label)`).
pub const APPEARANCE_DENSITY_OPTIONS: SelectOptionSlice = &[
    ("default", "Default Spacing"),
    ("compact", "Compact (Tighter Padding & Gaps)"),
    ("spacious", "Spacious (Generous Padding & Gaps)"),
];

/// Canonical corner radius style options (`(corners_id, label)`).
pub const APPEARANCE_CORNERS_OPTIONS: SelectOptionSlice = &[
    ("default", "Default Rounded (8–10px)"),
    ("sharp", "Sharp / Tactical (2px)"),
    ("rounded", "Soft / Pill-Edged (16px)"),
];

/// Canonical UI font family options (`(font_id, label)`).
pub const APPEARANCE_FONT_OPTIONS: SelectOptionSlice = &[
    ("sans", "Clean Sans-Serif (Inter / System)"),
    ("mono", "Tactical Monospace (Consolas / Fira)"),
    ("serif", "Editorial Serif (Georgia / Garamond)"),
    ("lcars", "Starfleet Condensed (Antonio / LCARS)"),
    ("military", "Military Field HUD (Chakra Petch / Stencil)"),
    ("stencil", "Ordnance Stencil (Black Ops One)"),
    ("pulp", "1930s Pulp Typewriter (Courier Prime / Art Deco)"),
];

/// Canonical UI font size / scale options (`(font_size_id, label)`).
pub const APPEARANCE_FONT_SIZE_OPTIONS: SelectOptionSlice = &[
    ("default", "Default (100% · 16px)"),
    ("sm", "Small (90% · 14.4px)"),
    ("lg", "Large (110% · 17.6px)"),
    ("xl", "Extra Large (120% · 19.2px)"),
];

/// Declarative descriptor for a single persisted UI appearance dimension (`theme`, `style`, `density`, `corners`, `font`, `font_size`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct AppearanceFieldSpec {
    pub storage_key: &'static str,
    pub data_attr: &'static str,
    pub select_id: &'static str,
    pub default_value: &'static str,
    pub options: SelectOptionSlice,
}

/// Canonical table of the 6 persisted UI appearance dimensions rendered in the Hamburger Menu.
pub(crate) const APPEARANCE_FIELD_SPECS: &[AppearanceFieldSpec] = &[
    AppearanceFieldSpec {
        storage_key: "satya.appearance.theme",
        data_attr: "data-theme",
        select_id: "menu-theme-select",
        default_value: "obsidian",
        options: APPEARANCE_THEME_OPTIONS,
    },
    AppearanceFieldSpec {
        storage_key: "satya.appearance.style",
        data_attr: "data-style",
        select_id: "menu-style-select",
        default_value: "default",
        options: APPEARANCE_STYLE_OPTIONS,
    },
    AppearanceFieldSpec {
        storage_key: "satya.appearance.density",
        data_attr: "data-density",
        select_id: "menu-density-select",
        default_value: "default",
        options: APPEARANCE_DENSITY_OPTIONS,
    },
    AppearanceFieldSpec {
        storage_key: "satya.appearance.corners",
        data_attr: "data-corners",
        select_id: "menu-corners-select",
        default_value: "default",
        options: APPEARANCE_CORNERS_OPTIONS,
    },
    AppearanceFieldSpec {
        storage_key: "satya.appearance.font",
        data_attr: "data-font",
        select_id: "menu-font-select",
        default_value: "sans",
        options: APPEARANCE_FONT_OPTIONS,
    },
    AppearanceFieldSpec {
        storage_key: "satya.appearance.font_size",
        data_attr: "data-font-size",
        select_id: "menu-font-size-select",
        default_value: "default",
        options: APPEARANCE_FONT_SIZE_OPTIONS,
    },
];

/// Validates `raw` against `spec.options`, returning the matching canonical key or `spec.default_value`.
pub(crate) fn normalize_appearance_value(spec: &AppearanceFieldSpec, raw: &str) -> &'static str {
    let trimmed = raw.trim();
    spec.options
        .iter()
        .find_map(|(k, _)| (*k == trimmed).then_some(*k))
        .unwrap_or(spec.default_value)
}

/// Normalizes a theme identifier to one of [`APPEARANCE_THEME_OPTIONS`] (defaulting to `"obsidian"`).
pub fn normalize_theme_id(raw: &str) -> &'static str {
    normalize_appearance_value(&APPEARANCE_FIELD_SPECS[0], raw)
}

/// Normalizes a structural panel style identifier to one of [`APPEARANCE_STYLE_OPTIONS`] (defaulting to `"default"`).
pub fn normalize_style_id(raw: &str) -> &'static str {
    normalize_appearance_value(&APPEARANCE_FIELD_SPECS[1], raw)
}

/// Normalizes a UI density identifier to one of [`APPEARANCE_DENSITY_OPTIONS`] (defaulting to `"default"`).
pub fn normalize_density_id(raw: &str) -> &'static str {
    normalize_appearance_value(&APPEARANCE_FIELD_SPECS[2], raw)
}

/// Normalizes a corner radius identifier to one of [`APPEARANCE_CORNERS_OPTIONS`] (defaulting to `"default"`).
pub fn normalize_corners_id(raw: &str) -> &'static str {
    normalize_appearance_value(&APPEARANCE_FIELD_SPECS[3], raw)
}

/// Normalizes a font family identifier to one of [`APPEARANCE_FONT_OPTIONS`] (defaulting to `"sans"`).
pub fn normalize_font_id(raw: &str) -> &'static str {
    normalize_appearance_value(&APPEARANCE_FIELD_SPECS[4], raw)
}

/// Normalizes a font size identifier to one of [`APPEARANCE_FONT_SIZE_OPTIONS`] (defaulting to `"default"`).
pub fn normalize_font_size_id(raw: &str) -> &'static str {
    normalize_appearance_value(&APPEARANCE_FIELD_SPECS[5], raw)
}

/// Returns the valid `(value, label)` option pairs for `#session-role-select`
/// scoped to a given business mode option string (`"TTRPG"`, `"TTRPG_GM_AI"`, `"TTRPG_AI_GM"`, `"TTRPG_SOLO_AI_GM"`, or `"MEETING"`).
pub fn role_options_for_mode(mode_raw: &str) -> SelectOptionSlice {
    match mode_raw {
        "MEETING" => &[
            ("HOST", "Meeting Host"),
            ("PARTICIPANT", "Meeting Participant"),
            ("OBSERVER", "Observer"),
        ],
        "TTRPG_AI_GM" => &[("PLAYER", "Player"), ("OBSERVER", "Observer")],
        "TTRPG_SOLO_AI_GM" => &[("SOLO_GM", "Solo Player (Co-GM)"), ("OBSERVER", "Observer")],
        _ => &[
            ("GM", "Game Master (GM)"),
            ("PLAYER", "Player"),
            ("OBSERVER", "Observer"),
        ],
    }
}

/// Returns the human-readable badge string for a [`SessionRole`].
#[must_use]
pub const fn session_role_badge(role: SessionRole) -> &'static str {
    match role {
        SessionRole::Gm => "GM",
        SessionRole::AiGm => "AI GM",
        SessionRole::SoloGm => "Solo Co-GM",
        SessionRole::Player => "Player",
        SessionRole::Host => "Host",
        SessionRole::Participant => "Participant",
        SessionRole::Observer => "Observer",
    }
}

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
