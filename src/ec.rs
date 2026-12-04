//! Akses EC/BIOS — port langsung `BYDWmi.WmiServer` + `BYDWmi.Wmi`
//! (BYDWmi2.dll di ControlCenter). Urutan register sama persis dengan aslinya.
//!
//! EC diakses lewat "mailbox" di port I/O 0x300 (`MemIO`). Satu operasi EC
//! terdiri dari beberapa panggilan sehingga tidak boleh diselingi proses lain
//! (mis. ControlCenter asli) — pemanggil wajib memastikan itu.

use crate::wmi::{AcpiMethod, FAIL};

const G_PORT: u32 = 0x300;
const HDR: [u8; 4] = *b"BYDL";

pub struct Ec {
    m: AcpiMethod,
}

fn buf() -> [u8; 24] {
    let mut a = [0u8; 24];
    a[..4].copy_from_slice(&HDR);
    a
}

impl Ec {
    pub fn open() -> Result<Ec, String> {
        AcpiMethod::open().map(|m| Ec { m }).map_err(|e| e.message().to_string())
    }

    // ---------------------------------------------------------- WmiServer

    /// `WmiServer.WMI` → metode `DoMethod`.
    pub fn wmi(&self, cmd: u32, rw: u8, length: u8, data: Option<u8>) -> u32 {
        let mut a = buf();
        a[4..8].copy_from_slice(&cmd.to_le_bytes());
        a[13] = length;
        if let Some(d) = data {
            a[16] = d;
        }
        let _ = rw; // aslinya tidak dipakai di buffer
        self.m.call("DoMethod", &a)
    }

    /// `WmiServer.IO` → metode `MemIO` (akses port I/O 8-bit).
    pub fn io(&self, address: u32, rw: u8, index: u8, data: u8) -> u32 {
        let mut a = buf();
        a[4] = address as u8;
        a[5] = (address >> 8) as u8;
        a[12] = 1;
        a[13] = rw;
        a[14] = 8;
        a[15] = index;
        a[16] = data;
        self.m.call("MemIO", &a)
    }

    /// `WmiServer.Memory` (baca memori fisik, lebar 8/16/32).
    pub fn memory_read(&self, address: u32, length: u8) -> u32 {
        let mut a = buf();
        a[4..8].copy_from_slice(&address.to_le_bytes());
        a[12] = 0;
        a[13] = 0;
        a[14] = length;
        self.m.call("MemIO", &a)
    }

    /// `WmiServer.SMI`.
    pub fn smi(&self, cmd: u32, rw: u8, length: u8, data: Option<u8>) -> u32 {
        let mut a = buf();
        a[4..8].copy_from_slice(&cmd.to_le_bytes());
        a[12] = rw;
        a[13] = length;
        if rw == 1 {
            match data {
                Some(d) => a[16] = d,
                None => return FAIL,
            }
        }
        self.m.call("SMI", &a)
    }

    pub fn ec_write(&self, address: u8, value: u8) -> u32 {
        self.io(G_PORT, 1, 148, 0);
        self.io(G_PORT, 1, 145, 0);
        self.io(G_PORT, 1, 146, 0);
        self.io(G_PORT, 1, 146, 1);
        self.io(G_PORT, 1, 144, 0);
        self.io(G_PORT, 1, 145, address);
        self.io(G_PORT, 1, 160, value);
        self.io(G_PORT, 1, 147, 161);
        128
    }

    pub fn ec_read(&self, address: u8) -> u32 {
        self.io(G_PORT, 1, 148, 0);
        self.io(G_PORT, 1, 146, 1);
        self.io(G_PORT, 1, 144, 0);
        self.io(G_PORT, 1, 145, address);
        self.io(G_PORT, 1, 147, 160);
        self.io(G_PORT, 0, 160, 0)
    }

    // ---------------------------------------------------------- Wmi (API)

    pub fn cpu_temp(&self) -> u32 {
        self.ec_read(10)
    }

    pub fn core_cpu_temp(&self) -> u32 {
        self.ec_read(12)
    }

    #[allow(dead_code)]
    pub fn gpu_temp_wmi(&self) -> u32 {
        self.wmi(4, 0, 0, None)
    }

    /// 0 = Office, 1 = Performance (Balance), 2 = Gaming, 3 = (khusus).
    pub fn performance_mode(&self) -> u32 {
        self.ec_read(64)
    }

    pub fn set_performance_mode(&self, mode: u8) {
        self.ec_write(64, mode.min(3));
    }

    pub fn igpu_temp(&self) -> u32 {
        100u32.wrapping_sub(self.memory_read(0xFEDC_59C2, 8))
    }

    pub fn ec_version(&self) -> String {
        self.io(G_PORT, 1, 144, 0);
        self.io(G_PORT, 1, 145, 0);
        self.io(G_PORT, 1, 146, 1);
        self.io(G_PORT, 1, 147, 160);
        let c1 = self.io(G_PORT, 0, 160, 0) as u8 as char;
        self.io(G_PORT, 1, 145, 1);
        self.io(G_PORT, 1, 147, 160);
        let c2 = self.io(G_PORT, 0, 160, 0) as u8 as char;
        self.io(G_PORT, 1, 145, 2);
        self.io(G_PORT, 1, 147, 160);
        let c3 = self.io(G_PORT, 0, 160, 0) as u8 as char;
        self.io(G_PORT, 1, 145, 3);
        self.io(G_PORT, 1, 147, 160);
        let c4 = self.io(G_PORT, 0, 160, 0) as u8 as char;
        format!("{c1}{c2}.{c3}{c4}")
    }

    /// Bit 0 EC[94] = lampu keyboard dimatikan EC.
    pub fn light1(&self) -> u32 {
        self.ec_read(94) & 1
    }

    /// Bit 1 EC[94] = lampu belakang dimatikan EC.
    pub fn light2(&self) -> u32 {
        self.ec_read(94) & 2
    }

    fn light_page_status(&self) -> u32 {
        self.ec_read(94) & 0x80
    }

    /// `setLightPageStatus`: bit 7 = mode kustom (bukan default EC).
    pub fn set_light_page_status(&self, is_default: bool) {
        let l1 = self.light1();
        let l2 = self.light2();
        let v = if is_default { l1 | l2 } else { 0x80 | l1 | l2 };
        self.ec_write(94, v as u8);
    }

    pub fn key_light(&self, open: bool) {
        let l2 = self.light2();
        let ps = self.light_page_status();
        let v = if open { l2 | ps } else { 1 | l2 | ps };
        self.ec_write(94, v as u8);
    }

    pub fn back_light(&self, open: bool) {
        let l1 = self.light1();
        let ps = self.light_page_status();
        let v = if open { l1 | ps } else { 2 | l1 | ps };
        self.ec_write(94, v as u8);
    }

    pub fn set_usb_charging(&self, on: bool) {
        if on {
            self.ec_write(78, 2);
            self.smi(3, 1, 0, Some(1));
        } else {
            self.ec_write(78, 0);
            self.smi(3, 1, 0, Some(0));
        }
    }

    pub fn usb_charging(&self) -> u32 {
        self.smi(3, 0, 0, None)
    }

    /// 1 = dGPU saja, 2 = Dinamis, 3 = iGPU saja.
    pub fn set_gpu_mode(&self, mode: u8) {
        match mode {
            1 => self.ec_write(192, 1),
            3 => self.ec_write(192, 3),
            _ => self.ec_write(192, 2),
        };
    }

    pub fn gpu_mode(&self) -> u32 {
        let mut v = self.ec_read(192);
        let mut tries = 3;
        while v > 3 && tries > 0 {
            v = self.ec_read(192);
            tries -= 1;
        }
        v
    }

    pub fn set_fan_full(&self, on: bool) {
        let pm = self.performance_mode();
        if on && pm == 0 {
            self.ec_write(65, 1);
            self.ec_write(76, 73);
            self.ec_write(77, 96);
        } else if on && pm == 1 {
            self.ec_write(65, 1);
            self.ec_write(76, 104);
            self.ec_write(77, 140);
        } else if on && pm == 2 {
            self.ec_write(65, 1);
            self.ec_write(76, 144);
            self.ec_write(77, 183);
        } else {
            self.ec_write(65, 0);
        }
    }

    pub fn fan_full(&self) -> u32 {
        self.ec_read(65)
    }

    /// RPM / 100.
    pub fn cpu_fan_max(&self) -> u32 {
        self.ec_read(6)
    }

    pub fn gpu_fan_max(&self) -> u32 {
        self.ec_read(7)
    }

    pub fn cpu_fan(&self) -> u32 {
        self.ec_read(8)
    }

    pub fn gpu_fan(&self) -> u32 {
        self.ec_read(9)
    }

    #[allow(dead_code)]
    pub fn sku_id(&self) -> u32 {
        self.ec_read(5)
    }
}
