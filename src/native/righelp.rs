//! Helpers that make the rig rows a tracked machine needs, from the model: a belt's `[path]` worked out round its wheels, each belt shoe's `phase_m` from
//! where it stands, a track wheel's radius measured off its mesh. Points are the rig's (forward, up), in the model's own frame (the item frame less
//! `[model] offset`: `[model] axes` turns the model so its forward is the item's +z and its up the item's +y).
use super::viewport::Obj;

pub type P2 = [f32; 2];

/// A part's origin as a rig path point (forward, up), the model's offset taken off.
pub fn fu(p: [f32; 3], off: [f32; 3]) -> P2 { [p[2] - off[2], p[1] - off[1]] }

/// The names of `name` and every part hanging under it.
fn family<'a>(objs: &'a [Obj], name: &str) -> Vec<&'a Obj> {
    objs.iter().filter(|o| { let mut p = Some(o.name.as_str()); for _ in 0..64 { match p { Some(x) if x == name => return true, Some(x) => p = objs.iter().find(|q| q.name == x).and_then(|q| q.parent.as_deref()), None => return false } } false }).collect()
}

/// A wheel's radius off its mesh: half its height or length (whichever is larger), over the part and the parts under it. None without geometry.
pub fn wheel_radius(objs: &[Obj], name: &str) -> Option<f32> {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for o in family(objs, name).into_iter().filter(|o| o.count > 0) { for a in 0..3 { lo[a] = lo[a].min(o.bbox[0][a]); hi[a] = hi[a].max(o.bbox[1][a]); } }
    if lo[0] > hi[0] { return None; }
    let r = ((hi[1] - lo[1]).max(hi[2] - lo[2])) / 2.0;
    (r > 1e-3 && r < 5.0).then_some((r * 1000.0).round() / 1000.0)
}

/// The length of a closed path.
pub fn path_length(path: &[P2]) -> f32 { (0..path.len()).map(|i| { let (a, b) = (path[i], path[(i + 1) % path.len()]); (b[0] - a[0]).hypot(b[1] - a[1]) }).sum() }

/// How far round a closed path the point nearest `p` lies (the path's start at 0).
pub fn phase_on(path: &[P2], p: P2) -> f32 {
    let (mut best, mut at, mut run) = (f32::MAX, 0.0, 0.0);
    for i in 0..path.len() {
        let (a, b) = (path[i], path[(i + 1) % path.len()]);
        let ab = [b[0] - a[0], b[1] - a[1]];
        let len = ab[0].hypot(ab[1]);
        let t = if len < 1e-9 { 0.0 } else { (((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1]) / (len * len)).clamp(0.0, 1.0) };
        let q = [a[0] + ab[0] * t, a[1] + ab[1] * t];
        let d = (p[0] - q[0]).hypot(p[1] - q[1]);
        if d < best { best = d; at = run + len * t; }
        run += len;
    }
    at
}

/// A belt's path round its wheels (centres and radii in (forward, up)), `off` beyond them (half the shoe's thickness): the outline round every wheel, as
/// a track wraps them all, going round anticlockwise (forward to the right, up up: along the bottom run toward the front) from its hindmost point.
pub fn path_round_wheels(wheels: &[(P2, f32)], off: f32) -> Vec<P2> {
    let mut pts: Vec<P2> = vec![];
    for (c, r) in wheels { let r = r + off; for k in 0..96 { let a = k as f32 / 96.0 * std::f32::consts::TAU; pts.push([c[0] + r * a.cos(), c[1] + r * a.sin()]); } }
    pts.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap().then(a[1].partial_cmp(&b[1]).unwrap()));
    pts.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6);
    if pts.len() < 3 { return vec![]; }
    let cross = |o: P2, a: P2, b: P2| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut hull: Vec<P2> = vec![];
    for pass in 0..2 {
        let start = hull.len();
        let it: Box<dyn Iterator<Item = &P2>> = if pass == 0 { Box::new(pts.iter()) } else { Box::new(pts.iter().rev()) };
        for &p in it { while hull.len() >= start + 2 && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 1e-7 { hull.pop(); } hull.push(p); }
        hull.pop();
    }
    // the monotone chain gives the hull anticlockwise from its lowest-forward point: start at the hindmost point, half way up the rear
    if let Some(k) = (0..hull.len()).min_by(|&a, &b| hull[a][0].partial_cmp(&hull[b][0]).unwrap()) { hull.rotate_left(k); }
    hull.iter().map(|p| [(p[0] * 1e5).round() / 1e5, (p[1] * 1e5).round() / 1e5]).collect()
}

use super::*;

impl App {
    /// The Rig panel's track helpers: a tracked machine's wheels, shoes and path made from the model, so 80 shoes are not typed one by one. Returns the
    /// new rig when anything changed.
    pub(super) fn rig_track_tools(&mut self, ui: &mut egui::Ui, doc: &Value) -> Option<Value> {
        let item = self.project()["item"].clone();
        let off = super::viewport::Xf::from_item(&item).map(|x| x.off).unwrap_or([0.0; 3]);
        let objs = self.scene.objects.clone();
        // a row names a part; the view holds objects (the same thing in a built mod)
        let proj = self.project().clone();
        let obj = |n: &str| if objs.iter().any(|o| o.name == n) { n.to_string() } else { crate::rigrams::object_of(&proj, n) };
        let sel: Vec<String> = self.selection().iter().filter_map(|&i| objs.get(i).map(|o| o.name.clone())).collect();
        let path: Vec<P2> = doc["path"]["points"].as_array().into_iter().flatten().filter_map(|p| Some([p[0].as_f64()? as f32, p[1].as_f64()? as f32])).collect();
        let named: std::collections::HashSet<String> = ["track", "wheel"].iter().flat_map(|t| doc[*t].as_array().into_iter().flatten().filter_map(|r| r["node"].as_str().map(&obj))).collect();
        let fresh: Vec<String> = sel.iter().filter(|n| !named.contains(*n)).cloned().collect();
        let side_of = |n: &str| objs.iter().find(|o| o.name == obj(n)).map_or(1, |o| if o.origin[0] >= 0.0 { 1 } else { -1 });
        let at = |n: &str| objs.iter().find(|o| o.name == obj(n)).map(|o| fu(o.origin, off));
        let mut d2 = doc.clone();
        let mut changed = false;

        ui.label(RichText::new("Track helpers").strong());
        ui.label(RichText::new("A tracked machine's belts: its wheels, the path round them, and the shoes carried round it, made from the model. Select the parts in the view (Ctrl+click, or a box drag), then press a button. Left and right are told by which side of the machine a part is on.").size(11.0).color(DIM));
        ui.add_space(4.0);
        ui.vertical(|ui| {
            // wheels
            let b = ui.add_enabled(!fresh.is_empty(), egui::Button::new(format!("Add the {} selected parts as track wheels", fresh.len()))).on_disabled_hover_text("Select the sprockets, idlers and rollers in the view (parts not in the rig yet)");
            ui.add(egui::Label::new(RichText::new("each with its side, its radius measured off the mesh, and a small wheel above the others as a top roller (check the radii: the rig's radius is to the track's line)").size(10.5).color(DIM)).wrap());
            ui.add_space(6.0);
            if b.clicked() {
                let rows: Vec<(String, i64, f32, P2)> = fresh.iter().filter_map(|n| Some((n.clone(), side_of(n), wheel_radius(&objs, n)?, at(n)?))).collect();
                let rmax = rows.iter().map(|r| r.2).fold(0.0, f32::max);
                let mid = rows.iter().map(|r| r.3[1]).sum::<f32>() / rows.len().max(1) as f32;
                if !d2["wheel"].is_array() { d2["wheel"] = json!([]); }
                for (n, s, r, p) in &rows {
                    let mut row = json!({"node": n, "side": s, "radius_m": r});
                    if *r < 0.6 * rmax && p[1] > mid { row["carrier"] = json!(true); }
                    d2["wheel"].as_array_mut().unwrap().push(row);
                }
                changed = !rows.is_empty();
                self.say(format!("{} track wheels added ({} had no mesh to measure).", rows.len(), fresh.len() - rows.len()), false);
            }
            // the path
            let left: Vec<(P2, f32)> = d2["wheel"].as_array().into_iter().flatten().filter(|w| w["side"].as_i64() != Some(-1)).filter_map(|w| Some((at(w["node"].as_str()?)?, w["radius_m"].as_f64()? as f32))).collect();
            let b = ui.add_enabled(left.len() >= 2, egui::Button::new(format!("Path round the {} left wheels", left.len()))).on_disabled_hover_text("Add the track wheels first (two on the left at least)");
            ui.add(egui::Label::new(RichText::new("the belt's loop seen from the side, round every wheel at its radius (one path serves both belts, mirrored)").size(10.5).color(DIM)).wrap());
            ui.add_space(6.0);
            if b.clicked() {
                let pts = path_round_wheels(&left, 0.0);
                let len = path_length(&pts);
                d2["path"] = json!({"points": pts.iter().map(|p| json!([p[0], p[1]])).collect::<Vec<_>>(), "length": (len as f64 * 1e4).round() / 1e4});
                changed = true;
                self.say(format!("A path of {} points, {:.3} m round.", pts.len(), len), false);
            }
            // shoes
            let has_path = path.len() >= 3 || d2["path"]["points"].as_array().map_or(false, |a| a.len() >= 3);
            let b = ui.add_enabled(!fresh.is_empty() && has_path, egui::Button::new(format!("Add the {} selected parts as belt shoes", fresh.len()))).on_disabled_hover_text(if has_path { "Select the shoes in the view (parts not in the rig yet)" } else { "Make the path first" });
            ui.add(egui::Label::new(RichText::new("each with its side, and its phase: how far round the path it stands at rest").size(10.5).color(DIM)).wrap());
            ui.add_space(6.0);
            let cur_path: Vec<P2> = d2["path"]["points"].as_array().into_iter().flatten().filter_map(|p| Some([p[0].as_f64()? as f32, p[1].as_f64()? as f32])).collect();
            if b.clicked() {
                let mut names = fresh.clone();
                names.sort_by_key(|n| (side_of(n) < 0, at(n).map_or(0.0, |p| phase_on(&cur_path, p)).to_bits()));
                if !d2["track"].is_array() { d2["track"] = json!([]); }
                let mut n = 0;
                for name in &names { if let Some(p) = at(name) { d2["track"].as_array_mut().unwrap().push(json!({"node": name, "side": side_of(name), "phase_m": ((phase_on(&cur_path, p) as f64) * 1e5).round() / 1e5})); n += 1; } }
                changed = n > 0;
                self.say(format!("{} belt shoes added.", n), false);
            }
            let shoes = d2["track"].as_array().map_or(0, |a| a.len());
            let b = ui.add_enabled(shoes > 0 && cur_path.len() >= 3, egui::Button::new(format!("Set every shoe's phase from where it stands ({})", shoes)));
            ui.add(egui::Label::new(RichText::new("after the path changed: each shoe's phase worked out again from its place").size(10.5).color(DIM)).wrap());
            ui.add_space(6.0);
            if b.clicked() {
                for t in d2["track"].as_array_mut().into_iter().flatten() { if let Some(p) = t["node"].as_str().and_then(|n| at(n)) { t["phase_m"] = json!(((phase_on(&cur_path, p) as f64) * 1e5).round() / 1e5); } }
                changed = true;
            }
        });
        changed.then_some(d2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_path_wraps_its_wheels_and_a_shoe_is_placed_round_it() {
        // two wheels of radius 0.5, 2 m apart: a stadium 2 + 2 + 2 pi 0.5 round
        let p = path_round_wheels(&[([0.0, 0.5], 0.5), ([2.0, 0.5], 0.5)], 0.0);
        assert!((path_length(&p) - (4.0 + std::f32::consts::PI)).abs() < 0.01, "{}", path_length(&p));
        assert!((p[0][0] + 0.5).abs() < 1e-3, "starts at the hindmost point: {:?}", p[0]);
        // anticlockwise from the rear: the bottom run comes first, so a point under the middle is about a quarter turn of the rear wheel plus 1 m round
        let ph = phase_on(&p, [1.0, 0.0]);
        assert!((ph - (std::f32::consts::FRAC_PI_4 + 1.0)).abs() < 0.02, "{}", ph);
    }
}

/// A skinned hose anchor's `inverse0`/`inverse1`: the inverse of the part's pose at rest in the model's own frame, 16 numbers column by column, from the
/// scene's part (`origin` and row-major `rot`, as the packed model gives them). None when the scene does not give the part's turn (a .blend scan's
/// parts before their turns are read).
pub fn hose_inverse(scene: &Value, part: &str) -> Option<Vec<f64>> {
    let o = scene["objects"].as_array()?.iter().find(|o| o["name"].as_str() == Some(part))?;
    let t: Vec<f64> = (0..3).map(|k| o["origin"][k].as_f64()).collect::<Option<_>>()?;
    let r: Vec<f64> = o["rot"].as_array().filter(|a| a.len() == 9)?.iter().map(|x| x.as_f64()).collect::<Option<_>>()?;
    let row = |i: usize| [r[3 * i], r[3 * i + 1], r[3 * i + 2]];
    // the inverse's turn is the transpose: its column j is the turn's row j; its shift is minus the transpose times the origin
    let mut m = vec![0.0; 16];
    for j in 0..3 { let rj = row(j); for i in 0..3 { m[4 * j + i] = rj[i]; } }
    for i in 0..3 { m[12 + i] = -(0..3).map(|k| row(k)[i] * t[k]).sum::<f64>(); }
    m[15] = 1.0;
    Some(m.into_iter().map(|x| if x.abs() < 1e-9 { 0.0 } else { (x * 1e7).round() / 1e7 }).collect())
}

/// A skinned hose's `weight_min` and `weight_max` off its points: the least and greatest x (a point's x is what blends the first anchor's motion into the
/// second's). None when the points hardly differ in x (a hose straight along the machine has nothing to blend by).
pub fn hose_weights(points: &[[f64; 3]]) -> Option<(f64, f64)> {
    let lo = points.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
    let hi = points.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
    (points.len() >= 2 && hi - lo > 1e-3).then_some((lo, hi))
}

impl App {
    /// The model's parts at rest in its own frame: the packed model's as they are, a .blend's as the export will pack them.
    fn rest_scene(&self) -> Value { if self.project()["source"]["kind"] == "blend" { crate::rigrams::packed_scene(self.project()) } else { json!({"objects": self.st.lock().unwrap().scene["objects"].clone()}) } }

    /// A skinned hose's figures that cannot be typed by hand, worked out from the model. True when the row changed.
    pub(super) fn hose_helpers(&mut self, ui: &mut egui::Ui, row: &mut Value) -> bool {
        let mut changed = false;
        let a: Vec<String> = row["anchors"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).filter(|s| !s.is_empty()).map(String::from).collect();
        let two = a.len() == 2;
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(two, egui::Button::new("Inverses from the anchors").small()).on_hover_text("inverse0 and inverse1: the inverses of the two anchors' poses at rest").on_disabled_hover_text("Pick the two anchors first").clicked() {
                let sc = self.rest_scene();
                let inv = (hose_inverse(&sc, &a[0]), hose_inverse(&sc, &a[1]));
                match inv { (Some(x), Some(y)) => { row["inverse0"] = json!(x); row["inverse1"] = json!(y); changed = true; } _ => self.say("The model does not give these parts' turns, so their inverses cannot be worked out.", true) }
            }
            if ui.add_enabled(two, egui::Button::new("Straight between the anchors").small()).on_hover_text("Eight points on the line from the first anchor's origin to the second's, to shape by hand").on_disabled_hover_text("Pick the two anchors first").clicked() {
                let sc = self.rest_scene();
                let ends = { let at = |n: &str| -> Option<[f64; 3]> { let o = sc["objects"].as_array()?.iter().find(|o| o["name"].as_str() == Some(n))?; Some([o["origin"][0].as_f64()?, o["origin"][1].as_f64()?, o["origin"][2].as_f64()?]) }; at(&a[0]).zip(at(&a[1])) };
                if let Some((p, q)) = ends { row["points"] = json!((0..8).map(|k| { let t = k as f64 / 7.0; (0..3).map(|c| ((p[c] + (q[c] - p[c]) * t) * 1e5).round() / 1e5).collect::<Vec<_>>() }).collect::<Vec<_>>()); changed = true; }
            }
            let pts: Vec<[f64; 3]> = row["points"].as_array().into_iter().flatten().filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?, p[2].as_f64()?])).collect();
            let w = hose_weights(&pts);
            if ui.add_enabled(w.is_some(), egui::Button::new("Weights from the points").small()).on_hover_text("weight_min and weight_max: the least and greatest x of the points").on_disabled_hover_text("The points hardly differ in x, so there is nothing to blend by").clicked() { if let Some((lo, hi)) = w { row["weight_min"] = json!(lo); row["weight_max"] = json!(hi); changed = true; } }
        });
        changed
    }
}
