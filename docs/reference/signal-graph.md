# Signal graph

The **Signals** tab of the bottom panel draws the machine's units and the signals between them, and lets you edit them. A **node** is one row of a unit table: a control, a travel mix, an engine, a pump, a ram, a joint, a drive, a voice ... An **edge** is a signal one unit reads from another (`throttle.value`), or a named link (`engine = "engine"`).

![The articulated hauler's signal graph](../images/14-signals.png)

## Reading it

Nodes stand in columns, in the order the game works them: controls on the left, then mixes, drives, what they drive, and voices on the right.

| Line | Means |
|---|---|
| **signal** (solid blue) | A unit reads another's output |
| **link** (dashed grey) | A key that names another row, such as an engine or a pump |
| **read a step late** (dashed yellow) | The signal comes from a unit that is worked later in the same step, so it arrives one step late |
| **broken** (solid red) | The key names a unit or output that does not exist |

The bar above the graph shows *every connection resolves*, or the number of problems in red. Hover the count to list the problems.

The node of the row selected anywhere in the program is highlighted.

## Editing

| Do | Result |
|---|---|
| Click a node | Select its row. Its form opens in **Properties**: **Advanced** opens it in its bottom tab, and **Duplicate** and **Delete** are there too. |
| Drag a node | Move it. The positions are saved in the project (`graphPos`). |
| **Snap** | While on, nodes snap to a 5 px grid as you drag them |
| **Fit** | Fit the whole graph in the panel |
| **Auto layout** | Put every node back in its column, forgetting your arrangement |
| Mouse wheel | Zoom (the percentage is shown in the bar) |
| Right-click the background, or press `Space` over it | **Add a unit**, at that spot. The list is grouped: *Controls and mixes*, *Drive and hydraulics*, *Machine*, *Running gear*, *Drivetrain*, *Panels, values and the crusher's rows*, *Voices*, *Other*. Only tables the item can take are offered (on stable, no running gear). |
| Drag from the dot on a node's edge onto another node | Link them. A menu lists the target's inputs that can take this output, for example `ask ← lift.value`. |
| Right-click a line | **Disconnect**: clears the key that made the line |
| Right-click a node | **Select**, **Put back where it was** (forget its moved position), **Delete this unit** |
| `Delete` with a node selected | Delete the unit |

Deleting a joint also deletes the rams that move it (for a gimbal, the rams on all its axes), because a ram without its joint is a broken row.

With an empty item the graph says *Nothing to connect yet* and points you to the Drive and Controls tabs.

## Connections on every form

Every unit's form in **Properties** also lists its connections: what it reads, and what reads it. Click one to jump to that unit. An empty required input is flagged by the checker.

## Common issues

| Symptom | Likely cause | Fix |
|---|---|---|
| A **red** (broken) line | A key names a unit or output that does not exist (a typo, or a unit removed outside the editor). | Hover the problem count for the list; right-click the line → **Disconnect**, then link it again by dragging. |
| A **yellow dotted** line (read a step late) | The signal comes from a unit worked later in the step, so it arrives one step late. | Usually harmless. If timing matters, read the signal from a unit worked earlier (controls and mixes come first). |
| Dragging a link shows no inputs | The target has no input that takes that kind of output. | Link to another unit, or check the target's form for the field you want. |
| A unit is missing from **Add a unit** | The item cannot take it (one per machine, a stable-only limit, or the maximum rows). | Check the [game build](game-builds.md) and whether the item already has one. |
| Deleting a joint also deleted rams | A ram without its joint is a broken row, so they go together. | `Ctrl+Z`. |
| The graph is a tangle | Nodes were moved by hand. | **Auto layout** puts every node back in its column; **Fit** shows all of it. |
