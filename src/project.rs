//! The studio project: a JSON document (.dtproj) holding the source, the mod info, the part layout, the paint areas and the item itself.
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

use crate::{blender, mesh, official, tomlw};

/// The game build a project, a command-line flag or an API call names: "stable" or "staging". The newest build was once called "staging2", which is still read.
pub fn norm_branch(b: &str) -> Option<&'static str> {
    match b {
        // while the public build is the newest one, "stable" is the same build as "staging": one name for it everywhere
        "stable" => Some(if builds_differ(&crate::server::schema()) { "stable" } else { "staging" }),
        "staging" | "staging2" => Some("staging"),
        _ => None,
    }
}

/// Whether the schema's two game builds are different ones (they are not when the public build has caught up with the newest).
pub fn builds_differ(schema: &Value) -> bool { schema["branches"]["stable"]["build"] != schema["branches"]["staging"]["build"] }

/// A project that names "stable" while stable is the newest build is for "staging", as the rest of the program knows it.
/// Drop every `null` member of the item, at any depth: TOML has no null, so a null is only ever a leftover (an older build's rename wrote `axes = null` into
/// every joint, which the checker read as an empty table). Projects saved with them heal as they are opened.
pub fn strip_nulls(v: &mut Value) {
    match v {
        Value::Object(m) => { m.retain(|_, x| !x.is_null()); for x in m.values_mut() { strip_nulls(x); } }
        Value::Array(a) => { for x in a.iter_mut() { strip_nulls(x); } }
        _ => {}
    }
}

pub fn fix_branch(p: &mut Value) { if let Some(b) = p["branch"].as_str().and_then(norm_branch) { if p["branch"] != b { p["branch"] = json!(b); } } }

pub fn fwd_vec(f: &str) -> [f64; 3] {
    match f { "POS_Y" => [0.0, 1.0, 0.0], "NEG_X" => [-1.0, 0.0, 0.0], "POS_X" => [1.0, 0.0, 0.0], _ => [0.0, -1.0, 0.0] }
}

/// Blender world -> game frame (x left, y up, z forward), metres.
pub fn to_game(p: [f64; 3], fwd: &str, k: f64, shift: [f64; 3]) -> [f64; 3] {
    let f = fwd_vec(fwd);
    let l = [-f[1], f[0], 0.0]; // UP x fwd
    [(p[0] * l[0] + p[1] * l[1]) * k + shift[0], p[2] * k + shift[1], (p[0] * f[0] + p[1] * f[1]) * k + shift[2]]
}

pub fn v3(v: &Value) -> [f64; 3] {
    let a = v.as_array().cloned().unwrap_or_default();
    let g = |i: usize| a.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0);
    [g(0), g(1), g(2)]
}

pub fn r3(x: f64) -> f64 { (x * 1000.0).round() / 1000.0 }
pub fn vec3(a: [f64; 3]) -> Value { json!([r3(a[0]), r3(a[1]), r3(a[2])]) }

pub fn clean_name(s: &str, max: usize) -> String {
    let mut o: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == ' ' { c } else { '_' }).collect();
    o.truncate(max);
    let o = o.trim().to_string();
    if o.is_empty() { "unnamed".into() } else { o }
}

/// Whether the developers' packer makes the .mesh (true) or this editor's own writer does (false). The editor never needs their tools:
/// "auto" (the default) uses them only when they are there; "builtin" never does; "official" insists and fails when they are missing.
/// An older project's export.official true / false means auto / builtin.
pub fn pick_packer(export: &Value, tools_present: bool) -> Result<bool, String> {
    let packer = export["packer"].as_str().map(String::from).unwrap_or_else(|| if export["official"] == false { "builtin".into() } else { "auto".into() });
    match packer.as_str() {
        "official" if !tools_present => Err("You chose the developers' packer, but their tools were not found. Set the folder that holds mod_build.py in Settings, or choose the built-in writer (or Automatic) under Export.".into()),
        "official" => Ok(true),
        "builtin" => Ok(false),
        _ => Ok(tools_present),
    }
}

pub fn id_from(s: &str) -> String {
    let mut o: String = s.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    while o.contains("__") { o = o.replace("__", "_"); }
    let mut o = o.trim_matches('_').to_string();
    if o.is_empty() || !o.chars().next().unwrap().is_ascii_lowercase() { o = format!("m{}", o); }
    o.truncate(32);
    while o.ends_with('_') { o.pop(); }
    if let Some((h, t)) = o.rsplit_once('_') { if !t.is_empty() && t.chars().all(|c| c.is_ascii_digit()) { o = h.to_string(); } }
    o
}

pub fn blank(name: &str) -> Value {
    let id = id_from(name);
    json!({"format": 1, "branch": "staging", "source": {"kind": "none", "forward": "NEG_Y", "scale": 1.0, "shift": [0, 0, 0]},
           "mod": {"id": id, "name": name, "author": "", "version": 1}, "itemId": id,
           "parts": [], "assign": {}, "areas": {}, "files": {},
           "export": {"max_tris": 0, "auto_fit": true, "smooth_angle": 40, "apply_modifiers": true},
           "item": {"name": name}})
}

pub struct Obj { pub name: String, pub lo: [f64; 3], pub hi: [f64; 3], pub hidden: bool, pub chain: Vec<String> }

pub fn objs_game(scene: &Value, fwd: &str, k: f64, shift: [f64; 3]) -> Vec<Obj> {
    scene["objects"].as_array().cloned().unwrap_or_default().iter().map(|o| {
        let (a, b) = (v3(&o["bbox"][0]), v3(&o["bbox"][1]));
        let mut lo = [f64::MAX; 3];
        let mut hi = [f64::MIN; 3];
        for c in 0..8 {
            let p = [if c & 1 == 0 { a[0] } else { b[0] }, if c & 2 == 0 { a[1] } else { b[1] }, if c & 4 == 0 { a[2] } else { b[2] }];
            let g = if scene["frame"] == "game" { p } else { to_game(p, fwd, k, shift) };
            for i in 0..3 { lo[i] = lo[i].min(g[i]); hi[i] = hi[i].max(g[i]); }
        }
        Obj { name: o["name"].as_str().unwrap_or("").into(), lo, hi, hidden: o["hidden"] == true, chain: o["chain"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default() }
    }).collect()
}

/// The material slot a material name suggests (the game has paint, trim, rubber, steel, dark, glass, lamp, beacon, baked, mirror).
pub fn guess_slot(name: &str) -> &'static str {
    let l = name.to_lowercase();
    let any = |w: &[&str]| w.iter().any(|x| l.contains(x));
    if name == "<none>" || l.starts_with("int_") || l.starts_with("interior") { return "trim"; }
    if any(&["glass", "window", "windshield", "windscreen"]) { "glass" }
    else if any(&["mirror"]) { "mirror" }
    else if any(&["beacon", "strobe"]) { "beacon" }
    else if any(&["headlight", "head_light", "taillight", "tail_light", "brake_light", "lamp", "led", "indicator", "amber", "light"]) && !any(&["lightgr", "lightbl", "light_gr", "light_bl"]) { "lamp" }
    else if any(&["rubber", "tire", "tyre", "hose", "gasket", "seal"]) { "rubber" }
    else if any(&["chrome", "steel", "metal", "iron", "alumin", "silver", "bolt", "nut", "exhaust", "cable", "wire"]) { "steel" }
    else if any(&["plastic", "trim", "interior", "seat", "dash", "grill", "vent", "carpet", "fabric"]) { "trim" }
    else if any(&["black", "dark", "carbon"]) { "dark" }
    else { "paint" }
}

pub fn new_from_blend(path: &Path, name_hint: &str) -> Value {
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| name_hint.to_string());
    let mut p = blank(&stem);
    p["source"] = json!({"kind": "blend", "path": path.to_string_lossy(), "forward": "NEG_Y", "scale": 1.0, "shift": [0, 0, 0]});
    p
}

/// Open an exported or installed mod folder (format 2): item toml -> item, DIGM mesh -> preview scene, sounds and scripts stay referenced.
/// A format 1 mod is refused with the game's own words.
pub fn import_mod(dir: &Path, want_item: Option<&str>, branch: &str) -> Result<(Value, Vec<u8>, Value), String> {
    let mt: toml::Value = std::fs::read_to_string(dir.join("mod.toml")).map_err(|e| format!("mod.toml: {}", e))?.parse().map_err(|e| format!("mod.toml: {}", e))?;
    let mt = serde_json::to_value(&mt).map_err(|e| e.to_string())?;
    // a format 1 mod is converted as it is read (see convert.rs); the report of what was and was not converted travels with the project
    let format = match mt["format"].as_i64() {
        Some(2) => 2,
        Some(1) => 1,
        Some(n) => return Err(format!("mod.toml: written for mod format {}, this editor reads 1 (and converts it) and 2", n)),
        None => return Err("mod.toml: format is missing: it is 1 or 2".into()),
    };
    let items = mt["item"].as_array().cloned().unwrap_or_default();
    let it = items.iter().find(|i| Some(i["id"].as_str().unwrap_or("")) == want_item).or(items.first()).ok_or("mod.toml lists no [[item]]")?.clone();
    let file = it["file"].as_str().ok_or("item has no file")?;
    let t: toml::Value = std::fs::read_to_string(dir.join(file)).map_err(|e| format!("{}: {}", file, e))?.parse().map_err(|e| format!("{}: {}", file, e))?;
    let item = serde_json::to_value(&t).map_err(|e| e.to_string())?;
    let (item, conversion) = if format == 1 { let (i2, rep) = crate::convert::convert_item(&item, branch); (i2, Some(rep.to_json())) } else { (item, None) };
    let mut p = blank(item["name"].as_str().unwrap_or("Imported"));
    if let Some(c) = conversion { p["conversion"] = c; }
    p["mod"] = json!({"id": mt["id"], "name": mt["name"], "author": mt["author"], "version": mt["version"].as_i64().unwrap_or(1)});
    if let Some(n) = mt["needs_build"].as_i64() { p["mod"]["needs_build"] = json!(n); }
    // the mods this one needs: kept as they are, so an export writes them back
    if let Some(r) = mt["requires"].as_array().filter(|r| !r.is_empty()) { p["mod"]["requires"] = json!(r); }
    p["itemId"] = it["id"].clone();
    let ids: Vec<Value> = items.iter().map(|i| i["id"].clone()).collect();
    p["source"] = json!({"kind": "mesh", "path": dir.to_string_lossy(), "mesh": item["model"]["file"], "forward": "NEG_Y", "scale": 1.0, "shift": [0, 0, 0], "items": ids});
    p["item"] = item.clone();
    // a [drawbar] (the drop before the tow eye) is rewritten as a [tow_eye] as the mod is opened, on the newest build
    p["branch"] = json!(branch);
    crate::tow::upgrade_project(&mut p);
    let mut blob = vec![];
    let mut scene = json!({"frame": "game", "objects": [], "materials": [], "empties": []});
    let mut minfo = Value::Null;
    if let Some(mf) = item["model"]["file"].as_str() {
        if let Ok(bytes) = std::fs::read(dir.join(mf)) {
            match mesh::parse(&bytes) {
                Ok(m) => {
                    let colors = item["model"]["paint"].as_object().cloned().unwrap_or_default();
                    // the model's own frame to the item's: [model] axes and offset
                    scene = m.scene(&mut blob, &colors);
                    minfo = m.summary();
                    p["parts"] = Value::Array(m.parts.iter().enumerate().map(|(i, pt)| json!({"name": pt.name,
                        "parent": if pt.parent >= 0 { Some(&m.parts[pt.parent as usize].name) } else { None }, "origin": vec3(m.part_world(i).map(|x| x as f64))})).collect());
                }
                Err(e) => minfo = json!({"error": e}),
            }
        } else { minfo = json!({"error": format!("{} not found", mf)}); }
    }
    // the rig file (belts, wheels, posed parts): the editor reads which part rides which numbered frame
    let rig = item["model"]["rig"].as_str().and_then(|f| std::fs::read_to_string(dir.join(f)).ok()).and_then(|t| t.parse::<toml::Value>().ok()).and_then(|v| serde_json::to_value(&v).ok()).unwrap_or(Value::Null);
    Ok((p, blob, json!({"scene": scene, "mesh": minfo, "rig": rig})))
}

/// The scene of an opened mod's mesh with the project's moved pins (`pins`: part -> new origin, in the model's frame) applied: the preview and the rig's pins follow them.
pub fn mesh_scene(p: &Value) -> Result<(Value, Vec<u8>, Value), String> {
    let dir = PathBuf::from(p["source"]["path"].as_str().unwrap_or(""));
    let mf = p["source"]["mesh"].as_str().filter(|s| !s.is_empty()).ok_or("this item has no mesh")?;
    let mut bytes = std::fs::read(dir.join(mf)).map_err(|e| format!("{}: {}", mf, e))?;
    if let Some(pins) = p["pins"].as_object().filter(|m| !m.is_empty()) { bytes = mesh::move_origins(&bytes, pins)?; }
    let m = mesh::parse(&bytes)?;
    let colors = p["item"]["model"]["paint"].as_object().cloned().unwrap_or_default();
    let mut blob = vec![];
    let scene = m.scene(&mut blob, &colors);
    Ok((scene, blob, m.summary()))
}

fn copy_file(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::copy(src, dst).map(|_| ()).map_err(|e| format!("copy {}: {}", src.display(), e))
}

/// Every plain file the item names beside itself: scripts, the model's extra files and the voices' WAVs.
pub fn referenced_files(item: &Value) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    let mut add = |x: &Value| if let Some(f) = x.as_str() { if !v.iter().any(|y| y == f) { v.push(f.to_string()); } };
    if let Some(sc) = item["scripts"].as_object() { for x in sc.values() { add(x); } }
    for k in ["rig", "walk", "coarse"] { add(&item["model"][k]); }
    for e in item["engine_voice"].as_array().cloned().unwrap_or_default() { for s in e["samples"].as_array().cloned().unwrap_or_default() { add(&s["file"]); } add(&e["start"]["file"]); }
    for e in item["pump_voice"].as_array().cloned().unwrap_or_default() { add(&e["relief"]["file"]); }
    for e in item["track_voice"].as_array().cloned().unwrap_or_default() { for h in e["hits"].as_array().cloned().unwrap_or_default() { add(&h); } for b in e["beds"].as_array().cloned().unwrap_or_default() { add(&b["file"]); } }
    for e in item["klonk"].as_array().cloned().unwrap_or_default() { for k in ["files", "wiggles", "slams"] { for f in e[k].as_array().cloned().unwrap_or_default() { add(&f); } } }
    for e in item["ram_voice"].as_array().cloned().unwrap_or_default() { add(&e["hydraulic_raise"]); add(&e["hydraulic_lower"]); }
    for e in item["horn"].as_array().cloned().unwrap_or_default() { add(&e["file"]); }
    for e in item["loop_voice"].as_array().cloned().unwrap_or_default() { add(&e["file"]); }
    for e in item["bed_voice"].as_array().cloned().unwrap_or_default() { for k in ["bed_down", "bed_up"] { for f in e[k].as_array().cloned().unwrap_or_default() { add(&f); } } add(&e["hydraulic_raise"]); add(&e["hydraulic_lower"]); }
    for e in item["jolt_voice"].as_array().cloned().unwrap_or_default() { for f in e["jolt_klonks"].as_array().cloned().unwrap_or_default() { add(&f); } }
    for e in item["drive_voice"].as_array().cloned().unwrap_or_default() { for k in ["brake_hiss", "park_brake", "ground_asphalt", "ground_dirt", "ground_grass", "ground_gravel", "ground_mud", "ground_snow"] { add(&e[k]); } }
    v
}

/// What export may call on: the developers' tools folder and uv (which runs mod_walk.py and mod_coarse.py).
#[derive(Default, Clone)]
pub struct Env { pub tools: Option<PathBuf>, pub uv: Option<PathBuf>, /** every item of the mod as (id, item file), for mod.toml; empty means just this one */ pub items: Vec<(String, String)> }

/// A saved project holds one item (the old format: the project itself) or several: { "dtprojVersion": 2, "activeItem": n, "items": [project, ...] }.
pub fn split_doc(doc: Value) -> (Vec<Value>, usize) {
    if let Some(items) = doc["items"].as_array().filter(|a| !a.is_empty() && a.iter().all(|x| x["source"].is_object())) {
        return (items.clone(), doc["activeItem"].as_u64().unwrap_or(0) as usize);
    }
    (vec![doc], 0)
}
pub fn make_doc(mut items: Vec<Value>, active: usize) -> Value {
    if items.len() == 1 { return items.remove(0); }
    json!({"dtprojVersion": 2, "activeItem": active, "items": items})
}
/// The (id, item file) list mod.toml names.
pub fn item_list(projects: &[Value]) -> Vec<(String, String)> {
    projects.iter().map(|p| { let id = p["itemId"].as_str().unwrap_or("vehicle").to_string(); let f = format!("{}.toml", id); (id, f) }).collect()
}

pub struct ExportOut { pub ok: bool, pub log: Vec<String>, pub files: Vec<String>, pub item: Value }

/// Write the mod folder: mesh (via Blender for a .blend source, a plain copy or a recolour for an imported mesh), item toml, mod.toml (format 2),
/// and every file the item names.
pub fn export(p: &Value, schema: &Value, blender_bin: Option<&Path>, outdir: &Path, work: &Path, env: &Env) -> Result<ExportOut, String> {
    let mut log = vec![];
    let mut files = vec![];
    let mut item = p["item"].clone();
    // a .blend's ram halves (and the like) are packed turned along their line, as the game lays them. What the item places on such a part turns with it, in
    // the file only: `item` goes back into the open project, which keeps its figures as if the parts had no turn (else each export would turn them again)
    let turns = crate::rigrams::part_turns(p);
    let as_packed = |item: &Value| { let mut i = item.clone(); crate::rigrams::turn_item(&mut i, &turns); i };
    let id = p["itemId"].as_str().unwrap_or("vehicle").to_string();
    std::fs::create_dir_all(outdir).map_err(|e| format!("{}: {}", outdir.display(), e))?;
    let mesh_name = item["model"]["file"].as_str().unwrap_or("").trim_end_matches(".mesh").to_string();
    let mesh_name = if mesh_name.is_empty() { id.clone() } else { mesh_name };
    let kind = p["source"]["kind"].as_str().unwrap_or("none");
    let mut ok = true;
    let mut recolored = false;
    // which packer makes the .mesh: "auto" (the developers' tool when it is there, else the editor's own writer), "builtin", or "official" (their tool, refusing if it is missing).
    // An older project's export.official true / false means auto / builtin.
    let official = pick_packer(&p["export"], env.tools.is_some());
    if kind == "blend" {
        let bb = blender_bin.ok_or("Blender was not found: set its path in Settings")?;
        if official.is_err() { return Err(official.unwrap_err()); }
        let official = official.unwrap();
        log.push(if official { "Packing with the developers' packer (mod_build.py).".to_string() } else { "Packing with the built-in writer.".to_string() });
        let pp = work.join("export_project.json");
        std::fs::write(&pp, serde_json::to_vec(&crate::rigrams::with_turns(p)).unwrap()).map_err(|e| e.to_string())?;
        let r = blender::run(bb, Some(Path::new(p["source"]["path"].as_str().unwrap_or(""))), "export", &[pp.to_string_lossy().into(), outdir.to_string_lossy().into(), mesh_name.clone(), if official { "glb".into() } else { "mesh".into() }], work)?;
        if !turns.is_empty() { log.push(format!("Turned {} part(s) along the line the rig lays them on", turns.len())); }
        if !r.ok { return Ok(ExportOut { ok: false, log: vec![format!("Blender export failed:\n{}", blender::tail(&r.log, 12))], files, item }); }
        let res = r.result.unwrap();
        for k in ["notes", "warnings"] { for m in res[k].as_array().cloned().unwrap_or_default() { log.push(format!("{}: {}", if k == "notes" { "Note" } else { "Warning" }, m.as_str().unwrap_or(""))); } }
        for m in res["errors"].as_array().cloned().unwrap_or_default() { log.push(format!("ERROR: {}", m.as_str().unwrap_or(""))); ok = false; }
        if ok && official {
            // the developers' own packer: the GLB becomes the .mesh, with the checks the game makes of it
            let tools = env.tools.clone().unwrap();
            std::fs::write(outdir.join("mod.toml"), tomlw::emit_mod(&p["mod"], &(if env.items.is_empty() { vec![(id.clone(), format!("{}.toml", id))] } else { env.items.clone() }))).map_err(|e| e.to_string())?; // mod_build.py works on a mod folder
            let pr = blender::run(bb, None, "pack", &[tools.to_string_lossy().into(), outdir.to_string_lossy().into()], work)?;
            let res = pr.result.clone().unwrap_or(json!({"ok": false, "msg": blender::tail(&pr.log, 8), "out": ""}));
            if p["export"]["keep_glb"] != true { let _ = std::fs::remove_file(outdir.join(format!("{}.glb", mesh_name))); }
            for l in res["out"].as_str().unwrap_or("").lines().filter(|l| !l.trim().is_empty()) { log.push(format!("mod_build: {}", l.trim())); }
            if res["ok"] != true { log.push(format!("ERROR: the developers' packer (mod_build.py) refused the model: {}", res["msg"].as_str().unwrap_or("").trim())); ok = false; }
        }
        if ok {
            files.push(format!("{}.mesh", mesh_name));
            if !item["model"].is_object() { item["model"] = json!({}); }
            item["model"]["file"] = json!(format!("{}.mesh", mesh_name));
            // paint colours: keep the user's, add any area the export made that the item lacks
            if let Ok(rep) = std::fs::read_to_string(outdir.join(format!("{}_report.json", mesh_name))).map(|s| serde_json::from_str::<Value>(&s).unwrap_or(Value::Null)) {
                let mut paint = Map::new();
                let old = item["model"]["paint"].as_object().cloned().unwrap_or_default();
                for (a, c) in rep["paint"].as_object().cloned().unwrap_or_default() { paint.insert(a.clone(), old.get(&a).cloned().unwrap_or(c)); }
                if paint.is_empty() { if let Some(m) = item["model"].as_object_mut() { m.remove("paint"); } } else { item["model"]["paint"] = Value::Object(paint); }
            }
            let _ = std::fs::remove_file(outdir.join(format!("{}_report.json", mesh_name)));
            if let Ok(bytes) = std::fs::read(outdir.join(format!("{}.mesh", mesh_name))) {
                match mesh::parse(&bytes) {
                    Ok(m) => log.push(format!("Mesh: {} bytes ({:.1}% of the 16 MB limit), {} parts, {} triangles, {} paint areas", m.bytes, 100.0 * m.bytes as f64 / mesh::MAX_BYTES as f64, m.parts.len(), m.indices.len() / 3, m.areas.len())),
                    Err(e) => { log.push(format!("ERROR: the written mesh fails the game's rules: {}", e)); ok = false; }
                }
            }
        }
    } else if kind == "mesh" && p["source"]["mesh"].as_str().map(|s| !s.is_empty()).unwrap_or(false) { // an item with no model (drawn as its boxes) has no mesh to copy
        let src = Path::new(p["source"]["path"].as_str().unwrap_or("")).join(p["source"]["mesh"].as_str().unwrap_or(""));
        let dst = outdir.join(format!("{}.mesh", mesh_name));
        let pins = p["pins"].as_object().filter(|m| !m.is_empty());
        let colors = p["colors"].as_object().filter(|c| !c.is_empty());
        if pins.is_none() && colors.is_none() { if src != dst { copy_file(&src, &dst)?; } }
        else {
            let mut bytes = std::fs::read(&src).map_err(|e| format!("{}: {}", src.display(), e))?;
            if let Some(pn) = pins { bytes = mesh::move_origins(&bytes, pn)?; recolored = true; log.push(format!("Moved the pivot of {} part{} (ram pins); their geometry stays where it was", pn.len(), if pn.len() == 1 { "" } else { "s" })); }
            if let Some(c) = colors { let (out, n) = mesh::recolor(&bytes, c)?; bytes = out; recolored = recolored || n > 0; log.push(format!("Recoloured {} vertices of the mesh", n)); }
            std::fs::write(&dst, bytes).map_err(|e| format!("{}: {}", dst.display(), e))?;
        }
        files.push(format!("{}.mesh", mesh_name));
        if item["model"].is_object() { item["model"]["file"] = json!(format!("{}.mesh", mesh_name)); }
    }
    // every file the item names: scripts, rig/walk/coarse, voices' WAVs
    let src_dir = if kind == "mesh" { Some(PathBuf::from(p["source"]["path"].as_str().unwrap_or(""))) } else { None };
    // a far copy carries a code of the exact mesh it was made from: a recoloured mesh makes the old one stale, and the game refuses the whole mod for it
    let stale_coarse = recolored && item["model"]["coarse"].is_string();
    if stale_coarse { if let Some(m) = item["model"].as_object_mut() { m.remove("coarse"); } log.push("Note: the old far copy (.coarse) belongs to the mesh before it was recoloured, so it is left out; it is made again below where the developers' tools are available".into()); }
    for f in referenced_files(&item) {
        // a script edited in the editor is written from the project's text
        if let Some(t) = p["scriptsText"][&f].as_str() { std::fs::write(outdir.join(&f), t).map_err(|e| format!("{}: {}", f, e))?; files.push(f); continue; }
        let from = p["files"][&f].as_str().map(PathBuf::from).or_else(|| src_dir.as_ref().map(|d| d.join(&f)));
        match from {
            Some(src) if src.is_file() => { let dst = outdir.join(&f); if src != dst { copy_file(&src, &dst)?; } files.push(f); }
            _ => { log.push(format!("ERROR: file '{}' was not found", f)); ok = false; }
        }
    }
    if let Some(pic) = p["files"]["picture"].as_str() {
        if let Some(why) = crate::check::jpeg_problem(Path::new(pic)) { log.push(format!("Warning: the picture {}: the card would be drawn plain", why)); }
        else { copy_file(Path::new(pic), &outdir.join(format!("{}.jpg", id)))?; files.push(format!("{}.jpg", id)); }
    }
    let mut bound_rig = false;
    // manual part bindings on an opened mod: each part joins the numbered frame of the body it rides, as a [[posed]] row in the rig file
    if kind == "mesh" && ok {
        if let (Some(map), Some(rig_name)) = (p["bind"].as_object().filter(|m| !m.is_empty()), item["model"]["rig"].as_str().map(String::from)) {
            let src = src_dir.clone().unwrap_or_default().join(&rig_name);
            // the project's own rig file (the Rig tab) when it has one, else the mod's
            let own = crate::rigrams::has_own(p).then(|| p["rigFile"].clone());
            match own.or_else(|| std::fs::read_to_string(&src).ok().and_then(|t| t.parse::<toml::Value>().ok()).and_then(|v| serde_json::to_value(&v).ok())) {
                Some(mut rig) => {
                    let mut frames = item["model"]["frames"].as_array().cloned().unwrap_or_default();
                    let other = ["rigid_axle", "beam", "chain", "pinned_ram", "road_wheel"];
                    let rig_obj = rig.as_object_mut().unwrap();
                    let mut posed = rig_obj.get("posed").and_then(|v| v.as_array().cloned()).unwrap_or_default();
                    for (part, body) in map {
                        let Some(body) = body.as_str() else { continue };
                        // a part a body, a gimbal axis, the seat or the tailgate names is drawn by that row: the rig cannot pose it too
                        let named = item["body"].as_array().map(|a| a.iter().any(|b| b["part"].as_str() == Some(part))).unwrap_or(false)
                            || item["joint"].as_array().map(|a| a.iter().any(|j| j["axes"].as_array().map(|x| x.iter().any(|y| y["part"].as_str() == Some(part))).unwrap_or(false))).unwrap_or(false)
                            || item["seat"].as_array().map(|a| a.iter().any(|s| s["part"].as_str() == Some(part))).unwrap_or(false)
                            || item["tailgate"].as_array().map(|a| a.iter().any(|s| s["part"].as_str() == Some(part))).unwrap_or(false);
                        if named { log.push(format!("Warning: part '{}' is named by a body, axis, seat or tailgate row, which draws it: its binding was not written (change that row's body instead)", part)); continue; }
                        if other.iter().any(|t| rig_obj.get(*t).and_then(|v| v.as_array()).map(|a| a.iter().any(|r| r.as_object().map(|m| m.values().any(|x| x.as_str() == Some(part))).unwrap_or(false))).unwrap_or(false)) {
                            log.push(format!("Warning: part '{}' is posed by a wheel, axle, beam, chain or ram row: its binding was left as the rig has it", part)); continue;
                        }
                        let fi = match frames.iter().position(|f| f["body"].as_str() == Some(body) && f.get("at").is_none()) { Some(i) => i, None => { frames.push(json!({"body": body})); frames.len() - 1 } };
                        posed.retain(|r| r["part"].as_str() != Some(part));
                        posed.push(json!({"part": part, "frame": fi}));
                    }
                    rig_obj.insert("posed".into(), Value::Array(posed));
                    item["model"]["frames"] = Value::Array(frames);
                    if let Err(e) = std::fs::write(outdir.join(&rig_name), tomlw::emit_plain(&rig, "The rig file, with part bindings added by Dirt Town Mod Suite.")) { log.push(format!("ERROR: {}: {}", rig_name, e)); ok = false; }
                    else { bound_rig = true; log.push(format!("Wrote {} part binding(s) into {} as [[posed]] rows", map.len(), rig_name)); }
                }
                None => log.push(format!("Warning: the rig file {} could not be read: part bindings were not written", rig_name)),
            }
        }
    }
    // the project's own rig file (the Rig tab): written as the item's rig, a new `<id>_rig.toml` named in [model] rig when the item has none; an emptied rig
    // is left out and [model] no longer names it. (With part bindings the block above has already written it, bindings added.)
    if ok && crate::rigrams::has_own(p) && !bound_rig {
        let own = p["rigFile"].clone();
        let empty = own.as_object().map_or(true, |o| o.is_empty());
        let existing = item["model"]["rig"].as_str().map(String::from);
        if !item["model"].is_object() { if !empty { log.push("Warning: the rig file was not written: the item has no [model] for it to draw on".into()); } }
        else if empty {
            if let Some(n) = &existing { let _ = std::fs::remove_file(outdir.join(n)); files.retain(|f| f != n); if let Some(m) = item["model"].as_object_mut() { m.remove("rig"); } log.push(format!("The rig file {} is empty, so it is left out", n)); }
        } else {
            let rig_name = existing.clone().unwrap_or_else(|| format!("{}_rig.toml", id));
            match std::fs::write(outdir.join(&rig_name), tomlw::emit_plain(&own, "The rig file, written by Dirt Town Mod Suite.")) {
                Ok(()) => {
                    if existing.is_none() { item["model"]["rig"] = json!(rig_name.clone()); }
                    if !files.contains(&rig_name) { files.push(rig_name.clone()); }
                    let rows: usize = own.as_object().unwrap().values().map(|v| v.as_array().map_or(1, |a| a.len())).sum();
                    log.push(format!("Wrote the rig file {} ({} row(s), {} drawn ram(s))", rig_name, rows, own["pinned_ram"].as_array().map_or(0, |a| a.len())));
                }
                Err(e) => { log.push(format!("ERROR: {}: {}", rig_name, e)); ok = false; }
            }
        }
    }
    if ok {
        let comment = format!("{}, written by Dirt Town Mod Suite (mod format 2).\nFrame: x = left, y = up, z = forward. In-game behaviour is untested until the game loads it.", item["name"].as_str().unwrap_or(&id));
        std::fs::write(outdir.join(format!("{}.toml", id)), tomlw::emit(&as_packed(&item), schema, &comment)).map_err(|e| e.to_string())?;
        std::fs::write(outdir.join("mod.toml"), tomlw::emit_mod(&p["mod"], &(if env.items.is_empty() { vec![(id.clone(), format!("{}.toml", id))] } else { env.items.clone() }))).map_err(|e| e.to_string())?;
        files.push(format!("{}.toml", id));
        files.push("mod.toml".into());
        // the developers' far copy and walk surface: made from the finished folder, then named in [model]
        {
            let opts = &p["export"];
            let (want_walk, want_coarse) = (opts["walk"] == true, opts["coarse"] == true || stale_coarse);
            if want_coarse {
                // the editor's own far copy maker (`farcopy.rs`): no uv, Python or compiler needed
                let stem = format!("{}", mesh_name);
                match crate::farcopy::make_for_mod(outdir) {
                    Ok(m) => {
                        for (f, tris, kept, bytes) in &m.files { log.push(format!("far copy {}: {} triangles, level 1 {}, level 2 {}, {} bytes", f, tris, kept[0], kept[1], bytes)); }
                        let f = m.files.iter().map(|x| x.0.clone()).find(|f| f.trim_end_matches(".coarse") == stem).or_else(|| m.files.first().map(|x| x.0.clone()));
                        if let Some(f) = f { item["model"]["coarse"] = json!(f.clone()); if !files.contains(&f) { files.push(f); } std::fs::write(outdir.join(format!("{}.toml", id)), tomlw::emit(&as_packed(&item), schema, &comment)).map_err(|e| e.to_string())?; }
                    }
                    Err(e) => { tracing::warn!(target: "export", "no far copy for {}: {}", id, e); log.push(format!("Warning: no far copy was made ({}), so the game will draw the full model at every distance (the mod still loads)", e)); }
                }
            }
            if want_walk {
                // the editor's own walk fit (`walkfit.rs`): no uv, Python or developers' tools needed
                let skip = opts["walk_skip"].as_str().filter(|s| !s.trim().is_empty());
                let drawn: Vec<String> = opts["walk_drawn"].as_str().unwrap_or("").split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                let stem = format!("{}", mesh_name);
                let f = format!("{}.walk.toml", stem);
                if item["model"]["walk"].as_str().is_none() { item["model"]["walk"] = json!(f.clone()); std::fs::write(outdir.join(format!("{}.toml", id)), tomlw::emit(&as_packed(&item), schema, &comment)).map_err(|e| e.to_string())?; }
                match crate::walkfit::make_for_mod(outdir, skip, &drawn) {
                    Ok(m) => { for n in &m.notes { log.push(n.clone()); } for (file, line) in &m.files { log.push(format!("walk surface: {}", line)); if !files.contains(file) { files.push(file.clone()); } } }
                    Err(e) => { tracing::warn!(target: "export", "no walk surface for {}: {}", id, e); log.push(format!("Warning: the walk surface was not made ({}): a player on foot has nothing to stand on (the mod still loads)", e)); }
                }
            }
        }
        log.push(format!("Wrote {} files to {}", files.len(), outdir.display()));
    }
    Ok(ExportOut { ok, log, files, item })
}

#[cfg(test)]
mod packer_tests {
    use super::*;
    use serde_json::json;
    #[test] fn auto_uses_their_tool_only_when_it_is_there() { assert_eq!(pick_packer(&json!({}), true), Ok(true)); assert_eq!(pick_packer(&json!({}), false), Ok(false)); assert_eq!(pick_packer(&json!({"packer": "auto"}), false), Ok(false)); }
    #[test] fn builtin_never_uses_it() { assert_eq!(pick_packer(&json!({"packer": "builtin"}), true), Ok(false)); assert_eq!(pick_packer(&json!({"packer": "builtin"}), false), Ok(false)); }
    #[test] fn official_insists() { assert_eq!(pick_packer(&json!({"packer": "official"}), true), Ok(true)); assert!(pick_packer(&json!({"packer": "official"}), false).unwrap_err().contains("not found")); }
    #[test] fn an_older_project_keeps_its_meaning() { assert_eq!(pick_packer(&json!({"official": false}), true), Ok(false)); assert_eq!(pick_packer(&json!({"official": true}), true), Ok(true)); assert_eq!(pick_packer(&json!({"official": true}), false), Ok(false)); }
}

#[cfg(test)]
mod branch_name_tests {
    use super::norm_branch;
    #[test] fn the_newest_build_is_staging_and_the_old_name_still_reads() {
        assert_eq!(norm_branch("staging"), Some("staging"));
        assert_eq!(norm_branch("staging2"), Some("staging"));
        assert_eq!(norm_branch("stable"), Some("stable"), "the public build is behind the newest again");
        assert_eq!(norm_branch("beta"), None);
    }
    #[test] fn a_project_saved_for_staging2_is_checked_as_staging() {
        // the check reads the build off the project: the old spelling must not fall back to something else
        let p = serde_json::json!({"branch": "staging2"});
        assert_eq!(p["branch"].as_str().and_then(norm_branch), Some("staging"));
    }
}

#[cfg(test)]
mod branch_catch_up_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn stable_is_read_as_the_newest_build_only_while_the_two_builds_are_one() {
        let schema = crate::server::schema();
        assert!(builds_differ(&schema), "the public build is behind the newest again");
        let mut p = json!({"branch": "stable"}); fix_branch(&mut p); assert_eq!(p["branch"], "stable");
        let mut q = json!({"name": "no branch yet"}); fix_branch(&mut q); assert!(q["branch"].is_null());
        let mut same = schema.clone(); same["branches"]["stable"]["build"] = same["branches"]["staging"]["build"].clone();
        assert!(!builds_differ(&same), "the one-build case is still recognised");
    }
}
