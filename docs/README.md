# Dirt Town Mod Suite

The **Dirt Town Mod Suite** turns a Blender model into a Dirt Town machine mod, and lets you edit it visually: bodies, collision boxes, joints and rams, drive and controls, paint, sounds and scripts. It is one desktop program for **Linux and Windows**. It reads and writes the game's **mod format 2**, checks your work against the game's rules before you start the game, and exports a mod folder the game can load.

![The Mod Suite with the developers' flatbed truck example open](images/02-opened.png)

> **Not affiliated with the Dirt Town developers.** This wiki and the Dirt Town Mod Suite are an independent community project. They are not made, endorsed or supported by the developers of Dirt Town, and Dirt Town and its name belong to their owners. Please do not take questions about this program or wiki to the developers.

> **Unofficial, and a work in progress.** The rules the program checks come from the developers' mod README, but the program cannot run the game. What a machine *does* (its drive, hydraulics, sounds) is only known once you load it, and the figures auto-setup starts you with are guesses to tune.

## Where to start

* **New to it:** the [Step-by-Step Guide](how-to-use.md) takes one `.blend` all the way to an exported mod, with screenshots.
* **Learning the format:** [Format 2 by Example](format2-by-example.md) says what each part of a mod does and which of the developers' examples shows it.
* **One feature in detail:** the [feature reference](reference/README.md) has a page for each part of the program.
* **Every table and key:** the [Table Reference](reference/tables.md).
* **The game's own rules** (file sizes, ids, signal order, script budgets, refusal messages): [Game Rules and Limits](reference/game-rules.md).
* **Installing, the Workshop, multiplayer and publishing:** [Playing and Sharing Mods](playing-and-sharing.md); the ten official examples: [The Official Examples](examples.md).
* **Scripts and automation:** the [Command Line](reference/command-line.md) and [AI Agents (MCP)](agents-and-mcp.md).

## Download

Get the latest version from the [releases page](https://github.com/NightPotato/Dirt-Town-Modding-Tools/releases):

| Platform | File |
|---|---|
| Linux | `dt-studio-linux-x86_64.AppImage` (or the plain `dt-studio-linux-x86_64`): `chmod +x` it and run it |
| Windows | `dt-studio-windows-x86_64.exe` |
| Command line only | `dt-studio-cli-linux-x86_64`, `dt-studio-cli-windows-x86_64.exe` |

You need **Blender 3.6 or newer** to open a `.blend`. Nothing else is required. See [Settings and Updates](reference/settings-and-updates.md).

## Game builds

These pages describe version **0.4.0**, which supports two game builds: **stable** (`8bc760ee0dcf`) and **staging** (`d92831bb5c11`). See [Game Builds](reference/game-builds.md).
