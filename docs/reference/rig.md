# Rig tab (the rig file)

An item's **rig file** (named by `[model] rig`) draws what moves on its own over the model:

- hydraulic rams stretched between their pins (the red and green dots with the white rod in the view),
- whole parts placed by the machine: a bed, road wheels, rigid axles, walking beams, driveshafts,
- an excavator's bucket rocker and link, a wheel loader's TP linkage, chains,
- belt shoes and the wheels they turn,
- skinned hoses.

Every name in it is a **part of the model**, and many rows point at numbered things the item hands the rig: its **frames** (`[model] frames`) and its **wheel hubs**.

The rig only draws. The item's `[[ram]]`, `[[joint]]` and other rows are what move the machine. A drawn ram follows whatever its joint does.

The **Rig** tab of the bottom panel makes and edits the rig file, for a `.blend` project as for a built mod.

## Where the rig lives

The project keeps its **own copy** of the rig file:

| Project | Starts from |
|---|---|
| A built mod with a rig file | The mod's rig file. Nothing is copied until you edit something; the first edit makes the project's own copy. |
| A built mod without one, or a `.blend` project | An empty rig. Add rows and export writes one. |

The line at the top of the tab says which applies: *The mod's rig file …*, *Your rig: export writes it as …*, or *No rig file yet …*.

- Your copy is **drawn at once**. A drawn ram you add stretches with the Pose sliders straight away.
- **Use the mod's rig file again** drops your copy (a built mod only). `Ctrl+Z` brings it back.
- **Remove the rig file** empties the rig. Export then leaves the file out, and `[model]` no longer names it.
- On **export**, your copy is written as the item's rig file. When the item names none, export writes `<item id>_rig.toml` and names it in `[model] rig`. Parts you bound to bodies by hand go in as `[[posed]]` rows as before.

Tables the tab does not edit (a crusher's belt loops, `[loop.<name>]` and its `_segment`, `_support` and `_pulley` rows) are kept as they are and listed at the top.

## Frames and hubs

**Frames and hubs the item hands its rig** (fold it open) lists them by number:

- **Frames**: the item's `[model] frames`, each with the body it rides. Edit them under **Mod Info → This item → Model → Frames** (a JSON field: **Edit…**).
- **Hubs**: the item's wheels in the order the rig counts them: each track pair's stations first, then each body's axles, the right wheel before the left. On the running gear's rows (`[[wheel]]`), the hubs are the `[[wheel]]` rows in their order.

A row that names a frame or hub the item does not hand is a finding in the Checks list.

## A `.blend` project: parts with pins

A rig names **model parts**, and each part has one origin, which is its pin. In a `.blend` project, auto-setup merges objects into a few parts (hull, arm, bucket …), so a ram's barrel has no pin of its own until you give it one:

1. In Blender, put the object's **origin on its pin centre** (*Object → Set Origin*), then save.
2. In the editor, **Mod Info → Re-read .blend**.
3. Select the objects in the view, then press **Make the N selected objects parts**. Each becomes a model part named after the object, at its origin, hanging from the part it was in, so it rides the same body as before.

Picking an object in a drawn ram's row does step 3 for you.

## Drawn rams

The **Drawn rams** section edits the `[[pinned_ram]]` rows. Each row draws one ram: the **barrel** part sits at its own origin looking at the rod's, and the **rod** part sits at its own origin looking back. As the joint moves, the two slide along each other.

![The drawn rams of the crawler excavator](../images/focus/rig-drawn-rams.png)

| Control | Does |
|---|---|
| **+ From the 2 selected parts** | Select the barrel and the rod in the view (`Ctrl+click`), then press it. The barrel is told by its name (*barrel*, *cylinder*, *tube*, *base*); otherwise the first picked is the barrel. The new row rolls *across x*. |
| **+ Add drawn ram** | An empty row to fill in |
| **Barrel**, **Rod** | Pick from the list, or **← selected** takes the part selected in the view |
| **Rolls** | How the ram turns about its own line as it swings. **across x / y / z**: about that axis of the barrel's parent, so a boom ram that swings past upright keeps its roll (most rams: across x). **along x / y / z**: that axis is the ram's up (a claw's jaw rams). **a frame's up axis**: a **Frame** number and its **Up** axis. |
| **Sleeve** | Optional: a part drawn half way between the pins (a gaiter) |
| **Rod on** | Optional: the part the rod's pin rides, when the model hangs the rod from a different part than the one it works |
| **Show** | Selects the row's two parts in the view |
| **Remove** | Removes the row |

A row's problems are shown under it in red, and also in the Checks list:

- a missing barrel or rod,
- a part the model lacks,
- the barrel and rod being the same part,
- *frame* used beside *across* or *along*,
- no roll mode at all,
- more than 64 rows.

The Joints tab's *Hydraulics* heading shows how many drawn rams there are, with **Open the Rig tab**.

## The other rig tables

Below the drawn rams, every other rig table is a form like the item's, grouped:

| Group | Tables |
|---|---|
| **Rams and cylinders** | `[[cylinder]]` (barrel and shaft stretched between a base and an end part), `[[telescope]]` (a telescopic ram's stages between two frames) |
| **Parts placed by the machine** | `[[posed]]` (a whole part in a frame, such as a dump bed), `[[road_wheel]]` (a wheel part at a hub, or one part between two hubs with `wheels = [a, b]`: a roller's drum over its two halves), `[[rigid_axle]]` (between two hubs), `[[beam]]` (a walking beam turned by one of the item's angles), `[[driveshaft]]` |
| **Linkages and chains** | `[[rocker_link]]` (an excavator's bucket rocker and link), `[[tp_linkage]]` (a wheel loader's bellcrank and dog-bone), `[[chain]]` |
| **Belt tracks** | `[path]` (the loop, side view), `[[track]]` (the shoes), `[[wheel]]` (the wheels the belt turns) |
| **Skinned hoses** | `[[hose]]`, `[hoses]`. These are made by the developers' tools; edit with care. |

Part fields are drop-downs of the model's parts. Fields that hold lists of points or numbers (a path's points, a chain's lines, an axle's two hubs, a rocker's lug) have **Edit…**, which opens them as JSON ([Scripts → Data tab](scripts.md#the-data-tab-json-fields)). Every key's range is in the checker, from the developers' README.

## Common issues

| Symptom | Likely cause | Fix |
|---|---|---|
| A drawn ram does not appear | Its row has a problem (red under the row), or **View → Joint travel and rams** is off. | Fix the row; switch the view on. |
| A drawn ram stands in the wrong place | The parts' origins are not on the pins. | Set the origins in Blender (`.blend`), or drag the pins in the view (built mod: [Moving a ram's pins](joints-rams-pose.md#moving-a-rams-pins)). |
| A drawn ram flips or rolls as the arm rises | The wrong roll mode. | Use **across** with the axis the joint turns about (usually x). |
| Barrel and rod are swapped | The guess from the names was wrong. | Pick them the other way round in the row. |
| *'…' is left out of the model: put it back first* | The object you picked is excluded from the export. | Put it back on a body in the Outliner, then pick it. |
| *a model part is already called '…'* | Another part has the object's name. | Rename the object in Blender. |
| *frame N is not one of the item's [model] frames* | The row names a frame the item does not hand. | Add the frame under Mod Info → Model → Frames, or use **across** / **along**. |
| *wheel N is not one of the item's hubs* | A hub number past the item's wheels. | Check the hub list at the top of the tab. |
| *belt shoes need the [path] they run round* | Shoes without a loop. | Add `[path]` with its points. |
| The rig file disappeared from the export | The rig was emptied (**Remove the rig file**, or every row removed). | `Ctrl+Z`, or add rows again. |
| A posed part is not drawn in a `.blend` preview | The preview draws per Blender object, and the part is several objects merged. | It is still exported. Make the object its own part to see it move. |
