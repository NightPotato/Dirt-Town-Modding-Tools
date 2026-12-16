//! Small shared widgets: section labels, dock tabs and the painted icons (the bundled fonts have no symbol glyphs).
use super::theme::*;
use eframe::egui::{self, Color32, CursorIcon, RichText, Sense, Stroke};

pub fn section_label(ui: &mut egui::Ui, s: &str) { ui.label(RichText::new(s.to_uppercase()).size(10.5).color(DIM).strong()); }

/// A header tab like the web dock tabs: text, with a teal underline on the current one.
pub fn tab(ui: &mut egui::Ui, cur: &mut usize, i: usize, label: &str) {
    let on = *cur == i;
    let r = ui.add(egui::Label::new(RichText::new(label).color(if on { FG } else { DIM })).sense(Sense::click()));
    if on { ui.painter().hline(r.rect.x_range(), r.rect.bottom() + 2.0, Stroke::new(2.0, ACC)); }
    if r.on_hover_cursor(CursorIcon::PointingHand).clicked() { *cur = i; }
    ui.add_space(8.0);
}

#[derive(Clone, Copy)]
pub enum Icon { Min, Max, Close, Gear, Down, Up, Save, Check, Export, Folder, File, Back, Cross, Copy, Right, Target }

pub fn draw_icon(p: &egui::Painter, c: egui::Pos2, icon: Icon, col: Color32) {
    let s = Stroke::new(1.3, col);
    let v = |x: f32, y: f32| c + egui::vec2(x, y);
    match icon {
        Icon::Min => { p.line_segment([v(-5.0, 0.5), v(5.0, 0.5)], s); }
        Icon::Max => { p.rect_stroke(egui::Rect::from_center_size(c, egui::vec2(9.0, 9.0)), 1.0, s, egui::StrokeKind::Middle); }
        Icon::Close | Icon::Cross => { p.line_segment([v(-4.5, -4.5), v(4.5, 4.5)], s); p.line_segment([v(-4.5, 4.5), v(4.5, -4.5)], s); }
        Icon::Gear => {
            p.circle_stroke(c, 4.0, s);
            for k in 0..8 { let a = k as f32 * std::f32::consts::FRAC_PI_4; p.line_segment([v(a.cos() * 5.2, a.sin() * 5.2), v(a.cos() * 7.0, a.sin() * 7.0)], Stroke::new(2.0, col)); }
        }
        Icon::Down => { p.add(egui::Shape::convex_polygon(vec![v(-4.0, -2.0), v(4.0, -2.0), v(0.0, 3.0)], col, Stroke::NONE)); }
        Icon::Up => { p.add(egui::Shape::convex_polygon(vec![v(-4.0, 2.0), v(4.0, 2.0), v(0.0, -3.0)], col, Stroke::NONE)); }
        // the quick icons of the web header: save (floppy), check (ticked circle), export (arrow into a tray)
        Icon::Save => {
            p.add(egui::Shape::closed_line(vec![v(-6.0, -6.0), v(3.0, -6.0), v(6.0, -3.0), v(6.0, 6.0), v(-6.0, 6.0)], s));
            p.add(egui::Shape::closed_line(vec![v(-3.0, -6.0), v(-3.0, -2.0), v(2.0, -2.0), v(2.0, -6.0)], s));
            p.add(egui::Shape::line(vec![v(-3.0, 6.0), v(-3.0, 2.0), v(3.0, 2.0), v(3.0, 6.0)], s));
        }
        Icon::Check => { p.circle_stroke(c, 6.0, s); p.add(egui::Shape::line(vec![v(-3.0, 0.2), v(-1.0, 2.2), v(3.0, -2.5)], s)); }
        Icon::Export => {
            p.line_segment([v(0.0, -6.0), v(0.0, 2.0)], s);
            p.add(egui::Shape::line(vec![v(-3.0, -1.0), v(0.0, 2.0), v(3.0, -1.0)], s));
            p.add(egui::Shape::line(vec![v(-6.0, 4.0), v(-6.0, 6.0), v(6.0, 6.0), v(6.0, 4.0)], s));
        }
        Icon::Folder => { p.add(egui::Shape::closed_line(vec![v(-6.0, -4.0), v(-2.0, -4.0), v(-1.0, -2.5), v(6.0, -2.5), v(6.0, 4.5), v(-6.0, 4.5)], s)); }
        Icon::File => { p.add(egui::Shape::closed_line(vec![v(-4.5, -6.0), v(1.5, -6.0), v(4.5, -3.0), v(4.5, 6.0), v(-4.5, 6.0)], s)); }
        Icon::Copy => { p.rect_stroke(egui::Rect::from_min_size(v(-6.0, -3.0), egui::vec2(8.0, 9.0)), 1.0, s, egui::StrokeKind::Middle); p.add(egui::Shape::line(vec![v(-2.0, -6.0), v(6.0, -6.0), v(6.0, 3.0)], s)); }
        Icon::Right => { p.add(egui::Shape::convex_polygon(vec![v(-2.0, -4.0), v(-2.0, 4.0), v(3.0, 0.0)], col, Stroke::NONE)); }
        Icon::Target => { p.circle_stroke(c, 5.0, s); p.line_segment([v(-8.0, 0.0), v(-3.0, 0.0)], s); p.line_segment([v(3.0, 0.0), v(8.0, 0.0)], s); p.line_segment([v(0.0, -8.0), v(0.0, -3.0)], s); p.line_segment([v(0.0, 3.0), v(0.0, 8.0)], s); }
        Icon::Back => { p.add(egui::Shape::line(vec![v(3.0, -5.0), v(-3.0, 0.0), v(3.0, 5.0)], s)); }
    }
}

pub fn icon_button(ui: &mut egui::Ui, icon: Icon, size: egui::Vec2, hover: Color32, rounded: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.hovered() { ui.painter().rect_filled(r, if rounded { 5.0 } else { 0.0 }, hover); }
    draw_icon(ui.painter(), r.center(), icon, if resp.hovered() { Color32::WHITE } else { DIM });
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn win_button(ui: &mut egui::Ui, icon: Icon, hover: Color32) -> egui::Response { icon_button(ui, icon, egui::vec2(40.0, 30.0), hover, false) }

/// Percent-encode a path for a query string (the backend decodes %XX).
pub fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) { (b as char).to_string() } else { format!("%{:02X}", b) }).collect()
}

/// A primary (teal) button, like button.primary in app.css.
pub fn primary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).color(Color32::WHITE)).fill(ACC_D))
}

/// A heading bar that starts a group of tables in a dock tab (the tab's own sub-sections).
pub fn section_bar(ui: &mut egui::Ui, title: &str) {
    ui.add_space(8.0);
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), Sense::hover());
    ui.painter().rect_filled(r, 5.0, BG);
    ui.painter().rect_filled(egui::Rect::from_min_size(r.min + egui::vec2(0.0, 4.0), egui::vec2(3.0, 16.0)), 1.5, ACC);
    ui.painter().text(egui::pos2(r.left() + 12.0, r.center().y), egui::Align2::LEFT_CENTER, title, egui::FontId::proportional(12.5), FG);
    ui.add_space(4.0);
}

/// A row of buttons laid out from the right edge, one button tall (a bare right-to-left layout takes all the height it is given and stretches a window).
pub fn button_row(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 28.0), egui::Layout::right_to_left(egui::Align::Center), add);
}

/// A label that wraps anywhere, for paths and ids with no spaces (the usual wrap only breaks at spaces, so a long path pushed its panel wider).
pub fn wrap_any(ui: &mut egui::Ui, text: &str, size: f32, color: Color32) -> egui::Response {
    let mut job = egui::text::LayoutJob::single_section(text.to_string(), egui::TextFormat { font_id: egui::FontId::proportional(size), color, ..Default::default() });
    job.wrap.break_anywhere = true;
    job.wrap.max_width = ui.available_width();
    ui.add(egui::Label::new(job).wrap_mode(egui::TextWrapMode::Wrap))
}
