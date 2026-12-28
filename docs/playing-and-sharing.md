# Playing and sharing mods

This page is about the game's side of a mod: where it goes, how the game lists it, how players get its machines, and how you share it. It is written from the developers' mod guide for game build `d92831bb5c11`; the guide is the final word where the two differ. For writing the mod itself, start with the [Step-by-Step Guide](how-to-use.md).

## Where mods go

The game keeps a `mods` folder inside its data folder, next to your saves, and creates it (empty) on first start. For the Steam game:

| System | Folder |
|---|---|
| Windows | `%APPDATA%\Dirt Town\<Steam account number>\mods` |
| macOS | `~/Library/Application Support/Dirt Town/<Steam account number>/mods` |

The demo uses `Dirt Town Demo` instead of `Dirt Town`. The easy way to find it: on the main menu press **MODS** (bottom left, beside SETTINGS); the page shows the exact path under **FOLDER**.

The program's **Export** writes a mod folder you can copy straight in ([Export](reference/export.md)).

## Installing and reloading

1. Copy the mod's folder (the one with `mod.toml` in it) into `mods`, so you end up with `mods/<your_mod>/mod.toml`. Each mod is one folder directly inside `mods`; a folder with no `mod.toml` is skipped.
2. On the Mods page press **RELOAD**. The game reads the folder at start-up and at each RELOAD, never while a site is open, so go back to the main menu first.

Each mod is listed under **FOUND** in one of three states:

| State | What it means | What to do |
|---|---|---|
| **Loaded** | Its size and machines are listed under it. A box on the right switches it off; the game remembers that, and a save's machines of a switched-off mod are kept for when it is back. | Nothing. |
| **Inactive** | Nothing is wrong with it. Either it is a preview made for a newer game build ("needs a newer game"), or it is one of two Workshop items with the same mod id and the other one won (higher `version`, or the same version). | Update the game, or leave it: the other item is in use. |
| **Refused** | Something in it breaks the rules. The whole mod is left out, with one line naming the file and key. | Fix it (the program's checker finds most of these first) and RELOAD. See [Game rules and limits](reference/game-rules.md#when-the-game-refuses-a-mod). |

The files the game reads may add up to 256 MB per mod.

## From the Steam Workshop

Mods sit on the Workshop next to sites. Press **BROWSE WORKSHOP** on the Mods page (or open Dirt Town's Workshop in Steam) and subscribe. Steam downloads it; at the next visit to the main menu it is listed as "from the Workshop", with a key that opens its page, and its machines are at the station. Nothing is copied into `mods` by hand.

- **Updates** arrive through Steam and are taken at the main menu. A saved machine of a changed mod comes back where it was, at rest.
- **Removing:** unsubscribe in Steam. The game notices at the main menu, at RELOAD, or at the next start.
- **Same id in two places:** your own `mods` copy always wins over a Workshop item with that id, whatever the versions (the Workshop one is listed as refused). Of two Workshop items with one id, such as an author's item and its preview, the game uses the highest `version` it can read and lists the other as inactive.
- A Workshop item that is too big or has too many files is refused with the reason.

## Getting the machines in a game

Every loaded mod's machines are at the forward station for every player, without finding or buying them. Delivery and field recovery cost what the game's own vehicles cost; attachments are free. What the station offers depends on the item:

| The item has | Listed as | How it is used |
|---|---|---|
| A `[[seat]]` | a vehicle | Driven like the game's own. |
| `[hooks]` | an attachment | Delivered beside the station, or ordered already on a machine with a bracket (the game's large wheel loader, or a mod machine with `[bracket]`). |
| `[s_pins]` | an attachment | A tool for an S70 quick coupler (the game's excavator, or a mod machine with `[coupler]`). |
| `[tow_eye]` | a trailer | Delivered standing on its wheels; hitched by backing a pin (`[[hitch]]`) up to its eye. |
| none of these | not offered | The Mods page says "not at the station". |

## Multiplayer

A session always plays with the **host's** mods, file for file. Each loaded mod on the Mods page shows its id, version and an eight-digit content code worked out from the files the game reads.

When a player's mods differ from the host's, the game lists the host's mods (with sizes, and which the player already has) and asks before downloading. On **download and join** it fetches what is missing (from the Workshop when the host's version is the latest there, otherwise from the host), checks each mod as it would a local one, and plays with exactly the host's set: the player's own extra mods are off for that game. Mods fetched this way are kept for that game only and are never added to the player's own `mods`.

Hosting is therefore the way to let friends try a mod you have not published.

## Saves

A save with a mod's machine still loads without the mod: the machine is left out (the game says so once) and its record is kept, so it returns when the mod does.

The save (and every other player's game) carries the machine's state: where its first body is, each joint's position, articulations, bogies, an oscillating axle's roll, a road drive's steer, each `[[value]]`, moving `[[frame]]`s, latched panel toggles, the engine, revs and speed, the parking brake, the tailgate and what is hitched. A machine saved steered, tipped and loaded comes back that way.

If the mod's **structure** changed since the save (the number of bodies; joints' names, kinds or bodies; articulations, bogies, oscillating axle, road drive, belts, values or frames; or whether it has a seat, tracks, hitch, tailgate, bracket, coupler or tow eye), the machine comes back where it was but with every joint at rest.

Ids matter here: a save files a machine under its item id and mod id. Change either and the save treats it as a missing mod. There is no way to map an old id to a new one, so pick ids you will keep ([Game rules](reference/game-rules.md#ids-and-names)).

## What a mod is allowed to do

The game treats mod files as untrusted. Every key is checked, and scripts run in a sandbox: a script can read its own machine, ask its own rams, set its own joints, turn its own model's parts and tell its own sounds how hard the machine is working. It cannot open files, use the network, read a clock, change the ground, or touch other machines or players.

A script that errors, or goes over its time or memory, is stopped for good with one line in the game's log, and the machine carries on without it ([budgets](reference/game-rules.md#script-budgets)). The log is a file in the `log` folder next to `mods`.

## Sharing a mod

1. **Test it alone.** Export into your `mods` folder and press RELOAD after each change. A refusal names the file and key.
2. **Test it with friends.** Host a game: whoever joins gets the mod from you for that session.
3. **Publish it.** With Steam running, the Mods page shows **PUBLISH** under each loaded mod from your own folder. The first time, the game asks whether you made it; publish only your own work (copies of other authors' mods are removed). It uploads only the files the game reads. The item's title is the mod's `name`, and its thumbnail is the game's own picture of the first item (see [Pictures](#pictures)); Steam's page then opens for the description, screenshots and visibility. You may need to accept the Workshop agreement there first.
4. **Update it.** Raise `version` in `mod.toml` (the program: **Mod Info → Version**, [Mod Info and Items](reference/mod-info-and-items.md)) and press **UPDATE WORKSHOP**. The game refuses an update when nothing changed or `version` is not higher than last time. Steam shows "Version N" as the change note.
5. **Try a change on a preview** when it uses something only a newer build reads (a key a staging build added). Press **PUBLISH PREVIEW** from that build. A preview is a second Workshop item, "NAME (preview)", with the same files except that the uploaded `mod.toml` starts with `needs_build = <your build>` (your folder is not changed). Players on older builds see it as inactive and keep using your main item; players who can read it use whichever `version` is higher, so give the preview a higher `version` than the main item. **UPDATE PREVIEW** follows the same rules as an update. When the change is ready for everyone, raise `version` again and **UPDATE WORKSHOP**, so the main item overtakes the preview; keep the preview item for next time.

Do not put `needs_build` in your own `mod.toml`: a preview of a mod that already has it is refused. The program leaves it out unless you fill in **Needs game build**.

**On a beta branch** (such as staging), the game warns before PUBLISH or UPDATE WORKSHOP: your main item reaches everyone, including players on the default branch, whose game refuses keys only your build reads. Use PUBLISH PREVIEW for changes that need your build ([Game Builds](reference/game-builds.md)).

### workshop.toml

Publishing writes `workshop.toml` into the mod folder: which items it published (main and preview) and what it last sent. Keep it with the folder, because it is how the game knows to update the same item instead of making a new one. It is never uploaded and is not part of the mod; no item, rig or walk file may be named `workshop.toml`. If you delete an item on Steam, the next press of its key says it is gone and forgets it, and the press after that publishes a new one.

The Mods page has one switch per mod id, so it switches a mod's main item and preview together. A mod that exists only as a preview is inactive on every older build.

### Tags and ids on the Workshop

Mod items are tagged "Vehicle mod" and "Mod format 2" (sites are tagged "Map"), and carry the mod id. Before a first publish the game asks the Workshop whether another account's item already has that id. If so it refuses and opens that item: report it (on its page and in the Dirt Town Discord) if it is a copy of yours, or choose another id if it is someone else's own mod. An item published before this check claims its id at its next update, so raising `version` and updating once is enough. Only a public item holds an id.

### Mods that need other mods

A mod can list mods it depends on with `[[requires]]` in `mod.toml` ([Game rules](reference/game-rules.md#modtoml)). It can be published only once every required mod is on the Workshop (yours, or one you subscribe to), and its Steam page then lists them as required items. A normal publish is refused while a required mod is loaded from its author's preview; a preview may require one.

## Pictures

The game photographs each item itself: alone on flat sand at noon, from the front left, the same view for every mod. The station card shows that picture, and the Workshop thumbnail is the picture of the **first** `[[item]]` in `mod.toml`, so list the machine you want shown first. The program writes the items in the order they were added (the first item of the project first) and cannot reorder them yet. A `.jpg` or other picture in the folder is ignored and never uploaded.
