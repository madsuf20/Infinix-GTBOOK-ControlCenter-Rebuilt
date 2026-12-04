//! UI bergaya Armory Crate (esensial): panel bersudut potong, gradien & glow
//! merah, sidebar navigasi; tiga halaman seperti ControlCenter asli —
//! System Mode, Light Mode, System Setting.
//!
//! Pratinjau keyboard & light bar memakai komposisi yang sama dengan aslinya
//! (`Page2`): bitmap warna di bawah gambar laptop `1.png`–`5.png` /
//! `back_light.png` yang celahnya transparan. Warna keyboard diambil dari frame
//! yang benar-benar terkirim ke hardware (`worker::Shared::shown`).

use crate::actions;
use crate::backlight::{BackConfig, BackMode};
use crate::engine::{Mode, StrobePattern};
use crate::hub::{Cmd, HwState, Hub};
use crate::lang::{self, K, t, x};
use crate::profiles::{self, Profile};
use crate::protocol::{Rgb, Zone};
use crate::worker::{Settings, Tone, hex};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Id, Layout, Margin, Painter, Pos2, Rect, RichText,
    Sense, Shape, Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2,
};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

// ------------------------------------------------------------------ palet

const BG: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
const SIDEBAR: Color32 = Color32::from_rgb(0x15, 0x15, 0x16);
const PANEL_TOP: Color32 = Color32::from_rgb(0x10, 0x10, 0x12);
const PANEL_BOT: Color32 = Color32::from_rgb(0x07, 0x07, 0x08);
const TILE_TOP: Color32 = Color32::from_rgb(0x1a, 0x1a, 0x1d);
const TILE_BOT: Color32 = Color32::from_rgb(0x0f, 0x0f, 0x11);
const ACT_TOP: Color32 = Color32::from_rgb(0x1f, 0x4a, 0x1c);
const ACT_BOT: Color32 = Color32::from_rgb(0x08, 0x1a, 0x0c);
const CARD: Color32 = Color32::from_rgb(0x0c, 0x0c, 0x0e);
const CARD_HI: Color32 = Color32::from_rgb(0x17, 0x17, 0x1a);
const CARD_HOVER: Color32 = Color32::from_rgb(0x22, 0x22, 0x26);
const EDGE: Color32 = Color32::from_rgb(0x1e, 0x1e, 0x22);
const FG: Color32 = Color32::from_rgb(0xf0, 0xf1, 0xf3);
const FG_DIM: Color32 = Color32::from_rgb(0x9c, 0x9e, 0xa8);
const FG_MUTED: Color32 = Color32::from_rgb(0x62, 0x64, 0x6c);
/// Aksen merah khas Armory Crate.
const ACCENT: Color32 = Color32::from_rgb(0x6c, 0xde, 0x46);
const ACCENT_HI: Color32 = Color32::from_rgb(0xc6, 0xf4, 0x32);
const ACCENT_DEEP: Color32 = Color32::from_rgb(0x14, 0xa8, 0x64);
const ACCENT_DARK: Color32 = Color32::from_rgb(0x15, 0x3d, 0x1f);
/// Teks di atas isian aksen hijau terang.
const ON_ACCENT: Color32 = Color32::from_rgb(0x04, 0x12, 0x08);
/// Warna error (tetap merah, lepas dari tema).
const ERR: Color32 = Color32::from_rgb(0xff, 0x4d, 0x62);
const OK: Color32 = Color32::from_rgb(0x36, 0xd3, 0x99);
const WARN: Color32 = Color32::from_rgb(0xf5, 0xa5, 0x24);

const PRESETS: [Rgb; 8] = [
    [255, 0, 0],
    [255, 127, 0],
    [255, 255, 0],
    [0, 255, 0],
    [0, 255, 255],
    [0, 127, 255],
    [255, 0, 255],
    [255, 255, 255],
];
const STROBE_MS_MIN: f64 = 20.0;
/// Lebar sidebar penuh / diciutkan.
const SIDEBAR_W: f32 = 250.0;
const SIDEBAR_MIN: f32 = 58.0;
/// Tinggi title bar buatan sendiri.
const TITLE_H: f32 = 34.0;
/// Durasi animasi startup (detik).
const SPLASH_LEN: f64 = 2.4;
const STROBE_MS_MAX: f64 = 2000.0;

// Geometri pratinjau dari Page2 asli (piksel gambar 388×388).
const KB_IMG: f32 = 388.0;
const KB_X: usize = 65;
const KB_Y: usize = 170;
const KB_W: usize = 328 - 65;
const KB_H: usize = 269 - 170;
const KB_ZONE_IMG: [&str; 5] = ["kb_zone0", "kb_zone1", "kb_zone2", "kb_zone3", "kb_zone4"];
/// Versi tajam (upscale Lanczos 3× + unsharp) untuk tampilan.
const KB_HD_IMG: [&str; 5] = ["kb_hd0", "kb_hd1", "kb_hd2", "kb_hd3", "kb_hd4"];
/// Strip warna light bar: bitmap 600×40, area (15,11)-(584,15).
const BAR_U: (f32, f32) = (15.0 / 600.0, 584.0 / 600.0);
const BAR_V: (f32, f32) = (11.0 / 40.0, 15.0 / 40.0);
/// Baris musik/game: bitmap 501×33, area (12,9)-(487,14).
const ROW_U: (f32, f32) = (12.0 / 501.0, 487.0 / 501.0);
const ROW_V: (f32, f32) = (9.0 / 33.0, 14.0 / 33.0);
const BAR_ASPECT: f32 = 2032.0 / 135.0;

fn c32(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn to_rgb(c: Color32) -> Rgb {
    [c.r(), c.g(), c.b()]
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

fn scale(c: Rgb, l: f32) -> Color32 {
    let k = (l / 100.0).clamp(0.0, 1.0);
    Color32::from_rgb((c[0] as f32 * k) as u8, (c[1] as f32 * k) as u8, (c[2] as f32 * k) as u8)
}

fn text_on(c: Color32) -> Color32 {
    let lum = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    if lum > 150.0 { BG } else { FG }
}

fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

fn parse_hex(s: &str) -> Option<Rgb> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Gelombang segitiga 0→1→0 dengan periode 2.
fn tri(x: f64) -> f32 {
    (1.0 - ((x.rem_euclid(2.0)) - 1.0).abs()) as f32
}

const UV: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));

// ------------------------------------------------------------------ bentuk

/// Persegi dengan sudut kiri-atas & kanan-bawah terpotong (ciri Armory Crate).
fn chamfer(r: Rect, c: f32) -> Vec<Pos2> {
    let c = c.min(r.height() / 2.0).min(r.width() / 2.0);
    vec![
        pos2(r.min.x + c, r.min.y),
        pos2(r.max.x, r.min.y),
        pos2(r.max.x, r.max.y - c),
        pos2(r.max.x - c, r.max.y),
        pos2(r.min.x, r.max.y),
        pos2(r.min.x, r.min.y + c),
    ]
}

/// Poligon cembung dengan warna per titik (gradien linear).
/// Komposit "src over dst" (premultiplied) → warna opak.
fn over(dst: Color32, src: Color32) -> Color32 {
    let k = 1.0 - src.a() as f32 / 255.0;
    let c = |s: u8, d: u8| (s as f32 + d as f32 * k).round().min(255.0) as u8;
    Color32::from_rgb(c(src.r(), dst.r()), c(src.g(), dst.g()), c(src.b(), dst.b()))
}

fn grad_poly(pts: &[Pos2], f: impl Fn(Pos2) -> Color32) -> Shape {
    // Kipas dari titik tengah (bukan dari titik 0): menghindari segitiga
    // degenerate/sangat tipis yang di beberapa driver meninggalkan piksel
    // tak tergambar (tembus) di atas latar hitam.
    let mut m = egui::Mesh::default();
    let n = pts.len() as u32;
    let c = pts.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2()) / n as f32;
    m.colored_vertex(c.to_pos2(), f(c.to_pos2()));
    for &p in pts {
        m.colored_vertex(p, f(p));
    }
    for i in 0..n {
        m.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    Shape::mesh(m)
}

fn vgrad(r: Rect, top: Color32, bot: Color32) -> impl Fn(Pos2) -> Color32 {
    move |p| mix(top, bot, (p.y - r.min.y) / r.height().max(1.0))
}

fn hgrad(r: Rect, left: Color32, right: Color32) -> impl Fn(Pos2) -> Color32 {
    move |p| mix(left, right, (p.x - r.min.x) / r.width().max(1.0))
}

/// Latar panel: gradien gelap, kilau merah tipis dari kiri-atas, tepi + aksen.
fn panel_shapes(r: Rect, cut: f32) -> Vec<Shape> {
    let pts = chamfer(r, cut);
    let sheen = move |p: Pos2| {
        let d = ((p.x - r.min.x) / r.width() * 1.4 + (p.y - r.min.y) / r.height()).min(1.0);
        ACCENT.gamma_multiply(0.07 * (1.0 - d))
    };
    vec![
        grad_poly(&pts, move |p| over(vgrad(r, PANEL_TOP, PANEL_BOT)(p), sheen(p))),
        Shape::closed_line(pts.clone(), Stroke::new(1.0, EDGE)),
    ]
}

// ------------------------------------------------------------------ widget

fn card<R>(ui: &mut Ui, title: Option<&str>, add: impl FnOnce(&mut Ui) -> R) -> R {
    let idx = ui.painter().add(Shape::Noop);
    let r = egui::Frame::new().inner_margin(Margin::same(18)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if let Some(tt) = title {
            section_title(ui, tt);
        }
        add(ui)
    });
    ui.painter().set(idx, Shape::Vec(panel_shapes(r.response.rect, 12.0)));
    r.inner
}

/// Judul bagian: jajar genjang merah + huruf kapital + garis gradien memudar.
fn section_title(ui: &mut Ui, title: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(10.0, 15.0), Sense::hover());
        let pts = vec![pos2(r.min.x + 5.0, r.min.y), pos2(r.max.x, r.min.y), pos2(r.max.x - 5.0, r.max.y), pos2(r.min.x, r.max.y)];
        ui.painter().add(grad_poly(&pts, vgrad(r, ACCENT_HI, ACCENT_DEEP)));
        ui.add_space(2.0);
        let lr = ui.label(RichText::new(title.to_uppercase()).font(bold(14.0)).color(FG)).rect;
        let line = Rect::from_min_max(pos2(lr.max.x + 12.0, lr.center().y), pos2(ui.max_rect().max.x, lr.center().y + 1.0));
        if line.width() > 10.0 {
            ui.painter().add(grad_poly(&chamfer(line, 0.0), hgrad(line, EDGE, Color32::TRANSPARENT)));
        }
    });
    ui.add_space(12.0);
}

fn hint(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(12.0).color(FG_MUTED));
}

/// Gambar tombol bersudut potong. `a` = aktif (0..1), `h` = hover (0..1).
fn paint_tile(p: &Painter, rect: Rect, a: f32, h: f32, cut: f32) {
    let pts = chamfer(rect, cut);
    if a > 0.01 {
    }
    let top = mix(mix(TILE_TOP, CARD_HOVER, h), ACT_TOP, a);
    let bot = mix(mix(TILE_BOT, CARD_HI, h * 0.6), ACT_BOT, a);
    p.add(grad_poly(&pts, vgrad(rect, top, bot)));
    // kilau atas
    let shine = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.min.y + rect.height() * 0.45));
    p.add(grad_poly(&chamfer(shine, cut), vgrad(shine, Color32::from_white_alpha((6.0 + 8.0 * h) as u8), Color32::TRANSPARENT)));
    p.add(Shape::closed_line(pts, Stroke::new(1.0, mix(EDGE, Color32::from_gray(80), h))));
    if a > 0.01 {
        let bar = Rect::from_min_max(pos2(rect.min.x + cut * 0.5, rect.max.y - 2.5), pos2(rect.max.x - cut, rect.max.y));
        p.add(grad_poly(&chamfer(bar, 0.0), hgrad(bar, ACCENT_HI.gamma_multiply(a), ACCENT.gamma_multiply(0.0))));
    }
}

/// Tombol pilihan: ikon (opsional) + label; aktif = gradien merah + glow.
fn tile(ui: &mut Ui, icon: Option<&TextureHandle>, label: &str, active: bool, size: Vec2) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let ctx = ui.ctx();
    let h = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.15);
    let a = ctx.animate_bool_with_time(Id::unique(("tile-act", resp.id)), active, 0.22);
    let p = ui.painter();
    paint_tile(p, rect, a, h, 8.0);
    let tint = mix(mix(FG_DIM, FG, h), ACCENT_HI, a);
    let text_c = mix(mix(FG_DIM, FG, h), FG, a);
    if let Some(tex) = icon {
        let s = (size.y * 0.40).min(30.0) * (1.0 + 0.06 * h);
        let ir = Rect::from_center_size(pos2(rect.center().x, rect.min.y + size.y * 0.38), Vec2::splat(s));
        p.image(tex.id(), ir, UV, tint);
        let galley = p.layout(label.to_string(), FontId::proportional(12.5), text_c, size.x - 8.0);
        p.galley(pos2(rect.center().x - galley.size().x / 2.0, rect.max.y - size.y * 0.3 - galley.size().y / 2.0), galley, text_c);
    } else {
        let font = if active { bold(13.0) } else { FontId::proportional(13.0) };
        p.text(rect.center(), Align2::CENTER_CENTER, label, font, text_c);
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

fn tile_row<T: Copy + PartialEq>(ui: &mut Ui, items: &[(T, &str)], current: T, height: f32) -> Option<T> {
    let gap = 6.0;
    let n = items.len().max(1) as f32;
    let w = (ui.available_width() - gap * (n - 1.0)) / n;
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for &(key, label) in items {
            if tile(ui, None, label, key == current, vec2(w, height)).clicked() {
                clicked = Some(key);
            }
        }
    });
    clicked
}

/// Tombol utama: gradien merah bersudut potong.
fn accent_button(ui: &mut Ui, text: &str, size: Vec2) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let h = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.15);
    let p = ui.painter();
    let pts = chamfer(rect, 7.0);
    p.add(grad_poly(&pts, hgrad(rect, mix(ACCENT, ACCENT_HI, h), mix(ACCENT_DEEP, ACCENT, h))));
    p.text(rect.center(), Align2::CENTER_CENTER, text, bold(13.0), ON_ACCENT);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Tombol sekunder bersudut potong.
fn ghost_button(ui: &mut Ui, text: &str) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(13.0), FG);
    let size = vec2(galley.size().x + 28.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let h = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.15);
    paint_tile(ui.painter(), rect, 0.0, h, 6.0);
    if h > 0.01 {
        ui.painter().add(Shape::closed_line(chamfer(rect, 6.0), Stroke::new(1.0, Color32::from_gray(80).gamma_multiply(h))));
    }
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(13.0), FG);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

fn swatch(ui: &mut Ui, color: Color32, size: f32, selected: bool, badge: Option<&str>) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size + 6.0), Sense::click());
    let h = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let s = ui.ctx().animate_bool_with_time(Id::unique(("sw-sel", resp.id)), selected, 0.18);
    let p = ui.painter();
    let r = Rect::from_center_size(rect.center(), Vec2::splat(size + h * 2.0));
    if s > 0.01 {
        p.add(Shape::closed_line(chamfer(r.expand(3.0), 5.0), Stroke::new(1.5, FG.gamma_multiply(s))));
    }
    let pts = chamfer(r, 4.0);
    p.add(grad_poly(&pts, vgrad(r, mix(color, Color32::WHITE, 0.18), color)));
    p.add(Shape::closed_line(pts, Stroke::new(1.0, Color32::from_white_alpha(40))));
    if let Some(b) = badge {
        p.text(r.center(), Align2::CENTER_CENTER, b, bold(11.0), text_on(color));
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Saklar; mengembalikan true bila berubah.
fn switch(ui: &mut Ui, on: &mut bool, enabled: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(46.0, 22.0), if enabled { Sense::click() } else { Sense::hover() });
    let mut changed = false;
    if resp.clicked() {
        *on = !*on;
        changed = true;
    }
    let tt = ease_out(ui.ctx().animate_bool_with_time(resp.id, *on, 0.2));
    let p = ui.painter();
    if enabled && tt > 0.01 {
    }
    let off_l = CARD_HI;
    let on_l = if enabled { ACCENT_DEEP } else { CARD_HI };
    let on_r = if enabled { ACCENT_HI } else { CARD_HI };
    p.rect(rect, 11, mix(off_l, on_l, tt), Stroke::NONE, StrokeKind::Inside);
    let fill = Rect::from_min_max(rect.min, pos2(egui::lerp(rect.min.x..=rect.max.x, tt), rect.max.y));
    if tt > 0.01 {
        p.rect_filled(fill, 11, mix(on_l, on_r, 0.5).gamma_multiply(tt));
    }
    p.rect_stroke(rect, 11, Stroke::new(1.0, EDGE), StrokeKind::Inside);
    let xx = egui::lerp((rect.left() + 11.0)..=(rect.right() - 11.0), tt);
    p.circle_filled(pos2(xx, rect.center().y + 1.0), 8.0, Color32::from_black_alpha(80));
    p.circle_filled(pos2(xx, rect.center().y), 7.5, if enabled { FG } else { FG_MUTED });
    if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand);
    }
    changed
}

/// Baris pengaturan: label kiri, saklar kanan.
fn switch_row(ui: &mut Ui, label: &str, on: &mut bool, enabled: bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.set_min_height(36.0);
        ui.label(RichText::new(label).size(14.5).color(if enabled { FG } else { FG_MUTED }));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            changed = switch(ui, on, enabled);
            ui.add_space(8.0);
            ui.label(RichText::new(if *on { t(K::On) } else { t(K::Off) }).size(12.5).color(FG_DIM));
        });
    });
    changed
}

fn row_sep(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().add(grad_poly(&chamfer(r, 0.0), hgrad(r, EDGE, Color32::TRANSPARENT)));
}

fn labeled_slider(ui: &mut Ui, label: &str, slider: egui::Slider<'_>) -> bool {
    ui.label(RichText::new(label).size(14.0).color(FG));
    ui.add_space(2.0);
    let mut changed = false;
    ui.scope(|ui| {
        ui.spacing_mut().slider_width = (ui.available_width() - 86.0).max(80.0);
        changed = ui.add(slider).changed();
    });
    changed
}

fn mini_bar(p: &Painter, r: Rect, frac: f32) {
    p.rect_filled(r, 2, CARD_HI);
    let f = Rect::from_min_size(r.min, vec2(r.width() * frac.clamp(0.0, 1.0), r.height()));
    if f.width() > 0.5 {
        p.add(grad_poly(&chamfer(f, 0.0), hgrad(f, ACCENT_DEEP, ACCENT_HI)));
    }
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    System,
    Light,
    Profile,
    Library,
    Display,
    Setting,
}

/// Keadaan sebelum aturan Custom Profile aktif, dipulihkan saat konteks kembali normal.
struct AutoSnapshot {
    perf: Option<u32>,
    light: Profile,
    kb_on: bool,
    back_on: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LightTab {
    Keyboard,
    Back,
}

#[derive(Clone, Copy, PartialEq)]
enum PickTarget {
    Main,
    AddPalette,
    EditPalette(usize),
    /// Light bar; `true` = warna 2 (mode Game).
    Back(bool),
}

struct Picker {
    target: PickTarget,
    color: Color32,
    hex: String,
    /// Warna saat picker dibuka (untuk "sebelum" & batal).
    initial: Rgb,
    /// HSV disimpan terpisah agar hue tidak hilang saat S/V = 0.
    hsv: [f32; 3],
    /// 0 = RGB, 1 = HSV.
    tab: u8,
    /// Terapkan langsung ke hardware selama memilih.
    live: bool,
    /// Live preview sudah mengubah warna (perlu dikembalikan saat batal).
    dirty: bool,
}

impl Picker {
    fn set_rgb(&mut self, c: Rgb) {
        let (h, s, v) = rgb_to_hsv(c);
        // pertahankan hue/saturasi saat warna abu/hitam
        let h = if s == 0.0 || v == 0.0 { self.hsv[0] } else { h };
        let s = if v == 0.0 { self.hsv[1] } else { s };
        self.hsv = [h, s, v];
        self.color = c32(c);
        self.hex = hex(c).to_uppercase();
    }

    fn set_hsv(&mut self, hsv: [f32; 3]) {
        self.hsv = [hsv[0].rem_euclid(1.0), hsv[1].clamp(0.0, 1.0), hsv[2].clamp(0.0, 1.0)];
        let c = hsv_to_rgb(self.hsv[0], self.hsv[1], self.hsv[2]);
        self.color = c32(c);
        self.hex = hex(c).to_uppercase();
    }
}

/// HSV (semua 0..1) di ruang gamma, seperti picker pada umumnya.
fn rgb_to_hsv(c: Rgb) -> (f32, f32, f32) {
    let [r, g, b] = c.map(|v| v as f32 / 255.0);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let h = if d == 0.0 {
        0.0
    } else if mx == r {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if mx == g {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    (h, if mx == 0.0 { 0.0 } else { d / mx }, mx)
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> Rgb {
    let h6 = h.rem_euclid(1.0) * 6.0;
    let c = v * s;
    let x = c * (1.0 - ((h6 % 2.0) - 1.0).abs());
    let (r, g, b) = match h6 as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [r, g, b].map(|t| ((t + m) * 255.0).round().clamp(0.0, 255.0) as u8)
}

/// Mesh grid berwarna per titik: `f(u, v)` dengan u, v ∈ 0..1.
fn color_grid(r: Rect, nx: u32, ny: u32, f: impl Fn(f32, f32) -> Color32) -> Shape {
    let mut m = egui::Mesh::default();
    for j in 0..=ny {
        for i in 0..=nx {
            let (u, v) = (i as f32 / nx as f32, j as f32 / ny as f32);
            m.colored_vertex(pos2(r.min.x + r.width() * u, r.min.y + r.height() * v), f(u, v));
        }
    }
    let w = nx + 1;
    for j in 0..ny {
        for i in 0..nx {
            let a = j * w + i;
            m.add_triangle(a, a + 1, a + w);
            m.add_triangle(a + 1, a + w + 1, a + w);
        }
    }
    Shape::mesh(m)
}

/// Pegangan bulat: cincin putih + bayangan, isi warna terpilih.
fn picker_handle(p: &Painter, c: Pos2, fill: Color32, r: f32) {
    p.circle_filled(c + vec2(0.0, 1.0), r + 2.0, Color32::from_black_alpha(110));
    p.circle_filled(c, r + 1.5, Color32::WHITE);
    p.circle_filled(c, r - 0.5, fill);
}

/// Slider kanal dengan track bergradien. `value` 0..1; true bila berubah.
fn channel_slider(ui: &mut Ui, label: &str, value: &mut f32, max: f32, unit: &str, grad: impl Fn(f32) -> Color32) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.add_sized(vec2(14.0, 20.0), egui::Label::new(RichText::new(label).font(bold(12.0)).color(FG_DIM)));
        let (rect, resp) = ui.allocate_exact_size(vec2(150.0, 20.0), Sense::click_and_drag());
        let track = Rect::from_center_size(rect.center(), vec2(rect.width(), 8.0));
        let p = ui.painter();
        p.add(color_grid(track, 24, 1, |u, _| grad(u)));
        p.rect_stroke(track, 0, Stroke::new(1.0, Color32::from_white_alpha(30)), StrokeKind::Outside);
        if let Some(pos) = resp.interact_pointer_pos() {
            if resp.dragged() || resp.clicked() {
                *value = ((pos.x - track.min.x) / track.width()).clamp(0.0, 1.0);
                changed = true;
            }
        }
        picker_handle(p, pos2(track.min.x + track.width() * *value, track.center().y), grad(*value), 6.0);
        let mut n = (*value * max).round();
        let dv = ui.add_sized(vec2(58.0, 22.0), egui::DragValue::new(&mut n).range(0.0..=max).speed(1.0).suffix(unit));
        if dv.changed() {
            *value = (n / max).clamp(0.0, 1.0);
            changed = true;
        }
    });
    changed
}

/// Preset warna cerah yang cocok untuk LED.
const PICKER_PRESETS: [Rgb; 14] = [
    [255, 0, 0],
    [255, 64, 0],
    [255, 140, 0],
    [255, 210, 0],
    [180, 255, 0],
    [0, 255, 40],
    [0, 255, 160],
    [0, 230, 255],
    [0, 120, 255],
    [30, 0, 255],
    [140, 0, 255],
    [255, 0, 220],
    [255, 0, 100],
    [255, 255, 255],
];

/// Lapisan warna di bawah gambar keyboard (seperti `colorZoneBitmap[0]`).
struct KbLayer {
    /// Zona (0..3) tiap piksel area keyboard, dari masker `2.png`–`5.png`.
    zone_map: Vec<u8>,
    tex: Option<TextureHandle>,
    colors: Option<[Rgb; 4]>,
}

impl KbLayer {
    fn new() -> KbLayer {
        KbLayer { zone_map: build_zone_map(), tex: None, colors: None }
    }

    fn texture(&mut self, ctx: &egui::Context, colors: [Rgb; 4]) -> TextureHandle {
        if self.tex.is_none() || self.colors != Some(colors) {
            let mut px = Vec::with_capacity(KB_W * KB_H * 4);
            for &z in &self.zone_map {
                let c = colors[z.min(3) as usize];
                px.extend_from_slice(&[c[0], c[1], c[2], 255]);
            }
            let img = egui::ColorImage::from_rgba_unmultiplied([KB_W, KB_H], &px);
            match &mut self.tex {
                Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                None => self.tex = Some(ctx.load_texture("kb-layer", img, egui::TextureOptions::LINEAR)),
            }
            self.colors = Some(colors);
        }
        self.tex.clone().unwrap()
    }

    fn zone_at(&self, px: f32, py: f32) -> Option<usize> {
        let (x, y) = (px as isize - KB_X as isize, py as isize - KB_Y as isize);
        if x < 0 || y < 0 || x >= KB_W as isize || y >= KB_H as isize {
            return None;
        }
        Some(self.zone_map[y as usize * KB_W + x as usize] as usize)
    }
}

/// Piksel yang transparan di gambar zona k = milik zona k; sisanya (badan
/// tombol, tidak terlihat) mewarisi zona terdekat di baris yang sama.
fn build_zone_map() -> Vec<u8> {
    let imgs: Vec<_> = KB_ZONE_IMG[1..].iter().filter_map(|n| crate::assets::rgba(n)).collect();
    let mut m = vec![255u8; KB_W * KB_H];
    if imgs.len() == 4 {
        for y in 0..KB_H {
            for x in 0..KB_W {
                for (z, (d, w, _)) in imgs.iter().enumerate() {
                    if d[(((KB_Y + y) * *w as usize + KB_X + x) * 4) + 3] < 255 {
                        m[y * KB_W + x] = z as u8;
                        break;
                    }
                }
            }
        }
    }
    for y in 0..KB_H {
        let row = &mut m[y * KB_W..(y + 1) * KB_W];
        let mut last = 255;
        for v in row.iter_mut() {
            if *v == 255 { *v = last } else { last = *v }
        }
        last = 255;
        for v in row.iter_mut().rev() {
            if *v == 255 { *v = last } else { last = *v }
        }
        for (x, v) in row.iter_mut().enumerate() {
            if *v == 255 {
                *v = (x * 4 / KB_W) as u8;
            }
        }
    }
    m
}

/// Status animasi pratinjau light bar (meniru `StartRythmAnimation` dkk).
struct BackAnim {
    /// Tinggi kolom VU (dihaluskan) & puncak tertahan.
    vu: [f32; crate::audio::BANDS],
    vu_peak: [f32; crate::audio::BANDS],
    rhythm: f32,
    jump: u32,
    jump_next: f64,
    rng: u64,
}

impl BackAnim {
    fn rand(&mut self) -> u32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 32) as u32
    }
}

pub struct App {
    hub: Arc<Hub>,
    has_tray: bool,
    page: Page,
    page_t0: f64,
    light_tab: LightTab,
    tex: HashMap<&'static str, TextureHandle>,
    font_lang: usize,
    s: HwState,
    time: f64,
    dt: f32,
    // keyboard
    mode: Mode,
    zone: Zone,
    color: Rgb,
    /// Warna zona 1–4 (Always/Breath).
    zone_colors: [Rgb; 4],
    brightness: u8,
    cycle_speed: f64,
    palette: Vec<Rgb>,
    colors_per_cycle: usize,
    strobe_pattern: StrobePattern,
    zone_wave_smooth: bool,
    strobe_ms: f64,
    fps: u32,
    picker: Option<Picker>,
    profile_name: String,
    profile_pick: String,
    profile_names: Vec<String>,
    save_kb_at: Option<f64>,
    kb_layer: KbLayer,
    // light bar
    back_color2: bool,
    save_back_at: Option<f64>,
    anim: BackAnim,
    /// Engine pratinjau Clock/Rainbow light bar.
    back_fx: crate::engine::LightEngine,
    // pengaturan
    gpu_confirm: Option<u32>,
    cc_task: Option<bool>,
    status: (String, Color32),
    status_at: f64,
    synced_ec: bool,
    /// Waktu mulai animasi startup (saat jendela pertama kali terlihat).
    splash_t0: Option<f64>,
    /// Sidebar diciutkan (ikon saja).
    sidebar_min: bool,
    /// Custom Profile: konteks yang sedang diterapkan + keadaan semula.
    auto_ctx: crate::automation::Context,
    auto_saved: Option<AutoSnapshot>,
    /// Game Library (dipindai saat halaman pertama dibuka) & cache sampul.
    games: Option<Vec<crate::automation::Game>>,
    covers: HashMap<String, Option<TextureHandle>>,
    /// Monitor baterai: info IOCTL (dibaca tiap 5 dtk) & riwayat % per menit.
    batt: Option<crate::battery::Info>,
    batt_at: f64,
    // shortcut: riwayat hanya di memori sejak aplikasi start; simpan ke disk bila perlu riwayat antar-restart.
    batt_hist: std::collections::VecDeque<(f64, u8, bool)>,
    /// Wallpaper: thumbnail (thread latar) → tekstur, path aktif & gaya.
    wp_thumbs: Vec<crate::wallpaper::Thumbs>,
    wp_tex: HashMap<std::path::PathBuf, TextureHandle>,
    wp_current: Option<std::path::PathBuf>,
    wp_gallery: Vec<std::path::PathBuf>,
    wp_style: usize,
    prof_sel: usize,
    prof_draft: Option<crate::automation::GameRule>,
    lib_cat: usize,
    lib_sort: usize,
    lib_search: String,
    lib_hot: Option<String>,
    /// Mode warna layar sementara dari profil skenario aktif.
    disp_override: Option<usize>,
    /// Kurva terakhir yang diterapkan (None = belum pernah).
    disp_applied: Option<Option<usize>>,
    disp_check_at: f64,
}

pub fn initial_settings() -> (Settings, Profile) {
    let p = profiles::load_last().unwrap_or_default();
    let s = Settings {
        zone: Zone::Keyboard,
        mode: Mode::Always,
        color: p.color,
        zone_colors: p.zone_colors.unwrap_or([p.color; 4]),
        brightness: p.brightness.clamp(0.0, 100.0).round() as u8,
        // Animasi keyboard selalu 60 fps (kontrol FPS dihapus).
        fps: 60,
        lighting: p.lighting.unwrap_or(true),
        rev: 0,
    };
    (s, p)
}

/// Simpan status saklar lampu keyboard (dipanggil juga dari hotkey).
pub fn save_keyboard_state(hub: &Hub) {
    let on = hub.kb.settings.lock().unwrap().lighting;
    let mut p = profiles::load_last().unwrap_or_default();
    p.lighting = Some(on);
    profiles::save_last(&p);
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, hub: Arc<Hub>, has_tray: bool, last: Profile) -> App {
        setup_style(&cc.egui_ctx);
        setup_fonts(&cc.egui_ctx, lang::current());
        let s = hub.kb.settings.lock().unwrap().clone();
        let hw = hub.state.lock().unwrap().clone();
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1) | 1;
        let mut app = App {
            hub,
            has_tray,
            // Instance uji: INFINIX_CC_MULTI=light|setting membuka halaman itu langsung.
            page: match std::env::var("INFINIX_CC_MULTI").as_deref() {
                Ok("light") | Ok("picker") => Page::Light,
                Ok("setting") => Page::Setting,
                Ok("profile") => Page::Profile,
                Ok("back") => Page::Light,
                Ok("library") => Page::Library,
                Ok("display") => Page::Display,
                _ => Page::System,
            },
            page_t0: 0.0,
            light_tab: if std::env::var("INFINIX_CC_MULTI").as_deref() == Ok("back") { LightTab::Back } else { LightTab::Keyboard },
            tex: HashMap::new(),
            font_lang: lang::current(),
            s: hw,
            time: 0.0,
            dt: 0.016,
            mode: Mode::Always,
            zone: Zone::Keyboard,
            color: s.color,
            zone_colors: s.zone_colors,
            brightness: s.brightness,
            cycle_speed: 1.0,
            palette: Vec::new(),
            colors_per_cycle: 1,
            strobe_pattern: StrobePattern::Phase,
            zone_wave_smooth: true,
            strobe_ms: crate::engine::STROBE_PERIOD * 1000.0,
            fps: s.fps,
            picker: None,
            profile_name: String::new(),
            profile_pick: String::new(),
            profile_names: profiles::names(),
            save_kb_at: None,
            kb_layer: KbLayer::new(),
            back_color2: false,
            save_back_at: None,
            back_fx: crate::engine::LightEngine::new(),
            anim: BackAnim { vu: [0.0; crate::audio::BANDS], vu_peak: [0.0; crate::audio::BANDS], rhythm: 0.0, jump: 0, jump_next: 0.0, rng: seed },
            gpu_confirm: None,
            cc_task: None,
            status: (String::new(), FG_DIM),
            status_at: 0.0,
            synced_ec: false,
            splash_t0: None,
            sidebar_min: false,
            auto_ctx: crate::automation::Context::Normal,
            auto_saved: None,
            games: None,
            covers: HashMap::new(),
            batt: None,
            batt_at: f64::NEG_INFINITY,
            batt_hist: Default::default(),
            wp_thumbs: Vec::new(),
            wp_tex: HashMap::new(),
            wp_current: None,
            wp_gallery: Vec::new(),
            wp_style: 0,
            prof_sel: 0,
            prof_draft: None,
            lib_cat: 0,
            lib_sort: 0,
            lib_search: String::new(),
            lib_hot: None,
            disp_override: None,
            disp_applied: None,
            disp_check_at: 0.0,
        };
        app.restore(&last);
        app.save_kb_at = None;
        app
    }

    fn tex(&mut self, ctx: &egui::Context, name: &'static str) -> Option<TextureHandle> {
        if let Some(t) = self.tex.get(name) {
            return Some(t.clone());
        }
        let (mut px, w, h) = crate::assets::rgba(name)?;
        // Ikon navigasi bawaan berwarna abu-abu: jadikan putih (alpha dipertahankan).
        if name.starts_with("nav_") {
            // alpha dipertebal: garis tipis jadi pudar/abu-abu saat diperkecil.
            px.chunks_exact_mut(4).for_each(|c| {
                c[..3].fill(255);
                c[3] = (c[3] as u16 * 3).min(255) as u8;
            });
        }
        let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px);
        // Foto besar yang diperkecil butuh mipmap agar tidak berbintik.
        let opts = if name == "laptop_hero" || name.starts_with("nav_") {
            egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR }
        } else {
            egui::TextureOptions::LINEAR
        };
        let t = ctx.load_texture(name, img, opts);
        self.tex.insert(name, t.clone());
        Some(t)
    }

    fn lighting(&self) -> bool {
        actions::kb_light_on(&self.hub)
    }

    fn hw_ready(&self) -> bool {
        self.s.admin && self.s.ec_ok && !self.s.cc_running
    }

    fn go(&mut self, page: Page) {
        if self.page != page {
            self.page = page;
            self.page_t0 = self.time;
            if page == Page::Setting {
                self.cc_task = None;
            }
        }
    }

    // ---------------------------------------------------- keyboard → worker

    fn push(&mut self) {
        {
            let mut s = self.hub.kb.settings.lock().unwrap();
            s.zone = self.zone;
            s.mode = self.mode;
            s.color = self.color;
            s.zone_colors = self.zone_colors;
            s.brightness = self.brightness;
            s.fps = self.fps;
            s.rev += 1;
        }
        // Simpan ke disk setelah 0,8 dtk tanpa perubahan (slider tetap mulus).
        self.save_kb_at = Some(self.time);
    }

    fn set_mode(&mut self, mode: Mode) {
        if mode.whole_keyboard() {
            self.zone = Zone::Keyboard;
        }
        self.mode = mode;
        if mode.per_zone() {
            let i = Zone::SPLIT.iter().position(|&z| z == self.zone).unwrap_or(0);
            self.color = self.zone_colors[i];
        }
        {
            let mut e = self.hub.kb.engine.lock().unwrap();
            e.mode = mode;
            e.color = if mode.fixed_color() { [255, 0, 0] } else { self.color };
            e.brightness = self.brightness;
            e.set_speed(if mode.has_speed() { self.cycle_speed } else { 1.0 });
            e.strobe_pattern = self.strobe_pattern;
            e.zone_wave_smooth = self.zone_wave_smooth;
            e.set_strobe_period(self.strobe_ms / 1000.0);
            e.reset();
        }
        if mode == Mode::Strobe {
            match self.palette.len() {
                0 => self.palette = vec![self.color, [255, 0, 255]],
                1 => self.palette.push([255, 0, 255]),
                _ => self.palette.truncate(2),
            }
        } else if mode == Mode::WaveMulti && self.palette.is_empty() {
            self.palette = vec![self.color, [255, 0, 255], [0, 255, 255]];
        }
        self.refresh_palette();
    }

    fn set_zone(&mut self, zone: Zone) {
        self.zone = zone;
        // Pemilih warna menampilkan warna zona yang dipilih.
        if let Some(i) = Zone::SPLIT.iter().position(|&z| z == zone) {
            if self.mode.per_zone() {
                self.set_color(self.zone_colors[i]);
            }
        }
        self.push();
    }

    fn set_color(&mut self, color: Rgb) {
        self.color = color;
        match Zone::SPLIT.iter().position(|&z| z == self.zone) {
            Some(i) if self.mode.per_zone() => self.zone_colors[i] = color,
            // Mode lain (palet/animasi) tidak menimpa warna per zona.
            None if self.mode.per_zone() => self.zone_colors = [color; 4],
            _ => {}
        }
        if !self.mode.no_color() {
            self.hub.kb.engine.lock().unwrap().color = color;
        }
        if !self.palette.is_empty() && self.mode.uses_palette() {
            self.palette[0] = color;
        }
        self.refresh_palette();
    }

    fn set_brightness(&mut self, b: u8) {
        self.brightness = b.min(100);
        self.hub.kb.engine.lock().unwrap().brightness = self.brightness;
        self.push();
    }

    fn set_cycle_speed(&mut self, v: f64) {
        self.cycle_speed = v.clamp(0.25, 4.0);
        let mut e = self.hub.kb.engine.lock().unwrap();
        e.set_speed(if self.mode.has_speed() { self.cycle_speed } else { 1.0 });
        e.reset();
        drop(e);
        self.push();
    }

    fn set_strobe(&mut self, pattern: StrobePattern, ms: f64) {
        self.strobe_pattern = pattern;
        self.strobe_ms = ms.clamp(STROBE_MS_MIN, STROBE_MS_MAX).round();
        let mut e = self.hub.kb.engine.lock().unwrap();
        e.strobe_pattern = pattern;
        e.set_strobe_period(self.strobe_ms / 1000.0);
        e.reset();
        drop(e);
        self.push();
    }

    fn refresh_palette(&mut self) {
        if self.mode == Mode::Strobe {
            self.palette.truncate(2);
        }
        {
            let mut e = self.hub.kb.engine.lock().unwrap();
            if self.palette.is_empty() { e.set_palette(&[self.color]) } else { e.set_palette(&self.palette) }
            e.colors_per_cycle = self.colors_per_cycle;
        }
        self.push();
    }

    fn capture(&self) -> Profile {
        Profile {
            zone: self.zone.key().into(),
            mode: self.mode.key().into(),
            color: self.color,
            brightness: self.brightness as f64,
            palette: self.palette.clone(),
            colors_per_cycle: self.colors_per_cycle,
            strobe_pattern: self.strobe_pattern.key().into(),
            zone_wave_smooth: Some(self.zone_wave_smooth),
            strobe_period: self.strobe_ms / 1000.0,
            cycle_speed: self.cycle_speed,
            lighting: Some(self.lighting()),
            fps: Some(self.fps),
            zone_colors: Some(self.zone_colors),
        }
    }

    fn restore(&mut self, p: &Profile) {
        self.zone = Zone::from_key(&p.zone).unwrap_or(Zone::Keyboard);
        self.color = p.color;
        self.zone_colors = p.zone_colors.unwrap_or([p.color; 4]);
        self.brightness = p.brightness.clamp(0.0, 100.0).round() as u8;
        self.cycle_speed = p.cycle_speed.clamp(0.25, 4.0);
        self.palette = p.palette.clone();
        self.colors_per_cycle = p.colors_per_cycle.max(1);
        self.strobe_pattern = StrobePattern::from_key(&p.strobe_pattern);
        self.zone_wave_smooth = p.zone_wave_smooth.unwrap_or(true);
        self.strobe_ms = (p.strobe_period * 1000.0).clamp(STROBE_MS_MIN, STROBE_MS_MAX).round();
        self.set_mode(Mode::from_key(&p.mode).unwrap_or(Mode::Always));
    }

    fn log(&mut self, msg: impl Into<String>, color: Color32) {
        self.status = (msg.into(), color);
        self.status_at = self.time;
    }

    fn poll_status(&mut self) {
        if let Some((msg, tone)) = self.hub.kb.status.lock().unwrap().take() {
            let c = match tone {
                Tone::Ok => OK,
                Tone::Error => ERR,
                Tone::Info => FG_DIM,
            };
            self.status = (msg, c);
            self.status_at = self.time;
        }
    }

    /// Status saklar dari EC saat start (`Page2ViewModel.GetStatus`).
    fn sync_from_ec(&mut self) {
        if self.synced_ec {
            return;
        }
        if let (Some(kb), Some(back)) = (self.s.kb_light_on, self.s.back_light_on) {
            self.synced_ec = true;
            if kb != self.lighting() {
                let mut st = self.hub.kb.settings.lock().unwrap();
                st.lighting = kb;
                st.rev += 1;
            }
            if back != actions::back_light_on(&self.hub) {
                self.hub.back.update(|c| c.on = back);
                actions::save_back(&self.hub);
            }
        }
    }

    // ---------------------------------------------------- tata letak

    fn sidebar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let full = ui.max_rect();
        // 0 = penuh, 1 = ciut
        let c = ease_out(ctx.animate_bool_with_time(Id::unique("sidebar-min"), self.sidebar_min, 0.22));
        let label_a = (1.0 - c * 1.6).clamp(0.0, 1.0);
        ui.painter().rect_filled(full, 0, SIDEBAR);

        // Tombol hamburger (ciutkan / lebarkan sidebar).
        let hb = Rect::from_min_size(full.min + vec2(8.0, 8.0), vec2(42.0, 36.0));
        let resp = ui.interact(hb, Id::unique("sidebar-toggle"), Sense::click());
        let h = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.12);
        {
            let p = ui.painter();
            if h > 0.01 {
                p.rect_filled(hb, 2, Color32::from_white_alpha((14.0 * h) as u8));
            }
            for i in -1..=1 {
                let y = hb.center().y + i as f32 * 6.0;
                p.line_segment([pos2(hb.center().x - 9.0, y), pos2(hb.center().x + 9.0, y)], Stroke::new(1.8, Color32::WHITE));
            }
        }
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            self.sidebar_min = !self.sidebar_min;
        }

        let items = [
            (Page::System, "nav_lig", t(K::SystemMode)),
            (Page::Light, "nav_set", t(K::LightMode)),
            (Page::Profile, "nav_profile", x("Custom Profile", "Profil Kustom")),
            (Page::Library, "nav_game", x("Game Library", "Pustaka Game")),
            (Page::Display, "nav_display", x("Display Settings", "Pengaturan Layar")),
            (Page::Setting, "nav_mod", t(K::SystemSetting)),
        ];
        for (i, (page, icon, key)) in items.into_iter().enumerate() {
            let tex = self.tex(&ctx, icon);
            let rect = Rect::from_min_size(pos2(full.min.x, full.min.y + 52.0 + 44.0 * i as f32), vec2(full.width(), 44.0));
            let resp = ui.interact(rect, Id::unique(("nav", icon)), Sense::click());
            let h = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.15);
            let a = ease_out(ctx.animate_bool_with_time(Id::unique(("nav-a", icon)), self.page == page, 0.25));
            let p = ui.painter();
            if h > 0.01 {
                p.rect_filled(rect, 0, Color32::from_white_alpha((10.0 * h) as u8));
            }
            if a > 0.01 {
                p.add(grad_poly(&chamfer(rect, 0.0), hgrad(rect, ACCENT.gamma_multiply(0.38 * a), Color32::TRANSPARENT)));
                p.rect_filled(Rect::from_min_size(rect.min, vec2(3.0, rect.height())), 0, ACCENT_HI.gamma_multiply(a));
            }
            if let Some(tex) = tex {
                let ir = Rect::from_center_size(pos2(rect.min.x + 29.0, rect.center().y), Vec2::splat(22.0));
                p.image(tex.id(), ir, UV, Color32::WHITE);
            }
            if label_a > 0.0 {
                p.text(pos2(rect.min.x + 56.0, rect.center().y), Align2::LEFT_CENTER, key, FontId::proportional(15.5), Color32::WHITE.gamma_multiply(label_a));
            }
            let resp = if c > 0.5 { resp.on_hover_text(key) } else { resp };
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                self.go(page);
            }
        }

        if label_a > 0.0 {
            let p = ui.painter();
            let y = full.max.y - 46.0;
            p.line_segment([pos2(full.min.x + 12.0, y), pos2(full.max.x - 12.0, y)], Stroke::new(1.0, Color32::from_gray(45).gamma_multiply(label_a)));
            let ver = t(K::VersionInfo).replace("{0}", env!("CARGO_PKG_VERSION"));
            p.text(pos2(full.min.x + 16.0, y + 23.0), Align2::LEFT_CENTER, ver, FontId::proportional(11.5), FG_MUTED.gamma_multiply(label_a));
        }
    }

    fn top_bar(&mut self, ui: &mut Ui) {
        let s = self.s.clone();
        ui.horizontal(|ui| {
            let title = match self.page {
                Page::System => t(K::SystemMode),
                Page::Light => t(K::LightMode),
                Page::Profile => x("Custom Profile", "Profil Kustom"),
                Page::Library => x("Game Library", "Pustaka Game"),
                Page::Display => x("Display Settings", "Pengaturan Layar"),
                Page::Setting => t(K::SystemSetting),
            };
            ui.label(RichText::new(title).font(bold(23.0)).color(FG));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let bat = format!("{} {}%", x("Battery", "Baterai"), s.battery);
                chip(ui, &bat, if s.charging { OK } else { FG_DIM });
                if let Some(m) = s.perf_mode {
                    let k = [K::OfficeMode, K::PerformanceMode, K::GamingMode][m.min(2) as usize];
                    chip(ui, t(k), ACCENT_HI);
                }
            });
        });
    }

    fn banners(&mut self, ui: &mut Ui) {
        // Mode screenshot dokumentasi: tanpa banner peringatan.
        if std::env::var_os("INFINIX_CC_SHOT").is_some() {
            return;
        }
        let s = self.s.clone();
        if s.cc_running {
            banner(ui, WARN, |ui| {
                ui.label(
                    RichText::new(x(
                        "The original ControlCenter is running. Hardware access is paused so the two apps don't overwrite each other's EC/USB/COM commands.",
                        "ControlCenter asli sedang berjalan. Akses hardware dijeda supaya perintah EC/USB/COM kedua aplikasi tidak saling menimpa.",
                    ))
                    .color(FG),
                );
                if ghost_button(ui, x("Close ControlCenter", "Tutup ControlCenter")).clicked() {
                    if let Err(e) = crate::hub::kill_control_center() {
                        self.log(format!("ControlCenter: {e}"), ERR);
                    }
                }
            });
        } else if !s.admin {
            banner(ui, WARN, |ui| {
                ui.label(
                    RichText::new(x(
                        "Not running as administrator: system mode, fans, temperatures and light switches (EC) are unavailable.",
                        "Tidak berjalan sebagai administrator: mode sistem, kipas, suhu, dan saklar lampu (EC) tidak tersedia.",
                    ))
                    .color(FG),
                );
                if ghost_button(ui, x("Restart as administrator", "Jalankan ulang sebagai admin")).clicked() {
                    relaunch_elevated();
                }
            });
        } else if !s.ec_ok {
            if let Some(e) = &s.ec_error {
                banner(ui, ACCENT, |ui| {
                    ui.label(RichText::new(format!("EC (WMI ACPIMethod): {e}")).color(FG));
                });
            }
        }
    }

    // ---------------------------------------------------- System Mode

    fn page_system(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let s = self.s.clone();
        let full = ui.available_rect_before_wrap();
        ui.allocate_rect(full, Sense::hover());
        let gap = 24.0;
        let lw = (full.width() * 0.37).floor();
        let left = Rect::from_min_size(full.min, vec2(lw, full.height()));
        let right = Rect::from_min_max(pos2(left.max.x + gap, full.min.y), full.max);
        let hero = left;
        let mode_h = (full.height() * 0.2).clamp(118.0, 160.0);
        let usage = Rect::from_min_max(right.min, pos2(right.max.x, right.max.y - mode_h - 10.0));
        let modes = Rect::from_min_max(pos2(right.min.x, usage.max.y + 10.0), right.max);
        self.hero(ui, &ctx, hero, &s);
        self.usage_panel(ui, &ctx, usage, &s);
        self.mode_panel(ui, &ctx, modes, &s);
    }

    /// Kiri atas: gambar laptop, nama model, spesifikasi, tombol System Settings.
    fn hero(&mut self, ui: &mut Ui, ctx: &egui::Context, r: Rect, s: &HwState) {
        let text_h = if r.height() < 360.0 { 128.0 } else { 140.0 };
        // Foto produk (latar sudah dihapus), rasio asli dipertahankan.
        let hero = self.tex(ctx, "laptop_hero");
        let aspect = hero.as_ref().map(|t| t.aspect_ratio()).unwrap_or(0.92);
        let ih = (r.height() - text_h - 24.0).min(r.width() * 0.8 / aspect).clamp(120.0, 620.0);
        let size = vec2(ih * aspect, ih);
        let top = (r.center().y - (ih + text_h) / 2.0).max(r.min.y);
        let img = Rect::from_min_size(pos2(r.center().x - size.x / 2.0, top), size);
        let p = ui.painter();
        if let Some(t) = hero {
            p.image(t.id(), img, UV, Color32::WHITE);
        }
        let mut y = img.max.y + 8.0;
        let model = if s.info.model.is_empty() { "INFINIX".to_string() } else { s.info.model.to_uppercase() };
        p.text(pos2(r.center().x, y), Align2::CENTER_TOP, model, bold(26.0), FG);
        y += 38.0;
        for line in [&s.info.cpu_name, &s.info.gpu_name] {
            if !line.is_empty() {
                p.text(pos2(r.center().x, y), Align2::CENTER_TOP, line, FontId::proportional(12.5), FG_DIM);
                y += 18.0;
            }
        }
        y += 10.0;
        let btn = Rect::from_center_size(pos2(r.center().x, y + 20.0), vec2(260.0_f32.min(r.width() - 20.0), 40.0));
        let resp = ui.interact(btn, Id::unique("sys-settings-btn"), Sense::click());
        let h = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.15);
        let p = ui.painter();
        p.add(grad_poly(&chamfer(btn, 0.0), vgrad(btn, mix(Color32::from_rgb(0x2a, 0x2b, 0x31), CARD_HOVER, h), Color32::from_rgb(0x12, 0x13, 0x16))));
        p.rect_stroke(btn, 0, Stroke::new(1.0, mix(Color32::from_gray(70), Color32::from_gray(120), h)), StrokeKind::Inside);
        // braket sudut khas Armoury
        let b = btn.shrink(4.0);
        let c = mix(Color32::from_gray(170), Color32::WHITE, h);
        let k = 7.0;
        p.add(Shape::line(vec![pos2(b.min.x, b.min.y + k), b.min, pos2(b.min.x + k, b.min.y)], Stroke::new(1.0, c)));
        p.add(Shape::line(vec![pos2(b.max.x - k, b.max.y), b.max, pos2(b.max.x, b.max.y - k)], Stroke::new(1.0, c)));
        p.add(Shape::line(vec![pos2(b.max.x - k, b.min.y), pos2(b.max.x, b.min.y), pos2(b.max.x, b.min.y + k)], Stroke::new(1.0, c.gamma_multiply(0.5))));
        p.add(Shape::line(vec![pos2(b.min.x, b.max.y - k), pos2(b.min.x, b.max.y), pos2(b.min.x + k, b.max.y)], Stroke::new(1.0, c.gamma_multiply(0.5))));
        p.text(btn.center(), Align2::CENTER_CENTER, t(K::SystemSetting), bold(14.5), FG);
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            self.go(Page::Setting);
        }
    }

    /// Kanan atas: System Usage 2×2 (GPU, CPU, Fan, Memory).
    fn usage_panel(&mut self, ui: &mut Ui, ctx: &egui::Context, r: Rect, s: &HwState) {
        for sh in soft_panel(r) {
            ui.painter().add(sh);
        }
        section_head(ui.painter(), r.min + vec2(20.0, 26.0), x("System Usage", "Penggunaan Sistem"));

        let u = &s.usage;
        let ready = s.admin && s.ec_ok && !s.cc_running;
        let dash = || "--".to_string();
        let anim = |k: &str, v: f32| ctx.animate_value_with_time(Id::unique(("usage", k.to_string())), v.clamp(0.0, 1.0), 0.6);
        let temp = |v: u32| if ready && v > 0 { format!("{v} °C") } else { dash() };
        let mhz = |v: Option<u32>| v.filter(|&m| m > 0).map(|m| format!("{m} MHz")).unwrap_or_else(dash);
        let cpu_mhz = (s.info.cpu_base_mhz > 0 && u.cpu_perf > 0.0).then(|| (s.info.cpu_base_mhz as f64 * u.cpu_perf / 100.0).round() as u32);
        let fan = |v: f64| if ready { format!("{} RPM", v as u32) } else { dash() };
        let fan_frac = |v: f64, m: f64| if m > 0.0 { (v / m) as f32 } else { 0.0 };
        let gb_pair = |used: f64, total: f64| format!("{used:.1} / {total:.1} GB");
        let gpu_rows = vec![
            URow::Bar(x("Frequency", "Frekuensi"), mhz(u.gpu_mhz), anim("gf", match (u.gpu_mhz, u.gpu_max_mhz) { (Some(a), Some(b)) if b > 0 => a as f32 / b as f32, _ => 0.0 })),
            URow::Bar(x("Usage", "Pemakaian"), format!("{} %", u.gpu), anim("gu", u.gpu as f32 / 100.0)),
            URow::Bar(
                x("Memory", "Memori"),
                u.gpu_mem.map(|(used, total)| gb_pair(used / 1024.0, total / 1024.0)).unwrap_or_else(dash),
                anim("gm", u.gpu_mem.map(|(used, total)| (used / total.max(1.0)) as f32).unwrap_or(0.0)),
            ),
            URow::Text(x("Memory Frequency", "Frekuensi Memori"), mhz(u.gpu_mem_mhz)),
            URow::Text(x("Temperature", "Suhu"), temp(s.gpu_temp)),
            URow::Text(x("Power", "Daya"), u.gpu_power_w.map(|w| format!("{w:.1} W")).unwrap_or_else(dash)),
        ];
        let cpu_rows = vec![
            URow::Bar(x("Frequency", "Frekuensi"), mhz(cpu_mhz), anim("cf", (u.cpu_perf / 220.0) as f32)),
            URow::Bar(x("Usage", "Pemakaian"), format!("{} %", u.cpu), anim("cu", u.cpu as f32 / 100.0)),
            URow::Bar(
                x("Memory", "Memori"),
                if u.mem_total_gb > 0.0 { gb_pair(u.mem_used_gb, u.mem_total_gb) } else { dash() },
                anim("cm", u.mem as f32 / 100.0),
            ),
            URow::Text(x("Memory Frequency", "Frekuensi Memori"), mhz(Some(s.info.ram_mhz))),
            URow::Text(x("Temperature", "Suhu"), temp(s.cpu_temp)),
            URow::Text(x("Base Clock", "Clock Dasar"), mhz(Some(s.info.cpu_base_mhz))),
        ];
        let fan_rows = vec![
            URow::Bar(x("CPU Fan", "Kipas CPU"), fan(s.cpu_fan), anim("fc", fan_frac(s.cpu_fan, s.cpu_fan_max))),
            URow::Bar(x("GPU Fan", "Kipas GPU"), fan(s.gpu_fan), anim("fg", fan_frac(s.gpu_fan, s.gpu_fan_max))),
            URow::Text(x("CPU Fan Max", "Kipas CPU Maks"), if ready && s.cpu_fan_max > 0.0 { format!("{} RPM", s.cpu_fan_max as u32) } else { dash() }),
            URow::Text(x("GPU Fan Max", "Kipas GPU Maks"), if ready && s.gpu_fan_max > 0.0 { format!("{} RPM", s.gpu_fan_max as u32) } else { dash() }),
            URow::Text(t(K::FullFanSpeed), if ready { (if s.fan_full { t(K::On) } else { t(K::Off) }).to_string() } else { dash() }),
        ];
        let mem_rows = vec![
            URow::Bar(x("Storage", "Penyimpanan"), if u.disk_total_gb > 0.0 { format!("{:.1} / {:.1} GB", u.disk_used_gb, u.disk_total_gb) } else { dash() }, anim("ds", u.disk as f32 / 100.0)),
            URow::Bar("RAM", if u.mem_total_gb > 0.0 { format!("{:.1} / {:.1} GB", u.mem_used_gb, u.mem_total_gb) } else { dash() }, anim("rm", u.mem as f32 / 100.0)),
        ];
        let inner = Rect::from_min_max(pos2(r.min.x + 30.0, r.min.y + 48.0), pos2(r.max.x - 30.0, r.max.y - 8.0));
        let colgap = (inner.width() * 0.12).clamp(40.0, 90.0);
        let qw = ((inner.width() - colgap) / 2.0).min(520.0);
        // jarak antar baris kuadran (GPU/CPU ↔ Fan/Memory) agar tidak rapat
        let rowgap = (inner.height() * 0.06).clamp(14.0, 36.0);
        let qh = (inner.height() - rowgap) / 2.0;
        let quads = [("GPU", gpu_rows), ("CPU", cpu_rows), (x("Fan", "Kipas"), fan_rows), (x("Memory", "Memori"), mem_rows)];
        // Satu skala untuk keempat kuadran, dari kuadran terpadat: tidak meluap
        // di jendela kecil, dan font tidak membengkak di layar penuh.
        let need = quads.iter().map(|(_, r)| quad_height(r)).fold(0.0, f32::max);
        let k = (qh / need).min(qw / 300.0).clamp(0.6, 1.3);
        for (i, (title, rows)) in quads.into_iter().enumerate() {
            let q = Rect::from_min_size(pos2(inner.min.x + (qw + colgap) * (i % 2) as f32, inner.min.y + (qh + rowgap) * (i / 2) as f32), vec2(qw, qh));
            // Sisa ruang dibagi rata ke jarak antarbaris (maks. 16 px) agar isi mengisi kuadran.
            let bars = rows.iter().filter(|r| matches!(r, URow::Bar(..))).count() as f32;
            let texts = rows.len() as f32 - bars;
            let left = (qh - quad_height(&rows) * k - 12.0).max(0.0);
            let gap = (left / (bars + texts * 0.5).max(1.0)).min(16.0 * k);
            usage_quad(ui.painter(), q, title, &rows, k, gap);
        }
    }

    /// Kanan bawah: Operating Mode (Office / Performance / Gaming).
    fn mode_panel(&mut self, ui: &mut Ui, ctx: &egui::Context, r: Rect, s: &HwState) {
        let ready = self.hw_ready();
        for sh in soft_panel(r) {
            ui.painter().add(sh);
        }
        section_head(ui.painter(), r.min + vec2(20.0, 26.0), x("Operating Mode", "Mode Operasi"));
        let area = Rect::from_min_max(pos2(r.min.x + 30.0, r.min.y + 46.0), pos2(r.max.x - 30.0, r.max.y - 12.0));
        ui.painter().line_segment([pos2(area.min.x, area.max.y), pos2(area.max.x, area.max.y)], Stroke::new(1.0, Color32::from_gray(60)));
        let modes = [(0u8, K::OfficeMode, "mode_office"), (1, K::PerformanceMode, "mode_performance"), (2, K::GamingMode, "mode_gaming")];
        let cw = area.width() / 3.0;
        for (i, (m, key, img)) in modes.into_iter().enumerate() {
            let cell = Rect::from_min_size(pos2(area.min.x + cw * i as f32, area.min.y), vec2(cw, area.height()));
            let resp = ui.interact(cell, Id::unique(("opmode", m)), if ready { Sense::click() } else { Sense::hover() });
            let hv = ctx.animate_bool_with_time(resp.id, resp.hovered() && ready, 0.15);
            let a = ease_out(ctx.animate_bool_with_time(Id::unique(("opmode-a", m)), s.perf_mode == Some(m as u32), 0.3));
            let tex = self.tex(ctx, img);
            let p = ui.painter();
            if a > 0.01 {
                p.add(grad_poly(&chamfer(cell, 0.0), vgrad(cell, Color32::TRANSPARENT, ACCENT.gamma_multiply(0.22 * a))));
                let bar = Rect::from_min_max(pos2(cell.min.x, cell.max.y - 3.0), pos2(cell.max.x, cell.max.y));
                p.rect_filled(bar, 0, ACCENT.gamma_multiply(a));
            }
            if let Some(t) = tex {
                // ikon mengisi ruang di atas label (label ±34 px dari bawah sel)
                let side = (cell.height() - 42.0).clamp(16.0, 64.0) * (1.0 + 0.06 * hv);
                let ir = Rect::from_center_size(pos2(cell.center().x, cell.min.y + 4.0 + side / 2.0), Vec2::splat(side));
                let g = if !ready { 80 } else { (150.0 + 105.0 * hv.max(a)) as u8 };
                p.image(t.id(), ir, UV, Color32::from_gray(g));
            }
            let font = if a > 0.5 { bold(15.5) } else { FontId::proportional(15.5) };
            p.text(pos2(cell.center().x, cell.max.y - 18.0), Align2::CENTER_CENTER, t(key), font, mix(mix(FG_DIM, FG, hv), FG, a));
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                self.hub.send(Cmd::PerfMode(m));
            }
        }
    }

    // ---------------------------------------------------- Light Mode

    fn page_light(&mut self, ui: &mut Ui) {
        let items = [(LightTab::Keyboard, t(K::KeyboardZone)), (LightTab::Back, t(K::BackZone))];
        ui.scope(|ui| {
            ui.set_max_width(380.0);
            if let Some(tb) = tile_row(ui, &items, self.light_tab, 36.0) {
                if tb != self.light_tab {
                    self.light_tab = tb;
                    self.page_t0 = self.time;
                }
            }
        });
        ui.add_space(14.0);
        let right_w = (ui.available_width() * 0.4).clamp(360.0, 560.0);
        let full = ui.available_rect_before_wrap();
        let l = Rect::from_min_max(full.min, pos2(full.max.x - right_w - 16.0, full.max.y));
        let r = Rect::from_min_max(pos2(full.max.x - right_w, full.min.y), full.max);
        let ctx = ui.ctx().clone();
        let cfg = self.back_cfg();
        ui.scope_builder(egui::UiBuilder::new().max_rect(l), |ui| match self.light_tab {
            LightTab::Keyboard => self.keyboard_preview(ui),
            LightTab::Back => self.back_preview(ui, &cfg),
        });
        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                match self.light_tab {
                    LightTab::Keyboard => self.keyboard_controls(ui),
                    LightTab::Back => self.back_controls(ui, &ctx, &cfg),
                }
                ui.add_space(4.0);
            });
        });
    }

    /// Header kartu pratinjau: judul + saklar + hotkey.
    fn preview_header(ui: &mut Ui, title: &str, on: &mut bool, hotkey: &str) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            section_title_inline(ui, title);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                changed = switch(ui, on, true);
                ui.add_space(6.0);
                ui.label(RichText::new(if *on { t(K::On) } else { t(K::Off) }).color(FG_DIM));
                ui.add_space(10.0);
                key_cap(ui, hotkey);
            });
        });
        changed
    }

    fn keyboard_preview(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let h = ui.available_height();
        let idx = ui.painter().add(Shape::Noop);
        let resp = egui::Frame::new().inner_margin(Margin::same(18)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(h - 36.0);
            let mut on = self.lighting();
            if Self::preview_header(ui, t(K::KeyboardZone), &mut on, "F13") {
                actions::set_kb_light(&self.hub, on);
            }
            ui.add_space(6.0);
            let zone_row = !self.mode.whole_keyboard();
            let avail = ui.available_size();
            let side = (avail.y - if zone_row { 56.0 } else { 6.0 }).min(avail.x).max(200.0);
            let (area, resp) = ui.allocate_exact_size(vec2(avail.x, side), Sense::click());
            let img = Rect::from_center_size(area.center(), Vec2::splat(side));
            // Klik zona langsung pada gambar (seperti KeyboardPath1..4 asli).
            let kb_px = |pos: Pos2| ((pos.x - img.min.x) / side * KB_IMG, (pos.y - img.min.y) / side * KB_IMG);
            let hover_zone = if zone_row {
                resp.hover_pos().and_then(|pos| {
                    let (px, py) = kb_px(pos);
                    self.kb_layer.zone_at(px, py)
                })
            } else {
                None
            };
            if let Some(z) = hover_zone {
                if resp.clicked() {
                    self.set_zone(Zone::SPLIT[z]);
                }
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            self.draw_keyboard(ui, &ctx, img, false);
            if zone_row {
                ui.add_space(10.0);
                let items: Vec<(Zone, &str)> = [Zone::Keyboard].into_iter().chain(Zone::SPLIT).map(|z| (z, z.label())).collect();
                ui.scope(|ui| {
                    ui.set_max_width(side.max(320.0));
                    if let Some(z) = tile_row(ui, &items, self.zone, 34.0) {
                        self.set_zone(z);
                    }
                });
            }
        });
        ui.painter().set(idx, Shape::Vec(panel_shapes(resp.response.rect, 12.0)));
    }

    /// Komposisi asli: lapisan warna per zona (dari frame hardware) di bawah
    /// gambar laptop `1.png`–`5.png`; warna tampil lewat celah antar tombol.
    fn draw_keyboard(&mut self, ui: &Ui, ctx: &egui::Context, img: Rect, whole: bool) {
        let shown = *self.hub.kb.shown.lock().unwrap();
        let layer = self.kb_layer.texture(ctx, shown);
        let zi = match self.zone {
            _ if whole || self.mode.whole_keyboard() => 0,
            Zone::Keyboard => 0,
            Zone::Zone1 => 1,
            Zone::Zone2 => 2,
            Zone::Zone3 => 3,
            Zone::Zone4 => 4,
        };
        let front = self.tex(ctx, KB_HD_IMG[zi]);
        let k = img.width() / KB_IMG;
        let kb = Rect::from_min_size(img.min + vec2(KB_X as f32, KB_Y as f32) * k, vec2(KB_W as f32, KB_H as f32) * k);
        let p = ui.painter();
        p.image(layer.id(), kb, UV, Color32::WHITE);
        if let Some(front) = front {
            p.image(front.id(), img, UV, Color32::WHITE);
        }
    }

    fn keyboard_controls(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.spacing_mut().item_spacing.y = 6.0;
        card(ui, Some(t(K::Light)), |ui| {
            let icons = [
                (Mode::Always, "icon_ao_off"),
                (Mode::Breath, "icon_br_off"),
                (Mode::Gradual, "icon_cl_off"),
                (Mode::Rainbow, "icon_rb_off"),
                (Mode::WaveMulti, "icon_wa_off"),
                (Mode::ZoneWave, "icon_wa_off"),
                (Mode::Flow, "icon_fl_off"),
                (Mode::Strobe, "icon_lig_off"),
            ];
            let cols = 4;
            let gap = 6.0;
            let w = (ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32;
            for row in icons.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for &(m, icon) in row {
                        let tex = self.tex(&ctx, icon);
                        if tile(ui, tex.as_ref(), m.label(), m == self.mode, vec2(w, 72.0)).clicked() && m != self.mode {
                            self.set_mode(m);
                        }
                    }
                });
                ui.add_space(2.0);
            }
        });
        ui.add_space(12.0);
        let title = if self.mode.no_color() { t(K::Brightness).to_string() } else { format!("{} & {}", t(K::Color), t(K::Brightness)) };
        card(ui, Some(&title), |ui| self.color_section(ui));
        ui.add_space(12.0);
        card(ui, Some(x("Profiles", "Profil")), |ui| self.profile_section(ui));
    }

    fn color_section(&mut self, ui: &mut Ui) {
        let mode = self.mode;
        if mode.has_speed() {
            let mut v = self.cycle_speed;
            let s = egui::Slider::new(&mut v, 0.25..=4.0).suffix(" x").fixed_decimals(2).step_by(0.05);
            if labeled_slider(ui, x("Speed", "Kecepatan"), s) {
                self.set_cycle_speed(v);
            }
            ui.add_space(8.0);
        }
        if !mode.no_color() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for rgb in PRESETS {
                    if swatch(ui, c32(rgb), 24.0, rgb == self.color, None).clicked() {
                        self.set_color(rgb);
                    }
                }
                ui.add_space(6.0);
                if swatch(ui, c32(self.color), 24.0, false, Some("+")).on_hover_text(hex(self.color).to_uppercase()).clicked() {
                    self.open_picker(PickTarget::Main, self.color);
                }
                ui.label(RichText::new(hex(self.color).to_uppercase()).font(bold(13.0)).color(FG_DIM));
            });
            ui.add_space(10.0);
        }
        let mut b = self.brightness;
        if labeled_slider(ui, t(K::Brightness), egui::Slider::new(&mut b, 0..=100).suffix(" %")) {
            self.set_brightness(b);
        }

        if mode.uses_palette() {
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(x("Palette", "Palet")).size(14.0).color(FG));
                ui.add_space(4.0);
                let mut edit = None;
                let mut remove = None;
                for (i, &c) in self.palette.iter().enumerate() {
                    let r = swatch(ui, c32(c), 26.0, false, Some(&(i + 1).to_string()))
                        .on_hover_text(x("Click: edit · Right-click: remove", "Klik: ubah · Klik kanan: hapus"));
                    if r.clicked() {
                        edit = Some(i);
                    }
                    if r.secondary_clicked() && mode != Mode::Strobe {
                        remove = Some(i);
                    }
                }
                if mode != Mode::Strobe {
                    if ghost_button(ui, "+").clicked() {
                        self.open_picker(PickTarget::AddPalette, self.color);
                    }
                    if ghost_button(ui, "−").clicked() {
                        self.palette.pop();
                        self.refresh_palette();
                    }
                }
                if let Some(i) = edit {
                    self.open_picker(PickTarget::EditPalette(i), self.palette[i]);
                }
                if let Some(i) = remove {
                    self.palette.remove(i);
                    self.refresh_palette();
                }
            });
        }

        if mode == Mode::ZoneWave {
            ui.add_space(10.0);
            let items = [(true, x("Continuous cycle", "Siklus kontinu")), (false, x("Wave cycle", "Siklus biasa"))];
            if let Some(v) = tile_row(ui, &items, self.zone_wave_smooth, 32.0) {
                self.zone_wave_smooth = v;
                let mut e = self.hub.kb.engine.lock().unwrap();
                e.zone_wave_smooth = v;
                e.reset();
                drop(e);
                self.push();
            }
        }
        if mode == Mode::Strobe {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(x("Pattern", "Pola")).size(14.0).color(FG));
                ui.add_space(8.0);
                let mut pat = self.strobe_pattern;
                egui::ComboBox::from_id_salt("strobe-pattern").width(190.0).selected_text(pat.label()).show_ui(ui, |ui| {
                    for p in StrobePattern::ALL {
                        ui.selectable_value(&mut pat, p, p.label());
                    }
                });
                if pat != self.strobe_pattern {
                    self.set_strobe(pat, self.strobe_ms);
                }
            });
            ui.add_space(8.0);
            let mut ms = self.strobe_ms;
            let s = egui::Slider::new(&mut ms, STROBE_MS_MIN..=STROBE_MS_MAX).logarithmic(true).suffix(" ms").fixed_decimals(0);
            if labeled_slider(ui, x("Blink", "Kedip"), s) {
                self.set_strobe(self.strobe_pattern, ms);
            }
        }
    }

    fn profile_section(&mut self, ui: &mut Ui) {
        let w = ui.available_width();
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.profile_name)
                    .hint_text(x("New profile name", "Nama profil baru"))
                    .desired_width(w - 112.0)
                    .margin(Margin::symmetric(8, 7)),
            );
            if accent_button(ui, x("Save", "Simpan"), vec2(100.0, 32.0)).clicked() {
                self.save_profile();
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let text = if self.profile_pick.is_empty() { x("Choose profile…", "Pilih profil…") } else { self.profile_pick.as_str() };
            let names = self.profile_names.clone();
            let combo = egui::ComboBox::from_id_salt("profile-pick").width(w - 120.0).selected_text(text.to_string()).show_ui(ui, |ui| {
                for n in &names {
                    ui.selectable_value(&mut self.profile_pick, n.clone(), n);
                }
            });
            if combo.response.clicked() {
                self.profile_names = profiles::names();
            }
            ui.add_space(4.0);
            if ghost_button(ui, x("Load", "Muat")).clicked() {
                self.load_profile();
            }
        });
    }

    fn save_profile(&mut self) {
        let name = self.profile_name.trim().to_string();
        if name.is_empty() {
            return;
        }
        match profiles::save(&name, &self.capture()) {
            Ok(_) => {
                self.log(format!("{} \"{name}\" ✓", x("Profile", "Profil")), OK);
                self.profile_names = profiles::names();
                self.profile_pick = name;
                self.profile_name.clear();
            }
            Err(e) => self.log(e, ERR),
        }
    }

    fn load_profile(&mut self) {
        let name = self.profile_pick.clone();
        if let Some(p) = profiles::load(&name) {
            self.restore(&p);
            self.log(format!("{} \"{name}\" ✓", x("Profile", "Profil")), OK);
        }
    }

    // ---------------------------------------------------- Back Zone

    fn back_cfg(&self) -> BackConfig {
        self.hub.back.cfg.lock().unwrap().clone()
    }

    fn back_update(&mut self, f: impl FnOnce(&mut BackConfig)) {
        self.hub.back.update(f);
        self.save_back_at = Some(self.time);
    }

    fn back_preview(&mut self, ui: &mut Ui, cfg: &BackConfig) {
        let ctx = ui.ctx().clone();
        let h = ui.available_height();
        let idx = ui.painter().add(Shape::Noop);
        let resp = egui::Frame::new().inner_margin(Margin::same(18)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(h - 36.0);
            let mut on = cfg.on;
            if Self::preview_header(ui, t(K::BackZone), &mut on, "F14") {
                actions::set_back_light(&self.hub, on);
            }
            let area = ui.available_rect_before_wrap();
            let Some(bar) = self.tex(&ctx, "back_light") else { return };
            let bw = area.width() - 24.0;
            let bh = bw / BAR_ASPECT;
            let two_rows = cfg.on && cfg.custom && (cfg.mode.is_music() || cfg.mode.is_game());
            if !two_rows {
                // keyBoardView: satu bar besar
                let r = Rect::from_center_size(area.center(), vec2(bw, bh));
                let segs = self.back_segments(cfg, cfg.mode, false);
                draw_bar(ui.painter(), &bar, r, BAR_U, BAR_V, &segs, 1.0);
                let caption = if !cfg.on {
                    t(K::Off).to_string()
                } else if !cfg.custom {
                    format!("{} · {}", t(K::Default), [t(K::OfficeMode), t(K::PerformanceMode), t(K::GamingMode)][self.s.perf_mode.unwrap_or(0).min(2) as usize])
                } else {
                    match cfg.mode {
                        BackMode::Always => t(K::AlwaysOn),
                        BackMode::Clock => t(K::Clock),
                        BackMode::Rainbow => t(K::Rainbow),
                        _ => t(K::Breath),
                    }
                    .to_string()
                };
                ui.painter().text(pos2(area.center().x, r.max.y + 34.0), Align2::CENTER_TOP, caption.to_uppercase(), bold(13.0), FG_DIM);
            } else {
                // backView_2: dua baris (Rhythm/Beat atau Loop/Cover), klik untuk memilih
                let pair = if cfg.mode.is_music() { [(BackMode::MusicRhythm, t(K::Rhythm)), (BackMode::MusicJump, t(K::Beat))] } else { [(BackMode::GameRound, t(K::Loop)), (BackMode::GameCover, t(K::Cover))] };
                let row_h = bh + 70.0;
                let top = area.center().y - row_h;
                for (i, (m, label)) in pair.into_iter().enumerate() {
                    let row = Rect::from_min_size(pos2(area.min.x, top + row_h * i as f32), vec2(area.width(), row_h - 12.0));
                    let resp = ui.interact(row, Id::unique(("back-row", i)), Sense::click());
                    let sel = cfg.mode == m;
                    let a = ease_out(ctx.animate_bool_with_time(Id::unique(("back-row-a", i)), sel, 0.25));
                    let hv = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.15);
                    let p = ui.painter();
                    paint_tile(p, row, a * 0.6, hv * 0.6, 10.0);
                    p.text(pos2(row.min.x + 16.0, row.min.y + 18.0), Align2::LEFT_CENTER, label.to_uppercase(), bold(13.0), mix(FG_DIM, FG, a));
                    let r = Rect::from_center_size(pos2(row.center().x, row.center().y + 10.0), vec2(bw - 20.0, (bw - 20.0) / BAR_ASPECT));
                    let segs = self.back_segments(cfg, m, true);
                    draw_bar(p, &bar, r, ROW_U, ROW_V, &segs, 0.45 + 0.55 * a);
                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() && !sel {
                        self.back_update(|c| c.mode = m);
                    }
                }
            }
        });
        ui.painter().set(idx, Shape::Vec(panel_shapes(resp.response.rect, 12.0)));
    }

    /// Layar VU digital: kolom LED bersegmen per pita frekuensi + puncak tertahan.
    fn draw_vu(&mut self, p: &Painter, r: Rect, bands: &[f32; crate::audio::BANDS]) {
        let dt = self.dt as f32;
        // naik cepat, turun pelan; puncak turun setelah tertahan
        for i in 0..bands.len() {
            let v = bands[i];
            let cur = &mut self.anim.vu[i];
            *cur = if v > *cur { *cur + (v - *cur) * (dt * 30.0).min(1.0) } else { (*cur - dt * 1.6).max(v) };
            let pk = &mut self.anim.vu_peak[i];
            *pk = if *cur >= *pk { *cur } else { (*pk - dt * 0.45).max(*cur) };
        }
        // bingkai layar
        p.rect_filled(r, 4, Color32::from_rgb(0x05, 0x06, 0x05));
        p.rect_stroke(r, 4, Stroke::new(1.0, Color32::from_gray(40)), StrokeKind::Inside);
        let scale_w = 30.0;
        let inner = Rect::from_min_max(r.min + vec2(scale_w, 10.0), r.max - vec2(10.0, 22.0));
        // skala dB di kiri
        for (db, f) in [("0", 1.0), ("-6", 0.78), ("-12", 0.56), ("-24", 0.33), ("-48", 0.1)] {
            let y = inner.max.y - inner.height() * f;
            p.text(pos2(r.min.x + scale_w - 8.0, y), Align2::RIGHT_CENTER, db, FontId::monospace(9.5), FG_MUTED);
            p.line_segment([pos2(inner.min.x - 4.0, y), pos2(inner.min.x - 1.0, y)], Stroke::new(1.0, FG_MUTED));
        }
        let n = bands.len();
        let gap = (inner.width() / n as f32 * 0.22).clamp(2.0, 6.0);
        let cw = (inner.width() - gap * (n - 1) as f32) / n as f32;
        let sgap = 2.0;
        // segmen menyesuaikan tinggi layar (±7 px per LED)
        let segs = ((inner.height() + sgap) / 7.0).floor().clamp(8.0, 18.0) as usize;
        let sh = (inner.height() - sgap * (segs - 1) as f32) / segs as f32;
        let seg_color = |j: usize| {
            let t = j as f32 / (segs - 1) as f32;
            if t < 0.6 {
                mix(ACCENT_DEEP, ACCENT_HI, t / 0.6)
            } else if t < 0.85 {
                Color32::from_rgb(0xff, 0xcc, 0x1e)
            } else {
                Color32::from_rgb(0xff, 0x3a, 0x3a)
            }
        };
        for i in 0..n {
            let x0 = inner.min.x + i as f32 * (cw + gap);
            let lit = (self.anim.vu[i] * segs as f32).round() as usize;
            let peak = ((self.anim.vu_peak[i] * segs as f32).round() as usize).min(segs) ;
            for j in 0..segs {
                let y1 = inner.max.y - j as f32 * (sh + sgap);
                let seg = Rect::from_min_max(pos2(x0, y1 - sh), pos2(x0 + cw, y1));
                let c = seg_color(j);
                let col = if j < lit {
                    c
                } else if peak > 0 && j == peak - 1 {
                    mix(c, Color32::WHITE, 0.35)
                } else {
                    c.gamma_multiply(0.07)
                };
                p.rect_filled(seg, 1, col);
            }
        }
        // label frekuensi
        for (i, hz) in [(0usize, "60"), (4, "250"), (8, "1k"), (12, "4k"), (15, "16k Hz")] {
            let x = inner.min.x + i as f32 * (cw + gap) + cw / 2.0;
            p.text(pos2(x, inner.max.y + 11.0), Align2::CENTER_CENTER, hz, FontId::monospace(9.5), FG_MUTED);
        }
    }

    /// Segmen strip (awal, akhir dalam 0..1, warna) untuk mode `m`, meniru
    /// animasi pratinjau Page2 asli tapi berbasis waktu (mulus 60 fps).
    fn back_segments(&mut self, cfg: &BackConfig, m: BackMode, row: bool) -> Vec<(f32, f32, Color32)> {
        if !cfg.on {
            return vec![];
        }
        let time = self.time;
        if !cfg.custom {
            // Default: EC mengatur efek sesuai mode sistem.
            let pm = self.s.perf_mode.unwrap_or(0).min(2) as usize;
            let c = [Color32::from_rgb(0x30, 0xb3, 0xeb), Color32::from_rgb(0xff, 0x9a, 0x1e), ACCENT][pm];
            let k = 0.55 + 0.45 * (0.5 + 0.5 * (time * 1.6).sin() as f32);
            return vec![(0.0, 1.0, c.gamma_multiply(k))];
        }
        let light = cfg.lights[m.slot()];
        let (c1, c2) = (scale(light.rgb, light.l as f32), scale(light.back, light.back_l as f32));
        let level = *self.hub.back.level.lock().unwrap();
        // baris yang tidak aktif tetap dianimasikan dengan level saat ini (seperti aslinya)
        let _ = row;
        match m {
            BackMode::Always => vec![(0.0, 1.0, c1)],
            BackMode::Breath => {
                let k = ((time.cos() + 1.0) / 2.0) as f32;
                vec![(0.0, 1.0, scale(light.rgb, light.l as f32 * k))]
            }
            BackMode::MusicRhythm => {
                let target = (level[0] as f32 / 16.0).min(1.0);
                self.anim.rhythm += (target - self.anim.rhythm) * (self.dt * 10.0).min(1.0);
                let h = self.anim.rhythm * 0.5;
                if h < 0.004 { vec![] } else { vec![(0.5 - h, 0.5 + h, c1)] }
            }
            BackMode::MusicJump => {
                if time >= self.anim.jump_next {
                    self.anim.jump_next = time + 0.08;
                    let mut n = (level[3] / 2) as u32;
                    if n > 10 {
                        n /= 8;
                    }
                    let mut set = 0u32;
                    let mut guard = 0;
                    while set.count_ones() < n.min(17) && guard < 200 {
                        set |= 1 << (self.anim.rand() % 17);
                        guard += 1;
                    }
                    self.anim.jump = set;
                }
                // 16 blok dengan celah 8 px dari lebar 475 px (StartJumpAnimation)
                let (gap, len) = (8.0 / 475.0, (475.0 - 15.0 * 8.0) / 16.0 / 475.0);
                (0..16).filter(|j| self.anim.jump & (1 << j) != 0).map(|j| {
                    let s = (gap + len) * j as f32 + 2.0 / 475.0;
                    (s, s + len, c1)
                }).collect()
            }
            BackMode::GameRound => {
                let w = 1.0 / 6.0;
                let pos = tri(time / 1.2) * (1.0 - w);
                vec![(0.0, 1.0, c2), (pos, pos + w, c1)]
            }
            BackMode::GameCover => {
                let f = tri(time / 1.4);
                vec![(0.0, 1.0, c2), (0.0, f, c1)]
            }
            BackMode::Clock | BackMode::Rainbow => {
                // Pratinjau memakai engine yang sama dengan worker light bar.
                let e = &mut self.back_fx;
                let fm = if m == BackMode::Clock { Mode::Gradual } else { Mode::Rainbow };
                if e.mode != fm {
                    e.mode = fm;
                    e.brightness = 100;
                    e.reset();
                }
                vec![(0.0, 1.0, scale(e.state().rgb, light.l as f32))]
            }
        }
    }

    fn back_controls(&mut self, ui: &mut Ui, ctx: &egui::Context, cfg: &BackConfig) {
        ui.spacing_mut().item_spacing.y = 6.0;
        // Default / Kustom (Custom_Button)
        card(ui, Some(t(K::LightMode)), |ui| {
            let items = [(false, t(K::Default)), (true, t(K::Custom))];
            if let Some(custom) = tile_row(ui, &items, cfg.custom, 36.0) {
                if custom != cfg.custom {
                    self.back_update(|c| {
                        c.custom = custom;
                        if custom {
                            if let Some(m) = crate::config::get().back_mode_saved {
                                c.mode = m;
                            }
                        }
                    });
                    if !custom {
                        let m = cfg.mode;
                        crate::config::update(|c| c.back_mode_saved = Some(m));
                    }
                    self.hub.send(Cmd::LightPageDefault(!custom));
                }
            }
            if !cfg.custom {
                ui.add_space(6.0);
                hint(ui, x("Default: the light bar follows the system mode (Office / Performance / Gaming).", "Default: light bar mengikuti mode sistem (Kantor / Performa / Game)."));
            }
        });
        if !cfg.custom {
            return;
        }
        ui.add_space(12.0);

        card(ui, Some(t(K::Light)), |ui| {
            let groups = [
                (0u8, "icon_ao_off", t(K::AlwaysOn)),
                (1, "icon_br_off", t(K::Breath)),
                (2, "icon_mu_off", t(K::Music)),
                (3, "icon_ga_off", t(K::Game)),
                (4, "icon_cl_off", t(K::Clock)),
                (5, "icon_rb_off", t(K::Rainbow)),
            ];
            let cur_group = match cfg.mode {
                BackMode::Always => 0,
                BackMode::Breath => 1,
                BackMode::MusicRhythm | BackMode::MusicJump => 2,
                BackMode::GameRound | BackMode::GameCover => 3,
                BackMode::Clock => 4,
                BackMode::Rainbow => 5,
            };
            let gap = 6.0;
            let w = (ui.available_width() - gap * 3.0) / 4.0;
            for row in groups.chunks(4) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for &(g, icon, label) in row {
                    let tex = self.tex(ctx, icon);
                    if tile(ui, tex.as_ref(), label, g == cur_group, vec2(w, 72.0)).clicked() && g != cur_group {
                        let m = match g {
                            0 => BackMode::Always,
                            1 => BackMode::Breath,
                            2 => BackMode::MusicRhythm,
                            3 => BackMode::GameRound,
                            4 => BackMode::Clock,
                            _ => BackMode::Rainbow,
                        };
                        self.back_color2 = false;
                        self.back_update(|c| c.mode = m);
                    }
                }
            });
            ui.add_space(2.0);
            }
            let sub: Option<[(BackMode, &str); 2]> = match cur_group {
                2 => Some([(BackMode::MusicRhythm, t(K::Rhythm)), (BackMode::MusicJump, t(K::Beat))]),
                3 => Some([(BackMode::GameRound, t(K::Loop)), (BackMode::GameCover, t(K::Cover))]),
                _ => None,
            };
            if let Some(sub) = sub {
                ui.add_space(6.0);
                if let Some(m) = tile_row(ui, &sub, cfg.mode, 32.0) {
                    self.back_update(|c| c.mode = m);
                }
            }
        });
        ui.add_space(12.0);

        card(ui, Some(&format!("{} & {}", t(K::Color), t(K::Brightness))), |ui| {
            let light = cfg.light();
            if cfg.mode.is_game() {
                let items = [(false, t(K::Color1)), (true, t(K::Color2))];
                if let Some(v) = tile_row(ui, &items, self.back_color2, 32.0) {
                    self.back_color2 = v;
                }
                ui.add_space(8.0);
            } else {
                self.back_color2 = false;
            }
            let second = self.back_color2;
            let current = if second { light.back } else { light.rgb };
            // Clock/Rainbow menentukan warnanya sendiri: hanya kecerahan.
            if !cfg.mode.is_engine() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for rgb in PRESETS {
                    if swatch(ui, c32(rgb), 24.0, rgb == current, None).clicked() {
                        self.set_back_color(second, rgb);
                    }
                }
                ui.add_space(6.0);
                if swatch(ui, c32(current), 24.0, false, Some("+")).clicked() {
                    self.open_picker(PickTarget::Back(second), current);
                }
                ui.label(RichText::new(hex(current).to_uppercase()).font(bold(13.0)).color(FG_DIM));
            });
            ui.add_space(10.0);
            }
            let mut b = if second { light.back_l } else { light.l };
            if labeled_slider(ui, t(K::Brightness), egui::Slider::new(&mut b, 0..=100).suffix(" %")) {
                let idx = cfg.mode.slot();
                self.back_update(|c| {
                    if second { c.lights[idx].back_l = b } else { c.lights[idx].l = b }
                });
            }
            if cfg.mode.is_music() {
                ui.add_space(10.0);
                let mut bands = *self.hub.back.bands.lock().unwrap();
                // Instance uji tidak menangkap audio: spektrum buatan untuk melihat tampilan.
                if std::env::var("INFINIX_CC_MULTI").as_deref() == Ok("back") {
                    bands = std::array::from_fn(|i| (0.55 + 0.4 * ((self.time * 3.0 + i as f64 * 0.7).sin() as f32)) * (1.0 - i as f32 / 22.0));
                }
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 150.0), Sense::hover());
                self.draw_vu(ui.painter(), r, &bands);
            }
        });
    }

    fn set_back_color(&mut self, second: bool, rgb: Rgb) {
        let idx = self.back_cfg().mode.slot();
        self.back_update(|c| {
            if second { c.lights[idx].back = rgb } else { c.lights[idx].rgb = rgb }
        });
    }

    // ---------------------------------------------------- System Setting

    // ---------------------------------------------------- Custom Profile

    /// Terapkan isi profil skenario. `temp` = otomatis (dipulihkan saat aplikasinya ditutup).
    fn apply_rule(&mut self, r: &crate::automation::GameRule, temp: bool) {
        if let Some(p) = r.light.as_deref().and_then(profiles::load) {
            self.restore(&p);
        }
        if let Some(b) = r.kb_brightness {
            self.brightness = b.min(100);
        }
        if r.light.is_some() || r.kb_brightness.is_some() {
            self.push();
        }
        if let Some(m) = r.perf_for(self.s.charging) {
            self.hub.send(Cmd::PerfMode(m));
        }
        if let Some(on) = r.win_key_lock {
            if temp { crate::winkey::set(on) } else { actions::set_win_key_lock(on) }
        }
        if let Some(d) = r.display {
            if temp {
                self.disp_override = Some(d);
            } else {
                crate::config::update(|c| (c.display_on, c.display_preset) = (true, d));
            }
        }
    }

    /// Terapkan aturan otomatis bila konteks (aplikasi berjalan / pakai baterai) berubah.
    fn run_automation(&mut self) {
        use crate::automation::{BatteryLight, Context};
        // Tunggu baterai terbaca & status lampu dari EC tersinkron.
        if self.s.battery == 0 || (self.hw_ready() && !self.synced_ec) {
            return;
        }
        let cfg = crate::config::get();
        let now = crate::automation::context(&cfg.auto, &self.s.running, self.s.charging);
        if now == self.auto_ctx {
            return;
        }
        // Kembali ke keadaan semula dulu, lalu terapkan aturan baru di atasnya.
        if let Some(b) = self.auto_saved.take() {
            if let Some(m) = b.perf {
                self.hub.send(Cmd::PerfMode(m as u8));
            }
            self.restore(&b.light);
            self.push();
            if self.lighting() != b.kb_on {
                actions::set_kb_light(&self.hub, b.kb_on);
            }
            if actions::back_light_on(&self.hub) != b.back_on {
                actions::set_back_light(&self.hub, b.back_on);
            }
            crate::winkey::set(cfg.win_key_lock);
            self.disp_override = None;
        }
        if now != Context::Normal {
            self.auto_saved = Some(AutoSnapshot { perf: self.s.perf_mode, light: self.capture(), kb_on: self.lighting(), back_on: actions::back_light_on(&self.hub) });
            let msg = match &now {
                Context::Game(i, _) => {
                    let r = cfg.auto.games[*i].clone();
                    self.apply_rule(&r, true);
                    format!("{}: {}", x("Profile active", "Profil aktif"), r.name)
                }
                _ => {
                    match cfg.auto.power.light {
                        BatteryLight::Keep => {}
                        BatteryLight::Dim(v) => {
                            self.brightness = self.brightness.min(v);
                            self.push();
                        }
                        BatteryLight::Off => {
                            actions::set_kb_light(&self.hub, false);
                            actions::set_back_light(&self.hub, false);
                        }
                    }
                    if let Some(m) = cfg.auto.power.perf {
                        self.hub.send(Cmd::PerfMode(m));
                    }
                    x("On battery: power-saving profile", "Pakai baterai: profil hemat daya").to_string()
                }
            };
            self.log(msg, OK);
        }
        self.auto_ctx = now;
    }

    /// Nama tampilan target aplikasi: nama game di pustaka, atau nama file/folder.
    fn app_name(&self, target: &str) -> String {
        if let Some(g) = self.games.iter().flatten().find(|g| g.target.eq_ignore_ascii_case(target)) {
            return g.name.clone();
        }
        let p = std::path::Path::new(target);
        p.file_stem().or(p.file_name()).map_or_else(|| target.to_string(), |s| s.to_string_lossy().to_string())
    }

    fn page_profile(&mut self, ui: &mut Ui) {
        use crate::automation::{BatteryLight, Context, GameRule};
        let mut auto = crate::config::get().auto;
        let before = format!("{auto:?}");
        if self.games.is_none() {
            self.games = Some(crate::automation::scan(&auto.custom_games));
        }
        let perf_names = [x("Don't change", "Jangan ubah"), t(K::OfficeMode), t(K::PerformanceMode), t(K::GamingMode)];
        let perf_combo = |ui: &mut Ui, id: &str, v: &mut Option<u8>| {
            let mut i = v.map_or(0, |m| m as usize + 1);
            egui::ComboBox::from_id_salt(id).width(220.0).selected_text(perf_names[i]).show_ui(ui, |ui| {
                for (k, n) in perf_names.iter().enumerate() {
                    ui.selectable_value(&mut i, k, *n);
                }
            });
            *v = (i > 0).then(|| i as u8 - 1);
        };
        let active = match &self.auto_ctx {
            Context::Normal => x("No profile active", "Tidak ada profil aktif").to_string(),
            Context::Game(i, _) => format!("{}: {}", x("Active", "Aktif"), auto.games.get(*i).map_or("", |g| g.name.as_str())),
            Context::Battery => x("Active: on battery", "Aktif: pakai baterai").to_string(),
        };

        // ---- pemilih profil
        let mut new_profile = false;
        let mut delete = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(x("Scenario profile", "Profil skenario")).size(14.0).color(FG_DIM));
            ui.add_space(6.0);
            let mut sel = self.prof_sel;
            let cur = auto.games.get(sel).map_or(x("(none)", "(belum ada)"), |g| g.name.as_str()).to_string();
            egui::ComboBox::from_id_salt("prof-sel").width(220.0).selected_text(cur).show_ui(ui, |ui| {
                for (i, g) in auto.games.iter().enumerate() {
                    ui.selectable_value(&mut sel, i, &g.name);
                }
            });
            if sel != self.prof_sel {
                self.prof_sel = sel;
                self.prof_draft = None;
            }
            new_profile = ghost_button(ui, x("+ New profile", "+ Profil baru")).clicked();
            delete = !auto.games.is_empty() && ghost_button(ui, x("Delete", "Hapus")).clicked();
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(active).size(13.0).color(if self.auto_ctx == Context::Normal { FG_MUTED } else { ACCENT_HI }));
            });
        });
        if new_profile {
            auto.games.push(GameRule { name: format!("{} {}", x("Profile", "Profil"), auto.games.len() + 1), perf: None, ..Default::default() });
            self.prof_sel = auto.games.len() - 1;
            self.prof_draft = None;
        }
        if delete {
            auto.games.remove(self.prof_sel.min(auto.games.len() - 1));
            self.prof_draft = None;
        }
        ui.add_space(14.0);

        if auto.games.is_empty() {
            card(ui, None, |ui| {
                ui.label(RichText::new(x("No scenario profiles yet. Create one with + New profile, then link the apps or games it should follow.", "Belum ada profil skenario. Buat lewat + Profil baru, lalu tautkan aplikasi atau game yang memicunya.")).size(13.5).color(FG_DIM));
            });
        } else {
            self.prof_sel = self.prof_sel.min(auto.games.len() - 1);
            let sel = self.prof_sel;
            let mut d = self.prof_draft.take().unwrap_or_else(|| auto.games[sel].clone());
            let (mut save, mut apply) = (false, false);
            let full = ui.available_width();
            let lw = (full * 0.36).clamp(260.0, 420.0);
            let lib = self.games.clone().unwrap_or_default();
            let names: Vec<(String, bool)> = d.apps.iter().map(|a| (self.app_name(a), crate::automation::target_matches(a, &self.s.running))).collect();
            let cur_brightness = self.brightness;
            ui.horizontal_top(|ui| {
                // ---- kiri: nama + aplikasi tertaut
                ui.vertical(|ui| {
                    ui.set_width(lw);
                    ui.label(RichText::new(x("Profile name", "Nama profil")).size(13.5).color(FG_DIM));
                    ui.add(egui::TextEdit::singleline(&mut d.name).font(FontId::proportional(17.0)).desired_width(lw).margin(vec2(10.0, 6.0)));
                    ui.add_space(14.0);
                    egui::Frame::new().stroke(Stroke::new(1.0, Color32::from_gray(70))).corner_radius(3).inner_margin(16).show(ui, |ui| {
                        ui.set_width(lw - 34.0);
                        ui.set_min_height(330.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(x("Linked apps", "Aplikasi tertaut")).size(14.5).color(FG));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ghost_button(ui, x("+ Add .exe", "+ Tambah .exe")).clicked() {
                                    if let Some(p) = crate::automation::pick_exe() {
                                        d.apps.push(p.to_string_lossy().into());
                                    }
                                }
                            });
                        });
                        ui.add_space(6.0);
                        let mut add = None;
                        egui::ComboBox::from_id_salt("prof-lib").width(lw - 46.0).selected_text(x("+ Add from Game Library", "+ Tambah dari Pustaka Game")).show_ui(ui, |ui| {
                            for g in &lib {
                                if !d.links(&g.target) && ui.selectable_label(false, &g.name).clicked() {
                                    add = Some(g.target.clone());
                                }
                            }
                        });
                        d.apps.extend(add);
                        ui.add_space(10.0);
                        if d.apps.is_empty() {
                            ui.label(RichText::new(x("Add the apps or games this profile follows. It turns on while any of them runs and turns off when they all close.", "Tambahkan aplikasi atau game yang diikuti profil ini. Profil aktif selama salah satunya berjalan, dan mati saat semuanya ditutup.")).size(13.0).color(FG_MUTED));
                        }
                        let mut rm = None;
                        for (i, a) in d.apps.iter().enumerate() {
                            row_sep(ui);
                            ui.horizontal(|ui| {
                                ui.set_min_height(42.0);
                                ui.vertical(|ui| {
                                    ui.set_width(lw - 130.0);
                                    let (name, running) = names.get(i).cloned().unwrap_or_else(|| (a.clone(), false));
                                    ui.label(RichText::new(name).size(14.0).color(if running { ACCENT_HI } else { FG }));
                                    ui.add(egui::Label::new(RichText::new(a).size(10.5).color(FG_MUTED)).truncate());
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ghost_button(ui, x("Remove", "Hapus")).clicked() {
                                        rm = Some(i);
                                    }
                                });
                            });
                        }
                        if let Some(i) = rm {
                            d.apps.remove(i);
                        }
                    });
                });
                ui.add_space(22.0);
                // ---- kanan: konfigurasi
                ui.vertical(|ui| {
                    let rw = ui.available_width();
                    ui.set_width(rw);
                    ui.add_space(30.0);
                    let (hr, _) = ui.allocate_exact_size(vec2(rw, 30.0), Sense::hover());
                    section_head(ui.painter(), hr.min + vec2(0.0, 15.0), x("Configuration", "Konfigurasi"));
                    ui.add_space(8.0);
                    let mut idx = 0;
                    let mut row = |ui: &mut Ui, label: &str, add: &mut dyn FnMut(&mut Ui)| {
                        let (r, _) = ui.allocate_exact_size(vec2(rw, 50.0), Sense::hover());
                        if idx % 2 == 0 {
                            ui.painter().rect_filled(r, 0, Color32::from_white_alpha(7));
                        }
                        idx += 1;
                        ui.painter().text(r.left_center() + vec2(18.0, 0.0), Align2::LEFT_CENTER, label, FontId::proportional(15.0), FG);
                        let cr = Rect::from_min_max(pos2(r.center().x - 40.0, r.min.y), r.max - vec2(14.0, 0.0));
                        ui.scope_builder(egui::UiBuilder::new().max_rect(cr).layout(Layout::right_to_left(Align::Center)), |ui| add(ui));
                    };
                    row(ui, x("Profile enabled", "Profil aktif"), &mut |ui| {
                        switch(ui, &mut d.enabled, true);
                    });
                    row(ui, x("Win Key", "Tombol Windows"), &mut |ui| {
                        let names = [x("Don't change", "Jangan ubah"), x("Locked", "Dikunci"), x("Unlocked", "Tidak dikunci")];
                        let mut i = match d.win_key_lock { None => 0, Some(true) => 1, Some(false) => 2 };
                        egui::ComboBox::from_id_salt("prof-wk").width(220.0).selected_text(names[i]).show_ui(ui, |ui| {
                            for (k, n) in names.iter().enumerate() {
                                ui.selectable_value(&mut i, k, *n);
                            }
                        });
                        d.win_key_lock = [None, Some(true), Some(false)][i];
                    });
                    row(ui, x("Operating mode on battery", "Mode operasi saat baterai"), &mut |ui| perf_combo(ui, "prof-pb", &mut d.perf_battery));
                    row(ui, x("Operating mode plugged in", "Mode operasi saat dicolok"), &mut |ui| perf_combo(ui, "prof-pp", &mut d.perf));
                    ui.add_space(16.0);
                    ui.label(RichText::new(x("App configuration", "Konfigurasi aplikasi")).size(15.0).color(FG));
                    ui.add_space(8.0);
                    let light_names = profiles::names();
                    row(ui, x("Lighting profile", "Profil lampu"), &mut |ui| {
                        let none = x("Don't change", "Jangan ubah");
                        egui::ComboBox::from_id_salt("prof-light").width(220.0).selected_text(d.light.as_deref().unwrap_or(none)).show_ui(ui, |ui| {
                            ui.selectable_value(&mut d.light, None, none);
                            for n in &light_names {
                                ui.selectable_value(&mut d.light, Some(n.clone()), n);
                            }
                        });
                    });
                    row(ui, x("Keyboard brightness", "Kecerahan keyboard"), &mut |ui| {
                        let mut on = d.kb_brightness.is_some();
                        let mut v = d.kb_brightness.unwrap_or(cur_brightness);
                        ui.add_enabled(on, egui::Slider::new(&mut v, 0..=100).suffix(" %"));
                        ui.checkbox(&mut on, "");
                        d.kb_brightness = on.then_some(v);
                    });
                    row(ui, x("Display color mode", "Mode warna layar"), &mut |ui| {
                        let name = |i: usize| crate::display::PRESETS[i].label();
                        let none = x("Don't change", "Jangan ubah");
                        egui::ComboBox::from_id_salt("prof-disp").width(220.0).selected_text(d.display.map_or(none, name)).show_ui(ui, |ui| {
                            ui.selectable_value(&mut d.display, None, none);
                            for i in 0..crate::display::PRESETS.len() {
                                ui.selectable_value(&mut d.display, Some(i), name(i));
                            }
                        });
                    });
                    if light_names.is_empty() {
                        ui.add_space(6.0);
                        ui.label(RichText::new(x("Tip: save a lighting profile in Light Mode to pick it here.", "Tip: simpan profil lampu di Light Mode agar bisa dipilih di sini.")).size(12.0).color(FG_MUTED));
                    }
                    ui.add_space(24.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            apply = accent_button(ui, x("Apply & Save", "Terapkan & Simpan"), vec2(160.0, 36.0)).clicked();
                            ui.add_space(10.0);
                            save = ghost_button(ui, x("Save", "Simpan")).clicked();
                            if d != auto.games[sel] {
                                ui.add_space(10.0);
                                ui.label(RichText::new(x("Unsaved changes", "Belum disimpan")).size(12.5).color(WARN));
                            }
                        });
                    });
                });
            });
            if save || apply {
                auto.games[sel] = d.clone();
                // Profil yang sedang aktif diterapkan ulang dengan isi barunya.
                if matches!(self.auto_ctx, Context::Game(i, _) if i == sel) {
                    self.auto_ctx = Context::Normal;
                }
                if apply {
                    self.apply_rule(&d, false);
                }
                self.log(format!("{}: {}", x("Profile saved", "Profil disimpan"), d.name), OK);
            }
            self.prof_draft = Some(d);
        }
        ui.add_space(22.0);

        card(ui, Some(x("Power Source", "Sumber Daya")), |ui| {
            switch_row(ui, x("When the charger is unplugged (no profile running)", "Saat charger dicabut (tanpa profil berjalan)"), &mut auto.power.enabled, true);
            row_sep(ui);
            ui.add_enabled_ui(auto.power.enabled, |ui| {
                ui.horizontal(|ui| {
                    ui.set_min_height(36.0);
                    ui.label(RichText::new(x("Operating mode", "Mode operasi")).size(14.5).color(FG));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| perf_combo(ui, "pw-perf", &mut auto.power.perf));
                });
                row_sep(ui);
                ui.horizontal(|ui| {
                    ui.set_min_height(36.0);
                    ui.label(RichText::new(x("Lights", "Lampu")).size(14.5).color(FG));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let names = [x("Don't change", "Jangan ubah"), x("Dim keyboard", "Redupkan keyboard"), x("Turn off", "Matikan")];
                        let mut i = match auto.power.light { BatteryLight::Keep => 0, BatteryLight::Dim(_) => 1, BatteryLight::Off => 2 };
                        egui::ComboBox::from_id_salt("pw-light").width(220.0).selected_text(names[i]).show_ui(ui, |ui| {
                            for (k, n) in names.iter().enumerate() {
                                ui.selectable_value(&mut i, k, *n);
                            }
                        });
                        auto.power.light = match (i, auto.power.light) {
                            (1, BatteryLight::Dim(v)) => BatteryLight::Dim(v),
                            (1, _) => BatteryLight::Dim(30),
                            (2, _) => BatteryLight::Off,
                            _ => BatteryLight::Keep,
                        };
                        if let BatteryLight::Dim(v) = &mut auto.power.light {
                            ui.add(egui::Slider::new(v, 5..=100).suffix(" %"));
                        }
                    });
                });
            });
            ui.label(RichText::new(x("Plugging the charger back in restores the previous mode and lights.", "Saat charger dicolok lagi, mode dan lampu kembali seperti semula.")).size(12.0).color(FG_MUTED));
        });
        if format!("{auto:?}") != before {
            crate::config::update(|c| c.auto = auto);
        }
    }

    // ---------------------------------------------------- Game Library

    fn cover(&mut self, ctx: &egui::Context, path: &std::path::Path) -> Option<TextureHandle> {
        let key = path.to_string_lossy().to_string();
        self.covers
            .entry(key.clone())
            .or_insert_with(|| {
                let img = image::open(path).ok()?.to_rgba8();
                let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                Some(ctx.load_texture(key, ci, egui::TextureOptions::LINEAR))
            })
            .clone()
    }

    fn page_library(&mut self, ui: &mut Ui) {
        use crate::automation::{CustomGame, GameRule, Source};
        let ctx = ui.ctx().clone();
        let mut auto = crate::config::get().auto;
        let mut changed = false;
        let games = self.games.get_or_insert_with(|| crate::automation::scan(&auto.custom_games)).clone();

        // ---- toolbar: kategori, urutan, cari
        let cats = [x("All", "Semua"), x("Favorites", "Favorit"), "Steam", "Epic", x("Manual", "Manual")];
        let sorts = [x("Recently played", "Terakhir dimainkan"), x("Name (A–Z)", "Nama (A–Z)")];
        ui.horizontal(|ui| {
            ui.label(RichText::new(x("Category", "Kategori")).size(14.0).color(FG));
            egui::ComboBox::from_id_salt("lib-cat").width(170.0).selected_text(cats[self.lib_cat]).show_ui(ui, |ui| {
                for (i, n) in cats.iter().enumerate() {
                    ui.selectable_value(&mut self.lib_cat, i, *n);
                }
            });
            ui.add_space(14.0);
            ui.label(RichText::new(x("Sort by", "Urutkan")).size(14.0).color(FG));
            egui::ComboBox::from_id_salt("lib-sort").width(170.0).selected_text(sorts[self.lib_sort]).show_ui(ui, |ui| {
                for (i, n) in sorts.iter().enumerate() {
                    ui.selectable_value(&mut self.lib_sort, i, *n);
                }
            });
            ui.add_space(14.0);
            ui.add(egui::TextEdit::singleline(&mut self.lib_search).hint_text(x("Search", "Cari")).desired_width(200.0).margin(vec2(8.0, 5.0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ghost_button(ui, x("Refresh", "Muat ulang")).clicked() {
                    self.games = None;
                }
                if ghost_button(ui, x("+ Add game", "+ Tambah game")).clicked() {
                    if let Some(path) = crate::automation::pick_exe() {
                        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                        auto.custom_games.push(CustomGame { name, exe: path.to_string_lossy().into() });
                        changed = true;
                        self.games = None;
                    }
                }
            });
        });
        ui.add_space(18.0);

        let q = self.lib_search.trim().to_lowercase();
        let played = |g: &crate::automation::Game| g.last_played.max(auto.last_played.get(&g.target).copied().unwrap_or(0));
        let mut list: Vec<crate::automation::Game> = games
            .iter()
            .filter(|g| match self.lib_cat {
                1 => auto.favorites.contains(&g.target),
                2 => matches!(g.source, Source::Steam(_)),
                3 => matches!(g.source, Source::Epic(_)),
                4 => g.source == Source::Custom,
                _ => true,
            })
            .filter(|g| q.is_empty() || g.name.to_lowercase().contains(&q))
            .cloned()
            .collect();
        if self.lib_sort == 0 {
            list.sort_by_key(|g| std::cmp::Reverse(played(g)));
        } else {
            list.sort_by_key(|g| g.name.to_lowercase());
        }
        if list.is_empty() {
            ui.label(RichText::new(if games.is_empty() { x("No games found. Add one manually with + Add game.", "Tidak ada game. Tambahkan manual lewat + Tambah game.") } else { x("No games match.", "Tidak ada game yang cocok.") }).size(14.0).color(FG_DIM));
        }

        let popup_open = egui::Popup::is_any_open(&ctx);
        let gap = 14.0;
        // Lebar minimum 300 px: kontrol hover (profil + favorit + hapus) selalu muat.
        let cols = ((ui.available_width() + gap) / (300.0 + gap)).floor().max(1.0) as usize;
        let cw = (ui.available_width() - gap * (cols - 1) as f32) / cols as f32;
        let ch = cw * 0.555;
        let mut hot_seen = false;
        for row in list.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for g in row {
                    let (r, _) = ui.allocate_exact_size(vec2(cw, ch), Sense::hover());
                    let hovered = ui.rect_contains_pointer(r);
                    if hovered && !popup_open {
                        self.lib_hot = Some(g.target.clone());
                    }
                    // Kontrol tetap tampil selama dropdown profil kartu ini terbuka.
                    let hot = self.lib_hot.as_deref() == Some(g.target.as_str()) && (hovered || popup_open);
                    hot_seen |= hot;
                    let fav = auto.favorites.contains(&g.target);
                    let running = crate::automation::target_matches(&g.target, &self.s.running);
                    let cover = g.cover.as_ref().and_then(|c| self.cover(&ctx, c));
                    let p = ui.painter().with_clip_rect(r);
                    if let Some(tex) = cover {
                        // isi kartu tanpa distorsi (potong sisi)
                        let ts = tex.resolution_vec2();
                        let s = (r.width() / ts.x).max(r.height() / ts.y);
                        let uv = Rect::from_center_size(pos2(0.5, 0.5), vec2(r.width() / (ts.x * s), r.height() / (ts.y * s)));
                        p.image(tex.id(), r, uv, Color32::WHITE);
                    } else {
                        p.add(grad_poly(&chamfer(r, 0.0), vgrad(r, Color32::from_rgb(0x1c, 0x2a, 0x2e), Color32::from_rgb(0x0c, 0x12, 0x14))));
                        let initials: String = g.name.split_whitespace().filter_map(|w| w.chars().next()).take(3).collect();
                        p.text(r.center() - vec2(0.0, ch * 0.08), Align2::CENTER_CENTER, initials.to_uppercase(), bold(ch * 0.28), FG.gamma_multiply(0.8));
                    }
                    // gelap di bawah untuk judul; seluruh kartu gelap saat hover
                    let shade = Rect::from_min_max(pos2(r.min.x, r.max.y - 64.0), r.max);
                    p.add(grad_poly(&chamfer(shade, 0.0), vgrad(shade, Color32::TRANSPARENT, Color32::from_black_alpha(220))));
                    if hot {
                        p.rect_filled(r, 0, Color32::from_black_alpha(150));
                    }
                    let src = match g.source { Source::Steam(_) => "STEAM", Source::Epic(_) => "EPIC", Source::Custom => "EXE" };
                    // judul: bawah saat diam, atas saat hover (seperti Armoury)
                    let ty = if hot { r.min.y + 24.0 } else { r.max.y - 22.0 };
                    let cr = Rect::from_min_size(pos2(r.min.x + 12.0, ty - 9.0), vec2(src.len() as f32 * 7.0 + 12.0, 18.0));
                    p.rect_filled(cr, 2, Color32::from_black_alpha(190));
                    p.text(cr.center(), Align2::CENTER_CENTER, src, bold(10.0), FG_DIM);
                    let tx = cr.max.x + 10.0;
                    let title = fit_label(&p, &g.name, "", 15.0, r.max.x - tx - 34.0);
                    p.text(pos2(tx, ty), Align2::LEFT_CENTER, title, FontId::proportional(15.0), FG);
                    let bottom = Rect::from_min_size(pos2(r.min.x, r.max.y - 3.0), vec2(cw, 3.0));
                    p.rect_filled(bottom, 0, if running { ACCENT_HI } else { Color32::from_gray(90) });
                    if fav && !hot {
                        bookmark(&p, Rect::from_center_size(pos2(r.max.x - 20.0, r.min.y + 22.0), vec2(12.0, 16.0)), true, ACCENT_HI);
                    }
                    if !hot {
                        continue;
                    }
                    // ---- kontrol hover
                    let play_r = Rect::from_center_size(r.center() - vec2(0.0, ch * 0.06), vec2(130.0, 36.0));
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(play_r));
                    if accent_button(&mut child, x("Play", "Main"), play_r.size()).clicked() {
                        match crate::automation::launch(g) {
                            Ok(()) => {
                                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                                auto.last_played.insert(g.target.clone(), now);
                                changed = true;
                            }
                            Err(e) => self.log(format!("{}: {e}", g.name), ERR),
                        }
                    }
                    let bar = Rect::from_min_max(pos2(r.min.x + 12.0, r.max.y - 46.0), pos2(r.max.x - 12.0, r.max.y - 12.0));
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(bar).layout(Layout::left_to_right(Align::Center)));
                    child.set_clip_rect(r);
                    let custom = g.source == Source::Custom;
                    let combo_w = bar.width() - 46.0 - if custom { 96.0 } else { 0.0 };
                    let linked = auto.games.iter().position(|p| p.links(&g.target));
                    let none = x("Select scenario profile", "Pilih profil skenario");
                    let mut pick: Option<Option<usize>> = None;
                    egui::ComboBox::from_id_salt(("lib-prof", &g.target)).width(combo_w).selected_text(linked.map_or(none, |i| auto.games[i].name.as_str())).show_ui(&mut child, |ui| {
                        if ui.selectable_label(linked.is_none(), x("No profile", "Tanpa profil")).clicked() {
                            pick = Some(None);
                        }
                        for (i, p) in auto.games.iter().enumerate() {
                            if ui.selectable_label(linked == Some(i), &p.name).clicked() {
                                pick = Some(Some(i));
                            }
                        }
                        if ui.selectable_label(false, x("+ New profile for this game", "+ Profil baru untuk game ini")).clicked() {
                            pick = Some(Some(usize::MAX));
                        }
                    });
                    if let Some(choice) = pick {
                        for p in &mut auto.games {
                            p.apps.retain(|a| !a.eq_ignore_ascii_case(&g.target));
                        }
                        match choice {
                            Some(usize::MAX) => auto.games.push(GameRule { name: g.name.clone(), apps: vec![g.target.clone()], ..Default::default() }),
                            Some(i) => auto.games[i].apps.push(g.target.clone()),
                            None => {}
                        }
                        self.prof_draft = None;
                        changed = true;
                    }
                    let (br, bresp) = child.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
                    bookmark(child.painter(), Rect::from_center_size(br.center(), vec2(13.0, 18.0)), fav, if bresp.hovered() { FG } else { FG_DIM });
                    if bresp.on_hover_text(if fav { x("Remove from favorites", "Hapus dari favorit") } else { x("Add to favorites", "Tambah ke favorit") }).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        if fav {
                            auto.favorites.retain(|t| t != &g.target);
                        } else {
                            auto.favorites.push(g.target.clone());
                        }
                        changed = true;
                    }
                    if custom && ghost_button(&mut child, x("Remove", "Hapus")).on_hover_text(x("Remove from library", "Hapus dari pustaka")).clicked() {
                        auto.custom_games.retain(|c| c.exe != g.target);
                        changed = true;
                        self.games = None;
                    }
                }
            });
            ui.add_space(gap);
        }
        if !hot_seen && !popup_open {
            self.lib_hot = None;
        }
        if changed {
            crate::config::update(|c| c.auto = auto);
        }
    }

    // ---------------------------------------------------- Display Settings

    /// Jaga kurva warna layar sesuai pilihan (profil aktif > setelan Display).
    fn sync_display(&mut self) {
        // Instance uji tidak menyentuh layar asli.
        if std::env::var_os("INFINIX_CC_MULTI").is_some() {
            return;
        }
        let cfg = crate::config::get();
        let want = self.disp_override.or(cfg.display_on.then_some(cfg.display_preset));
        let changed = self.disp_applied != Some(want);
        // Windows mereset gamma setelah sleep / ganti layar: cek ulang selama efek aktif.
        let recheck = want.is_some_and(|i| i > 0) && self.time - self.disp_check_at > 5.0;
        if !changed && !recheck {
            return;
        }
        self.disp_check_at = self.time;
        // Saat start tanpa efek, kurva layar (mis. Night light) dibiarkan.
        let startup_off = self.disp_applied.is_none() && want.is_none();
        if !startup_off && !crate::display::is_applied(want) {
            if let Err(e) = crate::display::apply(want) {
                if changed {
                    self.log(e, ERR);
                }
            }
        }
        self.disp_applied = Some(want);
    }

    fn page_display(&mut self, ui: &mut Ui) {
        use crate::display::PRESETS;
        let cfg = crate::config::get();
        let (mut on, cur) = (cfg.display_on, cfg.display_preset);
        let mut pick = None;
        tile(ui, None, x("Color Mode", "Mode Warna"), true, vec2(200.0, 44.0));
        ui.add_space(22.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            if switch(ui, &mut on, true) {
                crate::config::update(|c| c.display_on = on);
            }
            ui.add_space(14.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(x("Color mode effect", "Efek mode warna")).font(bold(16.0)).color(FG));
                ui.label(RichText::new(x("Adjusts the screen's color curves (gamma, contrast, color temperature) for games, movies or long sessions.", "Mengatur kurva warna layar (gamma, kontras, suhu warna) untuk game, film, atau pemakaian lama.")).size(13.0).color(FG_DIM));
            });
        });
        if let Some(i) = self.disp_override {
            ui.add_space(6.0);
            ui.label(RichText::new(format!("{}: {}", x("A scenario profile is using", "Profil skenario sedang memakai"), PRESETS[i].label())).size(12.5).color(WARN));
        }
        ui.add_space(20.0);
        let gap = 12.0;
        let cols = ((ui.available_width() + gap) / (230.0 + gap)).floor().clamp(1.0, 4.0) as usize;
        let tw = (ui.available_width() - gap * (cols - 1) as f32) / cols as f32;
        let th = 236.0;
        let ctx = ui.ctx().clone();
        let icons: Vec<_> = ["disp_0", "disp_1", "disp_2", "disp_3", "disp_4", "disp_5", "disp_6", "disp_7"].map(|n| self.tex(&ctx, n)).into();
        for (ri, row) in PRESETS.chunks(cols).enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (ci, pr) in row.iter().enumerate() {
                    let i = ri * cols + ci;
                    let (r, resp) = ui.allocate_exact_size(vec2(tw, th), Sense::click());
                    let sel = on && i == cur;
                    let h = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.15);
                    let a = ui.ctx().animate_bool_with_time(Id::unique(("disp-sel", i)), sel, 0.2);
                    let p = ui.painter();
                    let fold = 26.0;
                    // sudut kanan atas terpotong, seperti ubin GameVisual
                    let pts = vec![r.min, pos2(r.max.x - fold, r.min.y), pos2(r.max.x, r.min.y + fold), r.max, pos2(r.min.x, r.max.y)];
                    p.add(grad_poly(&pts, vgrad(r, mix(mix(TILE_TOP, CARD_HOVER, h), ACT_TOP, a * 0.6), mix(TILE_BOT, ACT_BOT, a * 0.6))));
                    p.add(Shape::closed_line(pts, Stroke::new(if sel { 1.5 } else { 1.0 }, mix(mix(EDGE, Color32::from_gray(80), h), ACCENT_HI, a))));
                    // pratinjau: ramp abu-abu + spektrum dengan kurva preset
                    if let Some(tex) = &icons[i] {
                        let ir = Rect::from_center_size(pos2(r.center().x, r.min.y + 54.0), Vec2::splat(46.0 * (1.0 + 0.05 * h)));
                        p.image(tex.id(), ir, UV, mix(mix(FG_DIM, FG, h), ACCENT_HI, a));
                    }
                    let pv = Rect::from_center_size(pos2(r.center().x, r.max.y - 26.0), vec2(tw - 56.0, 18.0));
                    let dim = if on { 1.0 } else { 0.55 };
                    let curve = |c: [f32; 3]| {
                        let ch = |k: usize| (pr.curve(k, c[k] as f64) as f32 * 255.0 * dim) as u8;
                        Color32::from_rgb(ch(0), ch(1), ch(2))
                    };
                    let top = Rect::from_min_max(pv.min, pos2(pv.max.x, pv.center().y));
                    let bot = Rect::from_min_max(pos2(pv.min.x, pv.center().y), pv.max);
                    p.add(color_grid(top, 24, 1, |u, _| curve([u, u, u])));
                    p.add(color_grid(bot, 24, 1, |u, _| {
                        let c = hsv_to_rgb(u, 0.85, 0.95);
                        curve([c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0])
                    }));
                    p.rect_stroke(pv, 0, Stroke::new(1.0, Color32::from_gray(60)), StrokeKind::Outside);
                    p.text(pos2(r.center().x, r.min.y + 116.0), Align2::CENTER_CENTER, pr.label(), bold(18.0), mix(FG, ACCENT_HI, a * 0.5));
                    let g = p.layout(pr.description().to_string(), FontId::proportional(13.0), FG_DIM, tw - 40.0);
                    let gx = r.center().x - g.size().x / 2.0;
                    p.galley(pos2(gx, r.min.y + 136.0), g, FG_DIM);
                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        pick = Some(i);
                    }
                }
            });
            ui.add_space(gap);
        }
        if let Some(i) = pick {
            crate::config::update(|c| (c.display_on, c.display_preset) = (true, i));
        }
        ui.add_space(6.0);
        ui.label(RichText::new(x("Saturation can't be changed with color curves, so presets only adjust brightness, contrast and color balance.", "Saturasi tidak bisa diubah lewat kurva warna, jadi preset hanya mengatur kecerahan, kontras, dan keseimbangan warna.")).size(12.0).color(FG_MUTED));
    }

    fn sample_battery(&mut self) {
        if self.time - self.batt_at < 5.0 || self.s.battery == 0 {
            return;
        }
        self.batt_at = self.time;
        if self.page == Page::Setting {
            self.batt = crate::battery::read();
        }
        // satu titik per menit, 6 jam terakhir
        if self.batt_hist.back().is_none_or(|&(t, ..)| self.time - t >= 60.0) {
            self.batt_hist.push_back((self.time, self.s.battery, self.s.charging));
            if self.batt_hist.len() > 360 {
                self.batt_hist.pop_front();
            }
        }
    }

    fn battery_monitor(&mut self, ui: &mut Ui) {
        let s = &self.s;
        let Some(b) = self.batt else {
            ui.label(RichText::new(x("Battery details unavailable.", "Detail baterai tidak tersedia.")).size(12.5).color(FG_MUTED));
            return;
        };
        let wh = |mwh: u32| format!("{:.1} Wh", mwh as f32 / 1000.0);
        let hm = |secs: u32| format!("{} {} {} {}", secs / 3600, x("h", "j"), secs / 60 % 60, x("min", "mnt"));
        let status = if b.rate_mw > 0 {
            x("Charging", "Mengisi")
        } else if b.rate_mw < 0 {
            x("Discharging", "Mengosongkan")
        } else if s.charging {
            x("Plugged in, not charging", "Tersambung, tidak mengisi")
        } else {
            x("Idle", "Diam")
        };
        let mut rows: Vec<(&str, String)> = vec![
            (x("Status", "Status"), status.to_string()),
            (x("Power", "Daya"), if b.rate_mw == 0 { "—".into() } else { format!("{:+.1} W", b.rate_mw as f32 / 1000.0) }),
            (
                if b.rate_mw > 0 { x("Time to full", "Waktu sampai penuh") } else { x("Time remaining", "Sisa waktu") },
                b.eta_secs().map(hm).unwrap_or_else(|| "—".into()),
            ),
            (x("Capacity", "Kapasitas"), format!("{} / {}", wh(b.remaining_mwh), wh(b.full_mwh))),
            (x("Design capacity", "Kapasitas desain"), wh(b.design_mwh)),
            (x("Health", "Kesehatan"), b.health().map(|h| format!("{h:.0} %")).unwrap_or_else(|| "—".into())),
            (x("Voltage", "Tegangan"), format!("{:.2} V", b.voltage_mv as f32 / 1000.0)),
        ];
        if b.cycles > 0 {
            rows.push((x("Charge cycles", "Siklus isi"), b.cycles.to_string()));
        }
        egui::Grid::new("batt").num_columns(2).spacing([16.0, 7.0]).show(ui, |ui| {
            for (k, v) in rows {
                ui.label(RichText::new(k).size(13.0).color(FG_DIM));
                ui.label(RichText::new(v).size(13.0).color(FG));
                ui.end_row();
            }
        });
        ui.add_space(10.0);
        ui.label(RichText::new(x("Battery level (since app start)", "Level baterai (sejak aplikasi dibuka)")).size(12.5).color(FG_DIM));
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 90.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(r, 2, Color32::from_rgb(0x07, 0x08, 0x07));
        for f in [0.25, 0.5, 0.75] {
            let y = r.max.y - r.height() * f;
            p.line_segment([pos2(r.min.x, y), pos2(r.max.x, y)], Stroke::new(1.0, Color32::from_gray(28)));
        }
        let span = 6.0 * 3600.0;
        let pt = |t: f64, pct: u8| pos2(r.max.x - ((self.time - t) / span) as f32 * r.width(), r.max.y - r.height() * pct as f32 / 100.0);
        let pts: Vec<_> = self.batt_hist.iter().map(|&(t, pct, ch)| (pt(t, pct), ch)).chain(std::iter::once((pt(self.time, s.battery), s.charging))).collect();
        for w in pts.windows(2) {
            let c = if w[1].1 { OK } else { ACCENT_HI };
            p.line_segment([w[0].0, w[1].0], Stroke::new(2.0, c));
        }
        p.text(r.min + vec2(4.0, 2.0), Align2::LEFT_TOP, "100%", FontId::proportional(9.5), FG_MUTED);
        p.text(pos2(r.min.x + 4.0, r.max.y - 2.0), Align2::LEFT_BOTTOM, x("−6 h", "−6 j"), FontId::proportional(9.5), FG_MUTED);
        p.text(pos2(r.max.x - 4.0, r.max.y - 2.0), Align2::RIGHT_BOTTOM, x("now", "kini"), FontId::proportional(9.5), FG_MUTED);
        ui.add_space(4.0);
        ui.label(RichText::new(x("Green = charging", "Hijau = mengisi")).size(11.0).color(FG_MUTED));
    }

    fn wallpaper_card(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if self.wp_thumbs.is_empty() {
            self.wp_current = crate::wallpaper::current();
            self.wp_style = crate::wallpaper::current_style();
            self.wp_gallery = crate::wallpaper::builtin();
            let mut paths: Vec<_> = self.wp_current.iter().cloned().collect();
            paths.extend(self.wp_gallery.iter().cloned());
            let c = ctx.clone();
            self.wp_thumbs.push(crate::wallpaper::load_thumbs(paths, move || c.request_repaint()));
        }
        // Thumbnail yang sudah jadi → tekstur.
        for th in &self.wp_thumbs {
            for (path, img) in th.lock().unwrap().iter() {
                if let (false, Some((w, h, px))) = (self.wp_tex.contains_key(path), img) {
                    let ci = egui::ColorImage::from_rgba_unmultiplied([*w as usize, *h as usize], px);
                    self.wp_tex.insert(path.clone(), ctx.load_texture(path.to_string_lossy(), ci, egui::TextureOptions::LINEAR));
                }
            }
        }
        let mut apply: Option<std::path::PathBuf> = None;
        // Pratinjau wallpaper aktif + kontrol.
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(192.0, 108.0), Sense::hover());
            match self.wp_current.as_ref().and_then(|p| self.wp_tex.get(p)) {
                Some(t) => {
                    ui.painter().image(t.id(), r, UV, Color32::WHITE);
                }
                None => {
                    ui.painter().rect_filled(r, 2, CARD_HI);
                }
            }
            ui.painter().rect_stroke(r, 2, Stroke::new(1.0, EDGE), StrokeKind::Inside);
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(x("Current wallpaper", "Wallpaper saat ini")).size(13.0).color(FG_DIM));
                let name = self.wp_current.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "—".into());
                ui.label(RichText::new(name).size(14.0).color(FG));
                ui.add_space(6.0);
                let mut st = self.wp_style;
                egui::ComboBox::from_id_salt("wp-style").width(140.0).selected_text(crate::wallpaper::STYLES[st].0).show_ui(ui, |ui| {
                    for (i, (n, ..)) in crate::wallpaper::STYLES.iter().enumerate() {
                        ui.selectable_value(&mut st, i, *n);
                    }
                });
                if st != self.wp_style {
                    self.wp_style = st;
                    apply = self.wp_current.clone();
                }
                ui.add_space(4.0);
                if ghost_button(ui, x("Browse image…", "Pilih gambar…")).clicked() {
                    apply = crate::automation::pick_file("Image (*.jpg;*.jpeg;*.png;*.bmp)\0*.jpg;*.jpeg;*.png;*.bmp\0\0");
                }
            });
        });
        ui.add_space(12.0);
        ui.label(RichText::new(x("Windows wallpapers", "Wallpaper Windows")).size(12.5).color(FG_DIM));
        ui.add_space(4.0);
        let gallery = self.wp_gallery.clone();
        let gap = 6.0;
        let cols = 4;
        let tw = (ui.available_width() - gap * (cols - 1) as f32) / cols as f32;
        for row in gallery.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for path in row {
                    let (r, resp) = ui.allocate_exact_size(vec2(tw, tw * 9.0 / 16.0), Sense::click());
                    let hv = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
                    let p = ui.painter();
                    match self.wp_tex.get(path) {
                        Some(t) => {
                            p.image(t.id(), r, UV, Color32::from_gray((200.0 + 55.0 * hv) as u8));
                        }
                        None => {
                            p.rect_filled(r, 2, CARD_HI);
                        }
                    }
                    let sel = self.wp_current.as_ref() == Some(path);
                    if sel || hv > 0.01 {
                        p.rect_stroke(r, 2, Stroke::new(if sel { 2.0 } else { 1.0 }, if sel { ACCENT_HI } else { FG.gamma_multiply(hv) }), StrokeKind::Inside);
                    }
                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        apply = Some(path.clone());
                    }
                }
            });
            ui.add_space(gap);
        }
        if let Some(path) = apply {
            match crate::wallpaper::set(&path, self.wp_style) {
                Ok(()) => {
                    if !self.wp_tex.contains_key(&path) {
                        let c = ctx.clone();
                        self.wp_thumbs.push(crate::wallpaper::load_thumbs(vec![path.clone()], move || c.request_repaint()));
                    }
                    self.wp_current = Some(path);
                    self.log(x("Wallpaper applied", "Wallpaper diterapkan"), OK);
                }
                Err(e) => self.log(format!("Wallpaper: {e}"), ERR),
            }
        }
    }

    fn page_setting(&mut self, ui: &mut Ui) {
        let s = self.s.clone();
        let ready = self.hw_ready();
        let cfg = crate::config::get();
        let col_w = (ui.available_width() - 16.0) / 2.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            ui.vertical(|ui| {
                ui.set_width(col_w);
                card(ui, Some(t(K::SystemSetting)), |ui| {
                    let mut v = cfg.win_key_lock;
                    if switch_row(ui, t(K::BanWinKey), &mut v, true) {
                        actions::set_win_key_lock(v);
                    }
                    row_sep(ui);
                    let mut v = s.fan_full;
                    if switch_row(ui, t(K::FullFanSpeed), &mut v, ready) {
                        self.hub.send(Cmd::FanFull(v));
                        self.hub.state.lock().unwrap().fan_full = v;
                    }
                    row_sep(ui);
                    let mut v = s.usb_charge;
                    if switch_row(ui, t(K::UsbCharge), &mut v, ready) {
                        self.hub.send(Cmd::UsbCharge(v));
                        self.hub.state.lock().unwrap().usb_charge = v;
                    }
                    row_sep(ui);
                    ui.horizontal(|ui| {
                        ui.set_min_height(36.0);
                        ui.label(RichText::new(t(K::DisplayMode)).size(14.5).color(if ready { FG } else { FG_MUTED }));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let names = ["dGpu only", "Dynamic", "iGpu only"];
                            let cur = s.gpu_mode.clamp(1, 3);
                            let mut sel = cur;
                            ui.add_enabled_ui(ready, |ui| {
                                egui::ComboBox::from_id_salt("gpu-mode").width(150.0).selected_text(names[cur as usize - 1]).show_ui(ui, |ui| {
                                    for (i, n) in names.iter().enumerate() {
                                        ui.selectable_value(&mut sel, i as u32 + 1, *n);
                                    }
                                });
                            });
                            if sel != cur {
                                self.gpu_confirm = Some(sel);
                            }
                        });
                    });
                });
                ui.add_space(16.0);
                card(ui, Some(x("Application", "Aplikasi")), |ui| {
                    let mut v = cfg.auto_start;
                    if switch_row(ui, t(K::AutoRestart), &mut v, true) {
                        if let Err(e) = actions::set_auto_start(v) {
                            self.log(format!("{}: {e}", t(K::AutoRestart)), ERR);
                        }
                    }
                    row_sep(ui);
                    ui.horizontal(|ui| {
                        ui.set_min_height(36.0);
                        ui.label(RichText::new(t(K::Language)).size(14.5).color(FG));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let mut sel = lang::current();
                            egui::ComboBox::from_id_salt("lang").width(150.0).selected_text(lang::name(sel)).show_ui(ui, |ui| {
                                for i in 0..lang::count() {
                                    ui.selectable_value(&mut sel, i, lang::name(i));
                                }
                            });
                            if sel != lang::current() {
                                actions::set_language(&self.hub, sel);
                            }
                        });
                    });
                    // Pengganti penuh: matikan autostart ControlCenter asli.
                    let cc = *self.cc_task.get_or_insert_with(crate::autostart::cc_task_enabled);
                    if cc {
                        row_sep(ui);
                        ui.horizontal(|ui| {
                            ui.set_min_height(36.0);
                            ui.label(RichText::new(x("Original ControlCenter still starts with Windows", "ControlCenter asli masih ikut start Windows")).size(13.0).color(WARN));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ghost_button(ui, x("Disable", "Nonaktifkan")).clicked() {
                                    match crate::autostart::disable_cc_task() {
                                        Ok(()) => self.cc_task = Some(false),
                                        Err(e) => self.log(e, ERR),
                                    }
                                }
                            });
                        });
                    }
                });
                ui.add_space(16.0);
                card(ui, Some(x("Wallpaper", "Wallpaper")), |ui| self.wallpaper_card(ui));
            });
            ui.vertical(|ui| {
                ui.set_width(col_w);
                let ctx = ui.ctx().clone();
                card(ui, Some(x("Battery", "Baterai")), |ui| {
                    ui.horizontal(|ui| {
                        let icon = if s.charging { "bolt" } else { "battery_frame" };
                        if let Some(tex) = self.tex(&ctx, icon) {
                            ui.add(egui::Image::new(&tex).fit_to_exact_size(vec2(56.0, 56.0)));
                        }
                        ui.vertical(|ui| {
                            ui.label(RichText::new(format!("{}%", s.battery)).font(bold(30.0)).color(FG));
                            ui.label(
                                RichText::new(if s.charging { x("Plugged in", "Tersambung charger") } else { x("On battery", "Memakai baterai") })
                                    .color(FG_DIM),
                            );
                        });
                    });
                    ui.add_space(4.0);
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
                    let f = ctx.animate_value_with_time(Id::unique("bat"), s.battery as f32 / 100.0, 0.6);
                    if s.battery <= 20 {
                        mini_bar(ui.painter(), r, f);
                    } else {
                        ui.painter().rect_filled(r, 2, CARD_HI);
                        let fr = Rect::from_min_size(r.min, vec2(r.width() * f, r.height()));
                        ui.painter().add(grad_poly(&chamfer(fr, 0.0), hgrad(fr, Color32::from_rgb(0x1a, 0x8a, 0x63), OK)));
                    }
                    ui.add_space(12.0);
                    self.battery_monitor(ui);
                });
                ui.add_space(16.0);
                card(ui, Some(x("Device", "Perangkat")), |ui| {
                    let rows = [
                        ("CPU", s.info.cpu_name.clone()),
                        ("GPU", s.info.gpu_name.clone()),
                        (x("Memory", "Memori"), s.info.mem_name.clone()),
                        ("SSD", s.info.disk_name.clone()),
                        ("EC", s.ec_version.clone()),
                    ];
                    egui::Grid::new("dev").num_columns(2).spacing([16.0, 9.0]).show(ui, |ui| {
                        for (k, v) in rows {
                            ui.label(RichText::new(k).color(FG_DIM));
                            ui.label(RichText::new(if v.is_empty() { "—".into() } else { v }).color(FG));
                            ui.end_row();
                        }
                    });
                });
            });
        });
    }

    fn gpu_modal(&mut self, ctx: &egui::Context) {
        let Some(mode) = self.gpu_confirm else { return };
        let mut result = None;
        let m = egui::Modal::new(Id::unique("gpu-confirm")).show(ctx, |ui| {
            ui.set_width(380.0);
            section_title(ui, t(K::Tips));
            ui.label(RichText::new(t(K::ResetTips)).color(FG));
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if accent_button(ui, t(K::OK), vec2(110.0, 32.0)).clicked() {
                    result = Some(true);
                }
                if ghost_button(ui, t(K::Cancel)).clicked() {
                    result = Some(false);
                }
            });
        });
        if m.should_close() && result.is_none() {
            result = Some(false);
        }
        if let Some(ok) = result {
            self.gpu_confirm = None;
            if ok {
                self.hub.send(Cmd::GpuMode(mode as u8));
                // Beri waktu EC menulis, lalu restart seperti aslinya.
                std::thread::spawn(|| {
                    std::thread::sleep(std::time::Duration::from_millis(800));
                    let _ = std::process::Command::new("shutdown").args(["/r", "/t", "2"]).spawn();
                });
            }
        }
    }

    // ---------------------------------------------------- color picker

    fn open_picker(&mut self, target: PickTarget, initial: Rgb) {
        let (h, sat, v) = rgb_to_hsv(initial);
        // Live preview hanya masuk akal untuk warna yang sedang dipakai hardware.
        let live = matches!(target, PickTarget::Main | PickTarget::Back(_));
        self.picker = Some(Picker { target, color: c32(initial), hex: hex(initial).to_uppercase(), initial, hsv: [h, sat, v], tab: 0, live, dirty: false });
    }

    /// Terapkan warna ke target picker (dipakai saat OK & live preview).
    fn apply_pick(&mut self, target: PickTarget, c: Rgb, commit: bool) {
        match target {
            PickTarget::Main => self.set_color(c),
            PickTarget::Back(second) => self.set_back_color(second, c),
            PickTarget::AddPalette if commit => {
                self.palette.push(c);
                self.refresh_palette();
            }
            PickTarget::EditPalette(i) if commit => {
                if i < self.palette.len() {
                    self.palette[i] = c;
                    if i == 0 && self.mode.uses_palette() {
                        self.color = c;
                    }
                    self.refresh_palette();
                }
            }
            _ => {}
        }
    }

    fn picker_modal(&mut self, ctx: &egui::Context) {
        if self.picker.is_none() {
            return;
        }
        let recent = crate::config::get().recent_colors;
        let pk = self.picker.as_mut().unwrap();
        let mut result: Option<bool> = None;
        let mut changed = false;
        let modal = egui::Modal::new(Id::unique("color-picker")).frame(egui::Frame::new().fill(PANEL_TOP).inner_margin(Margin::same(22)).stroke(Stroke::new(1.0, EDGE))).show(ctx, |ui| {
            ui.set_width(560.0);
            section_title(ui, t(K::Color));
            ui.horizontal_top(|ui| {
                // ---- kiri: area SV + hue
                ui.vertical(|ui| {
                    let (rect, resp) = ui.allocate_exact_size(vec2(300.0, 220.0), Sense::click_and_drag());
                    let [h, sat, v] = pk.hsv;
                    let p = ui.painter();
                    p.add(color_grid(rect, 16, 12, |u, w| c32(hsv_to_rgb(h, u, 1.0 - w))));
                    p.rect_stroke(rect, 0, Stroke::new(1.0, Color32::from_white_alpha(30)), StrokeKind::Outside);
                    if let Some(pos) = resp.interact_pointer_pos() {
                        if resp.dragged() || resp.clicked() {
                            let u = ((pos.x - rect.min.x) / rect.width()).clamp(0.0, 1.0);
                            let w = ((pos.y - rect.min.y) / rect.height()).clamp(0.0, 1.0);
                            pk.set_hsv([h, u, 1.0 - w]);
                            changed = true;
                        }
                    }
                    let hp = pos2(rect.min.x + rect.width() * pk.hsv[1], rect.min.y + rect.height() * (1.0 - pk.hsv[2]));
                    picker_handle(ui.painter(), hp, pk.color, 8.0);
                    let resp = resp.on_hover_cursor(CursorIcon::Crosshair);
                    let _ = (sat, v, resp);
                    ui.add_space(12.0);
                    // hue
                    let (hr, hresp) = ui.allocate_exact_size(vec2(300.0, 14.0), Sense::click_and_drag());
                    ui.painter().add(color_grid(hr, 36, 1, |u, _| c32(hsv_to_rgb(u, 1.0, 1.0))));
                    if let Some(pos) = hresp.interact_pointer_pos() {
                        if hresp.dragged() || hresp.clicked() {
                            let u = ((pos.x - hr.min.x) / hr.width()).clamp(0.0, 0.9999);
                            pk.set_hsv([u, pk.hsv[1], pk.hsv[2]]);
                            changed = true;
                        }
                    }
                    picker_handle(ui.painter(), pos2(hr.min.x + hr.width() * pk.hsv[0], hr.center().y), c32(hsv_to_rgb(pk.hsv[0], 1.0, 1.0)), 7.0);
                });
                ui.add_space(18.0);
                // ---- kanan: pratinjau, hex, tab, slider
                ui.vertical(|ui| {
                    ui.set_width(230.0);
                    // sebelum | sesudah
                    let (pr, presp) = ui.allocate_exact_size(vec2(230.0, 54.0), Sense::click());
                    let half = pr.width() / 2.0;
                    let before = Rect::from_min_size(pr.min, vec2(half, pr.height()));
                    let after = Rect::from_min_max(pos2(pr.min.x + half, pr.min.y), pr.max);
                    let p = ui.painter();
                    p.rect_filled(before, 0, c32(pk.initial));
                    p.rect_filled(after, 0, pk.color);
                    p.rect_stroke(pr, 0, Stroke::new(1.0, Color32::from_white_alpha(35)), StrokeKind::Outside);
                    p.text(before.left_bottom() + vec2(6.0, -5.0), Align2::LEFT_BOTTOM, x("Before", "Sebelum"), FontId::proportional(10.5), text_on(c32(pk.initial)).gamma_multiply(0.8));
                    p.text(after.right_bottom() + vec2(-6.0, -5.0), Align2::RIGHT_BOTTOM, x("New", "Baru"), FontId::proportional(10.5), text_on(pk.color).gamma_multiply(0.8));
                    if presp.clicked() && presp.interact_pointer_pos().is_some_and(|p| before.contains(p)) {
                        let init = pk.initial;
                        pk.set_rgb(init);
                        changed = true;
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("HEX").font(bold(12.0)).color(FG_DIM));
                        ui.label(RichText::new("#").color(FG_MUTED));
                        let mut body = pk.hex.trim_start_matches('#').to_string();
                        let r = ui.add(egui::TextEdit::singleline(&mut body).desired_width(80.0).char_limit(6).font(egui::TextStyle::Monospace));
                        if r.changed() {
                            pk.hex = body.to_uppercase();
                            if let Some(c) = parse_hex(&pk.hex) {
                                let keep = pk.hex.clone();
                                pk.set_rgb(c);
                                pk.hex = keep;
                                changed = true;
                            }
                        }
                        if ghost_button(ui, x("Copy", "Salin")).clicked() {
                            ui.ctx().copy_text(format!("#{}", pk.hex));
                        }
                    });
                    ui.add_space(10.0);
                    if let Some(tab) = tile_row(ui, &[(0u8, "RGB"), (1u8, "HSV")], pk.tab, 28.0) {
                        pk.tab = tab;
                    }
                    ui.add_space(8.0);
                    if pk.tab == 0 {
                        let rgb = to_rgb(pk.color);
                        let mut v = rgb.map(|c| c as f32 / 255.0);
                        let mut ch = false;
                        ch |= channel_slider(ui, "R", &mut v[0], 255.0, "", |u| Color32::from_rgb((u * 255.0) as u8, rgb[1], rgb[2]));
                        ch |= channel_slider(ui, "G", &mut v[1], 255.0, "", |u| Color32::from_rgb(rgb[0], (u * 255.0) as u8, rgb[2]));
                        ch |= channel_slider(ui, "B", &mut v[2], 255.0, "", |u| Color32::from_rgb(rgb[0], rgb[1], (u * 255.0) as u8));
                        if ch {
                            pk.set_rgb(v.map(|c| (c * 255.0).round() as u8));
                            changed = true;
                        }
                    } else {
                        let [h, sat, val] = pk.hsv;
                        let mut v = pk.hsv;
                        let mut ch = false;
                        ch |= channel_slider(ui, "H", &mut v[0], 360.0, "°", |u| c32(hsv_to_rgb(u, 1.0, 1.0)));
                        ch |= channel_slider(ui, "S", &mut v[1], 100.0, "%", |u| c32(hsv_to_rgb(h, u, val.max(0.25))));
                        ch |= channel_slider(ui, "V", &mut v[2], 100.0, "%", |u| c32(hsv_to_rgb(h, sat, u)));
                        if ch {
                            pk.set_hsv([v[0].min(0.9999), v[1], v[2]]);
                            changed = true;
                        }
                    }
                });
            });
            ui.add_space(14.0);
            // ---- preset & riwayat
            let mut pick_row = |ui: &mut Ui, title: &str, colors: &[Rgb]| {
                ui.label(RichText::new(title).size(11.5).color(FG_MUTED));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for &c in colors {
                        if swatch(ui, c32(c), 24.0, to_rgb(pk.color) == c, None).on_hover_text(format!("#{}", hex(c).to_uppercase())).clicked() {
                            pk.set_rgb(c);
                            changed = true;
                        }
                    }
                });
            };
            pick_row(ui, x("Presets", "Preset"), &PICKER_PRESETS);
            if !recent.is_empty() {
                ui.add_space(6.0);
                pick_row(ui, x("Recent", "Terakhir"), &recent);
            }
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                let can_live = matches!(pk.target, PickTarget::Main | PickTarget::Back(_));
                if can_live {
                    if switch(ui, &mut pk.live, true) && pk.live {
                        changed = true;
                    }
                    ui.label(RichText::new(x("Live preview on device", "Pratinjau langsung di perangkat")).size(12.5).color(FG_DIM));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ghost_button(ui, t(K::Cancel)).clicked() {
                        result = Some(false);
                    }
                    if accent_button(ui, t(K::OK), vec2(110.0, 32.0)).clicked() {
                        result = Some(true);
                    }
                });
            });
        });
        if modal.should_close() && result.is_none() {
            result = Some(false);
        }
        let pk = self.picker.as_mut().unwrap();
        let (target, color, initial, live) = (pk.target, to_rgb(pk.color), pk.initial, pk.live);
        if changed && live && result.is_none() {
            pk.dirty = true;
            self.apply_pick(target, color, false);
        }
        if let Some(apply) = result {
            let pk = self.picker.take().unwrap();
            if apply {
                self.apply_pick(target, color, true);
                crate::config::update(|c| {
                    c.recent_colors.retain(|&r| r != color);
                    c.recent_colors.insert(0, color);
                    c.recent_colors.truncate(14);
                });
            } else if pk.dirty {
                self.apply_pick(target, initial, false);
            }
        }
    }

    /// Title bar sendiri (jendela tanpa dekorasi Windows): ikon + judul, area
    /// seret, dan tombol minimize / maximize / close menyatu dengan tema.
    fn title_bar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let r = ui.max_rect();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let bw = 46.0;
        let drag = Rect::from_min_max(r.min, pos2(r.max.x - bw * 3.0, r.max.y));
        let resp = ui.interact(drag, Id::unique("titlebar-drag"), Sense::click_and_drag());
        if resp.double_clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        } else if resp.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if let Some(icon) = self.tex(&ctx, "favicon_png") {
            ui.painter().image(icon.id(), Rect::from_center_size(pos2(r.min.x + 22.0, r.center().y), Vec2::splat(16.0)), UV, Color32::WHITE);
        }
        ui.painter().text(pos2(r.min.x + 40.0, r.center().y), Align2::LEFT_CENTER, crate::APP_TITLE, FontId::proportional(12.5), FG_DIM);
        // Tombol (kanan ke kiri): close, maximize/restore, minimize.
        for (i, kind) in [2u8, 1, 0].into_iter().enumerate() {
            let br = Rect::from_min_size(pos2(r.max.x - bw * (i + 1) as f32, r.min.y), vec2(bw, r.height()));
            let b = ui.interact(br, Id::unique(("winbtn", kind)), Sense::click());
            let h = ctx.animate_bool_with_time(b.id, b.hovered(), 0.12);
            let p = ui.painter();
            if h > 0.01 {
                let fill = if kind == 2 { Color32::from_rgb(0xe8, 0x11, 0x23) } else { Color32::from_white_alpha(22) };
                p.rect_filled(br, 0, fill.gamma_multiply(h));
            }
            let c = br.center();
            let st = Stroke::new(1.0, mix(FG_DIM, FG, h));
            match kind {
                0 => {
                    p.line_segment([c + vec2(-5.0, 0.5), c + vec2(5.0, 0.5)], st);
                }
                1 if maximized => {
                    p.rect_stroke(Rect::from_center_size(c + vec2(-1.5, 1.5), Vec2::splat(8.0)), 0, st, StrokeKind::Inside);
                    p.add(Shape::line(vec![c + vec2(-3.5, -2.5), c + vec2(-3.5, -5.5), c + vec2(5.5, -5.5), c + vec2(5.5, 3.5), c + vec2(2.5, 3.5)], st));
                }
                1 => {
                    p.rect_stroke(Rect::from_center_size(c, Vec2::splat(10.0)), 0, st, StrokeKind::Inside);
                }
                _ => {
                    p.line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], st);
                    p.line_segment([c + vec2(5.0, -5.0), c + vec2(-5.0, 5.0)], st);
                }
            }
            if b.clicked() {
                match kind {
                    0 => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                    1 => ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized)),
                    _ => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                }
            }
        }
    }

    /// Ubah ukuran dari tepi jendela (karena tanpa bingkai Windows).
    fn window_resize(&self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)) {
            return;
        }
        let full = ctx.content_rect();
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
        let m = 5.0;
        let (w, e, n, s) = (pos.x - full.min.x < m, full.max.x - pos.x < m, pos.y - full.min.y < m, full.max.y - pos.y < m);
        use egui::viewport::ResizeDirection as D;
        let dir = match (n, s, w, e) {
            (true, _, true, _) => Some((D::NorthWest, CursorIcon::ResizeNwSe)),
            (true, _, _, true) => Some((D::NorthEast, CursorIcon::ResizeNeSw)),
            (_, true, true, _) => Some((D::SouthWest, CursorIcon::ResizeNeSw)),
            (_, true, _, true) => Some((D::SouthEast, CursorIcon::ResizeNwSe)),
            (true, ..) => Some((D::North, CursorIcon::ResizeVertical)),
            (_, true, ..) => Some((D::South, CursorIcon::ResizeVertical)),
            (_, _, true, _) => Some((D::West, CursorIcon::ResizeHorizontal)),
            (_, _, _, true) => Some((D::East, CursorIcon::ResizeHorizontal)),
            _ => None,
        };
        if let Some((d, cur)) = dir {
            ctx.set_cursor_icon(cur);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(d));
            }
        }
    }

    fn draw_splash(&mut self, ctx: &egui::Context, e: f32) {
        let full = ctx.content_rect();
        // Tahan klik di bawah overlay selama animasi.
        egui::Area::new(Id::unique("splash-block")).order(egui::Order::Foreground).fixed_pos(full.min).show(ctx, |ui| {
            ui.allocate_rect(Rect::from_min_size(Pos2::ZERO, full.size()), Sense::click_and_drag());
        });
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("splash")));
        let len = SPLASH_LEN as f32;
        let ph = |t0: f32, dur: f32| ease_out(((e - t0) / dur).clamp(0.0, 1.0));
        let c = full.center();

        // Penutup: layar terbelah (shutter) atas & bawah, membuka UI.
        let open = ph(len - 0.5, 0.5);
        let gap = open * full.height() / 2.0;
        let fade = 1.0 - ph(len - 0.55, 0.3); // isi memudar sebelum shutter terbuka
        let top_half = Rect::from_min_max(full.min, pos2(full.max.x, c.y - gap));
        let bot_half = Rect::from_min_max(pos2(full.min.x, c.y + gap), full.max);
        for h in [top_half, bot_half] {
            if h.height() > 0.5 {
                p.rect_filled(h, 0, BG);
            }
        }
        // Tepi shutter: garis gradien hijau tipis.
        if open > 0.0 && open < 1.0 {
            for y in [top_half.max.y, bot_half.min.y] {
                let l = Rect::from_min_max(pos2(full.min.x, y - 1.0), pos2(full.max.x, y + 1.0));
                p.add(grad_poly(&chamfer(l, 0.0), hgrad(l, ACCENT_DEEP.gamma_multiply(1.0 - open), ACCENT_HI.gamma_multiply(1.0 - open))));
            }
        }
        if fade <= 0.0 {
            return;
        }
        let a = fade;

        // Grid diagonal samar yang bergeser pelan.
        let drift = e * 18.0;
        let grid = ph(0.0, 0.6) * a;
        let mut gx = full.min.x - full.height() + (drift % 46.0);
        while gx < full.max.x {
            p.line_segment([pos2(gx, full.max.y), pos2(gx + full.height() * 0.6, full.min.y)], Stroke::new(1.0, Color32::from_white_alpha((4.0 * grid) as u8)));
            gx += 46.0;
        }

        // Garis horizon: memanjang dari tengah ke kedua sisi.
        let hz = ph(0.05, 0.7);
        let half_w = full.width() * 0.36 * hz;
        let hy = c.y + 40.0;
        for (x0, x1, c0, c1) in [(c.x - half_w, c.x, Color32::TRANSPARENT, ACCENT_HI), (c.x, c.x + half_w, ACCENT_HI, Color32::TRANSPARENT)] {
            let l = Rect::from_min_max(pos2(x0, hy), pos2(x1, hy + 1.0));
            if l.width() > 1.0 {
                p.add(grad_poly(&chamfer(l, 0.0), hgrad(l, c0.gamma_multiply(a * 0.8), c1.gamma_multiply(a * 0.8))));
            }
        }

        // Kelompok logo + judul diletakkan tepat di tengah.
        let title = t(K::Central).to_uppercase();
        let font = bold(34.0);
        let title_w = p.layout_no_wrap(title.clone(), font.clone(), FG).size().x;
        let group_w = 90.0 + 18.0 + title_w;
        let lx = c.x - group_w / 2.0;
        // Logo: 4 garis miring jatuh berurutan.
        let h = 44.0;
        for i in 0..4 {
            let d = ph(0.2 + 0.08 * i as f32, 0.45);
            if d <= 0.0 {
                continue;
            }
            let x0 = lx + i as f32 * 20.0;
            let (top, bot) = (c.y - h / 2.0 - 4.0 - (1.0 - d) * 26.0, c.y + h / 2.0 - 4.0 - (1.0 - d) * 26.0);
            let pts = vec![pos2(x0 + 18.0, top), pos2(x0 + 30.0, top), pos2(x0 + 12.0, bot), pos2(x0, bot)];
            let col = mix(ACCENT_HI, ACCENT_DEEP, i as f32 / 3.0).gamma_multiply(d * a);
            p.add(grad_poly(&pts, vgrad(Rect::from_min_max(pos2(x0, top), pos2(x0 + 30.0, bot)), col, col.gamma_multiply(0.7))));
        }

        // Judul: huruf demi huruf (geser naik + muncul).
        let mut tx = lx + 108.0;
        for (i, ch) in title.chars().enumerate() {
            let d = ph(0.45 + 0.035 * i as f32, 0.35);
            let g = p.layout_no_wrap(ch.to_string(), font.clone(), FG);
            let w = g.size().x;
            if d > 0.0 {
                p.galley(pos2(tx, c.y - 26.0 + (1.0 - d) * 12.0), g, FG.gamma_multiply(d * a));
            }
            tx += w;
        }
        // Subjudul dengan efek tracking (jarak huruf menyempit).
        let st = ph(0.95, 0.6);
        let sub = "INFINIX GT  ·  GAMING CENTER";
        let spacing = 2.0 + (1.0 - st) * 8.0;
        let mut sx = lx + 110.0;
        for ch in sub.chars() {
            let g = p.layout_no_wrap(ch.to_string(), FontId::proportional(12.0), ACCENT_HI);
            let w = g.size().x;
            p.galley(pos2(sx, c.y + 16.0), g, ACCENT_HI.gamma_multiply(st * a * 0.9));
            sx += w + spacing;
        }

        // Loading bar + teks status.
        let lb = ph(0.35, len - 0.9);
        let bar = Rect::from_min_size(pos2(lx, c.y + 74.0), vec2(group_w, 2.0));
        p.rect_filled(bar, 0, Color32::from_gray(28).gamma_multiply(a));
        if lb > 0.0 {
            let f = Rect::from_min_size(bar.min, vec2(bar.width() * lb, 2.0));
            p.add(grad_poly(&chamfer(f, 0.0), hgrad(bar, BAR_PURPLE.gamma_multiply(a), BAR_RED.gamma_multiply(a))));
            // kilatan kecil di ujung bar
            p.rect_filled(Rect::from_center_size(f.right_center(), vec2(2.0, 8.0)), 0, ACCENT_HI.gamma_multiply(a));
        }
        let steps = [x("Initializing", "Menyiapkan"), x("Loading lighting", "Memuat pencahayaan"), x("Reading sensors", "Membaca sensor"), x("Ready", "Siap")];
        let si = ((lb * 3.0).floor() as usize).min(3);
        p.text(pos2(bar.min.x, bar.max.y + 14.0), Align2::LEFT_CENTER, steps[si], FontId::proportional(11.0), FG_MUTED.gamma_multiply(a));
        p.text(pos2(bar.max.x, bar.max.y + 14.0), Align2::RIGHT_CENTER, format!("{}%", (lb * 100.0).round() as u32), FontId::proportional(11.0), FG_MUTED.gamma_multiply(a));
    }

    /// Hanya pesan error yang ditampilkan (toast 5 detik, kanan bawah).
    fn error_toast(&self, ctx: &egui::Context) {
        let age = self.time - self.status_at;
        if self.status.0.is_empty() || self.status.1 != ERR || age > 5.0 {
            return;
        }
        let a = ease_out((age / 0.25) as f32).min(ease_out(((5.0 - age) / 0.4) as f32));
        let full = ctx.content_rect();
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("toast")));
        let g = p.layout(self.status.0.clone(), FontId::proportional(12.5), FG, 420.0);
        let r = Rect::from_min_size(pos2(full.max.x - g.size().x - 60.0, full.max.y - g.size().y - 40.0 + (1.0 - a) * 12.0), g.size() + vec2(36.0, 20.0));
        let pts = chamfer(r, 8.0);
        p.add(grad_poly(&pts, vgrad(r, PANEL_TOP.gamma_multiply(a), PANEL_BOT.gamma_multiply(a))));
        p.add(Shape::closed_line(pts, Stroke::new(1.0, ERR.gamma_multiply(a))));
        p.rect_filled(Rect::from_min_size(r.min + vec2(0.0, 8.0), vec2(3.0, r.height() - 8.0)), 0, ERR.gamma_multiply(a));
        p.galley(r.min + vec2(20.0, 10.0), g, FG.gamma_multiply(a));
        ctx.request_repaint();
    }
}

/// Baris di kuadran System Usage.
enum URow<'a> {
    /// Label, nilai, isi bar (0..1).
    Bar(&'a str, String, f32),
    Text(&'a str, String),
}

const BAR_PURPLE: Color32 = Color32::from_rgb(0x14, 0xa8, 0x64);
const BAR_RED: Color32 = Color32::from_rgb(0xc6, 0xf4, 0x32);

/// Garis miring merah "\\\\" penanda judul ala Armoury Crate; kembalikan lebarnya.
fn stripes(p: &Painter, left_center: Pos2, n: usize, h: f32, c0: Color32, c1: Color32) -> f32 {
    let (th, slant, step) = (h * 0.32, h * 0.55, h * 0.48);
    for i in 0..n {
        let x0 = left_center.x + step * i as f32;
        let (top, bot) = (left_center.y - h / 2.0, left_center.y + h / 2.0);
        let pts = vec![pos2(x0, top), pos2(x0 + th, top), pos2(x0 + th + slant, bot), pos2(x0 + slant, bot)];
        p.add(Shape::convex_polygon(pts, mix(c0, c1, i as f32 / (n.max(2) - 1) as f32), Stroke::NONE));
    }
    step * (n - 1) as f32 + th + slant
}

/// Panel gelap opak dengan semburat hijau di kanan-bawah (seperti Home Armoury).
/// Ikon bookmark (favorit): terisi atau garis.
fn bookmark(p: &Painter, r: Rect, filled: bool, c: Color32) {
    let pts = vec![r.left_top(), r.right_top(), r.right_bottom(), pos2(r.center().x, r.max.y - r.height() * 0.3), r.left_bottom()];
    if filled {
        p.add(Shape::convex_polygon(vec![r.left_top(), r.right_top(), r.right_bottom(), pos2(r.center().x, r.max.y - r.height() * 0.3)], c, Stroke::NONE));
        p.add(Shape::convex_polygon(vec![r.left_top(), pos2(r.center().x, r.max.y - r.height() * 0.3), r.left_bottom()], c, Stroke::NONE));
    }
    p.add(Shape::closed_line(pts, Stroke::new(1.6, c)));
}

fn soft_panel(r: Rect) -> Vec<Shape> {
    let pts = chamfer(r, 0.0);
    let base = vgrad(r, PANEL_TOP, PANEL_BOT);
    let fill = move |p: Pos2| {
        let d = ((p.x - r.min.x) / r.width() * 0.6 + (p.y - r.min.y) / r.height() * 0.6).min(1.0);
        over(base(p), ACT_TOP.gamma_multiply(0.45 * d * d))
    };
    vec![grad_poly(&pts, fill), Shape::closed_line(pts, Stroke::new(1.0, EDGE))]
}

/// Potong label dengan "…" bila label + nilai tidak muat di lebar `w`.
fn fit_label(p: &Painter, label: &str, value: &str, fs: f32, w: f32) -> String {
    let width = |t: &str| p.layout_no_wrap(t.to_string(), FontId::proportional(fs), FG).size().x;
    let room = w - width(value) - 10.0;
    if width(label) <= room {
        return label.to_string();
    }
    let mut chars: Vec<char> = label.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let t: String = chars.iter().collect::<String>() + "…";
        if width(&t) <= room {
            return t;
        }
    }
    String::new()
}

/// Satu kuadran System Usage: judul besar, garis miring abu, baris data.
/// Tinggi isi kuadran pada skala 1 (judul + baris); dasar perhitungan skala.
fn quad_height(rows: &[URow<'_>]) -> f32 {
    46.0 + rows.iter().map(|r| if matches!(r, URow::Bar(..)) { 42.0 } else { 21.0 }).sum::<f32>()
}

/// `k` = skala bersama semua kuadran; `gap` = ruang sisa yang dibagi ke tiap baris.
fn usage_quad(p: &Painter, q: Rect, title: &str, rows: &[URow<'_>], k: f32, gap: f32) {
    let fs = (14.0 * k).max(10.5);
    p.text(pos2(q.min.x, q.min.y + 34.0 * k), Align2::LEFT_BOTTOM, title, FontId::proportional(31.0 * k), FG);
    let sh = 13.0 * k;
    stripes(p, pos2(q.max.x - 2.31 * sh, q.min.y + 34.0 * k - sh * 0.7), 4, sh, Color32::from_gray(150), Color32::from_gray(90));
    let mut y = q.min.y + 46.0 * k;
    for row in rows {
        if y + fs > q.max.y + 1.0 {
            break;
        }
        match row {
            URow::Bar(label, value, frac) => {
                let label = &fit_label(p, label, value, fs, q.width());
                p.text(pos2(q.min.x, y), Align2::LEFT_TOP, label, FontId::proportional(fs), FG_DIM);
                p.text(pos2(q.max.x, y), Align2::RIGHT_TOP, value, FontId::proportional(fs), FG);
                // teks, jeda, bar duduk di atas garis (tanpa menyentuh huruf berekor)
                let line_y = y + fs + 13.0 * k;
                p.line_segment([pos2(q.min.x, line_y), pos2(q.max.x, line_y)], Stroke::new(1.0, Color32::from_gray(75)));
                let f = frac.clamp(0.0, 1.0);
                if f > 0.002 {
                    // Bar tebal di atas garis dasar, ujung kanan miring 60° ke kiri (gaya Armoury).
                    let h = (4.0 * k).max(3.5);
                    let (x0, x1) = (q.min.x, q.min.x + q.width() * f);
                    let off = (h / 60f32.to_radians().tan()).min(x1 - x0);
                    let pts = [pos2(x0, line_y - h), pos2(x1 - off, line_y - h), pos2(x1, line_y), pos2(x0, line_y)];
                    p.add(grad_poly(&pts, hgrad(Rect::from_min_size(pos2(x0, line_y - h), vec2(q.width(), h)), BAR_PURPLE, BAR_RED)));
                }
                y += fs + 13.0 * k + 15.0 * k + gap;
            }
            URow::Text(label, value) => {
                let label = &fit_label(p, label, value, fs, q.width());
                p.text(pos2(q.min.x, y), Align2::LEFT_TOP, label, FontId::proportional(fs), FG_DIM);
                p.text(pos2(q.max.x, y), Align2::RIGHT_TOP, value, FontId::proportional(fs), FG);
                y += fs + 7.0 * k + gap * 0.5;
            }
        }
    }
}

/// Judul bagian gaya Armoury: garis miring aksen + teks.
fn section_head(p: &Painter, at: Pos2, title: &str) {
    let w = stripes(p, pos2(at.x, at.y), 4, 13.0, ACCENT_HI, ACCENT_DEEP);
    p.text(pos2(at.x + w + 12.0, at.y), Align2::LEFT_CENTER, title, bold(15.5), FG);
}

/// Strip warna di bawah `back_light.png` (bagian celah bar transparan).
fn draw_bar(p: &Painter, tex: &TextureHandle, r: Rect, u: (f32, f32), v: (f32, f32), segs: &[(f32, f32, Color32)], dim: f32) {
    let strip = Rect::from_min_max(pos2(r.min.x + r.width() * u.0, r.min.y + r.height() * v.0), pos2(r.min.x + r.width() * u.1, r.min.y + r.height() * v.1));
    let seg_rect = |a: f32, b: f32| Rect::from_min_max(pos2(strip.min.x + strip.width() * a.clamp(0.0, 1.0), strip.min.y), pos2(strip.min.x + strip.width() * b.clamp(0.0, 1.0), strip.max.y));
    for &(a, b, c) in segs {
        let sr = seg_rect(a, b);
        if sr.width() > 0.1 {
            p.rect_filled(sr, 0, c.gamma_multiply(dim.max(0.3)));
        }
    }
    p.image(tex.id(), r, UV, Color32::from_gray((140.0 + 115.0 * dim) as u8));
}

fn section_title_inline(ui: &mut Ui, title: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(10.0, 15.0), Sense::hover());
    let pts = vec![pos2(r.min.x + 5.0, r.min.y), pos2(r.max.x, r.min.y), pos2(r.max.x - 5.0, r.max.y), pos2(r.min.x, r.max.y)];
    ui.painter().add(grad_poly(&pts, vgrad(r, ACCENT_HI, ACCENT_DEEP)));
    ui.add_space(2.0);
    ui.label(RichText::new(title.to_uppercase()).font(bold(14.0)).color(FG));
}

fn key_cap(ui: &mut Ui, text: &str) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), bold(11.0), FG_DIM);
    let (r, _) = ui.allocate_exact_size(galley.size() + vec2(14.0, 8.0), Sense::hover());
    paint_tile(ui.painter(), r, 0.0, 0.0, 4.0);
    ui.painter().galley(r.center() - galley.size() / 2.0, galley, FG_DIM);
}

fn chip(ui: &mut Ui, text: &str, color: Color32) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(12.5), FG);
    let (r, _) = ui.allocate_exact_size(vec2(galley.size().x + 36.0, 30.0), Sense::hover());
    let p = ui.painter();
    let pts = chamfer(r, 8.0);
    p.add(grad_poly(&pts, vgrad(r, TILE_TOP, TILE_BOT)));
    p.add(grad_poly(&pts, hgrad(r, color.gamma_multiply(0.14), Color32::TRANSPARENT)));
    p.add(Shape::closed_line(pts, Stroke::new(1.0, EDGE)));
    let dot = pos2(r.min.x + 14.0, r.center().y);
    p.circle_filled(dot, 3.5, color);
    p.galley(pos2(r.min.x + 24.0, r.center().y - galley.size().y / 2.0), galley, FG);
    ui.add_space(4.0);
}

fn banner(ui: &mut Ui, color: Color32, add: impl FnOnce(&mut Ui)) {
    let idx = ui.painter().add(Shape::Noop);
    let r = egui::Frame::new().inner_margin(Margin { left: 18, right: 14, top: 10, bottom: 10 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(add);
    });
    let rect = r.response.rect;
    let pts = chamfer(rect, 10.0);
    ui.painter().set(
        idx,
        Shape::Vec(vec![
            grad_poly(&pts, vgrad(rect, PANEL_TOP, PANEL_BOT)),
            grad_poly(&pts, hgrad(rect, color.gamma_multiply(0.22), Color32::TRANSPARENT)),
            Shape::closed_line(pts, Stroke::new(1.0, color.gamma_multiply(0.7))),
            Shape::line_segment([pos2(rect.min.x + 1.0, rect.min.y + 10.0), pos2(rect.min.x + 1.0, rect.max.y)], Stroke::new(3.0, color)),
        ]),
    );
    ui.add_space(14.0);
}

fn relaunch_elevated() {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let exe = std::env::current_exe().unwrap_or_default();
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    unsafe {
        ShellExecuteW(std::ptr::null_mut(), w("runas").as_ptr(), w(&exe.to_string_lossy()).as_ptr(), std::ptr::null(), std::ptr::null(), 1);
    }
    crate::tray::exit_app();
}

impl eframe::App for App {
    /// Framebuffer harus opak: jendela tanpa bingkai dikomposisi DWM memakai
    /// alpha, sehingga piksel semi-transparan menampilkan desktop di belakangnya.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 1.0]
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.hub.quit.load(Ordering::Relaxed) && self.has_tray {
            // Window_Closing asli: sembunyikan ke tray.
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        let now = ctx.input(|i| i.time);
        self.dt = ((now - self.time) as f32).clamp(0.0, 0.1);
        self.time = now;
        self.poll_status();
        self.s = self.hub.state.lock().unwrap().clone();
        self.sync_from_ec();
        self.run_automation();
        self.sync_display();
        self.sample_battery();
        let visible = !ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        self.hub.monitoring.store(self.page == Page::System && visible, Ordering::Relaxed);
        // Simpan ke disk dengan jeda (tidak di setiap gerakan slider).
        if self.save_kb_at.is_some_and(|t| now - t > 0.8) {
            self.save_kb_at = None;
            profiles::save_last(&self.capture());
        }
        if self.save_back_at.is_some_and(|t| now - t > 0.8) {
            self.save_back_at = None;
            actions::save_back(&self.hub);
        }
        if self.font_lang != lang::current() {
            self.font_lang = lang::current();
            setup_fonts(ctx, self.font_lang);
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::Panel::top("titlebar")
            .exact_size(TITLE_H)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(SIDEBAR))
            .show(ui, |ui| self.title_bar(ui));
        egui::Panel::left("sidebar")
            .exact_size(SIDEBAR_MIN + (SIDEBAR_W - SIDEBAR_MIN) * (1.0 - ease_out(ui.ctx().animate_bool_with_time(Id::unique("sidebar-min"), self.sidebar_min, 0.22))))
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(SIDEBAR))
            .show(ui, |ui| self.sidebar(ui));
        egui::CentralPanel::no_frame()
            .frame(egui::Frame::new().fill(BG).inner_margin(Margin { left: 28, right: 28, top: 22, bottom: 18 }))
            .show(ui, |ui| {
                // Latar: cahaya merah samar + garis HUD diagonal.
                let full = ui.max_rect().expand(28.0);
                {
                    let p = ui.painter();
                    for i in 0..6 {
                        let x0 = full.max.x - 360.0 + i as f32 * 22.0;
                        p.line_segment([pos2(x0, full.min.y + 30.0), pos2(x0 + 60.0, full.min.y - 30.0)], Stroke::new(1.0, Color32::from_white_alpha(5)));
                    }
                }
                self.top_bar(ui);
                ui.add_space(14.0);
                self.banners(ui);
                // Transisi halaman: fade + geser halus.
                let a = ease_out(((self.time - self.page_t0) / 0.3) as f32);
                ui.set_opacity(a);
                ui.add_space((1.0 - a) * 16.0);
                match self.page {
                    Page::System => self.page_system(ui),
                    Page::Light => self.page_light(ui),
                    Page::Setting => {
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.page_setting(ui));
                    }
                    Page::Profile => {
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.page_profile(ui));
                    }
                    Page::Library => {
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.page_library(ui));
                    }
                    Page::Display => {
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.page_display(ui));
                    }
                }
            });
        // Instance uji: buka picker sekali setelah splash.
        static PICKER_TEST: std::sync::Once = std::sync::Once::new();
        if self.splash_t0.is_some_and(|t0| self.time - t0 > SPLASH_LEN) && std::env::var("INFINIX_CC_MULTI").as_deref() == Ok("picker") {
            let c = self.color;
            PICKER_TEST.call_once(|| self.open_picker(PickTarget::Main, c));
        }
        self.picker_modal(&ctx);
        self.gpu_modal(&ctx);
        self.error_toast(&ctx);
        self.window_resize(&ctx);
        // Animasi startup: diputar sekali saat jendela pertama kali tampil
        // (juga saat start -minimized lalu dibuka dari tray).
        if self.splash_t0.is_none() && crate::tray::main_visible() {
            self.splash_t0 = Some(self.time);
            self.page_t0 = self.time + SPLASH_LEN - 0.35;
        }
        let splash = self.splash_t0.map(|t0| (self.time - t0) as f32).filter(|&e| e < SPLASH_LEN as f32);
        if let Some(e) = splash {
            self.draw_splash(&ctx, e);
            ctx.request_repaint();
        }
        // Halaman Light & transisi: render setiap frame (vsync) agar animasi mulus.
        if self.page == Page::Light || self.time - self.page_t0 < 0.5 {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.hub.quit.store(true, Ordering::Relaxed);
        self.hub.kb.quit.store(true, Ordering::Relaxed);
        self.hub.back.quit.store(true, Ordering::Relaxed);
        profiles::save_last(&self.capture());
        actions::save_back(&self.hub);
        crate::tray::remove();
    }
}

/// Font Segoe UI + fallback untuk aksara bahasa terpilih (CJK/Thai/Devanagari).
fn setup_fonts(ctx: &egui::Context, lang_index: usize) {
    let mut fonts = egui::FontDefinitions::default();
    let dir = std::path::Path::new(r"C:\Windows\Fonts");
    let add = |fonts: &mut egui::FontDefinitions, name: &str, file: &str, index: u32| -> bool {
        match std::fs::read(dir.join(file)) {
            Ok(bytes) => {
                let mut fd = egui::FontData::from_owned(bytes);
                fd.index = index;
                fonts.font_data.insert(name.into(), Arc::new(fd));
                true
            }
            Err(_) => false,
        }
    };
    let mut regular = Vec::new();
    let mut boldf = Vec::new();
    if add(&mut fonts, "segoe", "segoeui.ttf", 0) {
        regular.push("segoe".to_string());
    }
    if add(&mut fonts, "segoe-bold", "seguisb.ttf", 0) {
        boldf.push("segoe-bold".to_string());
    }
    let extra = match lang::code(lang_index) {
        "zh" => Some(("msyh.ttc", 0)),
        "th" => Some(("LeelawUI.ttf", 0)),
        "hi" => Some(("Nirmala.ttc", 0)),
        _ => None,
    };
    if let Some((file, idx)) = extra {
        if add(&mut fonts, "script", file, idx) || (file == "Nirmala.ttc" && add(&mut fonts, "script", "Nirmala.ttf", 0)) {
            regular.push("script".into());
            boldf.push("script".into());
        }
    }
    let prop = fonts.families.get_mut(&FontFamily::Proportional).unwrap();
    for (i, n) in regular.iter().enumerate() {
        prop.insert(i, n.clone());
    }
    boldf.extend(fonts.families[&FontFamily::Proportional].iter().cloned());
    fonts.families.insert(FontFamily::Name("bold".into()), boldf);
    ctx.set_fonts(fonts);
}

fn setup_style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |style| {
        style.spacing.item_spacing = vec2(8.0, 6.0);
        style.spacing.button_padding = vec2(12.0, 6.0);
        style.spacing.interact_size.y = 30.0;
        style.spacing.slider_rail_height = 5.0;
        style.animation_time = 0.18;
        for (ts, size) in [(egui::TextStyle::Body, 14.0), (egui::TextStyle::Button, 13.5), (egui::TextStyle::Small, 11.0), (egui::TextStyle::Heading, 20.0)] {
            if let Some(f) = style.text_styles.get_mut(&ts) {
                f.size = size;
            }
        }
        let v = &mut style.visuals;
        v.panel_fill = BG;
        v.window_fill = CARD;
        v.window_stroke = Stroke::new(1.0, EDGE);
        v.window_corner_radius = CornerRadius::same(4);
        v.window_shadow = egui::epaint::Shadow { offset: [0, 10], blur: 40, spread: 0, color: Color32::from_black_alpha(160) };
        v.popup_shadow = egui::epaint::Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(140) };
        v.extreme_bg_color = Color32::from_rgb(0x06, 0x06, 0x07);
        v.faint_bg_color = CARD_HI;
        v.selection.bg_fill = ACCENT;
        v.selection.stroke = Stroke::new(1.0, FG);
        v.slider_trailing_fill = true;
        v.handle_shape = egui::style::HandleShape::Rect { aspect_ratio: 0.5 };
        let r = CornerRadius::same(3);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = CARD;
        w.noninteractive.bg_stroke = Stroke::new(1.0, EDGE);
        w.noninteractive.fg_stroke = Stroke::new(1.0, FG_DIM);
        w.inactive.bg_fill = CARD_HI;
        w.inactive.weak_bg_fill = CARD_HI;
        w.inactive.bg_stroke = Stroke::new(1.0, EDGE);
        w.inactive.fg_stroke = Stroke::new(1.0, FG);
        w.inactive.corner_radius = r;
        w.hovered.bg_fill = CARD_HOVER;
        w.hovered.weak_bg_fill = CARD_HOVER;
        w.hovered.bg_stroke = Stroke::new(1.0, Color32::from_gray(80));
        w.hovered.fg_stroke = Stroke::new(1.5, FG);
        w.hovered.corner_radius = r;
        w.active.bg_fill = ACCENT_DARK;
        w.active.weak_bg_fill = ACCENT_DARK;
        w.active.bg_stroke = Stroke::new(1.0, Color32::from_gray(100));
        w.active.fg_stroke = Stroke::new(1.5, FG);
        w.active.corner_radius = r;
        w.open.bg_fill = CARD_HI;
        w.open.weak_bg_fill = CARD_HI;
        w.open.corner_radius = r;
    });
}
