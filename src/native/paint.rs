//! The Paint tab: the model has no textures. Each material sits in one slot; a slot called `paint` is coloured by a paint area (a colour the
//! player can repaint), every other material keeps a fixed colour. Areas live in `item.model.paint` (name -> [r, g, b]); a material outside an area
//! keeps its own colour in `project.colors`. For a .blend source the project also maps each material to a slot and an area.
use super::theme::*;
use super::ui::*;
use super::viewport::MatInfo;
use eframe::egui::{self, RichText};
use serde_json::{json, Value};

pub fn slot_help(slot: &str) -> &'static str {
    match slot {
        "paint" => "the body colour, repaintable through its area", "trim" => "plastic and trim", "rubber" => "rubber", "steel" => "bare metal", "dark" => "dark parts", "glass" => "glass",
        "lamp" => "lights", "beacon" => "beacon lights", "baked" => "baked", "mirror" => "mirrors (at most 4096 triangles)", _ => "",
    }
}

fn is_blend(project: &Value) -> bool { project["source"]["kind"] == "blend" }

/// The area a material is coloured through: from the project's mapping for a .blend, from the mesh for an opened mod.
pub fn area_of(project: &Value, m: &MatInfo) -> String {
    if is_blend(project) { project["areas"][m.name.as_str()].as_str().unwrap_or("").to_string() } else { m.area.clone() }
}

fn rgb3(v: &Value) -> Option<[f32; 3]> { let a = v.as_array()?; if a.len() != 3 { return None; } Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32, a[2].as_f64()? as f32]) }

/// The colour a material is drawn in: its area's, else its own override, else the one it was exported with.
pub fn eff_color(project: &Value, m: &MatInfo) -> [f32; 3] {
    let area = area_of(project, m);
    if !area.is_empty() { if let Some(c) = rgb3(&project["item"]["model"]["paint"][area.as_str()]) { return c; } }
    rgb3(&project["colors"][m.name.as_str()]).unwrap_or(m.color)
}

fn r3(x: f32) -> f64 { ((x as f64) * 1000.0).round() / 1000.0 }

/// Set a material's colour where it belongs: on its paint area, or as its own override.
pub fn set_color(project: &mut Value, m: &MatInfo, rgb: [f32; 3]) {
    let area = area_of(project, m);
    let v = json!([r3(rgb[0]), r3(rgb[1]), r3(rgb[2])]);
    if !area.is_empty() && project["item"]["model"]["paint"].is_object() { project["item"]["model"]["paint"][area.as_str()] = v; }
    else { if !project["colors"].is_object() { project["colors"] = json!({}); } project["colors"][m.name.as_str()] = v; }
}

/// The paint areas, in the order the file lists them.
pub fn areas(project: &Value) -> Vec<(String, [f32; 3])> {
    project["item"]["model"]["paint"].as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), rgb3(v).unwrap_or([0.6; 3]))).collect()).unwrap_or_default()
}

/// How many materials a paint area colours.
pub fn area_uses(project: &Value, mats: &[MatInfo], area: &str) -> usize { mats.iter().filter(|m| area_of(project, m) == area).count() }

/// A name the game accepts for an area: lower case, letters, digits and underscores, at most 31 characters.
pub fn clean_area_name(s: &str) -> String { s.trim().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).take(31).collect() }

/// Rename an area everywhere it is used (keeping its place in the list). False when the new name is empty or taken.
pub fn rename_area(project: &mut Value, old: &str, new: &str) -> bool {
    let new = clean_area_name(new);
    if new.is_empty() || (new != old && project["item"]["model"]["paint"].get(new.as_str()).is_some()) { return false; }
    let Some(paint) = project["item"]["model"]["paint"].as_object() else { return false };
    let renamed: serde_json::Map<String, Value> = paint.iter().map(|(k, v)| (if k == old { new.clone() } else { k.clone() }, v.clone())).collect();
    project["item"]["model"]["paint"] = Value::Object(renamed);
    if let Some(a) = project["areas"].as_object_mut() { for v in a.values_mut() { if v == old { *v = json!(new); } } }
    true
}

pub fn remove_area(project: &mut Value, area: &str) {
    if let Some(p) = project["item"]["model"]["paint"].as_object_mut() { p.remove(area); }
    if let Some(a) = project["areas"].as_object_mut() { for v in a.values_mut() { if v == area { *v = json!(""); } } }
}

pub fn add_area(project: &mut Value) -> String {
    let mut n = 1;
    while project["item"]["model"]["paint"].get(format!("area{}", n)).is_some() { n += 1; }
    let name = format!("area{}", n);
    if !project["item"]["model"].is_object() { project["item"]["model"] = json!({"file": format!("{}.mesh", project["itemId"].as_str().unwrap_or("vehicle"))}); }
    if !project["item"]["model"]["paint"].is_object() { project["item"]["model"]["paint"] = json!({}); }
    project["item"]["model"]["paint"][name.as_str()] = json!([0.6, 0.6, 0.6]);
    name
}

/// Put a material in a slot; one in `paint` needs an area (made from its name if it has none), one in any other slot leaves its area.
pub fn set_slot(project: &mut Value, m: &MatInfo, slot: &str) {
    if !project["slots"].is_object() { project["slots"] = json!({}); }
    project["slots"][m.name.as_str()] = json!(slot);
    if !project["areas"].is_object() { project["areas"] = json!({}); }
    if slot == "paint" {
        if project["areas"][m.name.as_str()].as_str().unwrap_or("").is_empty() {
            let a = { let c = clean_area_name(&m.name); if c.is_empty() { "paint".to_string() } else { c } };
            project["areas"][m.name.as_str()] = json!(a);
            if !project["item"]["model"].is_object() { project["item"]["model"] = json!({"file": format!("{}.mesh", project["itemId"].as_str().unwrap_or("vehicle"))}); }
            if !project["item"]["model"]["paint"].is_object() { project["item"]["model"]["paint"] = json!({}); }
            if project["item"]["model"]["paint"].get(a.as_str()).is_none() { project["item"]["model"]["paint"][a.as_str()] = json!([r3(m.color[0]), r3(m.color[1]), r3(m.color[2])]); }
        }
    } else { project["areas"][m.name.as_str()] = json!(""); }
}

/// Colour a material through a paint area: it goes in the `paint` slot with that area.
pub fn assign_area(project: &mut Value, m: &MatInfo, area: &str) {
    if !project["slots"].is_object() { project["slots"] = json!({}); }
    if !project["areas"].is_object() { project["areas"] = json!({}); }
    project["slots"][m.name.as_str()] = json!("paint");
    project["areas"][m.name.as_str()] = json!(area);
}

/// Take a material out of its paint area (its slot stays): it keeps its own colour.
pub fn clear_area(project: &mut Value, m: &MatInfo) {
    if !project["areas"].is_object() { project["areas"] = json!({}); }
    project["areas"][m.name.as_str()] = json!("");
    if project["slots"][m.name.as_str()] == "paint" { project["slots"][m.name.as_str()] = json!("trim"); }
}

fn swatch(ui: &mut egui::Ui, rgb: &mut [f32; 3]) -> bool { ui.color_edit_button_rgb(rgb).changed() }

/// The tab. True when the project changed.
pub fn show(ui: &mut egui::Ui, project: &mut Value, mats: &[MatInfo], schema: &Value, picked: &[MatInfo]) -> bool {
    let blend = is_blend(project);
    let mut changed = false;
    let list = areas(project);
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("Paint areas ({} of 32)", list.len())).strong());
        if blend { ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.add(egui::Button::new("+ Add").small()).clicked() { add_area(project); changed = true; } }); }
    });
    ui.label(RichText::new("The game has no textures. Each material goes in one of its slots; a paint area is a colour the player can repaint, and the model's other colours are vertex colours under their slot.").size(10.5).color(DIM));
    ui.add_space(4.0);
    let mut act: Option<(String, u8, String)> = None; // (area, 0 rename 1 remove, new name)
    for (name, col) in &list {
        ui.horizontal(|ui| {
            let mut c = *col;
            if swatch(ui, &mut c) { project["item"]["model"]["paint"][name.as_str()] = json!([r3(c[0]), r3(c[1]), r3(c[2])]); changed = true; }
            if blend {
                let mut t = name.clone();
                let r = ui.add(egui::TextEdit::singleline(&mut t).desired_width(150.0));
                if r.lost_focus() && t != *name { act = Some((name.clone(), 0, t)); }
            } else { ui.label(name); }
            let uses = area_uses(project, mats, name);
            if uses > 0 { ui.label(RichText::new(format!("{} material{}", uses, if uses == 1 { "" } else { "s" })).size(11.0).color(DIM)); }
            if blend && icon_button(ui, Icon::Cross, egui::vec2(20.0, 20.0), BG3, true).on_hover_text("Remove (its materials leave the area)").clicked() { act = Some((name.clone(), 1, String::new())); }
        });
    }
    if let Some((a, kind, new)) = act { if kind == 0 { changed |= rename_area(project, &a, &new); } else { remove_area(project, &a); changed = true; } }
    if list.is_empty() { ui.label(RichText::new("none yet").size(11.0).color(DIM)); }
    // the picked parts' materials: all to one area at once, or none (not paintable)
    if blend && !picked.is_empty() {
        ui.add_space(8.0);
        section_bar(ui, &format!("Picked parts: {} material{}", picked.len(), if picked.len() == 1 { "" } else { "s" }));
        ui.label(RichText::new(picked.iter().map(|m| m.name.as_str()).collect::<Vec<_>>().join(", ")).size(10.5).color(DIM));
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("pickedarea").selected_text("Assign to area…").width(150.0).show_ui(ui, |ui| {
                for (a, _) in &list { if ui.selectable_label(false, a).clicked() { for m in picked { assign_area(project, m, a); } changed = true; } }
            });
            if ui.button("Not paintable").on_hover_text("Take these materials out of every paint area: they keep their own colour").clicked() { for m in picked { clear_area(project, m); } changed = true; }
        });
    }
    ui.add_space(8.0);
    section_bar(ui, if blend { "Materials" } else { "Materials in the mesh" });
    if blend {
        let mode = project["export"]["vertex_colors"].as_str().unwrap_or("fixed").to_string();
        ui.horizontal(|ui| {
            ui.add_sized([142.0, 22.0], egui::Label::new("Vertex colours"));
            egui::ComboBox::from_id_salt("vcmode").selected_text(&mode).show_ui(ui, |ui| {
                for o in ["fixed", "all", "none"] { if ui.selectable_label(mode == o, o).clicked() { if !project["export"].is_object() { project["export"] = json!({}); } project["export"]["vertex_colors"] = json!(o); changed = true; } }
            });
        });
        ui.label(RichText::new("fixed: every material outside a paint area keeps its Blender colour as vertex colour; all: areas too; none: white. How the game combines vertex colour with a paint colour is untested.").size(10.5).color(DIM));
        ui.add_space(4.0);
    }
    let slots: Vec<String> = schema["machineSlots"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
    let area_names: Vec<String> = list.iter().map(|(n, _)| n.clone()).collect();
    for m in mats {
        ui.horizontal(|ui| {
            let mut c = eff_color(project, m);
            if swatch(ui, &mut c) { set_color(project, m, c); changed = true; }
            let (lr, lab) = ui.allocate_exact_size(egui::vec2(180.0, 22.0), egui::Sense::hover());
            ui.painter().with_clip_rect(lr).text(egui::pos2(lr.left(), lr.center().y), egui::Align2::LEFT_CENTER, &m.name, egui::FontId::proportional(12.5), FG);
            lab.on_hover_text(format!("{}\n{}", m.name, slot_help(&m.slot)));
            if blend {
                let slot = project["slots"][m.name.as_str()].as_str().unwrap_or("paint").to_string();
                egui::ComboBox::from_id_salt(("slot", &m.name)).selected_text(&slot).width(92.0).show_ui(ui, |ui| {
                    for s in &slots { if ui.selectable_label(&slot == s, s).on_hover_text(slot_help(s)).clicked() { set_slot(project, m, s); changed = true; } }
                });
                let area = project["areas"][m.name.as_str()].as_str().unwrap_or("").to_string();
                let r = egui::ComboBox::from_id_salt(("area", &m.name)).selected_text(if area.is_empty() { "—" } else { area.as_str() }).width(120.0).show_ui(ui, |ui| {
                    if ui.selectable_label(area.is_empty(), "—").clicked() { if !project["areas"].is_object() { project["areas"] = json!({}); } project["areas"][m.name.as_str()] = json!(""); changed = true; }
                    for a in &area_names { if ui.selectable_label(&area == a, a).clicked() { if !project["areas"].is_object() { project["areas"] = json!({}); } project["areas"][m.name.as_str()] = json!(a); changed = true; } }
                });
                if slot == "paint" && area.is_empty() { ui.painter().rect_stroke(r.response.rect.expand(1.0), 4.0, egui::Stroke::new(1.0, ERR), egui::StrokeKind::Outside); }
            } else {
                ui.label(RichText::new(if m.area.is_empty() { format!("{}: fixed colour", m.slot) } else { format!("{}: area {}", m.slot, m.area) }).size(11.0).color(DIM));
            }
        });
    }
    if mats.is_empty() { ui.label(RichText::new("no materials: open a model first").size(11.0).color(DIM)); }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mat(name: &str, slot: &str, area: &str) -> MatInfo { MatInfo { name: name.into(), slot: slot.into(), area: area.into(), color: [0.2, 0.3, 0.4] } }

    #[test]
    fn a_material_takes_its_areas_colour_else_its_own() {
        let mut p = json!({"item": {"model": {"paint": {"body": [1.0, 0.0, 0.0]}}}, "colors": {"seat": [0.1, 0.1, 0.1]}});
        let (painted, seat, plain) = (mat("paint:body", "paint", "body"), mat("seat", "trim", ""), mat("tyre", "rubber", ""));
        assert_eq!(eff_color(&p, &painted), [1.0, 0.0, 0.0]);
        assert_eq!(eff_color(&p, &seat), [0.1, 0.1, 0.1], "a fixed colour override");
        assert_eq!(eff_color(&p, &plain), [0.2, 0.3, 0.4], "as exported");
        // setting a painted material's colour changes the area (and so every material in it); a fixed one gets its own override
        set_color(&mut p, &painted, [0.0, 1.0, 0.5]);
        assert_eq!(p["item"]["model"]["paint"]["body"], json!([0.0, 1.0, 0.5]));
        set_color(&mut p, &plain, [0.5, 0.5, 0.5]);
        assert_eq!(p["colors"]["tyre"], json!([0.5, 0.5, 0.5]));
        assert_eq!(eff_color(&p, &plain), [0.5, 0.5, 0.5]);
    }

    #[test]
    fn picked_materials_go_to_an_area_or_out_of_every_area() {
        let mut p = json!({"source": {"kind": "blend"}, "item": {"model": {"paint": {"cab": [0.9, 0.9, 0.9]}}}, "areas": {}, "slots": {"Glass": "glass"}});
        let (a, g) = (mat("Body", "paint", ""), mat("Glass", "glass", ""));
        assign_area(&mut p, &a, "cab"); assign_area(&mut p, &g, "cab");
        assert_eq!((p["areas"]["Body"].as_str(), p["slots"]["Glass"].as_str()), (Some("cab"), Some("paint")));
        clear_area(&mut p, &g);
        assert_eq!((p["areas"]["Glass"].as_str(), p["slots"]["Glass"].as_str()), (Some(""), Some("trim")), "out of the area, out of the paint slot");
    }

    #[test]
    fn blend_sources_map_materials_to_areas_through_the_project() {
        let mut p = json!({"source": {"kind": "blend"}, "itemId": "truck", "item": {"model": {"file": "truck.mesh", "paint": {"cab": [0.9, 0.9, 0.9]}}}, "areas": {"Body": "cab", "Tyre": ""}, "slots": {"Body": "paint", "Tyre": "rubber"}});
        let (body, tyre) = (mat("Body", "paint", ""), mat("Tyre", "rubber", ""));
        assert_eq!(area_of(&p, &body), "cab");
        assert_eq!(eff_color(&p, &body), [0.9, 0.9, 0.9]);
        assert_eq!(area_uses(&p, &[body.clone(), tyre.clone()], "cab"), 1);
        // moving a material into paint makes it an area of its own, coloured as it was
        set_slot(&mut p, &tyre, "paint");
        assert_eq!(p["areas"]["Tyre"], "tyre");
        assert_eq!(p["item"]["model"]["paint"]["tyre"], json!([0.2, 0.3, 0.4]));
        // and out of paint it leaves its area
        set_slot(&mut p, &tyre, "rubber");
        assert_eq!(p["areas"]["Tyre"], "");
    }

    #[test]
    fn areas_are_added_renamed_and_removed_with_their_materials() {
        let mut p = json!({"source": {"kind": "blend"}, "item": {"model": {"file": "a.mesh", "paint": {"one": [0, 0, 0], "two": [1, 1, 1]}}}, "areas": {"A": "one", "B": "two", "C": "one"}});
        assert_eq!(add_area(&mut p), "area1");
        assert_eq!(add_area(&mut p), "area2");
        assert!(rename_area(&mut p, "one", "Front Hood!"), "names are cleaned, as the old version did");
        assert_eq!(p["areas"]["A"], "front_hood_");
        assert_eq!(p["areas"]["C"], "front_hood_");
        assert_eq!(areas(&p).iter().map(|a| a.0.as_str()).collect::<Vec<_>>(), vec!["front_hood_", "two", "area1", "area2"], "the list keeps its order");
        assert!(!rename_area(&mut p, "two", "front_hood_"), "a name in use is refused");
        assert!(!rename_area(&mut p, "two", "  "), "so is an empty one");
        remove_area(&mut p, "front_hood_");
        assert_eq!(p["areas"]["A"], "");
        assert!(p["item"]["model"]["paint"].get("front_hood_").is_none());
        assert_eq!(clean_area_name(&"x".repeat(40)).len(), 31);
    }

    /// The tab draws for an opened mod (with a real mesh's materials) and for a .blend-style project, and a scene recolours in place.
    #[test]
    fn the_tab_draws_and_the_scene_recolours() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let Some(ex) = ["../../Ref/official/examples/backhoe", "../../../../../Ref/official/examples/backhoe"].iter().map(|r| dir.join(r)).find(|p| p.join("mod.toml").exists()) else { return };
        let mut st = crate::new_state();
        crate::server::open_initial(&mut st, ex.to_str().unwrap()).unwrap();
        let mut sc = crate::native::viewport::Scene::build(&st.scene, &st.geom, 1);
        assert!(!sc.mats.is_empty(), "the backhoe has materials");
        let schema = crate::server::schema();
        let ctx = egui::Context::default();
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let mut proj = st.project.clone();
        let mats = sc.mats.clone();
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| {
            let _ = show(ui, &mut proj, &mats, &schema, &mats[..1.min(mats.len())]);
            let mut b = proj.clone(); b["source"]["kind"] = json!("blend");
            let _ = show(ui, &mut b, &mats, &schema, &mats[..1.min(mats.len())]);
        });
        out.textures_delta.clear();
        // recolour: every material to white changes the soup; the same colours again change nothing
        let white: Vec<[f32; 3]> = mats.iter().map(|_| [1.0, 1.0, 1.0]).collect();
        let before = sc.soup.clone();
        assert!(sc.recolor(&white));
        assert_ne!(before, sc.soup);
        assert!(!sc.recolor(&white), "nothing to rewrite the second time");
        for t in 0..sc.soup.len() / 27 { let s = t * 27 + 6; if sc.soup[s..s + 3] != [1.0, 1.0, 1.0] { panic!("triangle {} was not recoloured", t); } }
    }
}
