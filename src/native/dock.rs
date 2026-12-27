//! Docking: every panel of the window is a pane of one `egui_dock` area. A pane can be dragged by its tab to any edge of another (splitting it), onto its
//! tab bar (stacking it), or out of the window's layout into a floating window inside the editor; closed panes come back from the View menu. The layout is
//! kept between runs in `dock.json` beside the settings. The panes' bodies are the code the fixed panels used: the left (Outliner; Checks, Pose, Stats),
//! the right (Properties, Mod Info, Export) and the bottom tabs, each drawn with the index the old tab bar would have given it.
use super::*;
use egui_dock::{DockArea, DockState, NodeIndex, NodePath, TabViewer};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Pane { Viewport, Outliner, Checks, Pose, Stats, Properties, ModInfo, Export, Signals, Audio, Paint, Joints, Drive, Controls, Extras, Rig, Scripts, Bindings, Driver, Console }

impl Pane {
    pub const ALL: [Pane; 20] = [Pane::Viewport, Pane::Outliner, Pane::Checks, Pane::Pose, Pane::Stats, Pane::Properties, Pane::ModInfo, Pane::Export,
        Pane::Signals, Pane::Audio, Pane::Paint, Pane::Joints, Pane::Drive, Pane::Controls, Pane::Extras, Pane::Rig,
        Pane::Scripts, Pane::Bindings, Pane::Driver, Pane::Console];
    pub fn title(self) -> &'static str {
        match self {
            Pane::Viewport => "View", Pane::Outliner => "Outliner", Pane::Checks => "Checks", Pane::Pose => "Pose", Pane::Stats => "Stats",
            Pane::Properties => "Properties", Pane::ModInfo => "Mod Info", Pane::Export => "Export",
            Pane::Signals => "Signals", Pane::Audio => "Audio", Pane::Paint => "Paint", Pane::Joints => "Joints", Pane::Drive => "Drive",
            Pane::Controls => "Controls", Pane::Extras => "Extras", Pane::Rig => "Rig",
            Pane::Scripts => "Scripts", Pane::Bindings => "Key bindings", Pane::Driver => "Driver rigging", Pane::Console => "Console",
        }
    }
    /// The panes that stood together in the fixed layout: a closed pane reopens beside them.
    pub fn group(self) -> &'static [Pane] {
        match self {
            Pane::Viewport => &[Pane::Viewport],
            Pane::Outliner => &[Pane::Outliner],
            Pane::Checks | Pane::Pose | Pane::Stats => &[Pane::Checks, Pane::Pose, Pane::Stats],
            Pane::Properties | Pane::ModInfo | Pane::Export => &[Pane::Properties, Pane::ModInfo, Pane::Export],
            Pane::Scripts | Pane::Bindings | Pane::Driver | Pane::Console => &[Pane::Scripts, Pane::Bindings, Pane::Driver, Pane::Console],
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
            let size = match p { Pane::Scripts => egui::vec2(760.0, 520.0), Pane::Bindings => egui::vec2(900.0, 520.0), Pane::Driver => egui::vec2(560.0, 560.0), Pane::Console => egui::vec2(720.0, 380.0), _ => egui::vec2(420.0, 480.0) };
            if let Some(w) = st.get_window_state_mut(s) { w.set_size(size); }
        }
    }
}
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
    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Pane) {
        let app = &mut *self.app;
        match *tab {
            Pane::Viewport => {
                let rect = ui.available_rect_before_wrap();
                let resp = ui.allocate_rect(rect, Sense::click_and_drag());
                app.viewport(ui, rect, &resp);
                if app.scene.objects.is_empty() && app.job.is_none() && app.project()["source"]["kind"].as_str().unwrap_or("none") == "none" { app.welcome(ui, rect); }
            }
            Pane::Outliner => app.outliner_pane(ui),
            Pane::Checks => { app.ltab = 0; app.left_body(ui); }
            Pane::Pose => { app.ltab = 1; app.left_body(ui); }
            Pane::Stats => { app.ltab = 2; app.left_body(ui); }
            Pane::Scripts => app.scripts_pane(ui),
            Pane::Bindings => app.controls_pane(ui),
            Pane::Driver => app.driver_pane(ui),
            Pane::Console => app.console_pane(ui),
            p => {
                if let Some(i) = p.right_index() { app.rtab = i; app.right_body(ui); }
                else if let Some(i) = p.bottom_index() { app.dtab = i; ui.add_space(4.0); app.dock_body(ui); }
            }
        }
    }
}

impl App {
    /// Bring a pane to the front (opening it if it was closed): what a click on a finding, "Open the Rig tab" and the like do.
    pub(super) fn go(&mut self, p: Pane) { if let Some(st) = self.dock.as_mut() { focus(st, p); } }

    /// The dock area under the header: every pane, then the layout saved when it changed and no button is held.
    pub(super) fn dock_area(&mut self, root: &mut egui::Ui, ctx: &egui::Context) {
        let Some(mut st) = self.dock.take() else { return };
        // a floating pane stays inside the dock area, never over the title bar or the project tabs
        let bounds = root.max_rect();
        DockArea::new(&mut st).id(egui::Id::new("dt-dock")).style(style(ctx)).window_bounds(bounds).show_leaf_collapse_buttons(false).show_leaf_close_all_buttons(false)
            .show_inside(root, &mut Viewer { app: self });
        if !ctx.input(|i| i.pointer.any_down()) {
            let t = save_text(&st);
            if t != self.dock_saved { save(&t); self.dock_saved = t; }
        }
        self.dock = Some(st);
    }

    /// The View menu's list of panes: a tick opens or closes each; Reset layout puts the default back.
    pub(super) fn pane_switches(&mut self, ui: &mut egui::Ui) {
        let Some(st) = self.dock.as_mut() else { return };
        for p in Pane::ALL.iter().copied().filter(|p| *p != Pane::Viewport) {
            let mut on = is_open(st, p);
            if ui.checkbox(&mut on, p.title()).changed() { if on { focus(st, p); } else { close(st, p); } }
        }
    }
    pub(super) fn reset_layout(&mut self) { self.dock = Some(default_layout()); }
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
