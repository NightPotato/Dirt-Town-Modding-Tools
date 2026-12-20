//! Editing a body's box shape in the view: click its edges to pick it, then Move (arrows), Size (a handle on each face, the opposite face stays put) or
//! Rotate (a ring for each turn of `rot_deg`). The geometry is plain functions on the shape's JSON so it can be tested.
use super::overlays::{alpha, closest_on_axis, rot_xyz, v3, AXES, AXIS_COLORS};
use super::theme::hex;
use super::viewport::{add, cross, dot, mul, norm, sub, Camera, V3};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Handle { Move(usize), Size(usize, i8), Rot(usize), Pt(usize), Key(usize) }

#[derive(Clone, Debug)]
pub struct Drag { pub body: usize, pub si: usize, pub handle: Handle, pub shape0: Value, pub t0: f32, pub p0: Pos2 }

pub const MODES: [&str; 3] = ["Move", "Size", "Rotate"];

/// The index that stands for a cutting body's cut face among its shapes (the face edits like a box: width, height and thickness are twice its half extents).
pub const CUT: usize = 1_000_000;
/// The index that stands for a body's container load box (half_width, floor_y, top_y, front_z, rear_z).
pub const LOAD: usize = 1_000_001;

pub fn has_load(item: &Value, b: usize) -> bool { container_of(item, b).is_some() }

fn container_of<'a>(item: &'a Value, b: usize) -> Option<usize> {
    let name = item["body"][b]["name"].as_str()?;
    item["container"].as_array()?.iter().position(|c| c["body"] == name && c["box"].is_object())
}

/// A body's shape `si` as the editor handles it: the shape itself, or for `CUT` the cut face as a box.
pub fn value_of(item: &Value, b: usize, si: usize) -> Option<Value> {
    let body = &item["body"][b];
    if si == LOAD {
        let c = &item["container"][container_of(item, b)?]["box"];
        let g = |k: &str| c[k].as_f64();
        let (hw, fy, ty, fz, rz) = (g("half_width")?, g("floor_y")?, g("top_y")?, g("front_z")?, g("rear_z")?);
        return Some(json!({"box": [hw, (ty - fy) / 2.0, (fz - rz) / 2.0], "at": [0.0, (fy + ty) / 2.0, (fz + rz) / 2.0]}));
    }
    if si != CUT { return body["shape"].get(si).cloned(); }
    let f = body["cut"]["face"].as_object()?;
    let g = |k: &str| f.get(k).and_then(|v| v.as_f64());
    Some(json!({"box": [g("width")? / 2.0, g("height")? / 2.0, (g("thickness")? / 2.0).max(0.005)], "at": f.get("at").cloned().unwrap_or(json!([0, 0, 0]))}))
}

/// Put an edited shape back (`CUT` writes the face's width, height, thickness and point). False when there is nothing to put it in.
pub fn store(item: &mut Value, b: usize, si: usize, new: Value) -> bool {
    if si == LOAD {
        let (Some(bx), Some(at), Some(ci)) = (v3(&new["box"]), v3(&new["at"]), container_of(item, b)) else { return false };
        let r = |x: f32| (x as f64 * 1000.0).round() / 1000.0;
        item["container"][ci]["box"] = json!({"half_width": r(bx[0]), "floor_y": r(at[1] - bx[1]), "top_y": r(at[1] + bx[1]), "front_z": r(at[2] + bx[2]), "rear_z": r(at[2] - bx[2])});
        return true;
    }
    if si != CUT { return match item["body"][b]["shape"].get_mut(si) { Some(slot) => { *slot = new; true } None => false }; }
    let (Some(bx), Some(face)) = (v3(&new["box"]), item["body"][b]["cut"]["face"].as_object_mut()) else { return false };
    let r = |x: f32| (x as f64 * 1000.0).round() / 1000.0;
    face.insert("width".into(), json!(r(bx[0] * 2.0)));
    face.insert("height".into(), json!(r(bx[1] * 2.0)));
    face.insert("thickness".into(), json!(r(bx[2] * 2.0)));
    if let Some(at) = new.get("at") { face.insert("at".into(), at.clone()); }
    true
}

/// A box shape's centre, half extents and Euler turn (degrees).
pub fn geom(shape: &Value) -> Option<(V3, V3, V3)> {
    if let Some(b) = v3(&shape["box"]) { return Some((v3(&shape["at"]).unwrap_or([0.0; 3]), b, v3(&shape["rot_deg"]).unwrap_or([0.0; 3]))); }
    profile_box(shape).or_else(|| hopper_box(shape)).map(|(at, half)| (at, half, [0.0; 3]))
}

/// A hopper (a bed's floor, walls, headboard and chute) as the box that holds it: its centre and half extents. The figures are all in the body's frame.
pub fn hopper_box(shape: &Value) -> Option<(V3, V3)> {
    let h = shape["hopper"].as_object()?;
    let g = |k: &str| h.get(k).and_then(|v| v.as_f64()).map(|v| v as f32);
    let (rhw, fy, ry, fz, lz) = (g("rail_half_width")?, g("floor_y")?, g("rail_y")?, g("front_z")?, g("lip_z")?);
    Some(([0.0, (fy + ry) / 2.0, (fz + lz) / 2.0], [rhw.max(0.01), ((ry - fy) / 2.0).max(0.01), ((fz - lz).abs() / 2.0).max(0.01)]))
}

/// Put a box edit back into a hopper: widths scale with the box's half width, the heights and lengths between its ends scale with its height and length,
/// and the box's centre moves them all.
fn hopper_write_back(orig: &Value, edited: &Value) -> Value {
    let (Some((c0, h0)), Some(h)) = (hopper_box(orig), orig["hopper"].as_object()) else { return orig.clone() };
    let Some(at1) = v3(&edited["at"]) else { return orig.clone() };
    let h1 = v3(&edited["box"]).unwrap_or(h0);
    let g = |k: &str| h.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let r = |x: f32| (x as f64 * 1000.0).round() / 1000.0;
    let (kx, ky, kz) = (h1[0] / h0[0], h1[1] / h0[1], h1[2] / h0[2]);
    let mut s = orig.clone();
    let o = s["hopper"].as_object_mut().unwrap();
    for k in ["floor_half_width", "rail_half_width"] { o.insert(k.into(), json!(r(g(k) * kx))); }
    for k in ["floor_y", "knee_y", "rail_y"] { o.insert(k.into(), json!(r(at1[1] + (g(k) - c0[1]) * ky))); }
    for k in ["front_z", "chute_z", "lip_z"] { o.insert(k.into(), json!(r(at1[2] + (g(k) - c0[2]) * kz))); }
    o.insert("lip_rise".into(), json!(r(g("lip_rise") * ky)));
    s
}

/// A hopper's own figures as grab points: (key, where it stands, the axis it moves along). Half widths move along x, heights along y, lengths along z.
pub fn hopper_keys(shape: &Value) -> Vec<(&'static str, V3, usize)> {
    let Some(h) = shape["hopper"].as_object() else { return vec![] };
    let g = |k: &str| h.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let (fhw, rhw, fy, ky, ry, fz, cz, lz, rise) = (g("floor_half_width"), g("rail_half_width"), g("floor_y"), g("knee_y"), g("rail_y"), g("front_z"), g("chute_z"), g("lip_z"), g("lip_rise"));
    vec![("floor_half_width", [fhw, fy, (fz + cz) / 2.0], 0), ("rail_half_width", [rhw, ry, fz], 0), ("floor_y", [0.0, fy, (fz + cz) / 2.0], 1), ("knee_y", [rhw, ky, fz], 1), ("rail_y", [0.0, ry, fz], 1),
         ("front_z", [0.0, fy, fz], 2), ("chute_z", [0.0, fy, cz], 2), ("lip_z", [0.0, fy + rise, lz], 2)]
}

/// A profile's points in the body's frame (x of its `at`, then height and depth about it).
pub fn profile_world(shape: &Value) -> Option<Vec<V3>> {
    let pts = profile_points(shape)?;
    let at = v3(&shape["at"]).unwrap_or([0.0; 3]);
    Some(pts.iter().map(|p| [at[0], at[1] + p.0, at[2] + p.1]).collect())
}

/// A profile (a curved plate: [height, depth] points about `at`, `width` across) as the box that holds it: its centre and half extents.
pub fn profile_box(shape: &Value) -> Option<(V3, V3)> {
    let pts = profile_points(shape)?;
    let at = v3(&shape["at"]).unwrap_or([0.0; 3]);
    let (hmin, hmax) = pts.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
    let (dmin, dmax) = pts.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
    let w = shape["width"].as_f64().unwrap_or(1.0) as f32 / 2.0;
    Some(([at[0], at[1] + (hmin + hmax) / 2.0, at[2] + (dmin + dmax) / 2.0], [w.max(0.01), ((hmax - hmin) / 2.0).max(0.01), ((dmax - dmin) / 2.0).max(0.01)]))
}

fn profile_points(shape: &Value) -> Option<Vec<(f32, f32)>> {
    let a = shape["profile"].as_array().filter(|a| a.len() >= 2)?;
    a.iter().map(|q| Some((q[0].as_f64()? as f32, q[1].as_f64()? as f32))).collect()
}

/// Put a box edit (the `box` and `at` a drag left on a copy of the shape) back into a profile: the width follows the box, the points are scaled about their
/// middle and moved to the box's centre. A box shape comes back as it is.
pub fn write_back(orig: &Value, edited: &Value) -> Value {
    if orig["hopper"].is_object() { return hopper_write_back(orig, edited); }
    let (Some(pts), Some((c0, h0))) = (profile_points(orig), profile_box(orig)) else { return edited.clone() };
    let Some(at1) = v3(&edited["at"]) else { return orig.clone() };
    let h1 = v3(&edited["box"]).unwrap_or(h0);
    let (sh, sd) = (h1[1] / h0[1], h1[2] / h0[2]);
    let at0 = v3(&orig["at"]).unwrap_or([0.0; 3]);
    let mid0 = (c0[1] - at0[1], c0[2] - at0[2]);
    let mid1 = (at1[1] - at0[1], at1[2] - at0[2]);
    let r = |x: f32| (x as f64 * 1000.0).round() / 1000.0;
    let mut s = orig.clone();
    s["profile"] = json!(pts.iter().map(|p| [r(mid1.0 + (p.0 - mid0.0) * sh), r(mid1.1 + (p.1 - mid0.1) * sd)]).collect::<Vec<_>>());
    s["width"] = json!(r(h1[0] * 2.0));
    s["at"] = json!([r(at1[0]), r(at0[1]), r(at0[2])]);
    s
}

/// The shape's own axes in the body's frame (what its x, y and z point along).
pub fn local_axes(rot: V3) -> [V3; 3] { [rot_xyz(AXES[0], rot), rot_xyz(AXES[1], rot), rot_xyz(AXES[2], rot)] }

/// The axes the three turns act about: `rot_deg` is applied x, then y, then z about the parent's fixed axes, so z turns about the parent's z, y about what z leaves of
/// y, and x about what y and z leave of x.
pub fn ring_axes(rot: V3) -> [V3; 3] {
    [rot_xyz(AXES[0], [0.0, rot[1], rot[2]]), rot_xyz(AXES[1], [0.0, 0.0, rot[2]]), AXES[2]]
}

/// Where a face handle stands.
pub fn face_point(at: V3, half: V3, rot: V3, axis: usize, sign: i8) -> V3 { add(at, mul(local_axes(rot)[axis], half[axis] * sign as f32)) }

/// A ring's radius: a little more than the shape.
pub fn ring_radius(half: V3) -> f32 { (half[0] + half[1] + half[2]) / 3.0 * 1.2 + 0.15 }

fn ring_points(at: V3, axis: V3, r: f32) -> Vec<V3> {
    let u = if axis[1].abs() < 0.9 { norm(cross(axis, [0.0, 1.0, 0.0])) } else { norm(cross(axis, [1.0, 0.0, 0.0])) };
    let w = cross(axis, u);
    (0..=40).map(|k| { let a = k as f32 / 40.0 * std::f32::consts::TAU; add(at, add(mul(u, r * a.cos()), mul(w, r * a.sin()))) }).collect()
}

fn seg_dist(a: Pos2, b: Pos2, p: Pos2) -> f32 {
    let ab = b - a; let l2 = ab.length_sq().max(1e-6);
    let t = (((p - a).x * ab.x + (p - a).y * ab.y) / l2).clamp(0.0, 1.0);
    (a + ab * t).distance(p)
}

fn poly_dist(cam: &Camera, rect: Rect, pts: &[V3], p: Pos2) -> f32 {
    let s: Vec<Option<Pos2>> = pts.iter().map(|q| cam.project(*q, rect)).collect();
    s.windows(2).filter_map(|w| Some(seg_dist(w[0]?, w[1]?, p))).fold(f32::MAX, f32::min)
}

/// The box shape whose edge is nearest a screen point (within `reach` pixels): (body, shape).
/// The box edge nearest a screen point within `reach` px: (body, shape). `only` limits it to one body; `usize::MAX` looks at every body.
pub fn shape_at(item: &Value, only: usize, cam: &Camera, rect: Rect, p: Pos2, reach: f32) -> Option<(usize, usize)> { shape_at_d(item, only, cam, rect, p, reach).map(|x| (x.1, x.2)) }

/// `shape_at` with the screen distance of the edge it found.
pub fn shape_at_d(item: &Value, only: usize, cam: &Camera, rect: Rect, p: Pos2, reach: f32) -> Option<(f32, usize, usize)> {
    let mut best: Option<(f32, usize, usize)> = None;
    for (bi, b) in item["body"].as_array().into_iter().flatten().enumerate() {
        if only != usize::MAX && bi != only { continue; }
        // the cut face counts as one more shape of the body
        let face = value_of(item, bi, CUT);
        let load = value_of(item, bi, LOAD);
        let shapes: Vec<(usize, &Value)> = b["shape"].as_array().into_iter().flatten().enumerate().chain(face.as_ref().map(|f| (CUT, f))).chain(load.as_ref().map(|f| (LOAD, f))).collect();
        for (si, sh) in shapes {
            let Some((at, h, rot)) = geom(sh) else { continue };
            let corner = |i: usize| { let o = [if i & 1 == 0 { -h[0] } else { h[0] }, if i & 2 == 0 { -h[1] } else { h[1] }, if i & 4 == 0 { -h[2] } else { h[2] }]; add(at, rot_xyz(o, rot)) };
            for i in 0..8usize { for bit in [1usize, 2, 4] { if i & bit == 0 {
                if let (Some(a), Some(c)) = (cam.project(corner(i), rect), cam.project(corner(i | bit), rect)) { let d = seg_dist(a, c, p); if d <= reach && best.map_or(true, |x| d < x.0) { best = Some((d, bi, si)); } }
            } } }
        }
    }
    best
}

/// The handle under a screen point for the mode (0 move, 1 size, 2 rotate).
pub fn handle_at(shape: &Value, mode: usize, cam: &Camera, rect: Rect, p: Pos2) -> Option<Handle> {
    let (at, h, rot) = geom(shape)?;
    for (i, (_, q, _)) in hopper_keys(shape).iter().enumerate() { if let Some(s) = cam.project(*q, rect) { if s.distance(p) <= 9.0 { return Some(Handle::Key(i)); } } }
    if let Some(pts) = profile_world(shape) {
        if let Some((_, i)) = pts.iter().enumerate().filter_map(|(i, q)| { let s = cam.project(*q, rect)?; let d = s.distance(p); (d <= 9.0).then_some((d, i)) }).min_by(|a, b| a.0.partial_cmp(&b.0).unwrap()) { return Some(Handle::Pt(i)); }
    }
    match mode {
        0 => super::overlays::gizmo_axis_at(cam, rect, at, p, 9.0).map(Handle::Move),
        1 => {
            let mut best: Option<(f32, Handle)> = None;
            for a in 0..3 { for s in [-1i8, 1] { if let Some(q) = cam.project(face_point(at, h, rot, a, s), rect) { let d = q.distance(p); if d <= 11.0 && best.map_or(true, |b| d < b.0) { best = Some((d, Handle::Size(a, s))); } } } }
            best.map(|b| b.1)
        }
        _ => {
            let r = ring_radius(h);
            let axes = ring_axes(rot);
            (0..3).map(|i| (poly_dist(cam, rect, &ring_points(at, axes[i], r), p), i)).filter(|x| x.0 <= 8.0).min_by(|a, b| a.0.partial_cmp(&b.0).unwrap()).map(|x| Handle::Rot(x.1))
        }
    }
}

/// Draw the handles of the selected shape.
pub fn draw(painter: &egui::Painter, cam: &Camera, rect: Rect, shape: &Value, mode: usize, hot: Option<Handle>) {
    let Some((at, h, rot)) = geom(shape) else { return };
    for (i, (k, q, _)) in hopper_keys(shape).iter().enumerate() { if let Some(s) = cam.project(*q, rect) { let on = hot == Some(Handle::Key(i)); painter.rect_filled(Rect::from_center_size(s, egui::vec2(if on { 11.0 } else { 8.0 }, if on { 11.0 } else { 8.0 })), 1.5, if on { Color32::WHITE } else { hex(0x4fd1c5) }); painter.text(s + egui::vec2(8.0, -6.0), egui::Align2::LEFT_BOTTOM, k, egui::FontId::proportional(10.0), alpha(hex(0x4fd1c5), 220)); } }
    if let Some(pts) = profile_world(shape) {
        for (i, q) in pts.iter().enumerate() { if let Some(s) = cam.project(*q, rect) { let on = hot == Some(Handle::Pt(i)); painter.circle_filled(s, if on { 6.0 } else { 4.5 }, if on { Color32::WHITE } else { hex(0x4fd1c5) }); painter.circle_stroke(s, 4.5, Stroke::new(1.0, Color32::BLACK)); } }
    }
    let line = |a: V3, b: V3, c: Color32, w: f32| { if let (Some(p), Some(q)) = (cam.project(a, rect), cam.project(b, rect)) { painter.line_segment([p, q], Stroke::new(w, c)); } };
    match mode {
        0 => super::overlays::draw_gizmo(painter, cam, rect, at, match hot { Some(Handle::Move(a)) => Some(a), _ => None }),
        1 => {
            let axes = local_axes(rot);
            for a in 0..3 { for s in [-1i8, 1] {
                let q = face_point(at, h, rot, a, s);
                if let Some(pp) = cam.project(q, rect) {
                    let on = hot == Some(Handle::Size(a, s));
                    let c = hex(AXIS_COLORS[a]);
                    painter.rect_filled(Rect::from_center_size(pp, egui::vec2(if on { 12.0 } else { 9.0 }, if on { 12.0 } else { 9.0 })), 1.5, c);
                    painter.rect_stroke(Rect::from_center_size(pp, egui::vec2(9.0, 9.0)), 1.5, Stroke::new(1.0, Color32::WHITE), egui::StrokeKind::Outside);
                }
                line(at, q, alpha(hex(AXIS_COLORS[a]), 90), 1.0);
            } }
            let _ = axes;
        }
        _ => {
            let r = ring_radius(h);
            let axes = ring_axes(rot);
            for i in 0..3 {
                let on = hot == Some(Handle::Rot(i));
                let pts = ring_points(at, axes[i], r);
                let c = if on { Color32::WHITE } else { hex(AXIS_COLORS[i]) };
                for w in pts.windows(2) { line(w[0], w[1], c, if on { 3.5 } else { 2.0 }); }
            }
        }
    }
}

fn round3(x: f32, snap: Option<f32>) -> f64 { let x = x as f64; let x = match snap { Some(s) => (x / s as f64).round() * s as f64, None => x }; (x * 1000.0).round() / 1000.0 }

/// Start a drag on a handle: the parameter along the handle's line (or 0 for a ring).
pub fn begin(shape: &Value, handle: Handle, body: usize, si: usize, cam: &Camera, rect: Rect, p: Pos2) -> Option<Drag> {
    let (at, h, rot) = geom(shape)?;
    let (o, d) = cam.ray(p, rect);
    let t0 = match handle {
        Handle::Pt(_) => 0.0,
        Handle::Key(i) => { let (_, q, ax) = *hopper_keys(shape).get(i)?; closest_on_axis(o, d, q, AXES[ax])? }
        Handle::Move(a) => closest_on_axis(o, d, at, AXES[a])?,
        Handle::Size(a, s) => closest_on_axis(o, d, face_point(at, h, rot, a, s), local_axes(rot)[a])?,
        Handle::Rot(_) => 0.0,
    };
    Some(Drag { body, si, handle, shape0: shape.clone(), t0, p0: p })
}

/// The shape as the drag leaves it with the pointer at `p`.
/// The faces of the item's other boxes, per axis: a dragged box's face snaps to one that is near.
pub type Planes = [Vec<f32>; 3];
const EDGE_SNAP: f32 = 0.03;

/// The planes the faces of every box but `skip` (body, shape) stand in (a box that is turned has none).
pub fn planes(item: &Value, skip: (usize, usize)) -> Planes {
    let mut out: Planes = [vec![], vec![], vec![]];
    for (bi, b) in item["body"].as_array().into_iter().flatten().enumerate() {
        for (si, sh) in b["shape"].as_array().into_iter().flatten().enumerate() {
            if (bi, si) == skip || v3(&sh["box"]).is_none() { continue; }
            let Some((at, h, rot)) = geom(sh) else { continue };
            if rot.iter().any(|r| r.abs() > 1e-4) { continue; }
            for a in 0..3 { out[a].push(at[a] - h[a]); out[a].push(at[a] + h[a]); }
        }
    }
    out
}
/// The nearest plane of `a` within the snap distance of `x`.
fn near(edges: Option<&Planes>, a: usize, x: f32) -> Option<f32> {
    edges?[a].iter().copied().filter(|p| (p - x).abs() <= EDGE_SNAP).min_by(|p, q| (p - x).abs().partial_cmp(&(q - x).abs()).unwrap())
}

pub fn apply(d: &Drag, cam: &Camera, rect: Rect, p: Pos2, snap: bool, edges: Option<&Planes>) -> Option<Value> {
    let (at0, h0, rot0) = geom(&d.shape0)?;
    let (o, ray) = cam.ray(p, rect);
    let mut s = d.shape0.clone();
    let q = |x: f32, step: f32| round3(x, if snap { Some(step) } else { None });
    if let Handle::Pt(i) = d.handle {
        // a profile point follows the pointer across the plane of the profile (x of its `at`)
        let a = v3(&d.shape0["at"]).unwrap_or([0.0; 3]);
        if ray[0].abs() < 1e-6 { return None; }
        let t = (a[0] - o[0]) / ray[0];
        let hit = add(o, mul(ray, t));
        let step = if snap { 0.05 } else { 0.01 };
        s["profile"][i] = json!([round3(hit[1] - a[1], Some(step)), round3(hit[2] - a[2], Some(step))]);
        return Some(s);
    }
    if let Handle::Key(i) = d.handle {
        let (k, q, ax) = *hopper_keys(&d.shape0).get(i)?;
        let t = closest_on_axis(o, ray, q, AXES[ax])?;
        let v = q[ax] + (t - d.t0);
        let step = if snap { 0.05 } else { 0.01 };
        s["hopper"][k] = json!(round3(v, Some(step)));
        return Some(s);
    }
    match d.handle {
        Handle::Pt(_) | Handle::Key(_) => {}
        Handle::Move(a) => {
            let t = closest_on_axis(o, ray, at0, AXES[a])?;
            let mut at = at0; at[a] += t - d.t0;
            if !snap && rot0.iter().all(|r| r.abs() < 1e-4) {
                // a face of this box on a face of another: the nearer of its two sides
                let best = [-1.0f32, 1.0].iter().filter_map(|sg| near(edges, a, at[a] + sg * h0[a]).map(|pl| (pl - (at[a] + sg * h0[a]), pl))).min_by(|x, y| x.0.abs().partial_cmp(&y.0.abs()).unwrap());
                if let Some((dx, _)) = best { at[a] += dx; }
            }
            s["at"] = json!([q(at[0], 0.05), q(at[1], 0.05), q(at[2], 0.05)]);
        }
        Handle::Size(a, sg) => {
            let ax = local_axes(rot0)[a];
            let t = closest_on_axis(o, ray, face_point(at0, h0, rot0, a, sg), ax)?;
            let delta = t - d.t0;
            let mut h = (h0[a] + sg as f32 * delta / 2.0).max(0.02);
            // the dragged face on a face of another box
            if !snap && rot0.iter().all(|r| r.abs() < 1e-4) {
                let opp = at0[a] - sg as f32 * h0[a];
                let new_face = opp + sg as f32 * 2.0 * h;
                if let Some(pl) = near(edges, a, new_face) { h = ((pl - opp) * sg as f32 / 2.0).max(0.02); }
            }
            let dh = h - h0[a];
            let mut hh = h0; hh[a] = h;
            let at = add(at0, mul(ax, sg as f32 * dh));
            s["box"] = json!([q(hh[0], 0.025), q(hh[1], 0.025), q(hh[2], 0.025)]);
            s["at"] = json!([q(at[0], 0.025), q(at[1], 0.025), q(at[2], 0.025)]);
        }
        Handle::Rot(i) => {
            let c = cam.project(at0, rect)?;
            let (v0, v1) = (d.p0 - c, p - c);
            // the angle swept on screen (y points down, so a counter-clockwise sweep is negative), flipped when the axis points away from the viewer
            let sweep = (v0.x * v1.y - v0.y * v1.x).atan2(v0.x * v1.x + v0.y * v1.y).to_degrees();
            let axis = ring_axes(rot0)[i];
            let toward = dot(axis, sub(cam.eye(), at0)) > 0.0;
            let deg = if toward { -sweep } else { sweep };
            let mut r = rot0; r[i] += deg;
            s["rot_deg"] = json!([q(r[0], 5.0), q(r[1], 5.0), q(r[2], 5.0)]);
        }
    }
    if d.shape0.get("box").is_none() { return Some(write_back(&d.shape0, &s)); }
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_boxs_axes_follow_its_turn_and_a_face_handle_stands_on_the_face() {
        let rot = [0.0, 90.0, 0.0];
        let a = local_axes(rot);
        assert!(a[2][0].abs() > 0.99 && a[2][2].abs() < 1e-5, "a quarter turn about y lays z along x: {:?}", a[2]);
        let p = face_point([1.0, 2.0, 3.0], [0.5, 0.5, 2.0], [0.0; 3], 2, 1);
        assert_eq!(p, [1.0, 2.0, 5.0]);
        let p = face_point([1.0, 2.0, 3.0], [0.5, 0.5, 2.0], [0.0; 3], 0, -1);
        assert_eq!(p, [0.5, 2.0, 3.0]);
    }

    #[test]
    fn the_rings_turn_about_the_axes_rot_deg_acts_about() {
        let ax = ring_axes([0.0, 0.0, 0.0]);
        assert_eq!(ax, AXES);
        let ax = ring_axes([0.0, 0.0, 90.0]);
        assert!((ax[1][0] + 1.0).abs() < 1e-5, "y turned by z is along -x: {:?}", ax[1]);
        assert!((ax[0][1] - 1.0).abs() < 1e-5, "x turned by z is along y: {:?}", ax[0]);
        assert_eq!(ax[2], AXES[2], "the z turn is about the parent's z whatever the others are");
    }

    #[test]
    fn only_boxes_have_handles() {
        assert!(geom(&json!({"profile": [[0, 0]], "width": 1})).is_none());
        let (at, h, rot) = geom(&json!({"box": [1, 2, 3], "at": [4, 5, 6]})).unwrap();
        assert_eq!((at, h, rot), ([4.0, 5.0, 6.0], [1.0, 2.0, 3.0], [0.0; 3]));
    }
}

#[cfg(test)]
mod profile_tests {
    use super::*;

    fn plate() -> Value { json!({"profile": [[0.0, 0.0], [0.5, 0.2], [1.0, 0.6]], "width": 2.0, "at": [0.0, 1.0, 2.0]}) }

    #[test]
    fn a_profile_has_the_box_that_holds_it() {
        let (c, h) = profile_box(&plate()).unwrap();
        assert_eq!(c, [0.0, 1.5, 2.3]);
        assert!((h[0] - 1.0).abs() < 1e-6 && (h[1] - 0.5).abs() < 1e-6 && (h[2] - 0.3).abs() < 1e-6);
        assert!(geom(&plate()).is_some());
    }

    #[test]
    fn moving_and_sizing_the_box_moves_and_scales_the_profile() {
        let p = plate();
        // move the box's centre 0.5 up: every point rises by 0.5, the shape's own point stays
        let moved = write_back(&p, &json!({"at": [0.0, 2.0, 2.3]}));
        assert_eq!(moved["profile"][0], json!([0.5, 0.0]));
        assert_eq!(moved["profile"][2], json!([1.5, 0.6]));
        assert_eq!(moved["at"], json!([0.0, 1.0, 2.0]));
        // double its height and width: the points spread about the middle, the width doubles
        let big = write_back(&p, &json!({"at": [0.0, 1.5, 2.3], "box": [2.0, 1.0, 0.3]}));
        assert_eq!(big["width"], json!(4.0));
        assert_eq!(big["profile"][0], json!([-0.5, 0.0]));
        assert_eq!(big["profile"][2], json!([1.5, 0.6]));
        // a box shape comes back as it is
        let b = json!({"box": [1.0, 1.0, 1.0], "at": [0.0, 1.0, 0.0]});
        assert_eq!(write_back(&b, &b), b);
    }
}

#[cfg(test)]
mod cut_face_tests {
    use super::*;

    fn item() -> Value { json!({"body": [{"name": "bucket", "shape": [{"box": [1.0, 0.5, 1.0], "at": [0, 1, 0]}], "cut": {"sharpness": 0.02, "face": {"width": 2.0, "height": 1.0, "thickness": 0.1, "at": [0.0, 0.5, 1.0]}}}]}) }

    #[test]
    fn the_cut_face_edits_as_a_box_and_writes_back_its_figures() {
        let mut it = item();
        let v = value_of(&it, 0, CUT).unwrap();
        assert_eq!(v["box"], json!([1.0, 0.5, 0.05]));
        assert_eq!(v["at"], json!([0.0, 0.5, 1.0]));
        assert!(store(&mut it, 0, CUT, json!({"box": [1.5, 0.5, 0.05], "at": [0.0, 0.7, 1.0]})));
        assert_eq!(it["body"][0]["cut"]["face"], json!({"width": 3.0, "height": 1.0, "thickness": 0.1, "at": [0.0, 0.7, 1.0]}));
        assert_eq!(it["body"][0]["cut"]["sharpness"], json!(0.02));
        assert!(value_of(&json!({"body": [{"name": "b"}]}), 0, CUT).is_none());
        assert!(!store(&mut json!({"body": [{"name": "b"}]}), 0, CUT, v));
        // a real shape still goes in its slot
        assert!(store(&mut it, 0, 0, json!({"box": [2.0, 2.0, 2.0], "at": [0, 0, 0]})));
        assert_eq!(it["body"][0]["shape"][0]["box"], json!([2.0, 2.0, 2.0]));
    }

    #[test]
    fn a_click_on_the_cut_faces_edge_picks_it() {
        let it = item();
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 500.0));
        let mut cam = Camera::new(); cam.frame([[-2.0, 0.0, -2.0], [2.0, 2.0, 3.0]], 1.6);
        let corner = cam.project([1.0, 1.0, 1.05], rect).unwrap();
        assert_eq!(shape_at(&it, 0, &cam, rect, corner, 5.0), Some((0, CUT)));
    }
}

#[cfg(test)]
mod load_box_tests {
    use super::*;

    #[test]
    fn a_containers_load_box_edits_as_a_box_on_its_body() {
        let mut it = json!({"body": [{"name": "bed"}], "container": [{"name": "load", "body": "bed", "box": {"half_width": 1.0, "floor_y": 1.0, "top_y": 2.0, "front_z": 2.0, "rear_z": -2.0}}]});
        assert!(has_load(&it, 0));
        let v = value_of(&it, 0, LOAD).unwrap();
        assert_eq!((v["box"].clone(), v["at"].clone()), (json!([1.0, 0.5, 2.0]), json!([0.0, 1.5, 0.0])));
        assert!(store(&mut it, 0, LOAD, json!({"box": [1.2, 0.5, 2.0], "at": [0.0, 1.8, 0.5]})));
        assert_eq!(it["container"][0]["box"], json!({"half_width": 1.2, "floor_y": 1.3, "top_y": 2.3, "front_z": 2.5, "rear_z": -1.5}));
        assert!(!has_load(&json!({"body": [{"name": "x"}]}), 0));
    }
}

#[cfg(test)]
mod hopper_tests {
    use super::*;

    fn bed() -> Value {
        json!({"hopper": {"floor_half_width": 0.8, "rail_half_width": 1.2, "floor_y": 1.0, "knee_y": 1.4, "rail_y": 2.0, "front_z": 2.0, "chute_z": -1.0, "lip_z": -2.0, "lip_rise": 0.5, "front_lean_deg": 10.0, "thickness": 0.1}})
    }

    #[test]
    fn a_hopper_has_the_box_that_holds_it_and_follows_its_edits() {
        let (c, h) = hopper_box(&bed()).unwrap();
        assert_eq!((c, h), ([0.0, 1.5, 0.0], [1.2, 0.5, 2.0]));
        assert!(geom(&bed()).is_some());
        // moved 1 m up and 0.5 m back
        let m = write_back(&bed(), &json!({"at": [0.0, 2.5, -0.5]}));
        assert_eq!((m["hopper"]["floor_y"].clone(), m["hopper"]["rail_y"].clone(), m["hopper"]["front_z"].clone(), m["hopper"]["lip_z"].clone()), (json!(2.0), json!(3.0), json!(1.5), json!(-2.5)));
        // twice as wide and as high: widths double, heights spread about the middle
        let big = write_back(&bed(), &json!({"at": [0.0, 1.5, 0.0], "box": [2.4, 1.0, 2.0]}));
        assert_eq!((big["hopper"]["rail_half_width"].clone(), big["hopper"]["floor_half_width"].clone()), (json!(2.4), json!(1.6)));
        assert_eq!((big["hopper"]["floor_y"].clone(), big["hopper"]["rail_y"].clone(), big["hopper"]["lip_rise"].clone()), (json!(0.5), json!(2.5), json!(1.0)));
        assert_eq!(big["hopper"]["thickness"], json!(0.1));
    }
}

#[cfg(test)]
mod profile_point_tests {
    use super::*;

    #[test]
    fn a_profile_point_is_a_handle_and_follows_the_pointer_across_the_profiles_plane() {
        let shape = json!({"profile": [[0.0, 0.0], [0.5, 0.2], [1.0, 0.6]], "width": 2.0, "at": [0.0, 1.0, 2.0]});
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 500.0));
        let mut cam = Camera::new(); cam.yaw = std::f32::consts::FRAC_PI_2; cam.pitch = 0.0; cam.frame([[-2.0, 0.0, 0.0], [2.0, 3.0, 4.0]], 1.6);
        let pts = profile_world(&shape).unwrap();
        assert_eq!(pts[1], [0.0, 1.5, 2.2]);
        let s1 = cam.project(pts[1], rect).unwrap();
        assert_eq!(handle_at(&shape, 0, &cam, rect, s1), Some(Handle::Pt(1)));
        let d = begin(&shape, Handle::Pt(1), 0, 0, &cam, rect, s1).unwrap();
        let target = cam.project([0.0, 1.8, 2.4], rect).unwrap();
        let out = apply(&d, &cam, rect, target, false, None).unwrap();
        let moved = out["profile"][1].as_array().unwrap();
        assert!((moved[0].as_f64().unwrap() - 0.8).abs() < 0.03 && (moved[1].as_f64().unwrap() - 0.4).abs() < 0.03, "{:?}", moved);
        assert_eq!(out["profile"][0], shape["profile"][0], "the other points stay");
    }
}

#[cfg(test)]
mod hopper_key_tests {
    use super::*;

    #[test]
    fn each_hopper_figure_is_a_handle_that_moves_along_its_own_axis() {
        let shape = json!({"hopper": {"floor_half_width": 0.8, "rail_half_width": 1.2, "floor_y": 1.0, "knee_y": 1.4, "rail_y": 2.0, "front_z": 2.0, "chute_z": -1.0, "lip_z": -2.0, "lip_rise": 0.5, "front_lean_deg": 0.0, "thickness": 0.1}});
        let keys = hopper_keys(&shape);
        assert_eq!(keys.len(), 8);
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 500.0));
        let mut cam = Camera::new(); cam.yaw = 0.7; cam.pitch = 0.3; cam.frame([[-2.0, 0.0, -3.0], [2.0, 3.0, 3.0]], 1.6);
        let (name, pos, ax) = keys[3];
        assert_eq!((name, ax), ("knee_y", 1));
        let s = cam.project(pos, rect).unwrap();
        assert_eq!(handle_at(&shape, 0, &cam, rect, s), Some(Handle::Key(3)));
        let d = begin(&shape, Handle::Key(3), 0, 0, &cam, rect, s).unwrap();
        let target = cam.project([pos[0], pos[1] + 0.2, pos[2]], rect).unwrap();
        let out = apply(&d, &cam, rect, target, false, None).unwrap();
        assert!((out["hopper"]["knee_y"].as_f64().unwrap() - 1.6).abs() < 0.03, "{}", out["hopper"]["knee_y"]);
        assert_eq!(out["hopper"]["rail_y"], shape["hopper"]["rail_y"], "the others stay");
    }
}

/// Draw a shape's box edges in one colour (a shape picked along with the main one).
pub fn outline(painter: &egui::Painter, cam: &Camera, rect: Rect, shape: &Value, c: Color32) {
    let Some((at, h, rot)) = geom(shape) else { return };
    let corner = |i: usize| { let o = [if i & 1 == 0 { -h[0] } else { h[0] }, if i & 2 == 0 { -h[1] } else { h[1] }, if i & 4 == 0 { -h[2] } else { h[2] }]; add(at, rot_xyz(o, rot)) };
    for i in 0..8usize { for bit in [1usize, 2, 4] { if i & bit == 0 { if let (Some(a), Some(b)) = (cam.project(corner(i), rect), cam.project(corner(i | bit), rect)) { painter.line_segment([a, b], Stroke::new(2.0, c)); } } } }
}

/// Move every extra picked shape by the same step as the main one: `start` holds them as the drag began, `delta` is how far the main shape's `at` has moved.
pub fn move_extras(item: &mut Value, start: &[((usize, usize), Value)], delta: V3) {
    for ((b, si), v0) in start {
        let Some(at) = v3(&v0["at"]) else { continue };
        let mut v = v0.clone();
        v["at"] = json!([round3(at[0] + delta[0], None), round3(at[1] + delta[1], None), round3(at[2] + delta[2], None)]);
        store(item, *b, *si, v);
    }
}

#[cfg(test)]
mod extra_tests {
    use super::*;

    #[test]
    fn extra_shapes_move_by_the_same_step_as_the_main_one() {
        let mut it = json!({"body": [{"name": "a", "shape": [{"box": [1, 1, 1], "at": [0, 0, 0]}, {"box": [1, 1, 1], "at": [2, 1, 0]}, {"box": [1, 1, 1], "at": [5, 5, 5]}]}]});
        let start = vec![((0usize, 1usize), it["body"][0]["shape"][1].clone())];
        move_extras(&mut it, &start, [0.5, -1.0, 0.25]);
        assert_eq!(it["body"][0]["shape"][1]["at"], json!([2.5, 0.0, 0.25]));
        assert_eq!(it["body"][0]["shape"][2]["at"], json!([5, 5, 5]), "one not picked stays");
    }
}

/// Remove several shapes (body, index) at once; a body always keeps at least one, and the cut face and load box are not shapes to remove.
pub fn remove_many(item: &mut Value, list: &[(usize, usize)]) -> Result<usize, String> {
    let mut by_body: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for &(b, si) in list { if si < CUT { by_body.entry(b).or_default().push(si); } }
    let mut n = 0;
    for (b, mut ix) in by_body {
        ix.sort_unstable(); ix.dedup();
        let len = item["body"][b]["shape"].as_array().map_or(0, |a| a.len());
        if ix.len() >= len { return Err("A body needs at least one shape.".into()); }
        for &i in ix.iter().rev() { item["body"][b]["shape"].as_array_mut().unwrap().remove(i); n += 1; }
    }
    Ok(n)
}

/// Copy several shapes (each moved 0.2 m along x, next to the original); returns where the copies stand. A body holds at most 32.
pub fn duplicate_many(item: &mut Value, list: &[(usize, usize)]) -> Result<Vec<(usize, usize)>, String> {
    let mut order: Vec<(usize, usize)> = list.iter().copied().filter(|&(_, si)| si < CUT).collect();
    order.sort_unstable_by(|a, b| b.cmp(a));
    let mut made = vec![];
    for (b, si) in order {
        let len = item["body"][b]["shape"].as_array().map_or(0, |a| a.len());
        if len >= 32 { return Err("A body holds at most 32 shapes.".into()); }
        let Some(mut c) = item["body"][b]["shape"].get(si).cloned() else { continue };
        if let Some(at) = v3(&c["at"]) { c["at"] = json!([round3(at[0] + 0.2, None), at[1], at[2]]); }
        item["body"][b]["shape"].as_array_mut().unwrap().insert(si + 1, c);
        made.push((b, si + 1));
    }
    // a copy made later sits below the ones made before it (the list went from the highest index down): those moved up by one for each
    let snapshot = made.clone();
    for m in made.iter_mut() { m.1 += snapshot.iter().filter(|o| o.0 == m.0 && o.1 < m.1).count(); }
    Ok(made)
}

#[cfg(test)]
mod many_tests {
    use super::*;

    #[test]
    fn several_shapes_go_or_copy_together_and_a_body_keeps_one() {
        let mk = || json!({"body": [{"name": "a", "shape": [{"box": [1, 1, 1], "at": [0, 0, 0]}, {"box": [1, 1, 1], "at": [1, 0, 0]}, {"box": [1, 1, 1], "at": [2, 0, 0]}]}]});
        let mut it = mk();
        assert_eq!(remove_many(&mut it, &[(0, 0), (0, 2)]), Ok(2));
        assert_eq!(it["body"][0]["shape"].as_array().unwrap().len(), 1);
        assert!(remove_many(&mut mk(), &[(0, 0), (0, 1), (0, 2)]).is_err(), "not all of a body's shapes");
        let mut it = mk();
        let made = duplicate_many(&mut it, &[(0, 0), (0, 1)]).unwrap();
        assert_eq!(it["body"][0]["shape"].as_array().unwrap().len(), 5);
        assert_eq!(made.len(), 2);
        assert_eq!(it["body"][0]["shape"][1]["at"], json!([0.2, 0.0, 0.0]));
        assert_eq!(made, vec![(0, 3), (0, 1)], "the copy of shape 1 ends at 3 once the copy of shape 0 has pushed it down");
    }
}

/// The shape a click lands inside: the ray under the pointer against every body's boxes (turned by their `rot_deg`; a profile, hopper, cut face or load box by the box
/// that holds it), the nearest one (body, shape). With `only` set, just that body's.
pub fn shape_inside(item: &Value, cam: &Camera, rect: Rect, p: Pos2, only: Option<usize>) -> Option<(usize, usize)> {
    let (o, d) = cam.ray(p, rect);
    let mut best: Option<(f32, usize, usize)> = None;
    for (bi, b) in item["body"].as_array().into_iter().flatten().enumerate() {
        if only.map_or(false, |x| x != bi) { continue; }
        let mut list: Vec<(usize, Value)> = b["shape"].as_array().into_iter().flatten().cloned().enumerate().collect();
        for k in [CUT, LOAD] { if let Some(v) = value_of(item, bi, k) { list.push((k, v)); } }
        for (si, sh) in list {
            let Some((at, h, rot)) = geom(&sh) else { continue };
            let ax = local_axes(rot);
            // the ray in the box's own frame, then the slab test on each pair of faces
            let rel = sub(o, at);
            let (lo, ld) = ([dot(rel, ax[0]), dot(rel, ax[1]), dot(rel, ax[2])], [dot(d, ax[0]), dot(d, ax[1]), dot(d, ax[2])]);
            let (mut t0, mut t1) = (0.0f32, f32::INFINITY);
            let mut hit = true;
            for a in 0..3 {
                if ld[a].abs() < 1e-9 { if lo[a].abs() > h[a] { hit = false; break; } continue; }
                let (mut ta, mut tb) = ((-h[a] - lo[a]) / ld[a], (h[a] - lo[a]) / ld[a]);
                if ta > tb { std::mem::swap(&mut ta, &mut tb); }
                t0 = t0.max(ta); t1 = t1.min(tb);
                if t0 > t1 { hit = false; break; }
            }
            if hit && best.map_or(true, |bb| t0 < bb.0) { best = Some((t0, bi, si)); }
        }
    }
    best.map(|b| (b.1, b.2))
}

#[cfg(test)]
mod inside_tests {
    use super::*;

    #[test]
    fn a_click_inside_a_box_picks_the_nearest_one_the_ray_goes_through() {
        let item = json!({"body": [{"name": "a", "shape": [{"box": [1.0, 1.0, 1.0], "at": [0.0, 1.0, 0.0]}]}, {"name": "b", "shape": [{"box": [0.4, 0.4, 0.4], "at": [0.0, 1.0, 3.0], "rot_deg": [0, 45, 0]}]}]});
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 500.0));
        let mut cam = Camera::new(); cam.yaw = std::f32::consts::FRAC_PI_2 + 0.0; cam.pitch = 0.0; cam.frame([[-2.0, 0.0, -2.0], [2.0, 2.0, 4.0]], 1.6);
        let at_a = cam.project([0.0, 1.0, 0.0], rect).unwrap();
        assert_eq!(shape_inside(&item, &cam, rect, at_a, None), Some((0, 0)));
        let at_b = cam.project([0.0, 1.0, 3.0], rect).unwrap();
        assert_eq!(shape_inside(&item, &cam, rect, at_b, None), Some((1, 0)));
        assert_eq!(shape_inside(&item, &cam, rect, at_b, Some(0)), None, "limited to one body");
        assert_eq!(shape_inside(&item, &cam, rect, Pos2::new(5.0, 5.0), None), None, "empty space");
    }
}

#[cfg(test)]
mod edge_tests {
    use super::*;

    fn item() -> Value {
        json!({"body": [{"name": "a", "shape": [{"box": [1.0, 0.5, 1.0], "at": [0.0, 1.0, 0.0]}, {"box": [1.0, 1.0, 1.0], "at": [3.0, 1.0, 0.0], "rot_deg": [0.0, 30.0, 0.0]}]}, {"name": "b", "shape": [{"box": [0.5, 0.5, 0.5], "at": [4.0, 0.5, 0.0]}]}]})
    }

    #[test]
    fn the_planes_are_the_faces_of_the_other_unturned_boxes() {
        let p = planes(&item(), (1, 0));
        assert_eq!(p[0], vec![-1.0, 1.0]); assert_eq!(p[1], vec![0.5, 1.5]); assert_eq!(p[2], vec![-1.0, 1.0]);
        let p = planes(&item(), (0, 0));
        assert_eq!(p[0], vec![3.5, 4.5], "the turned box has no planes and the box itself is skipped");
    }

    #[test]
    fn a_face_within_three_centimetres_snaps_and_one_farther_does_not() {
        let p = planes(&item(), (1, 0));
        assert_eq!(near(Some(&p), 0, 1.02), Some(1.0));
        assert_eq!(near(Some(&p), 0, 1.2), None);
        assert_eq!(near(None, 0, 1.0), None);
    }
}
