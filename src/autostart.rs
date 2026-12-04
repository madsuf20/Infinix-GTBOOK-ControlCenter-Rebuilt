//! Mulai otomatis lewat Task Scheduler (port `AppControl.CreateTask`):
//! pemicu logon + jeda 3 detik, run level tertinggi, argumen `-minimized`.

use std::os::windows::process::CommandExt;
use std::process::Command;

pub const TASK: &str = "InfinixControlCenter";
/// Nama tugas milik ControlCenter asli.
pub const CC_TASK: &str = "ControlCenter";
const NO_WINDOW: u32 = 0x0800_0000;

fn schtasks(args: &[&str]) -> Result<String, String> {
    let out = Command::new("schtasks.exe").args(args).creation_flags(NO_WINDOW).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn set(enabled: bool) -> Result<(), String> {
    if !enabled {
        if exists(TASK) {
            schtasks(&["/Delete", "/TN", TASK, "/F"])?;
        }
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let tr = format!("\"{}\" -minimized", exe.display());
    schtasks(&["/Create", "/TN", TASK, "/TR", &tr, "/SC", "ONLOGON", "/DELAY", "0000:03", "/RL", "HIGHEST", "/F"]).map(|_| ())
}

pub fn exists(name: &str) -> bool {
    schtasks(&["/Query", "/TN", name]).is_ok()
}

/// Apakah tugas autostart ControlCenter asli masih aktif?
pub fn cc_task_enabled() -> bool {
    // Status teks schtasks dilokalkan; XML tidak.
    match schtasks(&["/Query", "/TN", CC_TASK, "/XML"]) {
        Ok(s) => !s.split("<Settings>").nth(1).unwrap_or("").contains("<Enabled>false</Enabled>"),
        Err(_) => false,
    }
}

pub fn disable_cc_task() -> Result<(), String> {
    schtasks(&["/Change", "/TN", CC_TASK, "/DISABLE"]).map(|_| ())
}
