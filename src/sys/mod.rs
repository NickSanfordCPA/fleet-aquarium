//! Sistem verisi: çalışan programlar, ağ bağlantıları ve bunların anlık görüntüsü.

pub mod demo;
pub mod fleet;
pub mod geo;
pub mod nettap;
#[cfg(windows)]
pub mod net;
pub mod procs;
#[cfg(windows)]
pub mod screens;
pub mod settings;
#[cfg(windows)]
pub mod tray;
#[cfg(windows)]
pub mod vsync;
#[cfg(windows)]
pub mod wallpaper;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Category {
    Browser,
    Security,
    /// Windows'un hizmet barındırıcıları: her biri sürüdeki bir balık.
    SystemHost,
    Dev,
    Chat,
    Media,
    Office,
    /// Çekirdek sistem süreçleri.
    Core,
    Graphics,
    Other,
    /// Fleet fork: a worker laptop, fed by the fleet dashboard's /api/live.
    Fleet,
}

/// How fleet machines are drawn (fleet fork). `Mixed` assigns the three in turn so they can be
/// compared side by side.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FleetStyle {
    Color,
    Unique,
    Octopus,
    Mixed,
}

impl FleetStyle {
    pub fn parse(s: &str) -> Option<FleetStyle> {
        match s.to_ascii_lowercase().as_str() {
            "color" | "colour" | "colored" => Some(FleetStyle::Color),
            "unique" | "lionfish" => Some(FleetStyle::Unique),
            "octopus" => Some(FleetStyle::Octopus),
            "mixed" | "all" => Some(FleetStyle::Mixed),
            _ => None,
        }
    }

    pub fn next(self) -> FleetStyle {
        match self {
            FleetStyle::Color => FleetStyle::Unique,
            FleetStyle::Unique => FleetStyle::Octopus,
            FleetStyle::Octopus => FleetStyle::Mixed,
            FleetStyle::Mixed => FleetStyle::Color,
        }
    }

}

/// Fleet fork: what a worker laptop's fish knows beyond the process fields.
#[derive(Clone, Debug)]
pub struct FleetInfo {
    #[allow(dead_code)] // kept for diagnostics and future per-machine actions
    pub id: String,
    pub online: bool,
    /// The endpoint's last-seen time while offline (ISO text, shown as is).
    #[allow(dead_code)]
    pub last_seen: Option<String>,
    /// Local time this client first saw the machine offline ("HH:MM").
    pub offline_since: Option<String>,
    pub cpu_temp_c: Option<f32>,
    pub cpu_w: Option<f32>,
    pub gpu_pct: Option<f32>,
    pub mem_total_gb: Option<f32>,
    pub rx_bps: Option<f32>,
    pub tx_bps: Option<f32>,
    /// Machine colour (linear-ish RGB multiplier for the fish texture).
    pub color: [f32; 3],
    /// Lionfish pattern, 1-5 (see fish.wgsl `fleet_pattern`); 0 = the species' own skin.
    pub pattern: u8,
    /// The look chosen for this machine (never `Mixed`).
    pub style: FleetStyle,
}

#[derive(Clone, Debug)]
pub struct ProcEntry {
    /// Değişmeyen kimlik: "chrome.exe" ya da sürü üyeleri için "svchost.exe#1234".
    pub key: String,
    pub name: String,
    /// Ek bilgi (ör. hizmet adı); yoksa boş.
    pub detail: String,
    pub category: Category,
    pub school: bool,
    /// Bellek (MB): programın bütün süreçlerinin özel çalışma kümelerinin toplamı, yani Görev
    /// Yöneticisi'nin "Bellek" sütunundaki sayı.
    pub mem_mb: f32,
    /// İşlemcinin toplam gücüne oranla yüzde (0..100).
    pub cpu: f32,
    pub procs: u32,
    pub pid: u32,
    pub conns: u32,
    /// (ülke kodu, bağlantı sayısı), çoktan aza.
    pub countries: Vec<(u16, u32)>,
    /// Son örneklemeden beri açılan bağlantıların ülkeleri.
    pub fresh: Vec<u16>,
    /// Fleet fork: network traffic, bytes/s sent + received. `None` when unknown (the nettap
    /// helper isn't running); bubbles then fall back to the connection count.
    pub net_bps: Option<f32>,
    /// Fleet fork: set for worker-laptop fish.
    pub fleet: Option<Box<FleetInfo>>,
}

impl ProcEntry {
    /// Görünen ad: bilinen programlarda okunaklı ad, ötekilerde dosya adı (".exe" siz).
    pub fn title(&self) -> &str {
        if !self.detail.is_empty() {
            return &self.detail;
        }
        let name = self.name.as_str();
        let n = name.len();
        if n > 4 && name.is_char_boundary(n - 4) && name[n - 4..].eq_ignore_ascii_case(".exe") {
            &name[..n - 4]
        } else {
            name
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub entries: Vec<ProcEntry>,
    pub cpu_total: f32,
    pub mem_used_gb: f32,
    pub mem_total_gb: f32,
    pub proc_count: u32,
    pub conn_count: u32,
}

/// Ülke kodu: iki ASCII harf, (b0 << 8) | b1. 0 = bilinmiyor.
pub fn cc(code: &str) -> u16 {
    let b = code.as_bytes();
    if b.len() == 2 {
        ((b[0].to_ascii_uppercase() as u16) << 8) | b[1].to_ascii_uppercase() as u16
    } else {
        0
    }
}

pub fn cc_str(code: u16) -> String {
    if code == 0 {
        "??".to_string()
    } else {
        String::from_utf8_lossy(&[(code >> 8) as u8, (code & 255) as u8]).to_string()
    }
}

/// Yerel ağ ve bu bilgisayarın kendisi için özel kodlar.
pub const CC_LAN: u16 = ((b'L' as u16) << 8) | b'N' as u16;

/// Yerel saat: (yıl, ay, gün, saat, dakika, saniye).
#[cfg(windows)]
pub fn local_time() -> (u16, u16, u16, u16, u16, u16) {
    let mut st: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st) };
    (st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond)
}

#[cfg(not(windows))]
pub fn local_time() -> (u16, u16, u16, u16, u16, u16) {
    (2026, 1, 1, 13, 0, 0)
}

/// Günün saati, kesirli (14.5 = 14:30).
pub fn local_hour() -> f32 {
    let t = local_time();
    t.3 as f32 + t.4 as f32 / 60.0 + t.5 as f32 / 3600.0
}

/// Uygulama simgesi: su mavisi bir daire içinde turuncu-beyaz bir balık (RGBA, düz alfa).
pub fn icon_rgba(size: u32) -> Vec<u8> {
    const SS: u32 = 4;
    let mut out = vec![0u8; (size * size * 4) as usize];
    let inside = |x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32| ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2) < 1.0;
    for py in 0..size {
        for px in 0..size {
            let mut acc = [0.0f32; 4];
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = (px as f32 + (sx as f32 + 0.5) / SS as f32) / size as f32;
                    let y = (py as f32 + (sy as f32 + 0.5) / SS as f32) / size as f32;
                    if !inside(x, y, 0.5, 0.5, 0.49, 0.49) {
                        continue;
                    }
                    // Zemin: yukarıdan aşağı koyulaşan su.
                    let mut c = [0.10 + 0.02 * (1.0 - y), 0.66 - 0.44 * y, 0.80 - 0.36 * y];
                    let body = inside(x, y, 0.45, 0.53, 0.27, 0.17);
                    let tail = x > 0.66 && x < 0.87 && (y - 0.53).abs() < (x - 0.66) * 0.72;
                    if body || tail {
                        c = [1.0, 0.54, 0.12];
                        if body && ((x - 0.39).abs() < 0.035 || (x - 0.56).abs() < 0.03) {
                            c = [1.0, 1.0, 1.0];
                        }
                    }
                    if inside(x, y, 0.28, 0.49, 0.034, 0.034) {
                        c = [0.05, 0.1, 0.16];
                    }
                    if inside(x, y, 0.21, 0.28, 0.04, 0.04) || inside(x, y, 0.3, 0.17, 0.027, 0.027) {
                        c = [0.86, 0.97, 1.0];
                    }
                    for i in 0..3 {
                        acc[i] += c[i];
                    }
                    acc[3] += 1.0;
                }
            }
            let i = ((py * size + px) * 4) as usize;
            if acc[3] > 0.0 {
                for k in 0..3 {
                    out[i + k] = (acc[k] / acc[3] * 255.0).round() as u8;
                }
                out[i + 3] = (acc[3] / (SS * SS) as f32 * 255.0).round() as u8;
            }
        }
    }
    out
}

/// Fleet fork: seconds since the last keyboard or mouse input in this session.
#[cfg(windows)]
pub fn idle_seconds() -> f32 {
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if unsafe { GetLastInputInfo(&mut info) } == 0 {
        return 0.0;
    }
    // Both are 32-bit millisecond tick counts; wrapping_sub survives the 49.7-day rollover.
    unsafe { GetTickCount() }.wrapping_sub(info.dwTime) as f32 / 1000.0
}

#[cfg(not(windows))]
pub fn idle_seconds() -> f32 {
    0.0
}

/// Bu sürecin bellek kullanımı: (çalışma kümesi, özel bellek), MB.
#[cfg(windows)]
pub fn process_memory_mb() -> (f32, f32) {
    #[repr(C)]
    struct Counters {
        cb: u32,
        page_faults: u32,
        peak_working_set: usize,
        working_set: usize,
        quota: [usize; 4],
        pagefile: usize,
        peak_pagefile: usize,
        private: usize,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn K32GetProcessMemoryInfo(process: *mut std::ffi::c_void, counters: *mut Counters, size: u32) -> i32;
        fn GetCurrentProcess() -> *mut std::ffi::c_void;
    }
    let mut c: Counters = unsafe { std::mem::zeroed() };
    c.cb = std::mem::size_of::<Counters>() as u32;
    if unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) } == 0 {
        return (0.0, 0.0);
    }
    (c.working_set as f32 / 1048576.0, c.private as f32 / 1048576.0)
}

#[cfg(not(windows))]
pub fn process_memory_mb() -> (f32, f32) {
    (0.0, 0.0)
}

/// Tanılama: `PC_AQUARIUM_MEM` ortam değişkeni tanımlıysa bellek kullanımını yazar.
pub fn memory_mark(stage_tr: &str, stage_en: &str) {
    if std::env::var_os("PC_AQUARIUM_MEM").is_some() {
        let (ws, private) = process_memory_mb();
        note!("bellek [{}]: çalışma kümesi {:.0} MB, özel {:.0} MB", "memory [{}]: working set {:.0} MB, private {:.0} MB", tr(stage_tr, stage_en), ws, private);
    }
}

// ---------------------------------------------------------------------------
// Dil
// ---------------------------------------------------------------------------

/// Metinler Türkçe mi? Tanılama çıktıları ve hata iletileri iki dilde yazılıdır: dil Türkçeyse
/// Türkçe, öteki bütün dillerde İngilizce çıkar. Arayüz metinleri için bkz. `crate::lang`.
pub fn is_turkish() -> bool {
    crate::lang::current() == crate::lang::Lang::Tr
}

pub fn pick<'a>(turkish: bool, tr: &'a str, en: &'a str) -> &'a str {
    if turkish {
        tr
    } else {
        en
    }
}

/// Geçerli dile göre iki metinden birini verir (dil Türkçe değilse İngilizcesini).
pub fn tr<'a>(tr: &'a str, en: &'a str) -> &'a str {
    pick(is_turkish(), tr, en)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_picks_between_the_two_texts() {
        assert_eq!(pick(true, "Bellek", "Memory"), "Bellek");
        assert_eq!(pick(false, "Bellek", "Memory"), "Memory");
    }

    #[test]
    fn titles_drop_the_exe_suffix_but_prefer_the_friendly_name() {
        let mut e = ProcEntry { key: "x".into(), name: "postgres.EXE".into(), detail: String::new(), category: Category::Dev, school: false, mem_mb: 1.0, cpu: 0.0, procs: 1, pid: 1, conns: 0, countries: Vec::new(), fresh: Vec::new(), net_bps: None, fleet: None };
        assert_eq!(e.title(), "postgres");
        e.name = "System".into();
        assert_eq!(e.title(), "System");
        e.detail = "Windows çekirdeği".into();
        assert_eq!(e.title(), "Windows çekirdeği");
    }
}
