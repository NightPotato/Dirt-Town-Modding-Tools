#!/usr/bin/env bash
# The usual way to release is to push a tag: .github/workflows/release.yml builds Linux (program, command-line program, AppImage) and Windows and publishes them
# with SHA256SUMS. This script is for building the Windows program on this machine with Nix instead (a cross-build), into dist/native/<version>/ with a checksum:
#   scripts/release-native.sh
# The names are the ones src/update.rs looks for. It builds and checks; it does not publish.
set -euo pipefail
cd "$(dirname "$0")/.."
VER=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
OUT="dist/native/v$VER"
git add -N . >/dev/null 2>&1 || true   # nix builds only from files git knows
echo "== testing"; nix develop --command cargo test --release --no-default-features --features native 2>&1 | grep -E "test result|FAILED|panicked"
echo "== building the Windows program (v$VER)"
W=$(nix build .#windows-native --no-link --print-out-paths | tail -1)
mkdir -p "$OUT"; chmod -R u+w "$OUT"
cp "$W/bin/dt-studio.exe" "$OUT/dt-studio-windows-x86_64.exe"
( cd "$OUT" && sha256sum dt-studio-windows-x86_64.exe > SHA256SUMS && sha256sum -c SHA256SUMS )
echo "== $OUT"; ls -la "$OUT"
echo "Publish with: gh release create v$VER $OUT/dt-studio-windows-x86_64.exe $OUT/SHA256SUMS --title \"Dirt Town Mod Suite $VER\" --generate-notes"
echo "(the Linux files come from the workflow: push the tag v$VER and it adds them to the same release)"
