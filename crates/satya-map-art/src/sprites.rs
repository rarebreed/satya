//! # Painted Top-Down Battlemap Prop Sprite Registry (`map_2d_art_sprites`)
//!
//! Maps `163` discrete [`PropKind`] placements onto alpha-matted top-down WebP sprites (`3`
//! deterministic visual variants each = `489` assets) served from `/assets/sprites/props/*.webp`
//! when [`BattlemapTextureMode::Painted`] is active. Stretchable modular props tile horizontally
//! across longer runs, while [`BattlemapTextureMode::ProceduralVector`], custom GM `tint_rgb`
//! overrides, terrain ribbons, and overhead canopies fall back cleanly to procedural SVG glyphs.

use std::fmt::Write as _;

use satya_maps_core::map_dressing::prop_spec;
use satya_schema::{MapPropPlacement, PropKind};

use crate::props::battlemap_mix_u64;

/// Base HTTP route prefix mounted by `satya-signaling` for painted prop sprites.
pub const BATTLEMAP_PROP_SPRITE_BASE_URL: &str = "/assets/sprites/props";
/// Query-string cache buster appended to painted prop sprite URLs when sprites are re-baked.
pub const BATTLEMAP_PROP_SPRITE_VERSION: &str = "2";

/// Static catalog entry pairing one [`PropKind`] with its alpha-matted WebP variant files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PropSpriteSpec {
    pub kind: PropKind,
    pub variant_files: &'static [&'static str],
    pub base_w_cells: i32,
    pub base_h_cells: i32,
    pub tile_along_width: bool,
}

macro_rules! prop_sprite_specs {
    ($($kind:ident => $stem:literal $(($w:literal x $h:literal))?);+ $(;)?) => {
        /// Complete `163`-prop × `3`-variant (`489` WebP sprites) registry synchronized with
        /// `src/satya_ml/texture_gen/prop_catalog.py`. Cell dims and tiling derive from
        /// `prop_spec(kind)`, except where the baked WebP tile intentionally uses a custom aspect.
        pub const BATTLEMAP_PROP_SPRITE_SPECS: &[PropSpriteSpec] = &[
            $(PropSpriteSpec {
                kind: PropKind::$kind,
                variant_files: &[
                    concat!($stem, ".webp"),
                    concat!($stem, "_v1.webp"),
                    concat!($stem, "_v2.webp"),
                ],
                base_w_cells: prop_sprite_specs!(@w $kind $($w)?),
                base_h_cells: prop_sprite_specs!(@h $kind $($h)?),
                tile_along_width: prop_spec(PropKind::$kind).stretchable,
            }),+
        ];
    };
    (@w $kind:ident $w:literal) => { $w };
    (@w $kind:ident) => { prop_spec(PropKind::$kind).base_w_cells() };
    (@h $kind:ident $h:literal) => { $h };
    (@h $kind:ident) => { prop_spec(PropKind::$kind).base_h_cells() };
}

prop_sprite_specs! {
    // --- Batch 1: Pilot Clinic & Vault Pack (12) ---
    HospitalBed => "hospital_bed";
    Gurney => "gurney";
    SurgicalTable => "surgical_table";
    ImagingScanner => "imaging_scanner";
    NurseStation => "nurse_station";
    TelemetryMonitor => "telemetry_monitor";
    LinenCart => "linen_cart";
    BiohazardBin => "biohazard_bin";
    CryoComputeCluster => "cryo_compute_cluster";
    BioServerVat => "bio_server_vat";
    DieselGenerator => "diesel_generator";
    UtilityVan => "utility_van";
    // --- Batch 2: Clinic Lobby, Wards, Labs, Vault & Exterior (12) ---
    Cot => "cot";
    LabBench => "lab_bench";
    FumeHood => "fume_hood";
    AirGappedTerminal => "air_gapped_terminal";
    BiometricTurnstile => "biometric_turnstile";
    WaterPurifierKiosk => "water_purifier_kiosk";
    BatteryBankWall => "battery_bank_wall";
    ReclinerChair => "recliner_chair";
    Desk => "desk";
    SteelShelving => "steel_shelving";
    Dumpster => "dumpster";
    AcUnit => "ac_unit";
    // --- Batch 3: Living & Bedroom (16) ---
    Sofa => "sofa";
    Loveseat => "loveseat";
    Armchair => "armchair";
    CoffeeTable => "coffee_table";
    Rug => "rug";
    RunnerRug => "runner_rug";
    RoundRug => "round_rug";
    DiningTable => "dining_table";
    RoundTable => "round_table";
    Bed => "bed";
    SingleBed => "single_bed";
    Bookshelf => "bookshelf";
    Wardrobe => "wardrobe";
    Nightstand => "nightstand";
    Dresser => "dresser";
    TvStand => "tv_stand";
    // --- Batch 4: Kitchen, Bath & Bar (17) ---
    KitchenCounter => "kitchen_counter";
    Stove => "stove";
    Fridge => "fridge";
    // Baked 512x256 modular tile spans 2x1 cells for crisper high-res counter detail.
    BarCounter => "bar_counter" (2 x 1);
    BackBarShelf => "back_bar_shelf";
    BarStool => "bar_stool";
    PoolTable => "pool_table";
    Jukebox => "jukebox";
    Booth => "booth";
    Bathtub => "bathtub";
    Toilet => "toilet";
    BathroomSink => "bathroom_sink";
    ShowerStall => "shower_stall";
    SpaBath => "spa_bath";
    LinenCloset => "linen_closet";
    WasherDryer => "washer_dryer";
    Stereo => "stereo";
    // --- Batch 5: Office, Clutter, Clinical & Vertical Portals (16) ---
    DeskL => "desk_l";
    DeskT => "desk_t";
    DeskLamp => "desk_lamp";
    StandingLamp => "standing_lamp";
    DeskClutter => "desk_clutter";
    FilingCabinet => "filing_cabinet";
    WaterCooler => "water_cooler";
    FireExtinguisher => "fire_extinguisher";
    TrashCan => "trash_can";
    FloorClothes => "floor_clothes";
    FloorToys => "floor_toys";
    MedicalCounter => "medical_counter";
    PrivacyCurtain => "privacy_curtain";
    Stairwell => "stairwell";
    ElevatorCar => "elevator_car";
    ServiceElevator => "service_elevator";
    // --- Batch 6: Lab, Retail & Industrial (18) ---
    SolderingStation => "soldering_station";
    TestBench => "test_bench";
    Printer3dStation => "printer3d_station";
    AirCompressor => "air_compressor";
    CncMill => "cnc_mill";
    ServerRack => "server_rack";
    DisplayRack => "display_rack";
    CheckoutCounter => "checkout_counter";
    MallKiosk => "mall_kiosk";
    ConveyorBelt => "conveyor_belt";
    IndustrialPress => "industrial_press";
    PalletRack => "pallet_rack";
    Forklift => "forklift";
    ShippingContainer => "shipping_container";
    WoodCrate => "wood_crate";
    DrumCluster => "drum_cluster";
    StructuralPillar => "structural_pillar";
    ElevatedCatwalk => "elevated_catwalk";
    // --- Batch 7: Outdoor, Vehicles & Infrastructure (23) ---
    Car => "car";
    JerseyBarrier => "jersey_barrier";
    ParkBench => "park_bench";
    PicnicTable => "picnic_table";
    Planter => "planter";
    PlanterTable => "planter_table";
    CropRow => "crop_row";
    Hedge => "hedge";
    Bush => "bush";
    Boulder => "boulder";
    FallenLog => "fallen_log";
    SmallFountain => "small_fountain";
    MediumFountain => "medium_fountain";
    LargeFountain => "large_fountain";
    BbqGrill => "bbq_grill";
    GardenShed => "garden_shed";
    HotTub => "hot_tub";
    GarbagePile => "garbage_pile";
    StreetDebris => "street_debris";
    BrownstoneStoop => "brownstone_stoop";
    SecurityCameraMast => "security_camera_mast";
    DroneDockPad => "drone_dock_pad";
    HvTransformer => "hv_transformer";
    // --- Batch 8: Cafe, Restaurant & Retail (10) ---
    EspressoCounter => "espresso_counter";
    CommercialPrepTable => "commercial_prep_table";
    CommercialGrillHood => "commercial_grill_hood";
    PatioUmbrellaTable => "patio_umbrella_table";
    BuffetCounter => "buffet_counter";
    RefrigeratedDisplayCase => "refrigerated_display_case";
    ClothingRack => "clothing_rack";
    PharmacyCounter => "pharmacy_counter";
    VendingMachine => "vending_machine";
    AtmKiosk => "atm_kiosk";
    // --- Batch 9: Industrial, Farm & Conservatory (8) ---
    RoboticAssemblyArm => "robotic_assembly_arm";
    ToolChestWorkbench => "tool_chest_workbench";
    CargoPallet => "cargo_pallet";
    ElectricalSwitchgear => "electrical_switchgear";
    Tractor => "tractor";
    HayBaleStack => "hay_bale_stack";
    LivestockTrough => "livestock_trough";
    ConservatorySpecimenIsland => "conservatory_specimen_island";
    // --- Batch 10: Sci-Fi, Office & Streetscape (8) ---
    CommandConsole => "command_console";
    EvaSuitLocker => "eva_suit_locker";
    SciFiCargoPod => "scifi_cargo_pod";
    HullDebris => "hull_debris";
    ConferenceTable => "conference_table";
    CopyMachine => "copy_machine";
    StreetLamp => "street_lamp";
    BusShelter => "bus_shelter";
    // --- Batch 11: Restroom Suites, Restaurants, Pickup Truck & Livestock (17) ---
    Urinal => "urinal";
    ChangingTable => "changing_table";
    SnackVendingMachine => "snack_vending_machine";
    FastFoodCounter => "fast_food_counter";
    SodaFountain => "soda_fountain";
    DriveThruMenuBoard => "drive_thru_menu_board";
    HostStand => "host_stand";
    DeepFryerStation => "deep_fryer_station";
    PickupTruck => "pickup_truck";
    Horse => "horse";
    Cow => "cow";
    Pig => "pig";
    Chicken => "chicken";
    Goat => "goat";
    Dog => "dog";
    Silo => "silo";
    Wheelbarrow => "wheelbarrow";
    // --- Batch 12: Indoor & Bathroom Trash Cans (2) ---
    IndoorTrashCan => "indoor_trash_can";
    BathroomTrashCan => "bathroom_trash_can";
    // --- Batch 13: Urban CQB Stairwell, Fire Escape & Utility Props (4) ---
    SwitchbackStairwell => "switchback_stairwell";
    FireEscapeStairs => "fire_escape_stairs";
    WiringJunctionBox => "wiring_junction_box";
    // Baked 512x256 asset matches 2x1 aspect ratio cleanly on the 2x2m clearance footprint.
    PadTransformer => "pad_transformer" (2 x 1);
}

#[must_use]
fn spec_for_kind(kind: PropKind) -> Option<&'static PropSpriteSpec> {
    BATTLEMAP_PROP_SPRITE_SPECS
        .iter()
        .find(|s| s.kind == kind && !s.variant_files.is_empty())
}

#[must_use]
fn pick_variant(files: &'static [&'static str], seed: u32) -> &'static str {
    let idx = (battlemap_mix_u64(u64::from(seed)) as usize) % files.len();
    files[idx]
}

/// Resolves a single deterministic painted sprite filename for `p` when non-stretched.
#[must_use]
pub fn prop_sprite_asset_for_placement(p: &MapPropPlacement) -> Option<&'static str> {
    if p.tint_rgb.is_some() {
        return None;
    }
    let spec = spec_for_kind(p.kind)?;
    let cat = prop_spec(p.kind);
    let fp = p.footprint_m();
    let actual_aspect = fp.span_w_m / fp.span_h_m.max(0.05);
    let cat_aspect = cat.base_w_cm.max(1) as f32 / cat.base_h_cm.max(1) as f32;
    let ratio = actual_aspect / cat_aspect;
    if !(0.72..=1.38).contains(&ratio) {
        return None;
    }
    Some(pick_variant(spec.variant_files, p.variant_seed))
}

/// Emits one or more (when stretched) `<image>` tags centered at `(0, 0)` across `lw × lh`.
///
/// Returns `false` when the placement should fall back to procedural SVG art.
pub fn push_prop_sprite_for_placement(
    out: &mut String,
    p: &MapPropPlacement,
    lw: f32,
    lh: f32,
) -> bool {
    if p.tint_rgb.is_some() {
        return false;
    }
    let Some(spec) = spec_for_kind(p.kind) else {
        return false;
    };
    let cat = prop_spec(p.kind);
    let fp = p.footprint_m();
    let actual_aspect = fp.span_w_m / fp.span_h_m.max(0.05);
    let cat_aspect = cat.base_w_cm.max(1) as f32 / cat.base_h_cm.max(1) as f32;
    let ratio = actual_aspect / cat_aspect;
    let asset_file = pick_variant(spec.variant_files, p.variant_seed);
    if spec.tile_along_width {
        let tile_w_m = (spec.base_w_cells as f32).max(cat.base_w_cm as f32 / 100.0);
        let width_mult = fp.span_w_m / tile_w_m;
        if width_mult > 1.55 {
            let tiles = width_mult.round().clamp(2.0, 12.0) as usize;
            let seg_w = lw / tiles as f32;
            for i in 0..tiles {
                let x = -lw * 0.5 + i as f32 * seg_w;
                push_prop_sprite_image_at(out, asset_file, x, -lh * 0.5, seg_w, lh, "none");
            }
            return true;
        }
        push_prop_sprite_image_at(out, asset_file, -lw * 0.5, -lh * 0.5, lw, lh, "none");
        return true;
    }
    if (0.72..=1.38).contains(&ratio) {
        let sprite_aspect = spec.base_w_cells as f32 / spec.base_h_cells as f32;
        let preserve = if (actual_aspect / sprite_aspect - 1.0).abs() <= 0.08 {
            "xMidYMid meet"
        } else {
            "none"
        };
        push_prop_sprite_image_at(out, asset_file, -lw * 0.5, -lh * 0.5, lw, lh, preserve);
        return true;
    }
    false
}

fn push_prop_sprite_image_at(
    out: &mut String,
    asset_file: &str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    preserve: &str,
) {
    let _ = write!(
        out,
        r#"<image href="{BATTLEMAP_PROP_SPRITE_BASE_URL}/{asset_file}?v={BATTLEMAP_PROP_SPRITE_VERSION}" x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" preserveAspectRatio="{preserve}"/>"#,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::furniture::push_furniture_glyph_with_mode;
    use crate::textures::BattlemapTextureMode;
    use satya_maps::map_dressing::make_prop;
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    #[test]
    fn all_163_prop_sprite_variants_exist_and_toggle_with_texture_mode() {
        assert_eq!(BATTLEMAP_PROP_SPRITE_SPECS.len(), 163);
        let kinds: BTreeSet<u16> = BATTLEMAP_PROP_SPRITE_SPECS
            .iter()
            .map(|s| s.kind as u16)
            .collect();
        let files: BTreeSet<&str> = BATTLEMAP_PROP_SPRITE_SPECS
            .iter()
            .flat_map(|s| s.variant_files.iter().copied())
            .collect();
        assert_eq!(kinds.len(), 163);
        assert_eq!(files.len(), 489);

        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/sprites/props");
        for spec in BATTLEMAP_PROP_SPRITE_SPECS {
            assert_eq!(spec.variant_files.len(), 3);
            for file in spec.variant_files {
                assert!(file.ends_with(".webp"));
                assert!(
                    root.join(file).is_file(),
                    "missing baked prop sprite {file}"
                );
            }
        }

        for kind in [
            PropKind::HospitalBed,
            PropKind::Cot,
            PropKind::Sofa,
            PropKind::Car,
            PropKind::Forklift,
            PropKind::EspressoCounter,
            PropKind::Tractor,
            PropKind::CommandConsole,
        ] {
            let picked: BTreeSet<&str> = (0..32_u32)
                .filter_map(|seed| {
                    prop_sprite_asset_for_placement(&make_prop(kind, 4, 4, 90, None, seed))
                })
                .collect();
            assert_eq!(
                picked.len(),
                3,
                "expected 3 variants for {kind:?}: {picked:?}"
            );
        }

        // Stretched modular props tile across their run.
        let counter_run = make_prop(PropKind::MedicalCounter, 4, 4, 0, Some(3), 5);
        let mut run_svg = String::new();
        push_furniture_glyph_with_mode(
            &mut run_svg,
            &counter_run,
            64.0,
            BattlemapTextureMode::Painted,
        );
        assert_eq!(run_svg.matches("<image ").count(), 3);
        assert!(run_svg.contains("medical_counter"));

        let bed = make_prop(PropKind::HospitalBed, 4, 4, 90, None, 1);
        let mut painted = String::new();
        push_furniture_glyph_with_mode(&mut painted, &bed, 64.0, BattlemapTextureMode::Painted);
        assert!(painted.contains("/assets/sprites/props/hospital_bed"));
        assert_eq!(
            painted.matches("<g ").count(),
            painted.matches("</g>").count()
        );

        for (kind, needle) in [
            (PropKind::Cow, "/assets/sprites/props/cow"),
            (PropKind::Horse, "/assets/sprites/props/horse"),
            (
                PropKind::FastFoodCounter,
                "/assets/sprites/props/fast_food_counter",
            ),
            (PropKind::Silo, "/assets/sprites/props/silo"),
            (
                PropKind::IndoorTrashCan,
                "/assets/sprites/props/indoor_trash_can",
            ),
            (
                PropKind::BathroomTrashCan,
                "/assets/sprites/props/bathroom_trash_can",
            ),
            (
                PropKind::SwitchbackStairwell,
                "/assets/sprites/props/switchback_stairwell",
            ),
            (
                PropKind::FireEscapeStairs,
                "/assets/sprites/props/fire_escape_stairs",
            ),
            (
                PropKind::WiringJunctionBox,
                "/assets/sprites/props/wiring_junction_box",
            ),
            (
                PropKind::PadTransformer,
                "/assets/sprites/props/pad_transformer",
            ),
        ] {
            let prop = make_prop(kind, 4, 4, 0, None, 3);
            let mut svg = String::new();
            push_furniture_glyph_with_mode(&mut svg, &prop, 64.0, BattlemapTextureMode::Painted);
            assert!(svg.contains(needle), "expected sprite for {kind:?}: {svg}");
        }

        // Verify every registered prop sprite renders an <image> at its canonical footprint.
        for spec in BATTLEMAP_PROP_SPRITE_SPECS {
            let p = make_prop(spec.kind, 4, 4, 0, None, 1);
            let mut svg = String::new();
            push_furniture_glyph_with_mode(&mut svg, &p, 64.0, BattlemapTextureMode::Painted);
            assert!(
                svg.contains("/assets/sprites/props/"),
                "canonical {:?} fell back instead of rendering sprite: {svg}",
                spec.kind
            );
        }

        // Verify TrashCan > IndoorTrashCan > BathroomTrashCan and metric counter/stool dimensions at 64 px/m.
        for (kind, expected_w, expected_h) in [
            (PropKind::TrashCan, r#"width="35.8""#, r#"height="35.8""#),
            (
                PropKind::IndoorTrashCan,
                r#"width="25.6""#,
                r#"height="25.6""#,
            ),
            (
                PropKind::BathroomTrashCan,
                r#"width="17.9""#,
                r#"height="17.9""#,
            ),
            (PropKind::BarStool, r#"width="28.2""#, r#"height="28.2""#),
            (
                PropKind::KitchenCounter,
                r#"width="64.0""#,
                r#"height="41.0""#,
            ),
            (PropKind::Stove, r#"width="49.9""#, r#"height="42.2""#),
            (
                PropKind::RoundTable,
                r#"width="105.0""#,
                r#"height="53.8""#,
            ),
        ] {
            let prop = make_prop(kind, 4, 4, 0, None, 1);
            let mut svg = String::new();
            push_furniture_glyph_with_mode(&mut svg, &prop, 64.0, BattlemapTextureMode::Painted);
            assert!(
                svg.contains(expected_w) && svg.contains(expected_h),
                "expected {expected_w} {expected_h} for {kind:?}: {svg}"
            );
        }

        let bar3 = make_prop(PropKind::BarCounter, 4, 4, 0, Some(3), 2);
        let mut bar3_svg = String::new();
        push_furniture_glyph_with_mode(&mut bar3_svg, &bar3, 64.0, BattlemapTextureMode::Painted);
        assert_eq!(bar3_svg.matches("<image ").count(), 1);
        assert!(bar3_svg.contains(r#"width="192.0""#) && bar3_svg.contains(r#"height="42.2""#));

        let bar6 = make_prop(PropKind::BarCounter, 4, 4, 0, Some(6), 2);
        let mut bar6_svg = String::new();
        push_furniture_glyph_with_mode(&mut bar6_svg, &bar6, 64.0, BattlemapTextureMode::Painted);
        assert_eq!(bar6_svg.matches("<image ").count(), 3);

        let mut vector = String::new();
        push_furniture_glyph_with_mode(
            &mut vector,
            &bed,
            64.0,
            BattlemapTextureMode::ProceduralVector,
        );
        assert!(!vector.contains("/assets/sprites/props/"));
        assert_eq!(
            vector.matches("<g ").count(),
            vector.matches("</g>").count()
        );

        let mut tinted_bed = bed;
        tinted_bed.tint_rgb = Some([200, 120, 120]);
        assert!(prop_sprite_asset_for_placement(&tinted_bed).is_none());
    }
}
