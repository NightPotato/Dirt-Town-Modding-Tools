"""Run inside Blender (blender -b file.blend --python export.py -- PROJECT.json OUTDIR MESHNAME).
Writes OUTDIR/MESHNAME.mesh (DIGM v4) and OUTDIR/MESHNAME_report.json from the studio project: parts, object assignment, paint areas.
Game frame: x = left, y = up, z = forward; every vertex is relative to its part's origin; a part's position is relative to its parent."""
import collections, json, math, os, struct, sys
import bpy
import bmesh
from mathutils import Matrix, Vector

MAX_BYTES = 16 << 20
GEOM = {"MESH", "CURVE", "SURFACE", "FONT", "META"}
FWD = {"NEG_Y": (0, -1, 0), "POS_Y": (0, 1, 0), "NEG_X": (-1, 0, 0), "POS_X": (1, 0, 0)}
UP = Vector((0, 0, 1))

proj_path, outdir, name = sys.argv[sys.argv.index("--") + 1:][:3]
P = json.load(open(proj_path))
src, ex = P.get("source", {}), P.get("export", {})
fwd = Vector(FWD[src.get("forward", "NEG_Y")])
left = UP.cross(fwd)
K = float(src.get("scale", 1.0))
MAX_TRIS = int(ex.get("max_tris", 0) or 0)
AUTO_FIT = ex.get("auto_fit", True)
SMOOTH = math.radians(float(ex.get("smooth_angle", 40)))
APPLY_MOD = ex.get("apply_modifiers", True)
notes, warnings, errors = [], [], []


def G(v):
    return (v.dot(left), v.z, v.dot(fwd))


def from_game(g):
    return left * g[0] + UP * g[1] + fwd * g[2]


SHIFT = from_game(src.get("shift", [0, 0, 0]))


def own(p, g):
    """A way in the game's axes, in part p's own."""
    return tuple(sum(a * b for a, b in zip(ax, g)) for ax in p.turn) if p is not None and p.turn else tuple(g)


def turn_in_parent(p):
    """Part p's turn in its parent's axes as a quaternion x, y, z, w."""
    cols = [own(p.parent, ax) for ax in (p.turn or ((1, 0, 0), (0, 1, 0), (0, 0, 1)))]
    q = Matrix(cols).transposed().to_quaternion().normalized()
    return (q.x, q.y, q.z, q.w)


def clean(raw, what):
    s = "".join(c if 32 <= ord(c) < 127 else "_" for c in raw).strip() or "unnamed"
    if len(s) > 31:
        warnings.append("%s '%s' is longer than 31 characters; shortened" % (what, s))
        s = s[:31]
    return s


class Part:
    pass


parts = []
for i, d in enumerate(P["parts"]):
    p = Part()
    p.name = clean(d["name"], "Part")
    p.pname = d.get("parent")
    p.origin = from_game(d.get("origin", [0, 0, 0]))
    p.turn = d.get("turn")  # its own x, y and z in the game's axes (a ram half, laid along its line), or None: unturned
    p.wheel = bool(d.get("wheel"))
    p.keep = bool(d.get("keep")) or p.wheel
    p.radius, p.width = float(d.get("wheel_radius", 0)), float(d.get("wheel_width", 0))
    p.verts, p.faces, p.fnor, p.fareas, p.tris, p.parent = [], [], [], [], [], None
    parts.append(p)
if not parts:
    sys.exit("no parts in the project")
byname = {p.name: p for p in parts}
if len(byname) != len(parts):
    errors.append("two parts have the same name")
root = parts[0]
for p in parts[1:]:
    p.parent = None if p.wheel else (byname.get(clean(p.pname, "Part")) if p.pname else root) or root
kids = collections.defaultdict(list)
for p in parts[1:]:
    kids[id(p.parent) if p.parent else None].append(p)
ordered = []


def walk(p):
    ordered.append(p)
    for c in kids[id(p)]:
        walk(c)


walk(root)
for w in kids[None]:
    walk(w)
parts = ordered
for p in parts:
    if p.wheel:
        for c in kids[id(p)]:
            errors.append("wheel part '%s' has a child part '%s'. A wheel must stand alone." % (p.name, c.name))

areas_map = P.get("areas", {})
slots_map = P.get("slots", {})
colors_map = P.get("colors", {})   # material name -> [r, g, b] the user set in the editor
SLOTS = ["paint", "trim", "rubber", "steel", "dark", "glass", "lamp", "beacon", "bark", "leaf", "baked", "mirror"]
VCOL = ex.get("vertex_colors", "fixed")   # fixed: colour under every slot except a paint area; all: under areas too; none: white
FIX_WIND = ex.get("fix_winding", True)
fixed_n = [0]
kinds, kind_ix = [], {}
kind_rgb = {}


def mat_color(m):
    if m is None:
        return (0.5, 0.5, 0.5)
    c = tuple(m.diffuse_color[:3])
    nt = getattr(m, "node_tree", None)
    if nt:
        for n in nt.nodes:
            if n.type == "BSDF_PRINCIPLED":
                s = n.inputs["Base Color"]
                if not s.is_linked:
                    c = tuple(s.default_value[:3])
                break
    sr = lambda u: 12.92 * u if u <= 0.0031308 else 1.055 * (u ** (1 / 2.4)) - 0.055
    return tuple(round(max(0.0, min(1.0, sr(u))), 3) for u in c)


def area_index(mat, cache):
    """Index into `kinds`: (slot number, paint area or None, rgba bytes) of a material."""
    key = mat.name if mat else "<none>"
    if key in cache:
        return cache[key]
    slot = slots_map.get(key) or "paint"
    if slot not in SLOTS or slot in ("bark", "leaf"):
        errors.append("material '%s' has slot '%s': a machine's slots are paint, trim, rubber, steel, dark, glass, lamp, beacon, baked, mirror" % (key, slot))
        slot = "paint"
    area = (areas_map.get(key) or "").strip()
    if area:
        area = clean(area, "Paint area")
    rgb = tuple(colors_map[key]) if key in colors_map else mat_color(mat)
    if VCOL == "none" or (area and VCOL == "fixed"):
        rgba = (255, 255, 255, 255)
    else:
        rgba = tuple(int(round(c * 255)) for c in rgb) + (255,)
    k = (SLOTS.index(slot), area or None, rgba)
    if k not in kind_ix:
        kind_ix[k] = len(kinds)
        kinds.append(k)
    cache[key] = kind_ix[k]
    kind_rgb[kind_ix[k]] = rgb
    return cache[key]


assign = P.get("assign", {})
dg = bpy.context.evaluated_depsgraph_get()
cache, used = {}, collections.Counter()
for o in bpy.context.scene.objects:
    if o.type not in GEOM:
        continue
    a = assign.get(o.name, {})
    if a.get("exclude"):
        continue
    part = byname.get(clean(a.get("part") or root.name, "Part"), root)
    ev = o.evaluated_get(dg) if APPLY_MOD else o
    try:
        me = ev.to_mesh()
    except RuntimeError:
        me = None
    if me is None or not len(me.polygons):
        if me is not None:
            ev.to_mesh_clear()
        continue
    me.calc_loop_triangles()
    mw = ev.matrix_world
    flip = mw.determinant() < 0
    neg = False
    if FIX_WIND:
        # a closed piece wound inside out has negative volume and draws its far faces (back faces are culled): turn it round, normals with it
        bm = bmesh.new(); bm.from_mesh(me)
        closed = len(bm.edges) > 0 and all(len(e.link_faces) == 2 for e in bm.edges)
        vol = bm.calc_volume(signed=True) * mw.determinant() * K ** 3
        bm.free()
        if closed and vol < -0.0005:
            flip = not flip; neg = True; fixed_n[0] += 1
    nm = mw.to_3x3().inverted_safe().transposed()
    cn = me.corner_normals
    slots = ev.material_slots
    base = len(part.verts)
    for v in me.vertices:
        part.verts.append(tuple(K * (mw @ v.co) + SHIFT - part.origin))
    amap = {}
    for t in me.loop_triangles:
        mi = me.polygons[t.polygon_index].material_index
        mat = slots[mi].material if mi < len(slots) else None
        if mi not in amap:
            amap[mi] = area_index(mat, cache)
        ai = amap[mi]
        used[(ai, mat.name if mat else "<none>")] += 1
        idx = [base + me.loops[l].vertex_index for l in t.loops]
        nr = []
        for l in t.loops:
            n = nm @ Vector(cn[l].vector)
            n.normalize()
            if neg:
                n = -n
            nr.append(tuple(n))
        if flip:
            idx.reverse()
            nr.reverse()
        part.faces.append(tuple(idx))
        part.fnor.append(nr)
        part.fareas.append(ai)
    ev.to_mesh_clear()


if fixed_n[0]:
    notes.append("Turned %d closed object(s) that were wound inside out (negative volume) the right way round: the game culls back faces" % fixed_n[0])


def tris_of(part, ratio):
    n_in = len(part.faces)
    if not n_in:
        return []
    decimate = ratio < 0.999 and not part.keep and n_in > 12
    if not decimate:
        return [([Vector(part.verts[i]) for i in f], [Vector(n) for n in nr], a) for f, nr, a in zip(part.faces, part.fnor, part.fareas)]
    me = bpy.data.meshes.new("dt_tmp")
    ob = None
    try:
        me.from_pydata(part.verts, [], part.faces)
        me.update()
        dummy = bpy.data.materials.get("dt_tmp_dummy") or bpy.data.materials.new("dt_tmp_dummy")
        for _ in kinds:
            me.materials.append(dummy)
        if len(me.polygons) == len(part.fareas):
            me.polygons.foreach_set("material_index", part.fareas)
        ob = bpy.data.objects.new("dt_tmp", me)
        bpy.context.scene.collection.objects.link(ob)
        md = ob.modifiers.new("dec", "DECIMATE")
        md.decimate_type = "COLLAPSE"
        md.ratio = max(0.02, min(1.0, ratio))
        md.use_collapse_triangulate = True
        bpy.context.view_layer.update()
        m2 = bpy.data.meshes.new_from_object(ob.evaluated_get(bpy.context.evaluated_depsgraph_get()))
        m2.calc_loop_triangles()
        m2.set_sharp_from_angle(angle=SMOOTH)
        cn = m2.corner_normals
        out = []
        for t in m2.loop_triangles:
            a = m2.polygons[t.polygon_index].material_index
            out.append(([Vector(m2.vertices[m2.loops[l].vertex_index].co) for l in t.loops], [Vector(cn[l].vector) for l in t.loops], a))
        bpy.data.meshes.remove(m2)
        return out
    finally:
        if ob is not None:
            bpy.data.objects.remove(ob)
        bpy.data.meshes.remove(me)


final_areas, bbox = [], {}


def pack(ratio):
    global final_areas
    for p in parts:
        p.tris = tris_of(p, ratio)
    if not any(p.tris for p in parts):
        raise SystemExit("Nothing to export: no mesh objects are assigned to a part")
    named = sorted({kinds[a][1] for p in parts for _, _, a in p.tris if kinds[a][1]})
    if len(named) > 32:
        raise SystemExit("%d paint areas, the game takes at most 32: give several materials the same paint area" % len(named))
    final_areas = named
    vb, ib, prims, vt, it = bytearray(), bytearray(), [], 0, 0
    q = lambda v, sc: tuple(round(x * sc) for x in v)
    mirror = 0
    for pi, p in enumerate(parts):
        by_kind = collections.defaultdict(list)
        for pos, nor, a in p.tris:
            by_kind[a].append((pos, nor))
        mn, mx = [1e9] * 3, [-1e9] * 3
        for kind, tris in sorted(by_kind.items()):
            slot, area, rgba = kinds[kind]
            col = struct.unpack("<I", bytes(rgba))[0]
            table, local, start, b0 = {}, [], it, vt
            for pos, nor in tris:
                for pp, nn in zip(pos, nor):
                    gp, gn = own(p, G(pp)), own(p, G(nn))
                    ln = math.sqrt(sum(x * x for x in gn)) or 1.0
                    gn = tuple(x / ln for x in gn)
                    key = (q(gp, 20000), q(gn, 500))
                    if key not in table:
                        table[key] = len(table)
                        vb += struct.pack("<6fI", *gp, *gn, col)
                        for i in range(3):
                            mn[i], mx[i] = min(mn[i], gp[i]), max(mx[i], gp[i])
                    local.append(table[key])
            ib += struct.pack("<%dI" % len(local), *local)
            vt += len(table)
            it += len(local)
            if slot == 11:
                mirror += len(local) // 3
            prims.append((pi, slot, start, len(local), b0, named.index(area) if area else 0xFFFFFFFF))
        bbox[p.name] = [mn, mx] if mn[0] < 1e8 else None
    if len(parts) > 1024 or len(prims) > 2048:
        raise SystemExit("%d parts and %d primitives: the game takes at most 1024 and 2048" % (len(parts), len(prims)))
    if mirror > 4096:
        raise SystemExit("%d triangles in the mirror slot: at most 4096" % mirror)
    pb = bytearray()
    for p in parts:
        pb += p.name.encode("ascii").ljust(32, b"\0")
        pb += struct.pack("<i", parts.index(p.parent) if p.parent else -1)
        rel = p.origin - (p.parent.origin if p.parent else Vector((0, 0, 0)))
        pb += struct.pack("<7f", *own(p.parent, G(rel)), *turn_in_parent(p))
    prim_blob = b"".join(struct.pack("<5I", *x[:5]) for x in prims)
    area_blob = b""
    if named:
        area_blob = struct.pack("<I", len(named)) + b"".join(n.encode("ascii").ljust(32, b"\0") for n in named)
        area_blob += b"".join(struct.pack("<I", x[5]) for x in prims)
    hdr = b"DIGM" + struct.pack("<5I", 4 if named else 2, len(parts), len(prims), vt, it)
    return hdr + bytes(pb) + prim_blob + bytes(vb) + bytes(ib) + area_blob


MODE = sys.argv[sys.argv.index("--") + 1:][3] if len(sys.argv[sys.argv.index("--") + 1:]) > 3 else "mesh"
SLOT_NAMES = SLOTS


def build_glb():
    """The model as the developers' GLB (tools/mod_build.py's input): named nodes in the item's frame (x left, y up, z forward, metres), no scale
    or matrix, indexed triangles with normals and COLOR_0 under a material named `slot` or `slot:area`. Uses the triangles `pack()` last made."""
    blob = bytearray()
    views, accessors, materials, meshes, nodes = [], [], [], [], []
    mat_ix = {}

    def add(data, comp, typ, count, target=None, normalized=False, minmax=None):
        while len(blob) % 4:
            blob.append(0)
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data), **({"target": target} if target else {})})
        blob.extend(data)
        acc = {"bufferView": len(views) - 1, "componentType": comp, "count": count, "type": typ}
        if normalized:
            acc["normalized"] = True
        if minmax:
            acc["min"], acc["max"] = minmax
        accessors.append(acc)
        return len(accessors) - 1

    def material(slot, area, rgb):
        nm = SLOT_NAMES[slot] + (":" + area if area else "")
        if nm not in mat_ix:
            mat_ix[nm] = len(materials)
            materials.append({"name": nm, "pbrMetallicRoughness": {"baseColorFactor": [rgb[0], rgb[1], rgb[2], 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.8}})
        return mat_ix[nm]

    q = lambda v, sc: tuple(round(x * sc) for x in v)
    node_of = {}
    for p in parts:
        by_kind = collections.defaultdict(list)
        for pos, nor, a in p.tris:
            by_kind[a].append((pos, nor))
        prims = []
        for kind, tris in sorted(by_kind.items()):
            slot, area, rgba = kinds[kind]
            table, pv, nv, cv, idx = {}, [], [], [], []
            for pos, nor in tris:
                for pp, nn in zip(pos, nor):
                    gp, gn = own(p, G(pp)), own(p, G(nn))
                    ln = math.sqrt(sum(x * x for x in gn)) or 1.0
                    gn = tuple(x / ln for x in gn)
                    key = (q(gp, 20000), q(gn, 500))
                    if key not in table:
                        table[key] = len(table)
                        pv.append(gp); nv.append(gn); cv.append(rgba)
                    idx.append(table[key])
            mn = [min(v[i] for v in pv) for i in range(3)]
            mx = [max(v[i] for v in pv) for i in range(3)]
            a_pos = add(struct.pack("<%df" % (3 * len(pv)), *[c for v in pv for c in v]), 5126, "VEC3", len(pv), 34962, minmax=(mn, mx))
            a_nor = add(struct.pack("<%df" % (3 * len(nv)), *[c for v in nv for c in v]), 5126, "VEC3", len(nv), 34962)
            a_col = add(bytes([c for v in cv for c in v]), 5121, "VEC4", len(cv), 34962, normalized=True)
            a_idx = add(struct.pack("<%dI" % len(idx), *idx), 5125, "SCALAR", len(idx), 34963)
            prims.append({"attributes": {"POSITION": a_pos, "NORMAL": a_nor, "COLOR_0": a_col}, "indices": a_idx, "material": material(slot, area, [c / 255.0 for c in rgba[:3]]), "mode": 4})
        node = {"name": p.name}
        if p.parent is not None:
            rel = p.origin - p.parent.origin
            node["translation"] = [round(c, 6) for c in own(p.parent, G(rel))]
        else:
            node["translation"] = [round(c, 6) for c in G(p.origin)]
        if p.turn or (p.parent is not None and p.parent.turn):
            node["rotation"] = list(turn_in_parent(p))
        if prims:
            meshes.append({"name": p.name, "primitives": prims})
            node["mesh"] = len(meshes) - 1
        node_of[id(p)] = len(nodes)
        nodes.append(node)
    for p in parts:
        if p.parent is not None:
            nodes[node_of[id(p.parent)]].setdefault("children", []).append(node_of[id(p)])
    # marks: empty nodes the item's rows look for by name (<part>_axis, <part>_tip, a driver's <part>_<mark>)
    by_name = {p.name: p for p in parts}
    for m in P.get("marks", []):
        par = by_name.get(clean(m.get("parent", ""), "Mark parent"))
        if par is None:
            warnings.append("mark '%s' names no part '%s'; left out" % (m.get("name"), m.get("parent")))
            continue
        gpar = G(par.origin)
        nodes.append({"name": clean(m["name"], "Mark"), "translation": [round(c, 6) for c in own(par, [a - b for a, b in zip(m.get("at", [0, 0, 0]), gpar)])]})
        nodes[node_of[id(par)]].setdefault("children", []).append(len(nodes) - 1)
    roots = [node_of[id(p)] for p in parts if p.parent is None]
    doc = {"asset": {"version": "2.0", "generator": "Dirt Town Vehicle Studio"}, "scene": 0, "scenes": [{"nodes": roots}], "nodes": nodes, "meshes": meshes,
           "materials": materials, "accessors": accessors, "bufferViews": views, "buffers": [{"byteLength": len(blob)}]}
    js = json.dumps(doc, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    bn = bytes(blob) + b"\0" * (-len(blob) % 4)
    return b"glTF" + struct.pack("<II", 2, 12 + 8 + len(js) + 8 + len(bn)) + struct.pack("<I4s", len(js), b"JSON") + js + struct.pack("<I4s", len(bn), b"BIN\0") + bn


total = sum(len(p.faces) for p in parts)
fixed = sum(len(p.faces) for p in parts if p.keep)
free = total - fixed
ratio = 1.0
if MAX_TRIS and total > MAX_TRIS and free > 0:
    ratio = max(0.02, (MAX_TRIS - fixed) / free)
blob = pack(ratio)
tries = 0
while len(blob) > MAX_BYTES and AUTO_FIT and tries < 8 and free > 0:
    ratio = max(0.02, ratio * 0.92 * MAX_BYTES / len(blob))
    blob = pack(ratio)
    tries += 1
if ratio < 0.999:
    notes.append("Triangles reduced to %d%% on parts that allow it" % round(ratio * 100))
for p in parts:
    if p.wheel and not p.faces:
        errors.append("wheel part '%s' has no geometry assigned to it" % p.name)
os.makedirs(outdir, exist_ok=True)
if not errors:
    if MODE == "glb":
        open(os.path.join(outdir, name + ".glb"), "wb").write(build_glb())
    else:
        open(os.path.join(outdir, name + ".mesh"), "wb").write(blob)
use = collections.Counter()
for p in parts:
    for _, _, a in p.tris:
        use[a] += 1
rgb = {}
for an in final_areas:
    best = max((k for k in range(len(kinds)) if kinds[k][1] == an), key=lambda k: use[k])
    rgb[an] = kind_rgb[best]
rep = {"mesh": name + ".mesh", "mode": MODE, "bytes": len(blob), "ratio": ratio, "notes": notes, "warnings": warnings, "errors": errors,
       "paint": {an: list(rgb[an]) for an in final_areas}, "bbox": bbox,
       "parts": [{"name": p.name, "parent": p.parent.name if p.parent else None, "triangles": len(p.tris), "wheel": p.wheel} for p in parts]}
json.dump(rep, open(os.path.join(outdir, name + "_report.json"), "w"), indent=1)
print("DTRESULT " + json.dumps({"ok": not errors, "bytes": len(blob), "notes": notes, "warnings": warnings, "errors": errors}))
