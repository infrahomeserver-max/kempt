//! JSON Schema validation (the common keywords of drafts 4, 7 and 2020-12) and a scanner that maps a JSON pointer to a line
//! of the file and back, so errors and "copy path" can point at real lines. Nothing is fetched from the network.

use regex::Regex;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    /// JSON pointer to the place in the data ("" is the whole document)
    pub at: String,
    pub msg: String,
}

pub const MAX_PROBLEMS: usize = 200;
const MAX_DEPTH: usize = 64;

pub struct Validator<'a> {
    root: &'a Value,
    re: RefCell<HashMap<String, Option<Regex>>>,
    /// things that are not supported (remote references ...), reported once
    pub notes: RefCell<Vec<String>>,
}

fn esc(seg: &str) -> String {
    seg.replace('~', "~0").replace('/', "~1")
}

fn json_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| json_eq(p, q)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| json_eq(v, w))),
        _ => a == b,
    }
}

fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(n) if n.is_i64() || n.is_u64() || n.as_f64().is_some_and(|f| f.fract() == 0.0) => "integer",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn is_type(v: &Value, t: &str) -> bool {
    match t {
        "number" => v.is_number(),
        "integer" => type_name(v) == "integer",
        _ => type_name(v) == t || (t == "string" && v.is_string()),
    }
}

fn show(v: &Value) -> String {
    let s = v.to_string();
    if s.chars().count() > 60 { format!("{}…", s.chars().take(60).collect::<String>()) } else { s }
}

impl<'a> Validator<'a> {
    pub fn new(root: &'a Value) -> Self {
        Validator { root, re: RefCell::new(HashMap::new()), notes: RefCell::new(vec![]) }
    }

    pub fn validate(&self, data: &Value) -> Vec<Problem> {
        let mut out = vec![];
        self.check(self.root, data, &mut String::new(), &mut out, 0);
        out
    }

    fn regex(&self, p: &str) -> Option<Regex> {
        let mut m = self.re.borrow_mut();
        m.entry(p.to_string()).or_insert_with(|| Regex::new(p).ok()).clone()
    }

    fn resolve(&self, r: &str) -> Option<&'a Value> {
        let frag = r.strip_prefix('#')?;
        if frag.is_empty() {
            return Some(self.root);
        }
        let mut cur = self.root;
        for seg in frag.strip_prefix('/')?.split('/') {
            let seg = seg.replace("%25", "%").replace("~1", "/").replace("~0", "~");
            cur = match cur {
                Value::Object(m) => m.get(&seg)?,
                Value::Array(a) => a.get(seg.parse::<usize>().ok()?)?,
                _ => return None,
            };
        }
        Some(cur)
    }

    fn note(&self, s: String) {
        let mut n = self.notes.borrow_mut();
        if !n.contains(&s) && n.len() < 10 {
            n.push(s);
        }
    }

    fn check(&self, schema: &Value, data: &Value, at: &mut String, out: &mut Vec<Problem>, depth: usize) {
        if out.len() >= MAX_PROBLEMS || depth > MAX_DEPTH {
            return;
        }
        let m = match schema {
            Value::Bool(true) => return,
            Value::Bool(false) => {
                out.push(Problem { at: at.clone(), msg: "nothing is allowed here (the schema is false)".into() });
                return;
            }
            Value::Object(m) => m,
            _ => return,
        };
        let mut local: Vec<String> = vec![];
        if let Some(r) = m.get("$ref").and_then(|v| v.as_str()) {
            match self.resolve(r) {
                Some(s) => {
                    let mut sub = vec![];
                    self.check(s, data, at, &mut sub, depth + 1);
                    out.append(&mut sub);
                }
                None if r.starts_with('#') => out.push(Problem { at: at.clone(), msg: format!("the schema points to {r}, which does not exist") }),
                None => self.note(format!("the reference {r} points outside the schema and was not checked")),
            }
            if m.len() == 1 {
                return;
            }
        }
        if let Some(t) = m.get("type") {
            let names: Vec<&str> = match t {
                Value::String(s) => vec![s.as_str()],
                Value::Array(a) => a.iter().filter_map(|x| x.as_str()).collect(),
                _ => vec![],
            };
            if !names.is_empty() && !names.iter().any(|n| is_type(data, n)) {
                local.push(format!("must be {}, but is {}", names.join(" or "), type_name(data)));
            }
        }
        if let Some(Value::Array(e)) = m.get("enum") {
            if !e.iter().any(|x| json_eq(x, data)) {
                let list: Vec<String> = e.iter().take(6).map(show).collect();
                local.push(format!("must be one of {}{}", list.join(", "), if e.len() > 6 { ", …" } else { "" }));
            }
        }
        if let Some(c) = m.get("const") {
            if !json_eq(c, data) {
                local.push(format!("must be {}", show(c)));
            }
        }
        // numbers
        if let Some(n) = data.as_f64().filter(|_| data.is_number()) {
            let ex_min_bool = m.get("exclusiveMinimum").and_then(|v| v.as_bool()) == Some(true);
            let ex_max_bool = m.get("exclusiveMaximum").and_then(|v| v.as_bool()) == Some(true);
            if let Some(x) = m.get("minimum").and_then(|v| v.as_f64()) {
                if n < x || (ex_min_bool && n <= x) {
                    local.push(format!("must be {} {}", if ex_min_bool { "greater than" } else { "at least" }, x));
                }
            }
            if let Some(x) = m.get("maximum").and_then(|v| v.as_f64()) {
                if n > x || (ex_max_bool && n >= x) {
                    local.push(format!("must be {} {}", if ex_max_bool { "less than" } else { "at most" }, x));
                }
            }
            if let Some(x) = m.get("exclusiveMinimum").and_then(|v| v.as_f64()) {
                if n <= x {
                    local.push(format!("must be greater than {x}"));
                }
            }
            if let Some(x) = m.get("exclusiveMaximum").and_then(|v| v.as_f64()) {
                if n >= x {
                    local.push(format!("must be less than {x}"));
                }
            }
            if let Some(x) = m.get("multipleOf").and_then(|v| v.as_f64()).filter(|x| *x > 0.0) {
                let q = n / x;
                if (q - q.round()).abs() > 1e-9 * q.abs().max(1.0) {
                    local.push(format!("must be a multiple of {x}"));
                }
            }
        }
        // strings
        if let Some(s) = data.as_str() {
            let len = s.chars().count();
            if let Some(x) = m.get("minLength").and_then(|v| v.as_u64()) {
                if (len as u64) < x {
                    local.push(format!("must have at least {x} character{} (has {len})", if x == 1 { "" } else { "s" }));
                }
            }
            if let Some(x) = m.get("maxLength").and_then(|v| v.as_u64()) {
                if len as u64 > x {
                    local.push(format!("must have at most {x} character{} (has {len})", if x == 1 { "" } else { "s" }));
                }
            }
            if let Some(p) = m.get("pattern").and_then(|v| v.as_str()) {
                match self.regex(p) {
                    Some(r) if !r.is_match(s) => local.push(format!("must match the pattern {p}")),
                    None => self.note(format!("the pattern {p} could not be read and was not checked")),
                    _ => {}
                }
            }
            if let Some(f) = m.get("format").and_then(|v| v.as_str()) {
                if !format_ok(f, s) {
                    local.push(format!("must be a valid {f}"));
                }
            }
        }
        // arrays
        if let Value::Array(a) = data {
            if let Some(x) = m.get("minItems").and_then(|v| v.as_u64()) {
                if (a.len() as u64) < x {
                    local.push(format!("must have at least {x} item{} (has {})", if x == 1 { "" } else { "s" }, a.len()));
                }
            }
            if let Some(x) = m.get("maxItems").and_then(|v| v.as_u64()) {
                if a.len() as u64 > x {
                    local.push(format!("must have at most {x} item{} (has {})", if x == 1 { "" } else { "s" }, a.len()));
                }
            }
            if m.get("uniqueItems").and_then(|v| v.as_bool()) == Some(true) && a.len() < 5000 {
                'u: for i in 0..a.len() {
                    for j in 0..i {
                        if json_eq(&a[i], &a[j]) {
                            local.push(format!("items must be unique (item {i} repeats item {j})"));
                            break 'u;
                        }
                    }
                }
            }
            if let Some(c) = m.get("contains") {
                let n = a.iter().filter(|x| { let mut o = vec![]; self.check(c, x, &mut at.clone(), &mut o, depth + 1); o.is_empty() }).count();
                let min = m.get("minContains").and_then(|v| v.as_u64()).unwrap_or(1);
                if (n as u64) < min {
                    local.push(if min == 1 { "must contain at least one matching item".to_string() } else { format!("must contain at least {min} matching items (has {n})") });
                }
                if let Some(mx) = m.get("maxContains").and_then(|v| v.as_u64()) {
                    if n as u64 > mx {
                        local.push(format!("must contain at most {mx} matching items (has {n})"));
                    }
                }
            }
            let base = at.len();
            let mut start = 0;
            if let Some(Value::Array(p)) = m.get("prefixItems").or_else(|| m.get("items").filter(|v| v.is_array())) {
                for (i, s) in p.iter().enumerate() {
                    if let Some(x) = a.get(i) {
                        at.push('/');
                        at.push_str(&i.to_string());
                        self.check(s, x, at, out, depth + 1);
                        at.truncate(base);
                    }
                }
                start = p.len();
                let rest = m.get("additionalItems").or_else(|| m.get("items").filter(|v| v.is_object() || v.is_boolean()));
                if let Some(r) = rest {
                    for (i, x) in a.iter().enumerate().skip(start) {
                        at.push('/');
                        at.push_str(&i.to_string());
                        self.check(r, x, at, out, depth + 1);
                        at.truncate(base);
                    }
                }
            } else if let Some(s) = m.get("items").filter(|v| v.is_object() || v.is_boolean()) {
                for (i, x) in a.iter().enumerate() {
                    if out.len() >= MAX_PROBLEMS {
                        break;
                    }
                    at.push('/');
                    at.push_str(&i.to_string());
                    self.check(s, x, at, out, depth + 1);
                    at.truncate(base);
                }
            }
            let _ = start;
        }
        // objects
        if let Value::Object(o) = data {
            if let Some(Value::Array(req)) = m.get("required") {
                for k in req.iter().filter_map(|x| x.as_str()) {
                    if !o.contains_key(k) {
                        local.push(format!("is missing the required property \"{k}\""));
                    }
                }
            }
            if let Some(x) = m.get("minProperties").and_then(|v| v.as_u64()) {
                if (o.len() as u64) < x {
                    local.push(format!("must have at least {x} propert{} (has {})", if x == 1 { "y" } else { "ies" }, o.len()));
                }
            }
            if let Some(x) = m.get("maxProperties").and_then(|v| v.as_u64()) {
                if o.len() as u64 > x {
                    local.push(format!("must have at most {x} propert{} (has {})", if x == 1 { "y" } else { "ies" }, o.len()));
                }
            }
            for key in ["dependentRequired", "dependencies"] {
                if let Some(Value::Object(d)) = m.get(key) {
                    for (k, need) in d {
                        if o.contains_key(k) {
                            if let Value::Array(n) = need {
                                for r in n.iter().filter_map(|x| x.as_str()).filter(|r| !o.contains_key(*r)) {
                                    local.push(format!("has \"{k}\", so it also needs \"{r}\""));
                                }
                            } else if need.is_object() || need.is_boolean() {
                                self.check(need, data, at, out, depth + 1);
                            }
                        }
                    }
                }
            }
            if let Some(pn) = m.get("propertyNames") {
                for k in o.keys() {
                    let mut sub = vec![];
                    self.check(pn, &Value::String(k.clone()), &mut at.clone(), &mut sub, depth + 1);
                    if !sub.is_empty() {
                        local.push(format!("the property name \"{k}\" is not allowed: {}", sub[0].msg));
                    }
                }
            }
            let props = m.get("properties").and_then(|v| v.as_object());
            let pats: Vec<(Regex, &Value)> = m.get("patternProperties").and_then(|v| v.as_object()).map(|p| p.iter().filter_map(|(k, v)| self.regex(k).map(|r| (r, v))).collect()).unwrap_or_default();
            let base = at.len();
            for (k, v) in o {
                let mut known = false;
                if let Some(s) = props.and_then(|p| p.get(k)) {
                    known = true;
                    at.push('/');
                    at.push_str(&esc(k));
                    self.check(s, v, at, out, depth + 1);
                    at.truncate(base);
                }
                for (r, s) in &pats {
                    if r.is_match(k) {
                        known = true;
                        at.push('/');
                        at.push_str(&esc(k));
                        self.check(s, v, at, out, depth + 1);
                        at.truncate(base);
                    }
                }
                if !known {
                    match m.get("additionalProperties") {
                        Some(Value::Bool(false)) => out.push(Problem { at: format!("{at}/{}", esc(k)), msg: format!("the property \"{k}\" is not allowed") }),
                        Some(s @ Value::Object(_)) => {
                            at.push('/');
                            at.push_str(&esc(k));
                            self.check(s, v, at, out, depth + 1);
                            at.truncate(base);
                        }
                        _ => {}
                    }
                }
            }
        }
        // combinators
        if let Some(Value::Array(all)) = m.get("allOf") {
            for s in all {
                self.check(s, data, at, out, depth + 1);
            }
        }
        if let Some(Value::Array(any)) = m.get("anyOf") {
            let mut best: Option<Vec<Problem>> = None;
            let mut ok = false;
            for s in any {
                let mut sub = vec![];
                self.check(s, data, at, &mut sub, depth + 1);
                if sub.is_empty() {
                    ok = true;
                    break;
                }
                if best.as_ref().is_none_or(|b| sub.len() < b.len()) {
                    best = Some(sub);
                }
            }
            if !ok && !any.is_empty() {
                let hint = best.and_then(|b| b.into_iter().next()).map(|p| format!(" (closest: {}{})", if p.at.len() > at.len() { format!("{} ", &p.at[at.len()..]) } else { String::new() }, p.msg)).unwrap_or_default();
                local.push(format!("must match at least one of {} alternatives{hint}", any.len()));
            }
        }
        if let Some(Value::Array(one)) = m.get("oneOf") {
            let mut n = 0;
            let mut best: Option<Vec<Problem>> = None;
            for s in one {
                let mut sub = vec![];
                self.check(s, data, at, &mut sub, depth + 1);
                if sub.is_empty() {
                    n += 1;
                } else if best.as_ref().is_none_or(|b| sub.len() < b.len()) {
                    best = Some(sub);
                }
            }
            if n == 0 && !one.is_empty() {
                let hint = best.and_then(|b| b.into_iter().next()).map(|p| format!(" (closest: {})", p.msg)).unwrap_or_default();
                local.push(format!("must match exactly one of {} alternatives, but matches none{hint}", one.len()));
            } else if n > 1 {
                local.push(format!("must match exactly one of {} alternatives, but matches {n}", one.len()));
            }
        }
        if let Some(s) = m.get("not") {
            let mut sub = vec![];
            self.check(s, data, at, &mut sub, depth + 1);
            if sub.is_empty() {
                local.push("must not match the schema in \"not\"".into());
            }
        }
        if let Some(c) = m.get("if") {
            let mut sub = vec![];
            self.check(c, data, at, &mut sub, depth + 1);
            let branch = if sub.is_empty() { m.get("then") } else { m.get("else") };
            if let Some(b) = branch {
                self.check(b, data, at, out, depth + 1);
            }
        }
        for msg in local {
            out.push(Problem { at: at.clone(), msg });
        }
    }
}

fn format_ok(f: &str, s: &str) -> bool {
    let re = |p: &str| Regex::new(p).is_ok_and(|r| r.is_match(s));
    match f {
        "date-time" => re(r"^\d{4}-\d{2}-\d{2}[Tt ]\d{2}:\d{2}:\d{2}(\.\d+)?([Zz]|[+-]\d{2}:?\d{2})$") && date_ok(&s[..10]),
        "date" => s.len() == 10 && re(r"^\d{4}-\d{2}-\d{2}$") && date_ok(s),
        "time" => re(r"^([01]\d|2[0-3]):[0-5]\d:([0-5]\d|60)(\.\d+)?([Zz]|[+-]\d{2}:?\d{2})?$"),
        "email" | "idn-email" => re(r"^[^@\s]+@[^@\s]+\.[^@\s]+$"),
        "uuid" => re(r"^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$"),
        "ipv4" => s.parse::<std::net::Ipv4Addr>().is_ok(),
        "ipv6" => s.parse::<std::net::Ipv6Addr>().is_ok(),
        "uri" | "iri" => re(r"^[A-Za-z][A-Za-z0-9+.\-]*:[^\s]+$"),
        "hostname" => s.len() <= 253 && re(r"^[A-Za-z0-9]([A-Za-z0-9\-]{0,61}[A-Za-z0-9])?(\.[A-Za-z0-9]([A-Za-z0-9\-]{0,61}[A-Za-z0-9])?)*$"),
        "regex" => Regex::new(s).is_ok(),
        _ => true,   // formats that are not known are not checked
    }
}

fn date_ok(d: &str) -> bool {
    let (y, m, day): (u32, u32, u32) = match (d.get(0..4).and_then(|x| x.parse().ok()), d.get(5..7).and_then(|x| x.parse().ok()), d.get(8..10).and_then(|x| x.parse().ok())) {
        (Some(y), Some(m), Some(day)) => (y, m, day),
        _ => return false,
    };
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let dim = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    (1..=12).contains(&m) && day >= 1 && day <= dim[m as usize - 1]
}

// ---------------------------------------------------------------------------------------------- where things are in the file

#[derive(Clone, Debug)]
pub enum Seg {
    Key(String),
    Idx(usize),
}

/// Pointer ("/a/0/b") of a path.
pub fn pointer(path: &[Seg]) -> String {
    let mut s = String::new();
    for p in path {
        s.push('/');
        match p {
            Seg::Key(k) => s.push_str(&esc(k)),
            Seg::Idx(i) => s.push_str(&i.to_string()),
        }
    }
    s
}

/// `$.a[0]["odd key"]`
pub fn jsonpath(path: &[Seg]) -> String {
    let mut s = String::from("$");
    for p in path {
        match p {
            Seg::Idx(i) => s.push_str(&format!("[{i}]")),
            Seg::Key(k) if !k.is_empty() && k.chars().all(|c| c.is_alphanumeric() || c == '_') && !k.starts_with(|c: char| c.is_ascii_digit()) => {
                s.push('.');
                s.push_str(k);
            }
            Seg::Key(k) => s.push_str(&format!("[\"{}\"]", k.replace('\\', "\\\\").replace('"', "\\\""))),
        }
    }
    s
}

/// What the scanner reports: a value starts at `line` (0-based) with this path, or a container that began earlier ends there.
pub trait Visit {
    fn start(&mut self, _path: &[Seg], _line: usize) -> bool { true }
    fn end(&mut self, _path: &[Seg], _line: usize) {}
}

struct Scan<'a, V: Visit> {
    b: &'a [u8],
    i: usize,
    line: usize,
    v: &'a mut V,
    steps: u64,
}

pub fn scan<V: Visit>(bytes: &[u8], v: &mut V) -> bool {
    let mut s = Scan { b: bytes, i: 0, line: 0, v, steps: 0 };
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        s.i = 3;
    }
    let mut p: Vec<Seg> = vec![];
    s.ws();
    s.value(&mut p, 0).is_some() && { s.ws(); s.i >= s.b.len() }
}

impl<V: Visit> Scan<'_, V> {
    fn ws(&mut self) {
        while let Some(&c) = self.b.get(self.i) {
            match c {
                b'\n' => { self.line += 1; self.i += 1; }
                b' ' | b'\t' | b'\r' => self.i += 1,
                _ => break,
            }
        }
    }

    fn string(&mut self) -> Option<String> {
        let start = self.i + 1;
        let mut j = start;
        let mut esc = false;
        while j < self.b.len() {
            match self.b[j] {
                b'\\' => { esc = !esc; j += 1; continue; }
                b'"' if !esc => break,
                b'\n' => self.line += 1,
                _ => {}
            }
            esc = false;
            j += 1;
        }
        if j >= self.b.len() {
            return None;
        }
        let raw = &self.b[start..j];
        self.i = j + 1;
        Some(if raw.contains(&b'\\') { serde_json::from_slice::<String>(&self.b[start - 1..j + 1]).unwrap_or_default() } else { String::from_utf8_lossy(raw).into_owned() })
    }

    fn value(&mut self, path: &mut Vec<Seg>, depth: usize) -> Option<()> {
        self.steps += 1;
        if depth > 512 {
            return None;
        }
        let line0 = self.line;
        self.v.start(path, line0);
        match *self.b.get(self.i)? {
            b'{' => {
                self.i += 1;
                self.ws();
                if self.b.get(self.i) == Some(&b'}') {
                    self.i += 1;
                } else {
                    loop {
                        self.ws();
                        if *self.b.get(self.i)? != b'"' {
                            return None;
                        }
                        let k = self.string()?;
                        self.ws();
                        if *self.b.get(self.i)? != b':' {
                            return None;
                        }
                        self.i += 1;
                        self.ws();
                        path.push(Seg::Key(k));
                        let r = self.value(path, depth + 1);
                        path.pop();
                        r?;
                        self.ws();
                        match *self.b.get(self.i)? {
                            b',' => self.i += 1,
                            b'}' => { self.i += 1; break; }
                            _ => return None,
                        }
                    }
                }
                self.v.end(path, self.line);
            }
            b'[' => {
                self.i += 1;
                self.ws();
                if self.b.get(self.i) == Some(&b']') {
                    self.i += 1;
                } else {
                    let mut n = 0;
                    loop {
                        self.ws();
                        path.push(Seg::Idx(n));
                        let r = self.value(path, depth + 1);
                        path.pop();
                        r?;
                        n += 1;
                        self.ws();
                        match *self.b.get(self.i)? {
                            b',' => self.i += 1,
                            b']' => { self.i += 1; break; }
                            _ => return None,
                        }
                    }
                }
                self.v.end(path, self.line);
            }
            b'"' => {
                self.string()?;
                self.v.end(path, self.line);
            }
            _ => {
                let s = self.i;
                while self.i < self.b.len() && !matches!(self.b[self.i], b',' | b'}' | b']' | b' ' | b'\n' | b'\r' | b'\t') {
                    self.i += 1;
                }
                if self.i == s {
                    return None;
                }
                self.v.end(path, self.line);
            }
        }
        Some(())
    }
}

/// Line (0-based) of the value at each wanted pointer.
pub fn lines_of(bytes: &[u8], wanted: &HashSet<String>) -> HashMap<String, usize> {
    struct W<'a> {
        want: &'a HashSet<String>,
        last: HashSet<String>,
        depth: usize,
        out: HashMap<String, usize>,
    }
    impl Visit for W<'_> {
        fn start(&mut self, path: &[Seg], line: usize) -> bool {
            if path.len() <= self.depth && !self.out.len().eq(&self.want.len()) {
                let ok = match path.last() {
                    Some(Seg::Key(k)) => self.last.contains(&esc(k)),
                    Some(Seg::Idx(i)) => self.last.contains(&i.to_string()),
                    None => self.want.contains(""),
                };
                if ok {
                    let p = pointer(path);
                    if self.want.contains(&p) {
                        self.out.entry(p).or_insert(line);
                    }
                }
            }
            true
        }
    }
    let mut w = W { want: wanted, last: wanted.iter().filter_map(|p| p.rsplit('/').next().map(str::to_string)).collect(), depth: wanted.iter().map(|p| p.matches('/').count()).max().unwrap_or(0), out: HashMap::new() };
    if wanted.contains("") {
        w.last.insert(String::new());
    }
    scan(bytes, &mut w);
    w.out
}

/// The path of the thing on `line` (0-based): the first value that starts there, else the container that ends there.
pub fn path_at_line(bytes: &[u8], line: usize) -> Option<(String, String)> {
    struct P {
        line: usize,
        found: Option<(String, String)>,
        ended: Option<(String, String)>,
    }
    impl Visit for P {
        fn start(&mut self, path: &[Seg], l: usize) -> bool {
            if l == self.line && self.found.is_none() {
                self.found = Some((jsonpath(path), pointer(path)));
            }
            true
        }
        fn end(&mut self, path: &[Seg], l: usize) {
            if l == self.line && self.found.is_none() {
                self.ended = Some((jsonpath(path), pointer(path)));
            }
        }
    }
    let mut p = P { line, found: None, ended: None };
    scan(bytes, &mut p);
    p.found.or(p.ended)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn run(schema: Value, data: Value) -> Vec<Problem> {
        Validator::new(&schema).validate(&data)
    }
    fn msgs(p: &[Problem]) -> Vec<String> {
        p.iter().map(|x| format!("{} {}", x.at, x.msg)).collect()
    }

    #[test]
    fn types_and_required() {
        let s = json!({"type": "object", "required": ["id", "name"], "properties": {"id": {"type": "integer"}, "name": {"type": "string", "minLength": 2}, "tags": {"type": "array", "items": {"type": "string"}, "uniqueItems": true}}, "additionalProperties": false});
        assert!(run(s.clone(), json!({"id": 1, "name": "ab", "tags": ["x", "y"]})).is_empty());
        let e = msgs(&run(s.clone(), json!({"id": 1.5, "name": "a", "tags": ["x", 2, "x"], "extra": 1})));
        assert!(e.iter().any(|m| m.starts_with("/id must be integer")), "{e:?}");
        assert!(e.iter().any(|m| m.starts_with("/name must have at least 2")), "{e:?}");
        assert!(e.iter().any(|m| m.starts_with("/tags/1 must be string")), "{e:?}");
        assert!(e.iter().any(|m| m.starts_with("/tags items must be unique")), "{e:?}");
        assert!(e.iter().any(|m| m.starts_with("/extra the property \"extra\" is not allowed")), "{e:?}");
        let e = msgs(&run(s, json!({"name": "ok"})));
        assert_eq!(e, vec![" is missing the required property \"id\""]);
    }

    #[test]
    fn numbers_and_enum() {
        let s = json!({"properties": {"n": {"minimum": 1, "maximum": 10, "multipleOf": 0.5}, "c": {"enum": ["a", "b", 3]}, "x": {"exclusiveMinimum": 0}}});
        assert!(run(s.clone(), json!({"n": 2.5, "c": 3, "x": 0.1})).is_empty());
        let e = msgs(&run(s, json!({"n": 11.3, "c": "z", "x": 0})));
        assert!(e.iter().any(|m| m.contains("/n must be at most 10")), "{e:?}");
        assert!(e.iter().any(|m| m.contains("/n must be a multiple of 0.5")), "{e:?}");
        assert!(e.iter().any(|m| m.contains("/c must be one of")), "{e:?}");
        assert!(e.iter().any(|m| m.contains("/x must be greater than 0")), "{e:?}");
    }

    #[test]
    fn refs_and_combinators() {
        let s = json!({"definitions": {"pos": {"type": "integer", "minimum": 1}}, "type": "object", "properties": {"a": {"$ref": "#/definitions/pos"}, "b": {"oneOf": [{"type": "string"}, {"type": "integer"}]}, "c": {"anyOf": [{"type": "null"}, {"type": "boolean"}]}, "d": {"not": {"type": "null"}}}});
        assert!(run(s.clone(), json!({"a": 3, "b": "x", "c": null, "d": 1})).is_empty());
        let e = msgs(&run(s, json!({"a": 0, "b": 1.5, "c": "no", "d": null})));
        assert!(e.iter().any(|m| m.contains("/a must be at least 1")), "{e:?}");
        assert!(e.iter().any(|m| m.contains("/b must match exactly one of 2")), "{e:?}");
        assert!(e.iter().any(|m| m.contains("/c must match at least one of 2")), "{e:?}");
        assert!(e.iter().any(|m| m.contains("/d must not match")), "{e:?}");
    }

    #[test]
    fn if_then_else_and_dependencies() {
        let s = json!({"if": {"properties": {"kind": {"const": "car"}}, "required": ["kind"]}, "then": {"required": ["wheels"]}, "else": {"required": ["legs"]}, "dependentRequired": {"credit": ["billing"]}});
        assert!(run(s.clone(), json!({"kind": "car", "wheels": 4})).is_empty());
        assert!(msgs(&run(s.clone(), json!({"kind": "car"}))).iter().any(|m| m.contains("\"wheels\"")));
        assert!(msgs(&run(s.clone(), json!({"kind": "dog"}))).iter().any(|m| m.contains("\"legs\"")));
        assert!(msgs(&run(s, json!({"kind": "dog", "legs": 4, "credit": 1}))).iter().any(|m| m.contains("also needs \"billing\"")));
    }

    #[test]
    fn formats_and_patterns() {
        let s = json!({"properties": {"d": {"format": "date"}, "t": {"format": "date-time"}, "e": {"format": "email"}, "u": {"format": "uuid"}, "i": {"format": "ipv4"}, "p": {"pattern": "^[A-Z]{3}-\\d+$"}}});
        assert!(run(s.clone(), json!({"d": "2024-02-29", "t": "2026-11-27T10:30:15Z", "e": "a@b.co", "u": "123e4567-e89b-12d3-a456-426614174000", "i": "10.0.0.1", "p": "ABC-12"})).is_empty());
        let e = msgs(&run(s, json!({"d": "2023-02-29", "t": "yesterday", "e": "nope", "u": "1234", "i": "300.1.1.1", "p": "abc-1"})));
        assert_eq!(e.len(), 6, "{e:?}");
    }

    #[test]
    fn arrays_tuples_contains() {
        let s = json!({"prefixItems": [{"type": "string"}, {"type": "integer"}], "items": false, "contains": {"const": 7}});
        assert!(run(s.clone(), json!(["a", 7])).is_empty());
        let e = msgs(&run(s, json!([1, 2, 3])));
        assert!(e.iter().any(|m| m.starts_with("/0 must be string")), "{e:?}");
        assert!(e.iter().any(|m| m.starts_with("/2 nothing is allowed")), "{e:?}");
        assert!(e.iter().any(|m| m.contains("at least one matching item")), "{e:?}");
        let d7 = json!({"items": [{"type": "string"}], "additionalItems": {"type": "integer"}});
        assert!(run(d7.clone(), json!(["a", 1, 2])).is_empty());
        assert_eq!(run(d7, json!(["a", 1, "b"])).len(), 1);
    }

    #[test]
    fn broken_refs_and_loops_do_not_hang() {
        assert!(msgs(&run(json!({"$ref": "#/nope"}), json!(1)))[0].contains("does not exist"));
        let v = Validator::new(&json!({"$ref": "http://example.com/x.json"})).validate(&json!(1));
        assert!(v.is_empty());
        let loopy = json!({"$ref": "#"});
        let _ = run(loopy, json!(1));   // must return
        let tree = json!({"type": "object", "properties": {"child": {"$ref": "#"}}});
        assert!(run(tree, json!({"child": {"child": {"child": {}}}})).is_empty());
    }

    #[test]
    fn draft4_exclusive_bool() {
        let s = json!({"minimum": 5, "exclusiveMinimum": true});
        assert!(!run(s.clone(), json!(5)).is_empty());
        assert!(run(s, json!(6)).is_empty());
    }

    #[test]
    fn problems_are_capped() {
        let s = json!({"items": {"type": "string"}});
        let d = Value::Array((0..1000).map(|i| json!(i)).collect());
        assert_eq!(run(s, d).len(), MAX_PROBLEMS);
    }

    const DOC: &str = "{\n  \"id\": 1,\n  \"items\": [\n    {\"n\": \"a\"},\n    {\n      \"n\": 5,\n      \"a/b\": [1, 2]\n    }\n  ],\n  \"s\": \"x\\\"y\\n\"\n}\n";

    #[test]
    fn lines_for_pointers() {
        let want: HashSet<String> = ["", "/id", "/items", "/items/0/n", "/items/1", "/items/1/n", "/items/1/a~1b/1", "/s"].iter().map(|s| s.to_string()).collect();
        let m = lines_of(DOC.as_bytes(), &want);
        assert_eq!(m.get(""), Some(&0));
        assert_eq!(m.get("/id"), Some(&1));
        assert_eq!(m.get("/items"), Some(&2));
        assert_eq!(m.get("/items/0/n"), Some(&3));
        assert_eq!(m.get("/items/1"), Some(&4));
        assert_eq!(m.get("/items/1/n"), Some(&5));
        assert_eq!(m.get("/items/1/a~1b/1"), Some(&6));
        assert_eq!(m.get("/s"), Some(&9));
    }

    #[test]
    fn path_for_a_line() {
        let b = DOC.as_bytes();
        assert_eq!(path_at_line(b, 1).unwrap().0, "$.id");
        assert_eq!(path_at_line(b, 2).unwrap().0, "$.items");
        assert_eq!(path_at_line(b, 3).unwrap().0, "$.items[0]");   // the first value that starts on the line
        assert_eq!(path_at_line(b, 5).unwrap().0, "$.items[1].n");
        assert_eq!(path_at_line(b, 6).unwrap().0, "$.items[1][\"a/b\"]");
        assert_eq!(path_at_line(b, 7).unwrap().0, "$.items[1]");   // the closing brace
        assert_eq!(path_at_line(b, 8).unwrap().0, "$.items");   // the closing bracket
        assert_eq!(path_at_line(b, 0).unwrap().1, "");
        assert_eq!(path_at_line(b, 9).unwrap().1, "/s");
        assert_eq!(path_at_line(b, 10).unwrap().1, "");   // the last }
    }

    #[test]
    fn scanner_survives_bad_json() {
        struct N(usize);
        impl Visit for N { fn start(&mut self, _: &[Seg], _: usize) -> bool { self.0 += 1; true } }
        let mut n = N(0);
        assert!(!scan(b"{\"a\": [1, 2,", &mut n));
        assert!(!scan(b"", &mut n));
        assert!(!scan(&b"[".repeat(2000), &mut n));
        assert!(scan(b"  [1, {\"k\": null}, \"x\", true]  ", &mut n));
    }
}
