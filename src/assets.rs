//! Gambar dari ControlCenter asli, ditanam ke dalam exe.

use std::sync::OnceLock;

pub const PNG: &[(&str, &[u8])] = &[
    ("back_light", include_bytes!("../assets/back_light.png")),
    ("battery_frame", include_bytes!("../assets/battery_frame.png")),
    ("bolt", include_bytes!("../assets/bolt.png")),
    ("charging", include_bytes!("../assets/charging.png")),
    ("chip", include_bytes!("../assets/chip.png")),
    ("cpuf", include_bytes!("../assets/cpuf.png")),
    ("cput", include_bytes!("../assets/cput.png")),
    ("disk", include_bytes!("../assets/disk.png")),
    ("fan", include_bytes!("../assets/fan.png")),
    ("fan2", include_bytes!("../assets/fan2.png")),
    ("gauge_cpu", include_bytes!("../assets/gauge_cpu.png")),
    ("gauge_gpu", include_bytes!("../assets/gauge_gpu.png")),
    ("gpuf", include_bytes!("../assets/gpuf.png")),
    ("gput", include_bytes!("../assets/gput.png")),
    ("icon_ao_off", include_bytes!("../assets/icon_ao_off.png")),
    ("icon_ao_on", include_bytes!("../assets/icon_ao_on.png")),
    ("icon_br_off", include_bytes!("../assets/icon_br_off.png")),
    ("icon_br_on", include_bytes!("../assets/icon_br_on.png")),
    ("icon_cl_off", include_bytes!("../assets/icon_cl_off.png")),
    ("icon_cl_on", include_bytes!("../assets/icon_cl_on.png")),
    ("icon_eco_off", include_bytes!("../assets/icon_eco_off.png")),
    ("icon_eco_on", include_bytes!("../assets/icon_eco_on.png")),
    ("icon_fl_off", include_bytes!("../assets/icon_fl_off.png")),
    ("icon_fl_on", include_bytes!("../assets/icon_fl_on.png")),
    ("icon_fw_off", include_bytes!("../assets/icon_fw_off.png")),
    ("icon_fw_on", include_bytes!("../assets/icon_fw_on.png")),
    ("icon_ga_off", include_bytes!("../assets/icon_ga_off.png")),
    ("icon_ga_on", include_bytes!("../assets/icon_ga_on.png")),
    ("icon_gam_off", include_bytes!("../assets/icon_gam_off.png")),
    ("icon_gam_on", include_bytes!("../assets/icon_gam_on.png")),
    ("icon_li_off", include_bytes!("../assets/icon_li_off.png")),
    ("icon_li_on", include_bytes!("../assets/icon_li_on.png")),
    ("icon_lig_off", include_bytes!("../assets/icon_lig_off.png")),
    ("icon_lig_on", include_bytes!("../assets/icon_lig_on.png")),
    ("icon_mu_off", include_bytes!("../assets/icon_mu_off.png")),
    ("icon_mu_on", include_bytes!("../assets/icon_mu_on.png")),
    ("icon_offi_off", include_bytes!("../assets/icon_offi_off.png")),
    ("icon_offi_on", include_bytes!("../assets/icon_offi_on.png")),
    ("icon_per_off", include_bytes!("../assets/icon_per_off.png")),
    ("icon_per_on", include_bytes!("../assets/icon_per_on.png")),
    ("icon_rb_off", include_bytes!("../assets/icon_rb_off.png")),
    ("icon_rb_on", include_bytes!("../assets/icon_rb_on.png")),
    ("icon_re_off", include_bytes!("../assets/icon_re_off.png")),
    ("icon_re_on", include_bytes!("../assets/icon_re_on.png")),
    ("icon_sys_off", include_bytes!("../assets/icon_sys_off.png")),
    ("icon_sys_on", include_bytes!("../assets/icon_sys_on.png")),
    ("icon_wa_off", include_bytes!("../assets/icon_wa_off.png")),
    ("icon_wa_on", include_bytes!("../assets/icon_wa_on.png")),
    ("kb_zone0", include_bytes!("../assets/kb_zone0.png")),
    ("kb_zone1", include_bytes!("../assets/kb_zone1.png")),
    ("kb_zone2", include_bytes!("../assets/kb_zone2.png")),
    ("kb_zone3", include_bytes!("../assets/kb_zone3.png")),
    ("kb_zone4", include_bytes!("../assets/kb_zone4.png")),
    ("favicon_png", include_bytes!("../assets/favicon_png.png")),
    ("laptop_hero", include_bytes!("../assets/laptop_hero.png")),
    ("kb_hd0", include_bytes!("../assets/kb_hd0.png")),
    ("kb_hd1", include_bytes!("../assets/kb_hd1.png")),
    ("kb_hd2", include_bytes!("../assets/kb_hd2.png")),
    ("kb_hd3", include_bytes!("../assets/kb_hd3.png")),
    ("kb_hd4", include_bytes!("../assets/kb_hd4.png")),
    ("keyboard", include_bytes!("../assets/keyboard.png")),
    ("logo", include_bytes!("../assets/logo.png")),
    ("memory", include_bytes!("../assets/memory.png")),
    ("mode_gaming", include_bytes!("../assets/mode_gaming.png")),
    ("mode_office", include_bytes!("../assets/mode_office.png")),
    ("mode_performance", include_bytes!("../assets/mode_performance.png")),
    ("nav_clo", include_bytes!("../assets/nav_clo.png")),
    ("nav_clo_b", include_bytes!("../assets/nav_clo_b.png")),
    ("nav_hid", include_bytes!("../assets/nav_hid.png")),
    ("nav_hid_b", include_bytes!("../assets/nav_hid_b.png")),
    ("nav_lig", include_bytes!("../assets/nav_lig.png")),
    ("nav_lig_b", include_bytes!("../assets/nav_lig_b.png")),
    ("nav_lig_off", include_bytes!("../assets/nav_lig_off.png")),
    ("nav_mod", include_bytes!("../assets/nav_mod.png")),
    ("nav_game", include_bytes!("../assets/nav_game.png")),
    ("nav_display", include_bytes!("../assets/nav_display.png")),
    ("disp_0", include_bytes!("../assets/disp_0.png")),
    ("disp_1", include_bytes!("../assets/disp_1.png")),
    ("disp_2", include_bytes!("../assets/disp_2.png")),
    ("disp_3", include_bytes!("../assets/disp_3.png")),
    ("disp_4", include_bytes!("../assets/disp_4.png")),
    ("disp_5", include_bytes!("../assets/disp_5.png")),
    ("disp_6", include_bytes!("../assets/disp_6.png")),
    ("disp_7", include_bytes!("../assets/disp_7.png")),
    ("nav_profile", include_bytes!("../assets/nav_profile.png")),
    ("nav_mod_b", include_bytes!("../assets/nav_mod_b.png")),
    ("nav_set", include_bytes!("../assets/nav_set.png")),
    ("nav_set_b", include_bytes!("../assets/nav_set_b.png")),
    ("nav_set_off", include_bytes!("../assets/nav_set_off.png")),
    ("nav_sys_off", include_bytes!("../assets/nav_sys_off.png")),
    ("nav_upd", include_bytes!("../assets/nav_upd.png")),
    ("nav_upd_b", include_bytes!("../assets/nav_upd_b.png")),
    ("osd_back_off", include_bytes!("../assets/osd_back_off.png")),
    ("osd_back_on", include_bytes!("../assets/osd_back_on.png")),
    ("osd_bottom", include_bytes!("../assets/osd_bottom.png")),
    ("osd_gaming", include_bytes!("../assets/osd_gaming.png")),
    ("osd_kb_off", include_bytes!("../assets/osd_kb_off.png")),
    ("osd_kb_on", include_bytes!("../assets/osd_kb_on.png")),
    ("osd_office", include_bytes!("../assets/osd_office.png")),
    ("osd_performance", include_bytes!("../assets/osd_performance.png")),
    ("temp", include_bytes!("../assets/temp.png")),
];

/// Decode PNG → (RGBA, lebar, tinggi).
pub fn rgba(name: &str) -> Option<(Vec<u8>, u32, u32)> {
    let bytes = PNG.iter().find(|(n, _)| *n == name)?.1;
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some((img.into_raw(), w, h))
}

/// Ikon .ico untuk tray / jendela.
pub const FAVICON: &[u8] = include_bytes!("../assets/favicon.ico");

pub fn icon_rgba() -> &'static (Vec<u8>, u32, u32) {
    static I: OnceLock<(Vec<u8>, u32, u32)> = OnceLock::new();
    I.get_or_init(|| {
        image::load_from_memory_with_format(FAVICON, image::ImageFormat::Ico)
            .map(|i| {
                let i = i.to_rgba8();
                let (w, h) = i.dimensions();
                (i.into_raw(), w, h)
            })
            .unwrap_or((vec![0; 4 * 16 * 16], 16, 16))
    })
}
