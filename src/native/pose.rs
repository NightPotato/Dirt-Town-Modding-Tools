//! Pose preview: swing the joints with sliders and see the bodies, the model's parts and the overlays follow. A body stands where its parent stands,
//! moved by the joint between them (a hinge turns about its axis through its pivot, a slider moves along its axis, a gimbal or articulation turns
//! about each of its axes in turn). A model part rides the body found by `bind_of`.
use super::viewport::{add, cross, dot, mul, norm, sub, Obj, V3};
use serde_json::Value;
use std::collections::HashMap;

/// A 4x4 transform, column-major as OpenGL takes it.
pub type Mat = [f32; 16];
pub const IDENT: Mat = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

pub fn mat_mul(a: &Mat, b: &Mat) -> Mat {
    let mut r = [0.0; 16];
    for c in 0..4 { for rw in 0..4 { for k in 0..4 { r[c * 4 + rw] += a[k * 4 + rw] * b[c * 4 + k]; } } }
    r
}
pub fn translation(t: V3) -> Mat { let mut m = IDENT; m[12] = t[0]; m[13] = t[1]; m[14] = t[2]; m }
pub fn point(m: &Mat, p: V3) -> V3 { [0, 1, 2].map(|r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r]) }
pub fn dir(m: &Mat, v: V3) -> V3 { [0, 1, 2].map(|r| m[r] * v[0] + m[4 + r] * v[1] + m[8 + r] * v[2]) }
pub fn is_identity(m: &Mat) -> bool { m.iter().zip(IDENT.iter()).all(|(a, b)| (a - b).abs() < 1e-5) }
/// The inverse of a rigid transform (a turn and a move, no scale).
pub fn inverse_rigid(m: &Mat) -> Mat {
    let mut r = IDENT;
    for c in 0..3 { for rw in 0..3 { r[c * 4 + rw] = m[rw * 4 + c]; } }
    let t = [m[12], m[13], m[14]];
    for rw in 0..3 { r[12 + rw] = -(r[rw] * t[0] + r[4 + rw] * t[1] + r[8 + rw] * t[2]); }
    r
}

/// A turn of `deg` degrees (right-handed) about the line through `at` along `axis`.
pub fn rotate_about(axis: V3, deg: f32, at: V3) -> Mat {
    let k = norm(axis);
    let (s, c) = deg.to_radians().sin_cos();
    let rot = |v: V3| add(add(mul(v, c), mul(cross(k, v), s)), mul(k, dot(k, v) * (1.0 - c)));
    let cols = [rot([1.0, 0.0, 0.0]), rot([0.0, 1.0, 0.0]), rot([0.0, 0.0, 1.0])];
    let ra = [0, 1, 2].map(|r| cols[0][r] * at[0] + cols[1][r] * at[1] + cols[2][r] * at[2]);
    let t = sub(at, ra);
    [cols[0][0], cols[0][1], cols[0][2], 0.0, cols[1][0], cols[1][1], cols[1][2], 0.0, cols[2][0], cols[2][1], cols[2][2], 0.0, t[0], t[1], t[2], 1.0]
}

fn v3(x: &Value) -> Option<V3> { let a = x.as_array()?; if a.len() != 3 { return None; } Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32, a[2].as_f64()? as f32]) }

/// Where each body stands for a pose (`pose`: joint name, or `joint.axis`, to degrees or metres). The first body is the root and stays put.
pub fn body_mats(item: &Value, pose: &HashMap<String, f64>) -> HashMap<String, Mat> {
    let mut mats = HashMap::new();
    let Some(root) = item["body"].as_array().and_then(|b| b.first()).and_then(|b| b["name"].as_str()) else { return mats };
    mats.insert(root.to_string(), IDENT);
    let val = |k: &str| pose.get(k).copied().unwrap_or(0.0) as f32;
    for j in item["joint"].as_array().into_iter().flatten() {
        let (Some(parent), Some(child)) = (j["parent"].as_str(), j["child"].as_str()) else { continue };
        let Some(pm) = mats.get(parent).copied() else { continue };
        let name = j["name"].as_str().unwrap_or("");
        let mut m = IDENT;
        match j["kind"].as_str().unwrap_or("") {
            "hinge" => if let (Some(ax), Some(at)) = (v3(&j["axis"]), v3(&j["at"])) { m = rotate_about(ax, val(name), at); },
            "slider" => if let Some(ax) = v3(&j["axis"]) { m = translation(mul(norm(ax), val(name))); },
            "gimbal" | "articulation" => if let Some(at) = v3(&j["at"]) {
                for a in j["axes"].as_array().into_iter().flatten() {
                    let ang = if a["set"] == true { a["reads"].as_str().map_or(0.0, |r| val(r)) } else { val(&format!("{}.{}", name, a["name"].as_str().unwrap_or(""))) };
                    if ang != 0.0 { if let Some(ax) = v3(&a["axis"]) { m = mat_mul(&m, &rotate_about(ax, ang, at)); } }
                }
            },
            _ => {}
        }
        mats.insert(child.to_string(), mat_mul(&pm, &m));
    }
    // the body the driver sits on stays put when the root is only a steering axle: turn the axle, not the machine behind it
    if let Some(a) = anchor_body(item).and_then(|a| mats.get(&a).copied()).filter(|a| !is_identity(a)) {
        let inv = inverse_rigid(&a);
        for m in mats.values_mut() { *m = mat_mul(&inv, m); }
    }
    // let go, a coupler tool is turned `stand_deg` about its frame's x (the pose's `stand`, from 0 to that figure)
    let stand = pose.get("stand").copied().unwrap_or(0.0) as f32;
    if stand != 0.0 && item["s_pins"]["stand_deg"].is_number() {
        let t = rotate_about([1.0, 0.0, 0.0], stand, [0.0; 3]);
        for m in mats.values_mut() { *m = mat_mul(&t, m); }
    }
    mats
}

/// The body the pose holds still. Normally the first body (a base, a hull). When the seat is on another body and the only joints between the two are
/// articulations (a front axle that steers, a hauler's hitch), the seat's body: the preview then turns the axle or the trailing half, as a driver sees it.
pub fn anchor_body(item: &Value) -> Option<String> {
    let bodies = item["body"].as_array()?;
    let root = bodies.first()?["name"].as_str()?;
    let seat = item["seat"].as_array().and_then(|s| s.iter().find_map(|x| x["body"].as_str()))
        .or_else(|| item["seat"]["body"].as_str())?;
    if seat == root { return None; }
    let joints = item["joint"].as_array()?;
    let mut cur = seat;
    for _ in 0..64 {
        if cur == root { return Some(seat.to_string()); }
        let j = joints.iter().find(|j| j["child"] == cur)?;
        if j["kind"] != "articulation" { return None; }
        cur = j["parent"].as_str()?;
    }
    None
}

/// Which body a model part rides: a manual choice (`bind`), a body drawing the part (or an ancestor of it), a gimbal axis naming the part (its joint's
/// child), else the first body.
pub fn bind_of(item: &Value, bind: &Value, rig: &HashMap<String, String>, objs: &[Obj], idx: usize) -> Option<String> {
    let bodies = item["body"].as_array()?;
    let mut part = objs.get(idx)?.name.clone();
    for _ in 0..100 {
        if let Some(m) = bind[part.as_str()].as_str() { if bodies.iter().any(|b| b["name"] == m) { return Some(m.to_string()); } }
        if let Some(b) = rig.get(&part) { return Some(b.clone()); }
        if let Some(b) = bodies.iter().find(|b| b["part"] == part.as_str()) { return b["name"].as_str().map(String::from); }
        for j in item["joint"].as_array().into_iter().flatten() { for a in j["axes"].as_array().into_iter().flatten() { if a["part"] == part.as_str() { return j["child"].as_str().map(String::from); } } }
        match objs.iter().find(|o| o.name == part).and_then(|o| o.parent.clone()) { Some(p) => part = p, None => break }
    }
    bodies.first().and_then(|b| b["name"].as_str()).map(String::from)
}

/// Which body a model object rides in a project: a mod's mesh parts as `bind_of` reads them; a `.blend`'s objects through the model part they are
/// assigned to (`assign`) and that part's parents (`parts`). An object left out of the model rides nothing.
pub fn bind_of_project(proj: &Value, rig: &HashMap<String, String>, objs: &[Obj], idx: usize) -> Option<String> {
    let item = &proj["item"];
    if proj["source"]["kind"] != "blend" { return bind_of(item, &proj["bind"], rig, objs, idx); }
    let bodies = item["body"].as_array()?;
    let a = &proj["assign"][objs.get(idx)?.name.as_str()];
    if a["exclude"] == true { return None; }
    let mut part = a["part"].as_str()?.to_string();
    for _ in 0..100 {
        if let Some(m) = proj["bind"][part.as_str()].as_str() { if bodies.iter().any(|b| b["name"] == m) { return Some(m.to_string()); } }
        if let Some(b) = rig.get(&part) { return Some(b.clone()); }
        if let Some(b) = bodies.iter().find(|b| b["part"] == part.as_str()) { return b["name"].as_str().map(String::from); }
        for j in item["joint"].as_array().into_iter().flatten() { for ax in j["axes"].as_array().into_iter().flatten() { if ax["part"] == part.as_str() { return j["child"].as_str().map(String::from); } } }
        match proj["parts"].as_array().and_then(|ps| ps.iter().find(|p| p["name"] == part.as_str())).and_then(|p| p["parent"].as_str()) { Some(p) => part = p.to_string(), None => break }
    }
    bodies.first().and_then(|b| b["name"].as_str()).map(String::from)
}

/// The wheel hubs in the order the rig file counts them: a track pair's stations first (no body), then two wheels for each axle, the axles grouped by their body in the
/// order the bodies first appear. Each is (body, axle).
pub fn hubs(item: &Value) -> Vec<(Option<String>, Option<String>)> {
    let mut out: Vec<(Option<String>, Option<String>)> = vec![];
    for t in item["track_pair"].as_array().into_iter().flatten() { for _ in 0..2 * t["stations"].as_u64().unwrap_or(0) { out.push((None, None)); } }
    let axles = item["axle"].as_array().cloned().unwrap_or_default();
    let mut order: Vec<String> = vec![];
    for a in &axles { if let Some(b) = a["body"].as_str() { if !order.iter().any(|o| o == b) { order.push(b.to_string()); } } }
    for b in &order { for a in axles.iter().filter(|x| x["body"] == b.as_str()) { for _ in 0..2 { out.push((Some(b.clone()), a["name"].as_str().map(String::from))); } } }
    // on the running gear's rows the hubs are the [[wheel]] rows, in order, each on the body it rides (no axle)
    for b in crate::running_gear::wheel_bodies(item) { out.push((b, None)); }
    out
}

/// A strut axle's travel in metres: (shortest, longest, where the model stands its wheel). The file does not say where the model stands the wheel: mid-travel is assumed.
pub fn strut_travel(item: &Value, axle: &Value) -> (f64, f64, f64) {
    let wh = &item["wheels"];
    let lo = axle["suspension_min"].as_f64().or(wh["suspension_min"].as_f64()).unwrap_or(0.05);
    let hi = axle["suspension_max"].as_f64().or(wh["suspension_max"].as_f64()).unwrap_or(0.35);
    (lo, hi, (lo + hi) / 2.0)
}

/// Move each strut axle's wheel parts through the pose's `susp.<axle>` travel (a longer strut puts the wheel lower), inside the axle's body.
pub fn susp_mats(proj: &Value, rig: &Value, pose: &HashMap<String, f64>, objs: &[Obj], bodies: &HashMap<String, Mat>, m: &mut [Mat]) {
    let item = &proj["item"];
    let hubs = hubs(item);
    for r in rig["road_wheel"].as_array().into_iter().flatten() {
        let Some((Some(body), Some(axle))) = r["wheel"].as_u64().and_then(|w| hubs.get(w as usize)).cloned() else { continue };
        let strut = item["axle"].as_array().and_then(|a| a.iter().find(|x| x["name"] == axle.as_str())).map_or(false, |a| a["mount"].as_str().unwrap_or("strut") == "strut");
        let off = pose.get(&format!("susp.{}", axle)).copied().unwrap_or(0.0) as f32;
        if !strut || off == 0.0 { continue; }
        let b = bodies.get(&body).copied().unwrap_or(IDENT);
        let shift = mat_mul(&b, &mat_mul(&translation([0.0, -off, 0.0]), &inverse_rigid(&b)));
        let Some(part) = r["part"].as_str() else { continue };
        for i in 0..objs.len() {
            let mut cur = Some(objs[i].name.as_str());
            let mut under = false;
            for _ in 0..64 { match cur { Some(x) if x == part => { under = true; break; } Some(x) => cur = objs.iter().find(|q| q.name == x).and_then(|q| q.parent.as_deref()), None => break } }
            if under { m[i] = mat_mul(&shift, &m[i]); }
        }
    }
}

/// Which body each part of the rig file rides: its `posed`, `rigid_axle`, `beam` and `chain` rows name a frame of `[model] frames` (a body, or a tailgate's container body),
/// the `road_wheel` rows a wheel hub, the `cylinder` rows the bodies their ends ride. A mod's own file decides this for the parts it lays out, whatever the item's bodies name.
pub fn rig_map(proj: &Value, rig: &Value, objs: &[Obj]) -> HashMap<String, String> {
    let item = &proj["item"];
    let mut map: HashMap<String, String> = HashMap::new();
    let Some(frames) = item["model"]["frames"].as_array() else { return map };
    let frame_body = |k: usize| -> Option<String> {
        let f = frames.get(k)?;
        if let Some(b) = f["body"].as_str() { return Some(b.to_string()); }
        let t = f["tailgate"].as_str()?;
        let g = item["tailgate"].as_array()?.iter().find(|x| x["name"] == t)?;
        item["container"].as_array()?.iter().find(|c| c["name"] == g["container"])?["body"].as_str().map(String::from)
    };
    for t in ["posed", "rigid_axle", "beam", "chain"] {
        for r in rig[t].as_array().into_iter().flatten() {
            if let (Some(p), Some(b)) = (r["part"].as_str(), r["frame"].as_u64().and_then(|k| frame_body(k as usize))) { map.insert(p.to_string(), b); }
        }
    }
    let hubs = hubs(item);
    for r in rig["road_wheel"].as_array().into_iter().flatten() {
        if let (Some(p), Some((Some(b), _))) = (r["part"].as_str(), r["wheel"].as_u64().or_else(|| r["wheels"][0].as_u64()).and_then(|w| hubs.get(w as usize))) { map.insert(p.to_string(), b.clone()); }
    }
    for r in rig["cylinder"].as_array().into_iter().flatten() {
        let at = |n: Option<&str>| n.and_then(|n| objs.iter().position(|o| o.name == n)).and_then(|i| bind_of_project(proj, &map, objs, i));
        let (b, s) = (at(r["base"].as_str()), at(r["end"].as_str()));
        if let (Some(p), Some(b)) = (r["barrel"].as_str(), b) { map.insert(p.to_string(), b); }
        if let (Some(p), Some(s)) = (r["shaft"].as_str(), s) { map.insert(p.to_string(), s); }
    }
    map
}

/// One matrix per model part (identity for a part that rides the root, or when nothing is posed).
pub fn object_mats(proj: &Value, rig: &Value, objs: &[Obj], bodies: &HashMap<String, Mat>) -> Vec<Mat> {
    let rm = rig_map(proj, rig, objs);
    (0..objs.len()).map(|i| bind_of_project(proj, &rm, objs, i).and_then(|b| bodies.get(&b).copied()).unwrap_or(IDENT)).collect()
}

/// One slider of the Pose tab.
#[derive(Clone, Debug, PartialEq)]
pub struct PoseAxis { pub key: String, pub joint: String, pub label: String, pub lo: f64, pub hi: f64, pub unit: &'static str }

/// The sliders of an item: a hinge's degrees between its stops (a turning one is free), a slider's metres, each unscripted gimbal axis.
pub fn pose_axes(item: &Value) -> Vec<PoseAxis> {
    let mut out = vec![];
    for j in item["joint"].as_array().into_iter().flatten() {
        let name = j["name"].as_str().unwrap_or("").to_string();
        match j["kind"].as_str().unwrap_or("") {
            "hinge" => {
                let (lo, hi) = if j["turns"] == true { (-180.0, 180.0) } else { (j["min_deg"].as_f64().unwrap_or(-90.0), j["max_deg"].as_f64().unwrap_or(90.0)) };
                out.push(PoseAxis { key: name.clone(), joint: name.clone(), label: name, lo, hi, unit: "°" });
            }
            "slider" => out.push(PoseAxis { key: name.clone(), joint: name.clone(), label: name, lo: j["min"].as_f64().unwrap_or(0.0), hi: j["max"].as_f64().unwrap_or(1.0), unit: " m" }),
            "gimbal" | "articulation" => for a in j["axes"].as_array().into_iter().flatten().filter(|a| a["set"] != true) {
                let (Some(lo), Some(hi)) = (a["min_deg"].as_f64(), a["max_deg"].as_f64()) else { continue };
                if lo == 0.0 && hi == 0.0 { continue; }
                let an = a["name"].as_str().unwrap_or("");
                out.push(PoseAxis { key: format!("{}.{}", name, an), joint: name.clone(), label: format!("{}.{}", name, an), lo, hi, unit: "°" });
            },
            _ => {}
        }
    }
    // a coupler tool let go is turned `stand_deg` about its frame's x before it stands on its lowest corner: a slider previews that turn (the claw's 90)
    if let Some(deg) = item["s_pins"]["stand_deg"].as_f64().filter(|d| d.abs() > 1e-9) {
        out.push(PoseAxis { key: "stand".into(), joint: "stand".into(), label: format!("let go (stand_deg {})", deg), lo: deg.min(0.0), hi: deg.max(0.0), unit: "°" });
    }
    // the running gear's frames: each moving one turns or slides the wheels on it (free ones too: a pod or a walking beam to see)
    for f in crate::running_gear::resolve(item).0["frame"].as_array().into_iter().flatten() {
        let name = f["name"].as_str().unwrap_or("").to_string();
        let (lo, hi, unit) = if f.get("turn").is_some() { (f["turn"]["min_deg"].as_f64().unwrap_or(0.0), f["turn"]["max_deg"].as_f64().unwrap_or(0.0), "°") } else if f.get("slide").is_some() { (f["slide"]["min"].as_f64().unwrap_or(0.0), f["slide"]["max"].as_f64().unwrap_or(0.0), " m") } else { continue };
        if lo == hi { continue; }
        out.push(PoseAxis { key: format!("frame.{}", name), joint: name.clone(), label: format!("frame {}", name), lo, hi, unit });
    }
    // the struts: each axle that hangs on a spring slides its wheels through the travel the game allows
    for a in item["axle"].as_array().into_iter().flatten().filter(|a| a["mount"].as_str().unwrap_or("strut") == "strut") {
        let name = a["name"].as_str().unwrap_or("").to_string();
        let (lo, hi, drop) = strut_travel(item, a);
        out.push(PoseAxis { key: format!("susp.{}", name), joint: name.clone(), label: format!("{} suspension", name), lo: ((lo - drop) * 1000.0).round() / 1000.0, hi: ((hi - drop) * 1000.0).round() / 1000.0, unit: " m" });
    }
    out
}

pub fn is_posed(pose: &HashMap<String, f64>) -> bool { pose.values().any(|v| v.abs() > 1e-9) }

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn close(a: V3, b: V3) -> bool { (0..3).all(|i| (a[i] - b[i]).abs() < 1e-4) }

    #[test]
    fn a_hinge_turns_its_child_about_the_pivot() {
        let item = json!({"body": [{"name": "base"}, {"name": "arm"}], "joint": [{"name": "boom", "kind": "hinge", "parent": "base", "child": "arm", "at": [0, 1, 0], "axis": [1, 0, 0]}]});
        let rest = body_mats(&item, &HashMap::new());
        assert!(is_identity(&rest["arm"]) && is_identity(&rest["base"]));
        let m = body_mats(&item, &HashMap::from([("boom".to_string(), 90.0)]));
        // 90 degrees about +x through (0,1,0): a point 1 m ahead of the pivot (z = 1) goes up (y = 2); the pivot itself stays
        assert!(close(point(&m["arm"], [0.0, 1.0, 1.0]), [0.0, 0.0, 0.0]) || close(point(&m["arm"], [0.0, 1.0, 1.0]), [0.0, 2.0, 0.0]), "{:?}", point(&m["arm"], [0.0, 1.0, 1.0]));
        assert!(close(point(&m["arm"], [0.0, 1.0, 0.0]), [0.0, 1.0, 0.0]), "the pivot does not move");
        // right-handed: +x turn by 90: z -> -y (so (0,1,1) -> (0,1-1,0) = (0,0,0))
        assert!(close(point(&m["arm"], [0.0, 1.0, 1.0]), [0.0, 0.0, 0.0]));
        assert!(is_identity(&m["base"]), "the root stays put");
    }

    #[test]
    fn joints_compose_down_the_chain_and_sliders_translate() {
        let item = json!({"body": [{"name": "a"}, {"name": "b"}, {"name": "c"}], "joint": [
            {"name": "j1", "kind": "slider", "parent": "a", "child": "b", "at": [0, 0, 0], "axis": [0, 0, 1], "min": 0, "max": 2},
            {"name": "j2", "kind": "hinge", "parent": "b", "child": "c", "at": [0, 0, 0], "axis": [0, 1, 0]}]});
        let m = body_mats(&item, &HashMap::from([("j1".to_string(), 1.5), ("j2".to_string(), 90.0)]));
        assert!(close(point(&m["b"], [0.0; 3]), [0.0, 0.0, 1.5]));
        // c is b moved on by j2: the origin sits where b's origin does, and an x-point swings to -z around y: (1,0,0) -> (0,0,-1), then b's 1.5 along z
        assert!(close(point(&m["c"], [0.0; 3]), [0.0, 0.0, 1.5]));
        assert!(close(point(&m["c"], [1.0, 0.0, 0.0]), [0.0, 0.0, 0.5]), "{:?}", point(&m["c"], [1.0, 0.0, 0.0]));
        // a joint whose parent has no pose yet is skipped (the old version's single pass)
        let odd = json!({"body": [{"name": "a"}, {"name": "b"}, {"name": "c"}], "joint": [{"name": "x", "kind": "hinge", "parent": "b", "child": "c", "at": [0, 0, 0], "axis": [0, 1, 0]}, {"name": "y", "kind": "hinge", "parent": "a", "child": "b", "at": [0, 0, 0], "axis": [0, 1, 0]}]});
        assert!(!body_mats(&odd, &HashMap::new()).contains_key("c"));
    }


    #[test]
    fn a_coupler_tool_let_go_turns_about_its_frames_x_by_up_to_its_stand_deg() {
        let item = json!({"body": [{"name": "frame"}, {"name": "rotor"}], "s_pins": {"pins": [], "stand_deg": 90},
            "joint": [{"name": "turn", "kind": "hinge", "parent": "frame", "child": "rotor", "at": [0, 0, 0], "axis": [0, 1, 0]}]});
        let ax = pose_axes(&item);
        let s = ax.iter().find(|a| a.key == "stand").expect("a stand slider");
        assert_eq!((s.lo, s.hi), (0.0, 90.0));
        // a point 1 m ahead of the frame (z = 1) goes to -y at 90 degrees about +x, and the whole tool turns with it
        let m = body_mats(&item, &HashMap::from([("stand".to_string(), 90.0)]));
        assert!(close(point(&m["frame"], [0.0, 0.0, 1.0]), [0.0, -1.0, 0.0]), "{:?}", point(&m["frame"], [0.0, 0.0, 1.0]));
        assert!(close(point(&m["rotor"], [0.0, 0.0, 1.0]), [0.0, -1.0, 0.0]), "the rotor turns with the frame");
        // a tool with no stand_deg has no slider, and nothing moves without the pose
        assert!(!pose_axes(&json!({"body": [{"name": "frame"}], "s_pins": {"pins": []}})).iter().any(|a| a.key == "stand"));
        assert!(is_identity(&body_mats(&item, &HashMap::new())["frame"]));
    }

    #[test]
    fn a_steering_axle_turns_under_the_frame_the_seat_is_on() {
        // the grader: the root is the front axle, the frame (with the seat) hangs from it on an articulation
        let item = json!({"body": [{"name": "axle"}, {"name": "frame"}], "seat": [{"name": "cab", "body": "frame"}],
            "joint": [{"name": "pivot", "kind": "articulation", "parent": "axle", "child": "frame", "at": [0, 0, 0], "axes": [{"name": "yaw", "axis": [0, 1, 0]}]}]});
        assert_eq!(anchor_body(&item).as_deref(), Some("frame"));
        let m = body_mats(&item, &HashMap::from([("pivot.yaw".to_string(), 90.0)]));
        assert!(is_identity(&m["frame"]), "the frame the driver sits on stays put");
        // the axle turns the other way about the pivot: its +x end goes to +z (a 90 degree turn about y, undone)
        assert!(close(point(&m["axle"], [1.0, 0.0, 0.0]), [0.0, 0.0, 1.0]), "{:?}", point(&m["axle"], [1.0, 0.0, 0.0]));
    }

    #[test]
    fn a_hinge_between_the_root_and_the_seat_keeps_the_root_fixed() {
        // an excavator: the house (with the seat) slews on a hinge; the undercarriage stays and the house turns
        let item = json!({"body": [{"name": "base"}, {"name": "house"}], "seat": [{"name": "cab", "body": "house"}],
            "joint": [{"name": "slew", "kind": "hinge", "parent": "base", "child": "house", "at": [0, 0, 0], "axis": [0, 1, 0]}]});
        assert_eq!(anchor_body(&item), None);
        let m = body_mats(&item, &HashMap::from([("slew".to_string(), 90.0)]));
        assert!(is_identity(&m["base"]));
        // a seat on the root, or none, changes nothing either
        let on_root = json!({"body": [{"name": "a"}, {"name": "b"}], "seat": [{"name": "cab", "body": "a"}], "joint": [{"name": "j", "kind": "articulation", "parent": "a", "child": "b", "at": [0, 0, 0], "axes": []}]});
        assert_eq!(anchor_body(&on_root), None);
        assert_eq!(anchor_body(&json!({"body": [{"name": "a"}]})), None);
    }
    #[test]
    fn gimbal_axes_turn_in_turn_and_a_scripted_axis_reads_another() {
        let item = json!({"body": [{"name": "a"}, {"name": "b"}], "joint": [{"name": "hip", "kind": "gimbal", "parent": "a", "child": "b", "at": [0, 0, 0], "axes": [
            {"name": "lift", "axis": [1, 0, 0], "min_deg": -30, "max_deg": 30}, {"name": "follow", "axis": [0, 0, 1], "set": true, "reads": "hip.lift"}]}]});
        let m = body_mats(&item, &HashMap::from([("hip.lift".to_string(), 90.0)]));
        // the lift (x, 90) then the scripted axis (z, 90, copying the lift): M = Rx * Rz, so a point is turned by z first, then by x
        assert!(close(point(&m["b"], [0.0, 1.0, 0.0]), [-1.0, 0.0, 0.0]), "{:?}", point(&m["b"], [0.0, 1.0, 0.0]));
        assert!(close(point(&m["b"], [1.0, 0.0, 0.0]), [0.0, 0.0, 1.0]), "{:?}", point(&m["b"], [1.0, 0.0, 0.0]));
    }

    #[test]
    fn rigid_inverse_undoes_the_pose() {
        let m = rotate_about([0.3, 0.5, 0.8], 37.0, [1.0, 2.0, -0.5]);
        let p = [0.7, -1.2, 3.3];
        assert!(close(point(&inverse_rigid(&m), point(&m, p)), p));
        assert!(is_identity(&mat_mul(&m, &inverse_rigid(&m))));
    }

    fn obj(name: &str, parent: Option<&str>) -> Obj { Obj { name: name.into(), parent: parent.map(String::from), first: 0, count: 0, bbox: [[0.0; 3]; 2], origin: [0.0; 3], aim: [0.0, 0.0, 1.0], len: 0.0, frame: crate::native::viewport::FRAME_ID, turned: false } }

    #[test]
    fn a_part_rides_the_body_that_draws_it_or_an_ancestor_or_a_manual_bind() {
        let item = json!({"body": [{"name": "base", "part": "chassis"}, {"name": "arm", "part": "arm_part"}], "joint": [{"name": "w", "kind": "gimbal", "parent": "base", "child": "arm", "at": [0, 0, 0], "axes": [{"name": "a", "axis": [1, 0, 0], "min_deg": -1, "max_deg": 1, "part": "wiper"}]}]});
        let objs = vec![obj("chassis", None), obj("arm_part", Some("chassis")), obj("bolt", Some("arm_part")), obj("wiper", Some("chassis")), obj("orphan", None), obj("hand", Some("orphan"))];
        let b = |i| bind_of(&item, &Value::Null, &HashMap::new(), &objs, i);
        assert_eq!(b(0).as_deref(), Some("base"));
        assert_eq!(b(1).as_deref(), Some("arm"));
        assert_eq!(b(2).as_deref(), Some("arm"), "a part under the arm's part rides the arm");
        assert_eq!(b(3).as_deref(), Some("arm"), "a gimbal axis's part rides the joint's child");
        assert_eq!(b(5).as_deref(), Some("base"), "else the first body");
        assert_eq!(bind_of(&item, &json!({"bolt": "base"}), &HashMap::new(), &objs, 2).as_deref(), Some("base"), "a manual choice wins");
        assert_eq!(bind_of(&item, &json!({"bolt": "nowhere"}), &HashMap::new(), &objs, 2).as_deref(), Some("arm"), "a bind to a body that is not there is ignored");
    }

    #[test]
    fn the_sliders_follow_the_joint_limits() {
        let item = json!({"joint": [{"name": "boom", "kind": "hinge", "min_deg": -20, "max_deg": 60}, {"name": "wheel", "kind": "hinge", "turns": true},
            {"name": "ext", "kind": "slider", "min": 0, "max": 1.5}, {"name": "hip", "kind": "articulation", "axes": [{"name": "a", "min_deg": -5, "max_deg": 5}, {"name": "locked", "min_deg": 0, "max_deg": 0}, {"name": "s", "set": true, "min_deg": -1, "max_deg": 1}]}]});
        let ax = pose_axes(&item);
        assert_eq!(ax.iter().map(|a| a.key.as_str()).collect::<Vec<_>>(), vec!["boom", "wheel", "ext", "hip.a"], "a locked or scripted axis has no slider");
        assert_eq!((ax[0].lo, ax[0].hi, ax[0].unit), (-20.0, 60.0, "°"));
        assert_eq!((ax[1].lo, ax[1].hi), (-180.0, 180.0));
        assert_eq!((ax[2].lo, ax[2].hi, ax[2].unit), (0.0, 1.5, " m"));
        assert!(!is_posed(&HashMap::from([("boom".to_string(), 0.0)])) && is_posed(&HashMap::from([("boom".to_string(), 1.0)])));
    }
}

// ---- the rig's linkages: rockers, links and rams follow the bodies they join ----

fn rot_vec(v: V3, axis: V3, rad: f32) -> V3 {
    let k = norm(axis);
    let (s, c) = rad.sin_cos();
    add(add(mul(v, c), mul(cross(k, v), s)), mul(k, dot(k, v) * (1.0 - c)))
}

/// A turn whose +z is `z` and whose x is square to `hint` and `z`.
fn basis(z: V3, hint: V3) -> Mat {
    let z = norm(z);
    let mut x = cross(hint, z);
    if dot(x, x) < 1e-8 { x = cross([1.0, 0.0, 0.0], z); }
    let x = norm(x);
    let y = cross(z, x);
    [x[0], x[1], x[2], 0.0, y[0], y[1], y[2], 0.0, z[0], z[1], z[2], 0.0, 0.0, 0.0, 0.0, 1.0]
}

/// Lay a part at `p` with its own +z turned to look along `dir` and `up` as its up (the way it stood at rest is `up0`): no twist about the line. A part
/// modelled with its +z away from the other pin (`rest_dir` says which way the line ran at rest) is laid along the line the way it stood.
fn look(objs: &[Obj], m: &mut [Mat], i: usize, p: V3, dir_: V3, rest_dir: Option<V3>, up: V3, up0: V3) {
    if dot(dir_, dir_) < 1e-12 { return; }
    let o = &objs[i];
    // the game lays each half along its own +z, looking at the other pin, however it is modelled (a loader's rods are modelled pointing away from their barrels,
    // and the game turns them round). A .blend part has no turn of its own: the export gives a ram half one, its +z along its line at rest, so it is drawn
    // here as modelled at rest and swings from there.
    let a = match rest_dir { Some(r) if !o.turned && dot(r, r) > 1e-12 => norm(r), _ => o.aim };
    let r = mat_mul(&basis(dir_, up), &inverse_rigid(&basis(a, up0)));
    m[i] = mat_mul(&mat_mul(&translation(p), &r), &translation(mul(o.origin, -1.0)));
}

/// The first root of `f` nearest zero in [lo, hi) scanned by `step`; the point nearest a root when there is none (a link out of reach holds its closest angle).
fn root(f: &dyn Fn(f32) -> f32, lo: f32, hi: f32, step: f32) -> Option<f32> {
    let (mut best, mut near): (Option<f32>, Option<(f32, f32)>) = (None, None);
    let mut x = lo;
    while x < hi {
        let (u, w) = (f(x), f(x + step));
        if near.map_or(true, |n| u.abs() < n.1) { near = Some((x, u.abs())); }
        if u == 0.0 || u * w < 0.0 {
            let (mut l, mut h) = (x, x + step);
            for _ in 0..40 { let mid = (l + h) / 2.0; if f(l) * f(mid) <= 0.0 { h = mid; } else { l = mid; } }
            let v = (l + h) / 2.0;
            if best.map_or(true, |b| v.abs() < b.abs()) { best = Some(v); }
        }
        x += step;
    }
    best.or(near.map(|n| n.0))
}

/// The parts of the rig that follow the bodies, laid from the pose: a cylinder's rocker turns until its link keeps its length, an excavator's bucket rocker
/// and link are solved in the rocker's plane, a loader's dog-bone linkage is solved in the arm's plane, and every `pinned_ram` and `driveshaft` has its two
/// halves at their pins, each looking at the other's. `m` holds each part's matrix from its body on the way in and the finished matrices on the way out.
/// `axes` are the model's own x, y, z in the item's frame.
pub fn rig_mats(proj: &Value, rig: &Value, objs: &[Obj], bodies: &HashMap<String, Mat>, m: &mut Vec<Mat>, axes: [V3; 3]) {
    let item = &proj["item"];
    let idx = |n: &str| objs.iter().position(|o| o.name == n);
    let under = |name: &str| -> Vec<usize> {
        (0..objs.len()).filter(|&i| {
            let mut cur = Some(objs[i].name.as_str());
            for _ in 0..64 { match cur { Some(x) if x == name => return true, Some(x) => cur = objs.iter().find(|q| q.name == x).and_then(|q| q.parent.as_deref()), None => return false } }
            false
        }).collect()
    };
    let up_y = [0.0, 1.0, 0.0];
    let rm = rig_map(proj, rig, objs);
    let body_of = |i: usize| bind_of_project(proj, &rm, objs, i);
    let body_mat = |i: usize| body_of(i).and_then(|b| bodies.get(&b).copied()).unwrap_or(IDENT);
    let mut done_rockers: std::collections::HashSet<usize> = std::collections::HashSet::new();
    // ---- a cylinder between two bodies holds its rest length: the intermediate part (a rocker) turns about the hinge of the body the cylinder ends on
    for r in rig["cylinder"].as_array().into_iter().flatten() {
        let (Some(pi), Some(qi)) = (r["base"].as_str().and_then(&idx), r["end"].as_str().and_then(&idx)) else { continue };
        let (Some(bp), Some(bq)) = (body_of(pi), body_of(qi)) else { continue };
        if bp == bq { continue; }
        let body_part = |b: &str| item["body"].as_array().and_then(|a| a.iter().find(|x| x["name"] == b)).and_then(|x| x["part"].as_str().map(String::from));
        // the intermediate part: an ancestor of the base that is not the body's own part
        let mut a = objs[pi].parent.clone();
        let mut ai: Option<usize> = None;
        for _ in 0..64 {
            let Some(name) = a else { break };
            if Some(name.clone()) == body_part(&bp) { break; }
            let Some(i) = idx(&name) else { break };
            if body_of(i).as_deref() == Some(bp.as_str()) { ai = Some(i); break; }
            a = objs[i].parent.clone();
        }
        let Some(ai) = ai else { continue };
        if !done_rockers.insert(ai) { continue; }
        let Some(j) = item["joint"].as_array().and_then(|a| a.iter().find(|x| x["child"] == bq.as_str() && x["kind"] == "hinge" && x["axis"].is_array())) else { continue };
        let Some(axis) = v3(&j["axis"]) else { continue };
        let axis = norm(axis);
        let (mp, c, p0) = (bodies.get(&bp).copied().unwrap_or(IDENT), objs[ai].origin, objs[pi].origin);
        let q0 = objs[qi].origin;
        let qw = point(&bodies.get(&bq).copied().unwrap_or(IDENT), q0);
        let l0 = { let d = sub(p0, q0); dot(d, d).sqrt() };
        let qb = point(&inverse_rigid(&mp), qw);
        let at = |deg: f32| add(rot_vec(sub(p0, c), axis, deg.to_radians()), c);
        let f = |deg: f32| { let d = sub(at(deg), qb); dot(d, d).sqrt() - l0 };
        let f0 = |deg: f32| { let d = sub(at(deg), q0); dot(d, d).sqrt() - l0 };
        let dir0 = { let s = f0(0.25) - f0(-0.25); if s > 0.0 { 1.0f32 } else if s < 0.0 { -1.0 } else { 1.0 } };
        // the link closes in two ways (the rocker's mirror image): the branch where the length crosses the same way it does at rest, the root nearest 0
        let g = |deg: f32| f(deg);
        let mut best: Option<f32> = None;
        let mut near: Option<(f32, f32)> = None;
        let mut x = -180.0f32;
        while x < 180.0 {
            let (u, w) = (g(x), g(x + 0.25));
            if near.map_or(true, |n| u.abs() < n.1) { near = Some((x, u.abs())); }
            if u == 0.0 || u * w < 0.0 {
                let s = if w - u > 0.0 { 1.0 } else if w - u < 0.0 { -1.0 } else { dir0 };
                if s == dir0 {
                    let (mut l, mut h) = (x, x + 0.25);
                    for _ in 0..40 { let mid = (l + h) / 2.0; if g(l) * g(mid) <= 0.0 { h = mid; } else { l = mid; } }
                    let v = (l + h) / 2.0;
                    if best.map_or(true, |b| v.abs() < b.abs()) { best = Some(v); }
                }
            }
            x += 0.25;
        }
        let Some(best) = best.or(near.map(|n| n.0)) else { continue };
        let mat = mat_mul(&mp, &rotate_about(axis, best, c));
        for k in under(&objs[ai].name) { m[k] = mat; }
    }
    // ---- a loader's dog-bone linkage: the bucket's lug holds one pin of the floating bone, the guide link keeps its length, then the crank turns until the long link does
    for r in rig["tp_linkage"].as_array().into_iter().flatten() {
        let name = |k: &str| r[k].as_str().and_then(&idx);
        let (Some(arm), Some(lugi), Some(dog), Some(dlug), Some(dfront), Some(crank), Some(link), Some(guide)) = (name("arm"), name("lug"), name("dogbone"), name("dog_lug"), name("dog_front"), name("crank"), name("link"), name("guide")) else { continue };
        let Some(arm_body) = body_of(arm) else { continue };
        let ma = bodies.get(&arm_body).copied().unwrap_or(IDENT);
        let inv = inverse_rigid(&ma);
        let lug = point(&m[lugi], objs[lugi].origin);
        let yz = |i: usize| (objs[i].origin[1], objs[i].origin[2]);
        let rot2 = |p: (f32, f32), c: (f32, f32), deg: f32| { let t = deg.to_radians(); let (dy, dz) = (p.0 - c.0, p.1 - c.1); (c.0 + dy * t.cos() - dz * t.sin(), c.1 + dy * t.sin() + dz * t.cos()) };
        let dist2 = |p: (f32, f32), q: (f32, f32)| ((p.0 - q.0).powi(2) + (p.1 - q.1).powi(2)).sqrt();
        let lb = point(&inv, lug);
        let lq = (lb[1], lb[2]);
        let (d0, f0, l0p, gp, k0, cc) = (yz(dog), yz(dfront), yz(dlug), yz(guide), yz(link), yz(crank));
        let place = |p: (f32, f32), th: f32| { let q = rot2(p, l0p, th); (q.0 + lq.0 - l0p.0, q.1 + lq.1 - l0p.1) };
        let th = root(&|t| dist2(place(f0, t), gp) - dist2(f0, gp), -180.0, 180.0, 0.25).unwrap_or(0.0);
        let dn = place(d0, th);
        let thc = root(&|t| dist2(rot2(k0, cc, t), dn) - dist2(k0, d0), -180.0, 180.0, 0.25).unwrap_or(0.0);
        let x = [1.0, 0.0, 0.0];
        let mdog = mat_mul(&mat_mul(&ma, &translation([0.0, lq.0 - l0p.0, lq.1 - l0p.1])), &rotate_about(x, th, [0.0, l0p.0, l0p.1]));
        for k in under(&objs[dog].name) { m[k] = mdog; }
        let mcr = mat_mul(&ma, &rotate_about(x, thc, [0.0, cc.0, cc.1]));
        for k in under(&objs[crank].name) { m[k] = mcr; }
        let w3 = |p: (f32, f32)| point(&ma, [0.0, p.0, p.1]);
        let kn = rot2(k0, cc, thc);
        look(objs, m, link, w3(kn), sub(w3(dn), w3(kn)), None, up_y, up_y);
        look(objs, m, guide, w3(gp), sub(w3(place(f0, th)), w3(gp)), None, up_y, up_y);
    }
    for r in rig["rocker_link"].as_array().into_iter().flatten() {
        let (Some(ri), Some(ci), Some(li)) = (r["rocker"].as_str().and_then(&idx), r["carrier"].as_str().and_then(&idx), r["link"].as_str().and_then(&idx)) else { continue };
        let (Some(pi), Some(lug), Some(len)) = (objs[ri].parent.as_deref().and_then(&idx), v3(&r["lug"].as_array().map(|a| { let mut v = a.clone(); v.push(Value::from(0.0)); Value::Array(v) }).unwrap_or(Value::Null)), r["length"].as_f64()) else { continue };
        let (mp, mc) = (m[pi], m[ci]);
        let ax_w = norm(dir(&mp, axes[0]));
        let (ro0, lo) = (objs[ri].origin, objs[li].origin);
        let (r0, f0) = (point(&mp, ro0), point(&mp, lo));
        let lug0 = add(add(objs[ci].origin, mul(axes[1], lug[0])), mul(axes[2], lug[1]));
        let l = point(&mc, lug0);
        let at = |th: f32| add(rot_vec(sub(f0, r0), ax_w, th), r0);
        let f = |th: f32| { let d = sub(at(th), l); dot(d, d).sqrt() - len as f32 };
        let mut best: Option<f32> = None;
        let mut x = -std::f32::consts::PI;
        while x < std::f32::consts::PI {
            let (u, w) = (f(x), f(x + 0.01));
            if u == 0.0 || u * w < 0.0 {
                let (mut lo_, mut hi_) = (x, x + 0.01);
                for _ in 0..40 { let mid = (lo_ + hi_) / 2.0; if f(lo_) * f(mid) <= 0.0 { hi_ = mid; } else { lo_ = mid; } }
                let th = (lo_ + hi_) / 2.0;
                if best.map_or(true, |b| th.abs() < b.abs()) { best = Some(th); }
            }
            x += 0.01;
        }
        let Some(best) = best else { continue };
        let mr = mat_mul(&rotate_about(ax_w, best.to_degrees(), r0), &mp);
        for n in under(&objs[ri].name) { m[n] = mr; }
        let fp = at(best);
        look(objs, m, li, fp, sub(l, fp), Some(sub(lug0, lo)), ax_w, axes[0]);
    }
    // ---- the two halves of a ram or a driveshaft, each at its own pin looking at the other's
    let mut pairs: Vec<(Value, String, String, Option<usize>)> = vec![];
    for r in rig["pinned_ram"].as_array().into_iter().flatten() { pairs.push((r.clone(), r["barrel"].as_str().unwrap_or("").into(), r["rod"].as_str().unwrap_or("").into(), r["across"].as_str().and_then(|s| ["x", "y", "z"].iter().position(|k| *k == s)))); }
    for r in rig["driveshaft"].as_array().into_iter().flatten() { pairs.push((r.clone(), r["tube"].as_str().unwrap_or("").into(), r["slip"].as_str().unwrap_or("").into(), None)); }
    for (r, an, bn, across) in pairs {
        let (Some(a), Some(b)) = (idx(&an), idx(&bn)) else { continue };
        // the frame the ram's up is read in: a named frame's body, else the world
        let frame_up = |rest: bool| -> V3 {
            let ax = match r["up"].as_str() { Some("x") => [1.0, 0.0, 0.0], Some("z") => [0.0, 0.0, 1.0], _ => up_y };
            let body = item["model"]["frames"][r["frame"].as_u64().map_or(usize::MAX, |f| f as usize)]["body"].as_str().and_then(|b| bodies.get(b));
            match (body, rest) { (Some(bm), false) => norm(dir(bm, ax)), _ => ax }
        };
        // `along`: the ram's up is that axis of the barrel's parent itself (the game's claw rolls its jaw rams so); `rod_on`: the rod's pin rides that part
        // (where the rod's own place stands on it as modelled) rather than the rod's parent
        let along = r["along"].as_str().and_then(|s| ["x", "y", "z"].iter().position(|k| *k == s));
        let rod_on = r["rod_on"].as_str().and_then(&idx).filter(|&j| j != a && j != b);
        let (mut up, mut up0) = if across.is_some() || along.is_some() { (up_y, up_y) } else { (frame_up(false), frame_up(true)) };
        let pa = point(&m[a], objs[a].origin);
        let pb = point(&m[rod_on.unwrap_or(b)], objs[b].origin);
        if let (Some(ai), None) = (along, across) { up = norm(dir(&body_mat(a), axes[ai])); up0 = axes[ai]; }
        let d = sub(pb, pa);
        let r0 = sub(objs[b].origin, objs[a].origin);
        if let Some(ai) = across {
            let ax_w = norm(dir(&body_mat(a), axes[ai]));
            let (u, u0) = (cross(d, ax_w), cross(r0, axes[ai]));
            if dot(u, u) > 1e-10 && dot(u0, u0) > 1e-10 { up = norm(u); up0 = norm(u0); }
        }
        look(objs, m, a, pa, d, Some(r0), up, up0);
        look(objs, m, b, pb, mul(d, -1.0), Some(mul(r0, -1.0)), up, up0);
        if let Some(s) = r["sleeve"].as_str().and_then(&idx) { look(objs, m, s, mul(add(pa, pb), 0.5), d, if objs[s].turned { None } else { Some(r0) }, up_y, up_y); }
    }
    // ---- a telescopic ram: its stages, base first, spread along the line between two of the model's frames. The first stands at `from`, the last ends at `to`
    // (each `stage_len` long, so the spread is what the drawn-out ram leaves past one stage), and each looks at `to` with `from`'s y for up.
    let frames = item["model"]["frames"].as_array();
    for r in rig["telescope"].as_array().into_iter().flatten() {
        let frame = |k: &str| -> Option<(V3, V3)> {
            let f = frames?.get(r[k].as_u64()? as usize)?;
            let body = bodies.get(f["body"].as_str()?)?;
            Some((point(body, v3(&f["at"])?), norm(dir(body, up_y))))
        };
        let (Some((from, up)), Some((to, _))) = (frame("from"), frame("to")) else { continue };
        let stage_len = r["stage_len"].as_f64().unwrap_or(0.0) as f32;
        let parts: Vec<usize> = r["parts"].as_array().into_iter().flatten().filter_map(|n| n.as_str().and_then(&idx)).collect();
        let span = sub(to, from);
        let dist = dot(span, span).sqrt();
        if parts.is_empty() || dist < 1e-6 { continue; }
        let way = mul(span, 1.0 / dist);
        let reach = (dist - stage_len).max(0.0);
        for (k, &p) in parts.iter().enumerate() {
            let share = if parts.len() > 1 { k as f32 / (parts.len() - 1) as f32 } else { 0.0 };
            look(objs, m, p, add(from, mul(way, reach * share)), span, None, up, up_y);
        }
    }
    // ---- a .blend part made of several objects (`_preview_groups`, see `rigrams::effective`): the rig placed one of them; the rest of the part moves with it,
    // one rigid part under one transform
    for (rep, others) in rig["_preview_groups"].as_object().into_iter().flatten() {
        let Some(r) = idx(rep) else { continue };
        let mr = m[r];
        for o in others.as_array().into_iter().flatten().filter_map(|x| x.as_str()) { if let Some(k) = idx(o) { m[k] = mr; } }
    }
}

#[cfg(test)]
mod rig_tests {
    use super::*;
    use serde_json::json;

    fn obj(name: &str, parent: Option<&str>, origin: V3, aim: V3) -> Obj { Obj { name: name.into(), parent: parent.map(String::from), first: 0, count: 0, bbox: [origin, origin], origin, aim, len: 1.0, frame: crate::native::viewport::FRAME_ID, turned: false } }


    #[test]
    fn a_claws_ram_rod_rides_the_jaw_it_names_and_the_ram_rolls_with_its_parents_axis() {
        // the claw: the model hangs both rods from the rotor (pa), but each rod's pin rides its jaw (pj)
        let item = json!({"body": [{"name": "rotor", "part": "pa"}, {"name": "jaw", "part": "pj"}]});
        let objs = vec![obj("pa", None, [0.0; 3], [0.0, 0.0, 1.0]), obj("pj", None, [0.0, 0.0, 1.0], [0.0, 0.0, 1.0]),
                        obj("barrel", Some("pa"), [0.0; 3], [0.0, 0.0, 1.0]), obj("rod", Some("pa"), [0.0, 0.0, 1.0], [0.0, 0.0, -1.0])];
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let mut bodies = HashMap::new();
        bodies.insert("rotor".to_string(), IDENT);
        bodies.insert("jaw".to_string(), translation([0.0, 1.0, 0.0]));
        let base = vec![IDENT, translation([0.0, 1.0, 0.0]), IDENT, IDENT];
        let lay = |row: Value| { let mut m = base.clone(); rig_mats(&json!({"item": item.clone()}), &json!({"pinned_ram": [row]}), &objs, &bodies, &mut m, axes); m };
        // with rod_on the rod's pin is where the jaw carries its origin: one metre up
        let m = lay(json!({"barrel": "barrel", "rod": "rod", "rod_on": "pj", "along": "x"}));
        let q = point(&m[3], [0.0, 0.0, 1.0]);
        assert!((q[1] - 1.0).abs() < 1e-5 && (q[2] - 1.0).abs() < 1e-5, "the rod's pin followed the jaw: {:?}", q);
        // without it the rod stays on the rotor, at its own place
        let m0 = lay(json!({"barrel": "barrel", "rod": "rod", "along": "x"}));
        let q0 = point(&m0[3], [0.0, 0.0, 1.0]);
        assert!(q0[1].abs() < 1e-5 && (q0[2] - 1.0).abs() < 1e-5, "{:?}", q0);
        // `along` rolls the ram with the barrel's parent's own axis: turn the rotor a quarter about z and its y axis is the ram's up
        bodies.insert("rotor".to_string(), rotate_about([0.0, 0.0, 1.0], 90.0, [0.0; 3]));
        let mut m2 = vec![bodies["rotor"], translation([0.0, 1.0, 0.0]), bodies["rotor"], bodies["rotor"]];
        rig_mats(&json!({"item": item.clone()}), &json!({"pinned_ram": [{"barrel": "barrel", "rod": "rod", "rod_on": "pj", "along": "y"}]}), &objs, &bodies, &mut m2, axes);
        let up = dir(&m2[2], [0.0, 1.0, 0.0]);
        assert!((up[0] + 1.0).abs() < 1e-3 && up[1].abs() < 1e-3, "the barrel's y follows the turned rotor's y (-x): {:?}", up);
    }
    #[test]
    fn a_ram_is_laid_between_its_two_pins_as_the_bodies_move() {
        let item = json!({"body": [{"name": "a", "part": "pa"}, {"name": "b", "part": "pb"}]});
        let rig = json!({"pinned_ram": [{"barrel": "barrel", "rod": "rod"}]});
        let objs = vec![obj("pa", None, [0.0; 3], [0.0, 0.0, 1.0]), obj("pb", None, [0.0, 0.0, 1.0], [0.0, 0.0, 1.0]),
                        obj("barrel", Some("pa"), [0.0; 3], [0.0, 0.0, 1.0]), obj("rod", Some("pb"), [0.0, 0.0, 1.0], [0.0, 0.0, -1.0])];
        let mut bodies = HashMap::new();
        bodies.insert("a".to_string(), IDENT);
        bodies.insert("b".to_string(), translation([0.0, 1.0, 0.0]));
        let base: Vec<Mat> = vec![IDENT, translation([0.0, 1.0, 0.0]), IDENT, translation([0.0, 1.0, 0.0])];
        let mut m = base.clone();
        rig_mats(&json!({"item": item}), &rig, &objs, &bodies, &mut m, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        // the barrel stays at its pin and now looks at the rod's pin, which has moved up
        let p = point(&m[2], [0.0; 3]);
        assert!(p.iter().all(|v| v.abs() < 1e-5), "{:?}", p);
        let a = dir(&m[2], [0.0, 0.0, 1.0]);
        assert!((a[1] - 0.7071).abs() < 1e-3 && (a[2] - 0.7071).abs() < 1e-3, "{:?}", a);
        // the rod sits at its pin and looks back along the line
        let q = point(&m[3], [0.0, 0.0, 1.0]);
        assert!((q[1] - 1.0).abs() < 1e-5 && (q[2] - 1.0).abs() < 1e-5, "{:?}", q);
        let b = dir(&m[3], [0.0, 0.0, -1.0]);
        assert!((b[1] + 0.7071).abs() < 1e-3 && (b[2] + 0.7071).abs() < 1e-3, "{:?}", b);
        // at rest it changes nothing
        let mut rest = vec![IDENT; 4];
        let bodies0: HashMap<String, Mat> = [("a".to_string(), IDENT), ("b".to_string(), IDENT)].into();
        rig_mats(&json!({"item": item}), &rig, &objs, &bodies0, &mut rest, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        assert!(rest.iter().all(|x| x.iter().zip(IDENT.iter()).all(|(a, b)| (a - b).abs() < 1e-4)), "{:?}", rest);
    }

    #[test]
    fn a_telescopes_stages_spread_between_its_two_frames() {
        // three stages one metre long between a frame on body a and one on body b, which stands 4 m off: the first at `from`, the last ending at `to`
        let item = json!({"body": [{"name": "a"}, {"name": "b"}], "model": {"frames": [{"body": "a", "at": [0.0, 0.0, 0.0]}, {"body": "b", "at": [0.0, 0.0, 0.0]}]}});
        let rig = json!({"telescope": [{"parts": ["s0", "s1", "s2"], "from": 0, "to": 1, "stage_len": 1.0}]});
        let objs: Vec<Obj> = ["s0", "s1", "s2"].iter().map(|n| obj(n, None, [0.0; 3], [0.0, 0.0, 1.0])).collect();
        let bodies: HashMap<String, Mat> = [("a".to_string(), IDENT), ("b".to_string(), translation([0.0, 0.0, 4.0]))].into();
        let mut m = vec![IDENT; 3];
        rig_mats(&json!({"item": item}), &rig, &objs, &bodies, &mut m, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        for (k, want) in [0.0f32, 1.5, 3.0].iter().enumerate() {
            let p = point(&m[k], [0.0; 3]);
            assert!(p[0].abs() < 1e-5 && p[1].abs() < 1e-5 && (p[2] - want).abs() < 1e-4, "stage {} starts at {:?}, wanted z {}", k, p, want);
            let d = dir(&m[k], [0.0, 0.0, 1.0]);
            assert!((d[2] - 1.0).abs() < 1e-4, "stage {} looks at `to`: {:?}", k, d);
        }
        // the last stage ends at `to`: its start plus its length
        assert!((point(&m[2], [0.0; 3])[2] + 1.0 - 4.0).abs() < 1e-4);
        // the ram drawn in (frames closer than one stage): every stage stays at `from`
        let near: HashMap<String, Mat> = [("a".to_string(), IDENT), ("b".to_string(), translation([0.0, 0.0, 0.5]))].into();
        let mut n = vec![IDENT; 3];
        rig_mats(&json!({"item": item}), &rig, &objs, &near, &mut n, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        assert!((0..3).all(|k| point(&n[k], [0.0; 3])[2].abs() < 1e-4), "{:?}", (0..3).map(|k| point(&n[k], [0.0; 3])).collect::<Vec<_>>());
    }

    #[test]
    fn the_rig_file_decides_which_body_its_parts_ride() {
        // a converted mod: the bodies name no part, the rig's frames say the bed rides the bed body and the tailgate the container's body
        let item = json!({"body": [{"name": "chassis"}, {"name": "bed"}], "tailgate": [{"name": "gate", "container": "box"}], "container": [{"name": "box", "body": "bed"}],
                          "axle": [{"name": "a1", "body": "chassis"}], "model": {"frames": [{"body": "chassis"}, {"body": "bed"}, {"tailgate": "gate"}]}});
        let rig = json!({"posed": [{"part": "body", "frame": 0}, {"part": "bed", "frame": 1}, {"part": "tailgate", "frame": 2}], "road_wheel": [{"part": "wheel_a", "wheel": 0}, {"part": "wheel_b", "wheel": 1}]});
        let objs = vec![obj("body", None, [0.0; 3], [0.0, 0.0, 1.0]), obj("bed", None, [0.0; 3], [0.0, 0.0, 1.0]), obj("tailgate", Some("bed"), [0.0; 3], [0.0, 0.0, 1.0]), obj("wheel_a", None, [0.0; 3], [0.0, 0.0, 1.0])];
        let proj = json!({"source": {"kind": "mesh"}, "item": item});
        let rm = rig_map(&proj, &rig, &objs);
        assert_eq!(rm.get("bed").map(String::as_str), Some("bed"));
        assert_eq!(rm.get("tailgate").map(String::as_str), Some("bed"), "through the container the tailgate shuts");
        assert_eq!(rm.get("wheel_b").map(String::as_str), Some("chassis"), "the second hub of the first axle");
        assert_eq!(bind_of_project(&proj, &rm, &objs, 1).as_deref(), Some("bed"));
        assert_eq!(bind_of_project(&proj, &HashMap::new(), &objs, 1).as_deref(), Some("chassis"), "without the rig file everything falls to the first body: the bug this fixes");
        // a part's own manual choice still wins
        let manual = json!({"source": {"kind": "mesh"}, "bind": {"bed": "chassis"}, "item": proj["item"].clone()});
        assert_eq!(bind_of_project(&manual, &rm, &objs, 1).as_deref(), Some("chassis"));
    }

    #[test]
    fn a_longer_strut_puts_its_axles_wheels_lower_and_only_those() {
        let item = json!({"body": [{"name": "ch"}], "axle": [{"name": "a1", "body": "ch"}, {"name": "a2", "body": "ch", "mount": "fixed"}], "wheels": {"suspension_min": 0.1, "suspension_max": 0.3}});
        let rig = json!({"road_wheel": [{"part": "w1", "wheel": 0}, {"part": "w1b", "wheel": 1}, {"part": "w2", "wheel": 2}]});
        let objs = vec![obj("w1", None, [0.0; 3], [0.0, 0.0, 1.0]), obj("w1b", None, [0.0; 3], [0.0, 0.0, 1.0]), obj("w2", None, [0.0; 3], [0.0, 0.0, 1.0]), obj("hub", Some("w1"), [0.0; 3], [0.0, 0.0, 1.0])];
        let hubs = hubs(&item);
        assert_eq!(hubs.iter().map(|h| h.1.as_deref()).collect::<Vec<_>>(), [Some("a1"), Some("a1"), Some("a2"), Some("a2")], "two wheels an axle, in order");
        assert_eq!(strut_travel(&item, &item["axle"][0]), (0.1, 0.3, 0.2));
        let ax = pose_axes(&item);
        let s = ax.iter().find(|a| a.key == "susp.a1").expect("a strut axle has a slider");
        assert!((s.lo + 0.1).abs() < 1e-9 && (s.hi - 0.1).abs() < 1e-9, "travel about the mid-travel stance: {:?}", s);
        assert!(ax.iter().all(|a| a.key != "susp.a2"), "a fixed axle has no suspension");
        let bodies: HashMap<String, Mat> = [("ch".to_string(), IDENT)].into();
        let mut m = vec![IDENT; 4];
        let pose: HashMap<String, f64> = [("susp.a1".to_string(), 0.1)].into();
        susp_mats(&json!({"item": item}), &rig, &pose, &objs, &bodies, &mut m);
        assert!((m[0][13] + 0.1).abs() < 1e-6 && (m[1][13] + 0.1).abs() < 1e-6, "both wheels of the axle drop by the offset");
        assert!((m[3][13] + 0.1).abs() < 1e-6, "a part under the wheel goes with it");
        assert!(m[2][13].abs() < 1e-6, "the fixed axle stays");
    }

    #[test]
    fn a_driveshaft_is_laid_between_its_two_pins_like_a_ram() {
        let item = json!({"body": [{"name": "a", "part": "pa"}, {"name": "b", "part": "pb"}]});
        let rig = json!({"driveshaft": [{"tube": "tube", "slip": "slip"}]});
        let objs = vec![obj("pa", None, [0.0; 3], [0.0, 0.0, 1.0]), obj("pb", None, [0.0, 0.0, 1.0], [0.0, 0.0, 1.0]),
                        obj("tube", Some("pa"), [0.0; 3], [0.0, 0.0, 1.0]), obj("slip", Some("pb"), [0.0, 0.0, 1.0], [0.0, 0.0, -1.0])];
        let bodies: HashMap<String, Mat> = [("a".to_string(), IDENT), ("b".to_string(), translation([1.0, 0.0, 0.0]))].into();
        let mut m = vec![IDENT, translation([1.0, 0.0, 0.0]), IDENT, translation([1.0, 0.0, 0.0])];
        rig_mats(&json!({"item": item}), &rig, &objs, &bodies, &mut m, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        let a = dir(&m[2], [0.0, 0.0, 1.0]);
        assert!((a[0] - 0.7071).abs() < 1e-3 && (a[2] - 0.7071).abs() < 1e-3, "the tube looks at the slip's pin: {:?}", a);
    }

    #[test]
    fn a_loaders_dog_bone_linkage_stays_put_at_rest() {
        // all points in the arm's y-z plane; the lug stands where the dog-bone's lug pin is, so nothing has to move
        let item = json!({"body": [{"name": "arm", "part": "arm"}]});
        let rig = json!({"tp_linkage": [{"arm": "arm", "lug": "lug", "dogbone": "dog", "dog_lug": "dlug", "dog_front": "dfront", "crank": "crank", "link": "link", "guide": "guide"}]});
        let objs = vec![obj("arm", None, [0.0; 3], [0.0, 0.0, 1.0]), obj("lug", Some("arm"), [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]), obj("dog", Some("arm"), [0.0, 2.0, 1.0], [0.0, 0.0, 1.0]),
                        obj("dlug", Some("arm"), [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]), obj("dfront", Some("arm"), [0.0, 1.0, 2.0], [0.0, 0.0, 1.0]), obj("crank", Some("arm"), [0.0, 0.0, 3.0], [0.0, 0.0, 1.0]),
                        obj("link", Some("arm"), [0.0, 1.0, 3.0], [0.0, 0.0, 1.0]), obj("guide", Some("arm"), [0.0, 3.0, 3.0], [0.0, 0.0, 1.0])];
        let bodies: HashMap<String, Mat> = [("arm".to_string(), IDENT)].into();
        let mut m = vec![IDENT; objs.len()];
        rig_mats(&json!({"item": item}), &rig, &objs, &bodies, &mut m, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        let dog = point(&m[2], objs[2].origin);
        assert!((dog[1] - 2.0).abs() < 1e-3 && (dog[2] - 1.0).abs() < 1e-3, "the dog-bone has not moved: {:?}", dog);
        let crank = point(&m[5], objs[5].origin);
        assert!((crank[1]).abs() < 1e-3 && (crank[2] - 3.0).abs() < 1e-3, "{:?}", crank);
    }

    #[test]
    fn a_rocker_turns_until_its_link_keeps_its_length() {
        // a carrier at (0,0,0) with its lug 1 m up the z; the rocker hinges at (0,0,0)... in the y-z plane about x: the link's pin starts 1 m out along +y
        let item = json!({"body": [{"name": "a", "part": "root"}, {"name": "b", "part": "car"}]});
        let rig = json!({"rocker_link": [{"rocker": "rocker", "link": "link", "carrier": "car", "lug": [0.0, 1.0], "length": 1.0}]});
        let objs = vec![obj("root", None, [0.0; 3], [0.0, 0.0, 1.0]), obj("car", None, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), obj("rocker", Some("root"), [0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), obj("link", Some("rocker"), [0.0, 1.0, 0.0], [0.0, 0.0, 1.0])];
        let bodies: HashMap<String, Mat> = [("a".to_string(), IDENT), ("b".to_string(), IDENT)].into();
        let mut m = vec![IDENT; 4];
        rig_mats(&json!({"item": item}), &rig, &objs, &bodies, &mut m, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        // the link's pin at rest (0,1,0) is already 1.414 from the lug (0,0,1); length 1.0 needs a turn: the pin must end 1 m from the lug
        let f = point(&m[2], [0.0, 1.0, 0.0]);
        let d = ((f[0]).powi(2) + (f[1]).powi(2) + (f[2] - 1.0).powi(2)).sqrt();
        assert!((d - 1.0).abs() < 1e-3, "link pin {:?} is {} from the lug", f, d);
        assert!((f[1].powi(2) + f[2].powi(2)).sqrt() - 1.0 < 1e-3, "it turned about the rocker's hinge, so it stays 1 m from it: {:?}", f);
    }
}

#[cfg(test)]
mod group_tests {
    use super::*;
    use serde_json::json;
    /// The objects listed with a part's first object take the matrix the rig gave it: the whole part moves.
    #[test] fn a_parts_other_objects_move_with_it() {
        let mk = |n: &str| Obj { name: n.into(), parent: None, first: 0, count: 1, bbox: [[0.0; 3]; 2], origin: [0.0; 3], aim: [0.0, 0.0, 1.0], len: 1.0, frame: crate::native::viewport::FRAME_ID, turned: false };
        let objs = vec![mk("bed_floor"), mk("bed_side_l"), mk("other")];
        let mut m = vec![translation([0.0, 2.0, 0.0]), IDENT, IDENT];
        let rig = json!({"_preview_groups": {"bed_floor": ["bed_side_l"]}});
        rig_mats(&json!({"item": {}}), &rig, &objs, &HashMap::new(), &mut m, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        assert_eq!(m[1], m[0], "the side moves with the floor");
        assert!(is_identity(&m[2]), "an object of no group stays");
    }
}
