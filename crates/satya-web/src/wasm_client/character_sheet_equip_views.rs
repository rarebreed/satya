//! Pure HTML formatters for Section 4 of the Character Sheet (`#notebook-pane-character`):
//! Load-Bearing Rigs/Holsters/Backpacks, Ranged Firearms (with live Ballistics), Melee Weapons,
//! Armor Profiles, and Field/Tech/Comms/Hacking/Drone/Mundane Gear with per-location carry tracking.
//!
//! Extracted from [`crate::wasm_client::character_sheet_views`] so core characteristic/skill
//! tables and equipment loadout tables remain modular and host-testable.

use crate::wasm_client::character_sheet::{
    CANONICAL_FIREARM_PRESETS, CarryItemKey, CharacterSheetState, EXPANDED_FIELD_GEAR_CATALOG,
    LOAD_BEARING_CATALOG,
};
pub use crate::wasm_client::character_sheet_equip_diagram::*;
use crate::wasm_client::dom::{escape_html, escape_js_single_quoted_attr};
use satya_engine::{
    ARMOR_CATALOG, AmmoCaliberId, BulletConstructionKind, CarrySlotKind,
    EXPLOSIVE_ORDNANCE_CATALOG, FirearmCategory, FirearmModConfig, LoadBearingCategory,
    LoadBearingRigId, MELEE_WEAPON_CATALOG, ModifiedFirearmEvaluation, MuzzleDeviceType,
    NON_FIREARM_WEAPON_CATALOG, RANGED_FIRE_MODES, StructuredAmmoId, TACTICAL_OPTICS_GEAR_CATALOG,
    WeaponMountSlot, compatible_accessories_for_platform, compatible_ammo_containers_for_caliber,
    default_bullet_kind_for_ammo_profile, evaluate_ammo_pack_spec, evaluate_item_carry_access,
    firearm_preset_is_2035, rounds_per_ammo_container,
};

fn format_slot_options_html(selected: CarrySlotKind) -> String {
    let groups = [
        "Hands & Slings",
        "Holsters",
        "Clothing & Pockets",
        "Tactical LBE & Plate Rigs",
        "Pack / Bag Compartments",
    ];
    let mut out = String::new();
    for grp in groups {
        let mut opts = String::new();
        for &slot in &CarrySlotKind::ALL {
            if slot.group_label() != grp {
                continue;
            }
            let sel = if slot == selected { " selected" } else { "" };
            opts.push_str(&format!(
                r#"<option value="{code}"{sel}>{lbl}</option>"#,
                code = slot.code(),
                lbl = escape_html(slot.label()),
            ));
        }
        if !opts.is_empty() {
            out.push_str(&format!(r#"<optgroup label="{grp}">{opts}</optgroup>"#));
        }
    }
    out
}

fn format_container_options_html(
    rigs: &[LoadBearingRigId],
    selected: Option<LoadBearingRigId>,
) -> String {
    let none_sel = if selected.is_none() { " selected" } else { "" };
    let mut out = format!(r#"<option value="NONE"{none_sel}>— Direct / Body —</option>"#);
    for &rig in rigs {
        let sel = if selected == Some(rig) {
            " selected"
        } else {
            ""
        };
        out.push_str(&format!(
            r#"<option value="{code}"{sel}>{lbl}</option>"#,
            code = rig.code(),
            lbl = escape_html(rig.label()),
        ));
    }
    out
}

fn format_carry_controls_cell(
    item_key: &str,
    slot: CarrySlotKind,
    container: Option<LoadBearingRigId>,
    rigs: &[LoadBearingRigId],
) -> String {
    let key_js = escape_js_single_quoted_attr(item_key);
    let slot_opts = format_slot_options_html(slot);
    let cont_opts = format_container_options_html(rigs, container);
    let cont_select = if rigs.is_empty() && container.is_none() {
        String::new()
    } else {
        format!(
            r#"<select class="char-carry-select" aria-label="Container" onchange="window.satyaCharSheetUpdateCarry('{key_js}', 'container', this.value)">{cont_opts}</select>"#,
        )
    };
    format!(
        r#"<div class="char-carry-cell">
            <select class="char-carry-select" aria-label="Carry Slot" onchange="window.satyaCharSheetUpdateCarry('{key_js}', 'slot', this.value)">{slot_opts}</select>
            {cont_select}
        </div>"#,
    )
}

fn format_access_conceal_cell(
    slot: CarrySlotKind,
    container: Option<LoadBearingRigId>,
    length_cm: f64,
    mass_kg: f64,
) -> String {
    let assess = evaluate_item_carry_access(slot, container, length_cm, mass_kg);
    let sig_badge = if assess.is_overt_impossible_to_conceal {
        r#"<span class="pill pill-overt">Overt / Cannot Conceal</span>"#.to_string()
    } else {
        format!(
            r#"<span class="pill pill-concealed">{} (Spot {:+})</span>"#,
            escape_html(assess.concealment_label),
            assess.spot_delta_ext
        )
    };
    format!(
        r#"<div class="mono"><strong>{}t</strong> <span class="stat-note">({:.2}s)</span></div><div>{sig_badge}</div>"#,
        assess.access_ticks, assess.access_seconds
    )
}

fn enc_tier_label(tier_num: u8) -> &'static str {
    match tier_num {
        0 => "Unencumbered",
        1 => "Light / Patrol Load",
        2 => "Tactical / Fighting Load",
        3 => "Heavy / March Load",
        _ => "Overloaded / Staggering",
    }
}

struct GearCustomRowView<'a> {
    item_key: CarryItemKey<'a>,
    name: &'a str,
    notes: &'a str,
    link_mode: Option<satya_engine::DroneControlLinkMode>,
    category: &'a str,
    unit_mass_kg: f64,
    length_cm: f64,
    tool_mod: i32,
    remove_action: &'static str,
    remove_arg: &'a str,
}

fn format_gear_or_custom_row_html(
    sheet: &CharacterSheetState,
    placement: &crate::wasm_client::character_sheet::CarryPlacementState,
    worn_zone_hint: &'static str,
    first_pack: Option<LoadBearingRigId>,
    active_zone: Option<&str>,
    filter_active: bool,
    row: GearCustomRowView<'_>,
) -> Option<String> {
    let row_zone = resolve_item_hotspot_key(
        placement.slot,
        placement.container,
        worn_zone_hint,
        first_pack,
    );
    if filter_active && active_zone != Some(row_zone.as_str()) {
        return None;
    }
    let row_cls = if active_zone == Some(row_zone.as_str()) {
        r#" class="char-row-selected""#
    } else {
        ""
    };
    let key = row.item_key.format_key();
    let key_js = escape_js_single_quoted_attr(&key);
    let arg_js = escape_js_single_quoted_attr(row.remove_arg);
    let qty = placement.quantity.max(1);
    let total_mass = row.unit_mass_kg * f64::from(qty);
    let assess = evaluate_item_carry_access(
        placement.slot,
        placement.container,
        row.length_cm,
        row.unit_mass_kg,
    );
    let carry_cell = format_carry_controls_cell(
        &key,
        placement.slot,
        placement.container,
        &sheet.load_bearing_rigs,
    );
    let access_cell = format_access_conceal_cell(
        placement.slot,
        placement.container,
        row.length_cm,
        row.unit_mass_kg,
    );
    let link_badge = row
        .link_mode
        .map(|m| {
            format!(
                r#"<span class="pill pill-active">{}</span> "#,
                escape_html(m.label())
            )
        })
        .unwrap_or_default();
    Some(format!(
        r#"<tr{row_cls}>
            <td>
                <strong>{name}</strong>
                <div class="stat-note">{link_badge}{notes}</div>
            </td>
            <td><span class="wiz-char-code">{cat}</span></td>
            <td>
                <div class="char-qty-ctrl">
                    <button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaCharSheetUpdateCarry('{key_js}', 'qty_delta', '-1')">-</button>
                    <span class="mono"><strong>{qty}</strong></span>
                    <button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaCharSheetUpdateCarry('{key_js}', 'qty_delta', '1')">+</button>
                </div>
            </td>
            <td>{carry_cell}</td>
            <td>{access_cell}</td>
            <td class="mono"><strong>{total_mass:.2} kg</strong> <span class="stat-note">({erg:.1}x)</span></td>
            <td class="mono">{mod_val:+} Δ_tool</td>
            <td>
                <button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaCharSheetModifyEquipment('{act}', '{arg_js}')">Remove</button>
            </td>
        </tr>"#,
        name = escape_html(row.name),
        notes = escape_html(row.notes),
        cat = escape_html(row.category),
        erg = assess.ergonomic_method.ergonomic_factor(),
        mod_val = row.tool_mod,
        act = row.remove_action,
    ))
}

fn format_firearm_mods_panel_html(
    r_id: &str,
    eval: &ModifiedFirearmEvaluation,
    mods: &FirearmModConfig,
) -> String {
    let pid_js = escape_js_single_quoted_attr(r_id);
    let stock_muzzle_sel = if mods.muzzle_device.is_none() {
        " selected"
    } else {
        ""
    };
    let mut muzzle_opts = format!(
        r#"<option value="STOCK"{stock_muzzle_sel}>Stock ({})</option>"#,
        escape_html(eval.effective_spec.muzzle_device.label())
    );
    if mods.muzzle_device.is_some()
        && let Some(base) = crate::wasm_client::character_sheet::lookup_firearm_preset(r_id)
    {
        muzzle_opts = format!(
            r#"<option value="STOCK"{stock_muzzle_sel}>Stock ({})</option>"#,
            escape_html(base.muzzle_device.label())
        );
    }
    for &dev in &MuzzleDeviceType::ALL {
        let sel = if mods.muzzle_device == Some(dev) {
            " selected"
        } else {
            ""
        };
        muzzle_opts.push_str(&format!(
            r#"<option value="{code}"{sel}>{lbl}</option>"#,
            code = dev.code(),
            lbl = escape_html(dev.label()),
        ));
    }

    let stock_bullet = crate::wasm_client::character_sheet::lookup_firearm_preset(r_id)
        .map(|b| default_bullet_kind_for_ammo_profile(&b.ammo))
        .unwrap_or_default();
    let stock_ammo_sel = if mods.ammo_load.is_none() {
        " selected"
    } else {
        ""
    };
    let mut ammo_opts = format!(
        r#"<option value="STOCK"{stock_ammo_sel}>Stock ({})</option>"#,
        escape_html(stock_bullet.label())
    );
    for &bul in &BulletConstructionKind::ALL {
        let sel = if mods.ammo_load == Some(bul) {
            " selected"
        } else {
            ""
        };
        ammo_opts.push_str(&format!(
            r#"<option value="{code}"{sel}>{lbl}</option>"#,
            code = bul.code(),
            lbl = escape_html(bul.label()),
        ));
    }

    let compat = compatible_accessories_for_platform(eval.platform_size, eval.rail_system);
    let mut slot_groups_html = String::new();
    for &slot in &WeaponMountSlot::ALL {
        let items: Vec<_> = compat.iter().copied().filter(|s| s.slot == slot).collect();
        if items.is_empty() {
            continue;
        }
        let s_idx = slot as usize;
        let used = eval.rail_slots_used[s_idx];
        let max_s = eval.rail_slots_max[s_idx];
        let chips: String = items
            .into_iter()
            .map(|s| {
                let active = mods.accessories.contains(&s.id);
                let cls = if active {
                    "btn-chip active-mod"
                } else {
                    "btn-chip"
                };
                let code_js = escape_js_single_quoted_attr(s.id.code());
                let title = escape_html(&format!(
                    "{} (${}, {:.2} kg)",
                    s.notes, s.cost_usd, s.mass_kg
                ));
                format!(
                    r#"<button type="button" class="{cls}" title="{title}" onclick="window.satyaCharSheetUpdateFirearmMod('{pid_js}', 'toggle_accessory', '{code_js}')">{lbl}</button>"#,
                    lbl = escape_html(s.id.label()),
                )
            })
            .collect::<Vec<_>>()
            .join(" ");
        slot_groups_html.push_str(&format!(
            r#"<div class="char-firearm-mod-slot">
                <span class="stat-note"><strong>{slot_lbl}</strong> ({used}/{max_s})</span>
                <div class="btn-row-compact">{chips}</div>
            </div>"#,
            slot_lbl = escape_html(slot.label()),
        ));
    }

    let warn_html = if eval.mount_warnings.is_empty() {
        String::new()
    } else {
        let joined = eval
            .mount_warnings
            .iter()
            .map(|w| escape_html(w))
            .collect::<Vec<_>>()
            .join(" · ");
        format!(r#"<span class="pill pill-overt">{joined}</span>"#)
    };
    let flir_pill = if eval.grants_thermal_flir {
        r#"<span class="pill pill-active">FLIR Thermal</span>"#
    } else {
        ""
    };
    let emp_pill = if eval.has_emp_vulnerable_optics {
        r#"<span class="pill pill-muted">EMP-Sensitive Optic</span>"#
    } else {
        ""
    };
    let cuas_pill = if eval.has_smart_cuas_optic {
        r#"<span class="pill pill-active">Smart C-UAS</span>"#
    } else {
        ""
    };

    format!(
        r#"<tr class="char-firearm-mod-row">
            <td colspan="11">
                <div class="char-firearm-mod-panel">
                    <div class="char-table-title">
                        <span>Firearm Modifications · {plat} · {rail}</span>
                        <div class="btn-row-compact">
                            <span class="pill pill-muted">Aim {aim:+} Δ_tool · Snap {snap:+} Δ_tool · OAL {ext:.0}cm (Folded {fold:.0}cm) · +{mass:.2} kg · Cost {cost:+}</span>
                            {flir_pill}{cuas_pill}{emp_pill}{warn_html}
                            <button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaCharSheetUpdateFirearmMod('{pid_js}', 'reset', '')">Reset Stock</button>
                            <button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaCharSheetToggleFirearmMods('{pid_js}')">Done</button>
                        </div>
                    </div>
                    <div class="char-firearm-mod-controls">
                        <label class="inline-label" for="char-firearm-mod-muzzle">
                            <span>Muzzle</span>
                            <select id="char-firearm-mod-muzzle" onchange="window.satyaCharSheetUpdateFirearmMod('{pid_js}', 'muzzle', this.value)">{muzzle_opts}</select>
                        </label>
                        <label class="inline-label" for="char-firearm-mod-ammo">
                            <span>Loaded Cartridge</span>
                            <select id="char-firearm-mod-ammo" onchange="window.satyaCharSheetUpdateFirearmMod('{pid_js}', 'ammo_load', this.value)">{ammo_opts}</select>
                        </label>
                    </div>
                    <div class="char-firearm-mod-slots">{slot_groups_html}</div>
                </div>
            </td>
        </tr>"#,
        plat = escape_html(eval.platform_size.label()),
        rail = escape_html(eval.rail_system.label()),
        aim = eval.combined_aim_delta_tool,
        snap = eval.combined_cqb_snap_delta_tool,
        ext = eval.extended_oal_cm,
        fold = eval.folded_oal_cm,
        mass = eval.accessory_mass_kg,
        cost = eval.added_cost_usd,
    )
}

fn format_ammo_builder_bar_html(sheet: &CharacterSheetState) -> String {
    let cal_opts: String = AmmoCaliberId::ALL
        .iter()
        .map(|&cal| {
            let sel = if cal == sheet.ammo_picker_caliber {
                " selected"
            } else {
                ""
            };
            format!(
                r#"<option value="{code}"{sel}>{lbl}</option>"#,
                code = cal.code(),
                lbl = escape_html(cal.label()),
            )
        })
        .collect();

    let cont_opts: String = compatible_ammo_containers_for_caliber(sheet.ammo_picker_caliber)
        .iter()
        .map(|&cont| {
            let sel = if cont == sheet.ammo_picker_container {
                " selected"
            } else {
                ""
            };
            let rounds = rounds_per_ammo_container(sheet.ammo_picker_caliber, cont);
            format!(
                r#"<option value="{code}"{sel}>{lbl} ({rounds} rd)</option>"#,
                code = cont.code(),
                lbl = escape_html(cont.label()),
            )
        })
        .collect();

    let bullet_opts: String = BulletConstructionKind::ALL
        .iter()
        .map(|&bul| {
            let sel = if bul == sheet.ammo_picker_bullet {
                " selected"
            } else {
                ""
            };
            format!(
                r#"<option value="{code}"{sel}>{lbl}</option>"#,
                code = bul.code(),
                lbl = escape_html(bul.label()),
            )
        })
        .collect();

    let qty = sheet.ammo_picker_qty.clamp(1, 20);
    let preview = evaluate_ammo_pack_spec(StructuredAmmoId {
        caliber: sheet.ammo_picker_caliber,
        container: sheet.ammo_picker_container,
        bullet: sheet.ammo_picker_bullet,
    });
    let total_rounds = u32::from(preview.rounds) * qty;
    let total_kg = preview.mass_kg * f64::from(qty);

    format!(
        r#"<div class="char-ammo-builder-bar">
            <span class="roster-title">Ammunition &amp; Magazines by Caliber / Weapon Type:</span>
            <label class="inline-label" for="char-ammo-caliber-select">
                <span>Caliber</span>
                <select id="char-ammo-caliber-select" onchange="window.satyaCharSheetUpdateAmmoPicker('caliber', this.value)">{cal_opts}</select>
            </label>
            <label class="inline-label" for="char-ammo-container-select">
                <span>Weapon Type / Mag</span>
                <select id="char-ammo-container-select" onchange="window.satyaCharSheetUpdateAmmoPicker('container', this.value)">{cont_opts}</select>
            </label>
            <label class="inline-label" for="char-ammo-bullet-select">
                <span>Load</span>
                <select id="char-ammo-bullet-select" onchange="window.satyaCharSheetUpdateAmmoPicker('bullet', this.value)">{bullet_opts}</select>
            </label>
            <label class="inline-label" for="char-ammo-qty-input">
                <span>Qty</span>
                <input id="char-ammo-qty-input" type="number" min="1" max="20" value="{qty}" onchange="window.satyaCharSheetUpdateAmmoPicker('qty', this.value)" />
            </label>
            <button type="button" class="btn btn-sm btn-accent" onclick="window.satyaCharSheetAddStructuredAmmo()">+ Add {qty}x ({total_rounds} rds, {total_kg:.2} kg)</button>
        </div>"#
    )
}

/// Formats the Equipment Loadout section: Load-Bearing Rigs/Packs, Ranged Firearms (with live Ballistics),
/// Melee Weapons, Armor Profiles, Field/Tech/Comms/Drone/Mundane Gear, and Custom Items.
#[must_use]
pub fn format_equipment_weapons_and_armor_html(sheet: &CharacterSheetState) -> String {
    let c = &sheet.characteristics;
    let derived = c.compute_derived(0);
    let summary = sheet.compute_loadout_summary();
    let enc = summary.encumbrance;
    let dist_m = sheet.ballistic_range_m;
    let diagram_model = build_equip_diagram_model(sheet);
    let active_zone = sheet
        .selected_equip_zone
        .as_deref()
        .filter(|k| diagram_model.hotspot(k).is_some());
    let filter_active = active_zone.is_some() && sheet.equip_zone_filter_tables;
    let first_pack = first_equipped_pack_rig(sheet);
    let equip_svg = format_equipment_carry_figure_svg(&diagram_model, active_zone);
    let equip_inspector_html = format_equipment_zone_inspector_html(sheet, &diagram_model);
    let empty_filter_row = |colspan: usize| {
        format!(
            r#"<tr><td colspan="{colspan}" class="stat-note">No items in this category stored at the selected location.</td></tr>"#
        )
    };
    let row_class_attr = |row_zone: &str| -> &'static str {
        if active_zone == Some(row_zone) {
            r#" class="char-row-selected""#
        } else {
            ""
        }
    };

    let pack_drop_pill = if summary.has_pack_to_drop {
        let drop = summary.post_pack_drop_encumbrance;
        format!(
            r#"<span class="pill pill-muted">Pack-Drop Quick Release &rarr; Tier {} ({}) · Raw {:.1} kg / Eff {:.1} kg</span>"#,
            drop.tier.tier_number(),
            enc_tier_label(drop.tier.tier_number()),
            drop.raw_carried_mass_kg,
            drop.effective_load_kg,
        )
    } else {
        String::new()
    };

    let signature_pill = if summary.overt_item_count > 0 {
        format!(
            r#"<span class="pill pill-overt">Overt Tactical Signature ({} exposed)</span>"#,
            summary.overt_item_count
        )
    } else {
        r#"<span class="pill pill-concealed">Concealable / Low-Profile Loadout</span>"#.to_string()
    };

    let bulky_pill = if summary.has_unslung_bulky_load {
        r#"<span class="pill pill-overt">Awkward Unslung &gt;80cm (+1 Agility Tier)</span>"#
    } else {
        ""
    };

    let zone_chips: String = summary
        .zone_weights_kg
        .iter()
        .map(|(zone, kg)| {
            format!(
                r#"<span class="pill pill-muted"><strong>{}</strong>: {:.2} kg</span>"#,
                escape_html(zone),
                kg
            )
        })
        .collect::<Vec<_>>()
        .join(" ");

    let rig_rows: String = summary
        .containers
        .iter()
        .filter_map(|cs| {
            let row_zone = rig_hotspot_key(cs.rig_id);
            if filter_active && active_zone != Some(row_zone.as_str()) {
                return None;
            }
            let row_cls = row_class_attr(&row_zone);
            let spec = cs.rig_id.spec();
            let code_js = escape_js_single_quoted_attr(cs.rig_id.code());
            let access_str = if spec.category == LoadBearingCategory::BackpackOrBag {
                format!(
                    "Ext {}t / Adm {}t / Main {}t / Deep {}t",
                    spec.compartment_access_ticks[0],
                    spec.compartment_access_ticks[1],
                    spec.compartment_access_ticks[2],
                    spec.compartment_access_ticks[3]
                )
            } else if spec.draw_ticks_delta != 0 {
                format!("Draw {:+}t", spec.draw_ticks_delta)
            } else {
                "Standard".to_string()
            };
            let max_str = if cs.max_load_kg > 0.0 {
                format!(" / {:.0} kg max", cs.max_load_kg)
            } else {
                String::new()
            };
            let overload_badge = if cs.overloaded {
                r#" <span class="pill pill-overt">OVERLOADED</span>"#
            } else {
                ""
            };
            let conceal_badge = if spec.is_overt_impossible_to_conceal {
                r#"<span class="pill pill-overt">Impossible to Conceal</span>"#.to_string()
            } else {
                format!(
                    r#"<span class="pill pill-concealed">Concealed (Spot {:+})</span>"#,
                    spec.concealment_spot_delta_ext
                )
            };
            Some(format!(
                r#"<tr{row_cls}>
                    <td>
                        <strong>{name}</strong>
                        <div class="stat-note">${cost} · {notes}</div>
                    </td>
                    <td><span class="wiz-char-code">{cat}</span></td>
                    <td class="mono"><strong>{tot:.2} kg</strong> <span class="stat-note">({emp:.2} + {cnt:.2}{max_str})</span>{overload_badge}</td>
                    <td class="mono">{access_str}</td>
                    <td class="mono">QR {qr}t · {erg:.1}x</td>
                    <td>{conceal_badge}</td>
                    <td>
                        <button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaCharSheetModifyEquipment('remove_rig', '{code_js}')">Remove</button>
                    </td>
                </tr>"#,
                name = escape_html(cs.rig_id.label()),
                cost = spec.cost_usd,
                notes = escape_html(spec.notes),
                cat = escape_html(spec.category.label()),
                tot = cs.total_mass_kg,
                emp = cs.empty_mass_kg,
                cnt = cs.contents_mass_kg,
                qr = cs.quick_release_ticks,
                erg = spec.ergonomic_method.ergonomic_factor(),
            ))
        })
        .collect::<Vec<_>>()
        .join("");
    let rig_rows = if rig_rows.is_empty() && filter_active && !summary.containers.is_empty() {
        empty_filter_row(7)
    } else {
        rig_rows
    };

    let mut rig_options = String::new();
    for &cat in &LoadBearingCategory::ALL {
        let mut opts = String::new();
        for spec in LOAD_BEARING_CATALOG {
            if spec.category != cat {
                continue;
            }
            let cap_note = if spec.category == LoadBearingCategory::BackpackOrBag {
                format!(
                    ", Main {}t, Max {:.0}kg",
                    spec.compartment_access_ticks[2], spec.max_load_kg
                )
            } else if spec.max_load_kg > 0.0 {
                format!(", Max {:.0}kg", spec.max_load_kg)
            } else {
                String::new()
            };
            opts.push_str(&format!(
                r#"<option value="{code}">{} ({:.2}kg{cap_note})</option>"#,
                escape_html(spec.id.label()),
                spec.empty_mass_kg,
                code = spec.id.code(),
            ));
        }
        if !opts.is_empty() {
            rig_options.push_str(&format!(
                r#"<optgroup label="{}">{opts}</optgroup>"#,
                escape_html(cat.label())
            ));
        }
    }

    let ranged_rows: String = sheet
        .equipped_ranged_ids
        .iter()
        .filter_map(|r_id| {
            let eval = sheet.evaluate_equipped_firearm(r_id, dist_m)?;
            let spec = &eval.effective_spec;
            let bal = &eval.ballistics;
            let mods = sheet.firearm_mods.get(r_id).cloned().unwrap_or_default();
            let placement = resolve_ranged_placement(sheet, r_id, eval.folded_oal_cm);
            let row_zone =
                resolve_item_hotspot_key(placement.slot, placement.container, "chest", first_pack);
            if filter_active && active_zone != Some(row_zone.as_str()) {
                return None;
            }
            let row_cls = row_class_attr(&row_zone);
            let pid_js = escape_js_single_quoted_attr(r_id);
            let key = format!("ranged:{r_id}");
            let carry_cell = format_carry_controls_cell(
                &key,
                placement.slot,
                placement.container,
                &sheet.load_bearing_rigs,
            );
            let access_cell = format_access_conceal_cell(
                placement.slot,
                placement.container,
                eval.folded_oal_cm,
                eval.total_loaded_mass_kg,
            );
            let year_tag = if firearm_preset_is_2035(r_id) {
                r#" <span class="pill pill-active">2035</span>"#
            } else {
                ""
            };
            let mod_count = usize::from(mods.muzzle_device.is_some())
                + usize::from(mods.ammo_load.is_some())
                + mods.accessories.len();
            let is_expanded = sheet.expanded_firearm_mod_id.as_deref() == Some(r_id.as_str());
            let mods_btn_cls = if mod_count > 0 || is_expanded {
                "btn btn-sm btn-accent"
            } else {
                "btn btn-sm btn-secondary"
            };
            let mods_btn_lbl = if mod_count > 0 {
                format!("Mods ({mod_count})")
            } else {
                "Mods".to_string()
            };
            let mods_badge_line = if mods.is_empty() {
                String::new()
            } else {
                let mut extras = Vec::new();
                if eval.combined_aim_delta_tool != 0 {
                    extras.push(format!("Aim {:+}", eval.combined_aim_delta_tool));
                }
                if eval.combined_cqb_snap_delta_tool != 0 {
                    extras.push(format!("Snap {:+}", eval.combined_cqb_snap_delta_tool));
                }
                if eval.grants_thermal_flir {
                    extras.push("FLIR".to_string());
                }
                let extra_str = if extras.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", extras.join(", "))
                };
                format!(
                    r#"<div class="stat-note"><span class="pill pill-active">Mods: {}{}</span></div>"#,
                    escape_html(&mods.format_summary()),
                    escape_html(&extra_str),
                )
            };
            let mut row_html = format!(
                r#"<tr{row_cls}>
                    <td>
                        <strong>{name}</strong>{year_tag}
                        <div class="stat-note">{ammo} · {oal:.0}cm OAL ({bbl:.1}cm bbl) · ${cost}</div>
                        {mods_badge_line}
                    </td>
                    <td>{carry_cell}</td>
                    <td>{access_cell}</td>
                    <td class="mono">{cap} rds</td>
                    <td class="mono"><strong>{e_imp:.0} J</strong> <span class="stat-note">(Muz {e_muz:.0}J)</span></td>
                    <td class="mono"><strong>{acc:+}</strong> <span class="stat-note">(Yaw {yaw})</span></td>
                    <td class="mono"><strong>R = {rec}</strong></td>
                    <td class="mono"><strong>Imp {imp}</strong> / <strong>Pen {pen}</strong></td>
                    <td class="mono">Rel {rel:+} <span class="stat-note">({jam}t/{strip}t)</span></td>
                    <td class="mono">{wt:.2} kg</td>
                    <td>
                        <div class="btn-row-compact">
                            <button type="button" class="{mods_btn_cls}" onclick="window.satyaCharSheetToggleFirearmMods('{pid_js}')">{mods_btn_lbl}</button>
                            <button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaCharSheetQuickAddFirearmAmmo('{pid_js}')">+ Ammo</button>
                            <button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaCharSheetModifyEquipment('remove_ranged', '{pid_js}')">Remove</button>
                        </div>
                    </td>
                </tr>"#,
                name = escape_html(spec.name),
                ammo = escape_html(spec.ammo.name),
                oal = eval.folded_oal_cm,
                bbl = spec.barrel_length_cm,
                cost = spec.cost_usd + eval.added_cost_usd.max(0),
                cap = spec.capacity_rounds,
                e_imp = bal.impact_energy_joules,
                e_muz = bal.muzzle_energy_joules,
                acc = bal.accuracy_acc,
                yaw = bal.wobble_yaw_factor,
                rec = eval.effective_recoil_r,
                imp = bal.raw_ballistic_impact,
                pen = bal.base_armor_pen,
                rel = bal.reliability_rel,
                jam = bal.clear_jam_minor_ticks,
                strip = bal.strip_time_ticks,
                wt = eval.total_loaded_mass_kg,
            );
            if is_expanded {
                row_html.push_str(&format_firearm_mods_panel_html(r_id, &eval, &mods));
            }
            Some(row_html)
        })
        .collect::<Vec<_>>()
        .join("");
    let ranged_rows =
        if ranged_rows.is_empty() && filter_active && !sheet.equipped_ranged_ids.is_empty() {
            empty_filter_row(11)
        } else {
            ranged_rows
        };

    let mut ranged_options = String::new();
    for &cat in &FirearmCategory::ALL {
        let mut opts = String::new();
        for &(pid, ref spec) in CANONICAL_FIREARM_PRESETS {
            if spec.category() != cat {
                continue;
            }
            let tag = if firearm_preset_is_2035(pid) {
                "[2035] "
            } else {
                ""
            };
            opts.push_str(&format!(
                r#"<option value="{pid}">{tag}{} ({}, {:.2}kg)</option>"#,
                escape_html(spec.name),
                escape_html(spec.ammo.name),
                spec.loaded_weight_kg,
            ));
        }
        if !opts.is_empty() {
            ranged_options.push_str(&format!(
                r#"<optgroup label="{}">{opts}</optgroup>"#,
                escape_html(cat.label())
            ));
        }
    }

    let fire_modes_chips: String = RANGED_FIRE_MODES
        .iter()
        .map(|fm| {
            format!(
                r#"<span class="pill pill-muted" title="Rounds: {}-{}">{} (TC {}-{}, ΔR +{}-{})</span>"#,
                fm.min_rounds_expended,
                fm.max_rounds_expended,
                escape_html(fm.name),
                fm.min_base_tc,
                fm.max_base_tc,
                fm.min_mode_recoil_adder,
                fm.max_mode_recoil_adder,
            )
        })
        .collect::<Vec<_>>()
        .join(" ");

    let melee_rows: String = sheet
        .equipped_melee
        .iter()
        .filter_map(|&mw_id| {
            let spec = mw_id.spec();
            let idx = mw_id as usize;
            let key = format!("melee:{idx}");
            let mass_kg = mw_id.mass_kg();
            let placement = resolve_melee_placement(sheet, mw_id);
            let row_zone =
                resolve_item_hotspot_key(placement.slot, placement.container, "waist", first_pack);
            if filter_active && (mass_kg <= 0.01 || active_zone != Some(row_zone.as_str())) {
                return None;
            }
            let row_cls = if mass_kg > 0.01 {
                row_class_attr(&row_zone)
            } else {
                ""
            };
            let carry_cell = format_carry_controls_cell(
                &key,
                placement.slot,
                placement.container,
                &sheet.load_bearing_rigs,
            );
            let access_cell = format_access_conceal_cell(
                placement.slot,
                placement.container,
                crate::wasm_client::character_sheet::default_melee_length_cm(mass_kg),
                mass_kg,
            );
            let total_reach =
                derived.height_reach_edge + (c.kin - 10).div_euclid(4) + spec.max_reach;
            let base_impact = derived.pow_striking_power * spec.pow_multiplier
                + f64::from(spec.flat_trauma_or_bleed_bonus);
            let keep_out = if spec.has_keep_out_property {
                "Keep-Out (+4 Δ_ext)"
            } else {
                "Standard"
            };
            let mut mode_tags = Vec::new();
            if let Some(sw) = spec.swing_mode {
                mode_tags.push(format!("Swing: {}", sw.damage_type.label()));
            }
            if let Some(th) = spec.thrust_mode {
                mode_tags.push(format!("Thrust: {}", th.damage_type.label()));
            }
            let modes_str = mode_tags.join(" · ");
            let mut geom_tags = Vec::new();
            if spec.trap_bind_bonus > 0 {
                geom_tags.push(format!("+{} Trap", spec.trap_bind_bonus));
            }
            if spec.disarm_bonus > 0 {
                geom_tags.push(format!("+{} Disarm", spec.disarm_bonus));
            }
            let geom_str = if geom_tags.is_empty() {
                String::new()
            } else {
                format!(" · {}", geom_tags.join(" · "))
            };
            let fam_str = if spec.balance_profile == satya_engine::combat::WeaponBalanceProfile::Neutral {
                escape_html(spec.family.label())
            } else {
                format!(
                    "{} ({})",
                    escape_html(spec.family.label()),
                    escape_html(spec.balance_profile.label()),
                )
            };
            Some(format!(
                r#"<tr{row_cls}>
                    <td>
                        <strong>{name}</strong>
                        <div class="stat-note">{fam_str} · Reach {min_r}–{max_r} (Tot {total_reach:+}) · {keep_out} · +{blk} Sweep{geom_str}</div>
                        <div class="stat-note">{modes_str}</div>
                    </td>
                    <td>{carry_cell}</td>
                    <td>{access_cell}</td>
                    <td class="mono">{tc}t / {guard:+}G</td>
                    <td class="mono"><strong>{base_impact:.1}</strong></td>
                    <td class="mono">{mass_kg:.2} kg</td>
                    <td>
                        <button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaCharSheetModifyEquipment('remove_melee', '{idx}')">Remove</button>
                    </td>
                </tr>"#,
                name = escape_html(spec.name),
                min_r = spec.min_reach,
                max_r = spec.max_reach,
                tc = spec.base_tc,
                guard = spec.guard_bonus,
                blk = spec.block_sweep_force_bonus,
            ))
        })
        .collect::<Vec<_>>()
        .join("");
    let melee_rows = if melee_rows.is_empty() && filter_active && !sheet.equipped_melee.is_empty() {
        empty_filter_row(7)
    } else {
        melee_rows
    };

    let melee_options: String = MELEE_WEAPON_CATALOG
        .iter()
        .enumerate()
        .map(|(idx, spec)| {
            format!(
                r#"<option value="{idx}">{} (Reach {}-{}, TC {}, {:.2}kg)</option>"#,
                escape_html(spec.name),
                spec.min_reach,
                spec.max_reach,
                spec.base_tc,
                spec.id.mass_kg()
            )
        })
        .collect::<Vec<_>>()
        .join("");

    let armor_rows: String = sheet
        .equipped_armor
        .iter()
        .filter_map(|&ar_id| {
            let spec = ar_id.spec();
            let idx = ar_id as usize;
            let key = format!("armor:{idx}");
            let placement = resolve_armor_placement(sheet, ar_id);
            let row_zone = resolve_item_hotspot_key(
                placement.slot,
                placement.container,
                worn_armor_body_zone_key(ar_id),
                first_pack,
            );
            if filter_active && active_zone != Some(row_zone.as_str()) {
                return None;
            }
            let row_cls = row_class_attr(&row_zone);
            let carry_cell = format_carry_controls_cell(
                &key,
                placement.slot,
                placement.container,
                &sheet.load_bearing_rigs,
            );
            let exo_note = if spec.exo_load_offset_kg > 0.0 {
                format!("Powered Exo (-{:.1} kg offset)", spec.exo_load_offset_kg)
            } else if spec.heat_retention_delta > 0 {
                format!("Heat Retention +{}", spec.heat_retention_delta)
            } else {
                "Passive Armor".to_string()
            };
            Some(format!(
                r#"<tr{row_cls}>
                    <td>
                        <strong>{name}</strong>
                        <div class="stat-note">${cost} · {exo_note}</div>
                    </td>
                    <td>{carry_cell}</td>
                    <td>{zones}</td>
                    <td class="mono"><strong>PR {bal}</strong> <span class="stat-note">(Edg {edg}/Ice {ice}/Vis {vis})</span></td>
                    <td class="mono"><strong>BTD {btd}</strong></td>
                    <td class="mono">{wt:.1} kg</td>
                    <td>
                        <button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaCharSheetModifyEquipment('remove_armor', '{idx}')">Remove</button>
                    </td>
                </tr>"#,
                name = escape_html(spec.name),
                cost = spec.cost_usd,
                zones = escape_html(spec.encumbered_zones),
                bal = spec.pr_ballistic,
                edg = spec.pr_edged,
                ice = spec.pr_icepick_flechette,
                vis = spec.pr_visor_weak_spot,
                btd = spec.blunt_trauma_dampening_btd,
                wt = spec.weight_kg,
            ))
        })
        .collect::<Vec<_>>()
        .join("");
    let armor_rows = if armor_rows.is_empty() && filter_active && !sheet.equipped_armor.is_empty() {
        empty_filter_row(7)
    } else {
        armor_rows
    };

    let armor_options: String = ARMOR_CATALOG
        .iter()
        .enumerate()
        .map(|(idx, spec)| {
            format!(
                r#"<option value="{idx}">{} (Ballistic PR {}, BTD {}, {:.1}kg)</option>"#,
                escape_html(spec.name),
                spec.pr_ballistic,
                spec.blunt_trauma_dampening_btd,
                spec.weight_kg
            )
        })
        .collect::<Vec<_>>()
        .join("");

    let mut gear_rows: String = sheet
        .field_gear
        .iter()
        .filter_map(|g| {
            let (def_len, link_mode, placement) = resolve_gear_placement(sheet, &g.id);
            let worn_hint = worn_gear_body_zone_key(&g.id, &g.name);
            format_gear_or_custom_row_html(
                sheet,
                &placement,
                worn_hint,
                first_pack,
                active_zone,
                filter_active,
                GearCustomRowView {
                    item_key: CarryItemKey::Gear(&g.id),
                    name: &g.name,
                    notes: &g.notes,
                    link_mode,
                    category: &g.category,
                    unit_mass_kg: g.mass_kg,
                    length_cm: def_len,
                    tool_mod: g.tool_mod,
                    remove_action: "remove_gear",
                    remove_arg: &g.id,
                },
            )
        })
        .collect::<Vec<_>>()
        .join("");

    for c_item in &sheet.custom_items {
        let placement = resolve_custom_placement(sheet, &c_item.id);
        if let Some(html) = format_gear_or_custom_row_html(
            sheet,
            &placement,
            "waist",
            first_pack,
            active_zone,
            filter_active,
            GearCustomRowView {
                item_key: CarryItemKey::Custom(&c_item.id),
                name: &c_item.name,
                notes: &c_item.notes,
                link_mode: None,
                category: "Custom",
                unit_mass_kg: c_item.unit_mass_kg,
                length_cm: c_item.length_cm,
                tool_mod: 0,
                remove_action: "remove_custom",
                remove_arg: &c_item.id,
            },
        ) {
            gear_rows.push_str(&html);
        }
    }
    if gear_rows.is_empty()
        && filter_active
        && (!sheet.field_gear.is_empty() || !sheet.custom_items.is_empty())
    {
        gear_rows = empty_filter_row(8);
    }

    let mut gear_options = String::new();
    for cat in [
        "Smart Tech",
        "Comms/P2P",
        "Hacking/EW",
        "Drone Control",
        "Medical",
        "Optics/Survival",
        "Technical",
        "Ammunition",
        "Mundane EDC",
    ] {
        let mut opts = String::new();
        for meta in EXPANDED_FIELD_GEAR_CATALOG {
            if meta.category != cat {
                continue;
            }
            opts.push_str(&format!(
                r#"<option value="{pid}">{} ({mass:.2}kg, Δ_tool {tmod:+})</option>"#,
                escape_html(meta.name),
                pid = meta.id,
                mass = meta.mass_kg,
                tmod = meta.tool_mod,
            ));
        }
        if !opts.is_empty() {
            gear_options.push_str(&format!(r#"<optgroup label="{cat}">{opts}</optgroup>"#));
        }
    }
    let ord_opts: String = EXPLOSIVE_ORDNANCE_CATALOG
        .iter()
        .map(|o| {
            format!(
                r#"<option value="ordnance:{code}">{} ({:.2}kg, Blast {})</option>"#,
                escape_html(o.id.label()),
                o.mass_kg,
                o.peak_blast_trauma,
                code = o.id.code(),
            )
        })
        .collect();
    gear_options.push_str(&format!(
        r#"<optgroup label="Explosives &amp; Ordnance">{ord_opts}</optgroup>"#
    ));
    let nf_opts: String = NON_FIREARM_WEAPON_CATALOG
        .iter()
        .map(|w| {
            format!(
                r#"<option value="nonfirearm:{code}">{} ({:.2}kg, {:.0}m)</option>"#,
                escape_html(w.id.label()),
                w.mass_kg,
                w.effective_range_m,
                code = w.id.code(),
            )
        })
        .collect();
    gear_options.push_str(&format!(
        r#"<optgroup label="Non-Firearm &amp; Less-Lethal">{nf_opts}</optgroup>"#
    ));
    let optic_opts: String = TACTICAL_OPTICS_GEAR_CATALOG
        .iter()
        .map(|o| {
            format!(
                r#"<option value="optic:{code}">{} ({:.2}kg, Aim {:+})</option>"#,
                escape_html(o.id.label()),
                o.mass_kg,
                o.aim_delta_tool_mod,
                code = o.id.code(),
            )
        })
        .collect();
    gear_options.push_str(&format!(
        r#"<optgroup label="Weapon Optics &amp; Breaching">{optic_opts}</optgroup>"#
    ));

    let custom_slot_opts = format_slot_options_html(CarrySlotKind::CargoPantPocket);
    let custom_cont_opts = format_container_options_html(&sheet.load_bearing_rigs, None);
    let ammo_builder_html = format_ammo_builder_bar_html(sheet);

    let range_options: String = [
        (15.0, "15m (CQB / Indoor)"),
        (25.0, "25m (Standard Engagement)"),
        (50.0, "50m (Medium Urban)"),
        (150.0, "150m (Rifle Standoff)"),
        (400.0, "400m (Long-Range Overwatch)"),
    ]
    .iter()
    .map(|&(r, lbl)| {
        let sel = if (dist_m - r).abs() < 1.0 {
            " selected"
        } else {
            ""
        };
        format!(r#"<option value="{r}"{sel}>{lbl}</option>"#)
    })
    .collect::<Vec<_>>()
    .join("");

    format!(
        r#"<section class="char-sheet-section" aria-label="Equipment, Load-Bearing, Ranged Weapons, Melee Weapons, Armor &amp; Encumbrance">
            <div class="char-section-header">
                <div>
                    <h3>4. Operator Equipment Loadout: Carry Locations, Weapons, Armor &amp; 2035 Gear</h3>
                    <span class="subtitle">Track item weight, holsters/slings/pockets/packs, access timings (Ticks &amp; seconds), concealment vs. overt signature, and pack-drop encumbrance relief.</span>
                </div>
                <div class="btn-row-compact">
                    <span class="pill pill-active">
                        Load Tier {tier_num} ({tier_lbl}) · Raw {raw_kg:.2} kg / Eff {eff_kg:.2} kg (Comfort {base_kg:.1} kg · Max Drag {drag_kg:.0} kg)
                    </span>
                    {pack_drop_pill}
                    {signature_pill}
                    {bulky_pill}
                </div>
            </div>

            <div class="char-equip-overview-layout">
                <div class="char-equip-diagram-card">
                    <div id="char-equip-diagram-wrap" class="char-equip-diagram-wrap">
                        {equip_svg}
                        <div id="char-equip-hover-card" class="char-equip-hover-card" style="display:none;" role="tooltip"></div>
                    </div>
                </div>
                {equip_inspector_html}
            </div>

            <div class="char-zone-strip">
                <span class="roster-title">Weight by Carry Zone:</span>
                {zone_chips}
            </div>

            <div class="char-table-card">
                <div class="char-table-title">
                    <span>4A. Load-Bearing Equipment: Holsters, Ammo Carriers, Armor Plate Rigs &amp; Backpacks</span>
                    <div class="btn-row-compact">
                        <select id="char-add-rig-select" aria-label="Add Load-Bearing Rig or Pack">{rig_options}</select>
                        <button type="button" class="btn btn-sm btn-accent" onclick="window.satyaCharSheetModifyEquipment('add_rig', '')">+ Equip Rig / Pack</button>
                    </div>
                </div>
                <div class="char-table-scroll">
                    <table id="char-sheet-rigs-table" class="char-data-table">
                        <thead>
                            <tr>
                                <th>Rig / Holster / Pack</th>
                                <th>Category</th>
                                <th>Weight (Empty + Contents)</th>
                                <th>Access Timings</th>
                                <th>Quick-Release / Erg</th>
                                <th>Concealment</th>
                                <th>Action</th>
                            </tr>
                        </thead>
                        <tbody>{rig_rows}</tbody>
                    </table>
                </div>
            </div>

            <div class="char-table-card">
                <div class="char-table-title">
                    <span>4B. Ranged Weapons &amp; Granular Ballistics (2035 &amp; Classic Arsenal)</span>
                    <div class="model-controls-row">
                        <label class="inline-label" for="char-ballistic-range-select">
                            <span>Target Range</span>
                            <select id="char-ballistic-range-select" onchange="window.satyaCharSheetModifyEquipment('set_range', this.value)">{range_options}</select>
                        </label>
                        <select id="char-add-ranged-select" aria-label="Add Ranged Firearm">{ranged_options}</select>
                        <button type="button" class="btn btn-sm btn-accent" onclick="window.satyaCharSheetModifyEquipment('add_ranged', '')">+ Equip Firearm</button>
                    </div>
                </div>
                <div class="char-table-scroll">
                    <table id="char-sheet-ranged-table" class="char-data-table">
                        <thead>
                            <tr>
                                <th>Firearm &amp; Cartridge</th>
                                <th>Carried Where</th>
                                <th>Access &amp; Concealment</th>
                                <th>Mag</th>
                                <th>Energy @ {dist_m:.0}m</th>
                                <th>Acc / Yaw</th>
                                <th>Recoil (R)</th>
                                <th>Impact / Pen</th>
                                <th>Rel (Jam/Strip)</th>
                                <th>Mass</th>
                                <th>Action</th>
                            </tr>
                        </thead>
                        <tbody>{ranged_rows}</tbody>
                    </table>
                </div>
                <div class="roster-bar">
                    <span class="roster-title">Canonical Ranged Fire Modes (Braced when Force F &gt;= Recoil R):</span>
                    <div class="roster-chips">{fire_modes_chips}</div>
                </div>
            </div>

            <div class="char-tables-two-col">
                <div class="char-table-card">
                    <div class="char-table-title">
                        <span>4C. Melee &amp; Unarmed Weapons</span>
                        <div class="btn-row-compact">
                            <select id="char-add-melee-select" aria-label="Add Melee Weapon">{melee_options}</select>
                            <button type="button" class="btn btn-sm btn-accent" onclick="window.satyaCharSheetModifyEquipment('add_melee', '')">+ Add Melee</button>
                        </div>
                    </div>
                    <div class="char-table-scroll">
                        <table id="char-sheet-melee-table" class="char-data-table">
                            <thead>
                                <tr>
                                    <th>Melee Weapon</th>
                                    <th>Carried Where</th>
                                    <th>Access / Conceal</th>
                                    <th>TC / Guard</th>
                                    <th>Impact</th>
                                    <th>Mass</th>
                                    <th>Action</th>
                                </tr>
                            </thead>
                            <tbody>{melee_rows}</tbody>
                        </table>
                    </div>
                </div>

                <div class="char-table-card">
                    <div class="char-table-title">
                        <span>4D. Armor Profiles (PR vs. BABT)</span>
                        <div class="btn-row-compact">
                            <select id="char-add-armor-select" aria-label="Add Armor">{armor_options}</select>
                            <button type="button" class="btn btn-sm btn-accent" onclick="window.satyaCharSheetModifyEquipment('add_armor', '')">+ Equip Armor</button>
                        </div>
                    </div>
                    <div class="char-table-scroll">
                        <table id="char-sheet-armor-table" class="char-data-table">
                            <thead>
                                <tr>
                                    <th>Armor Profile</th>
                                    <th>Carried Where</th>
                                    <th>Protected Zones</th>
                                    <th>Ballistic PR</th>
                                    <th>Blunt BTD</th>
                                    <th>Mass</th>
                                    <th>Action</th>
                                </tr>
                            </thead>
                            <tbody>{armor_rows}</tbody>
                        </table>
                    </div>
                </div>
            </div>

            <div class="char-table-card">
                <div class="char-table-title">
                    <span>4E. Field Tech, Comms, Hacking, Drone Control, Ordnance &amp; Mundane EDC</span>
                    <div class="btn-row-compact">
                        <select id="char-add-gear-select" aria-label="Add Field Gear">{gear_options}</select>
                        <button type="button" class="btn btn-sm btn-accent" onclick="window.satyaCharSheetModifyEquipment('add_gear', '')">+ Add Gear</button>
                    </div>
                </div>
                {ammo_builder_html}
                <div class="char-table-scroll">
                    <table id="char-sheet-gear-table" class="char-data-table">
                        <thead>
                            <tr>
                                <th>Equipment / Kit</th>
                                <th>Category</th>
                                <th>Qty</th>
                                <th>Carried Where</th>
                                <th>Access &amp; Concealment</th>
                                <th>Mass (Ergonomic)</th>
                                <th>Tool Mod</th>
                                <th>Action</th>
                            </tr>
                        </thead>
                        <tbody>{gear_rows}</tbody>
                    </table>
                </div>
                <div class="char-custom-item-bar">
                    <input id="char-custom-item-name" type="text" placeholder="Custom item (e.g., Zip Ties, Burner Key)" aria-label="Custom item name" />
                    <input id="char-custom-item-kg" type="number" step="0.01" min="0" value="0.20" aria-label="Custom item mass kg" />
                    <select id="char-custom-item-slot" aria-label="Custom item carry slot">{custom_slot_opts}</select>
                    <select id="char-custom-item-container" aria-label="Custom item container">{custom_cont_opts}</select>
                    <input id="char-custom-item-notes" type="text" placeholder="Notes (optional)" aria-label="Custom item notes" />
                    <button type="button" class="btn btn-sm btn-accent" onclick="window.satyaCharSheetAddCustomItem()">+ Add Custom Item</button>
                </div>
            </div>
        </section>"#,
        tier_num = enc.tier.tier_number(),
        tier_lbl = enc_tier_label(enc.tier.tier_number()),
        raw_kg = enc.raw_carried_mass_kg,
        eff_kg = enc.effective_load_kg,
        base_kg = enc.base_comfort_load_kg,
        drag_kg = enc.max_deadlift_drag_limit_kg,
    )
}
