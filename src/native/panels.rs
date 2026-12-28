//! The Interaction points pane: the item's `[[panel]]` rows, the places where a player on foot works some of the machine's controls (a crusher's control box,
//! a trailer's jack crank). Each is placed on the model (click it), moved with the view's arrows, given its reach, and given its controls by ticking them;
//! a control is on one panel at most, so ticking it on one takes it off the other. A machine with no seat, `[hooks]` or `[s_pins]` has every control on a
//! panel: the pane says which are on none.
use super::*;

enum Do { Add, Remove(usize), Select(usize), Place(usize), Set(usize, &'static str, Value), Clear(usize, &'static str), Tick(usize, String, bool) }

/// The controls a panel can work: every control but a select.
pub fn panel_controls(item: &Value) -> Vec<String> {
    item["control"].as_array().into_iter().flatten().filter(|c| c["kind"].as_str() != Some("select")).filter_map(|c| c["name"].as_str().map(String::from)).collect()
}

/// The controls on no panel, and the ones on more than one (by name).
pub fn unplaced(item: &Value) -> (Vec<String>, Vec<String>) {
    let mut count: std::collections::HashMap<String, usize> = Default::default();
    for p in item["panel"].as_array().into_iter().flatten() { for c in p["controls"].as_array().into_iter().flatten().filter_map(|x| x.as_str()) { *count.entry(c.to_string()).or_default() += 1; } }
    let all = panel_controls(item);
    (all.iter().filter(|c| !count.contains_key(*c)).cloned().collect(), count.into_iter().filter(|(_, n)| *n > 1).map(|(c, _)| c).collect())
}

/// Put a control on panel `i` (and off every other panel), or take it off panel `i`.
pub fn tick(item: &mut Value, i: usize, control: &str, on: bool) {
    let Some(ps) = item["panel"].as_array_mut() else { return };
    for (k, p) in ps.iter_mut().enumerate() {
        if !p["controls"].is_array() { p["controls"] = json!([]); }
        let list = p["controls"].as_array_mut().unwrap();
        list.retain(|x| x.as_str() != Some(control) || (k == i && on));
        if k == i && on && !list.iter().any(|x| x.as_str() == Some(control)) { list.push(json!(control)); }
    }
}

impl App {
    /// The Interaction points pane (Tools → Interaction points…).
    pub(super) fn panels_pane(&mut self, ui: &mut egui::Ui) {
        let proj = self.project().clone();
        let item = &proj["item"];
        if item.is_null() { ui.label(RichText::new("  Open or start a vehicle first.").color(DIM)); return; }
        let panels = item["panel"].as_array().cloned().unwrap_or_default();
        let controls = panel_controls(item);
        let kind_of = |n: &str| item["control"].as_array().and_then(|a| a.iter().find(|c| c["name"] == n)).and_then(|c| c["kind"].as_str()).unwrap_or("axis").to_string();
        let bodies: Vec<String> = item["body"].as_array().into_iter().flatten().filter_map(|b| b["name"].as_str().map(String::from)).collect();
        let seatless = item["seat"].as_array().map_or(true, |a| a.is_empty()) && item["hooks"].is_null() && item["s_pins"].is_null();
        let (none, twice) = unplaced(item);
        let mut acts: Vec<Do> = vec![];

        egui::ScrollArea::vertical().id_salt("panels-pane").auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                ui.label(RichText::new("Where a player on foot works the machine's controls: a control box, a crank. Place each point on the model, give it its reach, and tick the controls it works (a control is on one point at most).").size(11.0).color(DIM));
                ui.horizontal_wrapped(|ui| {
                    if primary(ui, "+ Add a point").on_hover_text("A new panel row: then click Place on the model").clicked() { acts.push(Do::Add); }
                    let mut on = self.show.panels;
                    if ui.checkbox(&mut on, "Show in the view").changed() { self.show.panels = on; }
                });
                if seatless && !none.is_empty() { ui.label(RichText::new(format!("On no point (a machine with no seat works every control from a panel): {}", none.join(", "))).size(11.0).color(WARN)); }
                if !twice.is_empty() { ui.label(RichText::new(format!("On more than one point: {}", twice.join(", "))).size(11.0).color(ERR)); }
                if panels.is_empty() { ui.label(RichText::new("No interaction points yet.").color(DIM)); }
                for (i, p) in panels.iter().enumerate() {
                    ui.add_space(6.0);
                    egui::Frame::new().stroke(Stroke::new(1.0, LINE)).corner_radius(4).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let mut name = p["name"].as_str().unwrap_or("").to_string();
                            if ui.add(egui::TextEdit::singleline(&mut name).desired_width(140.0)).on_hover_text("The panel's name (an id)").changed() { acts.push(Do::Set(i, "name", json!(name))); }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button("Remove").clicked() { acts.push(Do::Remove(i)); }
                                if ui.small_button("Select").on_hover_text("Select it in the view: drag its arrows to move it").clicked() { acts.push(Do::Select(i)); }
                            });
                        });
                        egui::Grid::new(("panel-grid", i)).num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
                            ui.label("At").on_hover_text("Where the panel stands, in the item's frame (+x left, +y up, +z front), metres");
                            ui.horizontal(|ui| {
                                let mut a: Vec<f64> = (0..3).map(|k| p["at"][k].as_f64().unwrap_or(0.0)).collect();
                                let mut ch = false;
                                for k in 0..3 { ch |= ui.add(egui::DragValue::new(&mut a[k]).speed(0.01).max_decimals(3).range(-50.0..=50.0)).changed(); }
                                if ch { acts.push(Do::Set(i, "at", json!(a))); }
                                if ui.button("Place on the model").on_hover_text("Click the model where the panel stands (Esc cancels)").clicked() { acts.push(Do::Place(i)); }
                            });
                            ui.end_row();
                            ui.label("Body").on_hover_text("The body the panel rides (the first body when left out)");
                            let cur = p["body"].as_str().unwrap_or("").to_string();
                            egui::ComboBox::from_id_salt(("panel-body", i)).selected_text(if cur.is_empty() { bodies.first().map_or("(first)".to_string(), |b| format!("{} (first)", b)) } else { cur.clone() }).show_ui(ui, |ui| {
                                for b in &bodies { if ui.selectable_label(*b == cur, b).clicked() { acts.push(Do::Set(i, "body", json!(b))); } }
                            });
                            ui.end_row();
                            ui.label("Reach").on_hover_text("How near a player stands to work it, across the ground (0.3 to 5 m)");
                            let mut r = p["reach"].as_f64().unwrap_or(1.5);
                            if ui.add(egui::DragValue::new(&mut r).speed(0.01).range(0.3..=5.0).suffix(" m")).changed() { acts.push(Do::Set(i, "reach", json!(r))); }
                            ui.end_row();
                            ui.label("Reach up").on_hover_text("And up or down (0.5 to 5 m)");
                            let mut r = p["reach_up"].as_f64().unwrap_or(2.5);
                            if ui.add(egui::DragValue::new(&mut r).speed(0.01).range(0.5..=5.0).suffix(" m")).changed() { acts.push(Do::Set(i, "reach_up", json!(r))); }
                            ui.end_row();
                            ui.label("Lead").on_hover_text("A condition (unit.output or not unit.output): while it stands, Use offers this panel first wherever the player stands. Optional.");
                            let mut l = p["lead"].as_str().unwrap_or("").to_string();
                            if ui.add(egui::TextEdit::singleline(&mut l).hint_text("optional").desired_width(180.0)).changed() { if l.trim().is_empty() { acts.push(Do::Clear(i, "lead")); } else { acts.push(Do::Set(i, "lead", json!(l.trim()))); } }
                            ui.end_row();
                        });
                        ui.add_space(2.0);
                        ui.label(RichText::new("Controls it works").size(11.0).color(DIM));
                        if controls.is_empty() { ui.label(RichText::new("The item has no controls yet (the Controls tab).").size(11.0).color(DIM)); }
                        let mine: Vec<String> = p["controls"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
                        let held = mine.iter().filter(|c| matches!(kind_of(c).as_str(), "axis" | "hold")).count();
                        ui.horizontal_wrapped(|ui| {
                            for c in &controls {
                                let mut on = mine.contains(c);
                                let elsewhere = !on && panels.iter().enumerate().any(|(k, q)| k != i && q["controls"].as_array().map_or(false, |a| a.iter().any(|x| x.as_str() == Some(c.as_str()))));
                                let r = ui.checkbox(&mut on, format!("{} ({})", c, kind_of(c)));
                                let r = if elsewhere { r.on_hover_text("On another point: ticking moves it here") } else { r };
                                if r.changed() { acts.push(Do::Tick(i, c.clone(), on)); }
                            }
                        });
                        if held > 1 { ui.label(RichText::new("A panel works at most one axis or hold control.").size(11.0).color(ERR)); }
                    });
                }
            });
        });

        if acts.is_empty() { return; }
        let mut p2 = proj.clone();
        let ctx = ui.ctx().clone();
        for a in acts {
            match a {
                Do::Add => {
                    let taken: Vec<String> = p2["item"]["panel"].as_array().into_iter().flatten().filter_map(|x| x["name"].as_str().map(String::from)).collect();
                    let name = forms::unique("panel", &taken);
                    if !p2["item"]["panel"].is_array() { p2["item"]["panel"] = json!([]); }
                    p2["item"]["panel"].as_array_mut().unwrap().push(json!({"name": name, "at": [0.0, 1.0, 0.0], "reach": 1.5, "controls": []}));
                    let i = p2["item"]["panel"].as_array().unwrap().len() - 1;
                    self.show.panels = true;
                    ctx.data_mut(|d| d.insert_temp(forms::pick_id(), forms::PickReq { row: format!("panel/{}", i), key: "at".into(), label: format!("interaction point {}", name) }));
                }
                Do::Remove(i) => { if let Some(a) = p2["item"]["panel"].as_array_mut() { if i < a.len() { a.remove(i); } if a.is_empty() { p2["item"].as_object_mut().unwrap().remove("panel"); } } }
                Do::Select(i) => { if let Some(at) = overlays::v3(&p2["item"]["panel"][i]["at"]) { self.show.panels = true; self.select_marker(&ctx, overlays::Marker { table: "panel", index: i, at }); } }
                Do::Place(i) => { self.show.panels = true; ctx.data_mut(|d| d.insert_temp(forms::pick_id(), forms::PickReq { row: format!("panel/{}", i), key: "at".into(), label: format!("interaction point {}", p2["item"]["panel"][i]["name"].as_str().unwrap_or("")) })); }
                Do::Set(i, k, v) => { p2["item"]["panel"][i][k] = v; }
                Do::Clear(i, k) => { if let Some(o) = p2["item"]["panel"][i].as_object_mut() { o.remove(k); } }
                Do::Tick(i, c, on) => tick(&mut p2["item"], i, &c, on),
            }
        }
        if p2 != proj { self.commit(p2); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_control_is_on_one_panel_at_most() {
        let mut item = json!({"control": [{"name": "a", "kind": "toggle"}, {"name": "b", "kind": "axis"}, {"name": "r", "kind": "select"}],
            "panel": [{"name": "p", "controls": ["a"]}, {"name": "q", "controls": []}]});
        assert_eq!(panel_controls(&item), vec!["a", "b"], "a select is on no panel");
        assert_eq!(unplaced(&item).0, vec!["b"]);
        tick(&mut item, 1, "a", true);
        assert_eq!(item["panel"][0]["controls"], json!([]), "ticking it on q takes it off p");
        assert_eq!(item["panel"][1]["controls"], json!(["a"]));
        tick(&mut item, 1, "a", false);
        assert_eq!(item["panel"][1]["controls"], json!([]));
        item["panel"][0]["controls"] = json!(["b"]); item["panel"][1]["controls"] = json!(["b"]);
        assert_eq!(unplaced(&item).1, vec!["b"]);
    }
}
