#!/usr/bin/env bash
# Regenerates docs/reference/tables.md from the program's own schema (through `dt-studio mcp`'s describe_schema),
# so the table reference cannot drift from schema.json. Usage: scripts/gen-table-reference.sh [path to dt-studio]
set -euo pipefail
cd "$(dirname "$0")/.."
BIN="${1:-target/release/dt-studio}"
OUT=docs/reference/tables.md
call() { printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' "$1" | "$BIN" mcp 2>/dev/null | tail -1; }
unesc() { sed -e 's/^.*"text":"//' -e 's/"}\],"isError".*$//' -e 's/\\n/\n/g' -e 's/\\"/"/g' -e 's/\\\\/\\/g'; }
tables=$(call '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"describe_schema","arguments":{}}}' | unesc | sed 's/:.*//')
{
  echo "# Table reference (generated)"
  echo
  echo "Every table of mod format 2 that the Mod Suite knows, with each key's type, range, default and meaning. **Generated** from \`schema.json\` by \`scripts/gen-table-reference.sh\`: do not edit by hand, change the schema and run the script again. The same text is what an AI agent gets from the \`describe_schema\` tool ([agents and MCP](../agents-and-mcp.md))."
  echo
  echo "Types: \`str\`, \`num\`, \`int\`, \`bool\`, \`id\` (a name of 1 to 32 of \`a-z 0-9 _\`), \`ref\` (the name of a row in another table), \`signal\` (\`unit.output\`), \`any\` (a nested value, see its help). A table marked *a list of rows* is written \`[[table]]\` and may repeat; the others are written \`[table]\`."
  echo
  echo "## Contents"
  echo
  first=1; for t in $tables; do if [ $first = 1 ]; then first=0; else printf " · "; fi; printf "[\`%s\`](#%s)" "$t" "$t"; done; echo
  echo
  for t in $tables; do
    echo "<a id=\"$t\"></a>"
    echo
    call "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"describe_schema\",\"arguments\":{\"table\":\"$t\"}}}" | unesc | awk 'NR==1{print "## " $0; print ""; next} /^  \[/{print ""; sub(/^  /,""); print "**" $0 "**"; print ""; next} /^    ?[a-z_0-9]+ :/{sub(/^ +/,""); print "- `" $1 "` " substr($0, index($0,":")); next} /^  [a-z_0-9]+ :/{sub(/^ +/,""); print "- `" $1 "` " substr($0, index($0,":")); next} {print}'
    echo
  done
} > "$OUT"
echo "wrote $OUT ($(wc -l < "$OUT") lines)"
