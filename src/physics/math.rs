//! Small vector, matrix and rotation types for the physics: the item frame is x left, y up, z forward (metres).
use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 { pub x: f64, pub y: f64, pub z: f64 }

pub const fn v3(x: f64, y: f64, z: f64) -> V3 { V3 { x, y, z } }

impl V3 {
    pub const ZERO: V3 = v3(0.0, 0.0, 0.0);
    pub fn dot(self, o: V3) -> f64 { self.x * o.x + self.y * o.y + self.z * o.z }
    pub fn cross(self, o: V3) -> V3 { v3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x) }
    pub fn len(self) -> f64 { self.dot(self).sqrt() }
    pub fn norm(self) -> V3 { let l = self.len(); if l > 1e-12 { self / l } else { V3::ZERO } }
    pub fn from_json(v: &serde_json::Value) -> Option<V3> {
        let a = v.as_array()?;
        if a.len() != 3 { return None; }
        Some(v3(a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?))
    }
    pub fn finite(self) -> bool { self.x.is_finite() && self.y.is_finite() && self.z.is_finite() }
}
impl Add for V3 { type Output = V3; fn add(self, o: V3) -> V3 { v3(self.x + o.x, self.y + o.y, self.z + o.z) } }
impl Sub for V3 { type Output = V3; fn sub(self, o: V3) -> V3 { v3(self.x - o.x, self.y - o.y, self.z - o.z) } }
impl Mul<f64> for V3 { type Output = V3; fn mul(self, s: f64) -> V3 { v3(self.x * s, self.y * s, self.z * s) } }
impl Div<f64> for V3 { type Output = V3; fn div(self, s: f64) -> V3 { v3(self.x / s, self.y / s, self.z / s) } }
impl Neg for V3 { type Output = V3; fn neg(self) -> V3 { v3(-self.x, -self.y, -self.z) } }
impl AddAssign for V3 { fn add_assign(&mut self, o: V3) { *self = *self + o; } }
impl SubAssign for V3 { fn sub_assign(&mut self, o: V3) { *self = *self - o; } }

/// A 3x3 matrix, rows first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct M3(pub [[f64; 3]; 3]);

impl M3 {
    pub const ZERO: M3 = M3([[0.0; 3]; 3]);
    pub const ID: M3 = M3([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
    pub fn diag(d: V3) -> M3 { M3([[d.x, 0.0, 0.0], [0.0, d.y, 0.0], [0.0, 0.0, d.z]]) }
    pub fn mul_v(&self, v: V3) -> V3 { let m = &self.0; v3(m[0][0] * v.x + m[0][1] * v.y + m[0][2] * v.z, m[1][0] * v.x + m[1][1] * v.y + m[1][2] * v.z, m[2][0] * v.x + m[2][1] * v.y + m[2][2] * v.z) }
    pub fn mul(&self, o: &M3) -> M3 { let mut r = [[0.0; 3]; 3]; for i in 0..3 { for j in 0..3 { r[i][j] = (0..3).map(|k| self.0[i][k] * o.0[k][j]).sum(); } } M3(r) }
    pub fn t(&self) -> M3 { let m = &self.0; M3([[m[0][0], m[1][0], m[2][0]], [m[0][1], m[1][1], m[2][1]], [m[0][2], m[1][2], m[2][2]]]) }
    pub fn add(&self, o: &M3) -> M3 { let mut r = self.0; for i in 0..3 { for j in 0..3 { r[i][j] += o.0[i][j]; } } M3(r) }
    pub fn det(&self) -> f64 { let m = &self.0; m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]) }
    pub fn inverse(&self) -> Option<M3> {
        let d = self.det();
        if !d.is_finite() || d.abs() < 1e-12 { return None; }
        let m = &self.0;
        let c = |a: usize, b: usize, cc: usize, dd: usize| m[a][b] * m[cc][dd] - m[a][dd] * m[cc][b];
        Some(M3([
            [c(1, 1, 2, 2) / d, -(m[0][1] * m[2][2] - m[0][2] * m[2][1]) / d, (m[0][1] * m[1][2] - m[0][2] * m[1][1]) / d],
            [-(m[1][0] * m[2][2] - m[1][2] * m[2][0]) / d, (m[0][0] * m[2][2] - m[0][2] * m[2][0]) / d, -(m[0][0] * m[1][2] - m[0][2] * m[1][0]) / d],
            [(m[1][0] * m[2][1] - m[1][1] * m[2][0]) / d, -(m[0][0] * m[2][1] - m[0][1] * m[2][0]) / d, (m[0][0] * m[1][1] - m[0][1] * m[1][0]) / d],
        ]))
    }
    /// The inertia a point mass `m` at offset `r` adds about the origin (the parallel-axis term).
    pub fn point_inertia(m: f64, r: V3) -> M3 {
        let rr = r.dot(r);
        M3([[m * (rr - r.x * r.x), -m * r.x * r.y, -m * r.x * r.z], [-m * r.y * r.x, m * (rr - r.y * r.y), -m * r.y * r.z], [-m * r.z * r.x, -m * r.z * r.y, m * (rr - r.z * r.z)]])
    }
}

/// A rotation as a unit quaternion (w, x, y, z).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat { pub w: f64, pub x: f64, pub y: f64, pub z: f64 }

impl Default for Quat { fn default() -> Quat { Quat::ID } }

impl Quat {
    pub const ID: Quat = Quat { w: 1.0, x: 0.0, y: 0.0, z: 0.0 };
    pub fn axis_angle(axis: V3, a: f64) -> Quat { let n = axis.norm(); let s = (a / 2.0).sin(); Quat { w: (a / 2.0).cos(), x: n.x * s, y: n.y * s, z: n.z * s } }
    pub fn mul(self, o: Quat) -> Quat {
        Quat { w: self.w * o.w - self.x * o.x - self.y * o.y - self.z * o.z, x: self.w * o.x + self.x * o.w + self.y * o.z - self.z * o.y,
               y: self.w * o.y - self.x * o.z + self.y * o.w + self.z * o.x, z: self.w * o.z + self.x * o.y - self.y * o.x + self.z * o.w }
    }
    pub fn normalized(self) -> Quat { let l = (self.w * self.w + self.x * self.x + self.y * self.y + self.z * self.z).sqrt(); Quat { w: self.w / l, x: self.x / l, y: self.y / l, z: self.z / l } }
    pub fn rotate(self, v: V3) -> V3 { let u = v3(self.x, self.y, self.z); let t = u.cross(v) * 2.0; v + t * self.w + u.cross(t) }
    pub fn matrix(self) -> M3 { M3([[0.0; 3]; 3]).with_cols(self.rotate(v3(1.0, 0.0, 0.0)), self.rotate(v3(0.0, 1.0, 0.0)), self.rotate(v3(0.0, 0.0, 1.0))) }
    /// Advance by angular velocity `w` (world frame, rad/s) over `dt`.
    pub fn integrate(self, w: V3, dt: f64) -> Quat { let a = w.len() * dt; if a < 1e-12 { return self; } Quat::axis_angle(w, a).mul(self).normalized() }
}

impl M3 {
    fn with_cols(mut self, a: V3, b: V3, c: V3) -> M3 { for (j, v) in [a, b, c].iter().enumerate() { self.0[0][j] = v.x; self.0[1][j] = v.y; self.0[2][j] = v.z; } self }
}

/// Solve `a x = b` (a small dense system) by Gaussian elimination with partial pivoting; None when it is singular.
pub fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for c in 0..n {
        let p = (c..n).max_by(|&i, &j| a[i][c].abs().partial_cmp(&a[j][c].abs()).unwrap_or(std::cmp::Ordering::Equal))?;
        if a[p][c].abs() < 1e-12 { return None; }
        a.swap(c, p); b.swap(c, p);
        for r in c + 1..n { let f = a[r][c] / a[c][c]; if f == 0.0 { continue; } for k in c..n { a[r][k] -= f * a[c][k]; } b[r] -= f * b[c]; }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() { let s: f64 = (r + 1..n).map(|k| a[r][k] * x[k]).sum(); x[r] = (b[r] - s) / a[r][r]; }
    if x.iter().all(|v| v.is_finite()) { Some(x) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotations_and_inverses() {
        let q = Quat::axis_angle(v3(0.0, 1.0, 0.0), std::f64::consts::FRAC_PI_2);
        let r = q.rotate(v3(0.0, 0.0, 1.0));
        assert!((r - v3(1.0, 0.0, 0.0)).len() < 1e-9, "a quarter turn about up takes forward to left: {:?}", r);
        let m = M3([[4.0, 1.0, 0.0], [1.0, 3.0, 0.5], [0.0, 0.5, 2.0]]);
        let i = m.inverse().unwrap();
        let e = m.mul(&i);
        for a in 0..3 { for b in 0..3 { assert!((e.0[a][b] - if a == b { 1.0 } else { 0.0 }).abs() < 1e-9); } }
        let x = solve(vec![vec![2.0, 1.0], vec![1.0, 3.0]], vec![3.0, 5.0]).unwrap();
        assert!((x[0] - 0.8).abs() < 1e-9 && (x[1] - 1.4).abs() < 1e-9);
        assert!(solve(vec![vec![1.0, 2.0], vec![2.0, 4.0]], vec![1.0, 2.0]).is_none(), "singular");
    }
}
