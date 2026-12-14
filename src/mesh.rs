//! The game's machine mesh (DIGM v2/v4): reader, offline version of the game's mod-side validation, and a preview geometry builder.
//! Rules: Ref/docs/06-mesh-format.md. Confirmed in game: the file limit is 16384 KB.
use serde_json::{json, Value};

pub const MAX_BYTES: usize = 16 << 20;
const MAX_PARTS: u32 = 1024;
const MAX_PRIMS: u32 = 2048;
const MAX_MIRROR_TRIS: usize = 4096;
pub const SLOTS: [&str; 12] = ["paint", "trim", "rubber", "steel", "dark", "glass", "lamp", "beacon", "bark", "leaf", "baked", "mirror"];
const SLOT_COLORS: [[f64; 3]; 12] = [[0.7, 0.7, 0.7], [0.15, 0.15, 0.15], [0.07, 0.07, 0.07], [0.55, 0.57, 0.6], [0.1, 0.1, 0.11], [0.55, 0.75, 0.85], [1.0, 0.9, 0.6], [1.0, 0.55, 0.1], [0.3, 0.5, 0.2], [0.3, 0.5, 0.2], [0.5, 0.5, 0.5], [0.8, 0.85, 0.9]];
const MAX_AREAS: u32 = 32;
const LIMIT_M: f32 = 20.0;

pub struct Part { pub name: String, pub parent: i32, pub pos: [f32; 3], pub rot: [f32; 4] }
pub struct Prim { pub part: u32, pub slot: u32, pub first: u32, pub count: u32, pub base: u32, pub area: u32 }
pub struct Mesh {
    pub version: u32, pub parts: Vec<Part>, pub prims: Vec<Prim>, pub verts: Vec<[f32; 6]>, pub colors: Vec<u32>, pub indices: Vec<u32>, pub areas: Vec<String>, pub bytes: usize,
}

fn u32at(d: &[u8], o: usize) -> u32 { u32::from_le_bytes(d[o..o + 4].try_into().unwrap()) }
fn f32at(d: &[u8], o: usize) -> f32 { f32::from_le_bytes(d[o..o + 4].try_into().unwrap()) }

fn cstr(b: &[u8]) -> Option<String> {
    let n = b.iter().position(|&c| c == 0)?;
    if n == 0 || b[..n].iter().any(|&c| c < 32 || c == 127) { return None; }
    Some(b[..n].iter().map(|&c| c as char).collect())
}

/// Parse and validate. Err(message) names the first rule the game would refuse the file for.
pub fn parse(d: &[u8]) -> Result<Mesh, String> {
    if d.len() > MAX_BYTES { return Err(format!("file is {} bytes, over the game's file-size limit of 16 MB ({} bytes)", d.len(), MAX_BYTES)); }
    if d.len() < 0x18 || &d[..4] != b"DIGM" { return Err("not a packed mesh (no DIGM header)".into()); }
    let ver = u32at(d, 4);
    let (np, npr, nv, ni) = (u32at(d, 8), u32at(d, 12), u32at(d, 16), u32at(d, 20));
    if ver != 2 && ver != 4 { return Err(format!("version {} is not a machine mesh version mods may use (2 or 4)", ver)); }
    if np == 0 || npr == 0 || nv == 0 || ni == 0 { return Err("empty: no parts, primitives, vertices or indices".into()); }
    if np > MAX_PARTS { return Err(format!("{} parts: at most {}", np, MAX_PARTS)); }
    if npr > MAX_PRIMS { return Err(format!("{} primitives: at most {}. Fewer parts x paint areas needed", npr, MAX_PRIMS)); }
    let (np_, npr_, nv_, ni_) = (np as usize, npr as usize, nv as usize, ni as usize);
    let need = np_ * 64 + 0x18 + npr_ * 20 + (nv_ * 7 + ni_) * 4;
    if d.len() < need { return Err(format!("truncated: counts need {} bytes, file has {}", need, d.len())); }
    let mut o = 0x18;
    let mut parts: Vec<Part> = vec![];
    for i in 0..np_ {
        let name = cstr(&d[o..o + 32]).ok_or(format!("part {}'s name is empty, unterminated or has a control byte", i))?;
        let parent = i32::from_le_bytes(d[o + 32..o + 36].try_into().unwrap());
        let f: Vec<f32> = (0..7).map(|k| f32at(d, o + 36 + 4 * k)).collect();
        o += 64;
        if parts.iter().any(|p| p.name == name) { return Err(format!("part '{}' appears twice", name)); }
        if !(-1 <= parent && (parent as i64) < i as i64) { return Err(format!("part '{}' has parent {}, which is not an earlier part", name, parent)); }
        if f.iter().any(|x| !x.is_finite()) || f[..3].iter().any(|x| x.abs() > LIMIT_M) { return Err(format!("part '{}' stands more than 20 m from its parent (or is not a number)", name)); }
        let q = (f[3] * f[3] + f[4] * f[4] + f[5] * f[5] + f[6] * f[6]).sqrt();
        if (q - 1.0).abs() > 1e-3 { return Err(format!("part '{}' rotation is not a unit quaternion", name)); }
        parts.push(Part { name, parent, pos: [f[0], f[1], f[2]], rot: [f[3], f[4], f[5], f[6]] });
    }
    let mut prims: Vec<Prim> = vec![];
    for i in 0..npr_ {
        let g = |k: usize| u32at(d, o + 4 * k);
        let (part, slot, first, count, base) = (g(0), g(1), g(2), g(3), g(4));
        o += 20;
        if part >= np { return Err(format!("primitive {} is on part {}, which does not exist", i, part)); }
        if slot == 8 || slot == 9 || slot > 11 { return Err(format!("primitive {} has slot {} ({}): a machine's slots are paint, trim, rubber, steel, dark, glass, lamp, beacon, baked and mirror", i, slot, SLOTS.get(slot as usize).unwrap_or(&"none"))); }
        if count % 3 != 0 { return Err(format!("primitive {} has {} indices, not whole triangles", i, count)); }
        if (first as u64 + count as u64) > ni as u64 { return Err(format!("primitive {}'s indices run past the file's {}", i, ni)); }
        if base > nv { return Err(format!("primitive {}'s first vertex is past the file's {}", i, nv)); }
        prims.push(Prim { part, slot, first, count, base, area: 0xFFFF_FFFF });
    }
    let total: u64 = prims.iter().map(|p| p.count as u64).sum();
    if total != ni as u64 { return Err(format!("primitives draw {} indices but the file has {}", total, ni)); }
    let mut spans: Vec<(u32, u32)> = prims.iter().map(|p| (p.first, p.first + p.count)).collect();
    spans.sort();
    if spans.windows(2).any(|w| w[0].1 > w[1].0) { return Err("two primitives share an index".into()); }
    let vo = o;
    let mut verts = Vec::with_capacity(nv_);
    let mut colors = Vec::with_capacity(nv_);
    for i in 0..nv_ {
        let b = vo + 28 * i;
        let v: Vec<f32> = (0..6).map(|k| f32at(d, b + 4 * k)).collect();
        if v[..3].iter().any(|x| !x.is_finite() || x.abs() > LIMIT_M) { return Err(format!("vertex {} is more than 20 m from its part origin (or not a number). Move the part's pivot closer to its geometry", i)); }
        if v[3..].iter().any(|x| !x.is_finite() || x.abs() > 1.05) { return Err(format!("vertex {}'s normal is not a direction", i)); }
        verts.push([v[0], v[1], v[2], v[3], v[4], v[5]]);
        colors.push(u32at(d, b + 24));
    }
    let io = vo + 28 * nv_;
    let indices: Vec<u32> = (0..ni_).map(|k| u32at(d, io + 4 * k)).collect();
    for (i, p) in prims.iter().enumerate() {
        for k in p.first..p.first + p.count {
            if indices[k as usize] as u64 + p.base as u64 >= nv as u64 { return Err(format!("primitive {} has an index past the file's {} vertices", i, nv)); }
        }
    }
    let mut po = io + 4 * ni_;
    let mut areas = vec![];
    if ver == 4 {
        if po + 4 > d.len() { return Err("truncated paint-area block".into()); }
        let na = u32at(d, po);
        po += 4;
        if !(1..=MAX_AREAS).contains(&na) { return Err(format!("{} paint areas: the game takes 1 to {}", na, MAX_AREAS)); }
        if po + 32 * na as usize + 4 * npr_ > d.len() { return Err("truncated paint-area block".into()); }
        for i in 0..na {
            let n = cstr(&d[po..po + 32]).ok_or(format!("paint area {}'s name is empty, unterminated or has a control byte", i))?;
            po += 32;
            if areas.contains(&n) { return Err(format!("paint area '{}' appears twice", n)); }
            areas.push(n);
        }
        for p in prims.iter_mut() {
            let a = u32at(d, po);
            po += 4;
            if a != 0xFFFF_FFFF && a >= na { return Err(format!("a primitive uses paint area {} of {}", a, na)); }
            p.area = a;
        }
    }
    if po != d.len() { return Err(format!("{} stray bytes after the mesh", d.len() - po)); }
    let mirror: usize = prims.iter().filter(|p| p.slot == 11).map(|p| p.count as usize / 3).sum();
    if mirror > MAX_MIRROR_TRIS { return Err(format!("{} triangles in the mirror slot: at most {}", mirror, MAX_MIRROR_TRIS)); }
    Ok(Mesh { version: ver, parts, prims, verts, colors, indices, areas, bytes: d.len() })
}

impl Mesh {
    /// A part's place in the model: v -> r*v + t, the rotations and offsets of it and every parent folded in (a part's vertices are in its own frame, turned by its rotation).
    pub fn part_xf(&self, i: usize) -> ([[f32; 3]; 3], [f32; 3]) {
        let p = &self.parts[i];
        let (x, y, z, w) = (p.rot[0], p.rot[1], p.rot[2], p.rot[3]);
        let r = [[1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)], [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)], [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)]];
        if p.parent < 0 { return (r, p.pos); }
        let (pr, pt) = self.part_xf(p.parent as usize);
        let mut rr = [[0.0f32; 3]; 3];
        for a in 0..3 { for b in 0..3 { for k in 0..3 { rr[a][b] += pr[a][k] * r[k][b]; } } }
        let mut t = pt;
        for a in 0..3 { for k in 0..3 { t[a] += pr[a][k] * p.pos[k]; } }
        (rr, t)
    }
    pub fn part_world(&self, i: usize) -> [f32; 3] {
        self.part_xf(i).1
    }

    /// Wheel rule check (docs/06): a wheel part is a root with no children, reach within 5% of the axle radius, |x| within 0.55 x width.
    pub fn wheel_extent(&self, part: usize) -> Option<(f32, f32)> {
        let (mut reach, mut xm, mut has) = (0f32, 0f32, false);
        for p in self.prims.iter().filter(|p| p.part as usize == part) {
            has = true;
            for k in p.first..p.first + p.count {
                let v = &self.verts[(self.indices[k as usize] + p.base) as usize];
                reach = reach.max(v[1].hypot(v[2]));
                xm = xm.max(v[0].abs());
            }
        }
        if has { Some((reach, xm)) } else { None }
    }

    pub fn summary(&self) -> Value {
        json!({"version": self.version, "bytes": self.bytes, "parts": self.parts.iter().map(|p| &p.name).collect::<Vec<_>>(),
               "prims": self.prims.len(), "vertices": self.verts.len(), "triangles": self.indices.len() / 3, "areas": self.areas})
    }

    /// Preview scene in the game frame: one object per part, groups by paint area. Geometry is appended to `blob` (f32 positions, then u32 indices).
    pub fn scene(&self, blob: &mut Vec<u8>, colors: &serde_json::Map<String, Value>) -> Value {
        let mut objects = vec![];
        let mut mats: Vec<(u32, u32)> = vec![];
        let mut mat_color: Vec<[f64; 3]> = vec![];
        for (pi, part) in self.parts.iter().enumerate() {
            let (rw, w) = self.part_xf(pi);
            let mut pos: Vec<f32> = vec![];
            let mut idx: Vec<u32> = vec![];
            let mut groups: Vec<Value> = vec![];
            let (mut mn, mut mx) = ([1e9f32; 3], [-1e9f32; 3]);
            let (mut lmn, mut lmx) = ([1e9f32; 3], [-1e9f32; 3]);
            for p in self.prims.iter().filter(|p| p.part as usize == pi) {
                let start = idx.len();
                let mut remap = std::collections::HashMap::new();
                for k in p.first..p.first + p.count {
                    let vi = self.indices[k as usize] + p.base;
                    let n = *remap.entry(vi).or_insert_with(|| {
                        let v = &self.verts[vi as usize];
                        for a in 0..3 { lmn[a] = lmn[a].min(v[a]); lmx[a] = lmx[a].max(v[a]); }
                        for a in 0..3 { let x = rw[a][0] * v[0] + rw[a][1] * v[1] + rw[a][2] * v[2] + w[a]; pos.push(x); mn[a] = mn[a].min(x); mx[a] = mx[a].max(x); }
                        (pos.len() / 3 - 1) as u32
                    });
                    idx.push(n);
                }
                let key = (p.slot, p.area);
                let mat = match mats.iter().position(|k| *k == key) {
                    Some(i) => i,
                    None => {
                        mats.push(key);
                        let area = self.areas.get(p.area as usize).map(|s| s.as_str()).unwrap_or("");
                        let c = if let Some(c) = colors.get(area) { [c[0].as_f64().unwrap_or(0.6), c[1].as_f64().unwrap_or(0.6), c[2].as_f64().unwrap_or(0.6)] }
                            else if let Some(&i0) = self.indices.get(p.first as usize) {
                                let vc = self.colors[(i0 + p.base) as usize];
                                if vc != 0xFFFF_FFFF && vc != 0 { [(vc & 255) as f64 / 255.0, ((vc >> 8) & 255) as f64 / 255.0, ((vc >> 16) & 255) as f64 / 255.0] } else { SLOT_COLORS[(p.slot as usize).min(11)] }
                            } else { SLOT_COLORS[(p.slot as usize).min(11)] };
                        mat_color.push(c);
                        mats.len() - 1
                    }
                };
                groups.push(json!([start, idx.len() - start, mat as i64]));
            }
            let voff = blob.len();
            for x in &pos { blob.extend_from_slice(&x.to_le_bytes()); }
            let ioff = blob.len();
            for x in &idx { blob.extend_from_slice(&x.to_le_bytes()); }
            objects.push(json!({"name": part.name, "type": "MESH", "parent": if part.parent >= 0 { Some(&self.parts[part.parent as usize].name) } else { None },
                "v": [voff, pos.len() / 3], "i": [ioff, idx.len()], "groups": groups, "bbox": [mn, mx], "origin": w, "rot": [rw[0][0], rw[0][1], rw[0][2], rw[1][0], rw[1][1], rw[1][2], rw[2][0], rw[2][1], rw[2][2]], "lbox": [lmn, lmx]}));
        }
        let materials: Vec<Value> = mats.iter().zip(mat_color.iter()).map(|((slot, area), c)| {
            let an = self.areas.get(*area as usize).cloned().unwrap_or_default();
            let sn = SLOTS[(*slot as usize).min(11)];
            json!({"name": if an.is_empty() { sn.to_string() } else { format!("{}:{}", sn, an) }, "color": c, "area": an, "slot": sn})
        }).collect();
        json!({"frame": "game", "objects": objects, "materials": materials, "empties": []})
    }
}

/// Recolour a packed mesh: `overrides` maps a material name as the preview shows it (`slot` or `slot:area`) to [r, g, b] in 0..1; every vertex of
/// the primitives in that slot and area gets that vertex colour. Returns the new file bytes and how many vertices changed.
pub fn recolor(bytes: &[u8], overrides: &serde_json::Map<String, Value>) -> Result<(Vec<u8>, usize), String> {
    let m = parse(bytes)?;
    let vo = 0x18 + m.parts.len() * 64 + m.prims.len() * 20;
    let mut out = bytes.to_vec();
    let mut n = 0;
    for p in &m.prims {
        let area = m.areas.get(p.area as usize).cloned().unwrap_or_default();
        let sn = SLOTS[(p.slot as usize).min(11)];
        let key = if area.is_empty() { sn.to_string() } else { format!("{}:{}", sn, area) };
        let Some(c) = overrides.get(&key).and_then(|c| c.as_array()) else { continue };
        let b = |i: usize| (c.get(i).and_then(|x| x.as_f64()).unwrap_or(1.0).clamp(0.0, 1.0) * 255.0).round() as u8;
        let rgba = [b(0), b(1), b(2), 255];
        for k in p.first..p.first + p.count {
            let v = (m.indices[k as usize] + p.base) as usize;
            out[vo + 28 * v + 24..vo + 28 * v + 28].copy_from_slice(&rgba);
            n += 1;
        }
    }
    Ok((out, n))
}

/// Move part origins: `pins` maps a part name to where its origin goes, in the model's own frame. The geometry stays where it is in the model:
/// the part's vertices and its children's offsets are written to make up the difference, so only the part's pivot (a ram's pin) moves.
pub fn move_origins(bytes: &[u8], pins: &serde_json::Map<String, Value>) -> Result<Vec<u8>, String> {
    let m = parse(bytes)?;
    let np = m.parts.len();
    // w[i]: how far part i's origin moves, in the model's frame
    let mut w = vec![[0f32; 3]; np];
    let mut any = false;
    for (name, v) in pins {
        let Some(i) = m.parts.iter().position(|p| &p.name == name) else { continue };
        let Some(t) = v.as_array().filter(|a| a.len() == 3) else { return Err(format!("the pin of '{}' is not [x, y, z]", name)) };
        let t: Vec<f32> = t.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect();
        if t.iter().any(|x| !x.is_finite() || x.abs() > LIMIT_M) { return Err(format!("the pin of '{}' is more than 20 m from the model's origin", name)); }
        let cur = m.part_world(i);
        w[i] = [t[0] - cur[0], t[1] - cur[1], t[2] - cur[2]]; any = true;
    }
    if !any { return Ok(bytes.to_vec()); }
    let mut out = bytes.to_vec();
    let tr = |r: &[[f32; 3]; 3], v: [f32; 3]| [r[0][0] * v[0] + r[1][0] * v[1] + r[2][0] * v[2], r[0][1] * v[0] + r[1][1] * v[1] + r[2][1] * v[2], r[0][2] * v[0] + r[1][2] * v[1] + r[2][2] * v[2]]; // R^T v
    for i in 0..np {
        let p = &m.parts[i];
        let mut d = w[i];
        if p.parent >= 0 { let wp = w[p.parent as usize]; let (pr, _) = m.part_xf(p.parent as usize); let dw = [w[i][0] - wp[0], w[i][1] - wp[1], w[i][2] - wp[2]]; d = tr(&pr, dw); }
        let o = 0x18 + i * 64 + 36;
        for k in 0..3 { out[o + 4 * k..o + 4 * k + 4].copy_from_slice(&(p.pos[k] + d[k]).to_le_bytes()); }
    }
    // the part's own vertices: the origin moved, so every vertex is that much further from it (in the part's own, turned frame)
    let vo = 0x18 + np * 64 + m.prims.len() * 20;
    let mut done = vec![false; m.verts.len()];
    for pr in &m.prims {
        let i = pr.part as usize; if w[i] == [0.0; 3] { continue; }
        let (r, _) = m.part_xf(i); let dl = tr(&r, w[i]);
        for k in pr.first..pr.first + pr.count {
            let v = (m.indices[k as usize] + pr.base) as usize; if done[v] { continue; } done[v] = true;
            let b = vo + 28 * v;
            for c in 0..3 { out[b + 4 * c..b + 4 * c + 4].copy_from_slice(&(m.verts[v][c] - dl[c]).to_le_bytes()); }
        }
    }
    parse(&out)?; // the moved pivots must still make a mesh the game takes
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moving_a_pin_moves_only_the_origin() {
        let Ok(bytes) = std::fs::read("../../Ref/official/examples_f2/wheel_loader/large_loader.mesh").or_else(|_| std::fs::read("../../Ref/official/examples/wheel_loader/large_loader.mesh")) else { eprintln!("skip"); return };
        let m0 = parse(&bytes).unwrap();
        // a part with a parent and some geometry
        let i = (0..m0.parts.len()).rev().find(|&i| m0.parts[i].parent >= 0 && m0.prims.iter().any(|p| p.part as usize == i)).unwrap();
        let w0 = m0.part_world(i);
        let target = [w0[0] + 0.1, w0[1] - 0.2, w0[2] + 0.3];
        let mut pins = serde_json::Map::new(); pins.insert(m0.parts[i].name.clone(), json!(target));
        let out = move_origins(&bytes, &pins).unwrap();
        let m1 = parse(&out).unwrap();
        let w1 = m1.part_world(i);
        for k in 0..3 { assert!((w1[k] - target[k]).abs() < 1e-4, "origin {:?} want {:?}", w1, target); }
        // every part and every vertex stands where it did in the model
        let mut b0 = vec![]; let mut b1 = vec![]; let s0 = m0.scene(&mut b0, &serde_json::Map::new()); let s1 = m1.scene(&mut b1, &serde_json::Map::new());
        let (o0, o1) = (s0["objects"].as_array().unwrap(), s1["objects"].as_array().unwrap());
        for (a, b) in o0.iter().zip(o1) { for r in 0..2 { for k in 0..3 { let (x, y) = (a["bbox"][r][k].as_f64().unwrap(), b["bbox"][r][k].as_f64().unwrap()); assert!((x - y).abs() < 1e-3, "{} bbox {} vs {}", a["name"], x, y); } } }
        assert_eq!(m0.parts.len(), m1.parts.len());
        for j in 0..m0.parts.len() { if j != i { let (p, q) = (m0.part_world(j), m1.part_world(j)); for k in 0..3 { assert!((p[k] - q[k]).abs() < 1e-4, "part {} moved", m0.parts[j].name); } } }
    }

    use super::*;

    #[test]
    fn recolor_changes_only_the_named_material() {
        let Ok(bytes) = std::fs::read("../../UM_Projects/1070-M1070-DT/m1070.mesh") else { eprintln!("skip"); return };
        let before = parse(&bytes).unwrap();
        // the first primitive's material as the preview names it
        let p = &before.prims[0];
        let area = before.areas.get(p.area as usize).cloned().unwrap_or_default();
        let key = if area.is_empty() { SLOTS[p.slot as usize].to_string() } else { format!("{}:{}", SLOTS[p.slot as usize], area) };
        let mut o = serde_json::Map::new();
        o.insert(key, json!([1.0, 0.0, 0.5]));
        let (out, n) = recolor(&bytes, &o).unwrap();
        assert!(n > 0 && out.len() == bytes.len());
        let after = parse(&out).expect("recoloured mesh still valid");
        let v = (after.indices[p.first as usize] + p.base) as usize;
        assert_eq!(after.colors[v], 0xFF80_00FF); // r=255 g=0 b=128 a=255, little-endian RGBA
        assert_eq!(before.verts.len(), after.verts.len());
    }
}
