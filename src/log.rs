//! The program's log: `tracing` events are kept in a ring of the last 5000 lines (for the Console window), echoed to the terminal's stderr, and a panic is
//! written to it too. `DT_LOG=debug` (or `trace`, `info`, `warn`, `error`) sets how much is kept; the default is `info`.
use std::collections::VecDeque;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::layer::{Context, Layer, SubscriberExt};

pub const CAP: usize = 5000;

#[derive(Clone, Debug)]
pub struct Line { pub secs: f64, pub level: Level, pub target: String, pub msg: String }

static BUF: OnceLock<Mutex<VecDeque<Line>>> = OnceLock::new();
static START: OnceLock<Instant> = OnceLock::new();
static GEN: AtomicU64 = AtomicU64::new(0);

fn buf() -> &'static Mutex<VecDeque<Line>> { BUF.get_or_init(|| Mutex::new(VecDeque::new())) }

/// Counts every line added or cleared, so a window can tell when to redraw.
pub fn generation() -> u64 { GEN.load(Ordering::Relaxed) }

struct Msg(String);
impl Visit for Msg {
    fn record_debug(&mut self, f: &Field, v: &dyn std::fmt::Debug) {
        if f.name() == "message" { let _ = write!(self.0, "{:?}", v); } else { let _ = write!(self.0, "{}{}={:?}", if self.0.is_empty() { "" } else { " " }, f.name(), v); }
    }
}

struct Keep { max: Level }
impl<S: Subscriber> Layer<S> for Keep {
    fn on_event(&self, ev: &Event<'_>, _: Context<'_, S>) {
        let m = ev.metadata();
        if *m.level() > self.max { return; }
        let mut v = Msg(String::new());
        ev.record(&mut v);
        let line = Line { secs: START.get_or_init(Instant::now).elapsed().as_secs_f64(), level: *m.level(), target: m.target().to_string(), msg: v.0 };
        eprintln!("{}", format_line(&line));
        let mut b = buf().lock().unwrap_or_else(|e| e.into_inner());
        if b.len() >= CAP { b.pop_front(); }
        b.push_back(line);
        GEN.fetch_add(1, Ordering::Relaxed);
    }
}

fn format_line(l: &Line) -> String { format!("[{:8.2}] {:5} {}: {}", l.secs, l.level, l.target, l.msg) }

/// Start logging (once; a second call does nothing).
pub fn init() {
    START.get_or_init(Instant::now);
    let max = match std::env::var("DT_LOG").unwrap_or_default().to_lowercase().as_str() { "trace" => Level::TRACE, "debug" => Level::DEBUG, "warn" => Level::WARN, "error" => Level::ERROR, _ => Level::INFO };
    if tracing::subscriber::set_global_default(tracing_subscriber::registry().with(Keep { max })).is_err() { return; }
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| { tracing::error!(target: "panic", "{}", info); prev(info); }));
    tracing::info!(target: "dt", "Dirt Town Mod Suite {} on {} {}", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH);
}

pub fn lines() -> Vec<Line> { buf().lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect() }

pub fn clear() { buf().lock().unwrap_or_else(|e| e.into_inner()).clear(); GEN.fetch_add(1, Ordering::Relaxed); }

/// Your home folder is written as `~`, so a log can be posted without the user name in it.
fn scrub(s: &str) -> String {
    let h = crate::settings::home().to_string_lossy().to_string();
    if h.len() > 1 && h != "." { s.replace(&h, "~") } else { s.to_string() }
}

/// The lines at `max` or more serious as text, newest last, for copying into a bug report.
pub fn report(max: Level, find: &str) -> String {
    let find = find.to_lowercase();
    let mut out = format!("Dirt Town Mod Suite {} ({} {})\n", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH);
    for l in lines().iter().filter(|l| l.level <= max && (find.is_empty() || l.msg.to_lowercase().contains(&find) || l.target.to_lowercase().contains(&find))) { out.push_str(&scrub(&format_line(l))); out.push('\n'); }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_kept_filtered_cleared_and_scrubbed() {
        init();
        tracing::info!(target: "test", "first {}", 1);
        tracing::warn!(target: "test", "path {}/secret", crate::settings::home().display());
        tracing::debug!(target: "test", "not kept at the default level");
        let all = report(Level::TRACE, "");
        assert!(all.contains("first 1") && !all.contains("not kept"));
        assert!(all.contains("~/secret") || crate::settings::home().to_string_lossy() == ".");
        let warns = report(Level::WARN, "");
        assert!(warns.contains("secret") && !warns.contains("first 1"));
        assert!(report(Level::INFO, "FIRST").contains("first 1") && !report(Level::INFO, "FIRST").contains("secret"));
        let g = generation();
        tracing::error!(target: "test", "boom");
        assert!(generation() > g);
        clear();
        assert!(!report(Level::TRACE, "").contains("boom"));
    }
}
