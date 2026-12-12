#!/usr/bin/env bash
# Multi-item mods through the real HTTP API: open a 2-item mod, switch, add a blank item, remove it, save and reopen, export, check.
# usage: tests/multi_item.sh [official hauler folder]   (needs jq and the release binary)
set -u
HERE="$(cd "$(dirname "$0")/.." && pwd)"; BIN="$HERE/target/release/dt-studio"
SRC="${1:?usage: tests/multi_item.sh <a built format 2 mod folder>}"; PORT=7898
T="$(mktemp -d)"; MOD="$T/mod"; mkdir -p "$MOD"; cp -r "$SRC"/. "$MOD"/
cp "$MOD/articulated_hauler.toml" "$MOD/hauler_b.toml"
sed -i '0,/^name = .*/s//name = "Hauler B"/' "$MOD/hauler_b.toml"
printf '\n[[item]]\nid = "hauler_b"\nfile = "hauler_b.toml"\n' >> "$MOD/mod.toml"
"$BIN" --serve --no-browser --port $PORT >"$T/log" 2>&1 & PID=$!; trap 'kill $PID 2>/dev/null' EXIT; sleep 1.5
TOK=$(curl -s localhost:$PORT/ | sed -n 's/.*content="\([0-9a-f]*\)".*/\1/p')
api(){ curl -s -H "X-DT-Token: $TOK" "$@"; }
fail=0; ok(){ if [ "$2" = "$3" ]; then echo "PASS $1: $2"; else echo "FAIL $1: got '$2' want '$3'"; fail=1; fi; }
S=$(api -X POST localhost:$PORT/api/open -d "{\"path\":\"$MOD\"}")
ok "items after open" "$(echo "$S" | jq -c '[.items[].id]')" '["articulated_hauler","hauler_b"]'
ok "active" "$(echo "$S" | jq -r .activeItem)" 0
S=$(api -X POST localhost:$PORT/api/item/switch -d '{"index":1}')
ok "switched to" "$(echo "$S" | jq -r .project.itemId)" hauler_b
ok "scene came along" "$(echo "$S" | jq -r .hasScene)" true
api -X POST localhost:$PORT/api/project -d "$(echo "$S" | jq -c '.project | .mod.name="Shared name"')" >/dev/null
S=$(api -X POST localhost:$PORT/api/item/switch -d '{"index":0}')
ok "mod shared across items" "$(echo "$S" | jq -r .project.mod.name)" "Shared name"
S=$(api -X POST localhost:$PORT/api/item/add -d '{}')
ok "blank item added and active" "$(echo "$S" | jq -c '[(.items|length), .activeItem]')" '[3,2]'
S=$(api -X POST localhost:$PORT/api/item/add -d "{\"path\":\"$MOD\"}")
ok "adding the same mod again keeps ids unique" "$(echo "$S" | jq -c '[.items[].id] | (length == (unique|length))')" true
ok "that added two more" "$(echo "$S" | jq -r '.items|length')" 5
S=$(api -X POST localhost:$PORT/api/item/remove -d '{"index":3}'); S=$(api -X POST localhost:$PORT/api/item/remove -d '{"index":3}'); S=$(api -X POST localhost:$PORT/api/item/remove -d '{"index":2}')
ok "removed back to two" "$(echo "$S" | jq -r '.items|length')" 2
ok "remove refuses the last item" "$(api -X POST localhost:$PORT/api/item/remove -d '{"index":0}' >/dev/null; api -X POST localhost:$PORT/api/item/remove -d '{"index":0}' | jq -r 'has("error")')" true
S=$(api localhost:$PORT/api/state); ok "still one or two items" "$(echo "$S" | jq -r '.items|length')" 1
# restart with two items again for save / export
api -X POST localhost:$PORT/api/open -d "{\"path\":\"$MOD\"}" >/dev/null
api -X POST localhost:$PORT/api/save -d "{\"path\":\"$T/two.dtproj\"}" >/dev/null
ok "dtproj holds both" "$(jq -c '[.items[].itemId]' "$T/two.dtproj")" '["articulated_hauler","hauler_b"]'
S=$(api -X POST localhost:$PORT/api/open -d "{\"path\":\"$T/two.dtproj\"}")
ok "dtproj reopens both" "$(echo "$S" | jq -c '[.items[].id]')" '["articulated_hauler","hauler_b"]'
R=$(api -X POST localhost:$PORT/api/export -d "{\"outdir\":\"$T/out\"}")
ok "export ok" "$(echo "$R" | jq -r .ok)" true; [ "$(echo "$R" | jq -r .ok)" = true ] || echo "$R" | jq -c "{log, errs: [.findings[]?|select(.level==\"error\")|.where+\" \"+.msg][0:6]}"
ok "mod.toml names both" "$(grep -c '^\[\[item\]\]' "$T/out/mod.toml")" 2
ok "both item files written" "$(ls "$T/out"/articulated_hauler.toml "$T/out"/hauler_b.toml 2>/dev/null | wc -l)" 2
"$BIN" check "$T/out" | tail -3
CHK=$("$BIN" check "$T/out" | tail -1); ok "check on the export" "$CHK" OK
echo "work folder: $T"; exit $fail
