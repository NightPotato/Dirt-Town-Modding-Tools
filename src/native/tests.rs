//! Checks for the native viewport's maths, run on the backend's real scene of an official example.
use super::viewport::*;
use eframe::egui::{self, Pos2, Rect};

fn rect() -> Rect { Rect::from_min_size(Pos2::new(100.0, 50.0), egui::vec2(800.0, 500.0)) }

/// A ray through a point's screen position passes through that point: project() and ray() agree.
#[test]
fn ray_goes_through_projected_point() {
    let mut c = Camera::new();
    c.yaw = 1.1; c.pitch = 0.4; c.dist = 7.0; c.target = [0.5, 1.0, -0.5];
    for p in [[0.0, 0.0, 0.0], [1.0, 2.0, 3.0], [-2.0, 0.5, 1.0]] {
        let s = c.project(p, rect()).expect("in front");
        let (o, d) = c.ray(s, rect());
        let t = dot(sub(p, o), d);
        let miss = sub(p, add(o, mul(d, t)));
        assert!(dot(miss, miss).sqrt() < 1e-3, "ray misses {:?} by {:?}", p, miss);
    }
}

fn backhoe() -> Option<Scene> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let ex = ["../../Ref/official/examples/backhoe", "../../../../../Ref/official/examples/backhoe"].iter().map(|r| dir.join(r)).find(|p| p.join("mod.toml").exists())?;
    let mut st = crate::new_state();
    crate::server::open_initial(&mut st, ex.to_str().unwrap()).expect("open");
    Some(Scene::build(&st.scene, &st.geom, 1))
}

/// A ray at a part's screen position picks that part, or one in front of it; the empty corner of the view picks nothing.
#[test]
fn picks_real_parts() {
    let Some(sc) = backhoe() else { eprintln!("backhoe example not found, skipped"); return };
    assert!(sc.objects.len() > 10 && sc.soup.len() > 9 * 3 * 1000, "scene built: {} parts, {} floats", sc.objects.len(), sc.soup.len());
    let mut cam = Camera::new();
    cam.frame(sc.bounds.expect("bounds"));
    let r = rect();
    let (o, d) = cam.ray(Pos2::new(r.left() + 2.0, r.top() + 2.0), r);
    assert!(sc.pick(o, d).is_none(), "the corner of the view is empty");
    let (mut ok, mut n) = (0, 0);
    for (oi, ob) in sc.objects.iter().enumerate().filter(|(_, o)| o.count >= 3) {
        let at = |j: usize| { let s = (ob.first + j) * 9; [sc.soup[s], sc.soup[s + 1], sc.soup[s + 2]] };
        let c = mul(add(add(at(0), at(1)), at(2)), 1.0 / 3.0);
        let Some(p) = cam.project(c, r) else { continue };
        if !r.contains(p) { continue; }
        let (o, d) = cam.ray(p, r);
        let Some((hit, t)) = sc.pick_t(o, d) else { panic!("a ray at part {} hit nothing, but it passes through its triangle", ob.name) };
        n += 1;
        if hit == oi { ok += 1; } else {
            // another part was picked: it has to be nearer along the ray than the point aimed at
            let dist = dot(sub(c, o), d);
            assert!(t <= dist + 1e-3, "aimed at {} ({:.3} m away) but picked {} at {:.3} m: farther, so the pick is wrong", ob.name, dist, sc.objects[hit].name, t);
        }
    }
    assert!(n > 20, "only {} parts could be aimed at", n);
    assert!(ok > 10, "only {} of {} aimed parts were picked directly", ok, n);
}

/// Framing a scene puts all of it inside the view.
#[test]
fn frame_shows_everything() {
    let Some(sc) = backhoe() else { return };
    let mut cam = Camera::new();
    let b = sc.bounds.unwrap();
    cam.frame(b);
    let r = rect();
    for i in 0..8usize {
        let c = [if i & 1 == 0 { b[0][0] } else { b[1][0] }, if i & 2 == 0 { b[0][1] } else { b[1][1] }, if i & 4 == 0 { b[0][2] } else { b[1][2] }];
        let p = cam.project(c, r).expect("corner in front of the camera");
        assert!(r.expand(1.0).contains(p), "box corner {:?} falls outside the view at {:?}", c, p);
    }
}
