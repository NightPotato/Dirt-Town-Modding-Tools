//! Dirt Town Mod Suite: turn a Blender model into a Dirt Town vehicle mod and edit it in a viewport.
#[cfg(feature = "gui")]
mod gui;
#[cfg(feature = "native")]
mod native;
mod update; mod audio; mod mcp;
mod convert; mod auto; mod blender; mod check; mod official; mod mesh; mod project; mod server; mod settings; mod tomlw;

use serde_json::Value;
use std::path::PathBuf;

fn usage() {
    println!("Dirt Town Mod Suite {}\n\nusage:\n  dt-studio [FILE]                               open the desktop editor (FILE: .blend, .dtproj or a mod folder)\n  dt-studio --serve [FILE] [--port N] [--no-browser]   same editor in your browser instead of a window\n  dt-studio check <mod folder>                   check an installed/exported mod against the game's rules\n  dt-studio export <project.dtproj> <out folder> write the mod folder without the editor\n  dt-studio blender                              show the Blender that will be used\n  dt-studio mcp                                  serve the checker and schema to AI agents over MCP (stdio)", env!("CARGO_PKG_VERSION"));
}

fn open_browser(url: &str) {
    let r = if cfg!(windows) { std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn() }
        else if cfg!(target_os = "macos") { std::process::Command::new("open").arg(url).spawn() }
        else { std::process::Command::new("xdg-open").arg(url).spawn() };
    if r.is_err() { println!("Open {} in your browser.", url); }
}

pub fn new_state() -> server::State {
    let work = std::env::temp_dir().join(format!("dt-studio-{}", std::process::id()));
    server::State { slots: vec![server::Slot::default()], active: 0, project: project::blank("New vehicle"), path: None, scene: serde_json::json!({"frame": "game", "objects": [], "materials": [], "empties": []}),
        geom: vec![], mesh_info: Value::Null, rig: Value::Null, settings: settings::Settings::load(), work, docs: vec![None], doc: 0 }
}

fn print_findings(f: &[Value]) -> bool {
    let mut bad = false;
    for x in f {
        let e = x["level"] == "error";
        bad |= e;
        println!("{}: [{}] {}", if e { "ERROR" } else { "warning" }, x["where"].as_str().unwrap_or(""), x["msg"].as_str().unwrap_or(""));
    }
    bad
}

fn main() {
    update::cleanup();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("-h") | Some("--help") => return usage(),
        Some("blender") => {
            let s = settings::Settings::load();
            match blender::find(s.blender.as_deref()) { Some(p) => println!("{}", p.display()), None => { println!("Blender not found (set DT_BLENDER or the path in Settings)"); std::process::exit(1) } }
            return;
        }
        Some("check") => {
            let mut st = new_state();
            let dir = args.get(1).cloned().unwrap_or_default();
            if let Err(e) = server::load_mod_dir(&mut st, &PathBuf::from(&dir)) { eprintln!("{}", e); std::process::exit(2); }
            // --branch stable | staging2: which game build the mod is for (default staging2, the newest)
            if let Some(i) = args.iter().position(|a| a == "--branch") {
                let b = args.get(i + 1).cloned().unwrap_or_default();
                if b != "stable" && b != "staging2" { eprintln!("--branch is stable or staging2"); std::process::exit(2); }
                st.project["branch"] = serde_json::json!(b); for s in st.slots.iter_mut() { s.project["branch"] = serde_json::json!(b); }
            }
            let all = server::all_findings(&st);
            let multi = all.len() > 1;
            let mut bad = false;
            for (id, f, mesh_err) in &all {
                if multi { println!("item {}:", id); }
                if let Some(e) = mesh_err { println!("ERROR: [mesh] {}", e); bad = true; }
                bad |= print_findings(f);
            }
            bad |= print_findings(&server::mod_level_findings(&st));
            println!("{}", if bad { "FAILED" } else { "OK" });
            std::process::exit(bad as i32);
        }
        Some("mcp") => { mcp::run(); return; }
        Some("export") => {
            let (Some(pf), Some(out)) = (args.get(1), args.get(2)) else { return usage() };
            match cli_export(pf, out) {
                Ok((ok, log)) => { for l in &log { println!("{}", l); } std::process::exit(if ok { 0 } else { 1 }) }
                Err(e) => { eprintln!("{}", e); std::process::exit(2) }
            }
        }
        _ => {}
    }
    let serve_mode = args.iter().any(|a| a == "--serve") || !cfg!(feature = "gui");
    let mut port = 0u16;
    let mut browser = true;
    let mut native_mode = false;
    let mut file: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--port" => { i += 1; port = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(0); }
            "--no-browser" => browser = false,
            "--serve" => {}
            "--native" => native_mode = true,
            a if !a.starts_with('-') => file = Some(a.to_string()),
            _ => return usage(),
        }
        i += 1;
    }
    let token: String = {
        use std::collections::hash_map::RandomState;
        use std::hash::{BuildHasher, Hasher};
        (0..4).map(|_| { let mut h = RandomState::new().build_hasher(); h.write_u64(std::process::id() as u64); format!("{:016x}", h.finish()) }).collect()
    };
    #[cfg(feature = "native")]
    if native_mode || !cfg!(feature = "gui") && !args.iter().any(|a| a == "--serve") {
        if let Err(e) = native::run(file) { eprintln!("{}", e); std::process::exit(1); }
        return;
    }
    #[cfg(not(feature = "native"))]
    let _ = native_mode;
    #[cfg(feature = "gui")]
    if !serve_mode { return gui::run(file); }
    let mut st = new_state();
    if let Some(f) = file {
        // opened lazily by the first state request would hide errors; do it now and say what happened
        match server_open(&mut st, &f) { Ok(()) => {}, Err(e) => eprintln!("{}", e) }
    }
    let url_token = token.clone();
    let r = server::serve(st, port, token, move |url| {
        let full = format!("{}", url);
        println!("Dirt Town Mod Suite is running at {}\nPress Ctrl+C to stop.", full);
        let _ = &url_token;
        if browser { open_browser(&full); }
    });
    if let Err(e) = r { eprintln!("{}", e); std::process::exit(1); }
}

/// Write the mod folder for a saved project: (passed, the export log). Prints nothing (the MCP server shares it).
pub fn cli_export(pf: &str, out: &str) -> Result<(bool, Vec<String>), String> {
    let st = new_state();
    let doc: Value = std::fs::read(pf).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or_else(|| format!("cannot read {}", pf))?;
    let (projects, _) = project::split_doc(doc);
    let bb = blender::find(st.settings.blender.as_deref());
    let env = project::Env { tools: official::find_tools(st.settings.official_tools.as_deref()), uv: official::find_uv(), items: project::item_list(&projects) };
    let (mut ok, mut log) = (true, vec![]);
    for p in &projects { let r = project::export(p, &server::schema(), bb.as_deref(), &PathBuf::from(out), &st.work, &env)?; log.extend(r.log.iter().cloned()); ok &= r.ok; }
    Ok((ok, log))
}

fn server_open(st: &mut server::State, f: &str) -> Result<(), String> { server::open_initial(st, f) }
