"""Tests for the reference fleet endpoint: python -m unittest test_fleet_endpoint (needs psutil)."""

import json
import threading
import unittest
import urllib.error
import urllib.request
from http.server import ThreadingHTTPServer

import agent
import collector

TOKEN = "test-token-0123456789abcdef"


class AgentTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.sampler = agent.Sampler()
        cls.sampler.tick()
        cls.srv = ThreadingHTTPServer(("127.0.0.1", 0), agent.make_handler(cls.sampler, TOKEN, "node-x", "Node X"))
        cls.url = f"http://127.0.0.1:{cls.srv.server_address[1]}"
        threading.Thread(target=cls.srv.serve_forever, daemon=True).start()

    @classmethod
    def tearDownClass(cls):
        cls.srv.shutdown()
        cls.srv.server_close()

    def get(self, path, token=None):
        headers = {"Authorization": f"Bearer {token}"} if token else {}
        req = urllib.request.Request(self.url + path, headers=headers)
        with urllib.request.urlopen(req, timeout=5) as r:
            return r.status, json.loads(r.read())

    def test_stats_need_the_token(self):
        for token in (None, "wrong-token-0123456789"):
            with self.assertRaises(urllib.error.HTTPError) as e:
                self.get("/stats", token)
            self.assertEqual(e.exception.code, 401)

    def test_stats_report_this_machine(self):
        code, body = self.get("/stats", TOKEN)
        self.assertEqual(code, 200)
        self.assertEqual((body["id"], body["label"]), ("node-x", "Node X"))
        self.assertGreater(body["mem_total_gb"], 0.5)
        self.assertLessEqual(body["mem_used_gb"], body["mem_total_gb"])
        for k in ("cpu_pct", "net_rx_bps", "net_tx_bps"):
            self.assertGreaterEqual(body[k], 0)

    def test_only_stats_is_served(self):
        with self.assertRaises(urllib.error.HTTPError) as e:
            self.get("/", TOKEN)
        self.assertEqual(e.exception.code, 404)

    def test_short_tokens_are_refused(self):
        import os
        import tempfile

        with tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False) as f:
            f.write("short")
        try:
            saved = os.environ.pop("FLEET_TOKEN", None)
            with self.assertRaises(SystemExit):
                agent.load_token(f.name)
        finally:
            os.unlink(f.name)
            if saved is not None:
                os.environ["FLEET_TOKEN"] = saved


class CollectorTests(unittest.TestCase):
    def cfg(self):
        return {"token": TOKEN, "include_self": False, "self_id": "desk",
                "machines": [{"id": "b", "label": "B", "url": "http://b"}, {"id": "a", "url": "http://a"}]}

    def test_live_feed_has_the_aquarium_shape_and_marks_failures_offline(self):
        up = {"a": True, "b": True}

        def fetch(url, token):
            self.assertEqual(token, TOKEN)
            name = url.rsplit("/", 1)[-1]
            if not up[name]:
                raise urllib.error.URLError("unreachable")
            return {"cpu_pct": 12.5, "mem_used_gb": 4.0, "mem_total_gb": 16.0, "net_rx_bps": 900.0,
                    "net_tx_bps": 100.0, "shell": "rm -rf /"}

        c = collector.Collector(self.cfg(), fetch=fetch)
        c.poll_once()
        live = c.live()
        self.assertEqual([m["id"] for m in live["machines"]], ["b", "a"])
        b = live["machines"][0]
        self.assertEqual((b["status"], b["label"], b["is_self"], b["cpu_pct"]), ("online", "B", False, 12.5))
        self.assertNotIn("shell", b, "unknown fields from an agent must not pass through")
        self.assertEqual(live["machines"][1]["label"], "a")
        # One agent stops answering: offline, keeps its last numbers and when it was last seen.
        up["b"] = False
        c.poll_once()
        b = c.live()["machines"][0]
        self.assertEqual(b["status"], "offline")
        self.assertEqual(b["mem_used_gb"], 4.0)
        self.assertIn("last_seen", b)
        up["b"] = True
        c.poll_once()
        self.assertEqual(c.live()["machines"][0]["status"], "online")

    def test_collector_serves_api_live_against_a_real_agent(self):
        sampler = agent.Sampler()
        a = ThreadingHTTPServer(("127.0.0.1", 0), agent.make_handler(sampler, TOKEN, "node-x", "Node X"))
        threading.Thread(target=a.serve_forever, daemon=True).start()
        cfg = {"token": TOKEN, "include_self": True, "self_id": "desk",
               "machines": [{"id": "node-x", "url": f"http://127.0.0.1:{a.server_address[1]}"}]}
        c = collector.Collector(cfg, self_sampler=sampler)
        c.poll_once()
        srv = ThreadingHTTPServer(("127.0.0.1", 0), collector.make_handler(c))
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{srv.server_address[1]}/api/live", timeout=5) as r:
                live = json.loads(r.read())
            ids = [(m["id"], m["is_self"], m["status"]) for m in live["machines"]]
            self.assertEqual(ids, [("desk", True, "online"), ("node-x", False, "online")])
        finally:
            srv.shutdown()
            srv.server_close()
            a.shutdown()
            a.server_close()


if __name__ == "__main__":
    unittest.main()
