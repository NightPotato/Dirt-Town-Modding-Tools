//! The game's Luau API as the developers' README lists it: the `machine.<name>` calls a script may use. The checker uses it to name a call the game does not have, and
//! the Scripts window completes from it. (Taken from the README's call tables: a new drop may add to it.)

/// Every `machine.<name>` of the README's call tables, in the order of the alphabet.
pub const MACHINE_CALLS: &[&str] = &[
    "axis", "belt", "body", "brake_share", "braking", "chain_pull", "chains", "contacts", "coupled", "cut_force", "drive_load", "engine", "forward_speed", "grade", "hands", "impacts",
    "intake", "is_copy", "jaw", "joint", "joint_ask", "joint_load", "joint_range", "joint_speed", "latch", "lever", "load", "occupied", "part", "pressed", "pump_load", "ram", "release",
    "roller", "rpm", "running", "shaker", "speed", "stalled", "start_range", "stick", "stream_held", "throttle", "time", "toast", "top_speed", "touching", "towing", "track_speed",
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
}
