//! Protokol lampu keyboard Infinix (direkonstruksi dari ControlCenter v1.2.6).
//!
//! Keyboard RGB = USB vendor device VID 0x340E / PID 0x8002, interface 1,
//! interrupt OUT endpoint 0x02. Frame 64 byte, checksum di byte ke-63,
//! dikirim sebagai 65 byte (di-pad nol).

pub type Rgb = [u8; 3];

pub const USB_VID: u16 = 0x340E;
pub const USB_PID: u16 = 0x8002;
pub const USB_INTERFACE: i32 = 1;
pub const USB_EP_OUT: u8 = 0x02;
pub const USB_TIMEOUT_MS: u32 = 3000;
pub const FRAME_LEN: usize = 64;
pub const USB_SEND_LEN: usize = 65;
pub const DEV_ID: u8 = 6;

pub const CMD_KEYBOARD: u8 = 1;
pub const CMD_KEYBOARD12: u8 = 6;
pub const CMD_KEYBOARD34: u8 = 7;
pub const CMD_FAN: u8 = 4;

/// Params "open": dikirim setelah tiap frame supaya firmware tidak auto-close.
pub const PARAM_OPEN: u8 = 9;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zone {
    Keyboard,
    Zone1,
    Zone2,
    Zone3,
    Zone4,
}

impl Zone {
    pub const SPLIT: [Zone; 4] = [Zone::Zone1, Zone::Zone2, Zone::Zone3, Zone::Zone4];

    pub fn key(self) -> &'static str {
        match self {
            Zone::Keyboard => "keyboard",
            Zone::Zone1 => "zone1",
            Zone::Zone2 => "zone2",
            Zone::Zone3 => "zone3",
            Zone::Zone4 => "zone4",
        }
    }

    pub fn from_key(s: &str) -> Option<Zone> {
        [Zone::Keyboard, Zone::Zone1, Zone::Zone2, Zone::Zone3, Zone::Zone4]
            .into_iter()
            .find(|z| z.key() == s)
    }

    pub fn label(self) -> &'static str {
        match self {
            Zone::Keyboard => crate::lang::x("All", "Semua"),
            Zone::Zone1 => "1",
            Zone::Zone2 => "2",
            Zone::Zone3 => "3",
            Zone::Zone4 => "4",
        }
    }

    fn command(self) -> u8 {
        match self {
            Zone::Keyboard => CMD_KEYBOARD,
            Zone::Zone1 | Zone::Zone2 => CMD_KEYBOARD12,
            Zone::Zone3 | Zone::Zone4 => CMD_KEYBOARD34,
        }
    }
}

/// Mode yang dijalankan oleh firmware. GUI hanya memakai Off/Always (mode lain
/// dianimasikan host); sisanya didokumentasikan untuk kelengkapan protokol.
#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FwMode {
    Off,
    Always,
    Breath,
    Gradual,
    Rainbow,
}

/// Params byte (nibble bawah byte 1) untuk kombinasi zona + mode.
/// Keyboard penuh: MODES (off=0, always=1, breath=2, gradual=3, rainbow=4).
/// Zona 1/3: always1..rainbow1 = 0..3, zona 2/4: always2..rainbow2 = 4..7.
fn params(zone: Zone, mode: FwMode) -> u8 {
    let idx = match mode {
        FwMode::Off => return 0,
        FwMode::Always => 0,
        FwMode::Breath => 1,
        FwMode::Gradual => 2,
        FwMode::Rainbow => 3,
    };
    match zone {
        Zone::Keyboard => idx + 1,
        Zone::Zone1 | Zone::Zone3 => idx,
        Zone::Zone2 | Zone::Zone4 => idx + 4,
    }
}

fn set_bit_value(byte: u8, position: u32, flag: bool) -> u8 {
    assert!((1..=8).contains(&position), "position out of range");
    let mask: u32 = if position < 2 { position } else { 2 << ((position - 2) & 31) };
    let mask = mask as u8;
    if flag { byte | mask } else { byte & !mask }
}

/// Port persis dari `_write_bits` (BydCentral): tulis bit `value` mulai di `base`.
fn write_bits(mut byte: u8, value: u8, base: u32) -> u8 {
    let s = format!("{value:b}");
    let len = s.len() as u32;
    for (i, ch) in s.chars().enumerate() {
        byte = set_bit_value(byte, base + len - i as u32, ch == '1');
    }
    byte
}

pub fn keyboard_frame(command: u8, params: u8, rgb: Rgb, level: u8, size: u8) -> [u8; FRAME_LEN] {
    let mut f = [0u8; FRAME_LEN];
    f[0] = DEV_ID;
    let cmd = write_bits(0, command, 4);
    f[1] = write_bits(cmd, params, 0);
    f[2] = size;
    f[7] = rgb[0];
    f[8] = rgb[1];
    f[9] = rgb[2];
    f[10] = level;
    f[63] = f[1..63].iter().fold(0u8, |a, &b| a.wrapping_add(b));
    f
}

pub fn keyboard_level(brightness_pct: f64) -> u8 {
    ((brightness_pct.clamp(0.0, 100.0) * 2.55) as i64 & 255) as u8
}

pub fn zone_frame(zone: Zone, mode: FwMode, color: Rgb, brightness_pct: f64) -> [u8; FRAME_LEN] {
    let (p, color, bright) = if mode == FwMode::Off {
        // Zona terpisah dimatikan dengan "always" + hitam (sama seperti aslinya).
        let p = if zone == Zone::Keyboard { 0 } else { params(zone, FwMode::Always) };
        (p, [0, 0, 0], 0.0)
    } else {
        (params(zone, mode), color, brightness_pct)
    };
    keyboard_frame(zone.command(), p, color, keyboard_level(bright), 4)
}

pub fn open_frame() -> [u8; FRAME_LEN] {
    keyboard_frame(CMD_KEYBOARD, PARAM_OPEN, [0, 0, 0], 0, 4)
}

/// Command 4 (`Fan_Ctrl`): 0 Office, 1 Performance, 2 Gaming, 3 FullSpeed, 4 FullSpeedOff.
pub fn fan_frame(params: u8) -> [u8; FRAME_LEN] {
    keyboard_frame(CMD_FAN, params, [0, 0, 0], 0, 0)
}

pub fn usb_payload(frame: &[u8; FRAME_LEN]) -> [u8; USB_SEND_LEN] {
    let mut out = [0u8; USB_SEND_LEN];
    out[..FRAME_LEN].copy_from_slice(frame);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_bytes_match_python() {
        // keyboard always merah 80%: byte1 = (1<<4)|1, level = int(80*2.55) = 204
        let f = zone_frame(Zone::Keyboard, FwMode::Always, [255, 0, 0], 80.0);
        assert_eq!(&f[..11], &[6, 0x11, 4, 0, 0, 0, 0, 255, 0, 0, 204]);
        let sum: u32 = f[1..63].iter().map(|&b| b as u32).sum();
        assert_eq!(f[63] as u32, sum & 255);
    }

    #[test]
    fn open_and_zone_params() {
        assert_eq!(open_frame()[1], 0x19);
        assert_eq!(zone_frame(Zone::Zone2, FwMode::Always, [1, 2, 3], 100.0)[1], 0x64);
        assert_eq!(zone_frame(Zone::Zone3, FwMode::Off, [9, 9, 9], 100.0)[1], 0x70);
        assert_eq!(zone_frame(Zone::Zone4, FwMode::Rainbow, [0; 3], 0.0)[1], 0x77);
    }
}
