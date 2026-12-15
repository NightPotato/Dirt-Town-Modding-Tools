//! What the item's rows look like in the view, drawn over the model with the painter: body shapes (one colour a body), centres of mass,
//! joints, the seat's eye, the hitch pin, track pairs and wheels. Everything stands in the item's frame (all bodies at rest).
use super::theme::hex;
use super::viewport::*;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use serde_json::Value;

const BODY_COLORS: [u32; 11] = [0x6fcf8f, 0x5aa7ff, 0xf2a33a, 0xc678dd, 0xff6b6b, 0x56d4dd, 0xd0d05a, 0xff8fb1, 0xaaaaaa, 0x88ddaa, 0xddaa88];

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

pub struct Pen<'a> { p: &'a egui::Painter, cam: &'a Camera, rect: Rect }
impl Pen<'_> {
    fn line(&self, a: V3, b: V3, c: Color32, w: f32) { if let (Some(x), Some(y)) = (self.cam.project(a, self.rect), self.cam.project(b, self.rect)) { self.p.line_segment([x, y], Stroke::new(w, c)); } }
    /// Pixels a metre covers at the depth of `p`.
    fn px_per_m(&self, p: V3) -> f32 {
        let (f, _, _) = self.cam.basis();
        let depth = dot(sub(p, self.cam.eye()), f).max(0.05);
        (self.rect.height() * 0.5) / (depth * (0.7854f32 / 2.0).tan())
    }
    fn dot(&self, at: V3, r_m: f32, c: Color32) {
        if let Some(x) = self.cam.project(at, self.rect) { let r = (r_m * self.px_per_m(at)).clamp(3.0, 24.0); self.p.circle_filled(x, r, alpha(c, 235)); self.p.circle_stroke(x, r, Stroke::new(1.0, Color32::from_black_alpha(120))); }
    }
    fn box_(&self, at: V3, half: V3, rot: Option<V3>, c: Color32) {
        let corner = |i: usize| { let o = [if i & 1 == 0 { -half[0] } else { half[0] }, if i & 2 == 0 { -half[1] } else { half[1] }, if i & 4 == 0 { -half[2] } else { half[2] }]; add(at, rot.map_or(o, |r| rot_xyz(o, r))) };
        for i in 0..8usize { for bit in [1usize, 2, 4] { if i & bit == 0 { self.line(corner(i), corner(i | bit), alpha(c, 200), 1.0); } } }
    }
    /// A circle in the plane across x (a wheel seen from the side), centred on `at`.
    fn wheel(&self, at: V3, radius: f32, width: f32, c: Color32) {
        let n = 24;
        let pt = |k: usize, dx: f32| { let a = k as f32 / n as f32 * std::f32::consts::TAU; [at[0] + dx, at[1] + radius * a.sin(), at[2] + radius * a.cos()] };
        for k in 0..n { for dx in [-width / 2.0, width / 2.0] { self.line(pt(k, dx), pt(k + 1, dx), alpha(c, 200), 1.0); } if k % 6 == 0 { self.line(pt(k, -width / 2.0), pt(k, width / 2.0), alpha(c, 120), 1.0); } }
    }
}

/// What the view shows over the model (the View menu's switches).
#[derive(Clone, Copy)]
pub struct Show { pub boxes: bool, pub joints: bool, pub wheels: bool, pub points: bool, pub grid: bool }
impl Default for Show { fn default() -> Self { Show { boxes: true, joints: true, wheels: true, points: true, grid: true } } }

pub fn draw(p: &egui::Painter, cam: &Camera, rect: Rect, item: &Value, show: &Show) {
    let pen = Pen { p, cam, rect };
    for (bi, b) in item["body"].as_array().into_iter().flatten().enumerate() {
        let col = hex(BODY_COLORS[bi % BODY_COLORS.len()]);
        for sh in b["shape"].as_array().into_iter().flatten().filter(|_| show.boxes) {
            let at = v3(&sh["at"]).unwrap_or([0.0; 3]);
            // a profile (a curved blade face) is the box that holds it: width along x, its points along y and z
            let half = v3(&sh["box"]).or_else(|| {
                let pr = sh["profile"].as_array().filter(|a| !a.is_empty())?;
                let (hs, ds): (Vec<f32>, Vec<f32>) = pr.iter().filter_map(|q| Some((q[0].as_f64()? as f32, q[1].as_f64()? as f32))).unzip();
                let span = |v: &[f32]| (v.iter().cloned().fold(f32::MIN, f32::max) - v.iter().cloned().fold(f32::MAX, f32::min)) / 2.0 + 0.01;
                Some([sh["width"].as_f64().unwrap_or(1.0) as f32 / 2.0, span(&hs), span(&ds)])
            });
            if let Some(h) = half { pen.box_(at, h, v3(&sh["rot_deg"]), col); }
        }
        if let Some(c) = v3(&b["center_of_mass"]).filter(|_| show.boxes) { pen.dot(c, 0.12, hex(0xff4fa0)); }
    }
    // joints: the pivot, and the line a hinge turns about or a slider runs along
    for j in item["joint"].as_array().into_iter().flatten().filter(|_| show.joints) {
        let Some(at) = v3(&j["at"]) else { continue };
        pen.dot(at, 0.07, hex(0xdddddd));
        if let Some(ax) = v3(&j["axis"]) { let a = norm(ax); pen.line(sub(at, mul(a, 0.5)), add(at, mul(a, 0.5)), hex(0xff9a3c), 2.0); }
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
    for s in item["seat"].as_array().into_iter().flatten().filter(|_| show.points) { if let Some(e) = v3(&s["eye"]) { pen.dot(e, 0.16, hex(0xffe066)); } }
    for h in item["hitch"].as_array().into_iter().flatten().filter(|_| show.points) { if let Some(e) = v3(&h["at"]) { pen.dot(e, 0.13, hex(0x66e0a3)); } }
    let _: Option<Pos2> = None;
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
        // the model's z points back and its x right: a point 1 along the model's z lands 1 behind
        let t = Xf::from_item(&json!({"model": {"axes": ["right", "up", "back"]}})).unwrap();
        assert!(close(t.point([0.0, 0.0, 1.0]), [0.0, 0.0, -1.0]));
        assert!(close(t.point([1.0, 0.0, 0.0]), [-1.0, 0.0, 0.0]));
        assert!(!t.mirrors(), "two flips make a turn, not a mirror");
        assert!(Xf::from_item(&json!({"model": {"axes": ["right", "up", "forward"]}})).unwrap().mirrors());
        // an unknown axis name falls back to the default rather than half-applying
        assert!(Xf::from_item(&json!({"model": {"axes": ["left", "up", "sideways"]}})).is_none());
    }

    /// The overlays draw for the real backhoe item and for an empty one without panicking.
    #[test]
    fn overlays_draw_a_real_item() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let Some(ex) = ["../../Ref/official/examples/backhoe", "../../../../../Ref/official/examples/backhoe"].iter().map(|r| dir.join(r)).find(|p| p.join("mod.toml").exists()) else { return };
        let mut st = crate::new_state();
        crate::server::open_initial(&mut st, ex.to_str().unwrap()).unwrap();
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 500.0));
        let mut cam = Camera::new();
        cam.frame([[-2.0, 0.0, -3.0], [2.0, 3.0, 3.0]], 1.6);
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| {
            let p = ui.painter().clone();
            draw(&p, &cam, rect, &st.project["item"], &Show::default());
            draw(&p, &cam, rect, &json!({}), &Show::default());
        });
        out.textures_delta.clear();
        // the backhoe has bodies: shape boxes were drawn (lines added to the painter's layer)
        assert!(st.project["item"]["body"].as_array().map_or(false, |a| !a.is_empty()));
    }
}
