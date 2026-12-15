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
    cam.frame(sc.bounds.expect("bounds"), 1.6);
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
    cam.frame(b, 1.6);
    let r = rect();
    for i in 0..8usize {
        let c = [if i & 1 == 0 { b[0][0] } else { b[1][0] }, if i & 2 == 0 { b[0][1] } else { b[1][1] }, if i & 4 == 0 { b[0][2] } else { b[1][2] }];
        let p = cam.project(c, r).expect("corner in front of the camera");
        assert!(r.expand(1.0).contains(p), "box corner {:?} falls outside the view at {:?}", c, p);
    }
}

// ---- forms ----
use super::forms;
use serde_json::{json, Value};

fn backhoe_project() -> Option<(Value, Vec<String>)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let ex = ["../../Ref/official/examples/backhoe", "../../../../../Ref/official/examples/backhoe"].iter().map(|r| dir.join(r)).find(|p| p.join("mod.toml").exists())?;
    let mut st = crate::new_state();
    crate::server::open_initial(&mut st, ex.to_str().unwrap()).expect("open");
    let sc = Scene::build(&st.scene, &st.geom, 1);
    Some((st.project.clone(), sc.objects.iter().map(|o| o.name.clone()).collect()))
}

/// Draw `f` for one headless frame (egui's own context, no window).
fn frame(f: impl FnOnce(&mut egui::Ui)) {
    let ctx = egui::Context::default();
    let mut f = Some(f);
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 700.0))), ..Default::default() }, |ui| {
        if let Some(f) = f.take() { f(ui); }
    });
    out.textures_delta.clear();
}

/// Every table of the schema draws without panicking: on the real backhoe item, on an empty item, and after a row is added to each array table.
#[test]
fn every_table_draws() {
    let Some((proj, parts)) = backhoe_project() else { eprintln!("backhoe example not found, skipped"); return };
    let schema = crate::server::schema();
    let names: Vec<String> = schema["tables"].as_object().unwrap().keys().cloned().collect();
    assert!(names.len() > 50);
    let profile = schema["branches"]["staging2"].clone();
    for start in [proj["item"].clone(), json!({})] {
        let mut item = start;
        for pass in 0..2 {
            let refs = forms::Refs::new(&item, &schema, parts.clone());
            let br = forms::Branch { profile: &profile };
            let mut changed_any = false;
            frame(|ui| { for n in &names { changed_any |= forms::table(ui, n, &mut item, &schema, &refs, &br); } });
            if pass == 0 {
                // add one row (or the block) to every table by the same call the + Add button makes
                for n in &names {
                    let spec = &schema["tables"][n];
                    let existing: Vec<Value> = item[n.as_str()].as_array().cloned().unwrap_or_default();
                    let refs = forms::Refs::new(&item, &schema, parts.clone());
                    let row = forms::new_row(n, spec, &existing, &item, &refs);
                    assert!(row.is_object(), "{} makes no row", n);
                    for f in spec["fields"].as_array().into_iter().flatten().filter(|f| f["req"] == true) {
                        let k = f["key"].as_str().unwrap();
                        if f["type"] == "ref" || f["type"] == "signal" { continue; } // a ref or signal with nothing to point at stays empty
                        assert!(row.get(k).is_some() || f["default"].is_null() && f["type"] == "any", "new {} row lacks its required key {}", n, k);
                    }
                    if spec["array"] == true { item.as_object_mut().unwrap().entry(n.as_str()).or_insert_with(|| json!([])).as_array_mut().unwrap().push(row); } else { item[n.as_str()] = row; }
                }
            }
            let _ = changed_any;
        }
    }
}

/// A name that is taken gets the next free number, not a repeat.
#[test]
fn unique_names_count_up() {
    assert_eq!(forms::unique("axle", &["axle".into(), "axle2".into()]), "axle3");
    assert_eq!(forms::unique("joint3", &["joint".into()]), "joint2");
    assert_eq!(forms::unique("", &[]), "item2");
}

/// Signals come from unit rows and their outputs, so a filter's `travel.left` is offered once the filter exists.
#[test]
fn signals_follow_the_units() {
    let Some((proj, parts)) = backhoe_project() else { return };
    let schema = crate::server::schema();
    let refs = forms::Refs::new(&proj["item"], &schema, parts);
    assert!(!refs.signals.is_empty(), "the backhoe has controls and filters, so it puts out signals");
    assert!(refs.signals.iter().all(|s| s.contains('.')), "{:?}", refs.signals);
    assert!(refs.options("body").len() >= 5);
}

/// A tall, narrow view (a small window, a tiled one) still shows the whole model: the narrower angle decides the distance.
#[test]
fn frame_fits_a_narrow_view() {
    let Some(sc) = backhoe() else { return };
    let b = sc.bounds.unwrap();
    let tall = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::vec2(380.0, 760.0));
    let mut cam = Camera::new();
    cam.frame(b, tall.width() / tall.height());
    for i in 0..8usize {
        let c = [if i & 1 == 0 { b[0][0] } else { b[1][0] }, if i & 2 == 0 { b[0][1] } else { b[1][1] }, if i & 4 == 0 { b[0][2] } else { b[1][2] }];
        let p = cam.project(c, tall).expect("in front");
        assert!(tall.expand(1.0).contains(p), "corner {:?} lands at {:?}, outside {:?}", c, p, tall);
    }
}
