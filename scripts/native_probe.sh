#!/usr/bin/env bash
# Debug helper: start the native window on a virtual display and list the windows and GL support. Usage: nix develop -c scripts/native_probe.sh [FILE]
set -u
cd "$(dirname "$0")/.."
disp=":$((60 + RANDOM % 30))"
Xvfb "$disp" -screen 0 1360x840x24 +extension GLX >/dev/null 2>&1 &
xp=$!
sleep 1
env -u WAYLAND_DISPLAY WINIT_UNIX_BACKEND=x11 DISPLAY="$disp" LIBGL_ALWAYS_SOFTWARE=1 RUST_BACKTRACE=1 ./target/debug/dt-studio --native ${1:+"$1"} >"${CLAUDE_JOB_DIR:-/tmp}/dt-native-probe.log" 2>&1 &
ap=$!
sleep "${DT_SHOT_WAIT:-15}"
echo "--- app alive: $(kill -0 "$ap" 2>/dev/null && echo yes || echo no)"
DISPLAY="$disp" xwininfo -root -tree 2>&1 | head -20
DISPLAY="$disp" glxinfo -B 2>&1 | head -12
echo "--- log"; head -30 "${CLAUDE_JOB_DIR:-/tmp}/dt-native-probe.log"
kill "$ap" "$xp" 2>/dev/null
