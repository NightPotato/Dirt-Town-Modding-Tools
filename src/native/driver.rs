//! The Driver rigging window: the driver figure sits in the seat and its hands and feet go to marks of the model, found by name (`<part>_grip`,
//! `<part>_pad`…). Detect fills the figure from the marks the model has; the rest is the `driver` table, with a report of which marks are missing.
use super::theme::*;
use super::ui::*;
use super::{forms, App};
use eframe::egui::{self, RichText};
use serde_json::{json, Value};

/// The names of the model's parts: a .blend's model parts, a mod's mesh parts.
pub fn part_names(proj: &Value, objs: &[super::viewport::Obj]) -> Vec<String> {
    if proj["source"]["kind"] == "blend" { proj["parts"].as_array().map(|a| a.iter().filter_map(|p| p["name"].as_str().map(String::from)).collect()).unwrap_or_default() }
    else { objs.iter().map(|o| o.name.clone()).collect() }
}

/// The marks of a part: the parts named `<part>_<mark>`.
pub fn marks_of(parts: &[String], p: &str) -> Vec<String> {
    parts.iter().filter(|n| n.starts_with(&format!("{}_", p)) && n.len() > p.len() + 1).map(|n| n[p.len() + 1..].to_string()).collect()
}

fn has_any(s: &str, words: &[&str]) -> bool { words.iter().any(|w| s.contains(w)) }

/// The usual marks, found by name: the wheel's grip_l / grip_r (or its knob), levers and sticks with a grip or knob, pedals with a pad, a shifter.
pub fn detect(item: &Value, parts: &[String]) -> (Value, Vec<String>) {
    let mk = |p: &str| marks_of(parts, p);
    let seat = item["seat"].as_array().and_then(|a| a.first());
    let mut notes = vec![];
    let on = seat.and_then(|s| s["part"].as_str()).map(String::from).or_else(|| parts.iter().find(|p| p.starts_with("cab_seat") && mk(p).is_empty()).cloned()).unwrap_or_default();
    let n = |k: &str| item[k].as_array().map_or(0, |a| a.len());
    let clip = if n("road_drive") > 0 { "Drive_Truck" } else if n("track_pair") > 0 { "Drive_Dozer" } else if n("wheel_drive") > 0 { "Drive_Hauler" } else { "Drive_Truck" };
    notes.push(format!("Clip {}, from the drive this machine has.", clip));
    let mut row = json!({"seat": seat.and_then(|s| s["name"].as_str()).unwrap_or(""), "clip": clip, "on": on, "hands": [{}, {}], "feet": [{}, {}]});
    let wheel = parts.iter().find(|p| ((p.starts_with("cab_") && p.ends_with("wheel")) || p.starts_with("cab_steer")) && !mk(p).is_empty()).cloned();
    let mut levers: Vec<String> = parts.iter().filter(|p| p.starts_with("cab_") && has_any(&p[4..], &["lever", "stick", "tiller"]) && !has_any(p, &["_axis", "_knob", "_grip"]) && mk(p).iter().any(|m| m.starts_with("grip") || m.starts_with("knob"))).cloned().collect();
    let grip_of = |p: &str| { let m = mk(p); m.iter().find(|x| *x == "grip").or_else(|| m.iter().find(|x| *x == "knob")).or_else(|| m.iter().find(|x| x.starts_with("grip"))).cloned() };
    let rim = wheel.as_ref().map_or(false, |w| { let m = mk(w); m.iter().any(|x| x == "grip_l") && m.iter().any(|x| x == "grip_r") });
    if rim {
        let w = wheel.clone().unwrap();
        row["hands"] = json!([{"part": w, "mark": "grip_l"}, {"part": w, "mark": "grip_r"}]);
        notes.push(format!("Both hands on {}'s rim (marks grip_l, grip_r).", w));
        if let Some(sh) = parts.iter().find(|p| p.contains("shifter") && mk(p).iter().any(|m| m == "grip") && !has_any(p, &["_axis"])) {
            row["hands"][1]["shift"] = json!({"part": sh, "reach_s": 0.25, "throw_s": 0.3, "sweep_deg": 16, "pull_deg": 6, "lift": 0.04});
            notes.push(format!("Right hand throws {}.", sh));
        }
        if n("road_drive") > 0 { row["rim"] = json!({"wheel_ratio": 15}); notes.push("Rim on: the wheel turns with the road drive's steer.".into()); }
        else { notes.push("A rim needs a road drive: none here, so the hands just hold the marks.".into()); }
    } else {
        let mut h: Vec<Value> = vec![];
        if let Some(w) = &wheel { if let Some(m) = grip_of(w) { let mut x = json!({"part": w, "mark": m}); if m == "knob" { x["spinner"] = json!(true); x["ball"] = json!(true); } h.push(x); } }
        // the steering control takes the left hand
        levers.sort_by_key(|l| if l.contains("tiller") || l.contains("steer") { 0 } else { 1 });
        for l in &levers { if h.len() >= 2 { break; } if let Some(m) = grip_of(l) { let mut x = json!({"part": l, "mark": m}); if m == "knob" { x["ball"] = json!(true); } h.push(x); } }
        row["hands"] = json!([h.first().cloned().unwrap_or(json!({})), h.get(1).cloned().unwrap_or(json!({}))]);
        notes.push(if h.is_empty() { "No hand marks found: add empty nodes named <part>_grip or <part>_knob to the model.".to_string() } else { format!("Hands: {}.", h.iter().map(|x| format!("{}/{}", x["part"].as_str().unwrap_or(""), x["mark"].as_str().unwrap_or(""))).collect::<Vec<_>>().join(", ")) });
    }
    let pedals: Vec<&String> = parts.iter().filter(|p| p.contains("pedal") && mk(p).iter().any(|m| m == "pad")).collect();
    let pick = |words: &[&str]| pedals.iter().find(|p| has_any(p, words) && !has_any(p, &["_axis", "_pad"])).map(|p| p.to_string());
    let (accel, brake, decel) = (pick(&["accel", "throttle"]), pick(&["brake"]), pick(&["decel"]));
    let pad = |p: &str| json!({"part": p, "mark": "pad"});
    let left = decel.as_deref().map(pad).unwrap_or(json!({}));
    let right = match (&accel, &brake) { (Some(a), Some(b)) => { let mut x = pad(a); x["cross"] = json!({"part": b, "mark": "pad", "lift": 0.05}); x } (Some(a), None) => pad(a), (None, Some(b)) => pad(b), _ => json!({}) };
    row["feet"] = json!([left, right]);
    notes.push(if pedals.is_empty() { "No pedal pads found: add empty nodes named <pedal>_pad.".to_string() } else {
        let mut v = vec![]; if let Some(d) = &decel { v.push(format!("left on {}", d)); } if let Some(a) = &accel { v.push(format!("right on {}", a)); } if let Some(b) = &brake { v.push(format!("{} {}", if accel.is_some() { "crossing to" } else { "right on" }, b)); }
        format!("Feet: {}.", v.join(", ")) });
    (row, notes)
}

/// Every mark a hand or foot goes to: (who, part, mark, the node's name, whether the model has it).
pub fn targets(d: &Value, parts: &[String]) -> Vec<(String, String, bool)> {
    let mut out = vec![];
    let mut add = |who: String, part: Option<&str>, mark: Option<&str>| {
        let Some(part) = part.filter(|p| !p.is_empty()) else { return };
        let name = match mark.filter(|m| !m.is_empty()) { Some(m) => format!("{}_{}", part, m), None => part.to_string() };
        let ok = parts.is_empty() || parts.contains(&name);
        out.push((who, name, ok));
    };
    for (i, h) in d["hands"].as_array().into_iter().flatten().enumerate() {
        add(if i == 1 { "right hand" } else { "left hand" }.into(), h["part"].as_str(), h["mark"].as_str());
        if h["shift"].is_object() { add("shift lever".into(), h["shift"]["part"].as_str(), Some("grip")); }
    }
    for (i, f) in d["feet"].as_array().into_iter().flatten().enumerate() {
        add(if i == 1 { "right foot" } else { "left foot" }.into(), f["part"].as_str(), f["mark"].as_str());
        if f["cross"].is_object() { add(format!("{} foot, crossing to", if i == 1 { "right" } else { "left" }), f["cross"]["part"].as_str(), f["cross"]["mark"].as_str()); }
    }
    out
}

impl App {
    pub(super) fn driver_window(&mut self, ctx: &egui::Context) {
        if !self.driver_open { return; }
        let mut open = true;
        let proj = self.project().clone();
        let objs = self.scene.objects.clone();
        let parts = part_names(&proj, &objs);
        let item = proj["item"].clone();
        let mut do_create: Option<bool> = None; // Some(true): detect, Some(false): empty
        let (mut detect_again, mut remove) = (false, false);
        super::tool_win(egui::Window::new("Driver rigging").id(egui::Id::new("driver-win")).open(&mut open).collapsible(false).resizable(true).default_pos([300.0, 90.0]).default_size([560.0, 560.0]), self.dock_tools.then_some(self.view_rect).flatten()).show(ctx, |ui| {
            if item.is_null() || proj["source"]["kind"] == "none" { ui.label(RichText::new("Open a model first.").color(DIM)); return; }
            if !item["model"].is_object() { ui.label(RichText::new("A driver is drawn from the model: this item has no [model], so there is nothing to rig.").color(DIM)); return; }
            if item["seat"].as_array().map_or(true, |a| a.is_empty()) { ui.label(RichText::new("The driver sits in the seat: add a seat first (Drive tab).").color(DIM)); return; }
            let d = item["driver"].as_array().and_then(|a| a.first()).cloned();
            let Some(d) = d else {
                ui.label(RichText::new("This item has no driver yet. Create one from the marks the model has, then fix what the report says.").size(11.5).color(DIM));
                ui.add_space(6.0);
                ui.horizontal(|ui| { if primary(ui, "Create the driver from the model").clicked() { do_create = Some(true); } if ui.button("Start empty").clicked() { do_create = Some(false); } });
                return;
            };
            ui.horizontal(|ui| {
                if ui.button("Detect again").on_hover_text("Fill the figure from the marks the model has, by their names").clicked() { detect_again = true; }
                if ui.button("Remove the driver").clicked() { remove = true; }
            });
            if !self.driver_notes.is_empty() { ui.add_space(4.0); ui.label(RichText::new(format!("Detected: {}", self.driver_notes.join(" "))).size(11.0).color(ACC)); }
            ui.add_space(6.0);
            let ts = targets(&d, &parts);
            let bad = ts.iter().filter(|t| !t.2).count();
            section_bar(ui, "What the model has");
            ui.label(RichText::new(if bad > 0 { format!("{} of {} marks are missing from the model", bad, ts.len()) } else { format!("all {} marks are in the model", ts.len()) }).color(if bad > 0 { ERR } else { ACC }));
            for (who, name, ok) in &ts { ui.horizontal(|ui| { ui.label(RichText::new(if *ok { "✓" } else { "✗" }).color(if *ok { ACC } else { ERR })); ui.label(RichText::new(who).size(11.5)); ui.label(RichText::new(name).size(11.5).monospace().color(if *ok { FG } else { ERR })); }); }
            if ts.is_empty() { ui.label(RichText::new("No hand or foot goes to a mark yet.").size(11.5).color(DIM)); }
            ui.add_space(8.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| { self.edit_tables(ui, &["driver"]); });
        });
        if !open { self.driver_open = false; }
        if do_create.is_some() || detect_again || remove {
            let mut p = self.project().clone();
            if remove {
                if let Some(a) = p["item"]["driver"].as_array_mut() { if !a.is_empty() { a.remove(0); } if a.is_empty() { p["item"].as_object_mut().map(|o| o.remove("driver")); } }
                self.driver_notes.clear();
            } else if do_create == Some(false) {
                let s = &p["item"]["seat"][0];
                let row = json!({"seat": s["name"], "clip": "Drive_Truck", "on": s["part"].as_str().unwrap_or(""), "hands": [{}, {}], "feet": [{}, {}]});
                if !p["item"]["driver"].is_array() { p["item"]["driver"] = json!([]); }
                p["item"]["driver"].as_array_mut().unwrap().insert(0, row);
            } else {
                let (row, notes) = detect(&p["item"], &parts);
                self.driver_notes = notes;
                let keep = p["item"]["driver"][0]["turns"].clone();
                let mut row = row;
                if keep.is_object() { row["turns"] = keep; }
                if p["item"]["driver"].as_array().map_or(false, |a| !a.is_empty()) { p["item"]["driver"][0] = row; } else { p["item"]["driver"] = json!([row]); }
            }
            self.commit(p);
        }
        let _ = forms::unique;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(v: &[&str]) -> Vec<String> { v.iter().map(|s| s.to_string()).collect() }

    #[test]
    fn marks_are_the_parts_named_after_a_part() {
        let p = parts(&["cab_wheel", "cab_wheel_grip_l", "cab_wheel_grip_r", "cab_wheelbase", "pedal"]);
        assert_eq!(marks_of(&p, "cab_wheel"), ["grip_l", "grip_r"], "a longer name that only starts the same is not a mark");
    }

    #[test]
    fn a_truck_cab_with_a_rim_and_pedals_is_found_by_its_names() {
        let item = json!({"seat": [{"name": "seat", "part": "cab_seat"}], "road_drive": [{}]});
        let p = parts(&["cab_seat", "cab_wheel", "cab_wheel_grip_l", "cab_wheel_grip_r", "cab_shifter", "cab_shifter_grip", "cab_pedal_accel", "cab_pedal_accel_pad", "cab_pedal_brake", "cab_pedal_brake_pad"]);
        let (row, notes) = detect(&item, &p);
        assert_eq!(row["clip"], "Drive_Truck");
        assert_eq!(row["on"], "cab_seat");
        assert_eq!(row["hands"][0], json!({"part": "cab_wheel", "mark": "grip_l"}));
        assert_eq!(row["hands"][1]["mark"], "grip_r");
        assert_eq!(row["hands"][1]["shift"]["part"], "cab_shifter");
        assert_eq!(row["rim"], json!({"wheel_ratio": 15}));
        assert_eq!(row["feet"][1]["part"], "cab_pedal_accel");
        assert_eq!(row["feet"][1]["cross"]["part"], "cab_pedal_brake");
        assert_eq!(row["feet"][0], json!({}));
        assert!(notes.iter().any(|n| n.starts_with("Feet:")), "{:?}", notes);
        // every mark it chose is in the model
        assert!(targets(&row, &p).iter().all(|t| t.2));
    }

    #[test]
    fn a_dozer_with_levers_puts_the_steering_one_in_the_left_hand() {
        let item = json!({"seat": [{"name": "seat"}], "track_pair": [{}]});
        let p = parts(&["cab_lift_lever", "cab_lift_lever_grip", "cab_tiller", "cab_tiller_knob"]);
        let (row, _) = detect(&item, &p);
        assert_eq!(row["clip"], "Drive_Dozer");
        assert_eq!(row["hands"][0]["part"], "cab_tiller");
        assert_eq!(row["hands"][0]["ball"], true, "a knob is covered by the hand, not gripped");
        assert_eq!(row["hands"][1], json!({"part": "cab_lift_lever", "mark": "grip"}));
    }

    #[test]
    fn missing_marks_are_reported() {
        let d = json!({"hands": [{"part": "cab_wheel", "mark": "grip_l"}, {}], "feet": [{"part": "p", "mark": "pad", "cross": {"part": "q", "mark": "pad"}}, {}]});
        let t = targets(&d, &parts(&["cab_wheel_grip_l", "p_pad"]));
        assert_eq!(t.iter().map(|x| (x.1.as_str(), x.2)).collect::<Vec<_>>(), [("cab_wheel_grip_l", true), ("p_pad", true), ("q_pad", false)]);
    }
}
