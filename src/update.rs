//! Updates from the project's GitHub releases: on launch the program asks for the latest release in the background, and when it is newer offers to
//! download it. A download is only installed when its SHA-256 matches a checksum the release publishes (an asset's `digest`, a `<asset>.sha256` file
//! or a `SHA256SUMS` file); without one the release is shown but never installed. The network goes through the system's `curl`.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

pub const REPO: &str = "NightPotato/Dirt-Town-Modding-Tools";
pub fn current() -> &'static str { env!("CARGO_PKG_VERSION") }
/// Where the latest release is asked for (DT_UPDATE_URL points it elsewhere, for tests).
pub fn api_url() -> String { std::env::var("DT_UPDATE_URL").unwrap_or_else(|_| format!("https://api.github.com/repos/{}/releases/latest", REPO)) }

#[derive(Clone, Default)]
pub struct Release { pub tag: String, pub version: String, pub notes: String, pub page: String, pub asset: String, pub url: String, pub size: u64, pub sha256: Option<String>, pub sums_url: Option<String> }
#[derive(Default)]
pub struct Info { pub checking: bool, pub checked: bool, pub release: Option<Release>, pub error: Option<String>, pub installed: Option<String> }
static INFO: Mutex<Option<Info>> = Mutex::new(None);
fn with<R>(f: impl FnOnce(&mut Info) -> R) -> R { let mut g = INFO.lock().unwrap(); f(g.get_or_insert_with(Info::default)) }

/// The release asset this build updates from: dt-studio[-cli]-<linux|windows>-x86_64[.exe]
pub fn want_asset() -> String {
    // run from an AppImage the program is that one file: it updates from the AppImage asset
    if !cfg!(windows) && std::env::var_os("APPIMAGE").is_some() { return "dt-studio-linux-x86_64.AppImage".into(); }
    let os = if cfg!(windows) { "windows" } else { "linux" };
    format!("dt-studio-{}{}-x86_64{}", if cfg!(feature = "native") { "" } else { "cli-" }, os, if cfg!(windows) { ".exe" } else { "" })
}
/// Is `a` a newer version than `b`? Dotted numbers, a leading v ignored; anything after a - (a pre-release) counts as older than the plain version.
pub fn newer(a: &str, b: &str) -> bool {
    let parse = |s: &str| { let s = s.trim().trim_start_matches(|c| c == 'v' || c == 'V'); let (core, pre) = s.split_once('-').map(|(c, p)| (c, true && !p.is_empty())).unwrap_or((s, false));
        (core.split('.').map(|x| x.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>(), pre) };
    let ((mut x, px), (mut y, py)) = (parse(a), parse(b));
    let n = x.len().max(y.len()); x.resize(n, 0); y.resize(n, 0);
    if x != y { return x > y; }
    !px && py
}
fn curl(url: &str) -> Result<Vec<u8>, String> {
    let mut c = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    c.args(["-fsSL", "--max-time", "600", "--connect-timeout", "10", "-H", "Accept: application/vnd.github+json", "-H", "User-Agent: dirt-town-mod-suite", url]);
    let o = c.output().map_err(|e| format!("could not run curl ({}): updates need it", e))?;
    if !o.status.success() { let e = format!("{} ({})", String::from_utf8_lossy(&o.stderr).trim().lines().last().unwrap_or("the request failed"), url); tracing::warn!(target: "update", "{}", e); return Err(e); }
    Ok(o.stdout)
}
/// Ask for the latest release: Ok(None) when this version is current.
pub fn fetch() -> Result<Option<Release>, String> {
    let v: Value = serde_json::from_slice(&curl(&api_url())?).map_err(|e| format!("the release answer was not JSON: {}", e))?;
    let tag = v["tag_name"].as_str().ok_or("the release has no tag")?.to_string();
    let version = tag.trim_start_matches(|c| c == 'v' || c == 'V').to_string();
    if !newer(&version, current()) { return Ok(None); }
    let want = want_asset();
    let assets = v["assets"].as_array().cloned().unwrap_or_default();
    let asset = assets.iter().find(|a| a["name"].as_str() == Some(want.as_str()));
    let sums = assets.iter().find(|a| a["name"].as_str().map(|n| n == format!("{}.sha256", want) || n.eq_ignore_ascii_case("SHA256SUMS") || n.eq_ignore_ascii_case("SHA256SUMS.txt")).unwrap_or(false));
    Ok(Some(Release { tag, version, notes: v["body"].as_str().unwrap_or("").to_string(), page: v["html_url"].as_str().unwrap_or("").to_string(),
        asset: want, url: asset.and_then(|a| a["browser_download_url"].as_str()).unwrap_or("").to_string(), size: asset.and_then(|a| a["size"].as_u64()).unwrap_or(0),
        sha256: asset.and_then(|a| a["digest"].as_str()).and_then(|d| d.strip_prefix("sha256:")).map(|s| s.to_lowercase()),
        sums_url: sums.and_then(|a| a["browser_download_url"].as_str()).map(String::from) }))
}
/// Start a check in the background (once at a time).
pub fn start_check() {
    if with(|i| { if i.checking { true } else { i.checking = true; i.error = None; false } }) { return; }
    std::thread::spawn(|| { let r = fetch(); with(|i| { i.checking = false; i.checked = true; match r { Ok(rel) => i.release = rel, Err(e) => i.error = Some(e) } }); });
}
pub fn info_json(skip: Option<&str>) -> Value {
    with(|i| json!({"current": current(), "checking": i.checking, "checked": i.checked, "error": i.error, "installed": i.installed, "asset": want_asset(), "repo": REPO,
        "release": i.release.as_ref().map(|r| json!({"version": r.version, "tag": r.tag, "notes": r.notes, "page": r.page, "asset": r.asset, "hasAsset": !r.url.is_empty(), "size": r.size,
            "checksum": r.sha256.is_some() || r.sums_url.is_some(), "skipped": skip == Some(r.version.as_str())}))}))
}

// ---- SHA-256
pub fn sha256(data: &[u8]) -> String {
    const K: [u32; 64] = [0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut m = data.to_vec(); let bits = (data.len() as u64) * 8;
    m.push(0x80); while m.len() % 64 != 56 { m.push(0); } m.extend(bits.to_be_bytes());
    for chunk in m.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 { w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]); }
        for i in 16..64 { let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3); let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10); w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1); }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25); let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22); let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]); let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for i in 0..8 { h[i] = h[i].wrapping_add(v[i]); }
    }
    h.iter().map(|x| format!("{:08x}", x)).collect()
}

/// The file an update replaces: the running program (DT_UPDATE_TARGET points it elsewhere, for tests).
pub fn target() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("DT_UPDATE_TARGET") { return Ok(p.into()); }
    // an AppImage is replaced as a whole (the running program is inside its read-only mount)
    if !cfg!(windows) { if let Some(p) = std::env::var_os("APPIMAGE").filter(|p| std::path::Path::new(p).is_file()) { return Ok(p.into()); } }
    std::env::current_exe().map_err(|e| e.to_string())
}
/// Download, verify against the published checksum, and put the new program where the old one is. The old one is kept beside it as `.old` on Windows.
pub fn install() -> Result<String, String> {
    let rel = with(|i| i.release.clone()).ok_or("no newer release is known")?;
    if rel.url.is_empty() { return Err(format!("release {} has no {} for this computer: download it from {}", rel.tag, rel.asset, rel.page)); }
    let expect = match (&rel.sha256, &rel.sums_url) {
        (Some(s), _) => s.clone(),
        (None, Some(u)) => { let t = String::from_utf8_lossy(&curl(u)?).to_string();
            t.lines().filter_map(|l| { let mut it = l.split_whitespace(); let (h, n) = (it.next()?, it.next().map(|n| n.trim_start_matches('*')));
                if n == Some(rel.asset.as_str()) || (n.is_none() && t.lines().count() == 1) { Some(h.to_lowercase()) } else { None } }).next().ok_or_else(|| format!("the checksum file does not list {}", rel.asset))? }
        _ => return Err(format!("release {} publishes no SHA-256 checksum for {}, so it will not be installed from here: download it yourself from {}", rel.tag, rel.asset, rel.page)),
    };
    tracing::info!(target: "update", "installing {} ({} bytes expected)", rel.tag, rel.size);
    let bytes = curl(&rel.url)?;
    if bytes.len() < 1024 { return Err("the download is too small to be a program".into()); }
    let got = sha256(&bytes);
    if got != expect { return Err(format!("the download's checksum does not match the release's (got {}…, expected {}…): nothing was installed", &got[..12], &expect[..12])); }
    let target = target()?;
    let new = target.with_file_name(format!("{}.new", target.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "dt-studio".into())));
    std::fs::write(&new, &bytes).map_err(|e| format!("{}: {}", new.display(), e))?;
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)); }
    if cfg!(windows) { // a running program cannot be overwritten but can be renamed
        let old = target.with_extension("exe.old"); let _ = std::fs::remove_file(&old);
        std::fs::rename(&target, &old).map_err(|e| format!("could not move the running program aside: {}", e))?;
        if let Err(e) = std::fs::rename(&new, &target) { let _ = std::fs::rename(&old, &target); return Err(format!("could not put the new program in place: {}", e)); }
    } else { std::fs::rename(&new, &target).map_err(|e| format!("could not replace {}: {}", target.display(), e))?; }
    tracing::info!(target: "update", "installed {} at {}", rel.version, target.display());
    with(|i| i.installed = Some(rel.version.clone()));
    Ok(rel.version)
}
/// Tidy up the program an earlier update moved aside.
pub fn cleanup() { if let Ok(t) = target() { let _ = std::fs::remove_file(t.with_extension("exe.old")); } }
/// Start the (new) program again with the same arguments and let this one go.
pub fn restart() -> Result<(), String> {
    let exe = target()?; let args: Vec<String> = std::env::args().skip(1).collect();
    Command::new(&exe).args(&args).spawn().map_err(|e| format!("could not start {}: {}", exe.display(), e))?;
    std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_millis(400)); std::process::exit(0); });
    Ok(())
}
#[allow(dead_code)]
fn _unused(_: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn versions_compare() {
        assert!(newer("0.2.0", "0.1.0")); assert!(newer("v1.0", "0.9.9")); assert!(newer("0.1.1", "0.1.0")); assert!(!newer("0.1.0", "0.1.0")); assert!(!newer("0.1.0", "0.2.0"));
        assert!(newer("0.2.0", "0.2.0-beta")); assert!(!newer("0.2.0-beta", "0.2.0")); assert!(newer("10.0.0", "9.0.0"));
    }
    #[test] fn sha256_matches_the_standard_vectors() {
        assert_eq!(sha256(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(sha256(&vec![b'a'; 1000]), "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3");
    }
}

/// The whole update flow against a stand-in for GitHub on a local port: a newer release with a good checksum installs; a wrong checksum, a release with no
/// checksum and one with no download for this computer are refused and leave the program as it was. (Replaces the old shell test; needs `curl`.)
#[cfg(test)]
mod flow_tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Mutex;

    static ENV: Mutex<()> = Mutex::new(());

    /// Serve `/latest` (a release answer) and `/dl/<asset>` (the bytes) until the process ends; returns the port.
    fn mock(tag: &str, mode: &'static str, bytes: Vec<u8>) -> u16 {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let (tag, asset) = (tag.to_string(), want_asset());
        let hex = sha256(&bytes);
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let (mut s, bytes, tag, asset, hex) = (s, bytes.clone(), tag.clone(), asset.clone(), hex.clone());
                std::thread::spawn(move || {
                    let mut buf = [0u8; 2048];
                    let n = s.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]).to_string();
                    let path = req.split_whitespace().nth(1).unwrap_or("").to_string();
                    let base = format!("http://127.0.0.1:{}", port);
                    let (code, ctype, body): (u16, &str, Vec<u8>) = if path == "/latest" {
                        let mut a = serde_json::json!({"name": asset, "browser_download_url": format!("{}/dl/{}", base, asset), "size": bytes.len()});
                        if mode == "digest" { a["digest"] = serde_json::json!(format!("sha256:{}", hex)); }
                        if mode == "baddigest" { a["digest"] = serde_json::json!(format!("sha256:{}", "0".repeat(64))); }
                        let assets = if mode == "noasset" { serde_json::json!([]) } else { serde_json::json!([a]) };
                        (200, "application/json", serde_json::to_vec(&serde_json::json!({"tag_name": tag, "body": "## What's new\n- test", "html_url": format!("{}/release", base), "assets": assets})).unwrap())
                    } else if path == format!("/dl/{}", asset) { (200, "application/octet-stream", bytes) } else { (404, "text/plain", b"no".to_vec()) };
                    let _ = write!(s, "HTTP/1.1 {} X\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", code, ctype, body.len());
                    let _ = s.write_all(&body);
                });
            }
        });
        port
    }

    /// Run the flow: (what a check saw, the install's answer, the target file's content afterwards).
    fn run(mode: &'static str, tag: &str) -> (Option<Release>, Result<String, String>, Vec<u8>) {
        let dir = std::env::temp_dir().join(format!("dt-update-test-{}-{}", std::process::id(), mode));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("program");
        std::fs::write(&target, b"the old program").unwrap();
        let mut new = b"#!/bin/sh\necho updated\n".to_vec(); new.extend((0..4096u32).map(|i| (i % 251) as u8));
        let port = mock(tag, mode, new);
        std::env::set_var("DT_UPDATE_URL", format!("http://127.0.0.1:{}/latest", port));
        std::env::set_var("DT_UPDATE_TARGET", &target);
        let rel = fetch().unwrap();
        with(|i| i.release = rel.clone());
        let r = install();
        (rel, r, std::fs::read(&target).unwrap())
    }

    #[test]
    fn a_newer_release_installs_only_with_a_matching_checksum() {
        if Command::new("curl").arg("--version").output().is_err() { eprintln!("no curl: skipped"); return; }
        let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
        let (rel, r, after) = run("digest", "v99.0.0");
        assert_eq!(rel.as_ref().map(|r| r.version.as_str()), Some("99.0.0"));
        assert_eq!(rel.unwrap().notes.lines().next(), Some("## What's new"));
        assert_eq!(r.as_deref(), Ok("99.0.0"));
        assert!(after.starts_with(b"#!/bin/sh"), "the program was replaced");
        let (_, r, after) = run("baddigest", "v99.0.0");
        assert!(r.unwrap_err().contains("checksum does not match"), "a wrong checksum is refused");
        assert_eq!(after, b"the old program", "and nothing was installed");
        let (_, r, after) = run("nochecksum", "v99.0.0");
        assert!(r.unwrap_err().contains("no SHA-256 checksum"), "no published checksum, no install");
        assert_eq!(after, b"the old program");
        let (rel, r, _) = run("noasset", "v99.0.0");
        assert!(rel.is_some());
        assert!(r.unwrap_err().contains("has no"), "a release without this computer's download is only announced");
        let (rel, _, _) = run("digest", "v0.0.1");
        assert!(rel.is_none(), "a release that is not newer is not offered");
    }
}
