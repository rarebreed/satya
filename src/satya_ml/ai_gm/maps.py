"""Procedural Continuous Vector Tactical Map Generator, Point-and-Click Movement, Analytical LoS Raycaster & VLM Inspector.

Implements the AI GM tactical spatial pipeline synchronized with `satya-engine` and `satya-web` (`wgpu` 3D/2D diorama):
- `generate_tactical_map`: Generates a continuous metric vector battlemap (`wall_edges`, 360°-rotatable `props` with
  `center_x_cm`/`center_y_cm`/`span_w_cm`/`span_h_cm`, `tiles: []`, `token_visuals`, `cell_size_cm = 100` visual scale)
  alongside a coordinate-labeled top-down SVG battlemap under `data/maps/`, and broadcasts `MAP_UPDATED` via
  `POST /api/gm/sessions/:id/map`.
- `move_map_token`: Validates continuous metric board bounds, wall/closed-door segment collisions, and rotated OBB prop
  occupancy (`0.30m` token radius), updates `pos_x_cm`/`pos_y_cm` (and derived `grid_x`/`grid_y`) and facing orientation,
  re-renders the SVG battlemap on disk, and broadcasts `MAP_UPDATED`.
- `inspect_tactical_map`: Evaluates continuous metric pairwise distances, analytical 2D segment/OBB raycast lines of sight,
  and cover `Δ_ext` (`+0` Clear, `+3` Concealment, `+4` Low Cover, `+6` High Cover, `+16` Blocked), and optionally invokes
  the session's multimodal vision model (`build_gm_chat_model(cfg, for_vision=True)`).
"""

from __future__ import annotations

import base64
import json
import logging
import math
import uuid
from collections.abc import Mapping, Sequence
from pathlib import Path
from typing import Any, Final

import httpx

from satya_py import maps as _maps, schema as _schema
from satya_py.enums import (
    CoverGrade,
    MapContinuationDir,
    SectorPreset,
    SpatialSensoryChannel,
)

from satya_ml.ai_gm.models import SessionLlmConfig, build_gm_chat_model
from satya_ml.campaign_config import (
    get_active_campaign_pack,
    get_pack_default_tokens,
    get_pack_zone_labels,
)
from satya_ml.ai_gm.tool_spec import SessionStore, satya_gm_tool
from satya_ml.signaling_client import (
    OFFLINE_SIGNALING_VALUES as _OFFLINE_SIGNALING_VALUES,
    http_post_json,
    http_post_json_detailed,
    repo_root as _repo_root,
    service_auth_headers,
    signaling_base_url,
)

logger = logging.getLogger(__name__)

try:
    from langchain_core.messages import HumanMessage
except ImportError:  # pragma: no cover
    HumanMessage = None  # type: ignore[assignment,misc]


SectorPresetId = SectorPreset
SensoryChannel = SpatialSensoryChannel

_SESSION_MAPS: Final[SessionStore[dict[str, Any]]] = SessionStore()
_SESSION_LLM_CONFIGS: Final[SessionStore[SessionLlmConfig]] = SessionStore()


def using_satya_py_map_backend() -> bool:
    """Return ``True``; all tactical map collision, LoS, and procedural generation runs via Rust ``satya_py.maps``."""
    return True


# Sourced from Rust `satya_maps::map_dressing::PROP_CATALOG` (zero Python enum list drift).
_NON_SOLID_PROP_KINDS: Final[frozenset[str]] = frozenset(_maps.list_non_solid_prop_kinds())

# Canonical vector state keys synchronized verbatim between Rust map outputs and session dict.
_MAP_STATE_SYNC_KEYS: Final[tuple[str, ...]] = (
    "grid_width",
    "grid_height",
    "wall_edges",
    "props",
    "surfaces",
    "floors",
    "active_floor",
    "world_sectors",
    "ambient_light_delta_ext",
    "faraday_zones",
    "surveillance_nodes",
)


def _merge_rust_map_fields(
    cur: dict[str, Any],
    rust_map: Mapping[str, Any],
    *,
    keys: tuple[str, ...] = _MAP_STATE_SYNC_KEYS,
    sync_optional_ground: bool = False,
) -> dict[str, Any]:
    updated = dict(cur)
    for k in keys:
        if k in rust_map:
            v = rust_map[k]
            if isinstance(v, list):
                updated[k] = list(v)
            elif k in ("grid_width", "grid_height", "active_floor", "ambient_light_delta_ext"):
                updated[k] = int(v or 0)
            else:
                updated[k] = v
    if sync_optional_ground:
        for opt_key in ("ground_floor_override", "ground_tint_rgb"):
            if opt_key in rust_map and rust_map[opt_key] is not None:
                updated[opt_key] = rust_map[opt_key]
            else:
                updated.pop(opt_key, None)
    return updated


def clear_session_map_caches(session_id: str | None = None) -> None:
    """Clear in-memory tactical map, LLM config, and spatial pin caches for `session_id` (or all)."""
    _SESSION_MAPS.reset(session_id)
    _SESSION_LLM_CONFIGS.reset(session_id)
    _SESSION_SPATIAL_PINS.reset(session_id)


def _signaling_base_url() -> str:
    return signaling_base_url()


def _gm_service_token() -> str:
    from satya_ml.ai_gm.tools import _gm_service_token as _shared_gm_service_token

    return _shared_gm_service_token()


def _gm_headers() -> dict[str, str]:
    headers = service_auth_headers(include_trace=False)
    headers["Authorization"] = f"Bearer {_gm_service_token()}"
    return headers


def get_session_map(session_id: str) -> dict[str, Any] | None:
    """Return the current tactical map state for `session_id`, if any."""
    return _SESSION_MAPS.get(session_id)


def set_session_map(session_id: str, map_state: dict[str, Any] | None) -> None:
    """Update the cached tactical map state for `session_id`."""
    if map_state is None:
        _SESSION_MAPS.pop(session_id, None)
    else:
        _SESSION_MAPS[session_id] = map_state


def set_session_llm_config(session_id: str, cfg: SessionLlmConfig) -> None:
    """Cache the active `SessionLlmConfig` for `session_id` so `inspect_tactical_map` can select the vision model."""
    _SESSION_LLM_CONFIGS[session_id] = cfg


def get_session_llm_config(session_id: str) -> SessionLlmConfig | None:
    """Return the cached `SessionLlmConfig` for `session_id`, if configured."""
    return _SESSION_LLM_CONFIGS.get(session_id)


def infer_sector_preset(theme: str, *, remap_scifi: bool = False) -> str:
    """Map free-text scene theme to one of the 32 canonical `satya-maps` `SectorPreset` codes."""
    default_preset = str(
        get_active_campaign_pack().get("default_sector_preset") or SectorPreset.URBAN_CROSSROADS
    )
    return _maps.infer_sector_preset(
        theme or "",
        default_preset=default_preset,
        remap_scifi=remap_scifi,
    )


def _infer_model_preset(label: str, is_hidden: bool = False) -> str:
    return _maps.infer_token_model_preset(label, is_hidden)


def normalize_token(tok: Mapping[str, Any]) -> dict[str, Any]:
    """Normalize a token placement dictionary to include continuous `pos_x_cm`/`pos_y_cm`, derived cell coords, and `.glb` fields."""
    if tok.get("pos_x_cm") is not None and tok.get("pos_y_cm") is not None:
        px_cm = int(tok["pos_x_cm"])
        py_cm = int(tok["pos_y_cm"])
    else:
        gx_in = int(tok.get("grid_x", tok.get("x", 0)))
        gy_in = int(tok.get("grid_y", tok.get("y", 0)))
        px_cm = gx_in * 100 + 50
        py_cm = gy_in * 100 + 50
    gx = px_cm // 100
    gy = py_cm // 100
    tid = str(tok.get("token_id", tok.get("entity_id", f"tok-{uuid.uuid4().hex[:6]}")))
    lbl = str(tok.get("label", tid))
    vis = str(tok.get("visibility") or ("GM_ONLY" if tok.get("gm_only") else "PUBLIC")).upper()
    hidden = bool(tok.get("is_hidden") or tok.get("hidden") or tok.get("gm_only") or vis == "GM_ONLY")
    if hidden:
        vis = "GM_ONLY"
    out: dict[str, Any] = {
        "token_id": tid,
        "entity_id": str(tok.get("entity_id", tid)),
        "label": lbl,
        "actor": tok.get("actor"),
        "pos_x_cm": px_cm,
        "pos_y_cm": py_cm,
        "grid_x": gx,
        "grid_y": gy,
        "x": gx,
        "y": gy,
        "color_hex": str(tok.get("color_hex", "#38bdf8")),
        "model_preset": str(tok.get("model_preset") or _infer_model_preset(lbl, hidden)),
        "facing_deg": int(tok.get("facing_deg", 270 if "sentry" in lbl.lower() else 90)),
        "floor_index": int(tok.get("floor_index", 0)),
        "elevation_cm": int(tok.get("elevation_cm", 0)),
        "is_hidden": hidden,
        "gm_only": bool(tok.get("gm_only") or hidden),
        "visibility": vis,
        "status_badges": list(tok.get("status_badges", [])),
    }
    if tok.get("faction") is not None:
        out["faction"] = str(tok.get("faction"))
    if tok.get("stance_pose") is not None:
        out["stance_pose"] = str(tok.get("stance_pose"))
    if tok.get("portrait_url") is not None:
        out["portrait_url"] = str(tok.get("portrait_url"))
    return out


def _format_pair_los_tag(grade_raw: str, delta: int) -> str:
    grade = str(grade_raw or CoverGrade.CLEAR).upper()
    if grade == CoverGrade.BLOCKED:
        return f" [PARTIAL COVER / OBSTRUCTED] (Blocked LoS Δ_ext +{delta})"
    if grade == CoverGrade.HIGH_COVER:
        return f" [PARTIAL COVER / OBSTRUCTED] (High Cover Δ_ext +{delta})"
    if grade == CoverGrade.LOW_COVER:
        return f" [PARTIAL COVER / OBSTRUCTED] (Low Cover Δ_ext +{delta})"
    if grade == CoverGrade.CONCEALMENT:
        return f" [CONCEALMENT] (Foliage/Screen Δ_ext +{delta})"
    return " [CLEAR LOS]"


def render_tactical_svg(
    map_id: str,
    theme: str,
    width: int,
    height: int,
    tokens: list[dict[str, Any]],
    tiles: list[str] | None = None,
    wall_edges: list[dict[str, Any]] | None = None,
    props: list[dict[str, Any]] | None = None,
    *,
    surfaces: list[dict[str, Any]] | None = None,
    floors: list[dict[str, Any]] | None = None,
    active_floor: int = 0,
    theme_preset: str | None = None,
    seed: int = 42,
    style: str | None = None,
) -> str:
    """Render canonical 2D battlemap SVG via Rust `satya_map_art` (`satya_py.maps.render_tactical_map_svg`)."""
    payload: dict[str, Any] = {
        "map_id": map_id,
        "title": theme,
        "theme": theme,
        "grid_width": int(width),
        "grid_height": int(height),
        "active_floor": int(active_floor),
        "seed": int(seed),
        "tokens": list(tokens or []),
        "tiles": list(tiles or []),
        "wall_edges": list(wall_edges or []),
        "props": list(props or []),
        "surfaces": list(surfaces or []),
        "floors": list(floors or []),
    }
    if theme_preset:
        payload["theme_preset"] = theme_preset
    return _maps.render_tactical_map_svg(_build_rust_map_payload(payload), style=style)


def _write_map_svg_file(session_id: str, map_state: dict[str, Any]) -> None:
    map_id = str(map_state.get("map_id", "map"))
    maps_dir = _repo_root() / "data" / "maps"
    maps_dir.mkdir(parents=True, exist_ok=True)
    svg_path = maps_dir / f"{session_id}_{map_id}.svg"
    try:
        svg = render_tactical_svg(
            map_id,
            str(map_state.get("theme", map_state.get("title", "Tactical Map"))),
            int(map_state.get("grid_width", 16)),
            int(map_state.get("grid_height", 12)),
            list(map_state.get("tokens") or []),
            list(map_state.get("tiles") or []) or None,
            list(map_state.get("wall_edges") or []),
            list(map_state.get("props") or []),
            surfaces=list(map_state.get("surfaces") or []),
            floors=list(map_state.get("floors") or []),
            active_floor=int(map_state.get("active_floor", 0)),
            theme_preset=map_state.get("theme_preset"),
            seed=int(map_state.get("seed") or 42),
        )
        svg_path.write_text(svg, encoding="utf-8")
    except OSError:
        pass


def _merge_tokens_with_visuals(map_state: dict[str, Any]) -> list[dict[str, Any]]:
    """Merge `token_visuals[]` metadata (floor, elevation, continuous cm coords, pose, preset) into `tokens`."""
    active_floor = int(map_state.get("active_floor", 0))
    vis_by_eid = {
        str(v.get("entity_id") or ""): v
        for v in (map_state.get("token_visuals") or [])
        if isinstance(v, dict) and v.get("entity_id")
    }
    merged: list[dict[str, Any]] = []
    for raw in map_state.get("tokens") or []:
        if not isinstance(raw, dict):
            continue
        tok = dict(raw)
        eid = str(tok.get("entity_id") or tok.get("token_id") or "")
        vis_rec = vis_by_eid.get(eid) or {}
        for k in (
            "floor_index",
            "elevation_cm",
            "pos_x_cm",
            "pos_y_cm",
            "stance_pose",
            "portrait_url",
            "model_preset",
            "color_hex",
            "facing_deg",
        ):
            if tok.get(k) is None and vis_rec.get(k) is not None:
                tok[k] = vis_rec[k]
        if tok.get("floor_index") is None:
            tok["floor_index"] = active_floor
        merged.append(normalize_token(tok))
    return merged


def _build_wire_tokens_and_visuals(
    map_state: dict[str, Any],
) -> tuple[list[dict[str, Any]], list[dict[str, Any]]]:
    active_floor = int(map_state.get("active_floor", 0))
    merged = _merge_tokens_with_visuals(map_state)
    norm = _schema.normalize_tactical_map(
        {
            "active_floor": active_floor,
            "tokens": merged,
            "token_visuals": list(map_state.get("token_visuals") or []),
        }
    )
    return list(norm.get("tokens") or []), list(norm.get("token_visuals") or [])


def _sync_map_with_signaling(session_id: str, map_state: dict[str, Any]) -> None:
    wire_payload = _build_rust_map_payload(map_state)
    base = _signaling_base_url()
    if not base:
        return
    _, status_code, err_body = http_post_json_detailed(
        f"{base}/api/gm/sessions/{session_id}/map",
        wire_payload,
        timeout=5.0,
        include_trace=False,
        record_event_id=False,
        client_cls=httpx.Client,
    )
    if status_code is not None and status_code != 200:
        logger.warning(
            "[_sync_map_with_signaling] Failed to sync map '%s' for session '%s' (status=%s): %s",
            map_state.get("map_id"),
            session_id,
            status_code,
            err_body,
        )


_SESSION_SPATIAL_PINS: Final[SessionStore[list[dict[str, Any]]]] = SessionStore()

_TOKEN_RADIUS_M: Final[float] = 0.30


def _parse_sensory_channel(raw: str) -> str:
    key = str(raw or "").strip().upper()
    if key in set(SpatialSensoryChannel):
        return SpatialSensoryChannel(key).value
    for prefix, ch in (
        ("SIG", SpatialSensoryChannel.SIGHT),
        ("VIS", SpatialSensoryChannel.SIGHT),
        ("OPT", SpatialSensoryChannel.SIGHT),
        ("HEA", SpatialSensoryChannel.HEARING),
        ("AUD", SpatialSensoryChannel.HEARING),
        ("SOU", SpatialSensoryChannel.HEARING),
        ("OLF", SpatialSensoryChannel.OLFACTION),
        ("SME", SpatialSensoryChannel.OLFACTION),
        ("SCE", SpatialSensoryChannel.OLFACTION),
        ("ITU", SpatialSensoryChannel.INTUITION),
        ("INS", SpatialSensoryChannel.INTUITION),
        ("GUT", SpatialSensoryChannel.INTUITION),
    ):
        if key.startswith(prefix):
            return ch.value
    return SpatialSensoryChannel.SIGHT.value


def get_session_spatial_pins(session_id: str) -> list[dict[str, Any]]:
    """Return all registered spatial sensory clue pins for `session_id`."""
    return list(_SESSION_SPATIAL_PINS.get(session_id, []))


def clear_session_spatial_pins(session_id: str | None = None) -> None:
    """Clear spatial clue pins for `session_id` (or all sessions when omitted)."""
    _SESSION_SPATIAL_PINS.reset(session_id)


def _build_rust_map_payload(map_state: dict[str, Any]) -> dict[str, Any]:
    """Build a canonical `GmMapUpdateRequest`-compatible payload dict via Rust ``satya_py.schema``."""
    payload = dict(map_state)
    if not payload.get("theme_preset"):
        theme = str(payload.get("theme") or payload.get("title") or "").strip()
        payload["theme_preset"] = infer_sector_preset(theme) if theme else SectorPreset.URBAN_CROSSROADS.value
    if payload.get("seed") is None:
        payload["seed"] = 42
    if payload.get("tokens"):
        payload["tokens"] = _merge_tokens_with_visuals(map_state)
    return _schema.normalize_tactical_map(payload)


def _extract_narrative_manifest(map_state: dict[str, Any]) -> dict[str, Any]:
    """Compute semantic `SectorNarrativeManifest` dict via Rust ``satya_py.maps``."""
    try:
        parsed = _maps.extract_narrative_manifest(_build_rust_map_payload(map_state))
        if isinstance(parsed, dict):
            return parsed
    except Exception:
        pass
    return {}


def _check_rust_collision(
    map_payload: dict[str, Any] | str,
    x_m: float,
    y_m: float,
    floor_index: int | None = None,
) -> bool:
    """Invoke ``satya_py.maps.check_token_collision`` forwarding `floor_index`."""
    return _maps.check_token_collision(
        map_payload,
        x_m,
        y_m,
        _TOKEN_RADIUS_M,
        floor_index=floor_index,
    )


def _write_and_sync_map_state(session_id: str, map_state: dict[str, Any]) -> dict[str, Any]:
    """Write SVG preview on disk, attach narrative manifest, cache in memory, and sync signaling."""
    _write_map_svg_file(session_id, map_state)

    manifest = _extract_narrative_manifest(map_state)
    if manifest:
        map_state["narrative_manifest"] = manifest
    set_session_map(session_id, map_state)
    _sync_map_with_signaling(session_id, map_state)
    return map_state


@satya_gm_tool(pack="tactical_maps", tier="TIER_1_SATYA_CORE")
def generate_tactical_map(
    session_id: str,
    theme: str,
    width: int | None = None,
    height: int | None = None,
    initial_tokens: list[dict[str, Any]] | None = None,
    seed: int = 42,
    economic_tier: str | None = None,
    zoning: str | None = None,
    scale: str | None = None,
) -> dict[str, Any]:
    """Generate a continuous vector 3D/2D tactical battlemap (backed by `satya-maps` procedural multi-floor sectors) and broadcast `MAP_UPDATED`."""
    map_id = f"map-{uuid.uuid4().hex[:8]}"
    allow_scifi = bool(get_active_campaign_pack().get("allow_scifi_sector_presets", True))
    preset = infer_sector_preset(theme, remap_scifi=not allow_scifi)

    req_w = int(width) if width is not None else None
    req_h = int(height) if height is not None else None
    engine_map = _maps.generate_procedural_sector(
        map_id,
        preset,
        theme,
        req_w,
        req_h,
        int(seed),
        economic_tier,
        zoning,
        scale,
    )
    merged_base = _merge_rust_map_fields(
        {
            "event_type": "MAP_GENERATED",
            "map_id": map_id,
            "title": theme,
            "theme": theme,
            "theme_preset": preset,
            "cell_size_cm": 100,
            "seed": int(seed),
            "tiles": [],
            "grid_width": int(engine_map.get("grid_width", req_w or 24)),
            "grid_height": int(engine_map.get("grid_height", req_h or 20)),
        },
        engine_map,
        sync_optional_ground=True,
    )
    w = int(merged_base["grid_width"])
    h = int(merged_base["grid_height"])
    active_floor = int(merged_base.get("active_floor", 0))
    floors = list(merged_base.get("floors") or [])
    merged_base["notes"] = str(
        engine_map.get("notes")
        or f"Continuous Vector Tactical Diorama & SVG battlemap for {theme} ({preset})"
    )

    raw_tokens: Sequence[Mapping[str, Any]] = (
        list(initial_tokens) if initial_tokens else get_pack_default_tokens(w, h)
    )
    tokens = _merge_tokens_with_visuals({"active_floor": active_floor, "tokens": list(raw_tokens)})
    floor_elevs = {
        int(fl.get("floor_index", 0)): int(fl.get("elevation_cm", 0))
        for fl in floors
        if isinstance(fl, dict)
    }
    probe_json = _build_rust_map_payload({**merged_base, "tokens": []})
    desired_spawns: list[tuple[int, int, int | None]] = []
    for tok in tokens:
        tok_floor = int(tok.get("floor_index", active_floor))
        tok["floor_index"] = tok_floor
        tok["elevation_cm"] = floor_elevs.get(tok_floor, tok_floor * 300)
        desired_spawns.append((int(tok.get("pos_x_cm", 250)), int(tok.get("pos_y_cm", 250)), tok_floor))
    resolved_spawns = _maps.find_clear_token_positions_cm(probe_json, desired_spawns) if tokens else []
    for tok, (nx_cm, ny_cm) in zip(tokens, resolved_spawns, strict=True):
        tok["pos_x_cm"] = nx_cm
        tok["pos_y_cm"] = ny_cm
        tok["grid_x"] = max(0, min(w - 1, nx_cm // 100))
        tok["grid_y"] = max(0, min(h - 1, ny_cm // 100))
        tok["x"] = tok["grid_x"]
        tok["y"] = tok["grid_y"]
        tok.setdefault("entity_id", tok.get("token_id"))

    _, wire_visuals = _build_wire_tokens_and_visuals(
        {"active_floor": active_floor, "tokens": tokens}
    )
    filename = f"{session_id}_{map_id}.svg"
    map_state: dict[str, Any] = {
        **merged_base,
        "image_url": f"/maps/{filename}",
        "map_image_url": f"/maps/{filename}",
        "tokens": tokens,
        "token_visuals": wire_visuals,
    }
    return _write_and_sync_map_state(session_id, map_state)


@satya_gm_tool(pack="tactical_maps", tier="TIER_1_SATYA_CORE")
def continue_tactical_map(
    session_id: str,
    direction: str,
    preset_override: str | None = None,
    seed: int = 0,
) -> dict[str, Any]:
    """Continue the active macro-world tactical map seamlessly into the neighboring NORTH, SOUTH, EAST, or WEST sector."""
    cur = get_session_map(session_id)
    if cur is None:
        return {"error": f"No active tactical map for session '{session_id}'."}
    working = dict(cur)
    working["tokens"] = _merge_tokens_with_visuals(working)
    preset_override_arg = (
        infer_sector_preset(preset_override)
        if (preset_override and preset_override.strip())
        else None
    )
    if preset_override_arg:
        working["theme_preset"] = preset_override_arg
    try:
        cont = _maps.continue_procedural_map(
            _build_rust_map_payload(working),
            MapContinuationDir(direction.strip().upper()).value,
            int(seed) if seed else None,
            preset_override_arg,
        )
    except Exception as exc:
        return {"error": f"Failed to continue map '{direction}': {exc}"}

    updated = _merge_rust_map_fields(cur, cont, sync_optional_ground=True)
    updated["event_type"] = "MAP_CONTINUED"
    if "token_visuals" in cont and isinstance(cont.get("token_visuals"), list):
        updated["token_visuals"] = list(cont["token_visuals"])
    if "tokens" in cont and isinstance(cont.get("tokens"), list):
        updated["tokens"] = _merge_tokens_with_visuals(cont)
    else:
        updated["tokens"] = _merge_tokens_with_visuals(updated)
    updated["theme_preset"] = str(cont.get("theme_preset") or cur.get("theme_preset", "urban_crossroads"))
    updated["notes"] = str(cont.get("notes") or cur.get("notes", ""))
    return _write_and_sync_map_state(session_id, updated)


@satya_gm_tool(pack="tactical_maps", tier="TIER_1_SATYA_CORE")
def switch_tactical_map_floor(session_id: str, target_floor_index: int) -> dict[str, Any]:
    """Switch the active vertical floor (`floor_index` such as `-1`, `0`, `1`) on a multi-story procedural map."""
    cur = get_session_map(session_id)
    if cur is None:
        return {"error": f"No active tactical map for session '{session_id}'."}
    try:
        switched = _maps.switch_map_floor(
            _build_rust_map_payload(cur),
            int(target_floor_index),
        )
    except Exception as exc:
        return {"error": f"Failed to switch floor to {target_floor_index}: {exc}"}

    updated = _merge_rust_map_fields(
        cur,
        switched,
        keys=("active_floor", "wall_edges", "props", "surfaces", "floors"),
    )
    updated["event_type"] = "FLOOR_SWITCHED"
    updated["tokens"] = _merge_tokens_with_visuals(cur)
    updated["token_visuals"] = _build_wire_tokens_and_visuals(
        {
            "active_floor": updated["active_floor"],
            "tokens": updated["tokens"],
            "token_visuals": cur.get("token_visuals") or [],
        }
    )[1]
    return _write_and_sync_map_state(session_id, updated)


@satya_gm_tool(pack="tactical_maps", tier="TIER_1_SATYA_CORE")
def register_spatial_clue_pin(
    session_id: str,
    pin_id: str,
    channel: str,
    pos_x_m: float,
    pos_y_m: float,
    radius_m: float,
    whisper_text: str,
    base_difficulty_mod: int = 0,
    floor_index: int = 0,
    requires_los: bool = False,
    one_shot: bool = True,
    grants_audit_proof_tag: str = "",
) -> dict[str, Any]:
    """Place a hidden spatial sensory clue (`SIG`/`HEA`/`OLF`/`ITU`) that whispers automatically during token movement (and optionally mints a verified `AuditProofToken`)."""
    norm_channel = _parse_sensory_channel(channel)
    pin = {
        "pin_id": str(pin_id).strip() or f"pin-{uuid.uuid4().hex[:6]}",
        "x_m": float(pos_x_m),
        "y_m": float(pos_y_m),
        "floor_index": int(floor_index),
        "channel": norm_channel,
        "difficulty_tn": max(2, 10 + int(base_difficulty_mod)),
        "max_range_m": max(1.0, float(radius_m)),
        "whisper_text": str(whisper_text),
        "revealed_to": [],
        "requires_los": bool(requires_los),
        "one_shot": bool(one_shot),
        "grants_audit_proof_tag": str(grants_audit_proof_tag or "").strip(),
    }
    pins = [p for p in _SESSION_SPATIAL_PINS.get(session_id, []) if p.get("pin_id") != pin["pin_id"]]
    pins.append(pin)
    _SESSION_SPATIAL_PINS[session_id] = pins
    return {
        "status": "ok",
        "session_id": session_id,
        "pin": pin,
        "pin_count": len(pins),
    }


@satya_gm_tool(pack="combat", tier="TIER_1_SATYA_CORE")
def move_map_token(
    session_id: str,
    token_id: str,
    to_x: int = 0,
    to_y: int = 0,
    to_x_cm: int | None = None,
    to_y_cm: int | None = None,
    sensory_tns: dict[str, int] | None = None,
    to_floor: int | None = None,
) -> dict[str, Any]:
    """Move a token continuously to `(to_x_cm, to_y_cm)` (or cell `(to_x, to_y)` center) on its floor or `to_floor`, validating bounds, walls, OBB obstacles, and passive sensory clue whispers."""
    map_state = get_session_map(session_id)
    if map_state is None:
        return {"error": f"No active tactical map for session '{session_id}'."}

    grid_w = int(map_state.get("grid_width", 16))
    grid_h = int(map_state.get("grid_height", 12))
    tx_cm = int(to_x_cm) if to_x_cm is not None else int(to_x) * 100 + 50
    ty_cm = int(to_y_cm) if to_y_cm is not None else int(to_y) * 100 + 50

    margin_cm = int(round(_TOKEN_RADIUS_M * 100))
    if not (margin_cm <= tx_cm <= grid_w * 100 - margin_cm and margin_cm <= ty_cm <= grid_h * 100 - margin_cm):
        return {
            "error": f"Target coordinates ({tx_cm}cm, {ty_cm}cm) out of bounds for {grid_w}m x {grid_h}m board."
        }

    active_floor = int(map_state.get("active_floor", 0))
    tokens = _merge_tokens_with_visuals(map_state)
    matched_tok = next(
        (
            tok
            for tok in tokens
            if tok.get("token_id") == token_id
            or tok.get("entity_id") == token_id
            or str(tok.get("label", "")).lower() == token_id.lower()
        ),
        None,
    )
    target_floor = (
        int(to_floor)
        if to_floor is not None
        else int(matched_tok.get("floor_index", active_floor) if matched_tok is not None else active_floor)
    )
    target_elev_cm = next(
        (
            int(fl.get("elevation_cm", target_floor * 300))
            for fl in (map_state.get("floors") or [])
            if isinstance(fl, dict) and int(fl.get("floor_index", 0)) == target_floor
        ),
        target_floor * 300,
    )

    tx_m = tx_cm / 100.0
    ty_m = ty_cm / 100.0
    rust_map_json = _build_rust_map_payload(map_state)

    if _check_rust_collision(rust_map_json, tx_m, ty_m, floor_index=target_floor):
        return {
            "error": f"Target position ({tx_m:.2f}m, {ty_m:.2f}m) on floor {target_floor} collides with a wall or solid obstacle."
        }

    tx_cell = max(0, min(grid_w - 1, tx_cm // 100))
    ty_cell = max(0, min(grid_h - 1, ty_cm // 100))
    moved_entity_id = token_id
    if matched_tok is not None:
        old_x_cm = int(matched_tok.get("pos_x_cm", tx_cm))
        old_y_cm = int(matched_tok.get("pos_y_cm", ty_cm))
        if (old_x_cm, old_y_cm) != (tx_cm, ty_cm):
            matched_tok["facing_deg"] = int(round(math.degrees(math.atan2(tx_cm - old_x_cm, -(ty_cm - old_y_cm))))) % 360
        matched_tok["pos_x_cm"] = tx_cm
        matched_tok["pos_y_cm"] = ty_cm
        matched_tok["grid_x"] = tx_cell
        matched_tok["grid_y"] = ty_cell
        matched_tok["x"] = tx_cell
        matched_tok["y"] = ty_cell
        matched_tok["floor_index"] = target_floor
        matched_tok["elevation_cm"] = target_elev_cm
        moved_entity_id = str(matched_tok.get("entity_id") or matched_tok.get("token_id") or token_id)
    else:
        tokens.append(
            normalize_token(
                {
                    "token_id": token_id,
                    "entity_id": token_id,
                    "label": token_id,
                    "pos_x_cm": tx_cm,
                    "pos_y_cm": ty_cm,
                    "grid_x": tx_cell,
                    "grid_y": ty_cell,
                    "floor_index": target_floor,
                    "elevation_cm": target_elev_cm,
                    "color_hex": "#a78bfa",
                }
            )
        )

    updated = dict(map_state)
    updated.pop("passive_whispers", None)
    updated["event_type"] = "TOKEN_MOVED"
    updated["tokens"] = tokens
    updated["token_visuals"] = _build_wire_tokens_and_visuals(
        {
            "active_floor": active_floor,
            "tokens": tokens,
            "token_visuals": map_state.get("token_visuals") or [],
        }
    )[1]
    _write_map_svg_file(session_id, updated)

    pins = list(_SESSION_SPATIAL_PINS.get(session_id) or [])
    try:
        from satya_ml.ai_gm.tools import get_session_characters

        observers: list[dict[str, Any]] = [
            dict(c) for c in get_session_characters(session_id) if isinstance(c, Mapping)
        ]
        if sensory_tns:
            matched_idx = next(
                (
                    i
                    for i, o in enumerate(observers)
                    if str(o.get("character_id") or f"pc-{i}") == moved_entity_id
                ),
                None,
            )
            if matched_idx is None:
                matched_obs: dict[str, Any] = {
                    "character_id": moved_entity_id,
                    "character_name": moved_entity_id,
                    "characteristics": {},
                }
                observers.append(matched_obs)
            else:
                matched_obs = dict(observers[matched_idx])
                matched_obs["characteristics"] = dict(matched_obs.get("characteristics") or {})
                observers[matched_idx] = matched_obs
            chars_map = matched_obs["characteristics"]
            for sk, sv in sensory_tns.items():
                if isinstance(sv, (int, float)):
                    chars_map[str(sk).lower()] = int(sv)

        updated_rust_json = _build_rust_map_payload(updated)
        try:
            whispers = _maps.evaluate_passive_perceptions(
                updated_rust_json, moved_entity_id, observers, pins or None
            )
        except Exception:
            whispers = _maps.evaluate_passive_perceptions(
                updated_rust_json, moved_entity_id, [], pins or None
            )
        if whispers:
            updated["passive_whispers"] = whispers
            triggered_ids = {str(w.get("pin_id")): str(w.get("observer_id")) for w in whispers}
            pin_by_id = {str(p.get("pin_id")): p for p in _SESSION_SPATIAL_PINS.get(session_id, [])}
            for w in whispers:
                pin = pin_by_id.get(str(w.get("pin_id")))
                proof_tag = str(pin.get("grants_audit_proof_tag") or "").strip() if pin else ""
                if proof_tag and pin is not None:
                    existing_pid = str(pin.get("minted_audit_proof_id") or "").strip()
                    if not existing_pid:
                        from satya_ml.ai_gm.audit_and_first_contact import record_audit_proof_token

                        token = record_audit_proof_token(
                            session_id=session_id,
                            subject_or_faction=proof_tag,
                            summary=str(w.get("whisper_text") or pin.get("whisper_text") or proof_tag),
                            source_kind="spatial_pin_discovery",
                            pin_id=str(pin.get("pin_id")),
                        )
                        existing_pid = token["proof_id"]
                        pin["minted_audit_proof_id"] = existing_pid
                    w["minted_audit_proof_id"] = existing_pid
                    w["grants_audit_proof_tag"] = proof_tag
            for pin in _SESSION_SPATIAL_PINS.get(session_id, []):
                pid = str(pin.get("pin_id"))
                if pid in triggered_ids and pin.get("one_shot", True):
                    obs_id = triggered_ids[pid]
                    rev = list(pin.get("revealed_to") or [])
                    if obs_id not in rev:
                        rev.append(obs_id)
                        pin["revealed_to"] = rev
    except Exception:
        pass

    set_session_map(session_id, updated)
    _sync_map_with_signaling(session_id, updated)
    return updated


@satya_gm_tool(pack="combat", tier="TIER_1_SATYA_CORE")
def remove_map_token(
    session_id: str,
    token_id: str,
) -> dict[str, Any]:
    """Remove a miniature token from the active tactical map and prune it from the session Combat Tracker if non-player."""
    map_state = get_session_map(session_id)
    if map_state is None:
        return {"error": f"No active tactical map for session '{session_id}'."}

    needle = (token_id or "").strip()
    if not needle:
        return {"error": "Provide a non-empty `token_id` or token label to remove."}

    needle_low = needle.lower()
    tokens = _merge_tokens_with_visuals(map_state)
    matched_tok = next(
        (
            tok
            for tok in tokens
            if str(tok.get("entity_id") or "") == needle
            or str(tok.get("token_id") or "") == needle
            or str(tok.get("label") or "").strip().lower() == needle_low
            or str(tok.get("label") or "").split(" [", 1)[0].strip().lower() == needle_low
        ),
        None,
    )
    if matched_tok is None:
        available = [
            f"{tok.get('entity_id') or tok.get('token_id')} ({tok.get('label', '')})"
            for tok in tokens
        ]
        return {
            "error": f"Token '{needle}' not found on map '{map_state.get('map_id')}'.",
            "available_tokens": available,
        }

    resolved_eid = str(matched_tok.get("entity_id") or matched_tok.get("token_id") or needle)
    removed_label = str(matched_tok.get("label") or resolved_eid)
    remaining = [
        tok
        for tok in tokens
        if str(tok.get("entity_id") or "") != resolved_eid
        and str(tok.get("token_id") or "") != resolved_eid
    ]
    remaining_visuals = [
        v
        for v in (map_state.get("token_visuals") or [])
        if isinstance(v, Mapping) and str(v.get("entity_id") or "") != resolved_eid
    ]

    updated = dict(map_state)
    updated.pop("passive_whispers", None)
    updated["event_type"] = "TOKEN_REMOVED"
    updated["tokens"] = remaining
    updated["token_visuals"] = _build_wire_tokens_and_visuals(
        {
            "active_floor": int(map_state.get("active_floor", 0)),
            "tokens": remaining,
            "token_visuals": remaining_visuals,
        }
    )[1]
    _write_map_svg_file(session_id, updated)
    set_session_map(session_id, updated)
    _sync_map_with_signaling(session_id, updated)

    try:
        from satya_ml.ai_gm.tools import get_session_combat_tracker, set_session_combat_tracker

        tracker = get_session_combat_tracker(session_id)
        if isinstance(tracker, dict) and isinstance(tracker.get("combatants"), list):
            kept: list[dict[str, Any]] = []
            for comb in tracker["combatants"]:
                if not isinstance(comb, dict):
                    continue
                cid = str(comb.get("entity_id") or "")
                role = str(comb.get("role_or_faction") or "").upper()
                is_player = role in {"PLAYER", "HOST_PLAYER", "SOLO_GM", "SOLOGM"}
                if cid == resolved_eid and not is_player:
                    continue
                kept.append(comb)
            if len(kept) != len(tracker["combatants"]):
                tracker["combatants"] = kept
                set_session_combat_tracker(session_id, tracker)
    except Exception:
        pass

    base = _signaling_base_url()
    if base:
        http_post_json_detailed(
            f"{base}/api/gm/sessions/{session_id}/combat",
            {"remove_entity_id": resolved_eid},
            timeout=2.5,
            include_trace=False,
            record_event_id=False,
            client_cls=httpx.Client,
        )

    return {
        "status": "removed",
        "map_id": updated.get("map_id"),
        "removed_entity_id": resolved_eid,
        "removed_label": removed_label,
        "remaining_token_count": len(remaining),
    }


@satya_gm_tool(pack="tactical_maps", tier="TIER_1_SATYA_CORE")
def inspect_tactical_map(session_id: str, question: str) -> str:
    """Inspect the active continuous tactical map geometry, floors, zones, exits, token positions, metric distances, cover `Δ_ext`, and optional VLM analysis."""
    map_state = get_session_map(session_id)
    if map_state is None:
        return f"No active tactical map for session '{session_id}'."

    width = int(map_state.get("grid_width", 16))
    height = int(map_state.get("grid_height", 12))
    tokens = _merge_tokens_with_visuals(map_state)
    preset = str(map_state.get("theme_preset") or infer_sector_preset(str(map_state.get("theme", ""))))
    wall_edges = list(map_state.get("wall_edges") or [])
    props = list(map_state.get("props") or [])

    prop_notes = [
        f"{p.get('kind')}@({p.get('center_x_cm', 0) / 100.0:.2f}m,{p.get('center_y_cm', 0) / 100.0:.2f}m {p.get('rotation_deg', 0)}deg)"
        for p in props[:12]
    ]

    active_floor = int(map_state.get("active_floor", 0))
    token_summaries = [
        f"- {t.get('label', t.get('token_id'))} (`{t.get('token_id')}`) [Floor {int(t.get('floor_index', active_floor))}] at ({t.get('grid_x', t.get('x'))}, {t.get('grid_y', t.get('y'))}) [{int(t.get('pos_x_cm', 0)) / 100.0:.2f}m, {int(t.get('pos_y_cm', 0)) / 100.0:.2f}m]"
        for t in tokens
    ]
    pair_points = [
        (
            float(t.get("pos_x_cm", int(t.get("grid_x", t.get("x", 0))) * 100 + 50)) / 100.0,
            float(t.get("pos_y_cm", int(t.get("grid_y", t.get("y", 0))) * 100 + 50)) / 100.0,
            int(t.get("floor_index", active_floor)),
        )
        for t in tokens
    ]
    pair_results = (
        _maps.evaluate_token_pairs_los_cover(_build_rust_map_payload(map_state), pair_points)
        if len(tokens) >= 2
        else []
    )
    pairwise: list[str] = []
    for res in pair_results:
        i, j = int(res["i"]), int(res["j"])
        l1 = tokens[i].get("label", tokens[i].get("token_id"))
        l2 = tokens[j].get("label", tokens[j].get("token_id"))
        dist_m = round(float(res["distance_m"]), 1)
        if not res.get("same_floor", True):
            pairwise.append(
                f"{l1} <-> {l2}: {dist_m}m [DIFFERENT FLOOR: Floor {res['floor_i']} vs Floor {res['floor_j']}]"
            )
        else:
            los_tag = _format_pair_los_tag(
                str(res.get("cover_grade", "")),
                int(res.get("recommended_delta_ext", 0)),
            )
            pairwise.append(f"{l1} <-> {l2}: {dist_m}m{los_tag}")

    manifest = dict(map_state.get("narrative_manifest") or {})
    if not manifest:
        manifest = _extract_narrative_manifest(map_state)
    floor_count = len(map_state.get("floors") or [])
    sector_count = len(map_state.get("world_sectors") or [])
    extra_lines: list[str] = []
    if floor_count > 1 or sector_count > 1:
        extra_lines.append(
            f"Floors: active={active_floor} (total={max(1, floor_count)}) | Linked World Sectors: {max(1, sector_count)}"
        )
    if manifest.get("concise_brief"):
        extra_lines.append(f"Narrative Manifest: {manifest['concise_brief']}")
    extra_block = ("\n" + "\n".join(extra_lines)) if extra_lines else ""

    geometric_summary = (
        f"Map '{map_state.get('map_id')}' ({width}m x {height}m continuous vector, preset={preset}, url={map_state.get('image_url', map_state.get('map_image_url'))}):\n"
        f"Walls: {len(wall_edges)} edges. Tactical props: {', '.join(prop_notes)}.\n"
        f"Tokens:\n" + "\n".join(token_summaries) + "\n"
        f"Pairwise Distances & Line of Sight: {', '.join(pairwise) if pairwise else 'N/A'}"
        f"{extra_block}\n"
        f"Query context: {question}"
    )

    cfg = get_session_llm_config(session_id)
    if cfg is not None and cfg.vision_model_id and HumanMessage is not None:
        img_rel = str(map_state.get("image_url", "")).lstrip("/")
        img_path = _repo_root() / "data" / img_rel
        if img_path.exists() and img_path.suffix.lower() in {".png", ".jpg", ".jpeg", ".webp"}:
            try:
                b64_img = base64.b64encode(img_path.read_bytes()).decode("ascii")
                mime = "image/png" if img_path.suffix.lower() == ".png" else "image/jpeg"
                vlm = build_gm_chat_model(cfg, for_vision=True)
                vlm_resp = vlm.invoke(
                    [
                        HumanMessage(
                            content=[
                                {"type": "text", "text": f"{geometric_summary}\nAnswer concisely: {question}"},
                                {"type": "image_url", "image_url": {"url": f"data:{mime};base64,{b64_img}"}},
                            ]
                        )
                    ]
                )
                from satya_ml.ai_gm.graph import _extract_ai_message_text

                vlm_text = _extract_ai_message_text(vlm_resp)
                if vlm_text:
                    return f"{geometric_summary}\nVLM Spatial Observation: {vlm_text}"
            except Exception:
                pass

    return geometric_summary


def ensure_or_sync_procedural_tactical_map_stub(
    session_id: str,
    theme: str = "Action Mode Tactical Sector",
    combatants: list[dict[str, Any]] | None = None,
) -> dict[str, Any]:
    """Ensure a continuous vector tactical map is active during Action Mode (`combat_active == True`)
    and synchronize player and NPC combatant placements with `satya-signaling`.
    """
    existing = get_session_map(session_id)
    raw_combatants = list(combatants or [])
    hostile_zone, player_zone = get_pack_zone_labels()
    if existing is None:
        initial_tokens: list[dict[str, Any]] = []
        for idx, c in enumerate(raw_combatants):
            role_str = str(c.get("role_or_faction") or "").lower()
            is_hostile = bool(c.get("is_npc")) or "npc" in role_str or "hostile" in role_str or "enemy" in role_str
            default_x = 12 - (idx % 3) * 2 if is_hostile else 3 + (idx % 3) * 2
            default_y = 5 + (idx // 3) * 2
            gx = max(1, min(14, int(c.get("grid_x") if c.get("grid_x") is not None else default_x)))
            gy = max(1, min(14, int(c.get("grid_y") if c.get("grid_y") is not None else default_y)))
            px_cm = int(c.get("pos_x_cm") if c.get("pos_x_cm") is not None else gx * 100 + 50)
            py_cm = int(c.get("pos_y_cm") if c.get("pos_y_cm") is not None else gy * 100 + 50)
            zone = str(c.get("zone_label") or (hostile_zone if is_hostile else player_zone))
            initial_tokens.append(
                {
                    "token_id": str(c.get("entity_id") or f"comb-{idx}"),
                    "entity_id": str(c.get("entity_id") or f"comb-{idx}"),
                    "label": str(c.get("display_name") or f"Combatant {idx + 1}"),
                    "pos_x_cm": px_cm,
                    "pos_y_cm": py_cm,
                    "grid_x": px_cm // 100,
                    "grid_y": py_cm // 100,
                    "color_hex": "#f87171" if is_hostile else "#38bdf8",
                    "status_badges": [zone[:8]],
                }
            )
        generated = dict(
            generate_tactical_map.invoke(
                {
                    "session_id": session_id,
                    "theme": theme,
                    "width": 16,
                    "height": 16,
                    "initial_tokens": initial_tokens or None,
                }
            )
        )
        generated["procedural_generator_stub"] = True
        set_session_map(session_id, generated)
        return generated

    tokens = [normalize_token(t) for t in existing.get("tokens", [])]
    width = int(existing.get("grid_width", 16))
    height = int(existing.get("grid_height", 12))
    active_floor = int(existing.get("active_floor", 0))
    has_obstacles = bool(existing.get("wall_edges") or existing.get("props"))
    rust_map_json = _build_rust_map_payload(existing) if has_obstacles else None
    changed = not bool(existing.get("procedural_generator_stub"))
    for idx, c in enumerate(raw_combatants):
        eid = str(c.get("entity_id") or "")
        dname = str(c.get("display_name") or eid or f"Combatant {idx + 1}")
        gx = c.get("grid_x")
        gy = c.get("grid_y")
        c_px_cm = c.get("pos_x_cm")
        c_py_cm = c.get("pos_y_cm")
        c_floor = c.get("floor_index")
        matched = None
        for tok in tokens:
            if (
                tok.get("token_id") == eid
                or tok.get("entity_id") == eid
                or str(tok.get("label", "")).lower() == dname.lower()
            ):
                matched = tok
                break
        if matched is not None:
            cand_px = (
                max(55, min(width * 100 - 55, int(c_px_cm)))
                if c_px_cm is not None
                else (
                    max(1, min(width - 2, int(gx))) * 100 + 50
                    if gx is not None
                    else int(matched.get("pos_x_cm", 150))
                )
            )
            cand_py = (
                max(55, min(height * 100 - 55, int(c_py_cm)))
                if c_py_cm is not None
                else (
                    max(1, min(height - 2, int(gy))) * 100 + 50
                    if gy is not None
                    else int(matched.get("pos_y_cm", 150))
                )
            )
            cand_floor = int(c_floor) if c_floor is not None else int(matched.get("floor_index", active_floor))
            cur_px = int(matched.get("pos_x_cm", cand_px))
            cur_py = int(matched.get("pos_y_cm", cand_py))
            cur_floor = int(matched.get("floor_index", active_floor))
            skip_colliding_sync = (
                rust_map_json is not None
                and (cand_px != cur_px or cand_py != cur_py or cand_floor != cur_floor)
                and _check_rust_collision(rust_map_json, cand_px / 100.0, cand_py / 100.0, floor_index=cand_floor)
                and not _check_rust_collision(rust_map_json, cur_px / 100.0, cur_py / 100.0, floor_index=cur_floor)
            )
            if not skip_colliding_sync:
                if c_px_cm is not None and int(c_px_cm) != matched.get("pos_x_cm"):
                    px = max(55, min(width * 100 - 55, int(c_px_cm)))
                    matched["pos_x_cm"] = px
                    matched["grid_x"] = px // 100
                    matched["x"] = px // 100
                    changed = True
                elif gx is not None and int(gx) != matched.get("grid_x"):
                    ng = max(1, min(width - 2, int(gx)))
                    matched["grid_x"] = ng
                    matched["x"] = ng
                    matched["pos_x_cm"] = ng * 100 + 50
                    changed = True
                if c_py_cm is not None and int(c_py_cm) != matched.get("pos_y_cm"):
                    py = max(55, min(height * 100 - 55, int(c_py_cm)))
                    matched["pos_y_cm"] = py
                    matched["grid_y"] = py // 100
                    matched["y"] = py // 100
                    changed = True
                elif gy is not None and int(gy) != matched.get("grid_y"):
                    ng = max(1, min(height - 2, int(gy)))
                    matched["grid_y"] = ng
                    matched["y"] = ng
                    matched["pos_y_cm"] = ng * 100 + 50
                    changed = True
                if c_floor is not None and int(c_floor) != matched.get("floor_index"):
                    matched["floor_index"] = int(c_floor)
                    changed = True
        elif eid or dname:
            role_str = str(c.get("role_or_faction") or "").lower()
            is_hostile = bool(c.get("is_npc")) or "npc" in role_str or "hostile" in role_str
            nx = max(1, min(width - 2, int(gx if gx is not None else (12 if is_hostile else 3))))
            ny = max(1, min(height - 2, int(gy if gy is not None else (4 + idx % 5))))
            px = max(55, min(width * 100 - 55, int(c_px_cm))) if c_px_cm is not None else nx * 100 + 50
            py = max(55, min(height * 100 - 55, int(c_py_cm))) if c_py_cm is not None else ny * 100 + 50
            tokens.append(
                normalize_token(
                    {
                        "token_id": eid or f"tok-{idx}",
                        "entity_id": eid or f"tok-{idx}",
                        "label": dname,
                        "pos_x_cm": px,
                        "pos_y_cm": py,
                        "grid_x": px // 100,
                        "grid_y": py // 100,
                        "floor_index": int(c_floor) if c_floor is not None else active_floor,
                        "visibility": c.get("visibility", "PUBLIC"),
                        "is_hidden": bool(c.get("is_hidden", False)),
                        "color_hex": "#f87171" if is_hostile else "#38bdf8",
                    }
                )
            )
            changed = True

    if changed:
        existing = dict(existing)
        existing["tokens"] = tokens
        existing["procedural_generator_stub"] = True
        set_session_map(session_id, existing)
        _sync_map_with_signaling(session_id, existing)
    return existing


from satya_ml.ai_gm.maps_tactical import (  # noqa: E402
    compute_token_reachable_zone,
    edit_tactical_map_feature,
    evaluate_ballistic_shot_on_map,
    inspect_tactical_map_point,
    sync_map_blackout_from_polycrisis,
)

__all_tactical_tools__ = [
    "compute_token_reachable_zone",
    "edit_tactical_map_feature",
    "evaluate_ballistic_shot_on_map",
    "inspect_tactical_map_point",
    "sync_map_blackout_from_polycrisis",
]
