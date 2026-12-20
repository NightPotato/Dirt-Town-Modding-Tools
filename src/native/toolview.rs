//! A tool or an attachment of the same mod, pinned on the machine being edited for a look: which items can hang on it, where each hangs, and the pieces to draw
//! it with (its own model, posed by the carrier's pinning body and by its own joints).
use super::outliner::model_left_out;
use super::pose::{self, mat_mul, translation, Mat, IDENT};
use super::viewport::{Scene, V3, Xf};
use crate::server::State;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// The S70 quick coupler's two seats, in the coupler's frame at the file's pose (the hinge at 0): the first takes a tool's first S pin, the second its second.
/// They are the standard's, which the README names but does not number: worked out from the game's digging bucket as the example mod writes it (its `s_pins`
/// and the turn and offset that put the excavator's model in its frame) and 0.678 m apart, the S70's pitch.
pub const SEATS: [V3; 2] = [[0.0, -0.07069, 0.4006], [0.0, 0.597, 0.51836]];

/// An item of the open mod that can hang on the machine being edited.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolChoice { pub slot: usize, pub id: String, pub name: String, /// "s_pins" (a coupler's tool) or "hooks" (a bracket's attachment)
    pub kind: &'static str }

/// The other items of the open mod that fit this machine: the S70 tools (`[s_pins]`) for a machine with a `[coupler]`, the attachments (`[hooks]`) for one with a `[bracket]`.
pub fn choices(st: &State, carrier: &Value) -> Vec<ToolChoice> {
    let want = if carrier["coupler"].is_object() { "s_pins" } else if carrier["bracket"].is_object() { "hooks" } else { return vec![] };
    let mut out = vec![];
    for (i, s) in st.slots.iter().enumerate() {
        if i == st.active { continue; }
        let item = &s.project["item"];
        if !item[want].is_object() { continue; }
        let id = s.project["itemId"].as_str().unwrap_or("").to_string();
        out.push(ToolChoice { slot: i, name: item["name"].as_str().unwrap_or(&id).to_string(), id, kind: want });
    }
    out
}

/// The tool item as a thing to draw.
pub struct ToolPreview { pub slot: usize, pub id: String, pub name: String, pub kind: &'static str, pub project: Value, pub rig: Value, pub scene: Scene, /// the parts its `[model]` leaves out
    pub left_out: HashSet<usize> }

impl ToolPreview {
    pub fn load(st: &State, choice: &ToolChoice, generation: u64) -> Option<ToolPreview> {
        let s = st.slots.get(choice.slot)?;
        if s.project["item"].is_null() { return None; }
        let xf = Xf::for_scene(&s.scene, &s.project);
        let scene = Scene::build_xf(&s.scene, &s.geom, generation, xf);
        let left_out = model_left_out(&s.project, &scene.objects);
        let mut scene = scene;
        scene.excluded = left_out.clone(); // what the item's model leaves out is neither drawn nor picked
        Some(ToolPreview { slot: choice.slot, id: choice.id.clone(), name: choice.name.clone(), kind: choice.kind, project: s.project.clone(), rig: s.rig.clone(), scene, left_out })
    }
    pub fn item(&self) -> &Value { &self.project["item"] }
}

fn v3(x: &Value) -> Option<V3> { let a = x.as_array()?; if a.len() != 3 { return None; } Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32, a[2].as_f64()? as f32]) }

/// Tool frame to coupler frame (the hinge at 0) for an S70 tool. The game's own digging bucket, the one tool both files place, hangs turned half way round about
/// z from the excavator's frame (its model is written in `rot_deg = [2.8, 0, 180]`): its x runs the other way, and in the plane of the pins its y and z are
/// reflected, not turned. Every tool hangs so: x is reversed, and the pin plane is reflected across the line that carries the pins' direction onto the seats'.
pub fn seat_map(pins: [V3; 2]) -> Mat {
    let unit = |a: (f32, f32)| { let n = (a.0 * a.0 + a.1 * a.1).sqrt().max(1e-9); (a.0 / n, a.1 / n) };
    let u = unit((pins[1][1] - pins[0][1], pins[1][2] - pins[0][2]));
    let v = unit((SEATS[1][1] - SEATS[0][1], SEATS[1][2] - SEATS[0][2]));
    // the reflection across the bisector of u and v sends u to v (any perpendicular when they are opposite)
    let b = (u.0 + v.0, u.1 + v.1);
    let w = if b.0 * b.0 + b.1 * b.1 < 1e-9 { (-u.1, u.0) } else { unit(b) };
    let (r00, r01, r11) = (2.0 * w.0 * w.0 - 1.0, 2.0 * w.0 * w.1, 2.0 * w.1 * w.1 - 1.0);
    let p = pins[0];
    let (ry, rz) = (r00 * p[1] + r01 * p[2], r01 * p[1] + r11 * p[2]);
    // columns: tool x -> -x, tool y -> (r00, r01) in (y, z), tool z -> (r01, r11); then the slide that puts the first pin on the first seat
    [-1.0, 0.0, 0.0, 0.0,  0.0, r00, r01, 0.0,  0.0, r01, r11, 0.0,  0.0, SEATS[0][1] - ry, SEATS[0][2] - rz, 1.0]
}

/// Where the tool's frame stands in the carrier's posed frame: for a coupler tool, its pins on the seats of the coupler body (which the pose has moved); for a
/// bracket attachment, its root body's origin where the hooks hang from the bracket's pin, the bracket's body moved by the pose.
pub fn attach(carrier: &Value, bodies: &HashMap<String, Mat>, tool: &Value) -> Option<Mat> {
    let moved = |b: &str| bodies.get(b).copied().unwrap_or(IDENT);
    let joint_at = |child: &str| carrier["joint"].as_array()?.iter().find(|j| j["child"] == child).and_then(|j| v3(&j["at"]));
    if tool["s_pins"].is_object() {
        let c = carrier["coupler"]["body"].as_str()?;
        let p = tool["s_pins"]["pins"].as_array()?;
        let pins = [v3(p.first()?)?, v3(p.get(1)?)?];
        let at = joint_at(c)?;
        return Some(mat_mul(&moved(c), &mat_mul(&translation(at), &seat_map(pins))));
    }
    if tool["hooks"].is_object() {
        let b = carrier["bracket"]["body"].as_str()?;
        let body_origin = carrier["body"].as_array()?.iter().find(|x| x["name"] == b).and_then(|x| v3(&x["origin"])).unwrap_or([0.0; 3]);
        let (bar_b, bar_h, off) = (v3(&carrier["bracket"]["bar"])?, v3(&tool["hooks"]["bar"])?, v3(&tool["hooks"]["offset"])?);
        // the bracket's bar is the shaft in the machine's frame, the hooks' bar the shaft in the bracket body's frame: the hooks hang by the difference
        let mut o = [0.0f32; 3];
        for k in 0..3 { o[k] = body_origin[k] + off[k] + ((bar_b[k] - body_origin[k]) - bar_h[k]); }
        let root = tool["body"].as_array().and_then(|a| a.first()).and_then(|x| v3(&x["origin"])).unwrap_or([0.0; 3]);
        return Some(mat_mul(&moved(b), &translation([o[0] - root[0], o[1] - root[1], o[2] - root[2]])));
    }
    None
}

/// The matrix of each of the tool's parts: its own joints and rig (`pose` keyed as the Pose tab keys them), then the carrier's pinning.
pub fn part_mats(tp: &ToolPreview, attach: &Mat, pose: &HashMap<String, f64>) -> Vec<Mat> {
    let item = tp.item();
    let bodies = pose::body_mats(item, pose);
    let mut om = pose::object_mats(&tp.project, &tp.rig, &tp.scene.objects, &bodies);
    let axes = Xf::from_item(item).map_or([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], |t| t.axes());
    pose::rig_mats(&tp.project, &tp.rig, &tp.scene.objects, &bodies, &mut om, axes);
    om.iter().map(|m| mat_mul(attach, m)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::overlays::rot_xyz;
    use serde_json::json;

    fn close(a: V3, b: V3, tol: f32) -> bool { (0..3).all(|i| (a[i] - b[i]).abs() < tol) }
    fn examples() -> Option<std::path::PathBuf> { let d = std::path::PathBuf::from("../../Ref/official/examples_f2"); d.is_dir().then_some(d) }
    fn toml_json(p: &std::path::Path) -> Value { serde_json::to_value(std::fs::read_to_string(p).unwrap().parse::<toml::Value>().unwrap()).unwrap() }

    #[test]
    fn the_seats_are_the_s70s_pitch_apart() {
        let d = ((SEATS[1][1] - SEATS[0][1]).powi(2) + (SEATS[1][2] - SEATS[0][2]).powi(2)).sqrt();
        assert!((d - 0.678).abs() < 0.005, "{}", d);
    }

    #[test]
    fn a_tools_pins_land_on_the_seats_whatever_its_frame() {
        for pins in [[[0.0, 0.339, -0.1682], [0.0, -0.339, -0.1682]], [[0.0, -0.429739, -0.133792], [0.0, -1.0908, 0.016814]], [[0.0, 0.0, 0.0], [0.0, 0.0, 0.678]]] {
            let m = seat_map(pins);
            assert!(close(pose::point(&m, pins[0]), SEATS[0], 1e-4) && close(pose::point(&m, pins[1]), SEATS[1], 1e-4), "{:?} -> {:?} {:?}", pins, pose::point(&m, pins[0]), pose::point(&m, pins[1]));
        }
    }

    /// The game's digging bucket, drawn by the excavator's own model, is the one tool whose place both files give: its pins carry the excavator's model into the
    /// bucket's frame (`rot_deg`, `offset`), and the excavator draws the model from its own offset. Pinned by the seats, any point of that model must land where
    /// the excavator draws it.
    #[test]
    fn the_official_bucket_hangs_where_the_excavators_own_model_draws_it() {
        let Some(dir) = examples() else { return };
        let ex = dir.join("crawler_excavator");
        let (carrier, bucket) = (toml_json(&ex.join("crawler_excavator.toml")), toml_json(&ex.join("bucket.toml")));
        let a = attach(&carrier, &HashMap::new(), &bucket).expect("the bucket pins on the coupler");
        let (mb, mc) = (&bucket["model"], &carrier["model"]);
        let (rot, offb, offc) = (v3(&mb["rot_deg"]).unwrap(), v3(&mb["offset"]).unwrap(), v3(&mc["offset"]).unwrap());
        for m in [[0.0, 1.3, 9.7], [0.3, 1.9, 9.6], [-0.4, 1.0, 9.9]] {
            let r = rot_xyz(m, rot);
            let in_tool = [r[0] + offb[0], r[1] + offb[1], r[2] + offb[2]];
            let in_carrier = [m[0] + offc[0], m[1] + offc[1], m[2] + offc[2]];
            let got = pose::point(&a, in_tool);
            assert!(close(got, in_carrier, 2e-3), "{:?}: pinned at {:?}, drawn at {:?}", m, got, in_carrier);
        }
    }

    #[test]
    fn the_official_loader_bucket_hangs_where_the_loaders_own_model_draws_it() {
        let Some(dir) = examples() else { return };
        let wl = dir.join("wheel_loader");
        let (carrier, bucket) = (toml_json(&wl.join("wheel_loader.toml")), toml_json(&wl.join("bucket.toml")));
        let a = attach(&carrier, &HashMap::new(), &bucket).expect("the bucket hangs on the bracket");
        let (mb, mc) = (&bucket["model"], &carrier["model"]);
        let rot = v3(&mb["rot_deg"]).unwrap_or([0.0; 3]);
        let (offb, offc) = (v3(&mb["offset"]).unwrap_or([0.0; 3]), v3(&mc["offset"]).unwrap_or([0.0; 3]));
        for m in [[0.0, 0.8, 5.5], [0.4, 0.5, 5.9], [-0.4, 1.0, 5.3]] {
            let r = rot_xyz(m, rot);
            let in_tool = [r[0] + offb[0], r[1] + offb[1], r[2] + offb[2]];
            let in_carrier = [m[0] + offc[0], m[1] + offc[1], m[2] + offc[2]];
            let got = pose::point(&a, in_tool);
            assert!(close(got, in_carrier, 2e-3), "{:?}: hung at {:?}, drawn at {:?}", m, got, in_carrier);
        }
    }


    #[test]
    fn the_excavators_tools_are_offered_loaded_and_posed_with_the_machine_and_their_own_joints() {
        let Some(dir) = examples() else { return };
        let mut st = crate::new_state();
        if crate::server::load_mod_dir(&mut st, &dir.join("crawler_excavator")).is_err() { return; }
        let carrier = st.project["item"].clone();
        let fits = choices(&st, &carrier);
        let names: Vec<&str> = fits.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Digging bucket", "Rock claw"], "the excavator's two S70 tools");
        assert!(fits.iter().all(|c| c.kind == "s_pins"));
        // a machine with no coupler or bracket is offered nothing
        assert!(choices(&st, &json!({"body": []})).is_empty());
        let claw = ToolPreview::load(&st, &fits[1], 1).expect("the claw loads with its own model");
        assert!(claw.scene.objects.len() >= 8 && !claw.scene.soup.is_empty());
        let a = attach(&carrier, &HashMap::new(), claw.item()).expect("it hangs on the coupler");
        // at rest and with the jaws closed: the parts that ride a jaw move, the frame's do not
        let rest = part_mats(&claw, &a, &HashMap::new());
        let shut = part_mats(&claw, &a, &HashMap::from([("jaw_a".to_string(), 60.0)]));
        assert_eq!(rest.len(), claw.scene.objects.len());
        let moved: Vec<&str> = (0..rest.len()).filter(|&i| rest[i] != shut[i]).map(|i| claw.scene.objects[i].name.as_str()).collect();
        assert!(!moved.is_empty() && moved.len() < rest.len(), "only jaw a's parts turn: {:?}", moved);
        // the carrier's own pose carries the whole tool: the coupler moved up a metre takes every part a metre up
        let up = HashMap::from([("coupler".to_string(), translation([0.0, 1.0, 0.0]))]);
        let a2 = attach(&carrier, &up, claw.item()).unwrap();
        let lifted = part_mats(&claw, &a2, &HashMap::new());
        for i in 0..rest.len() { let (p, q) = (pose::point(&rest[i], [0.0; 3]), pose::point(&lifted[i], [0.0; 3])); assert!(close(q, [p[0], p[1] + 1.0, p[2]], 1e-4), "{}: {:?} {:?}", claw.scene.objects[i].name, p, q); }
    }
    #[test]
    fn a_posed_coupler_carries_its_tool_and_a_machine_without_a_coupler_or_bracket_offers_none() {
        let carrier = json!({"coupler": {"body": "coupler"}, "joint": [{"name": "bucket", "child": "coupler", "at": [0.0, 1.0, 2.0]}]});
        let tool = json!({"s_pins": {"pins": [[0.0, 0.0, 0.0], [0.0, 0.0, 0.678]]}});
        let rest = attach(&carrier, &HashMap::new(), &tool).unwrap();
        let mut b = HashMap::new(); b.insert("coupler".to_string(), translation([0.0, 0.0, 1.0]));
        let moved = attach(&carrier, &b, &tool).unwrap();
        let (p, q) = (pose::point(&rest, [0.0; 3]), pose::point(&moved, [0.0; 3]));
        assert!(close(q, [p[0], p[1], p[2] + 1.0], 1e-5), "{:?} {:?}", p, q);
        assert!(attach(&json!({"body": []}), &HashMap::new(), &tool).is_none());
    }
}
