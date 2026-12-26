//! Pure-Rust Notebook SSR stage and Rules Book HTML formatters (`satya-ui-core`).

use crate::html::escape_html;

/// Default HTML markup for the `3D Model` notebook tab stage (`Valkyrie Exo-Rig` in `Wireframe + PBR` mode).
pub fn default_3d_model_stage_html() -> String {
    format_3d_model_stage_html("valkyrie_rig", "wireframe_pbr").0
}

/// Formats `(stage_html, telemetry_pill_text)` for a selected 3D asset preset and shader mode in the `3D Model` notebook tab.
pub fn format_3d_model_stage_html(preset: &str, render_mode: &str) -> (String, String) {
    let trimmed = preset.trim();
    let (title, scale, hit_zones) = if trimmed == "custom_glb" {
        (
            "Custom glTF 2.0 (.glb) Asset",
            "1.0m Metric Scale",
            "Imported glTF 2.0 Submeshes & Anatomical Height-Band Hit Zones",
        )
    } else {
        satya_3d_assets::glb_model::preset_model_metadata(trimmed)
    };
    let tris = match trimmed {
        "recon_mk4" => "11.8k tris",
        "secops_sentry" => "18.4k tris",
        "operative_light" => "9.6k tris",
        "sector4_airlock" => "26.0k tris",
        "custom_glb" => "User Mesh",
        _ => "14.2k tris",
    };

    let stroke_color = match render_mode {
        "hit_zones" => "#f43f5e",
        "thermal" => "#f59e0b",
        "cel" => "#34d399",
        "cel_graphic_novel" => "#fbbf24",
        _ => "#38bdf8",
    };
    let mode_badge = match render_mode {
        "pbr" => "PBR-SHADED",
        "cel" => "CEL-SHADED",
        "cel_graphic_novel" => "GRAPHIC-NOVEL",
        "hit_zones" => "HIT-ZONES",
        "thermal" => "THERMAL-IR",
        _ => "WIREFRAME+PBR",
    };

    let pill = format!("Mesh: {title} · {tris}");
    let safe_title = escape_html(title);
    let safe_scale = escape_html(scale);
    let safe_zones = escape_html(hit_zones);
    let html = format!(
        r##"<div class="model-stage-inner">
            <svg viewBox="0 0 360 210" class="model-wireframe-svg" role="img" aria-label="{safe_title}">
                <defs>
                    <radialGradient id="modelGlow" cx="50%" cy="50%" r="50%">
                        <stop offset="0%" stop-color="{stroke_color}" stop-opacity="0.22"/>
                        <stop offset="100%" stop-color="#090d16" stop-opacity="0.0"/>
                    </radialGradient>
                </defs>
                <rect width="360" height="210" fill="#090d16"/>
                <circle cx="180" cy="105" r="85" fill="url(#modelGlow)"/>
                <ellipse cx="180" cy="175" rx="95" ry="18" fill="none" stroke="#2a354b" stroke-width="1.5" stroke-dasharray="4 4"/>
                <polygon points="180,24 222,62 208,136 180,166 152,136 138,62" fill="none" stroke="{stroke_color}" stroke-width="1.8"/>
                <line x1="180" y1="24" x2="180" y2="166" stroke="{stroke_color}" stroke-width="1.2" stroke-dasharray="3 3"/>
                <line x1="138" y1="62" x2="222" y2="62" stroke="{stroke_color}" stroke-width="1.2"/>
                <line x1="152" y1="136" x2="208" y2="136" stroke="{stroke_color}" stroke-width="1.2"/>
                <circle cx="180" cy="46" r="10" fill="none" stroke="#34d399" stroke-width="1.5"/>
                <text x="14" y="22" fill="#94a3b8" font-family="monospace" font-size="11">{mode_badge} // {tris}</text>
                <text x="14" y="196" fill="#e2e8f0" font-family="monospace" font-size="11">{safe_title} ({safe_scale})</text>
            </svg>
            <div class="model-hit-zones">
                <span class="roster-title">Hit Locations &amp; Subsystem Mesh:</span>
                <span class="mono">{safe_zones}</span>
            </div>
        </div>"##,
    );
    (html, pill)
}

/// Returns the default rendered HTML for the `Rules Book` notebook tab (`tasks` chapter).
pub fn default_rules_book_chapter_html() -> String {
    format_rules_chapter_html("tasks").0
}

/// Formats `(rendered_html, pill_text)` for a canonical Satya TTRPG Rules Book chapter.
pub fn format_rules_chapter_html(chapter_id: &str) -> (String, String) {
    let doc = satya_rules_book::get_rules_chapter(chapter_id)
        .or_else(|| satya_rules_book::get_rules_chapter("tasks"));
    let Some(doc) = doc else {
        return (
            r#"<div class="rules-book-empty">Rules chapter not found.</div>"#.to_string(),
            "Chapter Not Found".to_string(),
        );
    };
    let pill = format!(
        "{} · {} ({} sections)",
        doc.summary.part,
        doc.summary.relative_path,
        doc.summary.headings.len()
    );
    (doc.rendered_html, pill)
}
