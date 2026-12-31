//! Script templates: a `.luau` file whose first lines describe it and name what to fill in. The built-in ones are in `assets/templates`; yours are the `.luau`
//! files in the `templates` folder next to the settings. Applying one asks for each parameter, puts the text in the item's script slot and adds the tuning
//! figures it reads.
//!
//! ```text
//! -- template: Wheel spin
//! -- slot: render
//! -- describe: what it does
//! -- param: left_part = tag_wheel_l | what to enter (the default comes first)
//! -- tune: tag_radius = 0.5 0.1 2 | value, lowest, highest, then what it is
//! ... the script, `{{left_part}}` stands for a parameter ...
//! ```
use super::scripts;
use super::theme::*;
use super::ui::*;
use eframe::egui::{self, RichText};
use serde_json::{json, Value};
use std::path::PathBuf;
pub use crate::snippets::{fill, parse, Template};

const BUILT_IN: [&str; 7] = [include_str!("../../assets/templates/wheel_spin.luau"), include_str!("../../assets/templates/ram_limit_toast.luau"), include_str!("../../assets/templates/seatless_run.luau"), include_str!("../../assets/templates/attachment_toast.luau"), include_str!("../../assets/templates/tow_jack.luau"), include_str!("../../assets/templates/gearbox_lever.luau"), include_str!("../../assets/templates/semi_tractor_fifth_wheel.luau")];

fn folder() -> PathBuf { crate::settings::templates_dir() }

/// The built-in templates, then yours (a file that does not parse is skipped).
pub fn all() -> Vec<Template> {
    let mut out: Vec<Template> = BUILT_IN.iter().filter_map(|t| parse(t, true)).collect();
    if let Ok(rd) = std::fs::read_dir(folder()) {
        let mut files: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().map_or(false, |x| x == "luau")).collect();
        files.sort();
        for f in files { if let Some(t) = std::fs::read_to_string(&f).ok().and_then(|s| parse(&s, false)) { out.push(t); } }
    }
    out
}

/// Put a filled template into the project: the item's script slot gets the text (the slot is started when it has none) and the figures it reads join `[tune]`
/// when they are not there. Returns the file the script went to.
pub fn apply(project: &mut Value, t: &Template, values: &[(String, String)]) -> String {
    if super::scripts::slots(&project["item"]).iter().all(|s| s.0 != t.slot) { super::scripts::add(project, &t.slot); }
    let file = project["item"]["scripts"][t.slot.as_str()].as_str().unwrap_or("").to_string();
    if !project["scriptsText"].is_object() { project["scriptsText"] = json!({}); }
    project["scriptsText"][file.as_str()] = json!(fill(t, values));
    for (n, [v, lo, hi], _) in &t.tune {
        if project["item"]["tune"].get(n.as_str()).is_none() {
            if !project["item"]["tune"].is_object() { project["item"]["tune"] = json!({}); }
            project["item"]["tune"][n.as_str()] = json!({"value": v, "min": lo, "max": hi});
        }
    }
    file
}

/// Save text as one of your templates (the name becomes the file name).
pub fn save_user(text: &str) -> Result<PathBuf, String> {
    let t = parse(text, false).ok_or("A template starts with `-- template: name` and `-- slot: step|render|cab`.")?;
    let stem: String = t.name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let dir = folder();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}.luau", stem));
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_templates_parse_and_name_their_slot_and_figures() {
        let all: Vec<Template> = BUILT_IN.iter().filter_map(|t| parse(t, true)).collect();
        assert_eq!(all.len(), 7);
        let w = &all[0];
        assert_eq!((w.name.as_str(), w.slot.as_str()), ("Wheel spin", "render"));
        assert_eq!(w.params.len(), 2);
        assert_eq!(w.params[0], ("left_part".to_string(), "tag_wheel_l".to_string(), "the model part of the left wheel".to_string()));
        assert_eq!(w.tune[0].0, "tag_radius");
        assert!(w.body.starts_with("--!strict") && w.body.contains("{{left_part}}") && !w.body.contains("-- param"));
    }

    #[test]
    fn the_new_templates_only_call_what_the_games_api_has_and_fill_in() {
        let all: Vec<Template> = BUILT_IN.iter().filter_map(|t| parse(t, true)).collect();
        for t in &all {
            let vals: Vec<(String, String)> = t.params.iter().map(|(n, d, _)| (n.clone(), d.clone())).collect();
            let text = fill(t, &vals);
            assert!(!text.contains("{{"), "{}: a parameter is left unfilled", t.name);
            assert!(crate::scriptapi::unknown_machine_calls(&text).is_empty(), "{}: {:?}", t.name, crate::scriptapi::unknown_machine_calls(&text));
            assert!(crate::scriptapi::unknown_handle_methods(&text).is_empty(), "{}: {:?}", t.name, crate::scriptapi::unknown_handle_methods(&text));
        }
        let names: Vec<&str> = all.iter().map(|t| t.name.as_str()).collect();
        assert!(names.contains(&"Seatless machine: shaft, belt and intake") && names.contains(&"Towed machine: jack winds up once coupled"), "{:?}", names);
        let seatless = all.iter().find(|t| t.name.starts_with("Seatless")).unwrap();
        assert_eq!(seatless.slot, "step");
        assert_eq!(seatless.tune.len(), 2);
    }

    #[test]
    fn filling_and_applying_a_template_starts_the_slot_and_adds_its_figures() {
        let t = parse(BUILT_IN[0], true).unwrap();
        let text = fill(&t, &[("left_part".into(), "wheel_fl".into())]);
        assert!(text.contains("machine.part(\"wheel_fl\")") && text.contains("machine.part(\"tag_wheel_r\")"), "a blank value takes its default");
        let mut p = json!({"itemId": "truck", "item": {"name": "Truck"}});
        let file = apply(&mut p, &t, &[("right_part".into(), "wheel_fr".into())]);
        assert_eq!(p["item"]["scripts"]["render"], json!(file));
        assert!(p["scriptsText"][file.as_str()].as_str().unwrap().contains("wheel_fr"));
        assert_eq!(p["item"]["tune"]["tag_radius"], json!({"value": 0.5, "min": 0.1, "max": 2.0}));
        // a figure the item already has is kept as it is
        p["item"]["tune"]["tag_radius"] = json!({"value": 0.9, "min": 0.1, "max": 2.0});
        apply(&mut p, &t, &[]);
        assert_eq!(p["item"]["tune"]["tag_radius"]["value"], json!(0.9));
    }

    #[test]
    fn text_that_is_no_template_is_refused() {
        assert!(parse("local x = 1\n", false).is_none());
        assert!(parse("-- template: A\n-- slot: wings\n", false).is_none());
        assert!(parse("-- template: A\n-- slot: cab\nfunction cab(dt, fresh) end\n", false).is_some());
    }
}

/// The Script template window's state: which template, what was typed for each parameter, and the name for saving the open script.
#[derive(Default)]
pub struct Tpl { pub sel: usize, pub values: Vec<String>, pub save_name: String, pub list: Vec<Template>, pub online: Vec<crate::repo::Entry>, pub status: String, pub pending: Option<Pending> }

/// A repository request running on its own thread; its answer lands here and the window picks it up.
pub type Pending = std::sync::Arc<std::sync::Mutex<Option<Reply>>>;
pub enum Reply { List(Result<Vec<crate::repo::Entry>, String>), Fetched(Result<String, String>) }

fn ask(f: impl FnOnce() -> Reply + Send + 'static) -> Pending {
    let p: Pending = Default::default();
    let q = p.clone();
    std::thread::spawn(move || { let r = f(); *q.lock().unwrap() = Some(r); });
    p
}

impl super::App {
    /// The Templates pane (Panels → Editors → Templates, or the Scripts pane's Templates…): the built-in, your own and the online templates to browse,
    /// fill in and use.
    pub(super) fn templates_pane(&mut self, pane_ui: &mut egui::Ui) {
        let ctx = &pane_ui.ctx().clone();
        let mut st = self.tpl.take().unwrap_or_else(|| Tpl { list: all(), ..Default::default() });
        let repo_url = self.state["settings"]["repoUrl"].as_str().unwrap_or("http://127.0.0.1:8787").to_string();
        let mut open = true;
        let (mut apply, mut save) = (false, false);
        let (mut refresh, mut get): (bool, Option<String>) = (false, None);
        // an answer from the repository
        let done = st.pending.as_ref().and_then(|p| p.lock().unwrap().take());
        if let Some(r) = done {
            st.pending = None;
            match r {
                Reply::List(Ok(l)) => { st.status = format!("{} template{} on {}", l.len(), if l.len() == 1 { "" } else { "s" }, repo_url); st.online = l; }
                Reply::List(Err(e)) => { st.status = e; st.online.clear(); }
                Reply::Fetched(Ok(text)) => match save_user(&text) { Ok(_) => { st.list = all(); st.status = "Added to your templates.".into(); } Err(e) => st.status = e },
                Reply::Fetched(Err(e)) => st.status = e,
            }
        }
        if st.pending.is_some() { ctx.request_repaint_after(std::time::Duration::from_millis(100)); }
        let list_h = (pane_ui.available_height() - 90.0).max(160.0);
        pane_ui.scope(|ui| {
            egui::ScrollArea::vertical().max_height(list_h).auto_shrink([false, true]).show(ui, |ui| ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(170.0);
                    for (i, t) in st.list.iter().enumerate() {
                        if ui.selectable_label(st.sel == i, format!("{}  ({}){}", t.name, t.slot, if t.builtin { "" } else { "  ·  yours" })).clicked() && st.sel != i { st.sel = i; st.values.clear(); }
                    }
                    ui.add_space(8.0);
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Online").strong());
                        if ui.add_enabled(st.pending.is_none(), egui::Button::new("Refresh").small()).on_hover_text(format!("Ask {} for its templates", repo_url)).clicked() { refresh = true; }
                    });
                    if !st.status.is_empty() { ui.label(RichText::new(&st.status).size(10.5).color(DIM)); }
                    for e in &st.online {
                        ui.horizontal_wrapped(|ui| {
                            if ui.add_enabled(st.pending.is_none(), egui::Button::new("Add").small()).on_hover_text("Download it into your templates").clicked() { get = Some(e.id.clone()); }
                            ui.label(RichText::new(format!("{} ({}){}", e.name, e.slot, if e.author.is_empty() { String::new() } else { format!(" by {}", e.author) })).size(11.5)).on_hover_text(&e.describe);
                        });
                    }
                });
                ui.separator();
                ui.vertical(|ui| {
                    let Some(t) = st.list.get(st.sel).cloned() else { ui.label("No templates."); return };
                    if st.values.len() != t.params.len() { st.values = vec![String::new(); t.params.len()]; }
                    ui.label(RichText::new(&t.name).strong().size(14.0));
                    if !t.describe.is_empty() { ui.label(RichText::new(&t.describe).color(DIM)); }
                    ui.add_space(6.0);
                    for (i, (n, d, help)) in t.params.iter().enumerate() {
                        ui.label(RichText::new(if help.is_empty() { n.clone() } else { format!("{}: {}", n, help) }).size(11.5));
                        ui.add(egui::TextEdit::singleline(&mut st.values[i]).hint_text(d).desired_width(f32::INFINITY));
                    }
                    if !t.tune.is_empty() {
                        ui.add_space(6.0);
                        ui.label(RichText::new("Adds these tuning figures (the ones you already have are kept):").size(11.0).color(DIM));
                        for (n, [v, lo, hi], help) in &t.tune { ui.label(RichText::new(format!("{} = {} ({} to {}) {}", n, v, lo, hi, help)).size(11.0).color(DIM)); }
                    }
                    ui.add_space(8.0);
                    if primary(ui, &format!("Use in the {} script", t.slot)).on_hover_text("Replaces that script's text (Ctrl+Z brings it back)").clicked() { apply = true; }
                });
            }));
            ui.separator();
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut st.save_name).hint_text("a name for the open script").desired_width(200.0));
                if ui.button("Save the open script as a template").on_hover_text("Adds the header lines and saves it among your templates").clicked() { save = true; }
            });
            ui.label(RichText::new(format!("Your templates are the .luau files in {} (the format is described in src/native/templates.rs).", crate::settings::templates_dir().display())).size(10.5).color(DIM));
        });
        let key = self.st.lock().unwrap().settings.repo_key.clone();
        if refresh { let (u, k) = (repo_url.clone(), key.clone()); st.status = "Asking…".into(); st.pending = Some(ask(move || Reply::List(crate::repo::list(&u, k.as_deref())))); }
        if let Some(id) = get { let (u, k) = (repo_url.clone(), key.clone()); st.pending = Some(ask(move || Reply::Fetched(crate::repo::fetch(&u, &id, k.as_deref())))); st.status = "Downloading…".into(); }
        if apply {
            if let Some(t) = st.list.get(st.sel).cloned() {
                let vals: Vec<(String, String)> = t.params.iter().zip(st.values.iter()).map(|((n, _, _), v)| (n.clone(), v.clone())).collect();
                let mut p = self.project().clone();
                let file = apply_to(&mut p, &t, &vals);
                self.script_cur = Some(t.slot.clone());
                self.script_disk.remove(&file);
                self.commit(p);
                self.say(format!("{} is in the {} script.", t.name, t.slot), false);
            }
        }
        if save {
            let cur = self.script_cur.clone().or_else(|| scripts::slots(&self.project()["item"]).first().map(|s| s.0.clone()));
            let file = cur.as_ref().and_then(|k| self.project()["item"]["scripts"][k.as_str()].as_str().map(String::from));
            match (cur, file, st.save_name.trim()) {
                (Some(k), Some(f), n) if !n.is_empty() => {
                    let text = self.script_text(&f);
                    match save_user(&format!("-- template: {}\n-- slot: {}\n{}", n, k, text)) { Ok(p) => { self.say(format!("Saved {}.", p.display()), false); st.list = all(); } Err(e) => self.say(e, true) }
                }
                _ => self.say("Open a script and give the template a name first.", true),
            }
        }
        let _ = open;
        self.tpl = Some(st);
    }
}

fn apply_to(p: &mut Value, t: &Template, vals: &[(String, String)]) -> String { apply(p, t, vals) }
