"""CLI utility for inspecting Satya Avro schemas, topic batch watermarks, and PyLance tables."""

from __future__ import annotations

import argparse
from pathlib import Path

import lance

from satya_ml.lance_ingest import read_avro_batch_with_metadata
from satya_ml.signaling_client import repo_root as _default_repo_root
from satya_py.schema import SchemaRegistry


def inspect_schemas(base_dir: Path | None = None) -> None:
    """Validate and list all registered Avro `.avsc` schemas via `satya_py.schema.SchemaRegistry`."""
    del base_dir  # Registry embeds canonical schemas under `schemas/v*/`.
    registry = SchemaRegistry()
    print("=== SATYA VERSIONED AVRO SCHEMAS ===")
    for subject, version, fp in registry.list_schemas():
        fields = registry.extract_record_fields(subject, version)
        print(
            f"- [v{version}] {subject} (fp={fp[:12]}...) "
            f"-> {len(fields)} fields: {', '.join(fields)}"
        )


def inspect_topics(base_dir: Path | None = None) -> None:
    """Inspect flushed `.avro` topic batches and compacted `.lance` datasets under `base_dir`."""
    root = base_dir or _default_repo_root()
    topics_dir = root / "data" / "topics"
    lance_dir = root / "data" / "lance"

    print("=== SATYA AVRO TOPIC BATCHES ===")
    if not topics_dir.exists():
        print("No data/topics/ directory found yet. Run the server and flush a batch first.")
    else:
        for batch_file in sorted(topics_dir.glob("*/schema_version=*/partition=*/batch_*.avro")):
            meta, records = read_avro_batch_with_metadata(batch_file)
            print(
                f"- {batch_file.relative_to(root)}: {len(records)} records | "
                f"offsets=[{meta.get('satya.start_offset')}..{meta.get('satya.end_offset')}] | "
                f"schema=v{meta.get('satya.schema_version')} ({meta.get('satya.schema_fingerprint_crc64', '')[:10]}...)"
            )

    print("\n=== SATYA PYLANCE (.lance) AI TABLES ===")
    if not lance_dir.exists():
        print("No data/lance/ directory found yet. Run `pixi run compact-to-lance` to create Lance tables.")
    else:
        for ds_path in sorted(lance_dir.glob("*.lance")):
            ds = lance.dataset(str(ds_path))
            print(
                f"- {ds_path.name}: {ds.count_rows()} total rows | "
                f"fragments={len(ds.get_fragments())} | "
                f"versions={len(ds.versions())} | "
                f"schema columns: {ds.schema.names}"
            )


def main() -> None:
    parser = argparse.ArgumentParser(description="Inspect Satya Avro schemas, batches, and Lance tables.")
    parser.add_argument("--schemas", action="store_true", help="Validate and list all .avsc schemas")
    parser.add_argument("--topics", action="store_true", help="Inspect .avro topic batches and .lance datasets")
    parser.add_argument(
        "--repo-root",
        type=Path,
        default=_default_repo_root(),
        help="Workspace root containing data/topics/ and data/lance/ (defaults to repo root)",
    )
    args = parser.parse_args()

    base_dir: Path = args.repo_root.resolve()
    if args.schemas:
        inspect_schemas(base_dir)
    if args.topics:
        inspect_topics(base_dir)
    if not args.schemas and not args.topics:
        inspect_schemas(base_dir)
        print()
        inspect_topics(base_dir)


if __name__ == "__main__":
    main()
