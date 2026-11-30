"""Shared fetch, alpha-bake, verification, and argparse helpers for sprite CLIs."""

from __future__ import annotations

import argparse
from collections.abc import Callable, Sequence
from concurrent.futures import ThreadPoolExecutor, as_completed
import io
from pathlib import Path
import time

import numpy as np
from PIL import Image

from satya_ml.texture_gen.cli import GeminiImageClient, _load_rgb, _resolve_api_key
from satya_ml.texture_gen.prop_catalog_types import BaseSpriteSpec
from satya_ml.texture_gen.prop_matting import (
    matte_prop_sprite,
    render_prop_contact_sheet,
    render_prop_variants_contact_sheet,
    verify_sprite_alpha_quality,
)


def load_rgba(path: Path) -> np.ndarray:
    """Loads an RGBA PNG/WebP file as an `(H, W, 4)` `uint8` array."""
    return np.asarray(Image.open(path).convert("RGBA"), dtype=np.uint8)


def rotate_raw_cw(rgb: np.ndarray, deg_cw: int) -> np.ndarray:
    """Rotates an RGB array clockwise by `deg_cw` degrees (`0/90/180/270`)."""
    steps = (deg_cw // 90) % 4
    if steps == 0:
        return rgb
    return np.ascontiguousarray(np.rot90(rgb, k=-steps))


def _fetch_one_variant(
    client: GeminiImageClient,
    spec: BaseSpriteSpec,
    v_idx: int,
    raw_dir: Path,
    tag: str,
    ref_png_bytes: bytes | None,
) -> Path:
    stem = spec.variant_raw_stem(v_idx)
    raw_path = raw_dir / f"{stem}_raw.png"
    prompt = spec.prompt_for_variant(v_idx)
    last_exc: Exception | None = None
    for attempt in range(3):
        try:
            print(f"[{tag}] fetching {stem} ({spec.aspect_ratio}) -> {raw_path}", flush=True)
            raw_bytes = client.generate(
                prompt,
                ref_png_bytes=ref_png_bytes,
                aspect_ratio=spec.aspect_ratio,
            )
            with Image.open(io.BytesIO(raw_bytes)) as im:
                rgb = np.asarray(im.convert("RGB"), dtype=np.uint8)
            Image.fromarray(rgb).save(raw_path, format="PNG")
            return raw_path
        except Exception as exc:  # noqa: BLE001
            last_exc = exc
            if attempt < 2:
                delay = 2.0 * (attempt + 1)
                print(
                    f"[{tag}] retry {attempt + 1}/2 for {stem} after error: {str(exc)[:120]}",
                    flush=True,
                )
                time.sleep(delay)
    assert last_exc is not None
    raise last_exc


def fetch_raw_sprites(
    specs: Sequence[BaseSpriteSpec],
    *,
    raw_dir: Path,
    model: str,
    variants: int,
    workers: int,
    skip_existing: bool,
    tag: str,
    style_ref: Path | None = None,
) -> None:
    """Fetches raw chroma-key PNG renders for all `(spec, variant)` pairs."""
    api_key = _resolve_api_key()
    if not api_key:
        raise SystemExit("Missing GEMINI_API_KEY or GOOGLE_API_KEY environment variable.")
    ref_png_bytes = style_ref.read_bytes() if style_ref is not None else None
    raw_dir.mkdir(parents=True, exist_ok=True)
    tasks: list[tuple[BaseSpriteSpec, int]] = []
    for spec in specs:
        for v_idx in range(variants):
            raw_path = raw_dir / f"{spec.variant_raw_stem(v_idx)}_raw.png"
            if skip_existing and raw_path.exists():
                print(f"[{tag}] skipping cached {spec.variant_raw_stem(v_idx)}", flush=True)
                continue
            tasks.append((spec, v_idx))
    if not tasks:
        return

    client = GeminiImageClient(api_key=api_key, preferred_model=model)
    first_spec, first_v = tasks[0]
    _fetch_one_variant(client, first_spec, first_v, raw_dir, tag, ref_png_bytes)
    rest = tasks[1:]
    if not rest:
        return

    max_workers = max(1, min(workers, len(rest)))
    if max_workers == 1:
        for spec, v_idx in rest:
            _fetch_one_variant(client, spec, v_idx, raw_dir, tag, ref_png_bytes)
        return

    with ThreadPoolExecutor(max_workers=max_workers) as pool:
        futs = [
            pool.submit(_fetch_one_variant, client, spec, v_idx, raw_dir, tag, ref_png_bytes)
            for spec, v_idx in rest
        ]
        for fut in as_completed(futs):
            fut.result()


def _bake_one_variant(
    spec: BaseSpriteSpec,
    v_idx: int,
    raw_dir: Path,
    out_dir: Path,
    quality: int,
    skip_existing: bool,
    noun: str,
    rot_cw: int,
) -> tuple[str, np.ndarray, dict[str, float]]:
    stem = spec.variant_raw_stem(v_idx)
    out_path = out_dir / spec.variant_filename(v_idx)
    if skip_existing and out_path.exists() and rot_cw == 0:
        rgba = load_rgba(out_path)
        metrics = verify_sprite_alpha_quality(rgba, key_color=spec.key_color)
        return (f"cached {out_path}", rgba, metrics)

    raw_path = raw_dir / f"{stem}_raw.png"
    if not raw_path.exists():
        raise SystemExit(f"Missing raw {noun} sprite file: {raw_path}")
    raw_rgb = _load_rgb(raw_path)
    if rot_cw:
        raw_rgb = rotate_raw_cw(raw_rgb, rot_cw)
        Image.fromarray(raw_rgb).save(raw_path, format="PNG")
    rgba = matte_prop_sprite(raw_rgb, spec)
    Image.fromarray(rgba, mode="RGBA").save(out_path, format="WEBP", quality=quality, method=6)
    baked_rgba = load_rgba(out_path)
    metrics = verify_sprite_alpha_quality(baked_rgba, key_color=spec.key_color)
    return (f"baked {out_path}", rgba, metrics)


def bake_raw_sprites[S: BaseSpriteSpec](
    specs: Sequence[S],
    *,
    raw_dir: Path,
    out_dir: Path,
    variants: int,
    workers: int,
    skip_existing: bool,
    contact_sheet: Path | None,
    quality: int,
    tag: str,
    noun: str,
    rotations: dict[str, int] | None = None,
    contact_sheet_label_fn: Callable[[S], str] | None = None,
    props_per_row: int = 2,
) -> None:
    """Alpha-mattes raw sprite PNGs to WebP outputs and optionally writes a contact sheet."""
    out_dir.mkdir(parents=True, exist_ok=True)
    rot_map = rotations or {}
    results: dict[tuple[str, int], np.ndarray] = {}
    job_list = [(spec, v_idx) for spec in specs for v_idx in range(variants)]
    max_workers = max(1, min(workers, len(job_list)))

    def _log_baked(spec: S, label: str, metrics: dict[str, float]) -> None:
        print(
            f"[{tag}] {label} ({spec.target_w_px}x{spec.target_h_px}, "
            f"fg={metrics['fg_coverage']:.2f}, corner_a={metrics['corner_alpha_max']:.0f}, "
            f"spill={metrics['edge_spill_frac']:.3f})",
            flush=True,
        )

    if max_workers == 1:
        for spec, v_idx in job_list:
            rot_cw = rot_map.get(spec.variant_raw_stem(v_idx), rot_map.get(spec.id, 0))
            label, rgba, metrics = _bake_one_variant(
                spec, v_idx, raw_dir, out_dir, quality, skip_existing, noun, rot_cw
            )
            results[(spec.id, v_idx)] = rgba
            _log_baked(spec, label, metrics)
    else:
        with ThreadPoolExecutor(max_workers=max_workers) as pool:
            fut_map = {
                pool.submit(
                    _bake_one_variant,
                    spec,
                    v_idx,
                    raw_dir,
                    out_dir,
                    quality,
                    skip_existing,
                    noun,
                    rot_map.get(spec.variant_raw_stem(v_idx), rot_map.get(spec.id, 0)),
                ): (spec, v_idx)
                for spec, v_idx in job_list
            }
            for fut in as_completed(fut_map):
                spec, v_idx = fut_map[fut]
                label, rgba, metrics = fut.result()
                results[(spec.id, v_idx)] = rgba
                _log_baked(spec, label, metrics)

    if contact_sheet is not None:
        variant_rows = [
            (spec, [results[(spec.id, v_idx)] for v_idx in range(variants)])
            for spec in specs
        ]
        contact_sheet.parent.mkdir(parents=True, exist_ok=True)
        if variants == 1:
            sheet_rgb = render_prop_contact_sheet(
                [(spec, vars_list[0]) for spec, vars_list in variant_rows],
                cols=4,
                label_fn=contact_sheet_label_fn,
            )
        else:
            sheet_rgb = render_prop_variants_contact_sheet(
                variant_rows, props_per_row=props_per_row
            )
        Image.fromarray(sheet_rgb).save(contact_sheet, format="PNG")
        print(f"[{tag}] wrote contact sheet -> {contact_sheet}", flush=True)


def verify_output_sprites(
    specs: Sequence[BaseSpriteSpec],
    *,
    out_dir: Path,
    variants: int,
    fg_coverage_range: tuple[float, float],
    tag: str,
    noun: str,
    summary_noun: str | None = None,
) -> None:
    """Verifies dimensions, corner transparency, foreground coverage, and chroma spill on baked WebPs."""
    missing: list[str] = []
    checked = 0
    fg_min, fg_max = fg_coverage_range
    for spec in specs:
        for v_idx in range(variants):
            p = out_dir / spec.variant_filename(v_idx)
            if not p.exists():
                missing.append(str(p))
                continue
            rgba = load_rgba(p)
            expected = (spec.target_h_px, spec.target_w_px, 4)
            if rgba.shape != expected:
                raise SystemExit(f"Unexpected shape for {p}: {rgba.shape} != {expected}")
            metrics = verify_sprite_alpha_quality(rgba, key_color=spec.key_color)
            if metrics["corner_alpha_max"] >= 16.0:
                raise SystemExit(f"Opaque corner detected in {p}: {metrics}")
            if not (fg_min <= metrics["fg_coverage"] <= fg_max):
                raise SystemExit(f"Unexpected foreground coverage in {p}: {metrics}")
            if metrics["edge_spill_frac"] > 0.08:
                raise SystemExit(f"Residual chroma spill too high in {p}: {metrics}")
            checked += 1
    if missing:
        raise SystemExit(f"Missing output {noun} sprites: {', '.join(missing)}")
    label = summary_noun or noun
    print(f"[{tag}] verified {checked} alpha-matted {label} sprites in {out_dir}")


def add_common_sprite_cli_args(
    parser: argparse.ArgumentParser,
    *,
    batch_choices: tuple[str, ...],
    batch_help: str,
    only_help: str,
    default_variants: int,
    default_raw_dir: Path,
    default_out_dir: Path,
) -> None:
    """Registers the shared CLI flags for prop and token sprite pipelines."""
    parser.add_argument("--batch", choices=batch_choices, default=None, help=batch_help)
    parser.add_argument("--only", default=None, help=only_help)
    parser.add_argument("--variants", type=int, default=default_variants, choices=(1, 2, 3))
    parser.add_argument("--workers", type=int, default=6)
    parser.add_argument("--quality", type=int, default=92)
    parser.add_argument("--raw-dir", type=Path, default=default_raw_dir)
    parser.add_argument("--process-raw-dir", type=Path, default=None)
    parser.add_argument("--out-dir", type=Path, default=default_out_dir)
    parser.add_argument("--contact-sheet", type=Path, default=None)
    parser.add_argument("--fetch-raw-only", action="store_true")
    parser.add_argument("--skip-existing", action="store_true")
    parser.add_argument("--verify-only", action="store_true")
