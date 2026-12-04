//! Klien WMI minimal (COM) — pengganti System.Management di ControlCenter.
//!
//! `root\wmi:ACPIMethod` punya metode `DoMethod`, `MemIO`, `SMI`, `IOPort`
//! dengan parameter `IData` (byte[]) dan hasil `OData` (uint32).
//! Hanya bisa diakses dengan hak administrator.

use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::{SafeArrayAccessData, SafeArrayCreateVector, SafeArrayUnaccessData};
use windows::Win32::System::Variant::*;
use windows::Win32::System::Wmi::*;
use windows::core::{BSTR, PCWSTR, w};

/// Nilai "gagal" yang dipakai aslinya (0x80000001).
pub const FAIL: u32 = 0x8000_0001;

/// Panggil sekali per thread pemakai COM.
pub fn init_thread() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

/// Panggil sekali per proses, sebelum COM lain dipakai.
pub fn init_security() {
    unsafe {
        let _ = CoInitializeSecurity(
            None,
            -1,
            None,
            None,
            RPC_C_AUTHN_LEVEL_DEFAULT,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
            None,
        );
    }
}

fn connect(namespace: &str) -> windows::core::Result<IWbemServices> {
    unsafe {
        let loc: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
        let svc = loc.ConnectServer(&BSTR::from(namespace), &BSTR::new(), &BSTR::new(), &BSTR::new(), 0, &BSTR::new(), None)?;
        CoSetProxyBlanket(
            &svc,
            10, // RPC_C_AUTHN_WINNT
            0,  // RPC_C_AUTHZ_NONE
            PCWSTR::null(),
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )?;
        Ok(svc)
    }
}

fn next(e: &IEnumWbemClassObject) -> Option<IWbemClassObject> {
    let mut objs = [None];
    let mut n = 0u32;
    unsafe {
        let _ = e.Next(WBEM_INFINITE, &mut objs, &mut n);
    }
    if n == 1 { objs[0].take() } else { None }
}

fn fail() -> windows::core::Error {
    windows::core::Error::from_hresult(windows::core::HRESULT(0x8000_4005u32 as i32))
}

fn variant_string(v: &VARIANT) -> Option<String> {
    unsafe {
        let inner = &v.Anonymous.Anonymous;
        (inner.vt == VT_BSTR).then(|| inner.Anonymous.bstrVal.to_string())
    }
}

fn variant_u32(v: &VARIANT) -> Option<u32> {
    unsafe {
        let inner = &v.Anonymous.Anonymous;
        match inner.vt {
            VT_I4 | VT_INT => Some(inner.Anonymous.lVal as u32),
            VT_UI4 | VT_UINT => Some(inner.Anonymous.ulVal),
            VT_I2 => Some(inner.Anonymous.iVal as u32),
            VT_UI2 => Some(inner.Anonymous.uiVal as u32),
            VT_UI1 => Some(inner.Anonymous.bVal as u32),
            _ => None,
        }
    }
}

fn get_prop(obj: &IWbemClassObject, name: PCWSTR) -> Option<VARIANT> {
    let mut v = VARIANT::default();
    unsafe { obj.Get(name, 0, &mut v, None, None).ok()? };
    Some(v)
}

fn byte_array_variant(data: &[u8]) -> windows::core::Result<VARIANT> {
    unsafe {
        let sa = SafeArrayCreateVector(VT_UI1, 0, data.len() as u32);
        if sa.is_null() {
            return Err(fail());
        }
        let mut p = std::ptr::null_mut();
        SafeArrayAccessData(sa, &mut p)?;
        std::ptr::copy_nonoverlapping(data.as_ptr(), p as *mut u8, data.len());
        SafeArrayUnaccessData(sa)?;
        let mut v = VARIANT::default();
        let inner = &mut *v.Anonymous.Anonymous;
        inner.vt = VARENUM(VT_ARRAY.0 | VT_UI1.0);
        inner.Anonymous.parray = sa;
        Ok(v)
    }
}

/// Koneksi ke `root\wmi:ACPIMethod`.
pub struct AcpiMethod {
    svc: IWbemServices,
    class: IWbemClassObject,
    path: BSTR,
}

impl AcpiMethod {
    pub fn open() -> windows::core::Result<AcpiMethod> {
        let svc = connect("root\\wmi")?;
        unsafe {
            let e = svc.CreateInstanceEnum(
                &BSTR::from("ACPIMethod"),
                WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                None,
            )?;
            let inst = next(&e).ok_or_else(|| windows::core::Error::new(windows::core::HRESULT(0x80041002u32 as i32), "ACPIMethod tidak ada"))?;
            let path = BSTR::from(get_prop(&inst, w!("__PATH")).and_then(|v| variant_string(&v)).unwrap_or_default());
            let mut class = None;
            svc.GetObject(&BSTR::from("ACPIMethod"), WBEM_GENERIC_FLAG_TYPE(0), None, Some(&mut class), None)?;
            Ok(AcpiMethod { svc, class: class.unwrap(), path })
        }
    }

    /// Panggil metode dengan buffer 24 byte; hasil `OData` atau `FAIL`.
    pub fn call(&self, method: &str, data: &[u8]) -> u32 {
        self.try_call(method, data).unwrap_or(FAIL)
    }

    fn try_call(&self, method: &str, data: &[u8]) -> windows::core::Result<u32> {
        let wname: Vec<u16> = method.encode_utf16().chain([0]).collect();
        unsafe {
            let mut in_sig = None;
            self.class.GetMethod(PCWSTR(wname.as_ptr()), 0, &mut in_sig, std::ptr::null_mut())?;
            let in_sig = in_sig.ok_or_else(|| fail())?;
            let input = in_sig.SpawnInstance(0)?;
            let mut v = byte_array_variant(data)?;
            let r = input.Put(w!("IData"), 0, &v, 0);
            VariantClear(&mut v)?;
            r?;
            let mut out = None;
            self.svc.ExecMethod(&self.path, &BSTR::from(method), WBEM_GENERIC_FLAG_TYPE(0), None, &input, Some(&mut out), None)?;
            let out = out.ok_or_else(|| fail())?;
            let v = get_prop(&out, w!("OData")).ok_or_else(|| fail())?;
            variant_u32(&v).ok_or_else(fail)
        }
    }
}

/// Query WQL sederhana; kembalikan nilai string properti `prop` dari tiap hasil.
pub fn query_strings(namespace: &str, wql: &str, prop: &str) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(svc) = connect(namespace) else { return out };
    let wprop: Vec<u16> = prop.encode_utf16().chain([0]).collect();
    unsafe {
        let Ok(e) = svc.ExecQuery(
            &BSTR::from("WQL"),
            &BSTR::from(wql),
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        ) else {
            return out;
        };
        while let Some(obj) = next(&e) {
            if let Some(v) = get_prop(&obj, PCWSTR(wprop.as_ptr())) {
                if let Some(s) = variant_string(&v).or_else(|| variant_u32(&v).map(|n| n.to_string())) {
                    out.push(s);
                }
            }
        }
    }
    out
}
