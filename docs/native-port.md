# The native (egui) program: status

The program is an all-Rust window (egui + OpenGL) that calls the backend (`server`, `check`, `project`, `mesh`) in-process through `server::handle` (the JSON
API the old web UI used). It was `egui-port`; it becomes `main`. The earlier Tauri program is the branch `legacy-tauri` (and the tags `v0.2.1`, `option-a-tauri`):
reference only, not built or developed.

## Branches and releases
- Work happens on branches and is merged into `main`. There is no CI: releases are built, bundled and uploaded by hand (`scripts/release.sh`, `scripts/make-appimage.sh`, `gh release create`; see the README's Updates section).

Build and run (inside `nix develop`):

    cargo build
    ./target/debug/dt-studio <mod folder | .dtproj | .blend | .zip>
    cargo test                           # cargo build --no-default-features is the window-less build

Looking at it without opening a window on the desktop (the host is Wayland; these force X11 on a virtual display):

    scripts/native_click.sh OUTDIR [FILE] -- wait 7 focus click X Y type TEXT key ctrl+z shot NAME   # real xdotool events

Look: `src/native/theme.rs` holds the colour and spacing tokens (they match the old web interface's look); Inter is embedded (`assets/fonts`, OFL). Screenshots: `scripts/shots.sh` makes `docs/images/` from the developers' examples.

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
- **Tow points** (recovery): drawn as eyes (ring the hook passes through, shank into the machine, direction tip; faint when `drawn = false`); click one in the view to open its row; the target button beside any position field lets you click the model to set it, which also sets the body that carries the part and a tow point's side from the surface (`src/native/mod.rs apply_pick`).
- **Rams**: each joint's travel is drawn (hinge arc, slider line, gimbal axis arcs): green when a ram drives it, purple when it swings free; the rig's cylinder pins (green base, red end, line between); a Ram overview table in Joints and rams (`rams.rs`: axis, range, driven by, asked by, rate, full stroke, relief); a ram's joint list offers `joint.axis` for gimbals.
- **Move gizmo**: select a tow point, joint pivot, seat eye or hitch pin (click it, or open its row) and three axis arrows appear (x red, y blue, z green, constant size on screen); drag one to move the point along it (Shift snaps to 5 cm). One drag is one undo step.
- **Signals tab** (`graph.rs`): which unit feeds which, as a graph. Nodes are the rows of the unit tables (controls, filters, drives, rams, joints, engine, seat ...), edges are signals read (`throttle.value`), named links, and broken ones (red; a problem count with the list on hover); a signal read from a unit that runs later in the step is dotted yellow. Pan, zoom (wheel), drag nodes (positions saved in the project's `graphPos`, same as the old version), click a node to open its row, right-click a line to disconnect it (clears that key), right-click a node to put it back, Auto layout, Fit. Drag from a node's port (the small circle on its left or right) onto another node to connect them: a small window lists the inputs that fit (the old version's rules, `link_candidates`), a current one marked; right-click empty canvas to add a unit (the same defaults as the forms' + Add), placed where you clicked.
- **Rams in the viewport**: every joint's travel has an arrowhead toward its max end, the pivots carry the joint names, the rig's cylinder pins carry their part names, and selecting a ram (in the graph or its row) selects its joint: white arc, the pivot gizmo, and three handles you can drag: *min* and *max* at the ends of the travel (a hinge's degrees follow the pointer round the arc, rounded to 1, 5 with Shift; a slider's metres to 1 cm, 5 with Shift) and *axis* at the tip of the axis line (snaps to +-x, +-y, +-z). Click an arc to select its joint. Not done: gimbal axis handles, and moving a cylinder's pins (they are part origins in the mesh).
- **Ram cylinders**: each ram of the rig file (`[[pinned_ram]]` and `[[cylinder]]` rows, `overlays::ram_geometry`) is drawn with its two pins (green at the barrel's origin, red at the rod's), the barrel as a thick shaft reaching from its pin, the rod as a thinner one back from its pin (each as long as its part), the pin-to-pin line, and the part names. Parts carry their aim and length (`Obj.aim`, `Obj.len`).
- **Pose tab** (left-bottom, `pose.rs`): a slider per joint axis (a hinge between its stops, a slider in metres, each unscripted gimbal axis), Rest pose, double-click a slider to zero it. Bodies stand where their joints put them (first body fixed); every model part rides its body (manual `bind`, the body that draws it or an ancestor, a gimbal axis's part, else the first body); the GL view draws per-part matrices; shapes, pivots, arcs, seat eyes, wheels and the ram pins and shafts follow. While posed, handles and markers are off and picks are stored in the rest frame. The rig's linkages follow too (`rig_mats`): a `rocker_link` rocker turns until its link keeps its length, and each `pinned_ram` barrel and rod mesh is laid between its two pins, at rest as well as posed. Not done: `tp_linkage`, `driveshaft`, `cylinder` rockers, suspension travel.
- **Stats tab** (`stats.rs`): sizes against the game's limits (mesh 16 MB, parts 1024, primitives 2048, paint areas 32, shapes per body 32, sounds 64 / 16 MB) with bars that turn yellow past 80% and red past 100%, machine counts and mass, checks. **Hide/isolate**: H hides the selected part, Shift+H isolates it, Alt+H (or View > Show all parts) brings everything back; hidden parts are dimmed in the outliner and cannot be picked.
- **Scripts window** (Tools > Scripts…, `scripts.rs`, `luau.rs`): the item's step, render and cab slots, a code editor with Luau colouring, edits kept in the project (`scriptsText`, written on export, visible to the checker), Revert to the file, Stop using, and `+ step/render/cab` which starts one from a template. Not done: line numbers, find, auto-indent.
- **Audio tab** (dock, `audio.rs`): voice tables on the left, on the right every sound the voices name (found by walking the voice rows into slots), each with waveform, length, size and what the game would refuse. Play/Stop through the backend's own player, Assign/Replace through a WAV browser (a mode of the file browser), pick one already in the mod, add a take to a list, remove, one-click Convert to game format, totals against 64 files and 16 MB. Not done: stopping the player when the editor closes, drag-and-drop of WAVs.
- **Frames**: a scene from a `.blend` is drawn in the game frame (the project's forward axis, scale, shift) before `[model] axes/offset`; `Xf::for_scene` is the one transform every vertex, box and origin takes.
- **Controls window** (Tools > Controls…, `controls.rs`): every control with its label, kind, axis ends and up to two bindings per device (keyboard and mouse, gamepad, joystick and wheel). Click a binding and press the input: keys and mouse buttons are captured live; an axis asks for the positive end, then the negative (`W / S`); gamepad and joystick inputs are picked from lists (egui has no gamepad input, so no live capture) or typed; "keep prompting" walks to the next empty binding; new controls, reorder, remove. Not done: modifier-only keys (typed instead, a `Left Shift` button), live gamepad capture.
- **Graph clicks show the unit in the Properties panel** (not the dock): its fields in one column (labels above inputs when narrow), with Advanced (opens the row in the dock tab), Duplicate and Delete. Delete also works from the graph (right-click, or the Delete key on the selected node); deleting a joint takes the rams that move it; Ctrl+Z brings anything back. The right panel keeps the width you drag it to (it used to shrink under its content).
- A ram's joint (and a steering row's or roll spring's) is picked from a list of the item's joints, gimbal axes included.
- **Paint tab** (`paint.rs`): the model's paint areas (name, colour picker, how many materials use each) and its materials; a colour change recolours the model in the view at once (`Scene::recolor` rewrites only the triangles of the changed materials). For a .blend source it also edits each material's slot and area, the vertex-colour mode, and adds, renames and removes areas (not exercised against a real .blend here: Blender is needed).
- Form rows and overlays are linked: opening a row draws its overlay white, clicking an overlay opens its row (scrolled into view).
- **Outliner** (`outliner.rs`): Bodies (each with its joints, box shapes and the parts that ride it), "Left out of the model" (a .blend's unassigned objects) and Units. Ctrl-click or Shift-drag (marquee) picks several parts; drag them onto a body, or right-click: move to a body, leave out, select similar, hide, new body or item from them. New body (fitted box, pivot at the end nearest the parent, parts bound), delete body (takes its joints and rams). For a `.blend` a body gets its model part made on first use; `pose::bind_of_project` is the one rule for which body a part rides.
- **Properties for parts**: the picked parts, "ride a body", a .blend's model part (assign or leave out), new body from them, frame.
- **Mod Info** (`modinfo.rs`): mod id/name/author/version, game build (stable or staging), the items (switch, remove, add: blank, from selected parts, an attachment, a .blend, a built mod), item name and id, the model table, the model source (a .blend's forward axis, scale and shift, Re-read, Auto-setup with the template picker), moved ram pins, scripts and tuning. The conversion report of a format-1 mod. File > New vehicle / Open a built mod ask for the game build first; Project library; several projects open as tabs (close asks when there are unsaved changes).
- **Updates** (`updates.rs`): checked at start-up and from File > Check for updates; the release notes, skip, update now (download checked against the SHA-256), restart. An AppImage updates itself from the `.AppImage` asset.
- **Driver rigging** (`driver.rs`, Tools menu): detect the figure's hands and feet from the model's `<part>_grip` / `<part>_pad` marks, a report of missing marks, the `driver` table beside it.
- **Shapes in the view** (`shapes.rs`): with a body selected, click a box's edge (or its row in the outliner); Move arrows, Size handles on each face (the opposite face stays), Rotate rings. Colour modes (painted, original, by body), parts left out of the model hidden (View menu), View panel toggles and Reset layout.
- **Pose** also lays the rig's cylinder rockers, bucket rocker and link, dog-bone loader linkage, rams and driveshafts (`pose::rig_mats`), gimbal axes have end-of-travel handles.
- Scripts window: line numbers, Find (Enter for the next match, the match is highlighted), auto-indent after Enter. Audio: + loop and + start, loops removable, files dropped on the window open (a .blend, .dtproj, .zip, mod folder) or join the mod (.wav).

## Not done
- Controls: a lone modifier key (Left Shift on its own) cannot be captured live: it is typed or picked. Live gamepad, joystick and wheel capture uses `gilrs` and has not been tried with a real device here.
- The Windows build has been cross-compiled (`nix build .#windows-native`) but never run on Windows; everything has been tested on a virtual X display, not on the real Wayland desktop.
- Paint's .blend path is untested with a real Blender (opening a .blend and auto-setup were).
- Release: `scripts/make-appimage.sh` and the Linux desktop build have not been tried on another machine.

## Notes
- Edits to files in this checkout from a background session need `.claude/settings.json` `worktree.bgIsolation = none`.
- The test windows must go through the scripts (X11 on Xvfb); a bare `--native` run opens on the real desktop.

## Naming and grouping conventions (src/native/groups.rs)
- The schema's keys are the game's own and stay as they are in files; the screen shows sentence-case labels ("Center of mass"), the raw key on hover.
- Units go inside the field (`5400 kg`, `0.30 m`, `15 °`), never in the label: they come from the schema's `unit` or a trailing `_deg`, `_hz`, `_s`, `_m`, `_kg`, `_n`.
- A table's keys are sorted into named groups (nouns: "Mass and balance", "Gearbox", "Chase camera"); the main tables are hand-sorted, the rest are split
  by the first word of their keys, and unknown keys land in "More". A test checks every hand-sorted key exists in the schema.
- Dock tabs split their tables under sub-headings (`tab_groups`): Drive = Seat and engine / Tracks / Wheels and axles / Towing and tools, and so on.
- Inputs: dark wells with a hairline edge; bounded numbers get a slider (with its number box), unbounded ones a drag box; x/y/z carry axis-colour bars;
  switches are pills; the ✕ on a key says "back to the default" when the key has one.
- The window: the header lays the window controls out first from the right edge, so they cannot be pushed off the screen; panels are a fraction of
  the window width; the camera frames the model for the view's actual aspect.

## Added after the first port (this round)
- **Layout kept between runs** (`settings::Layout`, `layout.json` beside the settings): panels open or shut, left and right widths, dock height. Reset layout does not yet reset the left width and dock height (egui keeps those itself).
- **Keys**: W / E / R pick the shape tool, Delete removes and Ctrl+D duplicates the selected shape; Up / Down walk the Outliner; Space opens the add-a-unit list in the Signals graph; a Snap switch for dragging graph nodes. The Properties panel's left edge drags again.
- **View drawings** (`overlays.rs`): a posed joint's angle and offset with their figures, a container's load box, `[[plane]]` squares with their normal, the model's `[[hose]]` curves, lamps with their aim and the exhaust mouth, a cutting body's cut face. Hoses, lamps and the exhaust are placed from the part's origin, ignoring the part's own turn. **Cab** button (`Camera::cab`): sit at the seat's eye, drag turns the head.
- **Ram pins**: click a pin of an opened mod's mesh and drag its arrows; stored as `pins` (`Xf::unpoint` turns the view's point back into the model's frame), the mesh redrawn when the drag ends. Alt+click on a box edge picks a shape on any body.
- **New body** has "also add a control and a ram" (`outliner::wire_ram`). **Mod Info > Tuning** is a table with the figures scripts read (`tune.rs`). **Properties** lists a unit's connections. Free-form JSON fields spread long values over lines.
- **Simulate** (Pose tab, `sim.rs`): keyboard controls move each ram's joint at the ram's rate. Experimental; no physics or scripts.
- Not tried against the real desktop: all of the above was built and unit-tested, not driven with the mouse here.

## Added in the section 2 round
- **Items drawn by part of a shared mesh** stand where their shapes are: `[model] rot_deg` turns the model after `axes` (`Xf::from_item`), and `leave_out` / `leave_out_named` drop parts and what hangs from them (`outliner::model_left_out`; a part one of the item's bodies draws stays) from the view, the outliner, picking and the parts line.
- **Panels**: nothing in Mod Info is wider than the right panel any more (a wide child pushed the whole panel aside); long paths wrap anywhere (`ui::wrap_any`); the Scripts window's editor follows the window's own last size.
- **Drawings**: strut ghost wheels at both ends of travel, a bucket's load box, heap, guard and cutting edge, hook ears, a bracket's shaft.
- **Shapes**: a profile and a cutting body's cut face have move and size handles (the cut face is `shapes::CUT`, one more shape of its body); a plane's point can be dragged; the Paint tab assigns the picked parts' materials to an area or takes them out of every area; the Drive tab opens with a wiring view; Shift, Ctrl, Alt, Super and Caps Lock are captured live in Controls.
- Still open (see `todo.md`): a hopper's heap and handles, a profile's own points, adding a shape by clicking, wipers, key fobs and the driver's hand and foot targets, multi-selection for shapes and the Pose tab, empty nodes of a `.blend`.

## Added after that
- **View menus** stay open while switches are clicked (`stay_open_menu`). A plain click on a collision shape's edge selects it on any body (Alt skips shapes); the Hopper, profile (move, size and every point), cut face and a container's load box are all shapes of their body (`shapes::CUT`, `LOAD`).
- **Drawings**: hoppers, a hopper container's heap crown and load point, a bogie's beam, the driver's hand and foot marks, a shift lever's grip and a key fob's marks (`overlays::rig_marks`). A `.blend`'s empty nodes are clickable dots. A plane's normal has a handle; "Add a box by clicking" adds a shape at a click.
- **Simulate** reads gamepads, joysticks and wheels (`Pads::live`), wraps a turning slew, and does not let a bound key trigger an editor shortcut.
- **Last of the old editor's list**: tyre give (`g / (2 pi f)^2`) and the wipers' sweep are drawn; a hopper's figures, a container's crown and load point, and a profile's points are handles; Ctrl+click picks several shapes (Move drags them together, Delete and Ctrl+D act on all); the Pose tab has a Picked only switch.
- **Script templates** (`templates.rs`, `assets/templates/*.luau`): a `.luau` with `-- template/slot/describe/param/tune` header lines and `{{param}}` placeholders; the Scripts window's Templates… lists the built-in ones and the files in `<settings>/templates`, asks for the parameters, writes the slot's script and adds the tuning figures. **Auto-completion** (`complete.rs`) in the script editor, **Pick** modes in the view bar, **Dock tools in the view**, Simulate toggles and presses.
- **Far copy and walk surface in Rust** (`farcopy.rs`, `walkfit.rs`, `hull.rs`): `dt-studio far <mod>` and `dt-studio walk <mod> [--skip PATTERN] [--drawn BODY...]`, and the export's two ticks, make a mod's `.coarse` and `.walk.toml` without `uv`, Python or the developers' tools (meshoptimizer is linked in, which needs a C++ compiler to build the editor, not to run it). Checked against the developers' files for the staged crawler excavator: level 2 of the far copy within 0.3%, the walk surface within 1% of their hull count; level 1 of the far copy is heavier (see todo.md).
- **Template repository** (`repo.rs`, `snippets.rs`): `dt-studio repo [--listen ADDR] [--data DIR] [--seed DIR]`, read-only (no upload or sharing: the person running it adds `.luau` files to its templates folder, users keep their own templates locally); the editor's Templates window lists and downloads through the address in Settings.
