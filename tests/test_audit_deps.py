"""Offline unit tests for satya_ml.audit_deps parsers, OSV classification, and CLI."""

from __future__ import annotations

import json
from pathlib import Path
from typing import cast

import httpx
import pytest

from satya_ml.audit_deps import (
    AuditReport,
    CargoManifestDep,
    CargoUpdateEntry,
    OsvAdvisory,
    PixiManifestDep,
    PixiUpdateEntry,
    main,
    normalize_pypi_name,
    parse_cargo_dry_run,
    parse_cargo_lock,
    parse_cargo_manifests,
    parse_pixi_dry_run,
    parse_pixi_lock_pypi,
    parse_pixi_manifest,
    query_osv,
    trace_direct_cargo_roots,
)


def test_parse_cargo_manifests_root_and_member_dev_deps(tmp_path: Path) -> None:
    (tmp_path / "Cargo.toml").write_text(
        """
[workspace]
members = ["crates/satya-3d-assets", "crates/satya-schema"]

[workspace.dependencies]
serde = { version = "1.0", features = ["derive"] }
tokio = "1.42"
""".lstrip(),
        encoding="utf-8",
    )
    assets_dir = tmp_path / "crates" / "satya-3d-assets"
    assets_dir.mkdir(parents=True)
    (assets_dir / "Cargo.toml").write_text(
        """
[package]
name = "satya-3d-assets"

[dependencies]
satya-schema = { path = "../satya-schema" }
serde.workspace = true

[dev-dependencies]
naga = { version = "24.0", default-features = false, features = ["wgsl-in"] }

[target.'cfg(target_arch = "wasm32")'.dependencies]
wasm-bindgen = "0.2"
""".lstrip(),
        encoding="utf-8",
    )

    deps = parse_cargo_manifests(tmp_path)
    by_key = {(d.name, d.source_file, d.section): d.requirement for d in deps}

    assert by_key == {
        ("serde", "Cargo.toml", "workspace.dependencies"): "1.0",
        ("tokio", "Cargo.toml", "workspace.dependencies"): "1.42",
        ("naga", "crates/satya-3d-assets/Cargo.toml", "dev-dependencies"): "24.0",
        (
            "wasm-bindgen",
            "crates/satya-3d-assets/Cargo.toml",
            'target.cfg(target_arch = "wasm32").dependencies',
        ): "0.2",
    }


def test_parse_cargo_lock_and_trace_direct_roots(tmp_path: Path) -> None:
    lock_path = tmp_path / "Cargo.lock"
    lock_path.write_text(
        """
version = 4

[[package]]
name = "satya-storage"
version = "0.1.0"
dependencies = [
 "object_store",
]

[[package]]
name = "object_store"
version = "0.11.2"
source = "registry+https://github.com/rust-lang/crates.io-index"
dependencies = [
 "quick-xml",
]

[[package]]
name = "quick-xml"
version = "0.37.5"
source = "registry+https://github.com/rust-lang/crates.io-index"

[[package]]
name = "sqlx"
version = "0.8.6"
source = "registry+https://github.com/rust-lang/crates.io-index"
dependencies = [
 "sqlx-mysql",
]

[[package]]
name = "sqlx-mysql"
version = "0.8.6"
source = "registry+https://github.com/rust-lang/crates.io-index"
dependencies = [
 "rsa",
]

[[package]]
name = "rsa"
version = "0.9.10"
source = "registry+https://github.com/rust-lang/crates.io-index"
""".lstrip(),
        encoding="utf-8",
    )

    crates, reverse_edges = parse_cargo_lock(lock_path)
    assert "satya-storage" not in crates
    assert crates["quick-xml"] == ["0.37.5"]
    assert crates["rsa"] == ["0.9.10"]

    direct = {"object_store", "sqlx"}
    assert trace_direct_cargo_roots("rsa", "0.9.10", reverse_edges, direct) == ["sqlx"]
    assert trace_direct_cargo_roots("quick-xml", "0.37.5", reverse_edges, direct) == [
        "object_store"
    ]
    assert trace_direct_cargo_roots("sqlx", "0.8.6", reverse_edges, direct) == ["sqlx"]


def test_parse_cargo_dry_run() -> None:
    sample = """
    Updating crates.io index
     Locking 92 packages to highest compatible versions
    Updating anyhow v1.0.104 -> v1.0.105
   Unchanged apache-avro v0.17.0 (available: v0.23.0)
    Removing fs_extra v1.3.0
      Adding utf_types v1.0.0
    Updating toml v1.1.8+spec-1.1.0 -> v1.2.3+spec-1.1.0
"""
    parsed = parse_cargo_dry_run(sample)
    assert parsed == [
        CargoUpdateEntry("anyhow", "1.0.104", "1.0.105", "updating"),
        CargoUpdateEntry("apache-avro", "0.17.0", "0.23.0", "unchanged_behind"),
        CargoUpdateEntry("fs_extra", "1.3.0", "", "removing"),
        CargoUpdateEntry("utf_types", "", "1.0.0", "adding"),
        CargoUpdateEntry("toml", "1.1.8+spec-1.1.0", "1.2.3+spec-1.1.0", "updating"),
    ]


def test_parse_pixi_manifest_and_quoted_lock(tmp_path: Path) -> None:
    (tmp_path / "pixi.toml").write_text(
        """
[dependencies]
rust = ">=1.99.1"

[pypi-dependencies]
Foo_Bar = ">=1.0.0"

[feature.ai-gm.pypi-dependencies]
pylance = ">=12.0.0, <13"
websockets = ">=14.0"
""".lstrip(),
        encoding="utf-8",
    )
    (tmp_path / "pixi.lock").write_text(
        """
packages:
- pypi: https://files.pythonhosted.org/packages/xx/websockets-17.3.whl
  name: websockets
  version: '17.3'
- pypi: https://files.pythonhosted.org/packages/yy/idna-3.20.whl
  name: idna
  version: '3.20'
- pypi: https://files.pythonhosted.org/packages/zz/foo_bar-1.2.0.whl
  name: Foo_Bar
  version: "1.2.0"
- pypi: https://files.pythonhosted.org/packages/aa/pywin32-312.whl
  name: pywin32
  version: '312'
""".lstrip(),
        encoding="utf-8",
    )

    assert normalize_pypi_name("Foo_Bar.Baz") == "foo-bar-baz"

    manifest = parse_pixi_manifest(tmp_path / "pixi.toml")
    assert manifest == [
        PixiManifestDep("rust", ">=1.99.1", "default", "conda"),
        PixiManifestDep("foo-bar", ">=1.0.0", "default", "pypi"),
        PixiManifestDep("pylance", ">=12.0.0, <13", "ai-gm", "pypi"),
        PixiManifestDep("websockets", ">=14.0", "ai-gm", "pypi"),
    ]

    locked = parse_pixi_lock_pypi(tmp_path / "pixi.lock")
    assert locked == {
        "foo-bar": ["1.2.0"],
        "idna": ["3.20"],
        "pywin32": ["312"],
        "websockets": ["17.3"],
    }


def test_parse_pixi_dry_run() -> None:
    sample = """
Environment: ai-gm
  ~ (pypi) starlette                         1.10.0                      ->  1.11.1
Platform: ai-gm:win-64
  ~ (conda) python                           3.14.10 h53f6dd8_100_cp314  ->  3.14.11 h13615cc_100_cp314
  + (pypi) meteorjson                        3.13.0
  - (pypi) orjson                            3.13.0
  ~ (pypi) websockets                        17.3                        ->  17.4
"""
    entries = parse_pixi_dry_run(sample)
    assert entries == [
        PixiUpdateEntry("ai-gm", "", "pypi", "~", "starlette", "1.10.0", "1.11.1"),
        PixiUpdateEntry("ai-gm", "win-64", "conda", "~", "python", "3.14.10", "3.14.11"),
        PixiUpdateEntry("ai-gm", "win-64", "pypi", "+", "meteorjson", "3.13.0", ""),
        PixiUpdateEntry("ai-gm", "win-64", "pypi", "-", "orjson", "3.13.0", ""),
        PixiUpdateEntry("ai-gm", "win-64", "pypi", "~", "websockets", "17.3", "17.4"),
    ]


def test_query_osv_classification_and_report_rendering() -> None:
    def handler(request: httpx.Request) -> httpx.Response:
        if request.url.path == "/v1/querybatch":
            return httpx.Response(
                200,
                json={
                    "results": [
                        {"vulns": [{"id": "RUSTSEC-2026-0543"}]},
                        {"vulns": [{"id": "RUSTSEC-2026-0649"}]},
                    ]
                },
            )
        if request.url.path == "/v1/vulns/RUSTSEC-2026-0543":
            return httpx.Response(
                200,
                json={
                    "id": "RUSTSEC-2026-0543",
                    "aliases": [],
                    "summary": "chrono is unmaintained",
                    "database_specific": {"informational": "unmaintained"},
                    "affected": [],
                },
            )
        if request.url.path == "/v1/vulns/RUSTSEC-2026-0649":
            return httpx.Response(
                200,
                json={
                    "id": "RUSTSEC-2026-0649",
                    "aliases": ["CVE-2026-99999"],
                    "summary": "Deserializing RawValue skips validation",
                    "affected": [{"ranges": [{"events": [{"fixed": "1.0.157"}]}]}],
                },
            )
        return httpx.Response(404)

    transport = httpx.MockTransport(handler)
    with httpx.Client(transport=transport) as client:
        advisories = query_osv(
            client,
            [("chrono", "0.4.45"), ("serde_json", "1.0.154")],
            "crates.io",
            reverse_cargo_edges={},
            direct_cargo_names={"chrono", "serde_json"},
        )

    assert len(advisories) == 2
    unmaintained = next(a for a in advisories if a.advisory_id == "RUSTSEC-2026-0543")
    active = next(a for a in advisories if a.advisory_id == "RUSTSEC-2026-0649")
    assert unmaintained.is_unmaintained is True
    assert active.is_unmaintained is False
    assert active.fixed_versions == ["1.0.157"]

    report = AuditReport(
        generated_at_utc="2026-12-18T21:00:00Z",
        repo_root="c:/repo",
        cargo_manifest_deps=[
            CargoManifestDep("serde_json", "1.0", "Cargo.toml", "workspace.dependencies"),
            CargoManifestDep("sqlx", "0.8", "Cargo.toml", "workspace.dependencies"),
        ],
        cargo_updates=[
            CargoUpdateEntry("serde_json", "1.0.154", "1.0.157", "updating"),
            CargoUpdateEntry("sqlx", "0.8.6", "0.9.1", "unchanged_behind"),
        ],
        pixi_manifest_deps=[PixiManifestDep("pylance", ">=12.0.0, <13", "ai-gm", "pypi")],
        pixi_locked_pypi={"pylance": ["12.0.0"]},
        pypi_latest={"pylance": "15.0.0"},
        pixi_updates=[
            PixiUpdateEntry("ai-gm", "win-64", "pypi", "-", "orjson", "3.13.0", ""),
        ],
        advisories=advisories,
    )

    md = report.to_markdown()
    assert "RUSTSEC-2026-0649" in md
    assert "CVE-2026-99999" in md
    assert "RUSTSEC-2026-0543" in md
    assert "`sqlx`" in md
    assert "`pylance`" in md

    as_dict = report.to_dict()
    summary = cast(dict[str, object], as_dict["summary"])
    assert summary["active_cves"] == 1
    assert summary["unmaintained_advisories"] == 1


def test_cli_fail_on_vuln_exit_codes(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    report_with_vuln = AuditReport(
        generated_at_utc="2026-12-18T21:00:00Z",
        repo_root=str(tmp_path),
        cargo_manifest_deps=[],
        cargo_updates=[],
        pixi_manifest_deps=[],
        pixi_locked_pypi={},
        pypi_latest={},
        pixi_updates=[],
        advisories=[
            OsvAdvisory(
                ecosystem="PyPI",
                package="orjson",
                version="3.13.0",
                advisory_id="PYSEC-2026-4403",
                aliases=["CVE-2026-111182"],
                fixed_versions=[],
                summary="Hash collisions",
                is_unmaintained=False,
            )
        ],
    )
    monkeypatch.setattr(
        "satya_ml.audit_deps.run_audit", lambda *_args, **_kwargs: report_with_vuln
    )

    assert main(["--repo-root", str(tmp_path), "--fail-on-vuln", "--json"]) == 2
    out = capsys.readouterr().out
    payload = json.loads(out)
    assert payload["summary"]["active_cves"] == 1

    report_clean = AuditReport(
        generated_at_utc="2026-12-18T21:00:00Z",
        repo_root=str(tmp_path),
        cargo_manifest_deps=[],
        cargo_updates=[],
        pixi_manifest_deps=[],
        pixi_locked_pypi={},
        pypi_latest={},
        pixi_updates=[],
        advisories=[],
    )
    monkeypatch.setattr(
        "satya_ml.audit_deps.run_audit", lambda *_args, **_kwargs: report_clean
    )
    out_file = tmp_path / "audit.md"
    assert main(["--repo-root", str(tmp_path), "--fail-on-vuln", "--out", str(out_file)]) == 0
    assert out_file.exists()
    assert "No active security vulnerabilities" in out_file.read_text(encoding="utf-8")
