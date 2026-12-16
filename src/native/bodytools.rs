//! The tools that go with a selected body or joint row: fit boxes to the parts that ride a body, duplicate, remove or re-fit a shape, put a joint's pivot at the
//! selected parts and turn its axis. The fitting is plain functions on points so it can be tested.
use super::overlays::rot_xyz;
use super::theme::*;
use super::ui::*;
use super::viewport::{add, mul, V3};
use super::{outliner, pose, App};
use eframe::egui::{self, RichText};
use serde_json::{json, Value};

fn r3(v: f32) -> f64 { (v as f64 * 1000.0).round() / 1000.0 }

/// Every `limit`-th vertex of the given parts (item frame, at rest).
pub fn points_of(scene: &super::viewport::Scene, idx: &[usize], limit: usize) -> Vec<V3> {
    let total: usize = idx.iter().filter_map(|&i| scene.objects.get(i)).map(|o| o.count).sum();
    let step = (total / limit.max(1)).max(1);
    let mut out = vec![];
    for &i in idx {
        let Some(o) = scene.objects.get(i) else { continue };
        let mut v = o.first;
        while v < o.first + o.count { let s = v * 9; if s + 3 <= scene.soup.len() { out.push([scene.soup[s], scene.soup[s + 1], scene.soup[s + 2]]); } v += step; }
    }
    out
}

/// Split the points along their long direction (in the plane across `axis`: 0 = x, 1 = y, 2 = z) into `n` slices; each slice becomes a box turned about `axis`
/// to the slice's own direction, overlapping the next by `overlap` of a slice. Boxes in the game's `{ box, at, rot_deg }` form.
pub fn fit_boxes(pts: &[V3], n: usize, axis: usize, overlap: f32) -> Vec<Value> {
    if pts.is_empty() { return vec![]; }
    let pl = [[1usize, 2], [0, 2], [0, 1]][axis];
    let get = |p: &V3| (p[pl[0]], p[pl[1]]);
    let dir_of = |set: &[&V3]| -> (f32, f32) {
        let k = set.len() as f32;
        let (mx, my) = (set.iter().map(|p| get(p).0).sum::<f32>() / k, set.iter().map(|p| get(p).1).sum::<f32>() / k);
        let (mut sxx, mut sxy, mut syy) = (0.0f32, 0.0f32, 0.0f32);
        for p in set { let (a, b) = get(p); sxx += (a - mx).powi(2); sxy += (a - mx) * (b - my); syy += (b - my).powi(2); }
        let th = 0.5 * (2.0 * sxy).atan2(sxx - syy);
        (th.cos(), th.sin())
    };
    let flip = |d: (f32, f32)| if d.1 < 0.0 || (d.1 == 0.0 && d.0 < 0.0) { (-d.0, -d.1) } else { d };
    let all: Vec<&V3> = pts.iter().collect();
    let u = flip(dir_of(&all));
    let t: Vec<f32> = pts.iter().map(|p| { let (a, b) = get(p); a * u.0 + b * u.1 }).collect();
    let (t0, t1) = (t.iter().cloned().fold(f32::MAX, f32::min), t.iter().cloned().fold(f32::MIN, f32::max));
    let step = (t1 - t0) / n as f32;
    let mut boxes = vec![];
    for k in 0..n {
        let (lo, hi) = (t0 + k as f32 * step - overlap * step, t0 + (k + 1) as f32 * step + overlap * step);
        let set: Vec<&V3> = pts.iter().zip(&t).filter(|(_, tt)| **tt >= lo && **tt <= hi).map(|(p, _)| p).collect();
        if set.len() < 8 { continue; }
        let d = flip(dir_of(&set));
        // the box's long local axis is z (about x or y) or y (about z); turn it onto d
        let th = match axis { 0 => (-d.0).atan2(d.1), 1 => d.0.atan2(d.1), _ => (-d.0).atan2(d.1) };
        let mut deg = [0.0f32; 3]; deg[axis] = th.to_degrees();
        let back = [-deg[0], -deg[1], -deg[2]];
        let (mut l3, mut h3) = ([1e9f32; 3], [-1e9f32; 3]);
        for p in &set { let q = rot_xyz(**p, back); for a in 0..3 { l3[a] = l3[a].min(q[a]); h3[a] = h3[a].max(q[a]); } }
        let mid = [0, 1, 2].map(|a| (l3[a] + h3[a]) / 2.0);
        let half = [0, 1, 2].map(|a| ((h3[a] - l3[a]) / 2.0).max(0.01));
        let c = rot_xyz(mid, deg);
        let mut sh = json!({"box": [r3(half[0]), r3(half[1]), r3(half[2])], "at": [r3(c[0]), r3(c[1]), r3(c[2])]});
        if deg[axis].abs() > 0.05 { sh["rot_deg"] = json!([r3(deg[0]), r3(deg[1]), r3(deg[2])]); }
        boxes.push(sh);
    }
    boxes
}

impl App {
    /// Under a body's or joint's form: the tools that need the model.
    pub(super) fn row_tools(&mut self, ui: &mut egui::Ui, table: &str, idx: usize) {
        if table != "body" && table != "joint" { return; }
        ui.add_space(6.0);
        section_label(ui, if table == "body" { "Shape tools" } else { "Placement" });
        let proj = self.project().clone();
        let objs = self.scene.objects.clone();
        let sel = self.selection();
        let posed = pose::is_posed(&self.pose);
        let mut p2 = proj.clone();
        let mut changed = false;
        let mut say: Option<(String, bool)> = None;
        if table == "body" {
            let bname = proj["item"]["body"][idx]["name"].as_str().unwrap_or("").to_string();
            // the parts that ride this body
            let rm = pose::rig_map(&proj, &self.state["rig"], &objs);
            let mine: Vec<usize> = (0..objs.len()).filter(|&i| pose::bind_of_project(&proj, &rm, &objs, i).as_deref() == Some(bname.as_str())).collect();
            let id = egui::Id::new("fit-n");
            let (mut n, mut axis): (usize, usize) = ui.data_mut(|d| d.get_temp::<(usize, usize)>(id)).unwrap_or((3, 0));
            ui.horizontal(|ui| {
                if ui.button("Add a box by clicking").on_hover_text("Click the model: a small box is added to this body there, ready to move and size").clicked() {
                    ui.ctx().data_mut(|d| d.insert_temp(super::forms::pick_id(), super::forms::PickReq { row: format!("body/{}", idx), key: "+shape".into(), label: "a new box".into() }));
                }
            });
            ui.horizontal_wrapped(|ui| {
                if primary(ui, "Fit boxes").on_hover_text("Replace this body's shapes with boxes fitted to the parts that ride it").clicked() {
                    if posed { say = Some(("Rest pose first: boxes are fitted to the model at rest.".into(), true)); }
                    else {
                        let pts = points_of(&self.scene, &mine, 60000);
                        if pts.len() < 16 { say = Some(("This body has no model parts riding it yet: move some onto it first.".into(), true)); }
                        else {
                            let boxes = fit_boxes(&pts, n.clamp(1, 12), axis, 0.06);
                            if boxes.is_empty() { say = Some(("Could not fit boxes to those parts.".into(), true)); }
                            else { p2["item"]["body"][idx]["shape"] = json!(boxes); changed = true; say = Some((format!("{} box{} fitted to {} part{}.", boxes.len(), if boxes.len() == 1 { "" } else { "es" }, mine.len(), if mine.len() == 1 { "" } else { "s" }), false)); }
                        }
                    }
                }
                ui.add(egui::DragValue::new(&mut n).range(1..=12).suffix(" boxes")); ui.label(RichText::new("about").size(11.0).color(DIM));
                egui::ComboBox::from_id_salt("fitaxis").selected_text(["x (side view)", "y", "z"][axis]).width(96.0).show_ui(ui, |ui| for (i, l) in ["x (side view)", "y", "z"].iter().enumerate() { ui.selectable_value(&mut axis, i, *l); });
            });
            ui.data_mut(|d| d.insert_temp(id, (n, axis)));
            // the selected shape
            if let Some((b, si)) = self.shape_sel.filter(|(b, _)| *b == idx) {
                ui.add_space(4.0);
                ui.label(RichText::new(if si == super::shapes::CUT { format!("Cut face of {}", bname) } else if si == super::shapes::LOAD { format!("Load box of {}", bname) } else { format!("Shape {} of {}", si + 1, bname) }).size(11.5).color(DIM));
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Duplicate").clicked() {
                        let n_shapes = p2["item"]["body"][b]["shape"].as_array().map_or(0, |a| a.len());
                        if n_shapes >= 32 { say = Some(("A body holds at most 32 shapes.".into(), true)); }
                        else if let Some(mut c) = p2["item"]["body"][b]["shape"].get(si).cloned() {
                            if let Some(at) = c["at"].as_array().filter(|a| a.len() == 3) { c["at"] = json!([r3(at[0].as_f64().unwrap_or(0.0) as f32 + 0.2), at[1], at[2]]); }
                            p2["item"]["body"][b]["shape"].as_array_mut().unwrap().insert(si + 1, c);
                            self.shape_sel = Some((b, si + 1)); changed = true;
                        }
                    }
                    if ui.button("Remove").clicked() {
                        if si >= super::shapes::CUT { say = Some(("The cut face is the body's cut key: remove that to take it away.".into(), true)); } else {
                        let n_shapes = p2["item"]["body"][b]["shape"].as_array().map_or(0, |a| a.len());
                        if n_shapes <= 1 { say = Some(("A body needs at least one shape.".into(), true)); }
                        else { p2["item"]["body"][b]["shape"].as_array_mut().unwrap().remove(si); self.shape_sel = None; changed = true; }
                        }
                    }
                    if ui.add_enabled(!sel.is_empty(), egui::Button::new("Shape ← selected parts")).on_hover_text("Set this shape to the box round the selected parts").clicked() {
                        if let Some(bx) = outliner::union_box(&objs, &sel) {
                            let c = [0, 1, 2].map(|a| (bx[0][a] + bx[1][a]) / 2.0);
                            let h = [0, 1, 2].map(|a| ((bx[1][a] - bx[0][a]) / 2.0).max(0.01));
                            if let Some(sh) = p2["item"]["body"][b]["shape"].get_mut(si).and_then(|s| s.as_object_mut()) {
                                for k in ["profile", "width", "thickness", "rot_deg"] { sh.remove(k); }
                                sh.insert("at".into(), json!([r3(c[0]), r3(c[1]), r3(c[2])]));
                                sh.insert("box".into(), json!([r3(h[0]), r3(h[1]), r3(h[2])]));
                                changed = true;
                            }
                        }
                    }
                });
            } else { ui.label(RichText::new("Pick a shape (its row in the outliner, or its edge in the view) to duplicate, remove or re-fit it.").size(11.0).color(DIM)); }
        } else {
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(!sel.is_empty(), egui::Button::new("Pivot ← selected parts")).on_hover_text("Put the pivot in the middle of the selected parts").clicked() {
                    if let Some(bx) = outliner::union_box(&objs, &sel) { let c = [0, 1, 2].map(|a| (bx[0][a] + bx[1][a]) / 2.0); p2["item"]["joint"][idx]["at"] = json!([r3(c[0]), r3(c[1]), r3(c[2])]); changed = true; }
                }
            });
            let kind = proj["item"]["joint"][idx]["kind"].as_str().unwrap_or("");
            if (kind == "hinge" || kind == "slider") && proj["item"]["joint"][idx]["axis"].is_array() {
                let cur: V3 = super::overlays::v3(&proj["item"]["joint"][idx]["axis"]).unwrap_or([0.0; 3]);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Axis").size(11.5).color(DIM));
                    for (l, d) in [("X", [1.0f32, 0.0, 0.0]), ("−X", [-1.0, 0.0, 0.0]), ("Y", [0.0, 1.0, 0.0]), ("−Y", [0.0, -1.0, 0.0]), ("Z", [0.0, 0.0, 1.0]), ("−Z", [0.0, 0.0, -1.0])] {
                        let on = (0..3).all(|i| (cur[i] - d[i]).abs() < 1e-6);
                        if ui.selectable_label(on, l).clicked() { p2["item"]["joint"][idx]["axis"] = json!([d[0] as f64, d[1] as f64, d[2] as f64]); changed = true; }
                    }
                    if ui.small_button("flip").on_hover_text("Turn the joint the other way").clicked() { let f = mul(cur, -1.0); p2["item"]["joint"][idx]["axis"] = json!([f[0] as f64 + 0.0, f[1] as f64 + 0.0, f[2] as f64 + 0.0]); changed = true; }
                });
            }
            let _ = add([0.0; 3], [0.0; 3]);
        }
        if let Some((m, e)) = say { self.say(m, e); }
        if changed { self.commit(p2); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A long thin slab along z, 4 m long, 1 m wide, 0.5 m tall, centred at (0, 1, 0).
    fn slab(rot: f32) -> Vec<V3> {
        let mut v = vec![];
        for i in 0..=20 { for j in 0..=4 { for k in 0..=2 {
            let p = [(j as f32 / 4.0 - 0.5) * 1.0, (k as f32 / 2.0 - 0.5) * 0.5, (i as f32 / 20.0 - 0.5) * 4.0];
            v.push(add(rot_xyz(p, [rot, 0.0, 0.0]), [0.0, 1.0, 0.0]));
        } } }
        v
    }

    #[test]
    fn one_box_round_a_slab_is_its_size_and_place() {
        let b = fit_boxes(&slab(0.0), 1, 0, 0.0);
        assert_eq!(b.len(), 1);
        let h: Vec<f64> = b[0]["box"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        assert!((h[0] - 0.5).abs() < 0.01 && (h[1] - 0.25).abs() < 0.01 && (h[2] - 2.0).abs() < 0.01, "{:?}", h);
        assert_eq!(b[0]["at"], json!([0.0, 1.0, 0.0]));
        assert!(b[0].get("rot_deg").is_none(), "a slab lying along z is not turned");
    }

    #[test]
    fn a_bent_arm_gets_boxes_that_follow_it() {
        // an arm raised 30 degrees about x: the boxes are turned to follow its length
        let boxes = fit_boxes(&slab(30.0), 2, 0, 0.06);
        assert_eq!(boxes.len(), 2);
        for b in &boxes {
            let r = b["rot_deg"][0].as_f64().unwrap();
            assert!((r.abs() - 30.0).abs() < 2.0, "turned about 30 degrees: {}", r);
            let h = b["box"][2].as_f64().unwrap();
            assert!(h > 0.9 && h < 1.2, "each slice is about half the length: {}", h);
        }
    }

    #[test]
    fn too_few_points_make_no_box() {
        assert!(fit_boxes(&[[0.0; 3]; 5], 3, 0, 0.06).is_empty());
        assert!(fit_boxes(&[], 1, 0, 0.0).is_empty());
    }
}
