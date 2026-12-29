"""Unit tests for WebP optimization, manifest generation, verification, and GCS sync CLI."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path

import httpx
from PIL import Image
import pytest

from satya_ml.docs_assets import (
    build_manifest,
    build_push_command,
    load_manifest,
    optimize_docs_assets,
    pull_docs_assets,
    verify_docs_assets,
    write_manifest,
)


def _create_sample_image(path: Path, fmt: str, size: tuple[int, int], color: tuple[int, int, int]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    img = Image.new("RGB", size, color=color)
    img.save(path, format=fmt)


def test_optimize_updates_markdown_preserves_manuals_and_writes_manifest(tmp_path: Path) -> None:
    assets = tmp_path / "docs" / "assets"
    _create_sample_image(assets / "01_scene.jpg", "JPEG", (120, 80), (40, 90, 140))
    _create_sample_image(assets / "playthroughs" / "battle01.png", "PNG", (96, 64), (120, 60, 30))
    _create_sample_image(assets / "manuals" / "ui01.png", "PNG", (64, 48), (20, 20, 20))

    md_campaign = tmp_path / "docs" / "campaign" / "01-opening" / "intro.md"
    md_campaign.parent.mkdir(parents=True, exist_ok=True)
    md_campaign.write_text(
        "![Scene](../../assets/01_scene.jpg#half)\n"
        "![Playthrough](../assets/playthroughs/battle01.png)\n",
        encoding="utf-8",
    )
    md_manual = tmp_path / "docs" / "manuals" / "guide.md"
    md_manual.parent.mkdir(parents=True, exist_ok=True)
    md_manual.write_text("![UI](../assets/manuals/ui01.png)\n", encoding="utf-8")

    summary = optimize_docs_assets(
        tmp_path,
        update_markdown=True,
        delete_originals=True,
    )

    assert summary["converted_count"] == 2
    assert summary["files_updated"] == 1
    assert summary["links_rewritten"] == 2
    assert (assets / "01_scene.webp").is_file()
    assert not (assets / "01_scene.jpg").exists()
    assert (assets / "playthroughs" / "battle01.webp").is_file()
    assert not (assets / "playthroughs" / "battle01.png").exists()
    assert (assets / "manuals" / "ui01.png").is_file()

    updated_md = md_campaign.read_text(encoding="utf-8")
    assert "![Scene](../../assets/01_scene.webp#half)" in updated_md
    assert "![Playthrough](../assets/playthroughs/battle01.webp)" in updated_md
    assert "![UI](../assets/manuals/ui01.png)" in md_manual.read_text(encoding="utf-8")

    manifest = load_manifest(tmp_path)
    assert set(manifest["files"].keys()) == {
        "01_scene.webp",
        "manuals/ui01.png",
        "playthroughs/battle01.webp",
    }
    assert manifest["files"]["01_scene.webp"]["width"] == 120
    assert manifest["files"]["01_scene.webp"]["height"] == 80
    assert manifest["files"]["01_scene.webp"]["content_type"] == "image/webp"

    assert verify_docs_assets(tmp_path, check_local=True) == []


def test_verify_detects_missing_ref_and_hash_mismatch(tmp_path: Path) -> None:
    assets = tmp_path / "docs" / "assets"
    _create_sample_image(assets / "02_ok.webp", "WEBP", (32, 32), (10, 20, 30))
    manifest = build_manifest(assets)
    write_manifest(assets, manifest)

    md_rules = tmp_path / "docs" / "ttrpg" / "01-foundation" / "chap.md"
    md_rules.parent.mkdir(parents=True, exist_ok=True)
    md_rules.write_text(
        "![OK](../../assets/02_ok.webp)\n![Missing](../../assets/99_missing.webp#full)\n",
        encoding="utf-8",
    )

    errs = verify_docs_assets(tmp_path, check_local=False)
    assert len(errs) == 1
    assert "99_missing.webp" in errs[0]

    # Fix markdown, then tamper with local file to verify check_local SHA-256 check
    md_rules.write_text("![OK](../../assets/02_ok.webp)\n", encoding="utf-8")
    (assets / "02_ok.webp").write_bytes(b"corrupted")
    local_errs = verify_docs_assets(tmp_path, check_local=True)
    assert len(local_errs) == 1
    assert "SHA-256 mismatch" in local_errs[0]


def test_pull_downloads_verifies_sha256_and_skips_matching(tmp_path: Path) -> None:
    payload_a = b"webp-binary-a"
    payload_b = b"webp-binary-b"
    assets = tmp_path / "docs" / "assets"
    assets.mkdir(parents=True, exist_ok=True)
    (assets / "existing.webp").write_bytes(payload_a)

    manifest = {
        "schema_version": 1,
        "default_base_url": "https://storage.googleapis.com/test-media/docs-assets",
        "files": {
            "existing.webp": {
                "sha256": hashlib.sha256(payload_a).hexdigest(),
                "bytes": len(payload_a),
                "width": 1,
                "height": 1,
                "content_type": "image/webp",
            },
            "missing.webp": {
                "sha256": hashlib.sha256(payload_b).hexdigest(),
                "bytes": len(payload_b),
                "width": 1,
                "height": 1,
                "content_type": "image/webp",
            },
        },
    }
    write_manifest(assets, manifest)

    requested_paths: list[str] = []

    def _handler(request: httpx.Request) -> httpx.Response:
        requested_paths.append(request.url.path)
        if request.url.path.endswith("/missing.webp"):
            return httpx.Response(200, content=payload_b)
        return httpx.Response(404)

    with httpx.Client(transport=httpx.MockTransport(_handler)) as mock_client:
        stats = pull_docs_assets(tmp_path, client=mock_client)

    assert stats["downloaded"] == 1
    assert stats["skipped"] == 1
    assert stats["total_bytes"] == len(payload_b)
    assert (assets / "missing.webp").read_bytes() == payload_b
    assert requested_paths == ["/test-media/docs-assets/missing.webp"]

    # Verify SHA-256 mismatch aborts cleanly without writing target
    (assets / "missing.webp").unlink()

    def _bad_handler(_request: httpx.Request) -> httpx.Response:
        return httpx.Response(200, content=b"tampered-bytes")

    with httpx.Client(transport=httpx.MockTransport(_bad_handler)) as bad_client:
        with pytest.raises(ValueError, match="SHA-256 verification failed"):
            pull_docs_assets(tmp_path, client=bad_client)
    assert not (assets / "missing.webp").exists()


def test_build_push_command_flags(tmp_path: Path) -> None:
    cmd = build_push_command(tmp_path / "docs" / "assets", "my-media-bucket")
    assert cmd[:4] == ["gcloud", "storage", "rsync", "--recursive"]
    assert cmd[5] == "gs://my-media-bucket/docs-assets"
    assert "--cache-control=public, max-age=86400" in cmd
    assert "--delete-unmatched-destination-objects" not in cmd

    cmd_del = build_push_command(
        tmp_path / "docs" / "assets",
        "my-media-bucket",
        "custom-prefix",
        delete_remote=True,
    )
    assert cmd_del[5] == "gs://my-media-bucket/custom-prefix"
    assert "--delete-unmatched-destination-objects" in cmd_del
