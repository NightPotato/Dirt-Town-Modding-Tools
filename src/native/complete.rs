//! Auto-completion for the script editor: the word being typed (with its dots and colons, `machine.ra`) is matched against Luau's keywords and library, the
//! game's `machine` calls, the item's `tune` figures and the other words already in the script.

const KEYWORDS: &[&str] = &["and", "break", "continue", "do", "else", "elseif", "end", "false", "for", "function", "if", "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while"];

const LIBRARY: &[&str] = &[
    "math.abs", "math.acos", "math.asin", "math.atan", "math.atan2", "math.ceil", "math.clamp", "math.cos", "math.deg", "math.exp", "math.floor", "math.fmod", "math.huge", "math.log",
    "math.max", "math.min", "math.noise", "math.pi", "math.pow", "math.rad", "math.random", "math.round", "math.sign", "math.sin", "math.sqrt", "math.tan",
    "string.format", "string.len", "string.lower", "string.rep", "string.sub", "string.upper", "table.create", "table.insert", "table.remove", "table.sort", "table.unpack",
    "tonumber", "tostring", "type", "ipairs", "pairs", "select", "assert", "error", "print", "pcall", "next", "setmetatable", "getmetatable", "require",
];

const MACHINE: &[&str] = &[
    "machine.axis", "machine.body", "machine.brake_share", "machine.braking", "machine.chain_pull", "machine.chains", "machine.contacts", "machine.cut_force", "machine.drive_load",
    "machine.engine", "machine.forward_speed", "machine.grade", "machine.hands", "machine.impacts", "machine.is_copy", "machine.joint", "machine.joint_ask", "machine.joint_load",
    "machine.joint_range", "machine.joint_speed", "machine.lever", "machine.load", "machine.occupied", "machine.part", "machine.pressed", "machine.pump_load", "machine.ram",
    "machine.release", "machine.roller", "machine.rpm", "machine.running", "machine.speed", "machine.stalled", "machine.start_range", "machine.stick", "machine.stream_held",
    "machine.throttle", "machine.time", "machine.toast", "machine.top_speed", "machine.towing", "machine.track_speed", "machine.voice", "machine.wet",
    // the staging update: panels, values, belts, intakes, shakers, the jaw, towed machines
    "machine.belt", "machine.coupled", "machine.intake", "machine.jaw", "machine.latch", "machine.shaker", "machine.value", "machine.worked",
];

const METHODS: &[&str] = &[":turn", ":roll", ":range", ":value", ":error", ":ask", ":set", ":play", ":stop", ":pitch", ":volume", ":run", ":get", ":rocks", ":chewing", ":took", ":broke", ":carry", ":height", ":bears", ":spin", ":slide"];

/// The word before the cursor: where it starts (in characters) and what it is. Letters, digits, `_`, `.` and `:` belong to it.
pub fn word_before(text: &str, cursor: usize) -> (usize, String) {
    let chars: Vec<char> = text.chars().collect();
    let end = cursor.min(chars.len());
    let mut start = end;
    while start > 0 && (chars[start - 1].is_alphanumeric() || matches!(chars[start - 1], '_' | '.' | ':')) { start -= 1; }
    (start, chars[start..end].iter().collect())
}

/// What could finish `prefix`: the library and the game's calls first, then the item's tuning figures (`tune.name`), then the script's own words. At most `limit`.
pub fn candidates(prefix: &str, text: &str, tune: &[String], limit: usize) -> Vec<String> {
    if prefix.chars().count() < 2 { return vec![]; }
    let mut out: Vec<String> = vec![];
    let mut add = |s: &str, out: &mut Vec<String>| { if s.starts_with(prefix) && s != prefix && !out.iter().any(|o| o == s) { out.push(s.to_string()); } };
    for s in MACHINE.iter().chain(LIBRARY).chain(KEYWORDS) { add(s, &mut out); }
    // every call of the README's tables (the list the checker uses)
    for n in crate::scriptapi::MACHINE_CALLS { add(&format!("machine.{}", n), &mut out); }
    for t in tune { add(&format!("tune.{}", t), &mut out); }
    if let Some(i) = prefix.rfind(':') { for m in METHODS { add(&format!("{}{}", &prefix[..i], m), &mut out); } }
    // the script's own words (names it has declared or used), longest-first would bury the short ones: keep the order of appearance
    let mut word = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if c.is_alphanumeric() || matches!(c, '_' | '.') { word.push(c); }
        else { if word.chars().count() >= 3 && !word.starts_with(|d: char| d.is_ascii_digit()) { add(&word, &mut out); } word.clear(); }
    }
    out.truncate(limit);
    out
}

/// `text` with the word before `cursor` replaced by `chosen`; the new cursor position (in characters).
pub fn accept(text: &str, cursor: usize, chosen: &str) -> (String, usize) {
    let (start, _) = word_before(text, cursor);
    let chars: Vec<char> = text.chars().collect();
    let mut out: String = chars[..start].iter().collect();
    out.push_str(chosen);
    out.extend(chars[cursor.min(chars.len())..].iter());
    (out, start + chosen.chars().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_word_before_the_cursor_keeps_its_dots_and_colons() {
        assert_eq!(word_before("local x = machine.ra", 20), (10, "machine.ra".into()));
        assert_eq!(word_before("a = b + ", 8), (8, String::new()));
        assert_eq!(word_before("ram:ra", 6), (0, "ram:ra".into()));
    }

    #[test]
    fn the_staging_updates_calls_complete() {
        for (prefix, want) in [("machine.wor", "machine.worked"), ("machine.lat", "machine.latch"), ("machine.coup", "machine.coupled"), ("machine.bel", "machine.belt"), ("machine.sha", "machine.shaker"), ("machine.ja", "machine.jaw"), ("machine.intak", "machine.intake")] {
            assert!(candidates(prefix, "", &[], 8).iter().any(|c| c == want), "{} -> {}", prefix, want);
        }
        let m = candidates("shaker:r", "", &[], 8);
        assert!(m.iter().any(|c| c == "shaker:run") && m.iter().any(|c| c == "shaker:rocks"), "{:?}", m);
        assert!(candidates("jaw:ch", "", &[], 8).iter().any(|c| c == "jaw:chewing"));
    }

    #[test]
    fn the_game_library_tuning_and_the_scripts_own_words_complete() {
        let c = candidates("machine.ra", "", &[], 8);
        assert_eq!(c, vec!["machine.ram", "machine.rate"]);
        assert!(candidates("math.cl", "", &[], 8).contains(&"math.clamp".to_string()));
        assert_eq!(candidates("tune.ho", "", &["hold_gain".into(), "other".into()], 8), vec!["tune.hold_gain"]);
        assert!(candidates("fu", "", &[], 8).contains(&"function".to_string()));
        assert_eq!(candidates("lift_r", "local lift_ram = machine.ram(\"x\")\nlift_ram:range()", &[], 8), vec!["lift_ram"], "its own names, once");
        assert!(candidates("m", "", &[], 8).is_empty(), "one letter is too little");
        assert!(candidates("ram:ra", "", &[], 8).contains(&"ram:range".to_string()));
    }

    #[test]
    fn accepting_replaces_just_the_word() {
        let (t, c) = accept("x = machine.ra + 1", 14, "machine.ram");
        assert_eq!((t.as_str(), c), ("x = machine.ram + 1", 15));
    }
}
