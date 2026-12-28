# The official examples

The developers' mod zip comes with ten example mods (game build `d92831bb5c11`). Eight are the game's own machines written as mods, with the game's models and recordings; two are machines of their own drawn as boxes. Between them they use every kind of row in the format, and their files are commented row by row. Start a mod of your own from the example nearest to it.

**To try one in the game:** copy its folder into your `mods` folder and press RELOAD ([Playing and sharing](playing-and-sharing.md)). **To look at one in this program:** **File → Open a built mod (.zip / folder)…** and pick the example's folder; every item opens, with its model, rig file and scripts ([Opening Files and Projects](reference/opening-and-projects.md)).

| Folder | At the station as | Kind |
|---|---|---|
| `crawler_dozer` | Crawler dozer | vehicle on tracks |
| `articulated_hauler` | Articulated hauler | vehicle on wheels, articulated |
| `flatbed_truck` | Flatbed truck | road vehicle |
| `wheel_loader` | Large wheel loader | vehicle on wheels with a bracket |
| `crawler_excavator` | Crawler excavator, plus two tools | vehicle on tracks with a quick coupler; bucket and rock claw |
| `tipping_trailer` | Tipping trailer, Three-axle tipping trailer | trailers |
| `wheeled_crusher` | Wheeled crusher (item id `jaw_crusher`) | trailer worked on foot |
| `drum_roller` | Drum roller | vehicle on the running gear's rows |
| `semi_trailer` | Tractor unit, Tipping semi-trailer | road vehicle and semi-trailer (no model) |
| `running_gear` | Half-track, Quad-track, Bogie carrier | vehicles on the running gear's rows (no model) |

The game's own machines keep their names, so the station lists the mod beside the game's (two "Articulated hauler" entries, for example).

## crawler_dozer

The starting point: a tracked machine pushing a blade. It has tracks on a hydrostatic drive, a blade on a four-axis gimbal moved by four rams on one pump, a body that cuts the ground, the grade hold with its screen and light bars, a pin hitch, recovery points, lamps, wipers, exhaust, key fob, driver and five voices. It uses all three scripts: **step** (the blade's level, float and grade servo), **render** (how hard the engine sounds, blade klonks) and **cab** (levers, pedals and the rev needle as seen from the seat).

## articulated_hauler

A six-wheeled dump truck. New compared with the dozer:

- wheels on three axles sharing one `[wheels]` table, the rear two on a `[[bogie]]` of walking beams, driven by a `[[wheel_drive]]`;
- an articulation steered by a `[[steer]]`;
- a bed (`hopper` shape) with a `[[container]]` that carries and sells its load, tipped by a ram whose `load` adds the cargo's weight;
- no step script at all: only a cab script;
- rig rows `[[road_wheel]]`, `[[rigid_axle]]`, `[[beam]]`, `[[pinned_ram]]`, `[[posed]]` and `[[chain]]` driven by `[model] frames`;
- `[[bed_voice]]`, `[[jolt_voice]]` and `[[drive_voice]]`.

## flatbed_truck

The game's four-wheel-drive pickup with a flat deck:

- a `[[road_drive]]` on two strut axles, front pair steered;
- a `[winch]` on the bumper, worked from the seat or by a remote on foot;
- a `[deck]` carrying a dirt bike, and a `[[passenger_seat]]`;
- tow rings on `[[recovery]]` points that swing by `[rings]`;
- seat belts as `[[key_fob]]` rows;
- the driver's hands on the wheel rim (`[driver.rim]`) and on the column shifter;
- chase-camera keys `chase_set` and `chase_speed_full`;
- a rig file written by hand (four `[[road_wheel]]` rows).

## wheel_loader

The game's large articulated loader, working the game's own buckets and tools:

- a `[bracket]` that pins, releases and pulls home the game's attachments;
- an arm and curl kept level (a `start_deg` on the lift hinge, a gimbal `level` axis set by the step script);
- an oscillating rear axle (`oscillate`) and halves that roll on their own masses (`roll_mass`);
- the grade hold on the pinned tool (`edge = "pinned"`, `servo`);
- float with a plow (`float_carry`, `float_damping`);
- `face_between` seat, `tool_forward` chase camera;
- parts drawn off joints (`drawn = "joint"`) and the model's bucket left out (`leave_out`);
- rig rows `[[driveshaft]]`, `[[tp_linkage]]` and `half_turn`;
- `[[ram_voice]]` and a pinned `[[klonk]]`.

## crawler_excavator

A tracked excavator whose house turns all the way round, plus two tools for its coupler:

- a slew hinge with `turns = true` and a braked swing ram;
- boom, stick, thumb and bucket kept in one plane by `[[plane]]` rows;
- a `[[pump]] power` with `swash_s`, so the rams share the pump and slow each other;
- an undercarriage built for working (`ground_hold`, `bearing_rows`, `roll_mass`);
- a gripping thumb (`yields`, `grip_hold_deg`);
- an S70 `[coupler]` that takes the game's buckets and any item with `[s_pins]`;
- the grade hold on the coupled tool (`servo`, `keeps`);
- the arm drawn like the game's (`drawn = "joint"`, `[[rocker_link]]`, five cylinders);
- `chase_focus` with `toward`, the driver's thumbs on the joystick rollers;
- a `[[klonk]]` with `bangs`, and no step script.

Its second item, `bucket.toml`, is the game's digging bucket as an S70 tool (`[s_pins]`, `[bucket]`). The third, `rock_claw.toml`, is the game's rock claw: an S70 tool with parts on joints, rams fed by the carrier's pump, controls of its own and a `[catch]`.

## tipping_trailer

The game's tandem farm tipper: no seat, engine, pump or sounds. It is worked from the towing machine's seat, and on foot at its jack crank. New here:

- `[tow_eye]` (`like = "trailer"`), which makes it a trailer;
- a jack built from ordinary rows (a foot body on a posed slider, worked from a `[[panel]]`), wound up by a short step script once coupled;
- a frame on one axle line (two axles on a `[[bogie]]`);
- a box tipped from the carrier's seat (`pump = "outlets"`);
- `[[container]] box` and a tailgate on its own hinge held by `gate`;
- plates that rest on the heap they tip (`cut` with `push = false`, `tool_coat = false`);
- a `[[telescope]]` rig row for the tip ram's stages.

Its second item, the **Three-axle tipping trailer**, is not the game's: three plain axle lines, two more hydraulic functions worked from the carrier's seat (a support leg and a cover), and their controls on no panel.

In play: order it from the station's TRAILERS, back a pin up to its eye and press Hitch (or walk to the hitch and press Use). If the eye is too high or low for the pin, wind the jack first.

## wheeled_crusher

The game's towed jaw crusher on flotation tyres (`like = "wheeled_crusher"`). It has no seat: a player on foot starts it and stands it on its legs from the control box on its left side, and it keeps running with nobody there. New here:

- an `[[engine]]` with `run`, switched by a `[[panel]]` toggle;
- four legs made of posed parts (`posed = true`): outrigger and leg on sliders, a pad on a gimbal;
- a drawbar jack (`[tow_eye] jack`) worked from a crank panel;
- a conveyor (`[[belt]]` and the rig file's `[loop.main]`), spun by the step script;
- a hopper (`[[container]] hopper` with a `mouth`) draining into the jaw, an `[[intake]]`, a `[[shaker]]` and a `[[jaw]]`;
- a `[[value]]` for the eccentric shaft.

In play: order it from TRAILERS and tow it on any pin. Set it down, walk to the control box and press Use to start it, then use the level button to stand it on its legs.

The program edits its panels in **Panels → Editors → Interaction points** ([Seatless machines](reference/drive-and-towing.md#seatless-machines)).

## drum_roller

The game's single-drum vibratory roller: drum in front, two tyres behind, steered in the middle. The only game machine among the examples built on the running gear's rows (`[[wheel]]` and the drivetrain):

- a drum of two halves (`drum = { berm, beside }`, each naming the other);
- vibration from an `[[exciter]]` whose `run` is a `[[value]]` the step script switches;
- a hydrostatic drive written in the step script over plain `[[motor]]` and locked `[[diff]]` rows;
- `pedals` on the `[[seat]]`;
- `[[engine]] revs` separate from the motor's;
- a `[[loop_voice]]` with a `start` recording;
- a shake that is only drawn (`Body:nudge` in the render script), the driver pressing a button (`press`, `Part:press`), a screen symbol shown with `Part:show`;
- a steered articulation that swings free to its stop.

## semi_trailer

Two machines of its own, drawn as boxes with the game's tyres: a cab-over **Tractor unit** (the flatbed truck's seat, engine, controls and road drive, with a diesel's torque and four gears) and a tandem **Tipping semi-trailer**. New here:

- a fifth wheel: the tractor's `[[hitch]]` as a pin on a plate over the rear of the frame;
- a semi-trailer's eye high on its nose, `yaw_max_deg = 120`;
- `like = "wheeled_crusher"`, so pins that take the game's crusher take it;
- a landing leg worked from the carrier's seat and raised by the step script once coupled.

In play: order both, back the tractor's fifth wheel under the trailer's nose and press Hitch. The leg rises once the tractor's engine runs.

## running_gear

Three machines of their own, drawn as boxes, that work through the running gear's rows (`[[wheel]]`, `[[frame]]`, `[[track]]` and the drivetrain):

- **Half-track** (`half_track.toml`): a 9 t hull on two steered axles of tyres on struts under kingpin frames;
- **Quad-track** (`quad_track.toml`): an articulated carrier of two bodies steered like the hauler;
- **Bogie carrier** (`bogie_carrier.toml`): a 6 t tracked carrier whose two front tracks share one bogie.

The program checks the running gear's rules too ([Drive, Wheels and Towing](reference/drive-and-towing.md)).

## Starting a site with one

A site can start an example already placed with an `[[attachment]]` row naming its item id as `kind` (for example `kind = "drum_roller"` or `"half_track"`). That belongs to site files, not to mods, so the program does not write it.
