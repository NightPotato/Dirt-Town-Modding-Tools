//! Dirt Town Mod Suite: turn a Blender model into a Dirt Town vehicle mod and edit it in a viewport.
#[cfg(feature = "native")]
mod native;
#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod oldglibc;
mod running_gear; mod rigrams; mod rename; mod beltloop; mod update; mod audio; mod mcp; mod tow; mod claw; mod scriptapi;
mod log; mod snippets; mod repo; mod farcopy; mod hull; mod walkfit;
mod convert; mod auto; mod blender; mod check; mod official; mod mesh; mod project; mod server; mod settings; mod tomlw;

use serde_json::Value;
use std::path::PathBuf;

fn usage() {
    println!("Dirt Town Mod Suite {}\n\nusage:\n  dt-studio [FILE]                               open the desktop editor (FILE: .blend, .dtproj or a mod folder)\n  dt-studio far <mod folder>                     make each item's far copy (.coarse) of its packed .mesh (no uv or Python needed)\n  dt-studio walk <mod folder> [--skip PATTERN]    fit each item's walk surface (the convex hulls a player on foot stands on) to its packed .mesh\n  dt-studio repo [--listen ADDR] [--data DIR] [--seed DIR]   serve the script-template repository (read-only) (default 127.0.0.1:8787)\n  dt-studio check <mod folder>                   check an installed/exported mod against the game's rules\n  dt-studio export <project.dtproj> <out folder> write the mod folder without the editor\n  dt-studio blender                              show the Blender that will be used\n  dt-studio mcp                                  serve the checker and schema to AI agents over MCP (stdio)", env!("CARGO_PKG_VERSION"));
}

pub fn new_state() -> server::State {
    // tests run side by side in one process: each state gets a folder of its own there
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = if cfg!(test) { format!("-{}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) } else { String::new() };
    let work = std::env::temp_dir().join(format!("dt-studio-{}{}", std::process::id(), n));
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
    log::init();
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
            // --branch stable | staging: which game build the mod is for (default staging, the newest)
            if let Some(i) = args.iter().position(|a| a == "--branch") {
                let b = args.get(i + 1).cloned().unwrap_or_default();
                let Some(b) = project::norm_branch(&b) else { eprintln!("--branch is stable or staging"); std::process::exit(2); };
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
        Some("walk") => {
            let Some(dir) = args.get(1) else { return usage() };
            let skip = args.iter().position(|a| a == "--skip").and_then(|i| args.get(i + 1)).cloned();
            let drawn: Vec<String> = args.iter().position(|a| a == "--drawn").map(|i| args[i + 1..].iter().take_while(|a| !a.starts_with("--")).cloned().collect()).unwrap_or_default();
            match walkfit::make_for_mod(&PathBuf::from(dir), skip.as_deref(), &drawn) {
                Ok(m) => { for n in &m.notes { println!("{}", n); } for (_, line) in &m.files { println!("{}", line); } return; }
                Err(e) => { eprintln!("walk: {}", e); std::process::exit(2); }
            }
        }
        Some("far") => {
            let Some(dir) = args.get(1) else { return usage() };
            match farcopy::make_for_mod(&PathBuf::from(dir)) {
                Ok(m) => { for (f, tris, kept, bytes) in &m.files { println!("{}: {} triangles, level 1 {}, level 2 {}, {} bytes", f, tris, kept[0], kept[1], bytes); } for n in &m.notes { println!("{}", n); } println!("Make the far copies again whenever a .mesh is packed again: the game refuses a far copy made from another mesh."); return; }
                Err(e) => { eprintln!("far: {}", e); std::process::exit(2); }
            }
        }
        Some("repo") => {
            let arg = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
            let listen = arg("--listen").unwrap_or_else(|| "127.0.0.1:8787".into());
            let dir = PathBuf::from(arg("--data").unwrap_or_else(|| "repo-data".into()));
            // the key callers must send: from the environment or a file, not the command line, which anyone on the machine can read
            let key = match arg("--key-file") { Some(f) => match std::fs::read_to_string(&f) { Ok(k) => Some(k.trim().to_string()), Err(e) => { eprintln!("{}: {}", f, e); std::process::exit(2) } }, None => std::env::var("DT_REPO_KEY").ok().filter(|k| !k.is_empty()) };
            if key.as_deref().map_or(false, |k| !repo::key_ok(k)) { eprintln!("the key must be 8 to 200 letters, digits and -_.~+/="); std::process::exit(2); }
            let cfg = repo::Config { dir, key };
            // --seed FOLDER: add the templates in FOLDER that the repository does not have yet (tools/script-repo/templates is the curated set)
            if let Some(from) = arg("--seed") {
                match repo::seed(&cfg, &PathBuf::from(&from)) {
                    Ok((a, k, r)) => { println!("seeded from {}: {} added, {} already there", from, a, k); for l in &r { eprintln!("refused {}", l); } if !r.is_empty() { std::process::exit(2); } }
                    Err(e) => { eprintln!("{}", e); std::process::exit(2); }
                }
            }
            if let Err(e) = repo::serve(&listen, cfg) { eprintln!("{}", e); std::process::exit(2); }
            return;
        }
        Some("export") => {
            let (Some(pf), Some(out)) = (args.get(1), args.get(2)) else { return usage() };
            match cli_export(pf, out) {
                Ok((ok, log)) => { for l in &log { println!("{}", l); } std::process::exit(if ok { 0 } else { 1 }) }
                Err(e) => { eprintln!("{}", e); std::process::exit(2) }
            }
        }
        _ => {}
    }
    let mut file: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--native" => {} // the window is the default; the flag is kept so old launchers still work
            a if !a.starts_with('-') => file = Some(a.to_string()),
            _ => return usage(),
        }
        i += 1;
    }
    // the window (egui); a build without it (--no-default-features) is the command line only
    #[cfg(feature = "native")]
    {
        if let Err(e) = native::run(file) { eprintln!("{}", e); std::process::exit(1); }
        return;
    }
    #[cfg(not(feature = "native"))]
    {
        let _ = file;
        eprintln!("this build has no window: it runs the commands below.\n");
        usage();
        std::process::exit(2);
    }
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

