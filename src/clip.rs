//! Clipboard history (opt-in, off until you switch it on).
//!
//! While Kempt runs (also in the background after login, with no window), a small thread looks at the system clipboard through the
//! computer's own clipboard tool (`xclip` or `xsel` on X11, `wl-paste` on Wayland, `pbpaste` on a Mac, PowerShell on Windows) and
//! keeps the text it sees, and pictures too (screenshots, copied images) unless that is switched off. Files are never read. The list
//! and the pictures are stored encrypted (like the notes), never leave
//! this computer, and what you copy while the history is off or paused is not looked at at all. Copies that a password manager marks
//! as secret, and anything that contains a word from your ignore list, are skipped.
use crate::state::Store;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// longest text kept per entry (bytes); a longer copy is skipped, not cut
pub const MAX_TEXT: usize = 100_000;
/// largest picture kept (PNG bytes) and how many pictures at most (pinned ones are never dropped)
pub const MAX_PIC: usize = 25 * 1024 * 1024;
pub const MAX_PICS: usize = 30;
const DEF_MAX: usize = 100;
const MIN_MAX: usize = 10;
const MAX_MAX: usize = 1000;

/// goes up whenever the list or the settings change (the tray watches it to refresh its menu)
pub static CHANGES: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug)]
pub struct Cfg {
    pub enabled: bool,
    pub paused: bool,
    pub max: usize,
    pub ignore: Vec<String>,
    /// keep pictures too (screenshots, copied images)
    pub pics: bool,
}

impl Default for Cfg {
    fn default() -> Cfg {
        Cfg { enabled: false, paused: false, max: DEF_MAX, ignore: Vec::new(), pics: true }
    }
}

static CFG: Mutex<Option<Cfg>> = Mutex::new(None);

pub fn cfg_of(v: &Value) -> Cfg {
    let c = &v["cfg"];
    Cfg {
        enabled: c["enabled"] == true,
        paused: c["paused"] == true,
        max: c["max"].as_u64().map(|n| (n as usize).clamp(MIN_MAX, MAX_MAX)).unwrap_or(DEF_MAX),
        ignore: c["ignore"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).map(str::to_string).collect()).unwrap_or_default(),
        pics: c["pics"] != false,
    }
}

fn cfg() -> Cfg {
    CFG.lock().ok().and_then(|g| g.clone()).unwrap_or_default()
}

fn bump() {
    CHANGES.fetch_add(1, Ordering::SeqCst);
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn new_id() -> String {
    let mut b = [0u8; 6];
    let _ = getrandom::fill(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

// ------------------------------------------------------------------ the list (pure functions, unit-tested)

/// does the text contain any word from the ignore list (case does not matter)?
pub fn ignored(text: &str, words: &[String]) -> bool {
    let t = text.to_lowercase();
    words.iter().map(|w| w.trim()).any(|w| !w.is_empty() && t.contains(&w.to_lowercase()))
}

/// Put `text` first. The same text again moves to the top (and keeps its pin) instead of being listed twice.
/// Beyond `max` entries the oldest unpinned ones are dropped. Returns false when nothing changed.
pub fn add_item(items: &mut Vec<Value>, text: &str, now: u64, id: String, max: usize) -> bool {
    if text.trim().is_empty() || text.len() > MAX_TEXT {
        return false;
    }
    if let Some(i) = items.iter().position(|x| x["text"] == text) {
        if i == 0 {
            return false;
        }
        let mut it = items.remove(i);   // keeps its pin
        it["ts"] = json!(now);
        items.insert(0, it);
    } else {
        items.insert(0, json!({"id": id, "text": text, "ts": now, "pinned": false}));
    }
    trim_to(items, max);
    true
}

pub fn trim_to(items: &mut Vec<Value>, max: usize) {
    // pictures have their own, smaller limit
    while items.iter().filter(|x| x["img"] == true).count() > MAX_PICS {
        match items.iter().rposition(|x| x["img"] == true && x["pinned"] != true) {
            Some(i) => {
                items.remove(i);
            }
            None => break,
        }
    }
    while items.len() > max {
        match items.iter().rposition(|x| x["pinned"] != true) {
            Some(i) => {
                items.remove(i);
            }
            None => break,
        }
    }
}

fn clip_chars(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { s.chars().take(n).collect::<String>() }
}

/// what the panel shows: pinned first, then newest first; long texts are cut for the list (`n` is the full length)
pub fn view(items: &[Value], q: &str) -> Vec<Value> {
    let q = q.trim().to_lowercase();
    let mut out: Vec<&Value> = items
        .iter()
        .filter(|x| q.is_empty() || x["text"].as_str().unwrap_or("").to_lowercase().contains(&q) || (x["img"] == true && ("picture image screenshot png".contains(&q))))
        .collect();
    out.sort_by_key(|x| (x["pinned"] != true, std::cmp::Reverse(x["ts"].as_u64().unwrap_or(0))));
    out.into_iter()
        .take(500)
        .map(|x| {
            if x["img"] == true {
                return json!({"id": x["id"], "img": true, "w": x["w"], "h": x["h"], "text": "", "n": 0, "cut": false, "pinned": x["pinned"] == true, "ts": x["ts"]});
            }
            let t = x["text"].as_str().unwrap_or("");
            json!({"id": x["id"], "text": clip_chars(t, 600), "n": t.chars().count(), "cut": t.chars().count() > 600, "pinned": x["pinned"] == true, "ts": x["ts"]})
        })
        .collect()
}

/// one line for a menu: whitespace squeezed, cut to `n` characters
pub fn one_line(t: &str, n: usize) -> String {
    let s = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() > n { format!("{}…", s.chars().take(n.saturating_sub(1)).collect::<String>()) } else { s }
}

/// a quick fingerprint, to see that the same picture was copied again
pub fn fingerprint(b: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for x in b {
        h ^= *x as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}{:x}", b.len())
}

/// Put a picture first (the same picture again moves up). The PNG itself is stored by the caller under the returned id.
/// Returns (changed, id of the entry that now holds it).
pub fn add_pic(items: &mut Vec<Value>, fp: &str, w: u32, h: u32, now: u64, id: String, max: usize) -> (bool, String) {
    if let Some(i) = items.iter().position(|x| x["img"] == true && x["fp"] == fp) {
        let keep = items[i]["id"].as_str().unwrap_or("").to_string();
        if i == 0 {
            return (false, keep);
        }
        let mut it = items.remove(i);
        it["ts"] = json!(now);
        items.insert(0, it);
        return (true, keep);
    }
    items.insert(0, json!({"id": id, "img": true, "fp": fp, "w": w, "h": h, "text": "", "ts": now, "pinned": false}));
    trim_to(items, max);
    (true, id)
}

fn pic_dir() -> std::path::PathBuf {
    crate::plat::config_dir().join("clippics")
}

fn pic_path(id: &str) -> std::path::PathBuf {
    pic_dir().join(format!("{id}.png.enc"))
}

/// the PNG of a picture entry
pub fn pic_of(id: &str) -> Option<Vec<u8>> {
    if !id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    crate::state::open_bytes(&std::fs::read(pic_path(id)).ok()?)
}

/// remove picture files that no entry uses any more
fn tidy_pics(items: &[Value]) {
    let keep: std::collections::HashSet<String> = items.iter().filter(|x| x["img"] == true).filter_map(|x| x["id"].as_str().map(|s| format!("{s}.png.enc"))).collect();
    if let Ok(rd) = std::fs::read_dir(pic_dir()) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if !keep.contains(&n) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// Keep a picture in the history (screenshots taken with Kempt, images copied elsewhere). Does nothing while the history or
/// pictures are off, or paused.
pub fn add_picture(store: &Store, png: &[u8]) -> bool {
    let c = cfg_of(&store.get());
    if !c.enabled || c.paused || !c.pics || png.len() > MAX_PIC {
        return false;
    }
    let Some((w, h)) = crate::shot::png_size(png) else { return false };
    let fp = fingerprint(png);
    let (mut changed, mut keep) = (false, String::new());
    let id = new_id();
    let _ = store.modify(|m| {
        let mut items: Vec<Value> = m.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
        (changed, keep) = add_pic(&mut items, &fp, w, h, now_ms(), id.clone(), c.max);
        if changed {
            m.insert("items".into(), Value::Array(items.clone()));
        }
        if keep == id {
            let _ = std::fs::create_dir_all(pic_dir());
            if let Ok(b) = crate::state::seal_bytes(png) {
                let _ = std::fs::write(pic_path(&id), b);
            }
        }
        tidy_pics(&items);
    });
    if changed {
        bump();
    }
    changed
}

// ------------------------------------------------------------------ the system clipboard

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tool {
    Env,
    Wl,
    Xclip,
    Xsel,
    Mac,
    Win,
}

fn env_cmd(var: &str) -> Option<String> {
    std::env::var(var).ok().filter(|v| !v.is_empty())
}

fn have(name: &str) -> bool {
    crate::external::find_bin(name).is_some()
}

fn tool() -> Option<Tool> {
    if env_cmd("KEMPT_CLIP_READ_CMD").is_some() {
        return Some(Tool::Env);
    }
    if cfg!(windows) {
        return Some(Tool::Win);
    }
    if cfg!(target_os = "macos") {
        return Some(Tool::Mac);
    }
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    if wayland && have("wl-paste") && have("wl-copy") {
        return Some(Tool::Wl);
    }
    if have("xclip") {
        return Some(Tool::Xclip);
    }
    if have("xsel") {
        return Some(Tool::Xsel);
    }
    if have("wl-paste") && have("wl-copy") {
        return Some(Tool::Wl);
    }
    None
}

/// the name of the clipboard tool in use, or None when this computer has none (the panel then says what to install)
pub fn tool_name() -> Option<&'static str> {
    tool().map(|t| match t {
        Tool::Env => "custom",
        Tool::Wl => "wl-clipboard",
        Tool::Xclip => "xclip",
        Tool::Xsel => "xsel",
        Tool::Mac => "pbpaste",
        Tool::Win => "PowerShell",
    })
}

fn sh(cmd: &str) -> Command {
    let mut c = Command::new(if cfg!(windows) { "cmd" } else { "sh" });
    c.args([if cfg!(windows) { "/C" } else { "-c" }, cmd]);
    c
}

/// run a command and collect at most `cap` bytes of its output; it is stopped after `secs` seconds (a clipboard owner that never answers must not hang Kempt)
fn run_out(mut c: Command, cap: usize, secs: u64) -> Option<Vec<u8>> {
    let mut child = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut out = child.stdout.take()?;
    let rd = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = (&mut out).take(cap as u64 + 1).read_to_end(&mut buf);
        buf
    });
    let end = Instant::now() + Duration::from_secs(secs);
    let ok = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s.success(),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(15)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break false;
            }
        }
    };
    let buf = rd.join().ok()?;
    if ok && buf.len() <= cap { Some(buf) } else { None }
}

/// the text on the clipboard now (None: empty, not text, no tool, or too long)
/// text the vault put on the clipboard: the watcher must not keep it in the history
static SKIP: Mutex<Vec<String>> = Mutex::new(Vec::new());
pub fn skip_once(text: &str) {
    if let Ok(mut g) = SKIP.lock() {
        g.push(text.to_string());
        let n = g.len();
        if n > 4 {
            g.drain(..n - 4);
        }
    }
}
fn skipped(text: &str) -> bool {
    SKIP.lock().map(|mut g| match g.iter().position(|x| x == text) {
        Some(i) => {
            g.remove(i);
            true
        }
        None => false,
    }).unwrap_or(false)
}
pub fn read_text() -> Option<String> {
    read_clipboard()
}

fn read_clipboard() -> Option<String> {
    let cap = MAX_TEXT * 2;
    let bytes = match tool()? {
        Tool::Env => run_out(sh(&env_cmd("KEMPT_CLIP_READ_CMD")?), cap, 3),
        Tool::Wl => {
            let mut c = Command::new("wl-paste");
            c.args(["--no-newline", "--type", "text"]);
            run_out(c, cap, 3)
        }
        Tool::Xclip => {
            let mut c = Command::new("xclip");
            c.args(["-selection", "clipboard", "-o"]);
            run_out(c, cap, 3)
        }
        Tool::Xsel => {
            let mut c = Command::new("xsel");
            c.args(["--clipboard", "--output"]);
            run_out(c, cap, 3)
        }
        Tool::Mac => run_out(Command::new("pbpaste"), cap, 3),
        Tool::Win => {
            let mut c = Command::new("powershell");
            c.args(["-NoProfile", "-NonInteractive", "-Command", "[Console]::OutputEncoding=[Text.Encoding]::UTF8; Get-Clipboard -Raw"]);
            run_out(c, cap, 5)
        }
    }?;
    let t = String::from_utf8(bytes).ok()?;
    Some(t)
}

/// the picture on the clipboard now, as PNG (X11 with xclip, Wayland with wl-paste); None when there is none
fn read_image() -> Option<Vec<u8>> {
    let (list, get) = match tool()? {
        Tool::Xclip => {
            let mut l = Command::new("xclip");
            l.args(["-selection", "clipboard", "-t", "TARGETS", "-o"]);
            let mut g = Command::new("xclip");
            g.args(["-selection", "clipboard", "-t", "image/png", "-o"]);
            (l, g)
        }
        Tool::Wl => {
            let mut l = Command::new("wl-paste");
            l.arg("--list-types");
            let mut g = Command::new("wl-paste");
            g.args(["--type", "image/png"]);
            (l, g)
        }
        _ => return None,
    };
    let types = String::from_utf8_lossy(&run_out(list, 20_000, 2)?).to_lowercase();
    if !types.lines().any(|l| l.trim() == "image/png") || types.contains("passwordmanagerhint") {
        return None;
    }
    let b = run_out(get, MAX_PIC, 5)?;
    crate::shot::png_size(&b).map(|_| b)
}

/// put a picture (PNG) on the clipboard
pub fn write_image(png: &[u8]) -> Result<(), String> {
    let mut c = match tool() {
        Some(Tool::Xclip) => {
            let mut c = Command::new("xclip");
            c.args(["-selection", "clipboard", "-t", "image/png", "-i"]);
            c
        }
        Some(Tool::Wl) => {
            let mut c = Command::new("wl-copy");
            c.args(["--type", "image/png"]);
            c
        }
        _ => return Err("Copying pictures back needs xclip (X11) or wl-clipboard (Wayland).".into()),
    };
    let mut child = c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|_| "The clipboard tool could not be started.".to_string())?;
    if let Some(mut si) = child.stdin.take() {
        let _ = si.write_all(png);
    }
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        match child.try_wait() {
            Ok(Some(s)) => return if s.success() { Ok(()) } else { Err("The clipboard tool reported an error.".into()) },
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("The clipboard tool did not answer.".into());
            }
        }
    }
}

/// password managers mark what they put on the clipboard as secret (KDE's hint, also used by KeePassXC and others); such copies are never kept
fn marked_secret() -> bool {
    match tool() {
        Some(Tool::Xclip) => {
            let mut c = Command::new("xclip");
            c.args(["-selection", "clipboard", "-t", "TARGETS", "-o"]);
            run_out(c, 20_000, 2).map(|b| String::from_utf8_lossy(&b).to_lowercase().contains("passwordmanagerhint")).unwrap_or(false)
        }
        Some(Tool::Wl) => {
            let mut c = Command::new("wl-paste");
            c.arg("--list-types");
            run_out(c, 20_000, 2).map(|b| String::from_utf8_lossy(&b).to_lowercase().contains("passwordmanagerhint")).unwrap_or(false)
        }
        _ => false,
    }
}

/// put text on the clipboard
pub fn write_clipboard(text: &str) -> Result<(), String> {
    let t = tool().ok_or("No clipboard tool was found. On Linux install xclip (sudo apt install xclip).")?;
    let mut c = match t {
        Tool::Env => match env_cmd("KEMPT_CLIP_WRITE_CMD") {
            Some(w) => sh(&w),
            None => return Err("No way to write the clipboard is set up.".into()),
        },
        Tool::Wl => Command::new("wl-copy"),
        Tool::Xclip => {
            let mut c = Command::new("xclip");
            c.args(["-selection", "clipboard", "-i"]);
            c
        }
        Tool::Xsel => {
            let mut c = Command::new("xsel");
            c.args(["--clipboard", "--input"]);
            c
        }
        Tool::Mac => Command::new("pbcopy"),
        Tool::Win => {
            let mut c = Command::new("powershell");
            c.args(["-NoProfile", "-NonInteractive", "-Command", "[Console]::InputEncoding=[Text.Encoding]::UTF8; $t=[Console]::In.ReadToEnd(); Set-Clipboard -Value $t"]);
            c
        }
    };
    // stdout and stderr are closed so the program that keeps the selection alive (xclip, wl-copy) does not hold our pipes
    let mut child = c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|_| "The clipboard tool could not be started.".to_string())?;
    if let Some(mut si) = child.stdin.take() {
        let _ = si.write_all(text.as_bytes());
    }
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        match child.try_wait() {
            Ok(Some(s)) => return if s.success() { Ok(()) } else { Err("The clipboard tool reported an error.".into()) },
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("The clipboard tool did not answer.".into());
            }
        }
    }
}

// ------------------------------------------------------------------ the watcher

/// Start watching. Safe to call once per process; it does nothing while the history is off or paused.
pub fn start(store: Arc<Store>) {
    if let Ok(mut g) = CFG.lock() {
        *g = Some(cfg_of(&store.get()));
    }
    std::thread::spawn(move || {
        let mut last: Option<String> = None;   // None = no baseline yet: whatever is on the clipboard when watching starts is not recorded
        let mut last_pic: Option<String> = None;   // the same for pictures (their fingerprint)
        let mut pic_at = Instant::now();
        loop {
            let c = cfg();
            if !c.enabled || c.paused {
                last = None;
                std::thread::sleep(Duration::from_millis(500));
                continue;
            }
            std::thread::sleep(Duration::from_millis(if cfg!(windows) { 1500 } else { 600 }));
            let c = cfg();   // looked at again after the wait, so a change made meanwhile (ignore list, pause) counts for this copy
            if !c.enabled || c.paused {
                continue;
            }
            let Some(t) = read_clipboard() else {
                // no text: perhaps a picture (looked at less often, it is bigger)
                if c.pics && pic_at.elapsed() >= Duration::from_millis(1500) {
                    pic_at = Instant::now();
                    if let Some(png) = read_image() {
                        let fp = fingerprint(&png);
                        match &last_pic {
                            Some(l) if *l == fp => {}
                            None => last_pic = Some(fp),
                            Some(_) => {
                                last_pic = Some(fp);
                                add_picture(&store, &png);
                            }
                        }
                    } else if last_pic.is_none() {
                        last_pic = Some(String::new());
                    }
                }
                continue;
            };
            match &last {
                None => last = Some(t),
                Some(l) if *l == t => {}
                Some(_) => {
                    last = Some(t.clone());
                    if t.trim().is_empty() || t.len() > MAX_TEXT || ignored(&t, &c.ignore) || skipped(&t) || marked_secret() {
                        continue;
                    }
                    let (id, now) = (new_id(), now_ms());
                    let mut changed = false;
                    let _ = store.modify(|m| {
                        let mut items: Vec<Value> = m.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
                        changed = add_item(&mut items, &t, now, id, c.max);
                        if changed {
                            m.insert("items".into(), Value::Array(items));
                        }
                    });
                    if changed {
                        bump();
                    }
                }
            }
        }
    });
}

// ------------------------------------------------------------------ pasting for you (`kempt clip`, X11)

/// the window `kempt clip` was started from, and until when a pick pastes into it
static ARMED: Mutex<Option<(u32, Instant)>> = Mutex::new(None);

/// Where you are now on X11: (the active window, pointer x, pointer y, screen width, screen height).
#[cfg(target_os = "linux")]
pub fn where_you_are() -> Option<(u32, i32, i32, i32, i32)> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::*;
    std::env::var_os("DISPLAY")?;
    let (c, n) = x11rb::connect(None).ok()?;
    let scr = &c.setup().roots[n];
    let root = scr.root;
    let a = c.intern_atom(false, b"_NET_ACTIVE_WINDOW").ok()?.reply().ok()?.atom;
    let win = c.get_property(false, root, a, AtomEnum::WINDOW, 0, 1).ok()?.reply().ok().and_then(|r| r.value32().and_then(|mut v| v.next())).unwrap_or(0);
    let p = c.query_pointer(root).ok()?.reply().ok()?;
    Some((win, p.root_x as i32, p.root_y as i32, scr.width_in_pixels as i32, scr.height_in_pixels as i32))
}

#[cfg(not(target_os = "linux"))]
pub fn where_you_are() -> Option<(u32, i32, i32, i32, i32)> {
    None
}

/// Bring `target` back to the front and press Ctrl+V there (Ctrl+Shift+V in a terminal), with the X server's test extension.
#[cfg(target_os = "linux")]
pub fn paste_into(target: u32) -> Result<(), String> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::*;
    use x11rb::protocol::xtest::ConnectionExt as _;
    use x11rb::wrapper::ConnectionExt as _;
    let e = |x: &dyn std::fmt::Display| x.to_string();
    let (c, n) = x11rb::connect(None).map_err(|x| e(&x))?;
    let root = c.setup().roots[n].root;
    let mut terminal = false;
    if target != 0 {
        let a = c.intern_atom(false, b"_NET_ACTIVE_WINDOW").map_err(|x| e(&x))?.reply().map_err(|x| e(&x))?.atom;
        let ev = ClientMessageEvent::new(32, target, a, [2u32, 0, 0, 0, 0]);   // 2: asked for by the person (a pager-like tool)
        c.send_event(false, root, EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, ev).map_err(|x| e(&x))?;
        let _ = c.set_input_focus(InputFocus::PARENT, target, x11rb::CURRENT_TIME);
        c.flush().map_err(|x| e(&x))?;
        let class = c
            .get_property(false, target, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256)
            .ok()
            .and_then(|r| r.reply().ok())
            .map(|r| String::from_utf8_lossy(&r.value).to_lowercase())
            .unwrap_or_default();
        terminal = is_terminal(&class);
        std::thread::sleep(Duration::from_millis(160));
    }
    let s = c.setup();
    let (min, max) = (s.min_keycode, s.max_keycode);
    let map = c.get_keyboard_mapping(min, max - min + 1).map_err(|x| e(&x))?.reply().map_err(|x| e(&x))?;
    let per = (map.keysyms_per_keycode as usize).max(1);
    let code = |sym: u32| map.keysyms.chunks(per).position(|k| k.first() == Some(&sym)).map(|i| min + i as u8);
    let (Some(ctrl), Some(v)) = (code(0xffe3), code(0x76)) else { return Err("no Ctrl or V key on this keyboard map".into()) };
    let shift = code(0xffe1);
    let mut keys = vec![ctrl];
    if terminal {
        keys.extend(shift);
    }
    keys.push(v);
    for k in &keys {
        c.xtest_fake_input(KEY_PRESS_EVENT, *k, x11rb::CURRENT_TIME, root, 0, 0, 0).map_err(|x| e(&x))?;
    }
    for k in keys.iter().rev() {
        c.xtest_fake_input(KEY_RELEASE_EVENT, *k, x11rb::CURRENT_TIME, root, 0, 0, 0).map_err(|x| e(&x))?;
    }
    c.sync().map_err(|x| e(&x))?;
    Ok(())
}

/// the title of an X11 window (what a browser shows: the page title)
#[cfg(target_os = "linux")]
pub fn window_title(win: u32) -> String {
    use x11rb::protocol::xproto::*;
    let Ok((c, _)) = x11rb::connect(None) else { return String::new() };
    let atom = |n: &[u8]| c.intern_atom(false, n).ok().and_then(|r| r.reply().ok()).map(|r| r.atom);
    if let (Some(a), Some(u)) = (atom(b"_NET_WM_NAME"), atom(b"UTF8_STRING")) {
        if let Some(r) = c.get_property(false, win, a, u, 0, 256).ok().and_then(|r| r.reply().ok()) {
            if !r.value.is_empty() {
                return String::from_utf8_lossy(&r.value).into_owned();
            }
        }
    }
    c.get_property(false, win, AtomEnum::WM_NAME, AtomEnum::STRING, 0, 256).ok().and_then(|r| r.reply().ok()).map(|r| String::from_utf8_lossy(&r.value).into_owned()).unwrap_or_default()
}
#[cfg(not(target_os = "linux"))]
pub fn window_title(_win: u32) -> String {
    String::new()
}

/// press one key (X11 keysym) in the window that has the focus now
#[cfg(target_os = "linux")]
pub fn press_key(sym: u32) -> Result<(), String> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::*;
    use x11rb::protocol::xtest::ConnectionExt as _;
    use x11rb::wrapper::ConnectionExt as _;
    let e = |x: &dyn std::fmt::Display| x.to_string();
    let (c, n) = x11rb::connect(None).map_err(|x| e(&x))?;
    let root = c.setup().roots[n].root;
    let (min, max) = (c.setup().min_keycode, c.setup().max_keycode);
    let map = c.get_keyboard_mapping(min, max - min + 1).map_err(|x| e(&x))?.reply().map_err(|x| e(&x))?;
    let per = (map.keysyms_per_keycode as usize).max(1);
    let k = map.keysyms.chunks(per).position(|k| k.first() == Some(&sym)).map(|i| min + i as u8).ok_or("that key is not on this keyboard map")?;
    c.xtest_fake_input(KEY_PRESS_EVENT, k, x11rb::CURRENT_TIME, root, 0, 0, 0).map_err(|x| e(&x))?;
    c.xtest_fake_input(KEY_RELEASE_EVENT, k, x11rb::CURRENT_TIME, root, 0, 0, 0).map_err(|x| e(&x))?;
    c.sync().map_err(|x| e(&x))?;
    Ok(())
}
#[cfg(not(target_os = "linux"))]
pub fn press_key(_sym: u32) -> Result<(), String> {
    Err("Typing for you works on Linux with X11.".into())
}

#[cfg(not(target_os = "linux"))]
pub fn paste_into(_target: u32) -> Result<(), String> {
    Err("Pasting for you works on Linux with X11.".into())
}

/// terminals paste with Ctrl+Shift+V
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn is_terminal(wm_class: &str) -> bool {
    ["terminal", "konsole", "xterm", "kitty", "alacritty", "tilix", "terminator", "wezterm", "urxvt", "st-256color", "foot", "guake", "tilda", "yakuake", "ghostty", "blackbox"]
        .iter()
        .any(|t| wm_class.contains(t))
}

// ------------------------------------------------------------------ the API used by the panel and the tray

fn items_of(v: &Value) -> Vec<Value> {
    v["items"].as_array().cloned().unwrap_or_default()
}

fn id_of(p: &Value) -> Result<String, String> {
    p["id"].as_str().filter(|s| !s.is_empty() && s.len() <= 32).map(str::to_string).ok_or_else(|| "Missing item.".to_string())
}

fn save_items(store: &Store, f: impl FnOnce(&mut Vec<Value>) -> Result<(), String>) -> Result<(), String> {
    let mut res = Ok(());
    store.modify(|m| {
        let mut items: Vec<Value> = m.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
        res = f(&mut items);
        if res.is_ok() {
            tidy_pics(&items);
            m.insert("items".into(), Value::Array(items));
        }
    })?;
    if res.is_ok() {
        bump();
    }
    res
}

pub fn text_of(store: &Store, id: &str) -> Option<String> {
    items_of(&store.get()).iter().find(|x| x["id"] == id).and_then(|x| x["text"].as_str().map(str::to_string))
}

/// copy an entry back onto the clipboard (used by the panel and the tray)
pub fn copy_id(store: &Store, id: &str) -> Result<(), String> {
    let v = store.get();
    let it = items_of(&v).into_iter().find(|x| x["id"] == id).ok_or("That entry is gone.")?;
    if it["img"] == true {
        return write_image(&pic_of(id).ok_or("That picture is gone.")?);
    }
    write_clipboard(it["text"].as_str().unwrap_or(""))
}

/// the newest entries for the tray menu: (id, one-line label)
pub fn recent(store: &Store, n: usize) -> Vec<(String, String)> {
    let all = items_of(&store.get());
    let v = view(&all, "");
    v.iter()
        .take(n)
        .filter_map(|x| {
            let id = x["id"].as_str()?.to_string();
            if x["img"] == true {
                return Some((id, format!("[picture {} x {}]", x["w"], x["h"])));
            }
            let full = all.iter().find(|i| i["id"] == x["id"]).and_then(|i| i["text"].as_str()).unwrap_or("");
            Some((id, one_line(full, 48)))
        })
        .collect()
}

fn set_cfg(store: &Store, patch: &Value) -> Result<Value, String> {
    let mut out = Cfg::default();
    store.modify(|m| {
        let mut c = m.get("cfg").and_then(Value::as_object).cloned().unwrap_or_default();
        if let Some(b) = patch["enabled"].as_bool() {
            c.insert("enabled".into(), json!(b));
        }
        if let Some(b) = patch["paused"].as_bool() {
            c.insert("paused".into(), json!(b));
        }
        if let Some(b) = patch["pics"].as_bool() {
            c.insert("pics".into(), json!(b));
        }
        if let Some(n) = patch["max"].as_u64() {
            c.insert("max".into(), json!((n as usize).clamp(MIN_MAX, MAX_MAX)));
        }
        if let Some(a) = patch["ignore"].as_array() {
            let words: Vec<Value> = a.iter().filter_map(|x| x.as_str()).map(|s| clip_chars(s.trim(), 80)).filter(|s| !s.is_empty()).take(50).map(Value::from).collect();
            c.insert("ignore".into(), Value::Array(words));
        }
        m.insert("cfg".into(), Value::Object(c));
        out = cfg_of(&Value::Object(m.clone()));
        let mut items: Vec<Value> = m.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
        trim_to(&mut items, out.max);
        m.insert("items".into(), Value::Array(items));
    })?;
    if let Ok(mut g) = CFG.lock() {
        *g = Some(out);
    }
    bump();
    Ok(Value::Null)
}

pub fn api(store: &Store, name: &str, p: &Value) -> Result<Value, String> {
    match name {
        "clip/get" => {
            let v = store.get();
            let c = cfg_of(&v);
            let q = p["q"].as_str().unwrap_or("");
            Ok(json!({
                "cfg": {"enabled": c.enabled, "paused": c.paused, "max": c.max, "ignore": c.ignore, "pics": c.pics},
                "items": view(&items_of(&v), q), "total": items_of(&v).len(),
                "tool": tool_name(),
            }))
        }
        "clip/set" => {
            set_cfg(store, &p["cfg"])?;
            api(store, "clip/get", &json!({}))
        }
        "clip/text" => text_of(store, &id_of(p)?).map(|t| json!({"text": t})).ok_or_else(|| "That entry is gone.".to_string()),
        "clip/copy" => {
            copy_id(store, &id_of(p)?)?;
            // picked in the `kempt clip` window: paste it where the person was, once the window has closed
            let armed = if p["paste"] == true { ARMED.lock().ok().and_then(|mut g| g.take()).filter(|a| a.1 > Instant::now()) } else { None };
            if let Some((target, _)) = armed {
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(250));
                    crate::service::close_popup();   // in case the page could not close itself
                    std::thread::sleep(Duration::from_millis(150));
                    let _ = paste_into(target);
                });
                return Ok(json!({"pasting": true}));
            }
            Ok(Value::Null)
        }
        "clip/popclose" => {
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_millis(300));
                crate::service::close_popup();
            });
            Ok(Value::Null)
        }
        // `kempt clip` says where the person was before its window opened
        "clip/arm" => {
            let t = p["target"].as_u64().unwrap_or(0) as u32;
            if let Ok(mut g) = ARMED.lock() {
                *g = if p["paste"] == false { None } else { Some((t, Instant::now() + Duration::from_secs(600))) };
            }
            Ok(Value::Null)
        }
        "clip/img" => pic_of(&id_of(p)?).map(|b| json!({"png": crate::shot::b64(&b)})).ok_or_else(|| "That picture is gone.".to_string()),
        "clip/pin" => {
            let (id, pin) = (id_of(p)?, p["pinned"] == true);
            save_items(store, |items| {
                let it = items.iter_mut().find(|x| x["id"] == id.as_str()).ok_or("That entry is gone.")?;
                it["pinned"] = json!(pin);
                Ok(())
            })?;
            Ok(Value::Null)
        }
        "clip/delete" => {
            let id = id_of(p)?;
            save_items(store, |items| {
                items.retain(|x| x["id"] != id.as_str());
                Ok(())
            })?;
            Ok(Value::Null)
        }
        "clip/edit" => {
            let (id, t) = (id_of(p)?, p["text"].as_str().ok_or("Missing text.")?.to_string());
            if t.trim().is_empty() || t.len() > MAX_TEXT {
                return Err("The text is empty or too long.".into());
            }
            save_items(store, |items| {
                let it = items.iter_mut().find(|x| x["id"] == id.as_str()).ok_or("That entry is gone.")?;
                if it["img"] == true {
                    return Err("A picture cannot be edited as text.".into());
                }
                it["text"] = json!(t);
                Ok(())
            })?;
            Ok(Value::Null)
        }
        "clip/clear" => {
            let all = p["all"] == true;
            save_items(store, |items| {
                if all { items.clear(); } else { items.retain(|x| x["pinned"] == true); }
                Ok(())
            })?;
            Ok(Value::Null)
        }
        _ => Err("Unknown clipboard action.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(items: &[Value]) -> Vec<String> {
        items.iter().map(|x| x["text"].as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn newest_first_and_the_same_text_moves_up_instead_of_repeating() {
        let mut v = Vec::new();
        for (i, t) in ["a", "b", "c"].iter().enumerate() {
            assert!(add_item(&mut v, t, i as u64, format!("id{i}"), 10));
        }
        assert_eq!(texts(&v), ["c", "b", "a"]);
        assert!(add_item(&mut v, "a", 9, "x".into(), 10));
        assert_eq!(texts(&v), ["a", "c", "b"]);
        assert!(!add_item(&mut v, "a", 10, "y".into(), 10), "already on top: nothing changes");
        assert_eq!(v.len(), 3);
    }

    #[test]
    fn blank_and_oversize_text_is_not_kept() {
        let mut v = Vec::new();
        assert!(!add_item(&mut v, "  \n\t ", 1, "a".into(), 10));
        assert!(!add_item(&mut v, &"x".repeat(MAX_TEXT + 1), 1, "a".into(), 10));
        assert!(add_item(&mut v, &"x".repeat(MAX_TEXT), 1, "a".into(), 10));
    }

    #[test]
    fn the_limit_drops_the_oldest_unpinned_and_never_a_pinned_one() {
        let mut v = Vec::new();
        for i in 0..5 {
            add_item(&mut v, &format!("t{i}"), i, format!("i{i}"), 3);
        }
        assert_eq!(texts(&v), ["t4", "t3", "t2"]);
        v[2]["pinned"] = json!(true);   // t2 is the oldest and pinned
        add_item(&mut v, "t5", 6, "i5".into(), 3);
        assert_eq!(texts(&v), ["t5", "t4", "t2"], "the pinned one stays; the oldest unpinned (t3) goes");
        add_item(&mut v, "t2", 7, "z".into(), 3);
        assert_eq!(v[0]["pinned"], true, "a copied-again pinned entry keeps its pin");
    }

    #[test]
    fn ignore_words_match_anywhere_and_ignore_case() {
        let w = vec!["password".to_string(), "  ".to_string(), "Secret".to_string()];
        assert!(ignored("my PassWord is x", &w));
        assert!(ignored("a secret thing", &w));
        assert!(!ignored("nothing to see", &w));
        assert!(!ignored("anything", &[]), "no words: nothing is ignored");
    }

    #[test]
    fn the_panel_list_puts_pinned_first_filters_and_cuts_long_text() {
        let mut v = Vec::new();
        for (i, t) in ["alpha", "beta", "gamma"].iter().enumerate() {
            add_item(&mut v, t, i as u64, format!("i{i}"), 10);
        }
        v[2]["pinned"] = json!(true);   // alpha, the oldest
        let l = view(&v, "");
        assert_eq!(l.iter().map(|x| x["text"].as_str().unwrap()).collect::<Vec<_>>(), ["alpha", "gamma", "beta"]);
        assert_eq!(view(&v, "ET").len(), 1, "search ignores case");
        add_item(&mut v, &"é".repeat(700), 99, "long".into(), 10);
        let l = view(&v, "");
        let long = l.iter().find(|x| x["id"] == "long").unwrap();
        assert_eq!(long["n"], 700);
        assert_eq!(long["cut"], true);
        assert_eq!(long["text"].as_str().unwrap().chars().count(), 600);
    }

    #[test]
    fn pictures_move_up_when_copied_again_and_have_their_own_limit() {
        let mut v = Vec::new();
        add_item(&mut v, "text", 1, "t".into(), 100);
        let (ch, id) = add_pic(&mut v, "fp1", 10, 20, 2, "p1".into(), 100);
        assert!(ch && id == "p1");
        add_pic(&mut v, "fp2", 1, 1, 3, "p2".into(), 100);
        let (ch, id) = add_pic(&mut v, "fp1", 10, 20, 4, "new".into(), 100);
        assert!(ch && id == "p1", "the same picture again keeps its entry (and file) and moves up");
        assert_eq!(v[0]["id"], "p1");
        let l = view(&v, "picture");
        assert_eq!(l.len(), 2, "searching 'picture' finds the pictures");
        assert_eq!(l[0]["img"], true);
        for i in 0..(MAX_PICS + 5) {
            add_pic(&mut v, &format!("x{i}"), 1, 1, 10 + i as u64, format!("x{i}"), 1000);
        }
        assert_eq!(v.iter().filter(|x| x["img"] == true).count(), MAX_PICS);
        assert!(v.iter().any(|x| x["text"] == "text"), "text entries are not pushed out by pictures");
        assert_ne!(fingerprint(b"abc"), fingerprint(b"abd"));
    }

    #[test]
    fn terminals_are_recognised_for_ctrl_shift_v() {
        assert!(is_terminal("gnome-terminal-server\0gnome-terminal-server\0"));
        assert!(is_terminal("kitty\0kitty\0"));
        assert!(!is_terminal("google-chrome\0google-chrome\0"));
        assert!(!is_terminal("code\0code\0"));
    }

    #[test]
    fn menu_labels_are_one_short_line() {
        assert_eq!(one_line("a \n\n  b\tc", 20), "a b c");
        assert_eq!(one_line(&"x".repeat(100), 10).chars().count(), 10);
        assert!(one_line(&"x".repeat(100), 10).ends_with('…'));
    }
}
