//! `[drawbar]` to `[tow_eye]`: the staging update replaced the drawbar table of the drop before it. An item written with a drawbar is rewritten as the developers'
//! own tipping trailer was: the eye, its reach and its turns stay in `[tow_eye]`; the drawbar becomes a box of the frame's shape; the jack becomes a foot body on a
//! posed slider, a hand ram, an axis control on a panel at the crank and a step script that winds it up once coupled; `outlets` becomes the ram's
//! `pump = "outlets"`; `brake_torque` moves to `[wheels]`.
use serde_json::{json, Value};

const SCRIPT_FILE: &str = "tow_jack.luau";

fn script(ram: &str, control: &str) -> String {
    format!("--!strict\n-- The jack's step script, written when the item's [drawbar] was converted to a [tow_eye]: from the tick it is coupled the jack winds itself all the way up,\n-- as the game's trailer winds its leg once hitched. A hand at the crank takes the leg over and ends the winding until the next coupling.\n\nlocal jack = machine.ram(\"{ram}\")\nlocal was = false\nlocal winding = false\n\nfunction step(dt: number)\n\tlocal coupled = machine.coupled()\n\tif coupled ~= was then\n\t\twinding = coupled\n\tend\n\twas = coupled\n\tif machine.lever(\"{control}\") ~= 0 then\n\t\twinding = false\n\tend\n\tif winding then\n\t\tjack:ask(-1)\n\tend\nend\n")
}

/// A name no body, joint, unit row or panel of the item has: `base`, else `base_a`, `base_b` ... (a tail of `_` and digits is refused by the game).
fn free(item: &Value, base: &str) -> String {
    let taken = |n: &str| ["body", "joint", "ram", "control", "panel", "pump", "engine", "container", "hitch", "seat"].iter().any(|t| item[*t].as_array().map_or(false, |a| a.iter().any(|r| r["name"] == n)));
    if !taken(base) { return base.to_string(); }
    for c in 'a'..='z' { let n = format!("{}_{}", base, c); if !taken(&n) { return n; } }
    format!("{}_zz", base)
}

/// Convert the item in place. `scripts` is the project's `scriptsText` map (file name to text), to which the jack's step script is added when the item has no
/// step script of its own. Returns the report for the conversion window, or None when the item has no `[drawbar]`.
pub fn drawbar_to_tow_eye(item: &mut Value, scripts: &mut Value) -> Option<Value> {
    let db = item.get("drawbar").cloned().filter(|d| d.is_object())?;
    let mut entries: Vec<Value> = vec![];
    let mut note = |status: &str, from: &str, to: &str, text: &str| entries.push(json!({"status": status, "from": from, "to": to, "note": text, "count": 1}));
    let frame = item["body"][0]["name"].as_str().unwrap_or("frame").to_string();
    let num = |k: &str| db[k].as_f64();
    // the eye
    let mut te = json!({"like": "trailer"});
    for k in ["eye", "reach", "reach_y", "draw_rate", "yaw_max_deg", "pitch_max_deg", "roll_max_deg"] { if let Some(v) = db.get(k) { te[k] = v.clone(); } }
    note("converted", "[drawbar] eye, reach, reach_y, draw_rate, the turn limits", "[tow_eye]", "kept; `like` is \"trailer\", the game's tipping trailer");
    // the drawbar's box joins the frame's shape
    if let (Some(half), Some(at)) = (db.get("drawbar_half"), db.get("drawbar_at")) {
        if let Some(sh) = item["body"][0]["shape"].as_array_mut() { sh.push(json!({"box": half, "at": at})); }
        note("converted", "[drawbar] drawbar_half, drawbar_at", &format!("a box of body '{}'s shape", frame), "the drawbar is a box of the frame");
    }
    // the jack: a foot body on a posed slider, a hand ram, a control on a panel, a step script
    let (jack_body, leg, ram, ctl, panel) = (free(item, "jack"), free(item, "leg"), free(item, "jack_ram"), free(item, "jack"), free(item, "crank"));
    if let (Some(half), Some(at), Some(travel), Some(rate)) = (db.get("jack_half"), db.get("jack_at"), num("leg_travel"), num("leg_rate")) {
        let mut body = json!({"name": jack_body, "origin": at, "shape": [{"box": half, "at": at}]});
        if let Some(p) = db["leg_part"].as_str() { body["part"] = json!(p); }
        item["body"].as_array_mut()?.push(body);
        item["joint"].as_array_mut().map(|j| j.push(json!({"name": leg, "kind": "slider", "posed": true, "parent": frame, "child": jack_body, "at": at, "axis": [0.0, -1.0, 0.0], "min": 0, "max": travel})));
        if !item["joint"].is_array() { item["joint"] = json!([{"name": leg, "kind": "slider", "posed": true, "parent": frame, "child": jack_body, "at": at, "axis": [0.0, -1.0, 0.0], "min": 0, "max": travel}]); }
        let ax = at.as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).collect::<Vec<_>>()).unwrap_or_default();
        let (ax_x, ax_z) = (ax.first().copied().unwrap_or(0.0), ax.get(2).copied().unwrap_or(0.0));
        let mut pushed = |t: &str, row: Value| { if !item[t].is_array() { item[t] = json!([]); } item[t].as_array_mut().unwrap().push(row); };
        pushed("control", json!({"name": ctl, "label": "Support leg", "kind": "axis", "ends": ["raise", "lower"]}));
        pushed("panel", json!({"name": panel, "body": frame, "at": [ax_x, 0.8, ax_z], "reach": 2.0, "controls": [ctl]}));
        pushed("ram", json!({"name": ram, "joint": leg, "pump": "hand", "ask": format!("{}.value", ctl), "rate": rate}));
        item["tow_eye"] = te.clone();
        item["tow_eye"]["jack"] = json!(leg);
        note("converted", "[drawbar] jack_half, jack_at, leg_travel, leg_rate, leg_part", &format!("body '{}' on posed slider '{}', ram '{}', control '{}' on panel '{}'", jack_body, leg, ram, ctl, panel), "the jack is rows now: a foot body (a posed part), a slider the foot winds down on, a hand ram, an axis control and a panel at the crank (0.8 m up, 2 m reach, as the game's)");
        let has_step = item["scripts"]["step"].is_string();
        if has_step { note("dropped", "the jack winding itself up once coupled", "", &format!("the item already has a step script, which was left as it is: add the jack's winding to it (read machine.coupled(), and ask ram '{}' by -1 until a hand works control '{}')", ram, ctl)); }
        else {
            if !item["scripts"].is_object() { item["scripts"] = json!({}); }
            item["scripts"]["step"] = json!(SCRIPT_FILE);
            if !scripts.is_object() { *scripts = json!({}); }
            scripts[SCRIPT_FILE] = json!(script(&ram, &ctl));
            note("converted", "the jack winding itself up once coupled", &format!("step script {}", SCRIPT_FILE), "a short step script was written: it winds the jack up from the moment the trailer is coupled until a hand takes the crank");
        }
    } else {
        item["tow_eye"] = te;
        note("approximated", "[drawbar] jack_half, jack_at, leg_travel, leg_rate", "", "the jack's keys were not all there, so no jack rows were made: the trailer has no jack");
    }
    // the tipping ram, now an outlets ram
    if let Some(on) = db["outlets"].as_str() {
        match item["ram"].as_array_mut().and_then(|a| a.iter_mut().find(|r| r["name"] == on)) {
            Some(r) => { r["pump"] = json!("outlets"); if let Some(o) = r.as_object_mut() { o.remove("ask"); } note("converted", "[drawbar] outlets", &format!("ram '{}' pump = \"outlets\"", on), "the rear outlets work the ram while the trailer is coupled"); }
            None => note("dropped", "[drawbar] outlets", "", &format!("it named '{}', which is no [[ram]]", on)),
        }
    }
    if let Some(b) = db.get("brake_torque") {
        if !item["wheels"].is_object() { item["wheels"] = json!({}); }
        item["wheels"]["brake_torque"] = b.clone();
        note("converted", "[drawbar] brake_torque", "[wheels] brake_torque", "the tyres' brake");
    }
    item.as_object_mut()?.remove("drawbar");
    let mut counts = serde_json::Map::new();
    for e in &entries { let c = counts.entry(e["status"].as_str().unwrap_or("").to_string()).or_insert(json!(0)); *c = json!(c.as_u64().unwrap_or(0) + 1); }
    Some(json!({"kind": "drawbar", "from": "[drawbar]", "to": "[tow_eye]", "counts": counts, "entries": entries}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn old_item() -> Option<Value> {
        let p = std::path::Path::new("../../Ref/official/drawbar_drop/tipping_trailer.toml");
        let t = std::fs::read_to_string(p).ok()?;
        serde_json::to_value(t.parse::<toml::Value>().ok()?).ok()
    }

    #[test]
    fn the_old_tipping_trailer_becomes_a_tow_eye_item_with_a_jack_made_of_rows() {
        let Some(mut item) = old_item() else { return };
        let mut scripts = json!({});
        let rep = drawbar_to_tow_eye(&mut item, &mut scripts).expect("it had a drawbar");
        assert!(item.get("drawbar").is_none());
        assert_eq!(item["tow_eye"]["jack"], "leg");
        assert_eq!(item["tow_eye"]["like"], "trailer");
        assert_eq!(item["tow_eye"]["eye"], json!([0.0, 0.55, 4.05]));
        assert_eq!(item["wheels"]["brake_torque"], 3000);
        // the foot: a body of no mass on a posed slider that winds down 0.85 m
        let leg = item["joint"].as_array().unwrap().iter().find(|j| j["name"] == "leg").expect("the slider");
        assert_eq!((leg["kind"].as_str(), leg["posed"].as_bool(), leg["max"].as_f64()), (Some("slider"), Some(true), Some(0.85)));
        assert_eq!(item["body"].as_array().unwrap().last().unwrap()["part"], "jack_leg");
        // the hand ram, the control on its panel, the outlets ram and the script
        let jr = item["ram"].as_array().unwrap().iter().find(|r| r["name"] == "jack_ram").unwrap();
        assert_eq!((jr["pump"].as_str(), jr["rate"].as_f64()), (Some("hand"), Some(0.10)));
        assert_eq!(item["panel"][0]["controls"], json!(["jack"]));
        assert_eq!(item["ram"].as_array().unwrap().iter().find(|r| r["name"] == "tip_ram").unwrap()["pump"], "outlets");
        assert_eq!(item["scripts"]["step"], "tow_jack.luau");
        assert!(scripts["tow_jack.luau"].as_str().unwrap().contains("machine.ram(\"jack_ram\")"));
        // the drawbar's box joined the frame's shape
        assert!(item["body"][0]["shape"].as_array().unwrap().iter().any(|s| s["box"] == json!([0.08, 0.06, 0.85])));
        assert!(rep["counts"]["converted"].as_u64().unwrap() >= 4 && rep["counts"].get("dropped").is_none(), "{}", rep);
    }

    #[test]
    fn the_converted_trailer_passes_the_checker_on_staging() {
        let Some(mut item) = old_item() else { return };
        let mut scripts = json!({});
        drawbar_to_tow_eye(&mut item, &mut scripts).unwrap();
        let dir = std::path::Path::new("../../Ref/official/examples_f2/tipping_trailer");
        if !dir.is_dir() { return; }
        let mt: toml::Value = std::fs::read_to_string(dir.join("mod.toml")).unwrap().parse().unwrap(); let mt = serde_json::to_value(&mt).unwrap();
        let schema: Value = serde_json::from_str(include_str!("../schema.json")).unwrap();
        let mut files = std::collections::HashMap::new();
        // the script is only a name to the checker: give it the text where it can be found
        let tmp = std::env::temp_dir().join(format!("dt-tow-{}", std::process::id())); std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("tow_jack.luau"), scripts["tow_jack.luau"].as_str().unwrap()).unwrap();
        files.insert("tow_jack.luau".to_string(), tmp.join("tow_jack.luau"));
        for f in ["tipping_trailer.mesh", "tipping_trailer.coarse", "tipping_trailer.walk.toml", "tipping_trailer_rig.toml"] { files.insert(f.to_string(), dir.join(f)); }
        let ctx = crate::check::Ctx { schema: &schema, parts: vec![], areas: None, mod_dir: Some(dir), files: &files, branch: "staging", rig: None };
        let errs: Vec<String> = crate::check::check(&item, &mt, "tipping_trailer", &ctx).iter().filter(|x| x["level"] == "error").map(|x| x["msg"].as_str().unwrap().to_string()).collect();
        let _ = std::fs::remove_dir_all(&tmp);
        assert!(errs.is_empty(), "{:?}", errs);
    }

    #[test]
    fn an_item_with_a_step_script_keeps_it_and_says_what_to_add() {
        let Some(mut item) = old_item() else { return };
        item["scripts"] = json!({"step": "mine.luau"});
        let mut scripts = json!({});
        let rep = drawbar_to_tow_eye(&mut item, &mut scripts).unwrap();
        assert_eq!(item["scripts"]["step"], "mine.luau");
        assert!(scripts.as_object().map_or(true, |m| m.is_empty()));
        assert_eq!(rep["counts"]["dropped"], 1, "{}", rep);
    }

    #[test]
    fn a_name_that_is_taken_gets_a_free_one_and_an_item_without_a_drawbar_is_left_alone() {
        let mut plain = json!({"body": [{"name": "frame"}]});
        assert!(drawbar_to_tow_eye(&mut plain, &mut json!({})).is_none());
        let item = json!({"body": [{"name": "jack"}], "control": [{"name": "jack"}], "joint": [{"name": "leg"}]});
        assert_eq!(free(&item, "jack"), "jack_a");
        assert_eq!(free(&item, "leg"), "leg_a");
        assert_eq!(free(&item, "crank"), "crank");
    }
}

/// A project whose item still has a `[drawbar]` and is for the newest build: converted as it is opened, the report kept as the project's `conversion` (the window that
/// shows what a format 1 mod became shows this too) and the jack's script in its `scriptsText`. Stable keeps what it has.
pub fn upgrade_project(p: &mut Value) -> bool {
    if p["branch"] == "stable" || p["item"]["drawbar"].is_null() { return false; }
    let mut text = p["scriptsText"].clone();
    let Some(rep) = drawbar_to_tow_eye(&mut p["item"], &mut text) else { return false };
    if text.as_object().map_or(false, |m| !m.is_empty()) { p["scriptsText"] = text; }
    p["conversion"] = rep;
    true
}
