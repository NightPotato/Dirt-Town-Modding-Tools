#!/usr/bin/env bash
# Makes the documentation's screenshots of the native program from the developers' official examples only (nothing unreleased), on a virtual display.
#   nix develop -c scripts/shots.sh <official examples_f2 folder> [out folder]       needs the debug build (cargo build) and the test tools of nix develop
# The coordinates are those of a 1700 x 1000 window: if the layout changes, run it and look at what it made.
set -eu
EX="${1:?usage: scripts/shots.sh <examples_f2 folder> [out folder]}"; OUT="${2:-docs/images}"
HERE="$(cd "$(dirname "$0")/.." && pwd)"; TMP="$(mktemp -d)"; mkdir -p "$OUT"
export DT_SHOT_SIZE=1700x1000
# shot NAME EXAMPLE STEPS...   (EXAMPLE "-" opens nothing)
shot() {
  local name="$1" ex="$2"; shift 2
  local file=""; [ "$ex" != "-" ] && file="$EX/$ex"
  "$HERE/scripts/native_click.sh" "$TMP" ${file:+"$file"} -- wait 10 focus size 1700 1000 wait 3 "$@" shot "$name" >/dev/null 2>&1 || true
  cp "$TMP/$name.png" "$OUT/$name.png" && echo "$name"
}
FRAME="click 1314 80 scroll 2 wait 1"     # fit the model, then zoom a little
shot 01-start - wait 2
shot 02-opened flatbed_truck $FRAME
shot 03-select-parts flatbed_truck $FRAME sdrag 600 230 900 430 wait 1
shot 04-body-properties flatbed_truck $FRAME click 60 106 wait 1
shot 05-joint-properties wheel_loader $FRAME click 703 752 wait 1
shot 06-paint crawler_dozer $FRAME click 391 653 wait 1
shot 07-drive crawler_dozer $FRAME click 484 653 wait 1
shot 08-controls-window crawler_dozer click 338 16 wait 1 click 360 76 wait 2
shot 09-scripts-window crawler_dozer click 338 16 wait 1 click 360 52 wait 2
shot 10-mod-info flatbed_truck click 1516 52 wait 1
shot 11-export flatbed_truck click 1575 52 wait 1
shot 12-pose wheel_loader $FRAME click 80 645 wait 1 drag 14 726 120 726 wait 1 drag 14 776 140 776 wait 2
shot 13-driver-rigging flatbed_truck click 338 16 wait 1 click 360 100 wait 2
shot 14-signals articulated_hauler wait 1
shot 15-audio crawler_dozer $FRAME click 345 653 wait 2
shot 16-extras wheel_loader $FRAME click 596 653 wait 1
shot 17-view-menu crawler_dozer $FRAME click 279 16 wait 1
rm -rf "$TMP"
