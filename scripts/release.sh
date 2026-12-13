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
# SKIP_TESTS=1 skips the test run. RC=1 makes a release candidate: the folder and tag are vX.Y.Z-rc1, and the notes say so (publish it with gh's --prerelease).
set -euo pipefail
cd "$(dirname "$0")/.."
VER=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
TAG="v$VER${RC:+-rc$RC}"
OUT="dist/release/$TAG"
NODE="node"; command -v node >/dev/null 2>&1 || NODE="nix shell nixpkgs#nodejs -c node"
if [ -z "${SKIP_TESTS:-}" ]; then echo "== tests"; nix develop --command cargo test --release 2>&1 | grep -E "test result|FAILED|panicked" ; fi
git add -N . >/dev/null 2>&1 || true   # nix builds only from files git knows; this marks new ones without staging them
echo "== building $TAG"
W=$(nix build .#windows-gui --no-link --print-out-paths | tail -1)
C=$(nix build .#windows-cli --no-link --print-out-paths | tail -1)
L=$(nix build .#linux-static-cli --no-link --print-out-paths | tail -1)
mkdir -p "$OUT"; chmod -R u+w "$OUT"
cp "$W/bin/dt-studio.exe" "$OUT/dt-studio-windows-x86_64.exe"
cp "$C/bin/dt-studio.exe" "$OUT/dt-studio-cli-windows-x86_64.exe"
cp "$L/bin/dt-studio" "$OUT/dt-studio-cli-linux-x86_64"
chmod 755 "$OUT/dt-studio-cli-linux-x86_64"
# the Windows desktop program is linked to WebView2Loader.dll and will not start without it beside the .exe: ship the DLL (the one the webview2-com-sys crate carries) and a zip with both
DLL=$(find /nix/store -maxdepth 3 -path '*webview2-com-sys-*/x64/WebView2Loader.dll' 2>/dev/null | head -1)
[ -n "$DLL" ] || { echo "WebView2Loader.dll not found in the nix store: the Windows desktop program cannot start without it"; exit 1; }
cp "$DLL" "$OUT/WebView2Loader.dll"; chmod 644 "$OUT/WebView2Loader.dll"
rm -f "$OUT/dt-studio-windows-x86_64.zip"
( cd "$OUT" && nix shell nixpkgs#zip -c zip -q dt-studio-windows-x86_64.zip dt-studio-windows-x86_64.exe WebView2Loader.dll )
( cd "$OUT" && sha256sum dt-studio-windows-x86_64.exe dt-studio-cli-windows-x86_64.exe dt-studio-cli-linux-x86_64 WebView2Loader.dll dt-studio-windows-x86_64.zip > SHA256SUMS )
cat > "$OUT/RELEASE_NOTES.md" <<NOTES
## Dirt Town Mod Suite $VER${RC:+ (release candidate $RC)}
${RC:+
**This is a release candidate**: please try it and report what breaks before the full $VER release.
}
Turn a Blender model into a Dirt Town machine mod (mod format 2) and edit it visually. Step-by-step guide: [docs/how-to-use.md](https://github.com/NightPotato/Dirt-Town-Modding-Tools/blob/main/docs/how-to-use.md).

### Downloads

| File | For |
|---|---|
| \`dt-studio-windows-x86_64.zip\` | **Windows, the one to download**: the desktop program and \`WebView2Loader.dll\`. Unzip both into one folder and run the .exe. Needs the WebView2 runtime, included in Windows 10 and 11. |
| \`dt-studio-windows-x86_64.exe\`, \`WebView2Loader.dll\` | The same two files separately. The .exe does not start without the DLL beside it ("WebView2Loader.dll was not found"). |
| \`dt-studio-cli-windows-x86_64.exe\` | Windows without a window: \`check\`, \`export\`, or \`--serve\` to use the editor in your browser. |
| \`dt-studio-cli-linux-x86_64\` | **Linux** (any x86-64, nothing to install): opens the editor in your browser. \`chmod +x\` it and run it. |
| \`SHA256SUMS\` | Checksums. The program checks an update against these before installing it. |

You need **Blender 3.6 or newer** to open a \`.blend\` (set its path under Settings if it is not found). Nothing else is required: the program packs the mesh itself.

### Please note

Nothing here has been run in Dirt Town itself, and the Windows program has been cross-built but not run on a Windows machine. Treat the first export of any machine as a first draft.
NOTES
# optional: DT_AUDIT_REF=<a reference document> checks the programs and the sources for copied text and for paths from this machine
if [ -n "${DT_AUDIT_REF:-}" ]; then echo "== audit"; $NODE scripts/audit_clean.js "$DT_AUDIT_REF" "$OUT"/dt-studio-* README.md docs src web schema.json blender scripts || { echo "audit found something: fix it before publishing"; exit 1; }; fi
echo "== checks"
( cd "$OUT" && sha256sum -c SHA256SUMS )
echo "== $OUT"; ls -la "$OUT"
