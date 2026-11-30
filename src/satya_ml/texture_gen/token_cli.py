"""CLI for generating and alpha-matting top-down 2D Style C battlemap token sprites."""

from __future__ import annotations

import argparse
from pathlib import Path

from satya_ml.texture_gen.sprite_cli_common import (
    add_common_sprite_cli_args,
    bake_raw_sprites,
    fetch_raw_sprites,
    rotate_raw_cw as _rotate_raw_cw,
    verify_output_sprites,
)
from satya_ml.texture_gen.token_catalog import (
    TokenBatch,
    TokenSpriteSpec,
    select_token_sprite_specs,
)


def _parse_rotations(raw_items: list[str]) -> dict[str, int]:
    rotations: dict[str, int] = {}
    for item in raw_items:
        if ":" not in item:
            raise SystemExit(f"Invalid --rotate-raw value {item!r}; expected ID:DEG (90/180/270).")
        sprite_id, deg_s = item.split(":", 1)
        deg = int(deg_s.strip()) % 360
        if deg not in (0, 90, 180, 270):
            raise SystemExit(f"Unsupported rotation {deg} for {sprite_id!r}; use 90, 180, or 270.")
        rotations[sprite_id.strip()] = deg
    return rotations


def fetch_raw_token_sprites(
    specs: list[TokenSpriteSpec],
    *,
    raw_dir: Path,
    model: str,
    variants: int = 1,
    workers: int = 6,
    skip_existing: bool = False,
    style_ref: Path | None = None,
) -> None:
    fetch_raw_sprites(
        specs,
        raw_dir=raw_dir,
        model=model,
        variants=variants,
        workers=workers,
        skip_existing=skip_existing,
        tag="token_gen",
        style_ref=style_ref,
    )


def process_raw_token_sprites(
    specs: list[TokenSpriteSpec],
    *,
    raw_dir: Path,
    out_dir: Path,
    variants: int = 1,
    workers: int = 6,
    skip_existing: bool = False,
    contact_sheet: Path | None,
    quality: int,
    rotations: dict[str, int] | None = None,
) -> None:
    bake_raw_sprites(
        specs,
        raw_dir=raw_dir,
        out_dir=out_dir,
        variants=variants,
        workers=workers,
        skip_existing=skip_existing,
        contact_sheet=contact_sheet,
        quality=quality,
        tag="token_gen",
        noun="token",
        rotations=rotations,
        contact_sheet_label_fn=lambda s: f"{s.preset} [{s.stance}]",
        props_per_row=1,
    )


def verify_output_token_sprites(
    specs: list[TokenSpriteSpec], *, out_dir: Path, variants: int = 1
) -> None:
    verify_output_sprites(
        specs,
        out_dir=out_dir,
        variants=variants,
        fg_coverage_range=(0.06, 0.94),
        tag="token_gen",
        noun="token",
        summary_noun="Style C WebP token",
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Generate and alpha-matte top-down 2D Style C battlemap token sprites."
    )
    parser.add_argument("--model", default="gemini-nano-banana-2.1")
    add_common_sprite_cli_args(
        parser,
        batch_choices=tuple(TokenBatch),
        batch_help="Select token sprite batch.",
        only_help="Comma-separated token sprite IDs.",
        default_variants=1,
        default_raw_dir=Path("data/token_sprites_raw"),
        default_out_dir=Path("assets/sprites/tokens"),
    )
    parser.add_argument("--style-ref", type=Path, default=None)
    parser.add_argument(
        "--rotate-raw",
        action="append",
        default=[],
        help="Rotate raw PNG clockwise before matting: ID:DEG (e.g. soldier_rifle_prone:90).",
    )
    args = parser.parse_args(argv)

    specs = select_token_sprite_specs(batch=args.batch, only=args.only)
    if args.verify_only:
        verify_output_token_sprites(specs, out_dir=args.out_dir, variants=args.variants)
        return 0
    if args.fetch_raw_only:
        fetch_raw_token_sprites(
            specs,
            raw_dir=args.raw_dir,
            model=args.model,
            variants=args.variants,
            workers=args.workers,
            skip_existing=args.skip_existing,
            style_ref=args.style_ref,
        )
        return 0
    rotations = _parse_rotations(args.rotate_raw)
    if args.process_raw_dir is not None:
        process_raw_token_sprites(
            specs,
            raw_dir=args.process_raw_dir,
            out_dir=args.out_dir,
            variants=args.variants,
            workers=args.workers,
            skip_existing=args.skip_existing,
            contact_sheet=args.contact_sheet,
            quality=args.quality,
            rotations=rotations,
        )
        return 0

    fetch_raw_token_sprites(
        specs,
        raw_dir=args.raw_dir,
        model=args.model,
        variants=args.variants,
        workers=args.workers,
        skip_existing=args.skip_existing,
        style_ref=args.style_ref,
    )
    process_raw_token_sprites(
        specs,
        raw_dir=args.raw_dir,
        out_dir=args.out_dir,
        variants=args.variants,
        workers=args.workers,
        skip_existing=args.skip_existing,
        contact_sheet=args.contact_sheet,
        quality=args.quality,
        rotations=rotations,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
