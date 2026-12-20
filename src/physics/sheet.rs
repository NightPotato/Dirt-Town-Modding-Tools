//! A maker's spec sheet read into figures for the ratings and the item. Volvo's model-range sheets (one model a sheet) are read by their
//! tables: the chassis dimensions and weights for each wheelbase, the turning circles, the plated and design weights, the tyres and, from the
//! equipment list, the engines (■ standard, □ optional). Any other PDF is searched for the labels it knows (GVM, GCM, tare, axle ratings),
//! each shown with the line it came from, to be checked. A sheet is read from a file, or fetched from a link with the system's curl as the
//! program's updates are. Nothing from it is written until it is used: the ratings go to the project, the keys into Tune.
use super::pdf::{self, Line};
use super::ratings::{self, Check, Ratings};
use super::rig::Rig;
use super::variant;
use serde_json::Value;
use std::collections::BTreeMap;

/// One row of a table: its section, the sheet's letter for it (WB, A, D...), its label, a figure per column.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row { pub section: String, pub code: String, pub label: String, pub values: Vec<Option<f64>> }

/// A line of the equipment list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Opt { pub code: String, pub text: String, pub standard: bool }

/// An engine the sheet offers: its peak torque, N m (and power where given).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EngineOpt { pub code: String, pub text: String, pub standard: bool, pub nm: f64, pub kw: Option<f64> }

/// A figure found by its label on a sheet of another layout: the rating it may be, kg, and the line it came from.
#[derive(Clone, Debug, PartialEq)]
pub struct Found { pub key: &'static str, pub kg: f64, pub line: String }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub source: String,
    pub title: String,
    pub reference: String,
    /// "Volvo model range" when its tables were read; empty when only labels were found
    pub layout: &'static str,
    /// the wheelbase of each column, mm
    pub columns: Vec<f64>,
    pub rows: Vec<Row>,
    /// label, plated and design, kg
    pub plated: Vec<(String, Option<f64>, Option<f64>)>,
    /// the axle, and the size as written
    pub tyres: Vec<(String, String)>,
    pub engines: Vec<EngineOpt>,
    /// equipment worth a look: axle loads, GCW, springs, gearboxes, fuel tanks
    pub options: Vec<Opt>,
    pub found: Vec<Found>,
    pub notes: Vec<String>,
}

fn number(w: &str) -> Option<f64> {
    let w = w.trim_end_matches(|c| c == ',' || c == ';');
    if w.is_empty() || !w.chars().next().map_or(false, |c| c.is_ascii_digit() || c == '-' || c == '+' || c == '.') { return None; }
    // 26,000 is twenty-six thousand
    let parts: Vec<&str> = w.split(',').collect();
    let w = if parts.len() > 1 && parts[1..].iter().all(|p| p.len() == 3 && p.chars().all(|c| c.is_ascii_digit())) { parts.concat() } else { w.to_string() };
    w.parse::<f64>().ok().filter(|x| x.is_finite())
}

/// The trailing figures of a line, and the words before them.
fn split_row(l: &Line) -> (Vec<&pdf::Word>, Vec<&pdf::Word>) {
    let mut k = l.words.len();
    while k > 0 && number(&l.words[k - 1].text).is_some() { k -= 1; }
    (l.words[..k].iter().collect(), l.words[k..].iter().collect())
}

fn join(ws: &[&pdf::Word]) -> String { ws.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ") }

/// The equipment on a line: each entry starts at a box, ■ standard or □ optional.
fn options_on(l: &Line) -> Vec<Opt> {
    let mut out: Vec<Opt> = Vec::new();
    let mut cur: Option<(bool, Vec<&str>)> = None;
    for w in &l.words {
        let mark = match w.text.as_str() { "■" | "☑" | "☒" => Some(true), "□" | "☐" => Some(false), _ => None };
        if let Some(std) = mark {
            if let Some((s, ws)) = cur.take() { if ws.len() > 1 { out.push(Opt { code: ws[0].to_string(), text: ws[1..].join(" "), standard: s }); } }
            cur = Some((std, vec![]));
        } else if let Some((_, ws)) = &mut cur { ws.push(&w.text); }
    }
    if let Some((s, ws)) = cur { if ws.len() > 1 { out.push(Opt { code: ws[0].to_string(), text: ws[1..].join(" "), standard: s }); } }
    out
}

/// An engine's figures from its line: 540hp/2600Nm/397kW, or 2600 Nm.
fn engine_of(o: &Opt) -> Option<EngineOpt> {
    let mut nm = None;
    let mut kw = None;
    let words: Vec<&str> = o.text.split_whitespace().collect();
    for (i, w) in words.iter().enumerate() {
        for part in w.split('/') {
            let low = part.to_lowercase();
            let lead = |suf: &str| low.strip_suffix(suf).and_then(|n| n.parse::<f64>().ok());
            if let Some(v) = lead("nm") { nm = Some(v); }
            if let Some(v) = lead("kw") { kw = Some(v); }
        }
        if w.eq_ignore_ascii_case("nm") { if let Some(v) = i.checked_sub(1).and_then(|j| number(words[j])) { nm = Some(v); } }
    }
    let nm = nm.filter(|n| (100.0..=100000.0).contains(n))?;
    Some(EngineOpt { code: o.code.clone(), text: o.text.clone(), standard: o.standard, nm, kw })
}

fn worth_showing(o: &Opt) -> bool {
    let t = o.text.to_lowercase();
    if t.contains("cab ") || t.contains(" cap") { return false; }
    ["axle load", "gcw", "gcm", "springs", "hub reduction", "speed automatic", "speed transmission", "speed manual", "litre", "suspension"].iter().any(|k| t.contains(k))
}

/// Read a Volvo model-range sheet's tables, or None when the sheet is laid out otherwise.
fn volvo(pages: &[Vec<Line>]) -> Option<Sheet> {
    let p1 = pages.first()?;
    if !p1.iter().any(|l| { let t = l.text(); t.starts_with("Plated Weights") || t.starts_with("Chassis Weights") }) { return None; }
    let mut s = Sheet { layout: "Volvo model range", ..Default::default() };
    if let Some(k) = p1.iter().position(|l| l.text().replace(' ', "").eq_ignore_ascii_case("MODELRANGE")) { if let Some(l) = p1.get(k + 1) { s.title = l.text(); } }
    if let Some(l) = p1.iter().find(|l| l.text().starts_with("Ref:")) { s.reference = l.text(); }
    let mut section = String::new();
    let mut col_x: Vec<f64> = Vec::new();
    let mut heads: Vec<(String, f64)> = Vec::new();
    for l in p1 {
        let t = l.text();
        if t.starts_with("Important Notes") { section.clear(); continue; }
        // a heading: words up to the [unit], then any column heads
        if let Some(u) = l.words.iter().position(|w| w.text.starts_with('[') && w.text.ends_with(']')) {
            section = join(&l.words[..u].iter().collect::<Vec<_>>());
            heads = l.words[u + 1..].iter().map(|w| (w.text.to_lowercase(), 0.5 * (w.x0 + w.x1))).collect();
            continue;
        }
        if section.is_empty() {
            if let Some(i) = t.find("Tyres:") { let size = t[i + 6..].split_whitespace().next().unwrap_or("").to_string(); if !size.is_empty() { s.tyres.push((t[..i].trim().to_string(), size)); } }
            if let Some(i) = t.find("Chassis weight includes") { s.notes.push(t[i..].to_string()); }
            continue;
        }
        let (lab, vals) = split_row(l);
        if lab.is_empty() || vals.is_empty() { continue; }
        let (code, label) = if lab.len() > 1 && lab[0].text.len() <= 2 && lab[0].text.chars().all(|c| c.is_ascii_uppercase()) { (lab[0].text.clone(), join(&lab[1..])) } else { (String::new(), join(&lab)) };
        if !heads.is_empty() {
            // plated and design: each figure under the head nearest it
            let mut pd = (None, None);
            for v in &vals {
                let c = 0.5 * (v.x0 + v.x1);
                if let Some((h, _)) = heads.iter().min_by(|a, b| (a.1 - c).abs().partial_cmp(&(b.1 - c).abs()).unwrap()) {
                    if h.starts_with("plated") { pd.0 = number(&v.text); } else if h.starts_with("design") || h.starts_with("tech") { pd.1 = number(&v.text); }
                }
            }
            s.plated.push((label, pd.0, pd.1));
            continue;
        }
        if col_x.is_empty() && (code == "WB" || label.eq_ignore_ascii_case("Wheelbase")) {
            s.columns = vals.iter().filter_map(|v| number(&v.text)).collect();
            col_x = vals.iter().map(|v| v.x1).collect();
        }
        let mut values = vec![None; col_x.len().max(vals.len())];
        for (k, v) in vals.iter().enumerate() {
            // right-aligned figures: the column whose right edge is nearest
            let ci = if col_x.is_empty() { k } else { col_x.iter().enumerate().min_by(|a, b| (a.1 - v.x1).abs().partial_cmp(&(b.1 - v.x1).abs()).unwrap()).map_or(k, |c| c.0) };
            if ci < values.len() { values[ci] = number(&v.text); }
        }
        s.rows.push(Row { section: section.clone(), code, label, values });
    }
    for page in pages {
        for l in page {
            for o in options_on(l) {
                if let Some(e) = engine_of(&o) { s.engines.push(e); } else if worth_showing(&o) { s.options.push(o); }
            }
        }
    }
    (!s.rows.is_empty() || !s.plated.is_empty()).then_some(s)
}

/// A mass on a line, after its label: kg, t or tonnes, lb; a bare figure over 1000 is kg and one under 100 tonnes.
fn mass_after(words: &[&str]) -> Option<f64> {
    for (i, w) in words.iter().enumerate() {
        let low = w.to_lowercase();
        let (num, unit): (Option<f64>, String) = match number(&low) {
            Some(v) => (Some(v), words.get(i + 1).map(|u| u.to_lowercase()).unwrap_or_default()),
            None => {
                // 26t, 26000kg
                let k = low.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).unwrap_or(low.len());
                if k == 0 { continue; }
                (number(&low[..k]), low[k..].to_string())
            }
        };
        let Some(mut v) = num else { continue };
        let mut unit = unit;
        // 11 850 kg: thousands set apart by a space
        if v < 1000.0 && v.fract() == 0.0 { if let Some(n) = words.get(i + 1).filter(|n| n.len() == 3 && n.chars().all(|c| c.is_ascii_digit())) { v = v * 1000.0 + n.parse::<f64>().unwrap_or(0.0); unit = words.get(i + 2).map(|u| u.to_lowercase()).unwrap_or_default(); } }
        let u = unit.trim_matches(|c: char| !c.is_alphanumeric());
        let kg = match u {
            "kg" | "kgs" => v,
            "t" | "tonne" | "tonnes" | "ton" | "tons" => v * 1000.0,
            "lb" | "lbs" => v * 0.453_592,
            _ if v >= 1000.0 => v,
            _ if v > 0.0 && v < 100.0 => v * 1000.0,
            _ => continue,
        };
        if (300.0..=400_000.0).contains(&kg) { return Some(kg.round()); }
    }
    None
}

/// The figures another layout gives by their labels, each with its line.
fn by_label(pages: &[Vec<Line>]) -> Vec<Found> {
    const KEYS: [(&str, &[&str]); 6] = [
        ("gcm", &["gcm", "gcw", "gross combination", "gross train", "gtw"]),
        ("gvm", &["gvm", "gvw", "gross vehicle", "atm", "aggregate trailer"]),
        ("tare_front", &["tare front", "kerb weight front", "kerb mass front", "front tare"]),
        ("front_axle", &["front axle rating", "front axle capacity", "front axle load", "front axle", "steer axle"]),
        ("rear_axle", &["rear axle rating", "rear axle capacity", "rear axle load", "rear axle", "rear bogie", "rear tandem", "drive axle"]),
        ("tare", &["tare", "kerb weight", "kerb mass", "curb weight", "unladen", "chassis weight"]),
    ];
    let mut out = Vec::new();
    for page in pages {
        for l in page {
            let t = l.text();
            let low = t.to_lowercase();
            if low.contains("tyre") || low.contains("tire") { continue; }
            for (key, labels) in KEYS {
                let Some(at) = labels.iter().filter_map(|lab| low.find(lab).map(|i| i + lab.len())).min() else { continue };
                let after: Vec<&str> = t[at.min(t.len())..].split_whitespace().collect();
                if let Some(kg) = mass_after(&after) { out.push(Found { key, kg, line: t.chars().take(140).collect() }); }
                break;
            }
        }
    }
    out
}

/// What a PDF's pages say: a Volvo sheet's tables, or the labelled figures of another.
pub fn parse(pages: &[Vec<Line>]) -> Result<Sheet, String> {
    if pages.iter().all(|p| p.is_empty()) { return Err("The sheet has no text to read (a scan?): its figures need typing in by hand.".into()); }
    if let Some(s) = volvo(pages) { return Ok(s); }
    let mut s = Sheet::default();
    s.title = pages.iter().flatten().map(|l| l.text()).find(|t| t.len() > 3).unwrap_or_default();
    s.found = by_label(pages);
    for page in pages { for l in page { for o in options_on(l) { if let Some(e) = engine_of(&o) { s.engines.push(e); } } } }
    if s.found.is_empty() { return Err("Nothing on the sheet that the ratings use: not a Volvo model-range sheet, and no GVM, GCM, tare or axle ratings by those names.".into()); }
    Ok(s)
}

/// A sheet's bytes: a file, or a link fetched with curl.
pub fn fetch(src: &str) -> Result<Vec<u8>, String> {
    let s = src.trim().trim_matches('"');
    let bytes = if s.starts_with("http://") || s.starts_with("https://") {
        let mut c = std::process::Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
        #[cfg(windows)]
        { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
        c.args(["-fsSL", "--max-time", "60", "--connect-timeout", "10", "--max-filesize", "52428800", "-A", "dirt-town-mod-suite", s]);
        let o = c.output().map_err(|e| format!("could not run curl ({}): reading a link needs it", e))?;
        if !o.status.success() { return Err(format!("could not fetch the sheet: {}", String::from_utf8_lossy(&o.stderr).trim().lines().last().unwrap_or("the request failed"))); }
        o.stdout
    } else {
        std::fs::read(s).map_err(|e| format!("{}: {}", s, e))?
    };
    if !bytes[..bytes.len().min(1024)].windows(4).any(|w| w == b"%PDF") { return Err("That is not a PDF: a link to the sheet itself (it ends .pdf), not to a page about it.".into()); }
    Ok(bytes)
}

/// Read a sheet from a file or a link.
pub fn read(src: &str) -> Result<Sheet, String> {
    let b = fetch(src)?;
    let mut s = parse(&pdf::read(&b)?)?;
    s.source = src.trim().trim_matches('"').to_string();
    Ok(s)
}

// ---- from the sheet to the item

/// What to take from a sheet: its column (wheelbase), design or plated ratings, an engine, the item's bodies to add to the chassis weight,
/// and which groups to use.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Pick {
    pub column: usize,
    pub design: bool,
    pub engine: Option<usize>,
    /// bodies the sheet's chassis weight leaves out (a tipper's bed), added to the tare
    pub add: Vec<String>,
    pub ratings: bool,
    /// the tyre's rim radius (where its give stops: physics only)
    pub rim: bool,
    /// the tyre's radius and width: the model draws the tyres, and one width stands for a pair of duals
    pub tyre_radius: bool,
    pub tyre_width: bool,
    pub steer: bool,
    pub torque: bool,
    /// for a sheet read by its labels: which figures to use
    pub found: Vec<bool>,
}

/// A row of what a sheet would change.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanRow { pub group: &'static str, pub what: String, pub sheet: String, pub now: String, pub new: String }

/// What a sheet gives the item as picked: ratings for the project, keys for Tune, the rows to show, checks against the item and notes.
#[derive(Clone, Debug, Default)]
pub struct Plan { pub ratings: Ratings, pub set: BTreeMap<String, f64>, pub rows: Vec<PlanRow>, pub checks: Vec<Check>, pub notes: Vec<String> }

fn t(kg: f64) -> String { format!("{:.2} t", kg / 1000.0) }

/// A tyre size: width, radius and rim radius, m. 315/80R22.5, 11R22.5, 14.00R20.
pub fn tyre(size: &str) -> Option<(f64, f64, f64)> {
    let s = size.trim().to_uppercase();
    let (w, rim) = s.split_once("ZR").or_else(|| s.split_once('R')).or_else(|| s.split_once('-'))?;
    let rim: f64 = rim.trim().trim_end_matches(|c: char| !c.is_ascii_digit()).parse().ok()?;
    let (width_mm, ar) = match w.split_once('/') {
        Some((a, b)) => (a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()? / 100.0),
        None => { let mut v: f64 = w.trim().parse().ok()?; if v > 100.0 { v /= 100.0; } (v * 25.4, 0.9) }
    };
    if !(100.0..=2000.0).contains(&width_mm) || !(8.0..=63.0).contains(&rim) || !(0.2..=1.2).contains(&ar) { return None; }
    let rim_r = rim * 0.0254 / 2.0;
    Some((width_mm / 1000.0, rim_r + width_mm / 1000.0 * ar, rim_r))
}

/// The item's wheelbase (front axle to the first behind it) and the spread of the axles behind that, m.
fn item_wheelbase(item: &Value) -> Option<(f64, Option<f64>)> {
    let mut z: Vec<f64> = item.get("axle")?.as_array()?.iter().filter_map(|a| a.get("z").and_then(Value::as_f64)).collect();
    if z.len() < 2 { return None; }
    z.sort_by(|a, b| b.partial_cmp(a).unwrap());
    Some((z[0] - z[1], (z.len() > 2).then(|| z[1] - z[z.len() - 1])))
}

/// Driven wheels as a sheet writes them: 6x4, 6x6. A road drive's first axle steers, and is driven only with four_wheel_drive.
fn item_config(item: &Value) -> Option<String> {
    let n = item.get("axle")?.as_array()?.len() * 2;
    let d = item.get("road_drive")?.as_array()?.first()?;
    let driven = d.get("axles")?.as_array()?.len().saturating_sub(1) * 2 + if d.get("four_wheel_drive").and_then(Value::as_bool) == Some(true) { 2 } else { 0 };
    Some(format!("{}x{}", n, driven.min(n)))
}

fn sheet_config(title: &str) -> Option<String> {
    title.split_whitespace().find(|w| { let p: Vec<&str> = w.split('x').collect(); p.len() == 2 && p.iter().all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit())) }).map(String::from)
}

impl Sheet {
    fn row(&self, section: &str, label: &str, col: usize) -> Option<f64> {
        self.rows.iter().find(|r| r.section.contains(section) && (r.label.eq_ignore_ascii_case(label) || r.code.eq_ignore_ascii_case(label))).and_then(|r| r.values.get(col).copied().flatten())
    }
    fn row_like(&self, section: &str, has: &str, col: usize) -> Option<f64> {
        self.rows.iter().find(|r| r.section.contains(section) && r.label.to_lowercase().contains(has)).and_then(|r| r.values.get(col).copied().flatten())
    }
    /// The drive axle's tyre (the game has one size for every wheel), or the first given.
    pub fn tyre(&self) -> Option<&(String, String)> { self.tyres.iter().find(|t| t.0.to_lowercase().contains("drive")).or(self.tyres.first()) }
}

/// The picks a sheet starts with for an item: the wheelbase nearest the item's, design ratings, the engine nearest its torque, its beds
/// added to the chassis weight, and every group but the tyre's radius and width (the model draws its tyres; one width stands for duals).
pub fn default_pick(s: &Sheet, item: &Value, id: &str) -> Pick {
    let wb = item_wheelbase(item).map(|w| w.0 * 1000.0);
    let column = match wb { Some(w) => s.columns.iter().enumerate().min_by(|a, b| (a.1 - w).abs().partial_cmp(&(b.1 - w).abs()).unwrap()).map_or(0, |c| c.0), None => 0 };
    let tq = item.pointer("/road_drive/0/engine_torque").and_then(Value::as_f64);
    let engine = if item.pointer("/road_drive/0").is_some() && !s.engines.is_empty() {
        let cur = tq.unwrap_or(800.0);
        s.engines.iter().enumerate().min_by(|a, b| (a.1.nm - cur).abs().partial_cmp(&(b.1.nm - cur).abs()).unwrap()).map(|e| e.0)
    } else { None };
    let rig = Rig::from_item(item, id);
    let main = ratings::main_body(item, &rig).map(|b| b.1);
    let add = variant::beds(item).into_iter().map(|b| b.body).filter(|b| Some(b) != main.as_ref()).fold(vec![], |mut v, b| { if !v.contains(&b) { v.push(b); } v });
    let mut seen = vec![];
    let found = s.found.iter().map(|f| { let first = !seen.contains(&f.key); seen.push(f.key); first }).collect();
    Pick { column, design: true, engine, add, ratings: true, rim: true, tyre_radius: false, tyre_width: false, steer: true, torque: engine.is_some(), found }
}

/// What the sheet gives the item, as picked. `base` is the keys already changed (Tune); `cur` the ratings the project has.
pub fn plan(s: &Sheet, p: &Pick, item: &Value, id: &str, base: &BTreeMap<String, f64>, cur: &Ratings) -> Plan {
    let it = variant::apply_set(item, base);
    let rig = Rig::from_item(&it, id);
    let mut out = Plan::default();
    let col = p.column.min(s.columns.len().saturating_sub(1));
    let rnow = |k: &str| cur.get(k).map_or("-".to_string(), t);
    // ratings
    let mut r = Ratings::default();
    if let Some(kerb) = s.row("Weights", "Kerb Weight", col).or_else(|| s.row_like("Weights", "kerb", col)) {
        let front = s.row("Weights", "Front Axle", col);
        let (mut add_m, mut add_f, mut names) = (0.0, 0.0, vec![]);
        let mut lines: Vec<f64> = rig.lines.iter().map(|l| l.1).collect();
        lines.sort_by(|a, b| b.partial_cmp(a).unwrap());
        for b in rig.bodies.iter().filter(|b| p.add.contains(&b.name)) {
            add_m += b.mass;
            if lines.len() == 2 { add_f += (b.mass * (b.com.z - lines[1]) / (lines[0] - lines[1])).clamp(0.0, b.mass); }
            names.push(format!("{} {}", b.name, t(b.mass)));
        }
        r.tare = Some(kerb + add_m);
        let with = if names.is_empty() { String::new() } else { format!(" + {}", names.join(" + ")) };
        out.rows.push(PlanRow { group: "Ratings", what: "Tare".into(), sheet: format!("chassis {}{}", t(kerb), with), now: rnow("tare"), new: t(kerb + add_m) });
        if let Some(f) = front {
            r.tare_front = Some(f + add_f);
            out.rows.push(PlanRow { group: "Ratings", what: "Tare on the front".into(), sheet: format!("chassis {}{}", t(f), if add_f > 0.5 { format!(" + {}", t(add_f)) } else { String::new() }), now: rnow("tare_front"), new: t(f + add_f) });
        }
    }
    for (label, plated, design) in &s.plated {
        let low = label.to_lowercase();
        let key = if low.contains("gross combination") || low.contains("gcw") { "gcm" } else if low.contains("gross vehicle") || low.contains("gvw") { "gvm" } else if low.starts_with("front") { "front_axle" } else if low.starts_with("rear") { "rear_axle" } else { continue };
        let (v, which) = if p.design { (design.or(*plated), if design.is_some() { "design" } else { "plated" }) } else { (plated.or(*design), if plated.is_some() { "plated" } else { "design" }) };
        if let Some(v) = v {
            r.set(key, Some(v));
            out.rows.push(PlanRow { group: "Ratings", what: Ratings::label(key, false).to_string(), sheet: format!("{} {} ({})", label, t(v), which), now: rnow(key), new: t(v) });
        }
    }
    for (f, on) in s.found.iter().zip(p.found.iter().chain(std::iter::repeat(&false))) {
        if !*on { continue; }
        r.set(f.key, Some(f.kg));
        out.rows.push(PlanRow { group: "Ratings", what: Ratings::label(f.key, false).to_string(), sheet: f.line.clone(), now: rnow(f.key), new: t(f.kg) });
    }
    if p.ratings { out.ratings = r.clone(); } else { out.rows.retain(|x| x.group != "Ratings"); }
    // tyres
    let wheels = it.get("wheels").cloned().unwrap_or(Value::Null);
    let wnum = |k: &str, d: f64| wheels.get(k).and_then(Value::as_f64).unwrap_or(d);
    let mut width = wnum("width", 0.5);
    if let Some((which, size)) = s.tyre() {
        match tyre(size) {
            Some((w, rad, rim)) => {
                for (on, key, label, now, new) in [(p.rim, "rim_radius", "Rim radius", wnum("rim_radius", 0.3), rim), (p.tyre_width, "width", "Tyre width", wnum("width", 0.5), w)] {
                    if !on { continue; }
                    if (now - new).abs() > 0.0005 { out.set.insert(format!("/wheels/{}", key), (new * 1000.0).round() / 1000.0); }
                    out.rows.push(PlanRow { group: "Tyres", what: label.into(), sheet: format!("{} {}", which, size), now: format!("{:.3} m", now), new: format!("{:.3} m", new) });
                }
                if p.tyre_width { width = w; }
                // a pair of duals: two tyres a little over a tyre's width apart
                let (now_w, dual) = (wnum("width", 0.5), 2.1 * w + 0.03);
                let near = |x: f64| ((now_w - x) / x).abs() <= 0.1;
                out.checks.push(Check { label: "Tyre width".into(), now: format!("{:.3} m", now_w), rating: format!("{:.3} m", w), ok: if near(w) || near(dual) { 1 } else { 0 },
                    note: if near(dual) { format!("about a pair of duals of {} ({:.2} m over both): one width stands for the pair", size, dual) } else if near(w) { format!("one {} tyre", size) } else { format!("one {} tyre is {:.3} m, a pair of duals about {:.2} m", size, w, dual) } });
                let now = wnum("radius", 0.5);
                if p.tyre_radius {
                    if (now - rad).abs() > 0.0005 { out.set.insert("/wheels/radius".into(), (rad * 1000.0).round() / 1000.0); }
                    out.rows.push(PlanRow { group: "Tyres", what: "Tyre radius".into(), sheet: format!("{} {}", which, size), now: format!("{:.3} m", now), new: format!("{:.3} m", rad) });
                }
                let off = (rad - now) / now;
                out.checks.push(Check { label: "Tyre radius".into(), now: format!("{:.3} m", now), rating: format!("{:.3} m", rad), ok: if off.abs() <= 0.03 { 1 } else { 0 },
                    note: if off.abs() <= 0.03 { format!("{} is that size", size) } else { format!("{:+.0}% from {}: the model draws the tyres, so set the radius only if they're drawn that size", off * 100.0, size) } });
            }
            None => out.notes.push(format!("The tyre size {} isn't one it can read.", size)),
        }
    }
    // the steer lock that gives the sheet's turning circle on the item's own axles, both front wheels at one angle as the game turns them
    let has_road = it.pointer("/road_drive/0").is_some();
    if let Some(d) = s.row_like("Turning", "kerb to kerb", col) {
        let mut lines: Vec<f64> = rig.lines.iter().map(|l| l.1).collect();
        lines.sort_by(|a, b| b.partial_cmp(a).unwrap());
        let (l, from) = if lines.len() == 2 { (lines[0] - lines[1], "the item's") } else { (s.row("Dimensions", "T", col).or(s.row("Dimensions", "WB", col)).unwrap_or(0.0) / 1000.0, "the sheet's") };
        let track = it.pointer("/axle/0/track").and_then(Value::as_f64).unwrap_or(2.0);
        let rk = d / 2000.0;
        let inner = (rk * rk - l * l).max(0.0).sqrt() - track / 2.0 - width / 2.0;
        if !has_road { out.notes.push("The turning circle sets a road drive's steer lock: this machine steers otherwise.".into()); }
        else if l > 0.5 && inner > 0.1 {
            let deg = ((l / inner).atan().to_degrees() * 2.0).round() / 2.0;
            let deg = deg.clamp(1.0, 60.0);
            let now = it.pointer("/road_drive/0/steer_max_deg").and_then(Value::as_f64).unwrap_or(35.0);
            if p.steer {
                if (now - deg).abs() > 0.01 { out.set.insert("/road_drive/0/steer_max_deg".into(), deg); }
                out.rows.push(PlanRow { group: "Steering", what: "Steer lock".into(), sheet: format!("{:.1} m turning circle, kerb to kerb", d / 1000.0), now: format!("{:.1}°", now), new: format!("{:.1}°", deg) });
            }
            out.notes.push(format!("The steer lock is worked out on {} {:.2} m from the front axle to the rear group's middle, with both front wheels at one angle as the game turns them.", from, l));
        }
    }
    // the engine's peak torque: a road drive's engine_torque
    if let Some(e) = p.engine.and_then(|i| s.engines.get(i)) {
        if has_road && p.torque {
            let now = it.pointer("/road_drive/0/engine_torque").and_then(Value::as_f64).unwrap_or(800.0);
            if (now - e.nm).abs() > 0.5 { out.set.insert("/road_drive/0/engine_torque".into(), e.nm); }
            out.rows.push(PlanRow { group: "Engine", what: "Engine torque".into(), sheet: format!("{} {:.0} Nm{}", e.code, e.nm, if e.standard { " (standard)" } else { "" }), now: format!("{:.0} Nm", now), new: format!("{:.0} Nm", e.nm) });
        } else if !has_road { out.notes.push("An engine's torque goes to a road drive: this machine's drive takes its power at the wheels, which a sheet doesn't give.".into()); }
    }
    // checks against the item's own axles
    if let Some((wb, spread)) = item_wheelbase(&it) {
        if let Some(swb) = s.row("Dimensions", "WB", col).or(s.columns.get(col).copied()) {
            let off = (wb * 1000.0 - swb) / swb;
            out.checks.push(Check { label: "Wheelbase".into(), now: format!("{:.2} m", wb), rating: format!("{:.2} m", swb / 1000.0), ok: if off.abs() <= 0.03 { 1 } else { 0 },
                note: if off.abs() <= 0.03 { "the item's axles match the column".into() } else { format!("{:+.0}%: the axles stand where the item has them; pick the column nearest, or move them", off * 100.0) } });
            if let (Some(sp), Some(tw)) = (spread, s.row("Dimensions", "T", col)) {
                let ss = 2.0 * (tw - swb) / 1000.0;
                if ss > 0.3 {
                    let off = (sp - ss) / ss;
                    out.checks.push(Check { label: "Bogie spread".into(), now: format!("{:.2} m", sp), rating: format!("{:.2} m", ss), ok: if off.abs() <= 0.05 { 1 } else { 0 }, note: "twice the theoretical wheelbase past the wheelbase".into() });
                }
            }
        }
    }
    if let (Some(a), Some(b)) = (sheet_config(&s.title), item_config(&it)) {
        out.checks.push(Check { label: "Axles".into(), now: b.clone(), rating: a.clone(), ok: if a == b { 1 } else { 0 }, note: if a == b { String::new() } else { format!("the sheet is a {}, the item a {}: its figures are for another model", a, b) } });
    }
    out.notes.extend(s.notes.iter().map(|n| format!("The sheet: {}", n)));
    if !s.notes.is_empty() && p.add.is_empty() && r.tare.is_some() { out.notes.push("The sheet's chassis weight has no body on it: tick the item's bodies it leaves out.".into()); }
    if s.layout == "Volvo model range" { out.notes.push("The sheet gives no gear ratios or final drive ratio: those stay as the item has them.".into()); }
    out
}

/// The sheet as read, for the command line and agents.
pub fn markdown(s: &Sheet) -> String {
    let mut m = format!("## Spec sheet\n\n- {}\n", if s.title.is_empty() { "(untitled)" } else { &s.title });
    if !s.reference.is_empty() { m.push_str(&format!("- {}\n", s.reference)); }
    if !s.source.is_empty() { m.push_str(&format!("- from {}\n", s.source)); }
    m.push_str(&format!("- read {}\n\n", if s.layout.is_empty() { "by its labels: check each figure" } else { "by its tables (a Volvo model-range sheet)" }));
    if !s.rows.is_empty() {
        m.push_str(&format!("| | {} |\n|---|{}\n", s.columns.iter().map(|c| format!("{:.0}", c)).collect::<Vec<_>>().join(" | "), "---|".repeat(s.columns.len().max(1))));
        let mut sec = "";
        for r in &s.rows {
            if r.section != sec { sec = &r.section; m.push_str(&format!("| **{}** |{}\n", sec, " |".repeat(s.columns.len().max(1)))); }
            m.push_str(&format!("| {} | {} |\n", r.label, r.values.iter().map(|v| v.map_or("-".to_string(), |x| format!("{}", x))).collect::<Vec<_>>().join(" | ")));
        }
        m.push('\n');
    }
    if !s.plated.is_empty() {
        m.push_str("| | plated | design |\n|---|---|---|\n");
        for (l, p, d) in &s.plated { m.push_str(&format!("| {} | {} | {} |\n", l, p.map_or("-".into(), t), d.map_or("-".into(), t))); }
        m.push('\n');
    }
    for (a, size) in &s.tyres { m.push_str(&format!("- {} tyres: {}\n", a, size)); }
    for e in &s.engines { m.push_str(&format!("- engine {} {}: {:.0} Nm{}\n", if e.standard { "■" } else { "□" }, e.code, e.nm, e.kw.map_or(String::new(), |k| format!(", {:.0} kW", k)))); }
    for o in &s.options { m.push_str(&format!("- {} {} {}\n", if o.standard { "■" } else { "□" }, o.code, o.text)); }
    for f in &s.found { m.push_str(&format!("- {} {}: \"{}\"\n", Ratings::label(f.key, false), t(f.kg), f.line)); }
    for n in &s.notes { m.push_str(&format!("- note: {}\n", n)); }
    m.push('\n');
    m
}

/// What a plan uses, for the command line and agents.
pub fn plan_markdown(s: &Sheet, p: &Pick, pl: &Plan) -> String {
    let mut m = format!("## From the spec sheet\n\n- {}{}{}\n", s.title,
        s.columns.get(p.column).map_or(String::new(), |c| format!(", {:.0} mm wheelbase", c)), if s.plated.is_empty() { String::new() } else if p.design { ", design ratings".into() } else { ", plated ratings".into() });
    if !pl.rows.is_empty() {
        m.push_str("\n| | sheet | now | from the sheet |\n|---|---|---|---|\n");
        for r in &pl.rows { m.push_str(&format!("| {} | {} | {} | {} |\n", r.what, r.sheet, r.now, r.new)); }
    }
    if !pl.checks.is_empty() {
        m.push_str("\n| check | item | sheet | |\n|---|---|---|---|\n");
        for c in &pl.checks { m.push_str(&format!("| {} | {} | {} | {}{} |\n", c.label, c.now, c.rating, if c.ok == 1 { "ok" } else { "differs" }, if c.note.is_empty() { String::new() } else { format!(": {}", c.note) })); }
    }
    for n in &pl.notes { m.push_str(&format!("- {}\n", n)); }
    m.push('\n');
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn truck() -> Value {
        json!({"name": "t",
               "body": [{"name": "chassis", "mass": 9000, "center_of_mass": [0.0, 1.1, -1.5], "inertia": [60000, 60000, 15000]},
                        {"name": "bed", "mass": 2500, "center_of_mass": [0.0, 1.8, -3.5], "inertia": [8000, 8000, 4000]}],
               "wheels": {"radius": 0.54, "width": 0.66, "rim_radius": 0.3, "suspension_max": 0.16, "suspension_freq": 2.5, "tyre_freq": 4.8},
               "axle": [{"name": "f", "body": "chassis", "z": 0.0, "y": 0.6, "track": 2.0, "mount": "strut"},
                        {"name": "r1", "body": "chassis", "z": -3.6, "y": 0.55, "track": 1.85, "mount": "tyre"},
                        {"name": "r2", "body": "chassis", "z": -5.0, "y": 0.55, "track": 1.85, "mount": "tyre"}],
               "bogie": [{"name": "rear", "axles": ["r1", "r2"]}],
               "container": [{"name": "load", "body": "bed", "box": {"half_width": 1.1, "floor_y": 1.4, "top_y": 2.0, "front_z": -1.8, "rear_z": -6.2}}],
               "road_drive": [{"engine": "e", "axles": ["f", "r1", "r2"], "engine_torque": 2500, "gear_ratios": [14.0, 1.0], "differential_ratio": 4.5, "brake_torque": 20000}],
               "engine": [{"name": "e"}]})
    }

    /// A sheet laid out as Volvo's model-range sheets are, its figures made up.
    fn sheet_pdf() -> Vec<u8> {
        let row = |y: f64, label: &'static str, vals: &[&'static str]| -> Vec<(f64, f64, f64, &'static str)> {
            // right-aligned under the column heads: four digits end at 257 and 287
            let mut v = vec![(46.0, y, 8.0, label)];
            for (k, x) in vals.iter().enumerate() { v.push((257.0 + 30.0 * k as f64 - 4.448 * x.len() as f64, y, 8.0, *x)); }
            v
        };
        let mut p1 = vec![(43.0, 777.0, 10.0, "MODEL RANGE"), (43.0, 758.0, 10.0, "FMX99 6x4 Rigid Test Truck"), (42.0, 558.0, 8.0, "Chassis Dimensions [mm]")];
        p1.extend(row(544.0, "WB Wheelbase", &["3600", "3800"]));
        p1.extend(row(530.0, "N Rear Overhang (Min.)", &["825", "825"]));
        p1.extend(row(520.0, "T Theoretical Wheelbase", &["4250", "4450"]));
        p1.push((42.0, 427.0, 8.0, "Chassis Weights [kg]"));
        p1.extend(row(413.0, "Front Axle", &["5400", "5450"]));
        p1.extend(row(404.0, "Rear Bogie", &["3900", "3950"]));
        p1.extend(row(395.0, "Kerb Weight", &["9300", "9400"]));
        p1.push((42.0, 360.0, 8.0, "Turning Diameter [mm]"));
        p1.extend(row(346.0, "Turning Circle Diameter Kerb to Kerb", &["16000", "16800"]));
        p1.extend([(46.0, 312.0, 8.0, "Plated Weights [kg]"), (258.0, 312.0, 8.0, "Plated"), (343.0, 312.0, 8.0, "Design")]);
        for (y, l, a, b) in [(298.0, "Gross Vehicle Weight", "26000", "33000"), (289.0, "Gross Combination Weight", "45000", "70000"), (280.0, "Front Axle", "6500", "9000"), (271.0, "Rear Bogie", "18000", "26000")] {
            p1.extend([(46.0, y, 8.0, l), (266.0, y, 8.0, a), (354.0, y, 8.0, b)]);
        }
        p1.extend([(47.0, 180.0, 8.0, "Important Notes"), (302.0, 163.0, 7.0, "Chassis weight includes oil, water, AdBlue, 0 litres fuel and without driver."),
                   (47.0, 62.0, 8.0, "Front Axle Tyres:"), (160.0, 62.0, 8.0, "315/80R22.5"), (47.0, 54.0, 8.0, "Drive Axle Tyres:"), (160.0, 54.0, 8.0, "315/80R22.5"), (42.0, 12.0, 7.0, "Ref: TEST 1")]);
        let p2 = vec![(46.0, 600.0, 8.0, "■ ENG1 Test 13 litre Engine 500hp/2500Nm/368kW"), (307.0, 600.0, 8.0, "□ ENG2 Test Engine 2800 Nm"), (46.0, 590.0, 8.0, "■ FAL9.0 Front Axle Load 9.0 tonnes")];
        pdf::test_pdf(&[p1, p2])
    }

    #[test]
    fn a_volvo_sheet_is_read_by_its_tables() {
        let s = parse(&pdf::read(&sheet_pdf()).unwrap()).unwrap();
        assert_eq!(s.layout, "Volvo model range");
        assert_eq!(s.title, "FMX99 6x4 Rigid Test Truck");
        assert_eq!(s.columns, vec![3600.0, 3800.0]);
        assert_eq!(s.row("Dimensions", "N", 1), Some(825.0), "a short figure lands in its column by its right edge");
        assert_eq!(s.row("Weights", "Kerb Weight", 1), Some(9400.0));
        assert_eq!(s.row_like("Turning", "kerb to kerb", 0), Some(16000.0));
        assert_eq!(s.plated[0], ("Gross Vehicle Weight".to_string(), Some(26000.0), Some(33000.0)));
        assert_eq!(s.tyre().map(|t| t.1.as_str()), Some("315/80R22.5"));
        assert_eq!(s.engines.iter().map(|e| (e.code.as_str(), e.nm, e.standard)).collect::<Vec<_>>(), vec![("ENG1", 2500.0, true), ("ENG2", 2800.0, false)]);
        assert!(s.options.iter().any(|o| o.code == "FAL9.0" && o.standard), "{:?}", s.options);
        assert!(s.notes[0].starts_with("Chassis weight includes"));
    }

    #[test]
    fn a_sheet_gives_ratings_keys_and_checks_for_the_item() {
        let s = parse(&pdf::read(&sheet_pdf()).unwrap()).unwrap();
        let mut p = default_pick(&s, &truck(), "t");
        assert_eq!((p.column, p.design, p.engine, p.add.clone()), (0, true, Some(0), vec!["bed".to_string()]), "the nearest wheelbase and torque, the bed added");
        let pl = plan(&s, &p, &truck(), "t", &BTreeMap::new(), &Ratings::default());
        assert_eq!(pl.ratings.tare, Some(11_800.0), "the chassis weight and the bed");
        // the bed's share on the front: its centre of mass 0.8 m ahead of the bogie's middle, 4.3 m behind the front axle
        assert!((pl.ratings.tare_front.unwrap() - (5_400.0 + 2_500.0 * 0.8 / 4.3)).abs() < 2.0, "{:?}", pl.ratings);
        assert_eq!((pl.ratings.gvm, pl.ratings.gcm, pl.ratings.front_axle, pl.ratings.rear_axle), (Some(33_000.0), Some(70_000.0), Some(9_000.0), Some(26_000.0)));
        assert_eq!(pl.set.get("/wheels/rim_radius").copied(), Some(0.286));
        assert!(!pl.set.contains_key("/wheels/width") && !pl.set.contains_key("/wheels/radius"), "the model draws the tyres: {:?}", pl.set);
        let lock = pl.set["/road_drive/0/steer_max_deg"];
        assert!((37.0..39.0).contains(&lock), "{}", lock);
        assert!(!pl.set.contains_key("/road_drive/0/engine_torque"), "the torque is already the picked engine's");
        let ok = |l: &str| pl.checks.iter().find(|c| c.label == l).map(|c| c.ok);
        assert_eq!((ok("Wheelbase"), ok("Bogie spread"), ok("Axles"), ok("Tyre width")), (Some(1), Some(0), Some(1), Some(1)), "{:?}", pl.checks);
        p.design = false;
        p.engine = Some(1);
        p.add.clear();
        let pl = plan(&s, &p, &truck(), "t", &BTreeMap::new(), &Ratings::default());
        assert_eq!((pl.ratings.gvm, pl.ratings.tare), (Some(26_000.0), Some(9_300.0)), "plated, and the bare chassis");
        assert_eq!(pl.set.get("/road_drive/0/engine_torque").copied(), Some(2_800.0));
        let mut p2 = default_pick(&s, &truck(), "t");
        p2.column = 1;
        let pl2 = plan(&s, &p2, &truck(), "t", &BTreeMap::new(), &Ratings::default());
        assert_eq!(pl2.checks.iter().find(|c| c.label == "Wheelbase").map(|c| c.ok), Some(0), "3.8 m against the item's 3.6");
    }

    #[test]
    fn another_layout_is_read_by_its_labels() {
        let pdf = pdf::test_pdf(&[vec![(40.0, 700.0, 9.0, "Model X 6x4 tipper"), (40.0, 680.0, 9.0, "GVM 26,000 kg"), (40.0, 670.0, 9.0, "GCM: 60 t"), (40.0, 660.0, 9.0, "Tare weight 11 850 kg"), (40.0, 650.0, 9.0, "Front axle tyres 11R22.5")]]);
        let s = parse(&pdf::read(&pdf).unwrap()).unwrap();
        assert_eq!(s.layout, "");
        let f: Vec<(&str, f64)> = s.found.iter().map(|f| (f.key, f.kg)).collect();
        assert_eq!(f, vec![("gvm", 26_000.0), ("gcm", 60_000.0), ("tare", 11_850.0)]);
        let p = default_pick(&s, &truck(), "t");
        let pl = plan(&s, &p, &truck(), "t", &BTreeMap::new(), &Ratings::default());
        assert_eq!((pl.ratings.gvm, pl.ratings.gcm, pl.ratings.tare), (Some(26_000.0), Some(60_000.0), Some(11_850.0)));
        assert!(parse(&pdf::read(&pdf::test_pdf(&[vec![(40.0, 700.0, 9.0, "nothing to see")]])).unwrap()).is_err());
    }

    #[test]
    fn tyre_sizes_read_metric_and_inch() {
        let (w, r, rim) = tyre("315/80R22.5").unwrap();
        assert!((w - 0.315).abs() < 1e-9 && (r - 0.53775).abs() < 1e-9 && (rim - 0.28575).abs() < 1e-9);
        assert!((tyre("11R22.5").unwrap().0 - 0.2794).abs() < 1e-9);
        assert!((tyre("14.00R20").unwrap().0 - 0.3556).abs() < 1e-9);
        assert!(tyre("big").is_none());
    }
}
