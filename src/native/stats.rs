//! The Stats tab: how big the mod is against the game's limits (mesh size, parts, paint areas, shapes on a body, sounds), what the machine has, and
//! how the checks stand. A row with a limit shows a bar that turns yellow past 80% and red past 100%.
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Stat { pub label: String, pub value: String, pub at: Option<f64>, pub max: Option<f64>, pub of: Option<String>, pub bad: bool }

fn row(label: &str, value: impl ToString) -> Stat { Stat { label: label.into(), value: value.to_string(), at: None, max: None, of: None, bad: false } }
fn limited(label: &str, value: impl ToString, at: f64, max: f64, of: &str) -> Stat { Stat { label: label.into(), value: value.to_string(), at: Some(at), max: Some(max), of: Some(of.into()), bad: false } }

/// How full a limited row is: None without a limit, else the fraction (over 1 is over the limit).
pub fn fill(s: &Stat) -> Option<f64> { Some(s.at? / s.max?).filter(|f| f.is_finite()) }

fn mb(b: f64) -> String { format!("{:.2} MB", b / 1048576.0) }
fn thousands(n: u64) -> String { let s = n.to_string(); let mut out = String::new(); for (i, c) in s.chars().enumerate() { if i > 0 && (s.len() - i) % 3 == 0 { out.push(','); } out.push(c); } out }

/// Every `.wav` name the item mentions, once each.
pub fn sound_names(item: &Value) -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::String(s) if s.to_lowercase().ends_with(".wav") => { if !out.contains(s) { out.push(s.clone()); } }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            Value::Object(o) => o.values().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let mut out = vec![];
    walk(item, &mut out);
    out
}

/// The groups of the tab. `mesh` is the backend's mesh summary (bytes, parts, prims, triangles, vertices, areas) or null; `sound_bytes` the size of the
/// sound files found beside the mod; `findings` the checker's list.
pub fn groups(item: &Value, mesh: &Value, objects: usize, sound_bytes: Option<u64>, findings: &[Value]) -> Vec<(String, Vec<Stat>)> {
    let n = |k: &str| item[k].as_array().map_or(0, |a| a.len());
    let mut model = vec![];
    if mesh.is_object() {
        let bytes = mesh["bytes"].as_f64().unwrap_or(0.0);
        let parts = mesh["parts"].as_array().map_or(0, |a| a.len());
        let prims = mesh["prims"].as_u64().unwrap_or(0);
        let areas = mesh["areas"].as_array().map_or(0, |a| a.len());
        model.push(limited("Mesh file", mb(bytes), bytes, 16.0 * 1048576.0, "16 MB"));
        model.push(limited("Parts", parts, parts as f64, 1024.0, "1024"));
        model.push(limited("Primitives", prims, prims as f64, 2048.0, "2048"));
        model.push(row("Triangles", thousands(mesh["triangles"].as_u64().unwrap_or(0))));
        model.push(row("Vertices", thousands(mesh["vertices"].as_u64().unwrap_or(0))));
        model.push(limited("Paint areas", areas, areas as f64, 32.0, "32"));
    } else {
        let areas = item["model"]["paint"].as_object().map_or(0, |o| o.len());
        model.push(row("Model parts", objects));
        model.push(limited("Paint areas", areas, areas as f64, 32.0, "32"));
    }
    let bodies = item["body"].as_array().cloned().unwrap_or_default();
    let mass = |b: &Value| b["mass"].as_f64().unwrap_or(0.0);
    let total: f64 = bodies.iter().map(mass).sum();
    let heavy = bodies.iter().max_by(|a, b| mass(a).partial_cmp(&mass(b)).unwrap());
    let shapes: usize = bodies.iter().map(|b| b["shape"].as_array().map_or(0, |a| a.len())).sum();
    let most = bodies.iter().map(|b| b["shape"].as_array().map_or(0, |a| a.len())).max().unwrap_or(0);
    let machine = vec![
        row("Bodies", bodies.len()), row("Collision shapes", shapes), limited("Most shapes on one body", most, most as f64, 32.0, "32"),
        row("Total mass", format!("{} kg", thousands(total.round() as u64))),
        row("Heaviest body", heavy.map_or("—".to_string(), |b| format!("{} {} kg", b["name"].as_str().unwrap_or(""), thousands(mass(b).round() as u64)))),
        row("Joints", n("joint")), row("Rams", n("ram")), row("Pumps", n("pump")), row("Engines", n("engine")), row("Seats", n("seat")),
        row("Controls", n("control") + n("filter")), row("Track pairs", n("track_pair")), row("Axles", n("axle")),
    ];
    let names = sound_names(item);
    let mut sound = vec![limited("Sound files", names.len(), names.len() as f64, 64.0, "64")];
    match sound_bytes { Some(b) => sound.push(limited("Sound size", mb(b as f64), b as f64, 16e6, "16 MB")), None => sound.push(row("Sound size", "—")) }
    let errors = findings.iter().filter(|f| f["level"] == "error").count();
    let checks = vec![Stat { bad: errors > 0, ..row("Errors", errors) }, row("Warnings", findings.len() - errors)];
    vec![("Model".into(), model), ("Machine".into(), machine), ("Sound".into(), sound), ("Checks".into(), checks)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn limits_fill_bars_and_formatting() {
        assert_eq!(thousands(1234567), "1,234,567");
        assert_eq!(thousands(12), "12");
        let s = limited("x", 1, 12.0, 16.0, "16");
        assert_eq!(fill(&s), Some(0.75));
        assert_eq!(fill(&row("y", 3)), None);
        assert_eq!(fill(&limited("z", 1, 20.0, 16.0, "16")), Some(1.25), "over the limit reads over 1");
    }

    #[test]
    fn counts_masses_and_sounds_come_out_of_the_item() {
        let item = json!({"body": [{"name": "a", "mass": 1500, "shape": [{}, {}]}, {"name": "b", "mass": 4200.4, "shape": [{}]}], "joint": [{}], "ram": [{}, {}], "control": [{}], "filter": [{}],
            "engine_voice": [{"idle": "e1.wav", "rated": "E2.WAV"}], "horn": {"sound": "e1.wav"}, "model": {"paint": {"a": [0, 0, 0]}}});
        let mesh = json!({"bytes": 2097152, "parts": ["x", "y"], "prims": 40, "triangles": 123456, "vertices": 90000, "areas": ["a"]});
        let g = groups(&item, &mesh, 2, Some(3 * 1048576), &[json!({"level": "error"}), json!({"level": "warn"}), json!({"level": "warn"})]);
        let get = |grp: &str, label: &str| g.iter().find(|x| x.0 == grp).unwrap().1.iter().find(|s| s.label == label).unwrap().clone();
        assert_eq!(get("Model", "Mesh file").value, "2.00 MB");
        assert_eq!(get("Model", "Triangles").value, "123,456");
        assert_eq!(get("Model", "Parts").at, Some(2.0));
        assert_eq!(get("Machine", "Total mass").value, "5,700 kg");
        assert_eq!(get("Machine", "Heaviest body").value, "b 4,200 kg");
        assert_eq!(get("Machine", "Collision shapes").value, "3");
        assert_eq!(get("Machine", "Most shapes on one body").at, Some(2.0));
        assert_eq!(get("Machine", "Controls").value, "2", "controls and filters");
        assert_eq!(get("Sound", "Sound files").value, "2", "the same file named twice counts once (and the case of .WAV does not matter)");
        assert_eq!(get("Sound", "Sound size").value, "3.00 MB");
        assert!(get("Checks", "Errors").bad);
        assert_eq!(get("Checks", "Warnings").value, "2");
    }

    #[test]
    fn a_model_without_a_mesh_summary_still_reports() {
        let g = groups(&json!({"model": {"paint": {"a": [0, 0, 0], "b": [1, 1, 1]}}}), &Value::Null, 17, None, &[]);
        let model = &g[0].1;
        assert_eq!(model[0], row("Model parts", 17));
        assert_eq!(model[1].value, "2");
        assert_eq!(g[2].1[1].value, "—");
        let machine = &g[1].1;
        assert_eq!(machine.iter().find(|s| s.label == "Heaviest body").unwrap().value, "—", "no bodies");
    }
}
