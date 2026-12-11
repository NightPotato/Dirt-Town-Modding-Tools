//! Dirt Town Vehicle Studio: turn a Blender model into a Dirt Town vehicle mod and edit it in a viewport.
#[cfg(feature = "gui")]
mod gui;
mod audio; mod auto; mod blender; mod check; mod official; mod mesh; mod project; mod server; mod settings; mod tomlw;

use serde_json::Value;
use std::path::PathBuf;

fn usage() {
    println!("Dirt Town Vehicle Studio {}\n\nusage:\n  dt-studio [FILE]                               open the desktop editor (FILE: .blend, .dtproj or a mod folder)\n  dt-studio --serve [FILE] [--port N] [--no-browser]   same editor in your browser instead of a window\n  dt-studio check <mod folder>                   check an installed/exported mod against the game's rules\n  dt-studio export <project.dtproj> <out folder> write the mod folder without the editor\n  dt-studio blender                              show the Blender that will be used", env!("CARGO_PKG_VERSION"));
}

fn open_browser(url: &str) {
    let r = if cfg!(windows) { std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn() }
        else if cfg!(target_os = "macos") { std::process::Command::new("open").arg(url).spawn() }
        else { std::process::Command::new("xdg-open").arg(url).spawn() };
    if r.is_err() { println!("Open {} in your browser.", url); }
}

pub fn new_state() -> server::State {
    let work = std::env::temp_dir().join(format!("dt-studio-{}", std::process::id()));
    server::State { project: project::blank("New vehicle"), path: None, scene: serde_json::json!({"frame": "game", "objects": [], "materials": [], "empties": []}),
        geom: vec![], mesh_info: Value::Null, rig: Value::Null, settings: settings::Settings::load(), work }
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
            if let Err(e) = (|| -> Result<(), String> {
                let (p, geom, extra) = project::import_mod(&PathBuf::from(&dir), None)?;
                st.project = p; st.geom = geom; st.mesh_info = extra["mesh"].clone();
                Ok(())
            })() { eprintln!("{}", e); std::process::exit(2); }
            if let Some(e) = st.mesh_info["error"].as_str() { println!("ERROR: [mesh] {}", e); }
            let bad = print_findings(&server::findings(&st)) || st.mesh_info["error"].is_string();
            println!("{}", if bad { "FAILED" } else { "OK" });
            std::process::exit(bad as i32);
        }
        Some("export") => {
            let (Some(pf), Some(out)) = (args.get(1), args.get(2)) else { return usage() };
            let st = new_state();
            let p: Value = match std::fs::read(pf).ok().and_then(|b| serde_json::from_slice(&b).ok()) { Some(v) => v, None => { eprintln!("cannot read {}", pf); std::process::exit(2) } };
            let bb = blender::find(st.settings.blender.as_deref());
            match project::export(&p, &server::schema(), bb.as_deref(), &PathBuf::from(out), &st.work, &project::Env { tools: official::find_tools(st.settings.official_tools.as_deref()), uv: official::find_uv() }) {
                Ok(r) => { for l in &r.log { println!("{}", l); } std::process::exit(if r.ok { 0 } else { 1 }) }
                Err(e) => { eprintln!("{}", e); std::process::exit(2) }
            }
        }
        _ => {}
    }
    let serve_mode = args.iter().any(|a| a == "--serve") || !cfg!(feature = "gui");
    let mut port = 0u16;
    let mut browser = true;
    let mut file: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--port" => { i += 1; port = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(0); }
            "--no-browser" => browser = false,
            "--serve" => {}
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
        println!("Dirt Town Vehicle Studio is running at {}\nPress Ctrl+C to stop.", full);
        let _ = &url_token;
        if browser { open_browser(&full); }
    });
    if let Err(e) = r { eprintln!("{}", e); std::process::exit(1); }
}

fn server_open(st: &mut server::State, f: &str) -> Result<(), String> { server::open_initial(st, f) }
