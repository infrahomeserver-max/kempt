//! Clipboard history (opt-in, off until you switch it on).
//!
//! While Kempt runs (also in the background after login, with no window), a small thread looks at the system clipboard through the
//! computer's own clipboard tool (`xclip` or `xsel` on X11, `wl-paste` on Wayland, `pbpaste` on a Mac, PowerShell on Windows) and
//! keeps the text it sees. Text only: pictures and files are never read. The list is stored encrypted (like the notes), never leaves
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
}

impl Default for Cfg {
    fn default() -> Cfg {
        Cfg { enabled: false, paused: false, max: DEF_MAX, ignore: Vec::new() }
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
    let mut out: Vec<&Value> = items.iter().filter(|x| q.is_empty() || x["text"].as_str().unwrap_or("").to_lowercase().contains(&q)).collect();
    out.sort_by_key(|x| (x["pinned"] != true, std::cmp::Reverse(x["ts"].as_u64().unwrap_or(0))));
    out.into_iter()
        .take(500)
        .map(|x| {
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
            let Some(t) = read_clipboard() else { continue };
            match &last {
                None => last = Some(t),
                Some(l) if *l == t => {}
                Some(_) => {
                    last = Some(t.clone());
                    if t.trim().is_empty() || t.len() > MAX_TEXT || ignored(&t, &c.ignore) || marked_secret() {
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
    let t = text_of(store, id).ok_or("That entry is gone.")?;
    write_clipboard(&t)
}

/// the newest entries for the tray menu: (id, one-line label)
pub fn recent(store: &Store, n: usize) -> Vec<(String, String)> {
    let all = items_of(&store.get());
    let v = view(&all, "");
    v.iter()
        .take(n)
        .filter_map(|x| {
            let id = x["id"].as_str()?.to_string();
            let full = all.iter().find(|i| i["id"] == x["id"]).and_then(|i| i["text"].as_str()).unwrap_or("");
            Some((id, one_line(full, 48)))
        })
        .collect()
}

pub fn set_paused(store: &Store, paused: bool) {
    let _ = set_cfg(store, &json!({"paused": paused}));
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
                "cfg": {"enabled": c.enabled, "paused": c.paused, "max": c.max, "ignore": c.ignore},
                "items": view(&items_of(&v), q), "total": items_of(&v).len(),
                "tool": tool_name(),
            }))
        }
        "clip/set" => {
            set_cfg(store, &p["cfg"])?;
            api(store, "clip/get", &json!({}))
        }
        "clip/text" => text_of(store, &id_of(p)?).map(|t| json!({"text": t})).ok_or_else(|| "That entry is gone.".to_string()),
        "clip/copy" => copy_id(store, &id_of(p)?).map(|_| Value::Null),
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
    fn menu_labels_are_one_short_line() {
        assert_eq!(one_line("a \n\n  b\tc", 20), "a b c");
        assert_eq!(one_line(&"x".repeat(100), 10).chars().count(), 10);
        assert!(one_line(&"x".repeat(100), 10).ends_with('…'));
    }
}
