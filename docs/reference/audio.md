# Audio

The **Audio** tab (bottom panel) is the one place for sound. It has two columns: **Voices** on the left and **Sounds** on the right.

![The Audio tab on the crawler dozer: voices on the left, their sound files on the right](../images/focus/audio-tab.png)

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
| `[[loop_voice]]` | A recording played round. `ease_s` sets how fast its level follows the render script (0.3 s by default); `start = { file, gain, fade_s }` (staging) plays a take once each time the level rises from 0 and crossfades into the loop, as the roller's exciter spins up |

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

## Common issues

| Symptom | Likely cause | Fix |
|---|---|---|
| A sound is refused (stereo, 24-bit, float) | The game takes mono 16-bit PCM only. | **Convert to game format** writes a fixed copy and uses it. |
| A sound is refused for its length or size | Under 0.05 s, over 30 s, or over 4 MB. | Trim it in an audio editor. The player already plays only the first 30 s. |
| *the voice rows use N different WAV files* / over 16 MB | The mod's sound total is over the limit. | Reuse files across voices, shorten loops, lower the sample rate. |
| **Play** does nothing | No system player was found (`pw-play`, `paplay` or `aplay` on Linux). | Install one (PipeWire, PulseAudio or ALSA utilities). |
| *the sound is not in the project's files or a mod folder* | The voice names a file the program cannot find. | **Assign…** or **Replace…** with the file, or **Add a WAV to the mod…**. |
| *[[…]] needs a seat: every voice row requires a seat* | Voices belong to a machine with a seat. | Add the seat, or remove the voice. |
| *[[jolt_voice]] and [[klonk]] exclude each other* (likewise ram and bed voices) | Only one of each pair. | Keep one. |
| *give at least one of hydraulic_raise and hydraulic_lower* | A ram voice with no sounds. | Assign a raise or lower sound. |
| *voice '…' is named by … and by …* | Two voice rows share a name. | Rename one. |
