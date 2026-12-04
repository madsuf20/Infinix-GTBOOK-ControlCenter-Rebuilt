//! Thread hardware: memegang koneksi EC (WMI), menjalankan perintah UI secara
//! berurutan, dan polling status tiap detik (setara `GetSystemMode`,
//! `ExecuteAsync`, `GetInfo`, `GetStatus` di ControlCenter).

use crate::backlight::BackShared;
use crate::ec::Ec;
use crate::monitor::{Counters, StaticInfo, Usage};
use crate::protocol;
use crate::worker::Shared;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
pub enum Cmd {
    /// 0 Office, 1 Performance, 2 Gaming.
    PerfMode(u8),
    FanFull(bool),
    UsbCharge(bool),
    /// 1 dGPU, 2 Dinamis, 3 iGPU.
    GpuMode(u8),
    KeyLight(bool),
    BackLight(bool),
    /// Light bar: true = Default (EC), false = Kustom.
    LightPageDefault(bool),
}

#[derive(Clone, Default, Debug)]
pub struct HwState {
    pub admin: bool,
    pub ec_ok: bool,
    pub ec_error: Option<String>,
    /// ControlCenter asli sedang berjalan → semua akses hardware ditahan.
    pub cc_running: bool,
    pub perf_mode: Option<u32>,
    pub fan_full: bool,
    pub usb_charge: bool,
    pub gpu_mode: u32,
    pub cpu_temp: u32,
    pub gpu_temp: u32,
    pub cpu_fan: f64,
    pub gpu_fan: f64,
    pub cpu_fan_max: f64,
    pub gpu_fan_max: f64,
    pub usage: Usage,
    pub info: StaticInfo,
    pub battery: u8,
    pub charging: bool,
    /// Path exe (huruf kecil) proses yang berjalan, untuk Custom Profile.
    pub running: Vec<String>,
    pub ec_version: String,
    /// Status saklar dari EC[94] saat start (true = menyala).
    pub kb_light_on: Option<bool>,
    pub back_light_on: Option<bool>,
}

pub struct Hub {
    tx: Mutex<Sender<Cmd>>,
    pub state: Mutex<HwState>,
    /// Monitor CPU/GPU hanya saat halaman System Mode terlihat (seperti aslinya).
    pub monitoring: AtomicBool,
    pub kb: Arc<Shared>,
    pub back: Arc<BackShared>,
    pub quit: AtomicBool,
}

impl Hub {
    pub fn send(&self, c: Cmd) {
        let _ = self.tx.lock().unwrap().send(c);
    }
}

pub fn is_admin() -> bool {
    unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
}

/// Path lengkap (huruf kecil) semua proses yang bisa dibaca.
pub fn running_paths() -> Vec<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    let mut out = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
            return out;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e) != 0;
        while ok {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, e.th32ProcessID);
            if !h.is_null() {
                let mut buf = [0u16; 1024];
                let mut n = buf.len() as u32;
                if QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut n) != 0 {
                    out.push(String::from_utf16_lossy(&buf[..n as usize]).to_lowercase());
                }
                CloseHandle(h);
            }
            ok = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    out.sort();
    out.dedup();
    out
}

/// Apakah ControlCenter.exe (aplikasi asli) sedang berjalan?
pub fn control_center_pids() -> Vec<u32> {
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    let mut out = Vec::new();
    // Exe aplikasi ini juga bernama ControlCenter.exe → kecualikan diri sendiri
    // dan proses lain dari exe yang sama (mis. instance uji).
    let me = std::process::id();
    let own = std::env::current_exe().ok().and_then(|p| p.canonicalize().ok());
    let same_exe = |pid: u32| -> bool {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
        let Some(own) = &own else { return false };
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return false; // tak bisa dibaca (mis. elevated) → anggap aplikasi asli
            }
            let mut buf = [0u16; 1024];
            let mut n = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut n) != 0;
            CloseHandle(h);
            ok && std::path::PathBuf::from(String::from_utf16_lossy(&buf[..n as usize])).canonicalize().ok().as_ref() == Some(own)
        }
    };
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
            return out;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut e) != 0 {
            loop {
                let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(0);
                if String::from_utf16_lossy(&e.szExeFile[..len]).eq_ignore_ascii_case("ControlCenter.exe") && e.th32ProcessID != me && !same_exe(e.th32ProcessID) {
                    out.push(e.th32ProcessID);
                }
                if Process32NextW(snap, &mut e) == 0 {
                    break;
                }
            }
        }
        windows_sys::Win32::Foundation::CloseHandle(snap);
    }
    out
}

pub fn kill_control_center() -> Result<(), String> {
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
    for pid in control_center_pids() {
        unsafe {
            let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if h.is_null() {
                return Err(std::io::Error::last_os_error().to_string());
            }
            let ok = TerminateProcess(h, 0);
            windows_sys::Win32::Foundation::CloseHandle(h);
            if ok == 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
        }
    }
    Ok(())
}

fn battery() -> (u8, bool) {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    if unsafe { GetSystemPowerStatus(&mut s) } == 0 {
        return (0, false);
    }
    (s.BatteryLifePercent.min(100), s.ACLineStatus == 1)
}

pub fn spawn(kb: Arc<Shared>, back: Arc<BackShared>, is_custom: bool) -> Arc<Hub> {
    let (tx, rx) = channel();
    let hub = Arc::new(Hub {
        tx: Mutex::new(tx),
        state: Mutex::new(HwState { admin: is_admin(), cpu_fan_max: 4000.0, gpu_fan_max: 4000.0, gpu_mode: 2, ..Default::default() }),
        monitoring: AtomicBool::new(false),
        kb,
        back,
        quit: AtomicBool::new(false),
    });
    let (ready_tx, ready_rx) = channel();
    let h = hub.clone();
    std::thread::Builder::new()
        .name("hub".into())
        .spawn(move || {
            crate::wmi::init_thread();
            crate::wmi::init_security();
            let _ = ready_tx.send(());
            run(h, rx, is_custom)
        })
        .expect("spawn hub");
    // COM security harus terpasang sebelum winit/eframe menginisialisasi COM.
    let _ = ready_rx.recv_timeout(Duration::from_secs(3));
    hub
}

struct Runner {
    hub: Arc<Hub>,
    ec: Option<Ec>,
    counters: Option<Counters>,
    retry_ec: Instant,
}

impl Runner {
    fn ec(&mut self) -> Option<&Ec> {
        if self.ec.is_none() && Instant::now() >= self.retry_ec {
            self.retry_ec = Instant::now() + Duration::from_secs(10);
            match Ec::open() {
                Ok(ec) => {
                    self.ec = Some(ec);
                    let mut s = self.hub.state.lock().unwrap();
                    s.ec_ok = true;
                    s.ec_error = None;
                }
                Err(e) => {
                    let mut s = self.hub.state.lock().unwrap();
                    s.ec_ok = false;
                    s.ec_error = Some(e);
                }
            }
        }
        self.ec.as_ref()
    }

    fn fan_max(&mut self) {
        if let Some(ec) = self.ec() {
            let (c, g) = (ec.cpu_fan_max(), ec.gpu_fan_max());
            let mut s = self.hub.state.lock().unwrap();
            if c < 0x8000_0000 {
                s.cpu_fan_max = 100.0 * c as f64;
            }
            if g < 0x8000_0000 {
                s.gpu_fan_max = 100.0 * g as f64;
            }
        }
    }

    fn startup(&mut self, is_custom: bool) {
        let Some(ec) = self.ec() else { return };
        // Page2.InitCfg: IsCustom=Y → setLightPageStatus(false)
        if is_custom {
            ec.set_light_page_status(false);
        }
        let l1 = ec.light1();
        let l2 = ec.light2();
        let usb = ec.usb_charging();
        let fan = ec.fan_full();
        let gpu = ec.gpu_mode();
        let ver = ec.ec_version();
        let mut s = self.hub.state.lock().unwrap();
        s.kb_light_on = Some(l1 == 0);
        s.back_light_on = Some(l2 == 0);
        s.usb_charge = usb == 1;
        s.fan_full = fan == 1;
        if (1..=3).contains(&gpu) {
            s.gpu_mode = gpu;
        }
        s.ec_version = ver;
        drop(s);
        self.fan_max();
    }

    fn exec(&mut self, c: Cmd) {
        let kb = self.hub.kb.clone();
        let Some(ec) = self.ec() else { return };
        match c {
            Cmd::PerfMode(m) => {
                ec.set_performance_mode(m);
                kb.send_extra(protocol::fan_frame(m));
                self.poll_mode();
                self.fan_max();
            }
            Cmd::FanFull(on) => {
                ec.set_fan_full(on);
                kb.send_extra(protocol::fan_frame(if on { 3 } else { 4 }));
                let v = ec.fan_full();
                self.hub.state.lock().unwrap().fan_full = v == 1;
            }
            Cmd::UsbCharge(on) => {
                ec.set_usb_charging(on);
                let v = ec.usb_charging();
                self.hub.state.lock().unwrap().usb_charge = v == 1;
            }
            Cmd::GpuMode(m) => {
                ec.set_gpu_mode(m);
                self.hub.state.lock().unwrap().gpu_mode = m as u32;
            }
            Cmd::KeyLight(on) => ec.key_light(on),
            Cmd::BackLight(on) => ec.back_light(on),
            Cmd::LightPageDefault(d) => ec.set_light_page_status(d),
        }
    }

    fn poll_mode(&mut self) {
        let Some(ec) = self.ec() else { return };
        let m = ec.performance_mode();
        if m > 2 {
            return; // GlobalVars.SystemMode hanya menerima "0".."2"
        }
        let mut s = self.hub.state.lock().unwrap();
        if s.perf_mode != Some(m) {
            // Popup pertama (saat start) diabaikan, seperti `iniflag` asli.
            let first = s.perf_mode.is_none();
            s.perf_mode = Some(m);
            drop(s);
            self.hub.back.system_mode.store(m, Ordering::Relaxed);
            if !first {
                crate::tray::osd(["osd_office", "osd_performance", "osd_gaming"][m as usize]);
            }
            if let Some(f) = self.hub.kb.repaint.lock().unwrap().as_ref() {
                f();
            }
        }
    }

    fn poll_monitor(&mut self, ec_allowed: bool) {
        let nvidia = self.hub.state.lock().unwrap().info.has_nvidia();
        let counters = self.counters.get_or_insert_with(|| Counters::new(nvidia));
        let usage = counters.sample();
        let nv_temp = counters.nvidia_temp();
        let ec = if ec_allowed { self.ec() } else { None };
        let Some(ec) = ec else {
            self.hub.state.lock().unwrap().usage = usage;
            return;
        };
        // CPU: EC[10] untuk unit NVIDIA, EC[12] (core) untuk lainnya; terima 21..100.
        let ct = if nvidia { ec.cpu_temp() } else { ec.core_cpu_temp() };
        let gt = if nvidia { nv_temp.unwrap_or(0) } else { ec.igpu_temp() };
        let (cf, gf) = (ec.cpu_fan(), ec.gpu_fan());
        let mut s = self.hub.state.lock().unwrap();
        if ct > 20 && ct <= 100 {
            s.cpu_temp = ct;
        }
        if gt <= 100 && (gt > 10 || gt == 0) {
            s.gpu_temp = if gt == 0 { 40 } else { gt };
        }
        if cf < 0x8000_0000 {
            s.cpu_fan = 100.0 * cf as f64;
        }
        if gf < 0x8000_0000 {
            s.gpu_fan = 100.0 * gf as f64;
        }
        s.usage = usage;
    }
}

fn run(hub: Arc<Hub>, rx: Receiver<Cmd>, is_custom: bool) {
    let info = crate::monitor::static_info();
    hub.state.lock().unwrap().info = info;
    *hub.back.port.lock().unwrap() = crate::backlight::find_port();

    let mut r = Runner { hub: hub.clone(), ec: None, counters: None, retry_ec: Instant::now() };
    let mut started = false;
    let mut next_poll = Instant::now();
    let mut next_cc = Instant::now();

    while !hub.quit.load(Ordering::Relaxed) {
        if Instant::now() >= next_cc {
            next_cc = Instant::now() + Duration::from_secs(2);
            let cc = !control_center_pids().is_empty();
            let was = std::mem::replace(&mut hub.state.lock().unwrap().cc_running, cc);
            // Instance uji (INFINIX_CC_MULTI) tidak pernah menyentuh USB/COM.
            let no_hw = std::env::var_os("INFINIX_CC_MULTI").is_some();
            hub.kb.paused.store(cc || no_hw, Ordering::Relaxed);
            hub.back.paused.store(cc || no_hw, Ordering::Relaxed);
            // Custom Profile: perbarui daftar proses lalu bangunkan UI (logic()
            // tetap jalan walau jendela di tray). Hanya bila ada aturan game.
            let has_rules = crate::config::get().auto.games.iter().any(|g| g.enabled);
            let running = if has_rules { running_paths() } else { Vec::new() };
            hub.state.lock().unwrap().running = running;
            let _ = was;
            if let Some(f) = hub.kb.repaint.lock().unwrap().as_ref() {
                f();
            }
        }
        let paused = hub.state.lock().unwrap().cc_running || std::env::var_os("INFINIX_CC_MULTI").is_some();

        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(c) if !paused => r.exec(c),
            _ => {}
        }
        if Instant::now() < next_poll {
            continue;
        }
        next_poll = Instant::now() + Duration::from_secs(1);
        // Saat ControlCenter asli jalan: EC tidak disentuh, tapi baterai &
        // pemakaian CPU/RAM/disk tetap diperbarui (tidak lewat EC).
        if !paused {
            if !started && r.ec().is_some() {
                started = true;
                r.startup(is_custom);
            }
            r.poll_mode();
        }
        let (b, c) = battery();
        {
            let mut s = hub.state.lock().unwrap();
            s.battery = b;
            s.charging = c;
        }
        if hub.monitoring.load(Ordering::Relaxed) && crate::tray::main_visible() {
            r.poll_monitor(!paused);
            if let Some(f) = hub.kb.repaint.lock().unwrap().as_ref() {
                f();
            }
        } else {
            r.counters = None;
        }
    }
}
