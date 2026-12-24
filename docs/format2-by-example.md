# Format 2 by example

Every part of a format 2 mod, which of the developers' released examples shows it, and where to set it up in the Mod Suite. Open an example with **File → Open a built mod** (the examples ship with the developers' mod README, in its `examples` folder) and keep it beside your own machine: select the same unit in both and compare the forms.

| Example | What it is | Use it to learn |
|---|---|---|
| **flatbed_truck** | a road truck: a pickup with a flatbed | wheels on struts, the road drive, a seat and a passenger seat, a winch, a deck, tow rings, lamps, gauges, a driver on a steering wheel |
| **crawler_dozer** | a tracked machine | tracks and a hydrostatic drive, a blade that cuts, a lift and tilt, a grade hold, rig cylinders and hoses, lamp bars and a screen, track and pump voices |
| **articulated_hauler** | an articulated truck with a tipping bed | an articulation, bogies and rigid axles, a tailgate on chains, a container, steering and roll springs, the bed's voices |
| **wheel_loader** | a wheel loader and its bucket (two items) | a bracket and an attachment that hangs on it, an oscillating axle, the TP linkage and pinned rams, a servo grade hold, ram voices |

Whatever the example, a mod is the same four things: a `mod.toml` that lists its items, one `.toml` per item, the model (`.mesh`, with its rig, walk and far-copy files) and the sounds and scripts it names. Where this guide says "the **Drive** tab", it means the tab along the bottom of the Studio; "Properties" is the panel on the right that edits whatever you have selected. Every field is checked as you type; the **Checks** list names the rule a row still breaks.

The tables and keys are the developers' (their README is the reference for every range and default). This guide only says where to look and what to do.

---

## 1. The mod and its items

*Example: any `mod.toml`; `wheel_loader` for two items.*

A mod has an id, a name, a version and a list of items; each item is a machine with its own file. **Mod Info → Mod** holds the id, name, author and version (raise the version to update a Workshop upload). **Items → + Add item** adds a machine; the wheel loader's second item, `wheel_loader_bucket`, is an attachment that hangs on the first. If one item needs another mod, the mod lists it under `requires`.

Each item has an id (1 to 32 of `a-z 0-9 _`, starting with a letter, not ending in a digit) and a picture, `<item id>.jpg`, shown on the station's card.

## 2. Bodies, shapes and the hull

*Examples: all four. The truck has one body; the dozer three; the hauler three; the loader four.*

A **body** is one rigid piece. **Select a body in the Outliner** and use Properties: its `mass`, its `center_of_mass`, its collision **shapes** (boxes, or a profile for a curved face, up to 64 a body) and the model **part** that draws it. Only a body marked `hull` bears on the ground as a solid. A body's `drawn` can be `"joint"` so its model part is drawn where its joint stands it (the loader's arm and bracket).

* **Fit boxes to its parts** builds the shapes from the model.
* A body that **cuts** (the dozer's blade, the loader's bucket) has a `cut` with a `sharpness` and a `face`; a bucket's floor plate is a shape with `mouth`.

## 3. Joints and rams

*Examples: dozer (hinge, gimbal), hauler (articulation, bogie), loader (hinge, gimbal, articulation).*

A **joint** lets a body move against its parent: a **hinge** (turns), a **slider** (slides), a **gimbal** (up to four axes at one point) or an **articulation** (the hauler's and loader's hitch). A joint axis is moved by a **ram**, by a **steer** (articulation), or **set** by the script. A set axis can `read` another joint, as the loader's bracket does to stay level as the lift rises.

Where: **Joints & rams** tab: the table lists every axis and what moves it; select a joint to edit it. The **Pose** tab (bottom left) swings every joint with a slider so you can see the arc, with bodies, colliders and rig parts following, and moves a strut axle's wheels through their suspension travel.

* A ram needs a **pump** (the engine's hydraulics) and an `ask` signal from a control.
* `rate_deg` is the speed at a full lever; `relief` (or `force` × `lever`) the pressure limit; `float_relief` and `float_carry` the float positions; `yields` lets a load push the ram back.
* The loader's **bracket** curl ram carries what is pinned (`hung_reach`).

## 4. Signals, controls and the graph

*Examples: all four; open the signal graph.*

Units talk through signals named `unit.output`. A **control** (the player's lever, pedal, toggle, hold or press) is the usual source: the dozer has 11, the loader 12. **Signals** tab: the graph; drag from a dot onto another node to link. **Controls** tab and **Tools → Controls…**: names, kinds and the keyboard / gamepad / joystick bindings (click a binding and press the key).

A **filter** smooths or shapes a signal (the dozer's). Every required input that is empty is flagged.

## 5. Engine, pump and seat

*Examples: all four.*

Every machine you can sit in has a **seat**, an **engine** and (with rams) a **pump**. **Drive** tab: the seat (`eye`, which body, the chase-camera keys, and `face_between` / `tool_forward` / `cab_follow` for the loader's articulated cab) and the engine. The truck also has a **passenger seat**. An engine in a road-drive machine has no `power` and no governor (the road drive's `engine_torque` does that); in the others it has both.

## 6. Driving: tracks

*Example: crawler_dozer.*

**Drive → Tracks**: a `track_pair` (stations, spacing, radius, width) and a `hydrostatic_drive` reading a travel mix of the two sticks. The model's belts are drawn from the **rig file** (`[path]`, one `[[track]]` per shoe, `[[wheel]]` per track wheel, `[[cylinder]]` and `[[hose]]` for the hydraulics).

## 7. Driving: wheels

*Examples: truck (struts, road drive), hauler and loader (tyre mount, wheel drive, steer).*

**Drive → Wheels**: one `[wheels]` table (the shared tyre size, `keyed` grip) and an `[[axle]]` row for each axle: `body`, `z`, `track`, `mount` (`strut` or `tyre`), suspension and friction figures. Check the **suspension** switch in the View menu to see each strut's travel and each tyre's give.

* **Road drive** (the truck): the first axle steers, the rest are driven, gears picked from the speed.
* **Wheel drive** (hauler, loader): an engine through gears it picks itself, with a `[[steer]]` on an articulation and a `[[roll_spring]]`.
* **Bogies** (hauler): two axles on a walking beam.
* **Oscillating axle** (loader): `oscillate` on a tyre-mounted axle gives it a pin along the machine. It is not posed in the Studio: the axle stays a fixed pair of wheels.

## 8. Grade hold

*Examples: dozer (edge on the blade), loader (a servo on the pinned edge).*

A **grade hold** keeps a cutting edge on a surface. On the dozer a script moves the rams; on the loader the game's `servo` does (`edge = "pinned"`, with `drives` and `slows`).

## 9. Hitch, recovery points, rings, winch, deck

*Examples: all four (hitch, recovery); the truck (rings, winch, deck).*

**Drive → Hitch** and **Extras → Recovery points**: a hitch is a coupling point with a press control; a recovery point is a tow eye (`side`, `at`, `through`, `name`), and with **rings** it names a ring part the model draws. The truck's **winch** (a drum on its body, worked by a control's value) and **deck** (carries a loose dirt bike) are single tables. The viewport shows tow points and the hitch each with its own switch.

## 10. Containers and tailgates

*Example: articulated_hauler.*

The hauler's tipping bed is a `container` on a joint with a hopper shape; its `tailgate` has its own part, chains drawn from the rig file (`[[chain]]`) and voices from `bed_voice`.

## 11. The model and its rig

*Examples: all four. **Mod Info → This item → Model**.*

`[model]` names the packed `.mesh`, the axes it was built in, and the files that go with it. The Studio's exporter writes the `.mesh` for you from a Blender file; a built mod keeps its own.

* **Rig file rows** draw what moves off the bodies: `[[road_wheel]]` (a wheel at its hub), `[[rigid_axle]]`, `[[beam]]` (a walking beam or the oscillating axle), `[[pinned_ram]]` (a ram between two pins, no stretch), `[[cylinder]]` and `[[hose]]` (stretched), `[[posed]]`, `[[chain]]`, `[[driveshaft]]` and `[[tp_linkage]]`. Wheels are numbered by the order of the axle rows (the loader's front axle is wheel 0 even though it is on the second body).
* `frames` lists the bodies the rig rows refer to by number; `inside` parts are drawn only in the cab; `lit` parts glow; `leave_out` parts are never drawn (what a bracket's attachment draws for itself); `part_color` paints one part its own colour; `walk_bodies` re-maps a walk surface made for another machine.
* **Paint** tab: the paint areas the player can colour.
* Switch on **rigging** in the View menu to see the marks.

## 12. Lamps, gauges and the driver

*Examples: all (lamps, wipers, exhaust); the truck and hauler (warning light, tell-tales); the dozer (light bars, a screen).*

**Extras**: `[[lamp]]` (headlight, tail, marker, backup; the part, the point and its aim), `[wipers]`, `[exhaust]`, a `[warning_light]`, `[[tell_tale]]` lights, `[[key_fob]]` hanging objects, a `[[screen]]` and `[[light_bar]]` needles. The **Tools → Driver rigging…** window sets up the seated figure: hands and feet on named marks (`<part>_<mark>` in the model), a steering wheel rim, a shift lever, the figure's joint turns.

## 13. Sounds

*Examples: all four.*

**Audio** tab. Every machine has an `engine_voice`; the rest depend on the machine: `pump_voice`, `track_voice` and `klonk` (dozer), `horn`, `bed_voice` and `jolt_voice` (hauler), `drive_voice` (all), and the loader's `ram_voice` (a loop while a ram moves, by its speed) and a `klonk` with `pinned = true` for the bucket's wiggles and slams. The game takes mono 16-bit WAV, 8 to 96 kHz, up to 30 s and 4 MB a file.

## 14. Scripts and tuning

*Examples: every one has a `[tune]` and a script or two.*

**Tools → Scripts…**: **step** runs on the game that simulates the machine, **render** on every game that shows it, **cab** where the eye is in the cab. A script reads `tune.<name>` figures declared in `[tune]` (value, min, max); the Tune tab lists them and flags any a script reads but does not declare. Fields that hold JSON open in the Data tab.

## 15. An attachment and a bracket

*Example: wheel_loader and wheel_loader_bucket.*

A loader's **bracket** (`[bracket]`, **Drive** tab) names the bracket body, the curl ram, the lock switch signal, the hinge that lowers the arm and the shaft position; `takes` lists what the station may put on it. An **attachment** is its own item with `[hooks]` (where its ears hang) and, for a bucket, `[bucket]` (the load it carries); beside those it has only a name, a model, recovery points and its bodies. A loader's second item or a station may start with one pinned (`attachment`).

On a build before `6b14b4017d86` an attachment is one body. From that build on its first body, the root, is the one the lock holds, and it may have **more bodies on joints** with their own `[[ram]]`, `[[control]]` and `[scripts]`. It has no seat, engine, pump, lamps or cab script of its own: the carrier's seat and pump work its parts while it is pinned, so its rams name **no pump**, its controls have no select, and its step script runs on the carrier's game.

### A tool with parts on joints: the rock claw

*Example: crawler_excavator's third item, `crawler_excavator_claw` (`rock_claw.toml`).*

The claw is a tool of the S70 standard (`[s_pins]`, **Drive → Couplers and hooks**) of four bodies: the **frame** (the root, which carries the pins), the **rotor** that turns under it, and two **jaws** hinged on the rotor. Three joints (`turn`, `jaw_a`, `jaw_b`), three rams with no pump (the carrier's pump feeds them) and two controls make it move. In the editor:

* **Pose** has a slider for each joint (the jaws from 0 open to 63.63° closed) and the rotor's turn. The jaw rams follow: the rig file's `[[pinned_ram]]` rows use `rod_on` (a rod's pin rides the jaw, not the rotor the model hangs it from) and `along` (the ram rolls about the rotor's own axis).
* **Controls** (Tools → Controls…) shows each of its two controls as *follows* the game's own control (`like = "excavator.thumb"`, `like = "excavator.tiltrotator…"`): the claw then takes the keys, buttons and axes the player has for that game control, and their rebinding of it. **bind myself** gives it its own bindings instead. A control that follows a game control has no `key`, `pad` or `stick` of its own, and never follows a travel control (`machines.drive`, `machines.steer`).
* **`[catch]`** (Drive → Couplers and hooks) is the game claw's grip: `on` is the body a caught rock is welded to (the rotor), `jaws` the two jaw bodies, each hung on `on` by a hinge with a ram, and the four figures (`grip_s`, `grip_lead`, `bridge_m`, `squeeze_share`) and `mass` say when a rock counts as held. **View → Claw catch** draws what the game reads from the rows: each jaw's pin (its hinge), its belly and its tip (the corner of its boxes farthest from the pin), the line between the tips, and the weld point.
* **`stand_deg`** (`[s_pins]`): let go, the tool is turned this far about its frame's x before it stands on its lowest corner. The claw's 90 stands it upright on its teeth.
* No `[bucket]` is needed: a claw carries no load.

## 16. A towed machine, a machine with no seat, and posed parts

*Examples: tipping_trailer and wheeled_crusher.*

A **towed machine** has a **`[tow_eye]`** (Drive tab → Towing and tools): the eye the pin couples, how far off it still couples (`reach`, `reach_y`), how fast it is drawn on, and `like`, which of the game's trailers it counts as, so the pins that take that trailer take it. It has no seat and no tracks, and stands on one axle line (one axle, or one bogie's two) with the frame's origin on the ground under the middle of the line. Everything else is ordinary rows: the **drawbar is a box** in the frame's shapes; a **tipping bed** is a body on a hinge with a ram whose `pump` is `"outlets"` (the carrier's rear outlets work it while coupled); the tyres' brake is `[wheels] brake_torque`. The old `[drawbar]` table is gone: the game refuses an item that still has one. The editor rewrites such an item when it opens it on the staging build (a mod folder or a saved project): the eye stays in `[tow_eye]`, the drawbar becomes a box of the frame, the jack becomes the rows below with a short step script (`tow_jack.luau`), and a report says what was done (Mod Info → Conversion report). Nothing is saved until you save.

A **jack** is made of those rows too: a foot body on a **posed** slider (the `jack` of the tow eye names it) moved by a ram with `pump = "hand"` (a hand works it, no engine), asked by an axis control that stands on a **panel** at the crank, and a step script that winds it up once the trailer is coupled.

A **posed joint** (`posed = true` on a hinge, slider or gimbal) has no physics joint: its child is a **posed part**, shapes of the body it hangs from (its carrier), moved with its joint. It stands where its ram puts it and gives way to nothing, so a posed ram has no relief or load keys, and a posed body has no mass, friction or solver of its own: its carrier's are used. The wheeled crusher's four outriggers, legs and pads, and the trailer's jack foot, are posed. In the editor the Pose tab has a slider for each posed joint and the shapes and model parts follow.

A **machine with no seat** (the crusher) has no driver: its engine is started by a **`run`** signal instead of a seat (`run = "switch.value"`), and every control stands on a **`[[panel]]`**: a place on the machine (`at`, `reach`, `reach_up`) where a player on foot works some controls with Use. A control on a panel may have `needs` (a condition such as `engine.running` or `not switch.value`, so it works only while that stands) and `prompts` (what the caption says there). **View → Crusher rows** draws each panel with its reach.

The crusher's other rows work with a step script: **`[[value]]`** (a number the script sets, read by other rows as a signal, such as an engine's `revs`), **`[[belt]]`** (a conveyor whose loop is in the rig file), **`[[intake]]`** (a box that lays loose material on a belt), **`[[shaker]]`** (a box that makes the rocks in it jump), **`[[jaw]]`** (the rock jaw that takes a rock and chews it onto a belt), and **`[[loop_voice]]`** (a recording the render script plays round). A container may state its **own `hopper`** and a **`mouth`** that drains into an intake. The checker tells you which row has no step script, which belt has no loop in the rig file, which loop is not whole (it needs 3 segments, a "drive" support for the head pulley and a "plain" one for the tail, and stays within the README's limits), and which intake lays onto nothing. **View → Crusher rows** draws the belt's loop with its rollers (the head is marked) and the container's own hopper with its crown and load point.

## 17. Running gear: wheels, frames, tracks and a drivetrain

*Examples: running_gear (a half-track, a quad-track and a bogie carrier) and semi_trailer.*

Build `c0b48cb517ec` adds a second way to give a machine something to stand and drive on. An item uses one of two kinds, never both:

- **The older rows**, the game's own machines' undercarriages as bundles: `[[track_pair]]` with its `[[hydrostatic_drive]]`, `[wheels]` with `[[axle]]` and `[[bogie]]` and a `[[wheel_drive]]` or `[[road_drive]]`. A towed machine's `[tow_eye]` stands on these (a trailer on `[[wheel]]` rows is refused).
- **The running gear's rows**: `[[wheel]]`, `[[frame]]`, `[[track]]` and the drivetrain `[[motor]]`, `[[gear]]`, `[[diff]]`, `[[clutch]]`, `[[brake]]`. None names a kind of machine, so they combine freely: steer any wheel at its kingpin, several axles at different angles, walking beams and pendulum axles, tracks and tyres on one machine, track pods, any number of diffs, locks, boxes and brakes.

All of them are on the **Drive** tab (Running gear and Drivetrain); the view draws wheels (a ring pair on its mount, a strut drawn down to the hub), frames (origin and axis) and a track as a loop through its stations (**View → Wheels and tracks**), and the **Pose** tab has a slider for each moving frame, so you can see a kingpin steer or a pod pitch.

**A wheel** is one ground contact. It is `on` a body (that neither cuts nor bears, and is no posed part) or on a frame, at `at` in the item's frame at rest, with `radius` and `width`, and stands on a `strut` (`travel`, `freq`, `damping`) or a `tyre` (`freq`, `damping`, `rim_radius`), one of the two. The rest (friction, wear, tyre pressure, compaction) have the game's defaults. A wheel rolls along its mount's z and its strut runs down its mount's y, so a steered or cambered wheel is a wheel on a frame turned so.

**A frame** is only a place: fixed (`rot_deg`: a camber, a raked strut), turning about an axis (`turn = { axis, min_deg, max_deg }`) or sliding (`slide`), asked by a signal (`ask`, `rate`) or *free* (`free = { rate, friction }`: the ground's push on its wheels turns it, as a walking beam or an oscillating axle). One motion a frame; two motions are two frames, the second's `parent` the first. Every moving frame takes one of the machine's 32 state slots.

**A track** is a belt over a `path` of wheels, all on struts: the raised ones (a drive sprocket, an idler) meet rocks but not the soil. Its name is its shaft in the drivetrain.

**The drivetrain** is a tree of shafts from the engine down. A shaft is a plain name: a wheel's or a track's (where it ends), or a new name a row's `out` gives. `[[motor]]` puts the engine's torque on a shaft (a machine reverses on a negative throttle, no reverse gear); `[[gear]]` is one `ratio` or a box of `ratios` with a `select` (0 neutral) or, with none, a box that shifts itself; `[[diff]]` shares its `in` between two shafts (`limited_slip`, `lock`); `[[clutch]]` joins two shafts while `engage` is 0.5 or over; `[[brake]]` holds shafts (`on`) against turning, with an `unseated` share for a parking brake. A seat on `[[wheel]]` rows needs a `[[motor]]`; the motor's engine has no `power`, `governor` or `revs`.

**`like`**: every one of these rows may copy an earlier row of its own kind (`like = "front_left"`), its own keys winning key by key (a `strut` or `tyre` it states drops the other mount it would have copied). Both sides of a machine are written out: there is no mirror. The checker reads the copies before it checks.

The checker refuses what the game refuses: a `[[wheel]]` beside an older row, a frame, track or drivetrain row on an item with no wheels, a wheel that is a shaft's `in` (a wheel is a leaf), a wheel in a track's path used as a shaft (name the track), a shaft that is one row's `out` twice or that turns nothing, a drivetrain that comes back on itself, a free frame with no wheel under it, and ratios from a motor or a brake down to a wheel that multiply past 10000 to 1 either way. The Signals graph draws the shaft from each row to the next.

The scripts can read any output with `machine.signal("front_left.load")`; a manual box is a `[[value]]` the step script sets (the **Manual gearbox** template).

**A tractor with a fifth wheel** (`semi_trailer`): the tractor's `[[hitch]]` is a pin over its rear axle, and its step script rates both axle lines' springs for the trailer's nose with `machine.rate(machine.pin_load(), pin)` (the **Tractor unit** template). The semi-trailer's `[tow_eye]` stands high on its frame's nose and its `yaw_max_deg` may go to 170, so the tractor can turn under it. A towed machine may stand on any number of axle lines, and carry hydraulic functions beside the tip ram: a `[[ram]]` with `pump = "outlets"` and an `ask` (a support leg, a cover) worked by a `[[control]]` on no panel, which the carrier's seat works while it is coupled (the three-axle tipper in `tipping_trailer`).

## 18. Check, export and share

*Any example.*

**Export** tab: the checker's findings, the folder, the mesh packer (the Studio's own writer, or the developers' `mod_build.py`), and the walk surface and far copy (they need the developers' tools). The checker gives the same refusal reasons as the game. `dt-studio check <mod folder>` does the same from the command line. For the Steam Workshop the game does the publishing; the Studio does not. What to know when you export for it:

- The upload is exactly the files the game reads. Raise `version` in `mod.toml` to update your item; an update is refused if nothing changed or `version` is not higher.
- **A preview** is for a change that uses something only a newer game reads (a key a staging build added). The game's PUBLISH PREVIEW makes a second Workshop item of the same mod, "NAME (preview)", whose uploaded `mod.toml` starts with `needs_build = N` (N the build you publish from). Players on an older build see it inactive, "needs a newer game", and go on using your mod's own item. Raise `version` for the preview above your own item's, and when the change is ready for everyone, raise it again and update the mod's own item.
- **Do not write `needs_build` yourself.** The game writes it into the upload and leaves your folder alone; a preview of a mod that has it in its own `mod.toml` is refused. The Studio shows it in Mod Info (with a note) and warns if it is there. To play a preview you downloaded in your own mods folder, take it out.
- A first publish on a Steam beta branch (a staging build) reaches players of the default branch too, and their game refuses a mod that uses what only your build reads. Use PUBLISH PREVIEW to reach players of your build alone.
- Publishing writes `workshop.toml` into the mod folder: it is how the game updates the same item. Keep it with the folder; it is never uploaded, and no item, rig or walk file may be named that (the checker refuses it).
- The thumbnail and the card picture are the game's own, of the **first** `[[item]]` in `mod.toml`: put the machine you want shown first. A `.jpg` in the folder is ignored.
- The Workshop item is tagged "Vehicle mod" and "Mod format 2" and carries the mod's id; the game refuses a first publish if another account's public item already has that id.

## Which game build

The public build (**stable**, build `8bc760ee0dcf`) had everything up to the wheeled crusher drop; the newest (**staging**, build `778e4f870e24`) has the running gear, added in build `c0b48cb517ec` (section 17), so new projects ask which they are for and stable refuses what only staging reads. The newest build has planes, the S70 quick coupler and its tools, hoses, hinges that turn and the pump's shared power (the developers' excavator drop, example `crawler_excavator`), and towed trailers (now with a `[tow_eye]`), a container's `box` and `gate`, and a road drive's `range_box` (the drawbar drop, example `tipping_trailer`), and tools and attachments made of several bodies with their own joints, rams and controls, a claw's `[catch]`, `[s_pins] stand_deg`, a control's `like` and `[wheels] ride_damping` (the rock claw drop, build `6b14b4017d86`, example `crawler_excavator`'s claw), and machines with no seat worked from panels, posed parts, belts, intakes, shakers and a jaw, a container's own hopper and mouth, and Workshop previews (the wheeled crusher drop, build `8bc760ee0dcf`, example `wheeled_crusher`). Mod Info → Game build changes the choice at any time.
