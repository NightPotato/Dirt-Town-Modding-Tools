//! The game's Luau API as the developers' README lists it: the `machine.<name>` calls a script may use. The checker uses it to name a call the game does not have, and
//! the Scripts window completes from it. (Taken from the README's call tables: a new drop may add to it.)

/// Every `machine.<name>` of the README's call tables, in the order of the alphabet.
pub const MACHINE_CALLS: &[&str] = &[
    "axis", "belt", "body", "brake_share", "braking", "chain_pull", "chains", "contacts", "coupled", "cut_force", "drive_load", "engine", "forward_speed", "grade", "hands", "impacts",
    "intake", "is_copy", "jaw", "joint", "joint_ask", "joint_load", "joint_range", "joint_speed", "latch", "lever", "load", "occupied", "part", "pin_load", "pressed", "pump_load", "ram", "rate", "release",
    "roller", "rpm", "running", "shaker", "signal", "speed", "stalled", "start_range", "stick", "stream_held", "throttle", "time", "toast", "top_speed", "touching", "towing", "track_speed",
    "value", "voice", "walk", "wet", "worked",
];

/// The names a script uses as `machine.<name>` that are not in the README's list, in the order they first appear (comments are skipped; each name once).
pub fn unknown_machine_calls(script: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for line in script.lines() {
        let code = line.split("--").next().unwrap_or("");
        let b = code.as_bytes();
        let mut i = 0;
        while let Some(p) = code[i..].find("machine.") {
            let at = i + p;
            i = at + "machine.".len();
            // a whole word: not the tail of another name (`mymachine.x`)
            if at > 0 && (b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_' || b[at - 1] == b'.') { continue; }
            let name: String = code[i..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            if !name.is_empty() && !MACHINE_CALLS.contains(&name.as_str()) && !out.contains(&name) { out.push(name); }
        }
    }
    out
}

/// Every `Handle:method` of the README's call tables, by method name (the handle types differ, the names are checked together: a typo is caught, a real method on the wrong kind of handle is not).
pub const HANDLE_METHODS: &[&str] = &[
    "ask", "asleep", "bears", "brake", "broke", "carry", "chewing", "com", "command", "contacts", "cross_error", "engaged", "error", "float", "forward", "get",
    "ground", "height", "hit", "land", "let_go", "lever", "load", "locked", "mass", "nudge", "play", "position", "press", "range", "rate", "right", "roll", "rocks", "run", "set",
    "show", "slide", "spin", "stroke", "took", "touching", "travel", "turn", "up", "velocity", "water", "wiggle",
];

/// Luau's own string methods, which a script may call on any text.
const STRING_METHODS: &[&str] = &["byte", "find", "format", "gmatch", "gsub", "len", "lower", "match", "rep", "reverse", "split", "sub", "upper"];

/// The `:name(` methods a script calls that no handle of the README has, in the order they first appear. Methods the script defines itself (`function Thing:name(`) and Luau's string methods are left out; comments are skipped. A text scan: it cannot tell which handle a call is on.
pub fn unknown_handle_methods(script: &str) -> Vec<String> {
    let mut own: Vec<String> = vec![];
    for line in script.lines() {
        let code = line.split("--").next().unwrap_or("");
        if let Some(p) = code.find("function ") {
            let rest = &code[p + 9..];
            if let Some(c) = rest.find(':') { let n: String = rest[c + 1..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect(); if !n.is_empty() { own.push(n); } }
        }
    }
    let mut out: Vec<String> = vec![];
    for line in script.lines() {
        let code = line.split("--").next().unwrap_or("");
        let b = code.as_bytes();
        for (at, _) in code.match_indices(':') {
            // a call on a value: the colon follows a name, `)` or `]` and is followed by a name and `(`
            if at == 0 || !(b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_' || b[at - 1] == b')' || b[at - 1] == b']') { continue; }
            let name: String = code[at + 1..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            if name.is_empty() || !code[at + 1 + name.len()..].starts_with('(') { continue; }
            if HANDLE_METHODS.contains(&name.as_str()) || STRING_METHODS.contains(&name.as_str()) || own.contains(&name) || out.contains(&name) { continue; }
            out.push(name);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_sorted_and_has_no_repeats() {
        let mut s = MACHINE_CALLS.to_vec(); s.sort(); s.dedup();
        assert_eq!(s, MACHINE_CALLS.to_vec());
    }

    #[test]
    fn a_call_the_game_has_is_fine_and_one_it_has_not_is_named_once() {
        let s = "local r = machine.ram(\"a\")\nfunction step(dt)\n  if machine.running() then machine.torque(1) end\n  machine.torque(2) -- machine.fake()\nend\n";
        assert_eq!(unknown_machine_calls(s), vec!["torque".to_string()]);
    }

    #[test]
    fn another_names_tail_and_a_comment_are_not_calls() {
        assert!(unknown_machine_calls("local x = mymachine.foo\n-- machine.bar\nlocal y = self.machine.baz").is_empty());
    }

    #[test]
    fn every_official_script_uses_only_calls_in_the_list() {
        let dir = std::path::Path::new("../../Ref/official/examples_f2");
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut checked = 0;
        for ex in rd.flatten().filter(|e| e.path().is_dir()) {
            for f in std::fs::read_dir(ex.path()).into_iter().flatten().flatten().filter(|f| f.path().extension().map_or(false, |x| x == "luau")) {
                let text = std::fs::read_to_string(f.path()).unwrap();
                assert!(unknown_machine_calls(&text).is_empty(), "{}: {:?}", f.path().display(), unknown_machine_calls(&text));
                checked += 1;
            }
        }
        assert!(checked == 0 || checked >= 8, "{} scripts read", checked);
    }

    #[test]
    fn a_method_no_handle_has_is_named_once_and_own_and_string_methods_are_fine() {
        let s = "local j = machine.ram(\"a\")\nj:ask(-1)\nj:askk(1)\nj:askk(2) -- j:nope(1)\nfunction Thing:wind(x) end\nThing:wind(2)\nlocal t = (\"%d\"):format(3)\nx = a and b:c";
        assert_eq!(unknown_handle_methods(s), vec!["askk".to_string()]);
    }

    #[test]
    fn every_official_script_uses_only_methods_in_the_list() {
        let dir = std::path::Path::new("../../Ref/official/examples_f2");
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for ex in rd.flatten().filter(|e| e.path().is_dir()) {
            for f in std::fs::read_dir(ex.path()).into_iter().flatten().flatten().filter(|f| f.path().extension().map_or(false, |x| x == "luau")) {
                let text = std::fs::read_to_string(f.path()).unwrap();
                assert!(unknown_handle_methods(&text).is_empty(), "{}: {:?}", f.path().display(), unknown_handle_methods(&text));
            }
        }
    }
}
