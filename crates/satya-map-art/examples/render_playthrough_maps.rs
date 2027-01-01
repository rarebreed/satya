//! Generates standalone HTML snapshots wrapping real `satya-map-art` 2D battlemaps,
//! painted `.webp` prop/token sprites, metric overlays, sightline vectors, and combat HUD cards
//! for the Guided Combat Play-Throughs in `docs/ttrpg-examples/` (Guides 05 and 06).
//!
//! Run with:
//! `SATYA_PLAYTHROUGH_OUT_DIR=... pixi run cargo run -p satya-map-art --example render_playthrough_maps`

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use satya_map_art::art::{BATTLEMAP_CELL_PX, BATTLEMAP_PAD_PX, format_battlemap_art_layer_for_map};
use satya_map_art::textures::BattlemapTextureMode;
use satya_map_art::tokens::{BattlemapInkStyle, TokenRenderInput, push_token_2d_svg};
use satya_maps::map_dressing::make_prop_at_cm;
use satya_schema::{
    EdgeSide, GmMapUpdateRequest, MapWallEdge, MaterialClass, MessageVisibility, PropKind,
    TokenPlacement, WallEdgeKind,
};

struct TokenSpec<'a> {
    entity_id: &'a str,
    label: &'a str,
    pos_m: (f32, f32),
    preset: &'a str,
    stance: &'a str,
    color: &'a str,
    facing_deg: f32,
    selected: bool,
}

struct HudActor<'a> {
    name: &'a str,
    color: &'a str,
    tick: &'a str,
    pool: &'a str,
    tcf: &'a str,
    fatigue: &'a str,
    shock_blood: &'a str,
    note: &'a str,
}

struct HudState<'a> {
    title: &'a str,
    subtitle: &'a str,
    clock_badge: &'a str,
    strip: &'a [(&'a str, &'a str, bool)],
    actors: &'a [HudActor<'a>],
}

fn wall_h(x0: i32, x1: i32, y: i32, mat: MaterialClass) -> Vec<MapWallEdge> {
    (x0..x1)
        .map(|x| MapWallEdge {
            x,
            y,
            side: EdgeSide::North,
            kind: WallEdgeKind::Wall,
            material: mat,
        })
        .collect()
}

fn wall_v(x: i32, y0: i32, y1: i32, mat: MaterialClass) -> Vec<MapWallEdge> {
    (y0..y1)
        .map(|y| MapWallEdge {
            x,
            y,
            side: EdgeSide::West,
            kind: WallEdgeKind::Wall,
            material: mat,
        })
        .collect()
}

fn door(x: i32, y: i32, side: EdgeSide, open: bool, mat: MaterialClass) -> MapWallEdge {
    MapWallEdge {
        x,
        y,
        side,
        kind: if open {
            WallEdgeKind::DoorOpen
        } else {
            WallEdgeKind::DoorClosed
        },
        material: mat,
    }
}

fn push_grid_and_axes(out: &mut String, w: i32, h: i32, dark_bg: bool) {
    let cf = BATTLEMAP_CELL_PX as f32;
    let stroke = if dark_bg { "#e2e8f0" } else { "#1e293b" };
    let text_col = if dark_bg { "#cbd5e1" } else { "#334155" };
    let _ = write!(out, r#"<g pointer-events="none">"#);
    for x in 0..=w {
        let px = x as f32 * cf;
        let op = if x % 2 == 0 { "0.22" } else { "0.10" };
        let _ = write!(
            out,
            r##"<line x1="{px}" y1="0" x2="{px}" y2="{}" stroke="{stroke}" stroke-opacity="{op}" stroke-width="1"/>"##,
            h as f32 * cf
        );
        if x > 0 && x < w && x % 2 == 0 {
            let _ = write!(
                out,
                r##"<text x="{:.1}" y="13" fill="{text_col}" fill-opacity="0.72" font-family="ui-monospace, monospace" font-size="10" text-anchor="middle">{x}m</text>"##,
                px
            );
        }
    }
    for y in 0..=h {
        let py = y as f32 * cf;
        let op = if y % 2 == 0 { "0.22" } else { "0.10" };
        let _ = write!(
            out,
            r##"<line x1="0" y1="{py}" x2="{}" y2="{py}" stroke="{stroke}" stroke-opacity="{op}" stroke-width="1"/>"##,
            w as f32 * cf
        );
        if y > 0 && y < h && y % 2 == 0 {
            let _ = write!(
                out,
                r##"<text x="6" y="{:.1}" fill="{text_col}" fill-opacity="0.72" font-family="ui-monospace, monospace" font-size="10">{y}m</text>"##,
                py - 3.0
            );
        }
    }
    out.push_str("</g>");
}

fn push_arrow(
    out: &mut String,
    from_m: (f32, f32),
    to_m: (f32, f32),
    color: &str,
    dashed: bool,
    width: f32,
    marker_id: &str,
) {
    let cf = BATTLEMAP_CELL_PX as f32;
    let dash = if dashed {
        r#" stroke-dasharray="7 5""#
    } else {
        ""
    };
    let _ = write!(
        out,
        r##"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{color}" stroke-width="{width}" stroke-linecap="round"{dash} marker-end="url(#{marker_id})"/>"##,
        from_m.0 * cf,
        from_m.1 * cf,
        to_m.0 * cf,
        to_m.1 * cf,
    );
}

fn push_callout(out: &mut String, pos_m: (f32, f32), text: &str, bg: &str, border: &str) {
    let cf = BATTLEMAP_CELL_PX as f32;
    let cx = pos_m.0 * cf;
    let cy = pos_m.1 * cf;
    let w = (text.len() as f32 * 6.5 + 14.0).max(54.0);
    let _ = write!(
        out,
        r##"<g transform="translate({cx:.1} {cy:.1})"><rect x="{:.1}" y="-11" width="{w:.1}" height="21" rx="5" fill="{bg}" fill-opacity="0.92" stroke="{border}" stroke-width="1.3"/><text x="0" y="3" fill="#f8fafc" font-family="system-ui, -apple-system, sans-serif" font-size="10.5" font-weight="600" text-anchor="middle">{text}</text></g>"##,
        -w * 0.5
    );
}

fn push_token_nameplate(out: &mut String, tok: &TokenSpec<'_>) {
    let cf = BATTLEMAP_CELL_PX as f32;
    let cx = tok.pos_m.0 * cf;
    let cy = tok.pos_m.1 * cf + 29.0;
    let w = (tok.label.len() as f32 * 6.4 + 12.0).max(46.0);
    let _ = write!(
        out,
        r##"<g transform="translate({cx:.1} {cy:.1})"><rect x="{:.1}" y="-9" width="{w:.1}" height="17" rx="4" fill="#0f172a" fill-opacity="0.88" stroke="{}" stroke-width="1.2"/><text x="0" y="3" fill="#f8fafc" font-family="system-ui, -apple-system, sans-serif" font-size="10" font-weight="700" text-anchor="middle">{}</text></g>"##,
        -w * 0.5,
        tok.color,
        tok.label
    );
}

fn render_html_page(
    map: &GmMapUpdateRequest,
    tokens: &[TokenSpec<'_>],
    extra_overlay_svg: &str,
    dark_bg: bool,
    hud: &HudState<'_>,
) -> String {
    let w = map.grid_width;
    let h = map.grid_height;
    let vw = w * BATTLEMAP_CELL_PX + 2 * BATTLEMAP_PAD_PX;
    let vh = h * BATTLEMAP_CELL_PX + 2 * BATTLEMAP_PAD_PX;
    let vb = format!("-{BATTLEMAP_PAD_PX} -{BATTLEMAP_PAD_PX} {vw} {vh}");

    let art_svg = format_battlemap_art_layer_for_map(
        map,
        BattlemapInkStyle::ModernVellum,
        BattlemapTextureMode::Painted,
    );

    let mut overlay = String::with_capacity(16 * 1024);
    overlay.push_str(
        r##"<defs>
        <marker id="arr-amber" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6.5" markerHeight="6.5" orient="auto-start-reverse"><path d="M 0 1 L 10 5 L 0 9 z" fill="#f59e0b"/></marker>
        <marker id="arr-cyan" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6.5" markerHeight="6.5" orient="auto-start-reverse"><path d="M 0 1 L 10 5 L 0 9 z" fill="#38bdf8"/></marker>
        <marker id="arr-red" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6.5" markerHeight="6.5" orient="auto-start-reverse"><path d="M 0 1 L 10 5 L 0 9 z" fill="#ef4444"/></marker>
        <marker id="arr-green" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6.5" markerHeight="6.5" orient="auto-start-reverse"><path d="M 0 1 L 10 5 L 0 9 z" fill="#22c55e"/></marker>
    </defs>"##,
    );
    push_grid_and_axes(&mut overlay, w, h, dark_bg);
    overlay.push_str(extra_overlay_svg);

    for (idx, t) in tokens.iter().enumerate() {
        let placement = TokenPlacement {
            entity_id: t.entity_id.to_string(),
            label: t.label.to_string(),
            x: t.pos_m.0.floor() as i32,
            y: t.pos_m.1.floor() as i32,
            visibility: MessageVisibility::Public,
        };
        push_token_2d_svg(
            &mut overlay,
            &TokenRenderInput {
                idx,
                tok: &placement,
                pos_m: t.pos_m,
                preset: t.preset,
                stance_pose: t.stance,
                color_hex: t.color,
                facing_deg: t.facing_deg,
                portrait_url: None,
                is_selected: t.selected,
                cell_px: BATTLEMAP_CELL_PX,
                texture_mode: BattlemapTextureMode::Painted,
            },
        );
        push_token_nameplate(&mut overlay, t);
    }

    let mut strip_html = String::new();
    for (who, tick, active) in hud.strip {
        let cls = if *active {
            "tick-pill active"
        } else {
            "tick-pill"
        };
        let _ = write!(
            strip_html,
            r#"<span class="{cls}"><strong>{who}</strong> {tick}</span>"#
        );
    }

    let mut cards_html = String::new();
    for a in hud.actors {
        let _ = write!(
            cards_html,
            r#"<div class="actor-card" style="border-top: 3px solid {};">
                <div class="actor-top"><span class="actor-name">{}</span><span class="actor-tick">{}</span></div>
                <div class="actor-row"><span>Pool: <strong>{}</strong></span><span>Triad: <strong>{}</strong></span></div>
                <div class="actor-row"><span>Exert: <strong>{}</strong></span><span>Status: <strong>{}</strong></span></div>
                <div class="actor-note">{}</div>
            </div>"#,
            a.color, a.name, a.tick, a.pool, a.tcf, a.fatigue, a.shock_blood, a.note
        );
    }

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8"/>
<style>
  * {{ box-sizing: border-box; margin: 0; padding: 0; }}
  body {{
    background: #0b1120;
    color: #e2e8f0;
    font-family: system-ui, -apple-system, Segoe UI, sans-serif;
    width: 1280px;
    padding: 12px;
  }}
  .frame {{
    background: #111827;
    border: 1px solid #334155;
    border-radius: 10px;
    overflow: hidden;
  }}
  .topbar {{
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 9px 14px;
    background: #0f172a;
    border-bottom: 1px solid #1e293b;
  }}
  .topbar h1 {{ font-size: 15px; font-weight: 700; color: #f8fafc; }}
  .topbar p {{ font-size: 12px; color: #94a3b8; margin-top: 2px; }}
  .clock-badge {{
    background: #1d4ed8;
    color: #fff;
    font-weight: 700;
    font-size: 13px;
    padding: 5px 11px;
    border-radius: 999px;
    white-space: nowrap;
  }}
  .map-wrap {{
    background: #090d16;
    display: flex;
    justify-content: center;
    padding: 6px;
  }}
  .map-wrap svg {{
    width: 100%;
    max-height: 560px;
    height: auto;
    display: block;
  }}
  .hud {{
    padding: 9px 14px 12px;
    background: #0f172a;
    border-top: 1px solid #1e293b;
  }}
  .strip {{
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
    margin-bottom: 8px;
    font-size: 11.5px;
  }}
  .strip-label {{ color: #94a3b8; font-weight: 700; margin-right: 4px; text-transform: uppercase; letter-spacing: 0.04em; }}
  .tick-pill {{
    background: #1e293b;
    border: 1px solid #334155;
    padding: 2px 8px;
    border-radius: 5px;
    color: #cbd5e1;
  }}
  .tick-pill.active {{
    background: #f59e0b;
    border-color: #fbbf24;
    color: #0f172a;
  }}
  .cards {{
    display: grid;
    grid-template-columns: repeat({}, minmax(0, 1fr));
    gap: 8px;
  }}
  .actor-card {{
    background: #1e293b;
    border: 1px solid #334155;
    border-radius: 6px;
    padding: 6px 8px;
    font-size: 10.5px;
  }}
  .actor-top {{
    display: flex;
    justify-content: space-between;
    font-weight: 700;
    color: #f8fafc;
    margin-bottom: 3px;
  }}
  .actor-tick {{ color: #fbbf24; }}
  .actor-row {{
    display: flex;
    justify-content: space-between;
    color: #cbd5e1;
    line-height: 1.35;
  }}
  .actor-note {{
    margin-top: 3px;
    color: #94a3b8;
    font-style: italic;
    line-height: 1.25;
  }}
</style>
</head>
<body>
  <div class="frame">
    <div class="topbar">
      <div>
        <h1>{}</h1>
        <p>{}</p>
      </div>
      <div class="clock-badge">{}</div>
    </div>
    <div class="map-wrap">
      <svg xmlns="http://www.w3.org/2000/svg" viewBox="{vb}">{art_svg}{overlay}</svg>
    </div>
    <div class="hud">
      <div class="strip"><span class="strip-label">Tick Strip:</span>{strip_html}</div>
      <div class="cards">{cards_html}</div>
    </div>
  </div>
</body>
</html>"#,
        hud.actors.len().max(1),
        hud.title,
        hud.subtitle,
        hud.clock_badge,
    )
}

fn build_stairwell_map() -> GmMapUpdateRequest {
    let mut walls = Vec::new();
    walls.extend(wall_h(0, 12, 0, MaterialClass::ReinforcedConcrete));
    walls.extend(wall_h(0, 12, 8, MaterialClass::ReinforcedConcrete));
    walls.extend(wall_v(0, 0, 8, MaterialClass::ReinforcedConcrete));
    walls.extend(wall_v(12, 0, 8, MaterialClass::ReinforcedConcrete));
    // Vault wall at x = 4 with open heavy steel fire door at y = 3..5
    walls.extend(wall_v(4, 0, 3, MaterialClass::ReinforcedConcrete));
    walls.push(door(4, 3, EdgeSide::West, true, MaterialClass::SheetSteel));
    walls.extend(wall_v(4, 4, 8, MaterialClass::ReinforcedConcrete));
    // Stairwell core partition at x = 9 with garage exit door at y = 6
    walls.extend(wall_v(9, 0, 6, MaterialClass::ConcreteBlock));
    walls.push(door(9, 6, EdgeSide::West, false, MaterialClass::SheetSteel));
    walls.extend(wall_v(9, 7, 8, MaterialClass::ConcreteBlock));

    let props = vec![
        make_prop_at_cm(PropKind::CryoComputeCluster, 120, 150, 0, None, 1),
        make_prop_at_cm(PropKind::CryoComputeCluster, 120, 350, 0, None, 2),
        make_prop_at_cm(PropKind::AirGappedTerminal, 280, 220, 90, None, 3),
        make_prop_at_cm(PropKind::SteelShelving, 150, 650, 0, None, 4),
        make_prop_at_cm(PropKind::FireExtinguisher, 440, 120, 0, None, 5),
        make_prop_at_cm(PropKind::Stairwell, 650, 150, 90, None, 6),
        make_prop_at_cm(PropKind::ElectricalSwitchgear, 1050, 150, 0, None, 7),
        make_prop_at_cm(PropKind::WoodCrate, 1060, 420, 15, None, 8),
    ];

    GmMapUpdateRequest {
        map_id: "guide05-stairwell".to_string(),
        title: "Guanyin Community Clinic — B1 Stairwell Landing".to_string(),
        grid_width: 12,
        grid_height: 8,
        theme_preset: Some("industrial".to_string()),
        seed: Some(42),
        wall_edges: walls,
        props,
        ambient_light_delta_ext: 1,
        ..Default::default()
    }
}

fn build_parking_deck_map() -> GmMapUpdateRequest {
    let mut walls = Vec::new();
    // Perimeter concrete parapet + west annex exit wall
    walls.extend(wall_h(0, 22, 0, MaterialClass::ReinforcedConcrete));
    walls.extend(wall_h(0, 22, 14, MaterialClass::ReinforcedConcrete));
    walls.extend(wall_v(0, 0, 14, MaterialClass::ReinforcedConcrete));
    walls.extend(wall_v(22, 0, 14, MaterialClass::ReinforcedConcrete));
    walls.extend(wall_v(3, 0, 6, MaterialClass::ConcreteBlock));
    walls.push(door(3, 6, EdgeSide::West, true, MaterialClass::SheetSteel));
    walls.extend(wall_v(3, 7, 14, MaterialClass::ConcreteBlock));

    let props = vec![
        make_prop_at_cm(PropKind::Stairwell, 150, 700, 0, None, 10),
        make_prop_at_cm(PropKind::Dumpster, 150, 200, 90, None, 11),
        // Cover pillars & concrete parking bollard/jersey barrier
        make_prop_at_cm(PropKind::StructuralPillar, 600, 450, 0, None, 12),
        make_prop_at_cm(PropKind::JerseyBarrier, 650, 950, 90, None, 13),
        make_prop_at_cm(PropKind::StructuralPillar, 1800, 550, 0, None, 14),
        make_prop_at_cm(PropKind::StructuralPillar, 1800, 1060, 0, None, 15),
        // Parked getaway sedan + SecOps patrol utility van + lights
        make_prop_at_cm(PropKind::Car, 1250, 250, 90, None, 16),
        make_prop_at_cm(PropKind::PickupTruck, 1950, 1150, 0, None, 17),
        make_prop_at_cm(PropKind::StreetLamp, 1050, 700, 0, None, 18),
        make_prop_at_cm(PropKind::SecurityCameraMast, 350, 120, 0, None, 19),
    ];

    GmMapUpdateRequest {
        map_id: "guide06-parking-deck".to_string(),
        title: "Guanyin Community Clinic — Rain-Lashed Parking Deck".to_string(),
        grid_width: 22,
        grid_height: 14,
        theme_preset: Some("urban_street".to_string()),
        seed: Some(77),
        wall_edges: walls,
        props,
        ambient_light_delta_ext: 2,
        ..Default::default()
    }
}

fn main() {
    let out_dir = std::env::var("SATYA_PLAYTHROUGH_OUT_DIR")
        .map(PathBuf::from)
        .expect("SATYA_PLAYTHROUGH_OUT_DIR must be set");
    fs::create_dir_all(&out_dir).expect("create out dir");

    let stairwell = build_stairwell_map();
    let deck = build_parking_deck_map();

    // --- Guide 05 Frame 1: Tick 6 Interrupt ---
    let mut ov1 = String::new();
    push_arrow(&mut ov1, (6.5, 3.8), (7.3, 3.8), "#38bdf8", true, 2.4, "arr-cyan");
    push_arrow(&mut ov1, (7.4, 3.8), (7.9, 3.8), "#f59e0b", false, 3.0, "arr-amber");
    push_callout(&mut ov1, (7.7, 2.7), "Jab (3t -> Tick 9) beats Haymaker (Tick 17)", "#1e293b", "#38bdf8");
    push_callout(&mut ov1, (2.1, 0.8), "B1 Cryo Vault (Cold-Storage Secured)", "#0f172a", "#475569");
    push_callout(&mut ov1, (10.5, 6.4), "Locked Garage Door", "#0f172a", "#64748b");
    let f1 = render_html_page(
        &stairwell,
        &[
            TokenSpec { entity_id: "linnea", label: "Linnea", pos_m: (4.8, 2.3), preset: "civilian_unarmed", stance: "kneeling", color: "#a855f7", facing_deg: 110.0, selected: false },
            TokenSpec { entity_id: "amara", label: "Amara", pos_m: (4.8, 5.6), preset: "civilian_rifle", stance: "kneeling", color: "#22c55e", facing_deg: 75.0, selected: false },
            TokenSpec { entity_id: "mateo", label: "Mateo", pos_m: (7.3, 3.8), preset: "civilian_unarmed", stance: "tactical_advance", color: "#38bdf8", facing_deg: 90.0, selected: true },
            TokenSpec { entity_id: "kovacs", label: "Kovacs", pos_m: (8.1, 3.8), preset: "security_handgun", stance: "standing", color: "#ef4444", facing_deg: 270.0, selected: false },
        ],
        &ov1,
        false,
        &HudState {
            title: "Guide 05 · Stairwell Brawl — Exchange 1: Interrupting a Telegraphed Haymaker",
            subtitle: "Guanyin Community Clinic B1 Concrete Landing (12m × 8m) · Narrow Stairwell Chokepoint",
            clock_badge: "Clock: Tick 6 (1.50 s)",
            strip: &[("Mateo", "Tick 6 -> 9", true), ("Linnea", "Tick 10", false), ("Amara", "Tick 12", false), ("Kovacs", "Tick 17 (Wind-Up)", false)],
            actors: &[
                HudActor { name: "Mateo Vance", color: "#38bdf8", tick: "Tick 6 -> 9", pool: "21/21", tcf: "11T / 8C / 2F (Jab)", fatigue: "15/17 (Lv 0)", shock_blood: "WS 0", note: "Steps inside Reach 2 baton; 3-Tick Jab beats Tick 17" },
                HudActor { name: "Kovacs (SecOps)", color: "#ef4444", tick: "Tick 17", pool: "17/17", tcf: "2T / 4C / 11F (Swing)", fatigue: "15/16 (Lv 0)", shock_blood: "WS 0", note: "Guard drops to 3 (-1 Swing); wide open to counter" },
                HudActor { name: "Linnea Cho", color: "#a855f7", tick: "Tick 10", pool: "13/13", tcf: "Guard Cartridge", fatigue: "2/16 (Lv 0)", shock_blood: "WS 0", note: "Holds upper landing clear of baton arc" },
                HudActor { name: "Amara Okafor", color: "#22c55e", tick: "Tick 12", pool: "21/21", tcf: "Overwatch (Hold Fire)", fatigue: "0/19 (Lv 0)", shock_blood: "WS 0", note: "Suppressorless rifle held silent to avoid SWAT Heat" },
            ],
        },
    );
    fs::write(out_dir.join("guide05_tick06_interrupt.html"), f1).unwrap();

    // --- Guide 05 Frame 2: Tick 20 Parry & Seize Initiative ---
    let mut ov2 = String::new();
    push_arrow(&mut ov2, (8.1, 3.8), (7.5, 4.9), "#ef4444", true, 2.6, "arr-red");
    push_arrow(&mut ov2, (7.4, 3.7), (7.7, 4.3), "#f59e0b", false, 3.0, "arr-amber");
    push_callout(&mut ov2, (7.6, 2.5), "Parry Guard 15 vs. 2 (+2x Seize Initiative!)", "#1e293b", "#f59e0b");
    push_callout(&mut ov2, (7.7, 5.7), "Kovacs stumbles past -> Tick 32", "#1e293b", "#ef4444");
    let f2 = render_html_page(
        &stairwell,
        &[
            TokenSpec { entity_id: "linnea", label: "Linnea", pos_m: (4.8, 2.3), preset: "civilian_unarmed", stance: "kneeling", color: "#a855f7", facing_deg: 110.0, selected: false },
            TokenSpec { entity_id: "amara", label: "Amara", pos_m: (4.8, 5.6), preset: "civilian_rifle", stance: "kneeling", color: "#22c55e", facing_deg: 75.0, selected: false },
            TokenSpec { entity_id: "mateo", label: "Mateo", pos_m: (7.3, 3.6), preset: "civilian_unarmed", stance: "tactical_advance", color: "#38bdf8", facing_deg: 135.0, selected: true },
            TokenSpec { entity_id: "kovacs", label: "Kovacs", pos_m: (7.6, 4.8), preset: "security_handgun", stance: "tactical_advance", color: "#ef4444", facing_deg: 205.0, selected: false },
        ],
        &ov2,
        false,
        &HudState {
            title: "Guide 05 · Stairwell Brawl — Exchange 2: Intercept Parry & Seizing the Initiative",
            subtitle: "Both Fighters Hit Fatigue Level 1 · Mateo Takes Forearm Bruise (C_max 13 -> 11)",
            clock_badge: "Clock: Tick 20 (5.00 s)",
            strip: &[("Mateo", "Tick 20 (Free!)", true), ("Kovacs", "Tick 24 -> 32 (+8 Stumble)", false), ("Bauer (B1 Door)", "Tick 25", false)],
            actors: &[
                HudActor { name: "Mateo Vance", color: "#38bdf8", tick: "Tick 20", pool: "19/21", tcf: "5T / 12C / 2F (Parry)", fatigue: "0/17 (Lv 1)", shock_blood: "Tier 1 Arm", note: "Parry redirects Kovacs; 0 Exertion spent on Control" },
                HudActor { name: "Kovacs (SecOps)", color: "#ef4444", tick: "Tick 32", pool: "13/17", tcf: "6T / 3C / 6F (Blitz)", fatigue: "0/16 (Lv 1)", shock_blood: "WS 1 (Lip)", note: "Fatigue 1 + WS 1 (1.35x slow); back exposed in Clinch" },
                HudActor { name: "Linnea Cho", color: "#a855f7", tick: "Tick 22", pool: "13/13", tcf: "Watch Door", fatigue: "2/16 (Lv 0)", shock_blood: "WS 0", note: "Hears second guard boots on lower landing" },
                HudActor { name: "Amara Okafor", color: "#22c55e", tick: "Tick 22", pool: "21/21", tcf: "Cover Stairs", fatigue: "0/19 (Lv 0)", shock_blood: "WS 0", note: "Angles carbine toward B1 garage door" },
            ],
        },
    );
    fs::write(out_dir.join("guide05_tick20_parry_clinch.html"), f2).unwrap();

    // --- Guide 05 Frame 3: Tick 30 Kuzushi Throw & Baton Dropped ---
    let mut ov3 = String::new();
    push_arrow(&mut ov3, (7.4, 3.7), (7.9, 4.4), "#f59e0b", false, 3.0, "arr-amber");
    push_arrow(&mut ov3, (8.6, 4.8), (9.8, 5.5), "#94a3b8", true, 2.0, "arr-amber");
    push_callout(&mut ov3, (8.5, 3.6), "Reach 0 Clinch: Kuzushi Throw (Impact 13.1)", "#1e293b", "#f59e0b");
    push_callout(&mut ov3, (10.1, 5.8), "Baton Dropped", "#0f172a", "#94a3b8");
    push_callout(&mut ov3, (10.5, 7.3), "Bauer Arrives (Garage Door)", "#1e293b", "#ef4444");
    let f3 = render_html_page(
        &stairwell,
        &[
            TokenSpec { entity_id: "linnea", label: "Linnea", pos_m: (4.8, 2.3), preset: "civilian_unarmed", stance: "kneeling", color: "#a855f7", facing_deg: 110.0, selected: false },
            TokenSpec { entity_id: "amara", label: "Amara", pos_m: (5.2, 5.6), preset: "civilian_rifle", stance: "tactical_advance", color: "#22c55e", facing_deg: 115.0, selected: false },
            TokenSpec { entity_id: "mateo", label: "Mateo", pos_m: (7.9, 4.3), preset: "civilian_unarmed", stance: "standing", color: "#38bdf8", facing_deg: 135.0, selected: true },
            TokenSpec { entity_id: "kovacs", label: "Kovacs", pos_m: (8.6, 4.9), preset: "security_handgun", stance: "prone", color: "#ef4444", facing_deg: 40.0, selected: false },
            TokenSpec { entity_id: "bauer", label: "Bauer", pos_m: (9.5, 6.4), preset: "security_handgun", stance: "tactical_advance", color: "#f97316", facing_deg: 290.0, selected: false },
        ],
        &ov3,
        false,
        &HudState {
            title: "Guide 05 · Stairwell Brawl — Exchange 3: Clinch Polarity Flip & Kuzushi Hip Throw",
            subtitle: "Kovacs Slammed Prone (-4 T_max, WS 3) · Second Guard Bauer Enters Chokepoint",
            clock_badge: "Clock: Tick 30 (7.50 s)",
            strip: &[("Mateo", "Tick 30", true), ("Bauer", "Tick 31", false), ("Amara", "Tick 31", false), ("Kovacs", "Prone (+8t Stand)", false)],
            actors: &[
                HudActor { name: "Mateo Vance", color: "#38bdf8", tick: "Tick 30", pool: "15/17", tcf: "4T / 7C / 4F (Throw)", fatigue: "0/17 (Lv 1)", shock_blood: "Tier 1 Arm", note: "Grappling P_eff 15 (17 - 2 Fatigue); Chokepoint +2 relief" },
                HudActor { name: "Kovacs (SecOps)", color: "#ef4444", tick: "Stunned", pool: "9/17", tcf: "Root Compromised", fatigue: "1/16 (Lv 1)", shock_blood: "WS 3 · Prone", note: "Tier 3 Rib/Back Shock; baton skitters out of reach" },
                HudActor { name: "Bauer (Backup)", color: "#f97316", tick: "Tick 31", pool: "17/17", tcf: "Stun Baton Advance", fatigue: "0/16 (Lv 0)", shock_blood: "WS 0", note: "Enters stairs uphill (-2/+2 elevation vs Mateo)" },
                HudActor { name: "Amara & Linnea", color: "#22c55e", tick: "Tick 31", pool: "21 / 13", tcf: "Flank & Exfil Ready", fatigue: "0 / 2", shock_blood: "WS 0", note: "Ready to clear stairwell toward parking deck" },
            ],
        },
    );
    fs::write(out_dir.join("guide05_tick30_kuzushi_throw.html"), f3).unwrap();

    // --- Guide 06 Frame 1: Tick 4 Opening Deployment ---
    let mut ov4 = String::new();
    push_arrow(&mut ov4, (2.2, 6.4), (2.8, 5.2), "#a855f7", true, 2.2, "arr-cyan");
    push_arrow(&mut ov4, (17.2, 9.8), (16.2, 9.8), "#ef4444", true, 2.2, "arr-red");
    push_callout(&mut ov4, (6.0, 3.6), "Pillar A (PR 9)", "#0f172a", "#38bdf8");
    push_callout(&mut ov4, (6.5, 10.6), "Concrete Bollard (PR 9) · Tier 3 Pack", "#0f172a", "#22c55e");
    push_callout(&mut ov4, (12.5, 1.3), "Getaway Sedan (Door PR 3 / Engine PR 9)", "#0f172a", "#cbd5e1");
    push_callout(&mut ov4, (18.0, 4.4), "East Pillar 1 (R1 5.56mm)", "#0f172a", "#ef4444");
    let f4 = render_html_page(
        &deck,
        &[
            TokenSpec { entity_id: "linnea", label: "Linnea", pos_m: (2.8, 5.2), preset: "civilian_unarmed", stance: "sprinting", color: "#a855f7", facing_deg: 20.0, selected: false },
            TokenSpec { entity_id: "mateo", label: "Mateo", pos_m: (5.2, 4.5), preset: "civilian_handgun", stance: "kneeling", color: "#38bdf8", facing_deg: 95.0, selected: true },
            TokenSpec { entity_id: "amara", label: "Amara", pos_m: (5.7, 9.5), preset: "civilian_rifle", stance: "kneeling", color: "#22c55e", facing_deg: 90.0, selected: false },
            TokenSpec { entity_id: "r1", label: "R1 (M4A1)", pos_m: (18.3, 5.5), preset: "soldier_rifle", stance: "kneeling", color: "#ef4444", facing_deg: 265.0, selected: false },
            TokenSpec { entity_id: "e2", label: "E2 (Switch)", pos_m: (16.2, 9.8), preset: "civilian_handgun", stance: "standing", color: "#f97316", facing_deg: 245.0, selected: false },
        ],
        &ov4,
        true,
        &HudState {
            title: "Guide 06 · Rain-Lashed Parking Deck — Opening Deployment & Bracing",
            subtitle: "22m × 14m Concrete Deck · Driving Rain (+1 Traction) · E2 Steps Out With 50-rd Drum",
            clock_badge: "Clock: Tick 4 (1.00 s)",
            strip: &[("Linnea", "Tick 2 -> 8", false), ("Mateo", "Tick 3 -> 8 (IWB Draw)", true), ("Amara", "Tick 4 -> 10 (Brace)", true), ("E2", "Tick 5", false), ("R1", "Tick 6", false)],
            actors: &[
                HudActor { name: "Mateo Vance", color: "#38bdf8", tick: "Tick 3 -> 8", pool: "24/24", tcf: "5t Concealed Draw", fatigue: "0/17 (Lv 0)", shock_blood: "WS 0 · 10.0 U", note: "NIJ IIIA Vest (PR 4, BTD 2); legs unarmored (PR 0)" },
                HudActor { name: "Amara Okafor", color: "#22c55e", tick: "Tick 4 -> 10", pool: "21/21", tcf: "Brace (-3 R_eff)", fatigue: "0/19 (Lv 0)", shock_blood: "WS 0 · 10.0 U", note: "35 kg Tier 3 Pack (T_max 4, 1.25x slow, no sprint)" },
                HudActor { name: "Linnea Cho", color: "#a855f7", tick: "Tick 2 -> 8", pool: "13/13", tcf: "Pure Tempo Dash", fatigue: "0/16 (Lv 0)", shock_blood: "WS 0 · 10.0 U", note: "Ducks behind stair wall; clears line of fire" },
                HudActor { name: "R1 & E2 (Hostiles)", color: "#ef4444", tick: "Tick 5 / 6", pool: "20 / 18", tcf: "M4A1 / Switch Burst", fatigue: "0 / 0", shock_blood: "PR 6 / PR 1", note: "E2 preps unbraced Full-Auto (R_eff 8, Rel -2!)" },
            ],
        },
    );
    fs::write(out_dir.join("guide06_tick04_opening.html"), f4).unwrap();

    // --- Guide 06 Frame 2: Tick 16 Wounds, Jam & Braced Counter-Shot ---
    let mut ov5 = String::new();
    push_arrow(&mut ov5, (16.0, 9.6), (5.5, 4.7), "#f97316", true, 2.2, "arr-red");
    push_arrow(&mut ov5, (18.0, 5.4), (5.5, 4.4), "#ef4444", false, 2.8, "arr-red");
    push_arrow(&mut ov5, (6.0, 9.5), (15.9, 9.8), "#38bdf8", false, 2.8, "arr-cyan");
    push_callout(&mut ov5, (10.7, 7.2), "E2 Unbraced Burst (+4 Recoil) -> Stovepipe Jam!", "#1e293b", "#f97316");
    push_callout(&mut ov5, (12.2, 4.3), "R1 5.56mm Hit -> Thigh Tier 3 + Grade 3 Bleed!", "#1e293b", "#ef4444");
    push_callout(&mut ov5, (11.2, 10.6), "Amara Braced Aim (4T/12C/5F, lands Tick 28)", "#1e293b", "#38bdf8");
    let f5 = render_html_page(
        &deck,
        &[
            TokenSpec { entity_id: "linnea", label: "Linnea", pos_m: (3.6, 4.4), preset: "civilian_unarmed", stance: "kneeling", color: "#a855f7", facing_deg: 90.0, selected: false },
            TokenSpec { entity_id: "mateo", label: "Mateo", pos_m: (5.2, 4.5), preset: "civilian_handgun", stance: "kneeling", color: "#38bdf8", facing_deg: 105.0, selected: true },
            TokenSpec { entity_id: "amara", label: "Amara", pos_m: (5.7, 9.5), preset: "civilian_rifle", stance: "kneeling", color: "#22c55e", facing_deg: 92.0, selected: false },
            TokenSpec { entity_id: "r1", label: "R1 (M4A1)", pos_m: (18.3, 5.5), preset: "soldier_rifle", stance: "kneeling", color: "#ef4444", facing_deg: 265.0, selected: false },
            TokenSpec { entity_id: "e2", label: "E2 (JAM)", pos_m: (16.2, 9.8), preset: "civilian_handgun", stance: "standing", color: "#f97316", facing_deg: 245.0, selected: false },
        ],
        &ov5,
        true,
        &HudState {
            title: "Guide 06 · Parking-Deck Firefight — Tick 16: Armor BABT, Thigh Trauma & Drum Jam",
            subtitle: "Mateo Tags E2 From Cover Peek, Then Takes BABT 5 (Rib) + 5.56mm Thigh Perforation",
            clock_badge: "Clock: Tick 16 (4.00 s)",
            strip: &[("Mateo", "Stunned -> Tick 24", true), ("Amara", "Tick 28 (Aimed)", false), ("E2", "Tick 26 (12t Clear Jam)", false), ("R1", "Tick 24", false), ("Bleed", "Tick 36 (-1.0 U)", false)],
            actors: &[
                HudActor { name: "Mateo Vance", color: "#38bdf8", tick: "Stun -> 24", pool: "18/24", tcf: "7T/10C/5F Cover Peek", fatigue: "0/17 (Lv 0)", shock_blood: "WS 3 · Bleed 1U/20t", note: "Rib (F_max 6) + Thigh (T_max 4, 1.75x slow); WSR fail" },
                HudActor { name: "Amara Okafor", color: "#22c55e", tick: "Tick 28", pool: "21/21", tcf: "4T / 12C / 5F (Aimed)", fatigue: "1/19 (Lv 0)", shock_blood: "WS 0 · 10.0 U", note: "Tier 3 caps T_max 4; Brace R_eff 0 lets Control hit 12" },
                HudActor { name: "E2 (Switch)", color: "#f97316", tick: "Tick 26", pool: "18/18", tcf: "6T/4C/4F -> JAMMED", fatigue: "2/15 (Lv 0)", shock_blood: "2x 9mm JHP Flank", note: "Floor Breach > Rel (-2): 12-Tick stovepipe clear" },
                HudActor { name: "R1 (SecOps)", color: "#ef4444", tick: "Tick 24", pool: "20/20", tcf: "8T / 8C / 4F (5.56)", fatigue: "1/17 (Lv 0)", shock_blood: "WS 0 · PR 6", note: "Suppression Δ_morale +3 (Linnea holds Steady!)" },
            ],
        },
    );
    fs::write(out_dir.join("guide06_tick16_wounds_and_jam.html"), f5).unwrap();

    // --- Guide 06 Frame 3: Tick 44 Pack Drop, CAT Tourniquet & Sedan Escape ---
    let mut ov6 = String::new();
    push_arrow(&mut ov6, (5.7, 9.5), (5.3, 5.4), "#22c55e", true, 3.0, "arr-green");
    push_arrow(&mut ov6, (3.6, 4.4), (11.5, 3.1), "#a855f7", true, 2.2, "arr-cyan");
    push_arrow(&mut ov6, (18.0, 5.4), (12.6, 2.8), "#ef4444", false, 2.6, "arr-red");
    push_arrow(&mut ov6, (16.2, 9.8), (17.8, 10.6), "#f97316", true, 2.0, "arr-red");
    push_callout(&mut ov6, (6.4, 10.7), "22 kg Pack Dropped (4t -> Tier 0)", "#0f172a", "#22c55e");
    push_callout(&mut ov6, (5.0, 6.7), "Amara 6s CAT Tourniquet (Tick 42 -> 66)", "#0f172a", "#22c55e");
    push_callout(&mut ov6, (14.4, 4.6), "5.56mm vs Car Door PR 3 -> Stopped by Vest PR 4", "#1e293b", "#ef4444");
    let f6 = render_html_page(
        &deck,
        &[
            TokenSpec { entity_id: "linnea", label: "Linnea", pos_m: (11.6, 3.1), preset: "civilian_unarmed", stance: "standing", color: "#a855f7", facing_deg: 200.0, selected: false },
            TokenSpec { entity_id: "mateo", label: "Mateo", pos_m: (5.2, 4.5), preset: "civilian_handgun", stance: "prone", color: "#38bdf8", facing_deg: 180.0, selected: false },
            TokenSpec { entity_id: "amara", label: "Amara", pos_m: (5.4, 5.3), preset: "civilian_rifle", stance: "kneeling", color: "#22c55e", facing_deg: 0.0, selected: true },
            TokenSpec { entity_id: "r1", label: "R1 (M4A1)", pos_m: (18.3, 5.5), preset: "soldier_rifle", stance: "kneeling", color: "#ef4444", facing_deg: 295.0, selected: false },
            TokenSpec { entity_id: "e2", label: "E2 (Broken)", pos_m: (17.7, 10.7), preset: "civilian_handgun", stance: "kneeling", color: "#f97316", facing_deg: 110.0, selected: false },
        ],
        &ov6,
        true,
        &HudState {
            title: "Guide 06 · Parking-Deck Firefight — Tick 44: Pack Drop, CAT Triage & Door Shielding",
            subtitle: "E2 Breaks Morale (Force = 0) · Amara Sprints 10m & Applies 24-Tick CAT Tourniquet",
            clock_badge: "Clock: Tick 44 (11.00 s)",
            strip: &[("Linnea", "Tick 44 (Sedan)", false), ("R1", "Tick 44 (Parting Shot)", false), ("Bleed", "Tick 56 (-1.0 U)", false), ("Amara CAT", "Tick 66 (Bleed Clamped!)", true)],
            actors: &[
                HudActor { name: "Amara Okafor", color: "#22c55e", tick: "Tick 42 -> 66", pool: "21/21", tcf: "4t QR + 6t Sprint + 24t CAT", fatigue: "3/19 (Lv 0)", shock_blood: "WS 0 · 10.0 U", note: "Clamps bleed at 8.0/10.0 U (Clean Success)" },
                HudActor { name: "Mateo Vance", color: "#38bdf8", tick: "Being Tended", pool: "16/24", tcf: "Cover / Crawl", fatigue: "Class II (+2 Lv)", shock_blood: "WS 3 · 9.0 -> 8.0 U", note: "Loses 2.0 U before CAT locks; Rib/Thigh rehab ahead" },
                HudActor { name: "Linnea Cho", color: "#a855f7", tick: "Tick 44 -> 62", pool: "13/13", tcf: "5T / 6C / 2F (Driving)", fatigue: "0/16 (Lv 0)", shock_blood: "WS 0 · 10.0 U", note: "Preps Sedan (13/12/10) for wet hairpin getaway" },
                HudActor { name: "E2 & R1 (Hostiles)", color: "#ef4444", tick: "Retreat / Cover", pool: "12 / 20", tcf: "Broken (F=0) / Snap", fatigue: "WS 2 / Lv 0", shock_blood: "E2 Broken Morale", note: "Amara shot broke E2; R1's parting shot hits car door" },
            ],
        },
    );
    fs::write(out_dir.join("guide06_tick44_tourniquet_getaway.html"), f6).unwrap();

    println!("Generated 6 battlemap HTML files in {}", out_dir.display());
}
