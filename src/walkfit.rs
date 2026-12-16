//! A mod's walk surface, in Rust: the convex hulls a player on foot stands on and climbs, fitted to a model's packed `.mesh` (the developers' `tools/mod_walk.py`,
//! which needs `uv` and Python with numpy and scipy; this needs neither). Each body's drawn top is read off a raster, smoothed so posts, rails and mirrors do not
//! become walls, and each part group is cut into hulls that stand within 5 cm of that top, plumb down to the body's lowest drawn point (`fit`).
//!
//! It follows the developers' fit step by step on the same constants. It uses its own hull, morphology and nearest-point code instead of Qhull and scipy, so a
//! walk surface is of the same kind and size but not guaranteed to be byte for byte theirs. A body held to its drawn shape (`--drawn`, for a bucket or a boom that
//! turns far from rest) is not supported yet: the tool says so rather than fitting it plumb.
use crate::hull::{convex_hull, Hull, V3};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

const H: f64 = 0.05; // raster step, m
const TOL: f64 = 0.05; // a hull's top may stand this far over the drawn top
const MIN_SIDE: f64 = 0.2; // a group no wider than this either way is one hull whatever its top
const MAX_DEPTH: usize = 40;
const MIN_PART: f64 = 0.08; // a group smaller than this every way is left out (bolts, lamps)
const OPEN: f64 = 0.3; // a feature of the drawn top narrower than this is left out
const CLOSE: f64 = 0.15; // a crack in the drawn top narrower than this is filled before the opening reads it
const WALL: f64 = 0.6;
const HANG: f64 = 0.3;
const CAPSULE_HEIGHT: f64 = 1.8;
const CAPSULE_RADIUS: f64 = 0.3;
const HEADROOM: f64 = CAPSULE_HEIGHT + 0.4;
const WALKER: f64 = 2.0 * CAPSULE_RADIUS;
// the game's reader's caps (kModWalkMax, kModWalkHulls, kModWalkAllPoints, kReach)
const WALK_BYTES: usize = 1 << 20;
const WALK_HULLS: usize = 1024;
const WALK_POINTS: usize = 65536;
const WALK_REACH: f64 = 20.0;

type Tri = [V3; 3];
const NEG: f64 = f64::NEG_INFINITY;

fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn add(a: V3, b: V3) -> V3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn mul(a: V3, k: f64) -> V3 { [a[0] * k, a[1] * k, a[2] * k] }
fn dot(a: V3, b: V3) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }

// ------------------------------------------------------------------------------------------------------------------------------ grids and morphology

/// A 2D grid, `nz` rows of `nx` cells (numpy's shape `(nz, nx)`).
#[derive(Clone)]
pub struct Grid<T> { pub nx: usize, pub nz: usize, pub a: Vec<T> }
impl<T: Copy> Grid<T> {
    fn new(nx: usize, nz: usize, v: T) -> Grid<T> { Grid { nx, nz, a: vec![v; nx * nz] } }
    fn at(&self, i: usize, j: usize) -> T { self.a[j * self.nx + i] }
    fn set(&mut self, i: usize, j: usize, v: T) { self.a[j * self.nx + i] = v; }
}

/// A flat structuring element: the (di, dj) offsets of the cells whose centres lie within `r` of the middle one's.
fn disk(r: f64) -> Vec<(i64, i64)> {
    let n = (r / H) as i64;
    let mut out = vec![];
    for j in -n..=n { for i in -n..=n { if ((i * i + j * j) as f64).sqrt() * H <= r + 1e-9 { out.push((i, j)); } } }
    out
}
fn square(n: i64) -> Vec<(i64, i64)> { let mut v = vec![]; for j in -n..=n { for i in -n..=n { v.push((i, j)); } } v }

/// Grey erosion (`min`) or dilation (`max`) by a footprint, edges read as their nearest cell (scipy's mode "nearest").
fn grey(g: &Grid<f64>, foot: &[(i64, i64)], erode: bool) -> Grid<f64> {
    let mut out = Grid::new(g.nx, g.nz, 0.0);
    for j in 0..g.nz { for i in 0..g.nx {
        let mut m = if erode { f64::INFINITY } else { NEG };
        for (di, dj) in foot {
            let (x, y) = ((i as i64 + di).clamp(0, g.nx as i64 - 1) as usize, (j as i64 + dj).clamp(0, g.nz as i64 - 1) as usize);
            let v = g.at(x, y);
            if erode { if v < m { m = v; } } else if v > m { m = v; }
        }
        out.set(i, j, m);
    } }
    out
}
fn closing(g: &Grid<f64>, foot: &[(i64, i64)]) -> Grid<f64> { grey(&grey(g, foot, false), foot, true) }
fn opening(g: &Grid<f64>, foot: &[(i64, i64)]) -> Grid<f64> { grey(&grey(g, foot, true), foot, false) }

/// Connected groups of true cells (8-connected), each as its cells and its bounding box (i0, i1, j0, j1 inclusive).
fn label(mask: &Grid<bool>) -> Vec<(Vec<(usize, usize)>, [usize; 4])> {
    let mut seen = Grid::new(mask.nx, mask.nz, false);
    let mut out = vec![];
    for j in 0..mask.nz { for i in 0..mask.nx {
        if !mask.at(i, j) || seen.at(i, j) { continue; }
        let (mut cells, mut stack, mut bb) = (vec![], vec![(i, j)], [i, i, j, j]);
        seen.set(i, j, true);
        while let Some((x, y)) = stack.pop() {
            cells.push((x, y));
            bb = [bb[0].min(x), bb[1].max(x), bb[2].min(y), bb[3].max(y)];
            for dj in -1i64..=1 { for di in -1i64..=1 {
                let (nx, ny) = (x as i64 + di, y as i64 + dj);
                if nx < 0 || ny < 0 || nx >= mask.nx as i64 || ny >= mask.nz as i64 { continue; }
                let (nx, ny) = (nx as usize, ny as usize);
                if mask.at(nx, ny) && !seen.at(nx, ny) { seen.set(nx, ny, true); stack.push((nx, ny)); }
            } }
        }
        out.push((cells, bb));
    } }
    out
}

/// A 3 x 3 minimum filter (edges mirrored, as scipy's default).
fn min3(g: &Grid<f64>) -> Grid<f64> {
    let mut out = Grid::new(g.nx, g.nz, 0.0);
    for j in 0..g.nz { for i in 0..g.nx {
        let mut m = f64::INFINITY;
        for dj in -1i64..=1 { for di in -1i64..=1 {
            let refl = |v: i64, n: usize| -> usize { let n = n as i64; (if v < 0 { -v - 1 } else if v >= n { 2 * n - v - 1 } else { v }).clamp(0, n - 1) as usize };
            m = m.min(g.at(refl(i as i64 + di, g.nx), refl(j as i64 + dj, g.nz)));
        } }
        out.set(i, j, m);
    } }
    out
}

/// Binary erosion then dilation by an n x n square, cells beyond the grid counting as false.
fn bin_opening(g: &Grid<bool>, n: usize) -> Grid<bool> {
    let (lo, hi) = ((n / 2) as i64, (n - 1 - n / 2) as i64);
    let eroded = {
        let mut o = Grid::new(g.nx, g.nz, false);
        for j in 0..g.nz { for i in 0..g.nx {
            let mut all = true;
            'w: for dj in -lo..=hi { for di in -lo..=hi {
                let (x, y) = (i as i64 + di, j as i64 + dj);
                if x < 0 || y < 0 || x >= g.nx as i64 || y >= g.nz as i64 || !g.at(x as usize, y as usize) { all = false; break 'w; }
            } }
            o.set(i, j, all);
        } }
        o
    };
    let mut out = Grid::new(g.nx, g.nz, false);
    for j in 0..g.nz { for i in 0..g.nx {
        if !eroded.at(i, j) { continue; }
        for dj in -hi..=lo { for di in -hi..=lo {
            let (x, y) = (i as i64 + di, j as i64 + dj);
            if x >= 0 && y >= 0 && x < g.nx as i64 && y < g.nz as i64 { out.set(x as usize, y as usize, true); }
        } }
    } }
    out
}

/// Cells of `mask` reachable from `seed` through 4-connected cells of `mask` (scipy's binary_propagation).
fn propagate(seed: &Grid<bool>, mask: &Grid<bool>) -> Grid<bool> {
    let mut out = Grid::new(mask.nx, mask.nz, false);
    let mut stack: Vec<(usize, usize)> = vec![];
    for j in 0..mask.nz { for i in 0..mask.nx { if seed.at(i, j) && mask.at(i, j) { out.set(i, j, true); stack.push((i, j)); } } }
    while let Some((x, y)) = stack.pop() {
        for (dx, dy) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (x as i64 + dx, y as i64 + dy);
            if nx < 0 || ny < 0 || nx >= mask.nx as i64 || ny >= mask.nz as i64 { continue; }
            let (nx, ny) = (nx as usize, ny as usize);
            if mask.at(nx, ny) && !out.at(nx, ny) { out.set(nx, ny, true); stack.push((nx, ny)); }
        }
    }
    out
}

/// numpy's percentile (linear interpolation) of values.
fn percentile(v: &mut Vec<f64>, q: f64) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let pos = q / 100.0 * (v.len() - 1) as f64;
    let (lo, hi) = (pos.floor() as usize, pos.ceil() as usize);
    v[lo] + (v[hi] - v[lo]) * (pos - lo as f64)
}

// ------------------------------------------------------------------------------------------------------------------------------ rasters and hulls

/// The highest triangle over each cell's centre, -inf where none; with `edges`, every edge's height in each cell it crosses too (a plate on edge covers no
/// cell's centre).
fn raster_top(tris: &[Tri], x0: f64, z0: f64, nx: usize, nz: usize, edges: bool) -> Grid<f64> {
    let mut top = Grid::new(nx, nz, NEG);
    for t in tris {
        let (a, b, c) = (t[0], t[1], t[2]);
        let det = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]);
        let xs = [a[0], b[0], c[0]];
        let zs = [a[2], b[2], c[2]];
        let (xmin, xmax) = (xs.iter().cloned().fold(f64::INFINITY, f64::min), xs.iter().cloned().fold(NEG, f64::max));
        let (zmin, zmax) = (zs.iter().cloned().fold(f64::INFINITY, f64::min), zs.iter().cloned().fold(NEG, f64::max));
        let i0 = (((xmin - x0) / H - 0.5).ceil() as i64).max(0);
        let i1 = (((xmax - x0) / H - 0.5).floor() as i64).min(nx as i64 - 1);
        let j0 = (((zmin - z0) / H - 0.5).ceil() as i64).max(0);
        let j1 = (((zmax - z0) / H - 0.5).floor() as i64).min(nz as i64 - 1);
        if det.abs() <= 1e-12 || i1 < i0 || j1 < j0 { continue; }
        for j in j0..=j1 { for i in i0..=i1 {
            let (px, pz) = (x0 + (i as f64 + 0.5) * H, z0 + (j as f64 + 0.5) * H);
            let l1 = ((b[0] - px) * (c[2] - pz) - (c[0] - px) * (b[2] - pz)) / det;
            let l2 = ((c[0] - px) * (a[2] - pz) - (a[0] - px) * (c[2] - pz)) / det;
            let l3 = 1.0 - l1 - l2;
            if l1 >= -1e-9 && l2 >= -1e-9 && l3 >= -1e-9 {
                let y = l1 * a[1] + l2 * b[1] + l3 * c[1];
                if y > top.at(i as usize, j as usize) { top.set(i as usize, j as usize, y); }
            }
        } }
    }
    if !edges { return top; }
    for t in tris {
        for k in 0..3 {
            let (p, q) = (t[k], t[(k + 1) % 3]);
            let n = (((q[0] - p[0]).hypot(q[2] - p[2]) / (0.5 * H)).ceil() as i64) + 1;
            for e in 0..n {
                let f = e as f64 / (n - 1).max(1) as f64;
                let s = add(p, mul(sub(q, p), f));
                let (ii, jj) = (((s[0] - x0) / H).floor() as i64, ((s[2] - z0) / H).floor() as i64);
                if ii >= 0 && jj >= 0 && ii < nx as i64 && jj < nz as i64 && s[1] > top.at(ii as usize, jj as usize) { top.set(ii as usize, jj as usize, s[1]); }
            }
        }
    }
    top
}

/// A hull's top and bottom over each cell's centre from its planes (`n.p + d <= 0` inside): -inf / +inf where the cell is off it.
fn hull_span(eq: &[[f64; 4]], x0: f64, z0: f64, nx: usize, nz: usize) -> (Grid<f64>, Grid<f64>) {
    let (mut tops, mut lows) = (Grid::new(nx, nz, NEG), Grid::new(nx, nz, f64::INFINITY));
    for j in 0..nz { for i in 0..nx {
        let (px, pz) = (x0 + (i as f64 + 0.5) * H, z0 + (j as f64 + 0.5) * H);
        let (mut up, mut lo, mut ok) = (f64::INFINITY, NEG, true);
        for e in eq {
            let c = -(e[0] * px + e[2] * pz + e[3]);
            if e[1] > 1e-7 { up = up.min(c / e[1]); }
            else if e[1] < -1e-7 { lo = lo.max(c / e[1]); }
            else if c < -1e-7 { ok = false; break; }
        }
        if ok && up >= lo - 1e-7 && up.is_finite() { tops.set(i, j, up); lows.set(i, j, lo); }
    } }
    (tops, lows)
}

/// The eigenvalues (ascending) and vectors of a symmetric 3 x 3 matrix (Jacobi).
fn eigen3(mut a: [[f64; 3]; 3]) -> ([f64; 3], [V3; 3]) {
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..60 {
        let (mut p, mut q, mut big) = (0, 1, 0.0);
        for i in 0..3 { for j in i + 1..3 { if a[i][j].abs() > big { big = a[i][j].abs(); p = i; q = j; } } }
        if big < 1e-18 { break; }
        let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
        let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
        let (c, s) = (1.0 / (t * t + 1.0).sqrt(), t / (t * t + 1.0).sqrt());
        for k in 0..3 { let (akp, akq) = (a[k][p], a[k][q]); a[k][p] = c * akp - s * akq; a[k][q] = s * akp + c * akq; }
        for k in 0..3 { let (apk, aqk) = (a[p][k], a[q][k]); a[p][k] = c * apk - s * aqk; a[q][k] = s * apk + c * aqk; }
        for k in 0..3 { let (vkp, vkq) = (v[k][p], v[k][q]); v[k][p] = c * vkp - s * vkq; v[k][q] = s * vkp + c * vkq; }
    }
    let mut idx = [0usize, 1, 2];
    idx.sort_by(|x, y| a[*x][*x].partial_cmp(&a[*y][*y]).unwrap());
    ([a[idx[0]][idx[0]], a[idx[1]][idx[1]], a[idx[2]][idx[2]]], [[v[0][idx[0]], v[1][idx[0]], v[2][idx[0]]], [v[0][idx[1]], v[1][idx[1]], v[2][idx[1]]], [v[0][idx[2]], v[1][idx[2]], v[2][idx[2]]]])
}

/// The thinnest direction of a point cloud and its spread there as the smallest singular value (about the mean).
fn thin_axis(pts: &[V3]) -> (V3, f64) {
    let mean = pts.iter().fold([0.0; 3], |a, p| add(a, *p));
    let mean = mul(mean, 1.0 / pts.len() as f64);
    let mut cov = [[0.0; 3]; 3];
    for p in pts { let d = sub(*p, mean); for i in 0..3 { for j in 0..3 { cov[i][j] += d[i] * d[j]; } } }
    let (vals, vecs) = eigen3(cov);
    (vecs[0], vals[0].max(0.0).sqrt())
}

/// A flat plate's points stood 1 cm apart across it, which Qhull and Jolt both refuse flat.
fn thicken(pts: &[V3]) -> Vec<V3> {
    let (n, s) = thin_axis(pts);
    if s / (pts.len() as f64).sqrt() > 0.004 { return pts.to_vec(); }
    pts.iter().map(|p| add(*p, mul(n, 0.006))).chain(pts.iter().map(|p| sub(*p, mul(n, 0.006)))).collect()
}

fn hull_of(pts: &[V3]) -> Option<Hull> { convex_hull(&thicken(pts)) }

/// The triangles either side of the plane `axis` = `c`, a crossing one cut along it.
fn split_tris(tris: &[Tri], axis: usize, c: f64) -> (Vec<Tri>, Vec<Tri>) {
    let (mut left, mut right) = (vec![], vec![]);
    for t in tris {
        let s = [t[0][axis] - c, t[1][axis] - c, t[2][axis] - c];
        let lo = s.iter().all(|v| *v <= 0.0);
        let hi = s.iter().all(|v| *v >= 0.0);
        if lo { left.push(*t); continue; }
        if hi { right.push(*t); continue; }
        for (side, keep) in [(&mut left, (|v: f64| v <= 0.0) as fn(f64) -> bool), (&mut right, (|v: f64| v >= 0.0) as fn(f64) -> bool)] {
            let mut poly: Vec<V3> = vec![];
            for k in 0..3 {
                let (p, q) = (t[k], t[(k + 1) % 3]);
                let (sp, sq) = (p[axis] - c, q[axis] - c);
                if keep(sp) { poly.push(p); }
                if (sp < 0.0 && 0.0 < sq) || (sq < 0.0 && 0.0 < sp) { poly.push(add(p, mul(sub(q, p), sp / (sp - sq)))); }
            }
            for k in 1..poly.len().saturating_sub(1) { side.push([poly[0], poly[k], poly[k + 1]]); }
        }
    }
    (left, right)
}

/// Points over the triangles no further than about `s` apart, and the triangle each lies on.
fn sample(tris: &[Tri], s: f64) -> (Vec<V3>, Vec<usize>) {
    let (mut pts, mut idx) = (vec![], vec![]);
    for (ti, t) in tris.iter().enumerate() {
        let l = (0..3).map(|k| { let d = sub(t[k], t[(k + 2) % 3]); dot(d, d).sqrt() }).fold(0.0, f64::max);
        let k = ((l / s).ceil() as i64).clamp(1, 400);
        for i in 0..=k { for j in 0..=(k - i) {
            let (u, v) = (i as f64 / k as f64, j as f64 / k as f64);
            pts.push(add(add(t[0], mul(sub(t[1], t[0]), u)), mul(sub(t[2], t[0]), v)));
            idx.push(ti);
        } }
    }
    (pts, idx)
}

/// What a body's smoothed top is measured against: the grid, its corner and the cells a walker fits under.
pub struct Reference { pub flat: Grid<f64>, pub x0: f64, pub z0: f64, pub hung: Grid<bool> }

/// Hulls (point arrays) standing within TOL of `tris`' top over most of their footprint, each stood plumb down to `floor` (the body's lowest drawn point) -- or,
/// where a walker fits under a hull that stands wholly HEADROOM over the floor, hung whole as drawn -- so that every side is a wall as a box's is.
fn fit(tris: &[Tri], floor: f64, rf: &Reference, depth: usize) -> Vec<Vec<V3>> {
    if tris.is_empty() { return vec![]; }
    let pts: Vec<V3> = tris.iter().flatten().copied().collect();
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [NEG; 3]);
    for p in &pts { for c in 0..3 { lo[c] = lo[c].min(p[c]); hi[c] = hi[c].max(p[c]); } }
    if (0..3).map(|c| hi[c] - lo[c]).fold(0.0, f64::max) < MIN_PART && depth == 0 { return vec![]; }
    let Some(hull) = hull_of(&pts) else { return vec![] };
    let (x0, z0) = (lo[0] - H, lo[2] - H);
    let (nx, nz) = (((hi[0] - x0 + H) / H).ceil() as usize, ((hi[2] - z0 + H) / H).ceil() as usize);
    let mtop0 = raster_top(tris, x0, z0, nx, nz, true);
    let own: Grid<bool> = Grid { nx, nz, a: mtop0.a.iter().map(|v| v.is_finite()).collect() };
    // where this group draws nothing, the body's smoothed top stands in: a crack it filled, a neighbour's top
    let cell_of = |x: f64, z: f64| ((((x - rf.x0) / H).floor() as i64).clamp(0, rf.flat.nx as i64 - 1) as usize, (((z - rf.z0) / H).floor() as i64).clamp(0, rf.flat.nz as i64 - 1) as usize);
    let mut mtop = Grid::new(nx, nz, NEG);
    let mut hang = Grid::new(nx, nz, false);
    for j in 0..nz { for i in 0..nx {
        let (bi, bj) = cell_of(x0 + (i as f64 + 0.5) * H, z0 + (j as f64 + 0.5) * H);
        let other = rf.flat.at(bi, bj);
        hang.set(i, j, rf.hung.at(bi, bj) && own.at(i, j));
        let v = mtop0.at(i, j);
        mtop.set(i, j, if v.is_finite() { v } else if other > floor { other } else { NEG });
    } }
    let (htop, hlow) = hull_span(&hull.equations, x0, z0, nx, nz);
    let mut err: Vec<f64> = vec![];
    for k in 0..nx * nz {
        if !htop.a[k].is_finite() { continue; }
        err.push(if mtop.a[k].is_finite() { htop.a[k] - mtop.a[k] } else { htop.a[k] - hlow.a[k] });
    }
    let small = hi[0] - lo[0] < MIN_SIDE && hi[2] - lo[2] < MIN_SIDE;
    let settled = !err.is_empty() && { let mut e = err.clone(); let p95 = percentile(&mut e, 95.0); p95 <= TOL && percentile(&mut e, 99.5) <= 3.0 * TOL };
    if small || depth >= MAX_DEPTH || err.is_empty() || settled {
        let top: Vec<V3> = hull.vertices.iter().map(|&i| hull.points[i]).collect();
        let plumb_y = floor.min(lo[1]);
        let plumb: Vec<V3> = top.iter().copied().chain(top.iter().map(|p| [p[0], plumb_y, p[2]])).collect();
        let any_hang = hang.a.iter().any(|b| *b);
        if !any_hang { return vec![plumb]; }
        let (n_hang, n_own) = (hang.a.iter().filter(|b| **b).count(), own.a.iter().filter(|b| **b).count());
        if 2 * n_hang > n_own && lo[1] >= floor + HEADROOM { return vec![top]; }
        let mut best: Option<(f64, usize, f64)> = None;
        if !(small || depth >= MAX_DEPTH) {
            for axis in [0usize, 2] {
                if hi[axis] - lo[axis] < MIN_SIDE { continue; }
                // per column (along the axis) the cells drawn and the share of them hung
                let ncol = if axis == 0 { nx } else { nz };
                let (mut count, mut hungc) = (vec![0usize; ncol], vec![0usize; ncol]);
                for j in 0..nz { for i in 0..nx { let c = if axis == 0 { i } else { j }; if own.at(i, j) { count[c] += 1; if hang.at(i, j) { hungc[c] += 1; } } } }
                let o = if axis == 0 { x0 } else { z0 };
                let cols: Vec<usize> = (0..ncol).filter(|c| count[*c] > 0).collect();
                for w in cols.windows(2) {
                    let (a, b) = (w[0], w[1]);
                    let jump = (hungc[b] as f64 / count[b] as f64 - hungc[a] as f64 / count[a] as f64).abs();
                    let at = o + (a as f64 + 1.0) * H;
                    let jump = if at < lo[axis] + 0.5 * MIN_SIDE || at > hi[axis] - 0.5 * MIN_SIDE { 0.0 } else { jump };
                    if best.map_or(true, |b| jump > b.0) { best = Some((jump, axis, at)); }
                }
            }
        }
        let Some(best) = best.filter(|b| b.0 > 0.0) else { return vec![plumb] };
        let (a, b) = split_tris(tris, best.1, best.2);
        let mut out = fit(&a, floor, rf, depth + 1);
        out.extend(fit(&b, floor, rf, depth + 1));
        return out;
    }
    // the cut: across the largest step of the drawn top between neighbouring cells, an empty cell standing at the group's floor, at least MIN_SIDE / 2 in from either
    // end, or else across the middle of the longer side
    let base: Grid<f64> = Grid { nx, nz, a: (0..nx * nz).map(|k| if mtop.a[k].is_finite() { mtop.a[k] } else { lo[1] }).collect() };
    let mut best: Option<(f64, usize, f64)> = None;
    for axis in [0usize, 2] {
        if hi[axis] - lo[axis] < MIN_SIDE { continue; }
        let (n_along, n_across, o) = if axis == 0 { (nx, nz, x0) } else { (nz, nx, z0) };
        let val = |a: usize, c: usize| if axis == 0 { base.at(a, c) } else { base.at(c, a) };
        // step[a]: the largest jump between along-cell a and a+1 over every across-cell
        let mut step: Vec<f64> = (0..n_along.saturating_sub(1)).map(|a| (0..n_across).map(|c| (val(a + 1, c) - val(a, c)).abs()).fold(0.0, f64::max)).collect();
        for (a, s) in step.iter_mut().enumerate() { let at = o + (a as f64 + 1.0) * H; if at < lo[axis] + 0.5 * MIN_SIDE || at > hi[axis] - 0.5 * MIN_SIDE { *s = 0.0; } }
        if step.is_empty() { continue; }
        let k = (0..step.len()).fold(0, |bk, k| if step[k] > step[bk] { k } else { bk });
        if best.map_or(true, |b| step[k] > b.0) { best = Some((step[k], axis, o + (k as f64 + 1.0) * H)); }
    }
    let (axis, c) = match best { Some(b) if b.0 >= TOL => (b.1, b.2), _ => { let axis = if hi[0] - lo[0] >= hi[2] - lo[2] { 0 } else { 2 }; (axis, 0.5 * (lo[axis] + hi[axis])) } };
    let (a, b) = split_tris(tris, axis, c);
    let mut out = fit(&a, floor, rf, depth + 1);
    out.extend(fit(&b, floor, rf, depth + 1));
    out
}

// ------------------------------------------------------------------------------------------------------------------------------ a body's drawn top

/// The drawn top of a body with every feature narrower than OPEN left out but a wall, and every crack narrower than CLOSE filled: a grey closing by a CLOSE disk, then the
/// larger of the openings by an OPEN disk and an OPEN square; what the opening cut is put back where it is a wall (a piece at least WALL long that stands on what is left
/// under it, with no gap taller than HANG over most of it).
fn smooth(top: &Grid<f64>, floor: f64, tris: &[Tri], x0: f64, z0: f64) -> Grid<f64> {
    let t0 = Grid { nx: top.nx, nz: top.nz, a: top.a.iter().map(|v| if v.is_finite() { *v } else { floor }).collect::<Vec<_>>() };
    let t = closing(&t0, &disk(0.5 * CLOSE));
    let n = (0.5 * OPEN / H) as i64;
    let (o1, o2) = (opening(&t, &disk(0.5 * OPEN)), opening(&t, &square(n)));
    let mut out = Grid { nx: t.nx, nz: t.nz, a: o1.a.iter().zip(o2.a.iter()).map(|(a, b)| a.max(*b)).collect::<Vec<_>>() };
    let mask = Grid { nx: t.nx, nz: t.nz, a: t.a.iter().zip(out.a.iter()).map(|(a, b)| a - b > 0.10).collect::<Vec<_>>() };
    let groups = label(&mask);
    if groups.is_empty() { return out; }
    // a plate thinner than a cell stands in one column and its top in the next: a cell takes its neighbours' gaps
    let gaps = column_gap(tris, x0, z0, &out, &t);
    let lab_gap = Grid { nx: t.nx, nz: t.nz, a: (0..t.nx * t.nz).map(|k| if mask.a[k] { gaps.a[k] } else { f64::INFINITY }).collect::<Vec<_>>() };
    let gap = min3(&lab_gap);
    for (cells, bb) in groups {
        let long = ((bb[1] - bb[0] + 1).max(bb[3] - bb[2] + 1)) as f64 * H >= WALL;
        if !long { continue; }
        let low = cells.iter().filter(|(i, j)| gap.at(*i, *j) <= HANG).count();
        if low as f64 / cells.len() as f64 >= 0.5 { for (i, j) in cells { out.set(i, j, t.at(i, j)); } }
    }
    out
}

/// Over each cell, the tallest stretch between `lo` and `hi` with nothing drawn in it.
fn column_gap(tris: &[Tri], x0: f64, z0: f64, lo: &Grid<f64>, hi: &Grid<f64>) -> Grid<f64> {
    let (nx, nz) = (lo.nx, lo.nz);
    let mut cols: Vec<Vec<f64>> = (0..nx * nz).map(|k| vec![lo.a[k], hi.a[k]]).collect();
    let (p, _) = sample(tris, 0.5 * H);
    for q in p {
        let (i, j) = (((q[0] - x0) / H).floor() as i64, ((q[2] - z0) / H).floor() as i64);
        if i < 0 || j < 0 || i >= nx as i64 || j >= nz as i64 { continue; }
        let k = j as usize * nx + i as usize;
        if q[1] > lo.a[k] && q[1] < hi.a[k] { cols[k].push(q[1]); }
    }
    let mut gap = Grid::new(nx, nz, 0.0);
    for (k, c) in cols.iter_mut().enumerate() {
        c.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        gap.a[k] = c.windows(2).map(|w| w[1] - w[0]).fold(0.0, f64::max);
    }
    gap
}

/// The triangles that stand within TOL of the smoothed top over at least half of their points: a post, a stack, a mirror or a handrail the smoothing took off goes; a
/// deck, a wall it kept and anything under a top stay.
fn trim(tris: &[Tri], flat: &Grid<f64>, x0: f64, z0: f64) -> Vec<Tri> {
    let (p, t) = sample(tris, H);
    let (mut under, mut total) = (vec![0usize; tris.len()], vec![0usize; tris.len()]);
    for (q, ti) in p.iter().zip(t.iter()) {
        let i = (((q[0] - x0) / H).floor() as i64).clamp(0, flat.nx as i64 - 1) as usize;
        let j = (((q[2] - z0) / H).floor() as i64).clamp(0, flat.nz as i64 - 1) as usize;
        total[*ti] += 1;
        if q[1] <= flat.at(i, j) + TOL { under[*ti] += 1; }
    }
    tris.iter().enumerate().filter(|(i, _)| total[*i] > 0 && under[*i] as f64 / total[*i] as f64 >= 0.5).map(|(_, t)| *t).collect()
}

/// A body's drawn top on the grid in its own frame (-inf where nothing is drawn), the grid's corner and the body's triangles; a margin of OPEN round it so the smoothing
/// reads the floor there.
fn body_top(tris: &[Tri]) -> (Grid<f64>, f64, f64) {
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [NEG; 3]);
    for p in tris.iter().flatten() { for c in 0..3 { lo[c] = lo[c].min(p[c]); hi[c] = hi[c].max(p[c]); } }
    let (x0, z0) = (lo[0] - OPEN, lo[2] - OPEN);
    let (nx, nz) = (((hi[0] + OPEN - x0) / H).ceil() as usize, ((hi[2] + OPEN - z0) / H).ceil() as usize);
    (raster_top(tris, x0, z0, nx, nz, true), x0, z0)
}

fn fib_dirs(n: usize) -> Vec<V3> {
    let mut d: Vec<V3> = (0..n).map(|i| {
        let k = i as f64 + 0.5;
        let phi = (1.0 - 2.0 * k / n as f64).acos();
        let th = std::f64::consts::PI * (1.0 + 5f64.sqrt()) * k;
        [th.cos() * phi.sin(), phi.cos(), th.sin() * phi.sin()]
    }).collect();
    for x in [-1.0, 0.0, 1.0] { for y in [-1.0, 0.0, 1.0] { for z in [-1.0, 0.0, 1.0] {
        let v: V3 = [x, y, z];
        let l = dot(v, v).sqrt();
        if l > 0.0 { d.push(mul(v, 1.0 / l)); }
    } } }
    d
}

fn round2(x: f64) -> f64 { (x * 100.0).round() / 100.0 }

/// The hull's points that stand furthest along each of the directions, at most about a hundred, to the centimetre the file keeps; a hull that comes out thinner than
/// 2 cm is stood that thick across its thin way (Jolt's hull builder asserts on a flat cloud).
fn decimate(pts: &[V3], dirs: &[V3]) -> Vec<V3> {
    let mut pts: Vec<V3> = pts.to_vec();
    if pts.len() > 32 {
        let mut keep: Vec<usize> = dirs.iter().map(|d| (0..pts.len()).fold(0, |b, i| if dot(pts[i], *d) > dot(pts[b], *d) { i } else { b })).collect();
        keep.sort_unstable(); keep.dedup();
        pts = keep.into_iter().map(|i| pts[i]).collect();
    }
    let uniq = |v: &[V3]| -> Vec<V3> {
        let mut r: Vec<V3> = v.iter().map(|p| [round2(p[0]) + 0.0, round2(p[1]) + 0.0, round2(p[2]) + 0.0]).collect();
        r.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        r.dedup();
        r
    };
    let out = uniq(&pts);
    let mean = mul(out.iter().fold([0.0; 3], |a, p| add(a, *p)), 1.0 / out.len() as f64);
    let (n, _) = thin_axis(&out.iter().map(|p| sub(*p, mean)).collect::<Vec<_>>());
    let spans: Vec<f64> = out.iter().map(|p| dot(sub(*p, mean), n)).collect();
    let span = spans.iter().cloned().fold(NEG, f64::max) - spans.iter().cloned().fold(f64::INFINITY, f64::min);
    if span < 0.02 { return uniq(&pts.iter().map(|p| add(*p, mul(n, 0.01))).chain(pts.iter().map(|p| sub(*p, mul(n, 0.01)))).collect::<Vec<_>>()); }
    out
}

/// One hull of the fit: its body, the part group it was fitted to and its points.
pub struct HullOut { pub body: usize, pub name: String, pub pts: Vec<V3> }

/// Each body's drawn top smoothed, its triangles the smoothing took off left out (`trim`), and each of its part groups cut into hulls (`fit`) standing plumb down to
/// the body's lowest drawn point but where a walker fits under them. `groups` is {(body index, group name): triangles in that body's frame}. With the area of drawn top
/// the smoothing cut over 10 cm, per body.
pub fn fit_bodies(groups: &BTreeMap<(usize, String), Vec<Tri>>, drawn: &dyn Fn(usize) -> bool) -> (Vec<HullOut>, BTreeMap<usize, f64>) {
    let (mut hulls, mut removed) = (vec![], BTreeMap::new());
    let n = (WALKER / H).round() as usize;
    let dirs = fib_dirs(64);
    let bodies: std::collections::BTreeSet<usize> = groups.keys().map(|k| k.0).collect();
    for k in bodies {
        let tris: Vec<Tri> = groups.iter().filter(|(key, _)| key.0 == k).flat_map(|(_, t)| t.iter().copied()).collect();
        let (top, x0, z0) = body_top(&tris);
        let floor = tris.iter().flatten().map(|p| p[1]).fold(f64::INFINITY, f64::min);
        let flat = smooth(&top, floor, &tris, x0, z0);
        let cut: usize = (0..top.a.len()).filter(|&i| (if top.a[i].is_finite() { top.a[i] } else { floor }) - flat.a[i] > 0.10).count();
        removed.insert(k, cut as f64 * H * H);
        if drawn(k) {
            let kept: Vec<(&(usize, String), Vec<Tri>)> = groups.iter().filter(|(key, _)| key.0 == k).map(|(key, part)| (key, trim(part, &flat, x0, z0))).collect();
            if kept.iter().all(|(_, t)| t.is_empty()) { continue; }
            let all: Vec<Tri> = kept.iter().flat_map(|(_, t)| t.iter().copied()).collect();
            let air = voxels(&all);
            for ((b, name), part) in &kept { for pts in fit_drawn(part, &air, 0) { hulls.push(HullOut { body: *b, name: name.clone(), pts: decimate(&pts, &dirs) }); } }
            continue;
        }
        // a walker fits under a hull that stands wholly HEADROOM over the floor: the cells where the drawn bottom is that high, kept where a walker-wide patch of them is
        let flipped: Vec<Tri> = tris.iter().map(|t| [[t[0][0], -t[0][1], t[0][2]], [t[1][0], -t[1][1], t[1][2]], [t[2][0], -t[2][1], t[2][2]]]).collect();
        let bottom = raster_top(&flipped, x0, z0, top.nx, top.nz, true);
        let raw = Grid { nx: top.nx, nz: top.nz, a: bottom.a.iter().map(|b| b.is_finite() && -*b >= floor + HEADROOM).collect::<Vec<_>>() };
        let hung = propagate(&bin_opening(&raw, n), &raw);
        let rf = Reference { flat: flat.clone(), x0, z0, hung };
        for ((b, name), part) in groups.iter().filter(|(key, _)| key.0 == k) {
            let kept = trim(part, &flat, x0, z0);
            for pts in fit(&kept, floor, &rf, 0) { hulls.push(HullOut { body: *b, name: name.clone(), pts: decimate(&pts, &dirs) }); }
        }
    }
    (hulls, removed)
}

// ------------------------------------------------------------------------------------------------------------------------------ the item: its bodies, its parts

type Mat = [[f64; 4]; 4];
const IDENT: Mat = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
fn mat_mul(a: &Mat, b: &Mat) -> Mat { let mut o = [[0.0; 4]; 4]; for i in 0..4 { for j in 0..4 { for k in 0..4 { o[i][j] += a[i][k] * b[k][j]; } } } o }
fn qmat(q: [f64; 4]) -> [[f64; 3]; 3] {
    let [x, y, z, w] = q;
    [[1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)], [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)], [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)]]
}

pub struct Part { pub name: String, pub parent: i64, pub local: Mat }
pub struct MeshData { pub parts: Vec<Part>, pub prims: Vec<[u32; 5]>, pub verts: Vec<V3>, pub idx: Vec<u32> }

fn u32_at(d: &[u8], o: usize) -> Result<u32, String> { d.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).ok_or_else(|| "is cut short".to_string()) }
fn f32_at(d: &[u8], o: usize) -> Result<f64, String> { d.get(o..o + 4).map(|b| f32::from_le_bytes(b.try_into().unwrap()) as f64).ok_or_else(|| "is cut short".to_string()) }

/// A packed model's part table, primitives, vertex positions and indices.
pub fn read_mesh(d: &[u8]) -> Result<MeshData, String> {
    if d.len() < 24 || &d[0..4] != b"DIGM" { return Err("is not a packed model (.mesh) of the game's".into()); }
    let version = u32_at(d, 4)?;
    let (np, npr, nv, ni) = (u32_at(d, 8)? as usize, u32_at(d, 12)? as usize, u32_at(d, 16)? as usize, u32_at(d, 20)? as usize);
    let mut parts = vec![];
    for i in 0..np {
        let o = 24 + 64 * i;
        let name_bytes = d.get(o..o + 32).ok_or("is cut short in its part table")?;
        let name = String::from_utf8_lossy(name_bytes.split(|b| *b == 0).next().unwrap_or(&[])).to_string();
        let parent = u32_at(d, o + 32)? as i32 as i64;
        if parent < -1 || parent >= i as i64 { return Err(format!("is not a packed model: part {:?} hangs from part {}, which is no part before it", name, parent)); }
        let (ox, oy, oz) = (f32_at(d, o + 36)?, f32_at(d, o + 40)?, f32_at(d, o + 44)?);
        let q = [f32_at(d, o + 48)?, f32_at(d, o + 52)?, f32_at(d, o + 56)?, f32_at(d, o + 60)?];
        let r = qmat(q);
        let mut local = IDENT;
        for a in 0..3 { for b in 0..3 { local[a][b] = r[a][b]; } }
        local[0][3] = ox; local[1][3] = oy; local[2][3] = oz;
        parts.push(Part { name, parent, local });
    }
    let mut at = 24 + 64 * np;
    let mut prims = vec![];
    for _ in 0..npr { let mut p = [0u32; 5]; for (k, x) in p.iter_mut().enumerate() { *x = u32_at(d, at + 4 * k)?; } prims.push(p); at += 20; }
    let vw = if version >= 2 { 7 } else { 6 };
    let mut verts = Vec::with_capacity(nv);
    for i in 0..nv { let o = at + i * vw * 4; verts.push([f32_at(d, o)?, f32_at(d, o + 4)?, f32_at(d, o + 8)?]); }
    at += nv * vw * 4;
    let mut idx = Vec::with_capacity(ni);
    for i in 0..ni { idx.push(u32_at(d, at + 4 * i)?); }
    Ok(MeshData { parts, prims, verts, idx })
}

fn axis_word(w: &str) -> Option<V3> { Some(match w { "forward" => [0.0, 0.0, 1.0], "back" => [0.0, 0.0, -1.0], "left" => [1.0, 0.0, 0.0], "right" => [-1.0, 0.0, 0.0], "up" => [0.0, 1.0, 0.0], "down" => [0.0, -1.0, 0.0], _ => return None }) }

/// `[model] offset` and `axes` as the matrix taking the asset's frame to the item's.
fn model_frame(model: &toml::Table) -> Result<Mat, String> {
    let words: Vec<String> = match model.get("axes").and_then(|v| v.as_array()) { Some(a) => a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect(), None => vec!["left".into(), "up".into(), "forward".into()] };
    let cols: Option<Vec<V3>> = words.iter().map(|w| axis_word(w)).collect();
    let Some(cols) = cols.filter(|c| c.len() == 3) else { return Err("[model] axes must be three of forward, back, left, right, up, down".into()) };
    let c = cross(cols[0], cols[1]);
    if (0..3).any(|i| (c[i] - cols[2][i]).abs() > 1e-6) { return Err("[model] axes is not a right-handed turn of the item's".into()); }
    let mut f = IDENT;
    for i in 0..3 { for j in 0..3 { f[i][j] = cols[j][i]; } }
    if let Some(o) = model.get("offset").and_then(|v| v.as_array()) {
        if o.len() != 3 { return Err("[model] offset must be [x, y, z]".into()); }
        for i in 0..3 { f[i][3] = o[i].as_float().or_else(|| o[i].as_integer().map(|x| x as f64)).ok_or("[model] offset must be [x, y, z]")?; }
    }
    Ok(f)
}

fn strs(v: Option<&toml::Value>) -> Vec<String> { v.and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect()).unwrap_or_default() }
fn tables<'a>(t: &'a toml::Table, k: &str) -> Vec<&'a toml::Table> { t.get(k).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_table()).collect()).unwrap_or_default() }
fn sv<'a>(t: &'a toml::Table, k: &str) -> Option<&'a str> { t.get(k).and_then(|v| v.as_str()) }

/// The parts the rig poses between two others: each cylinder's four, each pinned ram's three, each rocker and its link, the hoses' segment and each chain's link.
fn rig_skips(rig: &toml::Table, names: &[String]) -> Result<HashSet<String>, String> {
    let mut out: HashSet<String> = HashSet::new();
    for r in tables(rig, "cylinder") { for k in ["base", "end", "barrel", "shaft"] { if let Some(s) = sv(r, k) { out.insert(s.into()); } } }
    for r in tables(rig, "pinned_ram") { for k in ["barrel", "rod", "sleeve"] { if let Some(s) = sv(r, k) { out.insert(s.into()); } } }
    for r in tables(rig, "telescope") { out.extend(strs(r.get("parts"))); }
    for r in tables(rig, "rocker_link") { for k in ["rocker", "link"] { if let Some(s) = sv(r, k) { out.insert(s.into()); } } }
    for r in tables(rig, "chain") { if let Some(s) = sv(r, "part") { out.insert(s.into()); } }
    if rig.get("hose").map_or(false, |h| h.as_array().map_or(true, |a| !a.is_empty())) {
        out.insert(rig.get("hoses").and_then(|h| h.as_table()).and_then(|h| sv(h, "segment")).unwrap_or("hose_segment").to_string());
    }
    let mut missing: Vec<&String> = out.iter().filter(|n| !names.contains(n)).collect();
    missing.sort();
    if !missing.is_empty() { return Err(format!("the rig names {}, no part of the model", missing.iter().map(|m| format!("{:?}", m)).collect::<Vec<_>>().join(", "))); }
    Ok(out)
}

/// Each part's body index: the body whose part, or gimbal axis's part, is the part itself or the nearest it hangs from, or that the rig poses it on, the first body where none is.
fn part_bodies(item: &toml::Table, parts: &[Part], rig: &toml::Table) -> Result<Vec<usize>, String> {
    let bodies = tables(item, "body");
    let index: HashMap<&str, usize> = bodies.iter().enumerate().filter_map(|(k, b)| sv(b, "name").map(|n| (n, k))).collect();
    let mut rides: HashMap<String, usize> = HashMap::new();
    // [model] frames: a `{ body }` frame's body, a `{ tailgate }` frame its container's
    let containers: HashMap<&str, &str> = tables(item, "container").iter().filter_map(|c| Some((sv(c, "name")?, sv(c, "body")?))).collect();
    let gates: HashMap<&str, &str> = tables(item, "tailgate").iter().filter_map(|g| Some((sv(g, "name")?, *containers.get(sv(g, "container")?)?))).collect();
    let mut frames: Vec<usize> = vec![];
    if let Some(fr) = item.get("model").and_then(|m| m.as_table()).and_then(|m| m.get("frames")).and_then(|f| f.as_array()) {
        for f in fr.iter().filter_map(|f| f.as_table()) {
            let body = sv(f, "body").or_else(|| sv(f, "tailgate").and_then(|g| gates.get(g).copied())).unwrap_or("");
            frames.push(*index.get(body).ok_or_else(|| format!("[model] frames names {:?}, no body", body))?);
        }
    }
    // each wheel's body in the order the game hands the rig its hubs: body by body, the bodies in the order of their first [[axle]] row, each its right wheel then its left
    let mut axle_bodies: Vec<usize> = vec![];
    for a in tables(item, "axle") { axle_bodies.push(*index.get(sv(a, "body").unwrap_or("")).ok_or_else(|| format!("[[axle]] {:?} has no body", sv(a, "name").unwrap_or("")))?); }
    let mut order: Vec<usize> = vec![];
    for b in &axle_bodies { if !order.contains(b) { order.push(*b); } }
    let hubs: Vec<usize> = order.iter().flat_map(|k| std::iter::repeat(*k).take(2 * axle_bodies.iter().filter(|x| *x == k).count())).collect();
    for kind in ["posed", "rigid_axle", "beam"] {
        for r in tables(rig, kind) {
            let (Some(p), Some(f)) = (sv(r, "part"), r.get("frame").and_then(|v| v.as_integer())) else { continue };
            rides.insert(p.into(), *frames.get(f as usize).ok_or("a rig row names a frame the item has not")?);
        }
    }
    for r in tables(rig, "road_wheel") {
        let (Some(p), Some(w)) = (sv(r, "part"), r.get("wheel").and_then(|v| v.as_integer())) else { continue };
        rides.insert(p.into(), *hubs.get(w as usize).ok_or("a road wheel names a hub the item has not")?);
    }
    for (k, b) in bodies.iter().enumerate() { if let Some(p) = sv(b, "part") { rides.insert(p.into(), k); } }
    for j in tables(item, "joint") {
        if sv(j, "kind") != Some("gimbal") { continue; }
        for a in tables_of(j, "axes") {
            if let Some(p) = sv(a, "part") {
                let c = sv(j, "child").and_then(|c| index.get(c)).ok_or_else(|| format!("[[joint]] {:?} has no child body", sv(j, "name").unwrap_or("")))?;
                rides.insert(p.into(), *c);
            }
        }
    }
    let names: Vec<&str> = parts.iter().map(|p| p.name.as_str()).collect();
    for n in rides.keys() { if !names.contains(&n.as_str()) { return Err(format!("part {:?} names no part of the model", n)); } }
    let mut out: Vec<usize> = vec![];
    for (i, p) in parts.iter().enumerate() { let _ = i; out.push(rides.get(&p.name).copied().unwrap_or(if p.parent >= 0 { out[p.parent as usize] } else { 0 })); }
    Ok(out)
}

fn tables_of<'a>(t: &'a toml::Table, k: &str) -> Vec<&'a toml::Table> { tables(t, k) }

/// The parts `[model] leave_out` and `leave_out_named` keep from being drawn, as `ModelRig::draws` keeps them: each part a prefix begins or a name names and what hangs
/// from it, but a part a body, a gimbal axis or the seat draws.
fn left_out(item: &toml::Table, model: &toml::Table, parts: &[Part]) -> Vec<bool> {
    let prefixes = strs(model.get("leave_out"));
    let named: HashSet<String> = strs(model.get("leave_out_named")).into_iter().collect();
    let mut nodes: HashSet<String> = tables(item, "body").iter().filter_map(|b| sv(b, "part").map(String::from)).collect();
    for j in tables(item, "joint") { for a in tables(j, "axes") { if let Some(p) = sv(a, "part") { nodes.insert(p.into()); } } }
    for s in tables(item, "seat") { if let Some(p) = sv(s, "part") { nodes.insert(p.into()); } }
    let mut gone: Vec<bool> = vec![];
    for p in parts {
        let by_parent = p.parent >= 0 && gone[p.parent as usize] && !nodes.contains(&p.name);
        gone.push(prefixes.iter().any(|x| p.name.starts_with(x.as_str())) || named.contains(&p.name) || by_parent);
    }
    gone
}

/// The model's drawn triangles at rest in each body's frame, grouped by body and by the part's name with its digits as `#`, and each body's count of drawn parts.
fn item_groups(m: &MeshData, frame: &Mat, body_of: &[usize], gone: &[bool], origins: &[V3], skip: &Option<String>, rig_skip: &HashSet<String>) -> Result<(BTreeMap<(usize, String), Vec<Tri>>, BTreeMap<usize, usize>), String> {
    let mut bind: Vec<Mat> = vec![];
    for p in &m.parts { bind.push(if p.parent >= 0 { mat_mul(&bind[p.parent as usize], &p.local) } else { p.local }); }
    let mut out: Vec<bool> = vec![];
    for (i, p) in m.parts.iter().enumerate() {
        let skipped = skip.as_ref().map_or(false, |s| matches_pattern(s, &p.name));
        out.push(rig_skip.contains(&p.name) || skipped || (p.parent >= 0 && out[p.parent as usize]) || gone[i]);
    }
    let (mut groups, mut drawn): (BTreeMap<(usize, String), Vec<Tri>>, BTreeMap<usize, HashSet<usize>>) = (BTreeMap::new(), BTreeMap::new());
    for [part, _, first, count, base] in &m.prims {
        let part = *part as usize;
        if part >= m.parts.len() || out[part] || *count == 0 { continue; }
        let xf = mat_mul(frame, &bind[part]);
        let k = body_of[part];
        let run = m.idx.get(*first as usize..(*first + *count) as usize).ok_or("cannot be read as a packed model (a primitive reaches past the indices)")?;
        let pts: Vec<V3> = run.iter().map(|i| {
            let v = m.verts.get((*i + *base) as usize).copied().unwrap_or([0.0; 3]);
            let w = [0, 1, 2].map(|r| xf[r][0] * v[0] + xf[r][1] * v[1] + xf[r][2] * v[2] + xf[r][3]);
            sub(w, origins[k])
        }).collect();
        let name: String = { let mut s = String::new(); let mut digits = false; for c in m.parts[part].name.chars() { if c.is_ascii_digit() { if !digits { s.push('#'); } digits = true; } else { digits = false; s.push(c); } } s };
        groups.entry((k, name)).or_default().extend(pts.chunks_exact(3).map(|t| [t[0], t[1], t[2]]));
        drawn.entry(k).or_default().insert(part);
    }
    Ok((groups, drawn.into_iter().map(|(k, v)| (k, v.len())).collect()))
}

/// A skip pattern: alternatives split by `|`, each a text the name must contain, begin with (`^text`) or end with (`text$`).
fn matches_pattern(pat: &str, name: &str) -> bool {
    pat.split('|').filter(|a| !a.is_empty()).any(|a| {
        let (a, start) = match a.strip_prefix('^') { Some(r) => (r, true), None => (a, false) };
        let (a, end) = match a.strip_suffix('$') { Some(r) => (r, true), None => (a, false) };
        match (start, end) { (true, true) => name == a, (true, false) => name.starts_with(a), (false, true) => name.ends_with(a), _ => name.contains(a) }
    })
}

fn fnv1a64(data: &[u8]) -> u64 { crate::farcopy::fnv1a64(data) }

fn surface_text(item_file: &str, mesh: &str, data: &[u8], hulls: &[(usize, &str, &Vec<V3>)]) -> String {
    let mut lines: Vec<String> = vec![
        format!("# The walk surface of {} (mods/README.md's \"The walk surface\"): written by the Dirt Town Mod Suite's walk fit (a port of tools/mod_walk.py) from {}", mesh, item_file),
        format!("# and {}. Each hull is its points in the frame of body `body`, from 0 in the item's [[body]] order, about", mesh),
        "# its origin, fitted to the drawn part named. mesh_hash is the FNV-1a 64 of the .mesh's bytes it was fitted to.".into(),
        String::new(), format!("mesh_hash = \"{:016x}\"", fnv1a64(data)), String::new(),
    ];
    for (k, name, pts) in hulls {
        let flat: Vec<String> = pts.iter().flat_map(|p| p.iter()).map(|v| { let s = format!("{:.2}", v + 0.0); if s == "-0.00" { "0.00".to_string() } else { s } }).collect();
        lines.extend([ "[[hull]]".into(), format!("body = {}", k), format!("part = \"{}\"", name), format!("points = [{}]", flat.join(", ")), String::new()]);
    }
    lines.join("\n")
}

/// The game's reader's caps a model can exceed, each refused with what to do about it.
fn check_surface(hulls: &[(usize, &str, &Vec<V3>)], text: &str) -> Result<(), String> {
    if hulls.is_empty() { return Err(format!("the fit left no hull, every drawn part being smaller than about 8 cm or left out: the game's reader takes 1 to {}", WALK_HULLS)); }
    if hulls.len() > WALK_HULLS { return Err(format!("the fit made {} hulls, over the game's {}: leave parts out with a skip pattern", hulls.len(), WALK_HULLS)); }
    let mut total = 0;
    for (n, (k, name, pts)) in hulls.iter().enumerate() {
        let n = n + 1;
        if pts.len() < 4 { return Err(format!("hull {} ({}) has {} points, under the game's 4: leave the part out", n, name, pts.len())); }
        let reach = pts.iter().flat_map(|p| p.iter()).map(|v| round2(*v).abs()).fold(0.0, f64::max);
        if reach > WALK_REACH { return Err(format!("hull {} ({}) reaches {:.2} m from body {}'s origin, over {}: give the body an origin nearer its parts", n, name, reach, k, WALK_REACH)); }
        total += pts.len();
    }
    if total > WALK_POINTS { return Err(format!("the surface has {} points, over the game's {}: leave parts out", total, WALK_POINTS)); }
    if text.len() > WALK_BYTES { return Err(format!("the surface is {} bytes, over the game's {}: leave parts out", text.len(), WALK_BYTES)); }
    Ok(())
}

/// What `make_for_mod` made: each walk surface's file and a summary line, and notes for items that get none.
pub struct Made { pub files: Vec<(String, String)>, pub notes: Vec<String> }

fn plain(name: &str, what: &str, ext: &str) -> Result<(), String> {
    if name.is_empty() || Path::new(name).file_name().map_or(true, |n| n != name) || !name.ends_with(ext) { return Err(format!("{} {:?} is not the plain name of a {} beside it", what, name, if ext.is_empty() { "file".to_string() } else { format!("{} file", ext) })); }
    Ok(())
}

/// Fit the walk surface of every item of a mod folder whose `[model]` names a `file` and a `walk`, as `tools/mod_walk.py` does, and write each to the file `[model] walk`
/// names. `skip` leaves out every part whose name, or the name of a part it hangs from, contains the text; `drawn` (bodies held to their drawn shape) is not supported yet.
/// Writes nothing unless every item passes.
pub fn make_for_mod(folder: &Path, skip: Option<&str>, drawn: &[String]) -> Result<Made, String> {
    let read = |p: &Path| -> Result<toml::Table, String> { std::fs::read_to_string(p).map_err(|e| format!("{}: cannot be read ({})", p.display(), e))?.parse::<toml::Table>().map_err(|e| format!("{}: is not TOML: {}", p.display(), e)) };
    let manifest = folder.join("mod.toml");
    let man = read(&manifest).map_err(|_| format!("{}: holds no mod.toml", folder.display()))?;
    let entries = man.get("item").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let (mut notes, mut jobs) = (vec![], vec![]);
    let mut item_files: Vec<String> = vec![];
    for e in entries.iter().filter_map(|e| e.as_table()) {
        let name = sv(e, "file").unwrap_or("");
        plain(name, "[[item]] file", "").map_err(|e| format!("{}: {}", manifest.display(), e))?;
        item_files.push(name.to_lowercase());
    }
    for e in entries.iter().filter_map(|e| e.as_table()) {
        let name = sv(e, "file").unwrap_or("");
        let path = folder.join(name);
        let item = read(&path)?;
        let Some(model) = item.get("model").and_then(|m| m.as_table()) else { continue };
        let Some(file) = sv(model, "file") else { continue };
        plain(file, "[model] file", "").map_err(|e| format!("{}: {}", path.display(), e))?;
        let Some(walk) = sv(model, "walk") else {
            notes.push(format!("{}: its [model] names no walk, so the game reads no walk surface for it and a player on foot meets its boxes: none fitted; add walk = \"<file>.walk.toml\" to [model] to fit one", path.display()));
            continue;
        };
        plain(walk, "[model] walk", ".toml").map_err(|e| format!("{}: {}", path.display(), e))?;
        if walk.to_lowercase() == "mod.toml" || item_files.contains(&walk.to_lowercase()) { return Err(format!("{}: the walk surface {} would write over the manifest or an item's file: name another file in [model] walk", path.display(), walk)); }
        let (file, walk, rig_name) = (file.to_string(), walk.to_string(), sv(model, "rig").map(String::from));
        jobs.push((path, item, file, walk, rig_name));
    }
    if jobs.is_empty() { return Err(format!("{}: no item's [model] names a walk surface, so there is none to fit", manifest.display())); }
    for b in drawn { if !jobs.iter().any(|(_, item, ..)| tables(item, "body").iter().any(|x| sv(x, "name") == Some(b.as_str()))) { return Err(format!("--drawn {} names no [[body]] of any item", b)); } }
    let mut done: Vec<(String, String, String)> = vec![];
    for (item_path, item, file, walk, rig_file) in &jobs {
        let model = item.get("model").and_then(|m| m.as_table()).unwrap();
        let mesh_path = folder.join(file);
        let data = std::fs::read(&mesh_path).map_err(|_| format!("{}: is not in the mod's folder", mesh_path.display()))?;
        let rig = match rig_file { Some(r) => { plain(r, "[model] rig", "").map_err(|e| format!("{}: {}", item_path.display(), e))?; read(&folder.join(r))? } None => toml::Table::new() };
        let m = read_mesh(&data).map_err(|e| format!("{}: {}", mesh_path.display(), e))?;
        let body_names_all: Vec<String> = tables(item, "body").iter().map(|b| sv(b, "name").unwrap_or("").to_string()).collect();
        let origins: Vec<V3> = tables(item, "body").iter().map(|b| b.get("origin").and_then(|o| o.as_array()).map(|a| [0, 1, 2].map(|i| a.get(i).and_then(|x| x.as_float().or_else(|| x.as_integer().map(|n| n as f64))).unwrap_or(0.0))).unwrap_or([0.0; 3])).collect();
        if origins.is_empty() { return Err(format!("{}: has no [[body]]", item_path.display())); }
        let names: Vec<String> = m.parts.iter().map(|p| p.name.clone()).collect();
        let frame = model_frame(model).map_err(|e| format!("{}: {}", item_path.display(), e))?;
        let body_of = part_bodies(item, &m.parts, &rig).map_err(|e| format!("{}: {}", item_path.display(), e))?;
        let skips = rig_skips(&rig, &names).map_err(|e| format!("{}: {}", item_path.display(), e))?;
        let gone = left_out(item, model, &m.parts);
        let (groups, counts) = item_groups(&m, &frame, &body_of, &gone, &origins, &skip.map(String::from), &skips).map_err(|e| format!("{}: {}", mesh_path.display(), e))?;
        if groups.is_empty() { return Err(format!("{}: every drawn part is left out: nothing is left to fit", mesh_path.display())); }
        let held: HashSet<usize> = drawn.iter().filter_map(|b| body_names_all.iter().position(|n| n == b)).collect();
        let (hulls, removed) = fit_bodies(&groups, &|k| held.contains(&k));
        // `[model] walk_bodies` renumbers the bodies where it is stated
        let body_names: Vec<String> = tables(item, "body").iter().map(|b| sv(b, "name").unwrap_or("").to_string()).collect();
        let order = strs(model.get("walk_bodies"));
        let mut numbered: Vec<(usize, &str, &Vec<V3>)> = vec![];
        for h in &hulls {
            let k = if order.is_empty() { h.body } else {
                let nm = &body_names[h.body];
                order.iter().position(|o| o == nm).ok_or_else(|| format!("{}: the fit puts hull {} on body {:?}, which [model] walk_bodies does not name: name it there or leave the part out with a skip pattern", mesh_path.display(), h.name, nm))?
            };
            numbered.push((k, h.name.as_str(), &h.pts));
        }
        let item_name = item_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let text = surface_text(&item_name, &file, &data, &numbered);
        check_surface(&numbered, &text).map_err(|e| format!("{}: {}", mesh_path.display(), e))?;
        let per: Vec<usize> = (0..body_names.len()).map(|k| hulls.iter().filter(|h| h.body == k).count()).collect();
        let line = format!("{}: {} hulls, hulls per body {:?}, parts per body {:?}, m2 of drawn top cut over 10 cm per body {:?} -> {}", item_name.trim_end_matches(".toml"), hulls.len(), per, counts, removed.iter().map(|(k, v)| (*k, (v * 100.0).round() / 100.0)).collect::<Vec<_>>(), walk);
        done.push((walk.clone(), text, line));
    }
    let mut files = vec![];
    for (out, text, line) in done {
        std::fs::write(folder.join(&out), text).map_err(|e| format!("{}: {}", out, e))?;
        files.push((out, line));
    }
    Ok(Made { files, notes })
}

#[allow(dead_code)]
fn _unused(_: PathBuf) {}

// ------------------------------------------------------------------------------------------------------------------------------ a body held to its drawn shape

/// The air round a drawn shape on an H voxel grid: each air voxel's centre and its distance to the nearest solid one, and the whole distance grid. A bucket's inside
/// is air, open to the grid's edge through its mouth; a closed part's inside is not.
pub struct Air { c: Vec<V3>, d: Vec<f64>, grid: Vec<f64>, dims: [usize; 3], o: V3 }

/// Felzenszwalb's exact squared-distance transform along one line.
fn edt_line(f: &[f64], out: &mut [f64]) {
    let n = f.len();
    let (mut v, mut z) = (vec![0usize; n], vec![0.0f64; n + 1]);
    let mut k = 0usize;
    z[0] = NEG; z[1] = f64::INFINITY;
    let inf_free: Vec<usize> = (0..n).filter(|i| f[*i].is_finite()).collect();
    if inf_free.is_empty() { for o in out.iter_mut() { *o = f64::INFINITY; } return; }
    v[0] = inf_free[0];
    for &q in &inf_free[1..] {
        loop {
            let p = v[k];
            let s = ((f[q] + (q * q) as f64) - (f[p] + (p * p) as f64)) / (2.0 * q as f64 - 2.0 * p as f64);
            if s <= z[k] && k > 0 { k -= 1; continue; }
            if s <= z[k] { v[0] = q; z[0] = NEG; z[1] = f64::INFINITY; break; }
            k += 1; v[k] = q; z[k] = s; z[k + 1] = f64::INFINITY;
            break;
        }
    }
    let mut j = 0usize;
    for q in 0..n {
        while z[j + 1] < q as f64 { j += 1; }
        let p = v[j];
        out[q] = (q as f64 - p as f64).powi(2) + f[p];
    }
}

fn voxels(tris: &[Tri]) -> Air {
    let pts: Vec<V3> = tris.iter().flatten().copied().collect();
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [NEG; 3]);
    for p in &pts { for c in 0..3 { lo[c] = lo[c].min(p[c]); hi[c] = hi[c].max(p[c]); } }
    let o = [lo[0] - 2.0 * H, lo[1] - 2.0 * H, lo[2] - 2.0 * H];
    let dims = [0, 1, 2].map(|c| ((hi[c] + 2.0 * H - o[c]) / H).ceil() as usize + 1);
    let at = |i: usize, j: usize, k: usize| (k * dims[1] + j) * dims[0] + i;
    let mut solid = vec![false; dims[0] * dims[1] * dims[2]];
    let (s, _) = sample(tris, 0.5 * H);
    for p in s {
        let ijk = [0, 1, 2].map(|c| ((p[c] - o[c]) / H).floor() as i64);
        if (0..3).all(|c| ijk[c] >= 0 && ijk[c] < dims[c] as i64) { solid[at(ijk[0] as usize, ijk[1] as usize, ijk[2] as usize)] = true; }
    }
    // fill holes: air that no path of air joins to the grid's edge is inside a closed shell
    let mut outside = vec![false; solid.len()];
    let mut stack: Vec<[usize; 3]> = vec![];
    for k in 0..dims[2] { for j in 0..dims[1] { for i in 0..dims[0] {
        if (i == 0 || j == 0 || k == 0 || i == dims[0] - 1 || j == dims[1] - 1 || k == dims[2] - 1) && !solid[at(i, j, k)] { outside[at(i, j, k)] = true; stack.push([i, j, k]); }
    } } }
    while let Some([i, j, k]) = stack.pop() {
        for (di, dj, dk) in [(1i64, 0i64, 0i64), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
            let (x, y, z) = (i as i64 + di, j as i64 + dj, k as i64 + dk);
            if x < 0 || y < 0 || z < 0 || x >= dims[0] as i64 || y >= dims[1] as i64 || z >= dims[2] as i64 { continue; }
            let a = at(x as usize, y as usize, z as usize);
            if !solid[a] && !outside[a] { outside[a] = true; stack.push([x as usize, y as usize, z as usize]); }
        }
    }
    let air_cell: Vec<bool> = outside;
    // the distance of every cell to the nearest solid one, in metres (an EDT of the not-solid cells over the filled shape)
    let mut f: Vec<f64> = (0..solid.len()).map(|a| if air_cell[a] { f64::INFINITY } else { 0.0 }).collect();
    let mut tmp = vec![0.0f64; dims[0].max(dims[1]).max(dims[2])];
    for axis in 0..3 {
        let (n, stride): (usize, usize) = match axis { 0 => (dims[0], 1), 1 => (dims[1], dims[0]), _ => (dims[2], dims[0] * dims[1]) };
        let lines: Vec<(usize, usize)> = match axis { 0 => (0..dims[2]).flat_map(|k| (0..dims[1]).map(move |j| (j, k))).collect(), 1 => (0..dims[2]).flat_map(|k| (0..dims[0]).map(move |i| (i, k))).collect(), _ => (0..dims[1]).flat_map(|j| (0..dims[0]).map(move |i| (i, j))).collect() };
        for (a, b) in lines {
            let base = match axis { 0 => at(0, a, b), 1 => at(a, 0, b), _ => at(a, b, 0) };
            let line: Vec<f64> = (0..n).map(|q| f[base + q * stride]).collect();
            edt_line(&line, &mut tmp[..n]);
            for q in 0..n { f[base + q * stride] = tmp[q]; }
        }
    }
    let grid: Vec<f64> = f.iter().map(|v| if v.is_finite() { v.sqrt() * H } else { f64::INFINITY }).collect();
    let (mut c, mut d) = (vec![], vec![]);
    for k in 0..dims[2] { for j in 0..dims[1] { for i in 0..dims[0] {
        let a = at(i, j, k);
        if air_cell[a] { c.push([o[0] + (i as f64 + 0.5) * H, o[1] + (j as f64 + 0.5) * H, o[2] + (k as f64 + 0.5) * H]); d.push(grid[a]); }
    } } }
    Air { c, d, grid, dims, o }
}

fn inside(eq: &[[f64; 4]], p: V3) -> bool { eq.iter().all(|e| e[0] * p[0] + e[1] * p[1] + e[2] * p[2] + e[3] <= 1e-9) }

/// Hulls standing within TOL of `tris`, a group of a body that turns far from the attitude it is fitted at: a hull is kept where its surface, what the walker meets, lies
/// within TOL of the drawn shape over 95 % of it and within 3 TOL over 99.5 %, or where it is under MIN_SIDE every way, and is otherwise cut across whichever axis, height
/// among them, and place, a cell apart, leaves its two halves holding the least air by depth.
fn fit_drawn(tris: &[Tri], air: &Air, depth: usize) -> Vec<Vec<V3>> {
    if tris.is_empty() { return vec![]; }
    let pts: Vec<V3> = tris.iter().flatten().copied().collect();
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [NEG; 3]);
    for p in &pts { for c in 0..3 { lo[c] = lo[c].min(p[c]); hi[c] = hi[c].max(p[c]); } }
    let ext = (0..3).map(|c| hi[c] - lo[c]).fold(0.0, f64::max);
    if ext < MIN_PART && depth == 0 { return vec![]; }
    let Some(hull) = hull_of(&pts) else { return vec![] };
    let held: Vec<usize> = (0..air.c.len()).filter(|&i| inside(&hull.equations, air.c[i])).collect();
    let (c, d): (Vec<V3>, Vec<f64>) = (held.iter().map(|&i| air.c[i]).collect(), held.iter().map(|&i| air.d[i]).collect());
    // the surface's distance from the drawn shape, each point weighted by the area it stands for
    let faces: Vec<Tri> = hull.simplices.iter().map(|s| [hull.points[s[0]], hull.points[s[1]], hull.points[s[2]]]).collect();
    let (s, t) = sample(&faces, H);
    let area: Vec<f64> = faces.iter().map(|f| 0.5 * { let x = cross(sub(f[1], f[0]), sub(f[2], f[0])); dot(x, x).sqrt() }).collect();
    let mut per = vec![0usize; faces.len()];
    for ti in &t { per[*ti] += 1; }
    let weight: Vec<f64> = t.iter().map(|ti| area[*ti] / per[*ti] as f64).collect();
    let off: Vec<f64> = s.iter().map(|p| {
        let ijk = [0, 1, 2].map(|c| (((p[c] - air.o[c]) / H).floor() as i64).clamp(0, air.dims[c] as i64 - 1) as usize);
        air.grid[(ijk[2] * air.dims[1] + ijk[1]) * air.dims[0] + ijk[0]]
    }).collect();
    let total: f64 = weight.iter().sum::<f64>().max(1e-12);
    let far = |r: f64| weight.iter().zip(off.iter()).filter(|(_, o)| **o > r).map(|(w, _)| *w).sum::<f64>() / total;
    if ext < MIN_SIDE || depth >= MAX_DEPTH || (far(TOL) <= 0.05 && far(3.0 * TOL) <= 0.005) { return vec![hull.vertices.iter().map(|&i| hull.points[i]).collect()]; }
    let mut best: Option<(f64, Vec<Tri>, Vec<Tri>)> = None;
    for axis in 0..3 {
        if hi[axis] - lo[axis] < MIN_SIDE { continue; }
        let mut at = lo[axis] + H;
        while at < hi[axis] - 0.5 * H {
            let (a, b) = split_tris(tris, axis, at);
            let mut score = 0.0;
            for half in [&a, &b] {
                if half.is_empty() { continue; }
                let hp: Vec<V3> = half.iter().flatten().copied().collect();
                if let Some(h) = hull_of(&hp) { score += c.iter().zip(d.iter()).filter(|(p, _)| inside(&h.equations, **p)).map(|(_, d)| *d).sum::<f64>(); }
            }
            if best.as_ref().map_or(true, |bst| score < bst.0) { best = Some((score, a, b)); }
            at += H;
        }
    }
    let total_depth: f64 = d.iter().sum();
    let Some((score, a, b)) = best else { return vec![hull.vertices.iter().map(|&i| hull.points[i]).collect()] };
    if score >= total_depth { return vec![hull.vertices.iter().map(|&i| hull.points[i]).collect()]; }
    let sub_air = Air { c, d, grid: air.grid.clone(), dims: air.dims, o: air.o };
    let mut out = fit_drawn(&a, &sub_air, depth + 1);
    out.extend(fit_drawn(&b, &sub_air, depth + 1));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A DIGM mesh (version 2) of parts that are axis-aligned boxes: (name, parent, [lo, hi]); each box a primitive of 12 triangles.
    fn box_mesh(parts: &[(&str, i32, [V3; 2])]) -> Vec<u8> {
        let (mut verts, mut idx, mut prims) = (vec![], vec![], vec![]);
        for (pi, (_, _, [lo, hi])) in parts.iter().enumerate() {
            let base = verts.len() as u32;
            for k in 0..8 { verts.push([if k & 1 == 0 { lo[0] } else { hi[0] }, if k & 2 == 0 { lo[1] } else { hi[1] }, if k & 4 == 0 { lo[2] } else { hi[2] }]); }
            let first = idx.len() as u32;
            for q in [[0u32, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]] { idx.extend([q[0], q[1], q[2], q[0], q[2], q[3]]); }
            prims.push([pi as u32, 0, first, 36, base]);
        }
        let mut out = Vec::new();
        out.extend_from_slice(b"DIGM");
        for v in [2u32, parts.len() as u32, prims.len() as u32, verts.len() as u32, idx.len() as u32] { out.extend_from_slice(&v.to_le_bytes()); }
        for (name, parent, _) in parts {
            let mut n = [0u8; 32]; n[..name.len()].copy_from_slice(name.as_bytes());
            out.extend_from_slice(&n);
            out.extend_from_slice(&parent.to_le_bytes());
            for f in [0f32, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0] { out.extend_from_slice(&f.to_le_bytes()); }
        }
        for p in &prims { for v in p { out.extend_from_slice(&v.to_le_bytes()); } }
        for v in &verts { for c in v { out.extend_from_slice(&(*c as f32).to_le_bytes()); } for _ in 0..3 { out.extend_from_slice(&0f32.to_le_bytes()); } out.extend_from_slice(&[255, 255, 255, 255]); }
        for i in &idx { out.extend_from_slice(&i.to_le_bytes()); }
        out
    }

    fn mod_folder(name: &str, parts: &[(&str, i32, [V3; 2])], model_extra: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dt_walk_{}_{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("mod.toml"), "format = 2\nid = \"m\"\n[[item]]\nid = \"m\"\nfile = \"m.toml\"\n").unwrap();
        std::fs::write(d.join("m.toml"), format!("name = \"M\"\n[[body]]\nname = \"hull\"\n[model]\nfile = \"m.mesh\"\nwalk = \"m.walk.toml\"\n{}\n", model_extra)).unwrap();
        std::fs::write(d.join("m.mesh"), box_mesh(parts)).unwrap();
        d
    }

    #[test]
    fn a_box_gets_one_hull_standing_on_its_floor_and_the_file_records_the_meshs_hash() {
        let d = mod_folder("box", &[("chassis", -1, [[-1.0, 0.0, -2.0], [1.0, 1.0, 2.0]])], "");
        let made = make_for_mod(&d, None, &[]).unwrap();
        assert_eq!(made.files[0].0, "m.walk.toml");
        let text = std::fs::read_to_string(d.join("m.walk.toml")).unwrap();
        assert!(text.contains(&format!("mesh_hash = \"{:016x}\"", fnv1a64(&std::fs::read(d.join("m.mesh")).unwrap()))));
        assert_eq!(text.matches("[[hull]]").count(), 1, "{}", text);
        assert!(text.contains("body = 0") && text.contains("part = \"chassis\""));
        let pts_line = text.lines().find(|l| l.starts_with("points = [")).unwrap();
        let v: Vec<f64> = pts_line.trim_start_matches("points = [").trim_end_matches(']').split(", ").map(|x| x.parse().unwrap()).collect();
        let (xs, ys, zs): (Vec<f64>, Vec<f64>, Vec<f64>) = (v.iter().step_by(3).cloned().collect(), v.iter().skip(1).step_by(3).cloned().collect(), v.iter().skip(2).step_by(3).cloned().collect());
        assert!(xs.iter().all(|x| x.abs() <= 1.0 + 1e-9) && zs.iter().all(|z| z.abs() <= 2.0 + 1e-9), "within the box's footprint");
        assert!((ys.iter().cloned().fold(NEG, f64::max) - 1.0).abs() < 0.02 && ys.iter().cloned().fold(f64::INFINITY, f64::min) <= 0.0 + 1e-9, "from its floor to its top");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_part_that_is_skipped_or_too_small_leaves_no_hull_and_the_fit_says_so() {
        let d = mod_folder("small", &[("cab_inside", -1, [[0.0, 0.0, 0.0], [0.03, 0.03, 0.03]]), ("body", -1, [[-1.0, 0.0, -1.0], [1.0, 0.5, 1.0]])], "");
        let made = make_for_mod(&d, None, &[]).unwrap();
        assert!(!std::fs::read_to_string(d.join("m.walk.toml")).unwrap().contains("cab_inside"), "a bolt-sized part is left out");
        assert_eq!(made.files.len(), 1);
        let e = make_for_mod(&d, Some("cab_|^body"), &[]).err().expect("everything skipped");
        assert!(e.contains("every drawn part is left out"), "{}", e);
        assert!(make_for_mod(&d, None, &["nobody".to_string()]).err().unwrap().contains("names no [[body]]"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_skip_pattern_takes_alternatives_with_start_and_end_anchors() {
        assert!(matches_pattern("cab_|^mirror", "cab_glass") && matches_pattern("cab_|^mirror", "mirror_l") && !matches_pattern("cab_|^mirror", "left_mirror"));
        assert!(matches_pattern("_l$", "wheel_l") && !matches_pattern("_l$", "wheel_l2"));
        assert!(!matches_pattern("", "anything"));
    }

    #[test]
    fn the_distance_transform_and_the_hole_fill_see_a_closed_shell_as_solid_inside() {
        let mut out = vec![0.0; 5];
        edt_line(&[f64::INFINITY, f64::INFINITY, 0.0, f64::INFINITY, f64::INFINITY], &mut out);
        assert_eq!(out, vec![4.0, 1.0, 0.0, 1.0, 4.0]);
        // a closed box of triangles: its inside is not air, the space round it is
        let tris: Vec<Tri> = (0..6).flat_map(|f| { let (ax, s) = (f / 2, if f % 2 == 0 { -1.0 } else { 1.0 }); let (u, v) = ((ax + 1) % 3, (ax + 2) % 3); let c = |a: f64, b: f64| { let mut p = [0.0; 3]; p[ax] = s; p[u] = a; p[v] = b; p }; vec![[c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0)], [c(-1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0)]] }).collect();
        let air = voxels(&tris);
        assert!(!air.c.iter().any(|p| p[0].abs() < 0.8 && p[1].abs() < 0.8 && p[2].abs() < 0.8), "the shell's inside is filled");
        assert!(air.c.iter().any(|p| p[0] > 1.02), "the space just outside it is air");
    }
}
