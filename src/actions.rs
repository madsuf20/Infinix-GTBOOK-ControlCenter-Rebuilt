//! Aksi yang bisa dipicu dari UI, menu tray, maupun hotkey (F13/F14) —
//! tidak bergantung pada jendela utama yang mungkin sedang tersembunyi.

use crate::hub::{Cmd, Hub};
use std::sync::Arc;

fn repaint(hub: &Hub) {
    if let Some(f) = hub.kb.repaint.lock().unwrap().as_ref() {
        f();
    }
}

pub fn kb_light_on(hub: &Hub) -> bool {
    hub.kb.settings.lock().unwrap().lighting
}

/// `Custom_Board_Checked`: EC KeyLight + lampu keyboard dari aplikasi.
pub fn set_kb_light(hub: &Hub, on: bool) {
    {
        let mut s = hub.kb.settings.lock().unwrap();
        s.lighting = on;
        s.rev += 1;
    }
    hub.send(Cmd::KeyLight(on));
    crate::app::save_keyboard_state(hub);
    repaint(hub);
}

pub fn back_light_on(hub: &Hub) -> bool {
    hub.back.cfg.lock().unwrap().on
}

/// `Custom_Back_Checked`.
pub fn set_back_light(hub: &Hub, on: bool) {
    hub.back.update(|c| c.on = on);
    hub.send(Cmd::BackLight(on));
    save_back(hub);
    repaint(hub);
}

pub fn save_back(hub: &Hub) {
    let b = hub.back.cfg.lock().unwrap().clone();
    crate::config::update(|c| c.back = b);
}

/// Hotkey F13: toggle lampu keyboard (+ popup).
pub fn hotkey_kb(hub: &Arc<Hub>) {
    let on = !kb_light_on(hub);
    set_kb_light(hub, on);
    crate::tray::osd(if on { "osd_kb_on" } else { "osd_kb_off" });
}

/// Hotkey F14: toggle lampu belakang (+ popup).
pub fn hotkey_back(hub: &Arc<Hub>) {
    let on = !back_light_on(hub);
    set_back_light(hub, on);
    crate::tray::osd(if on { "osd_back_on" } else { "osd_back_off" });
}

pub fn set_language(hub: &Hub, i: usize) {
    crate::lang::set(i);
    crate::config::update(|c| c.language = crate::lang::code(i).to_string());
    repaint(hub);
}

pub fn set_auto_start(on: bool) -> Result<(), String> {
    crate::autostart::set(on)?;
    crate::config::update(|c| c.auto_start = on);
    Ok(())
}

pub fn set_win_key_lock(on: bool) {
    crate::winkey::set(on);
    crate::config::update(|c| c.win_key_lock = on);
}
