//! Luau colouring for the script editor: keywords, strings, comments, numbers, and the names the game's scripts call.
use super::theme::*;
use eframe::egui::{self, text::LayoutJob, Color32, FontId, TextFormat};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tok { Plain, Keyword, Str, Comment, Number, Builtin }

const KEYWORDS: &[&str] = &["and", "break", "continue", "do", "else", "elseif", "end", "false", "for", "function", "if", "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while"];
const BUILTINS: &[&str] = &["machine", "tune", "math", "string", "table", "print", "pairs", "ipairs", "type", "tostring", "tonumber", "select", "vec3", "step", "render", "cab"];

fn ident_char(c: char) -> bool { c.is_alphanumeric() || c == '_' }

/// Split source into (byte range, kind) pieces that cover all of it, in order.
pub fn tokens(src: &str) -> Vec<(std::ops::Range<usize>, Tok)> {
    let b = src.as_bytes();
    let mut out: Vec<(std::ops::Range<usize>, Tok)> = vec![];
    let mut push = |s: usize, e: usize, t: Tok| { if e > s { out.push((s..e, t)); } };
    let mut i = 0;
    while i < b.len() {
        let c = b[i] as char;
        if src[i..].starts_with("--") {
            // a long comment --[[ ... ]] (or --[=[ ... ]=]) or a line comment
            let rest = &src[i + 2..];
            let level = if rest.starts_with('[') { rest[1..].chars().take_while(|c| *c == '=').count() } else { usize::MAX };
            if level != usize::MAX && rest[1 + level..].starts_with('[') {
                let close = format!("]{}]", "=".repeat(level));
                let end = src[i..].find(&close).map_or(src.len(), |p| i + p + close.len());
                push(i, end, Tok::Comment); i = end;
            } else { let end = src[i..].find('\n').map_or(src.len(), |p| i + p); push(i, end, Tok::Comment); i = end; }
        } else if c == '"' || c == '\'' {
            let mut j = i + 1;
            while j < b.len() && b[j] as char != c && b[j] != b'\n' { if b[j] == b'\\' { j += 1; } j += 1; }
            let end = if j < b.len() && b[j] as char == c { j + 1 } else { j.min(b.len()) };
            push(i, end, Tok::Str); i = end;
        } else if c.is_ascii_digit() || (c == '.' && i + 1 < b.len() && (b[i + 1] as char).is_ascii_digit()) {
            let mut j = i + 1;
            while j < b.len() && ((b[j] as char).is_ascii_alphanumeric() || b[j] == b'.' || b[j] == b'_') { j += 1; }
            push(i, j, Tok::Number); i = j;
        } else if c.is_alphabetic() || c == '_' {
            let mut j = i;
            while j < src.len() { let ch = src[j..].chars().next().unwrap(); if ident_char(ch) { j += ch.len_utf8(); } else { break; } }
            let w = &src[i..j];
            push(i, j, if KEYWORDS.contains(&w) { Tok::Keyword } else if BUILTINS.contains(&w) { Tok::Builtin } else { Tok::Plain });
            i = j;
        } else { let l = src[i..].chars().next().unwrap().len_utf8(); push(i, i + l, Tok::Plain); i += l; }
    }
    // merge neighbouring plain pieces
    let mut merged: Vec<(std::ops::Range<usize>, Tok)> = vec![];
    for (r, t) in out { if let Some(last) = merged.last_mut() { if last.1 == t && last.0.end == r.start && t == Tok::Plain { last.0.end = r.end; continue; } } merged.push((r, t)); }
    merged
}

pub fn color(t: Tok) -> Color32 {
    match t { Tok::Plain => FG, Tok::Keyword => hex(0xc678dd), Tok::Str => hex(0x98c379), Tok::Comment => hex(0x6a7080), Tok::Number => hex(0xd19a66), Tok::Builtin => hex(0x56b6c2) }
}

pub fn layout_job(src: &str, font: FontId, wrap_width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    for (r, t) in tokens(src) { job.append(&src[r], 0.0, TextFormat::simple(font.clone(), color(t))); }
    if job.sections.is_empty() { job.append("", 0.0, TextFormat::simple(font, FG)); }
    job
}

/// A `layouter` for `TextEdit::layouter`.
pub fn layouter(ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap: f32) -> std::sync::Arc<egui::Galley> {
    let job = layout_job(text.as_str(), FontId::monospace(12.5), wrap);
    ui.fonts_mut(|f| f.layout_job(job))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str) -> Vec<(String, Tok)> { tokens(src).into_iter().map(|(r, t)| (src[r].to_string(), t)).collect() }

    #[test]
    fn keywords_strings_comments_and_numbers() {
        let k = kinds("local lift = machine.ram(\"lift_ram\") -- the ram\nif x >= 0.5 then return end");
        let has = |s: &str, t: Tok| k.iter().any(|(x, y)| x == s && *y == t);
        assert!(has("local", Tok::Keyword) && has("if", Tok::Keyword) && has("then", Tok::Keyword) && has("return", Tok::Keyword) && has("end", Tok::Keyword));
        assert!(has("machine", Tok::Builtin));
        assert!(has("\"lift_ram\"", Tok::Str));
        assert!(has("-- the ram", Tok::Comment));
        assert!(has("0.5", Tok::Number));
        assert!(k.iter().any(|(x, y)| x.contains("lift") && *y == Tok::Plain), "a name of your own stays plain");
    }

    #[test]
    fn long_comments_escapes_and_unterminated_strings() {
        let k = kinds("--[[ one\ntwo ]] local a = 'it\\'s' --[==[ x ]] y ]==] z");
        assert!(k.iter().any(|(s, t)| s == "--[[ one\ntwo ]]" && *t == Tok::Comment));
        assert!(k.iter().any(|(s, t)| s == "'it\\'s'" && *t == Tok::Str), "{:?}", k);
        assert!(k.iter().any(|(s, t)| s == "--[==[ x ]] y ]==]" && *t == Tok::Comment), "a level-2 comment ends only at ]==]");
        // an unterminated string ends at the line, and the next line colours as code again
        let k2 = kinds("x = \"open\nlocal y");
        assert!(k2.iter().any(|(s, t)| s == "\"open" && *t == Tok::Str));
        assert!(k2.iter().any(|(s, t)| s == "local" && *t == Tok::Keyword));
    }

    /// The pieces always cover the whole text, in order, whatever it is (so the editor never loses or repeats a character).
    #[test]
    fn the_pieces_cover_every_byte() {
        for src in ["", "x", "é = 1 -- ü\n\"ß\"", "a..b ... c", "--[[", "\"", "0x1F + 1e-3", "function step(dt)\n  local t = dt * 2\nend\n"] {
            let mut at = 0;
            for (r, _) in tokens(src) { assert_eq!(r.start, at, "gap in {:?}", src); at = r.end; }
            assert_eq!(at, src.len(), "{:?}", src);
        }
    }
}
