//! The Audio tab: every sound a voice row names, with its waveform and what the game would refuse, a preview through the program's own player, and
//! ways to assign, replace, convert or remove it. The slots are found by walking the item's voice tables; edits go through the project (`files` maps a
//! sound's plain name to the file it comes from, so export copies it).
use serde_json::{json, Value};

/// A place in the item where one sound file is named: `obj` is a JSON pointer into the item, `key` the field, `idx` the position when the field is a list.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot { pub label: String, pub obj: String, pub key: String, pub idx: Option<usize>, pub optional: bool, pub parent: Option<(String, String, usize)> }
/// A list a sound can be appended to (a take of a klonk, a hit of a track voice).
#[derive(Clone, Debug, PartialEq)]
pub struct Add { pub label: String, pub obj: String, pub key: String, pub wrap: Option<Value>, pub single: bool }
#[derive(Clone, Debug, Default)]
pub struct Group { pub title: String, pub slots: Vec<Slot>, pub adds: Vec<Add> }

impl Slot {
    pub fn get(&self, item: &Value) -> Option<String> {
        let o = item.pointer(&self.obj)?;
        let v = match self.idx { Some(i) => &o[self.key.as_str()][i], None => &o[self.key.as_str()] };
        v.as_str().filter(|s| !s.is_empty()).map(String::from)
    }
    pub fn set(&self, item: &mut Value, name: &str) {
        let Some(o) = item.pointer_mut(&self.obj) else { return };
        match self.idx { Some(i) => { if let Some(a) = o[self.key.as_str()].as_array_mut() { if i < a.len() { a[i] = json!(name); } } } None => { o[self.key.as_str()] = json!(name); } }
    }
    /// Remove the sound: an optional field goes, a list entry is cut out (and an emptied list goes too).
    pub fn clear(&self, item: &mut Value) {
        if let Some((c, k, i)) = &self.parent {
            let Some(o) = item.pointer_mut(c) else { return };
            if *i == usize::MAX { o.as_object_mut().map(|m| m.remove(k)); return; }
            let empty = o[k.as_str()].as_array_mut().map_or(false, |a| { if *i < a.len() { a.remove(*i); } a.is_empty() });
            if empty { o.as_object_mut().map(|m| m.remove(k)); }
            return;
        }
        let Some(o) = item.pointer_mut(&self.obj) else { return };
        match self.idx {
            Some(i) => { let empty = o[self.key.as_str()].as_array_mut().map_or(false, |a| { if i < a.len() { a.remove(i); } a.is_empty() }); if empty { o.as_object_mut().map(|m| m.remove(&self.key)); } }
            None => { if self.optional { o.as_object_mut().map(|m| m.remove(&self.key)); } }
        }
    }
    pub fn removable(&self) -> bool { self.idx.is_some() || self.optional || self.parent.is_some() }
}

impl Add {
    pub fn push(&self, item: &mut Value, name: &str) {
        let Some(o) = item.pointer_mut(&self.obj) else { return };
        let elem = match &self.wrap { Some(extra) => { let mut e = extra.clone(); e["file"] = json!(name); e } None => json!(name) };
        if self.single { o[self.key.as_str()] = elem; return; }
        if !o[self.key.as_str()].is_array() { o[self.key.as_str()] = json!([]); }
        if let Some(a) = o[self.key.as_str()].as_array_mut() { a.push(elem); }
    }
}

/// The sound slots of an item, one group per voice row.
pub fn groups(item: &Value) -> Vec<Group> {
    let rows = |t: &str| item[t].as_array().cloned().unwrap_or_default();
    let name = |v: &Value, keys: &[&str]| keys.iter().find_map(|k| v[*k].as_str().filter(|s| !s.is_empty())).unwrap_or("").to_string();
    let mut out = vec![];
    let one = |g: &mut Group, label: &str, obj: String, key: &str, optional: bool| g.slots.push(Slot { label: label.into(), obj, key: key.into(), idx: None, optional, parent: None });
    let list = |g: &mut Group, label: &str, v: &Value, obj: &str, key: &str, add: &str| {
        for i in 0..v[key].as_array().map_or(0, |a| a.len()) { g.slots.push(Slot { label: format!("{} {}", label, i + 1), obj: obj.into(), key: key.into(), idx: Some(i), optional: false, parent: None }); }
        g.adds.push(Add { label: add.into(), obj: obj.into(), key: key.into(), wrap: None, single: false });
    };
    for (i, v) in rows("engine_voice").iter().enumerate().filter(|(_, v)| v.is_object()) {
        let mut g = Group { title: format!("Engine voice “{}”", name(v, &["name"])), ..Default::default() };
        let voice = format!("/engine_voice/{}", i);
        let n_loops = v["samples"].as_array().map_or(0, |a| a.len());
        for j in 0..n_loops { if v["samples"][j].is_object() { one(&mut g, &format!("loop {}", j + 1), format!("{}/samples/{}", voice, j), "file", false); g.slots.last_mut().unwrap().parent = Some((voice.clone(), "samples".into(), j)); } }
        if v["start"].is_object() { one(&mut g, "start", format!("{}/start", voice), "file", false); g.slots.last_mut().unwrap().parent = Some((voice.clone(), "start".into(), usize::MAX)); }
        if n_loops < 8 { g.adds.push(Add { label: "+ loop".into(), obj: voice.clone(), key: "samples".into(), wrap: Some(json!({"rpm": 1000})), single: false }); }
        if !v["start"].is_object() { g.adds.push(Add { label: "+ start".into(), obj: voice.clone(), key: "start".into(), wrap: Some(json!({})), single: true }); }
        out.push(g);
    }
    for (i, v) in rows("pump_voice").iter().enumerate().filter(|(_, v)| v.is_object()) {
        let mut g = Group { title: format!("Pump voice “{}”", name(v, &["name", "pump"])), ..Default::default() };
        if v["relief"].is_object() { one(&mut g, "relief valve", format!("/pump_voice/{}/relief", i), "file", false); }
        out.push(g);
    }
    for (i, v) in rows("track_voice").iter().enumerate().filter(|(_, v)| v.is_object()) {
        let mut g = Group { title: format!("Track voice “{}”", name(v, &["name"])), ..Default::default() };
        list(&mut g, "hit", v, &format!("/track_voice/{}", i), "hits", "+ hit take (soft to hard)");
        for j in 0..v["beds"].as_array().map_or(0, |a| a.len()) { if v["beds"][j].is_object() { one(&mut g, &format!("bed {}", j + 1), format!("/track_voice/{}/beds/{}", i, j), "file", false); } }
        out.push(g);
    }
    for (i, v) in rows("klonk").iter().enumerate().filter(|(_, v)| v.is_object()) {
        let mut g = Group { title: format!("Klonk “{}”", name(v, &["name"])), ..Default::default() };
        list(&mut g, "take", v, &format!("/klonk/{}", i), "files", "+ take (soft to hard)");
        out.push(g);
    }
    for (i, v) in rows("horn").iter().enumerate().filter(|(_, v)| v.is_object()) {
        let mut g = Group { title: format!("Horn “{}”", name(v, &["name"])), ..Default::default() };
        one(&mut g, "horn", format!("/horn/{}", i), "file", false);
        out.push(g);
    }
    for (i, v) in rows("loop_voice").iter().enumerate().filter(|(_, v)| v.is_object()) {
        let mut g = Group { title: format!("Loop voice “{}”", name(v, &["name"])), ..Default::default() };
        one(&mut g, "loop", format!("/loop_voice/{}", i), "file", false);
        out.push(g);
    }
    for (i, v) in rows("ram_voice").iter().enumerate().filter(|(_, v)| v.is_object()) {
        let mut g = Group { title: format!("Ram voice “{}”", name(v, &["ram"])), ..Default::default() };
        for k in ["hydraulic_raise", "hydraulic_lower"] { one(&mut g, &k.replace('_', " "), format!("/ram_voice/{}", i), k, true); }
        out.push(g);
    }
    for (i, v) in rows("bed_voice").iter().enumerate().filter(|(_, v)| v.is_object()) {
        let mut g = Group { title: format!("Bed voice “{}”", name(v, &["name", "container"])), ..Default::default() };
        let obj = format!("/bed_voice/{}", i);
        list(&mut g, "lands on frame", v, &obj, "bed_down", "+ landing take");
        list(&mut g, "lands at top", v, &obj, "bed_up", "+ top take");
        for k in ["hydraulic_raise", "hydraulic_lower"] { one(&mut g, &k.replace('_', " "), obj.clone(), k, true); }
        out.push(g);
    }
    for (i, v) in rows("jolt_voice").iter().enumerate().filter(|(_, v)| v.is_object()) {
        let mut g = Group { title: format!("Jolt voice “{}”", name(v, &["name"])), ..Default::default() };
        list(&mut g, "jolt", v, &format!("/jolt_voice/{}", i), "jolt_klonks", "+ jolt take");
        out.push(g);
    }
    for (i, v) in rows("drive_voice").iter().enumerate().filter(|(_, v)| v.is_object()) {
        let mut g = Group { title: format!("Drive voice “{}”", name(v, &["name"])), ..Default::default() };
        for k in ["brake_hiss", "park_brake", "ground_asphalt", "ground_dirt", "ground_grass", "ground_gravel", "ground_mud", "ground_snow"] { one(&mut g, &k.replace('_', " "), format!("/drive_voice/{}", i), k, true); }
        out.push(g);
    }
    out
}

/// A mod's sound has a plain name: letters, digits, `_`, `.`, `-`, ending `.wav`, at most 64 bytes.
pub fn plain_wav_name(path: &str) -> String {
    let base = path.rsplit(['/', '\\']).next().unwrap_or("sound");
    let mut n: String = base.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-') { c } else { '_' }).collect();
    if !n.to_lowercase().ends_with(".wav") { n.push_str(".wav"); }
    if n.len() > 64 { n = n[n.len() - 64..].to_string(); }
    n
}

/// Put a picked file in the project's `files` under its plain name (numbered if another file already has it) and return that name.
pub fn assign_file(project: &mut Value, path: &str) -> String {
    let name = plain_wav_name(path);
    if !project["files"].is_object() { project["files"] = json!({}); }
    let (stem, mut use_name, mut k) = (name.trim_end_matches(".wav").trim_end_matches(".WAV").to_string(), name.clone(), 2);
    while project["files"][use_name.as_str()].as_str().map_or(false, |p| p != path) { use_name = format!("{}_{}.wav", stem, k); k += 1; }
    project["files"][use_name.as_str()] = json!(path);
    use_name
}

/// How many distinct sounds the groups name, and their names.
pub fn used(item: &Value, gs: &[Group]) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for g in gs { for s in &g.slots { if let Some(n) = s.get(item) { if !v.contains(&n) { v.push(n); } } } }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item() -> Value {
        json!({"engine_voice": [{"name": "diesel", "samples": [{"file": "idle.wav"}, {"file": "high.wav"}], "start": {"file": "start.wav"}}],
               "klonk": [{"name": "bucket", "files": ["soft.wav", "hard.wav"]}, "stray"],
               "horn": [{"file": "horn.wav"}], "ram_voice": [{"ram": "boom", "hydraulic_raise": "up.wav"}]})
    }

    #[test]
    fn every_voice_row_gets_a_group_with_its_slots() {
        let it = item();
        let g = groups(&it);
        assert_eq!(g.iter().map(|g| g.title.as_str()).collect::<Vec<_>>(), ["Engine voice “diesel”", "Klonk “bucket”", "Horn “”", "Ram voice “boom”"]);
        assert_eq!(g[0].slots.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), ["loop 1", "loop 2", "start"]);
        assert_eq!(g[1].slots.len(), 2);
        assert_eq!(g[1].adds[0].label, "+ take (soft to hard)");
        assert_eq!(g[3].slots.len(), 2, "both ram directions show, the unset one empty");
        assert_eq!(g[3].slots[0].get(&it).as_deref(), Some("up.wav"));
        assert_eq!(g[3].slots[1].get(&it), None);
        assert_eq!(used(&it, &g), ["idle.wav", "high.wav", "start.wav", "soft.wav", "hard.wav", "horn.wav", "up.wav"]);
    }

    #[test]
    fn slots_set_clear_and_append_in_place() {
        let mut it = item();
        let g = groups(&it);
        g[0].slots[1].set(&mut it, "new.wav");
        assert_eq!(it["engine_voice"][0]["samples"][1]["file"], "new.wav");
        g[3].slots[1].set(&mut it, "down.wav");
        assert_eq!(it["ram_voice"][0]["hydraulic_lower"], "down.wav");
        g[3].slots[1].clear(&mut it);
        assert!(it["ram_voice"][0].get("hydraulic_lower").is_none(), "an optional sound is removed");
        assert!(g[0].slots[0].removable() && !g[2].slots[0].removable() && g[3].slots[1].removable(), "a loop and an optional sound can go, the horn can not");
        g[1].adds[0].push(&mut it, "mid.wav");
        assert_eq!(it["klonk"][0]["files"], json!(["soft.wav", "hard.wav", "mid.wav"]));
        g[1].slots[0].clear(&mut it);
        assert_eq!(it["klonk"][0]["files"], json!(["hard.wav", "mid.wav"]));
        let h = Add { label: String::new(), obj: "/horn/0".into(), key: "extra".into(), wrap: None, single: false };
        h.push(&mut it, "a.wav");
        assert_eq!(it["horn"][0]["extra"], json!(["a.wav"]), "a missing list is created");
        let last = Slot { label: String::new(), obj: "/horn/0".into(), key: "extra".into(), idx: Some(0), optional: false, parent: None };
        last.clear(&mut it);
        assert!(it["horn"][0].get("extra").is_none(), "an emptied list goes");
    }

    #[test]
    fn picked_files_get_plain_unique_names() {
        assert_eq!(plain_wav_name("/home/me/My Sounds/diesel idle (1).wav"), "diesel_idle__1_.wav");
        assert_eq!(plain_wav_name("C:\\x\\horn"), "horn.wav");
        assert!(plain_wav_name(&format!("/a/{}.wav", "x".repeat(100))).len() <= 64);
        let mut p = json!({});
        assert_eq!(assign_file(&mut p, "/a/horn.wav"), "horn.wav");
        assert_eq!(assign_file(&mut p, "/a/horn.wav"), "horn.wav", "the same file keeps its name");
        assert_eq!(assign_file(&mut p, "/b/horn.wav"), "horn_2.wav", "another file with that name is numbered");
        assert_eq!(p["files"]["horn_2.wav"], "/b/horn.wav");
    }
}

// ------------------------------------------------------------------------------------------------------------------------------ the tab

use super::theme::*;
use super::ui::*;
use super::{call, groups as tabgroups, App};
use eframe::egui::{self, RichText};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};
use crate::server::Method;

/// What a picked WAV is for.
#[derive(Clone, Debug)]
pub enum Target { Slot(Slot), Add(Add), ModOnly }

enum Do { Play(String), Stop, Pick(Target), Use(Slot, String), UseAdd(Add, String), Clear(Slot), Convert(Slot, String) }

/// The tab's own state: analyses of the sounds (None while they are being worked out), the sound playing, the picker's purpose.
pub struct State {
    cache: HashMap<String, Option<Value>>,
    tx: Sender<(String, Value)>,
    rx: Receiver<(String, Value)>,
    playing: Option<String>,
    polled: Instant,
    pub target: Option<Target>,
    mod_files: Option<(String, Vec<String>)>,
}

impl State {
    pub fn new() -> State { let (tx, rx) = channel(); State { cache: HashMap::new(), tx, rx, playing: None, polled: Instant::now(), target: None, mod_files: None } }
    /// A project was opened: forget what was known of its sounds.
    pub fn clear(&mut self) { self.cache.clear(); self.mod_files = None; self.playing = None; }
}

fn wave(ui: &mut egui::Ui, w: &[f64], bad: bool) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(160.0, 26.0), egui::Sense::hover());
    ui.painter().rect_filled(r, 3.0, BG);
    let n = w.len().max(1) as f32;
    let col = if bad { ERR } else { ACC };
    for (i, v) in w.iter().enumerate() {
        let x = r.left() + (i as f32 + 0.5) * r.width() / n;
        let h = (*v as f32 * (r.height() - 2.0)).max(1.0);
        ui.painter().line_segment([egui::pos2(x, r.center().y - h / 2.0), egui::pos2(x, r.center().y + h / 2.0)], egui::Stroke::new((r.width() / n).max(1.0), col));
    }
}

impl App {
    /// The sound files a mod can already use: the project's own and the .wav files in the mod's folder.
    fn known_sounds(&mut self, proj: &Value) -> Vec<String> {
        let mut set: Vec<String> = proj["files"].as_object().map(|o| o.keys().filter(|k| k.to_lowercase().ends_with(".wav")).cloned().collect()).unwrap_or_default();
        if proj["source"]["kind"] == "mesh" {
            if let Some(dir) = proj["source"]["path"].as_str().filter(|d| !d.is_empty()) {
                if self.aud.mod_files.as_ref().map_or(true, |m| m.0 != dir) {
                    let list = call(&self.st, Method::Get, &format!("/api/fs?path={}", enc(dir)), &Value::Null).ok()
                        .and_then(|v| v["entries"].as_array().map(|a| a.iter().filter(|e| e["dir"] != true).filter_map(|e| e["name"].as_str().map(String::from)).filter(|n| n.to_lowercase().ends_with(".wav")).collect()))
                        .unwrap_or_default();
                    self.aud.mod_files = Some((dir.to_string(), list));
                }
                if let Some((_, l)) = &self.aud.mod_files { for n in l { if !set.contains(n) { set.push(n.clone()); } } }
            }
        }
        set.sort();
        set
    }

    fn analyse(&mut self, ctx: &egui::Context, name: &str) {
        self.aud.cache.insert(name.to_string(), None);
        let (st, tx, ctx, name) = (self.st.clone(), self.aud.tx.clone(), ctx.clone(), name.to_string());
        std::thread::spawn(move || {
            let v = call(&st, Method::Post, "/api/audio", &json!({"name": name})).unwrap_or_else(|e| json!({"ok": false, "error": e, "problems": [e]}));
            let _ = tx.send((name, v));
            ctx.request_repaint();
        });
    }

    pub(super) fn audio_tab(&mut self, ui: &mut egui::Ui) {
        while let Ok((n, v)) = self.aud.rx.try_recv() { self.aud.cache.insert(n, Some(v)); }
        let proj = self.project().clone();
        if proj["item"].is_null() { ui.label(RichText::new("  Open or start a vehicle first.").color(DIM)); return; }
        let ctx = ui.ctx().clone();
        // the sound that plays is the program's own player's: ask whether it is still going
        if self.aud.playing.is_some() {
            if self.aud.polled.elapsed() > Duration::from_millis(300) {
                self.aud.polled = Instant::now();
                if call(&self.st, Method::Post, "/api/audio/status", &json!({})).map_or(true, |v| v["playing"] != true) { self.aud.playing = None; }
            }
            ctx.request_repaint_after(Duration::from_millis(300));
        }
        let gs = groups(&proj["item"]);
        let names = used(&proj["item"], &gs);
        for n in &names { if !self.aud.cache.contains_key(n) { self.analyse(&ctx, n); } }
        let known = self.known_sounds(&proj);
        let mut acts: Vec<Do> = vec![];
        let tables: Vec<&str> = tabgroups::tab_groups(1).iter().flat_map(|(_, t)| t.iter().copied()).collect();
        egui::ScrollArea::vertical().id_salt("audiobody").auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 0)).show(ui, |ui| {
                ui.columns(2, |cols| {
                    // left: the voice rows themselves
                    section_bar(&mut cols[0], "Voices");
                    cols[0].label(RichText::new("How each sound source behaves. Add a row for each, then give it sounds on the right.").size(11.5).color(DIM));
                    self.edit_tables(&mut cols[0], &tables);
                    // right: every sound they name
                    let ui = &mut cols[1];
                    section_bar(ui, "Sounds");
                    ui.label(RichText::new("The game takes mono, 16-bit PCM WAV files of 0.05 to 30 s, up to 4 MB each, 64 files and 16 MB in all. Others get a one-click converter that saves a copy next to the original.").size(11.5).color(DIM));
                    if gs.is_empty() { ui.add_space(6.0); ui.label(RichText::new("No voices yet. Add an engine voice, horn or klonk on the left, then assign its sounds here.").color(DIM)); }
                    for g in &gs {
                        ui.add_space(8.0);
                        ui.label(RichText::new(&g.title).strong());
                        for s in &g.slots { self.slot_row(ui, s, &proj["item"], &known, &mut acts); }
                        if g.slots.is_empty() && g.adds.is_empty() { ui.label(RichText::new("No sound rows yet: add its loops or files on the left and they appear here.").size(11.5).color(DIM)); }
                        if !g.adds.is_empty() {
                            ui.horizontal_wrapped(|ui| for a in &g.adds {
                                if ui.small_button(&a.label).on_hover_text("Pick a WAV to add").clicked() { acts.push(Do::Pick(Target::Add(a.clone()))); }
                                if !known.is_empty() { egui::ComboBox::from_id_salt(("addknown", &a.obj, &a.key)).selected_text("or this mod’s…").width(110.0).show_ui(ui, |ui| for k in &known { if ui.selectable_label(false, k).clicked() { acts.push(Do::UseAdd(a.clone(), k.clone())); } }); }
                            });
                        }
                    }
                    ui.add_space(10.0);
                    if ui.small_button("Add a WAV to the mod…").on_hover_text("Put a WAV in the mod's files so it can be chosen above").clicked() { acts.push(Do::Pick(Target::ModOnly)); }
                    ui.add_space(8.0);
                    section_bar(ui, "Totals");
                    let bytes: u64 = names.iter().filter_map(|n| self.aud.cache.get(n).and_then(|c| c.as_ref()).and_then(|v| v["bytes"].as_u64())).sum();
                    let pending = names.iter().any(|n| matches!(self.aud.cache.get(n), Some(None)));
                    ui.label(RichText::new(format!("{} of 64 files", names.len())).color(if names.len() > 64 { ERR } else { DIM }));
                    ui.label(RichText::new(format!("{:.2} MB of 16 MB{}", bytes as f64 / 1e6, if pending { " (still counting)" } else { "" })).color(if bytes > 16_000_000 { ERR } else { DIM }));
                });
                ui.add_space(12.0);
            });
        });
        self.audio_apply(&proj, acts);
    }

    fn slot_row(&mut self, ui: &mut egui::Ui, s: &Slot, item: &Value, known: &[String], acts: &mut Vec<Do>) {
        let cur = s.get(item);
        ui.horizontal_wrapped(|ui| {
            ui.add_sized([96.0, 18.0], egui::Label::new(RichText::new(&s.label).color(DIM)).truncate());
            match &cur { Some(n) => { ui.label(RichText::new(n).strong()); } None => { ui.label(RichText::new("(none)").color(DIM)); } }
        });
        ui.horizontal_wrapped(|ui| {
            ui.add_space(96.0);
            if let Some(n) = &cur {
                let on = self.aud.playing.as_deref() == Some(n.as_str());
                if ui.small_button(if on { "Stop" } else { "Play" }).on_hover_text("Plays through the system's audio player; starting another stops this one").clicked() { acts.push(if on { Do::Stop } else { Do::Play(n.clone()) }); }
            }
            if ui.small_button(if cur.is_some() { "Replace…" } else { "Assign…" }).clicked() { acts.push(Do::Pick(Target::Slot(s.clone()))); }
            if !known.is_empty() { egui::ComboBox::from_id_salt(("known", &s.obj, &s.key, s.idx)).selected_text("this mod’s…").width(100.0).show_ui(ui, |ui| for k in known { if ui.selectable_label(cur.as_deref() == Some(k.as_str()), k).clicked() { acts.push(Do::Use(s.clone(), k.clone())); } }); }
            if s.removable() && ui.small_button("Remove").clicked() { acts.push(Do::Clear(s.clone())); }
        });
        if let Some(n) = &cur {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(96.0);
                match self.aud.cache.get(n) {
                    Some(Some(v)) if v["ok"] == true => {
                        let w: Vec<f64> = v["wave"].as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default();
                        let problems: Vec<String> = v["problems"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                        wave(ui, &w, !problems.is_empty());
                        ui.label(RichText::new(format!("{:.2} s · {} KB", v["secs"].as_f64().unwrap_or(0.0), v["bytes"].as_u64().unwrap_or(0) / 1024)).size(11.5).color(DIM));
                        if !problems.is_empty() {
                            ui.label(RichText::new(problems.join("; ")).size(11.5).color(ERR));
                            if ui.small_button("Convert to game format").on_hover_text("Writes a copy next to the original as mono 16-bit PCM").clicked() { acts.push(Do::Convert(s.clone(), n.clone())); }
                        }
                    }
                    Some(Some(v)) => { ui.label(RichText::new(v["error"].as_str().unwrap_or("missing")).size(11.5).color(ERR)); }
                    _ => { ui.label(RichText::new("checking…").size(11.5).color(DIM)); }
                }
            });
        }
        ui.add_space(2.0);
    }

    fn audio_apply(&mut self, proj: &Value, acts: Vec<Do>) {
        if acts.is_empty() { return; }
        let mut p2 = proj.clone();
        let mut changed = false;
        for a in acts {
            match a {
                Do::Stop => { let _ = call(&self.st, Method::Post, "/api/audio/stop", &json!({})); self.aud.playing = None; }
                Do::Play(n) => {
                    let _ = call(&self.st, Method::Post, "/api/audio/stop", &json!({}));
                    self.aud.playing = None;
                    match call(&self.st, Method::Post, "/api/audio/play", &json!({"name": n})) {
                        Ok(v) if v["ok"] == true => { self.aud.playing = Some(n); self.aud.polled = Instant::now(); if let Some(note) = v["previewNote"].as_str() { self.say(note, false); } }
                        Ok(v) => self.say(v["error"].as_str().unwrap_or("Cannot play that."), true),
                        Err(e) => self.say(e, true),
                    }
                }
                Do::Pick(t) => { self.aud.target = Some(t); self.open_dialog(super::dialogs::Kind::Wav); }
                Do::Use(s, n) => { s.set(&mut p2["item"], &n); changed = true; }
                Do::UseAdd(a, n) => { a.push(&mut p2["item"], &n); changed = true; }
                Do::Clear(s) => { s.clear(&mut p2["item"]); changed = true; }
                Do::Convert(s, n) => match call(&self.st, Method::Post, "/api/audio", &json!({"name": n, "fix": true})) {
                    Ok(f) => if let (Some(name), Some(path)) = (f["name"].as_str(), f["path"].as_str()) {
                        if !p2["files"].is_object() { p2["files"] = json!({}); }
                        p2["files"][name] = json!(path);
                        s.set(&mut p2["item"], name);
                        self.aud.cache.remove(name);
                        let note = f["note"].as_str().unwrap_or("").to_string();
                        self.say(format!("Made {}: {}", name, note), false);
                        changed = true;
                    },
                    Err(e) => self.say(e, true),
                },
            }
        }
        if changed { self.commit(p2); }
    }

    /// A WAV was picked in the browser: it goes in the project's files and where the picker was asked from.
    pub(super) fn audio_picked(&mut self, path: &str) {
        let Some(t) = self.aud.target.take() else { return };
        let mut p2 = self.project().clone();
        let name = assign_file(&mut p2, path);
        self.aud.cache.remove(&name);
        match t { Target::Slot(s) => s.set(&mut p2["item"], &name), Target::Add(a) => a.push(&mut p2["item"], &name), Target::ModOnly => {} }
        self.say(format!("Added {}", name), false);
        self.commit(p2);
    }
}

#[cfg(test)]
mod voice_tests {
    use super::*;

    #[test]
    fn an_engine_voice_can_grow_loops_and_a_start_and_lose_them_again() {
        let mut it = json!({"engine_voice": [{"name": "v"}]});
        let g = groups(&it);
        assert_eq!(g[0].adds.iter().map(|a| a.label.as_str()).collect::<Vec<_>>(), ["+ loop", "+ start"]);
        g[0].adds[0].push(&mut it, "idle.wav");
        g[0].adds[1].push(&mut it, "start.wav");
        assert_eq!(it["engine_voice"][0]["samples"], json!([{"rpm": 1000, "file": "idle.wav"}]), "a loop needs its rpm, which is filled in for the user to set");
        assert_eq!(it["engine_voice"][0]["start"]["file"], "start.wav");
        let g = groups(&it);
        assert_eq!(g[0].adds.iter().map(|a| a.label.as_str()).collect::<Vec<_>>(), ["+ loop"], "the start is there now");
        assert!(g[0].slots.iter().all(|s| s.removable()));
        g[0].slots[1].clear(&mut it);
        assert!(it["engine_voice"][0].get("start").is_none());
        g[0].slots[0].clear(&mut it);
        assert!(it["engine_voice"][0].get("samples").is_none(), "the last loop takes the list with it");
    }
}
