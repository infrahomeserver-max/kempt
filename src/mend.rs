//! Missing, extra and wrong closing brackets (JSON) and tags (XML): decides where a bracket belongs from the indentation and from
//! what comes next, before the streaming repair runs. Every guess becomes a `Note`, so the user can look at it.
//! Text whose brackets already nest correctly is never touched.

use std::collections::{HashMap, HashSet};

/// bigger files go straight to the streaming repair, which needs no memory
pub const MAX: usize = 32 << 20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Act {
    Added,
    Removed,
    Changed,
}

#[derive(Debug, Clone)]
pub struct Note {
    pub act: Act,
    /// the bracket or tag that was added or removed, or the new one
    pub what: String,
    /// the bracket or tag that stood there before (only for `Changed`)
    pub was: String,
    /// which bracket of the repaired text it is (for a removed one: the bracket before it)
    ord: usize,
    /// 1-based line in the formatted result; 0 = not known
    pub line: usize,
}

/// a change to the text: at `pos`, drop `del` bytes and put `ins` there
struct Edit {
    pos: usize,
    del: usize,
    ins: Vec<u8>,
    act: Act,
    was: String,
}

/// JSON repair: `None` when there is nothing to do (or the text is too big to look at as a whole)
pub fn json(text: &[u8]) -> Option<(Vec<u8>, Vec<Note>)> {
    if text.len() > MAX {
        return None;
    }
    let toks = json_tokens(text)?;
    if json_nests(&toks) {
        return None;
    }
    // two readings: with the indentation (when the file has a usable one) and without; the one that needs fewer changes wins
    let plain = json_edits(text, &toks, false);
    let best = if json_trust(&toks) {
        let ind = json_edits(text, &toks, true);
        if ind.1 <= plain.1 { ind.0 } else { plain.0 }
    } else {
        plain.0
    };
    Some(apply(text, best, |t| json_tokens(t).map(|v| v.iter().filter(|t| matches!(t.k, K::Open | K::Close)).map(|t| t.pos as usize).collect()).unwrap_or_default()))
}

/// XML repair, see `json`
pub fn xml(text: &[u8]) -> Option<(Vec<u8>, Vec<Note>)> {
    if text.len() > MAX {
        return None;
    }
    let toks = xml_tokens(text)?;
    let plain = xml_edits(text, &toks, false);
    if plain.0.is_empty() {
        return None;
    }
    let best = if xml_trust(&toks) {
        let ind = xml_edits(text, &toks, true);
        if ind.1 <= plain.1 { ind.0 } else { plain.0 }
    } else {
        plain.0
    };
    Some(apply(text, best, |t| xml_tokens(t).map(|v| v.iter().map(|t| t.pos as usize).collect()).unwrap_or_default()))
}

/// fill in the line numbers: the n-th bracket (or tag) of the repaired text is the n-th one of the formatted text
pub fn place(notes: &mut [Note], repaired: &[u8], formatted: &[u8], is_xml: bool) {
    let list = |t: &[u8]| -> Vec<(u32, u32)> {
        if is_xml {
            xml_tokens(t).unwrap_or_default().iter().map(|t| (t.line, 0)).collect()
        } else {
            json_tokens(t).unwrap_or_default().iter().filter(|t| matches!(t.k, K::Open | K::Close)).map(|t| (t.line, t.b as u32)).collect()
        }
    };
    let (a, b) = (list(repaired), list(formatted));
    if a.len() != b.len() {
        return; // something else added or dropped brackets too: no line is better than a wrong line
    }
    for n in notes {
        if let (Some(x), Some(y)) = (a.get(n.ord), b.get(n.ord)) {
            if x.1 == y.1 {
                n.line = y.0 as usize + 1;
            }
        }
    }
}

fn apply(text: &[u8], mut edits: Vec<Edit>, marks: impl Fn(&[u8]) -> Vec<usize>) -> (Vec<u8>, Vec<Note>) {
    edits.sort_by_key(|e| (e.pos, e.del)); // what is added at a place comes before what is removed there; added ones keep their order
    let mut out = Vec::with_capacity(text.len() + edits.len() * 2);
    let mut at = 0;
    let mut places = Vec::with_capacity(edits.len());
    for e in &edits {
        out.extend_from_slice(&text[at..e.pos]);
        places.push(out.len());
        out.extend_from_slice(&e.ins);
        at = e.pos + e.del;
    }
    out.extend_from_slice(&text[at..]);
    let m = marks(&out);
    let notes = edits
        .iter()
        .zip(places)
        .map(|(e, p)| {
            let k = m.partition_point(|&x| x < p);
            let ord = if e.act == Act::Removed { k.saturating_sub(1) } else { k };
            let s = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
            let removed = s(&text[e.pos..e.pos + e.del]);
            Note { act: e.act, what: if e.act == Act::Removed { removed } else { s(&e.ins) }, was: e.was.clone(), ord, line: 0 }
        })
        .collect();
    (out, notes)
}

/// counts lines and the indentation of the current one
struct Lines {
    line: u32,
    ind: u32,
    fresh: bool, // nothing but blanks on this line so far
}

impl Lines {
    fn new() -> Self {
        Lines { line: 0, ind: 0, fresh: true }
    }
    fn see(&mut self, b: u8) {
        match b {
            b'\n' => {
                self.line += 1;
                self.ind = 0;
                self.fresh = true;
            }
            b' ' if self.fresh => self.ind += 1,
            b'\t' if self.fresh => self.ind += 4,
            b'\r' => {}
            b' ' | b'\t' => {}
            _ => self.fresh = false,
        }
    }
}

// ───────────── JSON ─────────────

#[derive(Debug, Clone, Copy, PartialEq)]
enum K {
    Open,
    Close,
    Comma,
    Colon,
    Word,
}

#[derive(Debug, Clone, Copy)]
struct Tok {
    k: K,
    b: u8,
    first: bool,
    pos: u32,
    end: u32,
    line: u32,
    ind: u32,
}

/// read the same way as jsonfix reads it; `None` when a string or comment never ends (then nothing can be said about brackets)
fn json_tokens(t: &[u8]) -> Option<Vec<Tok>> {
    let mut v: Vec<Tok> = Vec::new();
    let mut l = Lines::new();
    let mut i = if t.starts_with(&[0xEF, 0xBB, 0xBF]) { 3 } else { 0 };
    while i < t.len() {
        let b = t[i];
        if b.is_ascii_whitespace() {
            l.see(b);
            i += 1;
            continue;
        }
        let (first, line, ind, st) = (l.fresh, l.line, l.ind, i);
        let k = match b {
            b'{' | b'[' => K::Open,
            b'}' | b']' => K::Close,
            b',' => K::Comma,
            b':' => K::Colon,
            b'/' if t.get(i + 1) == Some(&b'/') => {
                while i < t.len() && t[i] != b'\n' {
                    l.see(t[i]);
                    i += 1;
                }
                continue;
            }
            b'/' if t.get(i + 1) == Some(&b'*') => {
                let e = memchr::memmem::find(&t[i + 2..], b"*/")? + i + 4;
                t[i..e].iter().for_each(|&c| l.see(c));
                i = e;
                continue;
            }
            b'"' | b'\'' => {
                let mut j = i + 1;
                loop {
                    match t.get(j)? {
                        b'\\' => j += 2,
                        c if *c == b => break,
                        _ => j += 1,
                    }
                }
                t[i..=j].iter().for_each(|&c| l.see(c));
                i = j + 1;
                v.push(Tok { k: K::Word, b, first, pos: st as u32, end: i as u32, line, ind });
                continue;
            }
            _ => {
                while i < t.len() && !t[i].is_ascii_whitespace() && !matches!(t[i], b',' | b':' | b'{' | b'}' | b'[' | b']' | b'"' | b'\'') && !(i > st && t[i] == b'/') {
                    l.see(t[i]);
                    i += 1;
                }
                v.push(Tok { k: K::Word, b, first, pos: st as u32, end: i as u32, line, ind });
                continue;
            }
        };
        l.see(b);
        i += 1;
        v.push(Tok { k, b, first, pos: st as u32, end: i as u32, line, ind });
    }
    Some(v)
}

fn mate(b: u8) -> u8 {
    match b {
        b'{' => b'}',
        b'[' => b']',
        b'}' => b'{',
        _ => b'[',
    }
}

fn json_nests(v: &[Tok]) -> bool {
    let mut st = Vec::new();
    for t in v {
        match t.k {
            K::Open => st.push(t.b),
            K::Close if st.pop() != Some(mate(t.b)) => return false,
            _ => {}
        }
    }
    st.is_empty()
}

/// is the text indented the usual way: what follows a line that ends in a bracket is deeper than that line (nine times in ten)
fn json_trust(v: &[Tok]) -> bool {
    let (mut good, mut all) = (0, 0);
    for w in v.windows(2) {
        if w[0].k == K::Open && w[1].line > w[0].line && w[1].k != K::Close {
            all += 1;
            good += (w[1].ind > w[0].ind) as u32;
        }
    }
    all > 0 && good * 10 >= all * 9
}

#[derive(Clone, Copy)]
struct Frame {
    b: u8,
    line: u32,
    ind: u32,
    /// the bracket was the last thing on its line, and the only one opened there
    block: bool,
}

/// the changes that make the brackets nest, and how many oddities are left (fewer is better)
fn json_edits(text: &[u8], v: &[Tok], trust: bool) -> (Vec<Edit>, usize) {
    let opens = v.iter().filter(|t| t.k == K::Open).count();
    let closes = v.iter().filter(|t| t.k == K::Close).count();
    let commas = v.iter().filter(|t| t.k == K::Comma).count();
    let comma_first = v.iter().filter(|t| t.k == K::Comma && t.first).count() * 5 > commas && commas > 5;
    // "/}/" without the bracket would become the start of a comment
    let gap = |p: usize| if p > 0 && text[p - 1] == b'/' { vec![b' '] } else { vec![] };
    let mut st: Vec<Frame> = Vec::new();
    let mut ed: Vec<Edit> = Vec::new();
    let mut odd = 0usize;
    let mut prev: Option<usize> = None; // the last token that stays
    let mut tops = 0usize;
    let mut shut: Option<(Frame, usize)> = None; // the block closed last, and by which token
    for i in 0..v.len() {
        let t = v[i];
        // where a missing bracket goes: right behind the last value, before its comma
        let anchor = match prev {
            Some(p) if v[p].k == K::Comma && p > 0 => v[p - 1].end as usize,
            Some(p) => v[p].end as usize,
            None => 0,
        };
        let add = |st: &mut Vec<Frame>, ed: &mut Vec<Edit>| {
            let f = st.pop().unwrap();
            ed.push(Edit { pos: anchor, del: 0, ins: vec![mate(f.b)], act: Act::Added, was: String::new() });
        };
        let after_colon = prev.is_some_and(|p| v[p].k == K::Colon);
        let next = v.get(i + 1);
        if t.k != K::Close {
            if trust && t.first && !after_colon && t.k != K::Colon && !(comma_first && t.k == K::Comma) {
                while st.last().is_some_and(|f| f.line < t.line && t.ind <= f.ind) {
                    add(&mut st, &mut ed);
                }
            }
            // one closing bracket too many, and what follows does not fit here but does fit the block it closed: that one was the extra
            let key = t.k == K::Word && next.is_some_and(|n| n.k == K::Colon);
            if closes > opens && matches!(t.k, K::Word | K::Open) && prev.is_some_and(|p| v[p].k == K::Comma) {
                if let Some((f, at)) = shut.filter(|s| Some(s.1 + 1) == prev) {
                    let here = st.last().map(|f| f.b);
                    if (f.b == b'{' && key && here != Some(b'{')) || (f.b == b'[' && !key && here != Some(b'[')) {
                        st.push(f);
                        ed.push(Edit { pos: v[at].pos as usize, del: 1, ins: gap(v[at].pos as usize), act: Act::Removed, was: String::new() });
                        shut = None;
                    }
                }
            }
            if prev.is_some_and(|p| v[p].k != K::Open) {
                // a key cannot stand in a list, and a block cannot stand where a key belongs
                if t.k == K::Word && next.is_some_and(|n| n.k == K::Colon) && !after_colon && st.iter().any(|f| f.b == b'{') {
                    while st.last().is_some_and(|f| f.b == b'[') {
                        add(&mut st, &mut ed);
                    }
                }
                if t.k == K::Open && !after_colon && st.last().is_some_and(|f| f.b == b'{') && st.iter().any(|f| f.b == b'[') {
                    while st.last().is_some_and(|f| f.b == b'{') {
                        add(&mut st, &mut ed);
                    }
                }
            }
            if st.is_empty() && t.k != K::Comma {
                tops += 1;
            }
            if t.k == K::Open {
                let lone = !st.iter().rev().take_while(|f| f.line == t.line).any(|_| true);
                st.push(Frame { b: t.b, line: t.line, ind: t.ind, block: lone && next.is_some_and(|n| n.line > t.line) });
            }
            prev = Some(i);
            continue;
        }
        // ---- a closing bracket
        let want = mate(t.b);
        let drop_it = |ed: &mut Vec<Edit>| ed.push(Edit { pos: t.pos as usize, del: 1, ins: gap(t.pos as usize), act: Act::Removed, was: String::new() });
        let swap = |ed: &mut Vec<Edit>, f: &Frame| ed.push(Edit { pos: t.pos as usize, del: 1, ins: vec![mate(f.b)], act: Act::Changed, was: (t.b as char).to_string() });
        // the next thing that is not a comma: does the block go on after this bracket?
        let after = v[i + 1..].iter().find(|n| n.k != K::Comma).filter(|n| n.line > t.line);
        if trust && t.first {
            while st.last().is_some_and(|f| f.line < t.line && f.ind > t.ind) {
                add(&mut st, &mut ed);
            }
            let Some(&top) = st.last() else {
                drop_it(&mut ed);
                continue;
            };
            if top.ind == t.ind {
                match st.iter().rev().take_while(|f| f.ind == t.ind).position(|f| f.b == want) {
                    Some(k) => {
                        (0..k).for_each(|_| add(&mut st, &mut ed));
                        st.pop();
                    }
                    None => {
                        swap(&mut ed, &top);
                        st.pop();
                    }
                }
                prev = Some(i);
                continue;
            }
            if top.line < t.line {
                // it stands deeper than the block it would close
                let goes_on = top.block && after.is_some_and(|n| n.ind > top.ind || (n.k == K::Close && n.first && n.ind == top.ind && n.b == t.b));
                if top.b != want || goes_on {
                    drop_it(&mut ed);
                    continue;
                }
            }
        }
        let Some(&top) = st.last() else {
            drop_it(&mut ed);
            continue;
        };
        if top.b == want {
            if trust && !t.first && top.block && after.is_some_and(|n| n.ind > top.ind || (n.k == K::Close && n.first && n.ind == top.ind && n.b == t.b)) {
                drop_it(&mut ed);
                continue;
            }
            // the outermost block cannot end here when a comma follows: then this bracket is the one too many
            if st.len() == 1 && closes >= opens && next.is_some_and(|n| n.k == K::Comma) {
                drop_it(&mut ed);
                continue;
            }
            shut = st.pop().map(|f| (f, i));
        } else {
            let k = st.iter().rposition(|f| f.b == want);
            if opens > closes && k.is_some() {
                while st.last().is_some_and(|f| f.b != want) {
                    add(&mut st, &mut ed);
                }
                st.pop();
            } else if closes > opens {
                drop_it(&mut ed);
                continue;
            } else {
                swap(&mut ed, &top);
                st.pop();
            }
        }
        prev = Some(i);
    }
    let end = prev.map_or(text.len(), |p| v[p].end as usize);
    while let Some(f) = st.pop() {
        ed.push(Edit { pos: end, del: 0, ins: vec![mate(f.b)], act: Act::Added, was: String::new() });
    }
    odd += ed.len() + 3 * tops.saturating_sub(1);
    (ed, odd)
}

// ───────────── XML ─────────────

#[derive(Debug, Clone, Copy, PartialEq)]
enum X {
    Start,
    End,
    Empty,
}

#[derive(Debug, Clone, Copy)]
struct Tag {
    k: X,
    name: (u32, u32),
    first: bool,
    /// nothing but blanks between this tag and the end of its line
    last: bool,
    pos: u32,
    end: u32,
    line: u32,
    ind: u32,
}

const VOID: [&str; 14] = ["br", "hr", "img", "input", "meta", "link", "area", "base", "col", "embed", "param", "source", "track", "wbr"];

/// names of elements that are closed somewhere in the text: `<link>…</link>` in a feed is not the empty `<link>` of a web page
pub fn closed_names(t: &[u8]) -> HashSet<Vec<u8>> {
    let mut out = HashSet::new();
    for p in memchr::memmem::find_iter(t, b"</") {
        let n = &t[p + 2..];
        let e = n.iter().position(|b| b.is_ascii_whitespace() || *b == b'>').unwrap_or(n.len());
        if e < 20 && VOID.contains(&String::from_utf8_lossy(&n[..e]).to_ascii_lowercase().as_str()) {
            out.insert(n[..e].to_vec());
        }
    }
    out
}

/// one tag, comment, CDATA or instruction that starts at `i`; returns its end, or `None` when it never ends
pub fn markup_end(t: &[u8], i: usize) -> Option<usize> {
    let rest = &t[i..];
    let to = |seq: &[u8], from: usize| memchr::memmem::find(rest.get(from..)?, seq).map(|p| i + from + p + seq.len());
    if rest.starts_with(b"<?") {
        return to(b"?>", 2);
    }
    if rest.starts_with(b"<!--") {
        return to(b"-->", 4);
    }
    if rest.starts_with(b"<![") {
        return to(b"]]>", 3);
    }
    let track = rest.starts_with(b"<!");
    let (mut q, mut depth) = (0u8, 0i32);
    for (k, &b) in rest.iter().enumerate().skip(1) {
        if q != 0 {
            if b == q {
                q = 0;
            }
        } else {
            match b {
                b'"' | b'\'' => q = b,
                b'[' if track => depth += 1,
                b']' if track => depth -= 1,
                b'>' if depth <= 0 => return Some(i + k + 1),
                _ => {}
            }
        }
    }
    None
}

fn xml_tokens(t: &[u8]) -> Option<Vec<Tag>> {
    let mut v = Vec::new();
    let mut l = Lines::new();
    let closed = closed_names(t);
    let mut i = 0;
    while i < t.len() {
        if t[i] != b'<' {
            l.see(t[i]);
            i += 1;
            continue;
        }
        let e = markup_end(t, i)?;
        let (first, line, ind) = (l.fresh, l.line, l.ind);
        t[i..e].iter().for_each(|&c| l.see(c));
        let c = *t.get(i + 1)?;
        if c != b'?' && c != b'!' {
            let skip = if c == b'/' { 2 } else { 1 };
            let n = &t[i + skip..e];
            let len = n.iter().position(|b| b.is_ascii_whitespace() || matches!(b, b'>' | b'/')).unwrap_or(n.len());
            let name = &n[..len];
            let void = VOID.contains(&String::from_utf8_lossy(name).to_ascii_lowercase().as_str()) && !closed.contains(name);
            let k = if c == b'/' { X::End } else if t[..e].ends_with(b"/>") || void { X::Empty } else { X::Start };
            let last = t[e..].iter().find(|b| !matches!(b, b' ' | b'\t' | b'\r')).is_none_or(|b| *b == b'\n');
            v.push(Tag { k, name: ((i + skip) as u32, (i + skip + len) as u32), first, last, pos: i as u32, end: e as u32, line, ind });
        }
        i = e;
    }
    Some(v)
}

fn xml_trust(v: &[Tag]) -> bool {
    let (mut good, mut all) = (0, 0);
    for w in v.windows(2) {
        if w[0].k == X::Start && w[0].last && w[0].first && w[1].first && w[1].k != X::End {
            all += 1;
            good += (w[1].ind > w[0].ind) as u32;
        }
    }
    all > 0 && good * 10 >= all * 9
}

fn xml_edits(t: &[u8], v: &[Tag], trust: bool) -> (Vec<Edit>, usize) {
    let nm = |x: &Tag| &t[x.name.0 as usize..x.name.1 as usize];
    let mut bal: HashMap<&[u8], i64> = HashMap::new(); // openings minus closings, by name
    for x in v {
        match x.k {
            X::Start => *bal.entry(nm(x)).or_insert(0) += 1,
            X::End => *bal.entry(nm(x)).or_insert(0) -= 1,
            X::Empty => {}
        }
    }
    let close = |f: &Tag| [b"</", nm(f), b">"].concat();
    let mut st: Vec<Tag> = Vec::new();
    let mut ed: Vec<Edit> = Vec::new();
    let mut tops = 0;
    for x in v {
        // a missing closing tag goes behind the last thing that is not a blank
        let anchor = t[..x.pos as usize].trim_ascii_end().len();
        let add = |st: &mut Vec<Tag>, ed: &mut Vec<Edit>| {
            let f = st.pop().unwrap();
            ed.push(Edit { pos: anchor, del: 0, ins: close(&f), act: Act::Added, was: String::new() });
        };
        if x.k != X::End {
            if trust && x.first {
                while st.last().is_some_and(|f| f.line < x.line && f.first && x.ind <= f.ind) {
                    add(&mut st, &mut ed);
                }
            }
            if st.is_empty() {
                tops += 1;
            }
            if x.k == X::Start {
                st.push(*x);
            }
            continue;
        }
        if st.last().is_some_and(|f| nm(f) == nm(x)) && !(trust && x.first && st.last().is_some_and(|f| f.first && f.line < x.line && f.ind > x.ind) && st.iter().any(|f| nm(f) == nm(x) && f.ind == x.ind)) {
            st.pop();
            continue;
        }
        let k = (if trust && x.first { st.iter().rposition(|f| nm(f) == nm(x) && f.ind == x.ind) } else { None }).or_else(|| st.iter().rposition(|f| nm(f) == nm(x)));
        if let Some(k) = k {
            while st.len() > k + 1 {
                add(&mut st, &mut ed);
            }
            st.pop();
            continue;
        }
        let whole = (x.pos as usize, (x.end - x.pos) as usize);
        match st.last() {
            // a closing tag with another name where this element should end: a typing mistake in the name
            Some(f) if bal.get(nm(f)).is_some_and(|n| *n > 0) && (f.line == x.line || (x.first && f.ind == x.ind) || !trust) => {
                ed.push(Edit { pos: whole.0, del: whole.1, ins: close(f), act: Act::Changed, was: String::from_utf8_lossy(&t[whole.0..whole.0 + whole.1]).into_owned() });
                st.pop();
            }
            _ => ed.push(Edit { pos: whole.0, del: whole.1, ins: vec![], act: Act::Removed, was: String::new() }),
        }
    }
    let end = t.trim_ascii_end().len();
    while let Some(f) = st.pop() {
        ed.push(Edit { pos: end, del: 0, ins: close(&f), act: Act::Added, was: String::new() });
    }
    let odd = ed.len() + 3 * (tops as usize).saturating_sub(1);
    (ed, odd)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn fixed(s: &str) -> (Value, Vec<String>) {
        let mut out = Vec::new();
        let (_, notes) = crate::jsonfix::repair(s.as_bytes(), &mut out, Some(2), 0).unwrap();
        (serde_json::from_slice(&out).unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out))), say(&notes))
    }
    fn say(n: &[Note]) -> Vec<String> {
        n.iter().map(|n| format!("{:?} {} {}@{}", n.act, n.was, n.what, n.line).replace("  ", " ")).collect()
    }

    #[test]
    fn a_list_item_without_its_end() {
        let (v, n) = fixed("{\n  \"rows\": [\n    {\n      \"id\": 1,\n      \"n\": \"a\"\n    ,\n    {\n      \"id\": 2\n    }\n  ],\n  \"page\": 1\n}\n");
        assert_eq!(v, json!({"rows": [{"id": 1, "n": "a"}, {"id": 2}], "page": 1}));
        assert_eq!(n, ["Added }@6"]);
    }

    #[test]
    fn a_block_in_the_middle() {
        let (v, n) = fixed("{\n  \"user\": {\n    \"id\": 1,\n    \"n\": \"a\"\n  ,\n  \"page\": 1,\n  \"size\": 20\n}\n");
        assert_eq!(v, json!({"user": {"id": 1, "n": "a"}, "page": 1, "size": 20}));
        assert_eq!(n, ["Added }@5"]);
        // the whole line is gone, comma too
        let (v, _) = fixed("{\n  \"user\": {\n    \"id\": 1\n  \"page\": 1\n}\n");
        assert_eq!(v, json!({"user": {"id": 1}, "page": 1}));
    }

    #[test]
    fn a_list_before_the_next_key() {
        assert_eq!(fixed("{\n  \"ids\": [1, 2,\n  \"name\": \"x\"\n}\n").0, json!({"ids": [1, 2], "name": "x"}));
        assert_eq!(fixed("{\"ids\":[1,2,\"name\":\"x\"}").0, json!({"ids": [1, 2], "name": "x"}));
        assert_eq!(fixed("[{\"id\":1,{\"id\":2}]").0, json!([{"id": 1}, {"id": 2}]));
        assert_eq!(fixed("{\n  \"ids\": [1, 2\n}\n").0, json!({"ids": [1, 2]}));
    }

    #[test]
    fn extra_and_wrong_brackets() {
        let (v, n) = fixed("{\n  \"a\": {\"x\": 1}},\n  \"b\": 2\n}\n");
        assert_eq!(v, json!({"a": {"x": 1}, "b": 2}));
        assert_eq!(n, ["Removed }@4"]);
        let (v, n) = fixed("{\n  \"a\": {\"x\": 1],\n  \"b\": 2\n}\n");
        assert_eq!(v, json!({"a": {"x": 1}, "b": 2}));
        assert_eq!(n, ["Changed ] }@4"]);
        assert_eq!(fixed("{\n  \"a\": {\n    \"x\": 1\n  ],\n  \"b\": 2\n}\n").0, json!({"a": {"x": 1}, "b": 2}));
        assert_eq!(fixed("{\n  \"a\": {\n    \"x\": 1\n  }\n  },\n  \"b\": 2\n}\n").0, json!({"a": {"x": 1}, "b": 2}));
    }

    #[test]
    fn good_nesting_is_left_alone() {
        for s in ["{\"a\":[1,{\"b\":2}]}", "{\n\"a\": 1,\n\"b\": [\n1,\n2\n]\n}", "{'a': \"}]\", // ]\n b: [1,],}", "{\"a\":1}\n{\"a\":2}\n"] {
            assert!(json(s.as_bytes()).is_none(), "{s}");
        }
        assert!(xml(b"<a><b>x</b><c/></a>").is_none());
        assert!(xml(b"<rss><link>http://x</link></rss>").is_none());
    }

    #[test]
    fn a_line_out_of_place_does_not_close_everything() {
        let (v, _) = fixed("{\n  \"a\": {\n    \"b\": {\n\"c\": 1,\n      \"d\": 2\n    },\n    \"e\": {\n      \"f\": {\n        \"g\": 3\n      }\n    },\n    \"h\": [\n      {\n        \"i\": {\n          \"j\": {\n            \"k\": {\n              \"l\": {\n                \"m\": {\n                  \"n\": 1\n                }\n              }\n            }\n          }\n        }\n      }\n    ]\n  }\n");
        assert_eq!(v["a"]["b"], json!({"c": 1, "d": 2}));
        assert_eq!(v["a"]["e"]["f"]["g"], 3);
    }

    /// any mix of brackets, tags, quotes and line breaks: no crash, and the brackets nest afterwards
    #[test]
    fn garbage_in_any_mix() {
        let mut x = 12345u64;
        let mut rnd = |n: usize| {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (x >> 33) as usize % n
        };
        let j = ["{", "}", "[", "]", ",", ":", "\"a\"", "1", "\n", "\n  ", "\n    ", "'b'", "// c\n", "/", "true", "é"];
        let t = ["<a>", "</a>", "<b x='1'>", "</b>", "<c/>", "text", "\n", "\n  ", "<br>", "</zz>", "<!-- x -->", "&", "<", ">", "é"];
        for n in 0..40_000 {
            let s: String = (0..rnd(24)).map(|_| j[rnd(j.len())]).collect();
            if let Some((o, _)) = json(s.as_bytes()) {
                assert!(json_nests(&json_tokens(&o).unwrap()), "{s:?} -> {}", String::from_utf8_lossy(&o));
            }
            let s: String = (0..rnd(24)).map(|_| t[rnd(if n % 2 == 0 { 11 } else { t.len() })]).collect();
            if let Some((o, _)) = xml(s.as_bytes()) {
                assert!(xml(&o).is_none(), "{s:?} -> {}", String::from_utf8_lossy(&o));
            }
            let _ = crate::xmlq::parse(s.as_bytes());
        }
    }

    fn xfixed(s: &str) -> (String, Vec<String>) {
        let mut out = Vec::new();
        let (_, notes) = crate::xmlfmt::repair(s.as_bytes(), &mut out, Some(2)).unwrap();
        (String::from_utf8(out).unwrap(), say(&notes))
    }

    #[test]
    fn xml_tags() {
        let (o, n) = xfixed("<a>\n  <b>\n    <c>1</c>\n  <d>2</d>\n</a>\n");
        assert_eq!(o, "<a>\n  <b>\n    <c>1</c>\n  </b>\n  <d>2</d>\n</a>\n");
        assert_eq!(n, ["Added </b>@4"]);
        let (o, n) = xfixed("<a>\n  <name>x</nmae>\n  <b>y</b>\n</a>\n");
        assert_eq!(o, "<a>\n  <name>x</name>\n  <b>y</b>\n</a>\n");
        assert_eq!(n, ["Changed </nmae> </name>@2"]);
        assert_eq!(xfixed("<a>\n  <b>y</b>\n  </z>\n  <c>1</c>\n</a>\n").0, "<a>\n  <b>y</b>\n  <c>1</c>\n</a>\n");
        // a feed's <link> has text; it is not the empty tag of a web page
        assert_eq!(xfixed("<r>\n  <i>\n    <link>u</link>\n  <i>\n    <link>v</link>\n  </i>\n</r>\n").0, "<r>\n  <i>\n    <link>u</link>\n  </i>\n  <i>\n    <link>v</link>\n  </i>\n</r>\n");
    }
}
