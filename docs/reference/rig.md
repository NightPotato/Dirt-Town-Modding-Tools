# Rig panel (the rig file)

An item's **rig file** (named by `[model] rig`) draws what moves on its own over the model:

- hydraulic rams stretched between their pins,
- whole parts placed by the machine: a bed, road wheels, rigid axles, walking beams, driveshafts,
- an excavator's bucket rocker and link, a wheel loader's TP linkage, chains,
- belt shoes and the wheels they turn, and a conveyor's belt loops,
- skinned hoses.

Every name in it is a **part of the model**, and each part is placed by one row at most. The rig only draws: the item's `[[joint]]`, `[[ram]]` and other rows move the machine, and a drawn ram follows whatever its joint does.

The **Rig** panel (a tab of the bottom panel by default) makes and edits the rig file, for a `.blend` project as for a built mod, without writing TOML by hand. The rig file's tables are described at the end of this page.

## Where the rig lives

The project keeps its **own copy** of the rig file:

| Project | Starts from |
|---|---|
| A built mod with a rig file | The mod's rig file. Nothing is copied until you edit something; the first edit makes the project's own copy. |
| A built mod without one, or a `.blend` project | An empty rig: add rows (or the suggested ones) and export writes one. |

The line at the top says which applies: *The mod's rig file …*, *Your rig: export writes it as …*, or *No rig file yet …*.

- Your copy is **drawn at once**: a drawn ram you add stretches with the Pose sliders straight away.
- **Use the mod's rig file again** drops your copy (a built mod only). `Ctrl+Z` brings it back.
- **Remove the rig file** empties the rig. Export then leaves the file out, and `[model]` no longer names it.
- On **export**, your copy is written as the item's rig file; when the item names none, export writes `<item id>_rig.toml` and names it in `[model] rig`.

## The outline and the form

The panel has two sides, each scrolling on its own:

- **The outline** (left) lists every row of the rig, grouped by what it draws: *Rams and cylinders*, *Parts placed by the machine*, *Linkages and chains*, *Belt tracks*, *Skinned hoses* and *Conveyor belt loops*. Each row is named by what it draws (`lift_barrel_l → lift_rod_l`, `wheel_fr (hub 0)`). **+** beside a group adds a row of one of its tables. A table of more than 12 rows (a track's belt shoes) folds under its title with its count. A row with a problem is marked **!** in red.
- **The form** (right) edits the row picked in the outline: its fields, its problems in red, **Show** (selects the parts it names in the view) and **Remove**.

At the top of the outline:

- **Suggestions (N)**, when the model suggests rows the rig does not have yet (see [Starting a rig from nothing](#starting-a-rig-from-nothing)).
- **Frames and hubs the item hands its rig**: the numbered frames and hubs rows refer to.

### Frames and hubs by name

A row's frame (`frame`, `from`, `to`) and hub (`wheel`, `wheels`) fields are lists of what the item has, by name: *1: body rear at [0, 0.6, 0]*, *0: axle front_axle on front, right*. A number the item does not have shows in red. A road wheel shows one hub; **Use two hubs instead** makes it one part between two hubs (a roller's drum over its two halves).

- **Frames** are the item's `[model] frames`, each a body (and optionally a point on it) or a tailgate. Edit them under **Mod Info → This item → Model → Frames**.
- **Hubs** are the item's wheels in the order the rig counts them: each track pair's stations first, then each body's axles (the right wheel before the left), then the running gear's `[[wheel]]` rows.

### A part from the view

With one part selected in the view, the form shows **use as …** for each of the row's part fields: it puts that part in the field. In a `.blend` project the object first becomes a model part of its own (see below).

### The checks on each row

Each row is checked as you edit; its problems are listed in its form and marked in the outline:

- a part the model does not have;
- a frame or hub the item does not have;
- a part another row places too (pins a row only reads, such as a cylinder's base and end or a ram's `rod_on`, do not count);
- a cylinder that does not name four different parts, or whose pin axis is not a unit axis;
- a telescope whose two frames are the same;
- a road wheel with no hub.

The Checks list has the rig's findings too.

## Drawn rams

A `[[pinned_ram]]` row draws one ram: the **barrel** part at its own origin looking at the rod's, the **rod** part at its own origin looking back, each laid along its own +z, as the game lays them. As the joint moves, the two slide along each other.

| Control | Does |
|---|---|
| **Barrel**, **Rod** | Pick from the list, or **← selected** takes the part selected in the view |
| **Rolls** | How the ram turns about its own line as it swings. **across x / y / z**: about that axis of the barrel's parent, so a boom ram that swings past upright keeps its roll (most rams: across x). **along x / y / z**: that axis is the ram's up (a claw's jaw rams). **a frame's up axis**: a frame (picked by name) and its **Up** axis. |
| **Sleeve** | Optional: a part drawn half way between the pins (a gaiter) |
| **Rod on** | Optional: the part the rod's pin rides, when the model hangs the rod from a different part than the one it works |

## Stretched cylinders

A `[[cylinder]]` row stretches a barrel and a shaft between a **base** part's origin and an **end** part's: four different parts. Beside its fields:

- **Barrel length from the model** measures the barrel: the barrel part and the parts under it, along its own +z from its pin. On the game's crawler dozer it gives the lengths its own file has.
- **Pins turn about the base's x / y / z** sets the pin axis in one press.

## Belt loops

A conveyor's belt runs round a **loop** in the rig file. The item's `[[belt]]` row names it (`loop = "main"`). Pick a loop under **Conveyor belt loops** (**+** adds one, up to 4):

- **Width**, **Points** (the loop's mid-line, **Edit…** opens it as JSON) and the optional **Axis x / y / z** (the loop's frame in the model's; by default the model's own).
- **Supports**: the rollers, each with its place `z`, `y` (along and up in the loop's frame), its radius to the belt's mid-line `r`, and its kind: **plain** (the tail pulley is the plain one furthest from the head), **idler** (carries the top run), **return** (carries the bottom run), **bend** (presses the belt from one side at a kink), **drive** (the head pulley, which drives the belt and which it pours over).
- **Loop round the supports** works the points out from the supports: from the tail along the top run over the idlers to the head, round it, back along the bottom run over the return rollers, and round the tail. A bend presses the belt from the side its centre is on. On the game's crusher it gives its own loop, within the belt's 2 cm thickness.
- **Pulleys**: parts the belt turns, each with its radius.
- **Segments**: the parts the belt poses round the loop, each with its place from 0. **Add the N selected parts** adds the parts selected in the view in the order of their names (`seg_2` before `seg_10`); **Number them in order** renumbers them; **Remove all**.
- **Show** selects the loop's segments and pulleys in the view.

## Starting a rig from nothing

**Suggestions** at the top of the outline lists rows the model's parts suggest, which the rig does not have yet:

- **Drawn rams by part names**: a part named for a barrel (`barrel`, `cylinder`, `cyl`) and one named the same with `rod`, `piston` or `shaft` in its place (`lift_barrel_l` and `lift_rod_l`).
- **A road wheel for each axle hub** no row draws: the nearest part named for a wheel (`wheel`, `tyre`, `tire`) within 0.6 m of the hub.

**Add** each, or **Add all**. Parts the rig already places are never suggested. Check each added row: a suggested ram rolls *across x*, and a wheel modelled facing backward needs **Half turn** off.

## A `.blend` project: parts with pins

A rig names **model parts**, and each part has one origin, which is its pin. In a `.blend` project, auto-setup merges objects into a few parts (hull, arm, bucket …), so a ram's barrel has no pin of its own until you give it one:

1. In Blender, put the object's **origin on its pin centre** (*Object → Set Origin*), then save.
2. In the editor, **Mod Info → Re-read .blend**.
3. Select the objects in the view and press **Make the N selected objects parts** (in the Rig panel's header). Each becomes a model part named after the object, at its origin, hanging from the part it was in.

Picking an object in a row (a list, **← selected** or **use as …**) does step 3 for you.

A part made of several Blender objects is drawn whole: the rig places one of its objects, and the rest of the part moves with it.

## The rig file's tables

What each table of a rig file is, in short. Points are in the model's own frame, in metres; every name is a part of the model. The checker holds every key's range (from the developers' README), and the [Table Reference](tables.md) lists the item's keys.

### Placing a part

- `[[cylinder]]`, `[[pinned_ram]]`, `[[telescope]]`, `[[chain]]` and a driveshaft's middle lay a part along a line by the part's own +z, whatever `[model] axes` says.
- `[[posed]]`, `[[road_wheel]]`, `[[rigid_axle]]` and `[[beam]]` draw a part as it is modelled, at a place the machine hands them, turned by `[model] axes` as the whole model is.

### The numbers the item hands its rig

Rows that follow the machine refer to it by number, each from 0:

| Number | What it is |
|---|---|
| **frame** | One of the item's `[model] frames`, in their order: a body, or a point on one, or the tailgate |
| **hub** (`wheel`, `wheels`) | One of the item's wheels: a track pair's stations, then each body's axles (the right wheel, -x, before the left), then the `[[wheel]]` rows |
| **angle** | Each `[[bogie]]`'s two walking beams (right, then left), then the oscillating axle's roll |
| **line** | The `[[tailgate]]`'s two chains (right, then left) |
| **word** | 0 is set while the tailgate is taken off |

A row naming a number the item does not hand is refused.

### The tables

| Table | Draws |
|---|---|
| `[[pinned_ram]]` | A ram whole between its pins, no stretch: `barrel`, `rod`; its roll by `frame` and `up`, or `across`, or `along`; optional `sleeve` and `rod_on`. |
| `[[cylinder]]` | A barrel and shaft stretched between a `base` part's origin and an `end` part's: `barrel`, `shaft`, `barrel_length_m`, `pin_axis` (in the base's frame). |
| `[[telescope]]` | A telescopic ram's stages (`parts`, base first) spread between frame `from` and frame `to`, each `stage_len` long. |
| `[[posed]]` | A whole part in a frame, as modelled (a dump bed); `hide` names a word that hides it. |
| `[[road_wheel]]` | A wheel part at hub `wheel`, or one part between hubs `wheels = [a, b]`; `half_turn = false` for a wheel modelled facing backward. |
| `[[rigid_axle]]` | An axle part at the middle of two hubs, its forward a frame's. |
| `[[beam]]` | A walking beam at a point in a frame, turned about an axis by one of the item's angles. |
| `[[driveshaft]]` | A driveshaft turned by a hub's spin times `ratio`: its stubs turned in place, its `tube` and `slip` looking at each other. |
| `[[rocker_link]]` | An excavator's bucket `rocker` and `link`, solved in the rocker's parent's plane from the `lug` on the `carrier` part. |
| `[[tp_linkage]]` | A wheel loader's TP linkage on its `arm`: the bellcrank, dog-bone, long link and guide link, solved from where the bucket's pin stands. |
| `[[chain]]` | A chain of `part` links, `pitch` long, along each of the item's lines; `hide` names a word that hides it. |
| `[path]` | A tracked machine's belt loop seen from the side: `points` as [forward, up]. |
| `[[track]]` | One belt shoe (`node`) carried round the path, `phase_m` along it, on the left belt (`side = 1`) or the right (`-1`). |
| `[[wheel]]` | A track wheel (`node`) spun by its belt's travel over `radius_m`; `carrier` for a top roller. |
| `[[hose]]`, `[hoses]` | A skinned hose between two `anchors`, its `points` blended from one anchor's motion to the other's; each segment drawn as the `[hoses] segment` part. (The item file's `[[hose]]` is another thing: a hose curve drawn between two parts.) |
| `[loop.<name>]` and its rows | A conveyor's belt loop: `points` as [z, y, 0], `width`, optional axes; `[[<name>_segment]]` (`node`, `index`), `[[<name>_support]]` (`z`, `y`, `r`, `kind`), `[[<name>_pulley]]` (`node`, `radius_m`). |

A rig with belt shoes has a `[path]`; without a rig file, or with one with no belt, the game draws plain tracks on a tracked machine.

## Common issues

| Symptom | Likely cause | Fix |
|---|---|---|
| A drawn ram does not appear | Its row has a problem (! in the outline), or **View → Joint travel and rams** is off. | Fix the row; switch the view on. |
| A drawn ram stands in the wrong place | The parts' origins are not on the pins. | Set the origins in Blender (`.blend`), or drag the pins in the view (built mod: [Moving a ram's pins](joints-rams-pose.md#moving-a-rams-pins)). |
| A drawn ram flips or rolls as the arm rises | The wrong roll mode. | Use **across** with the axis the joint turns about (usually x). |
| Barrel and rod are swapped | The guess from the names was wrong. | Pick them the other way round in the row. |
| *… also placed by …* | Two rows place the same part. | Remove one, or pick another part in one of them. |
| *'…' is left out of the model: put it back first* | The object you picked is excluded from the export. | Put it back on a body in the Outliner, then pick it. |
| *a model part is already called '…'* | Another part has the object's name. | Rename the object in Blender. |
| A frame or hub shows red | The row names a frame or hub the item does not have. | Pick another, add the frame under Mod Info → Model → Frames, or use **across** / **along** for a ram. |
| *belt shoes need the [path] they run round* | Shoes without a loop. | Add `[path]` with its points. |
| A belt's loop is not found | The `[[belt]]` names a loop the rig does not have. | Add the loop under Conveyor belt loops, or fix the belt's `loop`. |
| Loop round the supports is greyed | The loop has no **drive** support (the head) or no **plain** one (the tail). | Add them. |
| The rig file disappeared from the export | The rig was emptied (**Remove the rig file**, or every row removed). | `Ctrl+Z`, or add rows again. |
