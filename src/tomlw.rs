//! Write an item (a JSON value shaped like the TOML the game reads) as a Dirt Town item .toml, tables in a stable order.
use serde_json::Value;

pub fn num(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e15 {
        return format!("{}", x as i64);
    }
    let s = format!("{:.4}", x);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() { "0".into() } else { s.into() }
}

pub fn val(v: &Value) -> String {
    match v {
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() { i.to_string() } else { num(n.as_f64().unwrap_or(0.0)) }
        }
        Value::String(s) => serde_json::to_string(s).unwrap(),
        Value::Array(a) => format!("[{}]", a.iter().map(val).collect::<Vec<_>>().join(", ")),
        Value::Object(o) => format!("{{ {} }}", o.iter().map(|(k, x)| format!("{} = {}", bare(k), val(x))).collect::<Vec<_>>().join(", ")),
        Value::Null => "\"\"".into(),
    }
}

fn bare(k: &str) -> String {
    if !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') { k.into() } else { serde_json::to_string(k).unwrap() }
}

fn field_order(spec: &Value) -> Vec<String> {
    spec["fields"].as_array().map(|a| a.iter().filter_map(|f| f["key"].as_str().map(String::from)).collect()).unwrap_or_default()
}

fn kv(k: &str, v: &Value) -> String {
    match v {
        Value::Array(a) if a.len() > 1 && a.iter().all(|x| x.is_object()) => format!("{} = [\n{}\n]", bare(k), a.iter().map(|x| format!("  {},", val(x))).collect::<Vec<_>>().join("\n")),
        _ => format!("{} = {}", bare(k), val(v)),
    }
}

fn write_table(out: &mut Vec<String>, header: &str, d: &serde_json::Map<String, Value>, order: &[String], children: &[String]) {
    out.push(header.to_string());
    let mut done = std::collections::HashSet::new();
    let emit_kv = |out: &mut Vec<String>, k: &str, v: &Value| out.push(kv(k, v));
    for k in order {
        if let Some(v) = d.get(k) {
            done.insert(k.clone());
            if !children.contains(k) { emit_kv(out, k, v); }
        }
    }
    for (k, v) in d {
        if !done.contains(k) && !children.contains(k) { emit_kv(out, k, v); }
    }
    out.push(String::new());
}

pub fn emit(item: &Value, schema: &Value, comment: &str) -> String {
    let mut out: Vec<String> = comment.lines().map(|l| format!("# {}", l)).collect();
    let obj = match item.as_object() { Some(o) => o, None => return String::new() };
    if let Some(n) = obj.get("name") {
        out.push(format!("name = {}", val(n)));
        out.push(String::new());
    }
    let order: Vec<&str> = schema["order"].as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
    let tables = &schema["tables"];
    let mut known = std::collections::HashSet::new();
    for t in &order {
        known.insert(t.to_string());
        let data = match obj.get(*t) { Some(d) if !d.is_null() => d, _ => continue };
        let spec = &tables[*t];
        let mut ord = field_order(spec);
        let mut kids: Vec<String> = vec![];
        if let Some(c) = spec["children"].as_object() { for (k, v) in c { if v["inline"] == true { ord.push(k.clone()); } else { kids.push(k.clone()); } } }
        let write_one = |out: &mut Vec<String>, hdr: String, d: &serde_json::Map<String, Value>| {
            write_table(out, &hdr, d, &ord, &kids);
            for ck in &kids {
                if let Some(cv) = d.get(ck) {
                    let cspec = &spec["children"][ck];
                    let cord = field_order(cspec);
                    if let Some(arr) = cv.as_array() {
                        for ce in arr { if let Some(m) = ce.as_object() { write_table(out, &format!("[[{}.{}]]", t, ck), m, &cord, &[]); } }
                    } else if let Some(m) = cv.as_object() {
                        write_table(out, &format!("[{}.{}]", t, ck), m, &cord, &[]);
                    }
                }
            }
        };
        match data {
            Value::Array(a) => for e in a { if let Some(m) = e.as_object() { write_one(&mut out, format!("[[{}]]", t), m); } },
            Value::Object(m) => { if !m.is_empty() { write_one(&mut out, format!("[{}]", t), m); } }
            _ => {}
        }
    }
    // tables this schema does not know are kept so a loaded mod loses nothing
    for (t, data) in obj {
        if known.contains(t) || t == "name" { continue; }
        match data {
            Value::Array(a) => for e in a { if let Some(m) = e.as_object() { write_table(&mut out, &format!("[[{}]]", t), m, &[], &[]); } },
            Value::Object(m) => write_table(&mut out, &format!("[{}]", t), m, &[], &[]),
            _ => out.insert(0, format!("{} = {}", bare(t), val(data))),
        }
    }
    while out.last().map(|l| l.is_empty()).unwrap_or(false) { out.pop(); }
    out.join("\n") + "\n"
}

pub fn emit_mod(m: &Value, items: &[(String, String)]) -> String {
    let s = |k: &str, d: &str| m[k].as_str().unwrap_or(d).to_string();
    let mut o = vec![
        "format = 2".to_string(),
        format!("id = {}", val(&Value::String(s("id", "")))),
        format!("name = {}", val(&Value::String(s("name", &s("id", ""))))),
        format!("author = {}", val(&Value::String(s("author", "")))),
        format!("version = {}", m["version"].as_i64().unwrap_or(1)),
    ];
    // the oldest game build that can read the mod: the game writes it when a preview is published
    if let Some(n) = m["needs_build"].as_i64().filter(|n| *n > 0) { o.push(format!("needs_build = {}", n)); }
    o.push(String::new());
    for (i, f) in items {
        o.push("[[item]]".into());
        o.push(format!("id = {}", val(&Value::String(i.clone()))));
        o.push(format!("file = {}", val(&Value::String(f.clone()))));
        o.push(String::new());
    }
    for r in m["requires"].as_array().into_iter().flatten() {
        o.push("[[requires]]".into());
        o.push(format!("id = {}", val(&Value::String(r["id"].as_str().unwrap_or("").to_string()))));
        if let Some(v) = r["min_version"].as_i64() { o.push(format!("min_version = {}", v)); }
        o.push(String::new());
    }
    o.join("\n").trim_end().to_string() + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(path: &str) {
        let Ok(text) = std::fs::read_to_string(path) else { eprintln!("skip {}", path); return };
        let a: Value = serde_json::to_value(text.parse::<toml::Value>().unwrap()).unwrap();
        let schema: Value = serde_json::from_str(include_str!("../schema.json")).unwrap();
        let out = emit(&a, &schema, "test");
        let b: Value = serde_json::to_value(out.parse::<toml::Value>().unwrap_or_else(|e| panic!("{}: emitted toml does not parse: {}\n{}", path, e, out))).unwrap();
        assert_eq!(norm(&a), norm(&b), "{} changed through emit", path);
    }

    // numbers are written to 4 decimals; compare at that precision
    fn norm(v: &Value) -> Value {
        match v {
            Value::Number(n) => serde_json::json!((n.as_f64().unwrap() * 1e4).round() / 1e4),
            Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
            Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), norm(x))).collect()),
            x => x.clone(),
        }
    }

    #[test]
    fn real_items_survive() {
        for p in ["../../Ref/official/examples_f2/crawler_dozer/crawler_dozer.toml", "../../Ref/official/examples_f2/articulated_hauler/articulated_hauler.toml", "../../Ref/official/examples_f2/flatbed_truck/flatbed_truck.toml"] { roundtrip(p); }
    }
}

/// Write any JSON object as TOML in a plain, readable form (plain keys first, then tables, then arrays of tables). For files the item schema
/// does not describe, such as a rig file.
pub fn emit_plain(v: &Value, comment: &str) -> String {
    let mut out: Vec<String> = comment.lines().map(|l| format!("# {}", l)).collect();
    let Some(obj) = v.as_object() else { return String::new() };
    for (k, x) in obj { if !x.is_object() && !is_rows(x) { out.push(format!("{} = {}", bare(k), val(x))); } }
    out.push(String::new());
    fn table(out: &mut Vec<String>, header: &str, m: &serde_json::Map<String, Value>) {
        out.push(header.to_string());
        for (k, x) in m { if !x.is_object() && !is_rows(x) { out.push(kv(k, x)); } }
        for (k, x) in m { if let Some(sub) = x.as_object() { out.push(String::new()); table(out, &format!("{}.{}", header.trim_end_matches(']').trim_start_matches('['), k).pipe_brackets(), sub); } }
        out.push(String::new());
    }
    trait Pipe { fn pipe_brackets(self) -> String; }
    impl Pipe for String { fn pipe_brackets(self) -> String { format!("[{}]", self) } }
    for (k, x) in obj { if let Some(m) = x.as_object() { table(&mut out, &format!("[{}]", bare(k)), m); } }
    for (k, x) in obj {
        if is_rows(x) {
            for r in x.as_array().unwrap() {
                out.push(format!("[[{}]]", bare(k)));
                for (a, b) in r.as_object().unwrap() { out.push(kv(a, b)); }
                out.push(String::new());
            }
        }
    }
    while out.last().map(|l| l.is_empty()).unwrap_or(false) { out.pop(); }
    out.join("\n") + "\n"
}

fn is_rows(v: &Value) -> bool { v.as_array().map(|a| !a.is_empty() && a.iter().all(|x| x.is_object())).unwrap_or(false) }

#[cfg(test)]
mod needs_build_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn a_mod_that_needs_a_build_says_so_and_one_that_does_not_stays_as_it_was() {
        let items = vec![("a".to_string(), "a.toml".to_string())];
        let plain = emit_mod(&json!({"id": "m", "name": "M", "author": "me", "version": 3}), &items);
        assert!(!plain.contains("needs_build"), "{}", plain);
        let preview = emit_mod(&json!({"id": "m", "name": "M", "author": "me", "version": 3, "needs_build": 20263512248i64}), &items);
        assert!(preview.contains("version = 3\nneeds_build = 20263512248\n"), "{}", preview);
        let t: toml::Value = preview.parse().unwrap();
        assert_eq!(t["needs_build"].as_integer(), Some(20263512248));
    }
}
