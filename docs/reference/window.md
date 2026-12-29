# Window and menus

The Mod Suite is one window whose panels you can arrange: drag any panel by its tab to stack it with others, split a space, or float it in a window of its own ([Docking](#docking-arrange-the-panels-your-way)). The layout is kept between runs. Below is the layout it starts with.

![The window with the flatbed truck open](../images/02-opened.png)

## Layout

| Area | Where | Contents |
|---|---|---|
| **Header** | top | The menus (File, Edit, Tools), quick icons, the project's name and a dot when it has unsaved changes, and the window buttons (minimise, maximise, close). The window draws its own title bar: drag the header to move the window, double-click it to maximise, drag any edge to resize. |
| **Project tabs** | under the header | One tab for each open project. Click to switch. **File → Close this project** closes the current one (it asks first when there are unsaved changes). The camera buttons and the **View** menu are in the bar at the top of the View pane (see [3D viewport](viewport.md)). |
| **Left** | left | The **[Outliner](outliner.md)** on top (with a *Filter…* box), and below it three tabs: **Checks** (the checker's findings), **Pose** (the joint sliders) and **Stats** (sizes against the game's limits). See [Checks, stats and the console](checks-and-stats.md) and [Joints, rams and the pose preview](joints-rams-pose.md). |
| **Right** | right | Three tabs: **Properties** (whatever is selected), **Mod Info** ([Mod Info and items](mod-info-and-items.md)) and **Export** ([Export](export.md)). |
| **Bottom** | under the view | Eight tabs: **Signals** ([graph](signal-graph.md)), **Audio** ([audio](audio.md)), **Paint** ([paint](paint.md)), **Joints**, **Drive**, **Controls**, **Extras** and **Rig** ([rig file](rig.md)). Joints, Drive, Controls and Extras hold the item's tables as forms. |
| **Status bar** | bottom | The last message (an open, a save, an error). With nothing to say it shows the error and warning count, in red when there are errors in a saved project. |

### Docking: arrange the panels your way

Every panel is a **pane** with a tab: the View, the Outliner, Checks, Pose, Stats, Properties, Mod Info, Export, the eight machine panels (Signals to Rig), and the editors (Scripts, Templates, Key bindings, Driver rigging, Interaction points, Console). The **Panels** menu lists them all by section. Drag a pane by its tab:

| Drop it | Result |
|---|---|
| on another pane's tab bar | it joins that pane's tabs |
| on an edge of another pane (the drop markers show where) | that pane is split, and it takes the new half |
| away from any pane | it floats in a window of its own inside the editor; drag that window's tab back onto a pane to dock it again |
| outside the editor's window | it opens as a separate window (a hint says so while you drag), which you can move to another screen. Close that window to put the pane back in the dock. Right-click a tab → **Open in its own window** does the same without dragging. |

- Drag the line between two panes to resize them.
- The **×** on a tab closes the pane (the View cannot be closed). The **Panels** menu brings any of them back: a dropdown for each section with a tick for every panel and **Open all** (the same dropdowns are in **View → Panels**). A pane comes back beside the panes it started with, or floating when none of them is open.
- **Layout → Restore default layout** (or **View → Reset layout**) puts every pane back where it starts.
- Jumping to a pane (clicking a finding in Checks, **Open the Rig tab**, adding an item) brings it to the front, opening it if it was closed.
- The editors (Scripts, Templates, Key bindings, Driver rigging, Interaction points, Console) open as a floating pane the first time; dock them like any pane.
- Floating panes (dropped inside the editor, or **Eject** on a tab's right-click menu) stay inside the editor's window. For another screen, drop the tab outside the window or use **Open in its own window**. The panes in windows of their own reopen that way after a restart (kept in `view_window.json`), are ticked "(own window)" in the **Panels** menu (untick to close one), and **Layout → Restore default layout** brings them all back into the dock. Dragging the View's tab out is the same as **Panels → View in its own window**. On a Wayland desktop (COSMIC, GNOME) the desktop decides where a new window opens; drag it to the other screen by its title bar.

The arrangement is saved to `dock.json` next to the settings file when it changes (once a drag ends) and comes back at the next start.

### Layout presets

The **Layout** menu in the header keeps arrangements under a name:

| Entry | Does |
|---|---|
| **Restore default layout** | Every pane back where it starts |
| **Save layout as…** | Keeps the current arrangement under a name (letters, digits, spaces, `-` and `_`). Saving under an existing name replaces it; the dialog lists the saved ones to click. `Enter` saves. |
| **Built in** | *Default*; *Big view* (the View with Properties, Mod Info and Export beside it); *Scripting* (the Scripts pane beside the view, the Console, Properties and Mod Info under it, the Outliner, Checks and Stats on the left); *Rigging* (the Rig, Joints and Properties panes beside the view, Signals and Drive under it, the Outliner, Pose and Checks on the left) |
| **Saved** | Your layouts: click one to use it |
| **Delete a layout** | Removes a saved layout |

Saved layouts are files in a `layouts` folder next to the settings file (`~/.config/dirt-town-studio/layouts/` on Linux, `%APPDATA%\dirt-town-studio\layouts\` on Windows), one `.json` each, so they can be copied to another computer.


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

### Panels

**View in its own window** (the first row) opens the 3D view as a window of its own, which you can move to a second screen. The main window keeps a placeholder with **Bring the View back**; closing the View's window brings it back too. Whether the View is out, and where its window was, is remembered between runs (in `view_window.json` beside the settings), so it opens on the same screen again. On a Wayland desktop (COSMIC, GNOME) the program cannot place a window itself: the View's window opens where the desktop puts it, and you drag it by its title bar to the other screen. The editor's shortcuts (Ctrl+Z, Ctrl+Y, Ctrl+S, Ctrl+O, and W, E, R and Delete for a selected shape) work while the View's window has the keyboard. If its window was saved on a screen that is no longer there, **Layout → Restore default layout** brings the View back into the main window and forgets the window's place.

Every panel, by section. Each section is a dropdown with a tick for each panel (tick to open it where it was, or floating; untick to close it) and **Open all**.

| Section | Panels |
|---|---|
| **Outliner and checks** | Outliner, Checks, Pose, Stats |
| **Properties** | Properties, Mod Info, Export |
| **Machine** | Signals, Audio, Paint, Joints, Drive, Controls, Extras, Rig |
| **Editors** | Scripts ([Scripts](scripts.md)), Templates ([Templates](scripts.md#templates)), Key bindings ([Controls window](controls.md)), Driver rigging ([Driver rigging](driver-rigging.md)), Interaction points ([Seatless machines](drive-and-towing.md#seatless-machines)), Console ([Console](checks-and-stats.md#console)) |

The View is always open, so it is not listed.

### View

![The View menu](../images/focus/view-menu.png)

The **View** menu sits at the right of the view's tab bar. It stays open while you tick switches.

- **Show parts left out of the model** (a `.blend` project only): draws the objects you left out, so you can pick them and put them back.
- **Frame all** (`F`): fits the machine in the view.
- **Show all parts** (`Alt+H`): brings back parts you hid with `H` or from the Outliner.
- **Panels**: a tick for every pane, to close it or bring it back, and **Reset layout**, which puts every pane back where it starts ([Docking](#docking-arrange-the-panels-your-way)).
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
| A panel has disappeared | Its tab was closed (×), or it is floating behind another window. | **View → Panels**: tick it again; or **View → Reset layout**. |
| A floating pane is in the way | It floats above the others. | Drag its tab onto a pane's tab bar or edge to dock it. |
| Shortcuts do nothing | The cursor is in a text box (Undo then undoes typing), or Simulate is on. | Click the view first; turn Simulate off. |
| Menus are greyed out | A long job (open, export) is running. | Wait for it; the status bar shows progress. |
| Quit lost my changes | Quit does not ask about unsaved changes. | Save first (`Ctrl+S`). |
| The window will not move to another screen (Linux, Wayland) | An older version asked the desktop to move the window too late in the drag. | Drag the program's title bar again (the move is asked for on the press now), or turn on **Settings → Use the desktop's title bar** and drag the desktop's. |
