//! How the forms are named and grouped. The schema's keys are the game's own (`center_of_mass`, `min_deg`); the screen shows readable
//! sentence-case labels with the unit inside the field, keeps the key on hover, and sorts a table's keys into named groups.
//!
//! Conventions: labels are sentence case ("Center of mass"); units are shown inside the field (`kg`, `m`, `°`, `Hz`), never in the label;
//! "Min" and "Max" lead a pair; groups are nouns ("Mass and balance", "Gearbox"); a table's own name is its schema title.

/// A key's readable label and the unit it implies (from a trailing `_deg`, `_hz`, `_s`, `_m`, `_kg`, `_n`, `_kn` ...).
pub fn label(key: &str) -> (String, Option<&'static str>) {
    let mut words: Vec<&str> = key.split('_').collect();
    let unit = match words.last().copied() {
        Some("deg") if words.len() > 1 => Some("°"),
        Some("hz") if words.len() > 1 => Some("Hz"),
        Some("rpm") if words.len() > 1 => Some("rpm"),
        Some("s") if words.len() > 1 => Some("s"),
        Some("m") if words.len() > 1 => Some("m"),
        Some("kg") if words.len() > 1 => Some("kg"),
        Some("n") if words.len() > 1 => Some("N"),
        Some("kn") if words.len() > 1 => Some("kN"),
        _ => None,
    };
    if unit.is_some() { words.pop(); }
    let mut out = String::new();
    for (i, w) in words.iter().enumerate() {
        if i > 0 { out.push(' '); }
        let w = match *w { "rpm" => "RPM", "id" => "ID", "fov" => "field of view", "hz" => "Hz", "tyre" => "tyre", "kn" => "kN", "mass" if words.len() == 1 => "mass", w => w };
        if i == 0 { let mut c = w.chars(); if let Some(f) = c.next() { out.extend(f.to_uppercase()); out.push_str(c.as_str()); } } else { out.push_str(w); }
    }
    (out, unit)
}

type Group = (&'static str, &'static [&'static str]);

/// Hand-sorted groups, in display order, for the tables people edit most. Keys a table lists nowhere go to "More".
static TABLES: &[(&str, &[Group])] = &[
    ("body", &[("General", &["name", "part", "drawn"]), ("Mass and balance", &["mass", "roll_mass", "center_of_mass", "inertia_box", "inertia", "origin"]),
        ("Contact", &["friction", "grip_friction", "damping", "sleeps", "solver", "hull"]), ("Collisions", &["meets"]), ("Working tool", &["cut", "nose", "bears", "grains", "tool_coat"])]),
    ("joint", &[("General", &["name", "kind"]), ("Connection", &["parent", "child", "at", "axis"]), ("Limits", &["min_deg", "max_deg", "start_deg", "min", "max", "start"]), ("Motion", &["turns"])]),
    ("ram", &[("General", &["name", "joint", "pump"]), ("Command", &["ask", "lever", "yields", "force"]), ("Speed", &["rate_deg", "rate", "rise_s", "revs", "load", "brake"]),
        ("Hydraulics", &["relief", "float_relief", "float_carry", "float_damping", "damping", "own_flow", "inertia", "hung_reach", "grip_hold_deg"])]),
    ("seat", &[("General", &["name", "body", "part"]), ("View from the seat", &["eye", "fov_deg", "face_between", "cab_follow"]),
        ("Chase camera", &["chase_focus", "chase_set", "chase_speed_full", "chase_distance_scale", "chase_elevation_offset_deg"]), ("Tool", &["tool_forward", "float"]), ("Comfort", &["spring"]), ("Pedals", &["pedals"])]),
    ("engine", &[("General", &["name", "seat"]), ("Output", &["power", "governor"]), ("Speed", &["idle_rpm", "rated_rpm", "start_s", "revs", "revs_s"])]),
    ("control", &[("General", &["name", "kind", "label"]), ("Input", &["key", "pad", "stick"]), ("Range", &["ends", "positions", "start"]), ("Seat card", &["shows"])]),
    ("pump", &[("General", &["name", "engine"]), ("Flow", &["drive", "power", "swash_s", "relief_load"])]),
    ("axle", &[("General", &["name", "body", "mount"]), ("Position", &["z", "y", "track"])]),
    ("wheels", &[("Size", &["radius", "width", "rim_radius", "mass", "color"]), ("Suspension", &["suspension_min", "suspension_max", "suspension_freq", "suspension_damping"]),
        ("Tyre", &["tyre_freq", "tyre_damping", "tyre_pressure", "wear", "keyed"]), ("Grip", &["friction", "longitudinal_friction", "lateral_friction", "rolling_resistance", "shear_gain", "slide_shear", "compact_depth"])]),
    ("track_pair", &[("General", &["name", "seat"]), ("Layout", &["x", "axle_y", "stations", "spacing", "radius", "width", "flat_length"]),
        ("Grip", &["friction", "keyed", "longitudinal_friction", "lateral_friction", "rolling_resistance", "shear_gain", "wear", "compact_depth", "ground_hold", "bearing_rows"])]),
    ("model", &[("Files", &["file", "rig", "axes", "offset"]), ("Parts", &["part_color", "inside", "leave_out", "leave_out_named", "frames", "see"]),
        ("Colour", &["color", "trim", "station_color", "lit"]), ("Packing", &["walk", "coarse", "walk_bodies", "rot_deg"])]),
    ("road_drive", &[("General", &["name", "engine", "axles"]), ("Pedals", &["throttle", "brake", "park", "steer"]), ("Steering", &["steer_max_deg", "steer_rate"]),
        ("Engine", &["engine_torque", "torque_curve", "torque_peak_at", "engine_inertia", "max_speed", "brake_torque"]),
        ("Gearbox", &["gear_ratios", "reverse_ratios", "differential_ratio", "shift_up_frac", "shift_down_idle"]), ("Traction", &["four_wheel_drive", "limited_slip"])]),
    ("wheel_drive", &[("General", &["name", "engine", "axles"]), ("Pedals", &["throttle", "brake", "park"]), ("Performance", &["rimpull", "top_speed", "rise_s", "brake_rise_s", "climb_boost", "stall_rpm"]),
        ("Engine braking", &["engine_brake", "engine_drag", "engine_drag_speed", "engine_drag_downshift", "shuttle_brake"]), ("Gearbox", &["gear_ratios", "reverse_ratios", "differential_ratio"])]),
    ("hydrostatic_drive", &[("General", &["name", "engine", "tracks"]), ("Inputs", &["left", "right", "brake"]),
        ("Performance", &["rimpull", "top_speed", "range", "stroke_s", "brake_rise_s", "pivot_speed", "turn_speed"]), ("Other", &["load_sense", "mass", "auto_idle_s"])]),
    ("hitch", &[("General", &["name", "body", "at"]), ("Coupling", &["couple", "brake", "ask_reach", "keep_reach", "unseated", "outlet", "takes"])]),
    ("winch", &[("Mounting", &["mount", "remote_mount", "lever"]), ("Rope", &["rated", "rate", "free_rate", "slack_n", "spool_n", "max_length", "rope_radius", "rope_kg_m", "rope_kn", "home_m", "home_ease_s"])]),
    ("steer", &[("General", &["name", "joint", "engine"]), ("Drive", &["torque", "rate_deg", "ask", "held"])]),
    ("roll_spring", &[("General", &["name", "joint", "body", "axle"]), ("Spring", &["k", "from_deg", "to_deg", "max"])]),
    ("wheel", &[("General", &["name", "like", "on", "at", "radius", "width", "mass"]), ("Mount", &["strut", "tyre"]), ("Drum", &["drum", "tread"]), ("Grip", &["friction", "longitudinal_friction", "lateral_friction", "keyed", "tyre_pressure", "flat_length"]), ("Ground", &["wear", "shear_gain", "slide_shear", "compact_depth", "rolling_resistance", "ride_damping"])]),
    ("frame", &[("General", &["name", "like", "parent", "at", "rot_deg"]), ("Motion", &["turn", "slide", "ask", "rate", "free"])]),
    ("track", &[("General", &["name", "like", "path"]), ("Belt", &["inertia", "damping", "longitudinal_friction", "lateral_friction"])]),
    ("motor", &[("General", &["name", "like", "engine", "out", "throttle"]), ("Torque", &["torque", "torque_curve", "torque_peak_at", "inertia"])]),
    ("gear", &[("General", &["name", "like", "in", "out"]), ("Ratio", &["ratio", "ratios", "select"]), ("Self-shifting box", &["shift_up_frac", "shift_down_idle", "shift_hold_s"])]),
    ("diff", &[("General", &["name", "like", "in", "out", "ratio"]), ("Slip", &["limited_slip", "lock"])]),
    ("brake", &[("General", &["name", "like", "on"]), ("Braking", &["torque", "ask", "rise_s", "unseated"])]),
    ("exciter", &[("General", &["name", "on"]), ("Vibration", &["run", "pack_s", "level_s"])]),
    ("grade_hold", &[("General", &["name", "body", "engine"]), ("Blade", &["edge", "tilt_lock", "step", "offset_max", "releases"])]),
];

/// The groups of a table, in order, with each one's keys: (group, keys). A table that is not hand-sorted is split by the first word of its keys
/// (`suspension_min`, `suspension_max` -> "Suspension"), with the required keys and lone keys under General / More.
pub fn groups_of(table: &str, keys: &[(String, bool)]) -> Vec<(String, Vec<String>)> {
    let base = table.split('.').next().unwrap_or(table);
    let mut out: Vec<(String, Vec<String>)> = vec![];
    if table == base { if let Some((_, gs)) = TABLES.iter().find(|(t, _)| *t == base) {
        let mut used: Vec<&str> = vec![];
        for (g, ks) in gs.iter() {
            let have: Vec<String> = ks.iter().filter(|k| keys.iter().any(|(x, _)| x == *k)).map(|k| k.to_string()).collect();
            used.extend(ks.iter().copied());
            if !have.is_empty() { out.push((g.to_string(), have)); }
        }
        let rest: Vec<String> = keys.iter().filter(|(k, _)| !used.contains(&k.as_str())).map(|(k, _)| k.clone()).collect();
        if !rest.is_empty() { out.push(("More".into(), rest)); }
        return out;
    } }
    // not hand-sorted: by first word
    let first = |k: &str| k.split('_').next().unwrap_or(k).to_string();
    let mut counts: std::collections::HashMap<String, usize> = Default::default();
    for (k, _) in keys { *counts.entry(first(k)).or_default() += 1; }
    let (mut general, mut more): (Vec<String>, Vec<String>) = (vec![], vec![]);
    let mut by_word: Vec<(String, Vec<String>)> = vec![];
    for (k, req) in keys {
        let w = first(k);
        if counts[&w] >= 3 && !matches!(w.as_str(), "min" | "max" | "start" | "rate" | "ask") {
            let g = { let mut c = w.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() };
            match by_word.iter_mut().find(|(n, _)| *n == g) { Some((_, v)) => v.push(k.clone()), None => by_word.push((g, vec![k.clone()])) }
        } else if *req || general.len() < 4 { general.push(k.clone()); } else { more.push(k.clone()); }
    }
    if !general.is_empty() { out.push(("General".into(), general)); }
    out.extend(by_word);
    if !more.is_empty() { out.push(("More".into(), more)); }
    out
}

/// The dock tabs' tables, under sub-headings: tab index -> [(heading, tables)].
pub fn tab_groups(tab: usize) -> &'static [(&'static str, &'static [&'static str])] {
    match tab {
        1 => &[("Engine and pump", &["engine_voice", "pump_voice", "track_voice"]), ("Drive and ground", &["drive_voice", "jolt_voice", "bed_voice", "ram_voice"]), ("One-shots", &["klonk", "horn"]), ("Loops", &["loop_voice"])],
        3 => &[("Bodies", &["body"]), ("Joints", &["joint", "plane"]), ("Hydraulics", &["pump", "ram"]), ("Steering and suspension", &["steer", "roll_spring"])],
        4 => &[("Seat and engine", &["seat", "passenger_seat", "engine"]), ("Tracks", &["track_pair", "hydrostatic_drive"]), ("Wheels and axles", &["wheels", "axle", "bogie", "wheel_drive", "road_drive"]), ("Running gear", &["wheel", "frame", "track", "exciter"]), ("Drivetrain", &["motor", "gear", "diff", "clutch", "brake"]),
               ("Towing and tools", &["hitch", "tow_eye", "winch", "bracket", "grade_hold"])],
        5 => &[("Controls", &["control"]), ("Panels", &["panel"]), ("Values", &["value"]), ("Signal filters", &["filter"])],
        6 => &[("Couplers and hooks", &["coupler", "s_pins", "catch", "hose", "hose_look", "hooks", "bucket"]), ("Loads and recovery", &["deck", "rings", "container", "tailgate", "recovery"]), ("Belts, intakes, shakers and the jaw", &["belt", "intake", "shaker", "jaw"]),
               ("Lights and cab", &["lamp", "wipers", "exhaust", "warning_light", "tell_tale", "key_fob", "driver", "screen", "light_bar"])],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_read_as_sentences_with_units_split_off() {
        assert_eq!(label("center_of_mass"), ("Center of mass".into(), None));
        assert_eq!(label("min_deg"), ("Min".into(), Some("°")));
        assert_eq!(label("steer_max_deg"), ("Steer max".into(), Some("°")));
        assert_eq!(label("idle_rpm"), ("Idle".into(), Some("rpm")));
        assert_eq!(label("start_s"), ("Start".into(), Some("s")));
        assert_eq!(label("rated_rpm"), ("Rated".into(), Some("rpm")));
        assert_eq!(label("name"), ("Name".into(), None));
        assert_eq!(label("m"), ("M".into(), None), "a one-word key that is a unit name stays a label");
        assert_eq!(label("fov_deg"), ("Field of view".into(), Some("°")));
    }

    #[test]
    fn hand_sorted_groups_keep_order_and_catch_strays() {
        let keys: Vec<(String, bool)> = ["name", "mass", "zzz_new_key", "center_of_mass"].iter().map(|k| (k.to_string(), false)).collect();
        let g = groups_of("body", &keys);
        assert_eq!(g[0].0, "General");
        assert_eq!(g[1], ("Mass and balance".to_string(), vec!["mass".to_string(), "center_of_mass".to_string()]));
        assert_eq!(g.last().unwrap().0, "More", "a key the table does not know lands in More");
    }

    #[test]
    fn other_tables_group_by_first_word() {
        let keys: Vec<(String, bool)> = [("name", true), ("alpha_one", false), ("alpha_two", false), ("alpha_three", false), ("solo", false)].iter().map(|(k, r)| (k.to_string(), *r)).collect();
        let g = groups_of("lamp", &keys);
        assert!(g.iter().any(|(n, v)| n == "Alpha" && v.len() == 3), "{:?}", g);
        assert!(g[0].1.contains(&"name".to_string()));
    }

    /// Every key of every hand-sorted table exists in the schema (a typo here would silently drop a key into More).
    #[test]
    fn hand_sorted_keys_exist_in_the_schema() {
        let schema = crate::server::schema();
        for (t, gs) in TABLES {
            let keys: Vec<&str> = schema["tables"][t]["fields"].as_array().map(|a| a.iter().filter_map(|f| f["key"].as_str()).collect()).unwrap_or_default();
            assert!(!keys.is_empty(), "table {} is not in the schema", t);
            for (g, ks) in gs.iter() { for k in ks.iter() { assert!(keys.contains(k), "{}.{} (group {}) is not a schema key", t, k, g); } }
        }
    }

    /// Every table the tabs name exists, and no table is named twice.
    #[test]
    fn tabs_name_real_tables_once() {
        let schema = crate::server::schema();
        let mut seen: Vec<&str> = vec![];
        for tab in [1usize, 3, 4, 5, 6] { for (_, ts) in tab_groups(tab) { for t in ts.iter() {
            assert!(!schema["tables"][t].is_null(), "tab {} names {} which is not a table", tab, t);
            assert!(!seen.contains(t), "{} is on two tabs", t);
            seen.push(t);
        } } }
    }
}

/// Whether a table may be offered for this item. An attachment or a coupler's tool (an item with `[hooks]` or `[s_pins]`) has no seat, engine, pump, lamps or
/// drive of its own; on the newest build it may have bodies on joints, rams, controls and a `[catch]`, on stable one body with a model, a bucket and recovery points.
pub fn table_allowed(item: &serde_json::Value, stable: bool, table: &str) -> bool {
    if item["hooks"].is_null() && item["s_pins"].is_null() { return true; }
    let base = ["hooks", "s_pins", "body", "model", "bucket", "recovery"];
    base.contains(&table) || (!stable && ["joint", "ram", "control", "catch"].contains(&table))
}

#[cfg(test)]
mod allowed_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn a_machine_is_offered_everything_and_an_attachment_only_what_it_may_have() {
        let machine = json!({"seat": [{"name": "cab"}]});
        assert!(table_allowed(&machine, false, "seat") && table_allowed(&machine, true, "engine"));
        let claw = json!({"s_pins": {"pins": []}});
        for t in ["body", "joint", "ram", "control", "catch", "model", "bucket", "recovery", "s_pins", "hooks"] { assert!(table_allowed(&claw, false, t), "{}", t); }
        for t in ["seat", "engine", "pump", "lamp", "wheels", "road_drive", "hitch", "tune"] { assert!(!table_allowed(&claw, false, t), "{}", t); }
        // on stable an attachment is one body without joints, rams or controls
        for t in ["joint", "ram", "control", "catch"] { assert!(!table_allowed(&claw, true, t), "{}", t); }
        assert!(table_allowed(&claw, true, "body"));
    }
}
