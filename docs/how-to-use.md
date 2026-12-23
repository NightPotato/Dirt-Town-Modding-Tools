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

**Linux:** download `dt-studio-linux-x86_64.AppImage` (or the plain `dt-studio-linux-x86_64`) from the releases page, `chmod +x` it and run it. Add a file to open it straight away: `./dt-studio-linux-x86_64.AppImage my_machine.blend`. From source: `cargo run --release -- my_machine.blend`.
**Windows:** run `dt-studio-windows-x86_64.exe`. Nothing else has to be installed.

The first time, open **Settings** (the gear at the top right) and check:

* **Blender**: left empty it is found on its own; if the program says it cannot find Blender, enter the path to the `blender` program.
* **Developers' tools** (optional): the folder that holds `mod_build.py`. The Export tab tells you what it found.
* **Updates**: the program asks GitHub for a newer version a moment after it starts; the same setting turns that off. **File → Check for updates…** asks on demand.

![The start screen: open a file, and the list of what you opened lately](images/01-start.png)

The start screen has **Open…** (a `.blend`, a `.dtproj` project, a `.zip` or a mod folder) and a **Recent** list. The **File** menu also has **Project library…** (the same list in a window), **New vehicle from .blend…** and **Open a built mod…**, which ask which game build the vehicle is for first. You can drop a `.blend`, `.dtproj`, `.zip` or mod folder onto the window to open it; a second project opens beside the first, as another tab above the viewport.

## 3. Open your Blender file

**File → New vehicle from .blend…** first asks which **game build** the vehicle is for, then which Blender file:

* **staging**: the newest build. Everything the developers' latest README describes, the excavator and drawbar drops included: `[[plane]]`, the S70 `[coupler]` and its `[s_pins]` tools, `[[hose]]`s, hinges that `turns`, the pump's shared `power`, and a towed trailer's `[tow_eye]` with a container's `box` and `gate`, and an attachment or tool with several bodies on joints, a `[catch]`, `stand_deg`, a control's `like` and `ride_damping` (the rock claw drop), and machines with no seat worked from `[[panel]]`s, posed parts, belts, intakes, shakers and a jaw (the wheeled crusher drop).
* **stable**: the public build (`8bc760ee0dcf`). It lacks what only the newest README added (the running gear's rows `[[wheel]]`, `[[frame]]`, `[[track]]` and the drivetrain, a towed machine on several axle lines, a tow eye's yaw past 89 degrees), so the editor refuses those and does not offer them. The two builds were one for a while, and become one again when the public build catches up; then the choice is hidden.

### A mod written for format 1, or a mod loader's package

**Open a built mod** (File menu) asks which game build the mod is for, then the mod: a `.zip`, a folder, or a **mod loader's package**. A loader's package keeps its own `mod.toml` (name, version, loader) on top and the real mod in a folder below it (`official/<id>/`); the program finds the real one by itself, whether you pick the zip, the outer folder or the inner one, so its model, scripts and sounds come with it.

A mod written for format 1 is opened like that too. The program **converts it to format 2 as it reads it** and shows a report, which stays available under **Mod Info → Conversion report…**. Nothing is saved or exported until you do it. The report has four parts:

* **Converted**: translated one to one: `[[body.box]]` is `shape`, `mesh` is `part`, `edge` is a `cut`, `[camera]` is the seat's chase keys, `[[joint]]`, `[[recovery]]`, `[mesh]`, `[paint]`, `[script]` and the controls (a control's `id` is now its name, its `name` its label).
* **Added so the machine still works**: format 1 had no table for these and format 2 insists on them: an engine for the seat, a pump for any ram, a travel mix for a tracked machine's stick, a press control and its signals for a hitch.
* **Converted, but read the note**: for example format 1 bodies bore on the ground as solids, and in format 2 only a body marked `hull` does.
* **Could not be converted**: mounts, buckets, intakes and outlets, cylinders, links and rockers (format 2 draws them from a rig file with a different layout), the sounds a script played, borrowed key bindings (`like`), wheel steering, and a ram worked by another machine's lever. Each says why and what to do.

The dialog also says whether the checker finds problems with the result. Of the developers' seven format 1 examples, the skid pallet, skid steer, tip and flat trailers, backhoe and snow blower convert into mods the format 2 checker accepts and that export. Passing the checker is not the same as keeping what the machine was: a trailer's *mounts* cannot be converted (format 2 has none), so what is left is a machine that no longer attaches to anything, and the report says so. The helicopter does not pass and needs rebuilding by hand (a seat with no tracks or wheels is not a format 2 machine). A conversion is a starting point: whether the machine *behaves* as it did is only known in the game.

You can change your mind about the game build any time under **Mod Info → Game build**; every item of the mod follows. `dt-studio check <mod> --branch stable` checks a mod for the public build.

**To follow along without a Blender file**, use **Open a built mod** and pick one of the developers' examples (for example `examples/flatbed_truck`): its model, rig, scripts and sounds come with it, and every form in this guide is filled in.

Choose **New vehicle from a Blender file**, pick your `.blend`, and wait. Blender reads every mesh object and material in the background; a big file takes a minute. When it finishes the machine appears in the viewport with boxes, joints and points drawn over it.

![The flatbed truck opened: outliner, viewport, signal graph and properties](images/02-opened.png)

Opening a `.blend` runs **auto-setup**. It looks at your parts' names and shapes and builds a starter machine: bodies, a hull box, a seat, an engine, tracks or axles, controls and a drive, and for a loader the arm and bucket with their joints and rams. What it did and what it guessed is listed under **Mod Info → Model source**. Read those notes: the figures (masses, power, pivots) are *starting guesses*.

If the machine is the wrong kind (it built tracks for a wheeled truck), pick another starter with **Mod Info → Model source → Auto-setup…**. That rebuilds the item from the model, so do it before you start editing.

## 4. Find your way around

| Area | What it is |
|---|---|
| **Outliner** (left) | **Bodies**, each with its joints, collision boxes and the model parts that ride it; **Left out of the model** (a `.blend`'s objects that are not in the machine); then **Units** (controls, rams, engine ...). Click to select; **Ctrl+click** adds; right-click for actions; drag parts onto a body. The **Bodies** and **Units** headings fold away. The filter box narrows the parts. |
| **Checks / Pose / Stats** (bottom left) | The findings of the checker (click one to jump to it); one slider per joint axis and per strut axle; and one statistic per line against the game's limits (mesh size, parts, shapes, sounds). |
| **Viewport** (centre) | Orbit with the left mouse button, pan with the right (or middle), zoom with the wheel. **F** frames everything. **Shift + drag** draws a selection rectangle (with Ctrl it adds). The bar at the top right has the camera (**Front, Back, Side, Top, Frame**) and a **View** menu with what the view shows. |
| **Bottom panel** | Tabs: **Signals** (the graph), **Audio**, **Paint**, **Joints**, **Drive**, **Controls**, **Extras**. Collapse it with the arrow at its right. |
| **Properties / Mod Info / Export** (right) | **Properties** edits whatever you selected. **Mod Info** holds the mod's details, its items and the model's source. **Export** is the checker and the exporter. |
| **File / Edit / View / Tools** | File: open, library, new vehicle, save, export, settings, updates. Edit: undo and redo. View: show or hide the Outliner, Properties and Bottom panel, **Reset layout**, and the view switches below. Tools: the **Scripts**, **Controls** and **Driver rigging** windows. |

![The View menu open over the crawler dozer](images/17-view-menu.png)

The **View** switches decide what is drawn over the model: **collision shapes**, **joints**, **joint travel and rams**, **wheels and tracks**, **seat eye and hitch** (also the marks, the empty nodes of the model, as purple dots), **tow points**, the **grid**, and the model's **colours**: *Painted* (what the mod will have), *Original* (the Blender colours) or *By body* (each part in the colour of the body it rides). A `.blend`'s left-out objects are hidden unless you switch them on.

**Tool on the machine** (View menu, for a machine with an S70 `[coupler]` or a loader `[bracket]`): pick another item of the same mod, such as the excavator's digging bucket or its rock claw, and it is drawn pinned on the machine with its own model. It moves with the machine's pose, and the **Pose** tab gets a "Tool: <name>" group at the bottom with sliders for the tool's own joints (the claw's jaws and rotor, and its let-go turn). A tool is placed by its `[s_pins]` on the S70 seats (the bucket lands where the excavator's own model draws it), an attachment by its `[hooks]` on the bracket's shaft. Click the tool in the view to highlight it: Properties then shows a card with *Open this item* (switch to the tool's own item) and *Take it off*. **Attached tool** is the older switch: it draws the parts the machine's own model leaves out for its bucket.

Drag the edge of the right or the left panel to resize it. The coloured letters at the top of the viewport (`x left`, `y up`, `z front`) are the game's axes in the colours Blender uses: **red X, blue up, green front**. Positions you type into a form use the game's own frame, in metres: +x towards the machine's left, +y up, +z to its front.

## 5. Check the model is facing the right way

The game wants the machine's front along +z. Blender models usually face −Y. Open **Mod Info → Model source**:

* **front faces**: the Blender axis the front of your machine points along. The default (−Y) is Blender's front view. Auto-setup guesses from the tracks or tyres and says so in the notes.
* **scale** and **shift**: scale the whole model, or slide it. The model is placed with its origin on the ground at its centre; use shift if yours is not.
* **Re-read .blend**: after you save changes in Blender, press this to read the file again (your bodies and settings stay).

Look at the viewport: the front of the machine should sit toward the green `z front` axis. If it is backwards, change **front faces**.

## 6. Bodies and the parts that ride them

A **body** is a rigid piece the physics moves as one: a hull, an arm, a bucket. Every body except the first hangs from another on a **joint**. A **part** is a piece of your model (one Blender object); each part rides exactly one body.

**Renaming.** Rename a body, joint, ram, engine, control or the like and everything that named it follows: the joints that hang from a body, a ram's joint, the signals that read a control (`lever.value`), a panel's controls, the part binds. A line in the status bar says how many references moved. A script that names the row in a call such as `machine.ram("lift_ram")` or `machine.joint("lift.y")` is changed too (an item's scripts that are not yet loaded into the project, and names written anywhere else in a script, are not: search for the old name).

**Hide things in the view.** Right-click a body in the Outliner: *Hide its collision shapes* leaves its boxes undrawn, *Hide its parts* hides the model parts that ride it (*Show all parts* in the View menu brings parts back).

**Put parts on a body, the quick way**

1. Select parts. Click one in the viewport (Ctrl+click adds), **Shift + drag** a rectangle round several, or click their names in the Outliner (Ctrl+click adds).
2. Pick the body: in **Properties** use **Ride a body** and **Bind selected**; or right-click a selected part and choose **Move to <body>**; or drag the parts onto a body in the Outliner.

![Several parts selected, with their list and what they ride](images/03-select-parts.png)

The Properties panel lists what is selected and which body each part rides. For a `.blend` project it also has **Model part**: **Assign to part** puts the objects in one of the model's parts, **Leave out** takes them out of the exported model. The right-click menu also has *Select all with a similar name*, **Hide** (the **H** key hides the selection, **Shift+H** isolates it, **Alt+H** shows everything) and **New body / New item from these parts…**.

**Make a new body**: right-click **Bodies** (or an empty place in the Outliner), or use **New body from these parts…** in Properties. Give it a name, say which body it hangs from and how it moves (hinge or slider). If parts are selected, a box is fitted to them and the pivot is put at the end of the parts nearest the parent, and the parts move onto the new body. Without a body to hang from it is the root body.

To remove a body, right-click it in the Outliner → **Delete body** (its joints and the rams on them go with it).

Parts that come out of a mod already built are on the bodies the mod's own files name (the rig file decides for the parts it lays out), so you will usually only need this for a `.blend`.

## 7. Collision shapes

A body collides as a set of boxes, not as your mesh. Click a body in the Outliner to edit it in **Properties**.

![A body's properties](images/04-body-properties.png)

* **Fit boxes** (under *Shape tools* at the bottom of the body's form) replaces the body's boxes with boxes fitted to the parts that ride it. Choose how many (an arm bent in the middle wants two or three) and which axis the arm bends about (x for a side view).
* Click a box's row in the Outliner, or its edge in the viewport (with the body selected), and the toolbar **Move / Size / Rotate** appears: arrows to move it, a handle on each face to resize it (the opposite face stays put), a ring per axis to turn it. **Shift** snaps. In Properties, **Duplicate** and **Remove** act on it, and **Shape ← selected parts** sets it to the box round the selected parts.
* The fields of every box (size, position, turn, and the other shape kinds the game has) are in the body's form above the tools.
* Overlapping boxes are allowed (up to 32 on a body) but they count twice towards the body's mass and centre of mass. Set `center_of_mass` and `inertia` yourself if that matters.

**Snapping.** Dragging a box (its centre handle or a face handle) snaps a face to a face of another box that stands within 3 cm; hold Alt to drag without it, Shift for a 5 cm grid.

**Mass and balance.** View → Mass and balance draws each body's centre of mass as a dot sized by its kilograms, and the whole machine's centre with a line down to the ground and its figures (bodies only: wheels and a carried load are not counted).

## 8. Joints, rams and trying them out

Select a joint in the Outliner (under its child body), in the signal graph, or by clicking its point in the viewport.

Posed machines can be edited where the pose stands: select and drag shapes, joint handles and pivots, seat eyes and the like at the pose (not while *Simulate* is on). Rows with no body of their own (lamps and so on) wait for the rest pose.

The Pose tab (left, under the outliner) has a row of buttons for a machine with posed joints, such as the crusher's legs and pads or a trailer's jack: *At start* (pads level, jack wound in), *Lowest* and *Highest*.

**New items.** *Mod Info → New item → From the selected parts* can start with a flap on a hinge or two jaws on hinges (a claw), each with its control and ram; the jaws' hinges turn in opposite directions, as a claw's `[catch]` needs.

![A joint's properties](images/05-joint-properties.png)

* **Pick the pivot on the model**: the target button beside the *At* field, then click the model where the pin is. **Pivot ← selected parts** puts it in the middle of the selected parts. You can also drag the arrows (select the joint, then drag one).
* **Axis**: the X / −X / Y / −Y / Z / −Z buttons set the direction the joint turns about (or slides along); *flip* turns it the other way. The selected joint also shows a handle at the tip of its axis and one at each end of its travel: drag them.
* Set `min_deg` / `max_deg` (a hinge's stops) in the form, or drag the two end handles. Zero is the pose your model is in.
* **Try it**: the **Pose** tab (bottom left) has a slider for every joint axis and for each strut axle's suspension (with **Full bump**, **Mid-travel** and **Full droop** buttons); **Rest pose** puts everything back. Bodies, their parts, their boxes, the rams, rocker links and driveshafts of the rig file and the tow points all follow. Double-click a slider to zero it.

![The wheel loader posed: the front half steered and the arm raised, with its colliders, rams and linkage following](images/12-pose.png)

* The **ram** that drives a joint is its own row: its `rate_deg` is the joint's speed at a full lever, `relief` is the hydraulic pressure limit. Each ram is drawn between its two pins with its barrel and rod; the **Joints** tab lists them with the time each takes to travel its whole stroke.
* The **View** menu's switches show or hide the drawings; the model's marks (the empty nodes named like `<part>_grip`) are the purple dots, drawn with *Seat eye and hitch*. Click one to see its place.

## 9. Drive, controls and the signal graph

Everything the machine does is a chain of units that read each other's outputs as **signals** named `unit.output`: a control (`lift.value`) feeds a ram's `ask`; a mix (`travel_mix.left`) feeds the drive; the drive moves the tracks.

Click a unit in the graph (or under **Units** in the Outliner) and its fields appear in **Properties**; **Advanced** opens the row in its bottom tab, **Duplicate** and **Delete** do what they say. A required input that is empty is flagged by the checker.

The **Drive** tab holds the seat, engine, drive, tracks and axles, steering and the towing rows as forms, grouped under headings.

![The drive tab](images/07-drive.png)

**The signal graph** (bottom panel, **Signals**) draws all of it. It is an editor:

![The articulated hauler's signal graph](images/14-signals.png)

* drag a node to move it; **Fit** shows everything, **Auto layout** forgets your arrangement;
* **right-click the background** to add a unit (control, engine, ram, hitch ...);
* **drag from the dot on one node's edge onto another node** to link them; a menu lists the inputs of the target that take it (for example `ask ← lift.value`);
* right-click a line to disconnect it, or a node to select, put it back or delete it (the **Delete** key deletes the selected node).

### Trucks and other road machines

A machine on wheels has two kinds of drive. The **wheel drive** is the loader's and hauler's: an engine turns the axles through gears it picks itself. The **road drive** (Drive tab → *Road drive* → **+ Add**) is the game truck's: the *first* axle steers (both wheels at one angle, up to `steer_max_deg`), the axles behind it are driven, and the gear is chosen off the speed. A machine has one drive, never two.

* A road drive reads the **axles in the file's order**: the steered one first, then the driven ones. They must be the machine's first axles (body by body, each body's axles in the order they are listed).
* Its engine has **no `power` and no governor**: the push is the road drive's own `engine_torque` through the `gear_ratios`. The check refuses those two keys on such an engine.
* Wire its inputs like any unit: `throttle` from the drive control, `brake`, `park` (the handbrake) and `steer`. It publishes `speed`, `load`, `brake` and `pedal`.
* A driver on a steering wheel (**Extras → Driver → + Steering wheel rim**) needs a road drive: the wheel turns with its steer and the hands go over it. A shift lever can be given to the right hand.

![The Extras tab of the wheel loader: its bracket, and the other single-table extras](images/16-extras.png)

Other rows the truck uses, all under **Drive** and **Extras**: **Passenger seats** (up to 32, one by the window with `sill`), a **Winch** (a drum on the first body, worked by a control's value), a **Deck** that carries a loose dirt bike, **Tow rings** on recovery points that name a ring part, and up to eight things hanging in the cab (a key fob, shoulder belts). The seat also takes the chase-camera keys (`chase_set`, `chase_speed_full` ...). The ranges and rules are the developers'; every one is checked, so the **Checks** list says what to change.

### Controls: what the player presses

**Tools → Controls…** opens the Controls window: one row per control with its keyboard & mouse, gamepad and joystick/wheel bindings. The table follows the window's size.

![The Controls window](images/08-controls-window.png)

*Click a binding and give the input.* You are prompted step by step:

* a **lever** (axis) asks for the key for its positive end, then its negative end, and writes `"plus / minus"` (for example `PageUp / PageDown`); on a gamepad push a stick or trigger toward the positive end and it writes `RS y` or `-RS y` (a `-` turns the direction round);
* a **hold**, **press** or **toggle** takes one input;
* press a key, or click the box in the prompt with a mouse button; a lone Shift, Ctrl or Alt cannot be caught, so use the **Left Shift** button or type it (`Left Shift + W`);
* gamepads, joysticks and wheels are read from the device itself: move the axis or press the button. For a joystick or wheel pick the device (left, right, wheel, pedals ...) first. Or pick the input from the list in the prompt, or type it.

With **keep prompting for the next input** on, it moves on to the next empty binding by itself; **Esc** or **Cancel** stops. Rows can be reordered (the order is the control channel order, 32 at most), renamed and given new ends. Binding texts follow the game's README, and a text the game cannot read leaves that device unbound.

### Rigging the driver

**Tools → Driver rigging…** sets up the figure the game draws in the seat. It needs a model and a seat. A hand or foot is sent to a **mark**: an empty node of the model named `<part>_<mark>` (the steering wheel's `cab_wheel_grip_l`, a pedal's `cab_pedal_brake_pad`). The window has:

* **Create the driver from the model** (or **Detect again**): finds the usual marks by their names, the wheel's `grip_l` / `grip_r` (or its `knob`), levers and sticks with a `grip` or `knob`, pedals with a `pad`, a shifter, and picks the clip from the drive the machine has. Run on the developers' three examples (dozer, hauler, truck) it rebuilds their hand-written drivers, apart from the rim's figures, which are tuned by hand.
* **What the model has**: every hand and foot target with a tick, or a cross when the model lacks the node, and below it the `driver` row's form (seat, clip, the part it sits on, hands, feet, the rim).

![The Driver rigging window on the flatbed truck](images/13-driver-rigging.png)

The checker makes the same test: a hand or foot whose part or mark the model lacks is an error naming the node to add.

## 10. Paint areas and colours

The game has no textures. Every material is in a **slot** (paint, trim, rubber, steel ...), and a **paint area** is a colour the player can repaint. Materials in the same area change together.

* The **Paint** tab lists the areas with their colours (click a colour to change it: the model recolours at once) and every material with its slot and its area, each a drop-down. **+ Add** makes a new area (a `.blend` project); ✕ removes one and its materials leave it. A material in no area keeps its Blender colour.
* The **Colour under slots** setting decides which materials keep their Blender colour as vertex colour.
* A model has at most 32 areas.

![The Paint tab](images/06-paint.png)

## 11. Sounds

The **Audio** tab is the one place for sound. Two columns:

![The Audio tab on the crawler dozer: its voices and sound files](images/15-audio.png)

* **Voices** (left): the engine's loops and start, the pump, tracks, klonks, horn, bed, jolt and drive voices. Add a row for each source and fill in its settings.
* **Sound files** (right): every file the voices use, with its length, size and a waveform, a **play** button (the program plays it through your system's own audio player: `pw-play`, `paplay` or `aplay` on Linux, Windows' sound player, `afplay` on a Mac; a long or studio-quality file plays as its first 30 s in mono, which is all the game plays), **Replace…** / **Assign…** from disk, a drop-down of sounds already in the mod, and totals against the limits.

The game takes **mono, 16-bit PCM WAV, 8 to 96 kHz, 0.05 to 30 s, up to 4 MB a file, 64 files and 16 MB in all**. A file that is stereo, 24-bit or float shows what is wrong and a **Convert to game format** button that writes a fixed copy next to the original.

## 12. Scripts

**Tools → Scripts…** opens the script editor: one tab for each of the item's scripts (**step**, **render**, **cab**), and a **+ step / + render / + cab** button to start one from a template. The editor shows line numbers, colours the text as Luau (comments, strings, numbers, keywords, built-ins such as `machine`, and function names), indents the next line when you press Enter (a tab, or spaces if the file uses spaces) and has **Find** (Ctrl+F, Enter for the next match, Shift+Enter for the one before; the match is highlighted).

![The Scripts window](images/09-scripts-window.png)

Your edits live in the project and are written into the exported mod; the original file is never changed. **Revert to the file** drops your edits; **Stop using** takes the script out of the item. The tuning figures a script reads as `tune.<name>` are a table in **Mod Info → Tuning**: each is a row of *name, value, min, max*, and the checker says when a script reads one that is not declared.

## 13. Mod details and more than one item

The **Mod Info** tab (right) has everything about the mod itself and about the selected item.

![Mod Info](images/10-mod-info.png)

* **Mod**: id, name, author, version. Shared by every item in the mod.
* **Game build**: stable or staging, for the whole mod.
* **Items**: one mod can hold several machines. **+ Add item** adds a blank item, one made **from the selected parts** (the same model with just those parts as one body; also in the Outliner's right-click menu), an **attachment** from the selected parts, a Blender file, or all the items of another built mod; click an item to edit it; ✕ removes one. Every item needs its own id. Export writes all of them and one `mod.toml` that lists them.
* **This item**: its name (shown at the station), its id (the files are named after it), and its **Model** settings (the mesh file name, the paint colours, the rig, walk and far-copy files).
* **Model source**: the front axis, scale, shift, *Re-read .blend* and *Auto-setup…* from section 5, and the ram pins you moved. Below are the item's **Scripts** and **Tuning** tables.

## 14. Check and export

Open the **Export** tab (right). The top shows the checker: **all checks pass**, or each problem with the place it is in; click one to jump to it. The same findings are always in the **Checks** panel at the bottom left. An error stops the export.

![The Export tab](images/11-export.png)

Set the options below, then press **Export mod…** and pick the folder to write the mod into (an empty or new one):

| Option | What it does |
|---|---|
| **Mesh packer** | **Automatic** (the default) uses the developers' `mod_build.py` when it is on this computer, and this program's own writer otherwise. **Built-in writer** always uses the program's own. **Developers' tools** (offered only when they are found) always uses theirs and refuses if they vanish. Either packer refuses a model the game would refuse, with the reason; closed pieces wound inside out are turned round automatically. For the test model both give byte-identical meshes. |
| **Make the walk surface** | Only offered when the developers' tools and `uv` are present. Runs `mod_walk.py`: lets a player on foot stand on the machine. |
| **Make the far copy** | Only offered when the developers' tools and `uv` are present. Runs `mod_coarse.py`: a cheaper model for distance. Needs `uv` and a C++ compiler. It is made again whenever the mesh changes, because the game refuses a far copy made from another mesh. |
| **Keep the GLB** | Leaves the intermediate `.glb` beside the mesh. |

The report lists what was written: `mod.toml`, the item's `.toml`, the `.mesh`, any sounds, scripts and extra files. Check the log for warnings.

You can also check a finished folder from the command line: `dt-studio check <mod folder>`. An AI coding agent can do the same, and look up the schema, through `dt-studio mcp` (see [Using the Mod Suite from AI coding agents](agents-and-mcp.md)).

## 15. Try it in the game

Copy the exported folder into the game's mods folder and start the game. If the mod is refused, the Mods page and the game's log say which line and why; read that line, fix it in the editor, export again. The editor reproduces the documented rules, but the game reports one problem per launch, so a few rounds are normal.

## 16. Saving your work

**File → Save project** (`Ctrl+S`) writes a `.dtproj` that keeps everything you set up (every item, your bodies, bindings, script edits, graph layout). **Save project as…** picks a new name. Open it again from the library. A project is *not* the mod: always **Export** to produce the folder the game loads.

## 17. Shortcuts

| Keys | Does |
|---|---|
| `Ctrl+S` / `Ctrl+Shift+S` / `Ctrl+O` | Save / save as / open |
| `Ctrl+Z` / `Ctrl+Shift+Z` (or `Ctrl+Y`) | Undo / redo (Edit menu). Inside a text box they undo typing instead. |
| `F` over the viewport | Frame everything |
| **Ctrl+click** | Add to or take from the selection (viewport and Outliner) |
| **Shift + drag** in the viewport | Select the parts inside a rectangle (with Ctrl, add them) |
| `H` / `Shift+H` / `Alt+H` | Hide the selected part / isolate it / show everything |
| `Esc` | Cancel a "click the model" pick or a binding prompt |
| `Delete` over the graph | Delete the selected unit |
| `Ctrl+F` in the Scripts window | Go to Find |
| Right-click | Context menus in the Outliner and the graph |

## 18. When something goes wrong

| Symptom | Try |
|---|---|
| "Blender was not found" | Set its path under Settings. |
| "You chose the developers' packer, but their tools were not found" | Set the folder that holds `mod_build.py` under Settings, or set **Mesh packer** to Automatic or Built-in writer under Export. |
| The machine is backwards or sideways | Section 5: change **front faces**. |
| The packer says a piece is wound inside out | It is turned round automatically; if it still complains, the piece has flipped faces inside the same object: fix the normals in Blender. |
| A body's parts do not move with its joint in the Pose tab | They ride another body: select them and use **Ride a body → Bind selected** in Properties, or drag them onto the body. |
| Parts missing from the Outliner | A `.blend` object hidden in Blender starts out *left out*: look under "Left out of the model" and drag it onto a body (View → *Show parts left out of the model* draws them). |
| The mesh is over 16 MB | The export log shows its size (the Stats tab shows it for a mod you opened). Remove parts you do not need, or lower detail in Blender. |
| A mistake you cannot find | **Edit → Undo** steps back through your edits (how many it keeps is **Settings → Undo steps**). |
| A long parts list is slow to scroll | It is drawn a window at a time, so thousands of parts are fine. **Settings → Outliner** can hide the *Left out of the model* section entirely. |
| A sound is refused | Audio tab: use **Convert to game format**. |
| Walk surface or far copy "skipped" | Install `uv` (and a C++ compiler for the far copy), or run inside `nix develop`. |
| The check says a name is not an id | Ids are 1 to 32 of `a-z 0-9 _`, starting with a letter, not ending in `_` or a digit. |

If you change your Blender file later, save it in Blender and press **Mod Info → Re-read .blend**; bodies and settings stay, parts keep their assignments by name.
