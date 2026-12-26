"""Tests for Scenario Director disable mode, Melee/Ranged Combat Simulators, strict combat time, and subjective narrative game-time pacing."""

from __future__ import annotations

import json
import os
from typing import Any

import pytest
from langchain_core.messages import AIMessage, HumanMessage, SystemMessage

from satya_ml.ai_gm.scenario_director import (
    COMBAT_ESCALATION_SLUGS,
    SCENARIO_DIRECTOR_TASKS,
    advance_game_clock,
    configure_scenario_director,
    get_session_scenario_director,
    reset_session_scenario_director,
    sync_scenario_director_from_memories,
)
from satya_ml.ai_gm.server import (
    AiGmTurnEventPayload,
    ScenarioBeatRequestPayload,
    handle_ai_gm_event,
    handle_scenario_beat,
    set_chat_model_override,
)
from satya_ml.ai_gm.tools import (
    reset_session_npcs,
    set_session_combat_tracker,
)


@pytest.fixture(autouse=True)
def _set_test_service_token(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("SATYA_AI_GM_SERVICE_TOKEN", "satya_gm_secret_dev_token")


def _auth_header() -> str:
    return f"Bearer {os.environ.get('SATYA_AI_GM_SERVICE_TOKEN', 'satya_gm_secret_dev_token')}"


class _CaptureEchoModel:
    def __init__(self, reply: str = "Understood.") -> None:
        self.reply = reply
        self.bound_tool_names: list[list[str]] = []
        self.system_prompts: list[str] = []
        self.human_prompts: list[str] = []

    def bind_tools(self, tools: list[Any]) -> _CaptureEchoModel:
        self.bound_tool_names.append([getattr(t, "name", str(t)) for t in tools])
        return self

    def invoke(self, messages: list[Any]) -> AIMessage:
        for m in messages:
            if isinstance(m, SystemMessage):
                self.system_prompts.append(str(m.content))
            elif isinstance(m, HumanMessage):
                self.human_prompts.append(str(m.content))
        return AIMessage(content=self.reply)


def test_disabled_flow_mode_suppresses_automatic_beats_and_tracks_time() -> None:
    sid = "dir-disabled-mode-1"
    reset_session_scenario_director(sid)
    reset_session_npcs(sid)
    model = _CaptureEchoModel("The rain patters against the awning.")
    set_chat_model_override(model)
    try:
        cfg = configure_scenario_director.invoke(
            {
                "session_id": sid,
                "flow_mode": "disabled",
                "narrative_beat_target_minutes": 10.0,
            }
        )
        assert cfg["flow_mode"] == "disabled"

        res = handle_ai_gm_event(
            AiGmTurnEventPayload(
                session_id=sid,
                operating_mode="AUTONOMOUS",
                channel_context="IN_CHARACTER",
                context_text="We stake out the corner bodega for 45 minutes and compare notes.",
            ),
            authorization=_auth_header(),
        )
        assert res["active_director_mandate"] == ""
        state = get_session_scenario_director(sid)
        assert state["last_pacing_readiness"] == "disabled"
        assert state["elapsed_game_seconds"] >= 45.0 * 60.0
    finally:
        set_chat_model_override(None)
        reset_session_scenario_director(sid)
        reset_session_npcs(sid)


def test_combat_simulator_modes_enforce_action_mode_referee_and_suppress_story_beats() -> None:
    for flow_mode, expected_label in (
        ("melee_combat_sim", "MELEE COMBAT SIMULATOR"),
        ("ranged_combat_sim", "RANGED FIREFIGHT COMBAT SIMULATOR"),
    ):
        sid = f"dir-sim-{flow_mode}"
        reset_session_scenario_director(sid)
        reset_session_npcs(sid)
        model = _CaptureEchoModel("> **[ACTION MODE · Window 1 · Tick 1 (0.25s)]** Combat active.")
        set_chat_model_override(model)
        try:
            configure_scenario_director.invoke({"session_id": sid, "flow_mode": flow_mode})

            # Opening beat emits Tactical Briefing, NOT a story beat
            opening = handle_scenario_beat(
                ScenarioBeatRequestPayload(
                    session_id=sid,
                    operating_mode="AUTONOMOUS",
                ),
                authorization=_auth_header(),
            )
            assert "[COMBAT SIMULATOR OPENING BRIEFING" in opening["active_director_mandate"]
            assert "[SCENARIO DIRECTOR MANDATE" not in opening["active_director_mandate"]
            assert any(expected_label in sp for sp in model.system_prompts)
            assert not any("Core World & Arc Structure" in sp for sp in model.system_prompts)
            assert any("advance_combat_tracker" in names for names in model.bound_tool_names)

            # Subsequent in-character turn stays in Action Mode with zero story beats
            turn_res = handle_ai_gm_event(
                AiGmTurnEventPayload(
                    session_id=sid,
                    operating_mode="AUTONOMOUS",
                    channel_context="IN_CHARACTER",
                    context_text="I advance 2 meters in Neutral posture and throw a Probe.",
                ),
                authorization=_auth_header(),
            )
            assert turn_res["active_director_mandate"] == ""
            assert turn_res["scenario_director"]["flow_mode"] == flow_mode
        finally:
            set_chat_model_override(None)
            reset_session_scenario_director(sid)
            reset_session_npcs(sid)


def test_combat_beats_paused_by_default_and_strict_game_time_when_enabled() -> None:
    sid = "dir-combat-policy-1"
    reset_session_scenario_director(sid)
    reset_session_npcs(sid)
    model = _CaptureEchoModel("Shots ring out across the garage.")
    set_chat_model_override(model)
    try:
        # 1. Default policy is "paused" during combat -> even 10 chat turns emit 0 beats
        configure_scenario_director.invoke(
            {
                "session_id": sid,
                "flow_mode": "hybrid",
                "pacing_mode": "turn_count",
                "beat_interval_turns": 1,
            }
        )
        set_session_combat_tracker(
            sid,
            {"session_id": sid, "combat_active": True, "round": 1, "tick": 5, "combatants": []},
        )
        res_paused = handle_ai_gm_event(
            AiGmTurnEventPayload(
                session_id=sid,
                operating_mode="AUTONOMOUS",
                channel_context="IN_CHARACTER",
                context_text="I snap a shot from behind the concrete pillar.",
            ),
            authorization=_auth_header(),
        )
        assert res_paused["active_director_mandate"] == ""
        assert get_session_scenario_director(sid)["last_pacing_readiness"] == "combat_paused"

        # 2. Switch to strict_game_time with 30s interval (120 ticks)
        configure_scenario_director.invoke(
            {
                "session_id": sid,
                "flow_mode": "free_form",
                "pacing_mode": "game_time_subjective",
                "combat_beat_policy": "strict_game_time",
                "combat_beat_interval_sec": 30.0,
                "event_weights": {
                    slug: (10.0 if slug in COMBAT_ESCALATION_SLUGS else 50.0)
                    for slug in SCENARIO_DIRECTOR_TASKS
                },
            }
        )
        # First observed tick = 5 -> 0 delta -> quiet
        set_session_combat_tracker(
            sid,
            {"session_id": sid, "combat_active": True, "round": 1, "tick": 5, "combatants": []},
        )
        r1 = handle_ai_gm_event(
            AiGmTurnEventPayload(
                session_id=sid,
                operating_mode="AUTONOMOUS",
                channel_context="IN_CHARACTER",
                context_text="I reload behind cover.",
            ),
            authorization=_auth_header(),
        )
        assert r1["active_director_mandate"] == ""

        # Advance 40 ticks (10s < 30s) -> still simmering, no beat
        set_session_combat_tracker(
            sid,
            {"session_id": sid, "combat_active": True, "round": 3, "tick": 45, "combatants": []},
        )
        r2 = handle_ai_gm_event(
            AiGmTurnEventPayload(
                session_id=sid,
                operating_mode="AUTONOMOUS",
                channel_context="IN_CHARACTER",
                context_text="I suppress the doorway.",
            ),
            authorization=_auth_header(),
        )
        assert r2["active_director_mandate"] == ""
        assert get_session_scenario_director(sid)["combat_seconds_since_last_beat"] == 10.0

        # Advance +160 ticks (total +50s >= 1.5 * 30s -> overdue) -> fires combat escalation ONLY
        set_session_combat_tracker(
            sid,
            {"session_id": sid, "combat_active": True, "round": 11, "tick": 205, "combatants": []},
        )
        r3 = handle_ai_gm_event(
            AiGmTurnEventPayload(
                session_id=sid,
                operating_mode="AUTONOMOUS",
                channel_context="IN_CHARACTER",
                context_text="I check my magazine and hold the flank.",
            ),
            authorization=_auth_header(),
        )
        assert "[SCENARIO DIRECTOR MANDATE" in r3["active_director_mandate"]
        completed = get_session_scenario_director(sid)["completed_beats"]
        assert completed[-1]["task_slug"] in COMBAT_ESCALATION_SLUGS
    finally:
        set_chat_model_override(None)
        reset_session_scenario_director(sid)
        reset_session_npcs(sid)


def test_subjective_narrative_game_time_advisory_and_advance_game_clock() -> None:
    sid = "dir-subjective-1"
    reset_session_scenario_director(sid)
    reset_session_npcs(sid)
    model = _CaptureEchoModel("You talk quietly while checking the clinic roster.")
    set_chat_model_override(model)
    try:
        configure_scenario_director.invoke(
            {
                "session_id": sid,
                "flow_mode": "hybrid",
                "pacing_mode": "game_time_subjective",
                "narrative_beat_target_minutes": 20.0,
                "planned_beats": ["An unmarked van pulls up outside the clinic alley."],
            }
        )
        # Several short conversational turns (~1.5m each) stay quiet/simmering without forcing a beat
        for line in ("Hi.", "How are you?", "Any news?"):
            res_short = handle_ai_gm_event(
                AiGmTurnEventPayload(
                    session_id=sid,
                    operating_mode="AUTONOMOUS",
                    channel_context="IN_CHARACTER",
                    context_text=line,
                ),
                authorization=_auth_header(),
            )
            assert res_short["active_director_mandate"] == ""

        assert get_session_scenario_director(sid)["completed_beats"] == []

        # Explicit narrative game-time skip ("We wait 25 minutes...") pushes readiness to "ready"
        res_ready = handle_ai_gm_event(
            AiGmTurnEventPayload(
                session_id=sid,
                operating_mode="AUTONOMOUS",
                channel_context="IN_CHARACTER",
                context_text="We wait 25 minutes inside the clinic triage bay watching the street.",
            ),
            authorization=_auth_header(),
        )
        assert "[SCENARIO DIRECTOR SUBJECTIVE PACING ADVISORY" in res_ready["active_director_mandate"]
        assert "An unmarked van pulls up outside the clinic alley." in res_ready["active_director_mandate"]
        # Preview advisory does NOT prematurely consume planned_beats
        assert get_session_scenario_director(sid)["completed_beats"] == []
        # Advisory turns pre-activate trigger_scenario_beat and advance_game_clock
        assert "advance_game_clock" in model.bound_tool_names[-1]
        assert "trigger_scenario_beat" in model.bound_tool_names[-1]

        # AI GM landing the beat via advance_game_clock(mark_beat_landed=True) resets narrative timer
        clk_res = advance_game_clock.invoke(
            {
                "session_id": sid,
                "delta_minutes": 5.0,
                "clock_label": "Day 1 · 21:40",
                "mark_beat_landed": True,
                "beat_summary": "Unmarked van idles outside clinic alley",
            }
        )
        assert clk_res["narrative_minutes_since_last_beat"] == 0.0
        assert clk_res["in_world_clock_label"] == "Day 1 · 21:40"
        assert clk_res["last_pacing_readiness"] == "quiet"
    finally:
        set_chat_model_override(None)
        reset_session_scenario_director(sid)
        reset_session_npcs(sid)


def test_sync_scenario_director_hydrates_scoped_memory_id() -> None:
    sid = "dir-scoped-mem-1"
    reset_session_scenario_director(sid)
    try:
        cfg_json = json.dumps(
            {
                "flow_mode": "ranged_combat_sim",
                "pacing_mode": "game_time_subjective",
                "narrative_beat_target_minutes": 30,
                "combat_beat_policy": "strict_game_time",
                "combat_beat_interval_sec": 90,
            }
        )
        hydrated = sync_scenario_director_from_memories(
            sid,
            [
                {
                    "memory_id": f"mem-scenario-director-{sid}",
                    "title": "Other Title",
                    "content": cfg_json,
                }
            ],
        )
        assert hydrated["flow_mode"] == "ranged_combat_sim"
        assert hydrated["narrative_beat_target_minutes"] == 30.0
        assert hydrated["combat_beat_policy"] == "strict_game_time"
        assert hydrated["combat_beat_interval_sec"] == 90.0
    finally:
        reset_session_scenario_director(sid)


def test_melee_sim_npc_prefers_melee_respects_los_and_closes_distance() -> None:
    from satya_ml.ai_gm.maps import (
        clear_session_map_caches,
        ensure_or_sync_procedural_tactical_map_stub,
        generate_tactical_map,
        get_session_map,
        remove_map_token,
        set_session_map,
    )
    from satya_ml.ai_gm.party_coordinator import execute_ready_npc_actions

    sid = "dir-melee-los-sim-1"
    reset_session_scenario_director(sid)
    reset_session_npcs(sid)
    clear_session_map_caches(sid)
    try:
        configure_scenario_director.invoke(
            {"session_id": sid, "flow_mode": "melee_combat_sim"}
        )
        # Generate an urban_back_alley 20x14 map; player at (1, 12) inside enclosed south room,
        # NPC Kira at (4, 7) in the open alley -> brick wall blocks LoS!
        map_state = generate_tactical_map.invoke(
            {
                "session_id": sid,
                "theme": "urban_back_alley",
                "width": 20,
                "height": 14,
                "seed": 42,
                "initial_tokens": [
                    {
                        "entity_id": "u-sean",
                        "label": "Sean",
                        "pos_x_cm": 150,
                        "pos_y_cm": 1250,
                        "color_hex": "#38bdf8",
                    },
                    {
                        "entity_id": "npc_kira",
                        "label": "Kira Solis",
                        "pos_x_cm": 450,
                        "pos_y_cm": 750,
                        "color_hex": "#f87171",
                    },
                    {
                        "entity_id": "npc-secops-1",
                        "label": "DAISE Tactical Agent",
                        "pos_x_cm": 1750,
                        "pos_y_cm": 750,
                        "color_hex": "#f87171",
                    },
                ],
            }
        )
        set_session_map(sid, map_state)

        # Tied ranged & melee skills (N=4) -> previously triggered snap_shot!
        kira_profile: dict[str, Any] = {
            "npc_id": "npc_kira",
            "name": "Kira Solis",
            "combat_stance": "STABILITY",
            "morale_state": "steady",
            "skills": {
                "pistols_handguns": 4,
                "brawling_unarmed_striking": 4,
                "hand_striking": 4,
            },
            "gm_character": {"characteristics": {"dex": 13, "for_stat": 13, "spd": 13}},
        }
        roster = [{"user_id": "u-sean", "display_name": "Sean", "role": "PLAYER", "is_active": True}]
        tracker_blocked = {
            "combat_active": True,
            "tick": 5,
            "combat_mode": "melee",
            "combatants": [
                {"entity_id": "u-sean", "display_name": "Sean", "next_action_tick": 7, "grid_x": 1, "grid_y": 12},
                {
                    "entity_id": "npc_kira",
                    "display_name": "Kira Solis",
                    "role_or_faction": "NPC",
                    "next_action_tick": 5,
                    "grid_x": 4,
                    "grid_y": 7,
                    "active_stance": "PROBE",
                },
            ],
        }
        set_session_combat_tracker(sid, tracker_blocked)

        res_blocked = execute_ready_npc_actions(
            session_id=sid,
            operating_mode="solo_co_gm",
            roster=roster,
            combat_tracker=tracker_blocked,
            active_npcs={"npc_kira": kira_profile},
            is_ooc=False,
            flow_mode="melee_combat_sim",
        )
        assert len(res_blocked["npc_turn_summaries"]) == 1
        s_blocked = res_blocked["npc_turn_summaries"][0]
        assert s_blocked["combat_technique"] != "snap_shot"
        assert s_blocked["degree_of_success"] in {"REPOSITIONED_FOR_LOS", "NO_LOS_HOLD_POSITION"}

        # Move Sean into the open alley at (2, 7) and place Kira at (8, 7) (6m away, clear LoS).
        # Because distance > 2.5m and Melee mode is active, Kira must close distance instead of shooting!
        cur_map = get_session_map(sid)
        assert cur_map is not None
        for tok in cur_map["tokens"]:
            if tok["entity_id"] == "u-sean":
                tok["pos_x_cm"], tok["pos_y_cm"], tok["grid_x"], tok["grid_y"], tok["x"], tok["y"] = 250, 750, 2, 7, 2, 7
            elif tok["entity_id"] == "npc_kira":
                tok["pos_x_cm"], tok["pos_y_cm"], tok["grid_x"], tok["grid_y"], tok["x"], tok["y"] = 850, 750, 8, 7, 8, 7
        set_session_map(sid, cur_map)

        # Verify ensure_or_sync_procedural_tactical_map_stub refuses to overwrite Sean into colliding wall/prop cell (1, 12)
        synced = ensure_or_sync_procedural_tactical_map_stub(
            sid,
            combatants=[{"entity_id": "u-sean", "display_name": "Sean", "grid_x": 0, "grid_y": 0}],
        )
        sean_tok_after_sync = next(t for t in synced["tokens"] if t["entity_id"] == "u-sean")
        assert sean_tok_after_sync["grid_x"] == 2 and sean_tok_after_sync["grid_y"] == 7

        tracker_far = {
            "combat_active": True,
            "tick": 5,
            "combat_mode": "melee",
            "combatants": [
                {"entity_id": "u-sean", "display_name": "Sean", "next_action_tick": 9, "grid_x": 2, "grid_y": 7},
                {
                    "entity_id": "npc_kira",
                    "display_name": "Kira Solis",
                    "role_or_faction": "NPC",
                    "next_action_tick": 5,
                    "grid_x": 8,
                    "grid_y": 7,
                    "active_stance": "PROBE",
                },
            ],
        }
        set_session_combat_tracker(sid, tracker_far)
        res_far = execute_ready_npc_actions(
            session_id=sid,
            operating_mode="solo_co_gm",
            roster=roster,
            combat_tracker=tracker_far,
            active_npcs={"npc_kira": kira_profile},
            is_ooc=False,
            flow_mode="melee_combat_sim",
        )
        s_far = res_far["npc_turn_summaries"][0]
        assert s_far["degree_of_success"] == "CLOSED_DISTANCE_FOR_MELEE"
        assert s_far["combat_technique"] in {"probe", "thrust", "parry"}

        # Place Kira within 2.0m melee reach -> executes melee technique (not snap_shot!)
        cur_map = get_session_map(sid)
        assert cur_map is not None
        for tok in cur_map["tokens"]:
            if tok["entity_id"] == "npc_kira":
                tok["pos_x_cm"], tok["pos_y_cm"], tok["grid_x"], tok["grid_y"], tok["x"], tok["y"] = 450, 750, 4, 7, 4, 7
        set_session_map(sid, cur_map)
        tracker_close = {
            "combat_active": True,
            "tick": 5,
            "combat_mode": "melee",
            "combatants": [
                {"entity_id": "u-sean", "display_name": "Sean", "next_action_tick": 9, "grid_x": 2, "grid_y": 7},
                {
                    "entity_id": "npc_kira",
                    "display_name": "Kira Solis",
                    "role_or_faction": "NPC",
                    "next_action_tick": 5,
                    "grid_x": 4,
                    "grid_y": 7,
                    "active_stance": "PROBE",
                },
            ],
        }
        set_session_combat_tracker(sid, tracker_close)
        res_close = execute_ready_npc_actions(
            session_id=sid,
            operating_mode="solo_co_gm",
            roster=roster,
            combat_tracker=tracker_close,
            active_npcs={"npc_kira": kira_profile},
            is_ooc=False,
            flow_mode="melee_combat_sim",
        )
        s_close = res_close["npc_turn_summaries"][0]
        assert s_close["combat_technique"] in {"probe", "thrust", "parry"}
        assert s_close["skill_name"] in {"brawling_unarmed_striking", "hand_striking"}

        # AI GM remove_map_token removes stray token and prunes non-player tracker entry
        rm_res = remove_map_token.invoke({"session_id": sid, "token_id": "npc_kira"})
        assert rm_res["status"] == "removed"
        assert rm_res["removed_entity_id"] == "npc_kira"
        after_map = get_session_map(sid)
        assert after_map is not None
        assert not any(t["entity_id"] == "npc_kira" for t in after_map["tokens"])
    finally:
        reset_session_scenario_director(sid)
        reset_session_npcs(sid)
        clear_session_map_caches(sid)
