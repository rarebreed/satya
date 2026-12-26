"""Shared Playwright + isolated `satya-server` launch utilities for E2E tests and manual screenshots."""

from __future__ import annotations

import os
from pathlib import Path
import re
import socket
import subprocess
import time
from typing import Any, Final

import httpx

CHROMIUM_HEADLESS_ARGS: Final[list[str]] = [
    "--enable-unsafe-webgpu",
    "--use-angle=swiftshader",
    "--use-fake-device-for-media-stream",
    "--use-fake-ui-for-media-stream",
]


def free_tcp_port() -> int:
    """Reserve and return an available ephemeral localhost TCP port."""
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
        sock.bind(("127.0.0.1", 0))
        return int(sock.getsockname()[1])


def write_isolated_storage_config(repo_root: Path, tmp_path: Path) -> tuple[Path, Path]:
    """Copy `config/storage.toml` with isolated SQLite DB and bootstrap GM/admin inside `tmp_path`."""
    src_cfg = (repo_root / "config" / "storage.toml").read_text(encoding="utf-8")
    db_path = tmp_path / "data" / "auth" / "users.db"
    db_path.parent.mkdir(parents=True, exist_ok=True)
    db_url = f"sqlite://{db_path.as_posix()}?mode=rwc"

    rewritten = re.sub(
        r'^database_url\s*=\s*".*"$',
        f'database_url = "{db_url}"',
        src_cfg,
        flags=re.MULTILINE,
    )
    rewritten = re.sub(
        r'^bootstrap_admins\s*=\s*\[.*\]$',
        'bootstrap_admins = ["e2e_gm"]',
        rewritten,
        flags=re.MULTILINE,
    )
    rewritten = re.sub(
        r'^bootstrap_gms\s*=\s*\[.*\]$',
        'bootstrap_gms = ["e2e_gm"]',
        rewritten,
        flags=re.MULTILINE,
    )
    cfg_path = tmp_path / "storage.toml"
    cfg_path.write_text(rewritten, encoding="utf-8")
    return cfg_path, db_path


def resolve_server_binary(
    repo_root: Path,
    *,
    allow_debug_release_fallback: bool = False,
) -> Path:
    """Locate compiled `satya-server` binary (honoring `SATYA_E2E_SERVER_BIN`)."""
    override = os.environ.get("SATYA_E2E_SERVER_BIN", "").strip()
    if override:
        path = Path(override)
        if path.is_file():
            return path
        raise FileNotFoundError(f"SATYA_E2E_SERVER_BIN not found at {path}")

    exe_name = "satya-server.exe" if os.name == "nt" else "satya-server"
    candidates = [repo_root / "target" / "e2e" / exe_name]
    if allow_debug_release_fallback:
        candidates.extend(
            [
                repo_root / "target" / "debug" / exe_name,
                repo_root / "target" / "release" / exe_name,
            ]
        )
    for candidate in candidates:
        if candidate.is_file():
            return candidate
    raise FileNotFoundError(
        "No compiled satya-server binary found. Run `pixi run -e e2e build-server-e2e` first."
    )


def build_isolated_server_env(
    *,
    port: int,
    tmp_path: Path,
    cfg_path: Path,
    pkg_dir: Path,
) -> dict[str, str]:
    """Construct environment mapping for an isolated `satya-server` subprocess."""
    env = os.environ.copy()
    env.update(
        {
            "PORT": str(port),
            "SATYA_HOST": "127.0.0.1",
            "SATYA_DATA_DIR": str(tmp_path),
            "SATYA_STORAGE_CONFIG": str(cfg_path),
            "SATYA_PKG_DIR": str(pkg_dir),
            "RUST_LOG": "warn,satya_signaling=info",
        }
    )
    return env


def wait_for_server_health(
    *,
    base_url: str,
    proc: subprocess.Popen[Any],
    log_path: Path,
    timeout_sec: float = 15.0,
) -> None:
    """Poll `GET /api/rules` until `satya-server` answers HTTP 200 or raise on exit/timeout."""
    deadline = time.monotonic() + timeout_sec
    while time.monotonic() < deadline:
        if proc.poll() is not None:
            raise RuntimeError(
                f"satya-server exited early ({proc.returncode}):\n"
                f"{log_path.read_text(encoding='utf-8', errors='replace')}"
            )
        try:
            resp = httpx.get(f"{base_url}/api/rules", timeout=1.0)
            if resp.status_code == 200:
                return
        except httpx.HTTPError:
            pass
        time.sleep(0.1)
    raise RuntimeError(
        f"Timed out waiting for satya-server at {base_url}:\n"
        f"{log_path.read_text(encoding='utf-8', errors='replace')}"
    )


def launch_chromium_browser(pw: Any) -> Any:
    """Launch headless Chromium with SwiftShader WebGPU and fake WebRTC media."""
    return pw.chromium.launch(headless=True, args=CHROMIUM_HEADLESS_ARGS)


def stop_server_process(proc: subprocess.Popen[Any]) -> None:
    """Terminate a spawned `satya-server` process cleanly, killing on timeout."""
    proc.terminate()
    try:
        proc.wait(timeout=5.0)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait(timeout=5.0)
