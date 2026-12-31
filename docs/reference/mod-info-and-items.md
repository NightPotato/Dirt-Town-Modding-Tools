# Mod Info and items

The **Mod Info** tab (right panel) holds everything about the mod itself and about the item you are editing.

![The Mod Info tab](../images/focus/mod-info.png)

## Mod

**Mod id**, **Mod name**, **Author**, **Version** and **Needs game build**. These belong to the whole mod and are shared by all its items. They are written to `mod.toml`.

Ids are 1 to 32 of `a-z 0-9 _`, starting with a letter. A tail of `_` and digits (such as `_2`) is refused.

**Needs game build** (`needs_build`) is the oldest game build that can read the mod. Leave it empty: the game writes it when you publish a preview to the Workshop, and an older game then lists the mod as inactive. The stable build refuses the key.

## Needed mods

**Needs these mods** lists the mods this one cannot do without (`[[requires]]` in `mod.toml`, up to 16): each one's **id** and the lowest **version** that will do. The game refuses your mod while one is missing, switched off or older. To publish, each must be on the Workshop ([Mods that need other mods](../playing-and-sharing.md#mods-that-need-other-mods)).

## Game build

**stable** or **staging**, for the whole mod: every item follows. The Checks are made for that build. See [Game builds](game-builds.md).

## Items

The arrows beside an item move it up or down. The order is the one `mod.toml` lists, and the **first** item is the one pictured on the Workshop.

One mod can hold several machines, such as an excavator with its bucket and its rock claw. *Items (N)* lists them. Click an item to edit it. Export writes every item and one `mod.toml` that lists them.

**+ Add item** offers:

| Entry | Makes |
|---|---|
| **From the selected parts…** | A new item from the same model with only the selected parts, as one body with a box fitted to them. For a `.blend`, tick *leave these parts out of the current item* to move them out of this one. For a built mod the parts stay in the current item too (the mesh is packed), and the new item draws the selected ones. **Start with** can be *the one body*, *a flap on a hinge*, or *two jaws on hinges (a claw)*: the flap and the jaws come with their joints, controls and rams, and the jaws' hinges turn in opposite directions as a claw's `[catch]` needs. |
| **Attachment from the selected parts…** | The same, as an attachment (with `[hooks]`) |
| **Blank item** | An empty item |
| **From a Blender file…** | An item made from another `.blend`, through auto-setup |
| **From a built mod (.zip or folder)…** | Every item of another built mod |

The Outliner's right-click menu on parts has **New item from these parts…** too.

**✕** (*Remove this item*) removes an item after asking. Its model and settings are dropped from the project; the files on disk are not touched.

Every item needs its own id: the checker refuses two items with the same id.

## This item

- **Item name**: shown at the station.
- **Item id**: its files are named after it.
- **Model**: the `[model]` table: the mesh file name, the paint colours, the rig, walk and far-copy files, `axes` and `offset`.

## Model source

For a `.blend` project:

| Field | Meaning |
|---|---|
| **Front faces** | The Blender axis the machine's front points along: `NEG_Y` (Blender's front view, the default), `POS_Y`, `NEG_X` or `POS_X`. The game wants the front along +z. Auto-setup guesses from the tracks or tyres and says so. |
| **Scale** | Scales the whole model |
| **Shift (x, y, z)** | Slides the model. The program places it with its origin on the ground at its centre, the frame working mods use; shift corrects a model that is not built that way. |
| **Re-read .blend** | Reads the file again after you saved it in Blender. Bodies and settings stay, and parts keep their bodies by name. |
| **Auto-setup…** | Rebuilds the item from the model with a template you pick. It replaces the current parts and item, so do it before you start editing. See [Auto-setup](auto-setup.md). |

Under them are the notes of what auto-setup did and what it guessed.

For a built mod (*Mod folder (mesh)*), the mesh is kept as it is: you edit the item's numbers, colours, boxes and points. Mesh sizes are on the Stats tab.

## Moved ram pins

*Moved ram pins (N)* lists the rig pins you dragged in the view, each with **reset** to put it back where the model has it. See [Moving a ram's pins](joints-rams-pose.md#moving-a-rams-pins).

## Scripts and Tuning

The item's `[scripts]` table, and the **Tuning** figures (`[tune]`). See [Scripts](scripts.md#tuning-figures).

## Conversion report

When the item was converted, a note says so (*This item was converted from mod format 1*, or *This item's [drawbar] was converted to a [tow_eye]*), and **Conversion report…** opens the report again. **Copy the report** copies it as text. See [Format 1 mods](opening-and-projects.md#format-1-mods).

## Common issues

| Symptom | Likely cause | Fix |
|---|---|---|
| *two items are called '…'* | Item ids are unique in a mod. | Give each item its own **Item id**. |
| The check says a name is not an id | Ids are 1 to 32 of `a-z 0-9 _`, starting with a letter; a tail of `_` and digits (`_2`) is refused. | Rename (`loader_b`, not `loader_2`). |
| **Auto-setup…** wiped my work | It replaces the parts and the item. | `Ctrl+Z`. Run auto-setup before you start editing. |
| Changes in Blender do not show | The `.blend` is read when opened. | Save in Blender, then **Re-read .blend**. Bodies and settings stay; parts keep their bodies by name. |
| A renamed Blender object lost its body | Parts are matched by name on re-read. | Bind it again (drag it onto the body). |
| *needs_build* is refused | The stable build does not read it. | Leave **Needs game build** empty: the game writes it when you publish. |
| **Remove this item** removed the wrong one | The click was on another row. | `Ctrl+Z`. Files on disk are never touched. |
