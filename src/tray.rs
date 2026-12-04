//! Ikon tray + menu (port `App.createNotifyIcon/contextMenu`), hotkey F13/F14
//! (`MainWindow.registerKey`), dan popup OSD (`PopupImageWindow`).
//! Semua berjalan di thread Win32 sendiri agar tetap hidup saat jendela utama
//! tersembunyi.

use crate::hub::Hub;
use crate::lang::{self, K, t};
use eframe::egui;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, OnceLock};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, VK_F13, VK_F14};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WM_TRAY: u32 = WM_APP + 1;
const WM_OSD: u32 = WM_APP + 2;
const ID_SHOW: usize = 1;
const ID_AUTOSTART: usize = 2;
const ID_EXIT: usize = 3;
const ID_LANG: usize = 100;
const HK_KB: i32 = 9000;
const HK_BACK: i32 = 9001;
const OSD_TIMER: usize = 1;
/// Ukuran PopupImageWindow (DIP).
const OSD_W: i32 = 220;
const OSD_H: i32 = 180;

struct Ctx {
    hub: Arc<Hub>,
    egui: egui::Context,
    icon: usize,
    taskbar_created: u32,
}

static CTX: OnceLock<Ctx> = OnceLock::new();
static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
static OSD_HWND: AtomicIsize = AtomicIsize::new(0);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn notify_data(hwnd: HWND, icon: HICON) -> NOTIFYICONDATAW {
    let mut d: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    d.hWnd = hwnd;
    d.uID = 1;
    d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    d.uCallbackMessage = WM_TRAY;
    d.hIcon = icon;
    for (dst, src) in d.szTip.iter_mut().zip(wide(t(K::Central))) {
        *dst = src;
    }
    d
}

fn main_hwnd() -> HWND {
    unsafe { FindWindowW(null(), wide(crate::APP_TITLE).as_ptr()) }
}

/// Jendela utama sedang tampil (tidak tersembunyi/diminimalkan)?
pub fn main_visible() -> bool {
    let h = main_hwnd();
    !h.is_null() && unsafe { IsWindowVisible(h) != 0 && IsIconic(h) == 0 }
}

pub fn show_main(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    ctx.request_repaint();
    unsafe {
        let hwnd = main_hwnd();
        if !hwnd.is_null() {
            ShowWindow(hwnd, if IsIconic(hwnd) != 0 { SW_RESTORE } else { SW_SHOW });
            SetForegroundWindow(hwnd);
        }
    }
}

pub fn exit_app() {
    let Some(c) = CTX.get() else { std::process::exit(0) };
    c.hub.quit.store(true, Ordering::Relaxed);
    c.hub.kb.quit.store(true, Ordering::Relaxed);
    c.hub.back.quit.store(true, Ordering::Relaxed);
    remove();
    c.egui.send_viewport_cmd(egui::ViewportCommand::Close);
    c.egui.request_repaint();
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        std::process::exit(0);
    });
}

unsafe fn show_menu(hwnd: HWND) {
    unsafe {
        let menu = CreatePopupMenu();
        AppendMenuW(menu, MF_STRING, ID_SHOW, wide(t(K::ShowMainWindow)).as_ptr());
        let auto = crate::config::get().auto_start;
        AppendMenuW(menu, MF_STRING | if auto { MF_CHECKED } else { 0 }, ID_AUTOSTART, wide(t(K::AutoRestart)).as_ptr());
        let sub = CreatePopupMenu();
        for i in 0..lang::count() {
            let flags = MF_STRING | if i == lang::current() { MF_CHECKED } else { 0 };
            AppendMenuW(sub, flags, ID_LANG + i, wide(lang::name(i)).as_ptr());
        }
        AppendMenuW(menu, MF_POPUP, sub as usize, wide(t(K::Language)).as_ptr());
        let ver = t(K::VersionInfo).replace("{0}", env!("CARGO_PKG_VERSION"));
        AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, wide(&ver).as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, ID_EXIT, wide(t(K::Exit)).as_ptr());
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, null());
        DestroyMenu(menu);
        PostMessageW(hwnd, WM_NULL, 0, 0);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let Some(c) = CTX.get() else {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    };
    unsafe {
        match msg {
            WM_TRAY => {
                match (lparam as u32) & 0xFFFF {
                    WM_LBUTTONDBLCLK | WM_LBUTTONUP => show_main(&c.egui),
                    WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd),
                    _ => {}
                }
                0
            }
            WM_COMMAND => {
                match wparam & 0xFFFF {
                    ID_SHOW => show_main(&c.egui),
                    ID_AUTOSTART => {
                        let on = !crate::config::get().auto_start;
                        if let Err(e) = crate::actions::set_auto_start(on) {
                            c.hub.kb.log(format!("{}: {e}", t(K::AutoRestart)), crate::worker::Tone::Error);
                        }
                    }
                    ID_EXIT => exit_app(),
                    id if (ID_LANG..ID_LANG + lang::count()).contains(&id) => {
                        crate::actions::set_language(&c.hub, id - ID_LANG);
                        // Perbarui tooltip ikon.
                        Shell_NotifyIconW(NIM_MODIFY, &notify_data(hwnd, c.icon as HICON));
                    }
                    _ => {}
                }
                0
            }
            WM_HOTKEY => {
                match wparam as i32 {
                    HK_KB => crate::actions::hotkey_kb(&c.hub),
                    HK_BACK => crate::actions::hotkey_back(&c.hub),
                    _ => {}
                }
                0
            }
            WM_OSD => {
                let name = Box::from_raw(lparam as *mut String);
                show_osd(&name);
                0
            }
            m if m == c.taskbar_created => {
                Shell_NotifyIconW(NIM_ADD, &notify_data(hwnd, c.icon as HICON));
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

unsafe extern "system" fn osd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_TIMER && wparam == OSD_TIMER {
            KillTimer(hwnd, OSD_TIMER);
            ShowWindow(hwnd, SW_HIDE);
            return 0;
        }
        if msg == WM_NCHITTEST {
            return HTTRANSPARENT as LRESULT;
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

/// Tampilkan popup OSD (hanya saat jendela utama tidak tampil, seperti aslinya).
pub fn osd(name: &str) {
    let h = TRAY_HWND.load(Ordering::Relaxed);
    if h == 0 {
        return;
    }
    if main_visible() {
        return;
    }
    let p = Box::into_raw(Box::new(name.to_string()));
    unsafe {
        if PostMessageW(h as HWND, WM_OSD, 0, p as LPARAM) == 0 {
            drop(Box::from_raw(p));
        }
    }
}

/// Gambar PNG ke jendela berlapis (alpha per-piksel), di-stretch ke 220x180 DIP.
unsafe fn show_osd(name: &str) {
    let hwnd = OSD_HWND.load(Ordering::Relaxed) as HWND;
    if hwnd.is_null() {
        return;
    }
    let Some((rgba, iw, ih)) = crate::assets::rgba(name) else { return };
    unsafe {
        let dpi = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
        let (w, h) = ((OSD_W as f32 * dpi) as i32, (OSD_H as f32 * dpi) as i32);
        let img = image::RgbaImage::from_raw(iw, ih, rgba).unwrap();
        let img = image::imageops::resize(&img, (w - 2).max(1) as u32, (h - 2).max(1) as u32, image::imageops::FilterType::Triangle);
        // BGRA premultiplied, margin 1 px.
        let mut px = vec![0u8; (w * h * 4) as usize];
        for (x, y, p) in img.enumerate_pixels() {
            let i = (((y as i32 + 1) * w + x as i32 + 1) * 4) as usize;
            let a = p[3] as u32;
            px[i] = (p[2] as u32 * a / 255) as u8;
            px[i + 1] = (p[1] as u32 * a / 255) as u8;
            px[i + 2] = (p[0] as u32 * a / 255) as u8;
            px[i + 3] = p[3];
        }
        let screen = GetDC(null_mut());
        let mem = CreateCompatibleDC(screen);
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let bmp = CreateDIBSection(mem, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bmp.is_null() {
            DeleteDC(mem);
            ReleaseDC(null_mut(), screen);
            return;
        }
        std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u8, px.len());
        let old = SelectObject(mem, bmp as _);
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let pos = POINT { x: (sw - w) / 2, y: sh - h - (60.0 * dpi) as i32 };
        let size = SIZE { cx: w, cy: h };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
        UpdateLayeredWindow(hwnd, screen, &pos, &size, mem, &src, 0, &blend, ULW_ALPHA);
        SelectObject(mem, old);
        DeleteObject(bmp as _);
        DeleteDC(mem);
        ReleaseDC(null_mut(), screen);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        KillTimer(hwnd, OSD_TIMER);
        SetTimer(hwnd, OSD_TIMER, 2000, None);
    }
}

unsafe fn load_icon() -> HICON {
    unsafe {
        // Ikon resource #2 (favicon.ico) dari build.rs; fallback ke decode PNG/ICO.
        let hinst = GetModuleHandleW(null());
        let cx = GetSystemMetrics(SM_CXSMICON);
        let h = LoadImageW(hinst, 2 as _, IMAGE_ICON, cx, cx, LR_DEFAULTCOLOR);
        if !h.is_null() {
            return h as HICON;
        }
        let (rgba, w, hgt) = crate::assets::icon_rgba();
        let bgra: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
        let mask = vec![0u8; (*w * *hgt / 8) as usize];
        CreateIcon(hinst, *w as i32, *hgt as i32, 1, 32, mask.as_ptr(), bgra.as_ptr())
    }
}

/// Jalankan tray di thread sendiri. Mengembalikan false kalau gagal dibuat.
pub fn spawn(hub: Arc<Hub>, egui_ctx: egui::Context) -> bool {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("tray".into())
        .spawn(move || unsafe {
            let hinst = GetModuleHandleW(null());
            let class = wide("InfinixControlCenterTray");
            let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hinst, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
            RegisterClassW(&wc);
            let osd_class = wide("InfinixControlCenterOsd");
            let wc2 = WNDCLASSW { lpfnWndProc: Some(osd_proc), hInstance: hinst, lpszClassName: osd_class.as_ptr(), ..std::mem::zeroed() };
            RegisterClassW(&wc2);

            let icon = load_icon();
            let taskbar_created = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
            let _ = CTX.set(Ctx { hub, egui: egui_ctx, icon: icon as usize, taskbar_created });
            let hwnd = CreateWindowExW(0, class.as_ptr(), wide("InfinixControlCenterTrayWnd").as_ptr(), WS_OVERLAPPED, 0, 0, 0, 0, null_mut(), null_mut(), hinst, null());
            let osd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                osd_class.as_ptr(),
                wide("InfinixControlCenterOsdWnd").as_ptr(),
                WS_POPUP,
                0,
                0,
                OSD_W,
                OSD_H,
                null_mut(),
                null_mut(),
                hinst,
                null(),
            );
            OSD_HWND.store(osd as isize, Ordering::Relaxed);
            TRAY_HWND.store(hwnd as isize, Ordering::Relaxed);
            RegisterHotKey(hwnd, HK_KB, 0, VK_F13 as u32);
            RegisterHotKey(hwnd, HK_BACK, 0, VK_F14 as u32);
            let ok = !hwnd.is_null() && Shell_NotifyIconW(NIM_ADD, &notify_data(hwnd, icon)) != 0;
            let _ = tx.send(ok);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        })
        .is_ok()
        && rx.recv().unwrap_or(false)
}

/// Hapus ikon tray.
pub fn remove() {
    if let Some(c) = CTX.get() {
        let hwnd = TRAY_HWND.load(Ordering::Relaxed) as HWND;
        if !hwnd.is_null() {
            unsafe {
                Shell_NotifyIconW(NIM_DELETE, &notify_data(hwnd, c.icon as HICON));
            }
        }
    }
}
