//! Monitor baterai: kapasitas desain/penuh/sisa, laju daya & siklus lewat
//! IOCTL baterai (WMI tidak menyediakan kapasitas desain di laptop ini).

use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Power::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct Info {
    pub design_mwh: u32,
    pub full_mwh: u32,
    pub remaining_mwh: u32,
    /// mW; negatif = mengosongkan, positif = mengisi.
    pub rate_mw: i32,
    pub voltage_mv: u32,
    pub cycles: u32,
}

impl Info {
    /// Kesehatan (%) = kapasitas penuh / kapasitas desain.
    pub fn health(&self) -> Option<f32> {
        (self.design_mwh > 0 && self.full_mwh > 0).then(|| (self.full_mwh as f32 / self.design_mwh as f32 * 100.0).min(100.0))
    }

    /// Perkiraan detik sampai kosong (mengosongkan) atau penuh (mengisi).
    pub fn eta_secs(&self) -> Option<u32> {
        let r = self.rate_mw.unsigned_abs();
        if r < 100 {
            return None;
        }
        let mwh = if self.rate_mw < 0 { self.remaining_mwh } else { self.full_mwh.saturating_sub(self.remaining_mwh) };
        Some((mwh as u64 * 3600 / r as u64) as u32)
    }
}

unsafe fn ioctl<I, O: Default>(h: windows_sys::Win32::Foundation::HANDLE, code: u32, input: &I) -> Option<O> {
    let mut out = O::default();
    let mut n = 0u32;
    let ok = unsafe {
        DeviceIoControl(h, code, (input as *const I).cast(), size_of::<I>() as u32, (&mut out as *mut O).cast(), size_of::<O>() as u32, &mut n, std::ptr::null_mut())
    };
    (ok != 0).then_some(out)
}

/// Baterai sistem pertama; None bila tidak ada / tidak terbaca.
pub fn read() -> Option<Info> {
    let path = crate::device::interface_paths(&GUID_DEVICE_BATTERY).into_iter().next()?;
    let w: Vec<u16> = path.encode_utf16().chain([0]).collect();
    unsafe {
        let h = CreateFileW(w.as_ptr(), GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, std::ptr::null_mut());
        if h == INVALID_HANDLE_VALUE {
            return None;
        }
        let r = (|| {
            let tag: u32 = ioctl(h, IOCTL_BATTERY_QUERY_TAG, &0u32)?;
            let q = BATTERY_QUERY_INFORMATION { BatteryTag: tag, InformationLevel: BatteryInformation, AtRate: 0 };
            let bi: BATTERY_INFORMATION = ioctl(h, IOCTL_BATTERY_QUERY_INFORMATION, &q)?;
            let ws = BATTERY_WAIT_STATUS { BatteryTag: tag, ..Default::default() };
            let st: BATTERY_STATUS = ioctl(h, IOCTL_BATTERY_QUERY_STATUS, &ws)?;
            let known = |v: u32| if v == BATTERY_UNKNOWN_CAPACITY { 0 } else { v };
            Some(Info {
                design_mwh: bi.DesignedCapacity,
                full_mwh: bi.FullChargedCapacity,
                remaining_mwh: known(st.Capacity),
                rate_mw: if st.Rate as u32 == BATTERY_UNKNOWN_RATE { 0 } else { st.Rate },
                voltage_mv: known(st.Voltage),
                cycles: bi.CycleCount,
            })
        })();
        CloseHandle(h);
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derived() {
        let i = Info { design_mwh: 60000, full_mwh: 54000, remaining_mwh: 27000, rate_mw: -13500, voltage_mv: 12000, cycles: 3 };
        assert_eq!(i.health(), Some(90.0));
        assert_eq!(i.eta_secs(), Some(7200));
        assert_eq!(Info { rate_mw: 27000, ..i }.eta_secs(), Some(3600));
        assert_eq!(Info { rate_mw: 0, ..i }.eta_secs(), None);
    }

    #[test]
    fn reads_real_battery() {
        // Laptop pengembang punya baterai; di mesin tanpa baterai cukup None.
        if let Some(i) = read() {
            assert!(i.full_mwh > 0, "{i:?}");
            println!("{i:?}");
        }
    }
}
