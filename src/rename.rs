//! Renaming a body, a joint, a ram, an engine and the like: everything that named the old name follows it, so a rename does not unlink the item.
//! The editor's one edit funnel calls `cascade` with the project as it was and as it is; a name that changed at its place in a table is rewritten
//! wherever the schema says a field refers to that table, in the signals `name.output` that read it, in a ram's `joint` and in the project's part binds.
use serde_json::{json, Value};

/// The tables whose rows other rows name.
const TARGETS: &[&str] = &["body", "joint", "ram", "engine", "axle", "seat", "pump", "container", "control", "belt", "grade_hold", "hydrostatic_drive", "track_pair", "screen", "hold"];

/// What a table's row is called when it changed: (table, old, new), one per row whose name was changed in place (the table keeps its length and no name was swapped).
fn renamed(old: &Value, new: &Value) -> Vec<(String, usize, String, String)> {
    let mut out = vec![];
    for t in TARGETS {
        let (Some(a), Some(b)) = (old["item"][*t].as_array(), new["item"][*t].as_array()) else { continue };
        if a.len() != b.len() { continue; }
        let names = |v: &[Value]| v.iter().map(|r| r["name"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>();
        let (an, bn) = (names(a), names(b));
        for i in 0..an.len() {
            if an[i] != bn[i] && !an[i].is_empty() && !bn[i].is_empty() { out.push((t.to_string(), i, an[i].clone(), bn[i].clone())); }
        }
    }
    out
}

/// The rows of `v[k]` to change in place. `get_mut`, never `v[k]` on a mutable value: indexing a missing key that way writes a `null` there, which the
/// checker then reads as an empty table (a joint renamed once left every joint with `axes = null`, "0 axes: 1 to 4 of them").
fn rows_mut<'a>(v: &'a mut Value, k: &str) -> impl Iterator<Item = &'a mut Value> { v.get_mut(k).and_then(|x| x.as_array_mut()).into_iter().flatten() }

fn swap_str(v: &mut Value, old: &str, new: &str) -> bool { if v.as_str() == Some(old) { *v = json!(new); true } else { false } }
/// `old.rest` or `not old.rest` become `new.rest`: a signal that reads one of the item's rows.
fn swap_signal(v: &mut Value, old: &str, new: &str) -> bool {
    let Some(s) = v.as_str() else { return false };
    let (neg, body) = match s.strip_prefix("not ") { Some(r) => ("not ", r), None => ("", s) };
    if let Some(rest) = body.strip_prefix(&format!("{}.", old)) { *v = json!(format!("{}{}.{}", neg, new, rest)); true } else { false }
}

/// Rewrite every reference to `old` (a row of `table`) in the item to `new`. Returns how many fields changed.
pub fn rewrite(item: &mut Value, schema: &Value, table: &str, old: &str, new: &str) -> usize {
    let mut n = 0;
    let unit = schema["unitTables"].as_array().map_or(false, |u| u.iter().any(|x| x == table));
    let tables: Vec<String> = schema["tables"].as_object().map(|t| t.keys().cloned().collect()).unwrap_or_default();
    for t in &tables {
        let fields = schema["tables"][t]["fields"].as_array().cloned().unwrap_or_default();
        let rows: Vec<&mut Value> = match item.get_mut(t.as_str()) { Some(Value::Array(a)) => a.iter_mut().collect(), Some(v @ Value::Object(_)) => vec![v], _ => continue };
        for row in rows {
            for f in &fields {
                let Some(k) = f["key"].as_str() else { continue };
                let Some(cell) = row.get_mut(k) else { continue };
                let is_ref = f["ref"].as_str() == Some(table);
                match f["type"].as_str() {
                    Some("ref") if is_ref => { if swap_str(cell, old, new) { n += 1; } }
                    Some("strlist") if is_ref => { if let Some(a) = cell.as_array_mut() { for x in a { if swap_str(x, old, new) { n += 1; } } } }
                    Some("signal") if unit => { if swap_signal(cell, old, new) { n += 1; } }
                    _ => {}
                }
                if unit && k == "needs" { if swap_signal(cell, old, new) { n += 1; } }
            }
        }
    }
    // the ram's own joint (`joint` or `joint.axis`) and a gimbal axis's `reads`
    if table == "joint" {
        for r in rows_mut(item, "ram") {
            if let Some(s) = r["joint"].as_str().map(String::from) {
                if s == old { r["joint"] = json!(new); n += 1; } else if let Some(rest) = s.strip_prefix(&format!("{}.", old)) { r["joint"] = json!(format!("{}.{}", new, rest)); n += 1; }
            }
        }
        for j in rows_mut(item, "joint") { for a in rows_mut(j, "axes") { if let Some(r) = a.get_mut("reads") { if swap_str(r, old, new) { n += 1; } } } }
    }
    // a control's prompts name signals in their conditions
    if unit { for c in rows_mut(item, "control") { for p in rows_mut(c, "prompts") { if let Some(w) = p.get_mut("when") { if swap_signal(w, old, new) { n += 1; } } } } }
    n
}

/// The project as it should be stored: the rows that were renamed in `new` have every reference to their old name followed. Returns the project and a line for each rename.
/// The `machine.<call>` functions that take a row of `table` by name as their first argument.
fn calls_for(table: &str) -> &'static [&'static str] {
    match table {
        "ram" => &["ram"], "joint" => &["joint", "joint_ask", "joint_load", "joint_range", "joint_speed", "axis"], "body" => &["body", "touching", "contacts"],
        "engine" => &["engine"], "control" => &["lever", "pressed", "stick"], "belt" => &["belt"],
        _ => &[],
    }
}

/// A script's text with `machine.<call>("old"` (or 'old') become `machine.<call>("new"`: only the first argument of the calls that take that row, so a message that happens to say the name is left alone. Returns the text and how many were changed.
pub fn rewrite_script(text: &str, table: &str, old: &str, new: &str) -> (String, usize) {
    let mut out = text.to_string();
    let mut n = 0;
    for call in calls_for(table) {
        for q in ['"', '\''] {
            let needle = format!("machine.{}({}{}", call, q, old);
            let mut from = 0;
            while let Some(p) = out[from..].find(&needle) {
                let at = from + p;
                let end = at + needle.len();
                // the name ends here: the closing quote, or a `.axis` of a gimbal joint
                let next = out[end..].chars().next();
                if next == Some(q) || (table == "joint" && next == Some('.')) {
                    out.replace_range(at..end, &format!("machine.{}({}{}", call, q, new));
                    n += 1;
                    from = at + format!("machine.{}({}{}", call, q, new).len();
                } else { from = end; }
            }
        }
    }
    (out, n)
}

/// What each renamed row's references are called now, by (table, row): a name typed letter by letter passes through names that another row has, which are not followed, and the references still carry the name before.
pub type Memo = std::collections::HashMap<(String, usize), String>;

pub fn cascade(old: &Value, mut new: Value, schema: &Value, memo: &mut Memo) -> (Value, Vec<String>) {
    let mut said = vec![];
    for (t, i, a, b) in renamed(old, &new) {
        let names: Vec<String> = new["item"][t.as_str()].as_array().into_iter().flatten().map(|r| r["name"].as_str().unwrap_or("").to_string()).collect();
        // two rows that traded names are not a rename
        let old_names: Vec<String> = old["item"][t.as_str()].as_array().into_iter().flatten().map(|r| r["name"].as_str().unwrap_or("").to_string()).collect();
        if old_names.contains(&b) && names.contains(&a) { continue; }
        // the name this row's references carry: the one last followed to, unless a row has it now
        let from = memo.get(&(t.clone(), i)).filter(|m| !names.contains(m)).cloned().unwrap_or(a.clone());
        if names.iter().filter(|n| **n == b).count() > 1 { memo.insert((t.clone(), i), from); continue; }
        memo.remove(&(t.clone(), i));
        if from == b { continue; }
        let mut n = rewrite(&mut new["item"], schema, &t, &from, &b);
        if t == "body" { if let Some(m) = new["bind"].as_object_mut() { for v in m.values_mut() { if swap_str(v, &from, &b) { n += 1; } } } }
        if let Some(sc) = new["scriptsText"].as_object_mut() { for v in sc.values_mut() { if let Some(text) = v.as_str().map(String::from) { let (nt, k) = rewrite_script(&text, &t, &from, &b); if k > 0 { *v = json!(nt); n += k; } } } }
        if n > 0 { said.push(format!("{} '{}' is now '{}': {} reference{} followed", t, from, b, n, if n == 1 { "" } else { "s" })); }
    }
    (new, said)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Renaming a joint, a control or a body writes no key the item did not have: no `axes = null` on every joint, no `ram = null` on an item without rams.
    #[test] fn a_rename_adds_no_keys() {
        let mut item = json!({"body": [{"name": "a"}, {"name": "b"}], "joint": [{"name": "j", "kind": "hinge", "parent": "a", "child": "b"}], "control": [{"name": "c", "kind": "axis"}]});
        let before = item.clone();
        for (t, o, n) in [("joint", "j", "k"), ("control", "c", "d"), ("body", "b", "e")] { rewrite(&mut item, &schema(), t, o, n); }
        let keys = |v: &Value| serde_json::to_string(v).unwrap().matches("null").count();
        assert_eq!(keys(&item), 0, "no nulls written: {}", item);
        assert_eq!(item["joint"][0].as_object().unwrap().len(), before["joint"][0].as_object().unwrap().len());
        assert!(item.get("ram").is_none() && item.get("pump").is_none());
    }
    fn schema() -> Value { serde_json::from_str(include_str!("../schema.json")).unwrap() }
    fn project() -> Value {
        json!({"item": {
            "body": [{"name": "hull"}, {"name": "arm"}],
            "joint": [{"name": "lift", "kind": "hinge", "parent": "hull", "child": "arm"}],
            "ram": [{"name": "lift_ram", "joint": "lift", "pump": "pump", "ask": "boom.value"}],
            "pump": [{"name": "pump"}],
            "control": [{"name": "boom", "kind": "axis"}],
            "catch": {"on": "hull", "jaws": ["arm", "arm"]},
            "panel": [{"name": "p", "body": "hull", "controls": ["boom"]}]},
          "bind": {"part_a": "hull"}})
    }
    fn rename_in(p: &Value, table: &str, i: usize, to: &str) -> Value { let mut n = p.clone(); n["item"][table][i]["name"] = json!(to); n }

    #[test] fn a_renamed_body_is_followed_by_what_names_it() {
        let p = project(); let (n, said) = cascade(&p, rename_in(&p, "body", 0, "frame"), &schema(), &mut Memo::new());
        assert_eq!(n["item"]["joint"][0]["parent"], "frame"); assert_eq!(n["item"]["catch"]["on"], "frame"); assert_eq!(n["item"]["panel"][0]["body"], "frame");
        assert_eq!(n["item"]["joint"][0]["child"], "arm"); assert_eq!(n["bind"]["part_a"], "frame");
        assert_eq!(said.len(), 1, "{:?}", said);
    }
    #[test] fn a_catchs_jaw_list_follows_too() { let p = project(); let (n, _) = cascade(&p, rename_in(&p, "body", 1, "stick"), &schema(), &mut Memo::new()); assert_eq!(n["item"]["catch"]["jaws"], json!(["stick", "stick"])); assert_eq!(n["item"]["joint"][0]["child"], "stick"); }
    #[test] fn a_renamed_joint_moves_its_rams() {
        let mut p = project(); p["item"]["ram"][0]["joint"] = json!("lift");
        let (n, _) = cascade(&p, rename_in(&p, "joint", 0, "boom_joint"), &schema(), &mut Memo::new());
        assert_eq!(n["item"]["ram"][0]["joint"], "boom_joint");
        let mut p = project(); p["item"]["joint"][0]["kind"] = json!("gimbal"); p["item"]["ram"][0]["joint"] = json!("lift.y");
        let (n, _) = cascade(&p, rename_in(&p, "joint", 0, "g"), &schema(), &mut Memo::new()); assert_eq!(n["item"]["ram"][0]["joint"], "g.y");
    }
    #[test] fn a_renamed_control_follows_in_signals_and_panels() {
        let p = project(); let (n, _) = cascade(&p, rename_in(&p, "control", 0, "lever"), &schema(), &mut Memo::new());
        assert_eq!(n["item"]["ram"][0]["ask"], "lever.value"); assert_eq!(n["item"]["panel"][0]["controls"], json!(["lever"]));
    }
    #[test] fn a_swap_or_a_new_row_is_left_alone() {
        let p = project(); let mut sw = p.clone(); sw["item"]["body"] = json!([{"name": "arm"}, {"name": "hull"}]);
        let (n, said) = cascade(&p, sw.clone(), &schema(), &mut Memo::new()); assert_eq!(n, sw); assert!(said.is_empty());
        let mut add = p.clone(); add["item"]["body"].as_array_mut().unwrap().push(json!({"name": "x"}));
        assert!(cascade(&p, add, &schema(), &mut Memo::new()).1.is_empty());
    }
    #[test] fn a_name_typed_through_another_rows_name_keeps_its_references() {
        let p = project(); let sc = schema(); let mut memo = Memo::new();
        // hull -> ar -> arm (a row has it) -> arm_ : the joint that hung from hull follows to arm_
        let s1 = rename_in(&p, "body", 0, "ar"); let (a, _) = cascade(&p, s1, &sc, &mut memo); assert_eq!(a["item"]["joint"][0]["parent"], "ar");
        let s2 = rename_in(&a, "body", 0, "arm"); let (b, said) = cascade(&a, s2, &sc, &mut memo); assert_eq!(b["item"]["joint"][0]["parent"], "ar"); assert!(said.is_empty());
        let s3 = rename_in(&b, "body", 0, "arm_"); let (c, _) = cascade(&b, s3, &sc, &mut memo); assert_eq!(c["item"]["joint"][0]["parent"], "arm_", "{:?}", c["item"]["joint"]);
    }
    #[test] fn a_script_that_names_the_row_follows_it() {
        let (t, n) = rewrite_script("local r = machine.ram(\"lift_ram\")\nmachine.toast(\"lift_ram\")\nlocal j = machine.joint('lift.y')", "ram", "lift_ram", "boom_ram");
        assert_eq!(n, 1); assert!(t.contains("machine.ram(\"boom_ram\")") && t.contains("toast(\"lift_ram\")"), "{}", t);
        let (t, n) = rewrite_script("machine.joint('lift.y') machine.joint_ask(\"lift\") machine.joint(\"lifter\")", "joint", "lift", "arm");
        assert_eq!(n, 2); assert!(t.contains("machine.joint('arm.y')") && t.contains("joint_ask(\"arm\")") && t.contains("\"lifter\""), "{}", t);
    }
    #[test] fn a_renamed_ram_changes_the_scripts_text_of_the_project() {
        let mut p = project(); p["scriptsText"] = json!({"step.luau": "local r = machine.ram(\"lift_ram\")"});
        let (n, said) = cascade(&p, rename_in(&p, "ram", 0, "boom_ram"), &schema(), &mut Memo::new());
        assert_eq!(n["scriptsText"]["step.luau"], "local r = machine.ram(\"boom_ram\")"); assert_eq!(said.len(), 1);
    }
    #[test] fn a_name_nothing_uses_is_just_a_rename() { let mut p = project(); p["item"]["pump"] = json!([{"name": "other"}]); let (_, said) = cascade(&p, rename_in(&p, "pump", 0, "p2"), &schema(), &mut Memo::new()); assert!(said.is_empty()); }
}
