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

// ---- the editor's helpers: indent after Enter, find ----

fn ends_word(t: &str, w: &str) -> bool { t == w || t.ends_with(&format!(" {}", w)) || t.ends_with(&format!("\t{}", w)) || t.ends_with(&format!("){}", w)) }

/// The whitespace a new line starts with, given the text before the Enter: the previous line's own indent, one more level when that line opens a block
/// (`then`, `do`, `else`, `repeat`, `function (...)`, `{`). The level is a tab unless the file indents with spaces.
pub fn auto_indent(before: &str) -> String {
    let line = before.rsplit('\n').next().unwrap_or("");
    let base: String = line.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
    let t = line.trim_end();
    let code = t.split("--").next().unwrap_or("").trim_end();
    let opens = ["then", "do", "else", "repeat"].iter().any(|w| ends_word(code, w)) || code.ends_with('{') || code.ends_with('(') || (code.ends_with(')') && (code.contains("function ") || code.contains("function(")));
    let unit = if before.contains("\n    ") && !before.contains("\n\t") && !before.starts_with('\t') { "    " } else { "\t" };
    format!("{}{}", base, if opens { unit } else { "" })
}

/// The next (or previous) match of `needle` from a character position, ignoring case: (start, end) in characters, wrapping round the text.
pub fn find(text: &str, needle: &str, from: usize, forward: bool) -> Option<(usize, usize)> {
    if needle.is_empty() { return None; }
    let (t, n): (Vec<char>, Vec<char>) = (text.to_lowercase().chars().collect(), needle.to_lowercase().chars().collect());
    if n.len() > t.len() { return None; }
    let hits: Vec<usize> = (0..=t.len() - n.len()).filter(|&i| t[i..i + n.len()] == n[..]).collect();
    if hits.is_empty() { return None; }
    let pick = if forward { hits.iter().find(|&&i| i >= from).or(hits.first()) } else { hits.iter().rev().find(|&&i| i + n.len() <= from).or(hits.last()) };
    pick.map(|&i| (i, i + n.len()))
}

pub fn count_matches(text: &str, needle: &str) -> usize {
    if needle.is_empty() { return 0; }
    let (t, n) = (text.to_lowercase(), needle.to_lowercase());
    t.matches(&n).count()
}

#[cfg(test)]
mod editor_tests {
    use super::*;

    #[test]
    fn a_new_line_keeps_the_indent_and_goes_in_after_a_block_opens() {
        assert_eq!(auto_indent("local x = 1"), "");
        assert_eq!(auto_indent("\tif a then"), "\t\t");
        assert_eq!(auto_indent("\t\tx = 1"), "\t\t");
        assert_eq!(auto_indent("for i = 1, 3 do"), "\t");
        assert_eq!(auto_indent("local function step(dt)"), "\t");
        assert_eq!(auto_indent("\tfoo(function(x)"), "\t\t");
        assert_eq!(auto_indent("\telse -- otherwise"), "\t\t", "a comment after the keyword does not hide it");
        assert_eq!(auto_indent("a\n    if b then"), "        ", "a file that indents with spaces gets spaces");
        assert_eq!(auto_indent("\tlocal t = {"), "\t\t");
        assert_eq!(auto_indent("\tlocal thenx = 2"), "\t", "a name that ends like a keyword is not one");
    }

    #[test]
    fn find_walks_the_matches_forward_and_back_and_wraps() {
        let t = "Foo bar foo\nFOO";
        assert_eq!(find(t, "foo", 0, true), Some((0, 3)));
        assert_eq!(find(t, "foo", 1, true), Some((8, 11)));
        assert_eq!(find(t, "foo", 12, true), Some((12, 15)));
        assert_eq!(find(t, "foo", 16, true), Some((0, 3)), "after the last one it wraps to the first");
        assert_eq!(find(t, "foo", 8, false), Some((0, 3)));
        assert_eq!(find(t, "foo", 0, false), Some((12, 15)), "before the first it wraps to the last");
        assert_eq!(find(t, "zzz", 0, true), None);
        assert_eq!(count_matches(t, "foo"), 3);
    }
}

/// What a script of this slot can use, for this kind of item: a few plain sentences the Scripts window shows under "What this script can use". They follow the
/// developers' README ("Scripts", "Making an attachment", the tow eye, the panel, the value, the belt and the rest).
pub fn hint(item: &Value, slot: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let attachment = !item["hooks"].is_null() || !item["s_pins"].is_null();
    let seatless = item["seat"].as_array().map_or(true, |a| a.is_empty());
    match slot {
        "step" => {
            out.push("step(dt) runs every tick on the game that simulates the machine, after the controls and before the rams are worked. start(how) may run once first: how is \"site\" (built from the site's row), \"new\" (built in play), \"stood\" (stood again, a respawn or a recovery), \"load\" (a save was loaded) or \"taken\" (another player's game handed the machine over). A script's variables are not saved: set what must last in a [[value]].".into());
            if attachment { out.push("This item is an attachment or a coupler's tool. While a bracket or coupler pins it, its step script runs on the carrier's game right after the carrier's own rams: machine.running(), rpm(), stalled() and occupied() read the carrier's engine and seat, machine.toast shows a line to the carrier's driver, and its controls are rows of the carrier's seat. Let go, it runs on its own game with its controls reading 0. It has no cab script and no voices.".into()); }
            else if seatless { out.push("This machine has no seat: its engine starts from a run signal and its controls stand on panels (machine.worked(name) says a panel control was worked; machine.latch(name) latches a panel toggle on). A [[value]], [[belt]], [[intake]], [[shaker]] or [[jaw]] works only at the share this script gives it (Value:set, Belt:run, Intake:run, Shaker:run, Jaw:run), whether or not the engine runs, and stops when the script stops: use machine.running() to stop them with the engine.".into()); }
            if item["hitch"].as_array().map_or(false, |a| !a.is_empty()) { out.push("A tractor with a fifth wheel: machine.pin_load() is the kg the coupled trailer's eye leaves on the pin, and machine.rate(kg, at) rates both axle lines' springs as if that load stood at the pin (a vector in the first body's frame); call it every tick, it costs nothing while the figures stay the same.".into()); }
            if item["motor"].as_array().map_or(false, |a| !a.is_empty()) { out.push("A drivetrain: a [[gear]] with ratios and a select reads a [[value]] the script sets (Value:set; 0 is neutral); machine.signal(\"unit.output\") reads any output, such as a wheel's load or a motor's rpm; machine.pressed(name) is a press control worked this tick.".into()); }
            if !item["tow_eye"].is_null() { out.push("A towed machine: machine.coupled() says whether a pin holds its tow eye. A ram with pump = \"hand\" moves at its ask whatever runs, so a script can wind a jack with ram:ask(-1).".into()); }
        }
        "render" => out.push("render(dt) runs after the physics on every game that has the machine, and only moves what is drawn and heard: Part:turn, Part:spin, Part:slide, Voice:load, Voice:hit, Voice:play. It cannot ask a ram.".into()),
        "cab" => out.push("cab(dt, fresh) runs only on the game whose eye is in this machine's cab, and moves the cab's dials and screens. A machine with no seat and an attachment have no cab script.".into()),
        _ => {}
    }
    out
}

#[cfg(test)]
mod hint_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn the_hint_follows_the_kind_of_item() {
        let machine = json!({"seat": [{"name": "cab"}]});
        let claw = json!({"s_pins": {"pins": []}});
        let crusher = json!({"seat": []});
        let trailer = json!({"seat": [], "tow_eye": {}});
        assert_eq!(hint(&machine, "step").len(), 1);
        assert!(hint(&claw, "step").iter().any(|t| t.contains("carrier's own rams")));
        assert!(hint(&crusher, "step").iter().any(|t| t.contains("no seat") && t.contains("Belt:run")));
        assert!(hint(&trailer, "step").iter().any(|t| t.contains("machine.coupled()")));
        assert!(hint(&machine, "render")[0].contains("cannot ask a ram"));
        assert!(hint(&machine, "nothing").is_empty());
    }
}
