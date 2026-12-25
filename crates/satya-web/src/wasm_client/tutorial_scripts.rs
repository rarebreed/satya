//! Deterministic scenario scripts for Guided Tutorial Mode:
//! - Track 1 (`stairwell_melee`): *Guide 05 · Stairwell Melee Brawl* (Ticks `0 -> 44`) using a compact
//!   concrete [`PropKind::SwitchbackStairwell`] core, wall-mounted [`PropKind::WiringJunctionBox`],
//!   Mateo Vance (`mateo_vance`), and a corporate SecOps guard.
//! - Track 2 (`parking_deck_firefight`): *Guide 06 · Parking-Deck Firefight & Triage* (Ticks `0 -> 66`)
//!   built directly on [`SectorPreset::ParkingGarage`] (`1F` deck + aligned [`PropKind::SwitchbackStairwell`]
//!   escape shaft), Mateo Vance, Dr. Amara Okafor, Linnea Cho, and Cartel Gunmen.

use crate::wasm_client::character_sheet::{AnatomicalZoneState, CharacterSheetState};
use crate::wasm_client::notebook::NotebookTab;
use crate::wasm_client::state::PlannedCombatActionState;
use crate::wasm_client::tutorial::{
    TutorialChatItem, TutorialFocusTarget, TutorialStep, TutorialTrack, TutorialTrackId,
};
use satya_engine::{
    BoneFractureStatus, CombatPostureMode, CombatTechniqueId, HemorrhageGrade, HitLocationId,
    MartialStyleId, MeasureBand, OpeningTier, PhysiologicalStatusCondition, Triad,
};
use satya_maps::map_dressing::make_prop_at_cm;
use satya_maps::tactical_map::{SectorPreset, build_procedural_map_request};
use satya_schema::{
    ChannelContext, ChatMessageEvent, CombatStance, CombatantTickEntry, EdgeSide, EventMetadata,
    GmMapUpdateRequest, MapPointCm, MapSurfaceFeature, MapWallEdge, MaterialClass,
    MechanicEventType, MessageVisibility, OutcomeTier, Participant, PropKind, SessionMode,
    SessionNpcEntry, SessionRole, SurfaceFeatureKind, SurfaceShapeKind, TokenPlacement,
    TokenStanceKind, TokenVisualSpec, TtrpgMechanicsEvent, WallEdgeKind,
};

const BASE_EPOCH_US: i64 = 1_765_560_000_000_000;

fn meta(seq: i64, subject: &str, secs: i64) -> EventMetadata {
    let ts = BASE_EPOCH_US + secs * 1_000_000;
    EventMetadata {
        event_id: format!("tut-ev-{seq:03}"),
        sequence_num: seq,
        schema_subject: subject.to_string(),
        schema_version: 1,
        schema_fingerprint_crc64: Vec::new(),
        session_id: "tutorial-sim".to_string(),
        session_mode: SessionMode::Ttrpg,
        client_timestamp_us: ts,
        ingest_timestamp_us: ts,
        timezone_offset_min: -300,
    }
}

fn chat_item(
    seq: i64,
    secs: i64,
    sender: &Participant,
    ctx: ChannelContext,
    body: &str,
) -> TutorialChatItem {
    TutorialChatItem::Chat(ChatMessageEvent {
        metadata: meta(seq, "com.satya.events.ChatMessageEvent", secs),
        message_id: format!("tut-msg-{seq:03}"),
        sender: sender.clone(),
        visibility: MessageVisibility::Public,
        recipients: Vec::new(),
        channel_context: ctx,
        reply_to_message_id: None,
        body: body.to_string(),
        char_count: body.chars().count() as i32,
        word_count: body.split_whitespace().count() as i32,
        composition_time_ms: 850,
        is_edited: false,
    })
}

#[allow(clippy::too_many_arguments)]
fn mech_item(
    seq: i64,
    secs: i64,
    actor: &Participant,
    skill: &str,
    dice: Vec<i32>,
    c: i32,
    tn_eff: i32,
    successes: i32,
    outcome: OutcomeTier,
    stance: Option<CombatStance>,
    tick_cost: Option<i32>,
    fatigue: i32,
    shock: f32,
    notes: &str,
) -> TutorialChatItem {
    TutorialChatItem::Mechanics(TtrpgMechanicsEvent {
        metadata: meta(seq, "com.satya.events.TtrpgMechanicsEvent", secs),
        mechanic_type: MechanicEventType::CombatAction,
        actor: actor.clone(),
        target_participants: Vec::new(),
        skill_name: Some(skill.to_string()),
        attribute_tn: Some(c),
        difficulty_rating: Some(tn_eff),
        dice_rolled_d20: dice,
        successes_counted: successes,
        outcome_tier: outcome,
        action_time_factor: Some(1.0),
        action_time_cost: tick_cost,
        action_count_cost: tick_cost,
        combat_stance: stance,
        fatigue_level: fatigue,
        wound_shock_index: shock,
        notes: Some(notes.to_string()),
    })
}

#[allow(clippy::too_many_arguments)]
fn place_tok(
    map: &mut GmMapUpdateRequest,
    id: &str,
    label: &str,
    x_m: f32,
    y_m: f32,
    preset: &str,
    color_hex: &str,
    facing_deg: i32,
    stance: TokenStanceKind,
) {
    let px_cm = (x_m * 100.0).round() as i32;
    let py_cm = (y_m * 100.0).round() as i32;
    map.tokens.push(TokenPlacement {
        entity_id: id.to_string(),
        label: label.to_string(),
        x: x_m.floor() as i32,
        y: y_m.floor() as i32,
        visibility: MessageVisibility::Public,
    });
    map.token_visuals.push(TokenVisualSpec {
        entity_id: id.to_string(),
        model_preset: preset.to_string(),
        color_hex: color_hex.to_string(),
        facing_deg: facing_deg.rem_euclid(360),
        elevation_cm: 0,
        stance_pose: stance,
        portrait_url: None,
        pos_x_cm: Some(px_cm),
        pos_y_cm: Some(py_cm),
        floor_index: 0,
    });
}

fn npc_stub(id: &str, name: &str, role: &str, cond: &str, summary: &str) -> SessionNpcEntry {
    SessionNpcEntry {
        character_id: id.to_string(),
        character_name: name.to_string(),
        callsign_or_role: role.to_string(),
        age_years: 32,
        public_summary: summary.to_string(),
        apparent_condition: cond.to_string(),
        ..Default::default()
    }
}

fn rect_surf(kind: SurfaceFeatureKind, x0: i32, y0: i32, x1: i32, y1: i32, seed: u32) -> MapSurfaceFeature {
    MapSurfaceFeature {
        kind,
        shape: SurfaceShapeKind::Polygon,
        points_cm: vec![
            MapPointCm::new(x0 * 100, y0 * 100),
            MapPointCm::new(x1 * 100, y0 * 100),
            MapPointCm::new(x1 * 100, y1 * 100),
            MapPointCm::new(x0 * 100, y1 * 100),
        ],
        width_cm: 0,
        border_style_cm: 0,
        variant_seed: seed,
        tint_rgb: None,
    }
}

fn build_stairwell_base_map() -> GmMapUpdateRequest {
    let mut map = build_procedural_map_request(
        "tut-stairwell-05",
        SectorPreset::OfficeFloor,
        Some("Guide 05 · Stairwell & Switchback Core (1F)"),
        12,
        10,
        5,
    );
    map.theme_preset = Some("industrial_stairwell".to_string());
    map.floors.clear();
    map.active_floor = 0;
    map.tokens.clear();
    map.token_visuals.clear();

    // Disjoint stairwell concrete landing + adjoining linoleum hallway.
    map.surfaces = vec![
        rect_surf(SurfaceFeatureKind::ConcreteWalk, 0, 0, 6, 10, 11),
        rect_surf(SurfaceFeatureKind::LinoleumCheckFloor, 6, 0, 12, 10, 12),
    ];

    // Perimeter concrete & drywall shell with central stairwell partition and heavy steel fire door.
    let mut edges = Vec::new();
    for x in 0..12 {
        edges.push(MapWallEdge {
            x,
            y: 0,
            side: EdgeSide::North,
            kind: WallEdgeKind::Wall,
            material: MaterialClass::ReinforcedConcrete,
        });
        edges.push(MapWallEdge {
            x,
            y: 10,
            side: EdgeSide::North,
            kind: WallEdgeKind::Wall,
            material: MaterialClass::ReinforcedConcrete,
        });
    }
    for y in 0..10 {
        edges.push(MapWallEdge {
            x: 0,
            y,
            side: EdgeSide::West,
            kind: WallEdgeKind::Wall,
            material: MaterialClass::ReinforcedConcrete,
        });
        edges.push(MapWallEdge {
            x: 12,
            y,
            side: EdgeSide::West,
            kind: WallEdgeKind::Wall,
            material: MaterialClass::Drywall,
        });
        // Stairwell fire wall along x=6 with open fire door at y=4 and y=5.
        let kind = if y == 4 || y == 5 {
            WallEdgeKind::DoorOpen
        } else {
            WallEdgeKind::Wall
        };
        let mat = if y == 4 || y == 5 {
            MaterialClass::SheetSteel
        } else {
            MaterialClass::ReinforcedConcrete
        };
        edges.push(MapWallEdge {
            x: 6,
            y,
            side: EdgeSide::West,
            kind,
            material: mat,
        });
    }
    map.wall_edges = edges;

    // Compact right-angle SwitchbackStairwell + wall conduit box + extinguisher + hallway trash can.
    map.props = vec![
        make_prop_at_cm(PropKind::SwitchbackStairwell, 200, 200, 0, None, 101),
        make_prop_at_cm(PropKind::WiringJunctionBox, 100, 880, 180, None, 102),
        make_prop_at_cm(PropKind::FireExtinguisher, 540, 260, 0, None, 103),
        make_prop_at_cm(PropKind::IndoorTrashCan, 1080, 180, 0, None, 104),
        make_prop_at_cm(PropKind::FilingCabinet, 950, 80, 180, None, 105),
        make_prop_at_cm(PropKind::StructuralPillar, 600, 800, 0, None, 106),
    ];
    map
}

#[allow(clippy::too_many_arguments)]
fn combatant(
    id: &str,
    name: &str,
    role: &str,
    ooda: i32,
    next_tick: u32,
    stance: &str,
    fatigue: i32,
    shock: i32,
    zone: &str,
) -> CombatantTickEntry {
    CombatantTickEntry {
        entity_id: id.to_string(),
        display_name: name.to_string(),
        role_or_faction: role.to_string(),
        ooda_score: ooda,
        next_action_tick: next_tick,
        active_stance: Some(stance.to_string()),
        fatigue_level: fatigue,
        wound_shock: shock,
        grid_x: None,
        grid_y: None,
        zone_label: Some(zone.to_string()),
        visibility: MessageVisibility::Public,
        ..Default::default()
    }
}

fn planned(tech: CombatTechniqueId, t: i32, c: i32, f: i32, p_eff: i32, tc: i32, label: &str) -> PlannedCombatActionState {
    PlannedCombatActionState {
        technique: Some(tech),
        triad: Triad::new(t, c, f),
        p_eff,
        effective_tc: Some(tc),
        valid: true,
        archetype_label: Some(label.to_string()),
        ..Default::default()
    }
}

#[allow(clippy::too_many_arguments)]
fn planned_melee(
    tech: CombatTechniqueId,
    t: i32,
    c: i32,
    f: i32,
    p_eff: i32,
    tc: i32,
    label: &str,
    posture: CombatPostureMode,
    measure: MeasureBand,
    opening: OpeningTier,
    martial_style: Option<MartialStyleId>,
    post_action_guard: Option<i32>,
    commitment_exposure: i32,
) -> PlannedCombatActionState {
    PlannedCombatActionState {
        technique: Some(tech),
        triad: Triad::new(t, c, f),
        p_eff,
        effective_tc: Some(tc),
        valid: true,
        archetype_label: Some(label.to_string()),
        posture,
        measure,
        opening,
        martial_style,
        post_action_guard,
        commitment_exposure,
        ..Default::default()
    }
}

fn build_stairwell_melee_track() -> TutorialTrack {
    let gm = Participant::ai_gm("tutorial-sim", "gemini-4-hydrogen", "tactical_gm");
    let mateo = Participant::human("u-mateo", "mateo_vance", "Mateo Vance", SessionRole::Player);
    let npc_guard = npc_stub(
        "npc-guard",
        "Kovacs (Translucent SecOps)",
        "Hostile Guard",
        "Steady · Aggressive · Baton (R_eff 5)",
        "1.90 m, 91 kg supervisor armed with an expandable steel baton (Reach 2, R_eff 5). Not Ground Trained.",
    );
    let mut npc_guard_winded = npc_guard.clone();
    npc_guard_winded.apparent_condition = "Rage · Fatigue 1 · Facial Shock (WS 1)".to_string();
    let mut npc_guard_down = npc_guard.clone();
    npc_guard_down.apparent_condition = "GroundNeutral · Prone (-4 T_max) · WS 3".to_string();
    let npc_bauer = npc_stub(
        "npc-bauer",
        "Bauer (Backup SecOps)",
        "Hostile Guard",
        "Steady · Stun Baton · Doorway",
        "Reinforcement guard unlocking the lower garage door at Tick 31.",
    );

    let timeline = vec![
        chat_item(
            1,
            2,
            &gm,
            ChannelContext::GmNarration,
            "**Scene:** The stairwell fire door swings open into a cold concrete landing wrapped around a **Switchback Stairwell** core. Supervisor **Kovacs** (`1.90 m`, `91 kg`) blocks the landing in **`Aggressive`** posture with an expandable steel baton (`R_eff = 5`).",
        ),
        chat_item(
            2,
            6,
            &mateo,
            ChannelContext::InCharacter,
            "*I hold my gun holstered to keep `Heat 2` silent, dropping into **`Neutral`** posture at **`OuterEdge` (*Maai*)**:* **\"Put the baton down, Kovacs. Nobody gets paid enough for a trip down these stairs.\"**",
        ),
        chat_item(
            3,
            10,
            &mateo,
            ChannelContext::OutOfCharacter,
            "From **`OuterEdge`**, rushing with a short `Punch` (`R_eff 2 < 5`) triggers **`ReachBlitzStopHit`**—so Mateo snaps a **`0`-Exertion `Neutral` `Probe`** (`T8/C11/F2`, `3 Ticks -> Tick 6`, `PAG 14`), winning `Pocket` with a **`Clean` Opening (*Suki*)** while Kovacs winds up an **`Aggressive` Naked `Swing`** (`2T/4C/11F -> Tick 16`, **`Exposure 11 -> PAG 0`**).",
        ),
        mech_item(
            4,
            14,
            &mateo,
            "Clean-Opening Interrupt Jab (Punch)",
            vec![13, 9, 10, 7, 8, 7],
            13,
            18,
            3,
            OutcomeTier::ExtraordinarySuccess,
            Some(CombatStance::Maneuver),
            Some(3),
            0,
            0.0,
            "Tick 6 -> Tick 9! Clean Opening collapses Decide->0 (-2 TC, -4 Δ_ext, Exposure halved 2->1, PAG 9). 3 vs 0 successes inflicts Tier 2 Facial Shock + WS 1 and spoils Kovacs's Tick 16 swing.",
        ),
        mech_item(
            5,
            22,
            &mateo,
            "Neutral Parry & Armed Reflex Counter",
            vec![4, 11, 6, 12, 7, 10],
            13,
            18,
            4,
            OutcomeTier::ExtraordinarySuccess,
            Some(CombatStance::Stability),
            Some(6),
            0,
            0.0,
            "Tick 14 -> Tick 20! Kovacs enters Rage (forced Aggressive, 5T/2C/8F Naked Swing, PAG 0) and whiffs into Mateo's 0-Exertion Neutral Parry (Guard 14) -> 2× Seize-Initiative (+8t to Tick 32) + NakedAttackCounter Clean Opening in Clinch!",
        ),
        mech_item(
            6,
            32,
            &mateo,
            "Kuzushi Hip Throw (Wrestling N=2, Ground Trained)",
            vec![15, 11, 10, 6],
            11,
            20,
            2,
            OutcomeTier::ExtraordinarySuccess,
            Some(CombatStance::Power),
            Some(10),
            0,
            0.0,
            "Tick 20 -> Tick 30! Disarm & Lock are Locked by Mateo's styles, so he cashes in the Clean Opening on Throw (T3/C8/F4, Exposure halved->1). 2 vs 0 slams Kovacs into GroundNeutral Prone (-4 T_max, WS 3, baton dropped).",
        ),
        chat_item(
            7,
            44,
            &gm,
            ChannelContext::GmNarration,
            "**Tick 44 (11.00s):** Backup guard **Bauer** opens the lower door at `Tick 31`, but Mateo's narrow chokepoint (`+2` Outnumbered relief -> `0` tax) + uphill edge (`-2 Δ_ext`) and wedged fire door let the crew exit cleanly with **zero gunshots fired**.",
        ),
    ];

    let mateo_fresh = CharacterSheetState::from_preset("mateo_vance");

    let mut mateo_winded = mateo_fresh.clone();
    mateo_winded.fatigue_level = 1;
    mateo_winded.exertion_marks = 0;
    mateo_winded.hit_zones[HitLocationId::UpperArmElbowForearm as usize] = AnatomicalZoneState {
        location: HitLocationId::UpperArmElbowForearm,
        wound_tier: 1,
        bone_status: BoneFractureStatus::Intact,
        bleed_grade: HemorrhageGrade::Grade0None,
    };
    mateo_winded.wound_shock_index = 0;

    let mut mateo_finish = mateo_winded.clone();
    mateo_finish.exertion_marks = 0;
    mateo_finish.fatigue_level = 1;

    let mut map_s0 = build_stairwell_base_map();
    place_tok(&mut map_s0, "u-mateo", "Mateo Vance", 7.4, 4.6, "civilian_unarmed", "#38bdf8", 270, TokenStanceKind::TacticalAdvance);
    place_tok(&mut map_s0, "npc-guard", "Kovacs (SecOps)", 3.8, 5.2, "security_handgun", "#f87171", 90, TokenStanceKind::Standing);

    let mut map_s3 = build_stairwell_base_map();
    place_tok(&mut map_s3, "u-mateo", "Mateo Vance", 5.2, 4.8, "civilian_unarmed", "#38bdf8", 255, TokenStanceKind::TacticalAdvance);
    place_tok(&mut map_s3, "npc-guard", "Kovacs (SecOps)", 4.3, 5.1, "security_handgun", "#f87171", 75, TokenStanceKind::Standing);

    let mut map_s4 = build_stairwell_base_map();
    place_tok(&mut map_s4, "u-mateo", "Mateo Vance", 4.6, 4.9, "civilian_unarmed", "#38bdf8", 250, TokenStanceKind::Kneeling);
    place_tok(&mut map_s4, "npc-guard", "Kovacs (SecOps)", 4.1, 5.2, "security_handgun", "#f87171", 70, TokenStanceKind::TacticalAdvance);

    let mut map_s6 = build_stairwell_base_map();
    place_tok(&mut map_s6, "u-mateo", "Mateo Vance", 4.2, 4.8, "civilian_unarmed", "#38bdf8", 215, TokenStanceKind::Standing);
    place_tok(&mut map_s6, "npc-guard", "Kovacs (SecOps)", 3.8, 5.6, "security_handgun", "#f87171", 15, TokenStanceKind::Prone);

    let mut map_s7 = build_stairwell_base_map();
    place_tok(&mut map_s7, "u-mateo", "Mateo Vance", 4.5, 4.9, "civilian_unarmed", "#38bdf8", 180, TokenStanceKind::Standing);
    place_tok(&mut map_s7, "npc-guard", "Kovacs (SecOps)", 3.8, 5.7, "security_handgun", "#f87171", 15, TokenStanceKind::Prone);
    place_tok(&mut map_s7, "npc-bauer", "Bauer (SecOps)", 6.4, 5.8, "security_handgun", "#fb923c", 315, TokenStanceKind::TacticalAdvance);

    let comb_start = vec![
        combatant("u-mateo", "Mateo Vance", "Player", 12, 3, "NEUTRAL · PROBE (OuterEdge)", 0, 0, "Fire Door Threshold"),
        combatant("npc-guard", "Kovacs (SecOps)", "Enemy", 10, 5, "AGGRESSIVE · SWING (R_eff 5)", 0, 0, "Stairwell Landing"),
    ];
    let comb_clinch = vec![
        combatant("u-mateo", "Mateo Vance", "Player", 12, 20, "NEUTRAL · PARRY (T7/C10/F2)", 1, 0, "Pocket -> Clinch"),
        combatant("npc-guard", "Kovacs (SecOps)", "Enemy", 10, 24, "RAGE · AGGRESSIVE SWING (PAG 0)", 1, 1, "Pocket -> Clinch"),
    ];
    let comb_throw = vec![
        combatant("u-mateo", "Mateo Vance", "Player", 12, 30, "CLEAN COUNTER · THROW (Kuzushi)", 1, 0, "Clinch -> GroundNeutral"),
        combatant("npc-guard", "Kovacs (SecOps)", "Enemy", 10, 38, "GROUND NEUTRAL · PRONE (-4 T_max)", 1, 3, "Stairwell Landing"),
    ];
    let comb_end = vec![
        combatant("u-mateo", "Mateo Vance", "Player", 12, 44, "DEFENSIVE · CHOKEPOINT EXIT", 1, 0, "Upper Stairwell Landing"),
        combatant("npc-guard", "Kovacs (SecOps)", "Enemy", 10, 99, "PRONE / STUNNED (Disarmed)", 1, 3, "Stairwell Landing"),
        combatant("npc-bauer", "Bauer (SecOps)", "Enemy", 10, 37, "BLOCKED AT DOORWAY", 0, 0, "Lower Landing"),
    ];

    let steps = vec![
        TutorialStep {
            phase_badge: "SETUP · OUTER EDGE",
            title: "Stairwell Maai, Effective Reach (R_eff) & Postures",
            narrative_markdown: "Mateo pushes into the concrete **Switchback Stairwell** at **`OuterEdge` (*Maai*)**.\n\n**Kovacs (`1.90 m`, `91 kg`)** holds an expandable baton (**`R_eff = 5`**) in **`Aggressive`** posture (`-2 Guard, -1 Attack TC`), while Mateo (`1.78 m`, unarmed `Punch R_eff = 2`) holds **`Neutral`** (`+1 Guard`, **Armed Reflex Counter**). Rushing straight in with a Punch would trigger a **`ReachBlitzStopHit`**!",
            hover_hint: "Inspect the Task Drawer's new Combat Posture, Measure Band, Opening (Suki), and Martial Style selectors.",
            active_tab: NotebookTab::Maps,
            character_section: None,
            focus_target: TutorialFocusTarget::MapAndChat,
            map_snapshot: map_s0.clone(),
            selected_token_id: Some("u-mateo".to_string()),
            combat_round: 1,
            combat_tick: 0,
            combatants: comb_start.clone(),
            session_npcs: vec![npc_guard.clone()],
            character_sheet: Some(mateo_fresh.clone()),
            planned_action: Some(planned_melee(
                CombatTechniqueId::Probe,
                8,
                11,
                2,
                21,
                3,
                "Tempo + Control",
                CombatPostureMode::Neutral,
                MeasureBand::OuterEdge,
                OpeningTier::None,
                Some(MartialStyleId::MuayThaiKickboxing),
                Some(14),
                0,
            )),
            drawer_skill_name: Some("Boxing, Kickboxing & Striking"),
            drawer_skill_n: Some(3),
            drawer_control_c: Some(13),
            drawer_delta_ext: 0,
            chat_count: 2,
        },
        TutorialStep {
            phase_badge: "OODA TICK 3 · STYLES",
            title: "Count-Up Clock & Martial Style Curricula",
            narrative_markdown: "Mateo enters the Count-Up Clock at **Tick 3 (`OODA 12`)** vs. Kovacs at **Tick 5 (`OODA 10`)**.\n\nNotice **Martial Style Gates**: Mateo cross-trains **`Muay Thai / Kickboxing (N=3)`** + **`Wrestling (N=2, Ground Trained)`**—so `Probe`, `Parry`, and `Throw` are **`Unlocked`**, while **`Disarm`** (`Wrestling N=3`) and **`Lock`** (`BJJ N=2`) stay **`Locked`**!",
            hover_hint: "Check the Combat Tracker pills showing Posture, Measure Band, and Post-Action Guard (PAG).",
            active_tab: NotebookTab::Combat,
            character_section: None,
            focus_target: TutorialFocusTarget::CombatTracker,
            map_snapshot: map_s0.clone(),
            selected_token_id: Some("u-mateo".to_string()),
            combat_round: 1,
            combat_tick: 3,
            combatants: comb_start.clone(),
            session_npcs: vec![npc_guard.clone()],
            character_sheet: None,
            planned_action: Some(planned_melee(
                CombatTechniqueId::Probe,
                8,
                11,
                2,
                21,
                3,
                "Tempo + Control",
                CombatPostureMode::Neutral,
                MeasureBand::OuterEdge,
                OpeningTier::None,
                Some(MartialStyleId::MuayThaiKickboxing),
                Some(14),
                0,
            )),
            drawer_skill_name: Some("Boxing, Kickboxing & Striking"),
            drawer_skill_n: Some(3),
            drawer_control_c: Some(13),
            drawer_delta_ext: 0,
            chat_count: 3,
        },
        TutorialStep {
            phase_badge: "TICK 3 · PROBE",
            title: "0-Exertion Neutral Probe Creates a Clean Opening (Suki)",
            narrative_markdown: "In the **Task Drawer**, Mateo snaps a **`0`-Exertion `Neutral` `Probe`** (`8T / 11C / 2F`, `Base TC 5 -> Effective 3 Ticks`, **`Post-Action Guard 14`**) at **`OuterEdge`**.\n\nScoring `2` net successes steps Mateo cleanly past Kovacs's baton tip into **`Pocket`** with a **`Clean` Opening (*Suki*)** (`TC_decide -> 0`, `-2 TC`, `-4 Δ_ext`, `½ Exposure`)!",
            hover_hint: "Try switching Martial Style or Measure Band in the drawer later to watch Locked / Clinch legality checks trigger live.",
            active_tab: NotebookTab::Maps,
            character_section: None,
            focus_target: TutorialFocusTarget::TaskDrawer,
            map_snapshot: map_s0,
            selected_token_id: Some("u-mateo".to_string()),
            combat_round: 1,
            combat_tick: 3,
            combatants: comb_start,
            session_npcs: vec![npc_guard.clone()],
            character_sheet: None,
            planned_action: Some(planned_melee(
                CombatTechniqueId::Probe,
                8,
                11,
                2,
                21,
                3,
                "Tempo + Control",
                CombatPostureMode::Neutral,
                MeasureBand::OuterEdge,
                OpeningTier::None,
                Some(MartialStyleId::MuayThaiKickboxing),
                Some(14),
                0,
            )),
            drawer_skill_name: Some("Boxing, Kickboxing & Striking"),
            drawer_skill_n: Some(3),
            drawer_control_c: Some(13),
            drawer_delta_ext: 0,
            chat_count: 4,
        },
        TutorialStep {
            phase_badge: "TICK 6 · EXPOSURE",
            title: "Commitment Exposure Collapse & Clean-Opening Interrupt",
            narrative_markdown: "On `Tick 5`, Kovacs winds up an **`Aggressive` Naked Baton `Swing`** (`2T / 4C / 11F -> Tick 16`)—incurring **`Exposure 11`**, collapsing his **`Post-Action Guard` to `0`**!\n\nOn **`Tick 6`**, Mateo cashes in his **`Clean` Opening** on a `3`-Tick **`Punch`** (`9T / 9C / 3F`, Exposure halved to `1` -> **`PAG 9`**), landing `7` ticks early (`Tick 9`) for `Tier 2` Facial Shock + `WS 1`!",
            hover_hint: "Notice how Clean Opening halves Commitment Exposure so Mateo hits cleanly while keeping Guard 9.",
            active_tab: NotebookTab::Maps,
            character_section: None,
            focus_target: TutorialFocusTarget::MapAndChat,
            map_snapshot: map_s3,
            selected_token_id: Some("u-mateo".to_string()),
            combat_round: 1,
            combat_tick: 6,
            combatants: comb_clinch.clone(),
            session_npcs: vec![npc_guard.clone()],
            character_sheet: None,
            planned_action: Some(planned_melee(
                CombatTechniqueId::Punch,
                9,
                9,
                3,
                21,
                3,
                "Tempo + Control",
                CombatPostureMode::Neutral,
                MeasureBand::Pocket,
                OpeningTier::Clean,
                Some(MartialStyleId::MuayThaiKickboxing),
                Some(9),
                1,
            )),
            drawer_skill_name: Some("Boxing, Kickboxing & Striking"),
            drawer_skill_n: Some(3),
            drawer_control_c: Some(13),
            drawer_delta_ext: -4,
            chat_count: 4,
        },
        TutorialStep {
            phase_badge: "TICK 20 · PARRY",
            title: "Rage Blitz, Neutral Parry (2×) & NakedAttackCounter",
            narrative_markdown: "After a `Tick 13` Grazing Tie bruises Mateo's forearm (`F_max 11 -> 9`, `Fatigue L1`, `P_eff 19`), Kovacs fails `DIS 10` into **`Rage`** (`5T / 2C / 8F` Naked `Swing`, `PAG 0`).\n\nMateo commits a **`0`-Exertion `Neutral` `Parry`** (`7T / 10C / 2F`, `6t -> Tick 20`, **`Guard 14`**). Deflecting the naked lunge triggers **both `2×` Seize-the-Initiative (`+8t`)** and a **`NakedAttackCounter` `Clean` Opening** inside **`Clinch`**!",
            hover_hint: "Scroll Session Chat to inspect the green `[SATYA MECHANICS]` Parry & Reflex Counter breakdown.",
            active_tab: NotebookTab::Maps,
            character_section: None,
            focus_target: TutorialFocusTarget::MapAndChat,
            map_snapshot: map_s4.clone(),
            selected_token_id: Some("u-mateo".to_string()),
            combat_round: 2,
            combat_tick: 20,
            combatants: comb_clinch.clone(),
            session_npcs: vec![npc_guard_winded.clone()],
            character_sheet: Some(mateo_winded.clone()),
            planned_action: Some(planned_melee(
                CombatTechniqueId::Parry,
                7,
                10,
                2,
                19,
                6,
                "Max Control",
                CombatPostureMode::Neutral,
                MeasureBand::Pocket,
                OpeningTier::None,
                Some(MartialStyleId::MuayThaiKickboxing),
                Some(14),
                0,
            )),
            drawer_skill_name: Some("Boxing, Kickboxing & Striking"),
            drawer_skill_n: Some(3),
            drawer_control_c: Some(13),
            drawer_delta_ext: 0,
            chat_count: 5,
        },
        TutorialStep {
            phase_badge: "CHARACTER SHEET",
            title: "Inspecting Forearm Bruise (F_max Cap) & Fatigue Level 1",
            narrative_markdown: "We switched to Mateo's **Character Sheet → Status** tab:\n\n- **Upper Arm / Forearm (`Tier 1`)**: Slashes Mateo's **`Force Cap` (`F_max 11 -> 9`)** without breaking bone (`WS 0`).\n- **Fatigue Level 1**: Trims `P_eff` by `-2` (`21 -> 19`), slows physical actions `1.10×`, and widens stumble drag (`+2 Δ_int`).",
            hover_hint: "Mouse over the 13-zone anatomical body silhouette or Condition badges to inspect ceiling penalties.",
            active_tab: NotebookTab::Character,
            character_section: Some("STATUS"),
            focus_target: TutorialFocusTarget::CharacterSheet,
            map_snapshot: map_s4,
            selected_token_id: Some("u-mateo".to_string()),
            combat_round: 2,
            combat_tick: 20,
            combatants: comb_clinch,
            session_npcs: vec![npc_guard_winded],
            character_sheet: Some(mateo_winded),
            planned_action: Some(planned_melee(
                CombatTechniqueId::Throw,
                3,
                8,
                4,
                15,
                10,
                "Control + Force",
                CombatPostureMode::Neutral,
                MeasureBand::Clinch,
                OpeningTier::Clean,
                Some(MartialStyleId::WrestlingFolkstyleGreco),
                Some(8),
                1,
            )),
            drawer_skill_name: Some("Wrestling, Judo & BJJ Grappling"),
            drawer_skill_n: Some(2),
            drawer_control_c: Some(11),
            drawer_delta_ext: -4,
            chat_count: 5,
        },
        TutorialStep {
            phase_badge: "TICK 30 · KUZUSHI",
            title: "Clinch Style Gate, Kuzushi Throw & GroundNeutral",
            narrative_markdown: "**Tick 30 (`7.50s`):** Inside **`Clinch`**, `Disarm` and `Lock` are **`Locked`** for Mateo's styles—so he switches to **`Wrestling (N=2, Ground Trained, P_eff 15)`** and cashes in his **`Clean` Counter-Opening** on a *Kuzushi* **`Throw`** (`3T / 8C / 4F`, `10t`, Exposure halved to `1`, `0` Exertion).\n\nKovacs slams into **`GroundNeutral` (`Prone`)**: untrained on the ground, he eats **`-4 T_max`**, `WS 3`, `Stunned`, and drops his baton!",
            hover_hint: "Hover Kovacs's prone miniature on the map to inspect ground state and dropped baton position.",
            active_tab: NotebookTab::Maps,
            character_section: None,
            focus_target: TutorialFocusTarget::MapAndChat,
            map_snapshot: map_s6,
            selected_token_id: Some("npc-guard".to_string()),
            combat_round: 2,
            combat_tick: 30,
            combatants: comb_throw,
            session_npcs: vec![npc_guard_down.clone()],
            character_sheet: Some(mateo_finish.clone()),
            planned_action: Some(planned_melee(
                CombatTechniqueId::Throw,
                3,
                8,
                4,
                15,
                10,
                "Control + Force",
                CombatPostureMode::Neutral,
                MeasureBand::Clinch,
                OpeningTier::Clean,
                Some(MartialStyleId::WrestlingFolkstyleGreco),
                Some(8),
                1,
            )),
            drawer_skill_name: Some("Wrestling, Judo & BJJ Grappling"),
            drawer_skill_n: Some(2),
            drawer_control_c: Some(11),
            drawer_delta_ext: -4,
            chat_count: 6,
        },
        TutorialStep {
            phase_badge: "TICK 44 · CHOKEPOINT",
            title: "Stairwell Chokepoint, Uphill Edge & Zero-Gunshot Exit",
            narrative_markdown: "**Tick 44 (`11.00s`):** Backup guard **Bauer** bursts through the lower door at `Tick 31`, but Mateo holds the **narrow stairwell chokepoint** (`+2` Outnumbered relief -> `0` tax) from **`1` m uphill (`-2 Δ_ext`)** in **`Defensive` `Root`** (`3T / 7C / 5F`), wedges the steel fire door shut (`Tick 37`), and clears out with **zero gunshots fired**!",
            hover_hint: "Review the Combat Tracker status pills or click Exit / Next Track to try the Parking-Deck Firefight!",
            active_tab: NotebookTab::Combat,
            character_section: None,
            focus_target: TutorialFocusTarget::CombatTracker,
            map_snapshot: map_s7,
            selected_token_id: Some("u-mateo".to_string()),
            combat_round: 3,
            combat_tick: 44,
            combatants: comb_end,
            session_npcs: vec![npc_guard_down, npc_bauer],
            character_sheet: Some(mateo_finish),
            planned_action: Some(planned_melee(
                CombatTechniqueId::Root,
                3,
                7,
                5,
                15,
                6,
                "Control + Force",
                CombatPostureMode::Defensive,
                MeasureBand::Pocket,
                OpeningTier::None,
                Some(MartialStyleId::WrestlingFolkstyleGreco),
                Some(11),
                0,
            )),
            drawer_skill_name: Some("Wrestling, Judo & BJJ Grappling"),
            drawer_skill_n: Some(2),
            drawer_control_c: Some(11),
            drawer_delta_ext: -2,
            chat_count: 7,
        },
    ];

    TutorialTrack {
        id: TutorialTrackId::StairwellMeleeGuide05,
        title: TutorialTrackId::StairwellMeleeGuide05.title(),
        subtitle: "OuterEdge probing, Combat Postures, Commitment Exposure, Martial Style gates, Reflex Counters & GroundNeutral.",
        chat_timeline: timeline,
        steps,
    }
}

fn build_parking_base_map() -> GmMapUpdateRequest {
    let mut map = build_procedural_map_request(
        "tut-parking-deck-06",
        SectorPreset::ParkingGarage,
        Some("Guide 06 · Parking-Deck Firefight (1F)"),
        24,
        18,
        77,
    );
    map.tokens.clear();
    map.token_visuals.clear();
    map
}

fn build_parking_deck_track() -> TutorialTrack {
    let gm = Participant::ai_gm("tutorial-sim", "gemini-4-hydrogen", "tactical_gm");
    let mateo = Participant::human("u-mateo", "mateo_vance", "Mateo Vance", SessionRole::Player);
    let amara = Participant::human("u-amara", "amara_okafor", "Dr. Amara Okafor", SessionRole::Player);
    let linnea = Participant::human("u-linnea", "linnea_cho", "Linnea Cho", SessionRole::Player);

    let g1 = npc_stub("npc-g1", "Cartel Gunner 1 (Shotgun)", "Hostile", "Alert · Kneeling Behind Sedan", "Pump shotgun; hugging rear quarter panel of parked sedan.");
    let g2 = npc_stub("npc-g2", "Cartel Gunner 2 (SMG)", "Hostile", "Advancing Across Drive Lane", "Submachine gun; flanking between North structural pillars.");
    let g3 = npc_stub("npc-g3", "Cartel Spotter (Carbine)", "Hostile", "Covering East Ramp", "Light carbine overlooking the central asphalt lane.");

    let timeline = vec![
        chat_item(
            1,
            2,
            &gm,
            ChannelContext::GmNarration,
            "**Parking Garage (1F):** Headlamp beams cut across damp concrete (`24m × 18m`). Cartel gunmen block the East ramp while the **Switchback Stairwell** core waits in the North-West corner (`x=1..4m, y=1..4m`).",
        ),
        chat_item(
            2,
            5,
            &linnea,
            ChannelContext::InCharacter,
            "*Snapping behind the concrete pillar at `(5.5m, 7.5m)`:* **\"Three bogeys East! Pillars give `PR 6`, sedan glass will NOT stop rifle rounds — hug masonry!\"**",
        ),
        mech_item(
            3,
            9,
            &mateo,
            "Long Arms (AKM 7.62x39mm Burst)",
            vec![4, 8, 3, 12, 7, 15],
            14,
            19,
            5,
            OutcomeTier::ExtraordinarySuccess,
            Some(CombatStance::RangedAimed),
            Some(9),
            1,
            0.0,
            "Tick 4: 5 successes punch through Gunner 2's thin car door (`PR 2 < AKM Pen`), forcing him into hard cover.",
        ),
        mech_item(
            4,
            18,
            &mateo,
            "Return Fire & Rifle Malfunction Check",
            vec![19, 20, 12, 16],
            13,
            16,
            0,
            OutcomeTier::CriticalFailure,
            Some(CombatStance::RangedSnap),
            Some(11),
            2,
            3.0,
            "Tick 16: Shotgun buckshot skips off concrete clipping Mateo's Right Thigh -> Tier 2 Structural Wound + Grade 3 Arterial Bleed! Follow-up snap shot jams (`19+20`).",
        ),
        chat_item(
            5,
            24,
            &amara,
            ChannelContext::InCharacter,
            "*Sprinting low under Linnea's covering burst:* **\"Stay down behind that pillar, Mateo! Tearing the CAT tourniquet open now!\"**",
        ),
        mech_item(
            6,
            36,
            &linnea,
            "Suppressive Fire (MP7 PDW) & Smoke Screen",
            vec![6, 10, 5, 9, 11, 13],
            13,
            18,
            4,
            OutcomeTier::Success,
            Some(CombatStance::RangedAimed),
            Some(8),
            2,
            0.0,
            "Tick 32: Pins Cartel Spotter across the drive lane (`+4 Δ_ext` obscurity from smoke canister).",
        ),
        mech_item(
            7,
            46,
            &amara,
            "Trauma Medicine (CAT Tourniquet)",
            vec![2, 7, 4, 9, 8, 12],
            15,
            19,
            5,
            OutcomeTier::ExtraordinarySuccess,
            Some(CombatStance::Stability),
            Some(12),
            1,
            0.0,
            "Tick 44 (11.00s): Arterial Grade 3 bleed clamped at `-1.15 L` blood lost; Mateo stabilized (`Hypovolemic Tier 1`) to limp toward the Switchback Stairwell!",
        ),
        chat_item(
            8,
            58,
            &gm,
            ChannelContext::GmNarration,
            "**Tick 66 (16.50s):** Covering the fire door while the smoke thickens, Linnea pulls Mateo and Amara inside the reinforced-concrete **Switchback Stairwell** core (`2F` egress open).",
        ),
    ];

    let mateo_healthy = CharacterSheetState::from_preset("mateo_vance");
    let mut mateo_bleeding = mateo_healthy.clone();
    mateo_bleeding.fatigue_level = 3;
    mateo_bleeding.wound_shock_index = 3;
    mateo_bleeding.blood_units_lost = 1.15;
    mateo_bleeding.hit_zones[HitLocationId::ThighFemur as usize] = AnatomicalZoneState {
        location: HitLocationId::ThighFemur,
        wound_tier: 2,
        bone_status: BoneFractureStatus::HairlineFracture,
        bleed_grade: HemorrhageGrade::Grade3MajorVenousVisceral,
    };
    mateo_bleeding.active_status_conditions = vec![PhysiologicalStatusCondition::DizzyVertigo];

    let mut mateo_stabilized = mateo_bleeding.clone();
    mateo_stabilized.fatigue_level = 3;
    mateo_stabilized.wound_shock_index = 2;
    mateo_stabilized.hit_zones[HitLocationId::ThighFemur as usize].bleed_grade =
        HemorrhageGrade::Grade0None;
    mateo_stabilized.active_status_conditions.clear();

    let amara_sheet = CharacterSheetState::from_preset("amara_okafor");

    let mut map_open = build_parking_base_map();
    place_tok(&mut map_open, "u-mateo", "Mateo Vance", 5.6, 8.6, "civilian_rifle", "#38bdf8", 90, TokenStanceKind::TacticalAdvance);
    place_tok(&mut map_open, "u-amara", "Dr. Amara", 4.3, 9.8, "civilian_handgun", "#22d3ee", 90, TokenStanceKind::Kneeling);
    place_tok(&mut map_open, "u-linnea", "Linnea Cho", 5.8, 11.4, "operative_light", "#60a5fa", 90, TokenStanceKind::TacticalAdvance);
    place_tok(&mut map_open, "npc-g1", "Gunner 1", 13.4, 9.6, "security_handgun", "#f87171", 270, TokenStanceKind::Kneeling);
    place_tok(&mut map_open, "npc-g2", "Gunner 2", 14.8, 7.6, "soldier_rifle", "#ef4444", 260, TokenStanceKind::Standing);
    place_tok(&mut map_open, "npc-g3", "Spotter", 18.2, 8.8, "soldier_rifle", "#dc2626", 270, TokenStanceKind::Kneeling);

    let mut map_t16 = build_parking_base_map();
    place_tok(&mut map_t16, "u-mateo", "Mateo Vance", 5.4, 8.4, "civilian_rifle", "#38bdf8", 95, TokenStanceKind::Kneeling);
    place_tok(&mut map_t16, "u-amara", "Dr. Amara", 4.8, 9.0, "civilian_handgun", "#22d3ee", 45, TokenStanceKind::Sprinting);
    place_tok(&mut map_t16, "u-linnea", "Linnea Cho", 5.9, 10.6, "operative_light", "#60a5fa", 85, TokenStanceKind::Kneeling);
    place_tok(&mut map_t16, "npc-g1", "Gunner 1", 12.6, 9.5, "security_handgun", "#f87171", 270, TokenStanceKind::Kneeling);
    place_tok(&mut map_t16, "npc-g2", "Gunner 2", 16.0, 6.2, "soldier_rifle", "#ef4444", 240, TokenStanceKind::Prone);
    place_tok(&mut map_t16, "npc-g3", "Spotter", 17.5, 8.9, "soldier_rifle", "#dc2626", 270, TokenStanceKind::Kneeling);

    let mut map_t66 = build_parking_base_map();
    place_tok(&mut map_t66, "u-mateo", "Mateo (Stabilized)", 2.2, 3.2, "civilian_rifle", "#38bdf8", 120, TokenStanceKind::WalkingHolstered);
    place_tok(&mut map_t66, "u-amara", "Dr. Amara", 2.8, 3.4, "civilian_handgun", "#22d3ee", 140, TokenStanceKind::TacticalAdvance);
    place_tok(&mut map_t66, "u-linnea", "Linnea Cho", 3.6, 4.4, "operative_light", "#60a5fa", 110, TokenStanceKind::Kneeling);
    place_tok(&mut map_t66, "npc-g1", "Gunner 1", 10.2, 8.5, "security_handgun", "#f87171", 295, TokenStanceKind::TacticalAdvance);
    place_tok(&mut map_t66, "npc-g2", "Gunner 2", 15.8, 6.5, "soldier_rifle", "#ef4444", 250, TokenStanceKind::Kneeling);
    place_tok(&mut map_t66, "npc-g3", "Spotter", 14.5, 9.2, "soldier_rifle", "#dc2626", 285, TokenStanceKind::TacticalAdvance);

    let comb_t4 = vec![
        combatant("u-mateo", "Mateo Vance", "Player", 14, 4, "AIMED BURST (AKM)", 1, 0, "North Concrete Pillar"),
        combatant("u-linnea", "Linnea Cho", "Player", 15, 7, "BOUNDING / MP7", 0, 0, "South Pillar"),
        combatant("u-amara", "Dr. Amara", "Player", 13, 10, "TRAUMA READY", 0, 0, "Behind Pillar"),
        combatant("npc-g1", "Gunner 1", "Enemy", 11, 14, "SNAP SHOT", 0, 0, "Parked Sedan"),
        combatant("npc-g2", "Gunner 2", "Enemy", 11, 18, "SUPPRESSED", 2, 1, "Asphalt Lane"),
    ];
    let comb_t16 = vec![
        combatant("u-amara", "Dr. Amara", "Player", 13, 22, "TRAUMA KIT (T10/C9/F2)", 1, 0, "Next to Mateo"),
        combatant("u-linnea", "Linnea Cho", "Player", 15, 24, "SUPPRESSIVE FIRE", 1, 0, "South Pillar"),
        combatant("u-mateo", "Mateo Vance", "Player", 14, 28, "BLEEDING / CLEAR JAM", 2, 3, "North Concrete Pillar"),
        combatant("npc-g1", "Gunner 1", "Enemy", 11, 26, "RELOAD PUMP", 1, 0, "Parked Sedan"),
        combatant("npc-g3", "Spotter", "Enemy", 12, 29, "PINNED BY SMOKE", 2, 0, "East Ramp"),
    ];
    let comb_t66 = vec![
        combatant("u-mateo", "Mateo (Stabilized)", "Player", 14, 66, "CLIMBING 2F STAIRS", 3, 2, "Switchback Stairwell"),
        combatant("u-amara", "Dr. Amara", "Player", 13, 66, "ESCORTING MATEO", 1, 0, "Stairwell Core"),
        combatant("u-linnea", "Linnea Cho", "Player", 15, 68, "COVERING FIRE DOOR", 2, 0, "Stairwell Fire Door"),
        combatant("npc-g1", "Gunner 1", "Enemy", 11, 74, "CLOSING THROUGH SMOKE", 2, 0, "Main Drive Lane"),
    ];

    let steps = vec![
        TutorialStep {
            phase_badge: "AMBUSH LAYOUT",
            title: "Parking Garage Geometry, Cover PR & Stairwell Exit",
            narrative_markdown: "This scenario uses the procedural **`SectorPreset::ParkingGarage`** arena (`24m × 18m`).\n\nNotice the reinforced concrete **Switchback Stairwell** core in the NW corner, structural `PR 6` columns flanking the drive lane, and parked sedans (`PR 3` overall, thin doors).",
            hover_hint: "Mouse over the concrete Structural Pillars vs. Car bodies on the map to compare ballistic Penetration Resistance (`PR`)!",
            active_tab: NotebookTab::Maps,
            character_section: None,
            focus_target: TutorialFocusTarget::MapAndChat,
            map_snapshot: map_open.clone(),
            selected_token_id: Some("u-mateo".to_string()),
            combat_round: 1,
            combat_tick: 0,
            combatants: comb_t4.clone(),
            session_npcs: vec![g1.clone(), g2.clone(), g3.clone()],
            character_sheet: Some(mateo_healthy.clone()),
            planned_action: Some(planned(CombatTechniqueId::ControlledDoubleTapBurst, 8, 8, 5, 21, 9, "Precision Burst")),
            drawer_skill_name: Some("Long Arms"),
            drawer_skill_n: Some(3),
            drawer_control_c: Some(14),
            drawer_delta_ext: 0,
            chat_count: 2,
        },
        TutorialStep {
            phase_badge: "TICK 4 · OPENING",
            title: "Rifle Burst & Door Perforation",
            narrative_markdown: "**Tick 4 (`1.00s`):** Mateo sends an aimed 7.62×39mm double-tap through Gunner 2's vehicle door (`5` successes).\n\nLook at **Task Resolution**: ballistic penetration beats light sheet steel (`PR 2`), driving Gunner 2 prone.",
            hover_hint: "Notice the Task Drawer updates Skill `Long Arms (N=3)` and Control `C=14` automatically.",
            active_tab: NotebookTab::Maps,
            character_section: None,
            focus_target: TutorialFocusTarget::TaskDrawer,
            map_snapshot: map_open,
            selected_token_id: Some("npc-g2".to_string()),
            combat_round: 1,
            combat_tick: 4,
            combatants: comb_t4,
            session_npcs: vec![g1.clone(), g2.clone(), g3.clone()],
            character_sheet: Some(mateo_healthy),
            planned_action: Some(planned(CombatTechniqueId::ControlledDoubleTapBurst, 8, 8, 5, 21, 9, "Precision Burst")),
            drawer_skill_name: Some("Long Arms"),
            drawer_skill_n: Some(3),
            drawer_control_c: Some(14),
            drawer_delta_ext: -2,
            chat_count: 3,
        },
        TutorialStep {
            phase_badge: "TICK 16 · WOUNDED",
            title: "Buckshot Hit, Arterial Bleed & Weapon Jam",
            narrative_markdown: "**Tick 16 (`4.00s`):** Return fire skips off the column spall, shredding Mateo's right thigh (**Tier 2 Wound + Grade 3 Arterial Bleed**) while a frantic snap shot (`19+20`) jams his rifle bolt!\n\nDr. Amara sprints inward immediately across the concrete bay.",
            hover_hint: "Hover Mateo's crouched token behind the NW pillar or read the `[SATYA MECHANICS]` failure card in Chat.",
            active_tab: NotebookTab::Maps,
            character_section: None,
            focus_target: TutorialFocusTarget::MapAndChat,
            map_snapshot: map_t16.clone(),
            selected_token_id: Some("u-mateo".to_string()),
            combat_round: 1,
            combat_tick: 16,
            combatants: comb_t16.clone(),
            session_npcs: vec![g1.clone(), g2.clone(), g3.clone()],
            character_sheet: Some(mateo_bleeding.clone()),
            planned_action: Some(planned(CombatTechniqueId::Dodge, 9, 7, 2, 18, 6, "Take Cover")),
            drawer_skill_name: Some("Long Arms"),
            drawer_skill_n: Some(3),
            drawer_control_c: Some(13),
            drawer_delta_ext: 4,
            chat_count: 5,
        },
        TutorialStep {
            phase_badge: "TRAUMA STATUS",
            title: "Tracking Arterial Hemorrhage & Blood Volume Loss",
            narrative_markdown: "Look at Mateo's **Character Sheet → Status** diagram:\n\n- **Right Thigh / Femur:** highlighted **Tier 2 · Hairline Fracture · Grade 3 Arterial Bleed**.\n- **Blood Volume Lost:** `1.15 L` (Hypovolemic Stage 1) raising **Wound Shock Index (`3`)** and **Fatigue (`3`)**.",
            hover_hint: "Hover over the injured Thigh/Femur region or physiological status badges on the Character Sheet for diagnostic info!",
            active_tab: NotebookTab::Character,
            character_section: Some("STATUS"),
            focus_target: TutorialFocusTarget::CharacterSheet,
            map_snapshot: map_t16.clone(),
            selected_token_id: Some("u-mateo".to_string()),
            combat_round: 1,
            combat_tick: 16,
            combatants: comb_t16.clone(),
            session_npcs: vec![g1.clone(), g2.clone(), g3.clone()],
            character_sheet: Some(mateo_bleeding),
            planned_action: Some(planned(CombatTechniqueId::Dodge, 9, 7, 2, 18, 6, "Take Cover")),
            drawer_skill_name: Some("Long Arms"),
            drawer_skill_n: Some(3),
            drawer_control_c: Some(13),
            drawer_delta_ext: 4,
            chat_count: 5,
        },
        TutorialStep {
            phase_badge: "TRIAGE GEAR",
            title: "Inspecting Amara's Trauma Loadout & Carry Slots",
            narrative_markdown: "Before Amara rolls **Trauma Medicine**, we inspect her **Character Sheet → Equipment** loadout (`amara_okafor`).\n\nHer **IFAK & CAT Tourniquet** sit ready in rapid-access belt pouches (`Δ_tool +2`) without delaying her sprint.",
            hover_hint: "Mouse over any armor zone or carry pouch on Amara's interactive Equipment figure to inspect ballistic protection and mass!",
            active_tab: NotebookTab::Character,
            character_section: Some("EQUIPMENT"),
            focus_target: TutorialFocusTarget::CharacterSheet,
            map_snapshot: map_t16.clone(),
            selected_token_id: Some("u-amara".to_string()),
            combat_round: 2,
            combat_tick: 32,
            combatants: comb_t16.clone(),
            session_npcs: vec![g1.clone(), g2.clone(), g3.clone()],
            character_sheet: Some(amara_sheet),
            planned_action: Some(planned(CombatTechniqueId::Probe, 10, 9, 2, 21, 10, "Rapid Triage")),
            drawer_skill_name: Some("Trauma Surgery"),
            drawer_skill_n: Some(4),
            drawer_control_c: Some(15),
            drawer_delta_ext: 0,
            chat_count: 6,
        },
        TutorialStep {
            phase_badge: "TICK 44 · STABILIZED",
            title: "CAT Tourniquet Stops Arterial Bleed at Tick 44",
            narrative_markdown: "**Tick 44 (`11.00s`):** Under Linnea's smoke and covering fire, Amara cinches the CAT tourniquet (`5` successes).\n\nLook back at Mateo's **Status** diagram: **Grade 3 Arterial Bleed clears back to `Grade 0`**, halting fatal blood loss so he can move!",
            hover_hint: "Compare Mateo's Blood Loss & Active Conditions now that the tourniquet stopped the arterial hemorrhage.",
            active_tab: NotebookTab::Character,
            character_section: Some("STATUS"),
            focus_target: TutorialFocusTarget::CharacterSheet,
            map_snapshot: map_t16,
            selected_token_id: Some("u-mateo".to_string()),
            combat_round: 3,
            combat_tick: 44,
            combatants: comb_t16,
            session_npcs: vec![g1.clone(), g2.clone(), g3.clone()],
            character_sheet: Some(mateo_stabilized.clone()),
            planned_action: Some(planned(CombatTechniqueId::Escape, 8, 7, 3, 18, 7, "Bounding Retreat")),
            drawer_skill_name: Some("Trauma Surgery"),
            drawer_skill_n: Some(4),
            drawer_control_c: Some(15),
            drawer_delta_ext: 0,
            chat_count: 7,
        },
        TutorialStep {
            phase_badge: "TICK 66 · EXFIL",
            title: "Fighting Withdrawal Into the Switchback Stairwell",
            narrative_markdown: "**Tick 66 (`16.50s`):** Mateo and Amara slip inside the **Switchback Stairwell** core (`x=2m, y=3m`) while Linnea holds the steel fire door.\n\nNotice how the team used continuous cover (`PR 6` masonry), wound triage, and count-up tick economy to survive an ambush and break contact to `2F`.",
            hover_hint: "Hover the Switchback Stairwell core or any token on the 2D battlemap before clicking Finish to return cleanly.",
            active_tab: NotebookTab::Maps,
            character_section: None,
            focus_target: TutorialFocusTarget::MapAndChat,
            map_snapshot: map_t66,
            selected_token_id: Some("u-mateo".to_string()),
            combat_round: 4,
            combat_tick: 66,
            combatants: comb_t66,
            session_npcs: vec![g1, g2, g3],
            character_sheet: Some(mateo_stabilized),
            planned_action: Some(planned(CombatTechniqueId::Escape, 8, 7, 3, 18, 7, "Bounding Retreat")),
            drawer_skill_name: Some("Long Arms"),
            drawer_skill_n: Some(3),
            drawer_control_c: Some(14),
            drawer_delta_ext: 0,
            chat_count: 8,
        },
    ];

    TutorialTrack {
        id: TutorialTrackId::ParkingDeckFirefightGuide06,
        title: TutorialTrackId::ParkingDeckFirefightGuide06.title(),
        subtitle: "Multi-actor parking deck ambush, PR cover penetration, arterial bleed trauma, and smoke withdrawal.",
        chat_timeline: timeline,
        steps,
    }
}

/// Builds a deterministic [`TutorialTrack`] for `track_id`.
#[must_use]
pub fn build_tutorial_track(track_id: TutorialTrackId) -> TutorialTrack {
    match track_id {
        TutorialTrackId::StairwellMeleeGuide05 => build_stairwell_melee_track(),
        TutorialTrackId::ParkingDeckFirefightGuide06 => build_parking_deck_track(),
    }
}
