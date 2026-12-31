//! The 3D view: a game-frame scene (x = left, y = up, z = forward, metres) drawn with OpenGL inside an egui panel.
//! The backend's `State.scene` + `State.geom` are turned into a flat triangle soup (position, normal, colour) with one draw range per part.
use eframe::egui::{self, Pos2, Rect};
use eframe::glow::{self, HasContext};
use serde_json::Value;
use std::sync::{Arc, Mutex};

pub type V3 = [f32; 3];

// ---- small vector / matrix helpers (column-major 4x4, like OpenGL) ----
pub fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
pub fn add(a: V3, b: V3) -> V3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
pub fn mul(a: V3, k: f32) -> V3 { [a[0] * k, a[1] * k, a[2] * k] }
pub fn dot(a: V3, b: V3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
pub fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
pub fn norm(a: V3) -> V3 { let l = dot(a, a).sqrt().max(1e-12); mul(a, 1.0 / l) }
fn mat_mul(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    let mut r = [0.0; 16];
    for c in 0..4 { for rw in 0..4 { for k in 0..4 { r[c * 4 + rw] += a[k * 4 + rw] * b[c * 4 + k]; } } }
    r
}
fn perspective(fovy: f32, aspect: f32, n: f32, f: f32) -> [f32; 16] {
    let t = 1.0 / (fovy / 2.0).tan();
    let mut m = [0.0; 16];
    m[0] = t / aspect; m[5] = t; m[10] = (f + n) / (n - f); m[11] = -1.0; m[14] = 2.0 * f * n / (n - f);
    m
}
fn look_at(eye: V3, at: V3, up: V3) -> [f32; 16] {
    let f = norm(sub(at, eye));
    let s = norm(cross(f, up));
    let u = cross(s, f);
    [s[0], u[0], -f[0], 0.0, s[1], u[1], -f[1], 0.0, s[2], u[2], -f[2], 0.0, -dot(s, eye), -dot(u, eye), dot(f, eye), 1.0]
}

/// An orbit camera around `target`.
#[derive(Clone)]
pub struct Camera { pub target: V3, pub yaw: f32, pub pitch: f32, pub dist: f32, /// Set in the cab view: the eye stays here while orbit and zoom turn the head.
    pub head: Option<V3>,
    /// A body's matrix while the machine is posed: what is given to `project` and what `ray` returns is in that body's rest frame, so a handle or a pick on a posed part is worked out where the part was modelled.
    pub frame: Option<[f32; 16]> }
impl Camera {
    pub fn new() -> Self { Camera { target: [0.0, 1.0, 0.0], yaw: 0.6, pitch: 0.35, dist: 9.0, head: None, frame: None } }
    /// This camera seeing a body's rest frame as the pose carries it (None or the identity: as it is).
    pub fn in_frame(&self, m: Option<[f32; 16]>) -> Camera { let mut c = self.clone(); c.frame = m.filter(|m| !super::pose::is_identity(m)); c }
    /// The eye in the frame the camera is in.
    pub fn eye_local(&self) -> V3 { match &self.frame { Some(m) => super::pose::point(&super::pose::inverse_rigid(m), self.eye()), None => self.eye() } }
    pub fn eye(&self) -> V3 {
        let (cp, sp) = (self.pitch.cos(), self.pitch.sin());
        add(self.target, mul([cp * self.yaw.sin(), sp, cp * self.yaw.cos()], self.dist))
    }
    const FOV: f32 = 0.7854; // 45 degrees
    pub fn view_proj(&self, aspect: f32) -> [f32; 16] {
        let near = (self.dist * 0.02).max(0.02);
        mat_mul(&perspective(Self::FOV, aspect, near, self.dist * 50.0 + 200.0), &look_at(self.eye(), self.target, [0.0, 1.0, 0.0]))
    }
    /// The unit vectors the camera looks along, and its right / up.
    pub fn basis(&self) -> (V3, V3, V3) {
        let f = norm(sub(self.target, self.eye()));
        let r = norm(cross(f, [0.0, 1.0, 0.0]));
        (f, r, cross(r, f))
    }
    /// Sit the camera at `eye` looking along +z (the machine's front); orbiting then turns the head, not the model.
    pub fn cab(&mut self, eye: V3) { self.dist = 0.5; self.yaw = std::f32::consts::PI; self.pitch = 0.0; self.head = Some(eye); self.keep_head(); }
    fn keep_head(&mut self) { if let Some(h) = self.head { let (cp, sp) = (self.pitch.cos(), self.pitch.sin()); self.target = sub(h, mul([cp * self.yaw.sin(), sp, cp * self.yaw.cos()], self.dist)); } }
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx * 0.008;
        self.pitch = (self.pitch + dy * 0.008).clamp(-1.5, 1.5);
        self.keep_head();
    }
    /// Panning: by default the step grows with the distance to the target (a close camera pans slowly); `by_distance = false` pans as if the camera stood `PAN_STEADY_DIST` away.
    pub const PAN_STEADY_DIST: f32 = 10.0;
    pub fn pan(&mut self, dx: f32, dy: f32, height_px: f32, by_distance: bool) {
        self.head = None;
        let (_, r, u) = self.basis();
        let reach = if by_distance { self.dist } else { Self::PAN_STEADY_DIST };
        let k = 2.0 * reach * (Self::FOV / 2.0).tan() / height_px;
        self.target = add(self.target, add(mul(r, -dx * k), mul(u, dy * k)));
    }
    pub fn zoom(&mut self, scroll: f32) { self.dist = (self.dist * (-scroll * 0.0015).exp()).clamp(0.05, 2000.0);  self.keep_head(); }
    /// Put the whole box in view: the narrower of the two view angles decides how far back the camera stands.
    pub fn frame(&mut self, b: [V3; 2], aspect: f32) {
        self.head = None;
        self.target = mul(add(b[0], b[1]), 0.5);
        let r = dot(sub(b[1], b[0]), sub(b[1], b[0])).sqrt() * 0.5;
        let half = (Self::FOV / 2.0).tan();
        let limiting = half.min(half * aspect.max(0.1)).atan();
        self.dist = (r / limiting.sin()).max(0.5) * 1.05;
    }
    /// A world point on the screen (None behind the camera).
    pub fn project(&self, p: V3, rect: Rect) -> Option<Pos2> {
        let p = match &self.frame { Some(m) => super::pose::point(m, p), None => p };
        let m = self.view_proj(rect.width() / rect.height().max(1.0));
        let c = [0, 1, 2, 3].map(|r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r]);
        if c[3] <= 1e-4 { return None; }
        Some(Pos2::new(rect.left() + (c[0] / c[3] * 0.5 + 0.5) * rect.width(), rect.top() + (0.5 - c[1] / c[3] * 0.5) * rect.height()))
    }
    /// The ray under a screen point: (origin, unit direction).
    pub fn ray(&self, pt: Pos2, rect: Rect) -> (V3, V3) {
        let (f, r, u) = self.basis();
        let t = (Self::FOV / 2.0).tan();
        let nx = (pt.x - rect.center().x) / (rect.height() * 0.5);
        let ny = (rect.center().y - pt.y) / (rect.height() * 0.5);
        let (o, d) = (self.eye(), norm(add(f, add(mul(r, nx * t), mul(u, ny * t)))));
        match &self.frame { Some(m) => { let inv = super::pose::inverse_rigid(m); let o2 = super::pose::point(&inv, o); (o2, norm(sub(super::pose::point(&inv, add(o, d)), o2))) } None => (o, d) }
    }
}

/// `[model] axes` and `offset`: where the model's own x, y and z point in the item's frame, and where its origin stands there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Xf { pub ax: [V3; 3], pub off: V3,
    /// Where an unturned packed part's own x, y and z point in the item's frame: `[model] axes` alone. For a .blend scene this is not `ax`, which also holds the
    /// Blender-to-game step: the exporter writes a part's vertices in the game's axes already.
    pub part: [V3; 3] }
impl Xf {
    pub fn from_item(item: &Value) -> Option<Xf> {
        let m = &item["model"];
        let dir = |s: &str| -> Option<V3> { Some(match s { "left" => [1.0, 0.0, 0.0], "right" => [-1.0, 0.0, 0.0], "up" => [0.0, 1.0, 0.0], "down" => [0.0, -1.0, 0.0], "forward" => [0.0, 0.0, 1.0], "back" => [0.0, 0.0, -1.0], _ => return None }) };
        let ax: [V3; 3] = match m["axes"].as_array().map(|a| a.iter().map(|x| x.as_str().and_then(dir)).collect::<Vec<_>>()) {
            Some(v) if v.len() == 3 && v.iter().all(|x| x.is_some()) => [v[0].unwrap(), v[1].unwrap(), v[2].unwrap()],
            _ => [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        };
        let off = match m["offset"].as_array() { Some(a) if a.len() == 3 => [0, 1, 2].map(|i| a[i].as_f64().unwrap_or(0.0) as f32), _ => [0.0; 3] };
        // `rot_deg` turns the model further about the item's axes, after `axes` (a box's rot_deg order)
        let rot = match m["rot_deg"].as_array() { Some(a) if a.len() == 3 => [0, 1, 2].map(|i| a[i].as_f64().unwrap_or(0.0) as f32), _ => [0.0; 3] };
        let ax = if rot == [0.0; 3] { ax } else { ax.map(|v| super::overlays::rot_xyz(v, rot)) };
        if ax.iter().zip([[1.0f32, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]).all(|(a, b)| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-6)) && off == [0.0; 3] { None } else { Some(Xf { ax, off, part: ax }) }
    }
    /// The transform a scene needs to stand in the item's frame: the Blender-to-game step first when the scene came from a .blend (its forward axis, scale and
    /// shift), then `[model] axes/offset`.
    pub fn for_scene(scene: &Value, project: &Value) -> Option<Xf> {
        let item = Self::from_item(&project["item"]);
        if scene["frame"] != "blender" { return item; }
        let src = &project["source"];
        let k = src["scale"].as_f64().filter(|k| *k != 0.0).unwrap_or(1.0) as f32;
        let sh = match src["shift"].as_array() { Some(a) if a.len() == 3 => [0, 1, 2].map(|i| a[i].as_f64().unwrap_or(0.0) as f32), _ => [0.0; 3] };
        let (fx, fy) = match src["forward"].as_str().unwrap_or("NEG_Y") { "POS_Y" => (0.0f32, 1.0f32), "NEG_X" => (-1.0, 0.0), "POS_X" => (1.0, 0.0), _ => (0.0, -1.0) };
        let (lx, ly) = (-fy, fx);
        // game x = (x lx + y ly) k, game y = z k, game z = (x fx + y fy) k, then the shift
        let blend = Xf { ax: [[lx * k, 0.0, fx * k], [ly * k, 0.0, fy * k], [0.0, k, 0.0]], off: sh, part: FRAME_ID };
        Some(match item { None => blend, Some(t) => Xf { ax: [t.lin(blend.ax[0]), t.lin(blend.ax[1]), t.lin(blend.ax[2])], off: t.point(sh), part: t.ax } })
    }
    /// The model's own x, y and z as unit directions in the item's frame.
    pub fn axes(&self) -> [V3; 3] { [norm(self.ax[0]), norm(self.ax[1]), norm(self.ax[2])] }
    pub fn lin(&self, p: V3) -> V3 { [0, 1, 2].map(|c| p[0] * self.ax[0][c] + p[1] * self.ax[1][c] + p[2] * self.ax[2][c]) }
    /// A way given in an unturned part's own axes, in the item's frame (see `part`).
    pub fn part_lin(&self, p: V3) -> V3 { [0, 1, 2].map(|c| p[0] * self.part[0][c] + p[1] * self.part[1][c] + p[2] * self.part[2][c]) }
    pub fn point(&self, p: V3) -> V3 { add(self.lin(p), self.off) }
    /// The model's own point that lands on `p` in the item's frame (the axes are turns and flips, so each is its own inverse direction).
    pub fn unpoint(&self, p: V3) -> V3 { let q = sub(p, self.off); [0, 1, 2].map(|k| { let a = self.ax[k]; dot(q, a) / dot(a, a).max(1e-12) }) }
    /// A mirroring axes choice turns triangles inside out: their normals must flip.
    pub fn mirrors(&self) -> bool { dot(cross(self.ax[0], self.ax[1]), self.ax[2]) < 0.0 }
}

#[derive(Clone, Debug)]
pub struct Obj { pub name: String, pub parent: Option<String>, pub first: usize, pub count: usize, pub bbox: [V3; 2], pub origin: V3, pub aim: V3, pub len: f32,
    /// The part's own axes in the item frame (its node's turn, then `[model] axes`): what a point or way given "in that part's frame, the model's axes" (a lamp's `at` and `aim`, a hose fitting) is carried by. Columns: the part's x, y and z.
    pub frame: [V3; 3],
    /// The scene gave the part's turn (a packed model's parts do; a .blend scan's do not): its +z is then known, and a ram half is laid along it as the game lays it.
    pub turned: bool }
/// The frame of a part with no turn in a model with the item's own axes.
pub const FRAME_ID: [V3; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
impl Obj {
    /// A point or way given in the part's frame (the model's axes), as a vector in the item frame.
    pub fn to_item(&self, v: V3) -> V3 { [0, 1, 2].map(|c| v[0] * self.frame[0][c] + v[1] * self.frame[1][c] + v[2] * self.frame[2][c]) }
    /// Back: a vector in the item frame as the part's own (its axes are unit and square to each other, so the inverse is the transpose).
    pub fn from_item(&self, v: V3) -> V3 { self.frame.map(|a| v[0] * a[0] + v[1] * a[1] + v[2] * a[2]) }
}

/// What a ray found: the part, how far along the ray, and the surface's normal there (item frame).
#[derive(Clone, Copy, Debug)]
pub struct Hit { pub obj: usize, pub t: f32, pub normal: V3 }

/// A material as the backend names it: what slot it is in, which paint area (if any) colours it, and its colour as exported.
#[derive(Clone, Debug, PartialEq)]
pub struct MatInfo { pub name: String, pub slot: String, pub area: String, pub color: V3 }

/// The scene as a flat triangle soup: 9 floats a vertex (position, face normal, colour), `Obj` marks each part's range.
#[derive(Default)]
pub struct Scene { pub objects: Vec<Obj>, pub soup: Vec<f32>, pub bounds: Option<[V3; 2]>, pub generation: u64, pub mats: Vec<MatInfo>, tri_mat: Vec<u32>, applied: Vec<V3>, pub hidden: std::collections::HashSet<usize>, pub excluded: std::collections::HashSet<usize>, pub obj_sig: u64 }

fn v3_of(x: &Value) -> Option<V3> { let a = x.as_array()?; if a.len() != 3 { return None; } Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32, a[2].as_f64()? as f32]) }
fn f32s(b: &[u8], off: usize, n: usize) -> Vec<f32> { (0..n).map(|i| f32::from_le_bytes(b[off + i * 4..off + i * 4 + 4].try_into().unwrap())).collect() }
fn u32s(b: &[u8], off: usize, n: usize) -> Vec<u32> { (0..n).map(|i| u32::from_le_bytes(b[off + i * 4..off + i * 4 + 4].try_into().unwrap())).collect() }

impl Scene {
    pub fn build(scene: &Value, geom: &[u8], generation: u64) -> Scene { Self::build_xf(scene, geom, generation, None) }

    /// The scene drawn through `[model] axes/offset` (the item's frame).
    pub fn build_xf(scene: &Value, geom: &[u8], generation: u64, xf: Option<Xf>) -> Scene {
        let mut out = Scene { generation, ..Default::default() };
        let mats: Vec<V3> = scene["materials"].as_array().map(|a| a.iter().map(|m| {
            let c = &m["color"]; [c[0].as_f64().unwrap_or(0.6) as f32, c[1].as_f64().unwrap_or(0.6) as f32, c[2].as_f64().unwrap_or(0.6) as f32]
        }).collect()).unwrap_or_default();
        out.mats = scene["materials"].as_array().map(|a| a.iter().enumerate().map(|(i, m)| MatInfo { name: m["name"].as_str().unwrap_or("").to_string(), slot: m["slot"].as_str().unwrap_or("").to_string(), area: m["area"].as_str().unwrap_or("").to_string(), color: mats.get(i).copied().unwrap_or([0.6; 3]) }).collect()).unwrap_or_default();
        out.applied = out.mats.iter().map(|m| m.color).collect();
        let (mut lo, mut hi) = ([1e9f32; 3], [-1e9f32; 3]);
        for o in scene["objects"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
            let (vo, vn) = (o["v"][0].as_u64().unwrap_or(0) as usize, o["v"][1].as_u64().unwrap_or(0) as usize);
            let (io, inn) = (o["i"][0].as_u64().unwrap_or(0) as usize, o["i"][1].as_u64().unwrap_or(0) as usize);
            if vo + vn * 12 > geom.len() || io + inn * 4 > geom.len() { continue; }
            let mut pos = f32s(geom, vo, vn * 3);
            if let Some(t) = &xf { for c in pos.chunks_mut(3) { let q = t.point([c[0], c[1], c[2]]); c.copy_from_slice(&q); } }
            let idx = u32s(geom, io, inn);
            let groups: Vec<(usize, usize, usize)> = match o["groups"].as_array() {
                Some(g) if !g.is_empty() => g.iter().map(|x| (x[0].as_u64().unwrap_or(0) as usize, x[1].as_u64().unwrap_or(0) as usize, x[2].as_i64().unwrap_or(-1).max(0) as usize)).collect(),
                _ => vec![(0, inn, usize::MAX)],
            };
            let first = out.soup.len() / 9;
            for (start, n, m) in groups {
                let col = mats.get(m).copied().unwrap_or([0.6, 0.6, 0.62]);
                let end = (start + n).min(idx.len());
                let mut k = start;
                while k + 2 < end + 0 && k + 3 <= end {
                    let p: Vec<V3> = (0..3).map(|j| { let i = idx[k + j] as usize * 3; if i + 2 < pos.len() { [pos[i], pos[i + 1], pos[i + 2]] } else { [0.0; 3] } }).collect();
                    let mut nrm = norm(cross(sub(p[1], p[0]), sub(p[2], p[0])));
                    if xf.map_or(false, |t| t.mirrors()) { nrm = mul(nrm, -1.0); }
                    for v in &p { out.soup.extend_from_slice(v); out.soup.extend_from_slice(&nrm); out.soup.extend_from_slice(&col); }
                    out.tri_mat.push(if m < out.mats.len() { m as u32 } else { u32::MAX });
                    k += 3;
                }
            }
            let count = out.soup.len() / 9 - first;
            let b = &o["bbox"];
            let mut bb = [[0, 1, 2].map(|a| b[0][a].as_f64().unwrap_or(0.0) as f32), [0, 1, 2].map(|a| b[1][a].as_f64().unwrap_or(0.0) as f32)];
            if let Some(t) = &xf {
                // all eight corners: a turned box's extent is not the two opposite corners'
                let cs: Vec<V3> = (0..8).map(|i| t.point([if i & 1 == 0 { bb[0][0] } else { bb[1][0] }, if i & 2 == 0 { bb[0][1] } else { bb[1][1] }, if i & 4 == 0 { bb[0][2] } else { bb[1][2] }])).collect();
                bb = [[0, 1, 2].map(|a| cs.iter().map(|c| c[a]).fold(f32::MAX, f32::min)), [0, 1, 2].map(|a| cs.iter().map(|c| c[a]).fold(f32::MIN, f32::max))];
            }
            if count > 0 { for a in 0..3 { lo[a] = lo[a].min(bb[0][a]); hi[a] = hi[a].max(bb[1][a]); } }
            let origin = v3_of(&o["origin"]).map(|p| xf.map_or(p, |t| t.point(p))).unwrap_or([(bb[0][0] + bb[1][0]) / 2.0, (bb[0][1] + bb[1][1]) / 2.0, (bb[0][2] + bb[1][2]) / 2.0]);
            // the way the game aims a part is its own +z, turned by the part's rotation; its length is its extent along that
            let aim = { let r = o["rot"].as_array().filter(|a| a.len() == 9); let a = r.map_or([0.0, 0.0, 1.0], |a| [a[2].as_f64().unwrap_or(0.0) as f32, a[5].as_f64().unwrap_or(0.0) as f32, a[8].as_f64().unwrap_or(1.0) as f32]); norm(xf.map_or(a, |t| t.part_lin(a))) };
            let len = { let l = &o["lbox"]; let lz = l[1][2].as_f64().zip(l[0][2].as_f64()).map(|(h, lo)| (h - lo) as f32).filter(|v| v.is_finite() && *v > 0.0 && *v < 1e6); lz.unwrap_or_else(|| (0..3).map(|i| aim[i].abs() * (bb[1][i] - bb[0][i])).sum()) };
            // the part's axes: its node's turn (row-major, so axis k is column k), then the model's axes into the item's
            let frame = { let r = o["rot"].as_array().filter(|a| a.len() == 9); let col = |k: usize| -> V3 { r.map_or(FRAME_ID[k], |a| [a[k].as_f64().unwrap_or(0.0) as f32, a[3 + k].as_f64().unwrap_or(0.0) as f32, a[6 + k].as_f64().unwrap_or(0.0) as f32]) }; [0, 1, 2].map(|k| xf.map_or(col(k), |t| t.part_lin(col(k)))) };
            out.objects.push(Obj { name: o["name"].as_str().unwrap_or("").to_string(), parent: o["parent"].as_str().map(|s| s.to_string()), first, count, bbox: bb, origin, aim, len, frame, turned: o["rot"].as_array().map_or(false, |a| a.len() == 9) });
        }
        // a .blend's empty nodes: parts with no geometry, so they show as dots and can be clicked like a built mod's marks
        for e in scene["empties"].as_array().into_iter().flatten().filter(|e| e["hidden"] != true) {
            let Some(loc) = v3_of(&e["loc"]) else { continue };
            let p = xf.map_or(loc, |t| t.point(loc));
            out.objects.push(Obj { name: e["name"].as_str().unwrap_or("").to_string(), parent: e["parent"].as_str().map(|s| s.to_string()), first: out.soup.len() / 9, count: 0, bbox: [p, p], origin: p, aim: [0.0, 0.0, 1.0], len: 0.0, frame: crate::native::viewport::FRAME_ID, turned: false });
        }
        if lo[0] < hi[0] { out.bounds = Some([lo, hi]); }
        out
    }

    /// Give materials new colours without rebuilding: only the triangles of a material whose colour changed are rewritten. True when anything changed (the view re-uploads).
    pub fn recolor(&mut self, cols: &[V3]) -> bool {
        let n = self.applied.len().min(cols.len());
        let changed: Vec<bool> = (0..self.applied.len()).map(|i| i < n && cols[i] != self.applied[i]).collect();
        if !changed.iter().any(|c| *c) { return false; }
        for (t, &m) in self.tri_mat.iter().enumerate() {
            if m != u32::MAX && changed[m as usize] { for v in 0..3 { let s = (t * 3 + v) * 9 + 6; self.soup[s..s + 3].copy_from_slice(&cols[m as usize]); } }
        }
        for (i, c) in changed.iter().enumerate() { if *c { self.applied[i] = cols[i]; } }
        self.generation += 1;
        true
    }

    /// Forget which colours are in the soup, so the next `recolor` writes them all again.
    /// The materials the given parts are made of (indices into `mats`), each once, in order.
    pub fn materials_of(&self, objs: &[usize]) -> Vec<usize> {
        let mut out: Vec<usize> = vec![];
        for &i in objs {
            let Some(o) = self.objects.get(i) else { continue };
            let (a, b) = (o.first / 3, (o.first + o.count) / 3);
            for t in a..b.min(self.tri_mat.len()) { let m = self.tri_mat[t]; if m != u32::MAX && !out.contains(&(m as usize)) { out.push(m as usize); } }
        }
        out
    }
    pub fn invalidate(&mut self) { self.applied = vec![[f32::NAN; 3]; self.applied.len()]; self.obj_sig = 0; }

    /// Colour each part by itself (`cols`: one per part, None keeps what it has), skipping the work when `sig` says nothing changed since the last call.
    pub fn recolor_objects(&mut self, cols: &[Option<V3>], sig: u64) -> bool {
        if sig == self.obj_sig { return false; }
        self.obj_sig = sig;
        for (o, c) in self.objects.iter().zip(cols) { if let Some(c) = c { for v in o.first..o.first + o.count { let s = v * 9 + 6; if s + 3 <= self.soup.len() { self.soup[s..s + 3].copy_from_slice(c); } } } }
        self.applied = vec![[f32::NAN; 3]; self.applied.len()];
        self.generation += 1;
        true
    }

    /// The nearest part under a ray (Moller-Trumbore over each part's triangles, its box first).
    pub fn pick(&self, o: V3, d: V3) -> Option<usize> { self.pick_hit(o, d).map(|h| h.obj) }

    /// The nearest part under a ray and how far along the ray it is hit.
    pub fn pick_t(&self, o: V3, d: V3) -> Option<(usize, f32)> { self.pick_hit(o, d).map(|h| (h.obj, h.t)) }

    /// The nearest surface under a ray: part, distance and the face's normal.
    pub fn pick_hit(&self, o: V3, d: V3) -> Option<Hit> { self.pick_hit_posed(o, d, None) }

    /// The same, with each part posed by its matrix: the ray goes into the part's own frame, the normal comes back out.
    pub fn pick_hit_posed(&self, o: V3, d: V3, mats: Option<&[super::pose::Mat]>) -> Option<Hit> {
        let mut best: Option<Hit> = None;
        for (oi, ob) in self.objects.iter().enumerate() {
            if self.hidden.contains(&oi) || self.excluded.contains(&oi) { continue; }
            let m = mats.and_then(|ms| ms.get(oi)).filter(|m| !super::pose::is_identity(m)).copied();
            let (o, d) = match &m { Some(m) => { let inv = super::pose::inverse_rigid(m); (super::pose::point(&inv, o), super::pose::dir(&inv, d)) } None => (o, d) };
            if ob.count == 0 || !ray_box(o, d, ob.bbox) { continue; }
            for t in 0..ob.count / 3 {
                let at = |j: usize| { let s = (ob.first + t * 3 + j) * 9; [self.soup[s], self.soup[s + 1], self.soup[s + 2]] };
                if let Some(h) = ray_tri(o, d, at(0), at(1), at(2)) { if best.map_or(true, |b| h < b.t) { let s = (ob.first + t * 3) * 9; let n = [self.soup[s + 3], self.soup[s + 4], self.soup[s + 5]]; best = Some(Hit { obj: oi, t: h, normal: m.map_or(n, |m| super::pose::dir(&m, n)) }); } }
            }
        }
        best
    }
}

fn ray_box(o: V3, d: V3, b: [V3; 2]) -> bool {
    let (mut t0, mut t1) = (0.0f32, f32::MAX);
    for a in 0..3 {
        if d[a].abs() < 1e-9 { if o[a] < b[0][a] || o[a] > b[1][a] { return false; } continue; }
        let (mut u, mut v) = ((b[0][a] - o[a]) / d[a], (b[1][a] - o[a]) / d[a]);
        if u > v { std::mem::swap(&mut u, &mut v); }
        t0 = t0.max(u); t1 = t1.min(v);
        if t0 > t1 { return false; }
    }
    true
}
fn ray_tri(o: V3, d: V3, a: V3, b: V3, c: V3) -> Option<f32> {
    let (e1, e2) = (sub(b, a), sub(c, a));
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-12 { return None; }
    let inv = 1.0 / det;
    let s = sub(o, a);
    let u = dot(s, p) * inv;
    if !(0.0..=1.0).contains(&u) { return None; }
    let q = cross(s, e1);
    let v = dot(d, q) * inv;
    if v < 0.0 || u + v > 1.0 { return None; }
    let t = dot(e2, q) * inv;
    if t > 1e-5 { Some(t) } else { None }
}

// ---- the GL side ----
const VS: &str = "#version 140
in vec3 aPos; in vec3 aNrm; in vec3 aCol;
uniform mat4 uVP;
uniform mat4 uModel;
out vec3 vNrm; out vec3 vCol;
void main(){ vNrm = mat3(uModel) * aNrm; vCol = aCol; gl_Position = uVP * uModel * vec4(aPos, 1.0); }";
const FS: &str = "#version 140
in vec3 vNrm; in vec3 vCol;
uniform vec3 uLight; uniform vec3 uTint; uniform float uMix;
out vec4 o;
void main(){
  vec3 n = normalize(vNrm);
  float k = max(dot(n, normalize(uLight)), 0.0) * 0.62 + (n.y * 0.5 + 0.5) * 0.30 + 0.12;
  vec3 c = vCol * k;
  o = vec4(mix(c, uTint, uMix), 1.0);
}";

pub struct Gl { gl: Arc<glow::Context>, prog: glow::Program, vao: glow::VertexArray, vbo: glow::Buffer, nverts: i32,
    /// Which model the buffer holds (`Draw::key`): the buffer is filled again whenever a frame brings another one, so a frame whose drawing was skipped
    /// (its rect clipped away, the context not made yet) loses nothing, and the next frame catches up.
    key: Option<u64> }
/// One frame of the 3D view. `models` (one matrix per part, in `ranges` order) poses the parts; None draws the model as modelled.
pub struct Draw { pub vp: [f32; 16], pub light: V3, pub hi: Vec<(usize, usize, [f32; 16])>, /// The model's vertices (shared, not copied each frame) and a number that changes whenever they do.
    pub soup: Arc<Vec<f32>>, pub key: u64, pub models: Option<Vec<[f32; 16]>>, pub ranges: Vec<(usize, usize)> }

impl Gl {
    pub fn new(gl: Arc<glow::Context>) -> Result<Gl, String> {
        unsafe {
            let prog = gl.create_program()?;
            for (ty, src) in [(glow::VERTEX_SHADER, VS), (glow::FRAGMENT_SHADER, FS)] {
                let s = gl.create_shader(ty)?;
                gl.shader_source(s, src);
                gl.compile_shader(s);
                if !gl.get_shader_compile_status(s) { return Err(format!("shader: {}", gl.get_shader_info_log(s))); }
                gl.attach_shader(prog, s);
            }
            gl.link_program(prog);
            if !gl.get_program_link_status(prog) { return Err(format!("link: {}", gl.get_program_info_log(prog))); }
            let vao = gl.create_vertex_array()?;
            let vbo = gl.create_buffer()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            for (i, name) in ["aPos", "aNrm", "aCol"].iter().enumerate() {
                if let Some(loc) = gl.get_attrib_location(prog, name) {
                    gl.enable_vertex_attrib_array(loc);
                    gl.vertex_attrib_pointer_f32(loc, 3, glow::FLOAT, false, 36, (i * 12) as i32);
                }
            }
            gl.bind_vertex_array(None);
            Ok(Gl { gl, prog, vao, vbo, nverts: 0, key: None })
        }
    }

    pub fn paint(&mut self, d: &Draw) {
        let gl = &self.gl;
        unsafe {
            if self.key != Some(d.key) {
                let v = &d.soup;
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 4), glow::STATIC_DRAW);
                self.nverts = (v.len() / 9) as i32;
                self.key = Some(d.key);
            }
            if self.nverts == 0 { return; }
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.clear(glow::DEPTH_BUFFER_BIT);
            gl.disable(glow::CULL_FACE);
            gl.use_program(Some(self.prog));
            gl.uniform_matrix_4_f32_slice(gl.get_uniform_location(self.prog, "uVP").as_ref(), false, &d.vp);
            gl.uniform_3_f32(gl.get_uniform_location(self.prog, "uLight").as_ref(), d.light[0], d.light[1], d.light[2]);
            gl.uniform_3_f32(gl.get_uniform_location(self.prog, "uTint").as_ref(), 0.18, 0.83, 0.63);
            gl.bind_vertex_array(Some(self.vao));
            gl.uniform_1_f32(gl.get_uniform_location(self.prog, "uMix").as_ref(), 0.0);
            let um = gl.get_uniform_location(self.prog, "uModel");
            let ident: [f32; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
            match &d.models {
                Some(models) => for (i, (first, count)) in d.ranges.iter().enumerate() {
                    if *count == 0 || first + count > self.nverts as usize { continue; }
                    gl.uniform_matrix_4_f32_slice(um.as_ref(), false, models.get(i).unwrap_or(&ident));
                    gl.draw_arrays(glow::TRIANGLES, *first as i32, *count as i32);
                },
                None => { gl.uniform_matrix_4_f32_slice(um.as_ref(), false, &ident); gl.draw_arrays(glow::TRIANGLES, 0, self.nverts); }
            }
            for (first, count, model) in &d.hi {
                if first + count > self.nverts as usize { continue; }
                gl.uniform_matrix_4_f32_slice(um.as_ref(), false, model);
                gl.uniform_1_f32(gl.get_uniform_location(self.prog, "uMix").as_ref(), 0.55);
                gl.draw_arrays(glow::TRIANGLES, *first as i32, *count as i32);
            }
            gl.bind_vertex_array(None);
            gl.use_program(None);
            gl.disable(glow::DEPTH_TEST);
        }
    }
}

pub type SharedGl = Arc<Mutex<Option<Gl>>>;

/// Put the 3D view into `rect`: a paint callback that draws the scene and leaves egui's own state alone.
pub fn callback(rect: Rect, gl: SharedGl, d: Draw) -> egui::PaintCallback {
    let d = Mutex::new(Some(d));
    egui::PaintCallback { rect, callback: Arc::new(eframe::egui_glow::CallbackFn::new(move |_info, _painter| {
        if let (Some(d), Some(g)) = (d.lock().unwrap().take(), gl.lock().unwrap().as_mut()) { g.paint(&d); }
    })) }
}

#[cfg(test)]
mod frame_tests {
    use super::*;

    #[test]
    fn a_camera_in_a_posed_frame_sees_rest_points_where_the_pose_put_them_and_its_rays_come_back_to_rest() {
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let cam = Camera::new();
        let m = super::super::pose::translation([1.5, 0.0, 0.5]);
        let moved = cam.in_frame(Some(m));
        let rest = [0.0f32, 1.0, 0.0];
        let seen = moved.project(rest, rect).unwrap();
        let direct = cam.project([1.5, 1.0, 0.5], rect).unwrap();
        assert!(seen.distance(direct) < 1e-3, "{:?} {:?}", seen, direct);
        // the ray under that pixel passes through the rest point in the rest frame
        let (o, d) = moved.ray(seen, rect);
        let t = dot(sub(rest, o), d);
        let near = add(o, mul(d, t));
        assert!(dot(sub(near, rest), sub(near, rest)) < 1e-6, "{:?}", near);
        // no frame, or the identity: the camera as it is
        assert!(cam.in_frame(Some(super::super::pose::IDENT)).frame.is_none());
    }
}

#[cfg(test)]
mod blend_part_tests {
    use super::*;
    use serde_json::json;
    /// The exporter writes a .blend part's vertices in the game's axes with no turn, so a lamp's offset on it is the item's own: the Blender-to-game step
    /// (its forward axis, its scale) that carries the scene's points must not touch it.
    #[test] fn a_blend_parts_frame_is_the_items_own() {
        for fwd in ["NEG_X", "NEG_Y", "POS_X", "POS_Y"] {
            let scene = json!({"frame": "blender", "objects": [{"name": "body", "origin": [0.0, 0.0, 1.0], "v": [0, 0], "i": [0, 0], "groups": [], "bbox": [[0, 0, 0], [1, 1, 1]]}]});
            let project = json!({"source": {"kind": "blend", "forward": fwd, "scale": 2.0}, "item": {}});
            let sc = Scene::build_xf(&scene, &[], 1, Xf::for_scene(&scene, &project));
            let o = &sc.objects[0];
            assert_eq!(o.to_item([0.1, 0.2, 0.3]), [0.1, 0.2, 0.3], "{}", fwd);
            assert_eq!(o.aim, [0.0, 0.0, 1.0], "{}", fwd);
            assert_eq!(o.origin, [0.0, 2.0, 0.0], "the part itself still goes through the step");
        }
    }
}
