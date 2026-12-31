# Scripts

An item can have up to three Luau scripts, named in its `[scripts]` table:

| Slot | Runs |
|---|---|
| **step** | Every physics step: the machine's own behaviour (a servo, a float, a jack that winds up) |
| **render** | Every drawn frame: moving parts that are only drawn (wheels on tag parts, needles) |
| **cab** | The cab's gauges, screens and levers |

**Panels → Editors → Scripts** opens the script editor as a pane: floating the first time, and dockable like any panel ([Docking](window.md#docking-arrange-the-panels-your-way)).

![The Scripts window with the crawler dozer's step script](../images/focus/scripts-window.png)

## The editor

There is one tab for each script the item has. **+ step**, **+ render** and **+ cab** start a missing one. *Start a script for this with a template* offers a template for it (below).

- Line numbers, and Luau colouring: comments, strings, numbers, keywords, built-ins such as `machine`, and function names.
- `Enter` indents the new line like the one above (with a tab, or spaces if the file uses spaces).
- **Find** (`Ctrl+F`): `Enter` or **Next** goes to the next match, `Shift+Enter` or **Prev** to the one before. The match is highlighted.
- **Completion**: as you type, a list offers matches for the word under the cursor, including its dots and colons (`machine.ra` …). It draws on Luau's keywords and library, the game's `machine` calls, the item's `tune` figures and the other words already in the script. `Tab` or `Enter` takes the highlighted entry, `↑` / `↓` move, `Esc` closes.
- **What this script can use** (folded by default): hints about what the script can call.

### Where edits are kept

Your edits live in the project, not in the file. The line under the editor says *edited here: written to the mod on export* or *as in the mod's file*.

- **Revert to the file** drops your edits.
- **Stop using** takes the script out of the item. The file itself is not touched.
- Export writes the edited text into the mod. The original file is never changed.

## Tuning figures

A script reads a tuning figure as `tune.<name>`. The figures are the item's `[tune]` table, shown under **Mod Info → Tuning**:

- one row per figure: name, **value**, **min**, **max**, and **✕** to remove it. The game's tuning page shows each figure between its min and max,
- a name is dimmed when no script reads it (hover: *No script reads this figure*),
- when the scripts read figures the table lacks, the section says which and offers **Add the missing figures**.

The checker also warns when a script reads a figure that is not declared.

## Call checking

The checker reads each script and warns about:

- a `machine.<name>` that is not a call in the developers' README,
- a `:method(...)` that no handle in the README has (Ram, Axis, Body, Part, Belt, Value ...).

Either would stop the script in the game. Method names are checked together across handle types: a typo is caught, but a real method called on the wrong kind of handle is not. Comments are skipped. The list of calls comes from the README's call tables, so a new game build may add calls the list does not know yet.

The program cannot run the scripts: how a script behaves is only known in the game.

## The Data tab (JSON fields)

Fields that hold JSON have no form of their own: a governor, a seat's spring, a chase camera's focus, a driver's hands and feet, gears, `[model] frames`, an inertia box, a rig row's points or lines. A form shows each as a short summary (*6 keys: range, range_rpm, load_rpm, …*, *list of 4*) with an **Edit…** button. Pressing it opens the Scripts window on a **Data** tab with that field.

![The Data tab with an engine's governor](../images/focus/json-editor.png)

- The tab is labelled with the row and the field (*Data · engine 1 – governor*). Click a script's tab to go back to it, and **Data** to return.
- The editor has line numbers and JSON colouring: keys, strings, numbers, and true, false and null.
- **Valid JSON is applied as you type.** It is one undo step per burst of typing, like any edit, so `Ctrl+Z` undoes it.
- Text that does not parse changes nothing, and the tab says where it breaks (*line 7, column 19: key must be a string*).
- **Format** lays the JSON out again, indented.
- When the field changes elsewhere (undo, another form) while you are not typing in it, the text follows.
- If the row is removed, the tab says the field is gone.
- **Edit…** on a field that is not set yet creates it empty (`{}`) first.

Fields of the rig file (the [Rig panel](rig.md)) open the same way and write into the project's rig.

## Templates

**Templates…** (or **Panels → Editors → Templates**) opens the Templates panel, which can be docked beside the Scripts panel while you browse. A template is a `.luau` script with a few blanks (a part's name, a ram's name) and some tuning figures. Pick one, fill in its blanks, and press **Use in the <slot> script**. That replaces the script's text (`Ctrl+Z` brings it back) and adds the tuning figures it reads, keeping figures you already have.

### Built-in templates

| Template | Slot | Does |
|---|---|---|
| Wheel spin | render | Rolls two wheel parts with the machine's speed (a truck whose model carries its wheels on two tag parts) |
| Ram at its stop | step | Shows a short message while a ram is held against either of its stops |
| Attachment: say when the carrier's engine starts | step | For an attachment or coupler tool: tells the carrier's driver when the carrier's engine starts and stops |
| Manual gearbox: two press controls step the gear | step | A `[[gear]]` with ratios and a select fed by a `[[value]]`; two press controls shift up and down, 0 is neutral (staging) |
| Tractor unit: springs rated for the trailer's nose | step | For a tractor whose hitch is a fifth wheel: rates both axle lines' springs for the load the trailer leaves on the pin (`machine.pin_load`) |
| Towed machine: jack winds up once coupled | step | For a towed machine whose jack is a hand ram on a panel's axis control: winds the jack up once coupled |
| Seatless machine: shaft, belt and intake | step | For a machine with no seat (the wheeled crusher): spins a `[[value]]` up with the engine and runs a `[[belt]]` and an `[[intake]]` at that share |

### Your own templates

Your templates are the `.luau` files in the `templates` folder next to the settings file (`~/.config/dirt-town-studio/templates/` on Linux, `%APPDATA%\dirt-town-studio\templates\` on Windows). They are marked *yours* in the list. **Save the open script as a template** adds the header lines and saves it there.

A template starts with header lines:

```lua
-- template: Wheel spin
-- slot: render
-- describe: what it does
-- author: who made it (optional)
-- param: left_part = tag_wheel_l | what to enter (the default comes first)
-- tune: tag_radius = 0.5 0.1 2 | value, lowest, highest, then what it is
--!strict
local wheel = machine.part("{{left_part}}")
```

`{{left_part}}` in the script stands for the parameter's value. `-- template:` and `-- slot: step|render|cab` are required.

### Online templates

The **Online** list asks a template repository for its templates (**Refresh**). **Add** downloads one into your templates. The repository's address is set under Settings (`http://127.0.0.1:8787` by default). The server is part of this program: see [`dt-studio repo`](command-line.md#dt-studio-repo). It is read-only: there is no upload and no sharing. The curated set, in the `tools/script-repo` folder, has *Float while held*, *Pump overload warning*, *Ram stop klonk*, *Engine load voice*, *Steering wheel* and *Rev needle*.

## Common issues

| Symptom | Likely cause | Fix |
|---|---|---|
| *the … script calls machine.…, which is not a call in the developers' README* | A typo, or a call from a newer build than the editor knows. | Check the spelling against the README's call tables. The script would stop at that line in the game. |
| *calls :…(…), which no handle … has* | A method typo. | Check the method name. A real method on the wrong kind of handle is not caught. |
| A script reads `tune.x` and the checker warns | `x` is not in `[tune]`. | **Mod Info → Tuning → Add the missing figures**. |
| *[tune] … at most 64* / *figure name '…'* | Too many figures, or a bad name (1 to 64 of `A-Z a-z 0-9 _`, not starting with a digit). | Remove figures or rename. |
| *… is over 64 KB* | A script file is too big. | Split it, or trim comments. |
| *an attachment has no cab script* | The cab script belongs to a seat. | Remove the cab slot from the attachment. |
| A belt, intake, shaker, jaw or value never starts | They are run by the step script (*… and no [scripts] step*). | Add a step script; the *Seatless machine* template is a start. |
| My edits are not in the mod's folder | Edits live in the project and are written on **export**. The original file is never changed. | Export, or copy the text out. |
| **Use in the … script** replaced my script | A template replaces the slot's text. | `Ctrl+Z` brings it back. |
| The **Online** list is empty | No template server at the address in Settings. | Run `dt-studio repo`, or set the address under **Settings → Template repository**. |
| *this repository needs its key* | The repository asks for a key. | Put it under **Settings → Template repository → Key**. |
| Renaming a ram did not update a script | Only quoted calls such as `machine.ram("lift_ram")` in loaded scripts are updated. | Search the script for the old name. |
