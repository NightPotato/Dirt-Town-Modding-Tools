//! A mod's far copies, in Rust: the lighter versions of a packed `.mesh` the game draws when the machine is far away and in the sun's shadows (the
//! developers' `tools/mod_coarse.py`, which needs `uv`, Python and a C++ compiler on the user's machine; this needs none of them). For each primitive of the
//! mesh it writes two shorter triangle lists over the primitive's own vertices, simplified to within 10 mm and 50 mm, in the `.coarse` format the game reads
//! (`DIGC`, tied to the exact bytes of the mesh by a hash, at most 8 MB).
//!
//! It follows the developers' tool step by step (weld, simplify with attributes, a shading guard that tightens a part whose simplified faces would shade as a
//! ramp, the sloppy run for the 50 mm level, vertex-cache order) and uses the same simplifier library (meshoptimizer), but not the same Python array code, so a far copy
//! is equivalent in kind and size, not guaranteed to be byte for byte the developers' tool's. The game accepts a far copy made from the mesh's bytes within its size cap.
use meshopt::{SimplifyOptions, VertexDataAdapter};
use std::collections::HashMap;

/// Per level: the header's bound, the topology-keeping run's absolute error, the drop radius, the sloppy error (0: none), the normal difference that alone
/// spends the bound, the colour spend on a picture primitive's vertices (0: none), the shading guard's limit in degrees (0: none) and the most area, m2, of
/// one simplified triangle it lets shade wrong. All metres.
struct Level { header: f32, bound: f32, drop: f32, loose: f32, spend: f32, painted: f32, limit: f32, patch: f32 }
const LEVELS: [Level; 2] = [
    Level { header: 0.010, bound: 0.010, drop: 0.0, loose: 0.0, spend: 0.01, painted: 0.002, limit: 12.0, patch: 0.01 },
    Level { header: 0.050, bound: 0.100, drop: 0.05, loose: 0.050, spend: 0.1, painted: 0.0, limit: 0.0, patch: 0.0 },
];
const COLOUR_SPEND: f32 = 0.05;
const PICTURE_COLOURS: usize = 8;
const SHADE_SPACING: f64 = 0.02;
const SHADE_NEAR: usize = 48;
const SHADE_SHARE: f64 = 0.01;
const SNAP_REACH: f32 = 0.4;
const SNAP_NEAR: usize = 16;
const FLOOR: f32 = 0.001;
/// The game's cap on a mod's far copy (`kModCoarseMax`).
pub const FAR_MAX_BYTES: usize = 8 << 20;

type V3 = [f64; 3];

// ------------------------------------------------------------------------------------------------------------------------------ the mesh

pub struct Mesh { pub prims: Vec<[u32; 5]>, pub pos: Vec<[f32; 3]>, pub nrm: Vec<[f32; 3]>, pub col: Vec<[f32; 4]>, pub idx: Vec<u32> }

fn u32_at(d: &[u8], o: usize) -> Result<u32, String> { d.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).ok_or_else(|| "the mesh ends early".to_string()) }
fn f32_at(d: &[u8], o: usize) -> Result<f32, String> { d.get(o..o + 4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).ok_or_else(|| "the mesh ends early".to_string()) }

/// Read a packed `DIGM` mesh (versions 1 to 4).
pub fn read_mesh(d: &[u8]) -> Result<Mesh, String> {
    if d.len() < 24 || &d[0..4] != b"DIGM" { return Err("not a DIGM mesh".into()); }
    let version = u32_at(d, 4)?;
    if !(1..=4).contains(&version) { return Err(format!("a DIGM mesh of version {} (this reads 1 to 4)", version)); }
    let (nparts, nprims, nverts, nidx) = (u32_at(d, 8)? as usize, u32_at(d, 12)? as usize, u32_at(d, 16)? as usize, u32_at(d, 20)? as usize);
    let mut at = 24 + nparts * 64;
    let mut prims = vec![];
    for _ in 0..nprims { let mut p = [0u32; 5]; for (k, x) in p.iter_mut().enumerate() { *x = u32_at(d, at + 4 * k)?; } prims.push(p); at += 20; }
    let stride = if version == 1 { 24 } else { 28 };
    let (mut pos, mut nrm, mut col) = (vec![], vec![], vec![]);
    for i in 0..nverts {
        let o = at + i * stride;
        pos.push([f32_at(d, o)?, f32_at(d, o + 4)?, f32_at(d, o + 8)?]);
        nrm.push([f32_at(d, o + 12)?, f32_at(d, o + 16)?, f32_at(d, o + 20)?]);
        let c = if version == 2 || version == 4 { d.get(o + 24..o + 28).ok_or("the mesh ends early")?.iter().map(|b| *b as f32 / 255.0).collect::<Vec<_>>() } else { vec![1.0; 4] };
        col.push([c[0], c[1], c[2], c[3]]);
    }
    at += nverts * stride;
    let mut idx = Vec::with_capacity(nidx);
    for i in 0..nidx { idx.push(u32_at(d, at + 4 * i)?); }
    Ok(Mesh { prims, pos, nrm, col, idx })
}

pub fn fnv1a64(data: &[u8]) -> u64 {
    let mut h: u64 = 14695981039346656037;
    for b in data { h = (h ^ *b as u64).wrapping_mul(1099511628211); }
    h
}

// ------------------------------------------------------------------------------------------------------------------------------ small geometry

/// A float as the bits a comparison by value would see: -0.0 and 0.0 are one number (numpy's `unique` welds them; their bit patterns differ).
fn bits(x: f32) -> u32 { (x + 0.0).to_bits() }

fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn dot(a: V3, b: V3) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn len(a: V3) -> f64 { dot(a, a).sqrt() }
fn unit(a: V3, floor: f64) -> V3 { let l = len(a).max(floor); [a[0] / l, a[1] / l, a[2] / l] }
fn f64v(p: [f32; 3]) -> V3 { [p[0] as f64, p[1] as f64, p[2] as f64] }

/// A k-d tree over points for nearest-neighbour queries (the shading guard and the snap compare many points to their neighbours).
struct Tree { pts: Vec<V3>, nodes: Vec<Node> }
struct Node { point: u32, axis: u8, left: u32, right: u32 }
const NONE: u32 = u32::MAX;

impl Tree {
    fn build(pts: Vec<V3>) -> Tree {
        let mut ids: Vec<u32> = (0..pts.len() as u32).collect();
        let mut t = Tree { pts, nodes: Vec::with_capacity(ids.len()) };
        t.make(&mut ids[..], 0);
        t
    }
    fn make(&mut self, ids: &mut [u32], depth: usize) -> u32 {
        if ids.is_empty() { return NONE; }
        let axis = depth % 3;
        let mid = ids.len() / 2;
        { let pts = &self.pts; ids.select_nth_unstable_by(mid, |a, b| pts[*a as usize][axis].partial_cmp(&pts[*b as usize][axis]).unwrap_or(std::cmp::Ordering::Equal)); }
        let point = ids[mid];
        let slot = self.nodes.len() as u32;
        self.nodes.push(Node { point, axis: axis as u8, left: NONE, right: NONE });
        let (l, rest) = ids.split_at_mut(mid);
        let left = self.make(l, depth + 1);
        let right = self.make(&mut rest[1..], depth + 1);
        self.nodes[slot as usize].left = left;
        self.nodes[slot as usize].right = right;
        slot
    }
    /// The `k` nearest points to `q` within `reach` (nearest first): (distance, index).
    fn knn(&self, q: V3, k: usize, reach: f64) -> Vec<(f64, u32)> {
        let mut best: Vec<(f64, u32)> = Vec::with_capacity(k + 1);
        if !self.nodes.is_empty() { self.walk(0, q, k, reach * reach, &mut best); }
        best.into_iter().map(|(d, i)| (d.sqrt(), i)).collect()
    }
    fn walk(&self, n: u32, q: V3, k: usize, reach2: f64, best: &mut Vec<(f64, u32)>) {
        if n == NONE { return; }
        let node = &self.nodes[n as usize];
        let p = self.pts[node.point as usize];
        let d = sub(p, q);
        let d2 = dot(d, d);
        if d2 <= reach2 && (best.len() < k || d2 < best[best.len() - 1].0) {
            let at = best.partition_point(|b| b.0 <= d2);
            best.insert(at, (d2, node.point));
            if best.len() > k { best.pop(); }
        }
        let off = q[node.axis as usize] - p[node.axis as usize];
        let (near, far) = if off < 0.0 { (node.left, node.right) } else { (node.right, node.left) };
        self.walk(near, q, k, reach2, best);
        let worst = if best.len() < k { reach2 } else { best[best.len() - 1].0.min(reach2) };
        if off * off <= worst { self.walk(far, q, k, reach2, best); }
    }
}

// ------------------------------------------------------------------------------------------------------------------------------ the simplifier

fn adapter(pos: &[[f32; 3]]) -> (Vec<u8>, usize) {
    let mut b = Vec::with_capacity(pos.len() * 12);
    for p in pos { for c in p { b.extend_from_slice(&c.to_le_bytes()); } }
    (b, 12)
}

fn scale_of(pos: &[[f32; 3]]) -> f32 {
    let (b, _) = adapter(pos);
    match VertexDataAdapter::new(&b, 12, 0) { Ok(a) => meshopt::simplify_scale(&a), Err(_) => 1.0 }
}

/// meshoptimizer's simplifier with the vertex attributes (normal and colour) weighed, to an absolute error, pruning small pieces.
fn simplify(tris: &[u32], pos: &[[f32; 3]], attrs: &[f32], weights: &[f32], bound: f32) -> Vec<u32> {
    let (b, _) = adapter(pos);
    let Ok(a) = VertexDataAdapter::new(&b, 12, 0) else { return vec![] };
    let lock = vec![false; pos.len()];
    let opts = SimplifyOptions::from_bits_retain(4 | 8); // ErrorAbsolute | Prune
    meshopt::simplify_with_attributes_and_locks(tris, &a, attrs, weights, weights.len() * 4, &lock, 0, bound, opts, None)
}

fn sloppy(tris: &[u32], pos: &[[f32; 3]], error: f32) -> Vec<u32> {
    let (b, _) = adapter(pos);
    let Ok(a) = VertexDataAdapter::new(&b, 12, 0) else { return vec![] };
    let scale = meshopt::simplify_scale(&a);
    meshopt::simplify_sloppy(tris, &a, 0, error / scale, None)
}

fn vertex_cache(run: &[u32]) -> Vec<u32> {
    if run.is_empty() { return vec![]; }
    meshopt::optimize_vertex_cache(run, *run.iter().max().unwrap() as usize + 1)
}

/// Each corner swapped for the vertex within `reach` of it whose normal best fits its triangle's face (a sloppy run keeps one vertex a cell, often a bevel's
/// or the other face's at a hard edge, which would shade its triangles as a ramp).
fn snap(tris: &[u32], pos: &[[f32; 3]], nrm: &[[f32; 3]], reach: f32) -> Vec<u32> {
    if tris.is_empty() { return vec![]; }
    let p: Vec<V3> = pos.iter().map(|p| f64v(*p)).collect();
    let n: Vec<V3> = nrm.iter().map(|v| unit(f64v(*v), 1e-12)).collect();
    let tree = Tree::build(p.clone());
    let mut out = Vec::with_capacity(tris.len());
    for t in tris.chunks_exact(3) {
        let g = unit(cross(sub(p[t[1] as usize], p[t[0] as usize]), sub(p[t[2] as usize], p[t[0] as usize])), 1e-20);
        let mut new = [0u32; 3];
        for (c, v) in t.iter().enumerate() {
            let near = tree.knn(p[*v as usize], SNAP_NEAR.min(p.len()), reach as f64);
            let mut best = (-2.0f64, *v);
            for (_, i) in near { let fit = dot(g, n[i as usize]); if fit > best.0 { best = (fit, i); } }
            new[c] = best.1;
        }
        if new[0] != new[1] && new[1] != new[2] && new[2] != new[0] { out.extend_from_slice(&new); }
    }
    out
}

/// Each vertex's connected piece (after welding exact-equal positions) and each piece's bounding-sphere radius about its box centre.
fn pieces(pos: &[[f32; 3]], tris: &[u32]) -> (Vec<usize>, Vec<f64>) {
    let mut weld_of: HashMap<[u32; 3], usize> = HashMap::new();
    let weld: Vec<usize> = pos.iter().map(|p| { let k = [bits(p[0]), bits(p[1]), bits(p[2])]; let n = weld_of.len(); *weld_of.entry(k).or_insert(n) }).collect();
    let n = weld_of.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn root(p: &mut Vec<usize>, mut x: usize) -> usize { while p[x] != x { p[x] = p[p[x]]; x = p[x]; } x }
    for t in tris.chunks_exact(3) {
        for (a, b) in [(t[0], t[1]), (t[1], t[2])] {
            let (ra, rb) = (root(&mut parent, weld[a as usize]), root(&mut parent, weld[b as usize]));
            if ra != rb { parent[ra] = rb; }
        }
    }
    let mut ids: HashMap<usize, usize> = HashMap::new();
    let label: Vec<usize> = (0..pos.len()).map(|i| { let r = root(&mut parent, weld[i]); let k = ids.len(); *ids.entry(r).or_insert(k) }).collect();
    let k = ids.len();
    let (mut lo, mut hi) = (vec![[f64::INFINITY; 3]; k], vec![[f64::NEG_INFINITY; 3]; k]);
    for (i, p) in pos.iter().enumerate() { for c in 0..3 { lo[label[i]][c] = lo[label[i]][c].min(p[c] as f64); hi[label[i]][c] = hi[label[i]][c].max(p[c] as f64); } }
    let mut radius = vec![0.0f64; k];
    for (i, p) in pos.iter().enumerate() {
        let l = label[i];
        let c = [(lo[l][0] + hi[l][0]) / 2.0, (lo[l][1] + hi[l][1]) / 2.0, (lo[l][2] + hi[l][2]) / 2.0];
        radius[l] = radius[l].max(len(sub(f64v(*p), c)));
    }
    (label, radius)
}

/// Points over the triangles no further apart than about `spacing` (a lone centroid on a triangle smaller than that when `centroid`), each with its triangle,
/// its share of the triangle's area and the normal interpolated there; and every triangle's area.
fn samples(pos: &[[f32; 3]], nrm: &[V3], tris: &[u32], spacing: f64, centroid: bool) -> (Vec<V3>, Vec<V3>, Vec<usize>, Vec<f64>, Vec<f64>) {
    let (mut pp, mut nn, mut tt, mut ww, mut areas) = (vec![], vec![], vec![], vec![], vec![]);
    for (ti, t) in tris.chunks_exact(3).enumerate() {
        let a = [f64v(pos[t[0] as usize]), f64v(pos[t[1] as usize]), f64v(pos[t[2] as usize])];
        let area = 0.5 * len(cross(sub(a[1], a[0]), sub(a[2], a[0])));
        areas.push(area);
        let edge = (0..3).map(|i| len(sub(a[i], a[(i + 1) % 3]))).fold(0.0, f64::max);
        let cuts = ((edge / spacing).ceil() as usize).max(1);
        let mut w: Vec<[f64; 3]> = vec![];
        if cuts == 1 {
            if centroid { w.push([1.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0]); } else { w.extend([[1.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0], [2.0 / 3.0, 1.0 / 6.0, 1.0 / 6.0], [1.0 / 6.0, 2.0 / 3.0, 1.0 / 6.0], [1.0 / 6.0, 1.0 / 6.0, 2.0 / 3.0]]); }
        } else {
            let n = cuts as f64;
            for i in 0..=cuts { for j in 0..=cuts { if i + j <= cuts { w.push([1.0 - (i + j) as f64 / n, i as f64 / n, j as f64 / n]); } } }
        }
        let share = area / w.len() as f64;
        for wi in &w {
            let mut p = [0.0; 3]; let mut v = [0.0; 3];
            for c in 0..3 { for k in 0..3 { p[c] += wi[k] * a[k][c]; v[c] += wi[k] * nrm[t[k] as usize][c]; } }
            pp.push(p); nn.push(unit(v, 1e-12)); tt.push(ti); ww.push(share);
        }
    }
    (pp, nn, tt, ww, areas)
}

/// The cel shader steps on the interpolated vertex normal, so a large triangle that took a vertex whose normal belongs to a bevel or a boss shades as a ramp across
/// the step. This measures the area of a simplified run where the interpolated normal is more than `limit` degrees from that of every base sample near it, less
/// what the base scores against itself.
struct Shading { pos: Vec<[f32; 3]>, nrm: Vec<V3>, base: Vec<u32>, tree: Tree, sample_n: Vec<V3>, area: f64, noise: HashMap<u64, f64> }

impl Shading {
    fn new(pos: &[[f32; 3]], nrm: &[[f32; 3]], base: &[u32]) -> Shading {
        let nrm: Vec<V3> = nrm.iter().map(|v| unit(f64v(*v), 1e-12)).collect();
        let (p, n, _, _, areas) = samples(pos, &nrm, base, SHADE_SPACING, true);
        Shading { pos: pos.to_vec(), nrm, base: base.to_vec(), tree: Tree::build(p), sample_n: n, area: areas.iter().sum(), noise: HashMap::new() }
    }

    fn flagged(&self, tris: &[u32], limit: f64) -> (f64, f64) {
        if tris.is_empty() { return (0.0, 0.0); }
        let (p, n, t, w, _) = samples(&self.pos, &self.nrm, tris, SHADE_SPACING, false);
        let ok = limit.to_radians().cos();
        let g: Vec<V3> = tris.chunks_exact(3).map(|c| unit(cross(sub(f64v(self.pos[c[1] as usize]), f64v(self.pos[c[0] as usize])), sub(f64v(self.pos[c[2] as usize]), f64v(self.pos[c[0] as usize]))), 1e-20)).collect();
        // only a ramp counts: where the interpolated normal follows the triangle's own face the step falls where the geometry puts it, and the geometry is the bound's business
        let far: Vec<usize> = (0..p.len()).filter(|&s| dot(n[s], g[t[s]]) < ok).collect();
        let best = |s: usize, k: usize| -> f64 { self.tree.knn(p[s], k.min(self.sample_n.len()), f64::INFINITY).iter().map(|(_, j)| dot(n[s], self.sample_n[*j as usize])).fold(-2.0, f64::max) };
        let far: Vec<usize> = far.into_iter().filter(|&s| best(s, 4) < ok).collect();
        let mut per = vec![0.0f64; tris.len() / 3];
        for s in far { if best(s, SHADE_NEAR) < ok { per[t[s]] += w[s]; } }
        (per.iter().sum(), per.iter().cloned().fold(0.0, f64::max))
    }

    fn fails(&mut self, tris: &[u32], limit: f32, patch_limit: f32) -> bool {
        let (total, patch) = self.flagged(tris, limit as f64);
        if patch > patch_limit as f64 { return true; }
        if total <= SHADE_SHARE * self.area { return false; }
        let key = (limit as f64).to_bits();
        if !self.noise.contains_key(&key) { let v = self.flagged(&self.base, limit as f64).0; self.noise.insert(key, v); }
        total - self.noise[&key] > SHADE_SHARE * self.area
    }
}

// ------------------------------------------------------------------------------------------------------------------------------ the far copy

/// Per level, each primitive's index run relative to its base vertex. `Err` names a part whose simplified triangles straddle its primitives.
pub fn coarse(m: &Mesh) -> Result<Vec<Vec<Vec<u32>>>, String> {
    let mut out: Vec<Vec<Vec<u32>>> = LEVELS.iter().map(|_| vec![vec![]; m.prims.len()]).collect();
    let mut parts: Vec<u32> = m.prims.iter().map(|p| p[0]).collect();
    parts.sort_unstable(); parts.dedup();
    for part in parts {
        let ks: Vec<usize> = (0..m.prims.len()).filter(|&k| m.prims[k][0] == part).collect();
        let mut rng: Vec<(usize, usize)> = vec![];
        for &k in &ks {
            let [_, _, fi, ic, bv] = m.prims[k];
            let run = m.idx.get(fi as usize..(fi + ic) as usize).ok_or("a primitive reaches past the mesh's indices")?;
            rng.push((bv as usize, bv as usize + if ic > 0 { *run.iter().max().unwrap() as usize + 1 } else { 0 }));
        }
        let mut starts = vec![0usize];
        for (a, b) in &rng { starts.push(starts.last().unwrap() + (b - a)); }
        if *starts.last().unwrap() == 0 { continue; }
        let vid: Vec<usize> = rng.iter().flat_map(|(a, b)| *a..*b).collect();
        if vid.iter().any(|v| *v >= m.pos.len()) { return Err("a primitive reaches past the mesh's vertices".into()); }
        let owner: Vec<usize> = rng.iter().enumerate().flat_map(|(j, (a, b))| std::iter::repeat(j).take(b - a)).collect();
        let mut tris: Vec<u32> = vec![];
        for (j, &k) in ks.iter().enumerate() { let [_, _, fi, ic, _] = m.prims[k]; tris.extend(m.idx[fi as usize..(fi + ic) as usize].iter().map(|i| *i + starts[j] as u32)); }
        if tris.is_empty() { continue; }
        let pos: Vec<[f32; 3]> = vid.iter().map(|&v| m.pos[v]).collect();
        let nrm: Vec<[f32; 3]> = vid.iter().map(|&v| m.nrm[v]).collect();
        // weld vertices that are exactly alike (same primitive, position, normal and colour) onto the first of them
        let mut first: HashMap<[u32; 11], u32> = HashMap::new();
        let rep: Vec<u32> = (0..vid.len()).map(|i| {
            let (p, n, c) = (pos[i], nrm[i], m.col[vid[i]]);
            let key = [owner[i] as f32, p[0], p[1], p[2], n[0], n[1], n[2], c[0], c[1], c[2], c[3]].map(bits);
            *first.entry(key).or_insert(i as u32)
        }).collect();
        let welded: Vec<u32> = tris.iter().map(|t| rep[*t as usize]).collect();
        let (label, radius) = pieces(&pos, &tris);
        let ps = scale_of(&pos);
        let mut picture = vec![false; vid.len()];
        for j in 0..ks.len() {
            let mut seen: Vec<[u32; 4]> = vec![];
            for v in starts[j]..starts[j + 1] { let c = m.col[vid[v]].map(bits); if !seen.contains(&c) { seen.push(c); if seen.len() > PICTURE_COLOURS { break; } } }
            if seen.len() > PICTURE_COLOURS { for v in starts[j]..starts[j + 1] { picture[v] = true; } }
        }
        let mut shade: Option<Shading> = None;
        for (lv, level) in LEVELS.iter().enumerate() {
            let mut attrs: Vec<f32> = Vec::with_capacity(vid.len() * 7);
            for i in 0..vid.len() {
                attrs.extend_from_slice(&nrm[i]);
                let mut c = m.col[vid[i]];
                if level.painted > 0.0 && picture[i] { for x in c.iter_mut() { *x *= COLOUR_SPEND / level.painted; } }
                attrs.extend_from_slice(&c);
            }
            if level.limit > 0.0 && shade.is_none() { shade = Some(Shading::new(&pos, &nrm, &tris)); }
            // the weights stay the level's as the guard halves the bound, so the normals' and colours' tolerance halves with it
            let w: Vec<f32> = (0..7).map(|i| if i < 3 { level.bound / (level.spend * ps) } else { level.bound / (COLOUR_SPEND * ps) }).collect();
            let topo = |b: f32| -> Result<Vec<u32>, String> {
                let t = simplify(&welded, &pos, &attrs, &w, b);
                for tr in t.chunks_exact(3) {
                    let o = [owner[tr[0] as usize], owner[tr[1] as usize], owner[tr[2] as usize]];
                    if o[0] != o[1] || o[1] != o[2] { return Err(format!("part {} has simplified triangles straddling its prims at {} m", part, b)); }
                }
                if level.drop > 0.0 { Ok(t.chunks_exact(3).filter(|tr| radius[label[tr[0] as usize]] >= level.drop as f64).flatten().copied().collect()) } else { Ok(t) }
            };
            let mut b = level.bound;
            let mut t = topo(b)?;
            while level.limit > 0.0 && shade.as_mut().unwrap().fails(&t, level.limit, level.patch) {
                b /= 2.0;
                if b < FLOOR { t = tris.clone(); break; }
                t = topo(b)?;
            }
            if level.loose > 0.0 {
                let mut s: Vec<u32> = vec![];
                for (j, &k) in ks.iter().enumerate() {
                    let [_, _, fi, ic, _] = m.prims[k];
                    if ic == 0 { continue; }
                    let (lo, hi) = (starts[j], starts[j + 1]);
                    let run = sloppy(&m.idx[fi as usize..(fi + ic) as usize], &pos[lo..hi], level.loose);
                    s.extend(snap(&run, &pos[lo..hi], &nrm[lo..hi], level.loose * SNAP_REACH).iter().map(|i| i + lo as u32));
                }
                if level.drop > 0.0 { s = s.chunks_exact(3).filter(|tr| radius[label[tr[0] as usize]] >= level.drop as f64).flatten().copied().collect(); }
                if s.len() < t.len() && !(level.limit > 0.0 && shade.as_mut().unwrap().fails(&s, level.limit, level.patch)) { t = s; }
            }
            for (j, &k) in ks.iter().enumerate() {
                let run: Vec<u32> = t.chunks_exact(3).filter(|tr| owner[tr[0] as usize] == j).flatten().map(|i| i - starts[j] as u32).collect();
                out[lv][k] = vertex_cache(&run);
            }
        }
    }
    Ok(out)
}

/// The `.coarse` bytes for a mesh's runs: `DIGC`, a version, the mesh's hash, the levels' bounds, each run's (start, length), then every run.
pub fn encode(mesh_bytes: &[u8], runs: &[Vec<Vec<u32>>]) -> Vec<u8> {
    let nprims = runs[0].len();
    let total: usize = runs.iter().flat_map(|l| l.iter()).map(|r| r.len()).sum();
    let mut out = Vec::new();
    out.extend_from_slice(b"DIGC");
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&fnv1a64(mesh_bytes).to_le_bytes());
    out.extend_from_slice(&(LEVELS.len() as u32).to_le_bytes());
    out.extend_from_slice(&(nprims as u32).to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    for l in &LEVELS { out.extend_from_slice(&l.header.to_le_bytes()); }
    let mut at = 0u32;
    for level in runs { for r in level { out.extend_from_slice(&at.to_le_bytes()); out.extend_from_slice(&(r.len() as u32).to_le_bytes()); at += r.len() as u32; } }
    for level in runs { for r in level { for i in r { out.extend_from_slice(&i.to_le_bytes()); } } }
    out
}

/// A mesh's far copy: (the bytes, the mesh's triangles, the triangles kept at each level).
pub fn far_copy(mesh_bytes: &[u8]) -> Result<(Vec<u8>, usize, Vec<usize>), String> {
    let m = read_mesh(mesh_bytes).map_err(|e| format!("not a packed mesh ({})", e))?;
    let runs = coarse(&m)?;
    let data = encode(mesh_bytes, &runs);
    if data.len() > FAR_MAX_BYTES { return Err(format!("its far copy is {} bytes: at most {}", data.len(), FAR_MAX_BYTES)); }
    let kept = runs.iter().map(|l| l.iter().map(|r| r.len()).sum::<usize>() / 3).collect();
    Ok((data, m.idx.len() / 3, kept))
}

// ------------------------------------------------------------------------------------------------------------------------------ a mod's items

fn plain(name: &str, what: &str, ext: &str) -> Result<(), String> {
    if name.is_empty() || std::path::Path::new(name).file_name().map_or(true, |n| n != name) || !name.ends_with(ext) { return Err(format!("{} {:?} is not the plain name of a {} beside it", what, name, if ext.is_empty() { "file".to_string() } else { format!("{} file", ext) })); }
    Ok(())
}

/// What `make_for_mod` made: (the far copy's file name, the mesh's triangles, the triangles kept per level, bytes) and notes for items that name no far copy.
pub struct Made { pub files: Vec<(String, usize, Vec<usize>, usize)>, pub notes: Vec<String> }

/// Make the far copy of every item's mesh in a mod folder, as `tools/mod_coarse.py` does: for each item whose `[model]` names a `file`, to the file `[model] coarse` names
/// (else `<mesh stem>.coarse`); a mesh two items share is made once. Writes nothing unless every mesh passes.
pub fn make_for_mod(folder: &std::path::Path) -> Result<Made, String> {
    let manifest = folder.join("mod.toml");
    let read = |p: &std::path::Path| -> Result<toml::Table, String> { std::fs::read_to_string(p).map_err(|e| format!("{}: cannot be read ({})", p.display(), e))?.parse::<toml::Table>().map_err(|e| format!("{}: is not TOML: {}", p.display(), e)) };
    let man = read(&manifest).map_err(|_| format!("{}: holds no mod.toml", folder.display()))?;
    let items = man.get("item").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let mut wanted: Vec<(std::path::PathBuf, std::path::PathBuf, std::path::PathBuf, bool)> = vec![];
    for it in &items {
        let name = it.get("file").and_then(|v| v.as_str()).unwrap_or("");
        plain(name, "[[item]] file", "").map_err(|e| format!("{}: {}", manifest.display(), e))?;
        let path = folder.join(name);
        let item = read(&path)?;
        let Some(model) = item.get("model").and_then(|v| v.as_table()) else { continue };
        let Some(file) = model.get("file").and_then(|v| v.as_str()) else { continue };
        plain(file, "[model] file", "").map_err(|e| format!("{}: {}", path.display(), e))?;
        let mesh = folder.join(file);
        let (named, out) = match model.get("coarse").and_then(|v| v.as_str()) {
            Some(c) => { plain(c, "[model] coarse", ".coarse").map_err(|e| format!("{}: {}", path.display(), e))?; (true, folder.join(c)) }
            None => (false, folder.join(format!("{}.coarse", mesh.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()))),
        };
        wanted.push((path, mesh, out, named));
    }
    if wanted.is_empty() { return Err(format!("{}: no item's [model] names a file, so there is no model to make a far copy of", manifest.display())); }
    let mut owner: HashMap<String, std::path::PathBuf> = HashMap::new();
    for (_, mesh, out, _) in &wanted {
        let key = out.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        if let Some(o) = owner.get(&key) { if o != mesh { return Err(format!("{}: named as the far copy of both {} and {}: give each its own [model] coarse", out.display(), o.display(), mesh.display())); } }
        owner.insert(key, mesh.clone());
    }
    let mut made: HashMap<std::path::PathBuf, (Vec<u8>, usize, Vec<usize>)> = HashMap::new();
    for (_, mesh, _, _) in &wanted {
        if made.contains_key(mesh) { continue; }
        let bytes = std::fs::read(mesh).map_err(|_| format!("{}: is not in the mod's folder: pack the model first", mesh.display()))?;
        made.insert(mesh.clone(), far_copy(&bytes).map_err(|e| format!("{}: {}", mesh.display(), e))?);
    }
    let (mut files, mut notes, mut written) = (vec![], vec![], std::collections::HashSet::new());
    for (path, mesh, out, named) in &wanted {
        if written.insert(out.clone()) {
            let (data, tris, kept) = &made[mesh];
            std::fs::write(out, data).map_err(|e| format!("{}: {}", out.display(), e))?;
            files.push((out.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), *tris, kept.clone(), data.len()));
        }
        if !named { notes.push(format!("{}: its [model] names no far copy: add coarse = \"{}\" to it", path.display(), out.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())); }
    }
    Ok(Made { files, notes })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A DIGM mesh (version 2) of one part with a flat grid of `n` x `n` quads, 0.1 m apart, one primitive.
    fn grid_mesh(n: usize) -> Vec<u8> {
        let mut verts: Vec<([f32; 3], [u8; 4])> = vec![];
        for j in 0..=n { for i in 0..=n { verts.push(([i as f32 * 0.1, 0.0, j as f32 * 0.1], [200, 120, 40, 255])); } }
        let mut idx: Vec<u32> = vec![];
        for j in 0..n { for i in 0..n { let a = (j * (n + 1) + i) as u32; let b = a + 1; let c = a + (n + 1) as u32; let d = c + 1; idx.extend([a, c, b, b, c, d]); } }
        let mut out = Vec::new();
        out.extend_from_slice(b"DIGM");
        for v in [2u32, 1, 1, verts.len() as u32, idx.len() as u32] { out.extend_from_slice(&v.to_le_bytes()); }
        let mut name = [0u8; 32]; name[..4].copy_from_slice(b"flat");
        out.extend_from_slice(&name);
        out.extend_from_slice(&(-1i32).to_le_bytes());
        for f in [0f32, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0] { out.extend_from_slice(&f.to_le_bytes()); }
        for v in [0u32, 0, 0, idx.len() as u32, 0] { out.extend_from_slice(&v.to_le_bytes()); }
        for (p, c) in &verts { for x in p { out.extend_from_slice(&x.to_le_bytes()); } for x in [0.0f32, 1.0, 0.0] { out.extend_from_slice(&x.to_le_bytes()); } out.extend_from_slice(c); }
        for i in &idx { out.extend_from_slice(&i.to_le_bytes()); }
        out
    }

    #[test]
    fn a_mesh_is_read_back_as_written() {
        let m = read_mesh(&grid_mesh(4)).unwrap();
        assert_eq!((m.prims.len(), m.pos.len(), m.idx.len()), (1, 25, 96));
        assert_eq!(m.prims[0], [0, 0, 0, 96, 0]);
        assert_eq!(m.col[0], [200.0 / 255.0, 120.0 / 255.0, 40.0 / 255.0, 1.0]);
        assert!(read_mesh(b"DIGX0000000000000000000000000").is_err());
    }

    #[test]
    fn the_hash_is_fnv1a_64() {
        assert_eq!(fnv1a64(b""), 14695981039346656037);
        assert_eq!(fnv1a64(b"a"), 0xaf63dc4c8601ec8c);
    }

    #[test]
    fn a_tree_finds_the_nearest_points_within_reach() {
        let pts: Vec<V3> = (0..50).map(|i| [i as f64, 0.0, 0.0]).collect();
        let t = Tree::build(pts);
        let r = t.knn([10.2, 0.0, 0.0], 3, 5.0);
        assert_eq!(r.iter().map(|x| x.1).collect::<Vec<_>>(), vec![10, 11, 9]);
        assert!(t.knn([100.0, 0.0, 0.0], 3, 5.0).is_empty(), "nothing within reach");
    }

    #[test]
    fn a_flat_grid_far_copy_is_much_lighter_and_stays_inside_its_vertices() {
        let bytes = grid_mesh(40);
        let (data, tris, kept) = far_copy(&bytes).unwrap();
        assert_eq!(tris, 3200);
        assert!(kept[0] < tris / 4 && kept[1] <= kept[0], "a flat plane simplifies to a few triangles: {:?}", kept);
        assert_eq!(&data[0..4], b"DIGC");
        assert_eq!(u64::from_le_bytes(data[8..16].try_into().unwrap()), fnv1a64(&bytes), "the copy is tied to its mesh's bytes");
        let m = read_mesh(&bytes).unwrap();
        let runs = coarse(&m).unwrap();
        assert!(runs.iter().all(|l| l[0].iter().all(|i| (*i as usize) < m.pos.len())));
        // the layout: header 28 bytes, 2 bounds, then (start, length) per primitive per level, then the runs
        let total: usize = runs.iter().map(|l| l[0].len()).sum();
        assert_eq!(data.len(), 28 + 2 * 4 + 2 * 8 + total * 4);
    }

    #[test]
    fn a_mod_folder_gets_its_far_copy_named_as_its_model_says() {
        let d = std::env::temp_dir().join(format!("dt_far_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("mod.toml"), "format = 2\nid = \"m\"\n[[item]]\nid = \"m\"\nfile = \"m.toml\"\n").unwrap();
        std::fs::write(d.join("m.toml"), "name = \"M\"\n[model]\nfile = \"flat.mesh\"\ncoarse = \"flat.coarse\"\n").unwrap();
        std::fs::write(d.join("flat.mesh"), grid_mesh(10)).unwrap();
        let made = make_for_mod(&d).unwrap();
        assert_eq!(made.files[0].0, "flat.coarse");
        assert!(made.notes.is_empty());
        assert_eq!(&std::fs::read(d.join("flat.coarse")).unwrap()[0..4], b"DIGC");
        // a far copy name that is not a plain .coarse is refused, and nothing is written
        std::fs::write(d.join("m.toml"), "name = \"M\"\n[model]\nfile = \"flat.mesh\"\ncoarse = \"../x.coarse\"\n").unwrap();
        assert!(make_for_mod(&d).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod guard_tests {
    use super::*;

    /// A flat plane of n x n quads (0.1 m) with every normal straight up, as its triangle list.
    fn plane(n: usize) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>) {
        let (mut pos, mut idx) = (vec![], vec![]);
        for j in 0..=n { for i in 0..=n { pos.push([i as f32 * 0.1, 0.0, j as f32 * 0.1]); } }
        for j in 0..n { for i in 0..n { let a = (j * (n + 1) + i) as u32; let (b, c) = (a + 1, a + (n + 1) as u32); idx.extend([a, c, b, b, c, c + 1]); } }
        let nrm = vec![[0.0, 1.0, 0.0]; pos.len()];
        (pos, nrm, idx)
    }

    #[test]
    fn a_coarser_triangulation_of_the_same_plane_shades_the_same() {
        let (pos, nrm, base) = plane(20);
        let mut sh = Shading::new(&pos, &nrm, &base);
        let corners = [0u32, 20, 21 * 20, 20, 21 * 21 - 1, 21 * 20];
        assert_eq!(sh.flagged(&corners, 12.0), (0.0, 0.0), "same normals everywhere: nothing shades wrong");
        assert!(!sh.fails(&corners, 12.0, 0.01));
        let mut bent = nrm.clone();
        bent[21 * 21 - 1] = [(40f32).to_radians().sin(), (40f32).to_radians().cos(), 0.0];
        let mut sh2 = Shading::new(&pos, &bent, &base);
        assert!(sh2.flagged(&corners, 12.0).0 > 0.0, "a corner whose normal belongs to something else is flagged as a ramp");
    }

    #[test]
    fn minus_zero_and_zero_weld_as_one() { assert_eq!(bits(-0.0), bits(0.0)); }
}
