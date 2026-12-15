//! What the item's rows look like in the view, drawn over the model with the painter: body shapes (one colour a body), centres of mass,
//! joints and their travel, rams (the rig's cylinder pins), the seat's eye, the hitch pin, tow points, track pairs and wheels.
//! Everything stands in the item's frame (all bodies at rest). The row selected in a form is drawn white.
use super::theme::hex;
use super::viewport::*;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use serde_json::Value;

const BODY_COLORS: [u32; 11] = [0x6fcf8f, 0x5aa7ff, 0xf2a33a, 0xc678dd, 0xff6b6b, 0x56d4dd, 0xd0d05a, 0xff8fb1, 0xaaaaaa, 0x88ddaa, 0xddaa88];
const RAM_COLOR: u32 = 0x2fd3a0; // a joint a ram drives
const FREE_COLOR: u32 = 0xc678dd; // a joint that swings free between its stops
const TOW_COLOR: u32 = 0xff9f43;

fn v3(x: &Value) -> Option<V3> { let a = x.as_array()?; if a.len() != 3 { return None; } Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32, a[2].as_f64()? as f32]) }
fn alpha(c: Color32, a: u8) -> Color32 { Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a) }

/// Euler turn in degrees as three.js applies it by default (X, then Y, then Z in the local frame): v' = Rx Ry Rz v.
fn rot_xyz(v: V3, deg: V3) -> V3 {
    let r = |d: f32| d.to_radians();
    let (sz, cz) = r(deg[2]).sin_cos();
    let v = [v[0] * cz - v[1] * sz, v[0] * sz + v[1] * cz, v[2]];
    let (sy, cy) = r(deg[1]).sin_cos();
    let v = [v[0] * cy + v[2] * sy, v[1], -v[0] * sy + v[2] * cy];
    let (sx, cx) = r(deg[0]).sin_cos();
    [v[0], v[1] * cx - v[2] * sx, v[1] * sx + v[2] * cx]
}

/// Turn `v` about the unit `axis` by `deg` (right-handed, Rodrigues).
pub fn rot_about(v: V3, axis: V3, deg: f32) -> V3 {
    let k = norm(axis);
    let (s, c) = deg.to_radians().sin_cos();
    add(add(mul(v, c), mul(cross(k, v), s)), mul(k, dot(k, v) * (1.0 - c)))
}

/// A vector at right angles to `axis` (the arc of a hinge starts from it).
fn perp_to(axis: V3) -> V3 {
    let a = norm(axis);
    let t = if a[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    norm(cross(a, t))
}

/// The direction a tow point faces out of the machine.
pub fn side_vec(side: &str) -> V3 { match side { "rear" => [0.0, 0.0, -1.0], "left" => [1.0, 0.0, 0.0], "right" => [-1.0, 0.0, 0.0], _ => [0.0, 0.0, 1.0] } }

/// What the view shows over the model (the View menu's switches).
#[derive(Clone, Copy)]
pub struct Show { pub boxes: bool, pub joints: bool, pub rams: bool, pub wheels: bool, pub points: bool, pub tow: bool, pub grid: bool }
impl Default for Show { fn default() -> Self { Show { boxes: true, joints: true, rams: true, wheels: true, points: true, tow: true, grid: true } } }

/// What the drawing needs beside the item: the rig file (cylinders), the scene's parts (their origins are the cylinders' pins) and the row
/// the user has selected in a form, drawn white.
pub struct Cx<'a> { pub rig: &'a Value, pub objs: &'a [Obj], pub hl: Option<(&'a str, usize)> }
impl Cx<'_> { fn is(&self, table: &str, i: usize) -> bool { self.hl == Some((table, i)) } }

/// A point in the view the user can click to select its row.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker { pub table: &'static str, pub index: usize, pub at: V3 }

pub fn markers(item: &Value, show: &Show) -> Vec<Marker> {
    let mut out = vec![];
    if show.tow { for (i, r) in item["recovery"].as_array().into_iter().flatten().enumerate() { if let Some(at) = v3(&r["at"]) { out.push(Marker { table: "recovery", index: i, at }); } } }
    if show.points {
        for (i, s) in item["seat"].as_array().into_iter().flatten().enumerate() { if let Some(at) = v3(&s["eye"]) { out.push(Marker { table: "seat", index: i, at }); } }
        for (i, h) in item["hitch"].as_array().into_iter().flatten().enumerate() { if let Some(at) = v3(&h["at"]) { out.push(Marker { table: "hitch", index: i, at }); } }
    }
    if show.joints { for (i, j) in item["joint"].as_array().into_iter().flatten().enumerate() { if let Some(at) = v3(&j["at"]) { out.push(Marker { table: "joint", index: i, at }); } } }
    out
}

/// The marker nearest a screen point, within `reach` pixels.
pub fn marker_at(ms: &[Marker], cam: &Camera, rect: Rect, pt: Pos2, reach: f32) -> Option<Marker> {
    ms.iter().filter_map(|m| { let s = cam.project(m.at, rect)?; let d = s.distance(pt); (d <= reach).then(|| (d, m.clone())) }).min_by(|a, b| a.0.partial_cmp(&b.0).unwrap()).map(|x| x.1)
}

/// The key a marker's position is stored under in its row.
pub fn marker_key(table: &str) -> &'static str { match table { "seat" => "eye", _ => "at" } }

pub const AXES: [V3; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
pub const AXIS_COLORS: [u32; 3] = [0xff5555, 0x5599ff, 0x55dd66];

/// How far along the line `p0 + a t` (a unit) the point nearest the ray `o + d s` (d unit) lies; None when the two are parallel.
pub fn closest_on_axis(o: V3, d: V3, p0: V3, a: V3) -> Option<f32> {
    let w0 = sub(p0, o);
    let b = dot(a, d);
    let denom = 1.0 - b * b;
    if denom.abs() < 1e-5 { return None; }
    Some((b * dot(d, w0) - dot(a, w0)) / denom)
}

/// A gizmo's arrow length in metres: the same on screen (`px` pixels) wherever the camera is.
pub fn gizmo_len(cam: &Camera, rect: Rect, at: V3, px: f32) -> f32 {
    let (f, _, _) = cam.basis();
    let depth = dot(sub(at, cam.eye()), f).max(0.05);
    px * depth * (0.7854f32 / 2.0).tan() / (rect.height() * 0.5)
}

/// The axis arrow under a screen point (within `reach` pixels of its line), if any.
pub fn gizmo_axis_at(cam: &Camera, rect: Rect, at: V3, pt: Pos2, reach: f32) -> Option<usize> {
    let len = gizmo_len(cam, rect, at, 74.0);
    let a = cam.project(at, rect)?;
    (0..3).filter_map(|i| {
        let b = cam.project(add(at, mul(AXES[i], len)), rect)?;
        let (ab, ap) = (b - a, pt - a);
        let l2 = ab.length_sq().max(1e-6);
        let t = (ap.x * ab.x + ap.y * ab.y) / l2;
        let t = t.clamp(0.0, 1.0);
        let d = (a + ab * t).distance(pt);
        (d <= reach).then(|| (d, i))
    }).min_by(|x, y| x.0.partial_cmp(&y.0).unwrap()).map(|x| x.1)
}

/// Draw the move gizmo on a point; `hot` is the arrow under the pointer or being dragged.
pub fn draw_gizmo(p: &egui::Painter, cam: &Camera, rect: Rect, at: V3, hot: Option<usize>) {
    let pen = Pen { p, cam, rect };
    let len = gizmo_len(cam, rect, at, 74.0);
    for i in 0..3 {
        let c = hex(AXIS_COLORS[i]);
        let tip = add(at, mul(AXES[i], len));
        let w = if hot == Some(i) { 4.0 } else { 2.5 };
        pen.line(at, tip, c, w);
        // an arrowhead: two short strokes back from the tip, across the other two axes
        let back = add(at, mul(AXES[i], len * 0.84));
        for j in (0..3).filter(|j| *j != i) { for s in [1.0f32, -1.0] { pen.line(tip, add(back, mul(AXES[j], len * 0.07 * s)), c, w); } }
    }
}

pub struct Pen<'a> { p: &'a egui::Painter, cam: &'a Camera, rect: Rect }
impl Pen<'_> {
    fn line(&self, a: V3, b: V3, c: Color32, w: f32) { if let (Some(x), Some(y)) = (self.cam.project(a, self.rect), self.cam.project(b, self.rect)) { self.p.line_segment([x, y], Stroke::new(w, c)); } }
    fn poly(&self, pts: &[V3], c: Color32, w: f32) { for k in 0..pts.len().saturating_sub(1) { self.line(pts[k], pts[k + 1], c, w); } }
    /// Pixels a metre covers at the depth of `p`.
    fn px_per_m(&self, p: V3) -> f32 {
        let (f, _, _) = self.cam.basis();
        let depth = dot(sub(p, self.cam.eye()), f).max(0.05);
        (self.rect.height() * 0.5) / (depth * (0.7854f32 / 2.0).tan())
    }
    fn dot(&self, at: V3, r_m: f32, c: Color32) {
        if let Some(x) = self.cam.project(at, self.rect) { let r = (r_m * self.px_per_m(at)).clamp(3.0, 24.0); self.p.circle_filled(x, r, alpha(c, 235)); self.p.circle_stroke(x, r, Stroke::new(1.0, Color32::from_black_alpha(120))); }
    }
    fn box_(&self, at: V3, half: V3, rot: Option<V3>, c: Color32, w: f32) {
        let corner = |i: usize| { let o = [if i & 1 == 0 { -half[0] } else { half[0] }, if i & 2 == 0 { -half[1] } else { half[1] }, if i & 4 == 0 { -half[2] } else { half[2] }]; add(at, rot.map_or(o, |r| rot_xyz(o, r))) };
        for i in 0..8usize { for bit in [1usize, 2, 4] { if i & bit == 0 { self.line(corner(i), corner(i | bit), alpha(c, 200), w); } } }
    }
    /// A circle in the plane across x (a wheel seen from the side), centred on `at`.
    fn wheel(&self, at: V3, radius: f32, width: f32, c: Color32) {
        let n = 24;
        let pt = |k: usize, dx: f32| { let a = k as f32 / n as f32 * std::f32::consts::TAU; [at[0] + dx, at[1] + radius * a.sin(), at[2] + radius * a.cos()] };
        for k in 0..n { for dx in [-width / 2.0, width / 2.0] { self.line(pt(k, dx), pt(k + 1, dx), alpha(c, 200), 1.0); } if k % 6 == 0 { self.line(pt(k, -width / 2.0), pt(k, width / 2.0), alpha(c, 120), 1.0); } }
    }
    /// A circle of `radius` about `axis` through `at`.
    fn ring(&self, at: V3, axis: V3, radius: f32, c: Color32, w: f32) {
        let u = perp_to(axis);
        let pts: Vec<V3> = (0..=20).map(|k| add(at, rot_about(mul(u, radius), axis, k as f32 / 20.0 * 360.0))).collect();
        self.poly(&pts, c, w);
    }
    /// A tow point: a ring the hook passes through, a shank into the machine, and a tip showing which way the hook goes.
    fn eye(&self, at: V3, side: &str, through: V3, drawn: bool, c: Color32) {
        let n = norm(through);
        let out = side_vec(side);
        let c = if drawn { c } else { alpha(c, 110) };
        self.ring(at, n, 0.1, c, 2.0);
        self.line(sub(at, mul(out, 0.1)), sub(at, mul(out, 0.34)), c, 2.5);
        self.line(add(at, mul(n, 0.06)), add(at, mul(n, 0.17)), alpha(Color32::WHITE, 200), 2.0);
        self.dot(at, 0.025, c);
    }
}

pub fn draw(p: &egui::Painter, cam: &Camera, rect: Rect, item: &Value, show: &Show, cx: &Cx) {
    let pen = Pen { p, cam, rect };
    let white = Color32::WHITE;
    for (bi, b) in item["body"].as_array().into_iter().flatten().enumerate() {
        let sel = cx.is("body", bi);
        let col = if sel { white } else { hex(BODY_COLORS[bi % BODY_COLORS.len()]) };
        for sh in b["shape"].as_array().into_iter().flatten().filter(|_| show.boxes) {
            let at = v3(&sh["at"]).unwrap_or([0.0; 3]);
            // a profile (a curved blade face) is the box that holds it: width along x, its points along y and z
            let half = v3(&sh["box"]).or_else(|| {
                let pr = sh["profile"].as_array().filter(|a| !a.is_empty())?;
                let (hs, ds): (Vec<f32>, Vec<f32>) = pr.iter().filter_map(|q| Some((q[0].as_f64()? as f32, q[1].as_f64()? as f32))).unzip();
                let span = |v: &[f32]| (v.iter().cloned().fold(f32::MIN, f32::max) - v.iter().cloned().fold(f32::MAX, f32::min)) / 2.0 + 0.01;
                Some([sh["width"].as_f64().unwrap_or(1.0) as f32 / 2.0, span(&hs), span(&ds)])
            });
            if let Some(h) = half { pen.box_(at, h, v3(&sh["rot_deg"]), col, if sel { 1.6 } else { 1.0 }); }
        }
        if let Some(c) = v3(&b["center_of_mass"]).filter(|_| show.boxes) { pen.dot(c, 0.12, hex(0xff4fa0)); }
    }
    // joints: the pivot, and the line a hinge turns about or a slider runs along
    let rams = item["ram"].as_array().cloned().unwrap_or_default();
    let driven = |key: &str| rams.iter().any(|r| r["joint"] == key);
    for (ji, j) in item["joint"].as_array().into_iter().flatten().enumerate() {
        let Some(at) = v3(&j["at"]) else { continue };
        let sel = cx.is("joint", ji);
        let name = j["name"].as_str().unwrap_or("");
        if show.joints {
            pen.dot(at, 0.07, if sel { white } else { hex(0xdddddd) });
            if let Some(ax) = v3(&j["axis"]) { let a = norm(ax); pen.line(sub(at, mul(a, 0.5)), add(at, mul(a, 0.5)), if sel { white } else { hex(0xff9a3c) }, 2.0); }
        }
        if !show.rams { continue; }
        // the joint's travel: green when a ram drives it, purple when it swings free between its stops
        let col = |driven: bool| if sel { white } else { hex(if driven { RAM_COLOR } else { FREE_COLOR }) };
        match j["kind"].as_str().unwrap_or("") {
            "hinge" => if let (Some(ax), Some(lo), Some(hi)) = (v3(&j["axis"]), j["min_deg"].as_f64(), j["max_deg"].as_f64()) {
                let u = perp_to(ax);
                let pts: Vec<V3> = (0..=((hi - lo).abs() / 4.0).ceil().max(2.0) as usize).map(|k| { let n = ((hi - lo).abs() / 4.0).ceil().max(2.0); add(at, rot_about(mul(u, 0.75), ax, (lo + (hi - lo) * k as f64 / n as f64) as f32)) }).collect();
                let c = col(driven(name));
                pen.poly(&pts, c, 2.0);
                if let (Some(a), Some(b)) = (pts.first(), pts.last()) { pen.line(at, *a, alpha(c, 130), 1.0); pen.line(at, *b, alpha(c, 130), 1.0); }
                pen.line(at, add(at, mul(u, 0.84)), alpha(white, 90), 1.0); // the pose the file draws
            },
            "slider" => if let (Some(ax), Some(lo), Some(hi)) = (v3(&j["axis"]), j["min"].as_f64(), j["max"].as_f64()) {
                let a = norm(ax);
                pen.line(add(at, mul(a, lo as f32)), add(at, mul(a, hi as f32)), col(driven(name)), 2.5);
            },
            "gimbal" | "articulation" => for (i, a) in j["axes"].as_array().into_iter().flatten().enumerate() {
                let (Some(ax), Some(lo), Some(hi)) = (v3(&a["axis"]), a["min_deg"].as_f64(), a["max_deg"].as_f64()) else { continue };
                if a["set"] == true { continue; }
                let idx = (0..3).max_by(|x, y| ax[*x].abs().partial_cmp(&ax[*y].abs()).unwrap()).unwrap_or(0);
                let axis_col = [0xff5555u32, 0x5599ff, 0x55dd66][idx];
                let u = perp_to(ax);
                let r = 0.45 + 0.14 * i as f32;
                let steps = ((hi - lo).abs() / 4.0).ceil().max(2.0);
                let pts: Vec<V3> = (0..=steps as usize).map(|k| add(at, rot_about(mul(u, r), ax, (lo + (hi - lo) * k as f64 / steps) as f32))).collect();
                let key = format!("{}.{}", name, a["name"].as_str().unwrap_or(""));
                pen.poly(&pts, if sel { white } else if driven(&key) { hex(RAM_COLOR) } else { hex(axis_col) }, 2.0);
            },
            _ => {}
        }
    }
    // rams: the rig's cylinders stand between two parts' pins (green = base, red = end)
    if show.rams {
        let origin = |n: &str| cx.objs.iter().find(|o| o.name == n).map(|o| o.origin);
        for r in cx.rig["cylinder"].as_array().into_iter().flatten() {
            let (Some(b), Some(e)) = (r["base"].as_str().and_then(origin), r["end"].as_str().and_then(origin)) else { continue };
            pen.line(b, e, hex(0xffe14d), 2.5);
            pen.dot(b, 0.07, hex(0x4dff88));
            pen.dot(e, 0.07, hex(0xff4d4d));
        }
    }
    // the track pair stands under the root: a row of stations each side, about z = 0
    for t in item["track_pair"].as_array().into_iter().flatten().filter(|_| show.wheels) {
        let n = t["stations"].as_f64().unwrap_or(2.0).round().max(2.0) as usize;
        let (sp, r, y, x, w) = (t["spacing"].as_f64().unwrap_or(0.5) as f32, t["radius"].as_f64().unwrap_or(0.3) as f32, t["axle_y"].as_f64().unwrap_or(0.4) as f32, t["x"].as_f64().unwrap_or(1.0) as f32, t["width"].as_f64().unwrap_or(0.5) as f32);
        let c = hex(0x56d4dd);
        for sx in [1.0f32, -1.0] {
            for i in 0..n { pen.wheel([sx * x, y, (i as f32 - (n as f32 - 1.0) / 2.0) * sp], r, w, c); }
            let (z0, z1) = (-((n as f32 - 1.0) / 2.0) * sp - r, ((n as f32 - 1.0) / 2.0) * sp + r);
            pen.line([sx * x, y - r, z0], [sx * x, y - r, z1], alpha(c, 200), 1.0);
        }
    }
    // wheels: a mirrored pair on each axle
    let wh = &item["wheels"];
    let (wr, ww) = (wh["radius"].as_f64().unwrap_or(0.5) as f32, wh["width"].as_f64().unwrap_or(0.3) as f32);
    for a in item["axle"].as_array().into_iter().flatten().filter(|_| show.wheels) {
        let tr = a["track"].as_f64().unwrap_or(2.0) as f32 / 2.0;
        for sx in [1.0f32, -1.0] { pen.wheel([sx * tr, a["y"].as_f64().unwrap_or(0.5) as f32, a["z"].as_f64().unwrap_or(0.0) as f32], wr, ww, hex(0x4fb89a)); }
    }
    for (i, s) in item["seat"].as_array().into_iter().flatten().enumerate().filter(|_| show.points) { if let Some(e) = v3(&s["eye"]) { pen.dot(e, 0.16, if cx.is("seat", i) { white } else { hex(0xffe066) }); } }
    for (i, h) in item["hitch"].as_array().into_iter().flatten().enumerate().filter(|_| show.points) { if let Some(e) = v3(&h["at"]) { pen.dot(e, 0.13, if cx.is("hitch", i) { white } else { hex(0x66e0a3) }); } }
    // tow points
    for (i, r) in item["recovery"].as_array().into_iter().flatten().enumerate().filter(|_| show.tow) {
        if let Some(at) = v3(&r["at"]) { pen.eye(at, r["side"].as_str().unwrap_or("front"), v3(&r["through"]).unwrap_or([0.0, 1.0, 0.0]), r["drawn"] != false, if cx.is("recovery", i) { white } else { hex(TOW_COLOR) }); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn close(a: V3, b: V3) -> bool { (0..3).all(|i| (a[i] - b[i]).abs() < 1e-5) }

    /// A turn about z carries x to y; the order of the three turns is three.js's (Rx Ry Rz applied to the vector).
    #[test]
    fn rotation_order_matches_three_js() {
        assert!(close(rot_xyz([1.0, 0.0, 0.0], [0.0, 0.0, 90.0]), [0.0, 1.0, 0.0]));
        assert!(close(rot_xyz([0.0, 1.0, 0.0], [90.0, 0.0, 0.0]), [0.0, 0.0, 1.0]));
        // the order itself: z is turned about z first (no change), then about x (to -y); the reverse order would end on +x
        assert!(close(rot_xyz([0.0, 0.0, 1.0], [90.0, 0.0, 90.0]), [0.0, -1.0, 0.0]));
    }

    #[test]
    fn model_axes_and_offset() {
        assert!(Xf::from_item(&json!({"model": {"file": "a.mesh"}})).is_none(), "defaults draw as they are");
        assert!(Xf::from_item(&json!({"model": {"axes": ["left", "up", "forward"], "offset": [0, 0, 0]}})).is_none());
        let t = Xf::from_item(&json!({"model": {"offset": [1.0, 2.0, 3.0]}})).unwrap();
        assert!(close(t.point([1.0, 1.0, 1.0]), [2.0, 3.0, 4.0]));
        let t = Xf::from_item(&json!({"model": {"axes": ["right", "up", "back"]}})).unwrap();
        assert!(close(t.point([0.0, 0.0, 1.0]), [0.0, 0.0, -1.0]));
        assert!(close(t.point([1.0, 0.0, 0.0]), [-1.0, 0.0, 0.0]));
        assert!(!t.mirrors(), "two flips make a turn, not a mirror");
        assert!(Xf::from_item(&json!({"model": {"axes": ["right", "up", "forward"]}})).unwrap().mirrors());
        assert!(Xf::from_item(&json!({"model": {"axes": ["left", "up", "sideways"]}})).is_none());
    }

    /// A right-handed turn: x about z by 90 degrees is y; about y by 90 degrees, z goes to x.
    #[test]
    fn turning_about_an_axis_is_right_handed() {
        assert!(close(rot_about([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0), [0.0, 1.0, 0.0]));
        assert!(close(rot_about([0.0, 0.0, 1.0], [0.0, 1.0, 0.0], 90.0), [1.0, 0.0, 0.0]));
        assert!(close(rot_about([0.3, 0.4, 0.5], [0.0, 1.0, 0.0], 360.0), [0.3, 0.4, 0.5]));
        // the arc's starting direction is at right angles to the axis, whichever axis it is
        for ax in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.6, 0.0, 0.8]] { assert!(dot(perp_to(ax), norm(ax)).abs() < 1e-5); }
    }

    #[test]
    fn markers_cover_tow_points_seats_hitches_and_joints_and_pick_the_nearest() {
        let item = json!({"recovery": [{"at": [0, 1, 2]}], "seat": [{"eye": [0, 2, 0]}], "hitch": [{"at": [0, 1, -2]}], "joint": [{"at": [1, 1, 1]}, {"name": "no at"}]});
        let ms = markers(&item, &Show::default());
        assert_eq!(ms.len(), 4);
        assert_eq!(ms[0], Marker { table: "recovery", index: 0, at: [0.0, 1.0, 2.0] });
        let mut off = Show::default(); off.tow = false; off.points = false; off.joints = false;
        assert!(markers(&item, &off).is_empty(), "switched off, nothing can be clicked");
        // screen picking: the point under the cursor wins, nothing beyond reach does
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 500.0));
        let mut cam = Camera::new(); cam.frame([[-3.0, 0.0, -3.0], [3.0, 3.0, 3.0]], 1.6);
        let target = ms[0].clone();
        let s = cam.project(target.at, rect).unwrap();
        assert_eq!(marker_at(&ms, &cam, rect, s + egui::vec2(3.0, 2.0), 14.0), Some(target));
        assert!(marker_at(&ms, &cam, rect, Pos2::new(2.0, 2.0), 14.0).is_none());
    }

    /// Everything draws for the real backhoe item (and its rig) and for an empty one without panicking, with each switch on and off.
    #[test]
    fn overlays_draw_a_real_item() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let Some(ex) = ["../../Ref/official/examples/backhoe", "../../../../../Ref/official/examples/backhoe"].iter().map(|r| dir.join(r)).find(|p| p.join("mod.toml").exists()) else { return };
        let mut st = crate::new_state();
        crate::server::open_initial(&mut st, ex.to_str().unwrap()).unwrap();
        let sc = Scene::build(&st.scene, &st.geom, 1);
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 500.0));
        let mut cam = Camera::new();
        cam.frame([[-2.0, 0.0, -3.0], [2.0, 3.0, 3.0]], 1.6);
        let mut none = Show::default(); none.boxes = false; none.joints = false; none.rams = false; none.wheels = false; none.points = false; none.tow = false; none.grid = false;
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| {
            let p = ui.painter().clone();
            let cx = Cx { rig: &st.rig, objs: &sc.objects, hl: Some(("joint", 0)) };
            draw(&p, &cam, rect, &st.project["item"], &Show::default(), &cx);
            draw(&p, &cam, rect, &st.project["item"], &none, &cx);
            draw(&p, &cam, rect, &json!({}), &Show::default(), &Cx { rig: &Value::Null, objs: &[], hl: None });
            // odd rows: a joint with no limits, a gimbal axis set by script, a tow point with nothing else
            draw(&p, &cam, rect, &json!({"joint": [{"kind": "hinge", "at": [0, 1, 0]}, {"kind": "gimbal", "at": [0, 1, 0], "axes": [{"axis": [0, 1, 0], "set": true}, {"axis": [1, 0, 0], "min_deg": -10, "max_deg": 10, "name": "a"}]}], "recovery": [{"at": [0, 1, 0]}]}), &Show::default(), &Cx { rig: &Value::Null, objs: &[], hl: None });
        });
        out.textures_delta.clear();
        assert!(st.project["item"]["body"].as_array().map_or(false, |a| !a.is_empty()));
    }
}
