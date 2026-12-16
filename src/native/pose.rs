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
    mats
}

/// Which body a model part rides: a manual choice (`bind`), a body drawing the part (or an ancestor of it), a gimbal axis naming the part (its joint's
/// child), else the first body.
pub fn bind_of(item: &Value, bind: &Value, objs: &[Obj], idx: usize) -> Option<String> {
    let bodies = item["body"].as_array()?;
    let mut part = objs.get(idx)?.name.clone();
    for _ in 0..100 {
        if let Some(m) = bind[part.as_str()].as_str() { if bodies.iter().any(|b| b["name"] == m) { return Some(m.to_string()); } }
        if let Some(b) = bodies.iter().find(|b| b["part"] == part.as_str()) { return b["name"].as_str().map(String::from); }
        for j in item["joint"].as_array().into_iter().flatten() { for a in j["axes"].as_array().into_iter().flatten() { if a["part"] == part.as_str() { return j["child"].as_str().map(String::from); } } }
        match objs.iter().find(|o| o.name == part).and_then(|o| o.parent.clone()) { Some(p) => part = p, None => break }
    }
    bodies.first().and_then(|b| b["name"].as_str()).map(String::from)
}

/// Which body a model object rides in a project: a mod's mesh parts as `bind_of` reads them; a `.blend`'s objects through the model part they are
/// assigned to (`assign`) and that part's parents (`parts`). An object left out of the model rides nothing.
pub fn bind_of_project(proj: &Value, objs: &[Obj], idx: usize) -> Option<String> {
    let item = &proj["item"];
    if proj["source"]["kind"] != "blend" { return bind_of(item, &proj["bind"], objs, idx); }
    let bodies = item["body"].as_array()?;
    let a = &proj["assign"][objs.get(idx)?.name.as_str()];
    if a["exclude"] == true { return None; }
    let mut part = a["part"].as_str()?.to_string();
    for _ in 0..100 {
        if let Some(m) = proj["bind"][part.as_str()].as_str() { if bodies.iter().any(|b| b["name"] == m) { return Some(m.to_string()); } }
        if let Some(b) = bodies.iter().find(|b| b["part"] == part.as_str()) { return b["name"].as_str().map(String::from); }
        for j in item["joint"].as_array().into_iter().flatten() { for ax in j["axes"].as_array().into_iter().flatten() { if ax["part"] == part.as_str() { return j["child"].as_str().map(String::from); } } }
        match proj["parts"].as_array().and_then(|ps| ps.iter().find(|p| p["name"] == part.as_str())).and_then(|p| p["parent"].as_str()) { Some(p) => part = p.to_string(), None => break }
    }
    bodies.first().and_then(|b| b["name"].as_str()).map(String::from)
}

/// One matrix per model part (identity for a part that rides the root, or when nothing is posed).
pub fn object_mats(proj: &Value, objs: &[Obj], bodies: &HashMap<String, Mat>) -> Vec<Mat> {
    (0..objs.len()).map(|i| bind_of_project(proj, objs, i).and_then(|b| bodies.get(&b).copied()).unwrap_or(IDENT)).collect()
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

    fn obj(name: &str, parent: Option<&str>) -> Obj { Obj { name: name.into(), parent: parent.map(String::from), first: 0, count: 0, bbox: [[0.0; 3]; 2], origin: [0.0; 3], aim: [0.0, 0.0, 1.0], len: 0.0 } }

    #[test]
    fn a_part_rides_the_body_that_draws_it_or_an_ancestor_or_a_manual_bind() {
        let item = json!({"body": [{"name": "base", "part": "chassis"}, {"name": "arm", "part": "arm_part"}], "joint": [{"name": "w", "kind": "gimbal", "parent": "base", "child": "arm", "at": [0, 0, 0], "axes": [{"name": "a", "axis": [1, 0, 0], "min_deg": -1, "max_deg": 1, "part": "wiper"}]}]});
        let objs = vec![obj("chassis", None), obj("arm_part", Some("chassis")), obj("bolt", Some("arm_part")), obj("wiper", Some("chassis")), obj("orphan", None), obj("hand", Some("orphan"))];
        let b = |i| bind_of(&item, &Value::Null, &objs, i);
        assert_eq!(b(0).as_deref(), Some("base"));
        assert_eq!(b(1).as_deref(), Some("arm"));
        assert_eq!(b(2).as_deref(), Some("arm"), "a part under the arm's part rides the arm");
        assert_eq!(b(3).as_deref(), Some("arm"), "a gimbal axis's part rides the joint's child");
        assert_eq!(b(5).as_deref(), Some("base"), "else the first body");
        assert_eq!(bind_of(&item, &json!({"bolt": "base"}), &objs, 2).as_deref(), Some("base"), "a manual choice wins");
        assert_eq!(bind_of(&item, &json!({"bolt": "nowhere"}), &objs, 2).as_deref(), Some("arm"), "a bind to a body that is not there is ignored");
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
    let mut a = o.aim;
    if let Some(r) = rest_dir { if dot(a, r) < 0.0 { a = mul(a, -1.0); } }
    let r = mat_mul(&basis(dir_, up), &inverse_rigid(&basis(a, up0)));
    m[i] = mat_mul(&mat_mul(&translation(p), &r), &translation(mul(o.origin, -1.0)));
}

/// The parts of the rig that follow the bodies, laid from the pose: an excavator's bucket rocker turns until its link keeps its length (`rocker_link`),
/// and every `pinned_ram` has its barrel at one pin and its rod at the other, both looking at the other's pin. `m` holds each part's matrix from its body
/// on the way in and the finished matrices on the way out. `axes` are the model's own x, y, z in the item's frame.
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
    let body_mat = |i: usize| bind_of_project(proj, objs, i).and_then(|b| bodies.get(&b).copied()).unwrap_or(IDENT);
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
    for r in rig["pinned_ram"].as_array().into_iter().flatten() {
        let (Some(a), Some(b)) = (r["barrel"].as_str().and_then(&idx), r["rod"].as_str().and_then(&idx)) else { continue };
        let across = r["across"].as_str().and_then(|s| ["x", "y", "z"].iter().position(|k| *k == s));
        // the frame the ram's up is read in: a named frame's body, else the world
        let frame_up = |rest: bool| -> V3 {
            let ax = match r["up"].as_str() { Some("x") => [1.0, 0.0, 0.0], Some("z") => [0.0, 0.0, 1.0], _ => up_y };
            let body = item["model"]["frames"][r["frame"].as_str().unwrap_or("")]["body"].as_str().and_then(|b| bodies.get(b));
            match (body, rest) { (Some(bm), false) => norm(dir(bm, ax)), _ => ax }
        };
        let (mut up, mut up0) = if across.is_some() { (up_y, up_y) } else { (frame_up(false), frame_up(true)) };
        let (pa, pb) = (point(&m[a], objs[a].origin), point(&m[b], objs[b].origin));
        let d = sub(pb, pa);
        let r0 = sub(objs[b].origin, objs[a].origin);
        if let Some(ai) = across {
            let ax_w = norm(dir(&body_mat(a), axes[ai]));
            let (u, u0) = (cross(d, ax_w), cross(r0, axes[ai]));
            if dot(u, u) > 1e-10 && dot(u0, u0) > 1e-10 { up = norm(u); up0 = norm(u0); }
        }
        look(objs, m, a, pa, d, Some(r0), up, up0);
        look(objs, m, b, pb, mul(d, -1.0), Some(mul(r0, -1.0)), up, up0);
        if let Some(s) = r["sleeve"].as_str().and_then(&idx) { look(objs, m, s, mul(add(pa, pb), 0.5), d, None, up_y, up_y); }
    }
}

#[cfg(test)]
mod rig_tests {
    use super::*;
    use serde_json::json;

    fn obj(name: &str, parent: Option<&str>, origin: V3, aim: V3) -> Obj { Obj { name: name.into(), parent: parent.map(String::from), first: 0, count: 0, bbox: [origin, origin], origin, aim, len: 1.0 } }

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
