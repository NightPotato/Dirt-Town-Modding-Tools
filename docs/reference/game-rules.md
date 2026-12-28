# Game rules and limits

The rules the game applies to every mod, gathered in one place: file sizes, ids, `mod.toml`, the order signals run in, script budgets, what a model and a sound must be, the messages the game refuses a mod with, and what the format cannot do yet. Written from the developers' mod guide for game build `d92831bb5c11`; the guide is the final word where the two differ. The program's checker enforces most of these before you export ([Checks](checks-and-stats.md)); the [Table Reference](tables.md) lists every key with its range.

## The folder

A mod is one folder: `mod.toml` plus the files it names, all directly inside it, as plain files (no links, no subfolders). The game reads only `mod.toml`, the item files it names, and what those name: scripts, packed models, far copies, walk surfaces, rig files and WAVs. Anything else (a `.blend`, a `.glb`, a readme, a picture) is ignored: it does not change the mod's content code, is not uploaded and is not sent to other players.

Every file is TOML unless its section says otherwise. Nothing has a hidden default: an unknown key is refused by name (so a typo never slips through), a missing required key is refused, and a number out of range is refused, never clamped.

| File | Largest allowed |
|---|---|
| `mod.toml` | 64 KB |
| an item file | 256 KB |
| a script | 64 KB |
| a packed model (`.mesh`) | 16 MB |
| a far copy (`.coarse`) | 8 MB |
| a walk surface | 1 MB |
| a rig file | 1 MB |
| a WAV | 4 MB |

All the files the game reads together: 256 MB.

## Ids and names

A mod id and an item id are 1 to 32 characters of `a`-`z`, `0`-`9` and `_`, starting with a letter, and not ending in `_` plus digits (the game itself names a second machine of a kind `kind_2`).

- **Keep them once players have saves.** A save files each machine under its item id and mod id; change either and the machine is "Left out, its mod is not loaded". There is no alias from an old id to a new one.
- An item id cannot be one of the game's own machine or attachment words (`dozer`, `bucket`, `none`, ...) or an item of another loaded mod.
- Mods are read in folder-name order. Of two mods with the same id, the first read loads and the other is refused ("mod id ... is taken"). The exception is two subscribed Workshop items with one id: the game picks the higher `version`; on a tie the lower `needs_build` (so a main item beats its preview), else the first read; the other is inactive.

Names inside an item (bodies, joints, gimbal axes and unit rows) follow the same character rule. Bodies, joints and unit rows each have their own namespace, and no two unit rows of an item share a name, whatever their kind (`[[ram]]`, `[[steer]]`, `[[control]]`, `[[engine]]`, `[[wheel]]`, `[[value]]` and the rest). The program renames whatever refers to a row when you rename the row.

## mod.toml

The program writes `mod.toml` from **Mod Info** ([Mod Info and Items](mod-info-and-items.md)).

| Key | Range | Default | What it is |
|---|---|---|---|
| `format` | must be 2 | required | The format the files are written in. Format 1 mods are refused with a line saying so (the program converts them when it opens one, [Opening](opening-and-projects.md)). |
| `id` | an id | required | The mod's id. |
| `name` | 1 to 64 bytes | required | The name on the Mods page and the Workshop item's title. |
| `author` | up to 64 bytes | empty | Optional. |
| `version` | 0 to 2147483647 | 1 | The mod's own version. Raise it for each Workshop update; of two items with one id the higher wins. |
| `needs_build` | 1 to 99999999999 | none | The oldest game build that can read the mod. Leave it out: the game writes it into the uploaded copy when you publish a preview. An older game lists the mod as inactive without reading the rest, so a preview may use keys an older game does not know. |
| `[[item]]` | 1 to 32 | required | One machine each: `id` and `file` (the item file's plain name, ending `.toml`). The first item is the one in the Workshop thumbnail. |
| `[[requires]]` | 0 to 16 | none | Mods this one needs: `id` (another mod's id, not its own and not twice) and `min_version` (from 1, default 1). |

### [[requires]]

```toml
[[requires]]
id = "crawler_dozer"
min_version = 2
```

A mod whose requirement is not met (the required mod missing, refused, switched off, or older than `min_version`) is refused with a line naming what is missing, and so is anything that requires *it*. Folder order does not matter. The Mods page lists a loaded mod's requirements under its id. On the Workshop, see [Mods that need other mods](../playing-and-sharing.md#mods-that-need-other-mods).

> The program does not write `[[requires]]` yet. To use it, add the rows to the exported `mod.toml` by hand (and again after each export).

## Signals and their order

Every output is a slot written once per tick and read by any input; a slot starts at 0. A row that reads a signal written **later** in the same tick gets the value from the end of the previous tick. On the game that simulates the machine, a tick runs in this order:

1. Controls (`value`; a select's `value` and `position`), then each `[[filter]]` in file order.
2. The step script, `step(dt)`. A `[[value]]` set here is written when the script returns.
3. Rams (on the step script's ask if it asked this tick, otherwise on the row's `ask`), then each gimbal's set axes; the pump's `ask` and `stall`; then steers, then roll springs.
4. The drive: the hydrostatic drive, the wheel drive, or the road drive (with its engine's revs, `brake` and `pedal`), or the drivetrain rows (gear choice, motor revs and torque, brake asks passed to wheels and tracks). Then each `[[exciter]]`'s `run`.
5. The engine (its governor reads this tick's drive outputs), its `rpm` and `running`.
6. The hitch and its `coupled`.
7. Asked `[[frame]]`s step toward their `ask`; soil contact; free frames turn; the physics step; then drive `speed` and `load`, engine `rpm`, and the outputs of `[[wheel]]`, `[[track]]`, `[[motor]]` and `[[gear]]`.
8. After the physics, on every game that has the machine, `render(dt)`; then, only on the game whose camera is in the cab, `cab(dt, fresh)`; then drawing and sound.

So a drive reading a control reads this tick's value, a governor reading the drive reads this tick's push, but a step script reading `pump.ask` gets last tick's, and a filter reading a `[[value]]` gets last tick's. An engine's `run` (like the seat being taken) is read before step 1, so it reacts to last tick's value.

The [Signal Graph](signal-graph.md) shows every wire; a dashed wire is read a step late.

## Script budgets

Each call into a script has an instruction budget, counted at every loop, every function call and every 64 bytes of memory growth, and a time limit on its thread's clock:

| Call | Budget | Time |
|---|---|---|
| `step` | 10 000 | 20 ms |
| `render`, `cab` | 2 000 | 20 ms |
| the file's top level and `start()` together | 100 000 | 200 ms |

On top of that, a script's ticks may use at most 150 ms of clock in any second (2.5 ms per tick at 60 ticks a second), and each script has at most 4 MB of memory of its own.

### When a script stops

A script that throws an error it does not catch, runs out of budget or time, or reaches its memory limit is stopped for good on that game, with one line in the log: `mod <id>: script <file> stopped, the machine goes on without it: <reason>` (naming the file and line where it can). Catching the budget error does not save it. Each script stops on its own, and the machine carries on with its rows:

- **Step script stopped:** each ram goes back to its row's `ask`, so the machine still drives and works by hand; set gimbal axes keep their last values; the grade hold loses its servo; belts, intakes, jaw and shakers stop; `[[value]]`s read 0; axle springs return to their built rating.
- **Render script stopped:** the engine voice follows the engine's own load; klonk and loop voices go quiet; nudged bodies return to place and pressed thumbs come up, but turned, spun, slid or hidden parts stay as they were.
- **Cab script stopped:** cab parts stop turning.

A stopped script starts fresh when the machine is built again (the site reloaded, or another player's game taking the machine over). The program cannot run scripts, so how one behaves (and whether it fits its budget) is only known in the game ([Scripts](scripts.md)).

## Models

The game reads the packed `.mesh`, made from a GLB. The program packs the model itself on export, and makes the far copy and walk surface too ([Export](export.md)); the developers' tools are `mod_build.py` (pack), `mod_coarse.py` (far copy) and `mod_walk.py` (walk surface). What the model must be:

- In metres, the machine at rest with every joint at 0. Any right-handed axes; `[model] axes` and `offset` say how it sits in the item's frame.
- Each part a named node, at most 31 bytes, no name used twice, vertices in the node's own frame. Nodes may be rotated but not scaled (no scale, no matrix). A node within 20 m of its parent, a vertex within 20 m of its node.
- Indexed triangles with normals, each primitive's material named for a slot: `paint`, `trim`, `rubber`, `steel`, `dark`, `glass`, `lamp`, `beacon`, `baked` or `mirror`. `slot:area` (such as `paint:hood`) puts it in a paint area that `[model.paint]` colours.
- No textures: colour comes from the vertex colours (`COLOR_0`). No skins or animations.
- At most 1024 parts, 2048 primitives, 32 paint areas, 4096 triangles in the `mirror` slot, 16 MB packed.
- Closed pieces wound outward: the game culls back faces.

How the model follows the item:

- A body's `part` moves with that body, and so does everything below it in the node tree that no other row names. Build the node tree like the joint tree. A root-level part no row names rides the first body.
- A gimbal axis's `part` turns with that axis and the axes before it, not the ones after.
- At least one body or gimbal axis must name a part, or the model is not drawn (the machine shows as boxes).
- The seat's `part` slides with the seat spring; the driver's `rim` turns with the steering, and its `shift` part with the hand.
- Rig file rows pose the parts they name ([Rig File](rig.md)).
- A part a script turns turns about the line to a child node named `<part>_axis` (and optionally `<part>_axis2`).
- Marks are empty child nodes found by name: `_tip`, `_face`, `_hinge` for key fobs and tow rings, the driver's hand and foot marks, a shift lever's `_grip`.

The far copy must come from the exact `.mesh` it belongs to: the game refuses the whole mod when the mesh changed after the far copy was made. The program remakes both whenever the mesh changes.

## Sounds

A WAV must be uncompressed 16-bit PCM, **mono**, 8000 to 96000 Hz, 0.05 to 60 seconds and at most 4 MB (at 48 kHz that is 43.7 s, so a longer sound needs a lower rate). The game plays everything at 48 kHz, resampling as needed. An item's voice rows may name at most 64 different files, 16 MB together. A loop (an engine sample, a track bed) should have no seam: its end runs into its start. See [Audio](audio.md).

## When the game refuses a mod

A refused mod's line is on the Mods page and in the log, naming the file and key. An inactive mod's line is there too, but it is not a fault. The common ones, grouped, in the game's words where the wording helps you search:

### mod.toml, ids and versions

| The line says | Meaning and fix |
|---|---|
| `written for mod format 1, this game reads 2` | A format 1 mod. Open it in the program, which converts it, and export again. |
| `mod id '...' is taken` | Two mods share an id (or two items share an item id); the one named was read first. |
| `item id '...' is the game's own` | Choose another item id. |
| `needs a newer game: made for build N, this game is build M` | Inactive: a preview for a newer build. Update the game or switch to the author's branch. In your own folder, remove `needs_build` from `mod.toml`. |
| `replaced by version N, Workshop item M` | Inactive: two Workshop items of one id, and the named one (higher version) is used. Unsubscribe from the one you do not want. If the named one is refused, nothing loads: unsubscribe from it (usually the preview) and RELOAD. |
| `the same version N as Workshop item M` | Inactive: equal versions; the one without (or with the lower) `needs_build` is used. Authors: raise `version` on the item that should win. |
| `needs the mod '...', which is not loaded` / `which is switched off` / `needs version 2 of the mod '...'` | A `[[requires]]` row is not met: install, switch on or update the required mod. |
| `publish the mod '...' first, or subscribe to it` | Beside PUBLISH: a required mod is not on the Workshop yet. |
| `the mod '...' is loaded from its preview` | A required mod comes from its author's preview: unsubscribe from that preview, or publish yours as a preview too. |
| `raise version in mod.toml above N ... to publish a preview` | A preview's `version` must be higher than your main item's. |

### Keys and values

| The line says | Meaning and fix |
|---|---|
| `unknown key '...' in [[body]] '...'` | A typo, or a key that table does not take. |
| `unknown key 'format': an item reads ...` | `format` belongs in `mod.toml`, not the item file. |
| `... is missing` | A required key is not there. |
| `... is outside 0.05..1.5` | A number out of range. |
| `... names no unit` / `names no output of [[control]] '...': its outputs are ...` | A signal names a row or output that does not exist; the line lists the real outputs. |

### Bodies, joints and posed parts

| The line says | Meaning and fix |
|---|---|
| `[[body]] '...' is no [[joint]]'s child` | Every body but the first hangs from a joint. |
| `[[joint]] '...' parent = '...' is neither the root, ... nor the child of a [[joint]] written before this one` | Write joints from the root outward. |
| `hangs from a posed joint and states mass` / `states gripped` | A posed part's mass, friction, solver and grip are its carrier's: set them there. |
| `[[ram]] '...' is on posed joint '...' and has relief` | A posed joint gives to nothing: drop `relief`. |
| `shape[N] passes grains and has no grains = true` | A box the grains pass through must say `grains = true`. |
| `radius = ... rounds past the box's least half extent` | A box's rounded edges must fit its thickness. |

### Seats, engines, controls and panels

| The line says | Meaning and fix |
|---|---|
| `[[ram]] '...' has an ask and no pump` | A ram is asked through its pump. |
| `[[seat]] '...' with no [[engine]]` | Every seat has an engine. |
| `[[engine]] '...' has neither a seat nor a run` / `has both a seat and a run` | An engine starts from its seat or from a `run` signal (such as a panel switch), exactly one of the two. |
| `[[control]] '...' is on no [[panel]] of a machine with no [[seat]], [hooks], [s_pins] or [tow_eye]` | On a seatless machine every control needs a panel ([Interaction points](drive-and-towing.md#seatless-machines)). |
| `[[panel]] '...' controls names '...', which [[panel]] '...' works` | A control is on one panel only. |
| `[[panel]] '...' controls names more than one axis or hold` | One held control per panel. |
| `[[control]] '...' shows on an axis` | Only a press or toggle can show a line on the seat card. |
| `[[control]] '...' has needs and no [[panel]] works it` | `needs` and `prompts` belong to panel controls. |
| `prompts[0] text must be an array of two lines` | An axis's prompt names both ends; any other control has one line. |
| `[[seat]] '...' on a machine with no [[track_pair]], [[wheel_drive]], [[road_drive]] or [[motor]]` | A seat must drive something. |
| `[[seat]] '...' pedals on a machine whose drive is not its [[motor]] rows alone` / `pedals throttle = '...' names no [[control]]` | `pedals` is only for drivetrain machines, and names the axis controls the driver pushes. |

### Running gear and drives

| The line says | Meaning and fix |
|---|---|
| `[[wheel]] beside [[axle]]` | An item uses either the running gear's rows or the older ones (`[wheels]`, `[[axle]]`, `[[bogie]]`, `[[track_pair]]`, their drives, `[tow_eye]`), never both ([Drive, Wheels and Towing](drive-and-towing.md)). |
| `a track's station is a strut` | A track's wheels sit on struts. |
| `a drum's two halves name each other` | Each drum half's `beside` names the other. |
| `an exciter's wheel has a drum` | Give that wheel a `drum`. |
| `a wheel is a leaf, which turns nothing` | A wheel or track ends a shaft; give the row its own shaft as `in`. |
| `turns nothing: a shaft ends in a [[wheel]] or a [[track]]` | Every shaft leads down to a wheel or track. |
| `a wheel in [[track]] '...''s path` | Name the track, not its wheel. |
| `[[frame]] '...' is free with no [[wheel]] under it` | A free frame carries a wheel (or a frame that does). |
| `[[track_pair]] '...' with no [[hydrostatic_drive]]` | Every track pair has its drive. |

### Crusher rows and scripts

| The line says | Meaning and fix |
|---|---|
| `axis '...' is set = true and the item has no [scripts] step` | A set axis needs a step script to set it. |
| `[[belt]]`, `[[intake]]`, `[[jaw]]`, `[[shaker]]` or `[[value]]` `... and no [scripts] step` | These run (or are set) only by the step script. |
| `[[belt]] '...' loop = '...' names no [loop....]` / `has no "drive" support` | The rig file needs that loop, with a `"drive"` head pulley the top run reaches. |
| `[[jaw]] '...' onto = '...' names no [[belt]]` / `[[intake]] ... has no onto` | A jaw and an intake each lay onto one of the item's belts. |
| `unknown key 'region' in [[jaw]]` | Older jaw keys: the kicking box is now a `[[shaker]]`'s `at`, `half` and `also`, the kick its `hop_*` keys, the drawn rock the jaw's `draw` table. |

### Model, rig and sound files

| The line says | Meaning and fix |
|---|---|
| `part = '...' names no part of ....mesh (its parts: ...)` | The part name is not in the model; the line lists the real ones. |
| `not a packed mesh (no DIGM)` | `[model] file` is not a packed model: export again. |
| `[model.paint] ... names no paint area` | No material is named `slot:<area>`. |
| `made from another mesh (stale)` | The far copy belongs to an older mesh: export again with the far copy ticked. |
| `the item hands N frames` | A rig row names a frame, hub, angle, line or word the item does not have ([Rig File](rig.md)). |
| `2 channels: a mod's sound is mono` | Save the WAV as mono 16-bit PCM. |
| `the voice rows name 70 WAV files` | Use 64 files or fewer. |
| `my_mod.luau:3: Expected identifier ...` | The script does not compile; the line number is given. |

A script that stops at run time does not refuse the mod; only its log line appears ([When a script stops](#when-a-script-stops)).

## What the format cannot do yet

- **One of each:** one driver's seat, one engine, one pump, at most 4 panels of 8 controls (24 toggles across them), one drive of the older rows' three kinds, one select, one grade hold, one hitch, one winch (on the first body), one deck, one screen, one driver, one of each voice (but up to 4 loop voices), one body with a cut face, at most 2 belts, 4 intakes, 4 shakers and one jaw.
- A belt carries loose material only (a stone on it is a body it does not move). An intake takes loose material only, has no hold of its own and throws nothing.
- On the older rows: tracks come as one mirrored pair on a rigid frame with a hydrostatic drive and no sprung stations; wheels come in mirrored pairs on rigid axles or walking beams; only a road drive's first axle steers (both wheels at one angle), so other wheeled machines steer by articulation. The running gear's rows lift most of these limits.
- Only a hinge or a slider can have a `start`; gimbal ram axes and articulations stand at 0 at rest.
- A posed part is only a shape of its carrier: no physical joint hangs from it, and its contacts count as the carrier's.
- A passenger seat faces forward on its body and is only a drawn rider: no controls, no driving.
- A seatless machine is offered only as an attachment (`[hooks]` or `[s_pins]`) or a trailer (`[tow_eye]`); nothing carries a seatless mod machine, and only its tow eye tows it.
- A trailer has no seat. A hitch's `takes` decides what the station shows and what a site may start coupled, not what can be hitched. A trailer's jack is its own rows and starts at its slider's `start`.
- No textures: colours are vertex colours under the material slots, plus paint colours.
- A script's own variables are not saved, not seen by other players and not shared with the item's other scripts; a load or join restarts the scripts. A `[[value]]` is how a script keeps, sends and shares state.
- A script reads only its own machine and cannot push bodies: rams, tracks and physics move the machine.
- A condition compares one signal against 0.5. Prompt text is the mod's own English, translated only where the game's catalogue has the same words. Toggles start off and latch only by a player's Use, an ask, or the step script's `machine.latch`.
- Mods are read at start-up and on RELOAD, never while a site is open.
