# Outliner

The Outliner (top of the left panel) is the machine as a tree. It shows what rides what, and it is the quickest way to move parts between bodies.

![The Outliner: the chassis body with its three boxes and the parts that ride it](../images/focus/outliner.png)

## What it lists

| Section | Rows |
|---|---|
| **Bodies** | Each body, with its joint (the one it hangs from), its collision shapes (*Shape 1 of hull* ...), a cut face or load box when it has one, and the model parts that ride it. Child bodies sit under their parent. |
| **Left out of the model** (a `.blend` project) or **Other parts** (a built mod) | For a `.blend`: objects that are not in the exported model. Objects hidden in Blender start here. For a built mod: mesh parts listed apart from the bodies. **Settings → Leave "Left out of the model" out of the outliner** removes this section entirely. |
| **Units** | Every other row of the item, by table: controls, travel mixes, engines, pumps, rams, drives, voices, and so on |

Click the **Bodies** or **Units** heading to fold it.

The **Filter…** box at the top narrows the part rows to names that contain the text.

Long lists are drawn a window at a time. Thousands of parts scroll smoothly.

## Selecting

- **Click** a row to select it. A part is selected in the view as well. A body, joint, shape or unit opens in **Properties**.
- **Ctrl+click** adds a part to the selection or takes it out.
- **↑ / ↓**, with the pointer over the list, moves to the row above or below.
- Selecting a part in the view scrolls the Outliner to it.

## Drag and drop

Drag one or more selected parts onto a body row. They now ride that body. This is the same as **Move to <body>** in the right-click menu.

## Right-click menus

**On the Bodies heading, or an empty place in the list**

- **New body…**: opens the new-body dialog (below).

**On a body**

| Entry | Does |
|---|---|
| **New child body…** | The new-body dialog, with this body as the parent |
| **Move N selected parts here** | Shown when parts are selected |
| **Hide its collision shapes** / **Show its collision shapes** | Leaves the body's boxes undrawn. This changes the view only. |
| **Hide its parts** / **Show its parts** | Hides or shows the model parts that ride it |
| **Delete body** | Removes the body, its joint and the rams on that joint. The first (root) body cannot be deleted while others hang from it. |

**On a part (or on several selected parts)**

| Entry | Does |
|---|---|
| **Move to <body>** | One entry for each body |
| **Leave out of the model** | A `.blend` project only. Moves the parts to *Left out of the model*, so they are not exported. |
| **Select all with a similar name** | Selects every part whose name starts with the same first word as this one (the name up to the first `_`, `.` or space, ignoring case: `bolt.001` selects `bolt.002`, `bolt_rear` ...) |
| **Hide** | Hides them in the view (`H` does the same) |
| **New body from these parts…** | The new-body dialog, with the parts moving to the new body |
| **New item from these parts…** | A new item in this mod made from these parts. See [Mod Info and items](mod-info-and-items.md#items). |

## The new-body dialog

| Field | Meaning |
|---|---|
| **Name** | The body's name (an id: `a-z 0-9 _`, starting with a letter) |
| **Hangs from** | Its parent body. Leave it empty for the root body (*Create root body*). |
| **Motion** | **hinge (swings)** or **slider (slides)**: the kind of joint between it and its parent |
| **Also add a control and a ram for it** | Only when the body hangs from a parent. Adds a ram on the new joint, worked by the first pump, and a control that asks it |

If parts were selected, they move to the new body. A box is fitted round them, and the joint's pivot is put at the end of the parts nearest the parent.

## Properties for selected parts

When parts are selected, **Properties** shows:

- **The list** of selected parts and the body each one rides.
- **Ride a body**: pick a body, then **Bind selected**. The parts now move with that body. For a built mod, **Auto** drops your manual binding, and the part goes back to what the rig file, a body's `part` key or the model's tree gives it.
- **Model part** (a `.blend` project): **Assign to part** puts the objects into one of the model's parts, **Leave out** takes them out of the export.
- **Frame (F)**: frames the selection.

## How a part finds its body

A part rides one body. The program decides which, in this order:

1. A binding you made (Bind selected, drag and drop, Move to). It is stored in the project as `bind` and written into the rig file's `[[posed]]` rows on export.
2. For a built mod, the rig file's layout of that part.
3. A body whose `part` key names the part, or names one of the part's ancestors in the model's tree.
4. Otherwise the first body.

## Common issues

| Symptom | Likely cause | Fix |
|---|---|---|
| A `.blend` object is missing from the bodies | Objects hidden in Blender start out *Left out of the model*. | Open that section and drag the object onto a body. **View → Show parts left out of the model** draws them. |
| The *Left out of the model* section is gone | **Settings → Leave "Left out of the model" out of the outliner** is on. | Turn the setting off. |
| Parts are hidden in the view but still listed | They were hidden with `H` or *Hide its parts*. Hiding only changes the view. | `Alt+H` or **View → Show all parts**. |
| **Delete body** refuses on the first body | The first body is the root; others hang from it. | Delete the other bodies first, or make another body the root by changing the joints. |
| Deleting a body also removed rams | A body's joint goes with it, and so do the rams on that joint. | `Ctrl+Z` brings them back. |
| **Select all with a similar name** picks too much or too little | It matches the first word of the name (up to `_`, `.` or space). | Use the Filter box and `Ctrl+click`, or `Shift+drag` in the view. |
| Drag and drop does nothing | Only parts can be dropped, and only onto a body row. | Select the parts first, then drag them onto the body's name. |
