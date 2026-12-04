//! Lampu belakang / light bar ("Back Zone"). Port `Page2` bagian backlight,
//! `Back_light_buf` dan `SerPort`: paket 17 byte lewat UART (COM, 115200 8N1).

use crate::audio::Capturer;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows_sys::Win32::Devices::Communication::*;
use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{CreateFileW, OPEN_EXISTING, WriteFile};

pub type Rgb = [u8; 3];

/// `Back_light_buf.COMMAND`.
mod cmd {
    pub const CLOSE: u8 = 0;
    pub const ALWAYS: u8 = 1;
    pub const BREATH: u8 = 2;
    pub const RHYTHM: u8 = 3;
    pub const JUMP: u8 = 4;
    pub const ROUND: u8 = 5;
    pub const COVER: u8 = 6;
    pub const SLICE: u8 = 7;
    pub const BALANCE: u8 = 8;
    pub const GAME: u8 = 9;
}

/// `BackLightMode` (Mode=6 → Default/mengikuti mode sistem).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum BackMode {
    Always,
    Breath,
    MusicRhythm,
    MusicJump,
    GameRound,
    GameCover,
    /// Efek PC (bukan firmware): warna dari `LightEngine`, dikirim sebagai Always berulang.
    Clock,
    Rainbow,
}

impl BackMode {
    pub fn from_index(i: u8) -> BackMode {
        match i {
            1 => BackMode::Breath,
            2 => BackMode::MusicRhythm,
            3 => BackMode::MusicJump,
            4 => BackMode::GameRound,
            5 => BackMode::GameCover,
            _ => BackMode::Always,
        }
    }

    pub fn is_music(self) -> bool {
        matches!(self, BackMode::MusicRhythm | BackMode::MusicJump)
    }

    /// Dianimasikan aplikasi (paket Always tiap 50 ms).
    pub fn is_engine(self) -> bool {
        matches!(self, BackMode::Clock | BackMode::Rainbow)
    }

    /// Indeks di `BackConfig::lights` (6 slot asli); mode PC memakai slot Always.
    pub fn slot(self) -> usize {
        if self.is_engine() { 0 } else { self as usize }
    }

    pub fn is_game(self) -> bool {
        matches!(self, BackMode::GameRound | BackMode::GameCover)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Light {
    pub rgb: Rgb,
    pub l: u8,
    /// Warna 2 (mode Game).
    pub back: Rgb,
    pub back_l: u8,
}

impl Default for Light {
    /// `InitBackLight`.
    fn default() -> Self {
        Light { rgb: [255, 255, 255], l: 100, back: [48, 235, 231], back_l: 100 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BackConfig {
    pub on: bool,
    /// `IsCustom`: false = Default (EC/mode sistem yang menentukan warna).
    pub custom: bool,
    pub mode: BackMode,
    /// Indeks = `BackMode as usize`.
    pub lights: [Light; 6],
}

impl Default for BackConfig {
    fn default() -> Self {
        BackConfig { on: true, custom: false, mode: BackMode::Always, lights: [Light::default(); 6] }
    }
}

impl BackConfig {
    pub fn light(&self) -> Light {
        self.lights[self.mode.slot()]
    }
}

/// `Back_light_buf.setBackLight` → 17 byte (checksum tidak diisi oleh aslinya).
pub fn packet(command: u8, rgb: Rgb, speed: u8, l: u8, audio: Option<[u8; 4]>) -> [u8; 17] {
    let mut p = [0u8; 17];
    p[0] = 52;
    p[1] = 14;
    p[2] = command;
    p[9] = speed;
    match command {
        cmd::ALWAYS | cmd::BREATH | 15 => {
            p[3] = rgb[0];
            p[5] = rgb[1];
            p[7] = rgb[2];
            p[10] = (l as f64 * 0.44) as u8;
        }
        cmd::RHYTHM | cmd::JUMP | cmd::ROUND | cmd::COVER => {
            p[3] = rgb[0];
            p[5] = rgb[1];
            p[7] = rgb[2];
            p[10] = (l as f64 * 0.44) as u8;
            let a = audio.unwrap_or_default();
            p[12..16].copy_from_slice(&a);
        }
        _ => {}
    }
    p
}

/// `setComData`.
pub fn build(cfg: &BackConfig, system_mode: u32, audio: [u8; 4]) -> Option<[u8; 17]> {
    if !cfg.on {
        let l = cfg.lights[0];
        return Some(packet(cmd::CLOSE, l.rgb, 200, l.l, None));
    }
    if !cfg.custom {
        let l = cfg.lights[0];
        let c = match system_mode {
            0 => cmd::SLICE,
            1 => cmd::BALANCE,
            2 => cmd::GAME,
            _ => return None,
        };
        return Some(packet(c, l.rgb, 1, l.l, None));
    }
    let l = cfg.light();
    Some(match cfg.mode {
        // Clock/Rainbow: warna awal; worker menimpanya tiap tick dari engine.
        BackMode::Always | BackMode::Clock | BackMode::Rainbow => packet(cmd::ALWAYS, l.rgb, 1, l.l, None),
        BackMode::Breath => packet(cmd::BREATH, l.rgb, 1, l.l, None),
        BackMode::GameRound => packet(cmd::ROUND, l.rgb, 4, l.l, Some([l.back[0], l.back[1], l.back[2], l.back_l])),
        BackMode::GameCover => packet(cmd::COVER, l.rgb, 4, l.l, Some([l.back[0], l.back[1], l.back[2], l.back_l])),
        BackMode::MusicRhythm => packet(cmd::RHYTHM, l.rgb, 1, l.l, Some(audio)),
        BackMode::MusicJump => packet(cmd::JUMP, l.rgb, 1, l.l, Some(audio)),
    })
}

// ------------------------------------------------------------ serial

pub struct Serial {
    h: HANDLE,
}

unsafe impl Send for Serial {}

impl Serial {
    pub fn open(port: &str) -> Result<Serial, String> {
        let path: Vec<u16> = format!("\\\\.\\{port}").encode_utf16().chain([0]).collect();
        unsafe {
            let h = CreateFileW(path.as_ptr(), GENERIC_READ | GENERIC_WRITE, 0, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut());
            if h == INVALID_HANDLE_VALUE {
                return Err(format!("{port}: {}", std::io::Error::last_os_error()));
            }
            let mut dcb: DCB = std::mem::zeroed();
            dcb.DCBlength = std::mem::size_of::<DCB>() as u32;
            GetCommState(h, &mut dcb);
            dcb.BaudRate = 115200;
            dcb.ByteSize = 8;
            dcb.Parity = NOPARITY;
            dcb.StopBits = ONESTOPBIT;
            dcb._bitfield = 1; // fBinary; DTR/RTS nonaktif, tanpa flow control (default .NET SerialPort)
            if SetCommState(h, &dcb) == 0 {
                let e = std::io::Error::last_os_error();
                CloseHandle(h);
                return Err(format!("{port}: {e}"));
            }
            let t = COMMTIMEOUTS { WriteTotalTimeoutConstant: 500, ..std::mem::zeroed() };
            SetCommTimeouts(h, &t);
            Ok(Serial { h })
        }
    }

    pub fn write(&self, data: &[u8]) -> Result<(), String> {
        let mut n = 0u32;
        let ok = unsafe { WriteFile(self.h, data.as_ptr(), data.len() as u32, &mut n, std::ptr::null_mut()) };
        if ok == 0 || n as usize != data.len() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(())
    }
}

impl Drop for Serial {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.h);
        }
    }
}

/// Port COM UART light bar (`Win32.GetCom`): `ACPI\PNP0501\SERIALIOUART1`.
pub fn find_port() -> Option<String> {
    let names = crate::wmi::query_strings(
        "root\\cimv2",
        "SELECT Name FROM Win32_PnPEntity WHERE PNPDeviceID='ACPI\\\\PNP0501\\\\SERIALIOUART1'",
        "Name",
    );
    let n = names.into_iter().next()?;
    let a = n.find('(')?;
    let b = n[a..].find(')')? + a;
    Some(n[a + 1..b].to_string())
}

// ------------------------------------------------------------ worker

pub struct BackShared {
    pub cfg: Mutex<BackConfig>,
    pub rev: AtomicU64,
    pub system_mode: AtomicU32,
    pub paused: AtomicBool,
    pub quit: AtomicBool,
    pub port: Mutex<Option<String>>,
    pub error: Mutex<Option<String>>,
    pub level: Mutex<[u8; 4]>,
    /// Spektrum untuk tampilan VU di UI (hanya terisi di mode Musik).
    pub bands: Mutex<[f32; crate::audio::BANDS]>,
}

impl BackShared {
    pub fn new(cfg: BackConfig) -> Arc<BackShared> {
        Arc::new(BackShared {
            cfg: Mutex::new(cfg),
            rev: AtomicU64::new(1),
            system_mode: AtomicU32::new(u32::MAX),
            paused: AtomicBool::new(false),
            quit: AtomicBool::new(false),
            port: Mutex::new(None),
            error: Mutex::new(None),
            level: Mutex::new([0; 4]),
            bands: Mutex::new([0.0; crate::audio::BANDS]),
        })
    }

    /// Kirim ulang paket (setara `StartAutoEvent`).
    pub fn poke(&self) {
        self.rev.fetch_add(1, Ordering::Relaxed);
    }

    pub fn update(&self, f: impl FnOnce(&mut BackConfig)) {
        f(&mut self.cfg.lock().unwrap());
        self.poke();
    }
}

pub fn spawn(shared: Arc<BackShared>) {
    std::thread::Builder::new().name("backlight".into()).spawn(move || run(shared)).expect("spawn backlight");
}

fn run(sh: Arc<BackShared>) {
    crate::wmi::init_thread();
    let mut serial: Option<Serial> = None;
    let mut last_send = Instant::now();
    let mut seen_rev = 0u64;
    let mut seen_mode = u32::MAX;
    let mut capture: Option<Capturer> = None;
    let mut next_music = Instant::now();
    let mut fx = crate::engine::LightEngine::new();
    fx.brightness = 100;

    while !sh.quit.load(Ordering::Relaxed) {
        if sh.paused.load(Ordering::Relaxed) {
            serial = None;
            capture = None;
            seen_rev = 0;
            std::thread::sleep(Duration::from_millis(100));
            continue;
        }
        let cfg = sh.cfg.lock().unwrap().clone();
        let sys_mode = sh.system_mode.load(Ordering::Relaxed);
        let rev = sh.rev.load(Ordering::Relaxed);
        let music = cfg.on && cfg.custom && cfg.mode.is_music();
        let effect = cfg.on && cfg.custom && cfg.mode.is_engine();
        let fx_mode = if cfg.mode == BackMode::Clock { crate::engine::Mode::Gradual } else { crate::engine::Mode::Rainbow };
        if effect && fx.mode != fx_mode {
            fx.mode = fx_mode;
            fx.reset();
        }

        // Tangkap audio hanya selama mode Musik aktif (StartSendMusicData).
        if music && capture.is_none() {
            capture = Some(Capturer::start());
        } else if !music && capture.is_some() {
            capture = None;
            *sh.level.lock().unwrap() = [0; 4];
            *sh.bands.lock().unwrap() = [0.0; crate::audio::BANDS];
        }

        let default_changed = !cfg.custom && cfg.on && sys_mode != seen_mode;
        let due_music = (music || effect) && Instant::now() >= next_music;
        if rev != seen_rev || default_changed || due_music {
            seen_rev = rev;
            seen_mode = sys_mode;
            let audio = capture.as_ref().map(|c| c.level()).unwrap_or_default();
            *sh.level.lock().unwrap() = audio;
            *sh.bands.lock().unwrap() = capture.as_ref().map(|c| c.bands()).unwrap_or_default();
            let pkt = if effect { Some(packet(cmd::ALWAYS, fx.state().rgb, 1, cfg.light().l, None)) } else { build(&cfg, sys_mode, audio) };
            if let Some(p) = pkt {
                if serial.is_none() {
                    let port = sh.port.lock().unwrap().clone();
                    match port.ok_or_else(|| "port COM light bar tidak ditemukan".to_string()).and_then(|p| Serial::open(&p)) {
                        Ok(s) => serial = Some(s),
                        Err(e) => *sh.error.lock().unwrap() = Some(e),
                    }
                }
                if let Some(s) = &serial {
                    match s.write(&p) {
                        Ok(()) => *sh.error.lock().unwrap() = None,
                        Err(e) => {
                            *sh.error.lock().unwrap() = Some(e);
                            serial = None;
                        }
                    }
                }
                last_send = Instant::now();
            }
            // SendComData: jeda 50 ms antar paket.
            next_music = Instant::now() + Duration::from_millis(50);
        }
        // Port ditutup setelah 10 detik tanpa pengiriman (dispatcherTimer asli).
        if serial.is_some() && last_send.elapsed() > Duration::from_secs(10) {
            serial = None;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packets() {
        assert_eq!(packet(cmd::ALWAYS, [255, 10, 20], 1, 100, None), [52, 14, 1, 255, 0, 10, 0, 20, 0, 1, 44, 0, 0, 0, 0, 0, 0]);
        assert_eq!(packet(cmd::CLOSE, [255, 255, 255], 200, 100, None), [52, 14, 0, 0, 0, 0, 0, 0, 0, 200, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(
            packet(cmd::COVER, [1, 2, 3], 4, 50, Some([48, 235, 231, 100])),
            [52, 14, 6, 1, 0, 2, 0, 3, 0, 4, 22, 0, 48, 235, 231, 100, 0]
        );
        let mut c = BackConfig::default();
        assert_eq!(build(&c, 2, [0; 4]).unwrap()[2], cmd::GAME);
        c.custom = true;
        c.mode = BackMode::Breath;
        assert_eq!(build(&c, 2, [0; 4]).unwrap()[2], cmd::BREATH);
        c.mode = BackMode::Rainbow;
        assert_eq!(build(&c, 2, [0; 4]).unwrap()[2], cmd::ALWAYS);
        assert_eq!(BackMode::Clock.slot(), 0);
    }
}
