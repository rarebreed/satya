"""WebP optimization, manifest verification, and public GCS sync CLI for `docs/assets/`.

Keeps binary campaign and documentation artwork out of Git while providing:
1. ``optimize``: Transcodes ``.jpg``/``.jpeg`` and ``playthroughs/*.png`` to ``.webp``
   (preserving ``manuals/*.png``), updates Markdown links with layout fragments intact,
   and writes a deterministic ``docs/assets/manifest.json``.
2. ``manifest``: Refreshes ``docs/assets/manifest.json`` without re-encoding files.
3. ``verify``: Validates every Markdown ``assets/`` image reference against ``manifest.json``
   (and optionally local SHA-256 digests via ``--check-local``).
4. ``pull``: Downloads missing or changed files over HTTPS from a public GCS/CDN URL
   with SHA-256 verification and atomic replacement.
5. ``push``: Syncs ``docs/assets/`` to ``gs://<bucket>/<prefix>`` via ``gcloud storage rsync``.
"""

from __future__ import annotations

import argparse
from collections.abc import Sequence
from concurrent.futures import ThreadPoolExecutor, as_completed
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tomllib
from typing import Any, Final

import httpx
from PIL import Image, ImageOps

from satya_ml.signaling_client import repo_root as _default_repo_root

DOCS_ASSETS_REL: Final[Path] = Path("docs/assets")
MANIFEST_NAME: Final[str] = "manifest.json"
DEFAULT_JPG_WEBP_QUALITY: Final[int] = 82
DEFAULT_PNG_WEBP_QUALITY: Final[int] = 88
WEBP_METHOD: Final[int] = 6
MARKDOWN_SCAN_DIRS: Final[tuple[str, ...]] = (
    "docs/ttrpg",
    "docs/campaign",
    "docs/ttrpg-examples",
    "docs/manuals",
)
CONTENT_TYPES: Final[dict[str, str]] = {
    ".webp": "image/webp",
    ".jpg": "image/jpeg",
    ".jpeg": "image/jpeg",
    ".png": "image/png",
    ".gif": "image/gif",
    ".avif": "image/avif",
}

_MD_IMAGE_RE: Final[re.Pattern[str]] = re.compile(
    r"!\[[^\]]*\]\(\s*([^)\s]+)(?:\s+\"[^\"]*\")?\s*\)"
)
_HTML_IMG_SRC_RE: Final[re.Pattern[str]] = re.compile(
    r"""<img\b[^>]*\bsrc\s*=\s*["']([^"']+)["']""",
    re.IGNORECASE,
)
_ASSET_PREFIXES: Final[tuple[str, ...]] = (
    "../../assets/",
    "../assets/",
    "/docs-assets/",
)


def docs_assets_dir(repo_root: Path) -> Path:
    """Return the canonical ``docs/assets`` directory under ``repo_root``."""
    return repo_root / DOCS_ASSETS_REL


def manifest_path(repo_root: Path) -> Path:
    """Return the canonical ``docs/assets/manifest.json`` path under ``repo_root``."""
    return docs_assets_dir(repo_root) / MANIFEST_NAME


def should_convert_to_webp(rel_posix: str) -> bool:
    """Return ``True`` for JPEGs and ``playthroughs/*.png`` battlemap screenshots."""
    norm = rel_posix.replace("\\", "/").lstrip("/")
    lower = norm.lower()
    if lower.endswith((".jpg", ".jpeg")):
        return True
    if lower.startswith("playthroughs/") and lower.endswith(".png"):
        return True
    return False


def _sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _image_dimensions(path: Path) -> tuple[int, int]:
    with Image.open(path) as img:
        return img.width, img.height


def convert_image_to_webp(src: Path, dst: Path, *, quality: int) -> tuple[int, int]:
    """Transcode ``src`` to WebP at ``dst`` and verify the resulting image decodes cleanly."""
    src_bytes = src.stat().st_size
    dst.parent.mkdir(parents=True, exist_ok=True)
    tmp_dst = dst.with_name(f".{dst.name}.tmp")
    try:
        with Image.open(src) as opened:
            img = ImageOps.exif_transpose(opened)
            has_alpha = img.mode in ("RGBA", "LA") or (
                img.mode == "P" and "transparency" in img.info
            )
            target_mode = "RGBA" if has_alpha else "RGB"
            if img.mode != target_mode:
                img = img.convert(target_mode)
            img.save(tmp_dst, format="WEBP", quality=quality, method=WEBP_METHOD)
        with Image.open(tmp_dst) as check_img:
            check_img.verify()
        os.replace(tmp_dst, dst)
    except Exception:
        if tmp_dst.exists():
            tmp_dst.unlink(missing_ok=True)
        raise
    dst_bytes = dst.stat().st_size
    return src_bytes, dst_bytes


def _strip_asset_prefix(raw_url: str) -> str | None:
    cleaned = raw_url.strip().split("#", 1)[0].strip()
    for prefix in _ASSET_PREFIXES:
        if cleaned.startswith(prefix):
            rel = cleaned[len(prefix) :].lstrip("/")
            if rel:
                return rel
    return None


def _atomic_write_text(path: Path, text: str) -> None:
    """Write UTF-8 LF text atomically via temp file + ``os.replace`` (avoids Windows O_TRUNC Errno 22)."""
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp_path = path.with_name(f".{path.name}.tmp")
    try:
        with tmp_path.open("w", encoding="utf-8", newline="\n") as fh:
            fh.write(text)
        os.replace(tmp_path, path)
    except Exception:
        if tmp_path.exists():
            tmp_path.unlink(missing_ok=True)
        raise


def rewrite_markdown_asset_extensions(
    repo_root: Path,
    converted_rel_map: dict[str, str],
    *,
    dry_run: bool = False,
) -> dict[str, int]:
    """Rewrite converted image extensions across canonical Markdown documentation directories."""
    if not converted_rel_map:
        return {"files_updated": 0, "links_rewritten": 0}

    files_updated = 0
    links_rewritten = 0
    for rel_dir in MARKDOWN_SCAN_DIRS:
        base_dir = repo_root / rel_dir
        if not base_dir.is_dir():
            continue
        for md_path in sorted(base_dir.rglob("*.md")):
            original = md_path.read_text(encoding="utf-8")
            updated = original
            file_replacements = 0
            for old_rel, new_rel in converted_rel_map.items():
                if old_rel == new_rel:
                    continue
                for prefix in _ASSET_PREFIXES:
                    old_token = f"{prefix}{old_rel}"
                    new_token = f"{prefix}{new_rel}"
                    # Match exact token followed by #fragment, ), whitespace, quote, or EOL
                    pattern = re.compile(re.escape(old_token) + r"(?=[#)\s\"']|$)")
                    updated, count = pattern.subn(new_token, updated)
                    file_replacements += count
            if file_replacements > 0 and updated != original:
                files_updated += 1
                links_rewritten += file_replacements
                if not dry_run:
                    _atomic_write_text(md_path, updated)
    return {"files_updated": files_updated, "links_rewritten": links_rewritten}


def load_manifest(repo_root: Path) -> dict[str, Any]:
    """Load ``docs/assets/manifest.json`` if present, else return an empty manifest structure."""
    path = manifest_path(repo_root)
    if not path.is_file():
        return {"schema_version": 1, "default_base_url": "", "files": {}}
    data = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(data, dict):
        raise ValueError(f"Invalid manifest format in {path}")
    return data


def build_manifest(assets_dir: Path, *, existing_default_base_url: str = "") -> dict[str, Any]:
    """Scan ``assets_dir`` and construct a sorted deterministic ``manifest.json`` dictionary."""
    files: dict[str, dict[str, Any]] = {}
    if assets_dir.is_dir():
        candidates = sorted(
            (
                p
                for p in assets_dir.rglob("*")
                if p.is_file() and p.suffix.lower() in CONTENT_TYPES
            ),
            key=lambda p: p.relative_to(assets_dir).as_posix(),
        )
        for file_path in candidates:
            rel_posix = file_path.relative_to(assets_dir).as_posix()
            width, height = _image_dimensions(file_path)
            files[rel_posix] = {
                "sha256": _sha256_file(file_path),
                "bytes": file_path.stat().st_size,
                "width": width,
                "height": height,
                "content_type": CONTENT_TYPES[file_path.suffix.lower()],
            }
    return {
        "schema_version": 1,
        "default_base_url": existing_default_base_url.strip().rstrip("/"),
        "files": files,
    }


def write_manifest(assets_dir: Path, manifest: dict[str, Any]) -> Path:
    """Write ``manifest.json`` inside ``assets_dir`` with LF newlines and sorted keys."""
    out_path = assets_dir / MANIFEST_NAME
    payload = json.dumps(manifest, indent=2, sort_keys=True) + "\n"
    _atomic_write_text(out_path, payload)
    return out_path


def optimize_docs_assets(
    repo_root: Path | None = None,
    *,
    jpg_quality: int = DEFAULT_JPG_WEBP_QUALITY,
    png_quality: int = DEFAULT_PNG_WEBP_QUALITY,
    update_markdown: bool = True,
    delete_originals: bool = False,
    dry_run: bool = False,
) -> dict[str, Any]:
    """Transcode eligible ``docs/assets/`` images to WebP, update Markdown links, and refresh manifest."""
    root = repo_root or _default_repo_root()
    assets_dir = docs_assets_dir(root)
    if not assets_dir.is_dir():
        raise FileNotFoundError(f"docs/assets directory not found: {assets_dir}")

    existing_manifest = load_manifest(root)
    default_base_url = str(existing_manifest.get("default_base_url", ""))

    converted_map: dict[str, str] = {}
    converted_count = 0
    total_src_bytes = 0
    total_dst_bytes = 0
    verified_pairs: list[tuple[Path, Path]] = []

    all_files = sorted(
        (p for p in assets_dir.rglob("*") if p.is_file() and p.suffix.lower() in CONTENT_TYPES),
        key=lambda p: p.relative_to(assets_dir).as_posix(),
    )

    for src_path in all_files:
        rel_posix = src_path.relative_to(assets_dir).as_posix()
        if src_path.suffix.lower() == ".webp":
            stem_rel = rel_posix[:-5]
            converted_map[f"{stem_rel}.jpg"] = rel_posix
            converted_map[f"{stem_rel}.jpeg"] = rel_posix
            if rel_posix.lower().startswith("playthroughs/"):
                converted_map[f"{stem_rel}.png"] = rel_posix
            continue
        if not should_convert_to_webp(rel_posix):
            continue
        dst_path = src_path.with_suffix(".webp")
        dst_rel = dst_path.relative_to(assets_dir).as_posix()
        converted_map[rel_posix] = dst_rel
        quality = png_quality if src_path.suffix.lower() == ".png" else jpg_quality

        if dry_run:
            src_sz = src_path.stat().st_size
            total_src_bytes += src_sz
            total_dst_bytes += src_sz
            converted_count += 1
            continue

        src_sz, dst_sz = convert_image_to_webp(src_path, dst_path, quality=quality)
        total_src_bytes += src_sz
        total_dst_bytes += dst_sz
        converted_count += 1
        verified_pairs.append((src_path, dst_path))

    if delete_originals and not dry_run:
        for src_path, dst_path in verified_pairs:
            if src_path != dst_path and dst_path.is_file() and src_path.is_file():
                src_path.unlink()

    md_stats = {"files_updated": 0, "links_rewritten": 0}
    if update_markdown:
        md_stats = rewrite_markdown_asset_extensions(root, converted_map, dry_run=dry_run)

    manifest_file_count = len(existing_manifest.get("files", {}))
    if not dry_run:
        manifest = build_manifest(assets_dir, existing_default_base_url=default_base_url)
        write_manifest(assets_dir, manifest)
        manifest_file_count = len(manifest["files"])

    return {
        "converted_count": converted_count,
        "total_src_bytes": total_src_bytes,
        "total_dst_bytes": total_dst_bytes,
        "files_updated": md_stats["files_updated"],
        "links_rewritten": md_stats["links_rewritten"],
        "manifest_entries": manifest_file_count,
        "dry_run": dry_run,
    }


def extract_markdown_asset_refs(repo_root: Path) -> list[tuple[str, str]]:
    """Return all ``(markdown_rel_path, asset_rel_path)`` references across ``docs/``."""
    refs: list[tuple[str, str]] = []
    for rel_dir in MARKDOWN_SCAN_DIRS:
        base_dir = repo_root / rel_dir
        if not base_dir.is_dir():
            continue
        for md_path in sorted(base_dir.rglob("*.md")):
            md_rel = md_path.relative_to(repo_root).as_posix()
            text = md_path.read_text(encoding="utf-8")
            for match in _MD_IMAGE_RE.finditer(text):
                asset_rel = _strip_asset_prefix(match.group(1))
                if asset_rel is not None:
                    refs.append((md_rel, asset_rel))
            for match in _HTML_IMG_SRC_RE.finditer(text):
                asset_rel = _strip_asset_prefix(match.group(1))
                if asset_rel is not None:
                    refs.append((md_rel, asset_rel))
    return refs


def verify_docs_assets(repo_root: Path | None = None, *, check_local: bool = False) -> list[str]:
    """Validate that all Markdown ``docs/assets/`` links exist in ``manifest.json`` (and optionally locally)."""
    root = repo_root or _default_repo_root()
    m_path = manifest_path(root)
    if not m_path.is_file():
        return [f"Missing manifest file: {m_path}"]

    manifest = load_manifest(root)
    files = manifest.get("files")
    if not isinstance(files, dict):
        return [f"Invalid 'files' mapping in {m_path}"]

    errors: list[str] = []
    for md_rel, asset_rel in extract_markdown_asset_refs(root):
        if asset_rel not in files:
            errors.append(f"{md_rel}: referenced asset '{asset_rel}' is missing from {MANIFEST_NAME}")

    if check_local:
        assets_dir = docs_assets_dir(root)
        for rel_posix, meta in sorted(files.items()):
            local_file = assets_dir / rel_posix
            if not local_file.is_file():
                errors.append(f"Local asset missing on disk: {local_file}")
                continue
            expected_sha = str(meta.get("sha256", ""))
            actual_sha = _sha256_file(local_file)
            if expected_sha and actual_sha != expected_sha:
                errors.append(
                    f"SHA-256 mismatch for {rel_posix}: expected {expected_sha}, got {actual_sha}"
                )
    return errors


def _read_gcp_media_config(repo_root: Path) -> tuple[str, str]:
    gcp_toml = repo_root / "deploy" / "gcp" / "storage.gcp.toml"
    if not gcp_toml.is_file():
        return "", "docs-assets"
    data = tomllib.loads(gcp_toml.read_text(encoding="utf-8"))
    media = data.get("media", {})
    if not isinstance(media, dict):
        return "", "docs-assets"
    bucket = str(media.get("gcs_bucket", "")).strip()
    prefix = str(media.get("gcs_prefix", "docs-assets")).strip().strip("/") or "docs-assets"
    return bucket, prefix


def resolve_remote_base_url(
    repo_root: Path,
    base_url: str | None = None,
    bucket: str | None = None,
    prefix: str = "docs-assets",
) -> str:
    """Resolve the public HTTPS base URL for downloading ``docs/assets/`` files."""
    clean_prefix = prefix.strip().strip("/")
    candidates = [
        (base_url or "").strip().rstrip("/"),
        os.environ.get("SATYA_DOCS_ASSETS_BASE_URL", "").strip().rstrip("/"),
    ]
    for url in candidates:
        if url:
            return url

    resolved_bucket = (bucket or "").strip() or os.environ.get("SATYA_MEDIA_BUCKET", "").strip()
    if resolved_bucket:
        suffix = f"/{clean_prefix}" if clean_prefix else ""
        return f"https://storage.googleapis.com/{resolved_bucket}{suffix}"

    manifest_default = str(load_manifest(repo_root).get("default_base_url", "")).strip().rstrip("/")
    if manifest_default:
        return manifest_default

    raise ValueError(
        "No remote media base URL configured. Pass --base-url or --bucket, or set "
        "SATYA_DOCS_ASSETS_BASE_URL / SATYA_MEDIA_BUCKET."
    )


def _download_one_asset(
    client: httpx.Client,
    base_url: str,
    assets_dir: Path,
    rel_posix: str,
    expected_sha: str,
) -> tuple[str, int]:
    dest = assets_dir / rel_posix
    if dest.is_file() and expected_sha and _sha256_file(dest) == expected_sha:
        return "skipped", 0

    url = f"{base_url}/{rel_posix}"
    resp = client.get(url, follow_redirects=True)
    resp.raise_for_status()
    payload = resp.content
    actual_sha = hashlib.sha256(payload).hexdigest()
    if expected_sha and actual_sha != expected_sha:
        raise ValueError(
            f"SHA-256 verification failed for {rel_posix} from {url}: "
            f"expected {expected_sha}, got {actual_sha}"
        )

    dest.parent.mkdir(parents=True, exist_ok=True)
    tmp_dest = dest.with_name(f".{dest.name}.part")
    try:
        tmp_dest.write_bytes(payload)
        os.replace(tmp_dest, dest)
    except Exception:
        if tmp_dest.exists():
            tmp_dest.unlink(missing_ok=True)
        raise
    return "downloaded", len(payload)


def pull_docs_assets(
    repo_root: Path | None = None,
    *,
    base_url: str | None = None,
    bucket: str | None = None,
    prefix: str = "docs-assets",
    max_workers: int = 8,
    client: httpx.Client | None = None,
) -> dict[str, int]:
    """Download missing or SHA-256-mismatched ``docs/assets/`` files over HTTPS."""
    root = repo_root or _default_repo_root()
    resolved_url = resolve_remote_base_url(root, base_url=base_url, bucket=bucket, prefix=prefix)
    manifest = load_manifest(root)
    files = manifest.get("files")
    if not isinstance(files, dict) or not files:
        raise FileNotFoundError(f"No entries found in {manifest_path(root)}")

    assets_dir = docs_assets_dir(root)
    downloaded = 0
    skipped = 0
    total_bytes = 0

    owns_client = client is None
    active_client = client if client is not None else httpx.Client(timeout=30.0)
    try:
        with ThreadPoolExecutor(max_workers=max_workers) as pool:
            futures = [
                pool.submit(
                    _download_one_asset,
                    active_client,
                    resolved_url,
                    assets_dir,
                    rel_posix,
                    str(meta.get("sha256", "")),
                )
                for rel_posix, meta in sorted(files.items())
            ]
            for fut in as_completed(futures):
                status, nbytes = fut.result()
                if status == "downloaded":
                    downloaded += 1
                    total_bytes += nbytes
                else:
                    skipped += 1
    finally:
        if owns_client:
            active_client.close()

    return {"downloaded": downloaded, "skipped": skipped, "total_bytes": total_bytes}


def build_push_command(
    assets_dir: Path,
    bucket: str,
    prefix: str = "docs-assets",
    *,
    delete_remote: bool = False,
) -> list[str]:
    """Build the ``gcloud storage rsync`` command syncing ``assets_dir`` to GCS."""
    clean_bucket = bucket.strip()
    if not clean_bucket:
        raise ValueError("GCS bucket name cannot be empty")
    clean_prefix = prefix.strip().strip("/")
    dest_uri = f"gs://{clean_bucket}/{clean_prefix}" if clean_prefix else f"gs://{clean_bucket}"
    cmd = [
        "gcloud",
        "storage",
        "rsync",
        "--recursive",
        str(assets_dir),
        dest_uri,
        "--cache-control=public, max-age=86400",
    ]
    if delete_remote:
        cmd.append("--delete-unmatched-destination-objects")
    return cmd


def push_docs_assets(
    repo_root: Path | None = None,
    *,
    bucket: str | None = None,
    prefix: str | None = None,
    delete_remote: bool = False,
    dry_run: bool = False,
) -> list[str]:
    """Refresh ``manifest.json`` and sync ``docs/assets/`` to GCS via ``gcloud storage rsync``."""
    root = repo_root or _default_repo_root()
    assets_dir = docs_assets_dir(root)
    existing_manifest = load_manifest(root)
    manifest = build_manifest(
        assets_dir,
        existing_default_base_url=str(existing_manifest.get("default_base_url", "")),
    )
    if not dry_run:
        write_manifest(assets_dir, manifest)

    toml_bucket, toml_prefix = _read_gcp_media_config(root)
    resolved_bucket = (
        (bucket or "").strip()
        or os.environ.get("SATYA_MEDIA_BUCKET", "").strip()
        or toml_bucket
    )
    resolved_prefix = (prefix if prefix is not None else toml_prefix).strip().strip("/")
    if not resolved_bucket:
        raise ValueError(
            "No GCS bucket configured. Pass --bucket or set SATYA_MEDIA_BUCKET."
        )

    cmd = build_push_command(
        assets_dir,
        resolved_bucket,
        resolved_prefix,
        delete_remote=delete_remote,
    )
    if dry_run:
        return cmd

    if shutil.which("gcloud") is None:
        raise FileNotFoundError(
            "Google Cloud CLI (`gcloud`) was not found on PATH. Install Google Cloud SDK and "
            "authenticate with `gcloud auth login` before running `push-docs-assets`."
        )
    subprocess.run(cmd, check=True)
    return cmd


def _build_arg_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="python -m satya_ml.docs_assets",
        description="Optimize, verify, and sync docs/assets/ media with public GCS hosting.",
    )
    sub = parser.add_subparsers(dest="command", required=True)

    p_opt = sub.add_parser("optimize", help="Transcode eligible docs/assets images to WebP.")
    p_opt.add_argument("--jpg-quality", type=int, default=DEFAULT_JPG_WEBP_QUALITY)
    p_opt.add_argument("--png-quality", type=int, default=DEFAULT_PNG_WEBP_QUALITY)
    p_opt.add_argument("--update-markdown", action="store_true")
    p_opt.add_argument("--delete-originals", action="store_true")
    p_opt.add_argument("--dry-run", action="store_true")

    p_man = sub.add_parser("manifest", help="Regenerate docs/assets/manifest.json.")
    p_man.add_argument("--default-base-url", type=str, default=None)

    p_ver = sub.add_parser("verify", help="Verify Markdown refs against docs/assets/manifest.json.")
    p_ver.add_argument("--check-local", action="store_true")

    p_pull = sub.add_parser("pull", help="Download docs/assets files from public GCS/CDN.")
    p_pull.add_argument("--base-url", type=str, default=None)
    p_pull.add_argument("--bucket", type=str, default=None)
    p_pull.add_argument("--prefix", type=str, default="docs-assets")
    p_pull.add_argument("--workers", type=int, default=8)

    p_push = sub.add_parser("push", help="Sync docs/assets/ to GCS via gcloud storage rsync.")
    p_push.add_argument("--bucket", type=str, default=None)
    p_push.add_argument("--prefix", type=str, default=None)
    p_push.add_argument("--delete-remote", action="store_true")
    p_push.add_argument("--dry-run", action="store_true")

    return parser


def main(argv: Sequence[str] | None = None) -> int:
    """CLI entrypoint for ``python -m satya_ml.docs_assets``."""
    parser = _build_arg_parser()
    args = parser.parse_args(list(argv) if argv is not None else None)
    root = _default_repo_root()

    if args.command == "optimize":
        summary = optimize_docs_assets(
            root,
            jpg_quality=args.jpg_quality,
            png_quality=args.png_quality,
            update_markdown=args.update_markdown,
            delete_originals=args.delete_originals,
            dry_run=args.dry_run,
        )
        src_mb = summary["total_src_bytes"] / (1024 * 1024)
        dst_mb = summary["total_dst_bytes"] / (1024 * 1024)
        saved_pct = (
            (1.0 - (summary["total_dst_bytes"] / summary["total_src_bytes"])) * 100.0
            if summary["total_src_bytes"] > 0
            else 0.0
        )
        print(
            f"Converted {summary['converted_count']} images: "
            f"{src_mb:.2f} MB -> {dst_mb:.2f} MB ({saved_pct:.1f}% reduction); "
            f"updated {summary['files_updated']} Markdown files ({summary['links_rewritten']} links); "
            f"manifest entries: {summary['manifest_entries']}."
        )
        return 0

    if args.command == "manifest":
        assets_dir = docs_assets_dir(root)
        existing_url = (
            args.default_base_url
            if args.default_base_url is not None
            else str(load_manifest(root).get("default_base_url", ""))
        )
        manifest = build_manifest(assets_dir, existing_default_base_url=existing_url)
        out = write_manifest(assets_dir, manifest)
        print(f"Wrote {len(manifest['files'])} entries to {out}")
        return 0

    if args.command == "verify":
        errors = verify_docs_assets(root, check_local=args.check_local)
        if errors:
            for err in errors:
                print(f"ERROR: {err}", file=sys.stderr)
            return 1
        print("OK: All Markdown docs/assets references verified against manifest.json.")
        return 0

    if args.command == "pull":
        stats = pull_docs_assets(
            root,
            base_url=args.base_url,
            bucket=args.bucket,
            prefix=args.prefix,
            max_workers=args.workers,
        )
        mb = stats["total_bytes"] / (1024 * 1024)
        print(
            f"Pulled {stats['downloaded']} files ({mb:.2f} MB), skipped {stats['skipped']} up-to-date."
        )
        return 0

    if args.command == "push":
        cmd = push_docs_assets(
            root,
            bucket=args.bucket,
            prefix=args.prefix,
            delete_remote=args.delete_remote,
            dry_run=args.dry_run,
        )
        prefix_msg = "[dry-run] " if args.dry_run else ""
        print(f"{prefix_msg}{' '.join(cmd)}")
        return 0

    parser.print_help()
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
