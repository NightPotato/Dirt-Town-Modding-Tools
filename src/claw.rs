//! A claw as the game reads it off a tool's rows (`[catch]`): each jaw's pin, tip and belly, and whether the two jaws' hinges and closing agree with the README.
//! Pure geometry over the item's JSON, used by the checker and by the view that draws the catch.
use serde_json::Value;

pub type V3 = [f32; 3];
fn v3(x: &Value) -> Option<V3> { let a = x.as_array()?; if a.len() != 3 { return None; } Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32, a[2].as_f64()? as f32]) }
fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn add(a: V3, b: V3) -> V3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn mul(a: V3, k: f32) -> V3 { [a[0] * k, a[1] * k, a[2] * k] }
fn dot(a: V3, b: V3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn norm(a: V3) -> V3 { let l = dot(a, a).sqrt(); if l < 1e-9 { a } else { mul(a, 1.0 / l) } }

/// A `rot_deg` turn in degrees, as the game applies it: about x, then about y, then about z, each about the item's fixed axes: v' = Rz Ry Rx v. (The official
/// README says "a turn about x, then y, then z", and the digging bucket's `[2.8313038, 0, 180]` and the wheel loader's `[-90, 7.07, 0]` lip boxes only make
/// sense in this order; the editor used to turn z first, which put the digging bucket's model a metre below its shapes.)
pub fn rot_xyz(v: V3, deg: V3) -> V3 {
    let r = |d: f32| d.to_radians();
    let (sx, cx) = r(deg[0]).sin_cos();
    let v = [v[0], v[1] * cx - v[2] * sx, v[1] * sx + v[2] * cx];
    let (sy, cy) = r(deg[1]).sin_cos();
    let v = [v[0] * cy + v[2] * sy, v[1], -v[0] * sy + v[2] * cy];
    let (sz, cz) = r(deg[2]).sin_cos();
    [v[0] * cz - v[1] * sz, v[0] * sz + v[1] * cz, v[2]]
}

/// Turn `v` about the unit `axis` by `deg` (right-handed, Rodrigues).
pub fn rot_about(v: V3, axis: V3, deg: f32) -> V3 {
    let k = norm(axis);
    let (s, c) = deg.to_radians().sin_cos();
    add(add(mul(v, c), mul(cross(k, v), s)), mul(k, dot(k, v) * (1.0 - c)))
}

/// One jaw of a claw as the game reads it off the rows: its pin (its hinge's `at`), its tip (the corner of its boxes farthest from the pin) and its belly (the
/// box centre farthest off the line from the pin to the tip). All in the jaw body's own frame (a body's boxes are written in the model's).
#[derive(Clone, Debug, PartialEq)]
pub struct ClawJaw { pub body: String, pub pin: V3, pub tip: V3, pub belly: V3 }

/// The two jaws of `[catch]`, or none when a jaw has no hinge or no box.
pub fn claw_jaws(item: &Value) -> Option<[ClawJaw; 2]> {
    let names: Vec<&str> = item["catch"]["jaws"].as_array()?.iter().filter_map(|x| x.as_str()).collect();
    if names.len() != 2 { return None; }
    let jaw = |name: &str| -> Option<ClawJaw> {
        let pin = item["joint"].as_array()?.iter().find(|j| j["child"] == name).and_then(|j| v3(&j["at"]))?;
        let body = item["body"].as_array()?.iter().find(|b| b["name"] == name)?;
        let mut corners: Vec<V3> = vec![];
        let mut centres: Vec<V3> = vec![];
        for sh in body["shape"].as_array()? {
            let (Some(h), at) = (v3(&sh["box"]), v3(&sh["at"]).unwrap_or([0.0; 3])) else { continue };
            let rot = v3(&sh["rot_deg"]).unwrap_or([0.0; 3]);
            centres.push(at);
            for sx in [-1.0f32, 1.0] { for sy in [-1.0f32, 1.0] { for sz in [-1.0f32, 1.0] {
                let c = rot_xyz([h[0] * sx, h[1] * sy, h[2] * sz], rot);
                corners.push([at[0] + c[0], at[1] + c[1], at[2] + c[2]]);
            } } }
        }
        let far = |a: V3, b: V3| -> f32 { let d = sub(a, b); dot(d, d) };
        let tip = corners.iter().copied().max_by(|a, b| far(*a, pin).partial_cmp(&far(*b, pin)).unwrap())?;
        let line = norm(sub(tip, pin));
        let off = |c: V3| -> f32 { let d = sub(c, pin); let along = dot(d, line); far(d, mul(line, along)) };
        let belly = centres.iter().copied().max_by(|a, b| off(*a).partial_cmp(&off(*b)).unwrap())?;
        Some(ClawJaw { body: name.to_string(), pin, tip, belly })
    };
    Some([jaw(names[0])?, jaw(names[1])?])
}

/// What the README says of a claw that the rows could contradict: "the two hinges about one line, jaw b's axis jaw a's turned round, and each jaw closing toward
/// the other as its angle rises toward `max_deg`". The README does not say the game refuses either, so these are only warnings. Empty when all is as described
/// (or when the geometry cannot be read: a jaw with no hinge or no box is the checker's own finding).
pub fn catch_warnings(item: &Value) -> Vec<String> {
    let mut out = vec![];
    let Some(jaws) = claw_jaws(item) else { return out };
    let axis_of = |body: &str| item["joint"].as_array().and_then(|a| a.iter().find(|j| j["child"] == body && j["kind"] == "hinge")).and_then(|j| v3(&j["axis"])).map(norm);
    let (Some(a0), Some(a1)) = (axis_of(&jaws[0].body), axis_of(&jaws[1].body)) else { return out };
    if dot(a0, a1) > -0.99 {
        out.push(format!("the jaws' hinges are about {:?} and {:?}: the README has jaw b's axis jaw a's turned round, so each jaw closes toward the other as its angle rises", a0, a1));
    }
    // each jaw's tip, turned a few degrees up the hinge's positive way, should come nearer the other jaw's tip
    for (i, (j, ax)) in [(&jaws[0], a0), (&jaws[1], a1)].into_iter().enumerate() {
        let other = &jaws[1 - i];
        let moved = add(j.pin, rot_about(sub(j.tip, j.pin), ax, 5.0));
        let (before, after) = (sub(j.tip, other.tip), sub(moved, other.tip));
        if dot(after, after) >= dot(before, before) {
            out.push(format!("jaw '{}' opens as its angle rises: the README has each jaw close toward the other as its angle rises toward max_deg", j.body));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn claw(axis_b: Value) -> Value {
        // two jaws hinged at x = +-0.5 about y, tips 1 m ahead (z = -1), opening outward at rest: closing turns each tip toward the middle
        json!({"body": [{"name": "rotor"},
                        {"name": "jaw_a", "shape": [{"box": [0.05, 0.05, 0.5], "at": [0.5, 0.0, -0.5]}]},
                        {"name": "jaw_b", "shape": [{"box": [0.05, 0.05, 0.5], "at": [-0.5, 0.0, -0.5]}]}],
               "joint": [{"name": "ja", "kind": "hinge", "parent": "rotor", "child": "jaw_a", "at": [0.5, 0.0, 0.0], "axis": [0, 1, 0]},
                         {"name": "jb", "kind": "hinge", "parent": "rotor", "child": "jaw_b", "at": [-0.5, 0.0, 0.0], "axis": axis_b}],
               "catch": {"on": "rotor", "jaws": ["jaw_a", "jaw_b"]}})
    }

    #[test]
    fn a_claw_whose_jaws_close_toward_each_other_has_nothing_to_warn_of() {
        // jaw a hinges at x = +0.5 about +y: its tip (0.5, 0, -1) turned a few degrees up that way moves toward -x, the middle; jaw b, hinged at x = -0.5 about -y,
        // moves toward +x: both close
        assert_eq!(catch_warnings(&claw(json!([0, -1, 0]))), Vec::<String>::new());
    }

    #[test]
    fn hinges_about_the_same_direction_are_warned_of() {
        let w = catch_warnings(&claw(json!([0, 1, 0])));
        assert!(w.iter().any(|m| m.contains("hinges are about")), "{:?}", w);
    }

    #[test]
    fn a_jaw_that_swings_the_wrong_way_is_named() {
        // both axes turned round: each jaw's tip now moves away from the other, and each jaw is named
        let mut flipped = claw(json!([0, 1, 0]));
        flipped["joint"][0]["axis"] = json!([0, -1, 0]);
        let w = catch_warnings(&flipped);
        assert_eq!(w.len(), 2, "{:?}", w);
        assert!(w[0].contains("'jaw_a' opens") && w[1].contains("'jaw_b' opens"), "{:?}", w);
    }

    #[test]
    fn the_official_rock_claw_has_no_warning() {
        let p = std::path::Path::new("../../Ref/official/examples_f2/crawler_excavator/rock_claw.toml");
        let Ok(t) = std::fs::read_to_string(p) else { return };
        let item = serde_json::to_value(t.parse::<toml::Value>().unwrap()).unwrap();
        assert_eq!(catch_warnings(&item), Vec::<String>::new());
    }

    #[test]
    fn no_hinge_no_geometry_no_warning() {
        let mut c = claw(json!([0, -1, 0])); c["joint"] = json!([]);
        assert!(catch_warnings(&c).is_empty());
    }
}
