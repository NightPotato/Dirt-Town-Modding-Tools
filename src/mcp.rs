//! `dt-studio mcp`: the same checks the editor makes, offered to AI coding agents (OpenCode, Claude Code and any other client of the Model
//! Context Protocol) over standard input and output. Newline-delimited JSON-RPC 2.0; nothing here writes anything but protocol to stdout.
//! Tools: check a mod folder against the format 2 rules, list a mod's contents, look up the schema's tables and keys, and export a saved project.
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::PathBuf;

fn tools() -> Value {
    json!([
        {"name": "check_mod", "description": "Check a Dirt Town format 2 mod folder (or a .zip/loader package folder) against the game's rules, as the Mod Suite's Checks panel does. Returns every finding with the place it is in, and whether the mod passes.",
         "inputSchema": {"type": "object", "properties": {"path": {"type": "string", "description": "the mod folder (the one with mod.toml)"}, "branch": {"type": "string", "enum": ["staging", "stable"], "description": "the game build to check for (default staging, the newest)"}}, "required": ["path"]}},
        {"name": "inspect_mod", "description": "Summarise a mod folder: its items and, for each, the bodies, joints, rams, controls, units and model files it declares.",
         "inputSchema": {"type": "object", "properties": {"path": {"type": "string"}}, "required": ["path"]}},
        {"name": "describe_schema", "description": "Look up the format 2 tables the Mod Suite knows: with no table, list them; with a table, list its keys with their type, range, default and meaning (the developers' ranges).",
         "inputSchema": {"type": "object", "properties": {"table": {"type": "string", "description": "a table name such as body, joint, ram, road_drive, bracket"}}}},
        {"name": "export_project", "description": "Write the mod folder for a saved Mod Suite project (.dtproj), like the Export tab. Returns the export log. Writes only into the output folder you give.",
         "inputSchema": {"type": "object", "properties": {"project": {"type": "string", "description": "path of the .dtproj"}, "out": {"type": "string", "description": "folder to write the mod into"}}, "required": ["project", "out"]}},
        {"name": "physics_report", "description": "Work out a mod's vehicle physics with no game, as the Physics tab does: mass, centre of mass, each wheel's load, sag and spring travel, axle and track loads, tip and slide angles, drive pull per gear, brakes, top speed and flags; optionally test-drive it on flat test ground (settle, launch, brake, turn, climb, tilt, or all). Returns Markdown.",
         "inputSchema": {"type": "object", "properties": {"path": {"type": "string", "description": "the mod folder (the one with mod.toml)"}, "item": {"type": "string", "description": "one item id (default: every item)"},
             "test": {"type": "string", "enum": ["settle", "launch", "brake", "turn", "climb", "tilt", "all"], "description": "a test drive to run as well"}, "speed_kmh": {"type": "number", "description": "brake and turn tests start at this speed (default 30)"},
             "steer": {"type": "number", "description": "turn test: share of full lock, -1..1, left positive (default 0.5)"}, "grade_pct": {"type": "number", "description": "climb test grade, percent (default 20)"}, "grip": {"type": "number", "description": "ground grip as a multiple of the tyres' own (default 1)"},
             "payload": {"type": "string", "description": "a load in the first bed: tonnes (\"18.5\"), or half, full (level with the rails) or heaped (to the crown), or gvm (what brings it to the GVM given in ratings)"}, "density": {"type": "number", "description": "t/m3 a half, full or heaped bed is filled at (default 1.6, loose dirt)"},
             "set": {"type": "object", "additionalProperties": {"type": "number"}, "description": "keys to try changed, JSON pointer into the item to number, e.g. {\"/wheels/suspension_freq\": 2.2, \"/body/0/center_of_mass/1\": 0.9}; the report then lists the figures that move"},
             "limits": {"type": "string", "enum": ["general", "before2026", "higher"], "description": "the NHVR mass limits to check the axle groups against (default general, from August 2026)"}, "tyres": {"type": "string", "enum": ["duals", "singles", "wide"], "description": "what the drive axles run for the road limits (default duals)"},
             "ratings": {"type": "object", "description": "the maker's figures, kg: tare, tare_front (the tare's load on the front axle group), gvm (atm for a towed item), gcm, front_axle and rear_axle (axle group ratings); the report checks the item against them", "properties": {"tare": {"type": "number"}, "tare_front": {"type": "number"}, "gvm": {"type": "number"}, "gcm": {"type": "number"}, "front_axle": {"type": "number"}, "rear_axle": {"type": "number"}}},
             "fit": {"type": "array", "items": {"type": "string", "enum": ["mass", "springs", "all"]}, "description": "fits from the ratings, tried without writing them: mass (the heaviest body's mass and centre of mass for the tare and its front share), springs (one spring set for the machine loaded to GVM)"},
             "sheet": {"type": "string", "description": "the maker's spec sheet, a PDF file path or an http(s) link: a Volvo model-range sheet is read by its tables (weights per wheelbase, plated and design ratings, turning circle, tyres, engines), another by the labels it knows (GVM, GCM, tare, axle ratings). Its ratings fill in those not given above, and its keys (rim radius, steer lock, engine torque) go in under set; the report lists what it used and checks the item's axles against it"},
             "sheet_pick": {"type": "object", "description": "what to take from the sheet in place of its defaults", "properties": {"wheelbase": {"type": "number", "description": "the column, mm (default: nearest the item's)"}, "plated": {"type": "boolean", "description": "plated ratings, not the maker's design ratings"}, "engine": {"type": "string", "description": "an engine by its code on the sheet (default: nearest the item's torque)"}, "add_bodies": {"type": "array", "items": {"type": "string"}, "description": "the item's bodies the sheet's bare chassis weight leaves out (default: its beds)"}}}}, "required": ["path"]}}
    ])
}

fn text(s: String, err: bool) -> Value { json!({"content": [{"type": "text", "text": s}], "isError": err}) }
fn arg<'a>(a: &'a Value, k: &str) -> Option<&'a str> { a[k].as_str().filter(|s| !s.is_empty()) }

fn check_mod(a: &Value) -> Result<String, String> {
    let dir = arg(a, "path").ok_or("path is required")?;
    let mut st = crate::new_state();
    crate::server::load_mod_dir(&mut st, &PathBuf::from(dir))?;
    if let Some(b) = arg(a, "branch") {
        let Some(b) = crate::project::norm_branch(&b) else { return Err("branch is stable or staging".into()); };
        st.project["branch"] = json!(b); for s in st.slots.iter_mut() { s.project["branch"] = json!(b); }
    }
    let all = crate::server::all_findings(&st);
    let multi = all.len() > 1;
    let mut out = String::new(); let mut bad = false;
    fn line(out: &mut String, bad: &mut bool, x: &Value) { let e = x["level"] == "error"; *bad |= e; out.push_str(&format!("{}: [{}] {}\n", if e { "ERROR" } else { "warning" }, x["where"].as_str().unwrap_or(""), x["msg"].as_str().unwrap_or(""))); }
    for (id, f, mesh_err) in &all {
        if multi { out.push_str(&format!("item {}:\n", id)); }
        if let Some(e) = mesh_err { out.push_str(&format!("ERROR: [mesh] {}\n", e)); bad = true; }
        for x in f { line(&mut out, &mut bad, x); }
    }
    for x in &crate::server::mod_level_findings(&st) { line(&mut out, &mut bad, x); }
    out.push_str(if bad { "FAILED\n" } else { "OK\n" });
    Ok(out)
}

fn physics_report(a: &Value) -> Result<String, String> {
    let path = a["path"].as_str().ok_or("path is required")?;
    let mut setup = crate::physics::sim::Setup::default();
    if let Some(v) = a["speed_kmh"].as_f64() { setup.speed_kmh = v; }
    if let Some(v) = a["steer"].as_f64() { setup.steer = v.clamp(-1.0, 1.0); }
    if let Some(v) = a["grade_pct"].as_f64() { setup.grade_pct = v; }
    if let Some(v) = a["grip"].as_f64() { setup.ground_mu = v.max(0.05); }
    let mut opts = crate::PhysOpts { payload: a["payload"].as_str().map(String::from).or_else(|| a["payload"].as_f64().map(|t| t.to_string())), density: a["density"].as_f64().unwrap_or(1.6), ..Default::default() };
    if let Some(o) = a["set"].as_object() { for (k, v) in o { if let Some(x) = v.as_f64() { opts.set.insert(k.clone(), x); } } }
    opts.limits = match a["limits"].as_str() { Some("before2026") => crate::physics::road::Limits::GeneralBefore2026, Some("higher") => crate::physics::road::Limits::Higher, _ => crate::physics::road::Limits::General };
    if let Some(o) = a["ratings"].as_object() { for k in crate::physics::ratings::KEYS { if let Some(x) = o.get(k).and_then(Value::as_f64) { opts.ratings.set(k, Some(x)); } } }
    if let Some(f) = a["fit"].as_array() { opts.fit = f.iter().filter_map(|x| x.as_str().map(String::from)).collect(); }
    opts.sheet = a["sheet"].as_str().map(String::from);
    let sp = &a["sheet_pick"];
    opts.sheet_pick = crate::SheetPick { wheelbase: sp["wheelbase"].as_f64(), plated: sp["plated"].as_bool().unwrap_or(false), engine: sp["engine"].as_str().map(String::from),
        add: sp["add_bodies"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()) };
    opts.tyres = match a["tyres"].as_str() { Some("singles") => crate::physics::road::Tyres::Single, Some("wide") => crate::physics::road::Tyres::WideSingle, _ => crate::physics::road::Tyres::Dual };
    crate::physics_text(path, a["item"].as_str(), a["test"].as_str(), &setup, &opts)
}

fn inspect_mod(a: &Value) -> Result<String, String> {
    let dir = arg(a, "path").ok_or("path is required")?;
    let mut st = crate::new_state();
    crate::server::load_mod_dir(&mut st, &PathBuf::from(dir))?;
    let mut out = format!("mod {} “{}” version {}\n", st.slots.first().map(|_| st.project["mod"]["id"].as_str().unwrap_or("")).unwrap_or(""), st.project["mod"]["name"].as_str().unwrap_or(""), st.project["mod"]["version"]);
    let names = |v: &Value, key: &str| -> String { v.as_array().map(|a| a.iter().filter_map(|x| x[key].as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default() };
    for (i, sl) in st.slots.iter().enumerate() {
        let p = if i == st.active { &st.project } else { &sl.project };
        let it = &p["item"];
        out.push_str(&format!("\nitem {} “{}”\n", p["itemId"].as_str().unwrap_or(""), it["name"].as_str().unwrap_or("")));
        for (k, label) in [("body", "bodies"), ("joint", "joints"), ("ram", "rams"), ("control", "controls"), ("axle", "axles"), ("seat", "seats"), ("engine", "engines"), ("container", "containers"), ("recovery", "tow points")] {
            let v = &it[k]; let n = v.as_array().map(|a| a.len()).unwrap_or(0);
            if n > 0 { let l = names(v, "name"); out.push_str(&format!("  {} ({}){}\n", label, n, if l.is_empty() { String::new() } else { format!(": {}", l) })); }
        }
        let tables: Vec<&str> = it.as_object().map(|o| o.keys().map(|s| s.as_str()).filter(|k| !["name", "body", "joint", "ram", "control", "axle", "seat", "engine", "container", "recovery", "scripts", "tune"].contains(k)).collect()).unwrap_or_default();
        if !tables.is_empty() { out.push_str(&format!("  other tables: {}\n", tables.join(", "))); }
        if let Some(m) = it["model"]["file"].as_str() { out.push_str(&format!("  model: {}\n", m)); }
    }
    Ok(out)
}

fn describe_schema(a: &Value) -> Result<String, String> {
    let sc = crate::server::schema();
    let tables = sc["tables"].as_object().ok_or("no schema")?;
    let Some(t) = arg(a, "table") else {
        let order: Vec<&str> = sc["order"].as_array().map(|o| o.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        return Ok(order.iter().map(|k| format!("{}: {}", k, tables.get(*k).and_then(|t| t["title"].as_str()).unwrap_or(""))).collect::<Vec<_>>().join("\n"));
    };
    let spec = tables.get(t).ok_or_else(|| format!("no table '{}'", t))?;
    let mut out = format!("[{}] {}{}\n{}\n", t, spec["title"].as_str().unwrap_or(""), if spec["array"] == true { " (a list of rows)" } else { "" }, spec["help"].as_str().unwrap_or(""));
    let fields = |fs: &Value, ind: &str, out: &mut String| for f in fs.as_array().cloned().unwrap_or_default() {
        let mut r = format!("{}{} : {}", ind, f["key"].as_str().unwrap_or(""), f["type"].as_str().unwrap_or(""));
        if f["req"] == true { r.push_str(" (required)"); }
        if !f["min"].is_null() || !f["max"].is_null() { r.push_str(&format!(" range {}..{}", f["min"], f["max"])); }
        if let Some(u) = f["unit"].as_str() { r.push_str(&format!(" {}", u)); }
        if !f["default"].is_null() { r.push_str(&format!(" default {}", f["default"])); }
        if let Some(e) = f["enum"].as_array() { r.push_str(&format!(" one of {}", e.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join("|"))); }
        if let Some(h) = f["help"].as_str() { r.push_str(&format!(" — {}", h)); }
        out.push_str(&r); out.push('\n');
    };
    fields(&spec["fields"], "  ", &mut out);
    if let Some(c) = spec["children"].as_object() { for (k, ch) in c { out.push_str(&format!("  [{}.{}]\n", t, k)); fields(&ch["fields"], "    ", &mut out); } }
    Ok(out)
}

fn export_project(a: &Value) -> Result<String, String> {
    let (pf, out) = (arg(a, "project").ok_or("project is required")?, arg(a, "out").ok_or("out is required")?);
    let (ok, log) = crate::cli_export(pf, out)?;
    Ok(format!("{}\n{}", log.join("\n"), if ok { "exported" } else { "export finished with errors" }))
}

fn handle(m: &Value) -> Option<Value> {
    let id = m.get("id")?.clone(); // a message without an id is a notification: no reply
    let method = m["method"].as_str().unwrap_or("");
    let ok = |r: Value| Some(json!({"jsonrpc": "2.0", "id": id, "result": r}));
    match method {
        "initialize" => ok(json!({"protocolVersion": m["params"]["protocolVersion"].as_str().unwrap_or("2024-11-05"), "capabilities": {"tools": {}}, "serverInfo": {"name": "dt-studio", "version": env!("CARGO_PKG_VERSION")},
            "instructions": "Checks and inspects Dirt Town format 2 mods and looks up their schema. Start with check_mod on a mod folder; use describe_schema to see what a table accepts."})),
        "ping" => ok(json!({})),
        "tools/list" => ok(json!({"tools": tools()})),
        "tools/call" => {
            let name = m["params"]["name"].as_str().unwrap_or("");
            let a = &m["params"]["arguments"];
            let r = match name { "check_mod" => check_mod(a), "inspect_mod" => inspect_mod(a), "describe_schema" => describe_schema(a), "export_project" => export_project(a), "physics_report" => physics_report(a), _ => return Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32602, "message": format!("unknown tool {}", name)}})) };
            ok(match r { Ok(s) => text(s, false), Err(e) => text(e, true) })
        }
        _ => Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("method not found: {}", method)}})),
    }
}

pub fn run() {
    let stdin = std::io::stdin(); let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() { continue; }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(m) => handle(&m),
            Err(e) => Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": format!("parse error: {}", e)}})),
        };
        if let Some(r) = reply { let _ = writeln!(out, "{}", r); let _ = out.flush(); }
    }
}

#[cfg(test)]
mod mcp_tests {
    use super::*;
    fn call(m: Value) -> Value { handle(&m).expect("a reply") }
    #[test]
    fn handshake_lists_the_tools_and_ignores_notifications() {
        let r = call(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-03-26"}}));
        assert_eq!(r["result"]["protocolVersion"], "2025-03-26"); assert_eq!(r["result"]["serverInfo"]["name"], "dt-studio");
        assert!(handle(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).is_none());
        let t = call(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}));
        let names: Vec<&str> = t["result"]["tools"].as_array().unwrap().iter().filter_map(|x| x["name"].as_str()).collect();
        assert_eq!(names, ["check_mod", "inspect_mod", "describe_schema", "export_project", "physics_report"]);
    }
    #[test]
    fn schema_lookup_and_errors() {
        let r = call(json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "describe_schema", "arguments": {"table": "ram"}}}));
        assert_eq!(r["result"]["isError"], false);
        assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("rate_deg"));
        let bad = call(json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "describe_schema", "arguments": {"table": "nope"}}}));
        assert_eq!(bad["result"]["isError"], true);
        let un = call(json!({"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": "x", "arguments": {}}}));
        assert_eq!(un["error"]["code"], -32602);
        assert_eq!(call(json!({"jsonrpc": "2.0", "id": 6, "method": "zzz"}))["error"]["code"], -32601);
    }
}
