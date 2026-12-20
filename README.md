# Dirt Town Mod Suite

Turn a Blender model into a **Dirt Town** machine mod, and edit it visually: bodies, collision boxes, joints and rams, drive and controls, paint, sounds and scripts. One desktop program for **Linux and Windows**. It reads and writes the game's **mod format 2**, checks your work against the game's rules before you ever start the game, and exports a mod folder the game can load.

![The Mod Suite with the developers' flatbed truck example open](docs/images/02-opened.png)

> **Work in progress.** The rules the program checks come from the developers' mod README, but nothing here can run the game. A machine's *behaviour* (its drive, hydraulics, sounds) is only known once you load it, and the numbers auto-setup starts you with are guesses to tune. See [Status](#status).

## What it does

- **Opens a `.blend`** (Blender reads it for you in the background), draws it in a 3D viewport, and builds a starter machine from it: parts, bodies, a hull box, a seat, an engine, tracks or wheels, controls and a drive, paint areas and material slots.
- **Two game builds**: choose **stable** (the public build) or **staging** (the newest, with the excavator, drawbar and rock claw drops: planes, the S70 quick coupler and its tools, hoses, hinges that turn, shared pump power, towed trailers with a drawbar, tools and attachments with parts on joints and a claw's catch) per vehicle; for stable the editor refuses what only staging reads.
- **Converts format 1 mods**: the old tables become format 2 rows where there is a translation, with a full report of what was and was not converted.
- **Opens a finished mod** (a folder, a `.zip`, or a mod loader's package, with a `mod.toml`; you say which game build it is for) so you can see and change everything in it. One mod can hold **several items**.
- **Edit in the viewport**: select parts and put them on a body, fit collision boxes to them, place joints by clicking the model, swing the joints to try them, drag points and boxes.
- **Edit the machine as a graph**: every unit (controls, mixes, rams, pump, engine, drive ...) is a node you can move, add, and link by dragging; every unit also lists what it reads and what reads it.
- **Controls window**: click a binding and press the key, mouse button, gamepad stick or joystick input; it writes the game's binding text for you.
- **Audio tool**: voices and their sound files side by side, with a waveform, a player, and a one-click conversion to the game's WAV format. Playback uses your system's audio player (`pw-play`, `paplay` or `aplay` on Linux), not the window's own media engine.
- **Script window**: a basic editor for the step, cab and render scripts, with Luau colouring.
- **Trucks too**: the game's road drive (steered front axle, geared rear), passenger seats, winch, deck, tow rings, cab belts and the driver's steering-wheel hands are all supported and checked, with the developers' pickup truck as one of the test cases.
- **Undo and redo** (Edit menu, Ctrl+Z), with how many steps to keep set in Settings.
- **Checks as you go** against the game's documented rules, with the same refusal reasons the game gives.
- **Physics tab**: works the machine's physics out from the item alone, no game needed: mass and centre of mass, each wheel's load, sag and spring travel, axle and track loads, tip and slide angles, pull per gear, brakes and top speed, with plan and side views and flags for numbers out of the usual range. **Test drives** run it on flat test ground (settle, launch, brake, turn, climb, tilt) and chart the run, with a cursor to scrub through it. A **Setup** panel beside the views tries changes without touching the item: a payload in the bed or body (by tonnes, or half, full or heaped by volume) with its road axle-group limits, the studio's pose (bed tipped, boom out), and sliders for the key values (masses, springs, tyres, axles, drive) whose figures follow as you drag; **Apply** writes them in as one undo step. Changes are judged against the item as it is or a pinned snapshot, and the last test drive stays faint behind the next one. **Ratings** take the real machine's figures from its maker's sheet (tare and its front share, GVM or ATM, GCM, axle ratings), kept in the project: they fit the masses to the tare, load it to GVM, size the one shared spring set for GVM, and check the axle loads, GCM's start grade and brakes. A payload sags the springs as the game's do, rated on the empty machine at rest. A **spec sheet** (a PDF link or file, or one dropped on the window) fills them in: a Volvo model-range sheet is read by its tables (weights for each wheelbase, plated and design ratings, the turning circle, tyres and engines), any other by the labels it knows. It picks the wheelbase nearest the item's, adds the item's bed to the sheet's bare chassis weight, and puts the steer lock for the sheet's turning circle, the engine's torque and the rim radius into Tune, with the item's axles checked against the sheet.
- **Exports a complete mod folder** (`mod.toml`, the item file, the `.mesh`, sounds, scripts). The mesh is packed by this program's own writer, which checks it against the game's limits, so **nothing else has to be installed**. If you happen to have the developers' tools (`mod_build.py` and friends), the program can use them instead, and can make the optional walk surface and far copy with them.

## Get started

**AI coding agents** can use the checker and the schema through [`dt-studio mcp`](docs/agents-and-mcp.md).

**New to it? Read the [step-by-step guide](docs/how-to-use.md)**: it takes one `.blend` all the way to an exported mod, with screenshots. **[Format 2 by example](docs/format2-by-example.md)** says what each part of a mod does and which of the developers' released examples shows it.

### Run it

| Platform | How |
|---|---|
| **Linux** | Download `dt-studio-linux-x86_64.AppImage` from the [releases](https://github.com/NightPotato/Dirt-Town-Modding-Tools/releases), `chmod +x` it and run it (or run the plain `dt-studio-linux-x86_64`). It needs a normal desktop: X11 or Wayland and OpenGL. |
| **Windows** | Run `dt-studio-windows-x86_64.exe`. Nothing else has to be installed. |
| **From source** | `cargo run --release` (a Rust toolchain; on Linux also libxkbcommon, wayland, X11, OpenGL and libudev development packages, or `nix develop` provides them). |
| **Command line** | The window-less builds (`dt-studio-cli-*`, or `cargo build --no-default-features`): `dt-studio check`, `dt-studio export` and `dt-studio mcp`, for scripts and AI agents. |

### What you need

- **Blender 3.6 or newer**, to open a `.blend` (not needed to edit a mod that is already built). It is found on `PATH` and in the usual install folders; set it under **Settings** if it is not.
- **Nothing else is required.** *Optional:* the developers' tools folder (`mod_build.py`, `mod_walk.py`, `mod_coarse.py` from their mod zip) if you have it: set it under **Settings**, and the Export tab offers to use it for packing and to make the walk surface and far copy.
- **`uv`, a C/C++ compiler and `make`**, only for the two optional extras (walk surface and far copy). `nix develop` provides them.

### Command line

```
dt-studio [file]                open the desktop editor (a .blend, .dtproj, .zip or mod folder)
dt-studio model.blend           open it with a file
dt-studio check <mod folder>    check a mod (every item in it) against the game's rules; exit code 1 on errors
dt-studio export p.dtproj out   write the mod folder without the editor
dt-studio physics <mod folder> [--item ID] [--test settle|launch|brake|turn|climb|tilt|all]
                  [--payload T|half|full|heaped] [--density T/M3] [--set /path/key=N]...
                  [--limits general|before2026|higher] [--tyres duals|singles|wide]
                  [--tare KG] [--tare-front KG] [--gvm KG] [--gcm KG] [--front-axle KG] [--rear-axle KG]
                  [--fit mass,springs] [--payload gvm]          (masses in kg, or tonnes as 28t)
                  [--sheet PDF|URL [--wheelbase MM] [--plated] [--engine CODE] [--add-bodies a,b|none]]
                                the Physics tab's figures (and test drives) as Markdown
dt-studio sheet <PDF|URL> [--lines]   what a maker's spec sheet gives (--lines: its text as read)
dt-studio blender               show which Blender will be used
```

## Status

**Checked here:** the checker passes the developers' example mods and 34 tests that break an example in one way and expect the matching error; the writer round-trips real items; a `.blend` goes through auto-setup, packing (the built-in writer and, when present, the developers' packer, which give identical meshes for the test model) and the checker, run by hand with a real Blender (there is no scripted end-to-end test of that yet); the window's tests draw every table of the schema without a window and check the editing logic (outliner, pose, shapes, audio, controls); the update flow is tested against a local stand-in for GitHub.

**Not checked:** nothing has been run in Dirt Town itself (the game cannot be started from the development machine), and the Windows build has been cross-compiled but not run on Windows. Treat the first export of any machine as a first draft.

The game reads mod **format 2**. A **format 1** mod can be opened too: it is converted to format 2 as it is read, and a report lists what was converted, what was added so the machine still works, what changed meaning, and what cannot be converted (mounts, buckets, intakes, a script's sounds ...). See the guide, section 3.

## Updates

A moment after it starts, the program asks this project's [GitHub releases](https://github.com/NightPotato/Dirt-Town-Modding-Tools/releases) for the latest version. If it is newer than the one you run, a dialog shows the release notes and offers **Update now**, **Later** or **Skip this version**. *Update now* downloads the program, checks it against the release's **SHA-256 checksum**, puts it in place of the running one and asks you to restart. **File → Check for updates…** asks on demand, and **Settings → Updates** turns the start-up check off. It needs `curl`, which Windows 10 and 11 and most Linux systems already have.

A release is only installed from inside the program when it carries the right download **and** a checksum for it. To publish one:

- Releases are built and uploaded by hand (there is no CI): raise `version` in `Cargo.toml`, run `scripts/release.sh` (the Windows program and the Linux and Windows command-line programs, with `SHA256SUMS`, built with Nix), build the Linux desktop program with `cargo build --release` on a machine with an older, common glibc (and `scripts/make-appimage.sh` for the AppImage), then `gh release create vX.Y.Z <files> SHA256SUMS`. Put the Linux files in the same `SHA256SUMS` (`sha256sum dt-studio-* > SHA256SUMS`).
- The file names are fixed: `dt-studio-linux-x86_64`, `dt-studio-linux-x86_64.AppImage`, `dt-studio-windows-x86_64.exe` (the desktop programs), `dt-studio-cli-windows-x86_64.exe`, `dt-studio-cli-linux-x86_64` (window-less) and `SHA256SUMS`.
- A download is installed only after it matches its checksum (an uploaded file's own digest, a `<name>.sha256` file or `SHA256SUMS`).

Without a matching download or a checksum the release is still announced, with a link to its page, but it is not installed for you. A Rust test (`update::flow_tests`) runs the whole flow against a local stand-in for GitHub.

## Files

- **`.dtproj`**: your project (JSON). It keeps every item, your bodies, bindings, script edits and the graph layout. It is not the mod: use Export to write the folder the game loads.
- **An exported mod**: `mod.toml`, one `<id>.toml` per item, the `.mesh`, sounds, scripts and (if you add one) a picture. The program never writes into the game's folders; copy the folder across yourself.
- **Settings** live in `~/.config/dirt-town-studio/` on Linux and `%APPDATA%\dirt-town-studio\` on Windows.

## Build from source

```
cargo build --release              # a Rust toolchain; the Blender scripts are embedded
nix develop                        # a shell with cargo, the window libraries, Blender, uv and the compilers
nix build .#windows-native         # the Windows desktop program (cross-built)
nix build .#windows-cli .#linux-static-cli
cargo test --release               # the checker, writer, updater (against a local stand-in for GitHub, needs curl) and window tests
scripts/shots.sh <examples_f2 folder>   # remakes docs/images from the developers' examples (a virtual display)
scripts/release.sh                # a local Windows + static Linux CLI build with checksums (the Linux desktop program and the AppImage are built by hand: see Updates)
node scripts/audit_clean.js <reference.md> <paths>   # no copied sentences from the reference, no paths from the author's machine, in files and in built programs
```

Layout: `src/` (`native/` is the window, the rest is the API, the checker, the TOML writer, the `.mesh` reader, project logic, auto-setup), `blender/` (the scripts run inside headless Blender: scan, export, pack), `schema.json` (every table, key and range of the format), `docs/` (the guide).

## Branches

`main` is the egui program. The earlier Tauri (webview) program is kept as the branch `legacy-tauri` and the tags `v0.2.1` and `option-a-tauri`, for reference only: it is not developed or built any more.

## Licence

All rights reserved. See [LICENSE](LICENSE). Third-party libraries keep their own licences, and Dirt Town and its developers' published material belong to their owners.
