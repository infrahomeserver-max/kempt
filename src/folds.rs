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
    t.chars().take(12).collect()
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
