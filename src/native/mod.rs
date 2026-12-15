//! Dirt Town Mod Suite, native window (egui + OpenGL). Spike of the port away from the Tauri webview: the same backend (`server`, `check`,
//! `project`, `mesh`) is called in-process; only the screen is new. Layout and tokens mirror web/index.html and web/app.css.
mod theme;
mod viewport;
#[cfg(test)]
mod tests;

use crate::server;
use eframe::egui::{self, Align, Color32, CursorIcon, Layout, RichText, Sense, Stroke, UiBuilder, ViewportCommand};
use theme::*;
use viewport::{Camera, Scene, SharedGl};

pub fn run(file: Option<String>) -> Result<(), String> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1360.0, 840.0]).with_min_inner_size([760.0, 480.0]).with_decorations(false).with_title("Dirt Town Mod Suite"),
        depth_buffer: 24,
        ..Default::default()
    };
    eframe::run_native("Dirt Town Mod Suite", opts, Box::new(move |cc| {
        theme::apply(&cc.egui_ctx);
        let mut app = App::new(cc);
        if let Some(f) = &file { app.open(f); }
        Ok(Box::new(app))
    })).map_err(|e| e.to_string())
}

struct App {
    st: server::State,
    scene: Scene,
    cam: Camera,
    sel: Option<usize>,
    findings: Vec<serde_json::Value>,
    filter: String,
    ltab: usize,
    dtab: usize,
    rtab: usize,
    gl: SharedGl,
    uploaded: u64,
    gen: u64,
    status: String,
    dock_open: bool,
}

const DOCK_TABS: [&str; 7] = ["Signals", "Audio", "Paint", "Joints", "Drive", "Controls", "Extras"];
const RIGHT_TABS: [&str; 3] = ["Properties", "Mod Info", "Export"];

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> App {
        let gl: SharedGl = Default::default();
        if let Some(g) = &cc.gl {
            match viewport::Gl::new(g.clone()) { Ok(v) => *gl.lock().unwrap() = Some(v), Err(e) => eprintln!("viewport: {}", e) }
        }
        App { st: crate::new_state(), scene: Scene::default(), cam: Camera::new(), sel: None, findings: vec![], filter: String::new(), ltab: 0, dtab: 0, rtab: 0, gl, uploaded: u64::MAX, gen: 0, status: String::new(), dock_open: true }
    }

    fn open(&mut self, path: &str) {
        let mut st = crate::new_state();
        match server::open_initial(&mut st, path) {
            Ok(()) => {
                self.gen += 1;
                self.scene = Scene::build(&st.scene, &st.geom, self.gen);
                self.findings = server::findings(&st);
                self.st = st;
                self.sel = None;
                if let Some(b) = self.scene.bounds { self.cam.frame(b); }
                self.status = format!("{} parts, {} triangles", self.scene.objects.len(), self.scene.soup.len() / 27);
            }
            Err(e) => self.status = e,
        }
    }

    fn title(&self) -> String {
        self.st.project["name"].as_str().filter(|s| !s.is_empty()).unwrap_or("Untitled").to_string()
    }
}

fn section_label(ui: &mut egui::Ui, s: &str) { ui.label(RichText::new(s.to_uppercase()).size(10.5).color(DIM).strong()); }

/// A header tab like the web dock tabs: text, with a teal underline on the current one.
fn tab(ui: &mut egui::Ui, cur: &mut usize, i: usize, label: &str) {
    let on = *cur == i;
    let r = ui.add(egui::Label::new(RichText::new(label).color(if on { FG } else { DIM })).sense(Sense::click()));
    if on { ui.painter().hline(r.rect.x_range(), r.rect.bottom() + 2.0, Stroke::new(2.0, ACC)); }
    if r.on_hover_cursor(CursorIcon::PointingHand).clicked() { *cur = i; }
    ui.add_space(8.0);
}

/// Icons are drawn with the painter (the bundled fonts have no symbol glyphs): the same shapes the web header uses.
#[derive(Clone, Copy)]
enum Icon { Min, Max, Close, Gear, Down, Up }

fn draw_icon(p: &egui::Painter, c: egui::Pos2, icon: Icon, col: Color32) {
    let s = Stroke::new(1.3, col);
    let v = |x: f32, y: f32| c + egui::vec2(x, y);
    match icon {
        Icon::Min => { p.line_segment([v(-5.0, 0.5), v(5.0, 0.5)], s); }
        Icon::Max => { p.rect_stroke(egui::Rect::from_center_size(c, egui::vec2(9.0, 9.0)), 1.0, s, egui::StrokeKind::Middle); }
        Icon::Close => { p.line_segment([v(-4.5, -4.5), v(4.5, 4.5)], s); p.line_segment([v(-4.5, 4.5), v(4.5, -4.5)], s); }
        Icon::Gear => {
            p.circle_stroke(c, 4.0, s);
            for k in 0..8 { let a = k as f32 * std::f32::consts::FRAC_PI_4; p.line_segment([v(a.cos() * 5.2, a.sin() * 5.2), v(a.cos() * 7.0, a.sin() * 7.0)], Stroke::new(2.0, col)); }
        }
        Icon::Down => { p.add(egui::Shape::convex_polygon(vec![v(-4.0, -2.0), v(4.0, -2.0), v(0.0, 3.0)], col, Stroke::NONE)); }
        Icon::Up => { p.add(egui::Shape::convex_polygon(vec![v(-4.0, 2.0), v(4.0, 2.0), v(0.0, -3.0)], col, Stroke::NONE)); }
    }
}

fn icon_button(ui: &mut egui::Ui, icon: Icon, size: egui::Vec2, hover: Color32, rounded: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.hovered() { ui.painter().rect_filled(r, if rounded { 5.0 } else { 0.0 }, hover); }
    draw_icon(ui.painter(), r.center(), icon, if resp.hovered() { Color32::WHITE } else { DIM });
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

fn win_button(ui: &mut egui::Ui, icon: Icon, hover: Color32) -> egui::Response { icon_button(ui, icon, egui::vec2(40.0, 30.0), hover, false) }
impl eframe::App for App {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &root.ctx().clone();
        // ---- window edges (the frameless window resizes from a thin band round it) ----
        let sr = ctx.viewport_rect();
        if !ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            if let Some(p) = ctx.pointer_hover_pos() {
                use egui::viewport::ResizeDirection as D;
                let (l, r, t, b) = (p.x < 5.0, p.x > sr.right() - 5.0, p.y < 5.0, p.y > sr.bottom() - 5.0);
                let dir = match (l, r, t, b) { (true, _, true, _) => Some(D::NorthWest), (_, true, true, _) => Some(D::NorthEast), (true, _, _, true) => Some(D::SouthWest), (_, true, _, true) => Some(D::SouthEast),
                    (true, ..) => Some(D::West), (_, true, ..) => Some(D::East), (_, _, true, _) => Some(D::North), (.., true) => Some(D::South), _ => None };
                if let Some(d) = dir {
                    ctx.set_cursor_icon(match d { D::North | D::South => CursorIcon::ResizeVertical, D::East | D::West => CursorIcon::ResizeHorizontal, D::NorthWest | D::SouthEast => CursorIcon::ResizeNwSe, _ => CursorIcon::ResizeNeSw });
                    if ctx.input(|i| i.pointer.primary_pressed()) { ctx.send_viewport_cmd(ViewportCommand::BeginResize(d)); }
                }
            }
        }

        // ---- header ----
        egui::Panel::top("top").exact_size(32.0).frame(egui::Frame::new().fill(BG2).stroke(Stroke::new(1.0, LINE))).show(root, |ui| {
            ui.horizontal_centered(|ui| {
                ui.add_space(12.0);
                ui.label(RichText::new("Dirt Town ").color(DIM));
                ui.label(RichText::new("Mod Suite").strong());
                ui.add_space(10.0);
                for (name, items) in [("File", &["Open…", "Save project", "Export mod", "Quit"][..]), ("Edit", &["Undo", "Redo"][..]), ("View", &["Frame all"][..]), ("Tools", &["Scripts", "Controls"][..])] {
                    ui.menu_button(name, |ui| {
                        for it in items {
                            if ui.button(*it).clicked() {
                                ui.close();
                                match *it { "Quit" => ctx.send_viewport_cmd(ViewportCommand::Close), "Frame all" => { if let Some(b) = self.scene.bounds { self.cam.frame(b); } } _ => {} }
                            }
                        }
                    });
                }
                // the empty stretch drags the window, double-click maximises (like #drag)
                let w = (ui.available_width() - 150.0).max(0.0);
                let (dr, dresp) = ui.allocate_exact_size(egui::vec2(w, 32.0), Sense::click_and_drag());
                if dresp.drag_started() { ctx.send_viewport_cmd(ViewportCommand::StartDrag); }
                if dresp.double_clicked() { let m = ctx.input(|i| i.viewport().maximized.unwrap_or(false)); ctx.send_viewport_cmd(ViewportCommand::Maximized(!m)); }
                ui.painter().text(egui::pos2(dr.left() + 6.0, dr.center().y), egui::Align2::LEFT_CENTER, &self.status, egui::FontId::proportional(11.5), DIM);
                icon_button(ui, Icon::Gear, egui::vec2(28.0, 24.0), BG3, true);
                ui.spacing_mut().item_spacing.x = 0.0;
                if win_button(ui, Icon::Min, BG3).clicked() { ctx.send_viewport_cmd(ViewportCommand::Minimized(true)); }
                if win_button(ui, Icon::Max, BG3).clicked() { let m = ctx.input(|i| i.viewport().maximized.unwrap_or(false)); ctx.send_viewport_cmd(ViewportCommand::Maximized(!m)); }
                if win_button(ui, Icon::Close, hex(0xc42b1c)).clicked() { ctx.send_viewport_cmd(ViewportCommand::Close); }
            });
        });

        // ---- footer ----
        egui::Panel::bottom("foot").exact_size(22.0).frame(egui::Frame::new().fill(BG2).stroke(Stroke::new(1.0, LINE)).inner_margin(egui::Margin::symmetric(10, 3))).show(root, |ui| {
            ui.label(RichText::new("Left-drag orbit · right-drag pan · wheel zoom · F frame · click to select").size(11.0).color(DIM));
        });

        // ---- left: outliner above, checks below ----
        let panel_frame = egui::Frame::new().fill(BG2).stroke(Stroke::new(1.0, LINE));
        egui::Panel::left("left").default_size(250.0).size_range(160.0..=520.0).frame(panel_frame).show(root, |ui| {
            let h = ui.available_height();
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), h * 0.62), Layout::top_down(Align::Min), |ui| {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    section_label(ui, "Outliner");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(6.0);
                        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Filter…").desired_width(110.0));
                    });
                });
                ui.add_space(2.0);
                egui::ScrollArea::vertical().id_salt("outl").auto_shrink([false, false]).show(ui, |ui| {
                    let f = self.filter.to_lowercase();
                    let mut click = None;
                    fn rows(app: &App, ui: &mut egui::Ui, parent: Option<&str>, depth: usize, f: &str, click: &mut Option<usize>) {
                        for (i, o) in app.scene.objects.iter().enumerate() {
                            if o.parent.as_deref() != parent { continue; }
                            if f.is_empty() || o.name.to_lowercase().contains(f) {
                                let on = app.sel == Some(i);
                                let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 21.0), Sense::click());
                                if on { ui.painter().rect_filled(r, 0.0, BG4); ui.painter().rect_filled(egui::Rect::from_min_size(r.min, egui::vec2(2.0, r.height())), 0.0, ACC); }
                                else if resp.hovered() { ui.painter().rect_filled(r, 0.0, BG3); }
                                ui.painter().text(egui::pos2(r.left() + 12.0 + depth as f32 * 14.0, r.center().y), egui::Align2::LEFT_CENTER, &o.name, egui::FontId::proportional(12.5), if on { Color32::WHITE } else { FG });
                                if resp.clicked() { *click = Some(i); }
                            }
                            rows(app, ui, Some(&o.name), depth + 1, f, click);
                        }
                    }
                    rows(self, ui, None, 0, &f, &mut click);
                    if click.is_some() { self.sel = click; }
                });
            });
            ui.separator();
            ui.horizontal(|ui| { ui.add_space(8.0); for (i, t) in ["Checks", "Pose", "Stats"].iter().enumerate() { tab(ui, &mut self.ltab, i, t); } });
            egui::ScrollArea::vertical().id_salt("chk").auto_shrink([false, false]).show(ui, |ui| {
                if self.ltab == 0 {
                    if self.findings.is_empty() { ui.label(RichText::new("  No findings.").color(DIM)); }
                    for f in &self.findings {
                        let err = f["level"] == "error";
                        ui.horizontal_wrapped(|ui| {
                            ui.add_space(8.0);
                            ui.label(RichText::new("●").color(if err { ERR } else { WARN }));
                            ui.label(RichText::new(format!("[{}] {}", f["where"].as_str().unwrap_or(""), f["msg"].as_str().unwrap_or(""))).size(11.5));
                        });
                    }
                } else if self.ltab == 2 {
                    ui.label(format!("  {} parts, {} triangles", self.scene.objects.len(), self.scene.soup.len() / 27));
                }
            });
        });

        // ---- right: properties ----
        egui::Panel::right("right").default_size(330.0).size_range(240.0..=640.0).frame(panel_frame).show(root, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| { ui.add_space(10.0); for (i, t) in RIGHT_TABS.iter().enumerate() { tab(ui, &mut self.rtab, i, t); } });
            ui.separator();
            egui::ScrollArea::vertical().id_salt("props").auto_shrink([false, false]).show(ui, |ui| {
                ui.add_space(4.0);
                ui.indent("p", |ui| {
                    match (self.rtab, self.sel.and_then(|i| self.scene.objects.get(i))) {
                        (0, Some(o)) => {
                            section_label(ui, "Part");
                            ui.label(RichText::new(&o.name).strong());
                            ui.label(RichText::new(format!("parent: {}", o.parent.as_deref().unwrap_or("none"))).color(DIM));
                            let sz = viewport::sub(o.bbox[1], o.bbox[0]);
                            ui.label(RichText::new(format!("size  {:.2} × {:.2} × {:.2} m", sz[0], sz[1], sz[2])).color(DIM));
                            ui.label(RichText::new(format!("triangles  {}", o.count / 3)).color(DIM));
                        }
                        (0, None) => { section_label(ui, "Overview"); ui.label(RichText::new("Nothing selected. Click a part in the view or the outliner.").color(DIM)); }
                        _ => { ui.label(RichText::new("Not ported yet.").color(DIM)); }
                    }
                });
            });
        });

        // ---- bottom dock ----
        let dock_h = if self.dock_open { 190.0 } else { 30.0 };
        egui::Panel::bottom("dock").exact_size(dock_h).frame(panel_frame).show(root, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                for (i, t) in DOCK_TABS.iter().enumerate() { tab(ui, &mut self.dtab, i, t); }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(8.0);
                    if icon_button(ui, if self.dock_open { Icon::Down } else { Icon::Up }, egui::vec2(24.0, 20.0), BG3, true).clicked() { self.dock_open = !self.dock_open; }
                });
            });
            if self.dock_open { ui.separator(); ui.label(RichText::new(format!("   {}: not ported yet.", DOCK_TABS[self.dtab])).color(DIM)); }
        });

        // ---- centre: tab strip + the 3D view ----
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG0)).show(root, |ui| {
            egui::Panel::top("vtabs").exact_size(28.0).frame(egui::Frame::new().fill(BG2).stroke(Stroke::new(1.0, LINE))).show_inside(ui, |ui| {
                ui.horizontal_centered(|ui| { ui.add_space(12.0); ui.label(self.title()); });
            });
            let rect = ui.available_rect_before_wrap();
            let resp = ui.allocate_rect(rect, Sense::click_and_drag());
            self.viewport(ui, rect, &resp);
        });
    }
}

impl App {
    fn viewport(&mut self, ui: &mut egui::Ui, rect: egui::Rect, resp: &egui::Response) {
        let painter = ui.painter_at(rect);
        // input
        if resp.dragged_by(egui::PointerButton::Primary) { let d = resp.drag_delta(); self.cam.orbit(d.x, d.y); }
        if resp.dragged_by(egui::PointerButton::Secondary) || resp.dragged_by(egui::PointerButton::Middle) { let d = resp.drag_delta(); self.cam.pan(d.x, d.y, rect.height()); }
        if resp.hovered() {
            let s = ui.input(|i| i.smooth_scroll_delta.y);
            if s != 0.0 { self.cam.zoom(s); }
            if ui.input(|i| i.key_pressed(egui::Key::F)) { if let Some(b) = self.scene.bounds { self.cam.frame(b); } }
        }
        if resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() { let (o, d) = self.cam.ray(p, rect); self.sel = self.scene.pick(o, d); }
        }
        // the scene
        painter.rect_filled(rect, 0.0, BG0);
        let (f, r, u) = self.cam.basis();
        let light = viewport::add(viewport::sub(viewport::mul(r, 0.5), f), viewport::mul(u, 0.9));
        let upload = if self.uploaded != self.scene.generation { self.uploaded = self.scene.generation; Some(self.scene.soup.clone()) } else { None };
        let hi = self.sel.and_then(|i| self.scene.objects.get(i)).map(|o| (o.first, o.count));
        painter.add(viewport::callback(rect, self.gl.clone(), viewport::Draw { vp: self.cam.view_proj(rect.width() / rect.height().max(1.0)), light, hi, upload }));
        // ground grid and the axes through the origin
        let line = |a: viewport::V3, b: viewport::V3, c: Color32, w: f32| if let (Some(p), Some(q)) = (self.cam.project(a, rect), self.cam.project(b, rect)) { painter.line_segment([p, q], Stroke::new(w, c)); };
        for k in -10..=10 {
            let c = if k == 0 { hex(0x3a3d48) } else { hex(0x23252d) };
            line([k as f32, 0.0, -10.0], [k as f32, 0.0, 10.0], c, 1.0);
            line([-10.0, 0.0, k as f32], [10.0, 0.0, k as f32], c, 1.0);
        }
        line([0.0; 3], [1.5, 0.0, 0.0], hex(0xff5555), 2.0);
        line([0.0; 3], [0.0, 1.5, 0.0], hex(0x5599ff), 2.0);
        line([0.0; 3], [0.0, 0.0, 1.5], hex(0x55dd66), 2.0);
        // selection box
        if let Some(o) = self.sel.and_then(|i| self.scene.objects.get(i)) {
            let (a, b) = (o.bbox[0], o.bbox[1]);
            let c = |i: usize| [if i & 1 == 0 { a[0] } else { b[0] }, if i & 2 == 0 { a[1] } else { b[1] }, if i & 4 == 0 { a[2] } else { b[2] }];
            for i in 0..8usize { for bit in [1usize, 2, 4] { if i & bit == 0 { line(c(i), c(i | bit), ACC, 1.0); } } }
        }
        // the axes legend, top right (as #axleg)
        let mut x = rect.right() - 12.0;
        for (t, col) in [("z front", hex(0x55dd66)), ("y up", hex(0x5599ff)), ("x left", hex(0xff5555))] {
            let g = painter.layout_no_wrap(t.into(), egui::FontId::proportional(11.5), col);
            x -= g.size().x;
            painter.galley(egui::pos2(x, rect.top() + 10.0), g.clone(), col);
            x -= 10.0;
        }
        if self.scene.objects.is_empty() {
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, "Open a .blend, a mod folder or a .dtproj", egui::FontId::proportional(14.0), DIM);
        }
        let _ = UiBuilder::new();
    }
}
