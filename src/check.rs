//! Offline checker for a format-2 item, written from the developers' mod README for format 2 (the source of truth): key names and
//! ranges from the schema, signals between unit rows, "what the rows need of each other", bodies, joints and gimbals, the model's
//! binding rules, and the voices' WAV files. A pass is no guarantee: the game has rules this does not know and reports one problem a launch.
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct PartInfo { pub name: String, pub parent: Option<String> }

pub struct Ctx<'a> {
    pub schema: &'a Value,
    /// The project's own rig file (`rigFile`), when it has one: read before the mod's file on disk (a loop made in the Rig panel is there, not on disk yet).
    pub rig: Option<&'a Value>,
    pub parts: Vec<PartInfo>,
    /// paint area names the model has, when known
    pub areas: Option<Vec<String>>,
    pub mod_dir: Option<&'a Path>,
    /// extra files by plain name (sounds, scripts) -> source path, for projects not yet exported
    pub files: &'a HashMap<String, PathBuf>,
    /// which game build the vehicle is for: "staging" (the newest, everything) or "stable" (without what the newer README added)
    pub branch: &'a str,
}

/// What a game build lacks, from the schema's "branches" block (made by scripts/branch_profile.js).
pub struct Gate<'a> { schema: &'a Value, pub branch: &'a str }
impl<'a> Gate<'a> {
    fn prof(&self) -> &Value { &self.schema["branches"][self.branch] }
    pub fn lacks_table(&self, t: &str) -> bool { self.prof()["missingTables"].as_array().map(|a| a.iter().any(|x| x == t)).unwrap_or(false) }
    pub fn lacks_key(&self, path: &str, key: &str) -> bool { self.prof()["missingKeys"][path].as_array().map(|a| a.iter().any(|x| x == key || x == "*")).unwrap_or(false) }
    pub fn max_rows(&self, t: &str) -> Option<u64> { self.prof()["maxRows"][t].as_u64() }
    fn why(&self, what: &str) -> String { format!("{} is not in the {} build, only in newer ones: take it out, or set this vehicle's game build to staging (Mod Info)", what, self.branch) }
}

struct Out(Vec<Value>);
impl Out {
    fn err(&mut self, w: &str, m: String) { self.0.push(json!({"level": "error", "where": w, "msg": m})); }
    fn warn(&mut self, w: &str, m: String) { self.0.push(json!({"level": "warn", "where": w, "msg": m})); }
}

fn nums(v: &Value) -> Vec<f64> { match v { Value::Array(a) => a.iter().filter_map(|x| x.as_f64()).collect(), Value::Number(n) => vec![n.as_f64().unwrap()], _ => vec![] } }
fn len3(v: &Value) -> f64 { nums(v).iter().map(|x| x * x).sum::<f64>().sqrt() }
fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] { v[k].as_array().map(|a| a.as_slice()).unwrap_or(&[]) }

/// A tuning figure's name: 1 to 64 of A-Z a-z 0-9 _, not starting with a digit.
pub fn tune_name_ok(n: &str) -> bool { !n.is_empty() && n.len() <= 64 && !n.as_bytes()[0].is_ascii_digit() && n.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') }

/// The names a script reads as `tune.<name>` (comments left out).
pub fn tune_reads(src: &str) -> Vec<String> {
    let mut out = vec![];
    for line in src.lines() {
        let b = line.as_bytes();
        let (mut i, mut q) = (0usize, 0u8);
        while i < b.len() {
            let ch = b[i];
            if q != 0 { if ch == b'\\' { i += 2; continue; } if ch == q { q = 0; } i += 1; continue; }
            if ch == b'"' || ch == b'\'' { q = ch; i += 1; continue; }
            if ch == b'-' && b.get(i + 1) == Some(&b'-') { break; }
            if line[i..].starts_with("tune.") && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_' || b[i - 1] == b'.' || b[i - 1] == b':')) {
                let rest = &line[i + 5..]; let n: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
                if !n.is_empty() && !n.as_bytes()[0].is_ascii_digit() { out.push(n.clone()); }
                i += 5 + n.len(); continue;
            }
            i += 1;
        }
    }
    out
}

/// An id: 1 to 32 of a-z 0-9 _, starting with a letter, not ending in _ followed by digits (_2).
pub fn id_ok(id: &str) -> bool {
    let b = id.as_bytes();
    if b.is_empty() || b.len() > 32 || !b[0].is_ascii_lowercase() || !b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_') { return false; }
    !id.rsplit_once('_').map(|(_, t)| !t.is_empty() && t.bytes().all(|c| c.is_ascii_digit())).unwrap_or(false)
}
const RESERVED_ITEM_IDS: [&str; 6] = ["dozer", "bucket", "none", "planing", "rock", "excavator"];

fn check_table(o: &mut Out, gate: &Gate, spec: &Value, d: &Value, path: &str, tname: &str) {
    let Some(m) = d.as_object() else { o.err(path, format!("[{}] must be a table", tname)); return };
    if spec["free"] == true { return; }
    let fields = spec["fields"].as_array().cloned().unwrap_or_default();
    let kids = spec["children"].as_object().cloned().unwrap_or_default();
    let open = spec["open"] == true;
    for (k, v) in m {
        if v.is_null() { continue; } // not a value TOML can hold: a leftover, read as absent
        if let Some(c) = kids.get(k) {
            if gate.lacks_key(&format!("{}.{}", tname, k), "*") { o.err(path, gate.why(&format!("[{}.{}]", tname, k))); continue; }
            if c["array"] == true {
                let items = v.as_array().cloned().unwrap_or_default();
                let (mn, mx) = (c["min"].as_u64().unwrap_or(0), c["max"].as_u64().unwrap_or(1000));
                if !v.is_array() || (items.len() as u64) < mn || items.len() as u64 > mx { o.err(path, format!("{} {}: {} to {} of them", items.len(), k, mn, mx)); }
                for (i, e) in items.iter().enumerate() { check_table(o, gate, c, e, &format!("{}.{}[{}]", path, k, i + 1), &format!("{}.{}", tname, k)); }
            } else { check_table(o, gate, c, v, &format!("{}.{}", path, k), &format!("{}.{}", tname, k)); }
            continue;
        }
        if gate.lacks_key(tname, k) { o.err(path, gate.why(&format!("{} in [{}]", k, tname))); continue; }
        let Some(f) = fields.iter().find(|f| f["key"] == *k) else {
            if !open { o.err(path, format!("unknown key '{}' in {}", k, tname)); }
            continue;
        };
        let ty = s(f, "type");
        let (lo, hi) = (f["min"].as_f64(), f["max"].as_f64());
        match ty {
            "num" | "int" | "vec3" => {
                let vals = nums(v);
                let ok_shape = if ty == "vec3" { v.as_array().map(|a| a.len() == 3).unwrap_or(false) && vals.len() == 3 } else { v.is_number() };
                if !ok_shape { o.err(path, format!("{} must be {}", k, if ty == "vec3" { "an array of 3 numbers" } else { "a number" })); continue; }
                if ty == "int" && vals[0].fract() != 0.0 { o.err(path, format!("{} must be a whole number", k)); }
                for x in vals {
                    if let (Some(l), Some(h)) = (lo, hi) { if x < l || x > h { o.err(path, format!("{} {} = {} is outside {}..{}", tname, k, x, l, h)); break; } }
                }
            }
            "signal" => if !v.is_string() && !v.is_number() { o.err(path, format!("{} must be a signal \"unit.output\" or a number", k)); },
            "id" => match v.as_str() {
                None => o.err(path, format!("{} must be a string", k)),
                Some(t) => if !id_ok(t) { o.err(path, format!("{} '{}' is not an id: use 1 to 32 characters (a-z, 0-9, _), begin with a letter, and do not finish with _ plus digits such as _2", k, t)); },
            },
            "str" | "ref" => match v.as_str() {
                None => o.err(path, format!("{} must be a string", k)),
                Some(t) => {
                    let mx = f["max"].as_u64().unwrap_or(64);
                    if t.is_empty() || t.len() as u64 > mx { o.err(path, format!("{} must be 1 to {} bytes", k, mx)); }
                }
            },
            "bool" => if !v.is_boolean() { o.err(path, format!("{} must be true or false", k)); },
            "enum" => if !f["enum"].as_array().map(|e| e.iter().any(|x| x == v)).unwrap_or(true) { o.err(path, format!("{} = {} is none of {}", k, v, f["enum"])); },
            "strs2" => if !v.as_array().map(|a| a.len() == 2 && a.iter().all(|x| x.as_str().map(|t| !t.is_empty() && t.len() <= 64).unwrap_or(false))).unwrap_or(false) { o.err(path, format!("{} must be two texts of 1 to 64 bytes", k)); },
            _ => {}
        }
    }
    for f in &fields {
        if f["req"] == true && !m.contains_key(s(f, "key")) { o.err(path, format!("{} {} is missing", tname, s(f, "key"))); }
    }
}

/// The drum roller drop (build d92831bb5c11): a seat's `pedals`, a control's `shows`, a loop voice's `start`. (Drums and exciters are the running gear's,
/// in `running_gear::problems`; a driver hand's `press` is with the driver's rules.)
fn roller_rules(item: &Value, o: &mut Out) {
    let controls = arr(item, "control");
    let ctl = |n: &str| controls.iter().find(|c| s(c, "name") == n);
    let on_panel = |n: &str| arr(item, "panel").iter().any(|p| p["controls"].as_array().map_or(false, |a| a.iter().any(|x| x == n)));
    for (i, st) in arr(item, "seat").iter().enumerate() {
        let Some(pd) = st.get("pedals").filter(|v| !v.is_null()) else { continue };
        let w = format!("seat[{}]", i + 1);
        let sn = s(st, "name");
        if !pd.is_object() { o.err(&w, format!("[[seat]] '{}' pedals is {{ throttle, brake, shuttle_brake }}", sn)); continue; }
        let motor_only = !arr(item, "motor").is_empty() && ["wheel_drive", "road_drive", "hydrostatic_drive"].iter().all(|t| arr(item, t).is_empty());
        if !motor_only { o.err(&w, format!("[[seat]] '{}' pedals on a machine whose drive is not its [[motor]] rows alone: a wheel or road drive's throttle and brake are its pedals, and tracks have none; drop the key", sn)); }
        for (k, kind) in [("throttle", "axis"), ("brake", "hold")] {
            match pd[k].as_str() {
                None => o.err(&w, format!("[[seat]] '{}' pedals needs {}: the name of a{} {} control", sn, k, if kind == "axis" { "n" } else { "" }, kind)),
                Some(n) => match ctl(n) {
                    None => o.err(&w, format!("[[seat]] '{}' pedals {} = '{}' names no [[control]]: name the control the driver works, not a value made of it", sn, k, n)),
                    Some(c) => {
                        if s(c, "kind") != kind && !(kind == "axis" && c["kind"].is_null()) { o.err(&w, format!("[[seat]] '{}' pedals {} = '{}' is a {} control: it must be a{} {}", sn, k, n, s(c, "kind"), if kind == "axis" { "n" } else { "" }, kind)); }
                        if on_panel(n) { o.err(&w, format!("[[seat]] '{}' pedals {} = '{}' is on a [[panel]]: a pedal is the seat's", sn, k, n)); }
                    }
                },
            }
        }
        if let Some(v) = pd.get("shuttle_brake") { if !v.as_f64().map_or(false, |x| (0.0..=1.0).contains(&x)) { o.err(&w, format!("[[seat]] '{}' pedals shuttle_brake is 0 to 1", sn)); } }
        for k in pd.as_object().unwrap().keys() { if !["throttle", "brake", "shuttle_brake"].contains(&k.as_str()) { o.err(&w, format!("[[seat]] '{}' pedals has throttle, brake and shuttle_brake, not {}", sn, k)); } }
    }
    let seated = !arr(item, "seat").is_empty();
    for (i, c) in controls.iter().enumerate() {
        if c.get("shows").map_or(true, |v| v.is_null()) { continue; }
        let w = format!("control[{}]", i + 1);
        let cn = s(c, "name");
        let kind = c["kind"].as_str().unwrap_or("axis");
        if kind != "press" && kind != "toggle" { o.err(&w, format!("[[control]] '{}' shows on {} {}: only a press or a toggle has a line on the seat card", cn, if kind == "axis" { "an" } else { "a" }, kind)); }
        if !seated && on_panel(cn) { o.err(&w, format!("[[control]] '{}' shows on a [[panel]]'s control of an item with no [[seat]]: the line is on a seat card", cn)); }
    }
    for (i, v) in arr(item, "loop_voice").iter().enumerate() {
        let Some(st) = v.get("start").filter(|x| !x.is_null()) else { continue };
        let w = format!("loop_voice[{}]", i + 1);
        if !st.is_object() || !st["file"].as_str().map_or(false, |f| f.to_lowercase().ends_with(".wav")) { o.err(&w, "start is { file, gain, fade_s }: file, a WAV, is required".into()); continue; }
        if let Some(g) = st.get("gain") { if !g.as_f64().map_or(false, |x| (0.0..=20.0).contains(&x)) { o.err(&w, "start gain is 0 to 20".into()); } }
        if let Some(f) = st.get("fade_s") { if !f.as_f64().map_or(false, |x| (0.0..=10.0).contains(&x)) { o.err(&w, "start fade_s is 0 to 10 s".into()); } }
        for k in st.as_object().unwrap().keys() { if !["file", "gain", "fade_s"].contains(&k.as_str()) { o.err(&w, format!("start has file, gain and fade_s, not {}", k)); } }
    }
}

/// A rig file (the project's own copy, `rigFile`) against the rig tables of `rig_schema.json`: unknown tables, row counts, and every key's type, range and
/// presence as `check_table` checks an item's. What a row names (parts, frames, hubs) is checked by `crate::rigrams::references`.
pub fn check_rig(rig_schema: &Value, schema: &Value, doc: &Value) -> Vec<Value> {
    let mut o = Out(vec![]);
    let gate = Gate { schema, branch: "staging" };
    let Some(m) = doc.as_object() else { return vec![json!({"level": "error", "where": "rig", "msg": "the rig file must be a table"})] };
    // belt loops (`[loop.<name>]` with `[[<name>_segment]]`, `_support`, `_pulley`) are the belt's, checked by `beltloop` as the [[belt]] row is
    let loops: Vec<String> = m.get("loop").and_then(|l| l.as_object()).map(|l| l.keys().cloned().collect()).unwrap_or_default();
    if crate::beltloop::too_many_loops(doc) { o.err("rig.loop", format!("the rig file has more than {} loops", crate::beltloop::MAX_LOOPS)); }
    for l in &loops { for p in crate::beltloop::problems(doc, l, &|_| true) { o.err(&format!("rig.loop.{}", l), p); } }
    for (t, v) in m {
        if t == "loop" || loops.iter().any(|l| [format!("{}_segment", l), format!("{}_support", l), format!("{}_pulley", l)].contains(t)) { continue; }
        let w = format!("rig.{}", t);
        let Some(spec) = rig_schema["tables"].get(t) else { o.err(&w, format!("[{}] is not a rig file table", t)); continue };
        if spec["array"] == true {
            let rows = v.as_array().cloned().unwrap_or_default();
            if !v.is_array() { o.err(&w, format!("[[{}]] must be a list of rows", t)); continue; }
            let mx = spec["max"].as_u64().unwrap_or(64);
            if rows.len() as u64 > mx { o.err(&w, format!("{} [[{}]] rows: at most {}", rows.len(), t, mx)); }
            for (i, r) in rows.iter().enumerate() { check_table(&mut o, &gate, spec, r, &format!("rig.{}[{}]", t, i), t); }
        } else { check_table(&mut o, &gate, spec, v, &w, t); }
    }
    o.0
}

/// (rate Hz, channels, bits, seconds, bytes)
fn wav_info(p: &Path) -> Result<(u32, u16, u16, f64, u64), String> {
    let d = std::fs::read(p).map_err(|e| e.to_string())?;
    if d.len() < 44 || &d[..4] != b"RIFF" || &d[8..12] != b"WAVE" { return Err("not a RIFF/WAVE file".into()); }
    let (mut o, mut fmt, mut data) = (12, None, None);
    while o + 8 <= d.len() {
        let id = &d[o..o + 4];
        let n = u32::from_le_bytes(d[o + 4..o + 8].try_into().unwrap()) as usize;
        if id == b"fmt " && o + 24 <= d.len() {
            let r = |k: usize| u16::from_le_bytes(d[o + 8 + k..o + 10 + k].try_into().unwrap());
            fmt = Some((r(0), r(2), u32::from_le_bytes(d[o + 12..o + 16].try_into().unwrap()), r(14)));
        } else if id == b"data" { data = Some(n.min(d.len() - o - 8)); }
        o += 8 + n + (n & 1);
    }
    let (tag, ch, rate, bits) = fmt.ok_or("no fmt chunk")?;
    if tag != 1 { return Err("not uncompressed PCM".into()); }
    let n = data.ok_or("no data chunk")?;
    let secs = n as f64 / (ch.max(1) as f64 * (bits as f64 / 8.0).max(1.0)) / rate.max(1) as f64;
    Ok((rate, ch, bits, secs, d.len() as u64))
}

/// A baseline JPEG's size, or why it is not shown.
pub fn jpeg_problem(p: &Path) -> Option<String> {
    let d = std::fs::read(p).ok()?;
    if d.len() as u64 > 2 * 1024 * 1024 { return Some("is over 2 MB".into()); }
    if d.len() < 4 || d[0] != 0xFF || d[1] != 0xD8 { return Some("is not a JPEG".into()); }
    let mut i = 2;
    while i + 9 < d.len() {
        if d[i] != 0xFF { i += 1; continue; }
        let m = d[i + 1];
        if m == 0xFF { i += 1; continue; }
        let len = u16::from_be_bytes([d[i + 2], d[i + 3]]) as usize;
        if (0xC0..=0xCF).contains(&m) && m != 0xC4 && m != 0xC8 && m != 0xCC {
            if m != 0xC0 && m != 0xC1 { return Some("is a progressive JPEG: save it baseline".into()); }
            let (h, w) = (u16::from_be_bytes([d[i + 5], d[i + 6]]), u16::from_be_bytes([d[i + 7], d[i + 8]]));
            if h > 2048 || w > 2048 { return Some(format!("is {}x{}: at most 2048 pixels a side", w, h)); }
            return None;
        }
        i += 2 + len;
    }
    None
}

/// Unit rows by name -> the table they are in; a signal "unit.output" resolves against this.
struct Units { by_name: HashMap<String, String>, schema: Value, select: Option<String> }
impl Units {
    fn signal(&self, o: &mut Out, w: &str, key: &str, v: &Value, lo: f64, hi: f64) {
        match v {
            Value::Number(n) => { let x = n.as_f64().unwrap_or(0.0); if x < lo || x > hi { o.err(w, format!("{} = {} is outside {}..{}", key, x, lo, hi)); } }
            Value::String(t) => {
                let Some((u, out)) = t.split_once('.') else { o.err(w, format!("{} = '{}' is not a signal: write \"<unit>.<output>\" or a number", key, t)); return };
                let Some(tab) = self.by_name.get(u) else { o.err(w, format!("{} = '{}' names no unit: no unit row is called '{}'", key, t, u)); return };
                let mut outs: Vec<String> = self.schema["outputs"][tab.as_str()].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                if self.select.as_deref() == Some(u) { outs.push("position".into()); }
                if outs.is_empty() { o.err(w, format!("{} = '{}' names no output of {} '{}': it has none", key, t, tab, u)); }
                else if !outs.iter().any(|x| x == out) { o.err(w, format!("{} = '{}' names no output of {} '{}': its outputs are {}", key, t, tab, u, outs.join(", "))); }
            }
            _ => o.err(w, format!("{} must be a signal or a number", key)),
        }
    }
}

const AXES: [(&str, [f64; 3]); 6] = [("left", [1.0, 0.0, 0.0]), ("right", [-1.0, 0.0, 0.0]), ("up", [0.0, 1.0, 0.0]), ("down", [0.0, -1.0, 0.0]), ("forward", [0.0, 0.0, 1.0]), ("back", [0.0, 0.0, -1.0])];

pub fn check(item: &Value, mod_info: &Value, item_id: &str, ctx: &Ctx) -> Vec<Value> {
    let mut o = Out(vec![]);
    // the running gear's rows copy an earlier row of their kind by `like`: checked as they read
    let (resolved, like_errs) = crate::running_gear::resolve(item);
    let item = &resolved;
    for m in like_errs { o.err("like", m); }
    // the running gear's own rules (`running_gear::problems`, on the rows as `like` reads them), and the drum roller drop's
    for (t, m) in crate::running_gear::problems(item) { o.err(&t, m); }
    roller_rules(item, &mut o);
    let schema = ctx.schema;
    // ---- mod.toml and ids
    let mid = s(mod_info, "id");
    if !id_ok(mid) { o.err("mod", format!("mod id '{}' is not an id (1 to 32 characters from a-z, 0-9 and _, first one a letter, and no ending of _ plus digits such as _2, which the game uses for a second machine)", mid)); }
    let mname = s(mod_info, "name");
    if mname.is_empty() || mname.len() > 64 { o.err("mod", "mod name must be 1 to 64 bytes".into()); }
    if s(mod_info, "author").len() > 64 { o.err("mod", "author is over 64 bytes".into()); }
    match mod_info["version"].as_i64() { Some(v) if (0..=2147483647).contains(&v) => {}, _ => o.err("mod", "version must be a whole number, 0 to 2147483647".into()) }
    if let Some(rs) = mod_info.get("requires") {
        let rows = rs.as_array().cloned().unwrap_or_default();
        if !rs.is_array() || rows.len() > 16 { o.err("mod", "[[requires]] is 0 to 16 tables, one for each mod this one needs".into()); }
        let mut seen: Vec<String> = vec![];
        for r in &rows {
            let id = s(r, "id").to_string();
            if !id_ok(&id) { o.err("mod", format!("[[requires]] id = '{}': a mod's id is 1 to 32 of a-z 0-9 _, starting with a letter, with no tail of _ and digits", id)); }
            else if Some(id.as_str()) == mod_info["id"].as_str() { o.err("mod", format!("[[requires]] names '{}', this mod itself", id)); }
            else if seen.contains(&id) { o.err("mod", format!("[[requires]] names '{}' twice", id)); }
            if !r["min_version"].is_null() && r["min_version"].as_i64().map_or(true, |n| n < 1) { o.err("mod", format!("[[requires]] '{}' min_version is a whole number from 1", id)); }
            seen.push(id);
        }
    }
    if let Some(nb) = mod_info.get("needs_build") {
        if ctx.branch == "stable" && crate::project::builds_differ(schema) { o.err("mod", Gate { schema, branch: ctx.branch }.why("needs_build")); }
        o.warn("mod", "needs_build is written by the game when it publishes a preview: do not keep it in your own mod.toml (a preview of a mod that has it is refused, and an older game leaves the mod inactive)".into());
        if !nb.as_i64().map_or(false, |n| (1..=99999999999).contains(&n)) { o.err("mod", "needs_build is a whole number, 1 to 99999999999: the oldest game build that can read the mod".into()); }
    }
    if !id_ok(item_id) { o.err("mod", format!("item id '{}' is not an id (1 to 32 characters from a-z, 0-9 and _, first one a letter, and no ending of _ plus digits such as _2, which the game uses for a second machine)", item_id)); }
    if RESERVED_ITEM_IDS.contains(&item_id) { o.err("mod", format!("item id '{}' is the game's own", item_id)); }
    match item["name"].as_str() { None => o.err("item", "name is missing".into()), Some(n) if n.is_empty() || n.len() > 64 => o.err("item", "name must be 1 to 64 bytes".into()), _ => {} }

    // ---- keys and ranges
    let Some(top) = item.as_object() else { return o.0 };
    let tables = &schema["tables"];
    let gate = Gate { schema, branch: ctx.branch };
    let top_ok: Vec<&str> = schema["order"].as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
    for (t, v) in top {
        if t == "name" { continue; }
        if !top_ok.contains(&t.as_str()) { o.err("item", format!("unknown key '{}': an item reads name, {}", t, top_ok.iter().map(|x| format!("[{}]", x)).collect::<Vec<_>>().join(", "))); continue; }
        let spec = &tables[t];
        if gate.lacks_table(t) { o.err(t, gate.why(&format!("[{}{}{}]", if spec["array"] == true { "[" } else { "" }, t, if spec["array"] == true { "]" } else { "" }))); continue; }
        if spec["array"] == true {
            let items = v.as_array().cloned().unwrap_or_default();
            let mx = gate.max_rows(t).unwrap_or_else(|| spec["max"].as_u64().unwrap_or(1000));
            if items.len() as u64 > mx { o.err(t, format!("{} [[{}]] rows: a machine has at most {}", items.len(), t, mx)); }
            for (i, e) in items.iter().enumerate() { check_table(&mut o, &gate, spec, e, &format!("{}[{}]", t, i + 1), t); }
        } else { check_table(&mut o, &gate, spec, v, t, t); }
    }

    // the newer drops' rules: stable keeps the older ones, unless the public build has caught up with the newest
    // `newest`: the drops up to build 8bc760ee0dcf (the public build has them since it caught up); `latest`: the running gear drop (c0b48cb517ec) on
    let newest = ctx.branch != "stable" || schema["branches"]["stable"]["build"] != "27290801";
    let latest = ctx.branch != "stable" || !crate::project::builds_differ(schema);
    let hooked = item.get("hooks").is_some() || item.get("s_pins").is_some(); // an attachment: its one body may cut even as the root
    let coupler_body: Option<String> = item.get("coupler").and_then(|c| c["body"].as_str()).map(String::from); // the S70 coupler: a body with no shapes of its own
    let has = |t: &str| top.get(t).map(|v| !v.is_null() && v != &json!([]) && v != &json!({})).unwrap_or(false);
    let bodies = arr(item, "body");
    let bnames: Vec<&str> = bodies.iter().map(|b| s(b, "name")).collect();
    let joints = arr(item, "joint");
    let controls = arr(item, "control");
    let has_model = has("model");
    let seats = arr(item, "seat");
    let engines = arr(item, "engine");
    let pumps = arr(item, "pump");
    let rams = arr(item, "ram");
    let pairs = arr(item, "track_pair");
    let drives = arr(item, "hydrostatic_drive");
    let holds = arr(item, "grade_hold");
    let scripts = &item["scripts"];
    let has_step = scripts["step"].is_string();
    let part_names: Vec<&str> = ctx.parts.iter().map(|p| p.name.as_str()).collect();
    let part_known = |n: &str| ctx.parts.is_empty() || part_names.contains(&n);

    // ---- unit rows: names are unique across every unit row; signals resolve against them
    let mut by_name: HashMap<String, String> = HashMap::new();
    for t in schema["unitTables"].as_array().unwrap().iter().filter_map(|x| x.as_str()) {
        for (i, r) in arr(item, t).iter().enumerate() {
            let n = s(r, "name");
            if n.is_empty() { continue; }
            if by_name.contains_key(n) { o.err(&format!("{}[{}]", t, i + 1), format!("unit name '{}' is taken: every unit row of an item has a name no other unit row has", n)); }
            by_name.insert(n.to_string(), t.to_string());
        }
    }
    let selects: Vec<&Value> = controls.iter().filter(|c| s(c, "kind") == "select").collect();
    let units = Units { by_name, schema: schema.clone(), select: selects.first().map(|c| s(c, "name").to_string()) };
    let cnames: Vec<&str> = controls.iter().map(|c| s(c, "name")).collect();
    let ckind = |n: &str| controls.iter().find(|c| s(c, "name") == n).map(|c| s(c, "kind")).unwrap_or("");

    // a posed part is the child of a `posed = true` joint: shapes of its carrier, not a rigid body of its own
    let posed_children: std::collections::HashSet<&str> = joints.iter().filter(|j| j["posed"] == true).filter_map(|j| j["child"].as_str()).collect();
    // the carrier of a body: the nearest body up its joints that hangs from no posed joint
    let carrier_of = |name: &str| -> String {
        let mut cur = name.to_string();
        for _ in 0..64 {
            if !posed_children.contains(cur.as_str()) { break; }
            match joints.iter().find(|j| j["child"] == cur.as_str()).and_then(|j| j["parent"].as_str()) { Some(p) => cur = p.to_string(), None => break }
        }
        cur
    };
    let mut boxes_of: HashMap<String, usize> = HashMap::new();
    // ---- bodies
    if bodies.is_empty() { o.err("body", "a machine needs at least one [[body]]; the first is the root".into()); }
    for (i, n) in bnames.iter().enumerate() { if bnames[..i].contains(n) { o.err("body", format!("duplicate body name '{}'", n)); } }
    let mut faces = 0;
    for (bi, b) in bodies.iter().enumerate() {
        let w = format!("body[{}]", bi + 1);
        let bn = s(b, "name");
        if bi == 0 && b.get("origin").is_some() { o.err(&w, "the first body, the root, has no origin: its frame is the item's".into()); }
        let shapes = arr(b, "shape");
        let is_coupler = coupler_body.as_deref() == Some(bn);
        let posed_part = posed_children.contains(bn);
        if posed_part {
            if !newest { o.err(&w, gate.why("a posed part")); }
            for k in ["mass", "roll_mass", "center_of_mass", "inertia_box", "inertia", "friction", "damping", "sleeps", "solver", "hull", "nose", "cut", "bears", "meets", "grip_friction", "gripped"] {
                if b.get(k).is_some() { o.err(&w, format!("body '{}' hangs from a posed joint and states {}: a posed part is shapes of its carrier '{}', whose {} it is; state it there", bn, k, carrier_of(bn), k)); }
            }
        } else if b.get("mass").is_none() { o.err(&w, "body mass is missing".into()); }
        if is_coupler { for k in ["shape", "center_of_mass", "inertia", "inertia_box"] { if b.get(k).is_some() { o.err(&w, format!("the coupler body states no {}: its boxes are the S70's, laid by the game", k)); } } }
        else if shapes.is_empty() && !posed_part { o.err(&w, format!("body '{}' has no shape: 1 or more boxes or profiles", bn)); }
        let mut boxes = 0;
        for (si, sh) in shapes.iter().enumerate() {
            let sw = format!("{} shape[{}]", w, si + 1);
            let is_box = sh.get("box").is_some();
            let is_prof = sh.get("profile").is_some();
            let is_hop = sh.get("hopper").is_some();
            if (is_box as u8 + is_prof as u8 + is_hop as u8) != 1 { o.err(&sw, "a shape is a box (box + at), a profile (profile + width + thickness) or a hopper, only one of them".into()); continue; }
            if is_hop {
                boxes += 1;
                let h = &sh["hopper"];
                let rng = |k: &str, lo: f64, hi: f64| h[k].as_f64().map(|x| x >= lo && x <= hi).unwrap_or(false);
                let ok = ["floor_half_width", "rail_half_width"].iter().all(|k| rng(k, 0.05, 10.0)) && ["floor_y", "knee_y", "rail_y", "front_z", "chute_z", "lip_z"].iter().all(|k| rng(k, -20.0, 20.0))
                    && rng("lip_rise", 0.0, 5.0) && rng("front_lean_deg", -45.0, 45.0) && rng("thickness", 0.04, 1.0) && h.as_object().map(|m| m.len() == 11).unwrap_or(false);
                if !ok { o.err(&sw, "a hopper has all of floor_half_width, rail_half_width (0.05..10), floor_y, knee_y, rail_y, front_z, chute_z, lip_z (-20..20), lip_rise (0..5), front_lean_deg (-45..45), thickness (0.04..1) and nothing else".into()); }
                else {
                    let g = |k: &str| h[k].as_f64().unwrap();
                    if g("floor_half_width") > g("rail_half_width") { o.err(&sw, "a hopper's floor is the narrower: floor_half_width is at most rail_half_width".into()); }
                    if !(g("floor_y") < g("knee_y") && g("knee_y") < g("rail_y")) { o.err(&sw, "a hopper's floor_y, knee_y and rail_y each stand over the one before".into()); }
                    if !(g("front_z") > g("chute_z") && g("chute_z") > g("lip_z")) { o.err(&sw, "a hopper's front_z, chute_z and lip_z each lie behind the one before".into()); }
                }
            }
            else if is_box { boxes += 1; if sh.get("at").is_none() { o.err(&sw, "a box needs at".into()); } }
            else {
                boxes += 1;
                match sh["profile"].as_array() {
                    Some(p) if (2..=17).contains(&p.len()) && p.iter().all(|x| nums(x).len() == 2 && nums(x).iter().all(|c| c.abs() <= 20.0)) => {}
                    _ => o.err(&sw, "a profile needs 2 to 17 points [height, depth], every value within +-20 m".into()),
                }
                for k in ["width", "thickness"] { if sh.get(k).is_none() { o.err(&sw, format!("a profile needs {}", k)); } }
            }
        }
        *boxes_of.entry(carrier_of(bn)).or_default() += boxes;
        if b.get("inertia_box").is_some() && b.get("inertia").is_some() { o.err(&w, "inertia_box is not beside inertia".into()); }
        // inertia_box: half extents, or 1 to 32 (staging 64) { box, at }
        let ib_max = if newest { 64 } else { 32 };
        if let Some(ib) = b.get("inertia_box") {
            let single = nums(ib).len() == 3 && ib.is_array() && nums(ib).iter().all(|x| (0.01..=20.0).contains(x));
            let list = ib.as_array().map(|a| !a.is_empty() && a.len() <= ib_max && a.iter().all(|x| x.is_object() && nums(&x["box"]).len() == 3 && nums(&x["box"]).iter().all(|c| (0.01..=20.0).contains(c)) && nums(&x["at"]).len() == 3)).unwrap_or(false);
            if !single && !list { o.err(&w, "inertia_box takes three half sizes (0.01..20), or a list of 1 to 32 (staging 64) { box, at, rot_deg } entries".into()); }
            if list {
                for x in ib.as_array().into_iter().flatten() {
                    for k in x.as_object().into_iter().flat_map(|m| m.keys()) { if !["box", "at", "rot_deg"].contains(&k.as_str()) { o.err(&w, format!("an inertia_box entry has box, at and rot_deg, not {}", k)); } }
                    if let Some(r) = x.get("rot_deg") {
                        if !newest { o.err(&w, gate.why("an inertia_box entry's rot_deg")); }
                        if nums(r).len() != 3 || nums(r).iter().any(|v| !(-360.0..=360.0).contains(v)) { o.err(&w, "an inertia_box entry's rot_deg is three angles, each -360 to 360".into()); }
                    }
                }
            }
        }
        let bears_tbl = b["bears"].is_object();
        if bears_tbl { let m = b["bears"].as_object().unwrap(); for (k, v) in m { let ok = match k.as_str() { "edge" => v.as_f64().map(|x| (0.005..=0.3).contains(&x)).unwrap_or(false), "under_friction" => v.as_f64().map(|x| (0.0..=2.0).contains(&x)).unwrap_or(false), _ => false }; if !ok { o.err(&w, format!("bears.{} is not valid: bears is true, or {{ edge = 0.005..0.3, under_friction = 0..2 }}", k)); } } }
        else if b.get("bears").is_some() && b["bears"] != true && b["bears"] != false { o.err(&w, "bears must be true or false, or { edge, under_friction }".into()); }
        if bears_tbl && !newest { o.err(&w, gate.why("bears as a table")); }
        let bears = b["bears"] == true || bears_tbl;
        // a bearing body none of whose shapes meets the ground is built as any body
        let soil_tool = !shapes.is_empty() && (!newest || !shapes.iter().all(|sh| sh["ground"] == false)) && !is_coupler;
        if bears {
            if b.get("cut").is_some() { o.err(&w, "bears is not with cut".into()); }
            if b["hull"] == true { o.err(&w, "hull cannot be set on a body that cuts, bears, or never touches the ground".into()); }
            if soil_tool { for k in ["friction", "damping", "sleeps", "solver"] { if b.get(k).is_some() { o.err(&w, format!("a bearing body has no {}: it is built as the game's soil tools are", k)); } } }
            if soil_tool { for sh in shapes { if sh["ground"] == false { continue; } if let Some(bx) = sh.get("box") { if nums(bx).iter().cloned().fold(f64::MAX, f64::min) < 0.02 { o.err(&w, format!("body '{}' bears: every box half size is at least 0.02", bn)); break; } } } }
        }
        if let Some(nz) = b.get("nose") {
            let ok = nz.as_object().map(|m| m.len() == 2).unwrap_or(false) && nz["run"].as_f64().map(|x| (0.01..=10.0).contains(&x)).unwrap_or(false) && nz["rise"].as_f64().map(|x| (0.01..=10.0).contains(&x)).unwrap_or(false);
            if !ok { o.err(&w, "nose is { run = 0.01..10, rise = 0.01..10 }, both required".into()); }
            else {
                if b["hull"] != true { o.err(&w, "a nose is a hull's: set hull = true".into()); }
                match shapes.first() {
                    Some(f) if f.get("box").is_some() && f.get("rot_deg").is_none() => {
                        let hb = nums(&f["box"]);
                        if hb.len() == 3 && (nz["run"].as_f64().unwrap() > 2.0 * hb[2] || nz["rise"].as_f64().unwrap() > 2.0 * hb[1]) { o.err(&w, "the nose's run is within the first box's length and its rise within its height".into()); }
                    }
                    _ => o.err(&w, "a nose is shaped from the body's first shape, which has to be an unrotated box".into()),
                }
            }
        }
        if b["grains"] == true && shapes.iter().any(|x| x.get("grains").is_some()) { o.err(&w, "a body's grains is not beside a shape's own grains".into()); }
        if let Some(i) = b.get("inertia") {
            let ok = i == "shapes" || (nums(i).len() == 3 && nums(i).iter().all(|x| (0.01..=1e7).contains(x)));
            if !ok { o.err(&w, "inertia is \"shapes\" or three moments each 0.01 to 10000000".into()); }
        }
        if let Some(d) = b["damping"].as_object() { for (k, v) in d { if !["linear", "angular"].contains(&k.as_str()) || !v.as_f64().map(|x| (0.0..=2.0).contains(&x)).unwrap_or(false) { o.err(&w, "damping is { linear = 0..2, angular = 0..2 }".into()); break; } } }
        if let Some(sv) = b["solver"].as_object() {
            let ok = ["velocity_steps", "position_steps"].iter().all(|k| sv.get(*k).and_then(|x| x.as_i64()).map(|x| (1..=255).contains(&x)).unwrap_or(false)) && sv.len() == 2;
            if !ok { o.err(&w, "solver is { velocity_steps = 1..255, position_steps = 1..255 }, both required".into()); }
        }
        // ground contact: the shapes of a non-cutting body must agree
        let cut = b.get("cut");
        if cut.is_none() && !bears {
            let g: Vec<bool> = shapes.iter().map(|x| x["ground"].as_bool().unwrap_or(true)).collect();
            if g.iter().any(|x| *x) && g.iter().any(|x| !*x) { o.err(&w, format!("body '{}': its shapes must agree on ground contact (all touch the ground, or none do) unless the body cuts", bn)); }
        }
        if let Some(c) = cut {
            if bi == 0 && !hooked { o.err(&w, "the root does not cut".into()); }
            match c["sharpness"].as_f64() { Some(x) if (0.005..=0.3).contains(&x) => {}, _ => o.err(&w, "cut.sharpness is required, 0.005 to 0.3 m".into()) }
            if let Some(p) = c.get("push") {
                if !newest { o.err(&w, gate.why("cut.push")); }
                if !p.is_boolean() { o.err(&w, "cut.push is true or false".into()); }
            }
            if let Some(f) = c.get("face") {
                faces += 1;
                let ok = f["width"].as_f64().map(|x| (0.02..=40.0).contains(&x)).unwrap_or(false) && f["height"].as_f64().map(|x| (0.02..=20.0).contains(&x)).unwrap_or(false)
                    && f["thickness"].as_f64().map(|x| (0.01..=2.0).contains(&x)).unwrap_or(false) && nums(&f["at"]).len() == 3;
                if !ok { o.err(&w, "cut.face is { width 0.02..40, height 0.02..20, thickness 0.01..2, at [x,y,z] }, all required".into()); }
            }
            for sh in shapes { if sh.get("bevel").is_some() { continue; } if let Some(bx) = sh.get("box") { if nums(bx).iter().cloned().fold(f64::MAX, f64::min) < 0.02 { o.err(&w, format!("body '{}' cuts: every box half size is at least 0.02", bn)); break; } } }
            if b["hull"] == true { o.err(&w, "a cutting body is not a hull".into()); }
            for k in ["friction", "damping", "sleeps", "solver"] { if b.get(k).is_some() { o.err(&w, format!("a cutting body has no {}: it is built as the game's soil tools are", k)); } }
        } else if b["hull"] == true && false { }
        if let Some(p) = b["part"].as_str() {
            if !has_model { o.err(&w, format!("body '{}' has a part but the item has no [model]", bn)); }
            else if !part_known(p) { o.err(&w, format!("body '{}' part = '{}' names no part of the model (its parts: {})", bn, p, part_names.join(", "))); }
        }
    }
    for (n, c) in &boxes_of { if *c > 64 { o.err("body", format!("{} boxes on body '{}': at most 64 a body, its own and its posed parts' together", c, n)); } }
    if faces > 1 { o.err("body", "one body of an item has a cut face at most".into()); }
    // ---- joints
    let mut seen: Vec<&str> = bnames.first().cloned().into_iter().collect();
    let mut child_of: HashMap<&str, usize> = HashMap::new();
    let mut axes_total = 0;
    let mut ram_axis_names: Vec<String> = vec![];
    let mut set_axes = 0;
    let mut motored: Vec<String> = vec![];
    let mut free_axes: Vec<String> = vec![];
    let mut jn: Vec<&str> = vec![];
    for j in joints {
        let name = s(j, "name");
        let w = format!("joint {}", name);
        if jn.contains(&name) { o.err("joint", format!("duplicate joint name '{}'", name)); }
        jn.push(name);
        for k in ["parent", "child"] { if !bnames.contains(&s(j, k)) { o.err(&w, format!("{} '{}' names no body", k, s(j, k))); } }
        if s(j, "child") == bnames.first().cloned().unwrap_or("") { o.err(&w, "the child may not be the first body".into()); }
        if !seen.contains(&s(j, "parent")) { o.err(&w, format!("parent '{}' must be the first body or the child of an earlier joint", s(j, "parent"))); }
        seen.push(s(j, "child"));
        *child_of.entry(s(j, "child")).or_default() += 1;
        let kind = s(j, "kind");
        if j["posed"] == true {
            if !newest { o.err(&w, gate.why("posed in a joint")); }
            if kind == "articulation" { o.err(&w, "a posed joint is a hinge, a slider or a gimbal, not an articulation".into()); }
        }
        if j["posed"] != true && posed_children.contains(s(j, "parent")) { o.err(&w, format!("parent '{}' is a posed part: only a posed joint hangs from one", s(j, "parent"))); }
        if kind == "gimbal" {
            let axes = arr(j, "axes");
            if axes.is_empty() { o.err(&w, "a gimbal needs 1 to 4 axes".into()); }
            for k in ["axis", "min_deg", "max_deg", "min", "max"] { if j.get(k).is_some() { o.err(&w, format!("{} is not a gimbal's: its axes carry the lines and stops", k)); } }
            let mut names: Vec<&str> = vec![];
            let mut seen_ram = false;
            let mut turned: Vec<usize> = vec![];
            let mut order_ok = true;
            let mut last_rank = -1i32;
            for a in axes {
                let an = s(a, "name");
                if names.contains(&an) { o.err(&w, format!("duplicate axis name '{}'", an)); }
                names.push(an);
                let ax = nums(&a["axis"]);
                let idx = ax.iter().position(|x| x.abs() > 0.5);
                let unit = ax.len() == 3 && ax.iter().filter(|x| x.abs() == 1.0).count() == 1 && ax.iter().filter(|x| **x == 0.0).count() == 2;
                if !unit { o.err(&w, format!("axis '{}' has to be one of the coordinate axes, along x, y or z in either direction", an)); }
                if a["set"] == true {
                    set_axes += 1;
                    if seen_ram { o.err(&w, "set axes come first".into()); }
                    match a["reads"].as_str() {
                        None => o.err(&w, format!("set axis '{}' needs reads: a hinge's name", an)),
                        Some(r) => match joints.iter().position(|x| s(x, "name") == r) {
                            Some(p) if s(&joints[p], "kind") == "hinge" && joints[p] != *j => {}
                            _ => o.err(&w, format!("axis '{}' reads '{}': a hinge, written before this joint", an, r)),
                        },
                    }
                    if !has_step { o.err(&w, format!("axis '{}' is marked set but the item has no step script to position it", an)); }
                    if a.get("min_deg").is_some() || a.get("max_deg").is_some() { }
                } else {
                    seen_ram = true;
                    axes_total += 1;
                    ram_axis_names.push(format!("{}.{}", name, an));
                    match (a["min_deg"].as_f64(), a["max_deg"].as_f64()) {
                        (Some(l), Some(h)) if l <= 0.0 && 0.0 <= h && l < h => {}
                        (Some(_), Some(_)) => o.err(&w, format!("axis '{}': min_deg has to be below max_deg with 0 between them", an)),
                        _ => o.err(&w, format!("ram axis '{}' needs min_deg and max_deg", an)),
                    }
                    if let Some(i) = idx {
                        if turned.contains(&i) { o.err(&w, format!("no direction (x, y or z) may be turned by more than one ram axis ('{}')", an)); }
                        turned.push(i);
                        let rank = match i { 1 => 0, 2 => 1, _ => 2 };
                        if rank < last_rank { order_ok = false; }
                        last_rank = rank;
                    }
                }
                if let Some(p) = a["part"].as_str() { if !has_model { o.err(&w, "a part needs [model]".into()); } else if !part_known(p) { o.err(&w, format!("axis '{}' part '{}' names no part of the model", an, p)); } }
            }
            if !order_ok { o.err(&w, "list the ram axes in y, z, x order (leave out any you do not use)".into()); }
            if axes.iter().all(|a| a["set"] == true) && !axes.is_empty() { o.err(&w, "a gimbal has at least one ram axis".into()); }
        } else if kind == "articulation" {
            axes_total += 2;
            for k in ["axis", "min_deg", "max_deg", "min", "max"] { if j.get(k).is_some() { o.err(&w, format!("{} is not an articulation's: its two axes carry the lines and stops", k)); } }
            let axes = arr(j, "axes");
            if axes.len() != 2 { o.err(&w, "an articulation has exactly two axes".into()); }
            let mut names: Vec<&str> = vec![];
            let mut dirs: Vec<Vec<f64>> = vec![];
            for a in axes {
                let an = s(a, "name");
                if names.contains(&an) { o.err(&w, format!("duplicate axis name '{}'", an)); }
                names.push(an);
                if nums(&a["axis"]).len() != 3 || (len3(&a["axis"]) - 1.0).abs() > 0.01 { o.err(&w, format!("axis '{}' must have length 1 within 1%", an)); }
                dirs.push(nums(&a["axis"]));
                match (a["min_deg"].as_f64(), a["max_deg"].as_f64()) {
                    (Some(l), Some(h)) if l <= 0.0 && 0.0 <= h && l <= h => {} // both 0 locks the axis
                    _ => o.err(&w, format!("axis '{}' needs min_deg <= 0 <= max_deg", an)),
                }
                for k in ["set", "reads", "part"] { if a.get(k).is_some() { o.err(&w, format!("{} is a gimbal axis's, not an articulation's", k)); } }
                if a.get("hz").is_some() { if a.get("damping").is_none() { o.err(&w, format!("axis '{}' has hz and needs damping", an)); } motored.push(format!("{}.{}", name, an)); }
                else { if a.get("damping").is_some() { o.err(&w, format!("axis '{}' has damping and needs hz: only a motored axis has either", an)); } free_axes.push(format!("{}.{}", name, an)); }
            }
            if dirs.len() == 2 && dirs[0].len() == 3 && dirs[1].len() == 3 && (0..3).map(|i| dirs[0][i] * dirs[1][i]).sum::<f64>().abs() > 0.02 { o.err(&w, "an articulation's two axes are square to each other".into()); }
        } else {
            axes_total += 1;
            if j.get("axes").is_some() { o.err(&w, "axes belong to a gimbal or an articulation".into()); }
            match j.get("axis") { None => o.err(&w, format!("a {} needs axis", kind)), Some(a) => if (len3(a) - 1.0).abs() > 0.01 { o.err(&w, "axis must have length 1 within 1%".into()); } }
            let hinge = kind == "hinge";
            let (lo, hi) = if hinge { (j["min_deg"].as_f64(), j["max_deg"].as_f64()) } else { (j["min"].as_f64(), j["max"].as_f64()) };
            let turns = j["turns"] == true;
            if turns && !hinge { o.err(&w, "turns is a hinge's: a slider, a gimbal and an articulation do not turn for ever".into()); }
            if turns { for k in ["min_deg", "max_deg"] { if j.get(k).is_some() { o.err(&w, format!("a hinge that turns has no {}", k)); } } }
            else if lo.is_none() || hi.is_none() { o.err(&w, if hinge { "a hinge needs min_deg and max_deg".into() } else { "a slider needs min and max".into() }); }
            if hinge && (j.get("min").is_some() || j.get("max").is_some()) { o.err(&w, "min and max are a slider's".into()); }
            if !hinge && (j.get("min_deg").is_some() || j.get("max_deg").is_some()) { o.err(&w, "min_deg and max_deg are a hinge's".into()); }
            if let (Some(l), Some(h)) = (lo, hi) {
                if hinge && newest {
                    // a hinge's stops are measured from 0, the pose the file draws, and need not hold it; they may be 350 degrees apart at most
                    if !(l < h && h - l <= 350.0) { o.err(&w, "the stops must satisfy min_deg under max_deg, at most 350 degrees apart".into()); }
                    else if (l > 0.0 || h < 0.0) && j.get("start_deg").is_none() { o.err(&w, "start_deg is required where the stops do not hold 0".into()); }
                } else if !(l <= 0.0 && 0.0 <= h && l < h) { o.err(&w, "the stops must satisfy min <= 0 <= max and min under max: 0 is the pose the file draws".into()); }
                if hinge && !newest && (l < -175.0 || h > 175.0) { o.err(&w, gate.why("stops past 175 degrees")); }
            }
        }
    }
    if axes_total > 32 { o.err("joint", format!("{} joint axes: a machine has at most 32", axes_total)); }
    for b in bnames.iter().skip(1) {
        match child_of.get(b).copied().unwrap_or(0) {
            0 => o.err("body", format!("body '{}' hangs from no joint: every body except the first must be the child of one", b)),
            1 => {}
            _ => o.err("body", format!("body '{}' is the child of more than one joint", b)),
        }
    }
    // ---- rams
    let mut ram_on: Vec<String> = vec![];
    for (i, r) in rams.iter().enumerate() {
        let w = format!("ram[{}]", i + 1);
        let target = s(r, "joint");
        let jt = target.split('.').next().unwrap_or("");
        let found = joints.iter().find(|j| s(j, "name") == jt);
        let mut hinge_like = true;
        match found {
            None => o.err(&w, format!("joint '{}' names no [[joint]]", target)),
            Some(j) => {
                if s(j, "kind") == "gimbal" {
                    if !ram_axis_names.iter().any(|n| n == target) { o.err(&w, format!("'{}' names no ram axis of the gimbal (use <joint>.<axis>; a set axis has no ram)", target)); }
                } else {
                    if target.contains('.') { o.err(&w, format!("'{}': only a gimbal's axes are named <joint>.<axis>", target)); }
                    hinge_like = s(j, "kind") == "hinge";
                }
            }
        }
        if ram_on.iter().any(|x| x == target) { o.err(&w, format!("one ram a joint axis: '{}' has two", target)); }
        ram_on.push(target.to_string());
        if hinge_like { if r.get("rate_deg").is_none() { o.err(&w, "a hinge or gimbal-axis ram needs rate_deg".into()); } if r.get("rate").is_some() { o.err(&w, "rate is a slider ram's".into()); } }
        else { if r.get("rate").is_none() { o.err(&w, "a slider ram needs rate".into()); } if r.get("rate_deg").is_some() { o.err(&w, "rate_deg is a hinge ram's".into()); } if r.get("lever").is_some() { o.err(&w, "force and lever are a hinge's".into()); } }
        if r.get("relief").is_some() && (r.get("force").is_some() || r.get("lever").is_some()) { o.err(&w, "relief is not beside force and lever".into()); }
        if r.get("force").is_some() != r.get("lever").is_some() { o.err(&w, "force and lever go together: the relief is their product".into()); }
        if let Some(p) = r["pump"].as_str() {
            if p == "outlets" || p == "hand" {
                // `outlets`: the carrier's rear outlets work it while the item is coupled; `hand`: a hand works it where it stands (a jack, a hand pump)
                if !newest { o.err(&w, gate.why(&format!("pump = \"{}\"", p))); }
                if hooked { o.err(&w, format!("a ram with pump = \"{}\" is not an attachment's: an attachment's rams name no pump", p)); }
                for k in ["brake", "rise_s", "grip_hold_deg", "own_flow", "revs", "float_relief", "float_carry", "float_damping"] { if r.get(k).is_some() { o.err(&w, format!("a ram with pump = \"{}\" has no {}", p, k)); } }
                if p == "outlets" {
                    if item.get("tow_eye").is_none() { o.err(&w, "pump = \"outlets\" needs a [tow_eye]: the carrier's rear outlets work a coupled machine's ram".into()); }
                    if let Some(j) = found { if s(j, "kind") == "gimbal" || j["turns"] == true || !(s(j, "kind") == "hinge" || s(j, "kind") == "slider") { o.err(&w, "an outlets ram is on a hinge or a slider with stops, not a gimbal's axis or a joint that turns".into()); } }
                    if r.get("ask").is_some() && !latest { o.err(&w, gate.why("an outlets ram with an ask")); }
                    // the carrier has one spool: one outlets ram with no ask is its; every other takes an ask
                    if r.get("ask").is_none() && rams.iter().filter(|x| s(x, "pump") == "outlets" && x.get("ask").is_none()).count() > 1 && s(&rams[rams.iter().position(|x| s(x, "pump") == "outlets" && x.get("ask").is_none()).unwrap()], "name") != s(r, "name") { o.err(&w, "one outlets ram an item has no ask (the carrier has one spool): give the others an ask".into()); }
                }
            } else if !pumps.iter().any(|x| s(x, "name") == p) { o.err(&w, format!("pump '{}' names no [[pump]]", p)); }
        }
        // a posed joint goes where its ram puts it and gives to nothing: the keys that mean something against a load are refused
        if found.map_or(false, |j| j["posed"] == true) {
            for k in ["relief", "force", "lever", "inertia", "load", "hung_reach", "float_relief", "float_carry", "float_damping", "damping", "yields", "brake", "grip_hold_deg"] { if r.get(k).is_some() { o.err(&w, format!("ram '{}' is on posed joint '{}' and has {}: a posed joint goes where its ram puts it and gives to nothing; drop the key", s(r, "name"), jt, k)); } }
        }
        if let Some(a) = r.get("ask") { if r.get("pump").is_none() && !(hooked && newest) { o.err(&w, "has an ask but no pump: the request reaches a ram through a pump".into()); } units.signal(&mut o, &w, "ask", a, -1.0, 1.0); }
    }
    for n in &ram_axis_names { if !ram_on.iter().any(|x| x == n) { o.err("ram", format!("gimbal axis '{}' is a ram axis and has no [[ram]]", n)); } }
    // ---- controls
    let mut chan = 0;
    for (i, c) in controls.iter().enumerate() {
        let w = format!("control[{}]", i + 1);
        let kind = s(c, "kind");
        if kind != "select" {
            chan += 1;
            if c.get("label").is_none() { o.err(&w, format!("control '{}' needs a label", s(c, "name"))); }
            if c.get("positions").is_some() || c.get("start").is_some() { o.err(&w, "positions and start are a select's".into()); }
        } else {
            if c.get("label").is_some() || c.get("ends").is_some() || c.get("key").is_some() || c.get("pad").is_some() || c.get("stick").is_some() { o.err(&w, "a select cannot have a label, ends or bindings: it stands for the game's built-in speed range controls".into()); }
            match c["positions"].as_array() {
                Some(p) if (1..=9).contains(&p.len()) && p.iter().all(|x| x.as_f64().map(|v| v > 0.0 && v <= 1.0).unwrap_or(false)) => {
                    if let Some(st) = c["start"].as_i64() { if st < 0 || st as usize >= p.len() { o.err(&w, "start is an index of positions".into()); } }
                }
                _ => o.err(&w, "a select needs a positions list of 1 to 9 fractions above 0 and at most 1".into()),
            }
        }
        if c.get("ends").is_some() && kind != "axis" { o.err(&w, "only an axis has ends".into()); }
        if let Some(l) = c.get("like") {
            if !newest { o.err(&w, gate.why("like")); }
            match l.as_str() {
                Some(t) if !t.is_empty() && t.len() <= 64 => {
                    if ["machines.drive", "machines.steer"].contains(&t) { o.err(&w, format!("like = '{}' is a travel control: a control follows a lever, hold, press or toggle of the game, not the machine's travel", t)); }
                }
                _ => o.err(&w, "like is the id of one of the game's own controls, 1 to 64 bytes".into()),
            }
            if kind == "select" { o.err(&w, "a select cannot have like: it stands for the game's built-in speed range controls".into()); }
            if ["key", "pad", "stick"].iter().any(|k| c.get(*k).is_some()) { o.err(&w, "like is in place of key, pad and stick: take them out or take like out".into()); }
        }
        for k in ["key", "pad", "stick"] {
            if let Some(v) = c.get(k) {
                let ok = v.as_str().map(|t| !t.is_empty() && t.len() <= 64).unwrap_or(false) || v.as_array().map(|a| a.len() == 2 && a.iter().all(|x| x.as_str().map(|t| !t.is_empty() && t.len() <= 64).unwrap_or(false))).unwrap_or(false);
                if !ok { o.err(&w, format!("{} is a text of 1 to 64 bytes, or two", k)); }
            }
        }
    }
    if chan > 32 { o.err("control", format!("{} controls: at most 32 and one select", chan)); }
    if selects.len() > 1 { o.err("control", "one select a machine".into()); }
    // ---- seat, engine, pump, tracks, drive
    let seat_name = seats.first().map(|x| s(x, "name")).unwrap_or("");
    if !seats.is_empty() {
        let st = &seats[0];
        if engines.is_empty() { o.err("seat", format!("[[seat]] '{}' with no [[engine]]: every seat has its engine", seat_name)); }
        if pairs.is_empty() && arr(item, "wheel_drive").is_empty() && arr(item, "road_drive").is_empty() && arr(item, "motor").is_empty() { o.err("seat", format!("[[seat]] '{}': this machine has no [[track_pair]], [[wheel_drive]], [[road_drive]] or [[motor]], so there is nothing for the seat to drive", seat_name)); }
        if !bnames.contains(&s(st, "body")) { o.err("seat", format!("body '{}' names no [[body]]", s(st, "body"))); }
        if st.get("part").is_some() && st.get("spring").is_none() { o.err("seat", "the seat's part needs spring".into()); }
        if st.get("part").is_some() && !has_model { o.err("seat", "the seat's part needs [model]".into()); }
        if let Some(sp) = st.get("spring") {
            let ok = sp["hz"].as_f64().map(|x| (0.1..=20.0).contains(&x)).unwrap_or(false) && sp["damping"].as_f64().map(|x| (0.0..=5.0).contains(&x)).unwrap_or(false) && sp["travel"].as_f64().map(|x| (0.0..=0.5).contains(&x)).unwrap_or(false);
            if !ok { o.err("seat", "spring is { hz 0.1..20, damping 0..5, travel 0..0.5 }, all three required".into()); }
        }
        if let Some(f) = st["float"].as_str() { if ckind(f) != "toggle" { o.err("seat", format!("float = '{}' names no toggle control", f)); } }
        if let Some(cf) = st.get("chase_focus") {
            if !cf["body"].is_string() || nums(&cf["at"]).len() != 3 { o.err("seat", "chase_focus is { body, at = [x,y,z], up, toward }; body and at required".into()); }
            else if !bnames.contains(&s(cf, "body")) { o.err("seat", format!("chase_focus body '{}' names no [[body]]", s(cf, "body"))); }
            if let Some(u) = cf.get("up") { if !u.as_f64().map(|x| (-5.0..=5.0).contains(&x)).unwrap_or(false) { o.err("seat", "chase_focus up is -5 to 5 m".into()); } }
            if let Some(t) = cf.get("toward") {
                if !newest { o.err("seat", gate.why("chase_focus toward")); }
                let ok = t["body"].is_string() && nums(&t["at"]).len() == 3 && t["share"].as_f64().map(|x| (0.0..=1.0).contains(&x)).unwrap_or(false);
                if !ok { o.err("seat", "chase_focus toward is { body, at = [x,y,z], share = 0 to 1 }, all three required".into()); }
                else if !bnames.contains(&s(t, "body")) { o.err("seat", format!("chase_focus toward body '{}' names no [[body]]", s(t, "body"))); }
            }
        }
    } else {
        // no seat: on the newest build an engine is started by its `run` signal and a control is worked from a [[panel]]
        for e in engines { if e.get("run").is_none() || !newest { o.err("engine", if newest { "an engine with no seat needs a run: nothing would start it".to_string() } else { "an engine needs the seat: it is cranked when a player takes it".to_string() }); } }
        // an attachment's controls are its carrier's seat's, and so are a towed item's off its panels
        if item.get("tow_eye").is_some() && !hooked && !latest && !controls.is_empty() {
            let on_panel: Vec<&str> = arr(item, "panel").iter().flat_map(|p| p["controls"].as_array().into_iter().flatten().filter_map(|x| x.as_str())).collect();
            for c in controls { if !on_panel.contains(&s(c, "name")) { o.err("control", gate.why(&format!("a towed item's control '{}' off its panels", s(c, "name")))); } }
        }
        if !controls.is_empty() && !((hooked || (item.get("tow_eye").is_some() && latest)) && newest) {
            if !newest { o.err("control", "controls need a [[seat]]".into()); }
            else {
                let on_panel: Vec<&str> = arr(item, "panel").iter().flat_map(|p| p["controls"].as_array().into_iter().flatten().filter_map(|x| x.as_str())).collect();
                for c in controls { if !on_panel.contains(&s(c, "name")) { o.err("control", format!("[[control]] '{}' is on no [[panel]] of a machine with no [[seat]], [hooks] or [s_pins]: nothing could work it; put it on a panel", s(c, "name"))); } }
            }
        }
        if has("hitch") { o.err("hitch", "a hitch needs a seat".into()); }
        // the voices of a machine with no seat are heard too on the newest build; the horn sounds only from the seat its player sits in
        for t in ["engine_voice", "pump_voice", "track_voice", "klonk", "horn"] { if has(t) && (!newest || t == "horn") { o.err(t, format!("[[{}]] needs a seat: every voice row requires a seat", t)); } }
    }
    let on_road = !arr(item, "road_drive").is_empty();
    let has_drive = on_road || !drives.is_empty() || !arr(item, "wheel_drive").is_empty();
    let motor_engines: Vec<&str> = arr(item, "motor").iter().map(|m| s(m, "engine")).collect();
    for e in engines {
        let (has_seat_key, has_run) = (e.get("seat").is_some(), e.get("run").is_some());
        if on_road {
            if e.get("power").is_some() { o.err("engine", "an engine on a road drive has no power key; the road drive's engine_torque supplies the push".into()); }
            if e.get("governor").is_some() { o.err("engine", "a road drive's engine has no governor: its revs are its wheels' spin through the gear".into()); }
        } else if motor_engines.contains(&s(e, "name")) {
            // a motor's engine: its torque is the motor's, not a power; the README gives power to a hydrostatic or wheel drive alone
            if e.get("power").is_some() { o.warn("engine", "an engine a [[motor]] drives has no power key: power is for a hydrostatic or wheel drive".into()); }
        } else if e.get("power").is_none() && (has_drive || has_seat_key) { o.err("engine", "engine power is missing".into()); }
        if !has_seat_key && !has_run { o.err("engine", "engine has neither a seat nor a run: nothing would start it; an engine is started by its seat's taking or by its run signal".into()); }
        if has_seat_key && has_run { o.err("engine", "engine has both a seat and a run: an engine is started from its seat or by a signal, not both".into()); }
        if has_run { if !newest { o.err("engine", gate.why("run in an engine")); } units.signal(&mut o, "engine", "run", &e["run"], 0.0, 1.0); }
        if let Some(r) = e.get("revs") {
            if !newest { o.err("engine", gate.why("revs in an engine")); }
            units.signal(&mut o, "engine", "revs", r, 0.0, 1.0);
            if has_drive || e.get("governor").is_some() { o.err("engine", "revs is an engine's with no drive and no governor: a drive or a governor sets the revs".into()); }
        }
        if e.get("revs_s").is_some() && e.get("revs").is_none() { o.err("engine", "revs_s needs revs: it is how fast the revs follow it".into()); }
        if let Some(f) = e.get("flood") {
            if !newest { o.err("engine", gate.why("flood in an engine")); }
            let ok = nums(&f["at"]).len() == 3 && nums(&f["half"]).len() == 3 && nums(&f["half"]).iter().all(|x| (0.01..=10.0).contains(x));
            if !ok { o.err("engine", "flood is { at = [x, y, z], half = [x, y, z] }, both required, each half 0.01 to 10 m".into()); }
        }
        if has_seat_key && !seats.iter().any(|x| s(x, "name") == s(e, "seat")) { o.err("engine", format!("seat '{}' names no [[seat]]", s(e, "seat"))); }
        let (idle, rated) = (e["idle_rpm"].as_f64().unwrap_or(900.0), e["rated_rpm"].as_f64().unwrap_or(2200.0));
        if idle >= rated { o.err("engine", "idle_rpm must be under rated_rpm".into()); }
        if let Some(g) = e.get("governor") {
            match g["range"].as_str() {
                Some(r) => {
                    units.signal(&mut o, "engine", "governor.range", &json!(r), 0.0, 8.0);
                    let sel = selects.first();
                    if r.split_once('.').map(|(u, out)| Some(u) != sel.map(|c| s(c, "name")) || out != "position").unwrap_or(true) { o.err("engine", "a governor's range must be a select control's position output".into()); }
                    if let (Some(c), Some(rr)) = (sel, g["range_rpm"].as_array()) {
                        if arr(c, "positions").len() != rr.len() { o.err("engine", "range_rpm has one figure a select position".into()); }
                        if rr.iter().any(|x| !x.as_f64().map(|v| v >= idle && v <= rated).unwrap_or(false)) { o.err("engine", "each range_rpm figure lies between idle_rpm and rated_rpm".into()); }
                    } else if g.get("range_rpm").is_none() { o.err("engine", "a governor needs range_rpm".into()); }
                }
                None => o.err("engine", "a governor needs range, a select's position".into()),
            }
            if let Some(d) = g.get("demand") { units.signal(&mut o, "engine", "governor.demand", d, 0.0, 2.0); }
            else if ["load_rpm", "demand_free", "demand_full"].iter().any(|k| g.get(*k).is_some()) { o.err("engine", "load_rpm, demand_free and demand_full need demand".into()); }
        }
    }
    for p in pumps { if !engines.iter().any(|x| s(x, "name") == s(p, "engine")) { o.err("pump", format!("engine '{}' names no [[engine]]", s(p, "engine"))); } }
    for f in arr(item, "filter") { units.signal(&mut o, "filter", "throttle", &f["throttle"], -1.0, 1.0); units.signal(&mut o, "filter", "steer", &f["steer"], -1.0, 1.0); }
    for t in pairs {
        if drives.is_empty() { o.err("track_pair", format!("[[track_pair]] '{}' with no [[hydrostatic_drive]]: every track pair has its drive", s(t, "name"))); }
        if bodies.first().map(|b| b.get("cut").is_some()).unwrap_or(false) { o.err("track_pair", "the root does not cut".into()); }
        if let (Some(r), Some(w)) = (t["radius"].as_f64(), t["flat_length"].as_f64()) { let _ = (r, w); }
    }
    for d in drives {
        if !engines.iter().any(|x| s(x, "name") == s(d, "engine")) { o.err("hydrostatic_drive", format!("engine '{}' names no [[engine]]", s(d, "engine"))); }
        if !pairs.iter().any(|x| s(x, "name") == s(d, "tracks")) { o.err("hydrostatic_drive", format!("tracks '{}' names no [[track_pair]]", s(d, "tracks"))); }
        units.signal(&mut o, "hydrostatic_drive", "left", &d["left"], -1.0, 1.0);
        units.signal(&mut o, "hydrostatic_drive", "right", &d["right"], -1.0, 1.0);
        if let Some(b) = d.get("brake") { units.signal(&mut o, "hydrostatic_drive", "brake", b, 0.0, 1.0); }
        if let Some(r) = d.get("range") { let key = if r.get("speed").is_some() { "speed" } else { "share" }; if key == "speed" && !newest { o.err("hydrostatic_drive", gate.why("range.speed")); } match r.get(key) { Some(sh) if r.as_object().map(|m| m.len() == 1).unwrap_or(false) => units.signal(&mut o, "hydrostatic_drive", &format!("range.{}", key), sh, 0.01, 1.0), _ => o.err("hydrostatic_drive", "range is { share = a signal 0.01..1 } or { speed = a signal 0.01..1 }, one of the two".into()) } }
    }
    if !drives.is_empty() && pairs.is_empty() { o.err("hydrostatic_drive", "a drive is on the track pair, which it needs".into()); }
    // ---- articulations: every motored axis has a steer, a roll spring is on a free one
    let steers = arr(item, "steer");
    let springs = arr(item, "roll_spring");
    let axles = arr(item, "axle");
    let bogies = arr(item, "bogie");
    let wdrives = arr(item, "wheel_drive");
    let containers = arr(item, "container");
    let gates = arr(item, "tailgate");
    let mut steered: Vec<&str> = vec![];
    for (i, st) in steers.iter().enumerate() {
        let w = format!("steer[{}]", i + 1);
        let jt = s(st, "joint");
        if !motored.iter().any(|m| m == jt) { o.err(&w, format!("joint '{}' names no motored axis of an articulation (<joint>.<axis> with hz)", jt)); }
        if steered.contains(&jt) { o.err(&w, format!("one steer a motored axis: '{}' has two", jt)); }
        steered.push(jt);
        if let Some(e) = st["engine"].as_str() { if !engines.iter().any(|x| s(x, "name") == e) { o.err(&w, format!("engine '{}' names no [[engine]]", e)); } }
        if st.get("ask").is_some() {
            if st.get("engine").is_none() { o.err(&w, "an ask needs the engine whose running it steers on".into()); }
            units.signal(&mut o, &w, "ask", &st["ask"], -1.0, 1.0);
        }
        if st["held"] == true {
            let ok = st["ask"].as_str().and_then(|a| a.strip_suffix(".value")).map(|c| ckind(c) == "axis").unwrap_or(false);
            if !ok { o.err(&w, "held only works when ask is an axis control's value".into()); }
        }
    }
    for m in &motored { if !steered.contains(&m.as_str()) { o.err("joint", format!("motored axis '{}' has no [[steer]]", m)); } }
    let mut sprung: Vec<&str> = vec![];
    for (i, sp) in springs.iter().enumerate() {
        let w = format!("roll_spring[{}]", i + 1);
        let jt = s(sp, "joint");
        if !free_axes.iter().any(|m| m == jt) { o.err(&w, format!("joint '{}' names no free axis of an articulation (<joint>.<axis> without hz)", jt)); }
        if sprung.contains(&jt) { o.err(&w, format!("one roll spring an axis: '{}' has two", jt)); }
        sprung.push(jt);
        if !bnames.contains(&s(sp, "body")) { o.err(&w, format!("body '{}' names no [[body]]", s(sp, "body"))); }
        if !axles.iter().any(|a| s(a, "name") == s(sp, "axle")) { o.err(&w, format!("axle '{}' names no [[axle]]", s(sp, "axle"))); }
        if let (Some(f), Some(t)) = (sp["from_deg"].as_f64(), sp["to_deg"].as_f64()) { if t <= f { o.err(&w, "to_deg is past from_deg".into()); } }
    }
    // ---- wheels: [wheels], [[axle]] and [[bogie]]; a machine runs on tracks or axles, and a wheel drive turns the axles
    let has_wheels = has("wheels");
    if !axles.is_empty() || has_wheels {
        if axles.is_empty() { o.warn("wheels", "[wheels] without an [[axle]]: the shared figures stand for no wheels".into()); }
        if !axles.is_empty() && !has_wheels { o.err("axle", "an [[axle]] needs [wheels]: the figures every wheel shares".into()); }
        if !pairs.is_empty() && !axles.is_empty() { o.err("axle", "tracks and axles cannot be combined: choose one way to roll".into()); }
        let w = &item["wheels"];
        if let (Some(r), rim) = (w["radius"].as_f64(), w["rim_radius"].as_f64().unwrap_or(0.3)) { if rim >= r { o.err("wheels", format!("rim_radius {} must be under radius {}: set rim_radius", rim, r)); } }
        if w["suspension_min"].as_f64().unwrap_or(0.05) > w["suspension_max"].as_f64().unwrap_or(0.35) { o.err("wheels", "suspension_min is not over suspension_max".into()); }
        if w.get("color").is_some() && item["model"].get("station_color").is_some() { o.err("wheels", "color is not beside [model] station_color".into()); }
    }
    let mut an: Vec<&str> = vec![];
    for (i, a) in axles.iter().enumerate() {
        let w = format!("axle[{}]", i + 1);
        let n = s(a, "name");
        if an.contains(&n) { o.err(&w, format!("duplicate axle name '{}'", n)); }
        an.push(n);
        match bodies.iter().find(|b| s(b, "name") == s(a, "body")) {
            None => o.err(&w, format!("body '{}' names no [[body]]", s(a, "body"))),
            Some(b) => if b.get("cut").is_some() || b["bears"] == true { o.err(&w, "an axle is never on a body that cuts or bears".into()); },
        }
    }
    let mut in_bogie: Vec<&str> = vec![];
    for (i, bg) in bogies.iter().enumerate() {
        let w = format!("bogie[{}]", i + 1);
        let names: Vec<&str> = bg["axles"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        if names.len() != 2 { o.err(&w, "a bogie names two axles, the front first".into()); continue; }
        let idx: Vec<Option<usize>> = names.iter().map(|n| axles.iter().position(|a| s(a, "name") == *n)).collect();
        if idx.iter().any(|x| x.is_none()) { o.err(&w, format!("axles {:?} name no [[axle]]", names)); continue; }
        let (a0, a1) = (idx[0].unwrap(), idx[1].unwrap());
        if a1 != a0 + 1 { o.err(&w, "a bogie's axles are neighbouring [[axle]] rows, the front one first".into()); }
        let (x, y) = (&axles[a0], &axles[a1]);
        if s(x, "body") != s(y, "body") { o.err(&w, "a bogie's axles are on one body".into()); }
        if x["y"] != y["y"] || x["track"] != y["track"] || x["mount"].as_str().unwrap_or("strut") != y["mount"].as_str().unwrap_or("strut") { o.err(&w, "a bogie's axles are alike in y, track and mount".into()); }
        if x["z"].as_f64().unwrap_or(0.0) <= y["z"].as_f64().unwrap_or(0.0) { o.err(&w, "the front axle (the greater z) comes first".into()); }
        for n in &names { if in_bogie.contains(n) { o.err(&w, format!("axle '{}' is on another bogie", n)); } in_bogie.push(n); }
    }
    if !axles.is_empty() {
        let lines = axles.iter().filter(|a| !in_bogie.contains(&s(a, "name"))).count() + bogies.len();
        let want = if item.get("tow_eye").is_some() { 0 } else { 2 }; // a towed item stands on any number of lines (a tandem, a tridem, a bogie beside a tag axle)
        if item.get("tow_eye").is_some() && lines > 1 && !latest { o.err("axle", gate.why("a towed machine on more than one axle line")); }
        if want != 0 && lines != want { o.err("axle", format!("{} need exactly {} (a lone axle counts as one, so does a bogie); this item has {}", if want == 1 { "a towed machine's wheels" } else { "wheels" }, if want == 1 { "one axle line".to_string() } else { "two axle lines".to_string() }, lines)); }
    }
    for sp in springs {
        // on the first axle line: the first axle row, or its bogie's other axle
        if let Some(first) = axles.first() {
            let f = s(first, "name"); let a = s(sp, "axle");
            let mate = bogies.iter().find(|b| b["axles"].as_array().map(|l| l.iter().any(|x| x == f)).unwrap_or(false)).and_then(|b| b["axles"].as_array()).map(|l| l.iter().any(|x| x == a)).unwrap_or(false);
            if a != f && !mate && axles.iter().any(|x| s(x, "name") == a) { o.err("roll_spring", format!("axle '{}' is not on the first axle line", a)); }
        }
    }
    for (i, d) in wdrives.iter().enumerate() {
        let w = format!("wheel_drive[{}]", i + 1);
        if !drives.is_empty() { o.err(&w, "a wheel drive is never beside a hydrostatic drive".into()); }
        match engines.iter().find(|x| s(x, "name") == s(d, "engine")) {
            None => o.err(&w, format!("engine '{}' names no [[engine]]", s(d, "engine"))),
            Some(e) => {
                if e.get("governor").is_some() { o.err(&w, "an engine under a wheel drive cannot have a governor (its revs follow the gearing)".into()); }
                if let Some(sr) = d["stall_rpm"].as_f64() { let (a, b) = (e["idle_rpm"].as_f64().unwrap_or(900.0), e["rated_rpm"].as_f64().unwrap_or(2200.0)); if sr != 0.0 && !(a..=b).contains(&sr) { o.err(&w, "stall_rpm must be 0 or lie between the engine's idle_rpm and rated_rpm".into()); } }
            }
        }
        let names: Vec<&str> = d["axles"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        if names.is_empty() { o.err(&w, "axles names the axles it drives".into()); }
        let idx: Vec<usize> = names.iter().filter_map(|n| axles.iter().position(|a| s(a, "name") == *n)).collect();
        if idx.len() != names.len() { o.err(&w, "axles names an [[axle]] that does not exist".into()); }
        else if idx.windows(2).any(|p| p[1] != p[0] + 1) { o.err(&w, "the driven axles come one after another in the file's order, every one on one shaft".into()); }
        for k in ["throttle"] { units.signal(&mut o, &w, k, &d[k], -1.0, 1.0); }
        for (k, lo) in [("brake", 0.0), ("park", 0.0)] { if let Some(v) = d.get(k) { units.signal(&mut o, &w, k, v, lo, 1.0); } }
        for (k, lo, hi, neg) in [("gear_ratios", 0.01, 100.0, false), ("reverse_ratios", -100.0, -0.01, true)] {
            if let Some(g) = d.get(k) { let v = nums(g); if v.is_empty() || v.len() > 9 || v.iter().any(|x| *x < lo || *x > hi || (neg && *x >= 0.0)) { o.err(&w, format!("{} is 1 to 9 numbers from {} to {}", k, lo, hi)); } }
        }
    }
    // road drive: the first axle steers, the axles after it are driven, and together they lead the machine's wheel order
    let roads = arr(item, "road_drive");
    for (i, d) in roads.iter().enumerate() {
        let w = format!("road_drive[{}]", i + 1);
        if !drives.is_empty() || !wdrives.is_empty() { o.err(&w, "a machine has one drive: a road drive is never beside a hydrostatic drive or a wheel drive".into()); }
        if !engines.iter().any(|x| s(x, "name") == s(d, "engine")) { o.err(&w, format!("engine '{}' names no [[engine]]", s(d, "engine"))); }
        let names: Vec<&str> = d["axles"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        let order: Vec<&str> = bodies.iter().flat_map(|b| axles.iter().filter(move |a| s(a, "body") == s(b, "name")).map(|a| s(a, "name"))).collect();
        if names.len() < 2 { o.err(&w, "axles names two or more axles: the steered one first, then the driven ones".into()); }
        else if names.iter().any(|n| !axles.iter().any(|a| s(a, "name") == *n)) { o.err(&w, "axles names an [[axle]] that does not exist".into()); }
        else if order.len() < names.len() || order[..names.len()] != names[..] { o.err(&w, format!("the road drive's axles must come first among the machine's wheels, in this order (bodies as listed, each body's axles as listed); expected {}", order.iter().take(names.len()).cloned().collect::<Vec<_>>().join(", "))); }
        units.signal(&mut o, &w, "throttle", &d["throttle"], -1.0, 1.0);
        for (k, lo) in [("brake", 0.0), ("park", 0.0)] { if let Some(v) = d.get(k) { units.signal(&mut o, &w, k, v, lo, 1.0); } }
        if let Some(v) = d.get("steer") { units.signal(&mut o, &w, "steer", v, -1.0, 1.0); }
        if d.get("range_box").is_some() {
            if !newest { o.err(&w, gate.why("range_box")); }
            if d["range_box"] == true && selects.is_empty() { o.err(&w, "a range box is worked by the item's select: it needs a select control".into()); }
        }
        for (k, lo, hi, neg) in [("gear_ratios", 0.01, 100.0, false), ("reverse_ratios", -100.0, -0.01, true)] {
            if let Some(g) = d.get(k) { let v = nums(g); if v.is_empty() || v.len() > 9 || v.iter().any(|x| *x < lo || *x > hi || (neg && *x >= 0.0)) { o.err(&w, format!("{} is 1 to 9 numbers from {} to {}", k, lo, hi)); } }
        }
        if let Some(tc) = d.get("torque_curve") { let v = nums(tc); if v.len() != 3 || v.iter().any(|x| !(0.0..=2.0).contains(x)) { o.err(&w, "torque_curve is three numbers, each 0 to 2".into()); } }
    }
    if !axles.is_empty() && wdrives.is_empty() && roads.is_empty() && !seats.is_empty() { o.err("axle", "a seat on axles needs a [[wheel_drive]] or a [[road_drive]]".into()); }
    // ---- container and tailgate: a bed's load
    for (i, c) in containers.iter().enumerate() {
        let w = format!("container[{}]", i + 1);
        let body = bodies.iter().find(|b| s(b, "name") == s(c, "body"));
        match body {
            None => o.err(&w, format!("body '{}' names no [[body]]", s(c, "body"))),
            Some(b) => {
                let hoppers = arr(b, "shape").iter().filter(|x| x.get("hopper").is_some()).count();
                if c.get("box").is_some() {
                    if hoppers != 0 { o.err(&w, "a container with a box has no hopper shape on its body".into()); }
                    for k in ["crown", "load_rise"] { if c.get(k).is_some() { o.err(&w, format!("a container with a box states no {}", k)); } }
                } else if let Some(h) = c.get("hopper") {
                    // its own hopper: the body hopper shape's figures less `thickness`; the plates it rests on are boxes of the body
                    if !newest { o.err(&w, gate.why("a container's own hopper")); }
                    if hoppers != 0 { o.err(&w, "a container with its own hopper has no hopper shape on its body".into()); }
                    for k in ["crown", "load_rise"] { if c.get(k).map_or(false, |v| v.as_f64() != Some(0.0)) { o.err(&w, format!("a container with its own hopper states {} 0 or none", k)); } }
                    let g = |k: &str| h[k].as_f64();
                    let rng = |k: &str, lo: f64, hi: f64| g(k).map(|x| x >= lo && x <= hi).unwrap_or(false);
                    let ok = ["floor_half_width", "rail_half_width"].iter().all(|k| rng(k, 0.05, 10.0)) && ["floor_y", "knee_y", "rail_y", "front_z", "chute_z", "lip_z"].iter().all(|k| rng(k, -20.0, 20.0))
                        && rng("lip_rise", 0.0, 5.0) && rng("front_lean_deg", -75.0, 75.0) && h.as_object().map(|m| m.len() == 10).unwrap_or(false);
                    if !ok { o.err(&w, "hopper is { floor_half_width, rail_half_width (0.05..10), floor_y, knee_y, rail_y, front_z, chute_z, lip_z (-20..20), lip_rise (0..5), front_lean_deg (-75..75) }, all ten required and nothing else".into()); }
                    else {
                        if g("floor_half_width").unwrap() > g("rail_half_width").unwrap() { o.err(&w, "a hopper's floor is the narrower: floor_half_width is at most rail_half_width".into()); }
                        if !(g("floor_y").unwrap() < g("knee_y").unwrap() && g("knee_y").unwrap() < g("rail_y").unwrap()) { o.err(&w, "a hopper's floor_y, knee_y and rail_y each stand over the one before".into()); }
                        let (f, ch, l) = (g("front_z").unwrap(), g("chute_z").unwrap(), g("lip_z").unwrap());
                        if !((f > ch && ch > l) || (f < ch && ch < l)) { o.err(&w, "chute_z lies between front_z and lip_z, the two ends running either way along z".into()); }
                    }
                } else {
                    if hoppers != 1 { o.err(&w, "the container's body has exactly one hopper shape".into()); }
                    for k in ["crown", "load_rise"] { if c.get(k).is_none() { o.err(&w, format!("{} is required with a hopper", k)); } }
                }
            }
        }
        if c.get("hopper").is_some() && c.get("box").is_some() { o.err(&w, "a container's own hopper is not beside its box".into()); }
        if let Some(m) = c.get("mouth") {
            if !newest { o.err(&w, gate.why("a container's mouth")); }
            let half = nums(&m["half"]);
            let ok = nums(&m["at"]).len() == 3 && half.len() == 2 && half.iter().all(|x| (0.15..=10.0).contains(x)) && m["draw_lps"].as_f64().map(|x| (1.0..=5000.0).contains(&x)).unwrap_or(false) && m["into"].is_string() && m.as_object().map(|o| o.len() == 4).unwrap_or(false);
            if !ok { o.err(&w, "mouth is { at [x, y, z], half [x, z] (0.15..10 m each), draw_lps (1..5000), into }, all four required and nothing else".into()); }
            else if !arr(item, "intake").iter().any(|x| s(x, "name") == s(m, "into")) { o.err(&w, format!("mouth drains into '{}', which names no [[intake]]", s(m, "into"))); }
            if c.get("tip").is_some() || c.get("gate").is_some() { o.err(&w, "a container with a mouth never pours over its lip: it has no tip and no gate".into()); }
        }
        if let Some(bx) = c.get("box") {
            if !newest { o.err(&w, gate.why("a container's box")); }
            let g = |k: &str| bx[k].as_f64();
            let ok = ["half_width", "floor_y", "top_y", "front_z", "rear_z"].iter().all(|k| g(k).is_some()) && bx.as_object().map(|m| m.len() == 5).unwrap_or(false);
            if !ok { o.err(&w, "box is { half_width, floor_y, top_y, front_z, rear_z }, all five required and nothing else".into()); }
            else {
                let (hw, fy, ty, fz, rz) = (g("half_width").unwrap(), g("floor_y").unwrap(), g("top_y").unwrap(), g("front_z").unwrap(), g("rear_z").unwrap());
                if hw < 0.05 || ty - fy < 0.05 || fz - rz < 0.05 { o.err(&w, "a box's width, height and length each run at least 0.05 m: half_width, top_y over floor_y, front_z over rear_z".into()); }
            }
        }
        if let Some(gt) = c.get("gate") {
            if !newest { o.err(&w, gate.why("a container's gate")); }
            if c.get("tip").is_none() { o.err(&w, "a gate needs the container's tip hinge".into()); }
            if !gates.is_empty() { o.err(&w, "a container has a gate or a [[tailgate]], not both".into()); }
            let (latch, open) = (gt["latch_deg"].as_f64(), gt["open_deg"].as_f64());
            match (gt["joint"].as_str(), latch, open) {
                (Some(jn), Some(la), Some(op)) if (0.1..=90.0).contains(&la) && (0.1..=90.0).contains(&op) => {
                    match joints.iter().find(|j| s(j, "name") == jn) {
                        Some(j) if s(j, "kind") == "hinge" => {
                            if s(j, "parent") != s(c, "body") { o.err(&w, "the gate's hinge hangs from the container's body".into()); }
                            if rams.iter().any(|r| s(r, "joint") == jn) { o.err(&w, "no ram goes on a gate's hinge".into()); }
                            let (lo, hi) = (j["min_deg"].as_f64().unwrap_or(0.0), j["max_deg"].as_f64().unwrap_or(0.0));
                            if op >= hi - lo { o.err(&w, "open_deg is under the gate hinge's travel from min_deg to max_deg, or the lip would never pour".into()); }
                            if let Some(tj) = c["tip"].as_str().and_then(|t| joints.iter().find(|x| s(x, "name") == t)) {
                                if la >= tj["max_deg"].as_f64().unwrap_or(0.0) { o.err(&w, "latch_deg stands under the tip hinge's max_deg, or the gate would never unlatch".into()); }
                            }
                        }
                        _ => o.err(&w, format!("the gate's joint '{}' names no hinge", jn)),
                    }
                }
                _ => o.err(&w, "gate is { joint = a hinge's name, latch_deg, open_deg }, the two angles 0.1 to 90 degrees, all required".into()),
            }
        }
        if let Some(t) = c["tip"].as_str() {
            match joints.iter().find(|j| s(j, "name") == t) {
                Some(j) if s(j, "kind") == "hinge" => if s(j, "child") != s(c, "body") { o.err(&w, "the tip hinge's child must be the container's body".into()); },
                _ => o.err(&w, format!("tip '{}' names no hinge", t)),
            }
        }
    }
    for g in gates {
        let w = "tailgate";
        let Some(c) = containers.iter().find(|c| s(c, "name") == s(g, "container")) else { o.err(w, format!("container '{}' names no [[container]]", s(g, "container"))); continue };
        let b = bodies.iter().find(|b| s(b, "name") == s(c, "body"));
        if c.get("box").is_some() { o.err(w, "a [[tailgate]] goes on a container with a hopper, never on a box".into()); }
        if let Some(b) = b {
            if b.get("cut").is_none() && b["bears"] != true { o.err(w, "the container's body has to bear or cut, because the gate rebuilds its plates as it swings".into()); }
            if b.get("center_of_mass").is_some() { o.err(w, "the container's body states no center_of_mass".into()); }
            if b.get("inertia").is_some() && b["inertia"] != "shapes" { o.err(w, "the container's body may set inertia only to \"shapes\" (or leave it out)".into()); }
            if b["grains"] != true { o.err(w, "the container's body meets the grains whole: set grains = true on the body".into()); }
        }
        if let Some(t) = c["tip"].as_str() {
            match joints.iter().find(|j| s(j, "name") == t) {
                Some(j) => { if nums(&j["axis"]) != [-1.0, 0.0, 0.0] { o.err(w, "the container's tip hinge turns about -x, [-1, 0, 0]".into()); }
                             if let Some(bd) = b { if nums(&bd["origin"]) != nums(&j["at"]) { o.err(w, "the container's body origin is the tip hinge's at".into()); } }
                             if !(g["chain_anchor"]["body"].as_str() == Some(s(j, "parent"))) { o.err(w, "chain_anchor's body is the tip hinge's other body".into()); } }
                None => {}
            }
        } else { o.err(w, "the container needs a tip hinge for a tailgate".into()); }
        if nums(&g["chain_eye"]).first().map(|x| *x <= 0.0).unwrap_or(true) { o.err(w, "chain_eye's x is over 0".into()); }
        if nums(&g["chain_anchor"]["at"]).first().map(|x| *x <= 0.0).unwrap_or(true) { o.err(w, "chain_anchor's at has x over 0".into()); }
        if let Some(p) = g["part"].as_str() { if !has_model { o.err(w, "a part needs [model]".into()); } else if !part_known(p) { o.err(w, format!("part '{}' names no part of the model", p)); } }
    }
    for (i, r) in rams.iter().enumerate() {
        let w = format!("ram[{}]", i + 1);
        if let Some(l) = r.get("load") {
            let ok = l["container"].as_str().map(|c| containers.iter().any(|x| s(x, "name") == c)).unwrap_or(false) && l["reach"].as_f64().map(|x| (0.01..=20.0).contains(&x)).unwrap_or(false);
            if !ok { o.err(&w, "load is { container = a [[container]]'s name, reach = 0.01..20 }".into()); }
        }
        if let Some(rv) = r.get("revs") {
            let ok = ["rise", "strain"].iter().all(|k| rv[*k].as_f64().map(|x| (0.0..=1.0).contains(&x)).unwrap_or(false));
            if !ok { o.err(&w, "revs is { rise, strain }, each 0..1".into()); }
            if r.get("pump").is_none() || wdrives.is_empty() { o.err(&w, "revs needs a pump and a wheel drive".into()); }
        }
    }
    for v in arr(item, "bed_voice") {
        match containers.iter().find(|c| s(c, "name") == s(v, "container")) {
            None => o.err("bed_voice", format!("container '{}' names no [[container]]", s(v, "container"))),
            Some(c) => if !c["tip"].as_str().map(|t| rams.iter().any(|r| s(r, "joint") == t)).unwrap_or(false) { o.err("bed_voice", "the container tips on a ram's hinge".into()); },
        }
    }
    for v in arr(item, "jolt_voice") {
        let names: Vec<&str> = v["bodies"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        if names.is_empty() || names.len() > 4 || names.iter().any(|n| !bnames.contains(n)) { o.err("jolt_voice", "bodies is 1 to 4 names of bodies".into()); }
        if has("klonk") { o.err("jolt_voice", "[[jolt_voice]] and [[klonk]] exclude each other".into()); }
    }
    for (t, m) in [("warning_light", "[warning_light]"), ("tell_tale", "[[tell_tale]]")] { if has(t) && !has_model { o.err(t, format!("{} needs [model]", m)); } }
    for t in arr(item, "tell_tale") { if let Some(p) = t["part"].as_str() { if !ctx.parts.is_empty() && !part_names.iter().any(|n| n.starts_with(p)) { o.err("tell_tale", format!("part '{}' must begin some part's name", p)); } } }
    // ---- the excavator drop: planes, the S70 coupler, hoses, hinges that turn, the pump's shared power
    {
        let planes = arr(item, "plane");
        let parent_joint = |b: &str| joints.iter().find(|j| s(j, "child") == b);
        for (i, pl) in planes.iter().enumerate() {
            let w = format!("plane[{}]", i + 1);
            let (par, chi) = (s(pl, "parent"), s(pl, "child"));
            if !bnames.contains(&par) || !bnames.contains(&chi) { o.err(&w, "parent and child name [[body]] rows".into()); continue; }
            if par == chi { o.err(&w, "a plane holds a child in another body's plane: parent and child are two different bodies".into()); continue; }
            if planes.iter().take(i).any(|q| s(q, "parent") == par && s(q, "child") == chi) { o.err(&w, "one plane a pair of bodies".into()); }
            let nn = len3(&pl["normal"]); if nn < 1e-9 { o.err(&w, "normal is not zero".into()); continue; }
            // every joint from the child up to the parent is a hinge about the normal
            let mut cur = chi; let mut hops = 0; let mut reached = false;
            while hops < 64 { hops += 1; let Some(j) = parent_joint(cur) else { break }; 
                if s(j, "kind") != "hinge" { o.err(&w, format!("joint '{}' between the child and the parent is not a hinge: a plane would lock it", s(j, "name"))); }
                else { let (ax, nm) = (nums(&j["axis"]), nums(&pl["normal"])); if ax.len() == 3 && nm.len() == 3 { let al = len3(&j["axis"]); let c = (ax[0] * nm[0] + ax[1] * nm[1] + ax[2] * nm[2]).abs() / (al * nn); if c < (0.1f64).to_radians().cos() { o.err(&w, format!("hinge '{}' between the child and the parent does not lie along the plane's normal within 0.1 degree", s(j, "name"))); } } }
                cur = s(j, "parent"); if cur == par { reached = true; break; } }
            if !reached { o.err(&w, "the child hangs from the parent through hinges alone: no chain of joints from the child reaches the parent".into()); }
        }
        if planes.len() > 4 { o.err("plane", "at most 4 planes".into()); }
        if let Some(c) = item.get("coupler") {
            let cb = s(c, "body");
            if seats.is_empty() { o.err("coupler", "a coupler needs a seat: its lock is the seat's Attachment".into()); }
            if item.get("hitch").is_some() { o.err("coupler", "a machine has a [[hitch]] or a [coupler], not both".into()); }
            match bodies.iter().find(|b| s(b, "name") == cb) {
                None => o.err("coupler", format!("body '{}' names no [[body]]", cb)),
                Some(b) => {
                    if b.get("cut").is_some() { o.err("coupler", "the coupler body does not cut".into()); }
                    match joints.iter().find(|j| s(j, "child") == cb) {
                        Some(j) => {
                            if s(j, "kind") != "hinge" || nums(&j["axis"]) != [1.0, 0.0, 0.0] { o.err("coupler", format!("the coupler's hinge '{}' turns about the item's +x, [1, 0, 0]", s(j, "name"))); }
                            if let (Some(org), at) = (b.get("origin"), &j["at"]) { if nums(org) != nums(at) { o.err("coupler", "the coupler body's origin is its hinge's at".into()); } }
                            match rams.iter().find(|r| s(r, "name") == s(c, "ram")) {
                                None => o.err("coupler", format!("ram '{}' names no [[ram]]", s(c, "ram"))),
                                Some(r) => {
                                    if s(r, "joint") != s(j, "name") { o.err("coupler", "the coupler's ram is on the coupler's hinge".into()); }
                                    for k in ["hung_reach", "brake"] { if r.get(k).is_some() { o.err("coupler", format!("the coupler's ram takes no {}", k)); } }
                                    if j["turns"] == true { o.err("coupler", "the coupler's hinge does not turn".into()); }
                                }
                            }
                        }
                        None => o.err("coupler", "the coupler body is the child of one hinge".into()),
                    }
                }
            }
            if let Some(m) = c["meets"].as_array() { if m.len() > 2 || m.iter().any(|x| !x.as_str().map(|n| bnames.contains(&n)).unwrap_or(false)) { o.err("coupler", "meets is up to two names of bodies".into()); } }
            if let Some(wp) = c["wedge"].as_str() { if !has_model { o.err("coupler", "wedge needs [model]".into()); } else if !part_known(wp) { o.err("coupler", format!("wedge part '{}' names no part of the model", wp)); } }
        }
        // hoses: drawn only, over the model
        let hoses = arr(item, "hose");
        if !hoses.is_empty() || item.get("hose_look").is_some() { if !has_model { o.err("hose", "[[hose]] and [hose_look] need [model]".into()); } }
        let mut total = 0.0;
        for (i, h) in hoses.iter().enumerate() {
            let w = format!("hose[{}]", i + 1);
            for k in ["from", "to"] { if let Some(p) = h[k].as_str() { if !part_known(p) { o.err(&w, format!("{} part '{}' names no part of the model", k, p)); } } }
            for k in ["out", "to_out"] { if len3(&h[k]) < 1e-9 { o.err(&w, format!("{} is a direction, not zero", k)); } }
            if let Some(r) = h["radius"].as_f64() { if r != 0.0 && !(0.005..=0.1).contains(&r) { o.err(&w, "radius is 0 or 0.005 to 0.1".into()); } }
            if h.get("guard_color").is_some() && h["guard"] != true { o.err(&w, "guard_color is only with guard = true".into()); }
            total += h["length"].as_f64().unwrap_or(0.0);
        }
        if total > 64.0 { o.err("hose", format!("the hoses' lengths together are {:.1} m: at most 64", total)); }
        if let Some(hl) = item.get("hose_look") { if let Some(p) = hl["pitch"].as_f64() { if p != 0.0 && !(0.02..=0.5).contains(&p) { o.err("hose_look", "pitch is 0 or 0.02 to 0.5".into()); } } }
        // model: parts left out by name
        if let Some(l) = item["model"]["leave_out_named"].as_array() { for n in l { if let Some(n) = n.as_str() { if !part_known(n) { o.err("model", format!("leave_out_named '{}' names no part of the model", n)); } } } }
        // pumps and rams
        for p in pumps { if p.get("relief_load").is_some() && p.get("drive").is_none() { o.err("pump", "relief_load needs drive".into()); } if p.get("swash_s").is_some() && p.get("power").is_none() { o.err("pump", "swash_s needs power".into()); }
            if let Some(d) = p["drive"].as_str() { if !arr(item, "hydrostatic_drive").iter().any(|x| s(x, "name") == d) { o.err("pump", format!("drive '{}' names no [[hydrostatic_drive]]", d)); } } }
        for (i, r) in rams.iter().enumerate() {
            let w = format!("ram[{}]", i + 1);
            let pump = pumps.iter().find(|p| s(p, "name") == s(r, "pump"));
            let turns = joints.iter().any(|j| s(j, "name") == s(r, "joint") && j["turns"] == true);
            if r["own_flow"] == true && !pump.map(|p| p.get("power").is_some()).unwrap_or(false) { o.err(&w, "own_flow needs a pump that states power".into()); }
            if r.get("rise_s").is_some() && pump.is_none() { o.err(&w, "rise_s needs pump".into()); }
            if r.get("grip_hold_deg").is_some() {
                if pump.is_none() { o.err(&w, "grip_hold_deg needs pump".into()); }
                if r.get("brake").is_some() || r.get("float_carry").is_some() || r.get("float_relief").is_some() || r.get("float_damping").is_some() { o.err(&w, "grip_hold_deg is not with brake or a float key".into()); }
                if turns { o.err(&w, "grip_hold_deg is not on a hinge that turns".into()); }
            }
            if r.get("brake").is_some() && r.get("grip_hold_deg").is_none() && !joints.iter().any(|j| s(j, "name") == s(r, "joint") && s(j, "kind") == "hinge") { o.err(&w, "brake is on a hinge".into()); }
            if turns { for k in ["float_carry", "float_damping"] { if r.get(k).is_some() { o.err(&w, format!("{} is not on a hinge that turns: it has no stop to carry it to", k)); } } }
        }
        // bodies: meets, tool_coat
        for (i, b) in bodies.iter().enumerate() {
            let w = format!("body[{}]", i + 1);
            if let Some(m) = b["meets"].as_array() { for n in m { match n.as_str().and_then(|n| bnames.iter().position(|x| *x == n)) { None => o.err(&w, "meets names bodies of the machine".into()), Some(k) if k >= i => o.err(&w, "meets names bodies written before this one".into()), Some(k) => if joints.iter().any(|j| (s(j, "parent") == s(b, "name") && s(j, "child") == bnames[k]) || (s(j, "child") == s(b, "name") && s(j, "parent") == bnames[k])) { o.err(&w, "meets is not a body it shares a joint with".into()); } } } }
            if b["tool_coat"] == true && (b.get("part").is_none() || b.get("cut").is_some()) { o.err(&w, "tool_coat is only on a body with a part, and not with cut".into()); }
            if b.get("cut").is_none() { for sh in b["shape"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) { for k in ["sharpness", "bevel", "cut_margin"] { if sh.get(k).is_some() { o.err(&w, format!("{} is on a cutting body's box", k)); } } } }
        }
    }
    // ---- grade hold
    for h in holds {
        if !has_step && h.get("servo").is_none() { o.err("grade_hold", "a grade hold needs a step script: the hold measures, the script moves the rams".into()); }
        let couplered = item.get("coupler").is_some();
        let pinned = h["edge"] == "pinned";
        if !(pinned && h.get("body").is_none()) && !bnames.contains(&s(h, "body")) { o.err("grade_hold", format!("body '{}' names no [[body]]", s(h, "body"))); }
        if pinned && item.get("bracket").is_none() && !couplered { o.err("grade_hold", "edge = \"pinned\" holds the edge of what a [bracket] or a [coupler] carries: this item has neither".into()); }
        if let Some(sv) = h.get("servo") {
            if !pinned { o.err("grade_hold", "a servo needs edge = \"pinned\"".into()); }
            if h["tilt_lock"] == true { o.err("grade_hold", "tilt_lock cannot be used with a servo: a servo does not level across the slope".into()); }
            for k in ["drives", "slows"] { if !rams.iter().any(|r| s(r, "name") == s(sv, k)) { o.err("grade_hold", format!("servo {} '{}' names no [[ram]]", k, s(sv, k))); } }
            if s(sv, "drives") == s(sv, "slows") { o.err("grade_hold", "a servo drives one ram and slows another".into()); }
            if couplered {
                // the excavator's servo: the boom is driven, the bucket ram keeps the tool's attitude, the arm and the swing are slowed
                match sv.get("keeps").and_then(|k| k.as_str()) { None => o.err("grade_hold", "a servo on a [coupler] needs keeps: the bucket ram that keeps the tool's attitude".into()), Some(k) => { if !rams.iter().any(|r| s(r, "name") == k) { o.err("grade_hold", format!("servo keeps '{}' names no [[ram]]", k)); } else if k == s(sv, "drives") || k == s(sv, "slows") { o.err("grade_hold", "a servo's drives, keeps and slows are three different rams".into()); } } }
                if let Some(w) = sv.get("swing").and_then(|k| k.as_str()) { if !rams.iter().any(|r| s(r, "name") == w) { o.err("grade_hold", format!("servo swing '{}' names no [[ram]]", w)); } }
            } else {
                for k in ["keeps", "swing"] { if sv.get(k).is_some() { o.err("grade_hold", format!("servo {} belongs to a [coupler]'s excavator servo", k)); } }
            }
        }
        if !engines.iter().any(|x| s(x, "name") == s(h, "engine")) { o.err("grade_hold", format!("engine '{}' names no [[engine]]", s(h, "engine"))); }
        let e = &h["edge"];
        let ok = pinned || e["body"].as_str().map(|b| bnames.contains(&b)).unwrap_or(false) && (nums(&e["across"]) == [1.0, 0.0, 0.0] || nums(&e["across"]) == [-1.0, 0.0, 0.0]) && e["width"].as_f64().map(|x| (0.1..=20.0).contains(&x)).unwrap_or(false);
        if !ok { o.err("grade_hold", "edge needs a body, across (x or -x) and a width of 0.1..20".into()); }
        if let Some(r) = h["releases"].as_str() { if ckind(r) != "toggle" { o.err("grade_hold", format!("releases = '{}' names no toggle control", r)); } }
    }
    // ---- the bracket (a loader's attachment mount) and hooks (an attachment), and the bucket an attachment can be
    if let Some(b) = item.get("bracket") {
        if seats.is_empty() { o.err("bracket", "a bracket needs a seat: its lock switch and levers are the seat's".into()); }
        if hooked { o.err("bracket", "an item is a bracket or an attachment, not both".into()); }
        if item.get("coupler").is_some() { o.err("bracket", "a machine has a [bracket] or a [coupler], not both".into()); }
        if !bnames.contains(&s(b, "body")) { o.err("bracket", format!("body '{}' names no [[body]]", s(b, "body"))); }
        match rams.iter().find(|r| s(r, "name") == s(b, "curl")) {
            None => o.err("bracket", format!("curl '{}' names no [[ram]]", s(b, "curl"))),
            Some(r) => { let jn = s(r, "joint").split('.').next().unwrap_or(""); if joints.iter().find(|j| s(j, "name") == jn).map(|j| s(j, "child")) != Some(s(b, "body")) { o.err("bracket", "the curl ram turns the joint whose child is the bracket's body".into()); } }
        }
        let rel = &b["release"];
        match joints.iter().find(|j| s(j, "name") == s(rel, "joint")) {
            Some(j) if s(j, "kind") == "hinge" => {
                let hmin = j["min_deg"].as_f64().unwrap_or(0.0);
                if rel["min_deg"].as_f64().map(|x| !(-175.0..=175.0).contains(&x) || x >= hmin).unwrap_or(true) { o.err("bracket", format!("release.min_deg is -175 to 175 and under the hinge's min_deg ({})", hmin)); }
                if let Some(f) = rel.get("float_min_deg") { if f.as_f64().map(|x| !(-175.0..=175.0).contains(&x) || x > hmin).unwrap_or(true) { o.err("bracket", format!("release.float_min_deg is -175 to 175 and not over the hinge's min_deg ({})", hmin)); } }
            }
            _ => o.err("bracket", "release.joint names a hinge: the one that lowers the arm".into()),
        }
        units.signal(&mut o, "bracket", "lock", &b["lock"], 0.0, 1.0);
        if let Some(sl) = b.get("slew") { units.signal(&mut o, "bracket", "slew", sl, -1.0, 1.0); }
        if b["keep_reach"].as_f64().unwrap_or(8.0) < b["ask_reach"].as_f64().unwrap_or(4.0) { o.err("bracket", "keep_reach is at least ask_reach".into()); }
        const TAKES: [&str; 8] = ["bucket", "large_bucket", "loader_planing_bucket", "loader_rock_bucket", "plow", "flipper", "forks", "jib"];
        let takes: Vec<&str> = b["takes"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        for (i, t) in takes.iter().enumerate() { if !TAKES.contains(t) { o.err("bracket", format!("takes '{}' is none of {}", t, TAKES.join(", "))); } if takes[..i].contains(t) { o.err("bracket", format!("takes lists '{}' twice", t)); } }
        if let Some(st) = b["start"].as_str() { if !takes.contains(&st) { o.err("bracket", format!("start '{}' is one of takes", st)); } }
    }
    // An attachment or a coupler's tool. The newest build lets it have several bodies on joints, rams the carrier's pump feeds, controls and scripts of its
    // own and a [catch]; the older one keeps it one body with a model, a bucket and recovery points.
    let (attach_tables, attach_words): (&[&str], &str) = if newest {
        (&["name", "body", "joint", "ram", "control", "scripts", "model", "bucket", "catch", "recovery"], "name, [[body]], [[joint]], [[ram]], [[control]], [scripts], [model], [bucket], [catch] and [[recovery]]")
    } else { (&["name", "body", "model", "bucket", "recovery"], "name, one [[body]], [model], [bucket] and [[recovery]]") };
    if hooked {
        let own = if item.get("hooks").is_some() { "hooks" } else { "s_pins" };
        for t in top.keys() { if t != own && !attach_tables.contains(&t.as_str()) { o.err(own, format!("{} has no [{}]: beside [{}] an item has only {}", if own == "hooks" { "an attachment" } else { "a coupler tool" }, t, own, attach_words)); } }
        if !newest && bodies.len() != 1 { o.err(own, format!("{} is one body; this has {}", if own == "hooks" { "an attachment" } else { "a coupler tool" }, bodies.len())); }
        if newest {
            // its parts on joints are worked by the carrier's seat and pump: the carrier's pump feeds its rams, and a select and a cab script are a seat's
            for (i, r) in arr(item, "ram").iter().enumerate() { if r.get("pump").is_some() { o.err(&format!("ram[{}]", i + 1), "an attachment's rams name no pump: the carrier's pump feeds them".into()); } }
            if controls.iter().any(|c| s(c, "kind") == "select") { o.err("control", "an attachment has no select: the speed range is a seat's".into()); }
            if scripts.get("cab").is_some() { o.err("scripts", "an attachment has no cab script: it is a seat's".into()); }
        }
    }
    if let Some(ct) = item.get("catch") {
        if !hooked { o.err("catch", "[catch] belongs to a claw on an attachment or a coupler's tool: it needs [hooks] or [s_pins]".into()); }
        let on = s(ct, "on");
        if !bnames.contains(&on) { o.err("catch", format!("on '{}' names no [[body]]", on)); }
        let jaws: Vec<&str> = ct["jaws"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        if jaws.len() != 2 { o.err("catch", "jaws is two bodies' names".into()); }
        else {
            if jaws[0] == jaws[1] { o.err("catch", "jaws are two different bodies".into()); }
            for j in &jaws {
                if !bnames.contains(j) { o.err("catch", format!("jaw '{}' names no [[body]]", j)); continue; }
                if *j == on { o.err("catch", format!("jaw '{}' is the body 'on': a jaw hangs on it", j)); continue; }
                // each jaw hangs on `on` by a hinge a ram works (the game reads the claw off these rows)
                match joints.iter().find(|x| s(x, "child") == *j) {
                    None => o.warn("catch", format!("jaw '{}' has no [[joint]]: it hangs on '{}' by a hinge", j, on)),
                    Some(x) => {
                        if s(x, "parent") != on { o.warn("catch", format!("jaw '{}' hangs on '{}', not on '{}'", j, s(x, "parent"), on)); }
                        if s(x, "kind") != "hinge" { o.warn("catch", format!("jaw '{}' hangs on a {}: the game reads a hinge between its stops", j, s(x, "kind"))); }
                        else if !arr(item, "ram").iter().any(|r| s(r, "joint") == s(x, "name")) { o.warn("catch", format!("jaw '{}' has no [[ram]] on joint '{}': a ram works each jaw's hinge", j, s(x, "name"))); }
                    }
                }
            }
        }
    }
    if item.get("catch").is_some() { for m in crate::claw::catch_warnings(item) { o.warn("catch", m); } }
    if let Some(sp) = item.get("s_pins") {
        if item.get("hooks").is_some() { o.err("s_pins", "an item is a bracket's attachment ([hooks]) or a coupler's tool ([s_pins]), not both".into()); }
        if !newest && item.get("bucket").is_none() { o.err("s_pins", "a coupler tool must have [bucket]: the coupler has no circuits for a breaker or a claw".into()); }
        match sp["pins"].as_array() {
            Some(p) if p.len() == 2 && p.iter().all(|q| nums(q).len() == 3 && nums(q)[0] == 0.0) => { let (a, b) = (nums(&p[0]), nums(&p[1])); let d = ((a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt(); if (d - 0.678).abs() > 0.005 { o.err("s_pins", format!("the two S pins stand {:.4} m apart: the S70's pitch is 0.678 m within 5 mm", d)); } }
            _ => o.err("s_pins", "pins is two points [x, y, z], each with x = 0".into()),
        }
    }
    if let Some(bk) = item.get("bucket") {
        let _ = bk;
        if !hooked { o.err("bucket", "[bucket] belongs to an attachment: it needs [hooks] or [s_pins]".into()); }
        else if bodies.first().map(|b| b.get("cut").is_none()).unwrap_or(true) { o.err("bucket", "a bucket's one body must cut".into()); }
    }
    for v in arr(item, "ram_voice") {
        if !rams.iter().any(|r| s(r, "name") == s(v, "ram")) { o.err("ram_voice", format!("ram '{}' names no [[ram]]", s(v, "ram"))); }
        if v.get("hydraulic_raise").is_none() && v.get("hydraulic_lower").is_none() { o.err("ram_voice", "give at least one of hydraulic_raise and hydraulic_lower".into()); }
    }
    for k in arr(item, "klonk") {
        if k["pinned"] == true && item.get("bracket").is_none() { o.err("klonk", "pinned is only for an item with a [bracket]".into()); }
        if k["pinned"] != true {
            for key in ["wiggles", "wiggle_gain", "wiggle_pitch"] { if k.get(key).is_some() { o.err("klonk", format!("{} needs pinned = true", key)); } }
            // a machine with a [coupler] has the slam keys too, and a klonk with bangs has the bang keys
            for key in ["slams", "slam_gain", "slam_pitch", "slam_soft_gain", "slam_soft_hz", "hit_from", "hit_hard"] { if k.get(key).is_some() && item.get("coupler").is_none() { o.err("klonk", format!("{} needs pinned = true or a [coupler]", key)); } }
            for key in ["bang_from", "bang_hard"] { if k.get(key).is_some() && k.get("bangs").is_none() { o.err("klonk", format!("{} needs pinned = true or bangs", key)); } }
        }
    }
    // joint rests sit within the stops
    for (i, j) in joints.iter().enumerate() {
        for (k, lo, hi) in [("start_deg", "min_deg", "max_deg"), ("start", "min", "max")] {
            if let Some(x) = j[k].as_f64() { if let (Some(l), Some(h)) = (j[lo].as_f64(), j[hi].as_f64()) { if x < l || x > h { o.err(&format!("joint[{}]", i + 1), format!("{} {} is outside the stops {}..{}", k, x, l, h)); } } else if k == "start_deg" && j["turns"] == true && !(-180.0..=180.0).contains(&x) { o.err(&format!("joint[{}]", i + 1), format!("start_deg {} of a hinge that turns is within -180..180", x)); } }
        }
    }
    // an oscillating axle: tyre-mounted, no bogie's, one a machine
    { let osc: Vec<&Value> = axles.iter().filter(|a| a.get("oscillate").is_some()).collect();
      if osc.len() > 1 { o.err("axle", "one axle of a machine oscillates".into()); }
      for a in &osc {
          if a["mount"].as_str() != Some("tyre") { o.err("axle", format!("axle '{}' oscillates, which needs mount = \"tyre\"", s(a, "name"))); }
          if arr(item, "bogie").iter().any(|b| b["axles"].as_array().map(|x| x.iter().any(|n| n == &a["name"])).unwrap_or(false)) { o.err("axle", format!("axle '{}' oscillates and is a bogie's: an oscillating axle is no bogie's", s(a, "name"))); }
      } }
    for st in seats { for k in ["face_between", "tool_forward"] { if let Some(n) = st[k].as_str() { if !bnames.contains(&n) { o.err("seat", format!("{} '{}' names no [[body]]", k, n)); } } } }
    // ---- the state slots a machine's saves and other players' games carry: at most 32
    {
        let mut slots = 0usize;
        for j in joints {
            slots += match s(j, "kind") {
                "hinge" | "slider" => 1,
                "gimbal" => arr(j, "axes").iter().filter(|a| a["set"] != true).count(),
                "articulation" => 2,
                _ => 0,
            };
        }
        slots += 2 * arr(item, "bogie").len() + axles.iter().filter(|a| a.get("oscillate").is_some()).count() + arr(item, "road_drive").len() + arr(item, "value").len() + arr(item, "frame").iter().filter(|f| f.get("turn").is_some() || f.get("slide").is_some()).count();
        if slots > 32 { o.err("joint", format!("{} state slots: a machine has at most 32 (a hinge or slider one, each ram axis of a gimbal one, an articulation two, a bogie two, an oscillating axle one, a road drive one, each [[value]] one)", slots)); }
    }
    // ---- the tow eye: a towed machine, the other side of a pin hitch (it replaced the drawbar of the game's release of 2026-12-18)
    if item.get("drawbar").is_some() { o.err("drawbar", "[drawbar] is replaced by [tow_eye]: the game refuses an item with a [drawbar]. The eye, reach, draw_rate and the turn limits stay; the drawbar is a box of the frame's shape, the jack a foot body on a slider joint moved by a [[ram]] with pump = \"hand\" and asked by a control on a [[panel]], the tipping ram's pump = \"outlets\", brake_torque is [wheels]'s".into()); }
    if let Some(te) = item.get("tow_eye") {
        if !newest { o.err("tow_eye", gate.why("[tow_eye]")); }
        if !latest && te["yaw_max_deg"].as_f64().map_or(false, |y| y > 89.0) { o.err("tow_eye", gate.why("a tow eye's yaw_max_deg over 89")); }
        if !seats.is_empty() { o.err("tow_eye", "a towed machine has no [[seat]]: it is worked from its carrier's seat while it is coupled".into()); }
        if !pairs.is_empty() { o.err("tow_eye", "a towed machine has no [[track_pair]]: nothing drives it".into()); }
        if axles.is_empty() { o.err("tow_eye", "a [tow_eye] needs an axle: a towed machine stands on one axle line or more, any mix of [[axle]] and [[bogie]] rows".into()); }
        let z_of = |a: &Value| a["z"].as_f64().unwrap_or(0.0);
        if !axles.is_empty() {
            let mid = axles.iter().map(z_of).sum::<f64>() / axles.len() as f64;
            let radius = item["wheels"]["radius"].as_f64();
            if mid.abs() > 0.001 { o.err("axle", format!("a towed machine's frame origin stands on the ground under the middle of its axle line: the line's z is 0 within 1 mm (it is {:.3})", mid)); }
            if let Some(r) = radius { if axles.iter().any(|a| (a["y"].as_f64().unwrap_or(0.0) - r).abs() > 0.001) { o.err("axle", "a towed machine's hubs stand the tyres' radius up, within 1 mm".into()); } }
            for a in axles { if a["mount"].as_str() != Some("tyre") || s(a, "body") != bodies.first().map(|b| s(b, "name")).unwrap_or("") { o.err("axle", format!("axle '{}' is tyre-mounted on the frame, the first body, as a towed machine's are", s(a, "name"))); } }
        }
        if nums(&te["eye"]).get(2).map(|z| *z <= 0.0).unwrap_or(true) { o.err("tow_eye", "the eye's z is over 0".into()); }
        if let Some(jn) = te["jack"].as_str() {
            match joints.iter().find(|j| s(j, "name") == jn) {
                None => o.err("tow_eye", format!("jack '{}' names no [[joint]]", jn)),
                Some(j) => {
                    let ax = nums(&j["axis"]);
                    if s(j, "kind") != "slider" { o.err("tow_eye", format!("jack '{}' is a slider: the leg the nose stands on winds straight down", jn)); }
                    if s(j, "parent") != bodies.first().map(|b| s(b, "name")).unwrap_or("") { o.err("tow_eye", format!("jack '{}' hangs from the root, the frame", jn)); }
                    if ax.len() != 3 || ax[0].abs() > 1e-6 || (ax[1] + 1.0).abs() > 1e-6 || ax[2].abs() > 1e-6 { o.err("tow_eye", format!("jack '{}' has its axis straight down, [0, -1, 0]", jn)); }
                    if joints.iter().any(|x| s(x, "parent") == s(j, "child")) { o.err("tow_eye", format!("nothing hangs from the jack's leg '{}'", s(j, "child"))); }
                }
            }
        }
        for k in ["reach", "reach_y"] { if let Some(x) = te[k].as_f64() { if !(0.01..=2.0).contains(&x) { o.err("tow_eye", format!("{} is 0.01 to 2 m", k)); } } }
    }
    if item["wheels"].get("brake_torque").is_some() && item.get("tow_eye").is_none() { o.err("wheels", "brake_torque is only beside [tow_eye]: a driven machine's brakes are its drive's".into()); }
    // ---- the wheeled crusher's rows: panels, values, belts, intakes, shakers, the jaw, loop voices (staging)
    for t in ["panel", "value", "belt", "intake", "shaker", "jaw", "loop_voice"] { if has(t) && !newest { o.err(t, gate.why(&format!("[[{}]]", t))); } }
    // a condition is a signal that stands or does not: "<unit>.<output>" or "not <unit>.<output>"
    let cond = |o: &mut Out, w: &str, key: &str, v: &Value| match v.as_str() {
        Some(t) => { let t = t.trim(); let t = t.strip_prefix("not ").map(|r| r.trim()).unwrap_or(t); units.signal(o, w, key, &json!(t), 0.0, 1.0); }
        None => o.err(w, format!("{} is a condition: \"<unit>.<output>\" or \"not <unit>.<output>\"", key)),
    };
    let mut on_panel: HashMap<String, String> = HashMap::new();
    let mut panel_toggles = 0;
    for (pi, p) in arr(item, "panel").iter().enumerate() {
        let w = format!("panel[{}]", pi + 1);
        let pn = s(p, "name");
        if let Some(b) = p["body"].as_str() { if !bnames.contains(&b) { o.err(&w, format!("body '{}' names no [[body]]", b)); } }
        if nums(&p["at"]).len() != 3 { o.err(&w, "at is [x, y, z]".into()); }
        let cs: Vec<&str> = p["controls"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        if cs.is_empty() || cs.len() > 8 { o.err(&w, format!("[[panel]] '{}' controls names 1 to 8 controls", pn)); }
        let mut held = 0;
        for c in &cs {
            let Some(row) = controls.iter().find(|x| s(x, "name") == *c) else { o.err(&w, format!("[[panel]] '{}' controls names '{}', which is no [[control]]", pn, c)); continue };
            match s(row, "kind") {
                "select" => o.err(&w, format!("[[panel]] '{}' controls names '{}', a select: a select is a seat's", pn, c)),
                "axis" | "hold" => held += 1,
                "toggle" => panel_toggles += 1,
                _ => {}
            }
            if let Some(other) = on_panel.insert(c.to_string(), pn.to_string()) { o.err(&w, format!("[[panel]] '{}' controls names '{}', which [[panel]] '{}' works: a control is worked from one panel", pn, c, other)); }
        }
        if held > 1 { o.err(&w, format!("[[panel]] '{}' controls names more than one axis or hold: the Trailer jack keys work one held control at a panel; put another on a panel of its own", pn)); }
        if let Some(l) = p.get("lead") { cond(&mut o, &w, "lead", l); }
    }
    if panel_toggles > 24 { o.err("panel", format!("{} toggles on the panels: at most 24 together", panel_toggles)); }
    for (ci, c) in controls.iter().enumerate() {
        let w = format!("control[{}]", ci + 1);
        let cn = s(c, "name");
        let panelled = on_panel.contains_key(cn);
        if (c.get("needs").is_some() || c.get("prompts").is_some()) && !newest { o.err(&w, gate.why("needs and prompts in a control")); }
        if !panelled && (c.get("needs").is_some() || c.get("prompts").is_some()) { o.err(&w, format!("[[control]] '{}' has needs or prompts and no [[panel]] works it: they are a panel control's", cn)); }
        if let Some(n) = c.get("needs") { cond(&mut o, &w, "needs", n); }
        if let Some(ps) = c.get("prompts") {
            match ps.as_array() {
                Some(a) if (1..=8).contains(&a.len()) => for (k, pr) in a.iter().enumerate() {
                    if let Some(wh) = pr.get("when") {
                        match wh { Value::Array(l) if l.len() <= 4 && !l.is_empty() => for x in l { cond(&mut o, &w, "prompts when", x); }, _ => cond(&mut o, &w, "prompts when", wh) }
                    }
                    let line_ok = |t: &Value| t.as_str().map(|x| !x.is_empty() && x.len() <= 64 && !x.chars().any(|ch| ch.is_control())).unwrap_or(false);
                    let ok = if s(c, "kind") == "axis" { pr["text"].as_array().map(|t| t.len() == 2 && t.iter().all(|x| line_ok(x))).unwrap_or(false) } else { line_ok(&pr["text"]) };
                    if !ok { o.err(&w, format!("[[control]] '{}' prompts[{}] text must be {}", cn, k, if s(c, "kind") == "axis" { "an array of two lines, an axis's in its ends' order, each 1 to 64 bytes with no control character" } else { "one line of 1 to 64 bytes with no control character" })); }
                },
                _ => o.err(&w, format!("[[control]] '{}' prompts is 1 to 8 {{ when, text }} tables", cn)),
            }
        }
    }
    for v in arr(item, "value") { if !has_step { o.err("value", format!("[[value]] '{}' on an item with no [scripts] step: its step script sets it (Value:set), so it would stand at 0", s(v, "name"))); } }
    // the rig file's loops
    let rig_loops: Option<Vec<String>> = if let Some(r) = ctx.rig { Some(r["loop"].as_object().map(|l| l.keys().cloned().collect()).unwrap_or_default()) } else { item["model"]["rig"].as_str().and_then(|f| find_file(ctx, f)).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| t.parse::<toml::Value>().ok())
        .map(|t| t.get("loop").and_then(|l| l.as_table()).map(|l| l.keys().cloned().collect()).unwrap_or_default()) };
    let rig_json: Option<Value> = if let Some(r) = ctx.rig { Some(r.clone()) } else { item["model"]["rig"].as_str().and_then(|f| find_file(ctx, f)).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| t.parse::<toml::Value>().ok()).and_then(|t| serde_json::to_value(&t).ok()) };
    if let Some(r) = &rig_json { if crate::beltloop::too_many_loops(r) { o.err("belt", format!("the rig file has more than {} loops", crate::beltloop::MAX_LOOPS)); } }
    let belts = arr(item, "belt");
    for b in belts {
        let bn = s(b, "name");
        if !has_model || item["model"]["rig"].is_null() { o.err("belt", format!("[[belt]] '{}' needs [model] with a rig holding its loop", bn)); }
        if !has_step { o.err("belt", format!("[[belt]] '{}' and no [scripts] step: its step script runs it (Belt:run), so nothing would ever start it", bn)); }
        if let (Some(loops), Some(l)) = (&rig_loops, b["loop"].as_str()) { if !loops.iter().any(|x| x == l) { o.err("belt", format!("[[belt]] '{}' loop = '{}' names no [loop.{}] of the rig file", bn, l, l)); } }
        if let Some(l) = b["loop"].as_str() { if let Some(rig) = &rig_json { for p in crate::beltloop::problems(rig, l, &|n| part_known(n)) { o.err("belt", format!("[[belt]] '{}': {}", bn, p)); } } }
        if let Some(h) = b.get("hood") { let ok = ["front", "foot"].iter().all(|k| h[*k].as_f64().map(|x| (-5.0..=5.0).contains(&x)).unwrap_or(false)); if !ok { o.err("belt", "hood is { front, foot }, each -5 to 5 m, both required".into()); } }
    }
    let on_belt = |n: &str| belts.iter().any(|b| s(b, "name") == n);
    for i in arr(item, "intake") {
        if !has_step { o.err("intake", "[[intake]] on an item with no [scripts] step: its step script runs it (Intake:run), so nothing would ever start it".into()); }
        if !on_belt(s(i, "onto")) { o.err("intake", format!("[[intake]] '{}' onto = '{}' names no [[belt]]: an intake lays onto a belt", s(i, "name"), s(i, "onto"))); }
        if !bnames.contains(&s(i, "body")) { o.err("intake", format!("[[intake]] '{}' body '{}' names no [[body]]", s(i, "name"), s(i, "body"))); }
    }
    for k in arr(item, "shaker") {
        if !has_step { o.err("shaker", "[[shaker]] on an item with no [scripts] step: its step script runs it (Shaker:run), so nothing would ever start it".into()); }
        if !bnames.contains(&s(k, "body")) { o.err("shaker", format!("[[shaker]] '{}' body '{}' names no [[body]]", s(k, "name"), s(k, "body"))); }
        if let Some(a) = k.get("also") {
            let ok = a.as_array().map(|l| (1..=4).contains(&l.len()) && l.iter().all(|x| nums(&x["at"]).len() == 3 && nums(&x["half"]).len() == 3 && nums(&x["half"]).iter().all(|h| (0.05..=20.0).contains(h)))).unwrap_or(false);
            if !ok { o.err("shaker", "also is 1 to 4 { at = [x, y, z], half = [x, y, z] }, each half 0.05 to 20 m".into()); }
        }
    }
    for j in arr(item, "jaw") {
        if !has_step { o.err("jaw", "[[jaw]] on an item with no [scripts] step: its step script runs it (Jaw:run), so nothing would ever start it".into()); }
        if !on_belt(s(j, "onto")) { o.err("jaw", format!("[[jaw]] '{}' onto = '{}' names no [[belt]]: nothing takes what it chews", s(j, "name"), s(j, "onto"))); }
        if !bnames.contains(&s(j, "body")) { o.err("jaw", format!("[[jaw]] '{}' body '{}' names no [[body]]", s(j, "name"), s(j, "body"))); }
        let two = |v: &Value, lo: f64, hi: f64| nums(v).len() == 2 && nums(v).iter().all(|x| (lo..=hi).contains(x));
        if !two(&j["half"], 0.05, 10.0) { o.err("jaw", "half is [across, along], each 0.05 to 10 m".into()); }
        if !two(&j["fit"], 0.01, 20.0) { o.err("jaw", "fit is [least, middle], each 0.01 to 20 m".into()); }
        if let Some(d) = j.get("draw") {
            let ok = ["fixed_top", "fixed_foot", "swing_top", "swing_foot"].iter().all(|k| nums(&d[*k]).len() == 2);
            if !ok { o.err("jaw", "draw has fixed_top, fixed_foot, swing_top and swing_foot, each [y, z]".into()); }
            if let Some(sw) = d["swing"].as_str() { if !has_model { o.err("jaw", "draw.swing needs [model]".into()); } else if !part_known(sw) { o.err("jaw", format!("draw.swing '{}' names no part of the model", sw)); } }
        }
    }
    // no two voice rows share a name (what machine.voice finds them by); a ram voice and a bed voice are never both
    {
        let mut seen: Vec<(String, &str)> = vec![];
        for t in ["engine_voice", "klonk", "loop_voice"] {
            for v in arr(item, t) {
                let n = s(v, "name");
                if n.is_empty() { continue; }
                if let Some((_, other)) = seen.iter().find(|(x, o2)| x == n && *o2 != t) { o.err(t, format!("voice '{}' is named by [[{}]] and by [[{}]]: no two voice rows share a name", n, other, t)); }
                seen.push((n.to_string(), t));
            }
        }
        if has("ram_voice") && has("bed_voice") { o.err("ram_voice", "[[ram_voice]] and [[bed_voice]] exclude each other".into()); }
    }
    {
        let mut seen: Vec<&str> = vec![];
        for v in arr(item, "loop_voice") {
            let n = s(v, "name");
            if seen.contains(&n) { o.err("loop_voice", format!("two loop voices are named '{}'", n)); }
            seen.push(n);
            if let Some(f) = v["file"].as_str() { plain_file(&mut o, ctx, "loop_voice", f, ".wav", true); }
        }
    }
    // a box that carries needs the step script; passing "grains" needs grains
    for (bi, b) in bodies.iter().enumerate() {
        for (si, sh) in arr(b, "shape").iter().enumerate() {
            let w = format!("body[{}] shape[{}]", bi + 1, si + 1);
            if sh.get("carries").is_some() && !has_step { o.err(&w, "a shape that carries needs a step script (Body:carry)".into()); }
            if let Some(ps) = sh.get("passes") {
                let l: Vec<&str> = ps.as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
                if l.is_empty() || l.iter().any(|x| !["rocks", "grains"].contains(x)) { o.err(&w, "passes is [\"rocks\"], [\"grains\"] or both".into()); }
                if l.contains(&"grains") && sh["grains"] != true && b["grains"] != true { o.err(&w, "passes = \"grains\" needs grains = true".into()); }
            }
            if let Some(r) = sh.get("radius") {
                let half = nums(&sh["box"]).iter().cloned().fold(f64::MAX, f64::min);
                if r.as_f64().map_or(true, |x| !(0.0..=0.05).contains(&x) || (half < f64::MAX && x > half)) { o.err(&w, "radius is 0 to 0.05 m, within the box's least half extent".into()); }
                if b.get("cut").is_some() || b["bears"] == true || b["bears"].is_object() { o.err(&w, "radius is not on a body that cuts or bears".into()); }
            }
        }
        if b.get("gripped").map_or(false, |g| !g.is_boolean()) { o.err(&format!("body[{}]", bi + 1), "gripped is true or false".into()); }
        for m in b["meets"].as_array().into_iter().flatten().filter_map(|x| x.as_str()) { if posed_children.contains(m) { o.err(&format!("body[{}]", bi + 1), format!("meets names '{}', a posed part: no body meets one", m)); } }
    }
    // these rows stand on a body of their own, not on a posed part
    for (t, k) in [("axle", "body"), ("container", "body"), ("hitch", "body"), ("deck", "body"), ("roll_spring", "body")] {
        for r in arr(item, t) { if posed_children.contains(s(r, k)) { o.err(t, format!("[[{}]] is on body '{}', a posed part: it needs a body of its own", t, s(r, k))); } }
    }
    for (t, k) in [("bracket", "body"), ("coupler", "body"), ("catch", "on")] { if let Some(r) = item.get(t) { if posed_children.contains(s(r, k)) { o.err(t, format!("[{}] is on body '{}', a posed part: it needs a body of its own", t, s(r, k))); } } }
    for (pi, p) in arr(item, "plane").iter().enumerate() { for k in ["parent", "child"] { if posed_children.contains(s(p, k)) { o.err(&format!("plane[{}]", pi + 1), format!("{} '{}' is a posed part: no plane joins one", k, s(p, k))); } } }
    // ---- hitch, recovery
    for h in arr(item, "hitch") {
        if !bnames.contains(&s(h, "body")) { o.err("hitch", format!("body '{}' names no [[body]]", s(h, "body"))); }
        units.signal(&mut o, "hitch", "couple", &h["couple"], 0.0, 1.0);
        units.signal(&mut o, "hitch", "brake", &h["brake"], 0.0, 1.0);
        if h["keep_reach"].as_f64().unwrap_or(8.0) < h["ask_reach"].as_f64().unwrap_or(4.0) { o.err("hitch", "keep_reach is at least ask_reach".into()); }
    }
    let pass = arr(item, "passenger_seat");
    for (i, p) in pass.iter().enumerate() {
        let w = format!("passenger_seat[{}]", i + 1);
        if seats.is_empty() { o.err(&w, "a passenger seat needs the [[seat]]: it rides along beside the driver".into()); }
        if !bnames.contains(&s(p, "body")) { o.err(&w, format!("body '{}' names no [[body]]", s(p, "body"))); }
    }
    if pass.iter().filter(|p| p["sill"] == true).count() > 1 { o.err("passenger_seat", "one passenger seat a machine is by the sill".into()); }
    if let Some(wn) = item.get("winch") {
        if seats.is_empty() { o.err("winch", "a winch needs the [[seat]]".into()); }
        if let Some(l) = wn.get("lever") {
            units.signal(&mut o, "winch", "lever", l, -1.0, 1.0);
            let is_ctl = l.as_str().and_then(|t| t.strip_suffix(".value")).map(|c| cnames.contains(&c)).unwrap_or(false);
            if !is_ctl { o.err("winch", "lever is a control's value, such as \"winch.value\"".into()); }
        }
    }
    if let Some(dk) = item.get("deck") { if !bnames.contains(&s(dk, "body")) { o.err("deck", format!("body '{}' names no [[body]]", s(dk, "body"))); } }
    if item.get("rings").is_some() && !arr(item, "recovery").iter().any(|r| r.get("ring").is_some()) { o.err("rings", "[rings] is refused where no [[recovery]] point names a ring".into()); }
    for (i, r) in arr(item, "recovery").iter().enumerate() {
        let w = format!("recovery[{}]", i + 1);
        if let Some(rg) = r["ring"].as_str() {
            if !has_model { o.err(&w, "a ring needs [model]".into()); }
            else if !part_known(rg) { o.err(&w, format!("ring '{}' names no part of the model", rg)); }
            else if !ctx.parts.is_empty() && !part_known(&format!("{}_tip", rg)) { o.err(&w, format!("ring '{}' needs a model part called '{}_tip' marking where the ring's bow hangs at rest", rg, rg)); }
        }
        if r.get("body").is_some() && !bnames.contains(&s(r, "body")) { o.err(&w, format!("body '{}' names no [[body]]", s(r, "body"))); }
        if let Some(f) = r.get("through") { if (len3(f) - 1.0).abs() > 0.01 { o.err(&w, "through must have length 1 within 1%".into()); } }
    }
    // ---- model
    let m = &item["model"];
    if has_model {
        if let Some(a) = m["axes"].as_array() {
            let v: Vec<[f64; 3]> = a.iter().filter_map(|x| x.as_str().and_then(|n| AXES.iter().find(|(k, _)| *k == n).map(|(_, v)| *v))).collect();
            if v.len() != 3 || a.len() != 3 { o.err("model", "axes is three of forward, back, left, right, up, down".into()); }
            else {
                let c = [v[0][1] * v[1][2] - v[0][2] * v[1][1], v[0][2] * v[1][0] - v[0][0] * v[1][2], v[0][0] * v[1][1] - v[0][1] * v[1][0]];
                if (0..3).any(|i| (c[i] - v[2][i]).abs() > 1e-9) { o.err("model", "axes cannot mirror the model: x crossed with y has to give z".into()); }
            }
        }
        for k in ["rig", "walk"] { if let Some(f) = m[k].as_str() { plain_file(&mut o, ctx, "model", f, ".toml", true); if f == "workshop.toml" { o.err("model", format!("{} file 'workshop.toml' is the file the game writes when you publish: pick another name", k)); } } }
        if let Some(f) = m["coarse"].as_str() { plain_file(&mut o, ctx, "model", f, ".coarse", true); }
        if let Some(f) = m["file"].as_str() { plain_file(&mut o, ctx, "model", f, ".mesh", true); }
        for k in ["inside", "lit"] {
            if let Some(l) = m[k].as_array() {
                if l.is_empty() || l.len() > 64 { o.err("model", format!("{} takes 1 to 64 entries, each a part name or the start of one", k)); }
                for e in l { match e.as_str() { Some(t) => if !ctx.parts.is_empty() && !part_names.iter().any(|p| p.starts_with(t)) { o.err("model", format!("{} entry '{}' must begin some part's name", k, t)); }, None => o.err("model", format!("{} entries are texts", k)) } }
            }
        }
        if let Some(pt) = m["paint"].as_object() {
            for (k, c) in pt {
                let ok = c.as_array().map(|a| a.len() == 3 && a.iter().all(|x| x.as_f64().map(|f| (0.0..=1.0).contains(&f)).unwrap_or(false))).unwrap_or(false);
                if !ok { o.err("model.paint", format!("{} is not a colour [r, g, b] in 0..1", k)); }
                if k.is_empty() || k.len() > 31 { o.err("model.paint", format!("key '{}' must be 1 to 31 bytes", k)); }
                if let Some(areas) = &ctx.areas { if !areas.contains(k) { o.err("model.paint", format!("[model.paint] {} names no paint area of the model (its areas: {})", k, if areas.is_empty() { "none".into() } else { areas.join(", ") })); } }
            }
        }
        // parts named by one row at most; at least one names a part
        let mut named: Vec<(&str, String)> = vec![];
        for b in bodies { if let Some(p) = b["part"].as_str() { named.push((p, format!("body '{}'", s(b, "name")))); } }
        for j in joints { for a in arr(j, "axes") { if let Some(p) = a["part"].as_str() { named.push((p, format!("axis '{}'", s(a, "name")))); } } }
        for st in seats { if let Some(p) = st["part"].as_str() { named.push((p, "the seat".into())); } }
        for k in arr(item, "key_fob") { if let Some(p) = k["part"].as_str() { named.push((p, "a [[key_fob]]".into())); if !part_known(p) { o.err("key_fob", format!("part '{}' names no part of the model", p)); } else if !ctx.parts.is_empty() && !part_known(&format!("{}_tip", p)) { o.err("key_fob", format!("part '{}' needs a part named '{}_tip' in the model: its foot as it hangs at rest", p, p)); } } }
        for r in arr(item, "recovery") { if let Some(p) = r["ring"].as_str() { named.push((p, "a recovery point's ring".into())); } }
        if let Some(d) = arr(item, "driver").first() { if d.get("rim").is_some() { if let Some(p) = d["hands"][0]["part"].as_str() { named.push((p, "the driver's rim".into())); } } if let Some(p) = d["hands"][1]["shift"]["part"].as_str() { named.push((p, "the driver's shift lever".into())); } }
        for (i, (p, who)) in named.iter().enumerate() { if named[..i].iter().any(|(q, _)| q == p) { o.err("parts", format!("part '{}' is named by more than one row ({})", p, who)); } }
        if named.is_empty() { o.warn("model", "no body or gimbal axis refers to a model part, so the model will not be drawn (the boxes are shown instead)".into()); }
        for l in arr(item, "lamp") { if let Some(p) = l["part"].as_str() { if !part_known(p) { o.err("lamp", format!("part '{}' names no part of the model", p)); } } }
    } else {
        for t in ["lamp", "wipers", "exhaust", "key_fob", "driver", "screen"] { if has(t) { o.err(t, format!("[{}] needs [model]", t)); } }
    }
    if has("driver") && seats.is_empty() { o.err("driver", "a driver needs the seat".into()); }
    for d in arr(item, "driver") {
        if let (Some(st), Some(on)) = (seats.first(), d["on"].as_str()) {
            if st["part"].as_str() != Some(on) || st.get("spring").is_none() { o.err("driver", "the driver's on must be the seat's part, and the seat needs a spring for it (use travel = 0 on a plain bench)".into()); }
        }
        // every hand and foot goes to a mark of the model: a part named <part>_<mark>
        let mark_problem = |what: &str, part: &str, mark: &str| -> Option<String> {
            if ctx.parts.is_empty() { return None; }
            if !part_known(part) { return Some(format!("{}: part '{}' names no part of the model", what, part)); }
            if !mark.is_empty() && !part_known(&format!("{}_{}", part, mark)) { return Some(format!("{}: the model has no mark '{}_{}' (the point it goes to): add an empty node of that name under the part", what, part, mark)); }
            None
        };
        for (side, h) in arr(d, "hands").iter().enumerate() {
            let w = if side == 0 { "the left hand" } else { "the right hand" };
            if let Some(p) = h["part"].as_str() { if let Some(m) = mark_problem(w, p, h["mark"].as_str().unwrap_or("")) { o.err("driver", m); } }
            if let Some(sp) = h["shift"]["part"].as_str() { if let Some(m) = mark_problem("the shift lever", sp, "grip") { o.err("driver", m); } }
            // the drum roller drop: a grip hand with neither roller nor thumb may press the stick's button with its thumb (Part:press brings it down)
            if let Some(pr) = h.get("press").filter(|v| !v.is_null()) {
                if !latest { o.err("driver", gate.why("a hand's press")); }
                if h["mark"].as_str() != Some("grip") || h.get("roller").is_some() || h.get("thumb").is_some() { o.err("driver", format!("{}: press belongs to a hand on a grip with neither roller nor thumb", w)); }
                for k in ["reach_deg", "bend_deg"] { if !pr[k].as_f64().map_or(false, |x| (0.0..=120.0).contains(&x)) { o.err("driver", format!("{}: press {} is required, 0 to 120 degrees", w, k)); } }
                if let Some(p) = h["part"].as_str() { if let Some(m) = mark_problem(w, p, "grip_thumb") { o.err("driver", format!("{} (the button the thumb presses)", m)); } }
            }
            // the excavator drop: a grip hand may roll a thumb roller on the stick's head and pose its own thumb
            if h.get("roller").is_some() || h.get("thumb").is_some() {
                if !newest { o.err("driver", gate.why("a hand's roller and thumb")); }
                if h["mark"].as_str() != Some("grip") { o.err("driver", format!("{}: roller and thumb belong to a hand on a grip", w)); }
            }
            if let Some(r) = h.get("roller") {
                match r.as_str() {
                    None => o.err("driver", format!("{}: roller is a part's name", w)),
                    Some(rp) => if !ctx.parts.is_empty() {
                        if !part_known(rp) { o.err("driver", format!("{}: roller part '{}' names no part of the model", w, rp)); }
                        for m in ["grip_thumb", "grip_thumb_roll"] { if let Some(sp) = h["part"].as_str() { if !part_known(&format!("{}_{}", sp, m)) { o.err("driver", format!("{}: the stick needs the mark '{}_{}' the thumb's pad crosses it between", w, sp, m)); } } }
                    },
                }
            }
            if let Some(t) = h.get("thumb") {
                let deg = |v: &Value, n: usize| nums(v).len() == n && v.as_array().map(|a| a.len() == n).unwrap_or(false) && nums(v).iter().all(|x| (-180.0..=180.0).contains(x));
                let ok = t.as_object().map(|m| m.keys().all(|k| ["angles", "twist", "knuckle_turn", "end_turn"].contains(&k.as_str()))).unwrap_or(false)
                    && deg(&t["angles"], 4) && ["knuckle_turn", "end_turn"].iter().all(|k| t.get(*k).is_none() || deg(&t[*k], 2)) && t.get("twist").map(|v| v.as_f64().map(|x| (-180.0..=180.0).contains(&x)).unwrap_or(false)).unwrap_or(true);
                if !ok { o.err("driver", format!("{}: thumb is {{ angles = [across, in, knuckle, end] (required), twist, knuckle_turn = [twist, across], end_turn = [twist, across] }}, each figure -180..180 degrees", w)); }
            }
        }
        for (side, f) in arr(d, "feet").iter().enumerate() {
            let w = if side == 0 { "the left foot" } else { "the right foot" };
            if let Some(p) = f["part"].as_str() { if let Some(m) = mark_problem(w, p, f["mark"].as_str().unwrap_or("")) { o.err("driver", m); } }
            if let Some(p) = f["cross"]["part"].as_str() { if let Some(m) = mark_problem(&format!("{}'s cross step", w), p, f["cross"]["mark"].as_str().unwrap_or("")) { o.err("driver", m); } }
        }
        let rim = d.get("rim").is_some();
        if rim && roads.is_empty() { o.err("driver", "a driver rim needs a [[road_drive]], whose steering turns the wheel".into()); }
        if rim {
            let ok = d["hands"].as_array().map(|h| h.len() == 2 && h[0]["part"] == h[1]["part"] && h[0]["part"].is_string() && h[0]["mark"] != h[1]["mark"] && h.iter().all(|x| x["spinner"] != true && x["ball"] != true && x["mark"].as_str() != Some("grip"))).unwrap_or(false);
            if !ok { o.err("driver", "a rim puts both hands on one part with a different mark each, and neither may be a spinner, a ball or a grip".into()); }
        }
        if let Some(h) = d["hands"].as_array() {
            if h.first().map(|x| x.get("shift").is_some()).unwrap_or(false) { o.err("driver", "a shift lever belongs to the right hand's entry".into()); }
            if let Some(sh) = h.get(1).and_then(|x| x.get("shift")) {
                if gate.lacks_key("driver", "shift") { o.err("driver", gate.why("a hand's shift lever")); }
                if !rim { o.err("driver", "a shift lever belongs to the right hand's entry and needs the driver's rim".into()); }
                let r = |k: &str, lo: f64, hi: f64| sh.get(k).map(|v| v.as_f64().map(|x| x >= lo && x <= hi).unwrap_or(false)).unwrap_or(true);
                if !sh["part"].is_string() || !(r("reach_s", 0.05, 1.5) && r("throw_s", 0.05, 2.0) && r("sweep_deg", -60.0, 60.0) && r("pull_deg", 0.0, 30.0) && r("lift", 0.0, 0.2)) { o.err("driver", "shift is { part, reach_s 0.05..1.5, throw_s 0.05..2, sweep_deg -60..60, pull_deg 0..30, lift 0..0.2 }, part required".into()); }
                if let Some(p) = sh["part"].as_str() { if !part_known(p) { o.err("driver", format!("shift part '{}' names no part of the model", p)); } }
            }
        }
    }
    if has("screen") && holds.is_empty() { o.err("screen", "a screen needs the grade hold".into()); }
    for (i, sc) in arr(item, "screen").iter().enumerate() {
        let w = format!("screen[{}]", i + 1); let dig = sc["page"].as_str() == Some("dig");
        if dig {
            for k in ["needle", "from_needle", "half"] { if sc.get(k).is_some() { o.err(&w, format!("{} is the grade page's: the dig page is laid off marks", k)); } }
            match sc["marks"].as_array() { Some(m) if m.len() == 3 && m.iter().all(|x| x.is_string()) => {}, _ => o.err(&w, "the dig page needs marks: three part names (its middle and the ends of its half width and height)".into()) }
        } else {
            for k in ["needle", "from_needle", "half"] { if sc.get(k).is_none() { o.err(&w, format!("screen {} is missing", k)); } }
            if sc.get("marks").is_some() { o.err(&w, "marks are the dig page's".into()); }
        }
    }
    if has("light_bar") && !has("screen") { o.err("light_bar", "a light bar needs the screen".into()); }
    for v in arr(item, "engine_voice") { if !engines.iter().any(|x| s(x, "name") == s(v, "engine")) { o.err("engine_voice", format!("engine '{}' names no [[engine]]", s(v, "engine"))); } }
    for v in arr(item, "pump_voice") { if !pumps.iter().any(|x| s(x, "name") == s(v, "pump")) { o.err("pump_voice", format!("pump '{}' names no [[pump]]", s(v, "pump"))); } }
    for v in arr(item, "horn") { if let Some(c) = v["control"].as_str() { if ckind(c) != "hold" { o.err("horn", format!("control '{}' names no hold control", c)); } } }
    for v in arr(item, "track_voice") {
        for k in ["left", "right"] { match v["speeds"].get(k) { Some(x) if x.is_string() => units.signal(&mut o, "track_voice", &format!("speeds.{}", k), x, 0.0, 0.0), _ => o.err("track_voice", "speeds needs left and right, each a signal (not a number)".into()) } }
    }
    let _ = cnames;
    // ---- scripts
    if let Some(sc) = scripts.as_object() {
        if sc.is_empty() { o.err("scripts", "[scripts] names at least one script".into()); }
        for (k, v) in sc { if let Some(f) = v.as_str() { if plain_file(&mut o, ctx, &format!("scripts.{}", k), f, ".luau", true) { if let Some(p) = find_file(ctx, f) { if std::fs::metadata(&p).map(|m| m.len() > 64 * 1024).unwrap_or(false) { o.err("scripts", format!("{} is over 64 KB", f)); } } } } }
    }
    // ---- tuning figures: name = { value, min, max }, read by scripts as tune.<name>
    let mut tune_names: Vec<String> = vec![];
    if let Some(t) = item.get("tune") {
        match t.as_object() {
            None => o.err("tune", "[tune] is a table of name = { value, min, max }".into()),
            Some(m) => {
                if m.len() > 64 { o.err("tune", format!("{} tuning figures: at most 64", m.len())); }
                for (name, e) in m {
                    tune_names.push(name.clone());
                    if !tune_name_ok(name) { o.err("tune", format!("figure name '{}' is 1 to 64 characters of A-Z, a-z, 0-9 and _, not starting with a digit", name)); }
                    let Some(em) = e.as_object() else { o.err("tune", format!("{} is {{ value, min, max }}, all three numbers", name)); continue };
                    for k in em.keys() { if !["value", "min", "max"].contains(&k.as_str()) { o.err("tune", format!("{}: unknown key '{}': a figure has value, min and max", name, k)); } }
                    match (em.get("value").and_then(|x| x.as_f64()), em.get("min").and_then(|x| x.as_f64()), em.get("max").and_then(|x| x.as_f64())) {
                        (Some(v), Some(lo), Some(hi)) => {
                            if lo > hi { o.err("tune", format!("{}: min {} is over max {}", name, lo, hi)); }
                            else if v < lo || v > hi { o.err("tune", format!("{}: value {} is outside its own range {}..{}", name, v, lo, hi)); }
                        }
                        _ => o.err("tune", format!("{} needs value, min and max, all numbers", name)),
                    }
                }
            }
        }
    }
    // a script that reads tune.<name> the item does not declare stops at that read
    if let Some(sc) = scripts.as_object() {
        for (k, v) in sc {
            let Some(text) = v.as_str().and_then(|f| find_file(ctx, f)).and_then(|p| std::fs::read_to_string(p).ok()) else { continue };
            // a call the game's API does not have: the script stops at its first use
            for n in crate::scriptapi::unknown_machine_calls(&text) { o.warn("scripts", format!("the {} script calls machine.{}, which is not a call in the developers' README (the game's API): the script would stop there; check the spelling", k, n)); }
            for n in crate::scriptapi::unknown_handle_methods(&text) { o.warn("scripts", format!("the {} script calls :{}(...), which no handle in the developers' README has (Ram, Axis, Body, Part, Belt, Value ...): the script would stop there; check the spelling", k, n)); }
            let mut seen: Vec<String> = vec![];
            for n in tune_reads(&text) { if !tune_names.contains(&n) && !seen.contains(&n) { o.warn("scripts", format!("the {} script reads tune.{}, which [tune] does not declare: the game stops the script there (\"no tune entry '{}'\")", k, n, n)); seen.push(n); } }
        }
    }
    // ---- sounds the voice rows name
    let mut files: Vec<String> = vec![];
    let mut push = |v: &Value| if let Some(f) = v.as_str() { if !files.iter().any(|x| x == f) { files.push(f.to_string()); } };
    for v in arr(item, "engine_voice") { for sm in arr(v, "samples") { push(&sm["file"]); } push(&v["start"]["file"]); }
    for v in arr(item, "pump_voice") { push(&v["relief"]["file"]); }
    for v in arr(item, "track_voice") { for h in arr(v, "hits") { push(h); } for b in arr(v, "beds") { push(&b["file"]); } }
    for v in arr(item, "klonk") { for k in ["files", "wiggles", "slams"] { for f in arr(v, k) { push(f); } } }
    for v in arr(item, "horn") { push(&v["file"]); }
    for v in arr(item, "bed_voice") { for k in ["bed_down", "bed_up"] { for f in arr(v, k) { push(f); } } push(&v["hydraulic_raise"]); push(&v["hydraulic_lower"]); }
    for v in arr(item, "jolt_voice") { for f in arr(v, "jolt_klonks") { push(f); } }
    for v in arr(item, "ram_voice") { push(&v["hydraulic_raise"]); push(&v["hydraulic_lower"]); }
    for v in arr(item, "drive_voice") { for k in ["brake_hiss", "park_brake", "ground_asphalt", "ground_dirt", "ground_grass", "ground_gravel", "ground_mud", "ground_snow"] { push(&v[k]); } }
    if files.len() > 64 { o.err("sound", format!("the voice rows use {} different WAV files; the limit is 64", files.len())); }
    let mut total = 0u64;
    for f in &files {
        if !plain_file(&mut o, ctx, "sound", f, ".wav", true) { continue; }
        match find_file(ctx, f).as_deref().map(wav_info) {
            Some(Ok((rate, ch, bits, secs, bytes))) => {
                if ch != 1 { o.err("sound", format!("{}: {} channels: a mod's sound is mono", f, ch)); }
                if bits != 16 { o.err("sound", format!("{}: {}-bit: a mod's sound is 16-bit PCM", f, bits)); }
                if !(8000..=96000).contains(&rate) { o.err("sound", format!("{}: {} Hz is outside 8000 to 96000", f, rate)); }
                if !(0.05..=30.0).contains(&secs) { o.err("sound", format!("{}: {:.2} s is outside 0.05 to 30 s", f, secs)); }
                if bytes > 4_000_000 { o.err("sound", format!("{}: {} bytes: at most 4 MB", f, bytes)); }
                total += bytes;
            }
            Some(Err(e)) => o.err("sound", format!("{}: {}", f, e)),
            None => {}
        }
    }
    if total > 16_000_000 { o.err("sound", format!("the voices' WAV files total {} bytes: at most 16 MB", total)); }
    o.0
}

fn find_file(ctx: &Ctx, f: &str) -> Option<PathBuf> {
    ctx.files.get(f).cloned().or_else(|| ctx.mod_dir.map(|d| d.join(f))).filter(|p| p.is_file())
}

/// A plain file name beside the item; `must_exist` for the files a mod cannot do without (the .mesh is made by the export itself).
fn plain_file(o: &mut Out, ctx: &Ctx, w: &str, f: &str, ext: &str, must_exist: bool) -> bool {
    if f.is_empty() || f.len() > 64 { o.err(w, "file must be 1 to 64 bytes".into()); return false; }
    if f.contains('/') || f.contains('\\') || !f.ends_with(ext) { o.err(w, format!("file '{}' must be a plain {} file name beside the item file", f, ext)); return false; }
    if must_exist && ext != ".mesh" && find_file(ctx, f).is_none() { o.err(w, format!("file '{}' was not found", f)); return false; }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const EX: &str = "../../Ref/official/examples_f2/crawler_dozer";

    fn load() -> Option<(Value, Value, String)> {
        let dir = Path::new(EX);
        let mt: toml::Value = std::fs::read_to_string(dir.join("mod.toml")).ok()?.parse().ok()?;
        let mt = serde_json::to_value(&mt).unwrap();
        let id = mt["item"][0]["id"].as_str()?.to_string();
        let file = mt["item"][0]["file"].as_str()?.to_string();
        let t: toml::Value = std::fs::read_to_string(dir.join(file)).ok()?.parse().ok()?;
        Some((serde_json::to_value(&t).unwrap(), mt, id))
    }

    fn run(item: &Value, m: &Value, id: &str) -> Vec<String> {
        let schema: Value = crate::check::test_schema();
        let files = HashMap::new();
        let dir = Path::new(EX);
        let ctx = Ctx { schema: &schema, parts: vec![], areas: None, mod_dir: Some(dir), files: &files, branch: "staging", rig: None };
        check(item, m, id, &ctx).iter().filter(|f| f["level"] == "error").map(|f| f["msg"].as_str().unwrap().to_string()).collect()
    }

    fn mutated(f: impl Fn(&mut Value)) -> Vec<String> {
        let Some((mut item, m, id)) = load() else { eprintln!("skip: example not found"); return vec!["SKIP".into()] };
        f(&mut item);
        run(&item, &m, &id)
    }
    fn has(errs: &[String], needle: &str) -> bool { errs == ["SKIP"] || errs.iter().any(|e| e.contains(needle)) }

    #[test]
    fn official_example_passes() {
        if let Some((item, m, id)) = load() { let e = run(&item, &m, &id); assert!(e.is_empty(), "{:?}", e); }
    }
    #[test]
    fn misspelt_key() { assert!(has(&mutated(|i| i["track_pair"][0]["radiu"] = json!(0.4)), "unknown key 'radiu'")); }
    #[test]
    fn range() { assert!(has(&mutated(|i| i["track_pair"][0]["radius"] = json!(3)), "outside 0.05..1.5")); }
    #[test]
    fn missing_mass() { assert!(has(&mutated(|i| { i["body"][0].as_object_mut().unwrap().remove("mass"); }), "mass is missing")); }
    #[test]
    fn misspelt_signal_unit() { assert!(has(&mutated(|i| i["ram"][0]["ask"] = json!("blade_lif.value")), "names no unit")); }
    #[test]
    fn wrong_output() { assert!(has(&mutated(|i| i["ram"][0]["ask"] = json!("blade_lift.val")), "its outputs are value")); }
    #[test]
    fn ram_ask_without_pump() { assert!(has(&mutated(|i| { i["ram"][0].as_object_mut().unwrap().remove("pump"); }), "an ask but no pump")); }
    #[test]
    fn seat_without_engine() { assert!(has(&mutated(|i| { i.as_object_mut().unwrap().remove("engine"); }), "with no [[engine]]")); }
    #[test]
    fn seat_without_tracks() { assert!(has(&mutated(|i| { i.as_object_mut().unwrap().remove("track_pair"); }), "no [[track_pair]]")); }
    #[test]
    fn tracks_without_drive() { assert!(has(&mutated(|i| { i.as_object_mut().unwrap().remove("hydrostatic_drive"); }), "with no [[hydrostatic_drive]]")); }
    #[test]
    fn body_without_joint() { assert!(has(&mutated(|i| { i.as_object_mut().unwrap().remove("joint"); }), "hangs from no joint")); }
    #[test] fn a_script_calling_a_machine_function_the_game_lacks_is_warned_of() {
        let dir = std::env::temp_dir().join(format!("dt-api-{}", std::process::id())); std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("t.luau"), "function step(dt)\n  machine.torque(1)\nend\n").unwrap();
        let schema: Value = crate::check::test_schema();
        let mut files = HashMap::new(); files.insert("t.luau".to_string(), dir.join("t.luau"));
        let item = json!({"name": "T", "scripts": {"step": "t.luau"}, "body": [{"name": "b", "mass": 1000, "shape": [{"box": [1.0, 1.0, 1.0], "at": [0.0, 0.0, 0.0]}]}]});
        let ctx = Ctx { schema: &schema, parts: vec![], areas: None, mod_dir: None, files: &files, branch: "staging", rig: None };
        let out = check(&item, &json!({"id": "t", "name": "T", "version": 1}), "t", &ctx);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(out.iter().any(|x| x["level"] == "warn" && x["msg"].as_str().unwrap_or("").contains("calls machine.torque")), "{:?}", out.iter().map(|x| x["msg"].clone()).collect::<Vec<_>>());
    }
    #[test]
    fn set_axis_without_step() { assert!(has(&mutated(|i| { i["scripts"].as_object_mut().unwrap().remove("step"); }), "no step script")); }
    #[test]
    fn format_in_item() { assert!(has(&mutated(|i| i["format"] = json!(2)), "unknown key 'format'")); }
    #[test]
    fn ids() { assert!(id_ok("m1070") && id_ok("crawler_dozer") && !id_ok("kind_2") && !id_ok("Bad") && !id_ok("1x") && !id_ok("")); }
    #[test]
    fn bad_item_id() { let Some((item, m, _)) = load() else { return }; assert!(has(&run(&item, &m, "kind_2"), "not an id")); }
}

#[cfg(test)]
mod wheel_tests {
    use super::*;

    const EX: &str = "../../Ref/official/examples_f2/articulated_hauler";

    fn load() -> Option<(Value, Value, String)> {
        let dir = Path::new(EX);
        let mt: toml::Value = std::fs::read_to_string(dir.join("mod.toml")).ok()?.parse().ok()?;
        let mt = serde_json::to_value(&mt).unwrap();
        let id = mt["item"][0]["id"].as_str()?.to_string();
        let t: toml::Value = std::fs::read_to_string(dir.join(mt["item"][0]["file"].as_str()?)).ok()?.parse().ok()?;
        Some((serde_json::to_value(&t).unwrap(), mt, id))
    }
    fn run(item: &Value, m: &Value, id: &str) -> Vec<String> {
        let schema: Value = crate::check::test_schema();
        let files = HashMap::new();
        let dir = Path::new(EX);
        let ctx = Ctx { schema: &schema, parts: vec![], areas: None, mod_dir: Some(dir), files: &files, branch: "staging", rig: None };
        check(item, m, id, &ctx).iter().filter(|f| f["level"] == "error").map(|f| f["msg"].as_str().unwrap().to_string()).collect()
    }
    fn mutated(f: impl Fn(&mut Value)) -> Vec<String> {
        let Some((mut item, m, id)) = load() else { eprintln!("skip: hauler example not found"); return vec!["SKIP".into()] };
        f(&mut item);
        run(&item, &m, &id)
    }
    fn has(errs: &[String], needle: &str) -> bool { errs == ["SKIP"] || errs.iter().any(|e| e.contains(needle)) }

    #[test]
    fn hauler_passes() { if let Some((i, m, id)) = load() { let e = run(&i, &m, &id); assert!(e.is_empty(), "{:?}", e); } }
    #[test]
    fn axles_need_wheels() { assert!(has(&mutated(|i| { i.as_object_mut().unwrap().remove("wheels"); }), "needs [wheels]")); }
    #[test]
    fn two_lines_exactly() { assert!(has(&mutated(|i| { i.as_object_mut().unwrap().remove("bogie"); }), "exactly two axle lines")); }
    #[test]
    fn bogie_needs_neighbours() { assert!(has(&mutated(|i| i["bogie"][0]["axles"] = json!(["front_axle", "rear_axle"])), "neighbouring")); }
    #[test]
    fn seat_on_axles_needs_a_drive() { assert!(has(&mutated(|i| { i.as_object_mut().unwrap().remove("wheel_drive"); }), "so there is nothing for the seat to drive")); }
    #[test]
    fn motored_axis_needs_a_steer() { assert!(has(&mutated(|i| { i.as_object_mut().unwrap().remove("steer"); }), "has no [[steer]]")); }
    #[test]
    fn roll_spring_on_a_free_axis() { assert!(has(&mutated(|i| i["roll_spring"][0]["joint"] = json!("hitch.steer")), "names no free axis")); }
    #[test]
    fn no_wheel_drive_on_a_governed_engine() { assert!(has(&mutated(|i| i["engine"][0]["governor"] = json!({"range": "x.position", "range_rpm": [1000]})), "cannot have a governor")); }
    #[test]
    fn tracks_and_axles_not_both() { assert!(has(&mutated(|i| i["track_pair"] = json!([{"name": "t", "x": 1, "axle_y": 0.4, "stations": 3, "spacing": 0.5, "radius": 0.3, "width": 0.5}])), "cannot be combined")); }
    #[test]
    fn tailgate_needs_a_bearing_body() { assert!(has(&mutated(|i| { i["body"][2].as_object_mut().unwrap().remove("bears"); }), "has to bear or cut")); }
    #[test]
    fn hopper_keys_in_order() { assert!(has(&mutated(|i| i["body"][2]["shape"][0]["hopper"]["knee_y"] = json!(0.1)), "each stand over the one before")); }
    #[test]
    fn writer_round_trips_the_hauler() {
        let Some((item, _, _)) = load() else { return };
        let schema: Value = crate::check::test_schema();
        let text = crate::tomlw::emit(&item, &schema, "t");
        let back: Value = serde_json::to_value(text.parse::<toml::Value>().unwrap_or_else(|e| panic!("{}\n{}", e, text))).unwrap();
        let norm = |v: &Value| serde_json::to_string(v).unwrap().replace(".0,", ",").replace(".0]", "]").replace(".0}", "}");
        let ks = |v: &Value| { let mut k: Vec<String> = v.as_object().unwrap().keys().cloned().collect(); k.sort(); k };
        assert_eq!(ks(&item), ks(&back));
        for k in ks(&item) { assert_eq!(norm(&item[&k]).len() > 0, norm(&back[&k]).len() > 0, "{}", k); }
        assert_eq!(item["axle"].as_array().unwrap().len(), back["axle"].as_array().unwrap().len());
        assert_eq!(item["body"][2]["shape"][0]["hopper"]["thickness"], back["body"][2]["shape"][0]["hopper"]["thickness"]);
    }
}

#[cfg(test)]
mod truck_tests {
    use super::*;
    use serde_json::json;

    const ROOT: &str = "../../Ref/official/examples_f2";
    const TRUCK: &str = "flatbed_truck";

    fn load(ex: &str) -> Option<(Value, Value, String)> {
        let dir = Path::new(ROOT).join(ex);
        let mt: toml::Value = std::fs::read_to_string(dir.join("mod.toml")).ok()?.parse().ok()?;
        let mt = serde_json::to_value(&mt).unwrap();
        let id = mt["item"][0]["id"].as_str()?.to_string();
        let t: toml::Value = std::fs::read_to_string(dir.join(mt["item"][0]["file"].as_str()?)).ok()?.parse().ok()?;
        Some((serde_json::to_value(&t).unwrap(), mt, id))
    }
    fn run_in(ex: &str, item: &Value, m: &Value, id: &str) -> Vec<String> {
        let schema: Value = crate::check::test_schema();
        let files = HashMap::new();
        let dir = Path::new(ROOT).join(ex);
        let ctx = Ctx { schema: &schema, parts: vec![], areas: None, mod_dir: Some(&dir), files: &files, branch: "staging", rig: None };
        check(item, m, id, &ctx).iter().filter(|f| f["level"] == "error").map(|f| f["msg"].as_str().unwrap().to_string()).collect()
    }
    fn mutated(f: impl Fn(&mut Value)) -> Vec<String> {
        let Some((mut item, m, id)) = load(TRUCK) else { eprintln!("skip: truck example not found"); return vec!["SKIP".into()] };
        f(&mut item);
        run_in(TRUCK, &item, &m, &id)
    }
    fn has(errs: &[String], needle: &str) -> bool { errs == ["SKIP"] || errs.iter().any(|e| e.contains(needle)) }

    #[test]
    fn every_official_example_passes() {
        for ex in ["articulated_hauler", "crawler_dozer", "flatbed_truck"] {
            let Some((item, m, id)) = load(ex) else { eprintln!("skip: {} not found", ex); continue };
            let errs = run_in(ex, &item, &m, &id);
            assert!(errs.is_empty(), "{}: {:?}", ex, errs);
        }
    }
    #[test] fn truck_untouched_is_clean() { let e = mutated(|_| {}); assert!(e == ["SKIP"] || e.is_empty(), "{:?}", e); }
    #[test] fn seat_with_no_drive() { assert!(has(&mutated(|i| { i.as_object_mut().unwrap().remove("road_drive"); }), "so there is nothing for the seat to drive")); }
    #[test] fn road_engine_has_no_power() { assert!(has(&mutated(|i| i["engine"][0]["power"] = json!(100000)), "has no power")); }
    #[test] fn engine_needs_power_off_the_road() { assert!(has(&mutated(|i| { i.as_object_mut().unwrap().remove("road_drive"); }), "engine power is missing")); }
    #[test] fn road_axles_in_the_first_order() { assert!(has(&mutated(|i| { let a = i["road_drive"][0]["axles"].as_array().unwrap().clone(); i["road_drive"][0]["axles"] = json!([a[1], a[0]]); }), "must come first among the machine's wheels")); }
    #[test] fn road_drive_wants_two_axles() { assert!(has(&mutated(|i| { let a = i["road_drive"][0]["axles"][0].clone(); i["road_drive"][0]["axles"] = json!([a]); }), "two or more axles")); }
    #[test] fn road_drive_unknown_axle() { assert!(has(&mutated(|i| i["road_drive"][0]["axles"] = json!(["front_axle", "nope"])), "does not exist")); }
    #[test] fn one_drive_only() { assert!(has(&mutated(|i| i["wheel_drive"] = json!([{"name": "wd", "engine": "engine", "axles": ["a"], "throttle": 0}])), "one drive")); }
    #[test] fn road_throttle_range() { assert!(has(&mutated(|i| i["road_drive"][0]["throttle"] = json!(3)), "outside")); }
    #[test] fn road_drive_unknown_signal() { assert!(has(&mutated(|i| i["road_drive"][0]["steer"] = json!("nothing.value")), "names no unit")); }
    #[test] fn road_max_speed_range() { assert!(has(&mutated(|i| i["road_drive"][0]["max_speed"] = json!(100)), "outside 0.1..60")); }
    #[test] fn road_torque_curve_shape() { assert!(has(&mutated(|i| i["road_drive"][0]["torque_curve"] = json!([1.0, 2.0])), "torque_curve")); }
    #[test] fn road_gears_are_forward() { assert!(has(&mutated(|i| i["road_drive"][0]["reverse_ratios"] = json!([1.5])), "reverse_ratios")); }
    #[test] fn passenger_seat_needs_the_seat() { assert!(has(&mutated(|i| { i.as_object_mut().unwrap().remove("seat"); }), "needs the [[seat]]")); }
    #[test] fn passenger_seat_body() { assert!(has(&mutated(|i| i["passenger_seat"][0]["body"] = json!("nope")), "names no [[body]]")); }
    #[test] fn one_sill_seat() { assert!(has(&mutated(|i| { let p = i["passenger_seat"][0].clone(); i["passenger_seat"] = json!([p.clone(), p]); }), "by the sill")); }
    #[test] fn passenger_seats_are_at_most_32() { assert!(has(&mutated(|i| { let p = i["passenger_seat"][0].clone(); i["passenger_seat"] = json!(vec![p; 33]); }), "at most 32")); }
    #[test] fn winch_lever_is_a_control() { assert!(has(&mutated(|i| i["winch"]["lever"] = json!("drive.speed")), "a control's value")); }
    #[test] fn winch_needs_a_seat() { assert!(has(&mutated(|i| { i.as_object_mut().unwrap().remove("seat"); }), "a winch needs the [[seat]]")); }
    #[test] fn winch_rated_range() { assert!(has(&mutated(|i| i["winch"]["rated"] = json!(100)), "outside")); }
    #[test] fn winch_unknown_key() { assert!(has(&mutated(|i| i["winch"]["pull"] = json!(1)), "unknown key 'pull'")); }
    #[test] fn deck_names_a_body() { assert!(has(&mutated(|i| i["deck"]["body"] = json!("nope")), "names no [[body]]")); }
    #[test] fn deck_needs_its_body() { assert!(has(&mutated(|i| { i["deck"].as_object_mut().unwrap().remove("body"); }), "body is missing")); }
    #[test] fn rings_need_a_ringed_point() { assert!(has(&mutated(|i| { for r in i["recovery"].as_array_mut().unwrap() { r.as_object_mut().unwrap().remove("ring"); } }), "[rings] is refused")); }
    #[test] fn ring_range() { assert!(has(&mutated(|i| i["rings"]["length"] = json!(2)), "outside")); }
    #[test] fn ring_needs_a_model() { assert!(has(&mutated(|i| { i.as_object_mut().unwrap().remove("model"); }), "needs [model]")); }
    #[test] fn fobs_are_at_most_8() { assert!(has(&mutated(|i| { let k = i["key_fob"][0].clone(); i["key_fob"] = json!(vec![k; 9]); }), "at most 8")); }
    #[test] fn a_part_is_one_rows() { assert!(has(&mutated(|i| { let p = i["key_fob"][0]["part"].clone(); i["key_fob"][1]["part"] = p; }), "more than one row")); }
    #[test] fn rim_needs_a_road_drive() { assert!(has(&mutated(|i| { i.as_object_mut().unwrap().remove("road_drive"); }), "rim needs a [[road_drive]]")); }
    #[test] fn rim_range() { assert!(has(&mutated(|i| i["driver"][0]["rim"]["wheel_ratio"] = json!(99)), "outside")); }
    #[test] fn rim_unknown_key() { assert!(has(&mutated(|i| i["driver"][0]["rim"]["spin"] = json!(1)), "unknown key 'spin'")); }
    #[test] fn shift_is_the_right_hand() { assert!(has(&mutated(|i| { let s = i["driver"][0]["hands"][1]["shift"].clone(); i["driver"][0]["hands"][0]["shift"] = s; }), "right hand's")); }
    #[test] fn shift_range() { assert!(has(&mutated(|i| i["driver"][0]["hands"][1]["shift"]["sweep_deg"] = json!(200)), "shift is {")); }
    #[test] fn seat_chase_range() { assert!(has(&mutated(|i| i["seat"][0]["chase_speed_full"] = json!(99)), "outside")); }
    #[test] fn seat_chase_set_values() { assert!(has(&mutated(|i| i["seat"][0]["chase_set"] = json!("sport")), "is none of")); }
    #[test] fn wheel_friction_range() { assert!(has(&mutated(|i| i["wheels"]["lateral_friction"] = json!(9)), "outside")); }
}

#[cfg(test)]
mod id_tests {
    use super::id_ok;
    #[test] fn ids_with_digits() {
        for good in ["mod1", "a1", "truck2000", "my_mod", "my_mod3", "a_b1c", "t1_x"] { assert!(id_ok(good), "{} should be an id", good); }
        for bad in ["1mod", "Mod", "mod_2", "a_12", "", "has space"] { assert!(!id_ok(bad), "{} should not be an id", bad); }
    }
}

#[cfg(test)]
mod tune_tests {
    use super::*;
    use serde_json::json;
    #[test] fn reads_are_found() {
        let src = "local g = tune.hold_gain -- tune.nope\nprint(\"tune.str\")\nlocal x = machine.tune.other + tune.a1 * tune.b_2\nif tune.hold_gain > 1 then end\n";
        assert_eq!(tune_reads(src), vec!["hold_gain", "a1", "b_2", "hold_gain"]);
    }
    #[test] fn names() { assert!(tune_name_ok("Hold_gain2")); assert!(!tune_name_ok("2x")); assert!(!tune_name_ok("a-b")); assert!(!tune_name_ok("")); assert!(!tune_name_ok(&"x".repeat(65))); }
    fn errs_of(t: Value) -> Vec<String> {
        let Some(dir) = ["../../Ref/official/examples_f2/articulated_hauler"].iter().find(|p| Path::new(p).is_dir()) else { return vec!["SKIP".into()] };
        let dir = Path::new(dir);
        let mt: toml::Value = std::fs::read_to_string(dir.join("mod.toml")).unwrap().parse().unwrap(); let mt = serde_json::to_value(&mt).unwrap();
        let id = mt["item"][0]["id"].as_str().unwrap().to_string();
        let it: toml::Value = std::fs::read_to_string(dir.join(mt["item"][0]["file"].as_str().unwrap())).unwrap().parse().unwrap();
        let mut item = serde_json::to_value(&it).unwrap(); item["tune"] = t;
        let schema: Value = crate::check::test_schema(); let files = HashMap::new();
        let ctx = Ctx { schema: &schema, parts: vec![], areas: None, mod_dir: Some(dir), files: &files, branch: "staging", rig: None };
        check(&item, &mt, &id, &ctx).iter().filter(|f| f["level"] == "error").map(|f| f["msg"].as_str().unwrap().to_string()).collect()
    }
    fn has(e: &[String], n: &str) -> bool { e == ["SKIP"] || e.iter().any(|x| x.contains(n)) }
    #[test] fn a_good_figure() { let e = errs_of(json!({"hold_gain": {"value": 10.0, "min": 0.0, "max": 50.0}})); assert!(e == ["SKIP"] || e.is_empty(), "{:?}", e); }
    #[test] fn value_outside() { assert!(has(&errs_of(json!({"g": {"value": 60.0, "min": 0.0, "max": 50.0}})), "outside its own range")); }
    #[test] fn min_over_max() { assert!(has(&errs_of(json!({"g": {"value": 1.0, "min": 5.0, "max": 2.0}})), "is over max")); }
    #[test] fn missing_key() { assert!(has(&errs_of(json!({"g": {"value": 1.0, "min": 0.0}})), "needs value, min and max")); }
    #[test] fn bad_name() { assert!(has(&errs_of(json!({"1g": {"value": 1.0, "min": 0.0, "max": 2.0}})), "not starting with a digit")); }
    #[test] fn too_many() { let mut m = serde_json::Map::new(); for i in 0..65 { m.insert(format!("f{}", i), json!({"value": 1.0, "min": 0.0, "max": 2.0})); } assert!(has(&errs_of(Value::Object(m)), "at most 64")); }
    #[test] fn extra_key() { assert!(has(&errs_of(json!({"g": {"value": 1.0, "min": 0.0, "max": 2.0, "step": 1}})), "unknown key 'step'")); }
}

#[cfg(test)]
mod voice_tests {
    use super::*;
    use serde_json::json;
    fn errs(f: impl Fn(&mut Value)) -> Vec<String> {
        let dir = Path::new("../../Ref/official/examples_f2/flatbed_truck"); if !dir.is_dir() { return vec!["SKIP".into()]; }
        let mt: toml::Value = std::fs::read_to_string(dir.join("mod.toml")).unwrap().parse().unwrap(); let mt = serde_json::to_value(&mt).unwrap();
        let id = mt["item"][0]["id"].as_str().unwrap().to_string();
        let it: toml::Value = std::fs::read_to_string(dir.join(mt["item"][0]["file"].as_str().unwrap())).unwrap().parse().unwrap();
        let mut item = serde_json::to_value(&it).unwrap(); f(&mut item);
        let schema: Value = crate::check::test_schema(); let files = HashMap::new();
        let ctx = Ctx { schema: &schema, parts: vec![], areas: None, mod_dir: Some(dir), files: &files, branch: "staging", rig: None };
        check(&item, &mt, &id, &ctx).iter().filter(|x| x["level"] == "error").map(|x| x["msg"].as_str().unwrap().to_string()).collect()
    }
    fn has(e: &[String], n: &str) -> bool { e == ["SKIP"] || e.iter().any(|x| x.contains(n)) }
    #[test] fn the_schema_knows_every_drive_voice_key() {
        let schema: Value = crate::check::test_schema();
        let keys: Vec<&str> = schema["tables"]["drive_voice"]["fields"].as_array().unwrap().iter().map(|f| f["key"].as_str().unwrap()).collect();
        for k in ["driveline_whine", "driveline_hiss", "driveline_hz", "driveline_speed", "brake_hiss", "brake_hiss_gain", "park_brake", "park_brake_gain", "ground_gravel", "ground_gravel_gain", "ground_speed", "rolling_gain"] { assert!(keys.contains(&k), "{} missing", k); }
    }
    #[test] fn drive_voice_ground_speed_range() { assert!(has(&errs(|i| i["drive_voice"][0]["ground_speed"] = json!(99)), "outside 0.1..50")); }
    #[test] fn a_pinned_klonk_and_a_ram_voice_count_their_sounds() {
        let e = errs(|i| { i["klonk"] = json!([{"name": "bucket", "files": ["horn_2.wav"], "pinned": true, "slams": ["slam_missing.wav"]}]); });
        assert!(e.iter().any(|m| m.contains("slam_missing.wav")), "{:?}", e);
    }
    #[test] fn drive_voice_gain_range() { assert!(has(&errs(|i| i["drive_voice"][0]["park_brake_gain"] = json!(50)), "outside 0..20")); }
    #[test] fn drive_voice_sound_is_a_name() { assert!(has(&errs(|i| i["drive_voice"][0]["park_brake"] = json!(5)), "must be a string")); }
    #[test] fn engine_voice_range() { assert!(has(&errs(|i| i["engine_voice"][0]["knock"] = json!(99)), "outside 0..20")); }
    #[test] fn a_good_drive_voice_with_every_key_style_passes() { let e = errs(|i| { i["drive_voice"][0]["driveline_whine"] = json!(0.2); i["drive_voice"][0]["ground_mud_gain"] = json!(2.0); }); assert!(e == ["SKIP"] || e.is_empty(), "{:?}", e); }
}

#[cfg(test)]
mod branch_tests {
    use super::*;
    use serde_json::json;
    const ROOT: &str = "../../Ref/official/examples_f2";
    fn errs_on(ex: &str, branch: &str, f: impl Fn(&mut Value)) -> Vec<String> {
        let dir = Path::new(ROOT).join(ex); if !dir.is_dir() { return vec!["SKIP".into()]; }
        let mt: toml::Value = std::fs::read_to_string(dir.join("mod.toml")).unwrap().parse().unwrap(); let mt = serde_json::to_value(&mt).unwrap();
        let id = mt["item"][0]["id"].as_str().unwrap().to_string();
        let it: toml::Value = std::fs::read_to_string(dir.join(mt["item"][0]["file"].as_str().unwrap())).unwrap().parse().unwrap();
        let mut item = serde_json::to_value(&it).unwrap(); f(&mut item);
        let schema: Value = crate::check::test_schema(); let files = HashMap::new();
        let ctx = Ctx { schema: &schema, parts: vec![], areas: None, mod_dir: Some(&dir), files: &files, branch, rig: None };
        check(&item, &mt, &id, &ctx).iter().filter(|x| x["level"] == "error").map(|x| x["msg"].as_str().unwrap().to_string()).collect()
    }
    fn has(e: &[String], n: &str) -> bool { e == ["SKIP"] || e.iter().any(|x| x.contains(n)) }
    // the drum roller drop (d92831bb5c11): the example passes on staging, and each new rule catches one broken thing
    fn roller(f: impl Fn(&mut Value)) -> Vec<String> { errs_on("drum_roller", "staging", f) }
    #[test] fn the_drum_roller_passes_on_staging() { let e = roller(|_| {}); assert!(e == ["SKIP"] || e.is_empty(), "{:?}", e); }
    #[test] fn a_drums_halves_name_each_other() { assert!(has(&roller(|i| i["wheel"][1]["drum"]["beside"] = json!("rear_left")), "name each other")); }
    #[test] fn a_drums_halves_meet_face_to_face() { assert!(has(&roller(|i| i["wheel"][1]["at"][0] = json!(0.9)), "meet face to face")); }
    #[test] fn a_drum_is_on_a_strut() { assert!(has(&roller(|i| { i["wheel"][0].as_object_mut().unwrap().remove("strut"); i["wheel"][0]["tyre"] = json!({"freq": 2.0}); }), "never on a tyre")); }
    #[test] fn an_exciters_wheels_have_drums() { assert!(has(&roller(|i| i["exciter"][0]["on"] = json!(["drum_right", "rear_left"])), "with no drum")); }
    #[test] fn an_exciter_needs_wheels() { assert!(has(&roller(|i| { i.as_object_mut().unwrap().remove("wheel"); }), "[[exciter]] on an item with no [[wheel]]")); }
    #[test] fn pedals_name_an_axis_and_a_hold() { assert!(has(&roller(|i| i["seat"][0]["pedals"]["brake"] = json!("throttle")), "must be a hold")); }
    #[test] fn pedals_name_controls() { assert!(has(&roller(|i| i["seat"][0]["pedals"]["throttle"] = json!("drive")), "names no [[control]]")); }
    #[test] fn shows_is_a_press_or_a_toggles() { assert!(has(&roller(|i| i["control"][0]["shows"] = json!("vibrating.value")), "only a press or a toggle")); }
    #[test] fn revs_s_needs_revs() { assert!(has(&roller(|i| { i["engine"][0].as_object_mut().unwrap().remove("revs"); }), "revs_s needs revs")); }
    #[test] fn a_loop_voices_start_has_a_file() { assert!(has(&roller(|i| i["loop_voice"][0]["start"] = json!({"gain": 1})), "file, a WAV")); }
    #[test] fn a_press_bends_0_to_120() {
        assert!(has(&roller(|i| { for h in i["driver"][0]["hands"].as_array_mut().unwrap() { if h.get("press").is_some() { h["press"]["bend_deg"] = json!(200); } } }), "press bend_deg"));
    }
    #[test] fn the_dozer_is_fine_on_both() { for b in ["stable", "staging"] { let e = errs_on("crawler_dozer", b, |_| {}); assert!(e == ["SKIP"] || e.is_empty(), "{}: {:?}", b, e); } }
    // 2026-12-14: the public build read everything the newest README described, so the stable profile lacked nothing; it differs again since then
    // the examples carry `[wheels] ride_damping` since the rock claw drop (2026-12-18), which stable does not read: take it out for stable
    fn no_ride_damping(i: &mut Value) { if let Some(w) = i["wheels"].as_object_mut() { w.remove("ride_damping"); } }
    #[test] fn the_truck_is_fine_on_stable_too() {
        for b in ["stable", "staging"] { let e = errs_on("flatbed_truck", b, no_ride_damping); assert!(e == ["SKIP"] || e.is_empty(), "{}: {:?}", b, e); }
        assert!(has(&errs_on("flatbed_truck", "stable", |_| {}), "ride_damping"), "as it comes, the truck is refused on stable for the new key");
    }
    #[test] fn the_hauler_is_fine_on_stable_too() { for b in ["stable", "staging"] { let e = errs_on("articulated_hauler", b, no_ride_damping); assert!(e == ["SKIP"] || e.is_empty(), "{}: {:?}", b, e); } }
    #[test] fn a_second_key_fob_is_fine_on_stable_too() {
        let two = |i: &mut Value| { let k = i["key_fob"][0].clone(); let mut k2 = k.clone(); k2["part"] = json!("cab_belt_l"); i["key_fob"] = json!([k, k2]); };
        assert!(!errs_on("articulated_hauler", "stable", two).iter().any(|x| x.contains("at most 1")));
    }
    #[test] fn an_unknown_branch_is_the_newest() { let e = errs_on("flatbed_truck", "nonsense", |_| {}); assert!(e == ["SKIP"] || e.is_empty(), "{:?}", e); }
}

#[cfg(test)]
mod driver_mark_tests {
    use super::*;
    use serde_json::json;
    fn errs(parts: &[&str], hands: Value) -> Vec<String> {
        let dir = Path::new("../../Ref/official/examples_f2/flatbed_truck"); if !dir.is_dir() { return vec!["SKIP".into()]; }
        let mt: toml::Value = std::fs::read_to_string(dir.join("mod.toml")).unwrap().parse().unwrap(); let mt = serde_json::to_value(&mt).unwrap();
        let id = mt["item"][0]["id"].as_str().unwrap().to_string();
        let it: toml::Value = std::fs::read_to_string(dir.join(mt["item"][0]["file"].as_str().unwrap())).unwrap().parse().unwrap();
        let mut item = serde_json::to_value(&it).unwrap(); item["driver"][0]["hands"] = hands;
        let schema: Value = crate::check::test_schema(); let files = HashMap::new();
        let ps = parts.iter().map(|n| PartInfo { name: n.to_string(), parent: None }).collect();
        let ctx = Ctx { schema: &schema, parts: ps, areas: None, mod_dir: Some(dir), files: &files, branch: "staging", rig: None };
        check(&item, &mt, &id, &ctx).iter().filter(|x| x["level"] == "error" && x["where"] == "driver").map(|x| x["msg"].as_str().unwrap().to_string()).collect()
    }
    fn has(e: &[String], n: &str) -> bool { e == ["SKIP"] || e.iter().any(|x| x.contains(n)) }
    const HANDS: fn() -> Value = || json!([{"part": "cab_wheel", "mark": "grip_l"}, {"part": "cab_wheel", "mark": "grip_r"}]);
    #[test] fn marks_that_exist_pass() { let e = errs(&["cab_wheel", "cab_wheel_grip_l", "cab_wheel_grip_r", "cab_shifter", "cab_shifter_grip", "cab_pedal_throttle", "cab_pedal_throttle_pad", "cab_pedal_brake", "cab_pedal_brake_pad", "cab_seat"], HANDS()); assert!(e == ["SKIP"] || e.iter().all(|x| !x.contains("mark")), "{:?}", e); }
    #[test] fn a_missing_mark_is_named() { assert!(has(&errs(&["cab_wheel", "cab_wheel_grip_l"], HANDS()), "no mark 'cab_wheel_grip_r'")); }
    #[test] fn a_missing_part_is_named() { assert!(has(&errs(&["cab_seat"], HANDS()), "names no part of the model")); }
    #[test] fn no_model_parts_known_means_no_check() { let e = errs(&[], HANDS()); assert!(e == ["SKIP"] || e.iter().all(|x| !x.contains("mark")), "{:?}", e); }
}

/// The developers' excavator drop (README_format2_excavator.md): the crawler_excavator example and its bucket item must pass on staging, stable must refuse
/// what only the new README has, and each new rule must catch the one thing broken.
#[cfg(test)]
mod excavator_tests {
    use super::*;
    use serde_json::json;
    const ROOT: &str = "../../Ref/official/examples_f2/crawler_excavator";
    fn errs(idx: usize, branch: &str, f: impl Fn(&mut Value)) -> Vec<String> {
        let dir = Path::new(ROOT); if !dir.is_dir() { return vec!["SKIP".into()]; }
        let mt: toml::Value = std::fs::read_to_string(dir.join("mod.toml")).unwrap().parse().unwrap(); let mt = serde_json::to_value(&mt).unwrap();
        let id = mt["item"][idx]["id"].as_str().unwrap().to_string();
        let it: toml::Value = std::fs::read_to_string(dir.join(mt["item"][idx]["file"].as_str().unwrap())).unwrap().parse().unwrap();
        let mut item = serde_json::to_value(&it).unwrap(); f(&mut item);
        let schema: Value = crate::check::test_schema(); let files = HashMap::new();
        let ctx = Ctx { schema: &schema, parts: vec![], areas: None, mod_dir: Some(dir), files: &files, branch, rig: None };
        check(&item, &mt, &id, &ctx).iter().filter(|x| x["level"] == "error").map(|x| x["msg"].as_str().unwrap().to_string()).collect()
    }
    fn ex(f: impl Fn(&mut Value)) -> Vec<String> { errs(0, "staging", f) }
    fn has(e: &[String], n: &str) -> bool { e == ["SKIP"] || e.iter().any(|x| x.contains(n)) }
    #[test] fn the_excavator_passes_on_staging() { let e = ex(|_| {}); assert!(e == ["SKIP"] || e.is_empty(), "{:?}", e); }
    #[test] fn its_bucket_item_passes_on_staging() { let e = errs(1, "staging", |_| {}); assert!(e == ["SKIP"] || e.is_empty(), "{:?}", e); }
    #[test] fn the_excavator_is_only_for_staging() {
        let e = errs(0, "stable", |_| {});
        for what in ["[[plane]]", "[coupler]", "[[hose]]", "turns", "rise_s", "grip_friction", "tool_coat", "keeps"] { assert!(has(&e, what), "{} not refused on stable: {:?}", what, e); }
        let b = errs(1, "stable", |_| {}); assert!(has(&b, "[s_pins]") && has(&b, "bevel"), "{:?}", b);
    }
    // inertia_box entries
    #[test] fn an_inertia_box_entry_may_turn() { let e = ex(|i| { i["body"][2]["inertia_box"] = json!([{"box": [1.0, 1.0, 1.0], "at": [0.0, 1.0, 0.0], "rot_deg": [10.0, 0.0, 0.0]}]); i["body"][2].as_object_mut().unwrap().remove("inertia"); }); assert!(e == ["SKIP"] || !e.iter().any(|x| x.contains("rot_deg") || x.contains("inertia_box takes")), "{:?}", e); }
    #[test] fn an_inertia_box_turn_is_three_angles() { assert!(has(&ex(|i| { i["body"][2]["inertia_box"] = json!([{"box": [1.0, 1.0, 1.0], "at": [0.0, 1.0, 0.0], "rot_deg": [10.0, 0.0]}]); i["body"][2].as_object_mut().unwrap().remove("inertia"); }), "three angles")); }
    #[test] fn an_inertia_box_entry_has_three_keys() { assert!(has(&ex(|i| { i["body"][2]["inertia_box"] = json!([{"box": [1.0, 1.0, 1.0], "at": [0.0, 1.0, 0.0], "spin": 1}]); i["body"][2].as_object_mut().unwrap().remove("inertia"); }), "not spin")); }
    #[test] fn an_inertia_box_turn_is_staging_only() { assert!(has(&errs(0, "stable", |i| { i["body"][2]["inertia_box"] = json!([{"box": [1.0, 1.0, 1.0], "at": [0.0, 1.0, 0.0], "rot_deg": [10.0, 0.0, 0.0]}]); i["body"][2].as_object_mut().unwrap().remove("inertia"); }), "rot_deg")); }
    // the seat's chase focus
    #[test] fn the_chase_focus_looks_toward_a_point() { let e = ex(|_| {}); assert!(e == ["SKIP"] || e.is_empty(), "{:?}", e); }
    #[test] fn toward_needs_its_three_keys() { assert!(has(&ex(|i| { i["seat"][0]["chase_focus"]["toward"].as_object_mut().unwrap().remove("share"); }), "all three required")); }
    #[test] fn toward_share_is_a_fraction() { assert!(has(&ex(|i| i["seat"][0]["chase_focus"]["toward"]["share"] = json!(1.5)), "all three required")); }
    #[test] fn toward_names_a_body() { assert!(has(&ex(|i| i["seat"][0]["chase_focus"]["toward"]["body"] = json!("nothing")), "names no [[body]]")); }
    #[test] fn the_focus_body_is_a_body() { assert!(has(&ex(|i| i["seat"][0]["chase_focus"]["body"] = json!("nothing")), "names no [[body]]")); }
    #[test] fn the_focus_is_not_up_in_the_clouds() { assert!(has(&ex(|i| i["seat"][0]["chase_focus"]["up"] = json!(9.0)), "up is -5 to 5")); }
    #[test] fn toward_is_staging_only() { assert!(has(&errs(0, "stable", |_| {}), "chase_focus toward")); }
    // planes
    #[test] fn a_plane_needs_hinges_about_its_normal() { assert!(has(&ex(|i| i["plane"][0]["normal"] = json!([0.0, 1.0, 0.0])), "does not lie along the plane's normal")); }
    #[test] fn a_plane_is_not_across_a_slider() { assert!(has(&ex(|i| { i["joint"][2]["kind"] = json!("slider"); }), "is not a hinge")); }
    #[test] fn one_plane_a_pair() { assert!(has(&ex(|i| { let p = i["plane"][0].clone(); let mut q = p.clone(); q["name"] = json!("again"); i["plane"] = json!([p, q]); }), "one plane a pair")); }
    #[test] fn a_plane_names_two_different_bodies() { assert!(has(&ex(|i| i["plane"][0]["child"] = i["plane"][0]["parent"].clone()), "two different bodies")); }
    // joints
    #[test] fn a_hinge_that_turns_has_no_stops() { assert!(has(&ex(|i| { i["joint"][0]["min_deg"] = json!(-10); i["joint"][0]["max_deg"] = json!(10); }), "has no min_deg")); }
    #[test] fn a_slider_does_not_turn() { assert!(has(&ex(|i| { i["joint"][1]["kind"] = json!("slider"); i["joint"][1]["turns"] = json!(true); }), "turns is a hinge's")); }
    #[test] fn stops_that_miss_zero_need_a_start() { assert!(has(&ex(|i| { i["joint"][2].as_object_mut().unwrap().remove("start_deg"); }), "start_deg is required")); }
    #[test] fn stops_are_at_most_350_apart() { assert!(has(&ex(|i| { i["joint"][1]["min_deg"] = json!(-200); i["joint"][1]["max_deg"] = json!(200); }), "350")); }
    // bodies
    #[test] fn bears_takes_an_edge_in_range() { assert!(has(&ex(|i| i["body"][2]["bears"] = json!({"edge": 0.9})), "bears.edge")); }
    #[test] fn bears_takes_no_other_key() { assert!(has(&ex(|i| i["body"][2]["bears"] = json!({"width": 1.0})), "bears.width")); }
    #[test] fn the_coupler_body_states_no_shape() { assert!(has(&ex(|i| i["body"][5]["shape"] = json!([{"box": [0.1, 0.1, 0.1]}])), "states no shape")); }
    #[test] fn meets_names_earlier_bodies_only() { assert!(has(&ex(|i| i["body"][5]["meets"] = json!(["coupler"])), "written before")); }
    #[test] fn grip_friction_is_in_range() { assert!(has(&ex(|i| i["body"][4]["grip_friction"] = json!(50)), "grip_friction")); }
    // the coupler
    #[test] fn a_coupler_needs_a_seat() { assert!(has(&ex(|i| { i.as_object_mut().unwrap().remove("seat"); }), "needs a seat")); }
    #[test] fn a_coupler_is_not_beside_a_bracket() { assert!(has(&ex(|i| i["bracket"] = json!({"body": "coupler"})), "not both")); }
    #[test] fn the_couplers_ram_is_on_its_hinge() { assert!(has(&ex(|i| { let n = i["ram"][0]["name"].clone(); i["coupler"]["ram"] = n; }), "on the coupler's hinge")); }
    #[test] fn the_couplers_ram_takes_no_hung_reach() { assert!(has(&ex(|i| { let n = i["coupler"]["ram"].as_str().unwrap().to_string(); for r in i["ram"].as_array_mut().unwrap() { if r["name"] == n.as_str() { r["hung_reach"] = json!(2.0); } } }), "hung_reach")); }
    #[test] fn a_coupler_start_is_one_of_three() { assert!(has(&ex(|i| i["coupler"]["start"] = json!("breaker")), "start")); }
    #[test] fn a_servo_on_a_coupler_needs_keeps() { assert!(has(&ex(|i| { i["grade_hold"][0]["servo"].as_object_mut().unwrap().remove("keeps"); }), "needs keeps")); }
    // the tool
    #[test] fn the_s_pins_stand_a_pitch_apart() { assert!(has(&errs(1, "staging", |i| i["s_pins"]["pins"] = json!([[0.0, 0.0, 0.0], [0.0, 0.0, 0.5]])), "0.678")); }
    #[test] fn a_tool_is_not_a_hooked_attachment_too() { assert!(has(&errs(1, "staging", |i| i["hooks"] = json!({"bar": [0.0, 0.0, 0.0], "ear_x": 0.5, "seat_radius": 0.05})), "not both")); }
    #[test] fn a_tool_without_a_bucket_is_a_claw_on_staging_only() {
        let no_bucket = |i: &mut Value| { i.as_object_mut().unwrap().remove("bucket"); };
        assert!(!has(&errs(1, "staging", no_bucket), "must have [bucket]"));
        assert!(has(&errs(1, "stable", no_bucket), "must have [bucket]"));
    }
    #[test] fn a_bevelled_box_may_be_thin_but_a_plain_one_may_not() { assert!(has(&errs(1, "staging", |i| { i["body"][0]["shape"][0]["box"] = json!([0.5, 0.005, 0.5]); i["body"][0]["shape"][0].as_object_mut().unwrap().remove("bevel"); }), "at least 0.02")); }
    // hoses
    #[test] fn a_hose_leaves_its_fitting_along_a_direction() { assert!(has(&ex(|i| i["hose"][0]["out"] = json!([0.0, 0.0, 0.0])), "not zero")); }
    #[test] fn a_hose_guard_colour_needs_a_guard() { assert!(has(&ex(|i| { i["hose"][0]["guard"] = json!(false); i["hose"][0]["guard_color"] = json!([1.0, 0.0, 0.0]); }), "only with guard")); }
    #[test] fn the_hoses_together_are_at_most_64_m() { assert!(has(&ex(|i| { for h in i["hose"].as_array_mut().unwrap() { h["length"] = json!(4.0); } }), "at most 64")); }
    #[test] fn hoses_need_a_model() { assert!(has(&ex(|i| { i.as_object_mut().unwrap().remove("model"); }), "need [model]")); }
    // pumps, rams, screen, klonk, drive
    #[test] fn relief_load_needs_a_drive() { assert!(has(&ex(|i| { i["pump"][0].as_object_mut().unwrap().remove("drive"); }), "relief_load needs drive")); }
    #[test] fn swash_needs_power() { assert!(has(&ex(|i| { i["pump"][0].as_object_mut().unwrap().remove("power"); }), "swash_s needs power")); }
    #[test] fn own_flow_needs_a_pump_with_power() { assert!(has(&ex(|i| { i["pump"][0].as_object_mut().unwrap().remove("power"); i["pump"][0].as_object_mut().unwrap().remove("swash_s"); }), "own_flow needs a pump that states power")); }
    #[test] fn a_grip_hold_is_not_with_a_brake() { assert!(has(&ex(|i| { for r in i["ram"].as_array_mut().unwrap() { if r.get("grip_hold_deg").is_some() { r["brake"] = json!(1000000); } } }), "not with brake")); }
    #[test] fn the_dig_screen_needs_marks() { assert!(has(&ex(|i| { i["screen"][0].as_object_mut().unwrap().remove("marks"); }), "needs marks")); }
    #[test] fn the_dig_screen_has_no_needle() { assert!(has(&ex(|i| i["screen"][0]["needle"] = json!("dial")), "grade page")); }
    #[test] fn slam_keys_need_a_coupler_or_pinned() { assert!(has(&ex(|i| { i.as_object_mut().unwrap().remove("coupler"); i["grade_hold"] = json!([]); i.as_object_mut().unwrap().remove("screen"); }), "needs pinned = true or a [coupler]")); }
    #[test] fn a_drive_range_is_share_or_speed_not_both() { assert!(has(&ex(|i| i["hydrostatic_drive"][0]["range"]["share"] = json!("travel.value")), "one of the two")); }
}

#[cfg(test)]
mod excavator_driver_tests {
    use super::*;
    use serde_json::json;
    fn errs(branch: &str, f: impl Fn(&mut Value)) -> Vec<String> {
        let dir = Path::new("../../Ref/official/examples_f2/crawler_excavator"); if !dir.is_dir() { return vec!["SKIP".into()]; }
        let mt: toml::Value = std::fs::read_to_string(dir.join("mod.toml")).unwrap().parse().unwrap(); let mt = serde_json::to_value(&mt).unwrap();
        let it: toml::Value = std::fs::read_to_string(dir.join(mt["item"][0]["file"].as_str().unwrap())).unwrap().parse().unwrap();
        let mut item = serde_json::to_value(&it).unwrap(); f(&mut item);
        let schema: Value = crate::check::test_schema(); let files = HashMap::new();
        let ps = ["cab_stick_l", "cab_stick_l_grip", "cab_stick_l_grip_thumb", "cab_stick_l_grip_thumb_roll", "cab_roller_l", "cab_stick_r", "cab_stick_r_grip", "cab_stick_r_grip_thumb", "cab_stick_r_grip_thumb_roll", "cab_roller_r"].iter().map(|n| PartInfo { name: n.to_string(), parent: None }).collect();
        let ctx = Ctx { schema: &schema, parts: ps, areas: None, mod_dir: Some(dir), files: &files, branch, rig: None };
        check(&item, &mt, "crawler_excavator", &ctx).iter().filter(|x| x["level"] == "error" && x["where"] == "driver").map(|x| x["msg"].as_str().unwrap().to_string()).collect()
    }
    fn has(e: &[String], n: &str) -> bool { e == ["SKIP"] || e.iter().any(|x| x.contains(n)) }
    #[test] fn the_examples_rollers_and_thumbs_pass() { let e = errs("staging", |_| {}); assert!(e == ["SKIP"] || e.iter().all(|x| !x.contains("roller") && !x.contains("thumb")), "{:?}", e); }
    #[test] fn a_roller_needs_a_known_part() { assert!(has(&errs("staging", |i| i["driver"][0]["hands"][0]["roller"] = json!("nope")), "names no part")); }
    #[test] fn a_roller_needs_a_grip_hand() { assert!(has(&errs("staging", |i| i["driver"][0]["hands"][0]["mark"] = json!("palm")), "belong to a hand on a grip")); }
    #[test] fn a_thumb_needs_four_angles() { assert!(has(&errs("staging", |i| i["driver"][0]["hands"][0]["thumb"]["angles"] = json!([1.0, 2.0])), "angles = [across")); }
    #[test] fn a_thumb_figure_is_within_180() { assert!(has(&errs("staging", |i| i["driver"][0]["hands"][1]["thumb"]["twist"] = json!(200.0)), "-180..180")); }
    #[test] fn the_hands_roller_is_staging_only() { assert!(has(&errs("stable", |_| {}), "is not in the stable build")); }
}

/// The drawbar drop (staging build a6b08be93651): a towed machine, a container's box and gate, a cutting body's `push`, a road drive's range box.
#[cfg(test)]
mod drawbar_tests {
    use super::*;
    use serde_json::json;
    const ROOT: &str = "../../Ref/official/examples_f2/tipping_trailer";
    fn errs(branch: &str, f: impl Fn(&mut Value)) -> Vec<String> {
        let dir = Path::new(ROOT); if !dir.is_dir() { return vec!["SKIP".into()]; }
        let mt: toml::Value = std::fs::read_to_string(dir.join("mod.toml")).unwrap().parse().unwrap(); let mt = serde_json::to_value(&mt).unwrap();
        let id = mt["item"][0]["id"].as_str().unwrap().to_string();
        let it: toml::Value = std::fs::read_to_string(dir.join(mt["item"][0]["file"].as_str().unwrap())).unwrap().parse().unwrap();
        let mut item = serde_json::to_value(&it).unwrap(); f(&mut item);
        let schema: Value = crate::check::test_schema(); let files = HashMap::new();
        let ctx = Ctx { schema: &schema, parts: vec![], areas: None, mod_dir: Some(dir), files: &files, branch, rig: None };
        check(&item, &mt, &id, &ctx).iter().filter(|x| x["level"] == "error").map(|x| x["msg"].as_str().unwrap().to_string()).collect()
    }
    fn ex(f: impl Fn(&mut Value)) -> Vec<String> { errs("staging", f) }
    fn has(e: &[String], n: &str) -> bool { e == ["SKIP"] || e.iter().any(|x| x.contains(n)) }
    #[test] fn the_trailer_passes_on_staging() { let e = ex(|_| {}); assert!(e == ["SKIP"] || e.is_empty(), "{:?}", e); }
    #[test] fn the_trailer_is_only_for_staging() {
        let e = errs("stable", |_| {});
        for what in ["tow_eye", "a container's box", "a container's gate", "cut.push"] { assert!(has(&e, what), "{} not refused on stable: {:?}", what, e); }
    }
    // the tow eye (it replaced the drawbar)
    #[test] fn a_trailer_has_no_seat() { assert!(has(&ex(|i| i["seat"] = json!([{"name": "cab", "body": "frame"}])), "a towed machine has no [[seat]]")); }
    #[test] fn a_trailer_has_no_tracks() { assert!(has(&ex(|i| i["track_pair"] = json!([{"name": "t"}])), "has no [[track_pair]]")); }
    #[test] fn the_eye_is_ahead_of_the_frame() { assert!(has(&ex(|i| i["tow_eye"]["eye"] = json!([0.0, 0.55, -1.0])), "the eye's z is over 0")); }
    #[test] fn the_jack_names_a_slider_from_the_frame_straight_down() {
        assert!(has(&ex(|i| i["tow_eye"]["jack"] = json!("nothing")), "names no [[joint]]"));
        assert!(has(&ex(|i| i["tow_eye"]["jack"] = json!("tip")), "is a slider"));
        assert!(has(&ex(|i| i["joint"][2]["axis"] = json!([0.0, 1.0, 0.0])), "axis straight down"));
        assert!(has(&ex(|i| i["joint"][2]["parent"] = json!("bed")), "hangs from the root"));
    }
    #[test] fn nothing_hangs_from_the_jacks_leg() { assert!(has(&ex(|i| { let mut j = i["joint"][1].clone(); j["name"] = json!("on_leg"); j["parent"] = json!("jack"); j["child"] = json!("tailgate"); let mut js = i["joint"].as_array().unwrap().clone(); js.retain(|x| x["name"] != "gate"); js.push(j); i["joint"] = json!(js); }), "nothing hangs from the jack's leg")); }
    #[test] fn a_drawbar_is_refused_naming_the_tow_eye() { assert!(has(&ex(|i| i["drawbar"] = json!({"eye": [0.0, 0.5, 3.0]})), "replaced by [tow_eye]")); }
    #[test] fn the_brake_torque_is_the_tow_eyes() { assert!(has(&ex(|i| { i.as_object_mut().unwrap().remove("tow_eye"); }), "brake_torque is only beside [tow_eye]")); }
    #[test] fn an_outlets_ram_may_have_an_ask_and_only_the_spools_has_none() { assert!(!has(&ex(|i| i["ram"][1]["ask"] = json!("jack.value")), "outlets ram")); }
    #[test] fn one_outlets_ram_an_item() { assert!(has(&ex(|i| { let mut r = i["ram"][1].clone(); r["name"] = json!("another"); r["joint"] = json!("gate"); i["ram"] = json!([i["ram"][0].clone(), i["ram"][1].clone(), r]); }), "one outlets ram an item")); }
    #[test] fn an_outlets_ram_needs_a_tow_eye() { assert!(has(&ex(|i| { i.as_object_mut().unwrap().remove("tow_eye"); }), "needs a [tow_eye]")); }
    #[test] fn a_hand_ram_is_for_the_newest_build_only() { assert!(has(&errs("stable", |_| {}), "pump = \"hand\"")); }
    #[test] fn a_pump_is_not_named_hand() { assert!(has(&ex(|i| i["ram"][0]["pump"] = json!("nowhere")), "names no [[pump]]")); }
    #[test] fn a_trailer_may_stand_on_two_axle_lines() { assert!(!has(&ex(|i| { let mut a = i["axle"][0].clone(); a["name"] = json!("tag"); a["z"] = json!(-1.25); i["axle"][0]["z"] = json!(1.25); i["axle"] = json!([i["axle"][0].clone(), a]); i.as_object_mut().unwrap().remove("bogie"); }), "axle line")); }
    #[test] fn the_axle_line_is_at_the_frames_origin() { assert!(has(&ex(|i| { i["axle"][0]["z"] = json!(1.5); i["axle"][1]["z"] = json!(0.5); }), "the line's z is 0")); }
    #[test] fn the_hubs_stand_a_radius_up() { assert!(has(&ex(|i| { i["axle"][0]["y"] = json!(0.5); i["axle"][1]["y"] = json!(0.5); }), "radius up")); }
    #[test] fn the_tyres_are_on_the_frame() { assert!(has(&ex(|i| i["axle"][0]["mount"] = json!("strut")), "tyre-mounted")); }
    // a container's box and gate
    #[test] fn a_box_is_five_figures() { assert!(has(&ex(|i| { i["container"][0]["box"].as_object_mut().unwrap().remove("rear_z"); }), "all five required")); }
    #[test] fn a_box_has_a_size() { assert!(has(&ex(|i| i["container"][0]["box"]["top_y"] = json!(0.93)), "at least 0.05 m")); }
    #[test] fn a_box_states_no_crown() { assert!(has(&ex(|i| i["container"][0]["crown"] = json!(1.0)), "states no crown")); }
    #[test] fn a_hopper_needs_its_crown_and_rise() {
        let e = ex(|i| { i["container"][0].as_object_mut().unwrap().remove("box"); i["container"][0].as_object_mut().unwrap().remove("gate"); i["body"][1]["shape"] = json!([{"hopper": {"floor_half_width": 1.0, "rail_half_width": 1.1, "floor_y": 0.9, "knee_y": 1.0, "rail_y": 1.5, "front_z": 2.5, "chute_z": -1.0, "lip_z": -1.7, "lip_rise": 0.1, "front_lean_deg": 0.0, "thickness": 0.05}}]); });
        assert!(has(&e, "crown is required with a hopper") && has(&e, "load_rise is required with a hopper"), "{:?}", e);
    }
    #[test] fn a_gate_needs_its_tip() { assert!(has(&ex(|i| { i["container"][0].as_object_mut().unwrap().remove("tip"); }), "needs the container's tip hinge")); }
    #[test] fn a_gate_hangs_from_the_container() { assert!(has(&ex(|i| i["joint"][1]["parent"] = json!("frame")), "hangs from the container's body")); }
    #[test] fn no_ram_on_a_gate() { assert!(has(&ex(|i| { let mut r = i["ram"][0].clone(); r["name"] = json!("gate_ram"); r["joint"] = json!("gate"); i["ram"] = json!([i["ram"][0].clone(), r]); }), "no ram goes on a gate's hinge")); }
    #[test] fn a_gate_unlatches_before_the_bed_is_fully_up() { assert!(has(&ex(|i| i["container"][0]["gate"]["latch_deg"] = json!(60)), "latch_deg stands under")); }
    #[test] fn a_gate_opens_within_its_travel() { assert!(has(&ex(|i| i["container"][0]["gate"]["open_deg"] = json!(120)), "gate is {") || has(&ex(|i| i["container"][0]["gate"]["open_deg"] = json!(95)), "open_deg is under")); }
    #[test] fn a_gate_names_a_hinge() { assert!(has(&ex(|i| i["container"][0]["gate"]["joint"] = json!("nothing")), "names no hinge")); }
    #[test] fn a_gate_and_a_tailgate_not_both() { assert!(has(&ex(|i| i["tailgate"] = json!([{"name": "tg", "container": "bed"}])), "a gate or a [[tailgate]]")); }
    // a cutting body
    #[test] fn push_is_true_or_false() { assert!(has(&ex(|i| i["body"][1]["cut"]["push"] = json!(3)), "cut.push is true or false")); }
}

/// The rock claw drop (build 6b14b4017d86): a tool or attachment with several bodies on joints, rams the carrier's pump feeds, controls that follow the game's by
/// `like`, a `[catch]`, `[s_pins] stand_deg` and `[wheels] ride_damping`. The excavator example's third item is the worked claw.
#[cfg(test)]
mod claw_tests {
    use super::*;
    use serde_json::json;
    const ROOT: &str = "../../Ref/official/examples_f2/crawler_excavator";
    /// (errors, warnings) of item `idx` of the excavator mod (0 the excavator, 1 its bucket, 2 the claw) after `f`, on `branch`.
    fn run(idx: usize, branch: &str, f: impl Fn(&mut Value)) -> Option<(Vec<String>, Vec<String>)> {
        let dir = Path::new(ROOT); if !dir.is_dir() { return None; }
        let mt: toml::Value = std::fs::read_to_string(dir.join("mod.toml")).unwrap().parse().unwrap(); let mt = serde_json::to_value(&mt).unwrap();
        let Some(it) = mt["item"].get(idx) else { return None };
        let id = it["id"].as_str().unwrap().to_string();
        let t: toml::Value = std::fs::read_to_string(dir.join(it["file"].as_str().unwrap())).unwrap().parse().unwrap();
        let mut item = serde_json::to_value(&t).unwrap(); f(&mut item);
        let schema: Value = crate::check::test_schema(); let files = HashMap::new();
        let ctx = Ctx { schema: &schema, parts: vec![], areas: None, mod_dir: Some(dir), files: &files, branch, rig: None };
        let all = check(&item, &mt, &id, &ctx);
        let pick = |lv: &str| all.iter().filter(|x| x["level"] == lv).map(|x| x["msg"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        Some((pick("error"), pick("warn")))
    }
    fn errs(branch: &str, f: impl Fn(&mut Value)) -> Vec<String> { run(2, branch, f).map(|r| r.0).unwrap_or_else(|| vec!["SKIP".into()]) }
    fn warns(f: impl Fn(&mut Value)) -> Vec<String> { run(2, "staging", f).map(|r| r.1).unwrap_or_else(|| vec!["SKIP".into()]) }
    fn has(e: &[String], n: &str) -> bool { e == ["SKIP"] || e.iter().any(|x| x.contains(n)) }
    fn clean(e: &[String]) -> bool { e == ["SKIP"] || e.is_empty() }

    #[test] fn the_rock_claw_passes_on_staging() { let e = errs("staging", |_| {}); assert!(clean(&e), "{:?}", e); }
    #[test] fn the_claw_is_refused_on_stable() {
        let e = errs("stable", |_| {});
        assert!(has(&e, "catch") && has(&e, "like"), "{:?}", e);
    }
    // what an attachment may have
    #[test] fn an_attachment_has_no_seat() { assert!(has(&errs("staging", |i| i["seat"] = json!([{"name": "cab", "body": "frame"}])), "has no [seat]")); }
    #[test] fn an_attachment_has_no_engine_or_pump() {
        assert!(has(&errs("staging", |i| i["engine"] = json!([{"name": "e"}])), "has no [engine]"));
        assert!(has(&errs("staging", |i| i["pump"] = json!([{"name": "p"}])), "has no [pump]"));
    }
    #[test] fn an_attachment_has_no_lamp() { assert!(has(&errs("staging", |i| i["lamp"] = json!([{"part": "frame"}])), "has no [lamp]")); }
    #[test] fn an_attachments_ram_names_no_pump() { assert!(has(&errs("staging", |i| i["ram"][0]["pump"] = json!("main")), "name no pump")); }
    #[test] fn an_attachment_has_no_select() { assert!(has(&errs("staging", |i| i["control"][0] = json!({"name": "range", "kind": "select", "positions": [0.5, 1.0]})), "no select")); }
    #[test] fn an_attachment_has_no_cab_script() { assert!(has(&errs("staging", |i| i["scripts"] = json!({"cab": "x.luau"})), "no cab script")); }
    #[test] fn a_machine_still_needs_a_pump_for_a_rams_ask() {
        let e = run(0, "staging", |i| { i["ram"][0].as_object_mut().unwrap().remove("pump"); }).map(|r| r.0).unwrap_or_else(|| vec!["SKIP".into()]);
        assert!(has(&e, "an ask but no pump"), "{:?}", e);
    }
    #[test] fn a_stable_attachment_is_one_body_with_no_joints() {
        // the older build's rule, kept for stable: the bucket tool passes, a second body does not
        let e = run(1, "stable", |i| { let b = i["body"][0].clone(); i["body"].as_array_mut().unwrap().push(b); }).map(|r| r.0).unwrap_or_else(|| vec!["SKIP".into()]);
        assert!(has(&e, "is one body") || e == ["SKIP"], "{:?}", e);
    }
    // controls that follow the game's
    #[test] fn like_is_a_text_of_1_to_64_bytes() { assert!(has(&errs("staging", |i| i["control"][0]["like"] = json!("")), "1 to 64 bytes")); }
    #[test] fn like_replaces_the_bindings() { assert!(has(&errs("staging", |i| i["control"][0]["key"] = json!("W / S")), "in place of key, pad and stick")); }
    #[test] fn like_is_not_a_travel_control() { assert!(has(&errs("staging", |i| i["control"][0]["like"] = json!("machines.drive")), "travel control")); }
    // the catch
    #[test] fn the_catch_needs_its_body_and_two_jaws() {
        assert!(has(&errs("staging", |i| i["catch"]["on"] = json!("nothing")), "names no [[body]]"));
        assert!(has(&errs("staging", |i| i["catch"]["jaws"] = json!(["jaw_a"])), "two bodies"));
        assert!(has(&errs("staging", |i| i["catch"]["jaws"] = json!(["jaw_a", "jaw_a"])), "two different bodies"));
        assert!(has(&errs("staging", |i| i["catch"]["jaws"] = json!(["jaw_a", "nothing"])), "names no [[body]]"));
    }
    #[test] fn a_jaw_is_not_the_body_it_hangs_on() { assert!(has(&errs("staging", |i| i["catch"]["jaws"] = json!(["jaw_a", "rotor"])), "a jaw hangs on it")); }
    #[test] fn the_catch_figures_stay_in_range() {
        assert!(has(&errs("staging", |i| i["catch"]["grip_s"] = json!(9.0)), "grip_s"));
        assert!(has(&errs("staging", |i| i["catch"]["squeeze_share"] = json!(2.0)), "squeeze_share"));
        assert!(has(&errs("staging", |i| i["catch"]["grip_lead"] = json!(0.0)), "grip_lead"));
        assert!(has(&errs("staging", |i| i["catch"]["mass"] = json!(-1.0)), "mass"));
    }
    #[test] fn a_catch_belongs_to_an_attachment() { assert!(has(&run(0, "staging", |i| i["catch"] = json!({"on": "base", "jaws": ["boom", "stick"]})).map(|r| r.0).unwrap_or_else(|| vec!["SKIP".into()]), "needs [hooks] or [s_pins]")); }
    #[test] fn a_jaw_without_its_ram_is_a_warning() {
        let w = warns(|i| { i["ram"].as_array_mut().unwrap().retain(|r| r["joint"] != "jaw_a"); });
        assert!(has(&w, "no [[ram]] on joint 'jaw_a'"), "{:?}", w);
    }
    #[test] fn jaws_that_open_or_turn_the_same_way_are_warnings() {
        let w = warns(|i| { for j in i["joint"].as_array_mut().unwrap() { if j["name"] == "jaw_a" { let a: Vec<f64> = j["axis"].as_array().unwrap().iter().map(|x| -x.as_f64().unwrap()).collect(); j["axis"] = json!(a); } } });
        assert!(has(&w, "hinges are about") && has(&w, "opens as its angle rises"), "{:?}", w);
        assert!(warns(|_| {}).iter().all(|m| !m.contains("opens as its angle")), "the official claw closes");
    }
    #[test] fn a_jaw_off_the_catch_body_is_a_warning() {
        let w = warns(|i| { for j in i["joint"].as_array_mut().unwrap() { if j["name"] == "jaw_a" { j["parent"] = json!("frame"); } } });
        assert!(has(&w, "hangs on 'frame'"), "{:?}", w);
    }
    // the new keys
    #[test] fn stand_deg_is_a_turn_of_at_most_180() { assert!(has(&errs("staging", |i| i["s_pins"]["stand_deg"] = json!(270.0)), "stand_deg")); }
    #[test] fn ride_damping_is_0_to_2_and_not_on_stable() {
        let truck = Path::new("../../Ref/official/examples_f2/flatbed_truck");
        if !truck.is_dir() { return; }
        let mt: toml::Value = std::fs::read_to_string(truck.join("mod.toml")).unwrap().parse().unwrap(); let mt = serde_json::to_value(&mt).unwrap();
        let t: toml::Value = std::fs::read_to_string(truck.join(mt["item"][0]["file"].as_str().unwrap())).unwrap().parse().unwrap();
        let schema: Value = crate::check::test_schema(); let files = HashMap::new();
        let run = |branch: &str, v: f64| {
            let mut item = serde_json::to_value(&t).unwrap(); item["wheels"]["ride_damping"] = json!(v);
            let ctx = Ctx { schema: &schema, parts: vec![], areas: None, mod_dir: Some(truck), files: &files, branch, rig: None };
            check(&item, &mt, mt["item"][0]["id"].as_str().unwrap(), &ctx).iter().filter(|x| x["level"] == "error").map(|x| x["msg"].as_str().unwrap().to_string()).collect::<Vec<_>>()
        };
        assert!(run("staging", 0.3).iter().all(|e| !e.contains("ride_damping")), "{:?}", run("staging", 0.3));
        assert!(run("staging", 3.0).iter().any(|e| e.contains("ride_damping")));
        assert!(run("stable", 0.3).iter().any(|e| e.contains("ride_damping")));
    }
}

/// The staging update of 2026-12-19: posed joints and parts, panels, values, belts, intakes, shakers, the jaw, a seatless engine's run, a container's own hopper and
/// mouth. The wheeled crusher is the worked example (one item).
#[cfg(test)]
mod crusher_tests {
    use super::*;
    use serde_json::json;
    const ROOT: &str = "../../Ref/official/examples_f2/wheeled_crusher";
    fn run(branch: &str, f: impl Fn(&mut Value)) -> Option<(Vec<String>, Vec<String>)> {
        let dir = Path::new(ROOT); if !dir.is_dir() { return None; }
        let mt: toml::Value = std::fs::read_to_string(dir.join("mod.toml")).unwrap().parse().unwrap(); let mt = serde_json::to_value(&mt).unwrap();
        let id = mt["item"][0]["id"].as_str().unwrap().to_string();
        let t: toml::Value = std::fs::read_to_string(dir.join(mt["item"][0]["file"].as_str().unwrap())).unwrap().parse().unwrap();
        let mut item = serde_json::to_value(&t).unwrap(); f(&mut item);
        let schema: Value = crate::check::test_schema(); let files = HashMap::new();
        let ctx = Ctx { schema: &schema, parts: vec![], areas: None, mod_dir: Some(dir), files: &files, branch, rig: None };
        let all = check(&item, &mt, &id, &ctx);
        let pick = |lv: &str| all.iter().filter(|x| x["level"] == lv).map(|x| x["msg"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        Some((pick("error"), pick("warn")))
    }
    fn errs(branch: &str, f: impl Fn(&mut Value)) -> Vec<String> { run(branch, f).map(|r| r.0).unwrap_or_else(|| vec!["SKIP".into()]) }
    fn ex(f: impl Fn(&mut Value)) -> Vec<String> { errs("staging", f) }
    fn has(e: &[String], n: &str) -> bool { e == ["SKIP"] || e.iter().any(|x| x.contains(n)) }

    /// The crusher checked with its rig file's text changed.
    fn with_rig(edit: impl Fn(&str) -> String) -> Vec<String> {
        let dir = Path::new(ROOT); if !dir.is_dir() { return vec!["SKIP".into()]; }
        let mt: toml::Value = std::fs::read_to_string(dir.join("mod.toml")).unwrap().parse().unwrap(); let mt = serde_json::to_value(&mt).unwrap();
        let id = mt["item"][0]["id"].as_str().unwrap().to_string();
        let t: toml::Value = std::fs::read_to_string(dir.join(mt["item"][0]["file"].as_str().unwrap())).unwrap().parse().unwrap();
        let item = serde_json::to_value(&t).unwrap();
        let rig = item["model"]["rig"].as_str().unwrap().to_string();
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let tmp = std::env::temp_dir().join(format!("dt-rig-{}-{}.toml", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        std::fs::write(&tmp, edit(&std::fs::read_to_string(dir.join(&rig)).unwrap())).unwrap();
        let mut files = HashMap::new(); files.insert(rig, tmp);
        let schema: Value = crate::check::test_schema();
        let ctx = Ctx { schema: &schema, parts: vec![], areas: None, mod_dir: Some(dir), files: &files, branch: "staging", rig: None };
        check(&item, &mt, &id, &ctx).iter().filter(|x| x["level"] == "error").map(|x| x["msg"].as_str().unwrap().to_string()).collect()
    }
    #[test] fn a_belt_loop_without_its_drive_support_is_refused() { assert!(has(&with_rig(|t| t.replace("kind = \"drive\"", "kind = \"idler\"")), "no \"drive\" support")); }
    #[test] fn a_belt_loop_with_two_segments_is_refused() {
        assert!(has(&with_rig(|t| format!("{}\n[[main_segment]]\nnode = \"a\"\nindex = 900\n", t.replace("[[main_segment]]", "[[other_segment]]"))), "at least 3"));
    }
    #[test] fn a_rig_file_is_not_named_workshop_toml() { assert!(has(&ex(|i| i["model"]["rig"] = json!("workshop.toml")), "'workshop.toml' is the file the game writes")); }
    #[test] fn needs_build_in_a_mod_is_warned_of() {
        let schema: Value = crate::check::test_schema(); let files = HashMap::new();
        let ctx = Ctx { schema: &schema, parts: vec![], areas: None, mod_dir: None, files: &files, branch: "staging", rig: None };
        let item = json!({"name": "T", "body": [{"name": "b", "mass": 1000, "shape": [{"box": [1.0, 1.0, 1.0], "at": [0.0, 0.0, 0.0]}]}]});
        let out = check(&item, &json!({"id": "t", "name": "T", "version": 2, "needs_build": 20263512248i64}), "t", &ctx);
        assert!(out.iter().any(|x| x["level"] == "warn" && x["msg"].as_str().unwrap_or("").contains("written by the game when it publishes a preview")), "{:?}", out);
        let out = check(&item, &json!({"id": "t", "name": "T", "version": 2}), "t", &ctx);
        assert!(!out.iter().any(|x| x["msg"].as_str().unwrap_or("").contains("needs_build")));
    }
    #[test] fn the_wheeled_crusher_passes_on_staging() { let e = ex(|_| {}); assert!(e == ["SKIP"] || e.is_empty(), "{:?}", e); }
    #[test] fn a_machine_has_at_most_32_state_slots() {
        let e = ex(|i| { let vs: Vec<Value> = (0..30).map(|n| json!({"name": format!("v{}", n)})).collect(); i["value"] = json!(vs); });
        assert!(has(&e, "state slots: a machine has at most 32"), "{:?}", e);
        let ok = ex(|i| { let vs: Vec<Value> = (0..5).map(|n| json!({"name": format!("w{}", n)})).collect(); i["value"] = json!(vs); });
        assert!(!has(&ok, "state slots") || ok == ["SKIP"], "{:?}", ok);
    }
    #[test] fn needs_build_is_a_whole_number_and_staging_only() {
        let dir = Path::new(ROOT); if !dir.is_dir() { return; }
        let mt: toml::Value = std::fs::read_to_string(dir.join("mod.toml")).unwrap().parse().unwrap(); let mt = serde_json::to_value(&mt).unwrap();
        let t: toml::Value = std::fs::read_to_string(dir.join(mt["item"][0]["file"].as_str().unwrap())).unwrap().parse().unwrap();
        let item = serde_json::to_value(&t).unwrap();
        let schema: Value = crate::check::test_schema(); let files = HashMap::new();
        let run = |branch: &str, nb: Value| {
            let mut m = mt.clone(); m["needs_build"] = nb;
            let ctx = Ctx { schema: &schema, parts: vec![], areas: None, mod_dir: Some(dir), files: &files, branch, rig: None };
            check(&item, &m, mt["item"][0]["id"].as_str().unwrap(), &ctx).iter().filter(|x| x["level"] == "error").map(|x| x["msg"].as_str().unwrap().to_string()).collect::<Vec<_>>()
        };
        assert!(!has(&run("staging", json!(20263512248i64)), "needs_build"), "a build number is fine");
        assert!(has(&run("staging", json!(0)), "needs_build is a whole number"));
        assert!(has(&run("staging", json!("new")), "needs_build is a whole number"));
        assert!(has(&run("stable", json!(20263512248i64)), "needs_build"), "stable does not read it");
    }
    #[test] fn every_new_row_is_refused_on_stable() {
        let e = errs("stable", |_| {});
        for what in ["[[panel]]", "[[value]]", "[[belt]]", "[[intake]]", "[[shaker]]", "[[jaw]]", "[[loop_voice]]", "[tow_eye]", "a posed part", "posed in a joint", "run in an engine", "a container's mouth", "a container's own hopper"] { assert!(has(&e, what), "{} not refused on stable: {:?}", what, e); }
    }
    // posed joints and parts
    #[test] fn a_posed_part_states_no_mass() { assert!(has(&ex(|i| i["body"][2]["mass"] = json!(10)), "hangs from a posed joint and states mass")); }
    #[test] fn a_posed_part_states_no_friction_or_solver() { let e = ex(|i| { i["body"][2]["friction"] = json!(0.5); i["body"][2]["solver"] = json!({"velocity_steps": 4, "position_steps": 4}); }); assert!(has(&e, "states friction") && has(&e, "states solver"), "{:?}", e); }
    #[test] fn a_posed_ram_has_no_load_keys() { assert!(has(&ex(|i| i["ram"][0]["relief"] = json!(1000000)), "is on posed joint")); }
    #[test] fn only_a_posed_joint_hangs_from_a_posed_part() { assert!(has(&ex(|i| { for j in i["joint"].as_array_mut().unwrap() { if j["name"] == "leg_rl" { j["posed"] = json!(false); } } }), "is a posed part: only a posed joint hangs from one")); }
    #[test] fn a_posed_joint_is_no_articulation() { assert!(has(&ex(|i| { i["joint"][0]["kind"] = json!("articulation"); }), "not an articulation")); }
    #[test] fn a_body_that_is_not_posed_states_its_mass() { assert!(has(&ex(|i| { i["body"][0].as_object_mut().unwrap().remove("mass"); }), "body mass is missing")); }
    #[test] fn a_body_without_shape_is_only_a_posed_part() { assert!(has(&ex(|i| { i["body"][0].as_object_mut().unwrap().remove("shape"); }), "has no shape")); }
    #[test] fn a_container_stands_on_a_body_of_its_own() { assert!(has(&ex(|i| i["container"][0]["body"] = json!("out_rl")), "a posed part")); }
    #[test] fn no_body_meets_a_posed_part() { assert!(has(&ex(|i| i["body"][0]["meets"] = json!(["out_rl"])), "no body meets one")); }
    // the engine of a machine with no seat
    #[test] fn an_engine_has_a_seat_or_a_run() { assert!(has(&ex(|i| { i["engine"][0].as_object_mut().unwrap().remove("run"); }), "neither a seat nor a run")); }
    #[test] fn an_engine_has_not_both() { assert!(has(&ex(|i| i["engine"][0]["seat"] = json!("cab")), "both a seat and a run")); }
    #[test] fn a_run_names_a_signal() { assert!(has(&ex(|i| i["engine"][0]["run"] = json!("nothing.value")), "names no unit")); }
    #[test] fn revs_are_for_an_engine_with_no_drive() { assert!(has(&ex(|i| i["wheel_drive"] = json!([{"name": "drive"}])), "revs is an engine's with no drive")); }
    #[test] fn a_flood_box_is_at_and_half() { assert!(has(&ex(|i| i["engine"][0]["flood"] = json!({"at": [0.0, 1.0, 0.0]})), "flood is {")); }
    // panels and their controls
    #[test] fn a_seatless_machines_control_is_on_a_panel() { assert!(has(&ex(|i| i["panel"][1]["controls"] = json!(["legs", "switch"])), "which [[panel]]")); }
    #[test] fn a_control_with_no_panel_is_refused() { assert!(has(&ex(|i| { i.as_object_mut().unwrap().remove("tow_eye"); i["panel"] = json!([i["panel"][0].clone(), i["panel"][1].clone()]); }), "is on no [[panel]]")); }
    #[test] fn a_panel_has_one_axis_or_hold() { assert!(has(&ex(|i| { i["control"][2]["kind"] = json!("hold"); i["panel"][1]["controls"] = json!(["legs", "jack"]); i["panel"][2]["controls"] = json!(["jack"]); }), "which [[panel]]")); }
    #[test] fn a_panel_names_a_control() { assert!(has(&ex(|i| i["panel"][0]["controls"] = json!(["nothing"])), "is no [[control]]")); }
    #[test] fn needs_names_an_output() { assert!(has(&ex(|i| i["control"][1]["needs"] = json!("engine.runing")), "names no output of engine")); }
    #[test] fn needs_may_be_negated() { let e = ex(|i| i["control"][1]["needs"] = json!("not switch.value")); assert!(e == ["SKIP"] || e.is_empty(), "{:?}", e); }
    #[test] fn a_prompt_is_one_line_or_two_on_an_axis() { assert!(has(&ex(|i| i["control"][2]["prompts"] = json!([{"text": "Wind"}])), "must be an array of two lines")); }
    #[test] fn prompts_and_needs_are_a_panel_controls() { assert!(has(&ex(|i| { i["panel"] = json!([i["panel"][0].clone(), i["panel"][2].clone()]); i["control"][1]["needs"] = json!("engine.running"); }), "no [[panel]] works it")); }
    #[test] fn a_lead_is_a_condition() { assert!(has(&ex(|i| i["panel"][0]["lead"] = json!("not engine.runing")), "names no output of engine")); }
    // values, belts, intakes, shakers, the jaw
    #[test] fn a_value_needs_the_step_script() { assert!(has(&ex(|i| { i["scripts"].as_object_mut().unwrap().remove("step"); }), "[[value]] 'shaft' on an item with no [scripts] step")); }
    #[test] fn the_rows_that_a_script_runs_need_it() {
        let e = ex(|i| { i["scripts"].as_object_mut().unwrap().remove("step"); });
        for what in ["[[belt]]", "[[intake]] on an item", "[[jaw]] on an item", "[[shaker]] on an item", "a shape that carries needs a step script"] { assert!(has(&e, what), "{} {:?}", what, e); }
    }
    #[test] fn a_belt_names_a_loop_of_the_rig_file() { assert!(has(&ex(|i| i["belt"][0]["loop"] = json!("side")), "names no [loop.side] of the rig file")); }
    #[test] fn an_intake_lays_onto_a_belt() { assert!(has(&ex(|i| i["intake"][0]["onto"] = json!("side")), "names no [[belt]]")); }
    #[test] fn a_jaw_chews_onto_a_belt() { assert!(has(&ex(|i| i["jaw"][0]["onto"] = json!("side")), "names no [[belt]]: nothing takes what it chews")); }
    #[test] fn a_jaws_draw_has_its_four_faces() { assert!(has(&ex(|i| i["jaw"][0]["draw"] = json!({"swing": "swing_jaw"})), "draw has fixed_top")); }
    #[test] fn a_shakers_also_boxes_have_a_place() { assert!(has(&ex(|i| i["shaker"][0]["also"] = json!([{"at": [0.0, 0.0, 0.0]}])), "also is 1 to 4")); }
    #[test] fn a_hood_has_front_and_foot() { assert!(has(&ex(|i| i["belt"][0]["hood"] = json!({"front": 0.5})), "hood is { front, foot }")); }
    // the container's own hopper and mouth
    #[test] fn a_mouth_drains_into_an_intake() { assert!(has(&ex(|i| i["container"][0]["mouth"]["into"] = json!("nothing")), "names no [[intake]]")); }
    #[test] fn a_mouth_has_no_tip() { assert!(has(&ex(|i| i["container"][0]["tip"] = json!("leg_rl")), "no tip and no gate")); }
    #[test] fn a_mouth_is_four_figures() { assert!(has(&ex(|i| { i["container"][0]["mouth"].as_object_mut().unwrap().remove("draw_lps"); }), "mouth is {")); }
    #[test] fn an_own_hopper_is_ten_figures() { assert!(has(&ex(|i| { i["container"][0]["hopper"].as_object_mut().unwrap().remove("lip_rise"); }), "all ten required")); }
    #[test] fn an_own_hopper_has_no_body_hopper_shape() { assert!(has(&ex(|i| i["body"][0]["shape"][0] = json!({"hopper": {"floor_half_width": 1.0, "rail_half_width": 1.1, "floor_y": 0.9, "knee_y": 1.0, "rail_y": 1.2, "front_z": 1.0, "chute_z": 0.0, "lip_z": -1.0, "lip_rise": 0.3, "front_lean_deg": 0.0, "thickness": 0.1}})), "has no hopper shape on its body")); }
    // the new box and body keys
    #[test] fn passes_grains_needs_grains() { assert!(has(&ex(|i| { let n = i["body"][0]["shape"].as_array().unwrap().len(); i["body"][0]["shape"][n - 1]["passes"] = json!(["grains"]); i["body"][0]["shape"][n - 1].as_object_mut().unwrap().remove("grains"); i["body"][0]["grains"] = json!(false); }), "needs grains = true")); }
    #[test] fn passes_is_rocks_or_grains() { assert!(has(&ex(|i| i["body"][0]["shape"][0]["passes"] = json!(["water"])), "passes is [\"rocks\"]")); }
    #[test] fn a_radius_is_within_the_least_half_extent() { assert!(has(&ex(|i| { i["body"][0]["shape"][0]["box"] = json!([0.01, 1.0, 1.0]); i["body"][0]["shape"][0]["radius"] = json!(0.05); }), "within the box's least half extent")); }
    #[test] fn gripped_is_true_or_false() { assert!(has(&ex(|i| i["body"][0]["gripped"] = json!(3)), "gripped")); }
    #[test] fn a_klonk_does_not_take_a_loop_voices_name() { assert!(has(&ex(|i| i["klonk"] = json!([{"name": i["loop_voice"][0]["name"].clone()}])), "no two voice rows share a name")); }
    #[test] fn two_loop_voices_do_not_share_a_name() { assert!(has(&ex(|i| i["loop_voice"][1]["name"] = i["loop_voice"][0]["name"].clone()), "two loop voices")); }
    #[test] fn the_voices_of_a_seatless_machine_need_no_seat_but_a_horn_does() {
        let e = ex(|_| {});
        assert!(!has(&e, "needs a seat") || e == ["SKIP"], "{:?}", e);
        assert!(has(&ex(|i| i["horn"] = json!([{}])), "[[horn]] needs a seat"));
    }
}

/// The schema as the tests of the stable build's refusals need it: the public build as it was before it caught up with the newest (`src/old_stable_profile.json`), so the machinery that refuses what a build lacks stays tested for the next time the builds differ.
#[cfg(test)]
pub fn test_schema() -> Value {
    let mut s: Value = serde_json::from_str(include_str!("../schema.json")).unwrap();
    s["branches"]["stable"] = serde_json::from_str(include_str!("old_stable_profile.json")).unwrap();
    s
}

#[cfg(test)]
mod stable_after_the_running_gear_tests {
    use super::*;

    /// Every official item checked on "stable" against the schema as shipped. The public build (8bc760ee0dcf) has everything up to the running gear drop, so the older
    /// examples pass; the drop's own (the running gear, the semi-trailer, the three-axle tipper) are refused for what the public build does not read yet.
    fn on_stable() -> Vec<(String, Vec<String>)> {
        let root = Path::new("../../Ref/official/examples_f2");
        let Ok(rd) = std::fs::read_dir(root) else { return vec![] };
        let schema: Value = serde_json::from_str(include_str!("../schema.json")).unwrap();
        let mut out = vec![];
        for ex in rd.flatten().filter(|e| e.path().join("mod.toml").is_file()) {
            let dir = ex.path();
            let mt: toml::Value = std::fs::read_to_string(dir.join("mod.toml")).unwrap().parse().unwrap(); let mt = serde_json::to_value(&mt).unwrap();
            for it in mt["item"].as_array().into_iter().flatten() {
                let id = it["id"].as_str().unwrap().to_string();
                let t: toml::Value = std::fs::read_to_string(dir.join(it["file"].as_str().unwrap())).unwrap().parse().unwrap();
                let item = serde_json::to_value(&t).unwrap(); let files = HashMap::new();
                let ctx = Ctx { schema: &schema, parts: vec![], areas: None, mod_dir: Some(&dir), files: &files, branch: "stable", rig: None };
                out.push((id.clone(), check(&item, &mt, &id, &ctx).iter().filter(|x| x["level"] == "error").map(|x| x["msg"].as_str().unwrap().to_string()).collect()));
            }
        }
        out
    }

    #[test]
    fn the_older_official_examples_pass_on_stable_and_the_drops_own_are_refused() {
        let all = on_stable();
        if all.is_empty() { return; }
        for (id, errs) in &all {
            let new = ["half_track", "quad_track", "bogie_carrier", "semi_trailer", "three_axle_trailer", "drum_roller"].contains(&id.as_str());
            if new { assert!(!errs.is_empty(), "{} should be refused on stable", id); } else { assert!(errs.is_empty(), "{}: {:?}", id, errs); }
        }
        let find = |id: &str| all.iter().find(|x| x.0 == id).map(|x| x.1.clone()).unwrap_or_default();
        assert!(find("half_track").iter().any(|m| m.contains("[[wheel]]")), "{:?}", find("half_track"));
        assert!(find("semi_trailer").iter().any(|m| m.contains("yaw_max_deg")), "{:?}", find("semi_trailer"));
        assert!(find("drum_roller").iter().any(|m| m.contains("[[exciter]]")) && find("drum_roller").iter().any(|m| m.contains("pedals")), "{:?}", find("drum_roller"));
        assert!(find("three_axle_trailer").iter().any(|m| m.contains("more than one axle line")), "{:?}", find("three_axle_trailer"));
    }
}

#[cfg(test)]
mod own_rig_tests {
    use super::*;
    /// A [[belt]] naming a loop made in the Rig panel (in the project's own rig, not yet in a file on disk) is not refused as naming no loop; one naming a
    /// loop neither has is.
    #[test] fn a_belt_finds_its_loop_in_the_projects_own_rig() {
        let schema: Value = crate::check::test_schema();
        let files = HashMap::new();
        let item = |l: &str| json!({"name": "T", "model": {"file": "m.mesh", "rig": "t_rig.toml"}, "body": [{"name": "b", "mass": 1000, "shape": [{"box": [1.0, 1.0, 1.0], "at": [0.0, 0.0, 0.0]}]}],
            "belt": [{"name": "conv", "loop": l, "speed": 3.0, "area": 0.1, "hood": {"front": 0.5, "foot": -0.5}}]});
        let rig = json!({"loop": {"main": {"width": 0.6, "points": []}}});
        let msgs = |it: &Value| { let ctx = Ctx { schema: &schema, parts: vec![], areas: None, mod_dir: None, files: &files, branch: "staging", rig: Some(&rig) }; check(it, &json!({"id": "t", "name": "T", "version": 1}), "t", &ctx).iter().map(|x| x["msg"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>() };
        assert!(!msgs(&item("main")).iter().any(|m| m.contains("names no [loop.")), "{:?}", msgs(&item("main")));
        assert!(msgs(&item("side")).iter().any(|m| m.contains("names no [loop.side]")));
    }
}
