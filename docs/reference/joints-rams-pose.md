# Joints, rams and the pose preview

A **joint** joins a child body to its parent. It can be a hinge (turns about an axis through a pivot), a slider (moves along an axis), a gimbal (turns about two or three axes) or an articulation (a hitch that steers and rolls). A **ram** drives one joint axis at a rate, worked by a pump and asked by a signal (usually a control's `value`). The **Pose** tab swings the joints so you can see the machine move.

Tables: `[[joint]]`, `[[ram]]`, `[[pump]]`, `[[steer]]`, `[[roll_spring]]`, `[[plane]]` ([table reference](tables.md#joint)). They are in the **Joints** tab of the bottom panel.

![The lift hinge selected in the view: its axis arrow, min and max handles, and the rams between their pins](../images/focus/joint-handles.png)

## Selecting a joint

- Click its pivot in the view (the **Joints** switch must be on). Set **Pick: Joints** if other things are in the way.
- Click its row in the Outliner, under the child body.
- Click its node in the [signal graph](signal-graph.md).
- Select a ram: a ram has no position of its own, so its joint's pivot and handles are shown.
- Click a rig cylinder's pin (the green and red dots): it selects the ram on the joint those pins span, or the joint when no ram drives it.

## Placing a joint

![The joint's form in Properties: connection, pivot, axis, limits, and the Placement tools at the bottom](../images/focus/joint-properties.png)

Under **Placement**, at the bottom of a joint's form:

| Tool | Does |
|---|---|
| Target button beside **At** | Click the model where the pin is. See [Clicking the model to place a point](viewport.md#clicking-the-model-to-place-a-point). |
| **Pivot ← selected parts** | Puts the pivot in the middle of the selected parts |
| **X / −X / Y / −Y / Z / −Z** | Sets the axis the joint turns about or slides along |
| **flip** | Turns the axis round, so the joint moves the other way |

In the view, the selected joint shows the move arrows on its pivot, a handle at the tip of its axis, and a handle at each end of its travel. Drag the arrows to move the pivot (`Shift` snaps to 5 cm). Drag an end handle to set `min_deg` or `max_deg`. Zero degrees is the pose the model is built in.

The handles work when the machine is posed. A loader whose arm starts at 30° is always posed, for example. The handles are drawn on the posed pivot, and the change is stored in the body's rest frame.

A hinge with `turns = true` (an excavator's house on its slew ring) turns without stops. Its pose slider runs from −180° to 180°.

## Rams

A ram's form holds its joint, pump, ask, rate and relief:

- `rate_deg` (a hinge or gimbal axis, in degrees a second) or `rate` (a slider, in m/s) is the speed at a full lever.
- `relief` is the pressure limit: N·m on a hinge, N on a slider. Without it the ram just holds.
- On a gimbal, `joint` names one axis: `hip.lift`.

### Ram overview

![The ram overview of the wheel loader: a locked roll axis, the steering, two rams and an axis set by the script](../images/focus/ram-overview.png)

Under the **Hydraulics** heading of the **Joints** tab, a table covers every joint axis:

| Column | Meaning |
|---|---|
| **Axis** | The joint, or `joint.axis` on a gimbal or articulation |
| **Range** | Its stops, for example `-20 … 60°` |
| **Driven by** | The ram on it, or a steer or roll spring for an articulation. An axis the step script sets has none. |
| **Asked by** | The signal the ram reads |
| **Rate** | The ram's rate |
| **Full stroke** | How long the ram takes to travel the whole range at a full lever |
| **Relief** | Its relief setting |

### Rams in the view

With **Joint travel and rams** on, each joint's travel is drawn: an arc for a hinge, a line for a slider, an arc per axis for a gimbal. It is green when a ram drives the joint and purple when the joint swings free.

The rig file's `[[cylinder]]` and `[[pinned_ram]]` rows (made and edited in the [Rig panel](rig.md), for a `.blend` project too) are drawn with their barrel and rod between the two pins (green base, red end). They follow the pose, including rocker links and dog-bone linkages that keep their length, and pinned rams that roll past upright.

### Moving a ram's pins

In a built mod, a ram's two pins are the origins of mesh parts. You can drag them in the view, in any pose:

- The part's pivot moves. Its shape stays where it was: the part's vertices and children are shifted to make up the difference.
- The move is stored in the project (`pins`) and written into the `.mesh` on export.
- Export drops an old far copy (`.coarse`) and says so, because the game refuses a far copy made from a different mesh.
- **Mod Info** lists each moved pin with a **reset** button.

A project made from a `.blend` has no rig file, so this does not apply to it.

## The Pose tab

![The Pose tab with the hitch steered, the arm raised and the bracket curled](../images/focus/pose-tab.png)

The **Pose** tab (left panel, under the Outliner) has a slider for every joint axis. Moving one swings the body, and everything it carries follows: its parts, its boxes, the rams, rocker links and driveshafts of the rig file, the tow points and the other overlays.

| Control | Does |
|---|---|
| A joint slider | Sets that axis, inside the joint's stops. Double-click it to go back to 0. |
| **Rest pose** | Puts every joint back to 0 |
| **Picked only** | With parts selected, lists only the joints that move the bodies those parts ride |
| **Suspension** | One slider per strut axle, with **Full bump** (every strut at its shortest), **Mid-travel** and **Full droop** (every strut at its longest) |
| **Posed parts** | For a machine with posed joints (a crusher's legs and pads, a trailer's jack): **At start** (pads level, jack wound in), **Lowest** (every posed slide at its lower stop) and **Highest** (every posed slide at its upper stop: legs and jack fully out). Posed turns, such as a pad's swivel, stay level for both. |
| **Tool: <name>** | When a tool is drawn on the machine ([viewport](viewport.md#the-view-menus-switches)): sliders for the tool's own joints, such as a claw's jaws and rotor |
| **Simulate** | See below |

Boxes are fitted at the rest pose only. **Fit boxes** asks you to press **Rest pose** first.

![The same pose in the view: the arm, rams and linkage follow](../images/focus/pose-view.png)

### Simulate (experimental)

Tick **Simulate** to drive the machine from the keyboard (and a gamepad or joystick) with its controls' bindings:

- Each ram that asks a control's `value` moves its joint by *value × rate × time*, kept inside the joint's travel.
- An **axis** control reads its two keys (`positive / negative`); a **hold** control is 1 while its key is down. Toggles and presses are tracked between steps.
- Gamepad and joystick axes have a small dead zone.

Simulate runs **none** of the game's physics or scripts. It only shows which control moves which joint and how fast. While it is on, keys bound to controls do not reach the editor's own shortcuts, and nothing can be dragged in the view.

## Planes

A `[[plane]]` keeps bodies in a plane. An excavator's boom, stick and bucket stay in the house's plane, for example. With **View → Planes** on:

- each plane is drawn as a translucent square, square to its `normal`,
- a blue point marks where it passes (`at`). Click it to open the row; drag the move arrows to move `at`,
- the **Rotate** handle turns the plane's `normal`.

## Hoses

`[[hose]]` rows are drawn with **View → Hoses** as tubes between their two parts' fittings. Each tube leaves along its `out` direction and sags when it is longer than the gap. Click a fitting to move it. The hoses are drawn plain, not skinned as the game draws them.

## Common issues

The checker catches the ones the game refuses; the in-game behaviour rows are worked out from the developers' README rules and have not been tried in the game.

### Rams

| Symptom | Likely cause | Fix |
|---|---|---|
| **A ram does not move at all** in the game | Its `ask` is empty, or names a signal nothing sends. Or it has an `ask` but no `pump` (the checker says *has an ask but no pump*). Or the pump's `engine` is not running: a pump turns with its engine, so nothing moves with the engine off. | Wire `ask` to the control's `value` (drag a link in the [signal graph](signal-graph.md)), give the ram a `pump`, and check the pump names the engine. The ram overview's **Asked by** column shows what each ram reads. |
| **A ram moves the wrong way** (lever up, arm goes down) | The joint's axis points the other way to the one you meant: positive turn about the axis is the right-hand rule. | Select the joint and press **flip** (under Placement), or swap the control's ends (`ends`). Flipping changes the sign of `min_deg` / `max_deg` meaning, so check the stops after. |
| **A ram stops short**, or does not reach the pose you modelled | The joint's `min_deg` / `max_deg` are too tight (zero is the pose the model is built in). | Drag the joint's min and max handles in the view, or type the stops, then try the range with the Pose slider: the slider stops where the game stops. |
| **A ram stalls under load** (the arm sags or stops lifting a full bucket) | `relief` is too low for the load: it is the most torque (N·m on a hinge) or force (N on a slider) the ram pushes with. | Raise `relief`, or give `force` and `lever` (the relief is their product). Without a relief the ram just holds. |
| **A ram is too slow or too fast** | `rate_deg` (hinge) or `rate` (slider) is its speed at a full lever, times the seat's Hydraulic speed. | Change the rate. The ram overview's **Full stroke** column shows the time for the whole range. Several rams on one pump share it; `own_flow` gives a ram (a swing, a thumb) its own circuit when the pump states `power`. |
| **A ram wobbles or bounces** with a light tool | Too little damping for the tool's inertia. | Raise `damping` (1 is critical). |
| **The arm drifts down** when the lever is let go | `yields = true` lets the ram give to an overload while nothing is asked. | Leave `yields` out unless you want a wheel loader's give. |
| *a hinge or gimbal-axis ram needs rate_deg* / *a slider ram needs rate* | The rate key does not match the joint kind. | Use `rate_deg` on a hinge or gimbal axis, `rate` on a slider. |
| *one ram a joint axis: '…' has two* | Two rams drive the same joint axis. | One ram per axis: remove one, or move it to another joint. |
| *'…' names no ram axis of the gimbal* | On a gimbal, `joint` must name the axis: `hip.lift`. | Write `<joint>.<axis>`. The joint's list offers the axes. |
| *pump '…' names no [[pump]]* | The pump was renamed or removed outside the editor. | Pick the pump from the list. (Renaming inside the editor updates every ram.) |

### Rams in the preview

| Symptom | Likely cause | Fix |
|---|---|---|
| The ram's barrel and rod do not line up with the model, or a rod pokes out of its barrel | The rig's pins (the parts' origins) are not where the pins are on the model. | Drag the green and red pins in the view to the real pin centres ([Moving a ram's pins](#moving-a-rams-pins)). **Mod Info → Moved ram pins** has a reset for each. |
| A ram is not drawn at all | It has no rig `[[pinned_ram]]` or `[[cylinder]]` row, or **View → Joint travel and rams** is off. | Add a drawn ram in the [Rig tab](rig.md#drawn-rams) (select the barrel and the rod, **+ From the 2 selected parts**); switch the view on. |
| A ram is drawn right at rest but rolls or flips once posed | The rig frame's `up` axis or the part's modelled direction. | Check the rig's `up` key for that cylinder. This preview follows the rig's rules as the README describes them, but the game is the final word. |

### Joints

| Symptom | Likely cause | Fix |
|---|---|---|
| Moving a joint's slider does not move some parts | Those parts ride another body. | Select them and use **Ride a body → Bind selected**, or drag them onto the body in the Outliner. Switch **View → Colours → By body** to see which body each part rides. |
| The pivot cannot be dragged | **Simulate** is on, or Pick mode excludes joints. | Turn Simulate off; set **Pick: Joints** or **Everything**. |
| *parent '…' must be the first body or the child of an earlier joint* | Joints are read in order: a joint can only hang from a body that is already placed. | Reorder the joints (the parent's joint first) or change the parent. |
| *body '…' hangs from no joint* / *is the child of more than one joint* | Every body but the first hangs from exactly one joint. | Add a joint for it, or remove the duplicate. |
| *ram axis '…' needs min_deg and max_deg* | A gimbal axis worked by a ram has no stops. | Set both stops on that axis. |
| *axis '…' is marked set but the item has no step script* | The axis is set by a script that does not exist. | Add a step script ([Scripts](scripts.md)), or drive the axis with a ram instead. |
| *… joint axes: a machine has at most 32* | Too many moving axes. | Merge or fix some joints. |

### Pose tab and Simulate

| Symptom | Likely cause | Fix |
|---|---|---|
| **Fit boxes** says *Rest pose first* | Boxes are fitted to the model at rest. | Press **Rest pose**, then fit. |
| A ram does not move in Simulate | Simulate moves rams whose `ask` reads a control's `value` that has a **keyboard** binding (or a gamepad/joystick one). Toggles and presses work between steps; a ram asked by a mix or a script does not move. | Give the control a key in the [Controls window](controls.md). Simulate is a preview of the wiring, not the game. |
| The editor's shortcut keys stop working | Simulate takes the keys bound to controls. | Turn Simulate off. |
