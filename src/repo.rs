//! The template repository: a small HTTP server that keeps script templates (the format in `snippets.rs`) and hands them out, and the client the editor uses
//! to list, download and share them. Run it with `dt-studio repo` (default 127.0.0.1:8787, templates in `./repo-data`); the editor's repository address
//! is in Settings. The client goes through the system's `curl`, as the updater does.
//!
//! API (JSON unless said):
//!   GET    /api/v1/health               {"ok": true, "name": ..., "version": 1}
//!   GET    /api/v1/templates            [{id, name, slot, describe, author, params, tune, bytes}]
//!   GET    /api/v1/templates/{id}       the template's text (text/plain)
//!   POST   /api/v1/templates            body: a template's text; stored under the id its name gives. 201 {"id": ...}
//!   DELETE /api/v1/templates/{id}
//! When the server has a token, POST and DELETE need it in the `X-Token` header; reading is always open.
use crate::snippets;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const MAX_BYTES: usize = 64 * 1024;

#[derive(Clone)]
pub struct Config { pub dir: PathBuf, pub token: Option<String> }

fn tdir(c: &Config) -> PathBuf { c.dir.join("templates") }

fn reply(code: u16, v: Value) -> (u16, &'static str, Vec<u8>) { (code, "application/json", serde_json::to_vec(&v).unwrap_or_default()) }
fn err(code: u16, msg: &str) -> (u16, &'static str, Vec<u8>) { reply(code, json!({"error": msg})) }

fn id_ok(id: &str) -> bool { !id.is_empty() && id.len() <= 48 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') }

fn entry(id: &str, text: &str) -> Option<Value> {
    let t = snippets::parse(text, false)?;
    Some(json!({"id": id, "name": t.name, "slot": t.slot, "describe": t.describe, "author": t.author, "params": t.params.len(), "tune": t.tune.len(), "bytes": text.len()}))
}

/// One request: method, path (no query), the `X-Token` header and the body. The server loop calls this; tests call it directly.
pub fn handle(c: &Config, method: &str, path: &str, token: Option<&str>, body: &[u8]) -> (u16, &'static str, Vec<u8>) {
    let path = path.trim_end_matches('/');
    let writes = matches!(method, "POST" | "DELETE");
    if writes && c.token.is_some() && c.token.as_deref() != token { return err(401, "uploading and deleting need this server's token"); }
    match (method, path) {
        ("GET", "/api/v1/health") => reply(200, json!({"ok": true, "name": "Dirt Town template repository", "version": 1})),
        ("GET", "/api/v1/templates") => {
            let mut out: Vec<Value> = vec![];
            if let Ok(rd) = std::fs::read_dir(tdir(c)) {
                let mut files: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().map_or(false, |x| x == "luau")).collect();
                files.sort();
                for f in files {
                    let id = f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    if let Some(e) = std::fs::read_to_string(&f).ok().and_then(|t| entry(&id, &t)) { out.push(e); }
                }
            }
            reply(200, json!(out))
        }
        ("POST", "/api/v1/templates") => {
            if body.len() > MAX_BYTES { return err(413, "a template is at most 64 KB"); }
            let Ok(text) = std::str::from_utf8(body) else { return err(400, "a template is UTF-8 text") };
            if text.contains('\0') { return err(400, "a template is text"); }
            let Some(t) = snippets::parse(text, false) else { return err(400, "that is not a template: it starts with `-- template: name` and `-- slot: step|render|cab`") };
            let id = snippets::id_of(&t.name);
            if !id_ok(&id) { return err(400, "the template's name has no letters or digits to make an id from"); }
            if let Err(e) = std::fs::create_dir_all(tdir(c)).and_then(|_| std::fs::write(tdir(c).join(format!("{}.luau", id)), text)) { return err(500, &format!("could not store it: {}", e)); }
            reply(201, json!({"id": id}))
        }
        (m, p) if p.starts_with("/api/v1/templates/") => {
            let id = &p["/api/v1/templates/".len()..];
            if !id_ok(id) { return err(400, "an id is lower-case letters, digits and _"); }
            let file = tdir(c).join(format!("{}.luau", id));
            match m {
                "GET" => match std::fs::read(&file) { Ok(b) => (200, "text/plain; charset=utf-8", b), Err(_) => err(404, "no such template") },
                "DELETE" => match std::fs::remove_file(&file) { Ok(_) => reply(200, json!({"id": id})), Err(_) => err(404, "no such template") },
                _ => err(405, "GET or DELETE"),
            }
        }
        _ => err(404, "no such route"),
    }
}

/// Put every `.luau` template in `from` into the repository (its id from the name), leaving any the repository already has. Returns how many were added,
/// how many were already there, and a line for each file that is no template or too big (nothing is stored for those).
pub fn seed(c: &Config, from: &Path) -> Result<(usize, usize, Vec<String>), String> {
    let rd = std::fs::read_dir(from).map_err(|e| format!("cannot read {}: {}", from.display(), e))?;
    let mut files: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().map_or(false, |x| x == "luau")).collect();
    files.sort();
    let (mut added, mut kept, mut refused) = (0, 0, vec![]);
    for f in files {
        let name = f.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let Ok(text) = std::fs::read_to_string(&f) else { refused.push(format!("{}: not UTF-8 text", name)); continue };
        let Some(t) = snippets::parse(&text, false) else { refused.push(format!("{}: not a template (it starts with `-- template: name` and `-- slot: step|render|cab`)", name)); continue };
        let id = snippets::id_of(&t.name);
        if !id_ok(&id) { refused.push(format!("{}: the name gives no id", name)); continue; }
        if text.len() > MAX_BYTES { refused.push(format!("{}: over 64 KB", name)); continue; }
        let dest = tdir(c).join(format!("{}.luau", id));
        if dest.exists() { kept += 1; continue; }
        std::fs::create_dir_all(tdir(c)).and_then(|_| std::fs::write(&dest, &text)).map_err(|e| format!("could not store {}: {}", id, e))?;
        added += 1;
    }
    Ok((added, kept, refused))
}

/// Serve until the process ends.
pub fn serve(listen: &str, c: Config) -> Result<(), String> {
    let server = tiny_http::Server::http(listen).map_err(|e| format!("cannot listen on {}: {}", listen, e))?;
    println!("template repository on http://{} (templates in {}){}", listen, tdir(&c).display(), if c.token.is_some() { ", uploads need the token" } else { ", uploads are open" });
    for mut req in server.incoming_requests() {
        let method = req.method().as_str().to_string();
        let path = req.url().split('?').next().unwrap_or("").to_string();
        let token = req.headers().iter().find(|h| h.field.equiv("X-Token")).map(|h| h.value.as_str().to_string());
        let mut body = Vec::new();
        {
            use std::io::Read;
            let _ = req.as_reader().take(MAX_BYTES as u64 + 1).read_to_end(&mut body);
        }
        let (code, ctype, out) = handle(&c, &method, &path, token.as_deref(), &body);
        let resp = tiny_http::Response::from_data(out).with_status_code(code).with_header(tiny_http::Header::from_bytes(&b"Content-Type"[..], ctype.as_bytes()).unwrap());
        let _ = req.respond(resp);
    }
    Ok(())
}

// ------------------------------------------------------------------------------------------------------------------------------ the client

fn base_ok(base: &str) -> Result<String, String> {
    let b = base.trim().trim_end_matches('/');
    if b.starts_with("http://") || b.starts_with("https://") { Ok(b.to_string()) } else { Err("the repository address starts with http:// or https://".into()) }
}

fn curl(args: &[&str], stdin: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let mut c = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    c.args(["-sS", "--max-time", "20", "--max-filesize", "1048576"]).args(args);
    if stdin.is_some() { c.stdin(Stdio::piped()); }
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| format!("could not run curl ({}): the repository needs it", e))?;
    if let (Some(data), Some(mut si)) = (stdin, child.stdin.take()) { use std::io::Write; let _ = si.write_all(data); }
    let o = child.wait_with_output().map_err(|e| e.to_string())?;
    if !o.status.success() { let e = format!("the repository did not answer: {}", String::from_utf8_lossy(&o.stderr).trim()); tracing::warn!(target: "repo", "{}", e); return Err(e); }
    Ok(o.stdout)
}

/// What the server answers for an error: its message, else the status.
fn server_error(body: &[u8]) -> String { serde_json::from_slice::<Value>(body).ok().and_then(|v| v["error"].as_str().map(String::from)).unwrap_or_else(|| "the repository refused it".into()) }

#[derive(Clone, Debug, PartialEq)]
pub struct Entry { pub id: String, pub name: String, pub slot: String, pub describe: String, pub author: String }

pub fn list(base: &str) -> Result<Vec<Entry>, String> {
    let b = base_ok(base)?;
    let out = curl(&[&format!("{}/api/v1/templates", b)], None)?;
    let v: Value = serde_json::from_slice(&out).map_err(|_| "that address is not a template repository".to_string())?;
    let a = v.as_array().ok_or_else(|| server_error(&out))?;
    let s = |x: &Value, k: &str| x[k].as_str().unwrap_or("").to_string();
    Ok(a.iter().map(|x| Entry { id: s(x, "id"), name: s(x, "name"), slot: s(x, "slot"), describe: s(x, "describe"), author: s(x, "author") }).collect())
}

pub fn fetch(base: &str, id: &str) -> Result<String, String> {
    let b = base_ok(base)?;
    if !id_ok(id) { return Err("that is not a template id".into()); }
    let out = curl(&[&format!("{}/api/v1/templates/{}", b, id)], None)?;
    let text = String::from_utf8(out).map_err(|_| "the repository sent something that is not text".to_string())?;
    if snippets::parse(&text, false).is_none() { return Err(server_error(text.as_bytes())); }
    Ok(text)
}

pub fn upload(base: &str, token: Option<&str>, text: &str) -> Result<String, String> {
    let b = base_ok(base)?;
    if snippets::parse(text, false).is_none() { return Err("that is not a template".into()); }
    let url = format!("{}/api/v1/templates", b);
    let mut args: Vec<String> = vec!["-X".into(), "POST".into(), "--data-binary".into(), "@-".into()];
    if let Some(t) = token.filter(|t| !t.is_empty()) { args.push("-H".into()); args.push(format!("X-Token: {}", t)); }
    args.push(url);
    let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let out = curl(&a, Some(text.as_bytes()))?;
    let v: Value = serde_json::from_slice(&out).map_err(|_| "that address is not a template repository".to_string())?;
    v["id"].as_str().map(String::from).ok_or_else(|| server_error(&out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(name: &str, token: Option<&str>) -> Config {
        let d = std::env::temp_dir().join(format!("dt_repo_{}_{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        Config { dir: d, token: token.map(String::from) }
    }
    const T: &str = "-- template: Wheel spin\n-- slot: render\n-- describe: spins wheels\n-- param: a = x | the a\nlocal a = \"{{a}}\"\n";
    fn json_of(r: &(u16, &'static str, Vec<u8>)) -> Value { serde_json::from_slice(&r.2).unwrap() }

    #[test]
    fn a_template_goes_up_is_listed_and_comes_back_down() {
        let c = cfg("flow", None);
        assert_eq!(json_of(&handle(&c, "GET", "/api/v1/templates", None, b"")), json!([]));
        let up = handle(&c, "POST", "/api/v1/templates", None, T.as_bytes());
        assert_eq!((up.0, json_of(&up)["id"].clone()), (201, json!("wheel_spin")));
        let list = json_of(&handle(&c, "GET", "/api/v1/templates", None, b""));
        assert_eq!(list[0]["name"], "Wheel spin");
        assert_eq!((list[0]["slot"].clone(), list[0]["params"].clone()), (json!("render"), json!(1)));
        let down = handle(&c, "GET", "/api/v1/templates/wheel_spin", None, b"");
        assert_eq!((down.0, down.2.as_slice()), (200, T.as_bytes()));
        assert_eq!(handle(&c, "DELETE", "/api/v1/templates/wheel_spin", None, b"").0, 200);
        assert_eq!(handle(&c, "GET", "/api/v1/templates/wheel_spin", None, b"").0, 404);
        let _ = std::fs::remove_dir_all(&c.dir);
    }

    #[test]
    fn what_is_not_a_template_or_is_too_big_or_has_a_bad_id_is_refused() {
        let c = cfg("refuse", None);
        assert_eq!(handle(&c, "POST", "/api/v1/templates", None, b"local x = 1\n").0, 400);
        assert_eq!(handle(&c, "POST", "/api/v1/templates", None, &vec![b'a'; MAX_BYTES + 1]).0, 413);
        assert_eq!(handle(&c, "POST", "/api/v1/templates", None, b"-- template: !!!\n-- slot: step\n").0, 400, "no id can be made from a name with no letters");
        assert_eq!(handle(&c, "GET", "/api/v1/templates/..%2Fetc", None, b"").0, 400);
        assert_eq!(handle(&c, "GET", "/api/v1/templates/Bad", None, b"").0, 400);
        assert_eq!(handle(&c, "GET", "/api/v1/nothing", None, b"").0, 404);
        let _ = std::fs::remove_dir_all(&c.dir);
    }

    #[test]
    fn seeding_adds_new_templates_keeps_existing_ones_and_reports_what_is_no_template() {
        let c = cfg("seed", None);
        let from = c.dir.join("from");
        std::fs::create_dir_all(&from).unwrap();
        std::fs::write(from.join("a.luau"), T).unwrap();
        std::fs::write(from.join("junk.luau"), "local x = 1\n").unwrap();
        std::fs::write(from.join("readme.txt"), "ignored").unwrap();
        let (added, kept, refused) = seed(&c, &from).unwrap();
        assert_eq!((added, kept, refused.len()), (1, 0, 1));
        assert!(refused[0].starts_with("junk.luau"));
        // a second run changes nothing, and a template edited on the server is not overwritten
        std::fs::write(tdir(&c).join("wheel_spin.luau"), format!("{}-- edited\n", T)).unwrap();
        assert_eq!(seed(&c, &from).unwrap().0, 0);
        assert!(std::fs::read_to_string(tdir(&c).join("wheel_spin.luau")).unwrap().ends_with("-- edited\n"));
        assert!(seed(&c, &c.dir.join("missing")).is_err());
        let _ = std::fs::remove_dir_all(&c.dir);
    }

    /// The curated set in tools/script-repo/templates must be what the server would accept and index, each with its parameters declared.
    #[test]
    fn the_curated_templates_in_script_repo_are_valid() {
        let dir = Path::new("../script-repo/templates");
        if !dir.is_dir() { eprintln!("script-repo not found, skipped"); return; }
        let c = cfg("curated", None);
        let (added, _, refused) = seed(&c, dir).unwrap();
        assert!(refused.is_empty(), "{:?}", refused);
        assert!(added >= 6, "{} templates", added);
        let list = json_of(&handle(&c, "GET", "/api/v1/templates", None, b""));
        for t in list.as_array().unwrap() {
            let text = String::from_utf8(handle(&c, "GET", &format!("/api/v1/templates/{}", t["id"].as_str().unwrap()), None, b"").2).unwrap();
            let tpl = snippets::parse(&text, false).unwrap();
            assert!(!tpl.describe.is_empty() && !tpl.author.is_empty(), "{} needs a describe and an author", tpl.name);
            let filled = snippets::fill(&tpl, &[]);
            assert!(!filled.contains("{{"), "{} uses a parameter it does not declare", tpl.name);
            for (n, _, _) in &tpl.tune { assert!(filled.contains(&format!("tune.{}", n)), "{} declares tune {} and never reads it", tpl.name, n); }
        }
        let _ = std::fs::remove_dir_all(&c.dir);
    }

    #[test]
    fn with_a_token_only_the_holder_writes_and_anyone_reads() {
        let c = cfg("token", Some("s3cret"));
        assert_eq!(handle(&c, "POST", "/api/v1/templates", None, T.as_bytes()).0, 401);
        assert_eq!(handle(&c, "POST", "/api/v1/templates", Some("wrong"), T.as_bytes()).0, 401);
        assert_eq!(handle(&c, "POST", "/api/v1/templates", Some("s3cret"), T.as_bytes()).0, 201);
        assert_eq!(handle(&c, "GET", "/api/v1/templates", None, b"").0, 200);
        assert_eq!(handle(&c, "DELETE", "/api/v1/templates/wheel_spin", None, b"").0, 401);
        assert_eq!(handle(&c, "DELETE", "/api/v1/templates/wheel_spin", Some("s3cret"), b"").0, 200);
        let _ = std::fs::remove_dir_all(&c.dir);
    }
}
