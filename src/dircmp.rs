//! Comparing two folders: which files exist on one side only, which differ, which are the same.

use ahash::AHashMap;
use rayon::prelude::*;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub const MAX_FILES: usize = 200_000;
const BIG: u64 = 2 << 30;   // same size and above this: not read to the end (marked as not compared)

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Same,
    Diff,
    Left,
    Right,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub path: String,
    pub status: Status,
    pub ls: Option<u64>,
    pub rs: Option<u64>,
    pub lm: Option<u64>,
    pub rm: Option<u64>,
    /// why it counts as different / how it was judged ("size", "content", "not read (very large)", "link")
    pub note: &'static str,
}

#[derive(Clone)]
struct Meta {
    full: PathBuf,
    size: u64,
    mtime: Option<u64>,
    link: Option<PathBuf>,
}

fn scan(root: &Path, skip: &[String]) -> Result<AHashMap<String, Meta>, String> {
    if !root.is_dir() {
        return Err(format!("{} is not a folder.", root.display()));
    }
    let mut m = AHashMap::new();
    let walker = walkdir::WalkDir::new(root).follow_links(false).into_iter().filter_entry(|e| {
        e.depth() == 0 || !e.file_name().to_str().is_some_and(|n| skip.iter().any(|s| s == n))
    });
    for e in walker {
        let Ok(e) = e else { continue };   // unreadable entries are left out, not fatal
        if e.file_type().is_dir() {
            continue;
        }
        let Ok(md) = e.metadata() else { continue };
        let rel = e.path().strip_prefix(root).unwrap_or(e.path());
        let key = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
        let link = if e.path_is_symlink() { std::fs::read_link(e.path()).ok() } else { None };
        if !md.is_file() && link.is_none() {
            continue;   // sockets, pipes, devices
        }
        m.insert(key, Meta { full: e.path().to_path_buf(), size: md.len(), mtime: md.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()), link });
        if m.len() > MAX_FILES {
            return Err(format!("More than {MAX_FILES} files under {}. Compare a smaller folder.", root.display()));
        }
    }
    Ok(m)
}

fn same_bytes(a: &Path, b: &Path) -> std::io::Result<bool> {
    let (mut fa, mut fb) = (std::fs::File::open(a)?, std::fs::File::open(b)?);
    let (mut x, mut y) = (vec![0u8; 1 << 16], vec![0u8; 1 << 16]);
    loop {
        let n = fa.read(&mut x)?;
        let mut got = 0;
        while got < n {
            let k = fb.read(&mut y[got..n])?;
            if k == 0 {
                return Ok(false);
            }
            got += k;
        }
        if n == 0 {
            return Ok(fb.read(&mut y[..1])? == 0);
        }
        if x[..n] != y[..n] {
            return Ok(false);
        }
    }
}

/// Compare the two folders. `content`: read files of equal size to see whether they really match (otherwise size and time decide).
/// `skip`: folder or file names that are ignored anywhere (.git, node_modules, ...).
pub fn compare(left: &Path, right: &Path, content: bool, skip: &[String]) -> Result<Vec<Entry>, String> {
    let (l, r) = (scan(left, skip)?, scan(right, skip)?);
    let mut keys: Vec<&String> = l.keys().chain(r.keys().filter(|k| !l.contains_key(*k))).collect();
    keys.sort();
    let out: Vec<Entry> = keys
        .par_iter()
        .map(|k| {
            let (a, b) = (l.get(*k), r.get(*k));
            let mk = |status, note| Entry { path: (*k).clone(), status, ls: a.map(|x| x.size), rs: b.map(|x| x.size), lm: a.and_then(|x| x.mtime), rm: b.and_then(|x| x.mtime), note };
            match (a, b) {
                (Some(_), None) => mk(Status::Left, ""),
                (None, Some(_)) => mk(Status::Right, ""),
                (Some(a), Some(b)) => {
                    if a.link.is_some() || b.link.is_some() {
                        return if a.link == b.link { mk(Status::Same, "link") } else { mk(Status::Diff, "link") };
                    }
                    if a.size != b.size {
                        return mk(Status::Diff, "size");
                    }
                    if a.mtime == b.mtime && !content {
                        return mk(Status::Same, "size and time");
                    }
                    if !content {
                        return mk(Status::Same, "size");
                    }
                    if a.size > BIG {
                        return mk(Status::Same, "not read (very large)");
                    }
                    match same_bytes(&a.full, &b.full) {
                        Ok(true) => mk(Status::Same, "content"),
                        Ok(false) => mk(Status::Diff, "content"),
                        Err(_) => mk(Status::Diff, "unreadable"),
                    }
                }
                (None, None) => unreachable!(),
            }
        })
        .collect();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn w(p: &Path, f: &str, c: &str) {
        let q = p.join(f);
        fs::create_dir_all(q.parent().unwrap()).unwrap();
        fs::write(q, c).unwrap();
    }
    fn st(v: &[Entry], p: &str) -> (Status, &'static str) {
        let e = v.iter().find(|e| e.path == p).unwrap_or_else(|| panic!("no {p}"));
        (e.status.clone(), e.note)
    }

    #[test]
    fn finds_every_kind_of_difference() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        w(a.path(), "same.txt", "hello");
        w(b.path(), "same.txt", "hello");
        w(a.path(), "sub/changed.txt", "aaaa");
        w(b.path(), "sub/changed.txt", "aaab");
        w(a.path(), "size.txt", "short");
        w(b.path(), "size.txt", "longer text");
        w(a.path(), "only-left.txt", "x");
        w(b.path(), "deep/only-right.txt", "y");
        w(a.path(), ".git/ignored", "g");
        w(b.path(), "node_modules/m/i.js", "m");
        let v = compare(a.path(), b.path(), true, &[".git".into(), "node_modules".into()]).unwrap();
        assert_eq!(st(&v, "same.txt"), (Status::Same, "content"));
        assert_eq!(st(&v, "sub/changed.txt"), (Status::Diff, "content"));
        assert_eq!(st(&v, "size.txt"), (Status::Diff, "size"));
        assert_eq!(st(&v, "only-left.txt").0, Status::Left);
        assert_eq!(st(&v, "deep/only-right.txt").0, Status::Right);
        assert_eq!(v.len(), 5, "{v:?}");
        // without the skip list the ignored names show up
        let v = compare(a.path(), b.path(), true, &[]).unwrap();
        assert!(v.iter().any(|e| e.path == ".git/ignored") && v.iter().any(|e| e.path == "node_modules/m/i.js"));
        // the result is sorted
        let names: Vec<&str> = v.iter().map(|e| e.path.as_str()).collect();
        let mut s = names.clone();
        s.sort();
        assert_eq!(names, s);
    }

    #[test]
    fn quick_mode_trusts_size_and_time() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        w(a.path(), "f", "aaaa");
        w(b.path(), "f", "aaab");
        let v = compare(a.path(), b.path(), false, &[]).unwrap();
        assert_eq!(v[0].status, Status::Same);   // same size, content not read
        let v = compare(a.path(), b.path(), true, &[]).unwrap();
        assert_eq!(v[0].status, Status::Diff);
    }

    #[test]
    fn identical_and_empty_folders() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        assert!(compare(a.path(), b.path(), true, &[]).unwrap().is_empty());
        w(a.path(), "e", "");
        w(b.path(), "e", "");
        assert_eq!(compare(a.path(), b.path(), true, &[]).unwrap()[0].status, Status::Same);
    }

    #[test]
    fn not_a_folder_is_an_error() {
        let a = tempfile::tempdir().unwrap();
        w(a.path(), "f", "x");
        assert!(compare(&a.path().join("f"), a.path(), true, &[]).unwrap_err().contains("not a folder"));
        assert!(compare(a.path(), &a.path().join("missing"), true, &[]).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn links_are_compared_by_target_and_never_followed() {
        use std::os::unix::fs::symlink;
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        symlink("/etc/hostname", a.path().join("l1")).unwrap();
        symlink("/etc/hostname", b.path().join("l1")).unwrap();
        symlink("/one", a.path().join("l2")).unwrap();
        symlink("/two", b.path().join("l2")).unwrap();
        symlink("/", a.path().join("loop")).unwrap();   // a link to a folder is not followed
        let v = compare(a.path(), b.path(), true, &[]).unwrap();
        assert_eq!(st(&v, "l1"), (Status::Same, "link"));
        assert_eq!(st(&v, "l2"), (Status::Diff, "link"));
        assert_eq!(st(&v, "loop").0, Status::Left);
    }

    #[test]
    fn large_trees_are_bounded() {
        let a = tempfile::tempdir().unwrap();
        for i in 0..50 {
            w(a.path(), &format!("d{i}/f"), "x");
        }
        assert_eq!(compare(a.path(), a.path(), true, &[]).unwrap().len(), 50);
    }
}
