//! The Console window: the program's log (`crate::log`), filtered by level and text, to copy into a bug report or save to a file.
use super::theme::*;
use eframe::egui::{self, RichText};
use tracing::Level;

pub struct State { pub open: bool, pub level: usize, pub find: String, pub follow: bool }
impl Default for State { fn default() -> Self { State { open: false, level: 2, find: String::new(), follow: true } } }

const LEVELS: [(&str, Level); 5] = [("Errors", Level::ERROR), ("Warnings", Level::WARN), ("Info", Level::INFO), ("Debug", Level::DEBUG), ("Trace", Level::TRACE)];

fn colour(l: Level) -> egui::Color32 { if l == Level::ERROR { ERR } else if l == Level::WARN { WARN } else if l == Level::INFO { FG } else { DIM } }

impl super::App {
    pub(super) fn console_window(&mut self, ctx: &egui::Context) {
        if !self.console.open { return; }
        let mut open = true;
        let mut st = std::mem::take(&mut self.console);
        let (mut copy, mut save, mut clear) = (false, false, false);
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
        super::tool_win(egui::Window::new("Console").id(egui::Id::new("console-win")).open(&mut open).collapsible(false).resizable(true).default_pos([260.0, 140.0]).default_size([720.0, 380.0]), self.dock_tools.then_some(self.view_rect).flatten()).show(ctx, |ui| {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("console-level").selected_text(LEVELS[st.level].0).show_ui(ui, |ui| { for (i, (n, _)) in LEVELS.iter().enumerate() { ui.selectable_value(&mut st.level, i, *n); } });
                ui.add(egui::TextEdit::singleline(&mut st.find).hint_text("find").desired_width(160.0));
                ui.checkbox(&mut st.follow, "Follow");
                copy = ui.button("Copy").on_hover_text("Copy what is shown (your home folder is written as ~) to paste into a bug report").clicked();
                save = ui.button("Save").on_hover_text("Write what is shown to dt-studio-log.txt beside the settings file").clicked();
                clear = ui.button("Clear").clicked();
            });
            let max = LEVELS[st.level].1;
            let find = st.find.to_lowercase();
            let lines: Vec<crate::log::Line> = crate::log::lines().into_iter().filter(|l| l.level <= max && (find.is_empty() || l.msg.to_lowercase().contains(&find) || l.target.to_lowercase().contains(&find))).collect();
            ui.separator();
            let h = ui.text_style_height(&egui::TextStyle::Monospace);
            egui::ScrollArea::both().auto_shrink([false, false]).stick_to_bottom(st.follow).show_rows(ui, h, lines.len(), |ui, rows| {
                for l in &lines[rows] { ui.add(egui::Label::new(RichText::new(format!("{:8.2}  {:5} {}: {}", l.secs, l.level, l.target, l.msg)).monospace().color(colour(l.level))).extend()); }
            });
        });
        if copy { ctx.copy_text(crate::log::report(LEVELS[st.level].1, &st.find)); self.say("The log is copied.", false); }
        if save {
            let text = crate::log::report(LEVELS[st.level].1, &st.find);
            let p = crate::settings::log_file();
                match std::fs::write(&p, text) { Ok(_) => self.say(format!("Saved {}.", p.display()), false), Err(e) => self.say(format!("Could not save the log: {}", e), true) }
        }
        if clear { crate::log::clear(); }
        st.open = open;
        self.console = st;
    }
}
