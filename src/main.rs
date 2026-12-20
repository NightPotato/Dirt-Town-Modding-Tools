//! Dirt Town Mod Suite: turn a Blender model into a Dirt Town vehicle mod and edit it in a viewport.
#[cfg(feature = "native")]
mod native;
mod update; mod audio; mod mcp;
mod log; mod snippets; mod repo; mod farcopy; mod hull; mod walkfit; mod physics;
mod convert; mod auto; mod blender; mod check; mod official; mod mesh; mod project; mod server; mod settings; mod tomlw;

use serde_json::Value;
use std::path::PathBuf;

fn usage() {
    println!("Dirt Town Mod Suite {}\n\nusage:\n  dt-studio [FILE]                               open the desktop editor (FILE: .blend, .dtproj or a mod folder)\n  dt-studio far <mod folder>                     make each item's far copy (.coarse) of its packed .mesh (no uv or Python needed)\n  dt-studio walk <mod folder> [--skip PATTERN]    fit each item's walk surface (the convex hulls a player on foot stands on) to its packed .mesh\n  dt-studio repo [--listen ADDR] [--data DIR] [--seed DIR]   serve the script-template repository (read-only) (default 127.0.0.1:8787)\n  dt-studio check <mod folder>                   check an installed/exported mod against the game's rules\n  dt-studio physics <mod folder> [--item ID] [--test NAME] [--speed KMH] [--steer -1..1] [--grade PCT] [--payload T|half|full|heaped] [--density T/M3] [--set /path/key=N]... [--limits general|before2026|higher] [--tyres duals|singles|wide] [--tare KG] [--tare-front KG] [--gvm KG] [--gcm KG] [--front-axle KG] [--rear-axle KG] [--fit mass,springs] [--payload gvm] [--sheet PDF|URL [--wheelbase MM] [--plated] [--engine CODE] [--add-bodies a,b|none]]   each item's balance, wheel loads, tip angles, gearing, road axle limits and the maker's ratings (kg, or tonnes as 28t), from its spec sheet with --sheet; --test runs a test drive (settle, launch, brake, turn, climb, tilt or all)\n  dt-studio sheet <PDF|URL> [--lines]           what a maker's spec sheet gives (a Volvo model-range sheet by its tables, others by their labels)\n  dt-studio export <project.dtproj> <out folder> write the mod folder without the editor\n  dt-studio blender                              show the Blender that will be used\n  dt-studio mcp                                  serve the checker and schema to AI agents over MCP (stdio)", env!("CARGO_PKG_VERSION"));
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
        Some("sheet") => {
            // what a maker's spec sheet (a PDF file or link) gives; --lines prints its text as read, with where each word starts
            let Some(src) = args.get(1) else { return usage() };
            if args.iter().any(|a| a == "--lines") {
                match physics::sheet::fetch(src).and_then(|b| physics::pdf::read(&b)) {
                    Ok(pages) => { for (i, p) in pages.iter().enumerate() { println!("-- page {}", i + 1); for l in p { println!("{:7.1} | {}", l.y, l.words.iter().map(|w| format!("{}@{:.0}", w.text, w.x0)).collect::<Vec<_>>().join("  ")); } } return; }
                    Err(e) => { eprintln!("sheet: {}", e); std::process::exit(2) }
                }
            }
            match physics::sheet::read(src) {
                Ok(s) => { print!("{}", physics::sheet::markdown(&s)); return; }
                Err(e) => { eprintln!("sheet: {}", e); std::process::exit(2) }
            }
        }
        Some("physics") => {
            let Some(dir) = args.get(1) else { return usage() };
            let arg = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
            let num = |k: &str| arg(k).and_then(|v| v.parse::<f64>().ok());
            let mut setup = physics::sim::Setup::default();
            if let Some(v) = num("--speed") { setup.speed_kmh = v; }
            if let Some(v) = num("--steer") { setup.steer = v; }
            if let Some(v) = num("--grade") { setup.grade_pct = v; }
            if let Some(v) = num("--secs") { setup.secs = v; }
            if let Some(v) = num("--grip") { setup.ground_mu = v; }
            let mut opts = PhysOpts { payload: arg("--payload"), density: num("--density").unwrap_or(1.6), ..Default::default() };
            for (i, a) in args.iter().enumerate() {
                if a != "--set" { continue; }
                let Some((k, v)) = args.get(i + 1).and_then(|kv| kv.split_once('=')) else { eprintln!("physics: --set wants /path/to/key=number"); std::process::exit(2) };
                let Ok(v) = v.trim().parse::<f64>() else { eprintln!("physics: --set {}: not a number", k); std::process::exit(2) };
                opts.set.insert(if k.starts_with('/') { k.to_string() } else { format!("/{}", k.replace('.', "/")) }, v);
            }
            if let Some(l) = arg("--limits") { opts.limits = match l.as_str() { "before2026" => physics::road::Limits::GeneralBefore2026, "higher" | "hml" => physics::road::Limits::Higher, _ => physics::road::Limits::General }; }
            for (flag, key) in [("--tare", "tare"), ("--tare-front", "tare_front"), ("--gvm", "gvm"), ("--atm", "gvm"), ("--gcm", "gcm"), ("--front-axle", "front_axle"), ("--rear-axle", "rear_axle")] {
                if let Some(v) = arg(flag) { match mass_arg(&v) { Some(x) => opts.ratings.set(key, Some(x)), None => { eprintln!("physics: {} {}: kg, or tonnes as 28t", flag, v); std::process::exit(2) } } }
            }
            if let Some(f) = arg("--fit") { opts.fit = f.split(',').map(|s| s.trim().to_string()).collect(); }
            opts.sheet = arg("--sheet");
            opts.sheet_pick = SheetPick { wheelbase: num("--wheelbase"), plated: args.iter().any(|a| a == "--plated"), engine: arg("--engine"), add: arg("--add-bodies").map(|a| a.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && s != "none").collect()) };
            if let Some(t) = arg("--tyres") { opts.tyres = match t.as_str() { "singles" | "single" => physics::road::Tyres::Single, "wide" => physics::road::Tyres::WideSingle, _ => physics::road::Tyres::Dual }; }
            match physics_text(dir, arg("--item").as_deref(), arg("--test").as_deref(), &setup, &opts) {
                Ok(t) => { print!("{}", t); return; }
                Err(e) => { eprintln!("physics: {}", e); std::process::exit(2); }
            }
        }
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
            let cfg = repo::Config { dir };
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

/// What the physics command and tool may change before working it out: a payload (tonnes, or half, full or heaped of the first bed at
/// `density` t/m3), keys set by JSON pointer, and the road limits the axle groups are checked against.
#[derive(Clone, Debug)]
pub struct PhysOpts {
    pub payload: Option<String>, pub density: f64, pub set: std::collections::BTreeMap<String, f64>, pub limits: physics::road::Limits, pub tyres: physics::road::Tyres,
    /// the maker's figures (kg), and which fits to make from them: "mass", "springs"
    pub ratings: physics::ratings::Ratings, pub fit: Vec<String>,
    /// a maker's spec sheet (a PDF file or link) to take ratings and keys from, and what to pick from it; figures given above win
    pub sheet: Option<String>, pub sheet_pick: SheetPick,
}
impl Default for PhysOpts { fn default() -> Self { PhysOpts { payload: None, density: 1.6, set: Default::default(), limits: physics::road::Limits::General, tyres: physics::road::Tyres::Dual, ratings: Default::default(), fit: vec![], sheet: None, sheet_pick: Default::default() } } }

/// What to take from a spec sheet in place of its defaults: the wheelbase column (mm), plated ratings over design, an engine by its code,
/// and the item's bodies to add to the chassis weight (None: its beds).
#[derive(Clone, Debug, Default)]
pub struct SheetPick { pub wheelbase: Option<f64>, pub plated: bool, pub engine: Option<String>, pub add: Option<Vec<String>> }

/// A mass from words: kg ("28000", "28000kg") or tonnes ("28t").
pub fn mass_arg(s: &str) -> Option<f64> {
    let s = s.trim().to_lowercase();
    if let Some(t) = s.strip_suffix("kg") { return t.trim().parse().ok(); }
    if let Some(t) = s.strip_suffix('t') { return t.trim().parse::<f64>().ok().map(|x| x * 1000.0); }
    s.parse().ok()
}

/// The physics report (and, with `test`, test drives) for each item of a mod folder, or the one named. Prints nothing (the MCP server shares it).
pub fn physics_text(dir: &str, item: Option<&str>, test: Option<&str>, setup: &physics::sim::Setup, opts: &PhysOpts) -> Result<String, String> {
    let mut st = new_state();
    server::load_mod_dir(&mut st, &PathBuf::from(dir))?;
    let tests: Vec<physics::sim::Test> = match test {
        None => vec![],
        Some("all") => physics::sim::Test::ALL.to_vec(),
        Some(t) => vec![physics::sim::Test::from_name(t).ok_or_else(|| format!("no test {} (settle, launch, brake, turn, climb, tilt or all)", t))?],
    };
    let mut out = String::new();
    let mut found = false;
    let sheet = match &opts.sheet { Some(src) => Some(physics::sheet::read(src)?), None => None };
    for (i, sl) in st.slots.iter().enumerate() {
        let p = if i == st.active { &st.project } else { &sl.project };
        let id = p["itemId"].as_str().unwrap_or("").to_string();
        if item.map_or(false, |x| x != id) { continue; }
        found = true;
        // a sheet's figures and keys, under those given by hand
        let mut set = opts.set.clone();
        let mut rt = opts.ratings.clone();
        let mut from_sheet = String::new();
        if let Some(s) = &sheet {
            let mut pick = physics::sheet::default_pick(s, &p["item"], &id);
            let sp = &opts.sheet_pick;
            if let Some(w) = sp.wheelbase { pick.column = s.columns.iter().enumerate().min_by(|a, b| (a.1 - w).abs().partial_cmp(&(b.1 - w).abs()).unwrap()).map_or(0, |c| c.0); }
            if sp.plated { pick.design = false; }
            if let Some(e) = &sp.engine { pick.engine = s.engines.iter().position(|x| x.code.eq_ignore_ascii_case(e)).or(pick.engine); pick.torque = pick.engine.is_some(); }
            if let Some(a) = &sp.add { pick.add = a.clone(); }
            let pl = physics::sheet::plan(s, &pick, &p["item"], &id, &set, &rt);
            for k in physics::ratings::KEYS { if rt.get(k).is_none() { rt.set(k, pl.ratings.get(k)); } }
            for (k, v) in &pl.set { set.entry(k.clone()).or_insert(*v); }
            from_sheet = physics::sheet::plan_markdown(s, &pick, &pl);
        }
        let opts = &PhysOpts { ratings: rt, ..opts.clone() };
        // fits from the ratings go in with the keys set by hand, mass first (the springs are sized on the fitted machine)
        let mut fits = String::new();
        let wants = |k: &str| opts.fit.iter().any(|f| f == k || f == "all");
        if wants("mass") {
            match physics::ratings::fit_mass(&p["item"], &id, &set, &opts.ratings) {
                Ok(f) => { fits.push_str(&physics::ratings::fit_markdown("Fitted to the tare", &f.set, &f.notes, &[])); set.extend(f.set); }
                Err(e) => fits.push_str(&format!("## Fitted to the tare\n\n- not fitted: {}\n\n", e)),
            }
        }
        if wants("springs") {
            match physics::ratings::springs(&p["item"], &id, &set, &opts.ratings, opts.density) {
                Ok(f) => { fits.push_str(&physics::ratings::fit_markdown("Springs for GVM", &f.set, &f.notes, &f.lines)); set.extend(f.set); }
                Err(e) => fits.push_str(&format!("## Springs for GVM\n\n- not fitted: {}\n\n", e)),
            }
        }
        let load = match opts.payload.as_deref() {
            Some("gvm") | Some("atm") => Some(physics::ratings::to_gvm(&p["item"], &id, &set, &opts.ratings, opts.density).ok_or("--payload gvm needs a GVM above the item's own mass")?),
            Some(s) => physics::variant::load_from(&p["item"], s, opts.density)?,
            None => None,
        };
        let v = physics::variant::Variant { set, load, pose: vec![] };
        let r = physics::variant::report(&p["item"], &id, &v);
        out.push_str(&r.markdown());
        out.push_str(&physics::road::markdown(&r, opts.limits, opts.tyres));
        let checks = physics::ratings::checks(&p["item"], &id, &v, &opts.ratings, opts.density);
        out.push_str(&physics::ratings::markdown(&opts.ratings, &checks, physics::ratings::towed(&r.rig)));
        out.push_str(&from_sheet);
        out.push_str(&fits);
        if !v.is_plain() { out.push_str(&physics::variant::markdown(&physics::report(&p["item"], &id), &r, &v)); }
        for t in &tests {
            let run = physics::sim::run(&r.rig, &physics::sim::Setup { test: *t, ..setup.clone() });
            out.push_str(&format!("\n## Test drive: {}\n\n{}\n\n", t.name(), run.verdict));
            for (k, v) in &run.summary { out.push_str(&format!("- {}: {}\n", k, v)); }
            for n in &run.notes { out.push_str(&format!("- note: {}\n", n)); }
        }
        out.push('\n');
    }
    if !found { return Err(format!("no item {} in {}", item.unwrap_or(""), dir)); }
    Ok(out)
}
