# Game builds

Dirt Town has a public build and a newer test build, and their mod readers can differ. The Mod Suite keeps a profile of each, and every vehicle says which one it is made for.

| Build | Id | Reads |
|---|---|---|
| **staging** (default) | `d92831bb5c11` | Everything the developers' latest README describes, the running gear and drum roller drops included |
| **stable** | `8bc760ee0dcf` | Everything except what the newest README added (below) |

## What stable lacks

- The running gear and drivetrain tables: `[[wheel]]`, `[[frame]]`, `[[track]]`, `[[motor]]`, `[[gear]]`, `[[diff]]`, `[[clutch]]`, `[[brake]]`.
- The drum roller drop: `[[exciter]]` (a roller drum's vibration), a seat's `pedals`, an engine's `revs_s`, a control's `shows`, a loop voice's `ease_s` and `start`, a driver hand's `press`.
- A towed machine on more than one axle line.
- Rams with `pump = "outlets"` that have an `ask`.
- A towed item's own controls.
- A tow eye's `yaw_max_deg` past 89°.
- The mod's `needs_build` key.

Everything else, including the excavator, drawbar and rock claw drops (planes, the S70 coupler and its tools, hoses, hinges that turn, shared pump power, tow eyes, a claw's catch) and the crusher drop (panels, belts, intakes, shakers, a jaw), is read by both.

## Choosing the build

- **File → New vehicle from .blend…** and **File → Open a built mod…** ask first.
- **Mod Info → Game build** changes it at any time, for every item of the mod.
- `dt-studio check <mod> --branch stable` checks a mod for the public build.

When the two builds read the same thing, the choice is hidden. It comes back when they differ again.

## How the editor holds you to the build

On **stable**:

- Tables only staging reads are not offered in **+ Add** or the graph's *Add a unit* list. A form that has one says *Not in the stable build: only staging reads it. Set the game build under Mod Info to use it.*
- Keys only staging reads are left out of a row's *add a key* list.
- The checker refuses those tables and keys, with a message saying to take them out or switch to staging.
- A format 1 mod is converted for the build you picked.

The profiles are made by `scripts/branch_profile.js` from the developers' two published READMEs, the newer and the older, and stored in `schema.json` under `branches`.

## Common issues

| Symptom | Likely cause | Fix |
|---|---|---|
| *… is not in the stable build, only in newer ones* | The vehicle is set to stable and uses a staging-only table or key. | Remove it, or **Mod Info → Game build → staging**. |
| A table you expected is not offered | Stable is selected. | Switch to staging. |
| The build picker does not appear | The two builds read the same thing at the moment. | Nothing to do; it comes back when they differ. |
| A mod works on staging but the public game refuses it | It uses what only staging reads. | `dt-studio check <mod> --branch stable` lists what to remove. |
