//! The item as it would be: keys changed (`set`, JSON pointers into the item to numbers), a payload in a bed (`Load`), and bodies moved by a
//! pose. `rig` and `report` work the physics out for that variant; `knobs` lists the keys worth tuning with sensible ranges (inside the schema's
//! own limits when it is given), and `apply_set` writes changed keys into a copy of the item.
use super::math::*;
use super::report::Report;
use super::rig::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// A payload: `mass` kg in `body`'s bed, `density` t/m3 to fill the bed with (how high it stands), `nudge` moves its centre (item frame, m).
#[derive(Clone, Debug, PartialEq)]
pub struct Load { pub body: String, pub mass: f64, pub density: f64, pub nudge: V3 }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Variant {
    /// changed keys: JSON pointer to value
    pub set: BTreeMap<String, f64>,
    pub load: Option<Load>,
    /// bodies a pose moves: (body, turn, move), item frame
    pub pose: Vec<(String, M3, V3)>,
}

impl Variant {
    pub fn is_plain(&self) -> bool { self.set.is_empty() && self.load.as_ref().map_or(true, |l| l.mass <= 0.0) && self.pose.is_empty() }
}

/// A container's bed, as the game fills it: its body, the inside's cross-section (half width by height, floor up), its length and middle.
#[derive(Clone, Debug)]
pub struct Bed {
    pub body: String,
    /// (height above the floor, half width) up the inside, floor to rails
    pub section: Vec<(f64, f64)>,
    pub floor_y: f64,
    pub length: f64,
    pub mid_z: f64,
    /// how far the load may heap above the rails (`crown`)
    pub crown: f64,
}

impl Bed {
    /// The inside's area up to height `h` above the floor, and that area's centroid height.
    fn area_to(&self, h: f64) -> (f64, f64) {
        let (mut a, mut m) = (0.0, 0.0);
        for w in self.section.windows(2) {
            let (y0, w0) = w[0];
            let (y1, w1) = w[1];
            if h <= y0 { break; }
            let top = h.min(y1);
            let wt = w0 + (w1 - w0) * (top - y0) / (y1 - y0).max(1e-9);
            let da = (top - y0) * (w0 + wt); // full widths: 2 x half widths, x 1/2 for the trapezoid
            let cy = y0 + (top - y0) * (w0 + 2.0 * wt) / (3.0 * (w0 + wt)).max(1e-9);
            a += da; m += da * cy;
        }
        (a, if a > 0.0 { m / a } else { 0.0 })
    }
    pub fn height(&self) -> f64 { self.section.last().map_or(0.0, |s| s.0) }
    /// Level full to the rails, m3.
    pub fn level(&self) -> f64 { self.area_to(self.height()).0 * self.length }
    /// Heaped: the level fill plus a mound up to the crown (a third of the rails' area times the crown).
    pub fn heaped(&self) -> f64 { self.level() + self.top_width() * self.length * self.crown / 3.0 }
    fn top_width(&self) -> f64 { 2.0 * self.section.last().map_or(0.0, |s| s.1) }
    /// Where `vol` m3 sits: its centre (item frame, unposed) and the half extents of a box standing for it.
    pub fn fill(&self, vol: f64) -> (V3, V3) {
        let lv = self.level();
        let top_w = self.top_width();
        if vol <= lv || self.crown <= 0.0 {
            // find the fill height for vol by halving
            let target = (vol / self.length.max(1e-6)).min(self.area_to(self.height()).0);
            let (mut lo, mut hi) = (0.0, self.height());
            for _ in 0..40 { let mid = (lo + hi) / 2.0; if self.area_to(mid).0 < target { lo = mid; } else { hi = mid; } }
            let h = (lo + hi) / 2.0;
            let (_, cy) = self.area_to(h);
            let hw = self.section.iter().take_while(|s| s.0 <= h).last().map_or(0.5, |s| s.1).max(0.1);
            (v3(0.0, self.floor_y + cy, self.mid_z), v3(hw, (h / 2.0).max(0.02), self.length / 2.0))
        } else {
            // level full plus a mound whose centre stands a quarter of its height over the rails
            let (_, cy) = self.area_to(self.height());
            let extra = (vol - lv).min(top_w * self.length * self.crown / 3.0);
            let mound_h = if top_w * self.length > 0.0 { 3.0 * extra / (top_w * self.length) } else { 0.0 };
            let y = (lv * (self.floor_y + cy) + extra * (self.floor_y + self.height() + mound_h / 4.0)) / (lv + extra).max(1e-9);
            (v3(0.0, y, self.mid_z), v3(top_w / 2.0, (self.height() + mound_h) / 2.0, self.length / 2.0))
        }
    }
}

/// The item's beds: each `[[container]]` with a hopper on its body, or its own `box`.
pub fn beds(item: &Value) -> Vec<Bed> {
    let mut out = vec![];
    for c in arr(item, "container") {
        let body = st(c, "body").to_string();
        let crown = numd(c, "crown", 0.0).max(0.0);
        if let Some(b) = c.get("box").filter(|b| b.is_object()) {
            let (hw, fy, ty, fz, rz) = (numd(b, "half_width", 1.0), numd(b, "floor_y", 1.0), numd(b, "top_y", 2.0), numd(b, "front_z", 0.0), numd(b, "rear_z", -4.0));
            let h = (ty - fy).max(0.05);
            out.push(Bed { body, section: vec![(0.0, hw), (h, hw)], floor_y: fy, length: (fz - rz).abs().max(0.05), mid_z: (fz + rz) / 2.0, crown });
            continue;
        }
        let Some(hp) = arr(item, "body").iter().find(|b| st(b, "name") == body).and_then(|b| arr(b, "shape").iter().find_map(|s| s.get("hopper").filter(|h| h.is_object()))) else { continue };
        let t = numd(hp, "thickness", 0.06).max(0.0);
        let (fw, rw) = ((numd(hp, "floor_half_width", 1.0) - t).max(0.05), (numd(hp, "rail_half_width", 1.1) - t).max(0.05));
        let fy = numd(hp, "floor_y", 1.0) + t;
        let ky = numd(hp, "knee_y", fy).max(fy);
        let ry = numd(hp, "rail_y", 2.0).max(ky + 0.01);
        let (fz, cz, lz) = (numd(hp, "front_z", 0.0), numd(hp, "chute_z", -4.0), numd(hp, "lip_z", -4.2));
        // the floor runs to the chute and the chute rises to the lip: take the length to halfway down the chute
        let rear = (cz + lz) / 2.0;
        let mut section = vec![(0.0, fw)];
        if ky > fy + 1e-6 { section.push((ky - fy, fw)); }
        section.push((ry - fy, rw));
        out.push(Bed { body, section, floor_y: fy, length: (fz - rear).abs().max(0.05), mid_z: (fz + rear) / 2.0, crown });
    }
    out
}

/// Where a load sits and the box standing for it (item frame, before any pose): in its body's bed when it has one (filled to the volume its
/// mass and density make), else at the body's centre of mass.
pub fn load_box(item: &Value, rig: &Rig, l: &Load) -> (V3, V3) {
    let (c, h) = match beds(item).into_iter().find(|b| b.body == l.body) {
        Some(b) => b.fill(l.mass / 1000.0 / l.density.max(0.1)),
        None => (rig.bodies.iter().find(|b| b.name == l.body).map_or(rig.com(), |b| b.com), v3(1.0, 0.4, 1.5)),
    };
    (c + l.nudge, h)
}

/// The rig for the item as the variant makes it.
pub fn rig(item: &Value, id: &str, v: &Variant) -> Rig {
    let set;
    let it = if v.set.is_empty() { item } else { set = apply_set(item, &v.set); &set };
    let mut r = Rig::from_item(it, id);
    // the game rates the springs on the empty machine at rest: a payload or a pose presses on springs sized without it
    if !v.pose.is_empty() || v.load.as_ref().is_some_and(|l| l.mass > 0.0) { r.rated = Some(crate::physics::rig::stance(&r).loads); }
    for (b, m, t) in &v.pose { r.move_body(b, m, *t); }
    if let Some(l) = v.load.as_ref().filter(|l| l.mass > 0.0) {
        let (c, h) = load_box(it, &r, l);
        let (m, t) = v.pose.iter().find(|p| p.0 == l.body).map_or((M3::ID, V3::ZERO), |p| (p.1, p.2));
        r.add_load("load", l.mass, m.mul_v(c) + t, h, &l.body);
    }
    r
}

pub fn report(item: &Value, id: &str, v: &Variant) -> Report { Report::new(rig(item, id, v)) }

/// A payload from words: tonnes ("18.5"), or "half", "full" (level with the rails) or "heaped" (to the crown) of the item's first bed at
/// `density` t/m3. None for "0", "empty", or a fill of an item with no bed.
pub fn load_from(item: &Value, spec: &str, density: f64) -> Result<Option<Load>, String> {
    let spec = spec.trim().to_lowercase();
    let bed = beds(item).into_iter().next();
    let fill = |f: &dyn Fn(&Bed) -> f64| bed.as_ref().map(|b| Load { body: b.body.clone(), mass: f(b) * density * 1000.0, density, nudge: V3::ZERO });
    Ok(match spec.as_str() {
        "" | "0" | "empty" | "none" => None,
        "half" => fill(&|b: &Bed| b.level() / 2.0),
        "full" => fill(&|b: &Bed| b.level()),
        "heaped" => fill(&|b: &Bed| b.heaped()),
        t => {
            let tonnes: f64 = t.trim_end_matches('t').trim().parse().map_err(|_| format!("payload {}: tonnes, or half, full or heaped", t))?;
            if tonnes <= 0.0 { return Ok(None); }
            let body = bed.map(|b| b.body).or_else(|| arr(item, "body").last().map(|b| st(b, "name").to_string())).unwrap_or_default();
            Some(Load { body, mass: tonnes * 1000.0, density, nudge: V3::ZERO })
        }
    })
}

/// What the variant changes, and the figures it moves against the item as it is, as Markdown.
pub fn markdown(base: &Report, cur: &Report, v: &Variant) -> String {
    if v.is_plain() { return String::new(); }
    let mut o = String::from("## As changed here\n\n");
    if let Some(l) = v.load.as_ref().filter(|l| l.mass > 0.0) {
        o.push_str(&format!("- payload {:.2} t in {} (at {:.1} t/m3)\n", l.mass / 1000.0, l.body, l.density));
    }
    for (k, val) in &v.set { o.push_str(&format!("- {} = {}\n", k, val)); }
    if !v.pose.is_empty() { o.push_str(&format!("- posed: {}\n", v.pose.iter().map(|p| p.0.as_str()).collect::<Vec<_>>().join(", "))); }
    let ch = super::report::changes(base, cur);
    if !ch.is_empty() {
        o.push_str("\n| figure | as it is | changed | |\n|---|---:|---:|---|\n");
        for c in &ch {
            let d = c.after - c.before;
            o.push_str(&format!("| {} | {:.*}{} | {:.*}{} | {}{:.*} {} |\n", c.label, c.dec, c.before, c.unit, c.dec, c.after, c.unit, if d > 0.0 { "+" } else { "" }, c.dec, d, match c.verdict() { 1 => "better", -1 => "worse", _ => "" }));
        }
    }
    o.push('\n');
    o
}

/// One tunable key.
#[derive(Clone, Debug)]
pub struct Knob {
    pub group: &'static str,
    /// the row it belongs to (a body or an axle), for keys every row has
    pub row: Option<String>,
    pub label: String,
    /// JSON pointer into the item
    pub path: String,
    /// as the item has it, or the default the physics takes
    pub value: f64,
    pub lo: f64,
    pub hi: f64,
    pub log: bool,
    /// shown as value x scale with unit (m/s shown as km/h)
    pub scale: f64,
    pub unit: &'static str,
    pub dec: usize,
    pub help: &'static str,
}

fn field<'a>(schema: Option<&'a Value>, table: &str, key: &str) -> Option<&'a Value> {
    schema?.get("tables")?.get(table)?.get("fields")?.as_array()?.iter().find(|f| f["key"] == key)
}

/// The keys worth tuning, with a range around each value (inside the schema's limits when given).
pub fn knobs(item: &Value, schema: Option<&Value>) -> Vec<Knob> {
    let rig = Rig::from_item(item, "");
    let mut out: Vec<Knob> = vec![];
    #[allow(clippy::too_many_arguments)]
    let mut add = |group: &'static str, row: Option<String>, label: &str, table: &str, key: &str, path: String, value: f64, lo: f64, hi: f64, log: bool, scale: f64, unit: &'static str, dec: usize, help: &'static str| {
        let f = field(schema, table, key);
        let (smin, smax) = (f.and_then(|f| f["min"].as_f64()).unwrap_or(f64::MIN), f.and_then(|f| f["max"].as_f64()).unwrap_or(f64::MAX));
        let lo = lo.min(value).max(smin);
        let hi = hi.max(value).min(smax);
        if !(hi > lo) || !value.is_finite() { return; }
        out.push(Knob { group, row, label: label.to_string(), path, value, lo, hi, log: log && lo > 0.0, scale, unit, dec, help });
    };
    // mass and balance: each body
    for (i, b) in arr(item, "body").iter().enumerate() {
        let name = st(b, "name").to_string();
        let m = numd(b, "mass", 1000.0);
        add("Mass", Some(name.clone()), "mass", "body", "mass", format!("/body/{}/mass", i), m, (m / 4.0).max(5.0), m * 4.0, true, 1.0, " kg", 0, "the body's mass");
        let c = rig.bodies.get(i).map_or(V3::ZERO, |x| x.com);
        for (k, (lab, v, span)) in [("CoM x (left)", c.x, 1.0), ("CoM y (up)", c.y, 1.5), ("CoM z (forward)", c.z, 3.0)].into_iter().enumerate() {
            add("Mass", Some(name.clone()), lab, "body", "center_of_mass", format!("/body/{}/center_of_mass/{}", i, k), v, v - span, v + span, false, 1.0, " m", 2, "where the body's mass sits, item frame");
        }
    }
    // springs and tyres: the one [wheels] table
    if let Some(w) = item.get("wheels").filter(|w| w.is_object()) {
        let t = |k: &str, d: f64| numd(w, k, d);
        add("Springs", None, "spring freq", "wheels", "suspension_freq", "/wheels/suspension_freq".into(), t("suspension_freq", 2.0), 0.4, 5.0, false, 1.0, " Hz", 2, "stiffness: sag = g / (2 pi f)^2");
        add("Springs", None, "spring damping", "wheels", "suspension_damping", "/wheels/suspension_damping".into(), t("suspension_damping", 0.6), 0.0, 1.5, false, 1.0, "", 2, "share of critical damping");
        add("Springs", None, "droop (max)", "wheels", "suspension_max", "/wheels/suspension_max".into(), t("suspension_max", 0.35), 0.0, 1.2, false, 1.0, " m", 3, "the strut at full droop");
        add("Springs", None, "bump (min)", "wheels", "suspension_min", "/wheels/suspension_min".into(), t("suspension_min", 0.0), 0.0, 1.0, false, 1.0, " m", 3, "the strut at full bump");
        if w.get("tyre_freq").is_some() {
            add("Springs", None, "tyre freq", "wheels", "tyre_freq", "/wheels/tyre_freq".into(), t("tyre_freq", 4.0), 1.0, 10.0, false, 1.0, " Hz", 2, "the tyre's own give");
            add("Springs", None, "tyre damping", "wheels", "tyre_damping", "/wheels/tyre_damping".into(), t("tyre_damping", 0.6), 0.0, 1.5, false, 1.0, "", 2, "");
        }
        let r = t("radius", 0.8);
        add("Tyres", None, "radius", "wheels", "radius", "/wheels/radius".into(), r, r * 0.7, r * 1.3, false, 1.0, " m", 3, "");
        add("Tyres", None, "friction", "wheels", "friction", "/wheels/friction".into(), t("friction", 1.0), 0.2, 2.5, false, 1.0, "", 2, "grip");
        add("Tyres", None, "grip along", "wheels", "longitudinal_friction", "/wheels/longitudinal_friction".into(), t("longitudinal_friction", 1.0), 0.2, 3.0, false, 1.0, "", 2, "a multiple of friction along the roll (pull, brakes)");
        add("Tyres", None, "grip across", "wheels", "lateral_friction", "/wheels/lateral_friction".into(), t("lateral_friction", 1.0), 0.2, 3.0, false, 1.0, "", 2, "a multiple of friction across it (cornering, side slopes)");
        add("Tyres", None, "rolling resist.", "wheels", "rolling_resistance", "/wheels/rolling_resistance".into(), t("rolling_resistance", 0.03), 0.0, 0.3, false, 1.0, "", 3, "");
    }
    // axles: where each stands
    for (i, a) in arr(item, "axle").iter().enumerate() {
        let name = st(a, "name").to_string();
        let (z, y, tr) = (numd(a, "z", 0.0), numd(a, "y", 0.8), numd(a, "track", 2.0));
        add("Axles", Some(name.clone()), "z (forward)", "axle", "z", format!("/axle/{}/z", i), z, z - 2.0, z + 2.0, false, 1.0, " m", 2, "moves the axle along the machine: its share of the load follows");
        add("Axles", Some(name.clone()), "y (up)", "axle", "y", format!("/axle/{}/y", i), y, y - 0.5, y + 0.5, false, 1.0, " m", 3, "the strut's top or the hub: the ride height");
        add("Axles", Some(name.clone()), "track", "axle", "track", format!("/axle/{}/track", i), tr, tr * 0.6, tr * 1.4, false, 1.0, " m", 2, "wheel centre to wheel centre: wider resists rolling");
    }
    // the drive
    let first = |k: &str| arr(item, k).first().filter(|d| d.is_object());
    let engines = arr(item, "engine");
    if let Some(d) = first("road_drive") {
        let p = |k: &str| format!("/road_drive/0/{}", k);
        let tq = numd(d, "engine_torque", 800.0);
        add("Drive", None, "engine torque", "road_drive", "engine_torque", p("engine_torque"), tq, tq / 3.0, tq * 3.0, true, 1.0, " Nm", 0, "peak torque");
        let df = numd(d, "differential_ratio", 25.0);
        add("Drive", None, "diff ratio", "road_drive", "differential_ratio", p("differential_ratio"), df, df / 2.5, df * 2.5, true, 1.0, "", 2, "higher pulls harder and tops out slower");
        if let Some(g) = d.get("gear_ratios").and_then(|g| g.as_array()).filter(|g| !g.is_empty()) {
            if let Some(g1) = g[0].as_f64() { add("Drive", None, "first gear", "road_drive", "gear_ratios", format!("/road_drive/0/gear_ratios/0"), g1, g1 / 2.0, g1 * 2.0, true, 1.0, "", 2, "gear_ratios[0]"); }
            if g.len() > 1 { if let Some(gl) = g[g.len() - 1].as_f64() { add("Drive", None, "top gear", "road_drive", "gear_ratios", format!("/road_drive/0/gear_ratios/{}", g.len() - 1), gl, gl / 2.0, gl * 2.0, true, 1.0, "", 2, "the last of gear_ratios"); } }
        }
        let bt = numd(d, "brake_torque", 3000.0);
        if bt > 0.0 { add("Drive", None, "brake torque", "road_drive", "brake_torque", p("brake_torque"), bt, bt / 4.0, bt * 4.0, true, 1.0, " Nm", 0, "on every wheel"); }
        else { add("Drive", None, "brake torque", "road_drive", "brake_torque", p("brake_torque"), bt, 0.0, 50000.0, false, 1.0, " Nm", 0, "on every wheel"); }
        let ms = numd(d, "max_speed", 15.0);
        add("Drive", None, "max speed", "road_drive", "max_speed", p("max_speed"), ms, ms / 2.0, ms * 2.0, false, 3.6, " km/h", 1, "stored in m/s");
        let sm = numd(d, "steer_max_deg", 35.0);
        add("Drive", None, "steer lock", "road_drive", "steer_max_deg", p("steer_max_deg"), sm, sm - 15.0, sm + 15.0, false, 1.0, "°", 1, "full lock");
        add("Drive", None, "limited slip", "road_drive", "limited_slip", p("limited_slip"), numd(d, "limited_slip", 1.1), 1.0, 5.0, false, 1.0, "", 2, "");
        if let Some((k, e)) = engines.iter().enumerate().find(|(_, e)| st(e, "name") == st(d, "engine")).or(engines.iter().enumerate().next()) {
            let rr = numd(e, "rated_rpm", 2200.0);
            add("Drive", None, "rated rpm", "engine", "rated_rpm", format!("/engine/{}/rated_rpm", k), rr, rr * 0.6, rr * 1.5, false, 1.0, " rpm", 0, "top of the rev range: top speed in each gear");
        }
    } else if let Some(d) = first("wheel_drive") {
        let rp = numd(d, "rimpull", 100000.0);
        add("Drive", None, "rimpull", "wheel_drive", "rimpull", "/wheel_drive/0/rimpull".into(), rp, rp / 3.0, rp * 3.0, true, 0.001, " kN", 1, "the rims' push at a stall");
        let ts = numd(d, "top_speed", 12.0);
        add("Drive", None, "top speed", "wheel_drive", "top_speed", "/wheel_drive/0/top_speed".into(), ts, ts / 2.0, ts * 2.0, false, 3.6, " km/h", 1, "stored in m/s");
        if let Some((k, e)) = engines.iter().enumerate().find(|(_, e)| st(e, "name") == st(d, "engine")).or(engines.iter().enumerate().next()) {
            if let Some(pw) = num(e, "power") { add("Drive", None, "power", "engine", "power", format!("/engine/{}/power", k), pw, pw / 3.0, pw * 3.0, true, 0.001, " kW", 0, "the pull falls off as power / speed"); }
        }
    } else if let Some(d) = first("hydrostatic_drive") {
        let rp = numd(d, "rimpull", 100000.0);
        add("Drive", None, "rimpull", "hydrostatic_drive", "rimpull", "/hydrostatic_drive/0/rimpull".into(), rp, rp / 3.0, rp * 3.0, true, 0.001, " kN", 1, "both belts at a stall");
        let ts = numd(d, "top_speed", 5.0);
        add("Drive", None, "top speed", "hydrostatic_drive", "top_speed", "/hydrostatic_drive/0/top_speed".into(), ts, ts / 2.0, ts * 2.0, false, 3.6, " km/h", 1, "stored in m/s");
    }
    if let Some(tp) = first("track_pair") {
        let p = |k: &str| format!("/track_pair/0/{}", k);
        add("Tracks", None, "friction", "track_pair", "friction", p("friction"), numd(tp, "friction", 1.0), 0.2, 2.5, false, 1.0, "", 2, "");
        add("Tracks", None, "grip along", "track_pair", "longitudinal_friction", p("longitudinal_friction"), numd(tp, "longitudinal_friction", 1.5), 0.2, 3.0, false, 1.0, "", 2, "");
        add("Tracks", None, "grip across", "track_pair", "lateral_friction", p("lateral_friction"), numd(tp, "lateral_friction", 0.75), 0.2, 3.0, false, 1.0, "", 2, "");
        let x = numd(tp, "x", 1.0);
        add("Tracks", None, "x (half gauge)", "track_pair", "x", p("x"), x, x * 0.6, x * 1.4, false, 1.0, " m", 2, "the belts' distance from the middle");
        let sp = numd(tp, "spacing", 0.5);
        add("Tracks", None, "spacing", "track_pair", "spacing", p("spacing"), sp, sp * 0.6, sp * 1.5, false, 1.0, " m", 3, "between stations: the belt's length on the ground");
    }
    if let Some(bt) = item.get("drawbar").filter(|d| d.is_object()).map(|d| numd(d, "brake_torque", 0.0)) {
        add("Towing", None, "drawbar brake_torque", "drawbar", "brake_torque", "/drawbar/brake_torque".into(), bt, if bt > 0.0 { bt / 4.0 } else { 0.0 }, if bt > 0.0 { bt * 4.0 } else { 50000.0 }, bt > 0.0, 1.0, " Nm", 0, "each wheel, when coupled");
    }
    out
}

/// Round a value to the decimals its knob shows (in the item's own units), so a written key reads cleanly.
pub fn tidy(k: &Knob, v: f64) -> f64 {
    let shown = v * k.scale;
    let p = 10f64.powi(k.dec as i32);
    (shown * p).round() / p / k.scale
}

/// The slot a pointer's tokens name: an array index that exists, or an object key (added when missing; a missing middle key becomes a table).
fn walk<'a>(v: &'a mut Value, toks: &[String]) -> Option<&'a mut Value> {
    let Some((t, rest)) = toks.split_first() else { return Some(v) };
    match v {
        Value::Array(a) => { let ix: usize = t.parse().ok()?; walk(a.get_mut(ix)?, rest) }
        Value::Object(o) => walk(o.entry(t.clone()).or_insert_with(|| if rest.is_empty() { Value::Null } else { json!({}) }), rest),
        _ => None,
    }
}

/// The item with the keys in `set` written (a missing key is added; a centre of mass the body lacks starts from the one the physics took).
pub fn apply_set(item: &Value, set: &BTreeMap<String, f64>) -> Value {
    let mut out = item.clone();
    let mut rig: Option<Rig> = None;
    for (path, v) in set {
        let toks: Vec<String> = path.split('/').skip(1).map(|t| t.replace("~1", "/").replace("~0", "~")).collect();
        if toks.is_empty() { continue; }
        // a body's missing centre of mass: fill it from the physics' own reading first
        if toks.len() == 4 && toks[0] == "body" && toks[2] == "center_of_mass" {
            if let Ok(bi) = toks[1].parse::<usize>() {
                if out["body"][bi].get("center_of_mass").and_then(|c| c.as_array()).map_or(true, |a| a.len() != 3) {
                    let r = rig.get_or_insert_with(|| Rig::from_item(item, ""));
                    if let Some(b) = r.bodies.get(bi) { out["body"][bi]["center_of_mass"] = json!([b.com.x, b.com.y, b.com.z]); }
                }
            }
        }
        if let Some(slot) = walk(&mut out, &toks) { *slot = json!(v); }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tipper() -> Value {
        json!({"name": "t",
            "body": [{"name": "chassis", "mass": 9000, "center_of_mass": [0.0, 1.0, -1.5]},
                     {"name": "bed", "mass": 2500, "shape": [{"hopper": {"floor_half_width": 1.06, "rail_half_width": 1.19, "floor_y": 1.48, "knee_y": 1.57, "rail_y": 2.66, "front_z": -1.18, "chute_z": -6.07, "lip_z": -6.32, "lip_rise": 0.03, "front_lean_deg": 1.0, "thickness": 0.06}}]}],
            "joint": [{"name": "tip", "kind": "hinge", "parent": "chassis", "child": "bed", "at": [0.0, 1.35, -6.12], "axis": [-1.0, 0.0, 0.0], "min_deg": 0, "max_deg": 48}],
            "container": [{"name": "bed", "body": "bed", "crown": 0.9, "load_rise": 0.0, "tip": "tip"}],
            "wheels": {"radius": 0.55, "suspension_max": 0.2, "suspension_freq": 2.0},
            "axle": [{"name": "f", "body": "chassis", "z": 0.0, "y": 0.5, "track": 2.06}, {"name": "m", "body": "chassis", "z": -3.85, "y": 0.35, "track": 1.84, "mount": "tyre"}, {"name": "r", "body": "chassis", "z": -5.22, "y": 0.35, "track": 1.84, "mount": "tyre"}],
            "bogie": [{"name": "tandem", "axles": ["m", "r"]}],
            "road_drive": [{"engine": "e", "axles": ["f", "m", "r"], "engine_torque": 2500, "gear_ratios": [12.0, 1.0], "brake_torque": 20000}], "engine": [{"name": "e"}]})
    }

    #[test]
    fn a_bed_fills_from_the_floor_and_heaps_to_its_crown() {
        let b = &beds(&tipper())[0];
        let lv = b.level();
        assert!(lv > 10.0 && lv < 14.0, "about 2.2 m x 1.1 m x 5 m inside: {}", lv);
        assert!(b.heaped() > lv);
        let (half, _) = b.fill(lv / 2.0);
        let (full, _) = b.fill(lv);
        let (heap, _) = b.fill(b.heaped());
        assert!(half.y < full.y && full.y < heap.y, "a fuller bed stands its load higher: {} {} {}", half.y, full.y, heap.y);
        assert!(half.y > b.floor_y && full.y < b.floor_y + b.height());
    }

    #[test]
    fn a_payload_loads_the_rear_and_a_tipped_bed_moves_it() {
        let it = tipper();
        let empty = super::report(&it, "t", &Variant::default());
        let load = Load { body: "bed".into(), mass: 16000.0, density: 1.6, nudge: V3::ZERO };
        let v = Variant { load: Some(load.clone()), ..Default::default() };
        let full = super::report(&it, "t", &v);
        assert!((full.stance.mass - empty.stance.mass - 16000.0).abs() < 1e-6);
        assert!(full.front_pct.unwrap() < empty.front_pct.unwrap(), "a load in the bed behind the cab moves the weight back");
        assert!(full.stance.h > empty.stance.h, "and up");
        // the bed tipped 40 degrees about its hinge at the back: the load rises and moves back
        let m = Quat::axis_angle(v3(-1.0, 0.0, 0.0), 40f64.to_radians()).matrix();
        let at = v3(0.0, 1.35, -6.12);
        let t = at - m.mul_v(at);
        let tipped = super::report(&it, "t", &Variant { load: Some(load), pose: vec![("bed".into(), m, t)], ..Default::default() });
        assert!(tipped.stance.com.y > full.stance.com.y && tipped.stance.com.z < full.stance.com.z, "{:?} {:?}", tipped.stance.com, full.stance.com);
    }

    #[test]
    fn knobs_stay_in_the_schema_and_set_writes_keys() {
        let it = tipper();
        let schema = json!({"tables": {"wheels": {"fields": [{"key": "suspension_freq", "min": 0.1, "max": 20}, {"key": "friction", "min": 0.1, "max": 3}]}}});
        let k = knobs(&it, Some(&schema));
        let f = k.iter().find(|k| k.path == "/wheels/suspension_freq").unwrap();
        assert!(f.lo >= 0.1 && f.hi <= 20.0 && (f.value - 2.0).abs() < 1e-9);
        assert!(k.iter().any(|k| k.path == "/body/1/center_of_mass/2"), "a body without a centre of mass can still be tuned");
        let mut set = BTreeMap::new();
        set.insert("/wheels/suspension_freq".to_string(), 2.4);
        set.insert("/body/1/center_of_mass/2".to_string(), -4.0);
        set.insert("/road_drive/0/gear_ratios/0".to_string(), 10.0);
        let out = apply_set(&it, &set);
        assert_eq!(out["wheels"]["suspension_freq"], json!(2.4));
        assert_eq!(out["road_drive"][0]["gear_ratios"][0], json!(10.0));
        let c = out["body"][1]["center_of_mass"].as_array().unwrap();
        assert_eq!(c.len(), 3);
        assert_eq!(c[2], json!(-4.0));
        assert!(it["body"][1].get("center_of_mass").is_none(), "the item itself is left alone");
    }
}
