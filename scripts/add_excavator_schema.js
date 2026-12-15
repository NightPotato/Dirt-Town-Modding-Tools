// Adds what the developers' excavator drop (README_format2_excavator.md, 2026-12-14) has over the attachments README to schema.json:
// the tables [[plane]], [coupler], [s_pins], [[hose]], [hose_look] and the new or changed keys of existing tables. Idempotent (a key already there is left).
// Run from tools/vehicle-editor:  node scripts/add_excavator_schema.js   then   node scripts/branch_profile.js <excavator README> <attachments README>
const fs = require("fs");
const s = JSON.parse(fs.readFileSync("schema.json", "utf8")), T = s.tables;
const num = (key, min, max, step, extra = {}) => ({ key, type: "num", min, max, step, ...extra });
const add = (t, f, opt = {}) => { const fs_ = T[t].fields; const i = fs_.findIndex((x) => x.key === f.key); if (i < 0) { if (opt.after) { const j = fs_.findIndex((x) => x.key === opt.after); fs_.splice(j + 1, 0, f); } else fs_.push(f); } };
const setf = (t, key, patch) => { const f = T[t].fields.find((x) => x.key === key); if (f) { Object.assign(f, patch); for (const k of Object.keys(patch)) if (patch[k] === null) delete f[k]; } };
// ---- new keys on existing tables
add("body", { key: "meets", type: "strlist", items: 64, help: "bodies written before this one that it collides with; every other pair of the machine's own bodies passes through each other" });
add("body", num("grip_friction", 0, 20, 0.1, { help: "the friction everything this body touches meets it at, as an excavator's thumb tines grip a rock; only as hard as it presses" }));
add("body", { key: "tool_coat", type: "bool", help: "the part and what hangs from it wear the tool's dirt, not the machine's (an excavator's coupler); only on a body with a part, not with cut" });


setf("body", "bears", { type: "any", help: "true, or { edge = 0.005..0.3 m, under_friction = 0..2 }: bears on the ground without cutting it; not with cut or hull" });
add("joint", { key: "turns", type: "bool", help: "a hinge that turns for ever (an excavator's house on its slew ring): no min_deg or max_deg" });
setf("joint", "min_deg", { min: -360, max: 360, req: null, help: "a hinge's stops (at most 350 apart, measured from the pose the file draws, which they need not hold); not on a hinge that turns" });
setf("joint", "max_deg", { min: -360, max: 360, req: null });
setf("joint", "start_deg", { min: -360, max: 360, help: "a hinge's rest angle: within its stops, or -180..180 on a hinge that turns; required where the stops do not hold 0" });
add("pump", { key: "drive", type: "ref", ref: "hydrostatic_drive", help: "the rams work the tracks' pumps: while a lever is held the engine stays off idle and the load raises its revs" });
add("pump", num("relief_load", 0, 10, 0.1, { default: 0, help: "with drive: how much a ram at its relief valve loads the engine" }));
add("pump", num("power", 1, 100000000, 1000, { unit: "W", help: "the power its rams share: past it every sharing ram gets the same smaller share of what its lever asks" }));
add("pump", num("swash_s", 0, 5, 0.05, { default: 0, unit: "s", help: "with power: how long the pump's share takes to follow what the power allows" }));
add("ram", num("brake", 1, 10000000, 1000, { unit: "N m", help: "on a hinge: the swing brake of an excavator's house; held at this torque once stopped" }));
add("ram", { key: "own_flow", type: "bool", help: "a ram on a circuit of its own beside its pump's power (the swing, the thumb); needs a pump that states power" });
add("ram", num("rise_s", 0, 5, 0.01, { default: 0, unit: "s", help: "the spool: how long its lever takes from rest to full and back; needs pump" }));
add("ram", num("grip_hold_deg", 0, 20, 0.1, { default: 0, unit: "°", help: "on a hinge: the grip hold of an excavator's thumb; needs pump; not with brake or a float key" }));
add("track_pair", num("ground_hold", 0, 3, 0.1, { default: 0, help: "how hard each station holds onto the ground as it starts to lift (the game's excavator holds 2)" }));
add("track_pair", { key: "bearing_rows", type: "bool", default: false, help: "whether a standing machine's stations bear in the same solve as its joints" });
add("hydrostatic_drive", { key: "mass", type: "enum", enum: ["body", "machine"], default: "body", help: "what the belts' push is sized to move: the tracked body, or the whole machine as the game's excavator" });
add("hydrostatic_drive", num("auto_idle_s", 0, 10, 0.1, { default: 0, unit: "s", help: "how long the governor holds its revs off idle after the last lever is let go" }));
setf("hydrostatic_drive", "range", { help: "{ share = signal 0.01..1 } (caps the lever stroke) or { speed = signal 0.01..1 } (the travel motors' speed), one of the two" });
add("model", { key: "rot_deg", type: "vec3", min: -360, max: 360, step: 1, unit: "°", help: "the model turned further about the item's axes after axes" });
add("model", { key: "leave_out_named", type: "strlist", items: 64, help: "as leave_out, but each entry is a whole part name" });
add("screen", { key: "page", type: "enum", enum: ["grade", "dig"], default: "grade", help: "the dozer's grade page, or the excavator's dig page" });
add("screen", { key: "marks", type: "strlist", items: 3, help: "the dig page's middle and the ends of its half width and height (three part names); required on the dig page" });
for (const k of ["needle", "from_needle", "half"]) setf("screen", k, { req: null, help: "required on the grade page, refused on the dig page" });
add("klonk", num("slam_soft_gain", 0, 20, 0.1, { default: 1, help: "only with a coupler: a bucket's slam level on soft ground" }));
add("klonk", num("slam_soft_hz", 20, 20000, 10, { default: 20000, unit: "Hz", help: "only with a coupler: the low pass that dulls the slam on soft ground; 20000 is none" }));
add("klonk", { key: "bangs", type: "any", help: "a klonk that rings on another machine's bang without being the pinned bucket's" });
// the grade-hold servo's excavator keys
const sv = T.grade_hold.children.servo;
sv.fields.push(...[
  { key: "keeps", type: "ref", ref: "ram", help: "with a [coupler]: the bucket ram, which keeps the pinned tool's attitude (required there)" },
  { key: "swing", type: "ref", ref: "ram", help: "the swing, slowed as the arm is; the one servo ram that may turn for ever" },
  num("press", 0, 2000000, 1000, { default: 0, unit: "N/m", help: "hold_press: the most the hold presses the tool onto ground it cannot cut, per metre still to go" }),
].filter((f) => !sv.fields.some((x) => x.key === f.key)));
// ---- new tables
const NEW = {
  plane: { title: "Planes", array: true, max: 4, help: "holds a child body in its parent's plane straight from it (an excavator's boom, stick and bucket)", fields: [
    { key: "name", type: "id", req: true },
    { key: "parent", type: "ref", ref: "body", req: true }, { key: "child", type: "ref", ref: "body", req: true },
    { key: "at", type: "vec3", min: -20, max: 20, step: 0.05, req: true, default: [0, 1, 0], unit: "m", help: "a point the plane passes through, a pin on the child" },
    { key: "normal", type: "vec3", min: -1000, max: 1000, step: 0.05, req: true, default: [1, 0, 0], help: "the direction the plane stands square to, either way round; not zero" } ] },
  coupler: { title: "Quick coupler (S70)", array: false, help: "an excavator's S70 quick coupler: pins the game's buckets and every item with [s_pins]; one a machine, needs a seat, not beside [bracket] or [[hitch]]", fields: [
    { key: "body", type: "ref", ref: "body", req: true, help: "the coupler: the child of one hinge, with no shape" },
    { key: "ram", type: "ref", ref: "ram", req: true, help: "the ram that curls the coupler, on its hinge" },
    { key: "lock", type: "signal", req: true, help: "its rise past 0.5 is the lock switch's press" },
    { key: "meets", type: "strlist", items: 2, help: "the bodies a pinned tool meets as steel once it stands clear of each" },
    { key: "start", type: "enum", enum: ["excavator_bucket", "planing_bucket", "rock_bucket"], help: "the tool a site that names none starts the item with pinned" },
    { key: "wedge", type: "ref", ref: "part", help: "the model's part drawn as the lock's wedge" } ] },
  s_pins: { title: "S pins (tool of the S70 standard)", array: false, help: "makes this item a tool for an S70 quick coupler, as [hooks] does for a loader's bracket; beside it only name, one body, model, bucket and recovery points", fields: [
    { key: "pins", type: "any", req: true, help: "two points [x, y, z], each x = 0, 0.678 m apart within 5 mm: the one the coupler's seat end takes, then the one its wedge locks" } ] },
  hose: { title: "Hoses", array: true, max: 64, help: "drawn-only hydraulic hoses between two parts of the model; their lengths together at most 64 m; needs [model]", fields: [
    { key: "from", type: "ref", ref: "part", req: true, help: "the part the first fitting is on" },
    { key: "at", type: "vec3", min: -20, max: 20, step: 0.001, req: true, default: [0, 0, 0], unit: "m", help: "the first fitting's end, in that part's frame" },
    { key: "out", type: "vec3", min: -1000, max: 1000, step: 0.05, req: true, default: [0, 1, 0], help: "the way the hose leaves the first fitting; not zero" },
    { key: "to", type: "ref", ref: "part", req: true, help: "the part the second fitting is on" },
    { key: "to_at", type: "vec3", min: -20, max: 20, step: 0.001, req: true, default: [0, 0, 0], unit: "m" },
    { key: "to_out", type: "vec3", min: -1000, max: 1000, step: 0.05, req: true, default: [0, 1, 0] },
    num("length", 0.05, 4, 0.01, { req: true, default: 1, unit: "m", help: "longer than the fittings stand apart it hangs; shorter, it is drawn stretched" }),
    num("radius", 0, 0.1, 0.001, { default: 0, unit: "m", help: "0, or 0.005 to 0.1; 0 takes [hose_look]'s" }),
    { key: "guard", type: "bool", default: false, help: "wound in a spiral guard" },
    { key: "guard_color", type: "any", help: "[r, g, b], each 0 to 1; only with guard = true" } ] },
  hose_look: { title: "Hose look", array: false, help: "the look every hose shares; needs [model]", fields: [
    num("radius", 0.005, 0.1, 0.001, { default: 0.022, unit: "m" }), num("pitch", 0, 0.5, 0.005, { default: 0.045, unit: "m", help: "one turn of a guard's spiral; 0 draws every hose bare, otherwise 0.02 to 0.5" }),
    num("gap", 0, 0.9, 0.01, { default: 0.25 }), num("handle", 0.05, 1, 0.05, { default: 0.4 }),
    { key: "color", type: "any", help: "[r, g, b], each 0 to 1; near black by default" }, { key: "guard_color", type: "any", help: "[r, g, b]; yellow by default" } ] },
};
for (const [k, v] of Object.entries(NEW)) if (!T[k]) T[k] = v;
const order = s.order; const put = (name, after) => { if (!order.includes(name)) order.splice(order.indexOf(after) + 1, 0, name); };
put("plane", "joint"); put("coupler", "bucket"); put("s_pins", "coupler"); put("hose", "model"); put("hose_look", "hose");
fs.writeFileSync("schema.json", JSON.stringify(s, null, 2));
console.log("schema updated");
