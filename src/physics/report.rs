//! What the item's figures add up to at a standstill and on paper: mass and balance, each wheel's load and spring, when it tips or slides,
//! what the drive pulls in each gear, how tight it turns; and the flags a builder would want to hear about. Text for the command line and
//! agents (`markdown`), the same rows for the Physics tab.
use super::rig::*;
use std::f64::consts::PI;

#[derive(Clone, Debug)]
pub struct Fact { pub label: String, pub value: String, pub note: String }
fn fact(label: &str, value: String, note: &str) -> Fact { Fact { label: label.into(), value, note: note.into() } }

#[derive(Clone, Debug)]
pub struct WheelRow { pub label: String, pub mount: Mount, pub load: f64, pub share: f64, pub sag_mm: Option<f64>, pub travel_pct: Option<f64>, pub room: Option<f64>, pub tyre_mm: Option<f64>, pub steers: bool, pub driven: bool }

#[derive(Clone, Debug)]
pub struct GearRow { pub name: String, pub ratio: f64, pub overall: f64, pub kmh: f64, pub capped: bool, pub force: f64, pub per_weight: f64, pub grade_pct: f64, pub limit: &'static str }

/// Tip angles (degrees) about the support polygon's edges, from the centre of mass straight out each way, and the lateral g that tips it.
#[derive(Clone, Debug, Default)]
pub struct Tip { pub left: f64, pub right: f64, pub fwd: f64, pub back: f64, pub lat_g: f64, pub slide_side: Option<f64>, pub polygon: Vec<(f64, f64)> }

/// One figure to compare between two reports: `better` is +1 when more is better, -1 when less is, 0 when neither.
#[derive(Clone, Debug)]
pub struct KeyFig { pub label: String, pub value: f64, pub unit: &'static str, pub dec: usize, pub better: i8 }

/// A figure that differs between two reports: (label, before, after, unit, decimals, better).
#[derive(Clone, Debug)]
pub struct Change { pub label: String, pub before: f64, pub after: f64, pub unit: &'static str, pub dec: usize, pub better: i8 }

impl Change {
    /// +1 when the change is for the better, -1 for the worse, 0 when it is neither.
    pub fn verdict(&self) -> i8 { let d = self.after - self.before; if self.better == 0 || d == 0.0 { 0 } else if (d > 0.0) == (self.better > 0) { 1 } else { -1 } }
}

/// The figures that changed from `base` to `cur` (by more than their last shown decimal), in `cur`'s order; figures only one has are listed too.
pub fn changes(base: &Report, cur: &Report) -> Vec<Change> {
    let mut out = vec![];
    for k in &cur.key {
        let Some(b) = base.key.iter().find(|x| x.label == k.label) else { continue };
        let tol = 0.5 * 10f64.powi(-(k.dec as i32));
        if (k.value - b.value).abs() >= tol && (k.value.is_finite() || b.value.is_finite()) {
            out.push(Change { label: k.label.clone(), before: b.value, after: k.value, unit: k.unit, dec: k.dec, better: k.better });
        }
    }
    out
}

#[derive(Clone, Debug)]
pub struct Report {
    pub rig: Rig,
    pub stance: Stance,
    pub wheels: Vec<WheelRow>,
    /// each line's name and load, N, front first
    pub lines: Vec<(String, f64)>,
    pub front_pct: Option<f64>,
    pub left_pct: f64,
    pub tip: Tip,
    pub balance: Vec<Fact>,
    pub stability: Vec<Fact>,
    pub drive: Vec<Fact>,
    pub gears: Vec<GearRow>,
    pub flags: Vec<String>,
    /// the figures a change is judged by (see `changes`)
    pub key: Vec<KeyFig>,
}

/// Convex hull of plan points (x, z), counter-clockwise.
pub fn hull(mut p: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    p.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    p.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9);
    if p.len() < 3 { return p; }
    let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0);
    let mut lo: Vec<(f64, f64)> = vec![];
    for &q in &p { while lo.len() >= 2 && cross(lo[lo.len() - 2], lo[lo.len() - 1], q) <= 0.0 { lo.pop(); } lo.push(q); }
    let mut up: Vec<(f64, f64)> = vec![];
    for &q in p.iter().rev() { while up.len() >= 2 && cross(up[up.len() - 2], up[up.len() - 1], q) <= 0.0 { up.pop(); } up.push(q); }
    lo.pop(); up.pop(); lo.extend(up); lo
}

/// How far from `c` along direction `d` the polygon's edge is (None when `c` is outside it or it is not a polygon).
pub fn reach(poly: &[(f64, f64)], c: (f64, f64), d: (f64, f64)) -> Option<f64> {
    if poly.len() < 2 { return None; }
    let mut best: Option<f64> = None;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let e = (b.0 - a.0, b.1 - a.1);
        let den = d.0 * e.1 - d.1 * e.0;
        if den.abs() < 1e-12 { continue; }
        let t = ((a.0 - c.0) * e.1 - (a.1 - c.1) * e.0) / den;
        let u = ((a.0 - c.0) * d.1 - (a.1 - c.1) * d.0) / den;
        if t >= 0.0 && (-1e-9..=1.0 + 1e-9).contains(&u) { best = Some(best.map_or(t, |x: f64| x.max(t))); }
    }
    // inside a convex polygon the ray meets the boundary once going out (and possibly at the start when on an edge): take the far one
    best
}

fn deg(r: f64) -> f64 { r * 180.0 / PI }

impl Report {
    pub fn new(rig: Rig) -> Report {
        let s = stance(&rig);
        let w = s.mass * G;
        let mut flags: Vec<String> = vec![];
        for n in &rig.notes { if n.contains("center_of_mass") { flags.push(format!("{}; the game may differ from what is drawn.", n)); } }

        // wheels and their springs: a spring rated on another load (the empty machine) sags in proportion to what it carries now
        let rated = rig.rated.as_ref().filter(|r| r.len() == rig.wheels.len());
        let rate_on = |i: usize| -> f64 { rated.map_or(s.loads[i], |r| r[i]).max(1.0) };
        let sag_of = |i: usize| -> f64 { let t = &rig.wheels[i].tyre; t.sag() * if rated.is_some() { s.loads[i] / rate_on(i) } else { 1.0 } };
        let wheels: Vec<WheelRow> = rig.wheels.iter().enumerate().map(|(i, wh)| {
            let n = s.loads[i];
            let t = &wh.tyre;
            let (sag_mm, travel_pct, room) = if wh.mount == Mount::Strut && n > 0.0 {
                let sag = sag_of(i).min(t.travel());
                let k = rate_on(i) / G * (2.0 * PI * t.freq).powi(2);
                (Some(sag * 1000.0), if t.travel() > 0.0 { Some(100.0 * sag / t.travel()) } else { None }, Some(((t.travel() - sag).max(0.0)) * k))
            } else { (None, None, None) };
            let tyre_mm = if n > 0.0 && t.tyre_freq.is_some() { Some((t.tyre_sag() * if rated.is_some() { n / rate_on(i) } else { 1.0 }).min((t.radius - t.rim).max(0.0)) * 1000.0) } else { None };
            WheelRow { label: wh.label.clone(), mount: wh.mount, load: n, share: if w > 0.0 { n / w } else { 0.0 }, sag_mm, travel_pct, room, tyre_mm, steers: wh.steers, driven: wh.driven }
        }).collect();
        let lines: Vec<(String, f64)> = rig.lines.iter().enumerate().map(|(li, l)| (l.0.clone(), rig.wheels.iter().enumerate().filter(|(_, x)| x.line == li).map(|(i, _)| s.loads[i]).sum())).collect();
        let left: f64 = rig.wheels.iter().enumerate().filter(|(_, x)| x.side > 0.0).map(|(i, _)| s.loads[i]).sum::<f64>() + if s.jack_load > 0.0 { s.jack_load / 2.0 } else { 0.0 };
        let left_pct = if w > 0.0 { 100.0 * left / w } else { 50.0 };
        // front: what the lines ahead of the middle of the wheelbase carry (the front axle on a two-line machine, the front half of a track)
        let front_pct = if lines.len() >= 2 && w > 0.0 {
            let zf = rig.lines.first().unwrap().1; let zr = rig.lines.last().unwrap().1; let mid = (zf + zr) / 2.0;
            Some(100.0 * rig.lines.iter().zip(&lines).filter(|(l, _)| l.1 > mid + 1e-6).map(|(_, x)| x.1).sum::<f64>() / w)
        } else { None };
        let mut balance = vec![
            fact("Mass", format!("{:.0} kg", s.mass), "the bodies (a wheel's mass is only its spin inertia)"),
            fact("Centre of mass", format!("x {:.2}  y {:.2}  z {:.2}", s.com.x, s.com.y, s.com.z), "item frame: x left, y up, z forward"),
        ];
        if !rig.wheels.is_empty() { balance.push(fact("Height above ground", format!("{:.2} m", s.h), "ground under the wheels at rest")); }
        if let Some(fp) = front_pct { balance.push(fact("Front / rear", format!("{:.0} / {:.0}", fp, 100.0 - fp), if rig.tracked() { "the track's front half against its rear half" } else { "lines ahead of the wheelbase's middle" })); }
        balance.push(fact("Left / right", format!("{:.1} / {:.1}", left_pct, 100.0 - left_pct), ""));
        if s.jack_load > 0.0 { balance.push(fact("On its jack", format!("{:.1} kN ({:.0}%)", s.jack_load / 1000.0, 100.0 * s.jack_load / w.max(1.0)), "a towed item standing uncoupled")); }
        if rig.tracked() {
            if let Some(tp) = rig.wheels.iter().find(|x| x.mount == Mount::Track) {
                let n = rig.wheels.iter().filter(|x| x.mount == Mount::Track && x.side > 0.0).count();
                let zs: Vec<f64> = rig.wheels.iter().filter(|x| x.mount == Mount::Track).map(|x| x.hard.z).collect();
                let len = zs.iter().cloned().fold(f64::MIN, f64::max) - zs.iter().cloned().fold(f64::MAX, f64::min) + tp.tyre.radius;
                let area = 2.0 * tp.tyre.width * len;
                balance.push(fact("Ground pressure", format!("{:.0} kPa", w / area / 1000.0), &format!("its weight over two {:.2} m wide tracks {:.2} m long ({} stations)", tp.tyre.width, len, n)));
                let (f, b) = (wheels.iter().find(|x| x.label == "TL1").map_or(0.0, |x| x.load), wheels.iter().rev().find(|x| x.label.starts_with("TL")).map_or(0.0, |x| x.load));
                if b > 0.0 && f / b > 2.5 { flags.push(format!("The front track stations carry {:.1} x the rear: nose-heavy, it digs in going forward.", f / b)); }
                if f > 0.0 && b / f > 2.5 { flags.push(format!("The rear track stations carry {:.1} x the front: tail-heavy, the nose lifts going over a crest.", b / f)); }
            }
        }
        if let Some(fp) = front_pct {
            if !rig.tracked() && rig.artic.is_none() && matches!(rig.drive, Drive::Road(_)) {
                if fp < 20.0 { flags.push(format!("The front axle carries {:.0}% empty: under ~20% the steering goes light (it washes out on climbs and under power).", fp)); }
                if fp > 70.0 { flags.push(format!("The front axle carries {:.0}% empty: over ~70% it ploughs straight on in turns.", fp)); }
            }
        }
        if (left_pct - 50.0).abs() > 3.0 { flags.push(format!("Left/right split {:.1}/{:.1}: the centre of mass is {:.0} mm off centre.", left_pct, 100.0 - left_pct, s.com.x.abs() * 1000.0)); }
        let lifted: Vec<String> = wheels.iter().filter(|x| x.load <= 0.0).map(|x| x.label.clone()).collect();
        if !lifted.is_empty() && !rig.wheels.is_empty() { flags.push(format!("At rest on level ground {} carr{} nothing: the centre of mass is outside the wheels it should stand on.", lifted.join(", "), if lifted.len() == 1 { "ies" } else { "y" })); }
        if rig.lines.len() > 2 && !rig.tracked() { flags.push(format!("{} axle lines: their shares here are a plate on equal springs; how the game spreads a load over more than two lines is not measured.", rig.lines.len())); }

        // stability: the support polygon (an oscillating axle stands on its pin) and how far the centre of mass is from its edge each way
        let mut tip = Tip::default();
        let mut stability = vec![];
        if !rig.wheels.is_empty() && s.h > 0.0 {
            let mut pts: Vec<(f64, f64)> = s.supports.iter().map(|x| (x.x, x.z)).collect();
            if let Some(j) = rig.jack { pts.push((j.x, j.z)); }
            let poly = hull(pts);
            let c = (s.com.x, s.com.z);
            let ang = |d: (f64, f64)| reach(&poly, c, d).map_or(0.0, |r| deg((r / s.h).atan()));
            tip = Tip { left: ang((1.0, 0.0)), right: ang((-1.0, 0.0)), fwd: ang((0.0, 1.0)), back: ang((0.0, -1.0)), lat_g: 0.0, slide_side: None, polygon: poly.clone() };
            let mut side_note = "about the outer wheels";
            if let (Some(_a), true) = (&rig.artic, rig.halves > 1) {
                // each half rolls on its own wheels about the articulation: the lower of the halves is the machine's
                let (mut l, mut r) = (f64::MAX, f64::MAX);
                for h in 0..rig.halves {
                    let (hm, hc) = rig.half_mass_com(h);
                    let xs: Vec<f64> = s.supports.iter().filter(|x| x.half == h).map(|x| x.x).collect();
                    if hm <= 0.0 || xs.is_empty() { continue; }
                    let gy: f64 = rig.wheels.iter().filter(|x| x.half == h).map(|x| x.contact_rest().y).sum::<f64>() / rig.wheels.iter().filter(|x| x.half == h).count().max(1) as f64;
                    let hh = hc.y - gy;
                    if hh <= 0.0 { continue; }
                    let xl = xs.iter().cloned().fold(f64::MIN, f64::max); let xr = xs.iter().cloned().fold(f64::MAX, f64::min);
                    l = l.min(deg(((xl - hc.x).max(0.0) / hh).atan())); r = r.min(deg(((hc.x - xr).max(0.0) / hh).atan()));
                }
                if l < f64::MAX { tip.left = l; tip.right = r; side_note = "each half on its own wheels (they roll apart at the articulation)"; }
            }
            tip.lat_g = tip.left.min(tip.right).to_radians().tan();
            let mu_lat = rig.wheels.iter().map(|x| x.tyre.mu_lat()).fold(f64::MAX, f64::min);
            let slide = deg(mu_lat.atan());
            if slide < tip.left.min(tip.right) { tip.slide_side = Some(slide); }
            stability.push(fact("Side slope it tips on", format!("{:.0}° left, {:.0}° right", tip.left, tip.right), side_note));
            stability.push(fact("Lateral g to tip", format!("{:.2} g", tip.lat_g), "on level ground, rigid springs (soft springs lean it over sooner)"));
            stability.push(fact("Nose down / up", format!("{:.0}° / {:.0}°", tip.fwd, tip.back), "slope that pitches it over forward / backward"));
            stability.push(fact("Slides sideways at", format!("{:.0}°", slide), &format!("tyre lateral grip {:.2} (ground grip taken as 1)", mu_lat)));
            if let Some(sl) = tip.slide_side { stability.push(fact("On a side slope", format!("slides at {:.0}° before it tips", sl), "")); }
            if rig.wheels.iter().any(|x| x.osc_roll_max.is_some()) { stability.push(fact("Oscillating axle", "stands on its pin".into(), "the support is a triangle until the axle meets its roll stop, as a real loader's")); }
            let ssf = tip.lat_g;
            if ssf > 1.6 && tip.slide_side.is_none() { flags.push(format!("It needs {:.1} g to tip: practically never rolls (pickups ~1.1-1.3, loaded trucks ~0.5-0.8). Raise the centre of mass if it should lean and lift a wheel.", ssf)); }
            if ssf < 0.6 { flags.push(format!("It tips at {:.2} g lateral ({:.0}° side slope): it may roll in hard turns or across slopes.", ssf, tip.left.min(tip.right))); }
            if tip.fwd < 25.0 || tip.back < 25.0 { flags.push(format!("It pitches over on a {:.0}° slope {}: a short wheelbase or a tall centre of mass.", tip.fwd.min(tip.back), if tip.fwd < tip.back { "nose down" } else { "nose up" })); }
        }
        // springs
        let strut: Vec<&Wheel> = rig.wheels.iter().filter(|x| x.mount == Mount::Strut).collect();
        // the strut that sags most (all of them alike unless the springs carry another load than they were rated on)
        let worst = rig.wheels.iter().enumerate().filter(|(i, x)| x.mount == Mount::Strut && s.loads[*i] > 0.0).map(|(i, _)| (i, sag_of(i))).fold(None, |a: Option<(usize, f64)>, b| match a { Some(x) if x.1 >= b.1 => Some(x), _ => Some(b) });
        if let (Some(w0), Some((wi, sag))) = (strut.first(), worst) {
            let t = &w0.tyre;
            let pct = if t.travel() > 0.0 { 100.0 * sag.min(t.travel()) / t.travel() } else { 0.0 };
            let why = if rated.is_some() { format!("springs rated on the empty machine at rest: {} carries {:.1}x its rated load", rig.wheels[wi].label, s.loads[wi] / rate_on(wi)) } else { "a spring sized to its load sags g / (2 pi f)^2 whatever the load".to_string() };
            stability.push(fact(if rated.is_some() { "Struts (most sag)" } else { "Struts" }, format!("{:.1} Hz, sag {:.0} mm of {:.0} mm travel ({:.0}%)", t.freq, sag.min(t.travel()) * 1000.0, t.travel() * 1000.0, pct), &why));
            if sag > t.travel() { flags.push(format!("The struts sag {:.0} mm but travel only {:.0} mm: {} sits on its bump stops standing still{}.", sag * 1000.0, t.travel() * 1000.0, rig.wheels[wi].label, if rated.is_some() { " with this load" } else { "" })); }
            else if pct > 60.0 { flags.push(format!("Sag is {:.0}% of the strut travel standing still: little bump travel left, it bottoms out loaded or over bumps. Raise suspension_freq or the travel.", pct)); }
            else if pct < 15.0 { flags.push(format!("Sag is only {:.0}% of the strut travel: the wheels have little droop to follow the ground. Lower suspension_freq or the travel if it skips over bumps.", pct)); }
            if t.freq > 3.0 { flags.push(format!("suspension_freq {} Hz is very stiff (cars 1-2 Hz, trucks 1.5-2.5 Hz).", t.freq)); }
        }

        // the drive
        let mut drive = vec![];
        let mut gears = vec![];
        // for the key figures
        let (mut k_first, mut k_brake, mut k_top, mut k_turn, mut k_rim): (Option<f64>, Option<f64>, Option<f64>, Option<f64>, Option<f64>) = (None, None, None, None, None);
        let driven_load: f64 = rig.wheels.iter().enumerate().filter(|(_, x)| x.driven).map(|(i, _)| s.loads[i]).sum();
        let mu = rig.wheels.iter().find(|x| x.driven).map_or(1.0, |x| x.tyre.mu_long());
        let rr = rig.wheels.iter().find(|x| x.driven).or(rig.wheels.first()).map_or(0.0, |x| x.tyre.rolling);
        let grip = mu * driven_load;
        // the steepest grade a pull F holds (rolling resistance against it), and the steepest the driven wheels' grip holds
        let grade_for = |f: f64| -> f64 { if w <= 0.0 { return 0.0; } let x = f / w / (1.0 + rr * rr).sqrt(); if x >= 1.0 { return f64::INFINITY; } ((x.asin() - rr.atan()).max(0.0)).tan() * 100.0 };
        let fd = if w > 0.0 { driven_load / w } else { 0.0 };
        // and never steeper than it can stand on before it tips over backwards
        let tip_grade = if tip.back > 0.0 { tip.back.to_radians().tan() * 100.0 } else { f64::INFINITY };
        let grip_grade = (((mu * fd - rr).max(0.0)) * 100.0).min(tip_grade);
        let grade_for = |f: f64| grade_for(f).min(grip_grade);
        let radius = rig.wheels.iter().find(|x| x.driven).or(rig.wheels.first()).map_or(0.5, |x| x.tyre.radius);
        match &rig.drive {
            Drive::Road(d) => {
                let (idle, rated) = rig.engine.as_ref().map_or((900.0, 2200.0), |e| (e.idle_rpm, e.rated_rpm));
                let tq = |rpm: f64| torque_at(d, idle, rated, rpm);
                let (pk, pk_rpm) = (0..=200).map(|i| { let r = idle + (rated - idle) * i as f64 / 200.0; (tq(r) * r * 2.0 * PI / 60.0, r) }).fold((0.0, idle), |a, b| if b.0 > a.0 { b } else { a });
                let tmax = (0..=100).map(|i| tq(idle + (rated - idle) * i as f64 / 100.0)).fold(0.0, f64::max);
                drive.push(fact("Engine", format!("{:.0} Nm peak, ~{:.0} kW ({:.0} hp) at {:.0} rpm", d.torque, pk / 1000.0, pk / 745.7, pk_rpm), &format!("idle {:.0}, rated {:.0} rpm; the curve read as a line through idle, peak and rated", idle, rated)));
                drive.push(fact("Power to weight", format!("{:.1} kg/kW", s.mass / (pk / 1000.0).max(1e-3)), "empty"));
                let dn: Vec<String> = { let mut v: Vec<String> = rig.wheels.iter().filter(|x| x.driven).map(|x| x.axle.clone()).collect(); v.dedup(); v };
                drive.push(fact("Driven", format!("{} ({:.0}% of the weight)", dn.join(", "), 100.0 * fd), if d.four_wd { "all axles" } else { "the steered axle is not driven" }));
                drive.push(fact("Grip limit", format!("{:.0} kN, climbs {:.0}%", grip / 1000.0, grip_grade), &format!("driven wheels' static load x friction x longitudinal_friction ({:.2})", mu)));
                for (i, g) in d.gears.iter().enumerate().map(|(i, g)| (format!("{}", i + 1), *g)).chain(d.reverse.iter().enumerate().map(|(i, g)| (format!("R{}", i + 1), *g))) {
                    let overall = g.abs() * d.diff;
                    let kmh = rated * 2.0 * PI / 60.0 / overall * radius * 3.6;
                    let f = tmax * overall / radius;
                    let (gr, limit) = if f > grip { (grip_grade, "grip") } else { (grade_for(f), "engine") };
                    gears.push(GearRow { name: i, ratio: g, overall, kmh: kmh.min(if d.max_speed > 0.0 { d.max_speed * 3.6 } else { f64::MAX }), capped: d.max_speed > 0.0 && kmh > d.max_speed * 3.6, force: f, per_weight: f / w.max(1.0), grade_pct: gr, limit });
                }
                if let Some(g1) = d.gears.first() {
                    let f1 = tmax * g1.abs() * d.diff / radius;
                    k_first = Some(f1 / w.max(1.0));
                    if f1 < 0.35 * w { flags.push(format!("First gear pulls only {:.2} x its weight: it struggles up steep grades loaded. A lower first gear or a higher differential_ratio helps.", f1 / w)); }
                    if f1 > 3.0 * grip && grip > 0.0 { flags.push(format!("First gear has {:.1} x the driven wheels' grip: full throttle in the low gears spins them.", f1 / grip)); }
                }
                if let Some(gl) = d.gears.last() {
                    let top = rated * 2.0 * PI / 60.0 / (gl.abs() * d.diff) * radius;
                    k_top = Some(top.min(if d.max_speed > 0.0 { d.max_speed } else { top }) * 3.6);
                    drive.push(fact("Top speed", format!("{:.0} km/h", (top.min(if d.max_speed > 0.0 { d.max_speed } else { top })) * 3.6), &format!("top gear at rated rpm {:.0} km/h, max_speed {:.0} km/h", top * 3.6, d.max_speed * 3.6)));
                    if d.max_speed > 0.0 && top < d.max_speed * 0.9 { flags.push(format!("Top gear reaches {:.0} km/h at rated rpm, under max_speed {:.0} km/h: the cap is never met.", top * 3.6, d.max_speed * 3.6)); }
                }
                let nw = rig.wheels.iter().filter(|x| x.mount != Mount::Track).count() as f64;
                let fb = nw * d.brake_torque / radius;
                k_brake = Some(fb / w.max(1.0));
                let mu_all = rig.wheels.iter().map(|x| x.tyre.mu_long()).fold(f64::MAX, f64::min);
                drive.push(fact("Brakes", format!("{:.2} g of brake, {:.2} g of grip", fb / w.max(1.0), mu_all), &format!("brake_torque {:.0} Nm on each of {:.0} wheels", d.brake_torque, nw)));
                if fb / w.max(1.0) < 0.3 { flags.push(format!("The brakes give only {:.2} g: long stops, and it rolls away on grades over ~{:.0}%.", fb / w, (fb / w).atan().tan() * 100.0)); }
                if let Some(fw) = rig.wheels.iter().find(|x| x.steers) {
                    let wb = rig.lines.first().map(|l| l.1).unwrap_or(0.0) - rig.lines.last().map(|l| l.1).unwrap_or(0.0);
                    if wb > 0.0 && d.steer_max_deg > 0.0 {
                        let r = wb / d.steer_max_deg.to_radians().tan();
                        let outer = ((r + fw.hard.x.abs()).powi(2) + wb * wb).sqrt();
                        k_turn = Some(2.0 * (outer + fw.tyre.width / 2.0));
                        drive.push(fact("Turning circle", format!("{:.1} m kerb to kerb", 2.0 * (outer + fw.tyre.width / 2.0)), &format!("wheelbase {:.2} m, lock {:.0}°", wb, d.steer_max_deg)));
                    }
                }
            }
            Drive::Wheel(d) => {
                let power = rig.engine.as_ref().and_then(|e| e.power).unwrap_or(0.0);
                if power > 0.0 { drive.push(fact("Engine", format!("{:.0} kW ({:.0} hp), {:.1} kg/kW", power / 1000.0, power / 745.7, s.mass / (power / 1000.0)), "empty")); }
                drive.push(fact("Rimpull", format!("{:.0} kN = {:.2} x the weight", d.rimpull / 1000.0, d.rimpull / w.max(1.0)), "the rims' push at a stall"));
                k_rim = Some(d.rimpull / w.max(1.0)); k_top = Some(d.top_speed * 3.6);
                drive.push(fact("Grip limit", format!("{:.0} kN, climbs {:.0}%", grip / 1000.0, grip_grade), &format!("driven wheels {:.0}% of the weight, friction {:.2}", 100.0 * fd, mu)));
                drive.push(fact("Top speed", format!("{:.0} km/h", d.top_speed * 3.6), "top_speed"));
                for kmh in [2.0, 5.0, 10.0, 15.0, 20.0, 30.0, 40.0, 50.0, 60.0] {
                    let v: f64 = kmh / 3.6;
                    if v > d.top_speed * 1.001 { break; }
                    let f = if power > 0.0 { d.rimpull.min(power / v) } else { d.rimpull };
                    let (gr, limit) = if f > grip { (grip_grade, "grip") } else { (grade_for(f), if power > 0.0 && power / v < d.rimpull { "power" } else { "rimpull" }) };
                    gears.push(GearRow { name: format!("{:.0} km/h", kmh), ratio: 0.0, overall: 0.0, kmh, capped: false, force: f, per_weight: f / w.max(1.0), grade_pct: gr, limit });
                }
                if d.rimpull > 3.0 * grip && grip > 0.0 { flags.push(format!("rimpull is {:.1} x the driven wheels' grip: full throttle spins them.", d.rimpull / grip)); }
            }
            Drive::Hydro(d) => {
                k_rim = Some(d.rimpull / w.max(1.0)); k_top = Some(d.top_speed * 3.6);
                drive.push(fact("Rimpull", format!("{:.0} kN = {:.2} x the weight", d.rimpull / 1000.0, d.rimpull / w.max(1.0)), if d.whole_machine { "both belts at a stall, sized to the whole machine" } else { "both belts at a stall" }));
                drive.push(fact("Grip limit", format!("{:.0} kN, climbs {:.0}%", grip / 1000.0, grip_grade), &format!("track grip {:.2}", mu)));
                drive.push(fact("Climbs", format!("{:.0}%{}", grade_for(d.rimpull.min(grip)), if grade_for(d.rimpull.min(grip)) >= tip_grade - 0.5 { " (it would tip over backwards first)" } else { "" }), "at a stall, the lower of rimpull and grip"));
                drive.push(fact("Top speed", format!("{:.1} km/h", d.top_speed * 3.6), "top_speed"));
                if d.rimpull > 2.0 * grip && grip > 0.0 { flags.push(format!("rimpull is {:.1} x the tracks' grip: the belts slip long before the drive stalls.", d.rimpull / grip)); }
                // pulling off on full grip: a pull of a x its weight rears it over the rear stations once a exceeds (half the track length) / (height of the centre of mass)
                let pull = d.rimpull.min(grip) / w.max(1.0);
                let tracks: Vec<f64> = rig.wheels.iter().filter(|x| x.mount == Mount::Track).map(|x| x.hard.z).collect();
                if let (Some(zf), Some(zb)) = (tracks.iter().copied().reduce(f64::max), tracks.iter().copied().reduce(f64::min)) {
                    let rear = s.com.z - zb;
                    if s.h > 0.0 && pull > rear / s.h && pull > 0.5 { flags.push(format!("It can pull off at {:.1} g (rimpull {:.0} kN, {:.1} x its weight), more than the {:.2} g that rocks it back over its rear stations: it rears and pitches when the levers go hard over.", pull, d.rimpull / 1000.0, d.rimpull / w.max(1.0), rear / s.h)); }
                    let _ = zf;
                }
            }
            Drive::None => {
                if !rig.wheels.is_empty() { drive.push(fact("Drive", "none".into(), "it only rolls (a trailer, or towed)")); }
                if rig.towed_brake > 0.0 && !rig.wheels.is_empty() {
                    let nw = rig.wheels.len() as f64;
                    let radius = rig.wheels.iter().map(|x| x.tyre.radius).sum::<f64>() / nw;
                    let fb = nw * rig.towed_brake / radius;
                    k_brake = Some(fb / w.max(1.0));
                    drive.push(fact("Brakes", format!("{:.2} g of its own weight", fb / w.max(1.0)), &format!("[drawbar] brake_torque {:.0} Nm on each of {:.0} wheels, when coupled", rig.towed_brake, nw)));
                }
            }
        }
        if let Some(a) = &rig.artic {
            drive.push(fact("Articulation", format!("{} steers {:.0}° each way, rolls {:.0}°", a.name, a.steer_max_deg, a.roll_max_deg), &format!("{:.0}°/s", a.steer_rate)));
            let front: Vec<&Wheel> = rig.wheels.iter().filter(|x| x.hard.z > a.at.z).collect();
            let rear: Vec<&Wheel> = rig.wheels.iter().filter(|x| x.hard.z <= a.at.z).collect();
            if !front.is_empty() && !rear.is_empty() && a.steer_max_deg > 0.0 {
                let lf = front.iter().map(|x| x.hard.z).sum::<f64>() / front.len() as f64 - a.at.z;
                let lr = a.at.z - rear.iter().map(|x| x.hard.z).sum::<f64>() / rear.len() as f64;
                let g = a.steer_max_deg.to_radians();
                let rf = (lr + lf * g.cos()) / g.sin();
                let rrr = (lf + lr * g.cos()) / g.sin();
                let tw = front.iter().map(|x| x.hard.x.abs()).fold(0.0, f64::max);
                k_turn = Some(2.0 * (rf.max(rrr) + tw + front[0].tyre.width / 2.0));
                drive.push(fact("Turning circle", format!("{:.1} m kerb to kerb", 2.0 * (rf.max(rrr) + tw + front[0].tyre.width / 2.0)), &format!("front axle on {:.1} m, rear on {:.1} m radius", rf, rrr)));
            }
        }
        // the key figures, for comparing two reports
        let mut key: Vec<KeyFig> = vec![];
        let mut kf = |label: &str, value: f64, unit: &'static str, dec: usize, better: i8| { if value.is_finite() { key.push(KeyFig { label: label.into(), value, unit, dec, better }); } };
        kf("Mass", s.mass / 1000.0, " t", 2, 0);
        if !rig.wheels.is_empty() { kf("Centre of mass height", s.h, " m", 2, -1); }
        kf("Centre of mass z (forward)", s.com.z, " m", 2, 0);
        kf("Centre of mass x (left)", s.com.x, " m", 2, 0);
        if let Some(fp) = front_pct { kf("Front share", fp, "%", 1, 0); }
        if !rig.wheels.is_empty() { kf("Left share", left_pct, "%", 1, 0); }
        for (n, l) in &lines { kf(&format!("Line {}", n), l / G / 1000.0, " t", 2, 0); }
        if s.jack_load > 0.0 { kf("On its jack", s.jack_load / G / 1000.0, " t", 2, 0); }
        if !tip.polygon.is_empty() {
            kf("Tips sideways at", tip.left.min(tip.right), "°", 1, 1);
            kf("Lateral g to tip", tip.lat_g, " g", 2, 1);
            kf("Pitches over at", tip.fwd.min(tip.back), "°", 1, 1);
        }
        if let (Some(w0), Some((_, sag))) = (strut.first(), worst) { kf("Strut sag", sag.min(w0.tyre.travel()) * 1000.0, " mm", 0, 0); if w0.tyre.travel() > 0.0 { kf("Strut travel used", 100.0 * sag.min(w0.tyre.travel()) / w0.tyre.travel(), "%", 0, -1); } }
        if driven_load > 0.0 { kf("Grip limit", grip / 1000.0, " kN", 0, 1); kf("Climbs on grip", grip_grade, "%", 0, 1); }
        if let Some(x) = k_first { kf("First gear pull / weight", x, "", 2, 0); }
        if let Some(x) = k_rim { kf("Rimpull / weight", x, "", 2, 0); }
        if let Some(x) = k_brake { kf("Brakes", x, " g", 2, 1); }
        if let Some(x) = k_top { kf("Top speed", x, " km/h", 0, 0); }
        if let Some(x) = k_turn { kf("Turning circle", x, " m", 1, -1); }
        Report { rig, stance: s, wheels, lines, front_pct, left_pct, tip, balance, stability, drive, gears, flags, key }
    }

    /// The report as Markdown, for the command line and agents.
    pub fn markdown(&self) -> String {
        let mut o = String::new();
        let r = &self.rig;
        o.push_str(&format!("# Physics: {} ({})\n\nAt a standstill on level ground, empty, worked out from the item alone (no game). Wheel loads and tip angles are mechanics; how the game reads the drive keys is an assumption where it was not measured.\n\n", if r.name.is_empty() { &r.id } else { &r.name }, r.id));
        let table = |o: &mut String, title: &str, f: &[Fact]| { if f.is_empty() { return; } o.push_str(&format!("## {}\n\n| | | |\n|---|---|---|\n", title)); for x in f { o.push_str(&format!("| {} | {} | {} |\n", x.label, x.value, x.note)); } o.push('\n'); };
        table(&mut o, "Balance", &self.balance);
        o.push_str("| body | mass kg | x | y | z | inertia from |\n|---|---:|---:|---:|---:|---|\n");
        for b in &r.bodies { o.push_str(&format!("| {}{} | {:.0} | {:.2} | {:.2} | {:.2} | {} |\n", b.name, if b.com_from_shapes { " (centre from its shapes)" } else { "" }, b.mass, b.com.x, b.com.y, b.com.z, b.inertia_from)); }
        o.push('\n');
        if !self.wheels.is_empty() {
            o.push_str("## Wheels\n\n| wheel | mount | load kN | share | sag mm | travel used | to bump stop kN | tyre gives mm | |\n|---|---|---:|---:|---:|---:|---:|---:|---|\n");
            let f = |x: Option<f64>, d: usize| x.map_or("-".to_string(), |v| format!("{:.*}", d, v));
            for w in &self.wheels {
                o.push_str(&format!("| {} | {:?} | {:.1} | {:.1}% | {} | {} | {} | {} | {}{} |\n", w.label, w.mount, w.load / 1000.0, w.share * 100.0, f(w.sag_mm, 0), w.travel_pct.map_or("-".into(), |p| format!("{:.0}%", p)), f(w.room.map(|x| x / 1000.0), 1), f(w.tyre_mm, 0), if w.steers { "steers " } else { "" }, if w.driven { "driven" } else { "" }));
            }
            o.push_str("\n| line | load kN |\n|---|---:|\n");
            for (n, l) in &self.lines { o.push_str(&format!("| {} | {:.1} |\n", n, l / 1000.0)); }
            o.push('\n');
        }
        table(&mut o, "Stability and springs", &self.stability);
        table(&mut o, "Drive", &self.drive);
        if !self.gears.is_empty() {
            let wheel = matches!(r.drive, Drive::Wheel(_));
            o.push_str(if wheel { "| speed | pull kN | pull / weight | climbs | limit |\n|---|---:|---:|---:|---|\n" } else { "| gear | ratio | overall | km/h at rated | pull kN | pull / weight | climbs | limit |\n|---|---:|---:|---:|---:|---:|---:|---|\n" });
            for g in &self.gears {
                let climb = if g.grade_pct.is_finite() { format!("{:.0}%", g.grade_pct) } else { "any".into() };
                if wheel { o.push_str(&format!("| {} | {:.0} | {:.2} | {} | {} |\n", g.name, g.force / 1000.0, g.per_weight, climb, g.limit)); }
                else { o.push_str(&format!("| {} | {:.2} | {:.1} | {:.0}{} | {:.0} | {:.2} | {} | {} |\n", g.name, g.ratio, g.overall, g.kmh, if g.capped { " (cap)" } else { "" }, g.force / 1000.0, g.per_weight, climb, g.limit)); }
            }
            o.push('\n');
        }
        o.push_str("## Flags\n\n");
        if self.flags.is_empty() { o.push_str("- none: the numbers are in the usual ranges.\n"); } else { for f in &self.flags { o.push_str(&format!("- {}\n", f)); } }
        o
    }
}

/// A road drive's engine torque at `rpm`: a line through idle, the peak and rated (the three `torque_curve` shares of `engine_torque`), nothing past rated.
pub fn torque_at(d: &RoadDrive, idle: f64, rated: f64, rpm: f64) -> f64 {
    if rpm > rated * 1.1 { return 0.0; }
    let x = ((rpm - idle) / (rated - idle).max(1.0)).clamp(0.0, 1.0);
    let f = if x <= d.peak_at { d.curve[0] + (d.curve[1] - d.curve[0]) * x / d.peak_at.max(1e-3) } else { d.curve[1] + (d.curve[2] - d.curve[1]) * (x - d.peak_at) / (1.0 - d.peak_at).max(1e-3) };
    let fade = if rpm > rated { 1.0 - (rpm - rated) / (rated * 0.1) } else { 1.0 };
    d.torque * f * fade
}

/// The report for an item.
pub fn report(item: &serde_json::Value, id: &str) -> Report { Report::new(Rig::from_item(item, id)) }

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn hull_and_reach() {
        let p = hull(vec![(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0), (0.0, 0.0)]);
        assert_eq!(p.len(), 4, "the middle point is not on the hull");
        assert!((reach(&p, (0.0, 0.0), (1.0, 0.0)).unwrap() - 1.0).abs() < 1e-9);
        assert!((reach(&p, (0.5, 0.0), (-1.0, 0.0)).unwrap() - 1.5).abs() < 1e-9);
    }

    #[test]
    fn a_truck_report_tips_and_pulls() {
        let it = json!({"name": "t", "body": [{"name": "c", "mass": 10000, "center_of_mass": [0.0, 1.5, -2.0], "inertia": [50000, 50000, 15000]}],
            "wheels": {"radius": 0.5, "suspension_max": 0.2, "suspension_freq": 2.0, "friction": 1.0},
            "axle": [{"name": "f", "z": 0.0, "y": 0.5, "track": 2.0}, {"name": "r", "z": -4.0, "y": 0.5, "track": 2.0, "mount": "tyre"}],
            "road_drive": [{"engine": "e", "axles": ["f", "r"], "engine_torque": 2000, "gear_ratios": [10.0, 5.0, 1.0], "differential_ratio": 4.0, "max_speed": 25, "brake_torque": 20000}],
            "engine": [{"name": "e", "idle_rpm": 600, "rated_rpm": 2000}]});
        let r = report(&it, "t");
        // h = 1.5 - ground; ground = hub (0.5 - 0.2 + 0.062 for the strut, 0.5 for the tyre) - radius
        assert!(r.stance.h > 1.0 && r.stance.h < 1.6, "{}", r.stance.h);
        assert!((r.tip.left - r.tip.right).abs() < 1e-6 && r.tip.left > 30.0 && r.tip.left < 40.0, "1 m half track over ~1.4 m: {}", r.tip.left);
        assert_eq!(r.front_pct.map(|x| x.round()), Some(50.0));
        assert_eq!(r.gears.len(), 4, "three gears and a reverse");
        assert!(r.gears[0].limit == "grip", "first gear spins the wheels: {:?}", r.gears[0]);
        assert!(r.markdown().contains("## Drive"));
    }
}
