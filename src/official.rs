//! The developers' own tools (the zip's tools/mod_build.py, mod_coarse.py, mod_walk.py): where they are, and running them.
//! mod_build.py runs in Blender's Python (stdlib only); the other two are `uv run` scripts and need uv (and, for the far copy, a C++ compiler).
use std::path::{Path, PathBuf};
use std::process::Command;

/// The developers' tools are optional: the editor exports with its own writer without them. `DT_NO_OFFICIAL=1` pretends they are not there (for tests).
pub fn find_tools(configured: Option<&str>) -> Option<PathBuf> {
    if std::env::var_os("DT_NO_OFFICIAL").is_some() { return None; }
    let mut c: Vec<PathBuf> = vec![];
    if let Some(p) = configured { if !p.is_empty() { c.push(p.into()); } }
    if let Ok(p) = std::env::var("DT_OFFICIAL_TOOLS") { c.push(p.into()); }
    if let Ok(exe) = std::env::current_exe() { if let Some(d) = exe.parent() { c.push(d.join("tools")); c.push(d.join("../../tools")); } }
    let home = crate::settings::home();
    c.push(home.join("Downloads/dirt-town-mods/tools"));
    c.push(home.join("Downloads/dirt-town-mods/tools"));
    c.push(home.join("Projects/DirtTownMods/Ref/official/format2/tools"));
    if let Ok(cwd) = std::env::current_dir() { c.push(cwd.join("tools")); c.push(cwd.join("../../Ref/official/format2/tools")); }
    c.into_iter().find(|p| p.join("mod_build.py").is_file())
}

pub fn find_uv() -> Option<PathBuf> {
    let exe = if cfg!(windows) { "uv.exe" } else { "uv" };
    let path = std::env::var("PATH").ok()?;
    std::env::split_paths(&path).map(|d| d.join(exe)).find(|p| p.is_file())
}

pub struct Out { pub ok: bool, pub text: String }

/// uv run <tools>/<script> <mod> [extra args]
pub fn run_uv(uv: &Path, tools: &Path, script: &str, mod_dir: &Path, extra: &[String]) -> Out {
    let mut c = Command::new(uv);
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    c.arg("run").arg(tools.join(script)).arg(mod_dir).args(extra);
    match c.output() {
        Ok(o) => Out { ok: o.status.success(), text: format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)).trim().to_string() },
        Err(e) => Out { ok: false, text: format!("could not start uv: {}", e) },
    }
}

/// A mod's manifest names its `format`. A mod loader's own mod.toml (name, version, loader) does not: the mod it carries is further down.
fn is_manifest(d: &Path) -> bool {
    std::fs::read_to_string(d.join("mod.toml")).map(|t| t.lines().any(|l| { let l = l.trim_start(); l.starts_with("format") && l[6..].trim_start().starts_with('=') })).unwrap_or(false)
}
/// The folder that holds a mod's manifest, at `d` or a few folders down (a folder named `official` is tried first).
pub fn find_mod_root(d: &Path, depth: u32) -> Option<PathBuf> {
    if is_manifest(d) { return Some(d.to_path_buf()); }
    if depth == 0 { return None; }
    let mut subs: Vec<PathBuf> = std::fs::read_dir(d).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    subs.sort_by_key(|p| (p.file_name().map(|n| n != "official").unwrap_or(true), p.clone()));
    subs.into_iter().find_map(|s| find_mod_root(&s, depth - 1))
}

/// Unpack a mod .zip into `dest` (emptied first) and return the folder that holds mod.toml. Entry names are checked (no `..`, no absolute paths, no links).
pub fn unzip_mod(zip_path: &Path, dest: &Path) -> Result<PathBuf, String> {
    let f = std::fs::File::open(zip_path).map_err(|e| format!("{}: {}", zip_path.display(), e))?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| format!("{} is not a readable zip: {}", zip_path.display(), e))?;
    let _ = std::fs::remove_dir_all(dest);
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let mut total = 0u64;
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = e.enclosed_name() else { return Err(format!("the zip holds an unsafe path: {}", e.name())); };
        if e.is_symlink() { continue; }
        let out = dest.join(rel);
        if e.is_dir() { std::fs::create_dir_all(&out).map_err(|e| e.to_string())?; continue; }
        total += e.size();
        if total > 512 << 20 { return Err("the zip unpacks to more than 512 MB; refusing".into()); }
        if let Some(d) = out.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
        let mut o = std::fs::File::create(&out).map_err(|e| e.to_string())?;
        std::io::copy(&mut e, &mut o).map_err(|e| e.to_string())?;
    }
    // the manifest at the root or a few folders down (a loader's own mod.toml, with no format, is passed over)
    find_mod_root(dest, 5).ok_or_else(|| "the zip holds no mod manifest (a mod.toml with a format key)".to_string())
}

#[cfg(test)]
mod root_tests {
    use super::*;
    fn tree(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("dt_root_{}_{}", name, std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    #[test] fn a_plain_mod_is_its_own_root() { let d = tree("plain"); std::fs::write(d.join("mod.toml"), "format = 2\nid = \"a\"\n").unwrap(); assert_eq!(find_mod_root(&d, 5), Some(d.clone())); let _ = std::fs::remove_dir_all(&d); }
    #[test] fn a_loaders_package_leads_to_the_mod_inside() {
        let d = tree("loader"); std::fs::write(d.join("mod.toml"), "name = \"X\"\nversion = \"2.0\"\nloader = \"2.4.0\"\n").unwrap();
        let inner = d.join("official").join("x"); std::fs::create_dir_all(&inner).unwrap(); std::fs::write(inner.join("mod.toml"), "format = 1\nid = \"x\"\n").unwrap();
        assert_eq!(find_mod_root(&d, 5), Some(inner.clone()), "the loader's own manifest has no format");
        let outer = tree("outer"); std::fs::create_dir_all(outer.join("mods")).unwrap(); std::fs::rename(&d, outer.join("mods").join("x")).unwrap();
        assert_eq!(find_mod_root(&outer, 5), Some(outer.join("mods").join("x").join("official").join("x")), "found from a folder above, too");
        let _ = std::fs::remove_dir_all(&outer);
    }
    #[test] fn a_folder_with_no_manifest_has_no_root() { let d = tree("none"); std::fs::write(d.join("mod.toml"), "name = \"only a loader\"\n").unwrap(); assert_eq!(find_mod_root(&d, 5), None); let _ = std::fs::remove_dir_all(&d); }
    #[test] fn format_is_a_key_not_a_word_in_a_value() { let d = tree("word"); std::fs::write(d.join("mod.toml"), "name = \"format = 2\"\n").unwrap(); assert_eq!(find_mod_root(&d, 5), None); let _ = std::fs::remove_dir_all(&d); }
}
