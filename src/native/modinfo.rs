//! The Mod Info page and the dialogs behind it: the mod's and the item's details, the game build, the model's source (a .blend's frame, re-reading it,
//! auto-setup), the mod's items (switch, add, remove, make one from the selected parts), moved ram pins, and the conversion report.
use super::theme::*;
use super::ui::*;
use super::{outliner, App, JobKind};
use eframe::egui::{self, RichText, Sense};
use serde_json::{json, Value};
use crate::server::Method;

pub struct AutoDlg { pub templates: Vec<(String, String, String)>, pub suggested: String, pub pick: String }
pub struct NewItem { pub name: String, pub leave_out: bool, pub attachment: bool, pub names: Vec<String>, /// Parts on joints to start from: 0 none, 1 a flap on a hinge, 2 two jaws on hinges.
    pub starter: usize }
pub enum Confirm { RemoveItem(usize), CloseDoc(usize) }

enum Do {
    Switch(usize),
    Remove(usize),
    /// item `.0` to place `.1` in the list
    Move(usize, usize),
    AddBlank,
    AddFrom(super::dialogs::OpenMode),
    AddFromSelection { attachment: bool },
    Branch(&'static str),
    Rescan,
    Auto,
    ResetPin(String),
    Conversion,
}

fn text_field(ui: &mut egui::Ui, label: &str, hint: &str, v: &mut String) -> bool {
    ui.label(RichText::new(label).size(11.5).color(DIM));
    let r = ui.add(egui::TextEdit::singleline(v).desired_width(f32::INFINITY));
    if !hint.is_empty() { ui.label(RichText::new(hint).size(10.5).color(DIM)); }
    ui.add_space(4.0);
    r.changed()
}

impl App {
    /// The backend replaced the document (an item switched, a build chosen, a project closed): take its state and draw the model again.
    pub(super) fn adopt(&mut self, st: Value, say: Option<String>) {
        if let Some(n) = st["notes"].as_array() { self.notes = n.iter().filter_map(|x| x.as_str().map(String::from)).collect(); }
        self.state = st;
        self.undo.clear();
        self.redo.clear();
        self.gview = super::graph::View::default();
        self.pose.clear();
        self.script_disk.clear();
        self.aud.clear();
        self.ctl_cap = None;
        self.script_cur = None;
        self.msel.clear();
        self.shape_sel = None;
        self.reload_scene(true);
        if let Some(m) = say { self.say(m, false); }
    }

    pub(super) fn mod_info_tab(&mut self, ui: &mut egui::Ui) {
        let mut proj = self.project().clone();
        if proj["item"].is_null() && proj["source"]["kind"] == "none" { ui.label(RichText::new("  Nothing is open yet.").color(DIM)); return; }
        ui.set_max_width(ui.available_width());
        let mut acts: Vec<Do> = vec![];
        let mut changed = false;
        let items = self.state["items"].as_array().cloned().unwrap_or_default();
        let active = self.state["activeItem"].as_u64().unwrap_or(0) as usize;
        egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 0)).show(ui, |ui| {
            ui.set_max_width(ui.available_width());
            ui.add_space(6.0);
            // ---- the mod
            section_bar(ui, "Mod");
            let m = proj["mod"].clone();
            for (key, label, hint) in [("id", "Mod id", "a-z 0-9 _, no _2 tail"), ("name", "Mod name", ""), ("author", "Author", "")] {
                let mut v = m[key].as_str().unwrap_or("").to_string();
                if text_field(ui, label, hint, &mut v) { proj["mod"][key] = json!(v); changed = true; }
            }
            ui.label(RichText::new("Version").size(11.5).color(DIM));
            let mut ver = m["version"].as_i64().unwrap_or(1);
            if ui.add(egui::DragValue::new(&mut ver).range(0..=9999)).changed() { proj["mod"]["version"] = json!(ver.max(0)); changed = true; }
            // the oldest game build that can read the mod; the game writes it when a preview is published to the Workshop (an older game then lists the mod as inactive)
            ui.label(RichText::new("Needs game build").size(11.5).color(DIM));
            let mut nb = m["needs_build"].as_i64().map(|n| n.to_string()).unwrap_or_default();
            if ui.add(egui::TextEdit::singleline(&mut nb).desired_width(150.0).hint_text("none")).on_hover_text("The oldest game build that can read this mod. Leave it empty: the game writes it when you publish a preview (a change that uses what only a newer game reads). A game with a lower build lists the mod as inactive, \"needs a newer game\", without reading the rest of it. Staging only.").changed() {
                let t = nb.trim();
                if t.is_empty() { if let Some(o) = proj["mod"].as_object_mut() { o.remove("needs_build"); } changed = true; }
                else if let Ok(n) = t.parse::<i64>() { proj["mod"]["needs_build"] = json!(n); changed = true; }
            }
            ui.label(RichText::new("These belong to the whole mod, shared by all its items. Ids are 1 to 32 of a-z 0-9 _, starting with a letter; only a tail of _ and digits such as _2 is refused.").size(10.5).color(DIM));
            // the mods this one needs
            ui.add_space(6.0);
            ui.label(RichText::new("Needs these mods").size(11.5).color(DIM)).on_hover_text("[[requires]]: the game refuses this mod while one of them is missing, switched off or older. To publish, each must be on the Workshop.");
            let mut req: Vec<Value> = m["requires"].as_array().cloned().unwrap_or_default();
            let (mut rq, mut gone) = (false, None);
            for (i, r) in req.iter_mut().enumerate() {
                // wrapped, and the id takes what is left: a row wider than the pane would widen all of it
                let w = (ui.available_width() - 150.0).clamp(70.0, 200.0);
                ui.horizontal_wrapped(|ui| {
                    let mut rid = r["id"].as_str().unwrap_or("").to_string();
                    if ui.add(egui::TextEdit::singleline(&mut rid).desired_width(w).hint_text("the mod's id")).changed() { r["id"] = json!(rid.trim()); rq = true; }
                    ui.label(RichText::new("from v").size(11.0).color(DIM));
                    let mut v = r["min_version"].as_i64().unwrap_or(1);
                    if ui.add(egui::DragValue::new(&mut v).range(1..=i32::MAX as i64)).on_hover_text("The lowest version of it that will do").changed() { r["min_version"] = json!(v); rq = true; }
                    if ui.small_button("Remove").clicked() { gone = Some(i); }
                });
            }
            if let Some(i) = gone { req.remove(i); rq = true; }
            if req.len() < 16 && ui.small_button("+ Needed mod").clicked() { req.push(json!({"id": "", "min_version": 1})); rq = true; }
            if rq { if req.is_empty() { if let Some(o) = proj["mod"].as_object_mut() { o.remove("requires"); } } else { proj["mod"]["requires"] = json!(req); } changed = true; }
            if proj["conversion"].is_object() {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| { ui.label(RichText::new(if proj["conversion"]["kind"] == "drawbar" { "This item's [drawbar] was converted to a [tow_eye]." } else { "This item was converted from mod format 1." }).size(11.5).color(WARN)); if ui.small_button("Conversion report…").clicked() { acts.push(Do::Conversion); } });
            }
            // ---- the game build
            let branches = self.schema["branches"].clone();
            let builds_differ = branches["stable"]["build"] != branches["staging"]["build"];
            if builds_differ {
                ui.add_space(8.0);
                section_bar(ui, "Game build");
                let cur = if proj["branch"] == "stable" { "stable" } else { "staging" };
                ui.horizontal_wrapped(|ui| {
                    for b in ["staging", "stable"] {
                        let label = format!("{}  ·  build {}", b, branches[b]["build"].as_str().map(String::from).unwrap_or_else(|| branches[b]["build"].to_string()));
                        if ui.selectable_label(cur == b, label).clicked() && cur != b { acts.push(Do::Branch(if b == "stable" { "stable" } else { "staging" })); }
                    }
                });
                ui.label(RichText::new(if cur == "stable" { "Stable is the public build: it lacks some rows and keys, and Checks refuses them." } else { "Staging is the newest build and reads everything this editor knows. Choose stable to make a vehicle the public build can load." }).size(10.5).color(DIM));
            }
            // ---- the items
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                section_bar(ui, &format!("Items ({})", items.len()));
            });
            ui.horizontal(|ui| {
                ui.menu_button("+ Add item", |ui| {
                    if ui.button("From the selected parts…").clicked() { acts.push(Do::AddFromSelection { attachment: false }); ui.close(); }
                    if ui.button("Attachment from the selected parts…").clicked() { acts.push(Do::AddFromSelection { attachment: true }); ui.close(); }
                    if ui.button("Blank item").clicked() { acts.push(Do::AddBlank); ui.close(); }
                    ui.separator();
                    if ui.button("From a Blender file…").clicked() { acts.push(Do::AddFrom(super::dialogs::OpenMode::AddItem)); ui.close(); }
                    if ui.button("From a built mod (.zip or folder)…").clicked() { acts.push(Do::AddFrom(super::dialogs::OpenMode::AddMod)); ui.close(); }
                });
            });
            for (i, it) in items.iter().enumerate() {
                let on = i == active;
                let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.0), Sense::click());
                if on { ui.painter().rect_filled(r, 4.0, BG4); } else if resp.hovered() { ui.painter().rect_filled(r, 4.0, BG3); }
                ui.painter().circle_filled(egui::pos2(r.left() + 10.0, r.center().y), 3.5, if on { ACC } else { DIM });
                let nm = it["name"].as_str().filter(|s| !s.is_empty()).or(it["id"].as_str()).unwrap_or("item");
                let clip = ui.painter().with_clip_rect(egui::Rect::from_min_max(r.min, egui::pos2(r.right() - 74.0, r.bottom())));
                clip.text(egui::pos2(r.left() + 22.0, r.top() + 12.0), egui::Align2::LEFT_CENTER, nm, egui::FontId::proportional(12.5), if on { egui::Color32::WHITE } else { FG });
                let kind = match it["kind"].as_str() { Some("blend") => "blend", Some("mesh") => "mod", _ => "empty" };
                clip.text(egui::pos2(r.left() + 22.0, r.top() + 27.0), egui::Align2::LEFT_CENTER, format!("{}  ·  {}", it["id"].as_str().unwrap_or(""), kind), egui::FontId::proportional(10.5), DIM);
                if items.len() > 1 {
                    let x = egui::Rect::from_center_size(egui::pos2(r.right() - 14.0, r.center().y), egui::vec2(18.0, 18.0));
                    let xr = ui.interact(x, ui.id().with(("rmitem", i)), Sense::click());
                    draw_icon(ui.painter(), x.center(), Icon::Cross, if xr.hovered() { ERR } else { DIM });
                    let mut moved = false;
                    for (k, (up, to, x)) in [(true, i.checked_sub(1), 58.0), (false, Some(i + 1).filter(|t| *t < items.len()), 38.0)].into_iter().enumerate() {
                        let Some(to) = to else { continue };
                        let c = egui::pos2(r.right() - x, r.center().y);
                        let ar = ui.interact(egui::Rect::from_center_size(c, egui::vec2(18.0, 22.0)), ui.id().with(("mvitem", i, k)), Sense::click());
                        let col = if ar.hovered() { egui::Color32::WHITE } else { DIM };
                        let d = if up { -3.0 } else { 3.0 };
                        ui.painter().add(egui::Shape::line(vec![c + egui::vec2(-4.5, -d), c + egui::vec2(0.0, d), c + egui::vec2(4.5, -d)], egui::Stroke::new(1.6, col)));
                        if ar.on_hover_text(if up { "Move up (the first item is the one pictured on the Workshop)" } else { "Move down" }).clicked() { acts.push(Do::Move(i, to)); moved = true; }
                    }
                    if moved {} else if xr.on_hover_text("Remove this item").clicked() { acts.push(Do::Remove(i)); }
                    else if resp.clicked() && !on { acts.push(Do::Switch(i)); }
                } else if resp.clicked() && !on { acts.push(Do::Switch(i)); }
            }
            ui.label(RichText::new("One mod can hold several machines. Click an item to edit it; Export writes every item and one mod.toml that lists them.").size(10.5).color(DIM));
            // ---- this item
            ui.add_space(8.0);
            section_bar(ui, "This item");
            let mut nm = proj["item"]["name"].as_str().unwrap_or("").to_string();
            if text_field(ui, "Item name", "shown at the station", &mut nm) { proj["item"]["name"] = json!(nm); changed = true; }
            let mut id = proj["itemId"].as_str().unwrap_or("").to_string();
            if text_field(ui, "Item id", "the mod's files are named after it; every item needs its own", &mut id) { proj["itemId"] = json!(id); changed = true; }
            // the model's own table
            ui.add_space(4.0);
        });
        // the model table sits between: edited through the form machinery
        egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 0)).show(ui, |ui| {
            self.edit_tables(ui, &["model"]);
            // ---- the model source
            ui.add_space(8.0);
            section_bar(ui, "Model source");
            let src = proj["source"].clone();
            match src["kind"].as_str().unwrap_or("none") {
                "none" => { ui.label(RichText::new("This item has no model yet. Open one with File > Open (a .blend or a built mod), or add this item from a Blender file.").size(11.5).color(DIM)); }
                kind => {
                    ui.label(RichText::new(if kind == "blend" { "Blender file" } else { "Mod folder (mesh)" }).size(12.0));
                    wrap_any(ui, src["path"].as_str().unwrap_or(""), 10.5, DIM);
                    for n in &self.notes { wrap_any(ui, n, 11.0, WARN); }
                    if kind == "blend" {
                        ui.add_space(4.0);
                        ui.label(RichText::new("Front faces").size(11.5).color(DIM));
                        let cur = src["forward"].as_str().unwrap_or("NEG_Y").to_string();
                        let names = [("NEG_Y", "−Y (Blender default front)"), ("POS_Y", "+Y"), ("NEG_X", "−X"), ("POS_X", "+X")];
                        egui::ComboBox::from_id_salt("fwd").selected_text(names.iter().find(|(k, _)| *k == cur).map_or(cur.as_str(), |(_, l)| *l)).width(220.0).show_ui(ui, |ui| for (k, l) in names { if ui.selectable_label(cur == k, l).clicked() { proj["source"]["forward"] = json!(k); changed = true; } });
                        ui.label(RichText::new("Scale").size(11.5).color(DIM));
                        let mut sc = src["scale"].as_f64().unwrap_or(1.0);
                        if ui.add(egui::DragValue::new(&mut sc).speed(0.01).range(0.001..=1000.0)).changed() { proj["source"]["scale"] = json!(sc); changed = true; }
                        ui.label(RichText::new("Shift (x, y, z)").size(11.5).color(DIM));
                        let mut sh = [0, 1, 2].map(|i| src["shift"][i].as_f64().unwrap_or(0.0));
                        ui.horizontal(|ui| { let mut edited = false; for a in sh.iter_mut() { edited |= ui.add(egui::DragValue::new(a).speed(0.05)).changed(); } if edited { proj["source"]["shift"] = json!(sh); changed = true; } });
                        ui.label(RichText::new("Shift moves the model so the origin sits on the ground at its centre, the frame working mods use.").size(10.5).color(DIM));
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Re-read .blend").on_hover_text("Re-read the .blend (after you saved it in Blender)").clicked() { acts.push(Do::Rescan); }
                            if ui.button("Auto-setup…").on_hover_text("Rebuild parts, body, tracks, seat, engine and drive from the model (replaces your current item)").clicked() { acts.push(Do::Auto); }
                        });
                    } else {
                        ui.label(RichText::new("The mesh is kept as it is; edit the item's numbers, colours, boxes and points. Mesh sizes are on the Stats tab.").size(10.5).color(DIM));
                    }
                }
            }
            if let Some(pins) = proj["pins"].as_object().filter(|p| !p.is_empty()) {
                ui.add_space(8.0);
                section_bar(ui, &format!("Moved ram pins ({})", pins.len()));
                for (n, v) in pins { ui.horizontal(|ui| { ui.label(n); ui.label(RichText::new(v.to_string()).size(10.5).color(DIM)); if ui.small_button("reset").on_hover_text("Put the pin back where the model has it").clicked() { acts.push(Do::ResetPin(n.clone())); } }); }
                ui.label(RichText::new("A pin is the origin of a model part. Moving it moves the part's pivot and leaves its shape where it is.").size(10.5).color(DIM));
            }
            ui.add_space(8.0); section_bar(ui, "Scripts"); self.edit_tables(ui, &["scripts"]);
            ui.add_space(8.0); section_bar(ui, "Tuning"); self.tune_editor(ui);
            ui.add_space(12.0);
        });
        if changed { self.commit(proj); }
        let ctx = ui.ctx().clone();
        self.mod_acts(&ctx, acts);
    }

    fn mod_acts(&mut self, ctx: &egui::Context, acts: Vec<Do>) {
        for a in acts {
            match a {
                Do::Switch(i) => match self.api(Method::Post, "/api/item/switch", &json!({"index": i})) { Ok(st) => self.adopt(st, None), Err(e) => self.say(e, true) },
                Do::Move(i, to) => match self.api(Method::Post, "/api/item/move", &json!({"index": i, "to": to})) { Ok(st) => { self.state = st; self.dirty = true; } Err(e) => self.say(e, true) },
                Do::Remove(i) => self.confirm = Some(Confirm::RemoveItem(i)),
                Do::AddBlank => match self.api(Method::Post, "/api/item/add", &json!({})) { Ok(st) => { self.go(super::dock::Pane::ModInfo); self.adopt(st, Some("Added a blank item.".into())); } Err(e) => self.say(e, true) },
                Do::AddFrom(mode) => { self.open_mode = mode; self.open_dialog(super::dialogs::Kind::Open); }
                Do::AddFromSelection { attachment } => {
                    let objs = &self.scene.objects;
                    let names: Vec<String> = self.selection().iter().filter_map(|&i| objs.get(i).map(|o| o.name.clone())).collect();
                    if names.is_empty() { self.say("Select some parts first.", true); continue; }
                    let nm: String = names[0].split(|c: char| c == '_' || c == '.').next().unwrap_or("new item").to_string();
                    self.new_item = Some(NewItem { name: if nm.is_empty() { "new item".into() } else { nm }, leave_out: self.project()["source"]["kind"] == "blend", attachment, names, starter: 0 });
                }
                Do::Branch(b) => match self.api(Method::Post, "/api/branch", &json!({"branch": b})) { Ok(st) => { self.state = st; self.say(format!("Built for {}.", b), false); } Err(e) => self.say(e, true) },
                Do::Rescan => {
                    let s = &self.project()["source"];
                    let body = json!({"forward": s["forward"], "scale": s["scale"]});
                    self.start(ctx, JobKind::Rescan, "/api/rescan", body, "Reading the .blend in Blender…");
                }
                Do::Auto => match self.api(Method::Get, "/api/templates", &Value::Null) {
                    Ok(t) => {
                        let list = t["templates"].as_array().map(|a| a.iter().map(|x| (x["id"].as_str().unwrap_or("").to_string(), x["title"].as_str().unwrap_or("").to_string(), x["desc"].as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
                        let sug = t["suggested"].as_str().unwrap_or("").to_string();
                        self.auto_dlg = Some(AutoDlg { templates: list, pick: sug.clone(), suggested: sug });
                    }
                    Err(e) => self.say(e, true),
                },
                Do::ResetPin(n) => {
                    let mut p = self.project().clone();
                    if let Some(o) = p["pins"].as_object_mut() { o.remove(&n); if o.is_empty() { p.as_object_mut().map(|m| m.remove("pins")); } }
                    self.commit(p);
                    match self.api(Method::Post, "/api/rescene", &json!({})) { Ok(_) => self.reload_scene(false), Err(e) => self.say(e, true) }
                }
                Do::Conversion => self.conv_open = true,
            }
        }
    }

    /// The auto-setup picker.
    pub(super) fn auto_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.auto_dlg.take() else { return };
        let (mut go, mut cancel) = (false, false);
        let mut open = true;
        egui::Window::new("Auto-setup: what kind of machine is this?").id(egui::Id::new("autosetup")).open(&mut open).collapsible(false).resizable(true).default_width(520.0).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label(RichText::new("Builds the parts, body, tracks, seat, engine, controls and drive for that kind of machine from the model. Everything it makes is a guess to tune. This replaces the current parts and item.").size(11.5).color(DIM));
            ui.add_space(6.0);
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for (id, title, desc) in &d.templates {
                    egui::Frame::new().fill(BG).stroke(egui::Stroke::new(1.0, if d.pick == *id { ACC } else { LINE })).corner_radius(6).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let r = ui.radio(d.pick == *id, RichText::new(title).strong());
                        if r.clicked() { d.pick = id.clone(); }
                        if *id == d.suggested { ui.label(RichText::new("suggested for this model").size(10.5).color(ACC)); }
                        ui.label(RichText::new(desc).size(11.0).color(DIM));
                    });
                    ui.add_space(4.0);
                }
            });
            ui.add_space(6.0);
            button_row(ui, |ui| {
                if primary(ui, "Build it").clicked() { go = true; }
                if ui.button("Cancel").clicked() { cancel = true; }
            });
        });
        if go {
            match self.api(Method::Post, "/api/auto", &json!({"template": d.pick})) { Ok(st) => self.adopt(st, Some("Set up from the template. Everything it made is a guess to tune.".into())), Err(e) => self.say(e, true) }
            return;
        }
        if open && !cancel { self.auto_dlg = Some(d); }
    }

    /// "New item from these parts".
    pub(super) fn new_item_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.new_item.take() else { return };
        let blend = self.project()["source"]["kind"] == "blend";
        let (mut go, mut cancel) = (false, false);
        let mut open = true;
        egui::Window::new(if d.attachment { "New attachment from the selection" } else { "New item from the selection" }).id(egui::Id::new("newitem")).open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new(format!("A new item of this mod, made from the same model with only the {} selected part{} as one body (box fitted to them). Add its seat, engine and the rest from there.", d.names.len(), if d.names.len() == 1 { "" } else { "s" })).size(11.5).color(DIM));
            ui.add_space(6.0);
            ui.label(RichText::new("Name").size(11.5).color(DIM));
            ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(f32::INFINITY));
            ui.add_space(4.0);
            ui.horizontal(|ui| { ui.label(RichText::new("Start with").size(11.5).color(DIM)); egui::ComboBox::from_id_salt("starter").selected_text(["the one body", "a flap on a hinge", "two jaws on hinges (a claw)"][d.starter]).show_ui(ui, |ui| { for (k, t) in ["the one body", "a flap on a hinge", "two jaws on hinges (a claw)"].iter().enumerate() { ui.selectable_value(&mut d.starter, k, *t); } }); });
            ui.label(RichText::new("A flap or jaws come with their joints, controls and rams: place them on the model from there.").size(10.5).color(DIM));
            ui.add_space(4.0);
            if blend { ui.checkbox(&mut d.leave_out, "leave these parts out of the current item"); } else { ui.label(RichText::new("This item's model is a packed mesh, so the parts stay in it; the new item draws the selected ones.").size(10.5).color(DIM)); }
            ui.add_space(8.0);
            button_row(ui, |ui| { if primary(ui, "Make the item").clicked() { go = true; } if ui.button("Cancel").clicked() { cancel = true; } });
        });
        if go { self.make_item(&d); return; }
        if open && !cancel { self.new_item = Some(d); }
    }

    fn make_item(&mut self, d: &NewItem) {
        let from = self.state["activeItem"].as_u64().unwrap_or(0);
        let name = if d.name.trim().is_empty() { "New item" } else { d.name.trim() };
        let st = match self.api(Method::Post, "/api/item/add", &json!({"fromActive": name})) { Ok(s) => s, Err(e) => { self.say(e, true); return; } };
        let to = st["activeItem"].as_u64().unwrap_or(0);
        self.adopt(st, None);
        self.go(super::dock::Pane::ModInfo);
        let objs = self.scene.objects.clone();
        let keep: Vec<usize> = (0..objs.len()).filter(|&i| d.names.contains(&objs[i].name)).collect();
        let mut p = self.project().clone();
        if p["source"]["kind"] == "blend" { let drop: Vec<String> = objs.iter().filter(|o| !d.names.contains(&o.name)).map(|o| o.name.clone()).collect(); outliner::assign_part(&mut p, &drop, None); }
        if let Err(e) = outliner::new_body(&mut p, &objs, &keep, "hull", None, "hinge") { self.say(e, true); return; }
        if d.attachment {
            if let Some(b) = outliner::union_box(&objs, &keep) {
                let r = |v: f32| (v as f64 * 1000.0).round() / 1000.0;
                p["item"]["hooks"] = json!({"bar": [r((b[0][0] + b[1][0]) / 2.0), r(b[1][1]), r((b[0][2] + b[1][2]) / 2.0)], "ear_x": 0.5, "seat_radius": 0.05});
            }
        }
        outliner::add_starter(&mut p, d.starter);
        self.commit(p);
        if d.leave_out && self.project()["source"]["kind"] == "blend" {
            if let Ok(st) = self.api(Method::Post, "/api/item/switch", &json!({"index": from})) {
                self.adopt(st, None);
                let mut p = self.project().clone();
                outliner::assign_part(&mut p, &d.names, None);
                self.commit(p);
                if let Ok(st) = self.api(Method::Post, "/api/item/switch", &json!({"index": to})) { self.adopt(st, None); }
            }
        }
        self.go(super::dock::Pane::ModInfo);
        self.say(format!("New item “{}”: one body from {} part{}.", name, d.names.len(), if d.names.len() == 1 { "" } else { "s" }), false);
    }

    /// Ask before removing an item or closing a project that has unsaved changes.
    pub(super) fn confirm_window(&mut self, ctx: &egui::Context) {
        let Some(c) = self.confirm.take() else { return };
        let (title, text, button) = match &c {
            Confirm::RemoveItem(i) => { let n = self.state["items"][*i]["name"].as_str().or(self.state["items"][*i]["id"].as_str()).unwrap_or("this item").to_string(); ("Remove item", format!("Remove “{}” from this mod? Its model and settings are dropped from the project (the files on disk are not touched).", n), "Remove") }
            Confirm::CloseDoc(i) => { let n = self.state["docs"][*i]["name"].as_str().unwrap_or("this project").to_string(); ("Close project", format!("“{}” has changes that are not saved. Close it and lose them?", n), "Close without saving") }
        };
        let (mut yes, mut no) = (false, false);
        egui::Window::new(title).id(egui::Id::new("confirm")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.label(text);
            ui.add_space(8.0);
            button_row(ui, |ui| { if primary(ui, button).clicked() { yes = true; } if ui.button("Cancel").clicked() { no = true; } });
        });
        if yes {
            match c {
                Confirm::RemoveItem(i) => match self.api(Method::Post, "/api/item/remove", &json!({"index": i})) { Ok(st) => self.adopt(st, Some("Item removed.".into())), Err(e) => self.say(e, true) },
                Confirm::CloseDoc(i) => self.close_doc(i),
            }
        } else if !no { self.confirm = Some(c); }
    }

    /// The conversion report of a mod that was written for format 1.
    pub(super) fn conversion_window(&mut self, ctx: &egui::Context) {
        if !self.conv_open { return; }
        let cv = self.project()["conversion"].clone();
        if !cv["entries"].is_array() { self.conv_open = false; return; }
        let errs: Vec<Value> = self.state["findings"].as_array().map(|a| a.iter().filter(|f| f["level"] == "error").cloned().collect()).unwrap_or_default();
        let mut open = true;
        let mut copy = false;
        egui::Window::new(if cv["kind"] == "drawbar" { "Converted: drawbar to tow eye" } else { "Converted from format 1" }).id(egui::Id::new("conversion")).open(&mut open).collapsible(false).resizable(true).default_size([620.0, 480.0]).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label(RichText::new(if cv["kind"] == "drawbar" { "This item had a [drawbar], which the game no longer reads: it was rewritten with a [tow_eye] as it was opened (the drawbar a box of the frame, the jack rows and a step script). Nothing is saved yet: look through this, then use Checks and File > Save project." } else { "This mod was written for mod format 1. It was converted to format 2 as it was opened. Nothing is saved yet: look through this, then use Checks and File > Save project." }).size(11.5).color(DIM));
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| { for (st, n) in cv["counts"].as_object().into_iter().flatten() { ui.label(RichText::new(format!("{} {}", n, if st == "dropped" { "not converted" } else { st })).size(11.5).color(if st == "dropped" { ERR } else if st == "converted" { ACC } else { WARN })); } });
            if errs.is_empty() { ui.label(RichText::new("After conversion the checker finds no problems. That is not the same as the machine behaving as it did: check the notes below.").size(11.5).color(ACC)); }
            else { ui.label(RichText::new(format!("After conversion the checker still finds {} problem{}:", errs.len(), if errs.len() == 1 { "" } else { "s" })).color(WARN)); for f in errs.iter().take(8) { ui.label(RichText::new(format!("{}: {}", f["where"].as_str().unwrap_or(""), f["msg"].as_str().unwrap_or(""))).size(11.0).color(ERR)); } }
            ui.add_space(4.0);
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                for (st, title) in [("dropped", "Not converted"), ("approximated", "Approximated"), ("changed", "Changed"), ("added", "Added"), ("converted", "Converted")] {
                    let es: Vec<&Value> = cv["entries"].as_array().unwrap().iter().filter(|e| e["status"] == st).collect();
                    if es.is_empty() { continue; }
                    let n: u64 = es.iter().map(|e| e["count"].as_u64().unwrap_or(1)).sum();
                    egui::CollapsingHeader::new(format!("{}  {}", title, n)).default_open(st != "converted").show(ui, |ui| {
                        for e in es { ui.label(format!("{}{}{}", e["from"].as_str().unwrap_or("—"), e["to"].as_str().map(|t| format!("  →  {}", t)).unwrap_or_default(), if e["count"].as_u64().unwrap_or(1) > 1 { format!("  ×{}", e["count"]) } else { String::new() })); if let Some(n) = e["note"].as_str().filter(|n| !n.is_empty()) { ui.label(RichText::new(n).size(10.5).color(DIM)); } }
                    });
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| { if ui.button("Copy the report").clicked() { copy = true; } });
        });
        if copy {
            let mut s = format!("Converted from mod format 1 to format 2\n\n");
            for e in cv["entries"].as_array().into_iter().flatten() { s.push_str(&format!("{}  {}{}  {}\n", e["status"].as_str().unwrap_or(""), e["from"].as_str().unwrap_or(""), e["to"].as_str().map(|t| format!(" -> {}", t)).unwrap_or_default(), e["note"].as_str().unwrap_or(""))); }
            ctx.copy_text(s);
            self.say("Copied.", false);
        }
        if !open { self.conv_open = false; }
    }
}

// ---- documents, the project library, and starting a vehicle ----

impl App {
    /// The strip above the view: one tab per open project (the name, a dot when it has unsaved changes, a ✕ when there are several).
    pub(super) fn doc_tabs(&mut self, ui: &mut egui::Ui) {
        let docs = self.state["docs"].as_array().cloned().unwrap_or_default();
        let cur = self.state["doc"].as_u64().unwrap_or(0) as usize;
        let mut switch: Option<usize> = None;
        let mut close: Option<usize> = None;
        ui.horizontal_centered(|ui| {
            ui.add_space(8.0);
            if docs.len() <= 1 {
                ui.add_space(4.0);
                ui.label(self.name());
                if self.dirty { ui.label(RichText::new("●").size(8.0).color(ACC)); }
                return;
            }
            for (i, d) in docs.iter().enumerate() {
                let on = i == cur;
                let name = d["name"].as_str().unwrap_or("Untitled");
                let dirty = if on { self.dirty } else { self.doc_dirty.get(&i).copied().unwrap_or(false) };
                let galley = ui.painter().layout_no_wrap(name.to_string(), egui::FontId::proportional(12.5), FG);
                let w = galley.size().x + 44.0;
                let (r, resp) = ui.allocate_exact_size(egui::vec2(w, 26.0), Sense::click());
                if on { ui.painter().rect_filled(r, 4.0, BG4); ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(r.left(), r.bottom() - 2.0), egui::vec2(r.width(), 2.0)), 0.0, ACC); } else if resp.hovered() { ui.painter().rect_filled(r, 4.0, BG3); }
                ui.painter().text(egui::pos2(r.left() + 10.0, r.center().y), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(12.5), if on { egui::Color32::WHITE } else { FG });
                let x = egui::Rect::from_center_size(egui::pos2(r.right() - 13.0, r.center().y), egui::vec2(18.0, 18.0));
                let xr = ui.interact(x, ui.id().with(("closedoc", i)), Sense::click());
                if dirty && !xr.hovered() { ui.painter().circle_filled(x.center(), 3.5, ACC); } else { draw_icon(ui.painter(), x.center(), Icon::Cross, if xr.hovered() { ERR } else { DIM }); }
                if xr.on_hover_text("Close this project").clicked() { close = Some(i); } else if resp.clicked() && !on { switch = Some(i); }
            }
        });
        if let Some(i) = close { self.ask_close_doc(i); }
        if let Some(i) = switch { self.doc_switch(i); }
    }

    fn doc_switch(&mut self, i: usize) {
        let cur = self.state["doc"].as_u64().unwrap_or(0) as usize;
        self.doc_dirty.insert(cur, self.dirty);
        match self.api(Method::Post, "/api/doc/switch", &json!({"index": i})) {
            Ok(st) => { self.adopt(st, None); self.dirty = self.doc_dirty.get(&i).copied().unwrap_or(false); }
            Err(e) => self.say(e, true),
        }
    }

    pub(super) fn ask_close_doc(&mut self, i: usize) {
        let cur = self.state["doc"].as_u64().unwrap_or(0) as usize;
        let dirty = if i == cur { self.dirty } else { self.doc_dirty.get(&i).copied().unwrap_or(false) };
        if dirty { self.confirm = Some(Confirm::CloseDoc(i)); } else { self.close_doc(i); }
    }

    pub(super) fn close_doc(&mut self, i: usize) {
        match self.api(Method::Post, "/api/doc/close", &json!({"index": i})) {
            Ok(st) => {
                let m: std::collections::HashMap<usize, bool> = self.doc_dirty.iter().filter(|(k, _)| **k != i).map(|(k, v)| (if *k > i { *k - 1 } else { *k }, *v)).collect();
                self.doc_dirty = m;
                let now = st["doc"].as_u64().unwrap_or(0) as usize;
                self.adopt(st, None);
                self.dirty = self.doc_dirty.get(&now).copied().unwrap_or(false);
            }
            Err(e) => self.say(e, true),
        }
    }

    /// Ask for the parts' item: a name, whether to leave them out of this item.
    pub(super) fn begin_new_item(&mut self, names: Vec<String>, attachment: bool) {
        if names.is_empty() { self.say("Select some parts first.", true); return; }
        let nm = names[0].split(|c: char| c == '_' || c == '.').next().unwrap_or("new item").to_string();
        self.new_item = Some(NewItem { name: if nm.is_empty() { "new item".into() } else { nm }, leave_out: self.project()["source"]["kind"] == "blend", attachment, names, starter: 0 });
    }

    /// New vehicle from a .blend, or a built mod: which game build first (when the two differ), then the file.
    pub(super) fn new_vehicle_window(&mut self, ctx: &egui::Context) {
        let Some((kind, mut b)) = self.new_vehicle else { return };
        let branches = &self.schema["branches"];
        let differ = branches["stable"]["build"] != branches["staging"]["build"];
        let builds: Vec<String> = ["staging", "stable"].iter().map(|n| format!("{}  (build {})", n, branches[*n]["build"].as_str().map(String::from).unwrap_or_else(|| branches[*n]["build"].to_string()))).collect();
        let go_with = |app: &mut App, b: usize| {
            let br = ["staging", "stable"][b].to_string();
            app.open_mode = if kind == 0 { dialogs_mode_vehicle(br) } else { dialogs_mode_mod(br) };
            app.open_dialog(super::dialogs::Kind::Open);
        };
        if !differ { self.new_vehicle = None; go_with(self, 1); return; }
        let (mut go, mut cancel) = (false, false);
        let mut open = true;
        egui::Window::new(if kind == 0 { "New vehicle" } else { "Open a built mod" }).id(egui::Id::new("newvehicle")).open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new(if kind == 0 { "Which game build is this vehicle for? You can change it later under Mod Info." } else { "Which game build is this mod for? Its Checks are made for that build, and a mod written for format 1 is converted for it. You can change it later under Mod Info." }).size(11.5).color(DIM));
            ui.add_space(6.0);
            for (i, l) in builds.iter().enumerate() { ui.radio_value(&mut b, i, l.as_str()); }
            ui.add_space(8.0);
            button_row(ui, |ui| { if primary(ui, if kind == 0 { "Choose the Blender file…" } else { "Choose the mod…" }).clicked() { go = true; } if ui.button("Cancel").clicked() { cancel = true; } });
        });
        if go { self.new_vehicle = None; go_with(self, b); return; }
        self.new_vehicle = if open && !cancel { Some((kind, b)) } else { None };
    }

    /// The projects opened before: open one, take one off the list.
    pub(super) fn library_window(&mut self, ctx: &egui::Context) {
        if !self.library_open { return; }
        let recent: Vec<Value> = self.state["settings"]["recent"].as_array().cloned().unwrap_or_default();
        let mut open = true;
        let (mut pick, mut remove, mut browse): (Option<String>, Option<String>, bool) = (None, None, false);
        egui::Window::new("Project library").id(egui::Id::new("library")).open(&mut open).collapsible(false).resizable(true).default_size([560.0, 420.0]).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.horizontal(|ui| { ui.label(RichText::new("Everything you opened lately. Click one to open it.").size(11.5).color(DIM)); button_row(ui, |ui| { if ui.button("Open a file…").clicked() { browse = true; } }); });
            ui.add_space(4.0);
            if recent.is_empty() { ui.label(RichText::new("Nothing opened yet.").color(DIM)); }
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for r in &recent {
                    let (p, exists) = (r["path"].as_str().unwrap_or(""), r["exists"] == true);
                    let n = r["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(p.rsplit(['/', '\\']).next().unwrap_or(p));
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.0), Sense::click());
                    if resp.hovered() && exists { ui.painter().rect_filled(rect, 4.0, BG3); }
                    ui.painter().text(egui::pos2(rect.left() + 10.0, rect.top() + 12.0), egui::Align2::LEFT_CENTER, n, egui::FontId::proportional(13.0), if exists { FG } else { DIM });
                    ui.painter().text(egui::pos2(rect.left() + 10.0, rect.top() + 28.0), egui::Align2::LEFT_CENTER, p, egui::FontId::proportional(10.5), DIM);
                    ui.painter().text(egui::pos2(rect.right() - 36.0, rect.center().y), egui::Align2::RIGHT_CENTER, r["kind"].as_str().unwrap_or(""), egui::FontId::proportional(11.0), DIM);
                    let x = egui::Rect::from_center_size(egui::pos2(rect.right() - 14.0, rect.center().y), egui::vec2(18.0, 18.0));
                    let xr = ui.interact(x, ui.id().with(("librm", p)), Sense::click());
                    draw_icon(ui.painter(), x.center(), Icon::Cross, if xr.hovered() { ERR } else { DIM });
                    if xr.on_hover_text("Remove from the list").clicked() { remove = Some(p.to_string()); } else if resp.clicked() && exists { pick = Some(p.to_string()); }
                }
            });
        });
        if let Some(p) = remove { if let Ok(v) = self.api(Method::Post, "/api/recent", &json!({"path": p, "remove": true})) { self.state = v; } }
        if browse { self.library_open = false; self.open_dialog(super::dialogs::Kind::Open); return; }
        if let Some(p) = pick { self.library_open = false; self.start_open(ctx, &p); return; }
        if !open { self.library_open = false; }
    }
}

fn dialogs_mode_vehicle(b: String) -> super::dialogs::OpenMode { super::dialogs::OpenMode::Vehicle(b) }
fn dialogs_mode_mod(b: String) -> super::dialogs::OpenMode { super::dialogs::OpenMode::Mod(b) }

// ---- the export options ----

impl App {
    /// How the mesh is packed and the optional extras (kept in the project's `export`): the packer, the walk surface, the far copy, the GLB.
    pub(super) fn export_options(&mut self, ui: &mut egui::Ui) {
        let proj = self.project().clone();
        if proj["item"].is_null() { return; }
        let mut p2 = proj.clone();
        let ex = &proj["export"];
        let (tools, uv) = (self.state["official"]["tools"].as_str().map(String::from), self.state["official"]["uv"].as_str().map(String::from));
        let blend = proj["source"]["kind"] == "blend";
        let packer = ex["packer"].as_str().map(String::from).unwrap_or_else(|| if ex["official"] == false { "builtin".into() } else { "auto".into() });
        let using_official = packer == "official" || (packer == "auto" && tools.is_some());
        let mut changed = false;
        if !p2["export"].is_object() { p2["export"] = json!({}); }
        if blend {
            ui.label(RichText::new("Mesh packer").size(11.5).color(DIM));
            let names = [("auto", if tools.is_some() { "Automatic (the developers' tools are here, so they are used)" } else { "Automatic (built-in writer)" }), ("builtin", "Built-in writer"), ("official", "Developers' tools (mod_build.py)")];
            egui::ComboBox::from_id_salt("packer").selected_text(names.iter().find(|(k, _)| *k == packer).map_or("", |(_, l)| *l)).width(250.0).show_ui(ui, |ui| {
                for (k, l) in names { if k == "official" && tools.is_none() { continue; } if ui.selectable_label(packer == k, l).clicked() { p2["export"]["packer"] = json!(k); p2["export"].as_object_mut().map(|o| o.remove("official")); changed = true; } }
            });
            ui.label(RichText::new(if using_official { format!("Using the developers' packer ({}): the model goes out as a GLB and their tool makes the .mesh, with the checks the game makes.", tools.clone().unwrap_or_default()) } else { "Using this program's own writer: it makes the .mesh itself and checks it against the game's limits.".to_string() }).size(10.5).color(DIM));
            ui.add_space(4.0);
        }
        let mut tick = |ui: &mut egui::Ui, key: &str, label: &str, help: &str, p2: &mut Value, changed: &mut bool| {
            let mut v = ex[key].as_bool().unwrap_or(false);
            if ui.checkbox(&mut v, label).changed() { p2["export"][key] = json!(v); *changed = true; }
            ui.label(RichText::new(help).size(10.5).color(DIM));
        };
        // both are made by the editor itself (`walkfit.rs`, `farcopy.rs`): no developers' tools, uv or Python
        tick(ui, "walk", "Make the walk surface", "Lets a player on foot stand on the machine. Needs `walk = \"<name>.walk.toml\"` in the item's [model].", &mut p2, &mut changed);
        if ex["walk"].as_bool().unwrap_or(false) {
            for (key, label, hint) in [("walk_skip", "Leave out parts (|-separated names; ^start, end$)", "cab_|^mirror"), ("walk_drawn", "Bodies held to their drawn shape (comma separated: a bucket, a boom)", "bucket, stick")] {
                let mut t = ex[key].as_str().unwrap_or("").to_string();
                ui.label(RichText::new(label).size(10.5).color(DIM));
                if ui.add(egui::TextEdit::singleline(&mut t).hint_text(hint).desired_width(f32::INFINITY)).changed() { p2["export"][key] = json!(t); changed = true; }
            }
        }
        tick(ui, "coarse", "Make the far copy", "A cheaper model for distance. Made again whenever the mesh changes.", &mut p2, &mut changed);
        if blend && using_official { tick(ui, "keep_glb", "Keep the GLB beside the mesh", "The GLB is the input to the developers' packer.", &mut p2, &mut changed); }
        ui.add_space(6.0);
        if changed { self.commit(p2); }
    }
}
