//! A belt's loop in the rig file, as the developers' README describes it: `[loop.<name>]` with its `points`, then the rows named after it,
//! `[[<name>_segment]]`, `[[<name>_support]]` and `[[<name>_pulley]]`. The checker refuses what the README refuses; the view draws the loop.
use serde_json::Value;

pub type V3 = [f32; 3];

/// The README's limits: a rig may hold 4 loops, each up to 256 points, 512 segments, 64 supports and 8 pulleys.
pub const MAX_LOOPS: usize = 4;
pub const MAX_POINTS: usize = 256;
pub const MAX_SEGMENTS: usize = 512;
pub const MAX_SUPPORTS: usize = 64;
pub const MAX_PULLEYS: usize = 8;
const KINDS: &[&str] = &["plain", "idler", "return", "bend", "drive"];

fn rows<'a>(rig: &'a Value, name: &str, what: &str) -> &'a [Value] { rig[format!("{}_{}", name, what)].as_array().map(|a| a.as_slice()).unwrap_or(&[]) }
fn vec3(v: &Value) -> Option<V3> { let a = v.as_array()?; if a.len() != 3 { return None; } Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32, a[2].as_f64()? as f32]) }

/// What is wrong with the loop `name` of the rig (a rig as JSON), in the README's words; `known_part` says whether the model has a part of that name (always true when it is not known).
pub fn problems(rig: &Value, name: &str, known_part: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut out = vec![];
    let lp = &rig["loop"][name];
    let w = format!("[loop.{}]", name);
    if !lp.is_object() { return out; }
    match lp["points"].as_array() {
        Some(p) if p.len() < 3 => out.push(format!("{} has {} points: a loop needs at least 3", w, p.len())),
        Some(p) if p.len() > MAX_POINTS => out.push(format!("{} has {} points: a loop holds up to {}", w, p.len(), MAX_POINTS)),
        Some(p) => { for (i, q) in p.iter().enumerate() { if vec3(q).is_none() { out.push(format!("{} points[{}] is not a [z, y, 0] triple of numbers", w, i)); break; } } }
        None => out.push(format!("{} has no points: the loop's mid-line as [z, y, 0] triples", w)),
    }
    if let Some(wd) = lp["width"].as_f64() { if wd <= 0.0 { out.push(format!("{} width must be above 0", w)); } } else { out.push(format!("{} has no width", w)); }
    for k in ["axis_x", "axis_y", "axis_z"] { if !lp[k].is_null() && vec3(&lp[k]).is_none() { out.push(format!("{} {} must be three numbers", w, k)); } }
    let seg = rows(rig, name, "segment");
    if seg.len() < 3 { out.push(format!("{} has {} [[{}_segment]] rows: at least 3", w, seg.len(), name)); }
    if seg.len() > MAX_SEGMENTS { out.push(format!("{} has {} segments: a loop holds up to {}", w, seg.len(), MAX_SEGMENTS)); }
    let mut idx: Vec<i64> = vec![];
    for (i, s) in seg.iter().enumerate() {
        match s["index"].as_i64() { Some(n) if n >= 0 && !idx.contains(&n) => idx.push(n), Some(n) if n >= 0 => out.push(format!("[[{}_segment]][{}] index {} is used twice", name, i, n)), _ => out.push(format!("[[{}_segment]][{}] needs an index, its place round the loop from 0", name, i)) }
        match s["node"].as_str() { Some(n) if !known_part(n) => out.push(format!("[[{}_segment]][{}] node '{}' names no part of the model", name, i, n)), None => out.push(format!("[[{}_segment]][{}] needs a node, a part of the model", name, i)), _ => {} }
    }
    let sup = rows(rig, name, "support");
    if sup.len() > MAX_SUPPORTS { out.push(format!("{} has {} supports: a loop holds up to {}", w, sup.len(), MAX_SUPPORTS)); }
    for (i, s) in sup.iter().enumerate() {
        match s["kind"].as_str() { Some(k) if KINDS.contains(&k) => {}, other => out.push(format!("[[{}_support]][{}] kind {:?} must be one of plain, idler, return, bend, drive", name, i, other.unwrap_or(""))) }
        for k in ["z", "y", "r"] { if s[k].as_f64().is_none() { out.push(format!("[[{}_support]][{}] needs {}", name, i, k)); } }
        if s["r"].as_f64().map_or(false, |r| r <= 0.0) { out.push(format!("[[{}_support]][{}] r must be above 0", name, i)); }
    }
    if !sup.iter().any(|s| s["kind"] == "drive") { out.push(format!("{} has no \"drive\" support: the head pulley, which drives the belt and which it pours over", w)); }
    if !sup.iter().any(|s| s["kind"] == "plain") { out.push(format!("{} has no \"plain\" support: the hindmost one is the tail pulley", w)); }
    let pul = rows(rig, name, "pulley");
    if pul.len() > MAX_PULLEYS { out.push(format!("{} has {} pulleys: a loop holds up to {}", w, pul.len(), MAX_PULLEYS)); }
    for (i, p) in pul.iter().enumerate() {
        match p["node"].as_str() { Some(n) if !known_part(n) => out.push(format!("[[{}_pulley]][{}] node '{}' names no part of the model", name, i, n)), None => out.push(format!("[[{}_pulley]][{}] needs a node, a part of the model", name, i)), _ => {} }
        if !p["radius_m"].as_f64().map_or(false, |r| r > 0.0) { out.push(format!("[[{}_pulley]][{}] needs radius_m above 0", name, i)); }
        // the segments and the pulleys are posed by the belt: no part is named twice
        if let Some(n) = p["node"].as_str() { if seg.iter().any(|s| s["node"] == n) { out.push(format!("part '{}' is both a segment and a pulley of {}", n, w)); } }
    }
    out
}

/// The rig's loops: how many (the README allows 4).
pub fn too_many_loops(rig: &Value) -> bool { rig["loop"].as_object().map_or(false, |l| l.len() > MAX_LOOPS) }

/// A loop as it is drawn: the mid-line closed, the rollers (kind, centre, radius) and the pulleys' radii, all in the model's frame.
pub struct Shape { pub ay: V3, pub az: V3, pub line: Vec<V3>, pub supports: Vec<(String, V3, f32)>, pub pulleys: Vec<(String, f32)>, pub width: f32 }

/// The loop `name` in the model's frame: a point `[z, y, 0]` stands at `z * axis_z + y * axis_y` (the table's axes default to the model's own).
pub fn shape(rig: &Value, name: &str) -> Option<Shape> {
    let lp = &rig["loop"][name];
    let pts = lp["points"].as_array()?;
    let ax = |k: &str, d: V3| vec3(&lp[k]).unwrap_or(d);
    let (ay, az) = (ax("axis_y", [0.0, 1.0, 0.0]), ax("axis_z", [0.0, 0.0, 1.0]));
    let at = |z: f32, y: f32| [z * az[0] + y * ay[0], z * az[1] + y * ay[1], z * az[2] + y * ay[2]];
    let mut line: Vec<V3> = pts.iter().filter_map(vec3).map(|p| at(p[0], p[1])).collect();
    if line.len() < 3 { return None; }
    line.push(line[0]);
    let supports = rows(rig, name, "support").iter().filter_map(|s| Some((s["kind"].as_str()?.to_string(), at(s["z"].as_f64()? as f32, s["y"].as_f64()? as f32), s["r"].as_f64()? as f32))).collect();
    let pulleys = rows(rig, name, "pulley").iter().filter_map(|p| Some((p["node"].as_str()?.to_string(), p["radius_m"].as_f64()? as f32))).collect();
    Some(Shape { ay, az, line, supports, pulleys, width: lp["width"].as_f64().unwrap_or(0.5) as f32 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn good() -> Value {
        json!({"loop": {"main": {"points": [[0.0,0.0,0],[1.0,0.0,0],[1.0,1.0,0]], "width": 0.5}},
            "main_segment": [{"node":"s0","index":0},{"node":"s1","index":1},{"node":"s2","index":2}],
            "main_support": [{"z":0.0,"y":0.0,"r":0.1,"kind":"plain"},{"z":1.0,"y":1.0,"r":0.1,"kind":"drive"}],
            "main_pulley": [{"node":"tail","radius_m":0.1}]})
    }
    fn any(rig: &Value, text: &str) -> bool { problems(rig, "main", &|_| true).iter().any(|p| p.contains(text)) }

    #[test] fn a_whole_loop_has_no_problems() { assert_eq!(problems(&good(), "main", &|_| true), Vec::<String>::new()); }
    #[test] fn a_loop_needs_three_segments() { let mut r = good(); r["main_segment"].as_array_mut().unwrap().pop(); assert!(any(&r, "at least 3")); }
    #[test] fn a_loop_needs_its_drive_and_its_tail() {
        let mut r = good(); r["main_support"][1]["kind"] = json!("idler"); assert!(any(&r, "no \"drive\" support"));
        let mut r = good(); r["main_support"][0]["kind"] = json!("bend"); assert!(any(&r, "no \"plain\" support"));
    }
    #[test] fn a_segment_index_is_used_once_and_a_kind_is_known() {
        let mut r = good(); r["main_segment"][2]["index"] = json!(0); assert!(any(&r, "used twice"));
        let mut r = good(); r["main_support"][0]["kind"] = json!("roller"); assert!(any(&r, "must be one of"));
    }
    #[test] fn a_part_the_model_lacks_is_named() { assert!(problems(&good(), "main", &|n| n != "s1").iter().any(|p| p.contains("'s1' names no part"))); }
    #[test] fn the_limits_hold() {
        let mut r = good(); r["main_pulley"] = Value::Array((0..9).map(|_| json!({"node":"x","radius_m":0.1})).collect()); assert!(any(&r, "9 pulleys"));
        let mut r = good(); r["loop"]["main"]["points"] = Value::Array((0..257).map(|_| json!([0.0,0.0,0])).collect()); assert!(any(&r, "257 points"));
        let mut r = good(); for n in ["a", "b", "c", "d"] { r["loop"][n] = json!({}); } assert!(too_many_loops(&r));
    }
    #[test] fn the_shape_turns_by_its_axes() {
        let mut r = good(); r["loop"]["main"]["axis_z"] = json!([0.0, 0.0, -1.0]);
        let s = shape(&r, "main").unwrap();
        assert_eq!(s.line.len(), 4); assert_eq!(s.line[1], [0.0, 0.0, -1.0]); assert_eq!(s.line[0], s.line[3]);
    }
    #[test] fn the_official_crusher_loop_has_no_problems() {
        let Ok(t) = std::fs::read_to_string("../../Ref/official/examples_f2/wheeled_crusher/jaw_crusher_rig.toml") else { return };
        let rig = serde_json::to_value(t.parse::<toml::Value>().unwrap()).unwrap();
        assert_eq!(problems(&rig, "main", &|_| true), Vec::<String>::new());
        let s = shape(&rig, "main").unwrap();
        assert!(s.line.len() > 10 && s.supports.len() > 3 && s.pulleys.len() == 2);
    }
}
