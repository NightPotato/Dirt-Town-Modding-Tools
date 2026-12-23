// Adds the staging update of 2026-12-23 (README_format2_running_gear.md, build c0b48cb517ec: the running gear's rows [[wheel]], [[frame]], [[track]]
// and the drivetrain [[motor]], [[gear]], [[diff]], [[clutch]], [[brake]]; the tow eye's wider rules) to schema.json, and gives stable (build
// 8bc760ee0dcf, which has everything before this) its list of what it lacks. Re-runnable: it only sets what it owns.
//   node scripts/add_running_gear_schema.js
const fs = require("fs");
const j = JSON.parse(fs.readFileSync("schema.json", "utf8")), T = j.tables;
const v3 = (key, min, max, step, extra) => ({ key, type: "vec3", min, max, step, ...extra });
const num = (key, min, max, step, extra) => ({ key, type: "num", min, max, step, ...extra });
const sig = (key, min, max, extra) => ({ key, type: "signal", min, max, ...extra });
const like = (table) => ({ key: "like", type: "str", max: 32, help: `an earlier [[${table}]]'s name: copies that row's keys as it read them (its own \`like\` included); this row's own keys win key by key, and name is never copied` });
const shaft = (key, help, extra) => ({ key, type: "str", max: 32, help, ...extra });

// ---- the running gear
T.wheel = {
  title: "Wheels (one ground contact each)",
  array: true, max: 32,
  help: "the game's own wheel or track station: it bears on the ground, packs and shears it, rolls and pushes the body it stands on; a machine stands on [[wheel]] rows or on the older [wheels], [[axle]], [[bogie]], [[track_pair]] rows and drives, never both; a wheel rolls along its mount's z and its strut runs down its mount's y; its name is its shaft in the drivetrain",
  fields: [
    { key: "name", type: "id", req: true, help: "its unit's name, which signals read its outputs by (load, spin, slip, travel, contact), and its shaft's" },
    like("wheel"),
    { key: "on", type: "str", req: true, max: 32, help: "what carries it: a body that neither cuts nor bears and is no posed part, or a [[frame]], standing on the body the frame's chain of parents ends in" },
    v3("at", -20, 20, 0.05, { req: true, unit: "m", help: "a strut's top, the point its travel is measured down from, or a tyre's hub, in the item's frame at rest with every frame at 0" }),
    { key: "strut", type: "any", help: "a sprung strut: { travel = [min, max], freq, damping }: travel 0 to 2 m each (default [0.05, 0.35]), freq 0.1 to 20 Hz (2.0), damping 0 to 5 (0.6); one of strut and tyre" },
    { key: "tyre", type: "any", help: "the hub fixed at `at`, the tyre's own give its spring: { freq, damping, rim_radius }: freq 0.1 to 20 Hz (2.0), damping 0 to 5 (0.6), rim_radius 0.01 to 3 m under radius (0.3); a tyre of 0.3 m radius or less states its rim_radius; one of strut and tyre" },
    num("radius", 0.05, 3, 0.01, { req: true, unit: "m" }),
    num("width", 0.05, 3, 0.01, { req: true, unit: "m" }),
    num("mass", 1, 10000, 10, { default: 200, unit: "kg", help: "how fast it spins up and locks, and its unsprung mass" }),
    num("friction", 0.1, 3, 0.05, { default: 1, help: "the rubber's own grip where no soil is under it" }),
    num("longitudinal_friction", 0.1, 5, 0.05, { default: 1, help: "its share of the grip along its roll; a station's are its track's" }),
    num("lateral_friction", 0.1, 5, 0.05, { default: 1, help: "and across it" }),
    num("keyed", 0, 1, 0.05, { default: 0, help: "how far the tread bites into the ground: 0 a plain tyre, 1 a chained one or a steel shoe" }),
    { key: "wear", type: "int", min: 0, max: 7, default: 2, help: "the mark one pass leaves on the ground: 1 light, 2 the game's pickup, 4 the heaviest of the game's machines; 0 draws no lane" },
    num("tyre_pressure", 10, 2000, 10, { default: 300, unit: "kPa", help: "a softer tyre stands on a longer patch and sinks less" }),
    num("shear_gain", 0.1, 10, 0.1, { default: 5, help: "how much ground a slipping wheel tears up: 1 the construction machines'" }),
    num("slide_shear", 0, 10, 0.1, { default: 0, help: "how much a wheel sliding across its roll ploughs the strip it sweeps" }),
    num("compact_depth", 0.02, 2, 0.02, { default: 0.6, unit: "m", help: "how deep its weight packs the ground under it" }),
    num("rolling_resistance", 0, 0.3, 0.005, { default: 0.03, help: "the drag of its rolling, as a share of the weight it carries" }),
    num("ride_damping", 0, 2, 0.05, { default: 0, help: "how much its bounce is calmed, as a share of critical" }),
    num("flat_length", 0.05, 3, 0.01, { unit: "m", help: "the length of ground it stands on, a track station's share of the belt; left out, a tyre's patch is its load over its tyre_pressure" }),
  ],
};
T.frame = {
  title: "Frames (a turn or a slide that carries wheels)",
  array: true, max: 64,
  help: "a place on a body or on another frame that the wheels on it are mounted to: fixed, turning about an axis or sliding along one; a transform and nothing else (no mass, body or shape); an asked frame goes where its signal says at its rate, a free frame turns as the ground's push on its wheels turns it; one motion a frame; every moving frame takes one of the 32 state slots; needs [[wheel]] rows",
  fields: [
    { key: "name", type: "id", req: true, help: "its unit's name: no body, unit row or other frame has it; outputs angle (a turn, degrees) or travel (a slide, m)" },
    like("frame"),
    { key: "parent", type: "str", req: true, max: 32, help: "what it is fixed to and moves on: a body or an earlier [[frame]]" },
    v3("at", -20, 20, 0.05, { req: true, unit: "m", help: "its origin, the point it turns about or slides from, in the item's frame at rest with every frame at 0" }),
    v3("rot_deg", -360, 360, 1, { unit: "°", help: "its fixed turn on its parent: about x, then y, then z, each about the parent's axes; a camber, a raked strut, a pod turned to its own axis" }),
    { key: "turn", type: "any", help: "it turns: { axis = [x, y, z] (any length but none, in the frame's own axes after rot_deg), min_deg (-180 to 0), max_deg (0 to 180) }, the two not equal; turned about +y a positive angle turns a wheel's front to the left" },
    { key: "slide", type: "any", help: "it slides: { axis, min (-2 to 0 m), max (0 to 2 m) }, the two not equal; not with turn" },
    sig("ask", -1, 1, { help: "where it goes: a positive ask is that share of max_deg or max, a negative one that share of min_deg or min, 0 its rest; required on a moving frame that is not free" }),
    num("rate", 0.01, 3600, 1, { help: "how fast it goes there, at most: 1 to 3600 degrees a second on a turn, 0.01 to 10 m/s on a slide; required with ask (a frame moves its wheels' hubs at most 0.01 m a tick)" }),
    { key: "free", type: "any", help: "on a turn alone, in place of ask and rate: the ground's push on its wheels turns it, the side carrying more rising, as an oscillating axle turns: { rate (0.01 to 10, 1), friction (0 to 1, 0.03) }" },
  ],
};
T.track = {
  title: "Tracks (a belt over a path of wheels)",
  array: true, max: 16,
  help: "a belt over a path of [[wheel]] rows, the stations, all turning at one speed: the game's Bandvagn's tracks, sprung road wheels each bearing on its share of the belt; a raised wheel in the path (a sprocket, an idler) meets rocks and logs but not the soil; its name is its shaft in the drivetrain",
  fields: [
    { key: "name", type: "id", req: true, help: "its unit's name and its shaft's; outputs spin (rad/s), speed (m/s), load (N), contact" },
    like("track"),
    { key: "path", type: "strlist", ref: "wheel", items: 32, req: true, help: "the wheels it runs over, 2 or more in order along it, each on a strut, each in one path at most" },
    num("inertia", 0.1, 10000, 1, { default: 10, unit: "kg m²", help: "the belt's and its wheels' spin inertia, as one" }),
    num("damping", 0, 10, 0.1, { default: 0.5, unit: "1/s", help: "the share of its spin it loses a second to its own drag" }),
    num("longitudinal_friction", 0.1, 5, 0.05, { default: 1.5, help: "the belt's grip along its run" }),
    num("lateral_friction", 0.1, 5, 0.05, { default: 1.2, help: "and across it" }),
  ],
};
T.motor = {
  title: "Motors (the engine's torque on a shaft)",
  array: true, max: 64,
  help: "the engine's torque on a shaft: its revs are that shaft's spin read up from the wheels through the ratios, its torque follows its curve times the throttle while the engine runs; a seat on [[wheel]] rows needs one; its engine has no governor and no revs; outputs rpm and torque",
  fields: [
    { key: "name", type: "id", req: true },
    like("motor"),
    { key: "engine", type: "ref", ref: "engine", req: true },
    shaft("out", "the crank: the shaft it turns", { req: true }),
    sig("throttle", -1, 1, { req: true, help: "the pedal, backward below 0 (a machine reverses with no reverse gear)" }),
    num("torque", 1, 100000, 10, { req: true, unit: "N m", help: "at the curve's peak" }),
    { key: "torque_curve", type: "any", help: "three numbers, 0 to 2: the torque's share at idle, at its peak and at rated_rpm (default [0.8, 1.0, 0.8])" },
    num("torque_peak_at", 0.01, 0.99, 0.01, { default: 0.66, help: "where between idle and rated_rpm the peak stands" }),
    num("inertia", 0, 100, 0.1, { default: 0.6, unit: "kg m²", help: "the flywheel's, felt at the wheels through the ratios squared" }),
  ],
};
T.gear = {
  title: "Gears (a ratio or a gearbox)",
  array: true, max: 64,
  help: "a fixed ratio or a box of them between two shafts: `in` turns `ratio` times for one turn of `out`; with ratios and a select the signal's value rounded picks one (0 neutral), with ratios and no select the box shifts itself; outputs gear and ratio",
  fields: [
    { key: "name", type: "id", req: true },
    like("gear"),
    shaft("in", "the shaft it takes", { req: true }),
    shaft("out", "the shaft it turns", { req: true }),
    num("ratio", -100, 100, 0.1, { help: "one fixed ratio, 0.01 or more either way; one of ratio and ratios; negative turns out the other way" }),
    { key: "ratios", type: "any", help: "the box's ratios, 1 to 9 numbers each as ratio, lowest gear first; a box that shifts itself has every ratio forward" },
    sig("select", 0, 9, { help: "picks a ratio of ratios, 1 the first and 0 neutral; no select: the box shifts itself" }),
    num("shift_up_frac", 0.1, 1, 0.05, { default: 0.85, help: "only on a box that shifts itself: up once the revs pass this share of rated_rpm" }),
    num("shift_down_idle", 0, 5, 0.1, { default: 1.5, help: "only on a box that shifts itself: down once the revs fall under this times idle_rpm" }),
    num("shift_hold_s", 0, 30, 0.5, { default: 3, unit: "s", help: "only on a box that shifts itself: not up again for this long after a shift down under more than half throttle" }),
  ],
};
T.diff = {
  title: "Differentials (an open split of a shaft)",
  array: true, max: 64,
  help: "shares its `in` between two shafts, which may turn at different speeds, half its torque to each: an open differential; limited_slip sends the whole to the slower once one turns that many times faster; lock turns the two as one while it stands",
  fields: [
    { key: "name", type: "id", req: true },
    like("diff"),
    shaft("in", "the shaft it takes", { req: true }),
    { key: "out", type: "strlist", items: 2, req: true, help: "its two shafts, [a, b]" },
    num("ratio", -100, 100, 0.1, { default: 1, help: "the final drive: `in` turns this many times the mean of its two outs; 0.01 or more either way" }),
    num("limited_slip", 1, 10, 0.1, { help: "how many times faster one side turns before the torque goes to the other" }),
    sig("lock", 0, 1, { help: "locked while it stands at 0.5 or over: both sides turn at one speed" }),
  ],
};
T.clutch = {
  title: "Clutches (joins two shafts while engaged)",
  array: true, max: 64,
  help: "joins its two shafts while it is engaged and cuts them while it is open: engaged turns `out` with `in`, one to one; no slip between",
  fields: [
    { key: "name", type: "id", req: true },
    like("clutch"),
    shaft("in", "the shaft it takes", { req: true }),
    shaft("out", "the shaft it turns", { req: true }),
    sig("engage", 0, 1, { req: true, help: "engaged while it stands at 0.5 or over" }),
  ],
};
T.brake = {
  title: "Brakes (hold shafts against turning)",
  array: true, max: 64,
  help: "holds shafts against turning, through the ratios below them to their wheels and tracks: a brake on a wheel or a track holds it alone, one on a shaft above a diff holds both its sides; its ask works with the engine off, and the most any brake asks lights the brake lamps",
  fields: [
    { key: "name", type: "id", req: true },
    like("brake"),
    { key: "on", type: "strlist", items: 64, req: true, help: "1 to 64 shafts: a wheel's or a track's name, or a shaft a row gave a name" },
    num("torque", 0, 1000000, 100, { req: true, unit: "N m", help: "on each shaft at an ask of 1" }),
    sig("ask", 0, 1, { req: true, help: "how much of it is on" }),
    num("unseated", 0, 1, 0.05, { default: 1, help: "how much is on while nobody sits in the seat, in place of ask: 1 a parking brake, 0 one that lets an empty machine roll; on a machine with no seat the ask alone" }),
  ],
};
const tables = ["wheel", "frame", "track", "motor", "gear", "diff", "clutch", "brake"];

// where they stand in the file: after the older running gear's rows; as unit rows, with their outputs
const placeAfter = (list, key, names) => { for (const n of names) { const i = list.indexOf(n); if (i >= 0) list.splice(i, 1); } const k = list.indexOf(key); list.splice(k >= 0 ? k + 1 : list.length, 0, ...names); };
placeAfter(j.order, "road_drive", tables);
placeAfter(j.unitTables, "road_drive", ["wheel", "frame", "track", "motor", "gear", "diff", "clutch", "brake"]);
j.outputs.wheel = ["load", "spin", "slip", "travel", "contact"];
j.outputs.frame = ["angle", "travel"];
j.outputs.track = ["spin", "speed", "load", "contact"];
j.outputs.motor = ["rpm", "torque"];
j.outputs.gear = ["gear", "ratio"];

// ---- the tow eye's yaw reaches 170 degrees; pitch and roll bound each other
{ const f = T.tow_eye.fields; const y = f.find((x) => x.key === "yaw_max_deg"); y.max = 170; y.help = "the eye's turn on the pin each way about the pin, independent of pitch and roll (a semi-trailer turns 120 so the tractor can turn under it)";
  f.find((x) => x.key === "pitch_max_deg").help = "the eye's pitch on the pin each way; with roll_max_deg one elliptical cone"; }
{ const p = T.ram.fields.find((x) => x.key === "pump"); p.help = "the pump's name, \"outlets\" (the carrier's rear outlets work it while the item is coupled: a [tow_eye] item; one such ram with no ask is the carrier's spool's, any number with an ask) or \"hand\" (a hand works it where it stands at its rate times its ask: a screw jack, a hand pump)";
  T.ram.fields.find((x) => x.key === "ask").help = "request that drives the ram, a share of its rate times the seat's Hydraulic speed (an outlets ram's the carrier's; a hand ram: its rate alone); needs a pump, or [hooks] or [s_pins]; on an outlets ram it makes it one of the asked ones, not the spool's"; }

// ---- stable (8bc760ee0dcf) lacks all of it
j.branches.staging.build = "c0b48cb517ec";
j.branches.staging.help = "The newest build: everything the developers' latest README (the running gear drop) describes.";
const st = j.branches.stable;
st.build = "8bc760ee0dcf";
st.help = "The public build. It lacks what the newest README added: the running gear's rows ([[wheel]], [[frame]], [[track]], the drivetrain [[motor]], [[gear]], [[diff]], [[clutch]], [[brake]]), a towed machine on more than one axle line, outlets rams with an ask, a towed item's own controls, and a tow eye's yaw past 89 degrees.";
const add = (arr, x) => { if (!arr.includes(x)) arr.push(x); };
st.missingTables = st.missingTables || []; for (const t of tables) add(st.missingTables, t);
st.missingKeys = st.missingKeys || {};
st.evidence = st.evidence || {}; for (const t of tables) st.evidence[t] = "readme";
fs.writeFileSync("schema.json", JSON.stringify(j, null, 2) + "\n");
console.log("ok", tables.length, "tables");
