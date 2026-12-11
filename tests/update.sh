#!/usr/bin/env bash
# The updater against a mock release server: a newer release with a good checksum installs; a wrong or missing checksum is refused; a current release offers nothing.
# usage: tests/update.sh   (needs node, jq, curl and the release binary)
set -u
HERE="$(cd "$(dirname "$0")/.." && pwd)"; BIN="$HERE/target/release/dt-studio"; T="$(mktemp -d)"; fail=0
ok(){ if [ "$2" = "$3" ]; then echo "PASS $1: $2"; else echo "FAIL $1: got '$2' want '$3'"; fail=1; fi; }
case "$(uname -s)" in MINGW*|MSYS*|CYGWIN*) ASSET=dt-studio-windows-x86_64.exe;; *) ASSET=dt-studio-linux-x86_64;; esac
run() { # run MODE TAG PORT -> prints the new program's hash after trying the whole flow
  local mode=$1 tag=$2 mport=$3 sport=$4
  node "$HERE/tests/mock_release.js" $mport "$tag" "$ASSET" "$mode" > "$T/mock-$mode.log" 2>&1 & local MP=$!
  printf 'the old program' > "$T/target-$mode"
  DT_UPDATE_URL="http://127.0.0.1:$mport/latest" DT_UPDATE_TARGET="$T/target-$mode" "$BIN" --serve --no-browser --port $sport > "$T/srv-$mode.log" 2>&1 & local SP=$!
  sleep 1.5
  local TOK; TOK=$(curl -s localhost:$sport/ | sed -n 's/.*content="\([0-9a-f]*\)".*/\1/p')
  api(){ curl -s -H "X-DT-Token: $TOK" "$@"; }
  api -X POST localhost:$sport/api/update/check -d '{"force":true}' >/dev/null
  for i in $(seq 1 30); do [ "$(api localhost:$sport/api/update | jq -r .checked)" = true ] && break; sleep 0.3; done
  INFO=$(api localhost:$sport/api/update)
  INSTALL=$(api -X POST localhost:$sport/api/update/install -d '{}')
  kill $SP $MP 2>/dev/null
}
run digest v0.2.0 9201 9301
ok "a newer release is offered" "$(echo "$INFO" | jq -r '.release.version')" 0.2.0
ok "with release notes" "$(echo "$INFO" | jq -r '.release.notes' | head -1)" "## What's new"
ok "and a checksum" "$(echo "$INFO" | jq -r '.release.checksum')" true
ok "install reports the version" "$(echo "$INSTALL" | jq -r '.installed')" 0.2.0
ok "the program was replaced" "$(head -c 9 "$T/target-digest")" '#!/bin/sh'
[ -x "$T/target-digest" ] && echo "PASS the new program is executable" || { echo "FAIL not executable"; fail=1; }
ok "no leftover download" "$(ls "$T" | grep -c 'target-digest.new')" 0
run baddigest v0.2.0 9202 9302
ok "a wrong checksum is refused" "$(echo "$INSTALL" | jq -r 'has("error")')" true
ok "and says so" "$(echo "$INSTALL" | jq -r '.error' | grep -c 'checksum does not match')" 1
ok "the old program is untouched" "$(cat "$T/target-baddigest")" "the old program"
run none v0.2.0 9203 9303
ok "no checksum: refused" "$(echo "$INSTALL" | jq -r '.error' | grep -c 'publishes no SHA-256')" 1
ok "and untouched" "$(cat "$T/target-none")" "the old program"
run sums v0.2.0 9204 9304
ok "a SHA256SUMS file is enough" "$(echo "$INSTALL" | jq -r '.installed')" 0.2.0
run digest v0.1.0 9205 9305
ok "the current release offers nothing" "$(echo "$INFO" | jq -r '.release')" null
ok "and is checked" "$(echo "$INFO" | jq -r '.checked')" true
echo "work folder: $T"; exit $fail
