#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod app;
mod assets;
mod audio;
mod automation;
mod battery;
mod display;
mod wallpaper;
mod autostart;
mod backlight;
mod config;
mod device;
mod ec;
mod engine;
mod hub;
mod lang;
mod monitor;
mod profiles;
mod protocol;
mod tray;
mod winkey;
mod wmi;
mod worker;

use eframe::egui;
use std::sync::Arc;

/// Judul jendela tetap (dipakai FindWindow), tidak diterjemahkan.
pub const APP_TITLE: &str = "ControlCenter";

/// Satu instance saja; instance kedua menampilkan jendela yang sudah ada
/// (seperti `RunningInstance` + `IncreaseSharedData` di aslinya).
fn already_running() -> bool {
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, IsIconic, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow};
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    unsafe {
        CreateMutexW(std::ptr::null(), 0, wide(r"Local\InfinixControlCenter").as_ptr());
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return false;
        }
        let hwnd = FindWindowW(std::ptr::null(), wide(APP_TITLE).as_ptr());
        if !hwnd.is_null() {
            ShowWindow(hwnd, if IsIconic(hwnd) != 0 { SW_RESTORE } else { SW_SHOW });
            SetForegroundWindow(hwnd);
        }
        true
    }
}

fn main() -> eframe::Result {
    // INFINIX_CC_MULTI=1: izinkan instance kedua (untuk pengujian).
    if std::env::var_os("INFINIX_CC_MULTI").is_none() && already_running() {
        return Ok(());
    }
    let minimized = std::env::args().any(|a| a == "-minimized");

    let cfg = config::load();
    let code = if cfg.language.is_empty() { lang::system_locale() } else { cfg.language.clone() };
    lang::set(lang::index_for(&code));
    if cfg.win_key_lock {
        winkey::set(true);
    }
    // Daftarkan ulang tugas autostart agar path exe selalu benar.
    if cfg.auto_start && std::env::var_os("INFINIX_CC_MULTI").is_none() {
        let _ = autostart::set(true);
    }
    let back = backlight::BackShared::new(cfg.back.clone());
    let is_custom = cfg.back.custom;
    config::init(cfg);

    let (settings, last) = app::initial_settings();
    let kb = worker::Shared::new(settings);
    // Tentukan jeda SEBELUM worker mulai, supaya tidak ada frame yang terkirim
    // ketika ControlCenter asli sedang berjalan (atau di instance uji).
    let hold = std::env::var_os("INFINIX_CC_MULTI").is_some() || !hub::control_center_pids().is_empty();
    kb.paused.store(hold, std::sync::atomic::Ordering::Relaxed);
    back.paused.store(hold, std::sync::atomic::Ordering::Relaxed);
    worker::spawn(kb.clone());
    backlight::spawn(back.clone());
    let hub = hub::spawn(kb, back, is_custom);

    let (px, w, h) = assets::icon_rgba().clone();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_TITLE)
            // Title bar & tombol jendela digambar sendiri agar menyatu dengan tema.
            .with_decorations(false)
            .with_inner_size([1280.0, 720.0])
            .with_min_inner_size([1100.0, 660.0])
            .with_visible(!minimized)
            .with_icon(Arc::new(egui::IconData { rgba: px, width: w, height: h })),
        // Dithering memunculkan bintik putih pada gradien yang hampir transparan
        // di atas latar hitam pekat.
        dithering: false,
        ..Default::default()
    };

    eframe::run_native(
        APP_TITLE,
        options,
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            *hub.kb.repaint.lock().unwrap() = Some(Box::new(move || ctx.request_repaint()));
            let has_tray = tray::spawn(hub.clone(), cc.egui_ctx.clone());
            Ok(Box::new(app::App::new(cc, hub, has_tray, last)))
        }),
    )
}
