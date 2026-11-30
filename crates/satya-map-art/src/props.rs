//! # Top-Down Battlemap Prop Glyphs & Organic Shape Helpers (`map_2d_art_props`)
//!
//! Hand-authored, code-only SVG glyphs for the illustrated 2D battlemap in
//! [`crate::art`]. Every glyph is drawn in a local `64 × 64` cell frame centered on
//! `(0, 0)` (extent `±29`), with its **back side facing `-y` (North)** so the composer can rotate the
//! back against an adjacent wall. Colors vary deterministically per cell via a `variant` hash.
//!
//! Phase 1 maps mechanical `HalfCover` tiles onto theme-appropriate props; a later dressing layer
//! (`PropKind` in `satya-engine`) will select glyphs explicitly with real ballistic material data.

use crate::furniture::wood_veneer_overlay;
use crate::svg_prim::FABRICS;
use crate::textures::BattlemapTextureMode;
use satya_schema::PropKind;
use std::f32::consts::TAU;
use std::fmt::Write as _;

/// Ink color shared by every prop outline (warm near-black, modern technical pen).
pub const BATTLEMAP_INK: &str = "#2a2622";

/// Deterministic `SplitMix64` finalizer used for per-cell art variation (never for game mechanics).
#[must_use]
pub const fn battlemap_mix_u64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Stable per-cell art hash from the map `seed`, cell `(x, y)`, and a layer `salt`.
#[must_use]
pub const fn battlemap_cell_hash(seed: i64, x: i32, y: i32, salt: u64) -> u64 {
    battlemap_mix_u64(
        (seed as u64)
            ^ ((x as u32 as u64) << 20)
            ^ ((y as u32 as u64) << 40)
            ^ salt.wrapping_mul(0x2545_F491_4F6C_DD1D),
    )
}

/// Unit-interval float `[0, 1)` derived from a hash.
#[must_use]
pub fn battlemap_unit_f32(h: u64) -> f32 {
    ((h >> 40) as f32) / ((1_u64 << 24) as f32)
}

/// Smooth closed organic blob path (`d` attribute) around `(cx, cy)` with radius `r_px`, `n` control
/// points, and `jitter_frac` radial noise. Drawn with quadratic curves through edge midpoints.
#[must_use]
pub fn battlemap_blob_path(
    cx: f32,
    cy: f32,
    r_px: f32,
    n: usize,
    jitter_frac: f32,
    variant: u64,
) -> String {
    let n = n.max(3);
    let mut h = variant;
    let pts: Vec<(f32, f32)> = (0..n)
        .map(|i| {
            h = battlemap_mix_u64(h);
            let j = 1.0 - jitter_frac + battlemap_unit_f32(h) * 2.0 * jitter_frac;
            let a = (i as f32 / n as f32) * TAU + battlemap_unit_f32(h ^ 0xA5A5) * 0.35;
            (cx + r_px * j * a.cos(), cy + r_px * j * a.sin())
        })
        .collect();
    let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
    let start = mid(pts[n - 1], pts[0]);
    let mut d = format!("M{:.1} {:.1}", start.0, start.1);
    for i in 0..n {
        let p = pts[i];
        let m = mid(p, pts[(i + 1) % n]);
        let _ = write!(d, "Q{:.1} {:.1} {:.1} {:.1}", p.0, p.1, m.0, m.1);
    }
    d.push('Z');
    d
}

fn pick(variant: u64, opts: &[&'static str]) -> &'static str {
    opts[((variant >> 8) % opts.len() as u64) as usize]
}

/// Renders the 4 core legacy cover glyphs (`Armchair`, `Planter`, `WoodCrate`, `DrumCluster`)
/// centered at SVG `(cx, cy)` and rotated `rot_deg` clockwise. Returns `false` for all other [`PropKind`]s.
pub(crate) fn push_legacy_prop_glyph_with_mode(
    out: &mut String,
    kind: PropKind,
    cx: f32,
    cy: f32,
    rot_deg: u16,
    variant: u64,
    tex_mode: BattlemapTextureMode,
) -> bool {
    if !matches!(
        kind,
        PropKind::Armchair | PropKind::Planter | PropKind::WoodCrate | PropKind::DrumCluster
    ) {
        return false;
    }
    let painted = tex_mode.is_painted();
    let _ = write!(
        out,
        r#"<g transform="translate({cx:.1} {cy:.1}) rotate({rot_deg})" stroke="{BATTLEMAP_INK}" stroke-width="2" stroke-linejoin="round">"#
    );
    match kind {
        PropKind::Armchair => {
            let f = pick(variant, FABRICS);
            let _ = write!(
                out,
                r##"<rect x="-20" y="-20" width="40" height="40" rx="8" fill="{f}"/><rect x="-20" y="-20" width="40" height="11" rx="5" fill="{f}"/><rect x="-18" y="-18.5" width="36" height="8" rx="4" fill="#000" fill-opacity=".16" stroke="none"/><rect x="-20" y="-13" width="8" height="33" rx="4" fill="{f}"/><rect x="12" y="-13" width="8" height="33" rx="4" fill="{f}"/><circle cx="21" cy="21" r="6" fill="#b38354" stroke-width="1.4"/>"##
            );
            if painted {
                if (variant & 1) == 1 {
                    out.push_str(
                        r##"<rect x="-20" y="-20" width="40" height="40" rx="8" fill="url(#bm-fabric)" fill-opacity=".38" style="mix-blend-mode:multiply" stroke="none"/>"##,
                    );
                } else {
                    out.push_str(
                        r##"<rect x="-20" y="-20" width="40" height="40" rx="8" fill="url(#bm-leather)" fill-opacity=".40" style="mix-blend-mode:multiply" stroke="none"/>"##,
                    );
                }
            }
        }
        PropKind::Planter => {
            let pot = pick(variant, &["#b06a48", "#55595d", "#d8d2c4"]);
            let leaf_d = battlemap_blob_path(0.0, 0.0, 18.0, 9, 0.22, variant);
            let hi_d = battlemap_blob_path(-4.0, -4.0, 10.0, 7, 0.25, variant ^ 0x55);
            let leaf_fill = if painted {
                "url(#bm-leaf-tex)"
            } else {
                "#4f7a45"
            };
            let _ = write!(
                out,
                r##"<circle r="21" fill="{pot}"/><path d="{leaf_d}" fill="{leaf_fill}"/><path d="{hi_d}" fill="#79a35d" fill-opacity=".58" stroke="none"/>"##
            );
        }
        PropKind::WoodCrate => {
            let w = pick(variant, &["#b98b55", "#c79a62", "#a77a48"]);
            let _ = write!(
                out,
                r##"<rect x="-24" y="-24" width="48" height="48" rx="2" fill="{w}"/>"##
            );
            wood_veneer_overlay(out, [-24.0, -24.0, 48.0, 48.0], 2.0, painted);
            out.push_str(
                r##"<rect x="-19" y="-19" width="38" height="38" fill="none" stroke-width="1.2" stroke-opacity=".6"/><path d="M-19 -6.5H19M-19 6.5H19" fill="none" stroke-width="1" stroke-opacity=".45"/><path d="M-19 -19L19 19" fill="none" stroke-width="2.4"/>"##,
            );
        }
        PropKind::DrumCluster => {
            const DRUMS: [&str; 4] = ["#3f6d93", "#c9a227", "#b5462f", "#4b6b45"];
            for (i, (dx, dy)) in [(-12, -10), (12, -10), (0, 11)].into_iter().enumerate() {
                let c = DRUMS[((variant >> 12) as usize + i) % DRUMS.len()];
                let _ = write!(
                    out,
                    r##"<circle cx="{dx}" cy="{dy}" r="12" fill="{c}"/>{steel}<circle cx="{dx}" cy="{dy}" r="8.5" fill="none" stroke-width="1" stroke-opacity=".5"/><circle cx="{}" cy="{}" r="1.9" fill="{BATTLEMAP_INK}" stroke="none"/>"##,
                    dx + 4,
                    dy - 4,
                    steel = if painted {
                        format!(
                            r#"<circle cx="{dx}" cy="{dy}" r="12" fill="url(#bm-steel)" fill-opacity=".35" style="mix-blend-mode:multiply" stroke="none"/>"#
                        )
                    } else {
                        String::new()
                    },
                );
            }
        }
        _ => {}
    }
    out.push_str("</g>");
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blob_paths_are_closed_and_deterministic() {
        let a = battlemap_blob_path(10.0, 10.0, 20.0, 8, 0.2, 42);
        let b = battlemap_blob_path(10.0, 10.0, 20.0, 8, 0.2, 42);
        assert_eq!(a, b);
        assert!(a.starts_with('M') && a.ends_with('Z'));
        assert_eq!(a.matches('Q').count(), 8);
        assert_ne!(
            battlemap_cell_hash(1, 2, 3, 0),
            battlemap_cell_hash(1, 3, 2, 0)
        );
    }

    #[test]
    fn every_legacy_prop_glyph_emits_balanced_group() {
        for kind in [
            PropKind::Armchair,
            PropKind::Planter,
            PropKind::WoodCrate,
            PropKind::DrumCluster,
        ] {
            let mut s = String::new();
            assert!(push_legacy_prop_glyph_with_mode(
                &mut s,
                kind,
                32.0,
                32.0,
                90,
                7,
                BattlemapTextureMode::Painted,
            ));
            assert!(s.starts_with("<g ") && s.ends_with("</g>"));
            assert_eq!(s.matches("<g").count(), s.matches("</g>").count());
        }
    }
}
