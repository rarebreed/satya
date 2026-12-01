"""Shared types and prompt preamble for top-down 2D battlemap prop sprites."""

from __future__ import annotations

from dataclasses import dataclass
from enum import StrEnum

from satya_py.enums import PropKind


class ChromaKeyColor(StrEnum):
    """Background chroma-key color used when fetching and alpha-matting battlemap sprites."""

    MAGENTA = "magenta"
    GREEN = "green"


class AspectRatio(StrEnum):
    """Canonical Gemini image generation aspect ratios used by battlemap prop and token sprites."""

    SQUARE = "1:1"
    LANDSCAPE_16_9 = "16:9"
    PORTRAIT_9_16 = "9:16"
    LANDSCAPE_3_2 = "3:2"
    PORTRAIT_2_3 = "2:3"

PROP_STYLE_PREAMBLE = (
    "Strictly 90-degree orthographic top-down bird's-eye view looking straight down at "
    "the roof/top surfaces, realistic hand-painted gouache and ink tabletop RPG battlemap "
    "prop illustration (Czepeku / Dungeondraft style), crisp tactile materials, subtle "
    "self-occlusion and fine surface details, uniform zenithal flat lighting, NO perspective "
    "tilt, NO isometric angle, NO side view, NO floor tiles, NO cast drop shadow on the "
    "background, NO border, NO watermark, NO text labels, single centered isolated object "
    "with a clean small margin on a COMPLETELY FLAT UNIFORM SOLID NEON MAGENTA (#FF00FF) "
    "CHROMA-KEY BACKGROUND:"
)

PROP_GREEN_CHROMA_PREAMBLE = (
    "Strictly 90-degree orthographic top-down bird's-eye view looking straight down at "
    "the back/top surfaces, realistic hand-painted gouache and ink tabletop RPG battlemap "
    "prop illustration (Czepeku / Dungeondraft style), crisp tactile materials, subtle "
    "self-occlusion and fine surface details, uniform zenithal flat lighting, NO perspective "
    "tilt, NO isometric angle, NO side view, NO floor tiles, NO cast drop shadow on the "
    "background, NO border, NO watermark, NO text labels, single centered isolated object "
    "with a clean small margin on a COMPLETELY FLAT UNIFORM SOLID NEON GREEN (#00FF00) "
    "CHROMA-KEY BACKGROUND:"
)


def prop_prompt(body: str, *, key_color: ChromaKeyColor | str = ChromaKeyColor.MAGENTA) -> str:
    """Wrap a prop body prompt with the standard 90-degree top-down chroma-key preamble."""
    preamble = (
        PROP_GREEN_CHROMA_PREAMBLE
        if key_color == ChromaKeyColor.GREEN
        else PROP_STYLE_PREAMBLE
    )
    return f"{preamble} {body}"


@dataclass(frozen=True, kw_only=True)
class BaseSpriteSpec:
    """Shared metadata and variant prompt helpers for baked top-down WebP sprites."""

    id: str
    filename: str
    label: str
    target_w_px: int
    target_h_px: int
    aspect_ratio: AspectRatio | str
    prompt: str
    variant_directives: tuple[str, str, str] = ("", "", "")
    key_color: ChromaKeyColor | str = ChromaKeyColor.MAGENTA
    pad_frac: float = 0.03

    def variant_filename(self, idx: int) -> str:
        return self.filename if idx == 0 else f"{self.id}_v{idx}.webp"

    def variant_raw_stem(self, idx: int) -> str:
        return self.id if idx == 0 else f"{self.id}_v{idx}"

    def prompt_for_variant(self, idx: int) -> str:
        if idx <= 0 or not self.variant_directives[idx].strip():
            return self.prompt
        return f"{self.prompt} Variant detail: {self.variant_directives[idx]}"


@dataclass(frozen=True, kw_only=True)
class PropSpriteSpec(BaseSpriteSpec):
    """One top-down architectural/prop sprite baked to transparent WebP (with 3 visual variants)."""

    prop_kind_code: PropKind | str
    base_w_cells: int
    base_h_cells: int
    variant_directives: tuple[str, str, str]
