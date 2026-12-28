//! The outliner: bodies with the joints, shapes and model parts that belong to them, the parts left out of the model, then the machine's other units.
//! Parts can be picked together (Ctrl-click), dragged onto a body or moved from the right-click menu; bodies are made from the selection and deleted.
//! The edits are plain functions on the project document so they can be tested; the screen only gathers what to do.
use super::theme::*;
use super::ui::*;
use super::viewport::{Obj, V3};
use super::{forms, overlays, pose, shapes, App};
use eframe::egui::{self, Align, Color32, Layout, RichText, Sense};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

// ------------------------------------------------------------------------------------------------------------------------------ edits

fn names(v: &Value, key: &str) -> Vec<String> { v[key].as_array().map(|a| a.iter().filter_map(|x| x["name"].as_str().map(String::from)).collect()).unwrap_or_default() }

/// A name that no other row of the list has: `base`, else `base2`, `base3`…
pub fn free_name(base: &str, taken: &[String]) -> String { if taken.iter().any(|t| t == base) { forms::unique(base, taken) } else { base.to_string() } }

/// The model part a `.blend` object belongs to, and whether it is left out.
pub fn assign_of<'a>(proj: &'a Value, name: &str) -> (Option<&'a str>, bool) {
    let a = &proj["assign"][name];
    (a["part"].as_str().filter(|p| !p.is_empty()), a["exclude"] == true || a["part"].as_str().map_or(true, |p| p.is_empty()))
}

/// Make the objects ride a body. A `.blend`'s objects are assigned to the body's model part (made now, hanging from the part of the body's parent, if the body has none yet);
/// a mod's parts are bound to the body by hand (`bodyless` takes the binding off).
pub fn bind_to_body(proj: &mut Value, objs: &[String], body: &str) -> Result<String, String> {
    if objs.is_empty() { return Err("Select some parts first.".into()); }
    if proj["source"]["kind"] == "blend" {
        let bodies = proj["item"]["body"].as_array().cloned().unwrap_or_default();
        let b = bodies.iter().find(|b| b["name"] == body).ok_or("No such body.")?;
        let part = match b["part"].as_str().filter(|p| !p.is_empty()) {
            Some(p) => p.to_string(),
            None => {
                let joint = proj["item"]["joint"].as_array().and_then(|j| j.iter().find(|j| j["child"] == body)).cloned();
                let parent_part = joint.as_ref().and_then(|j| bodies.iter().find(|x| x["name"] == j["parent"])).and_then(|x| x["part"].as_str().map(String::from));
                let taken = names(proj, "parts");
                let nm: String = body.chars().take(31).collect();
                let nm = if taken.contains(&nm) { (2..).map(|n| format!("{}{}", body.chars().take(28).collect::<String>(), n)).find(|c| !taken.contains(c)).unwrap() } else { nm };
                let first = taken.first().cloned();
                let origin = joint.as_ref().map(|j| j["at"].clone()).filter(|a| a.is_array()).unwrap_or(json!([0, 0, 0]));
                if !proj["parts"].is_array() { proj["parts"] = json!([]); }
                proj["parts"].as_array_mut().unwrap().push(json!({"name": nm, "parent": parent_part.or(first), "origin": origin, "keep": false}));
                if let Some(bb) = proj["item"]["body"].as_array_mut().and_then(|a| a.iter_mut().find(|b| b["name"] == body)) { bb["part"] = json!(nm); }
                nm
            }
        };
        if !proj["assign"].is_object() { proj["assign"] = json!({}); }
        for n in objs { proj["assign"][n.as_str()] = json!({"part": part}); }
        Ok(format!("{} object(s) now ride {}.", objs.len(), body))
    } else {
        if !proj["bind"].is_object() { proj["bind"] = json!({}); }
        for n in objs { if body.is_empty() { proj["bind"].as_object_mut().map(|m| m.remove(n)); } else { proj["bind"][n.as_str()] = json!(body); } }
        Ok(if body.is_empty() { format!("{} part(s) back to automatic.", objs.len()) } else { format!("{} part(s) bound to {}.", objs.len(), body) })
    }
}

/// Take objects out of the model (a `.blend`) or off their manual body (a mod).
pub fn leave_out(proj: &mut Value, objs: &[String]) -> String {
    if proj["source"]["kind"] == "blend" {
        if !proj["assign"].is_object() { proj["assign"] = json!({}); }
        for n in objs { proj["assign"][n.as_str()] = json!({"exclude": true}); }
        format!("{} object(s) left out.", objs.len())
    } else { bind_to_body(proj, objs, "").unwrap_or_default() }
}

/// Assign `.blend` objects to a named model part, or leave them out.
pub fn assign_part(proj: &mut Value, objs: &[String], part: Option<&str>) {
    if !proj["assign"].is_object() { proj["assign"] = json!({}); }
    for n in objs { proj["assign"][n.as_str()] = match part { Some(p) => json!({"part": p}), None => json!({"exclude": true}) }; }
}

/// The box holding the objects (item frame).
pub fn union_box(objs: &[Obj], idx: &[usize]) -> Option<[V3; 2]> {
    let mut b: Option<[V3; 2]> = None;
    for &i in idx { if let Some(o) = objs.get(i).filter(|o| o.count > 0) { b = Some(match b { None => o.bbox, Some(c) => [[0, 1, 2].map(|a| c[0][a].min(o.bbox[0][a])), [0, 1, 2].map(|a| c[1][a].max(o.bbox[1][a]))] }); } }
    b
}

fn r3(v: f32) -> f64 { (v as f64 * 1000.0).round() / 1000.0 }

/// Add a body made from the selected parts (or a placeholder box): a box fitted to them, hanging from `parent` by a hinge or slider whose pivot is put at the
/// end of the parts nearest the parent's shapes, then the parts ride the new body. Without a parent it is the root body.
pub fn new_body(proj: &mut Value, objs: &[Obj], sel: &[usize], name: &str, parent: Option<&str>, kind: &str) -> Result<String, String> {
    let taken = names(&proj["item"], "body");
    let name = free_name(name.trim(), &taken);
    let bx = union_box(objs, sel);
    let (c, h) = match bx { Some(b) => ([0, 1, 2].map(|a| (b[0][a] + b[1][a]) / 2.0), [0, 1, 2].map(|a| ((b[1][a] - b[0][a]) / 2.0).max(0.02))), None => ([0.0, 1.0, 0.0], [0.5, 0.25, 1.0]) };
    let shape = json!([{"box": [r3(h[0]), r3(h[1]), r3(h[2])], "at": [r3(c[0]), r3(c[1]), r3(c[2])]}]);
    let mut body = json!({"name": name, "mass": 1000, "shape": shape});
    if proj["source"]["kind"] != "blend" { if let Some(&i) = sel.first() { body["part"] = json!(objs[i].name); } }
    if !proj["item"].is_object() { proj["item"] = json!({}); }
    if !proj["item"]["body"].is_array() { proj["item"]["body"] = json!([]); }
    proj["item"]["body"].as_array_mut().unwrap().push(body);
    if let Some(p) = parent {
        if p.is_empty() || !taken.iter().any(|t| t == p) { return Err("Pick the body it hangs from.".into()); }
        // the pivot: the end of the selection nearest the parent's first shape
        let pc = proj["item"]["body"].as_array().and_then(|a| a.iter().find(|b| b["name"] == p)).and_then(|b| b["shape"][0]["at"].as_array().cloned()).map(|a| [0, 1, 2].map(|i| a[i].as_f64().unwrap_or(0.0) as f32)).unwrap_or([0.0, 1.0, 0.0]);
        let mut at = c;
        if let Some(b) = bx { let axis = (0..3).max_by(|&x, &y| (b[1][x] - b[0][x]).partial_cmp(&(b[1][y] - b[0][y])).unwrap()).unwrap_or(2); at[axis] = if (b[0][axis] - pc[axis]).abs() <= (b[1][axis] - pc[axis]).abs() { b[0][axis] } else { b[1][axis] }; }
        let jn = free_name(&name, &names(&proj["item"], "joint"));
        let mut j = json!({"name": jn, "kind": kind, "parent": p, "child": name, "at": [r3(at[0]), r3(at[1]), r3(at[2])], "axis": if kind == "slider" { [0, 0, 1] } else { [1, 0, 0] }});
        if kind == "hinge" { j["min_deg"] = json!(-45); j["max_deg"] = json!(45); } else { j["min"] = json!(0); j["max"] = json!(1); }
        if !proj["item"]["joint"].is_array() { proj["item"]["joint"] = json!([]); }
        proj["item"]["joint"].as_array_mut().unwrap().push(j);
    }
    if !sel.is_empty() { let list: Vec<String> = sel.iter().filter_map(|&i| objs.get(i).map(|o| o.name.clone())).collect(); bind_to_body(proj, &list, &name)?; }
    Ok(name)
}

/// Delete a body and the joints (and the rams on them) that name it. The root cannot go while others hang from it.
pub fn delete_body(proj: &mut Value, i: usize) -> Result<String, String> {
    let bodies = names(&proj["item"], "body");
    let b = bodies.get(i).cloned().ok_or("No such body.")?;
    if i == 0 && bodies.len() > 1 { return Err("The first body is the root: other bodies hang from it. Delete the others first.".into()); }
    let joints: Vec<String> = proj["item"]["joint"].as_array().into_iter().flatten().filter(|j| j["child"] == b.as_str() || j["parent"] == b.as_str()).filter_map(|j| j["name"].as_str().map(String::from)).collect();
    if let Some(a) = proj["item"]["body"].as_array_mut() { a.remove(i); }
    if proj["item"]["body"].as_array().map_or(false, |a| a.is_empty()) { proj["item"].as_object_mut().map(|o| o.remove("body")); }
    if !joints.is_empty() {
        for t in ["joint", "ram"] {
            if let Some(a) = proj["item"][t].as_array_mut() { a.retain(|r| { let k = if t == "joint" { r["name"].as_str() } else { r["joint"].as_str() }; !k.map_or(false, |k| joints.iter().any(|j| j == k)) }); }
            if proj["item"][t].as_array().map_or(false, |a| a.is_empty()) { proj["item"].as_object_mut().map(|o| o.remove(t)); }
        }
    }
    if let Some(m) = proj["bind"].as_object_mut() { m.retain(|_, v| v != b.as_str()); }
    Ok(if joints.is_empty() { format!("Deleted {}.", b) } else { format!("Deleted {} and its joint{} {}.", b, if joints.len() > 1 { "s" } else { "" }, joints.join(", ")) })
}

// ------------------------------------------------------------------------------------------------------------------------------ the list

enum Row {
    Group { key: &'static str, label: String, n: usize, open: bool },
    Body { i: usize, open: bool, n: usize },
    Joint(usize),
    Shape { body: usize, si: usize },
    Part { obj: usize, depth: usize, body: Option<usize> },
    Left { open: bool, n: usize },
    Unit { table: String, index: usize, name: String },
}

/// The tables whose rows are shown as units (everything but bodies and joints, which have their own rows).
fn unit_rows(item: &Value, schema: &Value) -> Vec<(String, usize, String)> {
    let mut out = vec![];
    let Some(o) = item.as_object() else { return out };
    for (t, v) in o {
        if matches!(t.as_str(), "body" | "joint") || schema["tables"][t.as_str()].is_null() { continue; }
        if let Some(a) = v.as_array() { for (i, r) in a.iter().enumerate() { if let Some(n) = r["name"].as_str().filter(|n| !n.is_empty()) { out.push((t.clone(), i, n.to_string())); } } }
    }
    out
}

/// The parts an item's `[model]` never draws: each `leave_out` entry begins a part's name, each `leave_out_named` entry is a whole name; the part and everything
/// hanging from it goes, except what one of the item's bodies draws (its `part`, and what hangs from that).
pub fn model_left_out(proj: &Value, objs: &[Obj]) -> HashSet<usize> {
    let m = &proj["item"]["model"];
    let strs = |k: &str| -> Vec<String> { m[k].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect() };
    let (pre, whole) = (strs("leave_out"), strs("leave_out_named"));
    if pre.is_empty() && whole.is_empty() { return HashSet::new(); }
    let idx: HashMap<&str, usize> = objs.iter().enumerate().map(|(i, o)| (o.name.as_str(), i)).collect();
    // is part `i` at or below a part that satisfies `root`?
    let below = |i: usize, root: &dyn Fn(&str) -> bool| -> bool {
        let mut cur = Some(i); let mut guard = 0;
        while let Some(c) = cur { if root(&objs[c].name) { return true; } cur = objs[c].parent.as_deref().and_then(|p| idx.get(p).copied()); guard += 1; if guard > 4096 { break; } }
        false
    };
    let drawn: Vec<String> = proj["item"]["body"].as_array().into_iter().flatten().filter_map(|b| b["part"].as_str().map(String::from)).collect();
    let gone = |n: &str| pre.iter().any(|p| n.starts_with(p.as_str())) || whole.iter().any(|w| w == n);
    // only a drawn part that itself sits in a left-out branch is spared (with what hangs from it): a body drawing a part above the root does not spare the whole machine
    let spared: Vec<String> = (0..objs.len()).filter(|&i| drawn.contains(&objs[i].name) && below(i, &gone)).map(|i| objs[i].name.clone()).collect();
    let kept = |n: &str| spared.iter().any(|d| d == n);
    (0..objs.len()).filter(|&i| below(i, &gone) && !below(i, &kept)).collect()
}

/// The Outliner's derived data, kept while the project, the rig and the scene stay as they are.
pub struct OutlCache { gen: u64, rig: Value, proj: std::sync::Arc<Value>, objs: std::sync::Arc<Vec<Obj>>, bind: std::sync::Arc<Vec<Option<usize>>>, gone: std::sync::Arc<HashSet<usize>>, bodies: Vec<String> }

pub struct NewBody { pub name: String, pub parent: String, pub kind: usize, pub from_sel: bool, /// Also make a control and a ram on the first pump, wired to the new joint.
    pub wired: bool }

/// The rest of a moving body: an axis control and a ram that drives `joint` from it (on the first pump when there is one). Returns the control's name.
pub fn wire_ram(proj: &mut Value, joint: &str, kind: &str) -> String {
    let cname = free_name(joint, &names(&proj["item"], "control"));
    let rname = free_name(joint, &names(&proj["item"], "ram"));
    let pump = names(&proj["item"], "pump").into_iter().next();
    let mut ctl = json!({"name": cname, "kind": "axis", "label": joint, "ends": ["down", "up"]});
    if kind == "slider" { ctl["ends"] = json!(["in", "out"]); }
    let mut ram = json!({"name": rname, "joint": joint});
    if kind == "slider" { ram["rate"] = json!(0.3); } else { ram["rate_deg"] = json!(30); }
    let attachment = proj["item"]["hooks"].is_object() || proj["item"]["s_pins"].is_object();
    // an attachment's ram names no pump: the carrier's pump feeds it, and its ask is the control
    if attachment { ram["ask"] = json!(format!("{}.value", cname)); }
    else if let Some(p) = pump { ram["pump"] = json!(p); ram["ask"] = json!(format!("{}.value", cname)); }
    for (t, row) in [("control", ctl), ("ram", ram)] {
        if !proj["item"][t].is_array() { proj["item"][t] = json!([]); }
        proj["item"][t].as_array_mut().unwrap().push(row);
    }
    cname
}

/// Parts on joints to start a new item from, hung from its first body, each with a control and a ram (`wire_ram`): 1 a flap on a hinge, 2 two jaws on hinges
/// that close toward each other (their axes are opposite, as a claw's `[catch]` needs).
pub fn add_starter(proj: &mut Value, starter: usize) {
    let Some(root) = names(&proj["item"], "body").first().cloned() else { return };
    let mut add = |proj: &mut Value, name: &str, at: [f64; 3], axis: [i32; 3], shape_at: [f64; 3], half: [f64; 3], lo: i32, hi: i32| {
        let body = free_name(name, &names(&proj["item"], "body"));
        proj["item"]["body"].as_array_mut().unwrap().push(json!({"name": body, "mass": 100, "shape": [{"box": half, "at": shape_at}]}));
        let jn = free_name(&body, &names(&proj["item"], "joint"));
        if !proj["item"]["joint"].is_array() { proj["item"]["joint"] = json!([]); }
        proj["item"]["joint"].as_array_mut().unwrap().push(json!({"name": jn, "kind": "hinge", "parent": root, "child": body, "at": at, "axis": axis, "min_deg": lo, "max_deg": hi}));
        wire_ram(proj, &jn, "hinge");
    };
    match starter {
        1 => add(proj, "flap", [0.0, 1.0, -0.5], [1, 0, 0], [0.0, 1.0, -0.9], [0.5, 0.04, 0.4], 0, 90),
        2 => {
            add(proj, "jaw_a", [-0.4, 1.0, 0.0], [0, 1, 0], [-0.4, 1.0, 0.4], [0.04, 0.1, 0.4], 0, 60);
            add(proj, "jaw_b", [0.4, 1.0, 0.0], [0, -1, 0], [0.4, 1.0, 0.4], [0.04, 0.1, 0.4], 0, 60);
        }
        _ => {}
    }
}

#[cfg(test)]
mod starter_tests {
    use super::*;
    #[test]
    fn a_claw_starter_has_two_jaws_on_opposite_hinges_with_their_controls_and_rams() {
        let mut p = json!({"item": {"body": [{"name": "hull", "mass": 1000}], "hooks": {"bar": [0, 0.5, 0]}}});
        add_starter(&mut p, 2);
        assert_eq!(names(&p["item"], "body"), ["hull", "jaw_a", "jaw_b"]);
        assert_eq!(p["item"]["joint"][0]["axis"], json!([0, 1, 0])); assert_eq!(p["item"]["joint"][1]["axis"], json!([0, -1, 0]));
        assert_eq!(p["item"]["ram"].as_array().unwrap().len(), 2); assert_eq!(p["item"]["control"].as_array().unwrap().len(), 2);
        assert_eq!(crate::claw::claw_jaws(&json!({"body": p["item"]["body"], "joint": p["item"]["joint"], "catch": {"on": "hull", "jaws": ["jaw_a", "jaw_b"]}})).map(|j| j.len()), Some(2));
        let mut q = json!({"item": {"body": [{"name": "hull", "mass": 1000}]}}); add_starter(&mut q, 1); assert_eq!(names(&q["item"], "body"), ["hull", "flap"]);
        let mut r = json!({"item": {"body": [{"name": "hull"}]}}); add_starter(&mut r, 0); assert_eq!(names(&r["item"], "body"), ["hull"]);
    }
}

enum Act {
    /// Hide or show a body's parts (the list) in the view.
    HideParts(Vec<usize>, bool),
    /// Leave a body's collision shapes undrawn, or draw them again.
    ShapesOff(String),
    Pick { obj: usize, add: bool },
    Body(usize),
    Joint(usize),
    Unit(String, usize),
    Toggle(String),
    Move(Vec<usize>, String),
    LeaveOut(Vec<usize>),
    Similar(usize),
    Hide(Vec<usize>),
    NewBody { parent: Option<String> },
    DeleteBody(usize),
    NewItem(Vec<usize>),
    Shape(usize, usize),
}

impl App {
    /// The picked parts: the main one and the Ctrl-clicked ones.
    pub(super) fn selection(&self) -> Vec<usize> {
        let mut v: Vec<usize> = self.msel.iter().copied().collect();
        if let Some(s) = self.sel { if !v.contains(&s) { v.push(s); } }
        v.sort_unstable();
        v
    }
    pub(super) fn select_only(&mut self, i: Option<usize>) { self.tool_sel = false; self.sel = i; self.shape_sel = None; self.msel.clear(); if let Some(i) = i { self.msel.insert(i); } self.prop_row = None; }
    pub(super) fn select_toggle(&mut self, i: usize) {
        let mut cur = self.selection();
        if let Some(p) = cur.iter().position(|&x| x == i) { cur.remove(p); } else { cur.push(i); }
        self.msel = cur.iter().copied().collect();
        self.sel = if self.msel.contains(&i) { Some(i) } else { cur.last().copied() };
        self.prop_row = None;
    }

    pub(super) fn outliner(&mut self, ui: &mut egui::Ui) {
        // what the list needs of the project and the scene (which body each part rides, which parts the model leaves out) is worked out again only when they change:
        // a model of a thousand parts and hundreds of rig rows made this a frame-time cost
        let fresh = self.outl_cache.as_ref().map_or(false, |c| c.gen == self.scene.generation && c.objs.len() == self.scene.objects.len() && *c.proj == *self.project() && c.rig == self.state["rig"]);
        if !fresh {
            let proj = self.project().clone();
            let objs = self.scene.objects.clone();
            let rm = pose::rig_map(&proj, &self.state["rig"], &objs);
            let bodies = names(&proj["item"], "body");
            let bind: Vec<Option<usize>> = (0..objs.len()).map(|i| pose::bind_of_project(&proj, &rm, &objs, i).and_then(|b| bodies.iter().position(|x| *x == b))).collect();
            let gone = if proj["source"]["kind"] == "blend" || (self.show_tool && super::has_tool_mount(&proj["item"])) { HashSet::new() } else { model_left_out(&proj, &objs) };
            self.outl_cache = Some(OutlCache { gen: self.scene.generation, rig: self.state["rig"].clone(), proj: std::sync::Arc::new(proj), objs: std::sync::Arc::new(objs), bind: std::sync::Arc::new(bind), gone: std::sync::Arc::new(gone), bodies });
        }
        let c = self.outl_cache.as_ref().unwrap();
        let (proj_a, objs_a, bind_a, gone_a, bodies) = (c.proj.clone(), c.objs.clone(), c.bind.clone(), c.gone.clone(), c.bodies.clone());
        let (proj, objs, bind, gone): (&Value, &Vec<Obj>, &Vec<Option<usize>>, &HashSet<usize>) = (&proj_a, &objs_a, &bind_a, &gone_a);
        let f = self.filter.to_lowercase();
        let blend = proj["source"]["kind"] == "blend";
        let sel: HashSet<usize> = self.selection().into_iter().collect();
        let key = format!("{}|{}", proj["itemId"].as_str().unwrap_or(""), proj["source"]["path"].as_str().unwrap_or(""));
        if self.out_init != key { self.out_init = key; self.out_open = bodies.first().map(|b| format!("b:{}", b)).into_iter().collect(); }
        for &i in &sel { if self.out_reveal != Some(i) { } }
        let hide_left = self.state["settings"]["hideLeftOut"] == true;
        let matches = |i: usize| f.is_empty() || objs[i].name.to_lowercase().contains(&f);
        let mut rows: Vec<Row> = vec![];
        let closed_b = self.out_closed.contains("bodies") && f.is_empty();
        rows.push(Row::Group { key: "bodies", label: "Bodies".into(), n: bodies.len(), open: !closed_b });
        let left: Vec<usize> = (0..objs.len()).filter(|&i| bind[i].is_none() && !gone.contains(&i)).collect();
        if !closed_b {
            for (bi, b) in bodies.iter().enumerate() {
                let mine: Vec<usize> = (0..objs.len()).filter(|&i| bind[i] == Some(bi) && !gone.contains(&i)).collect();
                let open = self.out_open.contains(&format!("b:{}", b)) || (!f.is_empty() && mine.iter().any(|&i| matches(i)));
                rows.push(Row::Body { i: bi, open, n: mine.len() });
                if open {
                    for (ji, j) in proj["item"]["joint"].as_array().into_iter().flatten().enumerate() { if j["child"] == b.as_str() { rows.push(Row::Joint(ji)); } }
                    for si in 0..proj["item"]["body"][bi]["shape"].as_array().map_or(0, |a| a.len()) { rows.push(Row::Shape { body: bi, si }); }
                    if proj["item"]["body"][bi]["cut"]["face"].is_object() { rows.push(Row::Shape { body: bi, si: shapes::CUT }); }
                    if shapes::has_load(&proj["item"], bi) { rows.push(Row::Shape { body: bi, si: shapes::LOAD }); }
                    for &i in mine.iter().filter(|&&i| matches(i)) { rows.push(Row::Part { obj: i, depth: 1, body: Some(bi) }); }
                }
            }
            if !left.is_empty() && !hide_left {
                let open = self.out_open.contains("left") || !f.is_empty();
                rows.push(Row::Left { open, n: left.len() });
                if open { for &i in left.iter().filter(|&&i| matches(i)) { rows.push(Row::Part { obj: i, depth: 1, body: None }); } }
            }
        }
        let units = unit_rows(&proj["item"], &self.schema);
        if !units.is_empty() {
            let closed_u = self.out_closed.contains("units") && f.is_empty();
            rows.push(Row::Group { key: "units", label: "Units".into(), n: units.len(), open: !closed_u });
            if !closed_u { for (t, i, n) in units { if f.is_empty() || n.to_lowercase().contains(&f) { rows.push(Row::Unit { table: t, index: i, name: n }); } } }
        }
        let mut acts: Vec<Act> = vec![];
        let hl_row = self.prop_row.clone();
        let rect_h = 22.0;
        let selected_names = |app: &App| app.selection();
        let _ = selected_names;
        // Up / Down walk the rows (parts, bodies, joints, shapes, units) while the pointer is over the list and no text box has focus
        let mut scroll_to: Option<f32> = None;
        let list_rect = ui.available_rect_before_wrap();
        let step: i32 = if self.sim_on || ui.ctx().egui_wants_keyboard_input() || !ui.rect_contains_pointer(list_rect) { 0 } else { ui.input(|i| i.key_pressed(egui::Key::ArrowDown) as i32 - i.key_pressed(egui::Key::ArrowUp) as i32) };
        if step != 0 {
            let cur = rows.iter().position(|r| match r {
                Row::Part { obj, .. } => sel.contains(obj) && self.sel == Some(*obj),
                Row::Body { i, .. } => hl_row.as_ref().map_or(false, |(t, x)| t == "body" && x == i) && self.shape_sel.is_none() && sel.is_empty(),
                Row::Joint(j) => hl_row.as_ref().map_or(false, |(t, x)| t == "joint" && x == j) && sel.is_empty(),
                Row::Shape { body, si } => self.shape_sel == Some((*body, *si)),
                Row::Unit { table, index, .. } => hl_row.as_ref().map_or(false, |(t, x)| t == table && x == index) && sel.is_empty(),
                _ => false });
            let pickable = |r: &Row| matches!(r, Row::Part { .. } | Row::Body { .. } | Row::Joint(_) | Row::Shape { .. } | Row::Unit { .. });
            let mut k = cur.map_or(if step > 0 { -1 } else { rows.len() as i32 }, |c| c as i32);
            loop {
                k += step;
                if k < 0 || k >= rows.len() as i32 { break; }
                if pickable(&rows[k as usize]) {
                    match &rows[k as usize] {
                        Row::Part { obj, .. } => acts.push(Act::Pick { obj: *obj, add: false }),
                        Row::Body { i, .. } => acts.push(Act::Body(*i)),
                        Row::Joint(j) => acts.push(Act::Joint(*j)),
                        Row::Shape { body, si } => acts.push(Act::Shape(*body, *si)),
                        Row::Unit { table, index, .. } => acts.push(Act::Unit(table.clone(), *index)),
                        _ => {}
                    }
                    let vis: (f32, f32) = ui.data(|d| d.get_temp(egui::Id::new("outl-vis"))).unwrap_or((0.0, 0.0));
                    let (top, bot) = (k as f32 * rect_h, (k as f32 + 1.0) * rect_h);
                    if top < vis.0 { scroll_to = Some(top); } else if bot > vis.1 { scroll_to = Some((bot - (vis.1 - vis.0)).max(0.0)); }
                    break;
                }
            }
        }
        let mut sa = egui::ScrollArea::vertical().id_salt("outl").auto_shrink([false, false]);
        if let Some(o) = scroll_to { sa = sa.vertical_scroll_offset(o); }
        sa.show_rows(ui, rect_h, rows.len(), |ui, range| {
            ui.data_mut(|d| d.insert_temp(egui::Id::new("outl-vis"), (range.start as f32 * rect_h, range.end as f32 * rect_h)));
            for ri in range {
                let w = ui.available_width();
                match &rows[ri] {
                    Row::Group { key, label, n, open } => {
                        let (r, resp) = ui.allocate_exact_size(egui::vec2(w, rect_h), Sense::click());
                        ui.painter().rect_filled(r, 0.0, BG2);
                        chevron(ui.painter(), egui::pos2(r.left() + 12.0, r.center().y), *open);
                        ui.painter().text(egui::pos2(r.left() + 24.0, r.center().y), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(11.5), DIM);
                        ui.painter().text(egui::pos2(r.right() - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, n.to_string(), egui::FontId::proportional(11.0), DIM);
                        if resp.clicked() { acts.push(Act::Toggle(format!("g:{}", key))); }
                        if *key == "bodies" { resp.context_menu(|ui| { if ui.button("New body…").clicked() { acts.push(Act::NewBody { parent: None }); ui.close(); } }); }
                    }
                    Row::Body { i, open, n } => {
                        let on = hl_row.as_ref().map_or(false, |(t, x)| t == "body" && x == i) && sel.is_empty();
                        let (r, resp) = ui.allocate_exact_size(egui::vec2(w, rect_h), Sense::click());
                        if on { ui.painter().rect_filled(r, 0.0, BG4); } else if resp.hovered() { ui.painter().rect_filled(r, 0.0, BG3); }
                        let drop_on = resp.dnd_hover_payload::<Vec<usize>>().is_some();
                        if drop_on { ui.painter().rect_stroke(r.shrink(1.0), 2.0, egui::Stroke::new(1.5, ACC), egui::StrokeKind::Inside); }
                        chevron(ui.painter(), egui::pos2(r.left() + 12.0, r.center().y), *open);
                        ui.painter().circle_filled(egui::pos2(r.left() + 30.0, r.center().y), 4.0, hex(overlays::BODY_COLORS[*i % overlays::BODY_COLORS.len()]));
                        ui.painter().text(egui::pos2(r.left() + 42.0, r.center().y), egui::Align2::LEFT_CENTER, &bodies[*i], egui::FontId::proportional(12.5), if on { Color32::WHITE } else { FG });
                        ui.painter().text(egui::pos2(r.right() - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, n.to_string(), egui::FontId::proportional(11.0), DIM);
                        if resp.clicked() { if resp.interact_pointer_pos().map_or(false, |p| p.x < r.left() + 22.0) { acts.push(Act::Toggle(format!("b:{}", bodies[*i]))); } else { acts.push(Act::Body(*i)); } }
                        if resp.double_clicked() { acts.push(Act::Toggle(format!("b:{}", bodies[*i]))); }
                        if let Some(p) = resp.dnd_release_payload::<Vec<usize>>() { acts.push(Act::Move((*p).clone(), bodies[*i].clone())); }
                        let bi = *i;
                        resp.context_menu(|ui| {
                            if ui.button("New child body…").clicked() { acts.push(Act::NewBody { parent: Some(bodies[bi].clone()) }); ui.close(); }
                            if !sel.is_empty() && ui.button(format!("Move {} selected part{} here", sel.len(), if sel.len() == 1 { "" } else { "s" })).clicked() { acts.push(Act::Move(sel.iter().copied().collect(), bodies[bi].clone())); ui.close(); }
                            ui.separator();
                            let off = self.shapes_off.contains(&bodies[bi]);
                            if ui.button(if off { "Show its collision shapes" } else { "Hide its collision shapes" }).clicked() { acts.push(Act::ShapesOff(bodies[bi].clone())); ui.close(); }
                            let mine_parts: Vec<usize> = (0..objs.len()).filter(|&i| bind[i] == Some(bi) && !gone.contains(&i)).collect();
                            let all_hidden = !mine_parts.is_empty() && mine_parts.iter().all(|i| self.scene.hidden.contains(i));
                            if !mine_parts.is_empty() && ui.button(if all_hidden { "Show its parts" } else { "Hide its parts" }).clicked() { acts.push(Act::HideParts(mine_parts, !all_hidden)); ui.close(); }
                            ui.separator();
                            if ui.button("Delete body").clicked() { acts.push(Act::DeleteBody(bi)); ui.close(); }
                        });
                    }
                    Row::Joint(j) => {
                        let on = hl_row.as_ref().map_or(false, |(t, x)| t == "joint" && x == j) && sel.is_empty();
                        let jj = &proj["item"]["joint"][*j];
                        let (r, resp) = ui.allocate_exact_size(egui::vec2(w, rect_h), Sense::click());
                        if on { ui.painter().rect_filled(r, 0.0, BG4); } else if resp.hovered() { ui.painter().rect_filled(r, 0.0, BG3); }
                        ui.painter().text(egui::pos2(r.left() + 40.0, r.center().y), egui::Align2::LEFT_CENTER, format!("{}  ({} from {})", jj["name"].as_str().unwrap_or(""), jj["kind"].as_str().unwrap_or(""), jj["parent"].as_str().unwrap_or("")), egui::FontId::proportional(12.0), DIM);
                        if resp.clicked() { acts.push(Act::Joint(*j)); }
                    }
                    Row::Shape { body, si } => {
                        let shv = shapes::value_of(&proj["item"], *body, *si).unwrap_or(Value::Null);
                        let sh = &shv;
                        let dims = match sh["box"].as_array() { Some(b) => b.iter().map(|v| format!("{:.1}", v.as_f64().unwrap_or(0.0) * 2.0)).collect::<Vec<_>>().join("×"), None => if sh["profile"].is_array() { "profile".into() } else if sh["hopper"].is_object() { "hopper".into() } else { "shape".into() } };
                        let (r, resp) = ui.allocate_exact_size(egui::vec2(w, rect_h), Sense::click());
                        if resp.hovered() { ui.painter().rect_filled(r, 0.0, BG3); }
                        ui.painter().text(egui::pos2(r.left() + 40.0, r.center().y), egui::Align2::LEFT_CENTER, if *si == shapes::CUT { format!("cut face  {}", dims) } else if *si == shapes::LOAD { format!("load box  {}", dims) } else if sh["profile"].is_array() { format!("profile {}  {}", si + 1, dims) } else { format!("box {}  {}", si + 1, dims) }, egui::FontId::proportional(12.0), DIM);
                        if resp.clicked() { acts.push(Act::Shape(*body, *si)); }
                    }
                    Row::Part { obj, depth, body } => {
                        let o = &objs[*obj];
                        let on = sel.contains(obj);
                        let (r, resp) = ui.allocate_exact_size(egui::vec2(w, rect_h), Sense::click_and_drag());
                        if on { ui.painter().rect_filled(r, 0.0, BG4); ui.painter().rect_filled(egui::Rect::from_min_size(r.min, egui::vec2(2.0, r.height())), 0.0, ACC); } else if resp.hovered() { ui.painter().rect_filled(r, 0.0, BG3); }
                        let left_out = body.is_none() && blend;
                        ui.painter().text(egui::pos2(r.left() + 12.0 + *depth as f32 * 16.0, r.center().y), egui::Align2::LEFT_CENTER, &o.name, egui::FontId::proportional(12.5), if on { Color32::WHITE } else if left_out { DIM } else { FG });
                        if resp.clicked() { let add = ui.input(|i| i.modifiers.command || i.modifiers.ctrl); acts.push(Act::Pick { obj: *obj, add }); }
                        let drag: Vec<usize> = if on { sel.iter().copied().collect() } else { vec![*obj] };
                        resp.dnd_set_drag_payload(drag.clone());
                        let which = drag.clone();
                        let oi = *obj;
                        resp.context_menu(|ui| {
                            if !on { acts.push(Act::Pick { obj: oi, add: false }); }
                            for (bi, b) in bodies.iter().enumerate() { let _ = bi; if ui.button(format!("Move to {}", b)).clicked() { acts.push(Act::Move(which.clone(), b.clone())); ui.close(); } }
                            if blend && ui.button("Leave out of the model").clicked() { acts.push(Act::LeaveOut(which.clone())); ui.close(); }
                            ui.separator();
                            if ui.button("Select all with a similar name").clicked() { acts.push(Act::Similar(oi)); ui.close(); }
                            if ui.button("Hide").clicked() { acts.push(Act::Hide(which.clone())); ui.close(); }
                            if ui.button("New body from these parts…").clicked() { acts.push(Act::NewBody { parent: None }); ui.close(); }
                            if ui.button("New item from these parts…").clicked() { acts.push(Act::NewItem(which.clone())); ui.close(); }
                        });
                    }
                    Row::Left { open, n } => {
                        let (r, resp) = ui.allocate_exact_size(egui::vec2(w, rect_h), Sense::click());
                        if resp.hovered() { ui.painter().rect_filled(r, 0.0, BG3); }
                        let drop_on = resp.dnd_hover_payload::<Vec<usize>>().is_some();
                        if drop_on { ui.painter().rect_stroke(r.shrink(1.0), 2.0, egui::Stroke::new(1.5, ACC), egui::StrokeKind::Inside); }
                        chevron(ui.painter(), egui::pos2(r.left() + 12.0, r.center().y), *open);
                        ui.painter().text(egui::pos2(r.left() + 24.0, r.center().y), egui::Align2::LEFT_CENTER, if blend { "Left out of the model" } else { "Other parts" }, egui::FontId::proportional(12.5), DIM);
                        ui.painter().text(egui::pos2(r.right() - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, n.to_string(), egui::FontId::proportional(11.0), DIM);
                        if resp.clicked() { acts.push(Act::Toggle("left".into())); }
                        if let Some(p) = resp.dnd_release_payload::<Vec<usize>>() { acts.push(Act::LeaveOut((*p).clone())); }
                    }
                    Row::Unit { table, index, name } => {
                        let on = hl_row.as_ref().map_or(false, |(t, x)| t == table && x == index) && sel.is_empty();
                        let (r, resp) = ui.allocate_exact_size(egui::vec2(w, rect_h), Sense::click());
                        if on { ui.painter().rect_filled(r, 0.0, BG4); } else if resp.hovered() { ui.painter().rect_filled(r, 0.0, BG3); }
                        ui.painter().text(egui::pos2(r.left() + 12.0, r.center().y), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(12.5), if on { Color32::WHITE } else { FG });
                        ui.painter().text(egui::pos2(r.right() - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, table.replace('_', " "), egui::FontId::proportional(11.0), DIM);
                        if resp.clicked() { acts.push(Act::Unit(table.clone(), *index)); }
                    }
                }
            }
            // an empty strip under the list: right-click for a new body
            let rest = ui.available_height();
            if rest > 10.0 { let (_, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), rest), Sense::click()); resp.context_menu(|ui| { if ui.button("New body…").clicked() { acts.push(Act::NewBody { parent: None }); ui.close(); } }); }
        });
        self.outliner_apply(acts, &objs, &bodies);
        let _ = Layout::top_down(Align::Min);
        let _ = RichText::new("");
    }

    fn outliner_apply(&mut self, acts: Vec<Act>, objs: &[Obj], bodies: &[String]) {
        for a in acts {
            match a {
                Act::Pick { obj, add } => { if add { self.select_toggle(obj); } else { self.select_only(Some(obj)); } }
                Act::Body(i) => { self.sel = None; self.msel.clear(); self.prop_row = Some(("body".into(), i)); self.shape_sel = None; }
                Act::Shape(b, s) => { self.sel = None; self.msel.clear(); self.prop_row = Some(("body".into(), b)); self.shape_sel = Some((b, s)); }
                Act::Joint(i) => { self.sel = None; self.msel.clear(); self.prop_row = Some(("joint".into(), i)); }
                Act::Unit(t, i) => { self.sel = None; self.msel.clear(); self.prop_row = Some((t, i)); }
                Act::Toggle(k) => {
                    if let Some(g) = k.strip_prefix("g:") { if !self.out_closed.remove(g) { self.out_closed.insert(g.to_string()); } }
                    else if !self.out_open.remove(&k) { self.out_open.insert(k); }
                }
                Act::Move(list, body) => {
                    let names: Vec<String> = list.iter().filter_map(|&i| objs.get(i).map(|o| o.name.clone())).collect();
                    let mut p = self.project().clone();
                    match bind_to_body(&mut p, &names, &body) { Ok(m) => { self.commit(p); self.say(m, false); } Err(e) => self.say(e, true) }
                }
                Act::LeaveOut(list) => {
                    let names: Vec<String> = list.iter().filter_map(|&i| objs.get(i).map(|o| o.name.clone())).collect();
                    let mut p = self.project().clone();
                    let m = leave_out(&mut p, &names); self.commit(p); self.say(m, false);
                }
                Act::Similar(i) => {
                    let tok: String = objs[i].name.split(|c: char| c == '_' || c == '.' || c == ' ').next().unwrap_or("").to_lowercase();
                    let all: Vec<usize> = (0..objs.len()).filter(|&k| !tok.is_empty() && objs[k].name.to_lowercase().starts_with(&tok)).collect();
                    self.msel = all.iter().copied().collect(); self.sel = all.first().copied(); self.prop_row = None;
                    self.say(format!("{} parts start with “{}”.", all.len(), tok), false);
                }
                Act::HideParts(list, hide) => { for i in list { if hide { self.scene.hidden.insert(i); } else { self.scene.hidden.remove(&i); } } }
                Act::ShapesOff(b) => { if !self.shapes_off.remove(&b) { self.shapes_off.insert(b); } }
                Act::Hide(list) => { for i in list { self.scene.hidden.insert(i); } self.say("Hidden (View > Show all parts brings them back).", false); }
                Act::NewBody { parent } => {
                    let first = bodies.first().cloned().unwrap_or_default();
                    self.new_body = Some(NewBody { name: "body".into(), parent: parent.unwrap_or(if bodies.is_empty() { String::new() } else { first }), kind: 0, from_sel: !self.selection().is_empty(), wired: false });
                }
                Act::DeleteBody(i) => {
                    let mut p = self.project().clone();
                    match delete_body(&mut p, i) { Ok(m) => { self.prop_row = None; self.commit(p); self.say(m, false); } Err(e) => self.say(e, true) }
                }
                Act::NewItem(list) => { let names: Vec<String> = list.iter().filter_map(|&i| objs.get(i).map(|o| o.name.clone())).collect(); self.begin_new_item(names, false); }
            }
        }
    }

    /// The small dialog behind "New body…".
    pub(super) fn new_body_window(&mut self, ctx: &egui::Context) {
        let Some(mut nb) = self.new_body.take() else { return };
        let bodies = names(&self.project()["item"], "body");
        let sel = self.selection();
        let mut open = true;
        let (mut go, mut cancel) = (false, false);
        egui::Window::new("New body").id(egui::Id::new("newbody")).open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new(if sel.is_empty() { "No parts are selected, so a placeholder box is made. Select the model parts first (click them in the view or the outliner) to have the box and the pivot fitted to them." }
                else { "The selected parts will move with this body: a box is fitted to them and the pivot is put at their end nearest the parent." }).size(11.5).color(DIM));
            ui.add_space(6.0);
            egui::Grid::new("nbgrid").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                ui.label("Name"); ui.add(egui::TextEdit::singleline(&mut nb.name).desired_width(220.0)); ui.end_row();
                if !bodies.is_empty() {
                    ui.label("Hangs from");
                    egui::ComboBox::from_id_salt("nbparent").selected_text(&nb.parent).width(220.0).show_ui(ui, |ui| for b in &bodies { ui.selectable_value(&mut nb.parent, b.clone(), b); });
                    ui.end_row();
                    ui.label("Motion");
                    egui::ComboBox::from_id_salt("nbkind").selected_text(["hinge (swings)", "slider (slides)"][nb.kind]).width(220.0).show_ui(ui, |ui| { ui.selectable_value(&mut nb.kind, 0, "hinge (swings)"); ui.selectable_value(&mut nb.kind, 1, "slider (slides)"); });
                    ui.end_row();
                    ui.label(""); ui.checkbox(&mut nb.wired, "Also add a control and a ram for it"); ui.end_row();
                }
            });
            ui.add_space(8.0);
            button_row(ui, |ui| {
                if primary(ui, if bodies.is_empty() { "Create root body" } else { "Create body" }).clicked() { go = true; }
                if ui.button("Cancel").clicked() { cancel = true; }
            });
        });
        if go {
            let mut p = self.project().clone();
            let objs = self.scene.objects.clone();
            let parent = if bodies.is_empty() { None } else { Some(nb.parent.as_str()) };
            match new_body(&mut p, &objs, &sel, &nb.name, parent, ["hinge", "slider"][nb.kind]) {
                Ok(name) => { if nb.wired && parent.is_some() { let k = ["hinge", "slider"][nb.kind]; let jn = p["item"]["joint"].as_array().and_then(|a| a.iter().rev().find(|j| j["child"] == name.as_str())).and_then(|j| j["name"].as_str()).unwrap_or("").to_string(); if !jn.is_empty() { wire_ram(&mut p, &jn, k); } } let idx = names(&p["item"], "body").iter().position(|b| *b == name).unwrap_or(0); self.commit(p); self.sel = None; self.msel.clear(); self.prop_row = Some(("body".into(), idx)); self.say(format!("Added {}.", name), false); }
                Err(e) => { self.say(e, true); self.new_body = Some(nb); }
            }
            return;
        }
        if open && !cancel { self.new_body = Some(nb); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(name: &str, lo: V3, hi: V3) -> Obj { Obj { name: name.into(), parent: None, first: 0, count: 3, bbox: [lo, hi], origin: lo, aim: [0.0, 0.0, 1.0], len: 1.0, frame: crate::native::viewport::FRAME_ID, turned: false } }

    fn blend() -> Value { json!({"source": {"kind": "blend"}, "parts": [{"name": "root", "parent": null, "origin": [0, 0, 0]}], "assign": {"a": {"part": "root"}, "b": {"exclude": true}}, "item": {"body": [{"name": "hull", "part": "root", "mass": 1}]}}) }

    #[test]
    fn a_blend_object_rides_the_body_through_its_part_and_one_left_out_rides_nothing() {
        let mut p = blend();
        let objs = vec![obj("a", [0.0; 3], [1.0; 3]), obj("b", [0.0; 3], [1.0; 3]), obj("c", [0.0; 3], [1.0; 3])];
        assert_eq!(pose::bind_of_project(&p, &Default::default(), &objs, 0).as_deref(), Some("hull"));
        assert_eq!(pose::bind_of_project(&p, &Default::default(), &objs, 1), None, "left out");
        assert_eq!(pose::bind_of_project(&p, &Default::default(), &objs, 2), None, "never assigned");
        assert_eq!(assign_of(&p, "a"), (Some("root"), false));
        assert_eq!(assign_of(&p, "c"), (None, true));
        // a second body gets its own model part when the first object moves onto it
        p["item"]["body"].as_array_mut().unwrap().push(json!({"name": "arm", "mass": 1}));
        p["item"]["joint"] = json!([{"name": "arm", "kind": "hinge", "parent": "hull", "child": "arm", "at": [0, 2, 0]}]);
        bind_to_body(&mut p, &["c".into(), "a".into()], "arm").unwrap();
        assert_eq!(p["item"]["body"][1]["part"], "arm");
        assert_eq!(p["parts"][1], json!({"name": "arm", "parent": "root", "origin": [0, 2, 0], "keep": false}), "the new part hangs from the parent body's part, at the joint");
        assert_eq!(pose::bind_of_project(&p, &Default::default(), &objs, 0).as_deref(), Some("arm"));
        assert_eq!(pose::bind_of_project(&p, &Default::default(), &objs, 2).as_deref(), Some("arm"));
        leave_out(&mut p, &["a".into()]);
        assert_eq!(pose::bind_of_project(&p, &Default::default(), &objs, 0), None);
    }

    #[test]
    fn a_mods_parts_are_bound_by_hand_and_unbound_again() {
        let mut p = json!({"source": {"kind": "mesh"}, "item": {"body": [{"name": "base", "part": "p0"}, {"name": "arm", "part": "p1"}]}});
        bind_to_body(&mut p, &["bolt".into()], "arm").unwrap();
        assert_eq!(p["bind"]["bolt"], "arm");
        bind_to_body(&mut p, &["bolt".into()], "").unwrap();
        assert!(p["bind"].get("bolt").is_none());
        assert!(bind_to_body(&mut p, &[], "arm").is_err());
    }

    #[test]
    fn a_ram_wired_in_an_attachment_names_no_pump_and_is_asked_by_its_control() {
        let mut p = json!({"item": {"hooks": {"bar": [0, 0.5, 0]}, "pump": [{"name": "pump"}]}});
        let c = wire_ram(&mut p, "curl", "hinge");
        assert!(p["item"]["ram"][0]["pump"].is_null() && p["item"]["ram"][0]["ask"] == format!("{}.value", c).as_str());
        let mut q = json!({"item": {"pump": [{"name": "pump"}]}}); wire_ram(&mut q, "curl", "hinge");
        assert_eq!(q["item"]["ram"][0]["pump"], "pump");
    }
    #[test]
    fn a_new_body_is_fitted_to_the_selection_and_hangs_from_its_parent() {
        let mut p = blend();
        let objs = vec![obj("a", [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]), obj("arm1", [0.0, 1.0, 0.0], [0.5, 1.5, 4.0]), obj("arm2", [0.0, 1.0, 4.0], [0.5, 1.5, 6.0])];
        let name = new_body(&mut p, &objs, &[1, 2], "boom", Some("hull"), "hinge").unwrap();
        assert_eq!(name, "boom");
        let b = &p["item"]["body"][1];
        assert_eq!(b["shape"][0]["box"], json!([0.25, 0.25, 3.0]), "half extents of the two parts together");
        assert_eq!(b["shape"][0]["at"], json!([0.25, 1.25, 3.0]));
        let j = &p["item"]["joint"][0];
        assert_eq!((j["parent"].as_str(), j["child"].as_str(), j["kind"].as_str()), (Some("hull"), Some("boom"), Some("hinge")));
        assert_eq!(j["at"][2], 0.0, "the pivot is at the end nearest the parent's box (z 0)");
        assert_eq!(assign_of(&p, "arm1").0, Some("boom"));
        // a taken name is numbered, and a root body needs no parent
        let n2 = new_body(&mut p, &objs, &[], "boom", Some("hull"), "slider").unwrap();
        assert_eq!(n2, "boom2");
        let mut q = json!({"source": {"kind": "mesh"}, "item": {}});
        assert_eq!(new_body(&mut q, &objs, &[0], "hull", None, "hinge").unwrap(), "hull");
        assert_eq!(q["item"]["body"][0]["part"], "a");
        assert!(new_body(&mut q, &objs, &[], "x", Some("nobody"), "hinge").is_err());
    }

    #[test]
    fn a_moving_body_gets_a_control_and_a_ram_on_the_pump() {
        let mut p = json!({"source": {"kind": "mesh"}, "item": {"body": [{"name": "base"}], "pump": [{"name": "main"}]}});
        new_body(&mut p, &[], &[], "boom", Some("base"), "hinge").unwrap();
        let c = wire_ram(&mut p, "boom", "hinge");
        assert_eq!(c, "boom");
        assert_eq!(p["item"]["control"][0]["kind"], "axis");
        assert_eq!(p["item"]["ram"][0]["joint"], "boom");
        assert_eq!(p["item"]["ram"][0]["pump"], "main");
        assert_eq!(p["item"]["ram"][0]["ask"], "boom.value");
        assert!(p["item"]["ram"][0]["rate_deg"].is_number());
        let c2 = wire_ram(&mut p, "boom", "hinge");
        assert_eq!(c2, "boom2", "a second control gets a free name");
    }

    #[test]
    fn deleting_a_body_takes_its_joint_and_rams_and_keeps_the_root() {
        let mut p = json!({"source": {"kind": "mesh"}, "bind": {"x": "arm", "y": "base"}, "item": {"body": [{"name": "base"}, {"name": "arm"}], "joint": [{"name": "j", "parent": "base", "child": "arm"}], "ram": [{"name": "r", "joint": "j"}, {"name": "s", "joint": "other"}]}});
        assert!(delete_body(&mut p, 0).is_err(), "the root stays while another hangs from it");
        let m = delete_body(&mut p, 1).unwrap();
        assert!(m.contains("joint j"), "{}", m);
        assert!(p["item"].get("joint").is_none());
        assert_eq!(p["item"]["ram"].as_array().unwrap().len(), 1);
        assert!(p["bind"].get("x").is_none() && p["bind"]["y"] == "base");
        delete_body(&mut p, 0).unwrap();
        assert!(p["item"].get("body").is_none());
    }
}

/// A fold arrow: pointing right when closed, down when open.
fn chevron(p: &egui::Painter, c: egui::Pos2, open: bool) {
    let pts = if open { vec![c + egui::vec2(-4.0, -2.0), c + egui::vec2(4.0, -2.0), c + egui::vec2(0.0, 3.0)] } else { vec![c + egui::vec2(-2.0, -4.0), c + egui::vec2(-2.0, 4.0), c + egui::vec2(3.0, 0.0)] };
    p.add(egui::Shape::convex_polygon(pts, DIM, egui::Stroke::NONE));
}

// ------------------------------------------------------------------------------------------------------------------------------ Properties for parts

impl App {
    /// The picked parts: what they are, which body they ride, and (for a .blend) which model part they are in.
    pub(super) fn part_panel(&mut self, ui: &mut egui::Ui) {
        ui.set_max_width(ui.available_width());
        let sel = self.selection();
        let objs = self.scene.objects.clone();
        let proj = self.project().clone();
        let blend = proj["source"]["kind"] == "blend";
        let rm = pose::rig_map(&proj, &self.state["rig"], &objs);
        let bodies = names(&proj["item"], "body");
        let mut acts: Vec<PAct> = vec![];
        if sel.len() == 1 {
            let o = &objs[sel[0]];
            section_label(ui, "Part");
            ui.label(RichText::new(&o.name).strong());
            ui.label(RichText::new(format!("parent: {}", o.parent.as_deref().unwrap_or("none"))).color(DIM));
            if o.count == 0 {
                ui.label(RichText::new(format!("a mark with no shape, at ({:.2}, {:.2}, {:.2})", o.origin[0], o.origin[1], o.origin[2])).color(DIM));
            } else {
                let sz = super::viewport::sub(o.bbox[1], o.bbox[0]);
                ui.label(RichText::new(format!("size  {:.2} × {:.2} × {:.2} m", sz[0], sz[1], sz[2])).color(DIM));
                ui.label(RichText::new(format!("triangles  {}", o.count / 3)).color(DIM));
            }
        } else {
            section_label(ui, &format!("{} parts selected", sel.len()));
            egui::Frame::new().fill(BG).corner_radius(4).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                for &i in sel.iter().take(40) {
                    let b = pose::bind_of_project(&proj, &rm, &objs, i);
                    ui.horizontal(|ui| { ui.label(RichText::new(&objs[i].name).size(11.5)); ui.label(RichText::new(b.as_deref().unwrap_or("left out")).size(11.0).color(DIM)); });
                }
                if sel.len() > 40 { ui.label(RichText::new(format!("{} more", sel.len() - 40)).size(11.0).color(DIM)); }
            });
        }
        if !bodies.is_empty() {
            ui.add_space(8.0);
            section_label(ui, "Ride a body");
            let id = egui::Id::new("ride-pick");
            let mut pick: String = ui.data_mut(|d| d.get_temp::<String>(id)).filter(|p| bodies.contains(p)).unwrap_or_else(|| pose::bind_of_project(&proj, &rm, &objs, sel[0]).unwrap_or_else(|| bodies[0].clone()));
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("ridebody").selected_text(&pick).width(110.0).show_ui(ui, |ui| for b in &bodies { ui.selectable_value(&mut pick, b.clone(), b); });
                if ui.button("Bind selected").on_hover_text("The selected parts move with this body").clicked() { acts.push(PAct::Bind(pick.clone())); }
                if !blend && ui.button("Auto").on_hover_text("Drop the manual binding: back to what the rig file, a body's part or the tree gives").clicked() { acts.push(PAct::Bind(String::new())); }
            });
            ui.data_mut(|d| d.insert_temp(id, pick));
        }
        if blend {
            let parts = names(&proj, "parts");
            ui.add_space(8.0);
            section_label(ui, "Model part");
            let (cur, _) = assign_of(&proj, &objs[sel[0]].name);
            let id = egui::Id::new("part-pick");
            let mut pick: String = ui.data_mut(|d| d.get_temp::<String>(id)).filter(|p| parts.contains(p)).or(cur.map(String::from)).or(parts.first().cloned()).unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("modelpart").selected_text(&pick).width(110.0).show_ui(ui, |ui| for p in &parts { ui.selectable_value(&mut pick, p.clone(), p); });
                if ui.button("Assign to part").clicked() { acts.push(PAct::Part(Some(pick.clone()))); }
                if ui.button("Leave out").clicked() { acts.push(PAct::Part(None)); }
            });
            ui.data_mut(|d| d.insert_temp(id, pick));
        }
        ui.add_space(8.0);
        section_label(ui, "Actions");
        ui.horizontal_wrapped(|ui| {
            if primary(ui, "New body from these parts…").clicked() { acts.push(PAct::NewBody); }
            if ui.button("Frame (F)").clicked() { acts.push(PAct::Frame); }
        });
        for a in acts {
            match a {
                PAct::Bind(b) => { let n: Vec<String> = sel.iter().map(|&i| objs[i].name.clone()).collect(); let mut p = proj.clone(); match bind_to_body(&mut p, &n, &b) { Ok(m) => { self.commit(p); self.say(m, false); } Err(e) => self.say(e, true) } }
                PAct::Part(part) => { let n: Vec<String> = sel.iter().map(|&i| objs[i].name.clone()).collect(); let mut p = proj.clone(); assign_part(&mut p, &n, part.as_deref()); self.commit(p); }
                PAct::NewBody => { let first = bodies.first().cloned().unwrap_or_default(); self.new_body = Some(NewBody { name: "body".into(), parent: first, kind: 0, from_sel: true, wired: false }); }
                PAct::Frame => { if let Some(b) = union_box(&objs, &sel) { self.cam.frame(b, self.view_aspect); } }
            }
        }
    }

    /// Nothing is picked: a count of what the item has, and a way to start a body.
    pub(super) fn overview_panel(&mut self, ui: &mut egui::Ui) {
        let it = self.project()["item"].clone();
        let n = |k: &str| it[k].as_array().map_or(0, |a| a.len());
        section_label(ui, "Overview");
        ui.label(RichText::new("Nothing selected. Pick a body, a joint, a unit or some parts in the outliner (or click them in the view) and edit them here. Paint, joints and rams, drive, controls and extras are the tabs along the bottom; the mod's details and its items are under Mod Info.").size(11.5).color(DIM));
        ui.add_space(6.0);
        ui.label(RichText::new(format!("{} bodies · {} joints · {} rams · {} controls · {} engines", n("body"), n("joint"), n("ram"), n("control"), n("engine"))).size(11.5));
        ui.add_space(6.0);
        // the tool previewed on the machine (View → Tool on the machine), once it is clicked in the view
        if let (true, Some(t)) = (self.tool_sel, &self.tool) {
            let (name, slot) = (t.name.clone(), t.slot);
            ui.add_space(8.0);
            section_label(ui, "Tool on the machine");
            ui.label(RichText::new(format!("{}: another item of this mod, drawn pinned on the machine. It is not part of this item: its rows, checks and files are its own.", name)).size(11.5).color(DIM));
            ui.horizontal(|ui| {
                if ui.button("Open this item").on_hover_text("Switch to the tool's own item to edit it").clicked() { match self.api(crate::server::Method::Post, "/api/item/switch", &json!({"index": slot})) { Ok(st) => self.adopt(st, None), Err(e) => self.say(e, true) } }
                if ui.button("Take it off").on_hover_text("Stop drawing the tool on the machine").clicked() { self.tool_id.clear(); self.tool_sel = false; }
            });
            ui.add_space(6.0);
        }
        if ui.button("New body…").clicked() { let first = names(&it, "body").first().cloned().unwrap_or_default(); self.new_body = Some(NewBody { name: "body".into(), parent: first, kind: 0, from_sel: false, wired: false }); }
    }
}

enum PAct { Bind(String), Part(Option<String>), NewBody, Frame }
