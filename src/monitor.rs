//! Data monitor halaman "System Mode" (port `Page1ViewModel.ExecuteAsync`
//! dan helper `BYDWmi.Win32`). Suhu & kipas dibaca dari EC oleh `hub`.

use std::ffi::c_void;
use windows_sys::Win32::System::Performance::*;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

#[derive(Clone, Default, Debug)]
pub struct StaticInfo {
    pub cpu_name: String,
    pub gpu_name: String,
    pub disk_name: String,
    pub mem_name: String,
    #[allow(dead_code)]
    pub disk_total: String,
    /// Nama produk laptop (Win32_ComputerSystemProduct).
    pub model: String,
    /// Clock dasar CPU (MHz).
    pub cpu_base_mhz: u32,
    /// Frekuensi RAM terkonfigurasi (MT/s seperti di Task Manager).
    pub ram_mhz: u32,
}

impl StaticInfo {
    pub fn has_nvidia(&self) -> bool {
        self.gpu_name.contains("NV")
    }
}

pub fn static_info() -> StaticInfo {
    use crate::wmi::query_strings as q;
    let cpu_name = q("root\\cimv2", "SELECT Name FROM Win32_Processor", "Name").into_iter().next().unwrap_or_default();
    // Utamakan NVIDIA (seperti GetGPUName).
    let gpus = q("root\\cimv2", "SELECT Description FROM Win32_VideoController WHERE Status='OK'", "Description");
    let gpu_name = gpus
        .iter()
        .find(|g| g.contains("NVIDIA"))
        .or(gpus.last())
        .cloned()
        .unwrap_or_default()
        .replace("Family", "");
    let disk_name = q("root\\cimv2", "SELECT Model FROM Win32_DiskDrive WHERE InterfaceType='SCSI'", "Model")
        .into_iter()
        .last()
        .unwrap_or_default();
    let sizes = q("root\\cimv2", "SELECT Size FROM Win32_DiskDrive WHERE InterfaceType='SCSI'", "Size");
    let disk_total = sizes
        .iter()
        .filter_map(|s| s.parse::<f64>().ok())
        .map(|b| to_gb(b, 1024.0))
        .collect::<Vec<_>>()
        .join("+");
    let mf = q("root\\cimv2", "SELECT Manufacturer FROM Win32_PhysicalMemory", "Manufacturer");
    let pn = q("root\\cimv2", "SELECT PartNumber FROM Win32_PhysicalMemory", "PartNumber");
    let mem_name = match (mf.first(), pn.first()) {
        (Some(m), Some(p)) => format!("{}: {}", m.trim(), p.trim()),
        _ => String::new(),
    };
    let vendor = q("root\\cimv2", "SELECT Vendor FROM Win32_ComputerSystemProduct", "Vendor").into_iter().next().unwrap_or_default();
    let product = q("root\\cimv2", "SELECT Name FROM Win32_ComputerSystemProduct", "Name").into_iter().next().unwrap_or_default();
    let model = format!("{} {}", vendor.trim(), product.trim()).trim().to_string();
    let cpu_base_mhz = q("root\\cimv2", "SELECT MaxClockSpeed FROM Win32_Processor", "MaxClockSpeed")
        .into_iter()
        .next()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0);
    let ram_mhz = q("root\\cimv2", "SELECT ConfiguredClockSpeed FROM Win32_PhysicalMemory", "ConfiguredClockSpeed")
        .into_iter()
        .filter_map(|v| v.trim().parse().ok())
        .max()
        .unwrap_or(0);
    StaticInfo { cpu_name: cpu_name.trim().into(), gpu_name: gpu_name.trim().into(), disk_name, mem_name, disk_total, model, cpu_base_mhz, ram_mhz }
}

/// `Win32.ToGB`: bulatkan, maksimal satuan GB.
pub fn to_gb(mut size: f64, m: f64) -> String {
    let units = ["B", "KB", "MB", "GB"];
    let mut i = 0;
    while size >= m && i < 3 {
        size /= m;
        i += 1;
    }
    format!("{}{}", size.round(), units[i])
}

#[derive(Clone, Default, Debug)]
pub struct Usage {
    pub cpu: u32,
    pub gpu: u32,
    pub mem: u32,
    #[allow(dead_code)]
    pub mem_text: String,
    pub disk: u32,
    #[allow(dead_code)]
    pub disk_used: String,
    pub mem_used_gb: f64,
    pub mem_total_gb: f64,
    pub disk_used_gb: f64,
    pub disk_total_gb: f64,
    /// % performa prosesor terhadap clock dasar (bisa >100 saat turbo).
    pub cpu_perf: f64,
    pub gpu_mhz: Option<u32>,
    pub gpu_max_mhz: Option<u32>,
    pub gpu_mem_mhz: Option<u32>,
    pub gpu_power_w: Option<f64>,
    /// VRAM terpakai / total (MB).
    pub gpu_mem: Option<(f64, f64)>,
}

/// Penghitung performa (PDH) yang dipakai ulang tiap detik.
pub struct Counters {
    query: isize,
    cpu: isize,
    perf: isize,
    gpu: Vec<isize>,
    nvml: Option<Nvml>,
}

const GPU_ENGINES: [&str; 6] = ["engtype_3D", "engtype_Copy", "engtype_VideoDecode", "engtype_VideoProcessing", "engtype_Compute", "engtype_GDI Render"];

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

impl Counters {
    pub fn new(use_nvidia: bool) -> Counters {
        let mut query = 0isize;
        let mut cpu = 0isize;
        let mut perf = 0isize;
        let mut gpu = Vec::new();
        unsafe {
            if PdhOpenQueryW(std::ptr::null(), 0, &mut query as *mut isize as *mut _) == 0 {
                PdhAddEnglishCounterW(
                    query as _,
                    wide("\\Processor Information(_Total)\\% Processor Utility").as_ptr(),
                    0,
                    &mut cpu as *mut isize as *mut _,
                );
                PdhAddEnglishCounterW(
                    query as _,
                    wide("\\Processor Information(_Total)\\% Processor Performance").as_ptr(),
                    0,
                    &mut perf as *mut isize as *mut _,
                );
                if !use_nvidia {
                    for e in GPU_ENGINES {
                        let mut h = 0isize;
                        let path = wide(&format!("\\GPU Engine(*{e})\\Utilization Percentage"));
                        if PdhAddEnglishCounterW(query as _, path.as_ptr(), 0, &mut h as *mut isize as *mut _) == 0 {
                            gpu.push(h);
                        }
                    }
                }
                PdhCollectQueryData(query as _);
            }
        }
        Counters { query, cpu, perf, gpu, nvml: if use_nvidia { Nvml::load() } else { None } }
    }

    fn single(&self, h: isize) -> f64 {
        let mut v: PDH_FMT_COUNTERVALUE = unsafe { std::mem::zeroed() };
        let r = unsafe { PdhGetFormattedCounterValue(h as _, PDH_FMT_DOUBLE | 0x8000 /* PDH_FMT_NOCAP100 */, std::ptr::null_mut(), &mut v) };
        if r == 0 { unsafe { v.Anonymous.doubleValue } } else { 0.0 }
    }

    fn array_sum(&self, h: isize) -> f64 {
        let mut size = 0u32;
        let mut count = 0u32;
        unsafe {
            PdhGetFormattedCounterArrayW(h as _, PDH_FMT_DOUBLE, &mut size, &mut count, std::ptr::null_mut());
            if size == 0 {
                return 0.0;
            }
            let mut buf = vec![0u8; size as usize];
            let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if PdhGetFormattedCounterArrayW(h as _, PDH_FMT_DOUBLE, &mut size, &mut count, items) != 0 {
                return 0.0;
            }
            (0..count as usize).map(|i| (*items.add(i)).FmtValue.Anonymous.doubleValue).sum()
        }
    }

    /// Panggil ~1x per detik.
    pub fn sample(&mut self) -> Usage {
        unsafe {
            PdhCollectQueryData(self.query as _);
        }
        let cpu = self.single(self.cpu).round().clamp(0.0, 100.0) as u32;
        let gpu = match &self.nvml {
            Some(n) => n.utilization().unwrap_or(0),
            None => self.gpu.iter().map(|&h| self.array_sum(h)).fold(0.0, f64::max).round().clamp(0.0, 100.0) as u32,
        };

        let mut ms: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        ms.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        let (mut mem, mut mem_text) = (0, String::new());
        let (mut mem_used_gb, mut mem_total_gb) = (0.0, 0.0);
        if unsafe { GlobalMemoryStatusEx(&mut ms) } != 0 {
            let gb = |b: u64| b as f64 / 1024f64.powi(3);
            let total = (gb(ms.ullTotalPhys) * 10.0).round() / 10.0;
            let avail = (gb(ms.ullAvailPhys) * 10.0).round() / 10.0;
            mem = (100.0 - (100.0 * avail / total).round()).clamp(0.0, 100.0) as u32;
            mem_text = format!("{:.1}GB/{}GB", total - avail, total.round());
            mem_used_gb = total - avail;
            mem_total_gb = total;
        }

        let (total, free) = fixed_drives();
        let used = total - free;
        let disk = if total > 0.0 { (100.0 * used / total).round() as u32 } else { 0 };
        let gb = |b: f64| b / 1024f64.powi(3);
        let n = self.nvml.as_ref();
        Usage {
            cpu,
            gpu,
            mem,
            mem_text,
            disk,
            disk_used: to_gb(used, 1024.0),
            mem_used_gb,
            mem_total_gb,
            disk_used_gb: gb(used),
            disk_total_gb: gb(total),
            cpu_perf: self.single(self.perf),
            gpu_mhz: n.and_then(|n| n.clock(0)),
            gpu_max_mhz: n.and_then(|n| n.max_clock(0)),
            gpu_mem_mhz: n.and_then(|n| n.clock(2)),
            gpu_power_w: n.and_then(|n| n.power()),
            gpu_mem: n.and_then(|n| n.memory()),
        }
    }

    pub fn nvidia_temp(&self) -> Option<u32> {
        self.nvml.as_ref().and_then(|n| n.temperature())
    }
}

impl Drop for Counters {
    fn drop(&mut self) {
        if self.query != 0 {
            unsafe {
                PdhCloseQuery(self.query as _);
            }
        }
    }
}

fn fixed_drives() -> (f64, f64) {
    use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives};
    const DRIVE_FIXED: u32 = 3;
    let mask = unsafe { GetLogicalDrives() };
    let (mut total, mut free) = (0f64, 0f64);
    for i in 0..26 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let root = wide(&format!("{}:\\", (b'A' + i as u8) as char));
        if unsafe { GetDriveTypeW(root.as_ptr()) } != DRIVE_FIXED {
            continue;
        }
        let (mut avail, mut t, mut f) = (0u64, 0u64, 0u64);
        if unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut avail, &mut t, &mut f) } != 0 {
            total += t as f64;
            free += f as f64;
        }
    }
    (total, free)
}

// ------------------------------------------------------------------ NVML

/// Pengganti NvAPIWrapper: suhu & utilisasi GPU NVIDIA lewat nvml.dll driver.
struct Nvml {
    _lib: libloading::Library,
    dev: *mut c_void,
    temp: unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32,
    util: unsafe extern "C" fn(*mut c_void, *mut [u32; 2]) -> i32,
    clock: Option<unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32>,
    max_clock: Option<unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32>,
    power: Option<unsafe extern "C" fn(*mut c_void, *mut u32) -> i32>,
    /// nvmlDeviceGetMemoryInfo → { total, free, used } (byte).
    mem: Option<unsafe extern "C" fn(*mut c_void, *mut [u64; 3]) -> i32>,
}

unsafe impl Send for Nvml {}

impl Nvml {
    fn load() -> Option<Nvml> {
        unsafe {
            let lib = libloading::Library::new("nvml.dll")
                .or_else(|_| libloading::Library::new(r"C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll"))
                .ok()?;
            let init: libloading::Symbol<unsafe extern "C" fn() -> i32> = lib.get(b"nvmlInit_v2\0").ok()?;
            if init() != 0 {
                return None;
            }
            let get: libloading::Symbol<unsafe extern "C" fn(u32, *mut *mut c_void) -> i32> =
                lib.get(b"nvmlDeviceGetHandleByIndex_v2\0").ok()?;
            let mut dev = std::ptr::null_mut();
            if get(0, &mut dev) != 0 {
                return None;
            }
            let temp = *lib.get(b"nvmlDeviceGetTemperature\0").ok()?;
            let util = *lib.get(b"nvmlDeviceGetUtilizationRates\0").ok()?;
            let clock = lib.get(b"nvmlDeviceGetClockInfo\0").ok().map(|s| *s);
            let max_clock = lib.get(b"nvmlDeviceGetMaxClockInfo\0").ok().map(|s| *s);
            let power = lib.get(b"nvmlDeviceGetPowerUsage\0").ok().map(|s| *s);
            let mem = lib.get(b"nvmlDeviceGetMemoryInfo\0").ok().map(|s| *s);
            Some(Nvml { _lib: lib, dev, temp, util, clock, max_clock, power, mem })
        }
    }

    fn temperature(&self) -> Option<u32> {
        let mut t = 0u32;
        (unsafe { (self.temp)(self.dev, 0, &mut t) } == 0).then_some(t)
    }

    /// 0 = graphics, 2 = memory (MHz).
    fn clock(&self, kind: u32) -> Option<u32> {
        let mut v = 0u32;
        (unsafe { (self.clock?)(self.dev, kind, &mut v) } == 0).then_some(v)
    }

    fn max_clock(&self, kind: u32) -> Option<u32> {
        let mut v = 0u32;
        (unsafe { (self.max_clock?)(self.dev, kind, &mut v) } == 0).then_some(v)
    }

    fn memory(&self) -> Option<(f64, f64)> {
        let mut m = [0u64; 3];
        (unsafe { (self.mem?)(self.dev, &mut m) } == 0).then(|| (m[2] as f64 / 1048576.0, m[0] as f64 / 1048576.0))
    }

    fn power(&self) -> Option<f64> {
        let mut mw = 0u32;
        (unsafe { (self.power?)(self.dev, &mut mw) } == 0).then_some(mw as f64 / 1000.0)
    }

    fn utilization(&self) -> Option<u32> {
        let mut u = [0u32; 2];
        (unsafe { (self.util)(self.dev, &mut u) } == 0).then_some(u[0])
    }
}
