//! Teks UI. Teks asli ControlCenter (13 bahasa) ada di `lang_data.rs`;
//! teks tambahan aplikasi ini hanya tersedia dalam Inggris & Indonesia
//! (bahasa lain memakai Inggris).

#[path = "lang_data.rs"]
mod data;

pub use data::K;
use data::LANGS;
use std::sync::atomic::{AtomicUsize, Ordering};

static CURRENT: AtomicUsize = AtomicUsize::new(0);

pub fn count() -> usize {
    LANGS.len()
}

pub fn code(i: usize) -> &'static str {
    LANGS[i].0
}

pub fn name(i: usize) -> &'static str {
    LANGS[i].1
}

pub fn current() -> usize {
    CURRENT.load(Ordering::Relaxed)
}

pub fn set(i: usize) {
    CURRENT.store(i.min(LANGS.len() - 1), Ordering::Relaxed);
}

/// Pilih bahasa dari kode tersimpan atau locale sistem (seperti `App.InitLanguage`).
pub fn index_for(code: &str) -> usize {
    let two = code.get(..2).unwrap_or(code).to_ascii_lowercase();
    LANGS
        .iter()
        .position(|l| l.0.get(..2).unwrap_or(l.0).eq_ignore_ascii_case(&two))
        .unwrap_or(0)
}

pub fn system_locale() -> String {
    let mut buf = [0u16; 85];
    let n = unsafe { windows_sys::Win32::Globalization::GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    if n > 1 { String::from_utf16_lossy(&buf[..n as usize - 1]) } else { "en-US".into() }
}

/// Teks asli ControlCenter.
pub fn t(k: K) -> &'static str {
    LANGS[current()].2[k as usize]
}

fn is_id() -> bool {
    code(current()) == "id"
}

/// Teks tambahan (Inggris / Indonesia).
pub fn x(en: &'static str, id: &'static str) -> &'static str {
    if is_id() { id } else { en }
}
