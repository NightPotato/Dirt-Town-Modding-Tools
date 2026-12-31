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

/// A loop's points worked out from its supports, as the belt runs round them (each support's `r` is its radius to the belt's mid-line), in `[z, y]`:
/// from the tail pulley (the `"plain"` support furthest from the head) along the top run over the idlers to the head pulley (the `"drive"` support),
/// round it, back along the bottom run over the return rollers, and round the tail. A `"bend"` presses the belt from the side its centre is on, in the
/// run that passes nearest it. Between two rollers the belt is the tangent line; round each it is an arc. Empty without a drive and a plain support.
pub fn points_round_supports(supports: &[(f32, f32, f32, String)]) -> Vec<[f32; 2]> {
    let head = supports.iter().find(|s| s.3 == "drive");
    let tail = head.and_then(|h| supports.iter().filter(|s| s.3 == "plain").max_by(|a, b| (a.0 - h.0).abs().partial_cmp(&(b.0 - h.0).abs()).unwrap()));
    let (Some(h), Some(t)) = (head, tail) else { return vec![] };
    // worked out with the head ahead in z (a mirror otherwise, undone at the end), so the top run runs +z and the loop goes round clockwise
    let flip = h.0 < t.0;
    let m = |z: f32| if flip { -z } else { z };
    type C = ([f32; 2], f32, f32); // centre, radius, side: +1 the belt has the roller on its right (inside the loop), -1 on its left
    let (hc, tc) = ([m(h.0), h.1], [m(t.0), t.1]);
    let along = |c: [f32; 2]| { let d = [hc[0] - tc[0], hc[1] - tc[1]]; ((c[0] - tc[0]) * d[0] + (c[1] - tc[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-9) };
    let others: Vec<([f32; 2], f32, &str)> = supports.iter().filter(|s| !std::ptr::eq(*s, h) && !std::ptr::eq(*s, t)).map(|s| ([m(s.0), s.1], s.2, s.3.as_str())).collect();
    // a run's line at z through the tops (or for a bend, the centres) of what it rides on: for placing the bends
    let line_y = |pts: &Vec<[f32; 2]>, z: f32| -> f32 {
        let mut p = pts.clone(); p.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap());
        if let Some(w) = p.windows(2).find(|w| w[0][0] <= z && z <= w[1][0]) { let k = (z - w[0][0]) / (w[1][0] - w[0][0]).max(1e-9); w[0][1] + (w[1][1] - w[0][1]) * k } else { p.iter().min_by(|a, b| (a[0] - z).abs().partial_cmp(&(b[0] - z).abs()).unwrap()).map_or(0.0, |q| q[1]) }
    };
    let mut top_line: Vec<[f32; 2]> = vec![[tc[0], tc[1] + t.2], [hc[0], hc[1] + h.2]];
    top_line.extend(others.iter().filter(|o| o.2 == "idler").map(|o| [o.0[0], o.0[1] + o.1]));
    let mut bot_line: Vec<[f32; 2]> = vec![[tc[0], tc[1] - t.2], [hc[0], hc[1] - h.2]];
    bot_line.extend(others.iter().filter(|o| o.2 == "return").map(|o| [o.0[0], o.0[1] + o.1]));
    let (mut top, mut bot): (Vec<C>, Vec<C>) = (vec![], vec![]);
    for o in &others {
        match o.2 {
            "idler" => top.push((o.0, o.1, 1.0)),          // under the top run: inside the loop
            "return" => bot.push((o.0, o.1, -1.0)),        // under the bottom run: outside the loop
            _ => {
                let (ty, by) = (line_y(&top_line, o.0[0]), line_y(&bot_line, o.0[0]));
                let on_top = (o.0[1] - ty).abs() <= (o.0[1] - by).abs();
                let above = o.0[1] > if on_top { ty } else { by };
                // above the top run is outside the loop; above the bottom run is inside it
                top.extend(on_top.then(|| (o.0, o.1, if above { -1.0 } else { 1.0 })));
                bot.extend((!on_top).then(|| (o.0, o.1, if above { 1.0 } else { -1.0 })));
            }
        }
    }
    top.sort_by(|a, b| along(a.0).partial_cmp(&along(b.0)).unwrap());
    bot.sort_by(|a, b| along(b.0).partial_cmp(&along(a.0)).unwrap());
    let bot_n = bot.len();
    let mut ring: Vec<C> = vec![(tc, t.2, 1.0)];
    ring.extend(top); ring.push((hc, h.2, 1.0)); ring.extend(bot);
    // the tangent from circle a to circle b with each on its side: the belt's way u (angle th) and its right normal n
    let tangent = |a: &C, b: &C| -> ([f32; 2], [f32; 2]) {
        let d = [b.0[0] - a.0[0], b.0[1] - a.0[1]];
        let len = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-9);
        let k = b.2 * b.1 - a.2 * a.1;
        let th = d[1].atan2(d[0]) + (k / len).clamp(-1.0, 1.0).asin();
        let n = [th.sin(), -th.cos()];
        ([a.0[0] - a.2 * a.1 * n[0], a.0[1] - a.2 * a.1 * n[1]], [b.0[0] - b.2 * b.1 * n[0], b.0[1] - b.2 * b.1 * n[1]])
    };
    let n = ring.len();
    let legs: Vec<([f32; 2], [f32; 2])> = (0..n).map(|i| tangent(&ring[i], &ring[(i + 1) % n])).collect();
    let mut out: Vec<[f32; 2]> = vec![];
    for i in 0..n {
        let (start, end) = legs[i];
        out.push(start); out.push(end);
        // round the next circle, from where this leg meets it to where the next leg leaves it: clockwise for one on the right, else anticlockwise
        let c = &ring[(i + 1) % n];
        let a0 = (end[1] - c.0[1]).atan2(end[0] - c.0[0]);
        let next = legs[(i + 1) % n].0;
        let a1 = (next[1] - c.0[1]).atan2(next[0] - c.0[0]);
        let mut sweep = a1 - a0;
        let tau = std::f32::consts::TAU;
        let pulley = (i + 1) % n == 0 || (i + 1) % n == ring.len() - bot_n - 1;
        if pulley { if c.2 > 0.0 { while sweep > 1e-6 { sweep -= tau; } } else { while sweep < -1e-6 { sweep += tau; } } }
        else {
            // a roller is wrapped less than half round: the short way, and not at all where the belt turns away from it
            while sweep > std::f32::consts::PI { sweep -= tau; } while sweep < -std::f32::consts::PI { sweep += tau; }
            if sweep * c.2 > 0.0 { sweep = 0.0; }
        }
        let steps = (sweep.abs() / (10f32).to_radians()).ceil() as usize;
        for s in 1..steps { let a = a0 + sweep * s as f32 / steps as f32; out.push([c.0[0] + c.1 * a.cos(), c.0[1] + c.1 * a.sin()]); }
    }
    // the last point is the first leg's start again: drop it, and points closer than 1 mm
    let mut clean: Vec<[f32; 2]> = vec![];
    for p in out { if clean.last().map_or(true, |q: &[f32; 2]| (q[0] - p[0]).hypot(q[1] - p[1]) > 1e-3) { clean.push(p); } }
    if clean.len() > 1 && (clean[0][0] - clean[clean.len() - 1][0]).hypot(clean[0][1] - clean[clean.len() - 1][1]) < 1e-3 { clean.pop(); }
    // (the mirror undone keeps the order: the belt still runs along the top to the head)
    clean.iter().map(|p| [(m(p[0]) * 1e5).round() / 1e5, (p[1] * 1e5).round() / 1e5]).collect()
}

#[cfg(test)]
mod round_tests {
    use super::*;
    /// The crusher's loop worked out from its supports lies on the loop its rig file gives (within the belt's 2 cm thickness, both ways), and runs the same way round.
    #[test] fn the_crushers_loop_is_worked_out_from_its_supports() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Ref/official/examples_f2/wheeled_crusher/jaw_crusher_rig.toml");
        let Ok(text) = std::fs::read_to_string(&p) else { return };
        let rig: Value = serde_json::to_value(text.parse::<toml::Value>().unwrap()).unwrap();
        let sup: Vec<(f32, f32, f32, String)> = rig["main_support"].as_array().unwrap().iter().map(|s| (s["z"].as_f64().unwrap() as f32, s["y"].as_f64().unwrap() as f32, s["r"].as_f64().unwrap() as f32, s["kind"].as_str().unwrap().to_string())).collect();
        let got = points_round_supports(&sup);
        let file: Vec<[f32; 2]> = rig["loop"]["main"]["points"].as_array().unwrap().iter().map(|q| [q[0].as_f64().unwrap() as f32, q[1].as_f64().unwrap() as f32]).collect();
        let dist = |p: [f32; 2], line: &[[f32; 2]]| (0..line.len()).map(|i| { let (a, b) = (line[i], line[(i + 1) % line.len()]); let ab = [b[0] - a[0], b[1] - a[1]]; let t = (((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-9)).clamp(0.0, 1.0); ((p[0] - a[0] - ab[0] * t).powi(2) + (p[1] - a[1] - ab[1] * t).powi(2)).sqrt() }).fold(f32::MAX, f32::min);
        let worst_a = got.iter().map(|p| dist(*p, &file)).fold(0.0, f32::max);
        let worst_b = file.iter().map(|p| dist(*p, &got)).fold(0.0, f32::max);
        eprintln!("{} points; worst gap {:.4} m / {:.4} m", got.len(), worst_a, worst_b);
        assert!(worst_a < 0.025 && worst_b < 0.025, "gaps {} {}", worst_a, worst_b);
        // the same way round: the signed area has the file's sign
        let area = |l: &[[f32; 2]]| (0..l.len()).map(|i| { let (a, b) = (l[i], l[(i + 1) % l.len()]); a[0] * b[1] - b[0] * a[1] }).sum::<f32>();
        assert_eq!(area(&got).signum(), area(&file).signum());
        assert!((got[0][0] - file[0][0]).abs() < 0.05 && (got[0][1] - file[0][1]).abs() < 0.02, "starts on the tail's top: {:?} vs {:?}", got[0], file[0]);
    }
}

#[cfg(test)]
mod shape_tests {
    use super::*;
    fn s(z: f32, y: f32, r: f32, k: &str) -> (f32, f32, f32, String) { (z, y, r, k.to_string()) }
    fn length(p: &[[f32; 2]]) -> f32 { (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); (b[0] - a[0]).hypot(b[1] - a[1]) }).sum() }
    /// Two pulleys, 4 m apart: two straight runs and a whole turn round, whichever way the head lies.
    #[test] fn two_pulleys_make_a_stadium_either_way_round() {
        for head in [4.0, -4.0] {
            let p = points_round_supports(&[s(0.0, 1.0, 0.2, "plain"), s(head, 1.0, 0.2, "drive")]);
            assert!((length(&p) - (8.0 + std::f32::consts::TAU * 0.2)).abs() < 0.02, "{}: {}", head, length(&p));
            assert!((p[0][0]).abs() < 1e-3 && (p[0][1] - 1.2).abs() < 1e-3, "starts on top of the tail: {:?}", p[0]);
            // the top run goes to the head
            assert!((p[1][0] - head).abs() < 1e-3 && (p[1][1] - 1.2).abs() < 1e-3, "{}: {:?}", head, &p[..3]);
        }
    }
    /// A flat conveyor on idlers and return rollers, unlike pulleys, and its mirror image: every point clears every roller, the one the mirror of the other.
    #[test] fn a_flat_conveyor_and_its_mirror_clear_their_rollers() {
        let make = |f: f32| vec![s(0.0, 1.0, 0.15, "plain"), s(f * 5.0, 1.05, 0.25, "drive"), s(f * 1.5, 1.05, 0.06, "idler"), s(f * 3.0, 1.09, 0.06, "idler"), s(f * 2.5, 0.72, 0.05, "return"), s(f * 4.4, 0.85, 0.05, "bend")];
        let (a, b) = (points_round_supports(&make(1.0)), points_round_supports(&make(-1.0)));
        for (pts, f) in [(&a, 1.0), (&b, -1.0)] {
            for r in make(f) { for q in pts.iter() { assert!((q[0] - r.0).hypot(q[1] - r.1) > r.2 - 2e-3, "{:?} cuts into {:?}", q, r); } }
            assert!(length(pts) > 10.0 && length(pts) < 12.0, "{}", length(pts));
        }
        assert!((length(&a) - length(&b)).abs() < 1e-3);
    }
    #[test] fn a_loop_needs_its_two_pulleys() { assert!(points_round_supports(&[s(0.0, 1.0, 0.2, "plain"), s(1.0, 1.0, 0.1, "idler")]).is_empty()); }
}
