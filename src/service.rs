//! Everything that lets Kempt keep working with no browser open: the single-instance file, desktop notifications and
//! sound for reminders, start-at-login, the own-window launcher and (on Linux) the tray icon.
//! All of it is best effort: if a helper program is missing, Kempt carries on without it.

use crate::plat;
use anyhow::{Result, bail};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

// ---------------------------------------------------------------- one running copy

pub struct Instance {
    pub port: u16,
    pub token: String,
}

fn instance_path() -> PathBuf {
    plat::config_dir().join("instance.json")
}

pub fn write_instance(port: u16, token: &str) {
    let p = instance_path();
    let _ = std::fs::create_dir_all(p.parent().unwrap());
    let _ = std::fs::write(&p, serde_json::json!({"port": port, "token": token, "pid": std::process::id()}).to_string());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
    }
}

/// One line per `kempt gui <file>` launch (what happened and why) in `launch.log`, newest last, at most 80 lines.
/// Meant for tracking down "I double-clicked and nothing opened"; contains file names only.
pub fn log_launch(msg: &str) {
    use std::io::Write;
    let p = plat::config_dir().join("launch.log");
    // launches can arrive in the same instant, so lines are appended (not rewritten); the file is cut down only when it grows past ~20 KB
    if std::fs::metadata(&p).is_ok_and(|m| m.len() > 20_000) {
        let old = std::fs::read_to_string(&p).unwrap_or_default();
        let lines: Vec<&str> = old.lines().collect();
        let keep = lines[lines.len().saturating_sub(80)..].join("\n");
        let _ = std::fs::write(&p, keep + "\n");
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut oo = std::fs::OpenOptions::new();
    oo.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        oo.mode(0o600);   // file names of what you opened: for you only
    }
    if let Ok(mut f) = oo.open(&p) {
        let _ = f.write_all(format!("{now} pid={} {msg}\n", std::process::id()).as_bytes());
    }
}

fn address_path() -> PathBuf {
    plat::config_dir().join("address.json")
}

/// The port and access token of the last run, kept so the same address works again after a restart (old links in the browser history and
/// bookmarks keep working). A separate private file: it is not part of the settings, so a settings backup never contains the token.
pub fn read_address() -> Option<(u16, String)> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(address_path()).ok()?).ok()?;
    let port = u16::try_from(v["port"].as_u64()?).ok().filter(|p| *p >= 1024)?;
    let tok = v["token"].as_str()?.to_string();
    (tok.len() == 32 && tok.bytes().all(|b| b.is_ascii_hexdigit())).then_some((port, tok))
}

pub fn write_address(port: u16, token: &str) {
    let p = address_path();
    let _ = std::fs::create_dir_all(p.parent().unwrap());
    let _ = std::fs::write(&p, serde_json::json!({"port": port, "token": token}).to_string());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
    }
}

pub fn forget_address() {
    let _ = std::fs::remove_file(address_path());
}

pub fn clear_instance() {
    let _ = std::fs::remove_file(instance_path());
}

static UNCLEAN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Called once at start, before this copy writes its own address. A leftover address file that nobody answers at means the last copy
/// did not end properly (killed, crashed, power loss, log-out): a normal quit removes the file. Then the start page may offer the old tabs.
pub fn note_previous_exit() {
    let Ok(text) = std::fs::read_to_string(instance_path()) else { return };
    let port = serde_json::from_str::<serde_json::Value>(&text).ok().and_then(|v| v["port"].as_u64()).map(|p| p as u16);
    let unclean = match port { Some(p) => !alive(p), None => true };
    UNCLEAN.store(unclean, std::sync::atomic::Ordering::Relaxed);
}

/// True once per improper end; `take` forgets it (the question was answered or timed out).
pub fn previous_exit_unclean(take: bool) -> bool {
    if take { UNCLEAN.swap(false, std::sync::atomic::Ordering::Relaxed) } else { UNCLEAN.load(std::sync::atomic::Ordering::Relaxed) }
}

fn alive(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_millis(400)) else { return false };
    let _ = s.set_read_timeout(Some(Duration::from_millis(800)));
    let _ = s.set_write_timeout(Some(Duration::from_millis(800)));
    if write!(s, "GET /ping HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\n\r\n").is_err() {
        return false;
    }
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    out.ends_with("kempt")
}

/// The Kempt that is already running for this user, if any.
pub fn running_instance() -> Option<Instance> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(instance_path()).ok()?).ok()?;
    let port = v["port"].as_u64()? as u16;
    let token = v["token"].as_str()?.to_string();
    if alive(port) { Some(Instance { port, token }) } else { None }
}

/// Ask the running copy to stop (`kempt stop`).
pub fn stop_running() -> Result<bool> {
    let Some(i) = running_instance() else { return Ok(false) };
    let mut s = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], i.port)), Duration::from_secs(1))?;
    let body = "{}";
    write!(s, "POST /api/service/quit HTTP/1.0\r\nHost: 127.0.0.1:{}\r\nX-Token: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}", i.port, i.token, body.len(), body)?;
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    Ok(true)
}

/// Call an API of the running copy (`kempt clip`, `kempt shot`) and return its JSON answer. Only ever 127.0.0.1.
pub fn call(i: &Instance, name: &str, body: &serde_json::Value) -> Result<serde_json::Value> {
    let mut s = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], i.port)), Duration::from_secs(1))?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(30)));
    let body = body.to_string();
    write!(s, "POST /api/{name} HTTP/1.0\r\nHost: 127.0.0.1:{}\r\nX-Token: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n", i.port, i.token, body.len())?;
    s.write_all(body.as_bytes())?;
    let mut out = String::new();
    s.read_to_string(&mut out)?;
    if !(out.starts_with("HTTP/1.0 200") || out.starts_with("HTTP/1.1 200")) {
        return Err(anyhow::anyhow!("the running Kempt did not accept '{name}' (an older version? quit it with: pkill -x kempt)"));
    }
    Ok(out.split("\r\n\r\n").nth(1).and_then(|b| serde_json::from_str::<serde_json::Value>(b).ok()).unwrap_or(serde_json::Value::Null))
}

/// Give files (or a tool name) to the Kempt window that is already open, so they appear there as new tabs.
/// False when there is no open window (nobody is looking) or anything fails: the caller then opens a new browser tab as before.
/// Give files to the Kempt window that is already open. Err says why that was not possible.
pub fn hand_over(i: &Instance, files: &[String], as_tabs: bool, view: Option<&str>, any: bool) -> Result<(), &'static str> {
    let Ok(mut s) = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], i.port)), Duration::from_secs(1)) else { return Err("could not reach the running Kempt") };
    let _ = s.set_read_timeout(Some(Duration::from_secs(60)));
    let body = serde_json::json!({"files": files, "tabs": as_tabs, "view": view, "any": any}).to_string();
    if write!(s, "POST /api/gui/open HTTP/1.0\r\nHost: 127.0.0.1:{}\r\nX-Token: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}", i.port, i.token, body.len(), body).is_err() {
        return Err("could not reach the running Kempt");
    }
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    if out.starts_with("HTTP/1.0 404") || out.starts_with("HTTP/1.1 404") {
        return Err("the running Kempt is an older version (quit it with: pkill -x kempt)");
    }
    match out.split("\r\n\r\n").nth(1).and_then(|b| serde_json::from_str::<serde_json::Value>(b).ok()) {
        Some(v) if v["delivered"] == true => Ok(()),
        Some(_) => Err("no Kempt window is listening (its browser tab was closed, or is frozen)"),
        None => Err("the running Kempt did not understand the request (older version? quit it with: pkill -x kempt)"),
    }
}

/// Best effort (Linux, X11): bring Kempt's browser tab to the front. A web page cannot do this itself, so this uses xdotool/wmctrl:
/// raise a window whose current tab is Kempt. It never presses keys in the browser: when the Kempt tab is not the one showing, a fresh tab is opened instead.
/// Silently does nothing without those tools, or when the browser runs natively on Wayland.
/// From `wmctrl -lx` output: the window id of a browser window whose title ends in "— Kempt" (the page title). Windows of other programs
/// whose title happens to contain those words are left alone.
pub fn pick_kempt_window(listing: &str) -> Option<String> {
    // what a browser appends to the page title; anything else after "Kempt" means it is some other page (a chat named "Kempt", say)
    const SUFFIX: [&str; 9] = ["google chrome", "chrome for testing", "chromium", "brave", "microsoft edge", "vivaldi", "opera", "mozilla firefox", "firefox"];
    // true when `rest` (the title after the word Kempt) is empty or just the browser's own name
    let browser_only = |rest: &str| {
        let r = rest.trim_start_matches([' ', '-', '\u{2013}', '\u{2014}']).to_lowercase();
        rest.trim().is_empty() || ((rest.starts_with(' ') || rest.starts_with('-')) && SUFFIX.iter().any(|b| r.starts_with(b)))
    };
    // two passes: a window showing an open document ("name — Kempt") beats one showing the welcome page ("Kempt - Google Chrome")
    for welcome in [false, true] {
        for line in listing.lines() {
            let low = line.to_lowercase();
            // the class column can contain spaces (profile paths), so look at the whole line rather than splitting it into columns
            // Kempt's own app window (`--app` with `--class=Kempt`): its class says Kempt and its title is the page title alone
            let own = low.split_whitespace().nth(2).is_some_and(|c| c.split('.').any(|p| p == "kempt"));
            if own && !welcome && (line.contains(" \u{2014} Kempt") || line.trim_end().ends_with(" Kempt")) {
                if let Some(id) = line.split_whitespace().next().filter(|i| i.starts_with("0x")) {
                    return Some(id.to_string());
                }
            }
            if !["chrom", "brave", "edge", "vivaldi", "firefox", "opera"].iter().any(|b| low.contains(b)) {
                continue;
            }
            let hit = if welcome {
                // the title starts with Kempt (right after the host column, so there is a space before it)
                line.match_indices(" Kempt").any(|(k, _)| !line[..k].trim_end().ends_with('\u{2014}') && browser_only(&line[k + 6..]) && line[..k].split_whitespace().count() >= 4)
            } else {
                line.match_indices(" \u{2014} Kempt").any(|(k, m)| browser_only(&line[k + m.len()..]))
            };
            if hit {
                if let Some(id) = line.split_whitespace().next().filter(|i| i.starts_with("0x")) {
                    return Some(id.to_string());
                }
            }
        }
    }
    None
}

/// Kempt's own app window in a `wmctrl -lx` listing (its class says Kempt), never a tab of your everyday browser: closing a window
/// that holds other tabs would close those too.
pub fn pick_own_window(listing: &str) -> Option<String> {
    for line in listing.lines() {
        let low = line.to_lowercase();
        let own = low.split_whitespace().nth(2).is_some_and(|c| c.split('.').any(|p| p == "kempt"));
        if own && (line.contains(" \u{2014} Kempt") || line.trim_end().ends_with(" Kempt")) {
            if let Some(id) = line.split_whitespace().next().filter(|i| i.starts_with("0x")) {
                return Some(id.to_string());
            }
        }
    }
    None
}

/// After a file was added to the open Kempt window: ask the window manager to bring that browser window to the front (a web page cannot
/// raise itself). Linux/X11 only, needs `wmctrl` or `xdotool`; sends no key presses. `KEMPT_RAISE=0` switches it off.
/// What `raise_until` found: the window is now in front, it was found but the desktop kept the focus elsewhere, no Kempt browser window
/// exists (yet), or neither wmctrl nor xdotool is installed (so nothing can be done from here).
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Raise {
    Raised,
    Found,
    NotFound,
    NoTools,
}


pub fn raise_window() {
    let _ = raise_until(1000);
}

/// Like `raise_window`, but keeps trying for up to `total_ms`: right after the browser was started its window does not exist yet.
pub fn raise_until(total_ms: u64) -> Raise {
    if std::env::var("KEMPT_RAISE").is_ok_and(|v| v == "0") {
        return Raise::Found;   // switched off by the user: behave as if nothing more can be done
    }
    #[cfg(target_os = "linux")]
    {
        use std::time::{Duration, Instant};
        fn run(cmd: &str, args: &[&str]) -> Option<String> {
            let o = Command::new(cmd).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
            if !o.status.success() {
                return None;
            }
            Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
        }
        // the id of the window that has the focus now, as a number (None when the window manager cannot tell)
        fn active() -> Option<u64> {
            let o = run("xprop", &["-root", "_NET_ACTIVE_WINDOW"])?;
            let h = o.rsplit("0x").next()?;
            u64::from_str_radix(h.trim(), 16).ok()
        }
        let num = |id: &str| u64::from_str_radix(id.trim_start_matches("0x"), 16).ok();
        let start = Instant::now();
        let mut wait = 150u64;
        let mut tries = 0;
        let session = format!("session={} display={} wayland={}", std::env::var("XDG_SESSION_TYPE").unwrap_or_default(), std::env::var("DISPLAY").unwrap_or_default(), std::env::var("WAYLAND_DISPLAY").unwrap_or_default());
        loop {
            std::thread::sleep(Duration::from_millis(wait));
            wait = 400;   // the page may still be setting its title
            tries += 1;
            if let Some(list) = run("wmctrl", &["-lx"]) {
                if let Some(id) = pick_kempt_window(&list) {
                    // try the ways a window manager may accept, and check each time whether the window really got the focus
                    let methods: [(&str, &[&str]); 3] = [("wmctrl -a", &["-i", "-a"]), ("wmctrl -R", &["-i", "-R"]), ("wmctrl -a again", &["-i", "-a"])];
                    for (k, (name, a)) in methods.iter().enumerate() {
                        let mut args: Vec<&str> = a.to_vec();
                        args.push(&id);
                        let ok = run("wmctrl", &args).is_some();
                        std::thread::sleep(Duration::from_millis(250));
                        let now = active();
                        if now.is_some() && now == num(&id) {
                            log_launch(&format!("raised {id} with {name} (try {tries}, {} ms)", start.elapsed().as_millis()));
                            return Raise::Raised;
                        }
                        if k == 0 {
                            // not in front yet: xdotool asks in another way, which some window managers honour when wmctrl is ignored
                            if run("xdotool", &["windowactivate", &id]).is_some() {
                                std::thread::sleep(Duration::from_millis(250));
                                if active().is_some() && active() == num(&id) {
                                    log_launch(&format!("raised {id} with xdotool windowactivate (try {tries})"));
                                            return Raise::Raised;
                                }
                            }
                        }
                        log_launch(&format!("asked for {id} with {name} (accepted={ok}) but the focus is on {:?}; {session}", now));
                    }
                    return Raise::Found;
                } else if tries == 1 || start.elapsed() >= Duration::from_millis(total_ms) {
                    let shown: Vec<&str> = list.lines().filter(|l| { let low = l.to_lowercase(); ["chrom", "brave", "edge", "vivaldi", "firefox", "kempt"].iter().any(|b| low.contains(b)) }).collect();
                    log_launch(&format!("no Kempt browser window in wmctrl yet (try {tries}); browser windows: {:?}; {session}", shown));
                }
            } else if let Some(ids) = run("xdotool", &["search", "--onlyvisible", "--name", " \u{2014} Kempt|^Kempt - "]) {
                if let Some(id) = ids.lines().last() {
                    if run("xdotool", &["windowactivate", id]).is_some() {
                        return Raise::Raised;
                    }
                }
            } else {
                log_launch("could not raise the window: neither wmctrl nor xdotool is installed (sudo apt install wmctrl) or the display is not reachable");
                return Raise::NoTools;
            }
            if start.elapsed() >= Duration::from_millis(total_ms) {
                return Raise::NotFound;
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = total_ms;
        #[cfg(windows)]
        {
            if raise_windows() {
                return Raise::Raised;
            }
        }
        Raise::Found   // other systems bring the browser forward themselves
    }
}

/// Windows: restore (when minimised) and bring forward the window whose title ends in "Kempt" (Kempt's own window, or a browser tab showing it).
#[cfg(windows)]
fn raise_windows() -> bool {
    use std::os::windows::process::CommandExt;
    let script = "Add-Type -Namespace K -Name W -MemberDefinition '[DllImport(\"user32.dll\")] public static extern bool ShowWindowAsync(IntPtr h, int c); [DllImport(\"user32.dll\")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport(\"user32.dll\")] public static extern bool IsIconic(IntPtr h);'; \
$d = [string][char]0x2014; $found = $false; \
foreach ($p in Get-Process) { if ($p.MainWindowHandle -ne 0 -and ($p.MainWindowTitle -match ('(' + $d + ' |^)Kempt( - [^-]+)?$'))) { if ([K.W]::IsIconic($p.MainWindowHandle)) { [void][K.W]::ShowWindowAsync($p.MainWindowHandle, 9) }; [void][K.W]::SetForegroundWindow($p.MainWindowHandle); $found = $true; break } }; \
if ($found) { 'yes' }";
    let mut c = Command::new("powershell");
    c.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script]).stdin(Stdio::null()).stderr(Stdio::null());
    c.creation_flags(0x0800_0000);
    c.output().map(|o| String::from_utf8_lossy(&o.stdout).contains("yes")).unwrap_or(false)
}

pub fn pct(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) { o.push(b as char) } else { o.push_str(&format!("%{b:02X}")) }
    }
    o
}

// ---------------------------------------------------------------- opening the interface

fn spawn_quiet(mut c: Command) -> bool {
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    match c.spawn() {
        Ok(mut ch) => {
            std::thread::spawn(move || {
                let _ = ch.wait();
            });
            true
        }
        Err(_) => false,
    }
}

/// Browsers Kempt can be told to use: (setting value, Chromium-based?, Linux commands, macOS app, Windows paths under Program Files / LocalAppData)
const BROWSERS: &[(&str, bool, &[&str], &str, &str)] = &[
    ("chrome", true, &["google-chrome", "google-chrome-stable"], "Google Chrome", "Google/Chrome/Application/chrome.exe"),
    ("edge", true, &["microsoft-edge", "microsoft-edge-stable"], "Microsoft Edge", "Microsoft/Edge/Application/msedge.exe"),
    ("brave", true, &["brave-browser", "brave"], "Brave Browser", "BraveSoftware/Brave-Browser/Application/brave.exe"),
    ("chromium", true, &["chromium", "chromium-browser"], "Chromium", "Chromium/Application/chrome.exe"),
    ("vivaldi", true, &["vivaldi", "vivaldi-stable"], "Vivaldi", "Vivaldi/Application/vivaldi.exe"),
    ("firefox", false, &["firefox"], "Firefox", "Mozilla Firefox/firefox.exe"),
    ("safari", false, &[], "Safari", ""),
];

/// Ids of the browsers found on this computer (in the order of `BROWSERS`).
pub fn installed_browsers() -> Vec<&'static str> {
    BROWSERS.iter().filter(|b| find_browser(b.0, false).is_some()).map(|b| b.0).collect()
}

/// Own window: what the user set, else on, unless they picked a browser that cannot make one (Firefox): then their browser wins.
pub fn own_window_default(st: &serde_json::Value) -> bool {
    match st["appwin"].as_bool() {
        Some(v) => v,
        None => {
            let b = st["browser"].as_str().unwrap_or("");
            b.is_empty() || b == "default" || BROWSERS.iter().any(|x| x.0 == b && x.1)
        }
    }
}

fn chosen_browser() -> String {
    crate::state::Store::new().get()["browser"].as_str().unwrap_or("").to_string()
}

/// Find an installed browser: (is Chromium-based, how to start it with a URL).
fn find_browser(want: &str, chromium_only: bool) -> Option<(bool, Command)> {
    for (id, chromium, bins, app, win) in BROWSERS {
        if (!want.is_empty() && *id != want) || (chromium_only && !chromium) {
            continue;
        }
        if cfg!(target_os = "macos") {
            if std::path::Path::new(&format!("/Applications/{app}.app")).exists() {
                let mut c = Command::new("open");
                c.args(["-na", app, "--args"]);
                return Some((*chromium, c));
            }
        } else if cfg!(windows) {
            for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
                if let Some(b) = std::env::var_os(var) {
                    let p = PathBuf::from(b).join(win);
                    if !win.is_empty() && p.is_file() {
                        return Some((*chromium, Command::new(p)));
                    }
                }
            }
        } else {
            for n in *bins {
                if let Some(p) = crate::external::find_bin(n) {
                    return Some((*chromium, Command::new(p)));
                }
            }
        }
    }
    None
}

/// Open `url` in a Chromium-based browser as an app window (its own window and taskbar entry, no tabs or address bar).
pub fn open_app_window(url: &str) -> bool {
    let want = chosen_browser();
    let want = if BROWSERS.iter().any(|b| b.0 == want && b.1) { want } else { String::new() };
    if let Some((_, mut c)) = find_browser(&want, true) {
        if cfg!(target_os = "linux") {
            // A browser profile of Kempt's own: with your everyday browser already running, a new window would join that browser and
            // carry its icon; a separate profile is a separate browser, so --class takes effect and the dock shows Kempt's icon
            // (StartupWMClass=Kempt in kempt.desktop). It never mixes with your own tabs either.
            let prog = c.get_program().to_string_lossy().to_string();
            let dir = match prog.strip_prefix("/snap/bin/") {
                Some(name) => crate::plat::home_dir().join("snap").join(name).join("common").join("kempt-app"),
                None => crate::plat::config_dir().join("app-browser"),
            };
            let _ = std::fs::create_dir_all(&dir);
            ensure_desktop_entry();
            c.arg(format!("--user-data-dir={}", dir.display()))
                .arg("--class=Kempt")
                .args(["--no-first-run", "--no-default-browser-check", "--disable-sync", "--disable-background-networking", "--disable-component-update", "--disable-default-apps"]);
        }
        c.args(window_place());
        c.arg(format!("--app={url}"));
        return spawn_quiet(c);
    }
    false
}

/// Where Kempt's own window was last time (the page writes it down as `winBox`): the browser forgets, since Kempt's address
/// changes every run. The place is used only when it is still on a connected screen (a monitor may be gone); the size always.
fn window_place() -> Vec<String> {
    let st = crate::state::Store::new().get();
    let b = &st["winBox"];
    let num = |k: &str| b[k].as_i64();
    if b["max"].as_bool() == Some(true) {
        return vec!["--start-maximized".into()];
    }
    let (Some(w), Some(h)) = (num("w"), num("h")) else { return vec![] };
    if !(400..=16000).contains(&w) || !(300..=16000).contains(&h) {
        return vec![];
    }
    let mut out = vec![format!("--window-size={w},{h}")];
    if let (Some(x), Some(y)) = (num("x"), num("y")) {
        #[cfg(target_os = "linux")]
        let on_screen = match crate::shot::screens() {
            Ok(v) => v.iter().any(|(r, _)| r.contains((x + 60) as i32, (y + 30) as i32)),
            Err(_) => true,   // cannot tell (Wayland): trust it
        };
        #[cfg(not(target_os = "linux"))]
        let on_screen = (-20000..=40000).contains(&x) && (-20000..=40000).contains(&y);
        if on_screen {
            out.push(format!("--window-position={x},{y}"));
        }
    }
    out
}

/// The dock and the task switcher find Kempt's icon through a kempt.desktop with StartupWMClass=Kempt. The installer puts one in place;
/// for a Kempt run from anywhere else (a build, a copied binary) write one to ~/.local/share/applications, with the icon next to it.
/// Nothing is changed when one exists already.
#[cfg(target_os = "linux")]
pub fn ensure_desktop_entry() {
    let home_data = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| plat::home_dir().join(".local").join("share"));
    let mut dirs = vec![home_data.clone()];
    let sys = std::env::var("XDG_DATA_DIRS").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    dirs.extend(sys.split(':').filter(|d| !d.is_empty()).map(PathBuf::from));
    if dirs.iter().any(|d| d.join("applications").join("kempt.desktop").is_file()) {
        return;
    }
    let Ok(exe) = exe() else { return };
    let icon = plat::config_dir().join("kempt.png");
    if !icon.is_file() {
        let _ = std::fs::write(&icon, crate::server::FAVICON_PNG);
    }
    let apps = home_data.join("applications");
    let _ = std::fs::create_dir_all(&apps);
    let text = format!(
        "[Desktop Entry]\nType=Application\nName=Kempt\nComment=View, search, fix and compare big JSON, XML and log files\nExec=\"{}\" gui %f\nIcon={}\nTerminal=false\nCategories=Utility;TextEditor;\nStartupWMClass=Kempt\nNoDisplay=false\n",
        exe.display(),
        icon.display()
    );
    let _ = std::fs::write(apps.join("kempt.desktop"), text);
}

#[cfg(not(target_os = "linux"))]
pub fn ensure_desktop_entry() {}

/// A small window of its own at (x, y), for the clipboard popup of `kempt clip`. It uses a separate browser profile so the size and
/// place are honoured (the browser you use every day ignores them for extra windows) and so it never mixes with your own tabs.
/// False when no Chrome-type browser is installed.
pub fn open_popup(url: &str, x: i32, y: i32, w: i32, h: i32) -> bool {
    let want = chosen_browser();
    let want = if BROWSERS.iter().any(|b| b.0 == want && b.1) { want } else { String::new() };
    let Some((_, mut c)) = find_browser(&want, true) else { return false };
    let prog = c.get_program().to_string_lossy().to_string();
    // a snap browser may only write below ~/snap/<name>/
    let dir = match prog.strip_prefix("/snap/bin/") {
        Some(name) => crate::plat::home_dir().join("snap").join(name).join("common").join("kempt-popup"),
        None => crate::plat::config_dir().join("popup-browser"),
    };
    let _ = std::fs::create_dir_all(&dir);
    c.arg(format!("--user-data-dir={}", dir.display()))
        .arg(format!("--app={url}"))
        .arg(format!("--window-size={w},{h}"))
        .arg(format!("--window-position={x},{y}"))
        .args(["--no-first-run", "--no-default-browser-check", "--disable-extensions", "--disable-sync", "--disable-background-networking", "--disable-component-update", "--disable-default-apps"]);
    if cfg!(target_os = "linux") {
        c.arg("--class=KemptClip");
    }
    spawn_quiet(c)
}

/// does this command line (from /proc) have the argument `arg` or, with `starts`, one that begins with it? Newer Chrome rewrites its own command
/// line as one text with spaces between the arguments, so both a zero byte and a space end an argument.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn cmd_has(cmd: &[u8], arg: &str, starts: bool) -> bool {
    let (a, end) = (arg.as_bytes(), |b: Option<&u8>| matches!(b, None | Some(0) | Some(b' ')));
    !a.is_empty() && cmd.windows(a.len()).enumerate().any(|(i, w)| w == a && end(if i == 0 { None } else { cmd.get(i - 1) }) && (starts || end(cmd.get(i + a.len()))))
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn popup_dirs() -> Vec<PathBuf> {
    let mut v = vec![crate::plat::config_dir().join("popup-browser")];
    if let Ok(rd) = std::fs::read_dir(crate::plat::home_dir().join("snap")) {
        for e in rd.flatten() {
            v.push(e.path().join("common").join("kempt-popup"));
        }
    }
    v
}

/// End the browser that runs with one of these profile folders (a normal shutdown, SIGTERM): that closes exactly its window and nothing else.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn close_profile(dirs: Vec<PathBuf>) -> bool {
    let mut closed = false;
    #[cfg(target_os = "linux")]
    {
        let marks: Vec<String> = dirs.iter().map(|d| format!("--user-data-dir={}", d.display())).collect();
        let Ok(rd) = std::fs::read_dir("/proc") else { return false };
        for e in rd.flatten() {
            let pid = e.file_name().to_string_lossy().to_string();
            if !pid.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let Ok(cmd) = std::fs::read(e.path().join("cmdline")) else { continue };
            if marks.iter().any(|m| cmd_has(&cmd, m, false)) && cmd_has(&cmd, "--app=", true) {
                let _ = Command::new("kill").args(["-TERM", &pid]).stdout(Stdio::null()).stderr(Stdio::null()).status();
                closed = true;
            }
        }
    }
    closed
}

/// Close the clipboard popup: its browser runs with a profile of its own. Used when an entry is picked, on Escape and when you click
/// elsewhere, in case the page could not close itself.
pub fn close_popup() {
    let _ = close_profile(popup_dirs());
}

/// Close Kempt's own window (the one opened with `--app`, which has a browser profile of its own). Returns false when there is no such
/// window: Kempt is then a tab of your everyday browser, which is never closed from here (that would close your other tabs too); the
/// caller asks the page to close its own tab instead.
pub fn close_app_window() -> bool {
    let mut v = vec![crate::plat::config_dir().join("app-browser")];
    if let Ok(rd) = std::fs::read_dir(crate::plat::home_dir().join("snap")) {
        for e in rd.flatten() {
            v.push(e.path().join("common").join("kempt-app"));
        }
    }
    if close_profile(v) {
        return true;
    }
    // not our own browser profile (another browser, a snap or flatpak path): ask the window manager to close the window, but only a
    // window that is Kempt's own (its class says Kempt), never a browser window with other tabs in it
    #[cfg(target_os = "linux")]
    if let Some(list) = Command::new("wmctrl").arg("-lx").stdin(Stdio::null()).stderr(Stdio::null()).output().ok().filter(|o| o.status.success()) {
        if let Some(id) = pick_own_window(&String::from_utf8_lossy(&list.stdout)) {
            let _ = Command::new("wmctrl").args(["-i", "-c", &id]).stdin(Stdio::null()).stderr(Stdio::null()).status();
            return true;
        }
    }
    false
}

/// Where Kempt's window is, for the tray menu: 0 none (or nothing to ask the window manager with), 1 open but behind, 2 open and in front.
/// While the tray menu is open the desktop may report the menu as the active window; such a reading (a menu, a popup, a tooltip) is
/// ignored and the last real answer kept, so opening the menu does not change what it offers.
pub fn window_state() -> u8 {
    #[cfg(target_os = "linux")]
    {
        use std::sync::atomic::{AtomicU8, Ordering};
        static LAST: AtomicU8 = AtomicU8::new(1);
        let Some(o) = Command::new("wmctrl").arg("-lx").stdin(Stdio::null()).stderr(Stdio::null()).output().ok().filter(|o| o.status.success()) else { return 0 };
        let Some(id) = pick_kempt_window(&String::from_utf8_lossy(&o.stdout)) else { return 0 };
        let want = u64::from_str_radix(id.trim_start_matches("0x"), 16).unwrap_or(0);
        let out = |a: &[&str]| Command::new("xprop").args(a).stdin(Stdio::null()).stderr(Stdio::null()).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).to_string());
        let Some(act) = out(&["-root", "_NET_ACTIVE_WINDOW"]).and_then(|t| u64::from_str_radix(t.rsplit("0x").next()?.trim(), 16).ok()) else { return LAST.load(Ordering::Relaxed).max(1) };
        let v = if act == want {
            2
        } else if act == 0 {
            LAST.load(Ordering::Relaxed).max(1)
        } else {
            // a menu or popup taking the focus is not "Kempt went behind"
            let kind = out(&["-id", &format!("0x{act:x}"), "_NET_WM_WINDOW_TYPE"]).unwrap_or_default();
            if kind.contains("_MENU") || kind.contains("POPUP") || kind.contains("TOOLTIP") || kind.contains("NOTIFICATION") || kind.contains("DOCK") { LAST.load(Ordering::Relaxed).max(1) } else { 1 }
        };
        LAST.store(v, Ordering::Relaxed);
        v
    }
    #[cfg(not(target_os = "linux"))]
    0
}

/// Open the interface the way the user prefers: own window if asked for (and a Chromium browser exists), else the browser chosen in
/// Settings, else the system default.
pub fn opening_lock() -> PathBuf {
    plat::config_dir().join("opening.lock")
}

fn lock_age() -> Option<u64> {
    std::fs::metadata(opening_lock()).ok()?.modified().ok()?.elapsed().ok().map(|d| d.as_secs())
}

fn alive_path() -> PathBuf {
    plat::config_dir().join("alive")
}

/// Called whenever a Kempt tab talks to the server (at most one write every 20 s). The file's age tells the next start whether tabs
/// were open a moment ago: such a tab finds the restarted Kempt by itself (same address), so no new tab should be opened beside it.
pub fn note_alive() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if now.saturating_sub(LAST.load(Ordering::Relaxed)) < 20 {
        return;
    }
    LAST.store(now, Ordering::Relaxed);
    let _ = std::fs::create_dir_all(plat::config_dir());
    let _ = std::fs::write(alive_path(), b"");
}

/// True if a Kempt tab was talking to the server within the last half hour (so it may come back by itself after a restart).
pub fn tabs_may_return() -> bool {
    std::fs::metadata(alive_path()).ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() < 30 * 60)
}

/// Mark that a tab is being opened (or looked for) right now, so a second launch waits for it instead of opening its own.
pub fn mark_opening() {
    let _ = std::fs::write(opening_lock(), b"");
}

/// True if a browser tab for Kempt was opened by a `kempt gui` launch within the last 20 seconds.
pub fn opening_recently() -> bool {
    lock_age().is_some_and(|a| a < 20)
}

/// Several launches can arrive in the same instant (double-clicking a few times while the browser starts). Exactly one of them gets
/// `true` here and opens the browser tab; the others wait for that tab to load and hand their files to it.
pub fn claim_opening() -> bool {
    use std::fs::OpenOptions;
    if lock_age().is_some_and(|a| a >= 20) {
        let _ = std::fs::remove_file(opening_lock());
    }
    OpenOptions::new().write(true).create_new(true).open(opening_lock()).is_ok()
}

/// Tell the running Kempt that a fresh browser tab is about to open: Kempt tabs nobody can see step aside.
pub fn retire_hidden(i: &Instance) {
    if let Ok(mut s) = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], i.port)), Duration::from_secs(1)) {
        let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
        let _ = write!(s, "POST /api/gui/retire HTTP/1.0\r\nHost: 127.0.0.1:{}\r\nX-Token: {}\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{{}}", i.port, i.token);
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
    }
}

/// is the small window with this address part (such as `popup=today`) open right now?
#[cfg(target_os = "linux")]
fn popup_shows(part: &str) -> bool {
    let marks: Vec<String> = popup_dirs().iter().map(|d| format!("--user-data-dir={}", d.display())).collect();
    let Ok(rd) = std::fs::read_dir("/proc") else { return false };
    rd.flatten().any(|e| {
        let Ok(cmd) = std::fs::read(e.path().join("cmdline")) else { return false };
        marks.iter().any(|m| cmd_has(&cmd, m, false)) && cmd_has(&cmd, "--app=", true) && String::from_utf8_lossy(&cmd).contains(part)
    })
}

/// where a small window goes: centred on the click, below it when the panel is at the top of the screen and above it when it is at the bottom
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn popup_place((x, y): (i32, i32), (sw, sh): (i32, i32), (w, h): (i32, i32)) -> (i32, i32) {
    let py = if y > sh / 2 { y - h - 24 } else { y + 24 };
    ((x - w / 2).clamp(8, (sw - w - 8).max(8)), py.clamp(8, (sh - h - 8).max(8)))
}

/// when the small window last closed because the person clicked somewhere else. A click on the tray icon is also "somewhere else": the window closes,
/// and that same click must not open it again.
static TODAY_AWAY: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

pub fn today_went_away() {
    if let Ok(mut g) = TODAY_AWAY.lock() {
        *g = Some(std::time::Instant::now());
    }
}

/// "Today" in the tray menu, and a click on the tray icon while no Kempt window is open: today's events, the checklist and the clock in a small window. A second click closes it.
#[cfg(target_os = "linux")]
fn today_popup(url: &str, own: bool) {
    if popup_shows("popup=today") {
        close_popup();
        return;
    }
    if TODAY_AWAY.lock().is_ok_and(|g| g.is_some_and(|t| t.elapsed() < Duration::from_millis(900))) {
        return;
    }
    // as high as what it shows needed last time (the page measures it), so it opens at the right size
    let h = crate::state::Store::new().get()["todayH"].as_i64().unwrap_or(420).clamp(240, 640) as i32;
    let w = 380;
    let (_, x, y, sw, sh) = crate::clip::where_you_are().unwrap_or((0, 1900, 0, 1920, 1080));
    let (px, py) = popup_place((x, y), (sw, sh), (w, h));
    if !open_popup(&format!("{url}&popup=today"), px, py, w, h) {
        tray_open("", url, own); // no browser that can show a small window: open Kempt, as before
    }
}

/// The tray's "Open": the same as starting `kempt gui` again. The tab that is already open comes to the front (and shows the view asked for);
/// a new tab is opened only when none is open. Falls back to opening one directly if this program cannot be started.
pub fn tray_open(suffix: &str, url: &str, own: bool) {
    let mut c = Command::new(std::env::current_exe().unwrap_or_else(|_| "kempt".into()));
    c.arg("gui");
    if let Some(v) = suffix.strip_prefix("&view=") {
        c.args(["--view", v]);
    }
    if !spawn_quiet(c) {
        open_ui(&format!("{url}{suffix}"), own);
    }
}

pub fn open_ui(url: &str, own_window: bool) {
    let _ = std::fs::write(opening_lock(), b"");   // a tab is being opened right now (see claim_opening)
    if own_window && open_app_window(url) {
        return;
    }
    let want = chosen_browser();
    if !want.is_empty() {
        if let Some((_, mut c)) = find_browser(&want, false) {
            c.arg(url);
            if spawn_quiet(c) {
                return;
            }
        }
    }
    plat::open_browser(url);
}

// ---------------------------------------------------------------- desktop notification and sound

fn override_cmd(var: &str) -> Option<String> {
    std::env::var(var).ok().filter(|v| !v.is_empty())
}

pub fn notify_available() -> bool {
    override_cmd("KEMPT_NOTIFY_CMD").is_some()
        || if cfg!(windows) || cfg!(target_os = "macos") { true } else { crate::external::find_bin("notify-send").is_some() }
}

pub fn sound_available() -> bool {
    override_cmd("KEMPT_SOUND_CMD").is_some() || player().is_some()
}

fn player() -> Option<(PathBuf, Vec<&'static str>)> {
    if cfg!(windows) {
        return crate::external::find_bin("powershell").map(|p| (p, vec![]));
    }
    if cfg!(target_os = "macos") {
        return Some((PathBuf::from("/usr/bin/afplay"), vec![]));
    }
    for (n, a) in [("paplay", vec![]), ("pw-play", vec![]), ("aplay", vec!["-q"]), ("play", vec!["-q"]), ("ffplay", vec!["-nodisp", "-autoexit", "-loglevel", "quiet"])] {
        if let Some(p) = crate::external::find_bin(n) {
            return Some((p, a));
        }
    }
    None
}

pub fn notify(title: &str, body: &str) -> bool {
    if let Some(cmd) = override_cmd("KEMPT_NOTIFY_CMD") {
        let mut c = Command::new(cmd);
        c.arg(title).arg(body);
        return spawn_quiet(c);
    }
    if cfg!(windows) {
        let script = "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null; \
            $t = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); \
            $n = $t.GetElementsByTagName('text'); $n.Item(0).AppendChild($t.CreateTextNode($env:KEMPT_T)) > $null; $n.Item(1).AppendChild($t.CreateTextNode($env:KEMPT_B)) > $null; \
            $id = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe'; \
            [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($id).Show([Windows.UI.Notifications.ToastNotification]::new($t))";
        let mut c = Command::new("powershell");
        c.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script]).env("KEMPT_T", title).env("KEMPT_B", body);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000);
        }
        return spawn_quiet(c);
    }
    if cfg!(target_os = "macos") {
        let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        let mut c = Command::new("osascript");
        c.args(["-e", &format!("display notification \"{}\" with title \"{}\"", esc(body), esc(title))]);
        return spawn_quiet(c);
    }
    let Some(bin) = crate::external::find_bin("notify-send") else { return false };
    let mut c = Command::new(bin);
    c.args(["--app-name=Kempt", "--icon=kempt", "--urgency=normal", title, body]);
    spawn_quiet(c)
}

/// A notice with an "Edit" button that lasts about six seconds. True when Edit was clicked.
/// Needs notify-send with --action (libnotify 0.8); an older one just shows the plain notice.
pub fn notify_edit(title: &str, body: &str) -> bool {
    use std::io::Read;
    use std::process::Stdio;
    use std::time::{Duration, Instant};
    let mut c = if let Some(cmd) = override_cmd("KEMPT_NOTIFY_CMD") {
        let mut c = Command::new(cmd);
        c.arg(title).arg(body).arg("edit");
        c
    } else if cfg!(windows) || cfg!(target_os = "macos") {
        notify(title, body);
        return false;
    } else {
        let Some(bin) = crate::external::find_bin("notify-send") else { return false };
        let mut c = Command::new(bin);
        c.args(["--app-name=Kempt", "--icon=kempt", "--expire-time=6000", "--action=edit=Edit", "--wait", title, body]);
        c
    };
    let Ok(mut ch) = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return false };
    let end = Instant::now() + Duration::from_secs(8);
    let status = loop {
        match ch.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = ch.kill();
                let _ = ch.wait();
                break None;
            }
        }
    };
    match status {
        Some(s) if s.success() => {
            let mut out = String::new();
            if let Some(mut o) = ch.stdout.take() {
                let _ = o.read_to_string(&mut out);
            }
            out.trim() == "edit"
        }
        Some(_) => {
            // an older notify-send does not know --action: show the plain notice instead
            notify(title, body);
            false
        }
        None => false,
    }
}

/// Three short tones as a 16-bit mono WAV (no sound file ships with Kempt).
fn alert_wav() -> Vec<u8> {
    let rate = 22050u32;
    let mut pcm: Vec<i16> = vec![];
    for (f, ms) in [(880.0f32, 180), (880.0, 180), (1175.0, 260)] {
        let n = (rate as usize * ms) / 1000;
        for i in 0..n {
            let t = i as f32 / rate as f32;
            let env = (i.min(n - i) as f32 / (rate as f32 * 0.02)).min(1.0);
            pcm.push((env * 0.35 * (2.0 * std::f32::consts::PI * f * t).sin() * i16::MAX as f32) as i16);
        }
        pcm.extend(std::iter::repeat_n(0, rate as usize * 90 / 1000));
    }
    let data_len = (pcm.len() * 2) as u32;
    let mut w = Vec::with_capacity(44 + data_len as usize);
    w.extend(b"RIFF");
    w.extend((36 + data_len).to_le_bytes());
    w.extend(b"WAVEfmt ");
    w.extend(16u32.to_le_bytes());
    w.extend(1u16.to_le_bytes());
    w.extend(1u16.to_le_bytes());
    w.extend(rate.to_le_bytes());
    w.extend((rate * 2).to_le_bytes());
    w.extend(2u16.to_le_bytes());
    w.extend(16u16.to_le_bytes());
    w.extend(b"data");
    w.extend(data_len.to_le_bytes());
    for s in pcm {
        w.extend(s.to_le_bytes());
    }
    w
}

pub fn play_alert() -> bool {
    let wav = plat::config_dir().join("alert.wav");
    if !wav.exists() {
        let _ = std::fs::create_dir_all(wav.parent().unwrap());
        if std::fs::write(&wav, alert_wav()).is_err() {
            return false;
        }
    }
    if let Some(cmd) = override_cmd("KEMPT_SOUND_CMD") {
        let mut c = Command::new(cmd);
        c.arg(&wav);
        return spawn_quiet(c);
    }
    let Some((bin, args)) = player() else { return false };
    let mut c = Command::new(bin);
    if cfg!(windows) {
        c.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &format!("(New-Object Media.SoundPlayer '{}').PlaySync()", wav.display())]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000);
        }
    } else {
        c.args(args).arg(&wav);
    }
    spawn_quiet(c)
}

// ---------------------------------------------------------------- start at login

fn exe() -> Result<PathBuf> {
    Ok(std::env::current_exe()?)
}

fn linux_autostart_file() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| plat::home_dir().join(".config")).join("autostart").join("kempt.desktop")
}

fn mac_agent_file() -> PathBuf {
    plat::home_dir().join("Library").join("LaunchAgents").join("io.kempt.agent.plist")
}

pub fn autostart_on() -> bool {
    if cfg!(windows) {
        Command::new("reg").args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "Kempt"]).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
    } else if cfg!(target_os = "macos") {
        mac_agent_file().exists()
    } else {
        linux_autostart_file().exists()
    }
}

pub fn set_autostart(on: bool) -> Result<()> {
    if cfg!(windows) {
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        let st = if on {
            Command::new("reg").args(["add", key, "/v", "Kempt", "/t", "REG_SZ", "/d", &format!("\"{}\" gui --background --detach", exe()?.display()), "/f"]).stdout(Stdio::null()).stderr(Stdio::null()).status()?
        } else {
            let _ = Command::new("reg").args(["delete", key, "/v", "Kempt", "/f"]).stdout(Stdio::null()).stderr(Stdio::null()).status();
            return Ok(());
        };
        if !st.success() {
            bail!("could not write the Windows startup entry");
        }
    } else if cfg!(target_os = "macos") {
        let f = mac_agent_file();
        if on {
            std::fs::create_dir_all(f.parent().unwrap())?;
            let e = exe()?.display().to_string();
            std::fs::write(&f, format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>Label</key><string>io.kempt.agent</string>\n<key>ProgramArguments</key><array><string>{e}</string><string>gui</string><string>--background</string></array>\n<key>RunAtLoad</key><true/>\n</dict></plist>\n"))?;
        } else {
            let _ = std::fs::remove_file(&f);
        }
    } else {
        let f = linux_autostart_file();
        if on {
            std::fs::create_dir_all(f.parent().unwrap())?;
            std::fs::write(&f, format!("[Desktop Entry]\nType=Application\nName=Kempt (reminders)\nComment=Keeps Kempt reminders and the tray icon running\nExec=\"{}\" gui --background\nIcon=kempt\nTerminal=false\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n", exe()?.display()))?;
        } else {
            let _ = std::fs::remove_file(&f);
        }
    }
    Ok(())
}

/// Start a copy of ourselves in the background, detached from this terminal, and return.
pub fn spawn_detached() -> Result<()> {
    let mut c = Command::new(exe()?);
    c.args(["gui", "--background"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000 | 0x0000_0008);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    c.spawn()?;
    Ok(())
}

// ---------------------------------------------------------------- tray icon (Linux: StatusNotifierItem)

/// the K as a single colour on a clear background, so it takes the colour of the panel like the other tray icons
/// (white on a dark panel, near-black on a light one); the shape is the logo's, built into the program
const TRAY32_ALPHA: &[u8] = include_bytes!("../packaging/tray32.alpha");

pub fn tray_mono_argb(dark_glyph: bool) -> Vec<u8> {
    let c: u8 = if dark_glyph { 0x24 } else { 0xff };
    let mut out = Vec::with_capacity(32 * 32 * 4);
    for a in TRAY32_ALPHA.iter().take(32 * 32) {
        out.extend([*a, c, c, c]);
    }
    out
}

/// true on a light panel. GNOME and Ubuntu keep the top bar dark in every theme, so only other desktops follow the light setting.
#[cfg(target_os = "linux")]
pub fn tray_wants_dark_glyph() -> bool {
    let desk = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase();
    if desk.contains("gnome") || desk.contains("unity") || desk.contains("budgie") || desk.contains("pantheon") {
        return false;
    }
    let get = |k: &str| {
        std::process::Command::new("gsettings").args(["get", "org.gnome.desktop.interface", k]).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase()).unwrap_or_default()
    };
    let scheme = get("color-scheme");
    if scheme.contains("prefer-dark") {
        return false;
    }
    if scheme.contains("prefer-light") {
        return true;
    }
    let gtk = get("gtk-theme");
    !gtk.is_empty() && !gtk.contains("dark")
}

#[cfg(target_os = "linux")]
pub fn start_tray(url: String, own_window: bool, clip: std::sync::Arc<crate::state::Store>, page_open: Box<dyn Fn() -> bool + Send + Sync>) {
    use ksni::blocking::TrayMethods;
    struct Tray {
        url: String,
        own: bool,
        clip: std::sync::Arc<crate::state::Store>,
        on: bool,
        recent: Vec<(String, String)>,
        win: u8,
        page_open: Box<dyn Fn() -> bool + Send + Sync>,
    }
    impl Tray {
        fn refresh(&mut self) {
            let c = crate::clip::cfg_of(&self.clip.get());
            self.on = c.enabled;
            self.recent = if c.enabled { crate::clip::recent(&self.clip, 10) } else { Vec::new() };
        }
    }
    impl ksni::Tray for Tray {
        fn id(&self) -> String {
            "kempt".into()
        }
        fn title(&self) -> String {
            "Kempt".into()
        }
        fn icon_name(&self) -> String {
            String::new()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            vec![ksni::Icon { width: 32, height: 32, data: tray_mono_argb(tray_wants_dark_glyph()) }]
        }
        fn activate(&mut self, _x: i32, _y: i32, _token: Option<String>) {
            if self.win != 0 || (self.page_open)() {
                tray_open("", &self.url, self.own);
                return;
            }
            let (url, own) = (self.url.clone(), self.own);
            std::thread::spawn(move || today_popup(&url, own));
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            use ksni::menu::*;
            let item = |label: &str, suffix: &'static str| -> ksni::MenuItem<Self> {
                StandardItem { label: label.into(), activate: Box::new(move |t: &mut Self, _tok: Option<String>| tray_open(suffix, &t.url, t.own)), ..Default::default() }.into()
            };
            // the two things used most come first, with the key that opens them from any app (GNOME); no pause here:
            // the clipboard window has its own on/off switch; Quit Kempt is the last item
            let key = |w: &str| crate::desk::key_label(w).map(|k| format!("   ({k})")).unwrap_or_default();
            let run_me = |args: &'static [&'static str]| -> bool {
                if let Ok(me) = std::env::current_exe() {
                    if let Ok(mut ch) = std::process::Command::new(me).args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() {
                        std::thread::spawn(move || ch.wait());   // no zombie left behind
                        return true;
                    }
                }
                false
            };
            let mut v: Vec<ksni::MenuItem<Self>> = Vec::new();
            // the small window of the double-click: on GNOME and Ubuntu one click on the icon only opens this menu
            v.push(StandardItem { label: "Today".into(), activate: Box::new(|t: &mut Self, _tok: Option<String>| { let (url, own) = (t.url.clone(), t.own); std::thread::spawn(move || today_popup(&url, own)); }), ..Default::default() }.into());
            if self.on {
                // the small clipboard window at the mouse, the same as the key: pick an entry and it is pasted where you were
                v.push(StandardItem { label: format!("Clipboard history{}", key("clip")), activate: Box::new(move |t: &mut Self, _tok: Option<String>| { if !run_me(&["clip"]) { tray_open("&view=clip", &t.url, t.own); } }), ..Default::default() }.into());
            } else {
                v.push(item(&format!("Clipboard history{}", key("clip")), "&view=clip"));
            }
            if self.on {
                v.push(StandardItem { label: "Vault".into(), activate: Box::new(move |t: &mut Self, _tok: Option<String>| { if !run_me(&["vault"]) { tray_open("&view=vault", &t.url, t.own); } }), ..Default::default() }.into());
            } else {
                v.push(item("Vault", "&view=vault"));
            }
            // Kempt's own screenshot (see shot.rs) runs as `kempt shot` so the tray menu can close first
            v.push(StandardItem { label: format!("Take screenshot{}", key("shot")), activate: Box::new(move |_, _tok: Option<String>| { run_me(&["shot"]); }), ..Default::default() }.into());
            v.push(MenuItem::Separator);
            v.push(item("Checklist & reminders", "&view=notes"));
            v.push(item("World clock", "&view=clock"));
            v.push(MenuItem::Separator);
            // what is offered follows where the window is now: nothing open, open behind other windows, or in front
            let close = StandardItem {
                label: if self.own { "Close Kempt window".into() } else { "Close Kempt tab".into() },
                activate: Box::new(|_, _tok: Option<String>| {
                    std::thread::spawn(|| {
                        let Some(i) = running_instance() else { return };
                        match call(&i, "service/close_window", &serde_json::json!({})) {
                            Ok(v) if v["ok"] == true => log_launch("tray: closed the Kempt window"),
                            Ok(_) => { notify("Kempt", "The window was not closed: some tab has changes you have not saved."); }
                            Err(e) => { log_launch(&format!("tray: close window failed: {e}")); let _ = notify("Kempt", "The window could not be closed."); }
                        }
                    });
                }),
                ..Default::default()
            };
            let front = StandardItem { label: "Bring Kempt to front".into(), activate: Box::new(|_, _tok: Option<String>| { std::thread::spawn(raise_window); }), ..Default::default() };
            match (self.win, self.own) {
                (1, false) => { v.push(front.into()); v.push(close.into()); }
                (2, false) => v.push(close.into()),
                (1, true) => { v.push(front.into()); v.push(close.into()); }
                (2, true) => v.push(close.into()),
                _ => v.push(item("Open Kempt", "")),
            }
            // the one way to end everything from the tray: the window, the server and this icon. Refused (with a note) while a tab has unsaved changes.
            v.push(MenuItem::Separator);
            v.push(StandardItem {
                label: "Quit Kempt".into(),
                activate: Box::new(|_, _tok: Option<String>| {
                    std::thread::spawn(|| {
                        let Some(i) = running_instance() else { std::process::exit(0) };
                        match call(&i, "service/quit", &serde_json::json!({"check": true})) {
                            Ok(v) if v["ok"] == true => log_launch("tray: quit"),
                            Ok(_) => { notify("Kempt", "Kempt was not closed: some tab has changes you have not saved. Save them or close them first."); }
                            Err(e) => { log_launch(&format!("tray: quit failed: {e}")); let _ = notify("Kempt", "Kempt could not be closed."); }
                        }
                    });
                }),
                ..Default::default()
            }.into());
            v
        }
    }
    std::thread::spawn(move || {
        // no tray host on this desktop (or no session bus)? then there is simply no icon
        let mut t = Tray { url, own: own_window, clip, on: false, recent: Vec::new(), win: 0, page_open };
        t.refresh();
        if let Ok(h) = t.spawn() {
            // keep the clipboard submenu current: refresh whenever the history or its settings change
            let mut seen = crate::clip::CHANGES.load(std::sync::atomic::Ordering::SeqCst);
            let mut tick = 0u32;
            loop {
                std::thread::sleep(std::time::Duration::from_millis(800));
                let now = crate::clip::CHANGES.load(std::sync::atomic::Ordering::SeqCst);
                if now != seen {
                    seen = now;
                    if h.update(|t: &mut Tray| t.refresh()).is_none() {
                        break;
                    }
                }
                tick += 1;
                if tick % 2 == 0 {
                    let w = window_state();
                    // the setting can change while Kempt runs: the menu follows it (own window: close the window; tab: close the tab)
                    let o = own_window_default(&crate::state::Store::new().get());
                    if h.update(|t: &mut Tray| { let changed = t.win != w || t.own != o; t.win = w; t.own = o; changed }).is_none() {
                        break;
                    }
                }
            }
            std::mem::forget(h);
            loop {
                std::thread::park();
            }
        }
    });
}

#[cfg(not(target_os = "linux"))]
pub fn start_tray(_url: String, _own_window: bool, _clip: std::sync::Arc<crate::state::Store>, _page_open: Box<dyn Fn() -> bool + Send + Sync>) {}

#[cfg(test)]
mod tests {
    #[test]
    fn release_tags() {
        use super::valid_tag;
        assert!(valid_tag("v0.2.16") && valid_tag("1.0") && valid_tag("V10.20.30.4"));
        assert!(!valid_tag("") && !valid_tag("v") && !valid_tag("v1.2.3-beta") && !valid_tag("v1..2") && !valid_tag("<b>1</b>") && !valid_tag("v1.2.3.4.5") && !valid_tag("1.2\n3"));
    }
    #[test]
    fn repo_names() {
        use super::valid_repo;
        assert!(valid_repo("alice/kempt") && valid_repo("a-b/c.d_e"));
        assert!(!valid_repo("alice") && !valid_repo("a/b/c") && !valid_repo("a/b?x=1") && !valid_repo("/b") && !valid_repo("a b/c") && !valid_repo("../x\u{0}/y") && !valid_repo("../..") && !valid_repo("./."));
    }
    #[test]
    fn version_order() {
        use super::is_newer;
        assert!(is_newer("v0.4.14", "0.4.13"));
        assert!(is_newer("0.5.0", "0.4.13"));
        assert!(is_newer("v0.4.13", "0.4.9"));
        assert!(!is_newer("0.4.13", "0.4.13"));
        assert!(!is_newer("v0.4.9", "0.4.13"));
        assert!(is_newer("1.0", "0.9.9"));
        assert!(!is_newer("nonsense", "0.4.13"));
    }

    use super::*;

    #[test]
    fn wav_is_well_formed() {
        let w = alert_wav();
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(&w[8..16], b"WAVEfmt ");
        let data_len = u32::from_le_bytes(w[40..44].try_into().unwrap()) as usize;
        assert_eq!(w.len(), 44 + data_len);
        assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize, 36 + data_len);
        assert!(w[44..].iter().any(|b| *b != 0), "not silent");
    }

    #[test]
    fn tray_icon_is_one_colour_on_a_clear_background() {
        let w = tray_mono_argb(false);
        let d = tray_mono_argb(true);
        assert_eq!(w.len(), 32 * 32 * 4);
        assert_eq!(w[0], 0, "corner is transparent");
        assert!(w.chunks(4).any(|p| p[0] == 255), "the K is solid somewhere");
        assert!(w.chunks(4).all(|p| p[1] == 255 && p[2] == 255 && p[3] == 255), "white for a dark panel");
        assert!(d.chunks(4).all(|p| p[1] < 64), "dark for a light panel");
    }

    #[test]
    fn percent_encoding() {
        assert_eq!(pct("/tmp/a b&c.txt"), "/tmp/a%20b%26c.txt");
        assert_eq!(pct("C:\\x"), "C%3A%5Cx");
    }
}

// ---------------------------------------------------------------- opt-in update check
/// "owner/repo" of the project on GitHub. Set when building (`KEMPT_REPO=owner/kempt cargo build`; the release workflow does it from
/// the repository it runs in) or at run time with the same variable. Without either, the project's own repository is used, so a
/// plain `cargo build` checks the right place too.
fn repo() -> String {
    std::env::var("KEMPT_REPO").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| option_env!("KEMPT_REPO").unwrap_or("infrahomeserver-max/kempt").to_string())
}

/// `owner/name` with only the characters GitHub allows (it goes into a URL).
pub fn valid_repo(r: &str) -> bool {
    let mut it = r.split('/');
    let ok = |p: &str| !p.is_empty() && p != "." && p != ".." && p.len() <= 100 && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.');
    matches!((it.next(), it.next(), it.next()), (Some(a), Some(b), None) if ok(a) && ok(b))
}

/// Numeric parts of a version such as "v0.4.13" -> [0, 4, 13].
fn ver_parts(v: &str) -> Vec<u64> {
    v.trim().trim_start_matches(['v', 'V']).split(['.', '-', '+']).map_while(|p| p.parse::<u64>().ok()).collect()
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    let (a, b) = (ver_parts(latest), ver_parts(current));
    let n = a.len().max(b.len());
    for i in 0..n {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

/// The program file as it was when Kempt started: after an update the installer replaces it, and the running copy is then out of date.
static EXE0: std::sync::OnceLock<Option<(PathBuf, std::time::SystemTime, u64)>> = std::sync::OnceLock::new();
static STALE: std::sync::Mutex<Option<((std::time::SystemTime, u64), Option<String>)>> = std::sync::Mutex::new(None);

/// This program's file (a replaced file may show as "... (deleted)" on Linux; the new one sits at the same path).
pub fn exe_path() -> Option<PathBuf> {
    let p = std::env::current_exe().ok()?;
    let s = p.to_string_lossy().into_owned();
    Some(PathBuf::from(s.strip_suffix(" (deleted)").unwrap_or(&s)))
}

pub fn remember_exe() {
    EXE0.get_or_init(|| {
        let p = exe_path()?;
        let m = std::fs::metadata(&p).ok()?;
        Some((p, m.modified().ok()?, m.len()))
    });
}

/// `Some(version)` when the program file on disk was replaced by a different version since this Kempt started (so a restart is due).
/// Only reads the file's size and time, and asks the new file for `--version` once.
pub fn updated_version() -> Option<String> {
    let (p, t, n) = EXE0.get()?.as_ref()?;
    let m = std::fs::metadata(p).ok()?;
    let key = (m.modified().ok()?, m.len());
    if key == (*t, *n) {
        return None;
    }
    let mut c = STALE.lock().ok()?;
    if let Some((k, v)) = c.as_ref() && *k == key {
        return v.clone();
    }
    let out = Command::new(p).arg("--version").stdin(Stdio::null()).stderr(Stdio::null()).output().ok();
    let v = out.filter(|o| o.status.success()).and_then(|o| String::from_utf8(o.stdout).ok()).and_then(|s| s.split_whitespace().nth(1).map(|v| v.to_string()))
        .filter(|v| v.len() < 24 && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'+'))
        .filter(|v| v != env!("CARGO_PKG_VERSION") || std::env::var_os("KEMPT_STALE_ANY_VERSION").is_some());
    *c = Some((key, v.clone()));
    v
}

/// Start the program again (after this one has quit, so the same address can be used) and quit this one.
pub fn restart_self() {
    clear_instance();
    if let Some(exe) = exe_path() {
        let _ = Command::new(exe).arg("gui").env("KEMPT_START_DELAY_MS", "1500").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    }
}

/// A release tag such as `v0.2.16` (digits and dots only, so nothing else can be shown or put in a link).
fn valid_tag(t: &str) -> bool {
    let n = t.trim_start_matches(['v', 'V']);
    !n.is_empty() && n.len() <= 20 && n.split('.').count() <= 4 && n.split('.').all(|p| !p.is_empty() && p.len() <= 6 && p.bytes().all(|b| b.is_ascii_digit()))
}

/// Ask GitHub for the newest release. This is the only place where Kempt goes online by itself (the Update now download only happens when you click it), and it is a plain read:
/// one HTTPS GET to a fixed address. Nothing from any document, setting, path, name or version is put in the request (not even
/// the program's own version), the answer is size-limited and checked, and nothing is downloaded or installed.
/// It uses the system `curl`, so the program carries no network or TLS code of its own. `-q` makes curl ignore any `.curlrc`.
pub fn update_check(chosen: &str) -> Result<serde_json::Value, String> {
    let r = repo();
    let chosen = chosen.trim();
    if !chosen.is_empty() && chosen != r {
        return Err("The update address is fixed; it cannot be changed here.".into());
    }
    if !valid_repo(&r) || r.starts_with("OWNER/") {
        return Err("The update address is not set up in this build.".into());
    }
    // KEMPT_UPDATE_URL is only for tests; it may point at https or at this computer, never anywhere else in plain http
    let over = std::env::var("KEMPT_UPDATE_URL").ok().filter(|s| !s.is_empty());
    let (url, proto) = match over {
        Some(u) if u.starts_with("https://") => (u, "=https"),
        Some(u) if u.starts_with("http://127.0.0.1:") || u.starts_with("http://localhost:") => (u, "=http,https"),
        Some(_) => return Err("KEMPT_UPDATE_URL must be https or local.".into()),
        None => (format!("https://api.github.com/repos/{r}/releases/latest"), "=https"),
    };
    let out = Command::new("curl")
        .args(["-q", "-fsSL", "--proto", proto, "--proto-redir", "=https", "--max-redirs", "3", "--max-time", "8", "--max-filesize", "1000000"])
        .args(["-H", "Accept: application/vnd.github+json", "-A", "kempt-update-check", &url])
        .stdin(Stdio::null())
        .output()
        .map_err(|_| "curl was not found on this computer, so Kempt cannot check.".to_string())?;
    if !out.status.success() || out.stdout.len() > 1_000_000 {
        return Err("Could not reach the release page (offline, or no release has been published yet).".into());
    }
    let j: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|_| "The release page gave an unexpected answer.".to_string())?;
    let tag = j["tag_name"].as_str().filter(|t| valid_tag(t)).ok_or("The release page has no usable version.")?.to_string();
    let cur = env!("CARGO_PKG_VERSION");
    // the link is only offered when it points at this project's own release page
    let want = format!("https://github.com/{r}/releases/");
    let page = j["html_url"].as_str().filter(|u| u.starts_with(&want) && u.len() < 300 && u.bytes().all(|b| (0x21..0x7f).contains(&b))).unwrap_or("").to_string();
    Ok(serde_json::json!({"current": cur, "latest": tag.trim_start_matches(['v', 'V']), "newer": is_newer(&tag, cur), "url": page}))
}

// ---- "Update now": runs the project's own installer (the same one the terminal command runs; it checks the download's checksum and test-runs the
// new program before replacing anything). Only when a newer release exists, only from the fixed release address, into the folder this copy lives in.
static UPD: std::sync::Mutex<(u8, String)> = std::sync::Mutex::new((0, String::new())); // 0 idle, 1 working, 2 done, 3 failed

/// how far the update is, 0 to 100, or -1 when it cannot tell (the page then shows a bar that just moves)
static PCT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

pub fn update_status() -> serde_json::Value {
    let s = UPD.lock().map(|g| g.clone()).unwrap_or((0, String::new()));
    let name = ["idle", "working", "done", "failed"][s.0 as usize % 4];
    let p = PCT.load(std::sync::atomic::Ordering::Relaxed);
    serde_json::json!({"state": name, "msg": s.1, "pct": if s.0 == 2 { serde_json::json!(100) } else if (0..=100).contains(&p) { serde_json::json!(p) } else { serde_json::Value::Null }})
}

#[cfg(target_os = "linux")]
fn set_pct(p: i32) {
    PCT.store(p, std::sync::atomic::Ordering::Relaxed);
}

/// Keep the end of the installer's output as plain text (no colour codes, no control characters).
fn plain_tail(raw: &[u8]) -> String {
    let t = String::from_utf8_lossy(raw);
    let mut out = String::new();
    let mut esc = false;
    for c in t.chars() {
        if esc { if c.is_ascii_alphabetic() { esc = false; } continue; }
        if c == '\u{1b}' { esc = true; continue; }
        if c == '\n' || !c.is_control() { out.push(c); }
    }
    let lines: Vec<&str> = out.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let mut s = lines[lines.len().saturating_sub(3)..].join("\n");
    if s.len() > 400 { let mut k = s.len() - 400; while !s.is_char_boundary(k) { k += 1; } s = s[k..].to_string(); }
    s
}

/// what the installer is told: a copy in /usr came from the .deb (the installer's own default on Debian and Ubuntu, and it refuses --prefix there);
/// any other folder is an archive install, which has to be asked for by name or Debian and Ubuntu would pick the .deb instead
fn installer_args(prefix: &str) -> Vec<String> {
    if prefix == "/usr" { Vec::new() } else { vec!["--archive".into(), "--prefix".into(), prefix.into()] }
}

// ---- Update now for a copy that came from the .deb (Debian, Ubuntu): the package is downloaded and checked as the person, never as root,
// and only then handed to a small root-owned helper that the .deb itself installed (with a polkit entry, so the password window reads
// "Kempt needs your permission to install an update"). Copies from before that helper existed fall back to apt-get through pkexec.
#[cfg(target_os = "linux")]
const HELPER: &str = "/usr/lib/kempt/kempt-update";

#[cfg(target_os = "linux")]
fn which(name: &str) -> Option<std::path::PathBuf> {
    std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(name)).find(|f| f.is_file()))
}

/// Is this copy the one the .deb put in /usr/bin? (KEMPT_UPDATE_FORCE_DEB is for tests.)
#[cfg(target_os = "linux")]
fn deb_copy(exe: &std::path::Path) -> bool {
    let forced = std::env::var_os("KEMPT_UPDATE_FORCE_DEB").is_some();
    (forced || exe == std::path::Path::new("/usr/bin/kempt")) && which("pkexec").is_some() && (forced || which("dpkg").is_some())
}

/// `<sha256>  <file>` lines as written by sha256sum
#[cfg(target_os = "linux")]
fn sums_line(text: &str, file: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let mut it = l.split_whitespace();
        let (h, f) = (it.next()?, it.next()?);
        (f.trim_start_matches('*') == file && h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())).then(|| h.to_ascii_lowercase())
    })
}

/// Download one file with curl. With `span` = (from, to) the page's progress bar moves from `from` to `to` percent as the file grows
/// (the size comes from the response headers curl writes to a side file).
#[cfg(target_os = "linux")]
fn curl_to(url: &str, proto: &str, dest: &std::path::Path, max: &str, span: Option<(i32, i32)>) -> Result<(), String> {
    // with a span, curl's own progress meter (stderr) tells how far the download is; it needs no header file and works through redirects
    let mut c = Command::new("curl");
    c.args(["-q", if span.is_some() { "-fL" } else { "-fsSL" }, "--proto", proto, "--proto-redir", "=https", "--max-redirs", "5", "--max-time", "900", "--max-filesize", max, "-A", "kempt-update"]);
    if span.is_some() { c.arg("-#"); }
    let mut child = c.arg("-o").arg(dest).arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(if span.is_some() { Stdio::piped() } else { Stdio::null() }).spawn().map_err(|_| "curl was not found on this computer.".to_string())?;
    if let (Some((from, to)), Some(mut err)) = (span, child.stderr.take()) {
        std::thread::spawn(move || {
            use std::io::Read;
            let mut buf = [0u8; 512];
            let mut line = String::new();
            while let Ok(n) = err.read(&mut buf) {
                if n == 0 { break; }
                line.push_str(&String::from_utf8_lossy(&buf[..n]));
                // curl redraws its meter with a carriage return; only a finished segment is read, so a number is never cut in half
                while let Some(i) = line.find(|c| c == '\r' || c == '\n') {
                    let seg: String = line.drain(..=i).collect();
                    if let Some(j) = seg.rfind('%') {
                        let num: String = seg[..j].chars().rev().take_while(|c| c.is_ascii_digit() || *c == '.').collect::<Vec<_>>().into_iter().rev().collect();
                        if let Ok(v) = num.parse::<f64>() {
                            let p = from + (((to - from) as f64) * v.clamp(0.0, 100.0) / 100.0) as i32;
                            if p > PCT.load(std::sync::atomic::Ordering::Relaxed) { set_pct(p); }
                        }
                    }
                }
            }
        });
    }
    let bad = || "The download did not work (offline, or the release has no package for this computer). Nothing was changed.".to_string();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(150)),
            Err(_) => return Err(bad()),
        }
    };
    if status.success() { Ok(()) } else { Err(bad()) }
}

#[cfg(target_os = "linux")]
fn sha256_of(f: &std::path::Path) -> Result<String, String> {
    for (c, a) in [("sha256sum", vec![]), ("shasum", vec!["-a", "256"])] {
        if let Ok(o) = Command::new(c).args(&a).arg(f).output() {
            if o.status.success() { if let Some(h) = String::from_utf8_lossy(&o.stdout).split_whitespace().next() { return Ok(h.to_ascii_lowercase()); } }
        }
    }
    Err("sha256sum was not found, so the download could not be checked. Nothing was changed.".into())
}

#[cfg(target_os = "linux")]
fn update_deb(tag: &str) -> Result<String, String> {
    let ver = tag.trim_start_matches('v');
    let arch = match std::env::consts::ARCH { "x86_64" => "amd64", "aarch64" => "arm64", _ => return Err("This kind of computer cannot update itself. Use the terminal command.".into()) };
    let file = format!("kempt_{ver}-1_{arch}.deb");
    let (base, proto) = match std::env::var("KEMPT_UPDATE_DEB_BASE").ok().filter(|s| !s.is_empty()) {
        Some(u) if u.starts_with("https://") => (u, "=https"),
        Some(u) if u.starts_with("http://127.0.0.1:") || u.starts_with("http://localhost:") => (u, "=http,https"),
        Some(_) => return Err("KEMPT_UPDATE_DEB_BASE must be https or local.".into()),
        None => (format!("https://github.com/{}/releases/download/{tag}", repo()), "=https"),
    };
    let dir = tempfile::Builder::new().prefix("kempt-update-").tempdir_in("/tmp").map_err(|_| "Could not make a temporary folder.".to_string())?;
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)); // the package manager's own user has to read it
    }
    let (sums, deb) = (dir.path().join("SHA256SUMS"), dir.path().join(&file));
    set_pct(2);
    curl_to(&format!("{base}/SHA256SUMS"), proto, &sums, "200000", None)?;
    set_pct(5);
    let want = sums_line(&std::fs::read_to_string(&sums).unwrap_or_default(), &file).ok_or("The release has no checksum for this computer's package, so nothing was changed.")?;
    curl_to(&format!("{base}/{file}"), proto, &deb, "200000000", Some((5, 88)))?;
    set_pct(90);
    if let Ok(mut g) = UPD.lock() { *g = (1, "Checking the download…".into()); }
    if sha256_of(&deb)? != want { return Err("The download did not match its checksum (damaged or changed on the way), so nothing was installed.".into()); }
    set_pct(94);
    if let Ok(mut g) = UPD.lock() { *g = (1, "Waiting for your password…".into()); }
    let pk = which("pkexec").ok_or("No password window (pkexec) was found. Use the terminal command.")?;
    let helper = std::env::var("KEMPT_UPDATE_HELPER").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| HELPER.to_string());
    let debs = deb.to_string_lossy().to_string();
    let mut c = Command::new(&pk);
    if std::path::Path::new(&helper).is_file() { c.args([helper.as_str(), &debs, &want]); } else { c.args(["env", "DEBIAN_FRONTEND=noninteractive", "apt-get", "install", "-y", &debs]); }
    let o = c.stdin(Stdio::null()).output().map_err(|_| "Could not start the password window.".to_string())?;
    let code = o.status.code().unwrap_or(1);
    let err = String::from_utf8_lossy(&o.stderr).to_lowercase();
    let blocked = code == 127 && (err.contains("setuid") || err.contains("no_new_privs") || err.contains("new privileges"));
    if code == 0 { return Ok("Installed. Restart Kempt to use it.".into()); }
    if blocked {
        // this copy was started in a restricted way, so no setuid helper works; PackageKit (over D-Bus) does not need one
        if let Some(pkcon) = which("pkcon") {
            if Command::new(pkcon).args(["-y", "install-local", &debs]).stdin(Stdio::null()).output().map(|o| o.status.success()).unwrap_or(false) { return Ok("Installed. Restart Kempt to use it.".into()); }
        }
        return Err("Kempt was started in a restricted way (a sandbox, say), so the system could not ask for your password. Nothing was changed. Use the terminal command.".into());
    }
    Err(match code {
        126 => "The password prompt was closed or refused, so nothing was changed.".to_string(),
        127 => "The password was not accepted, or this desktop could not show a password window. Nothing was changed.".to_string(),
        65 => "The downloaded file did not match the checked copy, so nothing was installed.".to_string(),
        _ => { let t = plain_tail(&o.stderr); if t.is_empty() { format!("The package manager reported an error (code {code}).") } else { t } }
    })
}

pub fn update_install() -> Result<serde_json::Value, String> {
    if UPD.lock().map(|g| g.0 == 1).unwrap_or(false) { return Ok(update_status()); }
    PCT.store(-1, std::sync::atomic::Ordering::Relaxed);
    let chk = update_check("")?;
    if chk["newer"] != true { return Err("You already have the latest version.".into()); }
    let r = repo();
    let over = std::env::var("KEMPT_UPDATE_INSTALLER_URL").ok().filter(|s| !s.is_empty());
    let win = cfg!(windows);
    let (url, proto) = match over {
        Some(u) if u.starts_with("https://") => (u, "=https"),
        Some(u) if u.starts_with("http://127.0.0.1:") || u.starts_with("http://localhost:") => (u, "=http,https"),
        Some(_) => return Err("KEMPT_UPDATE_INSTALLER_URL must be https or local.".into()),
        None => (format!("https://github.com/{r}/releases/latest/download/{}", if win { "install.ps1" } else { "install.sh" }), "=https"),
    };
    let exe = std::env::current_exe().map_err(|_| "Kempt cannot tell where it is installed.".to_string())?;
    #[cfg(target_os = "linux")]
    if deb_copy(&exe) {
        let tag = format!("v{}", chk["latest"].as_str().unwrap_or(""));
        set_pct(0);
        if let Ok(mut g) = UPD.lock() { *g = (1, "Downloading the new version…".into()); }
        std::thread::spawn(move || {
            let st = match update_deb(&tag) { Ok(m) => (2, m), Err(e) => (3, e) };
            if let Ok(mut g) = UPD.lock() { *g = st; }
        });
        return Ok(update_status());
    }
    let mut cmd;
    if win {
        cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", "irm $env:KEMPT_U | iex"]).env("KEMPT_U", &url);
        #[cfg(windows)]
        { use std::os::windows::process::CommandExt; cmd.creation_flags(0x0800_0000); }
    } else {
        // installed layout is <prefix>/bin/kempt; a build in a source folder is not an installed copy
        let bin = exe.parent().ok_or("Kempt cannot tell where it is installed.")?;
        let prefix = match (bin.file_name().and_then(|n| n.to_str()), bin.parent()) {
            (Some("bin"), Some(p)) if !p.ends_with("target") => p.to_path_buf(),
            _ => return Err("This copy was not put here by the installer (a build in a source folder, say), so it cannot update itself. Use the terminal command.".into()),
        };
        let probe = bin.join(format!(".kempt-update-probe-{}", std::process::id()));
        let writable = std::env::var_os("KEMPT_UPDATE_FORCE_ELEVATE").is_none() && std::fs::File::create(&probe).is_ok();
        let _ = std::fs::remove_file(&probe);
        let px = prefix.to_string_lossy().to_string();
        let sq = |t: &str| format!("'{}'", t.replace('\'', "'\\''"));
        // no environment variables and no extra flags: this text is also what the password window shows
        let script = format!("set -o pipefail; curl -q -fsSL --proto {} --proto-redir =https --max-redirs 5 --max-time 900 {} | bash -s -- {}", sq(proto), sq(&url), installer_args(&px).iter().map(|a| sq(a)).collect::<Vec<_>>().join(" "));
        if writable {
            cmd = Command::new("bash");
            cmd.args(["-c", &script]);
        } else if cfg!(target_os = "macos") {
            // installed for all users: the system's own password dialog
            let apple = format!("do shell script \"{}\" with administrator privileges", script.replace('\\', "\\\\").replace('"', "\\\""));
            cmd = Command::new("osascript");
            cmd.args(["-e", &apple]);
        } else {
            let pk = std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join("pkexec")).find(|f| f.is_file()));
            match pk {
                Some(pk) => {
                    cmd = Command::new(pk);
                    cmd.args(["bash", "-c", &script]);
                }
                None => return Err("This copy is installed for all users, so updating needs administrator rights, and no password dialog (pkexec) was found. Use the terminal command with sudo.".into()),
            }
        }
    }
    cmd.stdin(Stdio::null());
    if let Ok(mut g) = UPD.lock() { *g = (1, "Downloading and checking the new version…".into()); }
    std::thread::spawn(move || {
        let res = cmd.output();
        let st = match res {
            Ok(o) if o.status.success() => (2, "Installed. Restart Kempt to use it.".to_string()),
            Ok(o) if matches!(o.status.code(), Some(126) | Some(127)) => (3, "The password prompt was closed or refused, so nothing was changed.".to_string()),
            Ok(o) => { let mut t = plain_tail(&o.stderr); if t.is_empty() { t = plain_tail(&o.stdout); } (3, if t.is_empty() { "The installer did not finish.".into() } else { t }) }
            Err(_) => (3, "Could not start the installer (bash or curl missing?).".to_string()),
        };
        if let Ok(mut g) = UPD.lock() { *g = st; }
    });
    Ok(update_status())
}

#[cfg(all(test, target_os = "linux"))]
mod deb_update_tests {
    use super::sums_line;
    #[test]
    fn finds_the_checksum_of_one_file() {
        let t = format!("{}  kempt_0.2.27-1_amd64.deb\n{} *kempt-0.2.27-linux-x86_64.tar.gz\nnonsense\n", "a".repeat(64), "B".repeat(64));
        assert_eq!(sums_line(&t, "kempt_0.2.27-1_amd64.deb").as_deref(), Some("a".repeat(64).as_str()));
        assert_eq!(sums_line(&t, "kempt-0.2.27-linux-x86_64.tar.gz").as_deref(), Some("b".repeat(64).as_str()));
        assert_eq!(sums_line(&t, "kempt_0.2.27-1_arm64.deb"), None);
        assert_eq!(sums_line("abc  kempt_1-1_amd64.deb", "kempt_1-1_amd64.deb"), None);
    }
}

#[cfg(test)]
mod installer_arg_tests {
    use super::installer_args;
    #[test]
    fn deb_copies_get_no_prefix_and_other_copies_an_archive_install() {
        assert!(installer_args("/usr").is_empty());
        assert_eq!(installer_args("/home/a/.local"), ["--archive", "--prefix", "/home/a/.local"]);
        assert_eq!(installer_args("/usr/local"), ["--archive", "--prefix", "/usr/local"]);
    }
}

#[cfg(test)]
mod raise_tests {
    use super::{pick_kempt_window, pick_own_window};
    #[test]
    fn a_browser_is_recognised_by_its_command_line() {
        let has = |c: &[u8], a| super::cmd_has(c, a, false);
        let m = "--user-data-dir=/home/a b/.config/kempt/popup-browser";
        assert!(has(b"/usr/bin/chrome\0--user-data-dir=/home/a b/.config/kempt/popup-browser\0--app=http://x\0", m)); // separate arguments
        assert!(has(b"/usr/bin/chrome --user-data-dir=/home/a b/.config/kempt/popup-browser --app=http://x", m)); // one text (newer Chrome)
        assert!(has(b"chrome --user-data-dir=/home/a b/.config/kempt/popup-browser", m));
        assert!(!has(b"chrome --user-data-dir=/home/a b/.config/kempt/popup-browser2 --app=http://x", m)); // another profile
        assert!(!has(b"chrome x--user-data-dir=/home/a b/.config/kempt/popup-browser", m));
        assert!(super::cmd_has(b"chrome --app=http://x", "--app=", true) && !super::cmd_has(b"chrome --no-app=1", "--app=", true));
        assert!(!has(b"", m));
    }

    #[test]
    fn the_tray_popup_stays_on_the_screen() {
        let p = |x, y| super::popup_place((x, y), (1920, 1080), (360, 480));
        assert_eq!(p(1900, 12), (1552, 36)); // panel at the top, icon at the right end
        assert_eq!(p(960, 1070), (780, 566)); // panel at the bottom: above the click
        assert_eq!(p(0, 0), (8, 24));
        assert_eq!(super::popup_place((10, 10), (300, 200), (360, 480)), (8, 8)); // a screen smaller than the window
    }

    #[test]
    fn picks_the_browser_window_with_kempt_in_the_title() {
        let l = "0x01e00003  0 N/A                   nix Desktop\n\
0x04a00003  0 google-chrome.Google-chrome  nix huge1GB.log \u{2014} Kempt - Google Chrome\n\
0x05000003  0 code.Code            nix notes \u{2014} Kempt \u{2014} Editor";
        assert_eq!(pick_kempt_window(l).as_deref(), Some("0x04a00003"));
        assert_eq!(pick_kempt_window("0x05000003  0 code.Code nix a \u{2014} Kempt"), None);
        assert_eq!(pick_kempt_window("0x04a00003  0 google-chrome.Google-chrome  nix Kempt - Google Chrome").as_deref(), Some("0x04a00003"));
        assert_eq!(pick_kempt_window("0x05000003  0 gnome-terminal.Gnome-terminal nix Kempt - bash"), None);
        // a Brave window with a Claude chat called "Kempt" is not Kempt; the Chrome window with the document is
        let both = "0x02c00004 -1 brave-browser.Brave-browser  nix Kempt - Claude - Brave\n0x03600003 -1 google-chrome.Google-chrome  nix huge1GB.log \u{2014} Kempt - Google Chrome\n";
        assert_eq!(pick_kempt_window(both).as_deref(), Some("0x03600003"));
        assert_eq!(pick_kempt_window("0x02c00004 -1 brave-browser.Brave-browser  nix Kempt - Claude - Brave"), None);
        assert_eq!(pick_kempt_window("0x02c00004 -1 brave-browser.Brave-browser  nix Kempt - Brave").as_deref(), Some("0x02c00004"));
        assert_eq!(pick_kempt_window("0x04a00003  0 google-chrome.Google-chrome  nix a.log \u{2014} Kempt - Google Chrome \u{2013} Work").as_deref(), Some("0x04a00003"));
        // welcome page and a document window together: the document wins
        let two = "0x01 0 google-chrome.Google-chrome nix Kempt - Google Chrome\n0x02 0 google-chrome.Google-chrome nix x.log \u{2014} Kempt - Google Chrome\n";
        assert_eq!(pick_kempt_window(two).as_deref(), Some("0x02"));
        // own window is the default, unless switched off or a non-Chromium browser was picked
        use serde_json::json;
        assert!(crate::service::own_window_default(&json!({})));
        assert!(crate::service::own_window_default(&json!({"browser": "chrome"})));
        assert!(!crate::service::own_window_default(&json!({"browser": "firefox"})));
        assert!(!crate::service::own_window_default(&json!({"appwin": false})));
        assert!(crate::service::own_window_default(&json!({"appwin": true, "browser": "firefox"})));
        assert_eq!(pick_kempt_window(""), None);
        // never type into the user's browser (stepping through tabs with Ctrl+Tab flicked through every tab when Kempt was not there)
        let src = include_str!("service.rs").replace(concat!("\"", "key", "\""), "");
        assert!(!src.contains(concat!("\"xdotool\", &[\"", "key")), "do not send key presses to the browser");
        assert!(!include_str!("service.rs").contains(concat!("ctrl+", "Tab")));
        // Kempt's own app window (Settings: open in its own window)
        assert_eq!(pick_kempt_window("0x06000004  0 kempt.Kempt  nix a.log \u{2014} Kempt").as_deref(), Some("0x06000004"));
        assert_eq!(pick_kempt_window("0x06000004  0 crx_abc.Kempt  nix Kempt").as_deref(), Some("0x06000004"));
        assert_eq!(pick_kempt_window("0x06000004  0 kempty.Kemptx  nix Kempt"), None);
        assert_eq!(pick_kempt_window("garbage"), None);
        // only Kempt's own window is ever closed from the tray: a browser window with Kempt as one of its tabs is left alone
        assert_eq!(pick_own_window("0x06000004  0 kempt.Kempt  nix a.log \u{2014} Kempt").as_deref(), Some("0x06000004"));
        assert_eq!(pick_own_window("0x06000004  0 crx_abc.Kempt  nix Kempt").as_deref(), Some("0x06000004"));
        assert_eq!(pick_own_window("0x04a00003  0 google-chrome.Google-chrome  nix a.log \u{2014} Kempt - Google Chrome"), None);
        assert_eq!(pick_own_window("0x01 0 google-chrome.Google-chrome nix Kempt - Google Chrome\n"), None);
        assert_eq!(pick_own_window(""), None);
    }
}
