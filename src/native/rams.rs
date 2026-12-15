//! The ram overview: for every joint axis, what drives it. Same reading as the old version's table: a hinge or slider is one axis, a gimbal or
//! articulation has one per axis; a ram names its axis in `joint` (`boom`, or `hip.lift` for one axis of a gimbal); an articulation's axes
//! may instead be turned by a steering row or held by a roll spring; an axis the step script sets has no ram.
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub enum Drive { Ram, Steer, Spring, Script, Locked, Free }

#[derive(Clone, Debug)]
pub struct RamRow {
    pub joint: usize,
    pub axis: String,
    pub range: String,
    pub drive: Drive,
    pub ram: String,
    pub asked_by: String,
    pub rate: String,
    pub stroke: String,
    pub relief: String,
}

fn num(v: &Value) -> Option<f64> { v.as_f64() }
fn fmt(v: f64) -> String { if (v - v.round()).abs() < 1e-9 { format!("{}", v as i64) } else { format!("{:.2}", v) } }

pub fn ram_rows(item: &Value) -> Vec<RamRow> {
    let rams = item["ram"].as_array().cloned().unwrap_or_default();
    let mut rows = vec![];
    for (ji, j) in item["joint"].as_array().into_iter().flatten().enumerate() {
        let name = j["name"].as_str().unwrap_or("");
        let kind = j["kind"].as_str().unwrap_or("");
        // (key, lo, hi, angular, set-by-script reads)
        let mut axes: Vec<(String, Option<f64>, Option<f64>, bool, Option<String>, bool)> = vec![];
        if kind == "gimbal" || kind == "articulation" {
            for a in j["axes"].as_array().into_iter().flatten() {
                let set = a["set"] == true;
                axes.push((format!("{}.{}", name, a["name"].as_str().unwrap_or("")), num(&a["min_deg"]), num(&a["max_deg"]), true, if set { Some(a["reads"].as_str().unwrap_or("?").to_string()) } else { None }, set));
            }
        } else {
            let hinge = kind == "hinge";
            let (lo, hi) = if hinge { if j["turns"] == true { (Some(-180.0), Some(180.0)) } else { (num(&j["min_deg"]), num(&j["max_deg"])) } } else { (num(&j["min"]), num(&j["max"])) };
            axes.push((name.to_string(), lo, hi, hinge, None, false));
        }
        for (key, lo, hi, angular, reads, set) in axes {
            let unit = if angular { "°" } else { " m" };
            let mut r = if set { None } else { rams.iter().find(|r| r["joint"] == key.as_str()).cloned() };
            let mut drive = if set { Drive::Script } else if r.is_some() { Drive::Ram } else { Drive::Free };
            if kind == "articulation" && !set {
                if let Some(st) = item["steer"].as_array().into_iter().flatten().find(|x| x["joint"] == key.as_str()) {
                    r = Some(serde_json::json!({"name": format!("{} (steer)", st["name"].as_str().unwrap_or("")), "ask": st["ask"], "rate_deg": st["rate_deg"], "relief": st["torque"]}));
                    drive = Drive::Steer;
                } else if let Some(sp) = item["roll_spring"].as_array().into_iter().flatten().find(|x| x["joint"] == key.as_str()) {
                    r = Some(serde_json::json!({"name": format!("{} (roll spring)", sp["name"].as_str().unwrap_or("")) }));
                    drive = Drive::Spring;
                }
            }
            let locked = lo == Some(0.0) && hi == Some(0.0) && kind == "articulation";
            if locked && drive != Drive::Script { drive = Drive::Locked; }
            let span = lo.zip(hi).map(|(a, b)| b - a);
            let rate = r.as_ref().and_then(|r| num(&r["rate_deg"]).or(num(&r["rate"])));
            let relief = r.as_ref().and_then(|r| num(&r["relief"]).or_else(|| num(&r["force"]).zip(num(&r["lever"])).map(|(f, l)| f * l)));
            rows.push(RamRow {
                joint: ji,
                drive: drive.clone(),
                axis: key.clone(),
                range: match (lo, hi) { (Some(a), Some(b)) => format!("{} … {}{}", fmt(a), fmt(b), unit), _ => "—".into() },
                ram: match drive { Drive::Script => format!("set by script (reads {})", reads.unwrap_or_default()), Drive::Locked => "locked".into(), Drive::Free => "none: swings free".into(), _ => r.as_ref().and_then(|r| r["name"].as_str()).unwrap_or("").to_string() },
                asked_by: r.as_ref().map(|r| match &r["ask"] { Value::Null => "—".to_string(), Value::String(s) => s.clone(), v => v.to_string() }).unwrap_or_else(|| "—".into()),
                rate: rate.map(|v| format!("{}{}", fmt(v), if angular { " °/s" } else { " m/s" })).unwrap_or_else(|| "—".into()),
                stroke: match (rate, span) { (Some(r), Some(s)) if r > 0.0 => format!("{:.1} s", s / r), _ => "—".into() },
                relief: match (&r, relief) {
                    (Some(_), Some(v)) => format!("{}{}", if v >= 1e6 { format!("{:.2} M", v / 1e6) } else { format!("{}", v.round() as i64) }, if angular { " N m" } else { " N" }),
                    (Some(_), None) => "hold".into(),
                    _ => "—".into(),
                },
            });
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_driven_hinge_reads_its_ram() {
        let item = json!({"joint": [{"name": "boom", "kind": "hinge", "min_deg": -20, "max_deg": 60}],
                          "ram": [{"name": "boom_ram", "joint": "boom", "ask": "lever.value", "rate_deg": 20, "relief": 6000000}]});
        let r = &ram_rows(&item)[0];
        assert_eq!((r.axis.as_str(), r.range.as_str(), r.ram.as_str(), r.asked_by.as_str()), ("boom", "-20 … 60°", "boom_ram", "lever.value"));
        assert_eq!(r.rate, "20 °/s");
        assert_eq!(r.stroke, "4.0 s");
        assert_eq!(r.relief, "6.00 M N m");
        assert_eq!(r.drive, Drive::Ram);
    }

    #[test]
    fn free_script_locked_steer_and_spring_axes_are_told_apart() {
        let item = json!({"joint": [
            {"name": "door", "kind": "hinge", "min_deg": 0, "max_deg": 90},
            {"name": "slide", "kind": "slider", "min": 0, "max": 1.5},
            {"name": "hip", "kind": "articulation", "axes": [{"name": "a", "min_deg": -10, "max_deg": 10}, {"name": "b", "min_deg": 0, "max_deg": 0}, {"name": "c", "min_deg": -5, "max_deg": 5, "set": true, "reads": "door"}, {"name": "d", "min_deg": -8, "max_deg": 8}]}],
            "ram": [{"name": "slide_ram", "joint": "slide", "rate": 0.5, "force": 1000, "lever": 2}],
            "steer": [{"name": "turn", "joint": "hip.a", "rate_deg": 10, "torque": 500, "ask": "steer.value"}],
            "roll_spring": [{"name": "rs", "joint": "hip.d"}]});
        let rows = ram_rows(&item);
        let by = |a: &str| rows.iter().find(|r| r.axis == a).unwrap().clone();
        assert_eq!(by("door").drive, Drive::Free);
        assert_eq!(by("door").ram, "none: swings free");
        assert_eq!(by("slide").drive, Drive::Ram);
        assert_eq!((by("slide").rate.as_str(), by("slide").stroke.as_str(), by("slide").relief.as_str()), ("0.50 m/s", "3.0 s", "2000 N"), "force x lever is the relief when none is given");
        assert_eq!(by("hip.a").drive, Drive::Steer);
        assert_eq!(by("hip.a").ram, "turn (steer)");
        assert_eq!(by("hip.b").drive, Drive::Locked);
        assert_eq!(by("hip.c").drive, Drive::Script);
        assert_eq!(by("hip.c").ram, "set by script (reads door)");
        assert_eq!(by("hip.d").drive, Drive::Spring);
        assert_eq!(rows.len(), 6, "a hinge, a slider and four axes");
    }

    /// The real backhoe: every joint has at least one row, and its hinges that a ram names read as driven.
    #[test]
    fn the_backhoe_overview_matches_its_rams() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let Some(ex) = ["../../Ref/official/examples/backhoe", "../../../../../Ref/official/examples/backhoe"].iter().map(|r| dir.join(r)).find(|p| p.join("mod.toml").exists()) else { return };
        let mut st = crate::new_state();
        crate::server::open_initial(&mut st, ex.to_str().unwrap()).unwrap();
        let item = &st.project["item"];
        let rows = ram_rows(item);
        let joints = item["joint"].as_array().unwrap().len();
        assert!(joints >= 3 && rows.len() >= joints, "{} joints, {} rows", joints, rows.len());
        for r in item["ram"].as_array().into_iter().flatten() {
            let target = r["joint"].as_str().unwrap();
            let row = rows.iter().find(|x| x.axis == target).unwrap_or_else(|| panic!("no row for the ram's joint {}", target));
            assert_eq!(row.drive, Drive::Ram, "{}", target);
            assert_eq!(row.ram, r["name"].as_str().unwrap());
        }
    }
}
