use eframe::egui::{self, Color32, Rounding};

pub const ACCENT: Color32 = Color32::from_rgb(86, 156, 255);
pub const OK: Color32 = Color32::from_rgb(110, 205, 140);
pub const WARN: Color32 = Color32::from_rgb(235, 190, 90);
pub const BAD: Color32 = Color32::from_rgb(235, 105, 105);

pub fn apply(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = Color32::from_rgb(24, 26, 31);
    v.window_fill = Color32::from_rgb(30, 33, 39);
    v.extreme_bg_color = Color32::from_rgb(18, 20, 24);
    v.selection.bg_fill = Color32::from_rgb(45, 90, 160);
    v.hyperlink_color = ACCENT;
    let r = Rounding::same(6.0);
    v.widgets.noninteractive.rounding = r;
    v.widgets.inactive.rounding = r;
    v.widgets.hovered.rounding = r;
    v.widgets.active.rounding = r;
    v.window_rounding = Rounding::same(10.0);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(10.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
    });
}
