# Command line, MCP and the template server

`dt-studio` is both the desktop editor and a command-line tool. The window-less builds (`dt-studio-cli-linux-x86_64`, `dt-studio-cli-windows-x86_64.exe`, or `cargo build --no-default-features`) run only the commands below. `dt-studio --help` lists them.

```
dt-studio [FILE]                               open the desktop editor (a .blend, .dtproj, .zip or mod folder)
dt-studio check <mod folder> [--branch B]      check a mod against the game's rules
dt-studio export <project.dtproj> <out folder> write the mod folder without the editor
dt-studio far <mod folder>                     make each item's far copy (.coarse)
dt-studio walk <mod folder> [--skip P] [--drawn B ...]   fit each item's walk surface
dt-studio blender                              show the Blender that will be used
dt-studio mcp                                  serve the checker and schema to AI agents (stdio)
dt-studio repo [--listen ADDR] [--data DIR] [--seed DIR] [--key-file FILE] serve the script-template repository
```

## dt-studio check

```
dt-studio check <mod folder> [--branch stable|staging]
```

Checks every item of a mod folder, and the mod as a whole, against the format 2 rules: the same checks as the Checks panel. `--branch` picks the game build (default: staging, the newest).

Each finding is printed as `ERROR: [where] message` or `warning: [where] message`. A mod with several items prints `item <id>:` before each item's findings. The last line is `OK` or `FAILED`.

Exit codes: **0** no errors, **1** errors found, **2** the folder could not be read.

## dt-studio export

```
dt-studio export <project.dtproj> <out folder>
```

Writes the mod folder for a saved project, every item included, the same as the Export tab, and prints the export log. It uses the export options saved in the project (packer, walk surface, far copy). Exit codes: **0** exported, **1** export finished with errors, **2** the project could not be read.

## dt-studio far

```
dt-studio far <mod folder>
```

Makes each item's **far copy** (`.coarse`) from its packed `.mesh`. This is the program's own version of the developers' `mod_coarse.py`. It needs no `uv`, Python or compiler. For each file it prints the triangles at full detail, at level 1 and at level 2, and the size. Make the far copies again whenever a mesh is packed again: the game refuses a far copy made from another mesh. See [Export](export.md#walk-surface-and-far-copy).

## dt-studio walk

```
dt-studio walk <mod folder> [--skip PATTERN] [--drawn BODY ...]
```

Fits each item's **walk surface**, the convex hulls a player on foot stands on, to its packed `.mesh`. This is the program's own version of the developers' `mod_walk.py`.

- `--skip PATTERN` leaves out parts by name (`|`-separated, `^` anchors the start, `$` the end: `cab_|^mirror`).
- `--drawn BODY ...` holds those bodies to their drawn shape (a bucket, a boom).

The item's `[model]` needs `walk = "<name>.walk.toml"`.

## dt-studio blender

Prints the path of the Blender the program will use, or says it was not found (exit code 1). See [How Blender is found](settings-and-updates.md#how-blender-is-found).

## dt-studio mcp

A [Model Context Protocol](https://modelcontextprotocol.io) server over standard input and output, for AI coding agents. Its tools are `check_mod`, `inspect_mod`, `describe_schema` and `export_project`. It opens no window and no network port, and writes nothing except what `export_project` is told to write. See [Using the Mod Suite from AI coding agents](../agents-and-mcp.md).

## dt-studio repo

```
dt-studio repo [--listen 127.0.0.1:8787] [--data repo-data] [--seed FOLDER]
```

Serves the script-template repository that the Scripts window's *Online* list reads ([Scripts](scripts.md#online-templates)).

To let in only people who have a key, put it in the `DT_REPO_KEY` environment variable, or in a file named with `--key-file FILE` (8 to 200 letters, digits and `-_.~+/=`). Every request but the health check then needs it. The server speaks plain `http`; for use over the internet, put it behind a web server that adds `https`, since the program does not send a key over plain `http` to another machine.

- `--listen` is the address (default `127.0.0.1:8787`). Use `0.0.0.0:8787` to be reachable from other machines.
- `--data` is the folder that holds the templates (default `repo-data`).
- `--seed FOLDER` first adds the templates in `FOLDER` that the data folder does not have yet. An edited copy already in the data folder is never overwritten. A template with a bad header is refused and named, and the command exits with code 2.

The server is **read-only**: there is no upload and no sharing. Add a template by putting its `.luau` file in the data folder. The curated set lives in `tools/script-repo/templates`, with `run.sh` (seed, then serve) and `check.sh`.

## Common issues

| Symptom | Likely cause | Fix |
|---|---|---|
| *this build has no window* | The command-line build (`dt-studio-cli-*`) cannot open the editor. | Use the desktop program, or one of the commands above. |
| `check` exits with 2 | The folder could not be read as a mod (no `mod.toml`). | Point it at the folder that holds `mod.toml`. |
| `export` of a `.blend` project fails with *Blender was not found* (exit 2) | A `.blend` project needs Blender to pack its model. | Set `DT_BLENDER` or the path in Settings. |
| `walk` says the item has no walk file | The item's `[model]` lacks `walk = …`. | Add it, then run again. |
| `repo --seed` exits with 2 | A template has a bad header. | The refused file is named; fix its `-- template:` and `-- slot:` lines. |
| `repo` is not reachable from another machine | It listens on `127.0.0.1` by default. | `--listen 0.0.0.0:8787`. |
