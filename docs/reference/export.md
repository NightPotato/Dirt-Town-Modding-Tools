# Export

The **Export** tab (right panel) checks the item and writes the mod folder the game loads. **File → Export mod…** does the same.

![The Export tab: the verdict, the options and the Export button](../images/focus/export-tab.png)

## The verdict

The top of the tab shows the checker's result: **All checks pass**, **No errors** (warnings only, with their count), or *N problems must be fixed first (see the Checks list)*. **Check again** runs the checker now. The findings themselves are in the **Checks** tab at the bottom left ([Checks, stats and the console](checks-and-stats.md)).

## Options

The options are saved in the project, so `dt-studio export` uses them too.

### Mesh packer

Offered for a `.blend` project, where the model has to be packed into a `.mesh`. A built mod already has its mesh.

| Choice | Packs with |
|---|---|
| **Automatic** (default) | The developers' `mod_build.py` when it is found on this computer, otherwise this program's own writer. The label says which. |
| **Built-in writer** | Always this program's own writer. It makes the `.mesh` itself and checks it against the game's limits. Nothing else has to be installed. |
| **Developers' tools (mod_build.py)** | Offered only when their tools are found. The model goes out as a GLB and their tool makes the `.mesh`, running in Blender's Python. Refuses if the tools have gone. |

Either packer refuses a model the game would refuse, and says why. Closed pieces wound inside out are turned round automatically. For the test model both packers give byte-identical meshes.

Where the program looks for the developers' tools: [Settings and updates](settings-and-updates.md#how-the-developers-tools-are-found).

**Keep the GLB beside the mesh** (when the developers' packer is used) leaves the intermediate `.glb`, the input to their packer, in the mod folder.

### Walk surface and far copy

Both are made by this program itself. They need no developers' tools, `uv`, Python or compiler.

| Option | Makes |
|---|---|
| **Make the walk surface** | The convex hulls a player on foot stands on (`<name>.walk.toml`). The item's `[model]` needs `walk = "<name>.walk.toml"`. Two extra fields appear: **Leave out parts** (`|`-separated names, `^` anchors the start, `$` the end: `cab_|^mirror`) and **Bodies held to their drawn shape** (comma-separated: `bucket, stick`). A box with `walk = true` needs none of this: the game builds that hull itself from the item's shape. |
| **Make the far copy** | The lighter `.coarse` copy the game draws far away and in shadows: two simplified levels (within 10 mm and 50 mm), at most 8 MB, tied to the mesh's exact bytes by a hash. It is made again whenever the mesh changes, because the game refuses a far copy made from another mesh. |

They follow the developers' tools step by step but are not byte for byte the same. The far copy keeps more triangles than theirs at level 1 on large models (still under the cap); the walk surface comes within a few hulls of theirs. `dt-studio far` and `dt-studio walk` make them for a mod folder from the command line ([Command line](command-line.md)).

## Exporting

Press **Export mod…** and pick a folder: an empty or new one. The export runs on its own thread. When it ends, a window shows **The mod folder was written** or **The export did not finish**, with the log.

An error from the checker stops the export. The report window then offers **Export anyway**, which writes the folder regardless, for when you know better than the checker. The game may still refuse the mod.

The Export tab remembers *Last exported to …*.

## What is written

| File | Contents |
|---|---|
| `mod.toml` | The mod's id, name, author, version, and the list of its items |
| `<item id>.toml` | Each item's tables |
| `<name>.mesh` | The packed model (for a built mod, its mesh, with any [moved ram pins](joints-rams-pose.md#moving-a-rams-pins) applied) |
| the rig file | The mod's, or your own from the [Rig panel](rig.md) (a new `<id>_rig.toml` when the item names none). Parts you bound to bodies by hand are written as `[[posed]]` rows. |
| sounds | Every WAV a voice row names ([Audio](audio.md)) |
| scripts | Each `.luau` the item names, with your edits ([Scripts](scripts.md)) |
| `<name>.walk.toml`, `<name>.coarse` | When those options are on |
| other files | Any picture or other file the item names |

A mod with several items is written as one folder with one `mod.toml` listing every item.

Exporting a mod whose mesh changed (moved pins, a new pack) drops an old `.coarse` that no longer matches, and the log says so.

The program never writes into the game's folders. Copy the exported folder into the game's mods folder yourself.

## After exporting

Start the game. If the mod is refused, the game's Mods page and its log say which line and why. Fix it in the editor and export again. The game reports one problem per launch, so a few rounds are normal.

## Common issues

| Symptom | Likely cause | Fix |
|---|---|---|
| **Export mod…** says there are problems | The checker found errors. | Fix them (click each in the Checks list), or **Export anyway** if you know better. |
| *Blender was not found* | A `.blend` project needs Blender to export its model. | Set its path under Settings ([How Blender is found](settings-and-updates.md#how-blender-is-found)). |
| *You chose the developers' packer, but their tools were not found* | **Mesh packer** is *Developers' tools* and the folder is gone. | Set the folder under Settings, or choose *Automatic* or *Built-in writer*. |
| The packer says a piece is wound inside out | Closed pieces are turned round automatically; this one has flipped faces inside one object. | Recalculate the normals in Blender (Mesh → Normals → Recalculate Outside), save, re-read. |
| The mesh is over 16 MB | Too much detail. | Leave out parts you do not need (Outliner → *Leave out of the model*), or decimate in Blender. |
| Too many parts or primitives | The game allows 1024 parts and 2048 primitives. | Join small objects in Blender. |
| The game refuses the far copy | It was made from another mesh: a far copy is tied to the mesh's exact bytes. | Tick **Make the far copy** and export again (or `dt-studio far <mod>`). |
| The walk surface is not made | The item's `[model]` lacks `walk = "<name>.walk.toml"`. | Add the key in Mod Info → This item → Model. |
| Players fall through parts of the machine | Those parts were left out of the walk surface, or are not in it. | Check **Leave out parts**; list bucket-like bodies in **Bodies held to their drawn shape**. |
| A sound or script is missing from the folder | The voice or `[scripts]` row does not name it, or the file cannot be found. | Assign it in the Audio tab or Scripts window. |
| The game does not list the mod | The folder is not in the game's mods folder. | Copy the exported folder there yourself; the program never writes into the game's folders. |
