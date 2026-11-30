"""CLI for generating and alpha-matting top-down 2D battlemap prop sprites."""

from __future__ import annotations

import argparse
from pathlib import Path

from satya_ml.texture_gen.prop_catalog import PropBatch, PropSpriteSpec, select_prop_sprite_specs
from satya_ml.texture_gen.sprite_cli_common import (
    add_common_sprite_cli_args,
    bake_raw_sprites,
    fetch_raw_sprites,
    verify_output_sprites,
)


def fetch_raw_prop_sprites(
    specs: list[PropSpriteSpec],
    *,
    raw_dir: Path,
    model: str,
    variants: int = 3,
    workers: int = 6,
    skip_existing: bool = False,
) -> None:
    fetch_raw_sprites(
        specs,
        raw_dir=raw_dir,
        model=model,
        variants=variants,
        workers=workers,
        skip_existing=skip_existing,
        tag="prop_gen",
    )


def process_raw_prop_sprites(
    specs: list[PropSpriteSpec],
    *,
    raw_dir: Path,
    out_dir: Path,
    variants: int = 3,
    workers: int = 6,
    skip_existing: bool = False,
    contact_sheet: Path | None,
    quality: int,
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
        tag="prop_gen",
        noun="prop",
        props_per_row=2,
    )


def verify_output_prop_sprites(
    specs: list[PropSpriteSpec], *, out_dir: Path, variants: int = 3
) -> None:
    verify_output_sprites(
        specs,
        out_dir=out_dir,
        variants=variants,
        fg_coverage_range=(0.08, 0.96),
        tag="prop_gen",
        noun="prop",
        summary_noun="WebP prop",
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Generate and alpha-matte top-down 2D battlemap prop sprites."
    )
    parser.add_argument("--model", default="gemini-nano-banana-2.1")
    parser.add_argument("--pilot", action="store_true", help="Process the 12 Batch 1 clinic props.")
    add_common_sprite_cli_args(
        parser,
        batch_choices=tuple(PropBatch),
        batch_help="Select prop sprite batch.",
        only_help="Comma-separated prop sprite IDs.",
        default_variants=3,
        default_raw_dir=Path("data/prop_sprites_raw"),
        default_out_dir=Path("assets/sprites/props"),
    )
    args = parser.parse_args(argv)

    specs = select_prop_sprite_specs(pilot=args.pilot, batch=args.batch, only=args.only)
    if args.verify_only:
        verify_output_prop_sprites(specs, out_dir=args.out_dir, variants=args.variants)
        return 0
    if args.fetch_raw_only:
        fetch_raw_prop_sprites(
            specs,
            raw_dir=args.raw_dir,
            model=args.model,
            variants=args.variants,
            workers=args.workers,
            skip_existing=args.skip_existing,
        )
        return 0
    if args.process_raw_dir is not None:
        process_raw_prop_sprites(
            specs,
            raw_dir=args.process_raw_dir,
            out_dir=args.out_dir,
            variants=args.variants,
            workers=args.workers,
            skip_existing=args.skip_existing,
            contact_sheet=args.contact_sheet,
            quality=args.quality,
        )
        return 0

    fetch_raw_prop_sprites(
        specs,
        raw_dir=args.raw_dir,
        model=args.model,
        variants=args.variants,
        workers=args.workers,
        skip_existing=args.skip_existing,
    )
    process_raw_prop_sprites(
        specs,
        raw_dir=args.raw_dir,
        out_dir=args.out_dir,
        variants=args.variants,
        workers=args.workers,
        skip_existing=args.skip_existing,
        contact_sheet=args.contact_sheet,
        quality=args.quality,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
