//! Pengiriman frame ke controller keyboard.
//!
//! Dua backend:
//!  * `Hid`    — WriteFile langsung ke interface HID vendor (MI_01) memakai
//!               driver bawaan Windows. Tidak butuh DLL tambahan.
//!  * `LibUsb` — alur yang sama dengan ControlCenter/program lama: libusb-1.0.dll,
//!               claim interface 1, interrupt transfer ke endpoint 0x02.

use crate::protocol::*;
use std::ffi::{c_char, c_void};
use std::ptr::{null, null_mut};

pub trait Backend: Send {
    fn name(&self) -> &'static str;
    fn write(&mut self, data: &[u8; USB_SEND_LEN]) -> Result<(), String>;
}

/// Buka backend pertama yang tersedia (HID native, lalu libusb).
pub fn open(prefer: Option<&str>) -> Result<Box<dyn Backend>, String> {
    let mut errors = Vec::new();
    let order: &[&str] = match prefer {
        Some("libusb") => &["libusb"],
        Some("hid") => &["hid"],
        _ => &["hid", "libusb"],
    };
    for &b in order {
        let r: Result<Box<dyn Backend>, String> = match b {
            "hid" => Hid::open().map(|d| Box::new(d) as _),
            _ => LibUsb::open().map(|d| Box::new(d) as _),
        };
        match r {
            Ok(d) => return Ok(d),
            Err(e) => errors.push(format!("{b}: {e}")),
        }
    }
    Err(errors.join("; "))
}

// ---------------------------------------------------------------- HID native

mod hid {
    pub use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
    pub use windows_sys::Win32::Devices::HumanInterfaceDevice::*;
    pub use windows_sys::Win32::Foundation::*;
    pub use windows_sys::Win32::Storage::FileSystem::*;
}

pub struct Hid {
    handle: hid::HANDLE,
    report_len: usize,
}

// HANDLE hanya dipakai dari satu thread pada satu waktu.
unsafe impl Send for Hid {}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

impl Hid {
    fn device_paths() -> Vec<String> {
        let mut guid = unsafe { std::mem::zeroed() };
        unsafe { hid::HidD_GetHidGuid(&mut guid) };
        interface_paths(&guid)
    }
}

/// Path semua device interface `guid` yang terpasang (SetupDi).
pub fn interface_paths(guid: &windows_sys::core::GUID) -> Vec<String> {
        use hid::*;
        let guid = *guid;
        let mut out = Vec::new();
        unsafe {
            let set = SetupDiGetClassDevsW(&guid, null(), null_mut(), DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
            if set == INVALID_HANDLE_VALUE as isize {
                return out;
            }
            let mut idx = 0;
            loop {
                let mut ifd: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
                ifd.cbSize = size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
                if SetupDiEnumDeviceInterfaces(set, null(), &guid, idx, &mut ifd) == 0 {
                    break;
                }
                idx += 1;
                let mut need = 0u32;
                SetupDiGetDeviceInterfaceDetailW(set, &ifd, null_mut(), 0, &mut need, null_mut());
                if need == 0 {
                    continue;
                }
                let mut buf = vec![0u64; (need as usize).div_ceil(8)];
                let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
                (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
                if SetupDiGetDeviceInterfaceDetailW(set, &ifd, detail, need, null_mut(), null_mut()) == 0 {
                    continue;
                }
                let p = (*detail).DevicePath.as_ptr();
                let len = (0..).take_while(|&i| *p.add(i) != 0).count();
                out.push(String::from_utf16_lossy(std::slice::from_raw_parts(p, len)));
            }
            SetupDiDestroyDeviceInfoList(set);
        }
        out
}

impl Hid {

    pub fn open() -> Result<Hid, String> {
        use hid::*;
        let id = format!("vid_{USB_VID:04x}&pid_{USB_PID:04x}");
        let mi = format!("mi_{USB_INTERFACE:02x}");
        let paths: Vec<String> = Self::device_paths()
            .into_iter()
            .filter(|p| {
                let l = p.to_lowercase();
                l.contains(&id) && l.contains(&mi)
            })
            .collect();
        if paths.is_empty() {
            return Err(format!("interface HID {USB_VID:04X}:{USB_PID:04X} MI_01 tidak ditemukan"));
        }
        let mut last = String::new();
        for path in paths {
            unsafe {
                let w = wide(&path);
                let h = CreateFileW(
                    w.as_ptr(),
                    GENERIC_READ | GENERIC_WRITE,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    null(),
                    OPEN_EXISTING,
                    0,
                    null_mut(),
                );
                if h == INVALID_HANDLE_VALUE {
                    last = format!("CreateFile gagal (err {})", GetLastError());
                    continue;
                }
                let mut pp: PHIDP_PREPARSED_DATA = 0;
                let mut caps: HIDP_CAPS = std::mem::zeroed();
                let ok = HidD_GetPreparsedData(h, &mut pp) && HidP_GetCaps(pp, &mut caps) == HIDP_STATUS_SUCCESS;
                if pp != 0 {
                    HidD_FreePreparsedData(pp);
                }
                if ok && caps.OutputReportByteLength as usize >= FRAME_LEN {
                    return Ok(Hid { handle: h, report_len: caps.OutputReportByteLength as usize });
                }
                last = format!("output report {} byte tidak cocok", caps.OutputReportByteLength);
                CloseHandle(h);
            }
        }
        Err(last)
    }
}

impl Backend for Hid {
    fn name(&self) -> &'static str {
        "HID"
    }

    fn write(&mut self, data: &[u8; USB_SEND_LEN]) -> Result<(), String> {
        use hid::*;
        // Byte 0 frame (DEV_ID = 6) adalah report ID; panjang buffer = panjang report.
        let mut buf = vec![0u8; self.report_len];
        let n = buf.len().min(data.len());
        buf[..n].copy_from_slice(&data[..n]);
        unsafe {
            let mut written = 0u32;
            if WriteFile(self.handle, buf.as_ptr(), buf.len() as u32, &mut written, null_mut()) != 0 {
                return Ok(());
            }
            let err = GetLastError();
            if HidD_SetOutputReport(self.handle, buf.as_ptr() as *const c_void, buf.len() as u32) {
                return Ok(());
            }
            Err(format!("WriteFile HID gagal (err {err})"))
        }
    }
}

impl Drop for Hid {
    fn drop(&mut self) {
        unsafe { hid::CloseHandle(self.handle) };
    }
}

// ------------------------------------------------------------------- libusb

type Ctx = *mut c_void;
type Dev = *mut c_void;
type Handle = *mut c_void;
type TransferFn = unsafe extern "C" fn(Handle, u8, *mut u8, i32, *mut i32, u32) -> i32;

pub struct LibUsb {
    lib: libloading::Library,
    ctx: Ctx,
    handle: Handle,
    tried_config: bool,
}

unsafe impl Send for LibUsb {}

fn find_libusb() -> Option<std::path::PathBuf> {
    let mut cands = Vec::new();
    if let Ok(p) = std::env::var("LIBUSB_PATH") {
        cands.push(p.into());
    }
    cands.push(std::path::PathBuf::from(r"C:\Program Files\ControlCenter\libusb-1.0.dll"));
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
        cands.push(dir.join("libusb-1.0.dll"));
    }
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    cands.push(format!(r"{root}\System32\libusb-1.0.dll").into());
    cands.into_iter().find(|p| p.is_file())
}

impl LibUsb {
    unsafe fn sym<T: Copy>(&self, name: &[u8]) -> Result<T, String> {
        unsafe { self.lib.get::<T>(name).map(|s| *s).map_err(|e| e.to_string()) }
    }

    fn error(&self, code: i32) -> String {
        unsafe {
            match self.sym::<unsafe extern "C" fn(i32) -> *const c_char>(b"libusb_strerror\0") {
                Ok(f) => std::ffi::CStr::from_ptr(f(code)).to_string_lossy().into_owned(),
                Err(_) => format!("kode {code}"),
            }
        }
    }

    pub fn open() -> Result<LibUsb, String> {
        let path = find_libusb().ok_or("libusb-1.0.dll tidak ditemukan")?;
        let lib = unsafe { libloading::Library::new(&path) }.map_err(|e| e.to_string())?;
        let mut me = LibUsb { lib, ctx: null_mut(), handle: null_mut(), tried_config: false };
        unsafe {
            let init: unsafe extern "C" fn(*mut Ctx) -> i32 = me.sym(b"libusb_init\0")?;
            if init(&mut me.ctx) != 0 {
                return Err("libusb_init gagal".into());
            }
            let get_list: unsafe extern "C" fn(Ctx, *mut *mut Dev) -> isize = me.sym(b"libusb_get_device_list\0")?;
            let free_list: unsafe extern "C" fn(*mut Dev, i32) = me.sym(b"libusb_free_device_list\0")?;
            let get_desc: unsafe extern "C" fn(Dev, *mut u8) -> i32 = me.sym(b"libusb_get_device_descriptor\0")?;
            let open: unsafe extern "C" fn(Dev, *mut Handle) -> i32 = me.sym(b"libusb_open\0")?;
            let claim: unsafe extern "C" fn(Handle, i32) -> i32 = me.sym(b"libusb_claim_interface\0")?;

            let mut list: *mut Dev = null_mut();
            let cnt = get_list(me.ctx, &mut list);
            let mut found: Option<Dev> = None;
            for i in 0..cnt.max(0) as usize {
                let dev = *list.add(i);
                let mut d = [0u8; 18];
                if get_desc(dev, d.as_mut_ptr()) != 0 {
                    continue;
                }
                let vid = u16::from_le_bytes([d[8], d[9]]);
                let pid = u16::from_le_bytes([d[10], d[11]]);
                if vid == USB_VID && pid == USB_PID {
                    found = Some(dev);
                    break;
                }
            }
            let rc = match found {
                Some(dev) => open(dev, &mut me.handle),
                None => -4,
            };
            if !list.is_null() {
                free_list(list, 1);
            }
            if found.is_none() {
                return Err(format!("device {USB_VID:04X}:{USB_PID:04X} tidak ditemukan oleh libusb"));
            }
            if rc != 0 || me.handle.is_null() {
                return Err(format!("libusb_open gagal ({})", me.error(rc)));
            }
            let rc = claim(me.handle, USB_INTERFACE);
            if rc != 0 {
                return Err(format!("libusb_claim_interface({USB_INTERFACE}) gagal: {}", me.error(rc)));
            }
        }
        Ok(me)
    }

    fn transfer(&self, data: &[u8]) -> i32 {
        let mut buf = data.to_vec();
        let mut n = 0i32;
        unsafe {
            for name in [&b"libusb_interrupt_transfer\0"[..], b"libusb_bulk_transfer\0"] {
                if let Ok(f) = self.sym::<TransferFn>(name) {
                    let rc = f(self.handle, USB_EP_OUT, buf.as_mut_ptr(), buf.len() as i32, &mut n, USB_TIMEOUT_MS);
                    if rc == 0 {
                        return 0;
                    }
                    if name.starts_with(b"libusb_bulk") {
                        return rc;
                    }
                }
            }
        }
        -99
    }
}

impl Backend for LibUsb {
    fn name(&self) -> &'static str {
        "libusb"
    }

    fn write(&mut self, data: &[u8; USB_SEND_LEN]) -> Result<(), String> {
        let mut rc = self.transfer(data);
        if rc != 0 && !self.tried_config {
            self.tried_config = true;
            unsafe {
                if let Ok(f) = self.sym::<unsafe extern "C" fn(Handle, i32) -> i32>(b"libusb_set_configuration\0") {
                    f(self.handle, 1);
                }
            }
            rc = self.transfer(data);
        }
        if rc != 0 { Err(format!("transfer USB gagal: {}", self.error(rc))) } else { Ok(()) }
    }
}

impl Drop for LibUsb {
    fn drop(&mut self) {
        unsafe {
            if !self.handle.is_null() {
                if let Ok(f) = self.sym::<unsafe extern "C" fn(Handle, i32) -> i32>(b"libusb_release_interface\0") {
                    f(self.handle, USB_INTERFACE);
                }
                if let Ok(f) = self.sym::<unsafe extern "C" fn(Handle)>(b"libusb_close\0") {
                    f(self.handle);
                }
            }
            if !self.ctx.is_null() {
                if let Ok(f) = self.sym::<unsafe extern "C" fn(Ctx)>(b"libusb_exit\0") {
                    f(self.ctx);
                }
            }
        }
    }
}
