//! Simulation mode: the keyboard controls the item's controls, and each ram moves its joint in the Pose tab at its own rate. It shows how the machine
//! is meant to be driven; it runs none of the game's physics or scripts.
use super::*;
use std::collections::HashSet;

/// A control's value from the keys held (names as `controls::key_name` writes them): an axis reads `positive / negative` (or a single key as its positive end),
/// a hold is 1 while its key is down. Controls with no keyboard binding, a toggle, a press and a select are 0 here.
pub fn control_value(ctrl: &Value, down: &HashSet<String>) -> f32 {
    let held = |t: &str| down.contains(&t.trim().to_uppercase());
    let list = controls::binding_list(ctrl, "key");
    let mut v = 0.0f32;
    for b in &list {
        match ctrl["kind"].as_str().unwrap_or("axis") {
            "axis" => {
                let mut it = b.split('/');
                let (pos, neg) = (it.next().unwrap_or(""), it.next());
                if !pos.trim().is_empty() && held(pos) { v += 1.0; }
                if let Some(n) = neg { if !n.trim().is_empty() && held(n) { v -= 1.0; } }
            }
            "hold" => { if held(b) { v = 1.0; } }
            _ => {}
        }
    }
    v.clamp(-1.0, 1.0)
}

/// One step of `dt` seconds: each ram that asks for `<control>.value` moves its joint's pose by value x rate x dt, kept inside the joint's travel.
/// Returns true when anything moved.
pub fn step(item: &Value, pose: &mut HashMap<String, f64>, down: &HashSet<String>, dt: f64) -> bool {
    let axes = pose::pose_axes(item);
    let mut moved = false;
    for r in item["ram"].as_array().into_iter().flatten() {
        let (Some(ask), Some(joint)) = (r["ask"].as_str(), r["joint"].as_str()) else { continue };
        let cname = ask.split('.').next().unwrap_or("");
        let Some(c) = item["control"].as_array().and_then(|a| a.iter().find(|c| c["name"] == cname)) else { continue };
        let v = control_value(c, down) as f64;
        if v == 0.0 { continue; }
        let Some(ax) = axes.iter().find(|a| a.key == joint) else { continue };
        let rate = if ax.unit == " m" { r["rate"].as_f64().unwrap_or(0.3) } else { r["rate_deg"].as_f64().unwrap_or(30.0) };
        let now = pose.get(joint).copied().unwrap_or(0.0);
        let turns = item["joint"].as_array().and_then(|a| a.iter().find(|j| j["name"] == joint)).map_or(false, |j| j["turns"] == true);
        let raw = now + v * rate * dt;
        // a joint that turns for ever (an excavator's slew) wraps round instead of stopping at 180
        let to = if turns { (raw + 180.0).rem_euclid(360.0) - 180.0 } else { raw.clamp(ax.lo, ax.hi) };
        if (to - now).abs() > 1e-12 { if to.abs() < 1e-9 { pose.remove(joint); } else { pose.insert(joint.to_string(), to); } moved = true; }
    }
    moved
}

/// The key names held right now, as bindings write them.
pub fn keys_down(ctx: &egui::Context) -> HashSet<String> {
    ctx.input(|i| i.keys_down.iter().map(|k| controls::key_name(*k).to_uppercase()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item() -> Value {
        json!({"control": [{"name": "boom", "kind": "axis", "key": "W / S"}],
               "joint": [{"name": "boom", "kind": "hinge", "parent": "a", "child": "b", "at": [0, 1, 0], "axis": [1, 0, 0], "min_deg": -10, "max_deg": 40}],
               "ram": [{"name": "boom", "joint": "boom", "ask": "boom.value", "rate_deg": 20}]})
    }
    fn held(ks: &[&str]) -> HashSet<String> { ks.iter().map(|k| k.to_string()).collect() }

    #[test]
    fn an_axis_reads_its_positive_and_negative_keys() {
        let c = &item()["control"][0];
        assert_eq!(control_value(c, &held(&["W"])), 1.0);
        assert_eq!(control_value(c, &held(&["S"])), -1.0);
        assert_eq!(control_value(c, &held(&["W", "S"])), 0.0);
        assert_eq!(control_value(c, &held(&[])), 0.0);
    }

    #[test]
    fn a_held_key_moves_the_joint_at_the_rams_rate_and_stops_at_its_stop() {
        let it = item();
        let mut pose = HashMap::new();
        assert!(step(&it, &mut pose, &held(&["W"]), 0.5));
        assert!((pose["boom"] - 10.0).abs() < 1e-9);
        for _ in 0..10 { step(&it, &mut pose, &held(&["W"]), 0.5); }
        assert_eq!(pose["boom"], 40.0);
        assert!(!step(&it, &mut pose, &held(&["W"]), 0.5), "at the stop nothing moves");
        step(&it, &mut pose, &held(&["S"]), 1.0);
        assert!((pose["boom"] - 20.0).abs() < 1e-9);
        assert!(!step(&it, &mut pose, &held(&[]), 1.0));
    }
}

#[cfg(test)]
mod slew_tests {
    use super::*;

    #[test]
    fn a_joint_that_turns_wraps_round_instead_of_stopping() {
        let it = json!({"control": [{"name": "swing", "kind": "axis", "key": "D / A"}],
            "joint": [{"name": "slew", "kind": "hinge", "parent": "a", "child": "b", "at": [0, 1, 0], "axis": [0, 1, 0], "turns": true}],
            "ram": [{"name": "slew", "joint": "slew", "ask": "swing.value", "rate_deg": 90}]});
        let mut pose = HashMap::new();
        let down: HashSet<String> = ["D".to_string()].into_iter().collect();
        for _ in 0..6 { step(&it, &mut pose, &down, 1.0); }
        // six seconds at 90 degrees a second is 540: a turn and a half, so it stands at 180 (or -180), not stuck at the end of a range
        assert!((pose["slew"].abs() - 180.0).abs() < 1e-6, "{}", pose["slew"]);
        step(&it, &mut pose, &down, 0.5);
        assert!(pose["slew"] > -180.0 && pose["slew"] < -130.0, "{}", pose["slew"]);
    }
}
