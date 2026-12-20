//! The axle groups against Australia's road mass limits (the NHVR's general mass limits). Axles closer than 2 m to the next one form a group
//! (a tandem, a tri), steer axles group only with steer axles. The game's [wheels] table has one tyre for every axle, so whether the drive axles
//! run duals or singles is the builder's choice here.
//!
//! The figures (tonnes): a steer axle 6.0; a single axle on duals 9.0; a tandem on duals 16.5 and a tri on duals 20.0 before 1 August 2026, 17.0
//! and 21.0 from then (the amended mass, dimension and loading regulation; the NHVR's notices); higher mass limits 17.0 and 22.5. Single tyres:
//! a single axle 6.0 (6.7 on tyres 375 mm wide or more), a tandem 11.0 (13.0), a tri 15.0 (18.0), as they stood before August 2026. Not
//! checked from the regulation itself: confirm against the NHVR before relying on a figure.
use super::report::Report;
use super::rig::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limits { General, GeneralBefore2026, Higher }

impl Limits {
    pub const ALL: [Limits; 3] = [Limits::General, Limits::GeneralBefore2026, Limits::Higher];
    pub fn name(self) -> &'static str {
        match self { Limits::General => "General (from Aug 2026)", Limits::GeneralBefore2026 => "General (before Aug 2026)", Limits::Higher => "Higher mass limits" }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tyres { Dual, Single, WideSingle }

impl Tyres {
    pub const ALL: [Tyres; 3] = [Tyres::Dual, Tyres::Single, Tyres::WideSingle];
    pub fn name(self) -> &'static str { match self { Tyres::Dual => "duals", Tyres::Single => "single tyres", Tyres::WideSingle => "wide singles (375 mm+)" } }
}

#[derive(Clone, Debug)]
pub struct Group {
    /// "steer", "single", "tandem", "tri", "twin steer", "4 axles"
    pub kind: String,
    pub axles: Vec<String>,
    /// tonnes on the group
    pub load_t: f64,
    pub limit_t: Option<f64>,
    pub note: String,
}

impl Group {
    pub fn over_t(&self) -> Option<f64> { self.limit_t.map(|l| self.load_t - l) }
}

/// Whether the limits mean anything for this machine: a road truck or a towed trailer on wheels (not tracks, not an articulated off-road hauler).
pub fn applies(rig: &Rig) -> bool {
    !rig.wheels.is_empty() && !rig.tracked() && rig.artic.is_none() && matches!(rig.drive, Drive::Road(_) | Drive::None)
}

/// The machine's axle groups, front first, with their loads and limits.
pub fn groups(rep: &Report, lim: Limits, tyres: Tyres) -> Vec<Group> {
    let rig = &rep.rig;
    // each axle: name, z, steers, load
    let mut axles: Vec<(String, f64, bool, f64)> = vec![];
    for (i, w) in rig.wheels.iter().enumerate() {
        match axles.iter_mut().find(|a| a.0 == w.axle) {
            Some(a) => { a.3 += rep.stance.loads[i]; a.2 |= w.steers; }
            None => axles.push((w.axle.clone(), w.hard.z, w.steers, rep.stance.loads[i])),
        }
    }
    axles.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<Group> = vec![];
    let mut cur: Vec<(String, f64, bool, f64)> = vec![];
    let mut flush = |cur: &mut Vec<(String, f64, bool, f64)>| {
        if cur.is_empty() { return; }
        let n = cur.len();
        let steer = cur.iter().all(|a| a.2);
        let load_t = cur.iter().map(|a| a.3).sum::<f64>() / G / 1000.0;
        let names = cur.iter().map(|a| a.0.clone()).collect();
        let (dual_tandem, dual_tri) = match lim { Limits::General => (17.0, 21.0), Limits::GeneralBefore2026 => (16.5, 20.0), Limits::Higher => (17.0, 22.5) };
        let (kind, limit, note): (String, Option<f64>, String) = match (steer, n) {
            (true, 1) => ("steer".into(), Some(6.0), "6.5 t for a complying steer axle (Euro VI and the like)".into()),
            (true, 2) => ("twin steer".into(), Some(10.0), "11.0 t with load-sharing suspension".into()),
            (false, 1) => ("single".into(), Some(match tyres { Tyres::Dual => 9.0, Tyres::Single => 6.0, Tyres::WideSingle => 6.7 }), String::new()),
            (false, 2) => ("tandem".into(), Some(match tyres { Tyres::Dual => dual_tandem, Tyres::Single => 11.0, Tyres::WideSingle => 13.0 }), String::new()),
            (false, 3) => ("tri".into(), Some(match tyres { Tyres::Dual => dual_tri, Tyres::Single => 15.0, Tyres::WideSingle => 18.0 }), String::new()),
            _ => (format!("{} axles", n), None, "no general limit here: a permit".into()),
        };
        let spread = cur.first().map(|a| a.1).unwrap_or(0.0) - cur.last().map(|a| a.1).unwrap_or(0.0);
        let note = if n >= 2 && !steer { if note.is_empty() { format!("spread {:.2} m", spread) } else { format!("{}; spread {:.2} m", note, spread) } } else { note };
        out.push(Group { kind, axles: names, load_t, limit_t: limit, note });
        cur.clear();
    };
    for a in axles {
        let join = cur.last().map_or(false, |l| (l.1 - a.1) <= 2.0 && l.2 == a.2);
        if !join { flush(&mut cur); }
        cur.push(a);
    }
    flush(&mut cur);
    out
}

/// The check as Markdown lines (a table), for the report.
pub fn markdown(rep: &Report, lim: Limits, tyres: Tyres) -> String {
    if !applies(&rep.rig) { return String::new(); }
    let g = groups(rep, lim, tyres);
    let mut o = format!("## Road limits (NHVR, {}; drive axles on {})\n\n| group | axles | load t | limit t | |\n|---|---|---:|---:|---|\n", lim.name(), tyres.name());
    for x in &g {
        let lim_s = x.limit_t.map_or("-".to_string(), |l| format!("{:.1}", l));
        let verdict = match x.over_t() { Some(o) if o > 0.005 => format!("over by {:.2} t", o), Some(_) => "ok".into(), None => String::new() };
        o.push_str(&format!("| {} | {} | {:.2} | {} | {}{}{} |\n", x.kind, x.axles.join(", "), x.load_t, lim_s, verdict, if x.note.is_empty() || verdict.is_empty() { "" } else { "; " }, x.note));
    }
    let gross: f64 = g.iter().map(|x| x.load_t).sum();
    o.push_str(&format!("\nOn its wheels {:.2} t{}. The limits are the regulation's general figures as this tool knows them: confirm with the NHVR.\n\n", gross,
        if rep.stance.jack_load > 0.0 { format!(", on its jack {:.2} t (the towing vehicle carries that coupled)", rep.stance.jack_load / G / 1000.0) } else { String::new() }));
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_six_by_four_is_a_steer_axle_and_a_tandem() {
        let it = json!({"body": [{"name": "c", "mass": 26000, "center_of_mass": [0.0, 1.5, -3.2]}], "wheels": {"radius": 0.55},
            "axle": [{"name": "f", "z": 0.0, "y": 0.5, "track": 2.0}, {"name": "m", "z": -3.85, "y": 0.5, "track": 1.8, "mount": "tyre"}, {"name": "r", "z": -5.22, "y": 0.5, "track": 1.8, "mount": "tyre"}],
            "bogie": [{"name": "tandem", "axles": ["m", "r"]}], "road_drive": [{"axles": ["f", "m", "r"]}]});
        let rep = super::super::report(&it, "t");
        assert!(applies(&rep.rig));
        let g = groups(&rep, Limits::General, Tyres::Dual);
        assert_eq!(g.len(), 2, "{:?}", g);
        assert_eq!((g[0].kind.as_str(), g[1].kind.as_str()), ("steer", "tandem"));
        assert_eq!((g[0].limit_t, g[1].limit_t), (Some(6.0), Some(17.0)));
        assert!((g[0].load_t + g[1].load_t - 26.0).abs() < 1e-6);
        assert!(g[0].over_t().unwrap() > 0.0, "26 t with its centre 3.2 m back of 4.5 m puts ~7.5 t on the steer axle: {:?}", g[0]);
        assert_eq!(groups(&rep, Limits::GeneralBefore2026, Tyres::Dual)[1].limit_t, Some(16.5));
        assert!(markdown(&rep, Limits::General, Tyres::Dual).contains("over by"));
    }
}
