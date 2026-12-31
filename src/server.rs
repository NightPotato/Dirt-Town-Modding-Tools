//! The local web server: serves the embedded UI and a small JSON API. Binds to 127.0.0.1 only; every API call needs the per-run token.
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
/// How the program calls its own JSON API (`handle`): a read or a write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method { Get, Post }

use crate::{update, audio, auto, blender, check, official, project, settings};

const SCHEMA: &str = include_str!("../schema.json");

pub struct State {
    pub slots: Vec<Slot>,
    pub active: usize,
    pub project: Value,
    pub path: Option<PathBuf>,
    pub scene: Value,
    pub geom: Vec<u8>,
    pub mesh_info: Value,
    pub rig: Value,
    pub settings: settings::Settings,
    pub work: PathBuf,
    /// Every open project (a whole mod with its items). The open one lives in the fields above and its entry here is `None`.
    pub docs: Vec<Option<Doc>>,
    pub doc: usize,
}

/// A project that is open but not the one on screen.
#[derive(Default)]
pub struct Doc { pub slots: Vec<Slot>, pub active: usize, pub path: Option<PathBuf> }

pub type Reply = (u16, &'static str, Vec<u8>);

fn json_reply(v: Value) -> Reply { (200, "application/json", serde_json::to_vec(&v).unwrap()) }
fn err_reply(code: u16, m: &str) -> Reply { (code, "application/json", serde_json::to_vec(&json!({"error": m})).unwrap()) }

pub fn schema() -> Value { serde_json::from_str(SCHEMA).expect("schema.json") }

pub fn findings(st: &State) -> Vec<Value> {
    let mut f = findings_of(&st.project, &st.mesh_info);
    f.extend(mod_findings(st));
    f
}

pub fn findings_of(p: &Value, mesh_info: &Value) -> Vec<Value> {
    let schema = schema();
    let mut files: HashMap<String, PathBuf> = HashMap::new();
    for (k, v) in p["files"].as_object().cloned().unwrap_or_default() { if let Some(s) = v.as_str() { files.insert(k, s.into()); } }
    // scripts edited in the editor are kept in the project as text; the checker reads them as files
    if let Some(m) = p["scriptsText"].as_object() {
        let dir = std::env::temp_dir().join(format!("dt-inline-scripts-{}-{}", std::process::id(), p["itemId"].as_str().unwrap_or("item")));
        let _ = std::fs::create_dir_all(&dir);
        for (n, t) in m { if let Some(t) = t.as_str() { if script_name_ok(n) { let f = dir.join(n); if std::fs::write(&f, t).is_ok() { files.insert(n.clone(), f); } } } }
    }
    let mod_dir = if p["source"]["kind"] == "mesh" { p["source"]["path"].as_str().map(PathBuf::from) } else { None };
    let parts: Vec<check::PartInfo> = p["parts"].as_array().cloned().unwrap_or_default().iter().filter_map(|x| x["name"].as_str().map(|n| check::PartInfo { name: n.to_string(), parent: x["parent"].as_str().map(String::from) })).collect();
    let areas: Option<Vec<String>> = match p["source"]["kind"].as_str() {
        Some("mesh") => mesh_info["areas"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()),
        Some("blend") => { let mut v: Vec<String> = vec![]; for a in p["areas"].as_object().map(|m| m.values().filter_map(|x| x.as_str()).collect::<Vec<_>>()).unwrap_or_default() { if !a.is_empty() && !v.iter().any(|x| x == a) { v.push(a.to_string()); } } Some(v) }
        _ => None,
    };
    let branch = p["branch"].as_str().and_then(project::norm_branch).unwrap_or("staging");
    let own_rig = p.get("rigFile").filter(|r| r.is_object());
    let ctx = check::Ctx { schema: &schema, parts, areas, mod_dir: mod_dir.as_deref(), files: &files, branch, rig: own_rig };
    let mut f = check::check(&p["item"], &p["mod"], p["itemId"].as_str().unwrap_or(""), &ctx);
    // the project's own rig file (`rigFile`, written as the item's rig on export): every row against the rig tables, and what each names against the
    // model's parts, the item's [model] frames and its wheel hubs
    if crate::rigrams::has_own(p) {
        let rs = crate::rigrams::rig_schema();
        let d = &p["rigFile"];
        f.extend(check::check_rig(&rs, &schema, d));
        let names: Vec<String> = p["parts"].as_array().into_iter().flatten().filter_map(|x| x["name"].as_str().map(String::from)).collect();
        let frames = p["item"]["model"]["frames"].as_array().map_or(0, |a| a.len());
        for (w, m) in crate::rigrams::references(d, &rs, &names, frames, crate::rigrams::hub_count(&p["item"])) {
            f.push(json!({"level": "error", "where": w, "msg": m}));
        }
        if !p["item"]["model"].is_object() && d.as_object().map_or(false, |o| !o.is_empty()) {
            f.push(json!({"level": "warn", "where": "rig", "msg": "the rig file draws on the model: this item has no [model], so it is not written"}));
        }
    }
    // the part layout (blend source): what the exporter will refuse
    if p["source"]["kind"] == "blend" {
        let parts = p["parts"].as_array().cloned().unwrap_or_default();
        if parts.is_empty() { f.push(json!({"level": "error", "where": "parts", "msg": "no parts: the mesh needs at least a root part with objects assigned"})); }
        let mut seen: Vec<&str> = vec![];
        for pt in &parts {
            let n = pt["name"].as_str().unwrap_or("");
            if n.is_empty() || n.len() > 31 { f.push(json!({"level": "error", "where": "parts", "msg": format!("part name '{}' must be 1 to 31 characters", n)})); }
            if seen.contains(&n) { f.push(json!({"level": "error", "where": "parts", "msg": format!("two parts are named '{}'", n)})); }
            seen.push(n);
        }
        if let Some(a) = p["assign"].as_object() {
            for (o, v) in a { if let Some(pn) = v["part"].as_str() { if !seen.contains(&pn) { f.push(json!({"level": "error", "where": "parts", "msg": format!("object '{}' is assigned to part '{}', which does not exist", o, pn)})); } } }
        }
    }
    f
}

fn load_scene(st: &mut State, dir: &Path) -> Result<(), String> {
    st.scene = serde_json::from_slice(&std::fs::read(dir.join("scene.json")).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    st.geom = std::fs::read(dir.join("geom.bin")).map_err(|e| e.to_string())?;
    Ok(())
}

fn scan(st: &mut State) -> Result<Value, String> {
    let bb = blender::find(st.settings.blender.as_deref()).ok_or("Blender was not found. Install Blender 3.6 or newer, or set its path in Settings.")?;
    let blend = PathBuf::from(st.project["source"]["path"].as_str().unwrap_or(""));
    let dir = st.work.join("scan");
    let r = blender::run(&bb, Some(&blend), "scan", &[dir.to_string_lossy().into()], &st.work)?;
    if !r.ok { return Err(format!("Blender could not read the file:\n{}", blender::tail(&r.log, 10))); }
    load_scene(st, &dir)?;
    Ok(r.result.unwrap())
}

// ---------------------------------------------------------------- a mod holds several items
/// One item's data. The active item lives in `State`'s own fields (project, scene, geom ...); every other item is parked here.
#[derive(Default, Clone)]
pub struct Slot { pub project: Value, pub scene: Value, pub geom: Vec<u8>, pub mesh_info: Value, pub rig: Value }

/// Move the active item from `State`'s fields into its slot (the fields are left empty).
fn park(st: &mut State) {
    if st.slots.is_empty() { st.slots.push(Slot::default()); }
    let a = st.active.min(st.slots.len() - 1);
    st.slots[a] = Slot { project: std::mem::take(&mut st.project), scene: std::mem::take(&mut st.scene), geom: std::mem::take(&mut st.geom), mesh_info: std::mem::take(&mut st.mesh_info), rig: std::mem::take(&mut st.rig) };
}
fn doc_stash(st: &mut State) -> Doc { park(st); let slots = std::mem::take(&mut st.slots); Doc { slots, active: st.active, path: st.path.take() } }
fn doc_restore(st: &mut State, d: Doc) { st.slots = d.slots; unpark(st, d.active); st.path = d.path; }
fn reset_blank(st: &mut State) {
    st.slots = vec![Slot::default()]; st.active = 0; st.project = project::blank("New vehicle"); st.path = None; st.scene = empty_scene(); st.geom = vec![]; st.mesh_info = Value::Null; st.rig = Value::Null;
}
fn ensure_docs(st: &mut State) { if st.docs.is_empty() { st.docs.push(None); st.doc = 0; } st.doc = st.doc.min(st.docs.len() - 1); }
/// Put the open project aside and start a blank one next to it; returns what to undo it with.
fn doc_begin(st: &mut State) { ensure_docs(st); let d = doc_stash(st); let i = st.doc; st.docs[i] = Some(d); st.docs.push(None); st.doc = st.docs.len() - 1; reset_blank(st); }
/// Undo `doc_begin` (the open went wrong): drop the blank project and bring the other back.
fn doc_abort(st: &mut State) { let last = st.docs.len() - 1; st.docs.pop(); st.doc = last.saturating_sub(1); let d = st.docs[st.doc].take().unwrap_or_default(); doc_restore(st, d); }
fn doc_switch(st: &mut State, i: usize) -> Result<(), String> {
    ensure_docs(st); if i >= st.docs.len() { return Err(format!("no project {}", i)); } if i == st.doc { return Ok(()); }
    let d = doc_stash(st); let cur = st.doc; st.docs[cur] = Some(d);
    let t = st.docs[i].take().unwrap_or_default(); st.doc = i; doc_restore(st, t); Ok(())
}
fn doc_close(st: &mut State, i: usize) -> Result<(), String> {
    ensure_docs(st); if i >= st.docs.len() { return Err(format!("no project {}", i)); }
    if st.docs.len() == 1 { reset_blank(st); return Ok(()); }
    if i == st.doc { let t = if i > 0 { i - 1 } else { 1 }; doc_switch(st, t)?; }
    st.docs.remove(i); if st.doc > i { st.doc -= 1; } Ok(())
}
fn docs_json(st: &State) -> Value {
    let name = |p: &Value, path: &Option<PathBuf>| -> Value { let n = p["mod"]["name"].as_str().filter(|x| !x.is_empty()).or(p["item"]["name"].as_str()).unwrap_or("Untitled").to_string(); json!({"name": n, "path": path.as_ref().map(|x| x.to_string_lossy().to_string())}) };
    let n = st.docs.len().max(1);
    json!((0..n).map(|i| if i == st.doc || st.docs.is_empty() { name(&st.project, &st.path) } else { match &st.docs[i] { Some(d) => name(&d.slots[d.active.min(d.slots.len().saturating_sub(1))].project, &d.path), None => json!({"name": "Untitled"}) } }).collect::<Vec<_>>())
}
/// Make slot `i` the active item: its data moves into `State`'s fields.
fn unpark(st: &mut State, i: usize) {
    let i = i.min(st.slots.len().saturating_sub(1));
    let s = std::mem::take(&mut st.slots[i]);
    st.project = s.project; st.scene = s.scene; st.geom = s.geom; st.mesh_info = s.mesh_info; st.rig = s.rig; st.active = i;
}
fn empty_scene() -> Value { json!({"frame": "game", "objects": [], "materials": [], "empties": []}) }
fn id_of(p: &Value) -> String { p["itemId"].as_str().unwrap_or("").to_string() }
/// The projects of every item, the active one first-hand from `State`'s fields.
fn all_projects(st: &State) -> Vec<Value> { st.slots.iter().enumerate().map(|(i, s)| if i == st.active { st.project.clone() } else { s.project.clone() }).collect() }
fn items_json(st: &State) -> Value {
    json!(st.slots.iter().enumerate().map(|(i, s)| { let p = if i == st.active { &st.project } else { &s.project };
        json!({"id": p["itemId"], "name": p["item"]["name"], "kind": p["source"]["kind"]}) }).collect::<Vec<_>>())
}
/// Every item shares the mod's own details (id, name, author, version): copy the active item's to the others.
fn sync_mod(st: &mut State) {
    let m = st.project["mod"].clone(); let a = st.active;
    for (i, s) in st.slots.iter_mut().enumerate() { if i != a && s.project.is_object() { s.project["mod"] = m.clone(); } }
}
/// Give an item an id no other item in `taken` has (suffix _2, _3 ...), renaming its default mesh with it.
fn uniquify(taken: &[String], p: &mut Value) {
    let old = id_of(p); let mut id = old.clone(); let mut k = 2;
    while taken.contains(&id) { id = format!("{}_{}", old.trim_end_matches(|c: char| c == '_' || c.is_ascii_digit()).to_string().chars().take(26).collect::<String>().trim_end_matches('_'), k); k += 1; }
    if id == old { return; }
    p["itemId"] = json!(id);
    if p["item"]["model"]["file"].as_str() == Some(&format!("{}.mesh", old)) { p["item"]["model"]["file"] = json!(format!("{}.mesh", id)); }
}
/// An item's scene and geometry from its project (a .blend is read by Blender, an opened mod is read from its folder). Uses `st`'s fields as scratch.
fn slot_for(st: &mut State, mut proj: Value) -> Result<Slot, String> {
    project::fix_branch(&mut proj);
    project::strip_nulls(&mut proj["item"]);
    crate::rigrams::repair_part_names(&mut proj);
    match proj["source"]["kind"].as_str() {
        Some("blend") => { st.project = proj; scan(st)?; Ok(Slot { project: std::mem::take(&mut st.project), scene: std::mem::take(&mut st.scene), geom: std::mem::take(&mut st.geom), mesh_info: Value::Null, rig: Value::Null }) }
        Some("mesh") => {
            let dir = PathBuf::from(proj["source"]["path"].as_str().unwrap_or(""));
            let (_, geom, extra) = project::import_mod(&dir, proj["itemId"].as_str(), "staging")?;
            let (scene, geom, info) = if proj["pins"].as_object().map(|m| !m.is_empty()).unwrap_or(false) { project::mesh_scene(&proj)? } else { (extra["scene"].clone(), geom, extra["mesh"].clone()) };
            Ok(Slot { project: proj, scene, geom, mesh_info: info, rig: extra["rig"].clone() })
        }
        _ => Ok(Slot { project: proj, scene: empty_scene(), geom: vec![], mesh_info: Value::Null, rig: Value::Null }),
    }
}
fn blend_slot(st: &mut State, p: &Path) -> Result<(Slot, Vec<String>), String> {
    st.project = project::new_from_blend(p, "vehicle");
    let r = scan(st)?;
    let (proj, n) = auto::auto_setup(&st.scene, &st.project, "");
    st.project = proj;
    let mut notes = vec![format!("Read {} mesh objects and {} materials from the .blend.", r["objects"], r["materials"])];
    notes.extend(n);
    Ok((Slot { project: std::mem::take(&mut st.project), scene: std::mem::take(&mut st.scene), geom: std::mem::take(&mut st.geom), mesh_info: Value::Null, rig: Value::Null }, notes))
}
/// Every item of a mod folder, and which one to start on (`want`, else the first).
fn mod_slots(dir: &Path, want: Option<&str>, branch: &str) -> Result<(Vec<Slot>, usize), String> {
    let (first, geom, extra) = project::import_mod(dir, want, branch)?;
    let ids: Vec<String> = first["source"]["items"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let (mut slots, mut active) = (vec![], 0);
    let first_id = id_of(&first);
    let mut first_slot = Some(Slot { project: first, scene: extra["scene"].clone(), geom, mesh_info: extra["mesh"].clone(), rig: extra["rig"].clone() });
    if ids.len() <= 1 { return Ok((vec![first_slot.take().unwrap()], 0)); }
    for (i, id) in ids.iter().enumerate() {
        if *id == first_id { active = i; slots.push(first_slot.take().unwrap()); continue; }
        let (proj, geom, extra) = project::import_mod(dir, Some(id), branch)?;
        slots.push(Slot { project: proj, scene: extra["scene"].clone(), geom, mesh_info: extra["mesh"].clone(), rig: extra["rig"].clone() });
    }
    Ok((slots, active))
}
pub fn load_mod_dir(st: &mut State, dir: &Path) -> Result<(), String> { let dir = &official::find_mod_root(dir, 5).unwrap_or(dir.to_path_buf()); let (slots, a) = mod_slots(dir, None, "staging")?; st.slots = slots; unpark(st, a); Ok(()) }
/// What opening a path gives: the items, which is active, notes for the user, and the project file it came from. `st` must be parked (its fields are scratch).
fn slots_from_path(st: &mut State, path: &str, item: Option<&str>, branch: &str) -> Result<(Vec<Slot>, usize, Vec<String>, Option<PathBuf>), String> {
    let p = PathBuf::from(path);
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut notes: Vec<String> = vec![];
    let unzipped = if ext == "zip" {
        let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "mod".into());
        let d = official::unzip_mod(&p, &st.work.join("imported").join(stem))?;
        notes.push(format!("Unpacked {} to {}. Saving or exporting copies it out; the unpacked copy is temporary.", p.display(), d.display()));
        Some(d)
    } else { None };
    if unzipped.is_some() || p.is_dir() || ext == "toml" || ext == "mesh" {
        let dir = unzipped.clone().unwrap_or_else(|| if p.is_dir() { p.clone() } else { p.parent().unwrap().to_path_buf() });
        // a mod loader's package keeps the mod in a folder below its own manifest (official/<id>/): open that one
        let dir = official::find_mod_root(&dir, 5).unwrap_or(dir);
        let (slots, active) = mod_slots(&dir, item, branch)?;
        notes.push(format!("Opened the mod in {} ({} item{}). Saving writes a .dtproj; Export writes a mod folder.", dir.display(), slots.len(), if slots.len() == 1 { "" } else { "s" }));
        Ok((slots, active, notes, None))
    } else if ext == "blend" {
        let (slot, n) = blend_slot(st, &p)?; notes.extend(n);
        Ok((vec![slot], 0, notes, None))
    } else if ext == "dtproj" {
        let doc: Value = serde_json::from_slice(&std::fs::read(&p).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {}", p.display(), e))?;
        let (projs, active) = project::split_doc(doc);
        let mut slots = vec![];
        for mut pr in projs { crate::tow::upgrade_project(&mut pr); slots.push(slot_for(st, pr)?); }
        Ok((slots, active, notes, Some(p)))
    } else { Err(format!("don't know how to open '{}': pick a .blend, a .dtproj, or a mod folder", path)) }
}

fn open_path(st: &mut State, path: &str, item: Option<&str>, branch: &str) -> Result<Value, String> {
    let p = PathBuf::from(path);
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    park(st);
    let res = slots_from_path(st, path, item, branch);
    let notes = match res {
        Ok((slots, active, notes, proj_path)) => { st.slots = slots; unpark(st, active); st.path = proj_path; notes }
        Err(e) => { let a = st.active; unpark(st, a); return Err(e); }
    };
    sync_mod(st);
    st.settings.last_dir = p.parent().map(|d| d.to_string_lossy().to_string());
    {
        let kind = if ext == "blend" { "blend" } else if ext == "dtproj" { "project" } else if ext == "zip" { "zip" } else { "mod" };
        let name = st.project["item"]["name"].as_str().filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
        st.settings.add_recent(path, &name, kind);
    }
    st.settings.save();
    Ok(json!({"notes": notes}))
}
/// Add item(s) to the mod: those of `path` (a .blend, a mod folder/zip, a .dtproj), or one blank item. The first one added becomes active.
fn set_branch(st: &mut State, br: &str) { st.project["branch"] = json!(br); for sl in st.slots.iter_mut() { sl.project["branch"] = json!(br); } }
/// A new item that starts from the active item's model (its source, scene and geometry) and nothing else of it: "new item from the selection".
fn clone_slot(st: &State, name: &str) -> Slot {
    let a = st.active.min(st.slots.len().saturating_sub(1));
    let mut s = st.slots[a].clone();
    let mut model = s.project["item"]["model"].clone();
    let id = project::id_from(name);
    // a model made from a .blend is written as <id>.mesh, so the new item names its own; the rig, walk and far-copy files were made for the whole model
    if s.project["source"]["kind"] == "blend" { if let Some(m) = model.as_object_mut() { m.insert("file".into(), json!(format!("{}.mesh", id))); for k in ["rig", "walk", "coarse", "frames", "inside", "lit", "leave_out", "walk_bodies"] { m.remove(k); } } }
    s.project["item"] = json!({"name": name});
    if !model.is_null() { s.project["item"]["model"] = model; }
    s.project["itemId"] = json!(id);
    if let Some(o) = s.project.as_object_mut() { o.remove("conversion"); }
    s
}
fn add_items(st: &mut State, path: Option<&str>, from_active: Option<&str>) -> Result<Vec<String>, String> {
    let m = st.project["mod"].clone();
    let br = st.project["branch"].clone(); // an item added to a mod is for the same game build
    park(st);
    if let Some(name) = from_active {
        let mut s = clone_slot(st, name);
        let ids: Vec<String> = st.slots.iter().map(|x| id_of(&x.project)).collect();
        uniquify(&ids, &mut s.project); s.project["mod"] = m; if !br.is_null() { s.project["branch"] = br; }
        let first = st.slots.len(); st.slots.push(s); unpark(st, first);
        return Ok(vec![format!("Added “{}” from the current model.", name)]);
    }
    let res = match path.filter(|p| !p.is_empty()) {
        Some(p) => slots_from_path(st, p, None, br.as_str().unwrap_or("staging")).map(|(s, _, n, _)| (s, n)),
        None => Ok((vec![Slot { project: project::blank("New item"), scene: empty_scene(), geom: vec![], mesh_info: Value::Null, rig: Value::Null }], vec!["Added a blank item: open a model into it with File → New vehicle, or build it in the other tabs.".to_string()])),
    };
    match res {
        Ok((new, notes)) => {
            let first = st.slots.len();
            for mut s in new {
                let ids: Vec<String> = st.slots.iter().map(|x| id_of(&x.project)).collect();
                uniquify(&ids, &mut s.project); s.project["mod"] = m.clone(); if !br.is_null() { s.project["branch"] = br.clone(); }
                st.slots.push(s);
            }
            unpark(st, first); Ok(notes)
        }
        Err(e) => { let a = st.active; unpark(st, a); Err(e) }
    }
}
fn switch_item(st: &mut State, i: usize) -> Result<(), String> {
    if i >= st.slots.len() { return Err(format!("no item {}", i)); }
    let m = st.project["mod"].clone();
    park(st); unpark(st, i); st.project["mod"] = m; Ok(())
}
/// Move item `i` to place `to`: mod.toml lists the items in this order, and the first is the one pictured on the Workshop. The open item stays open.
fn move_item(st: &mut State, i: usize, to: usize) -> Result<(), String> {
    let n = st.slots.len();
    if i >= n || to >= n { return Err(format!("no item {}", i.max(to))); }
    let a = st.active;
    park(st);
    let s = st.slots.remove(i);
    st.slots.insert(to, s);
    let a = if a == i { to } else if i < a && a <= to { a - 1 } else if to <= a && a < i { a + 1 } else { a };
    unpark(st, a); Ok(())
}
fn remove_item(st: &mut State, i: usize) -> Result<(), String> {
    if st.slots.len() <= 1 { return Err("a mod needs at least one item".into()); }
    if i >= st.slots.len() { return Err(format!("no item {}", i)); }
    park(st);
    st.slots.remove(i);
    let a = if i < st.active { st.active - 1 } else if i == st.active { i.min(st.slots.len() - 1) } else { st.active };
    unpark(st, a); Ok(())
}
/// Errors about the mod as a whole: two items with the same id.
pub fn mod_level_findings(st: &State) -> Vec<Value> { mod_findings(st) }
fn mod_findings(st: &State) -> Vec<Value> {
    let ids: Vec<String> = all_projects(st).iter().map(id_of).collect();
    let mut f = vec![];
    for (i, id) in ids.iter().enumerate() { if ids[..i].contains(id) { f.push(json!({"level": "error", "where": "mod", "msg": format!("two items are called '{}': item ids are unique in a mod", id)})); } }
    f
}
/// Findings for every item (for the command line): (item id, findings, mesh error).
pub fn all_findings(st: &State) -> Vec<(String, Vec<Value>, Option<String>)> {
    st.slots.iter().enumerate().map(|(i, s)| { let (p, m) = if i == st.active { (&st.project, &st.mesh_info) } else { (&s.project, &s.mesh_info) };
        (id_of(p), findings_of(p, m), m["error"].as_str().map(String::from)) }).collect()
}

/// A script's file name: plain, ending in .luau.
pub fn script_name_ok(n: &str) -> bool { !n.is_empty() && n.len() <= 64 && n.ends_with(".luau") && !n.contains('/') && !n.contains('\\') && !n.starts_with('.') }

/// The file a sound request means: a full path, or a plain name the way the checker finds it (the project's file map, then the mod's folder).
fn audio_path(st: &State, b: &Value) -> Result<PathBuf, String> {
    if let Some(p) = b["path"].as_str().filter(|p| !p.is_empty()) { return Ok(PathBuf::from(p)); }
    let name = b["name"].as_str().ok_or("no sound named")?;
    if name.contains('/') || name.contains('\\') { return Err("a mod's sound has a plain name".into()); }
    if let Some(p) = st.project["files"][name].as_str() { return Ok(PathBuf::from(p)); }
    let dir = st.project["source"]["path"].as_str().map(PathBuf::from).filter(|d| d.is_dir()).ok_or("the sound is not in the project's files or a mod folder")?;
    Ok(dir.join(name))
}

fn state_json(st: &State) -> Value {
    json!({"project": st.project, "docs": docs_json(st), "doc": st.doc, "items": items_json(st), "activeItem": st.active, "path": st.path.as_ref().map(|p| p.to_string_lossy().to_string()), "findings": findings(st),
           "mesh": st.mesh_info, "rig": crate::rigrams::effective(&st.project, &st.rig), "hasScene": st.scene["objects"].as_array().map(|a| !a.is_empty()).unwrap_or(false),
           "blender": blender::find(st.settings.blender.as_deref()).map(|p| p.to_string_lossy().to_string()),
           "official": {"tools": official::find_tools(st.settings.official_tools.as_deref()).map(|p| p.to_string_lossy().to_string()), "uv": official::find_uv().map(|p| p.to_string_lossy().to_string())},
           "settings": {"checkUpdates": st.settings.check_updates.unwrap_or(true), "hideLeftOut": st.settings.hide_left_out.unwrap_or(false), "undoSteps": st.settings.undo_steps.unwrap_or(50), "panByDistance": st.settings.pan_by_distance.unwrap_or(true), "systemTitleBar": crate::settings::system_title_bar(&st.settings), "repoKeySet": st.settings.repo_key.is_some(), "repoUrl": st.settings.repo_url.clone().unwrap_or_else(|| "http://127.0.0.1:8787".into()), "blender": st.settings.blender, "lastDir": st.settings.last_dir, "officialTools": st.settings.official_tools,
                         "recent": st.settings.recent.iter().map(|r| { let mut r = r.clone(); r["exists"] = json!(r["path"].as_str().map(|p| Path::new(p).exists()).unwrap_or(false)); r }).collect::<Vec<_>>()}})
}

fn list_dir(path: &str, st: &State) -> Value {
    let mut p = if path.is_empty() { PathBuf::from(st.settings.last_dir.clone().unwrap_or_default()) } else { PathBuf::from(path) };
    if !p.is_dir() { p = settings::home(); }
    let mut entries = vec![];
    if let Ok(rd) = std::fs::read_dir(&p) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') { continue; }
            let dir = e.path().is_dir();
            entries.push(json!({"name": name, "dir": dir}));
        }
    }
    entries.sort_by(|a, b| (b["dir"].as_bool(), a["name"].as_str().map(|s| s.to_lowercase())).partial_cmp(&(a["dir"].as_bool(), b["name"].as_str().map(|s| s.to_lowercase()))).unwrap_or(std::cmp::Ordering::Equal));
    let mut roots = vec![];
    if cfg!(windows) { for d in b'A'..=b'Z' { let r = format!("{}:\\", d as char); if Path::new(&r).exists() { roots.push(r); } } }
    json!({"path": p.to_string_lossy(), "parent": p.parent().map(|x| x.to_string_lossy().to_string()), "entries": entries, "roots": roots, "home": settings::home().to_string_lossy()})
}

pub fn handle(st: &Mutex<State>, method: &Method, url: &str, body: &[u8]) -> Reply {
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    let q: HashMap<String, String> = query.split('&').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (k.to_string(), pct(v))).collect();
    let b: Value = if body.is_empty() { Value::Null } else { serde_json::from_slice(body).unwrap_or(Value::Null) };
    let mut s = st.lock().unwrap();
    let r: Result<Reply, String> = (|| Ok(match (method, path) {
        (Method::Get, "/api/schema") => json_reply(schema()),
        (Method::Get, "/api/templates") => json_reply(json!({"templates": auto::templates(), "suggested": auto::suggest(&s.scene, &s.project)})),
        (Method::Get, "/api/state") => json_reply(state_json(&s)),
        // moved ram pins (project.pins) change where the mesh's part origins stand: draw the scene again with them
        (Method::Post, "/api/rescene") => {
            if s.project["source"]["kind"] != "mesh" { return Err("only an opened mod's mesh has pins to move".into()); }
            let (scene, geom, info) = project::mesh_scene(&s.project)?;
            s.scene = scene; s.geom = geom; s.mesh_info = info; json_reply(json!({"ok": true}))
        }
        (Method::Get, "/api/scene") => json_reply(s.scene.clone()),
        (Method::Get, "/api/geom") => (200, "application/octet-stream", s.geom.clone()),
        (Method::Get, "/api/fs") => json_reply(list_dir(q.get("path").map(|x| x.as_str()).unwrap_or(""), &s)),
        (Method::Post, "/api/project") => { s.project = b; sync_mod(&mut s); json_reply(json!({"findings": findings(&s), "rig": crate::rigrams::effective(&s.project, &s.rig)})) }
        (Method::Post, "/api/item/switch") => { switch_item(&mut s, b["index"].as_u64().unwrap_or(u64::MAX) as usize)?; json_reply(state_json(&s)) }
        (Method::Post, "/api/item/add") => { let n = add_items(&mut s, b["path"].as_str(), b["fromActive"].as_str())?; let mut v = state_json(&s); v["notes"] = json!(n); json_reply(v) }
        (Method::Post, "/api/item/move") => { move_item(&mut s, b["index"].as_u64().unwrap_or(u64::MAX) as usize, b["to"].as_u64().unwrap_or(u64::MAX) as usize)?; json_reply(state_json(&s)) }
        (Method::Post, "/api/item/remove") => { remove_item(&mut s, b["index"].as_u64().unwrap_or(u64::MAX) as usize)?; json_reply(state_json(&s)) }
        (Method::Post, "/api/doc/switch") => { doc_switch(&mut s, b["index"].as_u64().unwrap_or(u64::MAX) as usize)?; json_reply(state_json(&s)) }
        (Method::Post, "/api/doc/close") => { doc_close(&mut s, b["index"].as_u64().unwrap_or(u64::MAX) as usize)?; json_reply(state_json(&s)) }
        (Method::Post, "/api/doc/new") => { doc_begin(&mut s); json_reply(state_json(&s)) }
        (Method::Post, "/api/open") => {
            let new_doc = b["newDoc"].as_bool().unwrap_or(false); if new_doc { doc_begin(&mut s); }
            // a vehicle can be started or imported for either game build (a format 1 conversion drops what stable lacks); a saved project keeps its own
            let br = b["branch"].as_str().and_then(project::norm_branch);
            let n = match open_path(&mut s, b["path"].as_str().unwrap_or(""), b["item"].as_str(), br.unwrap_or("staging")) { Ok(n) => n, Err(e) => { if new_doc { doc_abort(&mut s); } return Err(e); } };
            if let Some(br) = br { set_branch(&mut s, br); }
            tracing::info!(target: "project", "opened {} (source {}, build {}, {} item{}, {} notes)", b["path"].as_str().unwrap_or(""), s.project["source"]["kind"].as_str().unwrap_or("none"), s.project["branch"].as_str().unwrap_or("staging"), s.slots.len().max(1), if s.slots.len() > 1 { "s" } else { "" }, n["notes"].as_array().map_or(0, |a| a.len()));
            let mut v = state_json(&s);
            v["notes"] = n["notes"].clone();
            json_reply(v)
        }
        // the game build this mod is for: every item of the mod follows it
        (Method::Post, "/api/branch") => {
            let br = project::norm_branch(b["branch"].as_str().unwrap_or("")).unwrap_or("");
            if br.is_empty() { return Err("the game build is stable or staging".into()); }
            set_branch(&mut s, br);
            json_reply(state_json(&s))
        }
        (Method::Post, "/api/rescan") => {
            if s.project["source"]["kind"] != "blend" { return Err("this project has no .blend to rescan".into()); }
            s.project["source"]["forward"] = b["forward"].clone();
            s.project["source"]["scale"] = b["scale"].clone();
            let r = scan(&mut s)?;
            json_reply(json!({"scan": r}))
        }
        (Method::Post, "/api/auto") => {
            let (p, notes) = auto::auto_setup(&s.scene, &s.project, b["template"].as_str().unwrap_or(""));
            s.project = p;
            tracing::info!(target: "project", "auto-setup with the \"{}\" template: {} bodies, {} notes", b["template"].as_str().unwrap_or(""), s.project["item"]["body"].as_array().map_or(0, |a| a.len()), notes.len());
            let mut v = state_json(&s);
            v["notes"] = json!(notes);
            json_reply(v)
        }
        (Method::Post, "/api/settings") => {
            // only what is sent is set: a request about one setting must not clear the paths
            if b.get("blender").is_some() { s.settings.blender = b["blender"].as_str().filter(|x| !x.is_empty()).map(String::from); }
            if b.get("officialTools").is_some() { s.settings.official_tools = b["officialTools"].as_str().filter(|x| !x.is_empty()).map(String::from); }
            if let Some(c) = b["checkUpdates"].as_bool() { s.settings.check_updates = Some(c); }
            if let Some(c) = b["hideLeftOut"].as_bool() { s.settings.hide_left_out = Some(c); }
            if let Some(c) = b["systemTitleBar"].as_bool() { s.settings.system_title_bar = Some(c); }
            if let Some(n) = b["undoSteps"].as_u64() { s.settings.undo_steps = Some(n.min(500) as u32); }
            if let Some(c) = b["panByDistance"].as_bool() { s.settings.pan_by_distance = Some(c); }
            if let Some(u) = b["repoUrl"].as_str() { s.settings.repo_url = Some(u.trim().to_string()).filter(|u| !u.is_empty()); }
            if let Some(k) = b["repoKey"].as_str() { s.settings.repo_key = Some(k.trim().to_string()).filter(|k| !k.is_empty()); }
            s.settings.save();
            json_reply(state_json(&s))
        }
        (Method::Post, "/api/recent") => {
            let p = b["path"].as_str().unwrap_or("");
            if b["clear"] == true { s.settings.recent.retain(|r| r["pinned"] == true); }
            if b["remove"] == true { s.settings.recent.retain(|r| r["path"] != p); }
            if b["pin"].is_boolean() { for r in s.settings.recent.iter_mut() { if r["path"] == p { r["pinned"] = b["pin"].clone(); } } }
            s.settings.save();
            json_reply(state_json(&s))
        }
        // a mod's sound: look at it (size, length, waveform, what the game would refuse), optionally with its bytes to play, or convert it to the game's format
        (Method::Post, "/api/audio") => {
            let path = audio_path(&s, &b)?;
            if b["fix"] == true {
                let stem = path.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_else(|| "sound".into());
                let out = path.with_file_name(format!("{}_game.wav", stem.trim_end_matches("_game")));
                let note = audio::convert(&path, &out)?;
                let mut v = audio::analyze(&out, false);
                v["path"] = json!(out.to_string_lossy()); v["name"] = json!(out.file_name().map(|x| x.to_string_lossy().to_string())); v["note"] = json!(note);
                return Ok(json_reply(v));
            }
            let mut v = audio::analyze(&path, b["data"] == true);
            v["path"] = json!(path.to_string_lossy());
            json_reply(v)
        }
        // playing a sound: the system's own player (the editor's window crashes when a page plays audio)
        (Method::Post, "/api/audio/play") => {
            let path = audio_path(&s, &b)?;
            match audio::play(&path) { Ok(v) => json_reply(v), Err(e) => json_reply(json!({"ok": false, "error": e})) }
        }
        (Method::Post, "/api/audio/stop") => { audio::stop(); json_reply(json!({"ok": true})) }
        (Method::Post, "/api/audio/status") => json_reply(json!({"playing": audio::is_playing()})),
        // a script's text as the file has it (the editor keeps its own edits in the project)
        (Method::Post, "/api/script") => {
            let name = b["name"].as_str().unwrap_or("");
            if !script_name_ok(name) { return Err("a script has a plain name ending in .luau".into()); }
            let path = audio_path(&s, &json!({"name": name}));
            match path {
                Ok(p) if p.is_file() => {
                    let len = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                    if len > 256 * 1024 { return Err(format!("{} is {} bytes: too big to edit here (a script is at most 64 KB)", name, len)); }
                    let text = String::from_utf8(std::fs::read(&p).map_err(|e| e.to_string())?).map_err(|_| format!("{} is not UTF-8 text", name))?;
                    json_reply(json!({"exists": true, "text": text, "path": p.to_string_lossy()}))
                }
                _ => json_reply(json!({"exists": false, "text": ""})),
            }
        }
        // updates from the project's GitHub releases
        (Method::Get, "/api/update") => json_reply(update::info_json(s.settings.skip_version.as_deref())),
        (Method::Post, "/api/update/check") => { if b["force"] == true || s.settings.check_updates.unwrap_or(true) { update::start_check(); } json_reply(update::info_json(s.settings.skip_version.as_deref())) }
        (Method::Post, "/api/update/skip") => { s.settings.skip_version = b["version"].as_str().map(String::from); s.settings.save(); json_reply(update::info_json(s.settings.skip_version.as_deref())) }
        (Method::Post, "/api/update/install") => { drop(s); let v = update::install()?; return Ok(json_reply(json!({"installed": v}))); }
        (Method::Post, "/api/update/restart") => { update::restart()?; json_reply(json!({"restarting": true})) }
        (Method::Post, "/api/save") => {
            let target = b["path"].as_str().map(PathBuf::from).or_else(|| s.path.clone()).ok_or("no path to save to")?;
            let target = if target.extension().is_none() { target.with_extension("dtproj") } else { target };
            let doc = project::make_doc(all_projects(&s), s.active);
            std::fs::write(&target, serde_json::to_vec_pretty(&doc).unwrap()).map_err(|e| format!("{}: {}", target.display(), e))?;
            s.path = Some(target.clone());
            let nm = s.project["item"]["name"].as_str().unwrap_or("").to_string();
            s.settings.add_recent(&target.to_string_lossy(), &nm, "project");
            s.settings.save();
            tracing::info!(target: "project", "saved {} ({} item{})", target.display(), s.slots.len().max(1), if s.slots.len() > 1 { "s" } else { "" });
            json_reply(json!({"path": target.to_string_lossy(), "settings": state_json(&s)["settings"]}))
        }
        (Method::Post, "/api/export") => {
            let out = PathBuf::from(b["outdir"].as_str().ok_or("no output folder")?);
            // every item of the mod goes into the one folder, and one mod.toml names them all
            let projects = all_projects(&s);
            let multi = projects.len() > 1;
            let mut f = findings(&s);
            for (i, sl) in s.slots.iter().enumerate() { if i != s.active { let mut x = findings_of(&sl.project, &sl.mesh_info); for m in x.iter_mut() { m["where"] = json!(format!("{}: {}", id_of(&sl.project), m["where"].as_str().unwrap_or(""))); } f.extend(x); } }
            let errs: Vec<&Value> = f.iter().filter(|x| x["level"] == "error").collect();
            if !errs.is_empty() && b["force"] != true {
                tracing::warn!(target: "export", "export to {} stopped: {} problem{} to fix first (first: {})", out.display(), errs.len(), if errs.len() == 1 { "" } else { "s" }, errs[0]["msg"].as_str().unwrap_or(""));
                return Ok(json_reply(json!({"ok": false, "log": [format!("{} problems must be fixed first (see Check)", errs.len())], "findings": f})));
            }
            tracing::info!(target: "export", "exporting {} item{} to {}{}", projects.len(), if multi { "s" } else { "" }, out.display(), if errs.is_empty() { "" } else { " (forced past the problems)" });
            let bb = blender::find(s.settings.blender.as_deref());
            let env = project::Env { tools: official::find_tools(s.settings.official_tools.as_deref()), uv: official::find_uv(), items: project::item_list(&projects) };
            let (mut ok, mut log, mut files) = (true, vec![], vec![]);
            for (i, p) in projects.iter().enumerate() {
                let r = project::export(p, &schema(), bb.as_deref(), &out, &s.work, &env)?;
                let tag = if multi { format!("[{}] ", id_of(p)) } else { String::new() };
                for l in &r.log { log.push(format!("{}{}", tag, l)); }
                for fl in &r.files { if !files.contains(fl) { files.push(fl.clone()); } }
                ok &= r.ok;
                for l in r.log.iter().filter(|l| l.starts_with("Warning") || l.starts_with("Error") || l.contains("failed")) { tracing::warn!(target: "export", "{}{}", tag, l); }
                tracing::info!(target: "export", "{}{} ({} files)", tag, if r.ok { "written" } else { "did not finish" }, r.files.len());
                if r.ok { if i == s.active { s.project["item"] = r.item.clone(); } else { s.slots[i].project["item"] = r.item.clone(); } }
            }
            json_reply(json!({"ok": ok, "log": log, "files": files, "findings": findings(&s), "project": s.project}))
        }
        _ => err_reply(404, "not found"),
    }))();
    r.unwrap_or_else(|e| err_reply(400, &e))
}

fn pct(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => { o.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap_or(b'?')); i += 3; }
            b'+' => { o.push(b' '); i += 1; }
            c => { o.push(c); i += 1; }
        }
    }
    String::from_utf8_lossy(&o).to_string()
}

pub fn open_initial(st: &mut State, f: &str) -> Result<(), String> { open_path(st, f, None, "staging").map(|_| ()) }

/// Open a mod, export it through the same call the window makes, read the written folder back and check it: what the old scripted end-to-end tests did, without a browser.
/// The `.blend` -> auto-setup path needs Blender and is not run here.
#[cfg(test)]
mod end_to_end_tests {
    use super::*;

    fn example(name: &str) -> Option<PathBuf> {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        ["../../Ref/official/examples_f2/", "../../../../../Ref/official/examples_f2/"].iter().map(|r| here.join(r).join(name)).find(|p| p.join("mod.toml").is_file())
    }
    fn temp(tag: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("dt-e2e-{}-{}", std::process::id(), tag)); let _ = std::fs::remove_dir_all(&d); d }
    fn items_of(dir: &Path) -> Vec<String> {
        let t: toml::Value = std::fs::read_to_string(dir.join("mod.toml")).unwrap().parse().unwrap();
        t["item"].as_array().map(|a| a.iter().filter_map(|i| i["id"].as_str().map(String::from)).collect()).unwrap_or_default()
    }
    /// (the exported folder, the items it names, the export reply) for an official example.
    fn export(name: &str) -> Option<(PathBuf, Vec<String>, Value)> {
        let src = example(name)?;
        let st = Mutex::new(crate::new_state());
        load_mod_dir(&mut st.lock().unwrap(), &src).expect("the example opens");
        let out = temp(name);
        let (code, _, body) = handle(&st, &Method::Post, "/api/export", json!({"outdir": out.to_string_lossy()}).to_string().as_bytes());
        let reply: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(code, 200, "{}: {}", name, reply);
        Some((out.clone(), items_of(&out), reply))
    }
    fn errors_of(dir: &Path) -> Vec<String> {
        let mut st = crate::new_state();
        load_mod_dir(&mut st, dir).expect("the exported folder opens again");
        let mut e: Vec<String> = vec![];
        for (id, f, mesh_err) in all_findings(&st) {
            if let Some(m) = mesh_err { e.push(format!("{}: mesh: {}", id, m)); }
            for x in f.iter().filter(|x| x["level"] == "error") { e.push(format!("{}: {}", id, x["msg"])); }
        }
        for x in mod_level_findings(&st).iter().filter(|x| x["level"] == "error") { e.push(x["msg"].to_string()); }
        e
    }

    #[test] fn every_official_example_exports_and_reads_back_clean() {
        let mut ran = 0;
        for name in ["crawler_dozer", "articulated_hauler", "flatbed_truck", "wheel_loader", "crawler_excavator", "tipping_trailer", "wheeled_crusher"] {
            let Some((out, items, reply)) = export(name) else { continue };
            ran += 1;
            assert_eq!(reply["ok"], true, "{}: the export did not finish: {}", name, reply["log"]);
            assert!(!items.is_empty(), "{}: mod.toml names no item", name);
            for id in &items { assert!(out.join(format!("{}.toml", id)).is_file() || std::fs::read_dir(&out).unwrap().flatten().any(|f| f.path().extension().map_or(false, |x| x == "toml") && f.file_name() != "mod.toml"), "{}: item {} has no file", name, id); }
            let e = errors_of(&out);
            assert!(e.is_empty(), "{} read back with problems: {:?}", name, e);
            let _ = std::fs::remove_dir_all(&out);
        }
        if example("crawler_dozer").is_some() { assert_eq!(ran, 7, "every example that is there was exported"); }
    }
    #[test] fn the_rock_claw_survives_an_export() {
        let Some((out, items, reply)) = export("crawler_excavator") else { return };
        assert_eq!(reply["ok"], true, "{}", reply["log"]);
        assert_eq!(items.len(), 3, "the excavator, its bucket and its rock claw: {:?}", items);
        let id = items.iter().find(|i| i.ends_with("claw")).expect("the claw is an item").clone();
        let claw = std::fs::read_to_string(out.join(format!("{}.toml", id))).expect("the claw's item file is written");
        let t: toml::Value = claw.parse().expect("and reads as TOML");
        assert!(t.get("catch").is_some(), "[catch] is written");
        assert_eq!(t["catch"]["on"].as_str(), Some("rotor"));
        assert_eq!(t["catch"]["jaws"].as_array().map(|a| a.len()), Some(2));
        assert_eq!(t["s_pins"]["stand_deg"].as_float().or_else(|| t["s_pins"]["stand_deg"].as_integer().map(|i| i as f64)), Some(90.0));
        let likes: Vec<&str> = t["control"].as_array().unwrap().iter().filter_map(|c| c["like"].as_str()).collect();
        assert_eq!(likes.len(), 2, "both controls keep their like: {:?}", likes);
        assert_eq!(t["body"].as_array().map(|b| b.len()), Some(4), "four bodies");
        assert!(out.join("rock_claw_rig.toml").is_file() && out.join("rock_claw.mesh").is_file(), "the claw's rig and mesh are copied");
        assert!(errors_of(&out).is_empty(), "it reads back clean: {:?}", errors_of(&out));
        let _ = std::fs::remove_dir_all(&out);
    }
    fn rig_of(path: &Path) -> Value { serde_json::to_value(std::fs::read_to_string(path).expect("the rig file is there").parse::<toml::Value>().expect("it reads as TOML")).unwrap() }
    #[test] fn drawn_rams_edited_in_the_editor_are_drawn_at_once_and_written_into_the_rig_file() {
        let Some(src) = example("articulated_hauler") else { return };
        let st = Mutex::new(crate::new_state());
        load_mod_dir(&mut st.lock().unwrap(), &src).expect("the example opens");
        let rig_name = st.lock().unwrap().project["item"]["model"]["rig"].as_str().expect("the hauler has a rig file").to_string();
        let before = rig_of(&src.join(&rig_name));
        let rams = before["pinned_ram"].as_array().cloned().expect("the hauler's rig draws rams");
        assert!(rams.len() >= 2);
        // keep the first, roll it along y, drop the rest
        let mut row = rams[0].clone();
        crate::rigrams::set_mode(&mut row, "along");
        row["along"] = json!("y");
        {
            let mut s = st.lock().unwrap();
            assert_eq!(state_json(&s)["rig"]["pinned_ram"].as_array().map(|a| a.len()), Some(rams.len()), "untouched, the rig file's rows are drawn");
            s.project["rigFile"] = crate::rigrams::with_rows(before.clone(), vec![row.clone()]);
            assert_eq!(state_json(&s)["rig"]["pinned_ram"], json!([row.clone()]), "the window draws the project's rows");
            assert!(!findings(&s).iter().any(|f| f["msg"].as_str().unwrap_or("").starts_with("drawn ram")), "{:?}", findings(&s));
        }
        let (code, _, body) = handle(&st, &Method::Post, "/api/project", { let p = st.lock().unwrap().project.clone(); p }.to_string().as_bytes());
        let reply: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(code, 200);
        assert_eq!(reply["rig"]["pinned_ram"], json!([row.clone()]), "an edit's reply carries the rig to draw");
        let out = temp("rigrams");
        let (code, _, body) = handle(&st, &Method::Post, "/api/export", json!({"outdir": out.to_string_lossy()}).to_string().as_bytes());
        let reply: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!((code, reply["ok"].clone()), (200, json!(true)), "{}", reply["log"]);
        let after = rig_of(&out.join(&rig_name));
        assert_eq!(after["pinned_ram"], json!([row]), "the rig file holds the edited rows");
        let keys = |v: &Value| { let mut k: Vec<String> = v.as_object().unwrap().keys().cloned().collect(); k.sort(); k };
        assert_eq!(keys(&after), keys(&before), "the rig's other rows are kept");
        assert!(errors_of(&out).is_empty(), "it reads back clean: {:?}", errors_of(&out));
        // a row naming a part the model lacks is a finding
        let mut s = st.lock().unwrap();
        s.project["rigFile"] = crate::rigrams::with_rows(before.clone(), vec![json!({"barrel": rams[0]["barrel"].clone(), "rod": "no_such_part", "across": "x"})]);
        assert!(findings(&s).iter().any(|f| f["where"] == "rig.pinned_ram[0]" && f["msg"].as_str().unwrap_or("").contains("no_such_part")), "{:?}", findings(&s));
        let _ = std::fs::remove_dir_all(&out);
    }
    #[test] fn drawn_rams_on_an_item_without_a_rig_file_make_one() {
        let Some(src) = example("flatbed_truck") else { return };
        let st = Mutex::new(crate::new_state());
        load_mod_dir(&mut st.lock().unwrap(), &src).expect("the example opens");
        let (barrel, rod) = {
            let mut s = st.lock().unwrap();
            let parts: Vec<String> = s.project["parts"].as_array().unwrap().iter().filter_map(|p| p["name"].as_str().map(String::from)).collect();
            assert!(parts.len() > 3);
            if let Some(m) = s.project["item"]["model"].as_object_mut() { m.remove("rig"); m.remove("frames"); }
            let (b, r) = (parts[1].clone(), parts[2].clone());
            s.project["rigFile"] = json!({"pinned_ram": [{"barrel": b, "rod": r, "across": "x"}]});
            (b, r)
        };
        let out = temp("rigrams-new");
        let (_, _, body) = handle(&st, &Method::Post, "/api/export", json!({"outdir": out.to_string_lossy()}).to_string().as_bytes());
        let reply: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(reply["ok"], true, "{}", reply["log"]);
        let id = items_of(&out)[0].clone();
        let item: toml::Value = std::fs::read_to_string(out.join(format!("{}.toml", id))).unwrap().parse().unwrap();
        let name = format!("{}_rig.toml", id);
        assert_eq!(item["model"]["rig"].as_str(), Some(name.as_str()), "[model] names the new rig file");
        assert_eq!(rig_of(&out.join(&name))["pinned_ram"], json!([{"barrel": barrel, "rod": rod, "across": "x"}]));
        assert!(errors_of(&out).is_empty(), "it reads back clean: {:?}", errors_of(&out));
        let _ = std::fs::remove_dir_all(&out);
    }
    #[test] fn an_old_drawbar_trailer_is_converted_as_it_is_opened_and_exports_clean() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Ref/official/drawbar_drop");
        if !src.join("mod.toml").is_file() { return; }
        let st = Mutex::new(crate::new_state());
        load_mod_dir(&mut st.lock().unwrap(), &src).expect("the old mod opens");
        {
            let s = st.lock().unwrap();
            assert!(s.project["item"]["drawbar"].is_null() && s.project["item"]["tow_eye"].is_object(), "the drawbar became a tow eye");
            assert_eq!(s.project["conversion"]["kind"], "drawbar");
            assert!(s.project["scriptsText"]["tow_jack.luau"].is_string(), "the jack's script is in the project");
        }
        let out = temp("drawbar");
        let (code, _, body) = handle(&st, &Method::Post, "/api/export", json!({"outdir": out.to_string_lossy()}).to_string().as_bytes());
        let reply: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(code, 200, "{}", reply);
        assert_eq!(reply["ok"], true, "{}", reply["log"]);
        assert!(out.join("tow_jack.luau").is_file(), "the script is written beside the item");
        let t: toml::Value = std::fs::read_to_string(out.join("tipping_trailer.toml")).unwrap().parse().unwrap();
        assert!(t.get("drawbar").is_none() && t.get("tow_eye").is_some());
        assert!(errors_of(&out).is_empty(), "{:?}", errors_of(&out));
        let _ = std::fs::remove_dir_all(&out);
    }
    #[test] fn several_items_go_into_one_mod() {
        let Some((out, items, _)) = export("wheel_loader") else { return };
        assert_eq!(items.len(), 2, "the loader and its bucket are one mod: {:?}", items);
        let t: toml::Value = std::fs::read_to_string(out.join("mod.toml")).unwrap().parse().unwrap();
        assert_eq!(t["format"].as_integer(), Some(2));
        for it in t["item"].as_array().unwrap() { let f = it["file"].as_str().unwrap(); assert!(out.join(f).is_file(), "{} is written", f); }
        let _ = std::fs::remove_dir_all(&out);
    }
    /// A model made in Blender: opened (Blender scans it), set up by the auto-setup, exported and read back. Needs Blender and the example .blend, so it does nothing without them.
    #[test] fn a_blend_goes_through_auto_setup_export_and_check() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let Some(blend) = std::env::var("DT_TEST_BLEND").ok().map(PathBuf::from).into_iter().chain(["../../SM_Projects/trencher/trencher.blend", "../../../../../SM_Projects/trencher/trencher.blend"].iter().map(|r| here.join(r))).find(|p| p.is_file()) else { return };
        if crate::blender::find(None).is_none() { return; }
        let st = Mutex::new(crate::new_state());
        let call = |url: &str, body: Value| -> (u16, Value) {
            let (code, _, b) = handle(&st, &Method::Post, url, body.to_string().as_bytes());
            (code, serde_json::from_slice(&b).unwrap_or(Value::Null))
        };
        let (code, opened) = call("/api/open", json!({"path": blend.to_string_lossy()}));
        assert_eq!(code, 200, "opening the .blend: {}", opened);
        assert_eq!(opened["project"]["source"]["kind"], "blend");
        assert!(st.lock().unwrap().scene["objects"].as_array().map_or(0, |o| o.len()) > 1, "Blender's scan found the model's parts");
        let (code, auto) = call("/api/auto", json!({"template": "tracked"}));
        assert_eq!(code, 200, "auto-setup: {}", auto);
        assert!(auto["project"]["item"]["body"].as_array().map_or(false, |b| !b.is_empty()), "auto-setup made bodies");
        let out = temp("blend");
        let (code, reply) = call("/api/export", json!({"outdir": out.to_string_lossy(), "force": true}));
        assert_eq!(code, 200, "export: {}", reply);
        assert_eq!(reply["ok"], true, "the export did not finish: {}", reply);
        assert!(out.join("mod.toml").is_file(), "mod.toml is written");
        let mesh = std::fs::read_dir(&out).unwrap().flatten().any(|f| f.path().extension().map_or(false, |x| x == "mesh"));
        assert!(mesh, "the packed mesh is written");
        // what came out opens again, and the checker finds no mesh error
        let mut again = crate::new_state();
        load_mod_dir(&mut again, &out).expect("the exported folder opens again");
        for (id, _, mesh_err) in all_findings(&again) { assert!(mesh_err.is_none(), "{}: mesh: {:?}", id, mesh_err); }
        let _ = std::fs::remove_dir_all(&out);
    }
    /// A rig file made in the editor for a .blend: two objects made parts of their own (at their origins, on the parts they were in), a drawn ram between
    /// them, exported: the item names a new rig file, the rig holds the ram, and the packed mesh has the two parts. Needs Blender and the .blend.
    #[test] fn a_blend_gets_a_rig_file_made_in_the_editor() { blend_rig("builtin"); }
    /// The same through the developers' packer (a GLB, then their mod_build.py), where their tools are.
    #[test] fn a_blends_rig_goes_through_the_developers_packer_too() { if tools_dir().is_some() { blend_rig("official"); } }
    fn tools_dir() -> Option<PathBuf> { Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Ref/official/format2/tools")).filter(|d| d.join("mod_build.py").is_file()) }
    fn blend_rig(packer: &str) {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let Some(blend) = std::env::var("DT_TEST_BLEND").ok().map(PathBuf::from).into_iter().chain(["../../SM_Projects/trencher/trencher.blend", "../../../../../SM_Projects/trencher/trencher.blend"].iter().map(|r| here.join(r))).find(|p| p.is_file()) else { return };
        if crate::blender::find(None).is_none() { return; }
        let st = Mutex::new(crate::new_state());
        let call = |url: &str, body: Value| -> (u16, Value) {
            let (code, _, b) = handle(&st, &Method::Post, url, body.to_string().as_bytes());
            (code, serde_json::from_slice(&b).unwrap_or(Value::Null))
        };
        let (code, opened) = call("/api/open", json!({"path": blend.to_string_lossy()}));
        assert_eq!(code, 200, "opening the .blend: {}", opened);
        let (code, _) = call("/api/auto", json!({"template": "tracked"}));
        assert_eq!(code, 200);
        let (barrel, rod) = {
            let mut s = st.lock().unwrap();
            // two objects of the model that are in it (assigned to a part), each with geometry
            let objs: Vec<(String, [f32; 3])> = s.scene["objects"].as_array().unwrap().iter()
                .filter(|o| s.project["assign"][o["name"].as_str().unwrap_or("")]["part"].is_string())
                .filter_map(|o| Some((o["name"].as_str()?.to_string(), [o["origin"][0].as_f64()? as f32, o["origin"][1].as_f64()? as f32, o["origin"][2].as_f64()? as f32]))).take(2).collect();
            assert_eq!(objs.len(), 2, "the model has objects to pin");
            let mut p = s.project.clone();
            let b = crate::rigrams::split_part(&mut p, &objs[0].0, objs[0].1).expect("the first object becomes a part");
            let r = crate::rigrams::split_part(&mut p, &objs[1].0, objs[1].1).expect("the second object becomes a part");
            p["export"]["packer"] = json!(packer);
            if packer == "official" { s.settings.official_tools = tools_dir().map(|d| d.to_string_lossy().into_owned()); }
            p["item"]["lamp"] = json!([{"part": b, "at": [0.1, 0.2, 0.3], "aim": [0.0, 0.0, 1.0]}]);
            p["rigFile"] = json!({"pinned_ram": [{"barrel": b, "rod": r, "across": "x"}]});
            s.project = p;
            let rig_findings: Vec<Value> = findings(&s).into_iter().filter(|f| f["where"].as_str().unwrap_or("").starts_with("rig")).collect();
            assert!(rig_findings.is_empty(), "the rig is clean: {:?}", rig_findings);
            assert_eq!(state_json(&s)["rig"]["pinned_ram"][0]["barrel"], json!(b), "the view draws it");
            (b, r)
        };
        let before = st.lock().unwrap().project.clone();
        let out = temp(&format!("blend-rig-{}", packer));
        let (code, reply) = call("/api/export", json!({"outdir": out.to_string_lossy(), "force": true}));
        assert_eq!(code, 200, "export: {}", reply);
        assert_eq!(reply["ok"], true, "the export did not finish: {}", reply);
        let id = items_of(&out)[0].clone();
        let item: toml::Value = std::fs::read_to_string(out.join(format!("{}.toml", id))).unwrap().parse().unwrap();
        let name = format!("{}_rig.toml", id);
        assert_eq!(item["model"]["rig"].as_str(), Some(name.as_str()), "[model] names the new rig file");
        assert_eq!(rig_of(&out.join(&name))["pinned_ram"], json!([{"barrel": barrel.clone(), "rod": rod.clone(), "across": "x"}]));
        // the packed mesh has the two parts the rig names, and the rig reads back clean against it
        let mut again = crate::new_state();
        load_mod_dir(&mut again, &out).expect("the exported folder opens again");
        let parts: Vec<String> = again.project["parts"].as_array().unwrap().iter().filter_map(|p| p["name"].as_str().map(String::from)).collect();
        assert!(parts.contains(&barrel) && parts.contains(&rod), "the mesh has {} and {}: {:?}", barrel, rod, parts);
        let refs = crate::rigrams::references(&rig_of(&out.join(&name)), &crate::rigrams::rig_schema(), &parts, 0, 64);
        assert!(refs.is_empty(), "{:?}", refs);
        for (id, _, mesh_err) in all_findings(&again) { assert!(mesh_err.is_none(), "{}: mesh: {:?}", id, mesh_err); }
        // the halves are packed turned, their +z along the line between the pins (the game lays them by it), and at rest every part stands where it does
        // in the same model exported without the ram
        let bare = temp(&format!("blend-bare-{}", packer));
        assert_eq!(st.lock().unwrap().project["item"]["lamp"], before["item"]["lamp"], "the project keeps its own figures: a second export must not turn them again");
        { let mut s = st.lock().unwrap(); s.project = before.clone(); s.project.as_object_mut().unwrap().remove("rigFile"); }
        let (_, reply) = call("/api/export", json!({"outdir": bare.to_string_lossy(), "force": true}));
        assert_eq!(reply["ok"], true, "{}", reply);
        let mut plain = crate::new_state();
        load_mod_dir(&mut plain, &bare).unwrap();
        let obj = |s: &State, n: &str| s.scene["objects"].as_array().unwrap().iter().find(|o| o["name"] == n).cloned().unwrap_or(Value::Null);
        let f = |v: &Value| v.as_f64().unwrap();
        let mut seen = 0;
        for o in plain.scene["objects"].as_array().unwrap() {
            let t = obj(&again, o["name"].as_str().unwrap());
            for c in 0..3 {
                assert!((f(&o["origin"][c]) - f(&t["origin"][c])).abs() < 1e-3, "{} moved", o["name"]);
                for e in 0..2 { if o["i"][1] != 0 { assert!((f(&o["bbox"][e][c]) - f(&t["bbox"][e][c])).abs() < 2e-3, "{} stands otherwise: {} vs {}", o["name"], o["bbox"], t["bbox"]); } }
            }
            seen += 1;
        }
        assert!(seen > 2);
        let (b, r) = (obj(&again, &barrel), obj(&again, &rod));
        let line: Vec<f64> = (0..3).map(|c| f(&r["origin"][c]) - f(&b["origin"][c])).collect();
        let len = line.iter().map(|x| x * x).sum::<f64>().sqrt();
        assert!(len > 0.01, "the two pins stand apart");
        let along = |o: &Value| (0..3).map(|c| f(&o["rot"][3 * c + 2]) * line[c] / len).sum::<f64>();
        eprintln!("PINS [{}] {} -> {} {:.3} m; +z along the line: barrel {:.5}, rod {:.5}; {} parts compared", packer, barrel, rod, len, along(&b), along(&r), seen);
        // the lamp on the turned barrel stands where the project has it
        let lamp = &again.project["item"]["lamp"][0]["at"];
        for (c, want) in [0.1, 0.2, 0.3].iter().enumerate() { let got = (0..3).map(|k| f(&b["rot"][3 * c + k]) * f(&lamp[k])).sum::<f64>(); assert!((got - want).abs() < 1e-3, "lamp {} {}", got, want); }
        assert!(along(&b) > 0.9999 && along(&r) < -0.9999, "barrel {} rod {}", along(&b), along(&r));
        let _ = std::fs::remove_dir_all(&bare);
        let _ = std::fs::remove_dir_all(&out);
    }
    #[test] fn a_failing_check_stops_an_export_until_it_is_forced() {
        let Some(src) = example("wheel_loader") else { return };
        let st = Mutex::new(crate::new_state());
        { let mut s = st.lock().unwrap(); load_mod_dir(&mut s, &src).unwrap(); s.project["item"]["body"][0]["mass"] = json!(-5); }
        let out = temp("blocked");
        let (_, _, body) = handle(&st, &Method::Post, "/api/export", json!({"outdir": out.to_string_lossy()}).to_string().as_bytes());
        let reply: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(reply["ok"], false, "{}", reply);
        assert!(reply["findings"].as_array().map_or(false, |f| f.iter().any(|x| x["level"] == "error")));
        assert!(!out.join("mod.toml").exists(), "nothing is written while a check fails");
        let _ = std::fs::remove_dir_all(&out);
    }
}
#[cfg(test)]
mod null_tests {
    use super::*;
    /// A project saved by an older build with `axes = null` on its joints (and a null elsewhere) opens without them, and its checks pass on that score.
    #[test] fn nulls_are_dropped_as_a_project_opens() {
        let mut st = crate::new_state();
        let proj = json!({"source": {"kind": "none"}, "item": {"name": "x", "body": [{"name": "a", "mass": 100, "shape": [{"box": [1, 1, 1], "at": [0, 1, 0]}]}, {"name": "b", "mass": 100, "shape": [{"box": [1, 1, 1], "at": [0, 1, 0]}]}],
            "joint": [{"name": "j", "kind": "hinge", "parent": "a", "child": "b", "at": [0, 1, 0], "axis": [1, 0, 0], "axes": null}], "ram": null}});
        let s = slot_for(&mut st, proj).unwrap();
        assert!(s.project["item"]["joint"][0].get("axes").is_none() && s.project["item"].get("ram").is_none(), "{}", s.project["item"]);
        let f = findings_of(&s.project, &Value::Null);
        assert!(!f.iter().any(|x| x["msg"].as_str().unwrap_or("").contains("axes")), "{:?}", f);
    }
}
#[cfg(test)]
mod mod_file_tests {
    use super::*;
    fn mod_with(ids: &[&str], requires: Value) -> State {
        let mut st = crate::new_state();
        st.slots = ids.iter().map(|i| { let mut p = project::blank(i); p["itemId"] = json!(i); p["mod"]["id"] = json!("m"); p["mod"]["requires"] = requires.clone(); Slot { project: p, ..Default::default() } }).collect();
        unpark(&mut st, 0);
        st
    }
    #[test] fn items_move_and_the_open_one_stays_open() {
        let order = |st: &State| all_projects(st).iter().map(id_of).collect::<Vec<_>>();
        for open in 0..3 {
            let mut st = mod_with(&["a", "b", "c"], json!([]));
            switch_item(&mut st, open).unwrap();
            let id = id_of(&st.project);
            move_item(&mut st, 2, 0).unwrap();
            assert_eq!(order(&st), ["c", "a", "b"]);
            assert_eq!(id_of(&st.project), id, "the open item is still open");
            move_item(&mut st, 0, 1).unwrap();
            assert_eq!(order(&st), ["a", "c", "b"]);
            assert_eq!(id_of(&st.project), id);
            assert!(move_item(&mut st, 0, 9).is_err());
            assert_eq!(order(&st).len(), 3);
        }
    }
    /// A mod's [[requires]] come in with it and go out again: before, opening and exporting a mod dropped them.
    #[test] fn needed_mods_survive_open_and_export() {
        let req = json!([{"id": "crawler_dozer", "min_version": 2}, {"id": "other"}]);
        let text = crate::tomlw::emit_mod(&json!({"id": "m", "name": "M", "version": 3, "requires": req}), &[("a".into(), "a.toml".into())]);
        let back: toml::Value = text.parse().unwrap();
        assert_eq!(serde_json::to_value(&back).unwrap()["requires"], req, "{}", text);
        let dir = std::env::temp_dir().join(format!("dt-req-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mod.toml"), &text).unwrap();
        std::fs::write(dir.join("a.toml"), "name = \"A\"\n[[body]]\nname = \"b\"\nmass = 100\n[[body.shape]]\nbox = [1.0, 1.0, 1.0]\nat = [0.0, 1.0, 0.0]\n").unwrap();
        let mut st = crate::new_state();
        load_mod_dir(&mut st, &dir).unwrap();
        assert_eq!(st.project["mod"]["requires"], req);
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test] fn needed_mods_are_checked() {
        let errs = |r: Value| findings(&mod_with(&["a"], r)).iter().filter_map(|f| f["msg"].as_str().filter(|m| m.contains("[[requires]]")).map(String::from)).collect::<Vec<_>>();
        assert!(errs(json!([{"id": "crawler_dozer", "min_version": 2}])).is_empty());
        for bad in [json!([{"id": "m"}]), json!([{"id": "x1"}, {"id": "x1"}]), json!([{"id": "Bad Id"}]), json!([{"id": "x1", "min_version": 0}])] { assert_eq!(errs(bad.clone()).len(), 1, "{}: {:?}", bad, errs(bad.clone())); }
        assert_eq!(errs(json!((0..17).map(|i| json!({"id": format!("m{}x", i)})).collect::<Vec<_>>())).len(), 1);
    }
}
