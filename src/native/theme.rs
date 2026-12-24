//! The look of web/app.css, as egui styles: the same tokens (--bg0 .. --acc), the same radii, flat quiet buttons, hairline panels.
use eframe::egui::{self, Color32, CornerRadius, FontId, Stroke, TextStyle};

pub const fn hex(c: u32) -> Color32 { Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8) }

pub const BG0: Color32 = hex(0x121318); // viewport, deepest
pub const BG: Color32 = hex(0x17181d); // inset: inputs, lists
pub const BG2: Color32 = hex(0x1d1e24); // panels
pub const BG3: Color32 = hex(0x272932); // raised / hover
pub const BG4: Color32 = hex(0x2f313b); // pressed / selected row
pub const LINE: Color32 = hex(0x2a2c34); // hairlines
pub const LINE2: Color32 = hex(0x3a3d48); // stronger edge
pub const FG: Color32 = hex(0xd3d6dd);
pub const DIM: Color32 = hex(0x7f8490);
pub const ACC: Color32 = hex(0x2fd3a0);
pub const ACC_D: Color32 = hex(0x1f9c78);
pub const ACC2: Color32 = hex(0x6f9bff);
pub const ERR: Color32 = hex(0xff6572);
pub const WARN: Color32 = hex(0xf0b840);

pub fn apply(ctx: &egui::Context) {
    let r = CornerRadius::same(5);
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG2;
    v.window_fill = BG2;
    v.extreme_bg_color = BG; // text fields, lists
    v.faint_bg_color = BG;
    v.window_stroke = Stroke::new(1.0, LINE2);
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(6);
    v.override_text_color = Some(FG);
    v.hyperlink_color = ACC2;
    v.warn_fg_color = WARN;
    v.error_fg_color = ERR;
    v.selection.bg_fill = ACC.gamma_multiply(0.33);
    v.selection.stroke = Stroke::new(1.0, ACC);
    v.slider_trailing_fill = true;
    // buttons are quiet until hovered: no border at rest, a raised fill on hover, a stronger one when pressed
    v.widgets.noninteractive.bg_fill = BG2;
    v.widgets.noninteractive.weak_bg_fill = BG2;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, FG);
    v.widgets.noninteractive.corner_radius = r;
    v.widgets.inactive.bg_fill = BG3;
    v.widgets.inactive.weak_bg_fill = BG3;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, FG);
    v.widgets.inactive.corner_radius = r;
    v.widgets.hovered.bg_fill = BG4;
    v.widgets.hovered.weak_bg_fill = BG4;
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, FG);
    v.widgets.hovered.corner_radius = r;
    v.widgets.active.bg_fill = hex(0x383b46);
    v.widgets.active.weak_bg_fill = hex(0x383b46);
    v.widgets.active.bg_stroke = Stroke::NONE;
    v.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.active.corner_radius = r;
    v.widgets.open.bg_fill = BG4;
    v.widgets.open.weak_bg_fill = BG4;
    v.widgets.open.corner_radius = r;
    // one look whatever the system theme says: egui follows the system's light or dark setting (Windows reports it after start-up) and keeps a style
    // for each, so a style set for the current theme alone left the other on egui's own grey-on-dark text. Pin dark and give both slots ours.
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, v.clone());
    ctx.set_visuals_of(egui::Theme::Light, v);

    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(11.0, 4.0);
        s.spacing.interact_size.y = 24.0;
        s.spacing.window_margin = egui::Margin::same(8);
        s.spacing.scroll.bar_width = 8.0;
        s.spacing.scroll.floating = true;
        s.text_styles = [
            (TextStyle::Small, FontId::proportional(11.0)),
            (TextStyle::Body, FontId::proportional(12.5)),
            (TextStyle::Button, FontId::proportional(12.5)),
            (TextStyle::Heading, FontId::proportional(14.0)),
            (TextStyle::Monospace, FontId::monospace(12.0)),
        ].into();
    });
}

/// Inter, the web UI's font, ahead of egui's default; the default stays as the fallback for glyphs Inter lacks.
pub fn fonts(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    f.font_data.insert("inter".into(), std::sync::Arc::new(egui::FontData::from_static(include_bytes!("../../assets/fonts/InterVariable.ttf"))));
    f.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "inter".into());
    ctx.set_fonts(f);
}
