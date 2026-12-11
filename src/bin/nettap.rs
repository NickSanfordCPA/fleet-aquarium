//! nettap: per-process network bytes/s for the fleet aquarium.
//!
//! Must run elevated (it is installed as a SYSTEM scheduled task by tools\install-nettap.ps1).
//! Subscribes to the Microsoft-Windows-Kernel-Network ETW provider, adds up the `size` of every
//! TCP/UDP send and receive per process id, and every INTERVAL writes
//! `%ProgramData%\FleetAquarium\nettap.json`:
//!
//!   {"t": <unix seconds>, "interval_s": 2, "pids": {"<pid>": [rx_bytes_per_s, tx_bytes_per_s], ...}}
//!
//! Only processes with traffic in the interval are listed. The file is replaced atomically
//! (write to a temp file, then rename), so the reader never sees half a file.
//!
//! `nettap --once` prints one interval to stdout instead (for testing at an elevated prompt).

#[cfg(windows)]
fn main() {
    imp::main();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("nettap runs on Windows only");
}

#[cfg(windows)]
mod imp {
    use ferrisetw::parser::Parser;
    use ferrisetw::provider::Provider;
    use ferrisetw::schema_locator::SchemaLocator;
    use ferrisetw::trace::{TraceTrait, UserTrace};
    use ferrisetw::EventRecord;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    /// Microsoft-Windows-Kernel-Network.
    const KERNEL_NETWORK: u128 = 0x7dd42a49_5329_4832_8dfd_43d979153a88;
    const SESSION: &str = "FleetAquariumNetTap";
    const INTERVAL: Duration = Duration::from_secs(2);

    /// Event ids carrying (PID, size): TCP send/receive over IPv4 and IPv6, UDP send/receive.
    /// true = receive.
    fn direction(id: u16) -> Option<bool> {
        match id {
            10 | 26 | 42 | 58 => Some(false), // send: TCP v4, TCP v6, UDP v4, UDP v6
            11 | 27 | 43 | 59 => Some(true),  // receive
            _ => None,
        }
    }

    type Counts = Arc<Mutex<HashMap<u32, (u64, u64)>>>;

    pub fn main() {
        let once = std::env::args().any(|a| a == "--once");
        // A session left behind by a crash would make the start fail.
        let _ = std::process::Command::new("logman").args(["stop", SESSION, "-ets"]).output();

        let counts: Counts = Arc::new(Mutex::new(HashMap::new()));
        let c2 = counts.clone();
        let callback = move |record: &EventRecord, locator: &SchemaLocator| {
            let Some(rx) = direction(record.event_id()) else { return };
            let Ok(schema) = locator.event_schema(record) else { return };
            let parser = Parser::create(record, &schema);
            let pid: u32 = match parser.try_parse("PID") {
                Ok(p) => p,
                Err(_) => record.process_id(),
            };
            let size: u32 = parser.try_parse("size").unwrap_or(0);
            if size == 0 {
                return;
            }
            let mut m = c2.lock().unwrap();
            let e = m.entry(pid).or_insert((0, 0));
            if rx {
                e.0 += size as u64;
            } else {
                e.1 += size as u64;
            }
        };
        let provider = Provider::by_guid(KERNEL_NETWORK).add_callback(callback).build();
        let (trace, handle) = match UserTrace::new().named(SESSION.to_string()).enable(provider).start() {
            Ok(t) => t,
            Err(e) => {
                eprintln!("nettap: could not start the ETW session (run elevated?): {e:?}");
                std::process::exit(1);
            }
        };
        std::thread::spawn(move || {
            let _ = UserTrace::process_from_handle(handle);
        });

        let out = std::path::PathBuf::from(std::env::var_os("ProgramData").unwrap_or_else(|| "C:\\ProgramData".into())).join("FleetAquarium");
        let _ = std::fs::create_dir_all(&out);
        let file = out.join("nettap.json");
        let tmp = out.join("nettap.json.tmp");
        let mut last = Instant::now();
        loop {
            std::thread::sleep(INTERVAL);
            let now = Instant::now();
            let secs = now.duration_since(last).as_secs_f64().max(0.001);
            last = now;
            let snapshot = std::mem::take(&mut *counts.lock().unwrap());
            let mut body = String::with_capacity(64 + snapshot.len() * 32);
            let t = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            body.push_str(&format!("{{\"t\":{t},\"interval_s\":{},\"pids\":{{", INTERVAL.as_secs()));
            for (i, (pid, (rx, tx))) in snapshot.iter().enumerate() {
                if i > 0 {
                    body.push(',');
                }
                body.push_str(&format!("\"{pid}\":[{:.0},{:.0}]", *rx as f64 / secs, *tx as f64 / secs));
            }
            body.push_str("}}");
            if once {
                println!("{body}");
                drop(trace);
                return;
            }
            if std::fs::write(&tmp, &body).is_ok() {
                let _ = std::fs::rename(&tmp, &file);
            }
        }
    }
}
