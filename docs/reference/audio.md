# Audio

The **Audio** tab (bottom panel) is the one place for sound. It has two columns: **Voices** on the left and **Sounds** on the right.

![The Audio tab on the crawler dozer: its voices and sound files](../images/15-audio.png)

## Voices

A voice is a row that says how a sound source behaves. The voice tables are:

| Table | Plays |
|---|---|
| `[[engine_voice]]` | The engine's loops and its start |
| `[[pump_voice]]` | The hydraulic pump |
| `[[track_voice]]` | The tracks |
| `[[klonk]]` | Knocks and clanks (a bucket hitting its stop) |
| `[horn]` | The horn |
| `[[bed_voice]]` | A dump bed |
| `[[jolt_voice]]` | Jolts and landings |
| `[[drive_voice]]` | The drive |
| `[[ram_voice]]` | A ram moving |
| `[[loop_voice]]` | A recording played round |

Add a row for each source and fill in its settings. Lists of takes have their own add buttons: **+ loop**, **+ start**, **+ take (soft to hard)**, **+ hit take**, **+ jolt take**, **+ landing take**, **+ top take**.

## Sounds

The right column lists every sound file the voices name, grouped by voice (*Engine voice "diesel"*, *Klonk "bucket"* ...). Each file shows:

- its length, size and a **waveform**,
- **Play** / **Stop**. Sound plays through your system's own audio player (`pw-play`, `paplay` or `aplay` on Linux, the Windows sound player, `afplay` on a Mac). Starting another sound stops the first. A long or studio-quality file plays as its first 30 s in mono, which is all the game plays,
- **Replace…** (a file from disk) or **Assign…**, and a drop-down of the sounds already in the mod,
- **Remove**,
- what the game would refuse, if anything.

**Add a WAV to the mod…** puts a file in the mod's files so it can be chosen in the drop-downs. A sound's file is copied into the mod on export.

**Totals** at the bottom compare the mod's sounds with the limits.

## The game's limits

| Rule | Limit |
|---|---|
| Format | WAV, mono, 16-bit PCM |
| Sample rate | 8 000 to 96 000 Hz |
| Length | 0.05 to 30 s |
| One file | up to 4 MB |
| A mod | up to 64 files and 16 MB in all |

A file that is stereo, 24-bit or float shows what is wrong, and a **Convert to game format** button. It writes a copy next to the original as mono 16-bit PCM and uses that.

The **Stats** tab shows the sound size against the 16 MB limit ([Checks, stats and the console](checks-and-stats.md#stats)).

## Sounds from scripts

Scripts reach sounds through voice rows (`machine.voice`), so give every sound a script uses a voice row here. A format 1 mod's sounds played by a script cannot be converted ([Opening files and projects](opening-and-projects.md#format-1-mods)).
