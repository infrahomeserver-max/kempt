//! Find everywhere: look for the words of the find bar in the open files and in the files of a folder, including the
//! text of word-processor, presentation, spreadsheet and PDF files. Nothing is changed and the vault is never searched.

use crate::search::Matcher;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, Instant};

pub const MAX_HITS: usize = 1000;
const PER_FILE: usize = 200;
const MAX_FILES: usize = 4000;
const MAX_DEPTH: usize = 8;
const TIME: Duration = Duration::from_secs(8);
const MAX_SIZE: u64 = 64 << 20;

pub struct Out {
    pub hits: Vec<Value>,
    pub files: HashSet<String>,
    pub truncated: bool,
}

/// the matching part of a long line, with the match spans relative to the text that is returned
fn snippet(m: &Matcher, line: &[u8]) -> (String, Vec<[usize; 2]>) {
    let s = String::from_utf8_lossy(line).trim_end_matches(['\r', '\n']).to_string();
    let r = m.ranges(s.as_bytes());
    let first = r.first().map(|x| x.start).unwrap_or(0);
    let mut from = first.saturating_sub(40);
    while from > 0 && !s.is_char_boundary(from) {
        from -= 1;
    }
    let mut to = (from + 200).min(s.len());
    while to < s.len() && !s.is_char_boundary(to) {
        to += 1;
    }
    let text = s[from..to].to_string();
    let spans = r.iter().filter(|x| x.start >= from && x.end <= to).take(20).map(|x| [text[..x.start - from].chars().count(), text[..x.end - from].chars().count()]).collect();
    (text, spans)
}

fn push(out: &mut Out, m: &Matcher, file: Value, line: &[u8], at: Value) -> bool {
    if out.hits.len() >= MAX_HITS {
        out.truncated = true;
        return false;
    }
    let (text, spans) = snippet(m, line);
    let mut h = file;
    h["text"] = json!(text);
    h["spans"] = json!(spans);
    for (k, v) in at.as_object().cloned().unwrap_or_default() {
        h[k] = v;
    }
    out.files.insert(h["name"].as_str().unwrap_or("").to_string() + "\u{1}" + h["path"].as_str().unwrap_or("") + &h["doc"].to_string());
    out.hits.push(h);
    true
}

/// the lines of one text (a document that is open, or text taken out of a file)
pub fn scan_lines<'a>(out: &mut Out, m: &Matcher, file: &Value, lines: impl Iterator<Item = (usize, &'a [u8])>, label: &dyn Fn(usize) -> Value) {
    let mut n = 0;
    for (i, l) in lines {
        if m.line_matches(l) {
            if !push(out, m, file.clone(), l, label(i)) {
                return;
            }
            n += 1;
            if n >= PER_FILE {
                return;
            }
        }
    }
}

fn is_text(buf: &[u8]) -> bool {
    !buf.iter().take(8192).any(|&b| b == 0)
}

fn skip_dir(name: &str) -> bool {
    name.starts_with('.') || matches!(name, "node_modules" | "target" | "__pycache__" | "venv" | "site-packages")
}

fn file_hits(out: &mut Out, m: &Matcher, path: &Path) {
    let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let lower = name.to_ascii_lowercase();
    let pstr = path.to_string_lossy().to_string();
    let file = json!({"path": pstr, "name": name});
    if lower.ends_with(".pdf") {
        let Ok(d) = lopdf::Document::load(path) else { return };
        let pages: Vec<u32> = d.get_pages().keys().copied().collect();
        let mut n = 0;
        for pg in pages.iter().take(2000) {
            let Ok(t) = d.extract_text(&[*pg]) else { continue };
            for l in t.lines() {
                if m.line_matches(l.as_bytes()) {
                    if !push(out, m, file.clone(), l.as_bytes(), json!({"page": pg, "label": format!("p{pg}")})) {
                        return;
                    }
                    n += 1;
                    if n >= PER_FILE {
                        return;
                    }
                }
            }
        }
        return;
    }
    if lower.ends_with(".xlsx") || lower.ends_with(".xlsm") {
        let Ok(mut b) = crate::xlsx::Book::open(path) else { return };
        for si in 0..b.names.len().min(50) {
            let sheet_name = b.names[si].0.clone();
            let Ok(s) = b.sheet(si) else { continue };
            let lines = s.csv.split(|&c| c == b'\n').enumerate();
            let sn = sheet_name.clone();
            scan_lines(out, m, &file, lines, &|i| json!({"sheet": sn, "line": i, "label": format!("{} r{}", sn, i + 1)}));
            if out.truncated {
                return;
            }
        }
        return;
    }
    if crate::office::is_office(&lower) {
        let Ok((text, _)) = crate::office::extract(path) else { return };
        scan_lines(out, m, &file, text.split('\n').enumerate().map(|(i, l)| (i, l.as_bytes())), &|i| json!({"line": i, "label": format!("{}", i + 1)}));
        return;
    }
    let Ok(meta) = std::fs::metadata(path) else { return };
    if meta.len() > MAX_SIZE || meta.len() == 0 {
        return;
    }
    let Ok(buf) = std::fs::read(path) else { return };
    if !is_text(&buf) {
        return;
    }
    scan_lines(out, m, &file, buf.split(|&c| c == b'\n').enumerate(), &|i| json!({"line": i, "label": format!("{}", i + 1)}));
}

/// every file of `dir` (and the folders in it), except those in `skip` (open, searched already) and, directly in `dir`, those named in `skip_names`
/// (word-processor and spreadsheet files are open under a name without their path)
pub fn folder_hits(out: &mut Out, m: &Matcher, dir: &Path, skip: &HashSet<String>, skip_names: &HashSet<String>) {
    let t0 = Instant::now();
    let mut seen = 0usize;
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
    while let Some((d, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        let mut ents: Vec<_> = rd.flatten().collect();
        ents.sort_by_key(|e| e.file_name());
        let mut sub = Vec::new();
        for e in ents {
            let Ok(ft) = e.file_type() else { continue };
            let p = e.path();
            let nm = e.file_name().to_string_lossy().to_string();
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                if depth < MAX_DEPTH && !skip_dir(&nm) {
                    sub.push((p, depth + 1));
                }
                continue;
            }
            if nm.starts_with('.') || skip.contains(&p.to_string_lossy().to_string()) || (depth == 0 && skip_names.contains(&nm)) {
                continue;
            }
            seen += 1;
            if seen > MAX_FILES || t0.elapsed() > TIME {
                out.truncated = true;
                return;
            }
            file_hits(out, m, &p);
            if out.truncated {
                return;
            }
        }
        sub.reverse();
        stack.extend(sub);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_search_text_and_nested() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a.txt"), "x\nInvoice 2024 here\ny\n").unwrap();
        std::fs::create_dir(d.path().join("sub")).unwrap();
        std::fs::write(d.path().join("sub/b.log"), "no\ninvoice 2024-117\n").unwrap();
        std::fs::write(d.path().join("bin.dat"), b"invoice 2024\0\0").unwrap();
        std::fs::create_dir(d.path().join(".git")).unwrap();
        std::fs::write(d.path().join(".git/c.txt"), "invoice 2024").unwrap();
        let m = Matcher::parse(&json!({"q": "invoice 2024", "phrase": true})).unwrap();
        let mut out = Out { hits: vec![], files: HashSet::new(), truncated: false };
        folder_hits(&mut out, &m, d.path(), &HashSet::new(), &HashSet::new());
        let names: Vec<&str> = out.hits.iter().map(|h| h["name"].as_str().unwrap()).collect();
        assert_eq!(names, vec!["a.txt", "b.log"]);
        assert_eq!(out.hits[0]["line"], 1);
        assert_eq!(out.hits[0]["spans"][0], json!([0, 12]));
    }
}
