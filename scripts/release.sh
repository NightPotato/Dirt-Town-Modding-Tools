#!/usr/bin/env bash
# One command to test, build and package a release for a manual GitHub upload:   scripts/release.sh
#   dt-studio-windows-x86_64.exe       the desktop program for Windows (nothing else needs to sit beside it)
#   dt-studio-cli-windows-x86_64.exe   Windows, no window: check, export, far, walk and mcp on the command line
#   dt-studio-linux-x86_64             the desktop program for Linux (patched to run on the system's own loader; needs glibc no older than the one reported below)
#   dt-studio-linux-x86_64.AppImage    the same, in one file (made when $APPIMAGETOOL or appimagetool on PATH is found)
#   dt-studio-cli-linux-x86_64         Linux, no window (patched like the desktop program, same glibc needs)
#   SHA256SUMS                         every file's checksum (the in-program updater checks it)
# Everything goes to dist/release/vX.Y.Z/. The names are the ones src/update.rs looks for. It builds and checks; it does not publish: the last line prints the gh command.
# SKIP_TESTS=1 skips the test run. Needs Nix (the Windows programs cross-build in it; the Linux desktop program builds in the dev shell).
set -euo pipefail
cd "$(dirname "$0")/.."
VER=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
OUT="dist/release/v$VER"
if [ -z "${SKIP_TESTS:-}" ]; then echo "== tests"; nix develop --command cargo test --release 2>&1 | tee dist/test.log | grep -E "test result|FAILED|panicked"; grep -q "test result: ok" dist/test.log && ! grep -q "FAILED" dist/test.log || { echo "tests failed"; exit 1; }; fi
git add -N -- . ':!.claude' >/dev/null 2>&1 || true   # nix builds only from files git knows
echo "== building v$VER"
W=$(nix build .#windows-native --no-link --print-out-paths | tail -1)
C=$(nix build .#windows-cli --no-link --print-out-paths | tail -1)
nix develop --command cargo build --release
nix develop --command env CARGO_TARGET_DIR=target/cli cargo build --release --no-default-features   # the no-window program (the static musl build cannot link the far-copy simplifier's C++)
mkdir -p "$OUT"; chmod -R u+w "$OUT"
cp "$W/bin/dt-studio.exe" "$OUT/dt-studio-windows-x86_64.exe"
cp "$C/bin/dt-studio.exe" "$OUT/dt-studio-cli-windows-x86_64.exe"
cp target/cli/release/dt-studio "$OUT/dt-studio-cli-linux-x86_64"; chmod 755 "$OUT/dt-studio-cli-linux-x86_64"
# the Linux desktop program: built against Nix's glibc, so point it at the system's loader and drop the Nix library path (it opens X11, Wayland and OpenGL when it starts)
cp target/release/dt-studio "$OUT/dt-studio-linux-x86_64"; chmod 755 "$OUT/dt-studio-linux-x86_64"
nix shell nixpkgs#patchelf --command bash -c "patchelf --set-interpreter /lib64/ld-linux-x86-64.so.2 --remove-rpath '$OUT/dt-studio-linux-x86_64' '$OUT/dt-studio-cli-linux-x86_64'"
GLIBC=$(nix shell nixpkgs#binutils --command bash -c "objdump -T '$OUT/dt-studio-linux-x86_64' | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -1")
echo "== the Linux desktop program needs ${GLIBC:-glibc}"
# Ubuntu 24.04 has 2.39: a newer need shuts out most people (see src/oldglibc.rs)
if [ "$(printf '%s\n' "$GLIBC" GLIBC_2.39 | sort -V | tail -1)" != GLIBC_2.39 ]; then echo "it needs a newer glibc than Ubuntu 24.04 has"; exit 1; fi
rm -f "$OUT/dt-studio-linux-x86_64.AppImage"
# (libudev is the system's: every desktop has it, and this machine's copy asks for a newer glibc than Ubuntu 24.04 has)
LIBS=$(nix develop --command ldd target/release/dt-studio | awk '/=> \/nix\/store/ && $1 !~ /^(\/|libc\.|libm\.|libdl\.|libpthread\.|librt\.|libudev\.)/ {print $3}' | tr '\n' ' ')
echo "== bundled into the AppImage: $LIBS"
# appimagetool is not in nixpkgs any more: use $APPIMAGETOOL, or a copy on PATH (https://github.com/AppImage/appimagetool/releases, the x86_64 AppImage, made executable)
TOOL="${APPIMAGETOOL:-$(command -v appimagetool || true)}"
if [ -n "$TOOL" ] && [ -x "$TOOL" ]; then
  for l in $LIBS; do if nix shell nixpkgs#binutils --command objdump -p "$l" | grep -Eq 'GLIBC_2\.4[0-9]|GLIBC_ABI_GNU2_TLS'; then echo "$l asks for a newer glibc than Ubuntu 24.04 has: it cannot be bundled"; exit 1; fi; done
  APPIMAGETOOL="$TOOL" BUNDLE_LIBS="$LIBS" nix shell nixpkgs#patchelf nixpkgs#file --command scripts/make-appimage.sh "$OUT/dt-studio-linux-x86_64" "$OUT/dt-studio-linux-x86_64.AppImage" >/dev/null || { echo "the AppImage was not made: people running the last one could not update to this release"; exit 1; }
else echo "(no AppImage: set APPIMAGETOOL to the appimagetool program, or put it on PATH)"; fi
( cd "$OUT" && sha256sum dt-studio-* > SHA256SUMS && sha256sum -c SHA256SUMS )
echo "== $OUT"; ls -la "$OUT"
echo "Publish with: gh release create v$VER $OUT/dt-studio-* $OUT/SHA256SUMS --title \"Dirt Town Mod Suite $VER\" --generate-notes"
