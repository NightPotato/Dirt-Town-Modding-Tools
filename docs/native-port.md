# Native (egui) port: status

Branch `egui-port`. Replaces the Tauri webview with an all-Rust window (egui + OpenGL) that calls the same backend
(`server`, `check`, `project`, `mesh`) in-process. The Tauri app stays buildable on `main` (tag `option-a-tauri`).

Build and run (inside `nix develop`):

    cargo build --no-default-features --features native
    ./target/debug/dt-studio --native <mod folder | .dtproj | .blend>
    scripts/native_shot.sh out.png <file>      # screenshot on a virtual X display (forces X11, never touches the desktop)
    cargo test --no-default-features --features native native

Look: `src/native/theme.rs` holds the tokens of `web/app.css` (`--bg0 .. --acc`). The reference screenshots are `docs/images/`.

## Done (phase 0 spike)
- Frameless window with drag, maximise, minimise, close, edge resize (painted icons; the bundled fonts have no symbol glyphs).
- Header, left outliner + Checks/Pose/Stats, right Properties/Mod Info/Export, bottom dock tabs, footer: the layout of `web/index.html`.
- 3D viewport (`src/native/viewport.rs`): the backend's `State.scene` + `geom` as a lit triangle soup per part, orbit / pan / zoom / frame,
  ray picking, selection tint + box, ground grid, axes, axis legend. Tests: projection/ray agreement, framing, picking on the backhoe example.
- Outliner (parent tree + filter) and the checker's findings from the backend.

## Not done
Open dialog and recent list, project name in the tab, quick icons and status text, every dock tab (Signals graph, Audio, Paint, Joints,
Drive, Controls, Extras), schema-driven forms, wizards, undo, floating windows (scripts, controls), per-body overlays (boxes, joints, rams,
eyes), gizmos, marquee select, hide/isolate, pose preview and rig/cylinder logic (still only in `web/app.js`), Inter font, updater UI,
release packaging. See the phase table in the conversation that created this branch.

## Notes
- The host session is Wayland; run windows only through `scripts/native_shot.sh` (X11 on Xvfb) or they open on the real desktop.
- `check::voice_tests::a_pinned_klonk_and_a_ram_voice_count_their_sounds` fails when the examples are not found at `../../Ref` (a worktree
  is one level deeper): its SKIP sentinel is not handled. Pre-existing, unrelated.
