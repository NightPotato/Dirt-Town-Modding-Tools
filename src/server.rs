//! The local web server: serves the embedded UI and a small JSON API. Binds to 127.0.0.1 only; every API call needs the per-run token.
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tiny_http::{Header, Method, Request, Response, Server};

use crate::{audio, auto, blender, check, mesh, official, project, settings};

const INDEX: &str = include_str!("../web/index.html");
const APP_JS: &str = include_str!("../web/app.js");
const APP_CSS: &str = include_str!("../web/app.css");
const THREE: &str = include_str!("../web/vendor/three.module.min.js");
const SCHEMA: &str = include_str!("../schema.json");

pub struct State {
    pub project: Value,
    pub path: Option<PathBuf>,
    pub scene: Value,
    pub geom: Vec<u8>,
    pub mesh_info: Value,
    pub rig: Value,
    pub settings: settings::Settings,
    pub work: PathBuf,
}

pub type Reply = (u16, &'static str, Vec<u8>);

fn json_reply(v: Value) -> Reply { (200, "application/json", serde_json::to_vec(&v).unwrap()) }
fn err_reply(code: u16, m: &str) -> Reply { (code, "application/json", serde_json::to_vec(&json!({"error": m})).unwrap()) }

pub fn schema() -> Value { serde_json::from_str(SCHEMA).expect("schema.json") }

pub fn findings(st: &State) -> Vec<Value> {
    let p = &st.project;
    let schema = schema();
    let mut files: HashMap<String, PathBuf> = HashMap::new();
    for (k, v) in p["files"].as_object().cloned().unwrap_or_default() { if let Some(s) = v.as_str() { files.insert(k, s.into()); } }
    let mod_dir = if p["source"]["kind"] == "mesh" { p["source"]["path"].as_str().map(PathBuf::from) } else { None };
    let parts: Vec<check::PartInfo> = p["parts"].as_array().cloned().unwrap_or_default().iter().filter_map(|x| x["name"].as_str().map(|n| check::PartInfo { name: n.to_string(), parent: x["parent"].as_str().map(String::from) })).collect();
    let areas: Option<Vec<String>> = match p["source"]["kind"].as_str() {
        Some("mesh") => st.mesh_info["areas"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()),
        Some("blend") => { let mut v: Vec<String> = vec![]; for a in p["areas"].as_object().map(|m| m.values().filter_map(|x| x.as_str()).collect::<Vec<_>>()).unwrap_or_default() { if !a.is_empty() && !v.iter().any(|x| x == a) { v.push(a.to_string()); } } Some(v) }
        _ => None,
    };
    let ctx = check::Ctx { schema: &schema, parts, areas, mod_dir: mod_dir.as_deref(), files: &files };
    let mut f = check::check(&p["item"], &p["mod"], p["itemId"].as_str().unwrap_or(""), &ctx);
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

fn open_path(st: &mut State, path: &str, item: Option<&str>) -> Result<Value, String> {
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
        let (proj, geom, extra) = project::import_mod(&dir, item)?;
        st.project = proj;
        st.scene = extra["scene"].clone();
        st.geom = geom;
        st.mesh_info = extra["mesh"].clone();
        st.rig = extra["rig"].clone();
        st.path = None;
        notes.push(format!("Opened the mod in {}. Saving writes a .dtproj; Export writes a mod folder.", dir.display()));
    } else if ext == "blend" {
        st.project = project::new_from_blend(&p, "vehicle");
        let r = scan(st)?;
        let (proj, n) = auto::auto_setup(&st.scene, &st.project, "");
        st.project = proj;
        st.mesh_info = Value::Null;
        st.rig = Value::Null;
        st.path = None;
        notes.push(format!("Read {} mesh objects and {} materials from the .blend.", r["objects"], r["materials"]));
        notes.extend(n);
    } else if ext == "dtproj" {
        st.project = serde_json::from_slice(&std::fs::read(&p).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {}", p.display(), e))?;
        st.path = Some(p.clone());
        st.mesh_info = Value::Null;
        st.rig = Value::Null;
        match st.project["source"]["kind"].as_str() {
            Some("blend") => { scan(st)?; }
            Some("mesh") => {
                let dir = PathBuf::from(st.project["source"]["path"].as_str().unwrap_or(""));
                let (_, geom, extra) = project::import_mod(&dir, st.project["itemId"].as_str())?;
                st.scene = extra["scene"].clone();
                st.geom = geom;
                st.mesh_info = extra["mesh"].clone();
                st.rig = extra["rig"].clone();
            }
            _ => { st.scene = json!({"frame": "game", "objects": [], "materials": [], "empties": []}); st.geom.clear(); }
        }
    } else { return Err(format!("don't know how to open '{}': pick a .blend, a .dtproj, or a mod folder", path)); }
    st.settings.last_dir = p.parent().map(|d| d.to_string_lossy().to_string());
    {
        let kind = if ext == "blend" { "blend" } else if ext == "dtproj" { "project" } else if ext == "zip" { "zip" } else { "mod" };
        let name = st.project["item"]["name"].as_str().filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
        st.settings.add_recent(path, &name, kind);
    }
    st.settings.save();
    Ok(json!({"notes": notes}))
}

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
    json!({"project": st.project, "path": st.path.as_ref().map(|p| p.to_string_lossy().to_string()), "findings": findings(st),
           "mesh": st.mesh_info, "rig": st.rig, "hasScene": st.scene["objects"].as_array().map(|a| !a.is_empty()).unwrap_or(false),
           "blender": blender::find(st.settings.blender.as_deref()).map(|p| p.to_string_lossy().to_string()),
           "official": {"tools": official::find_tools(st.settings.official_tools.as_deref()).map(|p| p.to_string_lossy().to_string()), "uv": official::find_uv().map(|p| p.to_string_lossy().to_string())},
           "settings": {"blender": st.settings.blender, "lastDir": st.settings.last_dir, "officialTools": st.settings.official_tools,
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
        (Method::Get, "/api/scene") => json_reply(s.scene.clone()),
        (Method::Get, "/api/geom") => (200, "application/octet-stream", s.geom.clone()),
        (Method::Get, "/api/fs") => json_reply(list_dir(q.get("path").map(|x| x.as_str()).unwrap_or(""), &s)),
        (Method::Post, "/api/project") => { s.project = b; if let Some(p) = &s.path { let _ = p; } json_reply(json!({"findings": findings(&s)})) }
        (Method::Post, "/api/open") => {
            let n = open_path(&mut s, b["path"].as_str().unwrap_or(""), b["item"].as_str())?;
            let mut v = state_json(&s);
            v["notes"] = n["notes"].clone();
            json_reply(v)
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
            let mut v = state_json(&s);
            v["notes"] = json!(notes);
            json_reply(v)
        }
        (Method::Post, "/api/settings") => {
            s.settings.blender = b["blender"].as_str().filter(|x| !x.is_empty()).map(String::from);
            s.settings.official_tools = b["officialTools"].as_str().filter(|x| !x.is_empty()).map(String::from);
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
        (Method::Post, "/api/save") => {
            let target = b["path"].as_str().map(PathBuf::from).or_else(|| s.path.clone()).ok_or("no path to save to")?;
            let target = if target.extension().is_none() { target.with_extension("dtproj") } else { target };
            std::fs::write(&target, serde_json::to_vec_pretty(&s.project).unwrap()).map_err(|e| format!("{}: {}", target.display(), e))?;
            s.path = Some(target.clone());
            let nm = s.project["item"]["name"].as_str().unwrap_or("").to_string();
            s.settings.add_recent(&target.to_string_lossy(), &nm, "project");
            s.settings.save();
            json_reply(json!({"path": target.to_string_lossy(), "settings": state_json(&s)["settings"]}))
        }
        (Method::Post, "/api/export") => {
            let out = PathBuf::from(b["outdir"].as_str().ok_or("no output folder")?);
            let f = findings(&s);
            let errs: Vec<&Value> = f.iter().filter(|x| x["level"] == "error").collect();
            if !errs.is_empty() && b["force"] != true { return Ok(json_reply(json!({"ok": false, "log": [format!("{} problems must be fixed first (see Check)", errs.len())], "findings": f}))); }
            let bb = blender::find(s.settings.blender.as_deref());
            let r = project::export(&s.project, &schema(), bb.as_deref(), &out, &s.work, &project::Env { tools: official::find_tools(s.settings.official_tools.as_deref()), uv: official::find_uv() })?;
            if r.ok { s.project["item"] = r.item.clone(); }
            json_reply(json!({"ok": r.ok, "log": r.log, "files": r.files, "findings": findings(&s), "project": s.project}))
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

fn ctype(t: &str) -> Header { Header::from_bytes("Content-Type", t).unwrap() }

pub fn serve(state: State, port: u16, token: String, on_ready: impl FnOnce(String)) -> Result<(), String> {
    let server = Server::http(format!("127.0.0.1:{}", port)).map_err(|e| format!("could not listen on port {}: {}", port, e))?;
    let addr = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(port);
    on_ready(format!("http://127.0.0.1:{}/", addr));
    let st = Mutex::new(state);
    let st = std::sync::Arc::new(st);
    for req in server.incoming_requests() {
        let st = st.clone();
        let token = token.clone();
        std::thread::spawn(move || respond(&st, &token, req, addr));
    }
    Ok(())
}

fn respond(st: &Mutex<State>, token: &str, mut req: Request, port: u16) {
    let host_ok = req.headers().iter().find(|h| h.field.equiv("Host")).map(|h| { let v = h.value.as_str(); v == format!("127.0.0.1:{}", port) || v == format!("localhost:{}", port) }).unwrap_or(false);
    let url = req.url().to_string();
    let path = url.split('?').next().unwrap_or("").to_string();
    let reply: Reply = if !host_ok { (403, "text/plain", b"bad host".to_vec()) }
    else if path.starts_with("/api/") {
        let tok_ok = req.headers().iter().find(|h| h.field.equiv("X-DT-Token")).map(|h| h.value.as_str() == token).unwrap_or(false);
        if !tok_ok { (403, "text/plain", b"bad token".to_vec()) } else {
            let mut body = vec![];
            let _ = req.as_reader().read_to_end(&mut body);
            let m = req.method().clone();
            handle(st, &m, &url, &body)
        }
    } else {
        match path.as_str() {
            "/" | "/index.html" => (200, "text/html; charset=utf-8", INDEX.replace("__DT_TOKEN__", token).into_bytes()),
            "/app.js" => (200, "text/javascript; charset=utf-8", APP_JS.as_bytes().to_vec()),
            "/app.css" => (200, "text/css; charset=utf-8", APP_CSS.as_bytes().to_vec()),
            "/vendor/three.module.min.js" => (200, "text/javascript; charset=utf-8", THREE.as_bytes().to_vec()),
            _ => (404, "text/plain", b"not found".to_vec()),
        }
    };
    let _ = mesh::MAX_BYTES;
    let resp = Response::from_data(reply.2).with_status_code(reply.0).with_header(ctype(reply.1)).with_header(Header::from_bytes("Cache-Control", "no-store").unwrap());
    let _ = req.respond(resp);
}

pub fn open_initial(st: &mut State, f: &str) -> Result<(), String> { open_path(st, f, None).map(|_| ()) }
