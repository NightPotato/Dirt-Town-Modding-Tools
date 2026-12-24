//! Forms generated from schema.json, as the web UI's fieldRow/formFor/arraySection did: every table of the item is edited in place on a copy
//! of the project JSON; the caller commits the copy when `changed` comes back true (undo and the checker follow from that).
use super::theme::*;
use super::ui::*;
use eframe::egui::{self, Color32, RichText, Stroke};
use serde_json::{json, Map, Value};

/// The names a field can point at: model parts, rows of other tables, and the signals units put out (`unit.output`).
pub struct Refs {
    parts: Vec<String>,
    names: std::collections::HashMap<String, Vec<String>>,
    pub signals: Vec<String>,
    toggles: Vec<String>,
    holds: Vec<String>,
}

impl Refs {
    pub fn new(item: &Value, schema: &Value, parts: Vec<String>) -> Refs {
        let mut names = std::collections::HashMap::new();
        let mut signals = vec![];
        for (t, rows) in item.as_object().into_iter().flatten() {
            if let Some(a) = rows.as_array() { names.insert(t.clone(), a.iter().filter_map(|r| r["name"].as_str().map(String::from)).collect::<Vec<_>>()); }
        }
        for t in schema["unitTables"].as_array().into_iter().flatten().filter_map(|x| x.as_str()) {
            for r in item[t].as_array().into_iter().flatten() {
                let Some(n) = r["name"].as_str() else { continue };
                let mut outs: Vec<String> = schema["outputs"][t].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
                if t == "control" && r["kind"] == "select" { outs.push("position".into()); }
                signals.extend(outs.into_iter().map(|o| format!("{}.{}", n, o)));
            }
        }
        // a ram can drive one axis of a gimbal or articulation as well as a whole joint: offer `joint.axis` beside `joint`
        for j in item["joint"].as_array().into_iter().flatten() {
            let Some(jn) = j["name"].as_str() else { continue };
            for a in j["axes"].as_array().into_iter().flatten().filter_map(|a| a["name"].as_str()) { names.entry("joint".to_string()).or_default().push(format!("{}.{}", jn, a)); }
        }
        let of_kind = |k: &str| item["control"].as_array().into_iter().flatten().filter(|c| c["kind"] == k).filter_map(|c| c["name"].as_str().map(String::from)).collect();
        Refs { parts, names, signals, toggles: of_kind("toggle"), holds: of_kind("hold") }
    }
    pub fn options(&self, kind: &str) -> Vec<String> {
        match kind {
            "part" => self.parts.clone(),
            "toggle" => self.toggles.clone(),
            "hold" => self.holds.clone(),
            k => self.names.get(k).cloned().unwrap_or_default(),
        }
    }
    fn taken(&self) -> Vec<String> { self.names.values().flatten().cloned().collect() }
}

/// A request to fill a position by clicking the model: the row (`recovery/2`, `joint/0/axes/1`, `model`), the key and a name for the banner.
#[derive(Clone, Debug, Default)]
pub struct PickReq { pub row: String, pub key: String, pub label: String }

/// A row the user is working on (opened or clicked): its overlay is drawn white. Set here, read by the app.
pub fn hl_id() -> egui::Id { egui::Id::new("dt-hl") }
pub fn pick_id() -> egui::Id { egui::Id::new("dt-pickreq") }
pub fn scroll_id() -> egui::Id { egui::Id::new("dt-scroll-to") }
pub fn open_id(table: &str, i: usize) -> egui::Id { egui::Id::new(("dt-rowopen", table.to_string(), i)) }

/// Which keys and tables the chosen game build lacks (schema.json "branches").
pub struct Branch<'a> { pub profile: &'a Value }
impl Branch<'_> {
    pub fn table_lacks(&self, t: &str) -> bool { self.profile["missingTables"].as_array().map_or(false, |a| a.iter().any(|x| x == t)) }
    pub fn key_lacks(&self, path: &str, key: &str) -> bool { self.profile["missingKeys"][path].as_array().map_or(false, |a| a.iter().any(|x| x == key || x == "*")) }
    pub fn max_rows(&self, t: &str, spec: &Value) -> Option<u64> { self.profile["maxRows"][t].as_u64().or(spec["max"].as_u64()) }
}

fn in_range(f: &Value, v: f64) -> bool { f["min"].as_f64().map_or(true, |m| v >= m) && f["max"].as_f64().map_or(true, |m| v <= m) }
fn mark_bad(ui: &egui::Ui, r: &egui::Response) { ui.painter().rect_stroke(r.rect.expand(1.0), 4.0, Stroke::new(1.0, ERR), egui::StrokeKind::Outside); }

pub fn unique(base: &str, taken: &[String]) -> String {
    let stem = base.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches('_');
    let stem = if stem.is_empty() { "item" } else { stem };
    (2..).map(|n| format!("{}{}", stem, n)).find(|c| !taken.contains(c)).unwrap()
}

/// The starting value of a key the user adds by hand (the "+ add key" list).
fn blank(f: &Value) -> Value {
    if let Some(d) = f.get("default") { return d.clone(); }
    match f["type"].as_str().unwrap_or("") {
        "bool" => json!(true), "vec3" => json!([0, 0, 0]), "str" | "id" => json!(""), "enum" => f["enum"][0].clone(), "strs2" => json!(["", ""]), "strlist" => json!([]), "any" => json!({}),
        _ => f["min"].as_f64().filter(|m| *m > 0.0).map(|m| json!(m)).unwrap_or(json!(0)),
    }
}

/// A new row of a table: its required keys, then what each table is usually started with.
pub fn new_row(table: &str, spec: &Value, existing: &[Value], item: &Value, refs: &Refs) -> Value {
    let mut o = Map::new();
    for f in spec["fields"].as_array().into_iter().flatten().filter(|f| f["req"] == true) {
        let k = f["key"].as_str().unwrap_or("").to_string();
        let v = if let Some(d) = f.get("default") { d.clone() } else { match f["type"].as_str().unwrap_or("") {
            "ref" => json!(refs.options(f["ref"].as_str().unwrap_or("")).first().cloned().unwrap_or_default()),
            "str" | "id" => json!(""),
            "signal" => refs.signals.iter().find(|s| s.ends_with(".value")).map(|s| json!(s)).unwrap_or(json!(0)),
            "num" | "int" => json!(f["min"].as_f64().unwrap_or(0.0)),
            "vec3" => json!([0, 0, 0]), "strlist" => json!([]), "enum" => f["enum"][0].clone(), "bool" => json!(false), "strs2" => json!(["", ""]), "any" => json!({}), _ => Value::Null,
        } };
        if !v.is_null() { o.insert(k, v); }
    }
    let ex: Vec<String> = existing.iter().filter_map(|r| r["name"].as_str().map(String::from)).collect();
    let all = refs.taken();
    let first = |t: &str| refs.options(t).first().cloned().unwrap_or_default();
    let set = |o: &mut Map<String, Value>, k: &str, v: Value| { o.insert(k.to_string(), v); };
    match table {
        "body" => { set(&mut o, "name", json!(unique("body", &ex))); set(&mut o, "mass", json!(1000)); set(&mut o, "center_of_mass", json!([0, 1, 0])); set(&mut o, "shape", json!([{"box": [1, 1, 1], "at": [0, 1, 0]}])); if !existing.is_empty() { o.remove("origin"); } }
        "joint" => { set(&mut o, "name", json!(unique("joint", &ex))); set(&mut o, "kind", json!("hinge")); set(&mut o, "parent", json!(first("body"))); set(&mut o, "child", json!(refs.options("body").get(1).cloned().unwrap_or_else(|| first("body")))); set(&mut o, "at", json!([0, 1, 0])); set(&mut o, "axis", json!([1, 0, 0])); set(&mut o, "min_deg", json!(-30)); set(&mut o, "max_deg", json!(30)); }
        "seat" => { set(&mut o, "name", json!("seat")); set(&mut o, "body", json!(first("body"))); set(&mut o, "eye", json!([0.4, 2, 1])); }
        "engine" => { set(&mut o, "name", json!("engine")); set(&mut o, "seat", json!(first("seat"))); set(&mut o, "power", json!(150000)); }
        "pump" => { set(&mut o, "name", json!("pump")); set(&mut o, "engine", json!(first("engine"))); }
        "ram" => { set(&mut o, "name", json!(unique("ram", &all))); set(&mut o, "joint", json!(first("joint"))); set(&mut o, "rate_deg", json!(20)); set(&mut o, "relief", json!(100000)); }
        "filter" => { set(&mut o, "name", json!(unique("travel", &all))); set(&mut o, "throttle", json!("throttle.value")); set(&mut o, "steer", json!("steer.value")); }
        "control" => { set(&mut o, "name", json!(unique("ctrl", &all))); set(&mut o, "label", json!("Control")); set(&mut o, "kind", json!("axis")); }
        "track_pair" => { for (k, v) in [("name", json!("tracks")), ("x", json!(1)), ("axle_y", json!(0.4)), ("stations", json!(5)), ("spacing", json!(0.5)), ("radius", json!(0.3)), ("width", json!(0.5))] { set(&mut o, k, v); } }
        "hydrostatic_drive" => { set(&mut o, "name", json!("drive")); set(&mut o, "engine", json!(first("engine"))); set(&mut o, "tracks", json!(first("track_pair"))); set(&mut o, "left", json!("travel.left")); set(&mut o, "right", json!("travel.right")); set(&mut o, "rimpull", json!(100000)); set(&mut o, "top_speed", json!(5)); }
        "recovery" => { set(&mut o, "body", json!(first("body"))); set(&mut o, "side", json!("front")); set(&mut o, "at", json!([0, 0.6, 0])); }
        "passenger_seat" => { set(&mut o, "body", json!(item["seat"][0]["body"].as_str().map(String::from).unwrap_or_else(|| first("body")))); set(&mut o, "at", json!([-0.45, 0.2, 0.8])); }
        _ => {}
    }
    Value::Object(o)
}

enum Row { Same, Changed, Remove }

/// Draw the fields of one object, sorted into the table's groups. Required keys and keys already set show; the rest sit behind "+ add key".
/// True when anything changed.
pub fn fields(ui: &mut egui::Ui, spec: &Value, obj: &mut Value, refs: &Refs, br: &Branch, path: &str, salt: &str, rowp: &str) -> bool {
    let mut changed = false;
    if !obj.is_object() { *obj = json!({}); }
    let list: Vec<Value> = spec["fields"].as_array().cloned().unwrap_or_default();
    let keys: Vec<(String, bool)> = list.iter().map(|f| (f["key"].as_str().unwrap_or("").to_string(), f["req"] == true)).collect();
    let groups = super::groups::groups_of(path, &keys);
    let is_shown = |obj: &Value, f: &Value| f["req"] == true || obj.get(f["key"].as_str().unwrap_or("")).is_some();
    let several = groups.len() > 1;
    let indent = if ui.available_width() < 430.0 { 0.0 } else { 150.0 };
    for (gname, gkeys) in &groups {
        let gshown: Vec<Value> = gkeys.iter().filter_map(|k| list.iter().find(|f| f["key"] == k.as_str())).filter(|f| is_shown(obj, f)).cloned().collect();
        if gshown.is_empty() { continue; }
        if several { ui.add_space(6.0); ui.label(RichText::new(gname.to_uppercase()).size(10.0).color(DIM).strong()); }
        for f in &gshown {
            let key = f["key"].as_str().unwrap_or("");
            let map = obj.as_object_mut().unwrap();
            let res = ui.push_id((salt, key), |ui| field_row(ui, f, map, refs, rowp)).inner;
            match res { Row::Changed => changed = true, Row::Remove => { map.remove(key); changed = true; } Row::Same => {} }
            if f["req"] == true { if let Some(h) = f["help"].as_str() { ui.horizontal_top(|ui| { ui.add_space(indent); ui.add(egui::Label::new(RichText::new(h).size(10.5).color(DIM)).wrap()); }); } }
        }
    }
    // the keys not set yet, listed under their group
    let rest: Vec<&Value> = list.iter().filter(|f| !is_shown(obj, f) && !br.key_lacks(path, f["key"].as_str().unwrap_or(""))).collect();
    if !rest.is_empty() {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space(indent);
            egui::ComboBox::from_id_salt((salt, "addkey")).selected_text("+ Add a setting").width((ui.available_width() - 8.0).clamp(120.0, 210.0)).show_ui(ui, |ui| {
                for (gname, gkeys) in &groups {
                    let items: Vec<&&Value> = gkeys.iter().filter_map(|k| rest.iter().find(|f| f["key"] == k.as_str())).collect();
                    if items.is_empty() { continue; }
                    if several { ui.label(RichText::new(gname.to_uppercase()).size(10.0).color(DIM).strong()); }
                    for f in items {
                        let k = f["key"].as_str().unwrap_or("");
                        let r = ui.selectable_label(false, super::groups::label(k).0);
                        r.clone().on_hover_text(format!("{}{}", k, f["help"].as_str().map(|h| format!("\n\n{}", h)).unwrap_or_default()));
                        if r.clicked() { obj[k] = blank(f); changed = true; }
                    }
                }
            });
        });
    }
    changed
}

/// Inputs look like inputs: a dark well with a hairline edge that lights up on hover and focus (set on the row's own style).
fn input_style(ui: &mut egui::Ui) {
    let v = ui.visuals_mut();
    v.extreme_bg_color = BG;
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] { w.bg_fill = BG; w.weak_bg_fill = BG; w.corner_radius = egui::CornerRadius::same(4); }
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, LINE);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, LINE2);
    v.widgets.active.bg_stroke = Stroke::new(1.0, ACC);
    v.selection.stroke = Stroke::new(1.0, ACC);
}

/// An on/off switch (a pill with a knob) instead of a tick box.
fn toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(egui::vec2(32.0, 18.0), egui::Sense::click());
    if resp.clicked() { *on = !*on; resp.mark_changed(); }
    let t = ui.ctx().animate_bool(resp.id, *on);
    let fill = BG4.lerp_to_gamma(ACC_D, t);
    ui.painter().rect_filled(rect, 9.0, fill);
    ui.painter().circle_filled(egui::pos2(egui::lerp(rect.left() + 9.0..=rect.right() - 9.0, t), rect.center().y), 6.5, if *on { Color32::WHITE } else { DIM });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn axis_color(i: usize) -> Color32 { [hex(0xff5555), hex(0x5599ff), hex(0x55dd66)][i] }

fn field_row(ui: &mut egui::Ui, f: &Value, obj: &mut Map<String, Value>, refs: &Refs, rowp: &str) -> Row {
    let key = f["key"].as_str().unwrap_or("").to_string();
    let req = f["req"] == true;
    let mut out = Row::Same;
    let set = |obj: &mut Map<String, Value>, v: Option<Value>, out: &mut Row| { match v { Some(v) => { obj.insert(key.clone(), v); } None => { obj.remove(&key); } } *out = Row::Changed; };
    // in a narrow place (the Properties panel) the label sits above its input instead of beside it
    let narrow = ui.available_width() < 430.0;
    let (lab_text, lab_unit) = super::groups::label(&key);
    let hover = format!("{}{}", key, f["help"].as_str().map(|h| format!("\n\n{}", h)).unwrap_or_default());
    if narrow { ui.label(RichText::new(&lab_text).size(11.5).color(if req { FG } else { hex(0xb4b8c2) })).on_hover_text(hover.clone()); }
    ui.horizontal(|ui| {
        let unit = f["unit"].as_str().or(lab_unit).map(String::from);
        let sfx = unit.as_ref().map(|u| format!(" {}", u));
        if !narrow {
            let (lr, lab) = ui.allocate_exact_size(egui::vec2(142.0, 22.0), egui::Sense::hover());
            ui.painter().with_clip_rect(lr).text(egui::pos2(lr.left(), lr.center().y), egui::Align2::LEFT_CENTER, &lab_text, egui::FontId::proportional(12.5), if req { FG } else { hex(0xb4b8c2) });
            lab.on_hover_text(hover.clone());
        }
        input_style(ui);
        // inputs take the room there is, up to their usual size
        let wt = (ui.available_width() - 30.0).clamp(90.0, 230.0);
        let cur = obj.get(&key).cloned();
        match f["type"].as_str().unwrap_or("str") {
            ty @ ("num" | "int") => {
                let is_int = ty == "int";
                let mut v = cur.as_ref().and_then(|c| c.as_f64()).unwrap_or_else(|| f["default"].as_f64().or(f["min"].as_f64()).unwrap_or(0.0));
                let step = f["step"].as_f64().unwrap_or(if is_int { 1.0 } else { 0.1 });
                let (lo, hi) = (f["min"].as_f64(), f["max"].as_f64());
                let bounded = match (lo, hi) { (Some(a), Some(b)) => b > a && b - a <= 100.0, _ => false };
                let r = if bounded {
                    // a bounded value gets a slider with its number box
                    ui.scope(|ui| {
                        ui.spacing_mut().slider_width = (wt - 52.0).clamp(50.0, 118.0);
                        ui.visuals_mut().widgets.inactive.bg_fill = hex(0x3a3d48);
                        let mut s = egui::Slider::new(&mut v, lo.unwrap()..=hi.unwrap()).clamping(egui::SliderClamping::Never).max_decimals(if is_int { 0 } else { 4 });
                        if is_int { s = s.step_by(1.0); }
                        if let Some(sf) = &sfx { s = s.suffix(sf.clone()); }
                        ui.add(s)
                    }).inner
                } else {
                    let span = hi.zip(lo).map(|(a, b)| (a - b) / 300.0).unwrap_or(0.0);
                    let mut dv = egui::DragValue::new(&mut v).speed(step.max(span)).max_decimals(5);
                    if is_int { dv = dv.fixed_decimals(0); }
                    if let Some(sf) = &sfx { dv = dv.suffix(sf.clone()); }
                    ui.add_sized([wt.min(118.0), 22.0], dv)
                };
                if r.lost_focus() { r.surrender_focus(); }
                if cur.is_some() && !in_range(f, v) { mark_bad(ui, &r); }
                if r.changed() { let nv = if is_int { json!(v.round() as i64) } else { json!(v) }; set(obj, Some(nv), &mut out); }
            }
            "vec3" => {
                let mut a: Vec<f64> = cur.as_ref().and_then(|c| c.as_array()).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect()).unwrap_or_else(|| vec![0.0; 3]);
                a.resize(3, 0.0);
                let step = f["step"].as_f64().unwrap_or(0.1);
                let mut ch = false;
                ui.spacing_mut().item_spacing.x = 4.0;
                // a position also gets the "click the model" button, and every key a ✕ after it: the three inputs leave room for both
                let positional = f["max"].as_f64().map_or(true, |m| m > 1.0) && !matches!(key.as_str(), "axis" | "through" | "normal" | "aim" | "box" | "rot_deg" | "across" | "offset");
                let reserve = if positional { 52.0 } else { 26.0 };
                for i in 0..3 {
                    let mut dv = egui::DragValue::new(&mut a[i]).speed(step).max_decimals(4);
                    if i == 2 { if let Some(sf) = &sfx { dv = dv.suffix(sf.clone()); } }
                    let r = ui.add_sized([((wt - 8.0 - reserve) / 3.0).clamp(40.0, 68.0), 22.0], dv);
                    // a thin bar in the axis colour marks which of x, y, z this is (x left, y up, z front)
                    ui.painter().rect_filled(egui::Rect::from_min_size(r.rect.left_top() + egui::vec2(0.0, 3.0), egui::vec2(2.0, r.rect.height() - 6.0)), 1.0, axis_color(i));
                    if r.lost_focus() { r.surrender_focus(); }
                    if !in_range(f, a[i]) { mark_bad(ui, &r); }
                    ch |= r.changed();
                }
                if ch { set(obj, Some(json!(a)), &mut out); }
                // a position (not a direction or a size) can be set by clicking the model
                if positional && icon_button(ui, Icon::Target, egui::vec2(22.0, 22.0), BG3, true).on_hover_text("Click a point on the model to set this").clicked() {
                    ui.ctx().data_mut(|d| d.insert_temp(pick_id(), PickReq { row: rowp.to_string(), key: key.clone(), label: format!("{} \u{2013} {}", human_row(rowp), lab_text.to_lowercase()) }));
                }
            }
            "bool" => {
                let mut b = cur.as_ref().and_then(|c| c.as_bool()).unwrap_or(f["default"] == true);
                if toggle(ui, &mut b).changed() { set(obj, if b { Some(json!(true)) } else if f["default"] == true { Some(json!(false)) } else { None }, &mut out); }
            }
            "enum" => {
                let opts: Vec<String> = f["enum"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
                let now = cur.as_ref().and_then(|c| c.as_str()).map(String::from);
                egui::ComboBox::from_id_salt("e").selected_text(now.clone().unwrap_or_else(|| if req { String::new() } else { "(default)".into() })).width(wt.min(140.0)).show_ui(ui, |ui| {
                    if !req && ui.selectable_label(now.is_none(), "(default)").clicked() { set(obj, None, &mut out); }
                    for o in &opts { if ui.selectable_label(now.as_deref() == Some(o), o).clicked() { set(obj, Some(json!(o)), &mut out); } }
                });
            }
            "ref" => {
                let mut opts = refs.options(f["ref"].as_str().unwrap_or(""));
                // a field that also takes fixed words (a ram's pump: "outlets" and "hand")
                for x in f["extra"].as_array().into_iter().flatten().filter_map(|x| x.as_str()) { opts.push(x.to_string()); }
                let now = cur.as_ref().and_then(|c| c.as_str()).map(String::from).unwrap_or_default();
                let missing = !now.is_empty() && !opts.contains(&now);
                let r = egui::ComboBox::from_id_salt("r").selected_text(if now.is_empty() { if req { "—" } else { "(none)" } } else { now.as_str() }).width(wt.min(180.0)).show_ui(ui, |ui| {
                    if !req && ui.selectable_label(now.is_empty(), "(none)").clicked() { set(obj, None, &mut out); }
                    if missing { ui.selectable_label(true, &now); }
                    for o in &opts { if ui.selectable_label(&now == o, o).clicked() { set(obj, Some(json!(o)), &mut out); } }
                });
                if missing { mark_bad(ui, &r.response); }
            }
            "signal" => {
                let mut t = match &cur { Some(Value::String(s)) => s.clone(), Some(Value::Number(n)) => n.to_string(), _ => String::new() };
                let r = ui.add(egui::TextEdit::singleline(&mut t).desired_width(wt.min(170.0)).hint_text("unit.output or a number"));
                let is_name = t.trim().parse::<f64>().is_err() && !t.trim().is_empty();
                if is_name && !refs.signals.contains(&t.trim().to_string()) { mark_bad(ui, &r); }
                let mut picked: Option<String> = None;
                ui.menu_button("list", |ui| { egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| { for s in &refs.signals { if ui.button(s).clicked() { picked = Some(s.clone()); ui.close(); } } }); });
                if let Some(p) = picked { set(obj, Some(json!(p)), &mut out); }
                else if r.changed() { let tt = t.trim(); set(obj, if tt.is_empty() { None } else if let Ok(n) = tt.parse::<f64>() { Some(json!(n)) } else { Some(json!(tt)) }, &mut out); }
            }
            // a row that names the joint it works on (a ram, a steering row, a roll spring) picks it from the item's joints, gimbal axes included
            "str" if key == "joint" => {
                let opts = refs.options("joint");
                let now = cur.as_ref().and_then(|c| c.as_str()).map(String::from).unwrap_or_default();
                let missing = !now.is_empty() && !opts.contains(&now);
                let r = egui::ComboBox::from_id_salt("joint").selected_text(if now.is_empty() { "—" } else { now.as_str() }).width(210.0).show_ui(ui, |ui| {
                    if missing { ui.selectable_label(true, &now); }
                    for o in &opts { if ui.selectable_label(&now == o, o).clicked() { set(obj, Some(json!(o)), &mut out); } }
                });
                if missing { mark_bad(ui, &r.response); }
            }
            "strs2" => {
                let a = cur.as_ref().and_then(|c| c.as_array()).cloned().unwrap_or_else(|| vec![json!(""), json!("")]);
                let mut s: Vec<String> = (0..2).map(|i| a.get(i).and_then(|x| x.as_str()).unwrap_or("").to_string()).collect();
                let mut ch = false;
                for t in s.iter_mut() { ch |= ui.add(egui::TextEdit::singleline(t).desired_width(((wt - 6.0) / 2.0).max(40.0))).changed(); }
                if ch { set(obj, if s[0].is_empty() && s[1].is_empty() { None } else { Some(json!(s)) }, &mut out); }
            }
            "strlist" => {
                let mut list: Vec<String> = cur.as_ref().and_then(|c| c.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                let opts: Vec<String> = if let Some(r) = f["ref"].as_str() { refs.options(r) } else if let Some(o) = f["options"].as_array() { o.iter().filter_map(|x| x.as_str().map(String::from)).collect() } else { refs.options("part") };
                let checked = f["ref"].is_string() || f["options"].is_array();
                let cap = f["items"].as_u64().map(|n| n as usize);
                ui.vertical(|ui| {
                    let (mut ch, mut del, mut swap): (bool, Option<usize>, Option<usize>) = (false, None, None);
                    for i in 0..list.len() {
                        ui.horizontal(|ui| {
                            let r = ui.add(egui::TextEdit::singleline(&mut list[i]).desired_width(wt.min(150.0)).hint_text(if f["ref"].is_string() { "name" } else { "part name or the start of one" }));
                            if checked && !list[i].is_empty() && !opts.contains(&list[i]) { mark_bad(ui, &r); }
                            ch |= r.changed();
                            if i > 0 && ui.small_button("↑").clicked() { swap = Some(i - 1); }
                            if icon_button(ui, Icon::Cross, egui::vec2(18.0, 18.0), BG3, true).clicked() { del = Some(i); }
                        });
                    }
                    ui.horizontal(|ui| {
                        let full = cap.map_or(false, |c| list.len() >= c);
                        if ui.add_enabled(!full, egui::Button::new("+ add").small()).clicked() { list.push(String::new()); ch = true; }
                        ui.label(RichText::new(if list.is_empty() { "none yet".to_string() } else { format!("{}{}", list.len(), cap.map(|c| format!(" of at most {}", c)).unwrap_or_default()) }).size(10.5).color(DIM));
                    });
                    if let Some(i) = swap { list.swap(i, i + 1); ch = true; }
                    if let Some(i) = del { list.remove(i); ch = true; }
                    if ch { let v: Vec<String> = list.iter().map(|s| s.trim().to_string()).collect(); set(obj, if v.iter().all(|s| s.is_empty()) && !req { None } else { Some(json!(v.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>())) }, &mut out); }
                });
            }
            "any" => {
                // data without a form of its own (a governor, a spring, bindings, frames, belt points …): a short summary and Edit…, which opens it as JSON in
                // the Scripts window's Data tab (`jsonedit.rs`); a key not set yet is made empty first
                let summary = cur.as_ref().map(json_summary).unwrap_or_else(|| "not set".into());
                let tip = cur.as_ref().map(|c| { let t = serde_json::to_string_pretty(c).unwrap_or_default(); if t.len() > 600 { format!("{}…", &t[..t.char_indices().take_while(|(i, _)| *i < 600).last().map_or(0, |x| x.0)]) } else { t } }).unwrap_or_default();
                if ui.button("Edit…").on_hover_text("Edit it as JSON in the Scripts window").clicked() {
                    if cur.is_none() { set(obj, Some(json!({})), &mut out); }
                    let root = ui.ctx().data(|d| d.get_temp::<String>(root_id())).unwrap_or_else(|| "item".into());
                    ui.ctx().data_mut(|d| d.insert_temp(json_req_id(), JsonReq { root, row: rowp.to_string(), key: key.clone(), label: format!("{} \u{2013} {}", human_row(rowp), lab_text.to_lowercase()) }));
                }
                ui.add(egui::Label::new(RichText::new(summary).size(11.5).color(DIM)).truncate()).on_hover_text(tip);
            }
            _ => { // str, id
                let mut t = cur.as_ref().and_then(|c| c.as_str()).unwrap_or("").to_string();
                let r = ui.add(egui::TextEdit::singleline(&mut t).desired_width(wt));
                if r.changed() { set(obj, if t.is_empty() && !req { None } else { Some(json!(t)) }, &mut out); }
            }
        }
        if !req && cur.is_some() && icon_button(ui, Icon::Cross, egui::vec2(18.0, 18.0), BG3, true).on_hover_text(if f.get("default").is_some() { "Back to the default (removes this key)" } else { "Remove this key" }).clicked() { out = Row::Remove; }
    });
    out
}

/// A free-form value as JSON text: one line when it is short, else indented over several lines.
pub fn json_text(v: &Value) -> String {
    let one = serde_json::to_string(v).unwrap_or_default();
    if one.len() <= 48 { one } else { serde_json::to_string_pretty(v).unwrap_or(one) }
}

/// A table of rows (array) or a single block, with its cards. True when anything changed.
pub fn table(ui: &mut egui::Ui, name: &str, item: &mut Value, schema: &Value, refs: &Refs, br: &Branch) -> bool {
    let spec = &schema["tables"][name];
    if spec.is_null() { return false; }
    let title = spec["title"].as_str().unwrap_or(name).to_string();
    let lacks = br.table_lacks(name);
    let mut changed = false;
    if spec["array"] == true {
        let cap = br.max_rows(name, spec);
        let rows_now: Vec<Value> = item[name].as_array().cloned().unwrap_or_default();
        let full = cap.map_or(false, |c| rows_now.len() as u64 >= c);
        let mut add = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(&title).strong());
            if !rows_now.is_empty() { ui.label(RichText::new(format!("{}", rows_now.len())).size(11.0).color(DIM)); }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let tip = if lacks { "Not in the stable build: only staging reads it." } else if full { "At the most rows this build allows" } else { "Add one" };
                if ui.add_enabled(!lacks && !full, egui::Button::new("+ Add").small()).on_hover_text(tip).clicked() { add = true; }
            });
        });
        if lacks { ui.label(RichText::new("Not in the stable build: only staging reads it. Set the game build under Mod Info to use it.").size(11.0).color(WARN)); }
        if add { let row = new_row(name, spec, &rows_now, item, refs); if !item.is_object() { *item = json!({}); } let a = item.as_object_mut().unwrap().entry(name).or_insert_with(|| json!([])); a.as_array_mut().unwrap().push(row); changed = true; }
        let n = item[name].as_array().map_or(0, |a| a.len());
        let (mut dup, mut rem): (Option<usize>, Option<usize>) = (None, None);
        for i in 0..n {
            let label = { let r = &item[name][i]; r["name"].as_str().or(r["id"].as_str()).map(String::from).unwrap_or_else(|| format!("{} {}", title, i + 1)) };
            let id = open_id(name, i);
            let mut open: bool = ui.data_mut(|d| d.get_temp::<bool>(id)).unwrap_or(n <= 3);
            ui.horizontal(|ui| {
                let arrow = if open { Icon::Down } else { Icon::Right };
                let (r, resp) = ui.allocate_exact_size(egui::vec2(16.0, 20.0), egui::Sense::click());
                draw_icon(ui.painter(), r.center(), arrow, DIM);
                let l = ui.add(egui::Label::new(RichText::new(label).strong()).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand);
                if ui.ctx().data(|d| d.get_temp::<(String, usize)>(scroll_id())) == Some((name.to_string(), i)) { l.scroll_to_me(Some(egui::Align::TOP)); ui.ctx().data_mut(|d| d.remove_temp::<(String, usize)>(scroll_id())); }
                if resp.clicked() || l.clicked() { open = !open; ui.ctx().data_mut(|d| d.insert_temp(hl_id(), (name.to_string(), i))); }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(ui, Icon::Cross, egui::vec2(20.0, 20.0), BG3, true).on_hover_text("Remove").clicked() { rem = Some(i); }
                    if icon_button(ui, Icon::Copy, egui::vec2(20.0, 20.0), BG3, true).on_hover_text("Duplicate").clicked() { dup = Some(i); }
                });
            });
            ui.data_mut(|d| d.insert_temp(id, open));
            if open {
                ui.indent((name, i, "body"), |ui| {
                    let row = &mut item[name][i];
                    changed |= fields(ui, spec, row, refs, br, name, &format!("{}{}", name, i), &format!("{}/{}", name, i));
                    changed |= children(ui, name, spec, row, refs, br, &format!("{}{}", name, i), &format!("{}/{}", name, i));
                });
            }
        }
        if let Some(i) = dup {
            let mut c = item[name][i].clone();
            let taken: Vec<String> = item[name].as_array().into_iter().flatten().filter_map(|r| r["name"].as_str().map(String::from)).collect();
            if let Some(nm) = c["name"].as_str().map(String::from) { c["name"] = json!(unique(&nm, &taken)); }
            item[name].as_array_mut().unwrap().insert(i + 1, c);
            changed = true;
        }
        if let Some(i) = rem {
            let arr = item[name].as_array_mut().unwrap();
            arr.remove(i);
            if arr.is_empty() { item.as_object_mut().unwrap().remove(name); }
            changed = true;
        }
        if n == 0 { ui.label(RichText::new("none yet").size(11.0).color(DIM)); }
    } else {
        let present = item.get(name).map_or(false, |v| v.is_object());
        ui.horizontal(|ui| {
            ui.label(RichText::new(&title).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if present { if ui.add(egui::Button::new("remove").small()).clicked() { item.as_object_mut().unwrap().remove(name); changed = true; } }
                else if ui.add_enabled(!lacks, egui::Button::new("+ Add").small()).clicked() { let row = new_row(name, spec, &[], item, refs); if !item.is_object() { *item = json!({}); } item[name] = row; changed = true; }
            });
        });
        if lacks { ui.label(RichText::new("Not in the stable build: only staging reads it.").size(11.0).color(WARN)); }
        if present {
            let row = &mut item[name];
            changed |= fields(ui, spec, row, refs, br, name, name, name);
            changed |= children(ui, name, spec, row, refs, br, name, name);
        }
    }
    changed
}

/// A row's nested tables (a joint's axes, a body's shapes…).
fn children(ui: &mut egui::Ui, parent: &str, spec: &Value, row: &mut Value, refs: &Refs, br: &Branch, salt: &str, rowp: &str) -> bool {
    let mut changed = false;
    let Some(ch) = spec["children"].as_object() else { return false };
    for (ck, cs) in ch {
        let path = format!("{}.{}", parent, ck);
        if cs["array"] == true {
            let mut add = false;
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new(cs["title"].as_str().unwrap_or(ck)).size(11.5).color(DIM));
                if ui.add(egui::Button::new("+ Add").small()).clicked() { add = true; }
            });
            if add {
                let mut o = new_row(&path, cs, &row[ck.as_str()].as_array().cloned().unwrap_or_default(), &Value::Null, refs);
                if ck == "shape" { o["box"] = json!([1, 0.5, 1]); o["at"] = row["center_of_mass"].clone(); if o["at"].is_null() { o["at"] = json!([0, 1, 0]); } }
                if ck == "axes" { let taken: Vec<String> = row[ck.as_str()].as_array().into_iter().flatten().filter_map(|r| r["name"].as_str().map(String::from)).collect(); o["name"] = json!(unique("axis", &taken)); o["axis"] = json!([0, 1, 0]); o["min_deg"] = json!(-20); o["max_deg"] = json!(20); }
                row.as_object_mut().unwrap().entry(ck.as_str()).or_insert_with(|| json!([])).as_array_mut().unwrap().push(o);
                changed = true;
            }
            let n = row[ck.as_str()].as_array().map_or(0, |a| a.len());
            let mut rem = None;
            for i in 0..n {
                ui.indent((salt, ck, i), |ui| {
                    ui.horizontal(|ui| {
                        let nm = row[ck.as_str()][i]["name"].as_str().map(String::from).unwrap_or_else(|| format!("{} {}", cs["title"].as_str().unwrap_or(ck), i + 1));
                        ui.label(RichText::new(nm).strong().size(11.5));
                        if icon_button(ui, Icon::Cross, egui::vec2(18.0, 18.0), BG3, true).on_hover_text("Remove").clicked() { rem = Some(i); }
                    });
                    changed |= fields(ui, cs, &mut row[ck.as_str()][i], refs, br, &path, &format!("{}{}{}", salt, ck, i), &format!("{}/{}/{}", rowp, ck, i));
                });
            }
            if let Some(i) = rem { let a = row[ck.as_str()].as_array_mut().unwrap(); a.remove(i); if a.is_empty() { row.as_object_mut().unwrap().remove(ck.as_str()); } changed = true; }
        } else if row.get(ck.as_str()).map_or(false, |v| v.is_object()) {
            let mut gone = false;
            ui.horizontal(|ui| { ui.add_space(8.0); ui.label(RichText::new(cs["title"].as_str().unwrap_or(ck)).size(11.5).color(DIM)); if ui.add(egui::Button::new("remove").small()).clicked() { gone = true; } });
            if gone { row.as_object_mut().unwrap().remove(ck.as_str()); changed = true; }
            else { changed |= fields(ui, cs, &mut row[ck.as_str()], refs, br, &path, &format!("{}{}", salt, ck), &format!("{}/{}", rowp, ck)); }
        } else if ui.add(egui::Button::new(format!("+ {}", cs["title"].as_str().unwrap_or(ck))).small()).clicked() {
            row[ck.as_str()] = new_row(&path, cs, &[], &Value::Null, refs); changed = true;
        }
    }
    changed
}

/// `recovery/0` -> "tow point 1" style text for a banner: the table name, the row number counted from 1, then any nested names.
fn human_row(rowp: &str) -> String {
    rowp.split('/').map(|s| match s.parse::<usize>() { Ok(n) => (n + 1).to_string(), Err(_) => s.replace('_', " ") }).collect::<Vec<_>>().join(" ")
}

/// The row a path names inside the item: `recovery/2`, `joint/0/axes/1`, `model`.
pub fn row_mut<'a>(item: &'a mut Value, path: &str) -> Option<&'a mut Value> {
    let mut cur = item;
    for seg in path.split('/').filter(|s| !s.is_empty()) {
        cur = match seg.parse::<usize>() { Ok(i) => cur.get_mut(i)?, Err(_) => cur.get_mut(seg)? };
    }
    Some(cur)
}

#[cfg(test)]
pub fn human_row_for_tests(p: &str) -> String { human_row(p) }

/// One row of a table on its own (the Properties panel): its fields in groups, then its nested tables. `salt` keeps its widget ids apart from the
/// same row's form in the dock. True when anything changed.
pub fn row(ui: &mut egui::Ui, table: &str, idx: usize, item: &mut Value, schema: &Value, refs: &Refs, br: &Branch, salt: &str) -> bool {
    let spec = &schema["tables"][table];
    if spec.is_null() || item[table][idx].is_null() { return false; }
    let rowp = format!("{}/{}", table, idx);
    let r = &mut item[table][idx];
    let mut changed = fields(ui, spec, r, refs, br, table, &format!("{}{}{}", salt, table, idx), &rowp);
    changed |= children(ui, table, spec, r, refs, br, &format!("{}{}{}", salt, table, idx), &rowp);
    changed
}

#[cfg(test)]
mod json_text_tests {
    use super::*;
    #[test]
    fn short_values_stay_on_one_line_and_long_ones_spread() {
        assert_eq!(json_text(&json!({"a": 1})), "{\"a\":1}");
        let long = json!({"first_binding": "keyboard W / S", "second_binding": "gamepad -LS y", "third": [1, 2, 3]});
        assert!(json_text(&long).lines().count() > 3);
        assert_eq!(serde_json::from_str::<Value>(&json_text(&long)).unwrap(), long);
    }
}

/// A request to edit a field that holds JSON in the Scripts window's Data tab: which document it is in (`root`: "item", or "rig" for the Rig tab), the row's
/// path inside it (`seat/0`, `model`), the key, and a label for the tab. Put in egui's temp data by the field's Edit… button; taken by the app.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct JsonReq { pub root: String, pub row: String, pub key: String, pub label: String }
pub fn json_req_id() -> egui::Id { egui::Id::new("dt-jsonreq") }
/// Which document the forms being drawn edit: "item" unless the caller (the Rig tab) says "rig" here.
pub fn root_id() -> egui::Id { egui::Id::new("dt-form-root") }

/// A JSON value in a few words: `3 keys: hz, damping, travel`, `list of 4`, `[1.2, 0, 3]`, or the value itself when it is short.
pub fn json_summary(v: &Value) -> String {
    match v {
        Value::Object(m) if m.is_empty() => "empty".into(),
        Value::Object(m) => {
            let ks: Vec<&str> = m.keys().map(|k| k.as_str()).collect();
            let shown = ks.iter().take(4).copied().collect::<Vec<_>>().join(", ");
            format!("{} key{}: {}{}", ks.len(), if ks.len() == 1 { "" } else { "s" }, shown, if ks.len() > 4 { ", …" } else { "" })
        }
        Value::Array(a) if a.len() <= 4 && a.iter().all(|x| x.is_number() || x.is_string()) => serde_json::to_string(v).unwrap_or_default().replace(',', ", "),
        Value::Array(a) => format!("list of {}", a.len()),
        _ => { let t = serde_json::to_string(v).unwrap_or_default(); if t.chars().count() > 40 { format!("{}…", t.chars().take(40).collect::<String>()) } else { t } }
    }
}

#[cfg(test)]
mod json_summary_tests {
    use super::*;
    #[test] fn summaries() {
        assert_eq!(json_summary(&json!({"hz": 1.6, "damping": 0.35, "travel": 0.1})), "3 keys: hz, damping, travel");
        assert_eq!(json_summary(&json!({})), "empty");
        assert_eq!(json_summary(&json!([1, 2])), "[1, 2]");
        assert_eq!(json_summary(&json!([[1, 2], [3, 4]])), "list of 2");
        assert_eq!(json_summary(&json!({"a": 1, "b": 2, "c": 3, "d": 4, "e": 5})), "5 keys: a, b, c, d, …");
    }
}
