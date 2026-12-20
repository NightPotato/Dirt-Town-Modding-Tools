# Using the Mod Suite from AI coding agents (MCP)

`dt-studio mcp` is a small [Model Context Protocol](https://modelcontextprotocol.io) server over standard input and output. An agent that speaks MCP (OpenCode, Claude Code and others) can use the same checks the editor makes while it writes or edits a mod's `.toml` files, without opening the editor.

It never opens a window or a network port, and it writes nothing except what `export_project` is told to write.

## The tools

| Tool | What it does |
|---|---|
| `check_mod` | Checks a mod folder against the format 2 rules, as the Checks panel does, for the newest build or `stable`. Returns each finding with the place it is in, then `OK` or `FAILED`. |
| `inspect_mod` | Lists a mod's items and what each declares: bodies, joints, rams, controls, axles, seats, engines, containers, tow points, other tables and the model file. |
| `describe_schema` | With no argument lists every table the Studio knows; with `table` lists its keys with type, range, default and meaning. |
| `export_project` | Writes the mod folder for a saved `.dtproj`, like the Export tab, and returns the log. |
| `physics_report` | Works out a mod's physics with no game, as the Physics tab does: masses, centre of mass, wheel loads, sag, tip and slide angles, pull per gear, brakes, flags. With `test` it also test-drives the item (settle, launch, brake, turn, climb, tilt or all). `payload` (tonnes, or half, full or heaped) loads the bed, `set` tries key values by JSON pointer without writing them, and `limits` and `tyres` pick the road axle-group limits. `ratings` (kg: tare, tare_front, gvm, gcm, front_axle, rear_axle) checks the item against its maker's figures, `fit` (mass, springs) tries the fits from them, and `payload` gvm loads it to its GVM. `sheet` (a PDF path or link) reads the maker's spec sheet for those ratings and for keys (rim radius, steer lock, engine torque), `sheet_pick` choosing its wheelbase column, plated or design ratings, engine and the bodies to add; figures given by hand win. Returns Markdown. |

## Setting it up

**OpenCode**: add the server to `opencode.json` (project) or the global config:

```json
{
  "$schema": "https://opencode.ai/config.json",
  "mcp": {
    "dt-studio": { "type": "local", "command": ["/path/to/dt-studio", "mcp"], "enabled": true }
  }
}
```

**Claude Code**: `claude mcp add dt-studio -- /path/to/dt-studio mcp`

Any other client: run `dt-studio mcp` as a stdio server (newline-delimited JSON-RPC 2.0).

A useful instruction for the agent: *"After editing the mod, run `check_mod` on its folder and fix every ERROR; use `describe_schema` to look up a table's keys instead of guessing."*

## What was and was not tested

The protocol handshake, `tools/list` and every tool were driven by hand over a pipe and by unit tests. It has not been connected to OpenCode or Claude Code themselves, so the configuration snippets above follow those programs' documented formats and may need adjusting.
