//! Keyboard shortcuts for the whole desktop (GNOME): Print for `kempt shot`, another key for `kempt clip`.
//!
//! GNOME keeps custom shortcuts in gsettings (org.gnome.settings-daemon.plugins.media-keys). Kempt adds two entries of its own
//! (…/custom-keybindings/kempt-shot/ and …/kempt-clip/) and never touches the others. the desktop's own screenshot tool holds Print, so
//! when you give Print to Kempt that one binding is taken from GNOME and remembered; removing Kempt's shortcut gives it back.
use serde_json::{json, Value};
use std::process::Command;

const MK: &str = "org.gnome.settings-daemon.plugins.media-keys";
const ONE: &str = "org.gnome.settings-daemon.plugins.media-keys.custom-keybinding";
const BASE: &str = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/";
/// where the desktop's own screenshot keys live (GNOME 42 and later, then older versions)
const GNOME_SHOT: &[(&str, &str)] = &[("org.gnome.shell.keybindings", "show-screenshot-ui"), ("org.gnome.settings-daemon.plugins.media-keys", "screenshot")];

fn gsettings() -> Command {
    Command::new(std::env::var("KEMPT_GSETTINGS").unwrap_or_else(|_| "gsettings".into()))
}

fn get(schema: &str, key: &str) -> Option<String> {
    let o = gsettings().args(["get", schema, key]).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn set(schema: &str, key: &str, val: &str) -> Result<(), String> {
    let o = gsettings().args(["set", schema, key, val]).output().map_err(|e| format!("gsettings could not run: {e}"))?;
    if o.status.success() { Ok(()) } else { Err(format!("gsettings: {}", String::from_utf8_lossy(&o.stderr).trim())) }
}

/// a gsettings string list (`['a', 'b']` or `@as []`) as items
pub fn parse_list(s: &str) -> Vec<String> {
    let s = s.trim().trim_start_matches("@as").trim();
    let inner = s.trim_start_matches('[').trim_end_matches(']');
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut q: Option<char> = None;
    let mut esc = false;
    for c in inner.chars() {
        match q {
            Some(qc) => {
                if esc {
                    cur.push(c);
                    esc = false;
                } else if c == '\\' {
                    esc = true;
                } else if c == qc {
                    out.push(std::mem::take(&mut cur));
                    q = None;
                } else {
                    cur.push(c);
                }
            }
            None if c == '\'' || c == '"' => q = Some(c),
            None => {}
        }
    }
    out
}

/// items as a gsettings string list
pub fn list_text(v: &[String]) -> String {
    if v.is_empty() {
        return "@as []".into();
    }
    format!("[{}]", v.iter().map(|s| quote(s)).collect::<Vec<_>>().join(", "))
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
}

fn unquote(s: &str) -> String {
    parse_list(&format!("[{s}]")).into_iter().next().unwrap_or_default()
}

/// is this GNOME, with its settings reachable?
pub fn available() -> bool {
    let de = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase();
    (de.contains("gnome") || de.contains("unity") || std::env::var_os("KEMPT_GSETTINGS").is_some()) && get(MK, "custom-keybindings").is_some()
}

fn path_of(which: &str) -> String {
    format!("{BASE}kempt-{which}/")
}

fn exe() -> String {
    std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "kempt".into())
}

/// the key Kempt has for `which` ("shot" or "clip"), if any
fn current(which: &str) -> Option<String> {
    let list = parse_list(&get(MK, "custom-keybindings")?);
    let p = path_of(which);
    if !list.contains(&p) {
        return None;
    }
    let b = unquote(&get(&format!("{ONE}:{p}"), "binding")?);
    (!b.is_empty()).then_some(b)
}

/// Give `which` the key `binding` (GNOME's form, like `Print` or `<Control><Alt>v`); an empty binding removes Kempt's shortcut.
pub fn bind(store: &crate::state::Store, which: &str, binding: &str) -> Result<(), String> {
    if !["shot", "clip"].contains(&which) {
        return Err("unknown shortcut".into());
    }
    if binding.len() > 60 || binding.contains('\'') || binding.contains('\n') {
        return Err("that key cannot be used".into());
    }
    let p = path_of(which);
    let mut list = parse_list(&get(MK, "custom-keybindings").ok_or("GNOME's keyboard settings are not reachable")?);
    let before = current(which);
    let one = format!("{ONE}:{p}");
    if binding.is_empty() {
        list.retain(|x| *x != p);
        set(MK, "custom-keybindings", &list_text(&list))?;
        for k in ["name", "command", "binding"] {
            let _ = gsettings().args(["reset", &one, k]).output();
        }
    } else {
        let (name, cmd) = if which == "shot" { ("Kempt screenshot", format!("{} shot", quote(&exe()))) } else { ("Kempt clipboard", format!("{} clip", quote(&exe()))) };
        set(&one, "name", &quote(name))?;
        set(&one, "command", &quote(&cmd))?;
        set(&one, "binding", &quote(binding))?;
        if !list.contains(&p) {
            list.push(p);
            set(MK, "custom-keybindings", &list_text(&list))?;
        }
    }
    // the desktop's own screenshot tool: take Print from it while Kempt has Print, give it back after
    let now_print = binding.eq_ignore_ascii_case("print");
    let had_print = before.as_deref().is_some_and(|b| b.eq_ignore_ascii_case("print"));
    if now_print && !had_print {
        let mut saved = serde_json::Map::new();
        for (schema, key) in GNOME_SHOT {
            if let Some(v) = get(schema, key) {
                let l = parse_list(&v);
                if l.iter().any(|x| x.eq_ignore_ascii_case("print")) {
                    saved.insert(format!("{schema} {key}"), json!(v));
                    let rest: Vec<String> = l.into_iter().filter(|x| !x.eq_ignore_ascii_case("print")).collect();
                    let _ = set(schema, key, &list_text(&rest));
                }
            }
        }
        if !saved.is_empty() {
            let _ = store.set(&json!({ "deskPrint": Value::Object(saved) }));
        }
    } else if had_print && !now_print {
        if let Some(m) = store.get()["deskPrint"].as_object() {
            for (k, v) in m {
                if let (Some((schema, key)), Some(v)) = (k.split_once(' '), v.as_str()) {
                    let _ = set(schema, key, v);
                }
            }
        }
        let _ = store.set(&json!({ "deskPrint": Value::Null }));
    }
    Ok(())
}

pub fn api(store: &crate::state::Store, name: &str, p: &Value) -> Result<Value, String> {
    match name {
        "desk/keys" => {
            if !available() {
                return Ok(json!({"gnome": false, "x11": crate::clip::where_you_are().is_some(), "exe": exe()}));
            }
            Ok(json!({"gnome": true, "shot": current("shot"), "clip": current("clip"), "exe": exe()}))
        }
        "desk/keys/set" => {
            if !available() {
                return Err("Setting shortcuts from here works on GNOME. Add them in your desktop's keyboard settings instead.".into());
            }
            bind(store, p["which"].as_str().unwrap_or(""), p["binding"].as_str().unwrap_or(""))?;
            api(store, "desk/keys", &json!({}))
        }
        _ => Err("unknown".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gsettings_lists_read_and_write() {
        assert_eq!(parse_list("@as []"), Vec::<String>::new());
        assert_eq!(parse_list("['/a/', '/b/']"), vec!["/a/", "/b/"]);
        assert_eq!(parse_list("['Print']"), vec!["Print"]);
        assert_eq!(parse_list(r"['it\'s', 'x']"), vec!["it's", "x"]);
        assert_eq!(list_text(&[]), "@as []");
        let v = vec!["/a/".to_string(), "it's".to_string()];
        assert_eq!(parse_list(&list_text(&v)), v);
        assert_eq!(unquote("'<Control><Alt>v'"), "<Control><Alt>v");
    }
}
