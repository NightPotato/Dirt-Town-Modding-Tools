"""Run inside Blender (blender -b file.blend --python scan.py -- OUTDIR). Writes OUTDIR/scene.json and OUTDIR/geom.bin for the studio's viewer.
Positions are world space in Blender's frame (the studio turns them into the game frame); modifiers are applied."""
import json, math, os, sys
import bpy
import numpy as np

out = sys.argv[sys.argv.index("--") + 1]
os.makedirs(out, exist_ok=True)
GEOM = {"MESH", "CURVE", "SURFACE", "FONT", "META"}


def srgb(u):
    return 12.92 * u if u <= 0.0031308 else 1.055 * (u ** (1 / 2.4)) - 0.055


def mat_color(m):
    c = tuple(m.diffuse_color[:3])
    nt = getattr(m, "node_tree", None)
    if nt:
        for n in nt.nodes:
            if n.type == "BSDF_PRINCIPLED":
                s = n.inputs["Base Color"]
                if not s.is_linked:
                    c = tuple(s.default_value[:3])
                break
    return [round(max(0.0, min(1.0, srgb(u))), 3) for u in c]


mats, mat_ix = [], {}


def mat_index(m):
    if m is None:
        key = "<none>"
    else:
        key = m.name
    if key not in mat_ix:
        mat_ix[key] = len(mats)
        area = ""
        if m is not None:
            area = str(m.get("dt_paint_area", "") or "")
        mats.append({"name": key, "color": mat_color(m) if m else [0.5, 0.5, 0.5], "area": area})
    return mat_ix[key]


def hidden(o):
    # as Blender shows it: the object itself hidden in the viewport. A hidden parent does not hide its children in Blender, so it does not here.
    return bool(o.hide_viewport or not o.visible_get())


def chain(o):
    """Names an object hangs from, nearest first: its own bone, then each ancestor object and that one's bone (so a rig's parts can be told by name)."""
    out = []
    if o.parent_type == "BONE" and o.parent_bone:
        out.append(o.parent_bone)
    p = o.parent
    while p is not None:
        out.append(p.name)
        if p.parent_type == "BONE" and p.parent_bone:
            out.append(p.parent_bone)
        p = p.parent
    return out


def hidden_by_parent(o):
    p = o.parent
    while p is not None:
        if p.hide_viewport or not p.visible_get():
            return True
        p = p.parent
    return False


dg = bpy.context.evaluated_depsgraph_get()
blob = bytearray()
objs, empties = [], []
for o in bpy.context.scene.objects:
    if o.type == "EMPTY":
        d = {"name": o.name, "parent": o.parent.name if o.parent else None, "loc": list(o.matrix_world.translation), "hidden": hidden(o)}
        for k in ("is_part", "part_name", "is_wheel", "keep_detail", "wheel_radius", "wheel_width"):
            try:
                v = o.dt_part[k] if hasattr(o, "dt_part") else o.get("dt_part", {}).get(k)
            except Exception:
                v = None
            if v is not None:
                d[k] = v
        empties.append(d)
        continue
    if o.type not in GEOM:
        continue
    ev = o.evaluated_get(dg)
    try:
        me = ev.to_mesh()
    except RuntimeError:
        me = None
    if me is None or not len(me.polygons):
        if me is not None:
            ev.to_mesh_clear()
        continue
    me.calc_loop_triangles()
    nt = len(me.loop_triangles)
    nv = len(me.vertices)
    v = np.empty(nv * 3, np.float32)
    me.vertices.foreach_get("co", v)
    mw = np.array(ev.matrix_world, dtype=np.float64)
    w = (v.reshape(-1, 3).astype(np.float64) @ mw[:3, :3].T + mw[:3, 3]).astype(np.float32)
    tri = np.empty(nt * 3, np.int32)
    me.loop_triangles.foreach_get("vertices", tri)
    pidx = np.empty(nt, np.int32)
    me.loop_triangles.foreach_get("polygon_index", pidx)
    pm = np.empty(len(me.polygons), np.int32)
    me.polygons.foreach_get("material_index", pm)
    tm = pm[pidx]
    slots = ev.material_slots
    gmap = {}
    for s in np.unique(tm):
        mm = slots[s].material if s < len(slots) else None
        gmap[int(s)] = mat_index(mm)
    order = np.argsort(tm, kind="stable")
    tri = tri.reshape(-1, 3)[order].reshape(-1)
    tm = tm[order]
    groups = []
    for s in np.unique(tm):
        n = int((tm == s).sum())
        start = int(np.searchsorted(tm, s)) * 3
        groups.append([start, n * 3, gmap[int(s)]])
    voff = len(blob)
    blob += w.tobytes()
    ioff = len(blob)
    blob += tri.astype(np.uint32).tobytes()
    ev.to_mesh_clear()
    mn, mx = w.min(axis=0).tolist(), w.max(axis=0).tolist()
    objs.append({"name": o.name, "type": o.type, "parent": o.parent.name if o.parent else None, "hidden": hidden(o), "hidden_by_parent": hidden_by_parent(o), "chain": chain(o), "v": [voff, nv], "i": [ioff, nt * 3],
                 "groups": groups, "bbox": [mn, mx], "origin": list(o.matrix_world.translation),
                 "collections": [c.name for c in o.users_collection]})
json.dump({"frame": "blender", "objects": objs, "materials": mats, "empties": empties, "unit_scale": bpy.context.scene.unit_settings.scale_length,
           "blender": bpy.app.version_string}, open(os.path.join(out, "scene.json"), "w"))
open(os.path.join(out, "geom.bin"), "wb").write(bytes(blob))
print("DTRESULT " + json.dumps({"objects": len(objs), "materials": len(mats), "bytes": len(blob)}))
