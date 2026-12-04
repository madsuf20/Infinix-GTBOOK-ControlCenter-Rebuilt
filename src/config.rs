//! Setelan aplikasi di %APPDATA%\InfinixControlCenter\config.json.
//! Saat pertama jalan, setelan diambil dari ControlCenter asli
//! (`config.ini` + `LightConfig.dat` protobuf) bila ada.

use crate::backlight::{BackConfig, BackMode, Light};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const CC_DIR: &str = r"C:\Program Files\ControlCenter";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Kode bahasa (`en-US`, `id`, …); kosong = ikuti sistem.
    pub language: String,
    pub auto_start: bool,
    pub win_key_lock: bool,
    pub back: BackConfig,
    /// Mode light bar kustom terakhir sebelum pindah ke Default (`Light/BackMode`).
    pub back_mode_saved: Option<BackMode>,
    /// Warna terakhir yang dipilih di color picker (terbaru di depan).
    pub recent_colors: Vec<[u8; 3]>,
    /// Custom Profile (aturan otomatis) & game manual.
    pub auto: crate::automation::AutoConfig,
    /// Mode warna layar (indeks `display::PRESETS`), aktif bila `display_on`.
    pub display_on: bool,
    pub display_preset: usize,
}

impl Default for Config {
    fn default() -> Self {
        // Aslinya "no config item" untuk AutoStart dianggap aktif.
        Config { language: String::new(), auto_start: true, win_key_lock: false, back: BackConfig::default(), back_mode_saved: None, recent_colors: Vec::new(), auto: Default::default(), display_on: false, display_preset: 0 }
    }
}

pub fn folder() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| ".".into());
    base.join("InfinixControlCenter")
}

fn path() -> PathBuf {
    folder().join("config.json")
}

pub fn load() -> Config {
    if let Some(mut c) = std::fs::read_to_string(path()).ok().and_then(|s| serde_json::from_str::<Config>(&s).ok()) {
        if c.auto.migrate() {
            save(&c);
        }
        return c;
    }
    let c = import_control_center(Path::new(CC_DIR)).unwrap_or_default();
    save(&c);
    c
}

pub fn save(c: &Config) {
    let _ = std::fs::create_dir_all(folder());
    if let Ok(s) = serde_json::to_string_pretty(c) {
        let _ = std::fs::write(path(), s);
    }
}

// ------------------------------------------------------------ impor

fn ini_get(text: &str, section: &str, key: &str) -> Option<String> {
    let mut in_sec = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') && l.ends_with(']') {
            in_sec = l[1..l.len() - 1].eq_ignore_ascii_case(section);
        } else if in_sec {
            if let Some((k, v)) = l.split_once('=') {
                if k.trim().eq_ignore_ascii_case(key) {
                    return Some(v.trim().to_string());
                }
            }
        }
    }
    None
}

fn varint(d: &[u8], i: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    let mut sh = 0;
    loop {
        let b = *d.get(*i)?;
        *i += 1;
        v |= ((b & 0x7f) as u64) << sh;
        sh += 7;
        if b < 0x80 {
            return Some(v);
        }
    }
}

/// Satu `Light_Infinix`: field 1-4 (backR,G,B,L) di sub-pesan field 8,
/// lalu 1 Class, 2 Switch, 3 Mode, 4 R, 5 G, 6 B, 7 L.
#[derive(Default, Debug, Clone, Copy)]
struct LightRec {
    class: u8,
    switch: u8,
    mode: u8,
    rgb: [u8; 3],
    l: u8,
    back: [u8; 3],
    back_l: u8,
}

fn parse_fields(d: &[u8], mut f: impl FnMut(u64, Option<u64>, &[u8])) -> Option<()> {
    let mut i = 0;
    while i < d.len() {
        let key = varint(d, &mut i)?;
        match key & 7 {
            0 => {
                let v = varint(d, &mut i)?;
                f(key >> 3, Some(v), &[]);
            }
            2 => {
                let n = varint(d, &mut i)? as usize;
                let s = d.get(i..i + n)?;
                i += n;
                f(key >> 3, None, s);
            }
            _ => return None,
        }
    }
    Some(())
}

fn parse_light_config(d: &[u8]) -> Option<Vec<LightRec>> {
    let mut out = Vec::new();
    parse_fields(d, |field, _, bytes| {
        if field != 1 {
            return;
        }
        let mut r = LightRec::default();
        let _ = parse_fields(bytes, |f, v, b| match (f, v) {
            (1, Some(v)) => r.class = v as u8,
            (2, Some(v)) => r.switch = v as u8,
            (3, Some(v)) => r.mode = v as u8,
            (4, Some(v)) => r.rgb[0] = v as u8,
            (5, Some(v)) => r.rgb[1] = v as u8,
            (6, Some(v)) => r.rgb[2] = v as u8,
            (7, Some(v)) => r.l = v as u8,
            (8, None) => {
                let _ = parse_fields(b, |g, w, _| match (g, w) {
                    (1, Some(w)) => r.back[0] = w as u8,
                    (2, Some(w)) => r.back[1] = w as u8,
                    (3, Some(w)) => r.back[2] = w as u8,
                    (4, Some(w)) => r.back_l = w as u8,
                    _ => {}
                });
            }
            _ => {}
        });
        out.push(r);
    })?;
    (out.len() >= 28).then_some(out)
}

pub fn import_control_center(dir: &Path) -> Option<Config> {
    let ini = std::fs::read_to_string(dir.join("config.ini")).ok();
    let dat = std::fs::read(dir.join("LightConfig.dat")).ok();
    if ini.is_none() && dat.is_none() {
        return None;
    }
    let mut c = Config::default();
    if let Some(ini) = &ini {
        if let Some(l) = ini_get(ini, "system", "language") {
            c.language = l;
        }
        if let Some(a) = ini_get(ini, "System", "AutoStart") {
            c.auto_start = a == "Y";
        }
        c.win_key_lock = ini_get(ini, "HotKey", "Windows").as_deref() == Some("Y");
        c.back.custom = ini_get(ini, "system", "IsCustom").as_deref() == Some("Y");
        c.back_mode_saved = ini_get(ini, "Light", "BackMode").and_then(|m| m.parse().ok()).map(BackMode::from_index);
    }
    if let Some(recs) = dat.as_deref().and_then(parse_light_config) {
        let base = &recs[22];
        c.back.on = base.switch == 1;
        if base.mode <= 5 {
            c.back.mode = BackMode::from_index(base.mode);
        } else if let Some(m) = c.back_mode_saved {
            c.back.mode = m;
        }
        if ini.is_none() {
            c.back.custom = base.mode <= 5;
        }
        for (i, r) in recs[22..28].iter().enumerate() {
            c.back.lights[i] = Light { rgb: r.rgb, l: r.l, back: r.back, back_l: r.back_l };
        }
    }
    Some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_real_file_if_present() {
        if let Some(c) = import_control_center(Path::new(CC_DIR)) {
            println!("{c:?}");
        }
    }

    #[test]
    fn protobuf_record() {
        // Rekaman ke-22 dari LightConfig.dat asli.
        let rec: Vec<u8> = [
            &[0x0a, 0x1d][..],
            &[0x42, 0x0a, 0x08, 0x30, 0x10, 0xeb, 0x01, 0x18, 0xe7, 0x01, 0x20, 0x64],
            &[0x08, 0x16, 0x10, 0x01, 0x18, 0x05, 0x20, 0xff, 0x01, 0x28, 0xff, 0x01, 0x30, 0xff, 0x01, 0x38, 0x64],
        ]
        .concat();
        let mut all = Vec::new();
        for _ in 0..28 {
            all.extend_from_slice(&rec);
        }
        let r = parse_light_config(&all).unwrap();
        let x = r[22];
        assert_eq!((x.class, x.switch, x.mode, x.rgb, x.l, x.back, x.back_l), (22, 1, 5, [255; 3], 100, [48, 235, 231], 100));
    }
}

// ------------------------------------------------------------ global

static GLOBAL: std::sync::Mutex<Option<Config>> = std::sync::Mutex::new(None);

pub fn init(c: Config) {
    *GLOBAL.lock().unwrap() = Some(c);
}

pub fn get() -> Config {
    GLOBAL.lock().unwrap().clone().unwrap_or_default()
}

/// Ubah setelan global lalu simpan ke disk.
pub fn update(f: impl FnOnce(&mut Config)) {
    let mut g = GLOBAL.lock().unwrap();
    let c = g.get_or_insert_with(Config::default);
    f(c);
    save(c);
}
