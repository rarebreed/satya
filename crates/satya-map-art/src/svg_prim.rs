//! Shared top-down SVG primitive emitters and deterministic palette selectors.

use crate::props::battlemap_mix_u64;
use std::fmt::Write as _;

pub(crate) const FABRICS: &[&str] = &[
    "#7d8e9b", "#a0705a", "#6d7f68", "#8c7f9e", "#b49a6a", "#5f6b78",
];

pub(crate) const FURNITURE_WOODS: &[&str] = &[
    "#8b5e3c", "#6f472b", "#b38354", "#4e3321", "#a47449", "#c29b70",
];

#[inline]
pub(crate) fn pick(seed: u32, opts: &[&'static str]) -> &'static str {
    opts[(battlemap_mix_u64(u64::from(seed)) % opts.len() as u64) as usize]
}

#[inline]
pub(crate) fn rect(out: &mut String, [x, y, w, h]: [f32; 4], rx: f32, fill: &str, extra: &str) {
    let _ = write!(
        out,
        r#"<rect x="{x:.1}" y="{y:.1}" width="{:.1}" height="{:.1}" rx="{rx:.1}" fill="{fill}" {extra}/>"#,
        w.max(1.0),
        h.max(1.0)
    );
}

#[inline]
pub(crate) fn circle(out: &mut String, cx: f32, cy: f32, r: f32, fill: &str, extra: &str) {
    let _ = write!(
        out,
        r#"<circle cx="{cx:.1}" cy="{cy:.1}" r="{r:.1}" fill="{fill}" {extra}/>"#
    );
}

#[inline]
pub(crate) fn line(out: &mut String, x1: f32, y1: f32, x2: f32, y2: f32, extra: &str) {
    let _ = write!(
        out,
        r#"<line x1="{x1:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" {extra}/>"#
    );
}
