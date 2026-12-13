#!/usr/bin/env bash
# Makes the documentation's screenshots from the developers' official examples only (nothing unreleased).
#   scripts/shots.sh <official examples_f2 folder> [out folder]     needs the release binary and chromium (nix shell nixpkgs#chromium)
set -eu
EX="${1:?usage: scripts/shots.sh <examples_f2 folder> [out]}"; OUT="${2:-docs/images}"; HERE="$(cd "$(dirname "$0")/.." && pwd)"; BIN="$HERE/target/release/dt-studio"
mkdir -p "$OUT"; PORT=7950
CH="chromium"; command -v chromium >/dev/null || CH="nix shell nixpkgs#chromium -c chromium"
shot() { # shot <example|-> <name> <query> [width height]
  local ex="$1" name="$2" q="$3" w="${4:-1500}" h="${5:-900}"
  [ -z "${ONLY:-}" ] || [ "$ONLY" = "$name" ] || return 0
  if [ "$ex" = "-" ]; then "$BIN" --serve --no-browser --port $PORT >/dev/null 2>&1 & else "$BIN" --serve "$EX/$ex" --no-browser --port $PORT >/dev/null 2>&1 & fi
  local pid=$!; sleep 1.5
  $CH --headless=new --no-sandbox --use-angle=swiftshader --enable-unsafe-swiftshader --ignore-gpu-blocklist --window-size=$w,$h --virtual-time-budget=45000 --screenshot="$OUT/$name.png" "http://127.0.0.1:$PORT/?$q" >/dev/null 2>&1 || true
  kill $pid 2>/dev/null; wait $pid 2>/dev/null || true; echo "$name"
}
shot -              01-start            ""
shot flatbed_truck  02-opened           ""
shot flatbed_truck  03-select-parts     "selpart=wheel_fr,wheel_fl,wheel_rr,wheel_rl&yaw=0.6&pitch=0.3&dist=9"
shot flatbed_truck  04-body-properties  "tab=bodies"
shot wheel_loader   05-joint-properties "select=joint:1&tab=joints&yaw=2.2&pitch=0.25&dist=12"
shot flatbed_truck  06-paint            "tab=paint"
shot flatbed_truck  07-drive            "tab=drive"
shot flatbed_truck  08-controls-window  "openwin=controls"
shot crawler_dozer  09-scripts-window   "openwin=scripts:step"
shot flatbed_truck  10-mod-info         "tab=mod"
shot flatbed_truck  11-export           "tab=check"
shot wheel_loader   12-pose             "tab=joints&pose=hitch.steer:30,lift:20&yaw=2.2&pitch=0.3&dist=12"
shot wheel_loader   13-rigging          "tab=joints&yaw=2.2&pitch=0.3&dist=12&rigging=1"
shot crawler_dozer  17-view-menu        "viewpanel=1&select=body:2&yaw=2.3&pitch=0.3&dist=11"
shot articulated_hauler 14-signals      "tab=signals"
shot crawler_dozer  15-audio            "tab=audio"
shot wheel_loader   16-extras           "tab=extras"
