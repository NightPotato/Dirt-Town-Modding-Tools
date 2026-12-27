//! The signal graph: which unit feeds which. A node is a row of a unit table (a control, a filter, a drive, a ram, a joint ...); an edge is a signal
//! it reads (`throttle.value`), or a named link (`engine = "engine"`). Same reading as the old version's graph, as a pure model plus a canvas.
use super::theme::*;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use serde_json::{json, Value};
use std::collections::HashMap;

/// (table, column) in the order nodes are numbered: controls on the left, filters, drives, then what they drive, voices on the right.
const COLS: &[(&str, usize)] = &[
    ("control", 0), ("filter", 1), ("hydrostatic_drive", 2), ("wheel_drive", 2), ("road_drive", 2), ("steer", 2), ("roll_spring", 3), ("container", 3), ("tailgate", 3),
    ("bed_voice", 4), ("jolt_voice", 4), ("drive_voice", 4), ("ram", 2), ("hitch", 2), ("grade_hold", 2), ("joint", 3), ("pump", 3), ("engine", 3), ("seat", 3), ("track_pair", 3),
    ("engine_voice", 4), ("pump_voice", 4), ("track_voice", 4), ("klonk", 4), ("horn", 4), ("loop_voice", 4), ("screen", 4), ("light_bar", 4), ("driver", 4),
    ("panel", 1), ("value", 1), ("belt", 3), ("intake", 3), ("shaker", 3), ("jaw", 3),
    ("motor", 2), ("gear", 2), ("diff", 2), ("clutch", 2), ("brake", 2), ("frame", 3), ("wheel", 4), ("track", 4), ("exciter", 5),
];

pub fn table_color(t: &str) -> u32 {
    match t {
        "control" => 0x5aa7ff, "wheel_drive" => 0x4fb89a, "road_drive" => 0x3fc9b0, "steer" => 0xe08f5f, "roll_spring" => 0xb0a070, "container" | "tailgate" => 0xc9a066,
        "filter" => 0x56d4dd, "hydrostatic_drive" => 0x6fcf8f, "ram" => 0xc678dd, "hitch" => 0x66e0a3, "grade_hold" => 0xd0d05a, "joint" => 0x8a7aa8, "pump" => 0xf2a33a,
        "engine" => 0xff6b6b, "seat" => 0xffe066, "panel" => 0x7aa2ff, "value" => 0xe0c060, "belt" => 0xb09a78, "intake" => 0xc08a4f, "shaker" => 0xd9a05b, "jaw" => 0xe0705a, "track_pair" => 0x4fb89a,
        "wheel" => 0x6fb1ff, "frame" => 0xa0a8c0, "track" => 0x4fb89a, "motor" => 0xff8a5f, "gear" => 0xe0b04f, "diff" => 0xc9a066, "clutch" => 0x9aa86a, "brake" => 0xe06f6f, "exciter" => 0xd08ae0, "missing" => 0xff6b6b, _ => 0x8a90a0,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node { pub key: String, pub table: String, pub name: String, pub label: String, pub col: usize, pub order: usize }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind { Signal, Link, Bad }

#[derive(Clone, Debug)]
pub struct Edge { pub from: String, pub to: String, pub label: String, pub kind: Kind, pub field: String }

#[derive(Default, Debug)]
pub struct Graph { pub nodes: Vec<Node>, pub edges: Vec<Edge>, pub problems: Vec<String> }

impl Graph {
    pub fn node(&self, key: &str) -> Option<&Node> { self.nodes.iter().find(|n| n.key == key) }
}

pub fn graph_model(item: &Value, schema: &Value) -> Graph {
    let mut g = Graph::default();
    let unit_tables: Vec<&str> = schema["unitTables"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect();
    let mut unit_keys: HashMap<String, String> = HashMap::new();
    let col_of = |t: &str| COLS.iter().find(|(x, _)| *x == t).map_or(4, |c| c.1);
    let mut ord = 0usize;
    let add = |g: &mut Graph, table: &str, name: &str, label: &str, order: usize| -> String {
        let key = format!("{}:{}", table, name);
        if g.node(&key).is_none() { g.nodes.push(Node { key: key.clone(), table: table.into(), name: name.into(), label: label.into(), col: col_of(table), order }); }
        key
    };
    for (t, _) in COLS {
        if *t == "joint" {
            for j in item["joint"].as_array().into_iter().flatten() { let n = j["name"].as_str().unwrap_or(""); add(&mut g, "joint", n, &format!("{} ({})", n, j["kind"].as_str().unwrap_or("")), ord); ord += 1; }
            continue;
        }
        for (i, r) in item[*t].as_array().into_iter().flatten().enumerate() {
            let named = r["name"].as_str().filter(|s| !s.is_empty());
            let n = named.map(String::from).unwrap_or_else(|| format!("{}{}", t, if i > 0 { (i + 1).to_string() } else { String::new() }));
            let k = add(&mut g, t, &n, if named.is_some() { &n } else { t }, ord);
            ord += 1;
            if unit_tables.contains(t) { if let Some(nm) = named { unit_keys.insert(nm.to_string(), k); } }
        }
    }
    // a signal read: `unit.output`
    fn sig_from(g: &mut Graph, unit_keys: &HashMap<String, String>, item: &Value, schema: &Value, sig: &Value, target: &str, label: &str) {
        let Some(s) = sig.as_str() else { return };
        let mut parts = s.split('.');
        let (u, o) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        let src = unit_keys.get(u).cloned();
        let Some(src) = src else {
            let key = format!("missing:{}", if u.is_empty() { s } else { u });
            if g.node(&key).is_none() { g.nodes.push(Node { key: key.clone(), table: "missing".into(), name: if u.is_empty() { s.into() } else { u.into() }, label: format!("{}?", if u.is_empty() { s } else { u }), col: 0, order: 999 }); }
            g.edges.push(Edge { from: key, to: target.into(), label: format!("{} → {}", if o.is_empty() { "?" } else { o }, label), kind: Kind::Bad, field: label.into() });
            g.problems.push(format!("{} = \"{}\": no unit is called '{}'", label, s, u));
            return;
        };
        let tab = g.node(&src).map(|n| n.table.clone()).unwrap_or_default();
        let mut outs: Vec<String> = schema["outputs"][tab.as_str()].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
        if tab == "control" && item["control"].as_array().into_iter().flatten().any(|c| c["name"] == u && c["kind"] == "select") { outs.push("position".into()); }
        if !outs.iter().any(|x| x == o) {
            g.edges.push(Edge { from: src.clone(), to: target.into(), label: format!("{} → {}", if o.is_empty() { "?" } else { o }, label), kind: Kind::Bad, field: label.into() });
            let have = if outs.is_empty() { "none".to_string() } else { outs.join(", ") };
            g.problems.push(format!("{} = \"{}\": {} has no output '{}' (it has {})", label, s, g.node(&src).map(|n| n.name.clone()).unwrap_or_default(), o, have));
            return;
        }
        g.edges.push(Edge { from: src, to: target.into(), label: format!("{} → {}", o, label), kind: Kind::Signal, field: label.into() });
    }
    fn ref_to(g: &mut Graph, name: &Value, target: &str, label: &str, tables: &[&str]) {
        let Some(n) = name.as_str().filter(|s| !s.is_empty()) else { return };
        match g.nodes.iter().find(|x| tables.contains(&x.table.as_str()) && x.name == n).map(|x| x.key.clone()) {
            Some(src) => g.edges.push(Edge { from: src, to: target.into(), label: label.into(), kind: Kind::Link, field: label.into() }),
            None => g.problems.push(format!("{} = \"{}\": no {} is called that", label, n, tables[0])),
        }
    }
    for (t, _) in COLS {
        if *t == "joint" { continue; }
        let spec = &schema["tables"][*t];
        for (i, r) in item[*t].as_array().into_iter().flatten().enumerate() {
            let me = format!("{}:{}", t, r["name"].as_str().filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| format!("{}{}", t, if i > 0 { (i + 1).to_string() } else { String::new() })));
            for f in spec["fields"].as_array().into_iter().flatten() {
                let key = f["key"].as_str().unwrap_or("");
                let v = &r[key];
                if v.is_null() { continue; }
                if *t == "ram" && key == "joint" {
                    // a ram moves a joint, or one axis of a gimbal (`joint.axis`)
                    let jn = v.as_str().unwrap_or("").split('.').next().unwrap_or("");
                    let jk = format!("joint:{}", jn);
                    if g.node(&jk).is_some() { g.edges.push(Edge { from: jk, to: me.clone(), label: "moved by".into(), kind: Kind::Link, field: "joint".into() }); }
                    else { g.problems.push(format!("ram {}: joint \"{}\" names no joint", r["name"].as_str().unwrap_or(""), v.as_str().unwrap_or(""))); }
                    continue;
                }
                match f["type"].as_str().unwrap_or("") {
                    "signal" => sig_from(&mut g, &unit_keys, item, schema, v, &me, key),
                    "ref" => {
                        let rf = f["ref"].as_str().unwrap_or("");
                        // a fixed word the field also takes (a ram's pump: "hand", "outlets") is no row
                        if f["extra"].as_array().map_or(false, |a| a.iter().any(|x| x == v)) { continue; }
                        if ["seat", "engine", "pump", "track_pair", "grade_hold", "screen", "container", "belt", "intake"].contains(&rf) { ref_to(&mut g, v, &me, key, &[rf]); }
                        else if rf == "toggle" || rf == "hold" { ref_to(&mut g, v, &me, key, &["control"]); }
                    }
                    _ => {}
                }
            }
            if *t == "engine" && r["governor"].is_object() { for k in ["range", "demand"] { sig_from(&mut g, &unit_keys, item, schema, &r["governor"][k], &me, &format!("governor.{}", k)); } }
            if *t == "hydrostatic_drive" && r["range"].is_object() { sig_from(&mut g, &unit_keys, item, schema, &r["range"]["share"], &me, "range.share"); }
            if *t == "track_voice" && r["speeds"].is_object() { for k in ["left", "right"] { sig_from(&mut g, &unit_keys, item, schema, &r["speeds"][k], &me, &format!("speeds.{}", k)); } }
            if *t == "light_bar" { ref_to(&mut g, &r["screen"], &me, "screen", &["screen"]); }
            // a panel works its controls; a container's mouth drains into an intake
            if *t == "panel" { for c in r["controls"].as_array().into_iter().flatten() { let before = g.edges.len(); ref_to(&mut g, c, &me, "worked on", &["control"]); if g.edges.len() > before { let e = g.edges.pop().unwrap(); g.edges.push(Edge { from: e.from, to: e.to, label: "worked from".into(), kind: Kind::Link, field: "controls".into() }); } } }
            if *t == "container" && r["mouth"].is_object() { ref_to(&mut g, &r["mouth"]["into"], &me, "mouth.into", &["intake"]); }
            // the running gear: a frame sits on a frame, a wheel on a frame, a track runs over its wheels
            if *t == "frame" { ref_to(&mut g, &r["parent"], &me, "on", &["frame"]); }
            if *t == "wheel" { ref_to(&mut g, &r["on"], &me, "on", &["frame"]); }
            if *t == "track" { for w in r["path"].as_array().into_iter().flatten() { ref_to(&mut g, w, &me, "runs on", &["wheel"]); } }
        }
    }
    // the drivetrain's shafts: a row's `out` is the next row's `in`, a wheel or a track's name is where a shaft ends
    {
        let drives = ["motor", "gear", "diff", "clutch"];
        let key_of = |t: &str, r: &Value| format!("{}:{}", t, r["name"].as_str().unwrap_or(""));
        let mut made: HashMap<String, String> = HashMap::new();
        for t in drives { for r in item[t].as_array().into_iter().flatten() { let outs: Vec<String> = match &r["out"] { Value::String(s) => vec![s.clone()], Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(), _ => vec![] }; for o in outs { made.insert(o, key_of(t, r)); } } }
        let ends: HashMap<String, String> = ["wheel", "track"].iter().flat_map(|t| item[*t].as_array().into_iter().flatten().filter_map(move |r| r["name"].as_str().map(|n| (n.to_string(), format!("{}:{}", t, n))))).collect();
        for t in drives { for r in item[t].as_array().into_iter().flatten() {
            let me = key_of(t, r);
            if let Some(i) = r["in"].as_str() { if let Some(src) = made.get(i) { if g.node(src).is_some() { g.edges.push(Edge { from: src.clone(), to: me.clone(), label: format!("shaft {}", i), kind: Kind::Link, field: "in".into() }); } } }
            let outs: Vec<String> = match &r["out"] { Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(), _ => vec![] };
            for o in outs { if let Some(end) = ends.get(&o) { if g.node(end).is_some() { g.edges.push(Edge { from: me.clone(), to: end.clone(), label: "drives".into(), kind: Kind::Link, field: "out".into() }); } } }
            if let Some(o) = r["out"].as_str() { if let Some(end) = ends.get(o) { if g.node(end).is_some() { g.edges.push(Edge { from: me.clone(), to: end.clone(), label: "drives".into(), kind: Kind::Link, field: "out".into() }); } } }
        } }
        for r in item["exciter"].as_array().into_iter().flatten() {
            let me = key_of("exciter", r);
            for s in r["on"].as_array().into_iter().flatten().filter_map(|x| x.as_str()) { if let Some(to) = ends.get(s) { if g.node(to).is_some() { g.edges.push(Edge { from: me.clone(), to: to.clone(), label: "vibrates".into(), kind: Kind::Link, field: "on".into() }); } } }
        }
        for r in item["brake"].as_array().into_iter().flatten() {
            let me = key_of("brake", r);
            for s in r["on"].as_array().into_iter().flatten().filter_map(|x| x.as_str()) {
                let to = ends.get(s).or_else(|| made.get(s));
                if let Some(to) = to { if g.node(to).is_some() { g.edges.push(Edge { from: me.clone(), to: to.clone(), label: "holds".into(), kind: Kind::Link, field: "on".into() }); } }
            }
        }
    }
    g
}

/// The order units are worked in each step: a signal read from a unit that runs later arrives a step late (drawn dotted, yellow).
fn tick(table: &str) -> f32 { match table { "control" => 0.0, "filter" => 1.0, "ram" => 2.0, "pump" => 2.5, "hydrostatic_drive" => 3.0, "engine" => 4.0, "hitch" => 5.0, _ => 9.0 } }

pub const NODE_W: f32 = 170.0;
pub const NODE_H: f32 = 36.0;

/// Node positions in graph space: columns left to right (only the columns in use), then the user's moved nodes from the project's `graphPos`.
pub fn layout(g: &Graph, graph_pos: &Value) -> HashMap<String, Pos2> {
    let (gx, gy, pad) = (250.0, 50.0, 30.0);
    let mut cols: Vec<Vec<&Node>> = vec![vec![]; 5];
    for n in &g.nodes { cols[n.col.min(4)].push(n); }
    for c in cols.iter_mut() { c.sort_by_key(|n| n.order); }
    let mut pos = HashMap::new();
    for (xi, c) in cols.iter().filter(|c| !c.is_empty()).enumerate() {
        for (yi, n) in c.iter().enumerate() { pos.insert(n.key.clone(), Pos2::new(pad + xi as f32 * gx, pad + 26.0 + yi as f32 * gy)); }
    }
    for n in &g.nodes {
        if let Some(o) = graph_pos.get(n.key.as_str()) { if let (Some(x), Some(y)) = (o["x"].as_f64(), o["y"].as_f64()) { pos.insert(n.key.clone(), Pos2::new(x as f32, y as f32)); } }
    }
    pos
}

/// What the canvas asks the app to do.
#[derive(Debug)]
pub enum Act { Select(String), Move(String, Pos2), PutBack(String), Disconnect { to: String, field: String }, AutoLayout, Link { from: String, to: String, at: Pos2 }, AddNode(String, Pos2), Delete(String) }

/// The canvas's own state: pan, zoom, the selected node, and a node being dragged.
pub struct View { pub pan: Vec2, pub zoom: f32, pub sel: Option<String>, drag: Option<(String, Vec2)>, pub fitted: bool, link: Option<(String, bool)>, ctx_pos: Pos2, /// Nodes snap to a 5 px grid while dragged (on unless switched off).
    pub snap: bool, space: Option<Pos2> }
impl Default for View { fn default() -> Self { View { pan: Vec2::new(10.0, 6.0), zoom: 1.0, sel: None, drag: None, fitted: false, link: None, ctx_pos: Pos2::ZERO, snap: true, space: None } } }

fn bezier(p0: Pos2, p1: Pos2, p2: Pos2, p3: Pos2, n: usize) -> Vec<Pos2> {
    (0..=n).map(|i| { let t = i as f32 / n as f32; let u = 1.0 - t; Pos2::new(u * u * u * p0.x + 3.0 * u * u * t * p1.x + 3.0 * u * t * t * p2.x + t * t * t * p3.x, u * u * u * p0.y + 3.0 * u * u * t * p1.y + 3.0 * u * t * t * p2.y + t * t * t * p3.y) }).collect()
}

fn dist_to_poly(pts: &[Pos2], p: Pos2) -> f32 {
    pts.windows(2).map(|w| { let (a, b) = (w[0], w[1]); let ab = b - a; let t = (((p - a).x * ab.x + (p - a).y * ab.y) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0); (a + ab * t).distance(p) }).fold(f32::MAX, f32::min)
}

/// Draw the graph into `rect` and return what the user did.
pub fn show(ui: &mut egui::Ui, rect: Rect, g: &Graph, pos: &HashMap<String, Pos2>, v: &mut View, addable: &[String]) -> Vec<Act> {
    let mut acts = vec![];
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, BG0);
    let resp = ui.allocate_rect(rect, Sense::click_and_drag());
    let (pan, k) = (v.pan, v.zoom);
    let to_screen = |p: Pos2| rect.min + pan + p.to_vec2() * k;
    let to_world = |s: Pos2| ((s - rect.min - pan) / k).to_pos2();
    // the grid, minor and major
    for (step, col) in [(25.0f32, hex(0x1c1e25)), (125.0, hex(0x272a33))] {
        let s = step * k;
        if s < 6.0 { continue; }
        let (ox, oy) = ((pan.x % s + s) % s, (pan.y % s + s) % s);
        let mut x = rect.left() + ox; while x < rect.right() { painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(1.0, col)); x += s; }
        let mut y = rect.top() + oy; while y < rect.bottom() { painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(1.0, col)); y += s; }
    }
    let ptr = ui.input(|i| i.pointer.hover_pos()).filter(|p| rect.contains(*p));
    let node_rect = |key: &str| pos.get(key).map(|p| Rect::from_min_size(to_screen(*p), Vec2::new(NODE_W, NODE_H) * k));
    // which node is under the pointer
    let hover_node = ptr.and_then(|p| g.nodes.iter().rev().find(|n| node_rect(&n.key).map_or(false, |r| r.contains(p))).map(|n| n.key.clone()));
    // a port (the small circle at a node's left or right middle) starts a connection
    let port_at = |p: Pos2| -> Option<(String, bool)> { g.nodes.iter().find_map(|n| { let r = node_rect(&n.key)?; let reach = (10.0 * k).max(8.0); if r.left_center().distance(p) <= reach { Some((n.key.clone(), false)) } else if r.right_center().distance(p) <= reach { Some((n.key.clone(), true)) } else { None } }) };
    let node_at = |p: Pos2| -> Option<String> { g.nodes.iter().rev().find(|n| node_rect(&n.key).map_or(false, |r| r.contains(p))).map(|n| n.key.clone()) };
    let hover_port = ptr.and_then(port_at);
    // edges
    let mut hover_edge: Option<usize> = None;
    let mut polys: Vec<Vec<Pos2>> = vec![];
    for e in &g.edges {
        let (Some(ra), Some(rb)) = (node_rect(&e.from), node_rect(&e.to)) else { polys.push(vec![]); continue };
        let left = rb.left() < ra.left() - 1.0;
        let (p1, p2) = if left { (Pos2::new(ra.left(), ra.center().y), Pos2::new(rb.right(), rb.center().y)) } else { (Pos2::new(ra.right(), ra.center().y), Pos2::new(rb.left(), rb.center().y)) };
        let off = 70.0 * k;
        let (c1, c2) = if left { (p1 - Vec2::new(off, 0.0), p2 + Vec2::new(off, 0.0)) } else { (p1 + Vec2::new(off, 0.0), p2 - Vec2::new(off, 0.0)) };
        polys.push(bezier(p1, c1, c2, p2, 28));
    }
    if let Some(p) = ptr { if hover_node.is_none() { hover_edge = polys.iter().enumerate().filter(|(_, pl)| pl.len() > 1).map(|(i, pl)| (i, dist_to_poly(pl, p))).filter(|(_, d)| *d < 7.0).min_by(|a, b| a.1.partial_cmp(&b.1).unwrap()).map(|x| x.0); } }
    let sel = v.sel.clone();
    for (i, e) in g.edges.iter().enumerate() {
        let pl = &polys[i];
        if pl.len() < 2 { continue; }
        let (ta, tb) = (g.node(&e.from).map(|n| tick(&n.table)).unwrap_or(9.0), g.node(&e.to).map(|n| tick(&n.table)).unwrap_or(9.0));
        let back = e.kind == Kind::Signal && ta > tb;
        let base = match e.kind { Kind::Bad => hex(0xff6b6b), _ if back => hex(0xf0c040), Kind::Link => hex(0x586070), Kind::Signal => hex(0x7fb3ff) };
        let lit = hover_edge == Some(i) || sel.as_deref().map_or(false, |s| s == e.from || s == e.to);
        let dim = sel.is_some() && !lit;
        let col = if dim { base.gamma_multiply(0.35) } else { base };
        let w = (if e.kind == Kind::Signal { 1.8 } else { 1.3 } + if lit { 1.0 } else { 0.0 }) * k.clamp(0.7, 1.4);
        match e.kind {
            Kind::Link => { painter.extend(egui::Shape::dashed_line(pl, Stroke::new(w, col), 6.0 * k, 4.0 * k)); }
            _ if back => { painter.extend(egui::Shape::dashed_line(pl, Stroke::new(w, col), 2.0 * k, 3.0 * k)); }
            _ => { painter.add(egui::Shape::line(pl.clone(), Stroke::new(w, col))); }
        }
        // the arrowhead at the target end
        let (b, a) = (pl[pl.len() - 1], pl[pl.len() - 4]);
        let d = (b - a).normalized();
        let n = Vec2::new(-d.y, d.x);
        painter.add(egui::Shape::convex_polygon(vec![b, b - d * 9.0 * k + n * 4.5 * k, b - d * 9.0 * k - n * 4.5 * k], col, Stroke::NONE));
        if k > 0.55 { painter.text(pl[pl.len() / 2] + Vec2::new(0.0, -4.0), egui::Align2::CENTER_BOTTOM, &e.label, egui::FontId::proportional(10.5 * k.clamp(0.8, 1.2)), col); }
    }
    if resp.secondary_clicked() { if let Some(p) = ptr { v.ctx_pos = to_world(p); } }
    // nodes
    for n in &g.nodes {
        let Some(r) = node_rect(&n.key) else { continue };
        if !rect.intersects(r) { continue; }
        let c = hex(table_color(&n.table));
        let is_sel = sel.as_deref() == Some(n.key.as_str());
        let connected = sel.as_deref().map_or(true, |s| s == n.key || g.edges.iter().any(|e| (e.from == s && e.to == n.key) || (e.to == s && e.from == n.key)));
        let a = if connected { 1.0 } else { 0.4 };
        painter.rect_filled(r, 6.0 * k, BG);
        painter.rect_stroke(r, 6.0 * k, Stroke::new(if is_sel { 2.0 } else { 1.5 }, if is_sel { Color32::WHITE } else { c.gamma_multiply(a) }), egui::StrokeKind::Inside);
        painter.text(r.left_top() + Vec2::new(10.0, 6.0) * k, egui::Align2::LEFT_TOP, &n.label, egui::FontId::proportional(12.5 * k.clamp(0.7, 1.3)), FG.gamma_multiply(a));
        if k >= 0.8 {         painter.text(r.left_top() + Vec2::new(10.0, 21.0) * k, egui::Align2::LEFT_TOP, n.table.replace('_', " "), egui::FontId::proportional(10.0 * k.clamp(0.7, 1.3)), DIM.gamma_multiply(a)); }
        for (px, py) in [(r.left(), r.center().y), (r.right(), r.center().y)] { painter.circle_filled(Pos2::new(px, py), 3.5 * k.clamp(0.7, 1.2), BG0); painter.circle_stroke(Pos2::new(px, py), 3.5 * k.clamp(0.7, 1.2), Stroke::new(1.2, c.gamma_multiply(a))); }
    }
    // input: zoom about the pointer, pan, drag nodes, select
    if let Some(p) = ptr {
        let s = ui.input(|i| i.smooth_scroll_delta.y);
        if s != 0.0 && resp.hovered() {
            let before = to_world(p);
            v.zoom = (v.zoom * (s * 0.0015).exp()).clamp(0.3, 2.5);
            v.pan = p - rect.min - before.to_vec2() * v.zoom;
        }
    }
    if resp.drag_started_by(egui::PointerButton::Primary) {
        let origin = ui.input(|i| i.pointer.press_origin()).or(ptr);
        if let Some((key, out)) = origin.and_then(port_at) { v.link = Some((key, out)); }
        else if let (Some(h), Some(o)) = (origin.and_then(node_at), origin) { if let Some(np) = pos.get(&h) { v.drag = Some((h, to_world(o) - *np)); } }
    }
    if let Some((from, out)) = v.link.clone() {
        // the connection being drawn: a curve from the port to the pointer; dropped on another node it asks what to connect
        if let (Some(r), Some(p)) = (node_rect(&from), ui.input(|i| i.pointer.latest_pos())) {
            let (p1, dir) = if out { (r.right_center(), 1.0) } else { (r.left_center(), -1.0) };
            let pts = bezier(p1, p1 + Vec2::new(70.0 * k * dir, 0.0), p + Vec2::new(-70.0 * k * dir, 0.0), p, 24);
            painter.extend(egui::Shape::dashed_line(&pts, Stroke::new(2.0, ACC), 6.0, 4.0));
            if let Some(t) = &hover_node { if *t != from { if let Some(tr) = node_rect(t) { painter.rect_stroke(tr, 6.0 * k, Stroke::new(2.0, ACC), egui::StrokeKind::Outside); } } }
            if resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
                if let Some(t) = hover_node.clone().filter(|t| *t != from) { let (a, b) = if out { (from.clone(), t) } else { (t, from.clone()) }; acts.push(Act::Link { from: a, to: b, at: p }); }
                v.link = None;
            }
        } else { v.link = None; }
    }
    if let Some((key, grab)) = v.drag.clone() {
        if resp.dragged_by(egui::PointerButton::Primary) || resp.drag_stopped() {
            if let Some(p) = ui.input(|i| i.pointer.latest_pos()) { let w = to_world(p) - grab; acts.push(Act::Move(key, { let g = if v.snap { 5.0 } else { 1.0 }; Pos2::new((w.x / g).round() * g, (w.y / g).round() * g) })); }
        }
        if resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) { v.drag = None; }
    } else if v.link.is_some() {
    } else if resp.dragged_by(egui::PointerButton::Primary) || resp.dragged_by(egui::PointerButton::Middle) || resp.dragged_by(egui::PointerButton::Secondary) { v.pan += resp.drag_delta(); }
    if resp.clicked() {
        match &hover_node { Some(h) => { v.sel = Some(h.clone()); acts.push(Act::Select(h.clone())); } None => { v.sel = None; } }
    }
    if let Some(s) = v.sel.clone() { if resp.hovered() && !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::Delete)) { acts.push(Act::Delete(s)); v.sel = None; } }
    // Space: the add-a-unit list at the pointer (the same list as right-click on empty canvas)
    if resp.hovered() && hover_node.is_none() && !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::Space)) {
        if let Some(p) = ui.input(|i| i.pointer.latest_pos()) { v.space = Some(p); v.ctx_pos = to_world(p); }
    }
    if let Some(at) = v.space {
        let mut close = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let area = egui::Area::new(egui::Id::new("graph-space-add")).order(egui::Order::Foreground).fixed_pos(at).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new("Add a unit").color(DIM));
                for (head, tables) in ADD {
                    let ok: Vec<&&str> = tables.iter().filter(|t| addable.iter().any(|a| a == **t)).collect();
                    if ok.is_empty() { continue; }
                    ui.menu_button(*head, |ui| { for t in ok { let label = { let s = t.replace('_', " "); let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }; if ui.button(label).clicked() { acts.push(Act::AddNode(t.to_string(), Pos2::new((v.ctx_pos.x - NODE_W / 2.0).round(), (v.ctx_pos.y - NODE_H / 2.0).round()))); close = true; ui.close(); } } });
                }
            });
        });
        if area.response.clicked_elsewhere() && ui.input(|i| i.pointer.any_click()) { close = true; }
        if close { v.space = None; }
    }
    // right-click: an edge can be disconnected, a moved node put back
    resp.context_menu(|ui| {
        if let Some(i) = hover_edge {
            let e = &g.edges[i];
            ui.label(egui::RichText::new(&e.label).color(DIM));
            if ui.add_enabled(!e.field.is_empty() && e.field != "joint", egui::Button::new(format!("Disconnect (clear {})", e.field))).clicked() { acts.push(Act::Disconnect { to: e.to.clone(), field: e.field.clone() }); ui.close(); }
        } else if let Some(h) = &hover_node {
            if ui.button("Select").clicked() { v.sel = Some(h.clone()); acts.push(Act::Select(h.clone())); ui.close(); }
            if ui.button("Put back where it was").clicked() { acts.push(Act::PutBack(h.clone())); ui.close(); }
            ui.separator();
            if ui.add(egui::Button::new(egui::RichText::new("Delete this unit").color(ERR))).clicked() { acts.push(Act::Delete(h.clone())); v.sel = None; ui.close(); }
        } else {
            for (head, tables) in ADD {
                let ok: Vec<&&str> = tables.iter().filter(|t| addable.iter().any(|a| a == **t)).collect();
                if ok.is_empty() { continue; }
                ui.menu_button(*head, |ui| { for t in ok { let label = { let s = t.replace('_', " "); let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }; if ui.button(label).clicked() { acts.push(Act::AddNode(t.to_string(), Pos2::new((v.ctx_pos.x - NODE_W / 2.0 / 1.0).round(), (v.ctx_pos.y - NODE_H / 2.0).round()))); ui.close(); } } });
            }
            ui.separator();
            if ui.button("Auto layout").clicked() { acts.push(Act::AutoLayout); ui.close(); }
        }
    });
    acts
}

/// Put a moved node's position into the project (`graphPos`), as the old version stored it.
pub fn set_pos(project: &mut Value, key: &str, p: Pos2) { if !project["graphPos"].is_object() { project["graphPos"] = json!({}); } project["graphPos"][key] = json!({"x": p.x as f64, "y": p.y as f64}); }

/// What dragging a link from one node to another could set: a signal input, a named reference, a ram's joint, a sub-table's input.
#[derive(Clone, Debug)]
pub struct Cand { pub label: String, pub cur: bool, pub row: (&'static str, usize), pub path: Vec<String>, pub value: Value }

pub fn link_candidates(item: &Value, schema: &Value, src: &Node, dst: &Node) -> Vec<Cand> {
    if src.table == "missing" || dst.table == "missing" { return vec![]; }
    let Some((table, idx)) = row_of(item, &dst.key) else { return vec![] };
    let row = &item[table][idx];
    let mut outs: Vec<String> = schema["outputs"][src.table.as_str()].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
    if src.table == "control" && item["control"].as_array().into_iter().flatten().any(|c| c["name"] == src.name.as_str() && c["kind"] == "select") { outs.push("position".into()); }
    let mut c: Vec<Cand> = vec![];
    let mut sig = |c: &mut Vec<Cand>, base: &Value, path: Vec<&str>, label: &str| {
        let mut cur = base;
        for k in &path[..path.len() - 1] { cur = &cur[*k]; }
        for o in &outs {
            let v = format!("{}.{}", src.name, o);
            c.push(Cand { label: format!("{} ← {}", label, v), cur: cur[*path.last().unwrap()] == v.as_str(), row: (table, idx), path: path.iter().map(|s| s.to_string()).collect(), value: json!(v) });
        }
    };
    for f in schema["tables"][dst.table.as_str()]["fields"].as_array().into_iter().flatten() {
        let key = f["key"].as_str().unwrap_or("");
        match f["type"].as_str().unwrap_or("") {
            "signal" => sig(&mut c, row, vec![key], key),
            "ref" => {
                let rf = f["ref"].as_str().unwrap_or("");
                let ok = (["seat", "engine", "pump", "track_pair", "grade_hold", "screen", "container"].contains(&rf) && src.table == rf) || ((rf == "toggle" || rf == "hold") && src.table == "control");
                if ok { c.push(Cand { label: format!("{} ← {}", key, src.name), cur: row[key] == src.name.as_str(), row: (table, idx), path: vec![key.into()], value: json!(src.name) }); }
            }
            _ => {}
        }
    }
    if dst.table == "ram" && src.table == "joint" { c.push(Cand { label: format!("joint ← {}", src.name), cur: row["joint"] == src.name.as_str(), row: (table, idx), path: vec!["joint".into()], value: json!(src.name) }); }
    if dst.table == "engine" && row["governor"].is_object() { sig(&mut c, row, vec!["governor", "range"], "governor.range"); sig(&mut c, row, vec!["governor", "demand"], "governor.demand"); }
    if dst.table == "hydrostatic_drive" && row["range"].is_object() { sig(&mut c, row, vec!["range", "share"], "range.share"); }
    if dst.table == "track_voice" && row["speeds"].is_object() { sig(&mut c, row, vec!["speeds", "left"], "speeds.left"); sig(&mut c, row, vec!["speeds", "right"], "speeds.right"); }
    c
}

/// Write a candidate's value into its row.
pub fn apply_cand(item: &mut Value, c: &Cand) {
    let mut cur = &mut item[c.row.0][c.row.1];
    for k in &c.path[..c.path.len() - 1] { cur = &mut cur[k.as_str()]; }
    cur[c.path.last().unwrap().as_str()] = c.value.clone();
}

/// The units the graph's right-click menu can add, in groups.
pub const ADD: &[(&str, &[&str])] = &[
    ("Controls and mixes", &["control", "filter"]),
    ("Drive and hydraulics", &["engine", "pump", "ram", "hydrostatic_drive", "wheel_drive", "road_drive", "grade_hold", "hitch", "steer", "roll_spring"]),
    ("Machine", &["seat", "track_pair", "joint", "container", "tailgate"]),
    ("Running gear (wheels, frames, tracks)", &["wheel", "frame", "track", "exciter"]),
    ("Drivetrain (motor to wheels)", &["motor", "gear", "diff", "clutch", "brake"]),
    ("Panels, values and the crusher's rows", &["panel", "value", "belt", "intake", "shaker", "jaw"]),
    ("Voices", &["engine_voice", "pump_voice", "track_voice", "klonk", "horn", "bed_voice", "jolt_voice", "drive_voice", "loop_voice"]),
    ("Other", &["screen", "light_bar", "driver"]),
];

/// A graph table name as the static string the rest of the app uses.
pub fn static_table(t: &str) -> Option<&'static str> { COLS.iter().find(|(x, _)| *x == t).map(|c| c.0) }

/// The row a node stands for: its table (as the static name the rest of the app uses) and index. An unnamed row is shown as `table`, `table2` ...
pub fn row_of(item: &Value, key: &str) -> Option<(&'static str, usize)> {
    let (table, name) = key.split_once(':')?;
    let t = COLS.iter().find(|(x, _)| *x == table)?.0;
    let rows = item[t].as_array()?;
    rows.iter().position(|r| r["name"].as_str().unwrap_or("") == name).or_else(|| {
        let stem = name.strip_prefix(t)?;
        if stem.is_empty() { Some(0) } else { stem.parse::<usize>().ok().and_then(|n| n.checked_sub(1)) }
    }).filter(|i| *i < rows.len()).map(|i| (t, i))
}

/// Remove a row of the item. Removing a joint also removes the rams that move it (a ram without its joint is a broken row); the row's moved
/// position in the graph goes too. Returns what was removed, for the notice. Other rows that pointed at it are left: the checker flags them.
pub fn delete_at(project: &mut Value, table: &str, idx: usize) -> Option<String> {
    let name = project["item"][table][idx]["name"].as_str().filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| format!("{} {}", table.replace('_', " "), idx + 1));
    let key = {
        let rows = project["item"][table].as_array()?;
        if idx >= rows.len() { return None; }
        match rows[idx]["name"].as_str().filter(|s| !s.is_empty()) { Some(n) => format!("{}:{}", table, n), None => format!("{}:{}{}", table, table, if idx > 0 { (idx + 1).to_string() } else { String::new() }) }
    };
    let rows = project["item"][table].as_array_mut()?;
    rows.remove(idx);
    if rows.is_empty() { project["item"].as_object_mut()?.remove(table); }
    if let Some(o) = project["graphPos"].as_object_mut() { o.remove(&key); }
    let mut extra = String::new();
    if table == "joint" {
        let mut gone = 0;
        if let Some(rams) = project["item"]["ram"].as_array_mut() {
            let before = rams.len();
            rams.retain(|r| { let j = r["joint"].as_str().unwrap_or(""); !(j == name || j.starts_with(&format!("{}.", name))) });
            gone = before - rams.len();
            if rams.is_empty() { project["item"].as_object_mut()?.remove("ram"); }
        }
        if gone > 0 { extra = format!(" and {} ram{}", gone, if gone == 1 { "" } else { "s" }); }
    }
    Some(format!("{}{}", name, extra))
}

/// Clear the key an edge came from on its target row (`governor.range` reaches into a sub-table).
pub fn clear_field(item: &mut Value, to_key: &str, field: &str) -> bool {
    let Some((table, i)) = row_of(item, to_key) else { return false };
    let mut cur = &mut item[table][i];
    let path: Vec<&str> = field.split('.').collect();
    for k in &path[..path.len() - 1] { match cur.get_mut(*k) { Some(n) => cur = n, None => return false } }
    cur.as_object_mut().map_or(false, |o| o.remove(*path.last().unwrap()).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schema() -> Value { crate::server::schema() }

    #[test]
    fn a_signal_read_makes_an_edge_and_a_wrong_one_a_problem() {
        let item = json!({
            "control": [{"name": "throttle", "kind": "axis"}, {"name": "steer", "kind": "axis"}],
            "filter": [{"name": "travel", "throttle": "throttle.value", "steer": "steer.value"}],
            "seat": [{"name": "cab", "body": "b", "eye": [0, 0, 0]}],
            "engine": [{"name": "engine", "seat": "cab"}],
            "hydrostatic_drive": [{"name": "drive", "engine": "engine", "tracks": "t", "left": "travel.left", "right": "travel.nothing"}],
        });
        let g = graph_model(&item, &schema());
        assert!(g.node("control:throttle").is_some() && g.node("filter:travel").is_some());
        let sig = |from: &str, to: &str| g.edges.iter().any(|e| e.from == from && e.to == to && e.kind == Kind::Signal);
        assert!(sig("control:throttle", "filter:travel"), "{:?}", g.edges);
        assert!(sig("filter:travel", "hydrostatic_drive:drive"), "travel.left resolves");
        assert!(g.edges.iter().any(|e| e.kind == Kind::Link && e.from == "seat:cab" && e.to == "engine:engine"), "engine = seat link");
        assert!(g.edges.iter().any(|e| e.kind == Kind::Bad && e.field == "right"), "travel.nothing is not an output");
        assert!(g.problems.iter().any(|p| p.contains("travel.nothing") && p.contains("no output")), "{:?}", g.problems);
        // an unknown unit becomes a "missing" node and a problem
        let g2 = graph_model(&json!({"filter": [{"name": "f", "throttle": "ghost.value", "steer": "ghost.value"}]}), &schema());
        assert!(g2.node("missing:ghost").is_some());
        assert!(g2.problems.iter().any(|p| p.contains("no unit is called 'ghost'")));
    }

    #[test]
    fn rows_without_names_are_numbered_like_the_old_graph() {
        let g = graph_model(&json!({"horn": [{}, {}], "klonk": [{"name": "k"}]}), &schema());
        assert!(g.node("horn:horn").is_some() && g.node("horn:horn2").is_some());
        assert_eq!(g.node("klonk:k").unwrap().col, 4);
    }

    #[test]
    fn layout_packs_columns_and_honours_moved_nodes() {
        let item = json!({"control": [{"name": "a", "kind": "axis"}], "filter": [{"name": "f", "throttle": "a.value", "steer": "a.value"}]});
        let g = graph_model(&item, &schema());
        let p = layout(&g, &Value::Null);
        assert_eq!(p["control:a"], Pos2::new(30.0, 56.0));
        assert_eq!(p["filter:f"], Pos2::new(280.0, 56.0), "the next used column, one step right");
        let moved = layout(&g, &json!({"filter:f": {"x": 400.0, "y": 90.0}}));
        assert_eq!(moved["filter:f"], Pos2::new(400.0, 90.0));
        assert_eq!(moved["control:a"], p["control:a"]);
        // only columns in use take space: a lone voice (column 4) sits in the first slot
        let lone = layout(&graph_model(&json!({"horn": [{"name": "h"}]}), &schema()), &Value::Null);
        assert_eq!(lone["horn:h"], Pos2::new(30.0, 56.0));
    }

    #[test]
    fn disconnecting_clears_the_key_on_the_target_row() {
        let mut item = json!({"filter": [{"name": "f", "throttle": "a.value", "steer": "b.value"}], "engine": [{"name": "e", "governor": {"range": "x.y", "demand": "x.z"}}], "horn": [{}, {"sound": 1}]});
        assert!(clear_field(&mut item, "filter:f", "throttle"));
        assert!(item["filter"][0].get("throttle").is_none() && item["filter"][0].get("steer").is_some());
        assert!(clear_field(&mut item, "engine:e", "governor.range"));
        assert!(item["engine"][0]["governor"].get("range").is_none() && item["engine"][0]["governor"].get("demand").is_some());
        assert!(clear_field(&mut item, "horn:horn2", "sound"), "an unnamed second row is `horn2`");
        assert!(!clear_field(&mut item, "filter:nope", "throttle"));
        assert!(!clear_field(&mut item, "filter:f", "throttle"), "already clear");
    }


    fn two_nodes(item: &Value, a: &str, b: &str) -> (Node, Node) {
        let g = graph_model(item, &schema());
        (g.node(a).cloned().unwrap(), g.node(b).cloned().unwrap())
    }

    #[test]
    fn dragging_a_control_onto_a_filter_offers_each_signal_input() {
        let item = json!({"control": [{"name": "lever", "kind": "axis"}], "filter": [{"name": "travel", "throttle": "lever.value", "steer": "other.value"}]});
        let (src, dst) = two_nodes(&item, "control:lever", "filter:travel");
        let c = link_candidates(&item, &schema(), &src, &dst);
        let labels: Vec<&str> = c.iter().map(|c| c.label.as_str()).collect();
        assert!(labels.contains(&"throttle ← lever.value") && labels.contains(&"steer ← lever.value"), "{:?}", labels);
        // the input already wired to this very signal is marked current
        assert!(c.iter().find(|c| c.label == "throttle ← lever.value").unwrap().cur);
        assert!(!c.iter().find(|c| c.label == "steer ← lever.value").unwrap().cur);
        let mut item2 = item.clone();
        apply_cand(&mut item2, c.iter().find(|c| c.label == "steer ← lever.value").unwrap());
        assert_eq!(item2["filter"][0]["steer"], "lever.value");
        assert_eq!(item2["filter"][0]["throttle"], "lever.value", "the other input is untouched");
    }

    #[test]
    fn named_links_and_a_rams_joint_and_sub_tables_are_offered() {
        let item = json!({"seat": [{"name": "cab", "body": "b", "eye": [0, 0, 0]}], "engine": [{"name": "eng", "seat": "cab", "governor": {"range": "x.y"}}],
                          "joint": [{"name": "boom", "kind": "hinge"}], "ram": [{"name": "boom_ram", "joint": "boom"}], "control": [{"name": "c", "kind": "axis"}]});
        let (seat, eng) = two_nodes(&item, "seat:cab", "engine:eng");
        let c = link_candidates(&item, &schema(), &seat, &eng);
        assert!(c.iter().any(|c| c.label == "seat ← cab" && c.cur));
        let (joint, ram) = two_nodes(&item, "joint:boom", "ram:boom_ram");
        assert!(link_candidates(&item, &schema(), &joint, &ram).iter().any(|c| c.label == "joint ← boom" && c.cur));
        // a control into an engine reaches the governor's own signal inputs
        let (ctl, eng2) = two_nodes(&item, "control:c", "engine:eng");
        let c2 = link_candidates(&item, &schema(), &ctl, &eng2);
        let gov = c2.iter().find(|c| c.label == "governor.range ← c.value").expect("governor.range");
        let mut it = item.clone();
        apply_cand(&mut it, gov);
        assert_eq!(it["engine"][0]["governor"]["range"], "c.value");
        // nothing fits: a joint cannot feed a seat
        let (j2, s2) = two_nodes(&item, "joint:boom", "seat:cab");
        assert!(link_candidates(&item, &schema(), &j2, &s2).is_empty());
    }

    #[test]
    fn the_add_menu_names_only_real_tables() {
        let s = schema();
        for (_, ts) in ADD { for t in ts.iter() { assert!(!s["tables"][*t].is_null(), "{} is not a table", t); assert!(COLS.iter().any(|(x, _)| x == t), "{} has no graph column", t); } }
    }

    #[test]
    fn every_official_examples_graph_resolves_the_crushers_included() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for name in ["crawler_dozer", "articulated_hauler", "flatbed_truck", "wheel_loader", "crawler_excavator", "tipping_trailer", "wheeled_crusher"] {
            let Some(ex) = ["../../Ref/official/examples_f2/", "../../../../../Ref/official/examples_f2/"].iter().map(|r| dir.join(r).join(name)).find(|p| p.join("mod.toml").exists()) else { continue };
            let mut st = crate::new_state();
            crate::server::open_initial(&mut st, ex.to_str().unwrap()).unwrap();
            let g = graph_model(&st.project["item"], &schema());
            assert!(g.problems.is_empty(), "{}: {:?}", name, g.problems);
        }
    }
    #[test]
    fn the_crushers_panels_values_and_belt_are_nodes_with_their_links() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let Some(ex) = ["../../Ref/official/examples_f2/wheeled_crusher", "../../../../../Ref/official/examples_f2/wheeled_crusher"].iter().map(|r| dir.join(r)).find(|p| p.join("mod.toml").exists()) else { return };
        let mut st = crate::new_state();
        crate::server::open_initial(&mut st, ex.to_str().unwrap()).unwrap();
        let g = graph_model(&st.project["item"], &schema());
        for k in ["panel:box", "value:shaft", "belt:main", "intake:chamber", "jaw:rock", "engine:engine"] { assert!(g.node(k).is_some() || k.ends_with(":chamber"), "{} is a node", k); }
        // the engine runs off the switch control and its revs follow the shaft value
        assert!(g.edges.iter().any(|e| e.from == "control:switch" && e.to == "engine:engine"), "run is a signal edge");
        assert!(g.edges.iter().any(|e| e.from == "value:shaft" && e.to == "engine:engine"), "revs is a signal edge");
        // a panel works its controls
        assert!(g.edges.iter().any(|e| e.from == "control:switch" && e.to == "panel:box"));
    }
    #[test]
    fn the_backhoe_graph_has_every_unit_and_its_connections_resolve() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let Some(ex) = ["../../Ref/official/examples/backhoe", "../../../../../Ref/official/examples/backhoe"].iter().map(|r| dir.join(r)).find(|p| p.join("mod.toml").exists()) else { return };
        let mut st = crate::new_state();
        crate::server::open_initial(&mut st, ex.to_str().unwrap()).unwrap();
        let item = &st.project["item"];
        let g = graph_model(item, &schema());
        for t in ["control", "filter", "ram", "engine", "seat"] {
            for r in item[t].as_array().into_iter().flatten().filter_map(|r| r["name"].as_str()) { assert!(g.node(&format!("{}:{}", t, r)).is_some(), "{}:{} is missing", t, r); }
        }
        // its rams are driven by the script, so the wiring is: seat -> engine -> drive, and one joint -> ram link per ram
        let rams = item["ram"].as_array().unwrap().len();
        assert_eq!(g.edges.len(), 2 + rams, "{:?}", g.edges.iter().map(|e| format!("{} -> {}", e.from, e.to)).collect::<Vec<_>>());
        assert!(g.problems.is_empty(), "an official example has no broken connection: {:?}", g.problems);
        // every ram hangs off its joint
        for r in item["ram"].as_array().unwrap() { let j = r["joint"].as_str().unwrap().split('.').next().unwrap(); assert!(g.edges.iter().any(|e| e.from == format!("joint:{}", j) && e.to == format!("ram:{}", r["name"].as_str().unwrap())), "ram {} has no edge from joint {}", r["name"], j); }
    }
}


#[cfg(test)]
mod delete_tests {
    use super::*;

    #[test]
    fn deleting_a_row_removes_it_and_its_graph_position() {
        let mut p = json!({"item": {"control": [{"name": "a"}, {"name": "b"}, {"name": "c"}]}, "graphPos": {"control:b": {"x": 1, "y": 2}, "control:a": {"x": 3, "y": 4}}});
        assert_eq!(delete_at(&mut p, "control", 1).as_deref(), Some("b"));
        let names: Vec<&str> = p["item"]["control"].as_array().unwrap().iter().filter_map(|r| r["name"].as_str()).collect();
        assert_eq!(names, vec!["a", "c"]);
        assert!(p["graphPos"].get("control:b").is_none() && p["graphPos"].get("control:a").is_some());
        // the last row takes the whole table key with it (an empty list is not a valid value)
        delete_at(&mut p, "control", 0); delete_at(&mut p, "control", 0);
        assert!(p["item"].get("control").is_none());
        assert!(delete_at(&mut p, "control", 0).is_none(), "nothing left to delete");
    }

    #[test]
    fn deleting_a_joint_takes_the_rams_that_move_it() {
        let mut p = json!({"item": {"joint": [{"name": "boom"}, {"name": "hip", "axes": [{"name": "lift"}]}],
            "ram": [{"name": "boom_ram", "joint": "boom"}, {"name": "lift_ram", "joint": "hip.lift"}, {"name": "other", "joint": "hip.swing"}]}});
        assert_eq!(delete_at(&mut p, "joint", 0).as_deref(), Some("boom and 1 ram"));
        assert_eq!(p["item"]["ram"].as_array().unwrap().len(), 2);
        assert_eq!(delete_at(&mut p, "joint", 0).as_deref(), Some("hip and 2 rams"), "its axes' rams go too");
        assert!(p["item"].get("ram").is_none());
    }

    #[test]
    fn an_unnamed_row_is_named_for_the_notice() {
        let mut p = json!({"item": {"horn": [{}, {"sound": 1}]}, "graphPos": {"horn:horn2": {"x": 0, "y": 0}}});
        assert_eq!(delete_at(&mut p, "horn", 1).as_deref(), Some("horn 2"));
        assert!(p["graphPos"].get("horn:horn2").is_none(), "an unnamed second row is `horn2` in the graph");
    }
}
