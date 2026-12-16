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
/// What a toggle and a press remember between steps: the keys held at the last step (to see a key go down) and the toggles switched on.
#[derive(Default, Clone)]
pub struct SimState { pub prev: HashSet<String>, pub latched: HashSet<String> }

pub fn step(item: &Value, pose: &mut HashMap<String, f64>, down: &HashSet<String>, analog: &HashMap<String, f32>, dt: f64) -> bool { step_with(item, pose, down, analog, dt, &mut SimState::default()) }

/// `step`, with the memory a toggle (a key press flips it, it then reads 1 until pressed again) and a press (1 for the step its key goes down) need.
pub fn step_with(item: &Value, pose: &mut HashMap<String, f64>, down: &HashSet<String>, analog: &HashMap<String, f32>, dt: f64, st: &mut SimState) -> bool {
    let axes = pose::pose_axes(item);
    let mut moved = false;
    let fresh: HashSet<String> = down.difference(&st.prev).cloned().collect();
    let key_went_down = |c: &Value| controls::binding_list(c, "key").iter().any(|b| b.split('/').any(|t| fresh.contains(&t.trim().to_uppercase())));
    for c in item["control"].as_array().into_iter().flatten().filter(|c| c["kind"] == "toggle") {
        let n = c["name"].as_str().unwrap_or("").to_string();
        if key_went_down(c) { if !st.latched.remove(&n) { st.latched.insert(n); } }
    }
    for r in item["ram"].as_array().into_iter().flatten() {
        let (Some(ask), Some(joint)) = (r["ask"].as_str(), r["joint"].as_str()) else { continue };
        let cname = ask.split('.').next().unwrap_or("");
        let Some(c) = item["control"].as_array().and_then(|a| a.iter().find(|c| c["name"] == cname)) else { continue };
        let v = match c["kind"].as_str() {
            Some("toggle") => if st.latched.contains(cname) { 1.0 } else { 0.0 },
            Some("press") => if key_went_down(c) { 1.0 } else { 0.0 },
            _ => control_value(c, down, analog) as f64,
        };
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
    st.prev = down.clone();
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

#[cfg(test)]
mod toggle_tests {
    use super::*;

    fn item() -> Value {
        json!({"control": [{"name": "lock", "kind": "toggle", "key": "L"}, {"name": "pulse", "kind": "press", "key": "P"}],
               "joint": [{"name": "a", "kind": "hinge", "parent": "x", "child": "y", "at": [0, 1, 0], "axis": [1, 0, 0], "min_deg": 0, "max_deg": 90},
                         {"name": "b", "kind": "hinge", "parent": "x", "child": "z", "at": [0, 1, 0], "axis": [1, 0, 0], "min_deg": 0, "max_deg": 90}],
               "ram": [{"name": "ra", "joint": "a", "ask": "lock.value", "rate_deg": 10}, {"name": "rb", "joint": "b", "ask": "pulse.value", "rate_deg": 10}]})
    }
    fn held(ks: &[&str]) -> HashSet<String> { ks.iter().map(|k| k.to_string()).collect() }

    #[test]
    fn a_toggle_latches_on_a_key_press_and_a_press_lasts_one_step() {
        let it = item();
        let (mut pose, mut st, none) = (HashMap::new(), SimState::default(), HashMap::new());
        step_with(&it, &mut pose, &held(&["L"]), &none, 1.0, &mut st);        // L goes down: the toggle latches on
        assert_eq!(pose["a"], 10.0);
        step_with(&it, &mut pose, &held(&["L"]), &none, 1.0, &mut st);        // held: no new press, but still on
        assert_eq!(pose["a"], 20.0);
        step_with(&it, &mut pose, &held(&[]), &none, 1.0, &mut st);           // let go: stays on
        assert_eq!(pose["a"], 30.0);
        step_with(&it, &mut pose, &held(&["L"]), &none, 1.0, &mut st);        // pressed again: off
        assert_eq!(pose["a"], 30.0);
        // a press moves for the step its key goes down, not while it is held
        step_with(&it, &mut pose, &held(&["P"]), &none, 1.0, &mut st);
        step_with(&it, &mut pose, &held(&["P"]), &none, 1.0, &mut st);
        assert_eq!(pose["b"], 10.0);
    }
}
