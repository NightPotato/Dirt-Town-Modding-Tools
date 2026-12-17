//! Finding Blender and running the embedded scan / export scripts in it (headless).
use std::path::{Path, PathBuf};
use std::process::Command;

const SCAN: &str = include_str!("../blender/scan.py");
const EXPORT: &str = include_str!("../blender/export.py");
const PACK: &str = include_str!("../blender/pack.py");

pub fn find(configured: Option<&str>) -> Option<PathBuf> {
    let mut cands: Vec<PathBuf> = vec![];
    if let Some(c) = configured { if !c.is_empty() { cands.push(c.into()); } }
    if let Ok(e) = std::env::var("DT_BLENDER") { cands.push(e.into()); }
    if let Ok(path) = std::env::var("PATH") {
        let exe = if cfg!(windows) { "blender.exe" } else { "blender" };
        for d in std::env::split_paths(&path) { cands.push(d.join(exe)); }
    }
    if cfg!(windows) {
        for root in ["C:\\Program Files\\Blender Foundation", "C:\\Program Files (x86)\\Blender Foundation"] {
            if let Ok(rd) = std::fs::read_dir(root) {
                let mut v: Vec<_> = rd.flatten().map(|e| e.path()).collect();
                v.sort();
                v.reverse();
                for d in v { cands.push(d.join("blender.exe")); }
            }
        }
        if let Ok(la) = std::env::var("LOCALAPPDATA") { cands.push(Path::new(&la).join("Programs\\Blender Foundation\\Blender\\blender.exe")); }
    } else {
        for p in ["/usr/bin/blender", "/usr/local/bin/blender", "/opt/blender/blender", "/snap/bin/blender", "/var/lib/flatpak/exports/bin/org.blender.Blender"] { cands.push(p.into()); }
        if let Ok(h) = std::env::var("HOME") { cands.push(Path::new(&h).join(".local/bin/blender")); }
    }
    cands.into_iter().find(|p| p.is_file())
}

pub struct Run { pub ok: bool, pub log: String, pub result: Option<serde_json::Value> }

pub fn run(blender: &Path, blend: Option<&Path>, script: &str, args: &[String], work: &Path) -> Result<Run, String> {
    std::fs::create_dir_all(work).map_err(|e| e.to_string())?;
    let (name, text) = match script { "scan" => ("scan.py", SCAN), "pack" => ("pack.py", PACK), _ => ("export.py", EXPORT) };
    let sp = work.join(name);
    std::fs::write(&sp, text).map_err(|e| e.to_string())?;
    let mut c = Command::new(blender);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flash for each Blender run
    }
    c.arg("-b").arg("--factory-startup");
    if let Some(b) = blend { c.arg(b); }
    c.arg("--python-exit-code").arg("1").arg("--python").arg(&sp).arg("--").args(args);
    tracing::info!(target: "blender", "{} {} {}", blender.display(), script, args.join(" "));
    let out = c.output().map_err(|e| { tracing::error!(target: "blender", "could not start {}: {}", blender.display(), e); format!("could not start Blender ({}): {}", blender.display(), e) })?;
    let log = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let result = log.lines().rev().find_map(|l| l.strip_prefix("DTRESULT ")).and_then(|j| serde_json::from_str(j).ok());
    if !(out.status.success() && result.is_some()) { tracing::error!(target: "blender", "{} failed ({}); the end of its output:\n{}", script, out.status, tail(&log, 25)); }
    Ok(Run { ok: out.status.success() && result.is_some(), log, result })
}

pub fn tail(log: &str, n: usize) -> String {
    let l: Vec<&str> = log.lines().filter(|l| !l.trim().is_empty()).collect();
    l[l.len().saturating_sub(n)..].join("\n")
}
