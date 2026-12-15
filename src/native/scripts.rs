//! Script slots of an item: `[scripts]` names a `.luau` file for `step`, `render` and `cab`. Edits live in the project (`scriptsText`, file -> text) until
//! export writes them; a file with no edit is read from the mod's folder.
use serde_json::{json, Value};

pub const KEYS: [&str; 3] = ["step", "render", "cab"];

pub fn template(key: &str) -> &'static str {
    match key {
        "step" => "-- step(dt) runs every tick on the game that simulates the machine, before the rams and the physics.\n-- Make handles once at the top: local lift = machine.ram(\"lift_ram\")\n\nfunction step(dt)\nend\n",
        "cab" => "-- cab(dt, fresh): called each tick while the player's view is inside this cab.\n-- fresh is true on the first tick after the view arrives.\n\nfunction cab(dt, fresh)\nend\n",
        "render" => "-- render(dt) runs every tick in every game that has the machine, after the physics.\n-- What is heard or seen of the machine goes here.\n\nfunction render(dt)\nend\n",
        _ => "",
    }
}

/// The slots in use, in the order step, render, cab: (key, file).
pub fn slots(item: &Value) -> Vec<(String, String)> {
    KEYS.iter().filter_map(|k| item["scripts"][*k].as_str().filter(|f| !f.is_empty()).map(|f| (k.to_string(), f.to_string()))).collect()
}

/// A file name for a new script: `<id>_<key>.luau`, numbered if the name is taken by another slot.
pub fn new_file(project: &Value, key: &str) -> String {
    let id: String = project["itemId"].as_str().or(project["item"]["id"].as_str()).filter(|s| !s.is_empty()).unwrap_or("vehicle").chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    let taken: Vec<String> = slots(&project["item"]).into_iter().map(|s| s.1).collect();
    let base = format!("{}_{}", id, key);
    let mut name = format!("{}.luau", base);
    let mut n = 2;
    while taken.contains(&name) { name = format!("{}{}.luau", base, n); n += 1; }
    name
}

/// Start using a script in a slot: the file name goes in `[scripts]` and the template becomes its text.
pub fn add(project: &mut Value, key: &str) -> String {
    let file = new_file(project, key);
    if !project["item"]["scripts"].is_object() { project["item"]["scripts"] = json!({}); }
    project["item"]["scripts"][key] = json!(file);
    if !project["scriptsText"].is_object() { project["scriptsText"] = json!({}); }
    project["scriptsText"][file.as_str()] = json!(template(key));
    file
}

/// Stop using a slot (the file itself is not touched).
pub fn remove(project: &mut Value, key: &str) {
    if let Some(o) = project["item"]["scripts"].as_object_mut() { o.remove(key); if o.is_empty() { project["item"].as_object_mut().map(|i| i.remove("scripts")); } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_come_out_in_order_and_empty_ones_are_skipped() {
        let item = json!({"scripts": {"cab": "c.luau", "step": "s.luau", "render": ""}});
        assert_eq!(slots(&item), vec![("step".to_string(), "s.luau".to_string()), ("cab".to_string(), "c.luau".to_string())]);
        assert!(slots(&json!({})).is_empty());
    }

    #[test]
    fn adding_and_removing_a_script_keeps_the_project_consistent() {
        let mut p = json!({"itemId": "my truck!", "item": {}});
        let f = add(&mut p, "step");
        assert_eq!(f, "my_truck__step.luau");
        assert_eq!(p["item"]["scripts"]["step"], "my_truck__step.luau");
        assert!(p["scriptsText"][f.as_str()].as_str().unwrap().contains("function step(dt)"));
        // a second slot gets its own file; a name already used by a slot is numbered
        let g = add(&mut p, "render");
        assert_eq!(g, "my_truck__render.luau");
        p["item"]["scripts"]["cab"] = json!("my_truck__step2.luau");
        assert_eq!(new_file(&p, "step"), "my_truck__step3.luau", "step and step2 are taken by slots, so the next is numbered 3");
        remove(&mut p, "step"); remove(&mut p, "render"); remove(&mut p, "cab");
        assert!(p["item"].get("scripts").is_none(), "no slots left: the table goes");
    }

    #[test]
    fn every_template_defines_its_function() {
        for k in KEYS { assert!(template(k).contains(&format!("function {}(", k)), "{}", k); }
        assert_eq!(template("other"), "");
    }
}
