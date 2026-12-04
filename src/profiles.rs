//! Profil di %APPDATA%\InfinixLight\profiles.json (format sama dengan versi Python).

use crate::engine::STROBE_PERIOD;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Profile {
    pub zone: String,
    pub mode: String,
    pub color: [u8; 3],
    pub brightness: f64,
    pub palette: Vec<[u8; 3]>,
    pub colors_per_cycle: usize,
    pub strobe_pattern: String,
    pub strobe_period: f64,
    pub cycle_speed: f64,
    /// Hanya dipakai untuk state terakhir (bukan bagian format Python).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lighting: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fps: Option<u32>,
    /// Warna tiap zona 1–4 (Always/Breath); None = semua sama dengan `color`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zone_colors: Option<[[u8; 3]; 4]>,
    /// Zone Wave: siklus kontinu (true) atau biasa (false).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zone_wave_smooth: Option<bool>,
}

impl Default for Profile {
    fn default() -> Self {
        Profile {
            zone: "keyboard".into(),
            mode: "always".into(),
            color: [255, 0, 0],
            brightness: 80.0,
            palette: Vec::new(),
            colors_per_cycle: 1,
            strobe_pattern: "phase".into(),
            strobe_period: STROBE_PERIOD,
            cycle_speed: 1.0,
            lighting: None,
            fps: None,
            zone_colors: None,
            zone_wave_smooth: None,
        }
    }
}

pub fn folder() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| ".".into());
    base.join("InfinixLight")
}

fn profiles_path() -> PathBuf {
    folder().join("profiles.json")
}

fn last_state_path() -> PathBuf {
    folder().join("last_state.json")
}

fn load_raw() -> BTreeMap<String, Value> {
    std::fs::read_to_string(profiles_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn names() -> Vec<String> {
    load_raw().into_keys().collect()
}

pub fn load(name: &str) -> Option<Profile> {
    load_raw().remove(name).and_then(|v| serde_json::from_value(v).ok())
}

fn write_json(path: &PathBuf, value: &impl Serialize) -> Result<(), String> {
    std::fs::create_dir_all(folder()).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())
}

pub fn save(name: &str, p: &Profile) -> Result<PathBuf, String> {
    let mut all = load_raw();
    let mut p = p.clone();
    p.lighting = None;
    p.fps = None;
    all.insert(name.to_string(), serde_json::to_value(p).map_err(|e| e.to_string())?);
    let path = profiles_path();
    write_json(&path, &all)?;
    Ok(path)
}

pub fn load_last() -> Option<Profile> {
    let s = std::fs::read_to_string(last_state_path()).ok()?;
    serde_json::from_str(&s).ok()
}

pub fn save_last(p: &Profile) {
    let _ = write_json(&last_state_path(), p);
}
