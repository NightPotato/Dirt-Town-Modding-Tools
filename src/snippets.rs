//! Script templates, the part that needs no window: what a template is, how its header is read and how its parameters are filled. The window's use of them
//! is in `native/templates.rs`; the repository server (`repo.rs`) reads the same format to index and check what is uploaded.
//!
//! ```text
//! -- template: Wheel spin
//! -- slot: render
//! -- describe: what it does
//! -- author: who made it (optional)
//! -- param: left_part = tag_wheel_l | what to enter (the default comes first)
//! -- tune: tag_radius = 0.5 0.1 2 | value, lowest, highest, then what it is
//! ... the script, `{{left_part}}` stands for a parameter ...
//! ```

/// The slots an item's scripts go in.
pub const SLOTS: [&str; 3] = ["step", "render", "cab"];

#[derive(Clone, Debug, PartialEq)]
pub struct Template { pub name: String, pub slot: String, pub describe: String, pub author: String, pub params: Vec<(String, String, String)>, pub tune: Vec<(String, [f64; 3], String)>, pub body: String, pub builtin: bool }

/// Read a template from its text. None when it names no template or its slot is not step, render or cab.
pub fn parse(text: &str, builtin: bool) -> Option<Template> {
    let (mut name, mut slot, mut describe, mut author) = (String::new(), String::new(), String::new(), String::new());
    let (mut params, mut tune) = (vec![], vec![]);
    let mut body_from = 0usize;
    for (i, line) in text.lines().enumerate() {
        let Some(rest) = line.strip_prefix("-- ") else { if line.trim().is_empty() && i == body_from { body_from += 1; continue; } break };
        let Some((key, val)) = rest.split_once(':') else { break };
        let val = val.trim();
        match key.trim() {
            "template" => name = val.to_string(),
            "slot" => slot = val.to_string(),
            "describe" => describe = val.to_string(),
            "author" => author = val.to_string(),
            "param" => { let (lhs, help) = val.split_once('|').unwrap_or((val, "")); let (n, d) = lhs.split_once('=').unwrap_or((lhs, "")); params.push((n.trim().to_string(), d.trim().to_string(), help.trim().to_string())); }
            "tune" => {
                let (lhs, help) = val.split_once('|').unwrap_or((val, ""));
                let Some((n, nums)) = lhs.split_once('=') else { break };
                let v: Vec<f64> = nums.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                if v.len() == 3 { tune.push((n.trim().to_string(), [v[0], v[1], v[2]], help.trim().to_string())); }
            }
            _ => break,
        }
        body_from = i + 1;
    }
    if name.is_empty() || !SLOTS.contains(&slot.as_str()) { return None; }
    let body: String = text.lines().skip(body_from).collect::<Vec<_>>().join("\n");
    Some(Template { name, slot, describe, author, params, tune, body: format!("{}\n", body.trim_start_matches('\n')), builtin })
}

/// The script text with each `{{param}}` replaced by what was entered (the default where nothing was).
pub fn fill(t: &Template, values: &[(String, String)]) -> String {
    let mut s = t.body.clone();
    for (n, d, _) in &t.params {
        let v = values.iter().find(|(k, _)| k == n).map(|(_, v)| v.trim()).filter(|v| !v.is_empty()).unwrap_or(d.as_str());
        s = s.replace(&format!("{{{{{}}}}}", n), v);
    }
    s
}

/// A file-name-safe id for a template: its name in lower case, letters and digits, `_` between, at most 48 characters.
pub fn id_of(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() { out.push(if c.is_ascii_alphanumeric() { c } else { '_' }); }
    let out: String = out.split('_').filter(|s| !s.is_empty()).collect::<Vec<_>>().join("_");
    out.chars().take(48).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_header_is_read_and_the_body_follows_it() {
        let t = parse("-- template: Spin\n-- slot: render\n-- author: Sam\n-- param: a = x | the a\n-- tune: f = 1 0 2 | a figure\nlocal a = \"{{a}}\"\n", false).unwrap();
        assert_eq!((t.name.as_str(), t.slot.as_str(), t.author.as_str()), ("Spin", "render", "Sam"));
        assert_eq!(t.params, vec![("a".to_string(), "x".to_string(), "the a".to_string())]);
        assert_eq!(t.body, "local a = \"{{a}}\"\n");
        assert_eq!(fill(&t, &[]), "local a = \"x\"\n");
        assert_eq!(fill(&t, &[("a".into(), "y".into())]), "local a = \"y\"\n");
        assert!(parse("-- template: A\n-- slot: wings\n", false).is_none());
    }

    #[test]
    fn an_id_is_safe_to_use_as_a_file_name() {
        assert_eq!(id_of("Wheel spin!"), "wheel_spin");
        assert_eq!(id_of("../../etc/passwd"), "etc_passwd");
        assert_eq!(id_of("  "), "");
        assert!(id_of(&"a".repeat(100)).len() <= 48);
    }
}

/// A template as text again: its header lines, then its body (what `parse` reads back).
pub fn to_text(t: &Template) -> String {
    let mut s = format!("-- template: {}\n-- slot: {}\n", t.name, t.slot);
    if !t.describe.is_empty() { s += &format!("-- describe: {}\n", t.describe); }
    if !t.author.is_empty() { s += &format!("-- author: {}\n", t.author); }
    for (n, d, h) in &t.params { s += &format!("-- param: {} = {}{}\n", n, d, if h.is_empty() { String::new() } else { format!(" | {}", h) }); }
    for (n, [v, lo, hi], h) in &t.tune { s += &format!("-- tune: {} = {} {} {}{}\n", n, v, lo, hi, if h.is_empty() { String::new() } else { format!(" | {}", h) }); }
    s + &t.body
}

#[cfg(test)]
mod round_trip_tests {
    use super::*;

    #[test]
    fn a_template_survives_being_written_out_and_read_back() {
        let t = parse("-- template: Spin\n-- slot: step\n-- describe: d\n-- author: Sam\n-- param: a = x | the a\n-- param: b =  | \n-- tune: f = 1.5 0 2 | a figure\nlocal a = \"{{a}}\"\n", false).unwrap();
        let back = parse(&to_text(&t), false).unwrap();
        assert_eq!(back, t);
    }
}
