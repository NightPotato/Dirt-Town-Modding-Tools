# Dirt Town Mod Suite: feature reference

One page for each part of the program, describing what every button, menu, switch and key does. If you are new to the Mod Suite, start with the **[step-by-step guide](../how-to-use.md)**: it takes one model from `.blend` to an exported mod. Use these pages when you need the details of one feature.

The pages cover version **0.5.0** with both game builds: **stable** (`8bc760ee0dcf`) and **staging** (`d92831bb5c11`). A feature that only works on staging says so. See [Game builds](game-builds.md).

> Nothing in these pages has been tried in Dirt Town itself: the game cannot run on the development machine. Where these pages say the program "checks" something, it means the program applies the rule from the developers' mod README. What a machine *does* in the game is only known once you load it.

## The window

| Page | What it covers |
|---|---|
| [Window and menus](window.md) | The layout, the File / Edit / Tools / View menus, panels, project tabs, the status bar, floating and docked tool windows |
| [Opening files and projects](opening-and-projects.md) | `.blend`, `.dtproj`, `.zip`, mod folders, mod loader packages, format 1 conversion, the project library, saving |
| [Game builds](game-builds.md) | Stable and staging: what differs, how the editor holds you to the build you picked |
| [Auto-setup](auto-setup.md) | The starter machines built from a `.blend`: each template, how it is chosen, what it guesses |

## Editing the machine

| Page | What it covers |
|---|---|
| [3D viewport](viewport.md) | Camera, selection, the View menu's switches, handles and gizmos, picking points on the model, hiding parts, a tool on the machine |
| [Outliner](outliner.md) | The tree of bodies, parts and units; right-click menus; drag and drop; filter and keys |
| [Bodies, parts and collision shapes](bodies-and-shapes.md) | Binding parts to bodies, making and deleting bodies, editing and fitting boxes, snapping, mass and balance |
| [Joints, rams and the pose preview](joints-rams-pose.md) | Joint tools, axes and limits, the ram overview, the Pose tab, Simulate, planes, hoses, ram pins |
| [Drive, wheels and towing](drive-and-towing.md) | The Drive tab: tracks, wheel drive, road drive, running gear and drivetrain, hitch, tow eye, winch, deck, attachments and tools |
| [Signal graph](signal-graph.md) | Units and signals as a graph you can edit |
| [Controls window](controls.md) | Binding keys, mouse, gamepad and joystick inputs to each control |
| [Driver rigging](driver-rigging.md) | The driver figure's hands and feet on the model's marks |
| [Paint](paint.md) | Material slots, paint areas and colours |
| [Audio](audio.md) | Voices, sound files, the waveform and player, converting to the game's WAV format |
| [Scripts](scripts.md) | The Luau script editor, completion, templates, the template repository, tuning figures, call checking, the Data tab for JSON fields |
| [Rig panel](rig.md) | The rig file and its every table: the outline and form, frames and hubs by name, row checks, cylinders, belt loops (worked out from their rollers), suggested rows for a rig from nothing |
| [Mod Info and items](mod-info-and-items.md) | The mod's details, the game build, items, model source, moved ram pins, the conversion report |

## Checking and exporting

| Page | What it covers |
|---|---|
| [Checks, stats and the console](checks-and-stats.md) | The checker's findings, the Stats tab's limits, the Console window |
| [Export](export.md) | The mesh packers, the walk surface and far copy, what is written |
| [Settings and updates](settings-and-updates.md) | Every setting, where it is stored, the updater |
| [Command line, MCP and the template server](command-line.md) | `dt-studio check`, `export`, `far`, `walk`, `blender`, `mcp`, `repo` |
| [Table reference](tables.md) | Every table and key of mod format 2 the program knows (generated from `schema.json`) |
| [Game rules and limits](game-rules.md) | The game's own rules: file sizes, ids, `mod.toml` and `[[requires]]`, signal order, script budgets, model and sound rules, refusal messages, what the format cannot do yet |
| [Playing and sharing](../playing-and-sharing.md) | The mods folder, Workshop, multiplayer, saves, publishing and previews |
| [The official examples](../examples.md) | The ten example mods and what each one teaches |

## See also

- [Format 2 by example](../format2-by-example.md): what each part of a mod does, and which of the developers' examples shows it.
- [Using the Mod Suite from AI coding agents](../agents-and-mcp.md).
