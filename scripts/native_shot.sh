#!/usr/bin/env bash
# Screenshot the native (egui) window under a virtual X display, for comparing with the web UI.
#   nix develop -c scripts/native_shot.sh out.png [FILE]     (build first: cargo build --no-default-features --features native)
# DT_SHOT_WAIT seconds to wait before the grab (default 10); DT_SHOT_SIZE the screen (default 1360x840).
set -u
cd "$(dirname "$0")/.."
out="${1:?usage: native_shot.sh out.png [FILE]}"; file="${2:-}"
size="${DT_SHOT_SIZE:-1360x840}"
disp=":$((60 + RANDOM % 30))"
Xvfb "$disp" -screen 0 "${size}x24" >/dev/null 2>&1 &
xp=$!
sleep 1
log="$(mktemp)"
env -u WAYLAND_DISPLAY WINIT_UNIX_BACKEND=x11 DISPLAY="$disp" LIBGL_ALWAYS_SOFTWARE=1 ./target/debug/dt-studio --native ${file:+"$file"} >"$log" 2>&1 &
ap=$!
sleep "${DT_SHOT_WAIT:-10}"
DISPLAY="$disp" import -window root "$out"
kill "$ap" "$xp" 2>/dev/null
tail -5 "$log"
rm -f "$log"
