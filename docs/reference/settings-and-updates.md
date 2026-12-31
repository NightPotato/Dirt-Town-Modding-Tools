# Settings and updates

**File → Settings…** (or the gear in the header) opens the settings window. Press **Save** to keep your changes.

## Settings

| Setting | Meaning |
|---|---|
| **Blender** | The `blender` program. Leave it blank to let the program look for it (below). |
| **The developers' mod tools folder** | The folder that holds `mod_build.py` (from the developers' mod zip). Leave it blank to let the program look for it. Optional: see [Export](export.md#mesh-packer). |
| **Template repository → Address** | Where the Scripts window's *Online* list asks for templates. `http://127.0.0.1:8787` when blank. Run your own with [`dt-studio repo`](command-line.md#dt-studio-repo). |
| **Template repository → Key** | For a repository that asks for one. It is sent only over `https://`, or to a repository on this machine, and is kept in the program's settings file. **Forget the key** removes it. |
| **Look for a newer release when the program starts** | On by default |
| **Leave "Left out of the model" out of the outliner** | Hides that Outliner section entirely |
| **Undo steps** | How many edits Undo can step back through, 0 to 500. 50 when not set; 0 turns undo off. |
| **Panning slows down as the camera gets closer** | On by default. Off pans at one steady speed whatever the zoom. |
| **Use the desktop's title bar** | The desktop draws the main window's title bar (with its own minimise, maximise and close), and moves, snaps and sends the window to another screen. Off by default: the program draws its own title bar with its window buttons. Takes effect when you press Save. |

### How Blender is found

In this order, the first that exists:

1. the path in Settings,
2. the `DT_BLENDER` environment variable,
3. `blender` (or `blender.exe`) on `PATH`,
4. **Windows**: each version under `C:\Program Files\Blender Foundation` and `C:\Program Files (x86)\Blender Foundation` (newest first), then `%LOCALAPPDATA%\Programs\Blender Foundation\Blender\blender.exe`,
5. **Linux**: `/usr/bin/blender`, `/usr/local/bin/blender`, `/opt/blender/blender`, `/snap/bin/blender`, the Flatpak export `/var/lib/flatpak/exports/bin/org.blender.Blender`, and `~/.local/bin/blender`.

Blender 3.6 or newer is needed, and only to open a `.blend`. `dt-studio blender` prints the one that will be used.

### How the developers' tools are found

In this order, the first folder that holds `mod_build.py`:

1. the folder in Settings,
2. the `DT_OFFICIAL_TOOLS` environment variable,
3. a `tools` folder beside the program (or two folders up from it),
4. a `tools` folder in the current folder.

`DT_NO_OFFICIAL=1` makes the program act as if they are not there.

## Where things are stored

| File | Linux | Windows |
|---|---|---|
| Settings and the recent list | `~/.config/dirt-town-studio/settings.json` (or under `$XDG_CONFIG_HOME`) | `%APPDATA%\dirt-town-studio\settings.json` |
| Panel layout (docking) | `dock.json` beside it | the same |
| Saved layouts (Layout menu) | `layouts/` beside it, one `.json` each | the same |
| Your script templates | `templates/` beside it | the same |
| The Console's saved log | `dt-studio-log.txt` beside it | the same |

The program never writes into the game's folders.

## Updates

A moment after the program starts (unless the setting is off), it asks the project's GitHub releases for the latest version. **File → Check for updates…** asks on demand. When a newer version exists, a dialog shows its release notes and offers:

- **Update now**: downloads the program, checks it against the release's **SHA-256 checksum**, puts it in place of the running program, and asks you to **Restart now** or **Later**. On Windows the old program is renamed to `.exe.old` and cleaned up at the next start.
- **Later**: asks again next time.
- **Skip this version**: no more prompts until a newer one comes out.

A download is installed only when it matches a checksum: the uploaded file's own digest, a `<name>.sha256` file, or `SHA256SUMS`. Without a matching download or checksum, the release is still announced with a link to its page, but it is not installed for you.

The updater needs `curl`, which Windows 10 and 11 and most Linux systems already have. The release file names it looks for are `dt-studio-linux-x86_64`, `dt-studio-linux-x86_64.AppImage`, `dt-studio-windows-x86_64.exe`, `dt-studio-cli-linux-x86_64` and `dt-studio-cli-windows-x86_64.exe`.

## Environment variables

| Variable | Effect |
|---|---|
| `DT_BLENDER` | Path to Blender |
| `DT_OFFICIAL_TOOLS` | The developers' tools folder |
| `DT_NO_OFFICIAL` | Act as if the developers' tools are not there |
| `DT_LOG` | How much the log keeps: `trace`, `debug`, `info` (default), `warn`, `error` |
| `DT_UPDATE_URL`, `DT_UPDATE_TARGET` | Point the updater elsewhere (for tests) |
| `DT_FRAMES` | Print where each frame's time goes (for development) |

## Common issues

| Symptom | Likely cause | Fix |
|---|---|---|
| *Blender was not found* | It is not in any place listed above. | Set the path, or `DT_BLENDER`. `dt-studio blender` shows what is found. |
| The Export tab does not offer the developers' packer | `mod_build.py` is not in any place listed above, or `DT_NO_OFFICIAL` is set. | Set the folder under Settings. |
| *Update now* is not offered | The release has no download for this platform or no checksum for it. | Download it from the release page by hand. |
| The update check fails | No network, or no `curl`. | Install `curl`, or turn the check off. |
| After an update on Windows a `.exe.old` file is left | It is removed at the next start. | Start the program once more. |
| The layout looks wrong after a change of screen | The saved layout is for the old size. | **View → Reset layout**. |
