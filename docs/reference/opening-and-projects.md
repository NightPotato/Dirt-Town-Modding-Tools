# Opening files and projects

## What can be opened

| File | Opens as |
|---|---|
| **`.blend`** | A new vehicle. Blender reads every mesh object and material in the background (a big file takes a minute), then [auto-setup](auto-setup.md) builds a starter machine. Needs Blender 3.6 or newer. |
| **`.dtproj`** | A saved project, exactly as you left it |
| **Mod folder** | A built mod (a folder with a `mod.toml`), with its model, rig, scripts and sounds |
| **`.zip`** | A built mod in a zip. It is unpacked to a temporary folder. Paths that would escape the folder are refused, and so is a zip that unpacks to more than 512 MB. |
| **A mod loader's package** | A zip or folder whose own `mod.toml` (name, version, loader) sits on top, with the real mod in a folder below it (`official/<id>/`). The program finds the real mod whether you pick the zip, the outer folder or the inner one. |

Ways to open:

- **File → New vehicle from .blend…**: asks for the game build, then the Blender file.
- **File → Open a built mod (.zip / folder)…**: asks for the game build, then the mod. A format 1 mod is converted for that build.
- **File → Open…** (`Ctrl+O`), the start screen's **Open…**, **File → Open recent**, or the project library.
- Drop the file onto the window.
- Give it on the command line: `dt-studio my_machine.blend`.

The file browser is the program's own, the same on every platform.

![The start screen](../images/01-start.png)

### Several projects at once

When a project is already open, opening another puts it in a new **project tab** above the view (an untouched blank project is replaced instead). Tabs with unsaved changes are marked. **File → Close this project** closes the current one: with unsaved changes it asks first, offering **Close without saving**.

Each tab keeps its own undo history only while it is the current one: switching projects starts the history again.

### A mod with several items

All of a mod's items open together. Switch between them under **Mod Info → Items** ([Mod Info and items](mod-info-and-items.md#items)).

### If opening fails

A failed open shows a dialog with the reason, which stays until you close it. **Panels → Editors → Console** has the details.

## Format 1 mods

A mod written for the old **format 1** is converted to format 2 as it is read. Nothing is saved or exported until you do it. A report opens, and stays available under **Mod Info → Conversion report…**. The converter gives every entry one of four statuses:

| Status | Holds |
|---|---|
| **converted** | Translated one to one: `[[body.box]]` becomes `shape`, `mesh` becomes `part`, `edge` becomes a `cut`, `[camera]` becomes the seat's chase keys; `[[joint]]`, `[[recovery]]`, `[mesh]`, `[paint]`, `[script]` and the controls (a control's `id` is now its name, its `name` its label) |
| **added** | Rows format 2 insists on that format 1 had no table for: an engine for the seat, a pump for any ram, a travel mix for a tracked machine's stick, a press control and its signals for a hitch |
| **changed** | Converted, but format 2 means something a little different: read the note. For example, format 1 bodies bore on the ground as solids; in format 2 only a body marked `hull` does. |
| **dropped** | Mounts, buckets, intakes and outlets, cylinders, links and rockers (format 2 draws them from a rig file with a different layout), sounds a script played, borrowed key bindings (`like`), wheel steering, a ram worked by another machine's lever. Each says why and what to do. |

The report also says whether the checker finds problems with the result.

> **Known issue (0.4.0):** the dialog shows only the *Not converted* (dropped) and *Converted* groups. Entries with the status *added* or *changed* are left out of the dialog. **Copy the report** copies every entry with its status, so use it to see them all.

Of the developers' seven format 1 examples, the skid pallet, skid steer, tip and flat trailers, backhoe and snow blower convert into mods the format 2 checker accepts. Passing the checker is not the same as keeping what the machine was: a trailer's mounts cannot be converted, so the result no longer attaches to anything, and the report says so. The helicopter does not pass and needs rebuilding by hand.

An item written with the older `[drawbar]` table is rewritten as a `[tow_eye]` in the same way ([Drive, wheels and towing](drive-and-towing.md#coupling-towing-and-carrying)).

## The project library and recent list

**File → Project library…** lists everything you opened or saved lately, newest first. Click one to open it. **Remove from the list** (✕) forgets an entry; **Open a file…** opens the file browser. The list keeps 16 entries, plus any pinned ones. **File → Open recent** shows the ten newest that still exist.

## Projects

A **`.dtproj`** is your project, stored as JSON. It keeps every item of the mod, your bodies and part bindings, script edits, moved pins, colours, export options and the graph layout. It is **not** the mod: use Export to write the folder the game loads.

| Do | How |
|---|---|
| Save | **File → Save project** (`Ctrl+S`). With no file yet it asks for one. |
| Save under a new name | **File → Save project as…** (`Ctrl+Shift+S`) |
| Open again | The library, Open recent, or Open… |

A project with one item is written as a plain project. A project with several items is written as `{ "dtprojVersion": 2, "activeItem": …, "items": [ … ] }`.

The header shows a dot while the project has unsaved changes. **Quit does not ask** about unsaved changes, so save first.

## Common issues

| Symptom | Likely cause | Fix |
|---|---|---|
| *Blender was not found* when opening a `.blend` | Blender is not on `PATH` or in the usual folders. | Set its path under Settings. |
| Opening a `.blend` takes a long time | Blender reads every object in the background. | Wait; a big file takes a minute. Hidden objects that you do not need can be deleted in Blender. |
| A `.zip` is refused | Paths that escape the folder, or more than 512 MB unpacked. | Unpack it yourself and open the folder. |
| A loader package opens the wrong `mod.toml` | Rare: the inner mod could not be found. | Open the inner `official/<id>/` folder directly. |
| A format 1 mod's report has fewer entries than expected | Known issue in 0.4.0: the dialog leaves out *added* and *changed* entries. | **Copy the report** has every entry. |
| A converted trailer no longer attaches | Format 2 has no mounts. | Rebuild the coupling with a `[tow_eye]` and the carrier's `[[hitch]]`. |
| Unsaved work was lost | **Quit** and the window's close button do not ask. | Save often (`Ctrl+S`). |
| Undo history vanished | Switching project tabs starts the history again. | Finish an edit before switching. |
