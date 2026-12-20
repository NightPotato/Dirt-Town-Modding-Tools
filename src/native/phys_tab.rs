//! The Physics tab: the open item's physics worked out with no game (`crate::physics`). "Standing" draws the wheel loads, the centre of mass and
//! the support polygon in plan and side views, with the balance, wheel, road-limit, stability and drive figures beside them; "Test drive" runs
//! the item on a flat test ground (settle, launch, brake, turn, climb, tilt) on its own thread and charts the run, with a cursor to scrub through
//! it and the run before it as a ghost.
//!
//! The setup panel beside them (`setup`) changes what is worked out without touching the item: a payload in the bed, the joints posed (the
//! studio's own pose), keys tuned on sliders (Apply writes them into the item, one undo step); the figures they move are listed against the
//! item as it is, or a pinned snapshot.
use super::*;
use crate::physics::{self, ratings::{Check, Ratings}, sheet::{Pick, Plan, Sheet}, report::{Change, Fact, Report}, rig::{Drive, Mount, Rig}, road::{Group, Limits, Tyres}, sim::{Run, Setup, Test}, variant::{Bed, Knob, Load, Variant}};
use egui::{pos2, vec2, Painter, Pos2, Rect};
use std::collections::BTreeMap;

mod setup;

/// The tab's own state, kept in egui's memory so the App struct stays as it is.
struct Phys {
    /// the item the reports were worked out from, and its id
    item: Value,
    id: String,
    /// the report for the item as changed here, and for the item as it is
    rep: Option<Arc<Report>>,
    base: Option<Arc<Report>>,
    /// what the report was made with, and a count that goes up with each new report (a run remembers the count it was made at)
    var: Variant,
    gen: u64,
    changed_at: Option<Instant>,
    knobs: Vec<Knob>,
    beds: Vec<Bed>,
    /// 0 standing, 1 test drive
    sub: usize,
    setup: Setup,
    run: Option<Arc<Run>>,
    run_gen: u64,
    /// the run before, drawn faintly behind the charts; held, a new run does not replace it
    ghost: Option<Arc<Run>>,
    show_ghost: bool,
    hold_ghost: bool,
    /// a run on its own thread: it fills the slot when done, made at a count
    pending: Option<(Arc<Mutex<Option<Run>>>, u64)>,
    started: Option<Instant>,
    /// the charts' cursor, seconds into the run
    scrub: f64,
    /// rerun the shown test after a change settles
    auto: bool,
    // the setup panel
    panel: bool,
    tune: BTreeMap<String, f64>,
    /// the body or axle picked in a tune group
    rows: HashMap<&'static str, String>,
    load_on: bool,
    load_body: String,
    load_t: f64,
    density: f64,
    nudge: [f64; 3],
    use_pose: bool,
    limits: Limits,
    tyres: Tyres,
    /// a snapshot to judge changes against, and what it was
    pin: Option<(Arc<Report>, String)>,
    vs_pin: bool,
    /// the maker's figures, as the project keeps them (`physics.ratings`) and as typed (tonnes), and the checks against them
    ratings: Ratings,
    rt_read: Value,
    rt_text: [String; 6],
    checks: Vec<Check>,
    checks_for: Option<(u64, Ratings, u64)>,
    /// what the last fit said, and the axle lines at GVM after a spring fit
    fit_notes: Vec<String>,
    fit_lines: Vec<String>,
    /// a maker's spec sheet: where from (a link or a file), what was read, a read on its own thread, what to take from it and what that
    /// gives (worked out again when the picks, the item or the ratings move); and the sheet the project's ratings came from
    sheet_src: String,
    sheet: Option<Arc<Sheet>>,
    sheet_job: Option<Arc<Mutex<Option<Result<Sheet, String>>>>>,
    sheet_err: Option<String>,
    pick: Pick,
    plan: Option<Plan>,
    plan_for: Option<(u64, Pick, Ratings)>,
    sheet_from: String,
    /// setup sections to open or close once (a step that finishes one's job and moves on to the next)
    open_next: Vec<(&'static str, bool)>,
}

impl Default for Phys {
    fn default() -> Self {
        Phys { item: Value::Null, id: String::new(), rep: None, base: None, var: Variant::default(), gen: 0, changed_at: None, knobs: vec![], beds: vec![], sub: 0,
            setup: Setup::default(), run: None, run_gen: 0, ghost: None, show_ghost: true, hold_ghost: false, pending: None, started: None, scrub: 0.0, auto: true,
            panel: true, tune: BTreeMap::new(), rows: HashMap::new(), load_on: false, load_body: String::new(), load_t: 0.0, density: 1.6, nudge: [0.0; 3], use_pose: true,
            limits: Limits::General, tyres: Tyres::Dual, pin: None, vs_pin: false,
            ratings: Ratings::default(), rt_read: Value::Null, rt_text: Default::default(), checks: vec![], checks_for: None, fit_notes: vec![], fit_lines: vec![],
            sheet_src: String::new(), sheet: None, sheet_job: None, sheet_err: None, pick: Pick::default(), plan: None, plan_for: None, sheet_from: String::new(), open_next: vec![] }
    }
}

impl Phys {
    fn load(&self) -> Option<Load> {
        (self.load_on && self.load_t > 0.0 && !self.load_body.is_empty()).then(|| Load { body: self.load_body.clone(), mass: self.load_t * 1000.0, density: self.density.max(0.1), nudge: physics::math::v3(self.nudge[0], self.nudge[1], self.nudge[2]) })
    }
    /// What the report is judged against, and its name.
    fn reference(&self) -> Option<(Arc<Report>, &'static str)> {
        if self.vs_pin { if let Some((r, _)) = &self.pin { return Some((r.clone(), "the pinned snapshot")); } }
        self.base.clone().map(|b| (b, "the item as it is"))
    }
    /// A few words for what is changed here ("load 19.1 t, posed, 2 keys").
    fn describe(&self) -> String {
        let mut v = vec![];
        if let Some(l) = self.var.load.as_ref() { v.push(format!("load {:.1} t", l.mass / 1000.0)); }
        if !self.var.pose.is_empty() { v.push("posed".into()); }
        if !self.var.set.is_empty() { v.push(format!("{} key{} changed", self.var.set.len(), if self.var.set.len() == 1 { "" } else { "s" })); }
        if v.is_empty() { "the item as it is".into() } else { v.join(", ") }
    }
    fn start_run(&mut self, ctx: &egui::Context) {
        let Some(rep) = self.rep.clone() else { return };
        let slot: Arc<Mutex<Option<Run>>> = Default::default();
        let (rig, setup, out, ctx) = (rep.rig.clone(), self.setup.clone(), slot.clone(), ctx.clone());
        std::thread::spawn(move || { let r = physics::sim::run(&rig, &setup); *out.lock().unwrap() = Some(r); ctx.request_repaint(); });
        self.pending = Some((slot, self.gen));
        self.started = Some(Instant::now());
    }
    /// Read the spec sheet named in the box on its own thread (a link is fetched).
    fn start_sheet(&mut self, ctx: &egui::Context) {
        let src = self.sheet_src.trim().trim_matches('"').to_string();
        if src.is_empty() || self.sheet_job.is_some() { return; }
        let slot: Arc<Mutex<Option<Result<Sheet, String>>>> = Default::default();
        let (out, ctx) = (slot.clone(), ctx.clone());
        std::thread::spawn(move || { let r = physics::sheet::read(&src); *out.lock().unwrap() = Some(r); ctx.request_repaint(); });
        self.sheet_job = Some(slot);
        self.sheet_err = None;
    }
}

type Shared = Arc<Mutex<Phys>>;

const PAL: [Color32; 8] = [ACC, ACC2, WARN, ERR, hex(0xb48cff), hex(0x5ad1e6), hex(0xff9f6b), hex(0x9ad34a)];

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// A wheel's fill by its load against an even share: blue light, teal even, amber to red heavy, grey lifted.
fn load_col(load: f64, even: f64) -> Color32 {
    if load <= 1.0 { return BG3; }
    let r = (load / even.max(1.0)) as f32;
    if r < 1.0 { lerp(ACC2, ACC, r) } else if r < 1.6 { lerp(ACC, WARN, (r - 1.0) / 0.6) } else { lerp(WARN, ERR, (r - 1.6) / 0.6) }
}

fn small(s: impl Into<String>) -> RichText { RichText::new(s.into()).size(11.5) }

/// A number as typed: no trailing zeros ("12.5", "33").
fn trim_num(x: f64) -> String { let s = format!("{:.3}", x); s.trim_end_matches('0').trim_end_matches('.').to_string() }

/// The checks against the ratings as a table: figure, now, rating, and a note coloured by how it stands.
fn check_grid(ui: &mut egui::Ui, id: &str, checks: &[Check]) {
    egui::Grid::new(id).num_columns(4).spacing([10.0, 3.0]).striped(true).show(ui, |ui| {
        for h in ["figure", "now", "rating", ""] { ui.label(RichText::new(h).size(10.5).color(DIM)); }
        ui.end_row();
        for c in checks {
            let col = match c.ok { 1 => ACC, -1 => ERR, _ => DIM };
            ui.label(small(&c.label).color(DIM));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(small(&c.now).color(if c.ok == -1 { ERR } else { FG })));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(small(&c.rating).color(DIM)));
            let txt = match c.ok { 1 if c.note.is_empty() => "ok".to_string(), -1 if c.note.is_empty() => "over".to_string(), _ => c.note.clone() };
            ui.label(small(txt).color(col));
            ui.end_row();
        }
    });
}

/// A map from item-frame points to a rect, the points' bounds fitted in with a margin; `flip_x` puts +x on the left (the plan view looks down
/// with the front up, so the item's left is on the screen's left).
struct Fit { c: Pos2, mid: (f64, f64), s: f32, flip_x: bool }
impl Fit {
    fn new(r: Rect, pts: &[(f64, f64)], margin: egui::Vec2, flip_x: bool) -> Fit {
        let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
        for &(a, b) in pts.iter().filter(|p| p.0.is_finite() && p.1.is_finite()) { lo = (lo.0.min(a), lo.1.min(b)); hi = (hi.0.max(a), hi.1.max(b)); }
        if lo.0 > hi.0 { lo = (-1.0, -1.0); hi = (1.0, 1.0); }
        let span = ((hi.0 - lo.0).max(0.5), (hi.1 - lo.1).max(0.5));
        let s = ((r.width() - 2.0 * margin.x).max(10.0) / span.0 as f32).min((r.height() - 2.0 * margin.y).max(10.0) / span.1 as f32);
        Fit { c: r.center(), mid: ((lo.0 + hi.0) / 2.0, (lo.1 + hi.1) / 2.0), s, flip_x }
    }
    fn p(&self, a: f64, b: f64) -> Pos2 {
        let dx = (a - self.mid.0) as f32 * self.s;
        pos2(if self.flip_x { self.c.x - dx } else { self.c.x + dx }, self.c.y - (b - self.mid.1) as f32 * self.s)
    }
}

fn panel(p: &Painter, r: Rect, title: &str) {
    p.rect_filled(r, 5.0, BG0);
    p.text(r.left_top() + vec2(8.0, 6.0), egui::Align2::LEFT_TOP, title, egui::FontId::proportional(10.0), DIM);
}

fn com_mark(p: &Painter, at: Pos2) {
    p.circle_filled(at, 5.5, BG0);
    p.circle_stroke(at, 5.5, Stroke::new(1.5, FG));
    p.line_segment([at - vec2(8.0, 0.0), at + vec2(8.0, 0.0)], Stroke::new(1.0, FG));
    p.line_segment([at - vec2(0.0, 8.0), at + vec2(0.0, 8.0)], Stroke::new(1.0, FG));
}

/// Where the centre of mass was (the reference): a faint ring and a dashed line to where it is now.
fn was_mark(p: &Painter, was: Pos2, now: Pos2) {
    if (was - now).length() < 2.0 { return; }
    p.extend(egui::Shape::dashed_line(&[was, now], Stroke::new(1.0, DIM), 3.0, 3.0));
    p.circle_stroke(was, 5.0, Stroke::new(1.0, DIM));
    p.text(was + vec2(7.0, 7.0), egui::Align2::LEFT_TOP, "was", egui::FontId::proportional(9.0), DIM);
}

/// Looking down, front up: the bodies' centres, the support polygon, each wheel labelled by `loads` and coloured against `refs` (an even share
/// standing, its own standstill load in a run), the centre of mass (and where it was), and (in a run) the acceleration as an arrow from it.
#[allow(clippy::too_many_arguments)]
fn plan(p: &Painter, r: Rect, rig: &Rig, loads: &[f64], refs: &[f64], poly: &[(f64, f64)], com: physics::math::V3, was: Option<physics::math::V3>, accel: Option<(f64, f64)>) {
    panel(p, r, "PLAN  (front up)");
    let mut pts: Vec<(f64, f64)> = rig.wheels.iter().flat_map(|w| { let (hx, hz) = (w.tyre.width / 2.0, w.tyre.radius); [(w.hard.x - hx, w.hard.z - hz), (w.hard.x + hx, w.hard.z + hz)] }).collect();
    pts.extend(rig.bodies.iter().map(|b| (b.com.x, b.com.z)));
    pts.extend(poly.iter().copied());
    pts.push((com.x, com.z));
    if let Some(w) = was { pts.push((w.x, w.z)); }
    let f = Fit::new(r.shrink2(vec2(0.0, 8.0)).translate(vec2(0.0, 6.0)), &pts, vec2(62.0, 22.0), true);
    if poly.len() >= 3 {
        let ring: Vec<Pos2> = poly.iter().map(|&(x, z)| f.p(x, z)).collect();
        p.add(egui::Shape::convex_polygon(ring.clone(), ACC.gamma_multiply(0.06), Stroke::NONE));
        let mut closed = ring.clone(); closed.push(ring[0]);
        p.extend(egui::Shape::dashed_line(&closed, Stroke::new(1.0, ACC.gamma_multiply(0.7)), 5.0, 4.0));
    }
    let heavy = rig.bodies.iter().map(|b| b.mass).fold(1.0, f64::max);
    for b in &rig.bodies {
        let at = f.p(b.com.x, b.com.z);
        let load = b.name == "load" && b.inertia_from == "the load's box";
        let rad = 2.5 + 5.0 * (b.mass / heavy).sqrt() as f32;
        p.circle_stroke(at, rad, Stroke::new(if load { 1.5 } else { 1.0 }, if load { WARN } else { LINE2 }));
        // the load sits on its body's centre: its label goes under its ring (the bodies' go up and right), clear of the other and of the wheels
        if load { p.text(at + vec2(0.0, rad + 2.0), egui::Align2::CENTER_TOP, format!("load {:.1} t", b.mass / 1000.0), egui::FontId::proportional(9.5), WARN); }
        else { p.text(at + vec2(8.0, -2.0), egui::Align2::LEFT_BOTTOM, b.name.clone(), egui::FontId::proportional(9.5), DIM); }
    }
    if let Some(a) = &rig.artic { let c = f.p(a.at.x, a.at.z); p.add(egui::Shape::convex_polygon(vec![c + vec2(0.0, -5.0), c + vec2(5.0, 0.0), c + vec2(0.0, 5.0), c + vec2(-5.0, 0.0)], LINE2, Stroke::NONE)); }
    for (i, w) in rig.wheels.iter().enumerate() {
        let c = f.p(w.hard.x, w.hard.z);
        let sz = vec2((w.tyre.width as f32 * f.s).max(4.0), (2.0 * w.tyre.radius as f32 * f.s).max(5.0));
        let wr = Rect::from_center_size(c, sz);
        let load = loads.get(i).copied().unwrap_or(0.0);
        p.rect_filled(wr, 2.0, load_col(load, refs.get(i).copied().unwrap_or(load)));
        p.rect_stroke(wr, 2.0, Stroke::new(if w.steers { 1.6 } else { 1.0 }, if w.steers { FG } else { LINE2 }), egui::StrokeKind::Middle);
        // a label where there is room for it (a track's stations crowd)
        if sz.y >= 16.0 || rig.wheels.len() <= 8 {
            let txt = if load <= 1.0 { format!("{} lifted", w.label) } else { format!("{} {:.1}", w.label, load / 1000.0) };
            let (al, off) = if w.side > 0.0 { (egui::Align2::RIGHT_CENTER, vec2(-sz.x / 2.0 - 4.0, 0.0)) } else { (egui::Align2::LEFT_CENTER, vec2(sz.x / 2.0 + 4.0, 0.0)) };
            p.text(c + off, al, txt, egui::FontId::proportional(10.0), if load <= 1.0 { ERR } else { FG });
        }
    }
    let cm = f.p(com.x, com.z);
    if let Some(w) = was { was_mark(p, f.p(w.x, w.z), cm); }
    if let Some((ax, ay)) = accel {
        let tip = cm + vec2(-ay as f32, -ax as f32) * 60.0;
        if (tip - cm).length() > 3.0 {
            p.line_segment([cm, tip], Stroke::new(2.0, WARN));
            p.circle_filled(tip, 3.0, WARN);
            p.text(tip + vec2(5.0, 0.0), egui::Align2::LEFT_CENTER, format!("{:.2} g", (ax * ax + ay * ay).sqrt()), egui::FontId::proportional(10.0), WARN);
        }
    }
    com_mark(p, cm);
    p.text(r.right_bottom() - vec2(8.0, 6.0), egui::Align2::RIGHT_BOTTOM, if accel.is_some() { "kN; blue lighter, amber heavier than standing" } else { "kN; blue light, amber heavy; dashed: what it stands on" }, egui::FontId::proportional(9.5), DIM);
}

/// From the side, front right: the ground, the wheels at rest, the centre of mass and its height (and where it was), and the slopes it pitches over on.
fn side(p: &Painter, r: Rect, rep: &Report, was: Option<physics::math::V3>) {
    panel(p, r, "SIDE  (front right)");
    let rig = &rep.rig;
    let g = rep.stance.ground_y;
    let mut pts: Vec<(f64, f64)> = rig.wheels.iter().flat_map(|w| { let h = w.hub_rest(); [(h.z - w.tyre.radius, g), (h.z + w.tyre.radius, h.y + w.tyre.radius)] }).collect();
    pts.extend(rig.bodies.iter().map(|b| (b.com.z, b.com.y)));
    pts.push((rep.stance.com.z, rep.stance.com.y));
    pts.push((rep.stance.com.z, g));
    if let Some(w) = was { pts.push((w.z, w.y)); }
    let f = Fit::new(r.shrink2(vec2(0.0, 8.0)).translate(vec2(0.0, 6.0)), &pts, vec2(30.0, 20.0), false);
    let gy = f.p(0.0, g).y;
    p.line_segment([pos2(r.left() + 6.0, gy), pos2(r.right() - 6.0, gy)], Stroke::new(1.0, LINE2));
    for w in rig.wheels.iter().filter(|w| w.side > 0.0 || rig.wheels.iter().all(|o| o.side <= 0.0)) {
        let h = w.hub_rest();
        p.circle_stroke(f.p(h.z, h.y), (w.tyre.radius as f32 * f.s).max(3.0), Stroke::new(1.0, if w.steers { FG } else { DIM }));
    }
    for b in &rig.bodies {
        let load = b.name == "load" && b.inertia_from == "the load's box";
        p.circle_filled(f.p(b.com.z, b.com.y), if load { 3.5 } else { 2.5 }, if load { WARN } else { LINE2 });
    }
    let c = rep.stance.com;
    let cm = f.p(c.z, c.y);
    p.extend(egui::Shape::dashed_line(&[cm, pos2(cm.x, gy)], Stroke::new(1.0, DIM), 3.0, 3.0));
    p.text(pos2(cm.x + 6.0, (cm.y + gy) / 2.0), egui::Align2::LEFT_CENTER, format!("{:.2} m", rep.stance.h), egui::FontId::proportional(10.0), DIM);
    // the pitch-over lines: from the centre of mass to the front and rear edges of what it stands on
    let zs: Vec<f64> = rep.tip.polygon.iter().map(|q| q.1).collect();
    if let (Some(zf), Some(zb)) = (zs.iter().copied().reduce(f64::max), zs.iter().copied().reduce(f64::min)) {
        for (z, deg) in [(zf, rep.tip.fwd), (zb, rep.tip.back)] {
            if deg <= 0.0 { continue; }
            let e = f.p(z, g);
            p.extend(egui::Shape::dashed_line(&[cm, e], Stroke::new(1.0, ACC.gamma_multiply(0.7)), 4.0, 3.0));
            p.text(e + vec2(0.0, -4.0), if z > c.z { egui::Align2::LEFT_BOTTOM } else { egui::Align2::RIGHT_BOTTOM }, format!("{:.0}°", deg), egui::FontId::proportional(10.0), ACC);
        }
    }
    if let Some(w) = was { was_mark(p, f.p(w.z, w.y), cm); }
    com_mark(p, cm);
}

fn facts(ui: &mut egui::Ui, id: &str, title: &str, f: &[Fact]) {
    if f.is_empty() { return; }
    section_bar(ui, title);
    egui::Grid::new(id).num_columns(3).spacing([14.0, 3.0]).striped(true).show(ui, |ui| {
        for x in f {
            ui.label(small(&x.label).color(DIM));
            ui.label(small(&x.value).color(FG));
            ui.add(egui::Label::new(RichText::new(&x.note).size(10.5).color(DIM)).wrap_mode(egui::TextWrapMode::Wrap));
            ui.end_row();
        }
    });
}

/// A table of plain cells: a header row, then rows; the cells after the first are right-aligned figures.
fn table(ui: &mut egui::Ui, id: &str, head: &[&str], rows: &[Vec<String>]) {
    egui::Grid::new(id).num_columns(head.len()).spacing([12.0, 3.0]).striped(true).show(ui, |ui| {
        for h in head { ui.label(RichText::new(*h).size(10.5).color(DIM)); }
        ui.end_row();
        for row in rows {
            for (i, c) in row.iter().enumerate() {
                let figure = c.trim_start_matches(['-', '+']).starts_with(|ch: char| ch.is_ascii_digit());
                if i == 0 || !figure { ui.label(small(c)); } else { ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(small(c))); }
            }
            ui.end_row();
        }
    });
}

/// What the figures are shown with besides the report: the changes against a reference, and the road-limit check.
struct Extra { changes: Vec<Change>, against: &'static str, road: Option<(Vec<Group>, Limits, Tyres)>, checks: Vec<Check> }

fn figures(ui: &mut egui::Ui, rep: &Report, x: &Extra) {
    let r = &rep.rig;
    if !x.changes.is_empty() {
        section_bar(ui, &format!("Changed from {}", x.against));
        egui::Grid::new("ph-changes").num_columns(4).spacing([12.0, 3.0]).striped(true).show(ui, |ui| {
            for h in ["figure", "before", "now", "change"] { ui.label(RichText::new(h).size(10.5).color(DIM)); }
            ui.end_row();
            for c in &x.changes {
                let d = c.after - c.before;
                let col = match c.verdict() { 1 => ACC, -1 => ERR, _ => FG };
                ui.label(small(&c.label).color(DIM));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(small(format!("{:.*}{}", c.dec, c.before, c.unit)).color(DIM)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(small(format!("{:.*}{}", c.dec, c.after, c.unit))));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(small(format!("{}{:.*}", if d > 0.0 { "+" } else { "" }, c.dec, d)).color(col)));
                ui.end_row();
            }
        });
    }
    facts(ui, "ph-bal", "Balance", &rep.balance);
    ui.add_space(4.0);
    let rows: Vec<Vec<String>> = r.bodies.iter().map(|b| vec![format!("{}{}", b.name, if b.com_from_shapes { " *" } else { "" }), format!("{:.0}", b.mass), format!("{:.2}", b.com.x), format!("{:.2}", b.com.y), format!("{:.2}", b.com.z), b.inertia_from.to_string()]).collect();
    table(ui, "ph-bodies", &["body", "mass kg", "x", "y", "z", "inertia from"], &rows);
    if r.bodies.iter().any(|b| b.com_from_shapes) { ui.label(RichText::new("* no center_of_mass: its centre is its shapes' volume-weighted middle").size(10.0).color(DIM)); }
    if !rep.wheels.is_empty() {
        section_bar(ui, "Wheels");
        let o = |x: Option<f64>, d: usize| x.map_or("-".to_string(), |v| format!("{:.*}", d, v));
        let rows: Vec<Vec<String>> = rep.wheels.iter().map(|w| vec![
            format!("{}{}{}", w.label, if w.steers { "  steers" } else { "" }, if w.driven { "  driven" } else { "" }),
            match w.mount { Mount::Strut => "strut", Mount::Tyre => "tyre", Mount::Track => "track" }.to_string(),
            format!("{:.1}", w.load / 1000.0), format!("{:.1}%", w.share * 100.0), o(w.sag_mm, 0), w.travel_pct.map_or("-".into(), |p| format!("{:.0}%", p)), o(w.room.map(|x| x / 1000.0), 1), o(w.tyre_mm, 0),
        ]).collect();
        table(ui, "ph-wheels", &["wheel", "mount", "load kN", "share", "sag mm", "travel used", "to bump stop kN", "tyre gives mm"], &rows);
        ui.add_space(4.0);
        let rows: Vec<Vec<String>> = rep.lines.iter().map(|(n, l)| vec![n.clone(), format!("{:.1}", l / 1000.0), format!("{:.1} t", l / physics::rig::G / 1000.0)]).collect();
        table(ui, "ph-lines", &["line", "load kN", "mass"], &rows);
    }
    if let Some((groups, lim, tyres)) = &x.road {
        section_bar(ui, "Road limits (NHVR)");
        egui::Grid::new("ph-road").num_columns(5).spacing([12.0, 3.0]).striped(true).show(ui, |ui| {
            for h in ["group", "axles", "load t", "limit t", ""] { ui.label(RichText::new(h).size(10.5).color(DIM)); }
            ui.end_row();
            for g in groups {
                ui.label(small(&g.kind));
                ui.label(small(g.axles.join(", ")).color(DIM));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(small(format!("{:.2}", g.load_t))));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(small(g.limit_t.map_or("-".into(), |l| format!("{:.1}", l))).color(DIM)));
                let (txt, col) = match g.over_t() { Some(o) if o > 0.005 => (format!("over by {:.2} t", o), ERR), Some(o) => (format!("ok, {:.2} t spare", -o), ACC), None => (g.note.clone(), DIM) };
                ui.label(small(txt).color(col)).on_hover_text(&g.note);
                ui.end_row();
            }
        });
        ui.add(egui::Label::new(RichText::new(format!("{}; drive axles on {}. The general figures as this tool knows them (the August 2026 rise taken from the NHVR's notices): confirm with the NHVR before relying on one.", lim.name(), tyres.name())).size(10.0).color(DIM)).wrap_mode(egui::TextWrapMode::Wrap));
    }
    if !x.checks.is_empty() {
        section_bar(ui, "Ratings (maker's sheet)");
        check_grid(ui, "ph-ratings-figs", &x.checks);
    }
    facts(ui, "ph-stab", "Stability and springs", &rep.stability);
    facts(ui, "ph-drive", "Drive", &rep.drive);
    if !rep.gears.is_empty() {
        ui.add_space(4.0);
        let climb = |g: f64| if g.is_finite() { format!("{:.0}%", g) } else { "any".into() };
        if matches!(r.drive, Drive::Wheel(_)) {
            let rows: Vec<Vec<String>> = rep.gears.iter().map(|g| vec![g.name.clone(), format!("{:.0}", g.force / 1000.0), format!("{:.2}", g.per_weight), climb(g.grade_pct), g.limit.to_string()]).collect();
            table(ui, "ph-gears", &["speed", "pull kN", "pull / weight", "climbs", "limit"], &rows);
        } else {
            let rows: Vec<Vec<String>> = rep.gears.iter().map(|g| vec![g.name.clone(), format!("{:.2}", g.ratio), format!("{:.1}", g.overall), format!("{:.0}{}", g.kmh, if g.capped { " (cap)" } else { "" }), format!("{:.0}", g.force / 1000.0), format!("{:.2}", g.per_weight), climb(g.grade_pct), g.limit.to_string()]).collect();
            table(ui, "ph-gears", &["gear", "ratio", "overall", "km/h at rated", "pull kN", "pull / weight", "climbs", "limit"], &rows);
        }
    }
    section_bar(ui, "Flags");
    if rep.flags.is_empty() { ui.label(small("None: the numbers are in the usual ranges.").color(DIM)); }
    for f in &rep.flags { ui.add(egui::Label::new(small(format!("- {}", f)).color(WARN)).wrap_mode(egui::TextWrapMode::Wrap)); }
    ui.add_space(10.0);
}

type Series = Vec<(String, Color32, Vec<f64>)>;

/// One chart: the series against time, the run before faintly behind them, the cursor as a line. Returns the time under the pointer while it is
/// pressed on the chart.
fn chart(ui: &mut egui::Ui, size: egui::Vec2, title: &str, ts: &[f64], series: &Series, ghost: Option<(&[f64], Series)>, cursor: f64) -> Option<f64> {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let p = ui.painter_at(r);
    p.rect_filled(r, 4.0, BG0);
    let plot = Rect::from_min_max(r.min + vec2(40.0, 16.0), r.max - vec2(8.0, 4.0));
    let first = ts.first().copied().unwrap_or(0.0);
    let mut last = ts.last().copied().unwrap_or(1.0);
    if let Some((gt, _)) = &ghost { last = last.max(gt.last().copied().unwrap_or(last)); }
    let (t0, t1) = (first, last.max(first + 1e-3));
    let (mut lo, mut hi) = (0.0f64, f64::MIN);
    for (_, _, v) in series.iter().chain(ghost.iter().flat_map(|g| g.1.iter())) { for &x in v.iter().filter(|x| x.is_finite()) { lo = lo.min(x); hi = hi.max(x); } }
    if hi <= lo { hi = lo + 1.0; }
    if lo < 0.0 && -lo < 0.03 * hi { lo = 0.0; } // a settling wobble below zero is not worth an axis
    let pad = (hi - lo) * 0.06;
    let (lo, hi) = (lo - if lo < 0.0 { pad } else { 0.0 }, hi + pad);
    let tx = |t: f64| plot.left() + ((t - t0) / (t1 - t0)) as f32 * plot.width();
    let vy = |v: f64| plot.bottom() - ((v - lo) / (hi - lo)) as f32 * plot.height();
    for v in [lo, (lo + hi) / 2.0, hi] {
        let y = vy(v);
        p.line_segment([pos2(plot.left(), y), pos2(plot.right(), y)], Stroke::new(1.0, LINE));
        p.text(pos2(plot.left() - 4.0, y), egui::Align2::RIGHT_CENTER, if (hi - lo).abs() < 10.0 { format!("{:.1}", v) } else { format!("{:.0}", v) }, egui::FontId::proportional(9.5), DIM);
    }
    if lo < 0.0 { let y = vy(0.0); p.line_segment([pos2(plot.left(), y), pos2(plot.right(), y)], Stroke::new(1.0, LINE2)); }
    // the title, then a legend (a track's many stations show the first few)
    let mut x = r.left() + 8.0;
    let g = p.layout_no_wrap(title.to_string(), egui::FontId::proportional(10.0), DIM);
    let w = g.size().x;
    p.galley(pos2(x, r.top() + 3.0), g, DIM);
    x += w + 12.0;
    for (i, (name, col, _)) in series.iter().enumerate() {
        if series.len() < 2 { break; }
        if i >= 10 || x > r.right() - 50.0 { p.text(pos2(x, r.top() + 3.0), egui::Align2::LEFT_TOP, format!("+{}", series.len() - i), egui::FontId::proportional(9.5), DIM); break; }
        let g = p.layout_no_wrap(name.clone(), egui::FontId::proportional(9.5), *col);
        let w = g.size().x;
        p.galley(pos2(x, r.top() + 3.5), g, *col);
        x += w + 8.0;
    }
    if ghost.is_some() && x < r.right() - 60.0 { p.text(pos2(r.right() - 8.0, r.top() + 3.0), egui::Align2::RIGHT_TOP, "faint: run before", egui::FontId::proportional(9.0), DIM); }
    let line = |ts: &[f64], v: &[f64], stroke: Stroke| {
        let step = (ts.len() / (plot.width() as usize * 2).max(1)).max(1);
        let pts: Vec<Pos2> = ts.iter().zip(v).step_by(step).filter(|(_, y)| y.is_finite()).map(|(&t, &y)| pos2(tx(t), vy(y))).collect();
        if pts.len() >= 2 { p.add(egui::Shape::line(pts, stroke)); }
    };
    if let Some((gt, gs)) = &ghost { for (_, col, v) in gs { line(gt, v, Stroke::new(1.0, col.gamma_multiply(0.28))); } }
    for (_, col, v) in series { line(ts, v, Stroke::new(1.3, *col)); }
    let cx = tx(cursor.clamp(t0, t1));
    p.line_segment([pos2(cx, plot.top()), pos2(cx, plot.bottom())], Stroke::new(1.0, FG.gamma_multiply(0.6)));
    if resp.is_pointer_button_down_on() || resp.clicked() {
        if let Some(pt) = resp.interact_pointer_pos() { return Some(t0 + ((pt.x - plot.left()) / plot.width()).clamp(0.0, 1.0) as f64 * (t1 - t0)); }
    }
    None
}

fn per_wheel(run: &Run, f: impl Fn(&physics::sim::Sample, usize) -> f64) -> Series {
    run.labels.iter().enumerate().map(|(i, l)| (l.clone(), PAL[i % PAL.len()].gamma_multiply(if i >= PAL.len() { 0.6 } else { 1.0 }), run.samples.iter().map(|s| f(s, i)).collect())).collect()
}

/// A body's pose matrix (column-major 4x4) as a turn and a move.
fn rigid(m: &pose::Mat) -> (physics::math::M3, physics::math::V3) {
    let r = physics::math::M3(std::array::from_fn(|i| std::array::from_fn(|j| m[j * 4 + i] as f64)));
    (r, physics::math::v3(m[12] as f64, m[13] as f64, m[14] as f64))
}

impl App {
    pub(super) fn physics_tab(&mut self, ui: &mut egui::Ui) {
        if self.project()["item"].is_null() { ui.label(RichText::new("   Open or start a vehicle first.").color(DIM)); return; }
        let id = self.project()["itemId"].as_str().unwrap_or("").to_string();
        let sh: Shared = ui.ctx().data_mut(|d| d.get_temp_mut_or_default::<Shared>(egui::Id::unique("physics-tab")).clone());
        let mut guard = sh.lock().unwrap();
        let p = &mut *guard;
        let axes: Vec<pose::PoseAxis> = pose::pose_axes(&self.project()["item"]).into_iter().filter(|a| !a.key.starts_with("susp.")).collect();
        self.physics_refresh(p, &id);
        // a PDF dropped on the window, and a sheet read on its own thread
        if let Some(path) = ui.ctx().data_mut(|d| d.remove_temp::<String>(egui::Id::unique("physics-sheet-drop"))) { p.sheet_src = path; p.panel = true; p.start_sheet(ui.ctx()); }
        if let Some(slot) = p.sheet_job.clone() {
            let done = slot.lock().unwrap().take();
            match done {
                Some(Ok(s)) => { p.pick = physics::sheet::default_pick(&s, &p.item, &p.id); p.sheet = Some(Arc::new(s)); p.plan_for = None; p.sheet_job = None; }
                Some(Err(e)) => { p.sheet_err = Some(e); p.sheet_job = None; }
                None => ui.ctx().request_repaint_after(Duration::from_millis(150)),
            }
        }
        if let Some(s) = p.sheet.clone() {
            let key = (p.gen, p.pick.clone(), p.ratings.clone());
            if p.plan_for.as_ref() != Some(&key) { p.plan = Some(physics::sheet::plan(&s, &p.pick, &p.item, &p.id, &p.tune, &p.ratings)); p.plan_for = Some(key); }
        }
        if let Some((slot, g)) = p.pending.clone() {
            let done = slot.lock().unwrap().take();
            if let Some(r) = done {
                let new = Arc::new(r);
                let same = p.run.as_ref().map_or(false, |o| o.setup.test == new.setup.test);
                if let Some(old) = p.run.take() { if !(p.hold_ghost && p.ghost.is_some()) { p.ghost = (old.setup.test == new.setup.test).then_some(old); } }
                if p.ghost.as_ref().map_or(false, |g| g.setup.test != new.setup.test) && !p.hold_ghost { p.ghost = None; }
                let end = new.samples.last().map_or(0.0, |s| s.t);
                p.scrub = if same { p.scrub.min(end) } else { end };
                p.run = Some(new);
                p.run_gen = g;
                p.pending = None;
            } else { ui.ctx().request_repaint_after(Duration::from_millis(100)); }
        }
        // rerun the shown test once a change has settled (not while a slider is held)
        if p.auto && p.pending.is_none() && p.run.as_ref().map_or(false, |r| !r.samples.is_empty()) && p.run_gen != p.gen {
            if let Some(t) = p.changed_at {
                if t.elapsed() > Duration::from_millis(350) && !ui.input(|i| i.pointer.any_down()) {
                    if let Some(run) = &p.run { p.setup.test = run.setup.test; }
                    p.start_run(ui.ctx());
                } else { ui.ctx().request_repaint_after(Duration::from_millis(120)); }
            }
        }
        let rep = p.rep.clone().unwrap();
        let mut apply = false;
        let mut save_ratings: Option<Ratings> = None;
        let mut save_sheet: Option<(Ratings, Value)> = None;
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            for (i, s) in ["Standing", "Test drive"].iter().enumerate() { tab(ui, &mut p.sub, i, s); }
            let s = &rep.stance;
            let mut parts = vec![format!("{:.0} kg", s.mass), format!("centre of mass {:.2} m up", s.h)];
            if let Some(f) = rep.front_pct { parts.push(format!("front / rear {:.0} / {:.0}", f, 100.0 - f)); }
            parts.push(format!("left / right {:.1} / {:.1}", rep.left_pct, 100.0 - rep.left_pct));
            ui.add_space(4.0);
            ui.label(RichText::new(parts.join("   ·   ")).size(11.0).color(DIM)).on_hover_text("At a standstill on level ground, worked out from the item alone. Wheel loads and tip angles are mechanics; how the game reads the drive keys is an assumption where it was not measured.");
            if !p.var.is_plain() { ui.label(RichText::new(format!("   ·   {}", p.describe())).size(11.0).color(WARN)).on_hover_text("Changed here, not in the item (Tune's Apply writes changed keys into it)"); }
            button_row(ui, |ui| {
                ui.add_space(10.0);
                if ui.button("Copy report").on_hover_text("The figures as Markdown, with what is changed here, the road limits and the last test drive").clicked() {
                    let mut md = rep.markdown();
                    md.push_str(&physics::road::markdown(&rep, p.limits, p.tyres));
                    if let Some((base, _)) = p.reference() { md.push_str(&physics::variant::markdown(&base, &rep, &p.var)); }
                    md.push_str(&physics::ratings::markdown(&p.ratings, &p.checks, physics::ratings::towed(&rep.rig)));
                    if let Some(run) = &p.run {
                        md.push_str(&format!("\n## Test drive: {}\n\n{}\n\n", run.setup.test.name(), run.verdict));
                        for (k, v) in &run.summary { md.push_str(&format!("- {}: {}\n", k, v)); }
                        for n in &run.notes { md.push_str(&format!("- note: {}\n", n)); }
                    }
                    ui.ctx().copy_text(md);
                }
                if ui.selectable_label(p.panel, "Setup").on_hover_text("The spec sheet, ratings, a load, the pose, tuned keys and what to compare against").clicked() { p.panel = !p.panel; }
            });
        });
        ui.add_space(2.0);
        let h = ui.available_height().max(140.0);
        ui.horizontal_top(|ui| {
            if p.panel {
                ui.add_space(8.0);
                ui.allocate_ui_with_layout(vec2(300.0, h), Layout::top_down(Align::Min), |ui| {
                    // both ways, so anything too wide scrolls inside the column rather than pushing the views over
                    egui::ScrollArea::both().id_salt("phys-setup").auto_shrink([false, false]).show(ui, |ui| {
                        ui.set_max_width(288.0);
                        let out = setup::panel(ui, p, &rep, &mut self.pose, &axes);
                        apply = out.apply;
                        save_ratings = out.save_ratings;
                        save_sheet = out.save_sheet;
                    });
                });
                ui.add_space(4.0);
                ui.separator();
            }
            if p.sub == 0 { standing(ui, p, &rep, h); } else { test_drive(ui, p, &rep, h); }
        });
        if let Some(r) = save_ratings {
            let mut proj = self.project().clone();
            if r.is_empty() { if let Some(o) = proj["physics"].as_object_mut() { o.remove("ratings"); o.remove("sheet"); } if proj["physics"].as_object().is_some_and(|o| o.is_empty()) { proj.as_object_mut().map(|o| o.remove("physics")); } }
            else { proj["physics"]["ratings"] = r.to_json(); }
            if proj != *self.project() { drop(guard); self.commit(proj); return; }
        }
        // a sheet's figures: the ratings and the sheet they came from go to the project (one undo step); its keys are already in Tune
        if let Some((r, from)) = save_sheet {
            let mut proj = self.project().clone();
            proj["physics"]["ratings"] = r.to_json();
            proj["physics"]["sheet"] = from;
            let n = p.tune.len();
            drop(guard);
            if proj != *self.project() { self.commit(proj); }
            self.say(format!("Physics: the sheet's ratings are in the project{}", if n > 0 { format!(", and {} key{} in Tune for Apply", n, if n == 1 { "" } else { "s" }) } else { String::new() }), false);
            return;
        }
        if apply && !p.tune.is_empty() {
            let new_item = physics::variant::apply_set(&self.project()["item"], &p.tune);
            let n = p.tune.len();
            let mut proj = self.project().clone();
            proj["item"] = new_item;
            p.tune.clear();
            drop(guard);
            self.commit(proj);
            self.say(format!("Physics: wrote {} key{} into the item (Undo takes {} back)", n, if n == 1 { "" } else { "s" }, if n == 1 { "it" } else { "them" }), false);
        }
    }

    /// Work the reports out again when the item, the changes made here or the pose moved.
    fn physics_refresh(&self, p: &mut Phys, id: &str) {
        let item = &self.project()["item"];
        let new_item = p.id != id || p.item != *item;
        if p.id != id {
            p.run = None; p.ghost = None; p.pending = None; p.tune.clear(); p.rows.clear(); p.pin = None; p.vs_pin = false;
            p.nudge = [0.0; 3]; p.load_t = 0.0; p.load_on = false;
        }
        if new_item {
            p.base = Some(Arc::new(physics::report(item, id)));
            p.knobs = physics::variant::knobs(item, Some(&*self.schema));
            p.beds = physics::variant::beds(item);
            // keys the item now has as tuned (Apply, or an edit elsewhere) are no longer changes
            p.tune.retain(|path, v| item.pointer(path).and_then(|x| x.as_f64()).map_or(true, |x| (x - *v).abs() > 1e-9));
            if p.load_body.is_empty() || p.id != id || !item["body"].as_array().map_or(false, |b| b.iter().any(|x| x["name"] == p.load_body.as_str())) {
                p.load_body = p.beds.first().map(|b| b.body.clone()).or_else(|| item["body"].as_array().and_then(|b| b.last()).and_then(|b| b["name"].as_str()).map(String::from)).unwrap_or_default();
            }
            p.item = item.clone();
            p.id = id.to_string();
        }
        let pose_list: Vec<(String, physics::math::M3, physics::math::V3)> = if p.use_pose && pose::is_posed(&self.pose) {
            let mut v: Vec<_> = pose::body_mats(item, &self.pose).into_iter().filter(|(_, m)| !pose::is_identity(m)).map(|(b, m)| { let (r, t) = rigid(&m); (b, r, t) }).collect();
            v.sort_by(|a, b| a.0.cmp(&b.0));
            v
        } else { vec![] };
        let var = Variant { set: p.tune.clone(), load: p.load(), pose: pose_list };
        if new_item || p.rep.is_none() || var != p.var {
            p.rep = if var.is_plain() { p.base.clone() } else { Some(Arc::new(physics::variant::report(item, id, &var))) };
            p.var = var;
            p.gen += 1;
            p.changed_at = Some(Instant::now());
        }
        // the ratings live in the project: read them again when it changes them (a save, an undo, another item)
        let from = &self.project()["physics"]["sheet"];
        p.sheet_from = from["title"].as_str().map_or(String::new(), |t| format!("{}{}", t, from["picked"].as_str().map_or(String::new(), |k| format!(" ({})", k))));
        let stored = self.project()["physics"]["ratings"].clone();
        if stored != p.rt_read {
            p.ratings = Ratings::from_json(&stored);
            for (i, k) in physics::ratings::KEYS.iter().enumerate() { p.rt_text[i] = p.ratings.get(k).map_or(String::new(), |x| trim_num(x / 1000.0)); }
            p.rt_read = stored;
        }
        let key = (p.gen, p.ratings.clone(), (p.density * 1000.0) as u64);
        if p.checks_for.as_ref() != Some(&key) {
            p.checks = physics::ratings::checks(item, id, &p.var, &p.ratings, p.density);
            p.checks_for = Some(key);
        }
    }
}

fn extra(p: &Phys, rep: &Report) -> Extra {
    let (changes, against) = match p.reference() { Some((b, name)) if !Arc::ptr_eq(&b, p.rep.as_ref().unwrap()) => (physics::report::changes(&b, rep), name), Some((_, name)) => (vec![], name), None => (vec![], "") };
    let road = physics::road::applies(&rep.rig).then(|| (physics::road::groups(rep, p.limits, p.tyres), p.limits, p.tyres));
    Extra { changes, against, road, checks: p.checks.clone() }
}

fn standing(ui: &mut egui::Ui, p: &mut Phys, rep: &Report, h: f32) {
    let x = extra(p, rep);
    let was = p.reference().map(|(b, _)| b.stance.com).filter(|c| (*c - rep.stance.com).len() > 0.005);
    ui.add_space(8.0);
    let w = (ui.available_width() * 0.4).clamp(220.0, 520.0);
    ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::Min), |ui| {
        let ph = if rep.rig.wheels.is_empty() { h - 8.0 } else { ((h - 14.0) * 0.6).max(100.0) };
        let (r, _) = ui.allocate_exact_size(vec2(w, ph), Sense::hover());
        let even = vec![rep.stance.loads.iter().sum::<f64>() / rep.stance.loads.len().max(1) as f64; rep.stance.loads.len()];
        plan(&ui.painter_at(r), r, &rep.rig, &rep.stance.loads, &even, &rep.tip.polygon, rep.stance.com, was, None);
        if !rep.rig.wheels.is_empty() {
            ui.add_space(4.0);
            let (r, _) = ui.allocate_exact_size(vec2(w, (h - ph - 14.0).max(60.0)), Sense::hover());
            side(&ui.painter_at(r), r, rep, was);
        }
    });
    ui.add_space(10.0);
    let rw = ui.available_width();
    ui.allocate_ui_with_layout(vec2(rw, h), Layout::top_down(Align::Min), |ui| {
        egui::ScrollArea::both().id_salt("phys-figs").auto_shrink([false, false]).show(ui, |ui| { ui.set_max_width(rw - 14.0); figures(ui, rep, &x); });
    });
}

fn test_drive(ui: &mut egui::Ui, p: &mut Phys, rep: &Report, h: f32) {
    let rig = &rep.rig;
    ui.add_space(8.0);
    ui.allocate_ui_with_layout(vec2(250.0, h), Layout::top_down(Align::Min), |ui| {
        egui::ScrollArea::vertical().id_salt("phys-ctl").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(240.0);
            ui.horizontal_wrapped(|ui| {
                for t in Test::ALL { if ui.selectable_label(p.setup.test == t, t.name()).clicked() { p.setup.test = t; } }
            });
            ui.add(egui::Label::new(RichText::new(p.setup.test.help()).size(10.5).color(DIM)).wrap_mode(egui::TextWrapMode::Wrap));
            ui.add_space(4.0);
            let t = p.setup.test;
            egui::Grid::new("ph-setup").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                if matches!(t, Test::Brake | Test::Turn) { ui.label(small("from").color(DIM)); ui.add(egui::DragValue::new(&mut p.setup.speed_kmh).range(1.0..=250.0).speed(0.5).suffix(" km/h")); ui.end_row(); }
                if t == Test::Turn {
                    ui.label(small("steering").color(DIM)).on_hover_text("A share of full lock, left positive (a tracked machine: how far the inside belt slows; 1 counter-rotates it)");
                    ui.add(egui::Slider::new(&mut p.setup.steer, -1.0..=1.0).max_decimals(2)); ui.end_row();
                }
                if t == Test::Climb { ui.label(small("grade").color(DIM)); ui.add(egui::DragValue::new(&mut p.setup.grade_pct).range(0.0..=200.0).speed(0.5).suffix(" %")); ui.end_row(); }
                if matches!(t, Test::Launch | Test::Turn | Test::Climb) { ui.label(small("run for").color(DIM)); ui.add(egui::DragValue::new(&mut p.setup.secs).range(2.0..=120.0).speed(0.5).suffix(" s")); ui.end_row(); }
                ui.label(small("ground grip").color(DIM)).on_hover_text("A multiple of the tyres' own friction (1 = the tyre keys alone)");
                ui.add(egui::DragValue::new(&mut p.setup.ground_mu).range(0.05..=3.0).speed(0.01).max_decimals(2)); ui.end_row();
            });
            ui.add_space(6.0);
            if rig.wheels.is_empty() { ui.label(small("It has no wheels or tracks to stand on.").color(DIM)); return; }
            if let Some(t0) = p.started.filter(|_| p.pending.is_some()) {
                ui.horizontal(|ui| { ui.spinner(); ui.label(small(format!("running, {:.1} s", t0.elapsed().as_secs_f32())).color(DIM)); });
            } else if primary(ui, &format!("Run {}", t.name().to_lowercase())).clicked() {
                p.start_run(ui.ctx());
            }
            if let Some(run) = p.run.clone() {
                ui.add_space(6.0);
                ui.label(RichText::new(run.setup.test.name()).size(10.5).color(DIM).strong());
                ui.add(egui::Label::new(RichText::new(&run.verdict).size(12.5).color(FG)).wrap_mode(egui::TextWrapMode::Wrap));
                if p.run_gen != p.gen && p.pending.is_none() { ui.label(small(if p.auto { "Changed since this run: it runs again when you let go." } else { "Changed since this run: run it again." }).color(WARN)); }
                let ghost = p.ghost.clone().filter(|g| p.show_ghost && g.setup.test == run.setup.test);
                ui.add_space(4.0);
                // a figure on one line when it fits (its value to the right), else its label over its value: a narrow value column wrapped
                // "363.1 kN of 363.1 kN" over three lines
                for (i, (k, v)) in run.summary.iter().enumerate() {
                    let before = ghost.as_ref().and_then(|g| g.summary.iter().find(|x| &x.0 == k)).map(|x| x.1.clone()).filter(|b| b != v);
                    let kw = ui.painter().layout_no_wrap(k.clone(), egui::FontId::proportional(11.0), DIM).size().x;
                    let vw = ui.painter().layout_no_wrap(v.clone(), egui::FontId::proportional(11.5), FG).size().x;
                    let row = egui::Frame::NONE.fill(if i % 2 == 0 { BG.gamma_multiply(0.6) } else { Color32::TRANSPARENT }).corner_radius(3.0).inner_margin(egui::Margin::symmetric(4, 2));
                    row.show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if kw + vw + 14.0 <= ui.available_width() {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(k).size(11.0).color(DIM));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(small(v)));
                            });
                        } else {
                            ui.label(RichText::new(k).size(11.0).color(DIM));
                            ui.add(egui::Label::new(small(v)).wrap_mode(egui::TextWrapMode::Wrap));
                        }
                        if let Some(b) = before { ui.add(egui::Label::new(RichText::new(format!("was {}", b)).size(10.0).color(DIM)).wrap_mode(egui::TextWrapMode::Wrap)); }
                    });
                }
                if let Some(g) = &ghost { if g.verdict != run.verdict { ui.add(egui::Label::new(RichText::new(format!("Run before: {}", g.verdict)).size(10.5).color(DIM)).wrap_mode(egui::TextWrapMode::Wrap)); } }
                for n in &run.notes { ui.add(egui::Label::new(RichText::new(n).size(10.5).color(DIM)).wrap_mode(egui::TextWrapMode::Wrap)); }
            }
        });
    });
    ui.add_space(8.0);
    let Some(run) = p.run.clone() else {
        ui.add(egui::Label::new(RichText::new("Pick a test and run it. The machine runs on flat, even test ground with the grip set here; the charts and the plan follow the run, and a click on a chart moves through it. Change something in Setup and it runs again, the run before drawn faintly behind.").size(11.0).color(DIM)).wrap_mode(egui::TextWrapMode::Wrap));
        return;
    };
    if run.samples.is_empty() { return; }
    let ghost = p.ghost.clone().filter(|g| p.show_ghost && g.setup.test == run.setup.test && !g.samples.is_empty());
    let ts: Vec<f64> = run.samples.iter().map(|s| s.t).collect();
    let gts: Vec<f64> = ghost.as_ref().map_or(vec![], |g| g.samples.iter().map(|s| s.t).collect());
    let avail = ui.available_width();
    let show_plan = avail > 560.0;
    let plan_w = if show_plan { (avail * 0.3).clamp(170.0, 320.0) } else { 0.0 };
    let cw = (avail - plan_w - 16.0).max(200.0);
    let i = ts.partition_point(|&t| t < p.scrub).min(ts.len() - 1);
    let s = &run.samples[i];
    ui.allocate_ui_with_layout(vec2(cw, h), Layout::top_down(Align::Min), |ui| {
        let ch = ((h - 44.0) / 3.0 - 4.0).max(46.0);
        let t = run.setup.test;
        let motion = |run: &Run| -> Series {
            if t == Test::Tilt {
                vec![("ground".into(), ACC, run.samples.iter().map(|s| s.tilt).collect()), ("roll".into(), WARN, run.samples.iter().map(|s| s.roll.abs()).collect())]
            } else if t == Test::Turn {
                vec![("km/h".into(), ACC, run.samples.iter().map(|s| s.speed * 3.6).collect()), ("lateral g x 10".into(), WARN, run.samples.iter().map(|s| s.ay.abs() * 10.0).collect()), ("roll".into(), ACC2, run.samples.iter().map(|s| s.roll.abs()).collect())]
            } else {
                vec![("km/h".into(), ACC, run.samples.iter().map(|s| s.speed * 3.6).collect())]
            }
        };
        let gh = |f: &dyn Fn(&Run) -> Series| ghost.as_ref().map(|g| (gts.as_slice(), f(g)));
        let title = match t { Test::Tilt => "TILT  (degrees)", Test::Turn => "SPEED, LATERAL g x 10, ROLL", _ => "SPEED  (km/h)" };
        let mut hit = chart(ui, vec2(cw, ch), title, &ts, &motion(&run), gh(&motion), p.scrub);
        ui.add_space(4.0);
        let loads = |r: &Run| per_wheel(r, |s, i| s.load.get(i).copied().unwrap_or(0.0) / 1000.0);
        hit = hit.or(chart(ui, vec2(cw, ch), "WHEEL LOADS  (kN)", &ts, &loads(&run), gh(&loads), p.scrub));
        ui.add_space(4.0);
        let third = |r: &Run| -> Series { match t {
            Test::Settle | Test::Tilt => per_wheel(r, |s, i| s.travel.get(i).copied().unwrap_or(0.0) * 100.0),
            Test::Turn => per_wheel(r, |s, i| s.slip_angle.get(i).copied().unwrap_or(0.0)),
            _ => per_wheel(r, |s, i| s.slip.get(i).copied().unwrap_or(0.0) * 100.0),
        } };
        let title3 = match t { Test::Settle | Test::Tilt => "SPRING TRAVEL USED  (%)", Test::Turn => "SLIP ANGLE  (degrees)", _ => "WHEEL SLIP  (%)" };
        hit = hit.or(chart(ui, vec2(cw, ch), title3, &ts, &third(&run), gh(&third), p.scrub));
        if let Some(t) = hit { p.scrub = t; }
        let gear = if s.gear < 0 { "R".to_string() } else { s.gear.to_string() };
        let mut line = format!("t {:.2} s    {:.1} km/h    ax {:.2} g    ay {:.2} g    pitch {:.1}°    roll {:.1}°", s.t, s.speed * 3.6, s.ax, s.ay, s.pitch, s.roll);
        if matches!(rig.drive, Drive::Road(_)) { line.push_str(&format!("    gear {}    {:.0} rpm", gear, s.rpm)); }
        line.push_str(&format!("    throttle {:.0}%    brake {:.0}%", s.throttle * 100.0, s.brake * 100.0));
        if s.steer_deg.abs() > 0.05 { line.push_str(&format!("    steer {:.1}°", s.steer_deg)); }
        if t == Test::Tilt { line.push_str(&format!("    ground {:.1}°", s.tilt)); }
        ui.add_space(3.0);
        ui.add(egui::Label::new(RichText::new(line).size(10.5).color(FG)).wrap_mode(egui::TextWrapMode::Wrap));
    });
    if show_plan {
        ui.add_space(8.0);
        let (r, _) = ui.allocate_exact_size(vec2(plan_w, h - 8.0), Sense::hover());
        plan(&ui.painter_at(r), r, rig, &s.load, &run.static_loads, &rep.tip.polygon, rep.stance.com, None, Some((s.ax, s.ay)));
    }
}
