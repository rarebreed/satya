//! Pure host-testable HTML formatters for the 4-Category Equipment Builder
//! (`#notebook-pane-equipment` / `#equip-builder-stage-container`).

use std::fmt::Write;

use crate::wasm_client::dom::{escape_html, escape_js_single_quoted_attr};
use crate::wasm_client::equipment_builder::{
    EQUIPMENT_PRESETS, EquipmentBuilderCategory, EquipmentBuilderState, EquipmentWeaponMode,
};
use satya_engine::{
    AiArchitectureParadigm, BuildOutcomeQuality, CodedEnum, DroneModuleId,
    PhysicalHackingInterfaceId, WeaponAccessoryId, WeaponMountSlot,
    evaluate_anti_tank_weapon_design, evaluate_comms_ew_system_design,
    evaluate_custom_drone_design, evaluate_portable_compute_design,
    evaluate_weapon_with_rail_accessories,
};

/// Initial SSR HTML for `#equip-builder-stage-container`.
#[must_use]
pub fn default_equipment_builder_html() -> String {
    format_equipment_builder_html(&EquipmentBuilderState::default())
}

fn render_enum_select<T: CodedEnum + PartialEq>(
    out: &mut String,
    id: &str,
    label: &str,
    field: &str,
    selected: T,
) {
    let f_attr = escape_js_single_quoted_attr(field);
    let _ = write!(
        out,
        r#"<label class="equip-field"><span>{}</span><select id="{}" onchange="window.satyaEquipUpdateField('{}', this.value)">"#,
        escape_html(label),
        escape_html(id),
        f_attr,
    );
    for &item in T::ALL {
        let sel = if item == selected { " selected" } else { "" };
        let _ = write!(
            out,
            r#"<option value="{}"{}>{}</option>"#,
            escape_html(item.code()),
            sel,
            escape_html(item.label()),
        );
    }
    out.push_str("</select></label>");
}

fn render_text_input(out: &mut String, id: &str, label: &str, field: &str, value: &str) {
    let _ = write!(
        out,
        r#"<label class="equip-field equip-field-wide"><span>{}</span><input id="{}" type="text" value="{}" onchange="window.satyaEquipUpdateField('{}', this.value)"/></label>"#,
        escape_html(label),
        escape_html(id),
        escape_html(value),
        escape_js_single_quoted_attr(field),
    );
}

fn render_number_input(
    out: &mut String,
    id: &str,
    label: &str,
    field: &str,
    value: &str,
    (min, max, step): (&str, &str, &str),
) {
    let _ = write!(
        out,
        r#"<label class="equip-field"><span>{}</span><input id="{}" type="number" value="{}" min="{}" max="{}" step="{}" onchange="window.satyaEquipUpdateField('{}', this.value)"/></label>"#,
        escape_html(label),
        escape_html(id),
        escape_html(value),
        escape_html(min),
        escape_html(max),
        escape_html(step),
        escape_js_single_quoted_attr(field),
    );
}

fn render_checkbox_chip(
    out: &mut String,
    group: &str,
    code: &str,
    label: &str,
    checked: bool,
    detail: &str,
) {
    let chk = if checked { " checked" } else { "" };
    let cls = if checked {
        "equip-check-chip active"
    } else {
        "equip-check-chip"
    };
    let _ = write!(
        out,
        r#"<label class="{}" title="{}"><input type="checkbox"{} onchange="window.satyaEquipToggleOption('{}', '{}')"/><span>{}</span></label>"#,
        cls,
        escape_html(detail),
        chk,
        escape_js_single_quoted_attr(group),
        escape_js_single_quoted_attr(code),
        escape_html(label),
    );
}

fn render_metric_row(out: &mut String, k: &str, v: &str) {
    let _ = write!(
        out,
        r#"<div class="equip-spec-row"><span>{}</span><strong>{}</strong></div>"#,
        escape_html(k),
        escape_html(v),
    );
}

fn render_warnings_and_quirks(
    out: &mut String,
    warnings: &[String],
    quirks: &[satya_engine::PrototypeQuirkId],
) {
    if !warnings.is_empty() {
        out.push_str(r#"<div class="equip-alert-box">"#);
        for w in warnings {
            let _ = write!(out, "<div>⚠ {}</div>", escape_html(w));
        }
        out.push_str("</div>");
    }
    if !quirks.is_empty() {
        out.push_str(r#"<div class="equip-quirk-box"><strong>Prototype Quirks:</strong> "#);
        for (idx, q) in quirks.iter().enumerate() {
            if idx > 0 {
                out.push_str(" · ");
            }
            out.push_str(&escape_html(q.label()));
        }
        out.push_str("</div>");
    }
}

fn render_workshop_section(out: &mut String, st: &EquipmentBuilderState) {
    out.push_str(r#"<div class="equip-section"><h4>Workshop, Clock & Build Quality</h4><div class="equip-grid">"#);
    render_enum_select(
        out,
        "equip-workshop-select",
        "Workshop Facility Tier",
        "workshop",
        st.fab.workshop,
    );
    render_enum_select(
        out,
        "equip-complexity-select",
        "Project Clock Complexity",
        "complexity",
        st.fab.complexity,
    );
    let outcome_val = match st.fab.build_outcome {
        BuildOutcomeQuality::MasterworkExtraordinary => "masterwork",
        BuildOutcomeQuality::RushedOrBreached => "rushed",
        BuildOutcomeQuality::CleanStandard => "clean",
    };
    let _ = write!(
        out,
        r#"<label class="equip-field"><span>Build Outcome</span><select id="equip-outcome-select" onchange="window.satyaEquipUpdateField('build_outcome', this.value)"><option value="clean"{}>Clean Standard</option><option value="masterwork"{}>Masterwork Extraordinary (+1)</option><option value="rushed"{}>Rushed / Floor Breach (+Quirk)</option></select></label>"#,
        if outcome_val == "clean" {
            " selected"
        } else {
            ""
        },
        if outcome_val == "masterwork" {
            " selected"
        } else {
            ""
        },
        if outcome_val == "rushed" {
            " selected"
        } else {
            ""
        },
    );
    out.push_str("</div></div>");
}

/// Renders the complete interactive 4-category Equipment Builder workspace.
#[must_use]
pub fn format_equipment_builder_html(st: &EquipmentBuilderState) -> String {
    let mut out = String::with_capacity(8192);
    out.push_str(r#"<div class="equip-builder-shell">"#);

    // Category tabs + preset dropdown + action buttons
    out.push_str(r#"<div class="equip-subtab-bar" role="tablist" aria-label="Equipment Builder Categories">"#);
    for cat in EquipmentBuilderCategory::ALL {
        let active = cat == st.active_category;
        let cls = if active {
            "btn btn-sm btn-accent"
        } else {
            "btn btn-sm btn-secondary"
        };
        let _ = write!(
            out,
            r#"<button type="button" id="equip-cat-btn-{}" class="{}" onclick="window.satyaEquipSelectCategory('{}')">{}</button>"#,
            cat.slug(),
            cls,
            cat.slug(),
            escape_html(cat.label()),
        );
    }
    out.push_str("</div>");

    out.push_str(r#"<div class="equip-preset-bar"><label class="inline-label" for="equip-builder-preset-select"><span>Quick Preset</span><select id="equip-builder-preset-select" onchange="window.satyaEquipLoadPreset(this.value)">"#);
    for (pid, _cat, plabel) in EQUIPMENT_PRESETS {
        let sel = if *pid == st.selected_preset_id {
            " selected"
        } else {
            ""
        };
        let _ = write!(
            out,
            r#"<option value="{}"{}>{}</option>"#,
            escape_html(pid),
            sel,
            escape_html(plabel),
        );
    }
    out.push_str(
        r#"</select></label><div class="btn-row-compact"><button type="button" id="btn-equip-add-sheet" class="btn btn-sm btn-accent" onclick="window.satyaEquipAddToCharacterSheet()">Add to Character Sheet</button><button type="button" id="btn-equip-export-json" class="btn btn-sm btn-secondary" onclick="window.satyaEquipExportJson()">Export JSON</button></div></div>"#,
    );

    out.push_str(r#"<div class="equip-workbench">"#);
    out.push_str(r#"<div class="equip-config-col">"#);
    match st.active_category {
        EquipmentBuilderCategory::Weapons => render_weapons_config(&mut out, st),
        EquipmentBuilderCategory::Drones => render_drones_config(&mut out, st),
        EquipmentBuilderCategory::CommsEw => render_comms_ew_config(&mut out, st),
        EquipmentBuilderCategory::PortableComputing => render_compute_config(&mut out, st),
    }
    render_workshop_section(&mut out, st);
    out.push_str("</div>");

    out.push_str(r#"<div class="equip-spec-col">"#);
    match st.active_category {
        EquipmentBuilderCategory::Weapons => render_weapons_spec(&mut out, st),
        EquipmentBuilderCategory::Drones => render_drones_spec(&mut out, st),
        EquipmentBuilderCategory::CommsEw => render_comms_ew_spec(&mut out, st),
        EquipmentBuilderCategory::PortableComputing => render_compute_spec(&mut out, st),
    }
    out.push_str("</div></div></div>");
    out
}

fn render_weapons_config(out: &mut String, st: &EquipmentBuilderState) {
    out.push_str(
        r#"<div class="equip-section"><h4>Platform Size & Frame</h4><div class="equip-grid">"#,
    );
    let active_name = if st.firearm.mode == EquipmentWeaponMode::AntiTank {
        &st.anti_tank.name
    } else {
        &st.firearm.name
    };
    render_text_input(
        out,
        "equip-weapon-name",
        "Weapon Designation",
        "weapon_name",
        active_name,
    );
    render_enum_select(
        out,
        "equip-weapon-size",
        "Man-Portable Size Class",
        "weapon_size",
        st.firearm.size,
    );
    out.push_str("</div></div>");

    if st.firearm.mode == EquipmentWeaponMode::AntiTank {
        out.push_str(r#"<div class="equip-section"><h4>Anti-Tank Launcher, Warhead & Guidance</h4><div class="equip-grid">"#);
        render_enum_select(
            out,
            "equip-at-launcher",
            "Launcher Architecture",
            "at_launcher",
            st.anti_tank.launcher,
        );
        render_enum_select(
            out,
            "equip-at-warhead",
            "Warhead Payload",
            "at_warhead",
            st.anti_tank.warhead,
        );
        render_enum_select(
            out,
            "equip-at-guidance",
            "Sight / Guidance Suite",
            "at_guidance",
            st.anti_tank.guidance,
        );
        out.push_str("</div></div>");
        return;
    }

    out.push_str(r#"<div class="equip-section"><h4>Action, Caliber, Feed & Barrel</h4><div class="equip-grid">"#);
    render_enum_select(
        out,
        "equip-wpn-caliber",
        "Cartridge Caliber",
        "weapon_caliber",
        st.firearm.caliber,
    );
    render_enum_select(
        out,
        "equip-wpn-bullet",
        "Bullet Construction",
        "weapon_bullet",
        st.firearm.bullet,
    );
    render_enum_select(
        out,
        "equip-wpn-action",
        "Action Mechanism",
        "weapon_action",
        st.firearm.action,
    );
    render_enum_select(
        out,
        "equip-wpn-feed",
        "Ammunition Feed",
        "weapon_feed",
        st.firearm.feed,
    );
    render_number_input(
        out,
        "equip-wpn-cap",
        "Magazine / Belt Capacity",
        "weapon_capacity",
        &st.firearm.capacity.to_string(),
        ("1", "250", "1"),
    );
    render_number_input(
        out,
        "equip-wpn-barrel-cm",
        "Barrel Length (cm)",
        "weapon_barrel_cm",
        &format!("{:.1}", st.firearm.barrel_cm),
        ("4", "110", "0.5"),
    );
    render_number_input(
        out,
        "equip-wpn-oal-cm",
        "Overall Length (cm)",
        "weapon_oal_cm",
        &format!("{:.1}", st.firearm.oal_cm),
        ("12", "160", "0.5"),
    );
    render_number_input(
        out,
        "equip-wpn-mass-kg",
        "Unloaded Mass (kg)",
        "weapon_unloaded_kg",
        &format!("{:.2}", st.firearm.unloaded_kg),
        ("0.4", "20", "0.05"),
    );
    render_enum_select(
        out,
        "equip-wpn-mount",
        "Barrel Mounting",
        "weapon_barrel_mount",
        st.firearm.barrel_mount,
    );
    render_enum_select(
        out,
        "equip-wpn-muzzle",
        "Muzzle Device",
        "weapon_muzzle",
        st.firearm.muzzle,
    );
    render_enum_select(
        out,
        "equip-wpn-cog",
        "Center of Gravity",
        "weapon_cog",
        st.firearm.cog,
    );
    render_number_input(
        out,
        "equip-wpn-range",
        "Test Range (m)",
        "weapon_eval_range_m",
        &format!("{:.0}", st.firearm.eval_range_m),
        ("1", "2500", "10"),
    );
    out.push_str("</div></div>");

    out.push_str(
        r#"<div class="equip-section"><h4>Picatinny / M-LOK Rail Architecture &amp; Tactical Accessories</h4><div class="equip-grid">"#,
    );
    render_enum_select(
        out,
        "equip-wpn-rail-system",
        "Rail System (Picatinny / M-LOK)",
        "weapon_rail_system",
        st.firearm.rail_system,
    );
    out.push_str("</div>");

    let slot_limits = st
        .firearm
        .rail_system
        .effective_slot_limits(st.firearm.size);
    let rail_spec = st.firearm.rail_system.spec();
    let defaults = st.firearm.size.defaults();
    let mut slot_used = [0u8; 5];
    for acc in &st.firearm.accessories {
        let idx = acc.spec().slot as usize;
        slot_used[idx] = slot_used[idx].saturating_add(1);
    }

    for &slot in WeaponMountSlot::ALL.iter() {
        let idx = slot as usize;
        let used = slot_used[idx];
        let max_slots = slot_limits[idx];
        let _ = write!(
            out,
            r#"<div class="equip-rail-group"><div class="equip-rail-group-head"><span>{}</span><span class="equip-rail-slot-pill">{}/{} slots</span></div><div class="equip-chip-grid">"#,
            escape_html(slot.label()),
            used,
            max_slots,
        );
        for &acc in WeaponAccessoryId::ALL.iter() {
            let s = acc.spec();
            if s.slot != slot {
                continue;
            }
            let checked = st.firearm.accessories.contains(&acc);
            let long_rail_blocked = match slot {
                WeaponMountSlot::TopOptic | WeaponMountSlot::InlineThermal => {
                    s.requires_long_rail
                        && !(rail_spec.allows_long_rail && defaults.allows_long_rail_thermal)
                }
                WeaponMountSlot::SideRail | WeaponMountSlot::Underbarrel => {
                    s.requires_long_rail && !rail_spec.allows_long_rail
                }
                WeaponMountSlot::Stock => false,
            };
            let unavailable = max_slots == 0
                || long_rail_blocked
                || (s.requires_underbarrel_ordnance && !defaults.allows_underbarrel_ordnance);
            let chk = if checked { " checked" } else { "" };
            let cls = if checked {
                "equip-check-chip active"
            } else if unavailable {
                "equip-check-chip disabled-slot"
            } else {
                "equip-check-chip"
            };
            let _ = write!(
                out,
                r#"<label class="{}" title="{}"><input type="checkbox"{} onchange="window.satyaEquipToggleOption('weapon_accessory', '{}')"/><span>{} ({:.2}kg, ${})</span></label>"#,
                cls,
                escape_html(s.notes),
                chk,
                escape_js_single_quoted_attr(acc.code()),
                escape_html(acc.label()),
                s.mass_kg,
                s.cost_usd,
            );
        }
        out.push_str("</div></div>");
    }
    out.push_str("</div>");
}

fn render_weapons_spec(out: &mut String, st: &EquipmentBuilderState) {
    out.push_str(r#"<div class="equip-spec-card"><h4>Engineering Spec &amp; Ballistics</h4>"#);
    if st.firearm.mode == EquipmentWeaponMode::AntiTank {
        let ev = evaluate_anti_tank_weapon_design(&st.anti_tank);
        render_metric_row(out, "Designation", &st.anti_tank.name);
        render_metric_row(
            out,
            "Armor Pen (PR / RHA)",
            &format!("PR {} (~{} mm RHA)", ev.armor_pen_pr, ev.rha_pen_mm),
        );
        render_metric_row(
            out,
            "Blast / Frag Radius",
            &format!("{} Trauma · {:.1} m", ev.blast_trauma, ev.frag_radius_m),
        );
        render_metric_row(
            out,
            "Effective / Min Arming",
            &format!("{:.0} m / {:.0} m", ev.effective_range_m, ev.min_arming_m),
        );
        render_metric_row(
            out,
            "Backblast Hazard",
            &format!(
                "{:.0} m ({})",
                ev.backblast_danger_m,
                if ev.confined_space_safe {
                    "Soft-Launch OK"
                } else {
                    "NO Indoor Fire!"
                }
            ),
        );
        render_metric_row(
            out,
            "Aim Tool Mod",
            &format!("{:+} Δ_tool", ev.aim_delta_tool_mod),
        );
        render_metric_row(
            out,
            "Total Mass / OAL",
            &format!("{:.2} kg · {:.0} cm", ev.total_mass_kg, ev.oal_cm),
        );
        render_metric_row(
            out,
            "Reload / Clock",
            &format!(
                "{}t · {} successes",
                ev.reload_ticks, ev.clock_target_successes
            ),
        );
        render_metric_row(
            out,
            "Cost / [Access]",
            &format!("${} · {}", ev.estimated_cost_usd, ev.access_class.label()),
        );
        render_warnings_and_quirks(out, &[], &ev.quirks);
        out.push_str("</div>");
        return;
    }

    let bp = st.firearm_blueprint();
    let res = evaluate_weapon_with_rail_accessories(
        &bp,
        st.firearm.size,
        st.firearm.rail_system,
        &st.firearm.accessories,
        st.firearm.eval_range_m,
    );
    let b = &res.base.ballistics;
    render_metric_row(out, "Designation", &st.firearm.name);
    render_metric_row(out, "Rail System", res.rail_system.label());
    render_metric_row(
        out,
        "Rail Slots Used",
        &format!(
            "Top {}/{} · Thm {}/{} · Side {}/{} · UB {}/{} · Stk {}/{}",
            res.rail_slots_used[0],
            res.rail_slots_max[0],
            res.rail_slots_used[1],
            res.rail_slots_max[1],
            res.rail_slots_used[2],
            res.rail_slots_max[2],
            res.rail_slots_used[3],
            res.rail_slots_max[3],
            res.rail_slots_used[4],
            res.rail_slots_max[4],
        ),
    );
    render_metric_row(
        out,
        &format!("Energy @ {:.0} m", st.firearm.eval_range_m),
        &format!(
            "{} J (Muzzle {} J)",
            b.impact_energy_joules.round() as i64,
            b.muzzle_energy_joules.round() as i64
        ),
    );
    render_metric_row(
        out,
        "Terminal Impact / Pen",
        &format!(
            "Impact {} · Armor Pen PR {}",
            b.raw_ballistic_impact, b.base_armor_pen
        ),
    );
    render_metric_row(
        out,
        "Accuracy / Wobble",
        &format!(
            "Acc {:+} · Wobble {} · Rel {:+}",
            b.accuracy_acc, b.wobble_yaw_factor, b.reliability_rel
        ),
    );
    render_metric_row(
        out,
        "Optic Aim / CQB Snap",
        &format!(
            "{:+} Aim Δ_tool · {:+} CQB Δ_tool{}",
            res.combined_aim_delta_tool,
            res.combined_cqb_snap_delta_tool,
            if res.has_smart_cuas_optic {
                " · Smart C-UAS (-4 vs UAV)"
            } else {
                ""
            }
        ),
    );
    render_metric_row(
        out,
        "Recoil / Thermal FLIR",
        &format!(
            "R {} · FLIR: {}",
            res.effective_recoil_r,
            if res.grants_thermal_flir { "Yes" } else { "No" }
        ),
    );
    render_metric_row(
        out,
        "Loaded Mass",
        &format!(
            "{:.2} kg (+{:.2} kg rails)",
            res.total_loaded_mass_kg, res.accessory_mass_kg
        ),
    );
    render_metric_row(
        out,
        "OAL (Extended / Folded)",
        &format!(
            "{:.1} cm / {:.1} cm",
            res.extended_oal_cm, res.folded_oal_cm
        ),
    );
    render_metric_row(
        out,
        "Jam / Strip Ticks",
        &format!(
            "{}t minor / {}t major / {}t strip",
            b.clear_jam_minor_ticks, b.clear_jam_major_ticks, b.strip_time_ticks
        ),
    );
    render_metric_row(
        out,
        "Clock / Cost / [Access]",
        &format!(
            "{} succ · ${} · {}",
            res.base.project_clock_target_successes,
            res.total_cost_usd,
            res.access_class.label()
        ),
    );
    render_warnings_and_quirks(out, &res.mount_warnings, &res.base.quirks);
    out.push_str("</div>");
}

fn render_drones_config(out: &mut String, st: &EquipmentBuilderState) {
    out.push_str(r#"<div class="equip-section"><h4>Chassis, Locomotion & Optics</h4><div class="equip-grid">"#);
    render_text_input(
        out,
        "equip-drone-name",
        "Drone Designation",
        "drone_name",
        &st.drone.name,
    );
    render_enum_select(
        out,
        "equip-drone-chassis",
        "Chassis (Quadruped / VTOL / Non-VTOL)",
        "drone_chassis",
        st.drone.chassis,
    );
    render_enum_select(
        out,
        "equip-drone-optics",
        "Optics & Sensor Gimbal",
        "drone_optics",
        st.drone.optics,
    );
    render_number_input(
        out,
        "equip-drone-armor",
        "Extra Armor Plating (+PR)",
        "drone_extra_pr",
        &st.drone.extra_armor_pr.to_string(),
        ("0", "4", "1"),
    );
    out.push_str("</div></div>");

    out.push_str(r#"<div class="equip-section"><h4>Powerplant, Thermal Cooling & Artificial Muscles</h4><div class="equip-grid">"#);
    render_enum_select(
        out,
        "equip-drone-power",
        "Battery Chemistry / ICE Powerplant",
        "drone_powerplant",
        st.drone.powerplant,
    );
    render_enum_select(
        out,
        "equip-drone-cooling",
        "Thermal Dissipation / Cooling",
        "drone_cooling",
        st.drone.cooling,
    );
    render_enum_select(
        out,
        "equip-drone-actuator",
        "Actuators / Artificial Muscles",
        "drone_actuator",
        st.drone.actuator,
    );
    out.push_str("</div></div>");

    out.push_str(
        r#"<div class="equip-section"><h4>Control Link & Autonomy</h4><div class="equip-grid">"#,
    );
    render_enum_select(
        out,
        "equip-drone-link",
        "Control Link Mode",
        "drone_control_link",
        st.drone.control_link,
    );
    render_enum_select(
        out,
        "equip-drone-eccm",
        "RF Link Hardening (ECCM)",
        "drone_rf_eccm",
        st.drone.rf_eccm_tier,
    );
    render_number_input(
        out,
        "equip-drone-fiber",
        "Fiber Tether Spool (km)",
        "drone_fiber_km",
        &format!("{:.1}", st.drone.fiber_spool_km),
        ("0.5", "20", "0.5"),
    );
    let _ = write!(
        out,
        r#"<label class="equip-field"><span>Onboard AI 2.0 Core</span><select id="equip-drone-ai" onchange="window.satyaEquipUpdateField('drone_onboard_ai', this.value)"><option value="NONE"{}>None (Pure Teleop / MCU)</option>"#,
        if st.drone.onboard_ai.is_none() {
            " selected"
        } else {
            ""
        },
    );
    for &ai in AiArchitectureParadigm::ALL.iter() {
        let sel = if st.drone.onboard_ai == Some(ai) {
            " selected"
        } else {
            ""
        };
        let _ = write!(
            out,
            r#"<option value="{}"{}>{}</option>"#,
            escape_html(ai.code()),
            sel,
            escape_html(ai.label()),
        );
    }
    out.push_str("</select></label>");
    out.push_str("</div><div class=\"equip-chip-grid\">");
    render_checkbox_chip(
        out,
        "drone_flag",
        "emp_hardened",
        "EMP-Hardened Avionics (8t Reboot vs 40t)",
        st.drone.emp_hardened,
        "Shields flight controller and power bus against arc/EMP surges.",
    );
    out.push_str("</div></div>");

    out.push_str(r#"<div class="equip-section"><h4>Hardpoint Modules (Comms / Utility / Weapons)</h4><div class="equip-chip-grid">"#);
    for &m_id in DroneModuleId::ALL.iter() {
        let m = m_id.spec();
        let checked = st.drone.modules.contains(&m_id);
        render_checkbox_chip(
            out,
            "drone_module",
            m_id.code(),
            &format!(
                "[{}] {} ({:.2}kg, {:.0}W)",
                m.mount_category.label().split(' ').next().unwrap_or("Mod"),
                m.name,
                m.mass_kg,
                m.power_draw_w
            ),
            checked,
            &format!("Cost ${} · {}", m.cost_usd, m.access_class.label()),
        );
    }
    out.push_str("</div></div>");
}

fn render_drones_spec(out: &mut String, st: &EquipmentBuilderState) {
    let ev = evaluate_custom_drone_design(&st.drone);
    out.push_str(r#"<div class="equip-spec-card"><h4>Drone Telemetry &amp; Thermal Budget</h4>"#);
    render_metric_row(out, "Designation", &st.drone.name);
    render_metric_row(out, "Locomotion", ev.locomotion.label());
    render_metric_row(
        out,
        "Payload / Total Mass",
        &format!(
            "{:.2} / {:.2} kg ({:.0}%{})",
            ev.payload_mass_kg,
            ev.max_payload_kg,
            ev.payload_utilization_ratio * 100.0,
            if ev.airworthy_or_mobile {
                ""
            } else {
                " OVERLOAD"
            }
        ),
    );
    render_metric_row(out, "Total Mass", &format!("{:.2} kg", ev.total_mass_kg));
    render_metric_row(
        out,
        "Energy / Draw / Endurance",
        &format!(
            "{:.0} Wh · {:.0} W · {:.1} min",
            ev.total_energy_wh, ev.total_power_draw_w, ev.endurance_min
        ),
    );
    render_metric_row(
        out,
        "Thermal Budget",
        &format!(
            "{:.0} W heat / {:.0} W cap ({:+.0}%{})",
            ev.waste_heat_w,
            ev.cooling_capacity_w,
            ev.thermal_margin_pct,
            if ev.thermal_throttling {
                " THROTTLED"
            } else {
                ""
            }
        ),
    );
    render_metric_row(
        out,
        "Top Speed / Armor",
        &format!(
            "{:.1} m/s · PR {} / SI {}",
            ev.effective_top_speed_mps, ev.chassis_pr, ev.structural_integrity_si
        ),
    );
    render_metric_row(
        out,
        "Acoustic / LWIR / RF DF",
        &format!(
            "HEA {:+} · LWIR {:+} · R_DF {}",
            ev.acoustic_hea_mod, ev.lwir_thermal_signature_mod, ev.rf_beacon_r_df
        ),
    );
    render_metric_row(
        out,
        "RF-Jam Immune / Sensors",
        &format!(
            "{} · Obs {:+} · Manip {:+}",
            if ev.immune_to_rf_jamming { "YES" } else { "No" },
            ev.observe_delta_tool,
            ev.manipulation_delta_tool
        ),
    );
    render_metric_row(
        out,
        "Hardpoints Used",
        &format!(
            "Comms {}/{} · Util {}/{} · Wpn {}/{}",
            ev.comms_slots_used,
            ev.comms_slots_max,
            ev.utility_slots_used,
            ev.utility_slots_max,
            ev.weapon_slots_used,
            ev.weapon_slots_max
        ),
    );
    render_metric_row(
        out,
        "Clock / Cost / [Access]",
        &format!(
            "{} succ · ${} · {}",
            ev.clock_target_successes,
            ev.total_cost_usd,
            ev.access_class.label()
        ),
    );
    render_warnings_and_quirks(out, &ev.warnings, &ev.quirks);
    out.push_str("</div>");
}

fn render_comms_ew_config(out: &mut String, st: &EquipmentBuilderState) {
    out.push_str(r#"<div class="equip-section"><h4>EMF Medium, Range Band & Antenna</h4><div class="equip-grid">"#);
    render_text_input(
        out,
        "equip-ew-name",
        "System Designation",
        "ew_name",
        &st.comms_ew.name,
    );
    render_enum_select(
        out,
        "equip-ew-role",
        "Primary EW Role",
        "ew_role",
        st.comms_ew.primary_role,
    );
    render_enum_select(
        out,
        "equip-ew-emf",
        "EMF / Optical Medium",
        "ew_emf",
        st.comms_ew.emf_medium,
    );
    render_enum_select(
        out,
        "equip-ew-range",
        "Range Band",
        "ew_range",
        st.comms_ew.range_band,
    );
    render_enum_select(
        out,
        "equip-ew-antenna",
        "Antenna / Aperture",
        "ew_antenna",
        st.comms_ew.antenna,
    );
    render_number_input(
        out,
        "equip-ew-power",
        "Target EW Power (1-6)",
        "ew_power",
        &st.comms_ew.requested_ew_power.to_string(),
        ("1", "6", "1"),
    );
    render_number_input(
        out,
        "equip-ew-bat",
        "Battery Pack (Wh)",
        "ew_battery_wh",
        &format!("{:.0}", st.comms_ew.battery_wh),
        ("10", "2000", "10"),
    );
    out.push_str("</div></div>");

    out.push_str(r#"<div class="equip-section"><h4>AI 2.0 Cognitive Spectrum, ECCW & Cryptography</h4><div class="equip-grid">"#);
    render_enum_select(
        out,
        "equip-ew-eccm",
        "ECCM Link Hardening",
        "ew_eccm",
        st.comms_ew.eccm_hardening,
    );
    render_enum_select(
        out,
        "equip-ew-ai",
        "AI 2.0 Spectrum Co-Processor",
        "ew_ai",
        st.comms_ew.ai_coprocessor,
    );
    render_enum_select(
        out,
        "equip-ew-crypto",
        "Encryption Suite (2035)",
        "ew_crypto",
        st.comms_ew.crypto_suite,
    );
    out.push_str("</div><div class=\"equip-chip-grid\">");
    render_checkbox_chip(
        out,
        "ew_flag",
        "sniffer",
        "Passive Wideband Signal Sniffer",
        st.comms_ew.include_passive_sniffer,
        "0 R_DF passive RF packet/metadata capture.",
    );
    render_checkbox_chip(
        out,
        "ew_flag",
        "df_array",
        "Passive DF Triangulation Array",
        st.comms_ew.include_df_array,
        "Locates hidden StingRays, jammers & drone transmitters.",
    );
    render_checkbox_chip(
        out,
        "ew_flag",
        "active_jammer",
        "Active ECW Jammer Stage",
        st.comms_ew.include_active_jammer,
        "Enables active barrage or cognitive reactive jamming.",
    );
    render_checkbox_chip(
        out,
        "ew_flag",
        "rf_baffled",
        "RF Stealth Baffling (-2 R_DF)",
        st.comms_ew.rf_stealth_baffled,
        "Shielded RF choke attenuates spurious sideband harmonics.",
    );
    render_checkbox_chip(
        out,
        "ew_flag",
        "tempest",
        "TEMPEST EM Shielded Enclosure",
        st.comms_ew.tempest_shielded,
        "Prevents near-field EM side-channel key leakage.",
    );
    out.push_str("</div></div>");
}

fn render_comms_ew_spec(out: &mut String, st: &EquipmentBuilderState) {
    let ev = evaluate_comms_ew_system_design(&st.comms_ew);
    let emf_spec = st.comms_ew.emf_medium.spec();
    out.push_str(r#"<div class="equip-spec-card"><h4>Comms, Spectrum & Crypto Telemetry</h4>"#);
    render_metric_row(out, "Designation", &st.comms_ew.name);
    render_metric_row(
        out,
        "Band / Wall Penetration",
        &format!(
            "{} · {}",
            emf_spec.band_label,
            emf_spec.wall_penetration.label()
        ),
    );
    render_metric_row(
        out,
        "Effective Range / Throughput",
        &format!("{:.0} m · {}", ev.effective_range_m, ev.bandwidth_summary),
    );
    render_metric_row(
        out,
        "Draw (Idle RX / Active TX)",
        &format!(
            "{:.1} W / {:.1} W",
            ev.idle_rx_power_w, ev.active_tx_power_w
        ),
    );
    render_metric_row(
        out,
        "Runtime (RX / TX)",
        &format!(
            "{:.1} min / {:.1} min",
            ev.battery_endurance_rx_min, ev.battery_endurance_tx_min
        ),
    );
    render_metric_row(
        out,
        "P_ECM / P_ECCM / SIGINT",
        &format!(
            "{} / {} / {:+} Δ_tool",
            ev.ecm_power, ev.eccm_rating, ev.sigint_delta_tool
        ),
    );
    render_metric_row(
        out,
        "RF DF Exposure / Jam Immune",
        &format!(
            "+{} R_DF · {}",
            ev.rf_df_exposure,
            if ev.rf_jam_immune {
                "Immune (Optical/Fiber)"
            } else {
                "RF Susceptible"
            }
        ),
    );
    render_metric_row(out, "Crypto Posture", ev.crypto_posture_note);
    render_metric_row(
        out,
        "Mass / Clock / Cost",
        &format!(
            "{:.2} kg · {} succ · ${}",
            ev.total_mass_kg, ev.base_ew.clock_target_successes, ev.estimated_cost_usd
        ),
    );
    render_metric_row(out, "[Access] Gate", ev.access_class.label());
    render_warnings_and_quirks(out, &ev.warnings, &ev.base_ew.quirks);
    out.push_str("</div>");
}

fn render_compute_config(out: &mut String, st: &EquipmentBuilderState) {
    out.push_str(r#"<div class="equip-section"><h4>Form Factor, Processing & Storage</h4><div class="equip-grid">"#);
    render_text_input(
        out,
        "equip-cmp-name",
        "Rig Designation",
        "cmp_name",
        &st.compute.name,
    );
    render_enum_select(
        out,
        "equip-cmp-ff",
        "2035 Form Factor",
        "cmp_form_factor",
        st.compute.form_factor,
    );
    render_enum_select(
        out,
        "equip-cmp-acc",
        "Compute / FPGA Accelerator",
        "cmp_accelerator",
        st.compute.accelerator,
    );
    render_enum_select(
        out,
        "equip-cmp-storage",
        "NVMe Storage Array",
        "cmp_storage",
        st.compute.storage,
    );
    render_number_input(
        out,
        "equip-cmp-aux-bat",
        "Aux Battery Pack (Wh)",
        "cmp_aux_bat_wh",
        &format!("{:.0}", st.compute.aux_battery_wh),
        ("0", "1500", "20"),
    );
    out.push_str("</div><div class=\"equip-chip-grid\">");
    render_checkbox_chip(
        out,
        "cmp_flag",
        "killswitches",
        "Hardware RF/Mic/Cam Killswitches",
        st.compute.hardware_killswitches,
        "-1 OPSEC Delta_tool against forensic/RF sweeps.",
    );
    render_checkbox_chip(
        out,
        "cmp_flag",
        "zeroize",
        "Crypto Zeroize Deadman Wipe",
        st.compute.crypto_zeroize_deadman,
        "Instant hardware key destruction on tamper/capture.",
    );
    render_checkbox_chip(
        out,
        "cmp_flag",
        "emp",
        "EMP / Faraday Shielded Chassis",
        st.compute.emp_faraday_chassis,
        "Protects storage & accelerators from EMP surges.",
    );
    out.push_str("</div></div>");

    out.push_str(r#"<div class="equip-section"><h4>Specialized Air-Gap & Physical Bus Interfaces</h4><div class="equip-chip-grid">"#);
    for &iface_id in PhysicalHackingInterfaceId::ALL.iter() {
        let s = iface_id.spec();
        let checked = st.compute.interfaces.contains(&iface_id);
        render_checkbox_chip(
            out,
            "cmp_interface",
            iface_id.code(),
            &format!(
                "{} ({:+} Hack, ${})",
                iface_id.label(),
                s.hack_delta_tool,
                s.cost_usd
            ),
            checked,
            &format!(
                "{:.2} kg · {:.1} W · {}",
                s.mass_kg,
                s.power_draw_w,
                s.access_class.label()
            ),
        );
    }
    out.push_str("</div></div>");
}

fn render_compute_spec(out: &mut String, st: &EquipmentBuilderState) {
    let ev = evaluate_portable_compute_design(&st.compute);
    out.push_str(r#"<div class="equip-spec-card"><h4>Portable Compute & Air-Gap Readiness</h4>"#);
    render_metric_row(out, "Designation", &st.compute.name);
    render_metric_row(
        out,
        "Compute / Unified RAM",
        &format!(
            "{:.0} TOPS · {} GB RAM",
            ev.effective_tops, ev.effective_ram_gb
        ),
    );
    render_metric_row(
        out,
        "Storage / Bus Bays",
        &format!(
            "{} TB NVMe · {}/{} Ports",
            ev.effective_storage_tb, ev.ports_used, ev.ports_max
        ),
    );
    render_metric_row(
        out,
        "Power & Thermal",
        &format!(
            "{:.1} W idle / {:.1} W peak (Cap {:.1} W{})",
            ev.idle_power_w,
            ev.peak_load_power_w,
            ev.thermal_cap_w,
            if ev.thermally_throttled {
                " THROTTLED"
            } else {
                ""
            }
        ),
    );
    render_metric_row(
        out,
        "Battery Runtime",
        &format!(
            "{:.0} Wh · {:.0} min idle / {:.0} min peak",
            ev.total_battery_wh, ev.runtime_idle_min, ev.runtime_peak_min
        ),
    );
    render_metric_row(
        out,
        "Air-Gap SCADA Tap",
        &format!(
            "{} ({:+} Intrusion Δ_tool · {:+} OPSEC Δ_tool)",
            if ev.air_gap_scada_ready {
                "PHYSICAL TAP READY"
            } else {
                "NO PHYSICAL BUS TAP"
            },
            ev.intrusion_delta_tool,
            ev.opsec_delta_tool
        ),
    );
    let ai_list = if ev.compatible_local_ai_models.is_empty() {
        "None (Thin Client / HUD Only)".to_string()
    } else {
        ev.compatible_local_ai_models.join(", ")
    };
    render_metric_row(out, "Local AI 2.0 Fit", &ai_list);
    render_metric_row(
        out,
        "Mass / Size / EMP",
        &format!(
            "{:.2} kg · {:.0} cm · EMP: {}",
            ev.total_mass_kg,
            ev.length_cm,
            if ev.emp_hardened {
                "Hardened"
            } else {
                "Exposed"
            }
        ),
    );
    render_metric_row(
        out,
        "Clock / Cost / [Access]",
        &format!(
            "{} succ · ${} · {}",
            ev.clock_target_successes,
            ev.estimated_cost_usd,
            ev.access_class.label()
        ),
    );
    render_warnings_and_quirks(out, &ev.warnings, &ev.quirks);
    out.push_str("</div>");
}
