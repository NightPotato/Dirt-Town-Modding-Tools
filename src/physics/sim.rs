//! A test drive: the machine as one rigid body (its bodies as the file stands them) on its wheels or track stations, on firm level ground that
//! can be tilted (a grade, a side slope). Each wheel is a spring sized to its standstill load by its frequency (as the game sizes them), a tyre
//! that grips by how much it slips (Jolt's default slip curves, the engine the game is built on, scaled by the tyre's friction keys), a brake
//! and its share of the drive. A step is 1 ms; the tyre and brake contacts are solved as impulses, so it holds on a slope without creeping.
//!
//! Not modelled: soft ground (sinkage, shear, compaction), the bodies moving against each other (a bed tipping, a boom swinging), an
//! articulated machine bending (its turn is made by steering each half's wheels half the articulation angle, the same paths), suspension
//! linkages. Use it to compare settings and catch what will go wrong, then confirm in the game.
use super::math::*;
use super::report::torque_at;
use super::rig::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Test { Settle, Launch, Brake, Turn, Climb, Tilt }

impl Test {
    pub const ALL: [Test; 6] = [Test::Settle, Test::Launch, Test::Brake, Test::Turn, Test::Climb, Test::Tilt];
    pub fn name(self) -> &'static str { match self { Test::Settle => "Settle", Test::Launch => "Launch", Test::Brake => "Brake", Test::Turn => "Turn", Test::Climb => "Climb", Test::Tilt => "Tilt" } }
    pub fn help(self) -> &'static str {
        match self {
            Test::Settle => "drop it on level ground and let it come to rest: loads, sag and lean against the standstill figures",
            Test::Launch => "full throttle from rest on level ground: times to speed, top speed, wheelspin, the front going light",
            Test::Brake => "full brakes from a speed: stopping distance, deceleration, the nose diving, wheels locking",
            Test::Turn => "hold a speed and a steering lock: radius, lateral g, lean, the inside wheels lifting, rolling over",
            Test::Climb => "on a grade: whether the brakes hold it, then full throttle up it",
            Test::Tilt => "tilt the ground sideways under it with the brakes on, toward its weaker side, until it lifts, tips or slides",
        }
    }
    pub fn from_name(s: &str) -> Option<Test> { Test::ALL.iter().copied().find(|t| t.name().eq_ignore_ascii_case(s)) }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Setup {
    pub test: Test,
    /// the speed a brake or turn test starts at
    pub speed_kmh: f64,
    /// steering as a share of full lock, positive left (a tracked machine: how far the inside belt slows, 1 counter-rotates it)
    pub steer: f64,
    /// a climb's grade, percent
    pub grade_pct: f64,
    /// the ground's grip, a multiple of the tyres' own (1 = the tyre keys alone)
    pub ground_mu: f64,
    /// how long a launch, turn or climb runs
    pub secs: f64,
}

impl Default for Setup {
    fn default() -> Setup { Setup { test: Test::Launch, speed_kmh: 30.0, steer: 0.5, grade_pct: 20.0, ground_mu: 1.0, secs: 20.0 } }
}

/// One moment of a run (every 20 ms).
#[derive(Clone, Debug, Default)]
pub struct Sample {
    pub t: f64,
    /// along its heading, m/s (negative backing)
    pub speed: f64,
    /// along and across its heading, in g
    pub ax: f64, pub ay: f64,
    /// degrees: nose up, left side up; yaw rate degrees a second, left positive
    pub pitch: f64, pub roll: f64, pub yaw_rate: f64,
    pub rpm: f64, pub gear: i32, pub throttle: f64, pub brake: f64, pub steer_deg: f64,
    /// the ground's tilt (a tilt test), degrees
    pub tilt: f64,
    pub pos: V3,
    /// a towed item's jack foot load, N
    pub jack: f64,
    /// per wheel: load N, slip ratio, slip angle degrees, spring travel used 0..1
    pub load: Vec<f64>, pub slip: Vec<f64>, pub slip_angle: Vec<f64>, pub travel: Vec<f64>,
}

#[derive(Clone, Debug)]
pub struct Run {
    pub setup: Setup,
    pub samples: Vec<Sample>,
    pub labels: Vec<String>,
    /// what the run found, label and value
    pub summary: Vec<(String, String)>,
    pub verdict: String,
    pub notes: Vec<String>,
    /// the standstill loads the springs were sized to (N, per wheel)
    pub static_loads: Vec<f64>,
}

/// Jolt's default tyre curves (WheelSettingsWV): grip against longitudinal slip ratio, and against slip angle in degrees.
fn curve(pts: &[(f64, f64)], x: f64) -> f64 {
    let x = x.abs();
    for w in pts.windows(2) { if x <= w[1].0 { let t = (x - w[0].0) / (w[1].0 - w[0].0); return w[0].1 + (w[1].1 - w[0].1) * t; } }
    pts.last().map_or(1.0, |p| p.1)
}
const LONG: [(f64, f64); 3] = [(0.0, 0.0), (0.06, 1.2), (0.2, 1.0)];
const LAT: [(f64, f64); 3] = [(0.0, 0.0), (3.0, 1.2), (20.0, 1.0)];

struct Wh {
    k: f64, k_tyre: f64, k_eff: f64, c_eff: f64,
    spinner: usize,
    /// this step: in contact, normal load, contact point, spring force, compression
    n: f64, at: V3, travel: f64, slip: f64, alpha: f64,
    lam_x: f64, lam_y: f64,
    steer: f64,
}

struct Sim<'a> {
    rig: &'a Rig,
    m: f64, i_body: M3, i_body_inv: M3,
    com0: V3,
    pos: V3, vel: V3, rot: Quat, w: V3,
    wh: Vec<Wh>,
    spin: Vec<f64>, inertia: Vec<f64>, drive_t: Vec<f64>, brake_t: Vec<f64>,
    gravity: V3, mu_g: f64,
    gear: i32, rpm: f64, shift_wait: f64,
    steer: f64,
    t: f64,
    /// a towed item's jack foot (item frame), its spring and damper, and its load this step
    jack: Option<(V3, f64, f64)>, jack_n: f64,
}

const DT: f64 = 0.001;

impl<'a> Sim<'a> {
    fn new(rig: &'a Rig, static_loads: &[f64], jack_load: f64, ground_y: f64, mu_g: f64) -> Sim<'a> {
        let m = rig.mass().max(1.0);
        let i_body = rig.inertia();
        let i_body_inv = i_body.inverse().unwrap_or(M3::diag(v3(1.0 / m, 1.0 / m, 1.0 / m)));
        let com0 = rig.com();
        let nw = rig.wheels.len().max(1) as f64;
        let two_pi = 2.0 * std::f64::consts::PI;
        let mut spin_inertia = vec![];
        let mut wh = vec![];
        let driven_n = rig.wheels.iter().filter(|w| w.driven && w.belt.is_none()).count().max(1) as f64;
        let eng_i = if let Drive::Road(d) = &rig.drive { d.engine_inertia } else { 0.0 };
        let mut belt_spinner = [usize::MAX, usize::MAX];
        for (i, w) in rig.wheels.iter().enumerate() {
            // the spring is sized to the load it carries at rest (a lifted wheel to a small share, or it would never carry anything)
            let ms = (static_loads[i] / G).max(0.25 * m / nw);
            let t = &w.tyre;
            let (k, c) = if w.mount == Mount::Strut { let om = two_pi * t.freq.max(0.1); (ms * om * om, 2.0 * t.damping * ms * om) } else { (0.0, 0.0) };
            let tf = t.tyre_freq.unwrap_or(if w.mount == Mount::Strut { 0.0 } else { 6.0 });
            let (k_tyre, c_tyre) = if tf > 0.0 { let om = two_pi * tf; (ms * om * om, 2.0 * t.tyre_damping.max(0.05) * ms * om) } else { (0.0, 0.0) };
            let (k_eff, c_eff) = match (k > 0.0, k_tyre > 0.0) { (true, true) => { let ke = k * k_tyre / (k + k_tyre); (ke, c * ke / k) } (true, false) => (k, c), _ => (k_tyre, c_tyre) };
            let spinner = match w.belt {
                Some(b) => { if belt_spinner[b] == usize::MAX { belt_spinner[b] = spin_inertia.len(); spin_inertia.push(0.0); } belt_spinner[b] }
                None => { spin_inertia.push(t.spin_inertia() + if w.driven { eng_i / driven_n } else { 0.0 }); spin_inertia.len() - 1 }
            };
            if w.belt.is_some() { spin_inertia[spinner] += (0.01 * m / 2.0) * t.radius * t.radius / (nw / 2.0); }
            wh.push(Wh { k, k_tyre, k_eff, c_eff, spinner, n: 0.0, at: V3::ZERO, travel: 0.0, slip: 0.0, alpha: 0.0, lam_x: 0.0, lam_y: 0.0, steer: 0.0 });
        }
        let ns = spin_inertia.len();
        // the jack foot gives 4 mm under its load, well damped
        let jack = rig.jack.map(|j| { let mj = (jack_load / G).max(0.05 * m); let k = mj * G / 0.004; (j, k, 2.0 * 0.8 * (k * mj).sqrt()) });
        Sim { rig, m, i_body, i_body_inv, com0, pos: com0 - v3(0.0, ground_y, 0.0), vel: V3::ZERO, rot: Quat::ID, w: V3::ZERO, wh,
              spin: vec![0.0; ns], inertia: spin_inertia.iter().map(|x| x.max(0.5)).collect(), drive_t: vec![0.0; ns], brake_t: vec![0.0; ns],
              gravity: v3(0.0, -G, 0.0), mu_g, gear: 0, rpm: 0.0, shift_wait: 0.0, steer: 0.0, t: 0.0, jack, jack_n: 0.0 }
    }

    fn fwd(&self) -> V3 { self.rot.rotate(v3(0.0, 0.0, 1.0)) }
    fn left(&self) -> V3 { self.rot.rotate(v3(1.0, 0.0, 0.0)) }
    fn up(&self) -> V3 { self.rot.rotate(v3(0.0, 1.0, 0.0)) }
    fn speed(&self) -> f64 { self.vel.dot(self.fwd()) }
    fn inv_i_world(&self) -> M3 { let r = self.rot.matrix(); r.mul(&self.i_body_inv).mul(&r.t()) }

    /// Set it rolling straight ahead at `v` m/s, its wheels turning to match.
    fn roll_at(&mut self, v: f64) {
        self.vel = self.fwd() * v;
        for (i, w) in self.rig.wheels.iter().enumerate() { self.spin[self.wh[i].spinner] = v / w.tyre.radius; }
    }

    /// One step: springs, drive and brakes, the tyres' grip, then move.
    fn step(&mut self, throttle: f64, brake: f64, steer_cmd: f64, levers: (f64, f64)) {
        let rig = self.rig;
        let dt = DT;
        let up_n = v3(0.0, 1.0, 0.0);
        let down = -self.up();
        let cos_a = (-down.dot(up_n)).max(0.2);
        // steering: the wheels swing toward the request at steer_rate x full lock a second
        let (lock, rate) = match &rig.drive { Drive::Road(d) => (d.steer_max_deg.to_radians(), d.steer_rate), _ => match &rig.artic { Some(a) => (a.steer_max_deg.to_radians(), (a.steer_rate / a.steer_max_deg.max(1.0)).max(0.05)), None => (0.0, 1.0) } };
        let target = steer_cmd.clamp(-1.0, 1.0) * lock;
        let step = rate * lock * dt;
        self.steer += (target - self.steer).clamp(-step, step);
        let art_z = rig.artic.as_ref().map(|a| a.at.z);
        // springs: each wheel's compression (negative: its gap to the ground) and its rate
        let mut force = self.gravity * self.m;
        let mut torque = V3::ZERO;
        let nw = rig.wheels.len();
        let mut xs = vec![0.0; nw];
        let mut xd = vec![0.0; nw];
        for (i, w) in rig.wheels.iter().enumerate() {
            let s = &mut self.wh[i];
            s.steer = if w.steers { self.steer } else if let Some(z) = art_z { if w.hard.z > z { self.steer / 2.0 } else { -self.steer / 2.0 } } else { 0.0 };
            let p = self.pos + self.rot.rotate(w.hard - self.com0);
            let hp = p.y;
            let vp = self.vel + self.w.cross(p - self.pos);
            let t = &w.tyre;
            xs[i] = match w.mount { Mount::Strut => t.susp_max - (hp - t.radius) / cos_a, _ => t.radius - hp / cos_a };
            xd[i] = -vp.y / cos_a;
            s.at = p + down * (hp / cos_a);
        }
        // a bogie's beam and an oscillating axle's pin turn to keep both their wheels down, sharing the load alike, until they meet their stop
        for (i, w) in rig.wheels.iter().enumerate() {
            let pair = if let (Some(rm), true) = (w.osc_roll_max, w.side > 0.0) {
                rig.wheels.iter().position(|o| o.axle == w.axle && o.side < 0.0).map(|j| (j, 2.0 * w.hard.x.abs() * rm.to_radians().tan()))
            } else if let Some((b, pm)) = w.bogie {
                rig.wheels.iter().enumerate().position(|(k, o)| k > i && o.bogie.map(|x| x.0) == Some(b) && o.side == w.side).map(|j| (j, (w.hard.z - rig.wheels[j].hard.z).abs() * pm.to_radians().tan()))
            } else { None };
            if let Some((j, lim)) = pair {
                let m = (xs[i] + xs[j]) / 2.0;
                let d = (xs[i] - xs[j]) / 2.0;
                let rest = d - d.clamp(-lim / 2.0, lim / 2.0);
                xs[i] = m + rest; xs[j] = m - rest;
                let md = (xd[i] + xd[j]) / 2.0; xd[i] = md; xd[j] = md;
            }
        }
        for (i, w) in rig.wheels.iter().enumerate() {
            let s = &mut self.wh[i];
            let (x, t) = (xs[i], &w.tyre);
            if x <= 0.0 { s.n = 0.0; s.travel = 0.0; continue; }
            // the strut's own share of the compression (in series with the tyre); past its travel (or a tyre past its rim) the bump stop takes it
            let strut_share = if w.mount == Mount::Strut && s.k_tyre > 0.0 { s.k_tyre / (s.k + s.k_tyre) } else { 1.0 };
            let room = if w.mount == Mount::Strut { t.travel() } else { (t.radius - t.rim).max(0.01) };
            let bump = (x * strut_share - room).max(0.0);
            let mut f = s.k_eff * x + s.c_eff * xd[i];
            if bump > 0.0 { f += 30.0 * s.k_eff * bump + 4.0 * s.c_eff * xd[i].max(0.0); }
            let f = f.max(0.0);
            s.n = f * cos_a;
            s.travel = if room > 0.0 { (x * strut_share / room).min(1.0) } else { 1.0 };
            if f > 0.0 { let fv = -down * f; force += fv; torque += (s.at - self.pos).cross(fv); }
        }
        // a towed item's jack foot: a stiff spring on the ground, and it does not slide (up to 0.8 x its load)
        self.jack_n = 0.0;
        if let Some((j, k, c)) = self.jack {
            let p = self.pos + self.rot.rotate(j - self.com0);
            if p.y < 0.0 {
                let vp = self.vel + self.w.cross(p - self.pos);
                let n = (-k * p.y - c * vp.y).max(0.0);
                let mut ft = v3(vp.x, 0.0, vp.z) * (-4.0 * c);
                if ft.len() > 0.8 * n { ft = ft.norm() * (0.8 * n); }
                let f = v3(0.0, n, 0.0) + ft;
                force += f; torque += (p - self.pos).cross(f);
                self.jack_n = n;
            }
        }
        // move the body by the springs and gravity
        let iw = self.inv_i_world();
        let r = self.rot.matrix();
        let i_world = r.mul(&self.i_body).mul(&r.t());
        self.vel += force * (dt / self.m);
        self.w += iw.mul_v(torque - self.w.cross(i_world.mul_v(self.w))) * dt;

        // the drive's torque on each wheel (or belt), the brakes'
        for x in self.drive_t.iter_mut() { *x = 0.0; }
        for x in self.brake_t.iter_mut() { *x = 0.0; }
        let v = self.speed();
        self.drive_torques(throttle, levers, v, dt);
        let brake_each = match &rig.drive { Drive::Road(d) => d.brake_torque, Drive::Wheel(d) => d.rimpull * rig.wheels.first().map_or(0.5, |w| w.tyre.radius) / rig.wheels.len().max(1) as f64 * 1.5, Drive::Hydro(d) => d.rimpull, Drive::None => rig.towed_brake };
        for (i, w) in rig.wheels.iter().enumerate() {
            let sp = self.wh[i].spinner;
            if w.belt.is_some() { if brake > 0.0 { self.brake_t[sp] = brake * brake_each * w.tyre.radius; } } else { self.brake_t[sp] += brake * brake_each; }
            // rolling resistance: a drag torque of rolling_resistance x load x radius
            self.brake_t[sp] += w.tyre.rolling * self.wh[i].n * w.tyre.radius;
        }
        for s in 0..self.spin.len() { self.spin[s] += self.drive_t[s] * dt / self.inertia[s]; }

        // the tyres' grip and the brakes, as impulses limited by friction (accumulated over a few passes)
        let mut acc_b = vec![0.0; self.spin.len()];
        for s in self.wh.iter_mut() { s.lam_x = 0.0; s.lam_y = 0.0; }
        for _ in 0..4 {
            for s in 0..self.spin.len() {
                let lim = self.brake_t[s] * dt;
                if lim <= 0.0 { continue; }
                let want = -self.spin[s] * self.inertia[s];
                let new = (acc_b[s] + want).clamp(-lim, lim);
                let d = new - acc_b[s];
                acc_b[s] = new;
                self.spin[s] += d / self.inertia[s];
            }
            for i in 0..rig.wheels.len() {
                if self.wh[i].n <= 0.0 { continue; }
                let w = &rig.wheels[i];
                let rad = w.tyre.radius;
                let sp = self.wh[i].spinner;
                let at = self.wh[i].at;
                let rr = at - self.pos;
                let heading = self.rot.rotate(v3(self.wh[i].steer.sin(), 0.0, self.wh[i].steer.cos()));
                let f = v3(heading.x, 0.0, heading.z).norm();
                let l = up_n.cross(f);
                let vc = self.vel + self.w.cross(rr);
                let (vx, vy) = (vc.dot(f), vc.dot(l));
                let kx = 1.0 / self.m + rr.cross(f).dot(iw.mul_v(rr.cross(f))) + rad * rad / self.inertia[sp];
                let ky = 1.0 / self.m + rr.cross(l).dot(iw.mul_v(rr.cross(l)));
                let surface = self.spin[sp] * rad;
                let slow = vx.abs() < 1.0;
                let kappa = (surface - vx) / vx.abs().max(1.0);
                let alpha = (vy.abs()).atan2(vx.abs().max(0.5)).to_degrees();
                let fx = curve(&LONG, kappa).max(if slow { 1.0 } else { 0.0 });
                let fy = curve(&LAT, alpha).max(if slow { 1.0 } else { 0.0 });
                let nimp = self.wh[i].n * dt * self.mu_g;
                let (mx, my) = (nimp * w.tyre.mu_long() * fx, nimp * w.tyre.mu_lat() * fy);
                let s = &mut self.wh[i];
                s.slip = kappa; s.alpha = alpha * vy.signum();
                // along: make the tread's speed match the ground's; across: stop it sliding sideways
                let mut nx = s.lam_x + (surface - vx) / kx;
                let mut ny = s.lam_y - vy / ky;
                nx = nx.clamp(-mx, mx); ny = ny.clamp(-my, my);
                // together they share the tyre's whole grip (the friction ellipse at the curves' peak)
                let (cx, cy) = (nimp * w.tyre.mu_long() * 1.2, nimp * w.tyre.mu_lat() * 1.2);
                let e = (nx / cx.max(1e-12)).powi(2) + (ny / cy.max(1e-12)).powi(2);
                if e > 1.0 { let k = 1.0 / e.sqrt(); nx *= k; ny *= k; }
                let (dx, dy) = (nx - s.lam_x, ny - s.lam_y);
                s.lam_x = nx; s.lam_y = ny;
                let imp = f * dx + l * dy;
                self.vel += imp / self.m;
                self.w += iw.mul_v(rr.cross(imp));
                self.spin[sp] -= dx * rad / self.inertia[sp];
            }
        }
        // a limited-slip differential: once one wheel of a driven pair turns faster than limited_slip x the other, the slower is held to it
        if let Drive::Road(d) = &rig.drive {
            if d.limited_slip > 1.0 {
                for (i, w) in rig.wheels.iter().enumerate() {
                    if !w.driven || w.side < 0.0 || w.belt.is_some() { continue; }
                    let Some(j) = rig.wheels.iter().position(|o| o.axle == w.axle && o.side < 0.0) else { continue };
                    let (a, b) = (self.wh[i].spinner, self.wh[j].spinner);
                    let (sa, sb) = (self.spin[a], self.spin[b]);
                    if sa * sb <= 0.0 { continue; }
                    let (hi, lo) = if sa.abs() > sb.abs() { (a, b) } else { (b, a) };
                    if self.spin[hi].abs() > d.limited_slip * self.spin[lo].abs() {
                        let tot = self.spin[hi] * self.inertia[hi] + self.spin[lo] * self.inertia[lo];
                        let nlo = tot / (self.inertia[lo] + d.limited_slip * self.inertia[hi]);
                        self.spin[lo] = nlo; self.spin[hi] = d.limited_slip * nlo;
                    }
                }
            }
        }
        // body damping
        let (lin, ang) = rig.damping;
        self.vel = self.vel * (1.0 - lin * dt).max(0.0);
        self.w = self.w * (1.0 - ang * dt).max(0.0);
        self.pos += self.vel * dt;
        self.rot = self.rot.integrate(self.w, dt);
        self.t += dt;
    }

    fn drive_torques(&mut self, throttle: f64, levers: (f64, f64), v: f64, dt: f64) {
        let rig = self.rig;
        match &rig.drive {
            Drive::Road(d) => {
                let (idle, rated) = rig.engine.as_ref().map_or((900.0, 2200.0), |e| (e.idle_rpm, e.rated_rpm));
                let driven: Vec<usize> = rig.wheels.iter().enumerate().filter(|(_, w)| w.driven).map(|(i, _)| i).collect();
                if driven.is_empty() { return; }
                let mean_spin = driven.iter().map(|&i| self.spin[self.wh[i].spinner]).sum::<f64>() / driven.len() as f64;
                if throttle < 0.0 && self.gear >= 0 && v < 0.5 { self.gear = -1; }
                if throttle > 0.0 && self.gear < 0 && v > -0.5 { self.gear = 0; }
                let ratio = if self.gear >= 0 { d.gears[(self.gear as usize).min(d.gears.len() - 1)] } else { d.reverse.first().copied().unwrap_or(-1.8) };
                let overall = ratio * d.diff;
                let to_rpm = 60.0 / (2.0 * std::f64::consts::PI);
                // the engine turns with the driven wheels (the clutch slips under idle)
                self.rpm = (mean_spin * overall * to_rpm).abs().max(idle);
                // the gearbox picks the gear off the road speed: up past shift_up_frac x rated, down under shift_down_idle x idle; a gear is held a second
                // before the next change (wide steps would otherwise hunt between two gears)
                if self.shift_wait > 0.0 { self.shift_wait -= dt; }
                else if self.gear >= 0 {
                    let g = self.gear as usize;
                    let r = rig.wheels[driven[0]].tyre.radius;
                    let road_rpm = (v.abs() / r * overall * to_rpm).abs();
                    if road_rpm > d.shift_up_frac * rated && g + 1 < d.gears.len() && throttle > 0.0 { self.gear += 1; self.shift_wait = 1.0; return; }
                    if road_rpm < d.shift_down_idle * idle && g > 0 { self.gear -= 1; self.shift_wait = 1.0; return; }
                }
                let taper = if d.max_speed > 0.0 { ((d.max_speed - v.abs()) / (0.1 * d.max_speed)).clamp(0.0, 1.0) } else { 1.0 };
                let te = torque_at(d, idle, rated, self.rpm) * throttle.abs() * taper;
                let per = te * overall.abs() * overall.signum() / driven.len() as f64;
                for &i in &driven { self.drive_t[self.wh[i].spinner] += per; }
            }
            Drive::Wheel(d) => {
                let power = rig.engine.as_ref().and_then(|e| e.power).unwrap_or(f64::INFINITY);
                let driven: Vec<usize> = rig.wheels.iter().enumerate().filter(|(_, w)| w.driven).map(|(i, _)| i).collect();
                if driven.is_empty() { return; }
                let taper = ((d.top_speed - v.abs()) / (0.1 * d.top_speed)).clamp(0.0, 1.0);
                let f = d.rimpull.min(power / v.abs().max(0.1)) * throttle.abs() * taper;
                for &i in &driven { self.drive_t[self.wh[i].spinner] += f * throttle.signum() * rig.wheels[i].tyre.radius / driven.len() as f64; }
                self.rpm = rig.engine.as_ref().map_or(0.0, |e| e.idle_rpm + (e.rated_rpm - e.idle_rpm) * throttle.abs());
            }
            Drive::Hydro(d) => {
                for (b, lever) in [(0usize, levers.0), (1usize, levers.1)] {
                    let Some(i) = rig.wheels.iter().position(|w| w.belt == Some(b)) else { continue };
                    let sp = self.wh[i].spinner;
                    let r = rig.wheels[i].tyre.radius;
                    let vb = self.spin[sp] * r;
                    // a hydrostatic belt runs at its lever's share of top speed (a lever at 0 holds it still), pushing or holding with up to half the rimpull
                    let target = lever.clamp(-1.0, 1.0) * d.top_speed;
                    let f = d.rimpull / 2.0 * ((target - vb) / (0.2 * d.top_speed.max(0.1))).clamp(-1.0, 1.0);
                    self.drive_t[sp] += f * r;
                }
                self.rpm = rig.engine.as_ref().map_or(0.0, |e| e.idle_rpm + (e.rated_rpm - e.idle_rpm) * levers.0.abs().max(levers.1.abs()));
            }
            Drive::None => {}
        }
    }

    fn sample(&self, prev_v: V3, every: f64, throttle: f64, brake: f64, tilt: f64) -> Sample {
        let f = self.fwd(); let l = self.left();
        let a = (self.vel - prev_v) / every;
        let fh = v3(f.x, 0.0, f.z).norm(); let lh = v3(0.0, 1.0, 0.0).cross(fh);
        Sample {
            t: self.t, speed: self.speed(), ax: a.dot(fh) / G, ay: a.dot(lh) / G, pitch: f.y.clamp(-1.0, 1.0).asin().to_degrees(), roll: l.y.clamp(-1.0, 1.0).asin().to_degrees(),
            yaw_rate: self.w.dot(self.up()).to_degrees(), rpm: self.rpm, gear: if self.gear >= 0 { self.gear + 1 } else { -1 }, throttle, brake, steer_deg: self.steer.to_degrees(), tilt,
            pos: self.pos, jack: self.jack_n,
            load: self.wh.iter().map(|s| s.n).collect(), slip: self.wh.iter().map(|s| if s.n > 0.0 { s.slip } else { 0.0 }).collect(),
            slip_angle: self.wh.iter().map(|s| if s.n > 0.0 { s.alpha } else { 0.0 }).collect(), travel: self.wh.iter().map(|s| s.travel).collect(),
        }
    }

    fn blew_up(&self) -> bool { !self.pos.finite() || !self.vel.finite() || self.vel.len() > 150.0 || self.w.len() > 50.0 }
}

/// Run a test.
pub fn run(rig: &Rig, setup: &Setup) -> Run {
    let st = stance(rig);
    // the springs are sized to the loads they are rated on (the empty machine at rest, as the game rates them), not to a payload
    let sized = rig.rated.clone().filter(|r| r.len() == rig.wheels.len()).unwrap_or_else(|| st.loads.clone());
    let mut sim = Sim::new(rig, &sized, st.jack_load, st.ground_y, setup.ground_mu.max(0.05));
    let labels: Vec<String> = rig.wheels.iter().map(|w| w.label.clone()).collect();
    let mut samples = vec![];
    let mut notes = vec![];
    let every = 0.02;
    let per = (every / DT).round() as usize;
    let tracked = rig.tracked();
    let has_drive = !matches!(rig.drive, Drive::None);
    let w_total = st.mass * G;
    if rig.wheels.is_empty() { return Run { setup: setup.clone(), samples, labels, summary: vec![], verdict: "Nothing to stand on: the item has no axles or track pair.".into(), notes, static_loads: st.loads }; }
    if !has_drive && matches!(setup.test, Test::Launch | Test::Brake | Test::Turn | Test::Climb) {
        let v = if rig.jack.is_some() || rig.towed_brake > 0.0 { "Towed: it has no drive of its own, so this test needs a tractor. Settle and tilt run on its own wheels (and jack)." } else { "No drive: nothing pushes it. Settle and tilt still run." };
        return Run { setup: setup.clone(), samples, labels, summary: vec![], verdict: v.into(), notes, static_loads: st.loads };
    }
    if rig.artic.is_some() && setup.test == Test::Turn { notes.push("Articulated: the turn steers each half's wheels half the articulation angle (the same paths; the halves do not bend apart here).".into()); }
    let mut prev_v = sim.vel;
    let mut tilt = 0.0f64;
    let mut unstable = false;
    // the side it is weaker on, for a tilt test (+1 tips to the left)
    let rep_tip = super::report::Report::new(rig.clone()).tip;
    let tilt_dir = if rep_tip.left < rep_tip.right { 1.0 } else { -1.0 };
    // a brake or turn test starts no faster than the machine can go
    let top = match &rig.drive { Drive::Road(d) => d.max_speed, Drive::Wheel(d) => d.top_speed, Drive::Hydro(d) => d.top_speed, Drive::None => f64::MAX };
    let mut v0 = setup.speed_kmh / 3.6;
    if (setup.test == Test::Brake || (setup.test == Test::Turn && !tracked)) && v0 > 0.9 * top { v0 = 0.9 * top; notes.push(format!("Started at {:.0} km/h, 90% of its top speed.", v0 * 3.6)); }
    let mut rolling = false;
    let mut started = false;
    let mut contact0: Vec<V3> = vec![];
    let grade = (setup.grade_pct / 100.0).atan();
    let settle = 1.5;
    let total = match setup.test { Test::Settle => 4.0, Test::Launch => settle + setup.secs, Test::Brake => settle + 2.0 + 25.0, Test::Turn => settle + setup.secs, Test::Climb => settle + 2.0 + setup.secs, Test::Tilt => settle + 60.0 / 2.0 + 1.0 };
    if setup.test == Test::Climb { sim.gravity = v3(0.0, -G * grade.cos(), -G * grade.sin()); }
    let mut braking_from: Option<(f64, V3)> = None;
    let mut stop: Option<(f64, f64)> = None;
    let mut lift_at: Option<f64> = None;
    let mut tip_at: Option<f64> = None;
    let mut slide_at: Option<f64> = None;
    let mut start_pos = sim.pos;
    let steps = (total / DT) as usize;
    for k in 0..steps {
        let t = sim.t;
        let (mut throttle, mut brake, mut steer, mut levers) = (0.0, 0.0, 0.0, (0.0, 0.0));
        match setup.test {
            Test::Settle => { brake = 1.0; }
            Test::Launch => { if t < settle { brake = 1.0; } else { if !started { start_pos = sim.pos; started = true; } throttle = 1.0; levers = (1.0, 1.0); } }
            Test::Brake => {
                if t < settle { brake = 1.0; } else if t < settle + 2.0 {
                    if !rolling { sim.roll_at(v0); rolling = true; }
                    let e = v0 - sim.speed(); throttle = (e * 0.8).clamp(0.0, 1.0); levers = (throttle, throttle);
                } else {
                    if braking_from.is_none() { braking_from = Some((sim.speed(), sim.pos)); }
                    brake = 1.0;
                    if stop.is_none() && sim.speed().abs() < 0.1 { let (_, p0) = braking_from.unwrap(); stop = Some((t - settle - 2.0, (sim.pos - p0).len())); }
                }
            }
            Test::Turn => {
                if t < settle { brake = 1.0; } else if tracked {
                    // a tracked machine turns from rest on its levers: the outer belt full, the inner slowed (half steering stops it, full counter-rotates it)
                    let inner = 1.0 - 2.0 * setup.steer.abs();
                    levers = if setup.steer > 0.0 { (inner, 1.0) } else { (1.0, inner) };
                    throttle = 1.0;
                } else {
                    if !rolling { sim.roll_at(v0); rolling = true; }
                    let e = v0 - sim.speed();
                    throttle = (e * 0.8).clamp(0.0, 1.0); brake = (-e * 0.3).clamp(0.0, 1.0);
                    steer = setup.steer;
                }
            }
            Test::Climb => {
                if t < settle + 2.0 { brake = 1.0; if t >= settle && !started { start_pos = sim.pos; started = true; } }
                else { throttle = 1.0; levers = (1.0, 1.0); }
            }
            Test::Tilt => {
                brake = 1.0;
                if t > settle { tilt = ((t - settle) * 2.0).min(60.0); let a = tilt.to_radians(); sim.gravity = v3(-tilt_dir * -G * a.sin(), -G * a.cos(), 0.0); }
                if t > settle {
                    let lifted_side = rig.wheels.iter().enumerate().filter(|(_, w)| w.side * tilt_dir < 0.0).all(|(i, _)| sim.wh[i].n <= 1.0);
                    if lift_at.is_none() && lifted_side { lift_at = Some(tilt); }
                    let roll = sim.left().y.asin().to_degrees() * -tilt_dir;
                    if tip_at.is_none() && roll > 25.0 { tip_at = Some(tilt); }
                    // sliding: the tyres' contacts move over the ground (leaning alone moves the body, not them)
                    let moved = sim.wh.iter().zip(&contact0).filter(|(s, _)| s.n > 0.0).map(|(s, c0)| v3(s.at.x - c0.x, 0.0, s.at.z - c0.z).len()).fold(f64::MAX, f64::min);
                    if slide_at.is_none() && tip_at.is_none() && moved < f64::MAX && moved > 0.25 { slide_at = Some(tilt); }
                } else { contact0 = sim.wh.iter().map(|s| s.at).collect(); }
            }
        }
        sim.step(throttle, brake, steer, levers);
        let over = sim.up().y < 0.5;
        if sim.blew_up() { if !(over || tip_at.is_some()) { unstable = true; } break; }
        if setup.test != Test::Tilt && over { if k % per != 0 { samples.push(sim.sample(prev_v, every, throttle, brake, tilt)); } break; }
        if k % per == 0 {
            samples.push(sim.sample(prev_v, every, throttle, brake, tilt));
            prev_v = sim.vel;
            if setup.test == Test::Brake && stop.is_some() && t > settle + 2.0 + stop.unwrap().0 + 1.0 { break; }
            if setup.test == Test::Tilt && (tip_at.is_some() || slide_at.is_some()) && t > settle + 1.0 + tilt / 2.0 + 2.0 { break; }
            if setup.test == Test::Tilt && tip_at.is_some() && sim.up().y < 0.7 { break; }
        }
    }

    // what it found
    let mut summary: Vec<(String, String)> = vec![];
    let mut verdict = String::new();
    let after = |t0: f64| samples.iter().filter(move |s| s.t >= t0);
    let mut push = |k: &str, v: String| summary.push((k.to_string(), v));
    if unstable { verdict = "The run went unstable (a spring or the tyres threw it): look for a very stiff or very soft setting, or a centre of mass far outside the wheels.".into(); }
    match setup.test {
        Test::Settle => {
            if let Some(last) = samples.last() {
                let tot: f64 = last.load.iter().sum();
                push("Carried", if rig.jack.is_some() { format!("{:.1} kN on its wheels and {:.1} kN on its jack, of {:.1} kN", tot / 1000.0, last.jack / 1000.0, w_total / 1000.0) } else { format!("{:.1} kN of {:.1} kN", tot / 1000.0, w_total / 1000.0) });
                let worst = last.load.iter().zip(&st.loads).enumerate().map(|(i, (a, b))| (i, (a - b) / w_total.max(1.0) * 100.0)).max_by(|a, b| a.1.abs().partial_cmp(&b.1.abs()).unwrap()).unwrap_or((0, 0.0));
                push("Largest change from standstill figure", format!("{} {:+.1}% of the weight", labels.get(worst.0).cloned().unwrap_or_default(), worst.1));
                push("Lean", format!("pitch {:+.1}°, roll {:+.1}°", last.pitch, last.roll));
                let tr = last.travel.iter().cloned().fold(0.0, f64::max);
                push("Most spring travel used", format!("{:.0}%", tr * 100.0));
                if verdict.is_empty() { verdict = if worst.1.abs() < 3.0 { "It settles where the standstill figures say.".into() } else { "It settles differently from the standstill figures: the springs or a bogie share the load otherwise.".into() }; }
            }
        }
        Test::Launch => {
            let t_to = |kmh: f64| after(settle).find(|s| s.speed * 3.6 >= kmh).map(|s| s.t - settle);
            let marks: Vec<(f64, Option<f64>)> = [10.0, 20.0, 40.0, 60.0, 80.0].iter().map(|&k| (k, t_to(k))).collect();
            let top = after(settle).map(|s| s.speed).fold(0.0, f64::max);
            push("Top speed reached", format!("{:.1} km/h", top * 3.6));
            for (k, t) in &marks { if let Some(t) = t { push(&format!("0-{:.0} km/h", k), format!("{:.1} s", t)); } }
            let pk = after(settle).map(|s| s.ax).fold(0.0, f64::max);
            push("Peak pull", format!("{:.2} g", pk));
            let slip = after(settle).flat_map(|s| s.slip.iter().cloned()).fold(0.0, f64::max);
            push("Most wheelspin", format!("{:.0}% slip", slip * 100.0));
            let front: Vec<usize> = rig.wheels.iter().enumerate().filter(|(_, w)| w.line == 0).map(|(i, _)| i).collect();
            if !front.is_empty() && !tracked {
                let minf = after(settle).map(|s| front.iter().map(|&i| s.load[i]).sum::<f64>()).fold(f64::MAX, f64::min);
                push("Front line lightest", format!("{:.0}% of the weight", 100.0 * minf / w_total.max(1.0)));
                if minf < 0.05 * w_total { notes.push("The front comes off the ground under full throttle (a wheelie): move weight forward or soften first gear.".into()); }
            }
            if let Some(last) = samples.last() { push("Distance", format!("{:.0} m in {:.0} s", (last.pos - start_pos).len(), setup.secs)); }
            if !has_drive { verdict = "No drive: nothing pushes it.".into(); }
            if verdict.is_empty() { verdict = format!("{:.0} km/h after {:.0} s{}.", top * 3.6, setup.secs, if slip > 0.3 { ", with heavy wheelspin" } else { "" }); }
        }
        Test::Brake => {
            if let (Some((vb, _)), Some((ts, d))) = (braking_from, stop) {
                push("From", format!("{:.0} km/h", vb * 3.6));
                push("Stopped in", format!("{:.1} m, {:.1} s", d, ts));
                push("Mean deceleration", format!("{:.2} g", vb * vb / (2.0 * d.max(0.01)) / G));
                let pk = after(settle + 2.0).map(|s| -s.ax).fold(0.0, f64::max);
                push("Peak deceleration", format!("{:.2} g", pk));
                let front: Vec<usize> = rig.wheels.iter().enumerate().filter(|(_, w)| w.line == 0).map(|(i, _)| i).collect();
                if !front.is_empty() {
                    let mx = after(settle + 2.0).map(|s| front.iter().map(|&i| s.load[i]).sum::<f64>()).fold(0.0, f64::max);
                    push("Front line heaviest", format!("{:.0}% of the weight", 100.0 * mx / w_total.max(1.0)));
                }
                let dive = after(settle + 2.0).map(|s| s.pitch).fold(0.0, f64::min);
                push("Nose dive", format!("{:.1}°", dive));
                let locked = after(settle + 2.0).filter(|s| s.speed.abs() > 1.0).any(|s| s.slip.iter().zip(&s.load).any(|(k, n)| *n > 0.0 && *k < -0.9));
                push("Wheels lock", (if locked { "yes" } else { "no" }).into());
                verdict = format!("{} m from {:.0} km/h ({:.2} g).", if d < 10.0 { format!("{:.1}", d) } else { format!("{:.0}", d) }, vb * 3.6, vb * vb / (2.0 * d.max(0.01)) / G);
            } else if verdict.is_empty() { verdict = "It did not stop within 25 s: the brakes are too weak for its weight.".into(); }
        }
        Test::Turn => {
            let steady: Vec<&Sample> = after(settle + setup.secs * 0.6).collect();
            if !steady.is_empty() {
                let n = steady.len() as f64;
                let v = steady.iter().map(|s| s.speed).sum::<f64>() / n;
                let yr = steady.iter().map(|s| s.yaw_rate).sum::<f64>() / n;
                let ay = steady.iter().map(|s| s.ay).sum::<f64>() / n;
                let roll = steady.iter().map(|s| s.roll).sum::<f64>() / n;
                push("Speed held", format!("{:.0} km/h", v * 3.6));
                if yr.abs() > 0.5 { push("Radius", format!("{:.1} m", v / yr.to_radians().abs())); }
                push("Lateral", format!("{:.2} g", ay.abs()));
                push("Lean", format!("{:.1}°", roll));
                if let Drive::Road(d) = &rig.drive {
                    let wb = rig.lines.first().map(|l| l.1).unwrap_or(0.0) - rig.lines.last().map(|l| l.1).unwrap_or(0.0);
                    let geo = wb / (setup.steer.abs() * d.steer_max_deg).to_radians().tan().max(1e-3);
                    if yr.abs() > 0.5 { let r = v / yr.to_radians().abs(); push("Against the steering's radius", format!("{:.1} x ({:.1} m)", r / geo, geo)); if r / geo > 1.3 { notes.push("It runs wide of where the wheels point: understeer (the front tyres slide first).".into()); } if r / geo < 0.8 { notes.push("It turns tighter than the wheels point: oversteer (the rear slides).".into()); } }
                }
            }
            let min_load = after(settle + 1.0).map(|s| s.load.iter().cloned().fold(f64::MAX, f64::min)).fold(f64::MAX, f64::min);
            // a wheel off the ground for a moment over a tenth of a second; a track's belt only when all its stations are off together
            let lifted: Vec<String> = {
                let mut v: Vec<String> = vec![];
                let mut off = vec![0usize; labels.len() + 2];
                for s in after(settle + 1.0) {
                    let belt_off = |b: usize| rig.wheels.iter().enumerate().filter(|(_, w)| w.belt == Some(b)).all(|(i, _)| s.load[i] <= 1.0);
                    for (i, w) in rig.wheels.iter().enumerate() {
                        let up = match w.belt { Some(b) => belt_off(b), None => s.load[i] <= 1.0 && st.loads[i] > 0.0 };
                        let key = match w.belt { Some(b) => labels.len() + b, None => i };
                        off[key] = if up { off[key] + 1 } else { 0 };
                        let name = match w.belt { Some(0) => "left track".to_string(), Some(_) => "right track".to_string(), None => labels[i].clone() };
                        if off[key] as f64 * every >= 0.1 && !v.contains(&name) { v.push(name); }
                    }
                }
                v
            };
            push("Lightest wheel", format!("{:.1} kN", min_load.max(0.0) / 1000.0));
            let rolled = samples.iter().any(|s| s.roll.abs() > 40.0) || samples.last().map_or(false, |s| s.roll.abs() > 30.0);
            if !lifted.is_empty() { push("Lifted", lifted.join(", ")); }
            let jerk = after(settle).map(|s| s.ax.abs()).fold(0.0, f64::max);
            if tracked && jerk > 0.6 { notes.push(format!("It pulls off at up to {:.1} g on its levers: the rimpull rocks it over its end stations (see the flags).", jerk)); }
            verdict = if rolled { "It rolled over.".into() } else if !lifted.is_empty() { format!("It lifts {} but stays up.", lifted.join(", ")) } else { "It holds the turn on all its wheels.".into() };
        }
        Test::Climb => {
            let held = samples.iter().filter(|s| s.t > settle && s.t < settle + 2.0).map(|s| (s.pos - start_pos).len()).fold(0.0, f64::max);
            push("Grade", format!("{:.0}% ({:.1}°)", setup.grade_pct, grade.to_degrees()));
            push("On its brakes", if held < 0.05 { "holds".into() } else { format!("slides {:.2} m in 2 s", held) });
            let p0 = samples.iter().find(|s| s.t >= settle + 2.0).map(|s| s.pos).unwrap_or(start_pos);
            if let Some(last) = samples.last() {
                let up = (last.pos - p0).dot(v3(0.0, 0.0, 1.0));
                push("Went up", format!("{:.1} m in {:.0} s", up, setup.secs));
                push("Speed at the end", format!("{:.1} km/h", last.speed * 3.6));
                let slip = after(settle + 2.0).flat_map(|s| s.slip.iter().cloned()).fold(0.0, f64::max);
                push("Most wheelspin", format!("{:.0}%", slip * 100.0));
                verdict = if up > 2.0 { format!("It climbs {:.0}%.", setup.grade_pct) } else if up < -0.5 { format!("It slides back down {:.0}%.", setup.grade_pct) } else { format!("It cannot climb {:.0}%: it stalls or spins in place.", setup.grade_pct) };
            }
        }
        Test::Tilt => {
            push("Tilted toward", (if tilt_dir > 0.0 { "its left" } else { "its right" }).into());
            push("Upper wheels lift at", lift_at.map_or("-".into(), |x| format!("{:.0}°", x)));
            push("Tips over at", tip_at.map_or("-".into(), |x| format!("{:.0}°", x)));
            push("Slides at", slide_at.map_or("-".into(), |x| format!("{:.0}°", x)));
            push("Standstill figure", format!("{:.0}°", if tilt_dir > 0.0 { rep_tip.left } else { rep_tip.right }));
            verdict = match (tip_at, slide_at) { (Some(t), _) => format!("It tips over at {:.0}° of side slope.", t), (None, Some(s)) => format!("It slides down at {:.0}° before it tips.", s), _ => "It stays put up to 60°.".into() };
        }
    }
    if unstable && !verdict.starts_with("The run") { verdict = format!("The run went unstable. {}", verdict); }
    Run { setup: setup.clone(), samples, labels, summary, verdict, notes, static_loads: st.loads }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn truck() -> Rig {
        Rig::from_item(&json!({"name": "t", "body": [{"name": "c", "mass": 8000, "center_of_mass": [0.0, 1.2, -1.5], "inertia": [30000, 32000, 8000]}],
            "wheels": {"radius": 0.5, "mass": 150, "suspension_max": 0.2, "suspension_freq": 2.0, "suspension_damping": 0.7, "tyre_freq": 6.0, "friction": 1.0},
            "axle": [{"name": "f", "z": 0.0, "y": 0.6, "track": 2.0}, {"name": "r", "z": -4.0, "y": 0.6, "track": 2.0}],
            "road_drive": [{"engine": "e", "axles": ["f", "r"], "engine_torque": 1500, "gear_ratios": [6.0, 3.5, 2.0, 1.3, 1.0], "differential_ratio": 4.5, "max_speed": 25, "brake_torque": 12000, "steer_max_deg": 35}],
            "engine": [{"name": "e", "idle_rpm": 700, "rated_rpm": 2200}]}), "t")
    }

    #[test]
    fn it_settles_on_the_standstill_loads() {
        let r = truck();
        let run = run(&r, &Setup { test: Test::Settle, ..Default::default() });
        let last = run.samples.last().unwrap();
        let tot: f64 = last.load.iter().sum();
        assert!((tot - 8000.0 * G).abs() / (8000.0 * G) < 0.02, "the springs carry the weight: {}", tot);
        for (a, b) in last.load.iter().zip(&run.static_loads) { assert!((a - b).abs() / (8000.0 * G) < 0.03, "{:?} against {:?}", last.load, run.static_loads); }
        assert!(last.pitch.abs() < 1.0 && last.roll.abs() < 0.5, "it sits level: {} {}", last.pitch, last.roll);
    }

    #[test]
    fn it_drives_off_brakes_and_turns() {
        let r = truck();
        let l = run(&r, &Setup { test: Test::Launch, secs: 15.0, ..Default::default() });
        let top = l.samples.iter().map(|s| s.speed).fold(0.0, f64::max);
        assert!(top > 10.0, "it gets going: {} m/s, {}", top, l.verdict);
        assert!(l.samples.iter().any(|s| s.gear > 1), "it shifts up");
        let b = run(&r, &Setup { test: Test::Brake, speed_kmh: 40.0, ..Default::default() });
        assert!(b.verdict.contains(" m from"), "{}", b.verdict);
        let dist: f64 = b.summary.iter().find(|x| x.0 == "Stopped in").map(|x| x.1.split(' ').next().unwrap().parse().unwrap()).unwrap();
        assert!(dist > 6.0 && dist < 30.0, "a 40 km/h stop on ~0.75-1 g: {} m", dist);
        let t = run(&r, &Setup { test: Test::Turn, speed_kmh: 20.0, steer: 0.4, secs: 8.0, ..Default::default() });
        let yr = t.samples.last().unwrap().yaw_rate;
        assert!(yr > 5.0, "steering left turns it left: {} deg/s ({})", yr, t.verdict);
    }

    #[test]
    fn it_holds_a_slope_and_tips_in_a_tilt() {
        let r = truck();
        let c = run(&r, &Setup { test: Test::Climb, grade_pct: 25.0, secs: 6.0, ..Default::default() });
        assert!(c.summary.iter().any(|x| x.0 == "On its brakes" && x.1 == "holds"), "{:?}", c.summary);
        let t = run(&r, &Setup { test: Test::Tilt, ..Default::default() });
        assert!(t.verdict.contains("tips over") || t.verdict.contains("slides"), "{}", t.verdict);
    }

    #[test]
    fn a_towed_item_stands_on_its_jack_and_wheels() {
        let r = Rig::from_item(&json!({"name": "dog", "body": [{"name": "c", "mass": 6000, "center_of_mass": [0.0, 1.2, 0.5], "inertia": [20000, 22000, 6000]}],
            "wheels": {"radius": 0.5, "mass": 100, "tyre_freq": 6.0, "friction": 1.0},
            "axle": [{"name": "a", "z": -1.0, "y": 0.5, "track": 2.0, "mount": "tyre"}],
            "drawbar": {"jack_at": [0.0, 0.6, 4.0], "jack_half": [0.2, 0.04, 0.2], "leg_travel": 0.6, "brake_torque": 8000}}), "dog");
        let st = stance(&r);
        assert!((st.jack_load / (6000.0 * G) - 0.3).abs() < 0.02, "jack {}", st.jack_load);
        let settle = run(&r, &Setup { test: Test::Settle, ..Default::default() });
        assert!(settle.verdict.starts_with("It settles where"), "{}", settle.verdict);
        let last = settle.samples.last().unwrap();
        assert!((last.jack - st.jack_load).abs() / (6000.0 * G) < 0.03, "{} against {}", last.jack, st.jack_load);
        assert!(run(&r, &Setup { test: Test::Launch, ..Default::default() }).verdict.starts_with("Towed"));
        assert!(run(&r, &Setup { test: Test::Tilt, ..Default::default() }).verdict.starts_with("It "));
    }
}
