// Dirt Town Mod Suite: UI. Game frame everywhere: x = left, y = up, z = forward, metres.
import * as THREE from "/vendor/three.module.min.js";

// append() would print the word "null" for an empty slot: skip null and false children everywhere
const _append = Element.prototype.append;
Element.prototype.append = function (...kids) { return _append.apply(this, kids.filter((k) => k != null && k !== false)); };
const $ = (s, r = document) => r.querySelector(s);
const el = (tag, props = {}, ...kids) => {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props || {})) {
    if (k === "class") e.className = v; else if (k === "style") e.style.cssText = v;
    else if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (v === true) e.setAttribute(k, ""); else if (v !== false && v != null) e.setAttribute(k, v);
  }
  for (const c of kids.flat()) if (c != null) e.append(c.nodeType ? c : document.createTextNode(c));
  return e;
};
const TOKEN = $('meta[name="dt-token"]').content;
const clone = (x) => JSON.parse(JSON.stringify(x));
const r3 = (x) => Math.round(x * 1000) / 1000;

const TAURI = window.__TAURI__?.core;
async function api(path, body, raw) {
  if (TAURI) {
    try {
      if (raw) return await TAURI.invoke("geom");
      return await TAURI.invoke("api", { path, body: body === undefined ? null : body });
    } catch (e) { throw new Error(typeof e === "string" ? e : e?.message || "request failed"); }
  }
  const r = await fetch("/api/" + path, { method: body === undefined ? "GET" : "POST", headers: { "X-DT-Token": TOKEN }, body: body === undefined ? undefined : JSON.stringify(body) });
  if (raw) return r.arrayBuffer();
  const j = await r.json().catch(() => ({ error: "bad reply" }));
  if (!r.ok || j.error) throw new Error(j.error || "request failed");
  return j;
}
function toast(msg, err) {
  const t = el("div", { class: "toast" + (err ? " err" : "") }, msg);
  $("#toasts").append(t);
  setTimeout(() => t.remove(), err ? 9000 : 4500);
}
async function busy(msg, fn) {
  const b = el("div", { class: "busy" }, msg);
  document.body.append(b);
  try { return await fn(); } finally { b.remove(); }
}

// ---------------------------------------------------------------- state
const S = { schema: null, project: null, path: null, findings: [], mesh: null, blender: null, settings: {}, scene: null, tab: "model", sel: new Set(), selOverlay: null,
            colorMode: "colours", showExcluded: false, showOverlays: true, pick: null, notes: [] };
let saveTimer = null, dirty = false;

function changed(rebuild = true) {
  undoSoon();
  // the model's axes or offset moved: draw its geometry again where they put it
  { const sig = JSON.stringify([item().model?.axes, item().model?.offset]);
    if (S.scene && S.project && S.modelSig !== sig) { S.modelSig = sig; clearTimeout(S.reloadT); S.reloadT = setTimeout(() => loadScene().then(() => { buildOverlays(); applyObjectStyles(); }), 200); } }
  dirty = true; $("#vt-dirty").hidden = false;
  $("#status").textContent = "unsaved changes";
  clearTimeout(saveTimer);
  saveTimer = setTimeout(pushProject, 350);
  if (rebuild) { buildOverlays(); applyObjectStyles(); }
}
async function pushProject() {
  try {
    const r = await api("project", S.project);
    S.findings = r.findings;
    renderTabs();
    if (S.rtab === "check") renderPanel(true);
  } catch (e) { toast(e.message, true); }
}
// ---- undo and redo: a snapshot of the whole project before each burst of edits (edits less than UNDO_GAP ms apart are one step)
S.undo = { past: [], future: [], cur: null, at: 0, timer: 0, busy: false };
const UNDO_GAP = 600;
const undoLimit = () => Math.max(0, Math.min(500, Math.floor(Number(S.settings?.undoSteps ?? 50)) || 0));
function undoReset() { const u = S.undo; clearTimeout(u.timer); u.timer = 0; u.past = []; u.future = []; u.at = 0; u.cur = S.project && undoLimit() ? JSON.stringify(S.project) : null; }
function undoSoon() { const u = S.undo; if (u.busy || u.timer) return; u.timer = setTimeout(undoRecord, 120); }
function undoRecord() {
  const u = S.undo; clearTimeout(u.timer); u.timer = 0; if (u.busy || !S.project) return;
  if (!undoLimit()) { u.cur = null; u.past = []; u.future = []; return; }
  const now = JSON.stringify(S.project);
  if (u.cur === null) { u.cur = now; return; }
  if (now === u.cur) return;
  const t = performance.now();
  if (!u.past.length || t - u.at > UNDO_GAP) { u.past.push(u.cur); if (u.past.length > undoLimit()) u.past.splice(0, u.past.length - undoLimit()); }
  u.cur = now; u.at = t; u.future = [];
}
function undoTrim() { const u = S.undo, lim = undoLimit(); if (!lim) { u.past = []; u.future = []; u.cur = null; return; } if (u.cur === null && S.project) u.cur = JSON.stringify(S.project); if (u.past.length > lim) u.past.splice(0, u.past.length - lim); if (u.future.length > lim) u.future.splice(0, u.future.length - lim); }
function undoStep(dir) { // -1 undoes, +1 redoes
  const u = S.undo; if (!S.project || S.project.source.kind === "none") return false; undoRecord();
  const from = dir < 0 ? u.past : u.future, to = dir < 0 ? u.future : u.past;
  if (!from.length) { toast(undoLimit() ? (dir < 0 ? "Nothing to undo." : "Nothing to redo.") : "Undo is switched off (Settings → Undo steps).", false); return false; }
  to.push(u.cur); if (to.length > undoLimit()) to.splice(0, to.length - undoLimit());
  u.cur = from.pop(); u.at = 0; u.busy = true;
  try {
    S.project = JSON.parse(u.cur);
    if (S.osel && !item()[S.osel.table]?.[S.osel.index]) S.osel = null;
    if (S.selOverlay && !item()[S.selOverlay.table]?.[S.selOverlay.index]) S.selOverlay = null;
    changed(); renderTabs(); renderPanel(true); renderOutliner(); renderChecks(); refreshFloats();
    toast(dir < 0 ? `Undone (${u.past.length} more)` : `Redone (${u.future.length} more)`);
  } finally { u.busy = false; }
  return true;
}
function editMenu(anchor) {
  const u = S.undo, on = !!S.project && S.project.source.kind !== "none"; undoRecord();
  menu(anchor, [
    { label: "Undo", hint: "Ctrl+Z", disabled: !on || !u.past.length, run: () => undoStep(-1) },
    { label: "Redo", hint: "Ctrl+Shift+Z", disabled: !on || !u.future.length, run: () => undoStep(1) },
    "-", { head: !undoLimit() ? "Undo is off (Settings)" : `${u.past.length} step${u.past.length === 1 ? "" : "s"} back, ${u.future.length} forward · keeps ${undoLimit()}` },
  ]);
}
function applyState(st) {
  S.docs = st.docs || []; S.doc = st.doc || 0;
  S.items = st.items || []; S.activeItem = st.activeItem || 0; S.rig = st.rig || null; S.project = st.project; S.path = st.path; S.findings = st.findings; S.mesh = st.mesh; S.blender = st.blender; S.official = st.official || {}; S.settings = st.settings;
  $("#status").textContent = S.path ? S.path.split(/[\\/]/).pop() : "not saved";
  if (!S.undo.cur || JSON.stringify(S.project) !== S.undo.cur) undoReset(); // a project that came from the server starts a fresh history (a settings reply with the same project keeps it)
}
const item = () => S.project.item;
const tbl = (name) => item()[name];
const bodies = () => (item().body || []);
const joints = () => (item().joint || []);
const partNames = () => (S.project.parts || []).map((p) => p.name);

// ---------------------------------------------------------------- 3D viewer
const view = $("#view");
const renderer = new THREE.WebGLRenderer({ antialias: true, preserveDrawingBuffer: location.search.includes("shot") });
renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
renderer.setClearColor(0x121318);
view.prepend(renderer.domElement);
const scene3 = new THREE.Scene();
const camera = new THREE.PerspectiveCamera(45, 1, 0.05, 2000);
scene3.add(new THREE.HemisphereLight(0xffffff, 0x445066, 1.1));
const sun = new THREE.DirectionalLight(0xffffff, 1.6); sun.position.set(-6, 12, -8); scene3.add(sun);
const grid = new THREE.GridHelper(60, 60, 0x3b3f4b, 0x23252d); scene3.add(grid);
// the game's x (left), y (up) and z (forward) are drawn in Blender's colours: X red, the front axis green (Blender's Y), up blue (Blender's Z)
const AXIS_COLORS = [0xff5555, 0x5599ff, 0x55dd66];
const axes = new THREE.Group(); scene3.add(axes);
for (const [c, d] of [[AXIS_COLORS[0], [1, 0, 0]], [AXIS_COLORS[1], [0, 1, 0]], [AXIS_COLORS[2], [0, 0, 1]]]) {
  axes.add(new THREE.ArrowHelper(new THREE.Vector3(...d), new THREE.Vector3(0, 0.01, 0), 1.5, c, 0.3, 0.15));
}
const modelGroup = new THREE.Group(); scene3.add(modelGroup);
const overlayGroup = new THREE.Group(); scene3.add(overlayGroup);
const gizmo = new THREE.Group(); scene3.add(gizmo);

const instanced = new Set(); // (kept for the style pass; format 2 has no wheel instancing)
const orbit = { target: new THREE.Vector3(0, 1.5, 0), dist: 14, yaw: Math.PI * 0.85, pitch: 0.35 };
function placeCamera() {
  const cp = Math.cos(orbit.pitch);
  camera.position.set(orbit.target.x + orbit.dist * cp * Math.sin(orbit.yaw), orbit.target.y + orbit.dist * Math.sin(orbit.pitch), orbit.target.z + orbit.dist * cp * Math.cos(orbit.yaw));
  camera.lookAt(orbit.target);
}
function resize() {
  const w = view.clientWidth, h = view.clientHeight;
  if (w < 2 || h < 2) return;
  renderer.setSize(w, h, false); camera.aspect = w / h; camera.updateProjectionMatrix();
  redraw();
}
new ResizeObserver(resize).observe(view);
let needsRender = true;
function loop() {
  if (!needsRender) return;
  needsRender = false;
  placeCamera();
  const s = orbit.dist * 0.12;
  gizmo.children.forEach((g) => g.scale.setScalar(s));
  renderer.render(scene3, camera);
}
const redraw = () => { needsRender = true; requestAnimationFrame(loop); setTimeout(loop, 120); };
redraw();

const objMeshes = new Map(); // blender/part object name -> THREE.Mesh
let sceneBounds = new THREE.Box3();
const PALETTE = [0xe6a23c, 0x5aa7ff, 0x6fcf8f, 0xc678dd, 0xff6b6b, 0x56d4dd, 0xd0d05a, 0xff8fb1];
function partColor(name) {
  const i = Math.max(0, partNames().indexOf(name));
  return PALETTE[i % PALETTE.length];
}
function fwdVec(f) { return { POS_Y: [0, 1], NEG_X: [-1, 0], POS_X: [1, 0] }[f] || [0, -1]; }
function toGame(x, y, z, f, k, sh) {
  const [fx, fy] = fwdVec(f), lx = -fy, ly = fx;
  return [(x * lx + y * ly) * k + sh[0], z * k + sh[1], (x * fx + y * fy) * k + sh[2]];
}

// [model] axes and offset: where the model's own x, y and z point in the item's frame, and where its origin stands there
const AXIS_VEC = { left: [1, 0, 0], right: [-1, 0, 0], up: [0, 1, 0], down: [0, -1, 0], forward: [0, 0, 1], back: [0, 0, -1] };
function modelXform() {
  const m = (S.project && item().model) || {};
  const ax = Array.isArray(m.axes) && m.axes.length === 3 && m.axes.every((a) => AXIS_VEC[a]) ? m.axes.map((a) => AXIS_VEC[a]) : [AXIS_VEC.left, AXIS_VEC.up, AXIS_VEC.forward];
  const off = Array.isArray(m.offset) && m.offset.length === 3 ? m.offset.map(Number) : [0, 0, 0];
  const ident = ax[0].join() === "1,0,0" && ax[1].join() === "0,1,0" && ax[2].join() === "0,0,1" && off.every((v) => !v);
  return ident ? null : { ax, off };
}
async function loadScene() {
  const [sc, buf] = await Promise.all([api("scene"), api("geom", undefined, true)]);
  S.scene = sc;
  // the vertices are drawn through [model] axes/offset below; the pins, bounding boxes and rotations the pose and rig code read must stand in that same item frame
  { const T = modelXform();
    if (T) {
      const lin = (p) => [0, 1, 2].map((c) => p[0] * T.ax[0][c] + p[1] * T.ax[1][c] + p[2] * T.ax[2][c]), tp = (p) => lin(p).map((v, c) => v + T.off[c]);
      for (const o of sc.objects) {
        if (Array.isArray(o.origin)) o.origin = tp(o.origin);
        if (Array.isArray(o.bbox) && o.bbox.flat().every((v) => Math.abs(v) < 1e8)) {
          const cs = [0, 1, 2, 3, 4, 5, 6, 7].map((k) => tp([o.bbox[k & 1][0], o.bbox[(k >> 1) & 1][1], o.bbox[(k >> 2) & 1][2]]));
          o.bbox = [[0, 1, 2].map((c) => Math.min(...cs.map((q) => q[c]))), [0, 1, 2].map((c) => Math.max(...cs.map((q) => q[c])))];
        }
        if (Array.isArray(o.rot) && o.rot.length === 9) { const R = o.rot, A = [0, 1, 2].map((r) => [0, 1, 2].map((c) => T.ax[c][r])); o.rot = [0, 1, 2].flatMap((r) => [0, 1, 2].map((c) => A[r][0] * R[c] + A[r][1] * R[3 + c] + A[r][2] * R[6 + c])); }
      }
    } }
  modelGroup.clear(); objMeshes.clear();
  S.modelSig = JSON.stringify([item().model?.axes, item().model?.offset]);
  const src = S.project.source;
  const mats = (sc.materials || []).map((m) => {
    const c = new THREE.Color(); c.setRGB(m.color[0], m.color[1], m.color[2], THREE.SRGBColorSpace);
    return new THREE.MeshStandardMaterial({ color: c, roughness: 0.75, metalness: 0.05, side: THREE.DoubleSide });
  });
  const grey = new THREE.MeshStandardMaterial({ color: 0x888888, roughness: 0.8, side: THREE.DoubleSide });
  sceneBounds = new THREE.Box3();
  for (const o of sc.objects) {
    const nv = o.v[1], pos = new Float32Array(buf, o.v[0], nv * 3);
    let g;
    if (sc.frame === "blender") {
      g = new Float32Array(nv * 3);
      const sh = src.shift || [0, 0, 0];
      for (let i = 0; i < nv; i++) { const r = toGame(pos[3 * i], pos[3 * i + 1], pos[3 * i + 2], src.forward, src.scale || 1, sh); g[3 * i] = r[0]; g[3 * i + 1] = r[1]; g[3 * i + 2] = r[2]; }
    } else g = pos.slice();
    const T = modelXform();
    if (T) for (let i = 0; i < nv; i++) { const x = g[3 * i], y = g[3 * i + 1], z = g[3 * i + 2]; for (let c = 0; c < 3; c++) g[3 * i + c] = x * T.ax[0][c] + y * T.ax[1][c] + z * T.ax[2][c] + T.off[c]; }
    const geo = new THREE.BufferGeometry();
    geo.setAttribute("position", new THREE.BufferAttribute(g, 3));
    geo.setIndex(new THREE.BufferAttribute(new Uint32Array(buf.slice(o.i[0], o.i[0] + o.i[1] * 4)), 1));
    for (const gr of o.groups) geo.addGroup(gr[0], gr[1], gr[2] < 0 ? mats.length : gr[2]);
    geo.computeVertexNormals(); geo.computeBoundingBox();
    const m = new THREE.Mesh(geo, [...mats.map((x) => x.clone()), grey.clone()]);
    m.userData = { name: o.name, hidden: !!o.hidden };
    m.matrixAutoUpdate = false;
    modelGroup.add(m); objMeshes.set(o.name, m);
    if (!o.hidden) sceneBounds.union(geo.boundingBox);
  }
  applyObjectStyles();
  buildOverlays();
  redraw();
}

// what part an object belongs to, and whether it is left out
function assignOf(name) {
  const a = (S.project.assign || {})[name];
  if (S.project.source.kind === "mesh") return { part: name, exclude: false };
  return a || { part: null, exclude: true };
}
function applyObjectStyles() {
  for (const [name, m] of objMeshes) {
    const a = assignOf(name);
    const out = a.exclude || !a.part;
    m.visible = (S.showExcluded || !out) && !instanced.has(name) && !S.hid.has(name);
    const selected = S.sel.has(name);
    const mats = m.material;
    const matInfo = S.scene.materials;
    mats.forEach((mt, i) => {
      const info = matInfo[i];
      const base = new THREE.Color();
      if (S.colorMode === "part") base.setHex(a.part ? partColor(a.part) : 0x666666);
      else if (info) { const c = S.colorMode === "original" ? info.color : effColor(info); base.setRGB(c[0], c[1], c[2], THREE.SRGBColorSpace); }
      else base.setHex(0x888888);
      mt.color.copy(base);
      mt.transparent = out; mt.opacity = out ? 0.18 : 1; mt.depthWrite = !out;
      mt.emissive.setHex(selected ? 0x7a4a00 : 0x000000);
    });
  }
  renderSelBar();
  redraw();
}
function frameAll() {
  const b = sceneBounds.isEmpty() ? new THREE.Box3(new THREE.Vector3(-3, 0, -5), new THREE.Vector3(3, 3, 5)) : sceneBounds;
  const c = b.getCenter(new THREE.Vector3()), s = b.getSize(new THREE.Vector3());
  orbit.target.copy(c); orbit.dist = Math.max(3, s.length() * 0.9); redraw();
}
function frameBox(b) {
  if (!b || b.isEmpty()) return;
  const c = b.getCenter(new THREE.Vector3()), s = b.getSize(new THREE.Vector3());
  orbit.target.copy(c); orbit.dist = Math.max(1.5, s.length() * 1.3); redraw();
}
function selectionBox() {
  const b = new THREE.Box3();
  for (const n of S.sel) { const m = objMeshes.get(n); if (m) b.union(m.geometry.boundingBox); }
  return b;
}

// ---------------------------------------------------------------- overlays (collision boxes, axles, seat ...)
const olPick = []; // pickable overlay meshes
const matLine = (c) => new THREE.LineBasicMaterial({ color: c, depthTest: false, transparent: true, opacity: 0.95 });
const BODY_COLORS = [0x6fcf8f, 0x5aa7ff, 0xf2a33a, 0xc678dd, 0xff6b6b, 0x56d4dd, 0xd0d05a, 0xff8fb1, 0xaaaaaa, 0x88ddaa, 0xddaa88];
function isSel(table, index, sub, si) { const s = S.selOverlay; return !!s && s.table === table && s.index === index && (sub === undefined || (s.sub === sub && s.si === si)); }
function mkBox(at, half, color, ud, selected, rot) {
  const geo = new THREE.BoxGeometry(half[0] * 2, half[1] * 2, half[2] * 2);
  const m = new THREE.Mesh(geo, new THREE.MeshBasicMaterial({ color, transparent: true, opacity: selected ? 0.28 : 0.1, depthWrite: false }));
  m.position.set(...at);
  if (Array.isArray(rot) && rot.length === 3) m.rotation.set(...rot.map((d) => d * Math.PI / 180));
  m.add(new THREE.LineSegments(new THREE.EdgesGeometry(geo), matLine(selected ? 0xffffff : color)));
  m.userData = ud; olPick.push(m);
  return m;
}
function mkSphere(at, color, r, ud, selected) {
  const m = new THREE.Mesh(new THREE.SphereGeometry(r, 16, 12), new THREE.MeshBasicMaterial({ color: selected ? 0xffffff : color, depthTest: false, transparent: true, opacity: 0.95 }));
  m.position.set(...at); m.userData = ud; m.renderOrder = 5; olPick.push(m);
  return m;
}
function mkCyl(at, rad, width, color, ud, selected) {
  const g = new THREE.CylinderGeometry(rad, rad, width, 28, 1, true); g.rotateZ(Math.PI / 2);
  const m = new THREE.Mesh(g, new THREE.MeshBasicMaterial({ color, transparent: true, opacity: selected ? 0.35 : 0.14, side: THREE.DoubleSide, depthWrite: false }));
  m.add(new THREE.LineSegments(new THREE.EdgesGeometry(g, 30), matLine(selected ? 0xffffff : color)));
  m.position.set(...at); m.userData = ud; olPick.push(m);
  return m;
}
// ---- pose preview: bodies moved by their joints, so a point on a moving part is placed on the part and checked as it swings
S.pose = {};
const isPosed = () => Object.values(S.pose).some((v) => Math.abs(v) > 1e-9);
function rotAbout(axis, deg, at) {
  const a = new THREE.Vector3(...axis).normalize(), p = new THREE.Vector3(...at);
  return new THREE.Matrix4().makeTranslation(p.x, p.y, p.z).multiply(new THREE.Matrix4().makeRotationAxis(a, (deg * Math.PI) / 180)).multiply(new THREE.Matrix4().makeTranslation(-p.x, -p.y, -p.z));
}
// every body's pose in the item's frame: a child stands where its parent stands, moved by the joint (a positive angle is right-handed about the axis)
function computePose() {
  const mats = new Map(), it = item(), bs = it.body || [];
  if (!bs.length) return mats;
  mats.set(bs[0].name, new THREE.Matrix4());
  for (const j of it.joint || []) {
    const pm = mats.get(j.parent); if (!pm) continue;
    let M = new THREE.Matrix4();
    if (j.kind === "hinge" && j.axis && j.at) M = rotAbout(j.axis, S.pose[j.name] || 0, j.at);
    else if (j.kind === "slider" && j.axis) { const a = new THREE.Vector3(...j.axis).normalize().multiplyScalar(S.pose[j.name] || 0); M = new THREE.Matrix4().makeTranslation(a.x, a.y, a.z); }
    else if ((j.kind === "gimbal" || j.kind === "articulation") && j.at) for (const ax of j.axes || []) { const ang = ax.set ? (ax.reads ? S.pose[ax.reads] || 0 : 0) : S.pose[`${j.name}.${ax.name}`] || 0; if (ang) M = M.multiply(rotAbout(ax.axis, ang, j.at)); }
    mats.set(j.child, pm.clone().multiply(M));
  }
  return mats;
}
const bodyMat = (name) => S.poseMats?.get(name) || new THREE.Matrix4();
// which body a rig file poses each part on: a numbered frame is a body's frame (or a tailgate's, which rides its container's body); a road wheel is the hub of an axle
function rigBindings() {
  const map = new Map(), rig = S.rig, it = item(), frames = it.model?.frames;
  if (!rig || !Array.isArray(frames)) return map;
  const frameBody = (k) => {
    const f = frames[k]; if (!f) return null;
    if (f.body) return f.body;
    if (f.tailgate) { const g = (it.tailgate || []).find((t) => t.name === f.tailgate); return (it.container || []).find((c) => c.name === g?.container)?.body || null; }
    return null;
  };
  const set = (part, body) => { if (part && body) map.set(part, body); };
  for (const t of ["posed", "rigid_axle", "beam", "chain"]) for (const r of rig[t] || []) set(r.part, frameBody(r.frame));
  const hubs = hubList().map((h) => h.body);
  for (const r of rig.road_wheel || []) set(r.part, hubs[r.wheel]);
  for (const r of rig.cylinder || []) { set(r.barrel, bindOf(r.base).body); set(r.shaft, bindOf(r.end).body); }
  return map;
}
// work out which body a model object rides, and the reason: a manual choice, the rig file, a body or gimbal axis naming it, an ancestor part, else the first body
function bindOf(name) {
  const it = item(), bs = it.body || [];
  if (!bs.length) return { body: null, src: "none" };
  const blend = S.project.source.kind === "blend";
  const start = blend ? assignOf(name).part : name;
  const parentOf = (p) => (blend ? S.project.parts.find((x) => x.name === p)?.parent : S.scene.objects.find((o) => o.name === p)?.parent);
  let part = start;
  for (let g = 0; part && g < 100; g++) {
    const via = part === start ? "" : ` (through ${part})`;
    const man = S.project.bind?.[part]; if (man && bs.some((b) => b.name === man)) return { body: man, src: "manual" + via };
    const rb = S.rigMap?.get(part); if (rb) return { body: rb, src: "rig file" + via };
    const b = bs.find((x) => x.part === part); if (b) return { body: b.name, src: `the body's part` + via };
    for (const j of it.joint || []) for (const a of j.axes || []) if (a.part === part) return { body: j.child, src: "a gimbal axis's part" + via };
    part = parentOf(part);
  }
  return { body: bs[0].name, src: "default (first body)" };
}
const objBody = (name) => bindOf(name).body;

function restPoint(p, objName) {
  const b = objBody(objName); if (!b) return new THREE.Vector3(...p);
  return new THREE.Vector3(...p).applyMatrix4(bodyMat(b).clone().invert());
}
// a rig [[cylinder]] row: the barrel sits at the base part and points at the end part, the shaft sits at the end part and points back, and
// stretched to span the rest. The parts are modelled off to one side, so each is carried from its own origin to the pin by a turn from the way it points
// (from its origin toward its box's middle) to the way it must aim, and the shaft is scaled along its length.
// a link between two bodies (a rig cylinder whose base rides an intermediate part of one body and whose end rides another body) holds its rest length: the
// intermediate part (a rocker) turns about the hinge of the body the link ends on until the link's pins are that far apart again. This is what such a mod's
// own render script does each frame; the preview does it by geometry (the branch nearest the rest pose).
function computeRockers() {
  const out = new Map(), rows = S.rig?.cylinder;
  if (!Array.isArray(rows) || !S.scene || !isPosed()) return out;
  const it = item(), objs = S.scene.objects, byName = (n) => objs.find((o) => o.name === n);
  const bodyOfPart = (b) => (it.body || []).find((x) => x.name === b)?.part;
  for (const r of rows) {
    const P = byName(r.base), Q = byName(r.end); if (!P?.origin || !Q?.origin) continue;
    const bp = bindOf(r.base).body, bq = bindOf(r.end).body;
    if (!bp || !bq || bp === bq) continue;
    // the intermediate part: an ancestor of the base that is not the body's own part
    let a = P.parent, A = null;
    while (a) { if (a === bodyOfPart(bp)) break; const o = byName(a); if (!o) break; if (bindOf(a).body === bp) { A = o; break; } a = o.parent; }
    if (!A || out.has(A.name)) continue;
    const j = (it.joint || []).find((x) => x.child === bq && x.kind === "hinge" && x.axis); if (!j) continue;
    const axis = new THREE.Vector3(...j.axis).normalize();
    const Mp = bodyMat(bp), c = new THREE.Vector3(...A.origin), P0 = new THREE.Vector3(...P.origin);
    const Qw = new THREE.Vector3(...Q.origin).applyMatrix4(bodyMat(bq));
    const L0 = P0.distanceTo(new THREE.Vector3(...Q.origin));
    // work in the first body's frame, where the rocker's hinge is fixed
    const Qb = Qw.clone().applyMatrix4(Mp.clone().invert());
    const f = (deg) => P0.clone().sub(c).applyAxisAngle(axis, (deg * Math.PI) / 180).add(c).distanceTo(Qb) - L0;
    // the link closes in two ways (the rocker's mirror image); take the one the model rests on, as the mod's own script does with its SIDE:
    // the branch where the link's length crosses L0 the same way it does at rest. Roots over the whole turn, then the one nearest 0.
    const f0 = (deg) => P0.clone().sub(c).applyAxisAngle(axis, (deg * Math.PI) / 180).add(c).distanceTo(new THREE.Vector3(...Q.origin)) - L0;
    const dir0 = Math.sign(f0(0.25) - f0(-0.25)) || 1;
    let best = null, near = null;
    for (let x = -180; x < 180; x += 0.25) {
      const a = f(x), b = f(x + 0.25);
      if (near === null || Math.abs(a) < near.v) near = { x, v: Math.abs(a) };
      if (a === 0 || a * b < 0) {
        if ((Math.sign(b - a) || dir0) !== dir0) continue;
        let lo = x, hi = x + 0.25; for (let k = 0; k < 40; k++) { const m = (lo + hi) / 2; if (f(lo) * f(m) <= 0) hi = m; else lo = m; }
        const r = (lo + hi) / 2; if (best === null || Math.abs(r) < Math.abs(best)) best = r;
      }
    }
    if (best === null && near) best = near.x; // out of reach: hold the closest angle, as the script does
    if (best === null) continue;
    const M = Mp.clone().multiply(rotAbout([axis.x, axis.y, axis.z], best, [c.x, c.y, c.z]));
    const under = (o) => { for (let p = o.name, g = 0; p && g < 64; g++) { if (p === A.name) return true; p = byName(p)?.parent; } return false; };
    for (const o of objs) if (under(o)) out.set(o.name, M);
  }
  return out;
}
const objMat = (name) => (isPosed() ? S.rockerMats?.get(name) || bodyMat(objBody(name)) : new THREE.Matrix4());
function cylinderMats() {
  const out = new Map(), rows = S.rig?.cylinder;
  if (!Array.isArray(rows) || !S.scene) return out;
  const obj = (n) => S.scene.objects.find((o) => o.name === n);
  const pin = (n) => { const o = obj(n); if (!o?.origin) return null; return new THREE.Vector3(...o.origin).applyMatrix4(objMat(n)); };
  const aim = (o) => {
    const org = new THREE.Vector3(...o.origin);
    if (o.rot && o.lbox) {
      // the game aims a part along its own +z: that axis turned by the part's rotation, and the part's length is its extent along it
      const R = o.rot, a = new THREE.Vector3(R[2], R[5], R[8]).normalize(), lz = o.lbox[1][2] - o.lbox[0][2];
      return { a, len: Number.isFinite(lz) && lz > 0 ? lz : 0, org };
    }
    const lo = new THREE.Vector3(...o.bbox[0]), hi = new THREE.Vector3(...o.bbox[1]);
    const sz = hi.clone().sub(lo), c = lo.clone().add(hi).multiplyScalar(0.5).sub(org);
    let a = c.clone();
    if (a.length() < 0.2 * Math.max(sz.x, sz.y, sz.z, 1e-6)) { a = new THREE.Vector3(); const k = sz.x >= sz.y && sz.x >= sz.z ? "x" : sz.y >= sz.z ? "y" : "z"; a[k] = 1; }
    a.normalize();
    return { a, len: Math.abs(a.x) * sz.x + Math.abs(a.y) * sz.y + Math.abs(a.z) * sz.z, org };
  };
  for (const r of rows) {
    const B = pin(r.base), E = pin(r.end), bo = obj(r.barrel), so = obj(r.shaft);
    const has = (o) => o?.bbox && o.bbox[0][0] < 1e8; // a part with nothing drawn (a link that is only a barrel) has an empty box
    if (!B || !E || (!has(bo) && !has(so))) continue;
    const d = E.clone().sub(B), dist = d.length(); if (dist < 1e-6) continue; d.normalize();
    const place = (o, P, dir, k) => {
      const { a, org } = aim(o);
      const R = new THREE.Matrix4().makeRotationFromQuaternion(new THREE.Quaternion().setFromUnitVectors(a, dir));
      const Sx = new THREE.Matrix4().set(1 + (k - 1) * a.x * a.x, (k - 1) * a.x * a.y, (k - 1) * a.x * a.z, 0, (k - 1) * a.y * a.x, 1 + (k - 1) * a.y * a.y, (k - 1) * a.y * a.z, 0, (k - 1) * a.z * a.x, (k - 1) * a.z * a.y, 1 + (k - 1) * a.z * a.z, 0, 0, 0, 0, 1);
      return new THREE.Matrix4().makeTranslation(P.x, P.y, P.z).multiply(R).multiply(Sx).multiply(new THREE.Matrix4().makeTranslation(-org.x, -org.y, -org.z));
    };
    if (has(bo)) out.set(r.barrel, place(bo, B, d, 1));
    if (has(so)) { const sa = aim(so), want = dist - (r.barrel_length_m || 0); out.set(r.shaft, place(so, E, d.clone().negate(), sa.len > 1e-6 && want > 0 ? Math.min(5, Math.max(0.2, want / sa.len)) : 1)); }
  }
  return out;
}
// the parts hanging from a part (itself included), whichever body they ride
function underPart(name) { const objs = S.scene?.objects || [], out = []; for (const o of objs) { for (let p = o.name, g = 0; p && g < 64; g++) { if (p === name) { out.push(o.name); break; } p = objs.find((x) => x.name === p)?.parent; } } return out; }
// wheel hubs as the game numbers them: the track stations come first, then the axles grouped by body, bodies ordered by where their first axle row appears in the file (not by the body list); inside a pair the right wheel (-x) is first
function hubList() {
  const it = item(), out = [], order = [];
  for (const t of it.track_pair || []) for (let i = 0; i < 2 * (t.stations || 0); i++) out.push({ body: null, axle: null });
  for (const a of it.axle || []) if (!order.includes(a.body)) order.push(a.body);
  for (const b of order) for (const a of (it.axle || []).filter((x) => x.body === b)) out.push({ body: b, axle: a.name }, { body: b, axle: a.name });
  return out;
}
// the oscillating axle's roll
function suspWheels() {
  const rig = S.rig; if (!rig || !S.scene) return;
  const hubs = hubList();
  for (const r of rig.road_wheel || []) {
    const h = hubs[r.wheel], a = h?.axle && (item().axle || []).find((x) => x.name === h.axle); if (!a || (a.mount || "strut") !== "strut") continue;
    const off = suspOffset(a); if (!off) continue;
    const B = bodyMat(h.body), M = B.clone().multiply(new THREE.Matrix4().makeTranslation(0, -off, 0)).multiply(B.clone().invert());
    for (const n of underPart(r.part)) { const m = objMeshes.get(n); if (m) { m.matrix.premultiply(M); m.matrixWorldNeedsUpdate = true; } }
  }
}
function oscillating() { const it = item(), ax = (it.axle || []).find((a) => a.oscillate); return ax || null; }
function rigPoseMats(base) {
  const out = new Map(), rig = S.rig, it = item(); if (!rig || !S.scene) return out; // also at rest: the parts are modelled off to one side and are always laid between their pins
  const objs = S.scene.objects, obj = (n) => objs.find((o) => o.name === n);
  const org = (n) => (obj(n)?.origin ? new THREE.Vector3(...obj(n).origin) : null);
  S.rigPins = new Map();
  const pin = (n) => { const o = org(n); return o ? o.clone().applyMatrix4(out.get(n) || base(n)) : null; };
  const aimOf = (o) => {
    if (o.rot && o.lbox) { const R = o.rot; return new THREE.Vector3(R[2], R[5], R[8]).normalize(); }
    const lo = new THREE.Vector3(...o.bbox[0]), hi = new THREE.Vector3(...o.bbox[1]), c = lo.clone().add(hi).multiplyScalar(0.5).sub(new THREE.Vector3(...o.origin));
    return c.length() > 1e-6 ? c.normalize() : new THREE.Vector3(0, 0, 1);
  };
  // a part stands at P (world) with its +z turned to look along dir
  // the turn that lays the part's +z along dir with the frame's up axis as its up (the item's up at rest): no twist about the line
  const basis = (z, hint) => { z = z.clone().normalize(); let x = new THREE.Vector3().crossVectors(hint, z); if (x.lengthSq() < 1e-8) x = new THREE.Vector3().crossVectors(new THREE.Vector3(1, 0, 0), z); x.normalize(); const y = new THREE.Vector3().crossVectors(z, x); return new THREE.Matrix4().makeBasis(x, y, z); };
  const frameUp = (r, rest) => { const b = item().model?.frames?.[r.frame]?.body; const ax = { x: [1, 0, 0], y: [0, 1, 0], z: [0, 0, 1] }[r.up || "y"] || [0, 1, 0]; return new THREE.Vector3(...ax).transformDirection(b && !rest ? bodyMat(b) : new THREE.Matrix4()); };
  let UP = new THREE.Vector3(0, 1, 0), UP0 = new THREE.Vector3(0, 1, 0); // UP0: the same axis with the body at rest, which is how the part was modelled
  const look = (name, P, dir, restDir) => { const o = obj(name); if (!o?.origin || dir.lengthSq() < 1e-12) return; const a = aimOf(o); if (restDir && a.dot(restDir) < 0) a.negate(); /* a part modelled with its +z away from the other pin is still laid along the line the way it stood at rest */ const org0 = new THREE.Vector3(...o.origin);
    const R = basis(dir, UP).multiply(basis(a, UP0).invert());
    const M = new THREE.Matrix4().makeTranslation(P.x, P.y, P.z).multiply(R).multiply(new THREE.Matrix4().makeTranslation(-org0.x, -org0.y, -org0.z)); for (const n of underPart(name)) if (n === name) out.set(n, M); };
  const pair = (A, B, across) => { const pa = pin(A), pb = pin(B); if (!pa || !pb) return; S.rigPins.set(A, pa); S.rigPins.set(B, pb); const d = pb.clone().sub(pa); const oa = org(A), ob = org(B), r0 = oa && ob ? ob.clone().sub(oa) : null;
    if (across && r0) { // with `across`: up is square to the pins' line and to the axis of the barrel's parent the pins turn about, so a ram that swings past upright keeps its roll
      const T = modelXform(), ai = { x: 0, y: 1, z: 2 }[across] ?? 0, ax0 = new THREE.Vector3(...(T ? T.ax[ai] : [[1, 0, 0], [0, 1, 0], [0, 0, 1]][ai])), body = bindOf(A).body, axW = ax0.clone().transformDirection(body ? bodyMat(body) : new THREE.Matrix4());
      const u = new THREE.Vector3().crossVectors(d, axW), u0 = new THREE.Vector3().crossVectors(r0, ax0);
      if (u.lengthSq() > 1e-10 && u0.lengthSq() > 1e-10) { UP = u.normalize(); UP0 = u0.normalize(); }
    } look(A, pa, d, r0); look(B, pb, d.clone().negate(), r0 && r0.clone().negate()); };
  for (const r of rig.tp_linkage || []) {
    const armBody = bindOf(r.arm).body; if (!armBody) continue;
    const MA = bodyMat(armBody), inv = MA.clone().invert(), lug = pin(r.lug), X = [1, 0, 0];
    const need = [r.dogbone, r.dog_lug, r.dog_front, r.crank, r.link, r.guide].map(org); if (!lug || need.some((v) => !v)) continue;
    // The dog-bone floats: three pins, D (the long link's), F = dog_front (the guide link's) and L = dog_lug (the bucket's). The bucket's lug holds L, the guide link
    // (arm pin G to F) keeps its length and so turns the bone about L; then the crank turns until the long link (crank pin to D) keeps its length. The lengths are read
    // off the rest model (the links' meshes are as long as those pin distances). All in the arm's plane (y, z).
    const yz = (n) => { const o = org(n); return [o.y, o.z]; }, rot2 = (p, c, deg) => { const t = (deg * Math.PI) / 180, dy = p[0] - c[0], dz = p[1] - c[1]; return [c[0] + dy * Math.cos(t) - dz * Math.sin(t), c[1] + dy * Math.sin(t) + dz * Math.cos(t)]; };
    const dist2 = (p, q) => Math.hypot(p[0] - q[0], p[1] - q[1]);
    const root = (fn, lo, hi, step) => { let best = null, near = null; for (let x = lo; x < hi; x += step) { const u = fn(x), w = fn(x + step); if (near === null || Math.abs(u) < near.v) near = { x, v: Math.abs(u) }; if (u === 0 || u * w < 0) { let l = x, h = x + step; for (let k = 0; k < 40; k++) { const m = (l + h) / 2; if (fn(l) * fn(m) <= 0) h = m; else l = m; } const v = (l + h) / 2; if (best === null || Math.abs(v) < Math.abs(best)) best = v; } } return best !== null ? best : near ? near.x : 0; };
    const Lq = [lug.clone().applyMatrix4(inv).y, lug.clone().applyMatrix4(inv).z], D0 = yz(r.dogbone), F0 = yz(r.dog_front), L0p = yz(r.dog_lug), G = yz(r.guide), K0 = yz(r.link), C = yz(r.crank);
    const place = (p, th) => { const q = rot2(p, L0p, th); return [q[0] + Lq[0] - L0p[0], q[1] + Lq[1] - L0p[1]]; }; // where a dog-bone point goes when the bone turns th about L and L stands at the lug
    const th = root((t) => dist2(place(F0, t), G) - dist2(F0, G), -180, 180, 0.25);
    const Dn = place(D0, th), thc = root((t) => dist2(rot2(K0, C, t), Dn) - dist2(K0, D0), -180, 180, 0.25);
    const Mdog = MA.clone().multiply(new THREE.Matrix4().makeTranslation(0, Lq[0] - L0p[0], Lq[1] - L0p[1])).multiply(rotAbout(X, th, [0, L0p[0], L0p[1]]));
    for (const n of underPart(r.dogbone)) out.set(n, Mdog);
    const Mcr = MA.clone().multiply(rotAbout(X, thc, [0, C[0], C[1]]));
    for (const n of underPart(r.crank)) out.set(n, Mcr);
    const w3 = (p) => new THREE.Vector3(0, p[0], p[1]).applyMatrix4(MA), Kn = rot2(K0, C, thc);
    look(r.link, w3(Kn), w3(Dn).sub(w3(Kn))); look(r.guide, w3(G), w3(place(F0, th)).sub(w3(G)));
  }
  for (const r of rig.rocker_link || []) { // an excavator's bucket rocker and link: solved in the rocker's parent's y-z plane, turned about that part's own x
    const ro = obj(r.rocker), pa = ro?.parent, ca = obj(r.carrier), lo = org(r.link), ro0 = org(r.rocker); if (!ro || !pa || !ca || !lo || !ro0 || !Array.isArray(r.lug)) continue;
    const T = modelXform(), vec = (i) => new THREE.Vector3(...(T ? T.ax[i] : [[1, 0, 0], [0, 1, 0], [0, 0, 1]][i]));
    const MP = base(pa), MC = base(r.carrier), axW = vec(0).clone().transformDirection(MP);
    const R0 = ro0.clone().applyMatrix4(MP), F0 = lo.clone().applyMatrix4(MP);
    const lug0 = org(r.carrier).clone().add(vec(1).clone().multiplyScalar(r.lug[0])).add(vec(2).clone().multiplyScalar(r.lug[1])), L = lug0.clone().applyMatrix4(MC);
    const at = (th) => F0.clone().sub(R0).applyAxisAngle(axW, th).add(R0), f = (th) => at(th).distanceTo(L) - r.length;
    let best = null; for (let x = -Math.PI; x < Math.PI; x += 0.01) { const u = f(x), w = f(x + 0.01); if (u === 0 || u * w < 0) { let l = x, h = x + 0.01; for (let k = 0; k < 40; k++) { const m = (l + h) / 2; if (f(l) * f(m) <= 0) h = m; else l = m; } const th = (l + h) / 2; if (best === null || Math.abs(th) < Math.abs(best)) best = th; } }
    if (best === null) continue;
    const Mr = rotAbout([axW.x, axW.y, axW.z], (best * 180) / Math.PI, [R0.x, R0.y, R0.z]).multiply(MP);
    for (const n of underPart(r.rocker)) out.set(n, Mr);
    const F = at(best); const keep = [UP.clone(), UP0.clone()]; UP = axW.clone(); UP0 = vec(0).clone(); look(r.link, F, L.clone().sub(F), lug0.clone().sub(lo)); UP = keep[0]; UP0 = keep[1];
  }
  for (const r of rig.pinned_ram || []) { UP = r.across ? new THREE.Vector3(0, 1, 0) : frameUp(r); UP0 = r.across ? new THREE.Vector3(0, 1, 0) : frameUp(r, true); pair(r.barrel, r.rod, r.across); if (r.sleeve) { const pa = pin(r.barrel), pb = pin(r.rod); if (pa && pb) look(r.sleeve, pa.clone().add(pb).multiplyScalar(0.5), pb.clone().sub(pa)); } }
  for (const r of rig.driveshaft || []) { UP = frameUp(r); UP0 = frameUp(r, true); pair(r.tube, r.slip); }
  UP = new THREE.Vector3(0, 1, 0); UP0 = UP.clone();
  return out;
}
function poseModel() {
  const I = new THREE.Matrix4();
  for (const [name, m] of objMeshes) { m.matrix.copy(objMat(name) || I); m.matrixWorldNeedsUpdate = true; }
  for (const [name, M] of cylinderMats()) { const m = objMeshes.get(name); if (m) { m.matrix.copy(M); m.matrixWorldNeedsUpdate = true; } }
  for (const [name, M] of rigPoseMats((n) => objMat(n))) { const m = objMeshes.get(name); if (m) { m.matrix.copy(M); m.matrixWorldNeedsUpdate = true; } }
  suspWheels();
}
// a tow eye as the game draws it: a ring the hook passes through (its axis is `through`, upright by default) on a shank that runs back into the machine
function mkEye(at, side, through, drawn, ud, selected) {
  const out = new THREE.Vector3(...({ front: [0, 0, 1], rear: [0, 0, -1], left: [1, 0, 0], right: [-1, 0, 0] }[side] || [0, 0, 1]));
  const n = new THREE.Vector3(...(through || [0, 1, 0])).normalize();
  const mat = new THREE.MeshBasicMaterial({ color: selected ? 0xffffff : 0xff9f43, transparent: true, opacity: drawn === false ? 0.4 : 0.95, depthTest: false });
  const g = new THREE.Group(); g.position.set(...at); g.renderOrder = 5;
  const ring = new THREE.Mesh(new THREE.TorusGeometry(0.1, 0.03, 10, 24), mat);
  ring.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), n);
  const shank = new THREE.Mesh(new THREE.CylinderGeometry(0.03, 0.03, 0.24, 10), mat);
  shank.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), out);
  shank.position.copy(out).multiplyScalar(-0.22);
  const tip = new THREE.Mesh(new THREE.ConeGeometry(0.035, 0.1, 10), new THREE.MeshBasicMaterial({ color: 0xffffff, transparent: true, opacity: 0.8, depthTest: false })); // the way the hook passes through
  tip.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), n); tip.position.copy(n).multiplyScalar(0.16);
  // an unseen ball round the eye, so the ring's hole and its thin parts are easy to click
  const grab = new THREE.Mesh(new THREE.SphereGeometry(0.16, 10, 8), new THREE.MeshBasicMaterial({ visible: false }));
  for (const m of [ring, shank, tip, grab]) { m.userData = ud; m.renderOrder = 5; olPick.push(m); g.add(m); }
  return g;
}
// ---- joint motion drawn in the viewport: a hinge's arc between its stops, a slider's travel line, each gimbal axis's arc; the pose marker shows where it stands
function arcPoints(at, axis, u, r, a0, a1) {
  const pts = [], ax = new THREE.Vector3(...axis).normalize(), c = new THREE.Vector3(...at);
  const n = Math.max(2, Math.ceil(Math.abs(a1 - a0) / 4));
  for (let i = 0; i <= n; i++) pts.push(u.clone().multiplyScalar(r).applyAxisAngle(ax, ((a0 + ((a1 - a0) * i) / n) * Math.PI) / 180).add(c));
  return pts;
}
function perpTo(axis) {
  const a = new THREE.Vector3(...axis).normalize();
  const t = Math.abs(a.y) > 0.9 ? new THREE.Vector3(1, 0, 0) : new THREE.Vector3(0, 1, 0);
  return new THREE.Vector3().crossVectors(a, t).normalize();
}
function addJointMotion(j, parentGroup) {
  if (!j.at) return;
  const line = (pts, col, op = 0.95) => new THREE.Line(new THREE.BufferGeometry().setFromPoints(pts), new THREE.LineBasicMaterial({ color: col, depthTest: false, transparent: true, opacity: op }));
  const AXIS_COL = AXIS_COLORS;
  const spoke = (pts) => line([new THREE.Vector3(...j.at), pts], 0xc678dd, 0.5);
  if (j.kind === "hinge" && j.axis && Number.isFinite(j.min_deg) && Number.isFinite(j.max_deg)) {
    const u = perpTo(j.axis), R = 0.75, pts = arcPoints(j.at, j.axis, u, R, j.min_deg, j.max_deg);
    parentGroup.add(line(pts, 0xc678dd), spoke(pts[0]), spoke(pts[pts.length - 1]));
    const zero = arcPoints(j.at, j.axis, u, R * 1.12, 0, 0); parentGroup.add(line([new THREE.Vector3(...j.at), zero[0]], 0xffffff, 0.35)); // the pose the file draws
    const cur = S.pose[j.name] || 0;
    if (cur) parentGroup.add(line([new THREE.Vector3(...j.at), arcPoints(j.at, j.axis, u, R * 1.2, cur, cur)[0]], 0xffffff, 1));
  } else if (j.kind === "slider" && j.axis && Number.isFinite(j.min) && Number.isFinite(j.max)) {
    const a = new THREE.Vector3(...j.axis).normalize(), c = new THREE.Vector3(...j.at);
    parentGroup.add(line([c.clone().addScaledVector(a, j.min), c.clone().addScaledVector(a, j.max)], 0xc678dd));
    const cur = S.pose[j.name] || 0;
    if (cur) parentGroup.add(mkSphere(c.clone().addScaledVector(a, cur).toArray(), 0xffffff, 0.06, {}, false));
  } else if (j.kind === "gimbal" || j.kind === "articulation") {
    (j.axes || []).forEach((a, i) => {
      if (a.set || !Number.isFinite(a.min_deg) || !Number.isFinite(a.max_deg)) return;
      const u = perpTo(a.axis), idx = a.axis.findIndex((x) => Math.abs(x) > 0.5), r = 0.45 + 0.14 * i;
      const sign = a.axis[idx] < 0 ? -1 : 1; // the arc is drawn about the axis as written
      const pts = arcPoints(j.at, a.axis, u, r, a.min_deg, a.max_deg);
      parentGroup.add(line(pts, AXIS_COL[idx] ?? 0xc678dd));
      const cur = S.pose[`${j.name}.${a.name}`] || 0;
      if (cur) parentGroup.add(line([new THREE.Vector3(...j.at), arcPoints(j.at, a.axis, u, r * 1.15, cur, cur)[0]], 0xffffff, 1));
      void sign;
    });
  }
}

// a table of what each joint axis does and the ram that drives it
function ramTable() {
  const it = item(), rams = it.ram || [];
  const wrap = el("div", { class: "ramtab" });
  const rows = [];
  joints().forEach((j, ji) => {
    const axes = (j.kind === "gimbal" || j.kind === "articulation") ? (j.axes || []).map((a) => ({ key: `${j.name}.${a.name}`, lo: a.min_deg, hi: a.max_deg, unit: "°", set: a.set, reads: a.reads }))
      : [{ key: j.name, lo: j.kind === "hinge" ? (j.turns ? -180 : j.min_deg) : j.min, hi: j.kind === "hinge" ? (j.turns ? 180 : j.max_deg) : j.max, unit: j.kind === "hinge" ? "°" : " m" }];
    for (const a of axes) {
      let r = a.set ? null : rams.find((r) => r.joint === a.key);
      if (j.kind === "articulation") { const st = (it.steer || []).find((x) => x.joint === a.key), sp = (it.roll_spring || []).find((x) => x.joint === a.key); r = st ? { name: `${st.name} (steer)`, ask: st.ask, rate_deg: st.rate_deg, relief: st.torque } : sp ? { name: `${sp.name} (roll spring)` } : null; }
      rows.push({ ji, j, a, r });
    }
  });
  if (!rows.length) return el("div", { class: "help" }, "No joints yet.");
  const t = el("table", {}, el("tr", {}, ...["axis", "range", "ram", "asked by", "rate", "full stroke", "relief"].map((h) => el("th", {}, h))));
  for (const { ji, j, a, r } of rows) {
    const rate = r?.rate_deg ?? r?.rate, span = a.hi != null && a.lo != null ? a.hi - a.lo : null;
    const relief = r ? (r.relief ?? (r.force && r.lever ? r.force * r.lever : null)) : null;
    const locked = a.lo === 0 && a.hi === 0 && j.kind === "articulation";
    const rt = el("tr", { style: "cursor:pointer", onclick: () => { if (ji >= 0) selectOverlay({ table: "joint", index: ji, field: "at", label: `${j.kind} ${j.name}` }); } },
      el("td", {}, a.key), el("td", {}, span == null ? "—" : `${a.lo} … ${a.hi}${a.unit}`),
      el("td", { class: a.set || locked || r?.name?.startsWith("none: rolls") ? "dim" : !r ? "bad-t" : "" }, a.set ? `set by script (reads ${a.reads || "?"})` : locked ? "locked" : r ? r.name : "none: free"),
      el("td", { class: "dim" }, r?.ask === undefined ? "—" : String(r.ask)), el("td", {}, rate == null ? "—" : `${rate}${a.unit === "°" ? "°/s" : " m/s"}`),
      el("td", {}, rate && span ? `${(span / rate).toFixed(1)} s` : "—"), el("td", {}, r ? (relief ? `${relief >= 1e6 ? (relief / 1e6).toFixed(2) + " M" : Math.round(relief)}${a.unit === "°" ? " N m" : " N"}` : "hold") : "—"));
    t.append(rt);
  }
  wrap.append(t, el("div", { class: "help" }, "Full stroke = the joint's travel at the ram's full rate. A joint with no ram swings free between its stops. Click a row to select the joint; its arc is drawn in the viewport (white lines: the rest pose and the current pose)."));
  return wrap;
}

// ---- suspension: where a strut is fixed and how far its wheel travels, a tyre's give, a bogie's pivot and the swing of its beams
// Reading of the README: an axle's y is where a strut is fixed to the body, and the wheel hangs below it by between suspension_min and suspension_max
// (the game puts it somewhere in that range by the spring); a tyre-mounted wheel's hub is fixed at y and the tyre's own give is its spring.
S.showSuspension = localStorage.getItem("dt-show-susp") === "1";
S.showJoints = localStorage.getItem("dt-show-joints") !== "0"; S.showCut = localStorage.getItem("dt-show-cut") !== "0"; S.showFill = localStorage.getItem("dt-show-fill") !== "0"; // joints & rams, the cutting edge and what a machine carries: each its own view and edit mode
S.showRig = localStorage.getItem("dt-show-rig") === "1"; // rigging preview: a labelled mark where each positioned thing stands
S.showHoses = localStorage.getItem("dt-show-hoses") !== "0"; S.showTow = localStorage.getItem("dt-show-tow") !== "0"; S.showHitch = localStorage.getItem("dt-show-hitch") !== "0"; // tow points and the hitch pin: on unless switched off
function suspensionFacts() {
  const it = item(), wh = it.wheels || {}, f = { smin: wh.suspension_min ?? 0.05, smax: wh.suspension_max ?? 0.35, R: wh.radius ?? 0.5, rim: wh.rim_radius ?? 0.3, lines: [] };
  const struts = (it.axle || []).filter((a) => (a.mount || "strut") === "strut").length, tyres = (it.axle || []).length - struts;
  if (struts) f.lines.push(`strut axles ${struts}: the wheel hangs ${f.smin}–${f.smax} m below the strut's top`);
  if (tyres) f.lines.push(`tyre-mounted axles ${tyres}: the tyre gives between rim ${f.rim} m and radius ${f.R} m`);
  for (const b of it.bogie || []) { const A = (n) => (it.axle || []).find((a) => a.name === n); const [a1, a2] = (b.axles || []).map(A); if (a1 && a2) { const L = Math.hypot((a1.z ?? 0) - (a2.z ?? 0), (a1.y ?? 0) - (a2.y ?? 0)); f.lines.push(`bogie ${b.name}: beams turn ±${b.pitch_max_deg}°, each hub rises or falls up to ${(L / 2 * Math.sin((b.pitch_max_deg || 0) * Math.PI / 180)).toFixed(2)} m`); } }
  return f;
}
// ---- suspension travel in the pose: each strut axle has a slider that moves its wheels (and their colliders) through the travel the game allows
// the wheel hangs between suspension_min and suspension_max below the strut's top (axle.y); the model stands it somewhere in that range, so the
// slider reads in metres from mid-travel, where the model is taken to stand the wheel (0 = as modelled)
const strutAxles = () => (item().axle || []).filter((a) => (a.mount || "strut") === "strut");
function axleTravel(a) {
  const wh = item().wheels || {}, lo = a.suspension_min ?? wh.suspension_min ?? 0.05, hi = a.suspension_max ?? wh.suspension_max ?? 0.35;
  return { lo, hi, drop: (lo + hi) / 2 }; // the model is taken to stand its wheel at mid-travel: the file does not say where it stands it
}
const suspOffset = (a) => S.pose["susp." + a.name] || 0;
function drawSuspension(it, G) {
  const sel = S.selOverlay, anySel = !!sel && ["axle", "wheels", "bogie"].includes(sel.table);
  if (!S.showSuspension && !anySel) { const l = $("#suspleg"); if (l) l.hidden = true; return; }
  const f = suspensionFacts(), Rg = f.R;
  const ring = (g, x, y, z, r, color, op) => { // a wheel seen from the side: a circle in the y-z plane
    const pts = []; for (let i = 0; i <= 40; i++) { const a = (i / 40) * Math.PI * 2; pts.push(new THREE.Vector3(x, y + Math.sin(a) * r, z + Math.cos(a) * r)); }
    const ln = new THREE.Line(new THREE.BufferGeometry().setFromPoints(pts), new THREE.LineBasicMaterial({ color, depthTest: false, transparent: true, opacity: op })); ln.renderOrder = 7; g.add(ln);
  };
  const seg = (g, a, b, color, op = 0.95) => { const ln = new THREE.Line(new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(...a), new THREE.Vector3(...b)]), new THREE.LineBasicMaterial({ color, depthTest: false, transparent: true, opacity: op })); ln.renderOrder = 7; g.add(ln); };
  const dot = (g, p, color, r) => { const m = new THREE.Mesh(new THREE.SphereGeometry(r, 12, 10), new THREE.MeshBasicMaterial({ color, depthTest: false })); m.position.set(...p); m.renderOrder = 8; g.add(m); };
  (it.axle || []).forEach((a, ai) => {
    if (!S.showSuspension && !(sel && sel.table === "axle" && sel.index === ai) && !(sel && sel.table === "wheels")) return;
    const g = G(a.body), tr = (a.track ?? 2) / 2, y = a.y ?? 0.5, z = a.z ?? 0, strut = (a.mount || "strut") === "strut";
    for (const sx of [1, -1]) {
      const x = sx * tr;
      if (strut) {
        seg(g, [x, y, z], [x, y - f.smax, z], 0x56d4dd);                                   // the strut, from where it is fixed to its longest
        seg(g, [x - 0.08, y - f.smin, z], [x + 0.08, y - f.smin, z], 0x56d4dd);          // its shortest (the wheel is closest to the body)
        seg(g, [x - 0.08, y - f.smax, z], [x + 0.08, y - f.smax, z], 0x56d4dd);          // its longest
        dot(g, [x, y, z], 0x56d4dd, 0.06);                                                // where it is fixed
        ring(g, x, y - f.smin, z, Rg, 0x56d4dd, 0.45); ring(g, x, y - f.smax, z, Rg, 0x56d4dd, 0.45); // the wheel at both ends of its travel
      } else {
        ring(g, x, y, z, Rg, 0xffa94d, 0.9); ring(g, x, y, z, f.rim, 0xffa94d, 0.55);  // the tyre, and the rim where its give stops
        dot(g, [x, y, z], 0xffa94d, 0.05);
      }
    }
  });
  (it.bogie || []).forEach((b) => {
    const A = (n) => (it.axle || []).find((x) => x.name === n), [a1, a2] = (b.axles || []).map(A); if (!a1 || !a2) return;
    const on = S.showSuspension || (sel && sel.table === "axle" && [a1, a2].some((x) => x === (it.axle || [])[sel.index])); if (!on) return;
    const g = G(a1.body), th = ((b.pitch_max_deg || 0) * Math.PI) / 180, tr = (a1.track ?? 2) / 2;
    for (const sx of [1, -1]) {
      const x = sx * tr, p1 = [x, a1.y ?? 0, a1.z ?? 0], p2 = [x, a2.y ?? 0, a2.z ?? 0], pv = [x, (p1[1] + p2[1]) / 2, (p1[2] + p2[2]) / 2];
      seg(g, p1, p2, 0xc678dd); dot(g, pv, 0xc678dd, 0.09);                                // the beam at rest, and its pivot
      for (const sgn of [1, -1]) { const t = sgn * th, rot = (p) => { const dy = p[1] - pv[1], dz = p[2] - pv[2]; return [x, pv[1] + dy * Math.cos(t) - dz * Math.sin(t), pv[2] + dy * Math.sin(t) + dz * Math.cos(t)]; };
        seg(g, rot(p1), rot(p2), 0xc678dd, 0.5); }                                        // the beam at either stop
    }
  });
  const l = $("#suspleg"); if (l) { l.hidden = !f.lines.length; l.textContent = f.lines.join("\n"); }
}
function buildOverlays() {
  overlayGroup.clear(); olPick.length = 0;
  S.poseMats = S.project ? computePose() : new Map();
  S.rigMap = S.project ? rigBindings() : new Map();
  S.rockerMats = S.project ? computeRockers() : new Map();
  if (S.scene) poseModel();
  if (!S.project) { buildGizmo(); redraw(); return; }
  const boxes = S.showOverlays; // the "boxes" switch: shapes, joints, tracks, wheels, the seat's eye and the winch. Tow points, the hitch, the suspension and the driver's marks have switches of their own
  { const it0 = item(); void it0; }
  const it = item(), bs = it.body || [];
  // overlays ride the body they belong to, so they swing with it
  const groups = new Map();
  const G = (name) => {
    const key = bs.some((b) => b.name === name) ? name : bs[0]?.name;
    if (!groups.has(key)) { const g = new THREE.Group(); g.matrixAutoUpdate = false; g.matrix.copy(bodyMat(key)); g.matrixWorldNeedsUpdate = true; overlayGroup.add(g); groups.set(key, g); }
    return groups.get(key);
  };
  // a mod that holds several items shares one model and rig: an item whose parts were picked out of it shows only the rig rows riding those parts
  const rigMine = (...names) => { const b = S.project?.bind, kind = S.project?.source?.kind; return !(S.items?.length > 1 && kind !== "blend" && b && Object.keys(b).length) || names.every((n) => !n || n in b); };
  // rig cylinders: the pins the game aims each one between (green = base, red = end) and the line joining them, in the pose shown
  for (const r of S.showJoints ? S.rig?.cylinder || [] : []) {
    if (!rigMine(r.base, r.end)) continue;
    const pin = (n) => { const o = S.scene?.objects.find((x) => x.name === n); return o?.origin ? new THREE.Vector3(...o.origin).applyMatrix4(objMat(n)) : null; };
    const B = pin(r.base), E = pin(r.end); if (!B || !E) continue;
    const line = new THREE.Line(new THREE.BufferGeometry().setFromPoints([B, E]), new THREE.LineBasicMaterial({ color: 0xffe14d, depthTest: false, transparent: true, opacity: 0.9 })); line.renderOrder = 9;
    overlayGroup.add(line);
    for (const [P, c, part] of [[B, 0x4dff88, r.base], [E, 0xff4d4d, r.end]]) { const s = new THREE.Mesh(new THREE.SphereGeometry(0.07, 10, 8), new THREE.MeshBasicMaterial({ color: c, depthTest: false })); s.position.copy(P); s.renderOrder = 10; s.userData = { rigRam: [r.base, r.end], pin: part }; olPick.push(s); overlayGroup.add(s); }
  }
  (boxes ? bs : []).forEach((b, bi) => {
    const col = BODY_COLORS[bi % BODY_COLORS.length];
    (b.shape || []).forEach((sh, xi) => {
      const at = sh.at || [0, 0, 0];
      // a profile (a curved blade face) is drawn as the box that holds it: width along x, its points along y and z
      let half = sh.box;
      if (!half && Array.isArray(sh.profile) && sh.profile.length) {
        const hs = sh.profile.map((p) => p[0]), ds = sh.profile.map((p) => p[1]);
        half = [(sh.width || 1) / 2, (Math.max(...hs) - Math.min(...hs)) / 2 + 0.01, (Math.max(...ds) - Math.min(...ds)) / 2 + 0.01];
      }
      if (!half) return;
      G(b.name).add(mkBox(at, half, col, { table: "body", index: bi, sub: "shape", si: xi, field: "at", label: `${b.name} shape ${xi + 1}` }, isSel("body", bi, "shape", xi), sh.rot_deg));
    });
    if (b.center_of_mass) G(b.name).add(mkSphere(b.center_of_mass, 0xff4fa0, 0.12, { table: "body", index: bi, field: "center_of_mass", label: `${b.name} centre of mass` }, isSel("body", bi) && S.selOverlay.field === "center_of_mass"));
  });
  // the track pair stands under the root: a row of stations each side, about z = 0
  (boxes ? it.track_pair || [] : []).forEach((t, ti) => {
    const n = Math.max(2, Math.round(t.stations || 2)), sp = t.spacing || 0.5, sel = isSel("track_pair", ti), y = t.axle_y ?? 0.4, r = t.radius || 0.3;
    for (const sx of [1, -1]) for (let i = 0; i < n; i++) G(bs[0]?.name).add(mkCyl([sx * (t.x || 1), y, (i - (n - 1) / 2) * sp], r, t.width || 0.5, 0x56d4dd, { table: "track_pair", index: ti, field: null, label: `${t.name} (${n} stations a side)` }, sel));
    const z0 = -((n - 1) / 2) * sp - r, z1 = ((n - 1) / 2) * sp + r;
    for (const sx of [1, -1]) G(bs[0]?.name).add(new THREE.Line(new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(sx * (t.x || 1), y - r, z0), new THREE.Vector3(sx * (t.x || 1), y - r, z1)]), matLine(0x56d4dd)));
  });
  // wheels: a mirrored pair on each axle, standing on the body the axle is fixed to
  { const wh = it.wheels || {}; (boxes ? it.axle || [] : []).forEach((a, ai) => { const tr = (a.track ?? 2) / 2, sel = isSel("axle", ai); { const grp = new THREE.Group(); const lift = (a.mount || "strut") === "strut" ? suspOffset(a) : 0;
      if (lift) { grp.matrixAutoUpdate = false; grp.matrix.copy(new THREE.Matrix4().makeTranslation(0, -lift, 0)); grp.matrixWorldNeedsUpdate = true; } G(a.body).add(grp);
      for (const sx of [1, -1]) grp.add(mkCyl([sx * tr, a.y ?? 0.5, a.z ?? 0], wh.radius ?? 0.5, wh.width ?? 0.3, 0x4fb89a, { table: "axle", index: ai, field: null, label: `axle ${a.name} on ${a.body}` }, sel)); } }); }
  drawSuspension(it, G);
  drawDriverMarks();
  drawRigPreview(it, G);
  drawCutFill(it, G);
  (boxes ? it.seat || [] : []).forEach((st, i) => { if (st.eye) G(st.body).add(mkSphere(st.eye, 0xffe066, 0.16, { table: "seat", index: i, field: "eye", label: "driver's eye" }, isSel("seat", i))); });
  (S.showHitch ? it.hitch || [] : []).forEach((h, i) => { if (h.at) G(h.body).add(mkSphere(h.at, 0x66e0a3, 0.13, { table: "hitch", index: i, field: "at", label: `hitch pin ${h.name || ""}` }, isSel("hitch", i))); });
  if (boxes && it.winch && typeof it.winch === "object") {
    const w = it.winch, g = G(bs[0]?.name), fl = w.mount || [0, 0, 0], re = w.remote_mount || [0, 0, 0], selF = isSel("winch", 0) && S.selOverlay.field !== "remote_mount", selR = isSel("winch", 0) && S.selOverlay.field === "remote_mount";
    const drum = new THREE.Mesh(new THREE.CylinderGeometry(0.1, 0.1, 0.34, 20, 1, true), new THREE.MeshBasicMaterial({ color: 0xff9a3c, transparent: true, opacity: 0.35, side: THREE.DoubleSide, depthTest: false }));
    drum.rotation.z = Math.PI / 2; drum.position.set(fl[0], fl[1], fl[2] - 0.2); drum.renderOrder = 4; g.add(drum);
    g.add(new THREE.Line(new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(fl[0], fl[1], fl[2] - 0.2), new THREE.Vector3(...fl), new THREE.Vector3(fl[0], fl[1] - 0.04, fl[2] + 0.45)]), new THREE.LineBasicMaterial({ color: 0xff9a3c, depthTest: false, transparent: true, opacity: 0.95 })));
    const hook = new THREE.Mesh(new THREE.TorusGeometry(0.06, 0.016, 8, 16), new THREE.MeshBasicMaterial({ color: 0xff9a3c, depthTest: false })); hook.position.set(fl[0], fl[1] - 0.04, fl[2] + 0.5); hook.renderOrder = 6; g.add(hook);
    g.add(mkSphere(fl, 0xff9a3c, 0.12, { table: "winch", index: 0, field: "mount", label: "winch fairlead (the line leaves here, the hook rests here)" }, selF));
    g.add(mkBox(re, [0.045, 0.08, 0.025], 0x38d6e8, { table: "winch", index: 0, field: "remote_mount", label: "winch remote (hangs here when nobody holds it)" }, selR));
    if (w.lever) { /* the lever is a control: nothing to draw */ }
  }
  if (S.showHitch && it.hooks && Array.isArray(it.hooks.bar)) { // an attachment: the coupler's shaft the hooks were built for, and an ear each side
    const g = G(bs[0]?.name), hk = it.hooks, sel = isSel("hooks", 0);
    g.add(mkSphere(hk.bar, 0x4dd6c8, 0.1, { table: "hooks", index: 0, field: "bar", label: "hook shaft (where the loader's coupler shaft sits when this hangs)" }, sel));
    for (const sx of [1, -1]) g.add(mkSphere([hk.bar[0] + sx * (hk.ear_x || 0), hk.bar[1], hk.bar[2]], 0x4dd6c8, Math.max(0.03, hk.seat_radius || 0.05), { table: "hooks", index: 0, field: "bar", label: "hook seat" }, false));
  }
  if (S.showHitch && it.s_pins && Array.isArray(it.s_pins.pins)) { // a coupler tool: the two S pins the S70 coupler takes
    const g = G(bs[0]?.name);
    it.s_pins.pins.forEach((p, i) => { if (Array.isArray(p) && p.length === 3) g.add(mkSphere(p, 0xe8a23d, 0.07, { table: "s_pins", index: 0, adapter: "spin:" + i, field: "v", label: `S pin ${i + 1}${i ? " (the one its wedge locks)" : " (the one the seat end takes)"}` }, isSel("s_pins", 0))); });
  }
  if (S.showHoses && (it.hose || []).length) { // item-file hoses: a tube from a fitting on one part to a fitting on another, leaving along its way out and hanging as its length lets it
    const look = it.hose_look || {}, col = (c, d) => new THREE.Color(...(Array.isArray(c) && c.length === 3 ? c : d));
    const fit = (name, at, out) => {
      const o = S.scene?.objects.find((x) => x.name === name); if (!o?.origin || !Array.isArray(at)) return null;
      const T = modelXform(), lin = (v) => (T ? new THREE.Vector3(v[0] * T.ax[0][0] + v[1] * T.ax[1][0] + v[2] * T.ax[2][0], v[0] * T.ax[0][1] + v[1] * T.ax[1][1] + v[2] * T.ax[2][1], v[0] * T.ax[0][2] + v[1] * T.ax[1][2] + v[2] * T.ax[2][2]) : new THREE.Vector3(...v));
      const rot = (v) => { const R = o.rot; return Array.isArray(R) && R.length === 9 ? new THREE.Vector3(R[0] * v[0] + R[1] * v[1] + R[2] * v[2], R[3] * v[0] + R[4] * v[1] + R[5] * v[2], R[6] * v[0] + R[7] * v[1] + R[8] * v[2]) : lin(v); };
      const M = objMeshes.get(name)?.matrix || new THREE.Matrix4();
      return { p: new THREE.Vector3(...o.origin).add(rot(at)).applyMatrix4(M), d: rot(out || [0, 1, 0]).transformDirection(M).normalize() };
    };
    for (const h of it.hose) {
      const A = fit(h.from, h.at, h.out), B = fit(h.to, h.to_at, h.to_out); if (!A || !B) continue;
      const dist = A.p.distanceTo(B.p), run = Math.max(0.01, dist * (look.handle ?? 0.4)), slack = Math.max(0, (h.length || dist) - dist), sag = new THREE.Vector3(0, -Math.sqrt(slack * (h.length || dist)) * 0.5, 0);
      const curve = new THREE.CubicBezierCurve3(A.p, A.p.clone().addScaledVector(A.d, run).add(sag), B.p.clone().addScaledVector(B.d, run).add(sag), B.p);
      const rad = h.radius || look.radius || 0.022, c = h.guard ? col(h.guard_color, look.guard_color || [0.95, 0.72, 0.08]) : col(look.color, [0.07, 0.07, 0.075]).offsetHSL(0, 0, 0.18);
      const m = new THREE.Mesh(new THREE.TubeGeometry(curve, 28, rad, 6, false), new THREE.MeshBasicMaterial({ color: c })); m.renderOrder = 4; overlayGroup.add(m);
    }
  }
  if (S.showJoints) for (const pl of it.plane || []) { // a plane that holds a body: a square standing on the plane's point, square to its normal
    if (!Array.isArray(pl.at) || !Array.isArray(pl.normal) || !pl.parent) continue;
    const n = new THREE.Vector3(...pl.normal); if (n.lengthSq() < 1e-9) continue;
    const m = new THREE.Mesh(new THREE.PlaneGeometry(3, 3), new THREE.MeshBasicMaterial({ color: 0x6fb0ff, transparent: true, opacity: 0.1, side: THREE.DoubleSide, depthWrite: false }));
    m.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), n.normalize()); m.position.set(...pl.at); m.renderOrder = 3;
    const pi = (it.plane || []).indexOf(pl), on = isSel("plane", pi);
    m.material.opacity = on ? 0.25 : 0.1;
    m.add(new THREE.LineSegments(new THREE.EdgesGeometry(m.geometry), matLine(on ? 0xffffff : 0x6fb0ff))); G(pl.parent).add(m);
    // the plane is picked by its point (like a joint's pivot): move it with the arrows, turn its normal with the ring
    G(pl.parent).add(mkSphere(pl.at, 0x6fb0ff, 0.1, { table: "plane", index: pi, field: "at", label: `plane ${pl.name || pi + 1}: ${pl.child} in ${pl.parent}'s plane` }, on));
  }
  (S.showTow ? it.recovery || [] : []).forEach((r, i) => { if (r.at) G(r.body).add(mkEye(r.at, r.side, r.through, r.drawn, { table: "recovery", index: i, field: "at", label: `tow point ${i + 1} (${r.side}) on ${r.body}` }, isSel("recovery", i))); });
  if (S.showJoints) for (const r of S.rig?.pinned_ram || []) {
    if (!rigMine(r.barrel, r.rod)) continue;
    const pin = (n) => { if (S.rigPins?.has(n)) return S.rigPins.get(n).clone(); const o = S.scene?.objects.find((x) => x.name === n); return o?.origin ? new THREE.Vector3(...o.origin).applyMatrix4(objMat(n)) : null; };
    const B = pin(r.barrel), E = pin(r.rod); if (!B || !E) continue;
    const line = new THREE.Line(new THREE.BufferGeometry().setFromPoints([B, E]), new THREE.LineBasicMaterial({ color: 0xffe14d, depthTest: false, transparent: true, opacity: 0.9 })); line.renderOrder = 9; overlayGroup.add(line);
    for (const [P, c, part] of [[B, 0x4dff88, r.barrel], [E, 0xff4d4d, r.rod]]) { const sp = new THREE.Mesh(new THREE.SphereGeometry(0.07, 10, 8), new THREE.MeshBasicMaterial({ color: c, depthTest: false })); sp.position.copy(P); sp.renderOrder = 10; sp.userData = { rigRam: [r.barrel, r.rod], pin: part }; olPick.push(sp); overlayGroup.add(sp); }
  }
  (S.showJoints ? it.joint || [] : []).forEach((j, i) => {
    if (!j.at) return;
    if (j.axis) G(j.parent).add(new THREE.ArrowHelper(new THREE.Vector3(...j.axis).normalize(), new THREE.Vector3(...j.at), 0.8, 0xc678dd, 0.2, 0.12));
    addJointMotion(j, G(j.parent));
    G(j.parent).add(mkSphere(j.at, 0xc678dd, 0.1, { table: "joint", index: i, field: "at", label: `${j.kind || "joint"} ${j.name}` }, isSel("joint", i)));
  });
  if (S.snapGuide && gdrag) {
    const { axis, v } = S.snapGuide, t = gdrag.t, c = (Array.isArray(t.obj[t.field]) ? t.obj[t.field] : [0, 0, 0]);
    const pl = new THREE.Mesh(new THREE.PlaneGeometry(4, 4), new THREE.MeshBasicMaterial({ color: 0xffe14d, transparent: true, opacity: 0.16, side: THREE.DoubleSide, depthTest: false }));
    if (axis === 0) pl.rotation.y = Math.PI / 2; else if (axis === 1) pl.rotation.x = Math.PI / 2;
    pl.position.set(axis === 0 ? v : c[0], axis === 1 ? v : c[1], axis === 2 ? v : c[2]); pl.renderOrder = 8; overlayGroup.add(pl);
    const ring = new THREE.LineSegments(new THREE.EdgesGeometry(pl.geometry), new THREE.LineBasicMaterial({ color: 0xffe14d, depthTest: false })); ring.rotation.copy(pl.rotation); ring.position.copy(pl.position); ring.renderOrder = 8; overlayGroup.add(ring);
  }
  buildGizmo(); redraw();
}

// translate gizmo for the selected overlay's point
const rowAt = (table, index) => { const v = item()[table]; return Array.isArray(v) ? v[index] : index === 0 ? v : undefined; };
// points that are not a plain [x, y, z] of the file are moved through an adapter: a bucket's [z, y] points, and a container's load point (a height over its rails)
function adapterOf(key) {
  const it = item(), [kind, name] = key.split(":");
  if (kind === "bucket") { const b = it.bucket; if (!b) return null; return { get: () => { const v = b[name]; return Array.isArray(v) ? [0, v[1], v[0]] : [0, 0, 0]; }, put: (v) => { b[name] = [r3(v[2]), r3(v[1])]; } }; }
  if (kind === "rigat") { // a lamp's or an exhaust's point: stored in its part's own frame, moved in the item's
    const [, tb, ix] = key.split(":"), row = rowAt(tb, Number(ix)); if (!row?.part) return null; const f = partFrame(row.part); if (!f) return null;
    return { free: true, get: () => { const v = partVec(f, row.at || [0, 0, 0]); return [f.org[0] + v[0], f.org[1] + v[1], f.org[2] + v[2]]; }, put: (w) => { const l = partLocal(f, [w[0] - f.org[0], w[1] - f.org[1], w[2] - f.org[2]]); row.at = l.map(r3); } };
  }
  if (kind === "spin") { const p = it.s_pins?.pins?.[Number(name)]; if (!Array.isArray(p)) return null; return { get: () => [...p], put: (v) => { it.s_pins.pins[Number(name)] = [0, r3(v[1]), r3(v[2])]; } }; }
  if (kind === "pin") { // a ram pin is the origin of a model part: moved, the part's pivot moves and its geometry stays (written into the mesh on export)
    const o = S.scene?.objects.find((x) => x.name === name); if (!o?.origin) return null;
    return { free: true, get: () => [...o.origin], put: (v) => { o.origin = [r3(v[0]), r3(v[1]), r3(v[2])]; const T = modelXform(), d = T ? [v[0] - T.off[0], v[1] - T.off[1], v[2] - T.off[2]] : v; (S.project.pins ||= {})[name] = T ? [0, 1, 2].map((i) => r3(d[0] * T.ax[i][0] + d[1] * T.ax[i][1] + d[2] * T.ax[i][2])) : d.map(r3); S.pinsDirty = true; } };
  }
  if (kind === "load") { const c = (it.container || [])[Number(name)]; const h = c && hopperOf(c); if (!h) return null; return { get: () => [h.x, h.rail_y + (c.load_rise ?? 0), (h.front_z + h.lip_z) / 2], put: (v) => { c.load_rise = Math.min(5, Math.max(0, r3(v[1] - h.rail_y))); } }; }
  return null;
}
function hopperOf(c) {
  const b = (item().body || []).find((x) => x.name === c.body), sh = (b?.shape || []).find((x) => x.hopper); if (!sh) return null;
  return { ...sh.hopper, x: (b.origin || [0, 0, 0])[0] };
}
function targetOf(sel) {
  if (!sel) return null;
  const it = item(); let obj;
  if (sel.adapter) { const a = adapterOf(sel.adapter); if (!a) return null; const o = { v: a.get() }; return { obj: o, field: "v", sync: () => { a.put(o.v); if (!a.free) o.v[0] = 0; } }; }
  if (sel.sub === "cutface") {
    const f = it.body?.[sel.index]?.cut?.face; if (!f || !Array.isArray(f.at)) return null;
    const o = { box: [(f.width || 1) / 2, (f.height || 1) / 2, (f.thickness || 0.1) / 2], at: [...f.at] }, cl = (x, lo, hi) => Math.min(hi, Math.max(lo, r3(x)));
    return { obj: o, field: "at", caps: ["move", "size"], sync: () => { f.width = cl(o.box[0] * 2, 0.02, 40); f.height = cl(o.box[1] * 2, 0.02, 20); f.thickness = cl(o.box[2] * 2, 0.01, 2); f.at = o.at.map(r3); } };
  }
  else if (sel.sub === "shape") obj = it.body?.[sel.index]?.shape?.[sel.si];
  else obj = rowAt(sel.table, sel.index);
  if (!obj || typeof obj !== "object" || !sel.field || !Array.isArray(obj[sel.field])) return null;
  return { obj, field: sel.field };
}
// gizmo for the selected overlay: arrows to move a point; on a box shape also handles to size it (a cube on each face) and rotate it (a ring per axis)
S.gizmoMode = "move";
const boxRot = (sh) => new THREE.Matrix4().makeRotationFromEuler(new THREE.Euler(...(Array.isArray(sh.rot_deg) ? sh.rot_deg : [0, 0, 0]).map((d) => (d * Math.PI) / 180)));
// what the handles can do to the selected point: move always; size a box shape or the cut face; turn a box shape or a joint's axis
const capsOf = (t) => (!t ? [] : t.caps ? t.caps : shapeIsBox(t) ? ["move", "size", "rot"] : (S.selOverlay?.table === "joint" && Array.isArray(t.obj.axis)) || (S.selOverlay?.table === "plane" && Array.isArray(t.obj.normal)) ? ["move", "rot"] : ["move"]);
function shapeIsBox(t) { return t && Array.isArray(t.obj.box) && t.field === "at"; }
// While a pose is shown the selected point rides the body that carries it (a joint's pivot rides its parent), so the handles are drawn and dragged in that body's frame: the stored numbers stay the rest-pose ones.
let gframe = new THREE.Matrix4();
function gizmoOwner(sel) {
  if (!sel) return null;
  if (sel.table === "joint") return joints()[sel.index]?.parent || null;
  if (sel.table === "body") return bodies()[sel.index]?.name || null;
  if (sel.table === "pin") return bindOf(sel.part).body || null;
  if ((sel.table === "lamp" || sel.table === "exhaust") && rowAt(sel.table, sel.index)?.part) return bindOf(rowAt(sel.table, sel.index).part).body || null;
  if (sel.table === "plane") return (item().plane || [])[sel.index]?.parent || null;
  const r = rowAt(sel.table, sel.index); return r?.body || r?.edge?.body || null;
}
function placeGizmo(p) {
  const o = isPosed() ? gizmoOwner(S.selOverlay) : null;
  gframe = o ? bodyMat(o).clone() : new THREE.Matrix4();
  gizmo.matrixAutoUpdate = false;
  gizmo.matrix.copy(gframe).multiply(new THREE.Matrix4().makeTranslation(p[0], p[1], p[2])); gizmo.matrixWorldNeedsUpdate = true;
}
// the pointer ray in that frame, for the drag maths
const lrr = () => ({ ray: ray.ray.clone().applyMatrix4(gframe.clone().invert()) });
function buildGizmo() {
  gizmo.clear();
  const t = targetOf(S.selOverlay);
  if (!t) { paintTools(null); return; }
  placeGizmo(t.obj[t.field]);
  const mode = capsOf(t).includes(S.gizmoMode) ? S.gizmoMode : "move";
  paintTools(t);
  const COL = AXIS_COLORS, AX = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];
  if (mode === "move") {
    AX.forEach((d, i) => {
      const g = new THREE.Group();
      const mat = new THREE.MeshBasicMaterial({ color: COL[i], depthTest: false, transparent: true });
      const shaft = new THREE.Mesh(new THREE.CylinderGeometry(0.03, 0.03, 1, 8), mat); shaft.position.y = 0.5;
      const head = new THREE.Mesh(new THREE.ConeGeometry(0.1, 0.28, 12), mat); head.position.y = 1.14;
      g.add(shaft, head);
      g.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), new THREE.Vector3(...d));
      g.traverse((m) => { m.renderOrder = 10; m.userData = { kind: "move", axis: i }; });
      gizmo.add(g);
    });
  } else if (mode === "size") {
    const R = boxRot(t.obj);
    for (let i = 0; i < 3; i++) for (const sign of [1, -1]) {
      const dir = new THREE.Vector3(...AX[i]).applyMatrix4(R).multiplyScalar(sign);
      const g = new THREE.Group();
      g.position.copy(dir.clone().multiplyScalar(t.obj.box[i]));
      const m = new THREE.Mesh(new THREE.BoxGeometry(0.22, 0.22, 0.22), new THREE.MeshBasicMaterial({ color: COL[i], depthTest: false, transparent: true, opacity: 0.95 }));
      m.renderOrder = 10; m.userData = { kind: "size", axis: i, sign };
      g.add(m); gizmo.add(g);
    }
  } else if (mode === "rot") {
    AX.forEach((d, i) => {
      const g = new THREE.Group();
      const ring = new THREE.Mesh(new THREE.TorusGeometry(1.2, 0.035, 8, 64), new THREE.MeshBasicMaterial({ color: COL[i], depthTest: false, transparent: true, opacity: 0.9 }));
      g.add(ring);
      g.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), new THREE.Vector3(...d));
      ring.renderOrder = 10; ring.userData = { kind: "rot", axis: i };
      gizmo.add(g);
    });
  }
  $("#hud").textContent = mode === "move" ? "" : mode === "size" ? "drag a cube to move that face" : "drag a ring to turn the box about that axis";
}

// ---------------------------------------------------------------- pointer interaction
const ray = new THREE.Raycaster();
const ndc = new THREE.Vector2();
function setRay(ev) {
  const r = renderer.domElement.getBoundingClientRect();
  ndc.set(((ev.clientX - r.left) / r.width) * 2 - 1, -((ev.clientY - r.top) / r.height) * 2 + 1);
  ray.setFromCamera(ndc, camera);
}
let drag = null;
const cv = renderer.domElement;
cv.addEventListener("contextmenu", (e) => e.preventDefault());
cv.addEventListener("pointerdown", (ev) => {
  cv.setPointerCapture(ev.pointerId);
  setRay(ev);
  if (ev.button === 0 && gizmo.children.length) {
    const hit = ray.intersectObjects(gizmo.children, true)[0];
    if (hit) { startGizmoDrag(hit.object.userData); return; }
  }
  drag = { x: ev.clientX, y: ev.clientY, x0: ev.clientX, y0: ev.clientY, moved: false, mode: ev.button === 0 && (ev.ctrlKey || ev.metaKey) ? "marquee" : ev.button === 0 && !ev.shiftKey ? "orbit" : "pan", btn: ev.button, ctrl: ev.ctrlKey || ev.metaKey };
});
cv.addEventListener("pointermove", (ev) => {
  if (gdrag) { moveGizmoDrag(ev); return; }
  if (!drag) return;
  const dx = ev.clientX - drag.x, dy = ev.clientY - drag.y;
  if (Math.abs(dx) + Math.abs(dy) > 3) drag.moved = true;
  drag.x = ev.clientX; drag.y = ev.clientY;
  if (drag.mode === "marquee") { if (Math.abs(ev.clientX - drag.x0) + Math.abs(ev.clientY - drag.y0) > 5) { drag.moved = true; drawMarquee(drag, ev); } else drag.moved = false; return; }
  if (drag.mode === "orbit") { orbit.yaw -= dx * 0.006; orbit.pitch = Math.max(-1.5, Math.min(1.5, orbit.pitch + dy * 0.006)); }
  else {
    const k = orbit.dist * 0.0016;
    const right = new THREE.Vector3().setFromMatrixColumn(camera.matrix, 0), up = new THREE.Vector3().setFromMatrixColumn(camera.matrix, 1);
    orbit.target.addScaledVector(right, -dx * k).addScaledVector(up, dy * k);
  }
  redraw();
});
cv.addEventListener("pointerup", (ev) => {
  if (gdrag) { gdrag = null; S.snapGuide = null; changed(); if (S.pinsDirty) rescenePins(); renderPanel(true); return; }
  const d = drag; drag = null;
  if (d && d.mode === "marquee" && d.moved) { marqueeSelect(d, ev); return; }
  if (d && !d.moved && d.btn === 0) { setRay(ev); clickAt(d.ctrl); }
  if (d && !d.moved && d.btn === 2) { setRay(ev); viewportMenu(ev); }
});
cv.addEventListener("wheel", (ev) => { ev.preventDefault(); orbit.dist = Math.max(0.5, Math.min(400, orbit.dist * Math.exp(ev.deltaY * 0.0012))); redraw(); }, { passive: false });
addEventListener("keydown", (ev) => {
  if (/INPUT|TEXTAREA|SELECT/.test(document.activeElement?.tagName || "")) return;
  if (!ev.ctrlKey && !ev.metaKey && !ev.altKey) { const m = { w: "move", e: "size", r: "rot" }[ev.key.toLowerCase()]; if (m && capsOf(targetOf(S.selOverlay)).includes(m)) { setGizmoMode(m); return; } }
  if (!ev.ctrlKey && !ev.metaKey && ev.key.toLowerCase() === "h") { if (ev.altKey) showAll(); else if (ev.shiftKey) isolateSelected(); else if (S.sel.size) hideSelected(); return; }
  if (ev.key === "Delete" && removeSelShape()) { ev.preventDefault(); return; }
  if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "d" && duplicateSelShape()) { ev.preventDefault(); return; }
  if (ev.key === "f" || ev.key === "F") { S.sel.size ? frameBox(selectionBox()) : frameAll(); }
  if (ev.key === "Escape") { cancelPick(); S.selOverlay = null; S.sel.clear(); applyObjectStyles(); buildOverlays(); renderPanel(true); }
});

function clickAt(additive) {
  if (S.pick) {
    const hit = ray.intersectObjects([...objMeshes.values()].filter((m) => m.visible), false)[0];
    if (!hit) return;
    const p = [r3(hit.point.x), r3(hit.point.y), r3(hit.point.z)];
    const nrm = hit.face ? hit.face.normal.clone().transformDirection(hit.object.matrixWorld) : null;
    const pk = S.pick; cancelPick(); pk.cb(p, hit.object.userData.name, nrm); return;
  }
  if (S.jrMode) { // joints & rams only: nothing else in the viewport can be picked
    const o = ray.intersectObjects(olPick, false).find((h) => h.object.userData.table === "joint" || h.object.userData.rigRam);
    if (o) { const u = o.object.userData; if (u.rigRam) selectRigRam(u.rigRam, u.pin); else selectOverlay(u); }
    return;
  }
  // a point (tow eye, hitch, seat eye, joint pivot ...) wins over the collision boxes around it: a box or wheel volume is always nearer the camera than a point inside it
  const hits = ray.intersectObjects(olPick, false), o = hits.find((h) => { const u = h.object.userData; return u.sub !== "shape" && !u.vol && u.table !== "axle" && u.table !== "track_pair"; }) || hits[0];
  if (o) { if (o.object.userData.rigRam) selectRigRam(o.object.userData.rigRam, o.object.userData.pin); else selectOverlay(o.object.userData); return; }
  const m = ray.intersectObjects([...objMeshes.values()].filter((x) => x.visible), false)[0];
  if (m) {
    const n = m.object.userData.name;
    showHit(n, hitMaterial(m));
    if (additive) { S.sel.has(n) ? S.sel.delete(n) : S.sel.add(n); } else { S.sel = new Set([n]); }
    S.selOverlay = null;
  } else if (!additive) { S.sel.clear(); S.selOverlay = null; }
  applyObjectStyles(); buildOverlays(); renderPanel(true);
}
// a rig cylinder or pinned ram sits between the two bodies of one joint: pick that joint's ram (or the joint, when nothing drives it)
// a moved pin is written into the mesh by the server: draw the model again with it (the geometry does not move, only the part's origin)
async function rescenePins() {
  S.pinsDirty = false;
  try { await pushProjectNow(); await api("rescene", {}); await loadScene(); } catch (e) { toast(e.message, true); }
}
function resetPin(part) { delete (S.project.pins || {})[part]; if (!Object.keys(S.project.pins || {}).length) delete S.project.pins; changed(false); rescenePins().then(() => { renderPanel(true); }); }
function selectRigRam([a, b], pin) {
  const ba = bindOf(a).body, bb = bindOf(b).body;
  const ji = joints().findIndex((j) => (j.parent === ba && j.child === bb) || (j.parent === bb && j.child === ba));
  if (ji < 0) { if (pin && S.project.source.kind === "mesh") { S.osel = null; S.selOverlay = { table: "pin", index: 0, field: "v", adapter: "pin:" + pin, part: pin }; buildOverlays(); return; } toast("That cylinder does not span one joint of this item.", true); return; }
  const ri = (item().ram || []).findIndex((r) => r.joint === joints()[ji].name);
  S.sel.clear(); applyObjectStyles();
  selectItem(ri >= 0 ? "ram" : "joint", ri >= 0 ? ri : ji);
  if (pin && S.project.source.kind === "mesh") { S.selOverlay = { table: "pin", index: 0, field: "v", adapter: "pin:" + pin, part: pin }; buildOverlays(); toast(`Pin ${pin}: drag the arrows to move it (the part's geometry stays where it is).`); }
}
function selectOverlay(ud) {
  S.selOverlay = { table: ud.table, index: ud.index, sub: ud.sub, si: ud.si, field: ud.field, adapter: ud.adapter };
  S.osel = { table: ud.table, index: ud.index }; S.rtab = "props";
  S.sel.clear(); applyObjectStyles();
  buildOverlays(); renderTabs(); renderPanel();
  setTimeout(() => $("#panel .card.sel")?.scrollIntoView({ block: "nearest" }), 0);
  $("#hud").textContent = ud.label || "";
}
let gdrag = null;
function startGizmoDrag(ud) {
  const t = targetOf(S.selOverlay); if (!t) return;
  const kind = ud.kind || "move", axis = ud.axis, AX = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];
  if (kind === "move") {
    gdrag = { kind, axis, dir: new THREE.Vector3(...AX[axis]), start: new THREE.Vector3(...t.obj[t.field]), t0: null, t };
    gdrag.t0 = axisParam(gdrag, lrr());
  } else if (kind === "size") {
    const R = boxRot(t.obj), dir = new THREE.Vector3(...AX[axis]).applyMatrix4(R).multiplyScalar(ud.sign);
    const at0 = new THREE.Vector3(...t.obj.at), half0 = t.obj.box[axis];
    gdrag = { kind, axis, sign: ud.sign, dir, start: at0.clone().addScaledVector(dir, half0), at0, half0, t0: null, t };
    gdrag.t0 = axisParam(gdrag, lrr());
  } else {
    const c = new THREE.Vector3(...t.obj.at), n = new THREE.Vector3(...AX[axis]);
    const a = new THREE.Vector3(...AX[(axis + 1) % 3]), b = new THREE.Vector3(...AX[(axis + 2) % 3]);
    gdrag = { kind, axis, c, n, a, b, rot0: [...(t.obj.rot_deg || [0, 0, 0])], ang0: null, t, axisKey: S.selOverlay?.table === "plane" ? "normal" : "axis", axis0: S.selOverlay?.table === "joint" && Array.isArray(t.obj.axis) ? [...t.obj.axis] : S.selOverlay?.table === "plane" && Array.isArray(t.obj.normal) ? [...t.obj.normal] : null };
    gdrag.ang0 = ringAngle(gdrag, lrr());
  }
}
function ringAngle(g, rr) {
  const pl = new THREE.Plane().setFromNormalAndCoplanarPoint(g.n, g.c), p = new THREE.Vector3();
  if (!rr.ray.intersectPlane(pl, p)) return g.ang0 ?? 0;
  const v = p.sub(g.c);
  return Math.atan2(v.dot(g.b), v.dot(g.a));
}
function axisParam(g, rr) {
  // parameter along the axis line of the point closest to the mouse ray
  const d = g.dir, o = g.start, r0 = rr.ray.origin, rd = rr.ray.direction;
  const w = new THREE.Vector3().subVectors(o, r0);
  const b = d.dot(rd), dd = d.dot(w), e = rd.dot(w);
  const den = 1 - b * b;
  return Math.abs(den) < 1e-6 ? 0 : (b * e - dd) / den;
}
// ---- snapping a dragged shape (or point) to the faces, edges and centres of the other shapes, one axis at a time
// (three drags, one per axis, put a corner on a corner: Blender's vertex / edge snapping, for boxes)
S.snapShapes = localStorage.getItem("dt-snap-shapes") !== "0"; S.snapGuide = null;
function shapeAabb(sh) {
  const h = sh.box, at = sh.at, R = boxRot(sh), min = [Infinity, Infinity, Infinity], max = [-Infinity, -Infinity, -Infinity];
  for (let i = 0; i < 8; i++) { const v = new THREE.Vector3((i & 1 ? 1 : -1) * h[0], (i & 2 ? 1 : -1) * h[1], (i & 4 ? 1 : -1) * h[2]).applyMatrix4(R); for (let a = 0; a < 3; a++) { min[a] = Math.min(min[a], at[a] + v.getComponent(a)); max[a] = Math.max(max[a], at[a] + v.getComponent(a)); } }
  return { min, max };
}
function snapCandidates(axis, self) {
  const out = [];
  for (const b of item().body || []) (b.shape || []).forEach((sh, i) => {
    if (sh === self || !Array.isArray(sh.box) || !Array.isArray(sh.at)) return;
    const bb = shapeAabb(sh), nm = `${b.name} box ${i + 1}`;
    out.push({ v: bb.min[axis], label: nm + " (low face)" }, { v: bb.max[axis], label: nm + " (high face)" }, { v: (bb.min[axis] + bb.max[axis]) / 2, label: nm + " (centre)" });
  });
  return out;
}
function nearestSnap(mine, cands, thr) {
  let best = null;
  for (const p of mine) for (const c of cands) { const d = c.v - p; if (Math.abs(d) <= thr && (!best || Math.abs(d) < Math.abs(best.d))) best = { d, c }; }
  return best;
}
const snapThreshold = () => Math.max(0.02, orbit.dist * 0.009);
const snapActive = (ev) => S.snapShapes !== !!ev.altKey; // Alt flips it for the drag
function moveGizmoDrag(ev) {
  setRay(ev);
  const g = gdrag, obj = g.t.obj, lbl = $("#hud");
  if (g.kind === "move") {
    const delta = axisParam(g, lrr()) - g.t0;
    const v = g.start.clone().addScaledVector(g.dir, delta);
    const snap = ev.shiftKey ? 0.1 : 0.005, q = (x) => r3(Math.round(x / snap) * snap);
    const arr = obj[g.t.field];
    arr[0] = q(v.x); arr[1] = q(v.y); arr[2] = q(v.z);
    let note = ""; S.snapGuide = null;
    if (snapActive(ev)) {
      // the box's own faces and centre (or the point itself) against the other shapes' faces, edges and centres on this axis
      const isBox = Array.isArray(obj.box) && g.t.field === "at", a = g.axis, c = v.getComponent(a);
      const mine = isBox ? (() => { const tmp = { box: obj.box, at: [arr[0], arr[1], arr[2]], rot_deg: obj.rot_deg }; const bb = shapeAabb(tmp); return [bb.min[a], (bb.min[a] + bb.max[a]) / 2, bb.max[a]]; })() : [c];
      const hit = nearestSnap(mine, snapCandidates(a, isBox ? obj : null), snapThreshold());
      if (hit) { arr[a] = r3(arr[a] + hit.d); S.snapGuide = { axis: a, v: hit.c.v }; note = `  · snapped to ${hit.c.label}`; }
    }
    if (g.t.sync) g.t.sync();
    placeGizmo(arr);
    lbl.textContent = `${arr.join(", ")}${note}`;
  } else if (g.kind === "size") {
    const snap = ev.shiftKey ? 0.1 : 0.005; let delta = axisParam(g, lrr()) - g.t0, note = ""; S.snapGuide = null;
    if (snapActive(ev) && !obj.rot_deg) {
      // the dragged face against the other shapes' faces, edges and centres
      const a = g.axis, face = g.start.getComponent(a) + delta * g.dir.getComponent(a), hit = nearestSnap([face], snapCandidates(a, obj), snapThreshold());
      if (hit) { delta += (hit.d) * g.dir.getComponent(a); S.snapGuide = { axis: a, v: hit.c.v }; note = `  · face snapped to ${hit.c.label}`; }
    }
    // the dragged face moves; the opposite face stays where it was
    const snapped = !!S.snapGuide, half = Math.min(20, Math.max(0.01, snapped ? r3(g.half0 + delta / 2) : r3(Math.round((g.half0 + delta / 2) / snap) * snap)));
    const shift = (half - g.half0);
    const at = g.at0.clone().addScaledVector(g.dir, shift);
    obj.box[g.axis] = r3(half); obj.at = [r3(at.x), r3(at.y), r3(at.z)]; if (g.t.sync) g.t.sync();
    lbl.textContent = `box ${obj.box.join(" × ")} at ${obj.at.join(", ")}${note}`;
  } else if (g.axis0) {
    // a joint's axis turned about the ring's world axis; Shift snaps to 15 degrees
    const snap = ev.shiftKey ? 15 : 1;
    let d = ((ringAngle(g, lrr()) - g.ang0) * 180) / Math.PI; d = Math.round(d / snap) * snap;
    const v = new THREE.Vector3(...g.axis0).applyAxisAngle(g.n, (d * Math.PI) / 180).normalize();
    obj[g.axisKey] = [r3(v.x), r3(v.y), r3(v.z)].map((x) => (Math.abs(x) < 1e-6 ? 0 : x));
    lbl.textContent = `${g.axisKey} ${obj[g.axisKey].join(", ")}`;
  } else {
    const snap = ev.shiftKey ? 15 : 1;
    let d = ((ringAngle(g, lrr()) - g.ang0) * 180) / Math.PI;
    const rot = [...g.rot0]; rot[g.axis] = Math.round(((g.rot0[g.axis] || 0) + d) / snap) * snap;
    rot[g.axis] = ((((rot[g.axis] + 360) % 720) + 720) % 720) - 360; // keep within -360..360
    obj.rot_deg = rot.map((x) => r3(x));
    if (obj.rot_deg.every((x) => x === 0)) delete obj.rot_deg;
    lbl.textContent = `rot_deg ${(obj.rot_deg || [0, 0, 0]).join(", ")}`;
  }
  buildOverlays();
  if (g.kind !== "move") buildGizmoKeep();
}
// the size and rotate handles follow the box as it changes: rebuild them without losing the drag
function buildGizmoKeep() { const keep = gdrag; buildGizmo(); gdrag = keep; }
function cancelPick() { S.pick = null; $("#pickhint").hidden = true; cv.style.cursor = ""; }
function startPick(label, cb) {
  S.pick = { cb }; $("#pickhint").hidden = false; $("#pickhint").textContent = `Click the model to place: ${label} (Esc cancels)`; cv.style.cursor = "crosshair";
}

// ---------------------------------------------------------------- generic forms from the schema
const specOf = (table, child) => child ? S.schema.tables[table].children[child] : S.schema.tables[table];
// every unit row of the item by name (what a signal "unit.output" names), and the table it is in
function unitRows() {
  const out = [];
  for (const t of S.schema.unitTables) for (const r of item()[t] || []) if (r.name) out.push({ table: t, name: r.name, row: r });
  return out;
}
function signalList() {
  const sigs = [];
  for (const u of unitRows()) {
    const outs = [...(S.schema.outputs[u.table] || [])];
    if (u.table === "control" && u.row.kind === "select") outs.push("position");
    for (const o of outs) sigs.push(`${u.name}.${o}`);
  }
  return sigs;
}
// ---- the game build a vehicle is for: "staging2" (the newest: everything) or "stable" (without what the newer README added; see schema.json "branches")
const branchOf = () => (S.project && S.project.branch === "stable" ? "stable" : "staging2");
// the game's public build reads everything the newest one does: when the two profiles lack nothing, there is no build to choose and the pickers stay out of the way
const buildsDiffer = () => ["stable", "staging2"].some((b) => { const p = S.schema?.branches?.[b] || {}; return (p.missingTables || []).length || Object.keys(p.missingKeys || {}).length || Object.keys(p.maxRows || {}).length; });
const branchProfile = () => (S.schema && S.schema.branches && S.schema.branches[branchOf()]) || {};
const tableLacks = (t) => (branchProfile().missingTables || []).includes(t);
const keyLacks = (path, key) => { const m = (branchProfile().missingKeys || {})[path]; return !!m && (m.includes(key) || m.includes("*")); };
const maxRowsOf = (t, spec) => (branchProfile().maxRows || {})[t] ?? spec.max;
const STABLE_NOTE = "Not in the stable build: only staging2 reads it. Set the game build under Mod Info to use it.";
function defaults(spec) {
  const o = {};
  for (const f of spec.fields) {
    if (!f.req) continue;
    if (f.default !== undefined) o[f.key] = clone(f.default);
    else if (f.type === "ref") { const opts = refOptions(f.ref); if (opts.length) o[f.key] = opts[0]; else o[f.key] = ""; }
    else if (f.type === "str" || f.type === "id") o[f.key] = "";
    else if (f.type === "signal") o[f.key] = signalList().find((s) => s.endsWith(".value")) || 0;
    else if (f.type === "num" || f.type === "int") o[f.key] = f.min ?? 0;
    else if (f.type === "vec3") o[f.key] = [0, 0, 0];
    else if (f.type === "strlist") o[f.key] = [];
  }
  return o;
}
function uniqueId(base, taken) {
  const stem = String(base).replace(/_?\d+$/, "") || "item";
  for (let n = 2; ; n++) if (!taken.includes(stem + n)) return stem + n;
}
const takenNames = () => unitRows().map((u) => u.name);
function refOptions(kind) {
  const names = (t, f) => (item()[t] || []).filter(f || (() => true)).map((x) => x.name);
  switch (kind) {
    case "body": return bodies().map((b) => b.name);
    case "part": return partNames();
    case "seat": case "engine": case "pump": case "track_pair": case "grade_hold": case "screen": return names(kind);
    case "axle": case "container": return names(kind);
    case "joint": return (item().joint || []).map((j) => j.name);
    case "ram": return names("ram");
    case "toggle": return names("control", (c) => c.kind === "toggle");
    case "hold": return names("control", (c) => c.kind === "hold");
    default: return [];
  }
}
let dlN = 0;
function range(f, v) {
  if (typeof v !== "number") return true;
  if (f.min !== undefined && v < f.min) return false;
  if (f.max !== undefined && v > f.max) return false;
  return true;
}
function fieldRow(f, obj, onChange, ctx = {}) {
  const opt = !f.req;
  const lab = el("label", { class: f.req ? "req" : "", title: f.help || "" }, f.key);
  const row = el("div", { class: "row" }, lab);
  const set = (v) => { if (v === undefined) delete obj[f.key]; else obj[f.key] = v; onChange(f.key); };
  const cur = obj[f.key];
  const wrap = el("div", { class: "f" });
  const num = (v, i) => {
    const inp = el("input", { type: "number", step: f.step || "any", value: v ?? "", placeholder: f.type === "vec3" ? "xyz"[i] : f.default !== undefined && !Array.isArray(f.default) ? String(f.default) : "" });
    if (v !== undefined && v !== "" && !range(f, v)) inp.classList.add("bad");
    return inp;
  };
  if (f.type === "num" || f.type === "int") {
    const inp = num(cur);
    inp.addEventListener("input", () => { const v = inp.value === "" ? undefined : Number(inp.value); inp.classList.toggle("bad", v !== undefined && !range(f, v)); set(f.type === "int" && v !== undefined ? Math.round(v) : v); });
    wrap.append(inp);
  } else if (f.type === "vec3") {
    const vals = Array.isArray(cur) ? cur : [undefined, undefined, undefined];
    const ins = [0, 1, 2].map((i) => num(vals[i], i));
    ins.forEach((inp, i) => inp.addEventListener("input", () => {
      const a = Array.isArray(obj[f.key]) ? obj[f.key].slice() : [0, 0, 0];
      a[i] = inp.value === "" ? 0 : Number(inp.value);
      inp.classList.toggle("bad", !range(f, a[i]));
      set(a);
    }));
    wrap.append(...ins);
    // a click on the model: the point in the item's rest frame, the body that carries the part you clicked, and for a tow point the side the surface faces
    const placed = (p, objName, nrm) => {
      let q = p;
      if ((f.key === "at" || f.key === "eye") && typeof obj.body === "string" && objName) {
        const b = objBody(objName);
        if (b) { obj.body = b; const v = restPoint(p, objName); q = [r3(v.x), r3(v.y), r3(v.z)]; }
        if (ctx.table === "recovery" && nrm) {
          const inv = bodyMat(b).clone().invert(), n = nrm.clone().transformDirection(inv);
          if (Math.max(Math.abs(n.x), Math.abs(n.z)) > 0.4) obj.side = Math.abs(n.z) >= Math.abs(n.x) ? (n.z > 0 ? "front" : "rear") : (n.x > 0 ? "left" : "right");
        }
      }
      set(q); renderPanel(true);
    };
    if (ctx.pick !== false) wrap.append(el("button", { class: "small", title: "Click a point on the model", onclick: () => startPick(`${ctx.label || f.key}`, (p, objName, nrm) => placed(p, objName, nrm)) }, "⌖"));
  } else if (f.type === "bool") {
    const cb = el("input", { type: "checkbox", checked: cur === true || (cur === undefined && f.default === true) });
    cb.addEventListener("change", () => set(cb.checked ? true : (f.default === true ? false : undefined)));
    wrap.append(cb);
  } else if (f.type === "enum") {
    const sel = el("select", {}, el("option", { value: "" }, opt ? "(default)" : ""), ...f.enum.map((o) => el("option", { value: o, selected: cur === o }, o)));
    sel.addEventListener("change", () => set(sel.value === "" ? undefined : sel.value));
    wrap.append(sel);
  } else if (f.type === "ref") {
    const opts = refOptions(f.ref);
    const list = cur && !opts.includes(cur) ? [cur, ...opts] : opts;
    const sel = el("select", {}, el("option", { value: "" }, opt ? "(none)" : "—"), ...list.map((o) => el("option", { value: o, selected: cur === o }, o)));
    if (cur && !opts.includes(cur)) sel.classList.add("bad");
    sel.addEventListener("change", () => set(sel.value === "" ? undefined : sel.value));
    wrap.append(sel);
  } else if (f.type === "strs2") {
    const a = Array.isArray(cur) ? cur : ["", ""];
    const i0 = el("input", { type: "text", value: a[0] }), i1 = el("input", { type: "text", value: a[1] });
    const up = () => set(i0.value || i1.value ? [i0.value, i1.value] : undefined);
    i0.addEventListener("input", up); i1.addEventListener("input", up);
    wrap.append(i0, i1);
  } else if (f.type === "strlist") {
    // a list of names: one box each, add / remove / reorder, with the model's parts (or the named kind of row) offered
    const opts = f.options ? f.options : f.ref ? refOptions(f.ref) : partNames(), id = "dl" + ++dlN, list = Array.isArray(cur) ? [...cur] : [], box = el("div", { class: "slist" });
    const commit = () => { const v = list.filter((x) => x !== ""); set(v.length || f.req ? v : undefined); };
    const draw = () => {
      box.textContent = "";
      list.forEach((v, i) => {
        const inp = el("input", { type: "text", value: v, list: id, placeholder: f.ref ? f.ref + " name" : "part name or the start of one", spellcheck: false });
        if ((f.ref || f.options) && v && !opts.includes(v)) inp.classList.add("bad");
        inp.addEventListener("input", () => { list[i] = inp.value.trim(); if (f.ref || f.options) inp.classList.toggle("bad", !!list[i] && !opts.includes(list[i])); commit(); });
        const mv = (d) => () => { [list[i + d], list[i]] = [list[i], list[i + d]]; commit(); draw(); };
        box.append(el("div", { class: "srow" }, inp, el("button", { class: "small", title: "Move up", disabled: i === 0, onclick: mv(-1) }, "↑"), el("button", { class: "small", title: "Move down", disabled: i === list.length - 1, onclick: mv(1) }, "↓"),
          el("button", { class: "small danger", title: "Remove", onclick: () => { list.splice(i, 1); commit(); draw(); } }, "✕")));
      });
      const full = f.items && list.length >= f.items;
      box.append(el("div", { class: "srow" }, el("button", { class: "small", disabled: full, title: full ? "At most " + f.items : "Add one", onclick: () => { list.push(""); draw(); box.querySelector(".srow:nth-last-child(2) input")?.focus(); } }, "+ add"),
        el("span", { class: "dim" }, list.length ? `${list.length}${f.items ? " of at most " + f.items : ""}` : "none yet")));
    };
    draw(); wrap.append(box, el("datalist", { id }, ...opts.map((o) => el("option", { value: o }))));
  } else if (f.type === "any") {
    // JSON is not shown in the form: a short summary, and the script editor opens on the data
    if (ctx.table === "control" && ["key", "pad", "stick"].includes(f.key)) {
      // bindings: shown as written, edited by pressing the keys in the Controls window
      wrap.append(el("span", { class: "jsum", title: f.help || "" }, bindingText(cur)), el("button", { class: "small", title: "Set this binding by pressing the key, button or stick, in the Controls window", onclick: () => openControls(obj.name) }, "Edit…"));
    } else
    wrap.append(el("span", { class: "jsum", title: f.help || "" }, jsonSummary(cur)), el("button", { class: "small", title: "Edit this in the script editor, with line numbers and colouring", onclick: () => { if (obj[f.key] === undefined) { obj[f.key] = /^\s*\[/.test(f.help || "") ? [] : {}; onChange(f.key); } openDataField(obj, f.key); } }, "Edit…"));
  } else if (f.type === "signal") {
    const id = "dl" + ++dlN;
    const inp = el("input", { type: "text", value: cur ?? "", list: id, placeholder: "unit.output or a number" });
    inp.addEventListener("input", () => { const t = inp.value.trim(); set(t === "" ? undefined : (isFinite(Number(t)) ? Number(t) : t)); inp.classList.toggle("bad", typeof obj[f.key] === "string" && !signalList().includes(obj[f.key])); });
    if (typeof cur === "string" && !signalList().includes(cur)) inp.classList.add("bad");
    wrap.append(inp, el("datalist", { id }, ...signalList().map((o) => el("option", { value: o }))));
  } else { // str
    const inp = el("input", { type: "text", value: cur ?? "" });
    inp.addEventListener("input", () => set(inp.value === "" && opt ? undefined : inp.value));
    wrap.append(inp);
  }
  row.append(wrap, el("span", { class: "u" }, f.unit || ""));
  if (opt && cur !== undefined && !ctx.noRemove) row.append(el("button", { class: "small", title: "Remove this key", onclick: () => { delete obj[f.key]; onChange(f.key); renderPanel(true); } }, "×"));
  return row;
}
// show required + set keys; the rest behind an "add key" selector
function formFor(spec, obj, onChange, ctx = {}) {
  const box = el("div");
  const fields = spec.fields;
  const shown = fields.filter((f) => f.req || obj[f.key] !== undefined);
  for (const f of shown) box.append(fieldRow(f, obj, onChange, ctx), f.help && f.req ? el("div", { class: "help" }, f.help) : null);
  const rest = fields.filter((f) => !shown.includes(f) && !(ctx.table && keyLacks(ctx.table, f.key)));
  if (rest.length) {
    const sel = el("select", {}, el("option", { value: "" }, "+ add key…"), ...rest.map((f) => el("option", { value: f.key }, f.key + (f.help ? ` — ${f.help}` : ""))));
    sel.addEventListener("change", () => {
      const f = fields.find((x) => x.key === sel.value); if (!f) return;
      obj[f.key] = f.default !== undefined ? clone(f.default) : f.type === "bool" ? true : f.type === "vec3" ? [0, 0, 0] : f.type === "str" ? "" : f.type === "enum" ? f.enum[0] : f.type === "strs2" ? ["", ""] : f.type === "strlist" ? [] : f.type === "any" ? {} : 0;
      onChange(f.key); renderPanel(true);
    });
    box.append(el("div", { class: "row" }, sel));
  }
  return box;
}
function card(title, bodyEl, { sel, onSelect, actions = [], collapsed } = {}) {
  const hd = el("div", { class: "hd", onclick: (e) => { if (e.target.closest("button")) return; onSelect && onSelect(); c.classList.toggle("collapsed"); } }, el("span", { class: "t" }, title), ...actions);
  const c = el("div", { class: "card" + (sel ? " sel" : "") + (collapsed ? " collapsed" : "") }, hd, el("div", { class: "bd" }, bodyEl));
  return c;
}
// axle names in the order a road drive expects: bodies as listed, and each body's axles as listed
function roadAxleOrder() { const ax = item().axle || []; return bodies().flatMap((b) => ax.filter((a) => a.body === b.name).map((a) => a.name)); }
function arraySection(table, { child, parentObj, parentIndex, titleOf, extra, only } = {}) {
  const spec = specOf(table, child);
  const arr = child ? parentObj[child] || [] : item()[table] || []; // not stored until a row is added: an empty list is not a valid value
  const root = el("div");
  const lacks = !child && tableLacks(table), cap = child ? spec.max : maxRowsOf(table, spec), full = cap != null && arr.length >= cap;
  const head = el("h3", {}, spec.title, el("span", { class: "sp" }), el("button", { class: "small", disabled: lacks || full, title: lacks ? STABLE_NOTE : full ? `At most ${cap}${!child && maxRowsOf(table, spec) !== spec.max ? " on the stable build" : ""}` : "Add one", onclick: () => {
    const o = defaults(spec);
    const bn = bodies();
    const uname = (base) => uniqueId(base, takenNames());
    if (table === "body" && !child) { o.name = uniqueId("body", arr.map((x) => x.name)); o.mass = 1000; o.center_of_mass = [0, 1, 0]; o.shape = [{ box: [1, 1, 1], at: [0, 1, 0] }]; if (arr.length) delete o.origin; }
    if (child === "shape") { o.box = [1, 0.5, 1]; o.at = clone(parentObj.center_of_mass || [0, 1, 0]); }
    if (child === "axes") { o.name = uniqueId("axis", arr.map((x) => x.name)); o.axis = [0, 1, 0]; o.min_deg = -20; o.max_deg = 20; }
    if (table === "joint") { o.name = uniqueId("joint", joints().map((x) => x.name)); o.kind = "hinge"; o.parent = bn[0]?.name; o.child = bn.find((b) => !joints().some((j) => j.child === b.name) && b !== bn[0])?.name || bn[1]?.name; o.at = [0, 1, 0]; o.axis = [1, 0, 0]; o.min_deg = -30; o.max_deg = 30; }
    if (table === "seat") { o.name = "seat"; o.body = bn[0]?.name; o.eye = [0.4, 2, 1]; }
    if (table === "engine") { o.name = "engine"; o.seat = item().seat?.[0]?.name || ""; o.power = 150000; }
    if (table === "pump") { o.name = "pump"; o.engine = item().engine?.[0]?.name || ""; }
    if (table === "ram") { o.name = uname("ram"); o.joint = joints()[0]?.name || ""; o.rate_deg = 20; o.relief = 100000; }
    if (table === "track_pair") { o.name = "tracks"; o.x = 1; o.axle_y = 0.4; o.stations = 5; o.spacing = 0.5; o.radius = 0.3; o.width = 0.5; }
    if (table === "hydrostatic_drive") { o.name = "drive"; o.engine = item().engine?.[0]?.name || ""; o.tracks = item().track_pair?.[0]?.name || ""; o.left = "travel.left"; o.right = "travel.right"; o.rimpull = 100000; o.top_speed = 5; }
    if (table === "filter") { o.name = uname("travel"); o.throttle = "throttle.value"; o.steer = "steer.value"; }
    if (table === "control") { o.name = uname("ctrl"); o.label = "Control"; o.kind = "axis"; }
    if (table === "axle") { const last = arr[arr.length - 1]; o.name = uniqueId("axle", arr.map((x) => x.name)); o.body = last?.body || bn[0]?.name; o.z = last ? r3(last.z - 1.5) : 0; o.y = last?.y ?? 0.8; o.track = last?.track ?? 2; if (last?.mount) o.mount = last.mount; }
    if (table === "bogie") { const ax = item().axle || []; o.name = uniqueId("bogie", arr.map((x) => x.name)); o.axles = ax.slice(-2).map((a) => a.name); o.pitch_max_deg = 20; o.rate = 0.6; }
    if (table === "wheel_drive") { o.name = "drive"; o.engine = item().engine?.[0]?.name || ""; o.axles = (item().axle || []).map((a) => a.name); o.throttle = "throttle.value"; o.brake = signalList().find((s) => s === "brake.value") || undefined; o.rimpull = 100000; o.top_speed = 12; if (o.brake === undefined) delete o.brake; }
    if (table === "road_drive") {
      o.name = "drive"; o.engine = item().engine?.[0]?.name || ""; o.axles = roadAxleOrder().slice(0, 2); o.throttle = "throttle.value";
      for (const k of ["brake", "park", "steer"]) { const sg = signalList().find((x) => x === k + ".value"); if (sg) o[k] = sg; }
      const e = item().engine?.[0]; if (e && (e.power !== undefined || e.governor)) { delete e.power; delete e.governor; toast("An engine on a road drive has no power or governor: removed them from the engine."); }
    }
    if (table === "passenger_seat") { o.body = item().seat?.[0]?.body || bn[0]?.name; o.at = [-0.45, 0.2, 0.8]; }
    if (table === "steer") { const j = joints().find((x) => x.kind === "articulation"); const m = (j?.axes || []).find((a) => a.hz); o.name = uniqueId("steering", arr.map((x) => x.name)); o.joint = j && m ? `${j.name}.${m.name}` : ""; o.engine = item().engine?.[0]?.name; o.ask = signalList().find((s) => s === "steer.value"); if (!o.ask) delete o.ask; o.torque = 250000; o.rate_deg = 30; }
    if (table === "roll_spring") { const j = joints().find((x) => x.kind === "articulation"); const f = (j?.axes || []).find((a) => !a.hz); o.name = uniqueId("roll_spring", arr.map((x) => x.name)); o.joint = j && f ? `${j.name}.${f.name}` : ""; o.body = bn[0]?.name; o.axle = item().axle?.[0]?.name || ""; o.k = 10; o.from_deg = 0.5; o.to_deg = 3; o.max = 0.3; }
    if (table === "container") { o.name = "bed"; o.body = bn.find((b) => (b.shape || []).some((s) => s.hopper))?.name || bn[0]?.name; o.crown = 1; o.load_rise = 0.5; }
    if (table === "tailgate") { o.name = "tailgate"; o.container = item().container?.[0]?.name || ""; o.pivot = [0, 1, -3]; o.foot = [0, 0.5, -4]; o.bend = [0, 0.8, -4]; o.top = [0, 1.4, -3.7]; o.half_width = 1; o.thickness = 0.06; o.chain_eye = [1, 1, -3]; o.chain_slack = 0.3; o.chain_anchor = { body: bn[0]?.name, at: [0.6, 0.2, -2.5] }; }
    if (table === "joint" && false) {}
    if (table === "hitch") { o.name = "hitch"; o.body = bn[0]?.name; o.at = [0, 0.6, -2]; o.couple = (item().control || []).find((c) => c.kind === "press") ? item().control.find((c) => c.kind === "press").name + ".value" : 0; o.brake = signalList().find((s) => s.endsWith(".brake")) || 0; }
    if (table === "recovery") { o.body = bn[0]?.name; o.side = "front"; o.at = [0, 0.6, 0]; }
    if (table === "grade_hold") { o.name = "hold"; o.body = bn[0]?.name; o.edge = { body: bn[0]?.name, across: [1, 0, 0], width: 2 }; o.engine = item().engine?.[0]?.name || ""; }
    if (child) { if (!parentObj[child]) parentObj[child] = arr; } else if (!item()[table]) item()[table] = arr;
    arr.push(o); changed(); renderPanel(true);
  } }, "+ Add"));
  if (only == null) root.append(head);
  if (lacks && only == null) root.append(el("div", { class: "note warn" }, STABLE_NOTE));
  if (extra) root.append(extra);
  arr.forEach((e, i) => {
    if (only != null && i !== only) return;
    const sub = child ? { sub: child, si: i } : {};
    const selected = S.selOverlay && S.selOverlay.table === table && S.selOverlay.index === (child ? parentIndex : i) && (child ? S.selOverlay.sub === child && S.selOverlay.si === i : true);
    const body = el("div");
    body.append(formFor(spec, e, () => changed(), { label: `${table} ${i + 1}`, table: child ? `${table}.${child}` : table }));
    for (const ck of Object.keys(spec.children || {})) {
      if (spec.children[ck].array) body.append(arraySection(table, { child: ck, parentObj: e, parentIndex: i }));
      else {
        const cs = spec.children[ck];
        const ckLacks = keyLacks(`${table}.${ck}`, "*");
        if (e[ck]) body.append(el("h3", {}, cs.title, el("span", { class: "sp" }), el("button", { class: "small danger", onclick: () => { delete e[ck]; changed(); renderPanel(true); } }, "remove")), ckLacks ? el("div", { class: "note warn" }, STABLE_NOTE) : null, formFor(cs, e[ck], () => changed(), { table: `${table}.${ck}` }));
        else body.append(el("div", { class: "row" }, el("button", { class: "small", disabled: ckLacks, title: ckLacks ? STABLE_NOTE : "", onclick: () => { e[ck] = defaults(cs); changed(); renderPanel(true); } }, "+ " + cs.title)));
      }
    }
    const title = (titleOf ? titleOf(e, i) : e.name || e.id || `${spec.title} ${i + 1}`);
    arr.length;
    root.append(card(title, body, {
      sel: selected,
      collapsed: only == null && arr.length > 3 && !selected,
      onSelect: () => { S.selOverlay = { table, index: child ? parentIndex : i, ...sub, field: child ? "at" : ({ body: "center_of_mass", seat: "eye" }[table] || "at") }; buildOverlays(); },
      actions: [
        el("button", { class: "small", title: "Duplicate", onclick: () => { const c = clone(e); for (const k of ["name", "id"]) if (c[k]) c[k] = uniqueId(c[k], arr.map((x) => x[k])); arr.splice(i + 1, 0, c); changed(); renderPanel(true); } }, "⧉"),
        el("button", { class: "small danger", title: "Remove", onclick: () => { arr.splice(i, 1); if (!arr.length) { if (child) delete parentObj[child]; else delete item()[table]; } S.selOverlay = null; changed(); renderPanel(true); } }, "✕"),
      ],
    }));
  });
  if (!arr.length && only == null) root.append(el("div", { class: "help" }, "none yet"));
  return root;
}
function singleSection(table, label) {
  const spec = specOf(table), root = el("div");
  const o = item()[table];
  root.append(el("h3", {}, label || spec.title, el("span", { class: "sp" }),
    o ? el("button", { class: "small danger", onclick: () => { delete item()[table]; changed(); renderPanel(true); } }, "remove") : el("button", { class: "small", disabled: tableLacks(table), title: tableLacks(table) ? STABLE_NOTE : "", onclick: () => {
      const d = defaults(spec);
      if (table === "model") d.file = (S.project.itemId || "vehicle") + ".mesh";
      if (table === "wipers") Object.assign(d, { sweep_deg: 60, period_s: 1.3 });
      if (table === "deck") d.body = bodies()[0]?.name || "";
      if (table === "winch") { Object.assign(d, { mount: [0, 0.4, (item().body?.[0]?.shape?.[0]?.box?.[2] ?? 2) + 0.1], remote_mount: [1, 0.55, 0.2] }); const l = (item().control || []).find((c) => c.kind === "axis" && /winch/i.test(c.name)); if (l) d.lever = l.name + ".value"; }
      if (table === "exhaust") Object.assign(d, { part: partNames()[0] || "", at: [0, 0, 0], aim: [0, 1, 0] });
      item()[table] = d; if (table === "winch") { S.selOverlay = { table, index: 0, field: "mount" }; S.osel = { table, index: 0 }; }
      changed(); renderPanel(true);
    } }, "+ Add")));
  if (table === "winch" && o) root.append(el("div", { class: "row" }, el("button", { class: "small", title: "Select the winch in the viewport", onclick: () => { selectItem("winch", 0); } }, "Show in the viewport"), el("span", { class: "dim" }, "orange: fairlead and hook · blue: remote")));
  if (tableLacks(table)) root.append(el("div", { class: "note warn" }, STABLE_NOTE));
  if (!o) { root.append(el("div", { class: "help" }, spec.help || "not used")); return root; }
  if (spec.free) {
    root.append(el("div", { class: "row" }, el("span", { class: "jsum" }, jsonSummary(o)), el("button", { class: "small", title: "Edit in the script editor", onclick: () => openDataField(item(), table) }, "Edit…")), el("div", { class: "help" }, spec.help || ""));
  } else root.append(formFor(spec, o, () => changed(), { label: spec.title, table }));
  return root;
}

// ---------------------------------------------------------------- signal graph: which unit feeds which
const GRAPH_COL = { control: 0, filter: 1, hydrostatic_drive: 2, wheel_drive: 2, road_drive: 2, steer: 2, roll_spring: 3, container: 3, tailgate: 3, bed_voice: 4, jolt_voice: 4, drive_voice: 4, ram: 2, hitch: 2, grade_hold: 2, joint: 3, pump: 3, engine: 3, seat: 3, track_pair: 3,
                    engine_voice: 4, pump_voice: 4, track_voice: 4, klonk: 4, horn: 4, screen: 4, light_bar: 4, driver: 4 };
const GRAPH_COLOR = { control: "#5aa7ff", wheel_drive: "#4fb89a", road_drive: "#3fc9b0", steer: "#e08f5f", roll_spring: "#b0a070", container: "#c9a066", tailgate: "#c9a066", filter: "#56d4dd", hydrostatic_drive: "#6fcf8f", ram: "#c678dd", hitch: "#66e0a3", grade_hold: "#d0d05a", joint: "#8a7aa8", pump: "#f2a33a", engine: "#ff6b6b", seat: "#ffe066", track_pair: "#4fb89a" };
const GRAPH_TAB = { control: "controls", filter: "controls", wheel_drive: "drive", road_drive: "drive", steer: "joints", roll_spring: "joints", container: "extras", tailgate: "extras", joint: "joints", ram: "joints", pump: "joints", seat: "drive", engine: "drive", track_pair: "drive", hydrostatic_drive: "drive", hitch: "drive", grade_hold: "drive" };
// every connection the item makes: [source node key, target node key, label, kind]; kind is "signal" (a unit.output read), "ref" (a named link), or "bad" (names nothing)
function graphModel() {
  const it = item(), sch = S.schema;
  const nodes = new Map(), edges = [], problems = [];
  const addNode = (table, name, label, i) => { const key = `${table}:${name}`; if (!nodes.has(key)) nodes.set(key, { key, table, name, label: label || name, col: GRAPH_COL[table] ?? 4, order: i ?? 0 }); return key; };
  const unitKeys = new Map(); // unit name -> node key
  let ord = 0;
  for (const t of Object.keys(GRAPH_COL)) {
    if (t === "joint") { (it.joint || []).forEach((j) => addNode("joint", j.name, `${j.name} (${j.kind})`, ord++)); continue; }
    (it[t] || []).forEach((r, i) => { const n = r.name || (t + (i ? i + 1 : "")); const k = addNode(t, n, r.name ? `${n}` : t, ord++); if (sch.unitTables.includes(t) && r.name) unitKeys.set(r.name, k); });
  }
  const sigFrom = (sig, targetKey, label) => {
    if (typeof sig !== "string") return;
    const [u, o] = sig.split(".");
    const src = unitKeys.get(u);
    const tab = src && nodes.get(src).table;
    let outs = src ? [...(sch.outputs[tab] || [])] : [];
    if (tab === "control" && (item().control || []).find((c) => c.name === u)?.kind === "select") outs.push("position");
    if (!src) { const g = addNode("missing", u || sig, `${u || sig}?`, 999); nodes.get(g).col = 0; edges.push([g, targetKey, `${o || "?"} → ${label}`, "bad", label]); problems.push(`${label} = "${sig}": no unit is called '${u}'`); return; }
    if (!outs.includes(o)) { edges.push([src, targetKey, `${o || "?"} → ${label}`, "bad", label]); problems.push(`${label} = "${sig}": ${nodes.get(src).name} has no output '${o}' (it has ${outs.join(", ") || "none"})`); return; }
    edges.push([src, targetKey, `${o} → ${label}`, "signal", label]);
  };
  const refTo = (name, targetKey, label, tables) => { if (!name) return; const src = [...nodes.values()].find((n) => tables.includes(n.table) && n.name === name); if (src) edges.push([src.key, targetKey, label, "ref", label]); else { problems.push(`${label} = "${name}" names nothing`); } };
  for (const t of Object.keys(GRAPH_COL)) {
    if (t === "joint") continue;
    const spec = sch.tables[t];
    (it[t] || []).forEach((r, i) => {
      const me = `${t}:${r.name || (t + (i ? i + 1 : ""))}`;
      for (const f of spec.fields) {
        const v = r[f.key]; if (v === undefined) continue;
        if (f.type === "signal") sigFrom(v, me, f.key);
        else if (f.type === "ref") {
          if (["seat", "engine", "pump", "track_pair", "grade_hold", "screen", "container"].includes(f.ref)) refTo(v, me, f.key, [f.ref]);
          else if (f.ref === "toggle" || f.ref === "hold") refTo(v, me, f.key, ["control"]);
        } else if (t === "ram" && f.key === "joint") {
          const jn = String(v).split(".")[0]; const jk = `joint:${jn}`;
          if (nodes.has(jk)) edges.push([jk, me, "moved by", "ref", "joint"]); else problems.push(`ram ${r.name}: joint "${v}" names no joint`);
        }
      }
      if (t === "engine" && r.governor) { sigFrom(r.governor.range, me, "governor.range"); sigFrom(r.governor.demand, me, "governor.demand"); }
      if (t === "hydrostatic_drive" && r.range) sigFrom(r.range.share, me, "range.share");
      if (t === "track_voice" && r.speeds) { sigFrom(r.speeds.left, me, "speeds.left"); sigFrom(r.speeds.right, me, "speeds.right"); }
      if (t === "light_bar") refTo(r.screen, me, "screen", ["screen"]);
    });
  }
  return { nodes: [...nodes.values()], edges, problems };
}
function svgEl(tag, attrs = {}, ...kids) {
  const e = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  for (const c of kids) if (c != null) e.append(c.nodeType ? c : document.createTextNode(c));
  return e;
}
function drawGraph(host) {
  host.textContent = "";
  const g = graphModel(); host._model = g;
  if (!g.nodes.length) { host.append(el("div", { class: "help", style: "padding:20px" }, "Nothing to connect yet: add a seat, engine and controls (the Drive and Controls tabs in the bottom panel), or right-click here.")); return g; }
  const W = 170, H = 36, GX = 250, GY = 50, PAD = 30;
  const cols = [[], [], [], [], []];
  for (const n of g.nodes) cols[Math.min(4, n.col)].push(n);
  for (const c of cols) c.sort((a, b) => a.order - b.order);
  const used = cols.map((c, i) => [i, c]).filter(([, c]) => c.length);
  const pos = new Map();
  used.forEach(([ci, c], xi) => c.forEach((n, yi) => pos.set(n.key, { x: PAD + xi * GX, y: PAD + 26 + yi * GY, col: xi, n })));
  for (const p of pos.values()) { const o = S.project.graphPos?.[p.n.key]; if (o) { p.x = o.x; p.y = o.y; } } // nodes the user moved
  const width = PAD * 2 + used.length * GX, height = PAD * 2 + 30 + Math.max(...used.map(([, c]) => c.length)) * GY;
  void width; void height;
  const svg = svgEl("svg", { width: "100%", height: "100%", style: "display:block" });
  svg.addEventListener("contextmenu", (e) => { if (e.target.closest("[data-node]")) return; e.preventDefault(); graphAddMenu(e.clientX, e.clientY); });
  const pan = (S.graphPan ||= { x: 0, y: 0, k: 1 }); pan.k ||= 1;
  const minor = svgEl("pattern", { id: "ggrid", width: 25, height: 25, patternUnits: "userSpaceOnUse" }, svgEl("path", { d: "M 25 0 L 0 0 0 25", fill: "none", stroke: "#1c1e25", "stroke-width": 1 }));
  const major = svgEl("pattern", { id: "ggrid5", width: 125, height: 125, patternUnits: "userSpaceOnUse" }, svgEl("path", { d: "M 125 0 L 0 0 0 125", fill: "none", stroke: "#272a33", "stroke-width": 1.2 }));
  const world = svgEl("g");
  svg.append(svgEl("defs", {}, minor, major), svgEl("rect", { width: "100%", height: "100%", fill: "url(#ggrid)" }), svgEl("rect", { width: "100%", height: "100%", fill: "url(#ggrid5)" }), world);
  const applyPan = () => { const t = `translate(${pan.x} ${pan.y}) scale(${pan.k})`; const zl = host.querySelector(".zoomlbl"); if (zl) zl.textContent = Math.round(pan.k * 100) + "%"; world.setAttribute("transform", t); minor.setAttribute("patternTransform", t); major.setAttribute("patternTransform", t); };
  applyPan(); host._applyPan = applyPan;
  const edgeEls = [];
  g.edges.forEach(([a, b, label, kind, field], ei) => {
    const pa = pos.get(a), pb = pos.get(b); if (!pa || !pb) return;
    const TICK = { control: 0, filter: 1, ram: 2, pump: 2.5, hydrostatic_drive: 3, engine: 4, hitch: 5 };
    const back = kind === "signal" && (TICK[pa.n.table] ?? 9) > (TICK[pb.n.table] ?? 9); // read before it is written this tick: it reads last tick's value
    const left = pb.x < pa.x - 1; // the target is to the left: leave by the source's left side, arrive at the target's right side
    const x1 = left ? pa.x : pa.x + W, y1 = pa.y + H / 2, x2 = left ? pb.x + W : pb.x, y2 = pb.y + H / 2;
    const d = `M ${x1} ${y1} C ${x1 + (left ? -70 : 70)} ${y1}, ${x2 + (left ? 70 : -70)} ${y2}, ${x2} ${y2}`;
    const col = kind === "bad" ? "#ff6b6b" : back ? "#f0c040" : kind === "ref" ? "#586070" : "#7fb3ff";
    const p = svgEl("path", { d, fill: "none", stroke: col, "stroke-width": kind === "signal" ? 1.8 : 1.3, "stroke-dasharray": kind === "ref" ? "5 4" : back ? "2 3" : "", "marker-end": "url(#arr)", opacity: 0.9 });
    const mx = (x1 + x2) / 2, my = (y1 + y2) / 2;
    const lab = svgEl("text", { x: mx, y: my - 3, fill: col, "font-size": 10.5, "text-anchor": "middle", style: "paint-order:stroke;stroke:#121318;stroke-width:3px" }, label);
    p.dataset.a = a; p.dataset.b = b; lab.dataset.a = a; lab.dataset.b = b;
    const hit = svgEl("path", { d, fill: "none", stroke: "transparent", "stroke-width": 12, style: "cursor:context-menu" });
    const menuFor = (e) => { e.preventDefault(); e.stopPropagation(); menu({ x: e.clientX, y: e.clientY }, [{ head: label }, { label: field ? `Disconnect (clear ${field})` : "Disconnect", disabled: !field, run: () => clearEdge(b, field) }]); };
    hit.addEventListener("contextmenu", menuFor); lab.addEventListener("contextmenu", menuFor); hit.dataset.a = a; hit.dataset.b = b;
    world.append(hit, p, lab); edgeEls.push(p, lab);
  });
  if (GDRAG?.kind === "link") {
    const pf = pos.get(GDRAG.from);
    if (pf) { const out = GDRAG.side === "out", x1 = out ? pf.x + W : pf.x, y1 = pf.y + H / 2, x2 = GDRAG.mx, y2 = GDRAG.my, dir = out ? 1 : -1;
      world.append(svgEl("path", { d: `M ${x1} ${y1} C ${x1 + 70 * dir} ${y1}, ${x2 - 70 * dir} ${y2}, ${x2} ${y2}`, fill: "none", stroke: "#2fd3a0", "stroke-width": 2, "stroke-dasharray": "6 4", style: "pointer-events:none" })); }
  }
  svg.querySelector("defs").append(svgEl("marker", { id: "arr", viewBox: "0 0 10 10", refX: 9, refY: 5, markerWidth: 7, markerHeight: 7, orient: "auto-start-reverse" }, svgEl("path", { d: "M 0 0 L 10 5 L 0 10 z", fill: "#9aa6b8" })));
  const so = S.osel, selRow = so && item()[so.table]?.[so.index], selKey = selRow?.name ? `${so.table}:${selRow.name}` : null;
  const dim = (key) => edgeEls.forEach((e) => { e.style.opacity = !key || e.dataset.a === key || e.dataset.b === key ? "" : "0.12"; });
  for (const { x, y, n } of pos.values()) {
    const col = GRAPH_COLOR[n.table] || "#a33";
    const grp = svgEl("g", { style: "cursor:grab", "data-node": n.key },
      svgEl("rect", { x, y, width: W, height: H, rx: 6, fill: "#1d1e24", stroke: n.table === "missing" ? "#ff6b6b" : n.key === selKey ? "#ffffff" : col, "stroke-width": n.key === selKey ? 2.8 : 1.6, "stroke-dasharray": n.table === "missing" ? "4 3" : "" }),
      svgEl("rect", { x, y, width: 5, height: H, rx: 2, fill: n.table === "missing" ? "#ff6b6b" : col }),
      svgEl("text", { x: x + 12, y: y + 15, fill: "#d3d6dd", "font-size": 12.5, "font-weight": 600 }, n.label.length > 22 ? n.label.slice(0, 21) + "…" : n.label),
      svgEl("text", { x: x + 12, y: y + 29, fill: "#7f8490", "font-size": 10.5 }, n.table === "missing" ? "no such unit" : n.table.replace("_", " ")));
    const portCol = n.table === "missing" ? "#ff6b6b" : col;
    const mkPort = (cx, side) => { const pt = svgEl("circle", { cx, cy: y + H / 2, r: 5, fill: "#121318", stroke: portCol, "stroke-width": 1.6, style: "cursor:crosshair", "data-node": n.key, "data-port": side }); return pt; };
    if (n.table !== "missing") grp.append(mkPort(x + W, "out"), mkPort(x, "in"));
    grp.addEventListener("mousedown", (e) => {
      if (e.button !== 0) return; e.stopPropagation();
      const side = e.target.getAttribute?.("data-port");
      if (side) { const w = gworld(e); GDRAG = { kind: "link", from: n.key, side, mx: w.x, my: w.y }; return; }
      const w = gworld(e); GDRAG = { kind: "node", key: n.key, dx: w.x - pos.get(n.key).x, dy: w.y - pos.get(n.key).y, cx: e.clientX, cy: e.clientY, moved: false };
    });
    grp.addEventListener("contextmenu", (e) => nodeMenu(e, n));
    grp.addEventListener("mouseenter", () => dim(n.key)); grp.addEventListener("mouseleave", () => dim(selKey));
    grp.addEventListener("click", () => { if (n.name && item()[n.table]) selectUnit(n.table, n.name); });
    world.append(grp);
  }
  if (selKey) dim(selKey);
  host.append(svg, el("button", { class: "small", style: "position:absolute;right:14px;top:10px", title: "Back to the start of the diagram", onclick: () => { pan.x = 0; pan.y = 0; pan.k = 1; applyPan(); } }, "Reset view"),
    el("div", { style: "position:absolute;right:104px;top:10px;display:flex;gap:4px;align-items:center" }, el("button", { class: "small", title: "Zoom out", onclick: () => zoomGraph(host, 1 / 1.25) }, "−"), el("span", { class: "zoomlbl dim", style: "min-width:38px;text-align:center" }, "100%"), el("button", { class: "small", title: "Zoom in", onclick: () => zoomGraph(host, 1.25) }, "+")),
    el("div", { class: "help", style: "position:absolute;left:14px;bottom:8px;margin:0" }, "Wheel to zoom · middle-drag to pan · drag a node to move it · drag from a port to a node to link · right-click or Space to add"));
  applyPan();
  return g;
}
// zoom the diagram about a point of the view (the centre when none is given), keeping that point still
function zoomGraph(host, factor, mx, my) {
  const p = (S.graphPan ||= { x: 0, y: 0, k: 1 }), r = host.getBoundingClientRect();
  const k0 = p.k || 1, k1 = Math.max(0.2, Math.min(3, k0 * factor));
  if (mx === undefined) { mx = r.width / 2; my = r.height / 2; }
  p.x = mx - ((mx - p.x) * k1) / k0; p.y = my - ((my - p.y) * k1) / k0; p.k = k1;
  host._applyPan?.();
}
let GRAPH_EL = null;
function graphHost() {
  let h = GRAPH_EL;
  if (!h) {
    h = GRAPH_EL = el("div", { id: "graph" });
    // pan with the middle mouse button (or the wheel); the grid moves with the diagram
    let drag = null;
    h.addEventListener("mousedown", (e) => { if (e.button !== 1) return; e.preventDefault(); drag = { x: e.clientX, y: e.clientY }; h.classList.add("panning"); });
    addEventListener("mousemove", (e) => { if (!drag) return; const p = (S.graphPan ||= { x: 0, y: 0, k: 1 }); p.x += e.clientX - drag.x; p.y += e.clientY - drag.y; drag = { x: e.clientX, y: e.clientY }; h._applyPan?.(); });
    addEventListener("mouseup", (e) => { if (e.button === 1) { drag = null; h.classList.remove("panning"); } });
    h.addEventListener("auxclick", (e) => e.preventDefault());
    h.addEventListener("mousemove", (e) => { S._gmouse = { x: e.clientX, y: e.clientY }; });
    addEventListener("mousemove", (e) => {
      if (!GDRAG) return; const w = gworld(e);
      if (GDRAG.kind === "node") {
        if (!GDRAG.moved && Math.hypot(e.clientX - GDRAG.cx, e.clientY - GDRAG.cy) < 4) return;
        GDRAG.moved = true; (S.project.graphPos ||= {})[GDRAG.key] = { x: snapV(w.x - GDRAG.dx), y: snapV(w.y - GDRAG.dy) };
      } else { GDRAG.mx = w.x; GDRAG.my = w.y; }
      scheduleGraphDraw();
    });
    addEventListener("mouseup", (e) => { if (!GDRAG || e.button !== 0) return; const d = GDRAG; GDRAG = null; if (d.kind === "node" && d.moved) changed(false); if (d.kind === "link") finishLink(d, e); scheduleGraphDraw(); });
    addEventListener("keydown", (e) => {
      if (e.code !== "Space" || e.ctrlKey || e.metaKey || e.altKey || !h.isConnected || !h.matches(":hover")) return;
      if (/INPUT|TEXTAREA|SELECT|BUTTON/.test(document.activeElement?.tagName || "")) return;
      e.preventDefault(); const m = S._gmouse || { x: 400, y: 300 }; graphAddMenu(m.x, m.y);
    });
    h.addEventListener("wheel", (e) => { e.preventDefault(); const r = h.getBoundingClientRect(); zoomGraph(h, Math.exp(-e.deltaY * 0.0015), e.clientX - r.left, e.clientY - r.top); }, { passive: false });
  }
  return h;
}
// ---- add a moving body: its model parts, boxes, joint, ram and control, wired together in one go
function uniqueName(base, taken) { let n = base.replace(/[^A-Za-z0-9_]/g, "_").slice(0, 28) || "part", k = n, i = 2; while (taken.includes(k)) k = n + i++; return k; }
function addMover(o) {
  const it = item(), names = (t) => (it[t] || []).map((x) => x.name);
  const parent = bodies().find((b) => b.name === o.parent); if (!parent) { toast("Pick the body it hangs from.", true); return null; }
  const bname = uniqueName(o.name, names("body")), jname = uniqueName(bname + "_j", names("joint"));
  // where the parts are: boxes, pivot (the end of the parts nearest the parent), mass
  const pts = S.sel.size && !isPosed() ? selectedPoints(60000) : [];
  let shapes = [], pivot = null, mass = 200;
  const pc = (() => { const s0 = parent.shape?.[0]; return s0?.at ? new THREE.Vector3(...s0.at) : new THREE.Vector3(); })();
  if (pts.length >= 16) {
    shapes = fitBoxes(pts, Math.max(1, o.boxes | 0), o.kind === "hinge" ? o.axisIx : 0, 0.06);
    const lo = new THREE.Vector3(1e9, 1e9, 1e9), hi = new THREE.Vector3(-1e9, -1e9, -1e9);
    for (const p of pts) { lo.min(p); hi.max(p); }
    const mid = lo.clone().add(hi).multiplyScalar(0.5), sz = hi.clone().sub(lo);
    // the long direction across the hinge axis: the pivot sits at the end nearer the parent
    const plane = [[1, 2], [0, 2], [0, 1]][o.axisIx], la = sz.getComponent(plane[0]) >= sz.getComponent(plane[1]) ? plane[0] : plane[1];
    pivot = mid.clone();
    pivot.setComponent(la, Math.abs(lo.getComponent(la) - pc.getComponent(la)) <= Math.abs(hi.getComponent(la) - pc.getComponent(la)) ? lo.getComponent(la) : hi.getComponent(la));
    mass = Math.round(Math.min(100000, Math.max(5, shapes.reduce((s, b) => s + 8 * b.box[0] * b.box[1] * b.box[2], 0) * 250)));
  } else {
    pivot = pc.clone(); shapes = [{ box: [0.3, 0.3, 0.3], at: [r3(pc.x), r3(pc.y), r3(pc.z + 0.6)] }];
    toast("No parts selected: a small box was added at the parent. Select the model parts first to fit it to them.");
  }
  const at = [r3(pivot.x), r3(pivot.y), r3(pivot.z)];
  const body = { name: bname, mass, shape: shapes };
  if (S.project.source.kind !== "blend" && S.sel.size) body.part = [...S.sel][0]; // a .blend body gets its part made (hung at the joint) when the objects are bound
  (it.body ||= []).push(body);
  const AX = [[1, 0, 0], [0, 1, 0], [0, 0, 1]][o.axisIx].map((v) => v * o.sign);
  const joint = { name: jname, kind: o.kind, parent: parent.name, child: bname, at, axis: AX };
  if (o.kind === "hinge") { joint.min_deg = -45; joint.max_deg = 45; } else { joint.min = 0; joint.max = 1; }
  (it.joint ||= []).push(joint);
  const out = [`body ${bname}`, `${o.kind} ${jname}`];
  if (o.control) {
    const cname = uniqueName(o.control, names("control"));
    const ctrl = { name: cname, label: o.label || cname, kind: "axis", ends: [o.endA || "Down", o.endB || "Up"] };
    if (o.key) ctrl.key = o.key; if (o.pad) ctrl.pad = o.pad;
    (it.control ||= []).push(ctrl);
    out.push(`control ${cname}`);
    let pump = (it.pump || [])[0];
    if (!pump && (it.engine || []).length) { pump = { name: "pump", engine: it.engine[0].name }; (it.pump ||= []).push(pump); out.push("pump pump"); }
    if (pump) {
      const rname = uniqueName(bname + "_ram", names("ram"));
      (it.ram ||= []).push(o.kind === "hinge" ? { name: rname, joint: jname, pump: pump.name, ask: `${cname}.value`, rate_deg: 10, relief: 6000000 } : { name: rname, joint: jname, pump: pump.name, ask: `${cname}.value`, rate: 0.3, relief: 6000000 });
      out.push(`ram ${rname}`);
    } else out.push("no engine, so no pump or ram yet: add an engine under Drive");
  }
  if (S.sel.size) bindToBody(new Set(S.sel), bname);
  S.selOverlay = { table: "joint", index: it.joint.length - 1, field: "at" }; S.osel = { table: "body", index: it.body.length - 1 }; S.sel = new Set();
  changed(); buildOverlays(); renderPanel(true);
  toast("Added " + out.join(", ") + ". Drag the joint point in the viewport to fine-tune it.");
  return { bname, jname };
}
function moverWizard(opts = {}) {
  const simple = !!opts.simple;
  const f = (label, node, help) => el("div", { class: "row", title: help || "" }, el("label", {}, label), el("div", { class: "f" }, node));
  const name = el("input", { type: "text", value: opts.name || "arm", placeholder: "e.g. boom" });
  const parent = el("select", {}, ...bodies().map((b) => el("option", { value: b.name }, b.name)));
  const kind = el("select", {}, el("option", { value: "hinge" }, "hinge (swings)"), el("option", { value: "slider" }, "slider (slides)"));
  const axis = el("select", {}, ...[["0", "x (side to side): pitches up and down"], ["1", "y (up): swings left and right"], ["2", "z (forward): rolls"]].map(([v, l]) => el("option", { value: v }, l)));
  const sign = el("select", {}, el("option", { value: 1 }, "+"), el("option", { value: -1 }, "−"));
  const boxes = el("input", { type: "number", min: 1, max: 12, value: 2, style: "width:56px" });
  const ctl = el("input", { type: "checkbox" }); ctl.checked = opts.control !== false;
  const cname = el("input", { type: "text", value: (opts.name || "arm") + "_move" });
  const ends = el("input", { type: "text", value: "Lower, Raise", title: "the two ends of the lever, negative first" });
  const key = el("input", { type: "text", value: "", placeholder: "keyboard, e.g. Up / Down" });
  if (opts.parent) parent.value = opts.parent;
  const ctlRows = [f("control name", cname), f("lever ends", ends), f("key", key)];
  const boxRow = f("boxes", boxes, "how many boxes to fit to the selected parts");
  const sync = () => { for (const r of ctlRows) r.hidden = !ctl.checked; boxRow.hidden = !S.sel.size; };
  ctl.addEventListener("change", sync);
  name.addEventListener("input", () => { cname.value = (name.value || "arm") + "_move"; });
  const go = () => {
    const [a, b] = ends.value.split(",").map((s) => s.trim());
    const r = addMover({ name: name.value || "arm", parent: parent.value, kind: kind.value, axisIx: Number(axis.value), sign: Number(sign.value), boxes: Number(boxes.value) || 1,
      control: ctl.checked ? cname.value || "move" : null, endA: a, endB: b, key: key.value, label: name.value });
    if (r && opts.onDone) opts.onDone();
  };
  const n = S.sel.size;
  const intro = simple
    ? (n ? `${n} selected part${n === 1 ? "" : "s"} will move with this body: boxes are fitted to them and the pivot is put at their end nearest the parent.` : "No parts are selected, so a small placeholder box is made at the parent. Select the model parts first (click them in the viewport) to have the boxes and the pivot fitted to them. Everything can be edited afterwards.")
    : "Select the model parts that move together (click them in the viewport), then add them as a body: it gets fitted boxes, a joint at the end of the parts nearest its parent, a control and a ram on the pump, all wired together. Fine-tune the pivot by dragging it afterwards.";
  const root = el("div", { class: simple ? "wiz" : "card" }, el("div", { class: "help" }, intro),
    f("name", name), f("hangs from", parent), f("motion", kind), f("about", axis, "hinge axis, or slide direction"), f("direction", sign), boxRow,
    el("div", { class: "row", title: "Also add a lever control and a ram on the pump, wired to this body's joint" }, el("label", {}, "control and ram"), ctl, el("span", { class: "dim" }, "add a lever and a ram that move it")), ...ctlRows,
    el("div", { class: "row wizgo" }, el("button", { class: "primary", onclick: go }, simple ? "Create body" : "Add moving body"), simple ? null : el("span", { class: "dim" }, `${n} part${n === 1 ? "" : "s"} selected`)));
  sync();
  return root;
}
// ---- the graph is an editor: nodes move (and snap to the grid), rows are added by Space or a right-click, and nodes are linked by dragging from a port
let GDRAG = null; // { kind: "node"|"link", ... } while the mouse is down on the graph
S.graphSnap = true;
const GRAPH_GRID = 25;
function gworld(e) { const r = GRAPH_EL.getBoundingClientRect(), p = S.graphPan || { x: 0, y: 0, k: 1 }; return { x: (e.clientX - r.left - p.x) / (p.k || 1), y: (e.clientY - r.top - p.y) / (p.k || 1) }; }
function scheduleGraphDraw() {
  if (S._gdraw) return; S._gdraw = true;
  const run = () => { if (!S._gdraw) return; S._gdraw = false; if (GRAPH_EL?.isConnected) drawGraph(GRAPH_EL); };
  requestAnimationFrame(run); setTimeout(run, 40);
}
const snapV = (v) => (S.graphSnap ? Math.round(v / GRAPH_GRID) * GRAPH_GRID : Math.round(v));
const GRAPH_ADD = [["Controls and mixes", ["control", "filter"]], ["Drive and hydraulics", ["engine", "pump", "ram", "hydrostatic_drive", "wheel_drive", "road_drive", "grade_hold", "hitch", "steer", "roll_spring"]],
  ["Machine", ["seat", "track_pair", "joint", "container", "tailgate"]], ["Voices", ["engine_voice", "pump_voice", "track_voice", "klonk", "horn", "bed_voice", "jolt_voice", "drive_voice"]], ["Other", ["screen", "light_bar", "driver"]]];
function graphAddMenu(clientX, clientY) {
  if (!S.project || S.project.source.kind === "none") return;
  const w = gworld({ clientX, clientY }), items = [];
  for (const [head, tables] of GRAPH_ADD) {
    const ok = tables.filter((t) => S.schema.tables[t] && GRAPH_COL[t] !== undefined && !tableLacks(t));
    if (!ok.length) continue;
    items.push({ head }); for (const t of ok) { const ti = S.schema.tables[t].title || t.replace(/_/g, " "); items.push({ label: /s$/.test(ti) && !/ss$/.test(ti) ? ti.slice(0, -1) : ti, run: () => addGraphNode(t, w.x, w.y) }); }
  }
  menu({ x: clientX, y: clientY }, items);
}
function addGraphNode(table, wx, wy) {
  const before = (item()[table] || []).length;
  arraySection(table).querySelector("h3 button")?.click(); // the same defaults as the section's + Add button
  const arr = item()[table] || [];
  if (arr.length <= before) { toast("Could not add that.", true); return; }
  const row = arr[arr.length - 1], key = `${table}:${row.name || table + (arr.length > 1 ? arr.length : "")}`;
  (S.project.graphPos ||= {})[key] = { x: snapV(wx - 85), y: snapV(wy - 18) };
  changed(false); selectItem(table, arr.length - 1);
}
// what dragging a link from one node to another could set on the target row
function linkCandidates(src, dst) {
  const sch = S.schema, spec = sch.tables[dst.table]; if (!spec || src.table === "missing" || dst.table === "missing") return [];
  const row = (item()[dst.table] || []).find((r) => r.name === dst.name); if (!row) return [];
  const outs = [...(sch.outputs[src.table] || [])];
  if (src.table === "control" && (item().control || []).find((c) => c.name === src.name)?.kind === "select") outs.push("position");
  const c = [], sig = (obj, key, label) => { for (const o of outs) { const v = `${src.name}.${o}`; c.push({ label: `${label} ← ${v}`, cur: obj[key] === v, set: () => { obj[key] = v; } }); } };
  for (const f of spec.fields) {
    if (f.type === "signal") sig(row, f.key, f.key);
    else if (f.type === "ref") {
      const ok = (["seat", "engine", "pump", "track_pair", "grade_hold", "screen", "container"].includes(f.ref) && src.table === f.ref) || ((f.ref === "toggle" || f.ref === "hold") && src.table === "control");
      if (ok) c.push({ label: `${f.key} ← ${src.name}`, cur: row[f.key] === src.name, set: () => { row[f.key] = src.name; } });
    }
  }
  if (dst.table === "ram" && src.table === "joint") c.push({ label: `joint ← ${src.name}`, cur: row.joint === src.name, set: () => { row.joint = src.name; } });
  if (dst.table === "engine" && row.governor) { sig(row.governor, "range", "governor.range"); sig(row.governor, "demand", "governor.demand"); }
  if (dst.table === "hydrostatic_drive" && row.range) sig(row.range, "share", "range.share");
  if (dst.table === "track_voice" && row.speeds) { sig(row.speeds, "left", "speeds.left"); sig(row.speeds, "right", "speeds.right"); }
  return c;
}
function finishLink(d, e) {
  const el2 = document.elementFromPoint(e.clientX, e.clientY)?.closest?.("[data-node]"), g = GRAPH_EL._model;
  if (!el2 || !g) return;
  const to = g.nodes.find((n) => n.key === el2.getAttribute("data-node")), from = g.nodes.find((n) => n.key === d.from);
  if (!to || !from || to.key === from.key) return;
  const [src, dst] = d.side === "out" ? [from, to] : [to, from];
  const cands = linkCandidates(src, dst);
  if (!cands.length) { toast(`${dst.name} has no input that takes ${src.name}.`, true); return; }
  menu({ x: e.clientX, y: e.clientY }, [{ head: `Connect ${src.name} → ${dst.name}` }, ...cands.map((c) => ({ label: (c.cur ? "✓  " : "") + c.label, run: () => { c.set(); changed(); renderPanel(true); } }))]);
}
function clearEdge(dstKey, field) {
  const i = dstKey.indexOf(":"), table = dstKey.slice(0, i), name = dstKey.slice(i + 1), row = (item()[table] || []).find((r) => (r.name || "") === name);
  if (!row || !field) return;
  const path = field.split("."); let o = row; for (const k of path.slice(0, -1)) o = o?.[k];
  if (o && path[path.length - 1] in o) { delete o[path[path.length - 1]]; changed(); renderPanel(true); toast(`Cleared ${field} on ${name}.`); }
}
function nodeMenu(e, n) {
  e.preventDefault(); e.stopPropagation();
  const i = (item()[n.table] || []).findIndex((r) => (r.name || "") === n.name), items = [];
  if (i >= 0) items.push({ label: "Edit in Properties", run: () => selectItem(n.table, i) }, { label: "Delete this row", run: () => { item()[n.table].splice(i, 1); if (!item()[n.table].length) delete item()[n.table]; if (S.project.graphPos) delete S.project.graphPos[n.key]; S.osel = null; changed(); renderPanel(true); } });
  if (S.project.graphPos?.[n.key]) items.push({ label: "Put back where it was", run: () => { delete S.project.graphPos[n.key]; changed(false); scheduleGraphDraw(); } });
  if (items.length) menu({ x: e.clientX, y: e.clientY }, items);
}
function panelSignals(p) {
  const host = graphHost(); host.hidden = false;
  const tools = el("div", { class: "dock-tools" }), wrap = el("div", { class: "graphwrap" });
  p.append(tools, wrap); wrap.append(host);
  const g = drawGraph(host);
  const lg = (c, t) => el("span", { class: "lg", title: t }, el("span", { class: "sw", style: "background:" + c }), t.split(":")[0]);
  tools.append(lg("#7fb3ff", "signal: a value one row reads from another"), lg("#586070", "link: a named link, such as an engine's seat or a ram's joint"), lg("#f0c040", "last tick: a row reading a unit that comes later in the tick"), lg("#ff6b6b", "broken: a name that matches nothing"),
    el("span", { class: "sp" }),
    el("label", { class: "lg", title: "Nodes snap to the grid while they are dragged" }, (() => { const c2 = el("input", { type: "checkbox" }); c2.checked = S.graphSnap; c2.onchange = () => { S.graphSnap = c2.checked; }; return c2; })(), "snap"),
    el("button", { class: "small", title: "Put every node back where the automatic layout places it", onclick: () => { if (S.project.graphPos && Object.keys(S.project.graphPos).length) { delete S.project.graphPos; changed(false); scheduleGraphDraw(); toast("Layout reset."); } } }, "Auto layout"),
    g.problems.length ? el("span", { class: "bad", title: g.problems.join("\n") }, g.problems.length + " broken connection" + (g.problems.length > 1 ? "s" : "")) : el("span", { class: "good" }, g.nodes.length ? "every connection resolves" : "no units yet"),
    el("button", { class: "small", title: "Select the model parts first, then add them as a body with its joint, ram and control", onclick: () => modal("Add a moving body", moverWizard(), [{ label: "Close" }]) }, "+ Moving body…"),
    el("button", { class: "small", title: "Every signal a row can read", onclick: () => { const sigs = signalList(); modal("Available signals", el("div", {}, el("div", { class: "help" }, "Click one to copy it. Hover a box in the graph to follow its connections; click a box to open its tab."), el("div", { class: "chips" }, ...sigs.map((s) => el("span", { class: "chip", onclick: () => { navigator.clipboard?.writeText(s); toast("Copied " + s); } }, s)))), [{ label: "Close" }]); } }, "Signals…"));
}
// ---------------------------------------------------------------- audio: every sound a voice row names, with its state, a preview, and an easy way to assign or fix one
S.audio = S.audio || {}; // name -> analysis (or a promise of it)
function audioInfo(name, force) {
  if (!force && S.audio[name]) return S.audio[name];
  S.audio[name] = api("audio", { name }).catch((e) => ({ ok: false, error: e.message, problems: [e.message] }));
  return S.audio[name];
}
// the places a voice row holds a sound, grouped by row: { title, slots: [{label, get, set, clear}], adds: [{label, add}] }
function audioSlots() {
  const it = item(), G = [], A = (x) => (Array.isArray(x) ? x : []), O = (x) => (x && typeof x === "object" && !Array.isArray(x) ? x : null);
  const grp = (title) => { const g = { title, slots: [], adds: [] }; G.push(g); return g; };
  const one = (g, label, obj, key, optional) => g.slots.push({ label, get: () => obj[key], set: (n) => { obj[key] = n; }, clear: optional ? () => { delete obj[key]; } : null });
  const lst = (g, label, holder, key, addLabel) => {
    A(holder[key]).forEach((_, i) => g.slots.push({ label: `${label} ${i + 1}`, get: () => holder[key][i], set: (n) => { holder[key][i] = n; }, clear: () => { holder[key].splice(i, 1); if (!holder[key].length) delete holder[key]; } }));
    g.adds.push({ label: addLabel || `+ ${label}`, add: (n) => { if (!Array.isArray(holder[key])) holder[key] = []; holder[key].push(n); } });
  };
  for (const v of A(it.engine_voice).filter(O)) { const g = grp(`Engine voice “${v.name}”`); A(v.samples).filter(O).forEach((s, j) => one(g, `loop ${j + 1}`, s, "file")); if (O(v.start)) one(g, "start", v.start, "file"); }
  for (const v of A(it.pump_voice).filter(O)) { const g = grp(`Pump voice “${v.name || v.pump}”`); if (O(v.relief)) one(g, "relief valve", v.relief, "file"); }
  for (const v of A(it.track_voice).filter(O)) { const g = grp(`Track voice “${v.name || ""}”`); lst(g, "hit", v, "hits", "+ hit take (soft to hard)"); A(v.beds).filter(O).forEach((b, j) => one(g, `bed ${j + 1}`, b, "file")); }
  for (const v of A(it.klonk).filter(O)) { const g = grp(`Klonk “${v.name}”`); lst(g, "take", v, "files", "+ take (soft to hard)"); }
  for (const v of A(it.horn).filter(O)) { const g = grp(`Horn “${v.name || ""}”`); one(g, "horn", v, "file"); }
  for (const v of A(it.ram_voice).filter(O)) { const g = grp(`Ram voice “${v.ram || ""}”`); for (const k of ["hydraulic_raise", "hydraulic_lower"]) one(g, k.replace("_", " "), v, k, true); }
  for (const v of A(it.bed_voice).filter(O)) { const g = grp(`Bed voice “${v.name || v.container}”`); lst(g, "lands on frame", v, "bed_down", "+ landing take"); lst(g, "lands at top", v, "bed_up", "+ top take"); for (const k of ["hydraulic_raise", "hydraulic_lower"]) one(g, k.replace("_", " "), v, k, true); }
  for (const v of A(it.jolt_voice).filter(O)) { const g = grp(`Jolt voice “${v.name || ""}”`); lst(g, "jolt", v, "jolt_klonks", "+ jolt take"); }
  for (const v of A(it.drive_voice).filter(O)) { const g = grp(`Drive voice “${v.name || ""}”`); for (const k of ["brake_hiss", "park_brake", "ground_asphalt", "ground_dirt", "ground_grass", "ground_gravel", "ground_mud", "ground_snow"]) one(g, k.replace(/_/g, " "), v, k, true); }
  return G;
}
const plainWavName = (p) => { let n = p.split(/[\\/]/).pop().replace(/[^A-Za-z0-9_.\-]/g, "_"); if (!n.toLowerCase().endsWith(".wav")) n += ".wav"; return n.slice(-64); };
// a sound's name -> its file: the project's own map, so export copies it
function assignSound(slot, fullPath) {
  const name = plainWavName(fullPath), files = (S.project.files ||= {});
  let use = name, k = 2;
  while (files[use] && files[use] !== fullPath) use = name.replace(/\.wav$/i, `_${k++}.wav`);
  files[use] = fullPath; delete S.audio[use];
  slot.set(use); changed(); renderPanel(true);
}
let playing = null;
// Playing is done by the program itself through the system's audio player: a page that plays audio crashes the editor's window on Linux.
let playLoading = false;
const playButtons = () => [...document.querySelectorAll("button.playbtn")];
function paintPlayButtons() { for (const b of playButtons()) b.textContent = playing && playing.name === b.dataset.name ? "■" : "▶"; }
async function stopPlaying() { if (!playing) return; clearInterval(playing.timer); playing = null; paintPlayButtons(); try { await api("audio/stop", {}); } catch { /* already stopped */ } }
async function playSound(name, btn) {
  if (playLoading) return;
  if (playing) { const same = playing.name === name; await stopPlaying(); if (same) return; }
  playLoading = true; btn.textContent = "…";
  try {
    const r = await api("audio/play", { name });
    if (!r.ok) { paintPlayButtons(); toast(r.error || "Cannot play that.", true); return; }
    if (r.previewNote) toast(r.previewNote);
    playing = { name, timer: setInterval(async () => { try { if (!(await api("audio/status", {})).playing) stopPlaying(); } catch { stopPlaying(); } }, 300) };
    paintPlayButtons();
  } catch (e) { paintPlayButtons(); toast(e.message, true); } finally { playLoading = false; }
}
function waveCanvas(wave, bad) {
  const c = el("canvas", { width: 160, height: 26, class: "wave" }), g = c.getContext("2d");
  g.fillStyle = bad ? "#ff6b6b" : "#5aa7ff";
  (wave || []).forEach((v, i) => { const h = Math.max(1, v * 24); g.fillRect(i, 13 - h / 2, 1, h); });
  return c;
}
function slotRow(slot) {
  const raw = slot.get(), name = typeof raw === "string" && raw ? raw : "", row = el("div", { class: "arow" });
  const info = el("div", { class: "ainfo" }, name ? el("span", { class: "dim" }, "checking…") : el("span", { class: "dim" }, "— no sound —"));
  const play = el("button", { class: "small playbtn", "data-name": name, title: "Play (stops the one that is playing)", disabled: !name, onclick: (e) => playSound(name, e.currentTarget) }, playing && playing.name === name ? "■" : "▶");
  const assign = el("button", { class: "small", onclick: () => pickFile("Pick a WAV for " + slot.label, [".wav"], (p) => assignSound(slot, p)) }, name ? "Replace…" : "Assign…");
  const known = knownSounds();
  const pick = known.length ? el("select", { class: "small", title: "Use a sound already in this mod", onchange: (e) => { if (e.target.value) { slot.set(e.target.value); changed(); renderPanel(true); } } }, el("option", { value: "" }, "this mod’s…"), ...known.map((k) => el("option", { value: k }, k))) : null;
  row.append(el("div", { class: "alabel" }, slot.label), el("div", { class: "aname", title: name || "" }, name || "(none)"),
    el("div", { class: "abtns" }, play, assign, pick, slot.clear ? el("button", { class: "small danger", title: "Remove", onclick: () => { slot.clear(); changed(); renderPanel(true); } }, "×") : null), info);
  if (name) audioInfo(name).then((r) => {
    info.textContent = "";
    if (!r.ok) { info.append(el("span", { class: "bad" }, r.error || "missing")); return; }
    info.append(waveCanvas(r.wave, r.problems.length), el("span", { class: "dim" }, `${r.secs.toFixed(2)} s · ${(r.bytes / 1024).toFixed(0)} KB`));
    if (r.problems.length) {
      info.append(el("div", { class: "bad" }, r.problems.join("; ")));
      if (r.problems.some((p) => !/at most 4 MB|outside 0\.05/.test(p)) || true) info.append(el("button", { class: "small", title: "Writes a copy next to the original as mono 16-bit PCM", onclick: async () => {
        try { const f = await api("audio", { name, fix: true }); S.project.files[f.name] = f.path; delete S.audio[f.name]; slot.set(f.name); changed(); renderPanel(true); toast(`Made ${f.name}: ${f.note}`); } catch (e) { toast(e.message, true); }
      } }, "Convert to game format"));
    }
  });
  return row;
}
function knownSounds() {
  const set = new Set(Object.keys(S.project.files || {}).filter((n) => /\.wav$/i.test(n)));
  for (const f of S.modFiles || []) if (/\.wav$/i.test(f)) set.add(f);
  return [...set].sort();
}
async function loadModFiles() {
  S.modFiles = [];
  const d = S.project.source.kind === "mesh" ? S.project.source.path : "";
  if (!d) return;
  try { const r = await api("fs?path=" + encodeURIComponent(d)); S.modFiles = (r.entries || []).filter((e) => !e.dir).map((e) => e.name); } catch { /* the folder is gone */ }
}
function panelAudio(host) {
  const cols = el("div", { class: "audio-cols" }), left = el("div", { class: "acol" }), right = el("div", { class: "acol" });
  host.append(cols); cols.append(left, right);
  left.append(el("h3", {}, "Voices"), el("div", { class: "help" }, "How each sound source behaves: the engine's loops and start, the pump's relief valve, the tracks' hits and beds, the klonks, the horn, the bed, the chassis jolts and the driveline. Add a row for each, then assign its sound files on the right."));
  for (const t of ["engine_voice","pump_voice","track_voice","klonk","horn","bed_voice","jolt_voice","drive_voice","ram_voice"]) left.append(arraySection(t));
  const p = right;
  if (S.modFilesFor !== S.project.source.path) { S.modFilesFor = S.project.source.path; loadModFiles().then(() => { if (S.dock === "audio") renderDock(); }); }
  p.append(el("div", { class: "help" }, "Every sound the machine's voices play. The game takes mono, 16-bit PCM WAV files of 0.05 to 30 s, up to 4 MB each, 64 files and 16 MB in all. A file that is not in that format gets a one-click converter; the converted copy is saved next to the original. The voices' own settings are on the left."));
  const groups = audioSlots();
  if (!groups.length) p.append(el("div", { class: "note" }, "No voices yet. Add an engine voice, horn or klonk on the left, then assign its sounds here."));
  let n = 0; const seen = new Set();
  for (const g of groups) {
    p.append(el("h3", {}, g.title));
    for (const s of g.slots) { p.append(slotRow(s)); const v = s.get(); if (v && !seen.has(v)) { seen.add(v); n++; } }
    if (g.adds.length) p.append(el("div", { class: "row" }, ...g.adds.map((a) => el("button", { class: "small", onclick: () => pickFile("Pick a WAV", [".wav"], (path) => { const name = plainWavName(path), files = (S.project.files ||= {}); let use = name, k = 2; while (files[use] && files[use] !== path) use = name.replace(/\.wav$/i, `_${k++}.wav`); files[use] = path; delete S.audio[use]; a.add(use); changed(); renderPanel(true); }) }, a.label))));
  }
  p.append(el("div", { class: "row" }, el("button", { class: "small", title: "Put a WAV in the mod's files so it can be chosen above", onclick: () => pickFile("Pick a WAV to add to the mod", [".wav"], (path) => { const name = plainWavName(path), files = (S.project.files ||= {}); let use = name, k = 2; while (files[use] && files[use] !== path) use = name.replace(/\.wav$/i, `_${k++}.wav`); files[use] = path; delete S.audio[use]; changed(); toast("Added " + use); renderPanel(true); }) }, "Add a WAV to the mod…")));
  p.append(el("h3", {}, "Totals"), el("div", { class: n > 64 ? "bad" : "dim" }, `${n} of 64 files`));
  const tot = el("div", { class: "dim" }, "…"); p.append(tot);
  Promise.all([...seen].map((f) => audioInfo(f))).then((rs) => { const b = rs.reduce((s, r) => s + (r.bytes || 0), 0); tot.textContent = `${(b / 1e6).toFixed(2)} MB of 16 MB`; if (b > 16e6) tot.className = "bad"; });
}

// ---------------------------------------------------------------- tabs and panels
// ---------------------------------------------------------------- docked workspace: outliner + checks (left), viewport + bottom dock (centre), properties (right)
const RIGHT_TABS = [["props", "Properties"], ["mod", "Mod Info"], ["check", "Export"]];
const DOCK_TABS = [["signals", "Signals"], ["audio", "Audio"], ["paint", "Paint"], ["joints", "Joints & rams"], ["drive", "Drive"], ["controls", "Controls"], ["extras", "Extras"]];
const TABS = [...RIGHT_TABS, ...DOCK_TABS];
S.dock = "signals"; S.rtab = "props";
const isDockTab = (id) => DOCK_TABS.some(([d]) => d === id);
const isRightTab = (id) => RIGHT_TABS.some(([d]) => d === id);
function goTab(id) {
  if (id === "bodies") { if (bodies().length) selectItem("body", 0); return; }
  if (id === "model" || id === "parts") id = "props";
  if (isRightTab(id)) { S.rtab = id; if (!L.right) { L.right = true; applyLayout(); } renderTabs(); renderPanel(); return; }
  if (!isDockTab(id)) id = "signals";
  S.dock = id; if (!L.bottom || L.bc) { L.bottom = true; L.bc = false; applyLayout(); }
  renderTabs(); renderDock();
}
const LKEY = "dt-layout";
const L = Object.assign({ lw: 250, rw: 400, bh: 330, lh: 220, left: true, right: true, bottom: true, bc: false, lc: false }, (() => { try { return JSON.parse(localStorage.getItem(LKEY) || "{}"); } catch { return {}; } })());
function applyLayout() {
  const ws = $("#ws"), cc = $("#centercol"), lf = $("#left");
  ws.style.gridTemplateColumns = `${L.left ? L.lw + "px 5px" : "0 0"} minmax(0,1fr) ${L.right ? "5px " + L.rw + "px" : "0 0"}`;
  cc.style.gridTemplateRows = `30px minmax(0,1fr) ${L.bottom ? "5px " + (L.bc ? 30 : L.bh) + "px" : "0 0"}`;
  lf.style.gridTemplateRows = `minmax(0,1fr) 5px ${L.lc ? 30 : L.lh}px`;
  $("#sp-left").hidden = !!L.lc; $("#console").hidden = !!L.lc; $("#l-collapse").textContent = L.lc ? "▴" : "▾";
  lf.hidden = $("#sp-l").hidden = !L.left; $("#side").hidden = $("#sp-r").hidden = !L.right; $("#sp-b").hidden = !L.bottom || !!L.bc; $("#d-bottom").hidden = !L.bottom; $("#dockbody").hidden = !!L.bc; $("#d-collapse").textContent = L.bc ? "▴" : "▾";
  try { localStorage.setItem(LKEY, JSON.stringify(L)); } catch { /* storage is off */ }
  redraw();
}
function splitter(id, key, axis, min, max, dir) {
  const h = $(id);
  h.addEventListener("mousedown", (e) => {
    e.preventDefault(); h.classList.add("on");
    const start = axis === "x" ? e.clientX : e.clientY, v0 = L[key];
    const mv = (m) => { L[key] = Math.round(Math.max(min, Math.min(max, v0 + dir * ((axis === "x" ? m.clientX : m.clientY) - start)))); applyLayout(); };
    const up = () => { h.classList.remove("on"); removeEventListener("mousemove", mv); removeEventListener("mouseup", up); };
    addEventListener("mousemove", mv); addEventListener("mouseup", up);
  });
  h.addEventListener("dblclick", () => { const d = { lw: 250, rw: 400, bh: 330, lh: 220 }; L[key] = d[key]; applyLayout(); });
}
function initLayout() {
  splitter("#sp-l", "lw", "x", 180, 520, 1); splitter("#sp-r", "rw", "x", 300, 760, -1); splitter("#sp-b", "bh", "y", 120, 720, -1); splitter("#sp-left", "lh", "y", 90, 520, -1);
  $("#m-tools").onclick = (e) => menu(e.currentTarget, [{ label: "Controls…", hint: "bindings", run: () => openControls() }, { label: "Scripts…", hint: "step, cab, render", run: () => openScripts() }, { label: "Driver rigging…", hint: "hands, feet, wheel", run: () => openDriver() }]);
  $("#m-view").onclick = (e) => {
    const t = (k, label) => ({ label: (L[k] ? "✓  " : "      ") + label, run: () => { L[k] = !L[k]; applyLayout(); } });
    menu(e.currentTarget, [t("left", "Outliner and checks"), t("right", "Properties"), t("bottom", "Bottom panel"), "-",
      { label: "Reset layout", run: () => { Object.assign(L, { lw: 250, rw: 400, bh: 330, lh: 220, left: true, right: true, bottom: true, bc: false, lc: false }); applyLayout(); } }]);
  };
  $("#d-collapse").onclick = () => { L.bc = !L.bc; applyLayout(); if (!L.bc) renderDock(); };
  $("#dhead").addEventListener("dblclick", (e) => { if (!e.target.closest("button")) { L.bc = !L.bc; applyLayout(); if (!L.bc) renderDock(); } });
  $("#outl-add").onclick = () => newBodyDialog();
  $("#l-collapse").onclick = () => { L.lc = !L.lc; applyLayout(); if (!L.lc) renderChecks(); };
  $("#lhead").addEventListener("dblclick", (e) => { if (!e.target.closest("button")) { L.lc = !L.lc; applyLayout(); if (!L.lc) renderChecks(); } });
  $("#outliner").addEventListener("contextmenu", (e) => outlinerMenu(e, null));
  $("#outl-filter").addEventListener("input", () => renderOutliner());
  $("#outliner").addEventListener("keydown", outlinerKeys);
  $("#outliner").addEventListener("scroll", () => { if (S.outVirt) paintOutliner(false); }, { passive: true });
  $("#outliner").addEventListener("mousedown", () => $("#outliner").focus({ preventScroll: true }));
  applyLayout();
}
// ---------------------------------------------------------------- properties: what the outliner selected, edited on the right
S.osel = null; // { table, index }: a row of the item (a body, a joint, a unit) chosen in the outliner or the viewport
function selectItem(table, index) {
  const field = { body: "center_of_mass", seat: "eye", winch: "mount" }[table] || "at";
  S.osel = { table, index }; S.sel = new Set(); S.selOverlay = { table, index, field }; S.rtab = "props";
  // a ram has no point of its own: it turns its joint, so the joint's pivot and axis handles are the ram's
  if (table === "ram") { const ji = joints().findIndex((j) => j.name === (item().ram || [])[index]?.joint); if (ji >= 0) S.selOverlay = { table: "joint", index: ji, field: "at" }; }
  applyObjectStyles(); buildOverlays(); renderPanel(); renderOutliner();
}
function selectUnit(table, name) { const i = (item()[table] || []).findIndex((r) => r.name === name); if (i >= 0) selectItem(table, i); else goTab("extras"); }
// a finding's "where" (body[2], joint[1] ...) opens that row's properties; anything else opens the dock tab that holds it
function goWhere(where) {
  const m = /^([a-z_]+)\[(\d+)\]/.exec(where || "");
  if (m && item()[m[1]]?.[Number(m[2]) - 1]) { selectItem(m[1], Number(m[2]) - 1); return; }
  const t = tabOfWhere(where); if (t === "bodies") { if (bodies().length) selectItem("body", 0); return; } goTab(t);
}
function propTarget() {
  if (S.sel.size) return { kind: "parts" };
  const o = S.osel;
  if (o && rowAt(o.table, o.index)) return { kind: "item", table: o.table, index: o.index };
  return { kind: "none" };
}
function panelProperties(p) {
  const t = propTarget(), it = item(), title = $("#prop-title");
  if (t.kind === "parts") {
    title.textContent = `· ${S.sel.size} part${S.sel.size === 1 ? "" : "s"}`;
    const names = [...S.sel];
    p.append(el("h3", {}, "Selected parts"));
    p.append(el("div", { class: "pparts" }, ...names.slice(0, 80).map((n) => { const b = bindOf(n); return el("div", { class: "pr" }, el("span", {}, n), el("span", {}, b.body ? `${b.body} · ${b.src}` : "no body")); })));
    if (names.length > 80) p.append(el("div", { class: "help" }, `${names.length - 80} more`));
    p.append(el("h3", {}, "Ride a body"), bindControls(S.sel));
    if (S.project.source.kind === "blend") {
      const parts = partNames(), to = el("select", {}, ...parts.map((x) => el("option", { value: x }, x)));
      const apply = (f) => { for (const name of S.sel) (S.project.assign ||= {})[name] = f(S.project.assign[name]); changed(); renderPanel(true); };
      p.append(el("h3", {}, "Model part"), el("div", { class: "row" }, el("div", { class: "f" }, to), el("button", { onclick: () => apply(() => ({ part: to.value })) }, "Assign to part"), el("button", { onclick: () => apply(() => ({ exclude: true })) }, "Leave out")));
    }
    p.append(el("h3", {}, "Actions"), el("div", { class: "row" }, el("button", { class: "primary", onclick: () => newBodyDialog() }, "New body from these parts…"), el("button", { onclick: () => frameBox(selectionBox()) }, "Frame (F)")));
    return;
  }
  if (t.kind === "item") {
    const { table, index } = t, row = rowAt(table, index), spec = S.schema.tables[table];
    title.textContent = `· ${table.replace(/_/g, " ")}${row.name ? " “" + row.name + "”" : ""}`;
    p.append(spec.array === false ? singleSection(table) : arraySection(table, { only: index }));
    if (row.name && (GRAPH_COL[table] !== undefined || table === "joint")) { const miss = missingInputs(table, row); p.append(el("h3", {}, "Connections", el("span", { class: "sp" }), miss.length ? el("span", { class: "warnchip", title: "required but empty" }, "needs " + miss.join(", ")) : null, el("button", { class: "small", title: "Show this unit in the signal graph", onclick: () => goTab("signals") }, "in graph")), connectionsView(table, row)); }
    if (table === "body") {
      const mine0 = (S.scene?.objects || []).map((o) => o.name).filter((n) => { const a = S.project.source.kind === "blend" ? assignOf(n) : { part: true }; return a.part && bindOf(n).body === row.name; });
      p.append(el("h3", {}, "Shapes"), bodyShapeTools(row, mine0), modeButtons(), el("div", { class: "row" }, el("button", { title: "Set the selected shape to the bounding box of the selected objects", onclick: boxFromSelection }, "Selected shape ← selected objects")), fitTool());
      const mine = (S.scene?.objects || []).map((o) => o.name).filter((n) => { const a = S.project.source.kind === "blend" ? assignOf(n) : { part: true }; return a.part && bindOf(n).body === row.name; });
      p.append(el("h3", {}, "Parts on this body", el("span", { class: "sp" }), el("span", { class: "dim" }, mine.length)), el("div", { class: "pparts" }, ...mine.slice(0, 120).map((n) => el("div", { class: "pr", style: "cursor:pointer", onclick: () => outlinerPick(n, false) }, el("span", {}, n)))));
      if (S.project.source.kind === "blend") {
        const pi = S.project.parts.findIndex((q) => q.name === row.part);
        p.append(el("h3", {}, "Model part"), pi >= 0 ? partEditor(S.project.parts[pi], pi) : el("div", { class: "help" }, "No model part yet: move some parts onto this body (drag them in the outliner, or right-click them) and one is made."));
      }
    }
    if (table === "joint") {
      p.append(jointTools(row));
      (it.ram || []).forEach((r, ri) => { if (r.joint === row.name) p.append(el("h3", {}, "Ram on this joint"), arraySection("ram", { only: ri })); });
    }
    return;
  }
  title.textContent = "";
  const n = (k) => (it[k] || []).length;
  p.append(el("h3", {}, "Nothing selected"), el("div", { class: "help" }, "Pick a body, a joint, a unit or some parts in the Outliner (or click them in the viewport) and edit them here. Paint, the joints and ram tables, drive, controls and extras are the tabs of the panel along the bottom; the mod's details and its items are under Mod, and the exporter is under Export."),
    el("div", { class: "help" }, `${n("body")} bodies · ${n("joint")} joints · ${n("ram")} rams · ${n("control")} controls · ${n("engine")} engines`),
    el("div", { class: "row" }, el("button", { onclick: () => newBodyDialog() }, "New body…")));
}
// ---- new bodies, deleting them, moving parts between bodies
function newBodyDialog(parent) {
  if (!S.project || S.project.source.kind === "none") { toast("Open a model first.", true); return; }
  if (!bodies().length) { addRootBody(); return; }
  const close = modal("New body", moverWizard({ simple: true, parent: parent || (S.osel?.table === "body" ? bodies()[S.osel.index]?.name : null), control: false, name: "body", onDone: () => close() }), [{ label: "Cancel" }]);
}
function addRootBody() {
  const it = item(), name = uniqueName("hull", (it.body || []).map((b) => b.name));
  const pts = S.sel.size && !isPosed() ? selectedPoints(60000) : [];
  const shape = pts.length >= 16 ? fitBoxes(pts, 1, 0, 0.0) : [{ box: [1, 0.5, 2], at: [0, 1, 0] }];
  const body = { name, mass: 1000, shape }; if (S.project.source.kind !== "blend" && S.sel.size) body.part = [...S.sel][0];
  (it.body ||= []).push(body);
  if (S.sel.size) bindToBody(new Set(S.sel), name);
  changed(); selectItem("body", it.body.length - 1); toast(`Added the root body ${name}.`);
}
function deleteBody(i) {
  const it = item(), b = it.body[i]; if (!b) return;
  if (i === 0 && it.body.length > 1) { toast("The first body is the root: other bodies hang from it. Delete the others first.", true); return; }
  const js = (it.joint || []).filter((j) => j.child === b.name || j.parent === b.name).map((j) => j.name);
  it.body.splice(i, 1); if (!it.body.length) delete it.body;
  if (js.length) { it.joint = (it.joint || []).filter((j) => !js.includes(j.name)); it.ram = (it.ram || []).filter((r) => !js.includes(r.joint)); if (!it.joint.length) delete it.joint; if (!it.ram.length) delete it.ram; }
  for (const k of Object.keys(S.project.bind || {})) if (S.project.bind[k] === b.name) delete S.project.bind[k];
  S.osel = null; S.selOverlay = null; changed(); renderPanel(); renderOutliner();
  toast(`Deleted ${b.name}${js.length ? " and its joint" + (js.length > 1 ? "s" : "") + " " + js.join(", ") : ""}. Rows that still name it are listed under Checks.`);
}
function dropParts(names, bodyName) {
  if (!names?.length) return;
  if (bodyName) bindToBody(new Set(names), bodyName);
  else if (S.project.source.kind === "blend") { for (const n of names) (S.project.assign ||= {})[n] = { exclude: true }; toast(`${names.length} object(s) left out.`); changed(); renderPanel(true); }
  else bindToBody(new Set(names), "");
  renderOutliner();
}
function outlinerMenu(ev, ctx) {
  ev.preventDefault(); ev.stopPropagation();
  const items = [];
  const bs = bodies();
  if (ctx?.part) {
    const names = S.sel.has(ctx.part) ? [...S.sel] : [ctx.part];
    items.push({ head: names.length > 1 ? `${names.length} parts` : ctx.part });
    for (const b of bs) items.push({ label: "Move to " + b.name, run: () => dropParts(names, b.name) });
    items.push("-", { label: `Select all “${nameToken(ctx.part)}…” (${similarTo(ctx.part).length})`, run: () => setSelection(similarTo(ctx.part), false) }, { label: "Hide", run: () => { S.sel = new Set(names); hideSelected(); } },
      { label: "New body from these parts…", run: () => { S.sel = new Set(names); renderPanel(true); newBodyDialog(); } },
      { label: "New item from these parts…", run: () => { S.sel = new Set(names); renderPanel(true); newItemDialog(); } });
  } else if (ctx?.body != null) {
    const b = bs[ctx.body];
    items.push({ head: b.name }, { label: "New child body…", run: () => newBodyDialog(b.name) });
    if (S.sel.size) items.push({ label: `Move ${S.sel.size} selected part${S.sel.size > 1 ? "s" : ""} here`, run: () => dropParts([...S.sel], b.name) });
    items.push({ label: "New item from this body's parts…", run: () => { S.osel = { table: "body", index: ctx.body }; newItemDialog(); } }, "-", { label: "Delete body", run: () => deleteBody(ctx.body) });
  } else {
    if (S.sel.size) { items.push({ head: `${S.sel.size} selected` }); for (const b of bs) items.push({ label: "Assign to " + b.name, run: () => dropParts([...S.sel], b.name) }); items.push("-"); }
    items.push({ label: "New body…", run: () => newBodyDialog() });
    if (S.sel.size) items.push({ label: "New body from the selected parts…", run: () => newBodyDialog() });
  }
  menu({ x: ev.clientX, y: ev.clientY }, items);
}
// ---- outliner: bodies with their joints and the model parts that ride them, then the machine's other units
S.outOpen = new Set(); S.outClosed = new Set(); // outOpen: bodies unfolded; outClosed: the Bodies / Units groups folded away (kept apart, so unfolding restores the tree)
function renderOutliner() {
  const box = $("#outliner"); if (!box) return; const keepTop = box.scrollTop;
  const sig = JSON.stringify([S.osel, [...S.sel].slice(0, 200)]), reveal = sig !== S.outSig; S.outSig = sig;
  if (!S.project || S.project.source.kind === "none") { S.outRows = []; S.outVirt = false; box.replaceChildren(el("div", { class: "empty" }, "Nothing open yet. Use File → Project library.")); return; }
  const it = item(), bs = it.body || [], blend = S.project.source.kind === "blend", filt = ($("#outl-filter").value || "").trim().toLowerCase();
  const groups = new Map(bs.map((b) => [b.name, []])), left = [];
  for (const o of S.scene?.objects || []) {
    if (blend) { const a = assignOf(o.name); if (a.exclude || !a.part) { left.push(o.name); continue; } }
    const b = bindOf(o.name).body; (groups.get(b) || left).push(o.name);
  }
  if (reveal && S.sel.size) for (const n of [...S.sel].slice(0, 60)) { const left0 = blend && (assignOf(n).exclude || !assignOf(n).part); S.outOpen.add(left0 ? "left" : "b:" + bindOf(n).body); }
  if (S.outOpenInit !== S.project.itemId + "|" + S.project.source.path) { S.outOpenInit = S.project.itemId + "|" + S.project.source.path; S.outOpen = new Set(bs[0] ? ["b:" + bs[0].name] : []); }
  const rows = [], rowEl = (depth, o) => {
    const r = el("div", { class: "tr" + (o.sel ? " sel" : "") + (o.sub ? " sub" : "") + (o.ex ? " ex" : ""), style: `--d:${depth}`, title: o.title || "", onclick: o.onclick },
      el("span", { class: "ch", onclick: o.toggle ? (e) => { e.stopPropagation(); o.toggle(); } : null }, o.toggle ? (o.open ? "▼" : "▶") : ""),
      o.color ? el("span", { class: "sw", style: `background:${o.color}` }) : null, el("span", { class: "nm" }, o.name), o.ct != null ? el("span", { class: "ct" }, o.ct) : null);
    if (o.drag) { r.draggable = true; r.addEventListener("dragstart", (e) => { const names = S.sel.has(o.drag) ? [...S.sel] : [o.drag]; e.dataTransfer.setData("text/plain", JSON.stringify({ dt: "parts", names })); e.dataTransfer.effectAllowed = "move"; }); }
    if (o.drop) {
      r.addEventListener("dragover", (e) => { e.preventDefault(); e.dataTransfer.dropEffect = "move"; r.classList.add("drop"); });
      r.addEventListener("dragleave", () => r.classList.remove("drop"));
      r.addEventListener("drop", (e) => { e.preventDefault(); r.classList.remove("drop"); try { const d = JSON.parse(e.dataTransfer.getData("text/plain")); if (d.dt === "parts") o.drop(d.names); } catch { /* not ours */ } });
    }
    if (o.ctx) r.addEventListener("contextmenu", (e) => outlinerMenu(e, o.ctx));
    r._o = o; return r;
  };
  const row = (depth, o) => rows.push({ h: OUT_ROW_H, o, make: () => rowEl(depth, o) });
  const flip = (k) => () => { S.outOpen.has(k) ? S.outOpen.delete(k) : S.outOpen.add(k); renderOutliner(); };
  const partRows = (names, depth, bodyName) => {
    const shown = names.filter((n) => !filt || n.toLowerCase().includes(filt));
    for (const n of shown) row(depth, { name: n, sel: S.sel.has(n), sub: true, ex: blend && assignOf(n).exclude, drag: n, drop: bodyName ? (names) => dropParts(names, bodyName) : null, ctx: { part: n }, onclick: (e) => outlinerPick(n, e.ctrlKey || e.metaKey) });
  };
  const grpHead = (key, label, n) => {
    const closed = S.outClosed.has(key) && !filt; // a filter shows its matches whatever is folded
    rows.push({ h: OUT_GRP_H, grp: true, o: {}, make: () => el("div", { class: "tgrp clk", title: closed ? "Unfold: the tree comes back as it was" : "Fold away", onclick: () => { S.outClosed.has(key) ? S.outClosed.delete(key) : S.outClosed.add(key); renderOutliner(); } }, el("span", { class: "ch" }, closed ? "▶" : "▼"), label, el("span", { class: "ct" }, n)) });
    return !closed;
  };
  const showBodies = grpHead("bodies", "Bodies", bs.length);
  if (showBodies) bs.forEach((b, bi) => {
    const parts = groups.get(b.name) || [], key = "b:" + b.name, open = S.outOpen.has(key) || (!!filt && parts.some((n) => n.toLowerCase().includes(filt)));
    row(0, { name: b.name, color: "#" + BODY_COLORS[bi % BODY_COLORS.length].toString(16).padStart(6, "0"), ct: parts.length, open, toggle: flip(key), sel: S.osel?.table === "body" && S.osel.index === bi && !S.sel.size, drop: (names) => dropParts(names, b.name), ctx: { body: bi },
      title: `${b.mass ?? "?"} kg, ${(b.shape || []).length} shape(s)`, onclick: () => selectItem("body", bi) });
    if (open) {
      joints().forEach((j, ji) => { if (j.child === b.name) row(1, { name: `${j.name}  (${j.kind} from ${j.parent})`, sub: true, sel: S.osel?.table === "joint" && S.osel.index === ji && !S.sel.size, onclick: () => selectItem("joint", ji) }); });
      (b.shape || []).forEach((sh, si) => { const dims = sh.box ? sh.box.map((v) => (v * 2).toFixed(1)).join("×") : sh.profile ? "profile" : sh.hopper ? "hopper" : "shape"; row(1, { name: `box ${si + 1}  ${dims}`, sub: true, sel: S.selOverlay?.table === "body" && S.selOverlay.index === bi && S.selOverlay.sub === "shape" && S.selOverlay.si === si, onclick: () => selectOverlay({ table: "body", index: bi, sub: "shape", si, field: "at", label: `${b.name} shape ${si + 1}` }) }); });
      partRows(parts, 1, b.name);
    }
  });
  if (showBodies && left.length && S.settings.hideLeftOut !== true) { const open = S.outOpen.has("left") || !!filt; row(0, { name: blend ? "Left out of the model" : "Other parts", ct: left.length, open, toggle: flip("left"), onclick: flip("left"), drop: (names) => dropParts(names, "") }); if (open) partRows(left, 1, null); }
  const units = unitRows();
  if (units.length && grpHead("units", "Units", units.length)) {
    for (const u of units) { if (filt && !u.name.toLowerCase().includes(filt)) continue; row(0, { name: u.name, ct: u.table.replace(/_/g, " "), sel: S.osel?.table === u.table && item()[u.table]?.[S.osel.index]?.name === u.name && !S.sel.size, onclick: () => selectUnit(u.table, u.name) }); }
  }
  S.outRows = rows; S.outTops = [0]; for (const r of rows) S.outTops.push(S.outTops[S.outTops.length - 1] + r.h);
  S.outVirt = rows.length > OUT_VIRTUAL_AT; S.outA = S.outB = -1;
  box.scrollTop = keepTop; paintOutliner(true);
  if (reveal) { const i = rows.findIndex((r) => r.o.sel); if (i >= 0) outlinerShow(i); }
}
// a long list is drawn a window at a time (spacers stand for the rest); a short one is drawn whole
const OUT_ROW_H = 24, OUT_GRP_H = 30, OUT_VIRTUAL_AT = 300;
function paintOutliner(force) {
  const box = $("#outliner"), rows = S.outRows || [], tops = S.outTops || [0];
  if (!S.outVirt) { if (force) box.replaceChildren(...rows.map((r) => r.make())); return; }
  const at = (y) => { let lo = 0, hi = rows.length - 1; while (lo < hi) { const m = (lo + hi) >> 1; if (tops[m + 1] > y) hi = m; else lo = m + 1; } return lo; };
  const keep = box.scrollTop, vh = box.clientHeight || 600, pad = OUT_ROW_H * 12;
  const a = at(Math.max(0, keep - 4 - pad)), b = Math.min(rows.length, at(Math.max(0, keep - 4 + vh + pad)) + 1);
  if (!force && a === S.outA && b === S.outB) return; S.outA = a; S.outB = b;
  const gap = (h) => el("div", { style: `height:${Math.max(0, h)}px;flex:none` });
  box.replaceChildren(gap(tops[a]), ...rows.slice(a, b).map((r) => r.make()), gap(tops[rows.length] - tops[b]));
  if (box.scrollTop !== keep) box.scrollTop = keep;
}
// scroll row i into view (rows have fixed heights, so this works on rows that are not drawn)
function outlinerShow(i) {
  const box = $("#outliner"), tops = S.outTops || [], y = (tops[i] ?? 0) + 4, h = S.outRows[i]?.h || OUT_ROW_H, vh = box.clientHeight;
  if (y < box.scrollTop) box.scrollTop = Math.max(0, y - 2 * OUT_ROW_H); else if (y + h > box.scrollTop + vh) box.scrollTop = y + h - vh + OUT_ROW_H;
  paintOutliner(false);
}
// arrow keys move through the rows; left and right close and open a body
function outlinerKeys(e) {
  const rows = (S.outRows || []).filter((r) => !r.grp).map((r) => ({ _o: r.o, row: r })); if (!rows.length) return;
  let i = rows.findIndex((r) => r._o.sel); const cur = rows[i];
  const go = (j) => { j = Math.max(0, Math.min(rows.length - 1, j)); const o = rows[j]._o; if (o?.onclick) { e.preventDefault(); o.onclick({ ctrlKey: false, metaKey: false }); const k = S.outRows.findIndex((r) => r.o.sel); if (k >= 0) outlinerShow(k); } };
  if (e.key === "ArrowDown") go(i < 0 ? 0 : i + 1);
  else if (e.key === "ArrowUp") go(i < 0 ? 0 : i - 1);
  else if (e.key === "Home") go(0);
  else if (e.key === "End") go(rows.length - 1);
  else if ((e.key === "ArrowLeft" || e.key === "ArrowRight") && cur?._o?.toggle) { if ((e.key === "ArrowRight") !== !!cur._o.open) { e.preventDefault(); cur._o.toggle(); } }
}
function outlinerPick(name, additive) {
  if (additive) { S.sel.has(name) ? S.sel.delete(name) : S.sel.add(name); } else S.sel = new Set([name]);
  S.selOverlay = null; S.osel = null; S.rtab = "props"; applyObjectStyles(); buildOverlays(); renderPanel(true); renderOutliner();
}
// ---- the bottom-left panel: Checks, Pose and Stats
S.ltab = "checks"; S.statClosed = new Set();
function statGroups() {
  const it = item(), blend = S.project.source.kind === "blend", mesh = S.mesh && !S.mesh.error ? S.mesh : null, n = (k) => (it[k] || []).length;
  const mb = (b) => (b / 1048576).toFixed(2) + " MB";
  const fs = S.findings || [], ne = fs.filter((f) => f.level === "error").length;
  const model = [];
  if (mesh) {
    model.push({ label: "Mesh file", value: mb(mesh.bytes), at: mesh.bytes, max: 16 * 1048576, of: "16 MB" },
      { label: "Parts", value: mesh.parts.length, at: mesh.parts.length, max: 1024, of: "1024" },
      { label: "Primitives", value: mesh.prims, at: mesh.prims, max: 2048, of: "2048" },
      { label: "Triangles", value: mesh.triangles.toLocaleString() },
      { label: "Vertices", value: (mesh.vertices || 0).toLocaleString() },
      { label: "Paint areas", value: (mesh.areas || []).length, at: (mesh.areas || []).length, max: 32, of: "32" });
  } else {
    model.push({ label: "Model objects", value: (S.scene?.objects || []).length }, { label: "Model parts", value: (S.project.parts || []).length, at: (S.project.parts || []).length, max: 1024, of: "1024" },
      { label: "Paint areas", value: Object.keys(S.project.areas || {}).length, at: Object.keys(S.project.areas || {}).length, max: 32, of: "32" }, { label: "Mesh file", value: blend ? "built on export" : "—" });
  }
  const totalMass = (it.body || []).reduce((s, b) => s + (Number(b.mass) || 0), 0), heavy = (it.body || []).reduce((a, b) => ((Number(b.mass) || 0) > (Number(a?.mass) || 0) ? b : a), null);
  const shapes = (it.body || []).reduce((s, b) => s + (b.shape || []).length, 0), maxShapes = (it.body || []).reduce((m, b) => Math.max(m, (b.shape || []).length), 0);
  const machine = [{ label: "Bodies", value: n("body") }, { label: "Collision shapes", value: shapes }, { label: "Most shapes on one body", value: maxShapes, at: maxShapes, max: 32, of: "32" },
    { label: "Total mass", value: Math.round(totalMass).toLocaleString() + " kg" }, { label: "Heaviest body", value: heavy ? `${heavy.name} ${Math.round(heavy.mass).toLocaleString()} kg` : "—", at: heavy ? heavy.mass : 0, max: 100000, of: "100,000 kg" },
    { label: "Joints", value: n("joint") }, { label: "Rams", value: n("ram") }, { label: "Pumps", value: n("pump") }, { label: "Engines", value: n("engine") }, { label: "Seats", value: n("seat") },
    { label: "Controls", value: n("control") + n("filter") }, { label: "Track pairs", value: n("track_pair") }, { label: "Axles", value: n("axle") }];
  const slots = audioSlots().flatMap((g) => g.slots.map((s) => s.get()).filter((v) => typeof v === "string" && v)), names = [...new Set(slots)];
  const sound = [{ label: "Sound files", value: names.length, at: names.length, max: 64, of: "64" }, { id: "wavbytes", label: "Sound size", value: "…", max: 16e6, of: "16 MB" }, { id: "wavlong", label: "Longest sound", value: "…", max: 30, of: "30 s" }];
  const checks = [{ label: "Errors", value: ne, bad: ne > 0 }, { label: "Warnings", value: fs.length - ne }];
  return { groups: [["Model", model], ["Machine", machine], ["Sound", sound], ["Checks", checks]], names };
}
function renderStats(box) {
  const { groups, names } = statGroups();
  for (const [title, rows] of groups) {
    const closed = S.statClosed.has(title);
    box.append(el("div", { class: "sgh", onclick: () => { closed ? S.statClosed.delete(title) : S.statClosed.add(title); renderChecks(); } }, el("span", { class: "ch" }, closed ? "▶" : "▼"), title));
    if (closed) continue;
    for (const r of rows) {
      const line = el("div", { class: "stat", "data-id": r.id || "" }, el("span", { class: "sl" }, r.label), el("span", { class: "sv" + (r.bad ? " bad" : "") }, String(r.value)), r.of ? el("span", { class: "so" }, "of " + r.of) : null);
      const bar = (at) => { const f = Math.min(1, Math.max(0, at / r.max)); line.style.setProperty("--f", (f * 100).toFixed(1) + "%"); line.classList.toggle("warn", f > 0.8 && f <= 1); line.classList.toggle("over", f > 1); line.classList.add("hasbar"); };
      if (r.max && r.at != null) bar(r.at);
      box.append(line);
    }
  }
  Promise.all(names.map((f) => audioInfo(f))).then((rs) => {
    const b = rs.reduce((s, r) => s + (r.bytes || 0), 0), long = rs.reduce((m, r) => Math.max(m, r.secs || 0), 0);
    const set = (id, text, at, max) => { const l = box.querySelector(`[data-id=${id}] .sv`); if (!l) return; l.textContent = text; const line = l.parentElement, f = Math.min(1, at / max); line.style.setProperty("--f", (f * 100).toFixed(1) + "%"); line.classList.add("hasbar"); line.classList.toggle("warn", f > 0.8 && f <= 1); line.classList.toggle("over", f > 1); };
    set("wavbytes", (b / 1048576).toFixed(2) + " MB", b, 16e6); set("wavlong", long ? long.toFixed(2) + " s" : "—", long, 30);
  });
}
function renderChecks() {
  const box = $("#console"), tabs = $("#ltabs"); if (!box || !tabs) return;
  const fs = S.findings || [], ne = fs.filter((f) => f.level === "error").length, nw = fs.length - ne;
  tabs.textContent = "";
  for (const [id, label] of [["checks", "Checks"], ["pose", "Pose"], ["stats", "Stats"]])
    tabs.append(el("button", { class: "dt" + (S.ltab === id ? " on" : ""), onclick: () => { S.ltab = id; if (L.lc) { L.lc = false; applyLayout(); } renderChecks(); } }, label,
      id === "checks" ? (ne ? el("span", { class: "badge" }, ne) : nw ? el("span", { class: "badge w" }, nw) : null) : null));
  const top = box.scrollTop; box.textContent = "";
  if (!S.project || S.project.source.kind === "none") return;
  if (S.ltab === "pose") {
    box.append(el("div", { class: "row" }, el("button", { class: "small", title: "Put every joint back to 0", onclick: () => { S.pose = {}; buildOverlays(); renderChecks(); } }, "Rest pose"), el("span", { class: "dim" }, "drag a slider to swing a joint")), poseControls());
  } else if (S.ltab === "stats") renderStats(box);
  else if (!fs.length) box.append(el("div", { class: "empty ok" }, "All checks pass."));
  else for (const f of fs) box.append(el("div", { class: "find " + f.level, onclick: () => goWhere(f.where) }, el("span", { class: "l" }, f.level === "error" ? "ERROR" : "warn"), el("span", { class: "w", title: f.where }, f.where), el("span", {}, f.msg)));
  box.scrollTop = top;
}
function renderTabs() {
  const badge = (id) => { const fs = S.findings.filter((f) => tabOfWhere(f.where) === id), ne = fs.filter((f) => f.level === "error").length, nw = fs.length - ne; return ne ? el("span", { class: "badge" }, ne) : nw ? el("span", { class: "badge w" }, nw) : null; };
  const rt = $("#rtabs"); rt.textContent = "";
  const nErr = (S.findings || []).filter((f) => f.level === "error").length;
  for (const [id, label] of RIGHT_TABS) rt.append(el("button", { class: "dt" + (S.rtab === id ? " on" : ""), onclick: () => goTab(id) }, label, id === "check" ? (nErr ? el("span", { class: "badge" }, nErr) : null) : id === "props" ? null : badge(id)));
  const dt = $("#dtabs"); dt.textContent = "";
  for (const [id, label] of DOCK_TABS) dt.append(el("button", { class: "dt" + (S.dock === id ? " on" : ""), onclick: () => goTab(id) }, label, badge(id)));
  renderViewTabs();
  renderOutliner(); renderChecks();
}
// one tab per item of the mod along the top of the viewport; the active one carries the unsaved dot
function renderViewTabs() {
  const box = $("#vtabs"), dot = $("#vt-dirty"); if (!box) return;
  const items = S.items?.length ? S.items : [{}];
  box.textContent = "";
  if ((S.docs || []).length > 1) {
    S.docs.forEach((d, i) => {
      const on = i === S.doc, un = on ? dirty : !!S.docDirty?.[i];
      box.append(el("span", { class: "ptab" + (on ? " on" : ""), title: d.path || "not saved", onclick: () => switchDoc(i) }, el("span", {}, d.name || "Untitled"), un ? el("i", { class: "pdot" }) : null,
        el("button", { class: "px", title: "Close this project", onclick: (e) => { e.stopPropagation(); closeDoc(i); } }, "✕")));
    });
    box.append(el("span", { class: "psep" }));
  }
  items.forEach((x, i) => {
    const on = i === (S.activeItem || 0);
    const name = on ? (S.project?.item?.name || x.name || "Untitled") + (branchOf() === "stable" && buildsDiffer() ? "  · stable" : "") : (x.name || x.id || "Item");
    const tab = el("span", { class: "vtab" + (on ? " on" : ""), title: x.id || "", onclick: () => switchItem(i) }, el("span", on ? { id: "vt-name" } : {}, name));
    if (on) tab.append(dot);
    box.append(tab);
  });
}
function renderDock(keepScroll) {
  const p = $("#dockbody"); if (!p || !S.project || !L.bottom || L.bc) return;
  const top = keepScroll ? p.scrollTop : 0;
  p.textContent = ""; p.classList.toggle("sig", S.dock === "signals"); p.classList.toggle("wide", S.dock === "audio");
  ({ signals: panelSignals, audio: panelAudio, paint: panelPaint, joints: panelJoints, drive: panelDrive, controls: panelControls, extras: panelExtras })[S.dock](p);
  if (keepScroll) p.scrollTop = top;
}
const WHERE_TAB = { bracket: "drive", plane: "joints", coupler: "extras", s_pins: "extras", hose: "extras", hose_look: "extras", hooks: "extras", bucket: "extras", ram_voice: "audio", sound: "audio", engine_voice: "audio", pump_voice: "audio", track_voice: "audio", klonk: "audio", horn: "audio", bed_voice: "audio", jolt_voice: "audio", drive_voice: "audio", body: "bodies", wheels: "drive", axle: "drive", bogie: "drive", wheel_drive: "drive", road_drive: "drive", passenger_seat: "drive", winch: "drive", deck: "extras", rings: "extras", steer: "joints", roll_spring: "joints", container: "extras", tailgate: "extras", parts: "props", joint: "joints", ram: "joints", pump: "joints", seat: "drive", engine: "drive", track_pair: "drive", hydrostatic_drive: "drive", hitch: "drive", grade_hold: "drive", control: "controls", filter: "controls", mod: "mod", item: "mod", model: "mod", recovery: "extras" };
const tabOfWhere = (w) => WHERE_TAB[(w || "").split(/[\[. ]/)[0]] || "extras";
let panelScroll = 0;
// the right-hand tab strip follows S.rtab (a selection switches it back to Properties)
function syncRightTabs() { const labels = RIGHT_TABS.map(([id]) => id); [...document.querySelectorAll("#rtabs button")].forEach((b, i) => b.classList.toggle("on", labels[i] === S.rtab)); }
function renderPanel(keepScroll) {
  syncRightTabs();
  const p = $("#panel");
  if (keepScroll) panelScroll = p.scrollTop;
  p.textContent = ""; $("#prop-title").textContent = "";
  if (!S.project) return;
  ({ props: panelProperties, mod: panelMod, check: panelCheck })[S.rtab || "props"](p);
  if (keepScroll) p.scrollTop = panelScroll;
  $("#welcome").hidden = !!(S.scene && S.scene.objects.length) || S.project.source.kind !== "none";
  renderDock(keepScroll); renderOutliner(); renderChecks(); refreshFloats();
}

// ---------------------------------------------------------------- updates from the project's releases
async function checkForUpdates(manual) {
  try {
    await api("update/check", manual ? { force: true } : {});
    for (let i = 0; i < 60; i++) {
      const u = await api("update");
      if (u.checked && !u.checking) return showUpdate(u, manual);
      if (!u.checking && !u.checked && i > 2) return; // checking is switched off
      await new Promise((r) => setTimeout(r, 500));
    }
    if (manual) toast("The update check is taking too long: try again later.", true);
  } catch (e) { if (manual) toast(e.message, true); }
}
function showUpdate(u, manual) {
  if (u.error) { if (manual) toast("Could not check for updates: " + u.error, true); return; }
  if (!u.release) { if (manual) toast(`You have the latest version (${u.current}).`); return; }
  const r = u.release; if (r.skipped && !manual) return;
  const canInstall = r.hasAsset && r.checksum;
  const notes = (r.notes || "").trim().slice(0, 1800);
  const why = !r.hasAsset ? `This release has no ${r.asset} for this computer, so it cannot be installed from here.` : !r.checksum ? "This release publishes no checksum for its download, so it will not be installed from here (the program only installs a download it can verify)." : "";
  const close = modal("Update available", el("div", {},
    el("div", {}, el("b", {}, `Dirt Town Mod Suite ${r.version}`), ` is available. You have ${u.current}.`),
    notes ? el("pre", { class: "log", style: "margin-top:10px;max-height:230px" }, notes) : null,
    why ? el("div", { class: "note" }, why, r.page ? el("div", {}, el("a", { href: r.page, target: "_blank", style: "color:var(--acc2)" }, "Open the release page")) : null) : null,
    el("div", { class: "help" }, "The download is checked against the release's SHA-256 checksum before it replaces this program.")),
    [{ label: "Skip this version", run: async (c) => { c(); try { await api("update/skip", { version: r.version }); } catch { /* not saved */ } } }, { label: "Later" },
     ...(canInstall ? [{ label: "Update now", primary: true, run: (c) => { c(); installUpdate(r.version); } }] : [])]);
  return close;
}
async function installUpdate(version) {
  await busy("Downloading and checking the update…", async () => {
    try { await api("update/install", {}); } catch (e) { toast("Update failed: " + e.message, true); return; }
    modal("Updated", el("div", {}, `Version ${version} is installed. Restart to use it.`), [{ label: "Later" }, { label: "Restart now", primary: true, run: async (c) => { try { await api("update/restart", {}); c(); } catch (e) { toast(e.message, true); } } }]);
  });
}
// ---------------------------------------------------------------- the mod: its details, its items, and the active item's source
S.items = []; S.activeItem = 0;
async function afterItemChange(st) {
  applyState(st); S.notes = st.notes || []; S.sel = new Set(); S.osel = null; S.selOverlay = null; S.pose = {}; S.lastLog = ""; S.outSig = null; S.audio = {};
  await loadScene(); frameAll(); renderTabs(); renderPanel(); buildOverlays();
  document.title = `${S.project.item.name} — Dirt Town Mod Suite`;
}
// a new mod item made from the parts you have selected (or from the selected body's parts): it starts from the same model with just those parts, as one body
// a body with the bodies that hang from it (through joints), those joints and their rams, and the parts bound to any of them
function bodyBundle(index) {
  const it = item(), root = (it.body || [])[index]; if (!root) return null;
  const names = new Set([root.name]); let grew = true;
  while (grew) { grew = false; for (const j of it.joint || []) if (names.has(j.parent) && !names.has(j.child)) { names.add(j.child); grew = true; } }
  const joints = (it.joint || []).filter((j) => names.has(j.child) && names.has(j.parent));
  const jn = new Set(joints.map((j) => j.name));
  const bind = {}; for (const [p, b] of Object.entries(S.project.bind || {})) if (names.has(b)) bind[p] = b;
  const bodies = [root, ...(it.body || []).filter((b) => b !== root && names.has(b.name))].map(clone);
  return { bodies, joints: joints.map(clone), rams: (it.ram || []).filter((r) => jn.has(r.joint)).map(clone), bind };
}
function selectionForItem() {
  if (S.sel.size) return [...S.sel];
  if (S.osel?.table === "body") { const b = bodies()[S.osel.index], sub = new Set((bodyBundle(S.osel.index)?.bodies || []).map((x) => x.name)); if (b) return (S.scene?.objects || []).map((o) => o.name).filter((n) => sub.has(bindOf(n).body) && (S.project.source.kind !== "blend" || !assignOf(n).exclude)); }
  return [];
}
function newItemDialog(opts = {}) {
  if (!S.project || S.project.source.kind === "none") { toast("Open a model first.", true); return; }
  const names = selectionForItem(); if (!names.length) { toast("Select some parts (or a body) first.", true); return; }
  const srcBody = !S.sel.size && S.osel?.table === "body" ? bodyBundle(S.osel.index) : null; // moving a whole body: its own shapes go with it
  const blend = S.project.source.kind === "blend";
  const nm = el("input", { type: "text", value: nameToken(names[0]).replace(/_$/, "") || "new item", style: "width:100%" });
  const mv = el("input", { type: "checkbox", checked: blend, disabled: !blend });
  modal("New item from the selection", el("div", {},
    el("div", { class: "help" }, `A new item of this mod, made from the same model with only the ${names.length} selected part${names.length > 1 ? "s" : ""} as one body (boxes fitted to them). Add its seat, engine and the rest from there.`),
    el("div", { class: "row" }, el("label", {}, "name"), el("div", { class: "f" }, nm)),
    blend ? el("label", { class: "row", style: "gap:8px" }, mv, "leave these parts out of the current item") : el("div", { class: "help" }, "This item's model is a packed mesh, so the parts stay in it; the new item draws the selected ones.")),
    [{ label: "Cancel" }, { label: "Make the item", primary: true, run: async (close) => { close(); await makeItemFromSelection(names, nm.value.trim() || "New item", mv.checked, srcBody, opts.attachment); } }]);
}
async function makeItemFromSelection(names, name, leaveOut, srcBody, attachment) {
  const from = S.activeItem;
  await busy("Making the item…", async () => {
    try {
      await pushProjectNow();
      await afterItemChange(await api("item/add", { fromActive: name })); S.rtab = "mod";
      const keep = new Set(names), blend = S.project.source.kind === "blend";
      if (blend) for (const o of S.scene?.objects || []) if (!keep.has(o.name)) (S.project.assign ||= {})[o.name] = { exclude: true };
      S.sel = keep; changed(false); addRootBody(); S.sel = new Set();
      if (srcBody) { // the body as it is: its own settings, the bodies that hang from it with their joints and rams, and which model parts ride them
        const nb = item().body[item().body.length - 1], root = srcBody.bodies[0], keepName = nb.name;
        Object.assign(nb, clone(root), { name: keepName }); delete nb.origin;
        const rename = (n) => (n === root.name ? keepName : n);
        for (const b of srcBody.bodies.slice(1)) item().body.push(clone(b));
        if (srcBody.joints.length) item().joint = srcBody.joints.map((j) => ({ ...clone(j), parent: rename(j.parent) }));
        if (srcBody.rams.length) item().ram = clone(srcBody.rams);
        for (const [part, bn] of Object.entries(srcBody.bind)) (S.project.bind ||= {})[part] = rename(bn);
        changed(false);
      }
      if (attachment) { // an attachment is one body, hooks (the shaft it hangs on) and nothing a machine would have
        const pts = selectedPoints(3000, new Set(names)), top = pts.length ? Math.max(...pts.map((p) => p.y)) : 1, cx = pts.length ? pts.reduce((a, p) => a + p.x, 0) / pts.length : 0, cz = pts.length ? pts.reduce((a, p) => a + p.z, 0) / pts.length : 0;
        item().hooks = { bar: [r3(cx), r3(top), r3(cz)], ear_x: 0.5, seat_radius: 0.05 }; changed(false);
      }
      if (leaveOut && blend) {
        const to = S.activeItem; await pushProjectNow(); await afterItemChange(await api("item/switch", { index: from }));
        for (const n of names) (S.project.assign ||= {})[n] = { exclude: true };
        changed(false); await pushProjectNow(); await afterItemChange(await api("item/switch", { index: to }));
      }
      renderTabs(); renderPanel(true); renderOutliner(); toast(`New item “${name}”: one body from ${names.length} part${names.length > 1 ? "s" : ""}.`);
    } catch (e) { toast(e.message, true); }
  });
}
async function switchItem(i) {
  if (i === S.activeItem) return;
  await busy("Switching item…", async () => { try { await pushProjectNow(); await afterItemChange(await api("item/switch", { index: i })); } catch (e) { toast(e.message, true); } });
}
async function addItem(path) {
  await busy(path ? "Adding the item… (a .blend is read by Blender)" : "Adding an item…", async () => { try { await pushProjectNow(); await afterItemChange(await api("item/add", path ? { path } : {})); S.rtab = "mod"; renderTabs(); renderPanel(); if (S.project.conversion) conversionDialog(S.project.conversion); } catch (e) { failDialog("Could not add the item", path ? `${String(path).split(/[\\/]/).pop()} could not be added to this mod.` : "A new item could not be added.", e); } });
}
function removeItem(i) {
  const it = S.items[i]; if (!it) return;
  modal("Remove item", el("div", {}, `Remove “${it.name || it.id}” from this mod? Its model and settings are dropped from the project (the files on disk are not touched).`),
    [{ label: "Cancel" }, { label: "Remove", primary: true, run: async (close) => { close(); await busy("Removing…", async () => { try { await pushProjectNow(); await afterItemChange(await api("item/remove", { index: i })); } catch (e) { toast(e.message, true); } }); } }]);
}
// several projects open at once: each keeps its own mod, items, path and unsaved changes on the server; the tabs along the top switch between them
S.docDirty = {};
async function switchDoc(i) {
  if (i === S.doc) return;
  await busy("Switching project…", async () => { try {
    await pushProjectNow(); S.docDirty[S.doc] = dirty;
    const st = await api("doc/switch", { index: i });
    await afterItemChange(st); dirty = !!S.docDirty[i]; $("#vt-dirty").hidden = !dirty; renderViewTabs();
  } catch (e) { toast(e.message, true); } });
}
function closeDoc(i) {
  const un = i === S.doc ? dirty : !!S.docDirty[i], nm = S.docs[i]?.name || "this project";
  const go = async () => { await busy("Closing…", async () => { try {
    await pushProjectNow(); S.docDirty[S.doc] = dirty;
    const st = await api("doc/close", { index: i });
    // the unsaved marks follow their projects to their new positions
    const m = {}; Object.keys(S.docDirty).forEach((k) => { const n = Number(k); if (n === i) return; m[n > i ? n - 1 : n] = S.docDirty[k]; }); S.docDirty = m;
    await afterItemChange(st); dirty = !!S.docDirty[st.doc]; $("#vt-dirty").hidden = !dirty; renderViewTabs();
  } catch (e) { toast(e.message, true); } }); };
  if (!un) { go(); return; }
  modal("Close project", el("div", {}, `“${nm}” has changes that are not saved. Close it and lose them?`), [{ label: "Cancel" }, { label: "Close without saving", primary: true, run: (close) => { close(); go(); } }]);
}
function addItemMenu(anchor) {
  menu(anchor, [{ label: "From the selected parts…", run: () => newItemDialog() }, { label: "Attachment from the selected parts…", run: () => newItemDialog({ attachment: true }) }, { label: "Blank item", run: () => addItem(null) }, { label: "From a Blender file…", run: () => browse({ title: "Add an item from a Blender file", start: S.settings.lastDir || "", accept: [".blend"], hint: "The model is read by Blender and set up like a new vehicle.", onPick: addItem }) },
    { label: "From a built mod (.zip or folder)…", run: () => browse({ title: "Add the items of a built mod", start: S.settings.lastDir || "", accept: "open-mod", hint: "Every item of that mod is added to this one.", onPick: addItem }) }]);
}
function sourceSection(p) {
  const src = S.project.source;
  p.append(el("h3", {}, "Model source"));
  if (src.kind === "none") { p.append(el("div", { class: "note" }, "This item has no model yet. Open one with File → Project library (a .blend or a built mod), or add this item from a Blender file.")); return; }
  p.append(el("div", { class: "row" }, el("label", {}, "kind"), el("span", {}, src.kind === "blend" ? "Blender file" : "Mod folder (mesh)")),
    el("div", { class: "row" }, el("label", {}, "path"), el("span", { class: "dim", style: "word-break:break-all" }, src.path)));
  if (S.notes.length) p.append(...S.notes.map((n) => el("div", { class: "note" }, n)));
  if (src.kind === "blend") {
    const fw = el("select", {}, ...[["NEG_Y", "−Y (Blender default front)"], ["POS_Y", "+Y"], ["NEG_X", "−X"], ["POS_X", "+X"]].map(([v, l]) => el("option", { value: v, selected: src.forward === v }, l)));
    fw.addEventListener("change", () => { src.forward = fw.value; reloadSceneAfterFrameChange(); });
    const sc = el("input", { type: "number", step: "0.01", value: src.scale ?? 1 });
    sc.addEventListener("change", () => { src.scale = Number(sc.value) || 1; reloadSceneAfterFrameChange(); });
    p.append(el("div", { class: "row" }, el("label", { title: "The Blender axis the front of the vehicle points along" }, "front faces"), el("div", { class: "f" }, fw)),
      el("div", { class: "row" }, el("label", { title: "Multiplies the whole model" }, "scale"), el("div", { class: "f" }, sc)),
      el("div", { class: "row" }, ...["x", "y", "z"].map((a, i) => { const inp = el("input", { type: "number", step: "0.05", value: src.shift?.[i] ?? 0 }); inp.addEventListener("change", () => { src.shift ||= [0, 0, 0]; src.shift[i] = Number(inp.value) || 0; reloadSceneAfterFrameChange(); }); return el("label", { class: "dim", style: "display:flex;gap:3px;align-items:center;width:auto" }, "shift " + a, inp); })),
      el("div", { class: "row" },
        el("button", { title: "Re-read the .blend (after you saved it in Blender)", onclick: rescan }, "Re-read .blend"),
        el("button", { title: "Rebuild parts, body, tracks, seat, engine and drive from the model (replaces your current item)", onclick: autoSetup }, "Auto-setup…")));
    p.append(el("div", { class: "help" }, "Shift moves the model so the origin sits on the ground at its centre, the frame working mods use."));
  } else p.append(el("div", { class: "help" }, "The mesh is kept as it is; edit the item's numbers, colours, boxes and points. Mesh sizes are on the Stats tab."));
}
function stableLacksText() {
  const pr = S.schema.branches.stable, names = (pr.missingTables || []).map((t) => S.schema.tables[t]?.title || t);
  const keys = Object.entries(pr.missingKeys || {}).map(([p, k]) => k[0] === "*" ? p.replace(".", " ") : p + " " + k.join("/"));
  return [...names.map((n) => n.toLowerCase()), ...keys].join(", ");
}
async function chooseBranch(b) {
  if (b === branchOf()) return;
  try {
    await pushProjectNow(); applyState(await api("branch", { branch: b })); await pushProjectNow();
    const n = S.findings.filter((f) => /is not in the stable build|at most 1/.test(f.msg) && f.level === "error").length;
    renderTabs(); renderPanel(true); renderOutliner(); renderChecks(); refreshFloats();
    toast(b === "stable" ? (n ? `Built for stable: ${n} thing${n > 1 ? "s" : ""} in this vehicle only staging2 reads (see Checks).` : "Built for stable: nothing here needs staging2.") : "Built for staging2.", b === "stable" && n > 0);
  } catch (e) { toast(e.message, true); }
}
function panelMod(p) {
  const it = item(), m = S.project.mod;
  p.append(el("h3", {}, "Mod"));
  p.append(row("mod id", idInput(m.id, (v) => { m.id = v; changed(false); }), "a-z 0-9 _, no _2 tail"), row("mod name", textInput(m.name, (v) => { m.name = v; changed(false); })), row("author", textInput(m.author, (v) => { m.author = v; changed(false); })),
    row("version", (() => { const i = el("input", { type: "number", step: 1, value: m.version }); i.addEventListener("change", () => { m.version = Math.max(0, Math.round(Number(i.value) || 1)); changed(false); }); return i; })()));
  p.append(el("div", { class: "help" }, "These belong to the whole mod, shared by all its items. Ids are 1 to 32 of a-z 0-9 _, starting with a letter. Digits are fine anywhere (mod2, a1_b); only a tail of _ and digits such as _2 is refused, because the game names a second machine that way."));
  if (S.project.conversion) p.append(el("div", { class: "note" }, "This item was converted from mod format 1. ", el("button", { class: "small", onclick: () => conversionDialog(S.project.conversion) }, "Conversion report…")));
  if (buildsDiffer()) {
  p.append(el("h3", {}, "Game build"));
  const bsel = el("select", {}, ...["staging2", "stable"].map((b) => el("option", { value: b, selected: b === branchOf() }, `${b}  (build ${S.schema.branches[b].build})${b === "staging2" ? "  · newest, everything" : "  · the public build"}`)));
  bsel.addEventListener("change", () => chooseBranch(bsel.value));
  p.append(el("div", { class: "row" }, el("label", {}, "built for"), el("div", { class: "f" }, bsel)),
    el("div", { class: "help" }, branchOf() === "stable" ? "Stable is the public build. It lacks " + stableLacksText() + ". The Checks list refuses them, and the editor does not offer them." : "Staging2 is the newest build and reads everything this editor knows. Choose stable to make a vehicle the public build can load: the editor then refuses what only staging2 reads."));
  }
  p.append(el("h3", {}, `Items (${S.items.length})`, el("span", { class: "sp" }), el("button", { class: "small", onclick: (e) => addItemMenu(e.currentTarget) }, "+ Add item")));
  const list = el("div", { class: "itemlist" });
  S.items.forEach((x, i) => list.append(el("div", { class: "itm" + (i === S.activeItem ? " on" : ""), onclick: () => switchItem(i) },
    el("span", { class: "dot" }), el("span", { class: "nm", title: x.id }, x.name || x.id), el("span", { class: "dim" }, x.id), el("span", { class: "dim" }, x.kind === "blend" ? "blend" : x.kind === "mesh" ? "mod" : "empty"),
    S.items.length > 1 ? el("button", { class: "small danger", title: "Remove this item", onclick: (e) => { e.stopPropagation(); removeItem(i); } }, "✕") : null)));
  p.append(list, el("div", { class: "help" }, "One mod can hold several machines. Click an item to edit it; Export writes every item and one mod.toml that lists them."));
  p.append(el("h3", {}, "This item"));
  p.append(row("item name", textInput(it.name, (v) => { it.name = v; changed(false); renderTabs(); }), "shown at the station"), row("item id", idInput(S.project.itemId, (v) => { S.project.itemId = v; changed(false); renderTabs(); }), "a-z 0-9 _, no _2 tail; files are named after it"));
  p.append(el("div", { class: "help" }, "The item id is what the mod's files are named after; every item in a mod needs its own."));
  p.append(singleSection("model"));
  sourceSection(p);
  const pins = Object.keys(S.project.pins || {});
  if (pins.length) {
    p.append(el("h3", {}, `Moved ram pins (${pins.length})`));
    for (const n of pins) p.append(el("div", { class: "row" }, el("label", { title: n }, n), el("span", { class: "dim" }, (S.project.pins[n] || []).join(", ")), el("button", { class: "small", title: "Put the pin back where the model has it", onclick: () => resetPin(n) }, "reset")));
    p.append(el("div", { class: "help" }, "A pin is the origin of a model part. Moving it moves the part's pivot and leaves its shape where it is; Export writes that into the mesh and makes the far copy again."));
  }
}
async function reloadSceneAfterFrameChange() {
  changed(false); await loadScene(); frameAll(); renderPanel(true);
}
async function rescan() {
  await busy("Reading the .blend in Blender…", async () => {
    try { await api("rescan", { forward: S.project.source.forward, scale: S.project.source.scale || 1 }); await loadScene(); toast("Re-read the .blend."); } catch (e) { failDialog("Could not re-read the .blend", "The Blender file could not be read again; the project is as it was.", e); }
  });
}
async function autoSetup() {
  let t;
  try { await pushProjectNow(); t = await api("templates"); } catch (e) { toast(e.message, true); return; }
  let pick = t.suggested;
  const list = el("div", {}, ...t.templates.map((x) => {
    const r = el("input", { type: "radio", name: "tpl", value: x.id, checked: x.id === pick });
    r.addEventListener("change", () => { pick = x.id; });
    return el("label", { class: "card", style: "display:block;padding:8px 10px;cursor:pointer" }, el("div", { style: "display:flex;gap:8px;align-items:center" }, r, el("b", {}, x.title), x.id === t.suggested ? el("span", { class: "dim" }, "(suggested for this model)") : null), el("div", { class: "help" }, x.desc));
  }));
  modal("Auto-setup: what kind of machine is this?", el("div", {}, el("div", { class: "help" }, "Builds the parts, body, tracks, seat, engine, controls and drive for that kind of machine from the model. Everything it makes is a guess to tune. This replaces the current parts and item."), list),
    [{ label: "Cancel" }, { label: "Build it", primary: true, run: async (close) => {
      close();
      await busy("Setting up…", async () => {
        try { const st = await api("auto", { template: pick }); applyState(st); S.notes = st.notes; await loadScene(); frameAll(); buildOverlays(); renderTabs(); renderPanel(); } catch (e) { toast(e.message, true); }
      });
    } }]);
}

async function pushProjectNow() { clearTimeout(saveTimer); const r = await api("project", S.project); S.findings = r.findings; }

// -- parts
// ---------------------------------------------------------------- floating windows (Tools menu): scripts and controls
S.floats = {}; S.fz = 60;
function openFloat(id, title, opt, render, refresh) {
  const old = S.floats[id];
  if (old && old.el.isConnected) { old.el.style.zIndex = ++S.fz; old.render(); return old; }
  let saved = {}; try { saved = JSON.parse(localStorage.getItem("dt-float-" + id) || "{}"); } catch { /* none */ }
  const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
  const W = clamp(saved.w || opt.w || 620, 360, innerWidth - 20), H = clamp(saved.h || opt.h || 440, 220, innerHeight - 20);
  const win = el("div", { class: "fwin", style: `left:${clamp(saved.x ?? opt.x ?? 160, 0, innerWidth - 120)}px;top:${clamp(saved.y ?? opt.y ?? 90, 0, innerHeight - 60)}px;width:${W}px;height:${H}px;z-index:${++S.fz}` });
  const body = el("div", { class: "fb" });
  const keep = () => { const r = win.getBoundingClientRect(); try { localStorage.setItem("dt-float-" + id, JSON.stringify({ x: Math.round(r.left), y: Math.round(r.top), w: Math.round(r.width), h: Math.round(r.height) })); } catch { /* storage is off */ } };
  const w = { id, el: win, body, busy: false, render: () => render(body, w), refresh: () => (refresh ? refresh(body, w) : w.render()), close: () => { win.remove(); delete S.floats[id]; } };
  const head = el("div", { class: "fh" }, el("span", { class: "ft" }, title), el("span", { class: "sp" }), el("button", { class: "hbtn", title: "Close", onclick: w.close }, "✕"));
  head.addEventListener("pointerdown", (e) => {
    if (e.target.closest("button") || e.button !== 0) return; e.preventDefault();
    // dragged by a transform on its own layer (no layout or repaint of what is inside it), one move a frame; the place is set when it is let go
    const r = win.getBoundingClientRect(), dx = e.clientX - r.left, dy = e.clientY - r.top;
    let nx = r.left, ny = r.top, queued = 0;
    const paint = () => { queued = 0; win.style.transform = `translate3d(${nx - r.left}px,${ny - r.top}px,0)`; };
    const mv = (m) => { nx = clamp(m.clientX - dx, -r.width + 80, innerWidth - 80); ny = clamp(m.clientY - dy, 0, innerHeight - 40); if (!queued) queued = requestAnimationFrame(paint); };
    const up = () => {
      head.removeEventListener("pointermove", mv); head.removeEventListener("pointerup", up); head.removeEventListener("pointercancel", up);
      if (queued) cancelAnimationFrame(queued);
      win.style.left = nx + "px"; win.style.top = ny + "px"; win.style.transform = ""; win.classList.remove("dragging"); keep();
    };
    win.classList.add("dragging"); try { head.setPointerCapture(e.pointerId); } catch { /* no capture */ }
    head.addEventListener("pointermove", mv); head.addEventListener("pointerup", up); head.addEventListener("pointercancel", up);
  });
  win.addEventListener("mousedown", () => { win.style.zIndex = ++S.fz; });
  win.addEventListener("mouseup", keep);
  win.append(head, body); $("#floats").append(win);
  S.floats[id] = w; w.render(); return w;
}
function refreshFloats() { for (const w of Object.values(S.floats)) if (w.el.isConnected && !w.busy) w.refresh(); }
// ---- the script window: the item's step, cab and render scripts, edited as text (kept in the project, written on export)
const SCRIPT_SLOTS = [["step", "Step", "step(dt): per-tick simulation logic, run ahead of the rams and the physics"], ["cab", "Cab", "cab(dt, fresh): what is seen only from the seat"], ["render", "Render", "render(dt): what is heard or seen of the machine from anywhere"]];
const SCRIPT_TEMPLATE = {
  step: "-- step(dt) runs every tick on the game that simulates the machine, before the rams and the physics.\n-- Make handles once at the top: local lift = machine.ram(\"lift_ram\")\n\nfunction step(dt)\nend\n",
  cab: "-- cab(dt, fresh): called each tick while the player's view is inside this cab.\n-- fresh is true on the first tick after the view arrives.\n\nfunction cab(dt, fresh)\nend\n",
  render: "-- render(dt) runs every tick in every game that has the machine, after the physics.\n-- What is heard or seen of the machine goes here.\n\nfunction render(dt)\nend\n",
};
async function loadScriptText(file) {
  const inline = S.project.scriptsText?.[file]; if (typeof inline === "string") return { text: inline, from: "project" };
  const r = await api("script", { name: file });
  return { text: r.text || "", from: r.exists ? "file" : "new" };
}
// ---- Luau syntax colouring: returns HTML for the text, drawn under the (transparent-text) editor
const LUAU_KW = new Set("and break continue do else elseif end export for function if in local not or repeat return then type until while".split(" "));
const LUAU_CONST = new Set(["true", "false", "nil"]);
const LUAU_GLOBAL = new Set("machine math string table bit32 utf8 os buffer vector print warn error assert pcall xpcall ipairs pairs select next tostring tonumber type typeof rawget rawset rawequal rawlen setmetatable getmetatable unpack require".split(" "));
function luauHighlight(src, tune) {
  const n = src.length; let out = "", i = 0, prev = "", prev2 = "";
  const esc = (t) => t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  const put = (cls, t) => { out += cls ? `<span class="t-${cls}">${esc(t)}</span>` : esc(t); };
  const NUM = /(?:0[xX][0-9a-fA-F_]+|0[bB][01_]+|(?:\d[\d_]*(?:\.[\d_]*)?|\.\d[\d_]*)(?:[eE][+-]?\d+)?)/y, ID = /[A-Za-z_][A-Za-z0-9_]*/y;
  const longEnd = (from, eq) => { const close = "]" + eq + "]", j = src.indexOf(close, from); return j < 0 ? n : j + close.length; };
  while (i < n) {
    const ch = src[i];
    if (ch === "-" && src[i + 1] === "-") {
      const m = /^--\[(=*)\[/.exec(src.slice(i, i + 40));
      let j; if (m) j = longEnd(i + m[0].length, m[1]); else { j = src.indexOf("\n", i); if (j < 0) j = n; }
      put("c", src.slice(i, j)); i = j; continue;
    }
    if (ch === "[") { const m = /^\[(=*)\[/.exec(src.slice(i, i + 40)); if (m) { const j = longEnd(i + m[0].length, m[1]); put("s", src.slice(i, j)); i = j; prev = "str"; continue; } }
    if (ch === '"' || ch === "'") {
      let j = i + 1; while (j < n && src[j] !== ch && src[j] !== "\n") { if (src[j] === "\\") j++; j++; }
      j = Math.min(n, j + (src[j] === ch ? 1 : 0)); put("s", src.slice(i, j)); i = j; prev = "str"; continue;
    }
    if (ch === "`") { let j = i + 1; while (j < n && src[j] !== "`") { if (src[j] === "\\") j++; j++; } j = Math.min(n, j + 1); put("s", src.slice(i, j)); i = j; prev = "str"; continue; }
    if (/[0-9]/.test(ch) || (ch === "." && /[0-9]/.test(src[i + 1] || ""))) { NUM.lastIndex = i; const m = NUM.exec(src); if (m) { put("n", m[0]); i += m[0].length; prev = "num"; continue; } }
    if (/[A-Za-z_]/.test(ch)) {
      ID.lastIndex = i; const w = ID.exec(src)[0]; i += w.length;
      let k = i; while (k < n && (src[k] === " " || src[k] === "\t")) k++;
      const call = src[k] === "(" || src[k] === '"' || src[k] === "'";
      const afterDot = prev === "." || prev === ":";
      let cls = "";
      if (tune && prev === "." && prev2 === "tune") cls = tune.has(w) ? "tn" : "tx";
      else if (!afterDot && LUAU_CONST.has(w)) cls = "k2";
      else if (!afterDot && LUAU_KW.has(w)) cls = "k";
      else if (prev === "function") cls = "fd";
      else if (!afterDot && LUAU_GLOBAL.has(w)) cls = "g";
      else if (call) cls = "f";
      put(cls, w); prev2 = prev; prev = w; continue;
    }
    put("", ch); if (ch !== " " && ch !== "\t" && ch !== "\n") { prev2 = prev; prev = ch; } i++;
  }
  return out;
}
function scriptSig() { return JSON.stringify(item().scripts || {}); }
function openScripts(slot) {
  const w = openFloat("scripts", "Scripts", { w: 780, h: 540 }, renderScripts, refreshScripts);
  if (slot) { w.slot = slot; w.render(); }
  return w;
}
function refreshScripts(body, w) { if (w.sig !== scriptSig()) w.render(); }
function renderScripts(body, w) {
  body.textContent = ""; w.sig = scriptSig();
  if (!S.project || S.project.source.kind === "none") { body.append(el("div", { class: "empty" }, "Open a model first.")); return; }
  const it = item(), map = it.scripts || {};
  if (!w.slot || !(SCRIPT_SLOTS.some(([k]) => k === w.slot) || w.slot === "tune" || w.slot === "data")) w.slot = SCRIPT_SLOTS.find(([k]) => map[k])?.[0] || "step";
  const tabs = el("div", { class: "stabs" });
  for (const [k, label, tip] of SCRIPT_SLOTS) tabs.append(el("button", { class: "dt" + (w.slot === k ? " on" : ""), title: tip, onclick: () => { w.slot = k; w.render(); } }, label, el("span", { class: "dim" }, map[k] ? " · " + map[k] : " · none")));
  const nTune = Object.keys(it.tune || {}).length, nData = dataTargets().length;
  tabs.append(el("button", { class: "dt" + (w.slot === "tune" ? " on" : ""), title: "The numbers scripts read as tune.<name>", onclick: () => { w.slot = "tune"; w.render(); } }, "Tune", el("span", { class: "dim" }, " · " + nTune)),
    el("button", { class: "dt" + (w.slot === "data" ? " on" : ""), title: "Fields that hold JSON: a governor, a spring, a driver's hands ...", onclick: () => { w.slot = "data"; w.render(); } }, "Data", el("span", { class: "dim" }, " · " + nData)));
  body.append(tabs);
  if (w.slot === "tune") { renderTune(body, w); return; }
  if (w.slot === "data") { renderData(body, w); return; }
  const k = w.slot, file = map[k], tip = SCRIPT_SLOTS.find(([x]) => x === k)[2];
  if (!file) {
    const nm = el("input", { type: "text", value: `${S.project.itemId || "item"}_${k}.luau`, style: "width:260px" });
    body.append(el("div", { class: "spad" }, el("div", { class: "help" }, `No ${k} script yet. A ${k} script defines ${tip}.`),
      el("div", { class: "row" }, nm, el("button", { class: "primary", onclick: () => {
        const n = nm.value.trim(); if (!/^[A-Za-z0-9_.\-]{1,59}\.luau$/.test(n) || n.startsWith(".")) { toast("A script file name is plain and ends in .luau (up to 64 bytes).", true); return; }
        (item().scripts ||= {})[k] = n; (S.project.scriptsText ||= {})[n] = SCRIPT_TEMPLATE[k]; changed(); w.render(); renderPanel(true);
      } }, `Create the ${k} script`))));
    return;
  }
  const status = el("span", { class: "sst" }), hint = el("span", { class: "sh" });
  const gut = el("pre", { class: "gut" }, "1"), hl = el("pre", { class: "hl", "aria-hidden": "true" }), ta = el("textarea", { class: "code", spellcheck: false, wrap: "off" });
  const fileIn = el("input", { type: "text", value: file, style: "width:240px", title: "The script's file name beside the item file" });
  fileIn.addEventListener("change", () => {
    const n = fileIn.value.trim(); if (n === file) return;
    if (!/^[A-Za-z0-9_.\-]{1,59}\.luau$/.test(n) || n.startsWith(".")) { toast("A script file name is plain and ends in .luau.", true); fileIn.value = file; return; }
    const txt = S.project.scriptsText?.[file]; if (typeof txt === "string") { (S.project.scriptsText ||= {})[n] = txt; delete S.project.scriptsText[file]; }
    item().scripts[k] = n; changed(); w.render(); renderPanel(true);
  });
  const tools = el("div", { class: "row stool" }, el("span", { class: "dim" }, "file"), fileIn, el("span", { class: "sp" }), status,
    el("button", { class: "small", title: "Drop the edits and read the file again", onclick: async () => { if (S.project.scriptsText) delete S.project.scriptsText[file]; changed(); w.render(); } }, "Reload from file"),
    el("button", { class: "small danger", title: "Stop using this script (the file is not touched)", onclick: () => { delete item().scripts[k]; if (!Object.keys(item().scripts).length) delete item().scripts; if (S.project.scriptsText) delete S.project.scriptsText[file]; changed(); w.render(); renderPanel(true); } }, "Remove"));
  const addFix = el("button", { class: "small primary", hidden: true, title: "These tune.<name> reads have no entry in [tune]: the game stops the script at them" });
  body.append(tools, el("div", { class: "ed" }, gut, el("div", { class: "edw" }, hl, ta)), el("div", { class: "sbar" }, hint, addFix));
  const ENTRY = { step: /^\s*function\s+step\s*\(/m, cab: /^\s*function\s+cab\s*\(/m, render: /^\s*function\s+render\s*\(/m };
  const update = () => {
    const v = ta.value, n = v.split("\n").length, bytes = new Blob([v]).size, pos = ta.selectionStart, before = v.slice(0, pos), ln = before.split("\n").length, col = pos - before.lastIndexOf("\n");
    gut.textContent = Array.from({ length: n }, (_, i) => i + 1).join("\n");
    const tn = new Set(Object.keys(item().tune || {})); hl.innerHTML = luauHighlight(v, tn) + "\n"; hl.scrollTop = ta.scrollTop; hl.scrollLeft = ta.scrollLeft;
    const lack = [...new Set(tuneReads(v))].filter((x) => !tn.has(x)); addFix.hidden = !lack.length; addFix.textContent = lack.length ? `Add ${lack.length} to Tune` : ""; addFix.onclick = () => { addTuneFigures(lack); w.render(); };
    status.textContent = `Ln ${ln}, Col ${col} · ${bytes.toLocaleString()} of 65,536 bytes`; status.classList.toggle("bad", bytes > 65536);
    const others = Object.keys(ENTRY).filter((x) => x !== k && ENTRY[x].test(v));
    hint.textContent = !ENTRY[k].test(v) ? `Heads up: no “function ${k}(…)” found: the game stops a ${k} script with no ${k} function.` : others.length ? `Heads up: this ${k} script also defines ${others.join(", ")}: the game stops it.` : `Defines ${k}(…).`;
    hint.classList.toggle("bad", !ENTRY[k].test(v) || others.length > 0);
  };
  let timer = 0;
  ta.addEventListener("input", () => { update(); (S.project.scriptsText ||= {})[file] = ta.value; clearTimeout(timer); timer = setTimeout(() => changed(false), 250); }); // the text is stored at once, so an export right after typing has it
  ta.addEventListener("keyup", update); ta.addEventListener("click", update);
  ta.addEventListener("scroll", () => { gut.scrollTop = ta.scrollTop; hl.scrollTop = ta.scrollTop; hl.scrollLeft = ta.scrollLeft; });
  ta.addEventListener("keydown", (e) => { if (e.key === "Tab" && !e.ctrlKey && !e.altKey) { e.preventDefault(); const a = ta.selectionStart, b = ta.selectionEnd; ta.setRangeText("  ", a, b, "end"); ta.dispatchEvent(new Event("input")); } });
  loadScriptText(file).then((r) => { ta.value = r.text; update(); if (r.from === "new") hint.textContent = `${file} was not found beside the item: saving writes it into the mod.`; });
}
// ---- the controls window: click a binding and press what should drive it
const MODIFIERS = { ShiftLeft: "Left Shift", ShiftRight: "Right Shift", ControlLeft: "Left Ctrl", ControlRight: "Right Ctrl", AltLeft: "Left Alt", AltRight: "Right Alt" };
const KEY_NAMES = { Space: "Space", Enter: "Return", Tab: "Tab", Backspace: "Backspace", ArrowUp: "Up", ArrowDown: "Down", ArrowLeft: "Left", ArrowRight: "Right", PageUp: "PageUp", PageDown: "PageDown", Home: "Home", End: "End", Insert: "Insert", Delete: "Delete",
  Minus: "-", Equal: "=", BracketLeft: "[", BracketRight: "]", Semicolon: ";", Quote: "'", Backquote: "`", Comma: ",", Period: ".", Slash: "/", Backslash: "\\", CapsLock: "CapsLock", NumpadAdd: "Keypad +", NumpadSubtract: "Keypad -", NumpadMultiply: "Keypad *", NumpadDivide: "Keypad /", NumpadEnter: "Keypad Enter", NumpadDecimal: "Keypad ." };
function keyName(e) {
  const c = e.code || "";
  if (MODIFIERS[c]) return MODIFIERS[c];
  if (/^Key[A-Z]$/.test(c)) return c.slice(3); if (/^Digit\d$/.test(c)) return c.slice(5); if (/^Numpad\d$/.test(c)) return "Keypad " + c.slice(6); if (/^F\d{1,2}$/.test(c)) return c;
  return KEY_NAMES[c] || (e.key && e.key.length === 1 ? e.key.toUpperCase() : e.key) || c;
}
const MOUSE_NAMES = ["LMB", "MMB", "RMB", "Mouse 4", "Mouse 5"];
const PAD_BUTTONS = ["A", "B", "X", "Y", "LB", "RB", "LT", "RT", "Back", "Start", "LS click", "RS click", "d-pad up", "d-pad down", "d-pad left", "d-pad right"], PAD_AXES = ["LS x", "LS y", "RS x", "RS y"];
const STICK_DEVICES = ["left", "right", "wheel", "pedals", "shifter", "handbrake"];
function padSnapshot() {
  const pads = navigator.getGamepads ? [...navigator.getGamepads()].filter(Boolean) : [];
  return pads.map((g) => ({ id: g.id, standard: g.mapping === "standard", axes: [...g.axes], buttons: [...g.buttons].map((b) => (typeof b === "object" ? b.value : +b)) }));
}
// wait for one input on `dev` ("key", "pad" or "stick"); resolves { type: "key"|"mouse"|"axis"|"button"|"text", name, sign } or null (cancelled)
function capture(w, dev, prompt, opt = {}) {
  return new Promise((resolve) => {
    const bar = w.banner; bar.hidden = false; bar.textContent = ""; w.busy = true;
    let iv = 0, done = false, base = padSnapshot(), downMods = new Set(), usedOther = false;
    const typed = el("input", { type: "text", placeholder: "or type it, e.g. W / S", style: "width:170px" });
    const device = dev === "stick" ? el("select", { title: "Which device the next input comes from" }, ...STICK_DEVICES.map((d) => el("option", { value: d }, d))) : null;
    if (device) device.value = S.lastStickDevice || "left";
    const finish = (v) => {
      if (done) return; done = true; clearInterval(iv); removeEventListener("keydown", kd, true); removeEventListener("keyup", ku, true);
      bar.hidden = true; bar.textContent = ""; w.busy = false; if (device && v && v.type !== "text") S.lastStickDevice = device.value; resolve(v);
    };
    const kd = (e) => {
      if (e.target === typed || e.target === device) { if (e.target === typed && e.key === "Enter") { e.preventDefault(); const t = typed.value.trim(); if (t) finish({ type: "text", name: t }); } if (e.key === "Escape") finish(null); return; }
      if (dev !== "key") { if (e.key === "Escape") { e.preventDefault(); finish(null); } return; }
      e.preventDefault(); e.stopPropagation();
      if (e.code === "Escape" || e.key === "Escape") { finish(null); return; }
      if (e.repeat) return;
      const name = keyName(e);
      if (MODIFIERS[e.code]) { downMods.add(name); usedOther = false; return; }
      usedOther = true;
      finish({ type: "key", name: opt.axis && downMods.size ? `${[...downMods][0]} + ${name}` : name });
    };
    const ku = (e) => { if (dev !== "key" || !MODIFIERS[e.code]) return; const n = MODIFIERS[e.code]; if (downMods.has(n) && !usedOther) { e.preventDefault(); finish({ type: "key", name: n }); } downMods.delete(n); };
    addEventListener("keydown", kd, true); addEventListener("keyup", ku, true);
    const zone = dev === "key" ? el("div", { class: "mzone", title: "Click here with the mouse button to bind", onmousedown: (e) => { e.preventDefault(); finish({ type: "mouse", name: MOUSE_NAMES[e.button] || `Mouse ${e.button + 1}` }); }, oncontextmenu: (e) => e.preventDefault() }, "or click here with a mouse button") : null;
    const poll = () => {
      if (done) return; const now = padSnapshot();
      for (let pi = 0; pi < now.length; pi++) {
        const g = now[pi], b = base[pi] || { axes: g.axes.map(() => 0), buttons: g.buttons.map(() => 0) };
        if (dev === "pad" && !g.standard && now.some((x) => x.standard)) continue;
        if (dev === "stick" && g.standard && now.some((x) => !x.standard)) continue;
        for (let i = 0; i < g.axes.length; i++) { const d = g.axes[i] - (b.axes[i] || 0); if (Math.abs(d) > 0.6) {
          const src = dev === "pad" ? PAD_AXES[i] : i === 0 ? "x" : i === 1 ? "y" : `axis ${i + 1}`; if (!src) continue;
          return finish({ type: "axis", name: dev === "stick" ? `${device.value} ${src}` : src, sign: d < 0 ? -1 : 1 }); } }
        for (let i = 0; i < g.buttons.length; i++) if (g.buttons[i] > 0.6 && !((b.buttons[i] || 0) > 0.6)) {
          if (dev === "pad") { const n = PAD_BUTTONS[i]; if (!n) continue; return finish(n === "LT" || n === "RT" ? { type: "axis", name: n, sign: 1 } : { type: "button", name: n }); }
          return finish({ type: "button", name: `${device.value} button ${i + 1}` });
        }
      }
    };
    if (dev !== "key") iv = setInterval(poll, 30);
    bar.append(el("div", { class: "bp-text" }, prompt, dev !== "key" && !padSnapshot().length ? el("div", { class: "dim" }, "No gamepad seen yet: press a button on it once so the browser notices it.") : null),
      el("div", { class: "bp-ctl" }, device, zone, typed, ...(opt.skip ? [el("button", { class: "small", onclick: () => finish({ skip: true }) }, "Skip")] : []), el("button", { class: "small", onclick: () => finish(null) }, "Cancel")));
    if (dev === "key") setTimeout(() => { if (document.activeElement && document.activeElement !== typed) document.activeElement.blur(); }, 0);
  });
}
const DEV_LABEL = { key: "keyboard and mouse", pad: "gamepad", stick: "joystick or wheel" };
async function runBinding(w, ctrl, dev, slot) {
  const label = ctrl.label || ctrl.name, ends = ctrl.ends || ["negative", "positive"], how = dev === "key" ? "Press" : dev === "pad" ? "Move a stick or trigger, or press a button," : "Move an axis or press a button";
  let text = null;
  if (ctrl.kind === "axis") {
    const a = await capture(w, dev, `${label} (${DEV_LABEL[dev]}): ${how} for “${ends[1]}”, the positive end. Esc cancels.`, { axis: dev === "key" || dev === "pad" });
    if (!a) return false;
    if (a.type === "text") text = a.name;
    else if (a.type === "axis") text = (a.sign < 0 ? "-" : "") + a.name;
    else { const b = await capture(w, dev, `${label}: now ${how[0].toLowerCase() + how.slice(1)} for “${ends[0]}”, the negative end.`, { axis: dev === "key" || dev === "pad" }); if (!b) return false; text = b.type === "text" ? b.name : `${a.name} / ${b.type === "axis" ? (b.sign < 0 ? "-" : "") + b.name : b.name}`; }
  } else {
    const a = await capture(w, dev, `${label} (${DEV_LABEL[dev]}): ${how} for this ${ctrl.kind}. Esc cancels.`, {});
    if (!a) return false; text = a.type === "axis" ? (a.sign < 0 ? "-" : "") + a.name : a.name;
  }
  if (new Blob([text]).size > 64) { toast("A binding is at most 64 bytes.", true); return false; }
  setBinding(ctrl, dev, slot, text); return true;
}
function bindingList(ctrl, dev) { const v = ctrl[dev]; return Array.isArray(v) ? v.slice(0, 2) : typeof v === "string" && v ? [v] : []; }
function setBinding(ctrl, dev, slot, text) {
  const cur = bindingList(ctrl, dev); if (text == null) cur.splice(slot, 1); else cur[Math.min(slot, 1)] = text;
  const list = cur.filter(Boolean); if (!list.length) delete ctrl[dev]; else ctrl[dev] = list.length === 1 ? list[0] : list;
  changed(false);
}
function renderControls(body, w) {
  body.textContent = "";
  if (!S.project || S.project.source.kind === "none") { body.append(el("div", { class: "empty" }, "Open a model first.")); return; }
  if (!w.banner) { w.banner = el("div", { class: "bprompt", hidden: true }); }
  const it = item(), list = it.control || [];
  const auto = el("input", { type: "checkbox" }); auto.checked = w.auto !== false; auto.onchange = () => { w.auto = auto.checked; };
  const addKinds = [["axis", "Axis (−1 to 1: a lever, a stick)"], ["hold", "Hold (0 or 1 while held)"], ["press", "Press (1 for one tick)"], ["toggle", "Toggle (latches on and off)"]];
  body.append(el("div", { class: "row ctools" }, el("button", { class: "small", onclick: (e) => menu(e.currentTarget, addKinds.map(([k, l]) => ({ label: l, run: () => {
      const names = (item().control || []).map((c) => c.name), nm = uniqueId(k === "axis" ? "lever" : k, names), c = { name: nm, label: nm.replace(/_/g, " ").replace(/^./, (x) => x.toUpperCase()), kind: k }; if (k === "axis") c.ends = ["Down", "Up"];
      if ((item().control || []).length >= 32) { toast("An item has at most 32 control channels.", true); return; }
      (item().control ||= []).push(c); changed(); w.render(); renderPanel(true); } }))) }, "+ New control ▾"),
    el("label", { class: "lg", title: "After one binding, ask for the next empty one" }, auto, "keep prompting for the next input"), el("span", { class: "sp" }),
    el("span", { class: "dim" }, "Click a binding to set it. Esc cancels a prompt.")));
  if (!list.length) { body.append(el("div", { class: "note", style: "margin:10px" }, "This item has no controls yet. Add one with “+ New control”, or build a starter set with auto-setup.")); body.append(w.banner); return; }
  const tbl = el("div", { class: "ctable" }); const focus = w.focus; w.focus = null;
  tbl.append(el("div", { class: "crow chead" }, ...["Control", "Kind", "Keyboard & mouse", "Gamepad", "Joystick & wheel", ""].map((h) => el("div", {}, h))));
  list.forEach((c, i) => {
    const isSel = c.kind === "select";
    const ends = c.kind === "axis" ? el("div", { class: "ends" }, ...[0, 1].map((x) => { const inp = el("input", { type: "text", value: c.ends?.[x] || "", placeholder: x ? "positive end" : "negative end" }); inp.addEventListener("change", () => { const e = [...(c.ends || ["", ""])]; e[x] = inp.value; c.ends = e; changed(false); }); return inp; })) : null;
    const lab = isSel ? el("div", { class: "dim" }, "speed range") : (() => { const inp = el("input", { type: "text", value: c.label || "", placeholder: "label" }); inp.addEventListener("change", () => { c.label = inp.value; changed(false); }); return inp; })();
    const kindSel = el("select", { disabled: isSel }, ...["axis", "hold", "press", "toggle", ...(isSel ? ["select"] : [])].map((k) => el("option", { value: k, selected: k === c.kind }, k)));
    kindSel.addEventListener("change", () => { c.kind = kindSel.value; if (c.kind === "axis") c.ends ||= ["Down", "Up"]; else delete c.ends; changed(); w.render(); renderPanel(true); });
    const cell = (dev) => {
      if (isSel) return el("div", { class: "dim" }, "—");
      const cur = bindingList(c, dev), box = el("div", { class: "bcell" });
      const go = (slot) => startBinding(w, i, dev, slot);
      cur.forEach((t, si) => box.append(el("span", { class: "bchip", title: "Click to set again", onclick: () => go(si) }, t, el("button", { class: "bx", title: "Clear", onclick: (e) => { e.stopPropagation(); setBinding(c, dev, si, null); w.render(); } }, "×"))));
      if (cur.length < 2) box.append(el("span", { class: "bchip empty", title: cur.length ? "Add a second binding" : "Click to set", onclick: () => go(cur.length) }, cur.length ? "+" : "click to set"));
      return box;
    };
    const mv = (d) => { const j = i + d; if (j < 0 || j >= list.length) return; [list[i], list[j]] = [list[j], list[i]]; changed(); w.render(); renderPanel(true); };
    tbl.append(el("div", { class: "crow" }, el("div", { class: "cname", title: c.name }, lab, ends, el("span", { class: "dim cid" }, c.name + ".value")), el("div", {}, kindSel), cell("key"), cell("pad"), cell("stick"),
      el("div", { class: "cact" }, el("button", { class: "small", title: "Move up", onclick: () => mv(-1) }, "↑"), el("button", { class: "small", title: "Move down", onclick: () => mv(1) }, "↓"),
        el("button", { class: "small danger", title: "Remove this control", onclick: () => { list.splice(i, 1); if (!list.length) delete item().control; changed(); w.render(); renderPanel(true); } }, "✕"))));
  });
  body.append(tbl, w.banner);
  if (focus) { const row = [...tbl.querySelectorAll(".crow")].find((r) => r.querySelector(".cid")?.textContent === focus + ".value"); if (row) { row.classList.add("focus"); setTimeout(() => { row.scrollIntoView({ block: "center" }); }, 30); } }
}
// prompt for one binding, then (if asked) walk on to the next empty one
async function startBinding(w, index, dev, slot) {
  let i = index, d = dev, s = slot;
  for (let guard = 0; guard < 200; guard++) {
    const c = (item().control || [])[i]; if (!c) break;
    const ok = await runBinding(w, c, d, s); w.render();
    if (!ok || w.auto === false) break;
    const next = nextEmptyBinding(i, d); if (!next) break; [i, d] = next; s = 0;
  }
  w.busy = false; w.render();
}
function nextEmptyBinding(i, d) {
  const list = item().control || [], devs = ["key", "pad", "stick"];
  for (let r = i; r < list.length; r++) for (let k = r === i ? devs.indexOf(d) + 1 : 0; k < devs.length; k++) if (list[r].kind !== "select" && !bindingList(list[r], devs[k]).length) return [r, devs[k]];
  return null;
}
function openControls(focus) { const w = openFloat("controls", "Controls", { w: 880, h: 520 }, renderControls); if (focus) { w.focus = focus; w.render(); } return w; }
// what a control's key, pad or stick says, for the form (the bindings themselves are edited in the Controls window)
const bindingText = (v) => (v === undefined || v === null ? "not set" : Array.isArray(v) ? v.join("   ·   ") : String(v));
// the part of a .blend project a body is drawn from (its name, parent, origin and detail)
// ---- binding model parts to the bodies they ride, by hand
// A blend project: the objects move into the body's part (a part is made for the body if it has none, hung where its joint hangs it).
// An opened mod: a manual binding, kept in the project, shown in the preview, and written into the mod's rig file as [[posed]] rows on export.
function bindToBody(names, bodyName) {
  const list = [...names]; if (!list.length) { toast("Select some parts first (click them in the viewport or the list).", true); return; }
  if (S.project.source.kind === "blend") {
    const b = bodies().find((x) => x.name === bodyName); if (!b) return;
    if (!b.part) {
      const j = joints().find((x) => x.child === b.name), parentBody = j && bodies().find((x) => x.name === j.parent);
      let nm = b.name.slice(0, 31); for (let n = 2; S.project.parts.some((p) => p.name === nm); n++) nm = (b.name.slice(0, 28) + n);
      S.project.parts.push({ name: nm, parent: parentBody?.part || S.project.parts[0]?.name || null, origin: j?.at ? clone(j.at) : [0, 0, 0], keep: false });
      b.part = nm;
    }
    for (const n of list) (S.project.assign ||= {})[n] = { part: b.part };
    toast(`${list.length} object(s) now ride ${bodyName}.`);
  } else {
    const m = (S.project.bind ||= {});
    for (const n of list) { if (bodyName) m[n] = bodyName; else delete m[n]; }
    toast(bodyName ? `${list.length} part(s) bound to ${bodyName}.` : `${list.length} part(s) back to automatic.`);
  }
  changed(); renderPanel(true); renderOutliner();
}
function bindControls(names) {
  const sel = el("select", {}, ...bodies().map((b) => el("option", { value: b.name }, b.name)));
  return el("div", { class: "row" }, el("label", { title: "The body the selected parts move with" }, "ride body"), el("div", { class: "f" }, sel),
    el("button", { disabled: !names.size, onclick: () => bindToBody(names, sel.value) }, "Bind selected"),
    S.project.source.kind === "blend" ? null : el("button", { disabled: !names.size, title: "Drop the manual binding: back to what the rig file, a body's part or the tree gives", onclick: () => bindToBody(names, "") }, "Auto"));
}
function partEditor(pt, i) {
  const upd = () => changed(), body = el("div");
  const count = Object.values(S.project.assign || {}).filter((a) => a.part === pt.name).length;
  body.append(
    row("name", textInput(pt.name, (v) => { const old = pt.name; pt.name = v; for (const a of Object.values(S.project.assign)) if (a.part === old) a.part = v; for (const q of S.project.parts) if (q.parent === old) q.parent = v; renameRefs(old, v); upd(); renderPanel(true); })),
    i === 0 ? el("div", { class: "help" }, "root part (origin is the model's origin)") : row("parent", select(["", ...S.project.parts.filter((q, j) => j < i).map((q) => q.name)], pt.parent || "", (v) => { pt.parent = v || null; upd(); })),
    row("keep detail", checkbox(!!pt.keep, (v) => { pt.keep = v; upd(); }), "never decimate"));
  body.append(fieldRow({ key: "origin", type: "vec3", step: 0.05, min: -20, max: 20 }, pt, upd, { label: `${pt.name} origin` }));
  body.append(el("div", { class: "row" }, el("button", { class: "small", disabled: !S.sel.size, onclick: () => { const b = selectionBox(); const c = b.getCenter(new THREE.Vector3()); pt.origin = [r3(c.x), r3(c.y), r3(c.z)]; upd(); renderPanel(true); } }, "origin → selection centre"), el("span", { class: "dim" }, `${count} objects`)));
  return body;
}
// ---------------------------------------------------------------- defining parts quickly: a bar over the selection, box select, hide, select similar, paint areas
S.hid = new Set();
function clearSel() { S.sel = new Set(); S.selOverlay = null; applyObjectStyles(); buildOverlays(); renderPanel(true); }
function setSelection(names, add) {
  S.sel = add ? new Set([...S.sel, ...names]) : new Set(names); S.selOverlay = null; S.osel = null; S.rtab = "props";
  applyObjectStyles(); buildOverlays(); renderPanel(true);
}
function hideSelected() { for (const n of S.sel) S.hid.add(n); S.sel = new Set(); applyObjectStyles(); buildOverlays(); renderPanel(true); }
function isolateSelected() { if (!S.sel.size) return; for (const n of objMeshes.keys()) if (!S.sel.has(n)) S.hid.add(n); applyObjectStyles(); }
function showAll() { S.hid.clear(); applyObjectStyles(); }
function leaveOutSelected() { for (const n of S.sel) (S.project.assign ||= {})[n] = { exclude: true }; toast(`${S.sel.size} object(s) left out.`); changed(); clearSel(); }
const nameToken = (n) => n.split(/[_\-. ]/)[0];
function similarTo(name) { const tok = nameToken(name); return [...objMeshes.keys()].filter((n) => nameToken(n) === tok); }
function onBody(name) { const b = bindOf(name).body; return [...objMeshes.keys()].filter((n) => bindOf(n).body === b); }
function renderSelBar() {
  const bar = $("#selbar"); if (!bar) return;
  const n = S.sel.size, blend = S.project?.source.kind === "blend";
  const sa = $("#vb-showall"); if (sa) { sa.hidden = !S.hid.size; sa.textContent = `Show all (${S.hid.size} hidden)`; }
  bar.hidden = !n || !S.project || S.project.source.kind === "none"; if (bar.hidden) return;
  bar.textContent = "";
  bar.append(el("span", { class: "cnt" }, `${n} selected`),
    el("button", { class: "small", title: "Make the selected parts ride a body", onclick: (e) => menu(e.currentTarget, [...bodies().map((b) => ({ label: b.name, run: () => bindToBody(new Set(S.sel), b.name) })), ...(bodies().length ? ["-"] : []), { label: "New body…", run: () => newBodyDialog() }]) }, "Assign to body ▾"),
    el("button", { class: "small", onclick: () => newBodyDialog() }, "New body"),
    el("button", { class: "small", title: "Make a new mod item from these parts", onclick: () => newItemDialog() }, "New item"),
    blend ? el("button", { class: "small", title: "Make the paint-slot materials these parts use part of a paint area", onclick: (e) => paintAreaMenu(e.currentTarget) }, "Paint area ▾") : null,
    el("button", { class: "small", title: "Hide them in the viewport (H); Alt+H shows everything, Shift+H isolates", onclick: hideSelected }, "Hide"),
    blend ? el("button", { class: "small", title: "Leave these objects out of the exported model", onclick: leaveOutSelected }, "Leave out") : null,
    el("button", { class: "small", title: "Clear the selection (Esc)", onclick: clearSel }, "✕"));
}
// the materials a part's triangles use
function partMaterialNames(name) { const o = S.scene?.objects.find((x) => x.name === name); return [...new Set((o?.groups || []).map((g) => S.scene.materials[g[2]]?.name).filter(Boolean))]; }
function paintAreaMenu(anchor) {
  const areas = Object.keys(paintMap());
  menu(anchor, [{ head: "Paint area" }, ...areas.map((a) => ({ label: a, run: () => assignPaintArea(a) })), ...(areas.length ? ["-"] : []), { label: "New area…", run: newAreaDialog }, { label: "Not paintable (keep its own colour)", run: () => assignPaintArea("") }]);
}
function assignPaintArea(area) {
  const mats = new Set(); for (const n of S.sel) for (const m of partMaterialNames(n)) mats.add(m);
  if (!mats.size) { toast("The selected parts use no materials.", true); return; }
  if (area && !paintMap()[area] && Object.keys(paintMap()).length >= 32) { toast("A model has at most 32 paint areas: give several materials the same area.", true); return; }
  (S.project.areas ||= {}); (S.project.slots ||= {});
  for (const m of mats) {
    if (area) { S.project.slots[m] = "paint"; S.project.areas[m] = area; paintMap()[area] ||= (S.scene.materials.find((x) => x.name === m)?.color || [0.6, 0.6, 0.6]).map((x) => r3(x)); } else S.project.areas[m] = "";
  }
  const sharing = (S.scene.objects || []).filter((o) => !S.sel.has(o.name) && partMaterialNames(o.name).some((m) => mats.has(m))).length;
  changed(); applyObjectStyles(); renderPanel(true);
  toast(`${mats.size} material${mats.size > 1 ? "s" : ""} ${area ? "now in paint area “" + area + "”" : "no longer paintable"}${sharing ? `; ${sharing} other part${sharing > 1 ? "s share" : " shares"} them` : ""}.`);
}
function newAreaDialog() {
  const inp = el("input", { type: "text", value: "body", style: "width:100%" });
  const go = (close) => { const v = inp.value.trim().toLowerCase().replace(/[^a-z0-9_]/g, "_").slice(0, 31); if (!v) return; close(); assignPaintArea(v); };
  modal("New paint area", el("div", {}, el("div", { class: "help" }, "A paint area is a colour the player can repaint. Parts whose materials are in it change together."), inp), [{ label: "Cancel" }, { label: "Create", primary: true, run: go }]);
  setTimeout(() => inp.select(), 50);
}
// box select: Ctrl + drag a rectangle; every part wholly inside it is selected (Shift adds to the selection)
function drawMarquee(d, ev) {
  const m = $("#marquee"), r = $("#view").getBoundingClientRect();
  m.hidden = false; m.style.left = Math.min(d.x0, ev.clientX) - r.left + "px"; m.style.top = Math.min(d.y0, ev.clientY) - r.top + "px"; m.style.width = Math.abs(ev.clientX - d.x0) + "px"; m.style.height = Math.abs(ev.clientY - d.y0) + "px";
}
function marqueeSelect(d, ev) {
  $("#marquee").hidden = true;
  const cr = renderer.domElement.getBoundingClientRect(), x0 = Math.min(d.x0, ev.clientX), x1 = Math.max(d.x0, ev.clientX), y0 = Math.min(d.y0, ev.clientY), y1 = Math.max(d.y0, ev.clientY);
  camera.updateMatrixWorld(true); scene3.updateMatrixWorld(true);
  const hit = [], v = new THREE.Vector3();
  for (const [name, m] of objMeshes) {
    if (!m.visible || !m.geometry.boundingBox) continue;
    const b = m.geometry.boundingBox; let inside = true;
    for (let i = 0; i < 8 && inside; i++) {
      v.set(i & 1 ? b.max.x : b.min.x, i & 2 ? b.max.y : b.min.y, i & 4 ? b.max.z : b.min.z).applyMatrix4(m.matrixWorld).project(camera);
      const px = cr.left + ((v.x + 1) / 2) * cr.width, py = cr.top + ((1 - v.y) / 2) * cr.height;
      if (v.z < -1 || v.z > 1 || px < x0 || px > x1 || py < y0 || py > y1) inside = false;
    }
    if (inside) hit.push(name);
  }
  setSelection(hit, ev.shiftKey); toast(hit.length ? `${hit.length} part${hit.length > 1 ? "s" : ""} selected.` : "Nothing wholly inside the box: draw it around whole parts.");
}
function viewportMenu(ev) {
  const hit = ray.intersectObjects([...objMeshes.values()].filter((m) => m.visible), false)[0];
  if (hit) { const n = hit.object.userData.name; if (!S.sel.has(n)) { S.sel = new Set([n]); S.selOverlay = null; S.osel = null; applyObjectStyles(); buildOverlays(); renderPanel(true); } }
  if (!S.sel.size || !bodies().length) return;
  const n = S.sel.size, items = [{ head: `${n} selected part${n === 1 ? "" : "s"}` }];
  for (const b of bodies()) items.push({ label: "Assign to " + b.name, run: () => bindToBody(new Set(S.sel), b.name) });
  const one = [...S.sel][0], tok = nameToken(one);
  items.push("-", { label: `Select all “${tok}…” (${similarTo(one).length})`, run: () => setSelection(similarTo(one), false) }, { label: `Select everything on ${bindOf(one).body}`, run: () => setSelection(onBody(one), false) },
    "-", { label: "New body from the selection…", run: () => newBodyDialog() }, { label: "Hide", run: hideSelected }, { label: "Clear the selection", run: clearSel });
  menu({ x: ev.clientX, y: ev.clientY }, items);
}
function renameRefs(old, nw) {
  const it = item();
  for (const t of ["body", "seat", "lamp", "key_fob", "exhaust"]) for (const e of (Array.isArray(it[t]) ? it[t] : it[t] ? [it[t]] : [])) if (e.part === old) e.part = nw;
  for (const j of it.joint || []) for (const a of j.axes || []) if (a.part === old) a.part = nw;
}
const row = (label, ctl, help) => el("div", { class: "row" }, el("label", {}, label), el("div", { class: "f" }, ctl), help ? el("span", { class: "hint" }, help) : null);
const textInput = (v, cb) => { const i = el("input", { type: "text", value: v ?? "" }); i.addEventListener("change", () => cb(i.value)); return i; };
// an id field: lower-cases what is typed, and says at once what is wrong with it (digits are fine; only a tail like _2 is not)
function idProblem(t) {
  if (!t) return "an id is 1 to 32 characters";
  if (t.length > 32) return "at most 32 characters";
  if (!/^[a-z]/.test(t)) return "start with a letter (a-z)";
  const bad = t.match(/[^a-z0-9_]/); if (bad) return `“${bad[0]}” is not allowed: only a-z, 0-9 and _`;
  if (/_[0-9]+$/.test(t)) return `ends in “_” and digits (${t.match(/_[0-9]+$/)[0]}): the game names a second machine that way. Write “${t.replace(/_([0-9]+)$/, "$1")}” or “${t.replace(/_[0-9]+$/, "")}_two” instead`;
  return "";
}
const idInput = (v, cb) => {
  const i = el("input", { type: "text", value: v ?? "", spellcheck: false }), note = el("div", { class: "idnote", hidden: true });
  const show = () => { const p = idProblem(i.value.toLowerCase().replace(/ /g, "_")); note.hidden = !p; note.textContent = p; i.classList.toggle("bad", !!p); };
  i.addEventListener("input", show); i.addEventListener("change", () => { i.value = i.value.trim().toLowerCase().replace(/ /g, "_"); show(); cb(i.value); });
  show(); return el("div", { class: "idwrap" }, i, note);
};
const checkbox = (v, cb) => { const i = el("input", { type: "checkbox", checked: v }); i.addEventListener("change", () => cb(i.checked)); return i; };
const select = (opts, v, cb) => { const s = el("select", {}, ...opts.map((o) => el("option", { value: o, selected: o === v }, o === "" ? "(none)" : o))); s.addEventListener("change", () => cb(s.value)); return s; };

// [model.paint]: one colour per paint area
function paintMap() { const m = (item().model ||= { file: (S.project.itemId || "vehicle") + ".mesh" }); return (m.paint ||= {}); }
// -- paint: areas the player can repaint, and what slot each material is in
const SLOT_HELP = { paint: "the body colour, repaintable through its area", trim: "plastic and trim", rubber: "rubber", steel: "bare metal", dark: "dark parts", glass: "glass", lamp: "lights", beacon: "beacon lights", baked: "baked", mirror: "mirrors (at most 4096 triangles)" };
function panelPaint(p) {
  const it = item();
  const areas = Object.keys(paintMap());
  const blend = S.project.source.kind === "blend";
  if (blend && S.sel.size) { const used = [...new Set([...S.sel].flatMap(partMaterialNames).map((m) => S.project.areas?.[m] || "(none)"))];
    p.append(el("h3", {}, "Selected parts"), el("div", { class: "row" }, el("span", { class: "dim" }, `${S.sel.size} selected · in area: ${used.join(", ") || "—"}`), el("button", { class: "small", onclick: (e) => paintAreaMenu(e.currentTarget) }, "Assign to area ▾"))); }
  p.append(el("h3", {}, `Paint areas (${areas.length} of 32)`, el("span", { class: "sp" }), blend ? el("button", { class: "small", onclick: () => { let n = 1; while (paintMap()["area" + n]) n++; paintMap()["area" + n] = [0.6, 0.6, 0.6]; changed(); renderPanel(true); } }, "+ Add") : null));
  p.append(el("div", { class: "help" }, "The game has no textures. Each material goes in one of its slots; a paint area is a colour the player can repaint, and the model's other colours are vertex colours under their slot. A [paint] key must name an area of the model."));
  const hex = (c) => "#" + c.map((x) => Math.round(Math.max(0, Math.min(1, x)) * 255).toString(16).padStart(2, "0")).join("");
  const unhex = (h) => [1, 3, 5].map((i) => r3(parseInt(h.slice(i, i + 2), 16) / 255));
  for (const a of areas) {
    const uses = Object.entries(S.project.areas || {}).filter(([, v]) => v === a).length;
    const col = el("input", { type: "color", value: hex(paintMap()[a]) });
    col.addEventListener("input", () => { paintMap()[a] = unhex(col.value); changed(false); applyObjectStyles(); });
    const nm = el("input", { type: "text", value: a, disabled: !blend });
    nm.addEventListener("change", () => {
      const v = nm.value.trim().toLowerCase().replace(/[^a-z0-9_]/g, "_").slice(0, 31);
      if (!v || (v !== a && paintMap()[v])) { nm.value = a; return; }
      const np = {}; for (const [k, c] of Object.entries(paintMap())) np[k === a ? v : k] = c; item().model.paint = np;
      for (const [m, ar] of Object.entries(S.project.areas || {})) if (ar === a) S.project.areas[m] = v;
      changed(); renderPanel(true);
    });
    p.append(el("div", { class: "row" }, col, nm, el("span", { class: "dim" }, uses ? `${uses} mat.` : ""), blend ? el("button", { class: "small danger", title: "Remove (its materials leave the area)", onclick: () => {
      delete paintMap()[a]; for (const [m, ar] of Object.entries(S.project.areas || {})) if (ar === a) S.project.areas[m] = "";
      changed(); renderPanel(true); } }, "✕") : null));
  }
  if (!blend) {
    p.append(el("h3", {}, "Materials in the mesh"));
    for (const m of S.scene?.materials || []) p.append(el("div", { class: "row" }, colorInput(m), el("span", {}, m.name), el("span", { class: "dim" }, SLOT_HELP[m.slot] || "")));
    return;
  }
  p.append(el("h3", {}, "Colour under slots"));
  const vc = S.project.export ||= {};
  const vsel = select(["fixed", "all", "none"], vc.vertex_colors || "fixed", (v) => { vc.vertex_colors = v; changed(false); });
  p.append(row("vertex colours", vsel), el("div", { class: "help" }, "fixed: every material outside a paint area keeps its Blender colour as vertex colour; all: areas too; none: white. How the game combines vertex colour with a paint colour is untested."));
  p.append(el("h3", {}, `Materials (${S.scene?.materials.length || 0})`));
  const slotNames = S.schema.machineSlots;
  for (const m of S.scene?.materials || []) {
    const slot = (S.project.slots ||= {})[m.name] || "paint";
    const area = S.project.areas?.[m.name] ?? "";
    const ss = select(slotNames, slot, (v) => {
      S.project.slots[m.name] = v;
      if (v === "paint" && !S.project.areas[m.name]) { const a = (m.name || "paint").toLowerCase().replace(/[^a-z0-9_]/g, "_").slice(0, 31) || "paint"; S.project.areas[m.name] = a; paintMap()[a] ||= m.color; }
      if (v !== "paint") S.project.areas[m.name] = "";
      changed(); renderPanel(true);
    });
    ss.title = SLOT_HELP[slot] || "";
    const as = select(["", ...areas], area, (v) => { (S.project.areas ||= {})[m.name] = v; changed(); renderPanel(true); });
    if (slot === "paint" && !area) as.classList.add("bad");
    p.append(el("div", { class: "row" }, colorInput(m), el("span", { style: "flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap", title: m.name }, m.name),
      el("div", { class: "f", style: "flex:none;width:96px" }, ss), el("div", { class: "f", style: "flex:none;width:120px" }, as)));
  }
}


function panelDrive(p) {
  p.append(driveChain());
  p.append(el("div", { class: "help" }, "A machine you sit in stands on a pair of tracks (driven by a hydrostatic drive) or on wheels (driven by a wheel drive, or a road drive for a truck), never both. A seat needs an engine and one of those. Each unit row has a name, and rows talk through signals written \"unit.output\" (e.g. travel.left)."));
  for (const t of ["seat", "passenger_seat", "engine", "track_pair", "hydrostatic_drive"]) p.append(arraySection(t));
  p.append(el("h3", {}, "Wheels"), el("div", { class: "help" }, "Wheels come in left-right pairs on axles; a machine uses tracks or axles, never both, and needs exactly two axle lines (a single axle or a bogie each make one). Wheels do not steer on their own: use an articulation with a steer row (Joints tab), or a road drive."), singleSection("wheels"), arraySection("axle", { titleOf: (a) => `${a.name || "axle"} on ${a.body || "?"}, z ${a.z ?? "?"}` }), arraySection("bogie"), arraySection("wheel_drive"), el("div", { class: "help" }, "A road drive is the game truck's: the first axle steers, the ones behind are driven through a box of gears chosen off the speed. It names the axles in the file's order and an engine with no power or governor. A machine has one drive."), arraySection("road_drive"));
  for (const t of ["hitch", "grade_hold"]) p.append(arraySection(t));
  p.append(singleSection("winch"), singleSection("bracket"));
}
// ---- handle mode and fitting boxes to a part
// the palette at the viewport's left: Move, Scale and Rotate for whatever is selected (a button is dimmed when the selection cannot do it)
function paintTools(t) {
  const box = $("#vtools"); if (!box) return;
  const caps = capsOf(t);
  box.replaceChildren(...[["move", "Move", "W", "M12 2v20M2 12h20M12 2l-3 3M12 2l3 3M12 22l-3-3M12 22l3-3M2 12l3-3M2 12l3 3M22 12l-3-3M22 12l-3 3"], ["size", "Scale", "E", "M4 20L20 4M14 4h6v6M10 20H4v-6"], ["rot", "Rotate", "R", "M20 12a8 8 0 1 1-3-6.2M20 3v5h-5"]].map(([m, label, key, d]) => {
    const on = caps.includes(m), b = el("button", { class: "vt" + (on && (capsOf(t).includes(S.gizmoMode) ? S.gizmoMode : "move") === m ? " on" : ""), disabled: !on, title: `${label} (${key})${on ? "" : ": select a box shape (Scale, Rotate), the cut face (Scale) or a joint (Rotate)"}`, onclick: () => setGizmoMode(m) });
    b.innerHTML = `<svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="${d}"/></svg>`; return b;
  }));
  box.hidden = !S.project;
}
function setGizmoMode(m) { S.gizmoMode = m; buildGizmo(); renderPanel(true); redraw(); }
function modeButtons() {
  const t = targetOf(S.selOverlay), caps = capsOf(t), ok = shapeIsBox(t);
  const b = (m, label, key) => el("button", { class: "small" + (S.gizmoMode === m ? " primary" : ""), disabled: !caps.includes(m), title: `${label} (${key})`, onclick: () => setGizmoMode(m) }, label);
  return el("div", { class: "row" }, el("label", {}, "handles"), b("move", "Move", "W"), b("size", "Size", "E"), b("rot", "Rotate", "R"),
    el("span", { class: "hint" }, ok ? "Shift snaps coarser" : "select a box shape to size or turn it"));
}
// the vertices of the selected model objects in the item's frame, at rest
function selectedPoints(limit, names = S.sel) {
  const pts = [], v = new THREE.Vector3(), cnt = names.size ?? names.length;
  for (const n of names) {
    const m = objMeshes.get(n); if (!m) continue;
    const a = m.geometry.attributes.position, step = Math.max(1, Math.floor((a.count * cnt) / limit));
    for (let i = 0; i < a.count; i += step) { v.fromBufferAttribute(a, i).applyMatrix4(modelGroup.matrix); pts.push(v.clone()); }
  }
  return pts;
}
// split the points along their long direction (in the plane across `axis`) into `n` slices; each slice becomes a box turned about `axis` to the slice's own direction
function fitBoxes(pts, n, axis, overlap) {
  const P = [[1, 2], [0, 2], [0, 1]][axis]; // the plane's two coordinates: x -> (y,z), y -> (x,z), z -> (x,y)
  const get = (p) => [p.getComponent(P[0]), p.getComponent(P[1])];
  const dirOf = (set) => {
    let mx = 0, my = 0; for (const p of set) { const [a, b] = get(p); mx += a; my += b; } mx /= set.length; my /= set.length;
    let sxx = 0, sxy = 0, syy = 0; for (const p of set) { const [a, b] = get(p); sxx += (a - mx) ** 2; sxy += (a - mx) * (b - my); syy += (b - my) ** 2; }
    const th = 0.5 * Math.atan2(2 * sxy, sxx - syy); return [Math.cos(th), Math.sin(th)];
  };
  // the long direction u in the plane; keep it pointing to +second coordinate (forward or up) so slices run in order
  let u = dirOf(pts); if (u[1] < 0 || (u[1] === 0 && u[0] < 0)) u = [-u[0], -u[1]];
  const t = pts.map((p) => { const [a, b] = get(p); return a * u[0] + b * u[1]; });
  const t0 = Math.min(...t), t1 = Math.max(...t), step = (t1 - t0) / n, boxes = [];
  for (let k = 0; k < n; k++) {
    const lo = t0 + k * step - overlap * step, hi = t0 + (k + 1) * step + overlap * step;
    const set = pts.filter((_, i) => t[i] >= lo && t[i] <= hi); if (set.length < 8) continue;
    let d = dirOf(set); if (d[1] < 0 || (d[1] === 0 && d[0] < 0)) d = [-d[0], -d[1]];
    // the box's long local axis is z (about x or y) or y (about z); turn it onto d
    const th = axis === 0 ? Math.atan2(-d[0], d[1]) : axis === 1 ? Math.atan2(d[0], d[1]) : Math.atan2(-d[0], d[1]);
    const R = new THREE.Matrix4().makeRotationAxis(new THREE.Vector3(...[[1, 0, 0], [0, 1, 0], [0, 0, 1]][axis]), th), Ri = R.clone().invert();
    const lo3 = new THREE.Vector3(1e9, 1e9, 1e9), hi3 = new THREE.Vector3(-1e9, -1e9, -1e9);
    for (const p of set) { const q = p.clone().applyMatrix4(Ri); lo3.min(q); hi3.max(q); }
    const mid = lo3.clone().add(hi3).multiplyScalar(0.5), half = hi3.clone().sub(lo3).multiplyScalar(0.5), c = mid.clone().applyMatrix4(R);
    const deg = [0, 0, 0]; deg[axis] = (th * 180) / Math.PI;
    const sh = { box: [r3(Math.max(0.01, half.x)), r3(Math.max(0.01, half.y)), r3(Math.max(0.01, half.z))], at: [r3(c.x), r3(c.y), r3(c.z)] };
    if (Math.abs(deg[axis]) > 0.05) sh.rot_deg = deg.map((x) => r3(x));
    boxes.push(sh);
  }
  return boxes;
}
function fitTool() {
  const it = item(), bodies = it.body || [];
  const sel = el("select", {}, ...bodies.map((b) => el("option", { value: b.name }, b.name)));
  const cnt = el("input", { type: "number", min: 1, max: 12, value: 3, style: "width:56px" });
  const ax = el("select", {}, el("option", { value: 0 }, "x (a side view: boom, stick, arm)"), el("option", { value: 1 }, "y (turns about up)"), el("option", { value: 2 }, "z (turns about forward)"));
  const rep = el("input", { type: "checkbox" }); rep.checked = true;
  const go = () => {
    if (isPosed()) { toast("Reset the pose first: boxes are fitted to the model at rest.", true); return; }
    if (!S.sel.size) { toast("Select the model parts of this body first (click them in the viewport).", true); return; }
    const b = bodies.find((x) => x.name === sel.value); if (!b) { toast("Add a body first.", true); return; }
    const pts = selectedPoints(60000); if (pts.length < 16) { toast("Too little geometry selected.", true); return; }
    const boxes = fitBoxes(pts, Math.max(1, Math.min(12, Number(cnt.value) || 1)), Number(ax.value), 0.06);
    if (!boxes.length) { toast("Could not fit boxes to that selection.", true); return; }
    const keep = rep.checked ? [] : b.shape || [];
    if (keep.length + boxes.length > 32) { toast("A body holds at most 32 boxes.", true); return; }
    b.shape = [...keep, ...boxes];
    S.selOverlay = null; changed(); buildOverlays(); renderPanel(true); toast(`${boxes.length} box${boxes.length > 1 ? "es" : ""} fitted to ${b.name}.`);
  };
  return el("div", { class: "card" }, el("div", { class: "help" }, "Fit angled boxes to the selected model parts: they are split along their long direction, and each slice becomes one box turned to follow it, slightly overlapping the next. Overlapping boxes count twice in a body's mass and centre of mass, so set `center_of_mass` and `inertia` yourself if that matters."),
    el("div", { class: "row" }, el("label", {}, "body"), sel), el("div", { class: "row" }, el("label", {}, "boxes"), cnt), el("div", { class: "row" }, el("label", {}, "turn about"), ax),
    el("div", { class: "row" }, el("label", {}, "replace shapes"), rep), el("div", { class: "row" }, el("button", { class: "primary", onclick: go }, "Fit boxes to selected parts"), el("span", { class: "dim" }, `${S.sel.size} selected`)));
}
const panelBodies = (p) => {
  p.append(el("div", { class: "help" }, "Rigid bodies: the first is the root and every other hangs from a joint. A body's shapes (drawn in the viewport) are what the physics collides with: click a shape to move it with the arrows. `part` names the model part that draws the body."));
  p.append(arraySection("body", { titleOf: (b) => `${b.name || "body"} — ${(b.shape || []).length} shapes, ${b.mass ?? "?"} kg${b.cut ? ", cuts" : ""}` }));
  p.append(modeButtons(), fitTool());
  p.append(el("div", { class: "row" }, el("button", { title: "Set the selected shape to the bounding box of the selected objects", onclick: boxFromSelection }, "Selected shape ← selected objects")));
};
function boxFromSelection() {
  const s = S.selOverlay; if (!s || s.sub !== "shape") { toast("Select a box shape first (click it in the viewport or open its card).", true); return; }
  const b = selectionBox(); if (b.isEmpty()) { toast("Select some objects first.", true); return; }
  const c = b.getCenter(new THREE.Vector3()), z = b.getSize(new THREE.Vector3());
  const sh = item().body[s.index].shape[s.si];
  delete sh.profile; delete sh.width; delete sh.thickness;
  sh.at = [r3(c.x), r3(c.y), r3(c.z)]; sh.box = [r3(Math.max(0.01, z.x / 2)), r3(Math.max(0.01, z.y / 2)), r3(Math.max(0.01, z.z / 2))];
  changed(); renderPanel(true);
}
// sliders that pose the joints so you can see (and place points on) a part that moves
// ---------------------------------------------------------------- shapes, joint placement and connections: the tools that go with a selected row
const RELEVANT_UNITS = ["seat", "engine", "pump", "hydrostatic_drive", "wheel_drive", "road_drive", "track_pair", "steer", "roll_spring", "hitch", "grade_hold", "control", "filter", "ram"];
function fitBodyShapes(row, mine, n, axis) {
  if (isPosed()) { toast("Reset the pose first: boxes are fitted to the model at rest.", true); return; }
  const pts = selectedPoints(60000, new Set(mine));
  if (pts.length < 16) { toast("This body has no model parts riding it yet: assign some first.", true); return; }
  row.shape = fitBoxes(pts, Math.max(1, Math.min(12, n)), axis, 0.06);
  S.selOverlay = null; changed(); buildOverlays(); renderPanel(true); toast(`${row.shape.length} box${row.shape.length > 1 ? "es" : ""} fitted to ${mine.length} part${mine.length > 1 ? "s" : ""}.`);
}
function bodyShapeTools(row, mine) {
  const n = el("input", { type: "number", min: 1, max: 12, value: 3, style: "width:56px" });
  const ax = el("select", {}, el("option", { value: 0 }, "turned about x (side view)"), el("option", { value: 1 }, "about y"), el("option", { value: 2 }, "about z"));
  return el("div", { class: "row" }, el("button", { class: "primary", title: "Replace this body's shapes with boxes fitted to the parts that ride it", onclick: () => fitBodyShapes(row, mine, Number(n.value) || 1, Number(ax.value)) }, "Fit boxes to its parts"), n, ax);
}
function removeSelShape() {
  const s = S.selOverlay; if (!s || s.sub !== "shape") return false;
  const b = item().body?.[s.index]; if (!b?.shape?.[s.si]) return false;
  if (b.shape.length <= 1) { toast("A body needs at least one shape.", true); return true; }
  b.shape.splice(s.si, 1); S.selOverlay = null; changed(); buildOverlays(); renderPanel(true); toast("Shape removed."); return true;
}
function duplicateSelShape() {
  const s = S.selOverlay; if (!s || s.sub !== "shape") return false;
  const b = item().body?.[s.index], sh = b?.shape?.[s.si]; if (!sh) return false;
  if (b.shape.length >= 32) { toast("A body holds at most 32 shapes.", true); return true; }
  const c = clone(sh); if (c.at) c.at = [r3(c.at[0] + 0.2), c.at[1], c.at[2]]; b.shape.splice(s.si + 1, 0, c);
  S.selOverlay = { ...s, si: s.si + 1 }; changed(); buildOverlays(); renderPanel(true); return true;
}
// one pose slider (also used by the Pose tab)
function poseRow(key, lo, hi, unit, after) {
  const val = el("span", { class: "dim", style: "width:64px;text-align:right" }, `${(S.pose[key] || 0).toFixed(1)}${unit}`);
  const sl = el("input", { type: "range", min: lo, max: hi, step: unit === "°" ? 0.5 : 0.01, value: S.pose[key] || 0, style: "flex:1" });
  sl.addEventListener("input", () => { S.pose[key] = Number(sl.value); val.textContent = `${Number(sl.value).toFixed(1)}${unit}`; buildOverlays(); after && after(); });
  return el("div", { class: "row" }, el("label", { title: key }, key), sl, val);
}
function jointTools(j) {
  const box = el("div");
  box.append(el("h3", {}, "Placement"));
  box.append(el("div", { class: "row" },
    el("button", { class: "small", title: "Click the model where the joint's pin is", onclick: () => startPick("the joint pivot", (pt, objName) => { const q = restPoint(pt, objName); j.at = [r3(q.x), r3(q.y), r3(q.z)]; changed(); buildOverlays(); renderPanel(true); }) }, "Pick the pivot on the model"),
    el("button", { class: "small", disabled: !S.sel.size, title: "Put the pivot at the middle of the selected parts", onclick: () => { const b = selectionBox(); if (b.isEmpty()) return; const c = b.getCenter(new THREE.Vector3()); j.at = [r3(c.x), r3(c.y), r3(c.z)]; changed(); buildOverlays(); renderPanel(true); } }, "Pivot ← selection")));
  if ((j.kind === "hinge" || j.kind === "slider") && Array.isArray(j.axis)) {
    const dirs = [["X", [1, 0, 0]], ["−X", [-1, 0, 0]], ["Y", [0, 1, 0]], ["−Y", [0, -1, 0]], ["Z", [0, 0, 1]], ["−Z", [0, 0, -1]]];
    const cur = (d) => d.every((v, i) => Math.abs(v - j.axis[i]) < 1e-6);
    box.append(el("div", { class: "row" }, el("label", { title: "the direction the joint turns about, or slides along" }, "axis"), ...dirs.map(([l, d]) => el("button", { class: "small" + (cur(d) ? " primary" : ""), onclick: () => { j.axis = clone(d); changed(); buildOverlays(); renderPanel(true); } }, l)),
      el("button", { class: "small", title: "Turn the joint the other way", onclick: () => { j.axis = j.axis.map((v) => (v === 0 ? 0 : -v)); changed(); buildOverlays(); renderPanel(true); } }, "flip")));
  }
  const lo = j.kind === "hinge" ? (j.turns ? -180 : j.min_deg) : j.min, hi = j.kind === "hinge" ? (j.turns ? 180 : j.max_deg) : j.max;
  if ((j.kind === "hinge" || j.kind === "slider") && lo != null && hi != null) box.append(el("h3", {}, "Try it"), poseRow(j.name, lo, hi, j.kind === "hinge" ? "°" : " m", () => renderChecks()), el("div", { class: "help" }, "Moves the joint in the viewport so you can see where it bends; the Pose tab (bottom left) has all of them."));
  return box;
}
// what a row reads and what reads it, from the signal graph
function connectionsOf(key) {
  const g = graphModel(), node = (k) => g.nodes.find((n) => n.key === k);
  return { inc: g.edges.filter((e) => e[1] === key).map((e) => ({ other: node(e[0]), label: e[2], kind: e[3], field: e[4], dst: e[1] })), out: g.edges.filter((e) => e[0] === key).map((e) => ({ other: node(e[1]), label: e[2], kind: e[3], field: e[4], dst: e[1] })) };
}
function connChip(e, removable) {
  const n = e.other, ok = n && n.table !== "missing";
  return el("div", { class: "conn " + e.kind + (ok ? "" : " gone"), title: ok ? `Open ${n.name}` : "names nothing", onclick: () => ok && selectUnit(n.table, n.name) },
    el("span", { class: "cn" }, n?.name || "?"), el("span", { class: "cl" }, e.label), removable && e.field ? el("button", { class: "small danger", title: "Disconnect (clear " + e.field + ")", onclick: (ev) => { ev.stopPropagation(); clearEdge(e.dst, e.field); } }, "✕") : null);
}
function connectionsView(table, row) {
  const c = connectionsOf(`${table}:${row.name}`), wrap = el("div", { class: "conns" });
  wrap.append(el("div", { class: "cgrp" }, "Reads"), ...(c.inc.length ? c.inc.map((e) => connChip(e, true)) : [el("div", { class: "dim" }, "nothing yet: a signal or a named link in this row's fields would show here")]));
  wrap.append(el("div", { class: "cgrp" }, "Feeds"), ...(c.out.length ? c.out.map((e) => connChip(e, false)) : [el("div", { class: "dim" }, "nothing reads this row")]));
  return wrap;
}
// the fields a row must have but does not
function missingInputs(table, row) {
  const spec = S.schema.tables[table]; if (!spec) return [];
  return spec.fields.filter((f) => f.req && (f.type === "signal" || f.type === "ref") && (row[f.key] === undefined || row[f.key] === "")).map((f) => f.key);
}
function driveChain() {
  const wrap = el("div", { class: "drivechain" });
  wrap.append(el("h3", {}, "How the drive is wired"), el("div", { class: "help" }, "Each unit with what it reads and what reads it, from the signal graph. Click a name to edit that unit; ✕ disconnects an input. Amber means a required input is empty."));
  let any = false;
  for (const t of ["seat", "engine", "hydrostatic_drive", "wheel_drive", "road_drive", "track_pair", "steer", "hitch", "grade_hold"]) for (const row of item()[t] || []) {
    any = true; const miss = missingInputs(t, row);
    wrap.append(el("div", { class: "dchead", onclick: () => selectUnit(t, row.name) }, el("b", {}, row.name), el("span", { class: "dim" }, t.replace(/_/g, " ")), miss.length ? el("span", { class: "warnchip", title: "required but empty" }, "needs " + miss.join(", ")) : null), connectionsView(t, row));
  }
  if (!any) wrap.append(el("div", { class: "note" }, "No drive units yet: a machine you sit in needs a seat, an engine, and tracks with a hydrostatic drive or wheels with a wheel or road drive. Auto-setup (Mod tab) builds a starter set."));
  return wrap;
}
function poseControls() {
  const rows = [];
  for (const j of joints()) {
    if (j.kind === "gimbal" || j.kind === "articulation") { for (const a of j.axes || []) if (!a.set && a.min_deg != null && a.max_deg > a.min_deg) rows.push([`${j.name}.${a.name}`, a.min_deg, a.max_deg, "°"]); }
    else if (j.kind === "hinge") { if (j.turns) rows.push([j.name, -180, 180, "°"]); else if (j.min_deg != null) rows.push([j.name, j.min_deg, j.max_deg, "°"]); }
    else if (j.min != null) rows.push([j.name, j.min, j.max, " m"]);
  }
  const struts = strutAxles().map((a) => ({ a, t: axleTravel(a) }));
  for (const { a, t } of struts) rows.push([`susp.${a.name}`, r3(t.lo - t.drop), r3(t.hi - t.drop), " m"]);
  const box = el("div");
  if (!rows.length) return el("div", { class: "help" }, "Add a joint to pose it.");
  for (const [key, lo, hi, unit] of rows) box.append(poseRow(key, lo, hi, unit));
  if (struts.length) {
    const set = (which) => { for (const { a, t } of struts) S.pose["susp." + a.name] = which === 0 ? 0 : which < 0 ? t.lo - t.drop : t.hi - t.drop; buildOverlays(); renderPanel(true); };
    box.append(el("div", { class: "row" }, el("label", { title: "Move every strut axle's wheels through the travel the game allows" }, "suspension"),
      el("button", { class: "small", title: "Every strut at its shortest: the wheels as close to the body as they can get", onclick: () => set(-1) }, "full bump"),
      el("button", { class: "small", title: "Mid-travel, as the model stands the wheel", onclick: () => set(0) }, "mid-travel"),
      el("button", { class: "small", title: "Every strut at its longest: the wheels as far from the body as they can get", onclick: () => set(1) }, "full droop")));
  }
  box.append(el("div", { class: "help" }, "Bodies, their model parts, shapes and tow points swing with each joint. Points are stored in the rest pose. A suspension slider reads in metres from mid-travel, where the model is taken to stand the wheel; its limits are the strut's travel (suspension_min and suspension_max)."));
  return box;
}
const panelJoints = (p) => {
  p.append(el("h3", {}, "Joints and rams"), ramTable());
  p.append(el("div", { class: "help" }, "A joint lets a child body move relative to its parent: a hinge, a slider, a gimbal (up to four axes at one point) or an articulation. List a joint after the one its parent hangs from. A ram moves a joint axis, and the engine's pump supplies the rams."));
  p.append(arraySection("joint", { titleOf: (j) => `${j.name || "joint"} (${j.kind}): ${j.parent} → ${j.child}` }), arraySection("pump"), arraySection("ram", { titleOf: (r) => `${r.name || "ram"} on ${r.joint || "?"}` }), arraySection("steer", { extra: articulationNote("steer") }), arraySection("roll_spring", { extra: articulationNote("roll_spring") }), arraySection("plane", { titleOf: (r) => `${r.name || "plane"}: ${r.child || "?"} in ${r.parent || "?"}'s plane` }));
};
// Steers and roll springs belong to an articulation (a hauler's hitch), and are easy to mistake for ordinary steering
function articulationNote(table) {
  const has = (item().joint || []).some((j) => j.kind === "articulation");
  const what = table === "steer"
    ? "Steers are for an ARTICULATION only: they turn the motored axis of an articulated joint, such as the hinge between a hauler's tractor and trailer. This is not ordinary steering. A truck's wheels steer through the road drive (Drive tab: steer, steer_max_deg); tracks steer through the travel mix (Controls tab)."
    : "Roll springs are for an ARTICULATION only: a spring on an articulated joint's free (roll) axis that rights a leaning body, such as a hauler's hitch. They are not wheel steering and not suspension; wheel suspension is set under Wheels (Drive tab).";
  return el("div", { class: "note" + (has ? "" : " warn") }, what, has ? null : el("div", { style: "margin-top:4px" }, "This item has no articulation joint, so a row here would be refused."));
}
const panelControls = (p) => {
  p.append(el("div", { class: "help" }, "Every control (axis, hold, press, toggle) holds the player's key bindings and exposes a signal called <name>.value. A select picks the speed range. A travel mix converts throttle and steer into left and right belt levers. Controls only work with a seat."));
  p.append(arraySection("control", { titleOf: (c) => `${c.name || "control"} (${c.kind || "axis"})` }), arraySection("filter"));
};
function panelExtras(p) {
  p.append(arraySection("recovery", { titleOf: (r, i) => `tow point ${i + 1} (${r.side})` }), singleSection("rings"), singleSection("deck"), singleSection("hooks"), singleSection("s_pins"), singleSection("bucket"), singleSection("coupler"), arraySection("hose", { titleOf: (r, i) => `hose ${i + 1}: ${r.from || "?"} → ${r.to || "?"}` }), singleSection("hose_look"));
  p.append(singleSection("scripts"), el("div", { class: "row" }, el("button", { class: "small", onclick: () => openScripts() }, "Open the script editor…")), singleSection("tune"));
  p.append(el("div", { class: "row" }, el("button", { class: "small", onclick: () => pickFile("Pick a .luau, .wav, .toml (rig/walk) or .coarse file to include", [".luau", ".wav", ".toml", ".coarse", ".jpg"], async (path) => {
    const name = path.split(/[\\/]/).pop();
    if (name.endsWith(".jpg")) (S.project.files ||= {}).picture = path;
    else {
      (S.project.files ||= {})[name] = path;
      if (name.endsWith(".luau")) { const k = /render/i.test(name) ? "render" : /cab/i.test(name) ? "cab" : "step"; (item().scripts ||= {})[k] = name; }
    }
    changed(); renderPanel(true); await pushProjectNow(); renderTabs(); toast("Added " + name + (name.endsWith(".wav") ? ": name it in a voice row" : "")); }) }, "Add file from disk…"),
    el("span", { class: "dim" }, Object.keys(S.project.files || {}).join(", "))));
  for (const t of ["container", "tailgate"]) p.append(arraySection(t));
  for (const t of ["lamp"]) p.append(arraySection(t));
  for (const t of ["wipers", "exhaust", "warning_light"]) p.append(singleSection(t));
  for (const t of ["tell_tale", "key_fob", "driver", "screen", "light_bar"]) p.append(arraySection(t));
}

function panelCheck(p) {
  const fs = S.findings, ne = fs.filter((f) => f.level === "error").length;
  p.append(el("h3", {}, "Check", el("span", { class: "sp" }), el("span", { class: ne ? "" : "ok" }, ne ? `${ne} errors` : fs.length ? "no errors" : "all checks pass")));
  p.append(el("div", { class: "help" }, "Offline version of the game's rules. A pass is no guarantee: the game reports one problem per launch and some rules are not recovered yet."));
  if (!fs.length) p.append(el("div", { class: "note", style: "border-color:#2f6a43;background:#1c2a21;color:#b8e6c6" }, "Nothing to fix."));
  for (const f of fs) p.append(el("div", { class: "find " + f.level, onclick: () => goTab(tabOfWhere(f.where)) }, el("span", { class: "l" }, f.level === "error" ? "ERROR" : "warn"), el("span", { class: "w" }, f.where), el("span", {}, f.msg)));
  p.append(el("h3", {}, "Export"));
  const dir = el("input", { type: "text", value: S.project.exportDir || defaultExportDir(), placeholder: "folder to write the mod into" });
  dir.addEventListener("change", () => { S.project.exportDir = dir.value; changed(false); });
  p.append(el("div", { class: "row" }, el("div", { class: "f" }, dir), el("button", { onclick: () => pickFolder(dir.value, (d) => { dir.value = d; S.project.exportDir = d; changed(false); }) }, "Browse…")));
  const sub = S.project.itemId ? `${dir.value.replace(/[\\/]$/, "")}` : "";
  p.append(el("div", { class: "help" }, `Writes mod.toml, ${S.project.itemId || "item"}.toml, the .mesh and any sounds/scripts into that folder. To try it in the game, put the folder in the game's mods folder. This tool never writes into the game for you.`));
  exportOptions(p);
  const log = el("pre", { class: "log", hidden: true });
  p.append(el("div", { class: "row" }, el("button", { class: "primary", onclick: () => doExport(dir.value, log) }, "Export mod"), el("span", { class: "dim" }, sub)), log);
  if (S.lastLog) { log.hidden = false; log.textContent = S.lastLog; }
}
function exportOptions(p) {
  const ex = (S.project.export = S.project.export || {});
  const o = S.official || {};
  const tick = (key, label, def, help) => {
    const c = el("input", { type: "checkbox" }); c.checked = ex[key] === undefined ? def : !!ex[key];
    c.onchange = () => { ex[key] = c.checked; changed(false); };
    return el("div", { style: "margin:6px 0" }, el("label", { style: "display:flex;gap:6px;align-items:center;width:auto" }, c, label), el("div", { class: "help", style: "margin-left:22px" }, help));
  };
  // the mesh is packed by this editor's own writer; the developers' tools are an option when they happen to be on this computer
  const packer = ex.packer || (ex.official === false ? "builtin" : "auto"), usingOfficial = packer === "official" || (packer === "auto" && !!o.tools);
  if (S.project.source.kind === "blend") {
    const sel = el("select", {}, el("option", { value: "auto", selected: packer === "auto" }, o.tools ? "Automatic (the developers' tools are here, so they are used)" : "Automatic (built-in writer)"),
      el("option", { value: "builtin", selected: packer === "builtin" }, "Built-in writer"),
      o.tools ? el("option", { value: "official", selected: packer === "official" }, "Developers' tools (mod_build.py)") : null);
    sel.addEventListener("change", () => { ex.packer = sel.value; delete ex.official; changed(false); renderPanel(true); });
    p.append(el("div", { class: "row" }, el("label", {}, "Mesh packer"), el("div", { class: "f" }, sel)),
      el("div", { class: "help" }, usingOfficial ? `Using the developers' packer (${o.tools}): the model goes out as a GLB and their tool makes the .mesh, with the checks the game makes. Choose the built-in writer to skip it.` : "Using this editor's own writer: it makes the .mesh itself and checks it against the game's limits. Nothing else needs to be installed."));
  }
  if (o.tools && o.uv) {
    p.append(tick("walk", "Make the walk surface (mod_walk.py)", false, "Lets a player on foot stand on the machine."), tick("coarse", "Make the far copy (mod_coarse.py)", false, "A cheaper model for distance. Made again whenever the mesh changes."));
  } else {
    p.append(el("div", { class: "help" }, "Optional extras, not available here: the walk surface (a player on foot can stand on the machine) and the far copy (a cheaper model at a distance) come from the developers' tools. The mod loads without them."));
  }
  if (S.project.source.kind === "blend" && usingOfficial) p.append(tick("keep_glb", "Keep the GLB beside the mesh", false, "The editor's GLB is the input to the developers' packer."));
}
function defaultExportDir() {
  const base = S.project.source.path ? S.project.source.path.replace(/[\\/][^\\/]*$/, "") : (S.settings.lastDir || "");
  const sep = base.includes("\\") ? "\\" : "/";
  return base ? `${base}${sep}${S.project.itemId || "vehicle"}-DT` : "";
}
async function doExport(dir, log) {
  if (!dir) { toast("Pick a folder first.", true); return; }
  await busy("Exporting (Blender is writing the mesh)…", async () => {
    try {
      await pushProjectNow();
      const r = await api("export", { outdir: dir });
      if (r.project) { S.project = r.project; }
      S.findings = r.findings || S.findings;
      S.lastLog = (r.ok ? "EXPORTED\n" : "NOT EXPORTED\n") + (r.log || []).join("\n") + (r.files ? "\n" + r.files.join("\n") : "");
      renderTabs(); renderPanel(); buildOverlays();
      toast(r.ok ? "Mod written." : "Export did not finish: see the log.", !r.ok);
    } catch (e) { failDialog("Could not export", "The mod was not written.", e); }
  });
}

// ---------------------------------------------------------------- dialogs
function modal(title, body, buttons) {
  const m = $("#modal"); m.textContent = ""; m.hidden = false;
  const close = () => { m.hidden = true; m.textContent = ""; };
  m.append(el("div", { class: "box" }, el("h2", {}, title), el("div", { class: "body" }, body), el("div", { class: "ft" }, ...buttons.map((b) => el("button", { class: b.primary ? "primary" : "", onclick: () => b.run ? b.run(close) : close() }, b.label)))));
  return close;
}
// a failed import is a dialog, not a toast: it stays until it is closed, and its text can be selected and copied
function failDialog(title, what, err) {
  const msg = String((err && err.message) || err || "unknown error").trim(), lines = msg.split("\n"), head = lines[0], rest = lines.slice(1).join("\n").trim();
  const full = `${title}\n${what}\n\n${msg}`;
  modal(title, el("div", { class: "faildlg" }, el("div", {}, what), el("div", { class: "failhead" }, head),
    rest ? el("pre", { class: "log failpre" }, rest) : null,
    el("div", { class: "help" }, "This stays open until you close it.")),
    [{ label: "Copy the details", run: () => { (navigator.clipboard ? navigator.clipboard.writeText(full) : Promise.reject()).then(() => toast("Copied."), () => toast("Select the text and copy it by hand.", true)); } }, { label: "Close", primary: true }]);
}
// ---- a format 1 mod, converted as it was opened: what was and was not converted
const CONV_SECTIONS = [
  ["dropped", "Could not be converted", "Format 2 cannot say these. They are left out; the note says why and what to do instead."],
  ["changed", "Converted, but read the note", "Translated, but format 2 means something a little different, or needs your attention."],
  ["added", "Added so the machine still works", "Format 1 had no table for these; format 2 insists on them."],
  ["converted", "Converted", "Translated one to one."],
];
function conversionText(cv) {
  const out = [`Converted from mod format 1 to format 2: ${Object.entries(cv.counts || {}).map(([k, v]) => v + " " + k).join(", ")}`, ""];
  for (const [st, title] of CONV_SECTIONS) { const es = (cv.entries || []).filter((e) => e.status === st); if (!es.length) continue; out.push(title.toUpperCase() + " (" + es.reduce((a, e) => a + e.count, 0) + ")"); for (const e of es) out.push(`  ${e.from}${e.to ? "  ->  " + e.to : ""}${e.count > 1 ? "  x" + e.count : ""}${e.note ? "\n      " + e.note : ""}`); out.push(""); }
  return out.join("\n");
}
function conversionDialog(cv) {
  if (!cv || !cv.entries) return;
  const errs = (S.findings || []).filter((f) => f.level === "error");
  const chip = (st, n) => el("span", { class: "cchip " + st }, `${n} ${st === "dropped" ? "not converted" : st}`);
  const body = el("div", { class: "convdlg" },
    el("div", { class: "help" }, "This mod was written for mod format 1. It was converted to format 2 as it was opened. Nothing is saved yet: look through this, then use Checks and File → Save project."),
    el("div", { class: "cchips" }, ...CONV_SECTIONS.map(([st]) => (cv.counts || {})[st] ? chip(st, cv.counts[st]) : null)),
    errs.length ? el("div", { class: "note warn" }, el("b", {}, `After conversion the checker still finds ${errs.length} problem${errs.length > 1 ? "s" : ""}:`), ...errs.slice(0, 8).map((f) => el("div", { class: "cerr" }, f.where + ": " + f.msg)), errs.length > 8 ? el("div", { class: "dim" }, `… and ${errs.length - 8} more (Checks tab)`) : null)
         : el("div", { class: "note ok" }, "After conversion the checker finds no problems. That is not the same as the machine behaving as it did: check the notes below."));
  for (const [st, title, sub] of CONV_SECTIONS) {
    const es = cv.entries.filter((e) => e.status === st); if (!es.length) continue;
    const n = es.reduce((a, e) => a + e.count, 0);
    const d = el("details", { class: "csec " + st, open: st !== "converted" }, el("summary", {}, el("b", {}, title), el("span", { class: "dim" }, `  ${n}`), el("span", { class: "dim csub" }, "  · " + sub)));
    for (const e of es) d.append(el("div", { class: "crow2" }, el("div", { class: "cfrom" }, e.from || "—", e.count > 1 ? el("span", { class: "dim" }, "  ×" + e.count) : null), el("div", { class: "cto" }, e.to ? "→ " + e.to : ""), e.note ? el("div", { class: "cnote" }, e.note) : null));
    body.append(d);
  }
  modal("Converted from format 1", body, [{ label: "Copy the report", run: () => { (navigator.clipboard ? navigator.clipboard.writeText(conversionText(cv)) : Promise.reject()).then(() => toast("Copied."), () => toast("Could not copy.", true)); } }, { label: "Close", primary: true }]);
  $("#modal .box")?.classList.add("wide");
}
function browse({ title, start, accept, folderMode, onPick, hint }) {
  let cur = start || "", chosen = null;
  const path = el("input", { type: "text", style: "width:100%" }), list = el("div", { class: "fl" });
  const btnOk = { label: folderMode ? "Use this folder" : "Open", primary: true, run: (close) => { const v = folderMode ? path.value : chosen; if (!v) return; close(); onPick(v); } };
  const body = el("div", {}, hint ? el("div", { class: "help" }, hint) : null, path, list);
  const close = modal(title, body, [{ label: "Cancel" }, ...(accept === "open" || accept === "open-mod" ? [{ label: "Open this folder as a mod", run: (c) => { c(); onPick(path.value); } }] : []), btnOk]);
  async function go(p) {
    try {
      const r = await api("fs?path=" + encodeURIComponent(p || cur));
      cur = r.path; path.value = r.path; chosen = null; list.textContent = "";
      if (r.parent) list.append(el("div", { class: "e d", onclick: () => go(r.parent) }, ".."));
      for (const d of r.roots || []) list.append(el("div", { class: "e d", onclick: () => go(d) }, d));
      const exts = Array.isArray(accept) ? accept : accept === "open-mod" ? [".zip", ".toml"] : accept === "open" ? [".blend", ".dtproj", ".zip"] : [];
      for (const e of r.entries) {
        const ok = e.dir || folderMode === true ? e.dir : exts.some((x) => e.name.toLowerCase().endsWith(x));
        if (!ok) continue;
        const full = r.path.replace(/[\\/]$/, "") + (r.path.includes("\\") ? "\\" : "/") + e.name;
        list.append(el("div", { class: "e" + (e.dir ? " d" : ""), ondblclick: () => e.dir ? go(full) : (close(), onPick(full)), onclick: () => {
          if (e.dir) { go(full); return; } chosen = full; [...list.children].forEach((c) => c.classList.remove("sel")); event.currentTarget.classList.add("sel"); } }, e.name));
      }
    } catch (e) { toast(e.message, true); }
  }
  path.addEventListener("keydown", (ev) => { if (ev.key === "Enter") go(path.value); });
  go(cur);
}
function openDialog() {
  browse({ title: "Open a .blend, a .dtproj project, a built mod (.zip or folder)", start: S.settings.lastDir || "", accept: "open",
    hint: "Pick a file, or browse into a mod folder (the one with mod.toml) and use “Open this folder as a mod”.", onPick: openPath });
}
function pickFolder(start, cb) { browse({ title: "Choose a folder", start, accept: [], folderMode: true, onPick: cb }); }
function pickFile(title, exts, cb) { browse({ title, start: S.settings.lastDir || "", accept: exts, onPick: cb }); }
async function openPath(path, item, opts) {
  await busy("Opening… (a .blend is read by Blender, large files take a while)", async () => {
    try {
      const newDoc = !!S.project && (S.project.source.kind !== "none" || !!S.path), prevDoc = S.doc, prevDirty = dirty;
      if (newDoc) await pushProjectNow();
      const st = await api("open", { path, item, branch: opts && opts.branch, newDoc });
      if (newDoc) { S.docDirty[prevDoc] = prevDirty; dirty = false; $("#vt-dirty").hidden = true; }
      applyState(st); S.notes = st.notes || []; S.sel.clear(); S.selOverlay = null; S.lastLog = "";
      await loadScene(); frameAll();
      S.osel = null; renderTabs(); renderPanel(); buildOverlays();
      document.title = `${S.project.item.name} — Dirt Town Mod Suite`;
      if (S.project.conversion) conversionDialog(S.project.conversion);
    } catch (e) { failDialog("Could not open it", `${String(path).split(/[\\/]/).pop() || path} could not be opened.`, e); }
  });
}
function settingsDialog() {
  const inp = el("input", { type: "text", value: S.settings.blender || "", placeholder: S.blender || "auto-detect", style: "width:100%" });
  const upd = el("input", { type: "checkbox" }); upd.checked = S.settings.checkUpdates !== false;
  const hideLeft = el("input", { type: "checkbox" }); hideLeft.checked = S.settings.hideLeftOut === true;
  const undoN = el("input", { type: "number", min: 0, max: 500, step: 1, value: S.settings.undoSteps ?? 50, style: "width:80px" });
  const tin = el("input", { type: "text", value: S.settings.officialTools || "", placeholder: (S.official && S.official.tools) || "optional: the folder holding mod_build.py", style: "width:100%" });
  modal("Settings", el("div", {}, el("div", { class: "row" }, el("label", {}, "Blender"), inp), el("div", { class: "row" }, el("label", {}, "Developers' tools"), tin), el("div", { class: "row" }, el("label", {}, "Undo steps"), undoN, el("span", { class: "dim" }, "edits Undo can step back through (0 turns it off)")), el("div", { class: "row" }, el("label", {}, "Outliner"), el("label", { class: "lg", style: "width:auto", title: "Parts you have left out of the model stay in the project; they just are not listed" }, hideLeft, "hide the “Left out of the model” section")), el("div", { class: "row" }, el("label", {}, "Updates"), el("label", { class: "lg", style: "width:auto" }, upd, "look for a new release when the program starts"), el("button", { class: "small", onclick: () => checkForUpdates(true) }, "Check now")), el("div", { class: "help" }, `Tools: ${(S.official && S.official.tools) || "not found"}. uv: ${(S.official && S.official.uv) || "not found"} (needed for the walk surface and far copy).`), el("div", { class: "help" }, S.blender ? `Using: ${S.blender}` : "Blender was not found. Install it (3.6 or newer) or enter the path to the blender executable.")),
    [{ label: "Cancel" }, { label: "Save", primary: true, run: async (c) => { try { applyState(await api("settings", { blender: inp.value, officialTools: tin.value, checkUpdates: upd.checked, hideLeftOut: hideLeft.checked, undoSteps: Math.max(0, Math.min(500, Math.floor(Number(undoN.value)) || 0)) })); undoTrim(); renderOutliner(); c(); toast("Saved."); } catch (e) { toast(e.message, true); } } }]);
}

// ---------------------------------------------------------------- top bar, view bar, boot
// ---------------------------------------------------------------- built-in window bar, File menu, project library
const winCtl = (action) => (TAURI ? TAURI.invoke("win_ctl", { action }) : Promise.resolve(false));
function menu(anchor, items) {
  document.querySelector(".menu-pop")?.remove();
  const pop = el("div", { class: "menu-pop" });
  const close = () => { pop.remove(); removeEventListener("mousedown", away, true); removeEventListener("keydown", esc, true); };
  const away = (e) => { if (!pop.contains(e.target) && e.target !== anchor) close(); };
  const esc = (e) => { if (e.key === "Escape") close(); };
  for (const it of items) {
    if (it === "-") { pop.append(el("div", { class: "sep" })); continue; }
    if (it.head) { pop.append(el("div", { class: "head" }, it.head)); continue; }
    pop.append(el("button", { class: "mi", disabled: !!it.disabled, title: it.title || "", onclick: () => { close(); it.run && it.run(); } }, el("span", {}, it.label), it.hint ? el("span", { class: "hint" }, it.hint) : null));
  }
  const r = anchor.getBoundingClientRect ? anchor.getBoundingClientRect() : { left: anchor.x, bottom: anchor.y - 2 };
  pop.style.left = r.left + "px"; pop.style.top = r.bottom + 2 + "px";
  document.body.append(pop);
  { const b = pop.getBoundingClientRect(); if (b.right > innerWidth - 6) pop.style.left = Math.max(6, innerWidth - b.width - 6) + "px"; if (b.bottom > innerHeight - 6) pop.style.top = Math.max(6, innerHeight - b.height - 6) + "px"; }
  addEventListener("mousedown", away, true); addEventListener("keydown", esc, true);
}
// Which game build is this for? Asked when a vehicle is started or a mod is imported; `onChoose` gets "staging2" or "stable"
function branchDialog({ title, intro, button, onChoose }) {
  if (!buildsDiffer()) { onChoose("stable"); return; }
  let b = localStorage.getItem("dt-new-branch") === "stable" ? "stable" : "staging2";
  const radios = ["staging2", "stable"].map((v) => { const r = el("input", { type: "radio", name: "nvb", value: v }); r.checked = v === b; r.onchange = () => { b = v; localStorage.setItem("dt-new-branch", v); }; return el("label", { class: "nvb" }, r, el("span", {}, el("b", {}, v), `  (build ${S.schema.branches[v].build})`, el("div", { class: "help" }, v === "staging2" ? "The newest build. Every row and key the developers' latest README describes: road drive, passenger seats, winch, deck, tow rings, the driver's steering hands ..." : "The public build. The editor refuses what only staging2 reads: " + stableLacksText() + "."))); });
  modal(title, el("div", {}, el("div", { class: "help" }, intro), ...radios), [{ label: "Cancel" }, { label: button, primary: true, run: (close) => { close(); onChoose(b); } }]);
}
// New vehicle: which game build, then the Blender file
function newVehicleDialog() {
  branchDialog({ title: "New vehicle", intro: "Which game build is this vehicle for? You can change it later under Mod Info.", button: "Choose the Blender file…",
    onChoose: (b) => browse({ title: "Open a Blender file", start: S.settings.lastDir || "", accept: [".blend"], hint: "Pick a .blend to turn into a Dirt Town vehicle.", onPick: (p) => openPath(p, undefined, { branch: b }) }) });
}
// Importing a built mod (.zip, folder, a mod loader's package): which game build, then the mod
function importModDialog() {
  branchDialog({ title: "Open a built mod", intro: "Which game build is this mod for? Its Checks are made for that build, and a mod written for format 1 is converted for it (stable has no seat camera keys, for example). You can change it later under Mod Info.", button: "Choose the mod…",
    onChoose: (b) => browse({ title: "Open a built mod (.zip or folder)", start: S.settings.lastDir || "", accept: "open-mod", hint: "Pick a mod's .zip, or browse into its folder and use “Open this folder as a mod”. A mod loader's package works too: the mod inside it is found.", onPick: (p) => openPath(p, undefined, { branch: b }) }) });
}
function openKind(kind) {
  if (kind === "mod") { importModDialog(); return; }
  const spec = {
    blend: { title: "Open a Blender file", accept: [".blend"], hint: "Pick a .blend to turn into a Dirt Town vehicle." },
    mod: { title: "Open a built mod (.zip or folder)", accept: [".zip", ".toml"], hint: "Pick a mod's .zip, or browse into its folder (the one with mod.toml) and use “Open this folder as a mod”.", folderBtn: true },
    project: { title: "Open a project", accept: [".dtproj"], hint: "A project saved by this editor." },
  }[kind];
  browse({ title: spec.title, start: S.settings.lastDir || "", accept: spec.folderBtn ? "open-mod" : spec.accept, hint: spec.hint, onPick: openPath });
}
async function doSave(path) {
  await pushProjectNow();
  const r = await api("save", { path });
  S.path = r.path; dirty = false; $("#vt-dirty").hidden = true; if (r.settings) S.settings = r.settings;
  $("#status").textContent = "saved " + r.path.split(/[\\/]/).pop(); toast("Saved " + r.path);
}
function saveAsDialog() {
  const base = defaultExportDir().replace(/-DT$/, "") || (S.settings.lastDir || "") + "/" + (S.project.itemId || "vehicle");
  const inp = el("input", { type: "text", value: S.path || base + ".dtproj", style: "width:100%" });
  modal("Save project as", el("div", {}, el("div", { class: "help" }, "A project (.dtproj) keeps your setup so you can come back to it. It is not the mod: use Export for that."),
    el("div", { class: "row" }, el("div", { class: "f" }, inp), el("button", { onclick: () => pickFolder(inp.value.replace(/[\\/][^\\/]*$/, ""), (d) => { const n = inp.value.split(/[\\/]/).pop() || "project.dtproj"; inp.value = d.replace(/[\\/]$/, "") + (d.includes("\\") ? "\\" : "/") + n; }) }, "Folder…"))),
    [{ label: "Cancel" }, { label: "Save", primary: true, run: async (c) => { try { await doSave(inp.value); c(); } catch (e) { toast(e.message, true); } } }]);
}
async function saveProject() {
  if (!S.path) { saveAsDialog(); return; }
  try { await doSave(S.path); } catch (e) { toast(e.message, true); }
}
const ago = (t) => { const s = Math.max(0, Date.now() / 1000 - t); return s < 90 ? "just now" : s < 5400 ? `${Math.round(s / 60)} min ago` : s < 129600 ? `${Math.round(s / 3600)} h ago` : `${Math.round(s / 86400)} days ago`; };
const KIND_LABEL = { blend: "Blender file", mod: "Mod folder", zip: "Mod (.zip)", project: "Project" };
// the project library: the ways to start, and what was opened lately (pinned first)
function libraryView(onDone) {
  const wrap = el("div", { class: "lib" });
  const go = (f) => () => { onDone && onDone(); f(); };
  wrap.append(el("div", { class: "starts" },
    el("button", { class: "start", onclick: go(() => newVehicleDialog()) }, el("b", {}, "New vehicle"), el("span", {}, "from a Blender file")),
    el("button", { class: "start", onclick: go(() => openKind("mod")) }, el("b", {}, "Open a built mod"), el("span", {}, ".zip or mod folder")),
    el("button", { class: "start", onclick: go(() => openKind("project")) }, el("b", {}, "Open a project"), el("span", {}, "a saved .dtproj"))));
  const rec = [...(S.settings.recent || [])].sort((a, b) => (b.pinned ? 1 : 0) - (a.pinned ? 1 : 0) || b.when - a.when);
  const list = el("div", { class: "recent" }, el("h3", {}, "Recent", el("span", { class: "sp" }), rec.some((r) => !r.pinned) ? el("button", { class: "small", onclick: async () => { applyState(await api("recent", { clear: true })); refreshLib(); } }, "Clear") : null));
  if (!rec.length) list.append(el("div", { class: "help" }, "Nothing opened yet."));
  for (const r of rec) list.append(el("div", { class: "rrow" + (r.exists ? "" : " gone") },
    el("button", { class: "pin" + (r.pinned ? " on" : ""), title: r.pinned ? "Unpin" : "Pin to the top", onclick: async () => { applyState(await api("recent", { path: r.path, pin: !r.pinned })); refreshLib(); } }, r.pinned ? "★" : "☆"),
    el("div", { class: "rmain", title: r.path, onclick: () => { if (!r.exists) { toast("That file is gone.", true); return; } onDone && onDone(); openPath(r.path); } }, el("div", { class: "rn" }, r.name || r.path.split(/[\\/]/).pop()), el("div", { class: "rp" }, `${KIND_LABEL[r.kind] || r.kind} · ${r.path}${r.exists ? "" : " (missing)"}`)),
    el("span", { class: "dim" }, ago(r.when)),
    el("button", { class: "small", title: "Remove from the list", onclick: async () => { applyState(await api("recent", { path: r.path, remove: true })); refreshLib(); } }, "×")));
  wrap.append(list);
  function refreshLib() { const n = libraryView(onDone); wrap.replaceWith(n); }
  return wrap;
}
function libraryDialog() { const close = modal("Project library", libraryView(() => close()), [{ label: "Close" }]); }
function fileMenu(anchor) {
  const have = S.project && S.project.source.kind !== "none";
  const rec = [...(S.settings.recent || [])].filter((r) => r.exists).sort((a, b) => b.when - a.when).slice(0, 6);
  menu(anchor, [
    { label: "Project library…", run: libraryDialog },
    "-",
    { label: "New vehicle from .blend…", run: () => newVehicleDialog() },
    { label: "Open a built mod (.zip / folder)…", run: () => openKind("mod") },
    { label: "Open a project…", run: () => openKind("project") },
    ...(rec.length ? ["-", { head: "Recent" }, ...rec.map((r) => ({ label: r.name || r.path.split(/[\\/]/).pop(), hint: KIND_LABEL[r.kind] || "", title: r.path, run: () => openPath(r.path) }))] : []),
    "-",
    ...((S.docs || []).length > 1 ? [{ label: "Close this project", run: () => closeDoc(S.doc) }] : []),
    { label: "Save project", hint: "Ctrl+S", disabled: !have, run: saveProject },
    { label: "Save project as…", hint: "Ctrl+Shift+S", disabled: !have, run: saveAsDialog },
    { label: "Export mod…", disabled: !have, run: () => goTab("check") },
    "-",
    { label: "Check for updates…", run: () => checkForUpdates(true) },
    { label: "Settings…", run: settingsDialog },
    ...(TAURI ? ["-", { label: "Quit", run: () => winCtl("close") }] : []),
  ]);
}
function setupShell() {
  $("#m-file").onclick = (e) => fileMenu(e.currentTarget);
  $("#m-edit").onclick = (e) => editMenu(e.currentTarget);
  $("#b-settings").onclick = settingsDialog;
  $("#q-save").onclick = saveProject;
  $("#q-export").onclick = () => goTab("check");
  $("#q-check").onclick = async () => { try { await pushProjectNow(); const n = S.findings.filter((f) => f.level === "error").length; toast(n ? n + " problem" + (n > 1 ? "s" : "") + " to fix (see Checks)" : "All checks pass.", !!n); } catch (e) { toast(e.message, true); } };
  initLayout();
  addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") { e.preventDefault(); e.shiftKey ? saveAsDialog() : saveProject(); }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "o") { e.preventDefault(); libraryDialog(); }
    // undo and redo (a text box keeps its own: Ctrl+Z there undoes typing)
    if ((e.ctrlKey || e.metaKey) && !e.altKey && (e.key.toLowerCase() === "z" || e.key.toLowerCase() === "y") && !e.target.closest?.("input, textarea, select, [contenteditable]") && $("#modal")?.hidden !== false) {
      e.preventDefault(); undoStep(e.key.toLowerCase() === "y" || e.shiftKey ? 1 : -1);
    }
  });
  if (!TAURI) { $("#winctl").hidden = true; return; }
  // the window has no frame of its own: this bar drags it, and thin edges resize it
  const drag = $("#drag");
  drag.addEventListener("mousedown", (e) => { if (e.button === 0 && e.detail === 1 && !e.target.closest("button")) winCtl("drag"); });
  drag.addEventListener("dblclick", (e) => { if (!e.target.closest("button")) winCtl("max").then(syncMax); });
  $("#w-min").onclick = () => winCtl("min");
  $("#w-max").onclick = () => winCtl("max").then(syncMax);
  $("#w-close").onclick = () => winCtl("close");
  for (const d of ["n", "s", "e", "w", "ne", "nw", "se", "sw"]) { const h = el("div", { class: "edge e-" + d }); h.addEventListener("mousedown", (e) => { if (e.button === 0) { e.preventDefault(); winCtl("resize:" + d); } }); document.body.append(h); }
  function syncMax(m) { document.body.classList.toggle("maxed", !!m); $("#w-max").textContent = m ? "❐" : "▢"; }
  addEventListener("resize", () => winCtl("state").then(syncMax));
  winCtl("state").then(syncMax);
}
setupShell();
addEventListener("beforeunload", (e) => { if (dirty) { e.preventDefault(); e.returnValue = ""; } });
S.jrMode = false;
function setJrMode(on) {
  if (typeof on !== "boolean") on = !!S.jrMode;
  S.jrMode = on; if (on) { S.showJoints = true; localStorage.setItem("dt-show-joints", "1"); S.sel.clear(); }
  S.jrBtn?.classList.toggle("on", on); cv.style.cursor = on ? "alias" : "";
  document.querySelectorAll("#viewpanel input").forEach((i) => { const l = i.closest("label"); if (l && /select only joints/.test(l.textContent)) i.checked = on; else if (l && /^joints & rams$/.test(l.textContent.trim())) i.checked = S.showJoints; });
  applyObjectStyles(); buildOverlays(); toast(on ? "Joints and rams only: click one to select it, J or the button to leave." : "Selecting everything again.");
}
(function viewbar() {
  // top right: the View menu and the camera; the switches live in the View menu, grouped, not in a bar
  const vb = $("#viewbar"), panel = $("#viewpanel");
  const tog = (key, ls, label, title, after) => { const c = el("input", { type: "checkbox", checked: !!S[key] }); c.onchange = () => { S[key] = c.checked; if (ls) localStorage.setItem(ls, c.checked ? "1" : "0"); (after || buildOverlays)(); }; return el("label", { class: "vrow", title }, el("span", {}, label), c); };
  const mode = el("select", {}, ...[["colours", "Colours (as exported)"], ["original", "Blender colours"], ["part", "By part"]].map(([v, l]) => el("option", { value: v }, l)));
  mode.onchange = () => { S.colorMode = mode.value; applyObjectStyles(); };
  S.showOverlays = true; S.showExcluded = false;
  const gr = el("input", { type: "checkbox", checked: true }); gr.onchange = () => { grid.visible = axes.visible = gr.checked; redraw(); };
  const sn = el("input", { type: "checkbox", checked: S.snapShapes }); sn.onchange = () => { S.snapShapes = sn.checked; localStorage.setItem("dt-snap-shapes", sn.checked ? "1" : "0"); toast(sn.checked ? "Dragging snaps to the other shapes' faces, edges and centres (Alt turns it off for one drag)." : "Snapping to shapes is off (Alt turns it on for one drag)."); };
  const sec = (t) => el("div", { class: "vsec" }, t);
  panel.append(
    sec("Model"), el("div", { class: "vrow" }, el("span", {}, "colours"), mode),
    tog("showExcluded", null, "left-out parts", "Show the objects the model leaves out", applyObjectStyles),
    sec("Machine"),
    tog("showOverlays", null, "boxes", "Collision shapes, wheels, tracks, the seat's eye and the winch"),
    tog("showJoints", "dt-show-joints", "joints & rams", "Joints (pivot, axis and stops) and the rams' pins: select one and move it with the arrows"),
    tog("jrMode", null, "select only joints & rams", "Clicks pick only joints and rams (J): the model, boxes and other points are left alone", setJrMode),
    tog("showCut", "dt-show-cut", "cutting edge", "A cutting body's edge line and cut face, a bucket's lip"),
    tog("showFill", "dt-show-fill", "fill", "What the machine carries: a container's room and load point, a bucket's load box and its lip and guard points"),
    tog("showHoses", "dt-show-hoses", "hoses", "The item file's [[hose]] rows, bent between their two parts"), tog("showTow", "dt-show-tow", "tow points", "The recovery points"), tog("showHitch", "dt-show-hitch", "hitch", "The hitch pin"),
    sec("Analysis"),
    tog("showSuspension", "dt-show-susp", "suspension", "Each strut's travel, a tyre's give, a bogie's pivot and swing"),
    tog("showRig", "dt-show-rig", "rigging", "Label where the lamps, exhaust, wipers, seat eyes, key fob, a bracket's shaft, an attachment's ears and the rig's cylinder pins stand"),
    sec("Helpers"), el("label", { class: "vrow", title: "Dragging snaps to the other shapes' faces, edges and centres" }, el("span", {}, "snap to shapes"), sn), el("label", { class: "vrow" }, el("span", {}, "grid and axes"), gr));
  const open = () => { panel.hidden = !panel.hidden; btn.classList.toggle("on", !panel.hidden); };
  const btn = el("button", { class: "small vbtn", title: "What the viewport shows", onclick: (e) => { e.stopPropagation(); open(); } }, "View ▾");
  addEventListener("pointerdown", (e) => { if (!panel.hidden && !panel.contains(e.target) && !btn.contains(e.target)) { panel.hidden = true; btn.classList.remove("on"); } });
  addEventListener("keydown", (e) => { if ((e.key === "j" || e.key === "J") && !e.ctrlKey && !e.metaKey && !e.altKey && !/^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement?.tagName || "")) setJrMode(!S.jrMode); });
  addEventListener("keydown", (e) => { if (e.key === "Escape" && !panel.hidden) { panel.hidden = true; btn.classList.remove("on"); } });
  const views = { Front: [Math.PI, 0.15], Back: [0, 0.15], Side: [Math.PI / 2, 0.1], Top: [0, 1.5] };
  const cam = el("div", { class: "vcam" }, ...Object.entries(views).map(([n, [y, pch]]) => el("button", { class: "small", title: n + " view", onclick: () => { orbit.yaw = y; orbit.pitch = pch; redraw(); } }, n)),
    el("button", { class: "small", title: "Frame the selection (F)", onclick: () => { S.sel.size ? frameBox(selectionBox()) : frameAll(); } }, "Frame"));
  const jrBtn = el("button", { class: "small", id: "vb-jr", title: "Select only joints and rams (J): clicks ignore the model, boxes and other points", onclick: () => setJrMode(!S.jrMode) }, "Joints & rams");
  S.jrBtn = jrBtn;
  if (new URLSearchParams(location.search).has("viewpanel")) open();
  vb.append(jrBtn, el("button", { class: "small", id: "vb-showall", hidden: true, onclick: showAll }, "Show all"), el("button", { class: "small", title: "Put every joint back to 0", onclick: () => { S.pose = {}; buildOverlays(); renderChecks(); } }, "Rest pose"), cam, btn);
})();
function welcome() {
  const w = $("#welcome"); w.textContent = "";
  w.append(el("div", { class: "card start-card" }, el("h2", {}, "Dirt Town Mod Suite"), el("p", {}, "Start from a Blender file, or open a mod that is already built to edit its numbers, colours, boxes and points."), libraryView()));
}
(async function boot() {
  try {
    S.schema = await api("schema");
    applyState(await api("state"));
    welcome();
    if (!S.settings.blender && !S.blender) toast("Blender was not found. Set its path under Settings to read .blend files.", true);
    await loadScene(); frameAll();
    { const q = new URLSearchParams(location.search).get("tab"); if (q === "bodies") S.pendingSel = ["body", 0]; else if (q && isDockTab(q)) S.dock = q; else if (q === "mod" || q === "check" || q === "export") S.rtab = q; }
    { const q = new URLSearchParams(location.search).get("pose"); if (q) { S.pose = Object.fromEntries(q.split(",").map((kv) => { const [k, v] = kv.split(":"); return [k, Number(v)]; })); } }
    { const g = new URLSearchParams(location.search).get("pan"); if (g) { const [x, y] = g.split(",").map(Number); S.graphPan = { x, y }; } }
    { const g = new URLSearchParams(location.search).get("yaw"); if (g) { orbit.yaw = Number(g); orbit.pitch = 0.15; setTimeout(() => { frameAll(); orbit.yaw = Number(g); redraw(); }, 50); } }
    renderTabs(); renderPanel(); buildOverlays(); resize(); if (S.pendingSel) selectItem(...S.pendingSel);
    if (S.project.source.kind !== "none") { document.title = `${S.project.item.name} — Dirt Town Mod Suite`; }
  } catch (e) { toast(e.message, true); }
})();
addEventListener("error", (e) => toast("Script error: " + e.message + " | " + String(e.error?.stack || "").split("\n").slice(1, 4).join(" | "), true));
addEventListener("unhandledrejection", (e) => toast("Error: " + (e.reason?.message || e.reason), true));
window.__dt = { S, renderer, camera, orbit, scene3, modelGroup, info: () => `canvas ${renderer.domElement.width}x${renderer.domElement.height} meshes ${objMeshes.size} gl ${!!renderer.getContext()} lost ${renderer.getContext().isContextLost()} cam ${camera.position.toArray().map((x) => x.toFixed(1))} calls ${renderer.info.render.calls} tris ${renderer.info.render.triangles}` };
if (location.search.includes("shot")) setTimeout(() => { // test harness: headless Chrome does not capture WebGL canvases, so show a copy as an <img>
  renderer.render(scene3, camera);
  const img = new Image(); img.src = renderer.domElement.toDataURL("image/png"); img.style.cssText = "position:absolute;inset:0;width:100%;height:100%;z-index:1;pointer-events:none";
  $("#view").append(img);
}, 8000);
if (location.search.includes("selftest")) setTimeout(async () => { // test harness: drives every tab and reports any exception into the page
  const out = [];
  const errs = [];
  window.addEventListener("error", (e) => errs.push("window.onerror: " + e.message + " | " + String(e.error?.stack || "").split("\n").slice(0, 4).join(" | ")));
  try {
    for (let round = 0; round < 2; round++) {
      for (const [id] of TABS) {
        goTab(id); const root = isDockTab(id) ? "#dockbody" : "#panel";
        const adds = [...document.querySelectorAll(root + " button")].filter((b) => ["+ Add", "+ add"].includes(b.textContent.trim()) || b.textContent.startsWith("+ "));
        for (const b of adds) { try { b.click(); } catch (e) { errs.push(id + " add: " + e.stack); } }
        renderPanel();
        for (const sel of document.querySelectorAll(root + " select")) { if (sel.options.length > 1) { sel.selectedIndex = 1; sel.dispatchEvent(new Event("change")); } }
        for (const inp of document.querySelectorAll(root + " input[type=number]")) { inp.value = "1"; inp.dispatchEvent(new Event("input")); }
        for (const c of document.querySelectorAll(root + " .card .hd")) c.click();
        renderPanel(true);
        out.push(`${id}: ok (${document.querySelectorAll(root + " .card").length} cards)`);
      }
    }
    for (const o of olPick.slice(0, 40)) { selectOverlay(o.userData); }
    await pushProjectNow();
    out.push("findings: " + S.findings.length + " (" + S.findings.filter((f) => f.level === "error").length + " errors)");
    out.push("sample: " + S.findings.slice(0, 4).map((f) => f.where + ": " + f.msg).join(" | "));
    // the signal graph pans with the middle mouse button
    goTab("signals"); S.graphPan = { x: 0, y: 0 };
    const gh = $("#graph");
    gh.dispatchEvent(new MouseEvent("mousedown", { button: 1, clientX: 100, clientY: 100, bubbles: true }));
    window.dispatchEvent(new MouseEvent("mousemove", { clientX: 60, clientY: 70 }));
    window.dispatchEvent(new MouseEvent("mouseup", { button: 1 }));
    out.push(`pan: ${S.graphPan.x},${S.graphPan.y} (expect -40,-30) grid: ${!!gh.querySelector("#ggrid")}`);
    if (S.graphPan.x !== -40 || S.graphPan.y !== -30) errs.push("middle-drag pan did not move the graph");
    { const k0 = S.graphPan.k || 1; gh.dispatchEvent(new WheelEvent("wheel", { deltaY: -200, clientX: 600, clientY: 300, bubbles: true, cancelable: true })); out.push(`zoom: ${k0} -> ${S.graphPan.k.toFixed(2)} (expect larger)`); if (!(S.graphPan.k > k0)) errs.push("wheel did not zoom the graph"); }
    goTab("check");
  } catch (e) { errs.push(e.stack || String(e)); }
  const pre = document.createElement("pre"); pre.id = "selftest"; pre.textContent = (errs.length ? "SELFTEST FAIL\n" + errs.join("\n") : "SELFTEST OK") + "\n" + out.join("\n");
  document.body.append(pre);
}, 4000);

// ---------------------------------------------------------------- colours: what a material looks like, and editing it
// A material's colour as the exported mod will have it: its paint area's colour if it is in one, else the colour you set, else the model's own.
function areaOf(info) { return S.project.source.kind === "blend" ? (S.project.areas?.[info.name] || "") : (info.area || ""); }
function effColor(info) {
  const area = areaOf(info);
  const pc = item().model?.paint || {};
  if (area && pc[area]) return pc[area];
  return S.project.colors?.[info.name] || info.color;
}
function setMatColor(info, rgb) {
  const area = areaOf(info);
  if (area) paintMap()[area] = rgb;
  else (S.project.colors ||= {})[info.name] = rgb;
  changed(false); applyObjectStyles(); refreshInspector();
}
const toHex = (c) => "#" + c.map((x) => Math.round(Math.max(0, Math.min(1, x)) * 255).toString(16).padStart(2, "0")).join("");
const fromHex = (h) => [1, 3, 5].map((i) => r3(parseInt(h.slice(i, i + 2), 16) / 255));
function colorInput(info, onAfter) {
  const inp = el("input", { type: "color", value: toHex(effColor(info)), title: areaOf(info) ? `paint area '${areaOf(info)}'` : "vertex colour of this material" });
  inp.addEventListener("input", () => { setMatColor(info, fromHex(inp.value)); onAfter && onAfter(); });
  return inp;
}
// the floating inspector: click a surface in the viewport to see and change its colour
S.hit = null;
function showHit(objName, matIndex) { S.hit = { objName, matIndex }; refreshInspector(); }
function refreshInspector() {
  let box = $("#inspector");
  if (!box) { box = el("div", { id: "inspector" }); $("#view").append(box); }
  box.textContent = "";
  if (!S.hit || !S.scene) { box.hidden = true; return; }
  const info = S.scene.materials[S.hit.matIndex];
  if (!info) { box.hidden = true; return; }
  box.hidden = false;
  const area = areaOf(info), blend = S.project.source.kind === "blend";
  const slot = blend ? (S.project.slots?.[info.name] || "paint") : info.slot;
  const members = (item().model?.paint && area) ? Object.keys(S.project.areas || {}).filter((m) => S.project.areas[m] === area).length : 0;
  box.append(el("div", { class: "ih" }, el("b", {}, info.name), el("button", { class: "small", onclick: () => { S.hit = null; refreshInspector(); } }, "×")),
    el("div", { class: "dim" }, `${S.hit.objName}  ·  slot ${slot}${area ? ` · paint area '${area}'` : " · fixed colour"}`),
    el("div", { class: "row" }, el("label", {}, "colour"), colorInput(info), el("span", { class: "dim" }, toHex(effColor(info)))));
  if (area) box.append(el("div", { class: "help" }, `Repaintable in game${members > 1 ? `; shared by ${members} materials` : ""}.`));
  else if (blend) box.append(el("div", { class: "help" }, "Written as the vertex colour of this material's faces."));
  else box.append(el("div", { class: "help" }, "Baked vertex colour: the whole material is recoloured when you export."));
  if (blend && slot === "paint" && !area) box.append(el("div", { class: "help" }, "Give it a paint area under Paint to make it repaintable."));
  if (S.project.colors?.[info.name]) box.append(el("button", { class: "small", onclick: () => { delete S.project.colors[info.name]; changed(false); applyObjectStyles(); refreshInspector(); } }, "reset to the model's colour"));
}
// which material a ray hit: the face index falls in one of the geometry's draw groups
function hitMaterial(hit) {
  const g = hit.object.geometry, fi = hit.faceIndex * 3;
  for (const gr of g.groups) if (fi >= gr.start && fi < gr.start + gr.count) return gr.materialIndex;
  return -1;
}

if (location.search.includes("colortest")) setTimeout(async () => { // test harness: recolour the biggest material through the inspector path and export
  const big = new Map();
  for (const o of S.scene.objects) for (const g of o.groups) big.set(g[2], (big.get(g[2]) || 0) + g[1]);
  const mi = [...big.entries()].sort((a, b) => b[1] - a[1])[0][0];
  const o = S.scene.objects.find((x) => x.groups.some((g) => g[2] === mi));
  showHit(o.name, mi);
  setMatColor(S.scene.materials[mi], [1, 0.1, 0.1]);
  await pushProjectNow();
  const r = await api("export", { outdir: "/tmp/dt-col-out" });
  const pre = document.createElement("pre"); pre.id = "colortest"; pre.textContent = JSON.stringify({ mat: S.scene.materials[mi].name, ok: r.ok, log: r.log }); document.body.append(pre);
}, 4000);
if (location.search.includes("posetest")) setTimeout(() => { // test harness: two tow points (one on the arm, one on the hull), joints posed
  item().recovery = [{ body: "arm", side: "front", at: [0.7, 1.1, 2.3], through: [1, 0, 0] }, { body: "chassis", side: "rear", at: [0.4, 1.0, -2.4] }, { body: "bucket", side: "front", at: [0.0, 0.5, 4.0], drawn: false }];
  S.pose = { lift: 38, tilt: -25 }; orbit.yaw = Math.PI * 0.55; orbit.pitch = 0.2; orbit.dist = 12; orbit.target.set(0, 1.5, 1);
  buildOverlays(); applyObjectStyles(); redraw();
}, 2500);
// test hook: ?cyltest prints how far each rig cylinder's placement is from "no move" at rest (the model is built at rest, so it should be ~0)
if (new URLSearchParams(location.search).has("cyltest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.rig?.cylinder) return; clearInterval(t);
    const I = new THREE.Matrix4(), rows = [];
    for (const [n, M] of cylinderMats()) { let d = 0; M.elements.forEach((v, i) => { d = Math.max(d, Math.abs(v - I.elements[i])); }); const o = S.scene.objects.find((x) => x.name === n); rows.push(`${n}: dev ${d.toFixed(3)} origin ${o.origin.map((v) => v.toFixed(2))} bbox ${o.bbox[0].map((v) => v.toFixed(2))}..${o.bbox[1].map((v) => v.toFixed(2))}`); }
    const pre = document.createElement("pre"); pre.id = "cyltest"; pre.textContent = rows.join("\n"); document.body.append(pre);
  }, 200);
}
// test hook: ?cylgap prints, per rig cylinder, where the posed barrel and shaft lie along the pin-to-pin line (distance from the base pin) and how far off that line they stray
if (new URLSearchParams(location.search).has("cylgap")) {
  const t = setInterval(() => {
    if (!S.scene || !S.rig?.cylinder) return; clearInterval(t);
    const ms = cylinderMats(), sc = S.scene.objects, rows = [];
    const pts = (n) => { const o = sc.find((x) => x.name === n), M = ms.get(n); const out = []; if (!M) return [new THREE.Vector3()]; for (const x of [o.bbox[0][0], o.bbox[1][0]]) for (const y of [o.bbox[0][1], o.bbox[1][1]]) for (const z of [o.bbox[0][2], o.bbox[1][2]]) out.push(new THREE.Vector3(x, y, z).applyMatrix4(M)); return out; };
    for (const r of S.rig.cylinder) {
      const pp = (n) => new THREE.Vector3(...sc.find((x) => x.name === n).origin).applyMatrix4(objMat(n)); const B = pp(r.base), E = pp(r.end);
      const d = E.clone().sub(B), L = d.length(); d.normalize();
      const rep = (n) => { const q = pts(n).map((p) => { const v = p.clone().sub(B), a = v.dot(d); return [a, v.sub(d.clone().multiplyScalar(a)).length()]; }); return `${Math.min(...q.map((x) => x[0])).toFixed(2)}..${Math.max(...q.map((x) => x[0])).toFixed(2)} off<=${Math.max(...q.map((x) => x[1])).toFixed(2)}`; };
      rows.push(`CYL ${r.barrel}: dist ${L.toFixed(2)} barrel_len ${r.barrel_length_m} | barrel ${rep(r.barrel)} | shaft ${rep(r.shaft)}`);
    }
    const pre = document.createElement("pre"); pre.id = "cylgap"; pre.textContent = rows.join("\n"); document.body.append(pre);
  }, 200);
}
// test hook: ?look=x,y,z,dist aims the camera at a point (item frame) from a distance, after the model has loaded
if (new URLSearchParams(location.search).has("look")) {
  const [x, y, z, d] = new URLSearchParams(location.search).get("look").split(",").map(Number);
  const t = setInterval(() => { if (!S.scene) return; clearInterval(t); setTimeout(() => { orbit.target.set(x, y, z); orbit.dist = d; redraw(); }, 150); }, 200);
}
// test hooks: ?fit=part:body:count:axis fits boxes to a model part (replacing that body's shapes); ?hmode=size|rot selects the first shape of the first body and shows those handles
{
  const q = new URLSearchParams(location.search);
  if (q.has("fit") || q.has("hmode")) {
    const t = setInterval(() => {
      if (!S.scene || !S.project) return; clearInterval(t);
      setTimeout(() => {
        if (q.has("fit")) for (const spec of q.get("fit").split(",")) {
          const [part, body, n, axis] = spec.split(":"); S.sel = new Set([part.startsWith("@") ? S.scene.objects[Number(part.slice(1))].name : part]);
          const b = item().body.find((x) => x.name === body);
          b.shape = fitBoxes(selectedPoints(60000), Number(n || 3), Number(axis || 0), 0.06);
        }
        if (q.has("fit")) { S.sel.clear(); changed(); applyObjectStyles(); buildOverlays(); }
        if (q.has("hmode")) { const bi = Number(q.get("bi") || 0); S.selOverlay = { table: "body", index: bi, sub: "shape", si: 0, field: "at" }; S.gizmoMode = q.get("hmode"); buildOverlays(); }
        redraw();
      }, 300);
    }, 200);
  }
}
// test hook: ?dragtest drags a size handle 0.5 m outward and turns a ring 20 degrees, through the real pointer maths, and prints before/after
if (new URLSearchParams(location.search).has("dragtest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(() => {
      const out = [], sh = item().body[2].shape[0], before = JSON.stringify(sh);
      S.selOverlay = { table: "body", index: 2, sub: "shape", si: 0, field: "at" };
      const r = cv.getBoundingClientRect();
      const toClient = (v) => { const p = v.clone().project(camera); return { clientX: r.left + ((p.x + 1) / 2) * r.width, clientY: r.top + ((1 - p.y) / 2) * r.height, shiftKey: false }; };
      placeCamera(); camera.updateMatrixWorld(true);
      // size: the +z face handle
      S.gizmoMode = "size"; buildOverlays();
      const R = boxRot(sh), dir = new THREE.Vector3(0, 0, 1).applyMatrix4(R), c = new THREE.Vector3(...sh.at), h0 = sh.box[2];
      const handle = c.clone().addScaledVector(dir, h0);
      setRay(toClient(handle)); startGizmoDrag({ kind: "size", axis: 2, sign: 1 });
      moveGizmoDrag(toClient(handle.clone().addScaledVector(dir, 0.5)));
      gdrag = null;
      out.push(`size: box z ${h0} -> ${sh.box[2]} (expect +0.25), at ${JSON.stringify(sh.at)} from ${JSON.stringify([c.x, c.y, c.z].map(r3))}`);
      // rotate: ring about x
      S.gizmoMode = "rot"; buildOverlays();
      const rot0 = (sh.rot_deg || [0, 0, 0])[0], cc = new THREE.Vector3(...sh.at), rad = 1.2 * orbit.dist * 0.12;
      const pt = (deg) => cc.clone().add(new THREE.Vector3(0, Math.cos((deg * Math.PI) / 180), Math.sin((deg * Math.PI) / 180)).multiplyScalar(rad));
      setRay(toClient(pt(10))); startGizmoDrag({ kind: "rot", axis: 0 });
      moveGizmoDrag(toClient(pt(30)));
      gdrag = null;
      out.push(`rot: x ${rot0} -> ${(sh.rot_deg || [0])[0]} (expect +20)`);
      const pre = document.createElement("pre"); pre.id = "dragtest"; pre.textContent = out.join("\n"); document.body.append(pre);
    }, 400);
  }, 200);
}
// test hook: ?wiztest=part:parentBody adds a moving body from that model part and prints the new rows
if (new URLSearchParams(location.search).has("wiztest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const [part, parent] = new URLSearchParams(location.search).get("wiztest").split(":");
      S.sel = new Set([part.startsWith("@") ? S.scene.objects[Number(part.slice(1))].name : part]);
      const before = JSON.stringify(item());
      const r = addMover({ name: "test_arm", parent, kind: "hinge", axisIx: 0, sign: -1, boxes: 2, control: "test_arm_move", endA: "Lower", endB: "Raise", key: "T / G", label: "Test arm" });
      await pushProjectNow();
      const it = item(), last = (a) => JSON.stringify((it[a] || []).slice(-1)[0]);
      const pre = document.createElement("pre"); pre.id = "wiztest";
      pre.textContent = [`result ${JSON.stringify(r)}`, "body " + last("body"), "joint " + last("joint"), "control " + last("control"), "ram " + last("ram"), "bind " + JSON.stringify(S.project.bind || null), `errors ${S.findings.filter((f) => f.level === "error").length}: ${S.findings.filter((f) => f.level === "error").slice(0, 4).map((f) => f.where + " " + f.msg).join(" | ")}`].join("\n");
      document.body.append(pre);
    }, 400);
  }, 200);
}
// test hook: ?errtest prints the check errors a moment after load
if (new URLSearchParams(location.search).has("errtest")) setTimeout(async () => { await pushProjectNow(); const e = S.findings.filter((f) => f.level === "error"); const pre = document.createElement("pre"); pre.id = "errtest"; pre.textContent = `errors ${e.length}: ${e.slice(0, 5).map((f) => f.where + " " + f.msg).join(" | ")}\njoint0 ${JSON.stringify(item().joint?.[0])}`; document.body.append(pre); }, 4000);
// test hook: ?openwiz opens the moving-body wizard on the Signals tab
if (new URLSearchParams(location.search).has("openwiz")) setTimeout(() => { [...document.querySelectorAll("#dockbody button")].find((b) => /moving body/i.test(b.textContent))?.click(); }, 1500);
// test hook: ?boxtest prints the rectangles of the main areas
if (new URLSearchParams(location.search).has("boxtest")) setTimeout(() => { const r = (s) => { const b = document.querySelector(s)?.getBoundingClientRect(); return b ? `${s}: x${Math.round(b.x)} y${Math.round(b.y)} w${Math.round(b.width)} h${Math.round(b.height)}` : s + ": none"; }; const pre = document.createElement("pre"); pre.id = "boxtest"; pre.textContent = ["#ws", "#left", "#centercol", "#view", "#viewbar", "#d-bottom", "#side", "#panel"].map(r).join("\n"); document.body.append(pre); }, 3000);
// test hook: ?proptest drives the outliner and properties and prints what happened
if (new URLSearchParams(location.search).has("proptest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [];
      window.addEventListener("error", (e) => errs.push(e.message));
      try {
        const cards = () => document.querySelectorAll("#panel .card").length;
        out.push(`nothing selected: title "${$("#prop-title").textContent}" cards ${cards()}`);
        selectItem("body", 2); out.push(`body 2: title "${$("#prop-title").textContent}" cards ${cards()} fit-tool ${!!document.querySelector("#panel .pparts")} modes ${document.querySelectorAll("#panel .row button").length > 0}`);
        selectItem("joint", 1); out.push(`joint 1: title "${$("#prop-title").textContent}" cards ${cards()} (joint + its ram) pose sliders ${document.querySelectorAll("#panel input[type=range]").length}`);
        selectItem("control", 0); out.push(`control 0: title "${$("#prop-title").textContent}" cards ${cards()}`);
        outlinerPick("stick_end", false); out.push(`part: title "${$("#prop-title").textContent}" rows ${document.querySelectorAll("#panel .pparts .pr").length}`);
        // drag the part row onto the boom body row, through real DOM events
        S.sel = new Set(); S.osel = null; S.outOpen.add("b:stick"); renderOutliner();
        const rows = [...document.querySelectorAll("#outliner .tr")];
        const src = rows.find((r) => r.querySelector(".nm")?.textContent === "stick_end"), dst = rows.find((r) => r.querySelector(".nm")?.textContent === "boom");
        out.push(`rows: src ${!!src} draggable ${src?.draggable} dst ${!!dst}`);
        const before = bindOf("stick_end").body;
        const dt = new DataTransfer();
        src.dispatchEvent(new DragEvent("dragstart", { bubbles: true, dataTransfer: dt }));
        dst.dispatchEvent(new DragEvent("dragover", { bubbles: true, cancelable: true, dataTransfer: dt }));
        out.push(`drop highlight: ${dst.classList.contains("drop")}`);
        dst.dispatchEvent(new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer: dt }));
        out.push(`stick_end rides: ${before} -> ${bindOf("stick_end").body} (manual binding ${JSON.stringify(S.project.bind)})`);
        // a new body from a selected part, then delete it
        const nb = bodies().length; S.sel = new Set(["bucket_rocker"]);
        const r = addMover({ name: "newbody", parent: "stick", kind: "hinge", axisIx: 0, sign: 1, boxes: 1, control: null });
        out.push(`new body: ${bodies().length - nb} added, name ${r?.bname}, joint ${r?.jname}, osel ${JSON.stringify(S.osel)}`);
        const outlinerHas = [...document.querySelectorAll("#outliner .tr .nm")].some((n) => n.textContent === "newbody");
        out.push(`outliner lists it: ${outlinerHas}`);
        deleteBody(bodies().findIndex((b) => b.name === "newbody"));
        out.push(`deleted: bodies ${bodies().length} (was ${nb}), joints named newbody_j ${joints().some((j) => j.name === "newbody_j")}`);
        // collapse the dock
        $("#d-collapse").click(); out.push(`dock collapsed: body hidden ${$("#dockbody").hidden} rows ${$("#centercol").style.gridTemplateRows}`);
        $("#d-collapse").click(); out.push(`dock expanded: body hidden ${$("#dockbody").hidden}`);
        goTab("joints"); out.push(`dock tab: ${S.dock} has joints content ${document.querySelectorAll("#dockbody .card, #dockbody table").length > 0}`);
        // the old bodies tab is gone
        out.push(`dock tabs: ${[...document.querySelectorAll("#dtabs button")].map((b) => b.textContent.trim()).join(", ")}`);
      } catch (e) { errs.push(e.stack || String(e)); }
      const pre = document.createElement("pre"); pre.id = "proptest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 500);
  }, 200);
}
// test hook: ?scrolltest checks that the outliner scrolls and keeps its place when it redraws
if (new URLSearchParams(location.search).has("scrolltest")) setTimeout(async () => { const o = $("#outliner"), out = []; out.push(`client ${o.clientHeight} scroll ${o.scrollHeight} overflowY ${getComputedStyle(o).overflowY}`); o.scrollTop = 300; out.push(`after set: ${o.scrollTop}`); renderOutliner(); await new Promise((r) => setTimeout(r, 50)); out.push(`after redraw: ${o.scrollTop}`); outlinerPick("wheel_l_idler", false); await new Promise((r) => setTimeout(r, 50)); out.push(`after selecting a part: ${o.scrollTop}`); const pre = document.createElement("pre"); pre.id = "scrolltest"; pre.textContent = out.join("\n"); document.body.append(pre); }, 3500);
// test hook: ?tabtest prints the bottom tabs' rectangles
if (new URLSearchParams(location.search).has("tabtest")) setTimeout(() => { const pre = document.createElement("pre"); pre.id = "tabtest"; pre.textContent = [...document.querySelectorAll("#dtabs button")].map((b) => { const r = b.getBoundingClientRect(); return `${b.textContent.trim()}: x${Math.round(r.x)} w${Math.round(r.width)} scrollW ${b.scrollWidth} cls ${b.className}`; }).join("\n") + "\ndtabs " + JSON.stringify($("#dtabs").getBoundingClientRect()) ; document.body.append(pre); }, 3000);
// test hook: ?newbody[=part] opens the New body dialog, optionally with a part selected
if (new URLSearchParams(location.search).has("newbody")) { const t = setInterval(() => { if (!S.scene || !S.project) return; clearInterval(t); setTimeout(() => { const p = new URLSearchParams(location.search).get("newbody"); if (p) S.sel = new Set([p]); newBodyDialog(); }, 600); }, 200); }
// test hooks: ?ltab=pose|stats picks the bottom-left tab; ?navtest drives the outliner with the keyboard and the reveal-on-select
{ const q = new URLSearchParams(location.search).get("ltab"); if (q) S.ltab = q; }
if (new URLSearchParams(location.search).has("navtest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], o = $("#outliner"), key = (k) => o.dispatchEvent(new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true }));
      const selName = () => document.querySelector("#outliner .tr.sel .nm")?.textContent;
      key("ArrowDown"); out.push("down 1: " + selName()); key("ArrowDown"); out.push("down 2: " + selName()); key("ArrowDown"); out.push("down 3: " + selName()); key("ArrowUp"); out.push("up: " + selName());
      key("End"); out.push("end: " + selName() + ` top ${o.scrollTop}`); key("Home"); out.push("home: " + selName() + ` top ${o.scrollTop}`);
      o.scrollTop = 0; S.outOpen.add("b:track_frame"); outlinerPick("wheel_r_sprocket", false);
      await new Promise((r) => setTimeout(r, 80));
      const row = document.querySelector("#outliner .tr.sel"), ob = o.getBoundingClientRect(), rb = row?.getBoundingClientRect();
      out.push(`select a far part from outside: row visible ${!!rb && rb.top >= ob.top - 1 && rb.bottom <= ob.bottom + 1} (scrollTop ${o.scrollTop})`);
      const pre = document.createElement("pre"); pre.id = "navtest"; pre.textContent = out.join("\n"); document.body.append(pre);
    }, 600);
  }, 200);
}
// test hook: ?graphtest drives the signal graph with mouse events: move a node, link two, add by right-click, disconnect
if (new URLSearchParams(location.search).has("graphtest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project || !GRAPH_EL?.isConnected || !GRAPH_EL._model) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [], wait = (ms = 80) => new Promise((r) => setTimeout(r, ms));
      window.addEventListener("error", (e) => errs.push(e.message));
      const ev = (type, x, y, extra = {}) => new MouseEvent(type, { bubbles: true, cancelable: true, clientX: x, clientY: y, button: 0, ...extra });
      const node = (key) => GRAPH_EL.querySelector(`g[data-node="${key}"]`);
      const center = (el2) => { const r = el2.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; };
      try {
        // 1. move a node, snapped
        let c = center(node("control:stick").querySelector("rect"));
        node("control:stick").dispatchEvent(ev("mousedown", c.x, c.y));
        window.dispatchEvent(ev("mousemove", c.x + 103, c.y + 47)); window.dispatchEvent(ev("mouseup", c.x + 103, c.y + 47)); await wait(120);
        const gp = S.project.graphPos?.["control:stick"];
        out.push(`moved (snap on): ${JSON.stringify(gp)} multiples of 25: ${gp && gp.x % 25 === 0 && gp.y % 25 === 0}`);
        // 2. the same without snapping
        S.graphSnap = false; c = center(node("control:stick").querySelector("rect"));
        node("control:stick").dispatchEvent(ev("mousedown", c.x, c.y)); window.dispatchEvent(ev("mousemove", c.x + 13, c.y + 7)); window.dispatchEvent(ev("mouseup", c.x + 13, c.y + 7)); await wait(120);
        const gp2 = S.project.graphPos["control:stick"]; out.push(`moved (snap off): ${JSON.stringify(gp2)} (was ${JSON.stringify(gp)})`); S.graphSnap = true;
        // 3. link: drag from lift's output port onto bucket_ram, choose ask
        const ramBefore = item().ram.find((r) => r.name === "slew_ram").ask;
        const port = node("control:lift").querySelector('[data-port="out"]'), pc = center(port), target = center(node("ram:slew_ram").querySelector("rect"));
        port.dispatchEvent(ev("mousedown", pc.x, pc.y)); window.dispatchEvent(ev("mousemove", target.x, target.y)); await wait(80);
        out.push(`link preview drawn: ${!!GRAPH_EL.querySelector('path[stroke-dasharray="6 4"]')}`);
        window.dispatchEvent(ev("mouseup", target.x, target.y)); await wait(80);
        const items = [...document.querySelectorAll(".menu-pop .mi")].map((b) => b.textContent.trim());
        out.push(`link menu: ${items.join(" | ")}`);
        [...document.querySelectorAll(".menu-pop .mi")].find((b) => /^ask ← lift\.value/.test(b.textContent.trim()))?.click(); await wait(120);
        out.push(`slew_ram.ask: ${ramBefore} -> ${item().ram.find((r) => r.name === "slew_ram").ask}`);
        // 4. disconnect that edge from its right-click menu
        const hits = [...GRAPH_EL.querySelectorAll('path[stroke="transparent"]')]; let cleared = false;
        for (const h of hits.filter((x) => x.dataset.b === "ram:slew_ram")) { const r = h.getBoundingClientRect(); h.dispatchEvent(ev("contextmenu", r.x + r.width / 2, r.y + r.height / 2, { button: 2 })); const mi = [...document.querySelectorAll(".menu-pop .mi")].find((b) => /clear ask/.test(b.textContent)); if (mi) { mi.click(); cleared = true; break; } document.querySelector(".menu-pop")?.remove(); }
        await wait(120); out.push(`disconnect: cleared=${cleared} ask now ${JSON.stringify(item().ram.find((r) => r.name === "slew_ram").ask)}`);
        item().ram.find((r) => r.name === "slew_ram").ask = ramBefore; changed(); renderPanel(true); await wait(80);
        // 5. add a control by right-click on the background
        const nControl = (item().control || []).length, svg = GRAPH_EL.querySelector("svg"), sr = svg.getBoundingClientRect();
        svg.dispatchEvent(ev("contextmenu", sr.x + 60, sr.y + sr.height - 60, { button: 2 })); await wait(60);
        const addItems = [...document.querySelectorAll(".menu-pop .mi")].map((b) => b.textContent.trim());
        out.push(`add menu: ${addItems.slice(0, 6).join(", ")} ... (${addItems.length})`);
        [...document.querySelectorAll(".menu-pop .mi")].find((b) => b.textContent.trim() === "Control" || /^Controls?$/.test(b.textContent.trim()))?.click(); await wait(150);
        const newRow = (item().control || []).slice(-1)[0], key = `control:${newRow?.name}`;
        out.push(`controls ${nControl} -> ${(item().control || []).length}; new "${newRow?.name}" at ${JSON.stringify(S.project.graphPos?.[key])}; node drawn: ${!!node(key)}`);
        // 6. reset the layout
        [...document.querySelectorAll(".dock-tools button")].find((b) => b.textContent === "Auto layout")?.click(); await wait(120);
        out.push(`auto layout: graphPos ${JSON.stringify(S.project.graphPos)}`);
      } catch (e) { errs.push(e.stack || String(e)); }
      const pre = document.createElement("pre"); pre.id = "graphtest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 800);
  }, 200);
}
// test hook: ?itemtest drives the Mod tab: items list, switch, add, remove
if (new URLSearchParams(location.search).has("itemtest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [], wait = (ms = 200) => new Promise((r) => setTimeout(r, ms));
      window.addEventListener("error", (e) => errs.push(e.message));
      try {
        goTab("mod"); await wait(100);
        out.push(`tabs: ${[...document.querySelectorAll("#rtabs button")].map((b) => b.textContent.trim()).join(" | ")}`);
        out.push(`rows: ${[...document.querySelectorAll("#panel .itm")].map((r) => r.querySelector(".nm").textContent + (r.classList.contains("on") ? "*" : "")).join(", ")}`);
        const row2 = document.querySelectorAll("#panel .itm")[1]; row2.click(); await wait(1500);
        out.push("toasts: " + [...document.querySelectorAll(".toast")].map((t) => t.textContent).join(" | ")); out.push(`after click: active ${S.activeItem} id ${S.project.itemId}, scene objects ${S.scene.objects.length}, outliner rows ${document.querySelectorAll("#outliner .tr").length}`);
        addItem(null); await wait(1500);
        out.push(`after add blank: ${S.items.length} items, active ${S.activeItem} (${S.project.itemId}), tab ${S.rtab}`);
        removeItem(S.activeItem); await wait(100); [...document.querySelectorAll("#modal button")].find((b) => b.textContent === "Remove")?.click(); await wait(1500);
        out.push(`after remove: ${S.items.length} items, active ${S.activeItem}`);
        goTab("check"); out.push(`export tab shows: ${!!document.querySelector("#panel .log, #panel button.primary")} (${document.querySelector("#panel h3")?.textContent})`);
        goTab("props"); selectItem("body", 0); out.push(`properties: ${$("#prop-title").textContent}`);
      } catch (e) { errs.push(e.stack || String(e)); }
      const pre = document.createElement("pre"); pre.id = "itemtest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 600);
  }, 200);
}
// test hook: ?vptest right-clicks the viewport with a part selected and assigns it to a body from the menu
if (new URLSearchParams(location.search).has("vptest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [], wait = (ms = 120) => new Promise((r) => setTimeout(r, ms));
      try {
        S.sel = new Set(["lift_l_rod"]); applyObjectStyles(); renderPanel(true);
        const before = bindOf("lift_l_rod").body;
        ray.set(new THREE.Vector3(1e6, 1e6, 1e6), new THREE.Vector3(0, 1, 0)); // aims at nothing: the selection stays as it is
        viewportMenu({ clientX: 600, clientY: 300 }); await wait();
        out.push("menu: " + [...document.querySelectorAll(".menu-pop .mi")].map((b) => b.textContent.trim()).join(" | "));
        [...document.querySelectorAll(".menu-pop .mi")].find((b) => b.textContent.trim() === "Assign to boom")?.click(); await wait();
        out.push(`lift_l_rod rides: ${before} -> ${bindOf("lift_l_rod").body}; outliner shows it under boom: ${[...document.querySelectorAll("#outliner .tr")].some((r) => r.querySelector(".nm")?.textContent === "lift_l_rod")}`);
        // the outliner's empty-space menu with a selection
        document.querySelector("#outliner").dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 100, clientY: 400 })); await wait();
        out.push("outliner menu: " + [...document.querySelectorAll(".menu-pop .mi")].map((b) => b.textContent.trim()).slice(0, 4).join(" | "));
      } catch (e) { errs.push(e.stack || String(e)); }
      const pre = document.createElement("pre"); pre.id = "vptest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 600);
  }, 200);
}
// test hook: ?seltest exercises the selection bar, hiding, select-similar, the box select and (for a .blend) paint areas
if (new URLSearchParams(location.search).has("seltest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [], wait = (ms = 100) => new Promise((r) => setTimeout(r, ms));
      window.addEventListener("error", (e) => errs.push(e.message));
      try {
        const names = [...objMeshes.keys()], blend = S.project.source.kind === "blend", a = names[3], b = names[4];
        setSelection([a], false); await wait();
        out.push(`bar visible: ${!$("#selbar").hidden}; buttons: ${[...document.querySelectorAll("#selbar button")].map((x) => x.textContent.trim()).join(" | ")}`);
        $("#selbar").querySelectorAll("button")[2 + (blend ? 1 : 0)].click(); await wait();   // Hide
        out.push(`hid ${[...S.hid]}: mesh visible ${objMeshes.get(a).visible}; show-all button ${!$("#vb-showall").hidden}`);
        showAll(); await wait(); out.push(`after show all: visible ${objMeshes.get(a).visible}, hidden set ${S.hid.size}`);
        const sim = similarTo(a); out.push(`similar to "${a}": ${sim.length} (token ${nameToken(a)})`);
        setSelection(onBody(a), false); out.push(`everything on ${bindOf(a).body}: ${S.sel.size}`);
        const cr = renderer.domElement.getBoundingClientRect();
        marqueeSelect({ x0: cr.left + 2, y0: cr.top + 2 }, { clientX: cr.right - 2, clientY: cr.bottom - 2, shiftKey: false }); await wait();
        out.push(`box select over the whole view: ${S.sel.size} of ${names.length} parts`);
        if (blend) {
          setSelection(names.slice(0, 12), false);
          const mats = new Set(S.sel.size ? [...S.sel].flatMap(partMaterialNames) : []);
          assignPaintArea("quicktest"); await wait();
          out.push(`paint area: ${mats.size} materials -> area ${JSON.stringify([...mats].slice(0, 3).map((m) => [m, S.project.slots[m], S.project.areas[m]]))}; area colour ${JSON.stringify(paintMap().quicktest)}`);
          assignPaintArea(""); out.push(`cleared: ${[...mats].slice(0, 2).map((m) => JSON.stringify(S.project.areas[m]))}`);
        }
      } catch (e) { errs.push(e.stack || String(e)); }
      const pre = document.createElement("pre"); pre.id = "seltest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 700);
  }, 200);
}
// test hook: ?shapetest exercises the shape, joint and connection tools
if (new URLSearchParams(location.search).has("shapetest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [], wait = (ms = 150) => new Promise((r) => setTimeout(r, ms));
      window.addEventListener("error", (e) => errs.push(e.message));
      const key = (k, extra = {}) => window.dispatchEvent(new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true, ...extra }));
      try {
        // shapes
        const bi = bodies().findIndex((b) => b.name === "stick"), b = bodies()[bi];
        selectItem("body", bi); await wait();
        const mine = (S.scene.objects).map((o) => o.name).filter((n) => bindOf(n).body === "stick");
        out.push(`stick: ${b.shape.length} shape(s), ${mine.length} part(s) ride it; fit button in properties: ${[...document.querySelectorAll("#panel button")].some((x) => x.textContent === "Fit boxes to its parts")}`);
        fitBodyShapes(b, mine, 3, 0); await wait();
        out.push(`after fitting 3 boxes to its parts: ${b.shape.length} shapes, first ${JSON.stringify(b.shape[0].box)} at ${JSON.stringify(b.shape[0].at)}`);
        S.outOpen.add("b:stick"); renderOutliner();
        const rows = [...document.querySelectorAll("#outliner .tr .nm")].map((n) => n.textContent).filter((n) => /^box \d/.test(n));
        out.push(`outliner shape rows: ${rows.join(" | ")}`);
        selectOverlay({ table: "body", index: bi, sub: "shape", si: 1, field: "at", label: "stick shape 2" }); await wait();
        out.push(`selected shape: ${JSON.stringify(S.selOverlay && { sub: S.selOverlay.sub, si: S.selOverlay.si })}`);
        const n0 = b.shape.length; key("d", { ctrlKey: true }); await wait(); out.push(`Ctrl+D: ${n0} -> ${b.shape.length}`);
        key("Delete"); await wait(); out.push(`Delete: -> ${b.shape.length}`);
        // joints
        const ji = joints().findIndex((j) => j.name === "stick_j"); selectItem("joint", ji); await wait();
        const btns = [...document.querySelectorAll("#panel button")].map((x) => x.textContent.trim());
        out.push(`joint tools: ${["Pick the pivot on the model", "Pivot ← selection", "X", "−Y", "flip"].map((l) => l + ":" + btns.includes(l)).join(" ")}; slider ${document.querySelectorAll("#panel input[type=range]").length}`);
        const j = joints()[ji], ax0 = JSON.stringify(j.axis);
        [...document.querySelectorAll("#panel button")].find((x) => x.textContent.trim() === "Y").click(); await wait();
        out.push(`axis ${ax0} -> ${JSON.stringify(j.axis)}`);
        [...document.querySelectorAll("#panel button")].find((x) => x.textContent.trim() === "flip").click(); await wait(); out.push(`flip -> ${JSON.stringify(j.axis)}`);
        j.axis = JSON.parse(ax0);
        [...document.querySelectorAll("#panel button")].find((x) => x.textContent.includes("Pick the pivot")).click(); out.push(`pick armed: ${!!S.pick}`); cancelPick();
        // connections
        const ri = (item().ram || []).findIndex((r) => r.name === "stick_ram"); selectItem("ram", ri); await wait();
        const chips = [...document.querySelectorAll("#panel .conn")].map((c) => c.querySelector(".cn").textContent + " (" + c.querySelector(".cl").textContent + ")");
        out.push(`stick_ram connections: ${chips.join(" | ")}`);
        const ask0 = item().ram[ri].ask; [...document.querySelectorAll("#panel .conn")].find((c) => /ask/.test(c.querySelector(".cl").textContent)).querySelector(".danger").click(); await wait();
        out.push(`disconnect: ask ${JSON.stringify(ask0)} -> ${JSON.stringify(item().ram[ri].ask)}; reads now: ${[...document.querySelectorAll("#panel .conn .cn")].map((x) => x.textContent).join(", ")}`);
        out.push(`graph highlight: selected node outlined ${!!GRAPH_EL?.querySelector('rect[stroke="#ffffff"]')}`);
        item().ram[ri].ask = ask0; changed(); renderPanel(true);
        // drive chain
        goTab("drive"); await wait();
        out.push(`drive chain: ${[...document.querySelectorAll("#dockbody .dchead b")].map((x) => x.textContent).join(", ")}`);
      } catch (e) { errs.push(e.stack || String(e)); }
      const pre = document.createElement("pre"); pre.id = "shapetest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 700);
  }, 200);
}
// test hooks: ?select=table:index opens that row's properties; ?selpart=a,b selects parts
{
  const q = new URLSearchParams(location.search);
  if (q.has("select") || q.has("selpart") || q.has("yaw") || q.has("susp") || q.has("rigging")) { const t = setInterval(() => { if (!S.scene || !S.project) return; clearInterval(t); setTimeout(() => {
    if (q.get("select")) { const [tb, ix] = q.get("select").split(":"); selectItem(tb, Number(ix)); }
    if (q.has("rigging")) { S.showRig = true; buildOverlays(); }
    if (q.has("susp")) { S.showSuspension = true; buildOverlays(); }
    if (q.has("yaw")) { orbit.yaw = Number(q.get("yaw")); orbit.pitch = Number(q.get("pitch") || 0.15); if (q.has("dist")) orbit.dist = Number(q.get("dist")); redraw(); }
    if (q.get("selpart")) setSelection(q.get("selpart").split(","), false);
  }, 700); }, 200); }
}
// test hook: ?foldtest folds the outliner's groups away and back, and checks the tree is the same as before
if (new URLSearchParams(location.search).has("foldtest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [], wait = (ms = 80) => new Promise((r) => setTimeout(r, ms));
      try {
        S.outOpen.add("b:boom"); S.outOpen.add("b:stick"); renderOutliner(); await wait();
        const rowsOf = () => [...document.querySelectorAll("#outliner .tr .nm")].map((n) => n.textContent).join("|");
        const before = rowsOf(), head = (k) => [...document.querySelectorAll("#outliner .tgrp")].find((g) => g.textContent.includes(k));
        out.push(`rows before: ${before.split("|").length}; groups: ${[...document.querySelectorAll("#outliner .tgrp")].map((g) => g.textContent).join(", ")}`);
        head("Bodies").click(); await wait(); out.push(`Bodies folded: ${rowsOf().split("|").filter(Boolean).length} rows left (units only)`);
        head("Units").click(); await wait(); out.push(`both folded: ${rowsOf().split("|").filter(Boolean).length} rows`);
        head("Bodies").click(); head("Units").click(); await wait();
        out.push(`both unfolded: same tree as before = ${rowsOf() === before}; open bodies still ${[...S.outOpen].join(",")}`);
        goTab("mod"); await wait(); out.push("Mod Info sections: " + [...document.querySelectorAll("#panel h3")].map((x) => x.textContent.trim()).join(" | ")); out.push(`Mod Info tab label: ${[...document.querySelectorAll("#rtabs button")].map((b) => b.textContent.trim()).join(" | ")}; model section there: ${[...document.querySelectorAll("#panel h3")].some((h3) => /^Model$/i.test(h3.textContent.trim()))}`);
        out.push(`graph column titles gone: ${![...GRAPH_EL.querySelectorAll("text")].some((x) => /Controls|Travel mix|Skeleton/.test(x.textContent))}`);
      } catch (e) { errs.push(e.stack || String(e)); }
      const pre = document.createElement("pre"); pre.id = "foldtest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 700);
  }, 200);
}
// test hook: ?floattest drives the Controls and Scripts windows
if (new URLSearchParams(location.search).has("floattest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [], wait = (ms = 90) => new Promise((r) => setTimeout(r, ms));
      window.addEventListener("error", (e) => errs.push(e.message));
      const key = (code, extra = {}) => { window.dispatchEvent(new KeyboardEvent("keydown", { code, key: extra.key || code.replace(/^Key/, "").toLowerCase(), bubbles: true, cancelable: true, ...extra })); };
      const keyUp = (code) => window.dispatchEvent(new KeyboardEvent("keyup", { code, bubbles: true, cancelable: true }));
      try {
        // ---- controls
        const w = openControls(); await wait(); w.auto = false;
        const rows = () => [...document.querySelectorAll(".ctable .crow:not(.chead)")];
        out.push(`controls window: ${rows().length} rows for ${(item().control || []).length} controls; Tools menu has it: ${(() => { $("#m-tools").click(); const r = [...document.querySelectorAll(".menu-pop .mi")].map((b) => b.textContent.trim().split(/\s+/)[0]).join(","); document.querySelector(".menu-pop")?.remove(); return r; })()}`);
        const lift = item().control.find((c) => c.name === "lift"), liftRow = () => rows().find((r) => r.querySelector(".cid")?.textContent === "lift.value");
        for (const k of ["key", "pad", "stick"]) delete lift[k]; w.render(); await wait();
        const cellChip = (dev, n = 0) => { const idx = { key: 2, pad: 3, stick: 4 }[dev]; return liftRow().children[idx].querySelectorAll(".bchip")[n]; };
        cellChip("key").click(); await wait();
        out.push(`prompt shown: ${!w.banner.hidden} "${w.banner.querySelector(".bp-text").textContent.slice(0, 70)}…"`);
        key("KeyW"); await wait(); out.push(`after W: next prompt "${w.banner.querySelector(".bp-text").textContent.slice(0, 50)}…"`);
        key("KeyS"); await wait(); out.push(`keyboard axis: ${JSON.stringify(lift.key)} (banner hidden ${w.banner.hidden})`);
        delete lift.key; w.render(); await wait(); cellChip("key").click(); await wait();
        key("ShiftLeft", { key: "Shift" }); key("KeyW"); await wait(); key("ArrowDown", { key: "ArrowDown" }); await wait();
        out.push(`modifier combo + arrow: ${JSON.stringify(lift.key)}`);
        delete lift.key; w.render(); await wait(); cellChip("key").click(); await wait(); key("PageUp", { key: "PageUp" }); await wait(); key("PageDown", { key: "PageDown" }); await wait(); out.push(`PageUp / PageDown: ${JSON.stringify(lift.key)}`);
        // typed binding
        w.render(); await wait(); (liftRow().children[2].querySelectorAll(".bchip")[1] || cellChip("key")).click(); await wait();
        const typed = w.banner.querySelector("input[type=text]"); typed.value = "Home / End"; typed.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true })); await wait();
        out.push(`typed binding as a second one: ${JSON.stringify(lift.key)}`);
        // a fake gamepad
        const pad = { id: "Fake pad", mapping: "standard", axes: [0, 0, 0, 0], buttons: Array.from({ length: 17 }, () => ({ value: 0 })) };
        navigator.getGamepads = () => [pad];
        cellChip("pad").click(); await wait(); pad.axes[3] = -0.95; await wait(150);
        out.push(`gamepad stick pushed up toward the positive end: ${JSON.stringify(lift.pad)}`);
        delete lift.pad; pad.axes[3] = 0; w.render(); await wait(); cellChip("pad").click(); await wait(); pad.axes[1] = 0.9; await wait(150); out.push(`stick pushed down: ${JSON.stringify(lift.pad)}`); pad.axes[1] = 0;
        // a hold control, mouse + gamepad button + trigger
        (item().control ||= []).push({ name: "horn_test", label: "Horn test", kind: "hold" }); changed(); w.render(); await wait();
        const hr = () => rows().find((r) => r.querySelector(".cid")?.textContent === "horn_test.value");
        hr().children[2].querySelector(".bchip").click(); await wait(); w.banner.querySelector(".mzone").dispatchEvent(new MouseEvent("mousedown", { button: 2, bubbles: true, cancelable: true })); await wait();
        const hc = item().control.find((c) => c.name === "horn_test"); out.push(`hold, mouse: ${JSON.stringify(hc.key)}`);
        hr().children[3].querySelector(".bchip").click(); await wait(); pad.buttons[0] = { value: 1 }; await wait(150); out.push(`hold, gamepad button: ${JSON.stringify(hc.pad)}`); pad.buttons[0] = { value: 0 };
        hr().children[3].querySelector(".bchip.empty, .bchip").click(); await wait(); pad.buttons[7] = { value: 1 }; await wait(150); out.push(`gamepad trigger replaces it: ${JSON.stringify(hc.pad)}`); pad.buttons[7] = { value: 0 };
        // joystick / wheel
        hr().children[4].querySelector(".bchip").click(); await wait(); const dsel = w.banner.querySelector("select"); dsel.value = "wheel"; pad.axes[0] = 0.9; await wait(150);
        out.push(`wheel axis: ${JSON.stringify(hc.stick)}`); pad.axes[0] = 0;
        // auto-advance: after the keyboard binding it asks for the gamepad one
        w.auto = true; delete hc.key; delete hc.pad; delete hc.stick; w.render(); await wait(); hr().children[2].querySelector(".bchip").click(); await wait(); key("KeyH"); await wait(150);
        out.push(`auto-advance: key ${JSON.stringify(hc.key)}; now asking: "${w.banner.hidden ? "nothing" : w.banner.querySelector(".bp-text").textContent.slice(0, 55)}…"`);
        w.banner.querySelectorAll("button")[w.banner.querySelectorAll("button").length - 1].click(); await wait(); out.push(`cancelled: banner hidden ${w.banner.hidden}, pad ${JSON.stringify(hc.pad)}`);
        // clear a binding with its x
        liftRow().children[2].querySelector(".bx").click(); await wait(); out.push(`cleared one: ${JSON.stringify(lift.key)}`);
        item().control = item().control.filter((c) => c.name !== "horn_test"); changed(); w.close();
        // ---- scripts
        const sw = openScripts("render"); await wait(300);
        const ta = () => document.querySelector(".fwin textarea.code");
        out.push(`scripts window: tabs ${[...document.querySelectorAll(".stabs .dt")].map((b) => b.textContent.trim()).join(" | ")}; render text loaded ${ta()?.value.length} chars, status "${document.querySelector(".sst")?.textContent}"`);
        const file = item().scripts.render; ta().value += "\n-- edited in the window\n"; ta().dispatchEvent(new Event("input")); await wait(400);
        out.push(`edit kept in the project: ${(S.project.scriptsText?.[file] || "").includes("edited in the window")}`);
        await pushProjectNow(); out.push(`checks after the edit: ${S.findings.filter((f) => f.level === "error").length} errors`);
        [...document.querySelectorAll(".stabs .dt")].find((b) => b.textContent.startsWith("Step")).click(); await wait();
        [...document.querySelectorAll(".fwin button")].find((b) => /Create the step script/.test(b.textContent)).click(); await wait(200);
        out.push(`step script created: ${item().scripts.step}; template ${(S.project.scriptsText?.[item().scripts.step] || "").split("\n")[0].slice(0, 40)}…; hint "${document.querySelector(".sbar .sh")?.textContent}"`);
        ta().value = "-- nothing here\n"; ta().dispatchEvent(new Event("input")); await wait(); out.push(`hint when the function is missing: "${document.querySelector(".sbar .sh")?.textContent.slice(0, 60)}…"`);
        ta().value = "function step(dt)\nend\n"; ta().dispatchEvent(new Event("input")); await wait(400);
        const r = await api("export", { outdir: "/tmp/dt-script-export" }); out.push(`export: ok ${r.ok}; wrote ${(r.files || []).filter((f) => /\.luau$/.test(f)).join(", ")}`);
      } catch (e) { errs.push(e.stack || String(e)); }
      const pre = document.createElement("pre"); pre.id = "floattest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 800);
  }, 200);
}
// test hook: ?openwin=controls|scripts opens that window once the model is loaded
{ const q = new URLSearchParams(location.search).get("openwin"); if (q) { const t = setInterval(() => { if (!S.scene || !S.project) return; clearInterval(t); setTimeout(() => { if (q === "controls") openControls(); else openScripts(q.includes(":") ? q.split(":")[1] : "render"); }, 600); }, 200); } }

// a quiet check for a newer release a moment after start-up (not in the test pages, which have a query string)
if (!location.search) setTimeout(() => checkForUpdates(false), 3000);
// test hook: ?updatetest runs the update dialog against whatever DT_UPDATE_URL the server was started with
if (new URLSearchParams(location.search).has("updatetest")) {
  setTimeout(async () => {
    const out = [], errs = [], wait = (ms = 150) => new Promise((r) => setTimeout(r, ms));
    try {
      const m = () => (document.querySelector("#modal:not([hidden]) .box"));
      const until = async (f) => { for (let i = 0; i < 200 && !f(); i++) await wait(100); };
      checkForUpdates(true); await until(() => m());
      out.push(`dialog: "${m()?.querySelector("h2")?.textContent}" | ${m()?.querySelector(".body")?.textContent.replace(/\s+/g, " ").slice(0, 150)}`);
      out.push(`buttons: ${[...document.querySelectorAll("#modal .ft button")].map((b) => b.textContent).join(" | ")}`);
      [...document.querySelectorAll("#modal .ft button")].find((b) => b.textContent === "Update now")?.click(); await until(() => m()?.querySelector("h2")?.textContent === "Updated");
      out.push(`after Update now: "${m()?.querySelector("h2")?.textContent}" | ${m()?.querySelector(".body")?.textContent.slice(0, 70)} | buttons ${[...document.querySelectorAll("#modal .ft button")].map((b) => b.textContent).join(" | ")}`);
      const u = await api("update"); out.push(`server says installed: ${u.installed}`);
    } catch (e) { errs.push(e.stack || String(e)); }
    const pre = document.createElement("pre"); pre.id = "updatetest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
  }, 800);
}
// test hook: ?libtest opens the project library dialog (for a screenshot of it)
if (new URLSearchParams(location.search).has("libtest")) setTimeout(() => libraryDialog(), 900);
// test hook: ?floatdragtest drags a floating window by its title bar
if (new URLSearchParams(location.search).has("floatdragtest")) {
  setTimeout(async () => {
    const out = [], errs = [], wait = (ms = 60) => new Promise((r) => setTimeout(r, ms));
    try {
      const w = openScripts(); await wait(300);
      const head = w.el.querySelector(".fh"), r0 = w.el.getBoundingClientRect();
      const ev = (t, x, y) => new PointerEvent(t, { clientX: x, clientY: y, bubbles: true, cancelable: true, button: 0, pointerId: 1 });
      head.dispatchEvent(ev("pointerdown", r0.left + 40, r0.top + 12)); await wait();
      out.push(`dragging class on: ${w.el.classList.contains("dragging")}`);
      for (let i = 1; i <= 10; i++) { head.dispatchEvent(ev("pointermove", r0.left + 40 + i * 20, r0.top + 12 + i * 10)); await wait(20); }
      await wait(60);
      out.push(`mid-drag: left still ${w.el.style.left === Math.round(r0.left) + "px" || parseFloat(w.el.style.left) === r0.left}, transform ${w.el.style.transform}`);
      head.dispatchEvent(ev("pointerup", r0.left + 240, r0.top + 112)); await wait(100);
      const r1 = w.el.getBoundingClientRect();
      out.push(`moved by dx=${Math.round(r1.left - r0.left)} dy=${Math.round(r1.top - r0.top)} (want 200, 100)`);
      out.push(`after: transform "${w.el.style.transform}", class dragging ${w.el.classList.contains("dragging")}`);
      out.push(`saved: ${localStorage.getItem("dt-float-scripts")}`);
    } catch (e) { errs.push(e.stack || String(e)); }
    const pre = document.createElement("pre"); pre.id = "floatdragtest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
  }, 1500);
}
// test hook: ?bigtest puts thousands of parts in the outliner and checks the windowed list and the hide-left-out setting
if (new URLSearchParams(location.search).has("bigtest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [], wait = (ms = 120) => new Promise((r) => setTimeout(r, ms));
      try {
        const N = 5000, box = $("#outliner"), trs = () => [...box.querySelectorAll(".tr")], names = () => trs().map((r) => r.querySelector(".nm")?.textContent);
        const small = S.outRows.length, origBind = bindOf; bindOf = (n) => (n.startsWith("zpart_") ? { body: null, src: "test" } : origBind(n)); // these parts belong to no body
        for (let i = 0; i < N; i++) S.scene.objects.push({ name: "zpart_" + String(i).padStart(4, "0") });
        S.outOpen.add("left"); renderOutliner(); await wait();
        out.push(`rows in the list: ${S.outRows.length} (was ${small}); drawn in the page: ${trs().length}; virtual ${S.outVirt}`);
        out.push(`scroll height ${box.scrollHeight} ≈ total ${S.outTops[S.outTops.length - 1]}`);
        box.scrollTop = box.scrollHeight; box.dispatchEvent(new Event("scroll")); await wait();
        const nm = names(); out.push(`group row names: ${S.outRows.filter((r) => /Other parts|Left out/.test(r.o.name || "")).map((r) => r.o.name + " (" + r.o.ct + ")")}`); out.push(`at the bottom the last row is ${nm[nm.length - 1]}; drawn ${trs().length}`);
        const lastRect = trs().pop().getBoundingClientRect(), br = box.getBoundingClientRect(); out.push(`last row inside the box: ${lastRect.bottom <= br.bottom + 1 && lastRect.top >= br.top}`);
        box.scrollTop = 0; box.dispatchEvent(new Event("scroll")); await wait();
        const idx = S.outRows.findIndex((r) => r.o.name === "zpart_2500"); outlinerShow(idx); await wait();
        out.push(`jump to zpart_2500: drawn ${names().includes("zpart_2500")}`);
        // a filter narrows 5000 parts to a few
        const f = $("#outl-filter"); f.value = "zpart_4999"; f.dispatchEvent(new Event("input")); await wait();
        out.push(`filter zpart_4999: rows ${S.outRows.length}, shows ${names().filter((n) => n && n.startsWith("zpart")).join(",")}`);
        f.value = ""; f.dispatchEvent(new Event("input")); await wait();
        // keys walk the list, not just the drawn rows
        S.sel = new Set(["zpart_0000"]); renderOutliner(); await wait();
        const before = S.outRows.filter((r) => !r.grp).findIndex((r) => r.o.sel);
        out.push(`selected row index ${before}`);
        // the setting
        S.settings.hideLeftOut = true; renderOutliner(); await wait();
        out.push(`hideLeftOut on: rows ${S.outRows.length}, other-parts group present ${S.outRows.some((r) => /Other parts|Left out/.test(r.o.name || ""))}, drawn parts ${names().filter((n) => n && n.startsWith("zpart")).length}`);
        S.settings.hideLeftOut = false; renderOutliner(); await wait();
        out.push(`hideLeftOut off: rows ${S.outRows.length}`); bindOf = origBind;
      } catch (e) { errs.push(e.stack || String(e)); }
      const pre = document.createElement("pre"); pre.id = "bigtest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 800);
  }, 200);
}
// test hook: ?undotest edits, undoes, redoes and checks the limit and what the server holds
if (new URLSearchParams(location.search).has("undotest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [], wait = (ms) => new Promise((r) => setTimeout(r, ms));
      const mass = () => item().body[0].mass, onServer = async () => (await api("state")).project.item.body[0].mass;
      try {
        const m0 = mass(); out.push(`start: mass ${m0}, history ${S.undo.past.length}/${S.undo.future.length}, limit ${undoLimit()}`);
        item().body[0].mass = m0 + 100; changed(); await wait(900);   // a pause: its own step
        item().body[0].mass = m0 + 200; changed(); await wait(1000);   // a pause: a new step
        out.push(`after two edits: mass ${mass()}, past ${S.undo.past.length}`);
        undoStep(-1); await wait(600); out.push(`undo: mass ${mass()} (want ${m0 + 100}), server has ${await onServer()}, future ${S.undo.future.length}`);
        undoStep(-1); await wait(600); out.push(`undo again: mass ${mass()} (want ${m0}), server has ${await onServer()}`);
        const none = undoStep(-1); out.push(`nothing left: returned ${none}`);
        undoStep(1); undoStep(1); await wait(600); out.push(`redo twice: mass ${mass()} (want ${m0 + 200}), server has ${await onServer()}`);
        // a new edit after an undo drops the redo branch
        undoStep(-1); item().body[0].mass = m0 + 7; changed(); await wait(1000); out.push(`edit after undo: future cleared ${S.undo.future.length === 0}`);
        // two quick edits are one step
        const p = S.undo.past.length; item().body[0].mass = m0 + 8; changed(); await wait(150); item().body[0].mass = m0 + 9; changed(); await wait(1000);
        out.push(`two quick edits: ${S.undo.past.length - p} step(s)`);
        // the limit
        S.settings.undoSteps = 3; undoTrim(); for (let i = 1; i <= 6; i++) { item().body[0].mass = m0 + 1000 + i; changed(); await wait(900); }
        out.push(`limit 3 after 6 edits: past ${S.undo.past.length}`);
        for (let i = 0; i < 5; i++) undoStep(-1);
        out.push(`five undos reach mass ${mass()} (want ${m0 + 1003}, three steps back)`);
        // the keyboard
        window.dispatchEvent(new KeyboardEvent("keydown", { key: "z", ctrlKey: true, bubbles: true, cancelable: true })); await wait(300);
        const kz = mass(); window.dispatchEvent(new KeyboardEvent("keydown", { key: "z", ctrlKey: true, shiftKey: true, bubbles: true, cancelable: true })); await wait(300);
        out.push(`Ctrl+Z then Ctrl+Shift+Z: ${kz} -> ${mass()}`);
        // typing in a field keeps the browser's own undo
        const inp = document.createElement("input"); document.body.append(inp); inp.focus(); const before = S.undo.past.length;
        inp.dispatchEvent(new KeyboardEvent("keydown", { key: "z", ctrlKey: true, bubbles: true, cancelable: true })); inp.remove();
        out.push(`Ctrl+Z in a text box left the history alone: ${S.undo.past.length === before}`);
        // switched off
        S.settings.undoSteps = 0; undoTrim(); item().body[0].mass = m0 + 55; changed(); await wait(300);
        out.push(`off: past ${S.undo.past.length}, undo returns ${undoStep(-1)}`);
        S.settings.undoSteps = 50; undoTrim(); item().body[0].mass = m0; changed(); await wait(300);
      } catch (e) { errs.push(e.stack || String(e)); }
      const pre = document.createElement("pre"); pre.id = "undotest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 800);
  }, 200);
}
// test hook: ?roadtest adds a road drive, a passenger seat, a winch, a deck and rings through the panels' buttons
if (new URLSearchParams(location.search).has("roadtest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [], wait = (ms = 150) => new Promise((r) => setTimeout(r, ms));
      const addBtn = (title) => { const h = [...document.querySelectorAll("#panel h3, .dockbody h3, h3")].find((x) => x.firstChild?.textContent === title); return h?.querySelector("button"); };
      try {
        delete item().wheel_drive; changed(); goTab("drive"); await wait();
        out.push(`engine power before: ${item().engine[0].power}`);
        addBtn("Road drive")?.click(); await wait();
        const rd = item().road_drive?.[0]; out.push(`road drive added: ${JSON.stringify(rd)}`);
        out.push(`engine power now: ${item().engine[0].power}, governor ${item().engine[0].governor}`);
        addBtn("Passenger seat")?.click(); await wait(); out.push(`passenger seat: ${JSON.stringify(item().passenger_seat)}`);
        goTab("drive"); await wait(); addBtn("Winch")?.click(); await wait(); out.push(`winch: ${JSON.stringify(item().winch)}`);
        goTab("extras"); await wait(); addBtn("Deck")?.click(); await wait(); out.push(`deck: ${JSON.stringify(item().deck)}`);
        addBtn("Tow rings")?.click(); await wait(); out.push(`rings: ${JSON.stringify(item().rings)}`);
        await pushProjectNow();
        out.push(`findings: ${S.findings.map((f) => f.where + ": " + f.msg).filter((m) => /road_drive|passenger|winch|deck|rings|power|engine/.test(m)).join(" | ") || "none about the new rows"}`);
      } catch (e) { errs.push(e.stack || String(e)); }
      const pre = document.createElement("pre"); pre.id = "roadtest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 800);
  }, 200);
}
// test hook: ?idtest types ids into the Mod Info id fields
if (new URLSearchParams(location.search).has("idtest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [], wait = (ms = 120) => new Promise((r) => setTimeout(r, ms));
      try {
        goTab("mod"); await wait();
        const wrap = [...document.querySelectorAll("#panel .row")].find((r) => r.querySelector("label")?.textContent === "mod id").querySelector(".idwrap");
        const inp = wrap.querySelector("input"), note = wrap.querySelector(".idnote");
        for (const v of ["abc12", "Test9", "my_mod_3", "9lives", "a-b", "x".repeat(33), "has space"]) {
          inp.value = v; inp.dispatchEvent(new Event("input")); const live = note.hidden ? "ok" : note.textContent;
          inp.dispatchEvent(new Event("change")); out.push(`${JSON.stringify(v.length > 20 ? v.slice(0, 8) + "…" : v)} -> stored ${JSON.stringify(S.project.mod.id.slice(0, 12))}; ${live}`);
        }
        inp.value = "mod7"; inp.dispatchEvent(new Event("change")); await pushProjectNow();
        out.push(`mod7: findings about the mod id: ${S.findings.filter((f) => f.where === "mod" && /mod id/.test(f.msg)).length}`);
      } catch (e) { errs.push(e.stack || String(e)); }
      const pre = document.createElement("pre"); pre.id = "idtest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 800);
  }, 200);
}
// test hook: ?listtest edits the model's inside / lit lists and a drive's axles as lists
if (new URLSearchParams(location.search).has("listtest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [], wait = (ms = 120) => new Promise((r) => setTimeout(r, ms));
      const rowOf = (name) => [...document.querySelectorAll(".row")].find((r) => r.querySelector("label")?.textContent === name);
      const ins = () => rowOf("inside").querySelectorAll(".srow input").length;
      try {
        goTab("mod"); await wait();
        const m = item().model; out.push(`start: inside ${JSON.stringify(m.inside)} (${ins()} boxes), lit ${JSON.stringify(m.lit)}`);
        const add = () => [...rowOf("inside").querySelectorAll(".srow button")].find((b) => b.textContent === "+ add");
        add().click(); await wait(); const boxes = rowOf("inside").querySelectorAll(".srow input"); const last = boxes[boxes.length - 1];
        last.value = "cab_test"; last.dispatchEvent(new Event("input")); out.push(`added one: ${JSON.stringify(item().model.inside)}`);
        const empty = ins(); add().click(); await wait(); out.push(`an empty new box is not stored: boxes ${empty} -> ${ins()}, stored ${item().model.inside.length}`);
        const first = [...rowOf("inside").querySelectorAll(".srow")][0]; const before = item().model.inside[0];
        [...first.querySelectorAll("button")].find((b) => b.textContent === "↓").click(); await wait();
        out.push(`moved the first down: ${before} is now at index ${item().model.inside.indexOf(before)}`);
        const n0 = item().model.inside.length; [...rowOf("inside").querySelectorAll(".srow")][0].querySelector("button.danger").click(); await wait();
        out.push(`removed one: ${n0} -> ${item().model.inside.length}`);
        // lit from nothing, through "+ add key"
        delete item().model.lit; renderPanel(true); await wait();
        const sel = [...document.querySelectorAll("#panel select, .dockbody select")].find((x) => [...x.options].some((o) => o.value === "lit"));
        sel.value = "lit"; sel.dispatchEvent(new Event("change")); await wait();
        out.push(`lit created empty: ${JSON.stringify(item().model.lit)}`);
        const ladd = [...rowOf("lit").querySelectorAll(".srow button")].find((b) => b.textContent === "+ add"); ladd.click(); await wait();
        const li = rowOf("lit").querySelector(".srow input"); li.value = "cab_dial"; li.dispatchEvent(new Event("input")); out.push(`lit: ${JSON.stringify(item().model.lit)}`);
        [...rowOf("lit").querySelectorAll(".srow")][0].querySelector("button.danger").click(); await wait();
        out.push(`removing the last lit entry leaves: ${JSON.stringify(item().model.lit)} (key dropped: ${item().model.lit === undefined})`);
        await pushProjectNow(); out.push(`findings about model: ${S.findings.filter((f) => f.where === "model").map((f) => f.msg).join(" | ") || "none"}`);
        goTab("drive"); await wait(); const ax = rowOf("axles"); out.push(`road drive axles as a list: ${ax ? [...ax.querySelectorAll(".srow input")].map((i) => i.value).join(", ") : "not found"}`);
      } catch (e) { errs.push(e.stack || String(e)); }
      const pre = document.createElement("pre"); pre.id = "listtest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 800);
  }, 200);
}
// test hook: ?winchtest checks the winch is drawn, selectable and movable
if (new URLSearchParams(location.search).has("winchtest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [], wait = (ms = 150) => new Promise((r) => setTimeout(r, ms));
      const mine = () => olPick.filter((m) => m.userData.table === "winch");
      try {
        out.push(`winch row in the file: ${JSON.stringify(item().winch)}; pickable overlays: ${mine().map((m) => m.userData.field).join(", ")}`);
        selectItem("winch", 0); await wait();
        out.push(`selected: osel ${JSON.stringify(S.osel)}, panel title "${$("#prop-title").textContent}", gizmo handles ${gizmo.children.length}`);
        const t0 = targetOf(S.selOverlay); out.push(`move target: field ${t0?.field} = ${JSON.stringify(t0?.obj[t0.field])}`);
        S.selOverlay = { table: "winch", index: 0, field: "remote_mount" }; buildOverlays(); await wait();
        const t1 = targetOf(S.selOverlay); out.push(`remote target: ${JSON.stringify(t1?.obj[t1.field])}, handles ${gizmo.children.length}`);
        const w = item().winch; delete item().winch; changed(); renderPanel(true); await wait(); out.push(`removed: pickable ${mine().length}`);
        goTab("drive"); await wait();
        const h = [...document.querySelectorAll("h3")].find((x) => x.firstChild?.textContent === "Winch"); h.querySelector("button").click(); await wait();
        out.push(`added again: ${JSON.stringify(item().winch)}; drawn ${mine().length} overlays; selected ${JSON.stringify(S.selOverlay)}`);
      } catch (e) { errs.push(e.stack || String(e)); }
      const pre = document.createElement("pre"); pre.id = "winchtest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 800);
  }, 200);
}

// ---------------------------------------------------------------- the script window's other tabs: tuning figures, and fields that hold JSON
// the names a script reads as tune.<name> (comments and strings left out); the same reading the checker does
function tuneReads(src) {
  const out = [];
  for (const line of src.split("\n")) {
    let q = "";
    for (let i = 0; i < line.length; i++) {
      const ch = line[i];
      if (q) { if (ch === "\\") i++; else if (ch === q) q = ""; continue; }
      if (ch === '"' || ch === "'") { q = ch; continue; }
      if (ch === "-" && line[i + 1] === "-") break;
      if (line.startsWith("tune.", i) && (i === 0 || !/[A-Za-z0-9_.:]/.test(line[i - 1]))) {
        const m = /^[A-Za-z_][A-Za-z0-9_]*/.exec(line.slice(i + 5)); if (m) { out.push(m[0]); i += 4 + m[0].length; }
      }
    }
  }
  return out;
}
const TUNE_NAME = /^[A-Za-z_][A-Za-z0-9_]{0,63}$/;
const tuneTable = () => (item().tune && typeof item().tune === "object" ? item().tune : null);
function addTuneFigures(names) { const t = (item().tune ||= {}); for (const n of names) if (!t[n]) t[n] = { value: 1, min: 0, max: 10 }; changed(false); }
// the three scripts' text, as the editor would show it (an edit kept in the project, else the file)
async function allScriptTexts() {
  const out = {};
  for (const [k] of SCRIPT_SLOTS) { const f = item().scripts?.[k]; if (f) { try { out[k] = (await loadScriptText(f)).text; } catch { out[k] = ""; } } }
  return out;
}
function renderTune(body, w) {
  const t = tuneTable() || {}, names = Object.keys(t);
  const bad = (n, e) => !TUNE_NAME.test(n) ? "A name is 1 to 64 of A-Z a-z 0-9 _, not starting with a digit" : !(e && [e.value, e.min, e.max].every((x) => typeof x === "number" && isFinite(x))) ? "value, min and max are all numbers" : e.min > e.max ? "min is over max" : e.value < e.min || e.value > e.max ? "value is outside min..max" : "";
  const tools = el("div", { class: "row stool" }, el("button", { class: "small", disabled: names.length >= 64, onclick: () => {
    let n = "figure", k = 1; while ((item().tune || {})[n]) n = "figure" + ++k;
    (item().tune ||= {})[n] = { value: 1, min: 0, max: 10 }; changed(false); w.render();
  } }, "+ New figure"), el("span", { class: "dim" }, `${names.length} of at most 64 · a script reads one as tune.<name>; min and max are what a tuning slider would span`));
  const head = el("div", { class: "trow thead" }, ...["Name", "Value", "Min", "Max", ""].map((h) => el("div", {}, h)));
  const tbl = el("div", { class: "ttable" }, head);
  names.forEach((n) => {
    const e = t[n]; const row = el("div", { class: "trow" }); const note = el("div", { class: "tnote" });
    const check = () => { const m = bad(nameIn.value, e); note.textContent = m; row.classList.toggle("bad", !!m); };
    const nameIn = el("input", { type: "text", value: n, spellcheck: false });
    nameIn.addEventListener("input", check);
    nameIn.addEventListener("change", () => {
      const nn = nameIn.value.trim(); if (nn === n) return;
      if (!TUNE_NAME.test(nn) || (t[nn] && nn !== n)) { toast(t[nn] ? `There is already a figure called ${nn}.` : "A name is 1 to 64 of A-Z a-z 0-9 _, not starting with a digit.", true); nameIn.value = n; check(); return; }
      const rebuilt = {}; for (const k of Object.keys(t)) rebuilt[k === n ? nn : k] = t[k]; item().tune = rebuilt; changed(false); w.render();
    });
    const num = (key) => { const i = el("input", { type: "number", step: "any", value: e[key] ?? "" }); i.addEventListener("input", () => { e[key] = i.value === "" ? undefined : Number(i.value); check(); changed(false); }); return i; };
    row.append(nameIn, num("value"), num("min"), num("max"), el("button", { class: "small danger", title: "Remove this figure", onclick: () => { delete item().tune[n]; if (!Object.keys(item().tune).length) delete item().tune; changed(false); w.render(); } }, "✕"));
    tbl.append(row, note); check();
  });
  const used = el("div", { class: "tused" }, el("div", { class: "dim" }, "Reading the scripts…"));
  body.append(tools, el("div", { class: "spad tunepad" }, names.length ? tbl : el("div", { class: "help" }, "No tuning figures yet. A figure is a number your scripts read (tune.hold_gain) that you can change here without touching the script."), used));
  allScriptTexts().then((texts) => {
    if (!used.isConnected) return; used.textContent = "";
    const readBy = {}; for (const [k, tx] of Object.entries(texts)) for (const n of tuneReads(tx)) (readBy[n] ||= new Set()).add(k);
    const cur = tuneTable() || {}, missing = Object.keys(readBy).filter((n) => !cur[n]), unused = Object.keys(cur).filter((n) => !readBy[n]);
    used.append(el("h3", {}, "What the scripts read"));
    if (!Object.keys(texts).length) used.append(el("div", { class: "help" }, "This item has no scripts yet."));
    for (const n of Object.keys(readBy)) used.append(el("div", { class: "tu" + (cur[n] ? "" : " bad") }, el("code", {}, "tune." + n), el("span", { class: "dim" }, " read by " + [...readBy[n]].join(", ")), cur[n] ? null : el("span", { class: "tbad" }, " · not declared: the game stops the script at that read")));
    if (missing.length) used.append(el("div", { class: "row" }, el("button", { class: "small primary", onclick: () => { addTuneFigures(missing); w.render(); } }, `Add the ${missing.length} missing figure${missing.length > 1 ? "s" : ""}`)));
    if (unused.length) used.append(el("div", { class: "help" }, "Declared but no script reads them: " + unused.join(", ")));
  });
}

// ---- JSON colouring (keys, strings, numbers, true/false/null)
function jsonHighlight(src) {
  const n = src.length; let out = "", i = 0;
  const esc = (t) => t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  const put = (cls, t) => { out += cls ? `<span class="t-${cls}">${esc(t)}</span>` : esc(t); };
  const NUM = /-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?/y, WORD = /[A-Za-z_][A-Za-z0-9_]*/y;
  while (i < n) {
    const ch = src[i];
    if (ch === '"') {
      let j = i + 1; while (j < n && src[j] !== '"' && src[j] !== "\n") { if (src[j] === "\\") j++; j++; }
      j = Math.min(n, j + (src[j] === '"' ? 1 : 0)); let k = j; while (k < n && /[ \t]/.test(src[k])) k++;
      put(src[k] === ":" ? "key" : "s", src.slice(i, j)); i = j; continue;
    }
    if (ch === "-" || /[0-9]/.test(ch)) { NUM.lastIndex = i; const m = NUM.exec(src); if (m) { put("n", m[0]); i += m[0].length; continue; } }
    if (/[A-Za-z_]/.test(ch)) { WORD.lastIndex = i; const w = WORD.exec(src)[0]; put(w === "true" || w === "false" || w === "null" ? "k2" : "bad", w); i += w.length; continue; }
    put(/[{}\[\],:]/.test(ch) ? "p" : "", ch); i++;
  }
  return out;
}
// JSON laid out for reading: short lists and tables of plain values stay on one line
function prettyJson(v, ind = "") {
  const flat = (x) => Array.isArray(x) ? "[" + x.map(flat).join(", ") + "]" : x && typeof x === "object" ? "{" + Object.entries(x).map(([k, y]) => JSON.stringify(k) + ": " + flat(y)).join(", ") + "}" : JSON.stringify(x);
  const simple = (x) => !x || typeof x !== "object" || (Array.isArray(x) ? x.every((y) => !y || typeof y !== "object") : Object.values(x).every((y) => !y || typeof y !== "object" || (Array.isArray(y) && y.every((z) => !z || typeof z !== "object"))));
  const f = flat(v); if (f.length <= 76 && simple(v)) return f;
  const pad = ind + "  ";
  if (Array.isArray(v)) return v.length ? "[\n" + v.map((x) => pad + prettyJson(x, pad)).join(",\n") + "\n" + ind + "]" : "[]";
  if (v && typeof v === "object") { const e = Object.entries(v); return e.length ? "{\n" + e.map(([k, x]) => pad + JSON.stringify(k) + ": " + prettyJson(x, pad)).join(",\n") + "\n" + ind + "}" : "{}"; }
  return JSON.stringify(v);
}
// where JSON.parse stopped, as "line 3, column 5"
function jsonErrorAt(text, e) {
  const m = /position (\d+)/.exec(e.message), lc = /line (\d+) column (\d+)/.exec(e.message);
  if (lc) return `line ${lc[1]}, column ${lc[2]}`;
  if (m) { const p = Number(m[1]), before = text.slice(0, p); return `line ${before.split("\n").length}, column ${p - before.lastIndexOf("\n")}`; }
  return "";
}
// every field that holds JSON (a table or list the form shows as one line of text), as editable targets
function dataTargets() {
  const it = item(), out = [];
  for (const [tn, spec] of Object.entries(S.schema.tables)) {
    const v = it[tn]; if (v === undefined || v === null) continue;
    const rows = Array.isArray(v) ? v : [v];
    if (spec.free) { out.push({ id: tn, label: `${tn} · the whole table`, obj: it, key: tn, help: spec.help, table: tn, index: 0 }); continue; }
    rows.forEach((row, ri) => {
      for (const f of spec.fields || []) if (f.type === "any" && row && row[f.key] !== undefined) out.push({ id: `${tn}|${ri}|${f.key}`, label: `${tn}${Array.isArray(v) ? `[${ri + 1}]` : ""}${row.name ? " " + row.name : ""} · ${f.key}`, obj: row, key: f.key, help: f.help, table: tn, index: ri });
    });
  }
  return out;
}
function dataAbsent() { // any-fields a present row could still take
  const it = item(), out = [];
  for (const [tn, spec] of Object.entries(S.schema.tables)) {
    const v = it[tn]; if (v === undefined || v === null || spec.free) continue;
    (Array.isArray(v) ? v : [v]).forEach((row, ri) => { for (const f of spec.fields || []) if (f.type === "any" && row && row[f.key] === undefined) out.push({ id: `${tn}|${ri}|${f.key}`, label: `${tn}${Array.isArray(v) ? `[${ri + 1}]` : ""}${row.name ? " " + row.name : ""} · ${f.key}`, obj: row, key: f.key, help: f.help, table: tn, index: ri, f }); });
  }
  return out;
}
// a few words for what a JSON field holds
function jsonSummary(v) {
  if (v === undefined || v === null) return "not set";
  if (Array.isArray(v)) return v.length ? `list of ${v.length}` + (v.every((x) => typeof x === "number") ? ": " + v.slice(0, 6).join(", ") + (v.length > 6 ? " …" : "") : "") : "empty list";
  if (typeof v === "object") { const k = Object.keys(v); return k.length ? `${k.length} key${k.length > 1 ? "s" : ""}: ${k.slice(0, 5).join(", ")}${k.length > 5 ? " …" : ""}` : "empty"; }
  return String(v);
}
function openDataField(obj, key) {
  const w = openScripts("data"); const t = dataTargets().find((x) => x.obj === obj && x.key === key); if (t) w.dataId = t.id; w.render(); return w;
}
function renderData(body, w) {
  const targets = dataTargets();
  if (!targets.length) { body.append(el("div", { class: "spad" }, el("div", { class: "help" }, "No field of this item holds JSON yet. Fields such as an engine's governor, a seat's spring, a driver's hands or a drive's gears are written as JSON; add one below and edit it here with line numbers and colouring."), absentPicker(w))); return; }
  if (!targets.some((t) => t.id === w.dataId)) w.dataId = targets[0].id;
  const tg = targets.find((t) => t.id === w.dataId);
  const pick = el("select", { style: "max-width:340px" }, ...targets.map((t) => el("option", { value: t.id, selected: t.id === w.dataId }, t.label)));
  pick.addEventListener("change", () => { w.dataId = pick.value; w.render(); });
  const status = el("span", { class: "sst" }), hint = el("span", { class: "sh" });
  const gut = el("pre", { class: "gut" }, "1"), hl = el("pre", { class: "hl", "aria-hidden": "true" }), ta = el("textarea", { class: "code", spellcheck: false, wrap: "off" });
  const tools = el("div", { class: "row stool" }, pick, el("span", { class: "sp" }), status,
    el("button", { class: "small", title: "Lay the text out neatly", onclick: () => { try { ta.value = prettyJson(JSON.parse(ta.value)); update(); } catch { toast("Fix the JSON first: " + hint.textContent, true); } } }, "Format"),
    el("button", { class: "small danger", title: "Remove this key from the item", onclick: () => { delete tg.obj[tg.key]; changed(); w.dataId = null; w.render(); renderPanel(true); } }, "Remove key"));
  body.append(tools, el("div", { class: "ed" }, gut, el("div", { class: "edw" }, hl, ta)), el("div", { class: "sbar" }, hint), absentRow(w));
  let timer = 0, bytes = 0;
  const update = () => {
    const v = ta.value, n = v.split("\n").length;
    gut.textContent = Array.from({ length: n }, (_, i) => i + 1).join("\n");
    hl.innerHTML = jsonHighlight(v) + "\n"; hl.scrollTop = ta.scrollTop; hl.scrollLeft = ta.scrollLeft;
    bytes = new Blob([v]).size;
    let ok = true, parsed; try { parsed = JSON.parse(v); } catch (e) { ok = false; hint.textContent = `Not valid JSON yet (${jsonErrorAt(v, e) || e.message.replace(/ in JSON.*/, "")}): the item keeps its last good value.`; }
    hint.classList.toggle("bad", !ok); status.classList.toggle("bad", !ok); status.textContent = ok ? `valid · applied · ${bytes} bytes` : "not applied";
    if (ok) {
      const found = (S.findings || []).filter((f) => f.where.startsWith(S.schema.tables[tg.table]?.free ? tg.table : `${tg.table}[${tg.index + 1}]`) && (S.schema.tables[tg.table]?.free || f.msg.includes(tg.key)));
      hint.textContent = found.length ? found[0].level.toUpperCase() + ": " + found[0].msg : (tg.help || "A valid value. The checker's verdict appears here after a moment.");
      hint.classList.toggle("bad", found.some((f) => f.level === "error"));
    }
    return ok ? { parsed } : null;
  };
  ta.addEventListener("input", () => { const r = update(); if (!r) return; clearTimeout(timer); timer = setTimeout(async () => { tg.obj[tg.key] = r.parsed; changed(); renderPanel(true); try { await pushProjectNow(); } catch { /* shown by the next push */ } update(); }, 300); });
  ta.addEventListener("keyup", () => { const p = ta.selectionStart, before = ta.value.slice(0, p); status.dataset.pos = `Ln ${before.split("\n").length}, Col ${p - before.lastIndexOf("\n")}`; });
  ta.addEventListener("scroll", () => { gut.scrollTop = ta.scrollTop; hl.scrollTop = ta.scrollTop; hl.scrollLeft = ta.scrollLeft; });
  ta.addEventListener("keydown", (e) => { if (e.key === "Tab" && !e.ctrlKey && !e.altKey) { e.preventDefault(); ta.setRangeText("  ", ta.selectionStart, ta.selectionEnd, "end"); ta.dispatchEvent(new Event("input")); } });
  ta.value = prettyJson(tg.obj[tg.key]); update();
}
function absentRow(w) { const p = absentPicker(w); return p ? el("div", { class: "row stool", style: "border-top:1px solid var(--line);border-bottom:0" }, p) : null; }
function absentPicker(w) {
  const absent = dataAbsent(); if (!absent.length) return null;
  const sel = el("select", { style: "max-width:380px" }, el("option", { value: "" }, "+ add a JSON field…"), ...absent.map((a) => el("option", { value: a.id }, a.label)));
  sel.addEventListener("change", () => { const a = absent.find((x) => x.id === sel.value); if (!a) return; a.obj[a.key] = /\[/.test(a.help || "") && !/^\{/.test(a.help || "") ? [] : {}; changed(); w.dataId = a.id; w.render(); renderPanel(true); });
  return sel;
}
// test hook: ?scripttest drives the script window's Tune and Data tabs
if (new URLSearchParams(location.search).has("scripttest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [], wait = (ms = 150) => new Promise((r) => setTimeout(r, ms));
      try {
        const w = openScripts("tune"); await wait(400); const body = w.body;
        const rows = () => [...body.querySelectorAll(".ttable .trow:not(.thead)")];
        out.push(`tune tab: ${rows().length} rows for ${Object.keys(item().tune || {}).length} figures; tab label "${[...body.querySelectorAll(".stabs .dt")].map((b) => b.textContent).join(" | ")}"`);
        const add = [...body.querySelectorAll("button")].find((b) => b.textContent === "+ New figure"); add.click(); await wait();
        out.push(`new figure: ${JSON.stringify(item().tune.figure)}; rows ${rows().length}`);
        const r = rows().find((x) => x.querySelector("input").value === "figure"), inputs = r.querySelectorAll("input");
        inputs[1].value = "99"; inputs[1].dispatchEvent(new Event("input")); out.push(`value 99 over max 10: row flagged ${r.classList.contains("bad")}, note "${r.nextSibling.textContent}"`);
        inputs[0].value = "hold_gain_x"; inputs[0].dispatchEvent(new Event("change")); await wait();
        out.push(`renamed: ${Object.keys(item().tune).includes("hold_gain_x")} (old gone ${!item().tune.figure}), order kept last: ${Object.keys(item().tune).pop()}`);
        // a script that reads a figure nobody declared
        const cabFile = item().scripts.cab; const cur = (await loadScriptText(cabFile)).text; (S.project.scriptsText ||= {})[cabFile] = cur + "\nlocal zz = tune.zz_missing * tune.hold_gain_x\n";
        w.render(); await wait(500);
        out.push(`used list: ${[...body.querySelectorAll(".tused .tu")].map((x) => x.textContent.replace(/\s+/g, " ").slice(0, 70)).slice(-3).join(" || ")}`);
        const fix = [...body.querySelectorAll("button")].find((b) => /^Add the \d+ missing/.test(b.textContent)); out.push(`add-missing button: ${fix?.textContent}`); fix?.click(); await wait(400);
        out.push(`declared now: ${JSON.stringify(item().tune.zz_missing)}`);
        delete item().tune.zz_missing; changed(false);
        // colouring in the cab tab
        w.slot = "cab"; w.render(); await wait(500);
        const hl = body.querySelector("pre.hl").innerHTML; out.push(`cab colouring: unknown figure marked ${/t-tx">zz_missing/.test(hl)}, known figure coloured ${/t-tn">hold_gain_x/.test(hl)}`);
        const fixBtn = body.querySelector(".sbar button:not([hidden])"); out.push(`editor offers: ${fixBtn?.textContent}`); fixBtn?.click(); await wait(300);
        out.push(`after the editor's button: ${!!item().tune.zz_missing}`);
        delete item().tune.zz_missing; delete item().tune.hold_gain_x; S.project.scriptsText[cabFile] = cur; changed(false);
        // data tab
        w.slot = "data"; w.render(); await wait(300);
        const opts = [...body.querySelectorAll(".stool select option")].filter((o) => o.value).map((o) => o.textContent); out.push(`data targets: ${opts.length}: ${opts.slice(0, 5).join(" ; ")}`);
        const ta = body.querySelector("textarea.code"), st = () => body.querySelector(".stool .sst").textContent;
        out.push(`editor shows (${st()}): ${ta.value.slice(0, 60).replace(/\n/g, "⏎")}`);
        const tgt = dataTargets().find((x) => x.id === w.dataId), before = JSON.stringify(tgt.obj[tgt.key]);
        ta.value = ta.value.slice(0, -1); ta.dispatchEvent(new Event("input")); await wait(500);
        out.push(`broken JSON: status "${st()}", item unchanged ${JSON.stringify(tgt.obj[tgt.key]) === before}, hint "${body.querySelector(".sbar .sh").textContent.slice(0, 70)}"`);
        ta.value = prettyJson(tgt.obj[tgt.key]); ta.dispatchEvent(new Event("input")); await wait(900);
        out.push(`valid again: status "${st()}"`);
        const hlh = body.querySelector("pre.hl").innerHTML; out.push(`json colouring: keys ${/t-key/.test(hlh)}, strings ${/t-s"/.test(hlh)}, numbers ${/t-n"/.test(hlh)}`);
        const val = JSON.parse(ta.value); const k0 = Array.isArray(val) ? null : Object.keys(val)[0];
        if (k0) { const nv = { ...val, [k0]: val[k0] }; ta.value = JSON.stringify(nv); ta.dispatchEvent(new Event("input")); await wait(700); out.push(`edited and applied: ${JSON.stringify(tgt.obj[tgt.key]).slice(0, 60)}`); }
        // the arrow on a field's own box
        w.close(); goTab("drive"); await wait(300);
        const arrow = [...document.querySelectorAll("button")].find((b) => b.textContent === "Edit…"); out.push(`a JSON field has an Edit… button: ${!!arrow}; raw JSON boxes left in the panels: ${[...document.querySelectorAll("input[placeholder=JSON]")].length}`);
        arrow?.click(); await wait(500); const w2 = S.floats.scripts; out.push(`it opened the Data tab on ${w2?.dataId}`);
      } catch (e) { errs.push(e.stack || String(e)); }
      const pre = document.createElement("pre"); pre.id = "scripttest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 800);
  }, 200);
}
// test hook: ?audiotest&file=<path> plays a (silent) sound through the program's own player, polls it and stops it
if (new URLSearchParams(location.search).has("audiotest")) setTimeout(async () => {
  const out = [], errs = [], wait = (ms) => new Promise((r) => setTimeout(r, ms));
  try {
    const path = new URLSearchParams(location.search).get("file");
    out.push("before: " + JSON.stringify(await api("audio/status", {})));
    const r = await api("audio/play", { path }); out.push("play: " + JSON.stringify(r));
    out.push("while playing: " + JSON.stringify(await api("audio/status", {})));
    await api("audio/stop", {}); out.push("after stop: " + JSON.stringify(await api("audio/status", {})));
    const r2 = await api("audio/play", { path }); out.push("again: " + (r2.ok ? "started with " + r2.player : r2.error)); await wait(2600);
    out.push("after it ends by itself: " + JSON.stringify(await api("audio/status", {})));
    const bad = await api("audio/play", { path: "/nonexistent.wav" }).catch((e) => ({ thrown: e.message })); out.push("missing file: " + JSON.stringify(bad));
  } catch (e) { errs.push(e.stack || String(e)); }
  const pre = document.createElement("pre"); pre.id = "audiotest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
}, 1500);
// test hook: ?snaptest drags a box through the real drag code (the mouse ray is stubbed) with snapping on, off and flipped by Alt
if (new URLSearchParams(location.search).has("snaptest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [], wait = (ms = 100) => new Promise((r) => setTimeout(r, ms));
      const origAP = axisParam, origRay = setRay;
      try {
        const shapes = item().body.flatMap((b) => b.shape.map((sh, i) => ({ sh, b, i }))).filter((x) => Array.isArray(x.sh.box) && !x.sh.rot_deg);
        const a = 2, pick = shapes.find((x) => snapCandidates(a, x.sh).some((c) => c.v > shapeAabb(x.sh).max[a] + 0.06)) || shapes[0];
        shapes.unshift(shapes.splice(shapes.indexOf(pick), 1)[0]);
        const A = shapes[0].sh, bb0 = shapeAabb(A), cands = snapCandidates(a, A);
        const target = cands.filter((c) => c.v > bb0.max[a] + 0.06).sort((p, q) => p.v - q.v)[0];
        out.push(`box A (${shapes[0].b.name} #${shapes[0].i + 1}) spans z ${bb0.min[a].toFixed(3)}..${bb0.max[a].toFixed(3)}; target plane ${target.v.toFixed(3)} = ${target.label}; threshold ${snapThreshold().toFixed(3)}`);
        const planesOf = (sh) => { const b = shapeAabb(sh); return [b.min[a], (b.min[a] + b.max[a]) / 2, b.max[a]]; };
        const onACandidate = (sh) => planesOf(sh).some((p) => cands.some((c) => Math.abs(c.v - p) < 0.0011));
        const drag = (kind, delta, ev) => {
          setRay = () => {}; axisParam = () => delta;
          const t0 = { obj: A, field: "at" }, at0 = [...A.at], box0 = [...A.box];
          const dir = new THREE.Vector3(0, 0, 1);
          gdrag = kind === "move" ? { kind, axis: a, dir, start: new THREE.Vector3(...A.at), t0: 0, t: t0 } : { kind, axis: a, sign: 1, dir, start: new THREE.Vector3(...A.at).addScaledVector(dir, A.box[a]), at0: new THREE.Vector3(...at0), half0: box0[a], t0: 0, t: t0 };
          moveGizmoDrag(ev); const res = { at: [...A.at], box: [...A.box], guide: S.snapGuide }; gdrag = null; S.snapGuide = null; A.at = at0; A.box = box0;
          return res;
        };
        const want = target.v - bb0.max[a], near = want + 0.03;
        S.snapShapes = true; let r = drag("move", near, {}); out.push(`move, snap on: z ${r.at[2]} (grid would give ${(A.at[2] + near).toFixed(3)}), flush on a plane ${onACandidate({ ...A, at: r.at })}, guide ${JSON.stringify(r.guide)}`);
        S.snapShapes = false; r = drag("move", near, {}); out.push(`move, snap off: z ${r.at[2]}, guide ${r.guide}`);
        r = drag("move", near, { altKey: true }); out.push(`move, snap off + Alt: flush ${onACandidate({ ...A, at: r.at })}, guide ${!!r.guide}`);
        S.snapShapes = true; r = drag("move", near, { altKey: true }); out.push(`move, snap on + Alt: guide ${r.guide}`);
        r = drag("move", 5, {}); out.push(`move far from anything: guide ${r.guide}`);
        // sizing the high face toward the target plane
        r = drag("size", (target.v - (A.at[a] + A.box[a])) + 0.03, {}); const face = r.at[a] + r.box[a]; out.push(`size, snap on: face at ${face.toFixed(3)} (target ${target.v.toFixed(3)}), opposite face kept ${(r.at[a] - r.box[a]).toFixed(3)} = ${(A.at[a] - A.box[a]).toFixed(3)}, guide ${JSON.stringify(r.guide)}`);
        S.snapShapes = false; r = drag("size", (target.v - (A.at[a] + A.box[a])) + 0.03, {}); out.push(`size, snap off: face ${(r.at[a] + r.box[a]).toFixed(3)}`);
        // the viewport bar's switch
        const sw = [...document.querySelectorAll("#viewbar label, label")].find((l) => l.textContent.trim() === "snap"); out.push(`viewport switch present: ${!!sw}`);
      } catch (e) { errs.push(e.stack || String(e)); } finally { axisParam = origAP; setRay = origRay; S.snapShapes = true; gdrag = null; }
      const pre = document.createElement("pre"); pre.id = "snaptest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 800);
  }, 200);
}
// test hook: ?voicetest reads what the Drive voice card shows
if (new URLSearchParams(location.search).has("voicetest")) setTimeout(async () => {
  const out = [], errs = [];
  try {
    goTab("audio"); await new Promise((r) => setTimeout(r, 400));
    const h = [...document.querySelectorAll("h3")].find((x) => /^drive voice/i.test(x.firstChild?.textContent || "")); const sec = h.parentElement;
    const rows = [...sec.querySelectorAll(".card .row")].map((r) => { const l = r.querySelector("label")?.textContent, i = r.querySelector("input,select"); return l ? `${l} = ${i ? i.value : ""}` : null; }).filter(Boolean);
    out.push(`Drive voice card rows (${rows.length}): ${rows.join(" | ")}`);
    const add = [...sec.querySelectorAll("select option")].length; out.push(`"+ add key" offers ${add - 1} more keys`);
  } catch (e) { errs.push(e.stack || String(e)); }
  const pre = document.createElement("pre"); pre.id = "voicetest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
}, 2500);
// test hook: ?failtest opens things that cannot be opened, and checks the failure dialog appears and stays
if (new URLSearchParams(location.search).has("failtest")) setTimeout(async () => {
  const out = [], errs = [], wait = (ms) => new Promise((r) => setTimeout(r, ms));
  try {
    const box = () => document.querySelector("#modal:not([hidden]) .box");
    await openPath("/nonexistent/folder/thing.blend"); await wait(300);
    out.push(`dialog: "${box()?.querySelector("h2")?.textContent}" | ${box()?.querySelector(".faildlg")?.textContent.replace(/\s+/g, " ").slice(0, 150)}`);
    out.push(`buttons: ${[...box().querySelectorAll(".ft button")].map((b) => b.textContent).join(" | ")}`);
    await wait(9000); out.push(`still there after 9 s: ${!!box()} (toasts showing: ${document.querySelectorAll(".toast").length})`);
    box().querySelector(".ft button.primary").click(); out.push(`after Close: ${!box()}`);
    await openPath("/etc/hostname"); await wait(300); out.push(`a file that is not a model: "${box()?.querySelector(".failhead")?.textContent}"`); box()?.querySelector(".ft button.primary").click();
  } catch (e) { errs.push(e.stack || String(e)); }
  const pre = document.createElement("pre"); pre.id = "failtest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
}, 1500);
// test hook: ?branchtest switches the truck between game builds and checks what is offered, refused and kept
if (new URLSearchParams(location.search).has("branchtest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [], wait = (ms = 200) => new Promise((r) => setTimeout(r, ms));
      const errCount = () => S.findings.filter((f) => f.level === "error").length;
      const addBtn = (title) => { const h = [...document.querySelectorAll("h3")].find((x) => x.firstChild?.textContent === title); return h?.querySelector("button"); };
      try {
        out.push(`start: built for ${branchOf()}, ${errCount()} errors`);
        goTab("mod"); await wait(); const sel = [...document.querySelectorAll("#panel select")].find((x) => [...x.options].some((o) => o.value === "stable"));
        out.push(`Mod Info has the Game build choice: ${!!sel}, options ${sel ? [...sel.options].map((o) => o.value).join("/") : ""}`);
        await chooseBranch("stable"); await wait(400);
        out.push(`stable: ${errCount()} errors, e.g. "${S.findings.find((f) => /not in the stable/.test(f.msg))?.msg.slice(0, 70)}"; project.branch ${S.project.branch}; all items follow: ${S.items.length}`);
        out.push(`tab label: "${$("#vt-name").textContent}"`);
        goTab("drive"); await wait(); out.push(`Road drive "+ Add" disabled: ${addBtn("Road drive")?.disabled}; Passenger seat: ${addBtn("Passenger seat")?.disabled}; Winch: ${addBtn("Winch")?.disabled}`);
        out.push(`key_fob at its stable limit: ${(() => { goTab("extras"); return ""; })()}`); await wait();
        const fob = addBtn("Hanging in the cab"); out.push(`  fob "+ Add" disabled with ${item().key_fob.length} rows (stable allows 1): ${fob?.disabled}`);
        const menuItems = (() => { graphAddMenu(300, 300); const l = [...document.querySelectorAll(".menu-pop .mi")].map((b) => b.textContent.trim()); document.body.click(); return l; })();
        out.push(`graph add menu offers road drive: ${menuItems.some((x) => /road drive/i.test(x))}, wheel drive: ${menuItems.some((x) => /wheel drive/i.test(x))}`);
        const seatRest = (() => { const s2 = JSON.parse(JSON.stringify(item().seat[0])); return s2; })(); delete item().seat[0].chase_set; renderPanel(true); await wait();
        goTab("drive"); await wait(); const offers = [...document.querySelectorAll("select option")].map((o) => o.value); out.push(`seat "+ add key" offers chase_set on stable: ${offers.includes("chase_set")}, chase_focus: ${offers.includes("chase_focus")}`);
        item().seat[0].chase_set = seatRest.chase_set; changed(false);
        // saved and reopened
        const f = "/tmp/dt-branch-test.dtproj"; await pushProjectNow(); await api("save", { path: f }); await openPath(f); await wait(400);
        out.push(`saved and reopened: built for ${branchOf()}`);
        await chooseBranch("staging2"); await wait(400);
        out.push(`back to staging2: ${errCount()} errors; Road drive "+ Add" disabled: ${(goTab("drive"), await wait(), addBtn("Road drive")?.disabled)}`);
      } catch (e) { errs.push(e.stack || String(e)); }
      const pre = document.createElement("pre"); pre.id = "branchtest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 800);
  }, 200);
}
// test hook: ?nvtest opens the New vehicle dialog
if (new URLSearchParams(location.search).has("nvtest")) setTimeout(() => newVehicleDialog(), 900);
// test hook: ?convtest opens the conversion report of the mod this server was started with
if (new URLSearchParams(location.search).has("convtest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [];
      try {
        const cv = S.project.conversion; out.push(`conversion in the project: ${!!cv}; counts ${JSON.stringify(cv?.counts)}`);
        conversionDialog(cv); await new Promise((r) => setTimeout(r, 300));
        const box = document.querySelector("#modal:not([hidden]) .box");
        out.push(`dialog "${box?.querySelector("h2")?.textContent}"; sections: ${[...box.querySelectorAll(".csec")].map((d) => d.className.replace("csec ", "") + (d.open ? "(open)" : "(closed)") + ":" + d.querySelectorAll(".crow2").length).join(" ")}`);
        out.push(`chips: ${[...box.querySelectorAll(".cchip")].map((x) => x.textContent).join(" | ")}`);
        out.push(`checker verdict shown: ${box.querySelector(".note")?.textContent.slice(0, 80)}`);
        out.push(`copy text starts: ${conversionText(cv).split("\n").slice(0, 3).join(" ⏎ ").slice(0, 160)}`);
      } catch (e) { errs.push(e.stack || String(e)); }
      const pre = document.createElement("pre"); pre.id = "convtest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 800);
  }, 200);
}
// test hook: ?importtest opens the Open a built mod flow: the game-build question, then the file picker
if (new URLSearchParams(location.search).has("importtest")) setTimeout(async () => {
  const out = [], errs = [], wait = (ms) => new Promise((r) => setTimeout(r, ms)), box = () => document.querySelector("#modal:not([hidden]) .box");
  try {
    openKind("mod"); await wait(200);
    out.push(`first dialog: "${box()?.querySelector("h2")?.textContent}"; choices: ${[...box().querySelectorAll(".nvb b")].map((b) => b.textContent).join(" / ")}; buttons: ${[...box().querySelectorAll(".ft button")].map((b) => b.textContent).join(" | ")}`);
    [...box().querySelectorAll(".nvb input")].find((r) => r.value === "stable").click(); out.push(`chose stable; remembered: ${localStorage.getItem("dt-new-branch")}`);
    [...box().querySelectorAll(".ft button")].find((b) => /Choose the mod/.test(b.textContent)).click(); await wait(500);
    out.push(`then: "${box()?.querySelector("h2")?.textContent}"`); localStorage.setItem("dt-new-branch", "staging2");
    box()?.querySelector(".ft button")?.click();
    out.push(`"New vehicle" still asks too: ${(newVehicleDialog(), await wait(150), box()?.querySelector("h2")?.textContent)}`);
  } catch (e) { errs.push(e.stack || String(e)); }
  const pre = document.createElement("pre"); pre.id = "importtest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
}, 1200);
// test hook: ?susptest counts what the suspension view draws, off and on
if (new URLSearchParams(location.search).has("susptest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [];
      try {
        const n = () => { let k = 0; overlayGroup.traverse((o) => { if (o.renderOrder >= 7 && o.renderOrder <= 8) k++; }); return k; };
        S.showSuspension = false; buildOverlays(); const off = n(); S.showSuspension = true; buildOverlays(); const on = n();
        const it = item(); out.push(`axles ${(it.axle || []).length} (${(it.axle || []).map((a) => a.mount || "strut").join(",")}), bogies ${(it.bogie || []).length}`);
        out.push(`suspension objects drawn: off ${off}, on ${on}`);
        out.push(`legend: ${$("#suspleg").textContent.replace(/\n/g, " | ")}`);
        const f = suspensionFacts(); out.push(`facts: travel ${f.smin}..${f.smax}, R ${f.R}, rim ${f.rim}`);
        S.showSuspension = false; S.selOverlay = { table: "axle", index: 0, field: "z" }; buildOverlays(); out.push(`one axle selected, switch off: ${n()} objects`);
        S.selOverlay = null; S.showSuspension = false; buildOverlays();
      } catch (e) { errs.push(e.stack || String(e)); }
      const pre = document.createElement("pre"); pre.id = "susptest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 800);
  }, 200);
}

// ---------------------------------------------------------------- driver rigging: where the seated figure's hands and feet go
// A hand or foot goes to a mark: an empty node of the model named <part>_<mark> (cab_wheel_grip_l). This window sets the [[driver]] row, checks every
// mark against the model, shows where each one is in the viewport, and can find the usual ones by their names.
const DRIVER_CLIPS = ["Drive_Dozer", "Drive_Hauler", "Drive_Truck"];
const DRIVER_BONES = ["LeftArm", "LeftForeArm", "LeftHand", "LeftHandThumb1", "LeftHandThumb2", "LeftHandThumb3", "RightArm", "RightForeArm", "RightHand", "RightHandThumb1", "RightHandThumb2", "RightHandThumb3"];
const DRIVER_COLORS = { lh: 0x4da3ff, rh: 0x4dffe0, lf: 0x7be06f, rf: 0xd8e65a, cross: 0xff9a3c, shift: 0xc678dd };
S.showDriverMarks = true;
const marksOfPart = (p) => partNames().filter((n) => n.startsWith(p + "_") && n.length > p.length + 1).map((n) => n.slice(p.length + 1));
const driverRow = () => (item().driver || [])[0];
// A model part's frame in the item's frame: where its origin stands once [model] axes and offset are applied, and how its axes are turned. A part with geometry is read from the scene
// (already put through axes and offset); a part with none (an empty node) from the project's part list, put through them here.
function partFrame(name) {
  const o = S.scene?.objects.find((x) => x.name === name), T = modelXform();
  const lin = (v) => (T ? [0, 1, 2].map((c) => v[0] * T.ax[0][c] + v[1] * T.ax[1][c] + v[2] * T.ax[2][c]) : [...v]);
  if (o?.origin) return { org: [...o.origin], R: Array.isArray(o.rot) && o.rot.length === 9 ? o.rot : null, lin };
  const po = (S.project?.parts || []).find((x) => x.name === name)?.origin; if (!po) return null;
  return { org: lin(po).map((v, c) => v + (T ? T.off[c] : 0)), R: null, lin };
}
const partVec = (f, v) => { const R = f.R; return R ? [R[0] * v[0] + R[1] * v[1] + R[2] * v[2], R[3] * v[0] + R[4] * v[1] + R[5] * v[2], R[6] * v[0] + R[7] * v[1] + R[8] * v[2]] : f.lin(v); };
const partLocal = (f, w) => { // the inverse: an item-frame vector back into the part's own frame (the axes are a rotation, so the inverse is the transpose)
  const R = f.R || (() => { const a = f.lin([1, 0, 0]), b = f.lin([0, 1, 0]), c = f.lin([0, 0, 1]); return [a[0], b[0], c[0], a[1], b[1], c[1], a[2], b[2], c[2]]; })();
  return [R[0] * w[0] + R[3] * w[1] + R[6] * w[2], R[1] * w[0] + R[4] * w[1] + R[7] * w[2], R[2] * w[0] + R[5] * w[1] + R[8] * w[2]];
};
const partOrigin = (name) => partFrame(name)?.org;
// every place the figure is sent, with whether the model has it
function driverTargets(d) {
  const out = [], add = (who, color, part, mark) => { if (!part) return; const name = mark ? `${part}_${mark}` : part; out.push({ who, color, part, mark, name, ok: !partNames().length || partNames().includes(name), partOk: !partNames().length || partNames().includes(part) }); };
  (d.hands || []).forEach((h, i) => { add(i ? "right hand" : "left hand", i ? "rh" : "lh", h.part, h.mark); if (h.shift) add("shift lever", "shift", h.shift.part, "grip"); });
  (d.feet || []).forEach((f, i) => { add(i ? "right foot" : "left foot", i ? "rf" : "lf", f.part, f.mark); if (f.cross) add((i ? "right" : "left") + " foot, crossing to", "cross", f.cross.part, f.cross.mark); });
  return out;
}
// ---- rigging preview: lamps (with the way they shine), exhaust mouths, wipers, the seat, the key fob, a bracket's shaft and an attachment's ears, each labelled where it stands
function labelSprite(text, pos, color) {
  const c = document.createElement("canvas"), x = c.getContext("2d"); x.font = "bold 26px sans-serif"; c.width = Math.ceil(x.measureText(text).width) + 16; c.height = 40;
  x.font = "bold 26px sans-serif"; x.fillStyle = "rgba(20,22,28,.78)"; x.fillRect(0, 0, c.width, c.height); x.fillStyle = "#" + color.toString(16).padStart(6, "0"); x.fillText(text, 8, 29);
  const sp = new THREE.Sprite(new THREE.SpriteMaterial({ map: new THREE.CanvasTexture(c), depthTest: false, transparent: true })); sp.scale.set(c.width / c.height * 0.2, 0.2, 1);
  sp.position.copy(pos).add(new THREE.Vector3(0, 0.12, 0)); sp.renderOrder = 11; return sp;
}
function drawRigPreview(it, G) {
  S.rigMarks = [];
  if (!S.showRig || !S.project) return;
  const put = (pos, color, text, r = 0.045, ud) => {
    const m = new THREE.Mesh(new THREE.SphereGeometry(r, 12, 10), new THREE.MeshBasicMaterial({ color: ud && isSel(ud.table, ud.index) ? 0xffffff : color, depthTest: false })); m.position.copy(pos); m.renderOrder = 10; overlayGroup.add(m); if (ud) { m.userData = ud; olPick.push(m); }
    overlayGroup.add(labelSprite(text, pos, color)); S.rigMarks.push(text); return pos;
  };
  const arrow = (from, dir, color, len = 0.4) => { const d = dir.clone().normalize(); const a = new THREE.ArrowHelper(d, from, len, color, 0.09, 0.05); a.renderOrder = 10; a.traverse((o) => { if (o.material) { o.material.depthTest = false; } }); overlayGroup.add(a); };
  // a point in a model part's frame (the model's own axes): translated from the part's origin, carried with whatever moves the part
  const onPart = (part, at) => { const f = partFrame(part); if (!f) return null; const v = partVec(f, [at?.[0] || 0, at?.[1] || 0, at?.[2] || 0]); return new THREE.Vector3(f.org[0] + v[0], f.org[1] + v[1], f.org[2] + v[2]).applyMatrix4(objMat(part)); };
  const dirOn = (part, d) => { const f = partFrame(part); return new THREE.Vector3(...(f ? partVec(f, d) : d)).transformDirection(objMat(part)); };
  for (const [li, l] of (it.lamp || []).entries()) { const p = onPart(l.part, l.at); if (!p) continue; const c = l.kind === "tail" ? 0xff5050 : l.kind === "marker" ? 0xffb347 : l.kind === "backup" ? 0xf2f2f2 : 0xfff3a0; put(p, c, `${l.kind || "headlight"} · ${l.part}`, 0.045, { table: "lamp", index: li, adapter: "rigat:lamp:" + li, field: "v", label: `${l.kind || "headlight"} on ${l.part}` }); if (Array.isArray(l.aim)) arrow(p, dirOn(l.part, l.aim), c); }
  for (const [ei, e] of [].concat(it.exhaust || []).entries()) { const p = onPart(e.part, e.at); if (p) { put(p, 0xb0b8c4, `exhaust · ${e.part}`, 0.045, { table: "exhaust", index: ei, adapter: "rigat:exhaust:" + ei, field: "v", label: `exhaust on ${e.part}` }); arrow(p, new THREE.Vector3(0, 1, 0), 0xb0b8c4, 0.3); } }
  for (const p of S.project.parts || []) if (/^wiper/.test(p.name) && !/_axis$/.test(p.name)) { const v = onPart(p.name, [0, 0, 0]); if (v) put(v, 0x7ad7f0, p.name); }
  for (const f of [].concat(it.key_fob || [])) { const v = f.part ? onPart(f.part, [0, 0, 0]) : null; if (v) put(v, 0xd7a0ff, `key fob · ${f.part}`); }
  for (const st of it.seat || []) if (st.eye) { const g = G(st.body), v = new THREE.Vector3(...st.eye).applyMatrix4(g.matrix); put(v, 0xffe066, `eye · ${st.name || "seat"}`, 0.06); }
  for (const st of it.passenger_seat || []) if (st.eye) { const g = G(st.body), v = new THREE.Vector3(...st.eye).applyMatrix4(g.matrix); put(v, 0xffd0a0, `passenger eye · ${st.name || ""}`, 0.05); }
  const br = it.bracket; if (br && Array.isArray(br.bar)) { const v = new THREE.Vector3(...br.bar).applyMatrix4(G(br.body).matrix); put(v, 0x4dd6c8, "bracket shaft", 0.06); }
  const hk = it.hooks; if (hk && Array.isArray(hk.bar)) { const b0 = (it.body || [])[0]?.name; for (const sx of [1, -1]) { const v = new THREE.Vector3(hk.bar[0] + sx * (hk.ear_x || 0), hk.bar[1], hk.bar[2]).applyMatrix4(G(b0).matrix); put(v, 0x4dd6c8, sx > 0 ? "hook ear R" : "hook ear L", 0.05); } }
  for (const r of S.rig?.cylinder || []) { const pin = (n) => { const o = S.scene?.objects.find((x) => x.name === n); return o?.origin ? new THREE.Vector3(...o.origin).applyMatrix4(objMat(n)) : null; }; const B = pin(r.base), E = pin(r.end); if (B && E) { put(B, 0x4dff88, `${r.name || "cylinder"} base`, 0.03); put(E, 0xff4d4d, `${r.name || "cylinder"} end`, 0.03); } }
}
// ---- the cutting edge and what a machine carries (a container's heap and load point, a bucket's load box and its lip and guard points)
function drawCutFill(it, G) {
  const bs = it.body || [], line = (g, pts, color, op = 0.95) => { const l = new THREE.Line(new THREE.BufferGeometry().setFromPoints(pts.map((p) => new THREE.Vector3(...p))), new THREE.LineBasicMaterial({ color, depthTest: false, transparent: true, opacity: op })); l.renderOrder = 6; g.add(l); };
  const wire = (g, lo, hi, color, op) => { const [x0, y0, z0] = lo, [x1, y1, z1] = hi, c = [[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0], [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]]; for (const [a, b] of [[0, 1], [1, 2], [2, 3], [3, 0], [4, 5], [5, 6], [6, 7], [7, 4], [0, 4], [1, 5], [2, 6], [3, 7]]) line(g, [c[a], c[b]], color, op); };
  if (S.showCut) bs.forEach((b, bi) => {
    if (!b.cut) return; const g = G(b.name), f = b.cut.face;
    // the cutting edge: the lowest line across the front of the body's shapes (read from their bounds; a profile counts as the box that holds it)
    let x0 = Infinity, x1 = -Infinity, y0 = Infinity, z1 = -Infinity;
    for (const sh of b.shape || []) { let h = sh.box; if (!h && Array.isArray(sh.profile) && sh.profile.length) { const hs = sh.profile.map((p) => p[0]), ds = sh.profile.map((p) => p[1]); h = [(sh.width || 1) / 2, (Math.max(...hs) - Math.min(...hs)) / 2, (Math.max(...ds) - Math.min(...ds)) / 2]; } if (!h || !sh.at) continue; x0 = Math.min(x0, sh.at[0] - h[0]); x1 = Math.max(x1, sh.at[0] + h[0]); y0 = Math.min(y0, sh.at[1] - h[1]); z1 = Math.max(z1, sh.at[2] + h[2]); }
    if (Number.isFinite(x0)) line(g, [[x0, y0, z1], [x1, y0, z1]], 0xffd34d);
    if (f?.at) {
      g.add(mkBox(f.at, [(f.width || 1) / 2, (f.height || 1) / 2, (f.thickness || 0.1) / 2], 0xffd34d, { table: "body", index: bi, sub: "cutface", field: "at", vol: true, label: `${b.name} cut face (what the cut is booked on)` }, isSel("body", bi, "cutface")));
      g.add(mkSphere(f.at, 0xffd34d, 0.1, { table: "body", index: bi, sub: "cutface", field: "at", label: `${b.name} cut face centre` }, isSel("body", bi, "cutface")));
    }
  });
  if (S.showCut && it.bucket && (it.hooks || it.s_pins)) { const b = it.bucket, g = G(bs[0]?.name), hw = b.half_width ?? 1, sl = Array.isArray(b.strike_lip) ? b.strike_lip : null;
    if (sl) line(g, [[-hw, sl[1], sl[0]], [hw, sl[1], sl[0]]], 0xffd34d); }
  if (S.showFill) {
    (it.container || []).forEach((c, ci) => {
      const h = hopperOf(c); if (!h) return; const g = G(c.body), hw = h.rail_half_width;
      wire(g, [h.x - hw, h.floor_y, h.lip_z], [h.x + hw, h.rail_y + (c.crown ?? 0), h.front_z], 0x7ad76a, 0.75);        // the load's room, up to the crown it may heap to
      wire(g, [h.x - hw, h.rail_y, h.lip_z], [h.x + hw, h.rail_y, h.front_z], 0x7ad76a, 0.35);                         // the rails
      g.add(mkSphere([h.x, h.rail_y + (c.load_rise ?? 0), (h.front_z + h.lip_z) / 2], 0x7ad76a, 0.12, { table: "container", index: ci, adapter: `load:${ci}`, field: "v", label: `${c.name} load point (where the load's weight and knocks act)` }, !!S.selOverlay && S.selOverlay.adapter === `load:${ci}`));
    });
    if (it.bucket && (it.hooks || it.s_pins)) { const b = it.bucket, g = G(bs[0]?.name), hw = b.half_width ?? 1, fy = b.floor_y ?? 0, bz = b.back_z ?? 0, lz = b.lip_z ?? bz + (b.depth ?? 1);
      wire(g, [-hw, fy, bz], [hw, fy + (b.wall_height ?? 0.5) + (b.heap ?? 0), lz], 0x7ad76a, 0.75);                  // the load's box: the cut's width, the floor to the walls plus the heap
      for (const k of ["guard_back", "guard_front", "strike_lip"]) if (Array.isArray(b[k])) g.add(mkSphere([0, b[k][1], b[k][0]], k === "strike_lip" ? 0xffd34d : 0x7ad76a, 0.07, { table: "bucket", index: 0, adapter: `bucket:${k}`, field: "v", label: `bucket ${k.replace("_", " ")}` }, !!S.selOverlay && S.selOverlay.adapter === `bucket:${k}`)); }
  }
}
function drawDriverMarks() {
  if (!S.showDriverMarks || !S.floats || !S.floats.driver || !S.floats.driver.el.isConnected) return;
  const d = driverRow(); if (!d) return;
  for (const t of driverTargets(d)) {
    const o = partOrigin(t.name); if (!o) continue;
    const m = new THREE.Mesh(new THREE.SphereGeometry(0.035, 12, 10), new THREE.MeshBasicMaterial({ color: DRIVER_COLORS[t.color], depthTest: false })); m.position.set(...o); m.renderOrder = 9; overlayGroup.add(m);
    const ring = new THREE.Mesh(new THREE.RingGeometry(0.05, 0.062, 24), new THREE.MeshBasicMaterial({ color: DRIVER_COLORS[t.color], depthTest: false, side: THREE.DoubleSide, transparent: true, opacity: 0.8 })); ring.position.set(...o); ring.renderOrder = 9; overlayGroup.add(ring);
  }
}
// the usual marks, found by name: the wheel's grip_l / grip_r (or its knob), levers and sticks with a grip or knob, pedals with a pad, a shifter
function detectDriver() {
  const it = item(), parts = partNames(), notes = [], mk = marksOfPart;
  const seat = (it.seat || [])[0], row = { seat: seat ? seat.name : "", clip: "", on: (seat && seat.part) || parts.find((p) => /^cab_seat/.test(p) && !mk(p).length) || "", hands: [{}, {}], feet: [{}, {}] };
  row.clip = (it.road_drive || []).length ? "Drive_Truck" : (it.track_pair || []).length ? "Drive_Dozer" : (it.wheel_drive || []).length ? "Drive_Hauler" : "Drive_Truck";
  notes.push(`Clip ${row.clip}, from the drive this machine has.`);
  const wheel = parts.find((p) => /^cab_.*wheel$|^cab_steer/.test(p) && mk(p).length);
  const levers = parts.filter((p) => /^cab_.*(lever|stick|tiller)/.test(p) && !/_(axis|axis2|knob|grip)/.test(p) && mk(p).some((m) => /^(grip|knob)/.test(m)));
  const gripOf = (p) => mk(p).find((m) => m === "grip") || mk(p).find((m) => m === "knob") || mk(p).find((m) => /^grip/.test(m));
  const rim = wheel && mk(wheel).includes("grip_l") && mk(wheel).includes("grip_r");
  if (rim) { row.hands = [{ part: wheel, mark: "grip_l" }, { part: wheel, mark: "grip_r" }]; notes.push(`Both hands on ${wheel}'s rim (marks grip_l, grip_r).`);
    const shifter = parts.find((p) => /shifter/.test(p) && mk(p).includes("grip") && !/_(axis|axis2)/.test(p));
    if (shifter) { row.hands[1].shift = { part: shifter, reach_s: 0.25, throw_s: 0.3, sweep_deg: 16, pull_deg: 6, lift: 0.04 }; notes.push(`Right hand throws ${shifter}.`); }
    if ((it.road_drive || []).length) { row.rim = { wheel_ratio: 15 }; notes.push("Rim on: the wheel turns with the road drive's steer."); } else notes.push("A rim needs a road drive: none here, so the hands just hold the marks.");
  } else {
    const h = [];
    if (wheel && gripOf(wheel)) { const m = gripOf(wheel); h.push({ part: wheel, mark: m, ...(m === "knob" ? { spinner: true, ball: true } : {}) }); }
    levers.sort((a, b) => (/tiller|steer/.test(b) ? 1 : 0) - (/tiller|steer/.test(a) ? 1 : 0)); // the steering control takes the left hand
    for (const l of levers) { if (h.length >= 2) break; const m = gripOf(l); h.push({ part: l, mark: m, ...(m === "knob" ? { ball: true } : {}) }); }
    row.hands = [h[0] || {}, h[1] || {}]; notes.push(h.length ? `Hands: ${h.map((x) => x.part + "/" + x.mark).join(", ")}.` : "No hand marks found: add empty nodes named <part>_grip or <part>_knob to the model.");
  }
  const pedals = parts.filter((p) => /pedal/.test(p) && mk(p).includes("pad")), pick = (re) => pedals.find((p) => re.test(p) && !/_(axis|pad)/.test(p));
  const accel = pick(/accel|throttle/), brake = pick(/brake/), decel = pick(/decel/);
  const pad = (p, extra) => ({ part: p, mark: "pad", ...(extra || {}) });
  row.feet = [decel ? pad(decel) : {}, accel ? pad(accel, brake ? { cross: { part: brake, mark: "pad", lift: 0.05 } } : {}) : brake ? pad(brake) : {}];
  notes.push(pedals.length ? `Feet: ${[decel && "left on " + decel, accel && "right on " + accel, brake && (accel ? "crossing to " : "right on ") + brake].filter(Boolean).join(", ")}.` : "No pedal pads found: add empty nodes named <pedal>_pad.");
  return { row, notes };
}
function openDriver() { return openFloat("driver", "Driver rigging", { w: 760, h: 640 }, renderDriver, (body, w) => { if (w.sig !== JSON.stringify(driverRow() || null)) w.render(); }); }
function renderDriver(body, w) {
  body.textContent = ""; w.sig = JSON.stringify(driverRow() || null);
  if (!S.project || S.project.source.kind === "none") { body.append(el("div", { class: "empty" }, "Open a model first.")); return; }
  const it = item(), parts = partNames();
  if (!it.model) { body.append(el("div", { class: "spad" }, el("div", { class: "help" }, "A driver is drawn from the model: this item has no [model], so there is nothing to rig. Open a model first."))); return; }
  if (!(it.seat || []).length) { body.append(el("div", { class: "spad" }, el("div", { class: "help" }, "The driver sits in the seat: add a [[seat]] first (Drive tab)."))); return; }
  const d = driverRow();
  if (!d) {
    body.append(el("div", { class: "spad" }, el("div", { class: "help" }, "This item has no driver yet. Create one from the marks the model has, then fix what the report says."),
      el("div", { class: "row" }, el("button", { class: "primary", onclick: () => { const r = detectDriver(); (item().driver ||= []).push(r.row); changed(); w.notes = r.notes; w.render(); renderPanel(true); } }, "Create the driver from the model"),
        el("button", { onclick: () => { (item().driver ||= []).push({ seat: it.seat[0].name, clip: "Drive_Truck", on: it.seat[0].part || "", hands: [{}, {}], feet: [{}, {}] }); changed(); w.render(); renderPanel(true); } }, "Start empty"))));
    return;
  }
  d.hands = [d.hands?.[0] || {}, d.hands?.[1] || {}]; d.feet = [d.feet?.[0] || {}, d.feet?.[1] || {}];
  const upd = () => { changed(); status(); };
  const opt = (names, cur, blank) => [blank ? el("option", { value: "" }, blank) : null, ...(cur && !names.includes(cur) ? [cur] : []).concat(names).map((n) => el("option", { value: n, selected: n === cur }, n))];
  const select = (names, cur, onch, blank) => { const s = el("select", {}, ...opt(names, cur, blank)); s.addEventListener("change", () => onch(s.value)); return s; };
  const num = (v, step, onch, ph) => { const i = el("input", { type: "number", step, value: v ?? "", placeholder: ph || "", style: "width:80px" }); i.addEventListener("input", () => onch(i.value === "" ? undefined : Number(i.value))); return i; };
  const chk = (label, v, onch, tip) => { const c = el("input", { type: "checkbox" }); c.checked = !!v; c.onchange = () => onch(c.checked); return el("label", { class: "lg", title: tip || "", style: "width:auto;display:inline-flex;gap:4px;align-items:center" }, c, label); };
  const withMarks = parts.filter((p) => marksOfPart(p).length), plain = parts.filter((p) => !marksOfPart(p).length);
  const partPick = (cur, onch, blank) => { const s = el("select", {}, blank ? el("option", { value: "" }, blank) : null, el("optgroup", { label: "parts with marks" }, ...opt(withMarks, cur)), el("optgroup", { label: "other parts" }, ...opt(plain, cur))); s.addEventListener("change", () => onch(s.value)); return s; };
  const markPick = (part, cur, onch) => select(marksOfPart(part), cur, onch, part ? "(mark)" : "(pick a part)");
  const sec = (t, ...c) => el("div", { class: "dsec" }, el("h3", {}, t), ...c);
  // ---- the figure
  const clip = el("input", { type: "text", value: d.clip || "", list: "drvclips", style: "width:200px" }); clip.addEventListener("input", () => { d.clip = clip.value; upd(); });
  const fig = sec("The figure", el("div", { class: "row" }, el("label", {}, "seat"), select((it.seat || []).map((s) => s.name), d.seat, (v) => { d.seat = v; upd(); })),
    el("div", { class: "row" }, el("label", {}, "clip"), clip, el("datalist", { id: "drvclips" }, ...DRIVER_CLIPS.map((c) => el("option", { value: c })))),
    el("div", { class: "row" }, el("label", {}, "sits on"), partPick(d.on, (v) => { d.on = v; upd(); }), el("span", { class: "dim" }, "the seat's part: it needs the seat's spring (travel 0 on a bench)")));
  // ---- hands
  const handRow = (i) => {
    const h = d.hands[i], name = i ? "Right hand" : "Left hand", marks = h.part ? marksOfPart(h.part) : [];
    const r = el("div", { class: "drow" }, el("b", {}, name), partPick(h.part, (v) => { h.part = v || undefined; const m = marksOfPart(v); if (!m.includes(h.mark)) h.mark = m.find((x) => /^(grip|knob)/.test(x)) || m[0]; changed(); w.render(); }, "(part)"), markPick(h.part, h.mark, (v) => { h.mark = v || undefined; upd(); }),
      chk("spinner", h.spinner, (v) => { v ? (h.spinner = true) : delete h.spinner; upd(); }, "the hand follows a spinner knob around the wheel without turning with it"), chk("ball", h.ball, (v) => { v ? (h.ball = true) : delete h.ball; upd(); }, "the hand covers a ball instead of closing round a bar"));
    void marks; return r;
  };
  const rimOn = !!d.rim, shiftOn = !!d.hands[1].shift;
  const sh = d.hands[1].shift || {};
  const shiftBox = el("div", { class: "drow" }, el("b", {}, "Shift lever"), chk("the right hand throws a lever", shiftOn, (v) => { if (v) d.hands[1].shift = { part: "", reach_s: 0.25, throw_s: 0.3, sweep_deg: 16, pull_deg: 6, lift: 0.04 }; else delete d.hands[1].shift; changed(); w.render(); }, "needs a rim"));
  if (shiftOn) shiftBox.append(partPick(sh.part, (v) => { sh.part = v; upd(); }, "(lever part)"), ...[["reach_s", "reach s", 0.05], ["throw_s", "throw s", 0.05], ["sweep_deg", "sweep °", 1], ["pull_deg", "pull °", 1], ["lift", "lift m", 0.01]].map(([k, l, st]) => el("label", { class: "dim", style: "display:inline-flex;gap:3px;align-items:center" }, l, num(sh[k], st, (v) => { sh[k] = v; upd(); }))));
  const hands = sec("Hands", handRow(0), handRow(1), shiftBox, el("div", { class: "help" }, "Each hand is sent to the model node called <part>_<mark>. A mark called grip is wrapped around a handle. A shift lever needs the rim option, and its part needs a grip mark."));
  // ---- feet
  const footRow = (i) => {
    const f = d.feet[i], rest = !f.part;
    const r = el("div", { class: "drow" }, el("b", {}, i ? "Right foot" : "Left foot"), chk("rests on the floor", rest, (v) => { if (v) d.feet[i] = {}; else d.feet[i] = { part: withMarks.find((p) => marksOfPart(p).includes("pad")) || "", mark: "pad" }; changed(); w.render(); }, "the clip's own place"));
    if (!rest) {
      r.append(partPick(f.part, (v) => { f.part = v || undefined; const m = marksOfPart(v); if (!m.includes(f.mark)) f.mark = m.includes("pad") ? "pad" : m[0]; changed(); w.render(); }, "(part)"), markPick(f.part, f.mark, (v) => { f.mark = v || undefined; upd(); }),
        chk("crosses to a second pedal", !!f.cross, (v) => { if (v) f.cross = { part: "", mark: "pad", lift: 0.05 }; else delete f.cross; changed(); w.render(); }, "moves over to the second pedal when braking harder than accelerating"));
      if (f.cross) r.append(partPick(f.cross.part, (v) => { f.cross.part = v; const m = marksOfPart(v); if (!m.includes(f.cross.mark)) f.cross.mark = m.includes("pad") ? "pad" : m[0]; changed(); w.render(); }, "(part)"), markPick(f.cross.part, f.cross.mark, (v) => { f.cross.mark = v; upd(); }), el("label", { class: "dim", style: "display:inline-flex;gap:3px;align-items:center" }, "lift m", num(f.cross.lift, 0.01, (v) => { f.cross.lift = v; upd(); })));
    }
    return r;
  };
  const feet = sec("Feet", footRow(0), footRow(1));
  // ---- the rim
  const rim = d.rim || {}, roadOk = (it.road_drive || []).length > 0;
  const rimBox = sec("Steering wheel rim", el("div", { class: "drow" }, chk("both hands on the wheel's rim, hand over hand", rimOn, (v) => { if (v) d.rim = { wheel_ratio: 15 }; else delete d.rim; changed(); w.render(); renderPanel(true); }, "the wheel turns with the road drive's steer"),
      rimOn ? el("button", { class: "small", onclick: () => openDataField(d, "rim") }, "All the rim's figures…") : null),
    !roadOk && rimOn ? el("div", { class: "note warn" }, "A rim needs a [[road_drive]]: the wheel turns with its steer.") : null,
    rimOn ? el("div", { class: "drow" }, ...[["wheel_ratio", "wheel ratio", 0.1], ["wheel_rate_deg", "rate °/s", 5], ["hand_over_deg", "hand over °", 1], ["hand_down_deg", "hand down °", 1]].map(([k, l, st]) => el("label", { class: "dim", style: "display:inline-flex;gap:3px;align-items:center" }, l, num(rim[k], st, (v) => { v === undefined ? delete d.rim[k] : (d.rim[k] = v); upd(); })))) : null);
  // ---- the figure's own joints
  const turns = (d.turns ||= {}); if (!Object.keys(turns).length) delete d.turns;
  const tbox = el("div", {}), drawTurns = () => {
    tbox.textContent = ""; const t = d.turns || {};
    for (const bone of Object.keys(t)) { const row = el("div", { class: "drow" }, el("b", { style: "width:150px" }, bone), ...[0, 1, 2].map((k) => el("label", { class: "dim", style: "display:inline-flex;gap:3px;align-items:center" }, "xyz"[k], num(t[bone][k], 1, (v) => { t[bone][k] = v ?? 0; upd(); }))), el("button", { class: "small danger", onclick: () => { delete d.turns[bone]; if (!Object.keys(d.turns).length) delete d.turns; changed(); drawTurns(); status(); } }, "✕")); tbox.append(row); }
    const add = el("input", { type: "text", list: "drvbones", placeholder: "joint name", style: "width:170px" });
    tbox.append(el("div", { class: "drow" }, add, el("datalist", { id: "drvbones" }, ...DRIVER_BONES.map((b) => el("option", { value: b }))), el("button", { class: "small", onclick: () => { const n = add.value.trim(); if (!n) return; if (Object.keys(d.turns || {}).length >= 32) { toast("At most 32 joints.", true); return; } (d.turns ||= {})[n] ||= [0, 0, 0]; changed(); drawTurns(); } }, "+ turn a joint")));
  };
  drawTurns();
  const turnsSec = sec("Joint turns of the figure", el("div", { class: "help" }, "Extra rotations for the animation's joints, in degrees about each joint's x, y and z (arms are applied before the hand reaches its hold, fingers after it closes). Up to 32 joints."), tbox);
  // ---- what the model has
  const statusBox = el("div", { class: "dstatus" });
  function status() {
    const ts = driverTargets(d), bad = ts.filter((t) => !t.ok);
    statusBox.textContent = ""; statusBox.append(el("div", { class: bad.length ? "dbad" : "dok" }, bad.length ? `${bad.length} of ${ts.length} marks are missing from the model` : `all ${ts.length} marks are in the model`));
    for (const t of ts) statusBox.append(el("div", { class: "dtarget" + (t.ok ? "" : " bad") }, el("span", { class: "dsw", style: `background:#${DRIVER_COLORS[t.color].toString(16).padStart(6, "0")}` }), el("span", {}, t.who), el("code", {}, t.name), el("span", { class: "dim" }, t.ok ? (partOrigin(t.name) ? "found" : "found (no position known)") : t.partOk ? "no such mark: add an empty node of that name under the part" : "no such part")));
    if (!ts.length) statusBox.append(el("div", { class: "help" }, "No hand or foot goes to a mark yet."));
  }
  status();
  const tools = el("div", { class: "row stool" }, el("button", { title: "Fill the figure from the marks the model has, by their names", onclick: () => { const r = detectDriver(); const keep = d.turns; Object.keys(d).forEach((k) => delete d[k]); Object.assign(d, r.row); if (keep) d.turns = keep; w.notes = r.notes; changed(); w.render(); renderPanel(true); } }, "Detect from the model"),
    chk("show the marks in the viewport", S.showDriverMarks, (v) => { S.showDriverMarks = v; buildOverlays(); }), el("span", { class: "sp" }), el("button", { class: "small danger", onclick: () => { item().driver = item().driver.slice(1); if (!item().driver.length) delete item().driver; changed(); w.render(); renderPanel(true); } }, "Remove the driver"));
  body.append(tools, el("div", { class: "spad drv" }, w.notes && w.notes.length ? el("div", { class: "note ok" }, el("b", {}, "Detected: "), w.notes.join(" ")) : null, fig, hands, feet, rimBox, turnsSec, sec("What the model has", statusBox)));
}
// test hook: ?drivertest drives the rigging window and compares detection with the developers' own rig
if (new URLSearchParams(location.search).has("drivertest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [], wait = (ms = 150) => new Promise((r) => setTimeout(r, ms));
      const strip = (d) => { const c = JSON.parse(JSON.stringify(d)); delete c.turns; if (c.rim) c.rim = {}; return c; }; // the rim's figures are tuned by hand: only that there is one is compared
      try {
        const orig = JSON.parse(JSON.stringify(driverRow())); const w = openDriver(); await wait(300);
        out.push(`window rows: ${w.el.querySelectorAll(".drow").length}; marks status: "${w.el.querySelector(".dstatus .dok, .dstatus .dbad")?.textContent}"; target rows ${w.el.querySelectorAll(".dtarget").length}`);
        const marks = () => { let k = 0; overlayGroup.traverse((o) => { if (o.renderOrder === 9 && o.geometry?.type === "SphereGeometry") k++; }); return k; };
        buildOverlays(); out.push(`markers in the viewport: ${marks()} (of ${driverTargets(orig).length} targets)`);
        // a wrong mark is reported, and the checker says so too
        const d = driverRow(); const was = d.hands[0].mark; d.hands[0].mark = "nope"; changed(); await wait(200); w.render(); await wait(200);
        out.push(`broken mark: "${w.el.querySelector(".dstatus .dbad")?.textContent}"; row marked bad: ${w.el.querySelectorAll(".dtarget.bad").length}`);
        await pushProjectNow(); out.push(`checker: ${S.findings.filter((f) => f.where === "driver").map((f) => f.msg.slice(0, 90)).join(" | ") || "nothing"}`);
        d.hands[0].mark = was; changed(false);
        // detect, and compare with what the developers wrote
        item().driver = [JSON.parse(JSON.stringify(orig))]; const r = detectDriver();
        const same = JSON.stringify(strip(r.row)) === JSON.stringify(strip(orig));
        out.push(`detected equals the developers' driver: ${same}`);
        if (!same) { out.push(`  developers: ${JSON.stringify(strip(orig))}`); out.push(`  detected:   ${JSON.stringify(r.row)}`); }
        out.push(`notes: ${r.notes.join(" ")}`);
        // create from nothing through the window
        delete item().driver; changed(); w.render(); await wait(200);
        [...w.el.querySelectorAll("button")].find((b) => /Create the driver/.test(b.textContent)).click(); await wait(300);
        out.push(`created through the button: ${!!driverRow()}; clip ${driverRow()?.clip}; hands ${driverRow()?.hands.map((h) => h.part + "/" + h.mark).join(", ")}`);
        await pushProjectNow(); out.push(`checker on the created driver: ${S.findings.filter((f) => f.where.startsWith("driver")).length} findings`);
        item().driver = [orig]; changed(false); w.close(); buildOverlays(); out.push(`window closed: markers ${marks()}`);
      } catch (e) { errs.push(e.stack || String(e)); }
      const pre = document.createElement("pre"); pre.id = "drivertest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 900);
  }, 200);
}
// test hook: ?driverwin opens the Driver rigging window (for a screenshot)
if (new URLSearchParams(location.search).has("driverwin")) { const t = setInterval(() => { if (!S.scene || !S.project) return; clearInterval(t); setTimeout(() => openDriver(), 700); }, 200); }
// test hook: ?posetest=lift,steer poses the machine and reports where the rig's rams and linkage end up
if (new URLSearchParams(location.search).has("posetest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(() => {
      const out = [], errs = [], q = new URLSearchParams(location.search).get("posetest").split(",").map(Number);
      try {
        const rest = {}, P = (n) => { const o = S.scene.objects.find((x) => x.name === n); const m = objMeshes.get(n); return o?.origin && m ? new THREE.Vector3(...o.origin).applyMatrix4(m.matrix) : null; };
        const names = (S.rig?.pinned_ram || []).flatMap((r) => [r.barrel, r.rod]);
        for (const n of names) rest[n] = P(n);
        S.pose = { lift: q[0] || 0, "hitch.steer": q[1] || 0, "bracket_mount.curl": q[4] || 0 }; for (const a of strutAxles()) if (q[3]) S.pose["susp." + a.name] = q[3]; out.push("travel " + strutAxles().map((a) => a.name + " " + JSON.stringify(axleTravel(a))).join("; ")); buildOverlays();
        for (const r of S.rig?.pinned_ram || []) { const b = P(r.barrel), d = P(r.rod); out.push(`${r.barrel} -> ${r.rod}: pins ${b && d ? b.distanceTo(d).toFixed(3) : "?"} apart`); }
        out.push("tp: " + (S.rig?.tp_linkage || []).map((r) => `lug ${P(r.lug)?.toArray().map((x) => x.toFixed(2))} dog_lug ${P(r.dog_lug)?.toArray().map((x) => x.toFixed(2))}`).join(" | "));
        for (const r of S.rig?.tp_linkage || []) { const d = (x, y) => P(x).distanceTo(P(y)).toFixed(3); out.push(`tp closure: dog_lug to lug ${d(r.dog_lug, r.lug)} (0 = joined), long link ${d(r.link, r.dogbone)} (1.292 at rest), guide ${d(r.guide, r.dog_front)} (0.581 at rest)`); }
        const pickRow = (r) => ({ barrel: P(r.barrel), rod: P(r.rod) });
        void pickRow; out.push("rolled axle: " + (oscillating()?.name || "none")); overlayGroup.updateMatrixWorld(true); for (const m of olPick.filter((x) => x.userData.table === "axle")) out.push("collider " + m.userData.label + " at " + m.getWorldPosition(new THREE.Vector3()).toArray().map((x) => x.toFixed(2))); for (const n of ["wheel_fr", "wheel_fl", "wheel_rr", "wheel_rl", "rear_axle"]) out.push(n + " at " + P(n)?.toArray().map((x) => x.toFixed(2)));
      } catch (e) { errs.push(String(e.stack || e)); }
      const pre = document.createElement("pre"); pre.id = "posetest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 800);
  }, 200);
}
// test hook: ?gizmotest=table:index checks a selected point gets its move arrows and that dragging one moves it
if (new URLSearchParams(location.search).has("gizmotest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(() => {
      const out = [], errs = [];
      try {
        for (const spec of new URLSearchParams(location.search).get("gizmotest").split(",")) {
          const [tb, ix] = spec.split(":"); selectItem(tb, Number(ix));
          const tg = targetOf(S.selOverlay), n = gizmo.children.length;
          out.push(`${spec}: selection ${JSON.stringify(S.selOverlay)}, target ${tg ? tg.field : "none"}, gizmo parts ${n}, posed ${isPosed()}`);
          if (!n) errs.push(spec + ": no gizmo");
        }
        // real pointer input: click the first tow point's eye, then drag its +x arrow
        S.selOverlay = null; buildOverlays(); camera.updateMatrixWorld(); overlayGroup.updateMatrixWorld(true); const r = cv.getBoundingClientRect();
        const scr = (v) => { const p = v.clone().project(camera); return { x: r.left + (p.x + 1) / 2 * r.width, y: r.top + (1 - p.y) / 2 * r.height }; };
        const ev = (t, p) => cv.dispatchEvent(new PointerEvent(t, { clientX: p.x, clientY: p.y, button: 0, buttons: 1, pointerId: 1, bubbles: true }));
        const eye = olPick.find((m) => m.userData.table === "recovery");
        if (!eye) errs.push("no tow point mesh to click"); else {
          const wp = eye.getWorldPosition(new THREE.Vector3()); let p = scr(wp);
          ev("pointerdown", p); ev("pointerup", p);
          out.push("after click: " + JSON.stringify(S.selOverlay) + ", gizmo parts " + gizmo.children.length);
          if (S.selOverlay && gizmo.children.length) {
            const before = [...S.project.items ? [] : [], ...rowAt("recovery", S.selOverlay.index).at];
            const arrow = gizmo.children[0].children[0].getWorldPosition(new THREE.Vector3()); const q = scr(arrow);
            ev("pointerdown", q); out.push("drag started: " + !!gdrag);
            const q2 = { x: q.x + 40, y: q.y }; ev("pointermove", q2); ev("pointerup", q2);
            out.push("at " + JSON.stringify(before) + " -> " + JSON.stringify(rowAt("recovery", S.selOverlay.index).at));
          } else errs.push("click did not select the tow point");
        }
      } catch (e) { errs.push(String(e.stack || e)); }
      const pre = document.createElement("pre"); pre.id = "gizmotest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 800);
  }, 200);
}
// test hook: ?modetest checks the cutting-edge and fill modes draw and that their points move through the adapters
if (new URLSearchParams(location.search).has("modetest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [];
      { const w = new URLSearchParams(location.search).get("modetest"); if (w) { await switchItem(Number(w)); await new Promise((r) => setTimeout(r, 900)); } }
      const it = item();
      try {
        const n = () => { let k = 0; overlayGroup.traverse((o) => { if (o.renderOrder === 6) k++; }); return k; };
        S.showCut = true; S.showFill = true; S.showJoints = true; buildOverlays(); out.push("both on: " + n() + " lines, pickable " + olPick.length);
        S.showCut = false; buildOverlays(); out.push("cut off: " + n() + " lines");
        S.showFill = false; buildOverlays(); out.push("fill off: " + n() + " lines"); S.showCut = true; S.showFill = true; buildOverlays();
        const spec = [];
        (it.body || []).forEach((b, i) => { if (b.cut?.face) spec.push({ table: "body", index: i, sub: "cutface", field: "at" }); });
        (it.container || []).forEach((c, i) => spec.push({ table: "container", index: i, adapter: "load:" + i, field: "v" }));
        if (it.bucket) for (const k of ["strike_lip", "guard_back", "guard_front"]) if (it.bucket[k]) spec.push({ table: "bucket", index: 0, adapter: "bucket:" + k, field: "v" });
        // the handles: Scale on the cut face (six cubes), Rotate on a joint (three rings)
        const face = spec.find((x) => x.sub === "cutface"), jt = (it.joint || []).findIndex((j) => Array.isArray(j.axis));
        if (face) { S.selOverlay = face; S.gizmoMode = "size"; buildGizmo(); out.push("cut face, Scale: " + gizmo.children.length + " handles, caps " + JSON.stringify(capsOf(targetOf(face)))); const tg = targetOf(face); tg.obj.box[0] += 0.5; tg.sync(); out.push("face width after +0.5 half: " + it.body[face.index].cut.face.width); }
        if (jt >= 0) { S.selOverlay = { table: "joint", index: jt, field: "at" }; S.gizmoMode = "rot"; buildGizmo(); out.push("joint, Rotate: " + gizmo.children.length + " rings, caps " + JSON.stringify(capsOf(targetOf(S.selOverlay)))); }
        if (jt >= 0) { // drag the z ring by 30 degrees with real ray maths
          camera.updateMatrixWorld(); const j = it.joint[jt], r = cv.getBoundingClientRect(), c = new THREE.Vector3(...j.at), axis0 = [...j.axis];
          const scr = (v) => { const p = v.clone().project(camera); return { clientX: r.left + (p.x + 1) / 2 * r.width, clientY: r.top + (1 - p.y) / 2 * r.height }; };
          const ang = (deg) => c.clone().add(new THREE.Vector3(Math.cos(deg * Math.PI / 180), Math.sin(deg * Math.PI / 180), 0).multiplyScalar(1.2));
          setRay(scr(ang(0))); startGizmoDrag({ kind: "rot", axis: 2 }); moveGizmoDrag(scr(ang(30))); gdrag = null;
          out.push("joint axis " + JSON.stringify(axis0) + " -> " + JSON.stringify(j.axis) + " after a 30 degree drag about z");
        }
        S.gizmoMode = "move";
        for (const sel of spec) {
          S.selOverlay = sel; const tg = targetOf(sel); if (!tg) { errs.push("no target for " + JSON.stringify(sel)); continue; }
          const before = JSON.stringify(tg.obj[tg.field]); tg.obj[tg.field][1] += 0.1; tg.sync && tg.sync(); const after = JSON.stringify(targetOf(sel).obj[targetOf(sel).field]);
          out.push((sel.adapter || sel.sub) + ": " + before + " -> " + after); buildOverlays(); out.push("   gizmo parts " + gizmo.children.length);
        }
      } catch (e) { errs.push(String(e.stack || e)); }
      const pre = document.createElement("pre"); pre.id = "modetest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 800);
  }, 200);
}
// test hook: ?newitemtest=part,part,... makes a new item from those parts and reports what came out
if (new URLSearchParams(location.search).has("newitemtest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [];
      try {
        let names = new URLSearchParams(location.search).get("newitemtest").split(",").filter(Boolean); if (names[0] === "auto") names = (S.scene.objects || []).slice(0, 3).map((o) => o.name);
        out.push("before: items " + S.items.length + ", active " + S.activeItem);
        await makeItemFromSelection(names, "Test piece", true);
        await new Promise((r) => setTimeout(r, 600));
        const it = item();
        out.push("after: items " + S.items.map((x) => x.id).join(",") + ", active " + S.activeItem + " (" + S.project.itemId + ")");
        out.push("new item bodies: " + JSON.stringify((it.body || []).map((b) => ({ name: b.name, part: b.part, shapes: (b.shape || []).length }))));
        const own = (S.scene.objects || []).filter((o) => bindOf(o.name).body === (it.body || [])[0]?.name).map((o) => o.name);
        out.push("parts on its body: " + own.length + " e.g. " + own.slice(0, 4).join(","));
        out.push("findings: " + S.findings.length + " " + S.findings.slice(0, 3).map((f) => f.msg).join(" | "));
        await switchItem(0); await new Promise((r) => setTimeout(r, 600));
        out.push("first item still has " + (item().body || []).length + " body(ies), id " + S.project.itemId);
      } catch (e) { errs.push(String(e.stack || e)); }
      const pre = document.createElement("pre"); pre.id = "newitemtest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 1200);
  }, 200);
}
// test hook: ?objtest=name prints a scene object's fields
if (new URLSearchParams(location.search).has("objtest")) { const t = setInterval(() => { if (!S.scene) return; clearInterval(t); setTimeout(() => { const n = new URLSearchParams(location.search).get("objtest"); const o = S.scene.objects.find((x) => x.name === n); const pre = document.createElement("pre"); pre.id = "objtest"; pre.textContent = JSON.stringify(o, (k, v) => (Array.isArray(v) && v.length > 24 ? "[" + v.length + " items]" : v)); document.body.append(pre); }, 500); }, 200); }
// test hook: ?rigtest reports what the rigging preview marks
if (new URLSearchParams(location.search).has("rigtest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(() => {
      const out = [], errs = [];
      try { S.showRig = false; buildOverlays(); out.push(`off: ${S.rigMarks.length} marks`); S.showRig = true; buildOverlays(); out.push(`on: ${S.rigMarks.length} marks`); out.push(S.rigMarks.slice(0, 40).join("; ")); if (!S.rigMarks.length) errs.push("no marks drawn"); }
      catch (e) { errs.push(String(e.stack || e)); }
      const pre = document.createElement("pre"); pre.id = "rigtest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 800);
  }, 200);
}
// test hook: ?rendertest checks the drawing modes are independent, and the Edit button of a binding
if (new URLSearchParams(location.search).has("rendertest")) {
  const t = setInterval(() => {
    if (!S.scene || !S.project) return; clearInterval(t);
    setTimeout(async () => {
      const out = [], errs = [], wait = (ms = 150) => new Promise((r) => setTimeout(r, ms));
      const count = (tbl) => olPick.filter((m) => m.userData.table === tbl).length;
      const susp = () => { let k = 0; overlayGroup.traverse((o) => { if (o.renderOrder >= 7 && o.renderOrder <= 8) k++; }); return k; };
      const state = (label) => out.push(`${label}: body shapes ${count("body")}, joints ${count("joint")}, tow points ${count("recovery")}, hitch ${count("hitch")}, suspension objects ${susp()}`);
      try {
        S.showOverlays = true; S.showTow = true; S.showHitch = true; S.showSuspension = true; buildOverlays(); state("all on");
        S.showOverlays = false; buildOverlays(); state("boxes off");
        S.showTow = false; buildOverlays(); state("boxes off, tow points off");
        S.showTow = true; S.showHitch = false; buildOverlays(); state("boxes off, hitch off");
        S.showHitch = true; S.showSuspension = false; buildOverlays(); state("boxes off, suspension off");
        S.showOverlays = true; S.showSuspension = false; buildOverlays();
        // a binding's Edit… opens the Controls window on that control
        goTab("controls"); await wait(300);
        const card = [...document.querySelectorAll(".card")].find((c) => c.querySelector(".t")?.textContent.startsWith("throttle")); card.querySelector(".hd").click(); await wait(200);
        const rowKey = [...card.querySelectorAll(".row")].find((r) => r.querySelector("label")?.textContent === "key"); const btn = rowKey?.querySelector("button");
        out.push(`the key row shows "${rowKey?.querySelector(".jsum")?.textContent}" and a button "${btn?.textContent}"`);
        btn.click(); await wait(500);
        const w = S.floats.controls; out.push(`Controls window open: ${!!w && w.el.isConnected}, script editor window open: ${!!(S.floats.scripts && S.floats.scripts.el.isConnected)}; focused row: ${w?.el.querySelector(".crow.focus .cid")?.textContent}`);
        w?.close();
      } catch (e) { errs.push(e.stack || String(e)); }
      const pre = document.createElement("pre"); pre.id = "rendertest"; pre.textContent = (errs.length ? "FAIL\n" + errs.join("\n") + "\n" : "") + out.join("\n"); document.body.append(pre);
    }, 900);
  }, 200);
}
// test hook: ?doctest=<mod folder> opens that mod as a second project, switches back and forth, closes it, and prints what the tabs said
if (new URLSearchParams(location.search).has("doctest")) setTimeout(async () => {
  const out = [], wait = (ms = 400) => new Promise((r) => setTimeout(r, ms)), p = new URLSearchParams(location.search).get("doctest");
  try {
    out.push(`start: docs ${S.docs.map((d) => d.name)} active ${S.doc}`);
    await openPath(p); await wait(); out.push(`opened second: docs ${S.docs.map((d) => d.name)} active ${S.doc}, item ${S.project.item.name}, tabs ${[...document.querySelectorAll(".ptab")].map((x) => x.textContent)}`);
    await switchDoc(0); await wait(); out.push(`back to 0: active ${S.doc}, item ${S.project.item.name}, bodies ${bodies().length}`);
    await switchDoc(1); await wait(); out.push(`to 1: item ${S.project.item.name}, bodies ${bodies().length}`);
    closeDoc(1); await wait(800); out.push(`closed 1: docs ${S.docs.length}, active ${S.doc}, item ${S.project.item.name}`);
    await openPath("/nonexistent/x.blend"); await wait(500); document.querySelectorAll(".modal button").forEach((b) => { if (/ok|close/i.test(b.textContent)) b.click(); }); out.push(`failed open leaves docs ${S.docs.length}, item ${S.project.item.name}`);
  } catch (e) { out.push("FAIL " + (e.stack || e)); }
  const pre = document.createElement("pre"); pre.id = "doctest"; pre.style.cssText = "position:fixed;z-index:99999;top:0;left:0;background:#000;color:#fff;font:14px monospace;padding:8px"; pre.textContent = out.join("\n"); document.body.append(pre);
}, 2500);
// test hook: ?posedrag=<joint index> poses the machine, drags that joint's pivot with the pointer and prints the stored change (it should follow the mouse in the posed view)
if (new URLSearchParams(location.search).has("posedrag")) setTimeout(async () => {
  const out = [], wait = (ms = 300) => new Promise((r) => setTimeout(r, ms)), ji = Number(new URLSearchParams(location.search).get("posedrag") || 0);
  try {
    const j = joints()[ji], par = j.parent; S.pose = { lift: 40 }; S.poseMats = computePose(); buildOverlays(); selectItem("joint", ji); await wait();
    const before = [...j.at]; const M = bodyMat(par); out.push(`posed ${isPosed()}, joint ${j.name} on ${par}, gizmo parts ${gizmo.children.length}`);
    const expectWorld = new THREE.Vector3(...j.at).applyMatrix4(M), gw = gizmo.getWorldPosition(new THREE.Vector3()); gizmo.updateMatrixWorld(true);
    out.push(`gizmo at world ${gizmo.getWorldPosition(new THREE.Vector3()).toArray().map((v) => v.toFixed(3))} expected ${expectWorld.toArray().map((v) => v.toFixed(3))}`);
    camera.updateMatrixWorld(); const r = cv.getBoundingClientRect(), scr = (v) => { const p = v.clone().project(camera); return { x: r.left + (p.x + 1) / 2 * r.width, y: r.top + (1 - p.y) / 2 * r.height }; };
    const ev = (t, p) => cv.dispatchEvent(new PointerEvent(t, { clientX: p.x, clientY: p.y, button: 0, buttons: 1, pointerId: 1, bubbles: true }));
    const tip = new THREE.Vector3(0, 0.6, 0).applyMatrix4(gizmo.matrixWorld), tip2 = new THREE.Vector3(0, 1.1, 0).applyMatrix4(gizmo.matrixWorld);
    ev("pointerdown", scr(tip)); ev("pointermove", scr(tip2)); ev("pointerup", scr(tip2)); await wait();
    out.push(`stored at ${before} -> ${j.at}; local +y expected ~0.5 along the local y axis: delta ${j.at.map((v, i) => (v - before[i]).toFixed(3))}`);
  } catch (e) { out.push("FAIL " + (e.stack || e)); }
  const pre = document.createElement("pre"); pre.style.cssText = "position:fixed;z-index:99999;top:0;left:0;background:#000;color:#fff;font:14px monospace;padding:8px"; pre.textContent = out.join("\n"); document.body.append(pre);
}, 2500);
// test hook: ?itemtest makes a new item from the second body (with what hangs from it), then an attachment from some parts, and prints what each holds
if (new URLSearchParams(location.search).has("itemtest")) setTimeout(async () => {
  const out = [], wait = (ms = 500) => new Promise((r) => setTimeout(r, ms)), sum = () => `bodies ${bodies().map((b) => b.name + "(" + (b.shape || []).length + ")")} joints ${joints().map((j) => j.parent + ">" + j.child)} rams ${(item().ram || []).length} bound ${Object.keys(S.project.bind || {}).length} hooks ${!!item().hooks}`;
  try {
    out.push("base: " + sum()); S.osel = { table: "body", index: 1 }; S.sel = new Set(); const names = selectionForItem(); out.push(`parts for arm subtree: ${names.length}`);
    await makeItemFromSelection(names, "arm item", false, bodyBundle(1)); await wait(); out.push(`item ${S.activeItem} ${S.project.item.name}: ` + sum());
    await switchItem(0); await wait(); S.sel = new Set(names.slice(0, 3)); await makeItemFromSelection([...S.sel], "att", false, null, true); await wait(); out.push(`item ${S.activeItem}: ` + sum() + ` bar ${JSON.stringify(item().hooks?.bar)} findings ${S.findings.filter((f) => f.level === "error").map((f) => f.msg).slice(0, 4).join(" | ")}`);
  } catch (e) { out.push("FAIL " + (e.stack || e)); }
  const pre = document.createElement("pre"); pre.style.cssText = "position:fixed;z-index:99999;top:0;left:0;background:#000;color:#fff;font:13px monospace;padding:8px;max-width:1400px;white-space:pre-wrap"; pre.textContent = out.join("\n"); document.body.append(pre);
}, 2500);
// test hook: ?uptest prints, for each pinned ram part, how far its matrix is from "stay as modelled" at rest (should be ~0) and with the pose of the query (?pose=...)
if (new URLSearchParams(location.search).has("uptest")) setTimeout(() => {
  const out = [], I = new THREE.Matrix4();
  try {
    const given = new URLSearchParams(location.search).get("uptest"), posed = given ? Object.fromEntries(given.split(",").map((x) => x.split(":")).map(([k, v]) => [k, Number(v)])) : { lift: 30, curl: -20 };
    for (const [tag, pose] of [["rest", {}], ["posed", posed]]) {
      S.pose = pose; S.poseMats = computePose(); S.rockerMats = computeRockers(); const m = rigPoseMats((n) => objMat(n));
      for (const r of S.rig?.rocker_link || []) { const L = S.scene.objects.find((o) => o.name === r.link), Mr = m.get(r.link), lo = new THREE.Vector3(...L.origin), F = Mr ? lo.clone().applyMatrix4(Mr) : null, ca = S.scene.objects.find((o) => o.name === r.carrier), lug = new THREE.Vector3(...ca.origin).add(new THREE.Vector3(0, r.lug[0], r.lug[1])).applyMatrix4(objMat(r.carrier)); out.push(`${tag} rocker_link ${r.rocker}: link pin to lug ${F ? F.distanceTo(lug).toFixed(4) : "no matrix"} (length ${r.length})`); }
      for (const r of S.rig?.pinned_ram || []) for (const n of [r.barrel, r.rod]) { const M = m.get(n); let d = 0; if (M) M.elements.forEach((v, i) => { d = Math.max(d, Math.abs(v - I.elements[i])); }); out.push(`${tag} ${n}: ${M ? "dev " + d.toFixed(3) : "no matrix"}`); }
    }
  } catch (e) { out.push("FAIL " + (e.stack || e)); }
  const pre = document.createElement("pre"); pre.id = "uptest"; pre.textContent = out.join("\n"); document.body.append(pre);
}, 2500);
// test hook: ?jrtest turns the joints & rams mode on, clicks a joint pivot, a rig ram pin and the model, and prints what got selected
if (new URLSearchParams(location.search).has("jrtest")) setTimeout(async () => {
  const out = [], wait = (ms = 300) => new Promise((r) => setTimeout(r, ms));
  try {
    setJrMode(true); await wait(); camera.updateMatrixWorld(); overlayGroup.updateMatrixWorld(true);
    const r = cv.getBoundingClientRect(), scr = (v) => { const p = v.clone().project(camera); return { x: r.left + (p.x + 1) / 2 * r.width, y: r.top + (1 - p.y) / 2 * r.height }; };
    const click = async (p) => { for (const t of ["pointerdown", "pointerup"]) cv.dispatchEvent(new PointerEvent(t, { clientX: p.x, clientY: p.y, button: 0, buttons: 1, pointerId: 1, bubbles: true })); await wait(); };
    const J = olPick.find((m) => m.userData.table === "joint"), R = olPick.find((m) => m.userData.rigRam);
    S.osel = null; S.selOverlay = null; await click(scr(J.getWorldPosition(new THREE.Vector3()))); out.push(`joint pivot click: osel ${JSON.stringify(S.osel)}`);
    S.osel = null; S.selOverlay = null; buildOverlays(); await wait(); const R2 = olPick.find((m) => m.userData.rigRam && m.userData.rigRam[0] === "lift_left_barrel") || olPick.find((m) => m.userData.rigRam); if (R2) { await click(scr(R2.getWorldPosition(new THREE.Vector3()))); out.push(`ram pin click: osel ${JSON.stringify(S.osel)} overlay ${JSON.stringify(S.selOverlay)}`); }
    S.osel = null; S.selOverlay = null; S.sel.clear(); await click({ x: r.left + r.width * 0.7, y: r.top + r.height * 0.55 }); out.push(`empty/model click: osel ${JSON.stringify(S.osel)} parts selected ${S.sel.size}`);
    setJrMode(false); await wait(); await click({ x: r.left + r.width * 0.55, y: r.top + r.height * 0.5 }); out.push(`mode off, click: parts selected ${S.sel.size}`);
  } catch (e) { out.push("FAIL " + (e.stack || e)); }
  const pre = document.createElement("pre"); pre.id = "jrtest"; pre.textContent = out.join("\n"); document.body.append(pre);
}, 2500);
// test hook: ?pintest=<save path> picks a ram pin, drags its x arrow 0.3 m, and saves the project there; ?pinshow prints a pin's origin (to compare after reopening)
if (new URLSearchParams(location.search).has("pintest") || new URLSearchParams(location.search).has("pinshow")) setTimeout(async () => {
  const out = [], wait = (ms = 400) => new Promise((r) => setTimeout(r, ms)), q = new URLSearchParams(location.search), PIN = "lift_left_barrel";
  const org = () => S.scene.objects.find((x) => x.name === PIN).origin.map((v) => v.toFixed(3));
  try {
    out.push(`origin at start ${org()} pins ${JSON.stringify(S.project.pins || {})}`);
    if (q.has("pintest")) {
      S.showJoints = true; buildOverlays(); camera.updateMatrixWorld(); overlayGroup.updateMatrixWorld(true);
      const r = cv.getBoundingClientRect(), scr = (v) => { const p = v.clone().project(camera); return { x: r.left + (p.x + 1) / 2 * r.width, y: r.top + (1 - p.y) / 2 * r.height }; };
      const ev = (t, p) => cv.dispatchEvent(new PointerEvent(t, { clientX: p.x, clientY: p.y, button: 0, buttons: 1, pointerId: 1, bubbles: true }));
      const m = olPick.find((x) => x.userData.pin === PIN); const wp = m.getWorldPosition(new THREE.Vector3());
      ev("pointerdown", scr(wp)); ev("pointerup", scr(wp)); await wait();
      out.push(`selected: ${JSON.stringify(S.selOverlay)} osel ${JSON.stringify(S.osel)} gizmo parts ${gizmo.children.length}`);
      camera.updateMatrixWorld(); const g0 = gizmo.getWorldPosition(new THREE.Vector3());
      const a = new THREE.Vector3(0.5, 0, 0).add(g0), b = new THREE.Vector3(0.8, 0, 0).add(g0);
      ev("pointerdown", scr(a)); ev("pointermove", scr(b)); ev("pointerup", scr(b)); await wait(1200);
      out.push(`after drag: origin ${org()} pins ${JSON.stringify(S.project.pins || {})}`);
      await pushProjectNow(); await api("save", { path: q.get("pintest") }); out.push("saved");
    }
  } catch (e) { out.push("FAIL " + (e.stack || e)); }
  const pre = document.createElement("pre"); pre.id = "pintest"; pre.textContent = out.join("\n"); document.body.append(pre);
}, 3000);
// test hook: ?savetest=<path> saves the open project there (to export it with the command line and check the round trip)
if (new URLSearchParams(location.search).has("savetest")) setTimeout(async () => {
  const pre = document.createElement("pre"); pre.id = "savetest";
  try { await pushProjectNow(); await api("save", { path: new URLSearchParams(location.search).get("savetest") }); pre.textContent = "saved; findings " + JSON.stringify((S.findings || []).filter((f) => f.level === "error").map((f) => f.msg).slice(0, 5)); } catch (e) { pre.textContent = "FAIL " + e; }
  document.body.append(pre);
}, 3000);
// test hook: ?planetest picks the first plane's point and drags its x arrow, then turns the normal with the ring, and prints the numbers
if (new URLSearchParams(location.search).has("planetest")) setTimeout(async () => {
  const out = [], wait = (ms = 300) => new Promise((r) => setTimeout(r, ms));
  try {
    const pl = (item().plane || [])[0]; out.push(`plane ${pl.name} at ${pl.at} normal ${pl.normal}`);
    selectItem("plane", 0); await wait(); out.push(`selected ${JSON.stringify(S.selOverlay)} gizmo ${gizmo.children.length} caps ${JSON.stringify(capsOf(targetOf(S.selOverlay)))}`);
    camera.updateMatrixWorld(); const r = cv.getBoundingClientRect(), scr = (v) => { const p = v.clone().project(camera); return { x: r.left + (p.x + 1) / 2 * r.width, y: r.top + (1 - p.y) / 2 * r.height }; };
    const ev = (t, p) => cv.dispatchEvent(new PointerEvent(t, { clientX: p.x, clientY: p.y, button: 0, buttons: 1, pointerId: 1, bubbles: true }));
    const g0 = gizmo.getWorldPosition(new THREE.Vector3()), a = g0.clone().add(new THREE.Vector3(0.5, 0, 0)), b = g0.clone().add(new THREE.Vector3(0.9, 0, 0));
    ev("pointerdown", scr(a)); ev("pointermove", scr(b)); ev("pointerup", scr(b)); await wait(); out.push(`after move: at ${pl.at}`);
    S.gizmoMode = "rot"; buildGizmo(); await wait(); out.push(`rot mode gizmo parts ${gizmo.children.length}`);
  } catch (e) { out.push("FAIL " + (e.stack || e)); }
  const pre = document.createElement("pre"); pre.id = "planetest"; pre.textContent = out.join("\n"); document.body.append(pre);
}, 3000);
// test hook: ?riglamps checks every lamp's mark stands inside (or just over) its part's drawn bounds, then drags the first lamp 0.3 m along x and reads its `at` change
if (new URLSearchParams(location.search).has("riglamps")) setTimeout(async () => {
  const out = [], wait = (ms = 300) => new Promise((r) => setTimeout(r, ms));
  try {
    S.showRig = true; buildOverlays(); await wait();
    for (const l of (item().lamp || []).slice(0, 3)) { const f = partFrame(l.part), v = partVec(f, l.at), obj = S.scene.objects.find((o) => o.name === l.part); out.push(`lamp on ${l.part}: at ${l.at} -> item ${[f.org[0] + v[0], f.org[1] + v[1], f.org[2] + v[2]].map((x) => x.toFixed(2))}; part origin ${f.org.map((x) => x.toFixed(2))}; part bbox ${obj ? JSON.stringify(obj.bbox.map((b) => b.map((x) => +x.toFixed(2)))) : "none (empty node)"}`); }
    const l0 = item().lamp[0], before = [...l0.at]; selectItem("lamp", 0); S.selOverlay = { table: "lamp", index: 0, adapter: "rigat:lamp:0", field: "v" }; buildOverlays(); await wait();
    camera.updateMatrixWorld(); const r = cv.getBoundingClientRect(), scr = (v) => { const p = v.clone().project(camera); return { x: r.left + (p.x + 1) / 2 * r.width, y: r.top + (1 - p.y) / 2 * r.height }; };
    const ev = (t, p) => cv.dispatchEvent(new PointerEvent(t, { clientX: p.x, clientY: p.y, button: 0, buttons: 1, pointerId: 1, bubbles: true }));
    const g0 = gizmo.getWorldPosition(new THREE.Vector3()); ev("pointerdown", scr(g0.clone().add(new THREE.Vector3(0.5, 0, 0)))); ev("pointermove", scr(g0.clone().add(new THREE.Vector3(0.8, 0, 0)))); ev("pointerup", scr(g0.clone().add(new THREE.Vector3(0.8, 0, 0)))); await wait();
    out.push(`dragged: at ${before} -> ${l0.at}`);
  } catch (e) { out.push("FAIL " + (e.stack || e)); }
  const pre = document.createElement("pre"); pre.id = "riglamps"; pre.textContent = out.join("\n"); document.body.append(pre);
}, 3000);
