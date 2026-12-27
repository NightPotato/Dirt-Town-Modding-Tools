//! The Scripts window's Data tab: a field that holds JSON (a governor, a seat's spring, a chase camera's focus, a driver's hands, `[model] frames`, a rig
//! row's points …) edited as JSON text. A form's Edit… button leaves a `forms::JsonReq`; the app takes it here, opens the Scripts window on the Data tab and
//! shows the field. Valid JSON is applied as you type (one undo step per burst, like any edit); invalid JSON says where it breaks and changes nothing.
use super::*;
use crate::rigrams;

pub struct JsonEdit { pub req: forms::JsonReq, pub text: String, pub err: Option<String> }

/// JSON colouring for the editor: keys, strings, numbers, true/false/null, punctuation.
pub fn layouter(ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap: f32) -> std::sync::Arc<egui::Galley> {
    let t = text.as_str();
    let font = egui::FontId::monospace(12.5);
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap;
    let fmt = |c: Color32| egui::TextFormat::simple(font.clone(), c);
    let b = t.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let start = i;
        let col = if c == b'"' {
            i += 1;
            while i < b.len() && b[i] != b'"' { if b[i] == b'\\' { i += 1; } i += 1; }
            i = (i + 1).min(b.len());
            // a string followed by a colon is a key
            let mut j = i; while j < b.len() && (b[j] == b' ' || b[j] == b'\t') { j += 1; }
            if j < b.len() && b[j] == b':' { hex(0x8fb4ff) } else { hex(0x98c379) }
        } else if c == b'-' || c.is_ascii_digit() {
            i += 1; while i < b.len() && (b[i].is_ascii_digit() || matches!(b[i], b'.' | b'e' | b'E' | b'+' | b'-')) { i += 1; }
            hex(0xe5a55b)
        } else if c.is_ascii_alphabetic() {
            while i < b.len() && b[i].is_ascii_alphabetic() { i += 1; }
            hex(0xc678dd)
        } else if matches!(c, b'{' | b'}' | b'[' | b']' | b',' | b':') { i += 1; DIM }
        else { i += 1; while i < b.len() && !matches!(b[i], b'"' | b'{' | b'}' | b'[' | b']' | b',' | b':') && !b[i].is_ascii_alphanumeric() && b[i] != b'-' { i += 1; } FG };
        // keep to char boundaries (strings may hold any text)
        let mut end = i.min(t.len()); while !t.is_char_boundary(end) { end += 1; }
        job.append(&t[start..end], 0.0, fmt(col));
        i = end;
    }
    ui.fonts_mut(|f| f.layout_job(job))
}

impl App {
    /// The document a request's field lives in: the item, or the rig file as the project holds it.
    fn json_doc(&self, root: &str) -> Value { if root == "rig" { rigrams::doc(self.project(), &self.state["rig"]) } else { self.project()["item"].clone() } }

    /// The field's value now (None when its row or key is gone).
    fn json_value(&self, r: &forms::JsonReq) -> Option<Value> {
        let mut d = self.json_doc(&r.root);
        forms::row_mut(&mut d, &r.row).and_then(|row| row.get(&r.key).cloned())
    }

    /// Take a form's Edit… request: open the Scripts window on the Data tab with that field.
    pub(super) fn take_json_req(&mut self, ctx: &egui::Context) {
        let Some(r) = ctx.data_mut(|d| d.remove_temp::<forms::JsonReq>(forms::json_req_id())) else { return };
        let v = self.json_value(&r).unwrap_or_else(|| json!({}));
        self.json_edit = Some(JsonEdit { text: serde_json::to_string_pretty(&v).unwrap_or_default(), req: r, err: None });
        self.json_mode = true;
        self.go(super::dock::Pane::Scripts);
    }

    /// The Data tab's editor, drawn in the Scripts window.
    pub(super) fn json_editor(&mut self, ui: &mut egui::Ui) {
        let Some(je) = &self.json_edit else { return };
        let req = je.req.clone();
        let now = self.json_value(&req);
        ui.label(RichText::new(format!("{}  ({})", req.label, if req.root == "rig" { "rig file" } else { "item" })).strong());
        let Some(now) = now else {
            ui.label(RichText::new("This field is gone (its row was removed or the key taken out).").color(WARN));
            return;
        };
        ui.label(RichText::new("JSON. Valid text is applied as you type (Ctrl+Z undoes it); text that does not parse changes nothing until it does.").size(11.0).color(DIM));
        let edit_id = egui::Id::new("json-edit");
        let focused = ui.ctx().memory(|m| m.has_focus(edit_id));
        let mut text = je.text.clone();
        // the value changed elsewhere (undo, another form) while the text was not being typed in: show it
        if !focused && serde_json::from_str::<Value>(&text).ok().as_ref() != Some(&now) { text = serde_json::to_string_pretty(&now).unwrap_or_default(); }
        let mut err = je.err.clone();
        let mut apply: Option<Value> = None;
        ui.horizontal(|ui| {
            if ui.small_button("Format").on_hover_text("Lay the JSON out again, indented").clicked() { if let Ok(v) = serde_json::from_str::<Value>(&text) { text = serde_json::to_string_pretty(&v).unwrap_or(text.clone()); } }
            match &err { Some(e) => { ui.label(RichText::new(e).size(11.0).color(ERR)); } None => { ui.label(RichText::new("valid").size(11.0).color(ACC)); } }
        });
        egui::ScrollArea::both().id_salt("jsonbody").auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                let lines = text.split('\n').count().max(1);
                let nums: String = (1..=lines).map(|n| n.to_string()).collect::<Vec<_>>().join("\n");
                ui.allocate_ui_with_layout(egui::vec2(34.0, 0.0), Layout::top_down(Align::Max), |ui| { ui.add_space(3.0); ui.add(egui::Label::new(RichText::new(nums).font(egui::FontId::monospace(12.5)).color(DIM)).wrap_mode(egui::TextWrapMode::Extend)); });
                let mut lay = |ui: &egui::Ui, t: &dyn egui::TextBuffer, _w: f32| layouter(ui, t, f32::INFINITY);
                let r = ui.add(egui::TextEdit::multiline(&mut text).id(edit_id).code_editor().desired_width(f32::INFINITY).desired_rows(18).layouter(&mut lay));
                if r.changed() {
                    match serde_json::from_str::<Value>(&text) {
                        Ok(v) => { err = None; if v != now { apply = Some(v); } }
                        Err(e) => err = Some(format!("line {}, column {}: {}", e.line(), e.column(), e.to_string().split(" at line").next().unwrap_or(""))),
                    }
                }
            });
        });
        if let Some(j) = self.json_edit.as_mut() { j.text = text; j.err = err; }
        if let Some(v) = apply {
            let mut p2 = self.project().clone();
            if req.root == "rig" {
                let mut d = rigrams::doc(&p2, &self.state["rig"]);
                if let Some(row) = forms::row_mut(&mut d, &req.row) { row[req.key.as_str()] = v; }
                p2["rigFile"] = d;
            } else if let Some(row) = forms::row_mut(&mut p2["item"], &req.row) { row[req.key.as_str()] = v; }
            self.commit(p2);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test] fn the_colouring_keeps_every_character() {
        let ctx = egui::Context::default();
        let src = "{\n  \"hz\": 1.6, \"on\": true, \"name\": \"é → x\",\n  \"at\": [-0.5e2, 3]\n}";
        let _ = ctx.run_ui(Default::default(), |ui| {
            let g = super::layouter(ui, &src, f32::INFINITY);
            assert_eq!(g.job.text, src);
        });
    }
    use eframe::egui;
}
