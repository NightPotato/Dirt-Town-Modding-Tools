//! A 3D convex hull (quickhull) for the walk surface fit: its points, the points that stand on it, its triangles and their planes (outward normal `n` and `d`, so a
//! point is inside where `n.p + d <= 0`), as the Qhull the developers' tool uses gives them.

pub type V3 = [f64; 3];

pub struct Hull { pub points: Vec<V3>, pub vertices: Vec<usize>, pub simplices: Vec<[usize; 3]>, pub equations: Vec<[f64; 4]> }

fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn dot(a: V3, b: V3) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn norm(a: V3) -> f64 { dot(a, a).sqrt() }

struct Face { v: [usize; 3], n: V3, d: f64, outside: Vec<usize>, alive: bool }

fn make_face(pts: &[V3], v: [usize; 3], inside: V3) -> Option<Face> {
    let mut n = cross(sub(pts[v[1]], pts[v[0]]), sub(pts[v[2]], pts[v[0]]));
    let l = norm(n);
    if l < 1e-300 { return None; }
    n = [n[0] / l, n[1] / l, n[2] / l];
    let mut d = -dot(n, pts[v[0]]);
    let mut v = v;
    if dot(n, inside) + d > 0.0 { n = [-n[0], -n[1], -n[2]]; d = -d; v.swap(1, 2); }
    Some(Face { v, n, d, outside: vec![], alive: true })
}

/// The convex hull of `pts`, or None when they do not span a volume.
pub fn convex_hull(pts: &[V3]) -> Option<Hull> {
    if pts.len() < 4 { return None; }
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for p in pts { for c in 0..3 { lo[c] = lo[c].min(p[c]); hi[c] = hi[c].max(p[c]); } }
    let scale = (0..3).map(|c| hi[c] - lo[c]).fold(0.0, f64::max);
    if scale <= 0.0 { return None; }
    let eps = 1e-10 * scale.max(1.0);
    // the first tetrahedron: the two most separated of the axis extremes, the point furthest from their line, the one furthest from their plane
    let mut ext: Vec<usize> = vec![];
    for c in 0..3 {
        ext.push((0..pts.len()).min_by(|a, b| pts[*a][c].partial_cmp(&pts[*b][c]).unwrap()).unwrap());
        ext.push((0..pts.len()).max_by(|a, b| pts[*a][c].partial_cmp(&pts[*b][c]).unwrap()).unwrap());
    }
    let (mut a, mut b, mut best) = (ext[0], ext[1], -1.0);
    for &i in &ext { for &j in &ext { let d = norm(sub(pts[i], pts[j])); if d > best { best = d; a = i; b = j; } } }
    if best <= eps { return None; }
    let ab = sub(pts[b], pts[a]);
    let c = (0..pts.len()).max_by(|x, y| norm(cross(ab, sub(pts[*x], pts[a]))).partial_cmp(&norm(cross(ab, sub(pts[*y], pts[a])))).unwrap()).unwrap();
    if norm(cross(ab, sub(pts[c], pts[a]))) / best <= eps { return None; }
    let n0 = cross(ab, sub(pts[c], pts[a]));
    let nl = norm(n0);
    let n0 = [n0[0] / nl, n0[1] / nl, n0[2] / nl];
    let d = (0..pts.len()).max_by(|x, y| dot(n0, sub(pts[*x], pts[a])).abs().partial_cmp(&dot(n0, sub(pts[*y], pts[a])).abs()).unwrap()).unwrap();
    if dot(n0, sub(pts[d], pts[a])).abs() <= eps { return None; }
    let inside = [(pts[a][0] + pts[b][0] + pts[c][0] + pts[d][0]) / 4.0, (pts[a][1] + pts[b][1] + pts[c][1] + pts[d][1]) / 4.0, (pts[a][2] + pts[b][2] + pts[c][2] + pts[d][2]) / 4.0];
    let mut faces: Vec<Face> = [[a, b, c], [a, b, d], [a, c, d], [b, c, d]].iter().filter_map(|v| make_face(pts, *v, inside)).collect();
    if faces.len() != 4 { return None; }
    let seed = [a, b, c, d];
    for i in 0..pts.len() {
        if seed.contains(&i) { continue; }
        if let Some(f) = faces.iter().position(|f| dot(f.n, pts[i]) + f.d > eps) { faces[f].outside.push(i); }
    }
    loop {
        let Some(fi) = (0..faces.len()).find(|&i| faces[i].alive && !faces[i].outside.is_empty()) else { break };
        // the point of this face's outside set that stands furthest out
        let p = *faces[fi].outside.iter().max_by(|x, y| (dot(faces[fi].n, pts[**x]) + faces[fi].d).partial_cmp(&(dot(faces[fi].n, pts[**y]) + faces[fi].d)).unwrap()).unwrap();
        let visible: Vec<usize> = (0..faces.len()).filter(|&i| faces[i].alive && dot(faces[i].n, pts[p]) + faces[i].d > eps).collect();
        // the horizon: edges of visible faces whose other face is not visible
        let mut edges: Vec<(usize, usize)> = vec![];
        for &i in &visible { let v = faces[i].v; for (s, e) in [(v[0], v[1]), (v[1], v[2]), (v[2], v[0])] { edges.push((s, e)); } }
        let horizon: Vec<(usize, usize)> = edges.iter().filter(|(s, e)| !edges.contains(&(*e, *s))).copied().collect();
        let mut loose: Vec<usize> = vec![];
        for &i in &visible { faces[i].alive = false; loose.append(&mut faces[i].outside); }
        let first_new = faces.len();
        for (s, e) in horizon { if let Some(f) = make_face(pts, [s, e, p], inside) { faces.push(f); } }
        for q in loose {
            if q == p { continue; }
            if let Some(f) = (first_new..faces.len()).find(|&f| dot(faces[f].n, pts[q]) + faces[f].d > eps) { faces[f].outside.push(q); }
        }
    }
    let alive: Vec<&Face> = faces.iter().filter(|f| f.alive).collect();
    let mut vertices: Vec<usize> = alive.iter().flat_map(|f| f.v).collect();
    vertices.sort_unstable(); vertices.dedup();
    Some(Hull { points: pts.to_vec(), vertices, simplices: alive.iter().map(|f| f.v).collect(), equations: alive.iter().map(|f| [f.n[0], f.n[1], f.n[2], f.d]).collect() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube() -> Vec<V3> { let mut p = vec![]; for x in [0.0, 1.0] { for y in [0.0, 1.0] { for z in [0.0, 1.0] { p.push([x, y, z]); } } } p }

    #[test]
    fn a_cube_has_eight_vertices_twelve_triangles_and_planes_that_hold_it() {
        let mut pts = cube();
        pts.push([0.5, 0.5, 0.5]); // inside
        pts.push([0.2, 0.9, 0.4]); // inside
        let h = convex_hull(&pts).unwrap();
        assert_eq!(h.vertices, vec![0, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(h.simplices.len(), 12);
        for p in &pts { assert!(h.equations.iter().all(|e| e[0] * p[0] + e[1] * p[1] + e[2] * p[2] + e[3] <= 1e-9), "{:?} outside", p); }
        assert!(h.equations.iter().any(|e| e[0] * 2.0 + e[1] * 0.5 + e[2] * 0.5 + e[3] > 0.0), "a point beyond a face is outside some plane");
    }

    #[test]
    fn flat_or_line_points_have_no_hull() {
        assert!(convex_hull(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]]).is_none());
        assert!(convex_hull(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [3.0, 0.0, 0.0]]).is_none());
    }

    #[test]
    fn a_sphere_of_points_gives_every_point_as_a_vertex() {
        let mut pts = vec![];
        for i in 0..60 { let k = i as f64 + 0.5; let phi = (1.0 - 2.0 * k / 60.0f64).acos(); let th = std::f64::consts::PI * (1.0 + 5f64.sqrt()) * k; pts.push([th.cos() * phi.sin(), phi.cos(), th.sin() * phi.sin()]); }
        let h = convex_hull(&pts).unwrap();
        assert_eq!(h.vertices.len(), 60);
        assert_eq!(h.simplices.len(), 2 * 60 - 4, "a closed triangulated sphere has 2V - 4 faces");
    }
}
