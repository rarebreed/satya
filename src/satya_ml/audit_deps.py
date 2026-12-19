"""Permanent Rust (Cargo) and Python (Pixi/PyPI) dependency & OSV CVE audit CLI."""

from __future__ import annotations

import argparse
from collections import deque
from dataclasses import asdict, dataclass, field
from datetime import UTC, datetime
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib
from typing import Literal, TypedDict, cast

import httpx

type CargoUpdateKind = Literal["updating", "unchanged_behind", "adding", "removing"]
type PixiDepKind = Literal["pypi", "conda"]
type PixiAction = Literal["~", "+", "-"]
type OsvEcosystem = Literal["crates.io", "PyPI"]


class _OsvBatchItem(TypedDict, total=False):
    id: str


class _OsvBatchResult(TypedDict, total=False):
    vulns: list[_OsvBatchItem]


class _OsvBatchResponse(TypedDict, total=False):
    results: list[_OsvBatchResult]


@dataclass(frozen=True)
class CargoManifestDep:
    """Direct external dependency declared in root or member ``Cargo.toml``."""

    name: str
    requirement: str
    source_file: str
    section: str


@dataclass(frozen=True)
class CargoUpdateEntry:
    """Single line parsed from ``cargo update --dry-run --verbose``."""

    name: str
    old_version: str
    new_version: str
    kind: CargoUpdateKind


@dataclass(frozen=True)
class PixiManifestDep:
    """Direct PyPI or Conda dependency declared in ``pixi.toml``."""

    name: str
    requirement: str
    feature: str
    kind: PixiDepKind


@dataclass(frozen=True)
class PixiUpdateEntry:
    """Single package delta parsed from ``pixi update --dry-run``."""

    env: str
    platform: str
    kind: PixiDepKind
    action: PixiAction
    name: str
    old_version: str
    new_version: str


@dataclass(frozen=True)
class OsvAdvisory:
    """Vulnerability or unmaintained advisory returned by OSV."""

    ecosystem: OsvEcosystem
    package: str
    version: str
    advisory_id: str
    aliases: list[str]
    fixed_versions: list[str]
    summary: str
    is_unmaintained: bool
    via_direct_deps: list[str] = field(default_factory=list)


@dataclass
class AuditReport:
    """Aggregated Rust + Python dependency and CVE audit report."""

    generated_at_utc: str
    repo_root: str
    cargo_manifest_deps: list[CargoManifestDep]
    cargo_updates: list[CargoUpdateEntry]
    pixi_manifest_deps: list[PixiManifestDep]
    pixi_locked_pypi: dict[str, list[str]]
    pypi_latest: dict[str, str]
    pixi_updates: list[PixiUpdateEntry]
    advisories: list[OsvAdvisory]
    errors: list[str] = field(default_factory=list)

    @property
    def active_advisories(self) -> list[OsvAdvisory]:
        """Return non-informational security advisories."""
        return [adv for adv in self.advisories if not adv.is_unmaintained]

    @property
    def unmaintained_advisories(self) -> list[OsvAdvisory]:
        """Return unmaintained-package informational advisories."""
        return [adv for adv in self.advisories if adv.is_unmaintained]

    def to_dict(self) -> dict[str, object]:
        """Serialize report into a JSON-compatible dictionary."""
        return {
            "generated_at_utc": self.generated_at_utc,
            "repo_root": self.repo_root,
            "summary": {
                "active_cves": len(self.active_advisories),
                "unmaintained_advisories": len(self.unmaintained_advisories),
                "cargo_direct_deps": len(self.cargo_manifest_deps),
                "cargo_lockfile_updates": sum(
                    1 for u in self.cargo_updates if u.kind in ("updating", "adding", "removing")
                ),
                "cargo_major_behind": sum(
                    1 for u in self.cargo_updates if u.kind == "unchanged_behind"
                ),
                "pixi_direct_pypi_deps": sum(
                    1 for d in self.pixi_manifest_deps if d.kind == "pypi"
                ),
                "pixi_lockfile_updates": len(self.pixi_updates),
                "errors": len(self.errors),
            },
            "active_advisories": [asdict(a) for a in self.active_advisories],
            "unmaintained_advisories": [asdict(a) for a in self.unmaintained_advisories],
            "cargo_manifest_deps": [asdict(d) for d in self.cargo_manifest_deps],
            "cargo_updates": [asdict(u) for u in self.cargo_updates],
            "pixi_manifest_deps": [asdict(d) for d in self.pixi_manifest_deps],
            "pixi_locked_pypi": self.pixi_locked_pypi,
            "pypi_latest": self.pypi_latest,
            "pixi_updates": [asdict(u) for u in self.pixi_updates],
            "errors": self.errors,
        }

    def to_markdown(self) -> str:
        """Render a concise Markdown audit report."""
        lines: list[str] = []
        direct_cargo_names = {d.name for d in self.cargo_manifest_deps}
        cargo_manifest_by_name = {d.name: d for d in self.cargo_manifest_deps}

        cargo_compat = [
            u for u in self.cargo_updates if u.kind in ("updating", "adding", "removing")
        ]
        cargo_behind_all = [u for u in self.cargo_updates if u.kind == "unchanged_behind"]
        cargo_behind_direct = [u for u in cargo_behind_all if u.name in direct_cargo_names]
        cargo_behind_transitive = [
            u for u in cargo_behind_all if u.name not in direct_cargo_names
        ]

        direct_pypi = [d for d in self.pixi_manifest_deps if d.kind == "pypi"]
        pypi_behind = [
            d
            for d in direct_pypi
            if d.name in self.pypi_latest
            and not self.pypi_latest[d.name].startswith("error:")
            and self.pypi_latest[d.name] not in self.pixi_locked_pypi.get(d.name, [])
        ]

        lines.append("# Satya Dependency & CVE Audit")
        lines.append("")
        lines.append(f"- **Generated (UTC):** {self.generated_at_utc}")
        lines.append(
            f"- **Active CVEs / Security Advisories:** {len(self.active_advisories)} "
            f"(+{len(self.unmaintained_advisories)} unmaintained)"
        )
        lines.append(
            f"- **Rust (`Cargo.toml` / `Cargo.lock`):** "
            f"{len(cargo_behind_direct)} direct major/breaking updates, "
            f"{len(cargo_compat)} compatible lockfile updates"
        )
        lines.append(
            f"- **Python / Pixi (`pixi.toml` / `pixi.lock`):** "
            f"{len(pypi_behind)} direct PyPI deps behind PyPI latest, "
            f"{len(self.pixi_updates)} `pixi update` platform entries"
        )
        if self.errors:
            lines.append(f"- **Warnings / Probe Errors:** {len(self.errors)}")
        lines.append("")

        lines.append("## 1. Active Security Vulnerabilities (OSV)")
        lines.append("")
        if not self.active_advisories:
            lines.append("No active security vulnerabilities reported by OSV.")
        else:
            lines.append("| Ecosystem | Package | Locked | Advisory / CVEs | Fixed | Direct Root(s) | Summary |")
            lines.append("|---|---|---|---|---|---|---|")
            for adv in self.active_advisories:
                ids = ", ".join([adv.advisory_id, *adv.aliases])
                fixed = ", ".join(adv.fixed_versions) if adv.fixed_versions else "—"
                roots = ", ".join(adv.via_direct_deps) if adv.via_direct_deps else "direct"
                summary = adv.summary.replace("|", "\\|").replace("\n", " ")
                lines.append(
                    f"| {adv.ecosystem} | `{adv.package}` | `{adv.version}` | {ids} | {fixed} | {roots} | {summary} |"
                )
        lines.append("")

        lines.append("## 2. Informational / Unmaintained Advisories")
        lines.append("")
        if not self.unmaintained_advisories:
            lines.append("None.")
        else:
            for adv in self.unmaintained_advisories:
                roots = (
                    f" (via {', '.join(adv.via_direct_deps)})"
                    if adv.via_direct_deps
                    else ""
                )
                lines.append(
                    f"- **{adv.ecosystem} `{adv.package}` {adv.version}**{roots}: "
                    f"`{adv.advisory_id}` — {adv.summary}"
                )
        lines.append("")

        lines.append("## 3. Rust: Major / Breaking `Cargo.toml` Updates Available")
        lines.append("")
        if not cargo_behind_direct:
            lines.append("All direct Cargo dependencies are on their latest major version.")
        else:
            lines.append("| Crate | Manifest | Locked | Latest | Source |")
            lines.append("|---|---|---|---|---|")
            for entry in sorted(cargo_behind_direct, key=lambda u: u.name):
                dep = cargo_manifest_by_name.get(entry.name)
                req = dep.requirement if dep else "?"
                src = dep.source_file if dep else "?"
                lines.append(
                    f"| `{entry.name}` | `{req}` | `{entry.old_version}` | `{entry.new_version}` | `{src}` |"
                )
        if cargo_behind_transitive:
            trans = ", ".join(
                f"`{u.name}` {u.old_version} -> {u.new_version}"
                for u in sorted(cargo_behind_transitive, key=lambda u: u.name)
            )
            lines.append("")
            lines.append(f"Transitive crates held on older major versions: {trans}.")
        lines.append("")

        lines.append(f"### Rust Compatible Lockfile Updates (`cargo update`: {len(cargo_compat)})")
        lines.append("")
        if not cargo_compat:
            lines.append("`Cargo.lock` is up to date for all compatible versions.")
        else:
            direct_compat = [u for u in cargo_compat if u.name in direct_cargo_names]
            if direct_compat:
                lines.append(
                    "- **Direct workspace crates:** "
                    + ", ".join(
                        f"`{u.name}` `{u.old_version} -> {u.new_version}`"
                        for u in sorted(direct_compat, key=lambda u: u.name)
                    )
                )
            lines.append(
                f"- **Total lockfile changes:** {len(cargo_compat)} "
                "(run `pixi run cargo update` to apply compatible updates)."
            )
        lines.append("")

        lines.append("## 4. Python / Pixi: Direct PyPI Manifest vs Locked vs Latest")
        lines.append("")
        lines.append("| Package | Feature | Spec (`pixi.toml`) | Locked (`pixi.lock`) | PyPI Latest | Status |")
        lines.append("|---|---|---|---|---|---|")
        for dep in sorted(direct_pypi, key=lambda d: d.name):
            locked_vs = self.pixi_locked_pypi.get(dep.name, [])
            locked_str = ", ".join(locked_vs) if locked_vs else "—"
            latest = self.pypi_latest.get(dep.name, "skipped")
            if latest.startswith("error:") or latest == "skipped":
                status = latest
            elif latest in locked_vs and len(locked_vs) == 1:
                status = "up to date"
            elif latest in locked_vs:
                status = "platform drift"
            else:
                status = "update available"
            lines.append(
                f"| `{dep.name}` | `{dep.feature}` | `{dep.requirement}` | `{locked_str}` | `{latest}` | {status} |"
            )
        lines.append("")

        lines.append(f"### Pixi Lockfile Updates (`pixi update`: {len(self.pixi_updates)} entries)")
        lines.append("")
        if not self.pixi_updates:
            lines.append("`pixi.lock` is up to date across all environments and platforms.")
        else:
            grouped: dict[str, list[PixiUpdateEntry]] = {}
            for upd in self.pixi_updates:
                key = f"{upd.env}:{upd.platform}" if upd.platform else upd.env
                grouped.setdefault(key, []).append(upd)
            for group_name, entries in sorted(grouped.items()):
                adds = sum(1 for e in entries if e.action == "+")
                removes = sum(1 for e in entries if e.action == "-")
                updates = sum(1 for e in entries if e.action == "~")
                sample = ", ".join(
                    (
                        f"`{e.name}` {e.old_version}->{e.new_version}"
                        if e.action == "~"
                        else f"{e.action}`{e.name}` {e.old_version}"
                    )
                    for e in entries[:8]
                )
                more = f", … (+{len(entries) - 8} more)" if len(entries) > 8 else ""
                lines.append(
                    f"- **{group_name}** ({updates} updated, {adds} added, {removes} removed): {sample}{more}"
                )
        lines.append("")

        if self.errors:
            lines.append("## 5. Probe Warnings / Errors")
            lines.append("")
            for err in self.errors:
                lines.append(f"- {err}")
            lines.append("")

        return "\n".join(lines)


def normalize_pypi_name(name: str) -> str:
    """Normalize a PyPI distribution name per PEP 503."""
    return re.sub(r"[-_.]+", "-", name).lower()


def _extract_cargo_dep_req(spec: object) -> str | None:
    if isinstance(spec, str):
        return spec
    if isinstance(spec, dict):
        spec_dict = cast(dict[str, object], spec)
        if spec_dict.get("workspace") is True or "path" in spec_dict:
            return None
        ver = spec_dict.get("version")
        if isinstance(ver, str):
            return ver
    return None


def _collect_cargo_table(
    table: object,
    source_file: str,
    section: str,
    out: list[CargoManifestDep],
) -> None:
    if not isinstance(table, dict):
        return
    typed_table = cast(dict[str, object], table)
    for dep_name, spec in typed_table.items():
        req = _extract_cargo_dep_req(spec)
        if req is not None:
            out.append(
                CargoManifestDep(
                    name=dep_name,
                    requirement=req,
                    source_file=source_file,
                    section=section,
                )
            )


def parse_cargo_manifests(repo_root: Path) -> list[CargoManifestDep]:
    """Parse root ``[workspace.dependencies]`` and member non-workspace external deps."""
    root_toml = repo_root / "Cargo.toml"
    data = tomllib.loads(root_toml.read_text(encoding="utf-8"))
    deps: list[CargoManifestDep] = []

    workspace = data.get("workspace", {})
    if isinstance(workspace, dict):
        ws_dict = cast(dict[str, object], workspace)
        _collect_cargo_table(
            ws_dict.get("dependencies"),
            "Cargo.toml",
            "workspace.dependencies",
            deps,
        )
        members = ws_dict.get("members", [])
        if isinstance(members, list):
            for member in members:
                if not isinstance(member, str):
                    continue
                rel_manifest = f"{member}/Cargo.toml"
                member_toml = repo_root / member / "Cargo.toml"
                if not member_toml.exists():
                    continue
                m_data = tomllib.loads(member_toml.read_text(encoding="utf-8"))
                for sec in ("dependencies", "dev-dependencies", "build-dependencies"):
                    _collect_cargo_table(m_data.get(sec), rel_manifest, sec, deps)
                targets = m_data.get("target")
                if isinstance(targets, dict):
                    for target_cfg, target_tbl in cast(dict[str, object], targets).items():
                        if isinstance(target_tbl, dict):
                            for sec in ("dependencies", "dev-dependencies", "build-dependencies"):
                                _collect_cargo_table(
                                    cast(dict[str, object], target_tbl).get(sec),
                                    rel_manifest,
                                    f"target.{target_cfg}.{sec}",
                                    deps,
                                )

    return deps


def parse_cargo_lock(
    lock_path: Path,
) -> tuple[dict[str, list[str]], dict[tuple[str, str], list[tuple[str, str]]]]:
    """Parse ``Cargo.lock`` registry versions and reverse dependency edges."""
    data = tomllib.loads(lock_path.read_text(encoding="utf-8"))
    packages_raw = data.get("package", [])
    if not isinstance(packages_raw, list):
        return {}, {}

    registry_versions: dict[str, set[str]] = {}
    all_versions: dict[str, set[str]] = {}
    pkg_deps: list[tuple[tuple[str, str], list[str]]] = []

    for pkg_obj in packages_raw:
        if not isinstance(pkg_obj, dict):
            continue
        pkg = cast(dict[str, object], pkg_obj)
        name = pkg.get("name")
        version = pkg.get("version")
        if not isinstance(name, str) or not isinstance(version, str):
            continue
        all_versions.setdefault(name, set()).add(version)
        source = pkg.get("source")
        if isinstance(source, str) and source.startswith("registry+"):
            registry_versions.setdefault(name, set()).add(version)
        raw_deps = pkg.get("dependencies")
        if isinstance(raw_deps, list):
            dep_strs = [d for d in raw_deps if isinstance(d, str)]
            pkg_deps.append(((name, version), dep_strs))

    reverse_edges: dict[tuple[str, str], list[tuple[str, str]]] = {}
    for parent, dep_strs in pkg_deps:
        for dep_str in dep_strs:
            parts = dep_str.split()
            if not parts:
                continue
            dep_name = parts[0]
            if len(parts) >= 2 and not parts[1].startswith("("):
                dep_ver = parts[1]
                reverse_edges.setdefault((dep_name, dep_ver), []).append(parent)
            else:
                for candidate_ver in all_versions.get(dep_name, ()):
                    reverse_edges.setdefault((dep_name, candidate_ver), []).append(parent)

    sorted_registry = {k: sorted(v) for k, v in sorted(registry_versions.items())}
    return sorted_registry, reverse_edges


def trace_direct_cargo_roots(
    pkg_name: str,
    pkg_ver: str,
    reverse_edges: dict[tuple[str, str], list[tuple[str, str]]],
    direct_names: set[str],
    max_depth: int = 8,
) -> list[str]:
    """Walk reverse dependency edges to find direct workspace dependency roots."""
    if pkg_name in direct_names:
        return [pkg_name]

    roots: set[str] = set()
    visited: set[tuple[str, str]] = {(pkg_name, pkg_ver)}
    queue: deque[tuple[str, str, int]] = deque([(pkg_name, pkg_ver, 0)])

    while queue:
        cur_name, cur_ver, depth = queue.popleft()
        if depth >= max_depth:
            continue
        for parent in reverse_edges.get((cur_name, cur_ver), ()):
            p_name, _p_ver = parent
            if p_name in direct_names:
                roots.add(p_name)
                continue
            if parent not in visited:
                visited.add(parent)
                queue.append((parent[0], parent[1], depth + 1))

    return sorted(roots)


_CARGO_UPDATING_RE = re.compile(
    r"^\s*(Updating|Locking)\s+(\S+)\s+v(\S+)\s+->\s+v(\S+)\s*$"
)
_CARGO_UNCHANGED_RE = re.compile(
    r"^\s*Unchanged\s+(\S+)\s+v(\S+)\s+\(available:\s+v([^)]+)\)\s*$"
)
_CARGO_ADD_REMOVE_RE = re.compile(
    r"^\s*(Adding|Removing)\s+(\S+)\s+v(\S+)\s*$"
)


def parse_cargo_dry_run(output: str) -> list[CargoUpdateEntry]:
    """Parse ``cargo update --dry-run --verbose`` output (stdout + stderr)."""
    entries: list[CargoUpdateEntry] = []
    for line in output.splitlines():
        if m := _CARGO_UPDATING_RE.match(line):
            if m.group(1) == "Updating":
                entries.append(
                    CargoUpdateEntry(
                        name=m.group(2),
                        old_version=m.group(3),
                        new_version=m.group(4),
                        kind="updating",
                    )
                )
        elif m := _CARGO_UNCHANGED_RE.match(line):
            entries.append(
                CargoUpdateEntry(
                    name=m.group(1),
                    old_version=m.group(2),
                    new_version=m.group(3),
                    kind="unchanged_behind",
                )
            )
        elif m := _CARGO_ADD_REMOVE_RE.match(line):
            verb, name, ver = m.group(1), m.group(2), m.group(3)
            if verb == "Adding":
                entries.append(
                    CargoUpdateEntry(name=name, old_version="", new_version=ver, kind="adding")
                )
            else:
                entries.append(
                    CargoUpdateEntry(name=name, old_version=ver, new_version="", kind="removing")
                )
    return entries


def _extract_pixi_req(spec: object) -> str:
    if isinstance(spec, str):
        return spec
    if isinstance(spec, dict):
        ver = cast(dict[str, object], spec).get("version")
        if isinstance(ver, str):
            return ver
        return json.dumps(spec, sort_keys=True)
    return str(spec)


def parse_pixi_manifest(pixi_toml: Path) -> list[PixiManifestDep]:
    """Parse direct Conda and PyPI dependencies from ``pixi.toml``."""
    data = tomllib.loads(pixi_toml.read_text(encoding="utf-8"))
    deps: list[PixiManifestDep] = []

    def _collect(tbl: object, feature: str, kind: PixiDepKind) -> None:
        if not isinstance(tbl, dict):
            return
        for raw_name, spec in cast(dict[str, object], tbl).items():
            name = normalize_pypi_name(raw_name) if kind == "pypi" else raw_name
            deps.append(
                PixiManifestDep(
                    name=name,
                    requirement=_extract_pixi_req(spec),
                    feature=feature,
                    kind=kind,
                )
            )

    _collect(data.get("dependencies"), "default", "conda")
    _collect(data.get("pypi-dependencies"), "default", "pypi")

    features = data.get("feature")
    if isinstance(features, dict):
        for feat_name, feat_tbl in cast(dict[str, object], features).items():
            if isinstance(feat_tbl, dict):
                ft = cast(dict[str, object], feat_tbl)
                _collect(ft.get("dependencies"), feat_name, "conda")
                _collect(ft.get("pypi-dependencies"), feat_name, "pypi")

    return deps


_PIXI_LOCK_PYPI_RE = re.compile(
    r"^- pypi:\s*\S+\s*\n\s+name:\s+['\"]?([^'\"\s]+)['\"]?\s*\n\s+version:\s+['\"]?([^'\"\s]+)['\"]?",
    re.MULTILINE,
)


def parse_pixi_lock_pypi(lock_path: Path) -> dict[str, list[str]]:
    """Parse locked PyPI package versions from ``pixi.lock`` (stripping YAML quotes)."""
    text = lock_path.read_text(encoding="utf-8")
    locked: dict[str, set[str]] = {}
    for match in _PIXI_LOCK_PYPI_RE.finditer(text):
        pkg = normalize_pypi_name(match.group(1))
        ver = match.group(2).strip("'\"")
        locked.setdefault(pkg, set()).add(ver)
    return {k: sorted(v) for k, v in sorted(locked.items())}


_PIXI_ENV_RE = re.compile(r"^Environment:\s+(\S+)\s*$")
_PIXI_PLAT_RE = re.compile(r"^Platform:\s+([^:\s]+):(\S+)\s*$")
_PIXI_LINE_RE = re.compile(
    r"^\s*([~+-])\s+\((pypi|conda)\)\s+(\S+)\s+(\S+)(?:.*?->\s+(\S+))?"
)


def parse_pixi_dry_run(output: str) -> list[PixiUpdateEntry]:
    """Parse ``pixi update --dry-run`` output across environments and platforms."""
    entries: list[PixiUpdateEntry] = []
    cur_env = "default"
    cur_platform = ""

    for line in output.splitlines():
        if env_m := _PIXI_ENV_RE.match(line):
            cur_env = env_m.group(1)
            cur_platform = ""
        elif plat_m := _PIXI_PLAT_RE.match(line):
            cur_env = plat_m.group(1)
            cur_platform = plat_m.group(2)
        elif item_m := _PIXI_LINE_RE.match(line):
            action = cast(PixiAction, item_m.group(1))
            kind = cast(PixiDepKind, item_m.group(2))
            name = normalize_pypi_name(item_m.group(3)) if kind == "pypi" else item_m.group(3)
            old_ver = item_m.group(4).strip("'\"")
            new_ver = (item_m.group(5) or "").strip("'\"")
            entries.append(
                PixiUpdateEntry(
                    env=cur_env,
                    platform=cur_platform,
                    kind=kind,
                    action=action,
                    name=name,
                    old_version=old_ver,
                    new_version=new_ver,
                )
            )

    return entries


def run_cargo_dry_run(repo_root: Path) -> list[CargoUpdateEntry]:
    """Execute ``cargo update --dry-run --verbose`` and parse its output."""
    proc = subprocess.run(
        ["cargo", "update", "--dry-run", "--verbose"],
        cwd=repo_root,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=120,
        check=False,
    )
    combined = f"{proc.stdout}\n{proc.stderr}"
    if proc.returncode != 0:
        raise RuntimeError(f"cargo update --dry-run failed ({proc.returncode}): {combined.strip()}")
    return parse_cargo_dry_run(combined)


def run_pixi_dry_run(repo_root: Path) -> list[PixiUpdateEntry]:
    """Execute ``pixi update --dry-run`` and parse its output."""
    proc = subprocess.run(
        ["pixi", "update", "--dry-run"],
        cwd=repo_root,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=180,
        check=False,
    )
    combined = f"{proc.stdout}\n{proc.stderr}"
    if proc.returncode != 0:
        raise RuntimeError(f"pixi update --dry-run failed ({proc.returncode}): {combined.strip()}")
    return parse_pixi_dry_run(combined)


def fetch_pypi_latest(client: httpx.Client, packages: list[str]) -> dict[str, str]:
    """Fetch latest release version strings from PyPI JSON API."""
    latest: dict[str, str] = {}
    for pkg in sorted(set(packages)):
        try:
            resp = client.get(f"https://pypi.org/pypi/{pkg}/json", timeout=15.0)
            resp.raise_for_status()
            payload = cast(dict[str, object], resp.json())
            info = cast(dict[str, object], payload.get("info", {}))
            ver = info.get("version")
            latest[pkg] = ver if isinstance(ver, str) else "error: missing version"
        except httpx.HTTPError as exc:
            latest[pkg] = f"error: {exc}"
    return latest


def _parse_osv_vuln_detail(detail: dict[str, object]) -> tuple[list[str], list[str], str, bool]:
    aliases_raw = detail.get("aliases", [])
    aliases = [a for a in aliases_raw if isinstance(a, str)] if isinstance(aliases_raw, list) else []
    summary_raw = detail.get("summary", "")
    summary = summary_raw.strip() if isinstance(summary_raw, str) else ""

    fixed: set[str] = set()
    affected = detail.get("affected", [])
    if isinstance(affected, list):
        for aff_obj in affected:
            if not isinstance(aff_obj, dict):
                continue
            ranges = aff_obj.get("ranges", [])
            if not isinstance(ranges, list):
                continue
            for rng_obj in ranges:
                if not isinstance(rng_obj, dict):
                    continue
                events = rng_obj.get("events", [])
                if not isinstance(events, list):
                    continue
                for ev_obj in events:
                    if isinstance(ev_obj, dict) and isinstance(ev_obj.get("fixed"), str):
                        fixed.add(cast(str, ev_obj["fixed"]))

    db_spec = detail.get("database_specific", {})
    informational = (
        cast(dict[str, object], db_spec).get("informational")
        if isinstance(db_spec, dict)
        else None
    )
    summary_lc = summary.lower()
    is_unmaintained = (
        informational == "unmaintained"
        or "is unmaintained" in summary_lc
        or "no longer maintained" in summary_lc
    )
    return aliases, sorted(fixed), summary, is_unmaintained


def query_osv(
    client: httpx.Client,
    items: list[tuple[str, str]],
    ecosystem: OsvEcosystem,
    *,
    reverse_cargo_edges: dict[tuple[str, str], list[tuple[str, str]]] | None = None,
    direct_cargo_names: set[str] | None = None,
) -> list[OsvAdvisory]:
    """Batch-query OSV for package/version advisories and fetch details per unique ID."""
    hits: list[tuple[str, str, str]] = []
    batch_size = 200
    for start in range(0, len(items), batch_size):
        chunk = items[start : start + batch_size]
        payload = {
            "queries": [
                {"package": {"name": pkg, "ecosystem": ecosystem}, "version": ver}
                for pkg, ver in chunk
            ]
        }
        resp = client.post("https://api.osv.dev/v1/querybatch", json=payload, timeout=30.0)
        resp.raise_for_status()
        parsed = cast(_OsvBatchResponse, resp.json())
        results = parsed.get("results", [])
        for (pkg, ver), res in zip(chunk, results, strict=False):
            for vuln in res.get("vulns", []):
                vid = vuln.get("id")
                if vid:
                    hits.append((pkg, ver, vid))

    details_cache: dict[str, tuple[list[str], list[str], str, bool]] = {}
    advisories: list[OsvAdvisory] = []
    for pkg, ver, vid in hits:
        if vid not in details_cache:
            v_resp = client.get(f"https://api.osv.dev/v1/vulns/{vid}", timeout=20.0)
            v_resp.raise_for_status()
            details_cache[vid] = _parse_osv_vuln_detail(cast(dict[str, object], v_resp.json()))
        aliases, fixed, summary, is_unmaintained = details_cache[vid]
        via_roots: list[str] = []
        if ecosystem == "crates.io" and reverse_cargo_edges is not None and direct_cargo_names is not None:
            via_roots = trace_direct_cargo_roots(pkg, ver, reverse_cargo_edges, direct_cargo_names)
        advisories.append(
            OsvAdvisory(
                ecosystem=ecosystem,
                package=pkg,
                version=ver,
                advisory_id=vid,
                aliases=aliases,
                fixed_versions=fixed,
                summary=summary,
                is_unmaintained=is_unmaintained,
                via_direct_deps=via_roots,
            )
        )

    return advisories


def run_audit(repo_root: Path, *, skip_network: bool = False) -> AuditReport:
    """Run the full Rust + Python dependency and OSV CVE audit."""
    cargo_manifest_deps = parse_cargo_manifests(repo_root)
    cargo_locked, reverse_edges = parse_cargo_lock(repo_root / "Cargo.lock")
    pixi_manifest_deps = parse_pixi_manifest(repo_root / "pixi.toml")
    pixi_locked_pypi = parse_pixi_lock_pypi(repo_root / "pixi.lock")

    errors: list[str] = []
    cargo_updates: list[CargoUpdateEntry] = []
    pixi_updates: list[PixiUpdateEntry] = []
    pypi_latest: dict[str, str] = {}
    advisories: list[OsvAdvisory] = []

    if not skip_network:
        try:
            cargo_updates = run_cargo_dry_run(repo_root)
        except (RuntimeError, subprocess.SubprocessError, OSError) as exc:
            errors.append(f"Cargo dry-run failed: {exc}")

        try:
            pixi_updates = run_pixi_dry_run(repo_root)
        except (RuntimeError, subprocess.SubprocessError, OSError) as exc:
            errors.append(f"Pixi dry-run failed: {exc}")

        direct_pypi_names = [d.name for d in pixi_manifest_deps if d.kind == "pypi"]
        direct_cargo_names = {d.name for d in cargo_manifest_deps}
        cargo_pairs = sorted((n, v) for n, vs in cargo_locked.items() for v in vs)
        pypi_pairs = sorted((n, v) for n, vs in pixi_locked_pypi.items() for v in vs)

        with httpx.Client(follow_redirects=True) as client:
            pypi_latest = fetch_pypi_latest(client, direct_pypi_names)
            try:
                advisories.extend(
                    query_osv(
                        client,
                        cargo_pairs,
                        "crates.io",
                        reverse_cargo_edges=reverse_edges,
                        direct_cargo_names=direct_cargo_names,
                    )
                )
            except httpx.HTTPError as exc:
                errors.append(f"OSV crates.io query failed: {exc}")

            try:
                advisories.extend(query_osv(client, pypi_pairs, "PyPI"))
            except httpx.HTTPError as exc:
                errors.append(f"OSV PyPI query failed: {exc}")

    return AuditReport(
        generated_at_utc=datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ"),
        repo_root=str(repo_root),
        cargo_manifest_deps=cargo_manifest_deps,
        cargo_updates=cargo_updates,
        pixi_manifest_deps=pixi_manifest_deps,
        pixi_locked_pypi=pixi_locked_pypi,
        pypi_latest=pypi_latest,
        pixi_updates=pixi_updates,
        advisories=advisories,
        errors=errors,
    )


def main(argv: list[str] | None = None) -> int:
    """CLI entrypoint for Satya dependency and CVE auditing."""
    parser = argparse.ArgumentParser(
        description="Audit Satya Rust (Cargo) and Python (Pixi/PyPI) dependencies for updates and OSV CVEs."
    )
    parser.add_argument(
        "--repo-root",
        type=Path,
        default=Path(__file__).resolve().parents[2],
        help="Repository root containing Cargo.toml and pixi.toml.",
    )
    parser.add_argument(
        "--json",
        action="store_true",
        help="Output the audit report as JSON instead of Markdown.",
    )
    parser.add_argument(
        "--out",
        type=Path,
        default=None,
        help="Optional path to write the rendered report (UTF-8, LF).",
    )
    parser.add_argument(
        "--fail-on-vuln",
        action="store_true",
        help="Exit with code 2 if any active (non-unmaintained) OSV advisory is detected.",
    )
    parser.add_argument(
        "--skip-network",
        action="store_true",
        help="Skip Cargo/Pixi dry-runs, PyPI lookups, and OSV queries (manifest/lockfile only).",
    )
    args = parser.parse_args(argv)

    report = run_audit(args.repo_root.resolve(), skip_network=args.skip_network)
    rendered = json.dumps(report.to_dict(), indent=2) if args.json else report.to_markdown()

    if args.out is not None:
        args.out.write_text(rendered + "\n", encoding="utf-8", newline="\n")

    print(rendered)

    if args.fail_on_vuln and report.active_advisories:
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
