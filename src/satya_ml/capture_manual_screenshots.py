"""Headless Playwright screenshot capture for the Satya User Manuals (`docs/assets/manuals/`)."""

from __future__ import annotations

import os
from pathlib import Path
import re
import socket
import subprocess
import tempfile
import time
from typing import Any

import httpx
import importlib


def _repo_root() -> Path:
    return Path(__file__).resolve().parent.parent.parent


def _free_tcp_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
        sock.bind(("127.0.0.1", 0))
        return int(sock.getsockname()[1])


def _write_isolated_storage_config(repo_root: Path, tmp_path: Path) -> Path:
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
    return cfg_path


def _resolve_server_binary(repo_root: Path) -> Path:
    override = os.environ.get("SATYA_E2E_SERVER_BIN", "").strip()
    if override:
        path = Path(override)
        if path.is_file():
            return path
    exe_name = "satya-server.exe" if os.name == "nt" else "satya-server"
    for candidate in (
        repo_root / "target" / "e2e" / exe_name,
        repo_root / "target" / "debug" / exe_name,
        repo_root / "target" / "release" / exe_name,
    ):
        if candidate.is_file():
            return candidate
    raise FileNotFoundError(
        "No compiled satya-server binary found. Run `pixi run -e e2e build-server-e2e` first."
    )


def _resolve_pkg_dir(repo_root: Path) -> Path:
    candidates = [
        c for c in (repo_root / "pkg", repo_root / "pkg-e2e")
        if (c / "satya_web.js").is_file()
    ]
    if not candidates:
        raise FileNotFoundError(
            "No compiled Wasm bundle found in pkg/ or pkg-e2e/. Run `pixi run build-wasm` first."
        )
    return max(candidates, key=lambda c: (c / "satya_web.js").stat().st_mtime)


def _wait_for_wasm_ready(page: Any) -> None:
    page.wait_for_function(
        """() => {
            if (window.__satyaWasmReady === true) return true;
            return typeof window.satyaSelectNotebookTab === 'function'
                && typeof window.satyaLogin === 'function';
        }""",
        timeout=20_000,
    )


def _capture_locator_png(locator: Any, out_path: Path) -> None:
    locator.scroll_into_view_if_needed(timeout=5_000)
    locator.screenshot(path=str(out_path))


def capture_all_manual_screenshots(output_dir: Path | None = None) -> list[Path]:
    """Launch an isolated `satya-server` and capture all 19 manual screenshots."""
    playwright_sync_api = importlib.import_module("playwright.sync_api")
    sync_playwright = playwright_sync_api.sync_playwright

    repo_root = _repo_root()
    out_dir = output_dir or (repo_root / "docs" / "assets" / "manuals")
    out_dir.mkdir(parents=True, exist_ok=True)

    server_bin = _resolve_server_binary(repo_root)
    pkg_dir = _resolve_pkg_dir(repo_root)

    with tempfile.TemporaryDirectory(prefix="satya-manuals-") as tmp_str:
        tmp_path = Path(tmp_str)
        cfg_path = _write_isolated_storage_config(repo_root, tmp_path)
        port = _free_tcp_port()
        base_url = f"http://127.0.0.1:{port}"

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

        log_path = tmp_path / "satya-server.log"
        saved: list[Path] = []

        with log_path.open("w", encoding="utf-8") as log_file:
            proc = subprocess.Popen(
                [str(server_bin)],
                cwd=repo_root,
                env=env,
                stdout=log_file,
                stderr=subprocess.STDOUT,
            )
            try:
                deadline = time.monotonic() + 20.0
                ready = False
                while time.monotonic() < deadline:
                    if proc.poll() is not None:
                        raise RuntimeError(
                            f"satya-server exited early ({proc.returncode}):\n"
                            f"{log_path.read_text(encoding='utf-8', errors='replace')}"
                        )
                    try:
                        resp = httpx.get(f"{base_url}/api/rules", timeout=1.0)
                        if resp.status_code == 200:
                            ready = True
                            break
                    except httpx.HTTPError:
                        pass
                    time.sleep(0.1)

                if not ready:
                    raise RuntimeError(
                        f"Timed out waiting for satya-server at {base_url}"
                    )

                with sync_playwright() as pw:
                    browser = pw.chromium.launch(
                        headless=True,
                        args=[
                            "--enable-unsafe-webgpu",
                            "--use-angle=swiftshader",
                            "--use-fake-device-for-media-stream",
                            "--use-fake-ui-for-media-stream",
                        ],
                    )
                    try:
                        context = browser.new_context(
                            viewport={"width": 1440, "height": 900},
                            device_scale_factor=1,
                        )
                        page = context.new_page()
                        page.goto(base_url, wait_until="domcontentloaded")
                        _wait_for_wasm_ready(page)
                        page.wait_for_timeout(400)

                        # 1. Auth & Login card
                        p = out_dir / "01_auth_and_login.png"
                        _capture_locator_png(page.locator("#auth-card"), p)
                        saved.append(p)

                        # Register admin/GM user and enter lobby
                        page.locator("#auth-username").fill("e2e_gm")
                        page.locator("#auth-password").fill("ManualCapturePass!2035")
                        page.locator("#auth-display-name").fill("Elena Ward (Solo Co-GM)")
                        page.locator('#auth-card button:has-text("Register New Account")').click()
                        page.locator("#session-card").wait_for(state="visible", timeout=15_000)

                        # 2. Lobby Create Campaign & Session Step 3
                        page.locator('#campaign-list-pane button:has-text("+ Create New Campaign")').click()
                        page.locator("#lobby-step-2").wait_for(state="visible", timeout=10_000)
                        page.locator("#campaign-title-input").fill("St. Jude Cold Storage")
                        page.locator("#campaign-desc-input").fill(
                            "Arc 1 grounded 2035 investigation in Satya: Awakened."
                        )
                        page.locator("#btn-create-campaign-and-session").click()
                        page.locator("#lobby-step-3").wait_for(state="visible", timeout=10_000)

                        page.locator("#session-title-input").fill("Ep. 1: Sub-Basement Sweep")
                        page.locator("#session-password-input").fill("st-jude-2035")
                        page.locator("#session-mode-select").select_option("TTRPG_SOLO_AI_GM")
                        page.locator("#session-role-select").select_option("SOLO_GM")
                        details = page.locator("#lobby-advanced-details")
                        if details.get_attribute("open") is None:
                            details.locator("summary").click()
                        page.locator("#session-id-input").fill("st-jude-ep1")
                        page.wait_for_timeout(250)

                        p = out_dir / "02_lobby_create_session.png"
                        _capture_locator_png(page.locator("#session-card"), p)
                        saved.append(p)

                        # Submit session and enter active workspace
                        page.locator("#btn-lobby-create-submit").click()
                        page.locator("#workspace-panel").wait_for(state="visible", timeout=15_000)
                        page.wait_for_timeout(600)

                        # Populate a procedural tactical map for the overview & map shots
                        page.evaluate("() => window.satyaGenerateProceduralMap()")
                        page.wait_for_timeout(900)

                        # 3. Full 3-column workspace overview
                        p = out_dir / "03_workspace_overview.png"
                        page.screenshot(path=str(p))
                        saved.append(p)

                        # 4. Hamburger Menu + Settings (Appearance & BYOK)
                        page.locator("#btn-hamburger-menu").click()
                        page.locator("#hamburger-menu-dropdown").wait_for(state="visible", timeout=5_000)
                        page.locator("#btn-menu-toggle-settings").click()
                        page.locator("#menu-settings-panel").wait_for(state="visible", timeout=5_000)
                        page.locator("#btn-menu-toggle-appearance-settings").click()
                        page.locator("#btn-menu-toggle-ai-gm-settings").click()
                        page.evaluate(
                            """() => {
                                const dd = document.getElementById('hamburger-menu-dropdown');
                                if (dd) {
                                    dd.dataset.prevMaxH = dd.style.maxHeight || '';
                                    dd.style.maxHeight = 'none';
                                }
                            }"""
                        )
                        page.wait_for_timeout(250)

                        p = out_dir / "04_settings_appearance_and_byok.png"
                        _capture_locator_png(page.locator("#menu-settings-panel"), p)
                        saved.append(p)

                        # Enable Advanced Task Roller Controls and close menu
                        page.locator("#btn-menu-toggle-advanced-settings").click()
                        adv_cb = page.locator("#menu-advanced-roller-controls")
                        if not adv_cb.is_checked():
                            adv_cb.click()
                        page.evaluate(
                            """() => {
                                const dd = document.getElementById('hamburger-menu-dropdown');
                                if (dd) dd.style.maxHeight = dd.dataset.prevMaxH || '';
                            }"""
                        )
                        page.locator("#btn-hamburger-menu").click()
                        page.wait_for_timeout(200)

                        # 5. Session Chat (Mixed IC + OOC callout + /roll in a clean TTRPG room without offline AI GM error banners)
                        page.locator("#btn-open-campaigns-modal").click()
                        page.locator("#session-card").wait_for(state="visible", timeout=10_000)
                        page.evaluate(
                            """() => {
                                window.satyaSelectLobbySession('new', '');
                            }"""
                        )
                        page.locator("#lobby-step-3").wait_for(state="visible", timeout=10_000)
                        page.locator("#session-title-input").fill("Table Chat Demo")
                        page.locator("#session-password-input").fill("st-jude-2035")
                        page.locator("#session-mode-select").select_option("TTRPG")
                        page.locator("#session-role-select").select_option("GM")
                        page.locator("#btn-lobby-create-submit").click()
                        page.wait_for_timeout(500)

                        page.locator("#chat-input").fill(
                            "I slide behind the concrete pillar and check the stairwell lock.\n\n"
                            "> [!OOC] Does hard cover give me a defensive bonus here?"
                        )
                        page.locator('#chat-card button:has-text("Send")').click()
                        page.wait_for_timeout(250)
                        page.locator("#chat-input").fill("/roll 4d10|>hi(3)")
                        page.locator('#chat-card button:has-text("Send")').click()
                        page.wait_for_timeout(350)

                        p = out_dir / "05_session_chat_mixed_ic_ooc.png"
                        _capture_locator_png(page.locator("#chat-card"), p)
                        saved.append(p)

                        # Rejoin st-jude-ep1 Solo Co-GM session for the remaining captures
                        page.evaluate("() => window.satyaResumeSelectedSession('st-jude-ep1', true)")
                        page.wait_for_timeout(600)

                        # 6. Task Resolution & Action Pool Drawer (uncapped height so Triad + Roll button show cleanly)
                        page.evaluate(
                            """() => {
                                const sel = document.getElementById('ttrpg-action-technique');
                                if (sel && sel.options.length > 1) {
                                    sel.selectedIndex = 1;
                                    window.satyaOnDrawerTechniqueChange();
                                }
                                const d = document.getElementById('ttrpg-drawer');
                                if (d) {
                                    d.dataset.prevMaxH = d.style.maxHeight || '';
                                    d.style.maxHeight = 'none';
                                    d.style.overflow = 'visible';
                                }
                            }"""
                        )
                        page.wait_for_timeout(250)
                        p = out_dir / "06_task_roller_triad.png"
                        _capture_locator_png(page.locator("#ttrpg-drawer"), p)
                        saved.append(p)
                        page.evaluate(
                            """() => {
                                const d = document.getElementById('ttrpg-drawer');
                                if (d) {
                                    d.style.maxHeight = d.dataset.prevMaxH || '';
                                    d.style.overflow = '';
                                }
                            }"""
                        )

                        # 7. Web Cams & Roster
                        page.locator('#webrtc-card button:has-text("Enable Cam/Mic")').click()
                        page.wait_for_timeout(600)
                        page.locator('#webrtc-card button:has-text("Log VAD Turn")').click()
                        page.wait_for_timeout(250)
                        p = out_dir / "07_webcams_and_roster.png"
                        _capture_locator_png(page.locator("#webrtc-card"), p)
                        saved.append(p)

                        # 8. Maps Tab (3D Diorama)
                        page.evaluate("() => window.satyaSelectNotebookTab('maps')")
                        page.wait_for_timeout(600)
                        p = out_dir / "08_tab_maps_3d_diorama.png"
                        _capture_locator_png(page.locator("#tabletop-canvas-card"), p)
                        saved.append(p)

                        # 9. Maps Tab (2D Battlemap + Draft Mode + Editor + Save/Load)
                        page.evaluate(
                            """() => {
                                window.satyaToggleBattlemapView();
                                window.satyaToggleMapDraftMode();
                                window.satyaToggleMapEditor();
                                window.satyaSetMapEditorTool('prop');
                                window.satyaToggleMapVault();
                                const sb = document.querySelector('.map-controls-sidebar');
                                if (sb) sb.scrollTop = sb.scrollHeight / 2;
                            }"""
                        )
                        page.wait_for_timeout(500)
                        p = out_dir / "09_tab_maps_2d_editor.png"
                        _capture_locator_png(page.locator("#tabletop-canvas-card"), p)
                        saved.append(p)

                        # Restore Draft/Editor/Vault off cleanly
                        page.evaluate(
                            """() => {
                                window.satyaToggleMapVault();
                                window.satyaToggleMapEditor();
                                window.satyaReturnToActiveSceneMap();
                            }"""
                        )
                        page.wait_for_timeout(200)

                        # 10. 3D Dice Tab
                        page.evaluate("() => window.satyaSelectNotebookTab('dice')")
                        page.wait_for_timeout(300)
                        page.evaluate("() => window.satyaQuick3dDiceRoll('4d20')")
                        page.wait_for_timeout(900)
                        p = out_dir / "10_tab_3d_dice.png"
                        _capture_locator_png(page.locator("#tabletop-canvas-card"), p)
                        saved.append(p)

                        # 11. 3D Model Tab
                        page.evaluate("() => window.satyaSelectNotebookTab('model')")
                        page.wait_for_timeout(600)
                        p = out_dir / "11_tab_3d_model.png"
                        _capture_locator_png(page.locator("#tabletop-canvas-card"), p)
                        saved.append(p)

                        # 12. Character Wizard Tab
                        page.evaluate("() => window.satyaSelectNotebookTab('wizard')")
                        page.locator("#wiz-char-name-input").fill("Elena Ward")
                        page.evaluate("() => window.satyaWizardNameChanged()")
                        page.wait_for_timeout(300)
                        p = out_dir / "12_tab_character_wizard.png"
                        _capture_locator_png(page.locator("#tabletop-canvas-card"), p)
                        saved.append(p)

                        # 13. Character Sheet / Status + Vault
                        page.evaluate(
                            """() => {
                                window.satyaWizardApplyToSheet();
                                window.satyaSelectNotebookTab('character');
                                window.satyaCharSheetToggleVault();
                            }"""
                        )
                        page.wait_for_timeout(350)
                        p = out_dir / "13_tab_character_sheet_vault.png"
                        _capture_locator_png(page.locator("#tabletop-canvas-card"), p)
                        saved.append(p)

                        # 14. Equipment Builder Tab
                        page.evaluate("() => window.satyaSelectNotebookTab('equipment')")
                        page.wait_for_timeout(300)
                        p = out_dir / "14_tab_equipment_builder.png"
                        _capture_locator_png(page.locator("#tabletop-canvas-card"), p)
                        saved.append(p)

                        # 15. NPC List Tab
                        page.evaluate(
                            """() => {
                                window.satyaSelectNotebookTab('npcs');
                                window.satyaRefreshNpcsTab();
                            }"""
                        )
                        page.wait_for_timeout(450)
                        p = out_dir / "15_tab_npc_list.png"
                        _capture_locator_png(page.locator("#tabletop-canvas-card"), p)
                        saved.append(p)

                        # 16. Combat Tracker Tab
                        page.evaluate("() => window.satyaSelectNotebookTab('combat')")
                        page.wait_for_timeout(300)
                        p = out_dir / "16_tab_combat_tracker.png"
                        _capture_locator_png(page.locator("#tabletop-canvas-card"), p)
                        saved.append(p)

                        # 17. Rules & Lore Tab
                        page.evaluate("() => window.satyaSelectNotebookTab('rules')")
                        page.wait_for_timeout(350)
                        p = out_dir / "17_tab_rules_and_lore.png"
                        _capture_locator_png(page.locator("#tabletop-canvas-card"), p)
                        saved.append(p)

                        # 18. GM Docs Tab
                        page.evaluate("() => window.satyaSelectNotebookTab('docs')")
                        page.wait_for_timeout(350)
                        p = out_dir / "18_tab_gm_docs_director.png"
                        _capture_locator_png(page.locator("#tabletop-canvas-card"), p)
                        saved.append(p)

                        # 19. Apache Iggy Tab (opt-in Admin telemetry)
                        page.locator("#btn-hamburger-menu").click()
                        iggy_cb = page.locator("#menu-show-iggy-tab")
                        if not iggy_cb.is_checked():
                            iggy_cb.click()
                        page.locator("#btn-hamburger-menu").click()
                        page.evaluate(
                            """() => {
                                window.satyaSelectNotebookTab('iggy');
                                window.satyaRefreshMetrics();
                            }"""
                        )
                        page.wait_for_timeout(450)
                        p = out_dir / "19_tab_apache_iggy.png"
                        _capture_locator_png(page.locator("#tabletop-canvas-card"), p)
                        saved.append(p)

                        context.close()
                    finally:
                        browser.close()
            finally:
                proc.terminate()
                try:
                    proc.wait(timeout=5.0)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait(timeout=5.0)

        return saved


if __name__ == "__main__":
    paths = capture_all_manual_screenshots()
    print(f"Captured {len(paths)} manual screenshots into {paths[0].parent}")
