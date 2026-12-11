"""Fleet collector: gathers every agent's numbers and serves them to the aquarium as /api/live.

Run it on the computer that shows the aquarium:

    python collector.py --config fleet-collector.json

The config (see collector.example.json) lists the agents and the shared token. The collector asks
every agent for ``/stats`` each poll, in parallel, and answers ``GET /api/live`` in the format the
aquarium reads. It listens on 127.0.0.1 only: the aquarium runs on this same computer, so nothing
else needs to reach it.

A machine whose agent stops answering is reported ``offline`` (its fish dies) and keeps its last
numbers and the time it was last seen. With ``"include_self": true`` this computer is listed too,
marked ``is_self`` so the aquarium skips it.

Needs Python 3.9+, and psutil only for include_self.
"""

from __future__ import annotations

import argparse
import json
import socket
import sys
import threading
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

POLL_S = 15.0
TIMEOUT_S = 4.0
# Numbers the aquarium understands; anything else an agent sends is dropped.
FIELDS = ("cpu_pct", "mem_used_gb", "mem_total_gb", "net_rx_bps", "net_tx_bps", "cpu_temp_c", "cpu_w", "gpu_pct")


def utc_now() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="seconds")


def load_config(path: str) -> dict:
    with open(path, encoding="utf-8") as f:
        cfg = json.load(f)
    token = cfg.get("token", "")
    if cfg.get("token_file"):
        with open(cfg["token_file"], encoding="utf-8") as f:
            token = f.read().strip()
    if len(token) < 16:
        sys.exit("config needs a token of at least 16 characters (\"token\" or \"token_file\")")
    machines = cfg.get("machines") or []
    for m in machines:
        if not m.get("id") or not m.get("url"):
            sys.exit(f"every machine needs an id and a url: {m}")
    return {"token": token, "machines": machines, "include_self": bool(cfg.get("include_self")),
            "self_id": cfg.get("self_id") or socket.gethostname().lower()}


def fetch_stats(url: str, token: str, timeout: float = TIMEOUT_S) -> dict:
    req = urllib.request.Request(url.rstrip("/") + "/stats", headers={"Authorization": f"Bearer {token}"})
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return json.loads(r.read().decode())


class Collector:
    def __init__(self, cfg: dict, fetch=fetch_stats, self_sampler=None) -> None:
        self.cfg = cfg
        self.fetch = fetch
        self.self_sampler = self_sampler
        self.lock = threading.Lock()
        # id -> last known record (kept while offline)
        self.state: dict[str, dict] = {}
        self.polled_at: str | None = None
        self.pool = ThreadPoolExecutor(max_workers=max(1, min(16, len(cfg["machines"]))))

    def poll_once(self) -> None:
        machines = self.cfg["machines"]
        results = list(self.pool.map(self._ask, machines)) if machines else []
        now = utc_now()
        with self.lock:
            for m, (stats, err) in zip(machines, results):
                rec = self.state.get(m["id"], {"id": m["id"], "label": m.get("label") or m["id"], "is_self": False})
                if stats is not None:
                    rec.update({k: stats[k] for k in FIELDS if isinstance(stats.get(k), (int, float))})
                    rec["status"] = "online"
                    rec["last_seen"] = now
                    rec.pop("error", None)
                else:
                    rec["status"] = "offline"
                    rec["error"] = err
                self.state[m["id"]] = rec
            self.polled_at = now

    def _ask(self, m: dict) -> tuple[dict | None, str | None]:
        try:
            return self.fetch(m["url"], self.cfg["token"]), None
        except urllib.error.HTTPError as e:
            return None, f"HTTP {e.code}"
        except Exception as e:  # unreachable, timeout, bad JSON
            return None, type(e).__name__

    def live(self) -> dict:
        with self.lock:
            machines = [dict(self.state[m["id"]]) for m in self.cfg["machines"] if m["id"] in self.state]
            polled = self.polled_at
        if self.cfg["include_self"] and self.self_sampler is not None:
            me = {"id": self.cfg["self_id"], "label": self.cfg["self_id"], "is_self": True, "status": "online"}
            me.update(self.self_sampler.snapshot())
            machines.insert(0, me)
        return {"polled_at": polled, "interval_s": POLL_S, "machines": machines}

    def run_forever(self) -> None:
        while True:
            self.poll_once()
            time.sleep(POLL_S)


def make_handler(collector: Collector):
    class Handler(BaseHTTPRequestHandler):
        server_version = "fleet-collector"
        sys_version = ""

        def do_GET(self) -> None:  # noqa: N802
            if self.path != "/api/live":
                return self._send(404, {"error": "not found"})
            self._send(200, collector.live())

        def _send(self, code: int, body: dict) -> None:
            data = json.dumps(body).encode()
            self.send_response(code)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def log_message(self, fmt: str, *args) -> None:
            pass

    return Handler


def main(argv: list[str] | None = None) -> None:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--config", required=True)
    ap.add_argument("--port", type=int, default=8765)
    a = ap.parse_args(argv)
    cfg = load_config(a.config)
    sampler = None
    if cfg["include_self"]:
        from agent import Sampler  # same folder; only needed for include_self

        sampler = Sampler()
    collector = Collector(cfg, self_sampler=sampler)
    collector.poll_once()
    threading.Thread(target=collector.run_forever, name="poll", daemon=True).start()
    srv = ThreadingHTTPServer(("127.0.0.1", a.port), make_handler(collector))
    print(f"fleet collector on http://127.0.0.1:{a.port}/api/live ({len(cfg['machines'])} machines)", file=sys.stderr)
    srv.serve_forever()


if __name__ == "__main__":
    main()
