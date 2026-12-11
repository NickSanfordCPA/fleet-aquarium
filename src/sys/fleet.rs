//! Fleet fork: worker laptops as fish.
//!
//! A background thread reads a status endpoint, `GET /api/live` (127.0.0.1:8765 by default,
//! `--fleet ADDR` to change it), every `POLL` and turns each machine except this one into a
//! `ProcEntry` with `Category::Fleet`. The JSON it expects is described in the README
//! ("Fleet endpoint"); any small service that can report CPU, memory and network per machine
//! will do.
//!
//! Mapping, same as for programs: memory in use is the fish's size, CPU load its speed, and network
//! bytes/s (both directions) the bubble rate. A machine reported `offline` stays in the list
//! with `online: false`; the simulation shows it dead instead of letting it swim away.
//!
//! Colours and lionfish patterns are handed out in order of machine id, so they stay put between
//! runs; `%APPDATA%\FleetAquarium\fleet.json` can pin them per machine (see `Overrides`).
//!
//! Plain HTTP/1.0 over a std `TcpStream`: the endpoint is local, so no HTTP client crate.

use super::{Category, FleetInfo, FleetStyle, ProcEntry};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const DEFAULT_URL: &str = "127.0.0.1:8765";
const POLL: Duration = Duration::from_secs(15);

/// Machine colours, handed out in order of machine id. Saturated and a little above 1: the texture
/// underneath is pale and the water's fog desaturates everything, so gentler values read as
/// "slightly pink" rather than red.
const PALETTE: [[f32; 3]; 8] = [
    [1.3, 0.16, 0.12],  // red
    [1.35, 0.6, 0.06],  // orange
    [0.3, 1.2, 0.2],    // green
    [0.1, 1.1, 1.05],   // teal
    [0.3, 0.42, 1.45],  // blue
    [0.95, 0.3, 1.35],  // purple
    [1.3, 1.15, 0.15],  // yellow
    [1.35, 0.45, 0.85], // pink
];

/// Number of lionfish patterns in fish.wgsl `fleet_pattern`.
const PATTERNS: u8 = 5;

/// Optional per-machine choices from `%APPDATA%\FleetAquarium\fleet.json`:
/// `{"machines": {"<id>": {"color": "#ff3020" or [1.3, 0.16, 0.12], "pattern": 1-5}}}`.
/// A hex colour is scaled by 1.35 so it matches the palette's strength.
#[derive(Default, Clone)]
pub struct Overrides {
    pub colors: HashMap<String, [f32; 3]>,
    pub patterns: HashMap<String, u8>,
}

impl Overrides {
    pub fn load() -> Overrides {
        let Some(dir) = std::env::var_os("APPDATA") else { return Overrides::default() };
        let path = std::path::Path::new(&dir).join("FleetAquarium").join("fleet.json");
        match std::fs::read_to_string(&path) {
            Ok(text) => Overrides::parse(&text),
            Err(_) => Overrides::default(),
        }
    }

    fn parse(text: &str) -> Overrides {
        let mut o = Overrides::default();
        let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else { return o };
        let Some(machines) = v.get("machines").and_then(|m| m.as_object()) else { return o };
        for (id, m) in machines {
            if let Some(c) = m.get("color").and_then(color_value) {
                o.colors.insert(id.clone(), c);
            }
            if let Some(p) = m.get("pattern").and_then(|p| p.as_u64()) {
                o.patterns.insert(id.clone(), (p as u8).clamp(1, PATTERNS));
            }
        }
        o
    }
}

fn color_value(v: &serde_json::Value) -> Option<[f32; 3]> {
    if let Some(a) = v.as_array() {
        if a.len() == 3 {
            return Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32, a[2].as_f64()? as f32]);
        }
        return None;
    }
    let hex = v.as_str()?.trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(hex, 16).ok()?;
    let ch = |shift: u32| ((n >> shift) & 0xff) as f32 / 255.0 * 1.35;
    Some([ch(16), ch(8), ch(0)])
}

/// Colour and pattern for the machine at `rank` in id order, unless the overrides pin them.
fn look_for(id: &str, rank: usize, o: &Overrides) -> ([f32; 3], u8) {
    let color = o.colors.get(id).copied().unwrap_or(PALETTE[rank % PALETTE.len()]);
    let pattern = o.patterns.get(id).copied().unwrap_or(1 + (rank % PATTERNS as usize) as u8);
    (color, pattern)
}

/// Shared between the polling thread and the data source.
#[derive(Default)]
pub struct FleetFeed {
    pub entries: Vec<ProcEntry>,
    /// Last error, for the panel / diagnostics (None while the feed is healthy).
    pub error: Option<String>,
}

pub struct Fleet {
    pub feed: Arc<Mutex<FleetFeed>>,
    pub style: Arc<Mutex<FleetStyle>>,
    stop: Arc<AtomicBool>,
}

impl Drop for Fleet {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Fleet {
    pub fn spawn(addr: String, style: FleetStyle) -> Fleet {
        let feed = Arc::new(Mutex::new(FleetFeed::default()));
        let style = Arc::new(Mutex::new(style));
        let stop = Arc::new(AtomicBool::new(false));
        let (f2, s2, st2) = (feed.clone(), style.clone(), stop.clone());
        std::thread::Builder::new()
            .name("fleet".into())
            .spawn(move || {
                let mut offline_since: HashMap<String, String> = HashMap::new();
                while !st2.load(Ordering::Relaxed) {
                    let style = *s2.lock().unwrap();
                    // Re-read each poll, so editing fleet.json takes effect without a restart.
                    let overrides = Overrides::load();
                    match fetch(&addr).and_then(|body| parse(&body, style, &mut offline_since, &overrides)) {
                        Ok(entries) => {
                            let mut g = f2.lock().unwrap();
                            g.entries = entries;
                            g.error = None;
                        }
                        Err(e) => {
                            // Keep the last fish; a dashboard restart shouldn't empty the tank.
                            f2.lock().unwrap().error = Some(e);
                        }
                    }
                    let mut left = POLL;
                    while left > Duration::ZERO && !st2.load(Ordering::Relaxed) {
                        let step = left.min(Duration::from_millis(200));
                        std::thread::sleep(step);
                        left -= step;
                    }
                }
            })
            .expect("fleet thread");
        Fleet { feed, style, stop }
    }

    /// Sample fleet for trying the looks without an endpoint: five machines with drifting load,
    /// node-3 offline from the start, and node-2 streaming ~20 MB/s from 25 s to 55 s after start
    /// (then every 3 minutes), which should turn its bubbles red.
    pub fn spawn_demo(style: FleetStyle) -> Fleet {
        let feed = Arc::new(Mutex::new(FleetFeed::default()));
        let style = Arc::new(Mutex::new(style));
        let stop = Arc::new(AtomicBool::new(false));
        let (f2, s2, st2) = (feed.clone(), style.clone(), stop.clone());
        let overrides = Overrides::load();
        let fill = move |t: f32, style: FleetStyle| -> Vec<ProcEntry> {
            let machines = [("node-1", "node-1", 5.1, 31.9), ("node-2", "node-2", 11.5, 31.7), ("node-3", "node-3", 8.7, 31.6), ("node-4", "node-4", 7.9, 31.6), ("node-5", "node-5", 7.9, 15.7)];
            let mut json = String::from("{\"machines\":[");
            for (i, (id, label, mem, total)) in machines.iter().enumerate() {
                let phase = i as f32 * 1.7;
                let cpu = (12.0 + 10.0 * (t * 0.05 + phase).sin()).max(0.5) + if *id == "node-2" { 40.0 } else { 0.0 };
                let cycle = t % 180.0;
                let spike = *id == "node-2" && (25.0..55.0).contains(&cycle);
                let rx = if spike { 20_000_000.0 } else { 2_000.0 + 1_500.0 * (t * 0.1 + phase).sin().abs() };
                let status = if *id == "node-3" { "offline" } else { "online" };
                if i > 0 {
                    json.push(',');
                }
                json.push_str(&format!(
                    "{{\"id\":\"{id}\",\"label\":\"{label}\",\"is_self\":false,\"status\":\"{status}\",\"cpu_pct\":{cpu:.1},\"mem_used_gb\":{mem},\"mem_total_gb\":{total},\"net_rx_bps\":{rx:.0},\"net_tx_bps\":600,\"cpu_temp_c\":{:.0},\"cpu_w\":{:.1}}}",
                    45.0 + cpu * 0.4,
                    5.0 + cpu * 0.5
                ));
            }
            json.push_str("]}");
            let mut since = HashMap::new();
            since.insert("node-3".to_string(), "08:15".to_string());
            parse(&json, style, &mut since, &overrides).unwrap_or_default()
        };
        feed.lock().unwrap().entries = fill(0.0, *style.lock().unwrap());
        std::thread::Builder::new()
            .name("fleet demo".into())
            .spawn(move || {
                let start = std::time::Instant::now();
                while !st2.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(1000));
                    let entries = fill(start.elapsed().as_secs_f32(), *s2.lock().unwrap());
                    f2.lock().unwrap().entries = entries;
                }
            })
            .expect("fleet demo thread");
        Fleet { feed, style, stop }
    }

    /// Current fleet fish (cloned), restyled if the style changed since the last poll.
    pub fn entries(&self) -> Vec<ProcEntry> {
        let style = *self.style.lock().unwrap();
        let mut list = self.feed.lock().unwrap().entries.clone();
        restyle(&mut list, style);
        list
    }

    pub fn set_style(&self, style: FleetStyle) {
        *self.style.lock().unwrap() = style;
    }
}

fn restyle(list: &mut [ProcEntry], style: FleetStyle) {
    for (i, e) in list.iter_mut().enumerate() {
        if let Some(f) = e.fleet.as_mut() {
            f.style = pick_style(style, i);
        }
    }
}

fn pick_style(style: FleetStyle, i: usize) -> FleetStyle {
    match style {
        FleetStyle::Mixed => [FleetStyle::Color, FleetStyle::Unique, FleetStyle::Octopus][i % 3],
        s => s,
    }
}

fn fetch(addr: &str) -> Result<String, String> {
    let sock = addr.to_socket_addrs().map_err(|e| format!("{addr}: {e}"))?.next().ok_or_else(|| format!("{addr}: no address"))?;
    let mut s = TcpStream::connect_timeout(&sock, Duration::from_secs(3)).map_err(|e| format!("dashboard not reachable at {addr}: {e}"))?;
    // The first read after a pause waits for one full fleet poll (several seconds).
    s.set_read_timeout(Some(Duration::from_secs(45))).ok();
    s.write_all(format!("GET /api/live HTTP/1.0\r\nHost: {addr}\r\nAccept: application/json\r\n\r\n").as_bytes()).map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&buf);
    let (head, body) = text.split_once("\r\n\r\n").ok_or("malformed HTTP response")?;
    if !head.starts_with("HTTP/1.1 200") && !head.starts_with("HTTP/1.0 200") {
        return Err(head.lines().next().unwrap_or("HTTP error").to_string());
    }
    Ok(body.to_string())
}

fn num(v: &serde_json::Value, k: &str) -> Option<f32> {
    v.get(k).and_then(|x| x.as_f64()).map(|x| x as f32)
}

fn now_hhmm() -> String {
    let t = super::local_time();
    format!("{:02}:{:02}", t.3, t.4)
}

fn parse(body: &str, style: FleetStyle, offline_since: &mut HashMap<String, String>, overrides: &Overrides) -> Result<Vec<ProcEntry>, String> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|e| format!("bad JSON from /api/live: {e}"))?;
    let machines = v.get("machines").and_then(|m| m.as_array()).ok_or("no machines in /api/live")?;
    // Colours follow the sorted ids, not the feed's order, so a machine keeps its look.
    let mut ids: Vec<&str> = machines.iter().filter(|m| !m.get("is_self").and_then(|x| x.as_bool()).unwrap_or(false)).filter_map(|m| m.get("id").and_then(|x| x.as_str())).collect();
    ids.sort_unstable();
    ids.dedup();
    let mut out = Vec::new();
    for m in machines {
        if m.get("is_self").and_then(|x| x.as_bool()).unwrap_or(false) {
            continue; // this machine's programs are already the fish
        }
        let Some(id) = m.get("id").and_then(|x| x.as_str()) else { continue };
        let label = m.get("label").and_then(|x| x.as_str()).unwrap_or(id).to_string();
        let status = m.get("status").and_then(|x| x.as_str()).unwrap_or("error");
        // "error" (the machine is reachable but its numbers could not be read) keeps it alive.
        let online = status != "offline";
        let since = if online {
            offline_since.remove(id);
            None
        } else {
            Some(offline_since.entry(id.to_string()).or_insert_with(now_hhmm).clone())
        };
        let mem_gb = num(m, "mem_used_gb").unwrap_or(4.0);
        let (rx, tx) = (num(m, "net_rx_bps"), num(m, "net_tx_bps"));
        let net = match (rx, tx) {
            (Some(a), Some(b)) => Some(a + b),
            _ => None,
        };
        let i = out.len();
        let rank = ids.iter().position(|x| *x == id).unwrap_or(i);
        let (color, pattern) = look_for(id, rank, overrides);
        out.push(ProcEntry {
            key: format!("fleet:{id}"),
            name: label.clone(),
            detail: label,
            category: Category::Fleet,
            school: false,
            mem_mb: mem_gb * 1024.0,
            cpu: if online { num(m, "cpu_pct").unwrap_or(0.0) } else { 0.0 },
            procs: 1,
            pid: 0,
            conns: 0,
            countries: Vec::new(),
            fresh: Vec::new(),
            net_bps: if online { net } else { None },
            fleet: Some(Box::new(FleetInfo {
                id: id.to_string(),
                online,
                last_seen: m.get("last_seen").and_then(|x| x.as_str()).map(str::to_string),
                offline_since: since,
                cpu_temp_c: num(m, "cpu_temp_c"),
                cpu_w: num(m, "cpu_w"),
                gpu_pct: num(m, "gpu_pct"),
                mem_total_gb: num(m, "mem_total_gb"),
                rx_bps: rx,
                tx_bps: tx,
                color,
                pattern,
                style: pick_style(style, i),
            })),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"polled_at":"2026-12-11T13:58:03+00:00","interval_s":30,"machines":[
        {"id":"desk","label":"desk","is_self":true,"status":"online","cpu_pct":7.1,"mem_used_gb":14.6},
        {"id":"node-b","label":"Node B","is_self":false,"status":"online","cpu_pct":13.0,"mem_used_gb":11.48,"mem_total_gb":31.7,"net_rx_bps":22000951.0,"net_tx_bps":746648.0,"cpu_temp_c":64.0},
        {"id":"node-a","label":"Node A","is_self":false,"status":"offline","last_seen":"2026-12-11T09:00:00Z","cpu_pct":1.6,"mem_used_gb":8.69}
    ]}"#;

    fn parse_plain(body: &str, style: FleetStyle, since: &mut HashMap<String, String>) -> Vec<ProcEntry> {
        parse(body, style, since, &Overrides::default()).unwrap()
    }

    #[test]
    fn live_feed_becomes_fleet_fish_and_skips_this_machine() {
        let mut since = HashMap::new();
        let list = parse_plain(SAMPLE, FleetStyle::Mixed, &mut since);
        assert_eq!(list.len(), 2);
        let a = &list[0];
        assert_eq!(a.key, "fleet:node-b");
        assert_eq!(a.category, Category::Fleet);
        assert!((a.mem_mb - 11.48 * 1024.0).abs() < 1.0);
        assert!((a.net_bps.unwrap() - 22747599.0).abs() < 1.0);
        let fa = a.fleet.as_ref().unwrap();
        assert!(fa.online && fa.offline_since.is_none());
        assert_eq!(fa.style, FleetStyle::Color);
        let b = list[1].fleet.as_ref().unwrap();
        assert!(!b.online && b.offline_since.is_some());
        assert_eq!(b.style, FleetStyle::Unique);
        assert_eq!(list[1].cpu, 0.0);
        assert!(list[1].net_bps.is_none());
    }

    #[test]
    fn looks_follow_the_sorted_ids_unless_pinned() {
        let mut since = HashMap::new();
        let list = parse_plain(SAMPLE, FleetStyle::Unique, &mut since);
        // node-a sorts first, so it gets the first colour and pattern even though it is listed second.
        let (b, a) = (list[0].fleet.as_ref().unwrap(), list[1].fleet.as_ref().unwrap());
        assert_eq!((a.color, a.pattern), (PALETTE[0], 1));
        assert_eq!((b.color, b.pattern), (PALETTE[1], 2));
        let o = Overrides::parse(r##"{"machines":{"node-b":{"color":"#ff0000","pattern":4},"node-a":{"color":[0.1,0.2,0.3]}}}"##);
        let list = parse(SAMPLE, FleetStyle::Unique, &mut since, &o).unwrap();
        let (b, a) = (list[0].fleet.as_ref().unwrap(), list[1].fleet.as_ref().unwrap());
        assert_eq!(b.pattern, 4);
        assert!((b.color[0] - 1.35).abs() < 1e-4 && b.color[1] == 0.0);
        assert_eq!((a.color, a.pattern), ([0.1, 0.2, 0.3], 1));
        // A broken file is ignored rather than fatal.
        assert!(Overrides::parse("not json").colors.is_empty());
    }

    #[test]
    fn offline_time_is_kept_until_the_machine_returns() {
        let mut since = HashMap::new();
        parse_plain(SAMPLE, FleetStyle::Color, &mut since);
        since.insert("node-a".into(), "08:15".into());
        let list = parse_plain(SAMPLE, FleetStyle::Color, &mut since);
        assert_eq!(list[1].fleet.as_ref().unwrap().offline_since.as_deref(), Some("08:15"));
        let back = SAMPLE.replace("\"status\":\"offline\"", "\"status\":\"online\"");
        parse_plain(&back, FleetStyle::Color, &mut since);
        assert!(!since.contains_key("node-a"));
    }
}
