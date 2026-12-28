#!/usr/bin/env bash
# Drive the native window with real mouse/keyboard events on a virtual X display and take screenshots.
#   nix develop -c scripts/native_click.sh OUTDIR [FILE] -- STEP...
# STEP is one of:  hold KEY SECONDS | move X Y | focus | size W H | click X Y | rclick X Y | dclick X Y | type TEXT | key NAME | wait SECONDS | shot NAME | drag X1 Y1 X2 Y2 | sdrag X1 Y1 X2 Y2 (with Shift) | slow X1 Y1 X2 Y2 (a drag that rests over its target before letting go) | scroll N | down N | wfocus TITLE | wclose TITLE (Alt+F4 to the window whose title holds TITLE; needs DT_WM)
# Example: scripts/native_click.sh /tmp/o -- wait 6 click 461 262 wait 2 shot open
# DT_WM=$(nix shell nixpkgs#openbox -c which openbox) runs a window manager on the display (for wfocus and wclose).
set -u
cd "$(dirname "$0")/.."
out="$1"; shift
file=""; if [ "$1" != "--" ]; then file="$1"; shift; fi
shift  # the --
mkdir -p "$out"
disp=":$((60 + RANDOM % 30))"
Xvfb "$disp" -screen 0 "${DT_SHOT_SIZE:-1360x840}x24" >/dev/null 2>&1 &
xp=$!
sleep 1
# DT_WM=/path/to/openbox: run a window manager too (window titles, focus, a real close request)
if [ -n "${DT_WM:-}" ]; then DISPLAY="$disp" "$DT_WM" >/dev/null 2>&1 & wp=$!; sleep 1; fi
log="$out/app.log"
env -u WAYLAND_DISPLAY WINIT_UNIX_BACKEND=x11 DISPLAY="$disp" LIBGL_ALWAYS_SOFTWARE=1 ./target/${DT_PROFILE:-debug}/dt-studio --native ${file:+"$file"} >"$log" 2>&1 &
ap=$!
export DISPLAY="$disp"
while [ $# -gt 0 ]; do
  case "$1" in
    move)   xdotool mousemove "$2" "$3"; shift 3 ;;
    click)  xdotool mousemove "$2" "$3"; sleep 0.3; xdotool click 1; shift 3 ;;
    rclick) xdotool mousemove "$2" "$3"; sleep 0.3; xdotool click 3; shift 3 ;;
    dclick) xdotool mousemove "$2" "$3"; sleep 0.3; xdotool click --repeat 2 --delay 80 1; shift 3 ;;
    type)   xdotool type --delay 40 "$2"; shift 2 ;;
    key)    xdotool key "$2"; shift 2 ;;
    wait)   sleep "$2"; shift 2 ;;
    size)   xdotool windowsize "$(xdotool search --onlyvisible --name "Dirt Town" | head -1)" "$2" "$3"; shift 3 ;;
    focus)  xdotool windowfocus "$(xdotool search --onlyvisible --name "Dirt Town" | head -1)"; shift 1 ;;
    wfocus) xdotool windowactivate --sync "$(xdotool search --onlyvisible --name "$2" | head -1)"; shift 2 ;;
    wclose) xdotool windowactivate --sync "$(xdotool search --onlyvisible --name "$2" | head -1)"; sleep 0.3; xdotool key alt+F4; shift 2 ;;
    hold)   xdotool keydown "$2"; sleep "$3"; xdotool keyup "$2"; shift 3 ;;
    scroll) xdotool click --repeat "$2" 4; shift 2 ;;
    down)   xdotool click --repeat "$2" 5; shift 2 ;;
    drag)   xdotool mousemove "$2" "$3"; sleep 0.2; xdotool mousedown 1; sleep 0.2; for k in 1 2 3 4 5 6 7 8; do xdotool mousemove $(( $2 + ($4 - $2) * k / 8 )) $(( $3 + ($5 - $3) * k / 8 )); sleep 0.08; done; sleep 0.2; xdotool mouseup 1; shift 5 ;;
    slow)   xdotool mousemove "$2" "$3"; sleep 0.3; xdotool mousedown 1; sleep 0.3; for k in $(seq 1 30); do xdotool mousemove $(( $2 + ($4 - $2) * k / 30 )) $(( $3 + ($5 - $3) * k / 30 )); sleep 0.05; done; sleep 0.8; xdotool mousemove $(( $4 + 3 )) $5; sleep 0.5; xdotool mouseup 1; shift 5 ;;
    sdrag)  xdotool keydown shift; xdotool mousemove "$2" "$3"; sleep 0.2; xdotool mousedown 1; sleep 0.2; for k in 1 2 3 4 5 6 7 8; do xdotool mousemove $(( $2 + ($4 - $2) * k / 8 )) $(( $3 + ($5 - $3) * k / 8 )); sleep 0.08; done; sleep 0.2; xdotool mouseup 1; xdotool keyup shift; shift 5 ;;
    shot)   sleep 0.8; import -window root "$out/$2.png"; shift 2 ;;
    *) echo "unknown step $1"; break ;;
  esac
done
kill "$ap" ${wp:-} "$xp" 2>/dev/null
tail -5 "$log"
