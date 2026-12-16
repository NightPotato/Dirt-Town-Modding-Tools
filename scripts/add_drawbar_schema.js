// Adds the drawbar drop (staging build a6b08be93651) to schema.json: the [drawbar] table, a container's `box` and `gate`, a road drive's `range_box`,
// and the stable profile's list of what stable lacks. Re-runnable: it only sets what it owns.
//   node scripts/add_drawbar_schema.js
const fs = require("fs");
const j = JSON.parse(fs.readFileSync("schema.json", "utf8")), T = j.tables;
const v3 = (key, min, max, step, extra) => ({ key, type: "vec3", min, max, step, ...extra });
const num = (key, min, max, step, extra) => ({ key, type: "num", min, max, step, ...extra });

T.drawbar = {
  title: "Drawbar (a towed trailer)",
  array: false,
  help: "makes the item a towed machine, the other side of a pin hitch: every pin couples it by its eye and a jack stands it; no seat, engine or pump; beside it only name, model, body, joint, ram, container, wheels, axle, bogie and recovery",
  fields: [
    v3("eye", -20, 20, 0.05, { req: true, unit: "m", help: "the drawbar's eye, on the pin when coupled; z over 0" }),
    num("reach", 0.01, 2, 0.01, { default: 0.3, unit: "m", help: "how far the eye may stand off the pin across the ground and still couple" }),
    num("reach_y", 0.01, 2, 0.01, { default: 0.5, unit: "m", help: "and up or down, which the jack's leg is wound to match" }),
    num("draw_rate", 0.01, 5, 0.01, { default: 0.5, unit: "m/s", help: "how fast a coupling draws the eye onto the pin across the ground" }),
    num("yaw_max_deg", 1, 89, 1, { default: 75, help: "the eye's turn on the pin each way, sideways" }),
    num("pitch_max_deg", 1, 89, 1, { default: 30 }),
    num("roll_max_deg", 1, 89, 1, { default: 20 }),
    v3("drawbar_half", 0.005, 5, 0.005, { req: true, unit: "m", help: "half sizes of the drawbar's box" }),
    v3("drawbar_at", -20, 20, 0.05, { req: true, unit: "m", help: "the drawbar's box centre, in the item's frame" }),
    v3("jack_half", 0.005, 5, 0.005, { req: true, unit: "m", help: "half sizes of the jack's foot" }),
    v3("jack_at", -20, 20, 0.05, { req: true, unit: "m", help: "the jack's foot centre with the leg wound up; z over 0" }),
    num("leg_travel", 0.01, 3, 0.01, { req: true, unit: "m", help: "how far the leg winds down" }),
    num("leg_rate", 0.01, 2, 0.01, { req: true, unit: "m/s", help: "how fast it winds" }),
    num("brake_torque", 1, 1000000, 100, { req: true, unit: "N m", help: "the brake on each tyre: its carrier's brake works it while coupled, whole when set down" }),
    { key: "outlets", type: "ref", ref: "ram", help: "the ram the carrier's rear outlets work while coupled (no pump or ask; on a hinge or slider with stops)" },
    { key: "leg_part", type: "ref", ref: "part", help: "the model's part drawn as the jack's inner leg, slid down by the leg; needs [model]" },
  ],
};
if (!j.order.includes("drawbar")) j.order.splice(j.order.indexOf("hitch") + 1, 0, "drawbar");

// container: a plain box in place of a hopper, and a gate that is a body of its own
const C = T.container.fields, set = (arr, f) => { const i = arr.findIndex((x) => x.key === f.key); if (i >= 0) arr[i] = { ...arr[i], ...f }; else arr.push(f); };
for (const k of ["crown", "load_rise"]) { const f = C.find((x) => x.key === k); delete f.req; f.help = (f.help ? f.help + "; " : "") + "required with a hopper"; }
set(C, { key: "box", type: "any", help: "a plain box in place of a hopper: { half_width, floor_y, top_y, front_z, rear_z }, all required, each run at least 0.05 m; the body has no hopper shape and the container no crown or load_rise" });
set(C, { key: "gate", type: "any", help: "a tailgate that is a body of its own on a plain hinge: { joint, latch_deg, open_deg }, 0.1 to 90 degrees each; needs tip; no ram on its hinge; not with a [[tailgate]]" });

// road drive: a range box behind the gears
set(T.road_drive.fields, { key: "range_box", type: "bool", default: false, help: "a range box worked by the item's select: each position is its share of max_speed, and a lower range pulls that much harder" });

// body: tool_coat's default now follows cut; a cutting body's `push`
const tc = T.body.fields.find((f) => f.key === "tool_coat");
tc.help = "the part and what hangs from it wear the tool's dirt, not the machine's; true by default with cut, else false; true beside no cut is an excavator's coupler (only on a body with a part), false beside cut draws the body as the machine is drawn";
const cut = T.body.fields.find((f) => f.key === "cut");
cut.help = "{ sharpness = 0.005..0.3, face = { width, height, thickness, at }, push = true or false }: a soil tool (blade, bucket); push = false is for a container's plates that stand on a heap they tip onto";

// hitch: its outlet and takes now also serve a mod's trailer
const H = T.hitch.fields;
H.find((f) => f.key === "outlet").help = "the rear outlets' spool a coupled tipping trailer's ram, or a [drawbar] item's outlets ram, follows: up raises its bed, down lowers it, while the engine runs";
H.find((f) => f.key === "takes").help = "kinds of the game's trailer the hitch accepts (by default the first three); a mod's [drawbar] trailer goes on every pin whatever this names";

// the builds
const b = j.branches;
b.staging.build = "a6b08be93651";
b.staging.help = "The newest build: everything the developers' latest README (the drawbar drop) describes.";
const st = b.stable;
st.missingTables = [...new Set([...st.missingTables, "drawbar"])];
st.missingKeys.container = ["box", "gate"];
st.missingKeys.road_drive = ["range_box"];
st.evidence.drawbar = st.evidence["container.box"] = st.evidence["container.gate"] = st.evidence["road_drive.range_box"] = "readme";
st.help = "The public build. It lacks what the newest READMEs added: planes, the S70 coupler and its tools, hoses, hinges that turn, the pump's shared power, drawbar trailers, a container's box and gate and the rest.";

fs.writeFileSync("schema.json", JSON.stringify(j, null, 2) + "\n");
console.log("ok");
