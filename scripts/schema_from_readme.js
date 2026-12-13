// Adds to schema.json the keys the developers' README lists for a table but the schema lacks: key name, type, range, default and unit (no descriptive text).
// Re-runnable when a new README drop arrives:  node scripts/schema_from_readme.js <README.md> [table ...]   (default tables: the voice rows)
// It only adds; it never changes a key that is already there. Keys it cannot read as a number, switch, WAV name or choice become free JSON fields.
const fs = require("fs");
const argv = process.argv.slice(2), DRY = argv.includes("--dry"), ALL = argv.includes("--all"), [readme, ...only] = argv.filter((a) => !a.startsWith("--"));
if (!readme) { console.error("usage: node scripts/schema_from_readme.js <README.md> [table ...]"); process.exit(2); }
const tables = ALL ? null : only.length ? only : ["engine_voice", "pump_voice", "track_voice", "klonk", "horn", "bed_voice", "jolt_voice", "drive_voice"];
const md = fs.readFileSync(readme, "utf8").split("\n");
const j = JSON.parse(fs.readFileSync("schema.json", "utf8"));
const SURF = ["asphalt", "dirt", "grass", "gravel", "mud", "snow"];
const clean = (t) => t.replace(/`/g, "").replace(/\s+/g, " ").trim();
let added = 0;
for (const t of tables || Object.keys(j.tables)) {
  const spec = j.tables[t]; if (!spec) { console.log("no table", t); continue; }
  const have = new Set(spec.fields.map((f) => f.key));
  // the README section of this row kind
  let at = md.findIndex((l) => new RegExp("^#{3,4} .*`\\[\\[?" + t + "\\]\\]?`").test(l)); if (at < 0) { console.log("no section", t); continue; }
  const rows = [];
  for (let i = at + 1; i < md.length && !/^#{2,4} /.test(md[i]); i++) if (/^\| `/.test(md[i])) { const c = md[i].split("|").slice(1, -1).map((x) => x.trim()); if (c.length >= 4) rows.push(c); }
  for (const [kcell, rcell, dcell, mcell] of rows) {
    let keys = [...kcell.matchAll(/`([^`]+)`/g)].map((m) => m[1]);
    keys = keys.flatMap((k) => k.includes("<surface>") ? SURF.map((s) => k.replace("<surface>", s)) : [k]);
    const ranges = rcell.replace(/`/g, "").split(/,\s+(?=[-\d]|a |true|"|whole|text)/), defs = clean(dcell).replace(/ each$/, "").split(/,\s+/);
    keys.forEach((key, i) => {
      if (have.has(key) || key.includes("<")) return;
      const r = clean(keys.length > 1 && ranges.length === keys.length ? ranges[i] : ranges.length === 1 || keys.length === 1 ? clean(rcell) : ranges[Math.min(i, ranges.length - 1)] || rcell);
      const dflt = keys.length > 1 && defs.length === keys.length ? defs[i] : defs[0];
      const f = { key };
      const m = /(-?\d+(?:\.\d+)?) to (-?\d+(?:\.\d+)?)(?: ?(m\/s|Hz|dB|kg|m|s|N|kPa|degrees|%))?/.exec(r);
      const listy = /\{|\bone [a-z ]+ an? |\bnumbers?\b(?!.*whole)|\bnames\b(?!.*WAV)|each|list|\[|up to \d|five|three|two /i.test(r) && !/whole number/.test(r);
      if (/^as /.test(r)) { const o = (j.tables.bed_voice.fields || []).find((x) => x.key === key); if (o) { Object.assign(f, JSON.parse(JSON.stringify(o))); f.key = key; } else f.type = "any"; }
      else if (/true or false/.test(r)) f.type = "bool";
      else if (/WAV name/i.test(r) && (keys.length > 1 || !/WAV names/.test(r))) { f.type = "str"; f.max = 64; f.help = "a WAV name"; }
      else if (/"[a-z_]+"( or "[a-z_]+")+/.test(r) && !m) { f.type = "enum"; f.enum = [...r.matchAll(/"([^"]+)"/g)].map((x) => x[1]); }
      else if (m && !listy) {
        f.type = /whole number/.test(r) ? "int" : "num"; f.min = Number(m[1]); f.max = Number(m[2]);
        const span = f.max - f.min; f.step = f.type === "int" ? 1 : span <= 1 ? 0.01 : span <= 20 ? 0.05 : span <= 200 ? 0.5 : 1;
        if (m[3]) f.unit = m[3] === "degrees" ? "°" : m[3];
        const d = Number(dflt); if (dflt !== undefined && /^-?\d+(\.\d+)?$/.test(dflt) && isFinite(d)) f.default = d;
      } else { f.type = "any"; }
      // the README's sentences are not copied into the schema: descriptions are written by hand, in this project's own words
      if (!f.help) delete f.help;
      spec.fields.push(f); have.add(key); added++; if (DRY) console.log("  +", t + "." + key, JSON.stringify({ type: f.type, min: f.min, max: f.max, default: f.default, unit: f.unit }));
    });
  }
}
const addedLog = []; 
if (!DRY) fs.writeFileSync("schema.json", JSON.stringify(j, null, 2));
console.log(DRY ? "would add" : "added", added, "fields");
