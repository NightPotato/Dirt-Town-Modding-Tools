#!/usr/bin/env bash
# Build the release programs and gather what a GitHub release needs in dist/release/vX.Y.Z/ (the version is Cargo.toml's):
#   dt-studio-windows-x86_64.exe       the desktop program for Windows
#   dt-studio-cli-windows-x86_64.exe   Windows, no window: check / export on the command line, or --serve for the browser
#   dt-studio-cli-linux-x86_64         Linux, a static program that runs anywhere: opens the editor in your browser (a desktop window
#                                      needs the system's WebKit libraries, so Linux's window build is run with ./dt-studio.sh instead)
#   SHA256SUMS                         one line per program: the in-program updater installs only what it can verify against this
#   RELEASE_NOTES.md                   what the release page says
# The names are the ones src/update.rs looks for. This script builds and checks; it does not publish. Publish with, for example:
#   gh release create vX.Y.Z dist/release/vX.Y.Z/dt-studio-* dist/release/vX.Y.Z/SHA256SUMS --title "Dirt Town Mod Suite X.Y.Z" --notes-file dist/release/vX.Y.Z/RELEASE_NOTES.md
# SKIP_TESTS=1 skips the test run.
set -euo pipefail
cd "$(dirname "$0")/.."
VER=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
OUT="dist/release/v$VER"
if [ -z "${SKIP_TESTS:-}" ]; then echo "== tests"; nix develop --command cargo test --release 2>&1 | grep -E "test result|FAILED|panicked" ; fi
git add -N . >/dev/null 2>&1 || true   # nix builds only from files git knows; this marks new ones without staging them
echo "== building v$VER"
W=$(nix build .#windows-gui --no-link --print-out-paths | tail -1)
C=$(nix build .#windows-cli --no-link --print-out-paths | tail -1)
L=$(nix build .#linux-static-cli --no-link --print-out-paths | tail -1)
mkdir -p "$OUT"; chmod -R u+w "$OUT"
cp "$W/bin/dt-studio.exe" "$OUT/dt-studio-windows-x86_64.exe"
cp "$C/bin/dt-studio.exe" "$OUT/dt-studio-cli-windows-x86_64.exe"
cp "$L/bin/dt-studio" "$OUT/dt-studio-cli-linux-x86_64"
chmod 755 "$OUT/dt-studio-cli-linux-x86_64"
( cd "$OUT" && sha256sum dt-studio-windows-x86_64.exe dt-studio-cli-windows-x86_64.exe dt-studio-cli-linux-x86_64 > SHA256SUMS )
cat > "$OUT/RELEASE_NOTES.md" <<NOTES
## Dirt Town Mod Suite $VER

Turn a Blender model into a Dirt Town machine mod (mod format 2) and edit it visually. Step-by-step guide: [docs/how-to-use.md](https://github.com/NightPotato/Dirt-Town-Modding-Tools/blob/main/docs/how-to-use.md).

### Downloads

| File | For |
|---|---|
| \`dt-studio-windows-x86_64.exe\` | **Windows**: the desktop program (needs the WebView2 runtime, included in Windows 10 and 11). |
| \`dt-studio-cli-windows-x86_64.exe\` | Windows without a window: \`check\`, \`export\`, or \`--serve\` to use the editor in your browser. |
| \`dt-studio-cli-linux-x86_64\` | **Linux** (any x86-64, nothing to install): opens the editor in your browser. \`chmod +x\` it and run it. |
| \`SHA256SUMS\` | Checksums. The program checks an update against these before installing it. |

You need **Blender 3.6 or newer** to open a \`.blend\`, and the developers' tools folder (\`mod_build.py\` ...) for packing the mesh: set both under Settings. \`uv\` and a C++ compiler are only needed for the optional walk surface and far copy.

### Please note

Nothing here has been run in Dirt Town itself, and the Windows program has been cross-built but not run on a Windows machine. Treat the first export of any machine as a first draft.
NOTES
echo "== checks"
( cd "$OUT" && sha256sum -c SHA256SUMS )
echo "== $OUT"; ls -la "$OUT"
