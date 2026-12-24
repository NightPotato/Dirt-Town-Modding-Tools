# Drive, wheels and towing

The **Drive** tab of the bottom panel holds what makes the machine move and what it couples to: the seat, engine, tracks or wheels, the drive, and the hitch, tow eye, winch, deck and attachment bracket. Each table is a form, grouped under headings. Every key, range and default is in the [table reference](tables.md).

![The drive tab](../images/07-drive.png)

## How a machine drives

Everything is a chain of **units** that read each other's outputs as **signals** named `unit.output`. For a tracked machine, for example: the stick control (`travel.value`) feeds a travel mix (`[[filter]]`), the mix's `left` and `right` feed the hydrostatic drive, and the drive turns the track pair. The [signal graph](signal-graph.md) draws the chain. The checker flags a required input that is left empty.

The **Drive** tab starts with a wiring view: every connected unit, with what it reads and what reads it, each a link to that unit. Every unit's form in Properties has the same list for that unit.

A machine has **one** drive. It stands **either** on the older rows (`[wheels]`, `[[axle]]`, `[[bogie]]`, `[[track_pair]]`) **or** on the running gear's `[[wheel]]` rows, never both.

## Seat and engine

- `[[seat]]`: where the driver sits, the eye point (drawn with **View → Seat eye and marks**, and used by the **Cab** camera), the chase-camera keys (`chase_set`, `chase_speed_full` ...) and the seat's own switches.
- `[[passenger_seat]]`: up to 32. One can sit by the window with `sill`.
- `[[engine]]`: power, revs and governor. An engine under a wheel drive or road drive has no governor. An engine under a road drive also has no `power`: its push comes from the drive's `engine_torque` through the gear ratios.

## Tracked machines

| Table | Role |
|---|---|
| `[[track_pair]]` | Two tracks at ±`x`, with `stations` road wheels `spacing` apart, of `radius`, at height `axle_y` |
| `[[hydrostatic_drive]]` | Turns the tracks from an engine. Inputs `left`, `right` (each track's lever) and `brake`. Outputs `left_speed`, `right_speed`, `speed`, `push`, `load`, `brake`, `pedal`. |
| `[[filter]]` (travel mix) | Mixes one stick into the two track levers |
| `[[grade_hold]]` | Holds a blade's edge at its grade (a dozer or a loader with a float) |

With **View → Wheels and tracks** on, the track pair's stations are drawn.

## Wheeled machines (older rows)

| Table | Role |
|---|---|
| `[wheels]` | The figures every wheel shares: radius, width, mass, suspension |
| `[[axle]]` | One axle line on a body: position `z`, `y`, `track` (distance between wheel centres) and `mount` (`strut`: the wheel hangs on a spring; `tyre`: a fixed hub and the tyre gives) |
| `[[bogie]]` | A walking beam over two axles |
| `[[wheel_drive]]` | The loader's and hauler's drive: an engine turns the listed axles through gears it picks itself. Inputs `throttle`, `brake`, `park`. |
| `[[road_drive]]` | The truck's drive (below) |
| `[[steer]]`, `[[roll_spring]]` | An articulated machine's hitch: the steer turns it, the roll spring lets the halves roll. Format 2 wheels on axles do not steer. |

The Pose tab's **Suspension** group has a slider per strut axle, with **Full bump**, **Mid-travel** and **Full droop** ([Pose tab](joints-rams-pose.md#the-pose-tab)).

### Road drive (trucks)

Add one with **Drive → Road drive → + Add**.

- The **first** axle steers: both wheels at one angle, up to `steer_max_deg`. The axles behind it are driven. The gear is chosen from the speed.
- `axles` lists the steered axle first, then the driven ones. They must be the machine's first axles, in the file's order (body by body, and each body's axles in the order they are listed).
- Inputs: `throttle`, `brake`, `park` (the handbrake) and `steer`. Outputs: `speed`, `load`, `brake`, `pedal`.
- The engine has no `power` and no governor. The checker refuses those keys on such an engine.
- A driver on a steering wheel ([Driver rigging](driver-rigging.md)) needs a road drive: the wheel turns with its steer.

## Running gear and drivetrain (staging only)

The newest build adds a second way to stand and drive. The stable build refuses these tables and the editor does not offer them there ([Game builds](game-builds.md)).

| Table | Role |
|---|---|
| `[[wheel]]` | One ground contact: a strut (`travel`, `freq`, `damping`) or a fixed hub with a tyre's give. It sits `on` a body or a frame, `at` a point. Its name is also its shaft's name in the drivetrain. |
| `[[frame]]` | A place on a body or on another frame that wheels mount to. It is fixed, turns about an axis or slides along one. An asked frame goes where its signal says; a free frame turns with the ground's push. |
| `[[track]]` | A belt over a `path` of two or more strut wheels, all turning at one speed |
| `[[motor]]` | The engine's torque on a shaft (`out`), following a curve times the `throttle` |
| `[[gear]]` | One `ratio`, or a box of `ratios` with a `select` signal (0 is neutral). A box with no select shifts itself. |
| `[[diff]]` | Splits a shaft between two (`out = [a, b]`) as an open differential, with optional `limited_slip` and `lock` |
| `[[clutch]]` | Joins `in` and `out` while `engage` is 0.5 or more |
| `[[brake]]` | Holds shafts against turning at `torque` × `ask`. `unseated` sets how much is on when nobody sits in the seat. |

Each row can copy an earlier row of its table with `like` and change only what differs.

In the editor:

- **View → Wheels and tracks** draws the wheels, struts, frames and tracks at rest.
- The **Pose** tab has a slider for each moving frame.
- The **signal graph** draws the rows and the drivetrain's shafts.
- Script templates exist for a manual gearbox (two press controls step a `[[gear]]`) and a tractor's fifth wheel ([Scripts](scripts.md#templates)).

## Coupling, towing and carrying

| Table | Role |
|---|---|
| `[[hitch]]` | A pin a trailer couples to: its `body`, the pin `at`, `couple` (a rise past 0.5 couples or sets down) and the `brake` passed to the trailer. Output `coupled`. Drawn with **View → Hitch pin**. |
| `[tow_eye]` | Makes the item a towed machine, the other side of a pin hitch: the `eye`, how far it may stand off the pin (`reach`, `reach_y`), how far it turns (`yaw_max_deg`, `pitch_max_deg` ...). Not beside a seat or tracks. On stable, a towed machine on more than one axle line, rams with `pump = "outlets"` that have an ask, a towed item's own controls, and a yaw past 89° are refused. |
| `[winch]` | A rope drum on the first body: fairlead `mount`, rated pull, speeds |
| `[deck]` | A flat deck that carries a loose dirt bike as the machine's load |
| `[[recovery]]` / `[rings]` | Tow points. Drawn as eyes with **View → Tow points**. Picking one on the model sets its side. |

An item written with the old `[drawbar]` table is rewritten as a `[tow_eye]` when it is opened, following the developers' own tipping trailer. The drawbar becomes a box of the frame's shape. The jack becomes a foot body on a posed slider, a hand ram, an axis control on a panel at the crank, and a step script that winds it up once coupled. `outlets` becomes the ram's `pump = "outlets"`. Mod Info says when this happened.

## Attachments and tools

| Table | Role |
|---|---|
| `[bracket]` | A wheel loader's attachment bracket: the bracket `body`, the hook shaft `bar`, the `curl` ram, the arm's `release` stops, the `lock` signal |
| `[hooks]` | Makes this item an attachment that hangs on a bracket |
| `[coupler]` | An excavator's S70 quick coupler: the coupler `body` (child of one hinge, no shape), its `ram`, `lock`, the bodies a tool `meets`, the tool it `start`s with |
| `[s_pins]` | Makes this item an S70 tool: two pins 0.678 m apart at x = 0, and `stand_deg` |
| `[catch]` | A claw's grip: each jaw's pin, belly and tip. Drawn with **View → Claw catch**. The checker tests that the jaws' hinges and closing agree. |
| `[bucket]` | A bucket's cutting lines and load box |

To see a tool or attachment on its machine, put both in one mod as two items and use **View → Tool on the machine** ([3D viewport](viewport.md#the-view-menus-switches)). **Mod Info → + Add item → Attachment from the selected parts** starts an attachment from parts of the model ([Mod Info and items](mod-info-and-items.md#items)).

## Seatless machines

A machine with no seat (the wheeled crusher) is worked from `[[panel]]`s, where a player on foot works controls. It can have posed parts, `[[belt]]`s, `[[intake]]`s, `[[shaker]]`s, a `[jaw]` and `[[value]]`s that its step script sets. **View → Crusher rows** draws panels with their reach, the intake and shaker boxes, the jaw's mouth and dies, and a container's mouth. The *Seatless machine* script template runs a belt and an intake from the engine.
