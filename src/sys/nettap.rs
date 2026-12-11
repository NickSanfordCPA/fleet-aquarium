//! Fleet fork: per-process network traffic from the `nettap` helper.
//!
//! Windows only gives per-process byte counts to elevated code, so a separate helper
//! (`src/bin/nettap.rs`, run as a SYSTEM scheduled task) reads the kernel network events and writes
//! bytes/s per process id to `FILE` every couple of seconds. The aquarium itself stays a normal,
//! non-admin program and only reads that file. A missing or stale file means "unknown": bubbles
//! then fall back to the stock connection-count behaviour.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

/// Older than this, the helper is taken to be stopped.
const STALE: Duration = Duration::from_secs(10);

pub fn file() -> PathBuf {
    let base = std::env::var_os("ProgramData").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    base.join("FleetAquarium").join("nettap.json")
}

/// Process id -> bytes/s (received + sent). `None` when the helper isn't running.
pub fn read() -> Option<HashMap<u32, f32>> {
    let path = file();
    let age = std::fs::metadata(&path).ok()?.modified().ok().and_then(|m| SystemTime::now().duration_since(m).ok())?;
    if age > STALE {
        return None;
    }
    parse(&std::fs::read_to_string(&path).ok()?)
}

pub fn parse(text: &str) -> Option<HashMap<u32, f32>> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let pids = v.get("pids")?.as_object()?;
    let mut out = HashMap::with_capacity(pids.len());
    for (k, val) in pids {
        let (Ok(pid), Some(pair)) = (k.parse::<u32>(), val.as_array()) else { continue };
        let total: f64 = pair.iter().filter_map(|x| x.as_f64()).sum();
        out.insert(pid, total as f32);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn sums_both_directions_per_process() {
        let m = super::parse(r#"{"t":1,"interval_s":2,"pids":{"4":[100.0,50.0],"1234":[0,2048]}}"#).unwrap();
        assert_eq!(m[&4], 150.0);
        assert_eq!(m[&1234], 2048.0);
    }
}
