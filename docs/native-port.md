# Native (egui) port: status

Branch `egui-port`. Replaces the Tauri webview with an all-Rust window (egui + OpenGL) that calls the same backend
(`server`, `check`, `project`, `mesh`) in-process through `server::handle` (the JSON API the web UI used). The Tauri app stays
buildable on `main` (tag `option-a-tauri`); the default features still build it.

Build and run (inside `nix develop`):

    cargo build --no-default-features --features native
    ./target/debug/dt-studio --native <mod folder | .dtproj | .blend | .zip>
    cargo test --no-default-features --features native

Looking at it without opening a window on the desktop (the host is Wayland; these force X11 on a virtual display):

    scripts/native_shot.sh out.png [FILE]
    scripts/native_click.sh OUTDIR [FILE] -- wait 7 focus click X Y type TEXT key ctrl+z shot NAME   # real xdotool events

Look: `src/native/theme.rs` holds the tokens of `web/app.css`; Inter is embedded (`assets/fonts`, OFL). Web screenshots: `docs/images/`.

## Layout of src/native
- `mod.rs`: app core (state, open/save/export jobs on threads, undo/redo, keys), header, menus, panels, welcome card, viewport.
- `viewport.rs`: camera, triangle-soup scene from the backend, GL renderer, ray picking.
- `forms.rs`: schema-driven forms (every key type, add-key list, rows with duplicate/remove, nested tables, stable-build limits).
- `dialogs.rs`: file browser (open / save as / export folder over /api/fs), settings, export report.
- `ui.rs`, `theme.rs`: painted icons, tabs, tokens. `tests.rs`: camera/picking tests and a headless draw of every schema table.

## Done
- Frameless window (drag, maximise, edge resize), header with quick icons and status, File/Edit/View menus, Ctrl+O/S/Shift+S/Z/Y.
- Open (.blend/.dtproj/.zip/mod folder, on a thread), recent list, save, save as, export with a report and "export anyway".
- 3D view with orbit/pan/zoom/frame/pick, outliner tree + filter, checks list, part properties.
- Forms in the dock (Audio voices, Joints & rams incl. bodies, Drive, Controls, Extras) and Mod Info (model, scripts, tune); every edit
  goes through `commit` (undo, checker, dirty marker). Verified with real clicks: typed a mass, saw the dirty dot, undo and redo.
- Overlays over the model (`overlays.rs`): body shape boxes per body colour, centres of mass, joint pivots and axes, seat eye, hitch pin,
  track pairs, wheels; the mesh is drawn through `[model] axes/offset` (redrawn when those are edited). View menu switch.
- Export tab (verdict, export button); clicking a finding opens the dock tab that holds its table.

## Not done
Signals graph, Paint tab, Audio analysis/playback, Scripts and Controls windows, Export tab (right), per-body overlays (boxes, joints,
rams, eyes), gizmos, marquee select, hide/isolate, pose preview and the rig/cylinder logic (still only in `web/app.js`), outliner bodies
and drag-drop, templates (auto-setup), conversion report dialog, updater UI, release packaging (CI, AppImage), Windows run.

## Notes
- Edits to files in this checkout from a background session need `.claude/settings.json` `worktree.bgIsolation = none`.
- The test windows must go through the scripts (X11 on Xvfb); a bare `--native` run opens on the real desktop.
