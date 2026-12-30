//! The vault: logins and files, sealed on this computer.
//!
//! One vault per Kempt, kept in `vault/` inside the Kempt settings folder. Nothing is sent anywhere.
//!
//! * The master password is stretched with Argon2id (64 MiB, 3 passes) into two keys that never exist on disk: one opens the list
//!   (names, user names, addresses, file names), the other opens secrets (passwords and the files themselves). Both are random
//!   keys that are stored sealed (AES-256-GCM) under keys made from the password, and once more under the recovery key.
//! * Signing in opens the list. A password is shown or copied, and a file is opened, only after the master password is entered
//!   again ("confirm"), which stays valid for a few minutes (a setting).
//! * Every login has one user name and any number of addresses. An address covers everything under it, and the most specific one
//!   that fits the page wins, so one user name can have a different password for a whole site, one account on it and one project.
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_ITEMS: usize = 2000;
const MAX_SCOPES: usize = 50;

/// the four settings the vault reads (all in Settings → Vault)
#[derive(Clone, Copy, Debug)]
pub struct Cfg {
    /// minutes of no use before it locks (0: only when Kempt closes)
    pub lock_min: u64,
    /// minutes a confirmed password stays valid (0: ask for every password and file)
    pub ask_min: u64,
    /// seconds a copied password stays on the clipboard (0: leave it)
    pub clear_s: u64,
    /// largest file, in MB
    pub max_mb: u64,
}

impl Cfg {
    pub fn of(state: &Value) -> Cfg {
        let n = |k: &str, d: u64, hi: u64| state[k].as_u64().map(|v| v.min(hi)).unwrap_or(d);
        Cfg { lock_min: n("vaultLock", 60, 1440), ask_min: n("vaultAsk", 5, 240), clear_s: n("vaultClear", 30, 600), max_mb: n("vaultMax", 50, 500).max(1) }
    }
}

#[derive(Default)]
struct St {
    kl: Option<[u8; 32]>,
    ks: Option<[u8; 32]>,
    idx: Option<Value>,
    idle_at: Option<Instant>,
    sec_until: Option<Instant>,
    sec_once: bool,
    fails: u32,
    clip_gen: u64,
    clip_pw: Option<String>,
    watcher: bool,
}

/// the window `kempt vault` was started from (X11), and its title
static ARMED: Mutex<Option<(u32, String, Instant)>> = Mutex::new(None);
fn armed() -> Option<(u32, String)> {
    ARMED.lock().ok().and_then(|g| g.as_ref().filter(|a| a.2 > Instant::now()).map(|a| (a.0, a.1.clone())))
}

static ST: Mutex<Option<St>> = Mutex::new(None);

#[cfg(test)]
static TESTDIR: Mutex<Option<PathBuf>> = Mutex::new(None);

fn dir() -> PathBuf {
    #[cfg(test)]
    if let Some(d) = TESTDIR.lock().unwrap().clone() {
        return d;
    }
    crate::plat::config_dir().join("vault")
}
fn hdr_path() -> PathBuf {
    dir().join("vault.json")
}
fn with<R>(f: impl FnOnce(&mut St) -> R) -> R {
    let mut g = ST.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(St::default))
}

// ---------------------------------------------------------------- small helpers

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}
fn rnd(n: usize) -> Vec<u8> {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).expect("the system has no random numbers");
    b
}
fn rnd_id() -> String {
    hex(&rnd(8))
}
fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn kdf(pw: &[u8], salt: &[u8], m: u32, t: u32) -> Result<[u8; 32], String> {
    let p = Params::new(m, t, 1, Some(32)).map_err(|e| e.to_string())?;
    let mut out = [0u8; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, p).hash_password_into(pw, salt, &mut out).map_err(|e| e.to_string())?;
    Ok(out)
}

fn seal(key: &[u8; 32], aad: &[u8], pt: &[u8]) -> Vec<u8> {
    let nonce = rnd(12);
    let c = Aes256Gcm::new_from_slice(key).expect("32-byte key");
    let mut out = nonce.clone();
    out.extend(c.encrypt(Nonce::from_slice(&nonce), Payload { msg: pt, aad }).expect("sealing cannot fail"));
    out
}
fn open(key: &[u8; 32], aad: &[u8], blob: &[u8]) -> Option<Vec<u8>> {
    if blob.len() < 12 + 16 {
        return None;
    }
    let c = Aes256Gcm::new_from_slice(key).ok()?;
    c.decrypt(Nonce::from_slice(&blob[..12]), Payload { msg: &blob[12..], aad }).ok()
}
fn key32(v: Vec<u8>) -> Option<[u8; 32]> {
    v.try_into().ok()
}

fn read_hdr() -> Option<Value> {
    serde_json::from_slice(&std::fs::read(hdr_path()).ok()?).ok()
}
fn write_atomic(path: &std::path::Path, data: &[u8]) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data).map_err(|e| format!("The vault could not be saved: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
    }
    std::fs::rename(&tmp, path).map_err(|e| format!("The vault could not be saved: {e}"))
}
fn save_hdr(h: &Value) -> Result<(), String> {
    let p = hdr_path();
    if p.exists() {
        let _ = std::fs::copy(&p, p.with_extension("bak"));
    }
    write_atomic(&p, serde_json::to_string(h).map_err(|e| e.to_string())?.as_bytes())
}

fn cost() -> (u32, u32) {
    if cfg!(test) { (256, 1) } else { (65536, 3) }
}

/// RFC 4648 base32 (no padding), enough for the recovery key
fn b32(b: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let (mut out, mut buf, mut bits) = (String::new(), 0u32, 0);
    for &x in b {
        buf = (buf << 8) | x as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(A[((buf >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(A[((buf << (5 - bits)) & 31) as usize] as char);
    }
    out
}
fn group4(s: &str) -> String {
    s.as_bytes().chunks(4).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join("-")
}
fn norm_recovery(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_uppercase()
}

// ---------------------------------------------------------------- addresses

/// "https://www.GitHub.com/a/b/?x=1#y" → "github.com/a/b"
pub fn norm_addr(s: &str) -> String {
    let mut t = s.trim().to_string();
    if let Some(i) = t.find("://") {
        t = t[i + 3..].to_string();
    }
    if let Some(i) = t.find(['?', '#']) {
        t.truncate(i);
    }
    if let Some(i) = t.find('@') {
        if !t[..i].contains('/') {
            t = t[i + 1..].to_string();
        }
    }
    let (host, path) = match t.find('/') {
        Some(i) => (t[..i].to_string(), t[i..].to_string()),
        None => (t.clone(), String::new()),
    };
    let host = host.to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_string();
    format!("{}{}", host, path.trim_end_matches('/'))
}

/// how well `scope` covers `target` (both normalised): None, or a score that grows with the number of path parts and host parts
pub fn covers(scope: &str, target: &str) -> Option<u32> {
    let split = |a: &str| match a.find('/') {
        Some(i) => (a[..i].to_string(), a[i + 1..].to_string()),
        None => (a.to_string(), String::new()),
    };
    let (sh, sp) = split(scope);
    let (th, tp) = split(target);
    if sh.is_empty() || !(th == sh || th.ends_with(&format!(".{sh}"))) {
        return None;
    }
    let segs = |p: &str| p.split('/').filter(|x| !x.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let (a, b) = (segs(&sp), segs(&tp));
    if a.len() > b.len() || a.iter().zip(b.iter()).any(|(x, y)| x != y) {
        return None;
    }
    Some(a.len() as u32 * 100 + sh.matches('.').count() as u32 + if th == sh { 50 } else { 0 })
}

fn depth_word(addr: &str) -> &'static str {
    match addr.matches('/').count() {
        0 => "site",
        1 => "section",
        _ => "page",
    }
}

// ---------------------------------------------------------------- state

fn exists() -> bool {
    hdr_path().exists()
}

fn locked_now(s: &mut St, cfg: &Cfg) -> bool {
    if s.kl.is_some() && cfg.lock_min > 0 {
        if let Some(t) = s.idle_at {
            if Instant::now() >= t {
                wipe(s);
            }
        }
    }
    if let Some(t) = s.sec_until {
        if Instant::now() >= t {
            s.ks = None;
            s.sec_until = None;
        }
    }
    s.kl.is_none()
}

fn wipe(s: &mut St) {
    s.kl = None;
    s.ks = None;
    s.idx = None;
    s.idle_at = None;
    s.sec_until = None;
    s.sec_once = false;
    s.clip_gen += 1;
    if let Some(pw) = s.clip_pw.take() {
        clear_clipboard_if(&pw);
    }
}

pub fn lock() {
    with(wipe);
}

fn touch(s: &mut St, cfg: &Cfg) {
    s.idle_at = if cfg.lock_min > 0 { Some(Instant::now() + Duration::from_secs(cfg.lock_min * 60)) } else { None };
}

fn start_watcher(cfg: Cfg) {
    let go = with(|s| !std::mem::replace(&mut s.watcher, true));
    if !go {
        return;
    }
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(5));
        with(|s| {
            locked_now(s, &cfg);
        });
    });
}

fn fail_delay(ok: bool) {
    let n = with(|s| {
        if ok {
            s.fails = 0;
        } else {
            s.fails = s.fails.saturating_add(1);
        }
        s.fails
    });
    if !ok {
        std::thread::sleep(Duration::from_millis((400 * n.min(10) as u64).min(4000)));
    }
}

fn status(cfg: &Cfg) -> Value {
    with(|s| {
        let locked = locked_now(s, cfg);
        let left = |t: Option<Instant>| t.map(|t| t.saturating_duration_since(Instant::now()).as_secs()).unwrap_or(0);
        json!({"exists": exists(), "locked": locked, "lockIn": if locked { 0 } else { left(s.idle_at) }, "noAutoLock": cfg.lock_min == 0,
               "armed": armed().is_some(), "title": armed().map(|a| a.1).unwrap_or_default(), "confirmed": !locked && s.ks.is_some(), "confirmIn": left(s.sec_until),
               "count": s.idx.as_ref().and_then(|i| i["items"].as_array()).map(|a| a.len()).unwrap_or(0)})
    })
}

fn need_list(cfg: &Cfg) -> Result<(), String> {
    with(|s| {
        if locked_now(s, cfg) {
            Err("locked".to_string())
        } else {
            touch(s, cfg);
            Ok(())
        }
    })
}

fn need_secret(cfg: &Cfg) -> Result<[u8; 32], String> {
    with(|s| {
        if locked_now(s, cfg) {
            return Err("locked".to_string());
        }
        touch(s, cfg);
        s.ks.ok_or_else(|| "needs-confirm".to_string())
    })
}

/// one password or file was used: with "ask every time" the confirmation ends now
fn used_secret() {
    with(|s| {
        if s.sec_once {
            s.ks = None;
            s.sec_until = None;
        }
    });
}

fn save_index(s: &St, kl: &[u8; 32]) -> Result<(), String> {
    let mut h = read_hdr().ok_or("The vault file is missing.")?;
    let idx = s.idx.as_ref().ok_or("locked")?;
    h["idx"] = json!(hex(&seal(kl, b"idx", idx.to_string().as_bytes())));
    save_hdr(&h)
}

// ---------------------------------------------------------------- create, unlock, confirm

fn create(pw: &str, cfg: &Cfg) -> Result<Value, String> {
    if exists() {
        return Err("A vault already exists.".into());
    }
    if pw.chars().count() < 8 {
        return Err("Use at least 8 characters. A few words with a number is easy to remember and hard to guess.".into());
    }
    let (m, t) = cost();
    let (kl, ks) = (key32(rnd(32)).unwrap(), key32(rnd(32)).unwrap());
    let recovery = group4(&b32(&rnd(20))[..32]);
    let (sl, ss, sr) = (rnd(16), rnd(16), rnd(16));
    let (el, es, er) = (kdf(pw.as_bytes(), &sl, m, t)?, kdf(pw.as_bytes(), &ss, m, t)?, kdf(norm_recovery(&recovery).as_bytes(), &sr, m, t)?);
    let idx = json!({"items": []});
    let h = json!({"v": 1, "m": m, "t": t, "sl": hex(&sl), "ss": hex(&ss), "sr": hex(&sr),
        "wl": hex(&seal(&el, b"wl", &kl)), "ws": hex(&seal(&es, b"ws", &ks)),
        "rl": hex(&seal(&er, b"rl", &kl)), "rs": hex(&seal(&er, b"rs", &ks)),
        "idx": hex(&seal(&kl, b"idx", idx.to_string().as_bytes()))});
    save_hdr(&h)?;
    with(|s| {
        s.kl = Some(kl);
        s.idx = Some(idx);
        touch(s, cfg);
    });
    start_watcher(*cfg);
    Ok(json!({"recovery": recovery}))
}

fn load_index(kl: &[u8; 32], h: &Value) -> Result<Value, String> {
    let b = unhex(h["idx"].as_str().unwrap_or("")).ok_or("The vault file is damaged.")?;
    let j = open(kl, b"idx", &b).ok_or("The vault file is damaged.")?;
    serde_json::from_slice(&j).map_err(|_| "The vault file is damaged.".to_string())
}

fn params(h: &Value) -> (u32, u32) {
    (h["m"].as_u64().unwrap_or(65536) as u32, h["t"].as_u64().unwrap_or(3) as u32)
}
fn field(h: &Value, k: &str) -> Result<Vec<u8>, String> {
    unhex(h[k].as_str().unwrap_or("")).ok_or_else(|| "The vault file is damaged.".to_string())
}

fn unlock(pw: &str, cfg: &Cfg) -> Result<(), String> {
    let h = read_hdr().ok_or("There is no vault yet.")?;
    let (m, t) = params(&h);
    let el = kdf(pw.as_bytes(), &field(&h, "sl")?, m, t)?;
    let Some(kl) = open(&el, b"wl", &field(&h, "wl")?).and_then(key32) else {
        fail_delay(false);
        return Err("Wrong password.".into());
    };
    let idx = load_index(&kl, &h)?;
    fail_delay(true);
    with(|s| {
        s.kl = Some(kl);
        s.idx = Some(idx);
        touch(s, cfg);
    });
    start_watcher(*cfg);
    Ok(())
}

fn confirm(pw: &str, cfg: &Cfg) -> Result<(), String> {
    need_list(cfg)?;
    let h = read_hdr().ok_or("There is no vault yet.")?;
    let (m, t) = params(&h);
    let es = kdf(pw.as_bytes(), &field(&h, "ss")?, m, t)?;
    let Some(ks) = open(&es, b"ws", &field(&h, "ws")?).and_then(key32) else {
        fail_delay(false);
        return Err("Wrong password.".into());
    };
    fail_delay(true);
    with(|s| {
        s.ks = Some(ks);
        s.sec_once = cfg.ask_min == 0;
        s.sec_until = Some(Instant::now() + Duration::from_secs(if cfg.ask_min == 0 { 600 } else { cfg.ask_min * 60 }));
    });
    Ok(())
}

/// the recovery key opens everything and sets a new master password
fn recover(rec: &str, new_pw: &str, cfg: &Cfg) -> Result<(), String> {
    if new_pw.chars().count() < 8 {
        return Err("Use at least 8 characters for the new password.".into());
    }
    let mut h = read_hdr().ok_or("There is no vault yet.")?;
    let (m, t) = params(&h);
    let er = kdf(norm_recovery(rec).as_bytes(), &field(&h, "sr")?, m, t)?;
    let (Some(kl), Some(ks)) = (open(&er, b"rl", &field(&h, "rl")?).and_then(key32), open(&er, b"rs", &field(&h, "rs")?).and_then(key32)) else {
        fail_delay(false);
        return Err("That recovery key is not right.".into());
    };
    fail_delay(true);
    let (sl, ss) = (rnd(16), rnd(16));
    let (el, es) = (kdf(new_pw.as_bytes(), &sl, m, t)?, kdf(new_pw.as_bytes(), &ss, m, t)?);
    h["sl"] = json!(hex(&sl));
    h["ss"] = json!(hex(&ss));
    h["wl"] = json!(hex(&seal(&el, b"wl", &kl)));
    h["ws"] = json!(hex(&seal(&es, b"ws", &ks)));
    let idx = load_index(&kl, &h)?;
    save_hdr(&h)?;
    with(|s| {
        s.kl = Some(kl);
        s.idx = Some(idx);
        touch(s, cfg);
    });
    start_watcher(*cfg);
    Ok(())
}

fn change_password(old: &str, new_pw: &str, cfg: &Cfg) -> Result<(), String> {
    need_list(cfg)?;
    if new_pw.chars().count() < 8 {
        return Err("Use at least 8 characters for the new password.".into());
    }
    let mut h = read_hdr().ok_or("There is no vault yet.")?;
    let (m, t) = params(&h);
    let (el0, es0) = (kdf(old.as_bytes(), &field(&h, "sl")?, m, t)?, kdf(old.as_bytes(), &field(&h, "ss")?, m, t)?);
    let (Some(kl), Some(ks)) = (open(&el0, b"wl", &field(&h, "wl")?).and_then(key32), open(&es0, b"ws", &field(&h, "ws")?).and_then(key32)) else {
        fail_delay(false);
        return Err("Wrong password.".into());
    };
    let (sl, ss) = (rnd(16), rnd(16));
    let (el, es) = (kdf(new_pw.as_bytes(), &sl, m, t)?, kdf(new_pw.as_bytes(), &ss, m, t)?);
    h["sl"] = json!(hex(&sl));
    h["ss"] = json!(hex(&ss));
    h["wl"] = json!(hex(&seal(&el, b"wl", &kl)));
    h["ws"] = json!(hex(&seal(&es, b"ws", &ks)));
    save_hdr(&h)
}

// ---------------------------------------------------------------- items

fn items_of(idx: &Value) -> Vec<Value> {
    idx["items"].as_array().cloned().unwrap_or_default()
}

/// the list as the page sees it: no secrets, only what the list key opens
fn public_item(it: &Value) -> Value {
    let scopes: Vec<Value> = it["scopes"].as_array().map(|a| a.iter().map(|s| json!({"id": s["id"], "addr": s["addr"], "changed": s["changed"]})).collect()).unwrap_or_default();
    json!({"id": it["id"], "kind": it["kind"], "name": it["name"], "user": it["user"], "tags": it["tags"], "scopes": scopes, "file": it["file"], "added": it["added"]})
}

fn list(q: &str) -> Value {
    let q = q.trim().to_lowercase();
    with(|s| {
        let mut v: Vec<Value> = s.idx.as_ref().map(items_of).unwrap_or_default();
        v.retain(|it| {
            if q.is_empty() {
                return true;
            }
            let mut hay = format!("{} {} {}", it["name"].as_str().unwrap_or(""), it["user"].as_str().unwrap_or(""), it["tags"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" ")).unwrap_or_default());
            for sc in it["scopes"].as_array().into_iter().flatten() {
                hay.push(' ');
                hay.push_str(sc["addr"].as_str().unwrap_or(""));
            }
            hay.to_lowercase().contains(&q)
        });
        v.sort_by_key(|it| it["name"].as_str().unwrap_or("").to_lowercase());
        Value::Array(v.iter().map(public_item).collect())
    })
}

fn tags_of(v: &Value) -> Vec<String> {
    let mut out: Vec<String> = v.as_array().map(|a| a.iter().filter_map(Value::as_str).map(|t| t.trim().chars().take(30).collect::<String>()).filter(|t| !t.is_empty()).collect()).unwrap_or_default();
    out.dedup();
    out.truncate(10);
    out
}

fn save_item(p: &Value, cfg: &Cfg) -> Result<Value, String> {
    need_list(cfg)?;
    let name: String = p["name"].as_str().unwrap_or("").trim().chars().take(200).collect();
    if name.is_empty() {
        return Err("Give it a name.".into());
    }
    let scopes_in = p["scopes"].as_array().cloned().unwrap_or_default();
    if scopes_in.is_empty() {
        return Err("Add at least one address.".into());
    }
    if scopes_in.len() > MAX_SCOPES {
        return Err(format!("At most {MAX_SCOPES} addresses for one login."));
    }
    let wants_secret = scopes_in.iter().any(|s| s["pw"].as_str().is_some_and(|x| !x.is_empty()));
    let ks = if wants_secret { Some(need_secret(cfg)?) } else { None };
    let id = p["id"].as_str().filter(|x| !x.is_empty()).map(str::to_string).unwrap_or_else(rnd_id);
    let old = with(|s| s.idx.as_ref().and_then(|i| items_of(i).into_iter().find(|it| it["id"] == id.as_str())));
    if old.is_none() && with(|s| s.idx.as_ref().map(|i| items_of(i).len()).unwrap_or(0)) >= MAX_ITEMS {
        return Err(format!("The vault holds at most {MAX_ITEMS} entries."));
    }
    let old_scopes: Vec<Value> = old.as_ref().and_then(|o| o["scopes"].as_array().cloned()).unwrap_or_default();
    let mut scopes = Vec::new();
    for sc in &scopes_in {
        let addr = norm_addr(sc["addr"].as_str().unwrap_or(""));
        if addr.is_empty() || !addr.contains('.') && !addr.starts_with("localhost") && !addr.contains(':') {
            return Err("An address looks like github.com or github.com/your-name.".into());
        }
        let sid = sc["id"].as_str().filter(|x| !x.is_empty()).map(str::to_string).unwrap_or_else(rnd_id);
        let prev = old_scopes.iter().find(|o| o["id"] == sid.as_str());
        let aad = format!("pw:{id}:{sid}");
        let (pw_hex, changed) = match sc["pw"].as_str().filter(|x| !x.is_empty()) {
            Some(pw) => {
                if pw.len() > 1000 {
                    return Err("That password is too long.".into());
                }
                (hex(&seal(&ks.ok_or("needs-confirm")?, aad.as_bytes(), pw.as_bytes())), json!(now()))
            }
            None => match prev {
                Some(o) => (o["pw"].as_str().unwrap_or("").to_string(), o["changed"].clone()),
                None => return Err("Each address needs a password.".into()),
            },
        };
        scopes.push(json!({"id": sid, "addr": addr, "pw": pw_hex, "changed": changed}));
    }
    let item = json!({"id": id, "kind": "login", "name": name, "user": p["user"].as_str().unwrap_or("").trim().chars().take(200).collect::<String>(),
        "tags": tags_of(&p["tags"]), "scopes": scopes, "added": old.as_ref().map(|o| o["added"].clone()).unwrap_or(json!(now()))});
    with(|s| {
        let kl = s.kl.ok_or("locked")?;
        let idx = s.idx.as_mut().ok_or("locked")?;
        let arr = idx["items"].as_array_mut().ok_or("The vault file is damaged.")?;
        match arr.iter().position(|it| it["id"] == id.as_str()) {
            Some(i) => arr[i] = item.clone(),
            None => arr.push(item.clone()),
        }
        save_index(s, &kl)
    })?;
    Ok(public_item(&item))
}

fn delete_item(id: &str, cfg: &Cfg) -> Result<(), String> {
    need_list(cfg)?;
    let was_file = with(|s| s.idx.as_ref().and_then(|i| items_of(i).into_iter().find(|it| it["id"] == id)).map(|it| it["kind"] == "file")).ok_or("That entry is gone.")?;
    with(|s| {
        let kl = s.kl.ok_or("locked")?;
        if let Some(arr) = s.idx.as_mut().and_then(|i| i["items"].as_array_mut()) {
            arr.retain(|it| it["id"] != id);
        }
        save_index(s, &kl)
    })?;
    if was_file {
        let _ = std::fs::remove_file(dir().join("f").join(format!("{id}.bin")));
    }
    Ok(())
}

/// the logins whose address covers `url`, the most specific first (no secrets)
fn find(url: &str, cfg: &Cfg) -> Result<Value, String> {
    need_list(cfg)?;
    let target = norm_addr(url);
    let mut hits: Vec<(u32, Value)> = Vec::new();
    with(|s| {
        for it in s.idx.as_ref().map(items_of).unwrap_or_default() {
            if it["kind"] != "login" {
                continue;
            }
            for sc in it["scopes"].as_array().into_iter().flatten() {
                let addr = sc["addr"].as_str().unwrap_or("");
                if let Some(score) = covers(addr, &target) {
                    hits.push((score, json!({"id": it["id"], "scope": sc["id"], "name": it["name"], "user": it["user"], "addr": addr, "level": depth_word(addr), "changed": sc["changed"]})));
                }
            }
        }
    });
    hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1["name"].as_str().cmp(&b.1["name"].as_str())));
    Ok(json!({"target": target, "matches": hits.into_iter().take(30).map(|h| h.1).collect::<Vec<_>>()}))
}

fn password_of(id: &str, scope: &str, cfg: &Cfg) -> Result<String, String> {
    let ks = need_secret(cfg)?;
    let sc = with(|s| {
        s.idx.as_ref().and_then(|i| items_of(i).into_iter().find(|it| it["id"] == id)).and_then(|it| it["scopes"].as_array().and_then(|a| a.iter().find(|x| x["id"] == scope).cloned()))
    })
    .ok_or("That password is gone.")?;
    let blob = unhex(sc["pw"].as_str().unwrap_or("")).ok_or("The vault file is damaged.")?;
    let pt = open(&ks, format!("pw:{id}:{scope}").as_bytes(), &blob).ok_or("That password could not be opened.")?;
    String::from_utf8(pt).map_err(|_| "That password could not be opened.".to_string())
}

fn clear_clipboard_if(pw: &str) {
    if crate::clip::read_text() == Some(pw.to_string()) {
        let _ = crate::clip::write_clipboard("");
    }
}

fn copy_password(id: &str, scope: &str, cfg: &Cfg) -> Result<Value, String> {
    let pw = password_of(id, scope, cfg)?;
    crate::clip::skip_once(&pw);
    crate::clip::write_clipboard(&pw)?;
    used_secret();
    let tok = with(|s| {
        s.clip_gen += 1;
        s.clip_pw = Some(pw.clone());
        s.clip_gen
    });
    if cfg.clear_s > 0 {
        let secs = cfg.clear_s;
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(secs));
            let mine = with(|s| {
                if s.clip_gen == tok {
                    s.clip_pw.take()
                } else {
                    None
                }
            });
            if let Some(pw) = mine {
                clear_clipboard_if(&pw);
            }
        });
    }
    Ok(json!({"clearIn": cfg.clear_s}))
}

/// type the user name, Tab, the password (and Enter) into the window the person came from (Linux with X11)
fn autotype(id: &str, scope: &str, target: u32, enter: bool, cfg: &Cfg) -> Result<Value, String> {
    let pw = password_of(id, scope, cfg)?;
    let user = user_of(id).unwrap_or_default();
    used_secret();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(250));
        crate::service::close_popup();
        std::thread::sleep(Duration::from_millis(200));
        let mut first = target;
        if !user.is_empty() {
            crate::clip::skip_once(&user);
            if crate::clip::write_clipboard(&user).is_ok() && crate::clip::paste_into(first).is_ok() {
                first = 0;
                std::thread::sleep(Duration::from_millis(150));
                let _ = crate::clip::press_key(0xff09);
                std::thread::sleep(Duration::from_millis(120));
            }
        }
        crate::clip::skip_once(&pw);
        if crate::clip::write_clipboard(&pw).is_ok() {
            let _ = crate::clip::paste_into(first);
            std::thread::sleep(Duration::from_millis(200));
            if enter {
                let _ = crate::clip::press_key(0xff0d);
            }
        }
        std::thread::sleep(Duration::from_millis(400));
        clear_clipboard_if(&pw);
    });
    Ok(json!({"typing": true}))
}

fn user_of(id: &str) -> Option<String> {
    with(|s| s.idx.as_ref().and_then(|i| items_of(i).into_iter().find(|it| it["id"] == id)).and_then(|it| it["user"].as_str().map(str::to_string)))
}

// ---------------------------------------------------------------- files

fn add_file(path: &str, cfg: &Cfg) -> Result<Value, String> {
    let ks = need_secret(cfg)?;
    let p = std::path::Path::new(path);
    let meta = std::fs::metadata(p).map_err(|_| "That file could not be read.".to_string())?;
    if !meta.is_file() {
        return Err("Pick a file, not a folder.".into());
    }
    if meta.len() > cfg.max_mb * 1024 * 1024 {
        return Err(format!("This file is {} MB; the limit is {} MB (Settings → Vault).", meta.len() / 1024 / 1024 + 1, cfg.max_mb));
    }
    if with(|s| s.idx.as_ref().map(|i| items_of(i).len()).unwrap_or(0)) >= MAX_ITEMS {
        return Err(format!("The vault holds at most {MAX_ITEMS} entries."));
    }
    let data = std::fs::read(p).map_err(|_| "That file could not be read.".to_string())?;
    let id = rnd_id();
    let blob = seal(&ks, format!("file:{id}").as_bytes(), &data);
    write_atomic(&dir().join("f").join(format!("{id}.bin")), &blob)?;
    let fname = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
    let item = json!({"id": id, "kind": "file", "name": fname, "user": "", "tags": [], "scopes": [], "file": {"size": data.len()}, "added": now()});
    let r = with(|s| {
        let kl = s.kl.ok_or("locked")?;
        s.idx.as_mut().and_then(|i| i["items"].as_array_mut()).ok_or("locked")?.push(item.clone());
        save_index(s, &kl)
    });
    if let Err(e) = r {
        let _ = std::fs::remove_file(dir().join("f").join(format!("{id}.bin")));
        return Err(e);
    }
    used_secret();
    Ok(public_item(&item))
}

/// the name and the content of a sealed file; asks for the master password first, as every secret does
pub fn read_file(id: &str, cfg: &Cfg) -> Result<(String, Vec<u8>), String> {
    let ks = need_secret(cfg)?;
    let name = with(|s| s.idx.as_ref().and_then(|i| items_of(i).into_iter().find(|it| it["id"] == id && it["kind"] == "file"))).ok_or("That file is gone.")?["name"].as_str().unwrap_or("file").to_string();
    let blob = std::fs::read(dir().join("f").join(format!("{id}.bin"))).map_err(|_| "The sealed file is missing.".to_string())?;
    let pt = open(&ks, format!("file:{id}").as_bytes(), &blob).ok_or("That file could not be opened.")?;
    used_secret();
    Ok((name, pt))
}

fn export_file(id: &str, path: &str, cfg: &Cfg) -> Result<(), String> {
    let ks = need_secret(cfg)?;
    let known = with(|s| s.idx.as_ref().and_then(|i| items_of(i).into_iter().find(|it| it["id"] == id && it["kind"] == "file"))).is_some();
    if !known {
        return Err("That file is gone.".into());
    }
    let blob = std::fs::read(dir().join("f").join(format!("{id}.bin"))).map_err(|_| "The sealed file is missing.".to_string())?;
    let pt = open(&ks, format!("file:{id}").as_bytes(), &blob).ok_or("That file could not be opened.")?;
    let out = std::path::Path::new(path);
    if out.exists() {
        return Err("A file with that name already exists there. Pick another name.".into());
    }
    std::fs::write(out, pt).map_err(|e| format!("The file could not be written: {e}"))?;
    used_secret();
    Ok(())
}

// ---------------------------------------------------------------- generator

pub fn generate(len: usize, symbols: bool) -> String {
    let len = len.clamp(8, 64);
    let mut set: Vec<u8> = b"abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789".to_vec();
    if symbols {
        set.extend(b"!@#$%^&*-_=+?");
    }
    let mut out = String::new();
    while out.len() < len {
        for b in rnd(len * 2) {
            if (b as usize) < 256 - (256 % set.len()) && out.len() < len {
                out.push(set[b as usize % set.len()] as char);
            }
        }
    }
    out
}

// ---------------------------------------------------------------- the API

fn s(p: &Value, k: &str) -> String {
    p[k].as_str().unwrap_or("").to_string()
}

pub fn api(name: &str, p: &Value, cfg: &Cfg) -> Result<Value, String> {
    match name {
        "vault/arm" => {
            let target = p["target"].as_u64().unwrap_or(0) as u32;
            if let Ok(mut g) = ARMED.lock() {
                *g = if target == 0 { None } else { Some((target, crate::clip::window_title(target).chars().take(120).collect(), Instant::now() + Duration::from_secs(600))) };
            }
            Ok(Value::Null)
        }
        "vault/popclose" => {
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_millis(300));
                crate::service::close_popup();
            });
            Ok(Value::Null)
        }
        "vault/status" => Ok(status(cfg)),
        "vault/create" => create(&s(p, "password"), cfg),
        "vault/unlock" => unlock(&s(p, "password"), cfg).map(|_| status(cfg)),
        "vault/recover" => recover(&s(p, "recovery"), &s(p, "password"), cfg).map(|_| status(cfg)),
        "vault/passwd" => change_password(&s(p, "old"), &s(p, "password"), cfg).map(|_| Value::Null),
        "vault/lock" => {
            lock();
            Ok(status(cfg))
        }
        "vault/confirm" => confirm(&s(p, "password"), cfg).map(|_| status(cfg)),
        "vault/list" => need_list(cfg).map(|_| list(&s(p, "q"))),
        "vault/save" => save_item(p, cfg),
        "vault/delete" => delete_item(&s(p, "id"), cfg).map(|_| Value::Null),
        "vault/find" => find(&s(p, "url"), cfg),
        "vault/reveal" => password_of(&s(p, "id"), &s(p, "scope"), cfg).map(|pw| {
            used_secret();
            json!({"password": pw, "user": user_of(&s(p, "id"))})
        }),
        "vault/copy" => copy_password(&s(p, "id"), &s(p, "scope"), cfg),
        "vault/type" => autotype(&s(p, "id"), &s(p, "scope"), armed().map(|a| a.0).unwrap_or(0), p["enter"] == true, cfg),
        "vault/copyuser" => {
            need_list(cfg)?;
            let u = user_of(&s(p, "id")).ok_or("That entry is gone.")?;
            crate::clip::write_clipboard(&u)?;
            Ok(Value::Null)
        }
        "vault/addfile" => add_file(&s(p, "path"), cfg),
        "vault/readfile" => read_file(&s(p, "id"), cfg).and_then(|(name, b)| {
            if b.len() > (64 << 20) { return Err("That file is larger than 64 MB.".to_string()); }
            let text = if !b.contains(&0) { String::from_utf8(b.clone()).ok() } else { None };
            Ok(json!({"name": name, "text": text, "b64": if text.is_none() { Some(crate::shot::b64(&b)) } else { None }}))
        }),
        "vault/exportfile" => export_file(&s(p, "id"), &s(p, "path"), cfg).map(|_| Value::Null),
        "vault/generate" => Ok(json!({"password": generate(p["len"].as_u64().unwrap_or(20) as usize, p["symbols"] != false)})),
        "vault/cfg" => Ok(json!({"lockMin": cfg.lock_min, "askMin": cfg.ask_min, "clearS": cfg.clear_s, "maxMb": cfg.max_mb})),
        _ => Err("Unknown vault request.".into()),
    }
}

/// Kempt is closing: keys are forgotten and a copied password leaves the clipboard
pub fn on_exit() {
    lock();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_cleaned() {
        assert_eq!(norm_addr("https://www.GitHub.com/Me/kempt/?a=1#x"), "github.com/Me/kempt");
        assert_eq!(norm_addr("github.com/"), "github.com");
        assert_eq!(norm_addr("  http://user@example.org/a "), "example.org/a");
    }

    #[test]
    fn the_most_specific_address_scores_highest() {
        let t = "github.com/me/kempt/settings";
        let (a, b, c) = (covers("github.com", t).unwrap(), covers("github.com/me", t).unwrap(), covers("github.com/me/kempt", t).unwrap());
        assert!(c > b && b > a);
        assert!(covers("github.com/other", t).is_none());
        assert!(covers("github.com/me/kem", t).is_none(), "a path match stops at a slash");
        assert!(covers("hub.com", "github.com").is_none(), "a host match stops at a dot");
        assert!(covers("github.com", "gist.github.com/x").is_some(), "a site covers its sub-sites");
        assert!(covers("gist.github.com", "github.com").is_none());
    }

    #[test]
    fn recovery_key_looks_right() {
        let r = group4(&b32(&rnd(20))[..32]);
        assert_eq!(r.len(), 8 * 4 + 7);
        assert_eq!(norm_recovery(&r.to_lowercase()), r.replace('-', ""));
    }

    #[test]
    fn generator_uses_the_length_asked() {
        assert_eq!(generate(20, true).len(), 20);
        assert_eq!(generate(3, false).len(), 8);
        assert!(generate(40, false).chars().all(|c| c.is_ascii_alphanumeric()));
    }

    #[test]
    fn a_vault_round_trips_and_keeps_secrets_apart() {
        let d = tempfile::tempdir().unwrap();
        *TESTDIR.lock().unwrap() = Some(d.path().join("vault"));
        let cfg = Cfg { lock_min: 60, ask_min: 5, clear_s: 0, max_mb: 1 };
        let a = |n: &str, p: Value| api(n, &p, &cfg);
        assert_eq!(a("vault/status", json!({})).unwrap()["exists"], false);
        assert!(a("vault/create", json!({"password": "short"})).is_err());
        let r = a("vault/create", json!({"password": "correct horse 42"})).unwrap();
        let recovery = r["recovery"].as_str().unwrap().to_string();
        assert!(a("vault/create", json!({"password": "correct horse 42"})).is_err(), "only one vault");
        // a password cannot be stored before the confirmation
        let item = json!({"name": "github.com", "user": "me", "scopes": [{"addr": "https://github.com", "pw": "site-pw"}, {"addr": "github.com/me", "pw": "account-pw"}, {"addr": "github.com/me/kempt", "pw": "repo-pw"}]});
        assert_eq!(a("vault/save", item.clone()).unwrap_err(), "needs-confirm");
        assert_eq!(a("vault/confirm", json!({"password": "nope nope nope"})).unwrap_err(), "Wrong password.");
        a("vault/confirm", json!({"password": "correct horse 42"})).unwrap();
        let saved = a("vault/save", item).unwrap();
        let id = saved["id"].as_str().unwrap().to_string();
        assert_eq!(saved["scopes"].as_array().unwrap().len(), 3);
        assert!(!saved.to_string().contains("repo-pw"), "the list never carries a password");
        // the most specific address answers first
        let m = a("vault/find", json!({"url": "https://github.com/me/kempt/issues"})).unwrap();
        let ms = m["matches"].as_array().unwrap();
        assert_eq!(ms.len(), 3);
        assert_eq!(ms[0]["addr"], "github.com/me/kempt");
        assert_eq!(ms[2]["addr"], "github.com");
        let other = a("vault/find", json!({"url": "github.com/someone-else"})).unwrap();
        assert_eq!(other["matches"].as_array().unwrap().len(), 1);
        let rv = |i: usize| a("vault/reveal", json!({"id": id, "scope": ms[i]["scope"]})).unwrap()["password"].as_str().unwrap().to_string();
        assert_eq!((rv(0), rv(1), rv(2)), ("repo-pw".to_string(), "account-pw".to_string(), "site-pw".to_string()));
        // nothing readable on disk
        let raw = std::fs::read_to_string(d.path().join("vault").join("vault.json")).unwrap();
        for w in ["repo-pw", "github", "correct horse"] {
            assert!(!raw.contains(w), "{w} is on disk in the clear");
        }
        // a file goes in sealed and comes back the same
        let src = d.path().join("note.txt");
        std::fs::write(&src, b"secret file body").unwrap();
        let f = a("vault/addfile", json!({"path": src.to_str().unwrap()})).unwrap();
        let fid = f["id"].as_str().unwrap().to_string();
        let blob = std::fs::read(d.path().join("vault").join("f").join(format!("{fid}.bin"))).unwrap();
        assert!(!String::from_utf8_lossy(&blob).contains("secret file body"));
        let out = d.path().join("back.txt");
        a("vault/exportfile", json!({"id": fid, "path": out.to_str().unwrap()})).unwrap();
        assert_eq!(std::fs::read(&out).unwrap(), b"secret file body");
        assert!(a("vault/exportfile", json!({"id": fid, "path": out.to_str().unwrap()})).is_err(), "never overwrite");
        let big = d.path().join("big.bin");
        std::fs::write(&big, vec![0u8; 2 * 1024 * 1024]).unwrap();
        assert!(a("vault/addfile", json!({"path": big.to_str().unwrap()})).unwrap_err().contains("limit"));
        // lock: the list needs the master password, the passwords need the confirmation
        a("vault/lock", json!({})).unwrap();
        assert_eq!(a("vault/list", json!({})).unwrap_err(), "locked");
        assert_eq!(a("vault/unlock", json!({"password": "wrong wrong"})).unwrap_err(), "Wrong password.");
        a("vault/unlock", json!({"password": "correct horse 42"})).unwrap();
        assert_eq!(a("vault/list", json!({})).unwrap().as_array().unwrap().len(), 2);
        assert_eq!(a("vault/reveal", json!({"id": id, "scope": ms[0]["scope"]})).unwrap_err(), "needs-confirm");
        // the recovery key gets back in and sets a new password
        a("vault/lock", json!({})).unwrap();
        assert!(a("vault/recover", json!({"recovery": "AAAA-BBBB", "password": "another one 77"})).is_err());
        a("vault/recover", json!({"recovery": recovery, "password": "another one 77"})).unwrap();
        a("vault/lock", json!({})).unwrap();
        assert!(a("vault/unlock", json!({"password": "correct horse 42"})).is_err());
        a("vault/unlock", json!({"password": "another one 77"})).unwrap();
        a("vault/confirm", json!({"password": "another one 77"})).unwrap();
        assert_eq!(rv(0), "repo-pw");
        // deleting a file removes the sealed copy
        a("vault/delete", json!({"id": fid})).unwrap();
        assert!(!d.path().join("vault").join("f").join(format!("{fid}.bin")).exists());
        // asking every time: one use ends the confirmation
        let once = Cfg { ask_min: 0, ..cfg };
        api("vault/confirm", &json!({"password": "another one 77"}), &once).unwrap();
        api("vault/reveal", &json!({"id": id, "scope": ms[0]["scope"]}), &once).unwrap();
        assert_eq!(api("vault/reveal", &json!({"id": id, "scope": ms[0]["scope"]}), &once).unwrap_err(), "needs-confirm");
        *TESTDIR.lock().unwrap() = None;
    }
}
