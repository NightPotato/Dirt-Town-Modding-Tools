//! Docking: every panel of the window is a pane of one `egui_dock` area. A pane can be dragged by its tab to any edge of another (splitting it), onto its
//! tab bar (stacking it), or out of the window's layout into a floating window inside the editor; closed panes come back from the View menu. The layout is
//! kept between runs in `dock.json` beside the settings. The panes' bodies are the code the fixed panels used: the left (Outliner; Checks, Pose, Stats),
//! the right (Properties, Mod Info, Export) and the bottom tabs, each drawn with the index the old tab bar would have given it.
use super::*;
use egui_dock::{DockArea, DockState, NodeIndex, NodePath, TabViewer};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Pane { Viewport, Outliner, Checks, Pose, Stats, Properties, ModInfo, Export, Signals, Audio, Paint, Joints, Drive, Controls, Extras, Rig, Scripts, Bindings, Driver, Console, Panels, Templates }

impl Pane {
    pub const ALL: [Pane; 22] = [Pane::Viewport, Pane::Outliner, Pane::Checks, Pane::Pose, Pane::Stats, Pane::Properties, Pane::ModInfo, Pane::Export,
        Pane::Signals, Pane::Audio, Pane::Paint, Pane::Joints, Pane::Drive, Pane::Controls, Pane::Extras, Pane::Rig,
        Pane::Scripts, Pane::Bindings, Pane::Driver, Pane::Console, Pane::Panels, Pane::Templates];
    pub fn title(self) -> &'static str {
        match self {
            Pane::Viewport => "View", Pane::Outliner => "Outliner", Pane::Checks => "Checks", Pane::Pose => "Pose", Pane::Stats => "Stats",
            Pane::Properties => "Properties", Pane::ModInfo => "Mod Info", Pane::Export => "Export",
            Pane::Signals => "Signals", Pane::Audio => "Audio", Pane::Paint => "Paint", Pane::Joints => "Joints", Pane::Drive => "Drive",
            Pane::Controls => "Controls", Pane::Extras => "Extras", Pane::Rig => "Rig",
            Pane::Scripts => "Scripts", Pane::Bindings => "Key bindings", Pane::Driver => "Driver rigging", Pane::Console => "Console", Pane::Panels => "Interaction points", Pane::Templates => "Templates",
        }
    }
    /// The panes that stood together in the fixed layout: a closed pane reopens beside them.
    pub fn group(self) -> &'static [Pane] {
        match self {
            Pane::Viewport => &[Pane::Viewport],
            Pane::Outliner => &[Pane::Outliner],
            Pane::Checks | Pane::Pose | Pane::Stats => &[Pane::Checks, Pane::Pose, Pane::Stats],
            Pane::Properties | Pane::ModInfo | Pane::Export => &[Pane::Properties, Pane::ModInfo, Pane::Export],
            Pane::Scripts | Pane::Bindings | Pane::Driver | Pane::Console | Pane::Panels | Pane::Templates => &[Pane::Scripts, Pane::Bindings, Pane::Driver, Pane::Console, Pane::Panels, Pane::Templates],
            _ => &[Pane::Signals, Pane::Audio, Pane::Paint, Pane::Joints, Pane::Drive, Pane::Controls, Pane::Extras, Pane::Rig],
        }
    }
    /// A bottom tab's index in the old tab bar (what `dock_body` reads), a right tab's, a left tab's.
    pub fn bottom_index(self) -> Option<usize> { [Pane::Signals, Pane::Audio, Pane::Paint, Pane::Joints, Pane::Drive, Pane::Controls, Pane::Extras, Pane::Rig].iter().position(|p| *p == self) }
    pub fn right_index(self) -> Option<usize> { [Pane::Properties, Pane::ModInfo, Pane::Export].iter().position(|p| *p == self) }
    /// The pane a finding's table lives in (`tab_of_where`'s answer).
    pub fn from_tab(right: bool, i: usize) -> Pane {
        if right { [Pane::Properties, Pane::ModInfo, Pane::Export].get(i).copied().unwrap_or(Pane::Properties) }
        else { [Pane::Signals, Pane::Audio, Pane::Paint, Pane::Joints, Pane::Drive, Pane::Controls, Pane::Extras, Pane::Rig].get(i).copied().unwrap_or(Pane::Extras) }
    }
}

/// The layout the fixed panels had: the outliner on the left over Checks, Pose and Stats; Properties, Mod Info and Export on the right; the bottom tabs under
/// the view.
pub fn default_layout() -> DockState<Pane> {
    let mut st = DockState::new(vec![Pane::Viewport]);
    let s = st.main_surface_mut();
    let [view, left] = s.split_left(NodeIndex::root(), 0.15, vec![Pane::Outliner]);
    let _ = s.split_below(left, 0.62, vec![Pane::Checks, Pane::Pose, Pane::Stats]);
    let [view, _right] = s.split_right(view, 0.78, vec![Pane::Properties, Pane::ModInfo, Pane::Export]);
    let _ = s.split_below(view, 0.58, vec![Pane::Signals, Pane::Audio, Pane::Paint, Pane::Joints, Pane::Drive, Pane::Controls, Pane::Extras, Pane::Rig]);
    st
}

fn file() -> std::path::PathBuf { crate::settings::log_file().with_file_name("dock.json") }

/// The saved layout, or the default one (a layout that does not read, or one missing the view, is replaced by the default).
pub fn load() -> DockState<Pane> {
    std::fs::read_to_string(file()).ok().and_then(|t| serde_json::from_str::<DockState<Pane>>(&finite(&t)).ok())
        .filter(|st| st.find_tab(&Pane::Viewport).is_some()).unwrap_or_else(default_layout)
}
/// The layout as JSON. A pane's cached rectangle is infinite until it is first laid out, which JSON writes as null and cannot read back: such corners are
/// written as 0 (they are laid out again from the saved fractions on the next frame).
pub fn save_text(st: &DockState<Pane>) -> String { finite(&serde_json::to_string(st).unwrap_or_default()) }
fn finite(t: &str) -> String { t.replace("\"x\":null", "\"x\":0.0").replace("\"y\":null", "\"y\":0.0") }
pub fn save(text: &str) { let f = file(); if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); } let _ = std::fs::write(f, text); }

/// Where the View's own window was: whether it is out, and its place and size (points), kept in `view_window.json` so it opens on the same screen again.
/// `popped`: the panels in windows of their own (dragged out past the main window, or Open in its own window), each with its window's place.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct ViewWin { pub out: bool, pub geom: Option<(egui::Pos2, egui::Vec2)>, pub popped: Vec<(Pane, Option<(egui::Pos2, egui::Vec2)>)> }
fn view_file() -> std::path::PathBuf { file().with_file_name("view_window.json") }
pub fn view_text(v: &ViewWin) -> String {
    let mut j = serde_json::json!({"out": v.out});
    if let Some((p, s)) = v.geom { j["pos"] = serde_json::json!([p.x, p.y]); j["size"] = serde_json::json!([s.x, s.y]); }
    j["popped"] = serde_json::json!(v.popped.iter().map(|(pane, g)| { let mut o = serde_json::json!({"pane": pane}); if let Some((p, s)) = g { o["pos"] = serde_json::json!([p.x, p.y]); o["size"] = serde_json::json!([s.x, s.y]); } o }).collect::<Vec<_>>());
    j.to_string()
}
pub fn view_parse(t: &str) -> ViewWin {
    let j: serde_json::Value = serde_json::from_str(t).unwrap_or_default();
    let f = |v: &serde_json::Value, k: usize| v[k].as_f64().filter(|x| x.is_finite()).map(|x| x as f32);
    let geom_of = |o: &serde_json::Value| -> Option<(egui::Pos2, egui::Vec2)> { let (p, s) = (&o["pos"], &o["size"]); Some((egui::pos2(f(p, 0)?, f(p, 1)?), egui::vec2(f(s, 0)?.max(360.0), f(s, 1)?.max(260.0)))) };
    let mut popped: Vec<(Pane, Option<(egui::Pos2, egui::Vec2)>)> = vec![];
    for o in j["popped"].as_array().into_iter().flatten() { if let Ok(p) = serde_json::from_value::<Pane>(o["pane"].clone()) { if p != Pane::Viewport && !popped.iter().any(|x| x.0 == p) { popped.push((p, geom_of(o))); } } }
    ViewWin { out: j["out"].as_bool().unwrap_or(false), geom: geom_of(&j), popped }
}
pub fn view_load() -> ViewWin { std::fs::read_to_string(view_file()).map(|t| view_parse(&t)).unwrap_or_default() }
pub fn view_save(v: &ViewWin) { let f = view_file(); if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); } let _ = std::fs::write(f, view_text(v)); }

/// Whether a pane is in the layout (docked or floating).
pub fn is_open(st: &DockState<Pane>, p: Pane) -> bool { st.find_tab(&p).is_some() }

/// Bring a pane to the front, opening it beside its old group (or floating, when none of the group is open) when it was closed.
pub fn focus(st: &mut DockState<Pane>, p: Pane) {
    if st.find_tab(&p).is_none() { open(st, p); }
    if let Some(path) = st.find_tab(&p) { let _ = st.set_active_tab(path); }
}
pub fn open(st: &mut DockState<Pane>, p: Pane) {
    if st.find_tab(&p).is_some() { return; }
    let sibling = p.group().iter().copied().find(|q| *q != p && st.find_tab(q).is_some());
    match sibling.and_then(|q| st.find_tab(&q)) {
        Some(path) => {
            // push into the sibling's leaf: make it focused, then push there
            let _ = st.set_active_tab(path);
            st.set_focused_node_and_surface(NodePath { surface: path.surface, node: path.node });
            st.push_to_focused_leaf(p);
        }
        None => {
            // floating, at a size a tool can be used at (a tool window is the size of its old window; a panel a third of a screen)
            let s = st.add_window(vec![p]);
            let size = float_size(p);
            if let Some(w) = st.get_window_state_mut(s) { w.set_size(size); }
        }
    }
}
/// The size a pane floats at: a tool the size of its old window, a panel a third of a screen.
pub fn float_size(p: Pane) -> egui::Vec2 { match p { Pane::Scripts => egui::vec2(760.0, 520.0), Pane::Bindings => egui::vec2(900.0, 520.0), Pane::Driver => egui::vec2(560.0, 560.0), Pane::Console => egui::vec2(720.0, 380.0), Pane::Panels => egui::vec2(520.0, 560.0), Pane::Templates => egui::vec2(600.0, 480.0), Pane::Viewport => egui::vec2(1100.0, 760.0), _ => egui::vec2(420.0, 480.0) } }

pub fn close(st: &mut DockState<Pane>, p: Pane) { if p != Pane::Viewport { if let Some(path) = st.find_tab(&p) { st.remove_tab(path); } } }

/// The look of the dock in the window's own colours: flat tab bars, the teal underline of the current tab.
pub fn style(ctx: &egui::Context) -> egui_dock::Style {
    let mut s = egui_dock::Style::from_egui(&ctx.global_style());
    s.tab_bar.bg_fill = BG2;
    s.tab_bar.hline_color = LINE;
    s.tab.tab_body.bg_fill = BG2;
    s.tab.tab_body.stroke = Stroke::new(1.0, LINE);
    s.tab.active.bg_fill = BG2;
    s.tab.active.text_color = FG;
    s.tab.focused.bg_fill = BG2;
    s.tab.focused.text_color = FG;
    s.tab.inactive.bg_fill = BG2;
    s.tab.inactive.text_color = DIM;
    s.tab.hovered.bg_fill = BG3;
    s.tab.hovered.text_color = FG;
    s.tab.hline_below_active_tab_name = true;
    s.separator.color_idle = LINE;
    s.separator.color_hovered = ACC_D;
    s.separator.color_dragged = ACC;
    s.overlay.selection_color = ACC.gamma_multiply(0.3);
    s.main_surface_border_stroke = Stroke::NONE;
    s
}

/// Draws each pane with the App's own panel code.
pub struct Viewer<'a> { pub app: &'a mut App }

impl TabViewer for Viewer<'_> {
    type Tab = Pane;
    fn title(&mut self, tab: &mut Pane) -> egui::WidgetText { tab.title().into() }
    fn id(&mut self, tab: &mut Pane) -> egui::Id { egui::Id::new(("dt-pane", *tab)) }
    fn is_closeable(&self, tab: &Pane) -> bool { *tab != Pane::Viewport }
    fn scroll_bars(&self, _tab: &Pane) -> [bool; 2] { [false, false] }
    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Pane) { self.app.pane_body(ui, *tab); }
    /// Which tab is being dragged, and which one was let go this frame (a drop outside the main window pops the pane out: `dock_area`).
    fn on_tab_button(&mut self, tab: &mut Pane, r: &egui::Response) { if r.dragged() { self.app.tab_drag = Some(*tab); } if r.drag_stopped() { self.app.tab_drop = Some(*tab); } }
    fn context_menu(&mut self, ui: &mut egui::Ui, tab: &mut Pane, _path: NodePath) {
        if ui.button("Open in its own window").on_hover_text("A window of its own, which you can move to another screen (close it to put the panel back)").clicked() { self.app.pop_req.push(*tab); ui.close(); }
    }
}

impl App {
    /// One pane's body, in the dock or in a window of its own.
    pub(super) fn pane_body(&mut self, ui: &mut egui::Ui, tab: Pane) {
        let app = self;
        // while a project opens, the panes wait with it (an edit then would land on the other project)
        if app.doc_busy() && tab != Pane::Viewport { ui.disable(); }
        match tab {
            Pane::Viewport if app.view_out => {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("The View is in its own window.").size(14.0).color(FG));
                    ui.label(RichText::new("Move it to another screen, or close it to bring it back here.").size(11.5).color(DIM));
                    ui.add_space(8.0);
                    if primary(ui, "Bring the View back").clicked() { app.view_out = false; }
                });
            }
            Pane::Viewport => app.view_body(ui),
            Pane::Outliner => app.outliner_pane(ui),
            Pane::Checks => { app.ltab = 0; app.left_body(ui); }
            Pane::Pose => { app.ltab = 1; app.left_body(ui); }
            Pane::Stats => { app.ltab = 2; app.left_body(ui); }
            Pane::Scripts => app.scripts_pane(ui),
            Pane::Bindings => app.controls_pane(ui),
            Pane::Driver => app.driver_pane(ui),
            Pane::Console => app.console_pane(ui),
            Pane::Panels => app.panels_pane(ui),
            Pane::Templates => app.templates_pane(ui),
            p => {
                if let Some(i) = p.right_index() { app.rtab = i; app.right_body(ui); }
                else if let Some(i) = p.bottom_index() { app.dtab = i; ui.add_space(4.0); app.dock_body(ui); }
            }
        }
    }
}

impl App {
    /// Bring a pane to the front (opening it if it was closed): what a click on a finding, "Open the Rig tab" and the like do.
    pub(super) fn go(&mut self, p: Pane) {
        if self.view_win.popped.iter().any(|x| x.0 == p) { self.focus_req = Some(p); return; }
        if let Some(st) = self.dock.as_mut() { focus(st, p); }
    }

    /// The dock area under the header: every pane, then the layout saved when it changed and no button is held.
    pub(super) fn dock_area(&mut self, root: &mut egui::Ui, ctx: &egui::Context) {
        let Some(mut st) = self.dock.take() else { return };
        // a floating pane stays inside the dock area, never over the title bar or the project tabs
        let bounds = root.max_rect();
        DockArea::new(&mut st).id(egui::Id::new("dt-dock")).style(style(ctx)).window_bounds(bounds).show_leaf_collapse_buttons(false).show_leaf_close_all_buttons(false)
            .show_inside(root, &mut Viewer { app: self });
        // a tab let go outside the main window: egui_dock drops such a drag (its floating windows cannot leave the main one), so the pane becomes a window of
        // its own. The pointer is outside when its place is past the window's edge, or gone (the window saw it leave while the button was held).
        let outside = ctx.input(|i| i.pointer.latest_pos().map_or(true, |p| !i.viewport_rect().contains(p)));
        if let Some(p) = self.tab_drag.take() {
            self.tab_drag_out = outside;
            // where the pointer is on the screen (the window's place plus the pointer's), so the new window opens where the tab is let go; a desktop that places windows itself (Wayland) ignores it
            if let Some(g) = ctx.input(|i| Some(i.viewport().outer_rect?.min + i.pointer.latest_pos()?.to_vec2())) { self.tab_drag_at = Some(g); }
            if outside { egui::Area::new(egui::Id::new("dt-pop-hint")).order(egui::Order::Tooltip).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -40.0]).show(ctx, |ui| { egui::Frame::new().fill(ACC_D).corner_radius(6).inner_margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| ui.label(RichText::new(format!("Let go to open {} in its own window", p.title())).color(Color32::WHITE))); }); }
        }
        if let Some(p) = self.tab_drop.take() {
            if self.tab_drag_out || outside {
                if let Some(at) = self.tab_drag_at {
                    let g = Some((at - egui::vec2(40.0, 12.0), float_size(p)));
                    if p == Pane::Viewport { self.view_win.geom = g; self.view_start = None; } else { self.view_win.popped.retain(|x| x.0 != p); self.view_win.popped.push((p, Some((at - egui::vec2(40.0, 12.0), float_size(p))))); }
                }
                self.pop_req.push(p);
            }
            self.tab_drag_out = false; self.tab_drag_at = None;
        }
        for p in std::mem::take(&mut self.pop_req) { self.pop_out(&mut st, p); }
        if !ctx.input(|i| i.pointer.any_down()) {
            let t = save_text(&st);
            if t != self.dock_saved { save(&t); self.dock_saved = t; }
        }
        self.dock = Some(st);
    }

    /// The default layout, and the View back in it with its window's place forgotten (the way back from a window saved on a screen that is gone).
    pub(super) fn reset_layout(&mut self) { self.dock = Some(default_layout()); self.view_out = false; self.view_win.geom = None; self.view_start = None; self.view_win.popped.clear(); self.pop_start.clear(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn the_default_layout_holds_every_pane_once() {
        let st = default_layout();
        // every panel once; the tools (Scripts, Key bindings, Driver rigging, Console) start closed and open from the Tools menu
        for p in Pane::ALL { let want = if Pane::Scripts.group().contains(&p) { 0 } else { 1 }; assert_eq!(st.iter_all_tabs().filter(|(_, t)| **t == p).count(), want, "{:?}", p); }
    }
    #[test] fn a_layout_survives_saving() {
        let mut st = default_layout();
        close(&mut st, Pane::Stats);
        let back: DockState<Pane> = serde_json::from_str(&save_text(&st)).unwrap();
        assert!(!is_open(&back, Pane::Stats) && is_open(&back, Pane::Pose));
    }
    #[test] fn a_closed_pane_reopens_beside_its_group_or_floating() {
        let mut st = default_layout();
        close(&mut st, Pane::Rig);
        focus(&mut st, Pane::Rig);
        let (rig, drive) = (st.find_tab(&Pane::Rig).unwrap(), st.find_tab(&Pane::Drive).unwrap());
        assert_eq!((rig.surface, rig.node), (drive.surface, drive.node), "back among the bottom tabs");
        close(&mut st, Pane::Outliner);
        focus(&mut st, Pane::Outliner);
        assert!(is_open(&st, Pane::Outliner), "with no group left it floats");
        close(&mut st, Pane::Viewport);
        assert!(is_open(&st, Pane::Viewport), "the view is never closed");
    }
}

// ---------------------------------------------------------------- layouts: the built-in ones and the user's saved presets

/// The built-in layouts, by name: the one the editor starts with, and a few for one kind of work.
pub const BUILT_IN: [&str; 4] = ["Default", "Big view", "Scripting", "Rigging"];
pub fn built_in(name: &str) -> Option<DockState<Pane>> {
    Some(match name {
        "Default" => default_layout(),
        // the view with Properties beside it and nothing else: room to look and pick
        "Big view" => {
            let mut st = DockState::new(vec![Pane::Viewport]);
            let s = st.main_surface_mut();
            let _ = s.split_right(NodeIndex::root(), 0.8, vec![Pane::Properties, Pane::ModInfo, Pane::Export]);
            st
        }
        // the scripts beside the view, the console under them, the outliner and checks on the left
        "Scripting" => {
            let mut st = DockState::new(vec![Pane::Viewport]);
            let s = st.main_surface_mut();
            let [view, left] = s.split_left(NodeIndex::root(), 0.15, vec![Pane::Outliner]);
            let _ = s.split_below(left, 0.6, vec![Pane::Checks, Pane::Stats]);
            let [_view, right] = s.split_right(view, 0.45, vec![Pane::Scripts, Pane::Templates]);
            let _ = s.split_below(right, 0.72, vec![Pane::Console, Pane::Properties, Pane::ModInfo]);
            st
        }
        // the rig file and the pose beside the view: draw rams, swing the joints, see them follow
        "Rigging" => {
            let mut st = DockState::new(vec![Pane::Viewport]);
            let s = st.main_surface_mut();
            let [view, left] = s.split_left(NodeIndex::root(), 0.15, vec![Pane::Outliner]);
            let _ = s.split_below(left, 0.55, vec![Pane::Pose, Pane::Checks]);
            let [view, _right] = s.split_right(view, 0.62, vec![Pane::Rig, Pane::Joints, Pane::Properties]);
            let _ = s.split_below(view, 0.7, vec![Pane::Signals, Pane::Drive]);
            st
        }
        _ => return None,
    })
}

fn presets_dir() -> std::path::PathBuf { crate::settings::log_file().with_file_name("layouts") }
/// A preset's name as a file name: letters, digits, spaces, `-` and `_` kept, at most 40 characters.
pub fn clean_name(n: &str) -> String { n.chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')).take(40).collect::<String>().trim().to_string() }
/// The saved presets' names, sorted.
pub fn presets() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(presets_dir()).into_iter().flatten().flatten()
        .filter_map(|e| { let p = e.path(); if p.extension().map_or(false, |x| x == "json") { p.file_stem().map(|s| s.to_string_lossy().to_string()) } else { None } }).collect();
    v.sort_by_key(|s| s.to_lowercase());
    v
}
pub fn save_preset(name: &str, st: &DockState<Pane>) -> Result<String, String> {
    let n = clean_name(name);
    if n.is_empty() { return Err("Give the layout a name (letters, digits, spaces, - and _).".into()); }
    let d = presets_dir();
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    std::fs::write(d.join(format!("{}.json", n)), save_text(st)).map_err(|e| e.to_string())?;
    Ok(n)
}
pub fn load_preset(name: &str) -> Option<DockState<Pane>> {
    let t = std::fs::read_to_string(presets_dir().join(format!("{}.json", clean_name(name)))).ok()?;
    serde_json::from_str::<DockState<Pane>>(&finite(&t)).ok().filter(|st| st.find_tab(&Pane::Viewport).is_some())
}
pub fn delete_preset(name: &str) -> bool { std::fs::remove_file(presets_dir().join(format!("{}.json", clean_name(name)))).is_ok() }

impl App {
    /// The header's Layout menu: restore the default, save the arrangement as a preset, load a built-in or a saved one, delete a saved one.
    pub(super) fn layout_menu(&mut self, ui: &mut egui::Ui) {
        if ui.button("Restore default layout").on_hover_text("Every panel back where it starts").clicked() { ui.close(); self.reset_layout(); self.say("The default layout is back.", false); }
        if ui.button("Save layout as…").on_hover_text("Keep this arrangement of panels under a name").clicked() { ui.close(); self.layout_save = Some(String::new()); }
        ui.separator();
        section_label(ui, "Built in");
        for n in BUILT_IN { if ui.button(n).clicked() { ui.close(); if let Some(st) = built_in(n) { self.dock = Some(st); self.say(format!("Layout: {}.", n), false); } } }
        let saved = presets();
        ui.separator();
        section_label(ui, "Saved");
        if saved.is_empty() { ui.label(RichText::new("None yet: Save layout as…").size(11.0).color(DIM)); }
        for n in &saved {
            if ui.button(n).clicked() {
                ui.close();
                match load_preset(n) { Some(st) => { self.dock = Some(st); self.say(format!("Layout: {}.", n), false); } None => self.say(format!("The layout '{}' could not be read.", n), true) }
            }
        }
        if !saved.is_empty() {
            ui.menu_button("Delete a layout", |ui| {
                for n in &saved { if ui.button(n).clicked() { ui.close(); if delete_preset(n) { self.say(format!("Deleted the layout '{}'.", n), false); } } }
            });
        }
    }

    /// The Save layout dialog: a name, and the saved ones to replace by clicking.
    pub(super) fn layout_save_window(&mut self, ctx: &egui::Context) {
        let Some(mut name) = self.layout_save.take() else { return };
        let (mut open, mut go, mut cancel) = (true, false, false);
        let saved = presets();
        egui::Window::new("Save layout").id(egui::Id::new("layout-save")).open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.set_width(320.0);
            ui.label(RichText::new("Name").size(11.5).color(DIM));
            let r = ui.add(egui::TextEdit::singleline(&mut name).hint_text("my layout").desired_width(f32::INFINITY));
            if ui.ctx().memory(|m| m.focused().is_none()) { r.request_focus(); }
            if ui.input(|i| i.key_pressed(egui::Key::Enter)) { go = true; }
            let exists = saved.iter().any(|s| s.eq_ignore_ascii_case(&clean_name(&name)));
            if exists { ui.label(RichText::new("A layout of that name exists: saving replaces it.").size(11.0).color(WARN)); }
            if !saved.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new("Or replace one:").size(11.0).color(DIM));
                ui.horizontal_wrapped(|ui| { for s in &saved { if ui.small_button(s).clicked() { name = s.clone(); } } });
            }
            ui.add_space(6.0);
            button_row(ui, |ui| { if primary(ui, if exists { "Replace" } else { "Save" }).clicked() { go = true; } if ui.button("Cancel").clicked() { cancel = true; } });
        });
        if go {
            if let Some(st) = self.dock.as_ref() {
                match save_preset(&name, st) { Ok(n) => self.say(format!("Saved the layout '{}'.", n), false), Err(e) => { self.say(e, true); self.layout_save = Some(name); } }
            }
            return;
        }
        if open && !cancel { self.layout_save = Some(name); }
    }

}

#[cfg(test)]
mod preset_tests {
    use super::*;
    #[test] fn every_built_in_layout_has_the_view_and_no_pane_twice() {
        for n in BUILT_IN {
            let st = built_in(n).unwrap();
            assert!(is_open(&st, Pane::Viewport), "{}", n);
            for p in Pane::ALL { assert!(st.iter_all_tabs().filter(|(_, t)| **t == p).count() <= 1, "{}: {:?} twice", n, p); }
            let back: DockState<Pane> = serde_json::from_str(&save_text(&st)).unwrap();
            assert_eq!(back.iter_all_tabs().count(), st.iter_all_tabs().count(), "{} survives saving", n);
        }
        assert!(built_in("nope").is_none());
    }
    #[test] fn preset_names_are_safe_file_names() {
        assert_eq!(clean_name("  My/../layout: one  "), "Mylayout one");
        assert_eq!(clean_name(&"x".repeat(60)).len(), 40);
        assert_eq!(clean_name("///"), "");
    }
}

impl App {
    /// The 3D view with its camera bar and overlays, filling `ui` (the dock's View pane, or the View's own window).
    pub(super) fn view_body(&mut self, ui: &mut egui::Ui) {
        let rect = ui.available_rect_before_wrap();
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        self.viewport(ui, rect, &resp);
        if self.scene.objects.is_empty() && self.job.is_none() && self.project()["source"]["kind"].as_str().unwrap_or("none") == "none" { self.welcome(ui, rect); }
    }

    /// The View in its own native window (another OS window drawn by the same GL context, so the model's buffer serves both): it can go on a second
    /// screen. Closing the window brings the View back into the dock.
    pub(super) fn view_window(&mut self, ctx: &egui::Context) {
        if self.view_out {
            // the place it opens at is the one it had when it opened (not the live one: the builder would then fight the window being dragged)
            let start = *self.view_start.get_or_insert(self.view_win.geom);
            let id = egui::ViewportId::from_hash_of("dt-view-window");
            let mut b = egui::ViewportBuilder::default().with_title(format!("{} - View", self.name())).with_inner_size([1100.0, 760.0]).with_min_inner_size([360.0, 260.0]);
            if let Some((p, s)) = start { b = b.with_position(p).with_inner_size(s); }
            let (back, geom) = ctx.show_viewport_immediate(id, b, |ui, _class| {
                egui::CentralPanel::default().frame(egui::Frame::new().fill(BG0)).show(ui, |ui| self.view_body(ui));
                // the editor's shortcuts (undo, save, open, the shape keys) work while this window has the keyboard: ctx.input here is this window's
                self.keys(&ui.ctx().clone());
                ui.ctx().input(|i| (i.viewport().close_requested(), i.viewport().outer_rect.zip(i.viewport().inner_rect).map(|(o, n)| (o.min, n.size()))))
            });
            if back { self.view_out = false; }
            if let Some(g) = geom { self.view_win.geom = Some(g); }
        } else { self.view_start = None; }
        self.popped_windows(ctx);
        self.view_win.out = self.view_out;
        if !ctx.input(|i| i.pointer.any_down()) && self.view_win != self.view_saved { view_save(&self.view_win); self.view_saved = self.view_win.clone(); }
    }
}

/// The panels by section, as the Panels menu lists them (the View is always open and not listed).
pub const SECTIONS: [(&str, &[Pane]); 4] = [
    ("Outliner and checks", &[Pane::Outliner, Pane::Checks, Pane::Pose, Pane::Stats]),
    ("Properties", &[Pane::Properties, Pane::ModInfo, Pane::Export]),
    ("Machine", &[Pane::Signals, Pane::Audio, Pane::Paint, Pane::Joints, Pane::Drive, Pane::Controls, Pane::Extras, Pane::Rig]),
    ("Editors", &[Pane::Scripts, Pane::Templates, Pane::Bindings, Pane::Driver, Pane::Panels, Pane::Console]),
];

impl App {
    /// The Panels menu (and View → Panels): a dropdown for each section with a tick for each panel (tick to open it where it was, or floating; untick to
    /// close it) and Open all.
    pub(super) fn panel_sections_menu(&mut self, ui: &mut egui::Ui) {
        if ui.checkbox(&mut self.view_out, "View in its own window").on_hover_text("Open the 3D view as a window of its own, to put on a second screen (close it to bring it back)").changed() { ui.close(); }
        ui.separator();
        for (title, panes) in SECTIONS {
            ui.menu_button(title, |ui| {
                let Some(st) = self.dock.as_mut() else { return };
                for p in panes.iter().copied() {
                    // a pane in a window of its own counts as open; unticking it closes that window
                    let out = self.view_win.popped.iter().any(|x| x.0 == p);
                    let mut on = out || is_open(st, p);
                    let r = ui.checkbox(&mut on, if out { format!("{} (own window)", p.title()) } else { p.title().to_string() });
                    if r.changed() { if out { self.view_win.popped.retain(|x| x.0 != p); self.pop_start.remove(&p); } else if on { focus(st, p); } else { close(st, p); } }
                }
                ui.separator();
                if ui.button("Open all").clicked() { for p in panes.iter().copied() { if !is_open(st, p) && !self.view_win.popped.iter().any(|x| x.0 == p) { open(st, p); } } }
            });
        }
    }
}

#[cfg(test)]
mod section_tests {
    use super::*;
    #[test] fn the_view_window_is_remembered() {
        let v = ViewWin { out: true, geom: Some((egui::pos2(1920.0, 40.0), egui::vec2(1280.0, 900.0))), popped: vec![(Pane::Scripts, Some((egui::pos2(2000.0, 100.0), egui::vec2(700.0, 500.0)))), (Pane::Console, None)] };
        assert_eq!(view_parse(&view_text(&v)), v);
        assert_eq!(view_parse("not json"), ViewWin::default(), "a broken file opens nothing");
        assert!(view_parse(r#"{"popped":[{"pane":"Viewport"},{"pane":"Nope"},{"pane":"Rig"},{"pane":"Rig"}]}"#).popped == vec![(Pane::Rig, None)], "the View, unknown and repeated panes are dropped");
        assert_eq!(view_parse(r#"{"out":true,"pos":[0,0],"size":[10,10]}"#).geom.unwrap().1, egui::vec2(360.0, 260.0), "never smaller than usable");
    }
    #[test] fn every_panel_but_the_view_is_in_one_section() {
        for p in Pane::ALL { let n = SECTIONS.iter().filter(|(_, ps)| ps.contains(&p)).count(); assert_eq!(n, if p == Pane::Viewport { 0 } else { 1 }, "{:?}", p); }
    }
}

impl App {
    /// Put a pane in a window of its own (the View keeps its pane in the dock, holding the placeholder).
    pub(super) fn pop_out(&mut self, st: &mut DockState<Pane>, p: Pane) {
        if p == Pane::Viewport {
            self.view_out = true;
            // the View's pane goes back into the main area, where it shows "Bring the View back"
            if let Some(path) = st.find_tab(&p) { if !path.surface.is_main() { st.remove_tab(path); st.main_surface_mut().push_to_first_leaf(Pane::Viewport); } }
        } else {
            close(st, p);
            if !self.view_win.popped.iter().any(|x| x.0 == p) { self.view_win.popped.push((p, None)); }
        }
        // a floating window the pane left empty goes too
        let empty: Vec<egui_dock::SurfaceIndex> = st.iter_surfaces_mut_indexed().filter(|(_, s)| matches!(s, egui_dock::Surface::Window(t, _) if t.iter().all(|n| n.tabs().map_or(true, |x| x.is_empty())))).map(|(i, _)| i).collect();
        for i in empty.into_iter().rev() { st.remove_surface(i); }
    }

    /// Put a popped-out pane back into the dock, where its group is.
    fn pop_in(&mut self, p: Pane) {
        self.view_win.popped.retain(|x| x.0 != p);
        self.pop_start.remove(&p);
        if let Some(st) = self.dock.as_mut() { focus(st, p); }
    }

    /// The panes in windows of their own: each a native window (a second screen is fine) drawing the pane as the dock would; closing one docks the pane again.
    fn popped_windows(&mut self, ctx: &egui::Context) {
        let list: Vec<Pane> = self.view_win.popped.iter().map(|x| x.0).collect();
        let focus_req = self.focus_req.take();
        for p in list {
            let saved = self.view_win.popped.iter().find(|x| x.0 == p).and_then(|x| x.1);
            let start = *self.pop_start.entry(p).or_insert(saved);
            let id = egui::ViewportId::from_hash_of(("dt-pane-window", p));
            let mut b = egui::ViewportBuilder::default().with_title(format!("{} - {}", self.name(), p.title())).with_inner_size(float_size(p)).with_min_inner_size([260.0, 180.0]);
            if let Some((pos, s)) = start { b = b.with_position(pos).with_inner_size(s); }
            if focus_req == Some(p) { ctx.send_viewport_cmd_to(id, egui::ViewportCommand::Focus); }
            let (back, geom) = ctx.show_viewport_immediate(id, b, |ui, _class| {
                egui::CentralPanel::default().frame(egui::Frame::new().fill(BG2).inner_margin(egui::Margin::same(4))).show(ui, |ui| self.pane_body(ui, p));
                self.keys(&ui.ctx().clone());
                ui.ctx().input(|i| (i.viewport().close_requested(), i.viewport().outer_rect.zip(i.viewport().inner_rect).map(|(o, n)| (o.min, n.size()))))
            });
            if back { self.pop_in(p); continue; }
            if let (Some(g), Some(e)) = (geom, self.view_win.popped.iter_mut().find(|x| x.0 == p)) { e.1 = Some(g); }
        }
    }
}
