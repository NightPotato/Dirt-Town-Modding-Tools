//! Live capture of gamepad, joystick and wheel inputs for the Controls window (the web editor used the browser's gamepad list; this reads the devices with
//! `gilrs`). A capture waits for one input: a button going down, or an axis moving more than 0.6 from where it rested when the capture began. A mapped
//! gamepad names its inputs as the game does (`A`, `LB`, `LS x`, `d-pad up`); any other device gives `<device> x`, `<device> axis 3`, `<device> button 4`.
use super::controls::Got;
use gilrs::{Axis, Button, EventType, Gilrs, MappingSource};
use std::collections::HashMap;

/// Whether gilrs knows what the device's inputs are (an SDL mapping, or the driver's own): then a right stick is `RS x`, not `axis 4`. A device with no mapping at all is a raw joystick.
pub fn is_labelled(s: MappingSource) -> bool { s != MappingSource::None }

/// A mapped gamepad's button as the game names it; a trigger is an axis end, so it is reported as one by the caller.
pub fn pad_button_name(b: Button) -> Option<&'static str> {
    Some(match b {
        Button::South => "A", Button::East => "B", Button::West => "X", Button::North => "Y",
        Button::LeftTrigger => "LB", Button::RightTrigger => "RB", Button::LeftTrigger2 => "LT", Button::RightTrigger2 => "RT",
        Button::Select => "Back", Button::Start => "Start", Button::LeftThumb => "LS click", Button::RightThumb => "RS click",
        Button::DPadUp => "d-pad up", Button::DPadDown => "d-pad down", Button::DPadLeft => "d-pad left", Button::DPadRight => "d-pad right",
        _ => return None,
    })
}

/// A mapped gamepad's stick axis, and whether its value must be turned round: the game (like the browser) counts a stick pushed down as positive, gilrs counts it as negative.
pub fn pad_axis_name(a: Axis) -> Option<(&'static str, bool)> {
    Some(match a { Axis::LeftStickX => ("LS x", false), Axis::LeftStickY => ("LS y", true), Axis::RightStickX => ("RS x", false), Axis::RightStickY => ("RS y", true), _ => return None })
}

/// A raw axis by its evdev code: the first two are `x` and `y`, the rest `axis 3`, `axis 4`…
pub fn raw_axis_name(code: u32) -> String { match code & 0xffff { 0 => "x".into(), 1 => "y".into(), n => format!("axis {}", n + 1) } }

/// A raw button by its evdev code: a joystick's buttons start at 0x120 (button 1), a gamepad's at 0x130.
pub fn raw_button_number(code: u32) -> u32 { let n = code & 0xffff; if (0x120..0x130).contains(&n) { n - 0x120 + 1 } else if n >= 0x130 { n - 0x130 + 1 } else { n + 1 } }

pub struct Pads {
    g: Option<Gilrs>,
    /// What every named input reads now (`LS x`, `A`, `left y`…), for driving the machine in Simulate: sticks -1..1 as the game counts them, buttons 0 or 1.
    live: HashMap<String, f32>,
    /// The unmapped devices in the order they spoke: the first is `left`, then `right`, `wheel`…
    raw_order: Vec<usize>,
    /// Where each raw axis rested when the capture began (or when it first spoke).
    rest: HashMap<(usize, u32), f32>,
}

impl Pads {
    pub fn new() -> Pads {
        let g = match Gilrs::new() { Ok(g) => { for (_, p) in g.gamepads() { tracing::info!(target: "pads", "device: {} ({:?})", p.name(), p.mapping_source()); } Some(g) } Err(e) => { tracing::warn!(target: "pads", "no gamepad support: {}", e); None } };
        Pads { g, live: HashMap::new(), raw_order: vec![], rest: HashMap::new() }
    }

    /// How many devices are connected.
    pub fn count(&self) -> usize { self.g.as_ref().map_or(0, |g| g.gamepads().count()) }

    /// Read the devices' events since the last call and return what every input reads now.
    pub fn live(&mut self) -> &HashMap<String, f32> {
        let Some(g) = self.g.as_mut() else { return &self.live };
        while let Some(ev) = g.next_event() {
            let id = usize::from(ev.id);
            let mapped = g.connected_gamepad(ev.id).map_or(false, |p| is_labelled(p.mapping_source()));
            match ev.event {
                EventType::AxisChanged(a, v, code) => {
                    if let Some((n, flip)) = pad_axis_name(a) { self.live.insert(n.into(), if flip { -v } else { v }); }
                    if !mapped {
                        if !self.raw_order.contains(&id) { self.raw_order.push(id); }
                        let dev = ["left", "right", "wheel", "pedals", "shifter", "handbrake"][self.raw_order.iter().position(|x| *x == id).unwrap_or(0).min(5)];
                        self.live.insert(format!("{} {}", dev, raw_axis_name(code.into_u32())), v);
                    }
                }
                EventType::ButtonChanged(b, v, _) if mapped => { if let Some(n) = pad_button_name(b) { self.live.insert(n.into(), v); } }
                EventType::ButtonPressed(b, _) if mapped => { if let Some(n) = pad_button_name(b) { self.live.insert(n.into(), 1.0); } }
                EventType::ButtonReleased(b, _) if mapped => { if let Some(n) = pad_button_name(b) { self.live.insert(n.into(), 0.0); } }
                EventType::Connected => tracing::info!(target: "pads", "connected: {}", g.connected_gamepad(ev.id).map_or("a device".to_string(), |p| p.name().to_string())),
                EventType::Disconnected => tracing::info!(target: "pads", "a device was disconnected"),
                _ => {}
            }
        }
        &self.live
    }

    /// A capture begins: forget old events and remember where every axis rests.
    pub fn begin(&mut self) {
        self.rest.clear();
        let Some(g) = self.g.as_mut() else { return };
        while g.next_event().is_some() {}
        for (id, gp) in g.gamepads() { for (a, _) in [(Axis::LeftStickX, 0), (Axis::LeftStickY, 0), (Axis::RightStickX, 0), (Axis::RightStickY, 0)] { self.rest.insert((usize::from(id), 0x1000 + a as u32), gp.value(a)); } }
    }

    /// The next input worth binding, or None. `dev` is 1 for a gamepad, 2 for a joystick or wheel (`device` is then the name the user gave it: left, wheel…).
    pub fn poll(&mut self, dev: usize, device: &str) -> Option<Got> {
        let g = self.g.as_mut()?;
        // a mapped gamepad is a gamepad; the stick list prefers devices that are not mapped, as the browser did
        let mapped: Vec<bool> = g.gamepads().map(|(_, p)| is_labelled(p.mapping_source())).collect();
        let any_mapped = mapped.iter().any(|m| *m);
        let any_raw = mapped.iter().any(|m| !*m);
        while let Some(ev) = g.next_event() {
            let id = usize::from(ev.id);
            let is_mapped = g.connected_gamepad(ev.id).map_or(false, |p| is_labelled(p.mapping_source()));
            if dev == 1 && !is_mapped && any_mapped { continue; }
            if dev == 2 && is_mapped && any_raw { continue; }
            match ev.event {
                EventType::ButtonPressed(b, code) => {
                    if dev == 1 {
                        let Some(n) = pad_button_name(b) else { continue };
                        return Some(if n == "LT" || n == "RT" { Got::Axis { name: n.into(), sign: 1 } } else { Got::Button(n.into()) });
                    }
                    return Some(Got::Button(format!("{} button {}", device, raw_button_number(code.into_u32()))));
                }
                EventType::AxisChanged(a, v, code) => {
                    if dev == 1 {
                        let Some((name, flip)) = pad_axis_name(a) else { continue };
                        let base = *self.rest.entry((id, 0x1000 + a as u32)).or_insert(0.0);
                        let (v, b) = if flip { (-v, -base) } else { (v, base) };
                        if (v - b).abs() > 0.6 { return Some(Got::Axis { name: name.into(), sign: if v - b < 0.0 { -1 } else { 1 } }); }
                    } else {
                        let key = (id, code.into_u32());
                        let base = *self.rest.entry(key).or_insert(v);
                        if (v - base).abs() > 0.6 { return Some(Got::Axis { name: format!("{} {}", device, raw_axis_name(code.into_u32())), sign: if v - base < 0.0 { -1 } else { 1 } }); }
                    }
                }
                _ => {}
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_and_sticks_are_named_as_the_game_names_them() {
        assert_eq!(pad_button_name(Button::South), Some("A"));
        assert_eq!(pad_button_name(Button::LeftTrigger), Some("LB"), "a shoulder button is LB, the trigger is LT");
        assert_eq!(pad_button_name(Button::LeftTrigger2), Some("LT"));
        assert_eq!(pad_button_name(Button::DPadLeft), Some("d-pad left"));
        assert_eq!(pad_button_name(Button::Mode), None, "the guide button is not bindable");
        assert_eq!(pad_axis_name(Axis::LeftStickY), Some(("LS y", true)), "up is negative in the game's own count, positive for gilrs");
        assert_eq!(pad_axis_name(Axis::RightStickX), Some(("RS x", false)));
        assert_eq!(pad_axis_name(Axis::LeftZ), None);
    }

    #[test]
    fn a_raw_device_is_named_by_its_codes() {
        assert_eq!(raw_axis_name(0), "x");
        assert_eq!(raw_axis_name(1), "y");
        assert_eq!(raw_axis_name(2), "axis 3");
        assert_eq!(raw_axis_name(0x3_0005), "axis 6", "only the evdev code counts");
        assert_eq!(raw_button_number(0x120), 1);
        assert_eq!(raw_button_number(0x123), 4);
        assert_eq!(raw_button_number(0x130), 1);
        assert_eq!(raw_button_number(5), 6);
    }
}

#[cfg(test)]
mod label_tests {
    use super::*;

    #[test]
    fn a_driver_mapped_pad_counts_as_a_gamepad_and_only_a_bare_device_is_raw() {
        assert!(is_labelled(MappingSource::SdlMappings));
        assert!(is_labelled(MappingSource::Driver), "its right stick is RS x and RS y too");
        assert!(!is_labelled(MappingSource::None));
        assert_eq!(pad_axis_name(Axis::RightStickY), Some(("RS y", true)));
    }
}
