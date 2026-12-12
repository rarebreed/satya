"""Regression tests for `satya_ml.signaling_client` loopback HTTPS transport and cert pinning."""

from __future__ import annotations

import base64
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
from pathlib import Path
import ssl
import subprocess
import threading
from typing import Any

import pytest

from satya_ml.signaling_client import (
    _cached_ssl_context,
    build_signaling_ssl_context,
    http_get_json,
    http_post_json_detailed,
    offline_signaling_scope,
    signaling_base_url,
    signaling_transport_scope,
)


def _clear_signaling_env(monkeypatch: pytest.MonkeyPatch) -> None:
    for key in ("SATYA_SIGNALING_URL", "SATYA_TLS_CERT", "SATYA_TLS_KEY", "PORT", "SSL_CERT_FILE"):
        monkeypatch.delenv(key, raising=False)


def _generate_mkcert_style_cert(tmp_path: Path, prefix: str) -> tuple[Path, Path, str]:
    """Create an ephemeral non-CA leaf cert signed by a local CA, returning `(cert_pem, key_pem, leaf_der_b64)`."""
    cfg = tmp_path / f"{prefix}_openssl.cnf"
    cfg.write_text("[req]\ndistinguished_name=dn\nprompt=no\n[dn]\nCN=localhost\n", encoding="utf-8")

    ca_key = tmp_path / f"{prefix}_ca.key"
    ca_pem = tmp_path / f"{prefix}_ca.pem"
    leaf_key = tmp_path / f"{prefix}_leaf.key"
    leaf_csr = tmp_path / f"{prefix}_leaf.csr"
    leaf_pem = tmp_path / f"{prefix}_leaf.pem"
    ext_cnf = tmp_path / f"{prefix}_ext.cnf"
    ext_cnf.write_text(
        "keyUsage=digitalSignature,keyEncipherment\n"
        "extendedKeyUsage=serverAuth\n"
        "subjectAltName=DNS:localhost,IP:127.0.0.1\n",
        encoding="utf-8",
    )

    subprocess.run(
        [
            "openssl",
            "req",
            "-config",
            str(cfg),
            "-x509",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-keyout",
            str(ca_key),
            "-out",
            str(ca_pem),
            "-days",
            "1",
            "-subj",
            f"/CN=TestCA-{prefix}",
        ],
        check=True,
        capture_output=True,
    )
    subprocess.run(
        [
            "openssl",
            "req",
            "-config",
            str(cfg),
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-keyout",
            str(leaf_key),
            "-out",
            str(leaf_csr),
            "-subj",
            "/CN=localhost",
        ],
        check=True,
        capture_output=True,
    )
    subprocess.run(
        [
            "openssl",
            "x509",
            "-req",
            "-in",
            str(leaf_csr),
            "-CA",
            str(ca_pem),
            "-CAkey",
            str(ca_key),
            "-CAcreateserial",
            "-out",
            str(leaf_pem),
            "-days",
            "1",
            "-extfile",
            str(ext_cnf),
        ],
        check=True,
        capture_output=True,
    )

    leaf_der = ssl.PEM_cert_to_DER_cert(leaf_pem.read_text(encoding="utf-8"))
    return leaf_pem, leaf_key, base64.b64encode(leaf_der).decode("ascii")


def _start_tls_echo_server(cert_pem: Path, key_pem: Path) -> tuple[HTTPServer, int, threading.Thread]:
    class _Handler(BaseHTTPRequestHandler):
        def do_GET(self) -> None:
            body = json.dumps({"ok": True, "method": "GET", "path": self.path}).encode("utf-8")
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_POST(self) -> None:
            length = int(self.headers.get("Content-Length") or "0")
            raw = self.rfile.read(length) if length > 0 else b"{}"
            parsed: Any = json.loads(raw.decode("utf-8"))
            body = json.dumps({"ok": True, "echo": parsed}).encode("utf-8")
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, format: str, *args: Any) -> None:
            return

    server = HTTPServer(("127.0.0.1", 0), _Handler)
    srv_ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    srv_ctx.load_cert_chain(str(cert_pem), str(key_pem))
    server.socket = srv_ctx.wrap_socket(server.socket, server_side=True)
    port = int(server.server_address[1])
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    return server, port, thread


def test_signaling_base_url_resolution_with_tls_hints_and_overrides(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    _clear_signaling_env(monkeypatch)

    assert signaling_base_url() == "http://127.0.0.1:3000"

    with signaling_transport_scope(tls_enabled="1", port="3443"):
        assert signaling_base_url() == "https://127.0.0.1:3443"

        monkeypatch.setenv("SATYA_SIGNALING_URL", "http://127.0.0.1:3443")
        assert signaling_base_url() == "https://127.0.0.1:3443"

        monkeypatch.setenv("SATYA_SIGNALING_URL", "http://example.com:3000")
        assert signaling_base_url() == "http://example.com:3000"

        monkeypatch.setenv("SATYA_SIGNALING_URL", "offline")
        assert signaling_base_url() == ""

        monkeypatch.delenv("SATYA_SIGNALING_URL")
        with offline_signaling_scope(True):
            assert signaling_base_url() == ""

    monkeypatch.setenv("SATYA_TLS_CERT", "/tmp/cert.pem")
    monkeypatch.setenv("SATYA_TLS_KEY", "/tmp/key.pem")
    assert signaling_base_url() == "https://127.0.0.1:3000"

    monkeypatch.setenv("PORT", "4443")
    assert signaling_base_url() == "https://127.0.0.1:4443"


def test_non_loopback_https_does_not_trust_loopback_leaf_cert(
    monkeypatch: pytest.MonkeyPatch,
    tmp_path: Path,
) -> None:
    _clear_signaling_env(monkeypatch)
    _cached_ssl_context.cache_clear()
    cert_pem, key_pem, leaf_b64 = _generate_mkcert_style_cert(tmp_path, "nonloop")

    server, port, thread = _start_tls_echo_server(cert_pem, key_pem)
    try:
        with signaling_transport_scope(tls_enabled="1", port="3000", leaf_cert_b64=leaf_b64):
            loopback_ctx = build_signaling_ssl_context("https://127.0.0.1:3000")
            remote_ctx = build_signaling_ssl_context("https://example.com:3000")
            assert loopback_ctx is not None and remote_ctx is not None
            assert loopback_ctx.cert_store_stats()["x509"] == remote_ctx.cert_store_stats()["x509"] + 1

            import socket

            with socket.create_connection(("127.0.0.1", port), timeout=2.0) as raw:
                with loopback_ctx.wrap_socket(raw, server_hostname="localhost"):
                    pass

            with socket.create_connection(("127.0.0.1", port), timeout=2.0) as raw:
                with pytest.raises(ssl.SSLCertVerificationError):
                    remote_ctx.wrap_socket(raw, server_hostname="localhost")
    finally:
        server.shutdown()
        server.server_close()
        thread.join(timeout=2.0)


def test_loopback_https_mkcert_pinning_and_strict_mismatch_rejection(
    monkeypatch: pytest.MonkeyPatch,
    tmp_path: Path,
) -> None:
    _clear_signaling_env(monkeypatch)
    monkeypatch.setenv("SATYA_AI_GM_SERVICE_TOKEN", "test-service-token")
    _cached_ssl_context.cache_clear()
    cert_pem, key_pem, leaf_b64 = _generate_mkcert_style_cert(tmp_path, "srv")
    _other_cert_pem, _other_key_pem, wrong_leaf_b64 = _generate_mkcert_style_cert(tmp_path, "other")

    server, port, thread = _start_tls_echo_server(cert_pem, key_pem)
    try:
        # 1. Valid pinned leaf cert via signaling_transport_scope succeeds for POST and GET.
        with signaling_transport_scope(tls_enabled="1", port=port, leaf_cert_b64=leaf_b64):
            base = signaling_base_url()
            assert base == f"https://127.0.0.1:{port}"
            data, status, err = http_post_json_detailed(
                f"{base}/api/gm/sessions/test/chat",
                {"body": "hello"},
                timeout=3.0,
            )
            assert status == 200, f"unexpected error: {err}"
            assert data == {"ok": True, "echo": {"body": "hello"}}

            get_data = http_get_json(f"{base}/api/gm/sessions/test/context", timeout=3.0)
            assert get_data == {"ok": True, "method": "GET", "path": "/api/gm/sessions/test/context"}

        # 2. Mismatched leaf cert fails strict TLS verification and surfaces a diagnostic error.
        with signaling_transport_scope(tls_enabled="1", port=port, leaf_cert_b64=wrong_leaf_b64):
            base = signaling_base_url()
            data, status, err = http_post_json_detailed(
                f"{base}/api/gm/sessions/test/chat",
                {"body": "should-fail"},
                timeout=3.0,
            )
            assert data is None
            assert status is None
            assert err is not None and (
                "ConnectError" in err or "CERTIFICATE_VERIFY_FAILED" in err or "SSL" in err.upper()
            )

        # 3. SATYA_TLS_CERT env var on loopback also succeeds without transport scope.
        monkeypatch.setenv("SATYA_TLS_CERT", str(cert_pem))
        monkeypatch.setenv("SATYA_TLS_KEY", str(key_pem))
        monkeypatch.setenv("PORT", str(port))
        base = signaling_base_url()
        assert base == f"https://127.0.0.1:{port}"
        data, status, err = http_post_json_detailed(
            f"{base}/api/gm/sessions/test/chat",
            {"body": "env-cert"},
            timeout=3.0,
        )
        assert status == 200, f"unexpected error: {err}"
        assert data == {"ok": True, "echo": {"body": "env-cert"}}
    finally:
        server.shutdown()
        server.server_close()
        thread.join(timeout=2.0)
