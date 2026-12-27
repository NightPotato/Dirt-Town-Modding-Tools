//! The running gear's rows as the developers' README (build c0b48cb517ec) words them: `[[wheel]]`, `[[frame]]`, `[[track]]` and the drivetrain
//! `[[motor]]`, `[[gear]]`, `[[diff]]`, `[[clutch]]`, `[[brake]]` joining the engine to the wheels and tracks by named shafts. `resolve` reads each
//! row's `like`; `problems` gives what the game refuses. The view draws the rows with `wheels`, `frames` and `tracks` (in the item's frame at rest).
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// The tables whose rows take a `like`.
pub const KINDS: &[&str] = &["wheel", "frame", "track", "motor", "gear", "diff", "clutch", "brake"];
/// The tables of the older running gear, which a `[[wheel]]` never stands beside.
pub const OLDER: &[&str] = &["wheels", "axle", "bogie", "track_pair", "hydrostatic_drive", "wheel_drive", "road_drive", "tow_eye"];

fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] { v[k].as_array().map(|a| a.as_slice()).unwrap_or(&[]) }
fn name(v: &Value) -> &str { v["name"].as_str().unwrap_or("") }
fn text<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }

/// The keys a row's own statement drops from what it copies: a wheel's `strut` or `tyre` the other, a frame's `turn` or `slide` the other, its `free` a copied
/// `ask` and `rate` and its own `ask` a copied `free`, a gear's `ratio` or `ratios` the other.
fn drops(table: &str, own: &Value) -> Vec<&'static str> {
    let has = |k: &str| own.get(k).is_some();
    let mut d = vec![];
    match table {
        "wheel" => { if has("strut") { d.push("tyre"); } if has("tyre") { d.push("strut"); } }
        "frame" => { if has("turn") { d.push("slide"); } if has("slide") { d.push("turn"); } if has("free") { d.push("ask"); d.push("rate"); } if has("ask") { d.push("free"); } }
        "gear" => { if has("ratio") { d.push("ratios"); } if has("ratios") { d.push("ratio"); } }
        _ => {}
    }
    d
}

/// The item with every `like` read: a row is the earlier row it names with its own keys over it (a table whole), its `name` its own, the `like` itself gone.
/// Also what is wrong with a `like`: it names an earlier row of its own kind.
pub fn resolve(item: &Value) -> (Value, Vec<String>) {
    let mut out = item.clone();
    let mut errs = vec![];
    for t in KINDS {
        let Some(rows) = item[*t].as_array() else { continue };
        let mut done: Vec<Value> = vec![];
        for (i, r) in rows.iter().enumerate() {
            let mut row = r.clone();
            if let Some(l) = r["like"].as_str() {
                match rows[..i].iter().position(|x| name(x) == l) {
                    Some(p) => {
                        let mut merged = done[p].clone();
                        if let Some(m) = merged.as_object_mut() { for k in drops(t, r) { m.remove(k); } m.remove("name"); m.remove("like"); }
                        if let (Some(m), Some(own)) = (merged.as_object_mut(), r.as_object()) { for (k, v) in own { if k != "like" { m.insert(k.clone(), v.clone()); } } }
                        row = merged;
                    }
                    None => { errs.push(format!("[[{}]] '{}' like = '{}' names no earlier [[{}]]", t, name(r), l, t)); if let Some(m) = row.as_object_mut() { m.remove("like"); } }
                }
            }
            done.push(row);
        }
        out[*t] = Value::Array(done);
    }
    (out, errs)
}

fn v3(v: &Value) -> Option<[f64; 3]> { let a = v.as_array()?; if a.len() != 3 { return None; } Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?]) }
fn nums(v: &Value) -> Vec<f64> { v.as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default() }

/// Where each frame's chain ends: the name of the body (or None for a chain that never reaches one), for every frame.
/// The body each `[[wheel]]` row rides, in the rows' order: its `on` when that is a body, else the body its frame chain ends on. These are the item's hubs on the
/// running gear's rows, numbered as the rig file's `[[road_wheel]] wheel` and `wheels` count them.
pub fn wheel_bodies(item: &Value) -> Vec<Option<String>> {
    let bodies: HashSet<&str> = arr(item, "body").iter().map(name).collect();
    let fb = frame_bodies(item);
    arr(item, "wheel").iter().map(|w| { let on = text(w, "on"); if bodies.contains(on) { Some(on.to_string()) } else { fb.get(on).cloned().flatten() } }).collect()
}

pub fn frame_bodies(item: &Value) -> HashMap<String, Option<String>> {
    let bodies: HashSet<&str> = arr(item, "body").iter().map(name).collect();
    let frames: Vec<&Value> = arr(item, "frame").iter().collect();
    let mut out = HashMap::new();
    for f in &frames {
        let (mut cur, mut hops) = (text(f, "parent").to_string(), 0);
        let found = loop {
            if bodies.contains(cur.as_str()) { break Some(cur.clone()); }
            match frames.iter().find(|x| name(x) == cur) { Some(p) if hops < 70 => { cur = text(p, "parent").to_string(); hops += 1; } _ => break None }
        };
        out.insert(name(f).to_string(), found);
    }
    out
}

/// A wheel's and a frame's mount, in the item's frame: where the wheel stands (hub or strut top).
pub fn wheel_at(w: &Value) -> Option<[f64; 3]> { v3(&w["at"]) }

/// What the game refuses of the running gear, as (table, message). `item` has its `like`s read (`resolve`).
pub fn problems(item: &Value) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    let mut e = |t: &str, m: String| out.push((t.to_string(), m));
    let (wheels, frames, tracks) = (arr(item, "wheel"), arr(item, "frame"), arr(item, "track"));
    let (motors, gears, diffs, clutches, brakes) = (arr(item, "motor"), arr(item, "gear"), arr(item, "diff"), arr(item, "clutch"), arr(item, "brake"));
    let drivetrain = motors.len() + gears.len() + diffs.len() + clutches.len() + brakes.len();
    // the two kinds of running gear
    if !wheels.is_empty() {
        for t in OLDER { if !item[*t].is_null() { e("wheel", format!("[[wheel]] beside [{}]: an item stands on [[wheel]] rows or on the older rows, [wheels], [[axle]], [[bogie]], [[track_pair]], their drives and [tow_eye], not both", if *t == "wheels" || *t == "tow_eye" { t.to_string() } else { format!("[{}]", t) })); break; } }
    } else {
        if !frames.is_empty() { e("frame", "[[frame]] on an item with no [[wheel]]: a frame carries wheels".into()); }
        if !tracks.is_empty() { e("track", "[[track]] on an item with no [[wheel]]: a track runs over wheels".into()); }
        if drivetrain > 0 { e("motor", "a drivetrain row ([[motor]], [[gear]], [[diff]], [[clutch]], [[brake]]) on an item with no [[wheel]]: it drives wheels and tracks".into()); }
        if !arr(item, "exciter").is_empty() { e("exciter", "[[exciter]] on an item with no [[wheel]]: it vibrates a wheel's drum".into()); }
        return out;
    }
    let bodies: Vec<&Value> = arr(item, "body").iter().collect();
    let body_names: HashSet<&str> = bodies.iter().map(|b| name(b)).collect();
    let fb = frame_bodies(item);

    // ---- wheels
    let wheel_names: HashSet<&str> = wheels.iter().map(name).collect();
    if wheels.len() > 32 { e("wheel", format!("{} wheels: a machine has at most 32, every track's stations among them", wheels.len())); }
    for (i, w) in wheels.iter().enumerate() {
        let n = name(w);
        let on = text(w, "on");
        if on.is_empty() { /* the schema says it is required */ }
        else if let Some(b) = bodies.iter().find(|b| name(b) == on) {
            if b.get("cut").is_some() { e("wheel", format!("[[wheel]] '{}' is on body '{}', which cuts: a wheel's body neither cuts nor bears", n, on)); }
            if b["posed"] == true || b.get("shape").is_none() && b.get("mass").is_none() { e("wheel", format!("[[wheel]] '{}' is on '{}', a posed part: a wheel stands on a body or on a frame", n, on)); }
        } else if frames.iter().any(|f| name(f) == on) {
            if fb.get(on).map_or(true, |x| x.is_none()) { e("wheel", format!("[[wheel]] '{}' is on frame '{}', whose parents end on no body", n, on)); }
        } else { e("wheel", format!("[[wheel]] '{}' on = '{}' names no body or [[frame]]", n, on)); }
        let (s, ty) = (w.get("strut"), w.get("tyre"));
        match (s.is_some(), ty.is_some()) {
            (false, false) => e("wheel", format!("[[wheel]] '{}' has neither a strut nor a tyre: it states one", n)),
            (true, true) => e("wheel", format!("[[wheel]] '{}' has both a strut and a tyre: it states one", n)),
            _ => {}
        }
        if let Some(s) = s {
            let tr = nums(&s["travel"]);
            if s.get("travel").is_some() && (tr.len() != 2 || tr.iter().any(|x| !(0.0..=2.0).contains(x)) || tr[0] > tr[1]) { e("wheel", format!("[[wheel]] '{}' strut travel is [min, max], 0 to 2 m each, the min not over the max", n)); }
            for (k, lo, hi) in [("freq", 0.1, 20.0), ("damping", 0.0, 5.0)] { if let Some(x) = s[k].as_f64() { if !(lo..=hi).contains(&x) { e("wheel", format!("[[wheel]] '{}' strut {} = {} is outside {}..{}", n, k, x, lo, hi)); } } }
            check_keys(&mut e, "wheel", n, "strut", s, &["travel", "freq", "damping"]);
        }
        if let Some(t) = ty {
            let radius = w["radius"].as_f64().unwrap_or(0.0);
            for (k, lo, hi) in [("freq", 0.1, 20.0), ("damping", 0.0, 5.0), ("rim_radius", 0.01, 3.0)] { if let Some(x) = t[k].as_f64() { if !(lo..=hi).contains(&x) { e("wheel", format!("[[wheel]] '{}' tyre {} = {} is outside {}..{}", n, k, x, lo, hi)); } } }
            if let Some(rr) = t["rim_radius"].as_f64() { if rr >= radius && radius > 0.0 { e("wheel", format!("[[wheel]] '{}' tyre rim_radius = {} is not under its radius {}", n, rr, radius)); } }
            else if radius <= 0.3 && radius > 0.0 { e("wheel", format!("[[wheel]] '{}' has a tyre of radius {} (0.3 m or less) and no rim_radius: it states one", n, radius)); }
            check_keys(&mut e, "wheel", n, "tyre", t, &["freq", "damping", "rim_radius"]);
        }
        let _ = i;
    }
    // ---- frames
    let mut slots = 0;
    for (i, f) in frames.iter().enumerate() {
        let n = name(f);
        if body_names.contains(n) { e("frame", format!("[[frame]] '{}' is named as a body: no body, unit row or other frame has its name", n)); }
        let p = text(f, "parent");
        if !p.is_empty() && !body_names.contains(p) && !frames[..i].iter().any(|x| name(x) == p) { e("frame", format!("[[frame]] '{}' parent = '{}' names no body or earlier [[frame]]", n, p)); }
        let (turn, slide, free) = (f.get("turn"), f.get("slide"), f.get("free"));
        if turn.is_some() && slide.is_some() { e("frame", format!("[[frame]] '{}' has both turn and slide: one motion a frame; two motions are two frames", n)); }
        if let Some(t) = turn {
            let ax = nums(&t["axis"]);
            if ax.len() != 3 || ax.iter().all(|x| *x == 0.0) { e("frame", format!("[[frame]] '{}' turn axis is [x, y, z], not all zero", n)); }
            let (lo, hi) = (t["min_deg"].as_f64(), t["max_deg"].as_f64());
            match (lo, hi) { (Some(l), Some(h)) => { if !(-180.0..=0.0).contains(&l) || !(0.0..=180.0).contains(&h) || l == h { e("frame", format!("[[frame]] '{}' turn needs min_deg -180 to 0 and max_deg 0 to 180, the two not equal", n)); } } _ => e("frame", format!("[[frame]] '{}' turn needs axis, min_deg and max_deg", n)) }
            check_keys(&mut e, "frame", n, "turn", t, &["axis", "min_deg", "max_deg"]);
        }
        if let Some(t) = slide {
            let ax = nums(&t["axis"]);
            if ax.len() != 3 || ax.iter().all(|x| *x == 0.0) { e("frame", format!("[[frame]] '{}' slide axis is [x, y, z], not all zero", n)); }
            match (t["min"].as_f64(), t["max"].as_f64()) { (Some(l), Some(h)) => { if !(-2.0..=0.0).contains(&l) || !(0.0..=2.0).contains(&h) || l == h { e("frame", format!("[[frame]] '{}' slide needs min -2 to 0 m and max 0 to 2 m, the two not equal", n)); } } _ => e("frame", format!("[[frame]] '{}' slide needs axis, min and max", n)) }
            check_keys(&mut e, "frame", n, "slide", t, &["axis", "min", "max"]);
        }
        let moving = turn.is_some() || slide.is_some();
        if moving { slots += 1; }
        if !moving {
            for k in ["ask", "rate", "free"] { if f.get(k).is_some() { e("frame", format!("[[frame]] '{}' is fixed (no turn or slide) and states {}", n, k)); } }
        } else if let Some(fr) = free {
            if turn.is_none() { e("frame", format!("[[frame]] '{}' is free on a slide: a free frame turns; a free slide is not in the format", n)); }
            for k in ["ask", "rate"] { if f.get(k).is_some() { e("frame", format!("[[frame]] '{}' is free and states {}: a free frame is turned by its wheels' loads", n, k)); } }
            if let Some(x) = fr["rate"].as_f64() { if !(0.01..=10.0).contains(&x) { e("frame", format!("[[frame]] '{}' free rate = {} is outside 0.01..10", n, x)); } }
            if let Some(x) = fr["friction"].as_f64() { if !(0.0..=1.0).contains(&x) { e("frame", format!("[[frame]] '{}' free friction = {} is outside 0..1", n, x)); } }
            check_keys(&mut e, "frame", n, "free", fr, &["rate", "friction"]);
            // a free frame has a wheel under it, or a frame that carries one
            let carries = |fname: &str| -> bool { fn go(item: &Value, fname: &str, depth: u32) -> bool { if depth > 70 { return false; } arr(item, "wheel").iter().any(|w| text(w, "on") == fname) || arr(item, "frame").iter().any(|f| text(f, "parent") == fname && go(item, name(f), depth + 1)) } go(item, fname, 0) };
            if !carries(n) { e("frame", format!("[[frame]] '{}' is free with no [[wheel]] under it: a free frame turns by its wheels' loads", n)); }
        } else {
            if f.get("ask").is_none() { e("frame", format!("[[frame]] '{}' moves and states no ask (or free)", n)); }
            match f["rate"].as_f64() {
                None => e("frame", format!("[[frame]] '{}' states no rate: it goes to its ask at a rate", n)),
                Some(r) => { let (lo, hi, u) = if turn.is_some() { (1.0, 3600.0, "degrees a second") } else { (0.01, 10.0, "m/s") }; if !(lo..=hi).contains(&r) { e("frame", format!("[[frame]] '{}' rate = {} is outside {}..{} {}", n, r, lo, hi, u)); } }
            }
        }
    }
    let _ = slots;

    // ---- tracks
    let mut in_path: HashMap<&str, &str> = HashMap::new();
    for t in tracks {
        let tn = name(t);
        let path: Vec<&str> = t["path"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        if path.len() < 2 { e("track", format!("[[track]] '{}' path has {} wheels: 2 or more", tn, path.len())); }
        for w in &path {
            match wheels.iter().find(|x| name(x) == *w) {
                None => e("track", format!("[[track]] '{}' path names '{}', no [[wheel]]", tn, w)),
                Some(wh) => {
                    if wh.get("strut").is_none() && wh.get("tyre").is_some() { e("track", format!("[[track]] '{}' path names '{}', on a tyre mount: a track's station is a strut", tn, w)); }
                    if let Some(other) = in_path.insert(w, tn) { if other != tn { e("track", format!("[[wheel]] '{}' is in the paths of [[track]] '{}' and '{}': each wheel is in one path at most", w, other, tn)); } else { e("track", format!("[[track]] '{}' path names '{}' twice", tn, w)); } }
                }
            }
        }
        // the grounded wheels (not raised: a sprocket or an idler) share one radius, and a track has two or more of them; a station stands at its strut top less the radius
        let low = |w: &Value| w["at"][1].as_f64().unwrap_or(0.0) - w["radius"].as_f64().unwrap_or(0.0) - w["strut"]["travel"][1].as_f64().unwrap_or(0.35) * 0.0;
        let ws: Vec<&Value> = path.iter().filter_map(|n| wheels.iter().find(|x| name(x) == *n)).collect();
        if let Some(floor) = ws.iter().map(|w| low(w)).fold(None, |a: Option<f64>, x| Some(a.map_or(x, |a| a.min(x)))) {
            let grounded: Vec<&&Value> = ws.iter().filter(|w| low(w) - floor <= 0.02).collect();
            if grounded.len() < 2 && ws.len() >= 2 { e("track", format!("[[track]] '{}' has {} grounded wheel: a track has two or more standing on the belt (the others are raised)", tn, grounded.len())); }
            let r0 = grounded.first().and_then(|w| w["radius"].as_f64());
            if let Some(r0) = r0 { if grounded.iter().any(|w| (w["radius"].as_f64().unwrap_or(r0) - r0).abs() > 1e-6) { e("track", format!("[[track]] '{}' has grounded wheels of different radius: the wheels standing on the belt have one radius", tn)); } }
        }
    }

    // ---- the drivetrain: shafts
    // ---- drums (a roller's steel drum on a wheel) and the exciters that vibrate them (the drum roller drop)
    let f64_ = |v: &Value| v.as_f64().unwrap_or(0.0);
    for w in wheels.iter() {
        let Some(d) = w.get("drum").filter(|d| !d.is_null()) else { continue };
        let wn = name(w);
        if !d.is_object() { e("wheel", format!("[[wheel]] '{}' drum is {{ berm, beside }}, both optional", wn)); continue; }
        if let Some(b) = d.get("berm") { if !b.as_f64().map_or(false, |x| (0.0..=1.0).contains(&x)) { e("wheel", format!("[[wheel]] '{}' drum berm is 0 to 1", wn)); } }
        for k in d.as_object().unwrap().keys() { if k != "berm" && k != "beside" { e("wheel", format!("[[wheel]] '{}' drum has berm and beside, not {}", wn, k)); } }
        if w.get("strut").is_none() { e("wheel", format!("[[wheel]] '{}' has a drum: a drum stands on a strut, never on a tyre", wn)); }
        if let Some(t) = in_path.get(wn) { e("wheel", format!("[[wheel]] '{}' has a drum and is in [[track]] '{}' path: a drum is in no track", wn, t)); }
        if let Some(bn) = d["beside"].as_str() {
            match wheels.iter().find(|x| name(x) == bn) {
                None => e("wheel", format!("[[wheel]] '{}' drum beside = '{}' names no [[wheel]]", wn, bn)),
                Some(o) if bn == wn => { let _ = o; e("wheel", format!("[[wheel]] '{}' drum beside names itself", wn)); }
                Some(o) => {
                    if o["drum"]["beside"].as_str() != Some(wn) { e("wheel", format!("[[wheel]] '{}' drum beside = '{}', whose own beside is not '{}': a drum's two halves name each other (one copied by like states its own drum)", wn, bn, wn)); }
                    if o["on"] != w["on"] { e("wheel", format!("[[wheel]] '{}' and its drum's other half '{}' are on different carriers: the two halves have one on", wn, bn)); }
                    if (f64_(&o["radius"]) - f64_(&w["radius"])).abs() > 1e-6 { e("wheel", format!("[[wheel]] '{}' and '{}' have different radii: a drum's two halves have one radius", wn, bn)); }
                    let (a, b2) = (&w["at"], &o["at"]);
                    if (f64_(&a[1]) - f64_(&b2[1])).abs() > 0.001 || (f64_(&a[2]) - f64_(&b2[2])).abs() > 0.001 { e("wheel", format!("[[wheel]] '{}' and '{}': a drum's halves stand side by side, their at differing along x alone (y and z within 0.001 m)", wn, bn)); }
                    else {
                        let gap = (f64_(&a[0]) - f64_(&b2[0])).abs();
                        let want = (w["width"].as_f64().unwrap_or(0.5) + o["width"].as_f64().unwrap_or(0.5)) / 2.0;
                        if (gap - want).abs() > 0.01 { e("wheel", format!("[[wheel]] '{}' and '{}': a drum's halves meet face to face, their at {:.3} m apart where half their widths make {:.3} (within 0.01 m)", wn, bn, gap, want)); }
                    }
                }
            }
        }
    }
    let exciters = arr(item, "exciter");
    if exciters.len() > 8 { e("exciter", format!("{} [[exciter]] rows: at most 8 an item", exciters.len())); }
    let mut excited: HashMap<String, String> = HashMap::new();
    for x in exciters.iter() {
        let xn = name(x).to_string();
        let on: Vec<&str> = x["on"].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).collect()).unwrap_or_default();
        if on.is_empty() || on.len() > 8 { e("exciter", format!("[[exciter]] '{}' on names 1 to 8 drums ({} given)", xn, on.len())); }
        for wn in on {
            match wheels.iter().find(|w| name(w) == wn) {
                None => e("exciter", format!("[[exciter]] '{}' on names '{}', no [[wheel]]", xn, wn)),
                Some(w) if w.get("drum").map_or(true, |d| d.is_null()) => e("exciter", format!("[[exciter]] '{}' on names '{}', a [[wheel]] with no drum: an exciter's wheel has a drum", xn, wn)),
                _ => {}
            }
            if let Some(other) = excited.insert(wn.to_string(), xn.clone()) { if other != xn { e("exciter", format!("[[wheel]] '{}' is in [[exciter]] '{}' and '{}': a drum is in one exciter at most", wn, other, xn)); } }
        }
    }

    let track_names: HashSet<&str> = tracks.iter().map(name).collect();
    let in_a_path: HashSet<&str> = in_path.keys().copied().collect();
    let leaf = |s: &str| wheel_names.contains(s) || track_names.contains(s);
    // [kind, name, ins, outs]
    struct Row<'a> { kind: &'static str, n: &'a str, ins: Vec<&'a str>, outs: Vec<&'a str>, ratios: Vec<f64> }
    let mut rows: Vec<Row> = vec![];
    for m in motors { rows.push(Row { kind: "motor", n: name(m), ins: vec![], outs: vec![text(m, "out")], ratios: vec![1.0] }); }
    for g in gears {
        let mut ratios = if g["ratios"].is_array() { nums(&g["ratios"]) } else { vec![g["ratio"].as_f64().unwrap_or(1.0)] };
        if ratios.is_empty() { ratios = vec![1.0]; }
        rows.push(Row { kind: "gear", n: name(g), ins: vec![text(g, "in")], outs: vec![text(g, "out")], ratios });
    }
    for d in diffs { rows.push(Row { kind: "diff", n: name(d), ins: vec![text(d, "in")], outs: d["out"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default(), ratios: vec![d["ratio"].as_f64().unwrap_or(1.0)] }); }
    for c in clutches { rows.push(Row { kind: "clutch", n: name(c), ins: vec![text(c, "in")], outs: vec![text(c, "out")], ratios: vec![1.0] }); }
    // motors: the engine, no governor, no revs
    for m in motors {
        let en = text(m, "engine");
        match arr(item, "engine").iter().find(|x| name(x) == en) {
            None => e("motor", format!("[[motor]] '{}' engine = '{}' names no [[engine]]", name(m), en)),
            Some(eng) => {
                if eng.get("governor").is_some() { e("motor", format!("[[motor]] '{}': engine '{}' has a governor: a motor's engine has none (its revs are the first motor's)", name(m), en)); }
                // `revs` beside a motor is allowed since the drum roller drop (d92831bb5c11): the engine then settles toward it instead of following the first motor
            }
        }
        if let Some(tc) = m.get("torque_curve") { let v = nums(tc); if v.len() != 3 || v.iter().any(|x| !(0.0..=2.0).contains(x)) { e("motor", format!("[[motor]] '{}' torque_curve is three numbers, 0 to 2: the share at idle, at its peak and at rated_rpm", name(m))); } }
    }
    for g in gears {
        let gn = name(g);
        match (g.get("ratio").is_some(), g.get("ratios").is_some()) {
            (false, false) => e("gear", format!("[[gear]] '{}' has neither ratio nor ratios: it states one", gn)),
            (true, true) => e("gear", format!("[[gear]] '{}' has both ratio and ratios: it states one", gn)),
            _ => {}
        }
        let ok = |r: f64| r.abs() >= 0.01 && r.abs() <= 100.0;
        if let Some(r) = g["ratio"].as_f64() { if !ok(r) { e("gear", format!("[[gear]] '{}' ratio = {} is outside 0.01..100 either way", gn, r)); } }
        if g.get("ratios").is_some() {
            let rs = nums(&g["ratios"]);
            if rs.is_empty() || rs.len() > 9 || rs.len() != g["ratios"].as_array().map_or(0, |a| a.len()) { e("gear", format!("[[gear]] '{}' ratios is 1 to 9 numbers", gn)); }
            if rs.iter().any(|r| !ok(*r)) { e("gear", format!("[[gear]] '{}' has a ratio outside 0.01..100 either way", gn)); }
            if g.get("select").is_none() && rs.iter().any(|r| *r < 0.0) { e("gear", format!("[[gear]] '{}' shifts itself (ratios with no select) and has a negative ratio: a box that shifts itself has every ratio forward", gn)); }
        }
        if g.get("select").is_some() && g.get("ratios").is_none() { e("gear", format!("[[gear]] '{}' has a select and no ratios: a select picks a ratio of ratios", gn)); }
        if g.get("select").is_some() || g.get("ratios").is_none() {
            for k in ["shift_up_frac", "shift_down_idle", "shift_hold_s"] { if g.get(k).is_some() { e("gear", format!("[[gear]] '{}' states {}, which only a box that shifts itself has (ratios and no select)", gn, k)); } }
        }
    }
    for d in diffs {
        let dn = name(d);
        let outs: Vec<&str> = d["out"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        if outs.len() != 2 { e("diff", format!("[[diff]] '{}' out is two shafts, [a, b]", dn)); } else if outs[0] == outs[1] { e("diff", format!("[[diff]] '{}' out names '{}' twice", dn, outs[0])); }
        if let Some(r) = d["ratio"].as_f64() { if r.abs() < 0.01 || r.abs() > 100.0 { e("diff", format!("[[diff]] '{}' ratio = {} is outside 0.01..100 either way", dn, r)); } }
    }
    for b in brakes {
        let on: Vec<&str> = b["on"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        if on.is_empty() || on.len() > 64 { e("brake", format!("[[brake]] '{}' on is 1 to 64 shafts", name(b))); }
    }
    // each shaft is one row's out at most; a wheel or a track is never an `in`; a wheel in a path is no shaft
    let mut made_by: HashMap<&str, &str> = HashMap::new();
    for r in &rows {
        for o in &r.outs {
            if o.is_empty() { continue; }
            if in_a_path.contains(o) { e(r.kind, format!("[[{}]] '{}' out = '{}', a wheel in a [[track]]'s path: it turns with its track, which is the shaft", r.kind, r.n, o)); }
            if let Some(prev) = made_by.insert(o, r.n) { e(r.kind, format!("[[{}]] '{}' out = '{}', which '{}' already turns: a shaft is one row's out at most", r.kind, r.n, o, prev)); }
        }
        for i in &r.ins {
            if i.is_empty() { continue; }
            if leaf(i) { e(r.kind, format!("[[{}]] '{}' in = '{}', a {}: a wheel is a leaf, which turns nothing; give the row a shaft of its own as its `in`", r.kind, r.n, i, if track_names.contains(i) { "[[track]]" } else { "[[wheel]]" })); }
            else if in_a_path.contains(i) { e(r.kind, format!("[[{}]] '{}' in = '{}', a wheel in a [[track]]'s path: it turns with its track, which is the shaft", r.kind, r.n, i)); }
        }
    }
    let all_ins: HashSet<&str> = rows.iter().flat_map(|r| r.ins.iter().copied()).collect();
    for r in &rows {
        for o in &r.outs { if !o.is_empty() && !leaf(o) && !all_ins.contains(o) && !in_a_path.contains(o) { e(r.kind, format!("[[{}]] '{}' out = '{}' turns nothing: a shaft ends in a [[wheel]] or a [[track]], or is the in of a row", r.kind, r.n, o)); } }
    }
    let known_shaft = |s: &str| leaf(s) || made_by.contains_key(s);
    for r in &rows { for i in &r.ins { if !i.is_empty() && !leaf(i) && !in_a_path.contains(i) && !made_by.contains_key(i) { e(r.kind, format!("[[{}]] '{}' in = '{}', which no row turns: name a motor's or a row's out", r.kind, r.n, i)); } } }
    for b in brakes {
        for s in b["on"].as_array().into_iter().flatten().filter_map(|x| x.as_str()) {
            if in_a_path.contains(s) { e("brake", format!("[[brake]] '{}' on = '{}', a wheel in a [[track]]'s path: it turns with its track, which is the shaft; name the track", name(b), s)); }
            else if !known_shaft(s) { e("brake", format!("[[brake]] '{}' on = '{}' names no shaft: a wheel, a track or a shaft a row turns", name(b), s)); }
        }
    }
    // no chain of rows comes back to a shaft above it; the ratios from a motor's or a brake's shaft down to each wheel or track multiply to within 10000 to 1 either way
    let by_in: HashMap<&str, Vec<&Row>> = { let mut m: HashMap<&str, Vec<&Row>> = HashMap::new(); for r in &rows { for i in &r.ins { m.entry(i).or_default().push(r); } } m };
    fn walk<'a>(shaft: &'a str, by_in: &HashMap<&'a str, Vec<&Row<'a>>>, lo: f64, hi: f64, seen: &mut Vec<&'a str>, cyc: &mut bool, span: &mut Vec<(f64, f64)>) {
        if seen.contains(&shaft) { *cyc = true; return; }
        seen.push(shaft);
        match by_in.get(shaft) {
            None => span.push((lo, hi)),
            Some(rs) => for r in rs {
                let abs: Vec<f64> = r.ratios.iter().map(|x| x.abs()).filter(|x| *x > 0.0).collect();
                let (rl, rh) = (abs.iter().cloned().fold(f64::INFINITY, f64::min), abs.iter().cloned().fold(0.0, f64::max));
                let (rl, rh) = if rl.is_finite() { (rl, rh) } else { (1.0, 1.0) };
                for o in &r.outs { walk(o, by_in, lo * rl, hi * rh, seen, cyc, span); }
            },
        }
        seen.pop();
    }
    let mut cycle = false;
    let mut starts: Vec<(&str, &str)> = motors.iter().map(|m| ("motor", text(m, "out"))).collect();
    for b in brakes { for s in b["on"].as_array().into_iter().flatten().filter_map(|x| x.as_str()) { starts.push(("brake", s)); } }
    let mut reported = HashSet::new();
    for (kind, s) in starts {
        if s.is_empty() { continue; }
        let (mut cyc, mut span) = (false, vec![]);
        walk(s, &by_in, 1.0, 1.0, &mut vec![], &mut cyc, &mut span);
        if cyc && !cycle { cycle = true; e(kind, format!("the rows below shaft '{}' come back to a shaft above them: a drivetrain is a tree from the engine down", s)); }
        for (lo, hi) in span { if (hi > 10000.0 || lo < 1.0 / 10000.0) && reported.insert(s) { e(kind, format!("the ratios from shaft '{}' down to a wheel or track multiply to {:.4} to {:.1}: within 10000 to 1 either way, through every ratio a box may pick", s, lo, hi)); } }
    }
    out
}

/// A table written inside a row (`strut`, `turn`, ...) has only the keys the README lists.
fn check_keys(e: &mut dyn FnMut(&str, String), table: &str, n: &str, what: &str, t: &Value, allowed: &[&str]) {
    if let Some(o) = t.as_object() { for k in o.keys() { if !allowed.contains(&k.as_str()) { e(table, format!("unknown key '{}' in [[{}]] '{}' {}", k, table, n, what)); } } }
}

// ---------------------------------------------------------------------------------------------------------- what the view draws

/// A wheel as the view draws it: its hub (the strut top for a strut wheel, at rest), radius, width and the body or frame that carries it.
pub struct DrawWheel { pub name: String, pub on: String, pub at: [f32; 3], pub radius: f32, pub width: f32, pub strut: bool }

pub fn draw_wheels(item: &Value) -> Vec<DrawWheel> {
    arr(item, "wheel").iter().filter_map(|w| {
        let at = wheel_at(w)?;
        Some(DrawWheel { name: name(w).into(), on: text(w, "on").into(), at: [at[0] as f32, at[1] as f32, at[2] as f32], radius: w["radius"].as_f64()? as f32, width: w["width"].as_f64().unwrap_or(0.3) as f32, strut: w.get("strut").is_some() })
    }).collect()
}

/// A frame's origin, axis and limits as the view draws them: (name, parent, at, rot_deg, motion).
pub struct DrawFrame { pub name: String, pub parent: String, pub at: [f32; 3], pub rot: [f32; 3], pub axis: Option<[f32; 3]>, pub slide: bool, pub free: bool, pub lo: f32, pub hi: f32 }

pub fn draw_frames(item: &Value) -> Vec<DrawFrame> {
    arr(item, "frame").iter().filter_map(|f| {
        let at = v3(&f["at"])?;
        let rot = v3(&f["rot_deg"]).unwrap_or([0.0; 3]);
        let (m, slide) = if f.get("turn").is_some() { (&f["turn"], false) } else { (&f["slide"], true) };
        let axis = v3(&m["axis"]).map(|a| [a[0] as f32, a[1] as f32, a[2] as f32]);
        let (lo, hi) = if slide { (m["min"].as_f64().unwrap_or(0.0), m["max"].as_f64().unwrap_or(0.0)) } else { (m["min_deg"].as_f64().unwrap_or(0.0), m["max_deg"].as_f64().unwrap_or(0.0)) };
        Some(DrawFrame { name: name(f).into(), parent: text(f, "parent").into(), at: [at[0] as f32, at[1] as f32, at[2] as f32], rot: [rot[0] as f32, rot[1] as f32, rot[2] as f32], axis, slide, free: f.get("free").is_some(), lo: lo as f32, hi: hi as f32 })
    }).collect()
}

/// Each track's stations in order (wheel names) for the view's belt outline.
pub fn track_paths(item: &Value) -> Vec<(String, Vec<String>)> {
    arr(item, "track").iter().map(|t| (name(t).to_string(), t["path"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default())).collect()
}

#[allow(dead_code)]
fn _unused(_: &Value) -> Value { json!(null) }

#[cfg(test)]
mod tests {
    use super::*;

    fn gear() -> Value {
        json!({
            "body": [{"name": "hull", "mass": 5000, "shape": [{"box": [1.0, 0.5, 2.0], "at": [0.0, 0.0, 0.0]}]}],
            "engine": [{"name": "engine", "seat": "cab", "idle_rpm": 700, "rated_rpm": 2400}],
            "frame": [{"name": "kp_l", "parent": "hull", "at": [1.0, 0.0, 2.0], "turn": {"axis": [0, 1, 0], "min_deg": -30, "max_deg": 30}, "ask": "steer.value", "rate": 40},
                      {"name": "kp_r", "like": "kp_l", "at": [-1.0, 0.0, 2.0]}],
            "wheel": [{"name": "fl", "on": "kp_l", "at": [1.0, 0.0, 2.0], "strut": {"travel": [0.05, 0.3]}, "radius": 0.5, "width": 0.3},
                      {"name": "fr", "like": "fl", "on": "kp_r", "at": [-1.0, 0.0, 2.0]}],
            "motor": [{"name": "diesel", "engine": "engine", "out": "crank", "throttle": "t.value", "torque": 1000}],
            "gear": [{"name": "box", "in": "crank", "out": "prop", "ratios": [4.0, 2.0, 1.0]}],
            "diff": [{"name": "front", "in": "prop", "out": ["fl", "fr"], "ratio": 6.0}],
            "brake": [{"name": "service", "on": ["fl", "fr"], "torque": 5000, "ask": "b.value"}]
        })
    }
    fn bad(item: &Value, text: &str) -> bool { problems(&resolve(item).0).iter().any(|(_, m)| m.contains(text)) }

    #[test] fn a_whole_drivetrain_has_no_problems() { let (it, errs) = resolve(&gear()); assert!(errs.is_empty()); assert_eq!(problems(&it), vec![]); }
    #[test] fn a_like_copies_the_row_and_its_own_keys_win() {
        let (it, _) = resolve(&gear());
        assert_eq!(it["frame"][1]["turn"]["max_deg"], 30); assert_eq!(it["frame"][1]["at"], json!([-1.0, 0.0, 2.0])); assert_eq!(it["frame"][1]["name"], "kp_r"); assert!(it["frame"][1].get("like").is_none());
        assert_eq!(it["wheel"][1]["radius"], 0.5); assert_eq!(it["wheel"][1]["on"], "kp_r");
        let mut g = gear(); g["wheel"][1]["tyre"] = json!({"rim_radius": 0.3}); let (it, _) = resolve(&g); assert!(it["wheel"][1].get("strut").is_none() && it["wheel"][1].get("tyre").is_some(), "a tyre it states drops the copied strut");
        let mut g = gear(); g["frame"][1]["free"] = json!({"rate": 1}); let (it, _) = resolve(&g); assert!(it["frame"][1].get("ask").is_none() && it["frame"][1].get("rate").is_none());
    }
    #[test] fn a_like_names_an_earlier_row_of_its_own_kind() { let mut g = gear(); g["wheel"][0]["like"] = json!("fr"); assert!(!resolve(&g).1.is_empty()); }
    #[test] fn a_wheel_stands_beside_none_of_the_older_rows() { let mut g = gear(); g["axle"] = json!([{"name": "a"}]); assert!(bad(&g, "[[wheel]] beside [[axle]]")); let mut g = gear(); g["tow_eye"] = json!({}); assert!(bad(&g, "[[wheel]] beside [tow_eye]")); }
    #[test] fn a_frame_a_track_or_a_drivetrain_row_needs_wheels() {
        let mut g = gear(); g.as_object_mut().unwrap().remove("wheel"); assert!(bad(&g, "[[frame]] on an item with no [[wheel]]"));
        let g = json!({"body": [{"name": "h"}], "diff": [{"name": "d", "in": "a", "out": ["b", "c"]}]}); assert!(bad(&g, "drivetrain row"));
    }
    #[test] fn a_wheel_needs_one_mount() { let mut g = gear(); g["wheel"][0].as_object_mut().unwrap().remove("strut"); assert!(bad(&g, "neither a strut nor a tyre")); let mut g = gear(); g["wheel"][0]["tyre"] = json!({"rim_radius": 0.3}); assert!(bad(&g, "both a strut and a tyre")); }
    #[test] fn a_small_tyre_states_its_rim_radius() { let mut g = gear(); g["wheel"][0].as_object_mut().unwrap().remove("strut"); g["wheel"][0]["tyre"] = json!({"freq": 2.0}); g["wheel"][0]["radius"] = json!(0.25); assert!(bad(&g, "no rim_radius")); }
    #[test] fn a_wheel_is_on_a_body_or_a_frame() { let mut g = gear(); g["wheel"][0]["on"] = json!("nothing"); assert!(bad(&g, "names no body or [[frame]]")); }
    #[test] fn a_fixed_frame_states_no_motion_keys_and_a_moving_one_an_ask() {
        let mut g = gear(); g["frame"][0].as_object_mut().unwrap().remove("turn"); assert!(bad(&g, "is fixed"));
        let mut g = gear(); g["frame"][0].as_object_mut().unwrap().remove("ask"); assert!(bad(&g, "states no ask"));
        let mut g = gear(); g["frame"][0]["slide"] = json!({"axis": [0, 0, 1], "min": -1, "max": 1}); assert!(bad(&g, "both turn and slide"));
    }
    #[test] fn a_free_frame_turns_and_has_a_wheel_under_it() {
        let mut g = gear(); g["frame"][0] = json!({"name": "kp_l", "parent": "hull", "at": [1.0, 0.0, 2.0], "turn": {"axis": [1, 0, 0], "min_deg": -8, "max_deg": 8}, "free": {"rate": 1}}); assert!(!bad(&g, "free"));
        g["wheel"][0]["on"] = json!("hull"); g["frame"][1]["parent"] = json!("hull"); assert!(bad(&g, "free with no [[wheel]] under it"));
    }
    #[test] fn a_track_runs_over_struts_and_each_wheel_is_in_one_path() {
        let mut g = gear(); g["track"] = json!([{"name": "tr", "path": ["fl", "fr"]}, {"name": "tr2", "path": ["fl", "fr"]}]); assert!(bad(&g, "one path at most"));
        let mut g = gear(); g["wheel"][0].as_object_mut().unwrap().remove("strut"); g["wheel"][0]["tyre"] = json!({"rim_radius": 0.3}); g["track"] = json!([{"name": "tr", "path": ["fl", "fr"]}]); assert!(bad(&g, "a track's station is a strut"));
    }
    #[test] fn a_wheel_is_a_leaf_of_the_drivetrain() {
        let mut g = gear(); g["diff"][0]["in"] = json!("fl"); assert!(bad(&g, "a wheel is a leaf"));
        let mut g = gear(); g["gear"][0]["out"] = json!("nowhere"); assert!(bad(&g, "turns nothing"));
        let mut g = gear(); g["motor"].as_array_mut().unwrap().push(json!({"name": "m2", "engine": "engine", "out": "crank", "throttle": "t.value", "torque": 10})); assert!(bad(&g, "one row's out at most"));
    }
    #[test] fn a_track_wheel_is_no_shaft() {
        let mut g = gear(); g["track"] = json!([{"name": "tr", "path": ["fl", "fr"]}]); g["brake"][0]["on"] = json!(["fl"]); assert!(bad(&g, "a wheel in a [[track]]'s path"));
    }
    #[test] fn a_brake_names_a_shaft() { let mut g = gear(); g["brake"][0]["on"] = json!(["nowhere"]); assert!(bad(&g, "names no shaft")); }
    #[test] fn the_ratios_stay_within_ten_thousand_to_one() { let mut g = gear(); g["diff"][0]["ratio"] = json!(100.0); g["diff"][0]["in"] = json!("prop2"); g["gear"][0]["ratios"] = json!([100.0, 50.0]); g["gear"].as_array_mut().unwrap().push(json!({"name": "second", "in": "prop", "out": "prop2", "ratio": 2.0})); assert!(bad(&g, "within 10000 to 1")); }
    #[test] fn a_drivetrain_comes_back_on_itself_nowhere() { let mut g = gear(); g["gear"].as_array_mut().unwrap().push(json!({"name": "loop", "in": "prop", "out": "crank", "ratio": 1.0})); assert!(bad(&g, "come back to a shaft above") || bad(&g, "one row's out at most")); }
    #[test] fn a_gear_states_a_ratio_or_ratios_and_a_box_that_shifts_itself_is_forward() {
        let mut g = gear(); g["gear"][0]["ratio"] = json!(2.0); assert!(bad(&g, "both ratio and ratios"));
        let mut g = gear(); g["gear"][0]["ratios"] = json!([4.0, -1.0]); assert!(bad(&g, "every ratio forward"));
        let mut g = gear(); g["gear"][0]["select"] = json!("x.value"); g["gear"][0]["shift_hold_s"] = json!(2); assert!(bad(&g, "only a box that shifts itself"));
    }
    #[test] fn a_motors_engine_has_no_governor() { let mut g = gear(); g["engine"][0]["governor"] = json!({}); assert!(bad(&g, "has a governor")); }
    #[test] fn the_official_running_gear_has_no_problems() {
        let root = std::path::Path::new("../../Ref/official/examples_f2/running_gear"); if !root.is_dir() { return; }
        let mt: toml::Value = std::fs::read_to_string(root.join("mod.toml")).unwrap().parse().unwrap(); let mt = serde_json::to_value(&mt).unwrap();
        for it in mt["item"].as_array().unwrap() {
            let t: toml::Value = std::fs::read_to_string(root.join(it["file"].as_str().unwrap())).unwrap().parse().unwrap();
            let (item, errs) = resolve(&serde_json::to_value(&t).unwrap());
            assert!(errs.is_empty(), "{:?}", errs);
            assert_eq!(problems(&item), vec![], "{}", it["file"]);
        }
    }
}
