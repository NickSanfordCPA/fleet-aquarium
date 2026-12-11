# Reference fleet endpoint

Two small Python scripts that put your other computers in the aquarium:

- **`agent.py`** runs on every machine you want in the tank. It reports that machine's CPU,
  memory and network rate at `GET /stats`.
- **`collector.py`** runs on the computer that shows the aquarium. It asks every agent every 15
  seconds and serves the combined list at `http://127.0.0.1:8765/api/live`, the address the
  aquarium reads by default.

Both need Python 3.9 or newer and [psutil](https://pypi.org/project/psutil/)
(`pip install -r requirements.txt`). They run on Windows, macOS and Linux. On Linux the agent
also reports the CPU temperature.

## Set up

1. **Make a shared token** and save it in `token.txt` next to the scripts on every machine:

   ```
   python -c "import secrets; print(secrets.token_urlsafe(24))" > token.txt
   ```

2. **On each fleet machine**, start an agent bound to the address the collector will reach it
   on: its LAN address, or its address on a private network such as a VPN.

   ```
   python agent.py --bind 192.168.1.21 --token-file token.txt --label "Node 1"
   ```

   Its firewall must let the collector's computer reach that port (8766 by default). Allow only
   that network, not the whole internet.

3. **On the aquarium's computer**, copy `collector.example.json` to `fleet-collector.json`, list
   your agents, and start the collector:

   ```
   python collector.py --config fleet-collector.json
   ```

4. **Start the aquarium.** It finds the collector on its own. Use `--fleet ADDR` if you changed
   the port.

To keep them running, start them at logon with Task Scheduler (Windows), a launchd agent (macOS)
or a systemd service (Linux).

## What they expose

- **The agent** answers only `GET /stats`, only with the token, and only with read-only numbers:
  CPU %, memory used and total, network bytes per second in and out, and (Linux) CPU
  temperature. It runs no commands, serves no files and accepts no input. It listens on
  `127.0.0.1` unless you choose an address with `--bind`, and it will not start without a token
  of at least 16 characters.
- **The collector** listens on `127.0.0.1` only, so only programs on the same computer can read
  it. It passes on only the fields the aquarium knows, whatever an agent sends.
- **The token** travels in plain HTTP. On a home LAN or inside a VPN that is usually fine; on a
  network you do not trust, put the agents behind one (WireGuard, Tailscale or similar) rather than
  exposing them directly.

## Fields

`/stats` from an agent:

```json
{ "id": "node-1", "label": "Node 1", "cpu_pct": 12.5, "mem_used_gb": 7.9, "mem_total_gb": 31.6,
  "net_rx_bps": 2400.0, "net_tx_bps": 600.0 }
```

`/api/live` from the collector is described in the main README under "Fleet endpoint". A machine
whose agent stops answering is listed as `offline` with its last numbers, and its fish dies until
the agent is back.

## Tests

```
python -m unittest test_fleet_endpoint
```
