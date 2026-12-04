//! Mode warna layar (ala GameVisual) lewat gamma ramp GDI: kurva per kanal
//! (gamma, kontras, kecerahan, penguat RGB). Saturasi tidak bisa lewat gamma ramp.

use windows_sys::Win32::Graphics::Gdi::{GetDC, ReleaseDC};
use windows_sys::Win32::UI::ColorSystem::{GetDeviceGammaRamp, SetDeviceGammaRamp};

pub type Ramp = [[u16; 256]; 3];

#[derive(Clone, Copy)]
pub struct Preset {
    pub name: &'static str,
    pub name_id: &'static str,
    pub desc: &'static str,
    pub desc_id: &'static str,
    gamma: f64,
    contrast: f64,
    bright: f64,
    gain: [f64; 3],
}

const fn p(name: &'static str, name_id: &'static str, desc: &'static str, desc_id: &'static str, gamma: f64, contrast: f64, bright: f64, gain: [f64; 3]) -> Preset {
    Preset { name, name_id, desc, desc_id, gamma, contrast, bright, gain }
}

pub const PRESETS: [Preset; 8] = [
    p("Default", "Default", "Original panel colors, best for photos and browsing.", "Warna asli panel, cocok untuk foto dan browsing.", 1.0, 1.0, 0.0, [1.0, 1.0, 1.0]),
    p("Racing", "Racing", "Slightly punchier contrast for fast-paced games.", "Kontras sedikit lebih tegas untuk game cepat.", 0.95, 1.06, 0.0, [1.0, 1.0, 1.0]),
    p("Scenery", "Scenery", "Brighter, higher contrast for vibrant landscapes.", "Lebih terang dan kontras untuk pemandangan.", 0.92, 1.08, 0.02, [1.0, 1.02, 1.0]),
    p("RTS/RPG", "RTS/RPG", "Crisper contrast for detailed game worlds.", "Kontras lebih tajam untuk dunia game yang detail.", 1.0, 1.1, 0.0, [1.0, 1.0, 1.0]),
    p("FPS", "FPS", "Lifts dark areas so enemies in shadows are easier to spot.", "Mengangkat area gelap agar musuh di bayangan lebih terlihat.", 0.72, 1.0, 0.02, [1.0, 1.0, 1.0]),
    p("Cinema", "Cinema", "Deeper contrast with a warm, film-like tone.", "Kontras lebih dalam dengan nada hangat seperti film.", 1.08, 1.1, 0.0, [1.0, 0.97, 0.92]),
    p("Eyecare", "Eyecare", "Warmer tone with less blue light for long sessions.", "Nada hangat dengan cahaya biru lebih sedikit untuk pemakaian lama.", 1.0, 1.0, 0.0, [1.0, 0.88, 0.72]),
    p("Vivid", "Vivid", "Strong contrast and brightness for lively images.", "Kontras dan kecerahan kuat untuk gambar lebih hidup.", 0.95, 1.14, 0.01, [1.0, 1.0, 1.0]),
];

impl Preset {
    pub fn label(&self) -> &'static str {
        crate::lang::x(self.name, self.name_id)
    }

    pub fn description(&self) -> &'static str {
        crate::lang::x(self.desc, self.desc_id)
    }

    /// Kurva satu kanal: x (0..1) → keluaran (0..1).
    pub fn curve(&self, ch: usize, x: f64) -> f64 {
        let v = x.powf(self.gamma);
        (((v - 0.5) * self.contrast + 0.5 + self.bright) * self.gain[ch]).clamp(0.0, 1.0)
    }

    pub fn ramp(&self) -> Ramp {
        std::array::from_fn(|ch| std::array::from_fn(|i| (self.curve(ch, i as f64 / 255.0) * 65535.0).round() as u16))
    }
}

pub fn identity() -> Ramp {
    PRESETS[0].ramp()
}

pub fn get() -> Option<Ramp> {
    let mut r: Ramp = [[0; 256]; 3];
    unsafe {
        let dc = GetDC(std::ptr::null_mut());
        let ok = GetDeviceGammaRamp(dc, r.as_mut_ptr().cast()) != 0;
        ReleaseDC(std::ptr::null_mut(), dc);
        ok.then_some(r)
    }
}

pub fn set(r: &Ramp) -> Result<(), String> {
    let ok = unsafe {
        let dc = GetDC(std::ptr::null_mut());
        let ok = SetDeviceGammaRamp(dc, r.as_ptr().cast()) != 0;
        ReleaseDC(std::ptr::null_mut(), dc);
        ok
    };
    // Windows menolak kurva yang terlalu jauh dari linear.
    if ok { Ok(()) } else { Err(crate::lang::x("The display driver rejected this color curve.", "Driver layar menolak kurva warna ini.").into()) }
}

/// Mode warna aktif: `None` = efek mati (kurva linear).
pub fn apply(preset: Option<usize>) -> Result<(), String> {
    set(&preset.and_then(|i| PRESETS.get(i)).map_or_else(identity, |p| p.ramp()))
}

/// Kurva layar sudah sesuai? (Windows mereset gamma setelah sleep/ganti layar.)
pub fn is_applied(preset: Option<usize>) -> bool {
    let want = preset.and_then(|i| PRESETS.get(i)).map_or_else(identity, |p| p.ramp());
    get().is_some_and(|cur| cur.iter().flatten().zip(want.iter().flatten()).all(|(a, b)| a.abs_diff(*b) <= 512))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves() {
        let id = identity();
        assert_eq!((id[0][0], id[1][128], id[2][255]), (0, 32896, 65535));
        let eye = PRESETS[6].ramp();
        assert!(eye[2][255] < eye[0][255], "eyecare mengurangi biru");
        let fps = PRESETS[4].ramp();
        assert!(fps[0][40] > id[0][40], "FPS mengangkat area gelap");
        for p in PRESETS {
            let r = p.ramp();
            assert!(r.iter().all(|c| c.windows(2).all(|w| w[0] <= w[1])), "{} monoton", p.name);
        }
    }

    /// Uji di hardware: setiap preset diterima driver, lalu kurva asli dipulihkan.
    /// Layar berubah sesaat (<1 dtk), jadi hanya jalan dengan `--ignored`.
    #[test]
    #[ignore]
    fn driver_accepts_presets() {
        let orig = get().expect("GetDeviceGammaRamp");
        let res: Vec<_> = PRESETS.iter().map(|p| (p.name, set(&p.ramp()).is_ok())).collect();
        set(&orig).unwrap();
        println!("{res:?}");
        assert!(res.iter().all(|r| r.1), "{res:?}");
    }
}
