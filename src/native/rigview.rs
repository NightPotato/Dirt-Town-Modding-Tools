//! The Rig tab: the item's rig file (`[model] rig`) made and edited in the editor, for a `.blend` project as for a built mod. The project keeps its own
//! copy (`rigFile`, see `crate::rigrams`): a built mod's rig is copied in at the first edit, a `.blend` project starts from nothing, and export writes it as
//! the item's rig file. The view draws it at once, so a drawn ram stretches with the Pose sliders as soon as its row is right.
//!
//! The tab has the drawn rams (`[[pinned_ram]]`) with parts picked from lists or from the view's selection, and every other rig table as a schema form
//! (`rig_schema.json`), with the frames and hubs the item hands its rig listed so their numbers can be read off.
use super::*;
use crate::rigrams;

const ROLLS: [(&str, &str); 7] = [("across:x", "across x (swings in the side plane)"), ("across:y", "across y"), ("across:z", "across z"),
    ("along:x", "along x"), ("along:y", "along y"), ("along:z", "along z"), ("frame", "a frame's up axis")];

enum Do { Set(usize, &'static str, String), Clear(usize, &'static str), Roll(usize, String), Frame(usize, u64), Up(usize, String), Remove(usize), Add, AddPair, Show(usize) }

impl App {
    /// The model parts a rig row may name: a `.blend` project's model parts, a built mod's mesh parts (the scene's objects).
    fn rig_parts(&self) -> Vec<String> {
        let proj = self.project();
        if proj["source"]["kind"] == "blend" { proj["parts"].as_array().into_iter().flatten().filter_map(|x| x["name"].as_str().map(String::from)).collect() }
        else { self.scene.objects.iter().map(|o| o.name.clone()).collect() }
    }

    /// The Rig tab of the bottom panel.
    pub(super) fn rig_tab(&mut self, ui: &mut egui::Ui) {
        let proj = self.project().clone();
        if proj["item"].is_null() { ui.label(RichText::new("  Open or start a vehicle first.").color(DIM)); return; }
        let blend = proj["source"]["kind"] == "blend";
        let own = rigrams::has_own(&proj);
        let file_rig = proj["item"]["model"]["rig"].as_str().map(String::from);
        let doc = rigrams::doc(&proj, &self.state["rig"]);
        let id = proj["itemId"].as_str().unwrap_or("item").to_string();
        let mut new_doc: Option<Option<Value>> = None; // Some(Some(doc)): set the project's rig; Some(None): drop it

        ui.add_space(6.0);
        ui.label(RichText::new("The rig file draws what moves on its own over the model: rams between their pins, parts placed by the machine (wheels, axles, beams, a bed), linkages, chains and belt shoes. Every name in it is a part of the model; numbers point at the frames and hubs listed below.").size(11.0).color(DIM));
        let status = match (own, &file_rig) {
            (true, Some(n)) => format!("Your rig: export writes it as {}.", n),
            (true, None) => format!("Your rig: export writes it as {}_rig.toml and names it in [model] rig.", id),
            (false, Some(n)) => format!("The mod's rig file {}. Editing anything below makes the project's own copy.", n),
            (false, None) => format!("No rig file yet. Add rows below and export writes {}_rig.toml.", id),
        };
        ui.label(RichText::new(status).size(11.0).color(if own { ACC } else { FG }));
        ui.horizontal_wrapped(|ui| {
            if own && !blend && file_rig.is_some() && ui.button("Use the mod's rig file again").on_hover_text("Drop your copy: the mod's own rig file stands (Ctrl+Z brings yours back)").clicked() { new_doc = Some(None); }
            if doc.as_object().map_or(false, |o| !o.is_empty()) && ui.button("Remove the rig file").on_hover_text("Empty the rig: export leaves the rig file out and [model] no longer names it").clicked() { new_doc = Some(Some(json!({}))); }
        });
        // tables the tab keeps as they are (belt loops: the crusher's conveyor)
        let kept: Vec<String> = doc.as_object().map(|o| o.keys().filter(|k| rigrams::rig_schema()["tables"].get(k.as_str()).is_none()).cloned().collect()).unwrap_or_default();
        if !kept.is_empty() { ui.label(RichText::new(format!("Kept as they are (belt loops and their rows; edit them in the file): {}", kept.join(", "))).size(10.5).color(DIM)); }
        if !proj["item"]["model"].is_object() { ui.label(RichText::new("This item has no [model]: a rig file draws on the model, so it is only written once the item has one.").size(11.0).color(WARN)); }

        // what the item hands its rig: frames and hubs, by number
        egui::CollapsingHeader::new(RichText::new("Frames and hubs the item hands its rig").size(11.5)).id_salt("rig-handed").default_open(false).show(ui, |ui| {
            let frames = proj["item"]["model"]["frames"].as_array().cloned().unwrap_or_default();
            ui.label(RichText::new(format!("Frames ([model] frames, Mod Info → This item → Model): {}", if frames.is_empty() { "none".to_string() } else { frames.len().to_string() })).size(11.0).strong());
            for (i, f) in frames.iter().enumerate() {
                let at = f["at"].as_array().map(|a| format!(" at [{}]", a.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))).unwrap_or_default();
                ui.label(RichText::new(format!("  {}: body {}{}", i, f["body"].as_str().unwrap_or("?"), at)).size(11.0).color(DIM));
            }
            if frames.is_empty() { ui.label(RichText::new("  Rows that name a frame (posed parts, axles, beams, a ram rolled by a frame) need [model] frames: add { body = \"…\" } entries there.").size(11.0).color(DIM)); }
            let hubs = pose::hubs(&proj["item"]);
            let wheel_rows: Vec<String> = proj["item"]["wheel"].as_array().into_iter().flatten().map(|w| w["name"].as_str().unwrap_or("?").to_string()).collect();
            let first_wheel = hubs.len().saturating_sub(wheel_rows.len());
            ui.label(RichText::new(format!("Hubs (wheel numbers): {}", hubs.len())).size(11.0).strong());
            for (i, (body, axle)) in hubs.iter().enumerate() {
                let side = if i % 2 == 0 { "right" } else { "left" };
                let what = match (axle, body) {
                    (Some(a), Some(b)) => format!("axle {} on {}, {}", a, b, side),
                    _ if i >= first_wheel && !wheel_rows.is_empty() => format!("[[wheel]] {} on {}", wheel_rows[i - first_wheel], body.clone().unwrap_or_else(|| "?".into())),
                    _ => format!("track pair station, {}", side),
                };
                ui.label(RichText::new(format!("  {}: {}", i, what)).size(11.0).color(DIM));
            }
        });
        if blend {
            let sel = self.selection();
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(!sel.is_empty(), egui::Button::new(format!("Make the {} selected object{} parts", sel.len(), if sel.len() == 1 { "" } else { "s" })))
                    .on_hover_text("A rig names model parts, and each part has one origin (its pin). This makes each selected object a model part of its own, named after it, at its origin, hanging from the part it was in (so it rides the same body).")
                    .on_disabled_hover_text("Select objects in the view first").clicked() {
                    let mut p2 = proj.clone();
                    let mut made = vec![];
                    for &i in &sel { if let Some(o) = self.scene.objects.get(i) { match rigrams::split_part(&mut p2, &o.name, o.origin) { Ok(n) => made.push(n), Err(e) => self.say(e, true) } } }
                    if p2 != proj { self.outl_cache = None; self.commit(p2); self.say(format!("Parts: {}", made.join(", ")), false); }
                    return;
                }
            });
            ui.label(RichText::new("In a .blend project a rig names model parts, so a ram's barrel or a posed part has to be a part of its own: put its origin on its pin in Blender, then make it a part here.").size(10.5).color(DIM));
        }
        if let Some(d) = new_doc.take() {
            let mut p2 = proj.clone();
            match d { Some(d) => p2["rigFile"] = d, None => { if let Some(o) = p2.as_object_mut() { o.remove("rigFile"); } } }
            self.commit(p2);
            return;
        }

        self.rig_rams_section(ui);

        // every other rig table, as forms
        let rs = rigrams::rig_schema();
        let schema = json!({"tables": rs["tables"].clone(), "branches": self.schema["branches"].clone()});
        let refs = forms::Refs::new(&doc, &schema, self.rig_parts());
        let br = forms::Branch { profile: &self.schema["branches"]["staging"] };
        let mut d2 = doc.clone();
        let mut changed = false;
        // an Edit… pressed in these forms opens a field of the rig file, not of the item
        ui.ctx().data_mut(|d| d.insert_temp(forms::root_id(), "rig".to_string()));
        for g in rs["groups"].as_array().into_iter().flatten() {
            let (head, tables) = (g[0].as_str().unwrap_or(""), g[1].as_array().cloned().unwrap_or_default());
            let tables: Vec<String> = tables.iter().filter_map(|t| t.as_str()).filter(|t| *t != "pinned_ram").map(String::from).collect();
            if tables.is_empty() { continue; }
            section_bar(ui, head);
            for t in &tables {
                ui.add_space(4.0);
                changed |= forms::table(ui, t, &mut d2, &schema, &refs, &br);
                ui.add_space(4.0);
                ui.separator();
            }
        }
        ui.ctx().data_mut(|d| d.remove_temp::<String>(forms::root_id()));
        if changed {
            // a table emptied by its last row's removal goes from the file
            if let Some(o) = d2.as_object_mut() { o.retain(|_, v| !(v.is_array() && v.as_array().unwrap().is_empty()) && !v.is_null()); }
            let mut p2 = proj.clone();
            p2["rigFile"] = d2;
            self.commit(p2);
        }
    }

    /// The Joints tab's pointer to the drawn rams, which live in the Rig tab.
    pub(super) fn rig_rams_pointer(&mut self, ui: &mut egui::Ui) {
        let n = rigrams::rows(self.project(), &self.state["rig"]).len();
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("Drawn rams (the rig file's [[pinned_ram]] rows): {}. They draw the cylinders the rams above move.", n)).size(11.0).color(DIM));
            if ui.small_button("Open the Rig tab").clicked() { self.go(super::dock::Pane::Rig); }
        });
    }

    /// The drawn rams: one row per `[[pinned_ram]]`, with the parts picked from lists or from the view's selection.
    pub(super) fn rig_rams_section(&mut self, ui: &mut egui::Ui) {
        let proj = self.project().clone();
        if proj["item"].is_null() { return; }
        let blend = proj["source"]["kind"] == "blend";
        let doc = rigrams::doc(&proj, &self.state["rig"]);
        let rows = rigrams::rows(&proj, &self.state["rig"]);
        let names: Vec<String> = self.scene.objects.iter().map(|o| o.name.clone()).collect();
        let parts = self.rig_parts();
        let problems = rigrams::problems(&rows, &parts);
        let sel = self.selection();
        let sel_name = if sel.len() == 1 { names.get(sel[0]).cloned() } else { None };
        let mut acts: Vec<Do> = vec![];

        section_bar(ui, "Drawn rams");
        ui.label(RichText::new("How each ram is drawn: a barrel part and a rod part, each pinned at its own origin and looking at the other's, so the drawn ram stretches as its joint moves (green dot: the barrel's pin, red: the rod's). The [[ram]] rows in the Joints tab move the joints; these only draw. Put each part's origin on its pin centre in Blender.").size(10.5).color(DIM));
        if blend { ui.label(RichText::new("Picking an object here makes it a model part of its own (named after it, at its origin, hanging from the part it was in).").size(10.5).color(DIM)); }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(sel.len() == 2, egui::Button::new("+ From the 2 selected parts")).on_hover_text("Select the barrel and the rod in the view (Ctrl+click), then press this: the barrel is told by its name (barrel, cylinder, tube, base), else the first picked").on_disabled_hover_text("Select exactly two parts in the view: the barrel and the rod").clicked() { acts.push(Do::AddPair); }
            if ui.button("+ Add drawn ram").clicked() { acts.push(Do::Add); }
        });
        if let Some((_, m)) = problems.iter().find(|(i, _)| i.is_none()) { ui.label(RichText::new(m).size(11.0).color(ERR)); }
        if rows.is_empty() { ui.label(RichText::new("  No drawn rams.").color(DIM)); }

        let part_combo = |ui: &mut egui::Ui, id: (&str, usize), cur: &str, optional: bool, out: &mut Option<Option<String>>| {
            egui::ComboBox::from_id_salt(("rigram", id.0, id.1)).selected_text(if cur.is_empty() { if optional { "(none)" } else { "pick a part" } } else { cur }).width(180.0).height(320.0).show_ui(ui, |ui| {
                if optional && ui.selectable_label(cur.is_empty(), "(none)").clicked() { *out = Some(None); }
                for n in &names { if ui.selectable_label(n == cur, n).clicked() { *out = Some(Some(n.clone())); } }
            });
        };
        for (i, r) in rows.iter().enumerate() {
            egui::Frame::new().stroke(Stroke::new(1.0, LINE)).corner_radius(4).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} → {}", r["barrel"].as_str().filter(|s| !s.is_empty()).unwrap_or("?"), r["rod"].as_str().filter(|s| !s.is_empty()).unwrap_or("?"))).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("Remove").on_hover_text("Remove this drawn ram").clicked() { acts.push(Do::Remove(i)); }
                        if ui.small_button("Show").on_hover_text("Select its two parts in the view").clicked() { acts.push(Do::Show(i)); }
                    });
                });
                egui::Grid::new(("rigram-grid", i)).num_columns(3).spacing([8.0, 4.0]).show(ui, |ui| {
                    for (k, label, tip) in [("barrel", "Barrel", "The part pinned where the ram's cylinder is (green dot): its origin is that pin"), ("rod", "Rod", "The part pinned where the rod is (red dot): its origin is that pin")] {
                        ui.label(label).on_hover_text(tip);
                        let mut got = None;
                        part_combo(ui, (k, i), r[k].as_str().unwrap_or(""), false, &mut got);
                        if let Some(Some(n)) = got { acts.push(Do::Set(i, k, n)); }
                        if ui.add_enabled(sel_name.is_some(), egui::Button::new("← selected").small()).on_disabled_hover_text("Select one part in the view").clicked() { if let Some(n) = &sel_name { acts.push(Do::Set(i, k, n.clone())); } }
                        ui.end_row();
                    }
                    ui.label("Rolls").on_hover_text("How the ram turns about its own line as it swings. across: about that axis of the barrel's parent (a boom ram that swings past upright keeps its roll). along: that axis is its up (a claw's jaw rams). frame: the up axis of one of the model's frames.");
                    let cur = match rigrams::mode(r) { "across" => format!("across:{}", r["across"].as_str().unwrap_or("x")), "along" => format!("along:{}", r["along"].as_str().unwrap_or("x")), _ => "frame".to_string() };
                    egui::ComboBox::from_id_salt(("rigram-roll", i)).selected_text(ROLLS.iter().find(|(k, _)| *k == cur).map_or(cur.as_str(), |(_, l)| *l)).width(180.0).show_ui(ui, |ui| {
                        for (k, l) in ROLLS { if ui.selectable_label(cur == k, l).clicked() && cur != k { acts.push(Do::Roll(i, k.to_string())); } }
                    });
                    ui.label("");
                    ui.end_row();
                    if rigrams::mode(r) == "frame" {
                        ui.label("Frame").on_hover_text("Which of the item's [model] frames (0 to 63) gives the up axis: see Frames and hubs above");
                        let mut f = r["frame"].as_u64().unwrap_or(0);
                        if ui.add(egui::DragValue::new(&mut f).range(0..=63)).changed() { acts.push(Do::Frame(i, f)); }
                        ui.label(""); ui.end_row();
                        ui.label("Up");
                        let up = r["up"].as_str().unwrap_or("y").to_string();
                        egui::ComboBox::from_id_salt(("rigram-up", i)).selected_text(&up).width(60.0).show_ui(ui, |ui| {
                            for a in rigrams::AXES { if ui.selectable_label(up == a, a).clicked() && up != a { acts.push(Do::Up(i, a.to_string())); } }
                        });
                        ui.label(""); ui.end_row();
                    }
                    for (k, label, tip) in [("sleeve", "Sleeve", "A part drawn half way between the pins (a gaiter): optional"), ("rod_on", "Rod on", "The part the rod's pin rides, when the model hangs the rod from another part than the one it works: optional")] {
                        ui.label(label).on_hover_text(tip);
                        let mut got = None;
                        part_combo(ui, (k, i), r[k].as_str().unwrap_or(""), true, &mut got);
                        match got { Some(Some(n)) => acts.push(Do::Set(i, k, n)), Some(None) => acts.push(Do::Clear(i, k)), None => {} }
                        ui.label(""); ui.end_row();
                    }
                });
                for (_, m) in problems.iter().filter(|(j, _)| *j == Some(i)) { ui.label(RichText::new(m).size(11.0).color(ERR)); }
            });
            ui.add_space(4.0);
        }

        if acts.is_empty() { return; }
        let mut p2 = proj.clone();
        let mut rows = rows.clone();
        let mut say: Option<(String, bool)> = None;
        // a .blend object named in a row becomes a model part of its own, at its origin (the pin)
        let as_part = |p2: &mut Value, n: &str, say: &mut Option<(String, bool)>| -> Option<String> {
            let origin = self.scene.objects.iter().find(|o| o.name == n).map(|o| o.origin).unwrap_or([0.0; 3]);
            match rigrams::split_part(p2, n, origin) { Ok(x) => Some(x), Err(e) => { *say = Some((e, true)); None } }
        };
        let mut show: Option<usize> = None;
        for a in acts {
            match a {
                Do::Set(i, k, n) => { if let Some(pn) = as_part(&mut p2, &n, &mut say) { rows[i][k] = json!(pn); } }
                Do::Clear(i, k) => { if let Some(o) = rows[i].as_object_mut() { o.remove(k); } }
                Do::Roll(i, k) => {
                    let (m, ax) = k.split_once(':').unwrap_or((k.as_str(), ""));
                    rigrams::set_mode(&mut rows[i], m);
                    if !ax.is_empty() { rows[i][m] = json!(ax); }
                }
                Do::Frame(i, f) => { rows[i]["frame"] = json!(f); }
                Do::Up(i, a) => { if a == "y" { if let Some(o) = rows[i].as_object_mut() { o.remove("up"); } } else { rows[i]["up"] = json!(a); } }
                Do::Remove(i) => { rows.remove(i); }
                Do::Add => { rows.push(json!({"barrel": "", "rod": "", "across": "x"})); }
                Do::AddPair => {
                    let (a, b) = (names[sel[0]].clone(), names[sel[1]].clone());
                    let (barrel, rod) = rigrams::guess_pair(&a, &b);
                    if let (Some(bp), Some(rp)) = (as_part(&mut p2, &barrel, &mut say), as_part(&mut p2, &rod, &mut say)) {
                        rows.push(rigrams::new_row(&bp, &rp));
                        say = Some((format!("Drawn ram added: barrel {}, rod {} (swap them in the row if that is backwards).", bp, rp), false));
                    }
                }
                Do::Show(i) => show = Some(i),
            }
        }
        if let Some(i) = show {
            let objs_of = rigrams::part_objects(&p2);
            let pick: Vec<usize> = ["barrel", "rod"].iter().filter_map(|k| rows[i][*k].as_str()).map(|n| objs_of.get(n).cloned().unwrap_or_else(|| n.to_string())).filter_map(|n| names.iter().position(|x| *x == n)).collect();
            if !pick.is_empty() { self.msel = pick.iter().copied().collect(); self.sel = pick.first().copied(); self.prop_row = None; }
        }
        if rows != rigrams::rows(&proj, &self.state["rig"]) || p2 != proj { p2["rigFile"] = rigrams::with_rows(doc, rows); }
        if p2 != proj { self.outl_cache = None; self.commit(p2); }
        if let Some((m, e)) = say { self.say(m, e); }
    }
}
