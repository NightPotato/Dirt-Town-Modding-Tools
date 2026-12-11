//! The desktop window (Tauri). The UI talks to the same API handler the browser mode uses, through two commands.
use serde_json::Value;
use std::sync::Mutex;
use tauri::State as TState;
use tiny_http::Method;

use crate::server::{self, State};

/// JSON API: `path` is the part after /api/ (it may carry a ?query), `body` the JSON to POST (null for a GET).
#[tauri::command]
async fn api(state: TState<'_, Mutex<State>>, path: String, body: Option<Value>) -> Result<Value, String> {
    let (method, bytes) = match body { Some(b) => (Method::Post, serde_json::to_vec(&b).map_err(|e| e.to_string())?), None => (Method::Get, vec![]) };
    let (code, _, data) = server::handle(&state, &method, &format!("/api/{}", path), &bytes);
    let v: Value = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    if code >= 400 { return Err(v["error"].as_str().unwrap_or("request failed").to_string()); }
    Ok(v)
}

/// The model's geometry, as raw bytes (no JSON round trip for a 15 MB blob).
#[tauri::command]
async fn geom(state: TState<'_, Mutex<State>>) -> Result<tauri::ipc::Response, String> {
    Ok(tauri::ipc::Response::new(state.lock().unwrap().geom.clone()))
}

/// Window controls for the built-in title bar (the window has no frame of its own).
#[tauri::command]
fn win_ctl(window: tauri::Window, action: String) -> Result<bool, String> {
    let e = |e: tauri::Error| e.to_string();
    match action.as_str() {
        "min" => window.minimize().map_err(e)?,
        "max" => { if window.is_maximized().map_err(e)? { window.unmaximize().map_err(e)? } else { window.maximize().map_err(e)? } }
        "close" => window.close().map_err(e)?,
        "drag" => window.start_dragging().map_err(e)?,
        a if a.starts_with("resize:") => {
            use tauri_runtime::ResizeDirection as D;
            let d = match &a[7..] { "n" => D::North, "s" => D::South, "e" => D::East, "w" => D::West, "ne" => D::NorthEast, "nw" => D::NorthWest, "se" => D::SouthEast, "sw" => D::SouthWest, _ => return Ok(false) };
            window.start_resize_dragging(d).map_err(e)?
        }
        _ => {}
    }
    window.is_maximized().map_err(e)
}

pub fn run(file: Option<String>) {
    let mut st = crate::new_state();
    if let Some(f) = file { if let Err(e) = server::open_initial(&mut st, &f) { eprintln!("{}", e); } }
    tauri::Builder::default()
        .manage(Mutex::new(st))
        .invoke_handler(tauri::generate_handler![api, geom, win_ctl])
        .run(tauri::generate_context!())
        .expect("error while running the Dirt Town Vehicle Studio window");
}
