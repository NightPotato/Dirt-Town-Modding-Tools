// Adds the staging update of 2026-12-19 (README_format2_crusher.md: the tow eye, panels, posed parts, the wheeled crusher) to schema.json:
// [tow_eye] in place of [drawbar]; [[panel]], [[value]], [[belt]], [[intake]], [[shaker]], [[jaw]] and [[loop_voice]]; the new keys of the tables it
// changes; and stable's list of what it lacks. Re-runnable: it only sets what it owns.
//   node scripts/add_crusher_schema.js
const fs = require("fs");
const j = JSON.parse(fs.readFileSync("schema.json", "utf8")), T = j.tables;
const v3 = (key, min, max, step, extra) => ({ key, type: "vec3", min, max, step, ...extra });
const num = (key, min, max, step, extra) => ({ key, type: "num", min, max, step, ...extra });
const field = (t, key) => { const f = T[t].fields.find((x) => x.key === key); if (!f) throw new Error(t + "." + key); return f; };
const put = (fields, f) => { const i = fields.findIndex((x) => x.key === f.key); if (i >= 0) fields[i] = f; else fields.push(f); };
const after = (fields, key, f) => { const i = fields.findIndex((x) => x.key === f.key); if (i >= 0) fields.splice(i, 1); const k = fields.findIndex((x) => x.key === key); fields.splice(k >= 0 ? k + 1 : fields.length, 0, f); };

// ---- the tow eye replaces the drawbar
delete T.drawbar;
T.tow_eye = {
  title: "Tow eye (a towed machine)",
  array: false,
  help: "makes the item a towed machine, the other side of a pin hitch, `like` one of the game's trailers; everything else a trailer has is the item's own rows (a drawbar is a box of the frame's shape, a jack a foot body on a slider moved by a hand ram, a tipping bed a body on a hinge with an outlets ram); not beside a seat or tracks",
  fields: [
    v3("eye", -20, 20, 0.05, { req: true, unit: "m", help: "the eye, on the pin when coupled; z over 0" }),
    num("reach", 0.01, 2, 0.01, { default: 0.3, unit: "m", help: "how far the eye may stand off the pin across the ground and still couple" }),
    num("reach_y", 0.01, 2, 0.01, { default: 0.5, unit: "m", help: "and up or down; a coupling draws it up or down onto the pin at 0.10 m/s" }),
    num("draw_rate", 0.01, 5, 0.01, { default: 0.5, unit: "m/s", help: "how fast a coupling draws the eye onto the pin across the ground" }),
    num("yaw_max_deg", 1, 89, 1, { default: 75, help: "the eye's turn on the pin each way, sideways" }),
    num("pitch_max_deg", 1, 89, 1, { default: 30 }),
    num("roll_max_deg", 1, 89, 1, { default: 20 }),
    { key: "like", type: "enum", enum: ["trailer", "bale_trailer", "forward_station", "wheeled_crusher", "screener"], default: "trailer", help: "the game's trailer whose pins take this one (the wheeled crusher's and the screener's eyes stand for the articulated hauler's and the big loader's higher pins, not the truck's)" },
    { key: "jack", type: "ref", ref: "joint", help: "the slider whose child is the leg the nose stands on when set down: hanging from the root, its axis straight down [0, -1, 0] from 0 wound up to its max, nothing hanging from its child" },
  ],
};
const oi = j.order.indexOf("drawbar");
if (oi >= 0) j.order.splice(oi, 1, "tow_eye"); else if (!j.order.includes("tow_eye")) j.order.push("tow_eye");

// ---- new tables
T.panel = {
  title: "Panels (where a player on foot works controls)",
  array: true, max: 4,
  help: "a place on the machine where a player on foot works some of its controls (a crusher's control box, a pump's switch); a machine with no seat, [hooks] or [s_pins] has every control on a panel; each control is on one panel, at most one axis or hold a panel, 24 toggles on all panels",
  fields: [
    { key: "name", type: "id", req: true },
    { key: "body", type: "ref", ref: "body", help: "the body the panel is on (default the first)" },
    v3("at", -50, 50, 0.05, { req: true, unit: "m", help: "where the panel stands, in the item's frame; the reach is measured from it" }),
    num("reach", 0.3, 5, 0.05, { default: 1.5, unit: "m", help: "how near a player stands to work it, across the ground" }),
    num("reach_up", 0.5, 5, 0.05, { default: 2.5, unit: "m", help: "and up or down: the game crusher's side panel's 2.5, its crank's 2.0" }),
    { key: "controls", type: "strlist", ref: "control", items: 8, req: true, help: "the controls it works: axes, holds, presses or toggles, no select; each on this panel alone" },
    { key: "lead", type: "str", max: 80, help: "a condition (`unit.output` or `not unit.output`): while it stands, Use offers this panel first wherever the player stands" },
  ],
};
T.value = {
  title: "Values (a number the step script sets)",
  array: true, max: 32,
  help: "a number of the machine's own that its step script sets (Value:set) and everything else reads: other rows as a signal, scripts by handle, other players' games as the owner's; each takes one of the 32 state slots; needs a step script",
  fields: [{ key: "name", type: "id", req: true, help: "what scripts name it by, machine.value(name); its output is <name>.value, -1000 to 1000" }],
};
T.belt = {
  title: "Belts (a conveyor)",
  array: true, max: 2,
  help: "a conveyor belt: a loop of segments (the rig file's [loop.<name>]) that runs at the share its step script runs it at, carries what is laid on it and pours it over its head; needs [model] with a rig holding the loop, and a step script",
  fields: [
    { key: "name", type: "id", req: true, help: "what scripts name it by, machine.belt(name)" },
    { key: "body", type: "ref", ref: "body", help: "the body whose frame the loop stands in (default the first)" },
    { key: "loop", type: "str", max: 32, req: true, help: "the [loop.<name>] of the rig file" },
    num("speed", 0.1, 10, 0.1, { req: true, unit: "m/s", help: "its speed at full run; the game crusher's belt 3.0" }),
    num("area", 0.001, 2, 0.001, { req: true, unit: "m2", help: "the cross-section of the load it carries; the game crusher's 0.14" }),
    num("rider_lift", 0, 0.5, 0.01, { default: 0.05, unit: "m", help: "how far over the belt the load is drawn" }),
    { key: "hood", type: "any", req: true, help: "the head chute: { front, foot }, each -5 to 5 m: its front wall `front` m ahead of the head pulley's centre along the belt, `foot` m over it (the game crusher's 0.55 and -0.50)" },
    num("drop", 0, 5, 0.05, { default: 0.3, unit: "m", help: "where what is laid on it lands, this far past the tail pulley" }),
  ],
};
T.intake = {
  title: "Intakes (loose material onto a belt)",
  array: true, max: 4,
  help: "a box on one of the machine's bodies that takes the loose material lying in it and lays it on one of its belts, at the share its step script runs it at (Intake:run); needs a step script",
  fields: [
    { key: "name", type: "id", req: true, help: "what scripts name it by, machine.intake(name)" },
    { key: "body", type: "ref", ref: "body", req: true },
    v3("at", -50, 50, 0.05, { req: true, unit: "m", help: "the box's centre, in the item's frame" }),
    v3("half", 0.01, 20, 0.01, { req: true, unit: "m", help: "the box's half extents along the body's axes" }),
    num("rate", 1, 5000, 1, { req: true, unit: "l/s", help: "the most it takes a second" }),
    { key: "onto", type: "ref", ref: "belt", req: true, help: "the belt it lays what it takes on" },
    { key: "crush", type: "bool", help: "a hard material goes on as its fines, counted toward the crush tasks" },
    num("take_depth", 0.01, 20, 0.01, { unit: "m", help: "how deep a layer at the box's bottom it takes from (default the whole box)" }),
  ],
};
T.shaker = {
  title: "Shakers (a hopper that makes its rocks jump)",
  array: true, max: 4,
  help: "a box that shakes the loose rocks lying in it so they come down to the jaw, at the share its step script runs it at (Shaker:run); needs a step script",
  fields: [
    { key: "name", type: "id", req: true, help: "what scripts name it by, machine.shaker(name)" },
    { key: "body", type: "ref", ref: "body", req: true },
    v3("at", -50, 50, 0.05, { req: true, unit: "m", help: "the box's middle, in the item's frame" }),
    v3("half", 0.05, 20, 0.01, { req: true, unit: "m", help: "the box's half extents along the body's axes" }),
    num("rim", 0, 40, 0.01, { req: true, unit: "m", help: "how high over the box's floor a rock's underside may stand to be kicked" }),
    num("hop_mps", 0, 10, 0.05, { default: 0, unit: "m/s", help: "the kick at a share of 1; none only keeps its rocks awake" }),
    num("hop_s", 0.02, 10, 0.01, { default: 0.35, unit: "s", help: "how often each rock is kicked" }),
    num("hop_spin", 0, 20, 0.05, { default: 0, unit: "rad/s", help: "the most spin a kick adds at a share of 1" }),
    num("hop_in", 0, 2, 0.05, { default: 0, help: "the share of the kick toward the box's middle" }),
    { key: "also", type: "any", help: "1 to 4 more boxes of its region on the same body: { at = [x, y, z], half = [x, y, z] }" },
    { key: "metal", type: "bool", help: "a rock falling onto the machine's bodies in the region is heard landing on a metal bed" },
  ],
};
T.jaw = {
  title: "Jaw (a rock crusher's jaw)",
  array: true, max: 1,
  help: "the game's wheeled crusher's rock jaw: takes rock bodies at its mouth whole, or breaks one too big, and chews it onto a belt; works at the share its step script runs it at (Jaw:run); needs a step script and a belt",
  fields: [
    { key: "name", type: "id", req: true, help: "what scripts name it by, machine.jaw(name)" },
    { key: "body", type: "ref", ref: "body", req: true, help: "the body the mouth rides" },
    { key: "onto", type: "ref", ref: "belt", req: true, help: "the belt it chews onto" },
    v3("at", -50, 50, 0.05, { req: true, unit: "m", help: "the middle of the mouth's opening, in the item's frame" }),
    { key: "half", type: "any", req: true, help: "the opening's half span [across, along], 0.05 to 10 m each" },
    num("reach", 0, 5, 0.01, { req: true, unit: "m", help: "how far past the opening's edge a rock's middle still stands at the mouth (the game's 0.30)" }),
    num("lift", 0, 5, 0.01, { req: true, unit: "m", help: "how far over the opening a rock's underside still stands at the mouth (the game's 0.60)" }),
    num("chamber", 0, 20, 0.01, { default: 0, unit: "m", help: "how far under the opening a rock's middle still stands at the mouth" }),
    { key: "fit", type: "any", req: true, help: "[least, middle]: the largest least and middle extents of a rock taken whole, 0.01 to 20 m each (the game's 1.7 and 2.1)" },
    num("whole_m3", 0.001, 100, 0.001, { req: true, help: "the largest rock taken whole, m3 (the game's 0.8)" }),
    num("break_s", 0.01, 60, 0.01, { req: true, unit: "s", help: "the jaw's work on a rock too big before it breaks it" }),
    num("break_lift", 0, 5, 0.01, { req: true, unit: "m", help: "how low over the opening a rock too big rests before it is broken" }),
    num("break_throw", 0, 1, 0.01, { req: true, help: "the share of a blast's speed the pieces are thrown at" }),
    num("rate_lps", 1, 5000, 1, { req: true, unit: "l/s", help: "the fines it lays on its belt a second" }),
    num("yield", 0.1, 10, 0.1, { req: true, help: "the m3 of fines a m3 of rock gives" }),
    { key: "crush", type: "bool", help: "what it chews counts toward the crush tasks and rock crushed" },
    { key: "draw", type: "any", req: true, help: "what is drawn alone: { fixed_top, fixed_foot, swing_top, swing_foot [y, z each], stroke_s, parts, least_m3, swing (a model part) }" },
  ],
};
T.loop_voice = {
  title: "Loop voices (a recording played round)",
  array: true, max: 4,
  help: "a recording played round as recorded, at its gain times the share the render script plays it at (Voice:play); silent until it is played; plays on every game",
  fields: [
    { key: "name", type: "id", req: true, help: "no other voice row's name; what machine.voice finds it by" },
    { key: "file", type: "str", max: 64, req: true, help: "a WAV beside the item" },
    num("gain", 0, 20, 0.05, { default: 1, help: "its level at a share of 1" }),
  ],
};
// where they stand in the file: the panel after the controls, the value after the engine's tables, the crusher's rows after the container
const placeAfter = (list, key, names) => { for (const n of names) { const i = list.indexOf(n); if (i >= 0) list.splice(i, 1); } const k = list.indexOf(key); list.splice(k >= 0 ? k + 1 : list.length, 0, ...names); };
placeAfter(j.order, "control", ["panel"]);
placeAfter(j.order, "tailgate", ["belt", "intake", "shaker", "jaw", "value"]);
placeAfter(j.order, "ram_voice", ["loop_voice"]);
placeAfter(j.unitTables, "tailgate", ["intake", "shaker", "jaw", "value"]);
j.outputs.value = ["value"];

// ---- new keys on the tables that change
{ const f = T.body.fields; field("body", "mass").req = false; field("body", "mass").help = "required, but none on a posed part";
  after(f, "grip_friction", { key: "gripped", type: "bool", default: true, help: "false: no thumb, rock claw or body with grip_friction grips it (the game crusher's frame, whose hopper rim held a thumb's tine); not on a posed part" });
  const ib = field("body", "inertia_box"); ib.help = (ib.help || "") + (ib.help && ib.help.includes("64") ? "" : "; 1 to 64 boxes"); }
{ const sh = T.body.children.shape; sh.min = 0;
  put(sh.fields, { key: "carries", type: "vec3", min: -10, max: 10, step: 0.05, unit: "m/s", help: "a rock or a log lying on the box is carried at this velocity (the item's frame) at the share the step script sets its body (Body:carry); needs a step script" });
  put(sh.fields, { key: "passes", type: "strlist", options: ["rocks", "grains"], items: 2, help: "what goes through the box, solid to everything else: \"rocks\" every loose rock, \"grains\" the loose dirt, gravel and snow on the working player's game; \"grains\" needs grains = true" });
  put(sh.fields, num("radius", 0, 0.05, 0.005, { unit: "m", help: "how far the physics rounds the box's edges (default 0.05, or half the least half extent where that is less); not on a body that cuts or bears" }));
  put(sh.fields, { key: "walk", type: "bool", help: "the walker stands on the box: a hull of the body's walk surface beside the model's fitted one" }); }
put(T.joint.fields, { key: "posed", type: "bool", help: "on a hinge, slider or gimbal: its child is a posed part of its parent's body (shapes of its carrier moved with its joints, with no physics joint); it stands where its ram's stroke puts it and gives way to nothing" });
{ const e = T.engine.fields; const s = field("engine", "seat"); s.req = false; s.help = "the seat whose taking cranks it; an engine has a seat or a run, never both";
  after(e, "seat", { key: "run", type: "signal", min: 0, max: 1, help: "in place of a seat: the engine cranks when this rises to 0.5 and stops when it falls under, such as a panel switch's `switch.value`" });
  after(e, "run", { key: "revs", type: "signal", min: 0, max: 1, help: "with no drive and no governor: the share of the way from idle_rpm to rated_rpm the running engine's revs settle toward, such as a [[value]]" });
  after(e, "governor", { key: "flood", type: "any", help: "the box the engine draws its air from: { at = [x, y, z], half = [x, y, z] }, each half 0.01 to 10 m; water over it stalls the engine (the game crusher's { at = [0.0, 0.845, 0.75], half = [0.35, 0.075, 0.8] })" });
  field("engine", "power").help = "output power; required on a hydrostatic or wheel drive, none on a road drive"; }
{ const c = T.control.fields;
  put(c, { key: "needs", type: "str", max: 80, help: "only on a control a [[panel]] works: it is worked there only while this condition stands (`unit.output` or `not unit.output`)" });
  put(c, { key: "prompts", type: "any", help: "only on a control a [[panel]] works: 1 to 8 { when, text }, the first whose `when` (a condition, or up to 4 that must all stand) stands says its `text` (1 to 64 bytes; on an axis an array of two, in `ends` order)" }); }
{ const p = field("ram", "pump"); p.extra = ["outlets", "hand"]; p.help = "the pump's name, or \"outlets\" (the carrier's rear outlets work it while the item is coupled: a [tow_eye] item, one such ram, no ask) or \"hand\" (a hand works it where it stands at its rate times its ask: a screw jack, a hand pump)";
  field("ram", "ask").help = "request that drives the ram, a share of its rate times the seat's Hydraulic speed (a hand ram: its rate alone); needs a pump, or [hooks] or [s_pins]; not on an outlets ram"; }
{ const c = T.container.fields; field("container", "body").help = "the body with the hopper shape, or whose frame its own hopper or box stands in";
  field("container", "crown").help = "height the load may heap above the rails before spilling; required with a body's hopper shape, 0 with its own hopper";
  field("container", "load_rise").help = "required with a body's hopper shape, 0 with its own hopper";
  put(c, { key: "hopper", type: "any", help: "its own hopper: { floor_half_width, rail_half_width, floor_y, knee_y, rail_y, front_z, chute_z, lip_z, lip_rise, front_lean_deg }, all required (the body `hopper` shape's figures less thickness); not with box or a body's hopper shape" });
  put(c, { key: "mouth", type: "any", help: "a hole in its floor: { at, half [x, z], draw_lps, into (an [[intake]]) }, all required; the load drains out as loose material (the game crusher's hopper draining into its jaw); not with tip or gate" }); }
put(T.wheels.fields, num("brake_torque", 1, 1000000, 100, { default: 3000, unit: "N m", help: "only beside [tow_eye]: the brake on each tyre, which the carrier's brake works while it is coupled and which is held on whole set down" }));
{ const t = field("hitch", "takes"); t.help = "kinds of the game's trailer the hitch accepts (by default the first three), and of the mods' trailers those whose [tow_eye] `like` it names; it does not decide what Hitch couples"; field("hitch", "outlet").help = "the rear outlets' spool a coupled tipping trailer's ram, or a towed item's `pump = \"outlets\"` ram, works off"; }

// ---- stable lacks all of it
const st = j.branches.stable, add = (arr, x) => { if (!arr.includes(x)) arr.push(x); };
st.missingTables = (st.missingTables || []).filter((t) => t !== "drawbar");
for (const t of ["tow_eye", "panel", "value", "belt", "intake", "shaker", "jaw", "loop_voice"]) add(st.missingTables, t);
const keys = { body: ["gripped"], "body.shape": ["carries", "passes", "radius", "walk"], joint: ["posed"], engine: ["run", "revs", "flood"], control: ["needs", "prompts"], container: ["hopper", "mouth"], wheels: ["brake_torque"] };
for (const [t, ks] of Object.entries(keys)) { st.missingKeys[t] = st.missingKeys[t] || []; for (const k of ks) add(st.missingKeys[t], k); }
delete st.evidence.drawbar;
for (const t of st.missingTables) st.evidence[t] = st.evidence[t] || "readme";
for (const [t, ks] of Object.entries(keys)) for (const k of ks) st.evidence[t + "." + k] = "readme";
st.help = "The public build. It lacks what the newest READMEs added: planes, the S70 coupler and its tools, hoses, hinges that turn, the pump's shared power, drawbar trailers, a container's box and gate, a claw's catch, a tool or attachment with parts on joints, and the tow eye, panels, posed parts, belts, intakes, shakers, the jaw and the rest of the wheeled crusher's rows.";
fs.writeFileSync("schema.json", JSON.stringify(j, null, 2) + "\n");
console.log("ok: tables", Object.keys(T).length);
