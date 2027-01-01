//! Code folding: which blocks of a file can be collapsed. Brackets ({ and [ to their closing line) for JSON and code,
//! indentation for Python and YAML. A fold hides the lines after its first line up to and including its last line.

pub struct Fold {
    pub start: usize,
    pub end: usize,
    /// what the closing line says (`}`, `},`, `]`), shown after the dots of a collapsed block
    pub tail: String,
}

fn tail_of(line: &[u8]) -> String {
    let t = String::from_utf8_lossy(line);
    let t = t.trim();
    t.chars().take(if t.starts_with("</") { 48 } else { 12 }).collect()
}

/// Folds from brackets. `code` also understands '...' and `...` strings and // comments.
pub fn brackets(count: usize, line: impl Fn(usize) -> Vec<u8>, code: bool) -> Vec<Fold> {
    let mut stack: Vec<usize> = Vec::new();
    let mut out: Vec<(usize, usize)> = Vec::new();
    for i in 0..count {
        let l = line(i);
        if l.len() > 20_000 {
            continue;
        }
        let mut q: Option<u8> = None;
        let mut esc = false;
        let mut k = 0;
        while k < l.len() {
            let b = l[k];
            if let Some(qc) = q {
                if esc {
                    esc = false;
                } else if b == b'\\' {
                    esc = true;
                } else if b == qc {
                    q = None;
                }
            } else {
                match b {
                    b'"' => q = Some(b'"'),
                    b'\'' if code => q = Some(b'\''),
                    b'`' if code => q = Some(b'`'),
                    b'/' if code && l.get(k + 1) == Some(&b'/') => break,
                    b'{' | b'[' => {
                        if stack.len() < 4000 {
                            stack.push(i)
                        }
                    }
                    b'}' | b']' => {
                        if let Some(s) = stack.pop() {
                            if s < i {
                                out.push((s, i));
                            }
                        }
                    }
                    _ => {}
                }
            }
            k += 1;
        }
    }
    finish(out, &line)
}

/// Folds from indentation (a line followed by deeper lines).
pub fn indents(count: usize, line: impl Fn(usize) -> Vec<u8>) -> Vec<Fold> {
    let mut stack: Vec<(usize, usize)> = Vec::new(); // (line, indent)
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut last = 0usize;
    let mut any = false;
    for i in 0..count {
        let l = line(i);
        if l.iter().all(|b| b.is_ascii_whitespace()) {
            continue;
        }
        let mut ind = 0;
        for &b in l.iter() {
            match b {
                b' ' => ind += 1,
                b'\t' => ind += 4,
                _ => break,
            }
        }
        while let Some(&(s, si)) = stack.last() {
            if si >= ind {
                stack.pop();
                if last > s {
                    out.push((s, last));
                }
            } else {
                break;
            }
        }
        stack.push((i, ind));
        last = i;
        any = true;
    }
    if any {
        while let Some((s, _)) = stack.pop() {
            if last > s {
                out.push((s, last));
            }
        }
    }
    finish(out, &line)
}

/// Folds from tags (XML, HTML): an element, or a comment, from its first line to its closing one. In HTML the { } blocks inside
/// <script> and <style> fold too. Tags that do not match are skipped.
pub fn tags(count: usize, line: impl Fn(usize) -> Vec<u8>, html: bool) -> Vec<Fold> {
    #[derive(PartialEq)]
    enum In {
        Text,
        /// inside a tag: (quote, the last byte that was not a blank)
        Tag(u8, u8),
        Until(&'static [u8]),
        /// script or style: only its own closing tag ends it
        Raw(&'static [u8]),
    }
    let mut stack: Vec<(usize, Vec<u8>)> = Vec::new();
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut raw: Vec<(usize, usize)> = Vec::new();
    let mut at = In::Text;
    let mut start = 0; // the line where the tag or comment began
    let mut name: Vec<u8> = Vec::new();
    for i in 0..count {
        let l = line(i);
        let mut k = 0;
        while k < l.len() {
            match at {
                In::Until(end) => match memchr::memmem::find(&l[k..], end) {
                    Some(p) => {
                        k += p + end.len();
                        at = In::Text;
                        if start < i {
                            out.push((start, i));
                        }
                    }
                    None => break,
                },
                In::Raw(end) => match l[k..].windows(end.len()).position(|w| w.eq_ignore_ascii_case(end)) {
                    Some(p) => {
                        raw.push((start, i));
                        k += p;
                        at = In::Text;
                    }
                    None => break,
                },
                In::Tag(q, last) => {
                    let b = l[k];
                    k += 1;
                    if q != 0 {
                        at = In::Tag(if b == q { 0 } else { q }, b);
                    } else if b == b'>' {
                        at = In::Text;
                        if last != b'/' {
                            if html && name.eq_ignore_ascii_case(b"script") {
                                at = In::Raw(b"</script");
                            } else if html && name.eq_ignore_ascii_case(b"style") {
                                at = In::Raw(b"</style");
                            }
                            if stack.len() < 4000 {
                                stack.push((start, std::mem::take(&mut name)));
                            }
                            start = i;
                        }
                    } else {
                        at = In::Tag(if matches!(b, b'"' | b'\'') { b } else { 0 }, if b.is_ascii_whitespace() { last } else { b });
                    }
                }
                In::Text => {
                    let Some(p) = memchr::memchr(b'<', &l[k..]) else { break };
                    k += p;
                    let r = &l[k..];
                    if r.starts_with(b"<!--") {
                        (at, start) = (In::Until(b"-->"), i);
                        k += 4;
                    } else if r.starts_with(b"<![CDATA[") {
                        (at, start) = (In::Until(b"]]>"), i);
                        k += 9;
                    } else if r.starts_with(b"<?") {
                        (at, start) = (In::Until(b"?>"), i);
                        k += 2;
                    } else if r.starts_with(b"</") {
                        let n = name_at(&r[2..]);
                        k += 2 + n.len();
                        let same = |x: &[u8]| if html { x.eq_ignore_ascii_case(n) } else { x == n };
                        if let Some(j) = stack.iter().rposition(|x| same(&x.1)) {
                            let s = stack[j].0;
                            stack.truncate(j);
                            if s < i {
                                out.push((s, i));
                            }
                        }
                    } else if r.get(1).is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_' || *c >= 0x80) {
                        name = name_at(&r[1..]).to_vec();
                        k += 1 + name.len();
                        (at, start) = (In::Tag(0, 0), i);
                    } else {
                        k += 1;
                    }
                }
            }
        }
    }
    if !raw.is_empty() {
        let inside = |i: usize| {
            let k = raw.partition_point(|r| r.1 <= i);
            raw.get(k).is_some_and(|r| r.0 < i)
        };
        out.extend(brackets(count, |i| if inside(i) { line(i) } else { vec![] }, true).iter().map(|f| (f.start, f.end)));
    }
    finish(out, &line)
}

fn name_at(b: &[u8]) -> &[u8] {
    &b[..b.iter().position(|c| c.is_ascii_whitespace() || matches!(c, b'>' | b'/' | b'<')).unwrap_or(b.len())]
}

fn finish(mut v: Vec<(usize, usize)>, line: &impl Fn(usize) -> Vec<u8>) -> Vec<Fold> {
    // one fold per start line: the longest
    v.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    v.dedup_by_key(|x| x.0);
    v.truncate(200_000);
    v.into_iter().map(|(s, e)| Fold { start: s, end: e, tail: tail_of(&line(e)) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(s: &str) -> Vec<Vec<u8>> {
        s.lines().map(|l| l.as_bytes().to_vec()).collect()
    }

    #[test]
    fn json_objects_and_arrays_fold() {
        let l = lines("{\n  \"a\": [\n    1,\n    2\n  ],\n  \"b\": {\n    \"c\": \"}\"\n  }\n}");
        let f = brackets(l.len(), |i| l[i].clone(), false);
        let r: Vec<(usize, usize)> = f.iter().map(|x| (x.start, x.end)).collect();
        assert_eq!(r, vec![(0, 8), (1, 4), (5, 7)]);
        assert_eq!(f[1].tail, "],");
    }

    #[test]
    fn brackets_inside_strings_do_not_count() {
        let l = lines("{\n  \"s\": \"{ [ (\"\n}");
        let f = brackets(l.len(), |i| l[i].clone(), false);
        assert_eq!(f.len(), 1);
    }

    #[test]
    fn xml_and_html_tags_fold() {
        let show = |v: Vec<Fold>| v.iter().map(|f| format!("{}-{} {}", f.start, f.end, f.tail)).collect::<Vec<_>>();
        let t = |s: &str, html| {
            let l = lines(s);
            show(tags(l.len(), |i| l[i].clone(), html))
        };
        assert_eq!(t("<?xml?>\n<a>\n <w:b x=\"1>2\"\n   y='2'>\n  <c>1</c><d/>\n </w:b>\n <!-- x\n <q> -->\n</a>", false), ["1-8 </a>", "2-5 </w:b>", "6-7 <q> -->"]);
        assert_eq!(t("<a>\n<b>\n</c>\n</a>", false), ["0-3 </a>"]);
        assert_eq!(t("<div>\n<p>one\n<br>\n<script>\nif (a < b) {\n x\n}\n</SCRIPT>\n</div>", true), ["0-8 </div>", "3-7 </SCRIPT>", "4-6 }"]);
        assert_eq!(t("a < b\n<1>\n2 > 1", false), Vec::<String>::new());
    }

    #[test]
    fn one_line_blocks_do_not_fold() {
        let l = lines("[\n  { \"id\": 1 },\n  { \"id\": 2 }\n]");
        let f = brackets(l.len(), |i| l[i].clone(), false);
        assert_eq!(f.len(), 1);
    }

    #[test]
    fn closing_and_opening_on_one_line() {
        let l = lines("[\n  {\n    \"a\": 1\n  }, {\n    \"b\": 2\n  }\n]");
        let r: Vec<(usize, usize)> = brackets(l.len(), |i| l[i].clone(), false).iter().map(|x| (x.start, x.end)).collect();
        assert_eq!(r, vec![(0, 6), (1, 3), (3, 5)]);
    }

    #[test]
    fn code_comments_are_ignored() {
        let l = lines("fn a() {\n    // }\n    x();\n}");
        let r: Vec<(usize, usize)> = brackets(l.len(), |i| l[i].clone(), true).iter().map(|x| (x.start, x.end)).collect();
        assert_eq!(r, vec![(0, 3)]);
    }

    #[test]
    fn indentation_folds() {
        let l = lines("a:\n  b:\n    c: 1\n\n    d: 2\n  e: 3\nf: 4");
        let r: Vec<(usize, usize)> = indents(l.len(), |i| l[i].clone()).iter().map(|x| (x.start, x.end)).collect();
        assert_eq!(r, vec![(0, 5), (1, 4)]);
    }
}
