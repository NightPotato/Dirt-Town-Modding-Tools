//! Text read out of a PDF with where each glyph stands on the page: enough to read a spec sheet's tables. It reads the objects (plain, and those
//! packed in object streams), Flate streams, the page tree and its inherited resources, a font's ToUnicode map (a simple font without one falls
//! back to its encoding), glyph widths and the text operators, Form XObjects included. Not images, other filters or encrypted files.
use std::collections::HashMap;
use std::io::Read;
use std::rc::Rc;

pub type Dict = HashMap<String, Obj>;

#[derive(Clone, Debug, PartialEq)]
pub enum Obj { Null, Bool(bool), Num(f64), Name(String), Str(Vec<u8>), Arr(Vec<Obj>), Dict(Dict), Ref(u32), Stream(Dict, Vec<u8>), Op(String) }

impl Obj {
    pub fn num(&self) -> Option<f64> { if let Obj::Num(n) = self { Some(*n) } else { None } }
    pub fn name(&self) -> Option<&str> { if let Obj::Name(n) = self { Some(n) } else { None } }
    pub fn dict(&self) -> Option<&Dict> { match self { Obj::Dict(d) | Obj::Stream(d, _) => Some(d), _ => None } }
}

fn is_ws(c: u8) -> bool { matches!(c, b' ' | b'\t' | b'\r' | b'\n' | b'\x0c' | 0) }
fn is_delim(c: u8) -> bool { matches!(c, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%') }

/// Values one after another, as a file's objects or a content stream's operands and operators (an operator comes back as Op).
struct Lex<'a> { b: &'a [u8], i: usize }

impl<'a> Lex<'a> {
    fn new(b: &'a [u8]) -> Self { Lex { b, i: 0 } }
    fn skip(&mut self) {
        loop {
            while self.i < self.b.len() && is_ws(self.b[self.i]) { self.i += 1; }
            if self.i < self.b.len() && self.b[self.i] == b'%' { while self.i < self.b.len() && self.b[self.i] != b'\n' && self.b[self.i] != b'\r' { self.i += 1; } } else { break; }
        }
    }
    fn word(&mut self) -> &'a [u8] {
        let s = self.i;
        while self.i < self.b.len() && !is_ws(self.b[self.i]) && !is_delim(self.b[self.i]) { self.i += 1; }
        &self.b[s..self.i]
    }
    fn int_word(w: &[u8]) -> bool { !w.is_empty() && w.iter().all(|c| c.is_ascii_digit()) }
    fn obj(&mut self) -> Option<Obj> { self.obj_at(0) }
    fn obj_at(&mut self, depth: usize) -> Option<Obj> {
        self.skip();
        if self.i >= self.b.len() || depth > 64 { return None; }
        let c = self.b[self.i];
        match c {
            b'/' => {
                self.i += 1;
                let w = self.word();
                let mut s = Vec::with_capacity(w.len());
                let mut k = 0;
                while k < w.len() {
                    if w[k] == b'#' && k + 2 < w.len() { if let Ok(h) = u8::from_str_radix(std::str::from_utf8(&w[k + 1..k + 3]).unwrap_or(""), 16) { s.push(h); k += 3; continue; } }
                    s.push(w[k]); k += 1;
                }
                Some(Obj::Name(String::from_utf8_lossy(&s).into_owned()))
            }
            b'(' => { self.i += 1; Some(Obj::Str(self.literal())) }
            b'<' if self.b.get(self.i + 1) == Some(&b'<') => {
                self.i += 2;
                let mut d = Dict::new();
                loop {
                    self.skip();
                    if self.i >= self.b.len() { break; }
                    if self.b[self.i..].starts_with(b">>") { self.i += 2; break; }
                    match self.obj_at(depth + 1)? {
                        Obj::Name(k) => { let v = self.obj_at(depth + 1)?; d.insert(k, v); }
                        _ => {}
                    }
                }
                Some(Obj::Dict(d))
            }
            b'<' => {
                self.i += 1;
                let mut hex = Vec::new();
                while self.i < self.b.len() && self.b[self.i] != b'>' { let h = self.b[self.i]; if h.is_ascii_hexdigit() { hex.push(h); } self.i += 1; }
                self.i += 1;
                if hex.len() % 2 == 1 { hex.push(b'0'); }
                Some(Obj::Str(hex.chunks(2).map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap()).collect()))
            }
            b'[' => {
                self.i += 1;
                let mut a = Vec::new();
                loop {
                    self.skip();
                    if self.i >= self.b.len() { break; }
                    if self.b[self.i] == b']' { self.i += 1; break; }
                    a.push(self.obj_at(depth + 1)?);
                }
                Some(Obj::Arr(a))
            }
            b']' | b'>' | b')' | b'{' | b'}' => { self.i += 1; Some(Obj::Op((c as char).to_string())) }
            _ => {
                let w = self.word();
                if w.is_empty() { self.i += 1; return Some(Obj::Op((c as char).to_string())); }
                let s = std::str::from_utf8(w).unwrap_or("");
                if matches!(w[0], b'0'..=b'9' | b'+' | b'-' | b'.') {
                    if let Ok(n) = s.parse::<f64>() {
                        // an integer may start a reference: N G R
                        if Self::int_word(w) {
                            let save = self.i;
                            self.skip();
                            if Self::int_word(self.word()) {
                                self.skip();
                                if self.b.get(self.i) == Some(&b'R') && self.b.get(self.i + 1).map_or(true, |c| is_ws(*c) || is_delim(*c)) { self.i += 1; return Some(Obj::Ref(n as u32)); }
                            }
                            self.i = save;
                        }
                        return Some(Obj::Num(n));
                    }
                }
                Some(match s { "true" => Obj::Bool(true), "false" => Obj::Bool(false), "null" => Obj::Null, _ => Obj::Op(s.to_string()) })
            }
        }
    }
    fn literal(&mut self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut depth = 1;
        while self.i < self.b.len() {
            let c = self.b[self.i];
            self.i += 1;
            match c {
                b'\\' => {
                    let Some(&e) = self.b.get(self.i) else { break };
                    self.i += 1;
                    match e {
                        b'n' => out.push(b'\n'), b'r' => out.push(b'\r'), b't' => out.push(b'\t'), b'b' => out.push(8), b'f' => out.push(12),
                        b'\r' => { if self.b.get(self.i) == Some(&b'\n') { self.i += 1; } }
                        b'\n' => {}
                        b'0'..=b'7' => {
                            let mut v = (e - b'0') as u32;
                            for _ in 0..2 { match self.b.get(self.i) { Some(d @ b'0'..=b'7') => { v = v * 8 + (d - b'0') as u32; self.i += 1; } _ => break } }
                            out.push(v as u8);
                        }
                        _ => out.push(e),
                    }
                }
                b'(' => { depth += 1; out.push(c); }
                b')' => { depth -= 1; if depth == 0 { break; } out.push(c); }
                _ => out.push(c),
            }
        }
        out
    }
}

fn find(b: &[u8], pat: &[u8], from: usize) -> Option<usize> {
    if from >= b.len() || pat.is_empty() { return None; }
    b[from..].windows(pat.len()).position(|w| w == pat).map(|p| p + from)
}

/// A PDF's objects by number (the generation is not kept: the newest plain object wins, then those in object streams).
pub struct Doc { objs: HashMap<u32, Obj> }

impl Doc {
    pub fn parse(b: &[u8]) -> Result<Doc, String> {
        let head = find(&b[..b.len().min(1024)], b"%PDF", 0).ok_or("not a PDF file")?;
        let mut objs: HashMap<u32, Obj> = HashMap::new();
        let mut i = head;
        while let Some(pos) = find(b, b"obj", i) {
            i = pos + 3;
            if b.get(pos + 3).map_or(false, |c| !is_ws(*c) && !is_delim(*c)) { continue; }
            // "N G obj": walk back over the generation and the number
            let mut k = pos;
            let back_ws = |k: &mut usize| { let s = *k; while *k > 0 && is_ws(b[*k - 1]) { *k -= 1; } *k < s };
            let back_int = |k: &mut usize| { let s = *k; while *k > 0 && b[*k - 1].is_ascii_digit() { *k -= 1; } *k < s };
            if !back_ws(&mut k) { continue; }
            let gen_end = k;
            if !back_int(&mut k) || gen_end - k > 5 { continue; }
            if !back_ws(&mut k) { continue; }
            let num_end = k;
            if !back_int(&mut k) || num_end - k > 10 { continue; }
            if k > 0 && !is_ws(b[k - 1]) && !is_delim(b[k - 1]) { continue; }
            let Ok(num) = std::str::from_utf8(&b[k..num_end]).unwrap_or("x").parse::<u32>() else { continue };
            let mut lx = Lex { b, i: pos + 3 };
            let Some(v) = lx.obj() else { break };
            let after = lx.i;
            lx.skip();
            if let (Obj::Dict(d), true) = (&v, b[lx.i..].starts_with(b"stream")) {
                let mut s = lx.i + 6;
                if b.get(s) == Some(&b'\r') { s += 1; }
                if b.get(s) == Some(&b'\n') { s += 1; }
                let len = match d.get("Length") { Some(Obj::Num(n)) => Some(*n as usize), Some(Obj::Ref(r)) => objs.get(r).and_then(|o| o.num()).map(|n| n as usize), _ => None };
                let end = match len {
                    Some(n) if s + n <= b.len() && { let mut j = s + n; while j < b.len() && is_ws(b[j]) { j += 1; } b[j..].starts_with(b"endstream") } => s + n,
                    _ => { let e = find(b, b"endstream", s).unwrap_or(b.len()); let mut e2 = e; if e2 > s && b[e2 - 1] == b'\n' { e2 -= 1; } if e2 > s && b[e2 - 1] == b'\r' { e2 -= 1; } e2 }
                };
                objs.insert(num, Obj::Stream(d.clone(), b[s..end].to_vec()));
                i = find(b, b"endstream", end).map_or(end, |e| e + 9);
            } else {
                objs.insert(num, v);
                i = after;
            }
        }
        if objs.is_empty() { return Err("no objects in the PDF".into()); }
        let mut doc = Doc { objs };
        // objects packed in object streams
        let streams: Vec<u32> = doc.objs.iter().filter(|(_, o)| o.dict().and_then(|d| d.get("Type")).and_then(Obj::name) == Some("ObjStm")).map(|(k, _)| *k).collect();
        let mut packed = HashMap::new();
        for s in streams {
            let o = doc.objs[&s].clone();
            let d = o.dict().unwrap();
            let (n, first) = (doc.num(d.get("N")).unwrap_or(0.0) as usize, doc.num(d.get("First")).unwrap_or(0.0) as usize);
            let Some(data) = doc.data(&o) else { continue };
            let mut lx = Lex::new(&data);
            let mut heads = Vec::new();
            for _ in 0..n { match (lx.obj(), lx.obj()) { (Some(Obj::Num(a)), Some(Obj::Num(b))) => heads.push((a as u32, b as usize)), _ => break } }
            for (num, off) in heads {
                if first + off >= data.len() { continue; }
                let mut l2 = Lex { b: &data, i: first + off };
                if let Some(v) = l2.obj() { packed.insert(num, v); }
            }
        }
        for (k, v) in packed { doc.objs.entry(k).or_insert(v); }
        Ok(doc)
    }
    /// An object with references followed.
    pub fn get<'a>(&'a self, o: &'a Obj) -> &'a Obj {
        let mut o = o;
        for _ in 0..16 { match o { Obj::Ref(r) => match self.objs.get(r) { Some(x) => o = x, None => return &Obj::Null }, _ => return o } }
        &Obj::Null
    }
    fn at<'a>(&'a self, d: &'a Dict, k: &str) -> &'a Obj { d.get(k).map_or(&Obj::Null, |o| self.get(o)) }
    fn num(&self, o: Option<&Obj>) -> Option<f64> { o.map(|o| self.get(o)).and_then(Obj::num) }
    /// A stream's data, its filters undone (Flate only; None for others).
    pub fn data(&self, o: &Obj) -> Option<Vec<u8>> {
        let Obj::Stream(d, raw) = self.get(o) else { return None };
        let filters: Vec<String> = match self.at(d, "Filter") { Obj::Name(n) => vec![n.clone()], Obj::Arr(a) => a.iter().filter_map(|f| self.get(f).name().map(String::from)).collect(), _ => vec![] };
        let mut buf = raw.clone();
        for f in filters {
            match f.as_str() {
                "FlateDecode" | "Fl" => {
                    let mut out = Vec::new();
                    let _ = flate2::read::ZlibDecoder::new(&buf[..]).read_to_end(&mut out);
                    if out.is_empty() { let _ = flate2::read::DeflateDecoder::new(&buf[..]).read_to_end(&mut out); }
                    buf = out;
                }
                _ => return None,
            }
        }
        Some(buf)
    }
    /// The pages in order, each with its resources (inherited from the tree where the page has none).
    fn pages(&self) -> Vec<(Dict, Dict)> {
        let mut out = Vec::new();
        let root = self.objs.values().filter_map(|o| o.dict()).find(|d| self.at(d, "Type").name() == Some("Catalog") && d.contains_key("Pages"));
        if let Some(cat) = root { self.walk(self.at(cat, "Pages"), &Dict::new(), &mut out, 0); }
        if out.is_empty() {
            let mut nums: Vec<&u32> = self.objs.keys().collect();
            nums.sort();
            for n in nums { if let Some(d) = self.objs[n].dict() { if self.at(d, "Type").name() == Some("Page") { out.push((d.clone(), self.at(d, "Resources").dict().cloned().unwrap_or_default())); } } }
        }
        out
    }
    fn walk(&self, node: &Obj, res: &Dict, out: &mut Vec<(Dict, Dict)>, depth: usize) {
        let Some(d) = node.dict() else { return };
        if depth > 32 { return; }
        let res = self.at(d, "Resources").dict().cloned().unwrap_or_else(|| res.clone());
        match self.at(d, "Kids") { Obj::Arr(k) => for kid in k { self.walk(self.get(kid), &res, out, depth + 1) }, _ => out.push((d.clone(), res)) }
    }
}

// ---- fonts

struct Font { bytes: usize, uni: HashMap<u32, String>, w: HashMap<u32, f64>, dw: f64, enc: Vec<Option<char>> }

impl Font {
    fn width(&self, code: u32) -> f64 { self.w.get(&code).copied().unwrap_or(self.dw) }
    fn text(&self, code: u32) -> String {
        if let Some(s) = self.uni.get(&code) { return s.clone(); }
        if self.bytes == 1 { if let Some(Some(c)) = self.enc.get(code as usize) { return c.to_string(); } }
        "\u{fffd}".into()
    }
}

/// cp1252 over 0x80 to 0x9F; the rest of WinAnsi is Latin-1.
const WIN: [u16; 32] = [0x20AC, 0, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0, 0x017D, 0, 0, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0, 0x017E, 0x0178];
fn win_ansi() -> Vec<Option<char>> {
    (0..256u32).map(|c| if (0x80..0xA0).contains(&c) { char::from_u32(WIN[(c - 0x80) as usize] as u32).filter(|_| WIN[(c - 0x80) as usize] != 0) } else if c >= 32 { char::from_u32(c) } else { None }).collect()
}
/// A glyph name of an encoding's Differences.
fn glyph(n: &str) -> Option<char> {
    if n.chars().count() == 1 { return n.chars().next(); }
    if let Some(h) = n.strip_prefix("uni").filter(|h| h.len() == 4) { return u32::from_str_radix(h, 16).ok().and_then(char::from_u32); }
    const T: &[(&str, char)] = &[("space", ' '), ("exclam", '!'), ("quotedbl", '"'), ("numbersign", '#'), ("dollar", '$'), ("percent", '%'), ("ampersand", '&'), ("quotesingle", '\''),
        ("parenleft", '('), ("parenright", ')'), ("asterisk", '*'), ("plus", '+'), ("comma", ','), ("hyphen", '-'), ("period", '.'), ("slash", '/'), ("zero", '0'), ("one", '1'), ("two", '2'),
        ("three", '3'), ("four", '4'), ("five", '5'), ("six", '6'), ("seven", '7'), ("eight", '8'), ("nine", '9'), ("colon", ':'), ("semicolon", ';'), ("less", '<'), ("equal", '='), ("greater", '>'),
        ("question", '?'), ("at", '@'), ("bracketleft", '['), ("backslash", '\\'), ("bracketright", ']'), ("underscore", '_'), ("braceleft", '{'), ("bar", '|'), ("braceright", '}'),
        ("endash", '\u{2013}'), ("emdash", '\u{2014}'), ("quoteleft", '\u{2018}'), ("quoteright", '\u{2019}'), ("quotedblleft", '\u{201C}'), ("quotedblright", '\u{201D}'), ("bullet", '\u{2022}'),
        ("degree", '\u{B0}'), ("plusminus", '\u{B1}'), ("multiply", '\u{D7}'), ("periodcentered", '\u{B7}'), ("minus", '\u{2212}'), ("nbspace", ' '), ("mu", '\u{B5}')];
    T.iter().find(|(k, _)| *k == n).map(|(_, c)| *c)
}

fn be(b: &[u8]) -> u32 { b.iter().fold(0u32, |a, x| (a << 8) | *x as u32) }

/// A ToUnicode CMap: code to text, and how many bytes a code takes (0 when it does not say).
fn cmap(data: &[u8]) -> (HashMap<u32, String>, usize) {
    let mut map = HashMap::new();
    let mut bytes = 0;
    let mut lx = Lex::new(data);
    let mut st: Vec<Obj> = Vec::new();
    let utf16 = |b: &[u8]| -> Vec<u16> { b.chunks(2).map(|p| if p.len() == 2 { u16::from_be_bytes([p[0], p[1]]) } else { p[0] as u16 }).collect() };
    while let Some(o) = lx.obj() {
        let Obj::Op(op) = o else { st.push(o); continue };
        match op.as_str() {
            "endcodespacerange" => { if let Some(Obj::Str(s)) = st.iter().find(|o| matches!(o, Obj::Str(_))) { bytes = s.len(); } }
            "endbfchar" => for p in st.chunks(2) {
                if let [Obj::Str(src), dst] = p {
                    let t = match dst { Obj::Str(d) => String::from_utf16_lossy(&utf16(d)), Obj::Name(n) => glyph(n).map(String::from).unwrap_or_default(), _ => continue };
                    map.insert(be(src), t);
                }
            },
            "endbfrange" => for p in st.chunks(3) {
                if let [Obj::Str(lo), Obj::Str(hi), dst] = p {
                    let (lo, hi) = (be(lo), be(hi));
                    if hi < lo || hi - lo > 65535 { continue; }
                    for (k, code) in (lo..=hi).enumerate() {
                        let t = match dst {
                            Obj::Str(d) => { let mut u = utf16(d); if let Some(l) = u.last_mut() { *l = l.wrapping_add(k as u16); } String::from_utf16_lossy(&u) }
                            Obj::Arr(a) => match a.get(k) { Some(Obj::Str(d)) => String::from_utf16_lossy(&utf16(d)), _ => continue },
                            _ => continue,
                        };
                        map.insert(code, t);
                    }
                }
            },
            _ => {}
        }
        st.clear();
    }
    (map, bytes)
}

impl Doc {
    fn font(&self, fo: &Obj) -> Font {
        let d = self.get(fo).dict().cloned().unwrap_or_default();
        let sub = self.at(&d, "Subtype").name().unwrap_or("").to_string();
        let (uni, cbytes) = self.data(self.at(&d, "ToUnicode")).map(|b| cmap(&b)).unwrap_or_default();
        let mut f = Font { bytes: 1, uni, w: HashMap::new(), dw: 500.0, enc: win_ansi() };
        if sub == "Type0" {
            f.bytes = if cbytes == 1 { 1 } else { 2 };
            if let Obj::Arr(ds) = self.at(&d, "DescendantFonts") {
                if let Some(cd) = ds.first().and_then(|x| self.get(x).dict()) {
                    f.dw = self.num(cd.get("DW")).unwrap_or(1000.0);
                    if let Obj::Arr(w) = self.at(cd, "W") {
                        let mut k = 0;
                        while k < w.len() {
                            let Some(c0) = self.get(&w[k]).num() else { break };
                            match w.get(k + 1).map(|x| self.get(x)) {
                                Some(Obj::Arr(ws)) => { for (j, x) in ws.iter().enumerate() { if let Some(v) = self.get(x).num() { f.w.insert(c0 as u32 + j as u32, v); } } k += 2; }
                                Some(Obj::Num(c1)) => { let v = w.get(k + 2).and_then(|x| self.get(x).num()).unwrap_or(f.dw); for c in c0 as u32..=(*c1 as u32).min(c0 as u32 + 65535) { f.w.insert(c, v); } k += 3; }
                                _ => break,
                            }
                        }
                    }
                }
            }
        } else {
            let first = self.num(d.get("FirstChar")).unwrap_or(0.0) as u32;
            if let Obj::Arr(w) = self.at(&d, "Widths") { for (j, x) in w.iter().enumerate() { if let Some(v) = self.get(x).num() { f.w.insert(first + j as u32, v); } } }
            if let Obj::Dict(e) = self.at(&d, "Encoding") {
                if let Obj::Arr(diff) = self.at(e, "Differences") {
                    let mut code = 0usize;
                    for x in diff { match self.get(x) { Obj::Num(n) => code = *n as usize, Obj::Name(n) => { if code < 256 { if let Some(c) = glyph(n) { f.enc[code] = Some(c); } } code += 1; } _ => {} } }
                }
            }
        }
        f
    }
}

// ---- the page's text

/// One glyph: where its origin stands (points, y up), how wide it is, its size, and the text it stands for.
#[derive(Clone, Debug)]
pub struct Glyph { pub x: f64, pub y: f64, pub w: f64, pub size: f64, pub text: String }

type M = [f64; 6];
const ID: M = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
fn mul(a: &M, b: &M) -> M { [a[0] * b[0] + a[1] * b[2], a[0] * b[1] + a[1] * b[3], a[2] * b[0] + a[3] * b[2], a[2] * b[1] + a[3] * b[3], a[4] * b[0] + a[5] * b[2] + b[4], a[4] * b[1] + a[5] * b[3] + b[5]] }
fn tr(x: f64, y: f64) -> M { [1.0, 0.0, 0.0, 1.0, x, y] }

#[derive(Clone)]
struct Gs { ctm: M, tc: f64, tw: f64, th: f64, tl: f64, ts: f64, font: Option<Rc<Font>>, size: f64 }

impl Doc {
    fn run(&self, data: &[u8], res: &Dict, gs0: &Gs, fonts: &mut HashMap<String, Rc<Font>>, out: &mut Vec<Glyph>, depth: usize) {
        let mut gs = gs0.clone();
        let mut stack: Vec<Gs> = Vec::new();
        let (mut tm, mut tlm) = (ID, ID);
        let mut ops: Vec<Obj> = Vec::new();
        let mut lx = Lex::new(data);
        let n = |ops: &[Obj], k: usize| -> f64 { ops.len().checked_sub(k).and_then(|i| ops.get(i)).and_then(Obj::num).unwrap_or(0.0) };
        while let Some(o) = lx.obj() {
            let Obj::Op(op) = o else { ops.push(o); continue };
            match op.as_str() {
                "q" => stack.push(gs.clone()),
                "Q" => { if let Some(g) = stack.pop() { gs = g; } }
                "cm" if ops.len() >= 6 => { let m = [n(&ops, 6), n(&ops, 5), n(&ops, 4), n(&ops, 3), n(&ops, 2), n(&ops, 1)]; gs.ctm = mul(&m, &gs.ctm); }
                "BT" => { tm = ID; tlm = ID; }
                "Tf" => {
                    gs.size = n(&ops, 1);
                    if let Some(name) = ops.len().checked_sub(2).and_then(|i| ops[i].name()) {
                        let fo = self.at(self.at(res, "Font").dict().unwrap_or(&Dict::new()), name).clone();
                        let key = match res.get("Font").and_then(|f| self.get(f).dict()).and_then(|f| f.get(name)) { Some(Obj::Ref(r)) => format!("#{}", r), _ => format!("{}@{:p}", name, res) };
                        gs.font = Some(fonts.entry(key).or_insert_with(|| Rc::new(self.font(&fo))).clone());
                    }
                }
                "Tc" => gs.tc = n(&ops, 1), "Tw" => gs.tw = n(&ops, 1), "Tz" => gs.th = n(&ops, 1) / 100.0, "TL" => gs.tl = n(&ops, 1), "Ts" => gs.ts = n(&ops, 1),
                "Td" => { tlm = mul(&tr(n(&ops, 2), n(&ops, 1)), &tlm); tm = tlm; }
                "TD" => { gs.tl = -n(&ops, 1); tlm = mul(&tr(n(&ops, 2), n(&ops, 1)), &tlm); tm = tlm; }
                "Tm" if ops.len() >= 6 => { tlm = [n(&ops, 6), n(&ops, 5), n(&ops, 4), n(&ops, 3), n(&ops, 2), n(&ops, 1)]; tm = tlm; }
                "T*" => { tlm = mul(&tr(0.0, -gs.tl), &tlm); tm = tlm; }
                "Tj" | "'" | "\"" => {
                    if op == "\"" { gs.tw = n(&ops, 3); gs.tc = n(&ops, 2); }
                    if op != "Tj" { tlm = mul(&tr(0.0, -gs.tl), &tlm); tm = tlm; }
                    if let Some(Obj::Str(s)) = ops.last() { show(&gs, &mut tm, s, out); }
                }
                "TJ" => {
                    if let Some(Obj::Arr(a)) = ops.last() {
                        for el in a { match el { Obj::Str(s) => show(&gs, &mut tm, s, out), Obj::Num(k) => tm = mul(&tr(-k / 1000.0 * gs.size * gs.th, 0.0), &tm), _ => {} } }
                    }
                }
                "Do" if depth < 8 => {
                    if let Some(name) = ops.last().and_then(Obj::name) {
                        let xo = self.at(self.at(res, "XObject").dict().unwrap_or(&Dict::new()), name).clone();
                        if let Obj::Stream(d, _) = &xo {
                            if self.at(d, "Subtype").name() == Some("Form") {
                                let m: M = match self.at(d, "Matrix") { Obj::Arr(a) if a.len() == 6 => { let v: Vec<f64> = a.iter().map(|x| self.get(x).num().unwrap_or(0.0)).collect(); [v[0], v[1], v[2], v[3], v[4], v[5]] } _ => ID };
                                let mut g2 = gs.clone();
                                g2.ctm = mul(&m, &gs.ctm);
                                let r2 = self.at(d, "Resources").dict().cloned().unwrap_or_else(|| res.clone());
                                if let Some(data) = self.data(&xo) { self.run(&data, &r2, &g2, fonts, out, depth + 1); }
                            }
                        }
                    }
                }
                // an inline image: skip its data to the EI that ends it
                "ID" => {
                    let mut j = lx.i + 1;
                    while let Some(e) = find(data, b"EI", j) { if e > 0 && is_ws(data[e - 1]) && data.get(e + 2).map_or(true, |c| is_ws(*c)) { j = e + 2; break; } j = e + 2; }
                    lx.i = j.min(data.len());
                }
                _ => {}
            }
            ops.clear();
        }
    }
}

fn show(gs: &Gs, tm: &mut M, s: &[u8], out: &mut Vec<Glyph>) {
    let Some(f) = &gs.font else { return };
    let mut k = 0;
    while k + f.bytes <= s.len() {
        let code = be(&s[k..k + f.bytes]);
        k += f.bytes;
        let w0 = f.width(code) / 1000.0;
        let trm = mul(&mul(&[gs.size * gs.th, 0.0, 0.0, gs.size, 0.0, gs.ts], tm), &gs.ctm);
        let adv = (w0 * gs.size + gs.tc + if f.bytes == 1 && code == 32 { gs.tw } else { 0.0 }) * gs.th;
        // level text only: a turned label (a drawing's dimension) is no part of a table
        if trm[1].abs() < 0.05 * trm[0].abs() && trm[0] > 0.0 {
            out.push(Glyph { x: trm[4], y: trm[5], w: w0 * trm[0], size: trm[3].abs(), text: f.text(code) });
        }
        *tm = mul(&tr(adv, 0.0), tm);
    }
}

/// Each page's glyphs, in the order the page draws them.
pub fn glyphs(bytes: &[u8]) -> Result<Vec<Vec<Glyph>>, String> {
    let doc = Doc::parse(bytes)?;
    if find(bytes, b"/Encrypt", 0).is_some() { return Err("the PDF is encrypted".into()); }
    let pages = doc.pages();
    if pages.is_empty() { return Err("the PDF has no pages".into()); }
    let mut fonts = HashMap::new();
    let mut out = Vec::new();
    for (page, res) in pages {
        let data: Vec<u8> = match doc.at(&page, "Contents") {
            Obj::Arr(a) => a.iter().filter_map(|c| doc.data(c)).flat_map(|mut d| { d.push(b'\n'); d }).collect(),
            c @ Obj::Stream(..) => doc.data(c).unwrap_or_default(),
            _ => vec![],
        };
        let mut g = Vec::new();
        let gs = Gs { ctm: ID, tc: 0.0, tw: 0.0, th: 1.0, tl: 0.0, ts: 0.0, font: None, size: 0.0 };
        doc.run(&data, &res, &gs, &mut fonts, &mut g, 0);
        out.push(g);
    }
    Ok(out)
}

/// A word: its glyphs run together, where it starts and ends.
#[derive(Clone, Debug)]
pub struct Word { pub x0: f64, pub x1: f64, pub size: f64, pub text: String }

/// A line of words at one height, left to right.
#[derive(Clone, Debug)]
pub struct Line { pub y: f64, pub words: Vec<Word> }

impl Line {
    /// The line's words as it reads.
    pub fn text(&self) -> String { self.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ") }
}

/// The glyphs set out in lines, top to bottom: glyphs within a third of their size in height share a line, and a space or a gap of a fifth
/// of their size ends a word.
pub fn lines(gl: &[Glyph]) -> Vec<Line> {
    let mut g: Vec<&Glyph> = gl.iter().filter(|g| g.size > 0.5).collect();
    g.sort_by(|a, b| b.y.partial_cmp(&a.y).unwrap_or(std::cmp::Ordering::Equal));
    let mut rows: Vec<Vec<&Glyph>> = Vec::new();
    for x in g {
        match rows.last_mut() { Some(r) if (r[0].y - x.y).abs() < 0.33 * r[0].size.max(x.size) => r.push(x), _ => rows.push(vec![x]) }
    }
    rows.into_iter().map(|mut r| {
        r.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
        let y = r.iter().map(|g| g.y).sum::<f64>() / r.len() as f64;
        let mut words: Vec<Word> = Vec::new();
        let mut cur: Option<Word> = None;
        for gph in r {
            let blank = gph.text.trim().is_empty();
            let gap = cur.as_ref().map_or(false, |w| gph.x - w.x1 > 0.2 * w.size.max(gph.size) || gph.x < w.x0 - 0.5 * gph.size);
            if blank || gap { if let Some(w) = cur.take() { words.push(w); } }
            if blank { continue; }
            match &mut cur {
                Some(w) => { w.text.push_str(&gph.text); w.x1 = w.x1.max(gph.x + gph.w); }
                None => cur = Some(Word { x0: gph.x, x1: gph.x + gph.w, size: gph.size, text: gph.text.clone() }),
            }
        }
        if let Some(w) = cur { words.push(w); }
        Line { y, words }
    }).filter(|l| !l.words.is_empty()).collect()
}

/// Each page's lines.
pub fn read(bytes: &[u8]) -> Result<Vec<Vec<Line>>, String> { Ok(glyphs(bytes)?.iter().map(|g| lines(g)).collect()) }

/// A small PDF for tests: each page's text items (x, y, size, text), in a Type0 font whose ToUnicode maps codes to themselves, the contents
/// Flate-packed (the first page's length an indirect object) and the font packed in an object stream, as a word processor writes them.
#[cfg(test)]
pub(crate) fn test_pdf(pages: &[Vec<(f64, f64, f64, &str)>]) -> Vec<u8> {
    use std::io::Write;
    let z = |b: &[u8]| { let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default()); e.write_all(b).unwrap(); e.finish().unwrap() };
    let hex = |t: &str| t.encode_utf16().map(|u| format!("{:04X}", u)).collect::<String>();
    let mut objs: Vec<(u32, Vec<u8>)> = Vec::new();
    let n = pages.len() as u32;
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 10 + 2 * i)).collect();
    objs.push((1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()));
    objs.push((2, format!("<< /Type /Pages /Kids [{}] /Count {} /Resources << /Font << /F1 5 0 R >> >> >>", kids.join(" "), n).into_bytes()));
    for (i, items) in pages.iter().enumerate() {
        let mut c = String::from("q 1 0 0 1 0 0 cm\n");
        for (k, (x, y, size, t)) in items.iter().enumerate() {
            // the odd item kerned through TJ after a Td, the rest placed with Tm
            if k % 5 == 4 && t.chars().count() > 1 { let (a, b) = t.split_at(t.chars().next().unwrap().len_utf8()); c.push_str(&format!("BT /F1 {} Tf {} {} Td [<{}> 0 <{}>] TJ ET\n", size, x, y, hex(a), hex(b))); }
            else { c.push_str(&format!("BT /F1 {} Tf 1 0 0 1 {} {} Tm <{}> Tj ET\n", size, x, y, hex(t))); }
        }
        c.push_str("Q\n");
        let data = z(c.as_bytes());
        let (page, content) = (10 + 2 * i as u32, 11 + 2 * i as u32);
        objs.push((page, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents {} 0 R >>", content).into_bytes()));
        let len = if i == 0 { "99 0 R".to_string() } else { data.len().to_string() };
        if i == 0 { objs.push((99, data.len().to_string().into_bytes())); }
        let mut o = format!("<< /Length {} /Filter /FlateDecode >>\nstream\r\n", len).into_bytes();
        o.extend(&data);
        o.extend(b"\r\nendstream");
        objs.push((content, o));
    }
    let cmap = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n1 begincodespacerange <0000> <FFFF> endcodespacerange\n2 beginbfrange <0020> <007E> <0020>\n<25A0> <25A1> [<25A0> <25A1>] endbfrange\n1 beginbfchar <00B1> <00B1> endbfchar\nendcmap CMapName currentdict /CMap defineresource pop end end";
    let mut tu = format!("<< /Length {} >>\nstream\n", cmap.len()).into_bytes();
    tu.extend(cmap.as_bytes());
    tu.extend(b"\nendstream");
    objs.push((7, tu));
    let (o5, o6) = ("<< /Type /Font /Subtype /Type0 /BaseFont /Test /Encoding /Identity-H /DescendantFonts [6 0 R] /ToUnicode 7 0 R >>", "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Test /DW 500 /W [32 [278] 48 57 556] >>");
    let head = format!("5 0 6 {} ", o5.len() + 1);
    let body = format!("{}{}\n{}", head, o5, o6);
    let packed = z(body.as_bytes());
    let mut os = format!("<< /Type /ObjStm /N 2 /First {} /Length {} /Filter /FlateDecode >>\nstream\n", head.len(), packed.len()).into_bytes();
    os.extend(&packed);
    os.extend(b"\nendstream");
    objs.push((9, os));
    let mut out = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    for (k, o) in objs { out.extend(format!("{} 0 obj\n", k).as_bytes()); out.extend(o); out.extend(b"\nendobj\n"); }
    out.extend(b"trailer\n<< /Root 1 0 R >>\nstartxref\n0\n%%EOF\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_read_with_where_it_stands_through_packed_fonts_and_streams() {
        let pdf = test_pdf(&[vec![(40.0, 700.0, 10.0, "Front Axle"), (200.0, 700.0, 10.0, "5425"), (250.0, 700.5, 10.0, "6500"), (40.0, 686.0, 10.0, "■ D13 Engine"), (300.0, 686.0, 10.0, "±3%")],
                             vec![(40.0, 500.0, 8.0, "second page")]]);
        let pages = read(&pdf).unwrap();
        assert_eq!(pages.len(), 2);
        let l = &pages[0];
        assert_eq!(l.len(), 2, "{:?}", l);
        assert_eq!(l[0].text(), "Front Axle 5425 6500", "glyphs half a point apart share a line");
        let w = l[0].words.iter().find(|w| w.text == "5425").unwrap();
        // four digits of 556/1000 at 10 points
        assert!((w.x0 - 200.0).abs() < 0.01 && (w.x1 - 222.24).abs() < 0.01, "{:?}", w);
        assert_eq!(l[1].text(), "■ D13 Engine ±3%", "kerned through TJ, mapped through ToUnicode");
        assert_eq!(pages[1][0].text(), "second page");
    }

    #[test]
    fn what_is_not_a_pdf_is_refused() {
        assert!(read(b"<html>not a sheet</html>").is_err());
    }
}
