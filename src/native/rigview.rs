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

/// What the Rig panel was asked this frame.
enum RigDo { /// a new rig whose rows may name objects of the view (see `rigrams::adopt_objects`)
    Objects(Value), Deselect, AddLoop, AddRows(Vec<(String, Value)>), Select(String, usize), Add(String), Remove(String, usize), Show(String, usize), MakeParts }

/// A row's name in the outline: the parts it draws, as short as says which row it is.
pub fn row_label(table: &str, r: &Value) -> String {
    let s = |k: &str| r[k].as_str().filter(|x| !x.is_empty()).unwrap_or("?").to_string();
    match table {
        "pinned_ram" => format!("{} → {}", s("barrel"), s("rod")),
        "cylinder" => format!("{} → {}", s("base"), s("end")),
        "telescope" => format!("{} stages from frame {}", r["parts"].as_array().map_or(0, |a| a.len()), r["from"]),
        "posed" => format!("{} (frame {})", s("part"), r["frame"]),
        "road_wheel" => match r["wheels"].as_array() { Some(w) => format!("{} (hubs {})", s("part"), w.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ")), None => format!("{} (hub {})", s("part"), r["wheel"]) },
        "rigid_axle" | "beam" | "chain" => format!("{} (frame {})", s("part"), r["frame"]),
        "driveshaft" => format!("{} (hub {})", s("tube"), r["wheel"]),
        "rocker_link" => format!("{} + {}", s("rocker"), s("link")),
        "tp_linkage" => s("arm"),
        "track" => format!("{} ({})", s("node"), if r["side"].as_i64() == Some(-1) { "right" } else { "left" }),
        "wheel" => format!("{}{}", s("node"), if r["carrier"] == true { " (top roller)" } else { "" }),
        "hose" => r["anchors"].as_array().map_or("?".into(), |a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" → ")),
        "path" => format!("loop of {} points", r["points"].as_array().map_or(0, |a| a.len())),
        "hoses" => format!("segment {}", r["segment"].as_str().unwrap_or("hose_segment")),
        _ => table.to_string(),
    }
}

/// The model parts a row names (its part fields and part lists).
pub fn named_parts(spec: &Value, r: &Value) -> Vec<String> {
    let mut out = vec![];
    for f in spec["fields"].as_array().into_iter().flatten().filter(|f| f["ref"] == "part") {
        let v = &r[f["key"].as_str().unwrap_or("")];
        if let Some(s) = v.as_str() { if !s.is_empty() { out.push(s.to_string()); } }
        for s in v.as_array().into_iter().flatten().filter_map(|x| x.as_str()) { out.push(s.to_string()); }
    }
    out
}

/// The parts a row names that the model does not have.
pub fn missing_parts(spec: &Value, r: &Value, parts: &[String]) -> Vec<String> { named_parts(spec, r).into_iter().filter(|n| !parts.contains(n)).collect() }

impl App {
    /// The model parts a rig row may name: a `.blend` project's model parts, a built mod's mesh parts (the scene's objects).
    fn rig_parts(&self) -> Vec<String> {
        let proj = self.project();
        if proj["source"]["kind"] == "blend" { proj["parts"].as_array().into_iter().flatten().filter_map(|x| x["name"].as_str().map(String::from)).collect() }
        else { self.scene.objects.iter().map(|o| o.name.clone()).collect() }
    }

    /// The Rig panel: a short header (whose rig file it is, the file's buttons), then an outline of every row of the rig file grouped by what it draws, and
    /// beside it the selected row's form. The view draws the rig at once, so a row is seen working as soon as it is right.
    pub(super) fn rig_tab(&mut self, ui: &mut egui::Ui) {
        let proj = self.project().clone();
        if proj["item"].is_null() { ui.label(RichText::new("  Open or start a vehicle first.").color(DIM)); return; }
        let blend = proj["source"]["kind"] == "blend";
        let own = rigrams::has_own(&proj);
        let file_rig = proj["item"]["model"]["rig"].as_str().map(String::from);
        let doc = rigrams::doc(&proj, &self.state["rig"]);
        let id = proj["itemId"].as_str().unwrap_or("item").to_string();
        let rs = rigrams::rig_schema();
        let parts = self.rig_parts();
        let mut new_doc: Option<Option<Value>> = None; // Some(Some(doc)): set the project's rig; Some(None): drop it
        let mut acts: Vec<RigDo> = vec![];

        // ---- the header
        ui.add_space(4.0);
        let status = match (own, &file_rig) {
            (true, Some(n)) => format!("Your rig: export writes it as {}.", n),
            (true, None) => format!("Your rig: export writes it as {}_rig.toml and names it in [model] rig.", id),
            (false, Some(n)) => format!("The mod's rig file {}. Editing anything makes the project's own copy.", n),
            (false, None) => format!("No rig file yet. Add rows with + and export writes {}_rig.toml.", id),
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(status).size(11.0).color(if own { ACC } else { FG })).on_hover_text("The rig file draws what moves on its own over the model: rams between their pins, parts placed by the machine (wheels, axles, beams, a bed), linkages, chains, belt shoes and hoses. Every name in it is a part of the model.");
            if own && !blend && file_rig.is_some() && ui.small_button("Use the mod's rig file again").on_hover_text("Drop your copy: the mod's own rig file stands (Ctrl+Z brings yours back)").clicked() { new_doc = Some(None); }
            if doc.as_object().map_or(false, |o| !o.is_empty()) && ui.small_button("Remove the rig file").on_hover_text("Empty the rig: export leaves the rig file out and [model] no longer names it").clicked() { new_doc = Some(Some(json!({}))); }
            if blend {
                let sel = self.selection();
                if ui.add_enabled(!sel.is_empty(), egui::Button::new(format!("Make the {} selected object{} parts", sel.len(), if sel.len() == 1 { "" } else { "s" })).small())
                    .on_hover_text("A rig names model parts, and each part has one origin (its pin). This makes each selected object a model part of its own, named after it, at its origin, hanging from the part it was in.")
                    .on_disabled_hover_text("Select objects in the view first").clicked() { acts.push(RigDo::MakeParts); }
            }
        });
        let kept: Vec<String> = doc.as_object().map(|o| o.keys().filter(|k| rs["tables"].get(k.as_str()).is_none() && !is_loop_key(&doc, k)).cloned().collect()).unwrap_or_default();
        if !kept.is_empty() { ui.label(RichText::new(format!("Kept as they are (the panel does not edit them): {}", kept.join(", "))).size(10.5).color(DIM)); }
        if !proj["item"]["model"].is_object() { ui.label(RichText::new("This item has no [model]: a rig file draws on the model, so it is only written once the item has one.").size(11.0).color(WARN)); }
        ui.add_space(2.0);
        ui.separator();

        let (nframes, nhubs) = (frame_labels(&proj["item"]).len(), hub_labels(&proj["item"]).len());
        // every row's problems, worked out again only when the rig, the parts or what the item hands change (not every frame: a scroll redraws it)
        let key = (doc.clone(), parts.len(), nframes, nhubs);
        if self.rig_probs.as_ref().map_or(true, |c| c.0 != key) { let p = all_problems(&doc, &parts, nframes, nhubs); self.rig_probs = Some((key, std::rc::Rc::new(p))); }
        let probs = self.rig_probs.as_ref().map(|c| c.1.clone()).unwrap_or_default();
        // ---- the outline and the inspector, side by side, each scrolling on its own
        let h = ui.available_height().max(120.0);
        // worked out again only when the rig or the parts change (a scroll redraws the panel)
        let skey = (doc.clone(), parts.len(), self.scene.generation);
        if self.rig_sugg.as_ref().map_or(true, |c| c.0 != skey) {
            // in a .blend project the barrels and wheels are still objects of the bigger parts: they are looked for by object, and become parts when added
            let drawn = if blend { self.state["rig"].clone() } else { doc.clone() };
            let objs = free_objects(&proj, &drawn, &self.scene.objects);
            let names: Vec<String> = objs.iter().map(|o| o.0.clone()).collect();
            let mut v: Vec<(String, Value)> = suggest_rams(&drawn, &names).into_iter().map(|r| ("pinned_ram".to_string(), r)).collect();
            // each ram rolls about the joint it works
            let binds = pose::rig_map(&proj, &self.state["rig"], &self.scene.objects);
            for (_, r) in v.iter_mut() {
                let i = |k: &str| self.scene.objects.iter().position(|o| Some(o.name.as_str()) == r[k].as_str());
                let (Some(b), Some(d)) = (i("barrel"), i("rod")) else { continue };
                let on = |k: usize| pose::bind_of_project(&proj, &binds, &self.scene.objects, k);
                let (p, q, o) = (self.scene.objects[b].origin, self.scene.objects[d].origin, &self.scene.objects[b]);
                let roll = guess_roll(&proj["item"], (on(b).as_deref(), on(d).as_deref()), [q[0] - p[0], q[1] - p[1], q[2] - p[2]], o.turned.then(|| o.frame[1]));
                r["across"] = json!(roll);
            }
            v.extend(suggest_road_wheels(&drawn, &proj["item"], &objs).into_iter().map(|r| ("road_wheel".to_string(), r)));
            self.rig_sugg = Some((skey, std::rc::Rc::new(v)));
        }
        let suggestions: Vec<(String, Value)> = self.rig_sugg.as_ref().map(|c| (*c.1).clone()).unwrap_or_default();
        let sel = self.rig_sel.clone().filter(|(t, i)| t == "handed" || (t == "suggest" && !suggestions.is_empty()) || t == "tracktools" || (t == "loop" && *i < loop_names(&doc).len()) || (rs["tables"][t.as_str()]["array"] == true && *i < doc[t.as_str()].as_array().map_or(0, |a| a.len())) || (rs["tables"][t.as_str()]["array"] != true && doc.get(t.as_str()).is_some()));
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(270.0, h), Layout::top_down(Align::Min), |ui| {
                egui::ScrollArea::vertical().id_salt("rig-outline").auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_width(262.0);
                    // rows the model suggests (ram pairs by part name, a road wheel per hub): what a rig started from nothing needs first
                    if !suggestions.is_empty() && ui.selectable_label(sel.as_ref().map_or(false, |s| s.0 == "suggest"), RichText::new(format!("Suggestions ({})", suggestions.len())).size(11.5).color(ACC)).on_hover_text("Rows the model's parts suggest: drawn rams by their names, road wheels by their hubs").clicked() { acts.push(RigDo::Select("suggest".into(), 0)); }
                    if ui.selectable_label(sel.as_ref().map_or(false, |s| s.0 == "handed"), RichText::new("Frames and hubs the item hands its rig").size(11.5)).on_hover_text("The numbers rig rows name: the item's [model] frames and its wheel hubs").clicked() { acts.push(RigDo::Select("handed".into(), 0)); }
                    for g in rs["groups"].as_array().into_iter().flatten() {
                        let (head, tables) = (g[0].as_str().unwrap_or(""), g[1].as_array().cloned().unwrap_or_default());
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(head).size(11.0).strong().color(DIM));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.menu_button(RichText::new("+").strong(), |ui| {
                                    for t in tables.iter().filter_map(|t| t.as_str()) {
                                        let spec = &rs["tables"][t];
                                        let single = spec["array"] != true;
                                        let full = if single { doc.get(t).is_some() } else { doc[t].as_array().map_or(0, |a| a.len()) as u64 >= spec["max"].as_u64().unwrap_or(64) };
                                        if ui.add_enabled(!full, egui::Button::new(spec["title"].as_str().unwrap_or(t))).on_hover_text(spec["help"].as_str().unwrap_or("")).clicked() { acts.push(RigDo::Add(t.to_string())); ui.close(); }
                                    }
                                });
                            });
                        });
                        let mut any = false;
                        for t in tables.iter().filter_map(|t| t.as_str()) {
                            let spec = &rs["tables"][t];
                            let rows: Vec<Value> = if spec["array"] == true { doc[t].as_array().cloned().unwrap_or_default() } else if let Some(v) = doc.get(t) { vec![v.clone()] } else { vec![] };
                            if rows.is_empty() { continue; }
                            any = true;
                            let mut draw = |ui: &mut egui::Ui| for (i, r) in rows.iter().enumerate() {
                                let bad = probs.contains_key(&(t.to_string(), i));
                                let on = sel.as_ref().map_or(false, |(st, si)| st == t && *si == i);
                                let text = format!("{}{}", if bad { "! " } else { "" }, row_label(t, r));
                                let resp = ui.selectable_label(on, RichText::new(text).size(11.5).color(if bad { ERR } else { FG })).on_hover_text(spec["title"].as_str().unwrap_or(t));
                                if resp.clicked() { acts.push(RigDo::Select(t.to_string(), i)); }
                            };
                            // a long table (a track's belt shoes) folds away under its title, open while one of its rows is picked
                            if rows.len() > 12 {
                                let nbad = (0..rows.len()).filter(|i| probs.contains_key(&(t.to_string(), *i))).count();
                                let head = format!("{} ({}){}", spec["title"].as_str().unwrap_or(t), rows.len(), if nbad > 0 { format!(", {} with problems", nbad) } else { String::new() });
                                let open = sel.as_ref().map_or(false, |(st, _)| st == t);
                                egui::CollapsingHeader::new(RichText::new(head).size(11.5).color(if nbad > 0 { ERR } else { FG })).id_salt(("rig-fold", t)).open(if open { Some(true) } else { None }).default_open(false).show(ui, |ui| draw(ui));
                            } else { draw(ui); }
                        }
                        if !any { ui.label(RichText::new("  none").size(11.0).color(DIM)); }
                        // the track helpers, under the belt tracks' rows
                        if head == "Belt tracks" { if ui.selectable_label(sel.as_ref().map_or(false, |s| s.0 == "tracktools"), RichText::new("Track helpers: wheels, path, shoes from the model").size(11.0).color(ACC)).clicked() { acts.push(RigDo::Select("tracktools".into(), 0)); } }
                    }
                    // the belt loops (a conveyor's: an item's [[belt]] names one)
                    ui.add_space(6.0);
                    let loops = loop_names(&doc);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Conveyor belt loops").size(11.0).strong().color(DIM));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.add_enabled(loops.len() < crate::beltloop::MAX_LOOPS, egui::Button::new(RichText::new("+").strong())).on_hover_text("A new belt loop").on_disabled_hover_text("A rig holds 4 loops at most").clicked() { acts.push(RigDo::AddLoop); }
                        });
                    });
                    let have: HashSet<&str> = parts.iter().map(|s| s.as_str()).collect();
                    for (i, n) in loops.iter().enumerate() {
                        let bad = !crate::beltloop::problems(&doc, n, &|p| have.contains(p)).is_empty();
                        let on = sel.as_ref().map_or(false, |(st, si)| st == "loop" && *si == i);
                        let segs = doc[format!("{}_segment", n).as_str()].as_array().map_or(0, |a| a.len());
                        if ui.selectable_label(on, RichText::new(format!("{}{} ({} segments)", if bad { "! " } else { "" }, n, segs)).size(11.5).color(if bad { ERR } else { FG })).clicked() { acts.push(RigDo::Select("loop".into(), i)); }
                    }
                    if loops.is_empty() { ui.label(RichText::new("  none").size(11.0).color(DIM)); }
                });
            });
            ui.separator();
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), h), Layout::top_down(Align::Min), |ui| {
                egui::ScrollArea::vertical().id_salt("rig-inspector").auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_width(ui.available_width() - 8.0);
                    match &sel {
                        None => {
                            ui.add_space(8.0);
                            ui.label(RichText::new("Pick a row on the left to edit it, or press + beside a group to add one.").color(DIM));
                            ui.add_space(4.0);
                            ui.label(RichText::new("Every name in the rig is a part of the model, and each part is placed by one row at most. Points are in the model's own frame, in metres.").size(11.0).color(DIM));
                        }
                        Some((t, _)) if t == "handed" => self.rig_handed(ui, &proj),
                        Some((t, _)) if t == "tracktools" => { if let Some(d) = self.rig_track_tools(ui, &doc) { acts.push(RigDo::Objects(d)); } }
                        Some((t, _)) if t == "suggest" => {
                            ui.label(RichText::new("Suggested rows").strong());
                            ui.label(RichText::new("What the model's parts suggest, from their names and places: check each one after adding it (a ram's roll, a wheel's half turn).").size(11.0).color(DIM));
                            if ui.button(format!("Add all {}", suggestions.len())).clicked() { acts.push(RigDo::AddRows(suggestions.clone())); }
                            ui.add_space(4.0);
                            for (k, (t2, r)) in suggestions.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    if ui.small_button("Add").clicked() { acts.push(RigDo::AddRows(vec![(t2.clone(), r.clone())])); }
                                    ui.label(format!("{}: {}", rs["tables"][t2.as_str()]["title"].as_str().unwrap_or(t2), row_label(t2, r)));
                                    let _ = k;
                                });
                            }
                        }
                        Some((t, i)) if t == "pinned_ram" => self.rig_rams_section(ui, Some(*i)),
                        Some((t, i)) if t == "loop" => {
                            let name = loop_names(&doc).get(*i).cloned().unwrap_or_default();
                            if let Some((d, gone)) = self.rig_loop(ui, &doc, &name, &parts) { acts.push(RigDo::Objects(d)); if gone { acts.push(RigDo::Deselect); } }
                        }
                        Some((t, i)) => {
                            let spec = &rs["tables"][t.as_str()];
                            let single = spec["array"] != true;
                            let row = if single { doc[t.as_str()].clone() } else { doc[t.as_str()][*i].clone() };
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("{}: {}", spec["title"].as_str().unwrap_or(t), row_label(t, &row))).strong());
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.small_button("Remove").clicked() { acts.push(RigDo::Remove(t.clone(), *i)); }
                                    if ui.small_button("Show").on_hover_text("Select the parts it names in the view").clicked() { acts.push(RigDo::Show(t.clone(), *i)); }
                                });
                            });
                            if let Some(help) = spec["help"].as_str() { ui.label(RichText::new(help).size(11.0).color(DIM)); }
                            for m in probs.get(&(t.clone(), *i)).into_iter().flatten() { ui.label(RichText::new(m).size(11.0).color(ERR)); }
                            ui.add_space(4.0);
                            let schema = json!({"tables": rs["tables"].clone(), "branches": self.schema["branches"].clone()});
                            let refs = forms::Refs::new(&doc, &schema, parts.clone());
                            let prof = self.schema["branches"]["staging"].clone();
                            let br = forms::Branch { profile: &prof };
                            let mut d2 = doc.clone();
                            ui.ctx().data_mut(|d| d.insert_temp(forms::root_id(), "rig".to_string()));
                            // frames and hubs are picked by name above the form, which shows the rest
                            let mut row_now = row.clone();
                            let picked = self.rig_pickers(ui, spec, &mut row_now, &format!("{}{}", t, i));
                            let picked = picked | (t == "cylinder" && self.cylinder_helpers(ui, &mut row_now));
                            let picked = picked | (t == "hose" && self.hose_helpers(ui, &mut row_now));
                            let mut lean = spec.clone();
                            if let Some(f) = lean["fields"].as_array_mut() { f.retain(|x| !PICKED.contains(&x["key"].as_str().unwrap_or(""))); }
                            let mut schema2 = schema.clone();
                            schema2["tables"][t.as_str()] = lean.clone();
                            if single { d2[t.as_str()] = row_now; } else { d2[t.as_str()][*i] = row_now; }
                            let changed = picked | if single { forms::fields(ui, &lean, &mut d2[t.as_str()], &refs, &br, t, &format!("rigedit{}", t), t) } else { forms::row(ui, t, *i, &mut d2, &schema2, &refs, &br, "rigedit") };
                            ui.ctx().data_mut(|d| d.remove_temp::<String>(forms::root_id()));
                            if changed { acts.push(RigDo::Objects(d2)); }
                        }
                    }
                });
            });
        });

        // ---- what was asked
        if let Some(d) = new_doc.take() {
            let mut p2 = proj.clone();
            match d { Some(d) => p2["rigFile"] = d, None => { if let Some(o) = p2.as_object_mut() { o.remove("rigFile"); } } }
            self.rig_sel = None;
            self.commit(p2);
            return;
        }
        let mut d2 = doc.clone();
        let mut proj2 = proj.clone();
        let mut adopt = false;
        for a in acts {
            match a {
                RigDo::Select(t, i) => self.rig_sel = Some((t, i)),
                RigDo::Deselect => self.rig_sel = None,
                RigDo::AddRows(rows) => {
                    adopt = true;
                    let n = rows.len();
                    for (t, r) in rows { if !d2[t.as_str()].is_array() { d2[t.as_str()] = json!([]); } d2[t.as_str()].as_array_mut().unwrap().push(r); }
                    self.say(format!("{} row{} added: check each in its form.", n, if n == 1 { "" } else { "s" }), false);
                }
                RigDo::AddLoop => {
                    let taken = loop_names(&d2);
                    let name = forms::unique("belt", &taken);
                    if !d2["loop"].is_object() { d2["loop"] = json!({}); }
                    d2["loop"][name.as_str()] = json!({"width": 0.6, "points": []});
                    self.rig_sel = Some(("loop".into(), taken.len()));
                }
                RigDo::Add(t) => {
                    let spec = &rs["tables"][t.as_str()];
                    if t == "pinned_ram" {
                        let mut rows = rigrams::rows(&proj, &self.state["rig"]);
                        rows.push(json!({"barrel": "", "rod": "", "across": "x"}));
                        self.rig_sel = Some((t.clone(), rows.len() - 1));
                        d2 = rigrams::with_rows(d2, rows);
                    } else if spec["array"] == true {
                        let schema = json!({"tables": rs["tables"].clone()});
                        let refs = forms::Refs::new(&d2, &schema, parts.clone());
                        let existing = d2[t.as_str()].as_array().cloned().unwrap_or_default();
                        let row = forms::new_row(&t, spec, &existing, &d2, &refs);
                        if !d2[t.as_str()].is_array() { d2[t.as_str()] = json!([]); }
                        d2[t.as_str()].as_array_mut().unwrap().push(row);
                        self.rig_sel = Some((t.clone(), existing.len()));
                    } else {
                        d2[t.as_str()] = json!({});
                        self.rig_sel = Some((t.clone(), 0));
                    }
                }
                RigDo::Remove(t, i) => {
                    if rs["tables"][t.as_str()]["array"] == true { if let Some(a) = d2[t.as_str()].as_array_mut() { if i < a.len() { a.remove(i); } } } else if let Some(o) = d2.as_object_mut() { o.remove(&t); }
                    self.rig_sel = None;
                }
                RigDo::Show(t, i) => {
                    let spec = &rs["tables"][t.as_str()];
                    let row = if spec["array"] == true { d2[t.as_str()][i].clone() } else { d2[t.as_str()].clone() };
                    let objs_of = rigrams::part_objects(&proj);
                    let pick: Vec<usize> = named_parts(spec, &row).iter().map(|n| objs_of.get(n).cloned().unwrap_or_else(|| n.clone())).filter_map(|n| self.scene.objects.iter().position(|o| o.name == n)).collect();
                    if pick.is_empty() { self.say("It names no part of the model yet.", true); } else { self.msel = pick.iter().copied().collect(); self.sel = pick.first().copied(); self.prop_row = None; }
                }
                RigDo::Objects(d) => { d2 = d; adopt = true; }
                RigDo::MakeParts => {
                    let mut p2 = proj.clone();
                    let mut made = vec![];
                    for i in self.selection() { if let Some(o) = self.scene.objects.get(i) { match rigrams::split_part(&mut p2, &o.name, o.origin) { Ok(n) => made.push(n), Err(e) => self.say(e, true) } } }
                    if p2 != proj { self.outl_cache = None; self.commit(p2); self.say(format!("Parts: {}", made.join(", ")), false); }
                    return;
                }
            }
        }
        if adopt {
            let objs: Vec<(String, [f32; 3])> = self.scene.objects.iter().map(|o| (o.name.clone(), o.origin)).collect();
            let errs = rigrams::adopt_objects(&mut proj2, &mut d2, &objs);
            if proj2 != proj { self.outl_cache = None; }
            if !errs.is_empty() { self.say(errs.join("; "), true); }
        }
        if d2 != doc {
            // a table emptied by its last row's removal goes from the file
            if let Some(o) = d2.as_object_mut() { o.retain(|_, v| !(v.is_array() && v.as_array().unwrap().is_empty()) && !v.is_null()); }
            let mut p2 = proj2.clone();
            p2["rigFile"] = d2;
            self.commit(p2);
        }
    }

    /// The frames and hubs the item hands its rig, by number: what a row's `frame`, `wheel` and `wheels` name.
    fn rig_handed(&mut self, ui: &mut egui::Ui, proj: &Value) {
        ui.label(RichText::new("Frames and hubs the item hands its rig").strong());
        self.rig_frames(ui, proj);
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
    /// `only`: draw that one row alone (the Rig panel's inspector), without the section's header and buttons.
    pub(super) fn rig_rams_section(&mut self, ui: &mut egui::Ui, only: Option<usize>) {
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

        if only.is_none() {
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
        }

        let part_combo = |ui: &mut egui::Ui, id: (&str, usize), cur: &str, optional: bool, out: &mut Option<Option<String>>| {
            egui::ComboBox::from_id_salt(("rigram", id.0, id.1)).selected_text(if cur.is_empty() { if optional { "(none)" } else { "pick a part" } } else { cur }).width(180.0).height(320.0).show_ui(ui, |ui| {
                if optional && ui.selectable_label(cur.is_empty(), "(none)").clicked() { *out = Some(None); }
                for n in &names { if ui.selectable_label(n == cur, n).clicked() { *out = Some(Some(n.clone())); } }
            });
        };
        for (i, r) in rows.iter().enumerate() {
            if only.map_or(false, |o| o != i) { continue; }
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
                        ui.label("Frame").on_hover_text("Which of the item's [model] frames gives the up axis");
                        if let Some(Some(f)) = pick_number(ui, ("rigram-frame", i), r["frame"].as_u64(), &frame_labels(&proj["item"]), false) { acts.push(Do::Frame(i, f)); }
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
                Do::Remove(i) => { rows.remove(i); if only.is_some() { self.rig_sel = None; } }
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

#[cfg(test)]
mod outline_tests {
    use super::*;
    #[test] fn rows_are_named_by_what_they_draw_and_missing_parts_are_found() {
        let rs = rigrams::rig_schema();
        assert_eq!(row_label("pinned_ram", &json!({"barrel": "b", "rod": "r"})), "b → r");
        assert_eq!(row_label("road_wheel", &json!({"part": "w", "wheels": [2, 3]})), "w (hubs 2, 3)");
        assert_eq!(row_label("track", &json!({"node": "shoe_1", "side": -1})), "shoe_1 (right)");
        let tele = json!({"parts": ["s1", "s2", "gone"], "from": 0, "to": 1, "stage_len": 0.5});
        assert_eq!(named_parts(&rs["tables"]["telescope"], &tele), vec!["s1", "s2", "gone"]);
        assert_eq!(missing_parts(&rs["tables"]["telescope"], &tele, &["s1".into(), "s2".into()]), vec!["gone"]);
    }
}

/// The fields the Rig panel shows as pickers rather than numbers: frames (`frame`, `from`, `to`) and hubs (`wheel`, `wheels`).
const PICKED: [&str; 5] = ["frame", "from", "to", "wheel", "wheels"];

/// The item's `[model] frames` as the rig numbers them: "0: body front", with the point where one is given.
pub fn frame_labels(item: &Value) -> Vec<String> {
    item["model"]["frames"].as_array().into_iter().flatten().enumerate().map(|(i, f)| {
        let at = f["at"].as_array().map(|a| format!(" at [{}]", a.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))).unwrap_or_default();
        match f["tailgate"].as_str() { Some(t) => format!("{}: tailgate {}", i, t), None => format!("{}: body {}{}", i, f["body"].as_str().unwrap_or("?"), at) }
    }).collect()
}

/// The item's wheel hubs as the rig numbers them: a track pair's stations, then each axle's right and left wheel, then the running gear's `[[wheel]]` rows.
pub fn hub_labels(item: &Value) -> Vec<String> {
    let hubs = pose::hubs(item);
    let wheel_rows: Vec<String> = item["wheel"].as_array().into_iter().flatten().map(|w| w["name"].as_str().unwrap_or("?").to_string()).collect();
    let first_wheel = hubs.len().saturating_sub(wheel_rows.len());
    hubs.iter().enumerate().map(|(i, (body, axle))| {
        let side = if i % 2 == 0 { "right" } else { "left" };
        match (axle, body) {
            (Some(a), Some(b)) => format!("{}: axle {} on {}, {}", i, a, b, side),
            _ if i >= first_wheel && !wheel_rows.is_empty() => format!("{}: [[wheel]] {} on {}", i, wheel_rows[i - first_wheel], body.clone().unwrap_or_else(|| "?".into())),
            _ => format!("{}: track pair station, {}", i, side),
        }
    }).collect()
}

/// One number picked from a labelled list (a frame or a hub). `None` in `cur`: not set. Returns Some(new) when changed (Some(None): cleared).
fn pick_number(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, cur: Option<u64>, labels: &[String], optional: bool) -> Option<Option<u64>> {
    let mut out = None;
    let text = match cur { None => if optional { "(none)".to_string() } else { "pick one".to_string() }, Some(n) => labels.get(n as usize).cloned().unwrap_or_else(|| format!("{}: the item has no such one", n)) };
    let bad = cur.map_or(false, |n| n as usize >= labels.len());
    egui::ComboBox::from_id_salt(id).selected_text(RichText::new(text).color(if bad { ERR } else { FG })).width(260.0).height(320.0).show_ui(ui, |ui| {
        if optional && ui.selectable_label(cur.is_none(), "(none)").clicked() { out = Some(None); }
        for (i, l) in labels.iter().enumerate() { if ui.selectable_label(cur == Some(i as u64), l).clicked() { out = Some(Some(i as u64)); } }
        if labels.is_empty() { ui.label(RichText::new("The item hands none (see Frames and hubs)").color(DIM)); }
    });
    out
}

impl App {
    /// The button that lets a hub or frame be clicked in the 3D view for field `k` of the row `salt` stands for (its place `j` in a pair).
    fn pick_in_view(&self, ui: &mut egui::Ui, salt: &str, k: &str, j: Option<usize>) {
        if !ui.small_button("Pick in the view").on_hover_text("Shows every one in the view: click the one you mean (Esc cancels)").clicked() { return; }
        let what = if k.starts_with("wheel") { "hub" } else { "frame" };
        ui.ctx().data_mut(|d| d.insert_temp(forms::pick_id(), forms::PickReq { row: format!("rignum/{}", salt), key: format!("{}{}", k, j.map_or(String::new(), |j| format!(".{}", j))), label: format!("the {}", what) }));
    }

    /// The hubs or frames a `rignum` pick offers, where the pose has put them: number, place, name.
    pub(super) fn rig_pick_marks(&self, req: &forms::PickReq) -> Vec<(usize, [f32; 3], String)> {
        let item = &self.project()["item"];
        let bodies = pose::body_mats(item, &self.pose);
        let on = |b: Option<&str>, p: [f32; 3]| b.and_then(|b| bodies.get(b)).map_or(p, |m| pose::point(m, p));
        if req.key.starts_with("wheel") {
            let hubs = pose::hubs(item);
            hub_places(item).into_iter().zip(hub_labels(item)).enumerate().filter_map(|(i, (p, l))| Some((i, on(hubs[i].0.as_deref(), p?), l))).collect()
        } else {
            frame_places(item).into_iter().zip(frame_labels(item)).enumerate().filter_map(|(i, ((p, b), l))| Some((i, on(b.as_deref(), p?), l))).collect()
        }
    }

    /// The hub or frame clicked in the view, put into the row that asked.
    pub(super) fn apply_rig_pick(&mut self, req: forms::PickReq, n: usize) {
        let mut doc = rigrams::doc(self.project(), &self.state["rig"]);
        let (t, i) = { let s = req.row.trim_start_matches("rignum/"); let cut = s.trim_end_matches(|c: char| c.is_ascii_digit()).len(); (s[..cut].to_string(), s[cut..].parse::<usize>().unwrap_or(0)) };
        if doc[t.as_str()][i].is_null() { return; }
        let row = &mut doc[t.as_str()][i];
        match req.key.split_once('.') {
            Some((k, j)) => { let mut a = [row[k][0].as_u64().unwrap_or(0), row[k][1].as_u64().unwrap_or(0)]; if let Some(x) = j.parse::<usize>().ok().and_then(|j| a.get_mut(j)) { *x = n as u64; } row[k] = json!(a); }
            None => row[req.key.as_str()] = json!(n),
        }
        let mut p2 = self.project().clone();
        p2["rigFile"] = doc;
        self.commit(p2);
    }

    /// The picker rows of a rig row (frames and hubs by name, not number), and a part selected in the view put into one of its part fields. True when the row changed.
    fn rig_pickers(&mut self, ui: &mut egui::Ui, spec: &Value, row: &mut Value, salt: &str) -> bool {
        let item = self.project()["item"].clone();
        let (frames, hubs) = (frame_labels(&item), hub_labels(&item));
        let mut changed = false;
        let fields: Vec<Value> = spec["fields"].as_array().cloned().unwrap_or_default();
        let picked: Vec<&Value> = fields.iter().filter(|f| PICKED.contains(&f["key"].as_str().unwrap_or(""))).collect();
        if !picked.is_empty() {
            egui::Grid::new(("rig-pick", salt)).num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
                for f in picked {
                    let k = f["key"].as_str().unwrap_or("");
                    let req = f["req"] == true;
                    // `wheel` and `wheels` are either-or where neither is required: show the one in use, and a way to the other
                    if !req && k == "wheel" && row.get("wheels").is_some() { continue; }
                    if !req && k == "wheels" && row.get("wheels").is_none() {
                        ui.label("");
                        if ui.small_button("Use two hubs instead (one part between them: a drum)").on_hover_text(f["help"].as_str().unwrap_or("")).clicked() { let a = row["wheel"].as_u64().unwrap_or(0); row["wheels"] = json!([a, a + 1]); if let Some(o) = row.as_object_mut() { o.remove("wheel"); } changed = true; }
                        ui.end_row();
                        continue;
                    }
                    let labels = if k.starts_with("wheel") { &hubs } else { &frames };
                    let what = match k { "from" => "From frame", "to" => "To frame", "frame" => "Frame", "wheel" => "Hub", _ => "Hubs" };
                    ui.label(what).on_hover_text(f["help"].as_str().unwrap_or(""));
                    if k == "wheels" {
                        ui.horizontal(|ui| {
                            let cur: Vec<Option<u64>> = (0..2).map(|j| row[k][j].as_u64()).collect();
                            for j in 0..2 {
                                self.pick_in_view(ui, salt, k, Some(j));
                                if let Some(v) = pick_number(ui, ("rig-pick", salt, k, j), cur[j], labels, false) {
                                    let mut a = vec![cur[0].map_or(json!(0), |x| json!(x)), cur[1].map_or(json!(0), |x| json!(x))];
                                    a[j] = json!(v.unwrap_or(0));
                                    row[k] = json!(a);
                                    if !req { if let Some(o) = row.as_object_mut() { o.remove("wheel"); } }
                                    changed = true;
                                }
                            }
                            if !req && row.get(k).is_some() && ui.small_button("One hub instead").clicked() { let a = row[k][0].as_u64().unwrap_or(0); if let Some(o) = row.as_object_mut() { o.remove(k); } row["wheel"] = json!(a); changed = true; }
                        });
                    } else {
                        ui.horizontal(|ui| {
                            if let Some(v) = pick_number(ui, ("rig-pick", salt, k), row[k].as_u64(), labels, !req) {
                        match v { Some(n) => { row[k] = json!(n); if k == "wheel" { if let Some(o) = row.as_object_mut() { o.remove("wheels"); } } } None => { if let Some(o) = row.as_object_mut() { o.remove(k); } } }
                        changed = true;
                            }
                            self.pick_in_view(ui, salt, k, None);
                        });
                    }
                    ui.end_row();
                }
            });
            ui.add_space(2.0);
        }
        // a part selected in the view, to put into one of the row's part fields
        let sel = self.selection();
        let part_keys: Vec<String> = fields.iter().filter(|f| f["ref"] == "part" && f["type"] == "ref").filter_map(|f| f["key"].as_str().map(String::from)).collect();
        if sel.len() == 1 && !part_keys.is_empty() {
            let name = self.scene.objects.get(sel[0]).map(|o| o.name.clone()).unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("Selected in the view: {}", name)).size(11.0).color(ACC));
                for k in &part_keys {
                    if row[k.as_str()].as_str() != Some(name.as_str()) && ui.small_button(format!("use as {}", k)).clicked() {
                        // a .blend object named here becomes a part of its own as the row is saved (`RigDo::Objects`)
                        row[k.as_str()] = json!(name);
                        changed = true;
                    }
                }
            });
        }
        changed
    }
}

#[cfg(test)]
mod picker_tests {
    use super::*;
    #[test] fn frames_and_hubs_are_listed_by_name() {
        let item = json!({"model": {"frames": [{"body": "front"}, {"body": "rear", "at": [0, 1, 0]}, {"tailgate": "gate"}]},
            "body": [{"name": "front"}], "axle": [{"name": "fa", "body": "front"}], "wheels": {"radius": 0.5}});
        assert_eq!(frame_labels(&item), vec!["0: body front", "1: body rear at [0, 1, 0]", "2: tailgate gate"]);
        let hubs = hub_labels(&item);
        assert!(hubs.iter().all(|h| h.contains(": ")), "{:?}", hubs);
    }
}

/// The parts a row places (every part field but the pins it only reads: a cylinder's base and end, a ram's `rod_on`, a rocker link's carrier, a linkage's
/// lug, a hose's anchors and the hoses' segment). The game lets one row place a part.
fn placed(t: &str, r: &Value) -> Vec<String> {
    let s = &rigrams::rig_schema()["tables"][t];
    let reads: &[&str] = match t { "cylinder" => &["base", "end"], "pinned_ram" => &["rod_on"], "rocker_link" => &["carrier"], "tp_linkage" => &["lug"], "hose" => &["anchors"], "hoses" => &["segment"], _ => &[] };
    s["fields"].as_array().into_iter().flatten().filter(|f| f["ref"] == "part" && !reads.contains(&f["key"].as_str().unwrap_or(""))).flat_map(|f| {
        let v = &r[f["key"].as_str().unwrap_or("")];
        v.as_str().filter(|x| !x.is_empty()).map(String::from).into_iter().chain(v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)))
    }).collect()
}

/// What is wrong with every rig row, in words, keyed by (table, index): a part the model lacks, a frame or hub the item does not hand, a part another row
/// places too, and the rules of its own table (a cylinder's four parts, a telescope's two frames, a road wheel's hub). One pass: which rows place each part
/// is gathered first, so a rig of hundreds of belt shoes is checked in a moment.
pub fn all_problems(doc: &Value, parts: &[String], frames: usize, hubs: usize) -> HashMap<(String, usize), Vec<String>> {
    let rs = rigrams::rig_schema();
    let have: HashSet<&str> = parts.iter().map(|s| s.as_str()).collect();
    let mut rows: Vec<(&str, usize, &Value)> = vec![];
    for (t, s) in rs["tables"].as_object().into_iter().flatten() {
        if s["array"] == true { for (i, r) in doc[t.as_str()].as_array().into_iter().flatten().enumerate() { rows.push((t.as_str(), i, r)); } }
        else if let Some(r) = doc.get(t.as_str()) { rows.push((t.as_str(), 0, r)); }
    }
    let placements: Vec<Vec<String>> = rows.iter().map(|(t, _, r)| placed(t, r)).collect();
    let mut by_part: HashMap<&str, Vec<usize>> = HashMap::new();
    for (k, ps) in placements.iter().enumerate() { for p in ps { by_part.entry(p.as_str()).or_default().push(k); } }
    let mut out = HashMap::new();
    for (k, (t, i, row)) in rows.iter().enumerate() {
        let spec = &rs["tables"][*t];
        let mut msgs = vec![];
        let miss: Vec<String> = named_parts(spec, row).into_iter().filter(|n| !have.contains(n.as_str())).collect();
        if !miss.is_empty() { msgs.push(format!("Not a part of the model: {}.", miss.join(", "))); }
        for key in ["frame", "from", "to"] { if let Some(n) = row[key].as_u64() { if n as usize >= frames { msgs.push(format!("{} {} : the item hands {} frame{}.", key, n, frames, if frames == 1 { "" } else { "s" })); } } }
        let mut hub_nums: Vec<u64> = row["wheel"].as_u64().into_iter().collect();
        hub_nums.extend(row["wheels"].as_array().into_iter().flatten().filter_map(|x| x.as_u64()));
        for n in hub_nums { if n as usize >= hubs { msgs.push(format!("hub {}: the item has {} hub{}.", n, hubs, if hubs == 1 { "" } else { "s" })); } }
        // the other rows that place one of this row's parts, each said once with the parts the two share
        let mut others: Vec<(usize, Vec<String>)> = vec![];
        for p in &placements[k] {
            for &o in by_part.get(p.as_str()).into_iter().flatten().filter(|&&o| o != k) {
                match others.iter_mut().find(|x| x.0 == o) { Some(x) => { if !x.1.contains(p) { x.1.push(p.clone()); } } None => others.push((o, vec![p.clone()])) }
            }
        }
        others.sort_by_key(|x| x.0);
        for (o, ps) in others { let (ot, _, orow) = rows[o]; msgs.push(format!("{} also placed by {}: {}.", ps.join(", "), rs["tables"][ot]["title"].as_str().unwrap_or(ot), row_label(ot, orow))); }
        match *t {
            "cylinder" => {
                let four: Vec<&str> = ["base", "end", "barrel", "shaft"].iter().filter_map(|key| row[*key].as_str()).filter(|s| !s.is_empty()).collect();
                let mut u = four.clone(); u.sort(); u.dedup();
                if u.len() != four.len() { msgs.push("A cylinder names four different parts: base, end, barrel and shaft.".into()); }
                if let Some(a) = row["pin_axis"].as_array() { let l: f64 = a.iter().filter_map(|x| x.as_f64()).map(|x| x * x).sum::<f64>().sqrt(); if (l - 1.0).abs() > 0.01 { msgs.push(format!("pin_axis must be a unit axis (its length is {:.3}).", l)); } }
            }
            "telescope" => { if row["from"].is_u64() && row["from"] == row["to"] { msgs.push("from and to must be two different frames.".into()); } }
            "road_wheel" => { if row["wheel"].is_null() && row["wheels"].is_null() { msgs.push("Pick its hub (or two hubs for a drum).".into()); } }
            _ => {}
        }
        if !msgs.is_empty() { out.insert((t.to_string(), *i), msgs); }
    }
    out
}

/// What is wrong with one rig row (see `all_problems`).
pub fn row_problems(doc: &Value, table: &str, i: usize, parts: &[String], frames: usize, hubs: usize) -> Vec<String> {
    all_problems(doc, parts, frames, hubs).remove(&(table.to_string(), i)).unwrap_or_default()
}

impl App {
    /// A `[[cylinder]]`'s two figures that are hard to type: the barrel's length (measured off the model: the barrel part's length along its own +z) and the
    /// pins' axis (one of the base part's own axes). True when the row changed.
    fn cylinder_helpers(&mut self, ui: &mut egui::Ui, row: &mut Value) -> bool {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            let barrel = row["barrel"].as_str().unwrap_or("").to_string();
            // a .blend part has no turn yet: its barrel is measured along the line the row lays it on, from the base to the end
            let proj = self.project();
            let at = |k: &str| { let n = rigrams::object_of(proj, row[k].as_str().unwrap_or("")); self.scene.objects.iter().find(|o| o.name == n).map(|o| o.origin) };
            let way = if proj["source"]["kind"] == "blend" { at("base").zip(at("end")).map(|(p, q)| [q[0] - p[0], q[1] - p[1], q[2] - p[2]]) } else { None };
            let len = barrel_length(&self.scene.objects, &rigrams::object_of(proj, &barrel), way);
            let b = ui.add_enabled(len.is_some(), egui::Button::new(match len { Some(l) => format!("Barrel length from the model ({:.3} m)", l), None => "Barrel length from the model".into() }).small())
                .on_hover_text("The barrel part's length along its own +z, the way it is laid").on_disabled_hover_text("Pick the barrel part first");
            if b.clicked() { if let Some(l) = len { row["barrel_length_m"] = json!((l as f64 * 1000.0).round() / 1000.0); changed = true; } }
            ui.label(RichText::new("Pins turn about the base's").size(11.0).color(DIM));
            for (lbl, v) in [("x", [1, 0, 0]), ("y", [0, 1, 0]), ("z", [0, 0, 1])] {
                let on = row["pin_axis"] == json!(v) || row["pin_axis"] == json!([v[0] as f64, v[1] as f64, v[2] as f64]);
                if ui.selectable_label(on, lbl).on_hover_text(format!("pin_axis = [{}, {}, {}]", v[0], v[1], v[2])).clicked() && !on { row["pin_axis"] = json!(v); changed = true; }
            }
        });
        changed
    }
}

#[cfg(test)]
mod problem_tests {
    use super::*;
    #[test] fn a_rows_problems_are_said_in_words() {
        let parts: Vec<String> = ["a", "b", "c", "d", "w"].iter().map(|s| s.to_string()).collect();
        let doc = json!({"cylinder": [{"base": "a", "end": "b", "barrel": "c", "shaft": "c", "barrel_length_m": 1.0, "pin_axis": [1, 1, 0]}],
            "posed": [{"part": "w", "frame": 3}], "road_wheel": [{"part": "w"}]});
        let cyl = row_problems(&doc, "cylinder", 0, &parts, 1, 2);
        assert!(cyl.iter().any(|m| m.contains("four different")), "{:?}", cyl);
        assert!(cyl.iter().any(|m| m.contains("unit axis")), "{:?}", cyl);
        let posed = row_problems(&doc, "posed", 0, &parts, 1, 2);
        assert!(posed.iter().any(|m| m.contains("hands 1 frame")), "{:?}", posed);
        assert!(posed.iter().any(|m| m.contains("also placed by Road wheels")), "{:?}", posed);
        assert!(row_problems(&doc, "road_wheel", 0, &parts, 1, 2).iter().any(|m| m.contains("Pick its hub")));
        let ok = json!({"pinned_ram": [{"barrel": "a", "rod": "b", "across": "x"}]});
        assert!(row_problems(&ok, "pinned_ram", 0, &parts, 0, 0).is_empty());
    }
}

/// How far a barrel reaches from its pin along its own +z, measured off the model: the barrel part and every part hanging under it (a barrel node often
/// holds no triangles itself), each mesh's box corners taken along the barrel's way from its origin. None when nothing there has geometry.
pub fn barrel_length(objs: &[super::viewport::Obj], barrel: &str, way: Option<[f32; 3]>) -> Option<f32> {
    let b = objs.iter().find(|o| o.name == barrel)?;
    let way = { let a = way.unwrap_or(b.aim); let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt(); if l < 1e-6 { return None; } [a[0] / l, a[1] / l, a[2] / l] };
    let under = |o: &super::viewport::Obj| { let mut p = Some(o.name.clone()); let mut n = 0; while let Some(x) = p { if x == barrel { return true; } p = objs.iter().find(|q| q.name == x).and_then(|q| q.parent.clone()); n += 1; if n > 64 { break; } } false };
    let mut best: Option<f32> = None;
    for o in objs.iter().filter(|o| o.count > 0 && under(o)) {
        for k in 0..8 {
            let c = [o.bbox[k & 1][0], o.bbox[(k >> 1) & 1][1], o.bbox[(k >> 2) & 1][2]];
            let d = (c[0] - b.origin[0]) * way[0] + (c[1] - b.origin[1]) * way[1] + (c[2] - b.origin[2]) * way[2];
            if d.is_finite() { best = Some(best.map_or(d, |x: f32| x.max(d))); }
        }
    }
    best.filter(|l| *l > 1e-3 && *l < 20.0)
}

/// The keys of a belt loop's own table as the Rig panel edits them (the README's): the rest a file has (the game crusher's `length`, `segments`, …) are kept.
fn loop_spec() -> Value {
    json!({"fields": [
        {"key": "width", "type": "num", "min": 0.01, "max": 5, "unit": "m", "req": true, "help": "the belt's width"},
        {"key": "points", "type": "any", "req": true, "help": "the loop's mid-line as [z, y, 0] points the way the belt runs, its top run toward the head (Loop round the supports works them out)"},
        {"key": "axis_x", "type": "vec3", "min": -1, "max": 1, "help": "the loop frame's x in the model's frame (default the model's own)"},
        {"key": "axis_y", "type": "vec3", "min": -1, "max": 1, "help": "the loop frame's y in the model's frame"},
        {"key": "axis_z", "type": "vec3", "min": -1, "max": 1, "help": "the loop frame's z in the model's frame"}]})
}

/// The rig's belt loops by name, in the file's order.
pub fn loop_names(doc: &Value) -> Vec<String> { doc["loop"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default() }

/// Whether a key of the rig file belongs to one of its belt loops (`loop`, `<name>_segment`, `_support`, `_pulley`).
pub fn is_loop_key(doc: &Value, k: &str) -> bool { k == "loop" || loop_names(doc).iter().any(|n| [format!("{}_segment", n), format!("{}_support", n), format!("{}_pulley", n)].iter().any(|x| x == k)) }

const SUPPORT_KINDS: [&str; 5] = ["plain", "idler", "return", "bend", "drive"];

impl App {
    /// A belt loop in the Rig panel's inspector: its problems, its own keys, the points worked out from its supports, and its supports, pulleys and
    /// segments. Returns the new rig when anything changed (and whether the loop is gone).
    fn rig_loop(&mut self, ui: &mut egui::Ui, doc: &Value, name: &str, parts: &[String]) -> Option<(Value, bool)> {
        let mut d2 = doc.clone();
        let mut gone = false;
        let mut show = false;
        let (seg_k, sup_k, pul_k) = (format!("{}_segment", name), format!("{}_support", name), format!("{}_pulley", name));
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("Belt loop: {}", name)).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button("Remove").on_hover_text("Remove the loop and its segments, supports and pulleys").clicked() { gone = true; }
                if ui.small_button("Show").on_hover_text("Select its segments and pulleys in the view").clicked() { show = true; }
            });
        });
        ui.label(RichText::new(format!("A conveyor\x27s loop: an item\x27s [[belt]] names it (loop = \"{}\"). Its points, supports and pulleys are in the loop\x27s frame, [z, y] along and up.", name)).size(11.0).color(DIM));
        let have: HashSet<&str> = parts.iter().map(|s| s.as_str()).collect();
        for m in crate::beltloop::problems(doc, name, &|p| have.contains(p)) { ui.label(RichText::new(m).size(11.0).color(ERR)); }
        ui.add_space(4.0);

        // its own table
        let schema = json!({"tables": {}});
        let refs = forms::Refs::new(&d2, &schema, parts.to_vec());
        let prof = self.schema["branches"]["staging"].clone();
        let br = forms::Branch { profile: &prof };
        ui.ctx().data_mut(|d| d.insert_temp(forms::root_id(), "rig".to_string()));
        let spec = loop_spec();
        let mut changed = forms::fields(ui, &spec, &mut d2["loop"][name], &refs, &br, "loop", &format!("rigloop{}", name), &format!("loop/{}", name));
        ui.ctx().data_mut(|d| d.remove_temp::<String>(forms::root_id()));

        // the supports, and the points worked out from them
        let supports: Vec<(f32, f32, f32, String)> = d2[sup_k.as_str()].as_array().into_iter().flatten().map(|s| (s["z"].as_f64().unwrap_or(0.0) as f32, s["y"].as_f64().unwrap_or(0.0) as f32, s["r"].as_f64().unwrap_or(0.1) as f32, s["kind"].as_str().unwrap_or("plain").to_string())).collect();
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let can = supports.iter().any(|s| s.3 == "drive") && supports.iter().any(|s| s.3 == "plain");
            if ui.add_enabled(can, egui::Button::new("Loop round the supports")).on_hover_text("Work the points out from the supports: the belt over the idlers to the head (drive), round it, back over the return rollers and round the tail (plain); a bend presses it from its own side").on_disabled_hover_text("Needs a drive support (the head pulley) and a plain one (the tail)").clicked() {
                let pts = crate::beltloop::points_round_supports(&supports);
                d2["loop"][name]["points"] = json!(pts.iter().map(|p| json!([p[0], p[1], 0])).collect::<Vec<_>>());
                changed = true;
                self.say(format!("{} points round {} supports.", pts.len(), supports.len()), false);
            }
            ui.label(RichText::new(format!("{} points", d2["loop"][name]["points"].as_array().map_or(0, |a| a.len()))).size(11.0).color(DIM));
        });
        ui.add_space(4.0);
        ui.label(RichText::new("Supports (rollers): z, y, radius to the belt's mid-line, kind").size(11.0).strong());
        let mut rows: Vec<Value> = d2[sup_k.as_str()].as_array().cloned().unwrap_or_default();
        let mut rm: Option<usize> = None;
        egui::Grid::new(("rigloop-sup", name)).num_columns(5).spacing([6.0, 3.0]).show(ui, |ui| {
            for (i, s) in rows.iter_mut().enumerate() {
                for k in ["z", "y", "r"] {
                    let mut v = s[k].as_f64().unwrap_or(0.0);
                    if ui.add(egui::DragValue::new(&mut v).speed(0.005).max_decimals(4).range(if k == "r" { 0.001..=5.0 } else { -50.0..=50.0 })).changed() { s[k] = json!(v); changed = true; }
                }
                let cur = s["kind"].as_str().unwrap_or("plain").to_string();
                egui::ComboBox::from_id_salt(("rigloop-kind", name, i)).selected_text(&cur).width(70.0).show_ui(ui, |ui| { for k in SUPPORT_KINDS { if ui.selectable_label(cur == k, k).clicked() && cur != k { s["kind"] = json!(k); changed = true; } } });
                if ui.small_button("Remove").clicked() { rm = Some(i); }
                ui.end_row();
            }
        });
        if let Some(i) = rm { rows.remove(i); changed = true; }
        if ui.small_button("+ Support").clicked() { let last = rows.last().cloned().unwrap_or(json!({"z": 0.0, "y": 0.5, "r": 0.1, "kind": "plain"})); let mut r = last; r["z"] = json!(r["z"].as_f64().unwrap_or(0.0) + 0.5); rows.push(r); changed = true; }
        d2[sup_k.as_str()] = json!(rows);

        // the pulleys the belt turns
        ui.add_space(6.0);
        ui.label(RichText::new("Pulleys (parts the belt turns)").size(11.0).strong());
        let mut prow: Vec<Value> = d2[pul_k.as_str()].as_array().cloned().unwrap_or_default();
        let mut prm: Option<usize> = None;
        egui::Grid::new(("rigloop-pul", name)).num_columns(3).spacing([6.0, 3.0]).show(ui, |ui| {
            for (i, p) in prow.iter_mut().enumerate() {
                let cur = p["node"].as_str().unwrap_or("").to_string();
                egui::ComboBox::from_id_salt(("rigloop-pnode", name, i)).selected_text(if cur.is_empty() { "pick a part" } else { cur.as_str() }).width(180.0).height(300.0).show_ui(ui, |ui| { for n in parts { if ui.selectable_label(*n == cur, n).clicked() { p["node"] = json!(n); changed = true; } } });
                let mut r = p["radius_m"].as_f64().unwrap_or(0.1);
                if ui.add(egui::DragValue::new(&mut r).speed(0.002).range(0.001..=5.0).suffix(" m")).changed() { p["radius_m"] = json!(r); changed = true; }
                if ui.small_button("Remove").clicked() { prm = Some(i); }
                ui.end_row();
            }
        });
        if let Some(i) = prm { prow.remove(i); changed = true; }
        if ui.small_button("+ Pulley").clicked() { prow.push(json!({"node": "", "radius_m": 0.17})); changed = true; }
        d2[pul_k.as_str()] = json!(prow);

        // the segments the belt poses round the loop
        ui.add_space(6.0);
        let mut segs: Vec<Value> = d2[seg_k.as_str()].as_array().cloned().unwrap_or_default();
        ui.label(RichText::new(format!("Segments: {} (parts posed round the loop, each with its place from 0)", segs.len())).size(11.0).strong());
        let sel: Vec<String> = self.selection().iter().filter_map(|&i| self.scene.objects.get(i).map(|o| o.name.clone())).collect();
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(!sel.is_empty(), egui::Button::new(format!("Add the {} selected parts", sel.len())).small()).on_hover_text("Each selected part becomes a segment, in the order of their names (seg_2 before seg_10), placed after the ones there").on_disabled_hover_text("Select the segment parts in the view first").clicked() {
                let mut names: Vec<String> = sel.iter().filter(|n| !segs.iter().any(|s| s["node"].as_str() == Some(n.as_str()))).cloned().collect();
                names.sort_by(|a, b| natural(a).cmp(&natural(b)));
                let start = segs.len();
                for (k, n) in names.into_iter().enumerate() { segs.push(json!({"node": n, "index": start + k})); }
                changed = true;
            }
            if ui.add_enabled(!segs.is_empty(), egui::Button::new("Number them in order").small()).on_hover_text("Each segment's index its place in the list, from 0").clicked() { for (k, s) in segs.iter_mut().enumerate() { s["index"] = json!(k); } changed = true; }
            if ui.add_enabled(!segs.is_empty(), egui::Button::new("Remove all").small()).clicked() { segs.clear(); changed = true; }
        });
        if !segs.is_empty() {
            egui::CollapsingHeader::new(RichText::new("The segments").size(11.0)).id_salt(("rigloop-segs", name)).default_open(false).show(ui, |ui| {
                let mut srm = None;
                egui::Grid::new(("rigloop-seg", name)).num_columns(3).spacing([6.0, 2.0]).show(ui, |ui| {
                    for (i, s) in segs.iter_mut().enumerate() {
                        ui.label(RichText::new(s["node"].as_str().unwrap_or("?")).size(11.0));
                        let mut ix = s["index"].as_u64().unwrap_or(0);
                        if ui.add(egui::DragValue::new(&mut ix).range(0..=511)).changed() { s["index"] = json!(ix); changed = true; }
                        if ui.small_button("Remove").clicked() { srm = Some(i); }
                        ui.end_row();
                    }
                });
                if let Some(i) = srm { segs.remove(i); changed = true; }
            });
        }
        d2[seg_k.as_str()] = json!(segs);

        if show {
            let mut names: Vec<String> = d2[seg_k.as_str()].as_array().into_iter().flatten().filter_map(|s| s["node"].as_str().map(String::from)).collect();
            names.extend(d2[pul_k.as_str()].as_array().into_iter().flatten().filter_map(|s| s["node"].as_str().map(String::from)));
            let pick: Vec<usize> = names.iter().filter_map(|n| self.scene.objects.iter().position(|o| &o.name == n)).collect();
            if pick.is_empty() { self.say("The loop names no part of the model yet.", true); } else { self.msel = pick.iter().copied().collect(); self.sel = pick.first().copied(); self.prop_row = None; }
        }
        if gone {
            let mut d3 = doc.clone();
            if let Some(o) = d3["loop"].as_object_mut() { o.remove(name); }
            if let Some(o) = d3.as_object_mut() { for k in [&seg_k, &sup_k, &pul_k] { o.remove(k.as_str()); } if o["loop"].as_object().map_or(false, |l| l.is_empty()) { o.remove("loop"); } }
            return Some((d3, true));
        }
        if changed { Some((d2, false)) } else { None }
    }
}

/// A name sorted with its numbers as numbers (seg_2 before seg_10).
fn natural(s: &str) -> Vec<(String, u64)> {
    let mut out = vec![]; let mut text = String::new(); let mut num = String::new();
    for c in s.chars() { if c.is_ascii_digit() { num.push(c); } else { if !num.is_empty() { out.push((std::mem::take(&mut text), num.parse().unwrap_or(0))); num.clear(); } text.push(c); } }
    out.push((text, num.parse().unwrap_or(0)));
    out
}

/// The parts some row of the rig already places (or reads as a pin): a suggestion never names one.
fn used_parts(doc: &Value) -> HashSet<String> {
    let rs = rigrams::rig_schema();
    let mut out = HashSet::new();
    for (t, s) in rs["tables"].as_object().into_iter().flatten() {
        let rows: Vec<&Value> = if s["array"] == true { doc[t.as_str()].as_array().into_iter().flatten().collect() } else { doc.get(t.as_str()).into_iter().collect() };
        for r in rows { out.extend(named_parts(s, r)); }
    }
    out
}

/// Drawn rams the model's part names suggest: a part named for a barrel (`barrel`, `cylinder`, `cyl`) and one named the same with `rod`, `piston` or
/// `shaft` in its place (`lift_barrel_l` and `lift_rod_l`), neither placed by the rig yet. Each a `[[pinned_ram]]` row to add.
pub fn suggest_rams(doc: &Value, parts: &[String]) -> Vec<Value> {
    let used = used_parts(doc);
    let have: HashSet<&str> = parts.iter().map(|s| s.as_str()).collect();
    let mut out = vec![];
    let mut taken: HashSet<String> = HashSet::new();
    for p in parts {
        if used.contains(p) || taken.contains(p) { continue; }
        for b in ["barrel", "cylinder", "cyl"] {
            let Some(at) = p.find(b) else { continue };
            // a whole word: `cyl` must not match inside `cylinder`'s partner search twice
            if b == "cyl" && p[at..].starts_with("cylinder") { continue; }
            let rod = ["rod", "piston", "shaft"].iter().map(|r| format!("{}{}{}", &p[..at], r, &p[at + b.len()..])).find(|r| have.contains(r.as_str()) && !used.contains(r) && !taken.contains(r));
            if let Some(r) = rod {
                out.push(rigrams::new_row(p, &r));
                taken.insert(p.clone()); taken.insert(r);
                break;
            }
        }
    }
    out
}

/// Road wheels the model suggests: for each axle hub no `[[road_wheel]]` row draws yet, the nearest part named for a wheel (`wheel`, `tyre`, `tire`) that
/// the rig does not place, within 0.6 m of the hub (an axle's hubs stand at its `y` and `z`, half its `track` either side: the right one, -x, first).
pub fn suggest_road_wheels(doc: &Value, item: &Value, objs: &[(String, [f32; 3])]) -> Vec<Value> {
    let used = used_parts(doc);
    let drawn: HashSet<u64> = doc["road_wheel"].as_array().into_iter().flatten().flat_map(|r| r["wheel"].as_u64().into_iter().chain(r["wheels"].as_array().into_iter().flatten().filter_map(|x| x.as_u64()))).collect();
    let places = hub_places(item);
    let rows = item["wheel"].as_array().cloned().unwrap_or_default();
    let first = places.len().saturating_sub(rows.len());
    let mut taken: HashSet<String> = HashSet::new();
    let mut done: HashSet<usize> = HashSet::new();
    let mut out = vec![];
    for i in 0..places.len() {
        if drawn.contains(&(i as u64)) || done.contains(&i) { continue; }
        let Some(mut hub) = places[i] else { continue };
        // a drum of two halves (`drum = { beside }`) is one part between its two hubs
        let other = i.checked_sub(first).and_then(|k| rows.get(k)).and_then(|w| w["drum"]["beside"].as_str()).and_then(|b| rows.iter().position(|w| w["name"].as_str() == Some(b))).map(|k| k + first);
        if let Some(q) = other.and_then(|o| places[o]) { hub = [0, 1, 2].map(|c| (hub[c] + q[c]) / 2.0); }
        let wheelish = |n: &str| { let l = n.to_lowercase(); ["wheel", "tyre", "tire", "drum"].iter().any(|w| l.contains(w)) };
        let best = objs.iter().filter(|(n, _)| wheelish(n) && !used.contains(n) && !taken.contains(n))
            .map(|(n, o)| (n, ((o[0] - hub[0]).powi(2) + (o[1] - hub[1]).powi(2) + (o[2] - hub[2]).powi(2)).sqrt()))
            .filter(|(_, d)| *d < 0.6).min_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
        if let Some((n, _)) = best {
            taken.insert(n.clone());
            match other { Some(o) => { done.insert(o); out.push(json!({"part": n, "wheels": [i, o]})); } None => out.push(json!({"part": n, "wheel": i})) }
        }
    }
    out
}

/// The rig with frame `removed` gone from the item's `[model] frames`: every row's frame number past it one less. Returns the new rig and the rows that
/// named the removed frame (left as they were, now naming the next one or none: said so the user can fix them).
pub fn renumber_frames(doc: &Value, removed: u64) -> (Value, Vec<String>) {
    let rs = rigrams::rig_schema();
    let mut d = doc.clone();
    let mut hit = vec![];
    for (t, s) in rs["tables"].as_object().into_iter().flatten() {
        let n = if s["array"] == true { d[t.as_str()].as_array().map_or(0, |a| a.len()) } else { 0 };
        for i in 0..n {
            let label = row_label(t, &d[t.as_str()][i]);
            for k in ["frame", "from", "to"] {
                let Some(f) = d[t.as_str()][i][k].as_u64() else { continue };
                if f == removed { hit.push(format!("{}: {}", s["title"].as_str().unwrap_or(t), label)); }
                else if f > removed { d[t.as_str()][i][k] = json!(f - 1); }
            }
        }
    }
    (d, hit)
}

impl App {
    /// The item's `[model] frames`, edited where the rig needs them: each frame's body and point, a new one on a body or at a part selected in the view,
    /// and Remove (the rig's frame numbers past it follow).
    fn rig_frames(&mut self, ui: &mut egui::Ui, proj: &Value) {
        let frames = proj["item"]["model"]["frames"].as_array().cloned().unwrap_or_default();
        let bodies: Vec<String> = proj["item"]["body"].as_array().into_iter().flatten().filter_map(|b| b["name"].as_str().map(String::from)).collect();
        ui.label(RichText::new(format!("Frames ([model] frames): {}", frames.len())).size(11.0).strong());
        ui.label(RichText::new("A frame is a body (and a point on it, in the item's frame at rest) that rows follow by number: posed parts, axles, beams, telescopes, a ram rolled by a frame.").size(10.5).color(DIM));
        if !proj["item"]["model"].is_object() { ui.label(RichText::new("The item has no [model] yet.").size(11.0).color(WARN)); return; }
        let mut new_frames: Option<Vec<Value>> = None;
        let mut removed: Option<usize> = None;
        let mut fs = frames.clone();
        egui::Grid::new("rig-frames").num_columns(4).spacing([8.0, 4.0]).show(ui, |ui| {
            for (i, f) in fs.iter_mut().enumerate() {
                ui.label(RichText::new(format!("{}", i)).strong());
                if let Some(t) = f["tailgate"].as_str() { ui.label(format!("tailgate {}", t)); ui.label(""); }
                else {
                    let cur = f["body"].as_str().unwrap_or("").to_string();
                    egui::ComboBox::from_id_salt(("rig-frame-body", i)).selected_text(if cur.is_empty() { "pick a body" } else { cur.as_str() }).width(140.0).show_ui(ui, |ui| {
                        for b in &bodies { if ui.selectable_label(*b == cur, b).clicked() && *b != cur { f["body"] = json!(b); new_frames = Some(vec![]); } }
                    });
                    ui.horizontal(|ui| {
                        if f["at"].is_array() {
                            let mut a: Vec<f64> = (0..3).map(|k| f["at"][k].as_f64().unwrap_or(0.0)).collect();
                            let mut ch = false;
                            for k in 0..3 { ch |= ui.add(egui::DragValue::new(&mut a[k]).speed(0.01).max_decimals(3).range(-20.0..=20.0)).changed(); }
                            if ch { f["at"] = json!(a); new_frames = Some(vec![]); }
                            if ui.small_button("No point").on_hover_text("The frame is the body's own").clicked() { if let Some(o) = f.as_object_mut() { o.remove("at"); } new_frames = Some(vec![]); }
                        } else if ui.small_button("Give it a point").clicked() { f["at"] = json!([0.0, 0.0, 0.0]); new_frames = Some(vec![]); }
                    });
                }
                if ui.small_button("Remove").on_hover_text("Rows naming a later frame are renumbered").clicked() { removed = Some(i); }
                ui.end_row();
            }
        });
        if new_frames.is_some() { new_frames = Some(fs.clone()); }
        ui.horizontal_wrapped(|ui| {
            ui.menu_button("+ Frame on a body", |ui| { for b in &bodies { if ui.button(b).clicked() { let mut v = frames.clone(); v.push(json!({"body": b})); new_frames = Some(v); ui.close(); } } });
            let sel = self.selection();
            let one = (sel.len() == 1).then(|| sel[0]);
            let b = ui.add_enabled(one.is_some(), egui::Button::new("+ Frame at the selected part")).on_hover_text("On the body the part rides, at the part's origin").on_disabled_hover_text("Select one part in the view");
            if b.clicked() {
                if let Some(i) = one {
                    let rm = pose::rig_map(proj, &self.state["rig"], &self.scene.objects);
                    let body = pose::bind_of_project(proj, &rm, &self.scene.objects, i).or_else(|| bodies.first().cloned()).unwrap_or_default();
                    let o = self.scene.objects[i].origin;
                    let mut v = frames.clone();
                    v.push(json!({"body": body, "at": [(o[0] as f64 * 1000.0).round() / 1000.0, (o[1] as f64 * 1000.0).round() / 1000.0, (o[2] as f64 * 1000.0).round() / 1000.0]}));
                    new_frames = Some(v);
                }
            }
        });
        if let Some(k) = removed {
            let mut v = frames.clone(); v.remove(k);
            let doc = rigrams::doc(proj, &self.state["rig"]);
            let (d, hit) = renumber_frames(&doc, k as u64);
            let mut p2 = proj.clone();
            p2["item"]["model"]["frames"] = json!(v);
            if d != doc { p2["rigFile"] = d; }
            self.commit(p2);
            if !hit.is_empty() { self.say(format!("Frame {} removed. These named it and need another: {}", k, hit.join("; ")), true); }
            return;
        }
        if let Some(v) = new_frames { let mut p2 = proj.clone(); p2["item"]["model"]["frames"] = json!(v); if p2 != *proj { self.commit(p2); } }
    }
}

#[cfg(test)]
mod frame_tests {
    use super::*;
    #[test] fn removing_a_frame_renumbers_the_rows_after_it() {
        let doc = json!({"posed": [{"part": "a", "frame": 0}, {"part": "b", "frame": 2}], "telescope": [{"parts": ["s1", "s2"], "from": 1, "to": 2, "stage_len": 1.0}]});
        let (d, hit) = renumber_frames(&doc, 1);
        assert_eq!(d["posed"][0]["frame"], 0);
        assert_eq!(d["posed"][1]["frame"], 1);
        assert_eq!(d["telescope"][0]["to"], 1);
        assert_eq!(d["telescope"][0]["from"], 1, "the row that named the removed frame is left, and said");
        assert_eq!(hit.len(), 1);
    }
}

/// Where each wheel hub stands at rest in the item's frame, by hub number: an axle's two at its height and place, half its track either side (the right
/// one, -x, first), a running gear `[[wheel]]` at its `at` (its own, or the row's it is `like`). None for a track pair's stations: the format does not say
/// which way they are counted.
pub fn hub_places(item: &Value) -> Vec<Option<[f32; 3]>> {
    let rows = item["wheel"].as_array().cloned().unwrap_or_default();
    let at = |w: &Value| -> Option<[f32; 3]> { let mut w = w.clone(); for _ in 0..8 { if w["at"].is_array() { break; } w = rows.iter().find(|x| x["name"] == w["like"])?.clone(); } Some([w["at"][0].as_f64()? as f32, w["at"][1].as_f64()? as f32, w["at"][2].as_f64()? as f32]) };
    let hubs = pose::hubs(item);
    let first = hubs.len().saturating_sub(rows.len());
    let mut nth: HashMap<String, usize> = HashMap::new();
    hubs.iter().enumerate().map(|(i, (_, axle))| {
        if let Some(name) = axle {
            let a = item["axle"].as_array()?.iter().find(|x| x["name"].as_str() == Some(name))?;
            let k = nth.entry(name.clone()).or_insert(0); let right = *k == 0; *k += 1;
            let half = a["track"].as_f64()? as f32 / 2.0;
            return Some([if right { -half } else { half }, a["y"].as_f64().unwrap_or(0.0) as f32, a["z"].as_f64().unwrap_or(0.0) as f32]);
        }
        if i >= first { at(&rows[i - first]) } else { None }
    }).collect()
}

/// Where each of the item's `[model] frames` stands at rest: its point, else its body's origin; and the body it rides.
pub fn frame_places(item: &Value) -> Vec<(Option<[f32; 3]>, Option<String>)> {
    let p3 = |v: &Value| Some([v[0].as_f64()? as f32, v[1].as_f64()? as f32, v[2].as_f64()? as f32]);
    item["model"]["frames"].as_array().into_iter().flatten().map(|f| {
        let body = f["body"].as_str().map(String::from);
        let b = item["body"].as_array().into_iter().flatten().find(|b| b["name"].as_str() == body.as_deref()).cloned().unwrap_or(Value::Null);
        (p3(&f["at"]).or_else(|| p3(&b["origin"])).or_else(|| p3(&b["shape"][0]["at"])).or(body.as_ref().map(|_| [0.0; 3])), body)
    }).collect()
}

/// The `across` axis a drawn ram should roll about: the axis of the joint between the two bodies it works (a boom's pin: x), so it keeps its roll through the
/// whole swing. `stands`: the barrel's own y at rest where the model gives it a turn; an axis that would roll the barrel away from how it is modelled is
/// passed over. x when nothing says otherwise.
pub fn guess_roll(item: &Value, bodies: (Option<&str>, Option<&str>), line: [f32; 3], stands: Option<[f32; 3]>) -> &'static str {
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let len = |a: [f32; 3]| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    let axes = [("x", [1.0, 0.0, 0.0]), ("y", [0.0, 1.0, 0.0]), ("z", [0.0, 0.0, 1.0])];
    let joint = if let (Some(a), Some(b)) = bodies {
        item["joint"].as_array().into_iter().flatten().find(|j| { let (p, c) = (j["parent"].as_str(), j["child"].as_str()); (p == Some(a) && c == Some(b)) || (p == Some(b) && c == Some(a)) }).and_then(|j| {
            let v = if j["axis"].is_array() { &j["axis"] } else { &j["axes"][0]["axis"] };
            let v: Vec<f32> = v.as_array()?.iter().filter_map(|x| x.as_f64().map(|x| x as f32)).collect();
            axes.iter().enumerate().find(|(k, _)| v.get(*k).map_or(false, |x| x.abs() > 0.9)).map(|(_, a)| *a)
        })
    } else { None };
    let fits = |ax: [f32; 3]| { let up = cross(line, ax); let l = len(up); l > 0.2 * len(line).max(1e-6) && stands.map_or(true, |s| (up[0] * s[0] + up[1] * s[1] + up[2] * s[2]) / l > 0.8) };
    joint.into_iter().chain(axes).find(|(_, a)| fits(*a)).map_or("x", |(n, _)| n)
}

#[cfg(test)]
mod place_tests {
    use super::*;
    #[test] fn a_steering_rams_roll_is_the_hitchs_axis_where_the_model_allows_it() {
        let item = json!({"joint": [{"name": "hitch", "kind": "articulation", "parent": "rear", "child": "front", "axes": [{"name": "steer", "axis": [0, 1, 0]}]}, {"name": "lift", "kind": "hinge", "parent": "front", "child": "arm", "axis": [1, 0, 0]}]});
        let line = [0.3, 0.0, 0.9];
        assert_eq!(guess_roll(&item, (Some("rear"), Some("front")), line, None), "y");
        assert_eq!(guess_roll(&item, (Some("rear"), Some("front")), line, Some([0.0, 1.0, 0.0])), "x", "modelled standing up: y would lay it on its side");
        assert_eq!(guess_roll(&item, (Some("arm"), Some("front")), [0.0, 0.3, 0.9], None), "x");
        assert_eq!(guess_roll(&item, (None, None), [1.0, 0.0, 0.0], None), "y", "a ram lying along x cannot roll across x");
    }
    #[test] fn hubs_and_frames_have_their_places() {
        let item = json!({"body": [{"name": "a", "origin": [0, 1, 2]}], "model": {"frames": [{"body": "a"}, {"body": "a", "at": [1, 2, 3]}]}, "track_pair": [{"stations": 1}],
            "axle": [{"name": "f", "body": "a", "track": 2.0, "y": 0.5, "z": 1.5}]});
        assert_eq!(hub_places(&item), vec![None, None, Some([-1.0, 0.5, 1.5]), Some([1.0, 0.5, 1.5])]);
        assert_eq!(frame_places(&item).iter().map(|f| f.0).collect::<Vec<_>>(), vec![Some([0.0, 1.0, 2.0]), Some([1.0, 2.0, 3.0])]);
        let gear = json!({"wheel": [{"name": "r", "at": [-1, 1, 0]}, {"name": "l", "like": "r"}]});
        assert_eq!(hub_places(&gear)[1], Some([-1.0, 1.0, 0.0]));
    }
}

/// The view's objects a suggestion may name: not one the item leaves out of its model, nor one hanging under a part the rig already places (the mesh of a
/// placed barrel moves with it). `drawn`: the rig as the view draws it (its names are the view's).
pub fn free_objects(proj: &Value, drawn: &Value, objs: &[super::viewport::Obj]) -> Vec<(String, [f32; 3])> {
    let used = used_parts(drawn);
    let left_out = super::outliner::model_left_out(proj, objs);
    let up: HashMap<&str, Option<&str>> = objs.iter().map(|o| (o.name.as_str(), o.parent.as_deref())).collect();
    let under_placed = |n: &str| { let mut p = up.get(n).copied().flatten(); for _ in 0..64 { match p { Some(x) if used.contains(x) => return true, Some(x) => p = up.get(x).copied().flatten(), None => return false } } false };
    objs.iter().enumerate().filter(|(i, o)| !left_out.contains(i) && proj["assign"][o.name.as_str()]["exclude"] != true && !under_placed(&o.name)).map(|(_, o)| (o.name.clone(), o.origin)).collect()
}
