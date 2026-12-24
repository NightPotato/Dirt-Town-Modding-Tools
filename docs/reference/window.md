# Window and menus

The Mod Suite is one window with five areas around the 3D view. Every panel can be hidden, resized and brought back, and the layout is kept between runs.

![The window with the flatbed truck open](../images/02-opened.png)

## Layout

| Area | Where | Contents |
|---|---|---|
| **Header** | top | The menus (File, Edit, Tools), quick icons, the project's name and a dot when it has unsaved changes, and the window buttons (minimise, maximise, close). The window draws its own title bar: drag the header to move the window, double-click it to maximise, drag any edge to resize. |
| **Project tabs** | above the view | One tab for each open project. Click to switch. **File → Close this project** closes the current one (it asks first when there are unsaved changes). The tab bar also holds the camera buttons and the **View** menu (see [3D viewport](viewport.md)). |
| **Left panel** | left | The **[Outliner](outliner.md)** on top (with a *Filter…* box), and below it three tabs: **Checks** (the checker's findings), **Pose** (the joint sliders) and **Stats** (sizes against the game's limits). See [Checks, stats and the console](checks-and-stats.md) and [Joints, rams and the pose preview](joints-rams-pose.md). |
| **Right panel** | right | Three tabs: **Properties** (whatever is selected), **Mod Info** ([Mod Info and items](mod-info-and-items.md)) and **Export** ([Export](export.md)). |
| **Bottom panel** | under the view | Eight tabs: **Signals** ([graph](signal-graph.md)), **Audio** ([audio](audio.md)), **Paint** ([paint](paint.md)), **Joints**, **Drive**, **Controls**, **Extras** and **Rig** ([rig file](rig.md)). Joints, Drive, Controls and Extras hold the item's tables as forms. The arrow at its right folds it away. |
| **Status bar** | bottom | The last message (an open, a save, an error). With nothing to say it shows the error and warning count, in red when there are errors in a saved project. |

### Resizing and the saved layout

Drag the edge between a panel and the view to resize it. The left panel can be 210 px wide at least, and about a quarter of the window at most. The right panel can be 280 px up to half the window. Drag the top edge of the bottom panel to change its height.

The panels that are open, their sizes, and the *Dock tools in the view* switch are written to `layout.json` next to the settings file when they change. The file is written once a drag ends, not during it. **View → Reset layout** puts the default sizes back.

### What the bottom tabs hold

| Tab | Tables |
|---|---|
| **Joints** | bodies, joints, planes, pumps, rams, steers, roll springs, and the ram overview table |
| **Drive** | seat, passenger seats, engine, tracks, wheels, axles, bogies, the three drives, grade hold, hitch, tow eye, winch, deck, bracket, and the running gear and drivetrain on staging |
| **Controls** | controls and travel mixes |
| **Extras** | everything else: lamps, wipers, exhaust, warning lights, tell-tales, cab hangers, screens, light bars, the driver, recovery points and rings, hoses, containers, tailgates, the crusher's rows, coupler and tool pins, catch ... |

A finding in the Checks list opens the tab that holds its table when you click it.

Every form is built from the schema. Labels are readable names in sentence case. Hover a label to see the game's own key (for example *Center of mass* is `center_of_mass`). The unit (`kg`, `m`, `°`, `Hz`) is shown inside the field. A table's keys are sorted into named groups such as "Mass and balance" or "Gearbox". Keys the row does not have yet are in an *add a key* list under the row. Each row of a list table has **Duplicate** and **Remove**. A field that holds JSON (a governor, a spring, a chase camera's focus, a driver's hands, frames, a rig row's points) shows a short summary and **Edit…**, which opens it in the Scripts window's [Data tab](scripts.md#the-data-tab-json-fields). On the stable build, a key or table that only staging reads is not offered.

## Menus

### File

| Entry | Does |
|---|---|
| **Project library…** | A window listing everything you opened or saved lately; click one to open it. Also has *Open a file…*. See [Opening files and projects](opening-and-projects.md#the-project-library-and-recent-list). |
| **New vehicle from .blend…** | Asks for the game build, then a Blender file, then runs [auto-setup](auto-setup.md). |
| **Open a built mod (.zip / folder)…** | Asks for the game build, then a mod: a `.zip`, a folder or a mod loader's package. |
| **Open…** (`Ctrl+O`) | Opens a `.blend`, `.dtproj`, `.zip` or mod folder. |
| **Open recent** | The ten newest entries of the recent list whose files still exist. |
| **Close this project** | Shown when more than one project is open. |
| **Save project** (`Ctrl+S`) | Writes the `.dtproj`. With no file yet it asks for one. |
| **Save project as…** (`Ctrl+Shift+S`) | Writes the project under a new name. |
| **Export mod…** | Picks a folder and writes the mod into it (the same as the Export tab's button). |
| **Check for updates…** | Asks GitHub for a newer release now. See [Settings and updates](settings-and-updates.md). |
| **Settings…** | The settings window. |
| **Quit** | Closes the program at once. It does **not** ask about unsaved changes, so save first. The close button in the header does the same. |

The open, save and export entries are greyed out while a long job (opening, exporting) runs. Those jobs run on their own thread, so the window keeps responding.

### Edit

**Undo** (`Ctrl+Z`) and **Redo** (`Ctrl+Shift+Z` or `Ctrl+Y`). Each edit is a snapshot of the whole project. Edits made within about 0.6 s of each other (one drag, quick typing) count as one step. **Settings → Undo steps** sets how many are kept (50 by default, 0 turns undo off). When the cursor is in a text box, the keys undo the typing in that box instead.

### Tools

![The Tools menu](../images/focus/tools-menu.png)

| Entry | Opens |
|---|---|
| **Scripts…** | The script editor ([Scripts](scripts.md)). |
| **Controls…** | The binding table ([Controls window](controls.md)). |
| **Driver rigging…** | The driver's hands and feet ([Driver rigging](driver-rigging.md)). |
| **Console…** | The program's log ([Checks, stats and the console](checks-and-stats.md#console)). |
| **Dock tools in the view** | A switch. When it is on, these four windows open in the 3D view's place instead of floating over it. |

### View

![The View menu](../images/focus/view-menu.png)

The **View** menu sits at the right of the view's tab bar. It stays open while you tick switches.

- **Outliner and checks**, **Properties**, **Bottom panel**: show or hide each panel.
- **Show parts left out of the model** (a `.blend` project only): draws the objects you left out, so you can pick them and put them back.
- **Frame all** (`F`): fits the machine in the view.
- **Show all parts** (`Alt+H`): brings back parts you hid with `H` or from the Outliner.
- **Reset layout**.
- The drawing switches (collision shapes, joints, rams, wheels, tow points, mass ...), the colour mode, and the tool on the machine. These are described in [3D viewport](viewport.md#the-view-menus-switches).

## Keyboard shortcuts

| Keys | Where | Does |
|---|---|---|
| `Ctrl+O` / `Ctrl+S` / `Ctrl+Shift+S` | anywhere | Open / save / save as |
| `Ctrl+Z` / `Ctrl+Shift+Z` / `Ctrl+Y` | anywhere | Undo / redo / redo |
| `F` | viewport | Frame the whole machine |
| `H` / `Shift+H` / `Alt+H` | viewport | Hide the selection / isolate it / show everything |
| `W` / `E` / `R` | a shape is selected | Move / Size / Rotate handles |
| `Delete` (or `Backspace`) | a shape is selected | Remove the shape |
| `Ctrl+D` | a shape is selected | Duplicate the shape |
| `Esc` | viewport | Cancel a "click the model" pick |
| `↑` / `↓` | Outliner, pointer over it | Select the row above or below |
| `Delete` | Signals graph | Delete the selected unit |
| `Space` | Signals graph, empty canvas | The add-a-unit list at the pointer |
| `Ctrl+F` | Scripts window | Go to the Find box. `Enter` finds the next match, `Shift+Enter` the one before |
| `Tab` / `Enter` / `↑` / `↓` / `Esc` | Scripts window, completion list | Accept / accept / move / move / close |
| `Esc` | Controls window prompt | Cancel the binding prompt |

While **Simulate** is on, the keys bound to the machine's controls drive the machine. They no longer reach the shortcuts above (for example `F` or `H` when they are bound to a control).

## Opening files by dropping them

Drop a `.blend`, `.dtproj`, `.zip` or mod folder onto the window to open it. A second project opens beside the first, as a new tab above the view.

## Common issues

| Symptom | Likely cause | Fix |
|---|---|---|
| A panel has disappeared | It was hidden from the View menu, or dragged to nothing. | View → tick it again, or **Reset layout**. |
| A tool window opens inside the view | **Tools → Dock tools in the view** is on. | Untick it. |
| Shortcuts do nothing | The cursor is in a text box (Undo then undoes typing), or Simulate is on. | Click the view first; turn Simulate off. |
| Menus are greyed out | A long job (open, export) is running. | Wait for it; the status bar shows progress. |
| Quit lost my changes | Quit does not ask about unsaved changes. | Save first (`Ctrl+S`). |
