//! Simulation mode: the keyboard controls the item's controls, and each ram moves its joint in the Pose tab at its own rate. It shows how the machine
//! is meant to be driven; it runs none of the game's physics or scripts.
use super::*;
use std::collections::HashSet;

/// A control's value from the keys held (names as `controls::key_name` writes them): an axis reads `positive / negative` (or a single key as its positive end),
/// a hold is 1 while its key is down. Controls with no keyboard binding, a toggle, a press and a select are 0 here.
pub fn control_value(ctrl: &Value, down: &HashSet<String>, analog: &HashMap<String, f32>) -> f32 {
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
    // a gamepad, joystick or wheel: `-LS y` (turned round), `RT / LT` (positive / negative), a lone name for the positive end
    let read = |t: &str| -> f32 { let t = t.trim(); let (neg, n) = match t.strip_prefix('-') { Some(r) => (true, r), None => (false, t) }; let v = analog.get(n).copied().unwrap_or(0.0); let v = if v.abs() < 0.12 { 0.0 } else { v }; if neg { -v } else { v } };
    for dev in ["pad", "stick"] {
        for b in controls::binding_list(ctrl, dev) {
            match ctrl["kind"].as_str().unwrap_or("axis") {
                "axis" => { let mut it = b.split('/'); let (pos, neg) = (it.next().unwrap_or(""), it.next()); match neg { Some(n) => v += read(pos).max(0.0) - read(n).max(0.0), None => v += read(pos) } }
                "hold" => { if read(&b) > 0.5 { v = 1.0; } }
                _ => {}
            }
        }
    }
    v.clamp(-1.0, 1.0)
}

/// One step of `dt` seconds: each ram that asks for `<control>.value` moves its joint's pose by value x rate x dt, kept inside the joint's travel.
/// Returns true when anything moved.
pub fn step(item: &Value, pose: &mut HashMap<String, f64>, down: &HashSet<String>, analog: &HashMap<String, f32>, dt: f64) -> bool {
    let axes = pose::pose_axes(item);
    let mut moved = false;
    for r in item["ram"].as_array().into_iter().flatten() {
        let (Some(ask), Some(joint)) = (r["ask"].as_str(), r["joint"].as_str()) else { continue };
        let cname = ask.split('.').next().unwrap_or("");
        let Some(c) = item["control"].as_array().and_then(|a| a.iter().find(|c| c["name"] == cname)) else { continue };
        let v = control_value(c, down, analog) as f64;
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
        assert_eq!(control_value(c, &held(&["W"]), &HashMap::new()), 1.0);
        assert_eq!(control_value(c, &held(&["S"]), &HashMap::new()), -1.0);
        assert_eq!(control_value(c, &held(&["W", "S"]), &HashMap::new()), 0.0);
        assert_eq!(control_value(c, &held(&[]), &HashMap::new()), 0.0);
    }

    #[test]
    fn a_held_key_moves_the_joint_at_the_rams_rate_and_stops_at_its_stop() {
        let it = item();
        let mut pose = HashMap::new();
        assert!(step(&it, &mut pose, &held(&["W"]), &HashMap::new(), 0.5));
        assert!((pose["boom"] - 10.0).abs() < 1e-9);
        for _ in 0..10 { step(&it, &mut pose, &held(&["W"]), &HashMap::new(), 0.5); }
        assert_eq!(pose["boom"], 40.0);
        assert!(!step(&it, &mut pose, &held(&["W"]), &HashMap::new(), 0.5), "at the stop nothing moves");
        step(&it, &mut pose, &held(&["S"]), &HashMap::new(), 1.0);
        assert!((pose["boom"] - 20.0).abs() < 1e-9);
        assert!(!step(&it, &mut pose, &held(&[]), &HashMap::new(), 1.0));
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
        for _ in 0..6 { step(&it, &mut pose, &down, &HashMap::new(), 1.0); }
        // six seconds at 90 degrees a second is 540: a turn and a half, so it stands at 180 (or -180), not stuck at the end of a range
        assert!((pose["slew"].abs() - 180.0).abs() < 1e-6, "{}", pose["slew"]);
        step(&it, &mut pose, &down, &HashMap::new(), 0.5);
        assert!(pose["slew"] > -180.0 && pose["slew"] < -130.0, "{}", pose["slew"]);
    }
}

#[cfg(test)]
mod pad_tests {
    use super::*;

    #[test]
    fn a_stick_or_trigger_drives_an_axis_with_a_dead_zone() {
        let stick = json!({"name": "boom", "kind": "axis", "pad": "-LS y"});
        let a = |k: &str, v: f32| -> HashMap<String, f32> { [(k.to_string(), v)].into_iter().collect() };
        let none = HashSet::new();
        assert_eq!(control_value(&stick, &none, &a("LS y", 0.5)), -0.5, "a leading minus turns it round");
        assert_eq!(control_value(&stick, &none, &a("LS y", 0.05)), 0.0, "inside the dead zone");
        let trig = json!({"name": "drive", "kind": "axis", "pad": "RT / LT"});
        let both: HashMap<String, f32> = [("RT".to_string(), 0.75), ("LT".to_string(), 0.25)].into_iter().collect();
        assert_eq!(control_value(&trig, &none, &both), 0.5);
        let hold = json!({"name": "brake", "kind": "hold", "pad": "A"});
        assert_eq!(control_value(&hold, &none, &a("A", 1.0)), 1.0);
        assert_eq!(control_value(&hold, &none, &a("A", 0.0)), 0.0);
        let wheel = json!({"name": "steer", "kind": "axis", "stick": "wheel x"});
        assert_eq!(control_value(&wheel, &none, &a("wheel x", -0.8)), -0.8);
    }
}
