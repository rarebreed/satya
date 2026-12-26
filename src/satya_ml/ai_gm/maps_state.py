"""Tactical map session caches, token normalization, SVG disk rendering & Rust payload helpers for `ai_gm`."""

from __future__ import annotations

from collections.abc import Mapping
import uuid
from typing import Any, Final

from satya_py import maps as _maps, schema as _schema
from satya_py.enums import CoverGrade, SectorPreset, SpatialSensoryChannel

from satya_ml.ai_gm.tool_spec import SessionStore
from satya_ml.campaign_config import get_active_campaign_pack
from satya_ml.llm_models import SessionLlmConfig
from satya_ml.signaling_client import repo_root as _repo_root

SectorPresetId = SectorPreset
SensoryChannel = SpatialSensoryChannel

_SESSION_MAPS: Final[SessionStore[dict[str, Any]]] = SessionStore()
_SESSION_LLM_CONFIGS: Final[SessionStore[SessionLlmConfig]] = SessionStore()
_SESSION_SPATIAL_PINS: Final[SessionStore[list[dict[str, Any]]]] = SessionStore()

_TOKEN_RADIUS_M: Final[float] = 0.30
_NON_SOLID_PROP_KINDS: Final[frozenset[str]] = frozenset(_maps.list_non_solid_prop_kinds())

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


def using_satya_py_map_backend() -> bool:
    """Return ``True``; all tactical map collision, LoS, and procedural generation runs via Rust ``satya_py.maps``."""
    return True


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


def get_session_spatial_pins(session_id: str) -> list[dict[str, Any]]:
    """Return all registered spatial sensory clue pins for `session_id`."""
    return list(_SESSION_SPATIAL_PINS.get(session_id, []))


def clear_session_spatial_pins(session_id: str | None = None) -> None:
    """Clear spatial clue pins for `session_id` (or all sessions when omitted)."""
    _SESSION_SPATIAL_PINS.reset(session_id)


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
