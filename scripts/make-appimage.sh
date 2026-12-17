#!/usr/bin/env bash
# Pack the Linux program into an AppImage: one file to download, mark executable and run.
#   scripts/make-appimage.sh PROGRAM OUTPUT      e.g. scripts/make-appimage.sh target/release/dt-studio dt-studio-linux-x86_64.AppImage
# glibc and the window/graphics libraries (X11, Wayland, OpenGL) are the system's (they must match its driver). The other libraries the program links
# are copied in: BUNDLE_LIBS = space-separated file paths. Needs patchelf and appimagetool on PATH or APPIMAGETOOL set.
set -euo pipefail
prog="$1"; out="$2"
here="$(cd "$(dirname "$0")/.." && pwd)"
dir="$(mktemp -d)/DirtTown.AppDir"
mkdir -p "$dir/usr/bin"
cp "$prog" "$dir/usr/bin/dt-studio"; chmod 755 "$dir/usr/bin/dt-studio"
if [ -n "${BUNDLE_LIBS:-}" ]; then   # libstdc++, libgcc_s, libudev: found by release.sh with ldd
  mkdir -p "$dir/usr/lib"
  for l in $BUNDLE_LIBS; do cp -L "$l" "$dir/usr/lib/"; done
  chmod 644 "$dir"/usr/lib/*
  patchelf --force-rpath --set-rpath '$ORIGIN/../lib' "$dir/usr/bin/dt-studio"
fi
cp "$here/icons/128x128.png" "$dir/dt-studio.png"
cat > "$dir/dt-studio.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=Dirt Town Mod Suite
Comment=Turn a Blender model into a Dirt Town machine mod
Exec=dt-studio --native
Icon=dt-studio
Categories=Development;Graphics;
Terminal=false
DESK
cat > "$dir/AppRun" <<'RUN'
#!/bin/sh
here="$(dirname "$(readlink -f "$0")")"
exec "$here/usr/bin/dt-studio" --native "$@"
RUN
chmod 755 "$dir/AppRun"
tool="${APPIMAGETOOL:-appimagetool}"
ARCH=x86_64 "$tool" --appimage-extract-and-run "$dir" "$out" 2>/dev/null || ARCH=x86_64 "$tool" "$dir" "$out"
chmod 755 "$out"
echo "$out"
