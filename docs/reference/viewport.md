# 3D viewport

The View can also be a window of its own on a second screen: **Panels → View in its own window** ([Panels](window.md#panels)).

The view draws the model in the game's frame, in metres: **+x to the machine's left, +y up, +z to its front**. The coloured letters at the top (`x left`, `y up`, `z front`) use Blender's colours: red X, blue up, green front. The machine's rows (bodies' boxes, joints, wheels, tow points ...) are drawn over the model.

![The View menu](../images/focus/view-menu.png)

## Camera

| Do | Result |
|---|---|
| Left-drag on empty space | Orbit round the target |
| Right-drag or middle-drag | Pan |
| Mouse wheel | Zoom (distance 0.05 m to 2 km) |
| `F`, or **Frame**, or **View → Frame all** | Fit the whole machine in view |
| **Front**, **Back**, **Side**, **Top** | Turn the camera to that side and frame the machine |
| **Cab** | Look out from the driver's eye (the seat's `eye` point). Drag to turn your head. Greyed out when the item has no seat with an eye. |

By default panning gets slower the closer the camera is to its target, so fine moves are easier up close. **Settings → Panning slows down as the camera gets closer** turns that off for one steady speed.

## Selecting

| Do | Result |
|---|---|
| Click a part | Select it. Properties shows it, the Outliner scrolls to it. |
| `Ctrl+click` | Add the part to the selection, or take it out |
| `Shift+drag` on empty space | Select every part inside the rectangle |
| `Ctrl+Shift+drag` | Add the parts inside the rectangle |
| Click an overlay (a joint pivot, a tow point, a seat eye, a hose fitting, a plane ...) | Open its row in Properties |

The status bar says how many parts are selected.

**Pick mode** (the *Pick:* box in the camera bar) decides what a click can pick: **Everything**, or only **Parts**, **Shapes**, **Joints**, **Rams**, **Hoses**, **Planes**, **Points** or **Panels** (interaction points). Use it when overlays sit in front of the part you want.

### Hiding parts

| Keys | Does |
|---|---|
| `H` | Hide the selected parts |
| `Shift+H` | Isolate: hide every part that is not selected |
| `Alt+H` | Show every hidden part (also **View → Show all parts**) |

Hiding only changes the view. Hidden parts are still exported. To take a `.blend` object out of the mod, use **Leave out** ([Outliner](outliner.md)).

## Clicking the model to place a point

Many position fields (a joint's pivot, a tow point, a seat's eye, a hitch pin ...) have a **target button** beside them. Press it, and the cursor turns into a crosshair and the status bar says *Click the model to set …*. Click the surface where the point belongs. `Esc` cancels.

What a pick sets:

- The position, in the frame the field uses. When the machine is posed, the point is turned back into the body's rest frame.
- The **body** that carries the row, taken from the part you clicked. This happens for rows that have a body key.
- For a tow point, its **side** (front, rear, left or right), from the way the clicked surface faces. A surface facing up or down sets no side.

## Handles and gizmos

### Move gizmo (points)

Select a point (a tow point, a joint pivot, a seat eye, a hitch pin, a hose fitting, a ram pin) by clicking it or by opening its row. Three arrows appear: red x, blue y, green z. They stay the same size on screen. Drag one to move the point along that axis.

- `Shift` snaps to 5 cm.
- One drag is one undo step.

### Shape handles (boxes)

![Size mode on the flatbed truck's chassis box](../images/focus/box-size-handles.png)

Select a box by clicking its row in the Outliner, or by clicking its edge in the view while its body is selected. The toolbar then offers three modes:

| Mode | Key | Handles |
|---|---|---|
| **Move** | `W` | Arrows that move the box |
| **Size** | `E` | A handle on each face. Dragging it moves that face while the opposite face stays put. |
| **Rotate** | `R` | A ring for each turn of `rot_deg` |

While you drag, a face snaps to a face of another box within 3 cm. Hold `Alt` to drag without that, and `Shift` for a 5 cm grid. `Delete` removes the box, `Ctrl+D` duplicates it. See [Bodies, parts and collision shapes](bodies-and-shapes.md).

### Joint handles

![The wheel loader's lift hinge selected: the axis arrow, the min and max travel handles, and the rams' pins](../images/focus/joint-handles.png)

The selected joint shows a handle at the tip of its axis and one at each end of its travel. Drag the tip to turn the axis, and an end handle to set `min_deg` / `max_deg`. See [Joints, rams and the pose preview](joints-rams-pose.md).

### Editing while posed

When the machine is posed (the Pose tab's sliders are not at zero), you can still select and drag boxes, joint handles, pivots, seat eyes and the like where the pose puts them. The program converts each move back into the rest frame. Rows with no body of their own (lamps and similar) can only be edited at the rest pose. Nothing can be dragged while **Simulate** is on.

## The View menu's switches

**Machine**

| Switch | Draws |
|---|---|
| **Attached tool** | Shown for an item with a `[coupler]` or `[bracket]`. Draws the parts the item's own model leaves out for its tool (an excavator's bucket), where the tool hangs. They follow the pose. |
| **Tool on the machine** | Shown when another item of the same mod fits this one's coupler or bracket. Pick one (or *none*). It is drawn pinned on the machine with its own model. A tool is placed by its `[s_pins]` on the S70 seats, an attachment by its `[hooks]` on the bracket's shaft. It follows the machine's pose, and the Pose tab gets a *Tool: <name>* group with sliders for the tool's own joints. Click the tool in the view to select it: Properties shows **Open this item** (switch to the tool's own item) and **Take it off**. |
| **Collision shapes** | Each body's shapes in the body's colour, and its centre of mass |
| **Joints** | Pivots, and the axis a hinge turns about or a slider runs along |
| **Joint travel and rams** | Each joint's range: green when a ram drives it, purple when it swings free. The rig's cylinder pins (green base, red end) with the barrel and rod between them. |
| **Planes** | Shown when the item has `[[plane]]` rows. The plane squares with their handles and pivots. |
| **Wheels and tracks** | Axle wheels, the track pair's stations and, on staging, the running gear's wheels, frames and tracks |
| **Seat eye and marks** | The driver's eye point, and the model's marks (empty nodes) as purple dots |
| **Hitch pin** | The pin a trailer couples to |
| **Tow points** | Each recovery point as an eye: the ring the hook passes through, a shank into the machine and a tip toward the side it faces. Faint when `drawn = false`. |
| **Hoses** | The drawn-only hoses and their fittings. Click a fitting to move it. |
| **Mass and balance** | Each body's centre of mass as a dot sized by its kilograms, and the whole machine's centre with a line to the ground and its figures. Only bodies count, not wheels or a load. |
| **Crusher rows** | Shown when the item has them. The boxes of intakes and shakers, a jaw's mouth and dies, a container's mouth. |
| **Interaction points** | Shown for an item with `[[panel]]` rows or no seat. Each panel (where a player on foot works controls) as a dot with its name and controls, its reach as a ring on the ground and its reach up as a line. Click one to select it and drag its arrows; the [Interaction points pane](drive-and-towing.md#seatless-machines) edits them. |
| **Claw catch** | Shown when the item has a `[catch]`. Each jaw's pin, belly and tip, the basket between the jaws, and where a caught rock is held. |

**Helpers**: **Grid**.

**Colours**

| Mode | The model is drawn in |
|---|---|
| **Painted** | The colours the mod will have, with the paint areas applied |
| **Original** | The model's own material colours |
| **By body** | Each part in the colour of the body it rides |

The selected row is drawn white.

## How the model is placed

The mesh is drawn through the item's `[model] axes` and `offset`, as the game draws it. It is redrawn when you edit those keys. For a `.blend` project, the front axis, scale and shift under **Mod Info → Model source** also apply. See [Mod Info and items](mod-info-and-items.md#model-source).

For a mod with a rig file, the parts the rig poses (rams' barrels and rods, rocker links, driveshafts) are drawn where the rig puts them and follow the pose. The rig's `[[cylinder]]` rows are placed from their parts' frames.

## Common issues

| Symptom | Likely cause | Fix |
|---|---|---|
| The machine faces backwards or sideways | The `.blend`'s front axis is wrong. | **Mod Info → Model source → Front faces** ([Mod Info and items](mod-info-and-items.md#model-source)). |
| Boxes and points do not sit on the model | The item's `[model] axes` or `offset` was changed, or (for a `.blend`) the scale or shift. | Check those keys. The view redraws the mesh through them, as the game does. |
| Clicks select the wrong thing | Overlays sit in front of the part. | Set **Pick:** to the kind you want, or switch overlays off in the View menu. |
| Too much is drawn to see anything | Every overlay is on. | Turn off what you do not need in the View menu (lamps and marks are under *Seat eye and marks*). |
| A target button pick does nothing | The click missed the model, or `Esc` cancelled. | Click on the surface (the cursor is a crosshair while it waits). |
| A tow point got no side | The clicked surface faced up or down. | Click a surface that faces front, rear, left or right, or set `side` by hand. |
| Handles do not appear | Nothing of that kind is selected, or Simulate is on. | Select the point, box or joint; turn Simulate off. |
| The view is black or very slow | The program draws with OpenGL; a virtual machine or old driver may lack it. | Update the graphics driver. On Linux, `LIBGL_ALWAYS_SOFTWARE=1` forces software drawing (slow but works). |
| Panning is too slow up close | Panning slows as the camera gets closer. | **Settings → Panning slows down as the camera gets closer**: off. |
