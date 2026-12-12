//! Format 1 to format 2: turn a mod format 1 item (the old README's tables) into a format 2 item, and say exactly what happened to every part.
//!
//! The two formats describe a machine differently. Format 1 named what a machine *has* (`[tyres]`, `[[axle]]`, `[drive]`, `[seat]`, a lever word such as
//! `lift`); format 2 describes bodies and joints and then one row per unit (engine, pump, ram, drive, control ...) joined by named signals. So a few keys
//! translate one to one (`[[body.box]]` is `shape`, `[camera]` is the seat's `chase_*` keys), some need rows format 2 insists on and format 1 had no word for
//! (every ram needs a pump, a pump an engine), and some have no counterpart at all (mounts, buckets, intakes and outlets, sounds played by a script).
//! The report lists all four kinds, so nothing is converted or left out silently.
//!
//! Each entry's status is one of:
//!  - `converted`: translated one to one (a rename or a reshaping, the meaning unchanged)
//!  - `added`:     a format 2 row or key that format 1 had no table for, made so the machine still works
//!  - `changed`:   translated, but format 2 means something a little different: read the note
//!  - `dropped`:   left out: format 2 cannot say it; the note says why and what to do instead
use serde_json::{json, Map, Value};

#[derive(Clone, Debug)]
pub struct Entry { pub status: &'static str, pub from: String, pub to: String, pub note: String, pub count: u32 }

#[derive(Default)]
pub struct Report(pub Vec<Entry>);
impl Report {
    fn add(&mut self, status: &'static str, from: &str, to: &str, note: &str) {
        if let Some(e) = self.0.iter_mut().find(|e| e.status == status && e.from == from && e.to == to && e.note == note) { e.count += 1; return; }
        self.0.push(Entry { status, from: from.into(), to: to.into(), note: note.into(), count: 1 });
    }
    pub fn to_json(&self) -> Value {
        let mut counts = Map::new();
        for e in &self.0 { let c = counts.entry(e.status.to_string()).or_insert(json!(0)); *c = json!(c.as_u64().unwrap_or(0) + e.count as u64); }
        json!({"from": 1, "to": 2, "counts": counts,
               "entries": self.0.iter().map(|e| json!({"status": e.status, "from": e.from, "to": e.to, "note": e.note, "count": e.count})).collect::<Vec<_>>()})
    }
}

const TABLES: [&str; 24] = ["body", "tyres", "axle", "joint", "mount", "seat", "camera", "hitch", "tracks", "drive", "control", "bucket", "intake", "outlet", "recovery", "mesh", "paint",
    "cylinder", "link", "rocker", "sound", "script", "render", "name"];

fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] { v[k].as_array().map(|a| a.as_slice()).unwrap_or(&[]) }
/// A unit row's name must be unique among every unit row and control of the item (and an id: no `_2` tail).
fn uniq(used: &mut Vec<String>, base: &str) -> String {
    let mut n = base.to_string();
    for suffix in ["", "_unit", "_row", "_main", "_extra"] { n = format!("{}{}", base, suffix); if !used.contains(&n) { break; } }
    used.push(n.clone()); n
}
fn copy(from: &Value, to: &mut Map<String, Value>, keys: &[&str]) { for k in keys { if !from[*k].is_null() { to.insert((*k).into(), from[*k].clone()); } } }

/// Convert one format 1 item. `branch` is the game build the result is for ("stable" has no seat camera keys).
pub fn convert_item(f1: &Value, branch: &str) -> (Value, Report) {
    let mut r = Report::default();
    let mut it = Map::new();
    if let Some(o) = f1.as_object() { for k in o.keys() { if !TABLES.contains(&k.as_str()) { r.add("dropped", k, "", "not a table format 1 knows either: left out"); } } }
    it.insert("name".into(), f1["name"].clone());
    r.add("converted", "name", "name", "");

    // ---- bodies: mesh is part, [[body.box]] is shape, edge is a cut
    let mut bodies = vec![];
    for b in arr(f1, "body") {
        let mut o = Map::new();
        copy(b, &mut o, &["name", "mass", "center_of_mass"]);
        if let Some(m) = b["mesh"].as_str() { o.insert("part".into(), json!(m)); r.add("converted", "[[body]] mesh", "[[body]] part", "the model part that draws the body"); }
        if let Some(e) = b["edge"].as_f64() {
            if bodies.is_empty() { r.add("dropped", "[[body]] edge on the first body", "", "format 2's root body cannot cut the ground; this machine's first body had an edge, so it now bears as an ordinary body"); }
            else { o.insert("cut".into(), json!({"sharpness": e})); r.add("converted", "[[body]] edge", "[[body]] cut = { sharpness }", "a body that cuts the ground, as a bucket or blade does"); }
        }
        let mut shapes = vec![];
        for bx in arr(b, "box") {
            let mut s = Map::new();
            s.insert("box".into(), bx["half"].clone()); s.insert("at".into(), bx["at"].clone());
            copy(bx, &mut s, &["rot_deg", "grains"]);
            if bx["off_ground"] == true { s.insert("ground".into(), json!(false)); r.add("converted", "[[body.box]] off_ground", "shape ground = false", "a box the ground does not meet"); }
            shapes.push(Value::Object(s)); r.add("converted", "[[body.box]] (at, half, rot_deg, grains)", "[[body]] shape (at, box, rot_deg, grains)", "");
        }
        o.insert("shape".into(), Value::Array(shapes));
        bodies.push(Value::Object(o)); r.add("converted", "[[body]] (name, mass, center_of_mass)", "[[body]]", "");
    }
    if !bodies.is_empty() { r.add("changed", "[[body]] bearing on the ground", "[[body]] hull", "format 1 bodies without an edge bear on the ground as a solid; in format 2 only a body with `hull = true` presses soft ground down. Set it on the body the machine rides on."); }
    it.insert("body".into(), Value::Array(bodies));

    // ---- controls: id is the name, name is the label
    let mut ctl_ids: Vec<String> = vec![];
    let mut controls: Vec<Value> = vec![];
    let seatless = !f1["seat"].is_object();
    for c in arr(f1, "control") {
        if seatless { r.add("dropped", "[[control]] on a machine with no seat", "", "format 1 let the seat of the machine that tows or carries this one work it; format 2 controls belong to the machine's own seat"); continue; }
        let id = c["id"].as_str().unwrap_or("").to_string();
        let mut o = Map::new();
        o.insert("name".into(), json!(id));
        o.insert("label".into(), c["name"].clone());
        o.insert("kind".into(), c.get("kind").cloned().unwrap_or(json!("axis")));
        copy(c, &mut o, &["ends", "key", "pad", "stick"]);
        r.add("converted", "[[control]] id, name, kind, ends, key, pad, stick", "[[control]] name, label, kind, ends, key, pad, stick", "id became the row's name, name became its label");
        if let Some(l) = c["like"].as_str() { r.add("dropped", "[[control]] like", "", &format!("'{}' borrowed a game control's bindings ('{}'); format 2 has no `like`, so the bindings are empty: set them in the Controls window", id, l)); }
        if !c["foot"].is_null() { r.add("dropped", "[[control]] foot", "", &format!("'{}' was worked by a player on foot at the machine; format 2 has no such controls", id)); }
        ctl_ids.push(id); controls.push(Value::Object(o));
    }
    let sig = |id: &str| -> Option<String> { if ctl_ids.iter().any(|c| c == id) { Some(format!("{}.value", id)) } else { None } };

    // ---- the seat, the engine, and what the seat drives
    let has_seat = f1["seat"].is_object();
    let mut used: Vec<String> = ctl_ids.clone();
    let (n_seat, n_engine, n_tracks, n_filter, n_drive, n_pump, n_hitch) = (uniq(&mut used, "cab"), uniq(&mut used, "engine"), uniq(&mut used, "tracks"), uniq(&mut used, "travel"), uniq(&mut used, "drive"), uniq(&mut used, "pump"), uniq(&mut used, "hitch"));
    let mut engine_made = false;
    let mut drive_brake_out: Option<String> = None;
    let mut extra_controls: Vec<Value> = vec![];
    if has_seat {
        let s = &f1["seat"];
        let mut seat = Map::new();
        seat.insert("name".into(), json!(n_seat.clone())); seat.insert("body".into(), s["body"].clone()); seat.insert("eye".into(), s["at"].clone());
        r.add("converted", "[seat] body, at", "[[seat]] body, eye", "the driver's eye");
        if let Some(c) = f1["camera"].as_object() {
            if branch == "stable" { r.add("dropped", "[camera]", "", "the seat's chase-camera keys are not in the stable build; switch the vehicle to staging2 to keep them"); }
            else {
                for (from, to) in [("distance_scale", "chase_distance_scale"), ("set", "chase_set"), ("speed_full", "chase_speed_full"), ("elevation_offset_deg", "chase_elevation_offset_deg")] {
                    if let Some(v) = c.get(from) { seat.insert(to.into(), v.clone()); r.add("converted", &format!("[camera] {}", from), &format!("[[seat]] {}", to), "the chase camera"); }
                }
            }
        }
        it.insert("seat".into(), json!([Value::Object(seat)]));
        let d = &f1["drive"];
        let mut eng = Map::new();
        eng.insert("name".into(), json!(n_engine.clone())); eng.insert("seat".into(), json!(n_seat.clone()));
        match d["power"].as_f64() { Some(p) => { eng.insert("power".into(), json!(p)); r.add("converted", "[drive] power", "[[engine]] power", ""); } None => { eng.insert("power".into(), json!(150000)); r.add("added", "", "[[engine]] power = 150000", "format 1 had no power for this seat (a script flies it); format 2 needs one: set it"); } }
        for (from, to) in [("engine_min_rpm", "idle_rpm"), ("engine_max_rpm", "rated_rpm"), ("start_s", "start_s")] { if let Some(v) = d.get(from).filter(|v| !v.is_null()) { eng.insert(to.into(), v.clone()); r.add("converted", &format!("[drive] {}", from), &format!("[[engine]] {}", to), ""); } }
        r.add("added", "", "[[engine]]", "format 2 gives the seat its own engine row; the seat's taking cranks it");
        it.insert("engine".into(), json!([Value::Object(eng)])); engine_made = true;

        let tracks = f1["tracks"].is_object();
        let axles = arr(f1, "axle");
        let driven: Vec<usize> = axles.iter().enumerate().filter(|(_, a)| a["driven"] == true).map(|(i, _)| i).collect();
        if tracks {
            let t = &f1["tracks"];
            let mut tp = Map::new();
            tp.insert("name".into(), json!(n_tracks.clone()));
            for (from, to) in [("x", "x"), ("axle_y", "axle_y"), ("road_wheels", "stations"), ("wheel_spacing", "spacing"), ("radius", "radius"), ("width", "width"), ("longitudinal_friction", "longitudinal_friction"), ("lateral_friction", "lateral_friction")] {
                if let Some(v) = t.get(from).filter(|v| !v.is_null()) { tp.insert(to.into(), v.clone()); r.add("converted", &format!("[tracks] {}", from), &format!("[[track_pair]] {}", to), ""); }
            }
            for k in ["suspension_min", "suspension_max", "suspension_freq", "suspension_damping"] { if !t[k].is_null() { r.add("dropped", &format!("[tracks] {}", k), "", "format 2 tracks are a rigid frame with no sprung road wheels"); } }
            if t["body"] != arr(f1, "body").first().map(|b| b["name"].clone()).unwrap_or(Value::Null) { r.add("changed", "[tracks] body", "[[track_pair]]", "format 2 puts the tracks under the first (root) body; they were on another body here"); }
            it.insert("track_pair".into(), json!([Value::Object(tp)])); r.add("converted", "[tracks]", "[[track_pair]]", "");
            // the travel levers: left and right, or throttle and steer mixed into both belts by a filter
            let name_of = |k: &str| d[k].as_str().map(String::from);
            let (left, right): (String, String);
            match (name_of("left").and_then(|c| sig(&c)), name_of("right").and_then(|c| sig(&c))) {
                (Some(l), Some(rr)) => { left = l; right = rr; r.add("converted", "[drive] left, right", "[[hydrostatic_drive]] left, right", "one lever a belt"); }
                _ => {
                    let thr = name_of("throttle").and_then(|c| sig(&c)); let st = name_of("steer").and_then(|c| sig(&c));
                    if d["throttle"].as_str() == Some("script") || d["steer"].as_str() == Some("script") { r.add("dropped", "[drive] throttle / steer = \"script\"", "", "format 1 let the script set the travel levers; format 2 scripts cannot write a control, so the travel mix reads 0 there"); }
                    it.insert("filter".into(), json!([{"name": n_filter.clone(), "throttle": thr.clone().map(Value::String).unwrap_or(json!(0)), "steer": st.clone().map(Value::String).unwrap_or(json!(0))}]));
                    r.add("added", "[drive] throttle, steer", "[[filter]] travel", "format 2 mixes the stick's forward and sideways into the two belts with a travel mix row");
                    left = format!("{}.left", n_filter); right = format!("{}.right", n_filter);
                }
            }
            let mut hd = Map::new();
            hd.insert("name".into(), json!(n_drive.clone())); hd.insert("engine".into(), json!(n_engine.clone())); hd.insert("tracks".into(), json!(n_tracks.clone()));
            hd.insert("left".into(), json!(left)); hd.insert("right".into(), json!(right));
            if let Some(b) = name_of("brake").and_then(|c| sig(&c)) { hd.insert("brake".into(), json!(b)); r.add("converted", "[drive] brake", "[[hydrostatic_drive]] brake", ""); }
            for k in ["rimpull", "top_speed", "stroke_s", "brake_rise_s", "pivot_speed", "turn_speed"] { if !d[k].is_null() { hd.insert(k.into(), d[k].clone()); r.add("converted", &format!("[drive] {}", k), &format!("[[hydrostatic_drive]] {}", k), ""); } }
            for k in ["stall_rpm"] { if !d[k].is_null() { r.add("dropped", &format!("[drive] {}", k), "", "a track drive has no lugging-revs key in format 2 (a wheel drive does)"); } }
            for k in ["rise_s", "steer_rate", "reverse_assist"] { if !d[k].is_null() { r.add("dropped", &format!("[drive] {}", k), "", "a wheels-only key"); } }
            it.insert("hydrostatic_drive".into(), json!([Value::Object(hd)])); r.add("converted", "[drive]", "[[hydrostatic_drive]]", "the tracks' drive");
            drive_brake_out = Some(format!("{}.brake", n_drive));
        } else if !axles.is_empty() && !driven.is_empty() {
            let thr = d["throttle"].as_str().and_then(|c| sig(c));
            let brk = d["brake"].as_str().and_then(|c| sig(c));
            if d["throttle"].as_str() == Some("script") || d["steer"].as_str() == Some("script") || d["brake"].as_str() == Some("script") { r.add("dropped", "[drive] throttle / brake = \"script\"", "", "format 1 let the script set that lever; format 2 scripts cannot write a control, so it reads 0 here"); }
            let mut wd = Map::new();
            wd.insert("name".into(), json!(n_drive.clone())); wd.insert("engine".into(), json!(n_engine.clone()));
            wd.insert("axles".into(), json!(driven.iter().map(|i| format!("axle{}", i + 1)).collect::<Vec<_>>()));
            wd.insert("throttle".into(), thr.map(Value::String).unwrap_or(json!(0)));
            wd.insert("brake".into(), brk.map(Value::String).unwrap_or(json!(0)));
            for k in ["rimpull", "top_speed", "rise_s", "brake_rise_s", "stall_rpm"] { if !d[k].is_null() { wd.insert(k.into(), d[k].clone()); r.add("converted", &format!("[drive] {}", k), &format!("[[wheel_drive]] {}", k), ""); } }
            for k in ["stroke_s", "pivot_speed", "turn_speed"] { if !d[k].is_null() { r.add("dropped", &format!("[drive] {}", k), "", "a tracks-only key"); } }
            if !d["steer_rate"].is_null() || !d["steer"].is_null() { r.add("dropped", "[drive] steer, steer_rate and [[axle]] steer_deg", "", "format 2 wheels do not steer except on a road drive's first axle (staging2) or by an articulation: use a road drive, or an articulated joint with a steer row"); }
            if d["reverse_assist"] == true { r.add("changed", "[drive] reverse_assist", "(the seat)", "format 2's seat brakes a reverse pedal while rolling forward by itself where the throttle is a control's value"); }
            it.insert("wheel_drive".into(), json!([Value::Object(wd)])); r.add("converted", "[drive]", "[[wheel_drive]]", "the wheels' drive");
            drive_brake_out = Some(format!("{}.brake", n_drive));
        } else if !tracks && axles.is_empty() { r.add("changed", "[seat] with no tracks or driven axles", "[[seat]] + [[engine]]", "format 1 flew this seat by script; format 2 needs a drive (tracks, a wheel drive or a road drive) for any seat, so the checker will say so"); }
    } else if !f1["drive"].is_null() || !f1["tracks"].is_null() { r.add("dropped", "[drive] / [tracks] without a [seat]", "", "format 1 refuses these without a seat too"); }

    // ---- wheels: [tyres] and [[axle]] (a tyre-mounted wheel, as format 1's tyres give)
    let axles = arr(f1, "axle");
    if !axles.is_empty() && f1["tyres"].is_object() {
        let t = &f1["tyres"];
        let mut w = Map::new();
        for (from, to) in [("radius", "radius"), ("width", "width"), ("mass", "mass"), ("rim_radius", "rim_radius"), ("freq", "tyre_freq"), ("pressure", "tyre_pressure")] {
            if let Some(v) = t.get(from).filter(|v| !v.is_null()) { w.insert(to.into(), v.clone()); r.add(if from == to { "converted" } else { "converted" }, &format!("[tyres] {}", from), &format!("[wheels] {}", to), ""); }
        }
        if !t["mesh"].is_null() { r.add("dropped", "[tyres] mesh", "", "format 2 draws the wheel model through a rig file's [[road_wheel]] rows, not a table key"); }
        it.insert("wheels".into(), Value::Object(w));
        let mut outs = vec![];
        for (i, a) in axles.iter().enumerate() {
            let mut o = Map::new();
            o.insert("name".into(), json!(format!("axle{}", i + 1))); o.insert("body".into(), a["body"].clone());
            o.insert("z".into(), a["at"][2].clone()); o.insert("y".into(), a["at"][1].clone()); o.insert("track".into(), a["track"].clone());
            o.insert("mount".into(), json!("tyre"));
            outs.push(Value::Object(o)); r.add("converted", "[[axle]] body, at, track", "[[axle]] body, z, y, track", "at's y and z are the axle's height and place; the rows are named axle1, axle2 ...");
            if !a["brake_torque"].is_null() { r.add("dropped", "[[axle]] brake_torque", "", "format 2 brakes the wheels through the drive's brake, not per axle"); }
            for k in ["radius", "width", "rim_radius"] { if !a[k].is_null() { r.add("dropped", &format!("[[axle]] {}", k), "", "format 2 has one tyre size for every wheel ([wheels]); this axle's own size is lost"); } }
            if !a["mesh"].is_null() { r.add("dropped", "[[axle]] mesh", "", "format 2 draws wheel models through a rig file"); }
            if a["steer_deg"].as_f64().unwrap_or(0.0) > 0.0 { r.add("dropped", "[[axle]] steer_deg", "", "format 2 wheels do not steer except on a road drive's first axle or by an articulation"); }
        }
        let alike = |i: usize, j: usize| outs[i]["y"] == outs[j]["y"] && outs[i]["track"] == outs[j]["track"] && outs[i]["body"] == outs[j]["body"];
        if outs.len() == 4 && alike(0, 1) && alike(2, 3) {
            let n = |i: usize| outs[i]["name"].as_str().unwrap_or("").to_string();
            let bogies = json!([{"name": "bogie1", "axles": [n(0), n(1)], "pitch_max_deg": 20, "rate": 0.6}, {"name": "bogie2", "axles": [n(2), n(3)], "pitch_max_deg": 20, "rate": 0.6}]);
            it.insert("bogie".into(), bogies);
            r.add("added", "", "[[bogie]] ×2", "format 2 stands a wheeled machine on exactly two axle lines, so the four axles are paired into two walking-beam bogies (front pair, rear pair). Format 1 had rigid axles: the beams rock up to 20 degrees; check them");
        } else if outs.len() != 2 { r.add("changed", "[[axle]] ×N", "[[axle]]", &format!("format 2 stands a wheeled machine on exactly two axle lines (an axle that is no bogie's is one, a bogie is one, a bogie holds two alike axles); this has {} axles that cannot be paired into two such bogies, so the checker will refuse it: this machine needs another layout", outs.len())); }
        r.add("changed", "[tyres] freq", "[[axle]] mount = \"tyre\"", "format 1's wheel gave only through the tyre; the axles are tyre-mounted with tyre_freq, so their struts are not used");
        it.insert("axle".into(), Value::Array(outs));
    } else if !axles.is_empty() || f1["tyres"].is_object() { r.add("dropped", "[[axle]] / [tyres] without the other", "", "format 1 needs both"); }

    // ---- joints and their rams: a ram becomes a ram row, a pump and a control reading
    let mut joints = vec![]; let mut rams = vec![]; let mut need_pump = false;
    for j in arr(f1, "joint") {
        let mut o = Map::new();
        copy(j, &mut o, &["name", "kind", "parent", "child", "at", "axis", "min_deg", "max_deg", "min", "max"]);
        if j["at"].is_null() {
            let com = arr(f1, "body").iter().find(|b| b["name"] == j["child"]).map(|b| b["center_of_mass"].clone()).unwrap_or(json!([0, 0, 0]));
            o.insert("at".into(), com); r.add("added", "", "[[joint]] at (a slider)", "format 1 sliders have no position; format 2 wants one on every joint: the child body's centre of mass is used, which does not change how it slides");
        }
        joints.push(Value::Object(o)); r.add("converted", "[[joint]]", "[[joint]]", "name, kind, parent, child, at, axis and the stops are the same");
        let Some(ram) = j["ram"].as_object() else { continue };
        let jn = j["name"].as_str().unwrap_or("");
        let hinge = j["kind"] == "hinge";
        let lever = ram.get("lever").and_then(|l| l.as_str()).unwrap_or("");
        let mut rm = Map::new();
        let ram_name = uniq(&mut used, &format!("{}_ram", jn)); rm.insert("name".into(), json!(ram_name.clone())); rm.insert("joint".into(), json!(jn));
        let (rate_from, rate_to, force_from) = if hinge { ("rate_deg", "rate_deg", "torque") } else { ("rate", "rate", "force") };
        if let Some(v) = ram.get(rate_from) { rm.insert(rate_to.into(), v.clone()); r.add("converted", &format!("[joint.ram] {}", rate_from), &format!("[[ram]] {}", rate_to), ""); }
        if let Some(v) = ram.get(force_from) { rm.insert("relief".into(), v.clone()); r.add("converted", &format!("[joint.ram] {}", force_from), "[[ram]] relief", "where the relief valve opens and the ram stalls"); }
        if ram.get("damping").is_some() { r.add("dropped", "[joint.ram] damping", "", "format 2 rams have no damping key"); }
        match lever {
            "script" => { r.add("changed", "[joint.ram] lever = \"script\"", "[[ram]] (no ask)", &format!("the ram '{}' is moved by your script; format 2 scripts reach it as machine.ram(\"{}\") (it was the joint's name in format 1)", ram_name, ram_name)); rams.push(Value::Object(rm)); }
            "steer" | "attachment" => { r.add("dropped", &format!("[joint.ram] lever = \"{}\"", lever), "", &format!("the ram on '{}' was worked by the {}; format 2 has {}", jn, if lever == "steer" { "seat's steer (an articulated machine)" } else { "carrying loader's Attachment lever" }, if lever == "steer" { "articulation joints with their own steer row: rebuild this joint as one" } else { "no attachments or mounts" })); }
            l => match sig(l) {
                Some(s) if engine_made => { rm.insert("ask".into(), json!(s)); rm.insert("pump".into(), json!(n_pump.clone())); need_pump = true; rams.push(Value::Object(rm)); r.add("converted", "[joint.ram] lever", "[[ram]] ask", &format!("'{}' becomes the signal {}.value", l, l)); }
                Some(_) => { r.add("dropped", "[joint.ram]", "", &format!("the ram on '{}' needs a pump and an engine, and this item has no seat to give it one", jn)); }
                None => { r.add("dropped", "[joint.ram] lever", "", &format!("the ram on '{}' names '{}', which is not a control of this item (format 1 meant another machine's lever, such as a tow truck's rear hydraulics)", jn, l)); }
            },
        }
    }
    if !joints.is_empty() { it.insert("joint".into(), Value::Array(joints)); }
    if need_pump { it.insert("pump".into(), json!([{"name": n_pump.clone(), "engine": n_engine.clone()}])); r.add("added", "", "[[pump]]", "format 2 rams are worked through a pump that the engine turns"); }
    if !rams.is_empty() { it.insert("ram".into(), Value::Array(rams)); }

    // ---- the hitch: a drawbar pin, coupled by a press control
    if f1["hitch"].is_object() && has_seat {
        let h = &f1["hitch"];
        let couple = if let Some(c) = ctl_ids.iter().find(|c| c.as_str() == "attach") { format!("{}.value", c) } else {
            extra_controls.push(json!({"name": "attach", "kind": "press", "label": "Attach"}));
            r.add("added", "", "[[control]] attach (press)", "format 2's hitch couples on a control press; format 1 used the game's Attachment key. Give it a key in the Controls window");
            "attach.value".into()
        };
        let brake = drive_brake_out.clone().map(|b| json!(b)).unwrap_or(json!(0));
        it.insert("hitch".into(), json!([{"name": n_hitch.clone(), "body": h["body"].clone(), "at": h["at"].clone(), "couple": couple, "brake": brake}]));
        r.add("converted", "[hitch] body, at", "[[hitch]] body, at", "the pin");
        r.add("added", "", "[[hitch]] couple, brake", "the signals that couple the trailer and brake it");
    } else if !f1["hitch"].is_null() { r.add("dropped", "[hitch]", "", "needs a seat"); }

    // ---- the rest that carries over
    let mut rec = vec![];
    for p in arr(f1, "recovery") { let mut o = Map::new(); copy(p, &mut o, &["body", "side", "at", "face"]); rec.push(Value::Object(o)); r.add("converted", "[[recovery]]", "[[recovery]]", "body, side, at and face are the same"); }
    if !rec.is_empty() { it.insert("recovery".into(), Value::Array(rec)); }
    if let Some(f) = f1["mesh"]["file"].as_str() {
        let mut m = Map::new(); m.insert("file".into(), json!(f));
        if let Some(p) = f1["paint"].as_object() { m.insert("paint".into(), Value::Object(p.clone())); r.add("converted", "[paint]", "[model] paint", "the colour of each paint area"); }
        it.insert("model".into(), Value::Object(m)); r.add("converted", "[mesh] file", "[model] file", "");
        r.add("changed", "[mesh]", "[model]", "check the model's facing in the viewport: format 2 reads its axes from [model] axes");
    } else if f1["paint"].is_object() { r.add("dropped", "[paint]", "", "paint colours belong to a model, and this item has none"); }
    let mut sc = Map::new();
    if let Some(f) = f1["script"]["file"].as_str() { sc.insert("step".into(), json!(f)); r.add("converted", "[script] file", "[scripts] step", "the Luau is the format 1 script as it was: its calls may differ in format 2, so read it through"); }
    if let Some(f) = f1["render"]["file"].as_str() { sc.insert("render".into(), json!(f)); r.add("converted", "[render] file", "[scripts] render", "the Luau is the format 1 script as it was: it plays sounds by name, and those rows are not converted (see sounds)"); }
    if !sc.is_empty() { it.insert("scripts".into(), Value::Object(sc)); }

    // ---- no counterpart
    for (t, why) in [
        ("mount", "format 2 has no mounts: a trailer is part of its tractor's item (as the articulated hauler's is), and a loader attachment cannot be made"),
        ("bucket", "format 2 has no bucket load space"),
        ("intake", "format 2 has no intakes"),
        ("outlet", "format 2 has no outlets"),
        ("cylinder", "format 2 draws cylinders from a rig file whose rows name pins and axes, not a barrel and a rod: rebuild them there"),
        ("link", "format 2's rig file has no link bar: it was drawing only"),
        ("rocker", "format 2's rig file has no rocker: it was drawing only"),
    ] { for _ in arr(f1, t) { r.add("dropped", &format!("[[{}]]", t), "", why); } }
    for s in arr(f1, "sound") { r.add("dropped", "[[sound]]", "", &format!("'{}' ({}) was played by the render script; format 2 plays sounds through voice rows (engine, tracks, horn ...). The WAV stays in the folder: assign it to a voice", s["name"].as_str().unwrap_or("?"), s["file"].as_str().unwrap_or("?"))); }
    if !f1["tracks"].is_object() && f1["drive"].is_object() && !has_seat { /* already noted */ }

    let mut all_controls = controls; all_controls.extend(extra_controls);
    if !all_controls.is_empty() { it.insert("control".into(), Value::Array(all_controls)); }
    (Value::Object(it), r)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn load(p: &str) -> Option<Value> { let t = std::fs::read_to_string(p).ok()?; Some(serde_json::to_value(t.parse::<toml::Value>().ok()?).unwrap()) }
    const EX: &str = "../../Ref/official/examples";
    fn status(r: &Report, st: &str) -> usize { r.0.iter().filter(|e| e.status == st).map(|e| e.count as usize).sum() }
    fn has(r: &Report, st: &str, from: &str) -> bool { r.0.iter().any(|e| e.status == st && e.from.contains(from)) }

    #[test] fn a_plain_object_converts_whole() {
        let Some(f1) = load(&format!("{}/skid_pallet/skid_pallet.toml", EX)) else { return };
        let (it, r) = convert_item(&f1, "staging2");
        assert_eq!(it["body"][0]["shape"].as_array().unwrap().len(), 3);
        assert!(it["body"][0]["shape"][0]["box"].is_array(), "half became box");
        assert_eq!(status(&r, "dropped"), 0, "{:?}", r.0);
        assert_eq!(it["recovery"].as_array().unwrap().len(), 2);
    }
    #[test] fn the_camera_becomes_the_seats_chase_keys_on_staging2_only() {
        let Some(f1) = load(&format!("{}/helicopter/helicopter.toml", EX)) else { return };
        let (it, r) = convert_item(&f1, "staging2");
        assert!(it["seat"][0]["chase_distance_scale"].is_number() || it["seat"][0]["chase_set"].is_string(), "{:?}", it["seat"]);
        assert!(has(&r, "converted", "[camera]"));
        let (it2, r2) = convert_item(&f1, "stable");
        assert!(it2["seat"][0].get("chase_set").is_none() && it2["seat"][0].get("chase_distance_scale").is_none());
        assert!(has(&r2, "dropped", "[camera]"));
    }
    #[test] fn a_tracked_machine_gets_a_track_pair_a_drive_an_engine_and_a_travel_mix() {
        let Some(f1) = load(&format!("{}/skid_steer/skid_steer.toml", EX)) else { return };
        let (it, r) = convert_item(&f1, "staging2");
        assert!(it["track_pair"][0]["stations"].is_number());
        assert!(it["hydrostatic_drive"][0]["left"].is_string() && it["engine"][0]["power"].is_number());
        assert!(r.0.iter().any(|e| e.status == "added" && e.to.contains("[[engine]]")));
        assert!(has(&r, "dropped", "[[bucket]]") && has(&r, "dropped", "[[sound]]"));
        assert!(it["hitch"][0]["couple"].is_string(), "{:?}", it["hitch"]);
    }
    #[test] fn rams_are_worked_through_a_pump() {
        let Some(f1) = load(&format!("{}/skid_steer/skid_steer.toml", EX)) else { return };
        let (it, _) = convert_item(&f1, "staging2");
        let rams = it["ram"].as_array().unwrap();
        assert!(!rams.is_empty()); for ram in rams { assert_eq!(ram["pump"], "pump"); assert!(ram["ask"].as_str().unwrap().ends_with(".value")); }
        assert_eq!(it["pump"][0]["engine"], "engine");
    }
    #[test] fn a_trailers_mount_and_tow_levers_cannot_be_converted() {
        let Some(f1) = load(&format!("{}/tip_trailer/tip_trailer.toml", EX)) else { return };
        let (it, r) = convert_item(&f1, "staging2");
        assert!(has(&r, "dropped", "[[mount]]"));
        assert!(it.get("ram").is_none(), "a ram worked by a tow truck has nothing to read here");
        assert!(it["wheels"]["tyre_freq"].is_number() && it["axle"][0]["mount"] == "tyre");
    }
    #[test] fn every_format_1_mod_converts_without_losing_the_count_of_what_it_had() {
        let mut n = 0;
        for d in ["backhoe", "flat_trailer", "helicopter", "skid_pallet", "skid_steer", "snow_blower", "tip_trailer"] {
            let Some(f1) = load(&format!("{}/{}/{}.toml", EX, d, d)) else { continue }; n += 1;
            let (it, r) = convert_item(&f1, "staging2");
            assert_eq!(it["body"].as_array().unwrap().len(), f1["body"].as_array().unwrap().len(), "{}", d);
            assert_eq!(it["joint"].as_array().map(|a| a.len()).unwrap_or(0), f1["joint"].as_array().map(|a| a.len()).unwrap_or(0), "{}", d);
            let boxes: usize = f1["body"].as_array().unwrap().iter().map(|b| b["box"].as_array().map(|a| a.len()).unwrap_or(0)).sum();
            let shapes: usize = it["body"].as_array().unwrap().iter().map(|b| b["shape"].as_array().unwrap().len()).sum();
            assert_eq!(boxes, shapes, "{}: every box is a shape", d);
            assert!(!r.0.is_empty());
        }
        let _ = n;
    }
    #[test] fn sliders_get_a_position_and_four_like_axles_become_two_bogies() {
        let Some(f1) = load(&format!("{}/flat_trailer/flat_trailer.toml", EX)) else { return };
        let (it, r) = convert_item(&f1, "staging2");
        assert!(it["joint"][0]["at"].is_array(), "{:?}", it["joint"]);
        assert!(r.0.iter().any(|e| e.status == "added" && e.to.contains("(a slider)")));
        let mut f4 = f1.clone(); let a0 = f4["axle"][0].clone(); f4["axle"] = serde_json::json!([a0.clone(), a0.clone(), a0.clone(), a0]);
        let (it4, r4) = convert_item(&f4, "staging2");
        assert_eq!(it4["bogie"].as_array().unwrap().len(), 2, "{:?}", it4["bogie"]); assert!(r4.0.iter().any(|e| e.to.contains("[[bogie]]")));
        let mut odd = f4.clone(); odd["axle"][0]["track"] = serde_json::json!(9.0);
        let (it5, r5) = convert_item(&odd, "staging2"); assert!(it5.get("bogie").is_none()); assert!(r5.0.iter().any(|e| e.note.contains("cannot be paired")));
    }
    /// the converted item goes through the same checker as any format 2 item
    fn check_converted(dir: &str, branch: &str) -> Option<Vec<String>> {
        use std::collections::HashMap;
        let d = std::path::Path::new(dir); let mt = load(&d.join("mod.toml").to_string_lossy())?;
        let id = mt["item"][0]["id"].as_str()?.to_string(); let f1 = load(&d.join(mt["item"][0]["file"].as_str()?).to_string_lossy())?;
        let (it, _) = convert_item(&f1, branch);
        let schema: Value = serde_json::from_str(include_str!("../schema.json")).unwrap(); let files = HashMap::new();
        let ctx = crate::check::Ctx { schema: &schema, parts: vec![], areas: None, mod_dir: Some(d), files: &files, branch };
        let mut m2 = mt.clone(); m2["format"] = json!(2);
        Some(crate::check::check(&it, &m2, &id, &ctx).iter().filter(|f| f["level"] == "error").map(|f| f["msg"].as_str().unwrap().to_string()).collect())
    }
    #[test] fn these_format_1_examples_convert_to_items_the_format_2_checker_accepts() {
        for d in ["skid_pallet", "skid_steer", "tip_trailer", "flat_trailer", "backhoe", "snow_blower"] {
            let Some(e) = check_converted(&format!("{}/{}", EX, d), "staging2") else { continue };
            assert!(e.is_empty(), "{}: {:?}", d, e);
        }
    }
    #[test] fn what_cannot_be_converted_is_reported_not_hidden() {
        // a seat with no drive and no tracks or wheels: format 2 has no such machine, and the checker says so after the report said it
        if let Some(e) = check_converted(&format!("{}/helicopter", EX), "staging2") { assert!(e.iter().any(|x| x.contains("a seat drives its tracks or its wheels")), "{:?}", e); }
        let Some(f1) = load(&format!("{}/helicopter/helicopter.toml", EX)) else { return };
        let (_, r) = convert_item(&f1, "staging2"); assert!(r.0.iter().any(|e| e.status == "changed" && e.from.contains("no tracks or driven axles")));
    }
    #[test] fn report_json_counts() {
        let Some(f1) = load(&format!("{}/skid_pallet/skid_pallet.toml", EX)) else { return };
        let (_, r) = convert_item(&f1, "staging2"); let j = r.to_json();
        assert_eq!(j["from"], 1); assert!(j["counts"]["converted"].as_u64().unwrap() > 0); assert!(j["entries"].as_array().unwrap().iter().all(|e| e["status"].is_string()));
        let _ = status(&r, "converted");
    }
}
