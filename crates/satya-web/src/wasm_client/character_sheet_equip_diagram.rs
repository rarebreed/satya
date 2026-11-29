//! Interactive Front + Side Profile Equipment Carry Figure, Hover Pop-Up Cards,
//! and Pinned Carry Location Inspector for Character Sheet Section 3.
//!
//! Pure HTML/SVG formatters and host-testable location-routing helpers backed directly by
//! `satya_engine` carry slots, load-bearing rigs, and `LoadoutCarrySummary`.

use std::collections::BTreeMap;

use crate::wasm_client::character_sheet::{
    CarryPlacementState, CharacterSheetState, lookup_firearm_preset,
};
use crate::wasm_client::dom::{escape_html, escape_js_single_quoted_attr};
use satya_engine::{
    ArmorProfileId, CarrySlotKind, CodedEnum, ContainerLoadSummary, DroneControlLinkMode,
    LoadBearingCategory, LoadBearingRigId, MeleeWeaponId, evaluate_item_carry_access,
    lookup_field_gear_carry_defaults,
};

/// Canonical body-zone order for UI chips, inspector summaries, and diagram lookup.
pub const BODY_ZONE_SPECS: [(&str, &str, &str, &str); 8] = [
    (
        "head",
        "Head, Face & Neck",
        "Head",
        "No helmets, optics, eyewear, or throat-mics worn on head/neck.",
    ),
    (
        "shoulders",
        "Shoulders & Slings",
        "Shoulders",
        "No slung long guns, two-point/single-point slings, or shoulder holsters.",
    ),
    (
        "chest",
        "Chest, Torso & Plate Rig",
        "Chest / Rig",
        "No armor vests, chest rigs, MOLLE pouches, or jacket-pocket items.",
    ),
    (
        "hands",
        "Hands & Wrists",
        "Hands",
        "No ready items in hands or wrist-worn gear.",
    ),
    (
        "waist",
        "Waist, Belt & Hip Holsters",
        "Waist / Belt",
        "No belt holsters, IWB appendix carry, war-belt pouches, or trouser front pocket EDC.",
    ),
    (
        "thighs",
        "Thighs, Drop-Leg & Cargo Pockets",
        "Thighs",
        "No drop-leg thigh holsters or cargo thigh-pocket gear.",
    ),
    (
        "ankles",
        "Ankles & Boots",
        "Ankles / Boot",
        "No ankle-cuff holsters or hidden boot/stash pocket items.",
    ),
    (
        "back",
        "Back & Small of Back",
        "Back / SOB",
        "No back-scabbarded blades, small-of-back holsters, or back-mounted rigs.",
    ),
];

/// One physical item rendered on a body zone or inside a container on the carry diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct EquipDiagramItem {
    pub item_key: String,
    pub name: String,
    pub category: &'static str,
    pub subtitle: String,
    pub quantity: u32,
    pub total_mass_kg: f64,
    pub slot: CarrySlotKind,
    pub container: Option<LoadBearingRigId>,
    pub access_ticks: i32,
    pub access_seconds: f64,
    pub is_overt: bool,
    pub concealment_label: &'static str,
    pub spot_delta_ext: i32,
}

/// One load-bearing rig, holster, sling, or belt mounted on a body zone.
#[derive(Debug, Clone, PartialEq)]
pub struct EquipWornRigEntry {
    pub rig_id: LoadBearingRigId,
    pub empty_mass_kg: f64,
    pub quick_release_ticks: i32,
    pub is_overt: bool,
}

/// Aggregated equipment summary for one clickable/hoverable body zone or container hotspot.
#[derive(Debug, Clone, PartialEq)]
pub struct EquipHotspotSummary {
    pub key: String,
    pub label: String,
    pub short_label: String,
    pub empty_hint: String,
    pub is_container: bool,
    pub container_rig: Option<LoadBearingRigId>,
    pub container_summary: Option<ContainerLoadSummary>,
    pub worn_rigs: Vec<EquipWornRigEntry>,
    pub items: Vec<EquipDiagramItem>,
    pub total_mass_kg: f64,
    pub has_overt: bool,
    pub overloaded: bool,
}

impl EquipHotspotSummary {
    fn new_body(key: &str, label: &str, short_label: &str, empty_hint: &str) -> Self {
        Self {
            key: key.to_string(),
            label: label.to_string(),
            short_label: short_label.to_string(),
            empty_hint: empty_hint.to_string(),
            is_container: false,
            container_rig: None,
            container_summary: None,
            worn_rigs: Vec::new(),
            items: Vec::new(),
            total_mass_kg: 0.0,
            has_overt: false,
            overloaded: false,
        }
    }

    /// Returns `true` when this hotspot carries at least one physical item or mounted rig.
    #[must_use]
    pub fn is_occupied(&self) -> bool {
        !self.items.is_empty() || !self.worn_rigs.is_empty()
    }
}

/// Complete diagram model linking all 8 body zones and all equipped pack/bag containers.
#[derive(Debug, Clone, PartialEq)]
pub struct EquipLoadoutDiagramModel {
    pub body_zones: BTreeMap<String, EquipHotspotSummary>,
    pub containers: Vec<EquipHotspotSummary>,
}

impl EquipLoadoutDiagramModel {
    /// Looks up either a body-zone hotspot or a container hotspot by key.
    #[must_use]
    pub fn hotspot(&self, key: &str) -> Option<&EquipHotspotSummary> {
        self.body_zones
            .get(key)
            .or_else(|| self.containers.iter().find(|c| c.key == key))
    }
}

/// Resolves the active [`CarryPlacementState`] for an equipped firearm, matching Section 3B defaults.
#[must_use]
pub fn resolve_ranged_placement(
    sheet: &CharacterSheetState,
    ranged_id: &str,
    overall_length_cm: f64,
) -> CarryPlacementState {
    let key = format!("ranged:{ranged_id}");
    let def_slot = if overall_length_cm <= 28.0 {
        CarrySlotKind::HolsterOwbHipBelt
    } else {
        CarrySlotKind::TwoPointTacticalSling
    };
    sheet
        .carry_placements
        .get(&key)
        .cloned()
        .unwrap_or_else(|| CarryPlacementState::new(def_slot, None))
}

/// Resolves the active [`CarryPlacementState`] for an equipped melee weapon, matching Section 3C defaults.
#[must_use]
pub fn resolve_melee_placement(
    sheet: &CharacterSheetState,
    mw_id: MeleeWeaponId,
) -> CarryPlacementState {
    let key = format!("melee:{}", mw_id as usize);
    let mass_kg = mw_id.mass_kg();
    let def_slot = if mass_kg <= 0.01 {
        CarrySlotKind::WornOnBodyOrHead
    } else if mass_kg <= 0.6 {
        CarrySlotKind::DutyBeltPouchOrClip
    } else {
        CarrySlotKind::BackScabbardOrSling
    };
    sheet
        .carry_placements
        .get(&key)
        .cloned()
        .unwrap_or_else(|| CarryPlacementState::new(def_slot, None))
}

/// Resolves the active [`CarryPlacementState`] for an equipped armor profile, matching Section 3D defaults.
#[must_use]
pub fn resolve_armor_placement(
    sheet: &CharacterSheetState,
    ar_id: ArmorProfileId,
) -> CarryPlacementState {
    let key = format!("armor:{}", ar_id as usize);
    sheet
        .carry_placements
        .get(&key)
        .cloned()
        .unwrap_or_else(|| CarryPlacementState::new(CarrySlotKind::WornOnBodyOrHead, None))
}

/// Resolves defaults `(length_cm, link_mode, placement)` for an equipped field gear item, matching Section 3E.
#[must_use]
pub fn resolve_gear_placement(
    sheet: &CharacterSheetState,
    gear_id: &str,
) -> (f64, Option<DroneControlLinkMode>, CarryPlacementState) {
    let key = format!("gear:{gear_id}");
    let (def_len, def_slot, link_mode) = lookup_field_gear_carry_defaults(gear_id);
    let placement = sheet
        .carry_placements
        .get(&key)
        .cloned()
        .unwrap_or_else(|| CarryPlacementState::new(def_slot, None));
    (def_len, link_mode, placement)
}

/// Resolves the active [`CarryPlacementState`] for a custom item, matching Section 3E defaults.
#[must_use]
pub fn resolve_custom_placement(
    sheet: &CharacterSheetState,
    custom_id: &str,
) -> CarryPlacementState {
    let key = format!("custom:{custom_id}");
    sheet
        .carry_placements
        .get(&key)
        .cloned()
        .unwrap_or_else(|| CarryPlacementState::new(CarrySlotKind::CargoPantPocket, None))
}

/// Maps any [`LoadBearingRigId`] to its body-zone hotspot key (or `"pack"` for `BackpackOrBag`).
#[must_use]
pub const fn rig_body_zone_key(rig: LoadBearingRigId) -> &'static str {
    match rig {
        LoadBearingRigId::DropLegThighHolsterRig => "thighs",
        LoadBearingRigId::ConcealedIwbKydexHolster | LoadBearingRigId::TacticalWarBeltMolle => {
            "waist"
        }
        LoadBearingRigId::UnderarmShoulderHolsterRig
        | LoadBearingRigId::QuickAdjustTwoPointSling => "shoulders",
        LoadBearingRigId::MicroChestRigAmmoCarrier
        | LoadBearingRigId::HeavyPlceWebbingAmmoHarness
        | LoadBearingRigId::ShotgunBandolierAndAmmoBelt
        | LoadBearingRigId::LowProfileSlickPlateCarrierRig
        | LoadBearingRigId::ModularMolleArmorPlateRig => "chest",
        LoadBearingRigId::SlingCrossbodyPack12L
        | LoadBearingRigId::UrbanCommuterDaypack20L
        | LoadBearingRigId::ClamshellAssaultPack28L
        | LoadBearingRigId::TopLoadingRucksack55L
        | LoadBearingRigId::DuffleGrabBag45L
        | LoadBearingRigId::HardShellPelicanCase35L => "pack",
    }
}

/// Returns the hotspot key used by a rig entry in Section 3A (`"pack:<CODE>"` or body zone key).
#[must_use]
pub fn rig_hotspot_key(rig: LoadBearingRigId) -> String {
    if rig.spec().category == LoadBearingCategory::BackpackOrBag {
        format!("pack:{}", rig.code())
    } else {
        rig_body_zone_key(rig).to_string()
    }
}

/// Maps worn field/head/back/wrist gear onto the appropriate body zone when `slot == WornOnBodyOrHead`.
#[must_use]
pub fn worn_gear_body_zone_key(id: &str, name: &str) -> &'static str {
    let id_l = id.to_ascii_lowercase();
    let name_l = name.to_ascii_lowercase();
    if id_l.starts_with("smart_glasses_")
        || id_l.starts_with("nvg_")
        || id_l.starts_with("headlamp_")
        || id_l.starts_with("comms_subvocal_")
        || [
            "helmet",
            "glasses",
            "goggle",
            "visor",
            "headlamp",
            "earpiece",
            "subvocal",
            "mask",
            "respirator",
        ]
        .iter()
        .any(|kw| id_l.contains(kw) || name_l.contains(kw))
    {
        return "head";
    }
    if id_l == "eva_mag_thruster_pack" || id_l.contains("thruster") || name_l.contains("jetpack") {
        return "back";
    }
    if id_l == "edc_watch_analog_field"
        || ["watch", "wrist", "glove"]
            .iter()
            .any(|kw| id_l.contains(kw) || name_l.contains(kw))
    {
        return "hands";
    }
    "chest"
}

/// Maps worn [`ArmorProfileId`] items onto `"head"` (helmet) or `"chest"` (torso/full-body suits).
#[must_use]
pub const fn worn_armor_body_zone_key(ar_id: ArmorProfileId) -> &'static str {
    match ar_id {
        ArmorProfileId::BallisticCombatHelmetVisor => "head",
        _ => "chest",
    }
}

/// Exhaustively maps any carried item's `(slot, container)` onto a body-zone or pack hotspot key.
#[must_use]
pub fn resolve_item_hotspot_key(
    slot: CarrySlotKind,
    container: Option<LoadBearingRigId>,
    worn_zone_hint: &'static str,
    first_pack_rig: Option<LoadBearingRigId>,
) -> String {
    if let Some(rig) = container
        && rig.spec().category == LoadBearingCategory::BackpackOrBag
    {
        return format!("pack:{}", rig.code());
    }
    if slot.is_pack_slot() {
        return match first_pack_rig {
            Some(pack) => format!("pack:{}", pack.code()),
            None => "pack:UNASSIGNED".to_string(),
        };
    }
    match slot {
        CarrySlotKind::InHandsReady => "hands",
        CarrySlotKind::SinglePointBungeeSling
        | CarrySlotKind::TwoPointTacticalSling
        | CarrySlotKind::HolsterShoulderRig => "shoulders",
        CarrySlotKind::BackScabbardOrSling | CarrySlotKind::HolsterIwbHipSmallOfBack => "back",
        CarrySlotKind::HolsterChestPlateMount
        | CarrySlotKind::ChestRigMagOrAdminPouch
        | CarrySlotKind::PlateCarrierMollePouch
        | CarrySlotKind::BandolierOrAmmoCarrier
        | CarrySlotKind::JacketOrShirtPocket => "chest",
        CarrySlotKind::HolsterOwbHipBelt
        | CarrySlotKind::HolsterIwbAppendix
        | CarrySlotKind::DutyBeltPouchOrClip
        | CarrySlotKind::TrouserFrontPocket => "waist",
        CarrySlotKind::HolsterDropLegThigh | CarrySlotKind::CargoPantPocket => "thighs",
        CarrySlotKind::HolsterAnkleCuff | CarrySlotKind::HiddenStashOrBootPocket => "ankles",
        CarrySlotKind::WornOnBodyOrHead => worn_zone_hint,
        CarrySlotKind::PackExternalQuickPocket
        | CarrySlotKind::PackQuickAdminPocket
        | CarrySlotKind::PackMainCompartment
        | CarrySlotKind::PackDeepBuried => "pack:UNASSIGNED",
    }
    .to_string()
}

fn pack_compartment_order(slot: CarrySlotKind) -> u8 {
    match slot {
        CarrySlotKind::PackExternalQuickPocket => 0,
        CarrySlotKind::PackQuickAdminPocket => 1,
        CarrySlotKind::PackMainCompartment => 2,
        CarrySlotKind::PackDeepBuried => 3,
        _ => 4,
    }
}

fn compartment_heading(slot: CarrySlotKind) -> &'static str {
    match slot {
        CarrySlotKind::PackExternalQuickPocket => "External Quick / Side",
        CarrySlotKind::PackQuickAdminPocket => "Admin / Organizer",
        CarrySlotKind::PackMainCompartment => "Main Compartment",
        CarrySlotKind::PackDeepBuried => "Deep / Bottom-Buried",
        _ => "Attached / Pocket",
    }
}

fn short_slot_label(slot: CarrySlotKind) -> &'static str {
    match slot {
        CarrySlotKind::InHandsReady => "In Hands",
        CarrySlotKind::SinglePointBungeeSling => "1-Pt Sling",
        CarrySlotKind::TwoPointTacticalSling => "2-Pt Sling",
        CarrySlotKind::BackScabbardOrSling => "Back Scabbard",
        CarrySlotKind::HolsterDropLegThigh => "Drop-Leg Holster",
        CarrySlotKind::HolsterOwbHipBelt => "OWB Belt Holster",
        CarrySlotKind::HolsterChestPlateMount => "Chest Holster",
        CarrySlotKind::HolsterIwbAppendix => "IWB Appendix",
        CarrySlotKind::HolsterShoulderRig => "Shoulder Holster",
        CarrySlotKind::HolsterIwbHipSmallOfBack => "IWB Small-of-Back",
        CarrySlotKind::HolsterAnkleCuff => "Ankle Holster",
        CarrySlotKind::WornOnBodyOrHead => "Worn",
        CarrySlotKind::JacketOrShirtPocket => "Jacket Pocket",
        CarrySlotKind::TrouserFrontPocket => "Trouser Pocket",
        CarrySlotKind::CargoPantPocket => "Cargo Pocket",
        CarrySlotKind::HiddenStashOrBootPocket => "Boot / Stash",
        CarrySlotKind::DutyBeltPouchOrClip => "Duty Belt Pouch",
        CarrySlotKind::ChestRigMagOrAdminPouch => "Chest Rig Pouch",
        CarrySlotKind::PlateCarrierMollePouch => "MOLLE Pouch",
        CarrySlotKind::BandolierOrAmmoCarrier => "Bandolier",
        CarrySlotKind::PackExternalQuickPocket => "External Quick",
        CarrySlotKind::PackQuickAdminPocket => "Admin Pocket",
        CarrySlotKind::PackMainCompartment => "Main Compartment",
        CarrySlotKind::PackDeepBuried => "Deep Buried",
    }
}

fn short_pack_diagram_title(rig: LoadBearingRigId) -> &'static str {
    match rig {
        LoadBearingRigId::SlingCrossbodyPack12L => "COURIER SLING 12L",
        LoadBearingRigId::UrbanCommuterDaypack20L => "COMMUTER 20L",
        LoadBearingRigId::ClamshellAssaultPack28L => "ASSAULT 28L",
        LoadBearingRigId::TopLoadingRucksack55L => "RUCKSACK 55L",
        LoadBearingRigId::DuffleGrabBag45L => "DUFFEL 45L",
        LoadBearingRigId::HardShellPelicanCase35L => "PELICAN 35L",
        _ => rig.label(),
    }
}

fn is_side_carried_bag(rig: LoadBearingRigId) -> bool {
    matches!(
        rig,
        LoadBearingRigId::DuffleGrabBag45L | LoadBearingRigId::HardShellPelicanCase35L
    )
}

/// Returns the first equipped backpack/bag container for fallback pack-slot assignment.
#[must_use]
pub fn first_equipped_pack_rig(sheet: &CharacterSheetState) -> Option<LoadBearingRigId> {
    sheet
        .load_bearing_rigs
        .iter()
        .copied()
        .find(|r| r.spec().category == LoadBearingCategory::BackpackOrBag)
}

/// Aggregates all equipped rigs, firearms, melee weapons, armor, field gear, and custom items
/// into the canonical Front + Side Profile diagram model.
#[must_use]
pub fn build_equip_diagram_model(sheet: &CharacterSheetState) -> EquipLoadoutDiagramModel {
    let summary = sheet.compute_loadout_summary();
    let first_pack = first_equipped_pack_rig(sheet);

    let mut body_zones: BTreeMap<String, EquipHotspotSummary> = BTreeMap::new();
    for &(key, label, short_label, empty_hint) in &BODY_ZONE_SPECS {
        body_zones.insert(
            key.to_string(),
            EquipHotspotSummary::new_body(key, label, short_label, empty_hint),
        );
    }

    let mut containers: Vec<EquipHotspotSummary> = Vec::new();
    for &rig in &sheet.load_bearing_rigs {
        let spec = rig.spec();
        if spec.category == LoadBearingCategory::BackpackOrBag {
            let cs = summary
                .containers
                .iter()
                .find(|c| c.rig_id == rig)
                .cloned();
            let total_mass = cs.as_ref().map_or(spec.empty_mass_kg, |c| c.total_mass_kg);
            let overloaded = cs.as_ref().is_some_and(|c| c.overloaded);
            containers.push(EquipHotspotSummary {
                key: format!("pack:{}", rig.code()),
                label: rig.label().to_string(),
                short_label: short_pack_diagram_title(rig).to_string(),
                empty_hint: "Container is empty — assign items to Pack compartments to stow here."
                    .to_string(),
                is_container: true,
                container_rig: Some(rig),
                container_summary: cs,
                worn_rigs: Vec::new(),
                items: Vec::new(),
                total_mass_kg: total_mass,
                has_overt: spec.is_overt_impossible_to_conceal,
                overloaded,
            });
        } else {
            let zkey = rig_body_zone_key(rig);
            if let Some(zone) = body_zones.get_mut(zkey) {
                zone.worn_rigs.push(EquipWornRigEntry {
                    rig_id: rig,
                    empty_mass_kg: spec.empty_mass_kg,
                    quick_release_ticks: spec.quick_release_ticks,
                    is_overt: spec.is_overt_impossible_to_conceal,
                });
                zone.total_mass_kg += spec.empty_mass_kg;
                zone.has_overt |= spec.is_overt_impossible_to_conceal;
            }
        }
    }

    let mut unassigned_pack = EquipHotspotSummary {
        key: "pack:UNASSIGNED".to_string(),
        label: "Unassigned Pack / Bag Stowage".to_string(),
        short_label: "UNASSIGNED PACK".to_string(),
        empty_hint: "Equip a backpack or bag in 3A to assign these pack-slotted items.".to_string(),
        is_container: true,
        container_rig: None,
        container_summary: None,
        worn_rigs: Vec::new(),
        items: Vec::new(),
        total_mass_kg: 0.0,
        has_overt: false,
        overloaded: false,
    };

    let mut push_item = |target_key: String, item: EquipDiagramItem| {
        if let Some(c) = containers.iter_mut().find(|c| c.key == target_key) {
            c.has_overt |= item.is_overt;
            c.items.push(item);
        } else if target_key == "pack:UNASSIGNED" {
            unassigned_pack.total_mass_kg += item.total_mass_kg;
            unassigned_pack.has_overt |= item.is_overt;
            unassigned_pack.items.push(item);
        } else if let Some(z) = body_zones.get_mut(&target_key) {
            z.total_mass_kg += item.total_mass_kg;
            z.has_overt |= item.is_overt;
            z.items.push(item);
        }
    };

    for r_id in &sheet.equipped_ranged_ids {
        if let Some(spec) = lookup_firearm_preset(r_id) {
            let placement = resolve_ranged_placement(sheet, r_id, spec.overall_length_cm);
            let qty = placement.quantity.max(1);
            let total_mass_kg = spec.loaded_weight_kg * f64::from(qty);
            let assess = evaluate_item_carry_access(
                placement.slot,
                placement.container,
                spec.overall_length_cm,
                spec.loaded_weight_kg,
            );
            let target = resolve_item_hotspot_key(
                placement.slot,
                placement.container,
                "chest",
                first_pack,
            );
            push_item(
                target,
                EquipDiagramItem {
                    item_key: format!("ranged:{r_id}"),
                    name: spec.name.to_string(),
                    category: "Firearm",
                    subtitle: format!("{} · {:.0}cm", spec.ammo.name, spec.overall_length_cm),
                    quantity: qty,
                    total_mass_kg,
                    slot: placement.slot,
                    container: placement.container,
                    access_ticks: assess.access_ticks,
                    access_seconds: assess.access_seconds,
                    is_overt: assess.is_overt_impossible_to_conceal,
                    concealment_label: assess.concealment_label,
                    spot_delta_ext: assess.spot_delta_ext,
                },
            );
        }
    }

    for &mw_id in &sheet.equipped_melee {
        let mass_kg = mw_id.mass_kg();
        if mass_kg <= 0.01 {
            continue;
        }
        let spec = mw_id.spec();
        let placement = resolve_melee_placement(sheet, mw_id);
        let qty = placement.quantity.max(1);
        let total_mass_kg = mass_kg * f64::from(qty);
        let len_cm = if mass_kg > 1.0 { 75.0 } else { 24.0 };
        let assess =
            evaluate_item_carry_access(placement.slot, placement.container, len_cm, mass_kg);
        let target =
            resolve_item_hotspot_key(placement.slot, placement.container, "waist", first_pack);
        push_item(
            target,
            EquipDiagramItem {
                item_key: format!("melee:{}", mw_id as usize),
                name: spec.name.to_string(),
                category: "Melee",
                subtitle: format!("Reach {}-{} · {}t", spec.min_reach, spec.max_reach, spec.base_tc),
                quantity: qty,
                total_mass_kg,
                slot: placement.slot,
                container: placement.container,
                access_ticks: assess.access_ticks,
                access_seconds: assess.access_seconds,
                is_overt: assess.is_overt_impossible_to_conceal,
                concealment_label: assess.concealment_label,
                spot_delta_ext: assess.spot_delta_ext,
            },
        );
    }

    for &ar_id in &sheet.equipped_armor {
        let spec = ar_id.spec();
        let placement = resolve_armor_placement(sheet, ar_id);
        let assess = evaluate_item_carry_access(
            placement.slot,
            placement.container,
            45.0,
            spec.weight_kg,
        );
        let worn_hint = worn_armor_body_zone_key(ar_id);
        let target =
            resolve_item_hotspot_key(placement.slot, placement.container, worn_hint, first_pack);
        push_item(
            target,
            EquipDiagramItem {
                item_key: format!("armor:{}", ar_id as usize),
                name: spec.name.to_string(),
                category: "Armor",
                subtitle: format!(
                    "PR {} / BTD {} · {}",
                    spec.pr_ballistic, spec.blunt_trauma_dampening_btd, spec.encumbered_zones
                ),
                quantity: 1,
                total_mass_kg: spec.weight_kg,
                slot: placement.slot,
                container: placement.container,
                access_ticks: assess.access_ticks,
                access_seconds: assess.access_seconds,
                is_overt: assess.is_overt_impossible_to_conceal,
                concealment_label: assess.concealment_label,
                spot_delta_ext: assess.spot_delta_ext,
            },
        );
    }

    for g in &sheet.field_gear {
        let (def_len, _, placement) = resolve_gear_placement(sheet, &g.id);
        let qty = placement.quantity.max(1);
        let total_mass_kg = g.mass_kg * f64::from(qty);
        let assess =
            evaluate_item_carry_access(placement.slot, placement.container, def_len, g.mass_kg);
        let worn_hint = worn_gear_body_zone_key(&g.id, &g.name);
        let target =
            resolve_item_hotspot_key(placement.slot, placement.container, worn_hint, first_pack);
        push_item(
            target,
            EquipDiagramItem {
                item_key: format!("gear:{}", g.id),
                name: g.name.clone(),
                category: "Gear",
                subtitle: if g.tool_mod != 0 {
                    format!("{} · {:+} Δ_tool", g.category, g.tool_mod)
                } else {
                    g.category.clone()
                },
                quantity: qty,
                total_mass_kg,
                slot: placement.slot,
                container: placement.container,
                access_ticks: assess.access_ticks,
                access_seconds: assess.access_seconds,
                is_overt: assess.is_overt_impossible_to_conceal,
                concealment_label: assess.concealment_label,
                spot_delta_ext: assess.spot_delta_ext,
            },
        );
    }

    for c_item in &sheet.custom_items {
        let placement = resolve_custom_placement(sheet, &c_item.id);
        let qty = placement.quantity.max(1);
        let total_mass_kg = c_item.unit_mass_kg * f64::from(qty);
        let assess = evaluate_item_carry_access(
            placement.slot,
            placement.container,
            c_item.length_cm,
            c_item.unit_mass_kg,
        );
        let target =
            resolve_item_hotspot_key(placement.slot, placement.container, "waist", first_pack);
        push_item(
            target,
            EquipDiagramItem {
                item_key: format!("custom:{}", c_item.id),
                name: c_item.name.clone(),
                category: "Custom",
                subtitle: if c_item.notes.is_empty() {
                    "Custom Carried Item".to_string()
                } else {
                    c_item.notes.clone()
                },
                quantity: qty,
                total_mass_kg,
                slot: placement.slot,
                container: placement.container,
                access_ticks: assess.access_ticks,
                access_seconds: assess.access_seconds,
                is_overt: assess.is_overt_impossible_to_conceal,
                concealment_label: assess.concealment_label,
                spot_delta_ext: assess.spot_delta_ext,
            },
        );
    }

    if !unassigned_pack.items.is_empty() {
        containers.push(unassigned_pack);
    }

    for z in body_zones.values_mut() {
        z.items.sort_by(|a, b| {
            a.access_ticks
                .cmp(&b.access_ticks)
                .then_with(|| b.total_mass_kg.total_cmp(&a.total_mass_kg))
                .then_with(|| a.name.cmp(&b.name))
        });
    }
    for c in &mut containers {
        c.items.sort_by(|a, b| {
            pack_compartment_order(a.slot)
                .cmp(&pack_compartment_order(b.slot))
                .then_with(|| b.total_mass_kg.total_cmp(&a.total_mass_kg))
                .then_with(|| a.name.cmp(&b.name))
        });
    }

    EquipLoadoutDiagramModel {
        body_zones,
        containers,
    }
}

fn hotspot_colors(h: Option<&EquipHotspotSummary>, is_selected: bool) -> (&'static str, &'static str) {
    let Some(h) = h else {
        return ("rgba(15, 23, 42, 0.72)", "#334155");
    };
    let occupied = h.is_occupied() || h.is_container;
    let fill = if h.overloaded {
        "rgba(244, 63, 94, 0.34)"
    } else if h.has_overt && h.is_occupied() {
        "rgba(245, 158, 11, 0.26)"
    } else if occupied {
        "rgba(56, 189, 248, 0.24)"
    } else if is_selected {
        "rgba(56, 189, 248, 0.16)"
    } else {
        "rgba(15, 23, 42, 0.72)"
    };
    let stroke = if is_selected {
        "#f8fafc"
    } else if h.overloaded {
        "#f43f5e"
    } else if h.has_overt && h.is_occupied() {
        "#f59e0b"
    } else if occupied {
        "#38bdf8"
    } else {
        "#334155"
    };
    (fill, stroke)
}

fn hotspot_events(key: &str) -> String {
    let k_js = escape_js_single_quoted_attr(key);
    format!(
        r#"onmouseenter="window.satyaCharSheetHoverEquipZone('{k_js}', event.clientX, event.clientY)" onmousemove="window.satyaCharSheetHoverEquipZone('{k_js}', event.clientX, event.clientY)" onmouseleave="window.satyaCharSheetClearEquipHover()" onclick="window.satyaCharSheetSelectEquipZone('{k_js}')""#
    )
}

fn zone_group_class(is_selected: bool) -> &'static str {
    if is_selected {
        "equip-zone-group is-selected"
    } else {
        "equip-zone-group"
    }
}

fn badge_count_mass(h: Option<&EquipHotspotSummary>) -> String {
    let Some(h) = h else {
        return String::new();
    };
    let n = h.items.len();
    if n == 0 && h.worn_rigs.is_empty() {
        String::new()
    } else if n == 0 {
        format!("rig · {:.1}kg", h.total_mass_kg)
    } else {
        format!("{n} · {:.1}kg", h.total_mass_kg)
    }
}

fn render_primary_back_pack_svg(
    out: &mut String,
    h: &EquipHotspotSummary,
    is_selected: bool,
) {
    let (fill, stroke) = hotspot_colors(Some(h), is_selected);
    let cls = zone_group_class(is_selected);
    let ev = hotspot_events(&h.key);
    let cnt = h.items.len();
    let badge = format!("{cnt} · {:.1}kg", h.total_mass_kg);
    let title = escape_html(&h.label);

    match h.container_rig {
        Some(LoadBearingRigId::SlingCrossbodyPack12L) => {
            out.push_str(&format!(
                r##"<g class="{cls}" {ev}>
                    <title>{title}</title>
                    <path d="M 382 128 Q 412 118 438 142 L 434 204 Q 402 222 370 198 Z" fill="{fill}" stroke="{stroke}" stroke-width="2"/>
                    <path d="M 434 114 L 478 192" fill="none" stroke="{stroke}" stroke-width="3.5" stroke-linecap="round" opacity="0.82" pointer-events="none"/>
                    <line x1="392" y1="152" x2="424" y2="176" stroke="#cbd5e1" stroke-width="1.2" stroke-dasharray="3 2" opacity="0.7" pointer-events="none"/>
                    <text x="403" y="164" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="7.5" font-weight="bold" pointer-events="none">SLING</text>
                    <text x="403" y="175" text-anchor="middle" fill="#cbd5e1" font-family="monospace" font-size="7" pointer-events="none">12L</text>
                    <text x="342" y="160" text-anchor="middle" fill="#e2e8f0" font-family="monospace" font-size="7.5" pointer-events="none">COURIER</text>
                    <text x="342" y="171" text-anchor="middle" fill="#94a3b8" font-family="monospace" font-size="7.5" pointer-events="none">{badge}</text>
                </g>"##
            ));
        }
        Some(LoadBearingRigId::UrbanCommuterDaypack20L) => {
            out.push_str(&format!(
                r##"<g class="{cls}" {ev}>
                    <title>{title}</title>
                    <path d="M 386 112 Q 414 98 440 116 L 440 202 Q 414 210 382 198 Z" fill="{fill}" stroke="{stroke}" stroke-width="2"/>
                    <rect x="387" y="132" width="38" height="54" rx="4" fill="none" stroke="#94a3b8" stroke-width="1" stroke-dasharray="2 2" pointer-events="none"/>
                    <line x1="406" y1="112" x2="406" y2="202" stroke="{stroke}" stroke-width="1.2" opacity="0.7" pointer-events="none"/>
                    <text x="411" y="150" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="7" font-weight="bold" pointer-events="none">DAYPACK</text>
                    <text x="411" y="161" text-anchor="middle" fill="#cbd5e1" font-family="monospace" font-size="7" pointer-events="none">20L</text>
                    <text x="411" y="173" text-anchor="middle" fill="#e2e8f0" font-family="monospace" font-size="7" pointer-events="none">{badge}</text>
                </g>"##
            ));
        }
        Some(LoadBearingRigId::ClamshellAssaultPack28L) => {
            out.push_str(&format!(
                r##"<g class="{cls}" {ev}>
                    <title>{title}</title>
                    <rect x="372" y="106" width="68" height="104" rx="7" fill="{fill}" stroke="{stroke}" stroke-width="2"/>
                    <line x1="378" y1="130" x2="434" y2="130" stroke="{stroke}" stroke-width="1.2" opacity="0.7" pointer-events="none"/>
                    <line x1="378" y1="146" x2="434" y2="146" stroke="{stroke}" stroke-width="1.2" opacity="0.7" pointer-events="none"/>
                    <line x1="378" y1="162" x2="434" y2="162" stroke="{stroke}" stroke-width="1.2" opacity="0.7" pointer-events="none"/>
                    <line x1="378" y1="178" x2="434" y2="178" stroke="{stroke}" stroke-width="1.2" opacity="0.7" pointer-events="none"/>
                    <text x="406" y="122" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="7.5" font-weight="bold" pointer-events="none">ASSAULT 28L</text>
                    <text x="406" y="196" text-anchor="middle" fill="#e2e8f0" font-family="monospace" font-size="7.5" pointer-events="none">{badge}</text>
                </g>"##
            ));
        }
        Some(LoadBearingRigId::TopLoadingRucksack55L) => {
            out.push_str(&format!(
                r##"<g class="{cls}" {ev}>
                    <title>{title}</title>
                    <rect x="362" y="76" width="80" height="22" rx="6" fill="{fill}" stroke="{stroke}" stroke-width="1.8"/>
                    <rect x="360" y="98" width="82" height="122" rx="8" fill="{fill}" stroke="{stroke}" stroke-width="2"/>
                    <line x1="364" y1="158" x2="438" y2="158" stroke="{stroke}" stroke-width="1.3" opacity="0.75" pointer-events="none"/>
                    <path d="M 436 206 L 478 206" stroke="{stroke}" stroke-width="4" opacity="0.7" pointer-events="none"/>
                    <text x="401" y="91" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="7" font-weight="bold" pointer-events="none">BRAIN LID</text>
                    <text x="401" y="132" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="7.5" font-weight="bold" pointer-events="none">RUCKSACK</text>
                    <text x="401" y="144" text-anchor="middle" fill="#cbd5e1" font-family="monospace" font-size="7.5" pointer-events="none">55L EXPED</text>
                    <text x="401" y="182" text-anchor="middle" fill="#e2e8f0" font-family="monospace" font-size="7.5" pointer-events="none">{badge}</text>
                </g>"##
            ));
        }
        _ => {
            // Unassigned pack-slotted items fallback outline
            out.push_str(&format!(
                r##"<g class="{cls}" {ev}>
                    <title>{title}</title>
                    <rect x="372" y="112" width="66" height="94" rx="7" fill="rgba(245, 158, 11, 0.16)" stroke="#f59e0b" stroke-width="1.8" stroke-dasharray="4 3"/>
                    <text x="405" y="148" text-anchor="middle" fill="#fcd34d" font-family="monospace" font-size="7.5" font-weight="bold" pointer-events="none">UNASSIGNED</text>
                    <text x="405" y="160" text-anchor="middle" fill="#fcd34d" font-family="monospace" font-size="7.5" pointer-events="none">PACK</text>
                    <text x="405" y="176" text-anchor="middle" fill="#fef3c7" font-family="monospace" font-size="7.5" pointer-events="none">{badge}</text>
                </g>"##
            ));
        }
    }
}

fn render_extra_pack_pod_svg(
    out: &mut String,
    h: &EquipHotspotSummary,
    pod_idx: usize,
    is_selected: bool,
) {
    let y = 78 + (pod_idx as i32) * 58;
    if y > 320 {
        return;
    }
    let (fill, stroke) = hotspot_colors(Some(h), is_selected);
    let cls = zone_group_class(is_selected);
    let ev = hotspot_events(&h.key);
    let title = escape_html(&h.label);
    let short = escape_html(&h.short_label);
    let badge = format!("{} · {:.1}kg", h.items.len(), h.total_mass_kg);
    out.push_str(&format!(
        r##"<g class="{cls}" {ev}>
            <title>{title}</title>
            <rect x="296" y="{y}" width="60" height="48" rx="6" fill="{fill}" stroke="{stroke}" stroke-width="1.8"/>
            <text x="326" y="{ty1}" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="6.5" font-weight="bold" pointer-events="none">{short}</text>
            <text x="326" y="{ty2}" text-anchor="middle" fill="#cbd5e1" font-family="monospace" font-size="7" pointer-events="none">{badge}</text>
        </g>"##,
        ty1 = y + 20,
        ty2 = y + 34,
    ));
}

fn render_side_bag_svg(
    out: &mut String,
    h: &EquipHotspotSummary,
    slot_idx: usize,
    is_selected: bool,
) {
    let (fill, stroke) = hotspot_colors(Some(h), is_selected);
    let cls = zone_group_class(is_selected);
    let ev = hotspot_events(&h.key);
    let title = escape_html(&h.label);
    let badge = format!("{} · {:.1}kg", h.items.len(), h.total_mass_kg);

    if h.container_rig == Some(LoadBearingRigId::DuffleGrabBag45L) {
        out.push_str(&format!(
            r##"<g class="{cls}" {ev}>
                <title>{title}</title>
                <rect x="506" y="214" width="82" height="46" rx="14" fill="{fill}" stroke="{stroke}" stroke-width="2"/>
                <path d="M 524 214 Q 547 194 570 214" fill="none" stroke="{stroke}" stroke-width="2" pointer-events="none"/>
                <line x1="518" y1="236" x2="576" y2="236" stroke="#cbd5e1" stroke-width="1" stroke-dasharray="3 2" opacity="0.65" pointer-events="none"/>
                <text x="547" y="232" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="7.5" font-weight="bold" pointer-events="none">DUFFEL 45L</text>
                <text x="547" y="246" text-anchor="middle" fill="#e2e8f0" font-family="monospace" font-size="7.5" pointer-events="none">{badge}</text>
            </g>"##
        ));
    } else if h.container_rig == Some(LoadBearingRigId::HardShellPelicanCase35L) {
        let y = 286;
        out.push_str(&format!(
            r##"<g class="{cls}" {ev}>
                <title>{title}</title>
                <rect x="530" y="{hy}" width="36" height="8" rx="3" fill="none" stroke="{stroke}" stroke-width="2" pointer-events="none"/>
                <rect x="510" y="{y}" width="76" height="74" rx="5" fill="{fill}" stroke="{stroke}" stroke-width="2"/>
                <line x1="522" y1="{y}" x2="522" y2="{yb}" stroke="{stroke}" stroke-width="1.2" opacity="0.55" pointer-events="none"/>
                <line x1="548" y1="{y}" x2="548" y2="{yb}" stroke="{stroke}" stroke-width="1.2" opacity="0.55" pointer-events="none"/>
                <line x1="574" y1="{y}" x2="574" y2="{yb}" stroke="{stroke}" stroke-width="1.2" opacity="0.55" pointer-events="none"/>
                <text x="548" y="{ty1}" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="7.5" font-weight="bold" pointer-events="none">PELICAN</text>
                <text x="548" y="{ty2}" text-anchor="middle" fill="#cbd5e1" font-family="monospace" font-size="7" pointer-events="none">35L HARD</text>
                <text x="548" y="{ty3}" text-anchor="middle" fill="#e2e8f0" font-family="monospace" font-size="7.5" pointer-events="none">{badge}</text>
            </g>"##,
            hy = y - 8,
            yb = y + 74,
            ty1 = y + 26,
            ty2 = y + 38,
            ty3 = y + 54,
        ));
    } else {
        // Fallback stacked side bag
        let y = 214 + (slot_idx as i32) * 76;
        let short = escape_html(&h.short_label);
        out.push_str(&format!(
            r##"<g class="{cls}" {ev}>
                <title>{title}</title>
                <rect x="508" y="{y}" width="80" height="58" rx="8" fill="{fill}" stroke="{stroke}" stroke-width="2"/>
                <text x="548" y="{ty1}" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="7.5" font-weight="bold" pointer-events="none">{short}</text>
                <text x="548" y="{ty2}" text-anchor="middle" fill="#e2e8f0" font-family="monospace" font-size="7.5" pointer-events="none">{badge}</text>
            </g>"##,
            ty1 = y + 24,
            ty2 = y + 40,
        ));
    }
}

/// Renders the interactive Dual-View (Front + Side Profile) Equipment Carry SVG (`viewBox="0 0 600 430"`).
#[must_use]
pub fn format_equipment_carry_figure_svg(
    model: &EquipLoadoutDiagramModel,
    selected_key: Option<&str>,
) -> String {
    let sel = |k: &str| selected_key == Some(k);
    let hz = |k: &str| model.body_zones.get(k);
    let col = |k: &str| hotspot_colors(hz(k), sel(k));
    let cls = |k: &str| zone_group_class(sel(k));
    let ev = |k: &str| hotspot_events(k);
    let sub = |k: &str| badge_count_mass(hz(k));

    let (f_head, s_head) = col("head");
    let (f_shld, s_shld) = col("shoulders");
    let (f_chest, s_chest) = col("chest");
    let (f_hands, s_hands) = col("hands");
    let (f_waist, s_waist) = col("waist");
    let (f_thighs, s_thighs) = col("thighs");
    let (f_ankles, s_ankles) = col("ankles");
    let (f_back, s_back) = col("back");

    let has_sling = hz("shoulders").is_some_and(EquipHotspotSummary::is_occupied);
    let has_chest_rig = hz("chest").is_some_and(EquipHotspotSummary::is_occupied);
    let has_belt_holster = hz("waist").is_some_and(EquipHotspotSummary::is_occupied);
    let has_drop_leg = hz("thighs").is_some_and(EquipHotspotSummary::is_occupied);
    let has_back_gear = hz("back").is_some_and(EquipHotspotSummary::is_occupied);

    let sling_overlay = if has_sling {
        r##"<line x1="106" y1="102" x2="180" y2="206" stroke="#f59e0b" stroke-width="3" stroke-dasharray="5 3" opacity="0.8" pointer-events="none"/>"##
    } else {
        ""
    };
    let chest_molle = if has_chest_rig {
        r##"<line x1="116" y1="126" x2="168" y2="126" stroke="#7dd3fc" stroke-width="1.1" opacity="0.55" pointer-events="none"/>
            <line x1="117" y1="140" x2="167" y2="140" stroke="#7dd3fc" stroke-width="1.1" opacity="0.55" pointer-events="none"/>
            <line x1="118" y1="154" x2="166" y2="154" stroke="#7dd3fc" stroke-width="1.1" opacity="0.55" pointer-events="none"/>"##
    } else {
        ""
    };
    let belt_holster_tab = if has_belt_holster {
        r##"<rect x="172" y="196" width="12" height="22" rx="3" fill="rgba(245, 158, 11, 0.45)" stroke="#f59e0b" stroke-width="1.2" pointer-events="none"/>"##
    } else {
        ""
    };
    let thigh_holster_overlay = if has_drop_leg {
        r##"<rect x="180" y="242" width="10" height="30" rx="3" fill="rgba(245, 158, 11, 0.45)" stroke="#f59e0b" stroke-width="1.2" pointer-events="none"/>
            <line x1="152" y1="250" x2="184" y2="250" stroke="#f59e0b" stroke-width="1.6" pointer-events="none"/>
            <line x1="152" y1="264" x2="184" y2="264" stroke="#f59e0b" stroke-width="1.6" pointer-events="none"/>"##
    } else {
        ""
    };
    let back_gear_cue = if has_back_gear {
        r##"<line x1="432" y1="108" x2="462" y2="196" stroke="#38bdf8" stroke-width="3" stroke-dasharray="4 2" opacity="0.85" pointer-events="none"/>"##
    } else {
        ""
    };

    let mut back_packs = Vec::new();
    let mut side_bags = Vec::new();
    for c in &model.containers {
        if c.container_rig.is_some_and(is_side_carried_bag) {
            side_bags.push(c);
        } else {
            back_packs.push(c);
        }
    }

    let mut packs_svg = String::new();
    if let Some((&primary, rest)) = back_packs.split_first() {
        render_primary_back_pack_svg(&mut packs_svg, primary, sel(&primary.key));
        for (idx, &extra) in rest.iter().enumerate() {
            render_extra_pack_pod_svg(&mut packs_svg, extra, idx, sel(&extra.key));
        }
    } else {
        packs_svg.push_str(
            r##"<rect x="378" y="116" width="56" height="86" rx="7" fill="rgba(15, 23, 42, 0.35)" stroke="#334155" stroke-width="1.3" stroke-dasharray="4 4"/>
            <text x="406" y="156" text-anchor="middle" fill="#64748b" font-family="monospace" font-size="7.5">NO PACK</text>
            <text x="406" y="168" text-anchor="middle" fill="#475569" font-family="monospace" font-size="7">OR BAG</text>"##,
        );
    }
    for (idx, &bag) in side_bags.iter().enumerate() {
        render_side_bag_svg(&mut packs_svg, bag, idx, sel(&bag.key));
    }

    format!(
        r##"<svg id="char-equip-carry-svg" viewBox="0 0 600 430" class="char-equip-svg" role="img" aria-label="Interactive Front and Side Equipment Carry Loadout Diagram">
            <rect width="600" height="430" rx="8" fill="#070b12"/>
            <line x1="286" y1="14" x2="286" y2="398" stroke="#1e293b" stroke-width="1.2" stroke-dasharray="4 3"/>

            <text x="14" y="21" fill="#94a3b8" font-family="monospace" font-size="9.5" font-weight="bold">FRONT VIEW · BODY, RIGS &amp; HOLSTERS</text>
            <text x="300" y="21" fill="#94a3b8" font-family="monospace" font-size="9.5" font-weight="bold">SIDE PROFILE · BACK, PACKS &amp; BAGS</text>

            <!-- FRONT VIEW FIGURE (cx = 142) -->
            <g class="{c_head}" {e_head}>
                <title>Head, Face &amp; Neck</title>
                <ellipse cx="142" cy="62" rx="21" ry="25" fill="{f_head}" stroke="{s_head}" stroke-width="2"/>
                <text x="142" y="60" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="8" font-weight="bold" pointer-events="none">HEAD</text>
                <text x="142" y="72" text-anchor="middle" fill="#cbd5e1" font-family="monospace" font-size="7" pointer-events="none">{b_head}</text>
            </g>

            <g class="{c_shld}" {e_shld}>
                <title>Shoulders &amp; Slings</title>
                <polygon points="84,96 124,93 120,115 80,118" fill="{f_shld}" stroke="{s_shld}" stroke-width="1.8"/>
                <polygon points="160,93 200,96 204,118 164,115" fill="{f_shld}" stroke="{s_shld}" stroke-width="1.8"/>
                <text x="102" y="109" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="7" font-weight="bold" pointer-events="none">SHLD</text>
                <text x="182" y="109" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="7" font-weight="bold" pointer-events="none">SLING</text>
                <text x="142" y="90" text-anchor="middle" fill="#cbd5e1" font-family="monospace" font-size="7" pointer-events="none">{b_shld}</text>
            </g>

            <g class="{c_chest}" {e_chest}>
                <title>Chest, Torso &amp; Plate Rig</title>
                <polygon points="106,96 178,96 172,184 112,184" fill="{f_chest}" stroke="{s_chest}" stroke-width="2"/>
                {chest_molle}
                <text x="142" y="135" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="8.5" font-weight="bold" pointer-events="none">CHEST</text>
                <text x="142" y="148" text-anchor="middle" fill="#cbd5e1" font-family="monospace" font-size="7.5" pointer-events="none">RIG / ARMOR</text>
                <text x="142" y="170" text-anchor="middle" fill="#e2e8f0" font-family="monospace" font-size="7.5" pointer-events="none">{b_chest}</text>
            </g>
            {sling_overlay}

            <g class="{c_hands}" {e_hands}>
                <title>Hands &amp; Wrists</title>
                <rect x="68" y="122" width="24" height="72" rx="8" fill="rgba(15, 23, 42, 0.45)" stroke="#334155" stroke-width="1.3"/>
                <rect x="192" y="122" width="24" height="72" rx="8" fill="rgba(15, 23, 42, 0.45)" stroke="#334155" stroke-width="1.3"/>
                <rect x="66" y="198" width="28" height="30" rx="6" fill="{f_hands}" stroke="{s_hands}" stroke-width="1.8"/>
                <rect x="190" y="198" width="28" height="30" rx="6" fill="{f_hands}" stroke="{s_hands}" stroke-width="1.8"/>
                <text x="80" y="216" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="7" font-weight="bold" pointer-events="none">HAND</text>
                <text x="204" y="216" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="7" font-weight="bold" pointer-events="none">HAND</text>
                <text x="42" y="216" text-anchor="middle" fill="#cbd5e1" font-family="monospace" font-size="7" pointer-events="none">{b_hands}</text>
            </g>

            <g class="{c_waist}" {e_waist}>
                <title>Waist, Belt &amp; Hip Holsters</title>
                <polygon points="108,187 176,187 172,226 112,226" fill="{f_waist}" stroke="{s_waist}" stroke-width="2"/>
                {belt_holster_tab}
                <text x="142" y="204" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="8" font-weight="bold" pointer-events="none">WAIST / BELT</text>
                <text x="142" y="217" text-anchor="middle" fill="#e2e8f0" font-family="monospace" font-size="7.5" pointer-events="none">{b_waist}</text>
            </g>

            <g class="{c_thighs}" {e_thighs}>
                <title>Thighs, Drop-Leg &amp; Cargo Pockets</title>
                <rect x="106" y="230" width="32" height="72" rx="8" fill="{f_thighs}" stroke="{s_thighs}" stroke-width="2"/>
                <rect x="146" y="230" width="32" height="72" rx="8" fill="{f_thighs}" stroke="{s_thighs}" stroke-width="2"/>
                {thigh_holster_overlay}
                <text x="122" y="264" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="7.5" font-weight="bold" pointer-events="none">THIGH</text>
                <text x="162" y="264" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="7.5" font-weight="bold" pointer-events="none">THIGH</text>
                <text x="142" y="294" text-anchor="middle" fill="#e2e8f0" font-family="monospace" font-size="7" pointer-events="none">{b_thighs}</text>
            </g>

            <g class="{c_ankles}" {e_ankles}>
                <title>Ankles &amp; Boots</title>
                <rect x="108" y="307" width="28" height="60" rx="6" fill="rgba(15, 23, 42, 0.45)" stroke="#334155" stroke-width="1.3"/>
                <rect x="148" y="307" width="28" height="60" rx="6" fill="rgba(15, 23, 42, 0.45)" stroke="#334155" stroke-width="1.3"/>
                <polygon points="100,369 138,369 140,394 94,394" fill="{f_ankles}" stroke="{s_ankles}" stroke-width="1.8"/>
                <polygon points="146,369 184,369 190,394 144,394" fill="{f_ankles}" stroke="{s_ankles}" stroke-width="1.8"/>
                <text x="118" y="384" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="7" font-weight="bold" pointer-events="none">BOOT</text>
                <text x="166" y="384" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="7" font-weight="bold" pointer-events="none">BOOT</text>
                <text x="224" y="384" text-anchor="middle" fill="#cbd5e1" font-family="monospace" font-size="7" pointer-events="none">{b_ankles}</text>
            </g>

            <!-- SIDE PROFILE FIGURE (facing right, spine ~x=446) -->
            <g class="{c_head}" {e_head}>
                <title>Head, Face &amp; Neck</title>
                <path d="M 454 44 C 478 40 492 52 490 68 L 484 82 L 456 84 C 446 76 444 56 454 44 Z" fill="{f_head}" stroke="{s_head}" stroke-width="2"/>
                <text x="469" y="67" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="7.5" font-weight="bold" pointer-events="none">HEAD</text>
            </g>

            <g class="{c_chest}" {e_chest}>
                <title>Chest, Torso &amp; Plate Rig</title>
                <polygon points="452,94 490,98 486,184 452,184" fill="{f_chest}" stroke="{s_chest}" stroke-width="2"/>
                <text x="470" y="142" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="7" font-weight="bold" pointer-events="none">TORSO</text>
            </g>

            <g class="{c_back}" {e_back}>
                <title>Back &amp; Small of Back</title>
                <rect x="436" y="96" width="16" height="122" rx="5" fill="{f_back}" stroke="{s_back}" stroke-width="1.8"/>
                {back_gear_cue}
                <text x="444" y="154" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="6.5" font-weight="bold" transform="rotate(-90 444 154)" pointer-events="none">BACK/SOB</text>
                <text x="444" y="232" text-anchor="middle" fill="#cbd5e1" font-family="monospace" font-size="6.5" pointer-events="none">{b_back}</text>
            </g>

            <g class="{c_hands}" {e_hands}>
                <title>Hands &amp; Wrists</title>
                <rect x="468" y="120" width="20" height="72" rx="7" fill="rgba(15, 23, 42, 0.55)" stroke="#475569" stroke-width="1.3"/>
                <rect x="469" y="195" width="20" height="24" rx="5" fill="{f_hands}" stroke="{s_hands}" stroke-width="1.6"/>
            </g>

            <g class="{c_waist}" {e_waist}>
                <title>Waist, Belt &amp; Hip Holsters</title>
                <polygon points="452,187 486,187 484,226 452,226" fill="{f_waist}" stroke="{s_waist}" stroke-width="1.8"/>
                <text x="468" y="210" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="6.5" font-weight="bold" pointer-events="none">BELT</text>
            </g>

            <g class="{c_thighs}" {e_thighs}>
                <title>Thighs, Drop-Leg &amp; Cargo Pockets</title>
                <polygon points="452,230 486,230 480,302 452,302" fill="{f_thighs}" stroke="{s_thighs}" stroke-width="1.8"/>
                <text x="467" y="268" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="6.5" font-weight="bold" pointer-events="none">THIGH</text>
            </g>

            <g class="{c_ankles}" {e_ankles}>
                <title>Ankles &amp; Boots</title>
                <rect x="453" y="306" width="24" height="60" rx="5" fill="rgba(15, 23, 42, 0.45)" stroke="#334155" stroke-width="1.3"/>
                <polygon points="450,368 480,368 494,394 446,394" fill="{f_ankles}" stroke="{s_ankles}" stroke-width="1.8"/>
                <text x="468" y="384" text-anchor="middle" fill="#f8fafc" font-family="monospace" font-size="6.5" font-weight="bold" pointer-events="none">BOOT</text>
            </g>

            <!-- EQUIPPED PACKS, COURIER SLINGS, DUFFELS & HARD CASES -->
            {packs_svg}

            <!-- BOTTOM LEGEND STRIP -->
            <rect x="14" y="408" width="9" height="9" rx="2" fill="rgba(15, 23, 42, 0.72)" stroke="#334155" stroke-width="1.2"/>
            <text x="27" y="416" fill="#94a3b8" font-family="monospace" font-size="8">Empty</text>
            <rect x="68" y="408" width="9" height="9" rx="2" fill="rgba(56, 189, 248, 0.24)" stroke="#38bdf8" stroke-width="1.2"/>
            <text x="81" y="416" fill="#bae6fd" font-family="monospace" font-size="8">Worn / Concealed</text>
            <rect x="176" y="408" width="9" height="9" rx="2" fill="rgba(245, 158, 11, 0.26)" stroke="#f59e0b" stroke-width="1.2"/>
            <text x="189" y="416" fill="#fde68a" font-family="monospace" font-size="8">Overt Gear</text>
            <rect x="256" y="408" width="9" height="9" rx="2" fill="rgba(244, 63, 94, 0.34)" stroke="#f43f5e" stroke-width="1.2"/>
            <text x="269" y="416" fill="#fda4af" font-family="monospace" font-size="8">Overloaded</text>
            <text x="588" y="416" text-anchor="end" fill="#64748b" font-family="monospace" font-size="8">Hover zone/bag to inspect · Click to pin</text>
        </svg>"##,
        c_head = cls("head"),
        e_head = ev("head"),
        b_head = escape_html(&sub("head")),
        c_shld = cls("shoulders"),
        e_shld = ev("shoulders"),
        b_shld = escape_html(&sub("shoulders")),
        c_chest = cls("chest"),
        e_chest = ev("chest"),
        b_chest = escape_html(&sub("chest")),
        c_hands = cls("hands"),
        e_hands = ev("hands"),
        b_hands = escape_html(&sub("hands")),
        c_waist = cls("waist"),
        e_waist = ev("waist"),
        b_waist = escape_html(&sub("waist")),
        c_thighs = cls("thighs"),
        e_thighs = ev("thighs"),
        b_thighs = escape_html(&sub("thighs")),
        c_ankles = cls("ankles"),
        e_ankles = ev("ankles"),
        b_ankles = escape_html(&sub("ankles")),
        c_back = cls("back"),
        e_back = ev("back"),
        b_back = escape_html(&sub("back")),
    )
}

fn format_hotspot_status_pill(h: &EquipHotspotSummary) -> String {
    if h.overloaded {
        r#"<span class="pill pill-overt">OVERLOADED</span>"#.to_string()
    } else if !h.is_occupied() {
        r#"<span class="pill pill-muted">Empty</span>"#.to_string()
    } else if h.has_overt {
        r#"<span class="pill pill-overt">Overt</span>"#.to_string()
    } else {
        r#"<span class="pill pill-concealed">Concealed / Worn</span>"#.to_string()
    }
}

fn format_container_capacity_block(h: &EquipHotspotSummary) -> String {
    let Some(cs) = &h.container_summary else {
        return String::new();
    };
    let spec = cs.rig_id.spec();
    let pct = if cs.max_load_kg > 0.0 {
        ((cs.contents_mass_kg / cs.max_load_kg) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    let fill_cls = if cs.overloaded {
        "char-equip-cap-fill is-overloaded"
    } else {
        "char-equip-cap-fill"
    };
    let max_lbl = if cs.max_load_kg > 0.0 {
        format!("{:.1} kg", cs.max_load_kg)
    } else {
        "—".to_string()
    };
    format!(
        r#"<div class="char-equip-tip-meta">
            <div>Contents <strong>{cnt:.2} kg</strong> / {max_lbl} (Empty {emp:.2} kg · QR {qr}t · {erg:.1}x Erg)</div>
            <div class="char-equip-cap-bar"><div class="{fill_cls}" style="width:{pct:.0}%"></div></div>
            <div class="stat-note">Access: Ext {t0}t · Adm {t1}t · Main {t2}t · Deep {t3}t</div>
        </div>"#,
        cnt = cs.contents_mass_kg,
        emp = cs.empty_mass_kg,
        qr = cs.quick_release_ticks,
        erg = spec.ergonomic_method.ergonomic_factor(),
        t0 = spec.compartment_access_ticks[0],
        t1 = spec.compartment_access_ticks[1],
        t2 = spec.compartment_access_ticks[2],
        t3 = spec.compartment_access_ticks[3],
    )
}

fn format_worn_rigs_block(h: &EquipHotspotSummary) -> String {
    if h.worn_rigs.is_empty() {
        return String::new();
    }
    let names: Vec<String> = h
        .worn_rigs
        .iter()
        .map(|r| format!("{} ({:.2} kg)", escape_html(r.rig_id.label()), r.empty_mass_kg))
        .collect();
    format!(
        r#"<div class="char-equip-tip-meta"><strong>Rigs / Mounts:</strong> {}</div>"#,
        names.join(" · ")
    )
}

fn format_hotspot_items_html(h: &EquipHotspotSummary, max_items: Option<usize>) -> (String, usize) {
    if h.items.is_empty() {
        return (
            format!(
                r#"<div class="stat-note">{}</div>"#,
                escape_html(&h.empty_hint)
            ),
            0,
        );
    }

    let limit = max_items.unwrap_or(h.items.len());
    let mut rows = String::new();
    let mut last_comp: Option<&'static str> = None;
    let mut shown = 0usize;

    for item in h.items.iter().take(limit) {
        if h.is_container {
            let comp = compartment_heading(item.slot);
            if last_comp != Some(comp) {
                rows.push_str(&format!(
                    r#"<div class="char-equip-tip-comp">{comp}</div>"#
                ));
                last_comp = Some(comp);
            }
        }
        let qty_badge = if item.quantity > 1 {
            format!(" <span class=\"mono\">×{}</span>", item.quantity)
        } else {
            String::new()
        };
        let slot_note = if h.is_container {
            escape_html(item.category)
        } else {
            format!(
                "{} · {}",
                escape_html(item.category),
                escape_html(short_slot_label(item.slot))
            )
        };
        let sig_pill = if item.is_overt {
            r#"<span class="pill pill-overt">Overt</span>"#.to_string()
        } else {
            format!(
                r#"<span class="pill pill-concealed">Spot {:+}</span>"#,
                item.spot_delta_ext
            )
        };
        rows.push_str(&format!(
            r#"<div class="char-equip-tip-row">
                <div class="char-equip-tip-row-main">
                    <strong>{name}</strong>{qty_badge}
                    <div class="stat-note">{slot_note}</div>
                </div>
                <div class="char-equip-tip-row-meta mono">
                    <span>{ticks}t ({secs:.2}s) · {mass:.2} kg</span>
                    {sig_pill}
                </div>
            </div>"#,
            name = escape_html(&item.name),
            ticks = item.access_ticks,
            secs = item.access_seconds,
            mass = item.total_mass_kg,
        ));
        shown += 1;
    }

    if h.items.len() > shown {
        let extra = h.items.len() - shown;
        rows.push_str(&format!(
            r#"<div class="stat-note">+{extra} more item(s) — click zone to view all</div>"#
        ));
    }

    (format!(r#"<div class="char-equip-tip-list">{rows}</div>"#), shown)
}

/// Formats the floating pop-up hover card HTML and estimated height (`px`) for a body zone or container key.
#[must_use]
pub fn format_equipment_zone_hover_card_html(
    sheet: &CharacterSheetState,
    zone_key: &str,
) -> Option<(String, f64)> {
    let model = build_equip_diagram_model(sheet);
    let h = model.hotspot(zone_key.trim())?;

    let status_pill = format_hotspot_status_pill(h);
    let cap_block = format_container_capacity_block(h);
    let rigs_block = format_worn_rigs_block(h);
    let (items_html, shown) = format_hotspot_items_html(h, Some(8));

    let extra_container_px = if h.container_summary.is_some() {
        48.0
    } else if !h.worn_rigs.is_empty() {
        26.0
    } else {
        0.0
    };
    let est_h = (115.0 + (shown as f64) * 34.0 + extra_container_px).clamp(115.0, 380.0);

    let html = format!(
        r#"<div class="char-equip-tip-head">
            <div>
                <strong>{label}</strong>
                <div class="stat-note">Total Load: <span class="mono"><strong>{mass:.2} kg</strong></span></div>
            </div>
            {status_pill}
        </div>
        {cap_block}
        {rigs_block}
        {items_html}
        <div class="char-equip-tip-foot stat-note">Click to pin details &amp; highlight rows in tables below</div>"#,
        label = escape_html(&h.label),
        mass = h.total_mass_kg,
    );
    Some((html, est_h))
}

/// Formats the Carry Location Inspector & Quick-Jump Panel paired alongside the Dual-View Figure.
#[must_use]
pub fn format_equipment_zone_inspector_html(
    sheet: &CharacterSheetState,
    model: &EquipLoadoutDiagramModel,
) -> String {
    let active_key = sheet
        .selected_equip_zone
        .as_deref()
        .filter(|k| model.hotspot(k).is_some());

    let mut chips_html = String::new();
    for &(key, _, short_label, _) in &BODY_ZONE_SPECS {
        if let Some(h) = model.body_zones.get(key) {
            let is_active = active_key == Some(key);
            let mut cls = String::from("char-equip-zone-chip");
            if is_active {
                cls.push_str(" is-active");
            } else if !h.is_occupied() {
                cls.push_str(" is-empty");
            }
            let key_js = escape_js_single_quoted_attr(key);
            let count_txt = if h.is_occupied() {
                format!(" ({} · {:.1}kg)", h.items.len(), h.total_mass_kg)
            } else {
                String::new()
            };
            chips_html.push_str(&format!(
                r#"<button type="button" class="{cls}" onclick="window.satyaCharSheetSelectEquipZone('{key_js}')">{lbl}{count_txt}</button>"#,
                lbl = escape_html(short_label),
            ));
        }
    }
    for c in &model.containers {
        let is_active = active_key == Some(c.key.as_str());
        let cls = if is_active {
            "char-equip-zone-chip is-active"
        } else {
            "char-equip-zone-chip"
        };
        let key_js = escape_js_single_quoted_attr(&c.key);
        chips_html.push_str(&format!(
            r#"<button type="button" class="{cls}" onclick="window.satyaCharSheetSelectEquipZone('{key_js}')">{lbl} ({cnt} · {kg:.1}kg)</button>"#,
            lbl = escape_html(&c.short_label),
            cnt = c.items.len(),
            kg = c.total_mass_kg,
        ));
    }

    let body_html = if let Some(key) = active_key
        && let Some(h) = model.hotspot(key)
    {
        let status_pill = format_hotspot_status_pill(h);
        let cap_block = format_container_capacity_block(h);
        let rigs_block = format_worn_rigs_block(h);
        let (items_html, _) = format_hotspot_items_html(h, None);
        let filter_lbl = if sheet.equip_zone_filter_tables {
            "Showing Only This Zone (Click for All)"
        } else {
            "Filter Tables to This Zone"
        };
        let filter_cls = if sheet.equip_zone_filter_tables {
            "btn btn-sm btn-accent"
        } else {
            "btn btn-sm btn-secondary"
        };
        format!(
            r#"<div class="char-equip-inspector-detail">
                <div class="char-equip-tip-head">
                    <div>
                        <strong>{label}</strong>
                        <div class="stat-note">Total Load: <span class="mono"><strong>{mass:.2} kg</strong></span> · {cnt} item(s)</div>
                    </div>
                    {status_pill}
                </div>
                {cap_block}
                {rigs_block}
                {items_html}
                <div class="btn-row-compact">
                    <button type="button" class="{filter_cls}" onclick="window.satyaCharSheetToggleEquipZoneFilter()">{filter_lbl}</button>
                    <button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaCharSheetSelectEquipZone('')">Clear Pin</button>
                </div>
            </div>"#,
            label = escape_html(&h.label),
            mass = h.total_mass_kg,
            cnt = h.items.len(),
        )
    } else {
        let mut overview_rows = String::new();
        for c in &model.containers {
            let key_js = escape_js_single_quoted_attr(&c.key);
            let max_str = c
                .container_summary
                .as_ref()
                .filter(|cs| cs.max_load_kg > 0.0)
                .map(|cs| format!(" / {:.0}kg max", cs.max_load_kg))
                .unwrap_or_default();
            let preview: Vec<String> = c.items.iter().take(3).map(|i| escape_html(&i.name)).collect();
            let preview_str = if preview.is_empty() {
                "Empty container".to_string()
            } else if c.items.len() > 3 {
                format!("{}, +{} more", preview.join(", "), c.items.len() - 3)
            } else {
                preview.join(", ")
            };
            overview_rows.push_str(&format!(
                r#"<button type="button" class="char-equip-overview-row" onclick="window.satyaCharSheetSelectEquipZone('{key_js}')">
                    <div class="char-equip-overview-title">
                        <strong>{lbl}</strong>
                        <span class="mono">{kg:.2} kg{max_str} · {cnt} item(s)</span>
                    </div>
                    <div class="stat-note">{preview_str}</div>
                </button>"#,
                lbl = escape_html(&c.label),
                kg = c.total_mass_kg,
                cnt = c.items.len(),
            ));
        }
        for &(key, _, _, _) in &BODY_ZONE_SPECS {
            if let Some(h) = model.body_zones.get(key)
                && h.is_occupied()
            {
                let key_js = escape_js_single_quoted_attr(key);
                let preview: Vec<String> =
                    h.items.iter().take(3).map(|i| escape_html(&i.name)).collect();
                let preview_str = if preview.is_empty() {
                    h.worn_rigs
                        .iter()
                        .map(|r| escape_html(r.rig_id.label()))
                        .collect::<Vec<_>>()
                        .join(", ")
                } else if h.items.len() > 3 {
                    format!("{}, +{} more", preview.join(", "), h.items.len() - 3)
                } else {
                    preview.join(", ")
                };
                overview_rows.push_str(&format!(
                    r#"<button type="button" class="char-equip-overview-row" onclick="window.satyaCharSheetSelectEquipZone('{key_js}')">
                        <div class="char-equip-overview-title">
                            <strong>{lbl}</strong>
                            <span class="mono">{kg:.2} kg · {cnt} item(s)</span>
                        </div>
                        <div class="stat-note">{preview_str}</div>
                    </button>"#,
                    lbl = escape_html(&h.label),
                    kg = h.total_mass_kg,
                    cnt = h.items.len(),
                ));
            }
        }
        if overview_rows.is_empty() {
            overview_rows = r#"<div class="stat-note">No weapons, armor, rigs, or field gear equipped yet. Add items in tables 3A–3E below.</div>"#.to_string();
        }
        format!(
            r#"<div class="char-equip-overview-list">
                <div class="stat-note">At-a-Glance Loadout Map — hover any body zone or bag on the figure for a pop-up card, or click a row below to pin &amp; filter:</div>
                {overview_rows}
            </div>"#
        )
    };

    format!(
        r#"<div class="char-equip-inspector-card">
            <div class="char-table-title">
                <span>Carry Location Inspector</span>
                <span class="pill pill-muted">Hover Figure · Click to Pin</span>
            </div>
            <div class="char-equip-zone-chips">{chips_html}</div>
            {body_html}
        </div>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wasm_client::character_sheet_equip_views::format_equipment_weapons_and_armor_html;

    #[test]
    fn all_24_carry_slots_map_to_valid_hotspots() {
        for &slot in &CarrySlotKind::ALL {
            let without_pack = resolve_item_hotspot_key(slot, None, "chest", None);
            if slot.is_pack_slot() {
                assert_eq!(without_pack, "pack:UNASSIGNED");
            } else {
                assert!(
                    BODY_ZONE_SPECS.iter().any(|(k, ..)| *k == without_pack),
                    "slot {slot:?} mapped to unknown body zone {without_pack}"
                );
            }

            let with_pack = resolve_item_hotspot_key(
                slot,
                None,
                "head",
                Some(LoadBearingRigId::UrbanCommuterDaypack20L),
            );
            if slot.is_pack_slot() {
                assert_eq!(with_pack, "pack:URBAN_DAYPACK_20L");
            } else if slot == CarrySlotKind::WornOnBodyOrHead {
                assert_eq!(with_pack, "head");
            } else {
                assert!(
                    BODY_ZONE_SPECS.iter().any(|(k, ..)| *k == with_pack),
                    "slot {slot:?} mapped to unknown body zone {with_pack}"
                );
            }
        }
    }

    #[test]
    fn all_pack_and_bag_silhouettes_render_on_side_profile() {
        let single_cases = [
            (LoadBearingRigId::SlingCrossbodyPack12L, "COURIER"),
            (LoadBearingRigId::UrbanCommuterDaypack20L, "DAYPACK"),
            (LoadBearingRigId::ClamshellAssaultPack28L, "ASSAULT 28L"),
            (LoadBearingRigId::TopLoadingRucksack55L, "RUCKSACK"),
            (LoadBearingRigId::DuffleGrabBag45L, "DUFFEL 45L"),
            (LoadBearingRigId::HardShellPelicanCase35L, "PELICAN"),
        ];
        for (rig, expected_marker) in single_cases {
            let mut sheet = CharacterSheetState::empty();
            sheet.load_bearing_rigs = vec![rig];
            let model = build_equip_diagram_model(&sheet);
            let svg = format_equipment_carry_figure_svg(&model, None);
            assert!(svg.contains("char-equip-carry-svg"));
            assert!(
                svg.contains(expected_marker),
                "expected {expected_marker} for {rig:?}"
            );
            assert!(
                svg.contains(&format!("pack:{}", rig.code())),
                "expected pack hotspot for {rig:?}"
            );
        }

        // Multi-bag combinations should render both containers cleanly
        for combo in [
            vec![
                LoadBearingRigId::UrbanCommuterDaypack20L,
                LoadBearingRigId::HardShellPelicanCase35L,
            ],
            vec![
                LoadBearingRigId::SlingCrossbodyPack12L,
                LoadBearingRigId::DuffleGrabBag45L,
            ],
        ] {
            let mut sheet = CharacterSheetState::empty();
            sheet.load_bearing_rigs = combo.clone();
            let model = build_equip_diagram_model(&sheet);
            let svg = format_equipment_carry_figure_svg(&model, None);
            for rig in combo {
                assert!(svg.contains(&format!("pack:{}", rig.code())));
            }
        }
    }

    #[test]
    fn preset_loadouts_populate_body_zones_and_hover_cards() {
        let sara = CharacterSheetState::from_preset("sara_valkyrie");
        let sara_model = build_equip_diagram_model(&sara);
        assert!(
            sara_model.body_zones["head"]
                .items
                .iter()
                .any(|i| i.item_key.starts_with("armor:") && i.name.contains("Helmet"))
        );
        assert!(
            sara_model.body_zones["shoulders"]
                .items
                .iter()
                .any(|i| i.item_key == "ranged:hk416_carbine_556")
        );
        assert!(
            sara_model.body_zones["chest"]
                .items
                .iter()
                .any(|i| i.item_key.starts_with("armor:") && i.name.contains("Valkyrie"))
        );
        assert!(
            sara_model.body_zones["thighs"]
                .items
                .iter()
                .any(|i| i.item_key == "ranged:sig_p320_9mm")
        );
        assert!(
            sara_model.body_zones["hands"]
                .items
                .iter()
                .any(|i| i.item_key == "gear:edc_watch_analog_field")
        );
        assert!(
            sara_model.body_zones["back"]
                .items
                .iter()
                .any(|i| i.item_key == "gear:eva_mag_thruster_pack")
        );
        let sara_pack = sara_model
            .hotspot("pack:CLAMSHELL_ASSAULT_PACK_28L")
            .expect("sara assault pack hotspot");
        assert!(
            sara_pack
                .items
                .iter()
                .any(|i| i.item_key == "gear:trauma_kit_pro")
        );
        let (pack_tip, _) =
            format_equipment_zone_hover_card_html(&sara, "pack:CLAMSHELL_ASSAULT_PACK_28L")
                .expect("sara pack hover card");
        assert!(pack_tip.contains("Main Compartment"));
        assert!(pack_tip.contains("Trauma"));

        let priya = CharacterSheetState::from_preset("priya_nair");
        let priya_model = build_equip_diagram_model(&priya);
        assert!(
            priya_model.body_zones["head"]
                .items
                .iter()
                .any(|i| i.item_key == "gear:smart_glasses_ar_civilian")
        );
        assert!(
            priya_model.body_zones["shoulders"]
                .worn_rigs
                .iter()
                .any(|r| r.rig_id == LoadBearingRigId::UnderarmShoulderHolsterRig)
        );
        let (priya_pack_tip, _) =
            format_equipment_zone_hover_card_html(&priya, "pack:URBAN_DAYPACK_20L")
                .expect("priya daypack hover card");
        assert!(priya_pack_tip.contains("Cyber-Deck"));

        let mateo = CharacterSheetState::from_preset("mateo_vance");
        let mateo_model = build_equip_diagram_model(&mateo);
        assert!(
            mateo_model.body_zones["waist"]
                .items
                .iter()
                .any(|i| i.item_key == "ranged:sig_p320_9mm")
        );
        let (mateo_pack_tip, _) =
            format_equipment_zone_hover_card_html(&mateo, "pack:SLING_CROSSBODY_PACK_12L")
                .expect("mateo courier sling hover card");
        assert!(mateo_pack_tip.contains("12L Tactical Crossbody Sling Pack"));
    }

    #[test]
    fn zone_selection_highlights_and_optional_filter_narrows_tables() {
        let mut sara = CharacterSheetState::from_preset("sara_valkyrie");
        sara.selected_equip_zone = Some("thighs".to_string());
        sara.equip_zone_filter_tables = false;
        let highlighted_html = format_equipment_weapons_and_armor_html(&sara);
        assert!(highlighted_html.contains(r#"class="char-row-selected""#));
        assert!(highlighted_html.contains("HK416"));
        assert!(highlighted_html.contains("SIG P320"));

        sara.equip_zone_filter_tables = true;
        let filtered_html = format_equipment_weapons_and_armor_html(&sara);
        let ranged_table_start = filtered_html
            .find(r#"id="char-sheet-ranged-table""#)
            .expect("ranged table");
        let ranged_table_end = filtered_html[ranged_table_start..]
            .find("</table>")
            .expect("ranged table end")
            + ranged_table_start;
        let ranged_table_slice = &filtered_html[ranged_table_start..ranged_table_end];
        assert!(ranged_table_slice.contains("SIG P320"));
        assert!(!ranged_table_slice.contains("HK416"));
        assert!(filtered_html.contains("No items in this category stored at the selected location."));
    }
}
