//! The Physics tab's setup panel: the maker's ratings, a payload, the pose, tuned keys and what changes are judged against. None of it touches
//! the item except Tune's Apply, which writes the changed keys in as one undo step; the ratings are kept in the project, not the item.
use super::*;

fn head(ui: &mut egui::Ui, id: &str, title: String, open: bool, add: impl FnOnce(&mut egui::Ui)) {
    egui::CollapsingHeader::new(RichText::new(title).size(12.0).strong()).id_salt(id).default_open(open).show(ui, add);
}

fn note(ui: &mut egui::Ui, s: impl Into<String>) {
    ui.add(egui::Label::new(RichText::new(s.into()).size(10.5).color(DIM)).wrap_mode(egui::TextWrapMode::Wrap));
}

/// What the panel asks of the app: write Tune's keys into the item, or keep changed ratings in the project.
pub(super) struct Out { pub apply: bool, pub save_ratings: Option<Ratings> }

/// The panel.
pub(super) fn panel(ui: &mut egui::Ui, p: &mut Phys, rep: &Report, pose: &mut HashMap<String, f64>, axes: &[pose::PoseAxis]) -> Out {
    ui.spacing_mut().slider_width = 118.0;
    ui.spacing_mut().indent = 10.0;
    let save_ratings = ratings(ui, p, rep);
    ui.add_space(2.0);
    load(ui, p, rep);
    ui.add_space(2.0);
    posing(ui, p, pose, axes);
    ui.add_space(2.0);
    let apply = tune(ui, p);
    ui.add_space(2.0);
    compare(ui, p, rep);
    ui.add_space(8.0);
    Out { apply, save_ratings }
}

/// The maker's figures: typed in tonnes, kept in the project. Fits from them go into Tune (seen at once, written by Apply); the checks show how
/// the item as changed here measures up.
fn ratings(ui: &mut egui::Ui, p: &mut Phys, rep: &Report) -> Option<Ratings> {
    let mut save = None;
    let towed = physics::ratings::towed(&rep.rig);
    let over = p.checks.iter().filter(|c| c.ok == -1).count();
    let unfitted = p.checks.iter().any(|c| c.ok == 0 && c.label.starts_with("Tare"));
    let title = if p.ratings.is_empty() { "Ratings".to_string() } else if over > 0 { format!("Ratings  ({} over)", over) } else if unfitted { "Ratings  (masses to fit)".to_string() } else { "Ratings  (ok)".to_string() };
    head(ui, "ph-s-rate", title, !p.ratings.is_empty(), |ui| {
        note(ui, "The real machine's figures from its maker's sheet, in tonnes. Kept in the project (.dtproj), not the mod: the game has no such keys.");
        egui::Grid::new("ph-rate").num_columns(3).spacing([8.0, 3.0]).show(ui, |ui| {
            for (i, k) in physics::ratings::KEYS.iter().enumerate() {
                if towed && *k == "gcm" { continue; }
                ui.allocate_ui_with_layout(vec2(118.0, 18.0), Layout::left_to_right(Align::Center), |ui| {
                    ui.set_min_width(118.0);
                    ui.add(egui::Label::new(small(Ratings::label(k, towed)).color(if p.ratings.get(k).is_some() { FG } else { DIM })).truncate())
                }).inner.on_hover_text(Ratings::help(k, towed));
                let r = ui.add_sized(vec2(70.0, 20.0), egui::TextEdit::singleline(&mut p.rt_text[i]).hint_text("-"));
                ui.label(small("t").color(DIM));
                if r.changed() {
                    let v = p.rt_text[i].trim().trim_end_matches('t').trim().replace(',', ".").parse::<f64>().ok().map(|t| t * 1000.0);
                    p.ratings.set(k, v);
                }
                if r.lost_focus() { save = Some(p.ratings.clone()); }
                ui.end_row();
            }
        });
        let base = p.tune.clone();
        ui.horizontal_wrapped(|ui| {
            let has_tare = p.ratings.tare.is_some() || p.ratings.tare_front.is_some();
            if ui.add_enabled(has_tare, egui::Button::new(small("Fit the masses")).small()).on_hover_text("The heaviest body's mass for the tare, and its centre of mass along the machine for the tare on the front. Goes into Tune.").clicked() {
                match physics::ratings::fit_mass(&p.item, &p.id, &base, &p.ratings) {
                    Ok(f) => { p.fit_notes = f.notes; p.fit_lines.clear(); p.tune.extend(f.set); }
                    Err(e) => { p.fit_notes = vec![e]; p.fit_lines.clear(); }
                }
            }
            let gross = Ratings::label("gvm", towed);
            if ui.add_enabled(p.ratings.gvm.is_some(), egui::Button::new(small(format!("Load to {}", gross))).small()).on_hover_text(format!("Put the payload that brings it to its {} in the bed", gross)).clicked() {
                match physics::ratings::to_gvm(&p.item, &p.id, &base, &p.ratings, p.density) {
                    Some(l) => { p.load_on = true; p.load_body = l.body; p.load_t = (l.mass / 10.0).round() / 100.0; p.nudge = [0.0; 3]; p.fit_notes.clear(); p.fit_lines.clear(); }
                    None => { p.fit_notes = vec![format!("It already weighs its {} empty: no room for a payload.", gross)]; p.fit_lines.clear(); }
                }
            }
            if ui.add_enabled(p.ratings.gvm.is_some(), egui::Button::new(small(format!("Fit springs for {}", gross))).small()).on_hover_text("One spring set for every axle (the game has one [wheels] table), sized for the axle the payload loads most. Goes into Tune.").clicked() {
                match physics::ratings::springs(&p.item, &p.id, &base, &p.ratings, p.density) {
                    Ok(f) => { p.fit_notes = f.notes; p.fit_lines = f.lines; p.tune.extend(f.set); }
                    Err(e) => { p.fit_notes = vec![e]; p.fit_lines.clear(); }
                }
            }
        });
        for n in &p.fit_notes { note(ui, n.clone()); }
        if !p.fit_lines.is_empty() {
            ui.label(small(format!("Each axle line at {}:", Ratings::label("gvm", towed))).color(DIM));
            for l in &p.fit_lines { note(ui, l.clone()); }
        }
        if !p.checks.is_empty() {
            ui.add_space(4.0);
            ui.label(small(format!("Against the sheet ({}):", p.describe())).color(DIM));
            // narrow: the figure, now against the rating, a word; the note on hover (the figures column has it in full)
            egui::Grid::new("ph-ratings").num_columns(3).spacing([8.0, 2.0]).striped(true).show(ui, |ui| {
                for c in &p.checks {
                    let col = match c.ok { 1 => ACC, -1 => ERR, _ => DIM };
                    let tip = format!("{}: {} against {}{}{}", c.label, c.now, c.rating, if c.note.is_empty() { "" } else { "\n" }, c.note);
                    ui.allocate_ui_with_layout(vec2(104.0, 16.0), Layout::left_to_right(Align::Center), |ui| { ui.set_min_width(104.0); ui.add(egui::Label::new(small(&c.label).color(DIM)).truncate()) }).inner.on_hover_text(&tip);
                    ui.label(small(format!("{} / {}", c.now.trim_end_matches(" t"), c.rating)).color(if c.ok == -1 { ERR } else { FG })).on_hover_text(&tip);
                    let word = match c.ok { 1 => "ok".to_string(), -1 => c.note.split(':').next().unwrap_or("over").replace("over by ", "+").to_string(), _ => if c.label.starts_with("Tare") { "fit".into() } else { "".into() } };
                    ui.label(small(word).color(col)).on_hover_text(&tip);
                    ui.end_row();
                }
            });
        }
        if !p.ratings.is_empty() && ui.small_button("Clear the ratings").clicked() {
            p.ratings = Ratings::default();
            p.rt_text = Default::default();
            p.fit_notes.clear(); p.fit_lines.clear();
            save = Some(p.ratings.clone());
        }
    });
    save
}

fn load(ui: &mut egui::Ui, p: &mut Phys, rep: &Report) {
    let title = if p.load_on && p.load_t > 0.0 { format!("Load  ({:.1} t)", p.load_t) } else { "Load".to_string() };
    head(ui, "ph-s-load", title, true, |ui| {
        let bodies: Vec<String> = p.item["body"].as_array().map(|b| b.iter().filter_map(|x| x["name"].as_str().map(String::from)).collect()).unwrap_or_default();
        if bodies.is_empty() { note(ui, "No bodies to carry a load."); return; }
        ui.checkbox(&mut p.load_on, small("Carry a payload")).on_hover_text("A load riding a body: in its bed when it has one (a [[container]]), filled from the floor up");
        if !p.load_on { note(ui, "Empty, as the item stands. Tick to put a load in the bed and see the loads, tip angles and road limits move."); }
        if p.load_on {
            let bed = p.beds.iter().find(|b| b.body == p.load_body).cloned();
            egui::Grid::new("ph-load").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                ui.label(small("in").color(DIM));
                egui::ComboBox::from_id_salt("ph-load-body").selected_text(small(if bed.is_some() { format!("{} (bed)", p.load_body) } else { p.load_body.clone() })).width(170.0).show_ui(ui, |ui| {
                    for b in &bodies { let bed = p.beds.iter().any(|x| &x.body == b); ui.selectable_value(&mut p.load_body, b.clone(), if bed { format!("{} (bed)", b) } else { b.clone() }); }
                });
                ui.end_row();
                let max = bed.as_ref().map_or(0.0, |b| b.heaped() * p.density * 1.3).max(rep.stance.mass / 1000.0 * 1.5).max(5.0).ceil();
                ui.label(small("mass").color(DIM));
                ui.add(egui::Slider::new(&mut p.load_t, 0.0..=max).max_decimals(2).suffix(" t"));
                ui.end_row();
                if bed.is_some() {
                    ui.label(small("density").color(DIM)).on_hover_text("How heavy a cubic metre is: sets how high a mass fills the bed (loose dirt is about 1.6)");
                    ui.add(egui::DragValue::new(&mut p.density).range(0.3..=3.0).speed(0.01).max_decimals(2).suffix(" t/m³"));
                    ui.end_row();
                }
            });
            if let Some(b) = &bed {
                ui.horizontal(|ui| {
                    for (name, vol) in [("Half", b.level() / 2.0), ("Full", b.level()), ("Heaped", b.heaped())] {
                        if ui.small_button(name).on_hover_text(format!("{:.1} m³ at {:.2} t/m³ = {:.2} t", vol, p.density, vol * p.density)).clicked() { p.load_t = (vol * p.density * 100.0).round() / 100.0; }
                    }
                    if ui.small_button("Empty").clicked() { p.load_t = 0.0; }
                });
                let vol = p.load_t / p.density.max(0.1);
                let pct = if b.level() > 0.0 { 100.0 * vol / b.level() } else { 0.0 };
                note(ui, format!("Bed {:.1} m³ level with the rails, {:.1} m³ heaped to its crown; this load is {:.1} m³, {:.0}% of level{}.", b.level(), b.heaped(), vol, pct, if vol > b.heaped() + 1e-6 { ": more than it holds" } else { "" }));
            } else {
                note(ui, "No bed on this body: the load sits at its centre of mass as a block (move it below).");
            }
            ui.label(small("move its centre").color(DIM));
            egui::Grid::new("ph-nudge").num_columns(2).spacing([8.0, 3.0]).show(ui, |ui| {
                for (k, lab, span) in [(2usize, "forward", 2.0), (1, "up", 1.0), (0, "left", 1.0)] {
                    ui.label(small(lab).color(DIM));
                    ui.add(egui::Slider::new(&mut p.nudge[k], -span..=span).max_decimals(2).suffix(" m"));
                    ui.end_row();
                }
            });
            note(ui, "The game rates its springs on the empty machine at rest, so a load sags them more: the figures show it.");
        }
        if physics::road::applies(&rep.rig) {
            ui.add_space(4.0);
            ui.label(small("Road limits (NHVR)").color(DIM));
            egui::Grid::new("ph-limits").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                ui.label(small("limits").color(DIM));
                egui::ComboBox::from_id_salt("ph-lim").selected_text(small(p.limits.name())).width(170.0).show_ui(ui, |ui| { for l in Limits::ALL { ui.selectable_value(&mut p.limits, l, l.name()); } });
                ui.end_row();
                ui.label(small("drive axles").color(DIM)).on_hover_text("The game has one tyre for every axle: say what the drive axles would run on the road");
                egui::ComboBox::from_id_salt("ph-tyres").selected_text(small(p.tyres.name())).width(170.0).show_ui(ui, |ui| { for t in Tyres::ALL { ui.selectable_value(&mut p.tyres, t, t.name()); } });
                ui.end_row();
            });
            let g = physics::road::groups(rep, p.limits, p.tyres);
            let over: Vec<String> = g.iter().filter_map(|x| x.over_t().filter(|o| *o > 0.005).map(|o| format!("{} {:.1} t", x.kind, o))).collect();
            if over.is_empty() { ui.label(small("Every axle group is within its limit.").color(ACC)); } else { ui.label(small(format!("Over: {}", over.join(", "))).color(ERR)); }
        }
    });
}

fn posing(ui: &mut egui::Ui, p: &mut Phys, pose: &mut HashMap<String, f64>, axes: &[pose::PoseAxis]) {
    let moved = axes.iter().filter(|a| pose.get(&a.key).map_or(false, |v| v.abs() > 1e-9)).count();
    head(ui, "ph-s-pose", if moved > 0 { format!("Pose  ({} moved)", moved) } else { "Pose".into() }, false, |ui| {
        if axes.is_empty() { note(ui, "No joints to pose: the bodies stand as the file has them."); return; }
        ui.checkbox(&mut p.use_pose, small("Work it out posed")).on_hover_text("The bodies stand where their joints put them: a tipped bed, a boom out, a blade up. The load rides its body.");
        egui::Grid::new("ph-pose").num_columns(2).spacing([8.0, 3.0]).show(ui, |ui| {
            for a in axes {
                let mut v = pose.get(&a.key).copied().unwrap_or(0.0);
                ui.label(small(&a.label).color(if v.abs() > 1e-9 { ACC } else { DIM }));
                let r = ui.add(egui::Slider::new(&mut v, a.lo..=a.hi).max_decimals(2).suffix(a.unit));
                if r.changed() { if v.abs() < 1e-9 { pose.remove(&a.key); } else { pose.insert(a.key.clone(), v); } }
                if r.double_clicked() { pose.remove(&a.key); }
                ui.end_row();
            }
        });
        ui.horizontal(|ui| {
            if ui.add_enabled(moved > 0, egui::Button::new(small("Rest pose")).small()).clicked() { for a in axes { pose.remove(&a.key); } }
            note(ui, "The 3D view and the Pose panel move with it.");
        });
    });
}

fn tune(ui: &mut egui::Ui, p: &mut Phys) -> bool {
    let mut apply = false;
    let n = p.tune.len();
    head(ui, "ph-s-tune", if n > 0 { format!("Tune  ({} changed)", n) } else { "Tune".into() }, false, |ui| {
        if p.knobs.is_empty() { note(ui, "Nothing to tune yet: give it bodies and wheels."); return; }
        note(ui, "Drag a key: the figures follow at once and the test runs again when you let go. The item is not changed until you Apply.");
        let mut groups: Vec<&'static str> = vec![];
        for k in &p.knobs { if !groups.contains(&k.group) { groups.push(k.group); } }
        for g in groups {
            let mut ks: Vec<Knob> = p.knobs.iter().filter(|k| k.group == g).cloned().collect();
            let changed = ks.iter().filter(|k| p.tune.contains_key(&k.path)).count();
            let title = if changed > 0 { format!("{}  ({} changed)", g, changed) } else { g.to_string() };
            egui::CollapsingHeader::new(small(title).color(if changed > 0 { ACC } else { FG })).id_salt(("ph-tune", g)).default_open(g == "Springs" || g == "Mass").show(ui, |ui| {
                let rows: Vec<String> = { let mut r: Vec<String> = vec![]; for k in &ks { if let Some(x) = &k.row { if !r.contains(x) { r.push(x.clone()); } } } r };
                if !rows.is_empty() {
                    let cur = p.rows.entry(g).or_insert_with(|| rows[0].clone());
                    if !rows.contains(cur) { *cur = rows[0].clone(); }
                    let label = |r: &String| { let n = ks.iter().filter(|k| k.row.as_ref() == Some(r) && p.tune.contains_key(&k.path)).count(); if n > 0 { format!("{}  ({} changed)", r, n) } else { r.clone() } };
                    egui::ComboBox::from_id_salt(("ph-row", g)).selected_text(small(label(cur))).width(200.0).show_ui(ui, |ui| { for r in &rows { let l = label(r); ui.selectable_value(cur, r.clone(), l); } });
                    let pick = cur.clone();
                    ks.retain(|k| k.row.as_deref() == Some(pick.as_str()));
                }
                ui.spacing_mut().slider_width = 92.0;
                egui::Grid::new(("ph-knobs", g)).num_columns(3).spacing([6.0, 3.0]).show(ui, |ui| {
                    for k in &ks {
                        let was = p.tune.contains_key(&k.path);
                        let v = p.tune.get(&k.path).copied().unwrap_or(k.value);
                        // a fixed label column, cut short with an ellipsis, so a long name never widens the panel; the hover gives it whole
                        ui.allocate_ui_with_layout(vec2(98.0, 18.0), Layout::left_to_right(Align::Center), |ui| {
                            ui.set_min_width(98.0);
                            ui.add(egui::Label::new(small(&k.label).color(if was { ACC } else { DIM })).truncate())
                        }).inner.on_hover_text(format!("{}{}{}\nin the item: {:.*}{}", k.path, if k.help.is_empty() { "" } else { "\n" }, k.help, k.dec, k.value * k.scale, k.unit));
                        let mut shown = v * k.scale;
                        let r = ui.add(egui::Slider::new(&mut shown, k.lo * k.scale..=k.hi * k.scale).logarithmic(k.log).max_decimals(k.dec).suffix(k.unit));
                        if r.changed() {
                            let nv = physics::variant::tidy(k, shown / k.scale);
                            if (nv - k.value).abs() < 1e-12 { p.tune.remove(&k.path); } else { p.tune.insert(k.path.clone(), nv); }
                        }
                        if r.double_clicked() { p.tune.remove(&k.path); }
                        if was { if ui.small_button("x").on_hover_text(format!("Back to {:.*}{}", k.dec, k.value * k.scale, k.unit)).clicked() { p.tune.remove(&k.path); } } else { ui.label(""); }
                        ui.end_row();
                    }
                });
            });
        }
        if !p.tune.is_empty() {
            ui.add_space(4.0);
            ui.label(small(format!("{} key{} changed, not yet in the item:", p.tune.len(), if p.tune.len() == 1 { "" } else { "s" })).color(WARN));
            for (path, v) in &p.tune {
                let k = p.knobs.iter().find(|k| &k.path == path);
                let txt = match k { Some(k) => format!("{}{} {:.*} (was {:.*}){}", k.row.as_ref().map_or(String::new(), |r| format!("{} ", r)), k.label, k.dec, v * k.scale, k.dec, k.value * k.scale, k.unit), None => format!("{} {}", path, v) };
                note(ui, txt);
            }
            ui.horizontal(|ui| {
                if primary(ui, "Apply to the item").on_hover_text("Write these keys into the item: one step, Ctrl+Z takes it back").clicked() { apply = true; }
                if ui.button("Reset all").clicked() { p.tune.clear(); }
            });
        }
    });
    apply
}

fn compare(ui: &mut egui::Ui, p: &mut Phys, rep: &Report) {
    head(ui, "ph-s-cmp", "Compare".into(), false, |ui| {
        note(ui, "Changed figures are listed against:");
        ui.radio_value(&mut p.vs_pin, false, small("the item as it is"));
        ui.add_enabled_ui(p.pin.is_some(), |ui| { ui.radio_value(&mut p.vs_pin, true, small(match &p.pin { Some((_, what)) => format!("the pinned snapshot ({})", what), None => "a pinned snapshot".into() })); });
        ui.horizontal(|ui| {
            if ui.small_button("Pin this").on_hover_text("Keep the figures as they are now to judge later changes against").clicked() {
                p.pin = Some((Arc::new(rep.clone()), p.describe()));
                p.vs_pin = true;
            }
            if p.pin.is_some() && ui.small_button("Unpin").clicked() { p.pin = None; p.vs_pin = false; }
        });
        ui.add_space(4.0);
        ui.checkbox(&mut p.show_ghost, small("Draw the run before behind the charts"));
        ui.checkbox(&mut p.hold_ghost, small("Hold it: new runs don't replace it")).on_hover_text("Keep one run as the yardstick while you try changes");
        ui.checkbox(&mut p.auto, small("Run the test again after a change"));
    });
}
