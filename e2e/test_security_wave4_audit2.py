"""Wave 4 Security Audit #2 Playwright E2E tests: strict CSP, fragment reset token scrub,
absence of join_token in localStorage, and blocking external Markdown/token portrait images."""

from __future__ import annotations

import json
from typing import Any
import uuid


def test_audit2_security_headers_and_strict_csp(
    satya_server: Any,
    make_client: Any,
) -> None:
    client = make_client("aud2_csp")
    base = satya_server.base_url.rstrip("/")
    resp = client.page.request.get(f"{base}/")
    assert resp.status == 200

    headers = {k.lower(): v for k, v in resp.headers.items()}
    csp = headers.get("content-security-policy", "")
    assert "'wasm-unsafe-eval'" in csp
    assert "'unsafe-eval'" not in csp
    assert "frame-ancestors 'none'" in csp
    assert headers.get("x-frame-options") == "DENY"
    assert headers.get("referrer-policy") == "no-referrer"
    client.assert_clean()


def test_audit2_reset_token_fragment_scrubbed_from_url(
    satya_server: Any,
    make_client: Any,
) -> None:
    client = make_client("aud2_reset_frag")
    base = satya_server.base_url.rstrip("/")
    # Navigate from a blank tab so `#reset_token=...` performs a full fresh document load (not same-document hash scroll)
    client.page.goto("about:blank")
    client.page.goto(f"{base}/#reset_token=satya_rst_audit2_dummy_999", wait_until="domcontentloaded")
    client.page.wait_for_function("() => window.__satyaWasmReady === true", timeout=15_000)
    debug_state = client.page.evaluate(
        "() => ({ href: window.location.href, hash: window.location.hash, tok: document.getElementById('recovery-token')?.value, disp: document.getElementById('auth-recovery-panel')?.style.display })"
    )
    assert "reset_token" not in debug_state["hash"] and "satya_rst_audit2_dummy_999" not in debug_state["href"], f"URL was not scrubbed: {debug_state}"
    assert debug_state["tok"] == "satya_rst_audit2_dummy_999", f"Reset token was not loaded into #recovery-token: {debug_state}"
    client.assert_clean()


def test_audit2_no_join_token_in_localstorage_and_external_images_blocked(
    satya_server: Any,
    make_client: Any,
) -> None:
    gm = make_client("aud2_gm")
    base = satya_server.base_url.rstrip("/")
    suffix = uuid.uuid4().hex[:8]
    uname = f"aud2_gm_{suffix}"
    pw = "Strong-Pass-987!"
    sid = f"e2e-aud2-{suffix}"

    gm.register(uname, pw, "Audit2 GM")
    gm.create_campaign_and_session(
        campaign_title="Audit 2 Security Session",
        session_title="Perimeter Check",
        password="room-pw-audit2",
        session_id=sid,
    )

    # join_token must not be persisted in localStorage
    ls_dump = gm.page.evaluate("() => JSON.stringify(Object.entries(localStorage))")
    assert "satya_join_" not in ls_dump
    active_raw = gm.page.evaluate("() => localStorage.getItem('satya.session.active')")
    if active_raw:
        active_obj = json.loads(active_raw)
        assert active_obj.get("join_token") is None

    # External https:// image in chat Markdown must NOT render an <img> element targeting evil.example
    gm.page.locator("#chat-input").fill("Look ![tracker](https://evil.example/pixel.png) carefully")
    gm.page.locator('#chat-card button:has-text("Send")').click()
    gm.page.locator('#chat-log:has-text("Look")').wait_for(state="visible", timeout=10_000)
    assert gm.page.locator('img[src*="evil.example"]').count() == 0

    # External https:// token portrait_url must be stripped on the server while same-origin /assets/ is kept
    login_resp = gm.page.request.post(
        f"{base}/api/auth/login",
        data=json.dumps({"username": uname, "password": pw}),
        headers={"Content-Type": "application/json"},
    )
    assert login_resp.status == 200
    tok = login_resp.json()["auth_token"]

    gen_resp = gm.page.request.post(
        f"{base}/api/sessions/{sid}/map",
        data=json.dumps({"preset": "downtown_street", "seed": 42}),
        headers={"Authorization": f"Bearer {tok}", "Content-Type": "application/json"},
    )
    assert gen_resp.status == 200

    move_ext = gm.page.request.post(
        f"{base}/api/sessions/{sid}/map/move",
        data=json.dumps(
            {
                "entity_id": "npc-ext-avatar",
                "label": "External Tracker",
                "to_x": 3,
                "to_y": 3,
                "to_x_cm": 350,
                "to_y_cm": 350,
                "to_floor": 0,
                "portrait_url": "https://evil.example/avatar.png",
                "visibility": "PUBLIC",
                "remove": False,
            }
        ),
        headers={"Authorization": f"Bearer {tok}", "Content-Type": "application/json"},
    )
    assert move_ext.status == 200

    map_after_ext = gm.page.request.get(
        f"{base}/api/sessions/{sid}/map",
        headers={"Authorization": f"Bearer {tok}"},
    )
    assert map_after_ext.status == 200
    assert "evil.example" not in map_after_ext.text()
    vis_ext = {v["entity_id"]: v for v in map_after_ext.json().get("token_visuals", [])}
    assert vis_ext["npc-ext-avatar"].get("portrait_url") is None

    # Reuse the verified passable cell (3, 3) with a same-origin /assets/ URL and verify it persists
    move_safe = gm.page.request.post(
        f"{base}/api/sessions/{sid}/map/move",
        data=json.dumps(
            {
                "entity_id": "npc-ext-avatar",
                "label": "Local Lotus",
                "to_x": 3,
                "to_y": 3,
                "to_x_cm": 350,
                "to_y_cm": 350,
                "to_floor": 0,
                "portrait_url": "/assets/icons/satya-lotus.svg",
                "visibility": "PUBLIC",
                "remove": False,
            }
        ),
        headers={"Authorization": f"Bearer {tok}", "Content-Type": "application/json"},
    )
    assert move_safe.status == 200, f"move_safe failed ({move_safe.status}): {move_safe.text()}"

    map_get = gm.page.request.get(
        f"{base}/api/sessions/{sid}/map",
        headers={"Authorization": f"Bearer {tok}"},
    )
    assert map_get.status == 200
    visuals = {v["entity_id"]: v for v in map_get.json().get("token_visuals", [])}
    assert visuals["npc-ext-avatar"].get("portrait_url") == "/assets/icons/satya-lotus.svg"

    gm.assert_clean()
