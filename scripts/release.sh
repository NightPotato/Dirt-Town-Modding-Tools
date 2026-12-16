#!/usr/bin/env bash
# Build the programs on this machine with Nix (a Windows cross-build) into dist/release/vX.Y.Z/ with SHA256SUMS and notes. The usual way to release is the CI
# (.github/workflows/release.yml: a commit with [ci-build] in its message merged into main builds Linux and Windows and publishes them); this is for a local build.
#   dt-studio-windows-x86_64.exe       the desktop program for Windows (nothing else needs to sit beside it)
#   dt-studio-cli-windows-x86_64.exe   Windows, no window: check / export on the command line, or --serve for the old browser UI
#   dt-studio-cli-linux-x86_64         Linux, a static program that runs anywhere (the desktop program for Linux comes from the CI, built on a common glibc)
# The names are the ones src/update.rs looks for. It builds and checks; it does not publish. SKIP_TESTS=1 skips the test run.
set -euo pipefail
cd "$(dirname "$0")/.."
VER=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
OUT="dist/release/v$VER"
if [ -z "${SKIP_TESTS:-}" ]; then echo "== tests"; nix develop --command cargo test --release 2>&1 | grep -E "test result|FAILED|panicked"; fi
git add -N . >/dev/null 2>&1 || true   # nix builds only from files git knows
echo "== building v$VER"
W=$(nix build .#windows-native --no-link --print-out-paths | tail -1)
C=$(nix build .#windows-cli --no-link --print-out-paths | tail -1)
L=$(nix build .#linux-static-cli --no-link --print-out-paths | tail -1)
mkdir -p "$OUT"; chmod -R u+w "$OUT"
cp "$W/bin/dt-studio.exe" "$OUT/dt-studio-windows-x86_64.exe"
cp "$C/bin/dt-studio.exe" "$OUT/dt-studio-cli-windows-x86_64.exe"
cp "$L/bin/dt-studio" "$OUT/dt-studio-cli-linux-x86_64"; chmod 755 "$OUT/dt-studio-cli-linux-x86_64"
( cd "$OUT" && sha256sum dt-studio-windows-x86_64.exe dt-studio-cli-windows-x86_64.exe dt-studio-cli-linux-x86_64 > SHA256SUMS && sha256sum -c SHA256SUMS )
echo "== $OUT"; ls -la "$OUT"
echo "Publish with: gh release create v$VER $OUT/dt-studio-* $OUT/SHA256SUMS --title \"Dirt Town Mod Suite $VER\" --generate-notes"
