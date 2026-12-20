//! A machine's ratings from its maker's sheet: the tare and its front share, GVM (ATM for a towed item), GCM and the axle ratings. They live
//! in the project (`physics.ratings`, kg), not the item: the game has no such keys. From them come the masses that give the tare and its
//! split, the payload GVM leaves, one spring set for the machine loaded to GVM, and how the item measures up (GCM's grade and brakes too).
//! The game has one `[wheels]` table for every axle and rates each spring on the empty machine at rest, so a spring set is shared and is sized
//! for the axle the payload loads most.
use super::math::*;
use super::report::Report;
use super::rig::*;
use super::variant::{self, Load, Variant};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::f64::consts::PI;

/// The keys, in the order they are shown and stored.
pub const KEYS: [&str; 6] = ["tare", "tare_front", "gvm", "gcm", "front_axle", "rear_axle"];

/// The maker's figures, kg; None where not given.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ratings {
    pub tare: Option<f64>,
    /// the tare's load on the front axle group (the lines ahead of the wheelbase's middle)
    pub tare_front: Option<f64>,
    pub gvm: Option<f64>,
    pub gcm: Option<f64>,
    pub front_axle: Option<f64>,
    pub rear_axle: Option<f64>,
}

impl Ratings {
    pub fn get(&self, k: &str) -> Option<f64> {
        match k { "tare" => self.tare, "tare_front" => self.tare_front, "gvm" => self.gvm, "gcm" => self.gcm, "front_axle" => self.front_axle, "rear_axle" => self.rear_axle, _ => None }
    }
    pub fn set(&mut self, k: &str, v: Option<f64>) {
        let v = v.filter(|x| x.is_finite() && *x > 0.0);
        match k { "tare" => self.tare = v, "tare_front" => self.tare_front = v, "gvm" => self.gvm = v, "gcm" => self.gcm = v, "front_axle" => self.front_axle = v, "rear_axle" => self.rear_axle = v, _ => {} }
    }
    pub fn from_json(v: &Value) -> Ratings { let mut r = Ratings::default(); for k in KEYS { r.set(k, v.get(k).and_then(Value::as_f64)); } r }
    pub fn to_json(&self) -> Value {
        let mut o = serde_json::Map::new();
        for k in KEYS { if let Some(x) = self.get(k) { o.insert(k.into(), json!(x.round())); } }
        Value::Object(o)
    }
    pub fn is_empty(&self) -> bool { KEYS.iter().all(|k| self.get(k).is_none()) }
    /// What a key is called on the sheet; a towed item's gross is its ATM.
    pub fn label(k: &str, towed: bool) -> &'static str {
        match k { "tare" => "Tare", "tare_front" => "Tare on the front", "gvm" => if towed { "ATM" } else { "GVM" }, "gcm" => "GCM", "front_axle" => "Front axle rating", "rear_axle" => "Rear axle rating", _ => "" }
    }
    pub fn help(k: &str, towed: bool) -> &'static str {
        match k {
            "tare" => "the machine empty, as its maker weighs it: the heaviest body takes the difference",
            "tare_front" => "how much of the tare the front axle group carries (a spec sheet's front split): the heaviest body's centre of mass moves to give it",
            "gvm" => if towed { "aggregate trailer mass: the most it may weigh loaded, its drawbar's share included" } else { "gross vehicle mass: the most it may weigh loaded" },
            "gcm" => "gross combination mass: the machine and what it tows together",
            "front_axle" => "the maker's rating for the front axle group",
            "rear_axle" => "the maker's rating for the rear axle group (all the lines behind the wheelbase's middle)",
            _ => "",
        }
    }
}

/// A towed item: one that stands on a jack uncoupled.
pub fn towed(rig: &Rig) -> bool { rig.jack.is_some() }

fn kf(rep: &Report, label: &str) -> Option<f64> { rep.key.iter().find(|k| k.label == label).map(|k| k.value) }

/// The front axle group's load, kg, and the rest's.
pub fn split(rep: &Report) -> Option<(f64, f64)> { rep.front_pct.map(|p| { let f = p / 100.0 * rep.stance.mass; (f, rep.stance.mass - f) }) }

/// The heaviest of the item's own bodies: its index in `[[body]]`, name and mass.
pub(crate) fn main_body(item: &Value, rig: &Rig) -> Option<(usize, String, f64, V3)> {
    let names: Vec<String> = item.get("body").and_then(Value::as_array).map_or(vec![], |a| a.iter().map(|b| b.get("name").and_then(Value::as_str).unwrap_or("").to_string()).collect());
    rig.bodies.iter().filter_map(|b| names.iter().position(|n| n == &b.name).map(|i| (i, b.name.clone(), b.mass, b.com))).fold(None, |a, b| match a { Some(x) if x.2 >= b.2 => Some(x), _ => Some(b) })
}

/// Key changes and what they do, to go into Tune.
#[derive(Clone, Debug, Default)]
pub struct Fit { pub set: BTreeMap<String, f64>, pub notes: Vec<String> }

/// The heaviest body's mass for the tare, and its centre of mass along the machine for the tare's front share. `base` is the keys already
/// changed (Tune), which the fit starts from.
pub fn fit_mass(item: &Value, id: &str, base: &BTreeMap<String, f64>, r: &Ratings) -> Result<Fit, String> {
    if r.tare.is_none() && r.tare_front.is_none() { return Err("Give the tare, the tare on the front, or both.".into()); }
    let it = variant::apply_set(item, base);
    let rig = Rig::from_item(&it, id);
    let (bi, name, m0, c0) = main_body(&it, &rig).ok_or("the item has no bodies")?;
    let total = rig.mass();
    let mut fit = Fit::default();
    let mut m = m0;
    if let Some(t) = r.tare {
        m = (m0 + t - total).round();
        if m < 0.1 * m0 || m <= 0.0 { return Err(format!("A tare of {:.2} t leaves {} only {:.0} kg: the other bodies already weigh {:.2} t.", t / 1000.0, name, m, (total - m0) / 1000.0)); }
        if (m - m0).abs() >= 1.0 {
            fit.set.insert(format!("/body/{}/mass", bi), m);
            fit.notes.push(format!("{}'s mass {:.0} to {:.0} kg gives a tare of {:.2} t.", name, m0, m, t / 1000.0));
        } else { fit.notes.push(format!("The tare is already {:.2} t.", t / 1000.0)); }
    }
    if let Some(tf) = r.tare_front {
        let gross = total - m0 + m;
        if tf <= 0.0 || tf >= gross { return Err(format!("{:.2} t on the front is not part of a {:.2} t tare.", tf / 1000.0, gross / 1000.0)); }
        let path = format!("/body/{}/center_of_mass/2", bi);
        let front_at = |z: f64| -> Option<f64> {
            let mut s = base.clone();
            s.extend(fit.set.iter().map(|(k, v)| (k.clone(), *v)));
            s.insert(path.clone(), z);
            let rep = variant::report(item, id, &Variant { set: s, ..Default::default() });
            // a centre of mass outside the wheels tips it: the loads no longer add up to the weight, and the split means nothing
            let carried: f64 = rep.lines.iter().map(|l| l.1).sum::<f64>() + rep.stance.jack_load;
            if (carried - rep.stance.mass * G).abs() > 0.01 * rep.stance.mass * G { return None; }
            split(&rep).map(|x| x.0)
        };
        let zs: Vec<f64> = rig.lines.iter().map(|l| l.1).collect();
        if zs.len() < 2 { return Err("It needs a front and a rear axle line to split the tare over.".into()); }
        // between the axle lines: the heaviest body's centre of mass on the front axle puts the most on it that it can stand
        let (zmin, zmax) = (zs.iter().copied().fold(f64::MAX, f64::min), zs.iter().copied().fold(f64::MIN, f64::max));
        let (zmin, zmax) = { let (mut a, mut b) = (zmin, zmax); while front_at(a).is_none() && a < b { a += 0.05 * (zmax - zmin); } while front_at(b).is_none() && b > a { b -= 0.05 * (zmax - zmin); } (a, b) };
        let (fl, fh) = (front_at(zmin).ok_or("no front axle group")?, front_at(zmax).ok_or("no front axle group")?);
        if tf < fl.min(fh) || tf > fl.max(fh) { return Err(format!("No centre of mass for {} puts {:.2} t on the front ({:.2} to {:.2} t can be had).", name, tf / 1000.0, fl.min(fh) / 1000.0, fl.max(fh) / 1000.0)); }
        let (mut lo, mut hi) = (zmin, zmax);
        for _ in 0..50 { let mid = 0.5 * (lo + hi); match front_at(mid) { Some(f) if (f < tf) == (fl < fh) => lo = mid, Some(_) => hi = mid, None => break } }
        let z = (0.5 * (lo + hi) * 100.0).round() / 100.0;
        if (z - c0.z).abs() >= 0.005 {
            fit.set.insert(path, z);
            fit.notes.push(format!("{}'s centre of mass z {:.2} to {:.2} m puts {:.2} t of the tare on the front.", name, c0.z, z, tf / 1000.0));
        } else { fit.notes.push(format!("The front already carries {:.2} t of the tare.", tf / 1000.0)); }
    }
    Ok(fit)
}

/// The payload that brings the item to GVM (ATM), in its first bed at `density`, or on its heaviest body without one. None without a GVM, or
/// when the item already weighs that much empty.
pub fn to_gvm(item: &Value, id: &str, base: &BTreeMap<String, f64>, r: &Ratings, density: f64) -> Option<Load> {
    let gvm = r.gvm?;
    let it = variant::apply_set(item, base);
    let rig = Rig::from_item(&it, id);
    let pay = gvm - rig.mass();
    if pay <= 1.0 { return None; }
    let body = variant::beds(&it).into_iter().next().map(|b| b.body).or_else(|| main_body(&it, &rig).map(|b| b.1))?;
    Some(Load { body, mass: pay, density, nudge: V3::ZERO })
}

/// One spring set for the machine loaded to GVM, and each axle line's figures with it.
#[derive(Clone, Debug, Default)]
pub struct SpringFit { pub set: BTreeMap<String, f64>, pub notes: Vec<String>, pub lines: Vec<String> }

/// The band the most loaded spring should sag into at GVM: a share of the strut travel, or of the tyre's sidewall where the tyre is the spring
/// (a `tyre` axle). Under it the springs are stiffer than they need be; over it they are near the bump stops (or the rim) loaded.
pub const STRUT_BAND: (f64, f64) = (0.3, 0.6);
pub const TYRE_BAND: (f64, f64) = (0.08, 0.18);
/// The share of critical damping a loaded spring keeps at least.
pub const LADEN_DAMPING: f64 = 0.4;

/// Springs for GVM. The game rates every spring on the empty machine at rest and frequency-sizes it, so a loaded spring sags by its load over
/// its rated load. A frequency that leaves the most loaded strut (or tyre) outside its band at GVM is set to the band's edge; one inside it is
/// kept. Damping is raised (never lowered) so the loaded ride keeps `LADEN_DAMPING` of critical.
pub fn springs(item: &Value, id: &str, base: &BTreeMap<String, f64>, r: &Ratings, density: f64) -> Result<SpringFit, String> {
    if r.gvm.is_none() { return Err(format!("Give the {} first.", if towed(&Rig::from_item(item, id)) { "ATM" } else { "GVM" })); }
    let load = to_gvm(item, id, base, r, density).ok_or("The item already weighs its GVM empty: there is no payload to spring for.")?;
    let laden = variant::rig(item, id, &Variant { set: base.clone(), load: Some(load.clone()), pose: vec![] });
    let st = stance(&laden);
    let rated = laden.rated.clone().unwrap_or_else(|| st.loads.clone());
    let ratio = |i: usize| st.loads[i] / rated[i].max(1.0);
    let worst = |m: Mount| laden.wheels.iter().enumerate().filter(|(i, w)| w.mount == m && st.loads[*i] > 0.0).map(|(i, _)| (i, ratio(i))).fold(None, |a: Option<(usize, f64)>, b| match a { Some(x) if x.1 >= b.1 => Some(x), _ => Some(b) });
    let t0 = laden.wheels.first().map(|w| w.tyre.clone()).ok_or("the item has no wheels")?;
    let round = |x: f64, step: f64| ((x / step).round() * step * 1e6).round() / 1e6;
    // a frequency for a spring that sags `share` of `room` at `ratio` x its rated load
    let freq_for = |ratio: f64, share: f64, room: f64| (G * ratio / (share * room)).sqrt() / (2.0 * PI);
    let mut fit = SpringFit::default();
    fit.notes.push(format!("At GVM {:.2} t: {:.2} t of payload in {}.", r.gvm.unwrap_or(0.0) / 1000.0, load.mass / 1000.0, load.body));
    let (mut f_new, mut tf_new) = (t0.freq, t0.tyre_freq);
    if let Some((wi, rmax)) = worst(Mount::Strut) {
        let travel = t0.travel();
        if travel > 0.0 {
            let share = |f: f64| G / (2.0 * PI * f).powi(2) * rmax / travel;
            let now = share(t0.freq);
            f_new = if now > STRUT_BAND.1 { round(freq_for(rmax, STRUT_BAND.1, travel).min(6.0), 0.05) } else if now < STRUT_BAND.0 { round(freq_for(rmax, STRUT_BAND.0, travel).max(0.5), 0.05) } else { t0.freq };
            let z = round((LADEN_DAMPING * rmax.sqrt()).max(t0.damping).min(1.5), 0.05);
            if (f_new - t0.freq).abs() > 0.02 { fit.set.insert("/wheels/suspension_freq".into(), f_new); }
            if z > t0.damping + 0.02 { fit.set.insert("/wheels/suspension_damping".into(), z); }
            let said = if (f_new - t0.freq).abs() > 0.02 { format!("{:.2} Hz (was {:.2}) sags it to {:.0}%", f_new, t0.freq, 100.0 * share(f_new)) } else { format!("{:.2} Hz already sags it to {:.0}%, inside {:.0} to {:.0}%", t0.freq, 100.0 * now, STRUT_BAND.0 * 100.0, STRUT_BAND.1 * 100.0) };
            fit.notes.push(format!("{} carries {:.1}x its rated load at GVM: {} of its {:.0} mm travel; damping {:.2}{}.", laden.wheels[wi].label, rmax, said, travel * 1000.0, z, if z > t0.damping + 0.02 { " (raised for the load)" } else { "" }));
        } else { fit.notes.push("The struts have no travel (suspension_max = suspension_min): nothing to size.".into()); }
    }
    if let Some((wi, rmax)) = worst(Mount::Tyre) {
        let side = (t0.radius - t0.rim).max(0.02);
        let share = |f: f64| G / (2.0 * PI * f).powi(2) * rmax / side;
        let now = t0.tyre_freq.map(share);
        let tf = match now {
            Some(x) if x >= TYRE_BAND.0 && x <= TYRE_BAND.1 => t0.tyre_freq.unwrap_or(0.0),
            Some(x) if x < TYRE_BAND.0 => round(freq_for(rmax, TYRE_BAND.0, side).max(1.5), 0.1),
            _ => round(freq_for(rmax, TYRE_BAND.1, side).min(20.0), 0.1),
        };
        let z = round((LADEN_DAMPING * rmax.sqrt()).max(t0.tyre_damping).min(1.5), 0.05);
        tf_new = Some(tf);
        let moved = t0.tyre_freq.map_or(true, |x| (tf - x).abs() > 0.05);
        if moved { fit.set.insert("/wheels/tyre_freq".into(), tf); }
        if z > t0.tyre_damping + 0.02 { fit.set.insert("/wheels/tyre_damping".into(), z); }
        let said = if moved { format!("tyre_freq {:.1} Hz{} gives {:.0}%", tf, t0.tyre_freq.map_or(String::new(), |x| format!(" (was {:.1})", x)), 100.0 * share(tf)) } else { format!("tyre_freq {:.1} Hz already gives {:.0}%, inside {:.0} to {:.0}%", tf, 100.0 * share(tf), TYRE_BAND.0 * 100.0, TYRE_BAND.1 * 100.0) };
        fit.notes.push(format!("{} rides on its tyres and carries {:.1}x its rated load at GVM: {} of the {:.0} mm sidewall; damping {:.2}{}.", laden.wheels[wi].label, rmax, said, side * 1000.0, z, if z > t0.tyre_damping + 0.02 { " (raised for the load)" } else { "" }));
    }
    // each line at GVM with the new springs
    for (li, (name, _)) in laden.lines.iter().enumerate() {
        let ws: Vec<usize> = (0..laden.wheels.len()).filter(|&i| laden.wheels[i].line == li).collect();
        if ws.is_empty() { continue; }
        let load_t: f64 = ws.iter().map(|&i| st.loads[i]).sum::<f64>() / G / 1000.0;
        let rr = ws.iter().map(|&i| ratio(i)).fold(0.0, f64::max);
        let w = &laden.wheels[ws[0]];
        let how = match w.mount {
            Mount::Strut => { let sag = G / (2.0 * PI * f_new).powi(2) * rr; format!("sag {:.0} mm ({:.0}% of travel), rides at {:.2} Hz loaded", sag * 1000.0, if t0.travel() > 0.0 { 100.0 * sag / t0.travel() } else { 0.0 }, f_new / rr.max(1e-6).sqrt()) }
            Mount::Tyre => match tf_new { Some(tf) => { let give = (G / (2.0 * PI * tf).powi(2) * rr).min((t0.radius - t0.rim).max(0.0)); format!("tyres give {:.0} mm, ride at {:.2} Hz loaded", give * 1000.0, tf / rr.max(1e-6).sqrt()) } None => "no tyre spring".into() },
            Mount::Track => "a track".into(),
        };
        fit.lines.push(format!("{}: {:.2} t, {:.1}x rated; {}", name, load_t, rr, how));
    }
    if fit.set.is_empty() { fit.notes.push("The springs already suit GVM.".into()); }
    Ok(fit)
}

/// A figure against its rating: `ok` 1 within it, -1 over (or short), 0 only for information.
#[derive(Clone, Debug)]
pub struct Check { pub label: String, pub now: String, pub rating: String, pub ok: i8, pub note: String }

/// How the item (as `v` makes it: Tune's keys, a payload, a pose) measures up against the ratings. GCM's figures are for the machine loaded
/// to GVM pulling a combination of GCM.
pub fn checks(item: &Value, id: &str, v: &Variant, r: &Ratings, density: f64) -> Vec<Check> {
    let mut out = vec![];
    if r.is_empty() { return out; }
    let t = |kg: f64| format!("{:.2} t", kg / 1000.0);
    let empty = variant::report(item, id, &Variant { set: v.set.clone(), ..Default::default() });
    let now = variant::report(item, id, v);
    let tw = towed(&empty.rig);
    let off = |a: f64, b: f64| (a - b).abs() <= 0.01 * b.max(1.0);
    if let Some(x) = r.tare {
        let m = empty.stance.mass;
        out.push(Check { label: "Tare".into(), now: t(m), rating: t(x), ok: if off(m, x) { 1 } else { 0 }, note: if off(m, x) { String::new() } else { format!("{:+.2} t from the sheet: Fit the masses", (m - x) / 1000.0) } });
    }
    if let (Some(x), Some((f, _))) = (r.tare_front, split(&empty)) {
        out.push(Check { label: "Tare on the front".into(), now: t(f), rating: t(x), ok: if off(f, x) { 1 } else { 0 }, note: if off(f, x) { String::new() } else { format!("{:+.2} t from the sheet: Fit the masses", (f - x) / 1000.0) } });
    }
    let gross = now.stance.mass;
    if let Some(x) = r.gvm {
        out.push(Check { label: Ratings::label("gvm", tw).into(), now: t(gross), rating: t(x), ok: if gross <= x * 1.0005 { 1 } else { -1 }, note: if gross > x * 1.0005 { format!("over by {:.2} t", (gross - x) / 1000.0) } else { format!("{:.2} t of payload left", (x - gross) / 1000.0) } });
    }
    if let Some((f, rr)) = split(&now) {
        if let Some(x) = r.front_axle { out.push(Check { label: "Front axle".into(), now: t(f), rating: t(x), ok: if f <= x * 1.0005 { 1 } else { -1 }, note: if f > x * 1.0005 { format!("over by {:.2} t", (f - x) / 1000.0) } else { format!("{:.0}% of its rating", 100.0 * f / x) } }); }
        if let Some(x) = r.rear_axle { out.push(Check { label: "Rear axle".into(), now: t(rr), rating: t(x), ok: if rr <= x * 1.0005 { 1 } else { -1 }, note: if rr > x * 1.0005 { format!("over by {:.2} t", (rr - x) / 1000.0) } else { format!("{:.0}% of its rating", 100.0 * rr / x) } }); }
    }
    if let (Some(gcm), false) = (r.gcm, tw) {
        // the machine loaded to GVM (or as it stands), pulling the rest of the combination
        let at_gvm = to_gvm(item, id, &v.set, r, density).map(|l| variant::report(item, id, &Variant { set: v.set.clone(), load: Some(l), pose: vec![] }));
        let truck = at_gvm.as_ref().unwrap_or(&now);
        let m = truck.stance.mass;
        if gcm <= m { out.push(Check { label: "GCM".into(), now: t(m), rating: t(gcm), ok: -1, note: "the machine alone is at or over GCM: nothing left to tow".into() }); }
        else {
            out.push(Check { label: "Trailer up to".into(), now: t(gcm - m), rating: t(gcm), ok: 0, note: format!("GCM less the machine at {:.2} t", m / 1000.0) });
            let w = m * G;
            let rr = truck.rig.wheels.iter().find(|x| x.driven).or(truck.rig.wheels.first()).map_or(0.0, |x| x.tyre.rolling);
            let pull = kf(truck, "First gear pull / weight").or_else(|| kf(truck, "Rimpull / weight")).map(|k| k * w);
            let grip = kf(truck, "Grip limit").map(|k| k * 1000.0);
            if let Some(f) = pull.map(|p| grip.map_or(p, |g| p.min(g))) {
                let x = f / (gcm * G) / (1.0 + rr * rr).sqrt();
                let grade = if x >= 1.0 { f64::INFINITY } else { ((x.asin() - rr.atan()).max(0.0)).tan() * 100.0 };
                let by = if grip.is_some_and(|g| pull.is_some_and(|p| g < p)) { "the driven wheels' grip" } else { "first gear" };
                out.push(Check { label: "Starts at GCM on".into(), now: format!("{:.0}%", grade), rating: "12%".into(), ok: if grade >= 12.0 { 1 } else { -1 }, note: format!("a grade, held by {} (trucks want 12 to 20%)", by) });
            }
            if let Some(kb) = kf(truck, "Brakes") {
                let mu = truck.rig.wheels.iter().map(|x| x.tyre.mu_long()).fold(f64::MAX, f64::min).min(10.0);
                let fb = (kb * w).min(mu * w);
                let g = fb / (gcm * G);
                out.push(Check { label: "Brakes at GCM".into(), now: format!("{:.2} g", g), rating: "0.30 g".into(), ok: if g >= 0.3 { 1 } else { -1 }, note: "the machine's own brakes alone; the trailer's add to them".into() });
            }
        }
    }
    out
}

/// The ratings and the checks as Markdown.
pub fn markdown(r: &Ratings, checks: &[Check], towed: bool) -> String {
    if r.is_empty() { return String::new(); }
    let mut o = String::from("## Ratings\n\n");
    let given: Vec<String> = KEYS.iter().filter_map(|k| r.get(k).map(|x| format!("{} {:.2} t", Ratings::label(k, towed), x / 1000.0))).collect();
    o.push_str(&format!("From the maker's sheet: {}.\n\n", given.join(", ")));
    if !checks.is_empty() {
        o.push_str("| figure | now | rating | | |\n|---|---:|---:|---|---|\n");
        for c in checks { o.push_str(&format!("| {} | {} | {} | {} | {} |\n", c.label, c.now, c.rating, match c.ok { 1 => "ok", -1 => "OVER", _ => "" }, c.note)); }
        o.push('\n');
    }
    o
}

/// A fit as Markdown.
pub fn fit_markdown(title: &str, set: &BTreeMap<String, f64>, notes: &[String], lines: &[String]) -> String {
    let mut o = format!("## {}\n\n", title);
    for n in notes { o.push_str(&format!("- {}\n", n)); }
    if !set.is_empty() { o.push_str("\nKeys:\n\n"); for (k, v) in set { o.push_str(&format!("- `{}` = {}\n", k, v)); } }
    if !lines.is_empty() { o.push_str("\nEach axle line at GVM:\n\n"); for l in lines { o.push_str(&format!("- {}\n", l)); } }
    o.push('\n');
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    fn truck() -> Value {
        json!({"name": "t",
               "body": [{"name": "chassis", "mass": 9000, "center_of_mass": [0.0, 1.1, -1.5], "inertia": [60000, 60000, 15000]},
                        {"name": "bed", "mass": 2500, "center_of_mass": [0.0, 1.8, -3.5], "inertia": [8000, 8000, 4000]}],
               "wheels": {"radius": 0.55, "rim_radius": 0.3, "suspension_max": 0.16, "suspension_freq": 2.5, "suspension_damping": 0.8, "tyre_freq": 4.8},
               "axle": [{"name": "f", "body": "chassis", "z": 0.0, "y": 0.6, "track": 2.0, "mount": "strut"},
                        {"name": "r1", "body": "chassis", "z": -3.6, "y": 0.55, "track": 1.85, "mount": "tyre"},
                        {"name": "r2", "body": "chassis", "z": -5.0, "y": 0.55, "track": 1.85, "mount": "tyre"}],
               "bogie": [{"name": "rear", "axles": ["r1", "r2"]}],
               "container": [{"name": "load", "body": "bed", "box": {"half_width": 1.1, "floor_y": 1.4, "top_y": 2.0, "front_z": -1.8, "rear_z": -6.2}}],
               "road_drive": [{"engine": "e", "axles": ["r1", "r2"], "engine_torque": 2500, "gear_ratios": [14.0, 1.0], "differential_ratio": 4.5, "brake_torque": 20000}],
               "engine": [{"name": "e"}]})
    }

    #[test]
    fn the_tare_and_its_split_fit_the_heaviest_body() {
        let r = Ratings { tare: Some(12_500.0), tare_front: Some(6_200.0), ..Default::default() };
        let fit = fit_mass(&truck(), "t", &BTreeMap::new(), &r).unwrap();
        assert_eq!(fit.set.get("/body/0/mass").copied(), Some(10_000.0), "{:?}", fit);
        let rep = variant::report(&truck(), "t", &Variant { set: fit.set.clone(), ..Default::default() });
        assert!((rep.stance.mass - 12_500.0).abs() < 1.0);
        let (f, _) = split(&rep).unwrap();
        assert!((f - 6_200.0).abs() < 60.0, "front {}", f);
        assert!(checks(&truck(), "t", &Variant { set: fit.set, ..Default::default() }, &r, 1.6).iter().all(|c| c.ok == 1), "the fitted item meets the sheet");
        assert!(fit_mass(&truck(), "t", &BTreeMap::new(), &Ratings { tare: Some(1_000.0), ..Default::default() }).is_err(), "a tare under the other bodies is refused");
    }

    #[test]
    fn gvm_loads_the_rest_and_the_springs_fit_the_most_loaded_axle() {
        let r = Ratings { gvm: Some(30_000.0), gcm: Some(60_000.0), front_axle: Some(7_000.0), rear_axle: Some(21_000.0), ..Default::default() };
        let l = to_gvm(&truck(), "t", &BTreeMap::new(), &r, 1.6).unwrap();
        assert!((l.mass - 18_500.0).abs() < 1.0 && l.body == "bed");
        let sf = springs(&truck(), "t", &BTreeMap::new(), &r, 1.6).unwrap();
        // the tyre-sprung tandem takes most of the payload: its tyres are stiffened, and every line is listed
        assert!(sf.set.contains_key("/wheels/tyre_freq"), "{:?}", sf);
        assert_eq!(sf.lines.len(), 2, "the steer axle and the tandem: {:?}", sf.lines);
        let c = checks(&truck(), "t", &Variant { load: Some(l), ..Default::default() }, &r, 1.6);
        let gv = c.iter().find(|c| c.label == "GVM").unwrap();
        assert_eq!(gv.ok, 1, "{:?}", gv);
        assert!(c.iter().any(|c| c.label == "Starts at GCM on") && c.iter().any(|c| c.label == "Brakes at GCM"), "{:?}", c);
        let rt = Ratings::from_json(&r.to_json());
        assert_eq!(rt, r, "ratings go through the project and back");
    }

    #[test]
    fn a_payload_sags_springs_rated_on_the_empty_machine() {
        let plain = variant::report(&truck(), "t", &Variant::default());
        let l = variant::load_from(&truck(), "full", 1.6).unwrap();
        let full = variant::report(&truck(), "t", &Variant { load: l, ..Default::default() });
        let sag = |r: &Report| r.wheels.iter().find(|w| w.label.starts_with('1')).and_then(|w| w.sag_mm).unwrap();
        assert!(sag(&full) > sag(&plain) * 1.05, "{} vs {}", sag(&full), sag(&plain));
        let give = |r: &Report| r.wheels.iter().find(|w| w.label.starts_with('2')).and_then(|w| w.tyre_mm).unwrap();
        assert!(give(&full) > give(&plain) * 1.5, "{} vs {}", give(&full), give(&plain));
    }
}
