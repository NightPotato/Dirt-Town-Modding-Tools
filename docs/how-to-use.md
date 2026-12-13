# Dirt Town Mod Suite: from a Blender file to a finished mod

This guide walks one machine from a `.blend` you already have to a mod folder Dirt Town can load. The screenshots are the developers' own released examples (the flatbed truck, crawler dozer, articulated hauler and wheel loader), so you can open the same machines and compare. For what each part of a format 2 mod does, and which example shows it, see **[Format 2 by example](format2-by-example.md)**.

> **What this tool checks, and what it cannot.** It applies the rules in the developers' mod README (mod format 2) and gives you the same refusal reasons before the game does. It cannot run the game, so how a machine *behaves* (its drive, hydraulics, sounds) is only known once you load it. Expect to go round the "export, load, adjust" loop a few times.

Contents

1. [What you need](#1-what-you-need)
2. [Start the program and set it up](#2-start-the-program-and-set-it-up)
3. [Open your Blender file](#3-open-your-blender-file)
4. [Find your way around](#4-find-your-way-around)
5. [Check the model is facing the right way](#5-check-the-model-is-facing-the-right-way)
6. [Bodies and the parts that ride them](#6-bodies-and-the-parts-that-ride-them)
7. [Collision shapes](#7-collision-shapes)
8. [Joints, rams and trying them out](#8-joints-rams-and-trying-them-out)
9. [Drive, controls and the signal graph](#9-drive-controls-and-the-signal-graph)
10. [Paint areas and colours](#10-paint-areas-and-colours)
11. [Sounds](#11-sounds)
12. [Scripts](#12-scripts)
13. [Mod details and more than one item](#13-mod-details-and-more-than-one-item)
14. [Check and export](#14-check-and-export)
15. [Try it in the game](#15-try-it-in-the-game)
16. [Saving your work](#16-saving-your-work)
17. [Shortcuts](#17-shortcuts)
18. [When something goes wrong](#18-when-something-goes-wrong)

---

## 1. What you need

| Need | Why |
|---|---|
| **Blender 3.6 or newer** | It reads your `.blend` and writes the mesh. The program runs it in the background; you never have to open it. |
| *Optional:* **the developers' tools folder** (`mod_build.py`, `mod_walk.py`, `mod_coarse.py`) | Not needed: this program packs the mesh itself. If you have the folder, the program uses its `mod_build.py` to pack (Automatic mode) and its other two scripts for the walk surface and far copy. It looks in a `tools` folder beside the program, in the folder named by the `DT_OFFICIAL_TOOLS` environment variable, and in the folder set under Settings; set it there once. |
| **`uv`, a C/C++ compiler and `make`** (optional) | Only for the two optional extras: the walk surface (`mod_walk.py`) and the far copy (`mod_coarse.py`). `nix develop` provides them. |
| The game | To try the result. |

Your model should already be built as parts you can name (a hull, an arm, a bucket ...) with the machine standing at rest. It does not need to be set up in any special way: this program is where you describe the machine.

## 2. Start the program and set it up

**Linux (with nix):** from the project folder run `./dt-studio.sh` (add a file to open it straight away: `./dt-studio.sh my_machine.blend`).
**Windows:** run `dt-studio-windows-x86_64.exe`.

The first time, open **Settings** (the gear at the top right) and check:

* **Blender**: left empty it is found on its own; if the program says it cannot find Blender, enter the path to the `blender` program.
* **Developers' tools** (optional): the folder that holds `mod_build.py`. The Export tab tells you what it found.

![The start screen: new vehicle, open a built mod, open a project, recent list](images/01-start.png)

The start screen is the project library: **New vehicle** (from a Blender file), **Open a built mod** (a `.zip` or a mod folder), **Open a project** (a `.dtproj` you saved), and a **Recent** list you can pin.

## 3. Open your Blender file

**New vehicle** (start screen, or File → New vehicle from .blend…) first asks which **game build** the vehicle is for, then which Blender file:

* **staging2**: the newest build. Everything the developers' latest README describes.
* **stable**: the public build. It lacks what only the newer README added (the road drive, passenger seats, the winch, the deck, tow rings, the seat's chase-camera keys, the tyres' friction keys, the driver's steering-wheel hands and shift lever, more than one cab hanging), so the editor does not offer those and the Checks list refuses them.

### A mod written for format 1, or a mod loader's package

**Open a built mod** (File menu, or the start screen) asks which game build the mod is for, then the mod: a `.zip`, a folder, or a **mod loader's package**. A loader's package keeps its own `mod.toml` (name, version, loader) on top and the real mod in a folder below it (`official/<id>/`); the program finds the real one by itself, whether you pick the zip, the outer folder or the inner one, so its model, scripts and sounds come with it.

A mod written for format 1 is opened like that too. The program **converts it to format 2 as it reads it** and shows a report, which stays available under **Mod Info → Conversion report…**. Nothing is saved or exported until you do it. The report has four parts:

* **Converted**: translated one to one: `[[body.box]]` is `shape`, `mesh` is `part`, `edge` is a `cut`, `[camera]` is the seat's chase keys, `[[joint]]`, `[[recovery]]`, `[mesh]`, `[paint]`, `[script]` and the controls (a control's `id` is now its name, its `name` its label).
* **Added so the machine still works**: format 1 had no table for these and format 2 insists on them: an engine for the seat, a pump for any ram, a travel mix for a tracked machine's stick, a press control and its signals for a hitch.
* **Converted, but read the note**: for example format 1 bodies bore on the ground as solids, and in format 2 only a body marked `hull` does.
* **Could not be converted**: mounts, buckets, intakes and outlets, cylinders, links and rockers (format 2 draws them from a rig file with a different layout), the sounds a script played, borrowed key bindings (`like`), wheel steering, and a ram worked by another machine's lever. Each says why and what to do.

The dialog also says whether the checker finds problems with the result. Of the developers' seven format 1 examples, the skid pallet, skid steer, tip and flat trailers, backhoe and snow blower convert into mods the format 2 checker accepts and that export. Passing the checker is not the same as keeping what the machine was: a trailer's *mounts* cannot be converted (format 2 has none), so what is left is a machine that no longer attaches to anything, and the report says so. The helicopter does not pass and needs rebuilding by hand (a seat with no tracks or wheels is not a format 2 machine). A conversion is a starting point: whether the machine *behaves* as it did is only known in the game.

You can change your mind about the game build any time under **Mod Info → Game build**; every item of the mod follows. The choice is saved with the project, and shows beside the name at the top ("Flatbed truck · stable"). What stable lacks was worked out by comparing the developers' two READMEs and the two builds' own text (`scripts/branch_profile.js`); a thing the build's text proves is staging2-only is certain, the rest rests on the README alone. `dt-studio check <mod> --branch stable` checks a finished mod the same way.

**To follow along without a Blender file**, use **Open a built mod** and pick one of the developers' examples (for example `examples/flatbed_truck`): its model, rig, scripts and sounds come with it, and every form in this guide is filled in.

Choose **New vehicle from a Blender file**, pick your `.blend`, and wait. Blender reads every mesh object and material in the background; a big file takes a minute. When it finishes the machine appears in the viewport with boxes, joints and points drawn over it.

![The flatbed truck opened: outliner, viewport, signal graph and properties](images/02-opened.png)

Opening a `.blend` runs **auto-setup**. It looks at your parts' names and shapes and builds a starter machine: bodies, a hull box, a seat, an engine, tracks or axles, controls and a drive, and for a loader the arm and bucket with their joints and rams. What it did and what it guessed is listed under **Mod Info → Model source**. Read those notes: the figures (masses, power, pivots) are *starting guesses*.

If the machine is the wrong kind (it built tracks for a wheeled truck), pick another starter with **Mod Info → Model source → Auto-setup…**. That rebuilds the item from the model, so do it before you start editing.

## 4. Find your way around

| Area | What it is |
|---|---|
| **Outliner** (left) | The bodies, with the joints, collision boxes and model parts that belong to each, then the machine's other units (controls, rams, engine ...). Click to select; right-click for actions; drag parts onto a body. The **Bodies** and **Units** headings fold away and unfold exactly as they were. |
| **Checks / Pose / Stats** (bottom left) | The findings of the checker; one slider per joint; and one statistic per line against the game's limits (mesh size, parts, shapes, mass, sounds). |
| **Viewport** (centre) | Orbit with the left mouse button, pan with the right (or Shift + left), zoom with the wheel. **F** frames the selection. At the top right: the camera (**Front, Back, Side, Top, Frame**), **Rest pose**, and the **View ▾** menu, which holds every switch (colours, boxes, joints & rams, cutting edge, fill, tow points, hitch, suspension, rigging, snapping, grid). At the bottom left: the **Move / Scale / Rotate** palette for whatever is selected. |
| **Bottom panel** | Tabs: **Signals** (the graph), **Audio**, **Paint**, **Joints & rams**, **Drive**, **Controls**, **Extras**. Collapse it with the arrow in its header. |
| **Properties / Mod Info / Export** (right) | **Properties** edits whatever you selected. **Mod Info** holds the mod's details, its items and the model's source. **Export** is the checker and the exporter. |
| **File / View / Tools** | File: library, open, save, export. View: hide any panel or reset the layout. Tools: the **Controls** window and the **Scripts** window. |

![The View menu open over the crawler dozer, with the cut face selected and the Move, Scale and Rotate palette at the bottom left](images/17-view-menu.png)

Drag the thin bars between panels to resize them; double-click a bar to reset it. The layout is remembered.

The coloured letters at the top of the viewport (`x left`, `y up`, `z front`) are the game's axes in the colours Blender uses: **red X, blue up, green front**. Positions you type into a form use the game's own frame, in metres: +x towards the machine's left, +y up, +z to its front.

## 5. Check the model is facing the right way

The game wants the machine's front along +z. Blender models usually face −Y. Open **Mod Info → Model source**:

* **front faces**: the Blender axis the front of your machine points along. The default (−Y) is Blender's front view. Auto-setup guesses from the tracks or tyres and says so in the notes.
* **scale** and **shift**: scale the whole model, or slide it. The model is placed with its origin on the ground at its centre; use shift if yours is not.
* **Re-read .blend**: after you save changes in Blender, press this to read the file again (your bodies and settings stay).

Look at the viewport: the front of the machine should sit toward the green `z front` axis. If it is backwards, change **front faces**.

## 6. Bodies and the parts that ride them

A **body** is a rigid piece the physics moves as one: a hull, an arm, a bucket. Every body except the first hangs from another on a **joint**. A **part** is a piece of your model (one Blender object); each part rides exactly one body.

**Put parts on a body, the quick way**

1. Select parts. Click one in the viewport (Ctrl+click adds), **Ctrl + drag** a box around whole parts (Shift adds), or click names in the Outliner. A bar appears over the viewport showing how many are selected.
2. Press **Assign to body ▾** and pick the body. Or right-click the selection and choose *Assign to <body>*. Or drag them onto a body in the Outliner.

![Four parts selected, with the selection bar](images/03-select-parts.png)

Other helpers on the selection bar and in the right-click menu: **Hide** (or press **H**; **Shift+H** isolates; **Alt+H** shows all), *Select all "name…"* to pick every part that starts the same way, *Select everything on this body*, and for a `.blend` project **Leave out** (leave an object out of the exported model).

**Make a new body**: press **+** at the top of the Outliner, or right-click in it, or use **New body** on the selection bar. Give it a name, say which body it hangs from, and how it moves (hinge or slider). If parts are selected, the boxes and the pivot are fitted to them: the pivot goes at the end of the parts nearest the parent. A body can also come with a control and a ram in one go (**Signals → + Moving body…**).

To remove a body, right-click it in the Outliner → **Delete body** (its joint and rams go with it).

## 7. Collision shapes

A body collides as a set of boxes, not as your mesh. Select a body in the Outliner to edit it in **Properties**.

![A body's properties](images/04-body-properties.png)

* **Fit boxes to its parts**: replaces the body's boxes with boxes fitted to the parts that ride it. Choose how many (an arm bent in the middle wants two or three) and which axis the arm bends about (x for a side view).
* **Move / Scale / Rotate** (the palette at the viewport's bottom left, or **W / E / R**) give you handles on the selected box: arrows to move it, a cube on each face to resize it (the opposite face stays put), a ring per axis to turn it. A tool is dimmed when the selection cannot do it: a joint can be moved and rotated (a ring turns its axis; Shift snaps to 15°), the cut face of a blade or bucket can be moved and scaled (its width, height and thickness), any other point can be moved.
* Click a box in the viewport or in the Outliner's list under the body. **Ctrl+D** duplicates it and **Delete** removes it.
* Overlapping boxes are allowed (up to 32 on a body) but they count twice towards the body's mass and centre of mass. Set `center_of_mass` and `inertia` yourself if that matters.

## 8. Joints, rams and trying them out

Select a joint in the Outliner (under its child body) or click its point in the viewport.

![A joint's properties](images/05-joint-properties.png)

* **Pick the pivot on the model** then click the model where the pin is; **Pivot ← selection** puts it in the middle of the selected parts. You can also drag the arrows.
* **axis**: the X / Y / Z buttons set the direction the joint turns about (or slides along); *flip* turns it the other way.
* **Try it** moves the joint in the viewport so you can see the arc. The **Pose** tab (bottom left) has a slider for every joint, one for each oscillating axle, and a suspension slider for each strut axle (with **full bump**, **mid-travel** and **full droop** buttons) that moves the wheels and their colliders through the strut's travel; **Rest pose** puts everything back. Bodies, their parts, their boxes and tow points all swing.
![The wheel loader posed: the front half steered 30 degrees and the arm raised, with its colliders, rams and linkage following](images/12-pose.png)

* **Viewport modes** (the **View ▾** menu at the top right): **boxes** (shapes, wheels, tracks, the seat eye), **joints & rams** (pivots, axes, stops and the rig cylinders' pins), **cutting edge** (a cutting body's edge line and its cut face, a bucket's lip), **fill** (a container's room, heap and load point; a bucket's load box, lip and spill-guard points), **tow points**, **hitch**, **suspension** and **rigging** each switch on and off by themselves. Every point they draw can be clicked and moved with the arrows; points win the click over the boxes around them.
* **Rigging** (View menu) is a preview of where everything is rigged: a labelled mark for each lamp (with an arrow for the way it shines), the exhaust mouth, wipers, seat eyes, key fobs, a bracket's shaft, an attachment's hook ears and the rig's cylinder pins, carried with the pose. Switch the boxes off to see only these.
![The rigging preview on the wheel loader: labelled marks for lamps, exhaust, wipers, seat and the rig's pins](images/13-rigging.png)

* Set `min_deg` / `max_deg` (a hinge's stops) in the form above. Zero is the pose your model is in.
* **Suspension** (the switch in the View menu; it also shows for an axle you select): for each **strut** axle, where the strut is fixed (the axle's `y`), the strut down to its longest, and ghost wheels at both ends of its travel (`suspension_min` to `suspension_max`); for each **tyre-mounted** axle, the tyre and the rim circle inside it, which is how far the tyre can give; for each **bogie**, the pivot between its two axles, the beam at rest and at either stop (`pitch_max_deg`). A few lines at the top of the viewport say the figures. It is drawn from the README's rule that a strut axle's `y` is where the strut is fixed to the body and the wheel hangs below it; where in that range the wheel rests is the game's spring, so the view shows the range, not the rest height.
* The **ram** that drives this joint is under it: its `rate_deg` is the joint's speed at a full lever, `relief` is the hydraulic pressure limit.

The **Joints & rams** tab at the bottom lists every ram with the time it takes to travel its whole stroke.

## 9. Drive, controls and the signal graph

Everything the machine does is a chain of units that read each other's outputs as **signals** named `unit.output`: a control (`lift.value`) feeds a ram's `ask`; a mix (`travel_mix.left`) feeds the drive; the drive moves the tracks.

Select any unit and look at **Connections** in Properties: what it **reads** and what **feeds** from it. Click a name to jump to that unit; ✕ disconnects an input. A required input that is empty is flagged.

The **Drive** tab opens with *How the drive is wired*: the seat, engine, drive and tracks (or axles) with their connections, so a missing link is easy to spot.

![The drive tab](images/07-drive.png)

**The signal graph** (bottom panel, **Signals**) draws all of it. It is an editor:

![The articulated hauler's signal graph](images/14-signals.png)


* drag a node to move it (it snaps to a grid; the **snap** switch turns that off; **Auto layout** forgets your arrangement);
* **right-click the background, or press Space** over the graph, to add a unit (control, engine, ram, hitch ...);
* **drag from the dot on one node's edge onto another node** to link them; a menu lists the inputs of the target that take it (for example `ask ← lift.value`);
* right-click a line to disconnect it, or a node to edit or delete it.

### Trucks and other road machines

A machine on wheels has two kinds of drive. The **wheel drive** is the loader's and hauler's: an engine turns the axles through gears it picks itself. The **road drive** (Drive tab → *Road drive* → **+ Add**) is the game truck's: the *first* axle steers (both wheels at one angle, up to `steer_max_deg`), the axles behind it are driven, and the gear is chosen off the speed. A machine has one drive, never two.

* A road drive reads the **axles in the file's order**: the steered one first, then the driven ones. They must be the machine's first axles (body by body, each body's axles in the order they are listed); **+ Add** fills them in for you.
* Its engine has **no `power` and no governor**: the push is the road drive's own `engine_torque` through the `gear_ratios`. Adding a road drive removes those two keys from the engine, and the check refuses them if you put them back.
* Wire its inputs like any unit: `throttle` from the drive control, `brake`, `park` (the handbrake) and `steer`. It publishes `speed`, `load`, `brake` and `pedal`.
* A driver on a steering wheel (**Extras → Driver → + Steering wheel rim**) needs a road drive: the wheel turns with its steer and the hands go over it. A shift lever can be given to the right hand.

![The Extras tab of the wheel loader: its bracket, and the other single-table extras](images/16-extras.png)

Other rows the truck uses, all under **Drive** and **Extras**: **Passenger seats** (up to 32, one by the window with `sill`), a **Winch** (a drum on the first body, worked by a control's value), a **Deck** that carries a loose dirt bike, **Tow rings** on recovery points that name a ring part, and up to eight things hanging in the cab (a key fob, shoulder belts). The seat also takes the chase-camera keys (`chase_set`, `chase_speed_full` ...). The ranges and rules are the developers'; every one is checked, so the **Checks** list tells you what a row still needs.

### Controls: what the player presses

**Tools → Controls…** opens the Controls window: one row per control with its keyboard & mouse, gamepad and joystick/wheel bindings.

![The Controls window](images/08-controls-window.png)

*Click a binding and press what should drive it.* You are prompted step by step:

* a **lever** (axis) asks for the key for its positive end, then its negative end, and writes `"plus / minus"` (for example `PageUp / PageDown`); on a gamepad push a stick or trigger toward the positive end and it writes `RS y` or `-RS y` (a `-` turns the direction round);
* a **hold**, **press** or **toggle** takes one input;
* on the keyboard you can hold Shift, Ctrl or Alt first for a combination (`Left Shift + W`); click the dashed box to bind a mouse button;
* for a joystick or wheel, pick the device (left, right, wheel, pedals ...) in the prompt, then move the axis or press the button;
* you can also type a binding instead.

With **keep prompting for the next input** on, it moves on to the next empty binding by itself; **Esc** or **Cancel** stops. Press a button on a gamepad once so the browser notices it. Rows can be reordered (the order is the control channel order, 32 at most), renamed and given new ends. Binding texts follow the game's README, and a text the game cannot read leaves that device unbound.

### Rigging the driver

**Tools → Driver rigging…** sets up the figure the game draws in the seat. It needs a model and a seat. A hand or foot is sent to a **mark**: an empty node of the model named `<part>_<mark>` (the steering wheel's `cab_wheel_grip_l`, a pedal's `cab_pedal_brake_pad`). The window has:

* **Detect from the model** (or *Create the driver from the model* when there is none): finds the usual marks by their names, the wheel's `grip_l` / `grip_r` (or its `knob`), levers and sticks with a `grip` or `knob`, pedals with a `pad`, a shifter, and picks the clip from the drive the machine has. Run on the developers' three examples (dozer, hauler, truck) it rebuilds their hand-written drivers exactly, apart from the rim's figures, which are tuned by hand.
* **The figure**: seat, clip, and the part it sits on. **Hands**: a part and a mark each, *spinner* and *ball*, and the right hand's **shift lever**. **Feet**: resting on the floor, or a pedal and a mark, with an optional crossing to a second pedal. **Steering wheel rim**: both hands on the rim, with the main figures (**All the rim's figures…** opens the rest). **Joint turns**: the figure's own joints (an arm, a thumb), degrees about x, y, z.
* **What the model has**: every target with a tick or the reason it fails (no such part, or no such mark and the node to add), and each one drawn as a coloured dot in the viewport while the window is open (left hand blue, right hand cyan, feet green and yellow, a crossing orange, the shift lever purple; switch it off in the window).

The checker makes the same test: a hand or foot whose part or mark the model lacks is an error naming the node to add.

## 10. Paint areas and colours

The game has no textures. Every material is in a **slot** (paint, trim, rubber, steel ...), and a **paint area** is a colour the player can repaint. Materials in the same area change together.

* Select parts and press **Paint area ▾** on the selection bar: pick an area, or **New area…**. The materials those parts use go in that area (and are made paint-slot materials). A note tells you how many other parts share those materials. *Not paintable* takes them out of the area again.
* The **Paint** tab lists the areas with their colours and every material with its slot and area. The **Colour under slots** setting decides which materials keep their Blender colour as vertex colour.
* A model has at most 32 areas.

![The Paint tab](images/06-paint.png)

## 11. Sounds

The **Audio** tab is the one place for sound. Two columns:

![The Audio tab on the crawler dozer: its voices and sound files](images/15-audio.png)

* **Voices** (left): the engine's loops and start, the pump, tracks, klonks, horn, bed, jolt and drive voices. Add a row for each source and fill in its settings.
* **Sound files** (right): every file the voices use, with its length, size and a waveform, a **play** button (the program plays it through your system's own audio player: `pw-play`, `paplay` or `aplay` on Linux, Windows' sound player, `afplay` on a Mac; a long or studio-quality file plays as its first 30 s in mono, which is all the game plays), **Replace…** / **Assign…** from disk, a drop-down of sounds already in the mod, and totals against the limits.

The game takes **mono, 16-bit PCM WAV, 8 to 96 kHz, 0.05 to 30 s, up to 4 MB a file, 64 files and 16 MB in all**. A file that is stereo, 24-bit or float shows what is wrong and a **Convert to game format** button that writes a fixed copy next to the original.

## 12. Scripts

**Tools → Scripts…** opens the script editor: three tabs for the three entry points (**Step**, **Cab**, **Render**). Each tab shows the file, a plain text editor with line numbers, the cursor position and the size against the 64 KB limit, and a hint when the file lacks its function (a step script needs `function step(dt)`, and so on).

![The Scripts window](images/09-scripts-window.png)

The text is coloured as Luau (comments, strings, numbers, keywords, built-ins such as `machine`, and function names), and dragging the window is smooth because it moves as one layer.

The window has two more tabs beside the three scripts:

* **Tune**: the item's tuning figures, the numbers a script reads as `tune.<name>`. Each is a row of *name, value, min, max* (min and max are what a tuning slider would span; the value must lie between them). Under the table, **What the scripts read** lists every `tune.<name>` your scripts use and flags one the item does not declare: the game stops a script at the first read of a figure that is not there. **Add the missing figures** declares them in one click. In the Step, Cab and Render editors a declared figure is coloured and an undeclared one is underlined in red, with an **Add … to Tune** button under the editor.
* **Data**: every field that holds JSON (a governor, a seat's spring, a driver's hands, a drive's gears, the whole tuning table ...) opened in the same kind of editor, with line numbers and JSON colouring. Pick the field at the top. What you type is applied as soon as it is valid JSON; while it is not, the status says where it stops (line and column) and the item keeps its last good value. **Format** lays it out neatly, **Remove key** drops it, and **+ add a JSON field…** adds one that is not there yet. The same editor opens from the **⤢** button beside any such field in the panels.

*Create the … script* makes the file from a small template. Your edits live in the project and are written into the exported mod; the original file is never changed. **Reload from file** drops your edits; **Remove** stops using the script.

## 13. Mod details and more than one item

The **Mod Info** tab (right) has everything about the mod itself and about the selected item.

![Mod Info](images/10-mod-info.png)

* **Mod**: id, name, author, version. Shared by every item in the mod.
* **Items**: one mod can hold several machines. **+ Add item** adds a blank item, one made **from the selected parts** (the same model with just those parts as one body; also in the Outliner's right-click menu and the selection bar's **New item**), a Blender file, or all the items of another built mod; click an item to edit it (its model is kept in memory so switching is instant); ✕ removes one. Every item needs its own id. Export writes all of them and one `mod.toml` that lists them.
* **This item**: its name (shown at the station), its id (the files are named after it), and its **Model** settings (the mesh file name, the paint colours, the rig, walk and far-copy files).
* **Model source**: the front axis, scale, shift, *Re-read .blend* and *Auto-setup…* from section 5.

## 14. Check and export

Open the **Export** tab (right). The top shows the checker: **all checks pass**, or each problem with the place it is in; click one to jump to it. The same findings are always in the **Checks** panel at the bottom left. An error stops the export.

![The Export tab](images/11-export.png)

Pick the folder to write the mod into (it defaults to `<name>-DT` beside your `.blend`) and the options:

| Option | What it does |
|---|---|
| **Mesh packer** | **Automatic** (the default) uses the developers' `mod_build.py` when it is on this computer, and this program's own writer otherwise. **Built-in writer** always uses the program's own. **Developers' tools** (offered only when they are found) always uses theirs and refuses if they vanish. Either packer refuses a model the game would refuse, with the reason; closed pieces wound inside out are turned round automatically. For the test model both give byte-identical meshes. |
| **Make the walk surface** | Only offered when the developers' tools and `uv` are present. Runs `mod_walk.py`: lets a player on foot stand on the machine. |
| **Make the far copy** | Only offered when the developers' tools and `uv` are present. Runs `mod_coarse.py`: a cheaper model for distance. Needs `uv` and a C++ compiler. It is made again whenever the mesh changes, because the game refuses a far copy made from another mesh. |
| **Keep the GLB** | Leaves the intermediate `.glb` beside the mesh. |

Press **Export mod**. The log lists what was written: `mod.toml`, the item's `.toml`, the `.mesh`, any sounds, scripts and extra files. Check the log for warnings.

You can also check a finished folder from the command line: `dt-studio check <mod folder>`. An AI coding agent can do the same, and look up the schema, through `dt-studio mcp` (see [Using the Mod Suite from AI coding agents](agents-and-mcp.md)).

## 15. Try it in the game

Copy the exported folder into the game's mods folder and start the game. If the mod is refused, the Mods page and the game's log say which line and why; read that line, fix it in the editor, export again. The editor reproduces the documented rules, but the game reports one problem per launch, so a few rounds are normal.

## 16. Saving your work

**File → Save project** (`Ctrl+S`) writes a `.dtproj` that keeps everything you set up (every item, your bodies, bindings, script edits, graph layout). **Save project as…** picks a new name. Open it again from the library. A project is *not* the mod: always **Export** to produce the folder the game loads.

## 17. Shortcuts

| Keys | Does |
|---|---|
| `Ctrl+S` / `Ctrl+Shift+S` / `Ctrl+O` | Save / save as / open the library |
| `F` | Frame the selection (or everything) |
| `Esc` | Clear the selection |
| **Ctrl + drag** in the viewport | Box select (Shift adds) |
| `H` / `Shift+H` / `Alt+H` | Hide the selection / isolate it / show everything |
| `W` `E` `R` | Move, scale, rotate handles on the selected box, cut face or joint |
| `Delete` / `Ctrl+D` | Delete / duplicate the selected box |
| `Ctrl+Z` / `Ctrl+Shift+Z` (or `Ctrl+Y`) | Undo / redo (Edit menu). Inside a text box they undo typing instead. |
| `Space` over the graph | Add a unit where the mouse is |
| `↑` `↓` `Home` `End` in the Outliner | Move the selection; `←` `→` close and open a body |
| Right-click | Context menus in the viewport, Outliner and graph |

## 18. When something goes wrong

| Symptom | Try |
|---|---|
| "Blender was not found" | Set its path under Settings. |
| "You chose the developers' packer, but their tools were not found" | Set the folder that holds `mod_build.py` under Settings, or set **Mesh packer** to Automatic or Built-in writer under Export. |
| The machine is backwards or sideways | Section 5: change **front faces**. |
| The packer says a piece is wound inside out | It is turned round automatically; if it still complains, the piece has flipped faces inside the same object: fix the normals in Blender. |
| A body's parts do not move with its joint in the Pose tab | They ride another body: select them and **Assign to body**. |
| Parts missing from the Outliner | A `.blend` object hidden in Blender starts out *left out*: look under "Left out of the model" and drag it onto a body. |
| The mesh is over 16 MB | The export log shows its size (the Stats tab shows it for a mod you opened). Remove parts you do not need, or lower detail in Blender. |
| A mistake you cannot find | **Edit → Undo** steps back through your edits (how many it keeps is **Settings → Undo steps**). |
| A long parts list is slow to scroll | It is drawn a window at a time, so thousands of parts are fine. **Settings → Outliner** can hide the *Left out of the model* section entirely. |
| A sound is refused | Audio tab: use **Convert to game format**. |
| Walk surface or far copy "skipped" | Install `uv` (and a C++ compiler for the far copy), or run inside `nix develop`. |
| The check says a name is not an id | Ids are 1 to 32 of `a-z 0-9 _`, starting with a letter, not ending in `_` or a digit. |

If you change your Blender file later, save it in Blender and press **Mod Info → Re-read .blend**; bodies and settings stay, parts keep their assignments by name.
