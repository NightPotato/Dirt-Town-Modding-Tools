//! The Tuning section of Mod Info: `[tune]` as a table of figures (value, min, max), with what the item's scripts read as `tune.<name>` beside it
//! and one click to add the figures a script reads that the table lacks.
use super::*;

/// The tuning figures the scripts read that `[tune]` does not hold, each once, in the order first read.
pub fn missing(item: &Value, texts: &[String]) -> Vec<String> {
    let have: Vec<String> = item["tune"].as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default();
    let mut out: Vec<String> = vec![];
    for t in texts { for n in crate::check::tune_reads(t) { if !have.contains(&n) && !out.contains(&n) { out.push(n); } } }
    out
}

/// A new figure: 1, between 0 and 10 (the checker wants the value inside its own range).
pub fn new_figure() -> Value { json!({"value": 1.0, "min": 0.0, "max": 10.0}) }

impl App {
    pub(super) fn tune_editor(&mut self, ui: &mut egui::Ui) {
        let mut p = self.project().clone();
        let files: Vec<String> = scripts::slots(&p["item"]).into_iter().map(|s| s.1).collect();
        let texts: Vec<String> = files.iter().map(|f| self.script_text(f)).collect();
        let lack = missing(&p["item"], &texts);
        let mut changed = false;
        let mut remove: Option<String> = None;
        let figs: Vec<String> = p["item"]["tune"].as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default();
        if figs.is_empty() { ui.label(RichText::new("No tuning figures. A script reads one as tune.<name>; the game's tuning page shows each between its min and max.").size(11.0).color(DIM)); }
        else {
            ui.label(RichText::new("each figure: value, lowest, highest").size(10.5).color(DIM));
            // one figure a block: its name, then value, min and max side by side (a five-column grid was wider than the panel and pushed it aside)
            for n in &figs {
                let reads = texts.iter().any(|t| crate::check::tune_reads(t).contains(n));
                ui.label(RichText::new(n).size(11.5).color(if reads { FG } else { DIM })).on_hover_text(if reads { "A script reads this" } else { "No script reads this figure" });
                ui.horizontal(|ui| {
                    for (k, tip) in [("value", "value"), ("min", "lowest the tuning page allows"), ("max", "highest the tuning page allows")] {
                        let mut v = p["item"]["tune"][n.as_str()][k].as_f64().unwrap_or(0.0);
                        if ui.add(egui::DragValue::new(&mut v).speed(0.01).max_decimals(4)).on_hover_text(tip).changed() { p["item"]["tune"][n.as_str()][k] = json!(v); changed = true; }
                    }
                    if ui.small_button("✕").on_hover_text("Remove this figure").clicked() { remove = Some(n.clone()); }
                });
            }
        }
        if let Some(n) = remove { if let Some(m) = p["item"]["tune"].as_object_mut() { m.remove(&n); if m.is_empty() { p["item"].as_object_mut().map(|i| i.remove("tune")); } } changed = true; }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let id = egui::Id::new("tune-new");
            let mut name: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
            ui.add(egui::TextEdit::singleline(&mut name).desired_width(110.0).hint_text("new figure"));
            let ok = crate::check::tune_name_ok(&name) && p["item"]["tune"].get(&name).is_none();
            if ui.add_enabled(ok, egui::Button::new("+ Add")).clicked() {
                if !p["item"]["tune"].is_object() { p["item"]["tune"] = json!({}); }
                p["item"]["tune"][name.as_str()] = new_figure(); name.clear(); changed = true;
            }
            ui.data_mut(|d| d.insert_temp(id, name));
        });
        if !lack.is_empty() {
            ui.add_space(2.0);
            ui.label(RichText::new(format!("Scripts read {} figure{} the table lacks: {}", lack.len(), if lack.len() == 1 { "" } else { "s" }, lack.join(", "))).size(11.0).color(WARN));
            if ui.button("Add the missing figures").clicked() {
                if !p["item"]["tune"].is_object() { p["item"]["tune"] = json!({}); }
                for n in &lack { if crate::check::tune_name_ok(n) { p["item"]["tune"][n.as_str()] = new_figure(); } }
                changed = true;
            }
        }
        if changed { self.commit(p); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_missing_figures_are_what_scripts_read_and_the_table_lacks() {
        let item = json!({"tune": {"hold_gain": {"value": 1, "min": 0, "max": 2}}});
        let src = "local g = tune.hold_gain\nlocal a = tune.float_at -- tune.in_comment\nlocal b = tune.float_at + tune.rate_2\n".to_string();
        assert_eq!(missing(&item, &[src]), vec!["float_at", "rate_2"]);
        assert!(missing(&json!({}), &[]).is_empty());
    }
}
