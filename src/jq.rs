//! A small query language for JSON ("a jq you can read in one minute"):
//!
//!   .a.b[0]            keys and positions (a leading dot is optional; ["odd key"] for odd names; negative positions count from the end)
//!   [*]  .*            every element / every value
//!   [1:3]  [:2]  [-2:] slices
//!   ..name             `name` at any depth
//!   [?(@.price > 10 && @.tags)]   keep elements for which the test holds (@ is the element); == != < <= > >= =~ (regex) && || ! ( )
//!                      length(@.tags) is a number; strings, numbers, true, false, null are literals
//!   | count | length | keys | first | last | unique | sort | sum | min | max | avg | flatten      (applied to the list of results)
//!
//! Everything is bounded: query size, nesting, number of results.

use regex::Regex;
use serde_json::Value;
use std::cmp::Ordering;

pub const MAX_RESULTS: usize = 2_000_000;
const MAX_QUERY: usize = 4000;
const MAX_NEST: usize = 64;

thread_local! {
    /// The document is XML (see xmlq.rs). One element and a list of one look the same there, so [..] works on a single element and a name goes
    /// through a list; all values are text, so a text that is a number compares and adds up as one.
    static XML: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn set_xml(on: bool) {
    XML.with(|x| x.set(on));
}

fn xml() -> bool {
    XML.with(|x| x.get())
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| if xml() { v.as_str().and_then(|s| s.trim().parse().ok()).filter(|f: &f64| f.is_finite()) } else { None })
}

#[derive(Debug, Clone)]
enum Step {
    Key(String),
    Index(i64),
    Slice(Option<i64>, Option<i64>),
    Wild,
    Each,
    Recurse(String),
    Filter(Expr),
}

#[derive(Debug, Clone)]
enum Operand {
    Path(Vec<Step>),
    Lit(Value),
    Len(Box<Operand>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Op {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Re,
}

#[derive(Debug, Clone)]
enum Expr {
    Or(Box<Expr>, Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    Cmp(Operand, Op, Operand, Option<Regex>),
    Truthy(Operand),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pipe {
    Count,
    Length,
    Keys,
    First,
    Last,
    Unique,
    Sort,
    Sum,
    Min,
    Max,
    Avg,
    Flatten,
}

#[derive(Debug, Clone)]
pub struct Query {
    steps: Vec<Step>,
    pipes: Vec<Pipe>,
}

// ------------------------------------------------------------------ parsing

struct P<'a> {
    s: &'a [u8],
    i: usize,
    depth: usize,
}

type R<T> = Result<T, String>;

impl<'a> P<'a> {
    fn err<T>(&self, m: &str) -> R<T> {
        Err(format!("Query error at position {}: {}", self.i + 1, m))
    }
    fn ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }
    fn eat(&mut self, c: u8) -> bool {
        self.ws();
        if self.peek() == Some(c) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn starts(&self, t: &str) -> bool {
        self.s[self.i..].starts_with(t.as_bytes())
    }
    /// a name after a dot; "@name" and "#text" are the attributes and the text of an XML element
    fn name(&mut self) -> Option<String> {
        let st = self.i;
        if matches!(self.peek(), Some(b'@' | b'#')) {
            self.i += 1;
            let k = self.ident();
            if k.is_none() {
                self.i = st;
            }
            return k.map(|k| format!("{}{k}", self.s[st] as char));
        }
        self.ident()
    }
    fn ident(&mut self) -> Option<String> {
        let st = self.i;
        while self.i < self.s.len() && (self.s[self.i].is_ascii_alphanumeric() || self.s[self.i] == b'_' || self.s[self.i] == b'-' || self.s[self.i] >= 0x80) {
            self.i += 1;
        }
        if self.i == st {
            None
        } else {
            Some(String::from_utf8_lossy(&self.s[st..self.i]).into_owned())
        }
    }
    fn string(&mut self) -> R<String> {
        let q = self.s[self.i];
        self.i += 1;
        let mut out = Vec::new();
        loop {
            match self.peek() {
                None => return self.err("the text is not closed"),
                Some(c) if c == q => {
                    self.i += 1;
                    return Ok(String::from_utf8_lossy(&out).into_owned());
                }
                Some(b'\\') => {
                    self.i += 1;
                    match self.peek() {
                        Some(b'n') => out.push(b'\n'),
                        Some(b't') => out.push(b'\t'),
                        Some(c) => out.push(c),
                        None => return self.err("the text is not closed"),
                    }
                    self.i += 1;
                }
                Some(c) => {
                    out.push(c);
                    self.i += 1;
                }
            }
        }
    }
    fn int(&mut self) -> R<Option<i64>> {
        self.ws();
        let st = self.i;
        if self.peek() == Some(b'-') {
            self.i += 1;
        }
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
        }
        if self.i == st || (self.i == st + 1 && self.s[st] == b'-') {
            self.i = st;
            return Ok(None);
        }
        std::str::from_utf8(&self.s[st..self.i]).unwrap().parse::<i64>().map(Some).or_else(|_| self.err("that number is too large"))
    }

    /// steps after an optional leading "." or "@"; stops at anything that cannot continue a path
    fn steps(&mut self, filter_ctx: bool) -> R<Vec<Step>> {
        let mut v = Vec::new();
        let mut first = true;
        loop {
            // do not skip whitespace between steps: "a b" is not a path
            match self.peek() {
                Some(b'.') if self.starts("..") => {
                    self.i += 2;
                    match self.name() {
                        Some(k) => v.push(Step::Recurse(k)),
                        None => return self.err("a name is expected after .."),
                    }
                }
                Some(b'.') => {
                    self.i += 1;
                    if self.peek() == Some(b'*') {
                        self.i += 1;
                        v.push(Step::Wild);
                    } else if self.peek() == Some(b'[') {
                        // ".[0]" is the same as "[0]"
                    } else if let Some(k) = self.name() {
                        v.push(Step::Key(k));
                    } else if first && !filter_ctx {
                        // a lone "." is the whole document
                    } else if first {
                    } else {
                        return self.err("a name is expected after the dot");
                    }
                }
                Some(b'[') => {
                    self.i += 1;
                    self.ws();
                    match self.peek() {
                        Some(b'*') => {
                            self.i += 1;
                            v.push(Step::Each);
                        }
                        Some(b'?') => {
                            self.i += 1;
                            self.depth += 1;
                            if self.depth > MAX_NEST {
                                return self.err("the filter is nested too deeply");
                            }
                            let e = self.or()?;
                            self.depth -= 1;
                            v.push(Step::Filter(e));
                        }
                        Some(b'"') | Some(b'\'') => {
                            v.push(Step::Key(self.string()?));
                            self.ws();
                            // ["a","b"] is not supported: say so instead of misreading it
                            if self.peek() == Some(b',') {
                                return self.err("one key at a time: use [\"a\"] and [\"b\"] in separate queries");
                            }
                        }
                        _ => {
                            let a = self.int()?;
                            self.ws();
                            if self.peek() == Some(b':') {
                                self.i += 1;
                                let b = self.int()?;
                                v.push(Step::Slice(a, b));
                            } else if let Some(a) = a {
                                v.push(Step::Index(a));
                            } else {
                                return self.err("expected a position, [*], a slice, a quoted key or a [?filter]");
                            }
                        }
                    }
                    if !self.eat(b']') {
                        return self.err("a closing ] is expected");
                    }
                }
                Some(c) if first && !filter_ctx && (c.is_ascii_alphanumeric() || c == b'_' || c == b'"' || c >= 0x80) => {
                    if c == b'"' {
                        v.push(Step::Key(self.string()?));
                    } else if let Some(k) = self.ident() {
                        v.push(Step::Key(k));
                    }
                }
                _ => break,
            }
            first = false;
        }
        Ok(v)
    }

    fn or(&mut self) -> R<Expr> {
        let mut l = self.and()?;
        loop {
            self.ws();
            if self.starts("||") {
                self.i += 2;
                let r = self.and()?;
                l = Expr::Or(Box::new(l), Box::new(r));
            } else {
                return Ok(l);
            }
        }
    }
    fn and(&mut self) -> R<Expr> {
        let mut l = self.not()?;
        loop {
            self.ws();
            if self.starts("&&") {
                self.i += 2;
                let r = self.not()?;
                l = Expr::And(Box::new(l), Box::new(r));
            } else {
                return Ok(l);
            }
        }
    }
    fn not(&mut self) -> R<Expr> {
        self.ws();
        if self.peek() == Some(b'!') && !self.starts("!=") {
            self.i += 1;
            self.depth += 1;
            if self.depth > MAX_NEST {
                return self.err("the filter is nested too deeply");
            }
            let e = self.not()?;
            self.depth -= 1;
            return Ok(Expr::Not(Box::new(e)));
        }
        if self.peek() == Some(b'(') {
            self.i += 1;
            self.depth += 1;
            if self.depth > MAX_NEST {
                return self.err("the filter is nested too deeply");
            }
            let e = self.or()?;
            self.ws();
            if self.peek() != Some(b')') {
                return self.err("a closing ) is expected");
            }
            self.i += 1;
            self.depth -= 1;
            return Ok(e);
        }
        let l = self.operand()?;
        self.ws();
        let op = if self.starts("==") {
            Some((Op::Eq, 2))
        } else if self.starts("!=") {
            Some((Op::Ne, 2))
        } else if self.starts("<=") {
            Some((Op::Le, 2))
        } else if self.starts(">=") {
            Some((Op::Ge, 2))
        } else if self.starts("=~") {
            Some((Op::Re, 2))
        } else if self.starts("<") {
            Some((Op::Lt, 1))
        } else if self.starts(">") {
            Some((Op::Gt, 1))
        } else {
            None
        };
        match op {
            None => Ok(Expr::Truthy(l)),
            Some((op, n)) => {
                self.i += n;
                let r = self.operand()?;
                let re = if op == Op::Re {
                    match &r {
                        Operand::Lit(Value::String(p)) => Some(regex::RegexBuilder::new(p).size_limit(4 << 20).build().map_err(|e| format!("Query error: the pattern is not valid ({})", e.to_string().lines().last().unwrap_or("")))?),
                        _ => return self.err("=~ needs a quoted pattern on the right"),
                    }
                } else {
                    None
                };
                Ok(Expr::Cmp(l, op, r, re))
            }
        }
    }
    fn operand(&mut self) -> R<Operand> {
        self.ws();
        match self.peek() {
            Some(b'@') => {
                self.i += 1;
                Ok(Operand::Path(self.steps(true)?))
            }
            Some(b'"') | Some(b'\'') => Ok(Operand::Lit(Value::String(self.string()?))),
            Some(c) if c.is_ascii_digit() || c == b'-' => {
                let st = self.i;
                self.i += 1;
                while self.peek().is_some_and(|c| c.is_ascii_digit() || c == b'.' || c == b'e' || c == b'E' || c == b'+' || c == b'-') {
                    self.i += 1;
                }
                let t = std::str::from_utf8(&self.s[st..self.i]).unwrap();
                match t.parse::<f64>() {
                    Ok(f) if f.is_finite() => Ok(Operand::Lit(serde_json::Number::from_f64(f).map(Value::Number).unwrap_or(Value::Null))),
                    _ => {
                        self.i = st;
                        self.err("that is not a number")
                    }
                }
            }
            Some(_) => {
                let st = self.i;
                let w = self.ident().unwrap_or_default();
                match w.as_str() {
                    "true" => Ok(Operand::Lit(Value::Bool(true))),
                    "false" => Ok(Operand::Lit(Value::Bool(false))),
                    "null" => Ok(Operand::Lit(Value::Null)),
                    "length" => {
                        if !self.eat(b'(') {
                            self.i = st;
                            return self.err("length(...) needs brackets");
                        }
                        let inner = self.operand()?;
                        if !self.eat(b')') {
                            return self.err("a closing ) is expected");
                        }
                        Ok(Operand::Len(Box::new(inner)))
                    }
                    _ => {
                        self.i = st;
                        self.err("expected @.path, a number, a quoted text, true, false, null or length(...)")
                    }
                }
            }
            None => self.err("the filter is not finished"),
        }
    }
}

pub fn parse(q: &str) -> R<Query> {
    if q.len() > MAX_QUERY {
        return Err("The query is too long.".into());
    }
    // split into the path and the pipes at the top level (not inside brackets, quotes or "||")
    let b = q.as_bytes();
    let (mut depth, mut quote, mut i) = (0i32, 0u8, 0usize);
    let mut cuts = Vec::new();
    while i < b.len() {
        let c = b[i];
        if quote != 0 {
            if c == b'\\' {
                i += 1;
            } else if c == quote {
                quote = 0;
            }
        } else if c == b'"' || c == b'\'' {
            quote = c;
        } else if c == b'[' || c == b'(' {
            depth += 1;
        } else if c == b']' || c == b')' {
            depth -= 1;
        } else if c == b'|' && depth == 0 {
            if b.get(i + 1) == Some(&b'|') {
                i += 1;
            } else {
                cuts.push(i);
            }
        }
        i += 1;
    }
    let mut parts = Vec::new();
    let mut last = 0;
    for c in cuts {
        parts.push(&q[last..c]);
        last = c + 1;
    }
    parts.push(&q[last..]);
    let path = parts[0].trim();
    let mut p = P { s: path.as_bytes(), i: 0, depth: 0 };
    let steps = p.steps(false)?;
    p.ws();
    if p.i < path.len() {
        return p.err("unexpected text (a path like .users[*].name, or | count)");
    }
    let mut pipes = Vec::new();
    for w in &parts[1..] {
        pipes.push(match w.trim() {
            "count" => Pipe::Count,
            "length" => Pipe::Length,
            "keys" => Pipe::Keys,
            "first" => Pipe::First,
            "last" => Pipe::Last,
            "unique" => Pipe::Unique,
            "sort" => Pipe::Sort,
            "sum" => Pipe::Sum,
            "min" => Pipe::Min,
            "max" => Pipe::Max,
            "avg" => Pipe::Avg,
            "flatten" => Pipe::Flatten,
            o => return Err(format!("Query error: “{}” is not a known step after | (count, length, keys, first, last, unique, sort, sum, min, max, avg, flatten).", o)),
        });
    }
    Ok(Query { steps, pipes })
}

// ------------------------------------------------------------------ evaluation

fn rank(v: &Value) -> u8 {
    match v {
        Value::Null => 0,
        Value::Bool(_) => 1,
        Value::Number(_) => 2,
        Value::String(_) => 3,
        Value::Array(_) => 4,
        Value::Object(_) => 5,
    }
}

pub fn order(a: &Value, b: &Value) -> Ordering {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64().partial_cmp(&y.as_f64()).unwrap_or(Ordering::Equal),
        (Value::String(x), Value::String(y)) => match (num(a), num(b)) {
            (Some(p), Some(q)) => p.partial_cmp(&q).unwrap_or(Ordering::Equal),
            _ => x.cmp(y),
        },
        (Value::Bool(x), Value::Bool(y)) => x.cmp(y),
        (Value::Array(x), Value::Array(y)) => {
            for (p, q) in x.iter().zip(y) {
                let o = order(p, q);
                if o != Ordering::Equal {
                    return o;
                }
            }
            x.len().cmp(&y.len())
        }
        (Value::Object(x), Value::Object(y)) => x.len().cmp(&y.len()).then_with(|| x.iter().map(|(k, _)| k.as_str()).cmp(y.iter().map(|(k, _)| k.as_str()))),
        _ => rank(a).cmp(&rank(b)),
    }
}

fn truthy(v: Option<&Value>) -> bool {
    !matches!(v, None | Some(Value::Null) | Some(Value::Bool(false)))
}

fn idx(i: i64, n: usize) -> Option<usize> {
    let j = if i < 0 { n as i64 + i } else { i };
    (0..n as i64).contains(&j).then_some(j as usize)
}

fn bound(i: Option<i64>, n: usize, default: usize) -> usize {
    match i {
        None => default,
        Some(i) if i < 0 => (n as i64 + i).max(0) as usize,
        Some(i) => (i as usize).min(n),
    }
}

/// XML: a name that leads to a list goes on with each element, unless a [..] follows that picks from the list
fn each<'a>(rest: &[Step], x: &'a Value, out: &mut Vec<&'a Value>, limit: usize) -> Result<(), String> {
    match x {
        Value::Array(a) if xml() && !matches!(rest.first(), Some(Step::Each | Step::Index(_) | Step::Slice(..) | Step::Filter(_))) => a.iter().try_for_each(|y| walk(rest, y, out, limit)),
        _ => walk(rest, x, out, limit),
    }
}

fn walk<'a>(steps: &[Step], v: &'a Value, out: &mut Vec<&'a Value>, limit: usize) -> Result<(), String> {
    let Some((s, rest)) = steps.split_first() else {
        if out.len() >= limit {
            return Err(format!("More than {limit} results. Make the query more specific."));
        }
        out.push(v);
        return Ok(());
    };
    match s {
        Step::Key(k) => {
            if let Some(x) = v.as_object().and_then(|o| o.get(k)) {
                each(rest, x, out, limit)?;
            }
        }
        Step::Index(0 | -1) if xml() && !v.is_array() => walk(rest, v, out, limit)?,
        Step::Each | Step::Slice(None | Some(0), None) if xml() && !v.is_array() => walk(rest, v, out, limit)?,
        Step::Filter(e) if xml() && !v.is_array() => {
            if test(e, v) {
                walk(rest, v, out, limit)?;
            }
        }
        Step::Index(i) => {
            if let Some(a) = v.as_array() {
                if let Some(j) = idx(*i, a.len()) {
                    walk(rest, &a[j], out, limit)?;
                }
            }
        }
        Step::Slice(a, b) => {
            if let Some(arr) = v.as_array() {
                let (lo, hi) = (bound(*a, arr.len(), 0), bound(*b, arr.len(), arr.len()));
                for x in arr.iter().take(hi).skip(lo) {
                    walk(rest, x, out, limit)?;
                }
            }
        }
        Step::Wild | Step::Each => match v {
            Value::Array(a) => {
                for x in a {
                    walk(rest, x, out, limit)?;
                }
            }
            Value::Object(o) => {
                for (_, x) in o {
                    walk(rest, x, out, limit)?;
                }
            }
            _ => {}
        },
        Step::Recurse(k) => {
            fn rec<'a>(k: &str, rest: &[Step], v: &'a Value, out: &mut Vec<&'a Value>, limit: usize) -> Result<(), String> {
                match v {
                    Value::Object(o) => {
                        for (key, x) in o {
                            if key == k {
                                each(rest, x, out, limit)?;
                            }
                            rec(k, rest, x, out, limit)?;
                        }
                    }
                    Value::Array(a) => {
                        for x in a {
                            rec(k, rest, x, out, limit)?;
                        }
                    }
                    _ => {}
                }
                Ok(())
            }
            rec(k, rest, v, out, limit)?;
        }
        Step::Filter(e) => {
            let items: Vec<&Value> = match v {
                Value::Array(a) => a.iter().collect(),
                Value::Object(o) => o.values().collect(),
                _ => vec![],
            };
            for x in items {
                if test(e, x) {
                    walk(rest, x, out, limit)?;
                }
            }
        }
    }
    Ok(())
}

fn first_of<'a>(o: &Operand, at: &'a Value) -> Option<Value> {
    match o {
        Operand::Lit(v) => Some(v.clone()),
        Operand::Path(p) => {
            let mut out = Vec::new();
            walk(p, at, &mut out, 1).ok();
            out.first().map(|v| (*v).clone())
        }
        Operand::Len(inner) => match first_of(inner, at)? {
            Value::String(s) => Some(Value::from(s.chars().count())),
            Value::Array(a) => Some(Value::from(a.len())),
            Value::Object(o) => Some(Value::from(o.len())),
            _ => None,
        },
    }
}

fn test(e: &Expr, at: &Value) -> bool {
    match e {
        Expr::Or(a, b) => test(a, at) || test(b, at),
        Expr::And(a, b) => test(a, at) && test(b, at),
        Expr::Not(a) => !test(a, at),
        Expr::Truthy(o) => truthy(first_of(o, at).as_ref()),
        Expr::Cmp(l, op, r, re) => {
            let (Some(a), Some(b)) = (first_of(l, at), first_of(r, at)) else { return *op == Op::Ne };
            // XML has only text: compare it as a number when the other side is one
            let (a, b) = match (&a, &b) {
                (Value::String(_), Value::Number(_)) if *op != Op::Re && num(&a).is_some() => (num(&a).and_then(serde_json::Number::from_f64).map_or(a, Value::Number), b),
                _ => (a, b),
            };
            match op {
                Op::Eq => a == b || matches!((&a, &b), (Value::Number(x), Value::Number(y)) if x.as_f64() == y.as_f64()),
                Op::Ne => !(a == b || matches!((&a, &b), (Value::Number(x), Value::Number(y)) if x.as_f64() == y.as_f64())),
                Op::Re => match (&a, re) {
                    (Value::String(s), Some(re)) => re.is_match(s),
                    _ => false,
                },
                _ => {
                    // only like with like can be ordered
                    let same = rank(&a) == rank(&b) && matches!(a, Value::Number(_) | Value::String(_));
                    if !same {
                        return false;
                    }
                    let o = order(&a, &b);
                    match op {
                        Op::Lt => o == Ordering::Less,
                        Op::Le => o != Ordering::Greater,
                        Op::Gt => o == Ordering::Greater,
                        _ => o != Ordering::Less,
                    }
                }
            }
        }
    }
}

impl Query {
    /// Run the path on one value; matches are cloned into `out` (so the caller can drop the document afterwards).
    pub fn run_into(&self, v: &Value, out: &mut Vec<Value>, limit: usize) -> Result<(), String> {
        let mut hits = Vec::new();
        walk(&self.steps, v, &mut hits, limit.saturating_sub(out.len()).max(1))?;
        out.extend(hits.into_iter().cloned());
        Ok(())
    }

    /// Apply the "| ..." steps to the whole list of results.
    pub fn finish(&self, mut r: Vec<Value>) -> Vec<Value> {
        for p in &self.pipes {
            r = match p {
                Pipe::Count => vec![Value::from(r.len())],
                Pipe::Length => r
                    .iter()
                    .filter_map(|v| match v {
                        Value::String(s) => Some(Value::from(s.chars().count())),
                        Value::Array(a) => Some(Value::from(a.len())),
                        Value::Object(o) => Some(Value::from(o.len())),
                        _ => None,
                    })
                    .collect(),
                Pipe::Keys => r.iter().filter_map(|v| v.as_object().map(|o| Value::Array(o.keys().map(|k| Value::String(k.clone())).collect()))).collect(),
                Pipe::First => r.into_iter().take(1).collect(),
                Pipe::Last => r.pop().into_iter().collect(),
                Pipe::Unique => {
                    r.sort_by(order);
                    r.dedup();
                    r
                }
                Pipe::Sort => {
                    r.sort_by(order);
                    r
                }
                Pipe::Sum | Pipe::Avg => {
                    let n: Vec<f64> = r.iter().filter_map(num).collect();
                    if n.is_empty() {
                        vec![]
                    } else {
                        let s: f64 = n.iter().sum();
                        let x = if *p == Pipe::Avg { s / n.len() as f64 } else { s };
                        vec![if x.fract() == 0.0 && x.abs() < 9e15 { Value::from(x as i64) } else { serde_json::Number::from_f64(x).map(Value::Number).unwrap_or(Value::Null) }]
                    }
                }
                Pipe::Min => r.into_iter().min_by(order).into_iter().collect(),
                Pipe::Max => r.into_iter().max_by(order).into_iter().collect(),
                Pipe::Flatten => r.into_iter().flat_map(|v| if let Value::Array(a) = v { a } else { vec![v] }).collect(),
            };
        }
        r
    }

    /// True when there are no "| ..." steps, so each result still belongs to the line it came from.
    pub fn is_plain(&self) -> bool {
        self.pipes.is_empty()
    }

    /// Convenience for tests and small inputs.
    #[cfg(test)]
    pub fn run(&self, v: &Value) -> Result<Vec<Value>, String> {
        let mut out = Vec::new();
        self.run_into(v, &mut out, MAX_RESULTS)?;
        Ok(self.finish(out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn q(query: &str, doc: Value) -> Vec<Value> {
        parse(query).unwrap_or_else(|e| panic!("{query}: {e}")).run(&doc).unwrap()
    }
    fn shop() -> Value {
        json!({"shop": "Corner", "items": [
            {"id": 1, "name": "pen", "price": 2.5, "tags": ["a", "b"], "stock": {"n": 10}},
            {"id": 2, "name": "book", "price": 12, "tags": [], "stock": {"n": 0}},
            {"id": 3, "name": "lamp", "price": 30, "tags": ["x"]}],
            "meta": {"owner": {"name": "Sam"}}})
    }

    #[test]
    fn paths() {
        assert_eq!(q(".shop", shop()), vec![json!("Corner")]);
        assert_eq!(q("shop", shop()), vec![json!("Corner")]);
        assert_eq!(q(".items[0].name", shop()), vec![json!("pen")]);
        assert_eq!(q(".items[-1].name", shop()), vec![json!("lamp")]);
        assert_eq!(q(".items[*].name", shop()), vec![json!("pen"), json!("book"), json!("lamp")]);
        assert_eq!(q("items.*.id", shop()), vec![json!(1), json!(2), json!(3)]);
        assert_eq!(q(".items[1:3].id", shop()), vec![json!(2), json!(3)]);
        assert_eq!(q(".items[:1].id", shop()), vec![json!(1)]);
        assert_eq!(q(".items[-2:].id", shop()), vec![json!(2), json!(3)]);
        assert_eq!(q(".meta[\"owner\"].name", shop()), vec![json!("Sam")]);
        assert_eq!(q(".", json!([1, 2])), vec![json!([1, 2])]);
        assert_eq!(q("[1]", json!([1, 2])), vec![json!(2)]);
        assert_eq!(q(".[0]", json!([1, 2])), vec![json!(1)]);
        assert!(q(".nothing.here[3]", shop()).is_empty());
        assert!(q(".items[99].name", shop()).is_empty());
    }

    #[test]
    fn recursion() {
        assert_eq!(q("..name", shop()), vec![json!("pen"), json!("book"), json!("lamp"), json!("Sam")]);
        assert_eq!(q("..n", shop()), vec![json!(10), json!(0)]);
    }

    #[test]
    fn filters() {
        assert_eq!(q(".items[?(@.price > 10)].name", shop()), vec![json!("book"), json!("lamp")]);
        assert_eq!(q(".items[?@.price > 10 && @.price < 20].name", shop()), vec![json!("book")]);
        assert_eq!(q(".items[?(@.name == \"pen\" || @.id == 3)].id", shop()), vec![json!(1), json!(3)]);
        assert_eq!(q(".items[?@.stock].id", shop()), vec![json!(1), json!(2)]);
        assert_eq!(q(".items[?!@.stock].id", shop()), vec![json!(3)]);
        assert_eq!(q(".items[?(@.stock.n > 0)].id", shop()), vec![json!(1)]);
        assert_eq!(q(".items[?(length(@.tags) >= 1)].id", shop()), vec![json!(1), json!(3)]);
        assert_eq!(q(".items[?(@.name =~ \"^[bp]\")].name", shop()), vec![json!("pen"), json!("book")]);
        assert_eq!(q(".items[?(@.name != \"pen\")].id", shop()), vec![json!(2), json!(3)]);
        assert_eq!(q(".items[?(@.id == 2.0)].name", shop()), vec![json!("book")]);
        assert_eq!(q(".items[?((@.id == 1) || (@.id == 2 && @.name == 'book'))].id", shop()), vec![json!(1), json!(2)]);
        // comparing unlike things is simply false, never an error
        assert!(q(".items[?(@.name > 5)]", shop()).is_empty());
    }

    #[test]
    fn pipes() {
        assert_eq!(q(".items[*].id | count", shop()), vec![json!(3)]);
        assert_eq!(q(".items[*].price | sum", shop()), vec![json!(44.5)]);
        assert_eq!(q(".items[*].price | max", shop()), vec![json!(30)]);
        assert_eq!(q(".items[*].price | min", shop()), vec![json!(2.5)]);
        assert_eq!(q(".items[*].id | avg", shop()), vec![json!(2)]);
        assert_eq!(q(".items[*].name | sort | first", shop()), vec![json!("book")]);
        assert_eq!(q(".items[*].name | last", shop()), vec![json!("lamp")]);
        assert_eq!(q(".items[*].tags | flatten | unique", shop()), vec![json!("a"), json!("b"), json!("x")]);
        assert_eq!(q(".items[0] | keys", shop()), vec![json!(["id", "name", "price", "tags", "stock"])]);
        assert_eq!(q(".items[*].name | length", shop()), vec![json!(3), json!(4), json!(4)]);
        assert_eq!(q(".items[?(@.price > 1 || @.id == 3)].id | count", shop()), vec![json!(3)]);
    }

    #[test]
    fn key_order_is_kept() {
        let d: Value = serde_json::from_str(r#"{"z":1,"a":2,"m":{"y":1,"b":2}}"#).unwrap();
        assert_eq!(serde_json::to_string(&q(".", d)[0]).unwrap(), r#"{"z":1,"a":2,"m":{"y":1,"b":2}}"#);
    }

    #[test]
    fn errors_are_explained() {
        for (bad, want) in [(".a[", "expected a position"), (".a[?(@.x >", "filter is not finished"), ("..", "name is expected"), (".a | wobble", "not a known step"), (".a[?(@.x =~ 5)]", "quoted pattern"), (".a b", "unexpected"), (".a[\"x\",\"y\"]", "one key"), (".a[?(@.x =~ \"(\")]", "pattern is not valid")] {
            let e = parse(bad).unwrap_err();
            assert!(e.contains(want), "{bad}: {e}");
        }
        assert!(parse(&"a".repeat(5000)).is_err());
        assert!(parse(&format!(".a[?{}@.x{}]", "(".repeat(200), ")".repeat(200))).is_err());
        assert!(parse(&format!(".a[?{}@.x]", "!".repeat(500))).is_err());
    }

    #[test]
    fn limits_hold() {
        let big = Value::Array((0..1000).map(Value::from).collect());
        let e = parse("[*]").unwrap();
        let mut out = Vec::new();
        assert!(e.run_into(&big, &mut out, 500).unwrap_err().contains("More than 500"));
        let deep = (0..100).fold(json!(1), |a, _| json!({"a": a}));
        assert_eq!(q("..a | count", deep), vec![json!(100)]);
    }

    #[test]
    fn never_panics_on_junk() {
        let mut seed = 0x1234_5678_9abc_def1u64;
        let alphabet = b".[]*?()@&|!=<>~\"' :,-0123456789abcxyz\\_";
        let doc = shop();
        for _ in 0..20000 {
            let mut s = String::new();
            for _ in 0..(seed % 30) {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                s.push(alphabet[(seed % alphabet.len() as u64) as usize] as char);
            }
            if let Ok(qq) = parse(&s) {
                let _ = qq.run(&doc);
            }
        }
    }
}
