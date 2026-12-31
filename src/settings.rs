//! Per-user settings (Blender path, last folder), stored as JSON in the platform's config folder.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Settings {
    pub blender: Option<String>, pub last_dir: Option<String>,
    #[serde(default)] pub official_tools: Option<String>,
    /// Projects and mods opened or saved lately, newest first: { path, name, kind, when, pinned }.
    #[serde(default)] pub recent: Vec<serde_json::Value>,
    /// Look for a newer release when the program starts (on unless turned off), and the version the user chose to skip.
    #[serde(default)] pub check_updates: Option<bool>,
    #[serde(default)] pub skip_version: Option<String>,
    /// Leave the Outliner's "Left out of the model" section out of the tree.
    #[serde(default)] pub hide_left_out: Option<bool>,
    /// How many edits Undo can step back through (0 turns it off); 50 when not set.
    #[serde(default)] pub undo_steps: Option<u32>,
    /// Panning the 3D view moves slower the closer the camera is to its target (on unless turned off); off pans at one steady speed.
    #[serde(default)] pub pan_by_distance: Option<bool>,
    /// The template repository's address (`http://127.0.0.1:8787` when not set).
    #[serde(default)] pub repo_url: Option<String>,
    /// The key the template repository asks for, if it does. Kept in this file only: the editor's state says whether there is one, never what it is.
    #[serde(default)] pub repo_key: Option<String>,
    /// The main window has the desktop's own title bar (the desktop moves it, snaps it, sends it to another screen) instead of the program's, which has its own
    /// minimise, maximise and close. Off unless turned on.
    #[serde(default)] pub system_title_bar: Option<bool>,
}
/// Whether the main window has the desktop's title bar (off by default: the program draws its own, with its window buttons).
pub fn system_title_bar(s: &Settings) -> bool { s.system_title_bar.unwrap_or(false) }

/// Where your own script templates live: beside the settings.
pub fn templates_dir() -> PathBuf { file().with_file_name("templates") }
/// Where the Console window saves the log: beside the settings.
pub fn log_file() -> PathBuf { file().with_file_name("dt-studio-log.txt") }

pub fn home() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

fn file() -> PathBuf {
    let base = if cfg!(windows) { std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(home) }
        else { std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config")) };
    base.join("dirt-town-studio").join("settings.json")
}

impl Settings {
    /// Put `path` at the top of the recent list (keeping its pin), at most 16 unpinned entries.
    pub fn add_recent(&mut self, path: &str, name: &str, kind: &str) {
        let pinned = self.recent.iter().any(|r| r["path"] == path && r["pinned"] == true);
        self.recent.retain(|r| r["path"] != path);
        let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        self.recent.insert(0, serde_json::json!({"path": path, "name": name, "kind": kind, "when": when, "pinned": pinned}));
        let mut n = 0;
        self.recent.retain(|r| { if r["pinned"] == true { return true; } n += 1; n <= 16 });
    }
    pub fn load() -> Settings { std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    pub fn save(&self) {
        let f = file();
        if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
        let _ = std::fs::write(&f, serde_json::to_vec_pretty(self).unwrap());
        // it may hold the repository's key: for this user's eyes only
        #[cfg(unix)]
        if self.repo_key.is_some() { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600)); }
    }
}

/// The window layout kept between runs (its own file, so saving it never touches the user's settings): which panels are open and how big they are.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Layout { pub left: bool, pub right: bool, pub dock: bool, pub right_w: f32, pub left_w: f32, pub dock_h: f32, #[serde(default)] pub dock_tools: bool }
impl Default for Layout { fn default() -> Self { Layout { left: true, right: true, dock: true, right_w: 0.0, left_w: 0.0, dock_h: 0.0, dock_tools: false } } }
impl Layout {
    fn file() -> PathBuf { file().with_file_name("layout.json") }
    pub fn load() -> Layout { std::fs::read(Layout::file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    pub fn save(&self) {
        let f = Layout::file();
        if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
        let _ = std::fs::write(f, serde_json::to_vec_pretty(self).unwrap());
    }
}
