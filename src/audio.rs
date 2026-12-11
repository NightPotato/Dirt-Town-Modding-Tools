//! WAV files for a mod's voices: what the game accepts (mono, 16-bit PCM, 8000 to 96000 Hz, 0.05 to 30 s, 4 MB a file), a look at one (size, length, a waveform),
//! its bytes for the editor's preview, and a converter that turns another WAV (stereo, 24-bit, float ...) into one the game takes.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

pub struct Wav { pub rate: u32, pub ch: u16, pub bits: u16, pub float: bool, pub samples: Vec<f32>, pub bytes: u64 }

fn rd(p: &Path) -> Result<Wav, String> {
    let d = std::fs::read(p).map_err(|e| format!("{}: {}", p.display(), e))?;
    if d.len() < 44 || &d[..4] != b"RIFF" || &d[8..12] != b"WAVE" { return Err("not a RIFF/WAVE file".into()); }
    let (mut o, mut fmt, mut data) = (12usize, None, None);
    while o + 8 <= d.len() {
        let id = &d[o..o + 4];
        let n = u32::from_le_bytes(d[o + 4..o + 8].try_into().unwrap()) as usize;
        if id == b"fmt " && o + 24 <= d.len() {
            let r16 = |k: usize| u16::from_le_bytes(d[o + 8 + k..o + 10 + k].try_into().unwrap());
            let mut tag = r16(0);
            if tag == 0xFFFE && n >= 26 && o + 8 + 26 <= d.len() { tag = r16(24); } // extensible: the sub-format
            fmt = Some((tag, r16(2), u32::from_le_bytes(d[o + 12..o + 16].try_into().unwrap()), r16(14)));
        } else if id == b"data" { let s = o + 8; data = Some((s, n.min(d.len() - s))); }
        o += 8 + n + (n & 1);
    }
    let (tag, ch, rate, bits) = fmt.ok_or("no fmt chunk")?;
    let (s, n) = data.ok_or("no data chunk")?;
    let b = &d[s..s + n];
    let float = tag == 3;
    if tag != 1 && tag != 3 { return Err(format!("format tag {}: not PCM or float", tag)); }
    let mut samples: Vec<f32> = vec![];
    match (float, bits) {
        (false, 8) => samples.extend(b.iter().map(|&x| (x as f32 - 128.0) / 128.0)),
        (false, 16) => samples.extend(b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)),
        (false, 24) => samples.extend(b.chunks_exact(3).map(|c| (((c[0] as i32) << 8 | (c[1] as i32) << 16 | (c[2] as i32) << 24) >> 8) as f32 / 8388608.0)),
        (false, 32) => samples.extend(b.chunks_exact(4).map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f32 / 2147483648.0)),
        (true, 32) => samples.extend(b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))),
        (true, 64) => samples.extend(b.chunks_exact(8).map(|c| f64::from_le_bytes(c.try_into().unwrap()) as f32)),
        _ => return Err(format!("{}-bit {} is not read", bits, if float { "float" } else { "PCM" })),
    }
    Ok(Wav { rate, ch: ch.max(1), bits, float, samples, bytes: d.len() as u64 })
}

fn mono(w: &Wav) -> Vec<f32> {
    let c = w.ch as usize;
    w.samples.chunks_exact(c).map(|f| f.iter().sum::<f32>() / c as f32).collect()
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
pub fn base64(d: &[u8]) -> String {
    let mut o = String::with_capacity(d.len() * 4 / 3 + 4);
    for c in d.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        o.push(B64[(n >> 18) as usize & 63] as char); o.push(B64[(n >> 12) as usize & 63] as char);
        o.push(if c.len() > 1 { B64[(n >> 6) as usize & 63] as char } else { '=' }); o.push(if c.len() > 2 { B64[n as usize & 63] as char } else { '=' });
    }
    o
}

/// The bytes to play in the editor: the file itself when the game would take it as it is (mono, 16-bit, up to 4 MB), otherwise a light copy:
/// mono, 16-bit, at most 48 kHz and at most 30 s (the game plays no more than 30 s of a sound). Returns the WAV and whether it was cut short.
pub fn preview_wav(p: &Path) -> Result<(Vec<u8>, bool), String> {
    let w = rd(p)?;
    if w.ch == 1 && w.bits == 16 && !w.float && w.bytes <= 4_000_000 { return Ok((std::fs::read(p).map_err(|e| e.to_string())?, false)); }
    let mut m = mono(&w); let mut rate = w.rate.max(1);
    while rate > 48000 { m = m.iter().step_by(2).cloned().collect(); rate /= 2; }
    let max = rate as usize * 30; let cut = m.len() > max; m.truncate(max);
    let data: Vec<u8> = m.iter().flat_map(|v| ((v.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes()).collect();
    let mut o = Vec::with_capacity(44 + data.len());
    o.extend_from_slice(b"RIFF"); o.extend_from_slice(&(36 + data.len() as u32).to_le_bytes()); o.extend_from_slice(b"WAVEfmt ");
    o.extend_from_slice(&16u32.to_le_bytes()); o.extend_from_slice(&1u16.to_le_bytes()); o.extend_from_slice(&1u16.to_le_bytes());
    o.extend_from_slice(&rate.to_le_bytes()); o.extend_from_slice(&(rate * 2).to_le_bytes()); o.extend_from_slice(&2u16.to_le_bytes()); o.extend_from_slice(&16u16.to_le_bytes());
    o.extend_from_slice(b"data"); o.extend_from_slice(&(data.len() as u32).to_le_bytes()); o.extend_from_slice(&data);
    Ok((o, cut))
}

/// What the game would say about this file, plus a waveform of 160 peaks (0 to 1). `with_data` adds the file's bytes (base64) for playback.
pub fn analyze(p: &Path, with_data: bool) -> Value {
    let w = match rd(p) { Ok(w) => w, Err(e) => return json!({"ok": false, "error": e, "problems": [e.clone()]}) };
    let m = mono(&w);
    let secs = m.len() as f64 / w.rate.max(1) as f64;
    let mut problems: Vec<String> = vec![];
    if w.ch != 1 { problems.push(format!("{} channels: a mod's sound is mono", w.ch)); }
    if w.bits != 16 || w.float { problems.push(format!("{}-bit {}: a mod's sound is 16-bit PCM", w.bits, if w.float { "float" } else { "PCM" })); }
    if !(8000..=96000).contains(&w.rate) { problems.push(format!("{} Hz is outside 8000 to 96000", w.rate)); }
    if !(0.05..=30.0).contains(&secs) { problems.push(format!("{:.2} s is outside 0.05 to 30 s", secs)); }
    if w.bytes > 4_000_000 { problems.push(format!("{} bytes: at most 4 MB", w.bytes)); }
    let n = 160usize;
    let wave: Vec<f32> = (0..n).map(|i| { let (a, b) = (i * m.len() / n, ((i + 1) * m.len() / n).max(i * m.len() / n + 1).min(m.len())); m[a.min(m.len())..b].iter().fold(0.0f32, |x, v| x.max(v.abs())) }).collect();
    let peak = m.iter().fold(0.0f32, |x, v| x.max(v.abs()));
    let mut v = json!({"ok": true, "bytes": w.bytes, "rate": w.rate, "channels": w.ch, "bits": w.bits, "float": w.float, "secs": secs, "peak": peak, "problems": problems, "wave": wave});
    if with_data {
        match preview_wav(p) {
            Ok((d, cut)) => {
                v["data"] = json!(base64(&d));
                if cut { v["previewNote"] = json!("Playing the first 30 s as mono 16-bit: the game plays no more than 30 s of a sound."); }
                else if d.len() as u64 != w.bytes { v["previewNote"] = json!("Playing a mono 16-bit copy of this file; the game takes a mono 16-bit one."); }
            }
            Err(e) => v["previewError"] = json!(e),
        }
    }
    v
}

/// Write `out` as mono 16-bit PCM from `p`: channels mixed, converted to 16 bits, resampled (linear) only if the rate is outside what the game takes.
pub fn convert(p: &Path, out: &Path) -> Result<String, String> {
    let w = rd(p)?;
    let mut m = mono(&w);
    let mut rate = w.rate;
    let mut note = vec![];
    let target = if rate > 96000 { Some(48000) } else if rate < 8000 { Some(8000) } else { None };
    if let Some(t) = target {
        let k = rate as f64 / t as f64; let n = (m.len() as f64 / k) as usize;
        m = (0..n).map(|i| { let x = i as f64 * k; let a = x as usize; let f = (x - a as f64) as f32; let b = (a + 1).min(m.len() - 1); m[a] * (1.0 - f) + m[b] * f }).collect();
        note.push(format!("resampled {} -> {} Hz", rate, t)); rate = t;
    }
    if w.ch > 1 { note.push(format!("{} channels mixed to mono", w.ch)); }
    if w.bits != 16 || w.float { note.push(format!("{}-bit {} -> 16-bit PCM", w.bits, if w.float { "float" } else { "PCM" })); }
    let data: Vec<u8> = m.iter().flat_map(|&s| ((s.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes()).collect();
    let mut f: Vec<u8> = Vec::with_capacity(44 + data.len());
    f.extend(b"RIFF"); f.extend(((36 + data.len()) as u32).to_le_bytes()); f.extend(b"WAVEfmt "); f.extend(16u32.to_le_bytes());
    f.extend(1u16.to_le_bytes()); f.extend(1u16.to_le_bytes()); f.extend(rate.to_le_bytes()); f.extend((rate * 2).to_le_bytes()); f.extend(2u16.to_le_bytes()); f.extend(16u16.to_le_bytes());
    f.extend(b"data"); f.extend((data.len() as u32).to_le_bytes()); f.extend(&data);
    if out == p { return Err("refusing to overwrite the original".into()); }
    std::fs::write(out, &f).map_err(|e| format!("{}: {}", out.display(), e))?;
    Ok(if note.is_empty() { "already in the game's format; copied".into() } else { note.join(", ") })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wav(path: &Path, ch: u16, bits: u16, rate: u32, frames: usize) {
        let bps = (bits / 8) as usize; let mut data = vec![];
        for i in 0..frames { for _ in 0..ch { let v = ((i as f32 * 0.05).sin() * 0.5 * 32767.0) as i32; match bits { 16 => data.extend((v as i16).to_le_bytes()), 24 => data.extend(&(v << 8).to_le_bytes()[..3]), _ => data.extend(((v << 16) as i32).to_le_bytes()) } } }
        let mut f = vec![]; f.extend(b"RIFF"); f.extend(((36 + data.len()) as u32).to_le_bytes()); f.extend(b"WAVEfmt "); f.extend(16u32.to_le_bytes());
        f.extend(1u16.to_le_bytes()); f.extend(ch.to_le_bytes()); f.extend(rate.to_le_bytes()); f.extend((rate * ch as u32 * bps as u32).to_le_bytes()); f.extend((ch * bps as u16).to_le_bytes()); f.extend(bits.to_le_bytes());
        f.extend(b"data"); f.extend((data.len() as u32).to_le_bytes()); f.extend(data); std::fs::write(path, f).unwrap();
    }
    #[test]
    fn stereo_24bit_is_converted_to_the_games_format() {
        let d = std::env::temp_dir().join(format!("dt-audio-test-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap();
        let (a, b) = (d.join("in.wav"), d.join("out.wav"));
        wav(&a, 2, 24, 44100, 4410);
        let r = analyze(&a, false); assert!(r["problems"].as_array().unwrap().len() >= 2, "{}", r);
        convert(&a, &b).unwrap();
        let r = analyze(&b, false); assert_eq!(r["problems"].as_array().unwrap().len(), 0, "{}", r); assert_eq!(r["channels"], 1); assert_eq!(r["bits"], 16);
        assert!((r["secs"].as_f64().unwrap() - 0.1).abs() < 0.001);
        assert_eq!(base64(b"Man"), "TWFu"); assert_eq!(base64(b"Ma"), "TWE="); assert_eq!(base64(b"M"), "TQ==");
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod preview_tests {
    use super::*;
    fn wav24(path: &Path, ch: u16, rate: u32, secs: f64) {
        let n = (rate as f64 * secs) as usize; let mut d = vec![]; for i in 0..n { let v = ((i as f32 * 0.05).sin() * 4_000_000.0) as i32; for _ in 0..ch { d.extend_from_slice(&v.to_le_bytes()[..3]); } }
        let mut o = vec![]; o.extend_from_slice(b"RIFF"); o.extend_from_slice(&(36 + d.len() as u32).to_le_bytes()); o.extend_from_slice(b"WAVEfmt "); o.extend_from_slice(&16u32.to_le_bytes());
        o.extend_from_slice(&1u16.to_le_bytes()); o.extend_from_slice(&ch.to_le_bytes()); o.extend_from_slice(&rate.to_le_bytes()); o.extend_from_slice(&(rate * ch as u32 * 3).to_le_bytes()); o.extend_from_slice(&(ch * 3).to_le_bytes()); o.extend_from_slice(&24u16.to_le_bytes());
        o.extend_from_slice(b"data"); o.extend_from_slice(&(d.len() as u32).to_le_bytes()); o.extend_from_slice(&d); std::fs::write(path, o).unwrap();
    }
    #[test] fn a_long_studio_file_gets_a_light_preview() {
        let p = std::env::temp_dir().join("dt_preview_long.wav"); wav24(&p, 2, 96000, 45.0);
        let (d, cut) = preview_wav(&p).unwrap(); let _ = std::fs::remove_file(&p);
        assert!(cut, "45 s is cut to 30"); assert!(d.len() < 3_000_000, "preview is {} bytes", d.len());
        assert_eq!(&d[..4], b"RIFF"); assert_eq!(u16::from_le_bytes([d[22], d[23]]), 1, "mono"); assert_eq!(u32::from_le_bytes([d[24], d[25], d[26], d[27]]), 48000, "96 kHz halved to 48 kHz");
    }
    #[test] fn a_game_ready_file_is_sent_as_it_is() {
        let p = std::env::temp_dir().join("dt_preview_ok.wav"); wav24(&p, 1, 22050, 0.5);
        let (_, cut) = preview_wav(&p).unwrap(); assert!(!cut); let _ = std::fs::remove_file(&p);
    }
}

// ---- playing a sound
// The editor's window (WebKit on Linux) crashes or freezes when a page plays audio, so a sound is played by the system's own player instead:
// pw-play, paplay or aplay on Linux, PowerShell's SoundPlayer on Windows, afplay on a Mac. One sound at a time.
static PLAYER: Mutex<Option<Child>> = Mutex::new(None);

pub fn stop() { if let Some(mut c) = PLAYER.lock().unwrap().take() { let _ = c.kill(); let _ = c.wait(); } }
pub fn is_playing() -> bool {
    let mut g = PLAYER.lock().unwrap();
    match g.as_mut() { Some(c) => match c.try_wait() { Ok(None) => true, _ => { *g = None; false } }, None => false }
}

fn find_exe(name: &str) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    for d in ["/run/current-system/sw/bin", "/usr/bin", "/usr/local/bin", "/bin"] { dirs.push(PathBuf::from(d)); }
    dirs.into_iter().map(|d| d.join(name)).find(|p| p.is_file())
}

/// The players to try, in order, as (program, arguments before the file).
fn players() -> Vec<(PathBuf, Vec<String>)> {
    if cfg!(windows) { return vec![(PathBuf::from("powershell"), vec!["-NoProfile".into(), "-Command".into()])]; }
    if cfg!(target_os = "macos") { return find_exe("afplay").map(|p| (p, vec![])).into_iter().collect(); }
    [("pw-play", vec![]), ("paplay", vec![]), ("aplay", vec!["-q".to_string()])].into_iter().filter_map(|(n, a)| find_exe(n).map(|p| (p, a))).collect()
}

/// Start playing `path` (its preview: see preview_wav). Returns what was started, or why not.
pub fn play(path: &Path) -> Result<Value, String> {
    stop();
    let (bytes, cut) = preview_wav(path)?;
    let tmp = std::env::temp_dir().join(format!("dt-studio-preview-{}.wav", std::process::id()));
    std::fs::write(&tmp, &bytes).map_err(|e| format!("could not write the preview: {}", e))?;
    let cands = players();
    if cands.is_empty() { return Err("No audio player was found. Install one of: pipewire (pw-play), pulseaudio-utils (paplay) or alsa-utils (aplay).".into()); }
    let mut last = String::new();
    for (prog, mut args) in cands {
        let name = prog.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
        let mut cmd = Command::new(&prog);
        if cfg!(windows) { args.push(format!("(New-Object Media.SoundPlayer '{}').PlaySync()", tmp.display())); } else { args.push(tmp.to_string_lossy().to_string()); }
        cmd.args(&args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
        #[cfg(windows)] { use std::os::windows::process::CommandExt; cmd.creation_flags(0x08000000); }
        match cmd.spawn() {
            Err(e) => { last = format!("{}: {}", name, e); continue; }
            Ok(mut child) => {
                // a player that cannot reach a sound server exits at once: try the next one
                std::thread::sleep(std::time::Duration::from_millis(150));
                match child.try_wait() {
                    Ok(Some(st)) if !st.success() => { let mut err = String::new(); if let Some(mut e) = child.stderr.take() { use std::io::Read; let _ = e.read_to_string(&mut err); } last = format!("{}: {}", name, err.trim().lines().next().unwrap_or("failed")); continue; }
                    _ => {}
                }
                child.stderr = None;
                *PLAYER.lock().unwrap() = Some(child);
                let mut v = json!({"ok": true, "player": name});
                if cut { v["previewNote"] = json!("Playing the first 30 s as mono 16-bit: the game plays no more than 30 s of a sound."); }
                return Ok(v);
            }
        }
    }
    Err(format!("No audio player could play it ({}).", last))
}
