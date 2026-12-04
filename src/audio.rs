//! Tangkap audio sistem (WASAPI loopback) untuk mode Musik light bar.
//! Port `AudioCapturer` + `Visualizer` + `SecondOrderDynamicsForArray`:
//! format 8192 Hz mono float, buffer 256 sampel, FFT, jendela Bartlett,
//! filter dinamika orde-2, smoothing Gauss radius 2, lalu `MaxVolumn`
//! diperbarui tiap 5 tick timer 50 ms.

use std::f64::consts::PI;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

const SAMPLE_RATE: u32 = 8192;
const WAVE_SIZE: usize = 256;

// ------------------------------------------------------------ Visualizer

struct Dynamics {
    xps: Vec<f64>,
    ys: Vec<f64>,
    yds: Vec<f64>,
    w: f64,
    z: f64,
    d: f64,
    k1: f64,
    k2: f64,
    k3: f64,
}

impl Dynamics {
    fn new(f: f64, z: f64, r: f64, x0: f64, size: usize) -> Dynamics {
        let w = PI * 2.0 * f;
        Dynamics {
            xps: vec![x0; size],
            ys: vec![x0; size],
            yds: vec![0.0; size],
            w,
            z,
            d: w * (z * z - 1.0).abs().sqrt(),
            k1: z / (PI * f),
            k2: 1.0 / (PI * 2.0 * f * (PI * 2.0 * f)),
            k3: r * z / (PI * 2.0 * f),
        }
    }

    fn update(&mut self, dt: f64, xs: &[f64]) -> Vec<f64> {
        let xds: Vec<f64> = xs.iter().zip(&self.xps).map(|(x, xp)| (x - xp) / dt).collect();
        let (k1, k2) = if self.w * dt < self.z {
            (self.k1, self.k2.max(dt * dt / 2.0 + dt * self.k1 / 2.0).max(dt * self.k1))
        } else {
            let t1 = (-self.z * self.w * dt).exp();
            let alpha = 2.0 * t1 * if self.z <= 1.0 { (dt * self.d).cos() } else { (dt * self.d).cosh() };
            let beta = t1 * t1;
            let t2 = dt / (1.0 + beta - alpha);
            ((1.0 - beta) * t2, dt * t2)
        };
        for j in 0..self.ys.len() {
            self.ys[j] += dt * self.yds[j];
            self.yds[j] += dt * (xs[j] + self.k3 * xds[j] - self.ys[j] - k1 * self.yds[j]) / k2;
        }
        self.xps.copy_from_slice(xs);
        self.ys.clone()
    }
}

fn fft_magnitudes(samples: &[f64]) -> Vec<f64> {
    let n = samples.len();
    let mut re = samples.to_vec();
    let mut im = vec![0.0; n];
    // bit reversal
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * PI / len as f64;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (ang * k as f64).sin_cos();
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * c - im[b] * s;
                let ti = re[b] * s + im[b] * c;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
    (0..n / 2).map(|i| (re[i] * re[i] + im[i] * im[i]).sqrt() / n as f64).collect()
}

/// FftSharp `Bartlett.Create(size)`.
fn bartlett(size: usize) -> Vec<f64> {
    let half = if size % 2 == 1 { (size / 2) as f64 } else { (size as f64 - 1.0) / 2.0 };
    (0..size).map(|i| 1.0 - ((i as f64 - half) / half).abs()).collect()
}

/// `Visualizer.MakeSmooth`.
fn make_smooth(data: &[f64], radius: usize) -> Vec<f64> {
    let gaussian = |x: f64| std::f64::consts::E.powf(-4.0 * x * x);
    let len = 1 + radius * 2;
    let mut weights = vec![0.0; len];
    for i in 0..=radius {
        weights[radius + i] = gaussian(i as f64 / radius as f64);
    }
    for i in 0..radius {
        weights[i] = weights[len - 1 - i];
    }
    let sum: f64 = weights.iter().sum();
    weights.iter_mut().for_each(|w| *w /= sum);

    let mut out = vec![0.0; data.len()];
    if data.len() < radius {
        let avg = data.iter().sum::<f64>() / data.len().max(1) as f64;
        out.fill(avg);
        return out;
    }
    let mut buf = vec![0.0; len];
    let apply = |buf: &[f64]| buf.iter().zip(&weights).map(|(a, w)| a * w).sum::<f64>();
    for i in 0..radius {
        buf[..=radius].fill(data[i]);
        for j in 0..radius {
            buf[radius + 1 + j] = data[i + j];
        }
        out[i] = apply(&buf);
    }
    for k in radius..data.len() - radius {
        for l in 0..radius {
            buf[l] = data[k - l];
        }
        buf[radius] = data[k];
        for m in 0..radius {
            buf[radius + m + 1] = data[k + m];
        }
        out[k] = apply(&buf);
    }
    for n in data.len() - radius..data.len() {
        buf[..=radius].fill(data[n]);
        for o in 0..radius {
            buf[radius + 1 + o] = data[n - o];
        }
        out[n] = apply(&buf);
    }
    out
}

struct Visualizer {
    samples: Vec<f64>,
    last: Instant,
    dynamics: Dynamics,
    window: Vec<f64>,
}

impl Visualizer {
    fn new() -> Visualizer {
        Visualizer {
            samples: vec![0.0; WAVE_SIZE],
            last: Instant::now(),
            dynamics: Dynamics::new(1.0, 1.0, 1.0, 0.0, WAVE_SIZE / 2),
            window: bartlett(WAVE_SIZE / 2),
        }
    }

    fn push(&mut self, wave: &[f64]) {
        let n = self.samples.len();
        if wave.is_empty() {
            self.samples.fill(0.0);
        } else if wave.len() > n {
            self.samples.copy_from_slice(&wave[wave.len() - n..]);
        } else {
            self.samples.copy_within(wave.len().., 0);
            self.samples[n - wave.len()..].copy_from_slice(wave);
        }
    }

    fn spectrum(&mut self) -> Vec<f64> {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f64().max(1e-4);
        self.last = now;
        let mut mags = fft_magnitudes(&self.samples);
        mags.iter_mut().zip(&self.window).for_each(|(m, w)| *m *= w);
        self.dynamics.update(dt, &mags)
    }
}

// ------------------------------------------------------------ Capturer

pub struct Capturer {
    /// `MaxVolumn` asli: [0] dan [3] berisi level, [1] [2] selalu 0.
    pub max_volume: Arc<Mutex<[u8; 4]>>,
    /// 16 pita spektrum (0..1, dinormalisasi adaptif) untuk tampilan VU.
    bands: Arc<Mutex<[f32; BANDS]>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Capturer {
    pub fn start() -> Capturer {
        let max_volume = Arc::new(Mutex::new([0u8; 4]));
        let stop = Arc::new(AtomicBool::new(false));
        let bands = Arc::new(Mutex::new([0.0; BANDS]));
        let (mv, st, bd) = (max_volume.clone(), stop.clone(), bands.clone());
        let thread = std::thread::Builder::new().name("audio".into()).spawn(move || run(mv, st, bd)).ok();
        Capturer { max_volume, bands, stop, thread }
    }

    pub fn level(&self) -> [u8; 4] {
        *self.max_volume.lock().unwrap()
    }

    pub fn bands(&self) -> [f32; BANDS] {
        *self.bands.lock().unwrap()
    }
}

impl Drop for Capturer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

struct Loopback {
    client: IAudioClient,
    capture: IAudioCaptureClient,
}

impl Loopback {
    fn open() -> windows::core::Result<Loopback> {
        unsafe {
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let dev = en.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let client: IAudioClient = dev.Activate(CLSCTX_ALL, None)?;
            let fmt = WAVEFORMATEX {
                wFormatTag: 3, // WAVE_FORMAT_IEEE_FLOAT
                nChannels: 1,
                nSamplesPerSec: SAMPLE_RATE,
                nAvgBytesPerSec: SAMPLE_RATE * 4,
                nBlockAlign: 4,
                wBitsPerSample: 32,
                cbSize: 0,
            };
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                1_000_000,
                0,
                &fmt,
                None,
            )?;
            let capture: IAudioCaptureClient = client.GetService()?;
            client.Start()?;
            Ok(Loopback { client, capture })
        }
    }

    /// Ambil semua sampel yang tersedia. `None` bila perangkat bermasalah.
    fn read(&self, out: &mut Vec<f64>) -> Option<()> {
        unsafe {
            loop {
                let n = self.capture.GetNextPacketSize().ok()?;
                if n == 0 {
                    return Some(());
                }
                let mut data = std::ptr::null_mut();
                let mut frames = 0u32;
                let mut flags = 0u32;
                self.capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None).ok()?;
                let silent = flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0;
                let s = std::slice::from_raw_parts(data as *const f32, frames as usize);
                out.extend(s.iter().map(|&v| if silent { 0.0 } else { v as f64 }));
                self.capture.ReleaseBuffer(frames).ok()?;
            }
        }
    }
}

impl Drop for Loopback {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}

/// Jumlah pita frekuensi untuk tampilan VU.
pub const BANDS: usize = 16;

/// Kelompokkan magnitudo FFT ke `BANDS` pita berskala logaritmik.
fn group_bands(spec: &[f64]) -> [f64; BANDS] {
    let n = spec.len().max(2);
    let mut out = [0.0; BANDS];
    for (i, o) in out.iter_mut().enumerate() {
        let lo = ((n as f64).powf(i as f64 / BANDS as f64) as usize).max(1);
        let hi = ((n as f64).powf((i + 1) as f64 / BANDS as f64) as usize).clamp(lo + 1, n);
        *o = spec[lo..hi].iter().cloned().fold(0.0, f64::max);
    }
    out
}

fn run(max_volume: Arc<Mutex<[u8; 4]>>, stop: Arc<AtomicBool>, bands: Arc<Mutex<[f32; BANDS]>>) {
    let mut peak = 1e-6f64;
    crate::wmi::init_thread();
    let mut vis = Visualizer::new();
    let mut dev: Option<Loopback> = None;
    let mut retry = Instant::now();
    let mut last_data = Instant::now();
    let mut buf = Vec::new();
    let mut tick: u8 = 0;
    let mut sum = 0.0f64;
    let mut next_tick = Instant::now();

    while !stop.load(Ordering::Relaxed) {
        if dev.is_none() && Instant::now() >= retry {
            dev = Loopback::open().ok();
            retry = Instant::now() + Duration::from_secs(2);
        }
        if let Some(d) = &dev {
            buf.clear();
            if d.read(&mut buf).is_none() {
                // Perangkat default berubah / dicabut: buka ulang.
                dev = None;
            } else if !buf.is_empty() {
                vis.push(&buf);
                last_data = Instant::now();
            } else if last_data.elapsed() > Duration::from_millis(300) {
                // Loopback tidak mengirim paket saat hening; kosongkan agar lampu ikut diam.
                vis.push(&[]);
            }
        }

        if Instant::now() >= next_tick {
            next_tick += Duration::from_millis(50);
            // DataTimer_Tick
            let spec = make_smooth(&vis.spectrum(), 2);
            // Normalisasi adaptif: puncak turun pelan agar lagu pelan tetap terlihat.
            let g = group_bands(&spec);
            peak = (peak * 0.992).max(g.iter().cloned().fold(1e-6, f64::max));
            *bands.lock().unwrap() = g.map(|v| ((v / peak).sqrt() as f32).clamp(0.0, 1.0));
            let s: f64 = spec.iter().sum();
            let rec = s.abs();
            if tick < 5 {
                sum += rec;
            }
            if tick == 4 {
                sum *= 30.0;
                // (byte)double di .NET x64: potong ke int lalu ambil 8 bit bawah.
                let b = (sum as i32) as u8;
                let mut mv = max_volume.lock().unwrap();
                mv[0] = b;
                mv[3] = b;
                sum = 0.0;
                tick = 0;
            }
            tick = tick.wrapping_add(1);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_sine_peak() {
        let s: Vec<f64> = (0..256).map(|i| (2.0 * PI * 8.0 * i as f64 / 256.0).sin()).collect();
        let m = fft_magnitudes(&s);
        let peak = m.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
        assert_eq!(peak, 8);
        assert!((m[8] - 0.5).abs() < 1e-9);
    }

    #[test]
    fn bartlett_even() {
        let w = bartlett(4);
        assert!((w[0] - 0.0).abs() < 1e-12 && (w[3] - 0.0).abs() < 1e-12);
        assert!((w[1] - 2.0 / 3.0).abs() < 1e-12);
    }
}
