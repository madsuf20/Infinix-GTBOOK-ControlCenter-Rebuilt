//! Mesin animasi yang meniru algoritma preview ControlCenter, plus mode kustom
//! (gelombang multi-warna, aliran, strobo) yang dikirim host per frame.

use crate::lang::{K, t, x};
use crate::protocol::{Rgb, Zone};
use std::time::Instant;

pub const FLOW_COLORS: [Rgb; 21] = [
    [31, 223, 0], [127, 159, 0], [191, 63, 0], [254, 0, 0], [191, 0, 63], [127, 0, 159],
    [31, 0, 223], [0, 31, 223], [0, 127, 159], [0, 191, 63], [0, 254, 0], [63, 191, 0],
    [159, 127, 0], [223, 31, 0], [223, 0, 31], [159, 0, 127], [63, 0, 191], [0, 0, 254],
    [0, 63, 191], [0, 159, 127], [0, 223, 31],
];
pub const RAINBOW_COLORS: [Rgb; 7] = [
    [255, 0, 0], [255, 165, 0], [255, 255, 0], [0, 128, 0], [0, 0, 255], [75, 0, 130], [238, 130, 238],
];

const WAVE_STEPS: i64 = 14;
const WAVE_SEGS: usize = 7;
const WAVE_TICK: f64 = 0.1;
const WAVE_ZONE_SEGS: [&[usize]; 4] = [&[0], &[1, 2], &[3, 4], &[5, 6]];
pub const STROBE_PERIOD: f64 = 0.08;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Always,
    Breath,
    Gradual,
    Rainbow,
    WaveMulti,
    Flow,
    Strobe,
    /// Warna per zona mengalir mulus melintasi 4 zona dalam satu siklus.
    ZoneWave,
}

impl Mode {
    pub const ALL: [Mode; 8] = [
        Mode::Always, Mode::Breath, Mode::Gradual, Mode::Rainbow, Mode::WaveMulti, Mode::Flow, Mode::Strobe, Mode::ZoneWave,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Mode::Always => "always",
            Mode::Breath => "breath",
            Mode::Gradual => "gradual",
            Mode::Rainbow => "rainbow",
            Mode::WaveMulti => "wave_multi",
            Mode::Flow => "flow",
            Mode::Strobe => "strobe",
            Mode::ZoneWave => "zone_wave",
        }
    }

    pub fn from_key(s: &str) -> Option<Mode> {
        if s == "wave" {
            return Some(Mode::WaveMulti);
        }
        Mode::ALL.into_iter().find(|m| m.key() == s)
    }

    pub fn label(self) -> &'static str {
        match self {
            Mode::Always => t(K::AlwaysOn),
            Mode::Breath => t(K::Breath),
            Mode::Gradual => t(K::Clock),
            Mode::Rainbow => t(K::Rainbow),
            Mode::WaveMulti => t(K::Wave),
            Mode::Flow => t(K::Flow),
            Mode::Strobe => x("Strobe", "Strobo"),
            Mode::ZoneWave => x("Zone Wave", "Gelombang Zona"),
        }
    }

    /// Semua mode selain Always dianimasikan oleh PC (frame per tick).
    pub fn is_engine(self) -> bool {
        self != Mode::Always
    }
    pub fn has_speed(self) -> bool {
        matches!(self, Mode::Breath | Mode::Gradual | Mode::Rainbow | Mode::Flow | Mode::ZoneWave)
    }
    pub fn fixed_color(self) -> bool {
        matches!(self, Mode::Gradual | Mode::Rainbow)
    }
    pub fn no_color(self) -> bool {
        matches!(self, Mode::Gradual | Mode::Rainbow | Mode::Flow)
    }
    /// Mode yang memakai warna masing-masing zona (`Settings::zone_colors`).
    pub fn per_zone(self) -> bool {
        matches!(self, Mode::Always | Mode::Breath | Mode::ZoneWave)
    }
    pub fn uses_palette(self) -> bool {
        matches!(self, Mode::WaveMulti | Mode::Strobe)
    }
    /// Mode yang selalu memakai seluruh keyboard (zona diatur oleh animasinya).
    pub fn whole_keyboard(self) -> bool {
        // Clock & Rainbow: warna ditentukan animasi, kontrol per zona tidak berarti.
        matches!(self, Mode::WaveMulti | Mode::Flow | Mode::Strobe | Mode::Gradual | Mode::Rainbow)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StrobePattern {
    Phase,
    Zone,
    All,
}

impl StrobePattern {
    pub const ALL: [StrobePattern; 3] = [StrobePattern::Phase, StrobePattern::Zone, StrobePattern::All];
    pub fn key(self) -> &'static str {
        match self {
            StrobePattern::Phase => "phase",
            StrobePattern::Zone => "zone",
            StrobePattern::All => "all",
        }
    }
    pub fn from_key(s: &str) -> StrobePattern {
        StrobePattern::ALL.into_iter().find(|p| p.key() == s).unwrap_or(StrobePattern::Phase)
    }
    pub fn label(self) -> &'static str {
        match self {
            StrobePattern::Phase => "Bagian + keyboard",
            StrobePattern::Zone => "Bagian saja",
            StrobePattern::All => "Keyboard saja",
        }
    }
    fn sequence(self) -> &'static [(Kind, usize)] {
        use Kind::*;
        match self {
            StrobePattern::Phase => &[(Left, 0), (Right, 1), (Off, 0), (All, 0), (Off, 0), (All, 1), (Off, 0), (All, 0), (All, 1)],
            StrobePattern::Zone => &[(Left, 0), (Right, 1), (Off, 0)],
            StrobePattern::All => &[(All, 0), (Off, 0), (All, 1), (Off, 0)],
        }
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Left,
    Right,
    Off,
    All,
}

pub struct State {
    pub rgb: Rgb,
    pub brightness: f64,
    pub segments: Option<[Option<Rgb>; WAVE_SEGS]>,
    pub blocks: Option<[Rgb; 4]>,
    pub zones: Option<[Option<Rgb>; 4]>,
}

pub struct LightEngine {
    pub mode: Mode,
    pub color: Rgb,
    /// Warna zona 1–4 untuk ZoneWave (diisi worker dari Settings).
    pub zone_colors: [Rgb; 4],
    /// ZoneWave: true = siklus kontinu (warna mengalir), false = siklus biasa (seperti Wave).
    pub zone_wave_smooth: bool,
    pub brightness: u8,
    pub speed: f64,
    palette: Vec<Rgb>,
    pub colors_per_cycle: usize,
    pub segment_tint: bool,
    pub strobe_pattern: StrobePattern,
    strobe_period: f64,
    t0: Instant,
    last_tick: i64,
    clock_index: u8,
    clock_rgb: [i32; 3],
}

impl LightEngine {
    pub fn new() -> Self {
        LightEngine {
            mode: Mode::Always,
            color: [255, 0, 0],
            zone_colors: [[255, 0, 0]; 4],
            zone_wave_smooth: true,
            brightness: 80,
            speed: 1.0,
            palette: Vec::new(),
            colors_per_cycle: 1,
            segment_tint: false,
            strobe_pattern: StrobePattern::Phase,
            strobe_period: STROBE_PERIOD,
            t0: Instant::now(),
            last_tick: 0,
            clock_index: 0,
            clock_rgb: [255, 0, 0],
        }
    }

    pub fn set_palette(&mut self, palette: &[Rgb]) {
        self.palette = palette.to_vec();
    }
    pub fn set_speed(&mut self, speed: f64) {
        self.speed = speed.max(0.1);
    }
    pub fn set_strobe_period(&mut self, seconds: f64) {
        self.strobe_period = seconds.max(0.01);
    }

    pub fn reset(&mut self) {
        self.t0 = Instant::now();
        self.last_tick = 0;
        self.clock_index = 0;
        self.clock_rgb = self.color.map(i32::from);
    }

    fn palette(&self) -> Vec<Rgb> {
        if self.palette.is_empty() { vec![self.color] } else { self.palette.clone() }
    }

    fn cycle_palette(&self, cycle: i64) -> Vec<Rgb> {
        let pal = self.palette();
        let n = pal.len();
        let offset = (cycle as usize).wrapping_mul(self.colors_per_cycle.max(1)) % n;
        (0..n).map(|i| pal[(offset + i) % n]).collect()
    }

    fn wave_lit(step: i64) -> std::ops::Range<usize> {
        let step = step as usize;
        if step < WAVE_SEGS { 0..step + 1 } else { step - WAVE_SEGS + 1..WAVE_SEGS }
    }

    fn zones_from_segments(segments: &[Option<Rgb>; WAVE_SEGS]) -> [Option<Rgb>; 4] {
        std::array::from_fn(|z| WAVE_ZONE_SEGS[z].iter().find_map(|&s| segments[s]))
    }

    fn strobe_zones(&self, e: f64) -> [Option<Rgb>; 4] {
        let pal = self.palette();
        let colors = [pal[0], pal[1.min(pal.len() - 1)]];
        let period = self.strobe_period.max(0.01);
        let seq = self.strobe_pattern.sequence();
        let (kind, ci) = seq[((e / period) as i64).rem_euclid(seq.len() as i64) as usize];
        let color = colors[ci % 2];
        match kind {
            Kind::Off => [None; 4],
            Kind::All => [Some(color); 4],
            Kind::Left => [Some(color), Some(color), None, None],
            Kind::Right => [None, None, Some(color), Some(color)],
        }
    }

    fn advance_clock(&mut self, e: f64) {
        const STEP: i32 = 20;
        let n = (e / 0.1) as i64;
        while self.last_tick < n {
            self.last_tick += 1;
            let [mut r, mut g, mut b] = self.clock_rgb;
            match self.clock_index {
                0 => {
                    g += STEP;
                    if g >= 255 { g = 255; self.clock_index = 1; }
                }
                1 => {
                    r -= STEP;
                    if r <= 0 { r = 0; self.clock_index = 2; }
                }
                2 => {
                    b += STEP;
                    if b >= 255 { b = 255; self.clock_index = 3; }
                }
                3 => {
                    g -= STEP;
                    if g <= 0 { g = 0; self.clock_index = 4; }
                }
                _ => {
                    r += STEP;
                    b -= STEP;
                    r = r.min(255);
                    b = b.max(0);
                    if r == 255 && b == 0 { self.clock_index = 0; }
                }
            }
            self.clock_rgb = [r, g, b];
        }
    }

    pub fn state(&mut self) -> State {
        let e = self.t0.elapsed().as_secs_f64() * self.speed;
        let mut st = State {
            rgb: self.color,
            brightness: self.brightness as f64,
            segments: None,
            blocks: None,
            zones: None,
        };
        match self.mode {
            Mode::Always => {}
            Mode::Breath => st.brightness = (e.cos() + 1.0) / 2.0 * self.brightness as f64,
            Mode::Gradual => {
                self.advance_clock(e);
                st.rgb = self.clock_rgb.map(|c| c.clamp(0, 255) as u8);
            }
            Mode::Rainbow => st.rgb = RAINBOW_COLORS[(e / 1.0) as usize % RAINBOW_COLORS.len()],
            Mode::WaveMulti => {
                let tick = (e / WAVE_TICK) as i64;
                let cpal = self.cycle_palette(tick / WAVE_STEPS);
                let mut segs = [None; WAVE_SEGS];
                for i in Self::wave_lit(tick % WAVE_STEPS) {
                    segs[i] = Some(if self.segment_tint { cpal[i % cpal.len()] } else { cpal[0] });
                }
                st.zones = Some(Self::zones_from_segments(&segs));
                st.segments = Some(segs);
            }
            Mode::Strobe => st.zones = Some(self.strobe_zones(e)),
            Mode::ZoneWave if self.zone_wave_smooth => st.blocks = Some(zone_wave(&self.zone_colors, e)),
            Mode::ZoneWave => {
                // Siklus biasa: gelombang Wave yang sama, tiap segmen berwarna zonanya.
                let tick = (e / WAVE_TICK) as i64;
                let mut segs = [None; WAVE_SEGS];
                for i in Self::wave_lit(tick % WAVE_STEPS) {
                    let z = WAVE_ZONE_SEGS.iter().position(|zs| zs.contains(&i)).unwrap_or(0);
                    segs[i] = Some(self.zone_colors[z]);
                }
                st.zones = Some(Self::zones_from_segments(&segs));
                st.segments = Some(segs);
            }
            Mode::Flow => {
                let n = FLOW_COLORS.len();
                let idx = (e / 0.15) as usize % n;
                st.blocks = Some(std::array::from_fn(|i| FLOW_COLORS[(i + n - idx) % n]));
            }
        }
        st
    }
}

/// Satu siklus = 4 detik pada kecepatan 1×: warna zona j bergeser mulus ke zona
/// berikutnya, sehingga tiap zona menampilkan keempat warna secara berurutan.
pub fn zone_wave(colors: &[Rgb; 4], e: f64) -> [Rgb; 4] {
    std::array::from_fn(|i| {
        let u = (e / 4.0 - i as f64 / 4.0).rem_euclid(1.0) * 4.0;
        let j = u.floor() as usize % 4;
        let f = u - u.floor();
        let f = f * f * (3.0 - 2.0 * f); // smoothstep: transisi halus tanpa patah
        let (a, b) = (colors[j], colors[(j + 1) % 4]);
        std::array::from_fn(|c| (a[c] as f64 + (b[c] as f64 - a[c] as f64) * f).round() as u8)
    })
}

/// Host-driven multi-zona: (zona, warna, kecerahan) untuk 4 zona hardware.
pub fn zone_frames(st: &State) -> [(Zone, Rgb, f64); 4] {
    std::array::from_fn(|i| {
        let zone = Zone::SPLIT[i];
        if let Some(blocks) = st.blocks {
            (zone, blocks[i], st.brightness)
        } else if let Some(zones) = st.zones {
            match zones[i] {
                Some(c) => (zone, c, st.brightness),
                None => (zone, [0, 0, 0], 0.0),
            }
        } else {
            (zone, st.rgb, st.brightness)
        }
    })
}

#[cfg(test)]
mod preview_tests {
    use super::*;

    #[test]
    fn zone_wave_cycle() {
        let c = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]];
        // t=0: zona 1 = warna 1; zona 2 menunjukkan warna 4 (gelombang datang dari zona 1).
        assert_eq!(zone_wave(&c, 0.0), [c[0], c[3], c[2], c[1]]);
        // satu siklus penuh kembali ke awal; di tengah transisi warnanya campuran
        assert_eq!(zone_wave(&c, 4.0), zone_wave(&c, 0.0));
        assert_eq!(zone_wave(&c, 0.5)[0], [128, 128, 0]);
        // siklus biasa: langkah pertama hanya zona 1 menyala, dengan warnanya sendiri
        let mut e = LightEngine::new();
        e.mode = Mode::ZoneWave;
        e.zone_wave_smooth = false;
        e.zone_colors = c;
        assert_eq!(e.state().zones, Some([Some(c[0]), None, None, None]));
    }

    #[test]
    fn wave_cycle_shape() {
        let mut e = LightEngine::new();
        e.mode = Mode::WaveMulti;
        e.brightness = 100;
        e.set_speed(4.0);
        e.set_palette(&[[0, 127, 255], [255, 0, 0]]);
        // Satu dari 14 langkah gelombang memang kosong (gelombang habis lalu ulang).
        let lit = (0..WAVE_STEPS).filter(|&s| !LightEngine::wave_lit(s).is_empty()).count();
        assert_eq!(lit, WAVE_STEPS as usize - 1);
        let st = e.state();
        assert!(st.segments.is_some() && st.brightness > 0.0);
    }
}
