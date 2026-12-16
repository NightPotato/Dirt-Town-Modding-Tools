//! Control bindings: which key, gamepad input or joystick input drives each `[[control]]`. A device holds at most two bindings per control, stored as one
//! string or a list of two; an axis is bound as `positive / negative` (two inputs) or one axis input (`LS y`, `-RS x`), at most 64 bytes each.
use serde_json::{json, Value};

pub const DEVS: [&str; 3] = ["key", "pad", "stick"];
pub const DEV_LABEL: [&str; 3] = ["Keyboard and mouse", "Gamepad", "Joystick and wheel"];
pub const MOUSE_NAMES: [&str; 5] = ["LMB", "MMB", "RMB", "Mouse 4", "Mouse 5"];
pub const PAD_BUTTONS: [&str; 16] = ["A", "B", "X", "Y", "LB", "RB", "LT", "RT", "Back", "Start", "LS click", "RS click", "d-pad up", "d-pad down", "d-pad left", "d-pad right"];
pub const PAD_AXES: [&str; 4] = ["LS x", "LS y", "RS x", "RS y"];
pub const STICK_DEVICES: [&str; 6] = ["left", "right", "wheel", "pedals", "shifter", "handbrake"];
pub const KINDS: [(&str, &str); 4] = [("axis", "Axis (-1 to 1: a lever, a stick)"), ("hold", "Hold (0 or 1 while held)"), ("press", "Press (1 for one tick)"), ("toggle", "Toggle (latches on and off)")];

/// One input as it was captured.
#[derive(Clone, Debug, PartialEq)]
pub enum Got { Key(String), Mouse(String), Button(String), Axis { name: String, sign: i8 }, Text(String) }

impl Got {
    pub fn is_axis(&self) -> bool { matches!(self, Got::Axis { .. }) }
    /// The input as it is written in a binding.
    pub fn text(&self) -> String {
        match self { Got::Key(n) | Got::Mouse(n) | Got::Button(n) | Got::Text(n) => n.clone(), Got::Axis { name, sign } => format!("{}{}", if *sign < 0 { "-" } else { "" }, name) }
    }
}

/// The text of an axis binding from the inputs captured: one axis input alone, or `positive / negative`.
pub fn axis_text(first: &Got, second: Option<&Got>) -> String {
    match (first, second) { (f, None) => f.text(), (f, Some(s)) => format!("{} / {}", f.text(), s.text()) }
}

pub fn binding_list(ctrl: &Value, dev: &str) -> Vec<String> {
    match &ctrl[dev] {
        Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(String::from)).take(2).collect(),
        Value::String(s) if !s.is_empty() => vec![s.clone()],
        _ => vec![],
    }
}

/// Put `text` in a slot (0 or 1) of a device's bindings, or clear the slot (`None`). A single binding is stored as a string, two as a list, none not at all.
pub fn set_binding(ctrl: &mut Value, dev: &str, slot: usize, text: Option<&str>) {
    let mut cur = binding_list(ctrl, dev);
    match text { None => { if slot < cur.len() { cur.remove(slot); } } Some(t) => { if slot >= cur.len() { cur.push(t.to_string()); } else { cur[slot] = t.to_string(); } } }
    cur.retain(|s| !s.is_empty());
    cur.truncate(2);
    let o = ctrl.as_object_mut().expect("a control row is an object");
    match cur.len() { 0 => { o.remove(dev); } 1 => { o.insert(dev.into(), json!(cur[0])); } _ => { o.insert(dev.into(), json!(cur)); } }
}

/// The next unbound (control, device) after `(i, d)`, skipping `select` controls.
pub fn next_empty(list: &[Value], i: usize, d: usize) -> Option<(usize, usize)> {
    for r in i..list.len() { for k in (if r == i { d + 1 } else { 0 })..3 { if list[r]["kind"] != "select" && binding_list(&list[r], DEVS[k]).is_empty() { return Some((r, k)); } } }
    None
}

/// A key as the game's binding text names it.
pub fn key_name(k: eframe::egui::Key) -> String {
    use eframe::egui::Key::*;
    let s = match k {
        Space => "Space", Enter => "Return", Tab => "Tab", Backspace => "Backspace", ArrowUp => "Up", ArrowDown => "Down", ArrowLeft => "Left", ArrowRight => "Right",
        ShiftLeft => "Left Shift", ShiftRight => "Right Shift", ControlLeft => "Left Ctrl", ControlRight => "Right Ctrl", AltLeft => "Left Alt", AltRight => "Right Alt", SuperLeft => "Left GUI", SuperRight => "Right GUI", CapsLock => "Caps Lock",
        PageUp => "PageUp", PageDown => "PageDown", Home => "Home", End => "End", Insert => "Insert", Delete => "Delete", Minus => "-", Equals => "=", OpenBracket => "[", CloseBracket => "]",
        Semicolon => ";", Quote => "'", Backtick => "`", Comma => ",", Period => ".", Slash => "/", Backslash => "\\", Plus => "=", Colon => ";", Pipe => "\\", Questionmark => "/",
        Num0 => "0", Num1 => "1", Num2 => "2", Num3 => "3", Num4 => "4", Num5 => "5", Num6 => "6", Num7 => "7", Num8 => "8", Num9 => "9",
        other => return format!("{:?}", other),
    };
    s.to_string()
}

/// A new control row of a kind, named after it (numbered if the name is taken), an axis with ends.
pub fn new_control(kind: &str, taken: &[String]) -> Value {
    let base = if kind == "axis" { "lever" } else { kind };
    let name = if !taken.iter().any(|t| t == base) { base.to_string() } else { super::forms::unique(base, taken) };
    let label = { let s = name.replace('_', " "); let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() };
    let mut c = json!({"name": name, "label": label, "kind": kind});
    if kind == "axis" { c["ends"] = json!(["Down", "Up"]); }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Key;

    #[test]
    fn a_device_holds_two_bindings_stored_as_a_string_or_a_list() {
        let mut c = json!({"name": "raise", "kind": "axis"});
        set_binding(&mut c, "key", 0, Some("W / S"));
        assert_eq!(c["key"], "W / S", "one binding is a plain string");
        set_binding(&mut c, "key", 1, Some("Up / Down"));
        assert_eq!(c["key"], json!(["W / S", "Up / Down"]));
        set_binding(&mut c, "key", 5, Some("third"));
        assert_eq!(binding_list(&c, "key").len(), 2, "a third is never kept: a high slot lands after the second at most");
        set_binding(&mut c, "key", 0, None);
        assert_eq!(binding_list(&c, "key").len(), 1);
        let last = binding_list(&c, "key")[0].clone();
        set_binding(&mut c, "key", 0, None);
        assert!(c.get("key").is_none(), "no bindings, no key (was {})", last);
        set_binding(&mut c, "pad", 0, Some(""));
        assert!(c.get("pad").is_none(), "an empty text binds nothing");
        // a slot replaced in place keeps the other
        set_binding(&mut c, "stick", 0, Some("a")); set_binding(&mut c, "stick", 1, Some("b")); set_binding(&mut c, "stick", 0, Some("c"));
        assert_eq!(c["stick"], json!(["c", "b"]));
    }

    #[test]
    fn axis_bindings_read_as_one_axis_or_positive_slash_negative() {
        let (w, s) = (Got::Key("W".into()), Got::Key("S".into()));
        assert_eq!(axis_text(&w, Some(&s)), "W / S");
        assert_eq!(axis_text(&Got::Axis { name: "LS y".into(), sign: -1 }, None), "-LS y");
        assert_eq!(axis_text(&Got::Axis { name: "RS x".into(), sign: 1 }, None), "RS x");
        assert_eq!(axis_text(&Got::Button("d-pad up".into()), Some(&Got::Button("d-pad down".into()))), "d-pad up / d-pad down");
        assert_eq!(axis_text(&Got::Mouse("RMB".into()), Some(&Got::Axis { name: "LT".into(), sign: 1 })), "RMB / LT");
        assert!(Got::Axis { name: "x".into(), sign: 1 }.is_axis() && !Got::Key("A".into()).is_axis());
    }

    #[test]
    fn next_empty_walks_devices_then_controls_and_skips_select() {
        let list = vec![json!({"name": "a", "kind": "axis", "key": "W / S", "pad": "LS y", "stick": "x"}), json!({"name": "range", "kind": "select"}), json!({"name": "b", "kind": "hold", "key": "Q"})];
        assert_eq!(next_empty(&list, 0, 0), Some((2, 1)), "a is full, the select one never asks, b needs a pad binding");
        assert_eq!(next_empty(&list, 2, 1), Some((2, 2)));
        assert_eq!(next_empty(&list, 2, 2), None);
    }

    #[test]
    fn keys_are_named_as_the_game_reads_them() {
        assert_eq!(key_name(Key::W), "W");
        assert_eq!(key_name(Key::Num5), "5");
        assert_eq!(key_name(Key::ArrowUp), "Up");
        assert_eq!(key_name(Key::Enter), "Return");
        assert_eq!(key_name(Key::F5), "F5");
        assert_eq!(key_name(Key::Space), "Space");
        assert_eq!(key_name(Key::OpenBracket), "[");
        assert_eq!((key_name(Key::ShiftLeft), key_name(Key::ControlRight), key_name(Key::AltLeft)), ("Left Shift".to_string(), "Right Ctrl".to_string(), "Left Alt".to_string()));
    }

    #[test]
    fn new_controls_are_named_by_kind_and_axes_get_ends() {
        let a = new_control("axis", &[]);
        assert_eq!((a["name"].as_str(), a["label"].as_str(), a["kind"].as_str()), (Some("lever"), Some("Lever"), Some("axis")));
        assert_eq!(a["ends"], json!(["Down", "Up"]));
        let b = new_control("axis", &["lever".to_string()]);
        assert_eq!(b["name"], "lever2");
        let h = new_control("hold", &[]);
        assert_eq!(h["name"], "hold");
        assert!(h.get("ends").is_none());
    }
}
