#!/usr/bin/env bash
# Makes the feature pages' close-up screenshots (docs/images/focus/) and the two full-window shots that need a set-up state (05, 12),
# from the developers' official examples, on a virtual display, with a throw-away settings folder (your layout and recent list are not touched).
#   nix develop -c scripts/focus-shots.sh <official examples_f2 folder>        needs the debug build (cargo build)
# Coordinates are those of a 1700 x 1000 window with the default layout. After a layout change, run it and look at docs/images/focus/.
set -u
EX="${1:?usage: scripts/focus-shots.sh <examples_f2 folder>}"
HERE="$(cd "$(dirname "$0")/.." && pwd)"; TMP="$(mktemp -d)"; F="$HERE/docs/images/focus"; mkdir -p "$F"
# every overlay off except joints and joint travel (View menu: shapes, wheels, seat eye, hitch, tow points, hoses, grid)
OFF="click 1386 80 wait 1 click 1380 128 click 1380 212 click 1380 240 click 1380 268 click 1380 296 click 1380 324 click 1380 506 wait 1 key Escape wait 1"
SHAPES_ON="click 1369 80 wait 1 click 1380 128 wait 1 key Escape wait 1"
TOOLS="click 281 16 wait 1"
# shot NAME EXAMPLE STEPS...   (EXAMPLE "-" opens nothing; a step "OFF" / "SHAPES_ON" / "TOOLS" expands to the list above)
shot() {
  local name="$1" ex="$2"; shift 2; local steps=() s
  for s in "$@"; do case "$s" in OFF) steps+=($OFF);; SHAPES_ON) steps+=($SHAPES_ON);; TOOLS) steps+=($TOOLS);; *) steps+=("$s");; esac; done
  rm -rf "$TMP/cfg"; mkdir -p "$TMP/cfg"
  local file=(); [ "$ex" != - ] && file=("$EX/$ex")
  DT_SHOT_SIZE=1700x1000 XDG_CONFIG_HOME="$TMP/cfg" "$HERE/scripts/native_click.sh" "$TMP" "${file[@]}" -- wait 10 focus size 1700 1000 wait 3 "${steps[@]}" shot "$name" >/dev/null 2>&1
  [ -f "$TMP/$name.png" ] && echo "$name" || echo "FAILED $name"
}
crop() { magick "$TMP/$1.png" -crop "$2" +repage "$F/$3.png"; }
JOINT="OFF click 1192 80 wait 1 click 713 757 wait 1 click 437 652 wait 1 move 840 330 scroll 6 wait 1"
shot joint wheel_loader $JOINT
shot pose wheel_loader OFF click 1192 80 wait 1 move 840 330 scroll 6 wait 1 click 81 644 wait 1 drag 93 776 150 776 wait 1 drag 95 726 130 726 wait 1 drag 101 826 60 826 wait 2
shot ram wheel_loader OFF click 437 652 wait 1 drag 830 634 830 160 wait 1 move 830 700 down 30 wait 1
shot box flatbed_truck OFF SHAPES_ON click 1192 80 wait 1 click 90 132 wait 1 drag 400 560 330 520 wait 1 move 820 380 scroll 4 wait 1 key e wait 1
shot viewmenu wheel_loader click 1369 80 wait 1
shot tools crawler_dozer TOOLS
shot paint flatbed_truck click 391 652 wait 2
shot drive crawler_dozer click 484 652 wait 2
shot audio crawler_dozer click 345 652 wait 2
shot extras wheel_loader click 596 652 wait 2
shot signals articulated_hauler wait 2
shot modinfo flatbed_truck click 1516 51 wait 1
shot export flatbed_truck click 1575 51 wait 1
shot stats crawler_dozer click 125 644 wait 1
shot w_scripts crawler_dozer TOOLS click 300 47 wait 2
shot w_controls crawler_dozer TOOLS click 300 75 wait 2
shot w_driver flatbed_truck TOOLS click 300 103 wait 2
shot w_console flatbed_truck TOOLS click 300 131 wait 2
shot rig crawler_excavator click 638 652 wait 1 drag 830 634 830 120 wait 1
shot json crawler_excavator click 774 868 wait 1 click 1445 380 wait 2
crop joint 900x390+480+140 joint-handles;      crop joint 295x885+1405+75 joint-properties
crop pose 840x470+560+90 pose-view;            crop pose 258x220+0+632 pose-tab
crop ram 800x245+262+495 ram-overview
crop box 1000x340+262+180 box-size-handles;    crop box 258x590+0+36 outliner
crop viewmenu 228x730+1347+90 view-menu;       crop tools 180x200+250+0 tools-menu
crop paint 1140x300+262+680 paint-tab;         crop drive 600x300+262+680 drive-wiring
crop audio 1140x340+262+640 audio-tab;         crop extras 1140x340+262+640 extras-tab
crop signals 1140x340+262+640 signal-graph
crop modinfo 295x920+1405+40 mod-info;         crop export 295x500+1405+40 export-tab
crop stats 258x345+0+632 stats-tab
crop w_scripts 770x530+8+8 scripts-window;     crop w_controls 912x530+8+8 controls-window
crop w_driver 560x560+300+88 driver-rigging;   crop w_console 725x380+258+140 console
crop rig 1150x560+258+300 rig-drawn-rams;    crop json 820x420+16+50 json-editor
cp "$TMP/joint.png" "$HERE/docs/images/05-joint-properties.png"; cp "$TMP/pose.png" "$HERE/docs/images/12-pose.png"
rm -rf "$TMP"
