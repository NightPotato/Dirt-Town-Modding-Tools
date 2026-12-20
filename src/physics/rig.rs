//! The machine as the physics sees it, read from an item: its bodies (mass, centre of mass, inertia), the wheels its axles and track pair stand
//! on, its drive and steering; and `stance`, where its weight rests on level ground.
//!
//! How keys are read, where the game was measured (Physics Lab, a code mod that reads the game's own wheel state, on the public build):
//! - the springs carry the bodies' masses only: a wheel's `mass` is not weight, only its spin inertia (0.5 m r^2);
//! - a spring is sized by `suspension_freq` to the load it carries, so every strut sags g / (2 pi f)^2 at rest, whatever its load;
//! - `brake_torque` acts on every wheel at full value.
//! The rest (how a bogie, an oscillating axle or a track shares its load) is the plain mechanics of the parts the keys describe.
use super::math::*;
use serde_json::Value;

pub const G: f64 = 9.81;

pub fn num(v: &Value, k: &str) -> Option<f64> { v.get(k).and_then(|x| x.as_f64()).filter(|x| x.is_finite()) }
pub fn numd(v: &Value, k: &str, d: f64) -> f64 { num(v, k).unwrap_or(d) }
pub fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] { v.get(k).and_then(|x| x.as_array()).map(|a| a.as_slice()).unwrap_or(&[]) }
pub fn st<'a>(v: &'a Value, k: &str) -> &'a str { v.get(k).and_then(|x| x.as_str()).unwrap_or("") }
fn nums(v: &Value, k: &str) -> Vec<f64> { arr(v, k).iter().filter_map(|x| x.as_f64()).collect() }

#[derive(Clone, Debug)]
pub struct Body {
    pub name: String,
    pub mass: f64,
    /// centre of mass, item frame
    pub com: V3,
    pub com_from_shapes: bool,
    /// inertia about its own centre of mass, item axes
    pub inertia: M3,
    pub inertia_from: &'static str,
    /// which half of an articulated machine (0 for a machine in one piece)
    pub half: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mount { Strut, Tyre, Track }

/// A wheel's (or a track station's) figures.
#[derive(Clone, Debug)]
pub struct Tyre {
    pub radius: f64, pub width: f64, pub mass: f64, pub rim: f64,
    pub susp_min: f64, pub susp_max: f64, pub freq: f64, pub damping: f64,
    pub tyre_freq: Option<f64>, pub tyre_damping: f64,
    pub friction: f64, pub long_f: f64, pub lat_f: f64, pub rolling: f64,
}

impl Tyre {
    pub fn travel(&self) -> f64 { (self.susp_max - self.susp_min).max(0.0) }
    /// The static sag of a spring sized to its load by its frequency: g / (2 pi f)^2.
    pub fn sag(&self) -> f64 { if self.freq > 0.0 { G / (2.0 * std::f64::consts::PI * self.freq).powi(2) } else { 0.0 } }
    pub fn tyre_sag(&self) -> f64 { self.tyre_freq.map_or(0.0, |f| G / (2.0 * std::f64::consts::PI * f).powi(2)).min((self.radius - self.rim).max(0.0)) }
    /// Grip along and across the roll direction (friction x its multiple).
    pub fn mu_long(&self) -> f64 { self.friction * self.long_f }
    pub fn mu_lat(&self) -> f64 { self.friction * self.lat_f }
    pub fn spin_inertia(&self) -> f64 { (0.5 * self.mass * self.radius * self.radius).max(1.0) }
}

#[derive(Clone, Debug)]
pub struct Wheel {
    /// short name: line number and side (1L, 2R ...), a bogie's wheels 2L1 / 2L2, a track's stations TL1 ... front first
    pub label: String,
    pub axle: String,
    /// the body its axle (or track pair) is on
    pub body: String,
    pub half: usize,
    /// +1 left, -1 right
    pub side: f64,
    /// the strut's top (its hard point) or a fixed hub, item frame at rest
    pub hard: V3,
    pub mount: Mount,
    /// axle line, front first (a bogie's two axles are one line)
    pub line: usize,
    pub steers: bool,
    pub driven: bool,
    pub tyre: Tyre,
    /// a track station: 0 left belt, 1 right belt
    pub belt: Option<usize>,
    /// the axle turns on a pin (`[axle.oscillate]`): its two wheels share the axle's load
    pub osc_roll_max: Option<f64>,
    /// on a bogie: (bogie index, pitch_max_deg); the bogie's two axles share its load on each side
    pub bogie: Option<(usize, f64)>,
}

impl Wheel {
    /// The hub's height at rest: a strut's hub hangs `suspension_max` under its hard point and rises by the sag; a fixed hub is at the axle point.
    pub fn hub_rest(&self) -> V3 {
        match self.mount {
            Mount::Strut => self.hard - v3(0.0, self.tyre.susp_max - self.tyre.sag().min(self.tyre.travel()), 0.0),
            _ => self.hard,
        }
    }
    /// Where the tyre meets level ground at rest (the tyre's own give included).
    pub fn contact_rest(&self) -> V3 { let h = self.hub_rest(); v3(h.x, h.y - (self.tyre.radius - self.tyre.tyre_sag()), h.z) }
}

#[derive(Clone, Debug)]
pub struct Engine { pub idle_rpm: f64, pub rated_rpm: f64, pub power: Option<f64> }

#[derive(Clone, Debug)]
pub struct RoadDrive {
    pub torque: f64, pub curve: [f64; 3], pub peak_at: f64, pub gears: Vec<f64>, pub reverse: Vec<f64>, pub diff: f64,
    pub steer_max_deg: f64, pub steer_rate: f64, pub brake_torque: f64, pub max_speed: f64, pub four_wd: bool, pub limited_slip: f64,
    pub shift_up_frac: f64, pub shift_down_idle: f64, pub engine_inertia: f64,
}

#[derive(Clone, Debug)]
pub struct WheelDrive { pub rimpull: f64, pub top_speed: f64 }

#[derive(Clone, Debug)]
pub struct HydroDrive { pub rimpull: f64, pub top_speed: f64, pub whole_machine: bool }

#[derive(Clone, Debug)]
pub enum Drive { None, Road(RoadDrive), Wheel(WheelDrive), Hydro(HydroDrive) }

#[derive(Clone, Debug)]
pub struct Articulation { pub name: String, pub at: V3, pub steer_max_deg: f64, pub roll_max_deg: f64, pub steer_rate: f64 }

#[derive(Clone, Debug)]
pub struct Rig {
    pub id: String,
    pub name: String,
    pub bodies: Vec<Body>,
    pub wheels: Vec<Wheel>,
    pub drive: Drive,
    pub engine: Option<Engine>,
    pub artic: Option<Articulation>,
    /// names of the axle lines, front first, and their mean z
    pub lines: Vec<(String, f64)>,
    pub halves: usize,
    /// a towed item's jack foot, which it stands on uncoupled (item frame)
    pub jack: Option<V3>,
    /// a towed item's `[drawbar] brake_torque`, on each wheel
    pub towed_brake: f64,
    /// the heaviest body's `damping` (linear, angular), per second
    pub damping: (f64, f64),
    /// how a figure was guessed, for the report
    pub notes: Vec<String>,
    /// the standing loads each wheel's spring is rated on (N, in `wheels` order): the game rates its springs on the empty machine at rest, so a
    /// payload or a pose presses on springs sized without it. None: rated on the loads it stands on now.
    pub rated: Option<Vec<f64>>,
}

/// A solid box's inertia about its centre, from its half extents.
fn box_inertia(m: f64, h: V3) -> M3 { M3::diag(v3(m / 3.0 * (h.y * h.y + h.z * h.z), m / 3.0 * (h.x * h.x + h.z * h.z), m / 3.0 * (h.x * h.x + h.y * h.y))) }

/// The rotation a shape's `rot_deg` describes (x, then y, then z).
fn rot_of(v: &Value) -> Option<M3> {
    let r = V3::from_json(v.get("rot_deg")?)?;
    if r.len() < 1e-9 { return None; }
    let q = Quat::axis_angle(v3(0.0, 0.0, 1.0), r.z.to_radians()).mul(Quat::axis_angle(v3(0.0, 1.0, 0.0), r.y.to_radians())).mul(Quat::axis_angle(v3(1.0, 0.0, 0.0), r.x.to_radians()));
    Some(q.matrix())
}

/// A body's boxes as (centre, half extents, rotation), item frame: shapes with `box`, a profile plate as its bounding box.
fn body_boxes(b: &Value) -> Vec<(V3, V3, Option<M3>)> {
    let mut out = vec![];
    for s in arr(b, "shape") {
        let at = s.get("at").and_then(V3::from_json).unwrap_or(v3(0.0, 1.0, 0.0));
        if let Some(h) = s.get("box").and_then(V3::from_json) { out.push((at, h, rot_of(s))); }
        else if let Some(hp) = s.get("hopper").filter(|h| h.is_object()) {
            // a tipper bed: its floor, two sides and front as plates of its thickness
            let (fw, rw, t) = (numd(hp, "floor_half_width", 1.0), numd(hp, "rail_half_width", 1.1), numd(hp, "thickness", 0.06).max(0.01));
            let (fy, ry) = (numd(hp, "floor_y", 1.0), numd(hp, "rail_y", 2.0));
            let (fz, cz, lz) = (numd(hp, "front_z", 0.0), numd(hp, "chute_z", -4.0), numd(hp, "lip_z", -4.2));
            let (hh, len) = (((ry - fy) / 2.0).abs().max(t), ((fz - lz) / 2.0).abs().max(t));
            out.push((v3(0.0, fy + t / 2.0, (fz + cz) / 2.0), v3(fw, t / 2.0, ((fz - cz) / 2.0).abs().max(t)), None));
            for sx in [1.0, -1.0] { out.push((v3(sx * (fw + rw) / 2.0, (fy + ry) / 2.0, (fz + lz) / 2.0), v3(t / 2.0, hh, len), None)); }
            out.push((v3(0.0, (fy + ry) / 2.0, fz), v3(rw, hh, t / 2.0), None));
        }
        else if let Some(p) = s.get("profile").and_then(|p| p.as_array()) {
            let pts: Vec<(f64, f64)> = p.iter().filter_map(|q| { let a = q.as_array()?; Some((a.first()?.as_f64()?, a.get(1)?.as_f64()?)) }).collect();
            if pts.len() >= 2 {
                let (ylo, yhi) = pts.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.0), hi.max(p.0)));
                let (zlo, zhi) = pts.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
                let t = numd(s, "thickness", 0.05);
                out.push((at + v3(0.0, (ylo + yhi) / 2.0, (zlo + zhi) / 2.0), v3(numd(s, "width", 1.0) / 2.0, ((yhi - ylo) / 2.0).max(t / 2.0), ((zhi - zlo) / 2.0).max(t / 2.0)), rot_of(s)));
            }
        }
    }
    out
}

fn read_body(b: &Value, notes: &mut Vec<String>) -> Body {
    let name = st(b, "name").to_string();
    let mass = numd(b, "mass", 1000.0);
    let boxes = body_boxes(b);
    let vol = |h: &V3| (h.x * h.y * h.z).max(1e-9);
    let (com, com_from_shapes) = match b.get("center_of_mass").and_then(V3::from_json) {
        Some(c) => (c, false),
        None if !boxes.is_empty() => { let tv: f64 = boxes.iter().map(|x| vol(&x.1)).sum(); (boxes.iter().fold(V3::ZERO, |a, x| a + x.0 * vol(&x.1)) / tv, true) }
        None => (b.get("origin").and_then(V3::from_json).unwrap_or(V3::ZERO), true),
    };
    if com_from_shapes { notes.push(format!("body {}: no center_of_mass, so its centre is its shapes' volume-weighted middle (as the game does)", name)); }
    // inertia: three moments, a stand-in box (or boxes), else the shapes' boxes
    let from_boxes = |bx: &[(V3, V3, Option<M3>)]| -> M3 {
        let tv: f64 = bx.iter().map(|x| vol(&x.1)).sum();
        bx.iter().fold(M3::ZERO, |acc, (c, h, r)| {
            let m = mass * vol(h) / tv;
            let mut i = box_inertia(m, *h);
            if let Some(r) = r { i = r.mul(&i).mul(&r.t()); }
            acc.add(&i).add(&M3::point_inertia(m, *c - com))
        })
    };
    let (inertia, inertia_from) = match b.get("inertia") {
        Some(Value::Array(a)) if a.len() == 3 && a.iter().all(|x| x.as_f64().is_some()) => (M3::diag(v3(a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap())), "inertia"),
        _ => match b.get("inertia_box") {
            Some(Value::Array(a)) if a.len() == 3 && a.iter().all(|x| x.as_f64().is_some()) => (box_inertia(mass, v3(a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap())), "inertia_box"),
            Some(Value::Array(a)) => {
                let bx: Vec<(V3, V3, Option<M3>)> = a.iter().filter_map(|x| {
                    if let Some(h) = V3::from_json(x) { return Some((com, h, None)); }
                    let h = x.get("box").or(x.get("half")).and_then(V3::from_json)?;
                    Some((x.get("at").and_then(V3::from_json).unwrap_or(com), h, rot_of(x)))
                }).collect();
                if bx.is_empty() { (box_inertia(mass, v3(0.5, 0.5, 0.5)), "a 1 m cube (inertia_box unread)") } else { (from_boxes(&bx), "inertia_box") }
            }
            _ if !boxes.is_empty() => (from_boxes(&boxes), "shapes"),
            _ => (box_inertia(mass, v3(0.5, 0.5, 0.5)), "a 1 m cube (no shapes)"),
        },
    };
    Body { name, mass, com, com_from_shapes, inertia, inertia_from, half: 0 }
}

fn read_tyre(w: &Value) -> Tyre {
    Tyre {
        radius: numd(w, "radius", 0.8), width: numd(w, "width", 0.5), mass: numd(w, "mass", 200.0), rim: numd(w, "rim_radius", 0.3),
        susp_min: numd(w, "suspension_min", 0.0), susp_max: numd(w, "suspension_max", 0.35), freq: numd(w, "suspension_freq", 2.0), damping: numd(w, "suspension_damping", 0.6),
        tyre_freq: num(w, "tyre_freq"), tyre_damping: numd(w, "tyre_damping", 0.6),
        friction: numd(w, "friction", 1.0), long_f: numd(w, "longitudinal_friction", 1.0), lat_f: numd(w, "lateral_friction", 1.0), rolling: numd(w, "rolling_resistance", 0.03),
    }
}

impl Rig {
    pub fn from_item(item: &Value, id: &str) -> Rig {
        let mut notes = vec![];
        let mut bodies: Vec<Body> = arr(item, "body").iter().map(|b| read_body(b, &mut notes)).collect();
        // halves: bodies joined by anything but an articulation move as one
        let names: Vec<String> = bodies.iter().map(|b| b.name.clone()).collect();
        let mut parent: Vec<usize> = (0..names.len()).collect();
        fn find(p: &mut Vec<usize>, mut i: usize) -> usize { while p[i] != i { p[i] = p[p[i]]; i = p[i]; } i }
        let idx = |n: &str| names.iter().position(|x| x == n);
        let mut artic = None;
        for j in arr(item, "joint") {
            let (a, b) = (idx(st(j, "parent")), idx(st(j, "child")));
            if st(j, "kind") == "articulation" {
                if artic.is_none() {
                    let axes = arr(j, "axes");
                    let ax = |n: &str| axes.iter().find(|x| st(x, "name") == n);
                    let span = |a: Option<&Value>| a.map_or(0.0, |a| numd(a, "min_deg", 0.0).abs().max(numd(a, "max_deg", 0.0).abs()));
                    let jn = st(j, "name").to_string();
                    let steer_rate = arr(item, "steer").iter().find(|s| st(s, "joint").split('.').next() == Some(jn.as_str())).map_or(30.0, |s| numd(s, "rate_deg", 30.0));
                    artic = Some(Articulation { name: jn, at: j.get("at").and_then(V3::from_json).unwrap_or(V3::ZERO), steer_max_deg: span(ax("steer")), roll_max_deg: span(ax("roll")), steer_rate });
                }
                continue;
            }
            if let (Some(a), Some(b)) = (a, b) { let (ra, rb) = (find(&mut parent, a), find(&mut parent, b)); parent[rb] = ra; }
        }
        let mut roots: Vec<usize> = vec![];
        for i in 0..names.len() { let r = find(&mut parent, i); if !roots.contains(&r) { roots.push(r); } }
        for i in 0..names.len() { let r = find(&mut parent, i); bodies[i].half = roots.iter().position(|x| *x == r).unwrap_or(0); }
        let halves = roots.len().max(1);
        let half_of = |n: &str| idx(n).map_or(0, |i| bodies[i].half);

        // the drive and its engine
        let first = |k: &str| arr(item, k).first().cloned();
        let road = first("road_drive");
        let wd = first("wheel_drive");
        let hd = first("hydrostatic_drive");
        let drive_row = road.clone().or(wd.clone()).or(hd.clone());
        let engines = arr(item, "engine");
        let er = drive_row.as_ref().and_then(|d| engines.iter().find(|e| st(e, "name") == st(d, "engine"))).or(engines.first());
        let engine = er.map(|e| Engine { idle_rpm: numd(e, "idle_rpm", 900.0), rated_rpm: numd(e, "rated_rpm", 2200.0), power: num(e, "power") });
        let gears = |d: &Value| { let g = nums(d, "gear_ratios"); if g.is_empty() { vec![1.8] } else { g } };
        let drive = if let Some(d) = &road {
            let c = nums(d, "torque_curve");
            Drive::Road(RoadDrive {
                torque: numd(d, "engine_torque", 800.0), curve: if c.len() >= 3 { [c[0], c[1], c[2]] } else { [0.8, 1.0, 0.8] }, peak_at: numd(d, "torque_peak_at", 0.66),
                gears: gears(d), reverse: { let r = nums(d, "reverse_ratios"); if r.is_empty() { vec![-1.8] } else { r } }, diff: numd(d, "differential_ratio", 25.0),
                steer_max_deg: numd(d, "steer_max_deg", 35.0), steer_rate: numd(d, "steer_rate", 1.5), brake_torque: numd(d, "brake_torque", 3000.0), max_speed: numd(d, "max_speed", 15.0),
                four_wd: d.get("four_wheel_drive").and_then(|x| x.as_bool()).unwrap_or(false), limited_slip: numd(d, "limited_slip", 1.1),
                shift_up_frac: numd(d, "shift_up_frac", 0.85), shift_down_idle: numd(d, "shift_down_idle", 1.5), engine_inertia: numd(d, "engine_inertia", 2.0),
            })
        } else if let Some(d) = &wd {
            Drive::Wheel(WheelDrive { rimpull: numd(d, "rimpull", 100000.0), top_speed: numd(d, "top_speed", 12.0) })
        } else if let Some(d) = &hd {
            Drive::Hydro(HydroDrive { rimpull: numd(d, "rimpull", 100000.0), top_speed: numd(d, "top_speed", 5.0), whole_machine: st(d, "mass") == "machine" })
        } else { Drive::None };

        // axles: which steer and which are driven
        let axles = arr(item, "axle");
        let anames: Vec<String> = axles.iter().map(|a| st(a, "name").to_string()).collect();
        let listed: Vec<String> = drive_row.as_ref().map(|d| arr(d, "axles").iter().filter_map(|x| x.as_str()).filter(|n| anames.iter().any(|a| a == n)).map(String::from).collect()).unwrap_or_default();
        let (steer_axle, driven): (Option<String>, Vec<String>) = match &drive {
            Drive::Road(r) => {
                let s = listed.first().cloned().or(anames.first().cloned());
                let d = if r.four_wd { if listed.is_empty() { anames.clone() } else { listed.clone() } } else {
                    let rest: Vec<String> = listed.iter().filter(|a| Some(*a) != s.as_ref()).cloned().collect();
                    if !rest.is_empty() { rest } else if !listed.is_empty() { listed.clone() } else { anames.iter().skip(1).cloned().collect() }
                };
                (s, d)
            }
            Drive::Wheel(_) => (None, if listed.is_empty() { anames.clone() } else { listed.clone() }),
            _ => (None, vec![]),
        };

        // axle lines: a bogie's two axles are one line; lines run front to back
        let bogies = arr(item, "bogie");
        let mut line_of: Vec<(Vec<String>, String, Option<(usize, f64)>)> = vec![];
        for (bi, bg) in bogies.iter().enumerate() {
            let m: Vec<String> = arr(bg, "axles").iter().filter_map(|x| x.as_str()).filter(|n| anames.iter().any(|a| a == n)).map(String::from).collect();
            if !m.is_empty() { line_of.push((m, st(bg, "name").to_string(), Some((bi, numd(bg, "pitch_max_deg", 20.0))))); }
        }
        for a in &anames { if !line_of.iter().any(|l| l.0.contains(a)) { line_of.push((vec![a.clone()], a.clone(), None)); } }
        let az = |n: &str| axles.iter().find(|a| st(a, "name") == n).map_or(0.0, |a| numd(a, "z", 0.0));
        let mean_z = |l: &Vec<String>| l.iter().map(|n| az(n)).sum::<f64>() / l.len().max(1) as f64;
        line_of.sort_by(|a, b| mean_z(&b.0).partial_cmp(&mean_z(&a.0)).unwrap_or(std::cmp::Ordering::Equal));
        let mut lines: Vec<(String, f64)> = line_of.iter().map(|l| (l.1.clone(), mean_z(&l.0))).collect();

        let tyre = read_tyre(item.get("wheels").unwrap_or(&Value::Null));
        let mut wheels = vec![];
        for (li, (members, _, bog)) in line_of.iter().enumerate() {
            for (k, an) in members.iter().enumerate() {
                let Some(a) = axles.iter().find(|a| st(a, "name") == an) else { continue };
                let half_track = numd(a, "track", 2.0) / 2.0;
                let mount = if st(a, "mount") == "tyre" { Mount::Tyre } else { Mount::Strut };
                let osc = a.get("oscillate").filter(|o| o.is_object()).map(|o| numd(o, "roll_max_deg", 8.0));
                let body = if st(a, "body").is_empty() { names.first().cloned().unwrap_or_default() } else { st(a, "body").to_string() };
                for side in [1.0, -1.0] {
                    let label = format!("{}{}{}", li + 1, if side > 0.0 { "L" } else { "R" }, if members.len() > 1 { (k + 1).to_string() } else { String::new() });
                    wheels.push(Wheel {
                        label, axle: an.clone(), body: body.clone(), half: half_of(&body), side, hard: v3(side * half_track, numd(a, "y", 0.8), numd(a, "z", 0.0)), mount, line: li,
                        steers: steer_axle.as_deref() == Some(an.as_str()), driven: driven.contains(an), tyre: tyre.clone(), belt: None, osc_roll_max: osc, bogie: *bog,
                    });
                }
            }
        }

        // a track pair: its stations stand spacing apart about z = 0 on the first (hull) body
        if let Some(tp) = arr(item, "track_pair").first() {
            let n = (numd(tp, "stations", 5.0).round() as usize).clamp(2, 16);
            let sp = numd(tp, "spacing", 0.5);
            let seat = numd(tp, "seat", 0.002).max(0.0005);
            let t = Tyre {
                radius: numd(tp, "radius", 0.3), width: numd(tp, "width", 0.5), mass: 0.0, rim: 0.0, susp_min: 0.0, susp_max: 0.0, freq: 0.0, damping: 0.0,
                // a station gives by its seat at rest: a spring that sags `seat` under its load
                tyre_freq: Some((G / seat).sqrt() / (2.0 * std::f64::consts::PI)), tyre_damping: 1.0,
                friction: numd(tp, "friction", 1.0), long_f: numd(tp, "longitudinal_friction", 1.5), lat_f: numd(tp, "lateral_friction", 0.75), rolling: numd(tp, "rolling_resistance", 0.05),
            };
            let hull = arr(item, "body").iter().find(|b| b.get("hull").and_then(|h| h.as_bool()) == Some(true)).map(|b| st(b, "name").to_string()).or(names.first().cloned()).unwrap_or_default();
            let x = numd(tp, "x", 1.0);
            let base = lines.len();
            for i in 0..n {
                let z = (((n - 1) as f64) / 2.0 - i as f64) * sp;
                lines.push((format!("station {}", i + 1), z));
                for (bi, side) in [1.0, -1.0].iter().enumerate() {
                    wheels.push(Wheel {
                        label: format!("T{}{}", if *side > 0.0 { "L" } else { "R" }, i + 1), axle: st(tp, "name").to_string(), body: hull.clone(), half: half_of(&hull), side: *side,
                        hard: v3(side * x, numd(tp, "axle_y", 0.4), z), mount: Mount::Track, line: base + i, steers: false, driven: true, tyre: t.clone(), belt: Some(bi), osc_roll_max: None, bogie: None,
                    });
                }
            }
        }
        // the jack winds down until its foot meets the ground under the wheels (as far as its leg reaches)
        let wheel_ground = if wheels.is_empty() { None } else { Some(wheels.iter().map(|w| w.contact_rest().y).sum::<f64>() / wheels.len() as f64) };
        let jack = item.get("drawbar").and_then(|d| d.get("jack_at")).and_then(V3::from_json).map(|j| {
            let half = item["drawbar"].get("jack_half").and_then(V3::from_json).unwrap_or(V3::ZERO);
            let leg = numd(&item["drawbar"], "leg_travel", 0.0);
            let top = j.y - half.y;
            v3(j.x, wheel_ground.map_or(top - leg, |g| g.clamp(top - leg, top)), j.z)
        });
        let towed_brake = numd(&item["drawbar"], "brake_torque", 0.0);
        let damping = arr(item, "body").iter().max_by(|a, b| numd(a, "mass", 0.0).partial_cmp(&numd(b, "mass", 0.0)).unwrap_or(std::cmp::Ordering::Equal))
            .and_then(|b| b.get("damping")).map_or((0.05, 0.05), |d| (numd(d, "linear", 0.05), numd(d, "angular", 0.05)));
        Rig { id: id.to_string(), name: st(item, "name").to_string(), bodies, wheels, drive, engine, artic, lines, halves, jack, towed_brake, damping, notes, rated: None }
    }

    /// Move a body as a pose stands it (a turn `r` then a move `t`, item frame): its centre and inertia, and the wheels on it.
    pub fn move_body(&mut self, name: &str, r: &M3, t: V3) {
        for b in self.bodies.iter_mut().filter(|b| b.name == name) { b.com = r.mul_v(b.com) + t; b.inertia = r.mul(&b.inertia).mul(&r.t()); }
        for w in self.wheels.iter_mut().filter(|w| w.body == name) { w.hard = r.mul_v(w.hard) + t; }
    }
    /// Add a load (a bed's payload) as a body of its own riding `on`'s half: `at` its centre, `half` its half extents (for its inertia).
    pub fn add_load(&mut self, name: &str, mass: f64, at: V3, half: V3, on: &str) {
        if mass <= 0.0 { return; }
        let h = self.bodies.iter().find(|b| b.name == on).map_or(0, |b| b.half);
        self.bodies.push(Body { name: name.to_string(), mass, com: at, com_from_shapes: false, inertia: box_inertia(mass, half), inertia_from: "the load's box", half: h });
    }
    pub fn mass(&self) -> f64 { self.bodies.iter().map(|b| b.mass).sum() }
    pub fn com(&self) -> V3 { let m = self.mass(); if m <= 0.0 { return V3::ZERO; } self.bodies.iter().fold(V3::ZERO, |a, b| a + b.com * b.mass) / m }
    /// The whole machine's inertia about its centre of mass (the bodies as they stand in the file).
    pub fn inertia(&self) -> M3 { let c = self.com(); self.bodies.iter().fold(M3::ZERO, |a, b| a.add(&b.inertia).add(&M3::point_inertia(b.mass, b.com - c))) }
    pub fn tracked(&self) -> bool { self.wheels.iter().any(|w| w.mount == Mount::Track) }
    pub fn half_mass_com(&self, h: usize) -> (f64, V3) {
        let m: f64 = self.bodies.iter().filter(|b| b.half == h).map(|b| b.mass).sum();
        if m <= 0.0 { return (0.0, V3::ZERO); }
        (m, self.bodies.iter().filter(|b| b.half == h).fold(V3::ZERO, |a, b| a + b.com * b.mass) / m)
    }
    /// The level ground's height under the machine at rest: the mean of its contacts.
    pub fn ground_y(&self) -> f64 {
        let ys: Vec<f64> = self.wheels.iter().map(|w| w.contact_rest().y).chain(self.jack.map(|j| j.y)).collect();
        if ys.is_empty() { return self.bodies.iter().map(|b| b.com.y).fold(f64::MAX, f64::min).min(0.0); }
        ys.iter().sum::<f64>() / ys.len() as f64
    }
}

/// One support of the machine on level ground: wheels that carry one share between them (a bogie's side, an oscillating axle).
#[derive(Clone, Debug)]
pub struct Support { pub x: f64, pub z: f64, pub half: usize, pub wheels: Vec<usize>, pub load: f64 }

/// Where the weight rests at standstill on level ground.
#[derive(Clone, Debug)]
pub struct Stance {
    pub mass: f64,
    pub com: V3,
    pub ground_y: f64,
    /// centre of mass above the ground
    pub h: f64,
    /// each wheel's load, N, in `rig.wheels` order
    pub loads: Vec<f64>,
    pub supports: Vec<Support>,
    /// the jack's load, N, for a towed item standing on it
    pub jack_load: f64,
}

/// The supports a machine stands on: each side of a line (a bogie's two axles together), an oscillating axle's pair at its pin, each track station.
pub fn supports(rig: &Rig) -> Vec<Support> {
    let mut out: Vec<Support> = vec![];
    for (i, w) in rig.wheels.iter().enumerate() {
        let side = if w.osc_roll_max.is_some() { 0.0 } else { w.side };
        let key_match = |s: &Support| -> bool {
            let w0 = &rig.wheels[s.wheels[0]];
            w.mount != Mount::Track && w0.mount != Mount::Track && w0.line == w.line && (if w0.osc_roll_max.is_some() { 0.0 } else { w0.side }) == side && (w.bogie.is_some() || w0.axle == w.axle)
        };
        match out.iter_mut().find(|s| key_match(s)) { Some(s) => s.wheels.push(i), None => out.push(Support { x: 0.0, z: 0.0, half: w.half, wheels: vec![i], load: 0.0 }) }
    }
    for s in out.iter_mut() {
        let n = s.wheels.len() as f64;
        s.x = s.wheels.iter().map(|&i| rig.wheels[i].hard.x).sum::<f64>() / n;
        s.z = s.wheels.iter().map(|&i| rig.wheels[i].hard.z).sum::<f64>() / n;
    }
    out
}

/// The loads at standstill on level ground: the machine as a plate on equal springs (heave, pitch, and roll for each half: an articulated
/// machine's halves roll apart about the articulation, so each half's roll rests on its own wheels), supports that would pull lifted off.
pub fn stance(rig: &Rig) -> Stance {
    let mass = rig.mass();
    let com = rig.com();
    let ground_y = rig.ground_y();
    let w = mass * G;
    let mut sups = supports(rig);
    let jack_i = rig.jack.map(|j| { sups.push(Support { x: j.x, z: j.z, half: 0, wheels: vec![], load: 0.0 }); sups.len() - 1 });
    let nh = rig.halves.max(1);
    // each support's stiffness: equal, or (springs rated on another load) its wheels' rated load, so a payload loads the springs as the game's do
    let kw: Vec<f64> = match rig.rated.as_ref().filter(|r| r.len() == rig.wheels.len()) {
        Some(r) => {
            let mut k: Vec<f64> = sups.iter().map(|s| if s.wheels.is_empty() { 0.0 } else { s.wheels.iter().map(|&i| r[i]).sum::<f64>() / s.wheels.len() as f64 }).collect();
            let mean = { let v: Vec<f64> = k.iter().copied().filter(|x| *x > 0.0).collect(); if v.is_empty() { 1.0 } else { v.iter().sum::<f64>() / v.len() as f64 } };
            for x in k.iter_mut() { *x = if *x > 0.0 { *x / mean } else { 0.25 }; }
            k
        }
        None => vec![1.0; sups.len()],
    };
    // the roll axis each half turns about: the articulation's pin, or the centre of mass for a machine in one piece
    let xr = if rig.artic.is_some() && nh > 1 { rig.artic.as_ref().unwrap().at.x } else { com.x };
    let mut on = vec![true; sups.len()];
    let mut n = vec![0.0; sups.len()];
    for _ in 0..sups.len() + 1 {
        let dim = 2 + nh;
        let mut a = vec![vec![0.0; dim]; dim];
        let mut rows: Vec<(usize, Vec<f64>)> = vec![];
        for (i, s) in sups.iter().enumerate() {
            if !on[i] { continue; }
            let mut v = vec![0.0; dim];
            v[0] = 1.0; v[1] = s.z - com.z; v[2 + s.half.min(nh - 1)] = s.x - xr;
            rows.push((i, v));
        }
        // the equations: the loads add up to the weight, balance its pitch moment about the centre of mass, and each half's roll moment about its axis
        let mut b = vec![0.0; dim];
        b[0] = w;
        for h in 0..nh { let (hm, hc) = if nh > 1 { rig.half_mass_com(h) } else { (mass, com) }; b[2 + h] = hm * G * (hc.x - xr); }
        // a support's load is v . x, and equation r weighs each load by v[r] (1; its dz; its dx within its own half), so the system is sum v v^T
        for (i, v) in &rows { for r in 0..dim { for c in 0..dim { a[r][c] += kw[*i] * v[r] * v[c]; } } }
        let tr: f64 = (0..dim).map(|d| a[d][d]).sum::<f64>().max(1e-9);
        for d in 0..dim { a[d][d] += 1e-9 * tr + 1e-12; }
        let Some(x) = solve(a, b) else { break };
        let mut lifted = false;
        for (i, v) in &rows {
            n[*i] = kw[*i] * (0..dim).map(|c| x[c] * v[c]).sum::<f64>();
            if n[*i] < 0.0 { on[*i] = false; lifted = true; }
        }
        for i in 0..sups.len() { if !on[i] { n[i] = 0.0; } }
        if !lifted { break; }
    }
    let mut loads = vec![0.0; rig.wheels.len()];
    for (i, s) in sups.iter_mut().enumerate() {
        s.load = n[i].max(0.0);
        for &wi in &s.wheels { loads[wi] = s.load / s.wheels.len() as f64; }
    }
    let jack_load = jack_i.map_or(0.0, |i| sups[i].load);
    if let Some(i) = jack_i { sups.remove(i); }
    Stance { mass, com, ground_y, h: com.y - ground_y, loads, supports: sups, jack_load }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn truck() -> Value {
        json!({"name": "t", "body": [{"name": "chassis", "mass": 10000, "center_of_mass": [0.0, 1.0, -1.0], "inertia": [50000, 50000, 15000]}],
               "wheels": {"radius": 0.5, "suspension_max": 0.2, "suspension_freq": 2.0},
               "axle": [{"name": "f", "body": "chassis", "z": 0.0, "y": 0.5, "track": 2.0, "mount": "strut"}, {"name": "r", "body": "chassis", "z": -4.0, "y": 0.5, "track": 2.0, "mount": "tyre"}],
               "road_drive": [{"engine": "e", "axles": ["f", "r"]}], "engine": [{"name": "e"}]})
    }

    #[test]
    fn two_axles_carry_the_lever_rule_and_the_front_steers() {
        let r = Rig::from_item(&truck(), "t");
        assert_eq!(r.wheels.len(), 4);
        assert!(r.wheels[0].steers && !r.wheels[0].driven && r.wheels[2].driven, "front steers, rear driven");
        let s = stance(&r);
        let front: f64 = s.loads[0] + s.loads[1];
        assert!((front - 10000.0 * G * 3.0 / 4.0).abs() < 1.0, "the centre of mass 1 m behind the front axle of a 4 m wheelbase puts 3/4 on the front: {}", front);
        assert!((s.loads[0] - s.loads[1]).abs() < 1e-6, "centred left to right");
        // a strut sags g / (2 pi 2)^2 = 62 mm: its hub at 0.5 - 0.2 + 0.062, the ground a radius under it
        assert!((r.wheels[0].hub_rest().y - (0.5 - 0.2 + 0.0621)).abs() < 1e-3);
    }

    #[test]
    fn a_bogie_shares_its_load_and_a_lopsided_machine_loads_one_side() {
        let mut t = truck();
        t["axle"].as_array_mut().unwrap().push(json!({"name": "r2", "body": "chassis", "z": -5.4, "y": 0.5, "track": 2.0, "mount": "tyre"}));
        t["bogie"] = json!([{"name": "tandem", "axles": ["r", "r2"]}]);
        t["body"][0]["center_of_mass"] = json!([0.3, 1.0, -1.0]);
        let r = Rig::from_item(&t, "t");
        assert_eq!(r.lines.len(), 2, "the bogie is one line");
        let s = stance(&r);
        let by = |l: &str| r.wheels.iter().position(|w| w.label == l).unwrap();
        assert!((s.loads[by("2L1")] - s.loads[by("2L2")]).abs() < 1e-6, "a bogie's two wheels on a side share alike");
        assert!(s.loads[by("1L")] > s.loads[by("1R")], "the centre of mass 0.3 m left loads the left wheels");
        let tot: f64 = s.loads.iter().sum();
        assert!((tot - 10000.0 * G).abs() < 1.0);
    }

    #[test]
    fn tracks_and_articulation_and_lifted_wheels() {
        let dozer = json!({"body": [{"name": "hull", "mass": 30000, "center_of_mass": [0.0, 1.2, 0.5], "hull": true}],
            "track_pair": [{"x": 1.0, "stations": 5, "spacing": 0.6, "radius": 0.3, "axle_y": 0.4}], "hydrostatic_drive": [{"rimpull": 300000, "top_speed": 3}]});
        let r = Rig::from_item(&dozer, "d");
        assert_eq!(r.wheels.len(), 10);
        let s = stance(&r);
        let front = s.loads[r.wheels.iter().position(|w| w.label == "TL1").unwrap()];
        let back = s.loads[r.wheels.iter().position(|w| w.label == "TL5").unwrap()];
        assert!(front > back, "the centre of mass ahead of the middle presses the front stations harder: {} {}", front, back);
        // a centre of mass ahead of the front axle: the rear axle lifts and the front carries it all
        let mut t = truck();
        t["body"][0]["center_of_mass"] = json!([0.0, 1.0, 0.5]);
        let r = Rig::from_item(&t, "t");
        let s = stance(&r);
        assert!(s.loads[2] == 0.0 && s.loads[3] == 0.0, "the rear lifts off: {:?}", s.loads);
        // articulated: the halves roll apart, each on its own wheels
        let art = json!({"body": [{"name": "front", "mass": 20000, "center_of_mass": [0.2, 1.5, 2.0]}, {"name": "rear", "mass": 20000, "center_of_mass": [0.0, 1.5, -3.0]}],
            "joint": [{"name": "hitch", "kind": "articulation", "parent": "front", "child": "rear", "at": [0.0, 1.0, 0.0], "axes": [{"name": "steer", "axis": [0, 1, 0], "min_deg": -45, "max_deg": 45}, {"name": "roll", "axis": [0, 0, 1], "min_deg": -15, "max_deg": 15}]}],
            "wheels": {"radius": 0.8}, "axle": [{"name": "f", "body": "front", "z": 2.0, "y": 0.8, "track": 2.4}, {"name": "r", "body": "rear", "z": -3.0, "y": 0.8, "track": 2.4}]});
        let r = Rig::from_item(&art, "a");
        assert_eq!(r.halves, 2);
        let s = stance(&r);
        assert!(s.loads[0] > s.loads[1], "the front half leans left on its own axle");
        assert!((s.loads[2] - s.loads[3]).abs() < 1e-3, "the rear half stays even: its own centre of mass is centred ({:?})", s.loads);
    }
}
