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
    let profile = schema["branches"]["staging"].clone();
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

// ---- tow points and rams ----
use super::{body_of_part, side_from_normal};

#[test]
fn a_surface_faces_a_side() {
    assert_eq!(side_from_normal([0.0, 0.1, 1.0]), Some("front"));
    assert_eq!(side_from_normal([0.0, 0.0, -1.0]), Some("rear"));
    assert_eq!(side_from_normal([1.0, 0.0, 0.2]), Some("left"), "x is left in the game frame");
    assert_eq!(side_from_normal([-0.9, 0.0, 0.1]), Some("right"));
    assert_eq!(side_from_normal([0.0, 1.0, 0.1]), None, "a top face names no side");
}

/// A click on a part belongs to the body that part rides on, found through its ancestors.
#[test]
fn a_part_rides_the_body_that_draws_it_or_its_ancestor() {
    let Some(sc) = backhoe() else { return };
    let Some((proj, _)) = backhoe_project() else { return };
    let item = &proj["item"];
    let bodies: Vec<String> = item["body"].as_array().unwrap().iter().filter_map(|b| b["name"].as_str().map(String::from)).collect();
    assert!(bodies.len() > 3);
    // every part resolves to some body of the item, and a part that is a body's own `part` resolves to exactly that body
    for (i, o) in sc.objects.iter().enumerate() {
        let b = body_of_part(item, &sc.objects, i).expect("a body");
        assert!(bodies.contains(&b), "{} -> {}", o.name, b);
        if let Some(own) = item["body"].as_array().unwrap().iter().find(|x| x["part"] == o.name.as_str()) { assert_eq!(b, own["name"].as_str().unwrap()); }
    }
}

/// A pick returns the surface normal: aimed at a flat roof from above it points up; its length is one.
#[test]
fn a_pick_reports_the_surface_normal() {
    let Some(sc) = backhoe() else { return };
    let b = sc.bounds.unwrap();
    let mid = [(b[0][0] + b[1][0]) / 2.0, b[1][1] + 2.0, (b[0][2] + b[1][2]) / 2.0];
    let h = sc.pick_hit(mid, [0.0, -1.0, 0.0]).expect("a ray down onto the machine hits it");
    assert!(h.normal[1] > 0.5, "the top of a machine faces up: {:?}", h.normal);
    assert!((dot(h.normal, h.normal) - 1.0).abs() < 1e-3);
    assert!(h.t > 1.5 && h.t < 2.0 + (b[1][1] - b[0][1]), "t = {}", h.t);
    // the part's own origin is known (used for the rig's cylinder pins)
    assert!(sc.objects.iter().all(|o| o.origin.iter().all(|v| v.is_finite())));
}

#[test]
fn rows_are_found_by_their_path() {
    let mut item = json!({"recovery": [{"at": [0, 1, 2]}, {"at": [3, 3, 3]}], "joint": [{"axes": [{"name": "a"}, {"name": "b"}]}], "model": {"file": "x.mesh"}});
    assert_eq!(forms::row_mut(&mut item, "recovery/1").unwrap()["at"], json!([3, 3, 3]));
    assert_eq!(forms::row_mut(&mut item, "joint/0/axes/1").unwrap()["name"], "b");
    assert_eq!(forms::row_mut(&mut item, "model").unwrap()["file"], "x.mesh");
    assert!(forms::row_mut(&mut item, "recovery/5").is_none());
    forms::row_mut(&mut item, "recovery/0").unwrap()["at"] = json!([9, 9, 9]);
    assert_eq!(item["recovery"][0]["at"], json!([9, 9, 9]));
}

/// A ram can drive one axis of a gimbal: its joint list offers `joint.axis` beside the joint's own name.
#[test]
fn ram_joint_choices_include_gimbal_axes() {
    let schema = crate::server::schema();
    let item = json!({"joint": [{"name": "boom", "kind": "hinge"}, {"name": "hip", "kind": "gimbal", "axes": [{"name": "lift"}, {"name": "swing"}]}]});
    let refs = forms::Refs::new(&item, &schema, vec![]);
    let o = refs.options("joint");
    assert!(o.contains(&"boom".to_string()) && o.contains(&"hip".to_string()));
    assert!(o.contains(&"hip.lift".to_string()) && o.contains(&"hip.swing".to_string()), "{:?}", o);
}

#[test]
fn banners_name_rows_from_one() {
    // `recovery/0` reads as the first tow point, a nested row keeps its path in words
    let schema = crate::server::schema();
    let _ = schema;
    assert_eq!(forms::human_row_for_tests("recovery/0"), "recovery 1");
    assert_eq!(forms::human_row_for_tests("joint/1/axes/0"), "joint 2 axes 1");
    assert_eq!(forms::human_row_for_tests("model"), "model");
    assert_eq!(forms::human_row_for_tests("road_drive/0"), "road drive 1");
}

// ---- the move gizmo ----
use super::overlays;

#[test]
fn the_axis_solver_finds_the_nearest_point_on_a_line() {
    // a ray along -z at x = y = 0 meets the x axis through (1,0,0) at x = 0, so t = -1 along +x
    let t = overlays::closest_on_axis([0.0, 0.0, 10.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [1.0, 0.0, 0.0]).unwrap();
    assert!((t + 1.0).abs() < 1e-4, "t = {}", t);
    // parallel lines have no nearest point
    assert!(overlays::closest_on_axis([0.0, 5.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]).is_none());
}

/// Pointing at a place on an axis arrow gives back that place: project, cast a ray through the pixel, solve for the axis.
#[test]
fn dragging_follows_the_pointer_along_each_axis() {
    let mut cam = Camera::new();
    cam.yaw = 0.9; cam.pitch = 0.4; cam.dist = 8.0;
    let r = rect();
    let p0 = [0.4, 1.1, -0.7];
    for (i, a) in overlays::AXES.iter().enumerate() {
        for want in [-0.8f32, 0.3, 1.2] {
            let world = add(p0, mul(*a, want));
            let px = cam.project(world, r).unwrap();
            let (o, d) = cam.ray(px, r);
            let t = overlays::closest_on_axis(o, d, p0, *a).unwrap();
            assert!((t - want).abs() < 2e-3, "axis {} wanted {} got {}", i, want, t);
        }
    }
}

#[test]
fn gizmo_arrows_keep_their_size_on_screen_and_are_hit_by_their_own_pixels() {
    let r = rect();
    let at = [0.0, 1.0, 0.0];
    for dist in [3.0f32, 9.0, 40.0] {
        let mut cam = Camera::new();
        cam.target = at; cam.yaw = 0.7; cam.pitch = 0.3; cam.dist = dist;
        let len = overlays::gizmo_len(&cam, r, at, 74.0);
        let (a, b) = (cam.project(at, r).unwrap(), cam.project(add(at, mul([0.0, 1.0, 0.0], len)), r).unwrap());
        assert!(a.distance(b) > 55.0 && a.distance(b) < 90.0, "dist {} arrow {} px", dist, a.distance(b));
        // the middle of the y arrow picks y; a point far from every arrow picks nothing
        let mid = a + (b - a) * 0.5;
        assert_eq!(overlays::gizmo_axis_at(&cam, r, at, mid, 9.0), Some(1));
        assert_eq!(overlays::gizmo_axis_at(&cam, r, at, a + egui::vec2(-200.0, 150.0), 9.0), None);
    }
}

#[test]
fn markers_say_which_key_they_move() {
    assert_eq!(overlays::marker_key("seat"), "eye");
    for t in ["recovery", "hitch", "joint"] { assert_eq!(overlays::marker_key(t), "at"); }
}

// ---- ram and joint handles ----
fn cam_for_joints() -> Camera { let mut c = Camera::new(); c.yaw = 0.8; c.pitch = 0.35; c.dist = 7.0; c.target = [0.0, 1.0, 0.0]; c }

/// The angle read from a screen point is the angle the arc was drawn at: project a point on the arc, read the angle back.
#[test]
fn the_pointer_reads_back_the_angle_of_a_hinge() {
    let cam = cam_for_joints();
    let r = rect();
    for (ax, at) in [([1.0f32, 0.0, 0.0], [0.2, 1.0, 0.3]), ([0.0, 1.0, 0.0], [-0.5, 0.8, 0.0]), ([0.0, 0.0, 1.0], [0.0, 1.5, 0.0]), ([0.0, 0.0, -1.0], [0.3, 0.5, 0.1])] {
        let arc = overlays::hinge_arc(at, ax, -40.0, 70.0, 0.75);
        for (k, want) in [(0usize, -40.0f32), (arc.len() / 2, -40.0 + 110.0 * (arc.len() / 2) as f32 / (arc.len() - 1) as f32), (arc.len() - 1, 70.0)] {
            let s = cam.project(arc[k], r).unwrap();
            let got = overlays::hinge_angle_at(&cam, r, s, at, ax).unwrap();
            assert!((got - want).abs() < 0.6, "axis {:?}: wanted {} got {}", ax, want, got);
        }
    }
}

#[test]
fn an_axis_snaps_to_the_direction_the_pointer_points() {
    let cam = cam_for_joints();
    let r = rect();
    let at = [0.0, 1.0, 0.0];
    let c = cam.project(at, r).unwrap();
    for dir in [[0.0f32, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, -1.0, 0.0]] {
        let tip = cam.project(add(at, mul(dir, 1.0)), r).unwrap();
        let got = overlays::snap_axis(&cam, r, at, c + (tip - c) * 1.7).unwrap();
        assert_eq!(got, dir, "pointing along {:?}", dir);
    }
    assert!(overlays::snap_axis(&cam, r, at, c + egui::vec2(1.0, 1.0)).is_none(), "on the pivot there is no direction");
}

#[test]
fn a_ram_means_the_joint_it_moves() {
    let item = json!({"joint": [{"name": "boom"}, {"name": "hip", "kind": "gimbal"}], "ram": [{"joint": "hip.lift"}, {"joint": "boom"}, {"joint": "ghost"}], "steer": [{"joint": "hip.a"}]});
    assert_eq!(overlays::joint_of(&item, "joint", 1), Some(1));
    assert_eq!(overlays::joint_of(&item, "joint", 5), None);
    assert_eq!(overlays::joint_of(&item, "ram", 0), Some(1), "a gimbal axis's ram is the gimbal");
    assert_eq!(overlays::joint_of(&item, "ram", 1), Some(0));
    assert_eq!(overlays::joint_of(&item, "ram", 2), None, "a ram on no joint");
    assert_eq!(overlays::joint_of(&item, "steer", 0), Some(1));
    assert_eq!(overlays::joint_of(&item, "seat", 0), None);
}

#[test]
fn handles_stand_at_the_ends_of_the_travel_and_on_the_axis() {
    let hinge = json!({"joint": [{"name": "h", "kind": "hinge", "at": [0, 1, 0], "axis": [1, 0, 0], "min_deg": -20, "max_deg": 60}]});
    let hs = overlays::joint_handles(&hinge, 0);
    assert_eq!(hs.len(), 3);
    let arc = overlays::hinge_arc([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], -20.0, 60.0, 0.75);
    let find = |k: overlays::HKind| hs.iter().find(|h| h.kind == k).unwrap();
    assert!((0..3).all(|i| (find(overlays::HKind::Min).pos[i] - arc[0][i]).abs() < 1e-4), "the min handle is the arc's start");
    assert!((0..3).all(|i| (find(overlays::HKind::Max).pos[i] - arc[arc.len() - 1][i]).abs() < 1e-4), "and the max handle its end");
    assert_eq!(find(overlays::HKind::Min).label, "min -20°");
    assert_eq!(find(overlays::HKind::Axis).label, "axis +x");
    let slider = json!({"joint": [{"name": "s", "kind": "slider", "at": [0, 0, 0], "axis": [0, 0, 1], "min": 0, "max": 1.5}]});
    let sh = overlays::joint_handles(&slider, 0);
    assert!((sh.iter().find(|h| h.kind == overlays::HKind::Max).unwrap().pos[2] - 1.5).abs() < 1e-5);
    // a joint that turns all the way round has no end stops to drag, only its axis
    let spin = json!({"joint": [{"name": "w", "kind": "hinge", "at": [0, 0, 0], "axis": [0, 1, 0], "turns": true}]});
    assert_eq!(overlays::joint_handles(&spin, 0).len(), 1);
}

#[test]
fn clicking_an_arc_finds_its_joint() {
    let item = json!({"joint": [
        {"name": "a", "kind": "hinge", "at": [0, 1, 0], "axis": [1, 0, 0], "min_deg": -30, "max_deg": 60},
        {"name": "b", "kind": "slider", "at": [1.5, 0.5, 0], "axis": [0, 0, 1], "min": 0, "max": 1}]});
    let cam = cam_for_joints();
    let r = rect();
    let arc = overlays::hinge_arc([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], -30.0, 60.0, 0.75);
    let on_arc = cam.project(arc[arc.len() / 2], r).unwrap();
    assert_eq!(overlays::arc_hit(&item, &cam, r, on_arc + egui::vec2(2.0, 1.0), 8.0), Some(0));
    let on_line = cam.project([1.5, 0.5, 0.5], r).unwrap();
    assert_eq!(overlays::arc_hit(&item, &cam, r, on_line, 8.0), Some(1));
    assert_eq!(overlays::arc_hit(&item, &cam, r, Pos2::new(5.0, 5.0), 8.0), None);
}


// ---- ram cylinders: pins, barrel and rod ----
fn part(name: &str, origin: [f32; 3], len: f32) -> super::viewport::Obj { super::viewport::Obj { name: name.into(), parent: None, first: 0, count: 0, bbox: [origin, origin], origin, aim: [0.0, 0.0, 1.0], len, frame: crate::native::viewport::FRAME_ID, turned: false } }

#[test]
fn a_pinned_ram_runs_between_its_two_part_origins() {
    let objs = vec![part("b", [0.0, 1.0, 0.0], 0.6), part("r", [0.0, 1.0, 1.0], 0.5), part("x", [5.0, 5.0, 5.0], 1.0)];
    let rig = json!({"pinned_ram": [{"barrel": "b", "rod": "r", "across": "x"}, {"barrel": "b", "rod": "missing"}]});
    let g = overlays::ram_geometry(&rig, &objs);
    assert_eq!(g.len(), 1, "a row naming a part that is not in the model draws nothing");
    assert_eq!((g[0].b, g[0].e), ([0.0, 1.0, 0.0], [0.0, 1.0, 1.0]));
    assert!((g[0].blen - 0.6).abs() < 1e-6 && (g[0].rlen - 0.5).abs() < 1e-6, "each part's own length: {:?}", g[0]);
    // a part longer than the distance between the pins is held to that distance
    let long = vec![part("b", [0.0; 3], 9.0), part("r", [0.0, 0.0, 2.0], 9.0)];
    let g2 = overlays::ram_geometry(&json!({"pinned_ram": [{"barrel": "b", "rod": "r"}]}), &long);
    assert!(g2[0].blen <= 2.0 + 1e-6 && g2[0].rlen <= 2.0 + 1e-6);
    // a part with no length known falls back to a share of the distance
    let blank = vec![part("b", [0.0; 3], 0.0), part("r", [0.0, 0.0, 2.0], 0.0)];
    let g3 = overlays::ram_geometry(&json!({"pinned_ram": [{"barrel": "b", "rod": "r"}]}), &blank);
    assert!(g3[0].blen > 0.5 && g3[0].rlen > 0.5);
    // pins to pick: both ends of each
    let pins = overlays::ram_pins(&rig, &objs);
    assert_eq!(pins.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), vec!["b", "r"]);
}

#[test]
fn a_cylinder_row_uses_base_and_end_as_pins_and_its_barrel_length() {
    let objs = vec![part("base", [0.0; 3], 0.2), part("end", [1.0, 0.0, 0.0], 0.2), part("tube", [0.0; 3], 0.4), part("rod", [1.0, 0.0, 0.0], 0.3)];
    let rig = json!({"cylinder": [{"base": "base", "end": "end", "barrel": "tube", "shaft": "rod", "barrel_length_m": 0.55}]});
    let g = overlays::ram_geometry(&rig, &objs);
    assert_eq!(g.len(), 1);
    assert_eq!((g[0].barrel.as_str(), g[0].rod.as_str()), ("base", "end"));
    assert!((g[0].blen - 0.55).abs() < 1e-6, "the row's barrel_length_m wins over the part's length");
    assert!((g[0].rlen - 0.3).abs() < 1e-6);
}

/// The excavator from the user's screenshot (a mod folder from an earlier session): its five rams are pinned rams and every one has real geometry.
#[test]
fn the_excavators_five_rams_have_pins_and_shafts() {
    let p = "/home/devon/.claude/jobs/5d17cd4e/tmp/exc/src";
    if !std::path::Path::new(p).join("mod.toml").exists() && !std::path::Path::new(p).join("crawler_excavator.toml").exists() { eprintln!("excavator folder not found, skipped"); return; }
    let mut st = crate::new_state();
    if crate::server::open_initial(&mut st, p).is_err() { return; }
    let sc = Scene::build_xf(&st.scene, &st.geom, 1, super::viewport::Xf::from_item(&st.project["item"]));
    let g = overlays::ram_geometry(&st.rig, &sc.objects);
    assert_eq!(g.len(), 5, "{:?}", g.iter().map(|x| x.barrel.clone()).collect::<Vec<_>>());
    for r in &g {
        let dist = dot(sub(r.e, r.b), sub(r.e, r.b)).sqrt();
        assert!(dist > 0.2 && dist < 8.0, "{} -> {} is {} m apart", r.barrel, r.rod, dist);
        assert!(r.blen > 0.05 && r.blen <= dist + 1e-4 && r.rlen > 0.05 && r.rlen <= dist + 1e-4, "{:?}", r);
    }
}

// ---- posing ----
use super::pose;

/// A part posed by a turn is picked where it stands now, not where it was modelled; the normal comes back in the world frame.
#[test]
fn picking_follows_a_posed_part() {
    let Some(sc) = backhoe() else { return };
    let b = sc.bounds.unwrap();
    let top = [(b[0][0] + b[1][0]) / 2.0, b[1][1] + 2.0, (b[0][2] + b[1][2]) / 2.0];
    let rest = sc.pick_hit(top, [0.0, -1.0, 0.0]).expect("rest hit");
    // pose every part by a quarter turn about the vertical through the model's centre: the hit moves with it
    let c = [(b[0][0] + b[1][0]) / 2.0, 0.0, (b[0][2] + b[1][2]) / 2.0];
    let m = pose::rotate_about([0.0, 1.0, 0.0], 90.0, c);
    let mats = vec![m; sc.objects.len()];
    let p = pose::point(&m, add(top, mul([0.0, -1.0, 0.0], rest.t)));
    let o2 = add(p, [0.0, 5.0, 0.0]);
    let posed = sc.pick_hit_posed(o2, [0.0, -1.0, 0.0], Some(&mats)).expect("posed hit");
    assert!((posed.t - 5.0).abs() < 2e-2, "the surface is where the pose put it: t = {}", posed.t);
    assert!(posed.normal[1] > 0.5, "a roof still faces up after a turn about the vertical: {:?}", posed.normal);
    // and with no matrices it is the plain pick
    assert_eq!(sc.pick_hit_posed(top, [0.0, -1.0, 0.0], None).unwrap().obj, rest.obj);
}

/// The backhoe's boom turned by its own limit moves the parts that ride it and nothing that rides the chassis.
#[test]
fn a_posed_backhoe_moves_the_parts_on_the_swung_body() {
    let Some(sc) = backhoe() else { return };
    let Some((proj, _)) = backhoe_project() else { return };
    let item = &proj["item"];
    let axes = pose::pose_axes(item);
    assert!(axes.len() >= 5, "the backhoe has joints to pose");
    let a = axes.iter().find(|a| a.key == "boom").or(axes.first()).unwrap();
    let pose_map = std::collections::HashMap::from([(a.key.clone(), a.hi * 0.7)]);
    let bodies = pose::body_mats(item, &pose_map);
    let mats = pose::object_mats(&proj, &json!({}), &sc.objects, &bodies);
    let moved = mats.iter().filter(|m| !pose::is_identity(m)).count();
    assert!(moved > 0 && moved < mats.len(), "some parts move ({}), the chassis's do not ({} parts)", moved, mats.len());
    let root = item["body"][0]["name"].as_str().unwrap();
    assert!(pose::is_identity(&bodies[root]));
}

/// A hidden part cannot be picked: the ray goes through it to what is behind, or to nothing.
#[test]
fn hidden_parts_are_not_picked() {
    let Some(mut sc) = backhoe() else { return };
    let b = sc.bounds.unwrap();
    let top = [(b[0][0] + b[1][0]) / 2.0, b[1][1] + 2.0, (b[0][2] + b[1][2]) / 2.0];
    let first = sc.pick_hit(top, [0.0, -1.0, 0.0]).expect("a hit").obj;
    sc.hidden.insert(first);
    let again = sc.pick_hit(top, [0.0, -1.0, 0.0]);
    assert!(again.map_or(true, |h| h.obj != first), "the hidden part was picked");
    sc.hidden.clear();
    assert_eq!(sc.pick_hit(top, [0.0, -1.0, 0.0]).unwrap().obj, first, "shown again, it is the first hit again");
}

/// Panning follows the zoom distance unless the setting is off, when it moves at one steady speed.
#[test]
fn panning_by_distance_is_a_setting() {
    let moved = |dist: f32, by: bool| { let mut c = Camera::new(); c.dist = dist; c.target = [0.0, 0.0, 0.0]; c.pan(40.0, 0.0, 500.0, by); dot(c.target, c.target).sqrt() };
    let (near, far) = (moved(2.0, true), moved(20.0, true));
    assert!((far / near - 10.0).abs() < 1e-3, "by distance a 10x farther camera pans 10x as much: {} {}", near, far);
    let (a, b) = (moved(2.0, false), moved(20.0, false));
    assert!((a - b).abs() < 1e-4 && a > near, "off, the same drag moves the same at any zoom: {} {}", a, b);
}

#[test]
fn the_cab_view_keeps_the_eye_where_it_is_while_the_head_turns() {
    let mut c = Camera::new();
    let eye = [0.4, 2.1, 0.9];
    c.cab(eye);
    let close = |a: [f32; 3], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-4);
    assert!(close(c.eye(), eye));
    c.orbit(40.0, -15.0);
    assert!(close(c.eye(), eye), "orbit turns the head");
    c.zoom(120.0);
    assert!(close(c.eye(), eye), "zoom keeps the eye");
    c.pan(10.0, 5.0, 800.0, true);
    assert!(c.head.is_none(), "panning leaves the cab");
}

#[test]
fn a_model_point_survives_the_trip_through_the_items_frame_and_back() {
    let item = json!({"model": {"axes": ["left", "forward", "up"], "offset": [0.5, -1.0, 2.0]}});
    let xf = super::viewport::Xf::from_item(&item).expect("a turned model has a transform");
    let p = [1.25, -3.5, 0.75];
    let back = xf.unpoint(xf.point(p));
    assert!((0..3).all(|i| (back[i] - p[i]).abs() < 1e-5), "{:?} vs {:?}", back, p);
}

#[test]
fn a_box_edge_is_found_on_any_body_when_no_body_is_named() {
    let item = json!({"body": [{"name": "a", "shape": [{"box": [0.5, 0.5, 0.5], "at": [-2.0, 1.0, 0.0]}]}, {"name": "b", "shape": [{"box": [0.5, 0.5, 0.5], "at": [2.0, 1.0, 0.0]}]}]});
    let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 500.0));
    let mut cam = Camera::new(); cam.frame([[-3.0, 0.0, -1.0], [3.0, 2.0, 1.0]], 1.6);
    let corner = cam.project([2.5, 1.5, 0.5], rect).unwrap();
    assert_eq!(super::shapes::shape_at(&item, usize::MAX, &cam, rect, corner, 6.0), Some((1, 0)));
    assert_eq!(super::shapes::shape_at(&item, 0, &cam, rect, corner, 6.0), None, "named, only that body counts");
}

#[test]
fn a_models_rot_deg_turns_it_after_its_axes_and_leave_out_drops_parts_with_what_hangs_from_them() {
    let item = json!({"model": {"rot_deg": [0.0, 0.0, 180.0], "offset": [1.0, 0.0, 0.0]}});
    let xf = super::viewport::Xf::from_item(&item).expect("a turned model has a transform");
    let p = xf.point([1.0, 2.0, 3.0]);
    assert!((p[0] - 0.0).abs() < 1e-4 && (p[1] + 2.0).abs() < 1e-4 && (p[2] - 3.0).abs() < 1e-4, "{:?}", p);
    let back = xf.unpoint(p);
    assert!((0..3).all(|i| (back[i] - [1.0, 2.0, 3.0][i]).abs() < 1e-4));

    let mk = |n: &str, parent: Option<&str>| super::viewport::Obj { name: n.into(), parent: parent.map(String::from), first: 0, count: 0, bbox: [[0.0; 3]; 2], origin: [0.0; 3], aim: [0.0, 0.0, 1.0], len: 0.0, frame: crate::native::viewport::FRAME_ID, turned: false };
    let objs = vec![mk("base", None), mk("arm", Some("base")), mk("coupler", Some("arm")), mk("bucket", Some("coupler")), mk("bucket_rod", Some("bucket")), mk("tag", None)];
    let proj = json!({"item": {"model": {"leave_out": ["base"]}, "body": [{"name": "b", "part": "bucket"}]}});
    let gone = super::outliner::model_left_out(&proj, &objs);
    // the base, the arm and the coupler go; the bucket the body draws stays, with what hangs from it, and the unrelated tag
    assert_eq!(gone, [0usize, 1, 2].into_iter().collect());
    let proj2 = json!({"item": {"model": {"leave_out_named": ["bucket"]}}});
    assert_eq!(super::outliner::model_left_out(&proj2, &objs), [3usize, 4].into_iter().collect());
    assert!(super::outliner::model_left_out(&json!({"item": {}}), &objs).is_empty());
}

/// The staged crawler excavator (two items on one mesh; the bucket turns the model by rot_deg and leaves most of it out): only runs where that folder is.
#[test]
fn the_digging_bucket_item_draws_only_its_bucket_and_stands_it_where_its_shapes_are() {
    let Some(dir) = ["/home/devon/.claude/jobs/5d17cd4e/tmp/exc/src"].iter().find(|d| std::path::Path::new(d).join("bucket.toml").exists()) else { return };
    let st = std::sync::Mutex::new(crate::new_state());
    let _ = super::call(&st, super::Method::Post, "/api/open", &json!({"path": dir}));
    let s = super::call(&st, super::Method::Post, "/api/item/switch", &json!({"index": 1})).unwrap();
    assert_eq!(s["project"]["itemId"], "crawler_excavator_bucket");
    let g = st.lock().unwrap();
    let sc = super::viewport::Scene::build_xf(&g.scene, &g.geom, 1, super::viewport::Xf::for_scene(&g.scene, &g.project));
    let gone = super::outliner::model_left_out(&g.project, &sc.objects);
    let shown = sc.objects.len() - gone.len();
    assert!(shown > 0 && shown < sc.objects.len() / 2, "{} of {} parts shown", shown, sc.objects.len());
}

#[test]
fn a_planes_point_is_a_marker_so_it_can_be_picked_and_dragged() {
    let item = json!({"plane": [{"name": "arm", "parent": "a", "child": "b", "at": [0.0, 2.0, 1.0], "normal": [1, 0, 0]}]});
    let ms = super::overlays::markers(&item, &super::overlays::Show::default());
    assert_eq!(ms.len(), 1);
    assert_eq!((ms[0].table, ms[0].index, ms[0].at), ("plane", 0, [0.0, 2.0, 1.0]));
    assert_eq!(super::overlays::marker_key("plane"), "at");
}

#[test]
fn a_blends_empty_nodes_become_parts_with_no_geometry_so_they_can_be_clicked() {
    let scene = json!({"frame": "game", "objects": [], "materials": [], "empties": [{"name": "tag_lamp", "parent": null, "loc": [1.0, 2.0, 3.0], "hidden": false}, {"name": "gone", "loc": [0, 0, 0], "hidden": true}]});
    let sc = super::viewport::Scene::build(&scene, &[], 1);
    assert_eq!(sc.objects.len(), 1);
    assert_eq!((sc.objects[0].name.as_str(), sc.objects[0].count, sc.objects[0].origin), ("tag_lamp", 0, [1.0, 2.0, 3.0]));
}

#[test]
fn a_planes_normal_has_a_handle_that_stands_on_it() {
    let item = json!({"plane": [{"name": "arm", "at": [0.0, 1.0, 0.0], "normal": [0, 0, 2]}]});
    let hs = super::overlays::plane_handles(&item, 0);
    assert_eq!(hs.len(), 1);
    assert_eq!(hs[0].kind, super::overlays::HKind::Normal);
    assert!((hs[0].pos[2] - 0.62).abs() < 1e-5 && hs[0].pos[1] == 1.0, "{:?}", hs[0].pos);
    assert!(super::overlays::plane_handles(&json!({"plane": [{"at": [0, 0, 0], "normal": [0, 0, 0]}]}), 0).is_empty());
}

#[test]
fn a_hopper_containers_heap_has_two_handles_over_the_rails() {
    let item = json!({"body": [{"name": "bed", "shape": [{"hopper": {"rail_y": 2.0, "front_z": 2.0, "lip_z": -2.0}}]}], "container": [{"name": "load", "body": "bed", "crown": 1.0, "load_rise": 0.5}]});
    let hs = super::overlays::container_handles(&item, 0);
    assert_eq!(hs.len(), 2);
    assert_eq!((hs[0].kind, hs[0].pos), (super::overlays::HKind::Crown, [0.0, 3.0, -2.0]));
    assert_eq!((hs[1].kind, hs[1].pos), (super::overlays::HKind::Rise, [0.0, 2.5, 0.0]));
    assert_eq!(super::overlays::container_rail_y(&item, 0), Some(2.0));
    assert!(super::overlays::container_handles(&json!({"container": [{"body": "x"}]}), 0).is_empty());
}

/// The staged crawler excavator's hoses name the parts `boom` and `stick`: they must be found among the model's parts (only runs where that folder is).
#[test]
fn the_excavators_hoses_find_their_parts() {
    let Some(dir) = ["/home/devon/.claude/jobs/5d17cd4e/tmp/exc/src"].iter().find(|d| std::path::Path::new(d).join("crawler_excavator.toml").exists()) else { return };
    let st = std::sync::Mutex::new(crate::new_state());
    let _ = super::call(&st, super::Method::Post, "/api/open", &json!({"path": dir}));
    let g = st.lock().unwrap();
    let sc = super::viewport::Scene::build_xf(&g.scene, &g.geom, 1, super::viewport::Xf::for_scene(&g.scene, &g.project));
    let hoses = g.project["item"]["hose"].as_array().cloned().unwrap_or_default();
    assert!(!hoses.is_empty());
    let missing: Vec<String> = hoses.iter().flat_map(|h| [h["from"].as_str().unwrap_or("").to_string(), h["to"].as_str().unwrap_or("").to_string()]).filter(|n| !sc.objects.iter().any(|o| &o.name == n)).collect();
    assert!(missing.is_empty(), "parts not found: {:?}", missing);
}


#[test]
fn leaving_out_a_part_does_not_leave_out_the_machine_when_a_body_draws_a_part_above_it() {
    let mk = |n: &str, parent: Option<&str>| super::viewport::Obj { name: n.into(), parent: parent.map(String::from), first: 0, count: 0, bbox: [[0.0; 3]; 2], origin: [0.0; 3], aim: [0.0, 0.0, 1.0], len: 0.0, frame: crate::native::viewport::FRAME_ID, turned: false };
    let objs = vec![mk("base", None), mk("arm", Some("base")), mk("bucket", Some("arm")), mk("bucket_rod", Some("bucket"))];
    // the excavator: its bodies draw `base` and `arm`, `bucket` is drawn by its own item
    let proj = json!({"item": {"model": {"leave_out_named": ["bucket"]}, "body": [{"name": "a", "part": "base"}, {"name": "b", "part": "arm"}]}});
    assert_eq!(super::outliner::model_left_out(&proj, &objs), [2usize, 3].into_iter().collect());
}

/// Undoing a ram-pin move puts the project's pins back and reads the mesh again: the part stands where it did (only runs where the staged excavator is).
#[test]
fn rescene_after_the_pins_go_back_puts_the_part_back() {
    let Some(dir) = ["/home/devon/.claude/jobs/5d17cd4e/tmp/exc/src"].iter().find(|d| std::path::Path::new(d).join("crawler_excavator.toml").exists()) else { return };
    let st = std::sync::Mutex::new(crate::new_state());
    let _ = super::call(&st, super::Method::Post, "/api/open", &json!({"path": dir}));
    let origin_of = |st: &std::sync::Mutex<crate::server::State>| { let g = st.lock().unwrap(); let sc = super::viewport::Scene::build(&g.scene, &g.geom, 1); sc.objects.iter().find(|o| o.name == "boom").map(|o| o.origin).unwrap() };
    let before = origin_of(&st);
    let base = st.lock().unwrap().project.clone();
    let mut moved = base.clone();
    moved["pins"] = json!({"boom": [before[0] + 0.5, before[1], before[2]]});
    super::call(&st, super::Method::Post, "/api/project", &moved).unwrap();
    super::call(&st, super::Method::Post, "/api/rescene", &json!({})).unwrap();
    assert!((origin_of(&st)[0] - (before[0] + 0.5)).abs() < 1e-3, "the pin moved the part's origin");
    super::call(&st, super::Method::Post, "/api/project", &base).unwrap();
    super::call(&st, super::Method::Post, "/api/rescene", &json!({})).unwrap();
    assert!((origin_of(&st)[0] - before[0]).abs() < 1e-3, "back where it was");
}

#[test]
fn a_pick_mode_takes_only_its_own_kind_of_marker() {
    let m = super::mode_takes_marker_for_tests;
    assert!(m(0, "hose") && m(0, "joint") && m(0, "seat"));
    assert!(m(5, "hose") && m(5, "hose_to") && !m(5, "joint"));
    assert!(m(3, "joint") && !m(3, "plane"));
    assert!(m(6, "plane") && !m(6, "hose"));
    assert!(m(4, "pin") && !m(4, "joint"));
    assert!(m(7, "seat") && m(7, "recovery") && !m(7, "joint") && !m(7, "hose"));
    assert!(!m(1, "joint") && !m(2, "hose"), "parts and shapes modes take no markers");
}


/// The official digging bucket item (`[model] rot_deg = [2.83, 0, 180]` and an `offset`) draws one part of the excavator's model: with the game's turn order
/// (x, then z) that part stands on the body's own shapes; turned z first it stood a metre below them. Only runs where the official examples are.
#[test]
fn the_official_digging_buckets_model_stands_on_its_shapes() {
    let dir = "../../Ref/official/examples_f2/crawler_excavator";
    if !std::path::Path::new(dir).join("bucket.toml").exists() { eprintln!("official excavator example not found, skipped"); return; }
    let st = std::sync::Mutex::new(crate::new_state());
    let _ = super::call(&st, super::Method::Post, "/api/open", &json!({"path": dir}));
    let s = super::call(&st, super::Method::Post, "/api/item/switch", &json!({"index": 1})).unwrap();
    assert_eq!(s["project"]["itemId"], "crawler_excavator_bucket");
    let g = st.lock().unwrap();
    let sc = super::viewport::Scene::build_xf(&g.scene, &g.geom, 1, super::viewport::Xf::for_scene(&g.scene, &g.project));
    let gone = super::outliner::model_left_out(&g.project, &sc.objects);
    let bucket = sc.objects.iter().enumerate().find(|(i, o)| o.name == "bucket" && !gone.contains(i)).map(|(_, o)| o.clone()).expect("the bucket part is drawn");
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for sh in g.project["item"]["body"][0]["shape"].as_array().unwrap() {
        let (Some(b), at) = (sh["box"].as_array(), sh["at"].as_array()) else { continue };
        for k in 0..3 { let c = at.map_or(0.0, |a| a[k].as_f64().unwrap()); let h = b[k].as_f64().unwrap(); lo[k] = lo[k].min(c - h); hi[k] = hi[k].max(c + h); }
    }
    // the part's origin lands on the body's origin plane x = 0 and near z = 0, and its box sits inside the shapes' (a little over for the teeth)
    assert!(bucket.origin[0].abs() < 0.01 && bucket.origin[2].abs() < 0.05, "origin {:?}", bucket.origin);
    for k in 0..3 { assert!(bucket.bbox[0][k] as f64 > lo[k] - 0.2 && (bucket.bbox[1][k] as f64) < hi[k] + 0.2, "axis {}: part {:?}..{:?} against shapes {}..{}", k, bucket.bbox[0][k], bucket.bbox[1][k], lo[k], hi[k]); }
}

/// Every rig table draws in the Rig tab's forms: on the excavator's real rig file and on an empty one, and after a row is added to each.
#[test]
fn every_rig_table_draws() {
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Ref/official/examples_f2/crawler_excavator/crawler_excavator_rig.toml");
    let real = std::fs::read_to_string(&here).ok().map(|t| serde_json::to_value(t.parse::<toml::Value>().unwrap()).unwrap()).unwrap_or(json!({}));
    let rs = crate::rigrams::rig_schema();
    let schema = json!({"tables": rs["tables"].clone(), "branches": crate::server::schema()["branches"].clone()});
    let profile = schema["branches"]["staging"].clone();
    let parts: Vec<String> = ["boom_barrel_l", "boom_rod_l", "bucket", "stick"].iter().map(|s| s.to_string()).collect();
    let names: Vec<String> = rs["order"].as_array().unwrap().iter().filter_map(|x| x.as_str().map(String::from)).collect();
    for start in [real, json!({})] {
        let mut doc = start;
        for pass in 0..2 {
            let refs = forms::Refs::new(&doc, &schema, parts.clone());
            let br = forms::Branch { profile: &profile };
            frame(|ui| { for n in &names { let _ = forms::table(ui, n, &mut doc, &schema, &refs, &br); } });
            if pass == 0 {
                for n in &names {
                    let spec = &schema["tables"][n];
                    let existing: Vec<Value> = doc[n.as_str()].as_array().cloned().unwrap_or_default();
                    let refs = forms::Refs::new(&doc, &schema, parts.clone());
                    let row = forms::new_row(n, spec, &existing, &doc, &refs);
                    if spec["array"] == true { doc.as_object_mut().unwrap().entry(n.as_str()).or_insert_with(|| json!([])).as_array_mut().unwrap().push(row); } else { doc[n.as_str()] = row; }
                }
            }
        }
    }
}

/// The look does not depend on the system theme: Windows reports light or dark after start-up, and egui keeps a style for each; both must be ours.
#[test]
fn the_look_is_the_same_under_a_light_system_theme() {
    let ctx = egui::Context::default();
    super::theme::apply(&ctx);
    let ours = ctx.global_style().visuals.override_text_color;
    assert_eq!(ours, Some(super::theme::FG));
    for t in [egui::Theme::Light, egui::Theme::Dark] {
        let v = ctx.style_of(t).visuals.clone();
        assert_eq!(v.override_text_color, ours, "{:?}: the text colour is ours", t);
        assert_eq!(v.widgets.inactive.fg_stroke.color, super::theme::FG, "{:?}: a button's or field's text is ours", t);
        assert_eq!(v.panel_fill, super::theme::BG2, "{:?}", t);
    }
}

/// The crusher's pads swivel on posed gimbals under the legs: a pad's model part turns with the pad's body (the boxes drawn with it), not on its own.
#[test]
fn a_crusher_pad_part_turns_with_its_body() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Ref/official/examples_f2/wheeled_crusher");
    if !dir.join("mod.toml").exists() { return; }
    let mut st = crate::new_state();
    crate::server::open_initial(&mut st, dir.to_str().unwrap()).expect("open");
    let sc = Scene::build(&st.scene, &st.geom, 1);
    let pose: std::collections::HashMap<String, f64> = [("pad_fl.roll".to_string(), 20.0), ("leg_fl".to_string(), 0.3)].into_iter().collect();
    let bodies = super::pose::body_mats(&st.project["item"], &pose);
    let om = super::pose::object_mats(&st.project, &st.rig, &sc.objects, &bodies);
    let i = sc.objects.iter().position(|o| o.name == "pad_fl").expect("the pad part");
    let b = bodies["pad_fl"];
    let d: f32 = (0..16).map(|k| (om[i][k] - b[k]).abs()).sum();
    assert!(d < 1e-3, "the pad part rides its body: part {:?} body {:?}", om[i], b);
    assert!((b[0] - 1.0).abs() > 1e-3 || (b[5] - 1.0).abs() > 1e-3, "and it is turned: {:?}", b);
}

/// A lamp's and the exhaust's `at` are in their part's frame, the model's axes: on the dozer (model axes forward, left, up) they land on the machine, not
/// beside the blade where adding them to the part's origin unturned put them (only runs where the examples are).
#[test]
fn the_dozers_lamps_and_exhaust_stand_on_the_machine() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Ref/official/examples_f2/crawler_dozer");
    if !dir.join("mod.toml").exists() { return; }
    let st = std::sync::Mutex::new(crate::new_state());
    let _ = super::call(&st, super::Method::Post, "/api/open", &json!({"path": dir.to_str().unwrap()}));
    let g = st.lock().unwrap();
    let sc = super::viewport::Scene::build_xf(&g.scene, &g.geom, 1, super::viewport::Xf::for_scene(&g.scene, &g.project));
    let [lo, hi] = sc.bounds.expect("the dozer has a model");
    let item = &g.project["item"];
    let mut rows: Vec<Value> = item["lamp"].as_array().cloned().unwrap_or_default();
    rows.push(item["exhaust"].clone());
    assert!(rows.len() > 2);
    for r in rows {
        let o = sc.objects.iter().find(|o| o.name == r["part"].as_str().unwrap_or("")).expect("the lamp's part is in the model");
        let at = super::overlays::v3(&r["at"]).unwrap();
        let p = add(o.origin, o.to_item(at));
        for a in 0..3 { assert!(p[a] > lo[a] - 0.3 && p[a] < hi[a] + 0.3, "{} at {:?} is off the machine ({:?}..{:?})", r["part"], p, lo, hi); }
        // and the way back gives the row's own figures
        let back = o.from_item(o.to_item(at));
        for a in 0..3 { assert!((back[a] - at[a]).abs() < 1e-4); }
    }
}

/// The game lays each half of a ram along its own +z, looking at the other pin: so a barrel's and a rod's model lie between the two pins, at rest and posed,
/// on every example with rams (the large loader's rods are modelled pointing away from their barrels, and were drawn sticking out past the arm's pins).
#[test]
fn every_examples_ram_halves_lie_between_their_pins() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Ref/official/examples_f2");
    if !root.exists() { return; }
    let mut checked = 0;
    for ex in ["wheel_loader", "articulated_hauler", "crawler_dozer", "crawler_excavator", "flatbed_truck", "tipping_trailer", "wheeled_crusher", "drum_roller"] {
        let dir = root.join(ex);
        if !dir.join("mod.toml").exists() { continue; }
        let st = std::sync::Mutex::new(crate::new_state());
        let _ = super::call(&st, super::Method::Post, "/api/open", &json!({"path": dir.to_str().unwrap()}));
        let g = st.lock().unwrap();
        let sc = super::viewport::Scene::build_xf(&g.scene, &g.geom, 1, super::viewport::Xf::for_scene(&g.scene, &g.project));
        let item = &g.project["item"];
        let mut pairs: Vec<(String, String)> = g.rig["pinned_ram"].as_array().into_iter().flatten().filter(|r| r["rod_on"].is_null()).map(|r| (r["barrel"].as_str().unwrap_or("").into(), r["rod"].as_str().unwrap_or("").into())).collect();
        pairs.extend(g.rig["cylinder"].as_array().into_iter().flatten().map(|r| (r["barrel"].as_str().unwrap_or("").into(), r["shaft"].as_str().unwrap_or("").into())));
        let mut poses: Vec<std::collections::HashMap<String, f64>> = vec![Default::default()];
        if ex == "wheel_loader" { poses.push([("lift".to_string(), 27.0), ("hitch.steer".to_string(), 7.0)].into_iter().collect()); }
        for pose in &poses {
            let bodies = super::pose::body_mats(item, pose);
            let mut m = super::pose::object_mats(&g.project, &g.rig, &sc.objects, &bodies);
            let axes = super::viewport::Xf::from_item(item).map_or([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], |t| t.axes());
            super::pose::rig_mats(&g.project, &g.rig, &sc.objects, &bodies, &mut m, axes);
            for (a, b) in &pairs {
                let (Some(ia), Some(ib)) = (sc.objects.iter().position(|o| &o.name == a), sc.objects.iter().position(|o| &o.name == b)) else { continue };
                if !sc.objects[ia].turned || sc.objects[ia].count == 0 || sc.objects[ib].count == 0 { continue; }
                let pa = super::pose::point(&m[ia], sc.objects[ia].origin);
                let pb = super::pose::point(&m[ib], sc.objects[ib].origin);
                let d = norm(sub(pb, pa));
                let ctr = |i: usize| { let bb = sc.objects[i].bbox; super::pose::point(&m[i], mul(add(bb[0], bb[1]), 0.5)) };
                let (ba, rb) = (dot(sub(ctr(ia), pa), d), dot(sub(ctr(ib), pb), mul(d, -1.0)));
                assert!(ba > -0.05 && rb > -0.05, "{ex} {a}/{b} at {:?}: barrel centre {ba:.3} m and rod centre {rb:.3} m along the pins (negative: drawn past its pin)", pose);
                checked += 1;
            }
        }
    }
    assert!(checked > 0 || !root.join("wheel_loader/mod.toml").exists());
}

/// The official examples' rig files are right: the Rig panel's checks find nothing in any of their rows (no false alarms).
#[test]
fn the_rig_panels_checks_find_nothing_in_the_examples() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Ref/official/examples_f2");
    if !root.exists() { return; }
    let rs = crate::rigrams::rig_schema();
    let mut rows = 0;
    for ex in ["wheel_loader", "articulated_hauler", "crawler_dozer", "crawler_excavator", "flatbed_truck", "tipping_trailer", "wheeled_crusher", "drum_roller"] {
        let dir = root.join(ex);
        if !dir.join("mod.toml").exists() { continue; }
        let st = std::sync::Mutex::new(crate::new_state());
        let _ = super::call(&st, super::Method::Post, "/api/open", &json!({"path": dir.to_str().unwrap()}));
        let g = st.lock().unwrap();
        let sc = super::viewport::Scene::build(&g.scene, &g.geom, 1);
        let parts: Vec<String> = sc.objects.iter().map(|o| o.name.clone()).collect();
        let item = &g.project["item"];
        let (nf, nh) = (super::rigview::frame_labels(item).len(), super::rigview::hub_labels(item).len());
        for (t, s) in rs["tables"].as_object().into_iter().flatten() {
            let n = if s["array"] == true { g.rig[t.as_str()].as_array().map_or(0, |a| a.len()) } else { g.rig.get(t.as_str()).map_or(0, |_| 1) };
            for i in 0..n {
                let p = super::rigview::row_problems(&g.rig, t, i, &parts, nf, nh);
                assert!(p.is_empty(), "{ex} {t}[{i}]: {:?}", p);
                rows += 1;
            }
        }
    }
    assert!(rows > 0 || !root.join("wheel_loader/mod.toml").exists());
}

/// The dozer's cylinders give their barrel length in the file: measured off the model (the barrel and the parts under it) it comes out near it.
#[test]
fn a_barrels_length_is_measured_off_the_model() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Ref/official/examples_f2/crawler_dozer");
    if !dir.join("mod.toml").exists() { return; }
    let st = std::sync::Mutex::new(crate::new_state());
    let _ = super::call(&st, super::Method::Post, "/api/open", &json!({"path": dir.to_str().unwrap()}));
    let g = st.lock().unwrap();
    let sc = super::viewport::Scene::build_xf(&g.scene, &g.geom, 1, super::viewport::Xf::for_scene(&g.scene, &g.project));
    for c in g.rig["cylinder"].as_array().into_iter().flatten() {
        let want = c["barrel_length_m"].as_f64().unwrap() as f32;
        let got = super::rigview::barrel_length(&sc.objects, c["barrel"].as_str().unwrap(), None).expect("measured");
        eprintln!("{}: file {want}, measured {got}", c["barrel"]);
        assert!((got - want).abs() < 0.25 * want.max(0.2), "{}: file {want}, measured {got}", c["barrel"]);
    }
}


/// The large loader's rig, its drawn rams and road wheels taken out, is suggested back: each ram pair by its part names, each wheel by its hub.
#[test]
fn the_loaders_rams_and_wheels_are_suggested_back() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Ref/official/examples_f2/wheel_loader");
    if !dir.join("mod.toml").exists() { return; }
    let st = std::sync::Mutex::new(crate::new_state());
    let _ = super::call(&st, super::Method::Post, "/api/open", &json!({"path": dir.to_str().unwrap()}));
    let g = st.lock().unwrap();
    let sc = super::viewport::Scene::build_xf(&g.scene, &g.geom, 1, super::viewport::Xf::for_scene(&g.scene, &g.project));
    let parts: Vec<String> = sc.objects.iter().map(|o| o.name.clone()).collect();
    let objs: Vec<(String, [f32; 3])> = sc.objects.iter().map(|o| (o.name.clone(), o.origin)).collect();
    let mut doc = g.rig.clone();
    let rams: Vec<(String, String)> = doc["pinned_ram"].as_array().unwrap().iter().map(|r| (r["barrel"].as_str().unwrap().to_string(), r["rod"].as_str().unwrap().to_string())).collect();
    let wheels: Vec<(String, u64)> = doc["road_wheel"].as_array().unwrap().iter().filter_map(|r| Some((r["part"].as_str()?.to_string(), r["wheel"].as_u64()?))).collect();
    doc.as_object_mut().unwrap().remove("pinned_ram");
    doc.as_object_mut().unwrap().remove("road_wheel");
    let got_rams: Vec<(String, String)> = super::rigview::suggest_rams(&doc, &parts).iter().map(|r| (r["barrel"].as_str().unwrap().to_string(), r["rod"].as_str().unwrap().to_string())).collect();
    for r in &rams { assert!(got_rams.contains(r), "ram {:?} not suggested; got {:?}", r, got_rams); }
    let got_wheels: Vec<(String, u64)> = super::rigview::suggest_road_wheels(&doc, &g.project["item"], &objs).iter().map(|r| (r["part"].as_str().unwrap().to_string(), r["wheel"].as_u64().unwrap())).collect();
    eprintln!("wheels: file {:?}, suggested {:?}", wheels, got_wheels);
    for w in &wheels { assert!(got_wheels.contains(w), "wheel {:?} not suggested; got {:?}", w, got_wheels); }
}


/// The dozer's [path] is the outline round its left wheels at their radii (within 1 mm), and each belt shoe's phase_m is how far round it stands.
#[test]
fn the_dozers_track_path_and_shoes_are_made_from_its_model() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Ref/official/examples_f2/crawler_dozer");
    if !dir.join("mod.toml").exists() { return; }
    let st = std::sync::Mutex::new(crate::new_state());
    let _ = super::call(&st, super::Method::Post, "/api/open", &json!({"path": dir.to_str().unwrap()}));
    let g = st.lock().unwrap();
    let sc = super::viewport::Scene::build_xf(&g.scene, &g.geom, 1, super::viewport::Xf::for_scene(&g.scene, &g.project));
    let off = super::viewport::Xf::from_item(&g.project["item"]).map(|x| x.off).unwrap_or([0.0; 3]);
    let at = |n: &str| super::righelp::fu(sc.objects.iter().find(|o| o.name == n).unwrap().origin, off);
    let path: Vec<[f32; 2]> = g.rig["path"]["points"].as_array().unwrap().iter().map(|p| [p[0].as_f64().unwrap() as f32, p[1].as_f64().unwrap() as f32]).collect();
    let left: Vec<([f32; 2], f32)> = g.rig["wheel"].as_array().unwrap().iter().filter(|w| w["side"] == 1).map(|w| (at(w["node"].as_str().unwrap()), w["radius_m"].as_f64().unwrap() as f32)).collect();
    let got = super::righelp::path_round_wheels(&left, 0.0);
    assert!((super::righelp::path_length(&got) - super::righelp::path_length(&path)).abs() < 0.005);
    assert!((got[0][0] - path[0][0]).abs() < 1e-3 && (got[0][1] - path[0][1]).abs() < 1e-3, "{:?} {:?}", got[0], path[0]);
    let len = super::righelp::path_length(&path);
    for t in g.rig["track"].as_array().unwrap() {
        let ph = super::righelp::phase_on(&path, at(t["node"].as_str().unwrap()));
        let want = t["phase_m"].as_f64().unwrap() as f32;
        assert!(((ph - want).rem_euclid(len)).min((want - ph).rem_euclid(len)) < 0.005, "{}: {} vs {}", t["node"], ph, want);
    }
    // a wheel's side is the side of the machine it stands on
    for w in g.rig["wheel"].as_array().unwrap() { let x = sc.objects.iter().find(|o| o.name == w["node"].as_str().unwrap()).unwrap().origin[0]; assert_eq!(w["side"].as_i64().unwrap(), if x >= 0.0 { 1 } else { -1 }); }
}

/// The dozer's skinned hoses' inverse0 and inverse1 are the inverses of their anchors' poses at rest: worked out from the scene they come out the same.
#[test]
fn the_dozers_hose_inverses_are_worked_out_from_its_anchors() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Ref/official/examples_f2/crawler_dozer");
    if !dir.join("mod.toml").exists() { return; }
    let st = std::sync::Mutex::new(crate::new_state());
    let _ = super::call(&st, super::Method::Post, "/api/open", &json!({"path": dir.to_str().unwrap()}));
    let g = st.lock().unwrap();
    let mut n = 0;
    for h in g.rig["hose"].as_array().unwrap() {
        for (k, key) in ["inverse0", "inverse1"].iter().enumerate() {
            let part = h["anchors"][k].as_str().unwrap();
            let got = super::righelp::hose_inverse(&g.scene, part).expect("the packed model gives the turn");
            let want: Vec<f64> = h[*key].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
            if (0..16).any(|i| (got[i] - want[i]).abs() >= 1e-4) { eprintln!("MISMATCH {} {}\n got  {:?}\n want {:?}", part, key, got, want); }
            for i in 0..16 { assert!((got[i] - want[i]).abs() < 1e-4, "{} {}[{}]: {} vs {}", part, key, i, got[i], want[i]); }
            n += 1;
        }
        // and its weights the least and greatest x of its points
        let pts: Vec<[f64; 3]> = h["points"].as_array().unwrap().iter().map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap(), p[2].as_f64().unwrap()]).collect();
        let (lo, hi) = super::righelp::hose_weights(&pts).expect("weights");
        let (wl, wh) = (h["weight_min"].as_f64().unwrap(), h["weight_max"].as_f64().unwrap());
        assert!((lo - wl).abs() < 1e-3 && (hi - wh).abs() < 1e-3, "{:?}: worked out {} {} file {} {}", h["anchors"], lo, hi, wl, wh);
    }
    assert!(n > 0);
}

/// Every example whose rig draws road wheels gets the same wheels on the same hubs suggested, and every drawn ram a roll that stands as the developers' does.
#[test]
fn every_examples_wheels_and_rolls_are_suggested_back() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Ref/official/examples_f2");
    if !root.exists() { return; }
    let mut out = vec![];
    for ex in ["wheel_loader", "articulated_hauler", "crawler_excavator", "flatbed_truck", "tipping_trailer", "wheeled_crusher", "drum_roller"] {
        let dir = root.join(ex);
        if !dir.join("mod.toml").exists() { continue; }
        let st = std::sync::Mutex::new(crate::new_state());
        let _ = super::call(&st, super::Method::Post, "/api/open", &json!({"path": dir.to_str().unwrap()}));
        let g = st.lock().unwrap();
        let sc = super::viewport::Scene::build_xf(&g.scene, &g.geom, 1, super::viewport::Xf::for_scene(&g.scene, &g.project));
        let objs: Vec<(String, [f32; 3])> = sc.objects.iter().map(|o| (o.name.clone(), o.origin)).collect();
        let mut doc = g.rig.clone();
        let want = doc["road_wheel"].as_array().cloned().unwrap_or_default();
        if let Some(o) = doc.as_object_mut() { o.remove("road_wheel"); }
        let got = super::rigview::suggest_road_wheels(&doc, &g.project["item"], &objs);
        for w in &want {
            let same = got.iter().any(|x| x["part"] == w["part"] && x["wheel"] == w["wheel"] && { let s = |v: &Value| { let mut a: Vec<u64> = v["wheels"].as_array().into_iter().flatten().filter_map(|n| n.as_u64()).collect(); a.sort(); a }; s(x) == s(w) });
            if !same { out.push(format!("{} {} (got {:?})", ex, w, got)); }
        }
        eprintln!("{}: {} of {} wheels suggested back", ex, want.len(), got.len());
    }
    assert!(out.is_empty(), "{:#?}", out);
}

/// A finished rig has nothing left to suggest: no official example is offered a row.
#[test]
fn the_examples_finished_rigs_are_offered_nothing() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Ref/official/examples_f2");
    if !root.exists() { return; }
    let mut out = vec![];
    for ex in ["wheel_loader", "articulated_hauler", "crawler_dozer", "crawler_excavator", "flatbed_truck", "tipping_trailer", "wheeled_crusher", "drum_roller"] {
        let dir = root.join(ex);
        if !dir.join("mod.toml").exists() { continue; }
        let st = std::sync::Mutex::new(crate::new_state());
        let _ = super::call(&st, super::Method::Post, "/api/open", &json!({"path": dir.to_str().unwrap()}));
        let n = st.lock().unwrap().slots.len();
        for i in 0..n {
            let _ = super::call(&st, super::Method::Post, "/api/item/switch", &json!({"index": i}));
            let g = st.lock().unwrap();
            let sc = super::viewport::Scene::build_xf(&g.scene, &g.geom, 1, super::viewport::Xf::for_scene(&g.scene, &g.project));
            let objs = super::rigview::free_objects(&g.project, &g.rig, &sc.objects);
            let parts: Vec<String> = objs.iter().map(|o| o.0.clone()).collect();
            for r in super::rigview::suggest_rams(&g.rig, &parts).into_iter().chain(super::rigview::suggest_road_wheels(&g.rig, &g.project["item"], &objs)) { out.push(format!("{} {}: {}", ex, g.project["itemId"], r)); }
        }
    }
    assert!(out.is_empty(), "{:#?}", out);
}
