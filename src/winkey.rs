//! "Disable Windows Key": hook keyboard low-level yang menelan VK_LWIN/VK_RWIN
//! (port `Win32Control.Hook_Start` / `Hook_Clear`).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

static ENABLED: AtomicBool = AtomicBool::new(false);
static THREAD: OnceLock<u32> = OnceLock::new();
const WM_SET: u32 = WM_APP + 10;

unsafe extern "system" fn proc_(code: i32, w: usize, l: isize) -> isize {
    if code >= 0 && ENABLED.load(Ordering::Relaxed) {
        let k = unsafe { &*(l as *const KBDLLHOOKSTRUCT) };
        if k.vkCode == 91 || k.vkCode == 92 {
            return 1;
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, w, l) }
}

fn start() -> u32 {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("winkey".into())
        .spawn(move || unsafe {
            let mut msg: MSG = std::mem::zeroed();
            // Pastikan antrean pesan ada sebelum id thread dipakai.
            PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
            let _ = tx.send(GetCurrentThreadId());
            let mut hook: HHOOK = std::ptr::null_mut();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                if msg.message == WM_SET {
                    if msg.wParam != 0 && hook.is_null() {
                        hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(proc_), GetModuleHandleW(std::ptr::null()), 0);
                    } else if msg.wParam == 0 && !hook.is_null() {
                        UnhookWindowsHookEx(hook);
                        hook = std::ptr::null_mut();
                    }
                }
            }
        })
        .expect("spawn winkey");
    rx.recv().unwrap_or(0)
}

pub fn set(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
    let tid = *THREAD.get_or_init(start);
    unsafe {
        PostThreadMessageW(tid, WM_SET, enabled as usize, 0);
    }
}
