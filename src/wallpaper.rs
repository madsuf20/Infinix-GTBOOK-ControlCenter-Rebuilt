//! Wallpaper desktop Windows: baca/ganti gambar & gaya tampilan, galeri, thumbnail.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegGetValueW, RegSetKeyValueW};
use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETDESKWALLPAPER, SPI_SETDESKWALLPAPER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Gaya: (label, WallpaperStyle, TileWallpaper).
pub const STYLES: [(&str, &str, &str); 6] = [("Fill", "10", "0"), ("Fit", "6", "0"), ("Stretch", "2", "0"), ("Center", "0", "0"), ("Tile", "0", "1"), ("Span", "22", "0")];

const DESKTOP: &str = r"Control Panel\Desktop";

fn reg_get(name: &str) -> Option<String> {
    let mut buf = [0u16; 64];
    let mut len = (buf.len() * 2) as u32;
    let ok = unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(DESKTOP).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len) } == 0;
    ok.then(|| String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(0)]))
}

fn reg_set(name: &str, v: &str) {
    let w = wide(v);
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(DESKTOP).as_ptr(), wide(name).as_ptr(), REG_SZ, w.as_ptr().cast(), (w.len() * 2) as u32) };
}

/// Indeks gaya yang sedang dipakai (default Fill).
pub fn current_style() -> usize {
    let (st, tile) = (reg_get("WallpaperStyle").unwrap_or_default(), reg_get("TileWallpaper").unwrap_or_default());
    STYLES.iter().position(|&(_, s, t)| s == st && t == tile).unwrap_or(0)
}

pub fn current() -> Option<PathBuf> {
    let mut buf = [0u16; 1024];
    let ok = unsafe { SystemParametersInfoW(SPI_GETDESKWALLPAPER, buf.len() as u32, buf.as_mut_ptr().cast(), 0) } != 0;
    let s = String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(0)]);
    (ok && !s.is_empty()).then(|| PathBuf::from(s))
}

pub fn set(path: &Path, style: usize) -> Result<(), String> {
    let (_, st, tile) = STYLES[style.min(STYLES.len() - 1)];
    reg_set("WallpaperStyle", st);
    reg_set("TileWallpaper", tile);
    let mut w = wide(&path.to_string_lossy());
    let ok = unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, w.as_mut_ptr().cast(), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) } != 0;
    if ok { Ok(()) } else { Err(std::io::Error::last_os_error().to_string()) }
}

/// Wallpaper bawaan Windows (C:\Windows\Web\Wallpaper\*\*.jpg).
pub fn builtin() -> Vec<PathBuf> {
    let root = std::env::var("WINDIR").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(r"C:\Windows")).join(r"Web\Wallpaper");
    let mut out: Vec<PathBuf> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("jpg") || x.eq_ignore_ascii_case("png")))
        // ikon kecil Spotlight bukan wallpaper
        .filter(|p| std::fs::metadata(p).is_ok_and(|m| m.len() > 200_000))
        .collect();
    out.sort();
    out.dedup_by_key(|p| std::fs::metadata(&*p).map(|m| m.len()).unwrap_or(0));
    out
}

/// Thumbnail RGBA (w, h, piksel) dibuat di thread latar; gambar 4K terlalu lambat untuk thread UI.
pub type Thumbs = Arc<Mutex<Vec<(PathBuf, Option<(u32, u32, Vec<u8>)>)>>>;

pub fn load_thumbs(paths: Vec<PathBuf>, done: impl Fn() + Send + 'static) -> Thumbs {
    let out: Thumbs = Arc::new(Mutex::new(Vec::new()));
    let o = out.clone();
    std::thread::spawn(move || {
        for p in paths {
            // Wallpaper aktif (TranscodedWallpaper) tak berekstensi: tebak dari isi.
            let img = image::ImageReader::open(&p).ok().and_then(|r| r.with_guessed_format().ok()).and_then(|r| r.decode().ok());
            let t = img.map(|i| {
                let t = i.thumbnail(320, 180).to_rgba8();
                (t.width(), t.height(), t.into_raw())
            });
            o.lock().unwrap().push((p, t));
            done();
        }
    });
    out
}
