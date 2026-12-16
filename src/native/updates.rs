//! Updates: ask GitHub (through the backend) for a newer release at start-up and on demand, show its notes, and install it. The program installs only a
//! download it can check against the release's SHA-256 checksum.
use super::theme::*;
use super::ui::*;
use super::{App, JobKind};
use eframe::egui::{self, RichText};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use crate::server::Method;

#[derive(Default)]
pub enum Stage {
    #[default]
    Idle,
    Checking { manual: bool, since: Option<Instant>, polled: Option<Instant> },
    Available { info: Value, manual: bool },
    Installed(String),
}

#[derive(Default)]
pub struct State { pub stage: Stage, pub started: bool }

impl App {
    /// Ask the backend to look for a release (the answer is polled in `updates_tick`).
    pub(super) fn check_updates(&mut self, manual: bool) {
        match self.api(Method::Post, "/api/update/check", &if manual { json!({"force": true}) } else { json!({}) }) {
            Ok(_) => self.upd.stage = Stage::Checking { manual, since: Some(Instant::now()), polled: None },
            Err(e) => { if manual { self.say(e, true); } }
        }
    }

    /// Once a frame: start the first check, poll a running one, draw the dialogs.
    pub(super) fn updates_tick(&mut self, ctx: &egui::Context) {
        if !self.upd.started {
            self.upd.started = true;
            if self.state["settings"]["checkUpdates"] != false { self.check_updates(false); }
        }
        if let Stage::Checking { manual, since, polled } = &mut self.upd.stage {
            let (manual, since_v) = (*manual, since.unwrap_or_else(Instant::now));
            ctx.request_repaint_after(Duration::from_millis(500));
            if polled.map_or(true, |p| p.elapsed() > Duration::from_millis(500)) {
                *polled = Some(Instant::now());
                let u = self.api(Method::Get, "/api/update", &Value::Null).unwrap_or(Value::Null);
                if u["checked"] == true && u["checking"] != true {
                    self.upd.stage = Stage::Idle;
                    if let Some(e) = u["error"].as_str() { if manual { self.say(format!("Could not check for updates: {}", e), true); } }
                    else if u["release"].is_null() { if manual { self.say(format!("You have the latest version ({}).", u["current"].as_str().unwrap_or("")), false); } }
                    else if !(u["release"]["skipped"] == true && !manual) { self.upd.stage = Stage::Available { info: u, manual }; }
                } else if u["checking"] != true && u["checked"] != true && since_v.elapsed() > Duration::from_secs(2) { self.upd.stage = Stage::Idle; }
                else if since_v.elapsed() > Duration::from_secs(30) { self.upd.stage = Stage::Idle; if manual { self.say("The update check is taking too long: try again later.", true); } }
            }
        }
        self.update_window(ctx);
    }

    fn update_window(&mut self, ctx: &egui::Context) {
        enum Do { Skip(String), Later, Install(String), Restart }
        let mut act: Option<Do> = None;
        match &self.upd.stage {
            Stage::Available { info, .. } => {
                let r = &info["release"];
                let (can, ver) = (r["hasAsset"] == true && r["checksum"] == true, r["version"].as_str().unwrap_or("").to_string());
                let why = if r["hasAsset"] != true { format!("This release has no {} for this computer, so it cannot be installed from here.", r["asset"].as_str().unwrap_or("download")) } else if !can { "This release publishes no checksum for its download, so it will not be installed from here (the program only installs a download it can verify).".to_string() } else { String::new() };
                let notes: String = r["notes"].as_str().unwrap_or("").trim().chars().take(1800).collect();
                egui::Window::new("Update available").id(egui::Id::new("update")).collapsible(false).resizable(true).default_width(480.0).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                    ui.label(RichText::new(format!("Dirt Town Mod Suite {}", ver)).strong());
                    ui.label(RichText::new(format!("is available. You have {}.", info["current"].as_str().unwrap_or(""))).color(DIM));
                    if !notes.is_empty() { ui.add_space(6.0); egui::ScrollArea::vertical().max_height(230.0).show(ui, |ui| { ui.label(RichText::new(&notes).size(11.5).monospace()); }); }
                    if !why.is_empty() { ui.add_space(6.0); ui.label(RichText::new(&why).color(WARN)); if let Some(p) = r["page"].as_str() { ui.hyperlink_to("Open the release page", p); } }
                    ui.add_space(6.0);
                    ui.label(RichText::new("The download is checked against the release's SHA-256 checksum before it replaces this program.").size(10.5).color(DIM));
                    ui.add_space(8.0);
                    button_row(ui, |ui| {
                        if can && primary(ui, "Update now").clicked() { act = Some(Do::Install(ver.clone())); }
                        if ui.button("Later").clicked() { act = Some(Do::Later); }
                        if ui.button("Skip this version").clicked() { act = Some(Do::Skip(ver.clone())); }
                    });
                });
            }
            Stage::Installed(v) => {
                let v = v.clone();
                egui::Window::new("Updated").id(egui::Id::new("updated")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                    ui.label(format!("Version {} is installed. Restart to use it.", v));
                    ui.add_space(8.0);
                    button_row(ui, |ui| { if primary(ui, "Restart now").clicked() { act = Some(Do::Restart); } if ui.button("Later").clicked() { act = Some(Do::Later); } });
                });
            }
            _ => {}
        }
        match act {
            Some(Do::Later) => self.upd.stage = Stage::Idle,
            Some(Do::Skip(v)) => { let _ = self.api(Method::Post, "/api/update/skip", &json!({"version": v})); self.upd.stage = Stage::Idle; }
            Some(Do::Install(v)) => { self.upd.stage = Stage::Idle; self.pending_version = v; self.start(ctx, JobKind::Install, "/api/update/install", json!({}), "Downloading and checking the update…"); }
            Some(Do::Restart) => { match self.api(Method::Post, "/api/update/restart", &json!({})) { Ok(_) => ctx.send_viewport_cmd(egui::ViewportCommand::Close), Err(e) => self.say(e, true) } }
            None => {}
        }
    }
}
