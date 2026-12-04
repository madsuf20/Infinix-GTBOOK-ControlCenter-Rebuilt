//! Custom Profile (aturan otomatis per game / sumber daya) & Game Library.
//!
//! Aturan dievaluasi di `App::logic` (tetap berjalan walau jendela di tray);
//! hub memindai proses tiap 2 detik dan membangunkan UI.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Aksi lampu saat pakai baterai.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum BatteryLight {
    Keep,
    /// Batasi kecerahan keyboard ke persen ini.
    Dim(u8),
    Off,
}

/// Profil skenario (ala Armoury "Scenario Profiles"): diterapkan selama salah
/// satu aplikasi tertaut berjalan, dibatalkan saat semuanya ditutup.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameRule {
    pub enabled: bool,
    pub name: String,
    /// Lama (satu target); dipindah ke `apps` oleh `AutoConfig::migrate`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub target: String,
    /// Folder instalasi (semua exe di dalamnya) atau path/nama `.exe`.
    pub apps: Vec<String>,
    /// Mode operasi saat dicolok: 0 Office, 1 Performance, 2 Gaming; None = tidak diubah.
    pub perf: Option<u8>,
    /// Mode operasi saat pakai baterai.
    pub perf_battery: Option<u8>,
    /// Nama profil lampu (profiles.json); None = tidak diubah.
    pub light: Option<String>,
    /// Kecerahan keyboard (%); None = tidak diubah.
    pub kb_brightness: Option<u8>,
    /// Kunci tombol Windows; None = tidak diubah.
    pub win_key_lock: Option<bool>,
    /// Mode warna layar (`display::PRESETS`); None = tidak diubah.
    pub display: Option<usize>,
}

impl Default for GameRule {
    fn default() -> Self {
        GameRule {
            enabled: true,
            name: String::new(),
            target: String::new(),
            apps: Vec::new(),
            perf: Some(2),
            perf_battery: None,
            light: None,
            kb_brightness: None,
            win_key_lock: None,
            display: None,
        }
    }
}

/// `target` (folder atau path/nama exe) cocok dengan salah satu proses berjalan?
pub fn target_matches(target: &str, running: &[String]) -> bool {
    let t = target.trim().trim_end_matches('\\').to_lowercase();
    if t.is_empty() {
        return false;
    }
    if t.ends_with(".exe") {
        if t.contains('\\') {
            running.iter().any(|p| *p == t)
        } else {
            running.iter().any(|p| p.rsplit('\\').next() == Some(t.as_str()))
        }
    } else {
        let dir = format!("{t}\\");
        running.iter().any(|p| p.starts_with(&dir))
    }
}

impl GameRule {
    /// `running` = path exe lengkap (huruf kecil) proses yang berjalan.
    pub fn matches(&self, running: &[String]) -> bool {
        self.enabled && self.apps.iter().any(|a| target_matches(a, running))
    }

    /// Mode operasi untuk sumber daya saat ini.
    pub fn perf_for(&self, charging: bool) -> Option<u8> {
        if charging { self.perf } else { self.perf_battery }
    }

    pub fn links(&self, target: &str) -> bool {
        self.apps.iter().any(|a| a.eq_ignore_ascii_case(target))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PowerRule {
    pub enabled: bool,
    pub perf: Option<u8>,
    pub light: BatteryLight,
}

impl Default for PowerRule {
    fn default() -> Self {
        PowerRule { enabled: false, perf: Some(0), light: BatteryLight::Dim(30) }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoConfig {
    pub games: Vec<GameRule>,
    pub power: PowerRule,
    /// Game yang ditambahkan manual ke Game Library.
    pub custom_games: Vec<CustomGame>,
    /// Game Library: target game favorit & waktu terakhir dimainkan lewat aplikasi (detik Unix).
    pub favorites: Vec<String>,
    pub last_played: std::collections::BTreeMap<String, u64>,
}

impl AutoConfig {
    /// Format lama: satu `target` per aturan, mode sama untuk baterai/dicolok.
    pub fn migrate(&mut self) -> bool {
        let mut changed = false;
        for g in &mut self.games {
            if !g.target.is_empty() {
                g.apps.push(std::mem::take(&mut g.target));
                g.perf_battery = g.perf;
                changed = true;
            }
        }
        changed
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CustomGame {
    pub name: String,
    pub exe: String,
}

/// Konteks otomatis yang sedang aktif.
#[derive(Clone, Debug, PartialEq)]
pub enum Context {
    Normal,
    /// (indeks profil, sedang dicolok) — ganti sumber daya = terapkan ulang mode operasi.
    Game(usize, bool),
    Battery,
}

pub fn context(cfg: &AutoConfig, running: &[String], charging: bool) -> Context {
    if let Some(i) = cfg.games.iter().position(|g| g.matches(running)) {
        return Context::Game(i, charging);
    }
    if cfg.power.enabled && !charging {
        return Context::Battery;
    }
    Context::Normal
}

// ---------------------------------------------------------------- Game Library

#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Steam(String),
    /// AppName Epic.
    Epic(String),
    Custom,
}

#[derive(Clone, Debug)]
pub struct Game {
    pub name: String,
    pub source: Source,
    /// Folder instalasi (Steam/Epic) atau path exe (manual) — dipakai sebagai target aturan.
    pub target: String,
    /// Gambar sampul lokal (Steam librarycache), jika ada.
    pub cover: Option<PathBuf>,
    /// Terakhir dimainkan (detik Unix; Steam `LastPlayed`), 0 = tidak diketahui.
    pub last_played: u64,
}

/// Nilai berkutip dari satu baris VDF/ACF: `"key"  "value"`.
fn kv(line: &str) -> Option<(String, String)> {
    let parts: Vec<&str> = line.split('"').collect();
    (parts.len() >= 5).then(|| (parts[1].to_lowercase(), parts[3].replace("\\\\", "\\")))
}

fn steam_root() -> Option<PathBuf> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let mut buf = [0u16; 512];
    let mut len = (buf.len() * 2) as u32;
    let ok = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, wide(r"Software\Valve\Steam").as_ptr(), wide("SteamPath").as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len)
    } == 0;
    let p = if ok {
        let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
        PathBuf::from(String::from_utf16_lossy(&buf[..n]).replace('/', "\\"))
    } else {
        PathBuf::from(r"C:\Program Files (x86)\Steam")
    };
    p.is_dir().then_some(p)
}

fn steam_games() -> Vec<Game> {
    let Some(root) = steam_root() else { return Vec::new() };
    let mut libs = vec![root.clone()];
    if let Ok(t) = std::fs::read_to_string(root.join(r"steamapps\libraryfolders.vdf")) {
        libs.extend(t.lines().filter_map(kv).filter(|(k, _)| k == "path").map(|(_, v)| PathBuf::from(v)));
    }
    libs.sort();
    libs.dedup();
    let mut out = Vec::new();
    for lib in libs {
        let Ok(rd) = std::fs::read_dir(lib.join("steamapps")) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                continue;
            }
            let Ok(t) = std::fs::read_to_string(e.path()) else { continue };
            let (mut id, mut title, mut dir, mut last) = (String::new(), String::new(), String::new(), 0u64);
            for (k, v) in t.lines().filter_map(kv) {
                match k.as_str() {
                    "appid" if id.is_empty() => id = v,
                    "name" if title.is_empty() => title = v,
                    "installdir" if dir.is_empty() => dir = v,
                    "lastplayed" => last = v.parse().unwrap_or(0),
                    _ => {}
                }
            }
            // Bukan game: runtime & alat Steam.
            if id.is_empty() || title.starts_with("Steamworks") || title.starts_with("Proton") || id == "228980" {
                continue;
            }
            let cache = root.join(r"appcache\librarycache");
            let cover = [cache.join(&id).join("header.jpg"), cache.join(format!("{id}_header.jpg"))].into_iter().find(|p| p.is_file());
            out.push(Game { name: title, source: Source::Steam(id), target: lib.join(r"steamapps\common").join(dir).to_string_lossy().into(), cover, last_played: last });
        }
    }
    out
}

fn epic_games() -> Vec<Game> {
    let dir = Path::new(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests");
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    rd.flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "item"))
        .filter_map(|e| serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(e.path()).ok()?).ok())
        .filter_map(|v| {
            Some(Game {
                name: v["DisplayName"].as_str()?.to_string(),
                source: Source::Epic(v["AppName"].as_str()?.to_string()),
                target: v["InstallLocation"].as_str()?.replace('/', "\\"),
                cover: None,
                last_played: 0,
            })
        })
        .collect()
}

/// Semua game terpasang (Steam + Epic + manual), urut nama.
pub fn scan(custom: &[CustomGame]) -> Vec<Game> {
    let mut v = steam_games();
    v.extend(epic_games());
    v.extend(custom.iter().map(|c| Game { name: c.name.clone(), source: Source::Custom, target: c.exe.clone(), cover: None, last_played: 0 }));
    v.sort_by_key(|g| g.name.to_lowercase());
    v
}

fn shell_open(target: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let dir = Path::new(target).parent().map(|p| wide(&p.to_string_lossy()));
    let r = unsafe {
        ShellExecuteW(std::ptr::null_mut(), wide("open").as_ptr(), wide(target).as_ptr(), std::ptr::null(), dir.as_ref().map_or(std::ptr::null(), |d| d.as_ptr()), SW_SHOWNORMAL)
    };
    // ShellExecute: nilai > 32 berarti sukses.
    if r as usize > 32 { Ok(()) } else { Err(format!("ShellExecute gagal ({})", r as usize)) }
}

pub fn launch(g: &Game) -> Result<(), String> {
    match &g.source {
        Source::Steam(id) => shell_open(&format!("steam://rungameid/{id}")),
        Source::Epic(app) => shell_open(&format!("com.epicgames.launcher://apps/{app}?action=launch&silent=true")),
        Source::Custom => shell_open(&g.target),
    }
}

/// Dialog "Open" untuk memilih file .exe.
pub fn pick_exe() -> Option<PathBuf> {
    pick_file("Program (*.exe)\0*.exe\0\0")
}

/// Dialog "Open"; `filter` berformat Win32 ("Nama\0*.ext\0\0").
pub fn pick_file(filter: &str) -> Option<PathBuf> {
    use windows_sys::Win32::UI::Controls::Dialogs::{GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW};
    let filter: Vec<u16> = filter.encode_utf16().collect();
    let mut file = [0u16; 1024];
    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = file.as_mut_ptr();
    ofn.nMaxFile = file.len() as u32;
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST;
    if unsafe { GetOpenFileNameW(&mut ofn) } == 0 {
        return None;
    }
    let n = file.iter().position(|&c| c == 0).unwrap_or(0);
    Some(PathBuf::from(String::from_utf16_lossy(&file[..n])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_matching() {
        let running = vec![r"d:\steamlibrary\steamapps\common\elden ring\game\eldenring.exe".to_string(), r"c:\windows\explorer.exe".to_string()];
        let mut r = GameRule { apps: vec![r"D:\SteamLibrary\steamapps\common\ELDEN RING".into()], ..Default::default() };
        assert!(r.matches(&running));
        r.apps = vec![r"D:\SteamLibrary\steamapps\common\ELDEN".into()]; // awalan folder lain tidak boleh cocok
        assert!(!r.matches(&running));
        r.apps.push("eldenring.exe".into());
        assert!(r.matches(&running));
        r.enabled = false;
        assert!(!r.matches(&running));
        // migrasi format lama
        let mut cfg = AutoConfig { games: vec![GameRule { target: "x.exe".into(), perf: Some(1), ..Default::default() }], ..Default::default() };
        assert!(cfg.migrate());
        assert_eq!((cfg.games[0].apps.clone(), cfg.games[0].perf_battery), (vec!["x.exe".to_string()], Some(1)));
        assert_eq!(cfg.games[0].perf_for(false), Some(1));
        let cfg = AutoConfig { power: PowerRule { enabled: true, ..Default::default() }, ..Default::default() };
        assert_eq!(context(&cfg, &running, false), Context::Battery);
        assert_eq!(context(&cfg, &running, true), Context::Normal);
    }

    #[test]
    fn vdf_kv() {
        assert_eq!(kv("\t\t\"path\"\t\t\"D:\\\\SteamLibrary\""), Some(("path".into(), "D:\\SteamLibrary".into())));
        assert_eq!(kv("\t{"), None);
    }
}
