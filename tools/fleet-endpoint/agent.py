"""Fleet agent: reports this machine's CPU, memory and network to a fleet-aquarium collector.

Run it on every machine you want in the tank:

    python agent.py --bind 192.168.1.20 --token-file token.txt

It answers exactly one request, ``GET /stats``, with read-only numbers, and only when the request
carries the shared token (``Authorization: Bearer <token>``). It never runs commands, reads files
on request, or accepts anything but that one GET.

Safety defaults:
- It listens on 127.0.0.1 unless you name an address with --bind. Pick the address of the network
  your collector reaches it over (a LAN or VPN address), and avoid 0.0.0.0, which also exposes it
  on every other network the machine joins.
- A token is required; the agent refuses to start without one. Keep it in a file (--token-file) or
  the FLEET_TOKEN environment variable, not on the command line, where other users can see it.

Needs Python 3.9+ and psutil (``pip install psutil``).
"""

from __future__ import annotations

import argparse
import hmac
import json
import os
import socket
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import psutil

SAMPLE_S = 2.0
LOOPBACK_PREFIXES = ("lo", "loopback")


class Sampler:
    """Samples CPU and network every SAMPLE_S seconds in the background, so a request is answered
    instantly with rates over the last interval instead of blocking to measure them."""

    def __init__(self, nics: list[str] | None = None) -> None:
        self.nics = nics
        self.lock = threading.Lock()
        self.cpu_pct = 0.0
        self.rx_bps = 0.0
        self.tx_bps = 0.0
        self._last = self._net_bytes()
        self._last_t = time.monotonic()
        psutil.cpu_percent(None)  # prime: the first call always returns 0
        threading.Thread(target=self._run, name="sampler", daemon=True).start()

    def _net_bytes(self) -> tuple[int, int]:
        rx = tx = 0
        for name, c in psutil.net_io_counters(pernic=True).items():
            if self.nics is not None:
                if name not in self.nics:
                    continue
            elif name.lower().startswith(LOOPBACK_PREFIXES):
                continue
            rx += c.bytes_recv
            tx += c.bytes_sent
        return rx, tx

    def _run(self) -> None:
        while True:
            time.sleep(SAMPLE_S)
            self.tick()

    def tick(self) -> None:
        now = time.monotonic()
        rx, tx = self._net_bytes()
        dt = max(now - self._last_t, 1e-3)
        # Counters can drop when an adapter resets; never report a negative rate.
        drx, dtx = max(rx - self._last[0], 0), max(tx - self._last[1], 0)
        cpu = psutil.cpu_percent(None)
        with self.lock:
            self.cpu_pct = cpu
            self.rx_bps = drx / dt
            self.tx_bps = dtx / dt
        self._last, self._last_t = (rx, tx), now

    def snapshot(self) -> dict:
        vm = psutil.virtual_memory()
        with self.lock:
            out = {
                "cpu_pct": round(self.cpu_pct, 1),
                "mem_used_gb": round((vm.total - vm.available) / 2**30, 2),
                "mem_total_gb": round(vm.total / 2**30, 2),
                "net_rx_bps": round(self.rx_bps, 1),
                "net_tx_bps": round(self.tx_bps, 1),
            }
        temp = cpu_temperature()
        if temp is not None:
            out["cpu_temp_c"] = temp
        return out


def cpu_temperature() -> float | None:
    """CPU package temperature where psutil can read one (Linux, some BSDs); None elsewhere."""
    read = getattr(psutil, "sensors_temperatures", None)
    if read is None:
        return None
    try:
        sensors = read()
    except Exception:
        return None
    for key in ("coretemp", "k10temp", "zenpower", "cpu_thermal", "acpitz"):
        for s in sensors.get(key, []):
            if s.current:
                return round(float(s.current), 1)
    return None


def load_token(token_file: str | None) -> str:
    token = ""
    if token_file:
        with open(token_file, encoding="utf-8") as f:
            token = f.read().strip()
    token = token or os.environ.get("FLEET_TOKEN", "").strip()
    if len(token) < 16:
        sys.exit("A token of at least 16 characters is required: --token-file FILE or FLEET_TOKEN. "
                 "One way to make one: python -c \"import secrets; print(secrets.token_urlsafe(24))\"")
    return token


def token_ok(header: str | None, token: str) -> bool:
    if not header or not header.startswith("Bearer "):
        return False
    return hmac.compare_digest(header[7:].strip().encode(), token.encode())


def make_handler(sampler: Sampler, token: str, machine_id: str, label: str):
    class Handler(BaseHTTPRequestHandler):
        server_version = "fleet-agent"
        sys_version = ""

        def do_GET(self) -> None:  # noqa: N802 (http.server naming)
            if self.path != "/stats":
                return self._send(404, {"error": "not found"})
            if not token_ok(self.headers.get("Authorization"), token):
                return self._send(401, {"error": "token required"})
            body = {"id": machine_id, "label": label, **sampler.snapshot()}
            self._send(200, body)

        def _send(self, code: int, body: dict) -> None:
            data = json.dumps(body).encode()
            self.send_response(code)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(data)

        def log_message(self, fmt: str, *args) -> None:
            pass  # quiet: one request every 15 s per collector

    return Handler


def main(argv: list[str] | None = None) -> None:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--bind", default="127.0.0.1", help="address to listen on (default 127.0.0.1)")
    ap.add_argument("--port", type=int, default=8766)
    ap.add_argument("--token-file", help="file holding the shared token (else FLEET_TOKEN)")
    ap.add_argument("--id", default=socket.gethostname().lower(), help="machine id (default: host name)")
    ap.add_argument("--label", help="name shown in the tank (default: the id)")
    ap.add_argument("--nic", action="append", help="count only this network adapter (repeatable); "
                    "default: every adapter except loopback")
    a = ap.parse_args(argv)
    token = load_token(a.token_file)
    if a.bind in ("0.0.0.0", "::"):
        print("warning: listening on every network; prefer the address of the one your collector uses",
              file=sys.stderr)
    sampler = Sampler(a.nic or None)
    srv = ThreadingHTTPServer((a.bind, a.port), make_handler(sampler, token, a.id, a.label or a.id))
    print(f"fleet agent '{a.id}' on http://{a.bind}:{a.port}/stats", file=sys.stderr)
    srv.serve_forever()


if __name__ == "__main__":
    main()
