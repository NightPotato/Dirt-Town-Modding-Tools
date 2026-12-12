// Checks that this project (its files and its built programs) carries nothing it should not: no run of text copied from a reference document,
// and no path from the author's machine. The reference is never stored here: pass its path.
//   node scripts/audit_clean.js <reference.md> [--words 12] <file or folder> ...
// Text files are compared word for word; a binary is read for the printable strings inside it (the embedded interface and schema included).
// Exits 1 if any run of --words (default 12) consecutive words appears in the reference, or a forbidden path fragment is found.
const fs = require("fs"), path = require("path");
const args = process.argv.slice(2), take = (f, d) => { const i = args.indexOf(f); if (i < 0) return d; const v = args[i + 1]; args.splice(i, 2); return v; };
const K = Number(take("--words", 12)), [ref, ...targets] = args;
if (!ref || !targets.length) { console.error("usage: node scripts/audit_clean.js <reference.md> [--words N] <file or folder> ..."); process.exit(2); }
const norm = (t) => t.toLowerCase().replace(/[`*_|>#\\]/g, " ").replace(/[^a-z0-9.\- ]+/g, " ").split(/\s+/).filter(Boolean);
const rw = norm(fs.readFileSync(ref, "utf8")), shingles = new Set(); for (let i = 0; i + K <= rw.length; i++) shingles.add(rw.slice(i, i + K).join(" "));
// a run counts only if it reads as a sentence: lists of key and table names are facts of the format, not prose
const STOP = new Set("the a an of to in is and on with it its that from by as for or not no at be are this which when while one each any all over under than then also".split(" "));
const prose = (run) => run.split(" ").filter((w) => STOP.has(w)).length >= 3;
// paths that must not reach a shipped program; the source files may name a sibling test folder
const FORBIDDEN_BIN = ["/home/", "\\Users\\", "dirt-town-mods", "Ref/official", "Ref\\official", "vehicle-api-research"];
const FORBIDDEN_SRC = ["/home/", "\\Users\\", "dirt-town-mods", "vehicle-api-research"];
const walk = (p) => fs.statSync(p).isDirectory() ? fs.readdirSync(p).filter((n) => !["node_modules", ".git", "target", "dist", "vendor"].includes(n)).flatMap((n) => walk(path.join(p, n))) : [p];
const files = targets.flatMap(walk), bad = []; let totalRuns = 0;
for (const f of files) {
  const buf = fs.readFileSync(f), isText = !buf.subarray(0, 4096).includes(0), name = f.replace(/^.*\/(?=dist|scripts|src|web|docs)/, "");
  const text = isText ? buf.toString("utf8") : (buf.toString("latin1").match(/[\x20-\x7e]{24,}/g) || []).join("\n");
  const words = norm(text); let runs = 0, first = "";
  for (let i = 0; i + K <= words.length; i++) { const run = words.slice(i, i + K).join(" "); if (shingles.has(run) && prose(run)) { runs++; if (!first) first = run; } }
  const real = (isText ? FORBIDDEN_SRC : FORBIDDEN_BIN).filter((s) => text.includes(s) && !(isText && /audit_clean\.js$/.test(f)));
  if (runs || real.length) bad.push([name, runs, first, real]); totalRuns += runs;
  if (process.env.AUDIT_VERBOSE) console.log(`${runs ? "SHARED" : "clean "} ${isText ? "text  " : "binary"} ${f}`);
}
console.log(`${files.length} files checked against a ${rw.length}-word reference, ${K}-word runs: ${totalRuns} shared`);
for (const [n, r, first, fb] of bad) console.log(`  ${n}: ${r} shared run(s)${first ? ` e.g. “${first}”` : ""}${fb.length ? `; contains ${fb.map((s) => JSON.stringify(s)).join(", ")}` : ""}`);
process.exit(bad.length ? 1 : 0);
