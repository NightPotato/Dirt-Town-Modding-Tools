//! Windows over the main one: the file browser (open, save as, export folder), settings and the export report.
//! The browser lists folders through the backend's /api/fs, so it looks and behaves the same on every platform.
use super::theme::*;
use super::ui::*;
use super::{call, App, JobKind};
use eframe::egui::{self, Align, Layout, RichText, Sense};
use serde_json::{json, Value};
use crate::server::Method;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Open, SaveAs, ExportDir, Wav }

/// What an Open browser is for: any file (open), a new vehicle from a .blend for a game build, or a file to add to this mod as an item.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum OpenMode { #[default] Normal, Vehicle(String), Mod(String), AddItem, AddMod }

pub struct Browser {
    kind: Kind,
    mode: OpenMode,
    dir: String,
    path_edit: String,
    entries: Vec<(String, bool)>,
    parent: Option<String>,
    home: String,
    roots: Vec<String>,
    name: String,
    sel: Option<String>,
    err: String,
}

enum Act { Go(String), Pick(String), Open(String), Save(String), Export(String), Close }

fn openable(mode: &OpenMode, name: &str) -> bool {
    let n = name.to_lowercase();
    match mode { OpenMode::Vehicle(_) | OpenMode::AddItem => n.ends_with(".blend"), OpenMode::AddMod | OpenMode::Mod(_) => n.ends_with(".zip"), OpenMode::Normal => n.ends_with(".blend") || n.ends_with(".dtproj") || n.ends_with(".zip") }
}

/// The folder an export proposes, beside the project's file: its name in lower case with anything that is not a letter, digit, `_` or `-` as `_`, then `-DT`.
pub(super) fn default_export_name(project_name: &str) -> String {
    let slug: String = project_name.trim().to_lowercase().chars().map(|c| if c.is_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect();
    format!("{}-DT", if slug.is_empty() { "mod".to_string() } else { slug })
}

fn join(dir: &str, name: &str) -> String { let sep = if dir.contains('\\') && !dir.contains('/') { '\\' } else { '/' }; format!("{}{}{}", dir.trim_end_matches(['/', '\\']), sep, name) }

impl App {
    pub(super) fn open_dialog(&mut self, kind: Kind) {
        if self.job.is_some() { return; }
        let start = self.path().and_then(|p| std::path::Path::new(&p).parent().map(|d| d.to_string_lossy().to_string()))
            .or_else(|| self.state["settings"]["lastDir"].as_str().map(|s| s.to_string())).unwrap_or_default();
        let name = if kind == Kind::ExportDir { default_export_name(&self.name()) } else { format!("{}.dtproj", self.name().to_lowercase().replace(' ', "_")) };
        let mut b = Browser { kind, mode: self.open_mode.clone(), dir: String::new(), path_edit: String::new(), entries: vec![], parent: None, home: String::new(), roots: vec![], name, sel: None, err: String::new() };
        b.go(&self.st, &start);
        self.dialog = Some(b);
    }

    pub(super) fn dialogs(&mut self, ctx: &egui::Context) {
        // ---- the browser ----
        let mut act: Option<Act> = None;
        if let Some(b) = &mut self.dialog {
            let title = match b.kind { Kind::Open => match b.mode { OpenMode::Vehicle(_) => "Open a Blender file", OpenMode::Mod(_) => "Open a built mod (.zip or folder)", OpenMode::AddItem => "Add an item from a Blender file", OpenMode::AddMod => "Add the items of a built mod", OpenMode::Normal => "Open" }, Kind::SaveAs => "Save project as", Kind::ExportDir => "Export the mod to a folder", Kind::Wav => "Pick a WAV" };
            let mut open = true;
            egui::Window::new(title).id(egui::Id::new("browser")).open(&mut open).collapsible(false).resizable(true).default_size([560.0, 440.0]).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.add_enabled(b.parent.is_some(), egui::Button::new("Back")).on_hover_text("Go to the parent folder").clicked() { if let Some(p) = &b.parent { act = Some(Act::Go(p.clone())); } }
                    if ui.button("Home").clicked() { act = Some(Act::Go(b.home.clone())); }
                    for r in b.roots.clone() { if ui.button(&r).clicked() { act = Some(Act::Go(r)); } }
                    let te = ui.add(egui::TextEdit::singleline(&mut b.path_edit).desired_width(f32::INFINITY));
                    if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { act = Some(Act::Go(b.path_edit.clone())); }
                });
                if !b.err.is_empty() { ui.label(RichText::new(&b.err).color(ERR)); }
                ui.add_space(4.0);
                let h = ui.available_height() - 40.0;
                egui::Frame::new().fill(BG).stroke(egui::Stroke::new(1.0, LINE)).corner_radius(4).show(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(h.max(120.0)).auto_shrink([false, false]).show(ui, |ui| {
                        for (name, dir) in b.entries.clone() {
                            let ok = dir || (b.kind == Kind::Open && openable(&b.mode, &name)) || (b.kind == Kind::Wav && name.to_lowercase().ends_with(".wav")) || (b.kind == Kind::SaveAs && name.to_lowercase().ends_with(".dtproj"));
                            let on = b.sel.as_deref() == Some(name.as_str());
                            let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 22.0), Sense::click());
                            if on { ui.painter().rect_filled(r, 0.0, BG4); } else if resp.hovered() && ok { ui.painter().rect_filled(r, 0.0, BG3); }
                            draw_icon(ui.painter(), egui::pos2(r.left() + 14.0, r.center().y), if dir { Icon::Folder } else { Icon::File }, if ok { ACC } else { DIM });
                            ui.painter().text(egui::pos2(r.left() + 28.0, r.center().y), egui::Align2::LEFT_CENTER, &name, egui::FontId::proportional(12.5), if ok { FG } else { DIM });
                            if !ok { continue; }
                            if resp.clicked() {
                                if dir { act = Some(Act::Go(join(&b.dir, &name))); }
                                else { b.sel = Some(name.clone()); if b.kind == Kind::SaveAs { b.name = name.clone(); } }
                            }
                            if resp.double_clicked() && !dir && b.kind == Kind::Open { act = Some(Act::Open(join(&b.dir, &name))); }
                            if resp.double_clicked() && !dir && b.kind == Kind::Wav { act = Some(Act::Pick(join(&b.dir, &name))); }
                        }
                    });
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    match b.kind {
                        Kind::Open => {
                            if matches!(b.mode, OpenMode::Normal | OpenMode::AddMod | OpenMode::Mod(_)) {
                                if ui.button("Open this folder as a mod").clicked() { act = Some(Act::Open(b.dir.clone())); }
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button("Cancel").clicked() { act = Some(Act::Close); }
                                if ui.add_enabled(b.sel.is_some(), egui::Button::new(RichText::new("Open").color(egui::Color32::WHITE)).fill(ACC_D)).clicked() { if let Some(n) = &b.sel { act = Some(Act::Open(join(&b.dir, n))); } }
                            });
                        }
                        Kind::SaveAs => {
                            ui.add(egui::TextEdit::singleline(&mut b.name).desired_width(280.0));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button("Cancel").clicked() { act = Some(Act::Close); }
                                if ui.add_enabled(!b.name.trim().is_empty(), egui::Button::new(RichText::new("Save").color(egui::Color32::WHITE)).fill(ACC_D)).clicked() { act = Some(Act::Save(join(&b.dir, b.name.trim()))); }
                            });
                        }
                        Kind::Wav => {
                            ui.label(RichText::new("Mono 16-bit PCM works as it is.").size(11.5).color(DIM));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button("Cancel").clicked() { act = Some(Act::Close); }
                                if ui.add_enabled(b.sel.is_some(), egui::Button::new(RichText::new("Use this sound").color(egui::Color32::WHITE)).fill(ACC_D)).clicked() { if let Some(n) = &b.sel { act = Some(Act::Pick(join(&b.dir, n))); } }
                            });
                        }
                        Kind::ExportDir => {
                            ui.add(egui::TextEdit::singleline(&mut b.name).desired_width(200.0)).on_hover_text("The new folder's name, made in the folder shown above");
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button("Cancel").clicked() { act = Some(Act::Close); }
                                if ui.button("Export here").on_hover_text("Into the folder shown above, which should be empty").clicked() { act = Some(Act::Export(b.dir.clone())); }
                                if ui.add_enabled(!b.name.trim().is_empty(), egui::Button::new(RichText::new("Export into new folder").color(egui::Color32::WHITE)).fill(ACC_D)).clicked() { act = Some(Act::Export(join(&b.dir, b.name.trim()))); }
                            });
                        }
                    }
                });
            });
            if !open { act = Some(Act::Close); }
        }
        match act {
            Some(Act::Go(p)) => { if let Some(b) = &mut self.dialog { b.go(&self.st, &p); } }
            Some(Act::Close) => { self.dialog = None; self.open_mode = OpenMode::Normal; }
            Some(Act::Pick(p)) => { self.dialog = None; self.audio_picked(&p); }
            Some(Act::Open(p)) => { self.dialog = None; self.start_open(ctx, &p); }
            Some(Act::Save(p)) => { self.dialog = None; self.save(Some(p)); }
            Some(Act::Export(p)) => { self.dialog = None; self.last_export = p.clone(); self.start(ctx, JobKind::Export, "/api/export", json!({"outdir": p}), "Exporting…"); }
            None => {}
        }

        self.settings_window(ctx);
        self.export_window(ctx);
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings_open { return; }
        let mut open = true;
        let mut apply: Option<Value> = None;
        let s = self.state["settings"].clone();
        let mut check = s["checkUpdates"].as_bool().unwrap_or(true);
        let mut hide = s["hideLeftOut"].as_bool().unwrap_or(false);
        let mut steps = s["undoSteps"].as_u64().unwrap_or(50) as u32;
        let mut pan_by_dist = s["panByDistance"].as_bool().unwrap_or(true);
        let was_sys_bar = s["systemTitleBar"].as_bool().unwrap_or(false);
        let mut sys_bar = ctx.data_mut(|d| d.get_temp::<bool>(egui::Id::new("settings-sysbar"))).unwrap_or(was_sys_bar);
        let id = egui::Id::new("settings-fields");
        let mut blender: String = ctx.data_mut(|d| d.get_temp::<String>(id.with("b"))).unwrap_or_else(|| s["blender"].as_str().unwrap_or("").to_string());
        let mut tools: String = ctx.data_mut(|d| d.get_temp::<String>(id.with("t"))).unwrap_or_else(|| s["officialTools"].as_str().unwrap_or("").to_string());
        let mut repo_url: String = ctx.data_mut(|d| d.get_temp::<String>(id.with("ru"))).unwrap_or_else(|| s["repoUrl"].as_str().unwrap_or("").to_string());
        let key_set = s["repoKeySet"] == true;
        let mut repo_key: String = ctx.data_mut(|d| d.get_temp::<String>(id.with("rk"))).unwrap_or_default();
        let mut forget = false;
        egui::Window::new("Settings").open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.set_width(430.0);
            section_label(ui, "Programs");
            ui.label(RichText::new("Blender (blank: look for it)").size(11.5).color(DIM));
            ui.add(egui::TextEdit::singleline(&mut blender).desired_width(f32::INFINITY));
            ui.label(RichText::new("The developers' mod tools folder (blank: look for it)").size(11.5).color(DIM));
            ui.add(egui::TextEdit::singleline(&mut tools).desired_width(f32::INFINITY));
            ui.add_space(8.0);
            section_label(ui, "Template repository");
            ui.label(RichText::new("Address (run your own with: dt-studio repo)").size(11.5).color(DIM));
            ui.add(egui::TextEdit::singleline(&mut repo_url).desired_width(f32::INFINITY));
            ui.label(RichText::new(if key_set { "Key: one is saved (type a new one to replace it)" } else { "Key, if the repository asks for one" }).size(11.5).color(DIM));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut repo_key).password(true).desired_width(300.0).hint_text(if key_set { "saved" } else { "none" })).on_hover_text("Sent only over https://, or to a repository on this machine. Kept in this program's settings file.");
                if key_set && ui.small_button("Forget the key").clicked() { forget = true; }
            });
            ui.add_space(8.0);
            section_label(ui, "Behaviour");
            ui.checkbox(&mut check, "Look for a newer release when the program starts");
            ui.checkbox(&mut hide, "Leave \"Left out of the model\" out of the outliner");
            ui.horizontal(|ui| { ui.label("Undo steps"); ui.add(egui::DragValue::new(&mut steps).range(0..=500)); });
            ui.checkbox(&mut pan_by_dist, "Panning slows down as the camera gets closer").on_hover_text("Off: the view pans at one steady speed whatever the zoom");
            ui.add_space(8.0);
            section_label(ui, "Window");
            ui.checkbox(&mut sys_bar, "Use the desktop's title bar").on_hover_text("The desktop draws the main window's title bar and its buttons, instead of the program's own bar. Off by default.");
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary(ui, "Save").clicked() { apply = Some(json!({"blender": blender.clone(), "officialTools": tools.clone(), "checkUpdates": check, "hideLeftOut": hide, "undoSteps": steps, "panByDistance": pan_by_dist, "repoUrl": repo_url.clone(), "systemTitleBar": sys_bar})); }
            });
        });
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("settings-sysbar"), sys_bar));
        ctx.data_mut(|d| { d.insert_temp(id.with("b"), blender); d.insert_temp(id.with("t"), tools); d.insert_temp(id.with("ru"), repo_url); d.insert_temp(id.with("rk"), repo_key.clone()); });
        if let Some(b) = apply.as_mut() { if !repo_key.trim().is_empty() { b["repoKey"] = json!(repo_key.trim()); } }
        if forget { match call(&self.st, Method::Post, "/api/settings", &json!({"repoKey": ""})) { Ok(v) => { self.state = v; self.say("The repository key is forgotten.", false); } Err(e) => self.say(e, true) } }
        if let Some(b) = apply {
            if sys_bar != was_sys_bar { ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Decorations(sys_bar)); }
            match call(&self.st, Method::Post, "/api/settings", &b) { Ok(v) => { self.state = v; self.say("Settings saved.", false); } Err(e) => self.say(e, true) }
            open = false;
        }
        if !open { self.settings_open = false; ctx.data_mut(|d| { d.remove_temp::<bool>(egui::Id::new("settings-sysbar")); d.remove_temp::<String>(id.with("b")); d.remove_temp::<String>(id.with("t")); d.remove_temp::<String>(id.with("ru")); d.remove_temp::<String>(id.with("rk")); }); }
    }

    fn export_window(&mut self, ctx: &egui::Context) {
        let Some(rep) = &self.export_report else { return };
        let (ok, log): (bool, Vec<String>) = (rep["ok"] == true, rep["log"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default());
        let (mut open, mut force) = (true, false);
        egui::Window::new("Export").open(&mut open).collapsible(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).default_width(520.0).show(ctx, |ui| {
            ui.label(RichText::new(if ok { "The mod folder was written." } else { "The export did not finish." }).color(if ok { ACC } else { ERR }).strong());
            ui.add_space(4.0);
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| { for l in &log { ui.label(RichText::new(l).size(11.5).monospace()); } });
            if !ok && rep["findings"].as_array().map_or(false, |f| f.iter().any(|x| x["level"] == "error")) {
                ui.add_space(6.0);
                if ui.button("Export anyway").clicked() { force = true; }
            }
        });
        if force {
            // the earlier request carried the folder: ask for the same one again with force
            let out = self.last_export.clone();
            if !out.is_empty() { self.start(ctx, JobKind::Export, "/api/export", json!({"outdir": out, "force": true}), "Exporting…"); }
        }
        if !open || force { self.export_report = None; }
    }
}

impl Browser {
    fn go(&mut self, st: &std::sync::Mutex<crate::server::State>, path: &str) {
        match call(st, Method::Get, &format!("/api/fs?path={}", enc(path)), &Value::Null) {
            Ok(v) => {
                self.dir = v["path"].as_str().unwrap_or("").to_string();
                self.path_edit = self.dir.clone();
                self.parent = v["parent"].as_str().filter(|p| !p.is_empty()).map(String::from);
                self.home = v["home"].as_str().unwrap_or("").to_string();
                self.roots = v["roots"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                self.entries = v["entries"].as_array().map(|a| a.iter().map(|e| (e["name"].as_str().unwrap_or("").to_string(), e["dir"] == true)).collect()).unwrap_or_default();
                self.sel = None;
                self.err.clear();
            }
            Err(e) => self.err = e,
        }
    }
}

#[cfg(test)]
mod export_name_tests {
    use super::default_export_name;
    #[test] fn the_export_folder_is_the_name_then_dt() { assert_eq!(default_export_name("My Dozer"), "my_dozer-DT"); }
    #[test] fn odd_characters_become_underscores() { assert_eq!(default_export_name("Cat 308/E2 (v1)"), "cat_308_e2__v1_-DT"); }
    #[test] fn a_blank_name_still_gets_a_folder() { assert_eq!(default_export_name("  "), "mod-DT"); }
}
