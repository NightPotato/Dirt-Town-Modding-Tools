//! Auto-setup: a starter vehicle from a scanned scene, one template per kind of machine. Each template says which parts the model splits
//! into and which rows the item gets; the guesses (sizes, pivots, masses) are all things to tune with the pose preview and the forms.
//! To add a kind of machine: add an entry to `templates()`, recognise it in `suggest()`, and add a branch in `build_item()`.
use serde_json::{json, Map, Value};
use std::collections::HashMap;

use crate::project::{clean_name, guess_slot, objs_game, r3, v3, vec3, Obj};

pub fn templates() -> Value {
    json!([
        {"id": "static", "title": "Static object", "desc": "One body and the model: no seat, tracks or drive. A deck, a pallet, scenery you can tow."},
        {"id": "tracked", "title": "Tracked machine", "desc": "A hull on a pair of tracks with engine, seat, controls and a hydrostatic drive. Tracks are sized from objects named track, tread or crawler."},
        {"id": "tracked_loader", "title": "Tracked loader", "desc": "A tracked machine plus lift arms and a bucket on hinges, with rams, a pump and their controls. Parts are told by name or bone: arm, boom or lift for the arms; bucket or bkt for the bucket."},
        {"id": "tracked_excavator", "title": "Tracked excavator", "desc": "A tracked undercarriage, a house that turns for ever on a slew ring, and a boom, stick and bucket on hinges held in the house's plane, with a ram each and a swing ram, a pump and their controls (staging). Parts are told by name or bone: boom; stick, dipper or arm; bucket or bkt; the tracks, shoes and carriage stay the undercarriage and everything else is the house."},
        {"id": "wheeled", "title": "Wheeled machine (rigid)", "desc": "One body on two axle lines (single axles or a bogie of two), a wheel drive with gears and brakes, an engine, a seat and controls. Format 2 wheels do not steer: it drives straight. Wheels are found by objects named tire or tyre (rims and hubs join them); only wheels on the ground count."},
        {"id": "wheeled_articulated", "title": "Wheeled machine, articulated", "desc": "A tractor and a trailer frame on a hitch articulation that steers (a steer row) and rolls (a roll spring), wheels on two axle lines, a wheel drive. The hauler's layout; the model is split at the hitch."}
    ])
}

/// Split a name into lower-case words: on anything that is not a letter or digit, on camelCase, and between letters and digits.
fn tokens(s: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut cur = String::new();
    let mut prev: Option<char> = None;
    for c in s.chars() {
        if !c.is_ascii_alphanumeric() { if !cur.is_empty() { out.push(cur.to_lowercase()); cur.clear(); } prev = None; continue; }
        if let Some(p) = prev {
            if (p.is_ascii_lowercase() && c.is_ascii_uppercase()) || (p.is_ascii_alphabetic() != c.is_ascii_alphabetic()) { if !cur.is_empty() { out.push(cur.to_lowercase()); cur.clear(); } }
        }
        cur.push(c);
        prev = Some(c);
    }
    if !cur.is_empty() { out.push(cur.to_lowercase()); }
    out
}

const ARM_WORDS: [&str; 5] = ["arm", "arms", "boom", "liftarm", "lift"];
const BUCKET_WORDS: [&str; 4] = ["bucket", "bkt", "scoop", "shovel"];
const TRACK_WORDS: [&str; 5] = ["track", "tracks", "tread", "treads", "crawler"];

const BOOM_WORDS: [&str; 1] = ["boom"];
const STICK_WORDS: [&str; 3] = ["stick", "dipper", "arm"];
const CARRIAGE_WORDS: [&str; 12] = ["track", "tracks", "tread", "treads", "crawler", "shoe", "shoes", "roller", "sprocket", "idler", "carriage", "undercarriage"];
fn has_word(name: &str, words: &[&str]) -> bool { tokens(name).iter().any(|t| words.contains(&t.as_str())) }

/// Which part an object belongs to: the first of its own name, its bone and the objects it hangs from (nearest first) that names one.
fn part_of(o: &Obj, loader: bool) -> &'static str {
    if !loader { return "chassis"; }
    for src in std::iter::once(&o.name).chain(o.chain.iter()) {
        if has_word(src, &BUCKET_WORDS) { return "bucket"; }
        if has_word(src, &ARM_WORDS) { return "arm"; }
    }
    "chassis"
}

/// An excavator's part: the bucket, the stick (or dipper or arm), the boom, the undercarriage (tracks, shoes, rollers, carriage, base, chassis) or else the house.
fn part_of_exc(o: &Obj) -> &'static str {
    for src in std::iter::once(&o.name).chain(o.chain.iter()) {
        if has_word(src, &BUCKET_WORDS) { return "bucket"; }
        if has_word(src, &STICK_WORDS) { return "stick"; }
        if has_word(src, &BOOM_WORDS) { return "boom"; }
    }
    for src in std::iter::once(&o.name).chain(o.chain.iter()) { if has_word(src, &CARRIAGE_WORDS) || has_word(src, &["base", "chassis", "frame"]) { return "chassis"; } }
    "house"
}

fn bbox(objs: &[&Obj]) -> Option<([f64; 3], [f64; 3])> {
    if objs.is_empty() { return None; }
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for o in objs { for i in 0..3 { lo[i] = lo[i].min(o.lo[i]); hi[i] = hi[i].max(o.hi[i]); } }
    Some((lo, hi))
}

fn is_track(o: &Obj) -> bool { has_word(&o.name, &TRACK_WORDS) || o.chain.iter().any(|c| has_word(c, &TRACK_WORDS)) }

/// The template a scene looks like: tracks and arms plus a bucket make a tracked loader, tracks a tracked machine, anything else a static object.
pub fn suggest(scene: &Value, base: &Value) -> &'static str {
    let fwd = base["source"]["forward"].as_str().unwrap_or("NEG_Y");
    let k = base["source"]["scale"].as_f64().unwrap_or(1.0);
    let objs = objs_game(scene, fwd, k, [0.0; 3]);
    let vis: Vec<&Obj> = objs.iter().filter(|o| !o.hidden).collect();
    let tracks = vis.iter().any(|o| is_track(o));
    let arm = vis.iter().any(|o| part_of(o, true) == "arm");
    let bucket = vis.iter().any(|o| part_of(o, true) == "bucket");
    // tyres on the ground outweigh a stray word: only a model with no tyres is a tracked machine
    let tyres = vis.iter().any(|o| has_word(&o.name, &TYRE_WORDS));
    let wheels = axle_lines(&wheel_clusters(&vis)).len() >= 2;
    if wheels && (tyres || !tracks) {
        let hinted = vis.iter().any(|o| has_word(&o.name, &["articulated", "hitch", "trailer"]));
        return if hinted { "wheeled_articulated" } else { "wheeled" };
    }
    let excavator = vis.iter().any(|o| part_of_exc(o) == "boom") && vis.iter().any(|o| part_of_exc(o) == "stick") && vis.iter().any(|o| part_of_exc(o) == "bucket");
    if tracks && excavator { "tracked_excavator" } else if tracks && arm && bucket { "tracked_loader" } else if tracks { "tracked" } else { "static" }
}

/// The horizontal Blender axis the machine drives along: tracks (or, failing that, the loader's arms) are long along it.
fn detect_forward(scene: &Value) -> Option<&'static str> {
    if scene["frame"] == "game" { return None; }
    let (mut sx, mut sy, mut n) = (0.0, 0.0, 0);
    for o in scene["objects"].as_array()? {
        let name = o["name"].as_str().unwrap_or("");
        let chain: Vec<&str> = o["chain"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        if o["hidden"] == true || !(has_word(name, &TRACK_WORDS) || chain.iter().any(|c| has_word(c, &TRACK_WORDS))) { continue; }
        let (a, b) = (v3(&o["bbox"][0]), v3(&o["bbox"][1]));
        sx += b[0] - a[0]; sy += b[1] - a[1]; n += 1;
    }
    if n > 0 { return Some(if sx > sy { "NEG_X" } else { "NEG_Y" }); } // tracks are long along the machine's forward axis
    // no tracks: a tyre is thin along its axle, which is across the machine
    let (mut tx, mut ty, mut m) = (0.0, 0.0, 0);
    for o in scene["objects"].as_array()? {
        if o["hidden"] == true || !has_word(o["name"].as_str().unwrap_or(""), &TYRE_WORDS) { continue; }
        let (a, b) = (v3(&o["bbox"][0]), v3(&o["bbox"][1]));
        tx += b[0] - a[0]; ty += b[1] - a[1]; m += 1;
    }
    if m < 2 { return None; }
    Some(if tx < ty { "NEG_Y" } else { "NEG_X" })
}

/// Build the starter project. `template` is one of `templates()`'s ids; "" uses `suggest()`.
pub fn auto_setup(scene: &Value, base: &Value, template: &str) -> (Value, Vec<String>) {
    let mut p = base.clone();
    let mut notes = vec![];
    let template = if template.is_empty() { suggest(scene, base) } else { template };
    if base["source"]["kind"] == "blend" {
        if let Some(f) = detect_forward(scene) {
            if p["source"]["forward"] != f { notes.push(format!("the tracks show the machine faces along {} (the front is assumed at the negative end: flip it under Mod → Model source if the model is backwards)", f)); }
            p["source"]["forward"] = json!(f);
        }
    }
    let fwd = p["source"]["forward"].as_str().unwrap_or("NEG_Y").to_string();
    let k = p["source"]["scale"].as_f64().unwrap_or(1.0);
    let raw = objs_game(scene, &fwd, k, [0.0; 3]);
    let rvis: Vec<&Obj> = raw.iter().filter(|o| !o.hidden).collect();
    if rvis.is_empty() { notes.push("the model has no visible mesh objects".into()); return (p, notes); }
    // origin: on the ground, at the model's middle across; along the machine at the tracks' middle (a track pair stands about z = 0)
    let (lo, hi) = bbox(&rvis).unwrap();
    let tracks_raw: Vec<&Obj> = rvis.iter().cloned().filter(|o| is_track(o)).collect();
    let wheeled = template == "wheeled" || template == "wheeled_articulated";
    let wz = if wheeled { let ls = axle_lines(&wheel_clusters(&rvis)); if ls.len() >= 2 { Some((ls[0].z + ls[ls.len() - 1].z) / 2.0) } else { None } } else { None };
    let tz = bbox(&tracks_raw).map(|b| (b.0[2] + b.1[2]) / 2.0).or(wz);
    let shift = [-(lo[0] + hi[0]) / 2.0, -lo[1], -tz.unwrap_or((lo[2] + hi[2]) / 2.0)];
    if shift[0].abs() > 0.5 || shift[2].abs() > 0.5 || shift[1].abs() > 0.05 {
        notes.push(format!("the origin was moved to the ground at the model's middle (shifted by {:.2}, {:.2}, {:.2} m)", shift[0], shift[1], shift[2]));
    }
    p["source"]["shift"] = vec3(shift);
    let all = objs_game(scene, &fwd, k, shift);
    let vis: Vec<&Obj> = all.iter().filter(|o| !o.hidden).collect();
    if wheeled { return build_wheeled(p, notes, scene, template, &vis, &all); }

    // ---- parts: which object rides which body
    let loader = template == "tracked_loader";
    let mut assign = Map::new();
    let mut by_part: HashMap<&str, Vec<&Obj>> = HashMap::new();
    let exc = template == "tracked_excavator";
    for o in &vis { let part = if exc { part_of_exc(o) } else { part_of(o, loader) }; assign.insert(o.name.clone(), json!({"part": part})); by_part.entry(part).or_default().push(o); }
    for o in &all { if o.hidden { assign.insert(o.name.clone(), json!({"exclude": true})); } }
    p["assign"] = Value::Object(assign);
    let chassis_objs: Vec<&Obj> = by_part.get("chassis").cloned().unwrap_or_default();
    let arm_box = bbox(by_part.get("arm").map(|v| v.as_slice()).unwrap_or(&[]));
    let bucket_box = bbox(by_part.get("bucket").map(|v| v.as_slice()).unwrap_or(&[]));
    let loader = loader && arm_box.is_some() && bucket_box.is_some();
    let exc_boxes = if exc { [("house", bbox(by_part.get("house").map(|v| v.as_slice()).unwrap_or(&[]))), ("boom", bbox(by_part.get("boom").map(|v| v.as_slice()).unwrap_or(&[]))), ("stick", bbox(by_part.get("stick").map(|v| v.as_slice()).unwrap_or(&[]))), ("bucket", bbox(by_part.get("bucket").map(|v| v.as_slice()).unwrap_or(&[])))] } else { [("house", None), ("boom", None), ("stick", None), ("bucket", None)] };
    let exc_ok = exc && exc_boxes.iter().all(|(_, b)| b.is_some());
    if exc && !exc_ok { notes.push("the excavator needs objects for the house, a boom, a stick (or dipper, or arm) and a bucket: built a plain tracked machine (name them, or add the joints by hand)".into()); }
    if template == "tracked_loader" && !loader { notes.push("no arm and bucket objects were recognised: built a plain tracked machine (name them arm/boom/lift and bucket/bkt, or add the joints by hand)".into()); }

    // ---- the hull and the tracks
    let (clo, chi) = bbox(&chassis_objs).unwrap_or(([-1.0; 3], [1.0; 3]));
    let width = (chi[0] - clo[0]).max(0.2);
    let tracks: Vec<&Obj> = vis.iter().cloned().filter(|o| is_track(o)).collect();
    let (tx, tw, tlen, tbot, th) = match bbox(&tracks) {
        Some((tl, th_)) => {
            let sides: Vec<f64> = tracks.iter().map(|o| ((o.lo[0] + o.hi[0]) / 2.0).abs()).filter(|x| *x > 0.05).collect();
            let x = if sides.is_empty() { width * 0.36 } else { sides.iter().sum::<f64>() / sides.len() as f64 };
            let w = tracks.iter().map(|o| o.hi[0] - o.lo[0]).fold(0.0, f64::max);
            (x, w, th_[2] - tl[2], tl[1], th_[1] - tl[1])
        }
        None => { if template != "static" { notes.push("no objects named track, tread or crawler: the tracks are sized from the hull. Set x, width, radius and spacing under Drive".into()); }
                  (width * 0.36, width * 0.2, (chi[2] - clo[2]) * 0.8, clo[1].max(0.0), (chi[1] - clo[1]) * 0.35) }
    };
    let r = (0.25 * th).clamp(0.08, 0.6);
    let floor = clo[1].max(tbot + 2.0 * r);
    let (hx, hy, hz) = ((width / 2.0).clamp(0.05, 20.0), ((chi[1] - floor) / 2.0).clamp(0.05, 20.0), ((chi[2] - clo[2]) / 2.0).clamp(0.05, 20.0));
    let at = [(chi[0] + clo[0]) / 2.0, floor + hy, (chi[2] + clo[2]) / 2.0];
    let hull_mass = ((2.0 * hx) * (2.0 * hy) * (2.0 * hz) * 150.0).clamp(500.0, 80000.0).round();

    // ---- parts list (the part tree is the joint tree) and the starter item
    let mut parts = vec![json!({"name": "chassis", "parent": null, "origin": [0, 0, 0]})];
    let mut item = Map::new();
    item.insert("name".into(), p["mod"]["name"].clone());
    // paint areas from materials (slots guessed from names)
    let (areas, slots, paint) = paint_from_materials(scene, &mut notes);
    p["areas"] = Value::Object(areas);
    p["slots"] = Value::Object(slots);
    item.insert("model".into(), json!({"file": format!("{}.mesh", p["itemId"].as_str().unwrap_or("vehicle")), "paint": paint}));
    let moving = template != "static";
    let mut bodies = vec![json!({"name": "hull", "part": "chassis", "mass": hull_mass, "center_of_mass": vec3([at[0], floor + hy * 0.8, at[2]]),
        "hull": moving, "shape": [{"box": vec3([hx, hy, hz]), "at": vec3(at)}]})];
    let mut total_mass = hull_mass;
    let mut joints: Vec<Value> = vec![];
    let mut rams: Vec<Value> = vec![];
    let mut extra_controls: Vec<Value> = vec![];
    if exc_ok {
        let bx = |n: &str| exc_boxes.iter().find(|(k, _)| *k == n).and_then(|(_, b)| *b).unwrap();
        let ((hlo, hhi), (olo, ohi), (klo, khi), (ulo, uhi)) = (bx("house"), bx("boom"), bx("stick"), bx("bucket"));
        let mid = |lo: [f64; 3], hi: [f64; 3]| [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
        let abox = |lo: [f64; 3], hi: [f64; 3]| json!({"box": vec3([((hi[0] - lo[0]) / 2.0).max(0.02), ((hi[1] - lo[1]) / 2.0).max(0.02), ((hi[2] - lo[2]) / 2.0).max(0.02)]), "at": vec3(mid(lo, hi))});
        // pivots: the slew under the house's middle; the boom's foot at its rear, low; the stick's pin and the bucket's at each one's rear, mid height
        let slew = [(hlo[0] + hhi[0]) / 2.0, hlo[1].max(floor), (hlo[2] + hhi[2]) / 2.0];
        let cx = (olo[0] + ohi[0]) / 2.0;
        let foot = [cx, olo[1] + 0.3 * (ohi[1] - olo[1]), olo[2] + 0.05 * (ohi[2] - olo[2])];
        let spin = [cx, klo[1] + 0.5 * (khi[1] - klo[1]), klo[2] + 0.05 * (khi[2] - klo[2])];
        let bpin = [cx, ulo[1] + 0.5 * (uhi[1] - ulo[1]), ulo[2] + 0.1 * (uhi[2] - ulo[2])];
        for (n, par) in [("house", "chassis"), ("boom", "house"), ("stick", "boom"), ("bucket", "stick")] { parts.push(json!({"name": n, "parent": par, "origin": vec3(match n { "house" => slew, "boom" => foot, "stick" => spin, _ => bpin })})); }
        let hm = (hull_mass * 0.6).round().max(200.0); let (om, km, um) = ((hull_mass * 0.12).round().max(50.0), (hull_mass * 0.07).round().max(50.0), (hull_mass * 0.06).round().max(50.0));
        total_mass += hm + om + km + um;
        bodies.push(json!({"name": "house", "part": "house", "mass": hm, "center_of_mass": vec3(mid(hlo, hhi)), "shape": [abox(hlo, hhi)]}));
        bodies.push(json!({"name": "boom", "part": "boom", "mass": om, "center_of_mass": vec3(mid(olo, ohi)), "shape": [abox(olo, ohi)]}));
        bodies.push(json!({"name": "stick", "part": "stick", "mass": km, "center_of_mass": vec3(mid(klo, khi)), "shape": [abox(klo, khi)]}));
        let (blen, bh) = (uhi[2] - ulo[2], uhi[1] - ulo[1]);
        bodies.push(json!({"name": "bucket", "part": "bucket", "mass": um, "center_of_mass": vec3(mid(ulo, uhi)),
            "cut": {"sharpness": 0.02, "face": {"width": r3((uhi[0] - ulo[0]).clamp(0.02, 40.0)), "height": r3((0.8 * bh).clamp(0.02, 20.0)), "thickness": 0.1, "at": vec3([cx, ulo[1] + 0.4 * bh, uhi[2] - 0.05 * blen])}},
            "shape": [abox(ulo, uhi)]}));
        joints.push(json!({"name": "slew", "kind": "hinge", "parent": "hull", "child": "house", "at": vec3(slew), "axis": [0, -1, 0], "turns": true}));
        joints.push(json!({"name": "boom", "kind": "hinge", "parent": "house", "child": "boom", "at": vec3(foot), "axis": [-1, 0, 0], "min_deg": -40, "max_deg": 50}));
        joints.push(json!({"name": "stick", "kind": "hinge", "parent": "boom", "child": "stick", "at": vec3(spin), "axis": [1, 0, 0], "min_deg": -80, "max_deg": 60}));
        joints.push(json!({"name": "bucket", "kind": "hinge", "parent": "stick", "child": "bucket", "at": vec3(bpin), "axis": [1, 0, 0], "min_deg": -90, "max_deg": 60}));
        // the arm lies in the house's plane: the game holds the stick and the bucket there straight from the house
        item.insert("plane".into(), json!([{"name": "stick_plane", "parent": "house", "child": "stick", "at": vec3(spin), "normal": [1, 0, 0]}, {"name": "bucket_plane", "parent": "house", "child": "bucket", "at": vec3(bpin), "normal": [1, 0, 0]}]));
        rams.push(json!({"name": "swing_ram", "joint": "slew", "pump": "pump", "ask": "swing.value", "rate_deg": 30, "relief": 4000000, "brake": 300000}));
        rams.push(json!({"name": "boom_ram", "joint": "boom", "pump": "pump", "ask": "boom.value", "rate_deg": 12, "relief": 9000000}));
        rams.push(json!({"name": "stick_ram", "joint": "stick", "pump": "pump", "ask": "stick.value", "rate_deg": 20, "relief": 7000000}));
        rams.push(json!({"name": "bucket_ram", "joint": "bucket", "pump": "pump", "ask": "bucket.value", "rate_deg": 30, "relief": 5000000}));
        extra_controls.push(json!({"name": "swing", "label": "Swing", "kind": "axis", "ends": ["Left", "Right"], "key": "Z / C", "pad": "-LS x"}));
        extra_controls.push(json!({"name": "boom", "label": "Boom", "kind": "axis", "ends": ["Lower", "Raise"], "key": "Up / Down", "pad": "-RS y"}));
        extra_controls.push(json!({"name": "stick", "label": "Stick", "kind": "axis", "ends": ["Out", "In"], "key": "R / F", "pad": "-LS y"}));
        extra_controls.push(json!({"name": "bucket", "label": "Bucket", "kind": "axis", "ends": ["Dump", "Curl"], "key": "E / Q", "pad": "RS x"}));
        notes.push("the house, boom, stick and bucket pivots, masses, limits and ram figures are guesses from the parts' boxes: use the Pose tab to check them. The arm's planes and a swing brake are set; the quick coupler, thumb, hoses and the dig screen are not".into());
    }
    if loader {
        let ((alo, ahi), (blo, bhi)) = (arm_box.unwrap(), bucket_box.unwrap());
        let (alen, ah) = (ahi[2] - alo[2], ahi[1] - alo[1]);
        let lift = [0.0, alo[1] + 0.7 * ah, alo[2] + 0.1 * alen];
        let (blen, bh) = (bhi[2] - blo[2], bhi[1] - blo[1]);
        let tilt = [0.0, blo[1] + 0.45 * bh, blo[2] + 0.1 * blen];
        parts.push(json!({"name": "arm", "parent": "chassis", "origin": vec3(lift)}));
        parts.push(json!({"name": "bucket", "parent": "arm", "origin": vec3(tilt)}));
        let amass = (hull_mass * 0.12).round().max(50.0);
        let bmass = (hull_mass * 0.11).round().max(50.0);
        total_mass += amass + bmass;
        let abox = |lo: [f64; 3], hi: [f64; 3]| json!({"box": vec3([(hi[0] - lo[0]) / 2.0, ((hi[1] - lo[1]) / 2.0).max(0.02), ((hi[2] - lo[2]) / 2.0).max(0.02)]), "at": vec3([(hi[0] + lo[0]) / 2.0, (hi[1] + lo[1]) / 2.0, (hi[2] + lo[2]) / 2.0])});
        bodies.push(json!({"name": "arm", "part": "arm", "mass": amass, "center_of_mass": vec3([(alo[0] + ahi[0]) / 2.0, (alo[1] + ahi[1]) / 2.0, (alo[2] + ahi[2]) / 2.0]), "shape": [abox(alo, ahi)]}));
        bodies.push(json!({"name": "bucket", "part": "bucket", "mass": bmass, "center_of_mass": vec3([(blo[0] + bhi[0]) / 2.0, (blo[1] + bhi[1]) / 2.0, (blo[2] + bhi[2]) / 2.0]),
            "cut": {"sharpness": 0.02, "face": {"width": r3((bhi[0] - blo[0]).clamp(0.02, 40.0)), "height": r3((0.8 * bh).clamp(0.02, 20.0)), "thickness": 0.1, "at": vec3([0.0, blo[1] + 0.4 * bh, bhi[2] - 0.05 * blen])}},
            "shape": [abox(blo, bhi)]}));
        joints.push(json!({"name": "lift", "kind": "hinge", "parent": "hull", "child": "arm", "at": vec3(lift), "axis": [-1, 0, 0], "min_deg": 0, "max_deg": 45}));
        joints.push(json!({"name": "tilt", "kind": "hinge", "parent": "arm", "child": "bucket", "at": vec3(tilt), "axis": [-1, 0, 0], "min_deg": -45, "max_deg": 25}));
        rams.push(json!({"name": "lift_ram", "joint": "lift", "pump": "pump", "ask": "arm_lift.value", "rate_deg": 10, "relief": 6000000}));
        rams.push(json!({"name": "tilt_ram", "joint": "tilt", "pump": "pump", "ask": "bucket_tilt.value", "rate_deg": 25, "relief": 5000000}));
        extra_controls.push(json!({"name": "arm_lift", "label": "Lift arms", "kind": "axis", "ends": ["Lower", "Raise"], "key": "Up / Down", "pad": "-RS y"}));
        extra_controls.push(json!({"name": "bucket_tilt", "label": "Bucket tilt", "kind": "axis", "ends": ["Dump", "Curl"], "key": "E / Q", "pad": "RS x"}));
        notes.push("the arm and bucket pivots, masses, limits and ram figures are guesses from the parts' boxes: use the Pose tab (bottom left) to check them".into());
    }
    item.insert("body".into(), Value::Array(bodies));
    if !joints.is_empty() { item.insert("joint".into(), Value::Array(joints)); }
    if moving {
        let span = (tlen - 2.0 * r).max(0.0);
        let (stations, spacing) = if span < 0.1 { (2, (2.0 * r).clamp(0.05, 3.0)) } else {
            let n = ((span / (1.2 * r)).round() as i64 + 1).clamp(2, 16);
            (n, (span / (n - 1) as f64).clamp(0.05, 3.0))
        };
        item.insert("track_pair".into(), json!([{"name": "tracks", "x": r3(tx.clamp(0.1, 5.0)), "axle_y": r3(tbot + r), "stations": stations, "spacing": r3(spacing), "radius": r3(r), "width": r3(tw.clamp(0.05, 2.0))}]));
        item.insert("seat".into(), json!([{"name": "seat", "body": if exc_ok { "house" } else { "hull" }, "eye": vec3([hx.min(0.6) * 0.3, floor + hy * 1.15, at[2] - hz * 0.2])}]));
        item.insert("engine".into(), json!([{"name": "engine", "seat": "seat", "power": (total_mass * 9.0).clamp(1000.0, 2e6).round(), "idle_rpm": 800, "rated_rpm": 2200}]));
        let mut controls = vec![
            json!({"name": "throttle", "label": "Throttle", "kind": "axis", "key": "W / S", "pad": "-LS y", "stick": "-left y"}),
            json!({"name": "steer", "label": "Steer", "kind": "axis", "key": "D / A", "pad": "LS x", "stick": "left x"}),
            json!({"name": "brake", "label": "Brake", "kind": "hold", "key": "Space", "pad": "RT"})];
        controls.extend(extra_controls);
        item.insert("control".into(), Value::Array(controls));
        item.insert("filter".into(), json!([{"name": "travel", "throttle": "throttle.value", "steer": "steer.value"}]));
        if !rams.is_empty() { item.insert("pump".into(), json!([{"name": "pump", "engine": "engine"}])); item.insert("ram".into(), Value::Array(rams)); }
        item.insert("hydrostatic_drive".into(), json!([{"name": "drive", "engine": "engine", "tracks": "tracks", "left": "travel.left", "right": "travel.right", "brake": "brake.value",
            "rimpull": (total_mass * 23.0).clamp(1000.0, 2e6).round(), "top_speed": 3}]));
        notes.push("seat position, masses, engine power and drive figures are guesses: tune them in the editor".into());
    }
    p["parts"] = Value::Array(parts);
    p["item"] = Value::Object(item);
    notes.insert(0, format!("template: {}", templates().as_array().unwrap().iter().find(|t| t["id"] == template).and_then(|t| t["title"].as_str()).unwrap_or(template)));
    (p, notes)
}

/// Material -> paint area map, material -> slot map, and the starting [model.paint] colours. At most 32 areas: the least-used fold into the nearest colour.
fn paint_from_materials(scene: &Value, notes: &mut Vec<String>) -> (Map<String, Value>, Map<String, Value>, Map<String, Value>) {
    let mut areas = Map::new();
    let mut paint = Map::new();
    let mut slots = Map::new();
    let mats = scene["materials"].as_array().cloned().unwrap_or_default();
    for m in &mats {
        let mn = m["name"].as_str().unwrap_or("").to_string();
        let slot = guess_slot(&mn);
        slots.insert(mn.clone(), Value::String(slot.into()));
        if slot != "paint" { areas.insert(mn, Value::String(String::new())); continue; }
        let given = m["area"].as_str().unwrap_or("");
        let area = clean_name(if given.is_empty() { &mn } else { given }, 31).replace(' ', "_").to_lowercase();
        if !paint.contains_key(&area) { paint.insert(area.clone(), m["color"].clone()); }
        areas.insert(mn, Value::String(area));
    }
    let mut usage: HashMap<String, f64> = HashMap::new();
    for o in scene["objects"].as_array().cloned().unwrap_or_default() {
        for g in o["groups"].as_array().cloned().unwrap_or_default() {
            if let (Some(mi), Some(n)) = (g[2].as_i64(), g[1].as_f64()) {
                if let Some(a) = mats.get(mi as usize).and_then(|m| areas.get(m["name"].as_str().unwrap_or("")).and_then(|a| a.as_str())) { *usage.entry(a.to_string()).or_default() += n; }
            }
        }
    }
    let before = paint.len();
    while paint.len() > 32 {
        let small = paint.keys().min_by(|a, b| usage.get(*a).unwrap_or(&0.0).partial_cmp(usage.get(*b).unwrap_or(&0.0)).unwrap()).cloned().unwrap();
        let c = v3(&paint[&small]);
        let near = paint.keys().filter(|k| **k != small).min_by(|a, b| {
            let d = |k: &String| { let o = v3(&paint[k]); (0..3).map(|i| (o[i] - c[i]).powi(2)).sum::<f64>() };
            d(a).partial_cmp(&d(b)).unwrap()
        }).cloned().unwrap();
        for (_, a) in areas.iter_mut() { if a.as_str() == Some(&small) { *a = Value::String(near.clone()); } }
        let u = usage.remove(&small).unwrap_or(0.0);
        *usage.entry(near).or_default() += u;
        paint.remove(&small);
    }
    if before > 32 { notes.push(format!("{} materials made {} paint areas; the game takes at most 32, so the least-used areas were merged into the nearest colour (change this under Paint)", mats.len(), before)); }
    (areas, slots, paint)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap as Map2;
    use std::path::PathBuf;

    // a small tracked loader in Blender's frame (front along -X, up +Z): tracks, a cab, arms and a bucket
    fn scene() -> Value {
        let ob = |name: &str, lo: [f64; 3], hi: [f64; 3], chain: Vec<&str>| json!({"name": name, "type": "MESH", "hidden": false, "chain": chain, "bbox": [lo, hi],
            "v": [0, 0], "i": [0, 0], "groups": [], "origin": [0, 0, 0]});
        json!({"frame": "blender", "materials": [{"name": "Body_Yellow", "color": [0.9, 0.7, 0.1], "area": ""}, {"name": "Glass", "color": [0.5, 0.6, 0.7], "area": ""}],
               "empties": [], "objects": [
            ob("UC_Track_L", [-1.8, 0.7, 0.0], [1.8, 1.2, 1.2], vec![]), ob("UC_Track_R", [-1.8, -1.2, 0.0], [1.8, -0.7, 1.2], vec![]),
            ob("Hull", [-1.5, -0.7, 0.5], [1.4, 0.7, 1.6], vec![]), ob("Cab", [-0.2, -1.0, 1.4], [1.0, 1.0, 3.2], vec![]),
            ob("LiftArm_L", [-3.5, 0.5, 1.0], [-0.1, 0.7, 2.2], vec!["LiftArm"]), ob("LiftArm_R", [-3.5, -0.7, 1.0], [-0.1, -0.5, 2.2], vec!["LiftArm"]),
            ob("Bucket", [-4.4, -1.2, 0.1], [-3.4, 1.2, 1.5], vec!["Bucket"])]})
    }

    fn base() -> Value {
        json!({"format": 1, "source": {"kind": "blend", "path": "x.blend", "forward": "NEG_Y", "scale": 1.0, "shift": [0, 0, 0]}, "mod": {"id": "t", "name": "T", "author": "", "version": 1}, "itemId": "t", "item": {"name": "T"}})
    }

    fn findings(p: &Value) -> Vec<String> {
        let schema: Value = serde_json::from_str(include_str!("../schema.json")).unwrap();
        let files: Map2<String, PathBuf> = Map2::new();
        let parts = p["parts"].as_array().unwrap().iter().map(|x| crate::check::PartInfo { name: x["name"].as_str().unwrap().into(), parent: x["parent"].as_str().map(String::from) }).collect();
        let ctx = crate::check::Ctx { schema: &schema, parts, areas: None, mod_dir: None, files: &files, branch: "staging", rig: None };
        crate::check::check(&p["item"], &p["mod"], p["itemId"].as_str().unwrap(), &ctx).iter().filter(|f| f["level"] == "error").map(|f| f["msg"].as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn suggests_a_loader_and_builds_a_valid_one() {
        let (s, b) = (scene(), base());
        assert_eq!(suggest(&s, &{ let mut x = b.clone(); x["source"]["forward"] = json!("NEG_X"); x }), "tracked_loader");
        let (p, notes) = auto_setup(&s, &b, "");
        assert_eq!(p["source"]["forward"], "NEG_X", "{:?}", notes);
        let item = &p["item"];
        assert_eq!(item["joint"].as_array().unwrap().len(), 2);
        assert_eq!(item["ram"].as_array().unwrap().len(), 2);
        assert_eq!(item["body"].as_array().unwrap().len(), 3);
        let e = findings(&p);
        assert!(e.is_empty(), "{:?}", e);
        // arms and bucket recognised by bone and name
        assert_eq!(p["assign"]["LiftArm_L"]["part"], "arm");
        assert_eq!(p["assign"]["Bucket"]["part"], "bucket");
        assert_eq!(p["assign"]["Cab"]["part"], "chassis");
    }

    // an excavator in Blender's frame (front along -X, up +Z): tracks, a house with a cab, boom, stick and bucket
    fn excavator() -> Value {
        let ob = |name: &str, lo: [f64; 3], hi: [f64; 3], chain: Vec<&str>| json!({"name": name, "type": "MESH", "hidden": false, "chain": chain, "bbox": [lo, hi], "v": [0, 0], "i": [0, 0], "groups": [], "origin": [0, 0, 0]});
        json!({"frame": "blender", "materials": [{"name": "Body_Yellow", "color": [0.9, 0.7, 0.1], "area": ""}], "empties": [], "objects": [
            ob("Track_L", [-2.0, 0.9, 0.0], [2.0, 1.4, 1.0], vec![]), ob("Track_R", [-2.0, -1.4, 0.0], [2.0, -0.9, 1.0], vec![]),
            ob("Carriage", [-1.6, -0.9, 0.5], [1.6, 0.9, 1.2], vec![]),
            ob("Body_Upper", [-0.5, -1.2, 1.2], [2.0, 1.2, 2.6], vec![]), ob("Cab", [-1.2, -0.7, 1.2], [-0.4, 0.7, 3.0], vec![]),
            ob("Boom", [-5.0, -0.2, 1.4], [-1.0, 0.2, 2.6], vec!["Boom"]), ob("Stick", [-8.0, -0.15, 1.5], [-5.0, 0.15, 2.4], vec!["Stick"]),
            ob("Bucket", [-9.2, -0.6, 0.8], [-7.9, 0.6, 2.0], vec!["Bucket"])]})
    }

    #[test]
    fn suggests_an_excavator_and_builds_a_valid_one() {
        let (s, b) = (excavator(), base());
        assert_eq!(suggest(&s, &b), "tracked_excavator");
        let (p, notes) = auto_setup(&s, &b, "");
        let item = &p["item"];
        assert_eq!(item["body"].as_array().unwrap().len(), 5, "{:?}", notes);
        assert_eq!(item["joint"].as_array().unwrap().len(), 4);
        assert_eq!(item["joint"][0]["turns"], true);
        assert_eq!(item["plane"].as_array().unwrap().len(), 2);
        assert_eq!(item["ram"].as_array().unwrap().len(), 4);
        assert!(item["ram"][0]["brake"].is_number());
        assert_eq!(p["assign"]["Boom"]["part"], "boom");
        assert_eq!(p["assign"]["Stick"]["part"], "stick");
        assert_eq!(p["assign"]["Bucket"]["part"], "bucket");
        assert_eq!(p["assign"]["Cab"]["part"], "house");
        assert_eq!(p["assign"]["Carriage"]["part"], "chassis");
        let e = findings(&p);
        assert!(e.is_empty(), "{:?}", e);
    }

    #[test]
    fn an_excavator_without_a_bucket_falls_back_to_tracks() {
        let mut s = excavator(); s["objects"].as_array_mut().unwrap().retain(|o| o["name"] != "Bucket");
        let (p, notes) = auto_setup(&s, &base(), "tracked_excavator");
        assert!(p["item"]["plane"].is_null() && notes.iter().any(|n| n.contains("needs objects for the house")), "{:?}", notes);
    }

    #[test]
    fn tracked_and_static_templates_are_valid() {
        let (s, b) = (scene(), base());
        for t in ["tracked", "static"] {
            let (p, _) = auto_setup(&s, &b, t);
            let e = findings(&p);
            assert!(e.is_empty(), "{}: {:?}", t, e);
        }
        let (p, _) = auto_setup(&s, &b, "static");
        assert!(p["item"].get("seat").is_none() && p["item"].get("track_pair").is_none());
        let (p, _) = auto_setup(&s, &b, "tracked");
        assert!(p["item"]["joint"].is_null() && p["item"]["track_pair"].is_array());
    }

    // a six-wheeled truck in Blender's frame (front along -X, up +Z): tyres with rims inside, a cab, a frame, a bed and a spare on a rack
    fn truck(axles: &[f64]) -> Value {
        let ob = |name: &str, lo: [f64; 3], hi: [f64; 3]| json!({"name": name, "type": "MESH", "hidden": false, "chain": [], "bbox": [lo, hi], "v": [0, 0], "i": [0, 0], "groups": [], "origin": [0, 0, 0]});
        let mut objs = vec![ob("Frame", [-5.0, -0.9, 0.9], [4.5, 0.9, 1.4]), ob("Cab", [-5.0, -1.1, 1.4], [-2.6, 1.1, 3.4]), ob("Bed", [-2.2, -1.2, 1.4], [4.5, 1.2, 2.8]), ob("Spare_Tire", [0.0, 1.3, 2.0], [1.2, 1.8, 3.2])];
        for (i, x) in axles.iter().enumerate() { for (side, y) in [("L", 1.1_f64), ("R", -1.1_f64)] {
            objs.push(ob(&format!("Tire_{}{}", side, i), [x - 0.6, y - 0.25, 0.0], [x + 0.6, y + 0.25, 1.2]));
            objs.push(ob(&format!("Rim_{}{}", side, i), [x - 0.3, y - 0.2, 0.3], [x + 0.3, y + 0.2, 0.9]));
        } }
        json!({"frame": "blender", "materials": [{"name": "Paint_Yellow", "color": [0.9, 0.7, 0.1], "area": ""}, {"name": "Rubber", "color": [0.05, 0.05, 0.05], "area": ""}], "empties": [], "objects": objs})
    }

    #[test]
    fn wheeled_templates_build_valid_items() {
        let b = base();
        for (axles, lines) in [(vec![-3.5, 1.0, 3.0], 2usize), (vec![-3.5, 3.0], 2), (vec![-3.5, -1.0, 1.0, 3.0], 2)] {
            let s = truck(&axles);
            assert!(axle_lines(&wheel_clusters(&objs_game(&s, "NEG_X", 1.0, [0.0; 3]).iter().filter(|o| !o.hidden).collect::<Vec<_>>())).len() == axles.len(), "the spare on its rack is not a wheel; {:?}", axles);
            for t in ["wheeled", "wheeled_articulated"] {
                let mut bb = b.clone(); bb["source"]["forward"] = json!("NEG_X");
                let (p, notes) = auto_setup(&s, &bb, t);
                assert_eq!(p["source"]["forward"], "NEG_X", "{:?}", notes);
                let e = findings(&p);
                assert!(e.is_empty(), "{} {:?}: {:?}\n{:?}", t, axles, e, notes);
                assert_eq!(p["item"]["axle"].as_array().unwrap().len(), axles.len().min(4));
                assert!(p["item"]["wheel_drive"].is_array() && p["item"]["track_pair"].is_null());
                assert_eq!(p["item"]["body"].as_array().unwrap().len(), if t == "wheeled" { 1 } else { 2 });
                let _ = lines;
            }
        }
        let (p, _) = auto_setup(&truck(&[-3.5, 3.0]), &base(), "wheeled_articulated");
        assert!(p["item"]["steer"].is_array() && p["item"]["roll_spring"].is_array() && p["item"]["joint"][0]["kind"] == "articulation");
        assert_eq!(suggest(&truck(&[-3.5, 3.0]), &{ let mut x = base(); x["source"]["forward"] = json!("NEG_X"); x }), "wheeled");
    }

    #[test]
    fn words_are_matched_as_words() {
        assert!(has_word("LiftArm_L", &ARM_WORDS) && has_word("bkt.001", &BUCKET_WORDS) && has_word("UC_Track_L", &TRACK_WORDS));
        assert!(!has_word("alarm", &ARM_WORDS) && !has_word("armrest", &ARM_WORDS) && !has_word("Bucketeer", &BUCKET_WORDS));
    }
}

// ---------------------------------------------------------------- wheeled machines
const TYRE_WORDS: [&str; 3] = ["tire", "tyre", "tires"];
const WHEEL_WORDS: [&str; 6] = ["wheel", "wheels", "rim", "rims", "hub", "hubs"];

/// Wheels of a model: tyre objects seed one wheel each (or objects named wheel where nothing is named tyre); rims and hubs inside a tyre join it.
/// Only wheels standing on the ground count (a spare on a rack does not), and small round things (flywheels) are dropped.
fn wheel_clusters(vis: &[&Obj]) -> Vec<(([f64; 3], [f64; 3]), Vec<String>)> {
    let is_tyre = |o: &Obj| has_word(&o.name, &TYRE_WORDS);
    let has_tyre = vis.iter().any(|o| is_tyre(o));
    let is_seed = |o: &Obj| if has_tyre { is_tyre(o) } else { has_word(&o.name, &["wheel", "wheels"]) };
    let mut cands: Vec<&Obj> = vis.iter().cloned().filter(|o| is_seed(o) || has_word(&o.name, &WHEEL_WORDS)).collect();
    cands.sort_by(|a, b| (!is_seed(a), &a.name).cmp(&(!is_seed(b), &b.name)));
    let mut seeds: Vec<([f64; 3], [f64; 3])> = vec![];
    let mut cl: Vec<(([f64; 3], [f64; 3]), Vec<String>)> = vec![];
    for o in cands {
        let (ox, oy, oz) = (o.hi[0] - o.lo[0], o.hi[1] - o.lo[1], o.hi[2] - o.lo[2]);
        if ox > 1.6 * oy.max(oz) { continue; }
        let c = [(o.lo[0] + o.hi[0]) / 2.0, (o.lo[1] + o.hi[1]) / 2.0, (o.lo[2] + o.hi[2]) / 2.0];
        let found = seeds.iter().position(|b| {
            let g: Vec<f64> = (0..3).map(|i| 0.08 * (b.1[i] - b.0[i])).collect();
            let inside = |p: [f64; 3]| (0..3).all(|i| p[i] >= b.0[i] - g[i] && p[i] <= b.1[i] + g[i]);
            if is_seed(o) { inside(c) } else { inside(o.lo) && inside(o.hi) }
        });
        if found.is_none() && !is_seed(o) { continue; }
        match found {
            Some(i) => { for k in 0..3 { cl[i].0 .0[k] = cl[i].0 .0[k].min(o.lo[k]); cl[i].0 .1[k] = cl[i].0 .1[k].max(o.hi[k]); } cl[i].1.push(o.name.clone()); }
            None => { seeds.push((o.lo, o.hi)); cl.push(((o.lo, o.hi), vec![o.name.clone()])); }
        }
    }
    cl.retain(|(b, _)| { let (sx, sy, sz) = (b.1[0] - b.0[0], b.1[1] - b.0[1], b.1[2] - b.0[2]); sy > 0.2 && sz > 0.2 && sx > 0.05 && sx < sy * 1.6 });
    let ground = vis.iter().map(|o| o.lo[1]).fold(f64::MAX, f64::min);
    cl.retain(|(b, _)| b.0[1] - ground <= 0.05 + 0.08 * (b.1[1] - b.0[1]).max(b.1[2] - b.0[2]));
    let radius = |b: &([f64; 3], [f64; 3])| (b.1[1] - b.0[1]).max(b.1[2] - b.0[2]);
    if let Some(big) = cl.iter().map(|c| radius(&c.0)).fold(None, |m: Option<f64>, r| Some(m.map_or(r, |x| x.max(r)))) { cl.retain(|c| radius(&c.0) >= 0.6 * big); }
    cl
}

struct AxleLine { z: f64, y: f64, track: f64 }

/// Wheels grouped by where they stand along the machine, front first.
fn axle_lines(cl: &[(([f64; 3], [f64; 3]), Vec<String>)]) -> Vec<AxleLine> {
    let mut groups: Vec<(f64, Vec<[f64; 3]>, f64)> = vec![]; // (z, centres, radius)
    for (b, _) in cl {
        let c = [(b.0[0] + b.1[0]) / 2.0, (b.0[1] + b.1[1]) / 2.0, (b.0[2] + b.1[2]) / 2.0];
        let r = (b.1[1] - b.0[1]).max(b.1[2] - b.0[2]) / 2.0;
        match groups.iter_mut().find(|g| (g.0 - c[2]).abs() < 0.5 * r) { Some(g) => g.1.push(c), None => groups.push((c[2], vec![c], r)) }
    }
    groups.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    groups.into_iter().map(|(_, cs, _)| {
        let n = cs.len() as f64;
        let z = cs.iter().map(|c| c[2]).sum::<f64>() / n;
        let y = cs.iter().map(|c| c[1]).sum::<f64>() / n;
        let track = 2.0 * cs.iter().map(|c| c[0].abs()).sum::<f64>() / n;
        AxleLine { z, y, track: track.clamp(0.2, 10.0) }
    }).collect()
}

/// A wheeled starter: one rigid body, or (articulated) a tractor and a trailer frame on a hitch articulation that steers. Format 2 wheels do not steer.
fn build_wheeled(mut p: Value, mut notes: Vec<String>, scene: &Value, template: &str, vis: &[&Obj], all: &[Obj]) -> (Value, Vec<String>) {
    let articulated = template == "wheeled_articulated";
    notes.insert(0, format!("template: {}", templates().as_array().unwrap().iter().find(|t| t["id"] == template).and_then(|t| t["title"].as_str()).unwrap_or(template)));
    let cl = wheel_clusters(vis);
    let lines = axle_lines(&cl);
    let (areas, slots, paint) = paint_from_materials(scene, &mut notes);
    p["areas"] = Value::Object(areas);
    p["slots"] = Value::Object(slots);
    let mut item = Map::new();
    item.insert("name".into(), p["mod"]["name"].clone());
    item.insert("model".into(), json!({"file": format!("{}.mesh", p["itemId"].as_str().unwrap_or("vehicle")), "paint": paint}));
    let wheel_objs: Vec<&String> = cl.iter().flat_map(|c| c.1.iter()).collect();
    let body_objs: Vec<&Obj> = vis.iter().cloned().filter(|o| !wheel_objs.contains(&&o.name)).collect();
    if lines.len() < 2 {
        notes.push(format!("found {} wheel line(s): a wheeled machine stands on exactly two axle lines, so this is a static item (name the tyres tire or tyre, and check that they touch the ground)", lines.len()));
        let (lo, hi) = bbox(&vis.to_vec()).unwrap_or(([-1.0; 3], [1.0; 3]));
        p["parts"] = json!([{"name": "chassis", "parent": null, "origin": [0, 0, 0]}]);
        let mut assign = Map::new();
        for o in vis { assign.insert(o.name.clone(), json!({"part": "chassis"})); }
        for o in all { if o.hidden { assign.insert(o.name.clone(), json!({"exclude": true})); } }
        p["assign"] = Value::Object(assign);
        item.insert("body".into(), json!([{"name": "hull", "part": "chassis", "mass": 1000, "center_of_mass": vec3([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0]),
            "shape": [{"box": vec3([(hi[0] - lo[0]) / 2.0, (hi[1] - lo[1]) / 2.0, (hi[2] - lo[2]) / 2.0]), "at": vec3([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0])}]}]));
        p["item"] = Value::Object(item);
        return (p, notes);
    }
    // exactly two lines: [front] [rear] as single axles, or a bogie standing for two neighbours
    let n = lines.len();
    let (front, rear): (Vec<usize>, Vec<usize>) = match n { 2 => (vec![0], vec![1]), 3 => (vec![0], vec![1, 2]), 4 => (vec![0, 1], vec![2, 3]), _ => (vec![0, 1], vec![n - 2, n - 1]) };
    if n > 4 { notes.push(format!("{} axles found: a machine has two axle lines of at most two axles, so the first two and the last two are axles and the {} in between stay plain geometry", n, n - 4)); }
    let hitch_z = (lines[*front.last().unwrap()].z + lines[rear[0]].z) / 2.0;
    // parts and bodies
    let mut assign = Map::new();
    let part_of_z = |z: f64| if articulated && z < hitch_z { "trailer" } else if articulated { "tractor" } else { "chassis" };
    for o in vis { assign.insert(o.name.clone(), json!({"part": part_of_z((o.lo[2] + o.hi[2]) / 2.0)})); }
    for o in all { if o.hidden { assign.insert(o.name.clone(), json!({"exclude": true})); } }
    p["assign"] = Value::Object(assign);
    let sel = |part: &str| -> Vec<&Obj> { body_objs.iter().cloned().filter(|o| part_of_z((o.lo[2] + o.hi[2]) / 2.0) == part).collect() };
    let rad = cl.iter().map(|c| (c.0 .1[1] - c.0 .0[1]).max(c.0 .1[2] - c.0 .0[2]) / 2.0).sum::<f64>() / cl.len() as f64;
    let wid = cl.iter().map(|c| c.0 .1[0] - c.0 .0[0]).fold(0.0, f64::max);
    let hub = lines.iter().map(|l| l.y).sum::<f64>() / n as f64;
    let mk_box = |objs: &[&Obj]| -> Option<(Value, f64, f64)> {
        let (lo, hi) = bbox(objs)?;
        let floor = lo[1].max(hub);
        let (hx, hy, hz) = (((hi[0] - lo[0]) / 2.0).clamp(0.05, 20.0), ((hi[1] - floor) / 2.0).clamp(0.05, 20.0), ((hi[2] - lo[2]) / 2.0).clamp(0.05, 20.0));
        let at = [(hi[0] + lo[0]) / 2.0, floor + hy, (hi[2] + lo[2]) / 2.0];
        Some((json!({"box": vec3([hx, hy, hz]), "at": vec3(at)}), hx * hy * hz * 8.0 * 150.0, at[2]))
    };
    let mut bodies: Vec<Value> = vec![];
    let mut parts = vec![];
    let mut total = 0.0;
    let names: Vec<(&str, &str)> = if articulated { vec![("tractor", "tractor"), ("trailer_frame", "trailer")] } else { vec![("hull", "chassis")] };
    for (i, (bn, part)) in names.iter().enumerate() {
        let objs = sel(part);
        let (shape, mass, zc) = mk_box(&objs).unwrap_or((json!({"box": [1, 0.5, 1], "at": [0, hub + 0.5, if i == 0 { hitch_z + 1.0 } else { hitch_z - 1.0 }]}), 1000.0, 0.0));
        let mass = mass.clamp(300.0, 60000.0).round();
        total += mass;
        let at = shape["at"].clone();
        let mut b = json!({"name": bn, "part": part, "mass": mass, "center_of_mass": [at[0], at[1], at[2]], "hull": true, "shape": [shape]});
        if i == 1 { b["origin"] = json!([0, 0, 0]); b.as_object_mut().unwrap().remove("origin"); }
        let _ = zc;
        bodies.push(b);
        parts.push(if i == 0 { json!({"name": part, "parent": null, "origin": [0, 0, 0]}) } else { json!({"name": part, "parent": names[0].1, "origin": [0, hub, r3(hitch_z)]}) });
    }
    item.insert("body".into(), Value::Array(bodies));
    p["parts"] = Value::Array(parts);
    // wheels and axles
    item.insert("wheels".into(), json!({"radius": r3(rad.clamp(0.05, 3.0)), "width": r3(wid.clamp(0.05, 3.0)), "mass": 300, "suspension_min": 0.0, "suspension_max": 0.2, "suspension_freq": 2.2, "suspension_damping": 0.6,
        "tyre_freq": 2.2, "tyre_damping": 0.6, "rim_radius": r3((rad * 0.4).clamp(0.01, 2.9)), "friction": 1.0, "wear": 3, "tyre_pressure": 300, "shear_gain": 1, "rolling_resistance": 0.03, "compact_depth": 0.6}));
    let body_of = |li: usize| if articulated && li >= rear[0] { "trailer_frame" } else if articulated { "tractor" } else { "hull" };
    let mut axles = vec![];
    let mut bogies = vec![];
    let line_idx: Vec<usize> = front.iter().chain(rear.iter()).cloned().collect();
    for (k, group) in [&front, &rear].iter().enumerate() {
        let bogie = group.len() == 2;
        let (y, track) = (group.iter().map(|i| lines[*i].y).sum::<f64>() / group.len() as f64, group.iter().map(|i| lines[*i].track).sum::<f64>() / group.len() as f64);
        let mut names = vec![];
        for (j, li) in group.iter().enumerate() {
            let name = format!("{}_axle{}", if k == 0 { "front" } else { "rear" }, if bogie { (j + 1).to_string() } else { String::new() });
            names.push(name.clone());
            axles.push(json!({"name": name, "body": body_of(*li), "z": r3(lines[*li].z), "y": r3(if bogie { y } else { lines[*li].y }), "track": r3(if bogie { track } else { lines[*li].track }), "mount": if bogie { "tyre" } else { "strut" }}));
        }
        if bogie { bogies.push(json!({"name": if k == 0 { "front_bogie" } else { "rear_bogie" }, "axles": names, "pitch_max_deg": 20, "rate": 0.6})); }
    }
    let _ = line_idx;
    let first_axle = axles[0]["name"].as_str().unwrap().to_string();
    let all_axles: Vec<String> = axles.iter().map(|a| a["name"].as_str().unwrap().to_string()).collect();
    item.insert("axle".into(), Value::Array(axles));
    if !bogies.is_empty() { item.insert("bogie".into(), Value::Array(bogies)); }
    if articulated {
        item.insert("joint".into(), json!([{"name": "hitch", "kind": "articulation", "parent": "tractor", "child": "trailer_frame", "at": vec3([0.0, hub, hitch_z]),
            "axes": [{"name": "roll", "axis": [0, 0, 1], "min_deg": -15, "max_deg": 15}, {"name": "steer", "axis": [0, 1, 0], "min_deg": -45, "max_deg": 45, "hz": 4, "damping": 1}]}]));
        item.insert("steer".into(), json!([{"name": "steering", "joint": "hitch.steer", "engine": "engine", "ask": "steer.value", "held": true, "torque": 250000, "rate_deg": 34}]));
        item.insert("roll_spring".into(), json!([{"name": "roll_spring", "joint": "hitch.roll", "body": "tractor", "axle": first_axle, "k": 10, "from_deg": 0.5, "to_deg": 3, "max": 0.3}]));
    }
    let seat_body = names[0].0;
    let (lo, hi) = bbox(&sel(names[0].1)).unwrap_or(([-1.0; 3], [1.0; 3]));
    item.insert("seat".into(), json!([{"name": "seat", "body": seat_body, "eye": vec3([((hi[0] - lo[0]) / 2.0).min(0.6) * 0.5, lo[1].max(hub) + (hi[1] - lo[1].max(hub)) * 0.8, hi[2] - (hi[2] - lo[2]) * 0.25])}]));
    item.insert("engine".into(), json!([{"name": "engine", "seat": "seat", "power": (total * 10.0).clamp(1000.0, 2e6).round(), "idle_rpm": 800, "rated_rpm": 2200}]));
    let mut controls = vec![
        json!({"name": "throttle", "label": "Throttle", "kind": "axis", "key": "W / S", "pad": "-LS y", "stick": "-left y"}),
        json!({"name": "brake", "label": "Brake", "kind": "hold", "key": "Space", "pad": "RT"}),
        json!({"name": "park", "label": "Parking brake", "kind": "press", "key": "P", "pad": "Y"})];
    if articulated { controls.insert(1, json!({"name": "steer", "label": "Steer", "kind": "axis", "ends": ["right", "left"], "key": "A / D", "pad": "-LS x", "stick": "-left x"})); }
    item.insert("control".into(), Value::Array(controls));
    item.insert("wheel_drive".into(), json!([{"name": "drive", "engine": "engine", "axles": all_axles, "throttle": "throttle.value", "brake": "brake.value", "park": "park.value",
        "rimpull": (total * 10.0).clamp(1000.0, 2e6).round(), "rise_s": 0.5, "brake_rise_s": 0.1, "top_speed": 12, "gear_ratios": [6.0, 3.4, 2.0, 1.1], "reverse_ratios": [-1.1], "differential_ratio": 25}]));
    notes.push(format!("{} wheels found on {} axle(s), standing on two axle lines; masses, the seat, engine power and the drive are guesses to tune", cl.len(), n.min(4)));
    if !articulated { notes.push("format 2 wheels do not steer: this machine drives straight. Use the articulated template for a machine that steers through a hitch".into()); }
    else { notes.push(format!("the hitch articulation was put between the two axle lines (z = {:.2}); move it to the real pivot and check it with the pose preview", hitch_z)); }
    p["item"] = Value::Object(item);
    (p, notes)
}
