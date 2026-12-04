//! Thread latar yang memegang koneksi USB: menerapkan setelan, keep-alive,
//! dan mengirim frame animasi. Tetap jalan saat jendela disembunyikan ke tray.

use crate::device::{self, Backend};
use crate::engine::{self, LightEngine, Mode};
use crate::protocol::{self, FwMode, Rgb, Zone, FRAME_LEN};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Firmware mematikan RGB ~15 detik setelah command terakhir.
const KEEPALIVE: Duration = Duration::from_millis(2500);
/// Jeda debounce sebelum setelan diterapkan (sama dengan aslinya).
const APPLY_DELAY: Duration = Duration::from_millis(140);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Ok,
    Error,
    Info,
}

#[derive(Clone)]
pub struct Settings {
    pub zone: Zone,
    pub mode: Mode,
    pub color: Rgb,
    /// Warna zona 1–4 untuk Always/Breath.
    pub zone_colors: [Rgb; 4],
    pub brightness: u8,
    pub fps: u32,
    pub lighting: bool,
    pub rev: u64,
}

pub struct Shared {
    pub settings: Mutex<Settings>,
    pub engine: Mutex<LightEngine>,
    pub status: Mutex<Option<(String, Tone)>>,
    pub backend: Mutex<Option<&'static str>>,
    pub quit: AtomicBool,
    /// Jangan sentuh USB (mis. ControlCenter asli masih berjalan).
    pub paused: AtomicBool,
    /// Frame lain (kontrol kipas) yang harus dikirim secepatnya.
    pub extra: Mutex<Vec<[u8; FRAME_LEN]>>,
    pub repaint: Mutex<Option<Box<dyn Fn() + Send>>>,
    /// Warna (sudah dikali kecerahan) yang terakhir benar-benar terkirim ke
    /// tiap zona hardware — sumber pratinjau keyboard agar sama dengan aslinya.
    pub shown: Mutex<[Rgb; 4]>,
}

impl Shared {
    pub fn new(settings: Settings) -> Arc<Shared> {
        Arc::new(Shared {
            settings: Mutex::new(settings),
            engine: Mutex::new(LightEngine::new()),
            status: Mutex::new(None),
            backend: Mutex::new(None),
            quit: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            extra: Mutex::new(Vec::new()),
            repaint: Mutex::new(None),
            shown: Mutex::new([[0; 3]; 4]),
        })
    }

    pub fn send_extra(&self, frame: [u8; FRAME_LEN]) {
        self.extra.lock().unwrap().push(frame);
    }

    pub fn log(&self, msg: impl Into<String>, tone: Tone) {
        *self.status.lock().unwrap() = Some((msg.into(), tone));
        if let Some(f) = self.repaint.lock().unwrap().as_ref() {
            f();
        }
    }
}

/// Frame Always/Breath: satu frame Keyboard bila semua zona sewarna, selain itu 4 zona.
fn zone_targets(s: &Settings, level: f64) -> Vec<(Zone, Rgb, f64)> {
    let c = s.zone_colors;
    if c.iter().all(|&x| x == c[0]) {
        vec![(Zone::Keyboard, c[0], level)]
    } else {
        Zone::SPLIT.iter().zip(c).map(|(&z, rgb)| (z, rgb, level)).collect()
    }
}

pub fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

struct Worker {
    shared: Arc<Shared>,
    dev: Option<Box<dyn Backend>>,
}

impl Worker {
    /// Catat warna yang tampil di zona (Keyboard = keempat zona).
    fn show(&self, zone: Zone, rgb: Rgb, level: f64) {
        let k = (level / 100.0).clamp(0.0, 1.0);
        let c = rgb.map(|v| (v as f64 * k).round() as u8);
        let mut s = self.shared.shown.lock().unwrap();
        match Zone::SPLIT.iter().position(|&z| z == zone) {
            Some(i) => s[i] = c,
            None => *s = [c; 4],
        }
    }

    fn send(&mut self, frame: &[u8; FRAME_LEN]) -> Result<(), String> {
        if self.dev.is_none() {
            let prefer = std::env::var("INFINIX_LIGHT_BACKEND").ok();
            let d = device::open(prefer.as_deref()).map_err(|e| format!("USB: {e}"))?;
            *self.shared.backend.lock().unwrap() = Some(d.name());
            self.dev = Some(d);
        }
        let r = self.dev.as_mut().unwrap().write(&protocol::usb_payload(frame));
        if r.is_err() {
            // Buka ulang di percobaan berikutnya (mis. setelah sleep/resume).
            self.dev = None;
            *self.shared.backend.lock().unwrap() = None;
        }
        r
    }

    fn send_all(&mut self, frames: &[[u8; FRAME_LEN]]) -> Result<(), String> {
        for f in frames {
            self.send(f)?;
        }
        // "open" ber-command keyboard penuh menimpa warna per zona; untuk frame
        // zona cukup kirim ulang (seperti Breath, yang sudah terbukti di hardware).
        if frames.len() == 1 { self.send(&protocol::open_frame()) } else { Ok(()) }
    }

    fn turn_off(&mut self) {
        let mut res = Ok(());
        for zone in [Zone::Keyboard].into_iter().chain(Zone::SPLIT) {
            res = res.and_then(|_| self.send(&protocol::zone_frame(zone, FwMode::Off, [0; 3], 0.0)));
        }
        if res.is_ok() {
            self.show(Zone::Keyboard, [0; 3], 0.0);
        }
        match res {
            Ok(()) => self.shared.log(crate::lang::x("Keyboard light off.", "Lampu keyboard dimatikan."), Tone::Ok),
            Err(e) => self.shared.log(format!("RGB: {e}"), Tone::Error),
        }
    }

    fn engine_frame(&mut self, s: &Settings) -> Result<(), String> {
        let st = {
            let mut e = self.shared.engine.lock().unwrap();
            e.zone_colors = s.zone_colors;
            e.state()
        };
        let multi = st.zones.is_some() || st.blocks.is_some();
        if s.mode.per_zone() && !multi {
            // Breath: kecerahan dari engine, warna dari masing-masing zona.
            for (zone, rgb, level) in zone_targets(s, st.brightness) {
                self.send(&protocol::zone_frame(zone, FwMode::Always, rgb, level))?;
                self.show(zone, rgb, level);
            }
            return Ok(());
        }
        if s.zone == Zone::Keyboard && !multi {
            self.send(&protocol::zone_frame(Zone::Keyboard, FwMode::Always, st.rgb, st.brightness))?;
            self.show(Zone::Keyboard, st.rgb, st.brightness);
            return Ok(());
        }
        for (zone, rgb, level) in engine::zone_frames(&st) {
            // ZoneWave: zona terpilih hanya untuk mengedit warna, semua zona tetap dikirim.
            if s.zone == Zone::Keyboard || s.zone == zone || s.mode == Mode::ZoneWave {
                self.send(&protocol::zone_frame(zone, FwMode::Always, rgb, level))?;
                self.show(zone, rgb, level);
            }
        }
        Ok(())
    }

    fn run(mut self) {
        let mut seen_rev = u64::MAX;
        let mut changed_at = Instant::now();
        let mut pending = false;
        let mut last_frame: Option<Vec<[u8; FRAME_LEN]>> = None;
        let mut next_keepalive = Instant::now();
        let mut next_engine = Instant::now();
        let mut engine_error: Option<String> = None;

        while !self.shared.quit.load(Ordering::Relaxed) {
            if self.shared.paused.load(Ordering::Relaxed) {
                if self.dev.take().is_some() {
                    *self.shared.backend.lock().unwrap() = None;
                }
                seen_rev = u64::MAX;
                last_frame = None;
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            let extra: Vec<_> = std::mem::take(&mut *self.shared.extra.lock().unwrap());
            for f in extra {
                if let Err(e) = self.send(&f) {
                    self.shared.log(format!("USB: {e}"), Tone::Error);
                }
            }
            let s = self.shared.settings.lock().unwrap().clone();
            let now = Instant::now();
            if s.rev != seen_rev {
                seen_rev = s.rev;
                changed_at = now;
                pending = true;
            }

            if !s.lighting {
                if pending {
                    pending = false;
                    last_frame = None;
                    self.turn_off();
                }
            } else if s.mode.is_engine() {
                if pending {
                    pending = false;
                    last_frame = None;
                    self.shared.log(format!("{}: {}", crate::lang::t(crate::lang::K::KeyboardZone), s.mode.label()), Tone::Info);
                }
                if now >= next_engine {
                    next_engine = now + Duration::from_secs_f64(1.0 / s.fps.clamp(5, 60) as f64);
                    match self.engine_frame(&s) {
                        Ok(()) => engine_error = None,
                        Err(e) => {
                            let msg = format!("Engine: {e}");
                            if engine_error.as_ref() != Some(&msg) {
                                self.shared.log(msg.clone(), Tone::Error);
                                engine_error = Some(msg);
                            }
                            next_engine = now + Duration::from_secs(1);
                        }
                    }
                }
            } else if pending && now.duration_since(changed_at) >= APPLY_DELAY {
                pending = false;
                let targets = zone_targets(&s, s.brightness as f64);
                let frames: Vec<_> = targets.iter().map(|&(z, c, l)| protocol::zone_frame(z, FwMode::Always, c, l)).collect();
                match self.send_all(&frames) {
                    Ok(()) => {
                        for &(z, c, l) in &targets {
                            self.show(z, c, l);
                        }
                        last_frame = Some(frames);
                        self.shared.log(
                            format!("{}: {}, {}, {}%", crate::lang::t(crate::lang::K::KeyboardZone), s.mode.label(), hex(s.color), s.brightness),
                            Tone::Ok,
                        );
                    }
                    Err(e) => {
                        last_frame = None;
                        self.shared.log(format!("RGB: {e}"), Tone::Error);
                    }
                }
                next_keepalive = now + KEEPALIVE;
            } else if let Some(frames) = last_frame.as_ref().filter(|_| now >= next_keepalive).cloned() {
                // Keep-alive: kirim ulang frame + "open" agar firmware tidak auto-close.
                if let Err(e) = self.send_all(&frames) {
                    self.shared.log(format!("Keep-alive: {e}"), Tone::Error);
                }
                next_keepalive = now + KEEPALIVE;
            }
            std::thread::sleep(Duration::from_millis(4));
        }
    }
}

pub fn spawn(shared: Arc<Shared>) -> std::thread::JoinHandle<()> {
    std::thread::Builder::new()
        .name("usb-worker".into())
        .spawn(move || Worker { shared, dev: None }.run())
        .expect("spawn worker")
}
