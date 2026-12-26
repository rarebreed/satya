"""Pytest fixtures for isolated Playwright grey-box E2E tests against `satya-server`."""

from __future__ import annotations

import re
import subprocess
import sys
from collections.abc import Callable, Generator
from pathlib import Path

import pytest
from playwright.sync_api import Browser, sync_playwright

REPO_ROOT = Path(__file__).resolve().parent.parent
if str(REPO_ROOT) not in sys.path:
    sys.path.insert(0, str(REPO_ROOT))

from e2e.helpers import SatyaClient, SatyaServerHandle  # noqa: E402
from satya_ml.playwright_harness import (  # noqa: E402
    build_isolated_server_env,
    free_tcp_port,
    launch_chromium_browser,
    resolve_server_binary,
    stop_server_process,
    wait_for_server_health,
    write_isolated_storage_config,
)


@pytest.fixture(scope="session")
def satya_server_binary() -> Path:
    """Ensures `target/e2e/satya-server` exists, building it offline if missing."""
    try:
        return resolve_server_binary(REPO_ROOT, allow_debug_release_fallback=False)
    except FileNotFoundError:
        exe_name = "satya-server.exe" if sys.platform == "win32" else "satya-server"
        subprocess.run(
            [
                "cargo",
                "build",
                "--offline",
                "--profile",
                "e2e",
                "-p",
                "satya-signaling",
                "--bin",
                "satya-server",
            ],
            cwd=REPO_ROOT,
            check=True,
        )
        return REPO_ROOT / "target" / "e2e" / exe_name


@pytest.fixture(scope="session")
def pkg_e2e_dir() -> Path:
    """Validates that the `e2e-hooks` Wasm bundle was compiled into `pkg-e2e/`."""
    pkg_dir = REPO_ROOT / "pkg-e2e"
    js_entry = pkg_dir / "satya_web.js"
    assert js_entry.exists(), (
        f"Missing {js_entry}. Build the e2e Wasm bundle first via: "
        "pixi run -e e2e build-wasm-e2e"
    )
    return pkg_dir


@pytest.fixture(scope="session")
def browser() -> Generator[Browser, None, None]:
    """Launches headless Chromium configured for software WebGPU and fake WebRTC media."""
    with sync_playwright() as pw:
        br = launch_chromium_browser(pw)
        try:
            yield br
        finally:
            br.close()


@pytest.fixture
def satya_server(
    tmp_path: Path,
    satya_server_binary: Path,
    pkg_e2e_dir: Path,
) -> Generator[SatyaServerHandle, None, None]:
    """Starts an isolated `satya-server` on an ephemeral port backed by `tmp_path`."""
    port = free_tcp_port()
    cfg_path, db_path = write_isolated_storage_config(REPO_ROOT, tmp_path)
    base_url = f"http://127.0.0.1:{port}"

    env = build_isolated_server_env(
        port=port,
        tmp_path=tmp_path,
        cfg_path=cfg_path,
        pkg_dir=pkg_e2e_dir,
    )

    log_path = tmp_path / "satya-server.log"
    with log_path.open("w", encoding="utf-8") as log_file:
        proc = subprocess.Popen(
            [str(satya_server_binary)],
            cwd=REPO_ROOT,
            env=env,
            stdout=log_file,
            stderr=subprocess.STDOUT,
        )
        try:
            wait_for_server_health(
                base_url=base_url,
                proc=proc,
                log_path=log_path,
                timeout_sec=15.0,
            )

            yield SatyaServerHandle(
                base_url=base_url,
                db_path=db_path,
                data_dir=tmp_path,
                port=port,
            )
        finally:
            stop_server_process(proc)


@pytest.hookimpl(hookwrapper=True, tryfirst=True)
def pytest_runtest_makereport(item: pytest.Item, call: pytest.CallInfo[object]) -> Generator[None, None, None]:
    """Attaches test phase outcomes to `item` so client teardown saves failure traces."""
    outcome = yield
    rep = outcome.get_result()
    setattr(item, f"rep_{rep.when}", rep)


@pytest.fixture
def make_client(
    request: pytest.FixtureRequest,
    browser: Browser,
    satya_server: SatyaServerHandle,
) -> Generator[Callable[[str], SatyaClient], None, None]:
    """Factory creating isolated Playwright browser contexts with tracing on failure."""
    clients: list[SatyaClient] = []

    def _factory(label: str = "user") -> SatyaClient:
        ctx = browser.new_context(viewport={"width": 1440, "height": 900})
        ctx.tracing.start(screenshots=True, snapshots=True, sources=False)
        client = SatyaClient.attach(label=label, context=ctx, base_url=satya_server.base_url)
        client.goto_app()
        clients.append(client)
        return client

    try:
        yield _factory
    finally:
        rep_call = getattr(request.node, "rep_call", None)
        failed = bool(rep_call and rep_call.failed)
        results_dir = REPO_ROOT / "e2e" / "test-results"
        if failed:
            results_dir.mkdir(parents=True, exist_ok=True)
        safe_node = re.sub(r"[^A-Za-z0-9_.-]+", "_", request.node.name)
        for client in clients:
            try:
                if failed:
                    trace_path = results_dir / f"{safe_node}-{client.label}-trace.zip"
                    client.context.tracing.stop(path=str(trace_path))
                else:
                    client.context.tracing.stop()
            finally:
                client.context.close()
