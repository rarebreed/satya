"""Cross-platform extension binary locator and lazy sync helper for ``satya_py`` Option B crates."""

from __future__ import annotations

from collections.abc import Mapping
import importlib
from pathlib import Path
import shutil
import sys
from types import MappingProxyType, ModuleType
from typing import Final

_BUILD_PROFILES: Final[tuple[str, ...]] = ("release", "debug")

EXTENSION_SPECS: Final[Mapping[str, str]] = MappingProxyType(
    {
        "_core": "satya_py_core",
        "_rules_book": "satya_py_rules_book",
        "_maps": "satya_py_maps",
        "_campaign": "satya_py_campaign",
    }
)


def _compiled_lib_filenames(rust_lib_name: str, ext_name: str) -> tuple[str, str]:
    if sys.platform == "win32":
        return f"{rust_lib_name}.dll", f"{ext_name}.pyd"
    if sys.platform == "darwin":
        return f"lib{rust_lib_name}.dylib", f"{ext_name}.so"
    return f"lib{rust_lib_name}.so", f"{ext_name}.so"


def _sync_extension_if_newer(pkg_dir: Path, repo_root: Path, ext_name: str) -> None:
    rust_lib_name = EXTENSION_SPECS.get(ext_name)
    if rust_lib_name is None:
        raise ValueError(f"Unknown satya_py native extension '{ext_name}'")
    src_filename, dst_filename = _compiled_lib_filenames(rust_lib_name, ext_name)
    dst_path = pkg_dir / dst_filename
    candidates = [repo_root / "target" / profile / src_filename for profile in _BUILD_PROFILES]
    existing = [p for p in candidates if p.exists()]
    if not existing:
        return
    newest = max(existing, key=lambda p: p.stat().st_mtime)
    if not dst_path.exists() or newest.stat().st_mtime > dst_path.stat().st_mtime:
        try:
            shutil.copy2(newest, dst_path)
        except OSError:
            # Another live server may hold an exclusive lock on an extension binary under Windows.
            pass


def ensure_extension_loaded(ext_name: str) -> ModuleType:
    """Ensure ``satya_py.<ext_name>`` is synchronized from ``target/`` and return the module."""
    pkg_dir = Path(__file__).resolve().parent
    repo_root = pkg_dir.parent.parent
    _sync_extension_if_newer(pkg_dir, repo_root, ext_name)
    return importlib.import_module(f"satya_py.{ext_name}")


def ensure_all_extensions_loaded() -> dict[str, ModuleType]:
    """Synchronize and load all 4 compiled Option B extensions."""
    return {ext_name: ensure_extension_loaded(ext_name) for ext_name in EXTENSION_SPECS}


def ensure_native_loaded() -> ModuleType:
    """Backward-compatible helper returning ``satya_py._core``."""
    return ensure_extension_loaded("_core")


def sync_all_extensions() -> None:
    """Synchronize all 4 compiled Option B extensions and best-effort prune legacy `_native.pyd`."""
    pkg_dir = Path(__file__).resolve().parent
    repo_root = pkg_dir.parent.parent
    for stale in (pkg_dir.parent / "satya_py.pyd", pkg_dir / "_native.pyd"):
        try:
            stale.unlink(missing_ok=True)
        except OSError:
            pass
    for ext_name in EXTENSION_SPECS:
        _sync_extension_if_newer(pkg_dir, repo_root, ext_name)


if __name__ == "__main__":
    sync_all_extensions()
