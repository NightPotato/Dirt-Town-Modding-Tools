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
