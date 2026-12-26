"""LangGraph state machine (`StateGraph`) for the Satya AI Game Master (AI GM).

Implements the 7-node workflow:
`sync_session_context` -> `party_turn_gate_node` -> `scenario_director_node` ->
`npc_action_resolution_node` -> `gm_supervisor_node` <-> `tool_execution_node` -> `publish_gm_response`
with per-session checkpointing (`MemorySaver`), multi-player turn readiness barriers,
autonomous NPC tick/reaction resolution, and automatic `AiGmTrajectoryEvent` telemetry.
"""

from __future__ import annotations

import json
import logging
import os
import random
import re
import time
import uuid
from collections.abc import Sequence
from dataclasses import dataclass, replace
from typing import Annotated, Any, Final, Literal, TypedDict

from satya_ml.ai_gm.maps import (
    ensure_or_sync_procedural_tactical_map_stub,
    get_session_map,
    set_session_llm_config,
)
from satya_ml.llm_models import (
    SessionLlmConfig,
    build_gm_chat_model,
    extract_usage_from_message,
    record_session_turn_usage,
)
from satya_ml.ai_gm.hooks import (
    compile_player_motivational_hooks,
    format_party_hooks_for_prompt,
)
from satya_ml.campaign_config import get_active_campaign_pack_name, get_pack_combat_spawn
from satya_ml.ai_gm.ollama_runner import (
    drain_ollama_logs_since,
    format_ollama_response_telemetry,
    get_ollama_log_cursor,
)
from satya_ml.ai_gm.party_coordinator import (
    evaluate_party_turn_gate,
    execute_ready_npc_actions,
)
from satya_ml.ai_gm.prompts_and_compaction import (
    AUTONOMOUS_SYSTEM_PROMPT,
    CO_PILOT_SYSTEM_PROMPT,
    GM_VAULT_INDEX_PREFIX,
    KEEP_RECENT_SUPERVISOR_MESSAGES,
    MAX_LLM_TOOL_RESULT_CHARS,
    MAX_SUPERVISOR_MESSAGES_BEFORE_COMPACT,
    PRIOR_TURN_TOOL_COMPACT_THRESHOLD_CHARS,
    ROLLING_SUMMARY_SNIPPET_CHARS,
    ROLLING_SUMMARY_SNIPPET_COUNT,
    SOLO_CO_GM_SYSTEM_PROMPT,
    ParsedChatChannelSegments,
    _compact_tool_result_for_llm,
    _count_turn_tool_load_rounds,
    _count_turn_tool_rounds,
    _extract_ai_message_text,
    _merge_human_messages,
    compact_messages_for_supervisor,
    format_action_mode_hud_block,
    is_mechanics_rules_query,
    is_mixed_ic_ooc_turn,
    is_ooc_or_rules_query,
    parse_chat_channel_segments,
    strip_leaked_ooc_header,
)
from satya_ml.telemetry import (
    build_tool_invocation_record,
    build_trajectory_report_payload,
    ensure_turn_context,
    redact_sensitive_text,
    span_scope,
)

import httpx
from langchain_core.messages import AIMessage, BaseMessage, HumanMessage, SystemMessage, ToolMessage
from langgraph.checkpoint.memory import MemorySaver
from langgraph.graph import END, START, StateGraph
from langgraph.graph.message import add_messages

from satya_py import (
    format_character_compact_index_line,
    get_action_mode_combat_primer,
    get_core_rules_cheatsheet,
)
from satya_ml.ai_gm.awakened_systems import peek_session_current_arc
from satya_ml.ai_gm.lore_context import (
    build_ephemeral_turn_lore_block,
    get_campaign_canon_map,
    resolve_proactive_lore_enabled,
    strip_ephemeral_lore_context,
)
from satya_ml.ai_gm.tool_registry import (
    GmToolRegistry,
    LAZY_TOOL_MIN_THRESHOLD,
    LOAD_GM_TOOLS_NAME,
    MAX_TOOL_LOAD_ROUNDS_PER_TURN,
    load_gm_tools,
)
from satya_ml.signaling_client import http_get_json, http_post_json, http_post_json_detailed
from satya_ml.ai_gm.tools import (
    COMBAT_ESCALATION_SLUGS,
    COMBAT_SIM_FLOW_MODES,
    DIRECTOR_DISABLED_FLOW_MODES,
    _gm_headers,
    _signaling_base_url,
    advance_combat_tracker,
    build_combat_simulator_opening_directive,
    build_combat_simulator_system_prompt,
    build_subjective_pacing_advisory,
    compute_character_tactical_envelope,
    format_game_clock_index_line,
    format_gm_document_block,
    get_available_campaign_starter_npcs,
    get_builtin_gm_tools,
    get_persisted_session_npcs,
    get_session_characters,
    get_session_combat_tracker,
    get_session_gm_docs,
    get_session_gm_memories,
    get_session_map,
    get_session_npcs,
    get_session_scenario_director,
    load_ai_gm_toml_config,
    preview_scenario_beat_candidates,
    query_satya_rules,
    record_turn_game_time,
    select_next_scenario_beat,
    set_session_characters,
    set_session_combat_tracker,
    set_session_gm_docs,
    set_session_gm_memories,
    set_session_map,
    set_session_operating_mode,
    set_session_scenario_director,
    sync_scenario_director_from_memories,
)
from satya_ml.ai_gm.social_and_clocks import (
    format_world_ledger_for_prompt,
    get_session_world_ledger,
)

logger = logging.getLogger("satya_ml.ai_gm.graph")


class NpcState(TypedDict, total=False):
    """Per-NPC tactical and narrative state tracked in `AiGmSessionState`."""

    npc_id: str
    name: str
    archetype: str
    attribute_tns: dict[str, int]
    skills: dict[str, int]
    combat_stance: str
    fatigue: int
    wound_shock: int
    disposition: str
    secrets: list[str]


class TacticalMapState(TypedDict, total=False):
    """Active 2D battlemap state tracked in `AiGmSessionState`."""

    map_id: str
    map_image_url: str
    grid_width: int
    grid_height: int
    tokens: list[dict[str, Any]]


class AiGmSessionState(TypedDict, total=False):
    """LangGraph session state persisted across turns per `session_id`."""

    session_id: str
    session_mode: str
    operating_mode: Literal["autonomous", "co_pilot", "solo_co_gm"]
    human_gm_user_id: str | None
    messages: Annotated[list[BaseMessage], add_messages]
    roster: list[dict[str, Any]]
    current_scene: str
    combat_active: bool
    combat_tick_clock: dict[str, int]
    active_npcs: dict[str, NpcState]
    active_map: TacticalMapState | None
    world_ledger: dict[str, Any]
    scenario_director: dict[str, Any]
    active_director_mandate: str
    pending_round_actions: dict[str, dict[str, Any]]
    awaiting_user_ids: list[str]
    awaiting_display_names: list[str]
    party_gate_status: Literal["bypass", "waiting", "ready"]
    npc_turn_summaries: list[dict[str, Any]]
    trigger_event: dict[str, Any]
    tool_invocations: list[dict[str, Any]]
    loaded_tool_packs: list[str]
    loaded_tool_names: list[str]
    turn_started_ms: float
    final_reply: str
    final_channel: str
    trace_id: str
    turn_logs: list[dict[str, Any]]
    turn_usage: dict[str, Any] | None


def _classify_tool_tier(tool_name: str) -> tuple[str, str]:
    from satya_ml.ai_gm.tool_spec import classify_registered_tool_tier

    return classify_registered_tool_tier(tool_name)


def fetch_session_context_from_rust(session_id: str) -> dict[str, Any] | None:
    """Query `GET /api/gm/sessions/:id/context` from `satya-signaling` when reachable."""
    base = _signaling_base_url()
    if not base:
        return None
    return http_get_json(
        f"{base}/api/gm/sessions/{session_id}/context",
        timeout=2.0,
        client_cls=httpx.Client,
    )


def report_trajectory_to_rust(session_id: str, payload: dict[str, Any]) -> None:
    """Emit an `AiGmTrajectoryEvent` to `POST /api/gm/sessions/:id/trajectory` (Topic 8)."""
    from satya_ml.langgraph_utils import report_trajectory_to_rust as _report_trajectory

    _report_trajectory(
        session_id,
        payload,
        base_url_fn=_signaling_base_url,
        client_cls=httpx.Client,
    )


def _resolve_lazy_tool_loading(
    lazy_tool_loading: bool | None,
    explicit_tools: list[Any] | None,
) -> bool:
    if lazy_tool_loading is not None:
        return bool(lazy_tool_loading)
    if explicit_tools is not None and len(explicit_tools) <= LAZY_TOOL_MIN_THRESHOLD:
        return False
    env_val = os.environ.get("SATYA_AI_GM_LAZY_TOOLS", "").strip().lower()
    if env_val in {"0", "false", "off", "no"}:
        return False
    if env_val in {"1", "true", "on", "yes"}:
        return True
    return bool(load_ai_gm_toml_config().get("lazy_tool_loading", True))


def build_ai_gm_graph(
    llm_config: SessionLlmConfig | None = None,
    *,
    chat_model: Any | None = None,
    tools: list[Any] | None = None,
    checkpointer: Any | None = None,
    lazy_tool_loading: bool | None = None,
) -> Any:
    """Build and compile the 7-node Satya AI GM LangGraph `StateGraph`."""
    cfg = llm_config or SessionLlmConfig()
    all_tools = list(tools) if tools is not None else get_builtin_gm_tools()
    lazy_enabled = _resolve_lazy_tool_loading(lazy_tool_loading, tools)
    tool_registry = GmToolRegistry.from_tools(all_tools)
    tool_map = dict(tool_registry.tool_map)
    if lazy_enabled:
        tool_map[LOAD_GM_TOOLS_NAME] = load_gm_tools

    def sync_session_context(state: AiGmSessionState) -> dict[str, Any]:
        session_id = state.get("session_id", "default")
        trigger = state.get("trigger_event") or {}
        ensure_turn_context(
            session_id,
            trace_id=trigger.get("trace_id"),
            parent_span_id=trigger.get("parent_span_id"),
            lineage_id=trigger.get("lineage_id") or trigger.get("event_id"),
        )
        with span_scope("sync_session_context"):
            ctx = fetch_session_context_from_rust(session_id)

            roster = list(state.get("roster") or [])
            operating_mode: Literal["autonomous", "co_pilot", "solo_co_gm"] = state.get(
                "operating_mode", "autonomous"
            )
            human_gm_user_id = state.get("human_gm_user_id") or trigger.get("human_gm_user_id")
            active_map = state.get("active_map") or get_session_map(session_id)

            if ctx is not None:
                roster = ctx.get("roster", roster)
                raw_mode = str(ctx.get("operating_mode", "")).upper()
                if raw_mode == "SOLO_CO_GM" or "SOLO" in raw_mode:
                    operating_mode = "solo_co_gm"
                elif raw_mode == "CO_PILOT":
                    operating_mode = "co_pilot"
                elif raw_mode == "AUTONOMOUS":
                    operating_mode = "autonomous"
                human_gm_user_id = ctx.get("human_gm_user_id", human_gm_user_id)
                if ctx.get("active_map"):
                    active_map = ctx["active_map"]
                    set_session_map(session_id, active_map)
                if "gm_documents" in ctx and isinstance(ctx["gm_documents"], list):
                    set_session_gm_docs(session_id, ctx["gm_documents"])
                if "gm_memories" in ctx and isinstance(ctx["gm_memories"], list):
                    set_session_gm_memories(session_id, ctx["gm_memories"])
                if "session_characters" in ctx and isinstance(ctx["session_characters"], list):
                    set_session_characters(session_id, ctx["session_characters"])
                if ctx.get("combat_tracker") and isinstance(ctx["combat_tracker"], dict):
                    set_session_combat_tracker(session_id, ctx["combat_tracker"])
            elif trigger.get("operating_mode"):
                raw_mode = str(trigger["operating_mode"]).lower()
                if "solo" in raw_mode:
                    operating_mode = "solo_co_gm"
                elif "co_pilot" in raw_mode:
                    operating_mode = "co_pilot"
                else:
                    operating_mode = "autonomous"

            set_session_operating_mode(session_id, operating_mode, human_gm_user_id)
            set_session_llm_config(session_id, cfg)
            npcs = get_session_npcs(session_id)
            world_ledger = get_session_world_ledger(session_id)
            combat_tracker = get_session_combat_tracker(session_id)
            combat_is_active = bool(
                combat_tracker
                and (combat_tracker.get("combat_active") or combat_tracker.get("is_active"))
            )
            tracker_has_explicit_off = (
                (ctx is not None and isinstance(ctx.get("combat_tracker"), dict))
                or bool(combat_tracker.get("combatants"))
                or int(combat_tracker.get("tick", 1) or 1) > 1
                or int(combat_tracker.get("round", 1) or 1) > 1
            )
            effective_combat_active = combat_is_active or (
                bool(state.get("combat_active")) and not tracker_has_explicit_off
            )

            dir_state = sync_scenario_director_from_memories(
                session_id,
                get_session_gm_memories(session_id),
            )
            has_prior_turns = any(isinstance(m, AIMessage) for m in (state.get("messages") or []))
            if not has_prior_turns and isinstance(state.get("scenario_director"), dict):
                dir_state = set_session_scenario_director(session_id, state["scenario_director"])
            if isinstance(trigger.get("scenario_director"), dict):
                dir_state = set_session_scenario_director(session_id, trigger["scenario_director"])
            flow_mode = str(dir_state.get("flow_mode", "hybrid"))
            is_combat_sim = flow_mode in COMBAT_SIM_FLOW_MODES
            if is_combat_sim:
                effective_combat_active = True

            new_messages: list[BaseMessage] = []
            existing_msgs = state.get("messages") or []
            ooc_turn = is_ooc_or_rules_query(trigger) if trigger else False
            mechanics_rules_q = is_mechanics_rules_query(trigger) if trigger else False
            active_pack = get_active_campaign_pack_name()

            if operating_mode == "solo_co_gm":
                base_sys_prompt = SOLO_CO_GM_SYSTEM_PROMPT
            elif operating_mode == "co_pilot":
                base_sys_prompt = CO_PILOT_SYSTEM_PROMPT
            else:
                base_sys_prompt = AUTONOMOUS_SYSTEM_PROMPT

            sys_sections: list[str] = [
                base_sys_prompt,
                get_core_rules_cheatsheet(active_pack),
            ]
            if is_combat_sim:
                sys_sections.append(build_combat_simulator_system_prompt(flow_mode))
            else:
                canon_map = get_campaign_canon_map(active_pack)
                if canon_map:
                    sys_sections.append(canon_map)
            if effective_combat_active or mechanics_rules_q:
                sys_sections.append(get_action_mode_combat_primer())
            if lazy_enabled:
                deferred_catalog = tool_registry.format_deferred_packs_prompt(
                    campaign_pack=active_pack
                )
                if deferred_catalog:
                    sys_sections.append(deferred_catalog)
            sys_prompt = "\n\n".join(sys_sections)
            existing_sys = next((m for m in existing_msgs if isinstance(m, SystemMessage)), None)
            if existing_sys is None or str(getattr(existing_sys, "content", "")) != sys_prompt:
                sys_id = getattr(existing_sys, "id", None) or f"sys-prompt-{session_id}"
                new_messages.append(SystemMessage(content=sys_prompt, id=sys_id))

            if trigger:
                actor_name = (trigger.get("actor") or {}).get("display_name", "Player")
                content = trigger.get("content") or ""
                segments = parse_chat_channel_segments(
                    content, str(trigger.get("channel_context") or "IN_CHARACTER")
                )
                mixed_turn = is_mixed_ic_ooc_turn(trigger)
                roll_summary = trigger.get("roll_summary")
                if roll_summary:
                    prompt_text = (
                        f"[Session={session_id} | Mode={operating_mode}] {actor_name} rolled "
                        f"{roll_summary}. {content}".strip()
                    )
                elif mixed_turn:
                    prompt_text = (
                        f"[MIXED IN_CHARACTER + OUT_OF_CHARACTER TURN — Do NOT echo this bracketed header! "
                        f"Resolve and narrate {actor_name}'s `[IN_CHARACTER]` action normally, AND directly answer "
                        f"their `[OUT_OF_CHARACTER]` table/rules note inside a `> [!OOC]` callout block.]\n"
                        f"[Session={session_id} | Mode={operating_mode} | Channel=MIXED_IC_OOC]\n"
                        f"[IN_CHARACTER]:\n{segments.ic_text}\n\n"
                        f"[OUT_OF_CHARACTER]:\n{segments.ooc_text}"
                    )
                    if mechanics_rules_q:
                        rules_excerpt = ""
                        try:
                            rules_excerpt = str(
                                query_satya_rules.invoke(
                                    {"query": segments.ooc_text or "combat tick tempo control force"}
                                )
                                or ""
                            )[:1200]
                        except Exception:
                            rules_excerpt = ""
                        if rules_excerpt:
                            prompt_text += f"\n\n[Satya Rules Reference Excerpt]:\n{rules_excerpt}"
                elif mechanics_rules_q:
                    ooc_content = (
                        segments.ooc_text
                        if (segments.has_embedded_ooc and not segments.has_ic)
                        else content
                    )
                    rules_excerpt = ""
                    try:
                        rules_excerpt = str(
                            query_satya_rules.invoke(
                                {"query": ooc_content or "combat tick tempo control force"}
                            )
                            or ""
                        )[:1200]
                    except Exception:
                        rules_excerpt = ""
                    prompt_text = (
                        f"[OUT_OF_CHARACTER RULES / TABLE QUESTION — Do NOT echo this bracketed header, advance story time, or treat as an in-character action! "
                        f"Answer {actor_name}'s specific rules/mechanics question directly and concisely using the relevant Satya mechanics "
                        f"(such as Count-Up Tick Timeline `Tick_start = max(1, 15 - OODA)` / `1 Tick = 0.25s`, "
                        f"Tactical Triad `P_eff = T + C + F`, `Effective TC = max(1, Base TC - floor((T - B) / 2))`, `Control Delta_ext = -(C - B)`, `Force +floor((F - B) / 2)` Shock/Damage, "
                        f"and the `Task Resolution & Action Pool` drawer when asked about combat/pools).]\n"
                        f"[Session={session_id} | Mode={operating_mode} | Channel=OUT_OF_CHARACTER] {actor_name}: {ooc_content}"
                    )
                    if rules_excerpt:
                        prompt_text += f"\n\n[Satya Rules Reference Excerpt]:\n{rules_excerpt}"
                elif ooc_turn:
                    ooc_content = (
                        segments.ooc_text
                        if (segments.has_embedded_ooc and not segments.has_ic)
                        else content
                    )
                    ooc_intent_tools = tool_registry.infer_preactivated_tool_names(
                        ooc_content,
                        campaign_pack=get_active_campaign_pack_name(),
                    )
                    if ooc_intent_tools:
                        tool_list = ", ".join(f"`{t}`" for t in ooc_intent_tools)
                        prompt_text = (
                            f"[OUT_OF_CHARACTER TABLE REQUEST — Do NOT echo this bracketed header, advance story time, or treat as an in-character action! "
                            f"Fulfill {actor_name}'s out-of-character request by calling the required tool(s) ({tool_list}) — never claim you added, created, updated, or saved anything unless the tool actually succeeded in this turn. "
                            f"Do NOT append unsolicited game rules or combat breakdowns unless explicitly asked.]\n"
                            f"[Session={session_id} | Mode={operating_mode} | Channel=OUT_OF_CHARACTER] {actor_name}: {ooc_content}"
                        )
                    else:
                        prompt_text = (
                            f"[OUT_OF_CHARACTER TABLE QUESTION — Do NOT echo this bracketed header, advance story time, or treat as an in-character action! "
                            f"Answer {actor_name}'s out-of-character question directly and concisely (e.g., NPC names, lore/scene details, inventory, or table talk). "
                            f"Do NOT append unsolicited game rules, Count-Up Tick formulas, or `Tempo / Control / Force` mechanics breakdowns unless explicitly asked.]\n"
                            f"[Session={session_id} | Mode={operating_mode} | Channel=OUT_OF_CHARACTER] {actor_name}: {ooc_content}"
                        )
                else:
                    ic_content = (
                        segments.ic_text
                        if (segments.has_embedded_ic and not segments.has_ooc)
                        else content
                    )
                    prompt_text = (
                        f"[Session={session_id} | Mode={operating_mode}] {actor_name}: {ic_content}"
                    )

                # Build a compact catalog index + pinned GM memories (~1-2 KB max) instead of
                # injecting raw 32 KB documents into HumanMessage history on every turn.
                session_docs = get_session_gm_docs(session_id)
                session_memories = get_session_gm_memories(session_id)
                session_chars = get_session_characters(session_id)
                persisted_npcs = get_persisted_session_npcs(session_id)

                index_parts: list[str] = []
                if session_docs:
                    doc_titles = ", ".join(
                        f"'{d.get('title', 'Doc')}' (id={d.get('doc_id')}, "
                        f"{'persistent' if d.get('is_persistent') else 'session'}, "
                        f"{len(str(d.get('sanitized_content') or ''))} chars)"
                        for d in session_docs[:8]
                    )
                    index_parts.append(
                        f"GM_ONLY Docs ({len(session_docs)} — call `read_gm_documents` or `search_gm_memory_and_docs` to inspect): {doc_titles}"
                    )
                if session_chars:
                    char_lines = " ; ".join(
                        format_character_compact_index_line(c)
                        for c in session_chars[:8]
                    )
                    index_parts.append(
                        f"Bound Character Sheets ({len(session_chars)} — call `lookup_character_sheet(name, section='skills'|'equipment'|'status', category=...)` to inspect): {char_lines}"
                    )
                if persisted_npcs is not None:
                    if persisted_npcs:
                        npc_titles = ", ".join(
                            f"{n.get('name')} ({n.get('archetype', 'NPC')}, id={n.get('npc_id')})"
                            for n in persisted_npcs[:8]
                        )
                        index_parts.append(
                            f"Session NPC List ({len(persisted_npcs)} persisted in Notebook — call `lookup_npc_profile` to inspect, `load_campaign_npc` to load starter contacts, or `generate_npc_from_description` to add): {npc_titles}"
                        )
                    else:
                        index_parts.append(
                            "Session NPC List (0 persisted in Notebook — call `load_campaign_npc` for starter campaign NPCs or `generate_npc_from_description` to add a new NPC)"
                        )
                available_starters = get_available_campaign_starter_npcs(session_id)
                if available_starters:
                    avail_titles = ", ".join(
                        f"{s['name']} (id={s['npc_id']}, {s['archetype']})"
                        for s in available_starters[:8]
                    )
                    index_parts.append(
                        f"Available Campaign NPCs (universal campaign roster, call `load_campaign_npc` to load into session): {avail_titles}"
                    )
                if effective_combat_active or mechanics_rules_q:
                    rnd = combat_tracker.get("round", combat_tracker.get("combat_round", 1))
                    tck = combat_tracker.get("tick", combat_tracker.get("current_tick", 1))
                    index_parts.append(f"Combat Tracker: Window {rnd} · Tick {tck}")
                    index_parts.append(
                        format_action_mode_hud_block(
                            session_id,
                            combat_tracker or {},
                            session_chars,
                            dict(active_map) if isinstance(active_map, dict) else None,
                        )
                    )
                pinned_memories = [m for m in session_memories if m.get("is_pinned")]
                if pinned_memories:
                    pinned_str = " | ".join(
                        f"[{m.get('category', 'SCENE_STATE')}] {m.get('title')}: {str(m.get('content') or '')[:220]}"
                        for m in pinned_memories[:6]
                    )
                    index_parts.append(f"Pinned GM Memories: {pinned_str}")
                if session_chars and not ooc_turn and not mechanics_rules_q:
                    active_loc = (
                        str(active_map.get("title") or active_map.get("theme") or "")
                        if isinstance(active_map, dict)
                        else ""
                    ) or None
                    party_manifest = compile_player_motivational_hooks(
                        session_chars, active_location=active_loc
                    )
                    hooks_digest = format_party_hooks_for_prompt(party_manifest, max_hooks=4)
                    if hooks_digest:
                        index_parts.append(hooks_digest)

                world_digest = format_world_ledger_for_prompt(world_ledger)
                if world_digest and not is_combat_sim:
                    index_parts.append(world_digest)
                if not ooc_turn and flow_mode not in DIRECTOR_DISABLED_FLOW_MODES:
                    index_parts.append(
                        format_game_clock_index_line(dir_state, effective_combat_active)
                    )
                if get_active_campaign_pack_name() == "awakened" and not is_combat_sim:
                    try:
                        from satya_ml.ai_gm.awakened_systems import format_awakened_systems_for_prompt

                        awk_digest = format_awakened_systems_for_prompt(session_id)
                        if awk_digest:
                            index_parts.append(awk_digest)
                    except Exception:
                        pass

                ephemeral_lore = ""
                if (
                    active_pack == "awakened"
                    and not is_combat_sim
                    and not mechanics_rules_q
                    and resolve_proactive_lore_enabled()
                ):
                    ephemeral_lore = build_ephemeral_turn_lore_block(
                        campaign_pack=active_pack,
                        current_arc=peek_session_current_arc(session_id),
                        trigger_text=content,
                        current_scene=str(state.get("current_scene") or ""),
                        active_map=active_map if isinstance(active_map, dict) else None,
                        persisted_npcs=persisted_npcs or [],
                        pinned_memories=pinned_memories,
                    )

                prefix_blocks: list[str] = []
                if index_parts:
                    catalog_header = "[GM Vault & Session Index]: " + " || ".join(index_parts)
                    prefix_blocks.append(catalog_header)
                if ephemeral_lore:
                    prefix_blocks.append(ephemeral_lore)
                if prefix_blocks:
                    prompt_text = "\n\n".join(prefix_blocks) + f"\n\n{prompt_text}"

                new_messages.append(
                    HumanMessage(content=prompt_text, id=f"turn-hm-{uuid.uuid4().hex[:10]}")
                )
                logger.debug(
                    "[sync_session_context] Appended HumanMessage (%d history msgs): %s",
                    len(existing_msgs),
                    prompt_text,
                )

            return {
                "session_id": session_id,
                "operating_mode": operating_mode,
                "human_gm_user_id": human_gm_user_id,
                "roster": roster,
                "combat_active": effective_combat_active,
                "active_npcs": npcs,  # type: ignore[typeddict-item]
                "active_map": active_map,  # type: ignore[typeddict-item]
                "world_ledger": world_ledger,
                "scenario_director": dir_state,
                "messages": new_messages,
                "tool_invocations": [],
                "loaded_tool_packs": [],
                "loaded_tool_names": [],
                "npc_turn_summaries": [],
                "turn_started_ms": time.perf_counter() * 1000.0,
            }

    def party_turn_gate_node(state: AiGmSessionState) -> dict[str, Any]:
        session_id = state.get("session_id", "default")
        ensure_turn_context(session_id)
        operating_mode = state.get("operating_mode", "autonomous")
        trigger = state.get("trigger_event") or {}
        roster = list(state.get("roster") or [])
        pending = dict(state.get("pending_round_actions") or {})
        combat_tracker = get_session_combat_tracker(session_id)
        with span_scope("party_turn_gate_node"):
            decision = evaluate_party_turn_gate(
                session_id=session_id,
                operating_mode=operating_mode,
                roster=roster,
                trigger=trigger,
                pending_round_actions=pending,
                combat_tracker=combat_tracker,
                is_ooc=is_ooc_or_rules_query(trigger),
            )
            gate_status = decision["status"]
            out_updates: dict[str, Any] = {
                "party_gate_status": gate_status,
                "pending_round_actions": decision["pending_round_actions"],
                "awaiting_user_ids": decision["awaiting_user_ids"],
                "awaiting_display_names": decision["awaiting_display_names"],
            }
            if gate_status == "waiting":
                out_updates["active_director_mandate"] = ""
                out_updates["messages"] = [
                    AIMessage(
                        content=decision["waiting_notice_markdown"],
                        id=f"turn-wait-{uuid.uuid4().hex[:10]}",
                    )
                ]
                logger.info(
                    "[party_turn_gate_node] Session=%s waiting on %d player(s): %s",
                    session_id,
                    len(decision["awaiting_user_ids"]),
                    decision["awaiting_display_names"],
                )
            elif gate_status == "ready" and decision["combined_party_prompt_block"]:
                existing_msgs = list(state.get("messages") or [])
                if existing_msgs and isinstance(existing_msgs[-1], HumanMessage):
                    last_hm = existing_msgs[-1]
                    merged_txt = f"{last_hm.content}\n\n{decision['combined_party_prompt_block']}"
                    out_updates["messages"] = [
                        HumanMessage(content=merged_txt, id=getattr(last_hm, "id", None))
                    ]
                else:
                    out_updates["messages"] = [
                        HumanMessage(content=decision["combined_party_prompt_block"])
                    ]
                logger.info(
                    "[party_turn_gate_node] Session=%s party turn barrier satisfied; advancing to adjudication",
                    session_id,
                )
            return out_updates

    def route_after_party_gate(
        state: AiGmSessionState,
    ) -> Literal["scenario_director_node", "publish_gm_response"]:
        if state.get("party_gate_status") == "waiting":
            return "publish_gm_response"
        return "scenario_director_node"

    def scenario_director_node(state: AiGmSessionState) -> dict[str, Any]:
        session_id = state.get("session_id", "default")
        ensure_turn_context(session_id)
        operating_mode = state.get("operating_mode", "autonomous")
        trigger = state.get("trigger_event") or {}
        with span_scope("scenario_director_node"):
            dir_state = sync_scenario_director_from_memories(
                session_id,
                get_session_gm_memories(session_id),
            )
            has_prior_turns = any(isinstance(m, AIMessage) for m in (state.get("messages") or []))
            if not has_prior_turns and isinstance(state.get("scenario_director"), dict):
                dir_state = set_session_scenario_director(session_id, state["scenario_director"])
            if isinstance(trigger.get("scenario_director"), dict):
                dir_state = set_session_scenario_director(session_id, trigger["scenario_director"])

            trigger_kind = str(trigger.get("trigger_kind") or trigger.get("kind") or "CHAT").upper()
            if (
                is_ooc_or_rules_query(trigger)
                and trigger_kind != "SCENARIO_BEAT"
                and not bool(trigger.get("force_scenario_beat"))
            ):
                logger.info(
                    "[scenario_director_node] OOC/rules query detected for session=%s; skipping beat counter increment and mandate injection",
                    session_id,
                )
                return {
                    "scenario_director": dir_state,
                    "active_director_mandate": "",
                }

            flow_mode = str(dir_state.get("flow_mode", "hybrid"))
            tracker_now = get_session_combat_tracker(session_id) or {}
            combat_now = (
                bool(state.get("combat_active"))
                or bool(tracker_now.get("combat_active") or tracker_now.get("is_active"))
                or flow_mode in COMBAT_SIM_FLOW_MODES
            )
            current_tick_raw = tracker_now.get("tick", tracker_now.get("current_tick", 0))
            current_tick = int(current_tick_raw) if current_tick_raw is not None else None
            trigger_content = str(trigger.get("content") or trigger.get("custom_context") or "")

            dir_state = record_turn_game_time(
                session_id,
                combat_active=combat_now,
                current_tick=current_tick,
                trigger_content=trigger_content,
            )
            pacing_mode = str(dir_state.get("pacing_mode", "game_time_subjective"))
            combat_policy = str(dir_state.get("combat_beat_policy", "paused"))
            readiness = str(dir_state.get("last_pacing_readiness", "quiet"))
            explicit_force = bool(trigger.get("force_scenario_beat"))

            # 1. Melee / Ranged Combat Simulator modes: never fire story beats; opening SCENARIO_BEAT emits Action Mode briefing.
            if flow_mode in COMBAT_SIM_FLOW_MODES:
                if trigger_kind == "SCENARIO_BEAT" or explicit_force:
                    active_map = state.get("active_map") or get_session_map(session_id)
                    hud_block = format_action_mode_hud_block(
                        session_id,
                        tracker_now,
                        get_session_characters(session_id),
                        dict(active_map) if isinstance(active_map, dict) else None,
                    )
                    briefing = build_combat_simulator_opening_directive(flow_mode, hud_block)
                    return {
                        "scenario_director": dir_state,
                        "active_director_mandate": briefing,
                        "combat_active": True,
                        "messages": [HumanMessage(content=briefing)],
                    }
                return {
                    "scenario_director": dir_state,
                    "active_director_mandate": "",
                    "combat_active": True,
                }

            # 2. Disabled mode: suppress all automatic beats unless explicitly forced via /scenario-beat.
            if flow_mode == "disabled" and not explicit_force:
                return {
                    "scenario_director": dir_state,
                    "active_director_mandate": "",
                }

            def _gather_beat_context() -> tuple[
                Any, dict[str, Any] | None, dict[str, Any] | None, dict[str, Any]
            ]:
                active_map = state.get("active_map") or get_session_map(session_id)
                session_chars = get_session_characters(session_id)
                active_loc = (
                    str(active_map.get("title") or active_map.get("theme") or "")
                    if isinstance(active_map, dict)
                    else ""
                ) or None
                party_hooks = (
                    compile_player_motivational_hooks(session_chars, active_location=active_loc)
                    if session_chars
                    else None
                )
                raw_manifest = (
                    active_map.get("narrative_manifest")
                    if isinstance(active_map, dict)
                    else None
                )
                narrative_manifest = dict(raw_manifest) if isinstance(raw_manifest, dict) else None
                world_ledger = state.get("world_ledger") or get_session_world_ledger(session_id)
                return active_map, party_hooks, narrative_manifest, world_ledger

            def _fire_hard_beat(allowed_slugs: tuple[str, ...] | None = None) -> dict[str, Any]:
                active_map, party_hooks, narrative_manifest, world_ledger = _gather_beat_context()
                beat = select_next_scenario_beat(
                    session_id=session_id,
                    task_slug=str(trigger.get("task_slug") or "auto"),
                    custom_context=str(trigger.get("custom_context") or trigger.get("content") or ""),
                    rng_seed=trigger.get("rng_seed"),
                    party_hooks=party_hooks,
                    narrative_manifest=narrative_manifest,
                    world_ledger=world_ledger,
                    allowed_slugs=allowed_slugs,
                )
                mandate_text = str(beat["mandate_text"])
                if beat.get("task_slug") == "combat_encounter":
                    spawn = get_pack_combat_spawn()
                    spawn_gx, spawn_gy = 11, 6
                    if isinstance(narrative_manifest, dict):
                        zones = [z for z in (narrative_manifest.get("zones") or []) if isinstance(z, dict)]
                        if zones:
                            chosen_zone = next(
                                (
                                    z
                                    for z in zones
                                    if any(
                                        kw in str(z.get("label") or z.get("category") or "").lower()
                                        for kw in ("entry", "street", "crosswalk", "courtyard", "corridor", "plaza", "dock")
                                    )
                                ),
                                zones[-1],
                            )
                            map_w = int(active_map.get("grid_width", 16) or 16) if isinstance(active_map, dict) else 16
                            map_h = int(active_map.get("grid_height", 12) or 12) if isinstance(active_map, dict) else 12
                            center = chosen_zone.get("center_m")
                            if isinstance(center, (list, tuple)) and len(center) == 2:
                                spawn_gx = max(1, min(map_w - 2, int(round(float(center[0])))))
                                spawn_gy = max(1, min(map_h - 2, int(round(float(center[1])))))
                    tracker = advance_combat_tracker.invoke(
                        {
                            "tick_delta": 0,
                            "entity_id": str(spawn.get("entity_id") or "daise_breach_lead"),
                            "active_stance": str(spawn.get("active_stance") or "POWER"),
                            "next_action_tick": int(spawn.get("next_action_tick") or 5),
                            "grid_x": spawn_gx,
                            "grid_y": spawn_gy,
                            "zone_label": str(spawn.get("zone_label") or "Crosswalk Bottleneck"),
                            "session_id": session_id,
                        }
                    )
                    active_map = ensure_or_sync_procedural_tactical_map_stub(
                        session_id,
                        theme="Combat Encounter Tactical Sector",
                        combatants=tracker.get("combatants", []),
                    )
                    hud_block = format_action_mode_hud_block(
                        session_id,
                        tracker,
                        get_session_characters(session_id),
                        active_map,
                    )
                    mandate_text = (
                        f"{mandate_text}\n"
                        f"{hud_block}\n"
                        "[ACTION MODE MANDATE]: Transition immediately into **Combat Action Mode**! "
                        "Include the `> **[ACTION MODE · Window 1 · Tick 1 (0.25s)]**` HUD header, list each combatant's `Next Action Tick` and map coordinates, "
                        "display the player's **Tactical Pool** (`P_eff`, Neutral `B`, `T_max/C_max/F_max`), and offer concrete **Combat Technique + `Tempo / Control / Force` (`T/C/F`)** options "
                        "(e.g., `Snap Shot [Base 6 TC]`, `Combat Sighted Shot [Base 9 TC]`, `Cover Peek [Base 5 TC]`, `Thrust / Punch [Base 7 TC]`, `Grab / Takedown [Base 6 TC]`)."
                    )
                updated_dir = get_session_scenario_director(session_id)
                mandate_msg = HumanMessage(content=mandate_text)
                logger.info(
                    "[scenario_director_node] Injected scenario beat '%s' (mode=%s, source=%s) for session=%s",
                    beat["task_slug"],
                    beat["flow_mode"],
                    beat["beat_source"],
                    session_id,
                )
                return {
                    "scenario_director": updated_dir,
                    "active_director_mandate": mandate_text,
                    "active_map": active_map,  # type: ignore[typeddict-item]
                    "messages": [mandate_msg],
                    **(
                        {"combat_active": True}
                        if beat.get("task_slug") == "combat_encounter"
                        else {}
                    ),
                }

            # 3. Explicit / forced SCENARIO_BEAT always fires immediately (e.g. opening scene or manual trigger).
            if trigger_kind == "SCENARIO_BEAT" or explicit_force:
                return _fire_hard_beat()

            # 4. Active Combat Policy: Paused by default; StrictGameTime only fires combat-appropriate escalations.
            if combat_now:
                if combat_policy != "strict_game_time":
                    return {
                        "scenario_director": dir_state,
                        "active_director_mandate": "",
                    }
                weights = dict(dir_state.get("event_weights") or {})
                has_combat_escalation = any(
                    float(weights.get(slug, 0.0) or 0.0) > 0.0
                    for slug in COMBAT_ESCALATION_SLUGS
                )
                if (
                    operating_mode in ("autonomous", "solo_co_gm")
                    and has_combat_escalation
                    and readiness in ("ready", "overdue")
                ):
                    if pacing_mode == "game_time_subjective" and readiness == "ready":
                        _, party_hooks, narrative_manifest, world_ledger = _gather_beat_context()
                        cands = preview_scenario_beat_candidates(
                            session_id,
                            party_hooks=party_hooks,
                            narrative_manifest=narrative_manifest,
                            world_ledger=world_ledger,
                            allowed_slugs=COMBAT_ESCALATION_SLUGS,
                        )
                        advisory = build_subjective_pacing_advisory(
                            dir_state, cands, combat_active=True
                        )
                        return {
                            "scenario_director": dir_state,
                            "active_director_mandate": advisory,
                            "messages": [HumanMessage(content=advisory)],
                        }
                    return _fire_hard_beat(allowed_slugs=COMBAT_ESCALATION_SLUGS)
                return {
                    "scenario_director": dir_state,
                    "active_director_mandate": "",
                }

            # 5. Out-of-combat Roleplay: either legacy turn_count OR subjective game-time advisory.
            turns_since = int(dir_state.get("turns_since_last_beat", 0)) + 1
            if pacing_mode == "turn_count":
                interval = max(1, int(dir_state.get("beat_interval_turns", 3)))
                prob = max(0.0, min(1.0, float(dir_state.get("beat_probability_per_turn", 0.35))))
                prob_gate_active = bool(dir_state.get("probability_gate_active", False))
                should_inject = False
                if operating_mode in ("autonomous", "solo_co_gm"):
                    if prob_gate_active:
                        if prob <= 0.0:
                            should_inject = False
                        elif prob >= 1.0 or turns_since >= interval * 2:
                            should_inject = True
                        else:
                            rng = (
                                random.Random(trigger.get("rng_seed"))
                                if trigger.get("rng_seed") is not None
                                else random
                            )
                            should_inject = rng.random() < prob
                    elif turns_since >= interval:
                        should_inject = True
                if should_inject:
                    return _fire_hard_beat()
                updated_dir = set_session_scenario_director(
                    session_id,
                    {"turns_since_last_beat": turns_since, "active_mandate": None},
                )
                return {
                    "scenario_director": updated_dir,
                    "active_director_mandate": "",
                }

            updated_dir = set_session_scenario_director(
                session_id,
                {"turns_since_last_beat": turns_since, "active_mandate": None},
            )
            if operating_mode in ("autonomous", "solo_co_gm") and readiness in ("ready", "overdue"):
                _, party_hooks, narrative_manifest, world_ledger = _gather_beat_context()
                cands = preview_scenario_beat_candidates(
                    session_id,
                    party_hooks=party_hooks,
                    narrative_manifest=narrative_manifest,
                    world_ledger=world_ledger,
                )
                advisory = build_subjective_pacing_advisory(
                    updated_dir, cands, combat_active=False
                )
                return {
                    "scenario_director": updated_dir,
                    "active_director_mandate": advisory,
                    "messages": [HumanMessage(content=advisory)],
                }
            return {
                "scenario_director": updated_dir,
                "active_director_mandate": "",
            }

    def npc_action_resolution_node(state: AiGmSessionState) -> dict[str, Any]:
        session_id = state.get("session_id", "default")
        ensure_turn_context(session_id)
        operating_mode = state.get("operating_mode", "autonomous")
        trigger = state.get("trigger_event") or {}
        roster = list(state.get("roster") or [])
        combat_tracker = get_session_combat_tracker(session_id)
        active_npcs = dict(state.get("active_npcs") or get_session_npcs(session_id))
        dir_state = state.get("scenario_director") or get_session_scenario_director(session_id) or {}
        flow_mode = str(dir_state.get("flow_mode") or "")
        with span_scope("npc_action_resolution_node"):
            npc_res = execute_ready_npc_actions(
                session_id=session_id,
                operating_mode=operating_mode,
                roster=roster,
                combat_tracker=combat_tracker,
                active_npcs=active_npcs,  # type: ignore[arg-type]
                is_ooc=is_ooc_or_rules_query(trigger),
                trigger=trigger,
                flow_mode=flow_mode,
            )
            summaries = list(npc_res.get("npc_turn_summaries") or [])
            prompt_block = str(npc_res.get("npc_prompt_block") or "").strip()
            npc_invocations = list(npc_res.get("tool_invocations") or [])

            updates: dict[str, Any] = {
                "npc_turn_summaries": summaries,
            }
            if npc_invocations:
                existing_inv = list(state.get("tool_invocations") or [])
                for inv in npc_invocations:
                    inv["step_index"] = len(existing_inv)
                    existing_inv.append(inv)
                updates["tool_invocations"] = existing_inv

            # Append NPC prompt block into the current turn's HumanMessage when NPC combat rolls
            # occurred or when coordinating a multi-player party turn (`party_gate_status == "ready"`)
            if prompt_block and (summaries or state.get("party_gate_status") == "ready"):
                existing_msgs = list(state.get("messages") or [])
                if existing_msgs and isinstance(existing_msgs[-1], HumanMessage):
                    last_hm = existing_msgs[-1]
                    merged_txt = f"{last_hm.content}\n\n{prompt_block}"
                    updates["messages"] = [
                        HumanMessage(content=merged_txt, id=getattr(last_hm, "id", None))
                    ]
                else:
                    updates["messages"] = [HumanMessage(content=prompt_block)]
            return updates

    def gm_supervisor_node(state: AiGmSessionState) -> dict[str, Any]:
        session_id = state.get("session_id", "default")
        ensure_turn_context(session_id)
        raw_messages = list(state.get("messages") or [])
        messages = compact_messages_for_supervisor(raw_messages)
        exec_rounds = _count_turn_tool_rounds(messages)
        load_rounds = _count_turn_tool_load_rounds(messages)
        allow_tools = (
            bool(all_tools)
            and exec_rounds < 3
            and (exec_rounds + load_rounds) < (3 + MAX_TOOL_LOAD_ROUNDS_PER_TURN)
        )
        bound_tools: list[Any] = []
        pack_labels: list[str] = []
        if allow_tools:
            if lazy_enabled:
                tracker_now = get_session_combat_tracker(session_id) or {}
                dir_now = state.get("scenario_director") or get_session_scenario_director(session_id)
                in_sim = str(dir_now.get("flow_mode", "")) in COMBAT_SIM_FLOW_MODES
                combat_now = (
                    bool(state.get("combat_active"))
                    or bool(tracker_now.get("combat_active") or tracker_now.get("is_active"))
                    or in_sim
                )
                active_pack = get_active_campaign_pack_name()
                trigger_content = str((state.get("trigger_event") or {}).get("content") or "")
                preactivated_names = list(
                    tool_registry.infer_preactivated_tool_names(
                        trigger_content,
                        campaign_pack=active_pack,
                    )
                )
                active_mandate = str(state.get("active_director_mandate") or "")
                if (
                    "SUBJECTIVE PACING ADVISORY" in active_mandate
                    or "COMBAT ESCALATION ADVISORY" in active_mandate
                ):
                    for tname in ("trigger_scenario_beat", "advance_game_clock"):
                        if tname not in preactivated_names:
                            preactivated_names.append(tname)
                bound_tools, pack_labels = tool_registry.resolve_bound_tools(
                    is_ooc=is_ooc_or_rules_query(state.get("trigger_event")),
                    combat_active=combat_now,
                    loaded_packs=state.get("loaded_tool_packs") or (),
                    loaded_names=state.get("loaded_tool_names") or (),
                    preactivated_names=tuple(preactivated_names),
                    campaign_pack=active_pack,
                    include_loader=load_rounds < MAX_TOOL_LOAD_ROUNDS_PER_TURN,
                )
            else:
                bound_tools = list(all_tools)
                pack_labels = ["all"]
        model: Any | None = None
        bound_model: Any | None = None
        with span_scope("gm_supervisor_node"):
            t0 = time.perf_counter()
            ollama_cursor = get_ollama_log_cursor()
            logger.info(
                "[gm_supervisor_node] Invoking %s/%s (messages=%d, tools=%d/%d, packs=%s)...",
                cfg.provider,
                cfg.model_id,
                len(messages),
                len(bound_tools),
                len(all_tools),
                pack_labels,
            )
            try:
                model = chat_model if chat_model is not None else build_gm_chat_model(cfg)
                if hasattr(model, "bind_tools") and bound_tools:
                    bound_model = model.bind_tools(bound_tools)
                else:
                    bound_model = model
                response = bound_model.invoke(messages)
            except Exception as exc:
                err_text = str(exc)
                # If the selected local Ollama model does not support native tool-calling,
                # automatically fall back to direct chat completion without `bind_tools`.
                if (
                    "does not support tools" in err_text.lower()
                    and model is not None
                    and bound_model is not model
                ):
                    logger.warning(
                        "[gm_supervisor_node] Model %s/%s does not support bind_tools; retrying without tools",
                        cfg.provider,
                        cfg.model_id,
                    )
                    try:
                        response = model.invoke(messages)
                    except Exception as inner_exc:
                        logger.error(
                            "[gm_supervisor_node] Fallback invocation failed: %s",
                            inner_exc,
                        )
                        response = AIMessage(
                            content=(
                                f"[AI GM Model Error ({cfg.provider}/{cfg.model_id})]: {inner_exc}"
                            )
                        )
                else:
                    logger.error(
                        "[gm_supervisor_node] LLM invocation failed: %s",
                        exc,
                    )
                    response = AIMessage(
                        content=(
                            f"[AI GM Connection/Model Error ({cfg.provider}/{cfg.model_id} "
                            f"at {cfg.base_url or 'default'})]: {exc}"
                        )
                    )

            if not isinstance(response, BaseMessage):
                response = AIMessage(content=str(response))
            llm_ms = int((time.perf_counter() - t0) * 1000.0)
            ollama_perf = format_ollama_response_telemetry(response)
            if ollama_perf:
                logger.info(
                    "[gm_supervisor_node] Ollama telemetry: %s",
                    ollama_perf,
                )
            _, new_ollama_lines = drain_ollama_logs_since(ollama_cursor, high_signal_only=True)
            for o_line in new_ollama_lines[-6:]:
                if "truncated = 1" in o_line:
                    logger.warning("[gm_supervisor_node] Ollama slot truncated: %s", o_line)
            tool_calls = getattr(response, "tool_calls", None) or []
            if tool_calls:
                logger.info(
                    "[gm_supervisor_node] LLM requested %d tool call(s) in %d ms: %s",
                    len(tool_calls),
                    llm_ms,
                    [tc.get("name") for tc in tool_calls],
                )
                logger.debug("[gm_supervisor_node] Raw tool_calls=%r", tool_calls)
            else:
                extracted_text = _extract_ai_message_text(response)
                invalid_tcs = getattr(response, "invalid_tool_calls", None) or []
                if not extracted_text and model is not None:
                    if invalid_tcs:
                        logger.warning(
                            "[gm_supervisor_node] LLM returned 0 chars of visible content (%d invalid tool call(s)) after %d ms; retrying direct synthesis without tools...",
                            len(invalid_tcs),
                            llm_ms,
                        )
                    else:
                        logger.warning(
                            "[gm_supervisor_node] LLM returned 0 chars of visible content after %d ms; retrying direct synthesis without tools...",
                            llm_ms,
                        )
                    try:
                        directive = (
                            "[System Synthesis Directive]: Using the session context and any tool results "
                            "gathered above, write your direct, complete Markdown response to the user now."
                        )
                        if messages and isinstance(messages[-1], HumanMessage):
                            last_hm = messages[-1]
                            if isinstance(last_hm.content, str):
                                merged_retry: str | list[str | dict[Any, Any]] = f"{last_hm.content}\n\n{directive}"
                            elif isinstance(last_hm.content, list):
                                merged_retry = [*last_hm.content, {"type": "text", "text": directive}]
                            else:
                                merged_retry = f"{last_hm.content}\n\n{directive}"
                            retry_messages = list(messages[:-1]) + [
                                HumanMessage(
                                    content=merged_retry,
                                    id=getattr(last_hm, "id", None),
                                )
                            ]
                        else:
                            retry_messages = list(messages) + [HumanMessage(content=directive)]
                        if chat_model is None and cfg.provider == "ollama":
                            retry_cfg = replace(
                                cfg,
                                num_predict=min(cfg.num_predict, 1024),
                                reasoning=False,
                            )
                            retry_model = build_gm_chat_model(retry_cfg)
                        else:
                            retry_model = model
                        retry_resp = retry_model.invoke(retry_messages)
                        if not isinstance(retry_resp, BaseMessage):
                            retry_resp = AIMessage(content=str(retry_resp))
                        retry_perf = format_ollama_response_telemetry(retry_resp)
                        if retry_perf:
                            logger.info(
                                "[gm_supervisor_node] Retry Ollama telemetry: %s",
                                retry_perf,
                            )
                        extracted_text = _extract_ai_message_text(retry_resp)
                        if extracted_text:
                            response = AIMessage(content=extracted_text)
                    except Exception as retry_exc:
                        logger.warning(
                            "[gm_supervisor_node] Direct synthesis retry failed: %s",
                            retry_exc,
                        )
                elif extracted_text and not str(getattr(response, "content", "") or "").strip():
                    response = AIMessage(content=extracted_text)

                if not _extract_ai_message_text(response):
                    # Ensure we never append a 0-char AIMessage that leaves the turn without a reply
                    trigger_summary = str((state.get("trigger_event") or {}).get("content") or "").strip()
                    fallback_note = (
                        f"*[AI GM Note ({cfg.provider}/{cfg.model_id})]*: "
                        "The model reached its generation limit before completing a visible reply. "
                        f"Please re-send or refine your prompt (`{trigger_summary[:80]}`)."
                    )
                    response = AIMessage(content=fallback_note)

                logger.info(
                    "[gm_supervisor_node] LLM generated response in %d ms (%d chars)",
                    int((time.perf_counter() - t0) * 1000.0),
                    len(str(response.content or "")),
                )
                logger.debug(
                    "[gm_supervisor_node] LLM reply preview: %r",
                    str(response.content or "")[:400],
                )
            return {"messages": [response]}

    def tool_execution_node(state: AiGmSessionState) -> dict[str, Any]:
        messages = state.get("messages") or []
        if not messages:
            return {}
        last_msg = messages[-1]
        tool_calls = getattr(last_msg, "tool_calls", None) or []
        if not tool_calls:
            return {}

        session_id = state.get("session_id", "default")
        ensure_turn_context(session_id)
        tool_messages: list[ToolMessage] = []
        invocations = list(state.get("tool_invocations") or [])
        turn_loaded_packs = list(state.get("loaded_tool_packs") or [])
        turn_loaded_names = list(state.get("loaded_tool_names") or [])

        for tc in tool_calls:
            t_name = tc.get("name", "")
            t_args = dict(tc.get("args") or {})
            t_id = tc.get("id") or f"call-{uuid.uuid4().hex[:8]}"
            from satya_ml.ai_gm.tool_spec import is_registered_session_scoped

            tool_obj = tool_map.get(t_name)
            reg_scoped = is_registered_session_scoped(t_name)
            if t_name == LOAD_GM_TOOLS_NAME:
                has_session_arg = False
            elif reg_scoped is not None:
                has_session_arg = reg_scoped
            else:
                has_session_arg = False
                if tool_obj is not None:
                    args_dict = getattr(tool_obj, "args", None)
                    model_fields = getattr(getattr(tool_obj, "args_schema", None), "model_fields", None)
                    if (isinstance(args_dict, dict) and "session_id" in args_dict) or (
                        isinstance(model_fields, dict) and "session_id" in model_fields
                    ):
                        has_session_arg = True
            if has_session_arg:
                t_args["session_id"] = session_id

            # Normalize list/non-string arguments emitted by local models (e.g. `query=[]`)
            for str_key in (
                "query",
                "character_name_or_id",
                "npc_id",
                "scope",
                "task_slug",
                "custom_context",
                "description",
                "theme",
                "question",
            ):
                if str_key in t_args and isinstance(t_args[str_key], list):
                    t_args[str_key] = " ".join(
                        str(item) for item in t_args[str_key] if item is not None
                    )
            if "active_stance" in t_args and isinstance(t_args["active_stance"], dict):
                stance_dict = t_args["active_stance"]
                t_args["active_stance"] = str(
                    stance_dict.get("combat_stance")
                    or stance_dict.get("stance")
                    or stance_dict.get("value")
                    or ""
                )

            redacted_args_json = redact_sensitive_text(json.dumps(t_args))
            with span_scope(f"mcp.tool.{t_name}", new_lineage_id=f"tool-{t_id}") as tool_span_id:
                started = time.perf_counter()
                is_err = False
                logger.info(
                    "[tool_execution_node] Executing tool '%s' with args=%s",
                    t_name,
                    redacted_args_json,
                )
                if t_name == LOAD_GM_TOOLS_NAME and lazy_enabled:
                    try:
                        raw_res = tool_registry.activate_tools(
                            packs=t_args.get("packs", ""),
                            tool_names=t_args.get("tool_names", ""),
                            query=str(t_args.get("query") or ""),
                            campaign_pack=get_active_campaign_pack_name(),
                        )
                        for p_id in raw_res.get("loaded_packs") or []:
                            if p_id not in turn_loaded_packs:
                                turn_loaded_packs.append(p_id)
                        for loaded_name in raw_res.get("loaded_tool_names") or []:
                            if loaded_name not in turn_loaded_names:
                                turn_loaded_names.append(loaded_name)
                        res_str = json.dumps(raw_res)
                    except Exception as exc:
                        is_err = True
                        res_str = json.dumps({"error": str(exc)})
                        logger.warning(
                            "[tool_execution_node] Tool '%s' raised exception: %s",
                            t_name,
                            exc,
                        )
                elif t_name in tool_map:
                    try:
                        raw_res = tool_map[t_name].invoke(t_args)
                        if (
                            lazy_enabled
                            and tool_registry.is_deferred_tool(t_name)
                            and t_name not in turn_loaded_names
                        ):
                            turn_loaded_names.append(t_name)
                        res_str = _compact_tool_result_for_llm(t_name, raw_res)
                    except Exception as exc:
                        is_err = True
                        res_str = json.dumps({"error": str(exc)})
                        logger.warning(
                            "[tool_execution_node] Tool '%s' raised exception: %s",
                            t_name,
                            exc,
                        )
                else:
                    is_err = True
                    res_str = json.dumps({"error": f"Unknown tool '{t_name}'"})
                    logger.warning(
                        "[tool_execution_node] Unknown tool '%s'",
                        t_name,
                    )

                duration_ms = int(max(1.0, (time.perf_counter() - started) * 1000.0))
                logger.info(
                    "[tool_execution_node] Tool '%s' finished in %d ms (ok=%s, result_chars=%d)",
                    t_name,
                    duration_ms,
                    not is_err,
                    len(res_str),
                )
                logger.debug(
                    "[tool_execution_node] Tool '%s' result preview: %r",
                    t_name,
                    res_str[:400],
                )
                tier, server_name = _classify_tool_tier(t_name)
                step_idx = len(invocations)
                summary_str = redact_sensitive_text(res_str[:500])
                invocations.append(
                    build_tool_invocation_record(
                        {
                            "span_id": tool_span_id,
                            "mcp_tier": tier,
                            "server_id": server_name,
                            "tool_name": t_name,
                            "arguments_json": redacted_args_json,
                            "result_summary_json": summary_str,
                            "is_error": is_err,
                            "duration_ms": duration_ms,
                        },
                        step_index=step_idx,
                        include_legacy_aliases=True,
                    )
                )
                tool_messages.append(ToolMessage(content=res_str, tool_call_id=t_id, name=t_name))

        live_tracker = get_session_combat_tracker(session_id) or {}
        live_combat_active = bool(live_tracker.get("combat_active") or live_tracker.get("is_active")) or (
            bool(state.get("combat_active"))
            and not bool(live_tracker.get("combatants"))
            and int(live_tracker.get("tick", 1) or 1) <= 1
            and int(live_tracker.get("round", 1) or 1) <= 1
        )
        return {
            "messages": tool_messages,
            "tool_invocations": invocations,
            "loaded_tool_packs": turn_loaded_packs,
            "loaded_tool_names": turn_loaded_names,
            "combat_active": live_combat_active,
            "active_npcs": get_session_npcs(session_id),  # type: ignore[typeddict-item]
            "active_map": get_session_map(session_id),  # type: ignore[typeddict-item]
            "world_ledger": get_session_world_ledger(session_id),
        }

    def route_after_supervisor(
        state: AiGmSessionState,
    ) -> Literal["tool_execution_node", "publish_gm_response"]:
        messages = state.get("messages") or []
        if messages:
            last_msg = messages[-1]
            if getattr(last_msg, "tool_calls", None):
                return "tool_execution_node"
        return "publish_gm_response"

    def publish_gm_response(state: AiGmSessionState) -> dict[str, Any]:
        session_id = state.get("session_id", "default")
        ensure_turn_context(session_id)
        operating_mode = state.get("operating_mode", "autonomous")
        human_gm_id = state.get("human_gm_user_id")
        messages = state.get("messages") or []
        reply_text = ""
        for msg in reversed(messages):
            if isinstance(msg, HumanMessage):
                # Never walk backwards past the current turn's HumanMessage boundary
                break
            if isinstance(msg, AIMessage):
                candidate = _extract_ai_message_text(msg)
                if candidate:
                    reply_text = candidate
                    break

        is_ooc_turn = is_ooc_or_rules_query(state.get("trigger_event"))
        is_mixed_turn = is_mixed_ic_ooc_turn(state.get("trigger_event"))
        if (is_ooc_turn or is_mixed_turn) and reply_text:
            reply_text = strip_leaked_ooc_header(reply_text)
        if operating_mode == "co_pilot":
            channel = "GM_WHISPER"
        elif is_ooc_turn:
            channel = "OUT_OF_CHARACTER"
        else:
            channel = "IN_CHARACTER"
        invocations = list(state.get("tool_invocations") or [])
        already_narrated = any(
            inv.get("tool_name") == "narrate_to_session" and not inv.get("is_error")
            for inv in invocations
        )

        with span_scope("publish_gm_response"):
            if reply_text and not already_narrated:
                trigger_vis = str(
                    (state.get("trigger_event") or {}).get("channel") or "PUBLIC"
                ).upper()
                trigger_uid = ((state.get("trigger_event") or {}).get("actor") or {}).get(
                    "user_id"
                )
                if operating_mode == "co_pilot":
                    visibility = "PRIVATE"
                    recipients = (
                        [human_gm_id] if human_gm_id else ([trigger_uid] if trigger_uid else [])
                    )
                elif trigger_vis in {"PRIVATE", "GM_ONLY"} and trigger_uid:
                    visibility = "PRIVATE"
                    recipients = [trigger_uid]
                else:
                    visibility = "PUBLIC"
                    recipients = []
                reply_channel_ctx = (
                    "OUT_OF_CHARACTER"
                    if (is_ooc_turn and operating_mode != "co_pilot")
                    else "GM_NARRATION"
                )
                base = _signaling_base_url()
                if base:
                    _, status_code, err_detail = http_post_json_detailed(
                        f"{base}/api/gm/sessions/{session_id}/chat",
                        {
                            "visibility": visibility,
                            "recipient_user_ids": recipients,
                            "channel_context": reply_channel_ctx,
                            "body": reply_text,
                            "model_id": cfg.model_id,
                            "speaker_override": None,
                        },
                        timeout=2.5,
                        client_cls=httpx.Client,
                    )
                    if status_code is not None:
                        logger.info(
                            "[publish_gm_response] Posted GM reply (visibility=%s, recipients=%s, status=%d)",
                            visibility,
                            recipients,
                            status_code,
                        )
                    else:
                        logger.warning(
                            "[publish_gm_response] Could not post GM reply to satya-signaling (%s): %s",
                            base,
                            err_detail or "unreachable",
                        )

            started_ms = state.get("turn_started_ms") or (time.perf_counter() * 1000.0)
            latency_ms = int(max(1.0, (time.perf_counter() * 1000.0) - started_ms))
            trigger = state.get("trigger_event") or {}
            default_actor = {
                "user_id": "u-player-unknown",
                "username": "player",
                "display_name": "Player",
                "participant_kind": "HUMAN",
                "role": "PLAYER",
                "character_id": None,
                "ai_agent_info": None,
            }
            raw_actor = trigger.get("actor") or default_actor
            trigger_actor = {**default_actor, **raw_actor}

            total_in = 0
            total_cached = 0
            total_out = 0
            total_thinking = 0
            llm_calls = 0
            for msg in reversed(list(state.get("messages") or [])):
                if isinstance(msg, HumanMessage):
                    break
                if isinstance(msg, AIMessage):
                    llm_calls += 1
                    msg_usage = extract_usage_from_message(msg)
                    total_in += msg_usage["input_tokens"]
                    total_cached += msg_usage["cached_tokens"]
                    total_out += msg_usage["output_tokens"]
                    total_thinking += msg_usage["thinking_tokens"]

            usage_estimated = total_in == 0 and total_out == 0
            eff_prompt_tokens = total_in if total_in > 0 else max(32, len(str(trigger)) // 4)
            eff_completion_tokens = total_out if total_out > 0 else max(16, len(reply_text) // 4)
            turn_usage = record_session_turn_usage(
                session_id,
                provider=cfg.provider,
                model_id=cfg.model_id,
                input_tokens=eff_prompt_tokens,
                cached_tokens=total_cached,
                output_tokens=eff_completion_tokens,
                thinking_tokens=total_thinking,
                llm_calls=max(1, llm_calls),
                usage_estimated=usage_estimated,
            )

            trajectory_payload = build_trajectory_report_payload(
                turn_id_prefix="turn",
                operating_mode=operating_mode,
                trigger_actor=trigger_actor,
                trigger_event_id=str(trigger.get("event_id") or f"ev-{uuid.uuid4().hex[:8]}"),
                trigger_summary=str(trigger.get("content") or "AI GM Turn")[:240],
                llm_provider=cfg.provider,
                reasoning_model_id=cfg.model_id,
                vision_model_id=cfg.vision_model_id,
                ruleset_engine_id="satya-d20",
                tool_invocations=invocations,
                rag_tool_names=frozenset(
                    {
                        "lookup_npc_profile",
                        "lookup_character_sheet",
                        "get_combat_tracker_state",
                        "search_gm_memory_and_docs",
                        "query_satya_rules",
                        "query_campaign_lore",
                        "read_gm_documents",
                    }
                ),
                prompt_tokens=eff_prompt_tokens,
                completion_tokens=eff_completion_tokens,
                cached_tokens=total_cached,
                total_turn_latency_ms=latency_ms,
            )
            report_trajectory_to_rust(session_id, trajectory_payload)

            return {
                "final_reply": reply_text,
                "final_channel": channel,
                "trace_id": trajectory_payload["trace_id"],
                "turn_logs": trajectory_payload["turn_logs"],
                "turn_usage": turn_usage,
            }

    workflow = StateGraph(AiGmSessionState)
    workflow.add_node("sync_session_context", sync_session_context)
    workflow.add_node("party_turn_gate_node", party_turn_gate_node)
    workflow.add_node("scenario_director_node", scenario_director_node)
    workflow.add_node("npc_action_resolution_node", npc_action_resolution_node)
    workflow.add_node("gm_supervisor_node", gm_supervisor_node)
    workflow.add_node("tool_execution_node", tool_execution_node)
    workflow.add_node("publish_gm_response", publish_gm_response)

    workflow.add_edge(START, "sync_session_context")
    workflow.add_edge("sync_session_context", "party_turn_gate_node")
    workflow.add_conditional_edges(
        "party_turn_gate_node",
        route_after_party_gate,
        {
            "scenario_director_node": "scenario_director_node",
            "publish_gm_response": "publish_gm_response",
        },
    )
    workflow.add_edge("scenario_director_node", "npc_action_resolution_node")
    workflow.add_edge("npc_action_resolution_node", "gm_supervisor_node")
    workflow.add_conditional_edges(
        "gm_supervisor_node",
        route_after_supervisor,
        {
            "tool_execution_node": "tool_execution_node",
            "publish_gm_response": "publish_gm_response",
        },
    )
    workflow.add_edge("tool_execution_node", "gm_supervisor_node")
    workflow.add_edge("publish_gm_response", END)

    memory = checkpointer if checkpointer is not None else MemorySaver()
    return workflow.compile(checkpointer=memory)
