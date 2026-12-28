//! What the item's rows look like in the view, drawn over the model with the painter: body shapes (one colour a body), centres of mass,
//! joints and their travel, rams (the rig's cylinder pins), the seat's eye, the hitch pin, tow points, track pairs and wheels.
//! Everything stands in the item's frame (all bodies at rest). The row selected in a form is drawn white.
use super::theme::hex;
use super::viewport::*;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use super::pose::{self, Mat, IDENT};
use serde_json::Value;
use std::collections::HashMap;

pub const BODY_COLORS: [u32; 11] = [0x6fcf8f, 0x5aa7ff, 0xf2a33a, 0xc678dd, 0xff6b6b, 0x56d4dd, 0xd0d05a, 0xff8fb1, 0xaaaaaa, 0x88ddaa, 0xddaa88];
const RAM_COLOR: u32 = 0x2fd3a0; // a joint a ram drives
const FREE_COLOR: u32 = 0xc678dd; // a joint that swings free between its stops
const TOW_COLOR: u32 = 0xff9f43;

pub fn v3(x: &Value) -> Option<V3> { let a = x.as_array()?; if a.len() != 3 { return None; } Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32, a[2].as_f64()? as f32]) }
pub fn alpha(c: Color32, a: u8) -> Color32 { Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a) }

pub use crate::claw::{rot_about, rot_xyz};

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
pub struct Show { pub boxes: bool, pub joints: bool, pub rams: bool, pub wheels: bool, pub points: bool, pub hitch: bool, pub tow: bool, pub grid: bool, /// The model's hoses (their own switch: they used to hide with the rams).
    pub hoses: bool,
    /// A claw's catch: each jaw's pin, belly and tip, and the basket between the jaws.
    pub catch: bool,
    /// The wheeled crusher's rows: intake, shaker and jaw boxes, a container's mouth.
    pub rows: bool,
    /// The interaction points (`[[panel]]`): where a player on foot works controls, with their reach.
    pub panels: bool,
    /// The machine's mass: each body's centre of mass, sized by its kilograms, and the whole machine's.
    pub mass: bool,
    /// The `[[plane]]` squares (an excavator's boom, stick and bucket stay in them), with their handles and pivots: their own switch, apart from the joints.
    pub planes: bool }
impl Default for Show { fn default() -> Self { Show { boxes: true, joints: true, rams: true, wheels: true, points: true, hitch: true, tow: true, grid: true, hoses: true, catch: true, rows: true, panels: true, mass: false, planes: true } } }

/// What the drawing needs beside the item: the rig file (cylinders), the scene's parts (their origins are the cylinders' pins) and the row
/// the user has selected in a form, drawn white.
pub struct Cx<'a> { pub susp: &'a HashMap<String, f64>, pub rig: &'a Value, pub objs: &'a [Obj], pub hl: Option<(&'a str, usize)>, pub hot_handle: Option<usize>, pub bodies: &'a HashMap<String, Mat>, pub posed: bool, /// Each part's matrix as the pose leaves it (empty at rest): a point given in a part's frame turns with it.
    pub mats: &'a [Mat],
    /// The parts as modelled: their origins at rest, which a point given in a part's frame (a hose fitting, a lamp, a wiper pivot) is added to before the part's matrix carries it.
    pub rest: &'a [Obj] }
impl Cx<'_> {
    fn is(&self, table: &str, i: usize) -> bool { self.hl == Some((table, i)) }
    /// A part's origin as modelled: `objs` holds the posed ones when the machine is posed, and the part's matrix is applied to what is built from this one.
    pub fn rest_origin(&self, i: usize) -> V3 { if self.rest.len() == self.objs.len() { self.rest[i].origin } else { self.objs[i].origin } }
    /// A point given in a part's frame (a hose fitting's offset), where the pose puts it.
    pub fn place(&self, name: &str, off: V3) -> Option<V3> { let i = self.objs.iter().position(|o| o.name == name)?; let p = add(self.rest_origin(i), self.objs[i].to_item(off)); Some(self.mats.get(i).map_or(p, |m| pose::point(m, p))) }
}

/// A point in the view the user can click to select its row.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker { pub table: &'static str, pub index: usize, pub at: V3 }

pub fn markers(item: &Value, show: &Show) -> Vec<Marker> {
    let mut out = vec![];
    if show.tow { for (i, r) in item["recovery"].as_array().into_iter().flatten().enumerate() { if let Some(at) = v3(&r["at"]) { out.push(Marker { table: "recovery", index: i, at }); } } }
    if show.points {
        for (i, s) in item["seat"].as_array().into_iter().flatten().enumerate() { if let Some(at) = v3(&s["eye"]) { out.push(Marker { table: "seat", index: i, at }); } }
    }
    if show.hitch {
        for (i, h) in item["hitch"].as_array().into_iter().flatten().enumerate() { if let Some(at) = v3(&h["at"]) { out.push(Marker { table: "hitch", index: i, at }); } }
    }
    if show.panels { for (i, p) in item["panel"].as_array().into_iter().flatten().enumerate() { if let Some(at) = v3(&p["at"]) { out.push(Marker { table: "panel", index: i, at }); } } }
    if show.planes { for (i, p) in item["plane"].as_array().into_iter().flatten().enumerate() { if let Some(at) = v3(&p["at"]) { out.push(Marker { table: "plane", index: i, at }); } } }
    if show.joints { for (i, j) in item["joint"].as_array().into_iter().flatten().enumerate() { if let Some(at) = v3(&j["at"]) { out.push(Marker { table: "joint", index: i, at }); } } }
    out
}

/// The marker nearest a screen point, within `reach` pixels.
/// The body whose frame a row of `table` stands in (as it is drawn): a joint's and a plane's parent, a container's, seat's, hitch's or tow point's body. None for a table with no frame of its own.
pub fn owner_body(item: &Value, table: &str, index: usize) -> Option<String> {
    let first = item["body"][0]["name"].as_str().unwrap_or("");
    let row = &item[table][index];
    let name = match table {
        "joint" | "plane" => row["parent"].as_str()?,
        "seat" | "hitch" | "recovery" | "container" | "panel" | "intake" | "shaker" | "jaw" | "belt" => row["body"].as_str().unwrap_or(first),
        _ => return None,
    };
    Some(name.to_string())
}

/// The marker nearest a screen point when the machine is posed: each marker is seen in the frame of its owner body, where the pose has put it.
pub fn marker_at_posed(ms: &[Marker], item: &Value, bodies: &HashMap<String, Mat>, cam: &Camera, rect: Rect, pt: Pos2, reach: f32) -> Option<Marker> {
    ms.iter().filter_map(|m| {
        // a row with no frame of its own (a lamp, a key fob) is not picked while posed: where the pose puts it is not worked out
        let frame = owner_body(item, m.table, m.index).and_then(|b| bodies.get(&b).copied());
        if owner_body(item, m.table, m.index).is_none() { return None; }
        let s = cam.in_frame(frame).project(m.at, rect)?;
        let d = s.distance(pt); (d <= reach).then(|| (d, m.clone()))
    }).min_by(|a, b| a.0.partial_cmp(&b.0).unwrap()).map(|x| x.1)
}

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
    let pen = Pen { p, cam, rect, xf: std::cell::Cell::new(IDENT) };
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

/// The polyline a hinge's travel sweeps (radius `r`, from `lo` to `hi` degrees about `ax` through `at`).
pub fn hinge_arc(at: V3, ax: V3, lo: f64, hi: f64, r: f32) -> Vec<V3> {
    let u = perp_to(ax);
    let n = ((hi - lo).abs() / 4.0).ceil().max(2.0);
    (0..=n as usize).map(|k| add(at, rot_about(mul(u, r), ax, (lo + (hi - lo) * k as f64 / n) as f32))).collect()
}

/// The travel a joint shows, as polylines: a hinge's arc, a slider's line, a gimbal axis's arc each.
pub fn travel_polys(j: &Value) -> Vec<Vec<V3>> {
    let Some(at) = v3(&j["at"]) else { return vec![] };
    match j["kind"].as_str().unwrap_or("") {
        "hinge" => match (v3(&j["axis"]), j["min_deg"].as_f64(), j["max_deg"].as_f64()) { (Some(ax), Some(lo), Some(hi)) => vec![hinge_arc(at, ax, lo, hi, 0.75)], _ => vec![] },
        "slider" => match (v3(&j["axis"]), j["min"].as_f64(), j["max"].as_f64()) { (Some(ax), Some(lo), Some(hi)) => { let a = norm(ax); vec![vec![add(at, mul(a, lo as f32)), add(at, mul(a, hi as f32))]] } _ => vec![] },
        "gimbal" | "articulation" => j["axes"].as_array().into_iter().flatten().enumerate().filter(|(_, a)| a["set"] != true).filter_map(|(i, a)| Some(hinge_arc(at, v3(&a["axis"])?, a["min_deg"].as_f64()?, a["max_deg"].as_f64()?, 0.45 + 0.14 * i as f32))).collect(),
        _ => vec![],
    }
}

/// Which joint a form row stands for: a joint is itself; a ram (or a steering row, a roll spring) is the joint it moves.
pub fn joint_of(item: &Value, table: &str, idx: usize) -> Option<usize> {
    let name = match table {
        "joint" => return (idx < item["joint"].as_array().map_or(0, |a| a.len())).then_some(idx),
        "ram" | "steer" | "roll_spring" => item[table][idx]["joint"].as_str()?.split('.').next()?.to_string(),
        _ => return None,
    };
    item["joint"].as_array()?.iter().position(|j| j["name"] == name.as_str())
}

/// The joint whose travel is under a screen point, if any.
pub fn arc_hit(item: &Value, cam: &Camera, rect: Rect, pt: Pos2, reach: f32) -> Option<usize> { arc_hit_posed(item, None, cam, rect, pt, reach) }

/// `arc_hit` with the machine posed: each joint's arc stands in its parent body's frame, where the pose has carried it.
pub fn arc_hit_posed(item: &Value, bodies: Option<&HashMap<String, Mat>>, cam: &Camera, rect: Rect, pt: Pos2, reach: f32) -> Option<usize> {
    item["joint"].as_array()?.iter().enumerate().filter_map(|(ji, j)| {
        let cam = &cam.in_frame(bodies.and_then(|b| b.get(j["parent"].as_str().unwrap_or("")).copied()));
        let d = travel_polys(j).iter().filter_map(|pl| {
            let pts: Vec<Pos2> = pl.iter().filter_map(|p| cam.project(*p, rect)).collect();
            pts.windows(2).map(|w| { let (a, b) = (w[0], w[1]); let ab = b - a; let t = (((pt - a).x * ab.x + (pt - a).y * ab.y) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0); (a + ab * t).distance(pt) }).reduce(f32::min)
        }).reduce(f32::min)?;
        (d <= reach).then_some((d, ji))
    }).min_by(|a, b| a.0.partial_cmp(&b.0).unwrap()).map(|x| x.1)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HKind { Min, Max, Axis, Normal, Crown, Rise }

/// A grab point on the selected joint: one end of its travel, or the tip of its axis.
#[derive(Clone, Debug)]
pub struct Handle { pub joint: usize, pub kind: HKind, pub pos: V3, pub label: String, pub ax: Option<usize> }

/// A hopper container's two heights over the rails: how high the load may heap (`crown`) and where its weight acts (`load_rise`). `Handle::joint` holds the container's index.
/// The height of the rails of the hopper a container sits over.
/// The hopper a container carries over: its own `hopper` table, or the hopper shape of its body.
pub fn container_hopper<'a>(item: &'a Value, ci: usize) -> Option<&'a serde_json::Map<String, Value>> {
    let c = &item["container"][ci];
    if let Some(h) = c["hopper"].as_object() { return Some(h); }
    let body = item["body"].as_array().and_then(|a| a.iter().find(|b| b["name"] == c["body"]))?;
    body["shape"].as_array()?.iter().find_map(|s| s["hopper"].as_object())
}
pub fn container_rail_y(item: &Value, ci: usize) -> Option<f32> { container_hopper(item, ci)?.get("rail_y")?.as_f64().map(|v| v as f32) }

pub fn container_handles(item: &Value, ci: usize) -> Vec<Handle> {
    let c = &item["container"][ci];
    let Some(h) = container_hopper(item, ci) else { return vec![] };
    let g = |k: &str| h.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let (ry, fz, lz) = (g("rail_y"), g("front_z"), g("lip_z"));
    let (crown, rise) = (c["crown"].as_f64().unwrap_or(0.0) as f32, c["load_rise"].as_f64().unwrap_or(0.0) as f32);
    vec![Handle { joint: ci, kind: HKind::Crown, pos: [0.0, ry + crown, lz], label: format!("crown {} m", fmt_num(crown as f64)), ax: None },
         Handle { joint: ci, kind: HKind::Rise, pos: [0.0, ry + rise, (fz + lz) / 2.0], label: format!("load point {} m", fmt_num(rise as f64)), ax: None }]
}

/// The grab point on a plane's normal (`Handle::joint` holds the plane's index): drag it to turn the plane square to x, y or z.
pub fn plane_handles(item: &Value, pi: usize) -> Vec<Handle> {
    let p = &item["plane"][pi];
    let (Some(at), Some(n)) = (v3(&p["at"]), v3(&p["normal"])) else { return vec![] };
    if dot(n, n) < 1e-9 { return vec![]; }
    let n = norm(n);
    vec![Handle { joint: pi, kind: HKind::Normal, pos: add(at, mul(n, 0.62)), label: format!("normal {}", axis_name(n)), ax: None }]
}

pub fn joint_handles(item: &Value, ji: usize) -> Vec<Handle> {
    let j = &item["joint"][ji];
    // a gimbal or articulation turns about several axes: each unscripted one with stops has its two ends
    if matches!(j["kind"].as_str(), Some("gimbal") | Some("articulation")) {
        let Some(at) = v3(&j["at"]) else { return vec![] };
        let mut hs = vec![];
        for (ai, a) in j["axes"].as_array().into_iter().flatten().enumerate() {
            let (Some(ax), Some(lo), Some(hi)) = (v3(&a["axis"]), a["min_deg"].as_f64(), a["max_deg"].as_f64()) else { continue };
            if a["set"] == true || (lo == 0.0 && hi == 0.0) { continue; }
            let (u, nm) = (perp_to(ax), a["name"].as_str().unwrap_or(""));
            hs.push(Handle { joint: ji, kind: HKind::Min, pos: add(at, rot_about(mul(u, 0.75), ax, lo as f32)), label: format!("{} min {}°", nm, fmt_num(lo)), ax: Some(ai) });
            hs.push(Handle { joint: ji, kind: HKind::Max, pos: add(at, rot_about(mul(u, 0.75), ax, hi as f32)), label: format!("{} max {}°", nm, fmt_num(hi)), ax: Some(ai) });
        }
        return hs;
    }
    let (Some(at), Some(ax)) = (v3(&j["at"]), v3(&j["axis"])) else { return vec![] };
    let a = norm(ax);
    let mut hs = vec![Handle { joint: ji, kind: HKind::Axis, pos: add(at, mul(a, 0.62)), label: format!("axis {}", axis_name(a)), ax: None }];
    match j["kind"].as_str().unwrap_or("") {
        "hinge" if j["turns"] != true => if let (Some(lo), Some(hi)) = (j["min_deg"].as_f64(), j["max_deg"].as_f64()) {
            let u = perp_to(ax);
            hs.push(Handle { joint: ji, kind: HKind::Min, pos: add(at, rot_about(mul(u, 0.75), ax, lo as f32)), label: format!("min {}°", fmt_num(lo)), ax: None });
            hs.push(Handle { joint: ji, kind: HKind::Max, pos: add(at, rot_about(mul(u, 0.75), ax, hi as f32)), label: format!("max {}°", fmt_num(hi)), ax: None });
        },
        "slider" => if let (Some(lo), Some(hi)) = (j["min"].as_f64(), j["max"].as_f64()) {
            hs.push(Handle { joint: ji, kind: HKind::Min, pos: add(at, mul(a, lo as f32)), label: format!("min {} m", fmt_num(lo)), ax: None });
            hs.push(Handle { joint: ji, kind: HKind::Max, pos: add(at, mul(a, hi as f32)), label: format!("max {} m", fmt_num(hi)), ax: None });
        },
        _ => {}
    }
    hs
}

fn fmt_num(v: f64) -> String { if (v - v.round()).abs() < 1e-9 { format!("{}", v as i64) } else { format!("{:.2}", v) } }
fn axis_name(a: V3) -> String { let i = (0..3).max_by(|x, y| a[*x].abs().partial_cmp(&a[*y].abs()).unwrap()).unwrap_or(0); format!("{}{}", if a[i] < 0.0 { "-" } else { "+" }, ["x", "y", "z"][i]) }

pub fn handle_at(hs: &[Handle], cam: &Camera, rect: Rect, pt: Pos2, reach: f32) -> Option<usize> {
    hs.iter().enumerate().filter_map(|(i, h)| { let s = cam.project(h.pos, rect)?; let d = s.distance(pt); (d <= reach).then_some((d, i)) }).min_by(|a, b| a.0.partial_cmp(&b.0).unwrap()).map(|x| x.1)
}

pub fn draw_handles(p: &egui::Painter, cam: &Camera, rect: Rect, hs: &[Handle], hot: Option<usize>) {
    for (i, h) in hs.iter().enumerate() {
        let Some(s) = cam.project(h.pos, rect) else { continue };
        let c = match h.kind { HKind::Min => hex(0x6fa8ff), HKind::Max => hex(0xff8a4d), HKind::Axis => hex(0xff9a3c), HKind::Normal => hex(0x4fd1c5), HKind::Crown | HKind::Rise => hex(0xffa63c) };
        let r = if hot == Some(i) { 7.0 } else { 5.5 };
        let sq = Rect::from_center_size(s, egui::vec2(r * 2.0, r * 2.0));
        p.rect_filled(sq, 2.0, c);
        p.rect_stroke(sq, 2.0, Stroke::new(1.5, Color32::WHITE), egui::StrokeKind::Outside);
        let g = p.layout_no_wrap(h.label.clone(), egui::FontId::proportional(11.0), Color32::WHITE);
        let at = s + egui::vec2(10.0, -7.0 - g.size().y / 2.0);
        p.rect_filled(Rect::from_min_size(at - egui::vec2(3.0, 1.0), g.size() + egui::vec2(6.0, 2.0)), 3.0, Color32::from_black_alpha(170));
        p.galley(at, g, Color32::WHITE);
    }
}

/// The angle (degrees) the pointer's ray points to in the plane a hinge turns in: 0 is the arc's start direction, positive is right-handed about the axis.
pub fn hinge_angle_at(cam: &Camera, rect: Rect, pt: Pos2, at: V3, ax: V3) -> Option<f32> {
    let (o, d) = cam.ray(pt, rect);
    let n = norm(ax);
    let den = dot(d, n);
    if den.abs() < 1e-4 { return None; }
    let t = dot(sub(at, o), n) / den;
    let v = sub(add(o, mul(d, t)), at);
    let u = perp_to(ax);
    let w = cross(n, u);
    Some(dot(v, w).atan2(dot(v, u)).to_degrees())
}

/// Of the six directions +-x, +-y, +-z, the one the pointer points along from the pivot on the screen (a joint's axis must be exactly one of them).
pub fn snap_axis(cam: &Camera, rect: Rect, at: V3, pt: Pos2) -> Option<V3> {
    let c = cam.project(at, rect)?;
    let want = pt - c;
    if want.length() < 4.0 { return None; }
    let want = want.normalized();
    let mut best: Option<(f32, V3)> = None;
    for a in AXES { for s in [1.0f32, -1.0] {
        let dir = mul(a, s);
        let Some(p) = cam.project(add(at, dir), rect) else { continue };
        let sd = p - c;
        if sd.length() < 1.0 { continue; } // pointing at or away from the camera: no direction on screen
        let score = sd.normalized().x * want.x + sd.normalized().y * want.y;
        if best.map_or(true, |b| score > b.0) { best = Some((score, dir)); }
    } }
    best.map(|b| b.1)
}

/// A hydraulic ram as the rig describes it: the barrel part pinned at `b`, the rod part pinned at `e`, and how far each reaches toward the other.
#[derive(Clone, Debug, PartialEq)]
pub struct RamGeom { pub barrel: String, pub rod: String, pub b: V3, pub e: V3, pub blen: f32, pub rlen: f32 }

/// Every ram of the rig file: `[[pinned_ram]]` rows (barrel and rod parts, each pinned at its own origin, looking at the other's) and `[[cylinder]]`
/// rows (`base` and `end` parts are the pins, `barrel` and `shaft` the parts drawn between them, `barrel_length_m` how long the barrel is).
pub fn ram_geometry(rig: &Value, objs: &[Obj]) -> Vec<RamGeom> {
    let find = |n: &str| objs.iter().find(|o| o.name == n);
    let mut out = vec![];
    let mut push = |barrel: &str, rod: &str, pb: Option<&Obj>, pe: Option<&Obj>, bpart: Option<&Obj>, rpart: Option<&Obj>, blen_fixed: Option<f32>| {
        let (Some(pb), Some(pe)) = (pb, pe) else { return };
        let dist = dot(sub(pe.origin, pb.origin), sub(pe.origin, pb.origin)).sqrt();
        if dist < 1e-5 { return; }
        let blen = blen_fixed.or(bpart.map(|o| o.len)).filter(|l| *l > 1e-4).unwrap_or(dist * 0.5).min(dist);
        let rlen = rpart.map(|o| o.len).filter(|l| *l > 1e-4).unwrap_or((dist - blen).max(dist * 0.4)).min(dist);
        out.push(RamGeom { barrel: barrel.into(), rod: rod.into(), b: pb.origin, e: pe.origin, blen, rlen });
    };
    for r in rig["pinned_ram"].as_array().into_iter().flatten() {
        let (b, d) = (r["barrel"].as_str().unwrap_or(""), r["rod"].as_str().unwrap_or(""));
        // with `rod_on` the rod's pin rides that part (a jaw's pin), not the rod part's own origin
        let pin = r["rod_on"].as_str().filter(|n| *n != b && *n != d).and_then(|n| find(n)).or(find(d));
        push(b, d, find(b), pin, find(b), find(d), None);
    }
    for r in rig["cylinder"].as_array().into_iter().flatten() {
        let (base, end) = (r["base"].as_str().unwrap_or(""), r["end"].as_str().unwrap_or(""));
        let (b, s) = (r["barrel"].as_str().unwrap_or(base), r["shaft"].as_str().unwrap_or(end));
        push(base, end, find(base), find(end), find(b), find(s), r["barrel_length_m"].as_f64().map(|v| v as f32));
    }
    out
}

/// The part pins of every ram (name, place): what a click in the view can pick.
pub fn ram_pins(rig: &Value, objs: &[Obj]) -> Vec<(String, V3)> {
    ram_geometry(rig, objs).into_iter().flat_map(|g| [(g.barrel, g.b), (g.rod, g.e)]).collect()
}

pub struct Pen<'a> { p: &'a egui::Painter, cam: &'a Camera, rect: Rect, xf: std::cell::Cell<Mat> }
impl Pen<'_> {
    /// A point as the current pose places it (the pen carries one transform at a time: a body's).
    fn tp(&self, p: V3) -> V3 { let m = self.xf.get(); if pose::is_identity(&m) { p } else { pose::point(&m, p) } }
    /// An arrowhead at `to`, pointing from `from` (drawn in screen space, a fixed size).
    fn arrow(&self, from: V3, to: V3, c: Color32) {
        let (from, to) = (self.tp(from), self.tp(to));
        let (Some(a), Some(b)) = (self.cam.project(from, self.rect), self.cam.project(to, self.rect)) else { return };
        let d = (b - a).normalized();
        if !d.x.is_finite() { return; }
        let n = egui::vec2(-d.y, d.x);
        self.p.add(egui::Shape::convex_polygon(vec![b + d * 3.0, b - d * 9.0 + n * 5.0, b - d * 9.0 - n * 5.0], c, Stroke::NONE));
    }
    fn label(&self, at: V3, text: &str, c: Color32, off: egui::Vec2) {
        let at = self.tp(at);
        if let Some(s) = self.cam.project(at, self.rect) { self.p.text(s + off, egui::Align2::LEFT_BOTTOM, text, egui::FontId::proportional(10.5), c); }
    }
    fn line(&self, a: V3, b: V3, c: Color32, w: f32) { let (a, b) = (self.tp(a), self.tp(b)); if let (Some(x), Some(y)) = (self.cam.project(a, self.rect), self.cam.project(b, self.rect)) { self.p.line_segment([x, y], Stroke::new(w, c)); } }
    fn poly(&self, pts: &[V3], c: Color32, w: f32) { for k in 0..pts.len().saturating_sub(1) { self.line(pts[k], pts[k + 1], c, w); } }
    /// Pixels a metre covers at the depth of `p`.
    fn px_per_m(&self, p: V3) -> f32 {
        let (f, _, _) = self.cam.basis();
        let depth = dot(sub(p, self.cam.eye()), f).max(0.05);
        (self.rect.height() * 0.5) / (depth * (0.7854f32 / 2.0).tan())
    }
    fn dot(&self, at: V3, r_m: f32, c: Color32) {
        let at = self.tp(at);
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

/// A wiper's sweep as 25 points: the part turns about its own origin, about the line to its `_axis` part (the +z axis without one), from half the sweep
/// one side of its rest direction to half the other. `pose` is the part's matrix when the machine is posed: it carries the whole arc, so a wiper on a
/// slewing cab swings with the cab. None when the part has no direction to sweep along.
pub fn wiper_arc(o: &Obj, axis_obj: Option<&Obj>, sweep_deg: f64, pose: Option<&Mat>) -> Option<Vec<V3>> {
    let axis = axis_obj.map(|x| norm(sub(x.origin, o.origin))).filter(|a| a.iter().all(|c| c.is_finite())).unwrap_or([0.0, 0.0, 1.0]);
    let len = if o.count > 0 { (0..3).map(|i| o.bbox[1][i] - o.bbox[0][i]).fold(0.0f32, f32::max) } else { 0.4 }.max(0.1);
    let c = [0, 1, 2].map(|i| (o.bbox[0][i] + o.bbox[1][i]) / 2.0);
    let rest = sub(c, o.origin);
    let rest = norm(sub(rest, mul(axis, dot(rest, axis))));
    if !rest.iter().all(|v| v.is_finite()) { return None; }
    Some((0..=24).map(|k| { let p = add(o.origin, rot_about(mul(rest, len), axis, (-sweep_deg / 2.0 + sweep_deg * k as f64 / 24.0) as f32)); pose.map_or(p, |m| pose::point(m, p)) }).collect())
}

pub use crate::claw::{claw_jaws, ClawJaw};


/// The interaction points (`[[panel]]`): where a player on foot works some of the machine's controls. Each is a dot at its place, its reach as a ring on the
/// ground plane of its place, its `reach_up` as a line up and down, and its name and controls; the selected one is drawn white.
fn draw_panels(pen: &Pen, item: &Value, cx: &Cx) {
    let bm = |b: &str| cx.bodies.get(b).copied().unwrap_or(IDENT);
    let first = item["body"][0]["name"].as_str().unwrap_or("");
    for (i, p) in item["panel"].as_array().into_iter().flatten().enumerate() {
        let Some(at) = v3(&p["at"]) else { continue };
        pen.xf.set(bm(p["body"].as_str().unwrap_or(first)));
        let col = if cx.is("panel", i) { Color32::WHITE } else { hex(0x7aa2ff) };
        let r = p["reach"].as_f64().unwrap_or(1.5) as f32;
        let up = p["reach_up"].as_f64().unwrap_or(2.5) as f32;
        let ring: Vec<V3> = (0..=32).map(|k| { let a = k as f32 / 32.0 * std::f32::consts::TAU; [at[0] + r * a.cos(), at[1], at[2] + r * a.sin()] }).collect();
        pen.poly(&ring, alpha(col, 150), 1.2);
        pen.line([at[0], at[1] - up, at[2]], [at[0], at[1] + up, at[2]], alpha(col, 70), 1.0);
        for d in [[0.12, 0.0, 0.0], [0.0, 0.12, 0.0], [0.0, 0.0, 0.12]] { pen.line([at[0] - d[0], at[1] - d[1], at[2] - d[2]], [at[0] + d[0], at[1] + d[1], at[2] + d[2]], col, 2.0); }
        pen.dot(at, 0.06, col);
        pen.label(at, &format!("{}: {}", p["name"].as_str().unwrap_or("panel"), p["controls"].as_array().map_or(String::new(), |a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", "))), alpha(col, 230), egui::vec2(8.0, -4.0));
    }
}

/// Whether an item has any of the crusher's rows to draw.
pub fn has_rows(item: &Value) -> bool {
    ["intake", "shaker", "jaw"].iter().any(|t| item[*t].as_array().map_or(false, |a| !a.is_empty())) || item["container"].as_array().map_or(false, |a| a.iter().any(|c| c["mouth"].is_object()))
}

/// The wheeled crusher's rows, each drawn in its body's frame: a panel (a cross, its reach as a ring on the ground plane of its place), the boxes of an intake, a
/// shaker (and its `also` boxes) and a jaw's mouth, the dies of a jaw, and a container's mouth.
fn draw_rows(pen: &Pen, item: &Value, cx: &Cx) {
    let bm = |b: &str| cx.bodies.get(b).copied().unwrap_or(IDENT);
    let first = item["body"][0]["name"].as_str().unwrap_or("");
    let boxes = |t: &str, col: u32, label: &str, pen: &Pen| {
        for (i, r) in item[t].as_array().into_iter().flatten().enumerate() {
            let (Some(at), Some(half)) = (v3(&r["at"]), v3(&r["half"])) else { continue };
            pen.xf.set(bm(r["body"].as_str().unwrap_or(first)));
            let c = if cx.is(t, i) { Color32::WHITE } else { hex(col) };
            pen.box_(at, half, None, alpha(c, 220), 1.2);
            for a in r["also"].as_array().into_iter().flatten() { if let (Some(a_at), Some(a_half)) = (v3(&a["at"]), v3(&a["half"])) { pen.box_(a_at, a_half, None, alpha(c, 140), 1.0); } }
            pen.label(at, &format!("{} {}", label, r["name"].as_str().unwrap_or("")), alpha(c, 230), egui::vec2(6.0, -4.0));
        }
    };
    boxes("intake", 0xc08a4f, "intake", pen);
    boxes("shaker", 0xd9a05b, "shaker", pen);
    // a jaw: its mouth opening and the faces of its dies from the chamber's top to its foot
    for (i, j) in item["jaw"].as_array().into_iter().flatten().enumerate() {
        let Some(at) = v3(&j["at"]) else { continue };
        pen.xf.set(bm(j["body"].as_str().unwrap_or(first)));
        let c = if cx.is("jaw", i) { Color32::WHITE } else { hex(0xe0705a) };
        let h = j["half"].as_array().filter(|a| a.len() == 2).map(|a| (a[0].as_f64().unwrap_or(0.5) as f32, a[1].as_f64().unwrap_or(0.5) as f32)).unwrap_or((0.5, 0.5));
        pen.poly(&[[at[0] - h.0, at[1], at[2] - h.1], [at[0] + h.0, at[1], at[2] - h.1], [at[0] + h.0, at[1], at[2] + h.1], [at[0] - h.0, at[1], at[2] + h.1], [at[0] - h.0, at[1], at[2] - h.1]], alpha(c, 230), 1.4);
        let d = &j["draw"];
        for (a, b) in [("fixed_top", "fixed_foot"), ("swing_top", "swing_foot")] {
            if let (Some(t), Some(f)) = (yz(&d[a]), yz(&d[b])) { pen.line([at[0], t.0, t.1], [at[0], f.0, f.1], alpha(c, 200), 2.0); }
        }
        pen.label(at, &format!("jaw {}", j["name"].as_str().unwrap_or("")), alpha(c, 230), egui::vec2(6.0, -4.0));
    }
    // a container's mouth: the hole in its floor
    for (i, c) in item["container"].as_array().into_iter().flatten().enumerate() {
        let m = &c["mouth"];
        let (Some(at), Some(h)) = (v3(&m["at"]), m["half"].as_array().filter(|a| a.len() == 2).map(|a| (a[0].as_f64().unwrap_or(0.3) as f32, a[1].as_f64().unwrap_or(0.3) as f32))) else { continue };
        pen.xf.set(bm(c["body"].as_str().unwrap_or(first)));
        let col = if cx.is("container", i) { Color32::WHITE } else { hex(0x56d4dd) };
        pen.poly(&[[at[0] - h.0, at[1], at[2] - h.1], [at[0] + h.0, at[1], at[2] - h.1], [at[0] + h.0, at[1], at[2] + h.1], [at[0] - h.0, at[1], at[2] + h.1], [at[0] - h.0, at[1], at[2] - h.1]], alpha(col, 230), 1.4);
        pen.label(at, "mouth", alpha(col, 230), egui::vec2(6.0, -4.0));
    }
    // a belt: its loop's mid-line as the rig file gives it, its rollers (the drive support, the head pulley, marked) and the head pour direction
    for (i, b) in item["belt"].as_array().into_iter().flatten().enumerate() {
        let Some(sh) = b["loop"].as_str().and_then(|l| crate::beltloop::shape(cx.rig, l)) else { continue };
        pen.xf.set(bm(b["body"].as_str().unwrap_or(first)));
        let c = if cx.is("belt", i) { Color32::WHITE } else { hex(0x7bd88f) };
        pen.poly(&sh.line, alpha(c, 230), 1.6);
        for (kind, at, r) in &sh.supports {
            let col = if kind == "drive" { hex(0xffd23f) } else if kind == "plain" { hex(0xff8f5a) } else { alpha(c, 130) };
            let ring: Vec<V3> = (0..=16).map(|k| { let a = k as f32 / 16.0 * std::f32::consts::TAU; let (s, co) = (a.sin() * r, a.cos() * r); [at[0] + co * sh.az[0] + s * sh.ay[0], at[1] + co * sh.az[1] + s * sh.ay[1], at[2] + co * sh.az[2] + s * sh.ay[2]] }).collect();
            pen.poly(&ring, col, if kind == "drive" || kind == "plain" { 1.6 } else { 1.0 });
            if kind == "drive" { pen.label(*at, "head (drive)", col, egui::vec2(6.0, -4.0)); } else if kind == "plain" { pen.label(*at, "tail", col, egui::vec2(6.0, -4.0)); }
        }
        if let Some(p) = sh.line.first() { pen.label(*p, &format!("belt {}", b["name"].as_str().unwrap_or("")), alpha(c, 230), egui::vec2(6.0, -4.0)); }
    }
    pen.xf.set(IDENT);
}
/// A hopper's cross-sections, walls and lip: the body's hopper shape, or a container's own `hopper`.
fn draw_hopper(pen: &Pen, h: &serde_json::Map<String, Value>, col: Color32, w: f32) {
    let g = |k: &str| h.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let (fhw, rhw, fy, ky, ry, fz, cz, lz, rise) = (g("floor_half_width"), g("rail_half_width"), g("floor_y"), g("knee_y"), g("rail_y"), g("front_z"), g("chute_z"), g("lip_z"), g("lip_rise"));
    let lean = g("front_lean_deg").to_radians().tan() * (ry - fy);
    // the cross-section (floor, sloped sides, walls) at the headboard's foot and at the chute, joined along the length; the side profile on each wall
    let section = |z: f32| vec![[-fhw, fy, z], [fhw, fy, z], [rhw, ky, z], [rhw, ry, z], [-rhw, ry, z], [-rhw, ky, z], [-fhw, fy, z]];
    pen.poly(&section(fz), col, w); pen.poly(&section(cz), col, w);
    for k in 0..6 { let (a, b) = (section(fz)[k], section(cz)[k]); pen.line(a, b, alpha(col, 160), w); }
    for s in [-1.0f32, 1.0] { pen.poly(&[[s * rhw, ry, fz + lean], [s * rhw, ky, fz], [s * rhw, fy, fz], [s * rhw, fy, cz], [s * rhw, fy + rise, lz], [s * rhw, ry, lz]], col, w); }
    pen.line([-rhw, ry, fz + lean], [rhw, ry, fz + lean], alpha(col, 200), w);
    pen.line([-rhw, fy + rise, lz], [rhw, fy + rise, lz], alpha(col, 200), w);
}
fn yz(v: &Value) -> Option<(f32, f32)> { let a = v.as_array()?; if a.len() != 2 { return None; } Some((a[0].as_f64()? as f32, a[1].as_f64()? as f32)) }
/// A body's centre of mass in the item's frame: its `center_of_mass`, else the volume-weighted middle of its box shapes, else its origin.
pub fn body_com(b: &Value) -> V3 {
    if let Some(c) = v3(&b["center_of_mass"]) { return c; }
    let (mut vol, mut sum) = (0.0f32, [0.0f32; 3]);
    for sh in b["shape"].as_array().into_iter().flatten() {
        let (Some(h), at) = (v3(&sh["box"]), v3(&sh["at"]).unwrap_or([0.0; 3])) else { continue };
        let v = 8.0 * h[0] * h[1] * h[2];
        vol += v; for k in 0..3 { sum[k] += v * at[k]; }
    }
    if vol > 1e-9 { mul(sum, 1.0 / vol) } else { v3(&b["origin"]).unwrap_or([0.0; 3]) }
}
/// The machine's total mass of its bodies (a posed part has none) and where it acts, each body's centre taken where the pose puts it.
pub fn machine_mass(item: &Value, bodies: &HashMap<String, Mat>) -> Option<(f32, V3, Vec<(String, f32, V3)>)> {
    let (mut total, mut sum) = (0.0f32, [0.0f32; 3]);
    let mut each = vec![];
    for b in item["body"].as_array().into_iter().flatten() {
        let Some(m) = b["mass"].as_f64().map(|m| m as f32).filter(|m| *m > 0.0) else { continue };
        let name = b["name"].as_str().unwrap_or("").to_string();
        let c = pose::point(&bodies.get(&name).copied().unwrap_or(IDENT), body_com(b));
        total += m; for k in 0..3 { sum[k] += m * c[k]; }
        each.push((name, m, c));
    }
    if total <= 0.0 { None } else { Some((total, mul(sum, 1.0 / total), each)) }
}
fn draw_mass(pen: &Pen, item: &Value, cx: &Cx) {
    let Some((total, com, each)) = machine_mass(item, cx.bodies) else { return };
    pen.xf.set(IDENT);
    let big = each.iter().map(|e| e.1).fold(1.0f32, f32::max);
    for (name, m, c) in &each {
        pen.dot(*c, 0.05 + 0.12 * (m / big).sqrt(), alpha(hex(0xff4fa0), 150));
        pen.label(*c, &format!("{} {} kg", name, fmt_num(*m as f64)), alpha(hex(0xff4fa0), 200), egui::vec2(6.0, -4.0));
    }
    // the whole machine's: a cross dropped to the ground under it
    let col = hex(0xffffff);
    pen.dot(com, 0.14, col);
    for d in [[0.3f32, 0.0, 0.0], [0.0, 0.0, 0.3]] { pen.line(sub(com, d), add(com, d), col, 2.0); }
    pen.line(com, [com[0], 0.0, com[2]], alpha(col, 150), 1.0);
    pen.label(com, &format!("machine {} kg · centre at x {} y {} z {}", fmt_num(total as f64), fmt_num(com[0] as f64), fmt_num(com[1] as f64), fmt_num(com[2] as f64)), col, egui::vec2(8.0, 10.0));
}
/// The running gear's rows in the view (item frame at rest, then the pose): each wheel a ring pair on its mount (a strut drawn from its top to the hub), each frame its origin
/// and axis, each track a loop through its stations. A frame's pose angle (`frame.<name>` in the pose, degrees or metres) moves the wheels on it about its axis.
fn draw_running_gear(pen: &Pen, item: &Value, cx: &Cx) {
    let item = &crate::running_gear::resolve(item).0;
    let frames: Vec<&Value> = item["frame"].as_array().into_iter().flatten().collect();
    if item["wheel"].as_array().map_or(true, |a| a.is_empty()) { return; }
    let find = |n: &str| frames.iter().find(|f| f["name"] == n).copied();
    let angle = |f: &Value| cx.susp.get(&format!("frame.{}", f["name"].as_str().unwrap_or(""))).copied().unwrap_or(0.0) as f32;
    // leaf to root
    let chain = |on: &str| -> Vec<&Value> { let mut v = vec![]; let mut cur = on.to_string(); while let Some(f) = find(&cur) { if v.len() > 70 { break; } v.push(f); cur = f["parent"].as_str().unwrap_or("").to_string(); } v };
    let body_of = |on: &str| -> String { chain(on).last().map(|f| f["parent"].as_str().unwrap_or("").to_string()).unwrap_or_else(|| on.to_string()) };
    // a vector given in a mount's axes, in the item's frame at rest: each rot_deg of the chain, the leaf's first
    let rest = |on: &str, v: V3| -> V3 { chain(on).iter().fold(v, |v, f| v3(&f["rot_deg"]).map_or(v, |r| rot_xyz(v, r))) };
    let axis_of = |f: &Value| -> V3 { let m = if f.get("turn").is_some() { &f["turn"] } else { &f["slide"] }; let a = v3(&m["axis"]).unwrap_or([0.0, 1.0, 0.0]); let a = if dot(a, a) > 1e-9 { norm(a) } else { [0.0, 1.0, 0.0] }; rest(f["parent"].as_str().unwrap_or(""), rot_xyz_opt(a, &f["rot_deg"])) };
    // a point, or a direction, moved by the frames on its chain (the leaf's first) and then carried by the body
    let moved = |on: &str, p: V3, as_dir: bool| -> V3 {
        let mut p = p;
        for f in chain(on) {
            let Some(at) = v3(&f["at"]) else { continue };
            let a = angle(f);
            if a == 0.0 { continue; }
            if f.get("turn").is_some() { let ax = axis_of(f); p = if as_dir { rot_about(p, ax, a) } else { add(at, rot_about(sub(p, at), ax, a)) }; }
            else if f.get("slide").is_some() && !as_dir { p = add(p, mul(axis_of(f), a)); }
        }
        let m = cx.bodies.get(&body_of(on)).copied().unwrap_or(IDENT);
        if as_dir { sub(pose::point(&m, add(p, [0.0; 3])), pose::point(&m, [0.0; 3])) } else { pose::point(&m, p) }
    };
    pen.xf.set(IDENT);
    let mut hubs: HashMap<String, V3> = HashMap::new();
    for (wi, w) in item["wheel"].as_array().into_iter().flatten().enumerate() {
        let (Some(at), Some(r)) = (v3(&w["at"]), w["radius"].as_f64()) else { continue };
        let r = r as f32; let half = w["width"].as_f64().unwrap_or(0.3) as f32 / 2.0;
        let on = w["on"].as_str().unwrap_or("");
        let sel = cx.is("wheel", wi);
        let col = if sel { Color32::WHITE } else { hex(0x6fb1ff) };
        let drop = w["strut"]["travel"].as_array().map(|t| (t[0].as_f64().unwrap_or(0.05) + t[1].as_f64().unwrap_or(0.35)) as f32 / 2.0).unwrap_or(if w.get("strut").is_some() { 0.2 } else { 0.0 });
        let (axl, up, fwd) = (rest(on, [1.0, 0.0, 0.0]), rest(on, [0.0, 1.0, 0.0]), rest(on, [0.0, 0.0, 1.0]));
        let hub = add(at, mul(up, -drop));
        let ring = |side: f32| -> Vec<V3> { (0..=20).map(|k| { let a = k as f32 / 20.0 * std::f32::consts::TAU; moved(on, add(hub, add(mul(axl, side * half), add(mul(up, r * a.cos()), mul(fwd, r * a.sin())))), false) }).collect() };
        pen.poly(&ring(-1.0), alpha(col, 220), 1.2); pen.poly(&ring(1.0), alpha(col, 220), 1.2);
        let h = moved(on, hub, false);
        hubs.insert(w["name"].as_str().unwrap_or("").to_string(), h);
        if w.get("strut").is_some() { pen.line(moved(on, at, false), h, alpha(col, 200), 1.6); }
        pen.dot(h, 0.04, col);
        if sel { pen.label(h, w["name"].as_str().unwrap_or("wheel"), col, egui::vec2(6.0, -4.0)); }
    }
    for (fi, f) in frames.iter().enumerate() {
        let Some(at) = v3(&f["at"]) else { continue };
        let moving = f.get("turn").is_some() || f.get("slide").is_some();
        let sel = cx.is("frame", fi);
        let col = if sel { Color32::WHITE } else if f.get("free").is_some() { hex(0xd9a05b) } else if moving { hex(0xa0c0ff) } else { hex(0x808aa0) };
        let parent = f["parent"].as_str().unwrap_or("");
        let o = moved(parent, at, false);
        pen.dot(o, 0.05, col);
        if moving { let ax = axis_of(f); let d = moved(parent, ax, true); pen.line(sub(o, mul(d, 0.35)), add(o, mul(d, 0.35)), alpha(col, 220), if f.get("turn").is_some() { 2.0 } else { 3.0 }); }
        pen.label(o, f["name"].as_str().unwrap_or("frame"), alpha(col, 200), egui::vec2(6.0, -4.0));
    }
    for (ti, t) in item["track"].as_array().into_iter().flatten().enumerate() {
        let pts: Vec<V3> = t["path"].as_array().into_iter().flatten().filter_map(|n| n.as_str().and_then(|n| hubs.get(n).copied())).collect();
        if pts.len() < 2 { continue; }
        let col = if cx.is("track", ti) { Color32::WHITE } else { hex(0x4fb89a) };
        let mut closed = pts.clone(); closed.push(pts[0]);
        pen.poly(&closed, alpha(col, 200), 2.0);
        pen.label(pts[0], &format!("track {}", t["name"].as_str().unwrap_or("")), alpha(col, 220), egui::vec2(6.0, -4.0));
    }
    pen.xf.set(IDENT);
}
/// `rot_xyz` of a vector by a row's optional `rot_deg`.
fn rot_xyz_opt(v: V3, rot: &Value) -> V3 { v3(rot).map_or(v, |r| rot_xyz(v, r)) }

/// A claw's catch: each jaw drawn pin, belly, tip, the line between the tips, and the carrier body's weld point between the pins. The jaws follow their poses.
fn draw_catch(pen: &Pen, item: &Value, cx: &Cx) {
    // the labels only while the catch's own row is selected: in a small view they run over the machine's own
    let labels = cx.hl.map_or(false, |(t, _)| t == "catch");
    let Some(jaws) = claw_jaws(item) else { return };
    let col = hex(0xffd23f);
    let bm = |b: &str| cx.bodies.get(b).copied().unwrap_or(IDENT);
    let posed: Vec<[V3; 3]> = jaws.iter().map(|j| { let m = bm(&j.body); [pose::point(&m, j.pin), pose::point(&m, j.belly), pose::point(&m, j.tip)] }).collect();
    pen.xf.set(IDENT);
    for (k, j) in posed.iter().enumerate() {
        pen.poly(&[j[0], j[1], j[2]], col, 1.6);
        pen.dot(j[1], 0.04, alpha(col, 220));
        pen.dot(j[2], 0.05, col);
        if labels { pen.label(j[2], if k == 0 { "jaw a tip" } else { "jaw b tip" }, alpha(col, 230), egui::vec2(4.0, -2.0)); }
    }
    // the basket: out round each belly to its tip and the line between the tips, back along the line between the pins
    pen.line(posed[0][2], posed[1][2], alpha(col, 200), 1.2);
    pen.line(posed[0][0], posed[1][0], alpha(col, 120), 1.0);
    let mid = mul(add(posed[0][0], posed[1][0]), 0.5);
    let on = item["catch"]["on"].as_str().unwrap_or("");
    pen.dot(mid, 0.06, hex(0xff4fa0));
    if labels { pen.label(mid, &format!("catch: rock welded to {}", on), alpha(col, 230), egui::vec2(6.0, 12.0)); }
}

pub fn draw(p: &egui::Painter, cam: &Camera, rect: Rect, item: &Value, show: &Show, cx: &Cx) {
    let pen = Pen { p, cam, rect, xf: std::cell::Cell::new(IDENT) };
    let white = Color32::WHITE;
    let bm = |b: &str| cx.bodies.get(b).copied().unwrap_or(IDENT);
    for (bi, b) in item["body"].as_array().into_iter().flatten().enumerate() {
        let sel = cx.is("body", bi);
        pen.xf.set(bm(b["name"].as_str().unwrap_or("")));
        let col = if sel { white } else { hex(BODY_COLORS[bi % BODY_COLORS.len()]) };
        for sh in b["shape"].as_array().into_iter().flatten().filter(|_| show.boxes) {
            if let Some(h) = sh["hopper"].as_object() {
                draw_hopper(&pen, h, col, if sel { 1.6 } else { 1.0 });
                continue;
            }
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
        // a soil tool's cut face (the plane the ground meets): width across x, height up y, thickness along z, centred on `at`
        if let (true, Some(f)) = (show.boxes, b["cut"]["face"].as_object()) {
            let g = |k: &str| f.get(k).and_then(|v| v.as_f64()).map(|v| v as f32);
            if let (Some(w), Some(h), Some(t)) = (g("width"), g("height"), g("thickness")) {
                let at = f.get("at").and_then(v3).unwrap_or([0.0; 3]);
                let c = hex(0x4fd1c5);
                pen.box_(at, [w / 2.0, h / 2.0, (t / 2.0).max(0.005)], None, alpha(c, 230), 1.2);
                pen.line([at[0] - w / 2.0, at[1] - h / 2.0, at[2]], [at[0] + w / 2.0, at[1] - h / 2.0, at[2]], c, 3.0); // the cutting edge: the face's lower line
                pen.label([at[0] + w / 2.0, at[1] + h / 2.0, at[2]], "cut face", alpha(c, 220), egui::vec2(4.0, -2.0));
            }
        }
    }
    pen.xf.set(IDENT);
    let sel_ji = cx.hl.and_then(|(t, i)| joint_of(item, t, i));
    // a container's load box (a bed's room for the load): its floor, walls and top, on the body that carries it
    if show.boxes {
        for (ci, c) in item["container"].as_array().into_iter().flatten().enumerate() {
            if c["box"].is_null() {
                // over a hopper: how high the load may heap (crown) and where its weight acts (load_rise), over the rails
                if let Some(h) = container_hopper(item, ci) {
                    let g = |k: &str| h.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    pen.xf.set(bm(c["body"].as_str().unwrap_or("")));
                    let col = if cx.is("container", ci) { white } else { hex(0xffa63c) };
                    if c["hopper"].is_object() { draw_hopper(&pen, h, col, 1.0); }
                    let (rhw, ry, fz, lz) = (g("rail_half_width"), g("rail_y"), g("front_z"), g("lip_z"));
                    let crown = c["crown"].as_f64().unwrap_or(0.0) as f32;
                    let rise = c["load_rise"].as_f64().unwrap_or(0.0) as f32;
                    pen.poly(&[[-rhw, ry + crown, fz], [rhw, ry + crown, fz], [rhw, ry + crown, lz], [-rhw, ry + crown, lz], [-rhw, ry + crown, fz]], alpha(col, 120), 1.0);
                    pen.dot([0.0, ry + rise, (fz + lz) / 2.0], 0.06, col);
                    pen.label([rhw, ry + crown, fz], "heap crown", alpha(col, 220), egui::vec2(4.0, -2.0));
                    pen.label([0.0, ry + rise, (fz + lz) / 2.0], "load point", alpha(col, 220), egui::vec2(6.0, -4.0));
                }
                continue;
            }
            let Some(bx) = c["box"].as_object() else { continue };
            let g = |k: &str| bx.get(k).and_then(|v| v.as_f64()).map(|v| v as f32);
            let (Some(hw), Some(fy), Some(ty), Some(fz), Some(rz)) = (g("half_width"), g("floor_y"), g("top_y"), g("front_z"), g("rear_z")) else { continue };
            pen.xf.set(bm(c["body"].as_str().unwrap_or("")));
            let col = if cx.is("container", ci) { white } else { hex(0xffa63c) };
            let centre = [0.0, (fy + ty) / 2.0, (fz + rz) / 2.0];
            pen.box_(centre, [hw, (ty - fy) / 2.0, (fz - rz) / 2.0], None, col, 1.5);
            pen.label([0.0, ty, rz], &format!("load: {}", c["name"].as_str().unwrap_or("container")), alpha(col, 220), egui::vec2(6.0, -4.0));
        }
    }
    // a plane (an excavator's boom, stick and bucket stay in it): a square through its point, square to its normal, carried by the parent body
    if show.planes {
        for (pi, pl) in item["plane"].as_array().into_iter().flatten().enumerate() {
            let (Some(at), Some(n)) = (v3(&pl["at"]), v3(&pl["normal"])) else { continue };
            if dot(n, n) < 1e-9 { continue; }
            let n = norm(n);
            let u = perp_to(n);
            let w = norm(cross(n, u));
            // the plane stands square to its normal in the parent's frame, and passes through a pin on the child: the square follows that pin as the child moves
            let pm = bm(pl["parent"].as_str().unwrap_or(""));
            let cm = bm(pl["child"].as_str().unwrap_or(""));
            let at = if crate::native::pose::is_identity(&cm) { at } else { crate::native::pose::point(&crate::native::pose::inverse_rigid(&pm), crate::native::pose::point(&cm, at)) };
            pen.xf.set(pm);
            let col = if cx.is("plane", pi) { white } else { hex(0x4fd1c5) };
            let h = 0.9;
            let c = |a: f32, b: f32| add(at, add(mul(u, a), mul(w, b)));
            pen.poly(&[c(-h, -h), c(h, -h), c(h, h), c(-h, h), c(-h, -h)], alpha(col, 200), 1.5);
            pen.line(c(-h, 0.0), c(h, 0.0), alpha(col, 70), 1.0);
            pen.line(c(0.0, -h), c(0.0, h), alpha(col, 70), 1.0);
            pen.arrow(at, add(at, mul(n, 0.6)), col);
            pen.line(at, add(at, mul(n, 0.6)), alpha(col, 200), 1.0);
            pen.label(c(h, h), &format!("plane: {}", pl["name"].as_str().unwrap_or("")), alpha(col, 220), egui::vec2(4.0, -2.0));
        }
    }
    if show.catch && item["catch"].is_object() { draw_catch(&pen, item, cx); }
    if show.wheels && item["wheel"].is_array() { draw_running_gear(&pen, item, cx); }
    if show.mass { draw_mass(&pen, item, cx); }
    if show.rows && has_rows(item) { draw_rows(&pen, item, cx); }
    if show.panels { draw_panels(&pen, item, cx); }
    // hoses: drawn-only lines between two model parts; each fitting sits at its offset from the part's origin (turned with the part when posed), a curve leaves along `out`
    if show.hoses {
        pen.xf.set(IDENT);
        // a fitting's offset is in its part's frame: it turns with the part's matrix when the machine is posed
        let place = |name: &str, off: V3| cx.place(name, off);
        let turn = |name: &str, v: V3| -> V3 { cx.objs.iter().position(|o| o.name == name).and_then(|i| cx.mats.get(i)).map_or(v, |m| pose::dir(m, v)) };
        for (hi, h) in item["hose"].as_array().into_iter().flatten().enumerate() {
            let (Some(a), Some(b)) = (v3(&h["at"]).and_then(|v| place(h["from"].as_str().unwrap_or(""), v)), v3(&h["to_at"]).and_then(|v| place(h["to"].as_str().unwrap_or(""), v))) else { continue };
            let k = dot(sub(b, a), sub(b, a)).sqrt() * 0.4;
            let pf = |name: &str, v: V3| cx.objs.iter().find(|o| o.name == name).map_or(v, |o| o.to_item(v));
            let (fa, fb) = (h["from"].as_str().unwrap_or(""), h["to"].as_str().unwrap_or(""));
            let da = norm(turn(fa, pf(fa, v3(&h["out"]).map(norm).unwrap_or([0.0, 1.0, 0.0]))));
            let db = norm(turn(fb, pf(fb, v3(&h["to_out"]).map(norm).unwrap_or([0.0, 1.0, 0.0]))));
            let (c1, c2) = (add(a, mul(da, k)), add(b, mul(db, k)));
            let pts: Vec<V3> = (0..=16).map(|s| { let t = s as f32 / 16.0; let u = 1.0 - t; let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t]; [0, 1, 2].map(|i| w[0] * a[i] + w[1] * c1[i] + w[2] * c2[i] + w[3] * b[i]) }).collect();
            let col = if cx.is("hose", hi) { white } else { hex(0xc9cfd9) };
            pen.poly(&pts, col, 3.0);
            pen.dot(a, 0.02, col); pen.dot(b, 0.02, col);
        }
    }
    // rigging preview: each lamp (a dot, its aim as a ray with an arrowhead) and the exhaust mouth, in their part's frame
    if show.points {
        pen.xf.set(IDENT);
        let idx = |name: &str| cx.objs.iter().position(|o| o.name == name);
        let turn = |name: &str, v: V3| -> V3 { idx(name).and_then(|i| cx.mats.get(i)).map_or(v, |m| pose::dir(m, v)) };
        let origin = |name: &str| cx.objs.iter().find(|o| o.name == name).map(|o| o.origin);
        let mut rays: Vec<(String, Value, &str, Color32, usize)> = vec![];
        for (i, l) in item["lamp"].as_array().into_iter().flatten().enumerate() { rays.push((format!("lamp {}", l["kind"].as_str().unwrap_or("")), l.clone(), "lamp", hex(0xffe066), i)); }
        if item["exhaust"].is_object() { rays.push(("exhaust".into(), item["exhaust"].clone(), "exhaust", hex(0xb0b6c0), 0)); }
        for (label, r, table, base, i) in rays {
            let part = r["part"].as_str().unwrap_or("");
            let Some(po) = idx(part).map(|i| cx.rest_origin(i)) else { continue };
            // `at` and `aim` are in the part's frame, the model's axes: carried into the item's by the part's own axes
            let pf = |v: V3| idx(part).map_or(v, |k| cx.objs[k].to_item(v));
            let Some(at) = v3(&r["at"]).map(|v| { let p = add(po, pf(v)); idx(part).and_then(|i| cx.mats.get(i)).map_or(p, |m| pose::point(m, p)) }) else { continue };
            let col = if cx.is(table, i) { white } else { base };
            pen.dot(at, 0.05, col);
            if let Some(aim) = v3(&r["aim"]).filter(|a| dot(*a, *a) > 1e-9) {
                let tip = add(at, mul(norm(turn(part, pf(aim))), 0.7));
                pen.line(at, tip, col, 2.0);
                pen.arrow(at, tip, col);
            }
            pen.label(at, label.trim(), alpha(col, 220), egui::vec2(6.0, -4.0));
        }
    }
    // a bucket's fill (an attachment's one body): the load box between the side plates and its heap, the spill guard's underside, and the cutting edge
    if show.boxes && item["bucket"].is_object() {
        let b = &item["bucket"];
        let g = |k: &str| b[k].as_f64().map(|v| v as f32);
        let pair = |k: &str| b[k].as_array().filter(|a| a.len() == 2).map(|a| (a[0].as_f64().unwrap_or(0.0) as f32, a[1].as_f64().unwrap_or(0.0) as f32));
        pen.xf.set(bm(item["body"][0]["name"].as_str().unwrap_or("")));
        let col = hex(0xffa63c);
        if let (Some(hw), Some(fy), Some(wall), Some(bz), Some(lz)) = (g("load_half_width"), g("floor_y"), g("wall_height"), g("back_z"), g("lip_z")) {
            pen.box_([0.0, fy + wall / 2.0, (bz + lz) / 2.0], [hw, wall / 2.0, (lz - bz).abs() / 2.0], None, alpha(col, 220), 1.2);
            if let Some(heap) = g("heap").filter(|h| *h > 0.0) { pen.box_([0.0, fy + wall + heap / 2.0, (bz + lz) / 2.0], [hw, heap / 2.0, (lz - bz).abs() / 2.0], None, alpha(col, 90), 1.0); }
            pen.label([0.0, fy + wall, lz], "load", alpha(col, 220), egui::vec2(4.0, -2.0));
            if let (Some(gb), Some(gf)) = (pair("guard_back"), pair("guard_front")) { for s in [-hw, hw] { pen.line([s, gb.1, gb.0], [s, gf.1, gf.0], alpha(col, 200), 2.0); } pen.label([hw, gf.1, gf.0], "guard", alpha(col, 200), egui::vec2(4.0, -2.0)); }
        }
        if let (Some(w), Some(sl)) = (g("half_width"), pair("strike_lip")) { pen.line([-w, sl.1, sl.0], [w, sl.1, sl.0], hex(0x4fd1c5), 3.0); pen.label([w, sl.1, sl.0], "cutting edge", hex(0x4fd1c5), egui::vec2(4.0, -2.0)); }
    }
    // a wheel loader's bracket: the shaft the hooks seat on, across the machine at the bar's point
    if show.points && item["bracket"].is_object() {
        let br = &item["bracket"];
        if let Some(bar) = v3(&br["bar"]) {
            pen.xf.set(bm(br["body"].as_str().unwrap_or("")));
            let c = hex(0xc58cff);
            let half = item["hooks"]["ear_x"].as_f64().unwrap_or(0.6) as f32;
            pen.line([-half, bar[1], bar[2]], [half, bar[1], bar[2]], c, 3.0);
            pen.dot([0.0, bar[1], bar[2]], 0.04, c);
            pen.label([half, bar[1], bar[2]], "bracket shaft", c, egui::vec2(4.0, -2.0));
        }
    }
    // an attachment's hook ears: a ring at each ear on the shaft the hooks were built for
    if show.points && item["hooks"].is_object() {
        let h = &item["hooks"];
        if let (Some(bar), Some(ear)) = (v3(&h["bar"]), h["ear_x"].as_f64().map(|v| v as f32)) {
            pen.xf.set(bm(item["body"][0]["name"].as_str().unwrap_or("")));
            let r = h["seat_radius"].as_f64().unwrap_or(0.05) as f32;
            for s in [-ear, ear] { pen.ring([s, bar[1], bar[2]], [1.0, 0.0, 0.0], r.max(0.02), hex(0xc58cff), 1.5); }
            pen.label([ear, bar[1], bar[2]], "hook ear", hex(0xc58cff), egui::vec2(6.0, -4.0));
        }
    }
    // wipers: the model's parts named `wiper...` (not `..._axis`), each swept about its own origin through `sweep_deg`
    if show.points && item["wipers"].is_object() {
        pen.xf.set(IDENT);
        let sweep = item["wipers"]["sweep_deg"].as_f64().unwrap_or(90.0);
        let modelled: &[Obj] = if cx.rest.len() == cx.objs.len() { cx.rest } else { cx.objs };
        for (wi, o) in modelled.iter().enumerate().filter(|(_, o)| o.name.starts_with("wiper") && !o.name.ends_with("_axis")) {
            let axis_obj = modelled.iter().find(|x| x.name == format!("{}_axis", o.name));
            let Some(arc) = wiper_arc(o, axis_obj, sweep, cx.mats.get(wi)) else { continue };
            let col = hex(0x9ad2ff);
            pen.poly(&arc, alpha(col, 200), 1.5);
            let pivot = cx.mats.get(wi).map_or(o.origin, |m| pose::point(m, o.origin));
            for e in [0usize, 24] { pen.line(pivot, arc[e], alpha(col, 120), 1.0); }
            pen.label(arc[12], &format!("wiper {}°", sweep), alpha(col, 220), egui::vec2(4.0, -2.0));
        }
    }
    // joints: the pivot, and the line a hinge turns about or a slider runs along
    let rams = item["ram"].as_array().cloned().unwrap_or_default();
    let driven = |key: &str| rams.iter().any(|r| r["joint"] == key);
    for (ji, j) in item["joint"].as_array().into_iter().flatten().enumerate() {
        let Some(at) = v3(&j["at"]) else { continue };
        pen.xf.set(bm(j["parent"].as_str().unwrap_or("")));
        let sel = sel_ji == Some(ji);
        let name = j["name"].as_str().unwrap_or("");
        if show.joints {
            pen.dot(at, 0.07, if sel { white } else { hex(0xdddddd) });
            pen.label(at, name, if sel { white } else { alpha(hex(0xdddddd), 170) }, egui::vec2(8.0, -5.0));
            if let Some(ax) = v3(&j["axis"]) { let a = norm(ax); pen.line(sub(at, mul(a, 0.5)), add(at, mul(a, 0.5)), if sel { white } else { hex(0xff9a3c) }, 2.0); }
        }
        // the pose now: a hinge's swept angle and the line it points along, a slider's offset, each with its figure
        if show.joints {
            let now = cx.susp.get(name).copied().unwrap_or(0.0);
            let pose_c = hex(0xffd54a);
            if now.abs() > 1e-6 {
                match j["kind"].as_str().unwrap_or("") {
                    "hinge" => if let Some(ax) = v3(&j["axis"]) {
                        let u = perp_to(ax);
                        let tip = add(at, rot_about(mul(u, 0.84), ax, now as f32));
                        pen.poly(&hinge_arc(at, ax, 0.0, now, 0.55), pose_c, 2.0);
                        pen.line(at, add(at, mul(u, 0.84)), alpha(pose_c, 120), 1.0);
                        pen.line(at, tip, pose_c, 2.0);
                        pen.label(tip, &format!("{:.1}°", now), pose_c, egui::vec2(6.0, -4.0));
                    },
                    "slider" => if let Some(ax) = v3(&j["axis"]) {
                        let tip = add(at, mul(norm(ax), now as f32));
                        pen.line(at, tip, pose_c, 3.0);
                        pen.dot(tip, 0.03, pose_c);
                        pen.label(tip, &format!("{:.3} m", now), pose_c, egui::vec2(6.0, -4.0));
                    },
                    _ => {}
                }
            }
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
                if pts.len() >= 2 { pen.arrow(pts[pts.len() - 2], pts[pts.len() - 1], c); }
                if let (Some(a), Some(b)) = (pts.first(), pts.last()) { pen.line(at, *a, alpha(c, 130), 1.0); pen.line(at, *b, alpha(c, 130), 1.0); }
                pen.line(at, add(at, mul(u, 0.84)), alpha(white, 90), 1.0); // the pose the file draws
            },
            "slider" => if let (Some(ax), Some(lo), Some(hi)) = (v3(&j["axis"]), j["min"].as_f64(), j["max"].as_f64()) {
                let a = norm(ax);
                let c = col(driven(name));
                pen.line(add(at, mul(a, lo as f32)), add(at, mul(a, hi as f32)), c, 2.5);
                pen.arrow(add(at, mul(a, lo as f32)), add(at, mul(a, hi as f32)), c);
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
                let c = if sel { white } else if driven(&key) { hex(RAM_COLOR) } else { hex(axis_col) };
                pen.poly(&pts, c, 2.0);
                if pts.len() >= 2 { pen.arrow(pts[pts.len() - 2], pts[pts.len() - 1], c); }
            },
            _ => {}
        }
    }
    pen.xf.set(IDENT);
    // rams: each pinned at both ends (green = barrel's pin, red = rod's pin), the barrel a thick shaft reaching from its pin, the rod a thinner one from its
    // pin, and a thin line between the pins
    if show.rams {
        for g in ram_geometry(cx.rig, cx.objs) {
            let d = norm(sub(g.e, g.b));
            pen.line(g.b, g.e, alpha(hex(0xffe14d), 150), 1.0);
            let (wb, wr) = (pen.px_per_m(g.b) * 0.075, pen.px_per_m(g.e) * 0.045);
            pen.line(g.b, add(g.b, mul(d, g.blen)), alpha(hex(0xaab4c4), 230), wb.clamp(3.0, 12.0));
            pen.line(g.e, sub(g.e, mul(d, g.rlen)), alpha(hex(0xf2f4f8), 245), wr.clamp(2.0, 8.0));
            pen.dot(g.b, 0.07, hex(0x4dff88));
            pen.dot(g.e, 0.07, hex(0xff4d4d));
            pen.label(g.b, &g.barrel, alpha(hex(0x4dff88), 210), egui::vec2(8.0, -5.0));
            pen.label(g.e, &g.rod, alpha(hex(0xff4d4d), 210), egui::vec2(8.0, -5.0));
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
        // a strut axle's wheels slide with the suspension pose (a longer strut puts them lower)
        let lift = if a["mount"].as_str().unwrap_or("strut") == "strut" { cx.susp.get(&format!("susp.{}", a["name"].as_str().unwrap_or(""))).copied().unwrap_or(0.0) as f32 } else { 0.0 };
        pen.xf.set(if lift != 0.0 { crate::native::pose::mat_mul(&bm(a["body"].as_str().unwrap_or("")), &crate::native::pose::translation([0.0, -lift, 0.0])) } else { bm(a["body"].as_str().unwrap_or("")) });
        let tr = a["track"].as_f64().unwrap_or(2.0) as f32 / 2.0;
        for sx in [1.0f32, -1.0] { pen.wheel([sx * tr, a["y"].as_f64().unwrap_or(0.5) as f32, a["z"].as_f64().unwrap_or(0.0) as f32], wr, ww, hex(0x4fb89a)); }
        // a tyre mount: the hub is fixed and the tyre gives; its spring sinks the wheel by g / (2 pi f)^2 under the machine's own weight
        if a["mount"].as_str() == Some("tyre") {
            let f = a["tyre_freq"].as_f64().or(wh["tyre_freq"].as_f64()).unwrap_or(2.0).max(0.1) as f32;
            let sag = 9.81 / (std::f32::consts::TAU * f).powi(2);
            let (ay, az) = (a["y"].as_f64().unwrap_or(0.5) as f32, a["z"].as_f64().unwrap_or(0.0) as f32);
            pen.xf.set(bm(a["body"].as_str().unwrap_or("")));
            for sx in [1.0f32, -1.0] { pen.wheel([sx * tr, ay + sag, az], wr, ww, alpha(hex(0xe0a84f), 110)); }
            pen.label([tr, ay + sag + wr, az], &format!("tyre gives {:.1} cm", sag * 100.0), alpha(hex(0xe0a84f), 220), egui::vec2(6.0, -4.0));
        }
        // a strut: the wheel's two ends of travel as ghosts, with the line the strut slides along
        if a["mount"].as_str().unwrap_or("strut") == "strut" {
            let (lo, hi, drop) = crate::native::pose::strut_travel(item, a);
            let (ay, az) = (a["y"].as_f64().unwrap_or(0.5) as f32, a["z"].as_f64().unwrap_or(0.0) as f32);
            let base = bm(a["body"].as_str().unwrap_or(""));
            for (k, end) in [lo - drop, hi - drop].into_iter().enumerate() {
                pen.xf.set(crate::native::pose::mat_mul(&base, &crate::native::pose::translation([0.0, -(end as f32), 0.0])));
                for sx in [1.0f32, -1.0] { pen.wheel([sx * tr, ay, az], wr, ww, alpha(hex(if k == 0 { 0x9ad24f } else { 0x4f8fd2 }), 90)); }
            }
            pen.xf.set(base);
            for sx in [1.0f32, -1.0] { pen.line([sx * tr, ay - (hi - drop) as f32, az], [sx * tr, ay - (lo - drop) as f32, az], alpha(hex(0x4fb89a), 150), 1.5); }
        }
    }
    // a bogie: the beam that joins its two axles on each side, pivoting at its middle
    for (bi, bg) in item["bogie"].as_array().into_iter().flatten().enumerate().filter(|_| show.wheels) {
        let find = |n: &str| item["axle"].as_array().and_then(|a| a.iter().find(|x| x["name"] == n));
        let names: Vec<&str> = bg["axles"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect();
        let (Some(a), Some(b)) = (names.get(0).and_then(|n| find(n)), names.get(1).and_then(|n| find(n))) else { continue };
        let f = |x: &Value, k: &str, d: f64| x[k].as_f64().unwrap_or(d) as f32;
        pen.xf.set(bm(a["body"].as_str().unwrap_or("")));
        let col = if cx.is("bogie", bi) { white } else { hex(0xe0a84f) };
        let tr = f(a, "track", 2.0) / 2.0;
        for sx in [-1.0f32, 1.0] {
            let (pa, pb) = ([sx * tr, f(a, "y", 0.5), f(a, "z", 0.0)], [sx * tr, f(b, "y", 0.5), f(b, "z", 0.0)]);
            pen.line(pa, pb, col, 3.0);
            pen.dot([pa[0], (pa[1] + pb[1]) / 2.0, (pa[2] + pb[2]) / 2.0], 0.05, col);
        }
        pen.label([tr, f(a, "y", 0.5), (f(a, "z", 0.0) + f(b, "z", 0.0)) / 2.0], &format!("bogie ±{}°", bg["pitch_max_deg"].as_f64().unwrap_or(0.0)), col, egui::vec2(6.0, -4.0));
    }
    pen.xf.set(IDENT);
    for (i, s) in item["seat"].as_array().into_iter().flatten().enumerate().filter(|_| show.points) { pen.xf.set(bm(s["body"].as_str().unwrap_or(""))); if let Some(e) = v3(&s["eye"]) { pen.dot(e, 0.16, if cx.is("seat", i) { white } else { hex(0xffe066) }); } }
    for (i, h) in item["hitch"].as_array().into_iter().flatten().enumerate().filter(|_| show.hitch) { pen.xf.set(bm(h["body"].as_str().unwrap_or(""))); if let Some(e) = v3(&h["at"]) { pen.dot(e, 0.13, if cx.is("hitch", i) { white } else { hex(0x66e0a3) }); } }
    pen.xf.set(IDENT);
    let frame_of = |table: &str, i: usize| owner_body(item, table, i).and_then(|b| cx.bodies.get(&b).copied());
    if let Some(ji) = sel_ji { if show.joints || show.rams { draw_handles(p, &cam.in_frame(frame_of("joint", ji)), rect, &joint_handles(item, ji), cx.hot_handle); } }
    if let (Some(("plane", pi)), true) = (cx.hl, show.planes) { draw_handles(p, &cam.in_frame(frame_of("plane", pi)), rect, &plane_handles(item, pi), cx.hot_handle); }
    if let (Some(("container", ci)), true) = (cx.hl, show.boxes) { draw_handles(p, &cam.in_frame(frame_of("container", ci)), rect, &container_handles(item, ci), cx.hot_handle); }
    // tow points
    for (i, r) in item["recovery"].as_array().into_iter().flatten().enumerate().filter(|_| show.tow) {
        pen.xf.set(bm(r["body"].as_str().unwrap_or("")));
        if let Some(at) = v3(&r["at"]) { pen.eye(at, r["side"].as_str().unwrap_or("front"), v3(&r["through"]).unwrap_or([0.0, 1.0, 0.0]), r["drawn"] != false, if cx.is("recovery", i) { white } else { hex(TOW_COLOR) }); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn close(a: V3, b: V3) -> bool { (0..3).all(|i| (a[i] - b[i]).abs() < 1e-5) }

    /// A turn about z carries x to y; the three turns are x, then y, then z (Rz Ry Rx applied to the vector), as the game applies them.
    #[test]
    fn rotation_order_is_x_then_y_then_z() {
        assert!(close(rot_xyz([1.0, 0.0, 0.0], [0.0, 0.0, 90.0]), [0.0, 1.0, 0.0]));
        assert!(close(rot_xyz([0.0, 1.0, 0.0], [90.0, 0.0, 0.0]), [0.0, 0.0, 1.0]));
        // the order itself: z is turned about x first (to -y), then about z (to +x); the reverse order would end on -y
        assert!(close(rot_xyz([0.0, 0.0, 1.0], [90.0, 0.0, 90.0]), [1.0, 0.0, 0.0]));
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
        let mut off = Show::default(); off.tow = false; off.points = false; off.hitch = false; off.joints = false;
        assert!(markers(&item, &off).is_empty(), "switched off, nothing can be clicked");
        // the hitch pin has a switch of its own, apart from the seat eye
        let mut no_hitch = Show::default(); no_hitch.hitch = false;
        assert!(markers(&item, &no_hitch).iter().all(|m| m.table != "hitch") && markers(&item, &no_hitch).iter().any(|m| m.table == "seat"));
        let mut no_eye = Show::default(); no_eye.points = false;
        assert!(markers(&item, &no_eye).iter().all(|m| m.table != "seat") && markers(&item, &no_eye).iter().any(|m| m.table == "hitch"));
        // screen picking: the point under the cursor wins, nothing beyond reach does
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 500.0));
        let mut cam = Camera::new(); cam.frame([[-3.0, 0.0, -3.0], [3.0, 3.0, 3.0]], 1.6);
        let target = ms[0].clone();
        let s = cam.project(target.at, rect).unwrap();
        assert_eq!(marker_at(&ms, &cam, rect, s + egui::vec2(3.0, 2.0), 14.0), Some(target));
        assert!(marker_at(&ms, &cam, rect, Pos2::new(2.0, 2.0), 14.0).is_none());
    }

    /// A wiper on a slewing cab: its arc turns with the part's pose matrix about the slew axis, not left where the part rests.
    #[test]
    fn a_wipers_arc_follows_the_pose() {
        let part = |name: &str, origin: V3, bbox: [V3; 2]| Obj { name: name.into(), parent: None, first: 0, count: 3, bbox, origin, aim: [0.0, 0.0, 1.0], len: 1.0, frame: crate::native::viewport::FRAME_ID, turned: false };
        // the blade rests 0.5 m along +x from its pivot at (2, 1, 0), and sweeps about the +z axis
        let w = part("wiper", [2.0, 1.0, 0.0], [[2.0, 1.0, 0.0], [2.5, 1.0, 0.1]]);
        let ax = part("wiper_axis", [2.0, 1.0, 1.0], [[2.0, 1.0, 1.0]; 2]);
        let rest = wiper_arc(&w, Some(&ax), 90.0, None).unwrap();
        assert_eq!(rest.len(), 25);
        // the middle of the arc is the rest direction, one blade length (0.5) from the pivot
        let mid = rest[12];
        assert!((mid[0] - 2.5).abs() < 1e-4 && (mid[1] - 1.0).abs() < 1e-4, "{:?}", mid);
        // the cab slews 90 degrees about the vertical (y) through the world origin: the pivot (2, 1, 0) goes to (0, 1, -2) and the arc with it
        let m = pose::rotate_about([0.0, 1.0, 0.0], 90.0, [0.0; 3]);
        let turned = wiper_arc(&w, Some(&ax), 90.0, Some(&m)).unwrap();
        let (p0, p1) = (pose::point(&m, rest[0]), turned[0]);
        assert!((0..3).all(|i| (p0[i] - p1[i]).abs() < 1e-4), "{:?} vs {:?}", p0, p1);
        assert!(turned.iter().zip(&rest).all(|(a, b)| a != b), "no point stays where the part rests");
        let pivot = pose::point(&m, w.origin);
        assert!((pivot[0].abs() < 1e-4) && (pivot[2] + 2.0).abs() < 1e-4, "{:?}", pivot);
        // every point stays the same distance from the (moved) pivot
        let d = |p: V3, c: V3| dot(sub(p, c), sub(p, c)).sqrt();
        assert!(turned.iter().all(|p| (d(*p, pivot) - d(rest[0], w.origin)).abs() < 1e-4));
    }

    /// A posed hinge and slider draw their swept angle and offset (the painter gets the extra lines and two text labels).
    #[test]
    fn a_posed_joint_draws_its_angle_and_offset() {
        let ctx = egui::Context::default();
        let item = json!({"body": [{"name": "a"}, {"name": "b"}], "joint": [{"name": "h", "kind": "hinge", "parent": "a", "child": "b", "at": [0, 1, 0], "axis": [1, 0, 0], "min_deg": -40, "max_deg": 40}, {"name": "s", "kind": "slider", "parent": "a", "child": "b", "at": [0, 1, 0], "axis": [0, 1, 0], "min": 0, "max": 1}]});
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 500.0));
        let mut cam = Camera::new(); cam.frame([[-3.0, 0.0, -3.0], [3.0, 3.0, 3.0]], 1.6);
        let count = |pose: HashMap<String, f64>| {
            let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| { let p = ui.painter().clone(); draw(&p, &cam, rect, &item, &Show::default(), &Cx { susp: &pose, rig: &Value::Null, objs: &[], hl: None, hot_handle: None, bodies: &HashMap::new(), posed: true, mats: &[], rest: &[] }); });
            out.textures_delta.clear();
            out.shapes.iter().map(|s| match &s.shape { egui::Shape::Vec(v) => v.len(), _ => 1 }).sum::<usize>()
        };
        let at_rest = count(HashMap::new());
        let posed = count([("h".to_string(), 25.0), ("s".to_string(), 0.4)].into_iter().collect());
        assert!(posed > at_rest, "a posed joint should add drawing ({} vs {})", posed, at_rest);
    }

    /// A container's box is drawn on its body (and not when collision shapes are switched off).
    #[test]
    fn a_container_box_is_drawn() {
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 500.0));
        let mut cam = Camera::new(); cam.frame([[-3.0, 0.0, -3.0], [3.0, 3.0, 3.0]], 1.6);
        let count = |item: Value, show: Show| {
            let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| { let p = ui.painter().clone(); draw(&p, &cam, rect, &item, &show, &Cx { susp: &HashMap::new(), rig: &Value::Null, objs: &[], hl: None, hot_handle: None, bodies: &HashMap::new(), posed: false, mats: &[], rest: &[] }); });
            out.textures_delta.clear();
            out.shapes.iter().map(|s| match &s.shape { egui::Shape::Vec(v) => v.len(), _ => 1 }).sum::<usize>()
        };
        let none = json!({"body": [{"name": "bed"}]});
        let with = json!({"body": [{"name": "bed"}], "container": [{"name": "load", "body": "bed", "box": {"half_width": 1.0, "floor_y": 1.0, "top_y": 2.0, "front_z": 2.0, "rear_z": -2.0}}]});
        assert!(count(with.clone(), Show::default()) > count(none, Show::default()) + 10);
        let planed = json!({"body": [{"name": "house"}], "plane": [{"name": "arm", "parent": "house", "child": "house", "at": [0, 1, 0], "normal": [1, 0, 0]}]});
        assert!(count(planed, Show::default()) > count(json!({"body": [{"name": "house"}]}), Show::default()) + 5, "a plane draws its square");
        let cutter = json!({"body": [{"name": "bucket", "cut": {"sharpness": 0.02, "face": {"width": 2.0, "height": 1.0, "thickness": 0.1, "at": [0, 0, 1]}}}]});
        assert!(count(cutter, Show::default()) > count(json!({"body": [{"name": "bucket"}]}), Show::default()) + 10, "a cut face draws");
        let axle = |mount: &str| json!({"body": [{"name": "x"}], "wheels": {"radius": 0.5, "width": 0.3, "suspension_min": 0.05, "suspension_max": 0.35}, "axle": [{"name": "f", "body": "x", "track": 2.0, "y": 0.5, "z": 1.0, "mount": mount}]});
        assert!(count(axle("strut"), Show::default()) > count(axle("fixed"), Show::default()) + 20, "a strut axle draws the ghosts at both ends of its travel");
        let scoop = json!({"body": [{"name": "b"}], "bucket": {"half_width": 1.0, "load_half_width": 0.9, "floor_y": 0.1, "wall_height": 0.6, "heap": 0.3, "back_z": 0.0, "lip_z": 1.0, "guard_back": [0.1, 0.7], "guard_front": [0.6, 0.8], "strike_lip": [1.1, 0.0]}, "hooks": {"bar": [0, 0.5, 0], "ear_x": 0.4, "seat_radius": 0.05}});
        assert!(count(scoop, Show::default()) > count(json!({"body": [{"name": "b"}]}), Show::default()) + 40, "a bucket draws its fill, edge and hook ears");
        let hop = json!({"body": [{"name": "bed", "shape": [{"hopper": {"floor_half_width": 0.8, "rail_half_width": 1.2, "floor_y": 1.0, "knee_y": 1.4, "rail_y": 2.0, "front_z": 2.0, "chute_z": -1.0, "lip_z": -2.0, "lip_rise": 0.5, "front_lean_deg": 10.0, "thickness": 0.1}}]}], "container": [{"name": "load", "body": "bed", "crown": 1.0, "load_rise": 0.5}]});
        assert!(count(hop, Show::default()) > count(json!({"body": [{"name": "bed"}]}), Show::default()) + 25, "a hopper and its heap draw");
        let own = json!({"body": [{"name": "bed"}], "container": [{"name": "load", "body": "bed", "crown": 1.0, "load_rise": 0.5, "hopper": {"floor_half_width": 0.8, "rail_half_width": 1.2, "floor_y": 1.0, "knee_y": 1.4, "rail_y": 2.0, "front_z": 2.0, "chute_z": -1.0, "lip_z": -2.0, "lip_rise": 0.5, "front_lean_deg": 10.0}}]});
        assert!(count(own.clone(), Show::default()) > count(json!({"body": [{"name": "bed"}]}), Show::default()) + 25, "a container's own hopper draws");
        assert!(container_handles(&own, 0).len() == 2 && container_rail_y(&own, 0) == Some(2.0), "its crown and load point can be dragged");
        let bog = json!({"body": [{"name": "x"}], "axle": [{"name": "m", "body": "x", "track": 2.0, "y": 0.5, "z": 0.0}, {"name": "r", "body": "x", "track": 2.0, "y": 0.5, "z": -1.4}], "bogie": [{"name": "t", "axles": ["m", "r"], "pitch_max_deg": 20}]});
        assert!(count(bog.clone(), Show::default()) > count(json!({"body": [{"name": "x"}], "axle": bog["axle"].clone()}), Show::default()) + 3, "a bogie draws its beams");
        let mk = |n: &str, o: V3| Obj { name: n.into(), parent: None, first: 0, count: 0, bbox: [o, o], origin: o, aim: [0.0, 0.0, 1.0], len: 0.0, frame: crate::native::viewport::FRAME_ID, turned: false };
        let tyre = |mount: &str| json!({"body": [{"name": "x"}], "wheels": {"radius": 0.5, "width": 0.3}, "axle": [{"name": "f", "body": "x", "track": 2.0, "y": 0.5, "z": 1.0, "mount": mount}]});
        assert!(count(tyre("tyre"), Show::default()) > count(tyre("fixed"), Show::default()) + 10, "a tyre mount draws its give");
        let objs = [mk("a", [0.0, 1.0, 0.0]), mk("b", [1.0, 2.0, 0.0])];
        let hosed = json!({"body": [{"name": "x"}], "hose": [{"from": "a", "at": [0, 0, 0], "out": [0, 1, 0], "to": "b", "to_at": [0, 0, 0], "to_out": [0, 1, 0]}]});
        let mut o2 = ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| { let p = ui.painter().clone(); draw(&p, &cam, rect, &hosed, &Show::default(), &Cx { susp: &HashMap::new(), rig: &Value::Null, objs: &objs, hl: None, hot_handle: None, bodies: &HashMap::new(), posed: false, mats: &[], rest: &[] }); });
        o2.textures_delta.clear();
        assert!(o2.shapes.iter().map(|s| match &s.shape { egui::Shape::Vec(v) => v.len(), _ => 1 }).sum::<usize>() > 15, "a hose draws its curve");
        // hoses have their own switch: they stay with the joint-travel switch off, and go with their own
        let n_of = |show: &Show| { let mut o = ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| { let p = ui.painter().clone(); draw(&p, &cam, rect, &hosed, show, &Cx { susp: &HashMap::new(), rig: &Value::Null, objs: &objs, hl: None, hot_handle: None, bodies: &HashMap::new(), posed: false, mats: &[], rest: &[] }); }); o.textures_delta.clear(); o.shapes.iter().map(|s| match &s.shape { egui::Shape::Vec(v) => v.len(), _ => 1 }).sum::<usize>() };
        let mut no_rams = Show::default(); no_rams.rams = false;
        let mut no_hoses = Show::default(); no_hoses.hoses = false;
        assert_eq!(n_of(&no_rams), n_of(&Show::default()), "the rams switch no longer hides hoses");
        assert!(n_of(&no_hoses) + 15 < n_of(&Show::default()), "the Hoses switch hides them");
        let lit = json!({"body": [{"name": "x"}], "lamp": [{"part": "a", "kind": "head", "at": [0, 0, 0], "aim": [0, 0, 1]}], "exhaust": {"part": "b", "at": [0, 0, 0], "aim": [0, 1, 0]}});
        let mut o3 = ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| { let p = ui.painter().clone(); draw(&p, &cam, rect, &lit, &Show::default(), &Cx { susp: &HashMap::new(), rig: &Value::Null, objs: &objs, hl: None, hot_handle: None, bodies: &HashMap::new(), posed: false, mats: &[], rest: &[] }); });
        o3.textures_delta.clear();
        let n3 = o3.shapes.iter().map(|s| match &s.shape { egui::Shape::Vec(v) => v.len(), _ => 1 }).sum::<usize>();
        assert!(n3 > count(json!({"body": [{"name": "x"}]}), Show::default()) + 8, "lamps and the exhaust draw");
        let mut off = Show::default(); off.boxes = false;
        assert_eq!(count(with, off), count(json!({"body": [{"name": "bed"}]}), Show::default()) - 0);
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
        let mut none = Show::default(); none.boxes = false; none.joints = false; none.rams = false; none.wheels = false; none.points = false; none.hitch = false; none.tow = false; none.grid = false;
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| {
            let p = ui.painter().clone();
            let cx = Cx { susp: &HashMap::new(), rig: &st.rig, objs: &sc.objects, hl: Some(("joint", 0)), hot_handle: None, bodies: &HashMap::new(), posed: false, mats: &[], rest: &[] };
            draw(&p, &cam, rect, &st.project["item"], &Show::default(), &cx);
            draw(&p, &cam, rect, &st.project["item"], &none, &cx);
            draw(&p, &cam, rect, &json!({}), &Show::default(), &Cx { susp: &HashMap::new(), rig: &Value::Null, objs: &[], hl: None, hot_handle: None, bodies: &HashMap::new(), posed: false, mats: &[], rest: &[] });
            // odd rows: a joint with no limits, a gimbal axis set by script, a tow point with nothing else
            draw(&p, &cam, rect, &json!({"joint": [{"kind": "hinge", "at": [0, 1, 0]}, {"kind": "gimbal", "at": [0, 1, 0], "axes": [{"axis": [0, 1, 0], "set": true}, {"axis": [1, 0, 0], "min_deg": -10, "max_deg": 10, "name": "a"}]}], "recovery": [{"at": [0, 1, 0]}]}), &Show::default(), &Cx { susp: &HashMap::new(), rig: &Value::Null, objs: &[], hl: None, hot_handle: None, bodies: &HashMap::new(), posed: false, mats: &[], rest: &[] });
        });
        out.textures_delta.clear();
        assert!(st.project["item"]["body"].as_array().map_or(false, |a| !a.is_empty()));
    }
}

#[cfg(test)]
mod blender_frame_tests {
    use super::*;
    use crate::native::viewport::Xf;
    use serde_json::json;

    #[test]
    fn a_blend_scene_is_turned_into_the_game_frame_before_the_models_own_axes() {
        // Blender: x right, y forward (here -y is the front), z up. The default forward NEG_Y: a point 2 m up (z) and 3 m in front (-y) lands at y 2, z 3.
        let proj = json!({"source": {"kind": "blend", "forward": "NEG_Y", "scale": 1, "shift": [0.0, -0.5, 2.0]}, "item": {}});
        let t = Xf::for_scene(&json!({"frame": "blender"}), &proj).unwrap();
        let p = t.point([0.0, -3.0, 2.0]);
        assert!((p[0] - 0.0).abs() < 1e-5 && (p[1] - 1.5).abs() < 1e-5 && (p[2] - 5.0).abs() < 1e-5, "{:?}", p);
        assert_eq!(t.lin([1.0, 0.0, 0.0]), [1.0, 0.0, 0.0], "with the front at -y, blender x is the game x, as the web viewer does it");
        assert!(!t.mirrors(), "a plain change of axes does not turn triangles inside out");
        // a game-frame scene (an exported mod) is drawn as it is
        assert!(Xf::for_scene(&json!({"frame": "game"}), &proj).is_none());
        assert!(Xf::for_scene(&json!({}), &proj).is_none());
        // forward POS_X: the front is blender +x
        let proj = json!({"source": {"forward": "POS_X"}, "item": {}});
        let t = Xf::for_scene(&json!({"frame": "blender"}), &proj).unwrap();
        assert_eq!(t.point([4.0, 0.0, 0.0]), [0.0, 0.0, 4.0]);
        // [model] offset comes after the frame step
        let proj = json!({"source": {"forward": "POS_X"}, "item": {"model": {"offset": [0.0, 1.0, 0.0]}}});
        assert_eq!(Xf::for_scene(&json!({"frame": "blender"}), &proj).unwrap().point([4.0, 0.0, 0.0]), [0.0, 1.0, 4.0]);
    }
}

#[cfg(test)]
mod gimbal_handle_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_free_axis_of_a_gimbal_has_the_two_ends_of_its_travel() {
        let item = json!({"joint": [{"name": "g", "kind": "gimbal", "parent": "a", "child": "b", "at": [0, 1, 0], "axes": [
            {"name": "pitch", "axis": [1, 0, 0], "min_deg": -20, "max_deg": 40},
            {"name": "set", "axis": [0, 1, 0], "min_deg": -10, "max_deg": 10, "set": true},
            {"name": "locked", "axis": [0, 0, 1], "min_deg": 0, "max_deg": 0}]}]});
        let hs = joint_handles(&item, 0);
        assert_eq!(hs.len(), 2, "a scripted axis and one with no travel have none");
        assert!(hs.iter().all(|h| h.ax == Some(0)));
        assert_eq!((hs[0].kind, hs[1].kind), (HKind::Min, HKind::Max));
        assert_eq!(hs[0].label, "pitch min -20°");
        // a plain hinge still has its axis handle and two ends, none of them an axis of a gimbal
        let hinge = json!({"joint": [{"name": "h", "kind": "hinge", "at": [0, 0, 0], "axis": [1, 0, 0], "min_deg": -5, "max_deg": 5}]});
        let hs = joint_handles(&hinge, 0);
        assert_eq!(hs.len(), 3);
        assert!(hs.iter().all(|h| h.ax.is_none()));
    }
}

/// The marks the rigging looks for by name, with a colour and what each is: the driver's hands and feet (`<part>_<mark>`), a key fob's `<part>_tip`, `_face` and
/// `_hinge`, and a shift lever's `<part>_grip`.
pub fn rig_marks(item: &Value) -> std::collections::HashMap<String, (u32, &'static str)> {
    let mut m = std::collections::HashMap::new();
    let d = &item["driver"];
    for (key, cols, labels) in [("hands", [0x4fd1ff, 0xffa63c], ["left hand", "right hand"]), ("feet", [0x7be37b, 0xe3d27b], ["left foot", "right foot"])] {
        for (i, h) in d[key].as_array().into_iter().flatten().enumerate().take(2) {
            if let (Some(p), Some(k)) = (h["part"].as_str(), h["mark"].as_str()) { m.insert(format!("{}_{}", p, k), (cols[i], labels[i])); }
            if let (Some(p), Some(k)) = (h["cross"]["part"].as_str(), h["cross"]["mark"].as_str()) { m.insert(format!("{}_{}", p, k), (cols[i], "foot steps here")); }
            if let Some(p) = h["shift"]["part"].as_str() { m.insert(format!("{}_grip", p), (0xc58cff, "shift lever")); }
        }
    }
    for f in item["key_fob"].as_array().into_iter().flatten() {
        if let Some(p) = f["part"].as_str() { for (s, c, w) in [("tip", 0xff6b6b, "fob tip"), ("face", 0xffe066, "fob face"), ("hinge", 0x6fa8ff, "fob hinge")] { m.insert(format!("{}_{}", p, s), (c, w)); } }
    }
    m
}

#[cfg(test)]
mod rig_mark_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_rigs_marks_are_found_by_the_names_the_rows_give_them() {
        let item = json!({"driver": {"hands": [{"part": "wheel", "mark": "left"}, {"part": "wheel", "mark": "right", "shift": {"part": "lever"}}], "feet": [{}, {"part": "pedal", "mark": "foot", "cross": {"part": "brake", "mark": "pad"}}]},
                          "key_fob": [{"part": "fob"}]});
        let m = rig_marks(&item);
        assert_eq!(m["wheel_left"].1, "left hand");
        assert_eq!(m["wheel_right"].1, "right hand");
        assert_eq!(m["lever_grip"].1, "shift lever");
        assert_eq!(m["pedal_foot"].1, "right foot");
        assert_eq!(m["brake_pad"].1, "foot steps here");
        assert!(m.contains_key("fob_tip") && m.contains_key("fob_face") && m.contains_key("fob_hinge"));
        assert!(rig_marks(&json!({})).is_empty());
    }
}

#[cfg(test)]
mod plane_pose_tests {
    use super::*;
    use serde_json::json;

    fn drawn(item: &Value, pose: &HashMap<String, f64>) -> String {
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 500.0));
        let mut cam = Camera::new(); cam.frame([[-6.0, 0.0, -6.0], [6.0, 4.0, 6.0]], 1.6);
        let bodies = crate::native::pose::body_mats(item, pose);
        let posed = crate::native::pose::is_posed(pose);
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| {
            let p = ui.painter().clone();
            draw(&p, &cam, rect, item, &Show::default(), &Cx { susp: pose, rig: &Value::Null, objs: &[], hl: None, hot_handle: None, bodies: &bodies, posed, mats: &[], rest: &[] });
        });
        out.textures_delta.clear();
        format!("{:?}", out.shapes)
    }

    fn shapes_of(item: &Value, pose: &HashMap<String, f64>) -> Vec<String> {
        let s = drawn(item, pose);
        s.split("ClippedShape").map(|x| x.to_string()).collect()
    }

    #[test]
    fn a_pinned_rams_rod_pin_rides_its_rod_on_part() {
        let mk = |n: &str, o: V3| Obj { name: n.into(), parent: None, first: 0, count: 0, bbox: [o, o], origin: o, aim: [0.0, 0.0, 1.0], len: 0.0, frame: crate::native::viewport::FRAME_ID, turned: false };
        let objs = vec![mk("barrel", [0.0, 0.0, 0.0]), mk("rod", [0.0, 0.0, 1.0]), mk("pj", [0.0, 0.0, 3.0])];
        let g = ram_geometry(&json!({"pinned_ram": [{"barrel": "barrel", "rod": "rod", "rod_on": "pj"}]}), &objs);
        assert_eq!(g[0].e, [0.0, 0.0, 3.0]);
        let g = ram_geometry(&json!({"pinned_ram": [{"barrel": "barrel", "rod": "rod"}]}), &objs);
        assert_eq!(g[0].e, [0.0, 0.0, 1.0]);
    }
    #[test]
    fn the_machines_centre_of_mass_weighs_its_bodies() {
        let item = json!({"body": [{"name": "a", "mass": 1000.0, "center_of_mass": [0.0, 1.0, 0.0]}, {"name": "b", "mass": 3000.0, "shape": [{"box": [1.0, 1.0, 1.0], "at": [4.0, 2.0, 0.0]}]}, {"name": "posed"}]});
        let (m, c, each) = machine_mass(&item, &HashMap::new()).unwrap();
        assert_eq!(m, 4000.0); assert_eq!(each.len(), 2);
        assert!((c[0] - 3.0).abs() < 1e-4 && (c[1] - 1.75).abs() < 1e-4, "{:?}", c);
        assert!(machine_mass(&json!({"body": [{"name": "x"}]}), &HashMap::new()).is_none());
    }

    #[test]
    fn a_plane_follows_the_pin_on_its_child_when_the_child_moves() {
        let with = json!({"body": [{"name": "house"}, {"name": "stick"}],
            "joint": [{"name": "stk", "kind": "hinge", "parent": "house", "child": "stick", "at": [0, 1, 2], "axis": [1, 0, 0], "min_deg": -40, "max_deg": 40}],
            "plane": [{"name": "p", "parent": "house", "child": "stick", "at": [0.0, 1.0, 4.0], "normal": [1, 0, 0]}]});
        let mut without = with.clone(); without.as_object_mut().unwrap().remove("plane");
        let posed: HashMap<String, f64> = [("stk".to_string(), 30.0)].into_iter().collect();
        let only_plane = |pose: &HashMap<String, f64>| -> Vec<String> { let w = shapes_of(&without, pose); shapes_of(&with, pose).into_iter().filter(|s| !w.contains(s)).collect() };
        let (a, b) = (only_plane(&HashMap::new()), only_plane(&posed));
        assert!(!a.is_empty() && !b.is_empty());
        assert_ne!(a, b, "the square's centre follows the stick's pin");
    }

    #[test]
    fn a_plane_turns_with_the_body_that_carries_it() {
        let item = json!({"body": [{"name": "base"}, {"name": "house"}, {"name": "stick"}],
            "joint": [{"name": "slew", "kind": "hinge", "parent": "base", "child": "house", "at": [0, 0, 0], "axis": [0, -1, 0], "turns": true},
                      {"name": "stk", "kind": "hinge", "parent": "house", "child": "stick", "at": [0, 1, 2], "axis": [1, 0, 0], "min_deg": -40, "max_deg": 40}],
            "plane": [{"name": "p", "parent": "house", "child": "stick", "at": [0.0, 1.0, 3.0], "normal": [1, 0, 0]}]});
        let rest = drawn(&item, &HashMap::new());
        let slewed = drawn(&item, &[("slew".to_string(), 90.0)].into_iter().collect());
        assert_ne!(rest, slewed, "the plane's parent turned, so the plane must move");
    }
}

#[cfg(test)]
mod claw_tests {
    use super::*;
    use serde_json::json;

    fn claw() -> Value {
        // a rotor with two jaws hinged at x = +-0.5: jaw a is a plate along -z and a short side box (the belly), jaw b one long box
        json!({"body": [{"name": "rotor"},
                        {"name": "jaw_a", "shape": [{"box": [0.05, 0.05, 0.5], "at": [0.5, 0.0, -0.5]}, {"box": [0.05, 0.05, 0.05], "at": [0.8, 0.0, -0.4]}]},
                        {"name": "jaw_b", "shape": [{"box": [0.05, 0.05, 0.6], "at": [-0.5, 0.0, -0.6]}]}],
               "joint": [{"name": "jaw_a", "kind": "hinge", "parent": "rotor", "child": "jaw_a", "at": [0.5, 0.0, 0.0], "axis": [0, 1, 0]},
                         {"name": "jaw_b", "kind": "hinge", "parent": "rotor", "child": "jaw_b", "at": [-0.5, 0.0, 0.0], "axis": [0, -1, 0]}],
               "catch": {"on": "rotor", "jaws": ["jaw_a", "jaw_b"]}})
    }

    #[test]
    fn a_jaws_pin_is_its_hinge_its_tip_the_farthest_corner_and_its_belly_the_box_farthest_off_the_line() {
        let [a, b] = claw_jaws(&claw()).expect("both jaws are read");
        assert_eq!((a.body.as_str(), b.body.as_str()), ("jaw_a", "jaw_b"));
        assert_eq!(a.pin, [0.5, 0.0, 0.0]);
        assert_eq!(b.pin, [-0.5, 0.0, 0.0]);
        // jaw a: the plate's far end is z = -1.0 at x 0.45 or 0.55: farther than the side box's corners
        assert!((a.tip[2] + 1.0).abs() < 1e-5 && (a.tip[0] - 0.5).abs() < 0.06, "{:?}", a.tip);
        // its belly is the side box's centre, the one farthest off the line from the pin to the tip
        assert_eq!(a.belly, [0.8, 0.0, -0.4]);
        // jaw b has one box: tip at its far end, belly its only centre
        assert!((b.tip[2] + 1.2).abs() < 1e-5, "{:?}", b.tip);
        assert_eq!(b.belly, [-0.5, 0.0, -0.6]);
    }

    #[test]
    fn a_catch_without_a_hinge_or_a_box_draws_nothing() {
        let mut item = claw(); item["joint"] = json!([]);
        assert!(claw_jaws(&item).is_none());
        let mut item = claw(); item["body"][2]["shape"] = json!([]);
        assert!(claw_jaws(&item).is_none());
        let mut item = claw(); item["catch"]["jaws"] = json!(["jaw_a"]);
        assert!(claw_jaws(&item).is_none());
    }

    #[test]
    fn the_real_rock_claws_jaws_are_found() {
        let dir = std::path::Path::new("../../Ref/official/examples_f2/crawler_excavator");
        let Ok(t) = std::fs::read_to_string(dir.join("rock_claw.toml")) else { return };
        let item = serde_json::to_value(t.parse::<toml::Value>().unwrap()).unwrap();
        let [a, b] = claw_jaws(&item).expect("the example's jaws");
        assert!(a.tip != a.pin && b.tip != b.pin && a.belly != a.tip && b.belly != b.tip, "{:?} {:?}", a, b);
        // the jaws hang on the rotor about two parallel lines along x, one each side of its middle: the pins differ only in y
        assert!((a.pin[0] - b.pin[0]).abs() < 1e-4 && (a.pin[2] - b.pin[2]).abs() < 1e-4 && (a.pin[1] - b.pin[1]).abs() > 0.1, "{:?} {:?}", a.pin, b.pin);
    }
}

#[cfg(test)]
mod posed_fitting_tests {
    use super::*;

    fn obj(name: &str, origin: V3) -> Obj { Obj { name: name.into(), parent: None, first: 0, count: 0, bbox: [origin, origin], origin, aim: [0.0, 0.0, 1.0], len: 1.0, frame: crate::native::viewport::FRAME_ID, turned: false } }

    /// The bug: a posed machine's `objs` hold the posed origins, and a fitting built on one and then carried by the part's matrix was carried twice.
    #[test]
    fn a_fitting_is_carried_by_its_parts_pose_once() {
        let rest = vec![obj("boom", [0.0, 1.0, 0.0])];
        let m = pose::translation([0.0, 0.0, 5.0]);
        let posed = vec![Obj { origin: pose::point(&m, [0.0, 1.0, 0.0]), ..rest[0].clone() }];
        let (bodies, susp, rig) = (HashMap::new(), HashMap::new(), Value::Null);
        let cx = Cx { susp: &susp, rig: &rig, objs: &posed, hl: None, hot_handle: None, bodies: &bodies, posed: true, mats: &[m], rest: &rest };
        // a fitting 0.5 m above the part's origin stands 0.5 above it, five metres along with the part: not ten
        let at = cx.place("boom", [0.0, 0.5, 0.0]).unwrap();
        assert!((at[0]).abs() < 1e-5 && (at[1] - 1.5).abs() < 1e-5 && (at[2] - 5.0).abs() < 1e-5, "{:?}", at);
        // at rest (no matrices, the parts as modelled) it is just the origin plus the offset
        let cx0 = Cx { susp: &susp, rig: &rig, objs: &rest, hl: None, hot_handle: None, bodies: &bodies, posed: false, mats: &[], rest: &rest };
        assert_eq!(cx0.place("boom", [0.0, 0.5, 0.0]), Some([0.0, 1.5, 0.0]));
        // a caller with no separate rest list gets the same answer from objs
        let cx1 = Cx { susp: &susp, rig: &rig, objs: &rest, hl: None, hot_handle: None, bodies: &bodies, posed: false, mats: &[], rest: &[] };
        assert_eq!(cx1.place("boom", [0.0, 0.5, 0.0]), Some([0.0, 1.5, 0.0]));
        assert_eq!(cx.place("nothing", [0.0; 3]), None);
    }
}

#[cfg(test)]
mod posed_pick_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_rows_owner_is_the_body_whose_frame_it_is_drawn_in() {
        let item = json!({"body": [{"name": "hull"}, {"name": "arm"}], "joint": [{"name": "j", "parent": "hull", "child": "arm"}], "seat": [{"body": "arm"}], "hitch": [{}], "plane": [{"parent": "arm", "child": "hull"}]});
        assert_eq!(owner_body(&item, "joint", 0).as_deref(), Some("hull"));
        assert_eq!(owner_body(&item, "seat", 0).as_deref(), Some("arm"));
        assert_eq!(owner_body(&item, "hitch", 0).as_deref(), Some("hull"), "a row with no body is on the first");
        assert_eq!(owner_body(&item, "plane", 0).as_deref(), Some("arm"));
        assert_eq!(owner_body(&item, "hose", 0), None);
    }

    #[test]
    fn a_marker_is_picked_where_the_pose_put_it() {
        let item = json!({"body": [{"name": "hull"}, {"name": "arm"}], "seat": [{"body": "arm", "eye": [0.0, 1.0, 0.0]}]});
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let cam = Camera::new();
        let mut bodies: HashMap<String, Mat> = HashMap::new();
        bodies.insert("arm".into(), pose::translation([2.0, 0.0, 0.0]));
        let ms = vec![Marker { table: "seat", index: 0, at: [0.0, 1.0, 0.0] }];
        let there = cam.project([2.0, 1.0, 0.0], rect).unwrap();
        assert!(marker_at_posed(&ms, &item, &bodies, &cam, rect, there, 5.0).is_some(), "found where the arm carried it");
        let rest = cam.project([0.0, 1.0, 0.0], rect).unwrap();
        assert!(marker_at_posed(&ms, &item, &bodies, &cam, rect, rest, 5.0).is_none(), "not where it was modelled");
    }
}

#[cfg(test)]
mod posed_arc_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_joints_arc_is_clicked_where_the_pose_carried_its_parent() {
        let item = json!({"body": [{"name": "hull"}, {"name": "arm"}], "joint": [{"name": "j", "kind": "hinge", "parent": "hull", "child": "arm", "at": [0.0, 1.0, 0.0], "axis": [1, 0, 0], "min_deg": -40, "max_deg": 40}]});
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let cam = Camera::new();
        let polys = travel_polys(&item["joint"][0]);
        let on = cam.project(polys[0][1], rect).unwrap();
        assert_eq!(arc_hit(&item, &cam, rect, on, 4.0), Some(0));
        let mut bodies: HashMap<String, Mat> = HashMap::new();
        bodies.insert("hull".into(), pose::translation([3.0, 0.0, 0.0]));
        assert_eq!(arc_hit_posed(&item, Some(&bodies), &cam, rect, on, 4.0), None, "not where it was modelled");
        let moved = cam.project(add(polys[0][1], [3.0, 0.0, 0.0]), rect).unwrap();
        assert_eq!(arc_hit_posed(&item, Some(&bodies), &cam, rect, moved, 4.0), Some(0));
    }
}
