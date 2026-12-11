#!/usr/bin/env bash
# End-to-end test through the real HTTP API: open a .blend, auto-setup, export, check the written mod. usage: tests/e2e.sh file.blend [outdir]
set -u
BIN="$(dirname "$0")/../target/release/dt-studio"
BLEND="$1"; OUT="${2:-/tmp/dt-e2e-out}"; PORT=7899
"$BIN" --serve --no-browser --port $PORT >/tmp/dt-e2e.log 2>&1 &
PID=$!; trap 'kill $PID 2>/dev/null' EXIT; sleep 1
TOK=$(curl -s localhost:$PORT/ | sed -n 's/.*content="\([0-9a-f]*\)".*/\1/p')
api(){ curl -s -H "X-DT-Token: $TOK" "$@"; }
echo "--- open"; api -X POST localhost:$PORT/api/open -d "{\"path\":\"$BLEND\"}" > /tmp/dt-open.json
jq -c '{notes, findings: [.findings[]|select(.level=="error")|.msg], parts: [.project.parts[].name], axles: (.project.item.axle|length?), seat: .project.item.seat}' /tmp/dt-open.json
echo "--- export"; api -X POST localhost:$PORT/api/export -d "{\"outdir\":\"$OUT\"}" | jq -c '{ok, log, files}'
echo "--- check"; "$BIN" check "$OUT"
