# Table reference (generated)

Every table of mod format 2 that the Mod Suite knows, with each key's type, range, default and meaning. **Generated** from `schema.json` by `scripts/gen-table-reference.sh`: do not edit by hand, change the schema and run the script again. The same text is what an AI agent gets from the `describe_schema` tool ([agents and MCP](../agents-and-mcp.md)).

Types: `str`, `num`, `int`, `bool`, `id` (a name of 1 to 32 of `a-z 0-9 _`), `ref` (the name of a row in another table), `signal` (`unit.output`), `any` (a nested value, see its help). A table marked *a list of rows* is written `[[table]]` and may repeat; the others are written `[table]`.

## Contents

[`scripts`](#scripts) · [`tune`](#tune) · [`body`](#body) · [`joint`](#joint) · [`plane`](#plane) · [`seat`](#seat) · [`passenger_seat`](#passenger_seat) · [`engine`](#engine) · [`control`](#control) · [`panel`](#panel) · [`filter`](#filter) · [`pump`](#pump) · [`ram`](#ram) · [`steer`](#steer) · [`roll_spring`](#roll_spring) · [`track_pair`](#track_pair) · [`wheels`](#wheels) · [`axle`](#axle) · [`bogie`](#bogie) · [`hydrostatic_drive`](#hydrostatic_drive) · [`wheel_drive`](#wheel_drive) · [`road_drive`](#road_drive) · [`wheel`](#wheel) · [`frame`](#frame) · [`track`](#track) · [`motor`](#motor) · [`gear`](#gear) · [`diff`](#diff) · [`clutch`](#clutch) · [`brake`](#brake) · [`exciter`](#exciter) · [`grade_hold`](#grade_hold) · [`hitch`](#hitch) · [`tow_eye`](#tow_eye) · [`winch`](#winch) · [`deck`](#deck) · [`bracket`](#bracket) · [`hooks`](#hooks) · [`bucket`](#bucket) · [`coupler`](#coupler) · [`s_pins`](#s_pins) · [`catch`](#catch) · [`container`](#container) · [`tailgate`](#tailgate) · [`belt`](#belt) · [`intake`](#intake) · [`shaker`](#shaker) · [`jaw`](#jaw) · [`value`](#value) · [`recovery`](#recovery) · [`rings`](#rings) · [`model`](#model) · [`hose`](#hose) · [`hose_look`](#hose_look) · [`lamp`](#lamp) · [`wipers`](#wipers) · [`exhaust`](#exhaust) · [`warning_light`](#warning_light) · [`tell_tale`](#tell_tale) · [`key_fob`](#key_fob) · [`driver`](#driver) · [`screen`](#screen) · [`light_bar`](#light_bar) · [`engine_voice`](#engine_voice) · [`pump_voice`](#pump_voice) · [`track_voice`](#track_voice) · [`klonk`](#klonk) · [`horn`](#horn) · [`bed_voice`](#bed_voice) · [`jolt_voice`](#jolt_voice) · [`drive_voice`](#drive_voice) · [`ram_voice`](#ram_voice) · [`loop_voice`](#loop_voice)

<a id="scripts"></a>

## [scripts] Scripts


- `step` : str range null..64 — step(dt) script, run on the machine's simulating game (a plain .luau file name)
- `render` : str range null..64 — render(dt) script, for what is seen and heard of the machine from anywhere
- `cab` : str range null..64 — cab(dt, fresh): only where the eye is in this cab


<a id="tune"></a>

## [tune] Tuning figures

name = { value, min, max } read by scripts as tune.<name>


<a id="body"></a>

## [body] Bodies (a list of rows)


- `name` : id (required) — the name other rows use to refer to this body
- `mass` : num range 5..100000 kg default 1000 — required, but none on a posed part
- `roll_mass` : num range 5..100000 kg — for a body with wheels: the weight the rolling drag of its tyres is figured on
- `part` : ref — the model part that draws this body (1 to 64 bytes); needs [model]
- `drawn` : enum one of body|joint — where the model part is drawn: at the body, or where its joint stands it at the joint's angle (default body)
- `origin` : vec3 range -20..20 m — where this body's own frame sits (not on the first body)
- `center_of_mass` : vec3 range -20..20 m — left out: the shapes' volume-weighted middle
- `inertia_box` : any — stand-in solid for mass and inertia: one box's half sizes, or a list of boxes; not together with inertia; 1 to 64 boxes
- `inertia` : any — "shapes", or three moments of inertia [ix, iy, iz]
- `friction` : num range 0..2 — default 0.6
- `damping` : any — { linear = 0..2, angular = 0..2 }, default 0.05 each
- `sleeps` : bool — may sleep at rest (default true)
- `solver` : any — { velocity_steps = 1..255, position_steps = 1..255 }
- `hull` : bool — marks the body that rides on the ground and presses soft soil down
- `cut` : any — { sharpness = 0.005..0.3, face = { width, height, thickness, at }, push = true or false }: a soil tool (blade, bucket); push = false is for a container's plates that stand on a heap they tip onto
- `nose` : any — chamfer on a hull's front edge: run and rise, cut from the first shape (a plain box)
- `bears` : any — true, or { edge = 0.005..0.3 m, under_friction = 0..2 }: bears on the ground without cutting it; not with cut or hull
- `grains` : bool — all of the body's boxes push loose material
- `meets` : strlist — bodies written before this one that it collides with; every other pair of the machine's own bodies passes through each other
- `grip_friction` : num range 0..20 — the friction everything this body touches meets it at, as an excavator's thumb tines grip a rock; only as hard as it presses
- `gripped` : bool default true — false: no thumb, rock claw or body with grip_friction grips it (the game crusher's frame, whose hopper rim held a thumb's tine); not on a posed part
- `tool_coat` : bool — the part and what hangs from it wear the tool's dirt, not the machine's; true by default with cut, else false; true beside no cut is an excavator's coupler (only on a body with a part), false beside cut draws the body as the machine is drawn

**[body.shape]**

- `box` : vec3 range 0.01..20 m — half extents (a box); at least 0.02 on a cutting body
- `at` : vec3 range -20..20 m default [0,1,0] — centre, in the item's frame
- `rot_deg` : vec3 range -360..360
- `ground` : bool — meets the ground (default true)
- `grains` : bool — loose material lies on this box and is pushed by it
- `mouth` : bool — marks a bucket's floor or lip plate (cutting bodies only): a bank standing in it holds the bucket
- `profile` : any — a curved plate instead of a box: 2..17 [height, depth] points
- `width` : num range 0.02..40 — profile only
- `thickness` : num range 0.02..2 — profile only
- `hopper` : any — a bed shape: eleven size figures, all required (floor, rail, knee, chute, lip, lean, thickness)
- `sharpness` : num range 0.005..0.3 m — on a cutting body: this box's own edge half width where it is not the body's (a tooth's tip)
- `bevel` : num range 0.01..1 m — on a cutting body, with its own sharpness, on a box the ground meets: the run back from the +z end over which the ground meets it as a chisel; shorter than the box
- `cut_margin` : num range 0.01..0.125 m — on a cutting body: how far past the box it also cuts a cell while the tool yields
- `carries` : vec3 range -10..10 m/s — a rock or a log lying on the box is carried at this velocity (the item's frame) at the share the step script sets its body (Body:carry); needs a step script
- `passes` : strlist — what goes through the box, solid to everything else: "rocks" every loose rock, "grains" the loose dirt, gravel and snow on the working player's game; "grains" needs grains = true
- `radius` : num range 0..0.05 m — how far the physics rounds the box's edges (default 0.05, or half the least half extent where that is less); not on a body that cuts or bears
- `walk` : bool — the walker stands on the box: a hull of the body's walk surface beside the model's fitted one


<a id="joint"></a>

## [joint] Joints (a list of rows)


- `name` : id (required)
- `kind` : enum (required) default "hinge" one of hinge|slider|gimbal|articulation
- `parent` : ref (required) — parent body: the root, or the child of an earlier joint
- `child` : ref (required) — never the first body
- `at` : vec3 (required) range -20..20 m default [0,1,0] — pivot of a hinge or gimbal, anchor of a slider
- `axis` : vec3 range -1..1 default [1,0,0] — hinge or slider: length 1 within 1%
- `min_deg` : num range -360..360 — a hinge's stops (at most 350 apart, measured from the pose the file draws, which they need not hold); not on a hinge that turns
- `max_deg` : num range -360..360 — hinge: >= 0
- `start_deg` : num range -360..360 ° — a hinge's rest angle: within its stops, or -180..180 on a hinge that turns; required where the stops do not hold 0
- `min` : num range -20..20 m — slider
- `max` : num range -20..20 m — slider
- `start` : num range -20..20 m — a slider's rest position (within its stops)
- `turns` : bool — a hinge that turns for ever (an excavator's house on its slew ring): no min_deg or max_deg
- `posed` : bool — on a hinge, slider or gimbal: its child is a posed part of its parent's body (shapes of its carrier moved with its joints, with no physics joint); it stands where its ram's stroke puts it and gives way to nothing

**[joint.axes]**

- `name` : id (required) — the joint axis is named <joint>.<axis>
- `axis` : vec3 (required) range -1..1 default [1,0,0] — exactly +-x, +-y or +-z
- `min_deg` : num range -175..175 — required on a ram axis
- `max_deg` : num range -175..175
- `set` : bool — no ram on this axis: the step script sets its position
- `reads` : str — name of the hinge this axis follows (needed on a set axis)
- `rod` : enum one of measured|set — for a set axis: judge the gimbal's rod strokes by the hinge's measured angle (measured, the default) or by this axis's own value (set)
- `hard_stops` : bool — for a ram axis: let the joint itself hold the turn at the combined stops, as a hinge does
- `part` : ref — model part that moves with this axis
- `hz` : num range 0.1..100 — articulation only: makes this axis motored (stiffness in Hz, steered by a [[steer]]); left out, it turns free
- `damping` : num range 0..10 — articulation: the motor's damping, 1 critical; required with hz


<a id="plane"></a>

## [plane] Planes (a list of rows)

holds a child body in its parent's plane straight from it (an excavator's boom, stick and bucket)
- `name` : id (required)
- `parent` : ref (required)
- `child` : ref (required)
- `at` : vec3 (required) range -20..20 m default [0,1,0] — a point the plane passes through, a pin on the child
- `normal` : vec3 (required) range -1000..1000 default [1,0,0] — the direction the plane stands square to, either way round; not zero


<a id="seat"></a>

## [seat] Seat (a list of rows)


- `name` : id (required)
- `body` : ref (required) — the body the seat rides
- `eye` : vec3 (required) range -20..20 m default [0.4,2,1] — the driver's eye
- `spring` : any — { hz = 0.1..20, damping = 0..5, travel = 0..0.5 } all three
- `part` : ref — the seat part the spring slides (needs spring and [model])
- `fov_deg` : num range 20..120
- `chase_focus` : any — point the chase camera aims at: body, offset, extra height
- `chase_set` : enum one of work|drive — chase-camera preset: work (diggers, loaders) or drive (road machines)
- `chase_speed_full` : num range 1..50 m/s — speed at which the chase camera reaches its moving position
- `chase_distance_scale` : num range 0.2..2 — scales how far the chase camera stands back
- `chase_elevation_offset_deg` : num range -20..40 ° — raises or lowers the chase camera's angle
- `float` : ref — a toggle control's name
- `face_between` : ref — the seat turns to the heading half way between its own body's and this body's, so an articulated loader's driver watches the bucket through a turn
- `tool_forward` : ref — the body that gives the chase camera its working direction (a loader's front half)
- `cab_follow` : vec3 range -20..20 m — where the cab view rests when the player's follow-the-bucket option is on, in the frame of the attachment the bracket pins
- `pedals` : any — driving aids on a machine driven by its [[motor]] rows alone: { throttle (an axis control), brake (a hold control), shuttle_brake (0 to 1, default 0) }; the throttle pushed against the roll brakes before driving back, and the Direction selector works; neither control on a [[panel]]


<a id="passenger_seat"></a>

## [passenger_seat] Passenger seat (a list of rows)


- `body` : ref (required) — the body the seat rides
- `at` : vec3 (required) range -20..20 m default [-0.45,0.2,0.8] — where the rider sits (the figure hangs 0.936 m below this point, facing +z)
- `sill` : bool — marks the window seat so its rider leans an arm on the sill (max one)


<a id="engine"></a>

## [engine] Engine (a list of rows)


- `name` : id (required)
- `seat` : ref — the seat whose taking cranks it; an engine has a seat or a run, never both
- `run` : signal range 0..1 — in place of a seat: the engine cranks when this rises to 0.5 and stops when it falls under, such as a panel switch's `switch.value`
- `revs` : signal range 0..1 — with no drive and no governor: the share of the way from idle_rpm to rated_rpm the running engine's revs settle toward, such as a [[value]]
- `power` : num range 1000..2000000 W default 150000 — output power; required on a hydrostatic or wheel drive, none on a road drive
- `start_s` : num range 0..5 s — default 0.45
- `idle_rpm` : num range 300..5000 rpm — default 900
- `rated_rpm` : num range 500..10000 rpm — default 2200
- `governor` : any — { range = "select.position", range_rpm = [...], demand = "drive.push", load_rpm, demand_free, demand_full }
- `flood` : any — the box the engine draws its air from: { at = [x, y, z], half = [x, y, z] }, each half 0.01 to 10 m; water over it stalls the engine (the game crusher's { at = [0.0, 0.845, 0.75], half = [0.35, 0.075, 0.8] })
- `revs_s` : num range 0.01..10 s default 0.4 — with revs: how long the revs take to close 63% of the way to it


<a id="control"></a>

## [control] Controls (a list of rows)


- `name` : id (required) — name used in signals and scripts; its output is <name>.value
- `kind` : enum (required) default "axis" one of axis|hold|press|toggle|select — axis -1..1, hold 0..1, press (one tick), toggle (latched), select (speed range, one a machine)
- `label` : str range null..64 — what the Controls page shows (not on a select)
- `ends` : strs2 — axis only: negative end, positive end
- `key` : any — keyboard binding text, e.g. "W / S"; or two texts
- `pad` : any — gamepad binding, e.g. "-LS y"
- `stick` : any — joystick or wheel binding, e.g. "-left y"
- `like` : str range null..64 — the id of one of the game's own controls (1 to 64 bytes), in place of key, pad and stick: this control follows that one's bindings and the player's rebinding of it, e.g. "excavator.thumb"; of the same kind, never a travel control such as machines.drive or machines.steer
- `positions` : any — steps of the speed range (1 to 9), each between 0 and 1 of top speed
- `start` : int range 0..8 — select only: which range a new machine starts in
- `needs` : str range null..80 — only on a control a [[panel]] works: it is worked there only while this condition stands (`unit.output` or `not unit.output`)
- `prompts` : any — only on a control a [[panel]] works: 1 to 8 { when, text }, the first whose `when` (a condition, or up to 4 that must all stand) stands says its `text` (1 to 64 bytes; on an axis an array of two, in `ends` order)
- `shows` : str range null..80 — only on a press or a toggle a seat works: a line on the seat card, its label in capitals, lit while this condition stands (`unit.output` or `not unit.output`); a click on it presses the control. Name what the switch works, such as the [[value]] a step script flips


<a id="panel"></a>

## [panel] Panels (where a player on foot works controls) (a list of rows)

a place on the machine where a player on foot works some of its controls (a crusher's control box, a pump's switch); a machine with no seat, [hooks] or [s_pins] has every control on a panel; each control is on one panel, at most one axis or hold a panel, 24 toggles on all panels
- `name` : id (required)
- `body` : ref — the body the panel is on (default the first)
- `at` : vec3 (required) range -50..50 m — where the panel stands, in the item's frame; the reach is measured from it
- `reach` : num range 0.3..5 m default 1.5 — how near a player stands to work it, across the ground
- `reach_up` : num range 0.5..5 m default 2.5 — and up or down: the game crusher's side panel's 2.5, its crank's 2.0
- `controls` : strlist (required) — the controls it works: axes, holds, presses or toggles, no select; each on this panel alone
- `lead` : str range null..80 — a condition (`unit.output` or `not unit.output`): while it stands, Use offers this panel first wherever the player stands


<a id="filter"></a>

## [filter] Travel mix (a list of rows)


- `name` : id (required) — outputs left and right
- `throttle` : signal (required) range -1..1 — e.g. throttle.value
- `steer` : signal (required) range -1..1


<a id="pump"></a>

## [pump] Pump (a list of rows)


- `name` : id (required) — outputs ask and stall
- `engine` : ref (required)
- `drive` : ref — the rams work the tracks' pumps: while a lever is held the engine stays off idle and the load raises its revs
- `relief_load` : num range 0..10 default 0 — with drive: how much a ram at its relief valve loads the engine
- `power` : num range 1..100000000 W — the power its rams share: past it every sharing ram gets the same smaller share of what its lever asks
- `swash_s` : num range 0..5 s default 0 — with power: how long the pump's share takes to follow what the power allows


<a id="ram"></a>

## [ram] Rams (a list of rows)


- `name` : id (required)
- `joint` : str (required) — joint this ram moves (<joint>.<axis> on a gimbal)
- `pump` : ref — the pump's name, "outlets" (the carrier's rear outlets work it while the item is coupled: a [tow_eye] item; one such ram with no ask is the carrier's spool's, any number with an ask) or "hand" (a hand works it where it stands at its rate times its ask: a screw jack, a hand pump)
- `ask` : signal range -1..1 — request that drives the ram, a share of its rate times the seat's Hydraulic speed (an outlets ram's the carrier's; a hand ram: its rate alone); needs a pump, or [hooks] or [s_pins]; on an outlets ram it makes it one of the asked ones, not the spool's
- `rate_deg` : num range 0.1..360 — hinge or gimbal axis: degrees a second
- `rate` : num range 0.001..10 — slider: m/s
- `relief` : num range 1..10000000 — relief setting, N m on a hinge and N on a slider; left out, the ram just holds
- `damping` : num range 0..10 default 1 — how strongly the ram's give is damped, as a multiple of critical for its inertia (1 is critical); raise it to steady a light tool
- `yields` : bool — the ram yields to an overload while nothing is asked of it and stays where it was pushed, like a wheel loader's lift
- `force` : num range 1..10000000 — with lever: relief = force x lever (hinge)
- `lever` : num range 0.01..20 m
- `inertia` : num range 0.01..10000000
- `hung_reach` : num range 0.01..20 m — bracket curl ram: distance at which a pinned attachment's mass counts toward the ram's inertia
- `float_relief` : num range 1..10000000
- `float_carry` : num range 1..10000000 N m — a hinge's second float position (wheel loader): the motor lets go and a constant couple carries the tool up
- `float_damping` : num range 0..10000000 default 0 — with float_carry: resistance to the child rising in float, per radian per second
- `revs` : any — { rise, strain } each 0..1: the engine readout's revs while the ram is raised (needs a pump and a wheel drive)
- `load` : any — { container, reach }: carries a container's load as inertia at the given distance from the hinge
- `brake` : num range 1..10000000 N m — on a hinge: the swing brake of an excavator's house; held at this torque once stopped
- `own_flow` : bool — a ram on a circuit of its own beside its pump's power (the swing, the thumb); needs a pump that states power
- `rise_s` : num range 0..5 s default 0 — the spool: how long its lever takes from rest to full and back; needs pump
- `grip_hold_deg` : num range 0..20 ° default 0 — on a hinge: the grip hold of an excavator's thumb; needs pump; not with brake or a float key


<a id="steer"></a>

## [steer] Steers (a list of rows)


- `name` : id (required)
- `joint` : str (required) — <joint>.<axis> of the articulation's motored axis
- `torque` : num (required) range 1..100000000 N m default 100000
- `rate_deg` : num (required) range 0.1..360 default 30
- `engine` : ref — engine that must be running for it to steer; left out, it stays put
- `ask` : signal range -1..1 — steering request as a share of the axis's stop; needs engine
- `held` : bool — keeps the steer held like the game's articulated machines; needs an axis control as ask


<a id="roll_spring"></a>

## [roll_spring] Roll springs (a list of rows)


- `name` : id (required)
- `joint` : str (required) — <joint>.<axis> of the articulation's free axis
- `body` : ref (required) — the body it rights
- `axle` : ref (required) — an axle on the first axle line
- `k` : num (required) range 0..1000 default 10
- `from_deg` : num (required) range 0..90 default 0.5
- `to_deg` : num (required) range 0..90 default 3
- `max` : num (required) range 0..10 default 0.3


<a id="track_pair"></a>

## [track_pair] Tracks (a list of rows)


- `name` : id (required)
- `x` : num (required) range 0.1..5 m default 1 — left track's middle; the right is at -x
- `axle_y` : num (required) range -20..20 m default 0.4 — the station hubs' height
- `stations` : int (required) range 2..16 default 5 — a track, standing spacing apart about z = 0
- `spacing` : num (required) range 0.05..3 m default 0.5
- `radius` : num (required) range 0.05..1.5 m default 0.3
- `width` : num (required) range 0.05..2 m default 0.5
- `seat` : num range 0.0005..0.02 — default 0.002
- `friction` : num range 0.1..3 — default 1
- `keyed` : num range 0..1 — 0 rubber pad .. 1 steel grousers
- `shear_gain` : num range 0.1..10
- `wear` : int range 0..7 — default 3
- `flat_length` : num range 0.05..3
- `longitudinal_friction` : num range 0.1..5 — default 1.5
- `lateral_friction` : num range 0.1..5 — default 0.75
- `rolling_resistance` : num range 0..0.3 — default 0.05
- `compact_depth` : num range 0.02..2 — default 0.6
- `ground_hold` : num range 0..3 default 0 — how hard each station holds onto the ground as it starts to lift (the game's excavator holds 2)
- `bearing_rows` : bool default false — whether a standing machine's stations bear in the same solve as its joints


<a id="wheels"></a>

## [wheels] Wheels (shared figures)


- `radius` : num (required) range 0.05..3 m default 0.8
- `width` : num (required) range 0.05..3 m default 0.5
- `mass` : num range 1..10000 kg — default 200
- `suspension_min` : num range 0..2
- `suspension_max` : num range 0..2 — default 0.35
- `suspension_freq` : num range 0.1..20 — default 2
- `suspension_damping` : num range 0..5 — default 0.6
- `tyre_freq` : num range 0.1..20
- `tyre_damping` : num range 0..5
- `ride_damping` : num range 0..2 — how much a wheel's bounce is calmed, as a share of critical: 0 none (default), the large loader's 0.3, the hauler's and the truck's 0.15
- `rim_radius` : num range 0.01..3 — under radius; default 0.3
- `friction` : num range 0.1..3
- `keyed` : num range 0..1 default 0 — how far the tread bites rather than slips: 0 plain tyre, 1 chained
- `longitudinal_friction` : num range 0.1..5 default 1 — grip along the roll direction, as a multiple; below 1 spins sooner (a truck uses 0.5)
- `lateral_friction` : num range 0.1..5 default 1 — grip across the roll direction, as a multiple; below 1 slides sooner (a truck uses 0.5)
- `wear` : int range 0..7
- `tyre_pressure` : num range 10..2000 kPa — default 300
- `shear_gain` : num range 0.1..10 — default 5
- `slide_shear` : num range 0..10 default 0 — how much a sideways-sliding tyre ploughs the soil it sweeps (a truck uses 1)
- `color` : vec3 range 0..1 — tyre paint colour; conflicts with [model] station_color
- `rolling_resistance` : num range 0..0.3 — default 0.03
- `compact_depth` : num range 0.02..2 — default 0.3
- `brake_torque` : num range 1..1000000 N m default 3000 — only beside [tow_eye]: the brake on each tyre, which the carrier's brake works while it is coupled and which is held on whole set down


<a id="axle"></a>

## [axle] Axles (a list of rows)


- `name` : id (required) — name a bogie uses to pick this axle
- `body` : ref (required) — body carrying the axle (not a cutting or bearing body)
- `z` : num (required) range -20..20 m default 0 — position of the axle along the item's length at rest
- `y` : num (required) range -20..20 m default 0.8 — and up
- `track` : num (required) range 0.2..10 m default 2 — distance between the wheel centres; the first axle's gives the machine's track
- `mount` : enum one of strut|tyre — strut: the wheel hangs on a spring below the axle; tyre: the hub is fixed and the tyre gives

**[axle.oscillate]**

- `pivot_y` : num (required) range -20..20 m — height of the pin at rest
- `roll_max_deg` : num range 0..60 ° default 8 — how far the axle turns either way
- `roll_rate` : num range 0.01..10 rad/s default 1 — turning speed with one tyre carrying the pair's load
- `roll_friction` : num range 0..1 default 0.03 — how lopsided the tyres' load must get, as a fraction of the pair's load, before the pin moves
- `roll_spring` : num range 0..1000 default 0 — stiffness as a fraction of the pair's resting load, measured half a track out per radian; 0 leaves the pin free
- `roll_spring_from_deg` : num range 0..90 ° default 8 — lean where the spring starts
- `roll_spring_to_deg` : num range 0..90 ° default 15 — lean where the spring acts fully


<a id="bogie"></a>

## [bogie] Bogies (walking beams) (a list of rows)


- `name` : id (required)
- `axles` : strlist (required) — two axles, front first, on one body: same y, track and mount
- `pitch_max_deg` : num (required) range 0..60 default 20
- `rate` : num (required) range 0.01..10 rad/s default 0.6


<a id="hydrostatic_drive"></a>

## [hydrostatic_drive] Hydrostatic drive (a list of rows)


- `name` : id (required) — outputs left_speed right_speed speed push load brake pedal
- `engine` : ref (required)
- `tracks` : ref (required)
- `left` : signal (required) range -1..1 — the left (+x) belt's lever, e.g. travel.left
- `right` : signal (required) range -1..1
- `brake` : signal range 0..1 — e.g. brake.value; none = no brake
- `range` : any — { share = signal 0.01..1 } (caps the lever stroke) or { speed = signal 0.01..1 } (the travel motors' speed), one of the two
- `rimpull` : num (required) range 1000..2000000 N default 100000 — both belts' push at a stall
- `top_speed` : num (required) range 0.1..20 m/s default 5
- `stroke_s` : num range 0..5
- `brake_rise_s` : num range 0..5
- `pivot_speed` : num range 0.05..1
- `turn_speed` : num range 0.05..1
- `load_sense` : num range 0..1
- `mass` : enum default "body" one of body|machine — what the belts' push is sized to move: the tracked body, or the whole machine as the game's excavator
- `auto_idle_s` : num range 0..10 s default 0 — how long the governor holds its revs off idle after the last lever is let go


<a id="wheel_drive"></a>

## [wheel_drive] Wheel drive (a list of rows)


- `name` : id (required) — outputs speed, load, brake, pedal
- `engine` : ref (required) — an engine with no governor
- `axles` : strlist (required) — axles it drives, listed together in file order, all on one shaft
- `throttle` : signal (required) range -1..1 — the pedal, reverse below 0
- `brake` : signal range 0..1 — the service brake
- `park` : signal range 0..1 — the parking brake's press
- `rimpull` : num (required) range 1000..2000000 N default 100000
- `top_speed` : num (required) range 0.1..60 m/s default 12
- `rise_s` : num range 0..5
- `brake_rise_s` : num range 0..5
- `climb_boost` : num range 0..10
- `engine_brake` : num range 0..1
- `engine_drag` : num range 0..2000000
- `engine_drag_speed` : num range 0.01..20
- `engine_drag_downshift` : num range 0.01..1
- `shuttle_brake` : num range 0..1
- `stall_rpm` : num range 0..10000 — 0, or a value between the engine's idle and rated revs
- `gear_ratios` : any — 1..9 forward gears, 0.01..100, lowest first (default [1.8])
- `reverse_ratios` : any — 1..9 reverse gears, -100..-0.01 (default [-1.8])
- `differential_ratio` : num range 0.1..200 — default 25


<a id="road_drive"></a>

## [road_drive] Road drive (a list of rows)


- `name` : id (required) — outputs speed, load, brake, pedal
- `engine` : ref (required) — engine to use: no governor and no power key
- `axles` : strlist (required) — axle names: the steered one first, then the driven ones, as the machine's first axles in order
- `throttle` : signal (required) range -1..1 — the pedal, reverse below 0
- `brake` : signal range 0..1 — the service brake (default none)
- `park` : signal range 0..1 — parking-brake press; also the handbrake behind the first axle
- `steer` : signal range -1..1 — steering request as a share of full lock (positive turns left)
- `steer_max_deg` : num range 1..60 ° default 35 — the lock, each way
- `steer_rate` : num range 0.05..20 rad/s default 1.5 — speed the wheels swing to a full request
- `brake_torque` : num range 0..200000 N m default 3000 — each road wheel's brake
- `max_speed` : num range 0.1..60 m/s default 15 — the drive tapers off under it
- `four_wheel_drive` : bool — the first axle is driven too
- `limited_slip` : num range 1..10 default 1.1 — ratio of wheel speeds at which a pair passes torque across; 1 is an open differential
- `engine_torque` : num range 1..100000 N m default 800 — peak engine torque
- `torque_curve` : any — three shares 0..2 of peak torque: at idle, at the peak, at rated rpm (default [0.8, 1.0, 0.8])
- `torque_peak_at` : num range 0.01..0.99 default 0.66 — position of the torque peak between idle and rated rpm
- `shift_up_frac` : num range 0.1..1 default 0.85 — share of rated rpm above which it shifts up
- `shift_down_idle` : num range 0..5 default 1.5 — multiple of idle rpm below which it shifts down
- `engine_inertia` : num range 0..100 kg m² default 2 — flywheel inertia felt at the driven wheels
- `gear_ratios` : any — 1..9 forward gears, 0.01..100, lowest first (default [1.8])
- `reverse_ratios` : any — 1..9 reverse gears, -100..-0.01 (default [-1.8])
- `differential_ratio` : num range 0.1..200 default 25 — the final drive
- `range_box` : bool default false — a range box worked by the item's select: each position is its share of max_speed, and a lower range pulls that much harder


<a id="wheel"></a>

## [wheel] Wheels (one ground contact each) (a list of rows)

the game's own wheel or track station: it bears on the ground, packs and shears it, rolls and pushes the body it stands on; a machine stands on [[wheel]] rows or on the older [wheels], [[axle]], [[bogie]], [[track_pair]] rows and drives, never both; a wheel rolls along its mount's z and its strut runs down its mount's y; its name is its shaft in the drivetrain
- `name` : id (required) — its unit's name, which signals read its outputs by (load, spin, slip, travel, contact), and its shaft's
- `like` : str range null..32 — an earlier [[wheel]]'s name: copies that row's keys as it read them (its own `like` included); this row's own keys win key by key, and name is never copied
- `on` : str (required) range null..32 — what carries it: a body that neither cuts nor bears and is no posed part, or a [[frame]], standing on the body the frame's chain of parents ends in
- `at` : vec3 (required) range -20..20 m — a strut's top, the point its travel is measured down from, or a tyre's hub, in the item's frame at rest with every frame at 0
- `strut` : any — a sprung strut: { travel = [min, max], freq, damping }: travel 0 to 2 m each (default [0.05, 0.35]), freq 0.1 to 20 Hz (2.0), damping 0 to 5 (0.6); one of strut and tyre
- `tyre` : any — the hub fixed at `at`, the tyre's own give its spring: { freq, damping, rim_radius }: freq 0.1 to 20 Hz (2.0), damping 0 to 5 (0.6), rim_radius 0.01 to 3 m under radius (0.3); a tyre of 0.3 m radius or less states its rim_radius; one of strut and tyre
- `radius` : num (required) range 0.05..3 m
- `width` : num (required) range 0.05..3 m
- `mass` : num range 1..10000 kg default 200 — how fast it spins up and locks, and its unsprung mass
- `friction` : num range 0.1..3 default 1 — the rubber's own grip where no soil is under it
- `longitudinal_friction` : num range 0.1..5 default 1 — its share of the grip along its roll; a station's are its track's
- `lateral_friction` : num range 0.1..5 default 1 — and across it
- `keyed` : num range 0..1 default 0 — how far the tread bites into the ground: 0 a plain tyre, 1 a chained one or a steel shoe
- `wear` : int range 0..7 default 2 — the mark one pass leaves on the ground: 1 light, 2 the game's pickup, 4 the heaviest of the game's machines; 0 draws no lane
- `tyre_pressure` : num range 10..2000 kPa default 300 — a softer tyre stands on a longer patch and sinks less
- `shear_gain` : num range 0.1..10 default 5 — how much ground a slipping wheel tears up: 1 the construction machines'
- `slide_shear` : num range 0..10 default 0 — how much a wheel sliding across its roll ploughs the strip it sweeps
- `compact_depth` : num range 0.02..2 m default 0.6 — how deep its weight packs the ground under it
- `rolling_resistance` : num range 0..0.3 default 0.03 — the drag of its rolling, as a share of the weight it carries
- `ride_damping` : num range 0..2 default 0 — how much its bounce is calmed, as a share of critical
- `flat_length` : num range 0.05..3 m — the length of ground it stands on, a track station's share of the belt; left out, a tyre's patch is its load over its tyre_pressure
- `drum` : any — makes the wheel a roller's steel drum: { berm (0 to 1, default 0.1: the share of its pressure below which ground settles instead of being pushed aside), beside (the other half of a wide drum, which names this one back) }; on a strut, in no track's path
- `tread` : enum one of smooth|none — what it prints in its lane instead of its own pattern: a plain rolled band, or nothing


<a id="frame"></a>

## [frame] Frames (a turn or a slide that carries wheels) (a list of rows)

a place on a body or on another frame that the wheels on it are mounted to: fixed, turning about an axis or sliding along one; a transform and nothing else (no mass, body or shape); an asked frame goes where its signal says at its rate, a free frame turns as the ground's push on its wheels turns it; one motion a frame; every moving frame takes one of the 32 state slots; needs [[wheel]] rows
- `name` : id (required) — its unit's name: no body, unit row or other frame has it; outputs angle (a turn, degrees) or travel (a slide, m)
- `like` : str range null..32 — an earlier [[frame]]'s name: copies that row's keys as it read them (its own `like` included); this row's own keys win key by key, and name is never copied
- `parent` : str (required) range null..32 — what it is fixed to and moves on: a body or an earlier [[frame]]
- `at` : vec3 (required) range -20..20 m — its origin, the point it turns about or slides from, in the item's frame at rest with every frame at 0
- `rot_deg` : vec3 range -360..360 ° — its fixed turn on its parent: about x, then y, then z, each about the parent's axes; a camber, a raked strut, a pod turned to its own axis
- `turn` : any — it turns: { axis = [x, y, z] (any length but none, in the frame's own axes after rot_deg), min_deg (-180 to 0), max_deg (0 to 180) }, the two not equal; turned about +y a positive angle turns a wheel's front to the left
- `slide` : any — it slides: { axis, min (-2 to 0 m), max (0 to 2 m) }, the two not equal; not with turn
- `ask` : signal range -1..1 — where it goes: a positive ask is that share of max_deg or max, a negative one that share of min_deg or min, 0 its rest; required on a moving frame that is not free
- `rate` : num range 0.01..3600 — how fast it goes there, at most: 1 to 3600 degrees a second on a turn, 0.01 to 10 m/s on a slide; required with ask (a frame moves its wheels' hubs at most 0.01 m a tick)
- `free` : any — on a turn alone, in place of ask and rate: the ground's push on its wheels turns it, the side carrying more rising, as an oscillating axle turns: { rate (0.01 to 10, 1), friction (0 to 1, 0.03) }


<a id="track"></a>

## [track] Tracks (a belt over a path of wheels) (a list of rows)

a belt over a path of [[wheel]] rows, the stations, all turning at one speed: the game's Bandvagn's tracks, sprung road wheels each bearing on its share of the belt; a raised wheel in the path (a sprocket, an idler) meets rocks and logs but not the soil; its name is its shaft in the drivetrain
- `name` : id (required) — its unit's name and its shaft's; outputs spin (rad/s), speed (m/s), load (N), contact
- `like` : str range null..32 — an earlier [[track]]'s name: copies that row's keys as it read them (its own `like` included); this row's own keys win key by key, and name is never copied
- `path` : strlist (required) — the wheels it runs over, 2 or more in order along it, each on a strut, each in one path at most
- `inertia` : num range 0.1..10000 kg m² default 10 — the belt's and its wheels' spin inertia, as one
- `damping` : num range 0..10 1/s default 0.5 — the share of its spin it loses a second to its own drag
- `longitudinal_friction` : num range 0.1..5 default 1.5 — the belt's grip along its run
- `lateral_friction` : num range 0.1..5 default 1.2 — and across it


<a id="motor"></a>

## [motor] Motors (the engine's torque on a shaft) (a list of rows)

the engine's torque on a shaft: its revs are that shaft's spin read up from the wheels through the ratios, its torque follows its curve times the throttle while the engine runs; a seat on [[wheel]] rows needs one; its engine has no governor and no revs; outputs rpm and torque
- `name` : id (required)
- `like` : str range null..32 — an earlier [[motor]]'s name: copies that row's keys as it read them (its own `like` included); this row's own keys win key by key, and name is never copied
- `engine` : ref (required)
- `out` : str (required) range null..32 — the crank: the shaft it turns
- `throttle` : signal (required) range -1..1 — the pedal, backward below 0 (a machine reverses with no reverse gear)
- `torque` : num (required) range 1..100000 N m — at the curve's peak
- `torque_curve` : any — three numbers, 0 to 2: the torque's share at idle, at its peak and at rated_rpm (default [0.8, 1.0, 0.8])
- `torque_peak_at` : num range 0.01..0.99 default 0.66 — where between idle and rated_rpm the peak stands
- `inertia` : num range 0..100 kg m² default 0.6 — the flywheel's, felt at the wheels through the ratios squared


<a id="gear"></a>

## [gear] Gears (a ratio or a gearbox) (a list of rows)

a fixed ratio or a box of them between two shafts: `in` turns `ratio` times for one turn of `out`; with ratios and a select the signal's value rounded picks one (0 neutral), with ratios and no select the box shifts itself; outputs gear and ratio
- `name` : id (required)
- `like` : str range null..32 — an earlier [[gear]]'s name: copies that row's keys as it read them (its own `like` included); this row's own keys win key by key, and name is never copied
- `in` : str (required) range null..32 — the shaft it takes
- `out` : str (required) range null..32 — the shaft it turns
- `ratio` : num range -100..100 — one fixed ratio, 0.01 or more either way; one of ratio and ratios; negative turns out the other way
- `ratios` : any — the box's ratios, 1 to 9 numbers each as ratio, lowest gear first; a box that shifts itself has every ratio forward
- `select` : signal range 0..9 — picks a ratio of ratios, 1 the first and 0 neutral; no select: the box shifts itself
- `shift_up_frac` : num range 0.1..1 default 0.85 — only on a box that shifts itself: up once the revs pass this share of rated_rpm
- `shift_down_idle` : num range 0..5 default 1.5 — only on a box that shifts itself: down once the revs fall under this times idle_rpm
- `shift_hold_s` : num range 0..30 s default 3 — only on a box that shifts itself: not up again for this long after a shift down under more than half throttle


<a id="diff"></a>

## [diff] Differentials (an open split of a shaft) (a list of rows)

shares its `in` between two shafts, which may turn at different speeds, half its torque to each: an open differential; limited_slip sends the whole to the slower once one turns that many times faster; lock turns the two as one while it stands
- `name` : id (required)
- `like` : str range null..32 — an earlier [[diff]]'s name: copies that row's keys as it read them (its own `like` included); this row's own keys win key by key, and name is never copied
- `in` : str (required) range null..32 — the shaft it takes
- `out` : strlist (required) — its two shafts, [a, b]
- `ratio` : num range -100..100 default 1 — the final drive: `in` turns this many times the mean of its two outs; 0.01 or more either way
- `limited_slip` : num range 1..10 — how many times faster one side turns before the torque goes to the other
- `lock` : signal range 0..1 — locked while it stands at 0.5 or over: both sides turn at one speed


<a id="clutch"></a>

## [clutch] Clutches (joins two shafts while engaged) (a list of rows)

joins its two shafts while it is engaged and cuts them while it is open: engaged turns `out` with `in`, one to one; no slip between
- `name` : id (required)
- `like` : str range null..32 — an earlier [[clutch]]'s name: copies that row's keys as it read them (its own `like` included); this row's own keys win key by key, and name is never copied
- `in` : str (required) range null..32 — the shaft it takes
- `out` : str (required) range null..32 — the shaft it turns
- `engage` : signal (required) range 0..1 — engaged while it stands at 0.5 or over


<a id="brake"></a>

## [brake] Brakes (hold shafts against turning) (a list of rows)

holds shafts against turning, through the ratios below them to their wheels and tracks: a brake on a wheel or a track holds it alone, one on a shaft above a diff holds both its sides; its ask works with the engine off, and the most any brake asks lights the brake lamps
- `name` : id (required)
- `like` : str range null..32 — an earlier [[brake]]'s name: copies that row's keys as it read them (its own `like` included); this row's own keys win key by key, and name is never copied
- `on` : strlist (required) — 1 to 64 shafts: a wheel's or a track's name, or a shaft a row gave a name
- `torque` : num (required) range 0..1000000 N m — on each shaft at an ask of 1
- `ask` : signal (required) range 0..1 — how much of it is on
- `unseated` : num range 0..1 default 1 — how much is on while nobody sits in the seat, in place of ask: 1 a parking brake, 0 one that lets an empty machine roll; on a machine with no seat the ask alone
- `rise_s` : num range 0..5 s default 0 — how long a whole ask takes to come on; let go, the brake is off at once


<a id="exciter"></a>

## [exciter] Exciters (a roller drum's vibration) (a list of rows)

the eccentric shaft that vibrates roller drums: while it runs its drums pack the ground toward the density vibration reaches (and, with level_s, even it across); it draws and sounds nothing itself (give it a [[loop_voice]], and shake the drawing with Body:nudge); needs [[wheel]] rows
- `name` : id (required)
- `on` : strlist (required) — 1 to 8 drum wheels (both halves of a wide drum), each a wheel with drum and in one exciter at most
- `run` : signal (required) range 0..1 — running while it stands at 0.5 or over
- `pack_s` : num (required) range 0.01..10 s — how long it takes to close 63% of the gap to the vibrated density: shorter packs faster
- `level_s` : num range 0.01..10 s — how long it takes to even most of the ground across under the drum; left out, it evens nothing


<a id="grade_hold"></a>

## [grade_hold] Grade hold (a list of rows)


- `name` : id (required)
- `body` : ref — body whose pitch and roll the readout shows (optional with edge = "pinned")
- `edge` : any (required) — the held edge: { body, across, width }, or the word "pinned" for the edge of what a bracket carries
- `engine` : ref (required)
- `tilt_lock` : bool
- `step` : num range 0.005..0.1
- `offset_max` : num range 0.1..5
- `releases` : ref

**[grade_hold.servo]**

- `drives` : ref (required) — the pumped hinge ram the hold drives (the lift)
- `slows` : ref (required) — the other pumped ram the hold slows while the hand works it (the curl)
- `gain` : num range 1..40 default 10 — ram rate asked per metre the edge is off the held surface
- `release` : num range 0..0.3 default 0.1 — lever share past which the hold lets go
- `ride` : num range 0..1 default 0 — the part of the machine's own lift at the edge that the hold removes
- `tip_deg` : num range 0..30 ° default 0 — tip given to a rolled-back tool when taking; 0 for none
- `keeps` : ref — with a [coupler]: the bucket ram, which keeps the pinned tool's attitude (required there)
- `swing` : ref — the swing, slowed as the arm is; the one servo ram that may turn for ever
- `press` : num range 0..2000000 N/m default 0 — hold_press: the most the hold presses the tool onto ground it cannot cut, per metre still to go


<a id="hitch"></a>

## [hitch] Pin hitch (a list of rows)


- `name` : id (required) — output coupled
- `body` : ref (required)
- `at` : vec3 (required) range -20..20 m default [0,0.6,-2] — the pin
- `couple` : signal (required) range 0..1 — its rise past 0.5 couples or sets down a trailer, e.g. attach.value
- `brake` : signal (required) range 0..1 — brake signal applied to the trailer, for example drive.brake
- `ask_reach` : num range 0.5..50 — default 4
- `keep_reach` : num range 0.5..100 — default 8, at least ask_reach
- `unseated` : enum one of whole|brake — how the trailer brakes when nobody sits in the seat
- `outlet` : signal range -1..1 — the rear outlets' spool a coupled tipping trailer's ram, or a towed item's `pump = "outlets"` ram, works off
- `takes` : any — kinds of the game's trailer the hitch accepts (by default the first three), and of the mods' trailers those whose [tow_eye] `like` it names; it does not decide what Hitch couples


<a id="tow_eye"></a>

## [tow_eye] Tow eye (a towed machine)

makes the item a towed machine, the other side of a pin hitch, `like` one of the game's trailers; everything else a trailer has is the item's own rows (a drawbar is a box of the frame's shape, a jack a foot body on a slider moved by a hand ram, a tipping bed a body on a hinge with an outlets ram); not beside a seat or tracks
- `eye` : vec3 (required) range -20..20 m — the eye, on the pin when coupled; z over 0
- `reach` : num range 0.01..2 m default 0.3 — how far the eye may stand off the pin across the ground and still couple
- `reach_y` : num range 0.01..2 m default 0.5 — and up or down; a coupling draws it up or down onto the pin at 0.10 m/s
- `draw_rate` : num range 0.01..5 m/s default 0.5 — how fast a coupling draws the eye onto the pin across the ground
- `yaw_max_deg` : num range 1..170 default 75 — the eye's turn on the pin each way about the pin, independent of pitch and roll (a semi-trailer turns 120 so the tractor can turn under it)
- `pitch_max_deg` : num range 1..89 default 30 — the eye's pitch on the pin each way; with roll_max_deg one elliptical cone
- `roll_max_deg` : num range 1..89 default 20
- `like` : enum default "trailer" one of trailer|bale_trailer|forward_station|wheeled_crusher|screener — the game's trailer whose pins take this one (the wheeled crusher's and the screener's eyes stand for the articulated hauler's and the big loader's higher pins, not the truck's)
- `jack` : ref — the slider whose child is the leg the nose stands on when set down: hanging from the root, its axis straight down [0, -1, 0] from 0 wound up to its max, nothing hanging from its child


<a id="winch"></a>

## [winch] Winch

a rope drum on the first body; a player on foot hooks its end to a recovery point or a tree
- `mount` : vec3 range -20..20 m default [0,0,0] — the fairlead's mouth, in the item's frame
- `rated` : num range 5000..200000 N default 73000 — the pull the drum stalls at
- `rate` : num range 0.02..1 m/s default 0.24 — pull-in speed under load, falling to zero at the rated pull
- `free_rate` : num range 0.02..3 m/s default 1.35 — speed of slack line, both reeling in and paying out
- `slack_n` : num range 0..20000 N default 2000 — line tension counted as slack below this
- `spool_n` : num range 0..500 N default 30 — the free-spooling drum's drag
- `max_length` : num range 3..60 m default 25 — line on the drum
- `rope_radius` : num range 0.003..0.03 m default 0.0125 — half the rope's thickness
- `rope_kg_m` : num range 0.1..4 kg/m default 1 — the rope's mass a metre
- `rope_kn` : num range 200..85000 kN default 3600 — stiffness of the rope (pull taken by a stretch its own length)
- `remote_mount` : vec3 range -20..20 m default [0,0,0] — resting place of the hand remote
- `home_m` : num range 0.1..0.8 m default 0.12 — length of line left when a loose hook returns to the fairlead
- `home_ease_s` : num range 0..1.5 s default 0.3 — time the returning hook takes to settle into the fairlead
- `lever` : signal range -1..1 — the seat's drum lever, a control's value: in above 0, out below (left out: the remote alone works it)


<a id="deck"></a>

## [deck] Deck

a flat load deck: a loose dirt bike standing on it is carried as the machine's load
- `body` : ref (required) — the body that is the deck


<a id="bracket"></a>

## [bracket] Attachment bracket

a wheel loader's bracket: what it pins hangs on its hooks (needs a seat)
- `body` : ref (required) — the bracket body
- `bar` : vec3 (required) range -20..20 m default [0,0,0] — the hook shaft where attachments' hooks seat
- `curl` : ref (required) — the ram that curls the bracket; it works the joint that has the bracket body as its child
- `release` : any (required) — the arm-lowering hinge with its lower stops: { joint, min_deg, float_min_deg } (the second for nothing pinned, the third for a pinned plow)
- `lock` : signal (required) range 0..1 — lock switch: a rise past 0.5 is a press (works with the engine off)
- `slew` : signal range -1..1 — slew lever handed to what is pinned
- `lock_reach` : num range 0..1 m default 0.3 — the farthest a hook seat may be from the shaft for the lock switch to pull it in
- `assist_s` : num range 0.05..5 s default 0.5 — shortest time a draw home takes
- `ask_reach` : num range 0.5..50 m default 4 — distance within which a guest asks the host for an attachment
- `keep_reach` : num range 0.5..100 m default 8 — distance beyond which the host takes it back (at least ask_reach)
- `takes` : strlist — what the station puts on the bracket, each once
- `start` : enum one of bucket|large_bucket|loader_planing_bucket|loader_rock_bucket|plow|flipper|forks|jib — tool a new machine starts with (one of takes)


<a id="hooks"></a>

## [hooks] Attachment hooks

turns this item into an attachment that hangs on a loader's bracket; beside it the item may only have a name, one body, a model, a bucket and recovery points
- `offset` : vec3 range -20..20 m default [0,0,0] — the body's origin, measured in the coupler's frame, when the attachment hangs
- `bar` : vec3 (required) range -20..20 m default [0,0,0] — the shaft position in the coupler's frame these hooks were built for
- `ear_x` : num (required) range 0.01..5 m default 0.5 — the distance from the centre line to each ear, left and right
- `seat_radius` : num (required) range 0.005..1 m default 0.05 — radius of each hook seat


<a id="bucket"></a>

## [bucket] Bucket

makes a hooked attachment a bucket: its one body must cut; what it scoops is its load
- `half_width` : num (required) range 0.05..10 m default 1 — half of the width that the cut is measured over
- `depth` : num (required) range 0.05..10 m default 1 — reach of the cutting edge forward
- `wall_height` : num (required) range 0.05..10 m default 0.5 — height of the side plates over the floor
- `heap` : num range 0..5 m default 0 — how far the load may heap over the box
- `load_half_width` : num range 0.05..10 m — half of the free width between the two side plates
- `floor_y` : num range -20..20 m — top of the floor plate
- `back_z` : num range -20..20 m — face of the back plate
- `lip_z` : num range -20..20 m — the lip, ahead of the back
- `guard_back` : any — [z, y] of the underside of the spill guard at the point it leaves the back plate
- `guard_front` : any — [z, y] of the spill guard's front edge
- `strike_lip` : any — [z, y] of the cutting edge


<a id="coupler"></a>

## [coupler] Quick coupler (S70)

an excavator's S70 quick coupler: pins the game's buckets and every item with [s_pins]; one a machine, needs a seat, not beside [bracket] or [[hitch]]
- `body` : ref (required) — the coupler: the child of one hinge, with no shape
- `ram` : ref (required) — the ram that curls the coupler, on its hinge
- `lock` : signal (required) — its rise past 0.5 is the lock switch's press
- `meets` : strlist — the bodies a pinned tool meets as steel once it stands clear of each
- `start` : enum one of excavator_bucket|planing_bucket|rock_bucket — the tool a site that names none starts the item with pinned
- `wedge` : ref — the model's part drawn as the lock's wedge


<a id="s_pins"></a>

## [s_pins] S pins (tool of the S70 standard)

makes this item a tool for an S70 quick coupler, as [hooks] does for a loader's bracket; beside it only name, one body, model, bucket and recovery points
- `pins` : any (required) — two points [x, y, z], each x = 0, 0.678 m apart within 5 mm: the one the coupler's seat end takes, then the one its wedge locks
- `stand_deg` : num range -180..180 — let go or set down, the tool is turned this far about its frame's x before it stands on its lowest corner (default 0; 90 stands a claw whose +z runs down its turning axis on its teeth)


<a id="catch"></a>

## [catch] Catch (a claw's grip)

the game claw's catch on a tool's or an attachment's two jaws, beside [hooks] or [s_pins]: while the carrier's seat closes the jaws, a rock both squeeze is welded to the body 'on' and carried; each jaw hangs on that body by a hinge a ram works
- `on` : ref (required) — the body a caught rock is welded to: the one both jaws hang on (a claw's rotor)
- `jaws` : strlist (required) — jaw a's and jaw b's bodies, each hung on 'on' by a hinge with a ram
- `mass` : num range 0..100000 — what a caught rock weighs in the solve while held (the rest of its weight a force down on it): 0 keeps its own (default 0); the game claw's is 200
- `grip_lead` : num range 0.05..1 — the share of its ram's give past which a closing jaw counts as stalled on what it closes on (default 0.9)
- `grip_s` : num range 0..5 — how long both jaws must stand stalled before what bridges them is caught (default 0.17 s)
- `bridge_m` : num range 0..1 — how far apart two rocks' bounds may stand and still count as one pressed against the other (default 0.03 m)
- `squeeze_share` : num range 0..1 — the share of a rock's push on a jaw that must point outward across the jaws for the jaw to be squeezing it (default 0.25)


<a id="container"></a>

## [container] Container (a bed's load) (a list of rows)


- `name` : id (required) — name a ram uses to refer to this load
- `body` : ref (required) — the body with the hopper shape, or whose frame its own hopper or box stands in
- `crown` : num range 0..5 m default 1 — height the load may heap above the rails before spilling; required with a body's hopper shape, 0 with its own hopper
- `load_rise` : num range 0..5 m default 0.5 — required with a body's hopper shape, 0 with its own hopper
- `metal` : bool
- `tip` : ref — hinge the body tips on; the container's body is its child
- `sells` : bool — the load sells at a selling point off the map
- `box` : any — a plain box in place of a hopper: { half_width, floor_y, top_y, front_z, rear_z }, all required, each run at least 0.05 m; the body has no hopper shape and the container no crown or load_rise
- `gate` : any — a tailgate that is a body of its own on a plain hinge: { joint, latch_deg, open_deg }, 0.1 to 90 degrees each; needs tip; no ram on its hinge; not with a [[tailgate]]
- `hopper` : any — its own hopper: { floor_half_width, rail_half_width, floor_y, knee_y, rail_y, front_z, chute_z, lip_z, lip_rise, front_lean_deg }, all required (the body `hopper` shape's figures less thickness); not with box or a body's hopper shape
- `mouth` : any — a hole in its floor: { at, half [x, z], draw_lps, into (an [[intake]]) }, all required; the load drains out as loose material (the game crusher's hopper draining into its jaw); not with tip or gate


<a id="tailgate"></a>

## [tailgate] Tailgate (a list of rows)


- `name` : id (required)
- `container` : ref (required)
- `pivot` : vec3 (required) range -20..20
- `foot` : vec3 (required) range -20..20
- `bend` : vec3 (required) range -20..20
- `top` : vec3 (required) range -20..20
- `half_width` : num (required) range 0.05..10
- `thickness` : num (required) range 0.04..1
- `open_deg` : num range 0..90
- `chain_eye` : vec3 (required) range -20..20 — x over 0
- `chain_slack` : num (required) range 0..5
- `chain_anchor` : any (required) — chain mount: { body, at } with a positive x
- `removable` : bool
- `part` : ref — the model part that draws the gate


<a id="belt"></a>

## [belt] Belts (a conveyor) (a list of rows)

a conveyor belt: a loop of segments (the rig file's [loop.<name>]) that runs at the share its step script runs it at, carries what is laid on it and pours it over its head; needs [model] with a rig holding the loop, and a step script
- `name` : id (required) — what scripts name it by, machine.belt(name)
- `body` : ref — the body whose frame the loop stands in (default the first)
- `loop` : str (required) range null..32 — the [loop.<name>] of the rig file
- `speed` : num (required) range 0.1..10 m/s — its speed at full run; the game crusher's belt 3.0
- `area` : num (required) range 0.001..2 m2 — the cross-section of the load it carries; the game crusher's 0.14
- `rider_lift` : num range 0..0.5 m default 0.05 — how far over the belt the load is drawn
- `hood` : any (required) — the head chute: { front, foot }, each -5 to 5 m: its front wall `front` m ahead of the head pulley's centre along the belt, `foot` m over it (the game crusher's 0.55 and -0.50)
- `drop` : num range 0..5 m default 0.3 — where what is laid on it lands, this far past the tail pulley


<a id="intake"></a>

## [intake] Intakes (loose material onto a belt) (a list of rows)

a box on one of the machine's bodies that takes the loose material lying in it and lays it on one of its belts, at the share its step script runs it at (Intake:run); needs a step script
- `name` : id (required) — what scripts name it by, machine.intake(name)
- `body` : ref (required)
- `at` : vec3 (required) range -50..50 m — the box's centre, in the item's frame
- `half` : vec3 (required) range 0.01..20 m — the box's half extents along the body's axes
- `rate` : num (required) range 1..5000 l/s — the most it takes a second
- `onto` : ref (required) — the belt it lays what it takes on
- `crush` : bool — a hard material goes on as its fines, counted toward the crush tasks
- `take_depth` : num range 0.01..20 m — how deep a layer at the box's bottom it takes from (default the whole box)


<a id="shaker"></a>

## [shaker] Shakers (a hopper that makes its rocks jump) (a list of rows)

a box that shakes the loose rocks lying in it so they come down to the jaw, at the share its step script runs it at (Shaker:run); needs a step script
- `name` : id (required) — what scripts name it by, machine.shaker(name)
- `body` : ref (required)
- `at` : vec3 (required) range -50..50 m — the box's middle, in the item's frame
- `half` : vec3 (required) range 0.05..20 m — the box's half extents along the body's axes
- `rim` : num (required) range 0..40 m — how high over the box's floor a rock's underside may stand to be kicked
- `hop_mps` : num range 0..10 m/s default 0 — the kick at a share of 1; none only keeps its rocks awake
- `hop_s` : num range 0.02..10 s default 0.35 — how often each rock is kicked
- `hop_spin` : num range 0..20 rad/s default 0 — the most spin a kick adds at a share of 1
- `hop_in` : num range 0..2 default 0 — the share of the kick toward the box's middle
- `also` : any — 1 to 4 more boxes of its region on the same body: { at = [x, y, z], half = [x, y, z] }
- `metal` : bool — a rock falling onto the machine's bodies in the region is heard landing on a metal bed


<a id="jaw"></a>

## [jaw] Jaw (a rock crusher's jaw) (a list of rows)

the game's wheeled crusher's rock jaw: takes rock bodies at its mouth whole, or breaks one too big, and chews it onto a belt; works at the share its step script runs it at (Jaw:run); needs a step script and a belt
- `name` : id (required) — what scripts name it by, machine.jaw(name)
- `body` : ref (required) — the body the mouth rides
- `onto` : ref (required) — the belt it chews onto
- `at` : vec3 (required) range -50..50 m — the middle of the mouth's opening, in the item's frame
- `half` : any (required) — the opening's half span [across, along], 0.05 to 10 m each
- `reach` : num (required) range 0..5 m — how far past the opening's edge a rock's middle still stands at the mouth (the game's 0.30)
- `lift` : num (required) range 0..5 m — how far over the opening a rock's underside still stands at the mouth (the game's 0.60)
- `chamber` : num range 0..20 m default 0 — how far under the opening a rock's middle still stands at the mouth
- `fit` : any (required) — [least, middle]: the largest least and middle extents of a rock taken whole, 0.01 to 20 m each (the game's 1.7 and 2.1)
- `whole_m3` : num (required) range 0.001..100 — the largest rock taken whole, m3 (the game's 0.8)
- `break_s` : num (required) range 0.01..60 s — the jaw's work on a rock too big before it breaks it
- `break_lift` : num (required) range 0..5 m — how low over the opening a rock too big rests before it is broken
- `break_throw` : num (required) range 0..1 — the share of a blast's speed the pieces are thrown at
- `rate_lps` : num (required) range 1..5000 l/s — the fines it lays on its belt a second
- `yield` : num (required) range 0.1..10 — the m3 of fines a m3 of rock gives
- `crush` : bool — what it chews counts toward the crush tasks and rock crushed
- `draw` : any (required) — what is drawn alone: { fixed_top, fixed_foot, swing_top, swing_foot [y, z each], stroke_s, parts, least_m3, swing (a model part) }


<a id="value"></a>

## [value] Values (a number the step script sets) (a list of rows)

a number of the machine's own that its step script sets (Value:set) and everything else reads: other rows as a signal, scripts by handle, other players' games as the owner's; each takes one of the 32 state slots; needs a step script
- `name` : id (required) — what scripts name it by, machine.value(name); its output is <name>.value, -1000 to 1000


<a id="recovery"></a>

## [recovery] Recovery / tow points (a list of rows)


- `body` : ref (required)
- `side` : enum (required) default "front" one of front|rear|left|right — which side the drawn tow eye faces
- `name` : str range null..32 — word used for this point in the chain's captions (for example hook); default its side's eye
- `at` : vec3 (required) range -20..20 m default [0,0.6,0]
- `through` : vec3 range -1..1 — direction a hook passes through the point (unit vector)
- `drawn` : bool — draw the game's tow eye here? (default true)
- `face` : vec3 range -1..1 — direction the tow eye points, if not the way of its side
- `ring` : ref — a ring of the model that hangs on a pin here (needs [model] and <ring>_tip, <ring>_hinge, <ring>_face parts)


<a id="rings"></a>

## [rings] Tow rings

swings every ring a [[recovery]] names (needs a recovery point with a ring)
- `length` : num range 0.005..0.5 m default 0.09 — the pendulum's length
- `damping` : num range 0..2 default 0.12 — its rub on the pin
- `max_deg` : num range 1..180 ° default 170 — largest angle the ring swings away from hanging straight down
- `tug` : num range 0..50 g default 10 — pull of a hooked chain on the ring's bow, in g


<a id="model"></a>

## [model] Model


- `file` : str (required) range null..64 — the packed .mesh beside the item
- `axes` : any — which model axes are the item's x, y, z; default ["left","up","forward"]
- `offset` : vec3 range -1000..1000 m — where the model's own origin sits in the item's frame
- `rig` : str range null..64 — rig file (.toml): drawn belt shoes, wheels, cylinders, hoses
- `walk` : str range null..64 — walk surface (.toml)
- `coarse` : str range null..64 — far copy (.coarse) of this exact .mesh
- `inside` : strlist — parts shown only from the cab (names or beginnings of names)
- `lit` : strlist — parts drawn self-lit
- `leave_out` : strlist — parts that are never drawn, together with everything hanging from them: pieces the model holds for another machine to draw
- `part_color` : any — colours for named parts: { part = [r, g, b] }
- `walk_bodies` : strlist — which body each walk-surface body number stands for, from 0
- `color` : vec3 range 0..1 — body colour: the paint slot
- `trim` : vec3 range 0..1
- `station_color` : vec3 range 0..1 — colour of the game's plain tracks where no rig draws any
- `frames` : any — 1..64 frames the rig file names by number: { body, at } or { tailgate }
- `see` : bool — glass parts that let the driver show through from outside (needs inside)
- `rot_deg` : vec3 range -360..360 ° — the model turned further about the item's axes after axes
- `leave_out_named` : strlist — as leave_out, but each entry is a whole part name

**[model.paint]**



<a id="hose"></a>

## [hose] Hoses (a list of rows)

drawn-only hydraulic hoses between two parts of the model; their lengths together at most 64 m; needs [model]
- `from` : ref (required) — the part the first fitting is on
- `at` : vec3 (required) range -20..20 m default [0,0,0] — the first fitting's end, in that part's frame
- `out` : vec3 (required) range -1000..1000 default [0,1,0] — the way the hose leaves the first fitting; not zero
- `to` : ref (required) — the part the second fitting is on
- `to_at` : vec3 (required) range -20..20 m default [0,0,0]
- `to_out` : vec3 (required) range -1000..1000 default [0,1,0]
- `length` : num (required) range 0.05..4 m default 1 — longer than the fittings stand apart it hangs; shorter, it is drawn stretched
- `radius` : num range 0..0.1 m default 0 — 0, or 0.005 to 0.1; 0 takes [hose_look]'s
- `guard` : bool default false — wound in a spiral guard
- `guard_color` : any — [r, g, b], each 0 to 1; only with guard = true


<a id="hose_look"></a>

## [hose_look] Hose look

the look every hose shares; needs [model]
- `radius` : num range 0.005..0.1 m default 0.022
- `pitch` : num range 0..0.5 m default 0.045 — one turn of a guard's spiral; 0 draws every hose bare, otherwise 0.02 to 0.5
- `gap` : num range 0..0.9 default 0.25
- `handle` : num range 0.05..1 default 0.4
- `color` : any — [r, g, b], each 0 to 1; near black by default
- `guard_color` : any — [r, g, b]; yellow by default


<a id="lamp"></a>

## [lamp] Lamps (a list of rows)


- `part` : ref (required)
- `kind` : enum one of tail|marker|backup — default: a headlight
- `at` : vec3 (required) range -1000..1000 — in that part's frame
- `aim` : vec3 (required) range -1000..1000


<a id="wipers"></a>

## [wipers] Wipers


- `sweep_deg` : num (required) range 1..180
- `period_s` : num (required) range 0.1..10


<a id="exhaust"></a>

## [exhaust] Exhaust


- `part` : ref (required)
- `at` : vec3 (required) range -1000..1000
- `aim` : vec3 (required) range -1000..1000


<a id="warning_light"></a>

## [warning_light] Warning light


- `part` : ref (required)
- `at` : vec3 (required) range -1000..1000


<a id="tell_tale"></a>

## [tell_tale] Tell-tales (a list of rows)


- `part` : str (required) range null..64 — part name, or the start of one
- `when` : enum (required) one of park_brake|warning_light


<a id="key_fob"></a>

## [key_fob] Hanging in the cab (a list of rows)


- `part` : ref (required)
- `length` : num (required) range 0.005..0.5
- `damping` : num (required) range 0..2
- `max_deg` : num (required) range 1..180


<a id="driver"></a>

## [driver] Driver (a list of rows)

a driver on a rim may also throw a shift lever with the right hand (the shift table's keys)
- `seat` : ref (required)
- `clip` : str (required) range null..64
- `on` : ref (required)
- `hands` : any (required)
- `feet` : any (required)
- `turns` : any — extra turns for the figure's joints (at most 32): { joint = [x, y, z] in degrees }

**[driver.rim]**

- `wheel_ratio` : num range 0..40 default 15 — how many times the wheel turns per turn of the front wheels
- `wheel_rate_deg` : num range 100..2000 default 365 — fastest the drawn wheel may turn, degrees per second
- `wheel_accel_deg` : num range 0..6000 default 0 — how quickly the wheel's turning speed may change; 0 for steady
- `hand_over_deg` : num range 0..150 default 120 — how far the pushing hand carries on past the top before letting go
- `hand_down_deg` : num range 30..180 default 105 — reach of the pulling hand beyond the top before it regrips
- `hand_gap_deg` : num range 0..90 default 30 — gap a returning hand keeps from the other hand
- `hand_move_s` : num range 0.05..1 default 0.22 — time for a hand to move to its next grip on the rim
- `hand_home_s` : num range 0.05..2 default 0.5 — seconds a hand going home takes across the wheel
- `hand_rest_open` : num range 0..1 default 0.6 — how open the hands are when resting on a still wheel
- `hand_shuffle_deg` : num range 0..90 default 0 — if set, a no-go arc at the top: hands shuffle either side of it
- `hand_top_deg` : num range 0..120 default 0 — arc past the top where a hand takes its full hand_top turn
- `hand_top_l` : vec3 range -180..180 ° default [0,0,0] — extra turn of the left hand about its grip mark near the top
- `hand_top_r` : vec3 range -180..180 ° default [0,0,0] — extra turn of the right hand about its grip mark near the top
- `hand_fast_from` : num range 50..1000 default 200 — wheel speed below which the hands keep their normal rhythm
- `hand_fast_at` : num range 100..1500 default 365 — degrees a second from which they crank hardest
- `hand_down_fast_deg` : num range 60..180 default 150 — the pulling hand's stroke there
- `hand_move_fast_s` : num range 0.05..1 default 0.14 — a move's seconds there
- `hand_lift_over` : num range 0..0.3 m default 0.06 — how high a hand lifts passing over the other arm
- `hand_lift_under` : num range 0..0.3 m default 0.02 — and going under it, or home
- `hand_open` : num range 0..1 default 0.8 — how open a hand is midway through a move
- `hand_elbow` : num range 0..1 default 0.6 — how far the elbows swing down and out


<a id="screen"></a>

## [screen] Grade screen (a list of rows)


- `name` : id (required)
- `anchor` : ref (required)
- `needle` : ref — required on the grade page, refused on the dig page
- `from_needle` : vec3 range -0.3..0.3 — required on the grade page, refused on the dig page
- `half` : any — required on the grade page, refused on the dig page
- `hold` : ref (required)
- `rev` : signal (required) range 0..20000
- `rev_full` : num (required) range 1000..20000
- `gauge_s` : num (required) range 0.001..5
- `page` : enum default "grade" one of grade|dig — the dozer's grade page, or the excavator's dig page
- `marks` : strlist — the dig page's middle and the ends of its half width and height (three part names); required on the dig page


<a id="light_bar"></a>

## [light_bar] Light bars (a list of rows)


- `screen` : ref (required)
- `hold` : ref (required)
- `end` : enum (required) one of left|right
- `at` : vec3 (required) range -0.6..0.6
- `turn_deg` : num (required) range -60..60
- `height` : num (required) range 0.02..0.4
- `width` : num (required) range 0.01..0.1
- `step` : num (required) range 0.005..0.3


<a id="engine_voice"></a>

## [engine_voice] Engine voice (a list of rows)


- `name` : id (required)
- `engine` : ref (required)
- `gain` : num range 0..20
- `cylinders` : int range 1..8
- `strokes` : int range 2..4
- `ignition` : enum one of spark|compression
- `samples` : any — 1..8 loops: { file, rpm = 1..20000, at_rpm }
- `sample_gain` : num range 0..20
- `start` : any — { file, gain, fade_s, rpm, settle_s }
- `load_lift` : num range 0..1 default 0.4 — how much of the exhaust level appears only under load (higher: quieter idle)
- `cab_fan` : num range 0..10 default 1 — level of the cab blower heard from the cab; 0 for none
- `firing_order` : any — order the cylinders fire in, each once; a repeat reverts to the usual order
- `runners_m` : any — length of each exhaust runner; longer delays and softens the pulse
- `runner_loss_db` : num range -60..60 default 0 — loss per metre of runner, in dB
- `pipe_m` : num range 0.05..20 m default 1.4 — pipe length from the manifold to the muffler
- `muffler_m` : num range 0.05..20 m default 0.7 — The muffler's expansion chamber.
- `stack_m` : num range 0.05..20 m default 1.1 — pipe length from the muffler to the outlet
- `muffler_area` : num range 0..100 default 6 — muffler cross-section relative to the pipe: bigger is quieter
- `stack_area` : num range 0..100 default 1 — outlet stack cross-section relative to the pipe
- `packing_hz` : num range 10..24000 default 1200 — high cut of the muffler packing: lower sounds duller
- `outlet_hz` : num range 10..24000 default 1200 — The open outlet's cut.
- `knock` : num range 0..20 default 1 — loudness of the combustion knock in the block
- `block_modes_hz` : any — five resonant pitches of the engine block: lower sounds like a bigger engine
- `mode_q` : num range 0.1..200 default 16 — How long the resonances ring.
- `valves` : num range 0..20 default 1 — valve-train noise level (four-stroke only); 0 for none
- `turbo` : num range 0..20 default 1 — turbo whistle level; 0 for no turbo
- `spool_s` : num range 0..20 s default 1 — turbo spin-up time
- `fan` : num range 0..20 default 1 — The cooling fan.
- `intake` : num range 0..20 default 0 — intake roar level, opening with the throttle; 0 for none
- `intake_hz` : num range 10..24000 default 110 — air-box resonance pitch: a bigger box is lower
- `rocking` : num range 0..20 default 1.4 — level of the engine rocking on its mounts at firing rate
- `idle_charge` : num range 0..20 default 0.25 — spark-engine charge noise with the throttle closed
- `wander` : num range 0..1 default 0.012 — slow revs hunting at idle, as a share of the revs
- `sample_db` : any — per-loop level offsets in dB, in the order the loops are listed
- `sample_load_db` : num range -40..40 default 0 — how much louder the loops get at full load
- `sample_stretch` : num range 0..10 — limit on speeding up or slowing a loop relative to its recording
- `sample_model` : num range 0..10 default 0 — level of the synthesized engine underneath the loops


<a id="pump_voice"></a>

## [pump_voice] Pump voice (a list of rows)


- `pump` : ref (required)
- `relief` : any — { file, gain, pitch }
- `whine` : bool — off plays only the relief valve sound


<a id="track_voice"></a>

## [track_voice] Track voice (a list of rows)


- `speeds` : any (required) — { left = "drive.left_speed", right = "drive.right_speed" }
- `hits` : any (required) — 1..64 WAV names, softest to hardest
- `beds` : any — up to 8: { file, speed }
- `hit_gain` : num range 0..20 default 0.5 — The hits' level.
- `bed_gain` : num range 0..20 default 1 — loudness of the bed loops; 0 leaves just the hits
- `bed_stretch` : num range 1..4 default 1.25 — how far a bed loop may be sped up or slowed
- `full_speed` : num range 0.05..20 m/s default 1.5 — belt speed that plays the hardest hits
- `pick_spread` : num range 0..1 default 0.35 — randomness in choosing a hit from the bank
- `pitch_spread` : num range 0..1 default 0.04 — random pitch variation of each hit
- `level_spread_db` : num range 0..20 default 2 — random level variation per hit, in dB
- `asphalt_hz` : num range 20..24000 default 20000 — low-pass on the asphalt sound; 20000 means none
- `dirt_hz` : num range 20..24000 default 5000 — low-pass on the dirt sound; 20000 means none
- `grass_hz` : num range 20..24000 default 4500 — low-pass on the grass sound; 20000 means none
- `gravel_hz` : num range 20..24000 default 8000 — low-pass on the gravel sound; 20000 means none
- `mud_hz` : num range 20..24000 default 2500 — low-pass on the mud sound; 20000 means none
- `snow_hz` : num range 20..24000 default 3000 — low-pass on the snow sound; 20000 means none
- `asphalt_gain` : num range 0..20 default 1 — loudness of the tracks on asphalt
- `dirt_gain` : num range 0..20 default 1 — loudness of the tracks on dirt
- `grass_gain` : num range 0..20 default 1 — loudness of the tracks on grass
- `gravel_gain` : num range 0..20 default 1 — loudness of the tracks on gravel
- `mud_gain` : num range 0..20 default 1 — loudness of the tracks on mud
- `snow_gain` : num range 0..20 default 1 — loudness of the tracks on snow


<a id="klonk"></a>

## [klonk] Klonk voice (a list of rows)


- `name` : id (required)
- `files` : any (required) — 1..16 WAV names, softest first
- `gain` : num range 0..20
- `pitch` : num range 0..1 default 0 — random pitch variation of each klonk; 0 plays as recorded
- `spread` : num range 0..1 default 0 — randomness in choosing a take from the bank by hardness
- `rattle_s` : num range -1..2 s default 0.12 — delay of the rattle after a landing klonk; negative for none
- `pinned` : bool — this klonk belongs to the bucket pinned on a bracket (true only with a bracket); the keys below need it
- `wiggles` : strlist — takes for the tilt's jerks
- `wiggle_gain` : num range 0..20 default 0.35
- `wiggle_pitch` : num range 0..1 default 0
- `slams` : strlist — takes for the bucket coming down on the ground, softest first
- `slam_gain` : num range 0..20 default 1
- `slam_pitch` : num range 0..1 default 0
- `hit_from` : num range 0..20 default 0.4 — the downward speed above which the bucket plays a slam
- `hit_hard` : num range 0.01..50 m/s default 1.2 — speed of the hardest slam
- `bang_from` : num range 0..20 default 0.2
- `bang_hard` : num range 0.01..50 m/s default 1.5
- `slam_soft_gain` : num range 0..20 default 1 — only with a coupler: a bucket's slam level on soft ground
- `slam_soft_hz` : num range 20..20000 Hz default 20000 — only with a coupler: the low pass that dulls the slam on soft ground; 20000 is none
- `bangs` : any — a klonk that rings on another machine's bang without being the pinned bucket's


<a id="horn"></a>

## [horn] Horn (a list of rows)


- `control` : ref — hold control that sounds the horn; unset uses the game's horn key
- `file` : str (required) range null..64 — the horn's WAV
- `release_s` : num (required) range 0.05..30 — point in the take where its release tail starts, counted back from the end
- `pitch` : num range 0.5..2


<a id="bed_voice"></a>

## [bed_voice] Bed voice (a list of rows)


- `container` : ref (required)
- `bed_down` : any (required) — 1..16 WAV names
- `bed_up` : any (required) — 1..16 WAV names
- `bed_down_gain` : num range 0..20 default 0.4 — Their levels.
- `bed_up_gain` : num range 0..20 default 0.4 — Their levels.
- `bed_from` : num range 0..1 default 0.3 — share of full lever rate above which a stop makes a klonk
- `hydraulic_raise` : str range null..64 — WAV name: hydraulic loop while the bed rises
- `hydraulic_lower` : str range null..64 — WAV name: hydraulic loop while the bed lowers
- `hydraulic_gain` : num range 0..20 default 0.04 — level of the hydraulic loops at full lever rate
- `plate_gain` : num range 0..20 default 0 — ring of the steel floor when material lands on it; 0 for none
- `plate_hz` : num range 20..24000 default 90 — lowest ring frequency of the floor
- `plate_top_hz` : num range 20..24000 default 4000 — highest ring frequency of the floor
- `plate_modes` : int range 1..32 default 16 — number of ring modes spread between those two
- `plate_decay_s` : num range 0.01..10 s default 0.6 — How long the lowest rings.
- `plate_cover_m` : num range 0.001..5 m default 0.04 — depth of material that damps the floor's ring to a third
- `land_full_kg_s` : num range 1..100000 default 400 — fill rate that makes the floor ring fully
- `plate_delay_s` : num range 0..5 s default 0.45 — lag between material entering and striking the floor
- `bed_sounds` : any — per material, which game sound the bed uses instead of the material's own
- `klonk_pitch` : num range 0..1 default 0 — random pitch variation of each klonk (also applies to the jolts)
- `bang_from` : num range 0..20 default 0.2 — speed of a bump from another machine at which klonks begin (also used by the jolts)
- `bang_hard` : num range 0.01..50 m/s default 1.5 — closing speed that gives the hardest klonk (also the jolts)


<a id="jolt_voice"></a>

## [jolt_voice] Jolt voice (a list of rows)


- `bodies` : strlist (required) — 1 to 4 body names
- `jolt_klonks` : any (required) — 1..16 WAV names
- `jolt_gain` : num range 0..20 default 0.4 — Their level.
- `jolt_from` : num range 0..20 default 1 — lowest jolt that plays one, while moving above 0.5 m/s
- `jolt_hard` : num range 0.01..50 m/s default 3 — jolt that plays the hardest take, while moving
- `crash_from` : num range 0..20 default 1 — lowest knock that plays one, standing or moving
- `crash_hard` : num range 0.01..50 m/s default 2.5 — knock that plays the hardest take
- `crash_gain` : num range 0..20 default 1 — a knock's level relative to jolt_gain
- `land_from` : num range 0..20 default 0.4 — lowest speed lost on landing that plays one (machine standing)
- `land_hard` : num range 0.01..50 m/s default 1.5 — speed lost on landing that plays the hardest take
- `land_rattle_s` : num range -1..2 s default 0.12 — delay of the bed's rattle after a landing klonk; negative for none
- `klonk_pitch` : num range 0..1 default 0 — random pitch variation of each klonk; must equal the bed voice's if both state it
- `bang_from` : num range 0..20 default 0.2 — closing speed where bump klonks start; must equal the bed voice's if both state it
- `bang_hard` : num range 0.01..50 m/s default 1.5 — closing speed of the hardest bump klonk; must equal the bed voice's if both state it


<a id="drive_voice"></a>

## [drive_voice] Drive voice (a list of rows)


- `driveline_whine` : num range 0..1 default 0 — level of the gear whine at driveline_speed
- `driveline_hiss` : num range 0..1 default 0 — level of the driveline hiss at driveline_speed
- `driveline_hz` : num range 20..24000 default 1050 — pitch of the whine at driveline_speed (rises with ground speed)
- `driveline_speed` : num range 0.1..50 m/s default 8 — 
- `driveline_hiss_hz` : num range 20..24000 default 1500 — The hiss band's centre.
- `driveline_coast` : num range 0..10 default 1 — extra loudness of whine and hiss when coasting
- `brake_hiss` : str range null..64 — WAV name: air-brake hiss when the machine stops with the pedal released
- `brake_hiss_gain` : num range 0..20 default 0.3 — level of the brake hiss
- `brake_hiss_from` : num range 0..50 m/s default 2 — speed the machine must have reached since the last hiss for another
- `brake_hiss_pitch` : num range 0..1 default 0 — random pitch variation of the brake hiss
- `park_brake` : str range null..64 — WAV name: sound of setting or releasing the parking brake
- `park_brake_gain` : num range 0..20 default 1 — 
- `ground_asphalt` : str range null..64 — WAV name: driving loop on asphalt
- `ground_dirt` : str range null..64 — WAV name: driving loop on dirt
- `ground_grass` : str range null..64 — WAV name: driving loop on grass
- `ground_gravel` : str range null..64 — WAV name: driving loop on gravel
- `ground_mud` : str range null..64 — WAV name: driving loop on mud
- `ground_snow` : str range null..64 — WAV name: driving loop on snow
- `ground_asphalt_gain` : num range 0..20 default 1 — loudness of the asphalt loop
- `ground_dirt_gain` : num range 0..20 default 1 — loudness of the dirt loop
- `ground_grass_gain` : num range 0..20 default 1 — loudness of the grass loop
- `ground_gravel_gain` : num range 0..20 default 1 — loudness of the gravel loop
- `ground_mud_gain` : num range 0..20 default 1 — loudness of the mud loop
- `ground_snow_gain` : num range 0..20 default 1 — loudness of the snow loop
- `ground_speed` : num range 0.1..50 m/s default 3 — speed at which the ground loops reach full level
- `rolling_gain` : num range 0..20 default 1 — The synthesized rolling's level.


<a id="ram_voice"></a>

## [ram_voice] Ram voice (a list of rows)


- `ram` : ref (required) — the ram whose joint's speed it plays by
- `hydraulic_raise` : str range null..64 — WAV name: loop while the joint rises
- `hydraulic_lower` : str range null..64 — WAV name: loop while the joint comes down
- `hydraulic_gain` : num range 0..20 default 0.04 — level at a full lever's rate


<a id="loop_voice"></a>

## [loop_voice] Loop voices (a recording played round) (a list of rows)

a recording played round as recorded, at its gain times the share the render script plays it at (Voice:play); silent until it is played; plays on every game
- `name` : id (required) — no other voice row's name; what machine.voice finds it by
- `file` : str (required) range null..64 — a WAV beside the item
- `gain` : num range 0..20 default 1 — its level at a share of 1
- `ease_s` : num range 0.01..10 s default 0.3 — how long its level takes to come most of the way to what the render script last played
- `start` : any — a take played once each time the script's level rises from 0, before the loop: { file (a WAV, required), gain (0 to 20, default 1), fade_s (0 to 10, default 0.2: the crossfade into the loop at the take's end) }


