# Joints, rams and the pose preview

A **joint** joins a child body to its parent. It can be a hinge (turns about an axis through a pivot), a slider (moves along an axis), a gimbal (turns about two or three axes) or an articulation (a hitch that steers and rolls). A **ram** drives one joint axis at a rate, worked by a pump and asked by a signal (usually a control's `value`). The **Pose** tab swings the joints so you can see the machine move.

Tables: `[[joint]]`, `[[ram]]`, `[[pump]]`, `[[steer]]`, `[[roll_spring]]`, `[[plane]]` ([table reference](tables.md#joint)). They are in the **Joints** tab of the bottom panel.

![A joint's properties](../images/05-joint-properties.png)

## Selecting a joint

- Click its pivot in the view (the **Joints** switch must be on). Set **Pick: Joints** if other things are in the way.
- Click its row in the Outliner, under the child body.
- Click its node in the [signal graph](signal-graph.md).
- Select a ram: a ram has no position of its own, so its joint's pivot and handles are shown.
- Click a rig cylinder's pin (the green and red dots): it selects the ram on the joint those pins span, or the joint when no ram drives it.

## Placing a joint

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

For a built mod with a rig file, the rig's `[[cylinder]]` and `[[pinned_ram]]` rows are drawn with their barrel and rod between the two pins (green base, red end). They follow the pose, including rocker links and dog-bone linkages that keep their length, and pinned rams that roll past upright.

### Moving a ram's pins

In a built mod, a ram's two pins are the origins of mesh parts. You can drag them in the view, in any pose:

- The part's pivot moves. Its shape stays where it was: the part's vertices and children are shifted to make up the difference.
- The move is stored in the project (`pins`) and written into the `.mesh` on export.
- Export drops an old far copy (`.coarse`) and says so, because the game refuses a far copy made from a different mesh.
- **Mod Info** lists each moved pin with a **reset** button.

A project made from a `.blend` has no rig file, so this does not apply to it.

## The Pose tab

The **Pose** tab (left panel, under the Outliner) has a slider for every joint axis. Moving one swings the body, and everything it carries follows: its parts, its boxes, the rams, rocker links and driveshafts of the rig file, the tow points and the other overlays.

| Control | Does |
|---|---|
| A joint slider | Sets that axis, inside the joint's stops. Double-click it to go back to 0. |
| **Rest pose** | Puts every joint back to 0 |
| **Picked only** | With parts selected, lists only the joints that move the bodies those parts ride |
| **Suspension** | One slider per strut axle, with **Full bump** (every strut at its shortest), **Mid-travel** and **Full droop** (every strut at its longest) |
| **Posed parts** | For a machine with posed joints (a crusher's legs and pads, a trailer's jack): **At start** (pads level, jack wound in), **Lowest** (every posed joint at its lower stop) and **Highest** (at its upper stop) |
| **Tool: <name>** | When a tool is drawn on the machine ([viewport](viewport.md#the-view-menus-switches)): sliders for the tool's own joints, such as a claw's jaws and rotor |
| **Simulate** | See below |

Boxes are fitted at the rest pose only. **Fit boxes** asks you to press **Rest pose** first.

![The wheel loader posed: front half steered, arm raised, colliders, rams and linkage following](../images/12-pose.png)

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
