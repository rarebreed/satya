//! # Top-Down Style C 2D Token Sprite Registry (`map_2d_token_sprites`)
//!
//! Maps the 12 near-future 2035 character, drone, and android figure presets × `{Standing, Kneeling, Prone,
//! WalkingHolstered, TacticalAdvance, Sprinting}` stances onto `59` pose entries (`177` alpha-matted Style C WebP sprites)
//! served from `/assets/sprites/tokens/*.webp` when [`BattlemapTextureMode::Painted`] is active.

use crate::props::battlemap_mix_u64;
use satya_schema::TokenStanceKind;

/// Base HTTP route prefix mounted by `satya-signaling` for Style C 2D token sprites.
pub const BATTLEMAP_TOKEN_SPRITE_BASE_URL: &str = "/assets/sprites/tokens";

/// Static catalog entry pairing `(preset, stance)` with its Style C WebP asset(s) and metric footprint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TokenSpriteSpec {
    pub preset: &'static str,
    pub stance: TokenStanceKind,
    pub variant_files: &'static [&'static str],
    pub render_w_m: f32,
    pub render_h_m: f32,
    pub variant_scales: [f32; 3],
    pub is_airborne: bool,
}

impl TokenSpriteSpec {
    /// Primary WebP filename for this `(preset, stance)` entry.
    #[must_use]
    pub const fn primary_file(&self) -> &'static str {
        self.variant_files[0]
    }

    /// Returns `(variant_filename, render_w_m, render_h_m)` deterministically for `entity_id`,
    /// normalizing per-variant pose framing differences to consistent real-world scale.
    #[must_use]
    pub fn variant_for_entity(&self, entity_id: &str) -> (&'static str, f32, f32) {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in entity_id.bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        let idx = (battlemap_mix_u64(h) as usize) % self.variant_files.len();
        let scale = self.variant_scales[idx];
        (
            self.variant_files[idx],
            self.render_w_m * scale,
            self.render_h_m * scale,
        )
    }

    /// Deterministically selects one of the `3` visual variants for `entity_id`, keeping
    /// the same outfit/chassis across moves and Standing/Kneeling/Prone stance changes.
    #[must_use]
    pub fn variant_file_for_entity(&self, entity_id: &str) -> &'static str {
        self.variant_for_entity(entity_id).0
    }
}

/// Normalizes any legacy or unknown `model_preset` slug onto one of the 12 canonical 2D figures.
#[must_use]
pub fn canonical_2d_token_preset(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "civilian_unarmed" => "civilian_unarmed",
        "civilian_handgun" => "civilian_handgun",
        "civilian_rifle" => "civilian_rifle",
        "civilian_knife" => "civilian_knife",
        "security_handgun" | "operative_light" => "security_handgun",
        "soldier_rifle" | "secops_sentry" => "soldier_rifle",
        "sniper_rifle" | "recon_mk4" => "sniper_rifle",
        "drone_quad" => "drone_quad",
        "drone_aero" => "drone_aero",
        "android_domestic" => "android_domestic",
        "android_industrial" => "android_industrial",
        "android_security" | "valkyrie_rig" | "custom_glb" => "android_security",
        _ => "civilian_unarmed",
    }
}

macro_rules! token_sprite_specs {
    ($($preset:literal : $stance:ident => $stem:literal ($w:literal x $h:literal $(, scales=[$s0:literal, $s1:literal, $s2:literal])? $(, air=$air:literal)?));+ $(;)?) => {
        /// Complete `59`-pose × `3`-variant (`177` Style C WebP sprites) top-down token catalog
        /// synchronized with `src/satya_ml/texture_gen/token_catalog.py`.
        pub const BATTLEMAP_TOKEN_SPRITE_SPECS: &[TokenSpriteSpec] = &[
            $(TokenSpriteSpec {
                preset: $preset,
                stance: TokenStanceKind::$stance,
                variant_files: &[
                    concat!($stem, ".webp"),
                    concat!($stem, "_v1.webp"),
                    concat!($stem, "_v2.webp"),
                ],
                render_w_m: $w,
                render_h_m: $h,
                variant_scales: token_sprite_specs!(@scales $($s0, $s1, $s2)?),
                is_airborne: token_sprite_specs!(@air $($air)?),
            }),+
        ];
    };
    (@scales $s0:literal, $s1:literal, $s2:literal) => { [$s0, $s1, $s2] };
    (@scales) => { [1.0, 1.0, 1.0] };
    (@air $a:literal) => { $a };
    (@air) => { false };
}

token_sprite_specs! {
    // --- Civilians (11 static + 12 movement) ---
    "civilian_unarmed" : Standing => "civilian_unarmed_standing" (0.65 x 0.65, scales=[1.10, 0.95, 1.15]);
    "civilian_unarmed" : Kneeling => "civilian_unarmed_crouched" (0.63 x 0.63, scales=[1.02, 1.17, 0.98]);
    "civilian_unarmed" : Prone => "civilian_unarmed_prone" (1.24 x 1.86);
    "civilian_unarmed" : WalkingHolstered => "civilian_unarmed_walking_holstered" (0.89 x 0.89);
    "civilian_unarmed" : TacticalAdvance => "civilian_unarmed_tactical_advance" (0.83 x 0.83, scales=[0.90, 1.16, 0.96]);
    "civilian_unarmed" : Sprinting => "civilian_unarmed_sprinting" (1.01 x 1.01, scales=[1.05, 1.05, 0.87]);
    "civilian_handgun" : Standing => "civilian_handgun_standing" (0.96 x 0.96);
    "civilian_handgun" : Kneeling => "civilian_handgun_crouched" (0.86 x 0.86);
    "civilian_handgun" : Prone => "civilian_handgun_prone" (1.32 x 1.98);
    "civilian_handgun" : WalkingHolstered => "civilian_handgun_walking_holstered" (0.85 x 0.85, scales=[1.13, 1.13, 0.76]);
    "civilian_handgun" : TacticalAdvance => "civilian_handgun_tactical_advance" (0.96 x 0.96);
    "civilian_handgun" : Sprinting => "civilian_handgun_sprinting" (0.88 x 0.88);
    "civilian_rifle" : Standing => "civilian_rifle_standing" (0.96 x 0.96);
    "civilian_rifle" : Kneeling => "civilian_rifle_crouched" (1.04 x 1.04);
    "civilian_rifle" : Prone => "civilian_rifle_prone" (1.38 x 2.08);
    "civilian_rifle" : WalkingHolstered => "civilian_rifle_walking_holstered" (0.72 x 0.72, scales=[1.00, 1.00, 1.13]);
    "civilian_rifle" : TacticalAdvance => "civilian_rifle_tactical_advance" (1.04 x 1.04);
    "civilian_rifle" : Sprinting => "civilian_rifle_sprinting" (1.05 x 1.05);
    "civilian_knife" : Standing => "civilian_knife_standing" (0.64 x 0.64);
    "civilian_knife" : Kneeling => "civilian_knife_crouched" (0.64 x 0.64);
    "civilian_knife" : WalkingHolstered => "civilian_knife_walking_holstered" (0.70 x 0.70, scales=[0.91, 1.28, 0.91]);
    "civilian_knife" : TacticalAdvance => "civilian_knife_tactical_advance" (0.85 x 0.85, scales=[0.95, 0.82, 1.08]);
    "civilian_knife" : Sprinting => "civilian_knife_sprinting" (1.02 x 1.02);
    // --- Police, Security & Military (9 static + 9 movement) ---
    "security_handgun" : Standing => "security_handgun_standing" (0.98 x 0.98);
    "security_handgun" : Kneeling => "security_handgun_crouched" (0.98 x 0.98, scales=[1.00, 0.86, 1.00]);
    "security_handgun" : Prone => "security_handgun_prone" (1.32 x 1.98);
    "security_handgun" : WalkingHolstered => "security_handgun_walking_holstered" (0.87 x 0.87, scales=[1.13, 0.91, 0.95]);
    "security_handgun" : TacticalAdvance => "security_handgun_tactical_advance" (0.98 x 0.98);
    "security_handgun" : Sprinting => "security_handgun_sprinting" (0.76 x 0.76);
    "soldier_rifle" : Standing => "soldier_rifle_standing" (0.87 x 0.87);
    "soldier_rifle" : Kneeling => "soldier_rifle_crouched" (1.06 x 1.06, scales=[0.87, 1.00, 1.00]);
    "soldier_rifle" : Prone => "soldier_rifle_prone" (1.38 x 2.08);
    "soldier_rifle" : WalkingHolstered => "soldier_rifle_walking_holstered" (1.03 x 1.03);
    "soldier_rifle" : TacticalAdvance => "soldier_rifle_tactical_advance" (1.06 x 1.06);
    "soldier_rifle" : Sprinting => "soldier_rifle_sprinting" (1.16 x 1.16);
    "sniper_rifle" : Standing => "sniper_rifle_standing" (1.16 x 1.16);
    "sniper_rifle" : Kneeling => "sniper_rifle_crouched" (1.16 x 1.16);
    "sniper_rifle" : Prone => "sniper_rifle_prone" (1.44 x 2.16);
    "sniper_rifle" : WalkingHolstered => "sniper_rifle_walking_holstered" (0.91 x 0.91, scales=[0.90, 1.04, 1.17]);
    "sniper_rifle" : TacticalAdvance => "sniper_rifle_tactical_advance" (1.16 x 1.16, scales=[0.83, 1.00, 1.00]);
    "sniper_rifle" : Sprinting => "sniper_rifle_sprinting" (1.19 x 1.19);
    // --- Drones (2) ---
    "drone_quad" : Standing => "drone_quad_standing" (0.78 x 0.94);
    "drone_aero" : Standing => "drone_aero_standing" (0.68 x 0.68, air=true);
    // --- Biped Androids (7 static + 9 movement) ---
    "android_domestic" : Standing => "android_domestic_standing" (0.69 x 0.69, scales=[1.19, 0.90, 1.00]);
    "android_domestic" : Kneeling => "android_domestic_crouched" (0.65 x 0.65);
    "android_domestic" : WalkingHolstered => "android_domestic_walking_holstered" (0.73 x 0.73, scales=[1.15, 0.98, 0.89]);
    "android_domestic" : TacticalAdvance => "android_domestic_tactical_advance" (0.64 x 0.64, scales=[1.12, 1.08, 0.97]);
    "android_domestic" : Sprinting => "android_domestic_sprinting" (1.06 x 1.06);
    "android_industrial" : Standing => "android_industrial_standing" (0.70 x 0.70);
    "android_industrial" : Kneeling => "android_industrial_crouched" (0.70 x 0.70);
    "android_industrial" : WalkingHolstered => "android_industrial_walking_holstered" (0.83 x 0.83, scales=[0.95, 0.95, 1.14]);
    "android_industrial" : TacticalAdvance => "android_industrial_tactical_advance" (0.73 x 0.73);
    "android_industrial" : Sprinting => "android_industrial_sprinting" (1.12 x 1.12, scales=[1.02, 1.02, 0.87]);
    "android_security" : Standing => "android_security_standing" (0.96 x 0.96);
    "android_security" : Kneeling => "android_security_crouched" (1.06 x 1.06, scales=[1.00, 1.00, 0.86]);
    "android_security" : Prone => "android_security_prone" (1.38 x 2.08);
    "android_security" : WalkingHolstered => "android_security_walking_holstered" (0.85 x 0.85, scales=[1.25, 0.88, 0.93]);
    "android_security" : TacticalAdvance => "android_security_tactical_advance" (1.06 x 1.06, scales=[0.75, 1.00, 1.00]);
    "android_security" : Sprinting => "android_security_sprinting" (1.01 x 1.01, scales=[1.01, 1.14, 0.89]);
}

fn find_exact(preset: &str, stance: TokenStanceKind) -> Option<&'static TokenSpriteSpec> {
    BATTLEMAP_TOKEN_SPRITE_SPECS
        .iter()
        .find(|s| s.preset == preset && s.stance == stance && !s.variant_files.is_empty())
}

/// Resolves the best matching [`TokenSpriteSpec`] for `(preset, stance)` with graceful stance fallback:
/// `Prone -> Kneeling -> Standing`, and movement poses -> `Standing` for drones.
#[must_use]
pub fn resolve_token_sprite(
    preset: &str,
    stance: TokenStanceKind,
) -> Option<&'static TokenSpriteSpec> {
    let canonical = canonical_2d_token_preset(preset);
    if let Some(exact) = find_exact(canonical, stance) {
        return Some(exact);
    }
    if stance == TokenStanceKind::Prone
        && let Some(kneeling) = find_exact(canonical, TokenStanceKind::Kneeling)
    {
        return Some(kneeling);
    }
    find_exact(canonical, TokenStanceKind::Standing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use satya_schema::TOKEN_FIGURE_PRESETS;
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    #[test]
    fn all_177_token_sprite_variants_exist_and_resolve_stances() {
        assert_eq!(BATTLEMAP_TOKEN_SPRITE_SPECS.len(), 59);
        let files: BTreeSet<&str> = BATTLEMAP_TOKEN_SPRITE_SPECS
            .iter()
            .flat_map(|s| s.variant_files.iter().copied())
            .collect();
        assert_eq!(files.len(), 177);

        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/sprites/tokens");
        for spec in BATTLEMAP_TOKEN_SPRITE_SPECS {
            assert_eq!(spec.variant_files.len(), 3);
            for file in spec.variant_files {
                assert!(file.ends_with(".webp"));
                assert!(
                    root.join(file).is_file(),
                    "missing baked token sprite {file}"
                );
            }
        }

        for meta in TOKEN_FIGURE_PRESETS {
            for stance in TokenStanceKind::ALL {
                let resolved = resolve_token_sprite(meta.preset, stance)
                    .expect("every canonical figure must resolve a sprite");
                assert_eq!(resolved.preset, meta.preset);
            }
        }

        // Entity ID hashing covers all 3 variants and keeps variant index consistent across stances.
        let picked_stand: BTreeSet<&str> = (0..32)
            .map(|i| {
                resolve_token_sprite("soldier_rifle", TokenStanceKind::Standing)
                    .unwrap()
                    .variant_file_for_entity(&format!("tok-squad-{i}"))
            })
            .collect();
        assert_eq!(
            picked_stand.len(),
            3,
            "expected 3 variants: {picked_stand:?}"
        );

        let s_stand = resolve_token_sprite("soldier_rifle", TokenStanceKind::Standing)
            .unwrap()
            .variant_file_for_entity("tok-alpha-7");
        let s_walk = resolve_token_sprite("soldier_rifle", TokenStanceKind::WalkingHolstered)
            .unwrap()
            .variant_file_for_entity("tok-alpha-7");
        let s_tac = resolve_token_sprite("soldier_rifle", TokenStanceKind::TacticalAdvance)
            .unwrap()
            .variant_file_for_entity("tok-alpha-7");
        let s_sprint = resolve_token_sprite("soldier_rifle", TokenStanceKind::Sprinting)
            .unwrap()
            .variant_file_for_entity("tok-alpha-7");
        let s_kneel = resolve_token_sprite("soldier_rifle", TokenStanceKind::Kneeling)
            .unwrap()
            .variant_file_for_entity("tok-alpha-7");
        let stand_suffix = s_stand.trim_start_matches("soldier_rifle_standing");
        assert_eq!(
            stand_suffix,
            s_walk.trim_start_matches("soldier_rifle_walking_holstered")
        );
        assert_eq!(
            stand_suffix,
            s_tac.trim_start_matches("soldier_rifle_tactical_advance")
        );
        assert_eq!(
            stand_suffix,
            s_sprint.trim_start_matches("soldier_rifle_sprinting")
        );
        assert_eq!(
            stand_suffix,
            s_kneel.trim_start_matches("soldier_rifle_crouched")
        );

        assert!(
            resolve_token_sprite("drone_aero", TokenStanceKind::Standing)
                .unwrap()
                .is_airborne
        );
        assert_eq!(
            resolve_token_sprite("drone_quad", TokenStanceKind::Sprinting)
                .unwrap()
                .stance,
            TokenStanceKind::Standing
        );
        assert_eq!(
            resolve_token_sprite("civilian_knife", TokenStanceKind::Prone)
                .unwrap()
                .stance,
            TokenStanceKind::Kneeling
        );
        assert_eq!(
            resolve_token_sprite("operative_light", TokenStanceKind::Standing)
                .unwrap()
                .preset,
            "security_handgun"
        );

        let soldier_stand = resolve_token_sprite("soldier_rifle", TokenStanceKind::Standing).unwrap();
        assert!(soldier_stand.render_w_m < 0.95);
        let civ_stand = resolve_token_sprite("civilian_unarmed", TokenStanceKind::Standing).unwrap();
        assert!(civ_stand.variant_for_entity("civ-test").1 < 0.80);
        let aero = resolve_token_sprite("drone_aero", TokenStanceKind::Standing).unwrap();
        assert!(aero.render_w_m < 0.75);
        let soldier_prone = resolve_token_sprite("soldier_rifle", TokenStanceKind::Prone).unwrap();
        assert!(soldier_prone.render_h_m > 1.90);
    }
}
