//! Dirt Town Mod Suite, native window (egui + OpenGL): the port away from the Tauri webview. The same backend (`server`, `check`, `project`,
//! `mesh`) runs in-process: the screen talks to it through `server::handle`, with the very JSON API the web UI used, so open, save, export,
//! settings and the checker are not rewritten. Layout and tokens mirror web/index.html and web/app.css.
mod dialogs;
mod audio;
mod bodytools;
mod rigview;
mod dock;
mod panels;
mod righelp;
mod jsonedit;
mod controls;
mod pads;
mod shapes;
mod driver;
mod updates;
mod modinfo;
mod outliner;
mod forms;
mod graph;
mod luau;
mod groups;
mod overlays;
mod paint;
mod pose;
mod rams;
mod scripts;
mod stats;
mod toolview;
mod complete;
mod console;
mod templates;
mod sim;
mod tune;
mod theme;
mod ui;
mod viewport;
#[cfg(test)]
mod tests;

use crate::server;
use eframe::egui::{self, Align, Color32, CursorIcon, Layout, RichText, Sense, Stroke, ViewportCommand};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use theme::*;
use crate::server::Method;
use ui::*;
use viewport::{Camera, Scene, SharedGl};

pub fn run(file: Option<String>) -> Result<(), String> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1360.0, 840.0]).with_min_inner_size([760.0, 480.0]).with_decorations(crate::settings::system_title_bar(&crate::settings::Settings::load())).with_title("Dirt Town Mod Suite"),
        depth_buffer: 24,
        ..Default::default()
    };
    eframe::run_native("Dirt Town Mod Suite", opts, Box::new(move |cc| {
        theme::fonts(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx);
        let mut app = App::new(cc);
        if let Some(f) = &file { app.open_now(f); }
        Ok(Box::new(app))
    })).map_err(|e| e.to_string())
}

/// A drag of one of the move gizmo's arrows: which marker, which axis, where it started and how far along the axis the pointer began.
#[derive(Clone, Debug)]
struct Gz { table: &'static str, index: usize, axis: usize, start: viewport::V3, t0: f32 }

/// A binding being captured in the Controls window: which control and device, which of its two slots, and for an axis how far along it is.
struct Cap { index: usize, dev: usize, slot: usize, stage: u8, first: Option<controls::Got>, typed: String, stick_dev: usize }

/// A connection the user dragged in the graph that fits more than one input: the choices wait in a small window.
struct PendingLink { at: egui::Pos2, title: String, cands: Vec<graph::Cand> }

/// One request to the backend, in-process: the JSON the web UI used to fetch over HTTP.
pub fn call(st: &Mutex<server::State>, m: Method, url: &str, body: &Value) -> Result<Value, String> {
    let bytes = if body.is_null() { vec![] } else { serde_json::to_vec(body).unwrap_or_default() };
    let (code, _, out) = server::handle(st, &m, url, &bytes);
    let v: Value = serde_json::from_slice(&out).unwrap_or(Value::Null);
    tracing::debug!(target: "api", "{:?} {} -> {}", m, url, code);
    if code >= 400 { let e = v["error"].as_str().unwrap_or("the request failed").to_string(); tracing::warn!(target: "api", "{} failed ({}): {}", url, code, e); Err(e) } else { Ok(v) }
}

/// Work that can take a while (Blender, the packer) runs on a thread; its answer comes back through a channel.
enum JobKind { Open, Export, State, Rescan, Install }
struct Job { kind: JobKind, rx: mpsc::Receiver<Result<Value, String>>, label: String }

struct App {
    st: Arc<Mutex<server::State>>,
    state: Value, // the last /api/state: project, findings, items, path, settings
    scene: Scene,
    cam: Camera,
    sel: Option<usize>,
    msel: std::collections::BTreeSet<usize>,
    notes: Vec<String>,
    pads: pads::Pads,
    pads_key: Option<(usize, usize, usize, u8)>,
    script_find: String,
    script_hit: Option<(usize, usize)>,
    color_mode: usize,
    last_color_mode: usize,
    shape_sel: Option<(usize, usize)>,
    shape_mode: usize,
    /// Index into `PICK_MODES`.
    pick_mode: usize,
    /// Tool windows sit in the 3D view's slot (Tools menu), and where that slot was last drawn.
    dock_tools: bool,
    view_rect: Option<egui::Rect>,
    shape_drag: Option<shapes::Drag>,
    /// Shapes picked (Ctrl+click) along with the main one, and where each stood when a drag began.
    shape_extra: Vec<(usize, usize)>,
    shape_extra0: Vec<((usize, usize), Value)>,
    marquee: Option<(egui::Pos2, egui::Pos2)>,
    driver_open: bool,
    console: console::State,
    /// Draw the parts the item leaves out for a tool its coupler or bracket pins (the excavator's bucket), so Pose shows the tool on the machine.
    show_tool: bool,
    /// The item of this mod previewed pinned on the machine (its id; empty for none), and its loaded model.
    tool_id: String,
    tool: Option<toolview::ToolPreview>,
    tool_uploaded: Option<(String, u64)>,
    /// The previewed tool is picked (clicked in the view): drawn highlighted, with its card in Properties. And last frame's matrices of its parts, for picking.
    tool_sel: bool,
    rename_memo: crate::rename::Memo,
    /// The camera as the selected row's owner body sees it: the body's pose matrix when the machine is posed (so handles and picks work where the pose put the part), else the ordinary camera.
    edit_cam: Camera,
    /// Bodies whose collision shapes the view leaves undrawn (set from the outliner's menu; not saved).
    shapes_off: std::collections::HashSet<String>,
    tool_mats_last: Vec<pose::Mat>,
    driver_notes: Vec<String>,
    upd: updates::State,
    pending_version: String,
    show_left: bool,
    show_right: bool,
    show_left_out: bool,
    auto_dlg: Option<modinfo::AutoDlg>,
    conv_open: bool,
    new_item: Option<modinfo::NewItem>,
    confirm: Option<modinfo::Confirm>,
    open_mode: dialogs::OpenMode,
    doc_dirty: HashMap<usize, bool>,
    new_vehicle: Option<(u8, usize)>,
    library_open: bool,
    out_open: HashSet<String>,
    out_closed: HashSet<String>,
    out_init: String,
    out_reveal: Option<usize>,
    new_body: Option<outliner::NewBody>,
    filter: String,
    ltab: usize,
    dtab: usize,
    rtab: usize,
    gl: SharedGl,
    /// The model the view draws (the machine's vertices, then a previewed tool's): built again when the scene's generation or the tool changes.
    uploaded: u64,
    soup: std::sync::Arc<Vec<f32>>,
    /// Counts the soups built: the GL side fills its buffer again when this differs from the one it holds.
    soup_n: u64,
    gen: u64,
    dock_open: bool,
    dirty: bool,
    undo: Vec<Value>,
    redo: Vec<Value>,
    notice: Option<(String, bool, Instant)>,
    job: Option<Job>,
    dialog: Option<dialogs::Browser>,
    settings_open: bool,
    export_report: Option<Value>,
    last_export: String,
    schema: Arc<Value>,
    last_commit: Instant,
    show: overlays::Show,
    pick: Option<forms::PickReq>,
    gview: graph::View,
    pose: HashMap<String, f64>,
    sim_on: bool,
    pose_cache: Option<PoseCache>,
    outl_cache: Option<outliner::OutlCache>,
    prof_acc: std::cell::RefCell<HashMap<&'static str, f64>>,
    prof_n: u32,
    tpl: Option<templates::Tpl>,
    sim_state: sim::SimState,
    aud: audio::State,
    ctl_open: bool,
    ctl_cap: Option<Cap>,
    ctl_auto: bool,
    scripts_open: bool,
    /// The field the Scripts window's Data tab edits as JSON, and whether that tab (rather than a script) is shown.
    json_edit: Option<jsonedit::JsonEdit>,
    json_mode: bool,
    /// The Save layout dialog's name while it is open.
    layout_save: Option<String>,
    /// The dock area's layout (taken while it is drawn), and the text last saved to dock.json.
    dock: Option<egui_dock::DockState<dock::Pane>>,
    /// The Rig panel's selected row: (table, index), or ("handed", 0) for the frames and hubs list.
    rig_sel: Option<(String, usize)>,
    /// The Rig panel's row problems and what they were worked out from (the rig, the part count, the frame and hub counts).
    rig_probs: Option<((Value, usize, usize, usize), std::rc::Rc<HashMap<(String, usize), Vec<String>>>)>,
    /// The Rig panel's suggested rows and what they were worked out from (the rig, the part count, the scene).
    rig_sugg: Option<((Value, usize, u64), std::rc::Rc<Vec<(String, Value)>>)>,
    /// The View is in its own OS window (Panels → View in its own window), to put on a second screen; its pane in the dock holds a placeholder meanwhile.
    view_out: bool,
    /// The View window's place as last saved and as it is now, and the place it was opened at.
    view_win: dock::ViewWin, view_saved: dock::ViewWin, view_start: Option<Option<(egui::Pos2, egui::Vec2)>>,
    /// Panes asked to go into windows of their own this frame (a tab's Open in its own window, or a tab let go outside the main window), the place each
    /// popped-out window opened at, and a popped-out pane to bring to the front.
    /// The tab being dragged (this frame), whether the pointer was outside the main window then, and the tab let go this frame.
    tab_drag: Option<dock::Pane>, tab_drag_out: bool, tab_drag_at: Option<egui::Pos2>, tab_drop: Option<dock::Pane>,
    pop_req: Vec<dock::Pane>, pop_start: HashMap<dock::Pane, Option<(egui::Pos2, egui::Vec2)>>, focus_req: Option<dock::Pane>,
    dock_saved: String,
    script_cur: Option<String>,
    script_disk: HashMap<String, String>,
    stat_closed: std::collections::HashSet<String>,
    sound_cache: Option<(String, Option<u64>)>,
    posed_mats: Vec<pose::Mat>,
    right_w: f32,
    left_w: f32,
    dock_h: f32,
    layout_saved: crate::settings::Layout,
    /// Raised by Reset layout: the side and bottom panels get new ids, so egui forgets the sizes it kept for them.
    layout_epoch: u32,
    prop_row: Option<(String, usize)>,
    pending_link: Option<PendingLink>,
    gz: Option<Gz>,
    jh: Option<overlays::Handle>,
    hot_handle: Option<usize>,
    view_aspect: f32,
    want_frame: bool,
}

const DOCK_TABS: [&str; 8] = ["Signals", "Audio", "Paint", "Joints", "Drive", "Controls", "Extras", "Rig"];
/// A menu button whose menu stays open while switches in it are clicked (it closes on a click outside it or Esc), so several can be set in one visit.
fn stay_open_menu(ui: &mut egui::Ui, label: egui::WidgetText, content: impl FnOnce(&mut egui::Ui)) {
    let cfg = egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    egui::containers::menu::MenuButton::new(label).config(cfg).ui(ui, content);
}

/// The posed bodies, part matrices and part origins, kept while the project, rig, pose and scene stay as they are.
struct PoseCache { lay: bool, gen: u64, pose: HashMap<String, f64>, proj: Value, rig: Value, out: (HashMap<String, pose::Mat>, Vec<pose::Mat>, Vec<viewport::Obj>) }

fn cached_miss(c: &Option<PoseCache>, lay: bool, gen: u64, pose: &HashMap<String, f64>, proj: &Value, rig: &Value) -> bool {
    !c.as_ref().map_or(false, |c| c.lay == lay && c.gen == gen && c.pose == *pose && c.proj == *proj && c.rig == *rig)
}

/// What a click in the view may pick: everything (the default), or one kind of thing, so a hose, a joint or a plane can be grabbed without the model or a shape in the way.
const PICK_MODES: [&str; 9] = ["Everything", "Parts", "Shapes", "Joints", "Rams", "Hoses", "Planes", "Points", "Panels"];

/// Whether pick mode `mode` takes a marker of that table.
fn mode_takes_marker(mode: usize, table: &str) -> bool {
    match mode {
        0 => true,
        3 => table == "joint",
        4 => table == "pin",
        5 => table == "hose" || table == "hose_to",
        6 => table == "plane",
        8 => table == "panel",
        7 => !matches!(table, "joint" | "pin" | "hose" | "hose_to" | "plane"),
        _ => false,
    }
}

/// A tool window (Scripts, Controls, Driver rigging) docked: pinned over the 3D view's own slot, not movable or resizable. `None` leaves it floating.
fn tool_win(w: egui::Window<'_>, docked: Option<egui::Rect>) -> egui::Window<'_> {
    match docked { Some(r) => w.fixed_rect(r).movable(false).resizable(false), None => w }
}

const RIGHT_TABS: [&str; 3] = ["Properties", "Mod Info", "Export"];

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> App {
        let gl: SharedGl = Default::default();
        if let Some(g) = &cc.gl {
            match viewport::Gl::new(g.clone()) { Ok(v) => *gl.lock().unwrap() = Some(v), Err(e) => tracing::error!(target: "viewport", "{}", e) }
        }
        let st = Arc::new(Mutex::new(crate::new_state()));
        let state = call(&st, Method::Get, "/api/state", &Value::Null).unwrap_or(Value::Null);
        let lay = crate::settings::Layout::load();
        App { st, state, scene: Scene::default(), cam: Camera::new(), sel: None, msel: Default::default(), notes: vec![], pads: pads::Pads::new(), pads_key: None, script_find: String::new(), script_hit: None, color_mode: 0, last_color_mode: 0, shape_sel: None, shape_mode: 0, shape_drag: None, dock_tools: lay.dock_tools, view_rect: None, pick_mode: 0, shape_extra: vec![], shape_extra0: vec![], marquee: None, driver_open: false, console: Default::default(), show_tool: false, tool_id: String::new(), tool: None, tool_uploaded: None, tool_sel: false, rename_memo: Default::default(), edit_cam: Camera::new(), shapes_off: Default::default(), tool_mats_last: vec![], driver_notes: vec![], upd: updates::State::default(), pending_version: String::new(), show_left: lay.left, show_right: lay.right, show_left_out: false, auto_dlg: None, conv_open: false, new_item: None, confirm: None, open_mode: dialogs::OpenMode::Normal, doc_dirty: HashMap::new(), new_vehicle: None, library_open: false, out_open: HashSet::new(), out_closed: HashSet::new(), out_init: String::new(), out_reveal: None, new_body: None, filter: String::new(), ltab: 0, dtab: 0, rtab: 0, gl, uploaded: u64::MAX, soup: Default::default(), soup_n: 0, gen: 0, dock_open: lay.dock,
              dirty: false, undo: vec![], redo: vec![], notice: None, job: None, dialog: None, settings_open: false, json_edit: None, json_mode: false, layout_save: None, dock: Some(dock::load()), rig_sel: None, rig_probs: None, rig_sugg: None, view_out: dock::view_load().out, view_win: dock::view_load(), view_saved: dock::view_load(), view_start: None, tab_drag: None, tab_drag_out: false, tab_drag_at: None, tab_drop: None, pop_req: vec![], pop_start: HashMap::new(), focus_req: None, dock_saved: String::new(), export_report: None, last_export: String::new(), schema: Arc::new(server::schema()), last_commit: Instant::now(), show: overlays::Show::default(), pick: None, jh: None, hot_handle: None, gview: graph::View::default(), pose: HashMap::new(), sim_on: false, pose_cache: None, outl_cache: None, prof_acc: Default::default(), prof_n: 0, tpl: None, sim_state: Default::default(), aud: audio::State::new(), ctl_open: false, ctl_cap: None, ctl_auto: true, scripts_open: false, script_cur: None, script_disk: HashMap::new(), stat_closed: Default::default(), sound_cache: None, posed_mats: vec![], right_w: lay.right_w, left_w: lay.left_w, dock_h: lay.dock_h, layout_saved: lay, layout_epoch: 0, prop_row: None, pending_link: None, gz: None, view_aspect: 1.6, want_frame: false }
    }

    // ---- state ----
    fn api(&self, m: Method, url: &str, body: &Value) -> Result<Value, String> { call(&self.st, m, url, body) }
    fn project(&self) -> &Value { &self.state["project"] }
    fn path(&self) -> Option<String> { self.state["path"].as_str().map(|s| s.to_string()) }
    fn name(&self) -> String {
        let p = self.project();
        [&p["item"]["name"], &p["name"]].iter().filter_map(|v| v.as_str()).find(|s| !s.is_empty()).unwrap_or("Untitled").to_string()
    }
    fn say(&mut self, msg: impl Into<String>, error: bool) { let msg = msg.into(); if error { tracing::warn!(target: "ui", "{}", msg) } else { tracing::info!(target: "ui", "{}", msg) } self.notice = Some((msg, error, Instant::now())); }
    fn counts(&self) -> (usize, usize) {
        let f = self.state["findings"].as_array().map(|a| a.as_slice()).unwrap_or(&[]);
        let e = f.iter().filter(|x| x["level"] == "error").count();
        (e, f.len() - e)
    }

    fn refresh(&mut self) {
        match self.api(Method::Get, "/api/state", &Value::Null) { Ok(v) => self.state = v, Err(e) => self.say(e, true) }
    }

    /// Rebuild the drawn scene from the backend's (after an open, an item switch or a re-scene).
    fn reload_scene(&mut self, frame: bool) {
        // a number no scene has had: the view uploads the model again only when it changes, and a scene bumps its own number when it is recoloured, so
        // counting reloads alone could hand a new project the number the old one had reached (and the view kept drawing the old model under the new rows)
        self.gen = self.gen.max(self.scene.generation) + 1;
        let (scene, geom) = { let s = self.st.lock().unwrap(); (s.scene.clone(), s.geom.clone()) };
        let xf = viewport::Xf::for_scene(&scene, self.project());
        self.scene = Scene::build_xf(&scene, &geom, self.gen, xf);
        self.sel = None;
        self.prop_row = None;
        self.want_frame = frame;
    }

    /// Keep the previewed tool in step with the pick: load it when chosen, drop it when it no longer fits the open item, rebuild it after a reload of the scene.
    fn tool_sync(&mut self) {
        if self.tool_id.is_empty() { self.tool = None; self.tool_sel = false; return; }
        let carrier = self.project()["item"].clone();
        let st = self.st.lock().unwrap();
        let Some(choice) = toolview::choices(&st, &carrier).into_iter().find(|c| c.id == self.tool_id) else { drop(st); self.tool_id.clear(); self.tool = None; return };
        if self.tool.as_ref().map_or(true, |t| t.id != self.tool_id || t.scene.generation != self.scene.generation) { self.tool = toolview::ToolPreview::load(&st, &choice, self.scene.generation); }
    }

    fn loaded(&mut self, state: Value) {
        if let Some(n) = state["notes"].as_array() { self.notes = n.iter().filter_map(|x| x.as_str().map(String::from)).collect(); } else { self.notes.clear(); }
        self.state = state;
        self.conv_open = self.state["project"]["conversion"].is_object();
        self.dirty = false;
        self.undo.clear();
        self.redo.clear();
        self.gview = graph::View::default();
        self.pose.clear();
        self.script_disk.clear();
        self.aud.clear();
        self.shape_sel = None;
        self.ctl_cap = None;
        self.script_cur = None;
        self.reload_scene(true);
        let (e, w) = self.counts();
        self.say(format!("Opened {}: {} parts, {} errors, {} warnings", self.name(), self.scene.objects.len(), e, w), e > 0);
    }

    /// Open a file or folder on the spot (start-up and tests); the menu goes through `start_open` and a thread.
    fn open_now(&mut self, path: &str) {
        match self.api(Method::Post, "/api/open", &json!({"path": path})) { Ok(v) => self.loaded(v), Err(e) => self.say(e, true) }
    }

    fn start(&mut self, ctx: &egui::Context, kind: JobKind, url: &'static str, body: Value, label: &str) {
        if self.job.is_some() { return; }
        let (tx, rx) = mpsc::channel();
        let (st, ctx) = (self.st.clone(), ctx.clone());
        std::thread::spawn(move || { let r = call(&st, Method::Post, url, &body); let _ = tx.send(r); ctx.request_repaint(); });
        self.job = Some(Job { kind, rx, label: label.to_string() });
    }

    fn start_open(&mut self, ctx: &egui::Context, path: &str) {
        let mode = std::mem::take(&mut self.open_mode);
        if matches!(mode, dialogs::OpenMode::AddItem | dialogs::OpenMode::AddMod) { self.start(ctx, JobKind::State, "/api/item/add", json!({"path": path}), "Adding the item…"); return; }
        let mut body = json!({"path": path});
        // a project is already open: this one opens beside it, as another document
        if self.project()["source"]["kind"].as_str().map_or(false, |k| k != "none") || self.path().is_some() { body["newDoc"] = json!(true); }
        if let dialogs::OpenMode::Vehicle(b) | dialogs::OpenMode::Mod(b) = &mode { body["branch"] = json!(b); }
        let prev = self.state["doc"].as_u64().unwrap_or(0) as usize;
        self.doc_dirty.insert(prev, self.dirty);
        self.start(ctx, JobKind::Open, "/api/open", body, "Opening…");
    }

    fn poll_job(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.job else { return };
        let Ok(res) = job.rx.try_recv() else { ctx.request_repaint_after(Duration::from_millis(120)); return };
        let kind = match job.kind { JobKind::Open => 0, JobKind::Export => 1, JobKind::State => 2, JobKind::Rescan => 3, JobKind::Install => 4 };
        { let what = ["open", "export", "add item", "rescan", "update install"][kind]; match &res { Ok(_) => tracing::info!(target: "job", "{} finished", what), Err(e) => tracing::warn!(target: "job", "{} failed: {}", what, e) } }
        self.job = None;
        match (kind, res) {
            (0, Ok(v)) => self.loaded(v),
            (1, Ok(v)) => {
                if let Some(p) = v.get("project").filter(|p| !p.is_null()) { self.state["project"] = p.clone(); }
                if let Some(f) = v.get("findings") { self.state["findings"] = f.clone(); }
                { let errs = v["findings"].as_array().map_or(0, |f| f.iter().filter(|x| x["level"] == "error").count()); tracing::info!(target: "export", "report shown: {}, {} checker error{}", if v["ok"] == true { "exported" } else { "stopped" }, errs, if errs == 1 { "" } else { "s" }); }
                self.say(if v["ok"] == true { "Exported." } else { "The export stopped: see the report." }, v["ok"] != true);
                self.export_report = Some(v);
            }
            (2, Ok(v)) => { self.adopt(v, Some("Added the item.".into())); self.go(dock::Pane::ModInfo); if self.project()["conversion"].is_object() { self.conv_open = true; } }
            (4, Ok(_)) => { self.upd.stage = updates::Stage::Installed(std::mem::take(&mut self.pending_version)); }
            (3, Ok(_)) => { self.refresh(); self.reload_scene(false); self.say("Re-read the .blend.", false); }
            (_, Err(e)) => self.say(e, true),
            _ => {}
        }
    }

    // ---- saving, undo ----
    fn save(&mut self, path: Option<String>) {
        let body = match &path { Some(p) => json!({"path": p}), None => json!({}) };
        match self.api(Method::Post, "/api/save", &body) {
            Ok(v) => { self.refresh(); self.dirty = false; self.say(format!("Saved {}", v["path"].as_str().unwrap_or("")), false); }
            Err(e) => self.say(e, true),
        }
    }
    fn save_or_ask(&mut self) { if self.path().is_some() { self.save(None); } else { self.open_dialog(dialogs::Kind::SaveAs); } }

    /// A job is replacing the document (an open, an item added, a rescan). An edit made meanwhile would wait for the backend and then land on whatever
    /// the job left there: the old project's rows written over the new one, its model read with the old transform (two models drawn into each other).
    pub(super) fn doc_busy(&self) -> bool { self.job.as_ref().map_or(false, |j| matches!(j.kind, JobKind::Open | JobKind::State | JobKind::Rescan)) }

    /// Replace the project document (every edit goes through here): the old one is kept for Undo, the checker's answer comes back.
    fn commit(&mut self, new: Value) {
        if self.doc_busy() { self.say("Wait for the project to finish opening: that edit was not made.", true); return; }
        let old = self.project().clone();
        // a row renamed in this edit: what named it follows
        let (new, followed) = crate::rename::cascade(&old, new, &self.schema, &mut self.rename_memo);
        if !followed.is_empty() { self.say(followed.join("; "), false); }
        if old == new { return; }
        let old_model = old["item"]["model"].clone();
        let old_source = old["source"].clone();
        match self.api(Method::Post, "/api/project", &new) {
            Ok(v) => {
                let burst = self.last_commit.elapsed() < Duration::from_millis(600) && !self.undo.is_empty();
                self.last_commit = Instant::now();
                if !burst { self.undo.push(old); }
                let cap = self.state["settings"]["undoSteps"].as_u64().unwrap_or(50) as usize;
                if self.undo.len() > cap { self.undo.remove(0); }
                self.redo.clear();
                let model_changed = old_model != new["item"]["model"] || old_source != new["source"];
                self.state["project"] = new;
                if let Some(f) = v.get("findings") { self.state["findings"] = f.clone(); }
                if let Some(r) = v.get("rig") { self.state["rig"] = r.clone(); }
                self.dirty = true;
                if model_changed { let sel = self.sel; self.reload_scene(false); self.sel = sel; }
            }
            Err(e) => self.say(e, true),
        }
    }
    fn step(&mut self, back: bool) {
        if self.doc_busy() { return; }
        let Some(target) = (if back { self.undo.pop() } else { self.redo.pop() }) else { return };
        let cur = self.project().clone();
        match self.api(Method::Post, "/api/project", &target) {
            Ok(v) => {
                let (pins_changed, model_changed) = (cur["pins"] != target["pins"], cur["item"]["model"] != target["item"]["model"] || cur["source"] != target["source"]);
                if back { self.redo.push(cur) } else { self.undo.push(cur) }
                self.state["project"] = target;
                // the mesh is read again when what undo or redo brought back changes where parts stand: a moved ram pin, the model's axes or offset
                if pins_changed { if let Err(e) = self.api(Method::Post, "/api/rescene", &json!({})) { self.say(e, true); } }
                if pins_changed || model_changed { let sel = self.sel; self.reload_scene(false); self.sel = sel; }
                if let Some(r) = v.get("rig") { self.state["rig"] = r.clone(); }
                if let Some(f) = v.get("findings") { self.state["findings"] = f.clone(); }
                self.dirty = true;
            }
            Err(e) => self.say(e, true),
        }
    }

    /// While Simulate is on, a key some control is bound to drives the machine and is not an editor shortcut.
    fn sim_owns(&self, key: egui::Key) -> bool {
        if !self.sim_on { return false; }
        let name = controls::key_name(key).to_uppercase();
        self.project()["item"]["control"].as_array().into_iter().flatten().any(|c| controls::binding_list(c, "key").iter().any(|b| b.split('/').any(|t| t.trim().to_uppercase() == name)))
    }

    pub(super) fn keys(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() { return; }
        // each key event carries the modifiers held when it happened (the frame's own state can already show them released)
        let evs: Vec<(egui::Key, egui::Modifiers)> = ctx.input(|i| i.events.iter().filter_map(|e| match e { egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)), _ => None }).collect());
        for (k, m) in evs {
            if !m.command && !m.alt && !self.sim_owns(k) && self.shape_key(k) { continue; }
            if m.command && k == egui::Key::D && self.shape_key_dup() { continue; }
            if !m.command { continue; }
            match k {
                egui::Key::O => self.open_dialog(dialogs::Kind::Open),
                egui::Key::S => { if m.shift { self.open_dialog(dialogs::Kind::SaveAs); } else { self.save_or_ask(); } }
                egui::Key::Z => self.step(!m.shift),
                egui::Key::Y => self.step(false),
                _ => {}
            }
        }
    }
}

impl App {
    /// W / E / R pick the shape tool and Delete removes the selected shape (only while a shape is selected). True when the key was used.
    fn shape_key(&mut self, k: egui::Key) -> bool {
        let Some((b, si)) = self.shape_sel else { return false };
        if si >= shapes::CUT && matches!(k, egui::Key::Delete | egui::Key::Backspace) { self.say("The cut face and the load box belong to the body: remove the cut key or the container to take them away.", true); return true; }
        match k {
            egui::Key::W => { self.shape_mode = 0; true }
            egui::Key::E => { self.shape_mode = 1; true }
            egui::Key::R => { self.shape_mode = 2; true }
            egui::Key::Delete | egui::Key::Backspace => {
                let mut p = self.project().clone();
                let mut list = vec![(b, si)]; list.extend(self.shape_extra.iter().copied());
                match shapes::remove_many(&mut p["item"], &list) { Ok(_) => { self.shape_sel = None; self.shape_extra.clear(); self.commit(p); } Err(e) => self.say(e, true) }
                true
            }
            _ => false,
        }
    }
    /// Ctrl+D copies the selected shape (moved 0.2 m along x), as the Duplicate button does.
    fn shape_key_dup(&mut self) -> bool {
        let Some((b, si)) = self.shape_sel else { return false };
        if si >= shapes::CUT { return true; }
        let mut p = self.project().clone();
        let mut list = vec![(b, si)]; list.extend(self.shape_extra.iter().copied());
        match shapes::duplicate_many(&mut p["item"], &list) {
            Ok(made) if !made.is_empty() => { self.shape_sel = made.first().copied(); self.shape_extra = made.iter().skip(1).copied().collect(); self.commit(p); }
            Ok(_) => {}
            Err(e) => self.say(e, true),
        }
        true
    }
}

impl App {
    /// A file was dropped on the window.
    fn dropped_file(&mut self, ctx: &egui::Context, path: &str) {
        let low = path.to_lowercase();
        if low.ends_with(".wav") {
            if self.project()["item"].is_null() { self.say("Open a vehicle first, then drop the sound on it.", true); return; }
            let mut p = self.project().clone();
            let name = audio::assign_file(&mut p, path);
            self.commit(p);
            self.say(format!("Added {} to the mod: give it to a voice in the Audio tab.", name), false);
        } else if low.ends_with(".blend") || low.ends_with(".dtproj") || low.ends_with(".zip") || std::path::Path::new(path).join("mod.toml").exists() {
            if self.job.is_none() { self.start_open(ctx, path); }
        } else { self.say("That file type is not opened here: a .blend, .dtproj, .zip or a mod folder, or a .wav to add.", true); }
    }
}

impl eframe::App for App {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) { let _ = self.api(Method::Post, "/api/audio/stop", &json!({})); }
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let frame_t0 = Instant::now();
        self.save_layout(root.ctx());
        let ctx = &root.ctx().clone();
        self.poll_job(ctx);
        // files dropped on the window: a project or model opens, a WAV joins the mod
        let dropped: Vec<String> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_string_lossy().to_string()).filter(|p| !p.is_empty()).collect());
        for p in dropped { self.dropped_file(ctx, &p); }
        self.updates_tick(ctx);
        self.keys(ctx);
        if self.sim_on && !ctx.egui_wants_keyboard_input() {
            let down = sim::keys_down(ctx);
            let analog = self.pads.live().clone();
            if !down.is_empty() || !self.sim_state.prev.is_empty() || analog.values().any(|v| v.abs() > 0.12) || !self.sim_state.latched.is_empty() {
                let dt = ctx.input(|i| i.stable_dt).min(0.1) as f64;
                let item = self.project()["item"].clone();
                if sim::step_with(&item, &mut self.pose, &down, &analog, dt, &mut self.sim_state) { ctx.request_repaint(); }
            }
            if self.pads.count() > 0 { ctx.request_repaint_after(std::time::Duration::from_millis(33)); }
        }
        self.window_edges(ctx);
        self.header(root, ctx);

        // ---- footer ----
        egui::Panel::bottom("foot").exact_size(22.0).frame(egui::Frame::new().fill(BG2).stroke(Stroke::new(1.0, LINE)).inner_margin(egui::Margin::symmetric(10, 3))).show(root, |ui| {
            ui.label(RichText::new("Left-drag orbit · right-drag pan · wheel zoom · F frame · click a part, a point or a shape edge to select (Alt skips shapes) · drag its arrows to move it (Shift snaps)").size(11.0).color(DIM));
        });

        // ---- the project tabs, then every panel as a pane of one dock area (`dock.rs`): drag a pane's tab to split, stack or float it
        egui::Panel::top("vtabs").exact_size(28.0).frame(egui::Frame::new().fill(BG2).stroke(Stroke::new(1.0, LINE))).show(root, |ui| {
            self.doc_tabs(ui);
        });
        let t = Instant::now();
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG0)).show(root, |ui| { self.dock_area(ui, ctx); });
        self.view_window(ctx);
        self.prof("dock", t);

        self.dialogs(ctx);
        self.link_window(ctx);
        self.take_json_req(ctx);
        self.layout_save_window(ctx);
        self.new_body_window(ctx);
        self.auto_window(ctx);
        self.new_item_window(ctx);
        self.confirm_window(ctx);
        self.conversion_window(ctx);
        self.new_vehicle_window(ctx);
        self.library_window(ctx);
        self.toast(ctx);
        self.prof_frame(frame_t0);
    }
}

/// The body a part rides on: the body whose `part` is this part or its nearest ancestor, else the first body.
fn body_of_part(item: &Value, objs: &[viewport::Obj], idx: usize) -> Option<String> {
    let bodies = item["body"].as_array()?;
    let mut cur = objs.get(idx);
    while let Some(o) = cur {
        if let Some(b) = bodies.iter().find(|b| b["part"] == o.name.as_str()) { return b["name"].as_str().map(String::from); }
        cur = o.parent.as_ref().and_then(|pn| objs.iter().find(|x| &x.name == pn));
    }
    bodies.first().and_then(|b| b["name"].as_str().map(String::from))
}

/// Which side of the machine a surface faces (its normal in the item frame): none when it faces up or down.
fn side_from_normal(n: viewport::V3) -> Option<&'static str> {
    if n[0].abs().max(n[2].abs()) <= 0.4 { return None; }
    Some(if n[2].abs() >= n[0].abs() { if n[2] > 0.0 { "front" } else { "rear" } } else if n[0] > 0.0 { "left" } else { "right" })
}

/// Which tab holds the table a finding names (the first word of its `where`): (right panel?, index), as the web UI's WHERE_TAB.
fn tab_of_where(w: &str) -> Option<(bool, usize)> {
    let t = w.split(|c| c == '[' || c == '.' || c == ' ').next().unwrap_or("");
    Some(match t {
        "model" | "item" | "mod" | "scripts" | "tune" => (true, 1),
        "engine_voice" | "pump_voice" | "track_voice" | "klonk" | "horn" | "bed_voice" | "jolt_voice" | "drive_voice" | "ram_voice" | "sound" => (false, 1),
        "body" | "joint" | "ram" | "pump" | "plane" | "steer" | "roll_spring" => (false, 3),
        "rig" => (false, 7),
        "seat" | "passenger_seat" | "engine" | "track_pair" | "wheels" | "axle" | "bogie" | "hydrostatic_drive" | "wheel_drive" | "road_drive" | "grade_hold" | "hitch" | "winch" | "bracket" | "wheel" | "frame" | "track" | "motor" | "gear" | "diff" | "clutch" | "brake" | "exciter" => (false, 4),
        "control" | "filter" => (false, 5),
        "" => return None,
        _ => (false, 6),
    })
}

impl App {
    /// The right panel's Export tab: the checker's verdict and the export button.
    fn export_tab(&mut self, ui: &mut egui::Ui) {
        let (e, w) = self.counts();
        section_label(ui, "Export");
        ui.add_space(4.0);
        if e == 0 { ui.label(RichText::new(if w == 0 { "All checks pass." } else { "No errors." }).color(ACC)); }
        else { ui.label(RichText::new(format!("{} problems must be fixed first (see the Checks list).", e)).color(ERR)); }
        if w > 0 { ui.label(RichText::new(format!("{} warnings", w)).color(WARN)); }
        ui.add_space(8.0);
        self.export_options(ui);
        ui.horizontal(|ui| {
            if ui.add_enabled(self.job.is_none(), egui::Button::new(RichText::new("Export mod…").color(Color32::WHITE)).fill(ACC_D)).clicked() { self.open_dialog(dialogs::Kind::ExportDir); }
            if ui.button("Check again").clicked() { self.refresh(); }
        });
        if !self.last_export.is_empty() { ui.add_space(6.0); ui.label(RichText::new(format!("Last exported to {}", self.last_export)).size(11.5).color(DIM)); }
        ui.add_space(6.0);
        ui.label(RichText::new("The folder you pick receives the packed mesh, mod.toml and every file the item names.").size(11.5).color(DIM));
    }

    /// The dock's body: the tab's tables as forms (the tabs not ported yet say so).
    fn dock_body(&mut self, ui: &mut egui::Ui) {
        if self.dtab == 0 { self.signals_tab(ui); return; }
        // the Rig panel scrolls its outline and its form apart, so it fills the pane itself
        if self.dtab == 7 { egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 0)).show(ui, |ui| self.rig_tab(ui)); return; }
        if self.dtab == 2 { self.paint_tab(ui); return; }
        if self.dtab == 1 { self.audio_tab(ui); return; }
        let groups = groups::tab_groups(self.dtab);
        if groups.is_empty() { ui.label(RichText::new(format!("   {}: not ported yet.", DOCK_TABS[self.dtab])).color(DIM)); return; }
        egui::ScrollArea::vertical().id_salt("dockbody").auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 0)).show(ui, |ui| {
                if self.dtab == 4 { self.drive_wiring(ui); }
                let (item, stable) = (self.project()["item"].clone(), self.project()["branch"] == "stable");
                let attachment = !item["hooks"].is_null() || !item["s_pins"].is_null();
                let mut shown = 0;
                for (heading, tables) in groups {
                    // an attachment or a coupler's tool is offered only the tables it may have
                    let tables: Vec<&str> = tables.iter().copied().filter(|t| groups::table_allowed(&item, stable, t)).collect();
                    if tables.is_empty() { continue; }
                    shown += 1;
                    let tables = &tables[..];
                    // a bar that would only repeat the one table's own title is left out
                    let same = tables.len() == 1 && self.schema["tables"][tables[0]]["title"].as_str().map_or(false, |t| t.eq_ignore_ascii_case(heading));
                    if !same { section_bar(ui, heading); }
                    if self.dtab == 3 && *heading == "Hydraulics" { self.ram_overview(ui); }
                    self.edit_tables(ui, tables);
                    if self.dtab == 3 && *heading == "Hydraulics" { self.rig_rams_pointer(ui); }
                }
                if attachment && shown == 0 { ui.add_space(6.0); ui.label(RichText::new("An attachment or a coupler's tool has no seat, engine, pump or drive of its own: the carrier's seat and pump work its rams and controls while it is pinned.").color(DIM)); }
                ui.add_space(12.0);
            });
        });
    }

    /// Show tables of the item as forms and commit what the user changed (undo and the checker follow).
    fn edit_tables(&mut self, ui: &mut egui::Ui, tables: &[&str]) {
        if self.project()["item"].is_null() { ui.label(RichText::new("  Open or start a vehicle first.").color(DIM)); return; }
        let schema = self.schema.clone();
        let mut proj = self.project().clone();
        let parts: Vec<String> = self.scene.objects.iter().map(|o| o.name.clone()).collect();
        let refs = forms::Refs::new(&proj["item"], &schema, parts);
        let build = if proj["branch"] == "stable" { "stable" } else { "staging" };
        let br = forms::Branch { profile: &schema["branches"][build] };
        let mut changed = false;
        for t in tables {
            ui.add_space(4.0);
            changed |= forms::table(ui, t, &mut proj["item"], &schema, &refs, &br);
            ui.add_space(4.0);
            ui.separator();
        }
        if changed { self.commit(proj); }
    }

    /// The frameless window resizes from a thin band round its edge.
    fn window_edges(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) { return; }
        let sr = ctx.viewport_rect();
        let Some(p) = ctx.pointer_hover_pos() else { return };
        use egui::viewport::ResizeDirection as D;
        let (l, r, t, b) = (p.x < 5.0, p.x > sr.right() - 5.0, p.y < 5.0, p.y > sr.bottom() - 5.0);
        let dir = match (l, r, t, b) { (true, _, true, _) => Some(D::NorthWest), (_, true, true, _) => Some(D::NorthEast), (true, _, _, true) => Some(D::SouthWest), (_, true, _, true) => Some(D::SouthEast),
            (true, ..) => Some(D::West), (_, true, ..) => Some(D::East), (_, _, true, _) => Some(D::North), (.., true) => Some(D::South), _ => None };
        if let Some(d) = dir {
            ctx.set_cursor_icon(match d { D::North | D::South => CursorIcon::ResizeVertical, D::East | D::West => CursorIcon::ResizeHorizontal, D::NorthWest | D::SouthEast => CursorIcon::ResizeNwSe, _ => CursorIcon::ResizeNeSw });
            if ctx.input(|i| i.pointer.primary_pressed()) { ctx.send_viewport_cmd(ViewportCommand::BeginResize(d)); }
        }
    }

    fn header(&mut self, root: &mut egui::Ui, ctx: &egui::Context) {
        let busy = self.job.is_some();
        egui::Panel::top("top").exact_size(32.0).frame(egui::Frame::new().fill(BG2).stroke(Stroke::new(1.0, LINE))).show(root, |ui| {
            // The window controls are laid out first, from the right edge, so no width the left side uses can push them off the screen.
            let full = ui.max_rect();
            // with the desktop's title bar, its own buttons minimise, maximise and close: only Settings is left here
            let sys_bar = self.state["settings"]["systemTitleBar"] == true;
            let ctl_w = if sys_bar { 36.0 } else { 28.0 + 3.0 * 40.0 };
            let ctl = egui::Rect::from_min_max(egui::pos2(full.right() - ctl_w, full.top()), full.right_bottom());
            ui.scope_builder(egui::UiBuilder::new().max_rect(ctl).layout(Layout::left_to_right(Align::Center)), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                if icon_button(ui, Icon::Gear, egui::vec2(28.0, 24.0), BG3, true).on_hover_text("Settings").clicked() { self.settings_open = true; }
                if sys_bar { return; }
                if win_button(ui, Icon::Min, BG3).on_hover_text("Minimise").clicked() { ctx.send_viewport_cmd(ViewportCommand::Minimized(true)); }
                if win_button(ui, Icon::Max, BG3).on_hover_text("Maximise or restore").clicked() { let m = ctx.input(|i| i.viewport().maximized.unwrap_or(false)); ctx.send_viewport_cmd(ViewportCommand::Maximized(!m)); }
                if win_button(ui, Icon::Close, hex(0xc42b1c)).on_hover_text("Exit").clicked() { ctx.send_viewport_cmd(ViewportCommand::Close); }
            });
            // the rest of the bar: brand, menus, then (if there is room) the quick icons and the status
            let rest = egui::Rect::from_min_max(full.left_top(), egui::pos2(full.right() - ctl_w, full.bottom()));
            ui.scope_builder(egui::UiBuilder::new().max_rect(rest).layout(Layout::left_to_right(Align::Center)), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.add_space(12.0);
                ui.label(RichText::new("Dirt Town ").color(DIM));
                ui.label(RichText::new("Mod Suite").strong());
                ui.add_space(10.0);
                self.menus(ui, ctx);
                ui.spacing_mut().item_spacing.x = 0.0;
                let left = ui.available_width();
                let (icons_w, status_w) = (104.0, 170.0);
                let drag = |ui: &mut egui::Ui, w: f32| -> egui::Rect {
                    let (r, resp) = ui.allocate_exact_size(egui::vec2(w.max(0.0), 32.0), Sense::click_and_drag());
                    // the move is asked for on the press itself: a desktop may refuse one asked for later (after the pointer has moved, as a drag starts)
                    if resp.double_clicked() { let m = ctx.input(|i| i.viewport().maximized.unwrap_or(false)); ctx.send_viewport_cmd(ViewportCommand::Maximized(!m)); }
                    else if resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed()) { ctx.send_viewport_cmd(ViewportCommand::StartDrag); }
                    r
                };
                let room_for_icons = left >= icons_w + 40.0;
                let area = if room_for_icons {
                    // icons centred in the space the status does not need
                    let lead = ((left - icons_w - status_w) / 2.0).max(0.0);
                    drag(ui, lead);
                    let (r, _) = ui.allocate_exact_size(egui::vec2(icons_w, 32.0), Sense::hover());
                    ui.painter().rect_filled(egui::Rect::from_center_size(r.center(), egui::vec2(icons_w - 8.0, 26.0)), 6.0, BG);
                    let mut act = None;
                    for (k, (icon, tip)) in [(Icon::Save, "Save project (Ctrl+S)"), (Icon::Check, "Run the checks"), (Icon::Export, "Export the mod")].into_iter().enumerate() {
                        let cell = egui::Rect::from_center_size(egui::pos2(r.left() + 20.0 + k as f32 * 32.0, r.center().y), egui::vec2(28.0, 24.0));
                        let resp = ui.interact(cell, ui.id().with(("quick", k)), Sense::click()).on_hover_text(tip).on_hover_cursor(CursorIcon::PointingHand);
                        if resp.hovered() { ui.painter().rect_filled(cell, 5.0, BG3); }
                        draw_icon(ui.painter(), cell.center(), icon, if resp.hovered() { Color32::WHITE } else { DIM });
                        if resp.clicked() && !busy { act = Some(k); }
                    }
                    match act { Some(0) => self.save_or_ask(), Some(1) => { self.refresh(); self.go(dock::Pane::Checks); let (e, w) = self.counts(); self.say(if e + w == 0 { "All checks pass.".to_string() } else { format!("{} errors, {} warnings", e, w) }, e > 0); } Some(2) => self.open_dialog(dialogs::Kind::ExportDir), _ => {} }
                    drag(ui, ui.available_width())
                } else { drag(ui, ui.available_width()) };
                let (txt, col) = if let Some(j) = &self.job { (j.label.clone(), ACC) } else if self.dirty || self.path().is_none() { ("not saved".to_string(), DIM) } else { (String::new(), DIM) };
                let (e, w) = self.counts();
                let status = if txt.is_empty() && e + w > 0 { format!("{} errors · {} warnings", e, w) } else { txt };
                if area.width() > 60.0 { ui.painter().with_clip_rect(area).text(egui::pos2(area.right() - 8.0, area.center().y), egui::Align2::RIGHT_CENTER, status, egui::FontId::proportional(11.5), if self.job.is_none() && e > 0 && !self.dirty && self.path().is_some() { ERR } else { col }); }
            });
        });
    }

    fn menus(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let busy = self.job.is_some();
        ui.menu_button("File", |ui| {
            if ui.button("Project library…").clicked() { ui.close(); self.library_open = true; }
            ui.separator();
            if ui.add_enabled(!busy, egui::Button::new("New vehicle from .blend…")).clicked() { ui.close(); self.new_vehicle = Some((0, 0)); }
            if ui.add_enabled(!busy, egui::Button::new("Open a built mod (.zip / folder)…")).clicked() { ui.close(); self.new_vehicle = Some((2, 0)); }
            if ui.add_enabled(!busy, egui::Button::new("Open…").shortcut_text("Ctrl+O")).clicked() { ui.close(); self.open_dialog(dialogs::Kind::Open); }
            let recent: Vec<Value> = self.state["settings"]["recent"].as_array().cloned().unwrap_or_default();
            ui.add_enabled_ui(!recent.is_empty() && !busy, |ui| ui.menu_button("Open recent", |ui| {
                for r in recent.iter().take(10).filter(|r| r["exists"] == true) {
                    let (n, p) = (r["name"].as_str().filter(|s| !s.is_empty()).or(r["path"].as_str()).unwrap_or("?"), r["path"].as_str().unwrap_or(""));
                    if ui.button(n).on_hover_text(p).clicked() { ui.close(); let p = p.to_string(); self.start_open(ctx, &p); }
                }
            }));
            ui.separator();
            if self.state["docs"].as_array().map_or(0, |d| d.len()) > 1 && ui.button("Close this project").clicked() { ui.close(); let d = self.state["doc"].as_u64().unwrap_or(0) as usize; self.ask_close_doc(d); }
            if ui.add_enabled(!busy, egui::Button::new("Save project").shortcut_text("Ctrl+S")).clicked() { ui.close(); self.save_or_ask(); }
            if ui.add_enabled(!busy, egui::Button::new("Save project as…").shortcut_text("Ctrl+Shift+S")).clicked() { ui.close(); self.open_dialog(dialogs::Kind::SaveAs); }
            if ui.add_enabled(!busy, egui::Button::new("Export mod…")).clicked() { ui.close(); self.open_dialog(dialogs::Kind::ExportDir); }
            ui.separator();
            if ui.button("Check for updates…").clicked() { ui.close(); self.check_updates(true); }
            if ui.button("Settings…").clicked() { ui.close(); self.settings_open = true; }
            if ui.button("Quit").clicked() { ctx.send_viewport_cmd(ViewportCommand::Close); }
        });
        ui.menu_button("Edit", |ui| {
            if ui.add_enabled(!self.undo.is_empty(), egui::Button::new("Undo").shortcut_text("Ctrl+Z")).clicked() { ui.close(); self.step(true); }
            if ui.add_enabled(!self.redo.is_empty(), egui::Button::new("Redo").shortcut_text("Ctrl+Shift+Z")).clicked() { ui.close(); self.step(false); }
        });
        ui.menu_button("Panels", |ui| { self.panel_sections_menu(ui); });
        ui.menu_button("Layout", |ui| { self.layout_menu(ui); });
    }

    /// DT_FRAMES=1: where a frame's time goes, printed every 120 frames (milliseconds per frame, averaged).
    fn prof(&self, what: &'static str, since: Instant) {
        if std::env::var_os("DT_FRAMES").is_none() { return; }
        *self.prof_acc.borrow_mut().entry(what).or_default() += since.elapsed().as_secs_f64() * 1000.0;
    }
    fn prof_frame(&mut self, t0: Instant) {
        if std::env::var_os("DT_FRAMES").is_none() { return; }
        *self.prof_acc.borrow_mut().entry("whole frame").or_default() += t0.elapsed().as_secs_f64() * 1000.0;
        self.prof_n += 1;
        if self.prof_n >= 30 {
            let mut v: Vec<_> = self.prof_acc.borrow().iter().map(|(k, t)| (*k, t / self.prof_n as f64)).collect();
            v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
            eprintln!("PROFILE ms/frame: {}", v.iter().map(|(k, t)| format!("{} {:.2}", k, t)).collect::<Vec<_>>().join(", "));
            self.prof_acc.borrow_mut().clear(); self.prof_n = 0;
        }
    }

    /// Keep the panel layout between runs: written when it changed and no mouse button is held (a drag is one write at its end).
    fn save_layout(&mut self, ctx: &egui::Context) {
        let now = crate::settings::Layout { left: self.show_left, right: self.show_right, dock: self.dock_open, right_w: self.right_w, left_w: self.left_w, dock_h: self.dock_h, dock_tools: self.dock_tools };
        if now != self.layout_saved && !ctx.input(|i| i.pointer.any_down()) { now.save(); self.layout_saved = now; }
    }

    /// The Outliner pane: its heading with the filter box, then the tree.
    fn outliner_pane(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(ui.available_width());
        ui.add_space(6.0);
        // the pane's tab names it: only the filter box above the tree
        ui.horizontal(|ui| { ui.add_space(8.0); ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Filter parts…").desired_width(ui.available_width() - 14.0)); });
        ui.add_space(2.0);
        self.outliner(ui);
    }

    /// The Checks, Pose and Stats panes (`ltab` says which).
    fn left_body(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().id_salt(("chk", self.ltab)).auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(4.0);
            if self.ltab == 0 {
                let findings = self.state["findings"].as_array().cloned().unwrap_or_default();
                let mut jump: Option<(bool, usize)> = None;
                if findings.is_empty() { ui.label(RichText::new("  All checks pass.").color(DIM)); }
                for f in &findings {
                    let err = f["level"] == "error";
                    // one wrapped block: a coloured dot, then the text, so a long message wraps under itself
                    let mut job = egui::text::LayoutJob::default();
                    job.wrap.max_width = ui.available_width() - 16.0;
                    let font = egui::FontId::proportional(11.5);
                    job.append("●  ", 0.0, egui::TextFormat::simple(font.clone(), if err { ERR } else { WARN }));
                    job.append(&format!("[{}] {}", f["where"].as_str().unwrap_or(""), f["msg"].as_str().unwrap_or("")), 0.0, egui::TextFormat::simple(font, FG));
                    let r = egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 0)).show(ui, |ui| ui.add(egui::Label::new(job).sense(Sense::click()))).inner;
                    if r.on_hover_cursor(CursorIcon::PointingHand).clicked() { jump = tab_of_where(f["where"].as_str().unwrap_or("")); }
                    ui.add_space(2.0);
                }
                if let Some((right, i)) = jump { self.go(dock::Pane::from_tab(right, i)); }
            } else if self.ltab == 1 {
                self.pose_tab(ui);
            } else if self.ltab == 2 {
                self.stats_tab(ui);
            }
        });
    }

    /// The Properties, Mod Info and Export panes (`rtab` says which).
    fn right_body(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(ui.available_width());
        egui::ScrollArea::both().id_salt(("props", self.rtab)).auto_shrink([false, false]).show(ui, |ui| {
            if self.rtab == 2 { egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 0)).show(ui, |ui| { ui.add_space(6.0); self.export_tab(ui); }); return; }
            if self.rtab == 0 && self.prop_row.is_some() { egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 4)).show(ui, |ui| { self.prop_row_panel(ui); ui.add_space(12.0); }); return; }
            if self.rtab == 1 { self.mod_info_tab(ui); return; }
            ui.add_space(4.0);
            ui.indent("p", |ui| {
                match self.sel.and_then(|i| self.scene.objects.get(i)) {
                    Some(_) => { self.part_panel(ui); }
                    None => { self.overview_panel(ui); }
                }
            });
        });
    }

    /// The card over an empty view: open something, or pick up where the last session left off.
    fn welcome(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let mut open: Option<String> = None;
        let mut remove: Option<String> = None;
        let mut want_open = false;
        let card = egui::Rect::from_center_size(rect.center(), egui::vec2(460.0_f32.min(rect.width() - 24.0), 330.0_f32.min(rect.height() - 24.0)));
        ui.scope_builder(egui::UiBuilder::new().max_rect(card), |ui| {
            egui::Frame::new().fill(BG2).stroke(Stroke::new(1.0, LINE2)).corner_radius(8).inner_margin(egui::Margin::same(18)).show(ui, |ui| {
                ui.set_width(card.width() - 38.0);
                ui.label(RichText::new("Dirt Town Mod Suite").size(16.0).strong());
                ui.label(RichText::new("Turn a Blender model into a Dirt Town vehicle mod and edit it here.").color(DIM));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if primary(ui, "Open…").clicked() { want_open = true; }
                    ui.label(RichText::new("a .blend, a .dtproj, a .zip or a mod folder").size(11.5).color(DIM));
                });
                ui.add_space(12.0);
                section_label(ui, "Recent");
                let recent: Vec<Value> = self.state["settings"]["recent"].as_array().cloned().unwrap_or_default();
                if recent.is_empty() { ui.label(RichText::new("Nothing opened yet.").color(DIM)); }
                egui::ScrollArea::vertical().max_height(170.0).show(ui, |ui| {
                    for r in &recent {
                        let (p, exists) = (r["path"].as_str().unwrap_or(""), r["exists"] == true);
                        let n = r["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(p.rsplit('/').next().unwrap_or(p));
                        ui.horizontal(|ui| {
                            let resp = ui.add_enabled(exists, egui::Label::new(RichText::new(n).color(if exists { FG } else { DIM })).sense(Sense::click()));
                            if resp.on_hover_text(p).on_hover_cursor(CursorIcon::PointingHand).clicked() { open = Some(p.to_string()); }
                            ui.label(RichText::new(r["kind"].as_str().unwrap_or("")).size(11.0).color(DIM));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| { if icon_button(ui, Icon::Cross, egui::vec2(18.0, 18.0), BG3, true).on_hover_text("Remove from the list").clicked() { remove = Some(p.to_string()); } });
                        });
                    }
                });
            });
        });
        if want_open { self.open_dialog(dialogs::Kind::Open); }
        if let Some(p) = open { let ctx = ui.ctx().clone(); self.start_open(&ctx, &p); }
        if let Some(p) = remove { if let Ok(v) = self.api(Method::Post, "/api/recent", &json!({"path": p, "remove": true})) { self.state = v; } }
    }

    fn toast(&mut self, ctx: &egui::Context) {
        let Some((msg, err, at)) = &self.notice else { return };
        if at.elapsed() > Duration::from_secs(if *err { 8 } else { 4 }) { self.notice = None; return; }
        ctx.request_repaint_after(Duration::from_millis(500));
        let (msg, err) = (msg.clone(), *err);
        egui::Area::new(egui::Id::new("toast")).anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -34.0)).order(egui::Order::Tooltip).show(ctx, |ui| {
            egui::Frame::new().fill(BG3).stroke(Stroke::new(1.0, if err { ERR } else { LINE2 })).corner_radius(6).inner_margin(egui::Margin::symmetric(12, 7)).show(ui, |ui| {
                // an Area has no width of its own, so a label in it wrapped at almost nothing (a saved path came out one letter a line): give it the
                // message's own width, up to 60% of the window, and let a longer one wrap there
                let font = egui::TextStyle::Body.resolve(ui.style());
                let one_line = ui.fonts_mut(|f| f.layout_no_wrap(msg.clone(), font, FG).size().x);
                let w = one_line.min(ctx.viewport_rect().width() * 0.6).max(160.0_f32.min(one_line));
                ui.set_width(w);
                ui.add(egui::Label::new(RichText::new(msg).color(if err { ERR } else { FG })).wrap());
            });
        });
    }

    /// The Stats tab: sizes against the game's limits, what the machine has, and the checks.
    fn stats_tab(&mut self, ui: &mut egui::Ui) {
        let item = self.project()["item"].clone();
        if item.is_null() { ui.label(RichText::new("  Open or start a vehicle first.").color(DIM)); return; }
        // the sound files' size on disk (read once per set of names)
        let names = stats::sound_names(&item);
        let dir = self.project()["source"]["path"].as_str().unwrap_or("").to_string();
        let key = format!("{}|{}", dir, names.join(","));
        if self.sound_cache.as_ref().map_or(true, |c| c.0 != key) {
            let sizes: Vec<u64> = names.iter().filter_map(|n| std::fs::metadata(std::path::Path::new(&dir).join(n)).ok().map(|m| m.len())).collect();
            self.sound_cache = Some((key, if sizes.is_empty() { None } else { Some(sizes.iter().sum()) }));
        }
        let sound = self.sound_cache.as_ref().and_then(|c| c.1);
        let findings = self.state["findings"].as_array().cloned().unwrap_or_default();
        let groups = stats::groups(&item, &self.state["mesh"], self.scene.objects.len(), sound, &findings);
        egui::ScrollArea::vertical().id_salt("statsbody").auto_shrink([false, false]).show(ui, |ui| {
            for (title, rows) in &groups {
                let closed = self.stat_closed.contains(title);
                let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 22.0), Sense::click());
                draw_icon(ui.painter(), egui::pos2(r.left() + 12.0, r.center().y), if closed { Icon::Right } else { Icon::Down }, DIM);
                ui.painter().text(egui::pos2(r.left() + 24.0, r.center().y), egui::Align2::LEFT_CENTER, title.to_uppercase(), egui::FontId::proportional(10.5), DIM);
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() { if closed { self.stat_closed.remove(title); } else { self.stat_closed.insert(title.clone()); } }
                if closed { continue; }
                for s in rows {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 21.0), Sense::hover());
                    let f = stats::fill(s);
                    if let Some(f) = f {
                        let col = if f > 1.0 { ERR.gamma_multiply(0.35) } else if f > 0.8 { WARN.gamma_multiply(0.3) } else { BG3 };
                        ui.painter().rect_filled(egui::Rect::from_min_size(r.min, egui::vec2(r.width() * (f as f32).clamp(0.0, 1.0), r.height())), 0.0, col);
                    }
                    ui.painter().text(egui::pos2(r.left() + 12.0, r.center().y), egui::Align2::LEFT_CENTER, &s.label, egui::FontId::proportional(12.0), FG);
                    let mut x = r.right() - 10.0;
                    if let Some(of) = &s.of { let g = ui.painter().layout_no_wrap(format!("of {}", of), egui::FontId::proportional(10.5), DIM); x -= g.size().x; ui.painter().galley(egui::pos2(x, r.center().y - g.size().y / 2.0), g, DIM); x -= 8.0; }
                    ui.painter().text(egui::pos2(x, r.center().y), egui::Align2::RIGHT_CENTER, &s.value, egui::FontId::proportional(12.0), if s.bad { ERR } else if f.map_or(false, |f| f > 1.0) { ERR } else { FG });
                }
            }
        });
    }

    /// The Pose tab: a slider per joint axis. Nothing here is saved; it only shows how the machine moves.
    fn pose_tab(&mut self, ui: &mut egui::Ui) {
        let item = self.project()["item"].clone();
        let mut axes = pose::pose_axes(&item);
        // "Picked only": with parts picked, just the joints that move the bodies those parts ride
        let only_id = egui::Id::new("pose-picked-only");
        let picked_only: bool = ui.data(|d| d.get_temp(only_id)).unwrap_or(false);
        let sel = self.selection();
        if picked_only && !sel.is_empty() {
            let (proj, objs) = (self.project().clone(), self.scene.objects.clone());
            let rm = pose::rig_map(&proj, &self.state["rig"], &objs);
            let bodies: std::collections::HashSet<String> = sel.iter().filter_map(|&i| pose::bind_of_project(&proj, &rm, &objs, i)).collect();
            let joints: std::collections::HashSet<String> = item["joint"].as_array().into_iter().flatten().filter(|j| j["child"].as_str().map_or(false, |c| bodies.contains(c))).filter_map(|j| j["name"].as_str().map(String::from)).collect();
            axes.retain(|a| a.key.starts_with("susp.") || joints.contains(&a.joint));
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.add_space(8.0);
            ui.checkbox(&mut self.sim_on, "Simulate").on_hover_text("Drive the machine from the keyboard with its controls' keys: each ram moves its joint at its own rate (no physics, no scripts). Experimental.");
            { let mut on = picked_only; if ui.checkbox(&mut on, "Picked only").on_hover_text("With parts picked, show only the joints that move the bodies they ride").changed() { ui.data_mut(|d| d.insert_temp(only_id, on)); } }
            if ui.add_enabled(pose::is_posed(&self.pose), egui::Button::new("Rest pose").small()).on_hover_text("Put every joint back to 0").clicked() { self.pose.clear(); }
            if axes.is_empty() { ui.label(RichText::new("no joints yet").size(11.0).color(DIM)); }
        });
        egui::ScrollArea::vertical().id_salt("posebody").auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 4)).show(ui, |ui| {
                let struts: Vec<(String, f64, f64)> = axes.iter().filter(|a| a.key.starts_with("susp.")).map(|a| (a.key.clone(), a.lo, a.hi)).collect();
                if !struts.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Suspension").size(11.5).color(DIM));
                        if ui.small_button("Full bump").on_hover_text("Every strut at its shortest: the wheels as close to the body as they can get").clicked() { for (k, lo, _) in &struts { self.pose.insert(k.clone(), *lo); } }
                        if ui.small_button("Mid-travel").on_hover_text("As the model stands the wheel").clicked() { for (k, _, _) in &struts { self.pose.remove(k); } }
                        if ui.small_button("Full droop").on_hover_text("Every strut at its longest: the wheels as far from the body as they can get").clicked() { for (k, _, hi) in &struts { self.pose.insert(k.clone(), *hi); } }
                    });
                    ui.add_space(4.0);
                }
                // the machine's posed joints (a crusher's legs and pads, a trailer's jack): all at once to their start (every pad level, every jack wound in) or to a stop
                let posed_axes: Vec<(String, f64, f64, bool)> = axes.iter().filter(|a| !a.key.starts_with("susp.") && item["joint"].as_array().map_or(false, |js| js.iter().any(|j| j["name"] == a.joint.as_str() && j["posed"] == true))).map(|a| (a.key.clone(), a.lo, a.hi, a.unit == " m")).collect();
                if !posed_axes.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Posed parts").size(11.5).color(DIM));
                        if ui.small_button("At start").on_hover_text("Every posed joint at its start: the pads level, the jack and the legs wound in as the file draws them").clicked() { for (k, ..) in &posed_axes { self.pose.remove(k); } }
                        if ui.small_button("Lowest").on_hover_text("Every posed slide at its lower stop (legs and jack wound in); every posed turn level (a pad's swivel)").clicked() { for (k, lo, _, slide) in &posed_axes { if !*slide || lo.abs() < 1e-9 { self.pose.remove(k); } else { self.pose.insert(k.clone(), *lo); } } }
                        if ui.small_button("Highest").on_hover_text("Every posed slide at its upper stop: legs and jack fully out; every posed turn level (a pad's swivel)").clicked() { for (k, _, hi, slide) in &posed_axes { if !*slide || hi.abs() < 1e-9 { self.pose.remove(k); } else { self.pose.insert(k.clone(), *hi); } } }
                    });
                    ui.add_space(4.0);
                }
                for a in &axes {
                    let mut v = self.pose.get(&a.key).copied().unwrap_or(0.0);
                    // the slider and its number box are one row: shorter than the panel by 28 px (room for a minus sign), with half of that on each side
                    let slider_w = (ui.available_width() - 96.0).max(60.0);
                    let r = ui.vertical_centered(|ui| {
                        ui.label(RichText::new(&a.label).size(11.5).color(if v.abs() > 1e-9 { ACC } else { FG })).on_hover_text(format!("{} to {}{}", a.lo, a.hi, a.unit));
                        ui.spacing_mut().slider_width = slider_w;
                        ui.horizontal(|ui| { ui.add_space(14.0); ui.add(egui::Slider::new(&mut v, a.lo..=a.hi).suffix(a.unit).max_decimals(2).clamping(egui::SliderClamping::Always)) }).inner
                    }).inner;
                    if r.changed() { if v.abs() < 1e-9 { self.pose.remove(&a.key); } else { self.pose.insert(a.key.clone(), v); } }
                    if r.double_clicked() { self.pose.remove(&a.key); }
                    ui.add_space(4.0);
                }
                // the tool previewed on the machine (View → Tool on the machine): its own joints, keyed `tool.<joint>` in the pose
                if let Some((name, taxes)) = self.tool.as_ref().map(|t| (t.name.clone(), pose::pose_axes(t.item()).into_iter().filter(|a| !a.key.starts_with("susp.")).collect::<Vec<_>>())) {
                    if !taxes.is_empty() {
                        ui.add_space(6.0);
                        ui.label(RichText::new(format!("Tool: {}", name)).size(11.5).strong().color(ACC));
                        ui.add_space(2.0);
                    }
                    for a in &taxes {
                        let key = format!("tool.{}", a.key);
                        let mut v = self.pose.get(&key).copied().unwrap_or(0.0);
                        let slider_w = (ui.available_width() - 96.0).max(60.0);
                        let r = ui.vertical_centered(|ui| {
                            ui.label(RichText::new(&a.label).size(11.5).color(if v.abs() > 1e-9 { ACC } else { FG })).on_hover_text(format!("{} to {}{}", a.lo, a.hi, a.unit));
                            ui.spacing_mut().slider_width = slider_w;
                            ui.horizontal(|ui| { ui.add_space(14.0); ui.add(egui::Slider::new(&mut v, a.lo..=a.hi).suffix(a.unit).max_decimals(2).clamping(egui::SliderClamping::Always)) }).inner
                        }).inner;
                        if r.changed() { if v.abs() < 1e-9 { self.pose.remove(&key); } else { self.pose.insert(key.clone(), v); } }
                        if r.double_clicked() { self.pose.remove(&key); }
                        ui.add_space(4.0);
                    }
                }
            });
        });
    }

    /// The prompt for the binding being captured.
    fn cap_prompt(&self, c: &Cap, item: &Value) -> String {
        let ctl = &item["control"][c.index];
        let label = ctl["label"].as_str().filter(|s| !s.is_empty()).or(ctl["name"].as_str()).unwrap_or("control");
        let dev = ["the keyboard and mouse", "the gamepad", "the joystick or wheel"][c.dev];
        let ends = (ctl["ends"][0].as_str().unwrap_or("negative"), ctl["ends"][1].as_str().unwrap_or("positive"));
        if ctl["kind"] == "axis" { if c.stage == 0 { format!("{} ({}): give “{}”, the positive end. Esc cancels.", label, dev, ends.1) } else { format!("{}: now “{}”, the negative end.", label, ends.0) } }
        else { format!("{} ({}): give the input for this {}. Esc cancels.", label, dev, ctl["kind"].as_str().unwrap_or("control")) }
    }

    /// The Controls window: a table of controls with their keyboard, gamepad and joystick bindings. Click a binding to set it: keys and mouse buttons are
    /// captured live; gamepad and joystick inputs are picked from lists (egui has no gamepad input) or typed.
    /// The Controls (bindings) pane (Tools → Controls…, or its tab).
    fn controls_pane(&mut self, pane_ui: &mut egui::Ui) {
        let ctx = &pane_ui.ctx().clone();
        let mut open = true;
        let proj = self.project().clone();
        let list = proj["item"]["control"].as_array().cloned().unwrap_or_default();
        let mut p2 = proj.clone();
        let (mut changed, mut got, mut cancel): (bool, Option<controls::Got>, bool) = (false, None, false);
        let mut start: Option<(usize, usize, usize)> = None;
        let (mut mv, mut del, mut add): (Option<(usize, i32)>, Option<usize>, Option<&str>) = (None, None, None);
        let prompt = self.ctl_cap.as_ref().map(|c| self.cap_prompt(c, &proj["item"]));
        let n_pads = self.pads.count();
        let newest_build = proj["branch"] != "stable";
        // a live key or mouse capture reads this frame's events
        if let Some(c) = &self.ctl_cap { if c.dev == 0 {
            let wants = ctx.egui_wants_keyboard_input();
            let events: Vec<egui::Event> = ctx.input(|i| i.events.clone());
            for e in &events { if let egui::Event::Key { key, pressed: true, repeat: false, .. } = e { if *key == egui::Key::Escape { cancel = true; } else if got.is_none() && !wants { got = Some(controls::Got::Key(controls::key_name(*key))); } } }
        } }
        // a gamepad, joystick or wheel input is read from the device itself
        match &self.ctl_cap {
            Some(c) if c.dev != 0 => {
                let key = (c.index, c.dev, c.slot, c.stage);
                if self.pads_key != Some(key) { self.pads_key = Some(key); self.pads.begin(); }
                let sd = controls::STICK_DEVICES[c.stick_dev];
                let dev = c.dev;
                if got.is_none() { got = self.pads.poll(dev, sd); }
                ctx.request_repaint_after(std::time::Duration::from_millis(30));
            }
            _ => self.pads_key = None,
        }
        pane_ui.scope(|ui| {
            ui.horizontal(|ui| {
                ui.menu_button("+ New control", |ui| { for (k, l) in controls::KINDS { if ui.button(l).clicked() { add = Some(k); ui.close(); } } });
                ui.checkbox(&mut self.ctl_auto, "keep prompting for the next input");
                ui.label(RichText::new("Click a binding to set it. Esc cancels a prompt.").size(11.0).color(DIM));
            });
            if let (Some(c), Some(text)) = (&mut self.ctl_cap, &prompt) {
                egui::Frame::new().fill(BG).stroke(Stroke::new(1.0, ACC)).corner_radius(6).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                    ui.label(RichText::new(text).color(ACC));
                    if c.dev != 0 { ui.label(RichText::new(if n_pads == 0 { "No gamepad, joystick or wheel seen yet: connect one and press a button on it. You can also pick the input from the list or type it.".to_string() } else { format!("Move or press it on the device ({} connected), or pick it from the list.", n_pads) }).size(11.0).color(if n_pads == 0 { WARN } else { DIM })); }
                    ui.horizontal_wrapped(|ui| {
                        if c.dev == 0 {
                            ui.label(RichText::new("press a key, or").size(11.0).color(DIM));
                            let r = ui.button("click here with a mouse button");
                            if r.hovered() { for (i, b) in [egui::PointerButton::Primary, egui::PointerButton::Middle, egui::PointerButton::Secondary, egui::PointerButton::Extra1, egui::PointerButton::Extra2].iter().enumerate() { if ctx.input(|x| x.pointer.button_pressed(*b)) { got = Some(controls::Got::Mouse(controls::MOUSE_NAMES[i].to_string())); } } }
                        } else if c.dev == 1 {
                            ui.menu_button("pick an input", |ui| {
                                for a in controls::PAD_AXES.iter() { for (s, sg) in [("+", 1i8), ("−", -1i8)] { if ui.button(format!("{} {}", a, s)).clicked() { got = Some(controls::Got::Axis { name: a.to_string(), sign: sg }); ui.close(); } } }
                                for b in controls::PAD_BUTTONS { if ui.button(b).clicked() { got = Some(if b == "LT" || b == "RT" { controls::Got::Axis { name: b.to_string(), sign: 1 } } else { controls::Got::Button(b.to_string()) }); ui.close(); } }
                            });
                        } else {
                            egui::ComboBox::from_id_salt("stickdev").selected_text(controls::STICK_DEVICES[c.stick_dev]).show_ui(ui, |ui| { for (i, d) in controls::STICK_DEVICES.iter().enumerate() { ui.selectable_value(&mut c.stick_dev, i, *d); } });
                            let dev = controls::STICK_DEVICES[c.stick_dev];
                            ui.menu_button("pick an input", |ui| {
                for base in ["x", "y", "axis 3", "axis 4", "axis 5", "axis 6", "axis 7", "axis 8"] { for (s, sg) in [("+", 1i8), ("−", -1i8)] { if ui.button(format!("{} {} {}", dev, base, s)).clicked() { got = Some(controls::Got::Axis { name: format!("{} {}", dev, base), sign: sg }); ui.close(); } } }
                                for n in 1..=16 { if ui.button(format!("{} button {}", dev, n)).clicked() { got = Some(controls::Got::Button(format!("{} button {}", dev, n))); ui.close(); } }
                            });
                        }
                        let r = ui.add(egui::TextEdit::singleline(&mut c.typed).desired_width(150.0).hint_text("or type it, e.g. W / S"));
                        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !c.typed.trim().is_empty() { got = Some(controls::Got::Text(c.typed.trim().to_string())); }
                        if c.dev == 0 && ui.small_button("Left Shift").clicked() { got = Some(controls::Got::Key("Left Shift".into())); }
                        if ui.button("Cancel").clicked() { cancel = true; }
                    });
                });
            }
            ui.add_space(4.0);
            if list.is_empty() { ui.label(RichText::new("This item has no controls yet. Add one with “+ New control”.").color(DIM)); return; }
            egui::ScrollArea::both().id_salt("ctlbody").auto_shrink([false, false]).show(ui, |ui| {
                // the columns share the window's width, so the table follows the window as it is resized
                let total = (ui.available_width() - 6.0).max(600.0);
                // a control that follows a game control shows its id in the keyboard column: give that column more of the width then
                let follows = list.iter().any(|c| c.get("like").is_some());
                let fr = if follows { [0.20f32, 0.09, 0.35, 0.13, 0.14, 0.09] } else { [0.24f32, 0.10, 0.22, 0.18, 0.18, 0.08] };
                let w = |k: usize| (total * fr[k] - 8.0).max(60.0);
                let cell = |ui: &mut egui::Ui, k: usize, f: &mut dyn FnMut(&mut egui::Ui)| { ui.allocate_ui_with_layout(egui::vec2(w(k), 0.0), Layout::top_down(Align::Min), |ui| { ui.set_min_width(w(k)); ui.set_max_width(w(k)); f(ui); }); };
                ui.horizontal_top(|ui| { for (k, h) in ["Control", "Kind", "Keyboard and mouse", "Gamepad", "Joystick and wheel", ""].iter().enumerate() { cell(ui, k, &mut |ui| { ui.label(RichText::new(*h).size(10.5).color(DIM).strong()); }); } });
                ui.separator();
                for (i, c) in list.iter().enumerate() {
                    let is_sel = c["kind"] == "select";
                    ui.horizontal_top(|ui| {
                        cell(ui, 0, &mut |ui| {
                            let half = ((w(0) - 10.0) / 2.0).max(40.0);
                            if is_sel { ui.label(RichText::new("speed range").color(DIM)); }
                            else { let mut t = c["label"].as_str().unwrap_or("").to_string(); if ui.add(egui::TextEdit::singleline(&mut t).desired_width(w(0) - 4.0).hint_text("label")).changed() { p2["item"]["control"][i]["label"] = json!(t); changed = true; } }
                            if c["kind"] == "axis" { ui.horizontal(|ui| { for x in 0..2 { let mut t = c["ends"][x].as_str().unwrap_or("").to_string(); if ui.add(egui::TextEdit::singleline(&mut t).desired_width(half).hint_text(if x == 1 { "positive end" } else { "negative end" })).changed() { let mut e = [c["ends"][0].as_str().unwrap_or("").to_string(), c["ends"][1].as_str().unwrap_or("").to_string()]; e[x] = t; p2["item"]["control"][i]["ends"] = json!(e); changed = true; } } }); }
                            ui.label(RichText::new(format!("{}.value", c["name"].as_str().unwrap_or(""))).size(10.5).color(DIM));
                        });
                        cell(ui, 1, &mut |ui| {
                            let mut kind = c["kind"].as_str().unwrap_or("axis").to_string();
                            ui.add_enabled_ui(!is_sel, |ui| egui::ComboBox::from_id_salt(("ckind", i)).selected_text(&kind).width((w(1) - 24.0).max(50.0)).show_ui(ui, |ui| {
                                for (k, _) in controls::KINDS { if ui.selectable_label(kind == k, k).clicked() { kind = k.to_string(); p2["item"]["control"][i]["kind"] = json!(k); if k == "axis" { if p2["item"]["control"][i].get("ends").is_none() { p2["item"]["control"][i]["ends"] = json!(["Down", "Up"]); } } else if let Some(o) = p2["item"]["control"][i].as_object_mut() { o.remove("ends"); } changed = true; } }
                            }));
                        });
                        for (d, dev) in controls::DEVS.iter().enumerate() {
                            cell(ui, 2 + d, &mut |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    if is_sel { ui.label(RichText::new("—").color(DIM)); return; }
                                    // a control that follows one of the game's own (`like`): its bindings are that control's, and the player's rebinding of it
                                    if let Some(l) = c.get("like") {
                                        match d {
                                            0 => {
                                                ui.label(RichText::new("follows").size(11.0).color(DIM));
                                                let mut t = l.as_str().unwrap_or("").to_string();
                                                if ui.add(egui::TextEdit::singleline(&mut t).desired_width((w(2) - 66.0).max(60.0)).hint_text("game control id, e.g. excavator.thumb")).on_hover_text("The id of one of the game's own controls: this control takes that control's keys, buttons and axes, and the player's rebinding of it, while it applies. Same kind only; never machines.drive or machines.steer.").changed() { p2["item"]["control"][i]["like"] = json!(t); changed = true; }
                                            }
                                            1 => { ui.label(RichText::new("(its bindings)").size(11.0).color(DIM)); }
                                            _ => { if ui.add(egui::Button::new(RichText::new("bind myself").size(11.0)).small()).on_hover_text("Stop following the game's control and give this control its own keys").clicked() { if let Some(o) = p2["item"]["control"][i].as_object_mut() { o.remove("like"); } changed = true; } }
                                        }
                                        return;
                                    }
                                    let cur = controls::binding_list(c, dev);
                                    for (si, t) in cur.iter().enumerate() {
                                        if ui.add(egui::Button::new(RichText::new(t).size(11.5)).small()).on_hover_text("Click to set again").clicked() { start = Some((i, d, si)); }
                                        if icon_button(ui, Icon::Cross, egui::vec2(16.0, 16.0), BG3, true).on_hover_text("Clear").clicked() { controls::set_binding(&mut p2["item"]["control"][i], dev, si, None); changed = true; }
                                    }
                                    if cur.len() < 2 && ui.add(egui::Button::new(RichText::new(if cur.is_empty() { "click to set" } else { "+" }).size(11.0).color(DIM)).small()).clicked() { start = Some((i, d, cur.len())); }
                                    if d == 2 && newest_build && ui.add(egui::Button::new(RichText::new("follow a game control").size(10.5).color(DIM)).small()).on_hover_text("Take a game control's bindings (staging build): this control then has no keys, buttons or axes of its own").clicked() {
                                        if let Some(o) = p2["item"]["control"][i].as_object_mut() { for k in ["key", "pad", "stick"] { o.remove(k); } o.insert("like".into(), json!("")); }
                                        changed = true;
                                    }
                                });
                            });
                        }
                        cell(ui, 5, &mut |ui| {
                            ui.horizontal(|ui| {
                                if icon_button(ui, Icon::Up, egui::vec2(20.0, 20.0), BG3, true).on_hover_text("Move up").clicked() { mv = Some((i, -1)); }
                                if icon_button(ui, Icon::Down, egui::vec2(20.0, 20.0), BG3, true).on_hover_text("Move down").clicked() { mv = Some((i, 1)); }
                                if icon_button(ui, Icon::Cross, egui::vec2(20.0, 20.0), BG3, true).on_hover_text("Remove this control").clicked() { del = Some(i); }
                            });
                        });
                    });
                    ui.separator();
                }
            });
        });
        // finish a capture
        if cancel { self.ctl_cap = None; }
        else if let (Some(g), true) = (got, self.ctl_cap.is_some()) {
            let c = self.ctl_cap.take().unwrap();
            let ctl = &p2["item"]["control"][c.index];
            let axis = ctl["kind"] == "axis";
            if axis && c.stage == 0 && !g.is_axis() { self.ctl_cap = Some(Cap { stage: 1, first: Some(g), typed: String::new(), ..c }); }
            else {
                let text = if axis { controls::axis_text(c.first.as_ref().unwrap_or(&g), if c.first.is_some() { Some(&g) } else { None }) } else { g.text() };
                if text.len() > 64 { self.say("A binding is at most 64 bytes.", true); }
                else {
                    controls::set_binding(&mut p2["item"]["control"][c.index], controls::DEVS[c.dev], c.slot, Some(&text));
                    changed = true;
                    if self.ctl_auto { if let Some((r, d)) = controls::next_empty(p2["item"]["control"].as_array().map_or(&[][..], |a| a.as_slice()), c.index, c.dev) { self.ctl_cap = Some(Cap { index: r, dev: d, slot: 0, stage: 0, first: None, typed: String::new(), stick_dev: c.stick_dev }); } }
                }
            }
        }
        if let Some((i, d, s)) = start { self.ctl_cap = Some(Cap { index: i, dev: d, slot: s, stage: 0, first: None, typed: String::new(), stick_dev: 0 }); }
        if let Some((i, d)) = mv { let j = i as i32 + d; if let Some(a) = p2["item"]["control"].as_array_mut() { if j >= 0 && (j as usize) < a.len() { a.swap(i, j as usize); changed = true; } } }
        if let Some(i) = del { if let Some(a) = p2["item"]["control"].as_array_mut() { a.remove(i); if a.is_empty() { p2["item"].as_object_mut().map(|o| o.remove("control")); } changed = true; self.ctl_cap = None; } }
        if let Some(k) = add {
            if list.len() >= 32 { self.say("An item has at most 32 control channels.", true); }
            else { let taken: Vec<String> = list.iter().filter_map(|c| c["name"].as_str().map(String::from)).collect(); let c = controls::new_control(k, &taken); if !p2["item"].is_object() { p2["item"] = json!({}); } p2["item"].as_object_mut().unwrap().entry("control").or_insert_with(|| json!([])).as_array_mut().unwrap().push(c); changed = true; }
        }
        if changed { self.commit(p2); }
    }

    /// The text of a script: the project's own edit if there is one, else the file in the mod's folder (read once).
    fn script_text(&mut self, file: &str) -> String {
        if let Some(t) = self.project()["scriptsText"][file].as_str() { return t.to_string(); }
        if let Some(t) = self.script_disk.get(file) { return t.clone(); }
        let t = self.api(Method::Post, "/api/script", &json!({"name": file})).ok().and_then(|v| v["text"].as_str().map(String::from)).unwrap_or_default();
        self.script_disk.insert(file.to_string(), t.clone());
        t
    }

    /// The Scripts window: the item's script slots, a code editor with Luau colouring, and what it is saved as.
    /// The Scripts pane (Tools → Scripts…, a JSON field's Edit…, or its tab).
    fn scripts_pane(&mut self, pane_ui: &mut egui::Ui) {
        let ctx = &pane_ui.ctx().clone();
        let mut open = true;
        let proj = self.project().clone();
        let slots = scripts::slots(&proj["item"]);
        if self.script_cur.as_ref().map_or(true, |k| !slots.iter().any(|s| &s.0 == k)) { self.script_cur = slots.first().map(|s| s.0.clone()); }
        let cur = self.script_cur.clone();
        let file = cur.as_ref().and_then(|k| slots.iter().find(|s| &s.0 == k)).map(|s| s.1.clone());
        let mut text = file.as_ref().map(|f| self.script_text(f)).unwrap_or_default();
        let (mut pick, mut add, mut revert, mut remove): (Option<String>, Option<&str>, bool, bool) = (None, None, false, false);
        let mut changed_text = false;
        let mut find_go: Option<bool> = None;
        let mut want_templates = false;
        let tune_names: Vec<String> = self.project()["item"]["tune"].as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default();
        let win_key = egui::Id::new("scripts-win-bottom");
        let _ = win_key;
        // in a pane the editor fills what is left of the pane below the bars
        let last_bottom: Option<f32> = Some(pane_ui.max_rect().bottom());
        pane_ui.scope(|ui| {
            // the script tabs wrap: a row wider than the pane would widen the whole pane's layout, and the editor below would run past its edge
            ui.horizontal_wrapped(|ui| {
                for (k, f) in &slots { if ui.selectable_label(!self.json_mode && cur.as_deref() == Some(k.as_str()), format!("{}  ·  {}", k, f)).clicked() { pick = Some(k.clone()); self.json_mode = false; } }
                if let Some(j) = &self.json_edit { let lab = format!("Data  ·  {}", j.req.label); if ui.selectable_label(self.json_mode, lab).on_hover_text("A field that holds JSON, opened from its Edit… button").clicked() { self.json_mode = true; } }
                for k in scripts::KEYS.iter().filter(|k| !slots.iter().any(|s| s.0 == **k)) { if ui.add(egui::Button::new(format!("+ {}", k)).small()).on_hover_text("Start a script for this with a template").clicked() { add = Some(*k); } }
                if ui.add(egui::Button::new("Templates…").small()).on_hover_text("Start a script from a template (yours or the built-in ones), or save this one as a template").clicked() { want_templates = true; }
            });
            if self.json_mode && self.json_edit.is_some() { ui.separator(); self.json_editor(ui); return; }
            let Some(f) = &file else { ui.add_space(8.0); ui.label(RichText::new("No script yet. Add one with a + button above.").color(DIM)); return; };
            let edited = proj["scriptsText"][f.as_str()].is_string();
            let hints = scripts::hint(&proj["item"], cur.as_deref().unwrap_or(""));
            if !hints.is_empty() {
                egui::CollapsingHeader::new(RichText::new("What this script can use").size(11.5).color(DIM)).id_salt("script-hint").default_open(false).show(ui, |ui| {
                    for t in &hints { ui.label(RichText::new(t).size(11.0).color(DIM)); ui.add_space(2.0); }
                });
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new(if edited { "edited here: written to the mod on export" } else { "as in the mod's file" }).size(11.0).color(if edited { ACC } else { DIM }));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(egui::Button::new(RichText::new("Stop using").color(ERR)).small()).on_hover_text("Take this script out of the item (the file is not touched)").clicked() { remove = true; }
                    if ui.add_enabled(edited, egui::Button::new("Revert to the file").small()).clicked() { revert = true; }
                });
            });
            ui.add_space(2.0);
            // find: Ctrl+F focuses the box, Enter or Next goes to the next match (Shift+Enter or Prev, the one before)
            let (find_id, edit_id) = (egui::Id::new("script-find"), egui::Id::new("script-edit"));
            if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F)) { ui.ctx().memory_mut(|m| m.request_focus(find_id)); }
            ui.horizontal(|ui| {
                ui.label(RichText::new("Find").size(11.0).color(DIM));
                let fr = ui.add(egui::TextEdit::singleline(&mut self.script_find).desired_width(170.0).id(find_id));
                if fr.changed() { self.script_hit = None; }
                if fr.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { find_go = Some(!ui.input(|i| i.modifiers.shift)); fr.request_focus(); }
                if ui.small_button("Next").clicked() { find_go = Some(true); }
                if ui.small_button("Prev").clicked() { find_go = Some(false); }
                if !self.script_find.is_empty() { let n = scripts::count_matches(&text, &self.script_find); ui.label(RichText::new(if n == 0 { "no match".to_string() } else { format!("{} match{}", n, if n == 1 { "" } else { "es" }) }).size(11.0).color(if n == 0 { ERR } else { DIM })); }
            });
            ui.add_space(2.0);
            // the editor fills the window: as many rows as fit below the find bar
            let row_h = ui.fonts_mut(|f| f.row_height(&egui::FontId::monospace(12.5)));
            // the height comes from where the window ended last frame (its own size), not from what the window offers, which lags a resize
            let room = last_bottom.map_or(ui.available_height(), |b| b - ui.cursor().top() - 8.0);
            let rows = ((room - 6.0) / row_h).floor().max(12.0) as usize;
            egui::ScrollArea::both().id_salt("scriptbody").auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    // the line numbers: one per line, in the editor's own font, starting as low as its first line (its frame is 3 px thick)
                    let lines = text.split('\n').count().max(1);
                    let nums: String = (1..=lines).map(|n| n.to_string()).collect::<Vec<_>>().join("\n");
                    ui.allocate_ui_with_layout(egui::vec2(34.0, 0.0), Layout::top_down(Align::Max), |ui| { ui.add_space(3.0); ui.add(egui::Label::new(RichText::new(nums).font(egui::FontId::monospace(12.5)).color(DIM)).wrap_mode(egui::TextWrapMode::Extend)); });
                    let mut lay = |ui: &egui::Ui, t: &dyn egui::TextBuffer, _w: f32| luau::layouter(ui, t, f32::INFINITY);
                    // auto-completion: the word being typed is matched against Luau, the game's calls, the tuning figures and the script's own words; Tab takes the chosen one,
                    // Up and Down choose, Esc puts the list away until the word changes. Keys are taken before the editor sees them.
                    let (comp_sel_id, comp_off_id) = (egui::Id::new("script-comp-sel"), egui::Id::new("script-comp-off"));
                    let mut comp: Vec<String> = vec![];
                    let mut comp_cur = 0usize;
                    let mut comp_pick: Option<usize> = None;
                    if ui.ctx().memory(|m| m.has_focus(edit_id)) {
                        let st = egui::TextEdit::load_state(ui.ctx(), edit_id).unwrap_or_default();
                        if let Some(r) = st.cursor.char_range().filter(|r| r.primary == r.secondary) {
                            comp_cur = r.primary.index.into();
                            let (_, pre) = complete::word_before(&text, comp_cur);
                            let off: Option<String> = ui.ctx().data(|d| d.get_temp(comp_off_id));
                            if off.as_deref() != Some(pre.as_str()) { comp = complete::candidates(&pre, &text, &tune_names, 8); }
                            if !comp.is_empty() {
                                let mut sel: usize = ui.ctx().data(|d| d.get_temp(comp_sel_id)).unwrap_or(0).min(comp.len() - 1);
                                if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)) { sel = (sel + 1) % comp.len(); }
                                if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)) { sel = (sel + comp.len() - 1) % comp.len(); }
                                if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) { ui.ctx().data_mut(|d| d.insert_temp(comp_off_id, pre.clone())); comp.clear(); }
                                if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab)) { comp_pick = Some(sel); }
                                ui.ctx().data_mut(|d| d.insert_temp(comp_sel_id, sel));
                            }
                        }
                    }
                    if let Some(k) = comp_pick.take().filter(|k| *k < comp.len()) {
                        let (nt, nc) = complete::accept(&text, comp_cur, &comp[k]);
                        text = nt;
                        let mut st = egui::TextEdit::load_state(ui.ctx(), edit_id).unwrap_or_default();
                        st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(nc))));
                        st.store(ui.ctx(), edit_id);
                        changed_text = true; comp.clear();
                    }
                    // Enter keeps the line's indent, and goes one level in after a block opens: taken before the editor sees the key, so it works however fast it is typed
                    if ui.ctx().memory(|m| m.has_focus(edit_id)) {
                        let st = egui::TextEdit::load_state(ui.ctx(), edit_id).unwrap_or_default();
                        if let Some(r) = st.cursor.char_range() {
                            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
                                let (p, s): (usize, usize) = (r.primary.index.into(), r.secondary.index.into());
                                let (a, b) = (p.min(s), p.max(s));
                                let byte = |ci: usize| text.char_indices().nth(ci).map_or(text.len(), |(bi, _)| bi);
                                let before: String = text.chars().take(a).collect();
                                let ins = format!("\n{}", scripts::auto_indent(&before));
                                text.replace_range(byte(a)..byte(b), &ins);
                                let mut st = st;
                                st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(a + ins.chars().count()))));
                                st.store(ui.ctx(), edit_id);
                                changed_text = true;
                            }
                        }
                    }
                    let out = egui::TextEdit::multiline(&mut text).id(edit_id).code_editor().desired_width(f32::INFINITY).desired_rows(rows.max(lines)).layouter(&mut lay).show(ui);
                    if out.response.changed() { changed_text = true; }
                    if let Some(fwd) = find_go.take() {
                        // from the last match, else from where the cursor is
                        let cur: usize = out.cursor_range.map_or(0, |r| { let (p, s): (usize, usize) = (r.primary.index.into(), r.secondary.index.into()); if fwd { p.max(s) } else { p.min(s) } });
                        let from = match self.script_hit { Some((a, b)) => if fwd { b } else { a }, None => cur };
                        self.script_hit = scripts::find(&text, &self.script_find, from, fwd);
                        if let Some((a, _)) = self.script_hit {
                            // bring the match into view; the Find box keeps the keyboard, so Enter goes on to the next one
                            let r = out.galley.pos_from_cursor(egui::text::CCursor::new(a));
                            ui.scroll_to_rect(egui::Rect::from_min_size(out.galley_pos + r.min.to_vec2() - egui::vec2(0.0, 40.0), egui::vec2(10.0, r.height() + 80.0)), None);
                        }
                    }
                    // the completion list, under the cursor; a click takes an entry
                    if !comp.is_empty() {
                        let at = out.galley_pos + out.galley.pos_from_cursor(egui::text::CCursor::new(comp_cur)).left_bottom().to_vec2() + egui::vec2(0.0, 2.0);
                        let sel: usize = ui.ctx().data(|d| d.get_temp(comp_sel_id)).unwrap_or(0).min(comp.len() - 1);
                        let mut clicked: Option<usize> = None;
                        egui::Area::new(egui::Id::new("script-comp-popup")).order(egui::Order::Foreground).fixed_pos(at).show(ui.ctx(), |ui| {
                            egui::Frame::popup(ui.style()).show(ui, |ui| {
                                for (k, c) in comp.iter().enumerate() { if ui.selectable_label(k == sel, RichText::new(c).monospace().size(12.0)).clicked() { clicked = Some(k); } }
                                ui.label(RichText::new("Tab takes it, Esc closes").size(10.0).color(DIM));
                            });
                        });
                        if let Some(k) = clicked { let (nt, nc) = complete::accept(&text, comp_cur, &comp[k]); text = nt; let mut st = egui::TextEdit::load_state(ui.ctx(), edit_id).unwrap_or_default(); st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(nc)))); st.store(ui.ctx(), edit_id); changed_text = true; ui.ctx().memory_mut(|m| m.request_focus(edit_id)); }
                    }
                    // the current match, drawn over its text
                    if let Some((a, b)) = self.script_hit.filter(|(_, b)| *b <= text.chars().count()) {
                        let (ra, rb) = (out.galley.pos_from_cursor(egui::text::CCursor::new(a)), out.galley.pos_from_cursor(egui::text::CCursor::new(b)));
                        if (ra.min.y - rb.min.y).abs() < 1.0 {
                            let r = egui::Rect::from_min_max(out.galley_pos + ra.min.to_vec2(), out.galley_pos + egui::vec2(rb.min.x, ra.max.y));
                            ui.painter().rect_filled(r.expand(1.0), 2.0, egui::Color32::from_rgba_unmultiplied(240, 184, 64, 90));
                        }
                    }
                });
            });
        });
        if want_templates { self.tpl = Some(templates::Tpl { list: templates::all(), ..Default::default() }); self.go(dock::Pane::Templates); }
        if let Some(k) = pick { self.script_cur = Some(k); }
        if let Some(k) = add { let mut p = self.project().clone(); scripts::add(&mut p, k); self.script_cur = Some(k.to_string()); self.commit(p); }
        if let (Some(f), true) = (&file, changed_text) { let mut p = self.project().clone(); if !p["scriptsText"].is_object() { p["scriptsText"] = json!({}); } p["scriptsText"][f.as_str()] = json!(text); self.commit(p); }
        if let (Some(f), true) = (&file, revert) { let mut p = self.project().clone(); if let Some(o) = p["scriptsText"].as_object_mut() { o.remove(f); } self.script_disk.remove(f); self.commit(p); }
        if let (Some(k), true) = (&cur, remove) { let mut p = self.project().clone(); scripts::remove(&mut p, k); self.commit(p); }
    }

    /// The Paint tab: areas and materials with colour pickers (changes recolour the model at once).
    fn paint_tab(&mut self, ui: &mut egui::Ui) {
        if self.project()["item"].is_null() { ui.label(RichText::new("  Open or start a vehicle first.").color(DIM)); return; }
        let mut proj = self.project().clone();
        let mats = self.scene.mats.clone();
        let picked: Vec<_> = self.scene.materials_of(&self.selection()).into_iter().filter_map(|i| mats.get(i).cloned()).collect();
        let schema = self.schema.clone();
        let mut changed = false;
        egui::ScrollArea::vertical().id_salt("paintbody").auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| { changed = paint::show(ui, &mut proj, &mats, &schema, &picked); ui.add_space(12.0); });
        });
        if changed { self.commit(proj); }
    }

    /// Delete a row (a control, a ram, a joint with its rams ...): one undo step brings it back.
    fn delete_unit(&mut self, table: &str, idx: usize) {
        let mut proj = self.project().clone();
        let Some(what) = graph::delete_at(&mut proj, table, idx) else { return };
        self.commit(proj);
        self.prop_row = None;
        self.gview.sel = None;
        self.say(format!("Deleted {}. Ctrl+Z brings it back.", what), false);
    }

    /// The Properties panel for a unit picked in the graph: what it is, buttons, and its fields (the same forms as the dock, in one column).
    fn prop_row_panel(&mut self, ui: &mut egui::Ui) {
        let Some((table, idx)) = self.prop_row.clone() else { return };
        let item = self.project()["item"].clone();
        let Some(row) = item[table.as_str()].get(idx) else { self.prop_row = None; return };
        let name = row["name"].as_str().filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| format!("{} {}", table.replace('_', " "), idx + 1));
        let title = self.schema["tables"][table.as_str()]["title"].as_str().unwrap_or(&table).to_string();
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(6.0, 22.0), Sense::hover());
            ui.painter().rect_filled(r, 2.0, hex(graph::table_color(&table)));
            ui.vertical(|ui| { ui.label(RichText::new(&name).strong().size(14.0)); ui.label(RichText::new(title).size(11.0).color(DIM)); });
        });
        ui.add_space(4.0);
        let mut advanced = false;
        let mut delete = false;
        let mut dup = false;
        ui.horizontal(|ui| {
            if ui.button("Advanced").on_hover_text("Open this row in the bottom panel, with everything around it").clicked() { advanced = true; }
            if ui.button("Duplicate").clicked() { dup = true; }
            if ui.add(egui::Button::new(RichText::new("Delete").color(ERR))).on_hover_text("Delete this row (Ctrl+Z brings it back)").clicked() { delete = true; }
        });
        ui.add_space(4.0);
        ui.separator();
        let mut proj = self.project().clone();
        let parts: Vec<String> = self.scene.objects.iter().map(|o| o.name.clone()).collect();
        let refs = forms::Refs::new(&proj["item"], &self.schema, parts);
        let schema = self.schema.clone();
        let build = if proj["branch"] == "stable" { "stable" } else { "staging" };
        let br = forms::Branch { profile: &schema["branches"][build] };
        let changed = forms::row(ui, &table, idx, &mut proj["item"], &schema, &refs, &br, "prop");
        if changed { self.commit(proj); }
        self.row_tools(ui, &table, idx);
        let ctx = ui.ctx().clone();
        self.connections_list(ui, &ctx, &table, idx);
        if advanced { if let Some(t) = graph::static_table(&table) { self.select_marker(&ctx, overlays::Marker { table: t, index: idx, at: [0.0; 3] }); } }
        if dup {
            let mut proj = self.project().clone();
            let mut c = proj["item"][table.as_str()][idx].clone();
            let taken: Vec<String> = proj["item"][table.as_str()].as_array().into_iter().flatten().filter_map(|r| r["name"].as_str().map(String::from)).collect();
            if let Some(nm) = c["name"].as_str().map(String::from) { c["name"] = json!(forms::unique(&nm, &taken)); }
            if let Some(a) = proj["item"][table.as_str()].as_array_mut() { a.insert(idx + 1, c); }
            self.commit(proj);
            self.prop_row = Some((table.clone(), idx + 1));
        }
        if delete { self.delete_unit(&table, idx); }
    }

    /// The Drive tab's wiring view: every unit that is connected, with what it reads and what reads it, as links to the units.
    fn drive_wiring(&mut self, ui: &mut egui::Ui) {
        let item = self.project()["item"].clone();
        if item.is_null() { return; }
        let g = graph::graph_model(&item, &self.schema);
        let ctx = ui.ctx().clone();
        let mut go: Option<String> = None;
        let label = |k: &str| g.node(k).map_or(k.to_string(), |n| n.label.clone());
        egui::CollapsingHeader::new(RichText::new("How the drive is wired").strong()).default_open(true).show(ui, |ui| {
            let mut any = false;
            for n in g.nodes.iter().filter(|n| n.table != "joint") {
                let reads: Vec<&graph::Edge> = g.edges.iter().filter(|e| e.to == n.key).collect();
                let read_by: Vec<&graph::Edge> = g.edges.iter().filter(|e| e.from == n.key).collect();
                if reads.is_empty() && read_by.is_empty() { continue; }
                any = true;
                ui.horizontal_wrapped(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(5.0, 14.0), Sense::hover());
                    ui.painter().rect_filled(r, 2.0, hex(graph::table_color(&n.table)));
                    if ui.link(RichText::new(&n.label).strong()).clicked() { go = Some(n.key.clone()); }
                    if !reads.is_empty() { ui.label(RichText::new("reads").size(10.5).color(DIM)); for e in &reads { if ui.link(label(&e.from)).on_hover_text(&e.label).clicked() { go = Some(e.from.clone()); } } }
                    if !read_by.is_empty() { ui.label(RichText::new("read by").size(10.5).color(DIM)); for e in &read_by { if ui.link(label(&e.to)).on_hover_text(&e.label).clicked() { go = Some(e.to.clone()); } } }
                });
            }
            if !any { ui.label(RichText::new("Nothing is connected yet.").size(11.0).color(DIM)); }
        });
        ui.add_space(6.0);
        ui.separator();
        if let Some(k) = go { self.graph_act(&ctx, graph::Act::Select(k)); }
    }

    /// What this row reads from and what reads it, from the signal graph; a click opens that unit.
    fn connections_list(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, table: &str, idx: usize) {
        let item = self.project()["item"].clone();
        let g = graph::graph_model(&item, &self.schema);
        let Some(me) = g.nodes.iter().find(|n| graph::row_of(&item, &n.key) == Some((table, idx))).map(|n| n.key.clone()) else { return };
        let reads: Vec<(String, String)> = g.edges.iter().filter(|e| e.to == me).map(|e| (e.from.clone(), e.label.clone())).collect();
        let read_by: Vec<(String, String)> = g.edges.iter().filter(|e| e.from == me).map(|e| (e.to.clone(), e.label.clone())).collect();
        if reads.is_empty() && read_by.is_empty() { return; }
        ui.add_space(6.0);
        ui.separator();
        section_label(ui, "Connections");
        let mut go: Option<String> = None;
        for (head, list) in [("Reads", &reads), ("Read by", &read_by)] {
            if list.is_empty() { continue; }
            ui.label(RichText::new(head).size(11.0).color(DIM));
            for (k, label) in list {
                let name = g.node(k).map_or(k.as_str(), |n| n.label.as_str());
                ui.horizontal(|ui| { if ui.link(name).clicked() { go = Some(k.clone()); } ui.label(RichText::new(label).size(10.5).color(DIM)); });
            }
        }
        if let Some(k) = go { self.graph_act(ctx, graph::Act::Select(k)); }
    }

    /// The Signals tab: which unit feeds which, as a graph you can pan, zoom and rearrange; a click opens the row, a right-click on a line disconnects it.
    fn signals_tab(&mut self, ui: &mut egui::Ui) {
        if self.project()["item"].is_null() { ui.label(RichText::new("  Open or start a vehicle first.").color(DIM)); return; }
        let ctx = ui.ctx().clone();
        let item = self.project()["item"].clone();
        let g = graph::graph_model(&item, &self.schema);
        let pos = graph::layout(&g, &self.project()["graphPos"]);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            for (name, col, dashed) in [("signal", hex(0x7fb3ff), false), ("link", hex(0x586070), true), ("read a step late", hex(0xf0c040), true), ("broken", hex(0xff6b6b), false)] {
                let (r, _) = ui.allocate_exact_size(egui::vec2(22.0, 14.0), Sense::hover());
                if dashed { ui.painter().extend(egui::Shape::dashed_line(&[r.left_center(), r.right_center()], Stroke::new(2.0, col), 4.0, 3.0)); } else { ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(2.0, col)); }
                ui.label(RichText::new(name).size(11.0).color(DIM));
                ui.add_space(6.0);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(8.0);
                ui.checkbox(&mut self.gview.snap, "Snap").on_hover_text("Nodes snap to a 5 px grid while you drag them");
                if ui.button("Auto layout").on_hover_text("Put every node back in its column").clicked() { self.graph_act(&ctx, graph::Act::AutoLayout); }
                if ui.button("Fit").on_hover_text("Fit the whole graph in the panel").clicked() { self.gview.fitted = false; }
                ui.label(RichText::new(format!("{}%", (self.gview.zoom * 100.0).round())).size(11.0).color(DIM));
                if g.problems.is_empty() { ui.label(RichText::new("every connection resolves").size(11.5).color(ACC)); }
                else { ui.label(RichText::new(format!("{} problem{}", g.problems.len(), if g.problems.len() == 1 { "" } else { "s" })).size(11.5).color(ERR)).on_hover_text(g.problems.join("\n")); }
            });
        });
        ui.add_space(2.0);
        let rect = ui.available_rect_before_wrap();
        if g.nodes.is_empty() {
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Nothing to connect yet: add a seat, an engine and controls (the Drive and Controls tabs).", egui::FontId::proportional(12.5), DIM);
            return;
        }
        if !self.gview.fitted {
            let (mut lo, mut hi) = (egui::pos2(f32::MAX, f32::MAX), egui::pos2(f32::MIN, f32::MIN));
            for p in pos.values() { lo = lo.min(*p); hi = hi.max(*p + egui::vec2(graph::NODE_W, graph::NODE_H)); }
            let size = hi - lo + egui::vec2(60.0, 60.0);
            let z = (rect.width() / size.x).min(rect.height() / size.y).clamp(0.3, 1.0);
            self.gview.zoom = z;
            self.gview.pan = (rect.size() - (hi - lo) * z) / 2.0 - lo.to_vec2() * z;
            self.gview.fitted = true;
        }
        let build = if self.project()["branch"] == "stable" { "stable" } else { "staging" };
        let lacks = forms::Branch { profile: &self.schema["branches"][build] };
        let addable: Vec<String> = graph::ADD.iter().flat_map(|(_, ts)| ts.iter()).filter(|t| !self.schema["tables"][**t].is_null() && !lacks.table_lacks(t) && groups::table_allowed(&self.project()["item"], self.project()["branch"] == "stable", t)).map(|t| t.to_string()).collect();
        let acts = graph::show(ui, rect, &g, &pos, &mut self.gview, &addable);
        for a in acts { self.graph_act(&ctx, a); }
    }

    /// The window that asks which input a dragged connection should set.
    fn link_window(&mut self, ctx: &egui::Context) {
        let Some(p) = &self.pending_link else { return };
        let mut chosen: Option<usize> = None;
        let mut close = false;
        egui::Window::new(p.title.clone()).id(egui::Id::new("link-window")).fixed_pos(p.at).collapsible(false).resizable(false).show(ctx, |ui| {
            for (i, c) in p.cands.iter().enumerate() {
                if ui.button(format!("{}{}", if c.cur { "• " } else { "" }, c.label)).clicked() { chosen = Some(i); }
            }
            ui.add_space(2.0);
            if ui.button("Cancel").clicked() { close = true; }
        });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { close = true; }
        if let Some(i) = chosen {
            let c = self.pending_link.take().unwrap().cands[i].clone();
            let mut proj = self.project().clone();
            graph::apply_cand(&mut proj["item"], &c);
            self.commit(proj);
            self.say(format!("Connected: {}", c.label), false);
        } else if close { self.pending_link = None; }
    }

    /// Carry out what the graph canvas asked for, through `commit` (so each is undoable, and a drag is one step).
    fn graph_act(&mut self, ctx: &egui::Context, a: graph::Act) {
        let mut proj = self.project().clone();
        match a {
            graph::Act::Select(key) => {
                // the unit shows in the Properties panel; the Advanced button there goes on to its row in the dock
                if let Some((table, index)) = graph::row_of(&proj["item"], &key) {
                    self.prop_row = Some((table.to_string(), index));
                    self.sel = None;
                    self.go(dock::Pane::Properties);
                    ctx.data_mut(|d| d.insert_temp(forms::hl_id(), (table.to_string(), index)));
                }
                return;
            }
            graph::Act::Delete(key) => {
                let Some((table, index)) = graph::row_of(&proj["item"], &key) else { return };
                self.delete_unit(table, index);
                return;
            }
            graph::Act::Move(key, p) => graph::set_pos(&mut proj, &key, p),
            graph::Act::PutBack(key) => { if let Some(o) = proj["graphPos"].as_object_mut() { o.remove(&key); } }
            graph::Act::AutoLayout => { if let Some(o) = proj.as_object_mut() { o.remove("graphPos"); } self.gview.fitted = false; }
            graph::Act::Link { from, to, at } => {
                let g = graph::graph_model(&proj["item"], &self.schema);
                let (Some(src), Some(dst)) = (g.node(&from).cloned(), g.node(&to).cloned()) else { return };
                let cands = graph::link_candidates(&proj["item"], &self.schema, &src, &dst);
                if cands.is_empty() { self.say(format!("{} has no input that takes {}.", dst.name, src.name), true); return; }
                self.pending_link = Some(PendingLink { at, title: format!("Connect {} → {}", src.name, dst.name), cands });
                return;
            }
            graph::Act::AddNode(table, p) => {
                let parts: Vec<String> = self.scene.objects.iter().map(|o| o.name.clone()).collect();
                let refs = forms::Refs::new(&proj["item"], &self.schema, parts);
                let existing = proj["item"][table.as_str()].as_array().cloned().unwrap_or_default();
                let row = forms::new_row(&table, &self.schema["tables"][table.as_str()], &existing, &proj["item"], &refs);
                if !proj["item"].is_object() { proj["item"] = json!({}); }
                let arr = proj["item"].as_object_mut().unwrap().entry(table.clone()).or_insert_with(|| json!([])).as_array_mut().unwrap();
                arr.push(row.clone());
                let n = arr.len();
                let name = row["name"].as_str().filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| format!("{}{}", table, if n > 1 { n.to_string() } else { String::new() }));
                let key = format!("{}:{}", table, name);
                graph::set_pos(&mut proj, &key, p);
                self.commit(proj);
                if let Some((t, i)) = graph::row_of(&self.project()["item"], &key) { self.select_marker(ctx, overlays::Marker { table: t, index: i, at: [0.0; 3] }); }
                return;
            }
            graph::Act::Disconnect { to, field } => {
                if !graph::clear_field(&mut proj["item"], &to, &field) { return; }
                self.say(format!("Cleared {} on {}.", field, to.split(':').nth(1).unwrap_or(&to)), false);
            }
        }
        self.commit(proj);
    }

    /// What drives each joint axis, as a table (a click on a row selects the joint).
    fn ram_overview(&mut self, ui: &mut egui::Ui) {
        let rows = rams::ram_rows(&self.project()["item"]);
        if rows.is_empty() { return; }
        ui.add_space(4.0);
        section_label(ui, "Ram overview");
        let mut click = None;
        egui::Grid::new("ramtab").striped(true).spacing([16.0, 5.0]).show(ui, |ui| {
            for h in ["Axis", "Range", "Driven by", "Asked by", "Rate", "Full stroke", "Relief"] { ui.label(RichText::new(h).size(10.5).color(DIM).strong()); }
            ui.end_row();
            for r in &rows {
                let col = match r.drive { rams::Drive::Ram | rams::Drive::Steer | rams::Drive::Spring => ACC, rams::Drive::Free => hex(0xc678dd), _ => DIM };
                if ui.add(egui::Label::new(RichText::new(&r.axis)).sense(Sense::click())).on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Select this joint").clicked() { click = Some(r.joint); }
                ui.label(&r.range);
                ui.label(RichText::new(&r.ram).color(col));
                ui.label(RichText::new(&r.asked_by).color(DIM));
                ui.label(&r.rate);
                ui.label(&r.stroke);
                ui.label(&r.relief);
                ui.end_row();
            }
        });
        ui.label(RichText::new("Full stroke is the joint's travel at the ram's full rate. A joint with no ram swings free between its stops; green arcs in the view are driven, purple ones are free.").size(10.5).color(DIM));
        if let Some(j) = click { let ctx = ui.ctx().clone(); self.select_marker(&ctx, overlays::Marker { table: "joint", index: j, at: [0.0; 3] }); }
        ui.add_space(6.0);
    }

    /// The shape edge nearest the pointer: each body's shapes seen in the frame the pose carries that body to (the camera as it is when nothing is posed).
    fn shape_edge_at(&self, only: usize, body_m: &HashMap<String, pose::Mat>, rect: egui::Rect, p: egui::Pos2, reach: f32) -> Option<(usize, usize)> {
        let item = &self.project()["item"];
        let mut best: Option<(f32, usize, usize)> = None;
        for (bi, b) in item["body"].as_array().into_iter().flatten().enumerate() {
            if only != usize::MAX && bi != only { continue; }
            let cam = self.cam.in_frame(b["name"].as_str().and_then(|n| body_m.get(n).copied()));
            if let Some(h) = shapes::shape_at_d(item, bi, &cam, rect, p, reach) { if best.map_or(true, |x| h.0 < x.0) { best = Some(h); } }
        }
        best.map(|x| (x.1, x.2))
    }

    /// One step of dragging a joint handle: a travel limit follows the pointer (degrees round to 1, 5 with Shift; metres to 1 cm, 5 cm), the axis snaps to +-x/y/z.
    fn drag_handle(&mut self, h: &overlays::Handle, p: egui::Pos2, rect: egui::Rect, snap: bool) {
        let mut proj = self.project().clone();
        if matches!(h.kind, overlays::HKind::Crown | overlays::HKind::Rise) {
            let ci = h.joint;
            let base = [h.pos[0], h.pos[1], h.pos[2]];
            let (o, d) = self.edit_cam.ray(p, rect);
            let Some(t) = overlays::closest_on_axis(o, d, base, [0.0, 1.0, 0.0]) else { return };
            let Some(ry) = overlays::container_rail_y(&proj["item"], ci) else { return };
            let y = base[1] + t;
            let step = if snap { 0.05f64 } else { 0.01 };
            let v = (((y - ry) as f64 / step).round() * step).clamp(0.0, 5.0);
            proj["item"]["container"][ci][if h.kind == overlays::HKind::Crown { "crown" } else { "load_rise" }] = json!(((v * 1000.0).round()) / 1000.0);
            self.commit(proj);
            return;
        }
        if h.kind == overlays::HKind::Normal {
            let Some(at) = overlays::v3(&proj["item"]["plane"][h.joint]["at"]) else { return };
            let Some(a) = overlays::snap_axis(&self.edit_cam, rect, at, p) else { return };
            proj["item"]["plane"][h.joint]["normal"] = json!([a[0] as f64, a[1] as f64, a[2] as f64]);
            self.commit(proj);
            return;
        }
        if let Some(ai) = h.ax {
            // one axis of a gimbal: the end of its travel follows the pointer round that axis
            let at = overlays::v3(&proj["item"]["joint"][h.joint]["at"]);
            let arow = &mut proj["item"]["joint"][h.joint]["axes"][ai];
            let (Some(at), Some(ax)) = (at, overlays::v3(&arow["axis"])) else { return };
            let Some(ang) = overlays::hinge_angle_at(&self.edit_cam, rect, p, at, ax) else { return };
            let step = if snap { 5.0 } else { 1.0 };
            let mut v = (((ang / step).round() * step).clamp(-175.0, 175.0)) as f64;
            let (lo, hi) = (arow["min_deg"].as_f64().unwrap_or(-30.0), arow["max_deg"].as_f64().unwrap_or(30.0));
            if h.kind == overlays::HKind::Min { v = v.min(hi - 1.0); arow["min_deg"] = json!(v); } else { v = v.max(lo + 1.0); arow["max_deg"] = json!(v); }
            self.commit(proj);
            return;
        }
        let row = &mut proj["item"]["joint"][h.joint];
        let (Some(at), Some(ax)) = (overlays::v3(&row["at"]), overlays::v3(&row["axis"])) else { return };
        match h.kind {
            overlays::HKind::Normal | overlays::HKind::Crown | overlays::HKind::Rise => return,
            overlays::HKind::Axis => { let Some(a) = overlays::snap_axis(&self.edit_cam, rect, at, p) else { return }; row["axis"] = json!([a[0] as f64, a[1] as f64, a[2] as f64]); }
            overlays::HKind::Min | overlays::HKind::Max => {
                let min = h.kind == overlays::HKind::Min;
                if row["kind"] == "hinge" {
                    let Some(ang) = overlays::hinge_angle_at(&self.edit_cam, rect, p, at, ax) else { return };
                    let step = if snap { 5.0 } else { 1.0 };
                    let mut v = (((ang / step).round() * step).clamp(-175.0, 175.0)) as f64;
                    let (lo, hi) = (row["min_deg"].as_f64().unwrap_or(-30.0), row["max_deg"].as_f64().unwrap_or(30.0));
                    if min { v = v.min(hi - 1.0); row["min_deg"] = json!(v); } else { v = v.max(lo + 1.0); row["max_deg"] = json!(v); }
                } else {
                    let (o, d) = self.edit_cam.ray(p, rect);
                    let Some(t) = overlays::closest_on_axis(o, d, at, viewport::norm(ax)) else { return };
                    let step = if snap { 0.05f64 } else { 0.01 };
                    let mut v = (((t as f64) / step).round() * step * 1000.0).round() / 1000.0;
                    v = v.clamp(-20.0, 20.0);
                    let (lo, hi) = (row["min"].as_f64().unwrap_or(0.0), row["max"].as_f64().unwrap_or(1.0));
                    if min { v = v.min(hi - 0.01); row["min"] = json!(v); } else { v = v.max(lo + 0.01); row["max"] = json!(v); }
                }
            }
        }
        self.commit(proj);
    }

    /// One step of a gizmo drag: the point goes to where the pointer's ray comes nearest the axis (shift snaps to 5 cm), through `commit`.
    fn drag_gizmo(&mut self, g: &Gz, p: egui::Pos2, rect: egui::Rect, snap: bool) {
        let (o, d) = self.edit_cam.ray(p, rect);
        let Some(t) = overlays::closest_on_axis(o, d, g.start, overlays::AXES[g.axis]) else { return };
        let mut v = g.start;
        v[g.axis] += t - g.t0;
        let q = |x: f32| -> f64 { let x = x as f64; if snap { (((x / 0.05).round() * 0.05) * 1000.0).round() / 1000.0 } else { (x * 1000.0).round() / 1000.0 } };
        let mut proj = self.project().clone();
        if g.table == "hose" || g.table == "hose_to" {
            let to = g.table == "hose_to";
            let Some(row) = forms::row_mut(&mut proj["item"], &format!("hose/{}", g.index)) else { return };
            let part = row[if to { "to" } else { "from" }].as_str().unwrap_or("").to_string();
            let Some((_, origin, m)) = self.hose_end(&part, [0.0; 3]) else { return };
            // the point as the pose stands, taken back into the part's own frame
            let off = pose::dir(&pose::inverse_rigid(&m), viewport::sub(v, origin));
            let off = self.scene.objects.iter().find(|o| o.name == part).map_or(off, |o| o.from_item(off));
            row[if to { "to_at" } else { "at" }] = json!([q(off[0]), q(off[1]), q(off[2])]);
            self.commit(proj);
            return;
        }
        if g.table == "pin" {
            let Some((name, _)) = self.ram_pin_list().into_iter().nth(g.index) else { return };
            let raw = self.pin_xf().map_or(v, |t| t.unpoint(v));
            proj["pins"][name.as_str()] = json!([q(raw[0]), q(raw[1]), q(raw[2])]);
            self.commit(proj);
            return;
        }
        let Some(row) = forms::row_mut(&mut proj["item"], &format!("{}/{}", g.table, g.index)) else { return };
        row[overlays::marker_key(g.table)] = json!([q(v[0]), q(v[1]), q(v[2])]);
        self.commit(proj);
    }

    /// The markers the view can pick: the item's points, and (for an opened mod's mesh) the ram pins, which are part origins.
    fn marker_list(&self) -> Vec<overlays::Marker> {
        let mut mk = overlays::markers(&self.project()["item"], &self.show);
        if self.project()["source"]["kind"] == "mesh" && self.show.rams {
            let xf = self.pin_xf();
            for (i, (name, at)) in self.ram_pin_list().into_iter().enumerate() {
                let at = match self.project()["pins"][name.as_str()].as_array().filter(|a| a.len() == 3) { Some(a) => { let raw = [0, 1, 2].map(|k| a[k].as_f64().unwrap_or(0.0) as f32); xf.map_or(raw, |t| t.point(raw)) } None => at };
                mk.push(overlays::Marker { table: "pin", index: i, at });
            }
        }
        // a hose's two fittings (the offset is from the part's origin, the part's own turn is not known here)
        if self.show.hoses {
            let item = &self.project()["item"];
            for (i, h) in item["hose"].as_array().into_iter().flatten().enumerate() {
                if let Some((at, _, _)) = overlays::v3(&h["at"]).and_then(|a| self.hose_end(h["from"].as_str().unwrap_or(""), a)) { mk.push(overlays::Marker { table: "hose", index: i, at }); }
                if let Some((at, _, _)) = overlays::v3(&h["to_at"]).and_then(|a| self.hose_end(h["to"].as_str().unwrap_or(""), a)) { mk.push(overlays::Marker { table: "hose_to", index: i, at }); }
            }
        }
        mk
    }
    /// Where a hose fitting stands now: the part's origin as posed plus the offset turned with the part. Also the posed origin and the part's matrix (identity at rest).
    fn hose_end(&self, part: &str, off: viewport::V3) -> Option<(viewport::V3, viewport::V3, pose::Mat)> {
        let i = self.scene.objects.iter().position(|o| o.name == part)?;
        let m = self.posed_mats.get(i).copied().unwrap_or(pose::IDENT);
        let origin = pose::point(&m, self.scene.objects[i].origin);
        // the offset is in the part's frame, the model's axes
        Some((viewport::add(origin, pose::dir(&m, self.scene.objects[i].to_item(off))), origin, m))
    }

    /// The rig's ram pins, each part once, in the order the view numbers them.
    fn ram_pin_list(&self) -> Vec<(String, viewport::V3)> {
        let mut seen: Vec<(String, viewport::V3)> = vec![];
        for (n, at) in overlays::ram_pins(&self.state["rig"], &self.scene.objects) { if !seen.iter().any(|s| s.0 == n) { seen.push((n, at)); } }
        seen
    }
    fn pin_xf(&self) -> Option<viewport::Xf> { viewport::Xf::from_item(&self.project()["item"]) }

    /// A click on a marker in the view selects its row: its tab opens, the row opens and its overlay turns white.
    fn select_marker(&mut self, ctx: &egui::Context, m: overlays::Marker) {
        let to_end = m.table == "hose_to";
        let m = if to_end { overlays::Marker { table: "hose", ..m } } else { m };
        ctx.data_mut(|d| { d.insert_temp(egui::Id::new("hose-end"), to_end); d.insert_temp(forms::hl_id(), (m.table.to_string(), m.index)); d.insert_temp(forms::open_id(m.table, m.index), true); d.insert_temp(forms::scroll_id(), (m.table.to_string(), m.index)); });
        if let Some((right, i)) = tab_of_where(m.table) { self.go(dock::Pane::from_tab(right, i)); }
        self.say(format!("{} {}", m.table.replace('_', " "), m.index + 1), false);
    }

    /// The model was clicked while a position was being picked: the point goes into the row; a row on a body takes the body the part rides on,
    /// and a tow point faces the way the surface does.
    fn apply_pick(&mut self, req: forms::PickReq, p: egui::Pos2, rect: egui::Rect) {
        let (o, d) = self.cam.ray(p, rect);
        // posed, the click lands on the part as it stands now; the point is stored in the model's rest frame (the part's matrix undone)
        let mats = if !self.posed_mats.is_empty() { Some(self.posed_mats.clone()) } else { None };
        let Some(mut h) = self.scene.pick_hit_posed(o, d, mats.as_deref()) else { self.say("No part under that click: click on the model.", true); self.pick = Some(req); return; };
        let mut pt = viewport::add(o, viewport::mul(d, h.t));
        if let Some(m) = mats.as_ref().and_then(|ms| ms.get(h.obj)) { let inv = pose::inverse_rigid(m); pt = pose::point(&inv, pt); h.normal = pose::dir(&inv, h.normal); }
        let mut proj = self.project().clone();
        let body = body_of_part(&proj["item"], &self.scene.objects, h.obj);
        let r3 = |v: f32| (v as f64 * 1000.0).round() / 1000.0;
        if req.key == "+shape" {
            let b: usize = req.row.trim_start_matches("body/").parse().unwrap_or(usize::MAX);
            let n = proj["item"]["body"][b]["shape"].as_array().map_or(0, |a| a.len());
            if n >= 64 { self.say("A body holds at most 64 shapes.", true); return; }
            if !proj["item"]["body"][b]["shape"].is_array() { self.say("That body is gone.", true); return; }
            proj["item"]["body"][b]["shape"].as_array_mut().unwrap().push(json!({"box": [0.25, 0.25, 0.25], "at": [r3(pt[0]), r3(pt[1]), r3(pt[2])]}));
            self.commit(proj);
            self.sel = None; self.msel.clear(); self.prop_row = Some(("body".into(), b)); self.shape_sel = Some((b, n));
            self.say("Box added: move and size it with the handles.", false);
            return;
        }
        let Some(row) = forms::row_mut(&mut proj["item"], &req.row) else { self.say("That row is gone.", true); return };
        row[req.key.as_str()] = json!([r3(pt[0]), r3(pt[1]), r3(pt[2])]);
        if row.get("body").is_some() && matches!(req.key.as_str(), "at" | "eye") { if let Some(b) = body { row["body"] = json!(b); } }
        if req.row.starts_with("recovery/") { if let Some(s) = side_from_normal(h.normal) { row["side"] = json!(s); } }
        self.commit(proj);
        let part = self.scene.objects[h.obj].name.clone();
        self.say(format!("Set on {} at ({:.2}, {:.2}, {:.2})", part, pt[0], pt[1], pt[2]), false);
    }

    fn viewport(&mut self, ui: &mut egui::Ui, rect: egui::Rect, resp: &egui::Response) {
        self.view_rect = Some(rect);
        let painter = ui.painter_at(rect);
        self.view_aspect = rect.width() / rect.height().max(1.0);
        // the pose: where each body stands, each part's matrix, and the parts' origins as posed (the ram pins follow them)
        { let p = self.project(); let ex: HashSet<usize> = if p["source"]["kind"] == "blend" { if self.show_left_out { HashSet::new() } else { (0..self.scene.objects.len()).filter(|&i| outliner::assign_of(p, &self.scene.objects[i].name).1).collect() } } else if self.show_tool && has_tool_mount(&p["item"]) { HashSet::new() } else { outliner::model_left_out(p, &self.scene.objects) }; if ex != self.scene.excluded { self.scene.excluded = ex; } }
        let posed = pose::is_posed(&self.pose);
        // the rig's rockers and rams are laid from the bodies at rest too: their parts are modelled off to one side and belong between their pins
        let rigged = ["rocker_link", "pinned_ram", "cylinder", "tp_linkage", "driveshaft", "telescope"].iter().any(|k| self.state["rig"][*k].as_array().map_or(false, |a| !a.is_empty()));
        let lay = posed || rigged;
        let t_pose = Instant::now();
        // where every body and part stands depends only on the project, the rig, the pose and the scene: it is worked out again when one of them changes, not every frame
        // (a rig of hundreds of rows made it most of a frame)
        let cached = self.pose_cache.as_ref().filter(|c| c.lay == lay && c.gen == self.scene.generation && c.pose == self.pose && c.proj == *self.project() && c.rig == self.state["rig"]).map(|c| c.out.clone());
        let (body_m, obj_m, posed_objs): (HashMap<String, pose::Mat>, Vec<pose::Mat>, Vec<viewport::Obj>) = if let Some(c) = cached { c } else if lay {
            let item = &self.project()["item"];
            let b = pose::body_mats(item, &self.pose);
            let mut om = pose::object_mats(self.project(), &self.state["rig"], &self.scene.objects, &b);
            let axes = viewport::Xf::from_item(item).map_or([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], |t| t.axes());
            pose::rig_mats(self.project(), &self.state["rig"], &self.scene.objects, &b, &mut om, axes);
            pose::susp_mats(self.project(), &self.state["rig"], &self.pose, &self.scene.objects, &b, &mut om);
            let po = self.scene.objects.iter().enumerate().map(|(i, o)| viewport::Obj { origin: pose::point(&om[i], o.origin), aim: pose::dir(&om[i], o.aim), ..o.clone() }).collect();
            (b, om, po)
        } else { (HashMap::new(), vec![], vec![]) };
        if cached_miss(&self.pose_cache, lay, self.scene.generation, &self.pose, self.project(), &self.state["rig"]) {
            self.pose_cache = Some(PoseCache { lay, gen: self.scene.generation, pose: self.pose.clone(), proj: self.project().clone(), rig: self.state["rig"].clone(), out: (body_m.clone(), obj_m.clone(), posed_objs.clone()) });
        }
        self.posed_mats = obj_m.clone();
        self.prof("viewport: the pose", t_pose);
        let t_input = Instant::now();
        {
            if self.color_mode != self.last_color_mode { self.last_color_mode = self.color_mode; self.scene.invalidate(); }
            if self.color_mode == 2 {
                // by body: every part takes the colour of the body it rides
                let nb = self.project()["item"]["body"].as_array().map_or(0, |a| a.len());
                let rm = pose::rig_map(self.project(), &self.state["rig"], &self.scene.objects);
                let binds: Vec<Option<usize>> = (0..self.scene.objects.len()).map(|i| pose::bind_of_project(self.project(), &rm, &self.scene.objects, i).and_then(|b| self.project()["item"]["body"].as_array().and_then(|a| a.iter().position(|x| x["name"] == b.as_str())))).collect();
                let sig = binds.iter().fold(1469598103934665603u64 ^ nb as u64, |h, b| (h ^ b.map_or(0xffff, |x| x as u64)).wrapping_mul(1099511628211)) | 1;
                let cols: Vec<Option<viewport::V3>> = binds.iter().map(|b| Some(match b { Some(bi) => { let c = overlays::BODY_COLORS[*bi % overlays::BODY_COLORS.len()]; [(c >> 16) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0] } None => [0.4, 0.4, 0.42] })).collect();
                self.scene.recolor_objects(&cols, sig);
            } else {
                let cols: Vec<viewport::V3> = if self.color_mode == 1 { self.scene.mats.iter().map(|m| m.color).collect() } else { self.scene.mats.iter().map(|m| paint::eff_color(self.project(), m)).collect() };
                self.scene.recolor(&cols);
            }
        }
        let ctx = ui.ctx().clone();
        if let Some(req) = ctx.data_mut(|d| d.remove_temp::<forms::PickReq>(forms::pick_id())) { self.pick = Some(req); }
        let hl: Option<(String, usize)> = ctx.data(|d| d.get_temp(forms::hl_id()));
        if self.pick.is_some() { if ui.input(|i| i.key_pressed(egui::Key::Escape)) { self.pick = None; } else if resp.hovered() { ctx.set_cursor_icon(CursorIcon::Crosshair); } }
        if self.want_frame { self.want_frame = false; if let Some(b) = self.scene.bounds { self.cam.frame(b, self.view_aspect); } }
        // input
        // the move gizmo: arrows on the selected marker; dragging one moves the point along its axis
        let mks = self.marker_list();
        let sel_ji = hl.as_ref().and_then(|(t, i)| overlays::joint_of(&self.project()["item"], t, *i));
        let sel_key: Option<(String, usize)> = match (&hl, sel_ji) { (Some((t, _)), Some(j)) if t != "joint" => Some(("joint".to_string(), j)), (Some((t, i)), _) => Some((t.clone(), *i)), _ => None };
        let hose_to: bool = ui.ctx().data(|d| d.get_temp(egui::Id::new("hose-end"))).unwrap_or(false);
        // posed machines can be edited where the pose stands, except while simulating (the pose then moves under the pointer)
        let locked = posed && self.sim_on;
        let sel_owner: Option<String> = if !posed || locked { None } else if let (Some((b, _)), true) = (self.shape_sel, self.show.boxes) { self.project()["item"]["body"][b]["name"].as_str().map(String::from) } else { sel_key.as_ref().filter(|(t, _)| t != "hose").and_then(|(t, i)| overlays::owner_body(&self.project()["item"], t, *i)) };
        self.edit_cam = self.cam.in_frame(sel_owner.and_then(|o| body_m.get(&o).copied()));
        let sel_marker = sel_key.as_ref().filter(|(t, i)| if posed { t == "hose" || (!locked && overlays::owner_body(&self.project()["item"], t, *i).is_some()) } else { true }).and_then(|(t, i)| { let t = if t == "hose" && hose_to { "hose_to" } else { t.as_str() }; mks.iter().find(|m| m.table == t && m.index == *i) }).cloned();
        let ptr = ui.input(|i| i.pointer.hover_pos());
        let sel_shape: Option<Value> = self.shape_sel.filter(|_| !locked && self.show.boxes).and_then(|(b, s)| shapes::value_of(&self.project()["item"], b, s)).filter(|s| shapes::geom(s).is_some());
        let hover_sh = match (&sel_shape, ptr) { (Some(s), Some(p)) if rect.contains(p) && self.shape_drag.is_none() && self.gz.is_none() && self.jh.is_none() && self.pick.is_none() => shapes::handle_at(s, self.shape_mode, &self.edit_cam, rect, p), _ => None };
        if hover_sh.is_some() { ctx.set_cursor_icon(CursorIcon::Grab); }
        // the selected joint's handles: the two ends of its travel and its axis
        let handles = if (self.show.joints || self.show.rams) && !locked { sel_ji.map(|ji| overlays::joint_handles(&self.project()["item"], ji)).unwrap_or_default() } else { vec![] };
        let handles = if let (Some((t, i)), true) = (hl.as_ref(), self.show.planes && !locked) { if t == "plane" { overlays::plane_handles(&self.project()["item"], *i) } else { handles } } else { handles };
        let handles = if let (Some((t, i)), true) = (hl.as_ref(), self.show.boxes && !locked) { if t == "container" { overlays::container_handles(&self.project()["item"], *i) } else { handles } } else { handles };
        let hover_h = match ptr { Some(p) if rect.contains(p) && self.gz.is_none() && self.jh.is_none() && self.pick.is_none() => overlays::handle_at(&handles, &self.edit_cam, rect, p, 10.0), _ => None };
        self.hot_handle = self.jh.as_ref().and_then(|h| handles.iter().position(|x| x.kind == h.kind && x.joint == h.joint && x.ax == h.ax)).or(hover_h);
        if hover_h.is_some() { ctx.set_cursor_icon(CursorIcon::Grab); }
        let hover_axis = match (&sel_marker, ptr) { (Some(m), Some(p)) if rect.contains(p) && self.gz.is_none() && self.pick.is_none() && hover_h.is_none() && self.jh.is_none() => overlays::gizmo_axis_at(&self.edit_cam, rect, m.at, p, 9.0), _ => None };
        if hover_axis.is_some() { ctx.set_cursor_icon(CursorIcon::Grab); }
        if resp.drag_started_by(egui::PointerButton::Primary) && self.pick.is_none() {
            let origin = ui.input(|i| i.pointer.press_origin());
            let sh_start = match (&sel_shape, self.shape_sel, origin) { (Some(s), Some((b, si)), Some(o)) => shapes::handle_at(s, self.shape_mode, &self.edit_cam, rect, o).and_then(|h| shapes::begin(s, h, b, si, &self.edit_cam, rect, o)), _ => None };
            if let Some(d) = sh_start { self.shape_extra0 = self.shape_extra.iter().filter_map(|&(b, si)| shapes::value_of(&self.project()["item"], b, si).map(|v| ((b, si), v))).collect(); self.shape_drag = Some(d); }
            else if let Some(h) = origin.and_then(|o| overlays::handle_at(&handles, &self.edit_cam, rect, o, 12.0)).map(|i| handles[i].clone()) { self.jh = Some(h); }
            else if let (Some(m), Some(ax), Some(p)) = (&sel_marker, hover_axis, resp.interact_pointer_pos()) {
                let (o, d) = self.edit_cam.ray(p, rect);
                if let Some(t0) = overlays::closest_on_axis(o, d, m.at, overlays::AXES[ax]) { self.gz = Some(Gz { table: m.table, index: m.index, axis: ax, start: m.at, t0 }); }
            }
            // Shift-drag on empty space draws a selection rectangle
            if self.shape_drag.is_none() && self.jh.is_none() && self.gz.is_none() && ui.input(|i| i.modifiers.shift) { self.marquee = origin.map(|o| (o, o)); }
        }
        if let Some(d) = self.shape_drag.clone() {
            if resp.dragged_by(egui::PointerButton::Primary) || resp.drag_stopped() {
                if let Some(p) = ui.input(|i| i.pointer.latest_pos()) {
                    let snap = ui.input(|i| i.modifiers.shift);
                    let edges = if ui.input(|i| i.modifiers.alt) { None } else { Some(shapes::planes(&self.project()["item"], (d.body, d.si))) };
                    if let Some(s) = shapes::apply(&d, &self.edit_cam, rect, p, snap, edges.as_ref()) {
                        let mut proj = self.project().clone();
                        if matches!(d.handle, shapes::Handle::Move(_)) && !self.shape_extra0.is_empty() { if let (Some(a0), Some(a1)) = (overlays::v3(&d.shape0["at"]), overlays::v3(&s["at"])) { shapes::move_extras(&mut proj["item"], &self.shape_extra0, [a1[0] - a0[0], a1[1] - a0[1], a1[2] - a0[2]]); } }
                        if shapes::store(&mut proj["item"], d.body, d.si, s) { self.commit(proj); }
                    }
                }
            }
            if resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) { self.shape_drag = None; }
        } else if let Some(h) = self.jh.clone() {
            if resp.dragged_by(egui::PointerButton::Primary) || resp.drag_stopped() { if let Some(p) = ui.input(|i| i.pointer.latest_pos()) { let snap = ui.input(|i| i.modifiers.shift); self.drag_handle(&h, p, rect, snap); } }
            if resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) { self.jh = None; }
        } else if let Some(g) = self.gz.clone() {
            if resp.dragged_by(egui::PointerButton::Primary) || resp.drag_stopped() { if let Some(p) = ui.input(|i| i.pointer.latest_pos()) { let snap = ui.input(|i| i.modifiers.shift); self.drag_gizmo(&g, p, rect, snap); } }
            if resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) { if self.gz.as_ref().map_or(false, |g| g.table == "pin") { match self.api(Method::Post, "/api/rescene", &json!({})) { Ok(_) => { let keep = (self.prop_row.clone(), self.sel); self.reload_scene(false); self.prop_row = keep.0; self.sel = keep.1; } Err(e) => self.say(e, true) } } self.gz = None; }
        } else if let Some((a, _)) = self.marquee {
            if let Some(p) = ui.input(|i| i.pointer.latest_pos()) { self.marquee = Some((a, p)); }
            if resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
                let (a, b) = self.marquee.take().unwrap_or((a, a));
                let r = egui::Rect::from_two_pos(a, b);
                if r.width() > 4.0 || r.height() > 4.0 {
                    let inside: Vec<usize> = (0..self.scene.objects.len()).filter(|i| !self.scene.hidden.contains(i) && !self.scene.excluded.contains(i) && self.scene.objects[*i].count > 0).filter(|&i| {
                        let o = &self.scene.objects[i];
                        let c = [0, 1, 2].map(|k| (o.bbox[0][k] + o.bbox[1][k]) / 2.0);
                        let c = obj_m.get(i).map_or(c, |m| pose::point(m, c));
                        self.cam.project(c, rect).map_or(false, |p| r.contains(p))
                    }).collect();
                    if ui.input(|i| i.modifiers.command || i.modifiers.ctrl) { let mut all = self.selection(); for i in inside { if !all.contains(&i) { all.push(i); } } self.msel = all.iter().copied().collect(); self.sel = all.last().copied(); }
                    else { self.msel = inside.iter().copied().collect(); self.sel = inside.last().copied(); }
                    self.prop_row = None; self.shape_sel = None;
                    self.say(format!("{} part{} selected.", self.msel.len(), if self.msel.len() == 1 { "" } else { "s" }), false);
                }
            }
        } else if resp.dragged_by(egui::PointerButton::Primary) { let d = resp.drag_delta(); self.cam.orbit(d.x, d.y); }
        if resp.dragged_by(egui::PointerButton::Secondary) || resp.dragged_by(egui::PointerButton::Middle) { let d = resp.drag_delta(); self.cam.pan(d.x, d.y, rect.height(), self.state["settings"]["panByDistance"].as_bool().unwrap_or(true)); }
        if resp.hovered() {
            let s = ui.input(|i| i.smooth_scroll_delta.y);
            if s != 0.0 { self.cam.zoom(s); }
            if ui.input(|i| i.key_pressed(egui::Key::F)) && !self.sim_owns(egui::Key::F) { if let Some(b) = self.scene.bounds { self.cam.frame(b, self.view_aspect); } }
            let (kh, shift, alt) = ui.input(|i| (i.key_pressed(egui::Key::H), i.modifiers.shift, i.modifiers.alt));
            let kh = kh && !self.sim_owns(egui::Key::H);
            if kh && !ctx.egui_wants_keyboard_input() {
                if alt { self.scene.hidden.clear(); }
                else if let Some(s) = self.sel { if shift { self.scene.hidden = (0..self.scene.objects.len()).filter(|i| *i != s).collect(); } else { self.scene.hidden.insert(s); self.sel = None; } }
            }
        }
        if resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                if let Some(req) = self.pick.clone().filter(|r| r.row.starts_with("rignum/")) {
                    // a hub or a frame for a rig row: the nearest one shown
                    let near = self.rig_pick_marks(&req).into_iter().filter_map(|(i, at, _)| Some((i, self.cam.project(at, rect)?.distance(p)))).filter(|x| x.1 < 18.0).min_by(|a, b| a.1.total_cmp(&b.1));
                    if let Some((i, _)) = near { self.pick = None; self.apply_rig_pick(req, i); }
                }
                else if let Some(req) = self.pick.take() { self.apply_pick(req, p, rect); }
                else if let Some((b, si)) = (if locked || !self.show.boxes || !matches!(self.pick_mode, 0 | 2) { None } else { self.prop_row.as_ref().filter(|(t, _)| t == "body").map(|(_, b)| *b).and_then(|b| self.shape_edge_at(b, &body_m, rect, p, 7.0)) }) { self.shape_sel = Some((b, si)); }
                else if let Some(m) = { let all: Vec<overlays::Marker> = self.marker_list().into_iter().filter(|m| (!locked || m.table.starts_with("hose")) && mode_takes_marker(self.pick_mode, m.table)).collect(); if posed { let (hose, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(|m| m.table.starts_with("hose")); overlays::marker_at_posed(&rest, &self.project()["item"], &body_m, &self.cam, rect, p, 14.0).or_else(|| overlays::marker_at(&hose, &self.cam, rect, p, 14.0)) } else { overlays::marker_at(&all, &self.cam, rect, p, 14.0) } }  { self.select_marker(&ctx, m); }
                else if let Some(ji) = (if self.show.rams && !locked && matches!(self.pick_mode, 0 | 3 | 4) { overlays::arc_hit_posed(&self.project()["item"], if posed { Some(&body_m) } else { None }, &self.cam, rect, p, 8.0) } else { None }) { self.select_marker(&ctx, overlays::Marker { table: "joint", index: ji, at: [0.0; 3] }); }
                else if let Some((b, si)) = (if locked || !self.show.boxes || !matches!(self.pick_mode, 0 | 2) || ui.input(|i| i.modifiers.alt) { None } else { { let item = &self.project()["item"]; let edge = self.shape_edge_at(usize::MAX, &body_m, rect, p, if self.pick_mode == 2 { 11.0 } else { 7.0 }); // with only shapes to pick, a click inside a box takes it too
                    if self.pick_mode == 2 && !posed { edge.or_else(|| shapes::shape_inside(item, &self.cam, rect, p, None)) } else { edge } } }) { if ui.input(|i| i.modifiers.command) && self.shape_sel.is_some() && self.shape_sel != Some((b, si)) {
                    if let Some(k) = self.shape_extra.iter().position(|e| *e == (b, si)) { self.shape_extra.remove(k); } else { self.shape_extra.push((b, si)); }
                } else { self.shape_extra.clear(); self.sel = None; self.msel.clear(); self.prop_row = Some(("body".into(), b)); self.shape_sel = Some((b, si)); } }
                else if !matches!(self.pick_mode, 0 | 1) { if !ui.input(|i| i.modifiers.command) { self.select_only(None); self.shape_sel = None; } }
                else {
                    let (o, d) = self.cam.ray(p, rect);
                    let mut hit = self.scene.pick_hit_posed(o, d, if lay { Some(&obj_m) } else { None }).map(|h| h.obj);
                    // a part with no geometry (a mark such as <part>_grip) is picked by its origin, a few pixels round it
                    if self.show.points {
                        let near = (0..self.scene.objects.len()).filter(|i| self.scene.objects[*i].count == 0 && !self.scene.hidden.contains(i) && !self.scene.excluded.contains(i))
                            .filter_map(|i| { let og = self.scene.objects[i].origin; let og = obj_m.get(i).filter(|_| lay).map_or(og, |m| pose::point(m, og)); self.cam.project(og, rect).map(|s| (s.distance(p), i)) })
                            .filter(|(dist, _)| *dist <= 9.0).min_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
                        if let Some((_, i)) = near { hit = Some(i); }
                    }
                    let add = ui.input(|i| i.modifiers.command || i.modifiers.ctrl);
                    // nothing of the machine under the pointer: the previewed tool may be
                    let tool_hit = hit.is_none() && !add && self.tool.as_ref().map_or(false, |t| !self.tool_mats_last.is_empty() && t.scene.pick_hit_posed(o, d, Some(&self.tool_mats_last)).is_some());
                    if tool_hit { self.select_only(None); self.tool_sel = true; }
                    else { match (hit, add) { (Some(h), true) => self.select_toggle(h), (h, _) => self.select_only(h) } }
                }
            }
        }
        // the scene
        painter.rect_filled(rect, 0.0, BG0);
        let (f, r, u) = self.cam.basis();
        let light = viewport::add(viewport::sub(viewport::mul(r, 0.5), f), viewport::mul(u, 0.9));
        // a tool previewed on the machine: its triangles follow the machine's in the one vertex buffer, and its parts are drawn with their own matrices
        self.tool_sync();
        let tool_key = self.tool.as_ref().map(|t| (t.id.clone(), t.scene.generation));
        // the view's own buffer is filled from this whenever its number changes (in the paint callback, so a frame that is never painted loses nothing)
        if self.uploaded != self.scene.generation || self.tool_uploaded != tool_key {
            self.uploaded = self.scene.generation; self.tool_uploaded = tool_key;
            let mut soup = self.scene.soup.clone();
            if let Some(t) = &self.tool { soup.extend_from_slice(&t.scene.soup); }
            self.soup = std::sync::Arc::new(soup);
            self.soup_n += 1;
        }
        let tool_pose: HashMap<String, f64> = self.pose.iter().filter_map(|(k, v)| k.strip_prefix("tool.").map(|k| (k.to_string(), *v))).collect();
        let tool_mats: Option<Vec<pose::Mat>> = self.tool.as_ref().and_then(|t| { let a = toolview::attach(&self.project()["item"], &body_m, t.item())?; Some(toolview::part_mats(t, &a, &tool_pose)) });
        let mut hi: Vec<(usize, usize, [f32; 16])> = self.selection().iter().filter_map(|&i| self.scene.objects.get(i).map(|o| (o.first, o.count, obj_m.get(i).copied().unwrap_or(pose::IDENT)))).collect();
        if let (true, Some(t)) = (self.tool_sel, &self.tool) {
            let off = self.scene.soup.len() / 9;
            for (i, o) in t.scene.objects.iter().enumerate().filter(|(i, _)| !t.left_out.contains(i)) { hi.push((o.first + off, o.count, self.tool_mats_last.get(i).copied().unwrap_or(pose::IDENT))); }
        }
        self.prof("viewport: input and picking", t_input);
        let t_gl = Instant::now();
        self.tool_mats_last = tool_mats.clone().unwrap_or_default();
        let mut models = if lay { Some(obj_m.clone()) } else if !self.scene.hidden.is_empty() || !self.scene.excluded.is_empty() || tool_mats.is_some() { Some(vec![pose::IDENT; self.scene.objects.len()]) } else { None };
        let mut ranges: Vec<(usize, usize)> = self.scene.objects.iter().enumerate().map(|(i, o)| (o.first, if self.scene.hidden.contains(&i) || self.scene.excluded.contains(&i) { 0 } else { o.count })).collect();
        if let (Some(t), Some(tm)) = (&self.tool, tool_mats) {
            // the tool's parts come after the machine's in the buffer: their first vertices are offset by the machine's
            let off = self.scene.soup.len() / 9;
            ranges.extend(t.scene.objects.iter().enumerate().map(|(i, o)| (o.first + off, if t.left_out.contains(&i) || t.scene.hidden.contains(&i) { 0 } else { o.count })));
            if let Some(v) = models.as_mut() { v.extend(tm); }
        }
        painter.add(viewport::callback(rect, self.gl.clone(), viewport::Draw { vp: self.cam.view_proj(rect.width() / rect.height().max(1.0)), light, hi, soup: self.soup.clone(), key: self.soup_n, models, ranges }));
        // the ground grid (no axis lines: the legend at the top left names the axes)
        let line = |a: viewport::V3, b: viewport::V3, c: Color32, w: f32| if let (Some(p), Some(q)) = (self.cam.project(a, rect), self.cam.project(b, rect)) { painter.line_segment([p, q], Stroke::new(w, c)); };
        if self.show.grid {
        for k in -10..=10 {
            let c = if k == 0 { hex(0x3a3d48) } else { hex(0x23252d) };
            line([k as f32, 0.0, -10.0], [k as f32, 0.0, 10.0], c, 1.0);
            line([-10.0, 0.0, k as f32], [10.0, 0.0, k as f32], c, 1.0);
        }
        }
        self.prof("viewport: model draw call", t_gl);
        let t_ov = Instant::now();
        { let cx = overlays::Cx { susp: &self.pose, rig: &self.state["rig"], objs: if lay { &posed_objs } else { &self.scene.objects }, bodies: &body_m, posed, hl: hl.as_ref().map(|(t, i)| (t.as_str(), *i)), hot_handle: self.hot_handle, mats: if lay { &obj_m } else { &[] }, rest: &self.scene.objects };
          if self.shapes_off.is_empty() { overlays::draw(&painter, &self.cam, rect, &self.project()["item"], &self.show, &cx); } else { let mut it = self.project()["item"].clone(); for b in it["body"].as_array_mut().into_iter().flatten() { if b["name"].as_str().map_or(false, |n| self.shapes_off.contains(n)) { b.as_object_mut().map(|o| o.remove("shape")); } } overlays::draw(&painter, &self.cam, rect, &it, &self.show, &cx); } }
        self.prof("viewport: overlays", t_ov);
        let t_dots = Instant::now();
        if let Some((a, b)) = self.marquee { let r = egui::Rect::from_two_pos(a, b); painter.rect_filled(r, 0.0, egui::Color32::from_rgba_unmultiplied(90, 167, 255, 36)); painter.rect_stroke(r, 0.0, Stroke::new(1.0, ACC), egui::StrokeKind::Inside); }
        if self.shape_sel.is_none() { self.shape_extra.clear(); }
        for &(b, si) in &self.shape_extra { if let Some(v) = shapes::value_of(&self.project()["item"], b, si) { shapes::outline(&painter, &self.edit_cam, rect, &v, Color32::WHITE); } }
        if let Some(s) = &sel_shape {
            let hot = self.shape_drag.as_ref().map(|d| d.handle).or(hover_sh);
            shapes::draw(&painter, &self.edit_cam, rect, s, self.shape_mode, hot);
            let bar = egui::Rect::from_min_size(rect.left_top() + egui::vec2(12.0, 132.0), egui::vec2(230.0, 26.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| { ui.horizontal(|ui| { for (i, l) in shapes::MODES.iter().enumerate() { ui.selectable_value(&mut self.shape_mode, i, *l); } if ui.small_button("Done").clicked() { self.shape_sel = None; } }); });
        }
        if let Some(m) = &sel_marker { overlays::draw_gizmo(&painter, &self.edit_cam, rect, m.at, self.gz.as_ref().map(|g| g.axis).or(hover_axis)); }
        if let Some(req) = &self.pick {
            let marks = if req.row.starts_with("rignum/") { Some(self.rig_pick_marks(req)) } else { None };
            for (_, at, l) in marks.iter().flatten() {
                let Some(s) = self.cam.project(*at, rect).filter(|s| rect.contains(*s)) else { continue };
                let near = ui.input(|i| i.pointer.hover_pos()).map_or(false, |q| q.distance(s) < 18.0);
                painter.circle_filled(s, if near { 9.0 } else { 7.0 }, ACC);
                painter.circle_stroke(s, 9.0, Stroke::new(1.5, Color32::WHITE));
                painter.text(s + egui::vec2(12.0, 0.0), egui::Align2::LEFT_CENTER, l, egui::FontId::proportional(12.0), Color32::WHITE);
            }
            let g = painter.layout_no_wrap(if marks.is_some() { format!("Click {} for this row   (Esc cancels)", req.label) } else { format!("Click the model to set {}   (Esc cancels)", req.label) }, egui::FontId::proportional(12.5), Color32::WHITE);
            let r = egui::Rect::from_center_size(egui::pos2(rect.center().x, rect.bottom() - 28.0), g.size() + egui::vec2(24.0, 12.0));
            painter.rect_filled(r, 6.0, ACC_D); painter.galley(r.min + egui::vec2(12.0, 6.0), g, Color32::WHITE);
        }
        // selection box
        // parts with no geometry (marks and empty nodes): a dot at their origin, named when picked
        if self.show.points {
            let picked: std::collections::HashSet<usize> = self.selection().into_iter().collect();
            let tints = overlays::rig_marks(&self.project()["item"]);
            for (i, o) in self.scene.objects.iter().enumerate().filter(|(i, o)| o.count == 0 && !self.scene.hidden.contains(i) && !self.scene.excluded.contains(i)) {
                let og = obj_m.get(i).filter(|_| lay).map_or(o.origin, |m| pose::point(m, o.origin));
                let Some(s) = self.cam.project(og, rect) else { continue };
                if !rect.contains(s) { continue; }
                let on = picked.contains(&i);
                let rig = tints.get(o.name.as_str());
                painter.circle_filled(s, if on { 4.5 } else if rig.is_some() { 4.0 } else { 2.5 }, if on { ACC } else if let Some((c, _)) = rig { hex(*c) } else { hex(0xb08cff) });
                if on { painter.text(s + egui::vec2(7.0, -6.0), egui::Align2::LEFT_BOTTOM, &o.name, egui::FontId::proportional(11.5), ACC); }
                else if let Some((c, what)) = rig { painter.text(s + egui::vec2(7.0, -6.0), egui::Align2::LEFT_BOTTOM, what, egui::FontId::proportional(10.5), hex(*c)); }
            }
        }
        // (each picked part's box goes with the part when the model is posed)
        for si in self.selection().into_iter().take(60) {
            let Some(o) = self.scene.objects.get(si).filter(|o| o.count > 0) else { continue };
            let (a, b) = (o.bbox[0], o.bbox[1]);
            let m = obj_m.get(si).copied().filter(|_| lay);
            let c = |i: usize| { let p = [if i & 1 == 0 { a[0] } else { b[0] }, if i & 2 == 0 { a[1] } else { b[1] }, if i & 4 == 0 { a[2] } else { b[2] }]; m.map_or(p, |m| pose::point(&m, p)) };
            for i in 0..8usize { for bit in [1usize, 2, 4] { if i & bit == 0 { line(c(i), c(i | bit), ACC, 1.0); } } }
        }
        self.prof("viewport: shapes, handles and dots", t_dots);
        // HUD, top left: what is loaded and what is picked, then the axes (the old #hud and #axleg)
        let (parts, tris) = if self.scene.excluded.is_empty() { (self.scene.objects.len(), self.scene.soup.len() / 27) } else { let live = self.scene.objects.iter().enumerate().filter(|(i, _)| !self.scene.excluded.contains(i)); (live.clone().count(), live.map(|(_, o)| o.count / 3).sum::<usize>()) };
        if parts > 0 { painter.text(egui::pos2(rect.left() + 12.0, rect.top() + 10.0), egui::Align2::LEFT_TOP, format!("{} parts · {} triangles", parts, tris), egui::FontId::proportional(11.5), DIM); }
        let mut y = rect.top() + 27.0;
        if posed { painter.text(egui::pos2(rect.left() + 12.0, y), egui::Align2::LEFT_TOP, "Posed (Rest pose in the Pose tab)", egui::FontId::proportional(11.5), ACC); y += 16.0; }
        if !self.scene.hidden.is_empty() { painter.text(egui::pos2(rect.left() + 12.0, y), egui::Align2::LEFT_TOP, format!("{} hidden (Alt+H shows all)", self.scene.hidden.len()), egui::FontId::proportional(11.5), WARN); y += 16.0; }
        if let Some(o) = self.sel.and_then(|i| self.scene.objects.get(i)) { painter.text(egui::pos2(rect.left() + 12.0, y), egui::Align2::LEFT_TOP, &o.name, egui::FontId::proportional(12.5), ACC); y += 17.0; }
        let mut x = rect.left() + 12.0;
        for (t, col) in [("x left", hex(0xff5555)), ("y up", hex(0x5599ff)), ("z front", hex(0x55dd66))] {
            let g = painter.layout_no_wrap(t.into(), egui::FontId::proportional(11.5), col);
            let w = g.size().x;
            painter.galley(egui::pos2(x, y), g, col);
            x += w + 10.0;
        }
        // the view bar, top right: camera presets, Frame, and the View menu with what the view shows
        // laid out from the right edge, leftwards, and the backing drawn to the size the buttons really took: no width to guess, so nothing is clipped or crowded
        if rect.width() > 420.0 {
            let backing = painter.add(egui::Shape::Noop);
            let area = egui::Rect::from_min_max(egui::pos2(rect.left() + 180.0, rect.top() + 6.0), egui::pos2(rect.right() - 12.0, rect.top() + 34.0));
            let used = ui.scope_builder(egui::UiBuilder::new().max_rect(area).layout(Layout::right_to_left(Align::Center)), |ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                ui.spacing_mut().button_padding = egui::vec2(8.0, 2.0);
                ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                stay_open_menu(ui, RichText::new("View").size(11.5).into(), |ui| {
                    ui.set_min_width(210.0); self.view_switches(ui);
                    ui.separator();
                    if ui.add(egui::Button::new("Frame all").shortcut_text("F")).clicked() { ui.close(); if let Some(b) = self.scene.bounds { self.cam.frame(b, self.view_aspect); } }
                    if ui.add_enabled(!self.scene.hidden.is_empty(), egui::Button::new("Show all parts").shortcut_text("Alt+H")).clicked() { ui.close(); self.scene.hidden.clear(); }
                    ui.separator();
                    if self.project()["source"]["kind"] == "blend" { ui.checkbox(&mut self.show_left_out, "Show parts left out of the model"); }
                    ui.separator();
                    section_label(ui, "Panels");
                    self.panel_sections_menu(ui);
                    if ui.button("Reset layout").on_hover_text("Put every panel back where it starts").clicked() { ui.close(); self.reset_layout(); }
                });
                if ui.add(egui::Button::new(RichText::new("Frame").size(11.5))).on_hover_text("Fit the model in view (F)").clicked() { if let Some(b) = self.scene.bounds { self.cam.frame(b, self.view_aspect); } }
                let eye = self.project()["item"]["seat"].as_array().and_then(|a| a.iter().find_map(|s| overlays::v3(&s["eye"])));
                if ui.add_enabled(eye.is_some(), egui::Button::new(RichText::new("Cab").size(11.5))).on_hover_text("Look out from the driver's eye (the seat's eye point); drag to turn your head").on_disabled_hover_text("The item has no seat with an eye point").clicked() { if let Some(e) = eye { self.cam.cab(e); } }
                for (name, yaw, pitch) in [("Top", 0.0f32, 1.5f32), ("Side", std::f32::consts::FRAC_PI_2, 0.1), ("Back", std::f32::consts::PI, 0.15), ("Front", 0.0, 0.15)] {
                    if ui.add(egui::Button::new(RichText::new(name).size(11.5))).on_hover_text(format!("{} view", name)).clicked() { self.cam.yaw = yaw; self.cam.pitch = pitch; if let Some(b) = self.scene.bounds { self.cam.frame(b, self.view_aspect); } }
                }
                egui::ComboBox::from_id_salt("pickmode").selected_text(RichText::new(format!("Pick: {}", PICK_MODES[self.pick_mode])).size(11.5)).width(100.0).show_ui(ui, |ui| {
                    for (i, m) in PICK_MODES.iter().enumerate() { if ui.selectable_label(self.pick_mode == i, *m).clicked() { self.pick_mode = i; } }
                }).response.on_hover_text("What a click in the view picks: everything, or only parts, shapes, joints, rams, hoses, planes or points");
            }).response.rect;
            let bar = used.expand2(egui::vec2(5.0, 3.0));
            painter.set(backing, egui::Shape::rect_filled(bar, 6.0, BG2.gamma_multiply(0.86)));
            painter.add(egui::Shape::rect_stroke(bar, 6.0, Stroke::new(1.0, LINE), egui::StrokeKind::Inside));
        }
    }

    /// What the view shows, grouped as the old View panel did.
    fn view_switches(&mut self, ui: &mut egui::Ui) {
        section_label(ui, "Machine");
        ui.checkbox(&mut self.show.boxes, "Collision shapes").on_hover_text("Each body's shapes and its centre of mass");
        ui.checkbox(&mut self.show.joints, "Joints").on_hover_text("Pivots and the axis a hinge turns about or a slider runs along");
        ui.checkbox(&mut self.show.rams, "Joint travel and rams").on_hover_text("Each joint's range (green when a ram drives it, purple when it swings free) and the rig's cylinder pins");
        if !self.project()["item"]["plane"].as_array().map_or(true, |a| a.is_empty()) { ui.checkbox(&mut self.show.planes, "Planes").on_hover_text("The squares of the item's [[plane]] rows (an excavator's boom, stick and bucket stay in them), with their handles"); }
        ui.checkbox(&mut self.show.wheels, "Wheels and tracks").on_hover_text("Axle wheels and the track pair's stations");
        ui.checkbox(&mut self.show.points, "Seat eye and marks").on_hover_text("The driver's eye point and the model's marks, parts with no shape of their own");
        ui.checkbox(&mut self.show.hitch, "Hitch pin").on_hover_text("The pin a trailer couples to");
        ui.checkbox(&mut self.show.tow, "Tow points").on_hover_text("The recovery points: a ring the hook passes through, and the side it faces");
        ui.checkbox(&mut self.show.hoses, "Hoses").on_hover_text("The model's drawn-only hoses and their fittings (click a fitting to move it)");
        ui.checkbox(&mut self.show.mass, "Mass and balance").on_hover_text("Each body's centre of mass sized by its kilograms, and the whole machine's centre with the ground point under it (bodies only: wheels and loads are not counted)");
{ let it = &self.project()["item"]; if it["panel"].as_array().map_or(false, |a| !a.is_empty()) || it["seat"].as_array().map_or(true, |a| a.is_empty()) { ui.checkbox(&mut self.show.panels, "Interaction points").on_hover_text("The panels where a player on foot works controls ([[panel]]): each point with its reach; click one to select and move it"); } }
        if overlays::has_rows(&self.project()["item"]) { ui.checkbox(&mut self.show.rows, "Crusher rows").on_hover_text("The boxes of intakes and shakers, a jaw's mouth and dies, a container's mouth"); }
        if self.project()["item"]["catch"].is_object() { ui.checkbox(&mut self.show.catch, "Claw catch").on_hover_text("A claw's catch: each jaw's pin, belly and tip, the basket between the jaws and where a caught rock is welded"); }
        if has_tool_mount(&self.project()["item"]) {
            if ui.checkbox(&mut self.show_tool, "Attached tool").on_hover_text("Draw the parts this item leaves out for the tool its coupler or bracket pins (the excavator's bucket): it stands where the tool hangs and follows the pose").changed() { self.outl_cache = None; }
        }
        // the other items of this mod that hang on this machine (a coupler's tools, a bracket's attachments): pick one to see it pinned and posed with it
        let carrier = self.project()["item"].clone();
        let fits = { let st = self.st.lock().unwrap(); toolview::choices(&st, &carrier) };
        if !fits.is_empty() {
            ui.add_space(4.0);
            section_label(ui, "Tool on the machine");
            // a plain list: a combo box opened inside a menu would close the menu
            if ui.radio(self.tool_id.is_empty(), "none").clicked() { self.tool_id.clear(); }
            for c in &fits {
                let label = format!("{}  ({})", c.name, if c.kind == "s_pins" { "S70 tool" } else { "attachment" });
                if ui.radio(self.tool_id == c.id, label).on_hover_text("This item of the mod pinned on the machine's coupler or bracket, drawn with its own model. It moves with the machine's pose, and the Pose tab has sliders for its own joints.").clicked() { self.tool_id = c.id.clone(); }
            }

        }
        ui.add_space(4.0);
        section_label(ui, "Helpers");
        ui.checkbox(&mut self.show.grid, "Grid");
        ui.add_space(4.0);
        section_label(ui, "Colours");
        ui.radio_value(&mut self.color_mode, 0, "Painted").on_hover_text("The colours the mod will have: paint areas applied");
        ui.radio_value(&mut self.color_mode, 1, "Original").on_hover_text("The model's own material colours");
        ui.radio_value(&mut self.color_mode, 2, "By body").on_hover_text("Each part in the colour of the body it rides");
    }
}

#[cfg(test)]
pub(crate) fn mode_takes_marker_for_tests(mode: usize, table: &str) -> bool { mode_takes_marker(mode, table) }

/// An item whose coupler or bracket pins a tool another item draws: the model carries that tool's part, left out of this item's own drawing.
fn has_tool_mount(item: &Value) -> bool { item["coupler"].is_object() || item["bracket"].is_object() }
