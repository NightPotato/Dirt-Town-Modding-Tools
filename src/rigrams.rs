//! The rig file as the project holds it, and its drawn rams.
//!
//! A rig file (`[model] rig`) draws what moves on its own over the model: rams between their pins, posed parts, road wheels, axles, beams, linkages,
//! chains, belt shoes. The project keeps its own copy in `rigFile` once you edit it (a built mod's rig is copied in at the first edit; a `.blend` project
//! starts from nothing). That copy is drawn at once and written out as the item's rig file on export; without it the mod's rig file stands as it is.
//!
//! The drawn rams are its `[[pinned_ram]]` rows (a hydraulic ram drawn whole between its two pins: the barrel part at its own origin looking at the rod
//! part's, the rod looking back); they only draw, the item's `[[ram]]` rows move the joints. Their rules are the developers' README's: `barrel` and `rod`
//! parts are required; `frame` (0 to 63) is required unless `across` or `along` says how the ram rolls; `across` has no `frame` or `up`; `along` has no
//! `frame`, `up` or `across`; `up`, `across` and `along` are `x`, `y` or `z`; `sleeve` and `rod_on` name parts; at most 64 rows.
use serde_json::{json, Value};

pub const RIG_SCHEMA: &str = include_str!("../rig_schema.json");
/// The rig file's tables, read once (the Rig panel asks for it many times a frame).
pub fn rig_schema() -> &'static Value { static S: std::sync::OnceLock<Value> = std::sync::OnceLock::new(); S.get_or_init(|| serde_json::from_str(RIG_SCHEMA).expect("rig_schema.json")) }

pub const MAX_ROWS: usize = 64;
pub const AXES: [&str; 3] = ["x", "y", "z"];

/// Whether the project holds its own rig file (it then replaces the mod's).
pub fn has_own(project: &Value) -> bool { project["rigFile"].is_object() }

/// The rig file the editor shows and edits: the project's own, else the mod's (`rig`), else an empty one.
pub fn doc(project: &Value, rig: &Value) -> Value {
    if has_own(project) { project["rigFile"].clone() } else if rig.is_object() { rig.clone() } else { json!({}) }
}

/// The drawn rams as the editor shows them.
pub fn rows(project: &Value, rig: &Value) -> Vec<Value> { doc(project, rig)["pinned_ram"].as_array().cloned().unwrap_or_default() }

/// The rig as it is drawn: the project's own when it has one, else the mod's.
pub fn effective(project: &Value, rig: &Value) -> Value {
    if !has_own(project) { return rig.clone(); }
    let mut r = project["rigFile"].clone();
    // a .blend project is drawn per Blender object, and a part made from one object is named as the exporter names it ("Reach • barrel" is the
    // part "Reach _ barrel"): the drawn rig names the object, so the preview finds it
    if project["source"]["kind"] == "blend" {
        let mut map = part_objects(project);
        // a part made of several objects is named by its first object, and the rest are listed with it so the preview moves them together
        // (`_preview_groups`: only in what the view draws; the project's rig, the checks and the export never see it)
        let mut groups = serde_json::Map::new();
        for (part, objs) in part_groups(project) {
            let (rep, rest) = objs.split_first().map(|(a, b)| (a.clone(), b.to_vec())).unwrap_or_default();
            if rep.is_empty() || rest.is_empty() { continue; }
            map.insert(part, rep.clone());
            groups.insert(rep, serde_json::json!(rest));
        }
        if !map.is_empty() { rename_strings(&mut r, &|s| map.get(s).cloned()); }
        if !groups.is_empty() { r["_preview_groups"] = Value::Object(groups); }
    }
    r
}

/// A model part's name as the exporter writes it (`blender/export.py` clean): printable ASCII kept, anything else `_`, trimmed, at most 31 characters,
/// "unnamed" when nothing is left. The rig must name the part so, or it names no part of the mesh.
pub fn part_name(raw: &str) -> String {
    let s: String = raw.chars().map(|c| if (32..127).contains(&(c as u32)) { c } else { '_' }).collect();
    let s = s.trim();
    let s = if s.is_empty() { "unnamed" } else { s };
    s.chars().take(31).collect()
}

/// The parts of a .blend project that hold exactly one object, by part name -> object name, where the two differ.
/// Each model part made of more than one Blender object, with its objects in name order.
pub fn part_groups(project: &Value) -> Vec<(String, Vec<String>)> {
    let mut by: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for (o, a) in project["assign"].as_object().into_iter().flatten() { if let Some(p) = a["part"].as_str() { by.entry(p.to_string()).or_default().push(o.clone()); } }
    by.into_iter().filter(|(_, v)| v.len() > 1).map(|(p, mut v)| { v.sort(); (p, v) }).collect()
}

pub fn part_objects(project: &Value) -> std::collections::HashMap<String, String> {
    let mut count: std::collections::HashMap<String, (usize, String)> = Default::default();
    for (o, a) in project["assign"].as_object().into_iter().flatten() { if let Some(p) = a["part"].as_str() { let e = count.entry(p.to_string()).or_insert((0, o.clone())); e.0 += 1; } }
    count.into_iter().filter(|(p, (n, o))| *n == 1 && p != o).map(|(p, (_, o))| (p, o)).collect()
}

/// Every string in `v` (keys left alone) that `f` maps, replaced.
fn rename_strings(v: &mut Value, f: &dyn Fn(&str) -> Option<String>) {
    match v {
        Value::String(s) => { if let Some(n) = f(s) { *s = n; } }
        Value::Array(a) => { for x in a { rename_strings(x, f); } }
        Value::Object(m) => { for x in m.values_mut() { rename_strings(x, f); } }
        _ => {}
    }
}

/// Parts an earlier version made from a .blend object with a name cut byte by byte ("Reach â\u{80}¢ barrel" for "Reach • barrel"): renamed to the name
/// the exporter gives the part, in the part list, its children's parents, the object's assignment and the rig. Returns how many were renamed.
pub fn repair_part_names(proj: &mut Value) -> usize {
    if proj["source"]["kind"] != "blend" { return 0; }
    let old_cut = |o: &str| -> String { let s: String = o.chars().filter(|c| !c.is_control()).collect::<String>().bytes().take(31).map(|b| b as char).collect(); s.trim().to_string() };
    let mut renames: std::collections::HashMap<String, String> = Default::default();
    for (o, a) in proj["assign"].as_object().into_iter().flatten() {
        let Some(p) = a["part"].as_str() else { continue };
        let good = part_name(o);
        if p != good && p == old_cut(o) && p != o { renames.insert(p.to_string(), good); }
    }
    if renames.is_empty() { return 0; }
    let f = |s: &str| renames.get(s).cloned();
    for p in proj["parts"].as_array_mut().into_iter().flatten() { for k in ["name", "parent"] { if let Some(n) = p.get(k).and_then(|x| x.as_str()).and_then(&f) { p[k] = json!(n); } } }
    for a in proj["assign"].as_object_mut().into_iter().flatten().map(|(_, a)| a) { if let Some(n) = a.get("part").and_then(|x| x.as_str()).and_then(&f) { a["part"] = json!(n); } }
    if let Some(r) = proj.get_mut("rigFile") { rename_strings(r, &f); }
    renames.len()
}

/// `doc` with `rows` as its `[[pinned_ram]]` rows (none removes the table).
pub fn with_rows(mut doc: Value, rows: Vec<Value>) -> Value {
    if !doc.is_object() { doc = json!({}); }
    let o = doc.as_object_mut().unwrap();
    if rows.is_empty() { o.remove("pinned_ram"); } else { o.insert("pinned_ram".into(), Value::Array(rows)); }
    doc
}

/// How many wheel hubs the item hands its rig: two for each station of each track pair, then two for each axle.
pub fn hub_count(item: &Value) -> usize {
    let st: u64 = item["track_pair"].as_array().into_iter().flatten().map(|t| t["stations"].as_u64().unwrap_or(0) * 2).sum();
    st as usize + item["axle"].as_array().map_or(0, |a| a.len()) * 2 + item["wheel"].as_array().map_or(0, |a| a.len())
}

/// How a row rolls the ram about its own line: `across` (about an axis of the barrel's parent: a boom ram that swings past upright), `along` (that axis is
/// its up: a claw's jaw rams) or `frame` (the up axis of one of the model's frames).
pub fn mode(row: &Value) -> &'static str {
    if row["along"].is_string() { "along" } else if row["across"].is_string() { "across" } else { "frame" }
}

/// Switch a row to another mode, dropping the keys the README forbids beside it and giving the new one a value.
pub fn set_mode(row: &mut Value, m: &str) {
    let Some(o) = row.as_object_mut() else { return };
    let axis = o.get("across").or_else(|| o.get("along")).and_then(|v| v.as_str()).unwrap_or("x").to_string();
    for k in ["across", "along", "frame", "up"] { o.remove(k); }
    match m {
        "across" => { o.insert("across".into(), json!(axis)); }
        "along" => { o.insert("along".into(), json!(axis)); }
        _ => { o.insert("frame".into(), json!(0)); }
    }
}

/// A new row for two parts. `across = "x"` is the common case: a ram that swings in the machine's side plane (an arm, a boom, a lift).
pub fn new_row(barrel: &str, rod: &str) -> Value { json!({"barrel": barrel, "rod": rod, "across": "x"}) }

/// Which of two parts is the barrel: a name with barrel, cylinder, tube, body or base is; a name with rod, piston, shaft or plunger is the rod; otherwise
/// the first picked is the barrel.
pub fn guess_pair(a: &str, b: &str) -> (String, String) {
    let words = |s: &str| s.to_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).map(String::from).collect::<Vec<_>>();
    let has = |s: &str, ws: &[&str]| words(s).iter().any(|w| ws.iter().any(|x| w == x || w.starts_with(x)));
    const BARREL: [&str; 5] = ["barrel", "cylinder", "cyl", "tube", "base"];
    const ROD: [&str; 5] = ["rod", "piston", "shaft", "plunger", "pistonrod"];
    let (ab, ar, bb, br) = (has(a, &BARREL), has(a, &ROD), has(b, &BARREL), has(b, &ROD));
    if (br && !bb) || (ab && !ar && !bb) { (a.into(), b.into()) }
    else if (ar && !ab) || (bb && !br) { (b.into(), a.into()) }
    else { (a.into(), b.into()) }
}

/// What the game would refuse in the rows, by row (`None` for the table as a whole). `parts` are the model's part names; with none known, part names are
/// not checked.
pub fn problems(rows: &[Value], parts: &[String]) -> Vec<(Option<usize>, String)> {
    let mut out = vec![];
    if rows.len() > MAX_ROWS { out.push((None, format!("{} drawn rams: the rig file takes at most {}", rows.len(), MAX_ROWS))); }
    let known = |n: &str| parts.is_empty() || parts.iter().any(|p| p == n);
    for (i, r) in rows.iter().enumerate() {
        let mut bad = |m: String| out.push((Some(i), m));
        for k in ["barrel", "rod"] {
            match r[k].as_str().filter(|s| !s.is_empty()) {
                None => bad(format!("needs a {} part", k)),
                Some(n) if !known(n) => bad(format!("{} '{}' names no part of the model", k, n)),
                _ => {}
            }
        }
        if r["barrel"].as_str().is_some() && r["barrel"] == r["rod"] { bad("the barrel and the rod are the same part".into()); }
        for k in ["sleeve", "rod_on"] { if let Some(n) = r[k].as_str() { if !known(n) { bad(format!("{} '{}' names no part of the model", k, n)); } } }
        for k in ["up", "across", "along"] { if let Some(v) = r.get(k).filter(|v| !v.is_null()) { if !v.as_str().map_or(false, |s| AXES.contains(&s)) { bad(format!("{} is \"x\", \"y\" or \"z\"", k)); } } }
        let (across, along) = (r["across"].is_string(), r["along"].is_string());
        if along && (r.get("frame").is_some() || r.get("up").is_some() || across) { bad("a row with along has no frame, up or across".into()); }
        else if across && (r.get("frame").is_some() || r.get("up").is_some()) { bad("a row with across has no frame or up".into()); }
        if !across && !along {
            match r["frame"].as_u64() { Some(f) if f <= 63 => {}, Some(_) => bad("frame is 0 to 63".into()), None => bad("needs a frame (0 to 63), or across or along".into()) }
        }
    }
    out
}

/// What the rig's rows name, against what the item hands them: parts of the model (`parts`; not checked when empty), frame numbers (`frames`, the item's
/// `[model] frames`), hub numbers (`hubs`), and the rules between keys the schema cannot say. Each is (where, message).
pub fn references(doc: &Value, rig_schema: &Value, parts: &[String], frames: usize, hubs: usize) -> Vec<(String, String)> {
    let mut out = vec![];
    let known = |n: &str| parts.is_empty() || parts.iter().any(|p| p == n);
    let Some(m) = doc.as_object() else { return out };
    for (t, v) in m {
        let Some(spec) = rig_schema["tables"].get(t) else { continue };
        let rows: Vec<(String, &Value)> = match v.as_array() { Some(a) => a.iter().enumerate().map(|(i, r)| (format!("rig.{}[{}]", t, i), r)).collect(), None => vec![(format!("rig.{}", t), v)] };
        for (w, r) in rows {
            let mut bad = |msg: String| out.push((w.clone(), msg));
            for f in spec["fields"].as_array().into_iter().flatten() {
                let k = f["key"].as_str().unwrap_or("");
                let val = &r[k];
                if val.is_null() { continue; }
                if f["ref"] == "part" && t != "pinned_ram" {
                    let names: Vec<&str> = match val { Value::String(s) => vec![s.as_str()], Value::Array(a) => a.iter().filter_map(|x| x.as_str()).collect(), _ => vec![] };
                    for n in names { if !known(n) { bad(format!("{} '{}' names no part of the model", k, n)); } }
                }
                if f["type"] == "int" {
                    let Some(n) = val.as_u64() else { continue };
                    if matches!(k, "frame" | "from" | "to") && n as usize >= frames { bad(format!("{} {} is not one of the item's [model] frames ({} listed)", k, n, frames)); }
                    if k == "wheel" && t != "wheel" && n as usize >= hubs { bad(format!("wheel {} is not one of the item's hubs ({} of them)", n, hubs)); }
                }
            }
            match t.as_str() {
                "track" | "wheel" => if r["side"].as_i64().map_or(false, |s| s != 1 && s != -1) { bad("side is 1 (the left belt) or -1 (the right)".into()); },
                "telescope" => {
                    if r["from"].is_u64() && r["from"] == r["to"] { bad("from and to are two different frames".into()); }
                    let n = r["parts"].as_array().map_or(0, |a| a.len());
                    if !(2..=16).contains(&n) { bad(format!("parts lists 2 to 16 stages ({} given)", n)); }
                }
                "cylinder" => {
                    let ps: Vec<&str> = ["base", "end", "barrel", "shaft"].iter().filter_map(|k| r[*k].as_str()).collect();
                    let mut u = ps.clone(); u.sort(); u.dedup();
                    if ps.len() == 4 && u.len() < 4 { bad("base, end, barrel and shaft are four different parts".into()); }
                }
                "road_wheel" => {
                    match (r.get("wheel").filter(|v| !v.is_null()), r.get("wheels").filter(|v| !v.is_null())) {
                        (Some(_), Some(_)) | (None, None) => bad("a road wheel has exactly one of wheel and wheels".into()),
                        (None, Some(ws)) => match ws.as_array() {
                            Some(a) if a.len() == 2 && a.iter().all(|x| x.is_u64()) && a[0] != a[1] => { for x in a { if x.as_u64().unwrap() as usize >= hubs { bad(format!("wheel {} is not one of the item's hubs ({} of them)", x, hubs)); } } }
                            _ => bad("wheels is two different hub numbers".into()),
                        },
                        _ => {}
                    }
                }
                "rigid_axle" => match r["wheels"].as_array() {
                    Some(a) if a.len() == 2 && a.iter().all(|x| x.is_u64()) && a[0] != a[1] => { for x in a { if x.as_u64().unwrap() as usize >= hubs { bad(format!("wheel {} is not one of the item's hubs ({} of them)", x, hubs)); } } }
                    _ => bad("wheels is two different hub numbers".into()),
                },
                "path" => {
                    let ok = r["points"].as_array().map_or(false, |a| (3..=1024).contains(&a.len()) && a.iter().all(|p| p.as_array().map_or(false, |q| q.len() == 2 && q.iter().all(|x| x.as_f64().map_or(false, |x| x.abs() <= 20.0)))));
                    if !ok { bad("points is 3 to 1024 [forward, up] points, each within 20 m".into()); }
                }
                _ => {}
            }
        }
    }
    let shoes = m.get("track").and_then(|v| v.as_array()).map_or(0, |a| a.len());
    if shoes > 0 && m.get("path").is_none() { out.push(("rig.path".into(), "belt shoes need the [path] they run round".into())); }
    if shoes == 0 && m.get("path").is_some() { out.push(("rig.path".into(), "a [path] needs at least one belt shoe ([[track]])".into())); }
    for (i, msg) in problems(&m.get("pinned_ram").and_then(|v| v.as_array()).cloned().unwrap_or_default(), parts) {
        out.push((i.map(|i| format!("rig.pinned_ram[{}]", i)).unwrap_or_else(|| "rig.pinned_ram".into()), format!("drawn ram: {}", msg)));
    }
    out
}

/// A `.blend` object made a model part of its own, so the rig can pin it: the part is named after the object, stands at the object's origin (the pin)
/// and hangs from the part the object was in (so it rides the same body). Returns the part's name. Nothing changes when it is already one.
pub fn split_part(proj: &mut Value, object: &str, origin: [f32; 3]) -> Result<String, String> {
    if proj["source"]["kind"] != "blend" { return Ok(object.to_string()); }
    let a = proj["assign"][object].clone();
    if a["exclude"] == true { return Err(format!("'{}' is left out of the model: put it back first", object)); }
    let name = part_name(object);
    let parts = proj["parts"].as_array().cloned().unwrap_or_default();
    if parts.iter().any(|p| p["name"] == name.as_str()) {
        if a["part"] == name.as_str() { return Ok(name); }
        return Err(format!("a model part is already called '{}': rename the object in Blender", name));
    }
    let parent = a["part"].as_str().map(String::from).or_else(|| parts.first().and_then(|p| p["name"].as_str().map(String::from)))
        .ok_or("the model has no parts yet")?;
    let r3 = |v: f32| (v as f64 * 1000.0).round() / 1000.0;
    if !proj["parts"].is_array() { proj["parts"] = json!([]); }
    proj["parts"].as_array_mut().unwrap().push(json!({"name": name, "parent": parent, "origin": [r3(origin[0]), r3(origin[1]), r3(origin[2])]}));
    if !proj["assign"].is_object() { proj["assign"] = json!({}); }
    proj["assign"][object] = json!({"part": name});
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn the_mods_rig_stands_until_the_project_has_its_own() {
        let rig = json!({"pinned_ram": [{"barrel": "a", "rod": "b", "across": "x"}], "posed": [{"part": "c", "frame": 0}]});
        assert_eq!(effective(&json!({}), &rig), rig);
        assert_eq!(doc(&json!({}), &rig), rig, "editing starts from the mod's rig");
        assert_eq!(doc(&json!({}), &Value::Null), json!({}), "a .blend project starts from nothing");
        let own = json!({"pinned_ram": [{"barrel": "x1", "rod": "x2", "frame": 1}]});
        let p = json!({"rigFile": own.clone()});
        assert_eq!(effective(&p, &rig), own, "the project's own rig replaces the mod's");
        assert_eq!(rows(&p, &rig)[0]["barrel"], "x1");
        assert_eq!(effective(&json!({"rigFile": {}}), &rig), json!({}), "an emptied rig draws nothing");
        let d = with_rows(rig.clone(), vec![]);
        assert!(d.get("pinned_ram").is_none() && d["posed"].is_array(), "removing every drawn ram keeps the other rows");
    }

    #[test] fn the_readmes_rules() {
        let parts: Vec<String> = ["boom_barrel", "boom_rod", "sleeve"].iter().map(|s| s.to_string()).collect();
        let ok = |r: Value| problems(&[r], &parts).is_empty();
        assert!(ok(json!({"barrel": "boom_barrel", "rod": "boom_rod", "across": "x"})));
        assert!(ok(json!({"barrel": "boom_barrel", "rod": "boom_rod", "frame": 3, "up": "z", "sleeve": "sleeve"})));
        assert!(ok(json!({"barrel": "boom_barrel", "rod": "boom_rod", "along": "y"})));
        assert!(!ok(json!({"barrel": "boom_barrel", "rod": "boom_rod"})), "frame is required without across or along");
        assert!(!ok(json!({"barrel": "boom_barrel", "rod": "boom_rod", "across": "x", "frame": 1})), "across has no frame");
        assert!(!ok(json!({"barrel": "boom_barrel", "rod": "boom_rod", "along": "x", "across": "y"})), "along has no across");
        assert!(!ok(json!({"barrel": "boom_barrel", "rod": "boom_rod", "frame": 64})));
        assert!(!ok(json!({"barrel": "boom_barrel", "rod": "nope", "across": "x"})), "the rod is no part");
        assert!(!ok(json!({"barrel": "boom_barrel", "rod": "boom_barrel", "across": "x"})));
        assert!(!ok(json!({"barrel": "boom_barrel", "rod": "boom_rod", "across": "w"})));
        assert!(!ok(json!({"rod": "boom_rod", "across": "x"})));
        let many: Vec<Value> = (0..65).map(|_| json!({"barrel": "boom_barrel", "rod": "boom_rod", "across": "x"})).collect();
        assert!(problems(&many, &parts).iter().any(|(i, _)| i.is_none()));
        assert!(problems(&[json!({"barrel": "q", "rod": "r", "across": "x"})], &[]).is_empty(), "with no part list, names are not checked");
    }

    #[test] fn modes_drop_what_the_readme_forbids() {
        let mut r = json!({"barrel": "a", "rod": "b", "frame": 2, "up": "z"});
        assert_eq!(mode(&r), "frame");
        set_mode(&mut r, "across");
        assert_eq!(r, json!({"barrel": "a", "rod": "b", "across": "x"}));
        set_mode(&mut r, "along");
        assert_eq!(r, json!({"barrel": "a", "rod": "b", "along": "x"}));
        set_mode(&mut r, "frame");
        assert_eq!(r, json!({"barrel": "a", "rod": "b", "frame": 0}));
        assert!(problems(&[r], &[]).is_empty());
    }

    #[test] fn the_barrel_is_told_by_its_name() {
        assert_eq!(guess_pair("boom_rod_l", "boom_barrel_l"), ("boom_barrel_l".into(), "boom_rod_l".into()));
        assert_eq!(guess_pair("liftCylinder", "lift_piston"), ("liftCylinder".into(), "lift_piston".into()));
        assert_eq!(guess_pair("stick_rod", "stick_base"), ("stick_base".into(), "stick_rod".into()));
        assert_eq!(guess_pair("part_a", "part_b"), ("part_a".into(), "part_b".into()), "no hint: the first picked");
    }

    #[test] fn the_schema_reads_and_references_are_checked() {
        let s = rig_schema();
        assert_eq!(s["order"].as_array().unwrap().len(), s["tables"].as_object().unwrap().len(), "every table is in the order");
        let parts: Vec<String> = ["a", "b", "c", "d", "w"].iter().map(|x| x.to_string()).collect();
        let msgs = |d: Value, frames: usize, hubs: usize| references(&d, &s, &parts, frames, hubs).into_iter().map(|x| x.1).collect::<Vec<_>>();
        assert!(msgs(json!({"posed": [{"part": "a", "frame": 1}], "road_wheel": [{"part": "w", "wheel": 3}]}), 2, 4).is_empty());
        assert!(msgs(json!({"posed": [{"part": "a", "frame": 2}]}), 2, 0).iter().any(|m| m.contains("frame 2")), "a frame the item does not hand");
        assert!(msgs(json!({"road_wheel": [{"part": "w", "wheel": 4}]}), 0, 4).iter().any(|m| m.contains("hubs")));
        assert!(msgs(json!({"posed": [{"part": "zz", "frame": 0}]}), 1, 0).iter().any(|m| m.contains("zz")));
        assert!(msgs(json!({"telescope": [{"parts": ["a", "b"], "from": 0, "to": 0, "stage_len": 1}]}), 1, 0).iter().any(|m| m.contains("different frames")));
        assert!(msgs(json!({"cylinder": [{"base": "a", "end": "b", "barrel": "a", "shaft": "d", "barrel_length_m": 1, "pin_axis": [1, 0, 0]}]}), 0, 0).iter().any(|m| m.contains("four different")));
        assert!(msgs(json!({"track": [{"node": "a", "side": 0, "phase_m": 0}]}), 0, 0).iter().any(|m| m.contains("side")));
        assert!(msgs(json!({"track": [{"node": "a", "side": 1, "phase_m": 0}]}), 0, 0).iter().any(|m| m.contains("[path]")));
        assert!(msgs(json!({"rigid_axle": [{"part": "a", "wheels": [1, 1], "frame": 0}]}), 1, 4).iter().any(|m| m.contains("two different hub")));
        assert!(msgs(json!({"pinned_ram": [{"barrel": "a", "rod": "b"}]}), 0, 0).iter().any(|m| m.starts_with("drawn ram")));
    }
    #[test] fn the_developers_rig_files_pass() {
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Ref/official/examples_f2");
        let s = rig_schema();
        let schema: Value = serde_json::from_str(include_str!("../schema.json")).unwrap();
        let mut seen = 0;
        for f in ["articulated_hauler/hauler_rig.toml", "crawler_dozer/dozer_rig.toml", "crawler_excavator/crawler_excavator_rig.toml", "crawler_excavator/rock_claw_rig.toml",
                  "flatbed_truck/truck_rig.toml", "tipping_trailer/tipping_trailer_rig.toml", "wheel_loader/wheel_loader_rig.toml", "wheeled_crusher/jaw_crusher_rig.toml", "drum_roller/drum_roller_rig.toml"] {
            let Ok(t) = std::fs::read_to_string(here.join(f)) else { continue };
            seen += 1;
            let d = serde_json::to_value(t.parse::<toml::Value>().unwrap()).unwrap();
            let e = crate::check::check_rig(&s, &schema, &d);
            assert!(e.is_empty(), "{}: {:?}", f, e);
            let r = references(&d, &s, &[], 64, 64);
            assert!(r.is_empty(), "{}: {:?}", f, r);
        }
        if here.is_dir() { assert!(seen >= 6, "the examples' rig files were read"); }
    }

    #[test] fn part_names_follow_the_exporter_and_old_cut_names_are_repaired() {
        assert_eq!(part_name("Reach \u{2022} barrel"), "Reach _ barrel");
        assert_eq!(part_name("  "), "unnamed");
        assert_eq!(part_name(&"a".repeat(40)).len(), 31);
        // split: the part is named as the exporter will, and the drawn rig names the object so the preview finds it
        let mut p = json!({"source": {"kind": "blend"}, "parts": [{"name": "house", "parent": null}], "assign": {"Reach \u{2022} barrel": {"part": "house"}}});
        let n = split_part(&mut p, "Reach \u{2022} barrel", [0.0; 3]).unwrap();
        assert_eq!(n, "Reach _ barrel");
        p["rigFile"] = json!({"pinned_ram": [{"barrel": n, "rod": "house", "across": "x"}]});
        assert_eq!(effective(&p, &Value::Null)["pinned_ram"][0]["barrel"], "Reach \u{2022} barrel");
        // a project saved by the version that cut names byte by byte
        let bad: String = "Reach \u{2022} barrel".bytes().map(|b| b as char).collect();
        let mut old = json!({"source": {"kind": "blend"}, "parts": [{"name": "house", "parent": null}, {"name": bad.clone(), "parent": "house"}], "assign": {"Reach \u{2022} barrel": {"part": bad.clone()}},
            "rigFile": {"pinned_ram": [{"barrel": bad.clone(), "rod": "house", "across": "x"}]}});
        assert_eq!(repair_part_names(&mut old), 1);
        assert_eq!(old["parts"][1]["name"], "Reach _ barrel");
        assert_eq!(old["assign"]["Reach \u{2022} barrel"]["part"], "Reach _ barrel");
        assert_eq!(old["rigFile"]["pinned_ram"][0]["barrel"], "Reach _ barrel");
        assert_eq!(repair_part_names(&mut old), 0, "nothing left to repair");
    }
    #[test] fn a_blend_object_becomes_its_own_part_on_the_same_body() {
        let mut p = json!({"source": {"kind": "blend"}, "parts": [{"name": "house", "parent": null}], "assign": {"boom_barrel": {"part": "house"}, "gone": {"exclude": true}}});
        assert_eq!(split_part(&mut p, "boom_barrel", [0.5, 1.0, 2.0]).unwrap(), "boom_barrel");
        assert_eq!(p["parts"][1], json!({"name": "boom_barrel", "parent": "house", "origin": [0.5, 1.0, 2.0]}));
        assert_eq!(p["assign"]["boom_barrel"]["part"], "boom_barrel");
        assert_eq!(split_part(&mut p, "boom_barrel", [0.0; 3]).unwrap(), "boom_barrel", "a second time changes nothing");
        assert_eq!(p["parts"].as_array().unwrap().len(), 2);
        assert!(split_part(&mut p, "gone", [0.0; 3]).is_err(), "a left-out object");
        let mut m = json!({"source": {"kind": "mesh"}});
        assert_eq!(split_part(&mut m, "x", [0.0; 3]).unwrap(), "x", "a built mod's parts are already parts");
        assert_eq!(m, json!({"source": {"kind": "mesh"}}));
    }
}

#[cfg(test)]
mod group_tests {
    use super::*;
    use serde_json::json;
    /// A .blend part made of several objects is named in the drawn rig by its first object, and the rest of its objects are listed to move with it.
    #[test] fn a_part_of_several_objects_is_drawn_whole() {
        let p = json!({"source": {"kind": "blend"}, "assign": {"bed_floor": {"part": "bed"}, "bed_side_l": {"part": "bed"}, "bed_side_r": {"part": "bed"}, "gate": {"part": "tailgate"}},
            "rigFile": {"posed": [{"part": "bed", "frame": 1}]}});
        let r = effective(&p, &Value::Null);
        assert_eq!(r["posed"][0]["part"], "bed_floor");
        assert_eq!(r["_preview_groups"]["bed_floor"], json!(["bed_side_l", "bed_side_r"]));
        assert!(p["rigFile"].get("_preview_groups").is_none(), "the project's own rig is not touched");
    }
}

// ---- the turns a .blend's parts are exported with

type D3 = [f64; 3];
/// A part's turn as its own x, y and z in the model's frame.
pub type Turn = [D3; 3];
fn cross(a: D3, b: D3) -> D3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn unit(a: D3) -> Option<D3> { let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt(); (l > 1e-6).then(|| [a[0] / l, a[1] / l, a[2] / l]) }
fn less(a: D3, b: D3) -> D3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn vec3(v: &Value) -> Option<D3> { Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?]) }
fn axis_of(s: Option<&str>) -> Option<D3> { Some(match s? { "x" => [1.0, 0.0, 0.0], "y" => [0.0, 1.0, 0.0], "z" => [0.0, 0.0, 1.0], _ => return None }) }
/// `v`, given in a turned part's own axes, in the model's frame; and the way back.
fn out_of(t: &Turn, v: D3) -> D3 { [0, 1, 2].map(|c| v[0] * t[0][c] + v[1] * t[1][c] + v[2] * t[2][c]) }
fn into(t: &Turn, v: D3) -> D3 { [0, 1, 2].map(|k| v[0] * t[k][0] + v[1] * t[k][1] + v[2] * t[k][2]) }
/// The turn whose +z runs along `z`, rolled so its y is as near `up` as it can be.
fn turn_to(z: D3, up: D3) -> Option<Turn> {
    let z = unit(z)?;
    let x = unit(cross(up, z)).or_else(|| unit(cross([1.0, 0.0, 0.0], z))).or_else(|| unit(cross([0.0, 1.0, 0.0], z)))?;
    Some([x, cross(z, x), z])
}

/// The turn each part a rig lays along a line must have in the model, so that at rest it stands as it was modelled. The game lays a ram's halves, a
/// telescope's stages and a driveshaft's middle along each part's own +z, and a part packed from a .blend has no turn of its own (its +z is the
/// machine's forward), so without one the game would swing a barrel modelled pointing up round to point forward. By part name; `places`: each part's
/// origin and parent.
pub fn turns_of(rig: &Value, places: &std::collections::HashMap<String, (D3, Option<String>)>) -> std::collections::HashMap<String, Turn> {
    const UP: D3 = [0.0, 1.0, 0.0];
    let mut out: std::collections::HashMap<String, Turn> = Default::default();
    let at = |n: Option<&str>| n.and_then(|n| places.get(n)).map(|p| p.0);
    // an axis given in a part's (or its parent's) own frame follows that part's turn: a second pass sees the turns the first one found
    for _ in 0..2 {
        let had = out.clone();
        let in_part = |n: Option<&str>, v: D3| n.and_then(|n| had.get(n)).map_or(v, |t| out_of(t, v));
        let mut put = |n: Option<&str>, t: Option<Turn>| { if let (Some(n), Some(t)) = (n, t) { if places.contains_key(n) { out.insert(n.to_string(), t); } } };
        for r in rig["pinned_ram"].as_array().into_iter().flatten() {
            let (b, d) = (r["barrel"].as_str(), r["rod"].as_str());
            let (Some(p), Some(q)) = (at(b), at(d)) else { continue };
            let line = less(q, p);
            let parent = b.and_then(|b| places.get(b)).and_then(|x| x.1.as_deref());
            let up = if let Some(a) = axis_of(r["across"].as_str()) { cross(line, in_part(parent, a)) } else if let Some(a) = axis_of(r["along"].as_str()) { in_part(parent, a) } else { axis_of(r["up"].as_str()).unwrap_or(UP) };
            put(b, turn_to(line, up));
            put(d, turn_to([-line[0], -line[1], -line[2]], up));
            put(r["sleeve"].as_str(), turn_to(line, up));
        }
        for r in rig["cylinder"].as_array().into_iter().flatten() {
            let (Some(p), Some(q)) = (at(r["base"].as_str()), at(r["end"].as_str())) else { continue };
            let line = less(q, p);
            // the pins' axis is each half's own x
            let pin = in_part(r["base"].as_str(), vec3(&r["pin_axis"]).unwrap_or([1.0, 0.0, 0.0]));
            let back = [-line[0], -line[1], -line[2]];
            put(r["barrel"].as_str(), turn_to(line, cross(line, pin)));
            put(r["shaft"].as_str(), turn_to(back, cross(back, pin)));
        }
        for r in rig["driveshaft"].as_array().into_iter().flatten() {
            let (Some(p), Some(q)) = (at(r["tube"].as_str()), at(r["slip"].as_str())) else { continue };
            let (line, up) = (less(q, p), axis_of(r["up"].as_str()).unwrap_or(UP));
            put(r["tube"].as_str(), turn_to(line, up));
            put(r["slip"].as_str(), turn_to([-line[0], -line[1], -line[2]], up));
        }
        for r in rig["telescope"].as_array().into_iter().flatten() {
            let names: Vec<&str> = r["parts"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect();
            if let (Some(p), Some(q)) = (at(names.first().copied()), at(names.last().copied())) { for n in names { put(Some(n), turn_to(less(q, p), UP)); } }
        }
    }
    out
}

/// A .blend project's parts by exported name: where each stands and what it hangs from.
fn blend_places(p: &Value) -> std::collections::HashMap<String, (D3, Option<String>)> {
    p["parts"].as_array().into_iter().flatten().filter_map(|x| Some((part_name(x["name"].as_str()?), (vec3(&x["origin"]).unwrap_or([0.0; 3]), x["parent"].as_str().map(part_name))))).collect()
}

/// The turns a .blend project's parts are exported with (none for a built mod, whose model has its own).
pub fn part_turns(p: &Value) -> std::collections::HashMap<String, Turn> {
    if p["source"]["kind"] != "blend" || !has_own(p) { return Default::default(); }
    turns_of(&p["rigFile"], &blend_places(p))
}

/// The project as Blender's exporter gets it: each turned part with its `turn`.
pub fn with_turns(p: &Value) -> Value {
    let turns = part_turns(p);
    let mut q = p.clone();
    for x in q["parts"].as_array_mut().into_iter().flatten() { if let Some(t) = x["name"].as_str().and_then(|n| turns.get(&part_name(n))) { x["turn"] = serde_json::json!(t); } }
    q
}

/// What the item places in a turned part's own frame (a lamp or a hose fitting on a ram's barrel), rewritten for the turn the part is exported with: the
/// editor holds it as if the part had none.
pub fn turn_item(item: &mut Value, turns: &std::collections::HashMap<String, Turn>) {
    if turns.is_empty() { return; }
    let fix = |r: &mut Value, part: &str, keys: &[&str]| {
        let Some(t) = r[part].as_str().and_then(|n| turns.get(n)).copied() else { return };
        for k in keys { if let Some(v) = r.get(*k).and_then(vec3) { r[*k] = serde_json::json!(into(&t, v).map(|x| (x * 1e5).round() / 1e5)); } }
    };
    let Some(m) = item.as_object_mut() else { return };
    for t in ["lamp", "tell_tale"] { for r in m.get_mut(t).and_then(|v| v.as_array_mut()).into_iter().flatten() { fix(r, "part", &["at", "aim"]); } }
    for t in ["exhaust", "warning_light"] { if let Some(r) = m.get_mut(t).filter(|r| r.is_object()) { fix(r, "part", &["at", "aim"]); } }
    for r in m.get_mut("hose").and_then(|v| v.as_array_mut()).into_iter().flatten() { fix(r, "from", &["at", "out"]); fix(r, "to", &["to_at", "to_out"]); }
}

#[cfg(test)]
mod turn_tests {
    use super::*;
    use serde_json::json;
    /// The developers' own models carry these turns: worked out from the pins alone they come out the same, aim and roll. (The large loader's halves are
    /// modelled along +z with no turn, and the game swings them onto their line, so they say nothing here.)
    #[test] fn the_games_own_ram_halves_have_the_turns_we_work_out() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Ref/official/examples_f2");
        for (ex, tables) in [("crawler_dozer", vec!["cylinder"]), ("articulated_hauler", vec!["pinned_ram"])] {
            let dir = root.join(ex);
            if !dir.join("mod.toml").exists() { continue; }
            let mut st = crate::new_state();
            crate::server::open_initial(&mut st, dir.to_str().unwrap()).unwrap();
            let places = st.scene["objects"].as_array().unwrap().iter().filter_map(|o| Some((o["name"].as_str()?.to_string(), (vec3(&o["origin"])?, o["parent"].as_str().map(String::from))))).collect();
            let turns = turns_of(&st.rig, &places);
            for t in tables { for r in st.rig[t].as_array().into_iter().flatten() { for k in ["barrel", "rod", "shaft"] {
                let Some(n) = r[k].as_str() else { continue };
                let rot: Vec<f64> = st.scene["objects"].as_array().unwrap().iter().find(|o| o["name"] == n).unwrap()["rot"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
                let got = turns[n];
                let d = |j: usize| (0..3).map(|c| got[j][c] * rot[3 * c + j]).sum::<f64>();
                assert!(d(2) > 0.9999 && d(0) > 0.9999, "{} {}: aim {} roll {}", ex, n, d(2), d(0));
            } } }
        }
    }
    #[test] fn a_lamp_on_a_turned_barrel_stays_where_it_was() {
        let t = turn_to([0.0, 1.0, 0.0], [0.0, 0.0, -1.0]).unwrap();
        let mut item = json!({"lamp": [{"part": "b", "at": [0.1, 0.2, 0.3], "aim": [0, 1, 0]}, {"part": "hull", "at": [1, 2, 3], "aim": [0, 0, 1]}]});
        turn_item(&mut item, &[("b".to_string(), t)].into_iter().collect());
        let back = out_of(&t, vec3(&item["lamp"][0]["at"]).unwrap());
        for (a, b) in back.iter().zip([0.1, 0.2, 0.3]) { assert!((a - b).abs() < 1e-4); }
        assert_eq!(item["lamp"][0]["aim"], json!([0.0, 0.0, 1.0]), "up the barrel is its own +z");
        assert_eq!(item["lamp"][1]["at"], json!([1, 2, 3]), "a part with no turn is left alone");
    }
}

/// Rows the Rig panel's helpers write name what is in the view, which in a .blend project are Blender objects: each one named that is not a model part yet
/// becomes one (`split_part`), and the row takes the part's name. A built mod's names stand. What could not be made a part is returned to be said.
pub fn adopt_objects(proj: &mut Value, doc: &mut Value, objs: &[(String, [f32; 3])]) -> Vec<String> {
    if proj["source"]["kind"] != "blend" { return vec![]; }
    let mut errs = vec![];
    let rs = rig_schema();
    let mut take = |s: &mut Value, errs: &mut Vec<String>| {
        let Some(n) = s.as_str().filter(|n| !n.is_empty()) else { return };
        if proj["parts"].as_array().map_or(false, |a| a.iter().any(|p| p["name"] == n)) { return; }
        let Some((_, at)) = objs.iter().find(|o| o.0 == n) else { return };
        match split_part(proj, n, *at) { Ok(p) => *s = Value::String(p), Err(e) => { if !errs.contains(&e) { errs.push(e); } } }
    };
    let Some(m) = doc.as_object_mut() else { return errs };
    for (t, v) in m.iter_mut() {
        // a belt loop's segments and pulleys (`<loop>_segment`, `<loop>_pulley`) are not in the schema's tables
        let keys: Vec<String> = match rs["tables"].get(t) {
            Some(s) => s["fields"].as_array().into_iter().flatten().filter(|f| f["ref"] == "part").filter_map(|f| f["key"].as_str().map(String::from)).collect(),
            None if t.ends_with("_segment") || t.ends_with("_pulley") => vec!["node".into()],
            None => continue,
        };
        let rows: Vec<&mut Value> = match v { Value::Array(a) => a.iter_mut().collect(), x => vec![x] };
        for r in rows { for k in &keys { match r.get_mut(k) { Some(Value::Array(a)) => for x in a { take(x, &mut errs); }, Some(x) => take(x, &mut errs), None => {} } } }
    }
    errs
}

/// The scene object a rig name stands for: the object of that name, or in a .blend project the (first) object the part of that name is made of.
pub fn object_of(proj: &Value, name: &str) -> String {
    if proj["source"]["kind"] != "blend" || proj["assign"][name]["part"].as_str() == Some(name) { return name.to_string(); }
    let mut v: Vec<&String> = proj["assign"].as_object().into_iter().flatten().filter(|(_, a)| a["part"].as_str() == Some(name)).map(|(o, _)| o).collect();
    v.sort();
    v.first().map_or_else(|| name.to_string(), |s| s.to_string())
}

/// A .blend project's parts as the packed model will hold them (`origin`, row-major `rot`), in the shape of a scene: for what reads a part's pose at rest.
pub fn packed_scene(p: &Value) -> Value {
    let turns = part_turns(p);
    let id: Turn = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    serde_json::json!({"objects": blend_places(p).into_iter().map(|(n, (o, _))| { let t = turns.get(&n).copied().unwrap_or(id); serde_json::json!({"name": n, "origin": o, "rot": [t[0][0], t[1][0], t[2][0], t[0][1], t[1][1], t[2][1], t[0][2], t[1][2], t[2][2]]}) }).collect::<Vec<_>>()})
}

#[cfg(test)]
mod adopt_tests {
    use super::*;
    use serde_json::json;
    #[test] fn objects_a_helper_names_become_parts() {
        let mut p = json!({"source": {"kind": "blend"}, "parts": [{"name": "hull", "origin": [0, 0, 0]}], "assign": {"Shoe \u{2022} 1": {"part": "hull"}, "roller": {"part": "hull"}, "seg": {"part": "hull"}, "gone": {"exclude": true}}});
        let objs: Vec<(String, [f32; 3])> = [("Shoe \u{2022} 1", [1.0, 0.0, 2.0]), ("roller", [1.0, 0.5, 0.0]), ("seg", [0.0; 3]), ("gone", [0.0; 3])].iter().map(|(n, o)| (n.to_string(), *o)).collect();
        let mut d = json!({"track": [{"node": "Shoe \u{2022} 1", "side": 1}], "wheel": [{"node": "roller"}, {"node": "gone"}], "main_segment": [{"node": "seg", "index": 0}], "posed": [{"part": "hull", "frame": 0}]});
        let errs = adopt_objects(&mut p, &mut d, &objs);
        assert_eq!(d["track"][0]["node"], "Shoe _ 1");
        assert_eq!(d["main_segment"][0]["node"], "seg");
        assert_eq!(errs.len(), 1, "{:?}", errs);
        let names: Vec<&str> = p["parts"].as_array().unwrap().iter().filter_map(|x| x["name"].as_str()).collect();
        for n in ["hull", "Shoe _ 1", "roller", "seg"] { assert_eq!(names.iter().filter(|x| **x == n).count(), 1, "{}: {:?}", n, names); }
        assert_eq!(object_of(&p, "Shoe _ 1"), "Shoe \u{2022} 1");
        assert_eq!(object_of(&p, "roller"), "roller");
        let again = d.clone();
        assert!(adopt_objects(&mut p, &mut d, &objs).len() == 1 && d == again, "a second time changes nothing");
    }
}
