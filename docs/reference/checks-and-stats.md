# Checks, stats and the console

## Checks

The checker applies the rules of the developers' mod README (mod format 2) to the item as you edit it, and gives the same refusal reasons the game gives. It runs after every edit.

The **Checks** tab (left panel, under the Outliner) lists the findings:

- a red dot is an **error**: the game would refuse the mod,
- a yellow dot is a **warning**: the game accepts it, but something is likely wrong (a script calls a name the game does not have, a tuning figure is not declared ...).

Each finding reads `[where] message`, where *where* names the table and row (`ram[2]`, `model`, `scripts` ...). **Click a finding** to open the tab that holds that table. With no findings it says **All checks pass**.

The status bar shows the error and warning count. The Export tab shows the same verdict ([Export](export.md#the-verdict)).

### What it checks

- Every key's type, range and allowed values, from `schema.json` ([Table reference](tables.md)).
- Ids: 1 to 32 of `a-z 0-9 _`, starting with a letter, not ending in `_` or a digit.
- References: a key that names a body, joint, ram, engine, axle or other row must name one that exists; a signal `unit.output` must name a real unit and one of its outputs.
- The rules between tables: a ram needs a pump, a pump an engine; a road drive's axles come first and in order, its engine has no power or governor; a coupler is not beside a bracket or hitch; a claw's jaw hinges and closing agree; the running gear and the older wheel rows are not mixed; a hand or foot names a mark the model has ...
- Rows that only one game build reads ([Game builds](game-builds.md)).
- The model: the mesh against the game's limits, the parts the item names, the rig file's layout (belts, cylinders).
- The control bindings' grammar.
- The voices' WAV files ([Audio](audio.md#the-games-limits)).
- Scripts: calls the game does not have, tuning figures that are not declared ([Scripts](scripts.md#call-checking)).
- The mod as a whole: item ids are unique, and every sound file can be found.

The checker passes the developers' example mods. A pass is no guarantee: the game has rules the README does not state, and it reports one problem per launch.

`dt-studio check <mod folder>` runs the same checks from the command line ([Command line](command-line.md#dt-studio-check)).

## Stats

![The Stats tab of the crawler dozer](../images/focus/stats-tab.png)

The **Stats** tab (left panel) shows how big the mod is against the game's limits. A row with a limit has a bar that turns yellow past 80% and red past 100%.

| Group | Rows |
|---|---|
| **Model** | For a built mod (from its `.mesh`): mesh file (16 MB), parts (1024), primitives (2048), triangles, vertices, paint areas (32). For a `.blend` project, which has no packed mesh yet: model parts and paint areas (32). |
| **Machine** | Bodies, collision shapes, most shapes on one body (the bar is measured against 32 in 0.4.0; the game allows 64), total mass, heaviest body, joints, rams, pumps, engines, seats, controls, track pairs, axles |
| **Sound** | Sound files, sound size (16 MB) |
| **Checks** | Errors, warnings |

A `.blend` project's mesh size is checked when it is packed on export: the export log shows it.

## Console

![The Console window](../images/focus/console.png)

**Panels → Editors → Console** shows the program's log: what it opened, ran and wrote, and every warning and error.

- Filter by level (**Errors**, **Warnings**, **Info**, **Debug**, **Trace**) and by text.
- **Follow** keeps the newest line in view.
- **Copy** copies what is shown, with your home folder written as `~`, to paste into a bug report.
- **Save** writes what is shown to `dt-studio-log.txt` beside the settings file.
- **Clear** empties it.

The log keeps the last 5000 lines and is also printed to the terminal. A crash is written to it too. The `DT_LOG` environment variable (`trace`, `debug`, `info`, `warn`, `error`) sets how much is kept; the default is `info`.

## Common issues

| Symptom | Likely cause | Fix |
|---|---|---|
| All checks pass but the game refuses the mod | The game has rules the README does not state, and reports one problem per launch. | Read the line the game's Mods page and log name, fix it, export again. |
| A finding does not jump anywhere useful | Its table is in a tab the jump cannot tell (a mod-level finding). | Read its `[where]` and open that table by hand. |
| The Stats tab shows no mesh size for a `.blend` | A `.blend` project has no packed mesh until export. | Export once; the log shows the mesh size. |
| The *Most shapes on one body* bar is red at 33 to 64 | Known issue in 0.4.0: the bar uses the older limit of 32; the game allows 64. | Trust the checker, which uses 64. |
| The console is empty after a crash | The log lives in memory. | The terminal shows the same lines; run from a terminal, or **Save** often while reproducing a bug. `DT_LOG=debug` keeps more. |
