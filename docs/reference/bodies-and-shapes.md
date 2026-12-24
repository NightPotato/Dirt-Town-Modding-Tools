# Bodies, parts and collision shapes

A **body** is one rigid piece that the physics moves as a whole: a hull, an arm, a bucket. Every body except the first (the root) hangs from another body on a **joint**. A **part** is a piece of the model, one Blender object or one mesh part of a built mod. Each part rides one body.

A body does not collide as its mesh. It collides as a set of **shapes**, mostly boxes, listed in the body's `shape` key.

Tables: `[[body]]` (keys in the [table reference](tables.md#body)).

## Editing a body

Select the body in the [Outliner](outliner.md) or the [signal graph](signal-graph.md). Its form opens in **Properties**: name, part, mass, centre of mass, inertia, hull, its shapes, and the other keys. **Advanced** opens the same row in the **Joints** tab.

![A body's properties](../images/04-body-properties.png)

### Renaming

Rename a body (or a joint, ram, engine, control or other named row) in its form and everything that names it follows:

- the joints that hang from it, and a ram's `joint`,
- every field the schema says refers to that table,
- signals that read it (`lever.value` becomes `boom.value`),
- a panel's controls,
- the project's part bindings,
- calls in the item's loaded scripts that name the row in quotes, such as `machine.ram("lift_ram")` or `machine.joint("lift.y")`.

The status bar says how many references moved. Names written any other way in a script, and scripts not loaded into the project, are not changed: search for the old name yourself.

## Shape tools

At the bottom of a body's form, under **Shape tools**:

| Tool | Does |
|---|---|
| **Add a box by clicking** | Click the model: a small box is added to the body at that point, ready to move and size |
| **Fit boxes** | Replaces all of the body's shapes with boxes fitted to the parts that ride it. Choose how many (1 to 12, three by default) and the axis the piece bends about (x for an arm seen from the side). Works at the rest pose only. |
| **Duplicate** / **Remove** | Act on the selected shape. A body must keep at least one shape and can hold at most 32. |
| **Shape ← selected parts** | Sets the selected shape to the box round the selected parts |

Pick a shape by clicking its row in the Outliner, or its edge in the view while the body is selected.

### Moving, sizing and turning a box in the view

The selected box gets handles. `W` / `E` / `R` switch between them:

- **Move** (`W`): arrows along x, y and z.
- **Size** (`E`): a handle on each face. Dragging it moves that face while the opposite face stays put, so the box grows on one side only.
- **Rotate** (`R`): a ring for each turn of `rot_deg`.

`Shift` snaps to a 5 cm grid. While you drag the centre or a face, that face snaps to a face of another box of the item within 3 cm. Hold `Alt` to drag freely. `Delete` removes the box and `Ctrl+D` duplicates it. One drag is one undo step.

The game's order for turning about several axes of `rot_deg` at once is not documented. The view turns about x, then y, then z.

### Cut faces and load boxes

A body with a `cut` key (a blade or bucket edge) shows its **cut face**. A body that carries a `[container]` shows its **load box**. Both are drawn and listed with the shapes but belong to other keys: remove the `cut` key or the container to take them away. `Delete` refuses to remove them.

### Overlapping boxes

Boxes may overlap. But each box adds its own volume to the body's mass and centre of mass, so an overlap is counted twice. If that matters, set `center_of_mass` and `inertia` yourself.

## Mass and balance

**View → Mass and balance** draws:

- each body's centre of mass, as a dot sized by its kilograms,
- the whole machine's centre of mass, with a line down to the ground and its figures.

Only bodies count. Wheels and a carried load are left out.

The **Stats** tab lists the total mass and the heaviest body ([Checks, stats and the console](checks-and-stats.md#stats)).

## Parts and bodies in a built mod

When you open a built mod, its parts start out on the bodies the mod's own files name. The rig file decides for the parts it lays out. You only need to bind parts by hand when you want to change that, or for a `.blend`.

The checker applies the developers' rules for bodies and shapes (for example at most 32 shapes on a body). See [Checks, stats and the console](checks-and-stats.md).
