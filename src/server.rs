//! `kempt gui`: a local web UI. A tiny HTTP server on 127.0.0.1 (random token, Host check)
//! exposes a JSON API over memory-mapped documents; the page only ever asks for the rows it shows.

use crate::diff::{self, Kind, Lines, Op, Opts, Stats};
use crate::docs::{Copy, Doc, DocInfo};
use crate::render::{Row, RowKind, View};
use crate::search::{self, Job, Matcher, StepResult, utf16_offset};
use anyhow::Result;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tiny_http::{Header, Method, Response, Server};

const INDEX_HTML: &str = include_str!("../ui/index.html");
const FAVICON_SVG: &str = include_str!("../packaging/kempt.svg");
pub const FAVICON_PNG: &[u8] = include_bytes!("../packaging/kempt.png");
const LOGO_LIGHT: &[u8] = include_bytes!("../docs/logo-light.png");
const MAX_LINE_BYTES: usize = 8000;

// ───────────────────────────── errors / helpers ─────────────────────────────

pub struct ApiError {
    status: u16,
    msg: String,
}
type ApiResult = std::result::Result<Value, ApiError>;

impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        ApiError { status: 400, msg: format!("{e:#}") }
    }
}
fn bad<T>(msg: impl Into<String>) -> std::result::Result<T, ApiError> {
    Err(ApiError { status: 400, msg: msg.into() })
}

fn gu(p: &Value, k: &str) -> std::result::Result<u64, ApiError> {
    p.get(k).and_then(|v| v.as_u64()).ok_or(ApiError { status: 400, msg: format!("missing or invalid '{k}'") })
}
fn gs<'a>(p: &'a Value, k: &str) -> Option<&'a str> {
    p.get(k).and_then(|v| v.as_str())
}
fn gb(p: &Value, k: &str) -> Option<bool> {
    p.get(k).and_then(|v| v.as_bool())
}

/// a big JSON/XML document squeezed into a handful of lines
fn looks_minified(i: &DocInfo) -> bool {
    matches!(i.kind, "json" | "xml") && i.size > 2000 && i.lines <= 5
}

/// indent for Format / Fix: a number of spaces (1–8) or "tab"
fn indent_of(p: &Value) -> usize {
    match p.get("indent") {
        Some(Value::String(s)) if s == "tab" => crate::jsonfmt::INDENT_TAB,
        Some(v) => v.as_u64().map(|n| n.clamp(1, 8) as usize).unwrap_or(2),
        None => 2,
    }
}

fn info_json(i: &DocInfo) -> Value {
    json!({"id": i.id, "name": i.name, "path": i.path, "lines": i.lines, "size": i.size, "dirty": i.dirty,
           "can_undo": i.can_undo, "can_redo": i.can_redo, "version": i.version, "kind": i.kind, "dropped": i.path.as_deref().is_some_and(is_dropped)})
}

/// where files dragged into the window are copied (the browser does not tell us where the original is)
fn drops_dir() -> PathBuf {
    crate::plat::config_dir().join("drops")
}

fn is_dropped(path: &str) -> bool {
    !path.is_empty() && std::path::Path::new(path).starts_with(drops_dir())
}

/// remove copies of dragged-in files left from an earlier run (older than a day)
fn clean_drops() {
    let Ok(rd) = std::fs::read_dir(drops_dir()) else { return };
    for e in rd.flatten() {
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > 86_400);
        if old {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// a safe file name for a dragged-in file: no folders, no odd characters, never empty
fn safe_name(n: &str) -> String {
    let base = n.rsplit(['/', '\\']).next().unwrap_or("");
    let mut o: String = base.chars().map(|c| if c.is_control() || "<>:\"|?*".contains(c) { '_' } else { c }).collect();
    o = o.trim().trim_matches('.').to_string();
    if o.chars().count() > 120 {
        let ext = o.rsplit_once('.').map(|(_, e)| e.chars().take(12).collect::<String>()).unwrap_or_default();
        o = o.chars().take(100).collect::<String>() + if ext.is_empty() { String::new() } else { format!(".{ext}") }.as_str();
    }
    if o.is_empty() { "dropped.txt".into() } else { o }
}

/// lossy text of a line, clipped to a sane length. Returns (text, original byte length if clipped)
fn clip(b: &[u8]) -> (String, Option<usize>) {
    if b.len() > MAX_LINE_BYTES {
        // cut on a character boundary so an emoji (4 bytes) is never split into a replacement character
        let mut n = MAX_LINE_BYTES;
        while n > 0 && (b[n] & 0xC0) == 0x80 {
            n -= 1;
        }
        (String::from_utf8_lossy(&b[..n]).into_owned(), Some(b.len()))
    } else {
        (String::from_utf8_lossy(b).into_owned(), None)
    }
}

fn ranges_json(m: Option<&Matcher>, text: &str) -> Value {
    let Some(m) = m else { return Value::Null };
    let rs = m.ranges(text.as_bytes());
    if rs.is_empty() {
        return Value::Null;
    }
    let ascii = text.is_ascii();
    Value::Array(
        rs.iter()
            .map(|r| {
                let (s, e) = if ascii { (r.start, r.end) } else { (utf16_offset(text, r.start), utf16_offset(text, r.end)) };
                json!([s, e, r.term])
            })
            .collect(),
    )
}

fn matcher_from(p: &Value) -> std::result::Result<Option<Matcher>, ApiError> {
    match p.get("spec") {
        None | Some(Value::Null) => Ok(None),
        Some(s) => {
            let m = Matcher::parse(s)?;
            Ok(if m.is_empty() { None } else { Some(m) })
        }
    }
}

// ───────────────────────────── diff session ─────────────────────────────

struct DiffSession {
    left: Arc<Doc>,
    right: Arc<Doc>,
    lver: u64,
    rver: u64,
    ops: Vec<Op>,
    view: View,
    changes: Vec<usize>,
    stats: Stats,
    identical: bool,
    eol_only: bool,
    timed_out: bool,
    ctx: Option<usize>,
    ws: bool,
    case: bool,
    mask: bool,
    undo: Vec<Arc<Doc>>,
    redo: Vec<Arc<Doc>>,
}

impl DiffSession {
    fn new(left: Arc<Doc>, right: Arc<Doc>) -> DiffSession {
        let mut s = DiffSession {
            left,
            right,
            lver: 0,
            rver: 0,
            ops: vec![],
            view: View::build(&[], None),
            changes: vec![],
            stats: Stats::default(),
            identical: true,
            eol_only: false,
            timed_out: false,
            ctx: None,
            ws: false,
            case: false,
            mask: false,
            undo: vec![],
            redo: vec![],
        };
        s.recompute();
        s
    }

    fn recompute(&mut self) {
        let lc = self.left.current();
        let rc = self.right.current();
        self.lver = self.left.version();
        self.rver = self.right.version();
        let a = Lines::with_starts(lc.bytes(), &lc.starts);
        let b = Lines::with_starts(rc.bytes(), &rc.starts);
        let o = Opts { ignore_case: self.case, ignore_ws: self.ws, mask: self.mask, timeout: Some(Duration::from_secs(60)) };
        let res = diff::diff_lines(&a, &b, &o);
        self.stats = diff::stats(&res.ops);
        self.identical = diff::is_identical(&res.ops);
        self.eol_only = self.identical && !o.normalising() && lc.bytes() != rc.bytes();
        self.timed_out = res.timed_out;
        self.ops = res.ops;
        self.view = View::build(&self.ops, self.ctx);
        self.changes = self.view.change_starts();
    }

    fn sync(&mut self) {
        if self.left.version() != self.lver || self.right.version() != self.rver {
            self.recompute();
        }
    }

    fn state(&self) -> Value {
        json!({
            "total": self.view.total(),
            "stats": {"added": self.stats.added, "removed": self.stats.removed, "changed": self.stats.changed, "hunks": self.stats.hunks},
            "changes": self.changes.len(),
            "identical": self.identical, "eol_only": self.eol_only, "timed_out": self.timed_out,
            "hide_unchanged": self.ctx.is_some(), "ws": self.ws, "case": self.case, "mask": self.mask,
            "left": info_json(&self.left.info()), "right": info_json(&self.right.info()),
            "can_undo": !self.undo.is_empty(), "can_redo": !self.redo.is_empty(),
        })
    }

    fn row_json(&self, r: usize, lc: &Copy, rc: &Copy, m: Option<&Matcher>, side: u8, m2: Option<&Matcher>) -> Value {
        let row = self.view.row(r);
        if row.kind == RowKind::Fold {
            return json!({"i": r, "k": "fold", "f": row.fold});
        }
        let op = &self.ops[row.op];
        let k = match row.kind {
            RowKind::Equal => "eq",
            RowKind::Del => "del",
            RowKind::Ins => "ins",
            _ => "chg",
        };
        let (lt, lx) = row.left.map(|i| clip(lc.line(i))).unzip();
        let (rt, rx) = row.right.map(|i| clip(rc.line(i))).unzip();
        let mut v = json!({"i": r, "k": k, "l": row.left.map(|x| x + 1), "r": row.right.map(|x| x + 1),
                           "lt": lt, "rt": rt, "o": row.off, "op": row.op,
                           "h": if op.kind == Kind::Equal { 0 } else { op.old_len.max(op.new_len) }});
        if let Some(Some(n)) = lx {
            v["lx"] = json!(n);
        }
        if let Some(Some(n)) = rx {
            v["rx"] = json!(n);
        }
        if row.kind == RowKind::Chg {
            let (a, b) = diff::inline_diff(lt.as_deref().unwrap().as_bytes(), rt.as_deref().unwrap().as_bytes());
            v["ls"] = json!(a);
            v["rs"] = json!(b);
        }
        // `m` (with its side) is the first search; `m2` is a second one for the right file only (each side has its own find bar)
        if let Some(m) = m {
            if let (Some(t), true) = (&lt, side != 2) {
                v["lm"] = ranges_json(Some(m), t);
            }
            if m2.is_none() {
                if let (Some(t), true) = (&rt, side != 1) {
                    v["rm"] = ranges_json(Some(m), t);
                }
            }
        }
        if let (Some(m2), Some(t)) = (m2, &rt) {
            v["rm"] = ranges_json(Some(m2), t);
        }
        v
    }

    /// Apply one row's change: copy left→right (`to_right`) or right→left.
    fn apply_row(&mut self, r: usize, to_right: bool) -> std::result::Result<(), ApiError> {
        if r >= self.view.total() {
            return bad("row out of range");
        }
        let row: Row = self.view.row(r);
        if matches!(row.kind, RowKind::Equal | RowKind::Fold) {
            return bad("nothing to copy on an unchanged row");
        }
        let op = self.ops[row.op];
        let lc = self.left.current();
        let rc = self.right.current();
        let (target, src, src_idx, tgt_idx): (Arc<Doc>, &Copy, Option<usize>, Option<usize>);
        let (tc, sc): (&Copy, &Copy) = if to_right { (&rc, &lc) } else { (&lc, &rc) };
        if to_right {
            target = self.right.clone();
            src = &lc;
            src_idx = row.left;
            tgt_idx = row.right;
        } else {
            target = self.left.clone();
            src = &rc;
            src_idx = row.right;
            tgt_idx = row.left;
        }
        let _ = sc;
        match (src_idx, tgt_idx) {
            // changed line: overwrite the target line with the source line
            (Some(si), Some(ti)) => {
                let mut ins = src.line(si).to_vec();
                let e = tc.eol(ti);
                ins.extend_from_slice(if e.is_empty() { b"\n" } else { e });
                target.splice(ti, 1, &ins)?;
            }
            // line only on the source side: insert it into the target
            (Some(si), None) => {
                let (base, base_len) = if to_right { (op.new, op.new_len) } else { (op.old, op.old_len) };
                let pos = base + row.off.min(base_len);
                let mut ins = src.line(si).to_vec();
                ins.extend_from_slice(tc.default_eol());
                target.splice(pos, 0, &ins)?;
            }
            // line only on the target side: delete it (adopt the source's absence)
            (None, Some(ti)) => {
                target.splice(ti, 1, b"")?;
            }
            (None, None) => return bad("empty row"),
        }
        self.undo.push(target);
        self.redo.clear();
        self.recompute();
        Ok(())
    }

    /// Copy a whole hunk (diff op).
    fn apply_hunk(&mut self, opi: usize, to_right: bool) -> std::result::Result<(), ApiError> {
        let Some(&op) = self.ops.get(opi) else { return bad("hunk out of range") };
        if op.kind == Kind::Equal {
            return bad("nothing to copy: this block is unchanged");
        }
        let lc = self.left.current();
        let rc = self.right.current();
        let (target, src, src_start, src_len, tgt_start, tgt_len, tgt_eol) = if to_right {
            (self.right.clone(), &lc, op.old, op.old_len, op.new, op.new_len, rc.default_eol())
        } else {
            (self.left.clone(), &rc, op.new, op.new_len, op.old, op.old_len, lc.default_eol())
        };
        let mut ins = Vec::new();
        for k in 0..src_len {
            ins.extend_from_slice(src.line(src_start + k));
            ins.extend_from_slice(tgt_eol);
        }
        target.splice(tgt_start, tgt_len, &ins)?;
        self.undo.push(target);
        self.redo.clear();
        self.recompute();
        Ok(())
    }

    /// Make one side identical to the other.
    fn apply_all(&mut self, to_right: bool) -> std::result::Result<(), ApiError> {
        let (target, src) = if to_right { (self.right.clone(), self.left.current()) } else { (self.left.clone(), self.right.current()) };
        target.transform(|_, w| {
            w.write_all(src.bytes())?;
            Ok(Some(()))
        })?;
        self.undo.push(target);
        self.redo.clear();
        self.recompute();
        Ok(())
    }
}

// ───────────────────────────── app state ─────────────────────────────

pub struct App {
    token: String,
    port: u16,
    next: AtomicU64,
    docs: Mutex<HashMap<u64, Arc<Doc>>>,
    jobs: Mutex<HashMap<u64, Arc<Job>>>,
    doc_jobs: Mutex<HashMap<String, u64>>,
    diffs: Mutex<HashMap<u64, Arc<Mutex<DiffSession>>>>,
    startup: Mutex<Vec<Value>>,
    tables: Mutex<HashMap<u64, Arc<Mutex<crate::table::Table>>>>,
    store: crate::state::Store,
    notes: crate::state::Store,
    calendar: crate::state::Store,
    clip: Arc<crate::state::Store>,
    wake: (Mutex<bool>, std::sync::Condvar),
    own_window: bool,
    /// files a second `kempt gui <file>` handed to the window that is already open (the page long-polls `inbox`)
    inbox: (Mutex<Vec<Value>>, std::sync::Condvar),
    pollers: AtomicUsize,
    seen: Mutex<HashMap<String, u64>>,   // window id -> when it first called (ms since epoch); windows older than `retire_at` are told to step aside
    retire_at: AtomicU64,
    /// windows that are listening: id -> until when they count as open (a window that closes says goodbye)
    pages: Mutex<HashMap<String, (Instant, bool, Instant)>>,   // window id -> (counts as open until, is in front, last seen in front)
    /// screenshots waiting for the window to pick them up (id, PNG); only the last few are kept
    shots: Mutex<Vec<(u64, Vec<u8>)>>,
    /// HTML previews: doc id -> (random key, what to serve). See `serve_html`.
    sites: Mutex<HashMap<u64, (String, HtmlSite)>>,
    /// tabs of matching lines (grep): their doc id -> (the doc they came from, the original number of each line; u32::MAX for "--")
    views: Mutex<HashMap<u64, (u64, Vec<u32>)>>,
}

pub fn expand_path(p: &str) -> PathBuf { expand(p) }
fn expand(p: &str) -> PathBuf {
    if p == "~" || p.starts_with("~/") || p.starts_with("~\\") {
        return crate::plat::home_dir().join(p.trim_start_matches('~').trim_start_matches(['/', '\\']));
    }
    PathBuf::from(p)
}

impl App {
    fn id(&self) -> u64 {
        self.next.fetch_add(1, Ordering::Relaxed)
    }

    fn keep_shot(&self, png: Vec<u8>) -> u64 {
        let id = self.id();
        let mut g = self.shots.lock().unwrap();
        g.push((id, png));
        let n = g.len();
        if n > 4 {
            g.drain(..n - 4);
        }
        id
    }

    fn doc(&self, p: &Value) -> std::result::Result<Arc<Doc>, ApiError> {
        let id = gu(p, "id")?;
        let d = self.docs.lock().unwrap().get(&id).cloned().ok_or(ApiError { status: 404, msg: "document is not open (closed or server restarted)".into() })?;
        // a file that was cut shorter or replaced while open must not be read from its old mapping (that would crash the program)
        if d.current().src.shrunk() {
            return Err(ApiError { status: 409, msg: "This file was changed or replaced on disk and is now shorter. Close this tab and open the file again.".into() });
        }
        Ok(d)
    }

    /// the table view of a document (rebuilt if the document changed since it was made)
    fn table(&self, p: &Value) -> std::result::Result<(Arc<Doc>, Arc<Mutex<crate::table::Table>>), ApiError> {
        let d = self.doc(p)?;
        let t = self.tables.lock().unwrap().get(&d.id).cloned().ok_or(ApiError { status: 404, msg: "table view is not open".into() })?;
        {
            let mut g = t.lock().unwrap();
            if g.version != d.version() {
                let c = d.current();
                *g = crate::table::Table::new(&c, d.version(), g.delim, g.header);
            }
        }
        Ok((d, t))
    }

    fn sess(&self, p: &Value) -> std::result::Result<Arc<Mutex<DiffSession>>, ApiError> {
        let id = gu(p, "sid")?;
        self.diffs.lock().unwrap().get(&id).cloned().ok_or(ApiError { status: 404, msg: "comparison is not open".into() })
    }

    fn open_path(&self, path: &str) -> std::result::Result<Arc<Doc>, ApiError> {
        self.open_path_as(path, "auto")
    }

    fn open_path_as(&self, path: &str, mode: &str) -> std::result::Result<Arc<Doc>, ApiError> {
        let pb = expand(path.trim());
        // pipes, devices and sockets are not files: reading one could wait forever or never end
        if std::fs::metadata(&pb).is_ok_and(|m| !m.is_file() && !m.is_dir()) {
            return Err(ApiError { status: 400, msg: format!("{} is not a regular file (it is a pipe, device or socket).", pb.display()) });
        }
        let doc = Arc::new(Doc::open_as(self.id(), &pb, mode)?);
        self.docs.lock().unwrap().insert(doc.id, doc.clone());
        Ok(doc)
    }

    /// a spreadsheet workbook: every worksheet becomes its own table document (read-only source, Save As writes CSV)
    fn open_book(&self, path: &str) -> ApiResult {
        let pb = expand(path.trim());
        let file = pb.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.book_docs(crate::xlsx::Book::open(&pb)?, file)
    }

    fn book_docs(&self, mut book: crate::xlsx::Book, file: String) -> ApiResult {
        let total = book.names.len();
        let mut infos = Vec::new();
        for i in 0..total.min(50) {
            let sheet = book.sheet(i)?;
            if sheet.csv.is_empty() && !(i + 1 == total && infos.is_empty()) {
                continue;
            }
            let f = crate::xlsx::sheet_to_file(&sheet)?;
            let doc = Arc::new(Doc::from_generated(self.id(), &format!("{} ({})", sheet.name, file), &f, "table")?);
            self.docs.lock().unwrap().insert(doc.id, doc.clone());
            infos.push(info_json(&doc.info()));
        }
        let first = infos.remove(0);
        Ok(json!({"info": first, "also": infos, "minified": false, "book": {"file": file, "sheets": total, "shown": infos.len() + 1}}))
    }

    /// a Word / OpenDocument / PowerPoint file: its text, read-only
    fn open_office(&self, path: &str) -> ApiResult {
        let pb = expand(path.trim());
        let file = pb.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.office_doc(crate::office::extract(&pb)?, file)
    }

    /// a document or workbook that is sealed in the vault: unsealed in memory, read, and shown like any other. The unsealed file has no name on the disk
    /// (it is a temporary file that is already deleted), and it never goes through the page.
    fn open_sealed(&self, id: &str) -> ApiResult {
        let bad = |msg: String| ApiError { status: 400, msg };
        let (name, bytes) = crate::vault::read_file(id, &crate::vault::Cfg::of(&self.store.get())).map_err(bad)?;
        let lower = name.to_ascii_lowercase();
        if !crate::office::is_book(&lower) && !crate::office::is_office(&lower) {
            return Err(bad("Kempt cannot show this kind of file. Use Save to… instead.".into()));
        }
        use std::io::Write as _;
        let mut f = tempfile::tempfile().map_err(|e| ApiError { status: 500, msg: e.to_string() })?;
        f.write_all(&bytes).and_then(|_| f.flush()).map_err(|e| ApiError { status: 500, msg: e.to_string() })?;
        drop(bytes);
        let z = crate::xlsx::Zip::from_file(f).map_err(|_| bad("This file is damaged or is not really a document of its kind. Use Save to… to get it as it is.".into()))?;
        if z.xml_size() > (256 << 20) {
            return Err(bad("This file is too large to show here once it is unpacked. Use Save to… instead.".into()));
        }
        if crate::office::is_book(&lower) {
            self.book_docs(crate::xlsx::Book::from_zip(z)?, name)
        } else {
            self.office_doc(crate::office::extract_zip(z, &name)?, name)
        }
    }

    fn office_doc(&self, (text, what): (String, &'static str), file: String) -> ApiResult {
        let mut f = tempfile::tempfile().map_err(|e| ApiError { status: 500, msg: e.to_string() })?;
        use std::io::Write as _;
        f.write_all(text.as_bytes()).map_err(|e| ApiError { status: 500, msg: e.to_string() })?;
        f.flush().ok();
        let doc = Arc::new(Doc::from_generated(self.id(), &format!("{file} (text)"), &f, "text")?);
        self.docs.lock().unwrap().insert(doc.id, doc.clone());
        Ok(json!({"info": info_json(&doc.info()), "minified": false, "office": {"file": file, "what": what}}))
    }

    /// {id} → existing doc, {path} → open it, {disk: id} → the on-disk version of an open doc
    fn resolve_side(&self, v: &Value) -> std::result::Result<Arc<Doc>, ApiError> {
        if let Some(id) = v.get("id").and_then(|x| x.as_u64()) {
            return self.docs.lock().unwrap().get(&id).cloned().ok_or(ApiError { status: 404, msg: "document is not open".into() });
        }
        if let Some(path) = v.get("path").and_then(|x| x.as_str()) {
            return self.open_path(path);
        }
        if let Some(id) = v.get("disk").and_then(|x| x.as_u64()) {
            let d = self.docs.lock().unwrap().get(&id).cloned().ok_or(ApiError { status: 404, msg: "document is not open".into() })?;
            let Some(p) = d.path() else { return bad("this document has no file on disk yet") };
            return self.open_path(&p.display().to_string());
        }
        bad("a comparison side needs 'id', 'path' or 'disk'")
    }

    fn new_diff(&self, l: Arc<Doc>, r: Arc<Doc>) -> (u64, Value) {
        let sess = DiffSession::new(l, r);
        let st = sess.state();
        let sid = self.id();
        self.diffs.lock().unwrap().insert(sid, Arc::new(Mutex::new(sess)));
        (sid, st)
    }

    fn start_job(&self, key: String, copy: Arc<Copy>, m: Matcher) -> u64 {
        let job = Arc::new(Job::new(copy.count() as u64));
        let id = self.id();
        {
            let mut dj = self.doc_jobs.lock().unwrap();
            let mut jobs = self.jobs.lock().unwrap();
            if let Some(old) = dj.insert(key, id) {
                if let Some(j) = jobs.remove(&old) {
                    j.cancel.store(true, Ordering::Relaxed);
                }
            }
            jobs.insert(id, job.clone());
        }
        std::thread::spawn(move || search::run_scan(&job, copy.bytes(), &m));
        id
    }

    fn job(&self, p: &Value) -> std::result::Result<Arc<Job>, ApiError> {
        let id = gu(p, "job")?;
        self.jobs.lock().unwrap().get(&id).cloned().ok_or(ApiError { status: 404, msg: "search was superseded".into() })
    }
}

// ───────────────────────────── API ─────────────────────────────

/// Pretty-print pasted JSON or XML (JSON that is not strictly valid is repaired first). Anything else comes back unchanged.
/// Returns the text, its kind ("json", "xml" or "text") and the repairs made.
/// "Open in its own window" is on unless it was switched off (from update22 it is the default). Without Chrome, Edge, Brave or
/// Chromium Kempt still opens in a normal browser tab.
pub fn own_window_pref() -> bool {
    let st = crate::state::Store::new().get();
    crate::service::own_window_default(&st)
}

fn beautify_text(text: &[u8], indent: usize) -> std::result::Result<(Vec<u8>, &'static str, Value), ApiError> {
    let (mut out, kind, rep) = beautify_raw(text, indent)?;
    if kind != "text" {
        // keep the original's ending: one newline if it had one, none if it had none (no extra empty last line)
        while matches!(out.last(), Some(b'\n' | b'\r')) {
            out.pop();
        }
        if crate::jsonfmt::ends_with_newline(text) {
            out.extend_from_slice(if text.ends_with(b"\r\n") { b"\r\n" } else { b"\n" });
        }
    }
    Ok((out, kind, rep))
}

fn beautify_raw(text: &[u8], indent: usize) -> std::result::Result<(Vec<u8>, &'static str, Value), ApiError> {
    use std::io::BufReader;
    let head = text.iter().copied().find(|b| !b.is_ascii_whitespace());
    let mut out: Vec<u8> = Vec::new();
    match head {
        Some(b'{') | Some(b'[') => {
            if crate::jsonfmt::format(text, &mut out, Some(indent)).is_ok() {
                return Ok((out, "json", json!({})));
            }
            out.clear();
            let rep = crate::jsonfix::fix_deep(text, &mut out, Some(indent)).map_err(|e| ApiError { status: 400, msg: format!("not valid JSON: {e}") })?;
            Ok((out, "json", report_json(&rep)))
        }
        Some(b'<') => {
            if crate::xmlfmt::format(BufReader::new(text), &mut out, Some(indent)).is_ok() {
                return Ok((out, "xml", json!({})));
            }
            out.clear();
            let rep = crate::xmlfmt::format_opts(BufReader::new(text), &mut out, Some(indent), true).map_err(|e| ApiError { status: 400, msg: format!("not valid XML: {e}") })?;
            Ok((out, "xml", report_json(&rep)))
        }
        _ => Ok((text.to_vec(), "text", json!({}))),
    }
}

/// the first 200 brackets or tags that were guessed, and how many there are in all
fn notes_json(n: &[crate::mend::Note]) -> Value {
    use crate::mend::Act;
    let list: Vec<Value> = n.iter().take(200).map(|x| json!({"act": match x.act { Act::Added => "added", Act::Removed => "removed", Act::Changed => "changed" }, "what": x.what, "was": x.was, "line": x.line})).collect();
    json!({"list": list, "count": n.len()})
}

fn report_json(r: &crate::jsonfix::Report) -> Value {
    Value::Object(r.iter().map(|(k, v)| (k.to_string(), json!(v))).collect())
}

fn table_meta(t: &crate::table::Table) -> Value {
    json!({"delim": (t.delim as char).to_string(), "header": t.header, "ncols": t.ncols, "names": t.names, "nrows": t.nrows, "shown": t.shown(),
           "sort": t.sort.first().map(|&(c, d, m)| json!({"col": c, "desc": d, "mode": m.name()})),
           "sorts": t.sort.iter().map(|&(c, d, m)| json!({"col": c, "desc": d, "mode": m.name()})).collect::<Vec<_>>(),
           "any": t.any, "filters": t.filters.iter().map(|f| json!({"col": f.col, "op": f.op.name(), "v": f.v, "v2": f.v2, "ci": f.ci, "list": f.list})).collect::<Vec<_>>(),
           "dup": t.dup.as_ref().map(|d| json!({"cols": d.spec.cols, "col": d.spec.cols.first(), "ci": d.spec.ci, "rows": d.rows.len(), "groups": d.groups}))})
}

fn api(app: &Arc<App>, name: &str, p: &Value) -> ApiResult {
    crate::jsonfmt::set_expand(gb(p, "expand").unwrap_or(false));
    match name {
        "startup" => {
            // tabs for files that were deleted or renamed since Kempt started are dropped, not shown again
            let mut st = app.startup.lock().unwrap();
            let gone = |t: &Value| t["info"]["path"].as_str().is_some_and(|f| !f.is_empty() && !std::path::Path::new(f).exists());
            let ids: Vec<u64> = st.iter().filter(|t| gone(t)).filter_map(|t| t["info"]["id"].as_u64()).collect();
            if !ids.is_empty() {
                st.retain(|t| !gone(t));
                let mut g = app.docs.lock().unwrap();
                for id in ids { g.remove(&id); }
            }
            Ok(json!({"tabs": *st}))
        }
        // a page that was discarded or reloaded (the browser frees background tabs, a laptop wakes from sleep) asks for the documents the server still
        // holds, so open files, unsaved edits and undo history are not lost. Nothing is returned while another window is open (it owns them).
        "workspace" => {
            let now = Instant::now();
            let me = p.get("cid").and_then(|v| v.as_str()).unwrap_or("");
            if app.pages.lock().unwrap().iter().any(|(k, v)| k != me && v.0 > now) {
                return Ok(json!({"tabs": [], "busy": !app.docs.lock().unwrap().is_empty()}));
            }
            // documents that belong to a comparison are not tabs of their own, and the startup tabs are already in the page
            let mut skip: std::collections::HashSet<u64> = app.diffs.lock().unwrap().values().flat_map(|d| { let d = d.lock().unwrap(); [d.left.id, d.right.id] }).collect();
            for t in app.startup.lock().unwrap().iter() {
                if let Some(id) = t["info"]["id"].as_u64() { skip.insert(id); }
            }
            // a file that was deleted or renamed since it was opened is not brought back as a tab (and is let go)
            {
                let gone: Vec<u64> = app.docs.lock().unwrap().values().filter(|d| !skip.contains(&d.id) && d.path().is_some_and(|f| !f.exists())).map(|d| d.id).collect();
                if !gone.is_empty() {
                    let mut g = app.docs.lock().unwrap();
                    for id in gone { g.remove(&id); }
                }
            }
            let mut ds: Vec<Arc<Doc>> = app.docs.lock().unwrap().values().filter(|d| !skip.contains(&d.id)).cloned().collect();
            ds.sort_by_key(|d| d.id);
            let tabs: Vec<Value> = ds.iter().map(|d| { let i = d.info(); json!({"kind": "doc", "info": info_json(&i), "minified": looks_minified(&i)}) }).collect();
            Ok(json!({"tabs": tabs}))
        }
        // screenshots: Kempt grabs the screen itself (X11 / macOS) and the person picks an area or a window; see shot.rs
        "shot/grab" => match crate::shot::take(match p["screen"].as_str().map(crate::shot::Pick::parse) { Some(Ok(p)) => p, _ => crate::shot::Pick::Choose }) {
            crate::shot::Outcome::Taken(sh) => {
                let png = crate::shot::b64(&sh.png);
                crate::clip::add_picture(&app.clip, &sh.png);   // screenshots are remembered in the clipboard history too
                app.keep_shot(sh.png);
                Ok(json!({"png": png, "w": sh.width, "h": sh.height}))
            }
            crate::shot::Outcome::Cancelled => Ok(json!({"cancelled": true})),
            crate::shot::Outcome::Unsupported(why) => Ok(json!({"unsupported": why})),
        },
        // `kempt shot` (the tray, a key shortcut) took one in its own process and hands it to this window
        "shot/put" => {
            let png = crate::shot::unb64(gs(p, "png").unwrap_or("")).ok_or(ApiError { status: 400, msg: "not a picture".into() })?;
            if crate::shot::png_size(&png).is_none() {
                return Err(ApiError { status: 400, msg: "not a PNG picture".into() });
            }
            crate::clip::add_picture(&app.clip, &png);
            Ok(json!({"id": app.keep_shot(png)}))
        }
        "shot/get" => {
            let id = gu(p, "id")?;
            let g = app.shots.lock().unwrap();
            let png = g.iter().find(|s| s.0 == id).map(|s| crate::shot::b64(&s.1)).ok_or(ApiError { status: 404, msg: "that screenshot is gone (Kempt was restarted)".into() })?;
            Ok(json!({"png": png}))
        }
        // the open window asks for files handed over by a second `kempt gui <file>`; the request waits (up to 20 s) until some arrive
        "inbox" => {
            let cid: String = gs(p, "cid").unwrap_or("").chars().take(40).collect();
            if p["bye"] == true {
                app.pages.lock().unwrap().remove(&cid);
                return Ok(json!({"items": []}));
            }
            {   // a window that is older than the last "open a fresh tab" launch steps aside, even if the browser had it frozen until now
                let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
                let born = *app.seen.lock().unwrap().entry(cid.clone()).or_insert(now_ms);
                if born < app.retire_at.load(Ordering::Acquire) {
                    app.pages.lock().unwrap().remove(&cid);
                    app.seen.lock().unwrap().remove(&cid);
                    return Ok(json!({"items": [], "retired": true}));
                }
                let mut sg = app.seen.lock().unwrap();
                if sg.len() > 200 { sg.retain(|_, b| *b + 86_400_000 > now_ms); }
            }
            crate::service::note_alive();
            let wait = p["wait"].as_u64().unwrap_or(0).min(15);
            let vis = p["vis"].as_bool();
            {
                let mut g = app.pages.lock().unwrap();
                g.retain(|_, t| t.0 > Instant::now());
                let e = g.entry(cid.clone()).or_insert((Instant::now(), false, Instant::now() - Duration::from_secs(3600)));
                // a quick "touch" (the tab came to the front) must not cut short the lifetime set by the long poll that is still waiting
                e.0 = e.0.max(Instant::now() + Duration::from_secs(wait + 4));
                if let Some(v) = vis {
                    e.1 = v;
                    if v {
                        e.2 = Instant::now();
                        // the tab a launch opened has loaded and is in front: that launch is finished, so the next double-click (if you have
                        // switched to another tab by then) opens a fresh tab, which the browser brings to the front
                        let _ = std::fs::remove_file(crate::service::opening_lock());
                    }
                }
            }
            if p["touch"] == true {
                return Ok(json!({"items": []}));
            }
            let (m, cv) = &app.inbox;
            let mine = app.pollers.fetch_add(1, Ordering::AcqRel) < 5;   // a few windows at most; the rest are told to come back later
            let for_me = |q: &Vec<Value>| q.iter().any(|it| it["to"].as_str().is_none_or(|t| t == cid));
            let mut q = m.lock().unwrap();
            if mine && !for_me(&q) && wait > 0 {
                let (g, _) = cv.wait_timeout_while(q, Duration::from_secs(wait), |q| !q.iter().any(|it| it["to"].as_str().is_none_or(|t| t == cid))).unwrap();
                q = g;
            }
            let (mine_items, rest): (Vec<Value>, Vec<Value>) = std::mem::take(&mut *q).into_iter().partition(|it| it["to"].as_str().is_none_or(|t| t == cid));
            *q = rest;
            drop(q);
            app.pollers.fetch_sub(1, Ordering::AcqRel);
            if let Some(t) = app.pages.lock().unwrap().get_mut(&cid) {
                t.0 = Instant::now() + Duration::from_secs(4);
            }
            Ok(json!({"items": mine_items, "retry": if mine { 0 } else { 5 }}))
        }
        // a launch is about to open a fresh browser tab: the Kempt tabs nobody can see step aside so only one stays
        "gui/retire" => {
            app.retire_at.store(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0), Ordering::Release);
            let ids: Vec<String> = { let mut g = app.pages.lock().unwrap(); let k: Vec<String> = g.iter().filter(|(_, t)| t.0 > Instant::now()).map(|(k, _)| k.clone()).collect(); g.clear(); k };
            if !ids.is_empty() {
                let (m, cv) = &app.inbox;
                let mut q = m.lock().unwrap();
                for h in ids { q.push(json!({"retire": true, "to": h})); }
                cv.notify_all();
            }
            Ok(json!({"ok": true}))
        }
        "gui/open" => {
            // the window that was used last gets the file (several windows may be open)
            let target: Option<String> = {
                let g = app.pages.lock().unwrap();
                // only a window you can actually see gets the file; a Kempt tab hidden behind other tabs would open it where nobody looks,
                // so then the caller opens a fresh browser tab instead (which comes to the front)
                g.iter().filter(|(_, t)| t.0 > Instant::now() && (t.1 || p["any"] == true)).max_by_key(|(_, t)| (t.1, t.2, t.0)).map(|(k, _)| k.clone())
            };
            let files: Vec<PathBuf> = p["files"].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).map(|x| PathBuf::from(x)).collect()).unwrap_or_default();
            let view = gs(p, "view").map(str::to_string);
            let Some(target) = target else { return Ok(json!({"delivered": false})) };
            if files.is_empty() && view.is_none() {
                // nothing to add (the launcher only wants to know whether a visible Kempt window exists, to bring it forward)
                return Ok(json!({"delivered": true, "nothing": true}));
            }
            let tabs = build_tabs(app, &files, p["tabs"].as_bool().unwrap_or(false))?;
            let (m, cv) = &app.inbox;
            m.lock().unwrap().push(json!({"tabs": tabs, "view": view, "to": target}));
            cv.notify_all();
            Ok(json!({"delivered": true}))
        }

        "fs" => {
            let raw = gs(p, "path").unwrap_or("");
            let home = crate::plat::home_dir().display().to_string();
            let mut dir = if raw.is_empty() { PathBuf::from(&home) } else { expand(raw) };
            if dir.is_file() {
                dir = dir.parent().map(|d| d.to_path_buf()).unwrap_or(dir);
            }
            let dir = crate::plat::canonical(&dir).map_err(|e| ApiError { status: 400, msg: format!("cannot open {}: {e}", dir.display()) })?;
            let mut entries: Vec<(String, bool, u64, u64)> = Vec::new();
            for e in std::fs::read_dir(&dir).map_err(|e| ApiError { status: 400, msg: format!("cannot list {}: {e}", dir.display()) })?.flatten().take(20000) {
                let md = e.metadata().ok();
                let is_dir = e.path().is_dir();
                let mt = md.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
                entries.push((e.file_name().to_string_lossy().into_owned(), is_dir, md.map(|m| m.len()).unwrap_or(0), mt));
            }
            entries.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.to_lowercase().cmp(&b.0.to_lowercase())));
            Ok(json!({"path": dir.display().to_string(), "parent": dir.parent().map(|p| p.display().to_string()), "home": home,
                      "entries": entries.iter().map(|(n, d, s, t)| json!({"n": n, "d": d, "s": s, "t": t})).collect::<Vec<_>>()}))
        }

        "open" => {
            let path = gs(p, "path").ok_or(ApiError { status: 400, msg: "missing 'path'".into() })?;
            let lower = path.trim().to_ascii_lowercase();
            if [".xlsx", ".xlsm", ".xltx", ".xltm", ".xlsb"].iter().any(|e| lower.ends_with(e)) {
                return app.open_book(path);
            }
            if crate::office::is_office(&lower) {
                return app.open_office(path);
            }
            if crate::office::is_legacy(&lower) {
                return bad("this older or closed format (.doc, .ppt, .xls, .numbers, .pages, .key) cannot be read. Save it as .docx, .pptx, .xlsx or .csv in its own program first.");
            }
            let d = app.open_path_as(path, if gb(p, "as_text").unwrap_or(false) { "text" } else { gs(p, "as").unwrap_or("auto") })?;
            let i = d.info();
            Ok(json!({"info": info_json(&i), "minified": looks_minified(&i)}))
        }

        // which external formatters are installed (for Help → Formats)
        "tools/status" => Ok(json!({"version": env!("CARGO_PKG_VERSION"), "tools": crate::external::ALL.iter().map(|t| json!({"name": t.name, "found": crate::external::find_bin(t.bin).is_some(), "install": t.install, "langs": t.langs})).collect::<Vec<_>>()})),

        // create an empty file with the chosen name (the extension decides how it is coloured and formatted) and open it
        "file/new" => {
            let dir = expand(gs(p, "dir").unwrap_or("").trim());
            let name = gs(p, "name").unwrap_or("").trim().to_string();
            if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\', '\0']) || name.len() > 200 {
                return bad("type a file name such as notes.txt (no slashes)");
            }
            let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
            let starter: &str = match ext.as_str() {
                "json" => "{\n  \n}\n",
                "html" | "htm" => "<!doctype html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"utf-8\">\n  <title></title>\n</head>\n<body>\n  \n</body>\n</html>\n",
                "xml" => "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<root>\n  \n</root>\n",
                "sh" => "#!/usr/bin/env bash\nset -euo pipefail\n\n",
                "py" => "#!/usr/bin/env python3\n\n",
                _ => "",
            };
            // memory only: nothing is written until the first Save (which asks where)
            if gb(p, "memory").unwrap_or(false) {
                let given = gs(p, "text").unwrap_or("");
                if given.len() > (64 << 20) {
                    return bad("That selection is larger than 64 MB.");
                }
                let body: &[u8] = if given.is_empty() { starter.as_bytes() } else { given.as_bytes() };
                let doc = Arc::new(Doc::untitled(app.id(), &name, body)?);
                app.docs.lock().unwrap().insert(doc.id, doc.clone());
                return Ok(json!({"info": info_json(&doc.info()), "path": ""}));
            }
            if !dir.is_dir() {
                return bad(format!("the folder {} does not exist", dir.display()));
            }
            let target = dir.join(&name);
            let mut f = match std::fs::OpenOptions::new().write(true).create_new(true).open(&target) {
                Ok(f) => f,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return bad(format!("{name} already exists in that folder")),
                Err(e) => return bad(format!("cannot create {}: {e}", target.display())),
            };
            use std::io::Write as _;
            f.write_all(starter.as_bytes()).map_err(|e| ApiError { status: 500, msg: e.to_string() })?;
            drop(f);
            let d = app.open_path(&target.display().to_string())?;
            Ok(json!({"info": info_json(&d.info()), "path": target.display().to_string()}))
        }

        // replace the whole text (what the editor sends when you stop typing / save)
        "html/serve" => {
            // show this HTML document rendered (its typed text): returns the address of the preview
            let d = app.doc(p)?;
            let id = gu(p, "id")?;
            let text = gs(p, "text").ok_or(ApiError { status: 400, msg: "missing 'text'".into() })?;
            let dir = d.path().and_then(|f| f.parent().map(|x| x.to_path_buf()));
            let name = d.path().and_then(|f| f.file_name().map(|n| n.to_string_lossy().to_string())).filter(|n| !n.contains('/')).unwrap_or_else(|| "page.html".into());
            let site = HtmlSite { dir, name: name.clone(), text: text.to_string(), scripts: p["scripts"].as_bool().unwrap_or(true), web: p["web"].as_bool().unwrap_or(false) };
            let has_folder = site.dir.is_some();
            let mut sites = app.sites.lock().unwrap();
            let key = sites.get(&id).map(|(k, _)| k.clone()).unwrap_or_else(random_token);
            sites.insert(id, (key.clone(), site));
            if sites.len() > 40 {
                // forget the oldest-looking extras (a preview is made again when it is shown)
                let extra: Vec<u64> = sites.keys().copied().filter(|k| *k != id).take(sites.len() - 40).collect();
                for k in extra {
                    sites.remove(&k);
                }
            }
            drop(sites);
            let enc: String = name.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
            Ok(json!({"url": format!("/hf/{key}/{enc}"), "folder": has_folder}))
        }
        "doc/set" => {
            let d = app.doc(p)?;
            let text = gs(p, "text").ok_or(ApiError { status: 400, msg: "missing 'text'".into() })?;
            let cur = d.current();
            let mut out: Vec<u8> = Vec::with_capacity(text.len() + 8);
            if cur.bytes().starts_with(&[0xEF, 0xBB, 0xBF]) {
                out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
            }
            if cur.default_eol() == b"\r\n" && !text.contains('\r') {
                out.extend_from_slice(text.replace('\n', "\r\n").as_bytes());
            } else {
                out.extend_from_slice(text.as_bytes());
            }
            let changed = d.transform_ex(true, |_, w| { w.write_all(&out)?; Ok(Some(())) })?.is_some();
            Ok(json!({"changed": changed, "info": info_json(&d.info())}))
        }

        "info" => Ok(info_json(&app.doc(p)?.info())),

        // ---- settings that survive restarts (a small JSON file; see state.rs)
        "state/get" => Ok(app.store.get()),
        n if n.starts_with("pdf/") => crate::pdf::api(n, p).map_err(|e| ApiError { status: 400, msg: e }),
        "vault/opendoc" => app.open_sealed(gs(p, "id").unwrap_or("")),
        n if n.starts_with("vault/") => crate::vault::api(n, p, &crate::vault::Cfg::of(&app.store.get())).map_err(|e| ApiError { status: 400, msg: e }),
        // an item was ticked in the small window: every open Kempt window takes it over, or its older copy would undo the tick
        "tray/ticked" => {
            let it = &p["item"];
            if !it["id"].is_string() || !it["t"].is_string() {
                return Err(ApiError { status: 400, msg: "not a checklist item".into() });
            }
            let ids: Vec<String> = app.pages.lock().unwrap().iter().filter(|(_, t)| t.0 > Instant::now()).map(|(k, _)| k.clone()).collect();
            let (m, cv) = &app.inbox;
            m.lock().unwrap().extend(ids.into_iter().map(|id| json!({"todo": it, "to": id})));
            cv.notify_all();
            Ok(Value::Null)
        }
        "tray/closed" => {
            if gb(p, "away").unwrap_or(false) {
                crate::service::today_went_away();
            }
            crate::clip::api(&app.clip, "clip/popclose", &Value::Null).map_err(|e| ApiError { status: 400, msg: e })
        }
        // the small window of the tray icon: "Open Kempt"
        "tray/open" => {
            crate::service::tray_open("", &format!("http://127.0.0.1:{}/?t={}", app.port, app.token), app.own_window);
            Ok(Value::Null)
        }
        n if n.starts_with("clip/") => crate::clip::api(&app.clip, n, p).map_err(|e| ApiError { status: 400, msg: e }),
        n if n.starts_with("desk/") => crate::desk::api(&app.store, n, p).map_err(|e| ApiError { status: 400, msg: e }),
        "notes/get" => {
            let mut v = app.notes.get();
            v["caps"] = json!({"os": crate::service::notify_available(), "sound": crate::service::sound_available()});
            Ok(v)
        }
        "notes/set" => {
            let mut patch = p.get("patch").cloned().unwrap_or(Value::Null);
            // `n` means "the background reminder thread already announced this"; only the server may set it, and only while the due time is unchanged
            let cur = app.notes.get();
            let before: HashMap<String, (Value, bool)> = cur["items"].as_array().map(|a| a.iter().filter_map(|i| Some((i["id"].as_str()?.to_string(), (i["due"].clone(), i["n"] == true)))).collect()).unwrap_or_default();
            if let Some(items) = patch.get_mut("items").and_then(Value::as_array_mut) {
                for it in items.iter_mut() {
                    if let Some(o) = it.as_object_mut() {
                        o.remove("n");
                        if let Some((due, true)) = o.get("id").and_then(Value::as_str).and_then(|id| before.get(id)) {
                            if *due == o.get("due").cloned().unwrap_or(Value::Null) {
                                o.insert("n".into(), json!(true));
                            }
                        }
                    }
                }
            }
            let r = app.notes.set(&patch).map_err(|e| ApiError { status: 500, msg: e });
            app.wake.1.notify_all();
            r
        }
        // ---- calendar events (see calendar.rs): checked and reduced to the known fields before they are stored
        "calendar/get" => Ok(app.calendar.get()),
        "calendar/set" => {
            let mut patch = Map::new();
            if let Some(ev) = p.get("patch").and_then(|x| x.get("events")) {
                let clean = crate::calendar::clean_events(ev).map_err(|msg| ApiError { status: 400, msg })?;
                patch.insert("events".into(), Value::Array(clean));
            }
            if let Some(cfg) = p.get("patch").and_then(|x| x.get("cfg")).and_then(Value::as_object) {
                let view = cfg.get("view").and_then(Value::as_str).filter(|v| matches!(*v, "day" | "week" | "month" | "year" | "schedule")).unwrap_or("month");
                let ws = cfg.get("ws").and_then(Value::as_u64).filter(|d| *d <= 1 || *d == 6).unwrap_or(1);
                patch.insert("cfg".into(), json!({"view": view, "ws": ws}));
            }
            let r = app.calendar.set(&Value::Object(patch)).map_err(|e| ApiError { status: 500, msg: e });
            app.wake.1.notify_all();
            r
        }
        "service/autostart" => {
            if let Some(on) = p.get("on").and_then(Value::as_bool) {
                crate::service::set_autostart(on).map_err(|e| ApiError { status: 500, msg: e.to_string() })?;
            }
            Ok(json!({"on": crate::service::autostart_on()}))
        }
        "update/check" => crate::service::update_check(p.get("repo").and_then(|v| v.as_str()).unwrap_or("")).map_err(|msg| ApiError { status: 502, msg }),
        "update/install" => crate::service::update_install().map_err(|msg| ApiError { status: 409, msg }),
        "update/status" => Ok(crate::service::update_status()),
        "service/browsers" => Ok(json!({"installed": crate::service::installed_browsers()})),
        "service/unclean" => Ok(json!({"unclean": crate::service::previous_exit_unclean(p.get("ack").and_then(Value::as_bool).unwrap_or(false))})),
        "service/stale" => Ok(json!({"version": crate::service::updated_version()})),
        "service/restart" => {
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_millis(200));
                crate::service::restart_self();
                std::thread::sleep(Duration::from_millis(150));
                std::process::exit(0);
            });
            Ok(json!({"ok": true}))
        }
        "service/close_window" => {
            // from the tray: close Kempt's own window, unless a tab has changes that were not saved
            if app.docs.lock().unwrap().values().any(|d| d.info().dirty) {
                return Ok(json!({"ok": false, "why": "unsaved"}));
            }
            if !crate::service::close_app_window() {
                // Kempt is a tab of your everyday browser: only that tab may close, so the page itself is asked to (the frontmost
                // Kempt page, else any); the rest of the browser is never touched
                let target: Option<String> = {
                    let g = app.pages.lock().unwrap();
                    g.iter().filter(|(_, t)| t.0 > Instant::now()).max_by_key(|(_, t)| (t.1, t.2, t.0)).map(|(k, _)| k.clone())
                };
                if let Some(to) = target {
                    let (m, cv) = &app.inbox;
                    m.lock().unwrap().push(json!({"closetab": true, "to": to}));
                    cv.notify_all();
                }
            }
            Ok(json!({"ok": true}))
        }
        "service/quit" => {
            // from the tray ("check"): do nothing while a tab has changes that were not saved
            if gb(p, "check") == Some(true) && app.docs.lock().unwrap().values().any(|d| d.info().dirty) {
                return Ok(json!({"ok": false, "why": "unsaved"}));
            }
            // in its own window that window closes; as a tab of your everyday browser, every open Kempt page is asked to close
            // itself (nothing else in the browser is touched), and the server waits a moment so they hear it
            let tabs = if crate::service::close_app_window() { false } else {
                let ids: Vec<String> = app.pages.lock().unwrap().iter().filter(|(_, t)| t.0 > Instant::now()).map(|(k, _)| k.clone()).collect();
                let (m, cv) = &app.inbox;
                for to in &ids { m.lock().unwrap().push(json!({"closetab": true, "to": to})); }
                cv.notify_all();
                !ids.is_empty()
            };
            crate::service::clear_instance();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(if tabs { 900 } else { 150 }));
                std::process::exit(0);
            });
            Ok(json!({"ok": true}))
        }
        "state/set" => app.store.set(p.get("patch").unwrap_or(&Value::Null)).map_err(|e| ApiError { status: 500, msg: e }),

        // ---- table view
        "table/open" => {
            let d = app.doc(p)?;
            let c = d.current();
            let delim = crate::table::parse_delim(gs(p, "delim").unwrap_or("auto"), &c, &d.name());
            let header = gb(p, "header").unwrap_or(true);
            let t = crate::table::Table::new(&c, d.version(), delim, header);
            let out = table_meta(&t);
            app.tables.lock().unwrap().insert(d.id, Arc::new(Mutex::new(t)));
            Ok(out)
        }
        "table/rows" => {
            let (d, t) = app.table(p)?;
            let t = t.lock().unwrap();
            let c = d.current();
            let rows = t.rows(&c, gu(p, "from")? as usize, (gu(p, "count")? as usize).min(500), !gb(p, "full").unwrap_or(false));
            Ok(json!({"rows": rows, "shown": t.shown(), "version": d.version()}))
        }
        // change one cell: only that field of that line is rewritten, the rest of the file stays as it was
        "table/cell" => {
            let (d, t) = app.table(p)?;
            let line = gu(p, "line")? as usize;
            let col = gu(p, "col")? as usize;
            let value = gs(p, "value").ok_or(ApiError { status: 400, msg: "missing 'value'".into() })?;
            if value.contains('\n') || value.contains('\r') {
                return bad("a cell cannot hold a line break");
            }
            let (delim, header, filters, sort, any) = {
                let g = t.lock().unwrap();
                (g.delim, g.header, g.filters.clone(), g.sort.clone(), g.any)
            };
            let cur = d.current();
            if line >= cur.count() || col >= crate::table::MAX_COLS {
                return bad("that cell is out of range");
            }
            let mut ins = crate::table::set_field(cur.line(line), delim, col, value);
            ins.extend_from_slice(cur.eol(line));
            d.splice(line, 1, &ins)?;
            let c = d.current();
            let mut nt = crate::table::Table::new(&c, d.version(), delim, header);
            if !filters.is_empty() {
                nt.any = any;
                nt.set_filters(&c, filters);
            }
            if !sort.is_empty() {
                nt.set_sort(&c, sort);
            }
            let out = table_meta(&nt);
            *t.lock().unwrap() = nt;
            Ok(json!({"meta": out, "info": info_json(&d.info())}))
        }
        "table/sort" => {
            let (d, t) = app.table(p)?;
            let mut t = t.lock().unwrap();
            // {"keys": [{col, desc, mode}, ...]} (most important first), or one key as {col, desc, mode}; col null = no sort
            let key = |v: &Value| -> Option<(usize, bool, crate::tsort::Mode)> {
                let c = v.get("col").and_then(|x| x.as_u64())? as usize;
                (c < t.ncols).then(|| (c, gb(v, "desc").unwrap_or(false), crate::tsort::Mode::parse(gs(v, "mode").unwrap_or("auto"))))
            };
            let keys: Vec<_> = match p.get("keys").and_then(|k| k.as_array()) {
                Some(a) => a.iter().filter_map(&key).collect(),
                None => key(p).into_iter().collect(),
            };
            t.set_sort(&d.current(), keys);
            crate::plat::trim_memory();
            Ok(table_meta(&t))
        }
        "table/dups" => {
            let (d, t) = app.table(p)?;
            let mut t = t.lock().unwrap();
            if gb(p, "off").unwrap_or(false) {
                t.clear_dups(&d.current());
            } else {
                let mut cols: Vec<usize> = match p.get("cols").and_then(|v| v.as_array()) {
                    Some(a) => a.iter().filter_map(|v| v.as_u64()).map(|v| v as usize).collect(),
                    None => p.get("col").and_then(|v| v.as_u64()).map(|v| v as usize).into_iter().collect(),
                };
                cols.retain(|&c| c < t.ncols);
                cols.sort_unstable();
                cols.dedup();
                t.find_dups(&d.current(), crate::table::DupSpec { cols, ci: gb(p, "ci").unwrap_or(false) });
            }
            crate::plat::trim_memory();
            Ok(table_meta(&t))
        }
        "table/filter" => {
            let (d, t) = app.table(p)?;
            let mut t = t.lock().unwrap();
            let mut fs = Vec::new();
            for f in p.get("filters").and_then(|v| v.as_array()).map(|a| a.as_slice()).unwrap_or(&[]) {
                let col = gu(f, "col")? as usize;
                if col >= t.ncols {
                    return bad("no such column");
                }
                let Some(op) = crate::table::FOp::parse(gs(f, "op").unwrap_or("")) else { return bad("unknown filter operator") };
                let flt = crate::table::Filter {
                    col,
                    op,
                    v: gs(f, "v").unwrap_or("").to_string(),
                    v2: gs(f, "v2").unwrap_or("").to_string(),
                    ci: gb(f, "ci").unwrap_or(true),
                    list: f.get("list").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
                };
                if let Some(e) = flt.check() {
                    return bad(&e);
                }
                fs.push(flt);
            }
            t.any = gb(p, "any").unwrap_or(false) && fs.len() > 1;
            t.set_filters(&d.current(), fs);
            crate::plat::trim_memory();
            Ok(table_meta(&t))
        }
        "table/values" => {
            let (d, t) = app.table(p)?;
            let t = t.lock().unwrap();
            let col = gu(p, "col")? as usize;
            if col >= t.ncols {
                return bad("no such column");
            }
            let (v, truncated, total) = crate::table::distinct(&d.current(), &t, col, gu(p, "limit").unwrap_or(500).min(2000) as usize);
            Ok(json!({"values": v.iter().map(|(s, n)| json!({"v": s, "n": n})).collect::<Vec<_>>(), "truncated": truncated, "total": total}))
        }
        "table/stats" => {
            let (d, t) = app.table(p)?;
            let t = t.lock().unwrap();
            let col = gu(p, "col")? as usize;
            if col >= t.ncols {
                return bad("no such column");
            }
            let s = crate::table::col_stats(&d.current(), &t, col);
            crate::plat::trim_memory();
            Ok(json!({"count": s.count, "blank": s.blank, "unique": s.unique, "dup_rows": s.dup_rows,
                      "numeric": s.numeric.map(|(n, sum, mn, mx)| json!({"n": n, "sum": sum, "min": mn, "max": mx, "avg": sum / n as f64}))}))
        }

        // whole text for the rendered viewers (Markdown, HTML, JSON tree); refused above `max` bytes
        "doc/text" => {
            let d = app.doc(p)?;
            let c = d.current();
            let max = gu(p, "max").unwrap_or(16 << 20).min(128 << 20) as usize;
            if c.size() > max {
                return bad(&format!("this file is {} MB; this is limited to {} MB.", c.size() >> 20, max >> 20));
            }
            let b = c.bytes();
            let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(b);
            Ok(json!({"text": String::from_utf8_lossy(b), "size": c.size()}))
        }
        // ---- log time tools (on demand; nothing is read until asked)
        "log/time" => {
            let d = app.doc(p)?;
            let c = d.current();
            let n = c.count();
            let line = |i: usize| c.line(i).to_vec();
            let Some((a, b)) = crate::logtime::span(n, &line) else {
                return bad("No timestamps found at the start of the lines (for example 2026-11-27 10:30:15, 27/Nov/2026:10:30:15 or Nov 27 10:30:15).");
            };
            let span = json!([crate::logtime::show(a), crate::logtime::show(b)]);
            let Some(at) = gs(p, "at").filter(|t| !t.trim().is_empty()) else {
                return Ok(json!({"span": span}));
            };
            let Some(t) = crate::logtime::parse_target(at, Some(a / 1_000_000_000), false) else {
                return bad("Could not read that time. Try 10:30, 10:30:15 or 2026-11-27 10:30.");
            };
            let i = crate::logtime::first_at_or_after(n, &line, t).unwrap_or(0);
            let found = crate::logtime::key(c.line(i)).map(crate::logtime::show);
            Ok(json!({"line": i, "found": found, "span": span, "outside": t < a || t > b}))
        }
        "log/range" => {
            let d = app.doc(p)?;
            let c = d.current();
            let n = c.count();
            let line = |i: usize| c.line(i).to_vec();
            let Some((a, _)) = crate::logtime::span(n, &line) else { return bad("No timestamps found at the start of the lines."); };
            let day = Some(a / 1_000_000_000);
            let (Some(f), Some(t)) = (
                crate::logtime::parse_target(gs(p, "from").unwrap_or(""), day, false),
                crate::logtime::parse_target(gs(p, "to").unwrap_or(""), day, true),
            ) else {
                return bad("Could not read the times. Try 10:30 and 10:45, or 2026-11-27 10:30.");
            };
            if t < f {
                return bad("The end time is before the start time.");
            }
            let s0 = crate::logtime::first_at_or_after(n, &line, f).unwrap_or(0);
            let mut e0 = crate::logtime::first_at_or_after(n, &line, t.saturating_add(1)).unwrap_or(n);
            if e0 <= s0 || crate::logtime::key(c.line(e0.min(n - 1))).is_none_or(|k| k <= t) {
                e0 = n;   // the end time is past the last line
            }
            if crate::logtime::key(c.line(s0)).is_none_or(|k| k > t) {
                let (a, b) = crate::logtime::span(n, &line).unwrap_or((a, a));
                return bad(format!("No lines in that time range. This log covers {} to {}.", crate::logtime::show(a), crate::logtime::show(b)));
            }
            let mut out = Vec::new();
            for i in s0..e0 {
                out.extend_from_slice(c.raw(i));
                if out.len() > (256 << 20) {
                    return bad("That range is larger than 256 MB. Pick a narrower one.");
                }
            }
            let base = d.info().name.rsplit_once('.').map_or(d.info().name.clone(), |x| x.0.to_string());
            let label = format!("{base} {}-{}.log", gs(p, "from").unwrap_or("").trim().replace(':', "."), gs(p, "to").unwrap_or("").trim().replace(':', "."));
            let doc = Arc::new(Doc::untitled(app.id(), &label, &out)?);
            app.docs.lock().unwrap().insert(doc.id, doc.clone());
            Ok(json!({"info": info_json(&doc.info()), "path": "", "lines": e0 - s0}))
        }
        // ---- JSON schema validation, path of a line, conversions
        "json/validate" => {
            let d = app.doc(p)?;
            let schema_text: Vec<u8> = if let Some(sid) = p.get("schema_id").and_then(|v| v.as_u64()) {
                let sd = app.doc(&json!({"id": sid}))?;
                let c = sd.current();
                if c.size() > 16 << 20 {
                    return bad("The schema file is larger than 16 MB.");
                }
                c.bytes().to_vec()
            } else if let Some(t) = gs(p, "schema").filter(|t| !t.trim().is_empty()) {
                t.as_bytes().to_vec()
            } else if let Some(path) = gs(p, "schema_path") {
                let meta = std::fs::metadata(path).map_err(|e| ApiError { status: 400, msg: format!("Cannot read the schema file: {e}") })?;
                if meta.len() > 16 << 20 {
                    return bad("The schema file is larger than 16 MB.");
                }
                std::fs::read(path).map_err(|e| ApiError { status: 400, msg: format!("Cannot read the schema file: {e}") })?
            } else {
                return bad("Choose a schema: an open JSON tab, a file, or paste it.");
            };
            let st = schema_text.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(&schema_text);
            let schema: Value = serde_json::from_slice(st).map_err(|e| ApiError { status: 400, msg: format!("The schema is not valid JSON: {e}") })?;
            if !schema.is_object() && !schema.is_boolean() {
                let what = match &schema { Value::Array(_) => "a list", Value::String(_) => "text", Value::Number(_) => "a number", _ => "empty" };
                return bad(format!("That is not a schema: it holds {what}. A schema is a JSON object describing what the file must look like, for example {{\"type\": \"object\", \"required\": [\"id\", \"name\"]}}. Choose the tab or file that holds the schema, not the data."));
            }
            let c = d.current();
            let bytes = c.bytes();
            let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(bytes);
            let v = crate::schema::Validator::new(&schema);
            let show_path = |ptr: &str| -> String {
                let mut s = String::from("$");
                for seg in ptr.split('/').skip(1) {
                    let seg = seg.replace("~1", "/").replace("~0", "~");
                    if !seg.is_empty() && seg.chars().all(|c| c.is_ascii_digit()) {
                        s.push_str(&format!("[{seg}]"));
                    } else if !seg.is_empty() && seg.chars().all(|c| c.is_alphanumeric() || c == '_') {
                        s.push('.');
                        s.push_str(&seg);
                    } else {
                        s.push_str(&format!("[\"{}\"]", seg.replace('"', "\\\"")));
                    }
                }
                s
            };
            let mut errors: Vec<Value> = Vec::new();
            let mode;
            let mut total_lines_checked = 0usize;
            const WHOLE_MAX: usize = 48 << 20;
            match if bytes.len() <= WHOLE_MAX { Some(serde_json::from_slice::<Value>(bytes)) } else { None } {
                Some(Ok(data)) => {
                    mode = "document";
                    let probs = v.validate(&data);
                    let want: std::collections::HashSet<String> = probs.iter().map(|x| x.at.clone()).collect();
                    let lines = if want.is_empty() { Default::default() } else { crate::schema::lines_of(bytes, &want) };
                    for x in &probs {
                        errors.push(json!({"path": show_path(&x.at), "line": lines.get(&x.at).map(|l| l + 1), "msg": x.msg}));
                    }
                }
                other => {
                    mode = "lines";
                    let n = c.count();
                    let mut bad_lines = 0usize;
                    for i in 0..n {
                        let l = c.line(i).trim_ascii();
                        if l.is_empty() {
                            continue;
                        }
                        total_lines_checked += 1;
                        match serde_json::from_slice::<Value>(l) {
                            Ok(data) => {
                                for x in v.validate(&data) {
                                    if errors.len() < crate::schema::MAX_PROBLEMS {
                                        errors.push(json!({"path": show_path(&x.at), "line": i + 1, "msg": x.msg}));
                                    }
                                }
                            }
                            Err(e) => {
                                bad_lines += 1;
                                if bad_lines == 1 && total_lines_checked == 1 && n > 1 && matches!(other, Some(Err(_))) && errors.is_empty() {
                                    // not JSON at all, and not JSON Lines either: report the first parse error of the whole file
                                    if let Some(Err(we)) = &other {
                                        return bad(format!("This file is not valid JSON: {we}"));
                                    }
                                }
                                if errors.len() < crate::schema::MAX_PROBLEMS {
                                    errors.push(json!({"path": "$", "line": i + 1, "msg": format!("this line is not valid JSON ({e})")}));
                                }
                            }
                        }
                        if errors.len() >= crate::schema::MAX_PROBLEMS {
                            break;
                        }
                    }
                    if total_lines_checked == 0 {
                        return bad("The file is empty.");
                    }
                }
            }
            let notes = v.notes.borrow().clone();
            Ok(json!({"valid": errors.is_empty(), "mode": mode, "errors": errors, "capped": errors.len() >= crate::schema::MAX_PROBLEMS, "notes": notes, "checked": total_lines_checked}))
        }
        // the JSON path of a line (0-based `line`) of a JSON document, for "copy path"
        "json/path" => {
            let d = app.doc(p)?;
            let c = d.current();
            if c.size() > 48 << 20 {
                return bad("This file is larger than 48 MB; the path is not available.");
            }
            let bytes = c.bytes();
            let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(bytes);
            let line = gu(p, "line")? as usize;
            match crate::schema::path_at_line(bytes, line) {
                Some((path, pointer)) => Ok(json!({"path": path, "pointer": pointer})),
                None => bad("This line is not part of a JSON value (or the file is not valid JSON)."),
            }
        }
        "json/convert" => {
            let d = app.doc(p)?;
            let c = d.current();
            if c.size() > 200 << 20 {
                return bad("This file is larger than 200 MB; converting it needs too much memory. Extract the part you need first.");
            }
            let bytes = c.bytes();
            let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(bytes);
            let text = String::from_utf8_lossy(bytes);
            let kind = gs(p, "kind").unwrap_or("");
            let parse_json = || serde_json::from_str::<Value>(&text).map_err(|e| ApiError { status: 400, msg: format!("This file is not valid JSON: {e}") });
            let delim = gs(p, "delim").and_then(|x| match x { "tab" => Some('\t'), x => x.chars().next() });
            let (out, ext) = match kind {
                "json-csv" => (crate::convert::json_to_csv(&parse_json()?, delim.unwrap_or(',')).map_err(|m| ApiError { status: 400, msg: m })?, "csv"),
                "csv-json" => {
                    let v = crate::convert::csv_to_json(&text, delim, gb(p, "infer").unwrap_or(true), gb(p, "nest").unwrap_or(false)).map_err(|m| ApiError { status: 400, msg: m })?;
                    (serde_json::to_string_pretty(&v).unwrap_or_default() + "\n", "json")
                }
                "json-jsonl" => (crate::convert::json_to_jsonl(&parse_json()?).map_err(|m| ApiError { status: 400, msg: m })?, "jsonl"),
                "jsonl-json" => {
                    let v = crate::convert::jsonl_to_json(&text).map_err(|m| ApiError { status: 400, msg: m })?;
                    (serde_json::to_string_pretty(&v).unwrap_or_default() + "\n", "json")
                }
                _ => return bad("Unknown conversion."),
            };
            let base = d.info().name.rsplit_once('.').map_or(d.info().name.clone(), |x| x.0.to_string());
            let doc = Arc::new(Doc::untitled(app.id(), &format!("{base}.{ext}"), out.as_bytes())?);
            app.docs.lock().unwrap().insert(doc.id, doc.clone());
            Ok(json!({"info": info_json(&doc.info()), "path": ""}))
        }
        // errors / warnings over time, and the messages that repeat the most
        "log/overview" => {
            let d = app.doc(p)?;
            let c = d.current();
            // a zoom: only the lines between two times (packed times, as the buckets' "k" give them)
            let range = match (p["from"].as_u64(), p["to"].as_u64()) {
                (Some(a), Some(b)) => Some((a, b)),
                _ => None,
            };
            let o = crate::logstat::overview_in(c.count(), |i| c.line(i), gu(p, "buckets").unwrap_or(60) as usize, range);
            let top = |v: &[crate::logstat::Top]| -> Vec<Value> {
                v.iter().map(|t| json!({"text": String::from_utf8_lossy(t.sample.as_bytes()), "count": t.count, "first": t.first, "last": t.last, "lvl": t.level})).collect()
            };
            let at = |s: i64| crate::logtime::show(crate::logstat::key_of_secs(s));
            let buckets: Vec<Value> = o.buckets.iter().map(|b| {
                json!({"line": b.line, "k": if o.timed { crate::logstat::key_of_secs(b.at) } else { 0 }, "t": if o.timed { at(b.at) } else { format!("line {}", b.at + 1) }, "o": b.c[0], "e": b.c[1], "w": b.c[2], "i": b.c[3], "d": b.c[4]})
            }).collect();
            Ok(json!({
                "timed": o.timed,
                "span": o.span.map(|(a, b)| json!([crate::logtime::show(a), crate::logtime::show(b)])),
                "buckets": buckets,
                "totals": {"o": o.totals[0], "e": o.totals[1], "w": o.totals[2], "i": o.totals[3], "d": o.totals[4], "cont": o.untimed},
                "lines": c.count(),
                "top": top(&o.top),
                "top_err": top(&o.top_err),
                "capped": o.capped,
                "zoom": range.is_some(),
                "end_k": o.span.map(|(_, b)| b),
                "sources": o.sources.iter().map(|x| json!({"name": x.name, "count": x.count, "e": x.e, "w": x.w, "first": x.first})).collect::<Vec<_>>(),
                "gaps": o.gaps.iter().map(|g| json!({"secs": g.secs, "after": g.after, "before": g.before, "from": at(g.from), "to": at(g.to)})).collect::<Vec<_>>(),
                "first_err": o.first_err.map(|(l, t)| json!({"line": l, "t": if o.timed { at(t) } else { String::new() }})),
                "last_err": o.last_err.map(|(l, t)| json!({"line": l, "t": if o.timed { at(t) } else { String::new() }})),
            }))
        }
        // run a query (see jq.rs) on the document: a whole JSON file (up to 48 MB), or a JSON Lines file of any size, line by line
        "json/query" => {
            let d = app.doc(p)?;
            let qs = gs(p, "q").unwrap_or("").trim();
            if qs.is_empty() {
                return bad("Type a query, for example  .items[*].name  or  .items[?(@.price > 10)]");
            }
            let query = crate::jq::parse(qs).map_err(|e| ApiError { status: 400, msg: e })?;
            let is_xml = d.info().kind == "xml" || (d.info().kind != "json" && crate::docs::looks_like(d.current().bytes()) == Some("xml"));
            crate::jq::set_xml(is_xml);
            let open = gb(p, "open") == Some(true);
            let c = d.current();
            let bytes = c.bytes();
            let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(bytes);
            const WHOLE_MAX: usize = 48 << 20;
            const LINE_MAX: usize = 16 << 20;
            let mut results: Vec<serde_json::Value> = Vec::new();
            let mut at: Vec<usize> = Vec::new();
            let mut skipped = 0usize;
            let mode;
            if is_xml && bytes.len() > WHOLE_MAX {
                return bad("This XML file is bigger than 48 MB, so it cannot be queried without using too much memory. Use Find.");
            }
            let whole = if is_xml {
                Some(Ok(crate::xmlq::parse(bytes).map_err(|e| ApiError { status: 400, msg: format!("This XML is not complete: {e}. Press Format to repair it, or use Find.") })?))
            } else if bytes.len() <= WHOLE_MAX { Some(serde_json::from_slice::<serde_json::Value>(bytes)) } else { None };
            match whole {
                Some(Ok(v)) => {
                    mode = "document";
                    query.run_into(&v, &mut results, crate::jq::MAX_RESULTS).map_err(|e| ApiError { status: 400, msg: e })?;
                }
                other => {
                    // not one JSON value: maybe one per line (JSON Lines / logs written as JSON)
                    mode = "lines";
                    let n = c.count();
                    let mut seen = 0usize;
                    for i in 0..n {
                        let l = c.line(i);
                        let t = l.trim_ascii();
                        if t.is_empty() {
                            continue;
                        }
                        if t.len() > LINE_MAX {
                            return bad("This file has a line larger than 16 MB, and is not a single JSON value of 48 MB or less, so it cannot be queried without using too much memory. Use Find, or split it first.");
                        }
                        match serde_json::from_slice::<serde_json::Value>(t) {
                            Ok(v) => {
                                seen += 1;
                                let before = results.len();
                                query.run_into(&v, &mut results, crate::jq::MAX_RESULTS).map_err(|e| ApiError { status: 400, msg: e })?;
                                for _ in before..results.len() {
                                    at.push(i + 1);
                                }
                            }
                            Err(_) => {
                                if seen == 0 && skipped >= 3 {
                                    let why = match other {
                                        Some(Err(e)) => format!(" ({e})"),
                                        _ => " (it is too big to read as one value)".into(),
                                    };
                                    return bad(format!("This is not valid JSON, and its first lines are not JSON Lines either{why}."));
                                }
                                skipped += 1;
                            }
                        }
                    }
                    if seen == 0 {
                        let why = match other {
                            Some(Err(e)) => format!(" ({e})"),
                            _ => " (it is bigger than 48 MB and its lines are not JSON)".into(),
                        };
                        return bad(format!("This is not valid JSON{why}. Press Format to repair it, or use Find."));
                    }
                }
            }
            let plain = query.is_plain();
            let results = query.finish(results);
            let count = results.len();
            let short = |v: &serde_json::Value| {
                let t = v.to_string();
                if t.chars().count() > 600 { format!("{}…", t.chars().take(600).collect::<String>()) } else { t }
            };
            let preview: Vec<String> = results.iter().take(50).map(short).collect();
            let lines: Vec<usize> = if mode == "lines" && plain { at.iter().take(50).copied().collect() } else { vec![] };
            let mut info = None;
            if open && count > 0 {
                let f = tempfile::tempfile().map_err(|e| ApiError { status: 500, msg: e.to_string() })?;
                let mut w = std::io::BufWriter::with_capacity(1 << 20, f);
                let werr = |e: std::io::Error| ApiError { status: 500, msg: format!("write failed: {e}") };
                if mode == "document" {
                    serde_json::to_writer_pretty(&mut w, &results).map_err(|e| ApiError { status: 500, msg: e.to_string() })?;
                    std::io::Write::write_all(&mut w, b"\n").map_err(werr)?;
                } else {
                    for v in &results {
                        serde_json::to_writer(&mut w, v).map_err(|e| ApiError { status: 500, msg: e.to_string() })?;
                        std::io::Write::write_all(&mut w, b"\n").map_err(werr)?;
                    }
                }
                let f = w.into_inner().map_err(|e| ApiError { status: 500, msg: e.to_string() })?;
                let base = d.info().name.rsplit_once('.').map_or(d.info().name.clone(), |x| x.0.to_string());
                let doc = Arc::new(Doc::untitled_file(app.id(), &format!("{base} query.{}", if mode == "document" { "json" } else { "jsonl" }), f).map_err(|e| ApiError { status: 500, msg: e.to_string() })?);
                app.docs.lock().unwrap().insert(doc.id, doc.clone());
                info = Some(info_json(&doc.info()));
            }
            Ok(json!({"count": count, "mode": mode, "preview": preview, "truncated": count > 50, "lines": lines, "skipped": skipped, "info": info}))
        }
        // two folders side by side: only on the left, only on the right, different, same
        "dir/compare" => {
            let (Some(l), Some(r)) = (gs(p, "left").filter(|x| !x.trim().is_empty()), gs(p, "right").filter(|x| !x.trim().is_empty())) else { return bad("Choose both folders.") };
            let (l, r) = (expand(l.trim()), expand(r.trim()));
            let skip: Vec<String> = gs(p, "skip").unwrap_or(".git, node_modules, target, __pycache__, .DS_Store").split([',', '\n']).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
            let content = gb(p, "content") != Some(false);
            let (lc, rc) = (crate::plat::canonical(&l).map_err(|e| ApiError { status: 400, msg: format!("cannot open {}: {e}", l.display()) })?, crate::plat::canonical(&r).map_err(|e| ApiError { status: 400, msg: format!("cannot open {}: {e}", r.display()) })?);
            let v = crate::dircmp::compare(&lc, &rc, content, &skip).map_err(|e| ApiError { status: 400, msg: e })?;
            let mut counts = [0u64; 4];
            let rows: Vec<Value> = v
                .iter()
                .map(|e| {
                    use crate::dircmp::Status::*;
                    let (c, k) = match e.status { Same => (0, "same"), Diff => (1, "diff"), Left => (2, "left"), Right => (3, "right") };
                    counts[c] += 1;
                    json!({"p": e.path, "s": k, "ls": e.ls, "rs": e.rs, "lm": e.lm, "rm": e.rm, "n": e.note})
                })
                .collect();
            Ok(json!({"left": lc.display().to_string(), "right": rc.display().to_string(), "rows": rows, "counts": {"same": counts[0], "diff": counts[1], "left": counts[2], "right": counts[3]}}))
        }
        // a masked copy of the document (emails, addresses, tokens, passwords, cards, your own words), streamed so size does not matter
        "redact" => {
            let d = app.doc(p)?;
            let r = p.get("rules");
            let on = |k: &str| r.and_then(|r| r.get(k)).and_then(|v| v.as_bool()).unwrap_or(true);
            let opts = crate::redact::Options {
                urlcreds: on("urlcreds"), jwt: on("jwt"), bearer: on("bearer"), secrets: on("secrets"), keys: on("keys"), email: on("email"),
                card: on("card"), ipv4: on("ipv4"), ipv6: on("ipv6"),
                custom: gs(p, "custom").unwrap_or("").lines().map(|l| l.to_string()).collect(),
                key_values: gs(p, "keys").unwrap_or("").lines().map(|l| l.to_string()).collect(),
            };
            let red = match crate::redact::Redactor::new(&opts) {
                Ok(x) => x,
                Err(e) => return bad(e),
            };
            if red.names().is_empty() {
                return bad("Nothing is switched on to mask.");
            }
            let c = d.current();
            let n = c.count();
            let name = d.info().name;
            let (stem, ext) = name.rsplit_once('.').map_or((name.clone(), String::new()), |(a, b)| (a.to_string(), format!(".{b}")));
            let label = format!("{stem}.redacted{ext}");
            let counts;
            let mut opened = None;
            let mut saved_to = None;
            if let Some(out) = gs(p, "out").filter(|o| !o.trim().is_empty()) {
                let target = expand(out);
                if d.path().is_some_and(|src| crate::plat::canonical(&src).ok() == crate::plat::canonical(&target).ok() && target.exists()) {
                    return bad("That is the file being masked. Choose another name.");
                }
                if target.exists() && gb(p, "overwrite") != Some(true) {
                    return bad(format!("{} already exists.", target.display()));
                }
                // written beside the target first: when nothing was found there is no copy, and a file that was there stays as it was
                let part = target.with_file_name(format!(".{}.kempt-part", target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
                let f = std::fs::File::create(&part).map_err(|e| ApiError { status: 400, msg: format!("cannot write {}: {e}", target.display()) })?;
                let mut w = std::io::BufWriter::with_capacity(1 << 20, f);
                let done = crate::redact::stream(n, |i| c.raw(i), &red, &mut w).and_then(|c| std::io::Write::flush(&mut w).map(|_| c));
                drop(w);
                counts = match done {
                    Ok(c) => c,
                    Err(e) => { let _ = std::fs::remove_file(&part); return Err(ApiError { status: 400, msg: format!("write failed: {e}") }); }
                };
                if counts.iter().sum::<u64>() == 0 { let _ = std::fs::remove_file(&part); }
                else if let Err(e) = std::fs::rename(&part, &target) { let _ = std::fs::remove_file(&part); return Err(ApiError { status: 400, msg: format!("cannot write {}: {e}", target.display()) }); }
                else { saved_to = Some(target.display().to_string()); }
            } else {
                let f = tempfile::tempfile().map_err(|e| ApiError { status: 500, msg: e.to_string() })?;
                let mut w = std::io::BufWriter::with_capacity(1 << 20, f);
                counts = crate::redact::stream(n, |i| c.raw(i), &red, &mut w).map_err(|e| ApiError { status: 400, msg: format!("write failed: {e}") })?;
                if counts.iter().sum::<u64>() > 0 {   // nothing found: no copy is made
                    let f = w.into_inner().map_err(|e| ApiError { status: 500, msg: e.to_string() })?;
                    let doc = Arc::new(Doc::untitled_file(app.id(), &label, f).map_err(|e| ApiError { status: 500, msg: e.to_string() })?);
                    app.docs.lock().unwrap().insert(doc.id, doc.clone());
                    opened = Some(info_json(&doc.info()));
                }
            }
            let names = red.names();
            let by: Vec<Value> = names.iter().zip(&counts).filter(|(_, c)| **c > 0).map(|(n, c)| json!({"rule": n, "count": c})).collect();
            Ok(json!({"info": opened, "saved": saved_to, "lines": n, "total": counts.iter().sum::<u64>(), "by": by}))
        }
        "folds" => {
            // the blocks of a file that can be folded: parallel lists of first line, last line and the closing text (0-based lines)
            let d = app.doc(p)?;
            let i = d.info();
            let c = d.current();
            let f = fold_list(&i, &c);
            Ok(json!({"s": f.iter().map(|x| x.start).collect::<Vec<_>>(), "e": f.iter().map(|x| x.end).collect::<Vec<_>>(),
                      "t": f.iter().map(|x| x.tail.clone()).collect::<Vec<_>>(), "ok": !f.is_empty(), "version": i.version}))
        }
        "lines" => {
            let d = app.doc(p)?;
            let m = matcher_from(p)?;
            let c = d.current();
            let from = gu(p, "from")? as usize;
            let count = (gu(p, "count")? as usize).min(500);
            let end = (from + count).min(c.count());
            let mut out = Vec::with_capacity(end.saturating_sub(from));
            let views = app.views.lock().unwrap();
            let map = views.get(&d.id).map(|v| &v.1);
            for i in from..end {
                let (t, x) = clip(c.line(i));
                let mut v = json!({"n": i, "t": t});
                if let Some(m) = map {
                    // a line of a matching-lines tab: its number in the original file (null for a "--" between groups)
                    v["o"] = match m.get(i) {
                        Some(&o) if o != u32::MAX => json!(o),
                        _ => Value::Null,
                    };
                }
                if let Some(n) = x {
                    v["x"] = json!(n);
                }
                let r = ranges_json(m.as_ref(), v["t"].as_str().unwrap());
                if !r.is_null() {
                    v["m"] = r;
                }
                out.push(v);
            }
            Ok(json!({"lines": out, "total": c.count(), "version": d.version()}))
        }

        // ---- grep: the lines that match the find bar (or that do not), with some lines around each, as a tab of their own
        "doc/grep" => {
            let d = app.doc(p)?;
            let m = Matcher::parse(p.get("spec").unwrap_or(&Value::Null))?;
            if m.is_empty() {
                return bad("Type what to look for in the find bar first.");
            }
            let invert = gb(p, "invert") == Some(true);
            let ctx = gu(p, "context").unwrap_or(0).min(20) as usize;
            let c = d.current();
            let n = c.count();
            let hit: Vec<usize> = (0..n).filter(|&i| m.line_matches(c.line(i)) != invert).collect();
            if hit.is_empty() {
                return bad(if invert { "Every line matches, so no line is left." } else { "No line matches." });
            }
            let mut out: Vec<u8> = Vec::new();
            let mut map: Vec<u32> = Vec::new();
            let mut next = 0usize;   // the first original line not written yet
            for &h in &hit {
                let a = h.saturating_sub(ctx).max(next);
                let b = (h + ctx).min(n - 1);
                if a > b {
                    continue;
                }
                if ctx > 0 && !map.is_empty() && a > next {
                    out.extend_from_slice(b"--\n");
                    map.push(u32::MAX);
                }
                for i in a..=b {
                    out.extend_from_slice(c.line(i));
                    out.push(b'\n');
                    map.push(i.min(u32::MAX as usize - 1) as u32);
                }
                next = b + 1;
                if out.len() > (256 << 20) {
                    return bad("More than 256 MB of lines match. Make the search narrower.");
                }
            }
            let info = d.info();
            let (base, ext) = info.name.rsplit_once('.').map_or((info.name.clone(), String::new()), |x| (x.0.to_string(), format!(".{}", x.1)));
            let q: String = p["spec"]["q"].as_str().unwrap_or("").chars().filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')).take(30).collect();
            let label = format!("{base} {} {}{ext}", if invert { "without" } else { "with" }, q.trim());
            let doc = Arc::new(Doc::untitled(app.id(), &label, &out)?);
            app.docs.lock().unwrap().insert(doc.id, doc.clone());
            app.views.lock().unwrap().insert(doc.id, (d.id, map));
            Ok(json!({"info": info_json(&doc.info()), "matched": hit.len(), "total": n, "src": d.id, "max_line": n}))
        }

        // ---- find everywhere: the open files, and (when asked) the files of a folder
        "find/all" => {
            let m = Matcher::parse(p.get("spec").unwrap_or(&Value::Null))?;
            if m.is_empty() {
                return Ok(json!({"hits": [], "files": 0, "truncated": false}));
            }
            let mut out = crate::findall::Out::new();
            let mut open_paths = std::collections::HashSet::new();
            let ids: Vec<u64> = p.get("ids").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_u64()).collect()).unwrap_or_default();
            for id in ids {
                let Some(d) = app.docs.lock().unwrap().get(&id).cloned() else { continue };
                let info = d.info();
                if let Some(pa) = &info.path {
                    open_paths.insert(pa.clone());
                }
                let c = d.current();
                let n = c.count();
                let file = json!({"doc": info.id, "path": info.path, "name": info.name});
                crate::findall::scan_lines(&mut out, &m, &file, (0..n).map(|i| (i, c.line(i))), &|i| json!({"line": i, "label": format!("{}", i + 1)}));
                if out.truncated {
                    break;
                }
            }
            if let Some(f) = gs(p, "folder").filter(|f| !f.is_empty()) {
                let dir = std::path::Path::new(f);
                if !dir.is_dir() {
                    return bad("That folder does not exist.");
                }
                if !out.truncated {
                    // documents and sheets have no path of their own when they are open: the page tells where they came from
                    open_paths.extend(p.get("sources").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|x| x.as_str().map(String::from)));
                    crate::findall::folder_hits(&mut out, &m, dir, &open_paths);
                }
            }
            Ok(json!({"hits": out.hits, "files": out.files.len(), "truncated": out.truncated || out.capped, "skipped": out.skipped}))
        }

        // ---- find
        "search/start" => {
            let d = app.doc(p)?;
            let m = Matcher::parse(p.get("spec").unwrap_or(&Value::Null))?;
            if m.is_empty() {
                return Ok(json!({"job": null}));
            }
            let c = d.current();
            let total = c.count();
            let job = app.start_job(format!("doc:{}", d.id), c, m);
            Ok(json!({"job": job, "total_lines": total}))
        }
        "search/status" => {
            let j = app.job(p)?;
            Ok(json!({"count": j.count(), "occurrences": j.occurrences.load(Ordering::Relaxed), "scanned": j.scanned_lines.load(Ordering::Relaxed),
                      "total": j.total_lines, "done": j.done.load(Ordering::Acquire), "truncated": j.truncated.load(Ordering::Relaxed)}))
        }
        "search/step" => {
            let j = app.job(p)?;
            let from = p.get("from").and_then(|v| v.as_i64()).unwrap_or(-1);
            let dir = p.get("dir").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
            let t0 = Instant::now();
            loop {
                match j.step(from, dir) {
                    StepResult::Found { line, index, wrapped } => return Ok(json!({"line": line, "index": index, "wrapped": wrapped, "total": j.count()})),
                    StepResult::None => return Ok(json!({"none": true})),
                    StepResult::Pending => {
                        if t0.elapsed() > Duration::from_secs(3) {
                            return Ok(json!({"pending": true}));
                        }
                        std::thread::sleep(Duration::from_millis(15));
                    }
                }
            }
        }
        "search/ruler" => {
            let j = app.job(p)?;
            let b = (gu(p, "buckets")? as usize).clamp(1, 4096);
            Ok(json!({"counts": j.ruler(b)}))
        }
        "search/rank" => {
            let j = app.job(p)?;
            let line = p.get("line").and_then(|v| v.as_i64()).unwrap_or(0);
            Ok(json!({"rank": j.rank(line), "total": j.count()}))
        }

        // ---- editing
        "doc/replace" => {
            let d = app.doc(p)?;
            let spec = p.get("spec").unwrap_or(&Value::Null);
            let m = Matcher::parse(spec)?;
            if m.is_empty() {
                return bad("type something to find first");
            }
            let rep = gs(p, "replacement").unwrap_or("");
            let literal = !gb(spec, "regex").unwrap_or(false);
            let (lines, occ) = if gs(p, "scope") == Some("line") {
                let line = gu(p, "line")? as usize;
                let o = d.replace_line(line, &m, rep, literal)?;
                (if o > 0 { 1 } else { 0 }, o)
            } else {
                d.replace_all(&m, rep, literal)?
            };
            Ok(json!({"lines_changed": lines, "occurrences": occ, "info": info_json(&d.info())}))
        }
        "doc/format" => {
            let d = app.doc(p)?;
            // the Format button: a broken JSON or XML file is repaired first, and every guess is listed. Without `repair` such a file is an error.
            if gb(p, "repair") == Some(true) {
                let (changed, rep, notes) = d.tidy(indent_of(p))?;
                return Ok(json!({"changed": changed, "report": report_json(&rep), "notes": notes_json(&notes), "info": info_json(&d.info())}));
            }
            let changed = d.format(indent_of(p))?;
            Ok(json!({"changed": changed, "info": info_json(&d.info())}))
        }
        "doc/fix" => {
            let d = app.doc(p)?;
            let before = d.version();
            let rep = d.fix(indent_of(p))?;
            Ok(json!({"report": report_json(&rep), "changed": d.version() != before, "info": info_json(&d.info())}))
        }
        "doc/undo" => {
            let d = app.doc(p)?;
            Ok(json!({"ok": d.undo(), "info": info_json(&d.info())}))
        }
        "doc/redo" => {
            let d = app.doc(p)?;
            Ok(json!({"ok": d.redo(), "info": info_json(&d.info())}))
        }
        // rename the tab: an unsaved file only changes its name, a file on disk is renamed in its folder
        "recent/info" => {
            // size, age and a short preview for the files shown on the welcome screen
            let mut out = Vec::new();
            for v in p["paths"].as_array().map(|a| a.as_slice()).unwrap_or(&[]).iter().take(24) {
                let Some(path) = v.as_str() else { continue };
                let pb = PathBuf::from(path);
                match std::fs::metadata(&pb) {
                    Ok(m) if m.is_file() => {
                        let mut peek = String::new();
                        if p["peek"].as_bool().unwrap_or(false) {
                            use std::io::Read;
                            if let Ok(mut f) = std::fs::File::open(&pb) {
                                let mut buf = vec![0u8; 400];
                                let n = f.read(&mut buf).unwrap_or(0);
                                buf.truncate(n);
                                if !buf.contains(&0) {
                                    peek = String::from_utf8_lossy(&buf).lines().take(4).map(|l| l.chars().take(60).collect::<String>()).collect::<Vec<_>>().join("\n");
                                }
                            }
                        }
                        out.push(json!({"path": path, "exists": true, "size": m.len(), "peek": peek}));
                    }
                    _ => out.push(json!({"path": path, "exists": false})),
                }
            }
            Ok(json!({"files": out}))
        }
        "doc/rename" => {
            let d = app.doc(p)?;
            let name = gs(p, "name").unwrap_or("").trim().to_string();
            if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\', '\0']) || name.len() > 200 {
                return bad("type a file name such as notes.txt (no slashes)");
            }
            d.rename(&name)?;
            Ok(json!({"info": info_json(&d.info()), "path": d.path().map(|x| x.display().to_string()).unwrap_or_default()}))
        }

        "doc/save" => {
            let d = app.doc(p)?;
            let to = gs(p, "path").filter(|s| !s.trim().is_empty()).map(|s| expand(s.trim()));
            let path = d.save(to)?;
            Ok(json!({"path": path.display().to_string(), "info": info_json(&d.info())}))
        }
        "doc/close" => {
            if let Ok(id) = gu(p, "id") {
                app.tables.lock().unwrap().remove(&id);
                app.sites.lock().unwrap().remove(&id);
                app.views.lock().unwrap().remove(&id);
            }
            let id = gu(p, "id")?;
            app.docs.lock().unwrap().remove(&id);
            if let Some(j) = app.doc_jobs.lock().unwrap().remove(&format!("doc:{id}")) {
                if let Some(job) = app.jobs.lock().unwrap().remove(&j) {
                    job.cancel.store(true, Ordering::Relaxed);
                }
            }
            crate::plat::trim_memory();   // a closed big file frees its line index: hand that memory back to the system now
            Ok(json!({"ok": true}))
        }

        // ---- paste & compare: text typed or pasted in the page, never written to a file
        "text/format" => {
            let t = gs(p, "text").unwrap_or("");
            let (out, kind, fixed) = beautify_text(t.as_bytes(), indent_of(p))?;
            Ok(json!({"text": String::from_utf8_lossy(&out), "kind": kind, "fixed": fixed}))
        }
        "diff/text" => {
            let beautify = gb(p, "beautify").unwrap_or(false);
            let indent = indent_of(p);
            let mut notes: Vec<String> = Vec::new();
            let mut sides: Vec<Arc<Doc>> = Vec::new();
            for (k, label) in [("left", "left"), ("right", "right")] {
                let raw = gs(p, k).unwrap_or("").as_bytes().to_vec();
                let (data, kind) = if beautify {
                    match beautify_text(&raw, indent) {
                        Ok((o, kind, _)) => (o, kind),
                        Err(e) => {
                            notes.push(format!("{label}: {}", e.msg));
                            let head = raw.iter().copied().find(|b| !b.is_ascii_whitespace());
                            (raw, if matches!(head, Some(b'{') | Some(b'[')) { "json" } else if head == Some(b'<') { "xml" } else { "text" })
                        }
                    }
                } else {
                    let head = raw.iter().copied().find(|b| !b.is_ascii_whitespace());
                    (raw, if matches!(head, Some(b'{') | Some(b'[')) { "json" } else if head == Some(b'<') { "xml" } else { "text" })
                };
                let ext = match kind { "json" => "json", "xml" => "xml", _ => "txt" };
                let doc = Arc::new(Doc::untitled(app.id(), &format!("{label}.{ext}"), &data)?);
                app.docs.lock().unwrap().insert(doc.id, doc.clone());
                sides.push(doc);
            }
            let r = sides.pop().unwrap();
            let l = sides.pop().unwrap();
            let (sid, state) = app.new_diff(l, r);
            Ok(json!({"sid": sid, "state": state, "notes": notes}))
        }

        // ---- compare
        "diff/new" => {
            let l = app.resolve_side(p.get("left").unwrap_or(&Value::Null))?;
            let r = app.resolve_side(p.get("right").unwrap_or(&Value::Null))?;
            let (sid, state) = app.new_diff(l, r);
            Ok(json!({"sid": sid, "state": state}))
        }
        "diff/state" => {
            let s = app.sess(p)?;
            let mut s = s.lock().unwrap();
            s.sync();
            Ok(s.state())
        }
        "diff/rows" => {
            let s = app.sess(p)?;
            let m = matcher_from(p)?;
            let mut s = s.lock().unwrap();
            s.sync();
            let lc = s.left.current();
            let rc = s.right.current();
            let from = gu(p, "from")? as usize;
            let count = (gu(p, "count")? as usize).min(500);
            let end = (from + count).min(s.view.total());
            let side = side_of(p);
            let m2 = match p.get("spec2") {
                None | Some(Value::Null) => None,
                Some(v) => Some(Matcher::parse(v)?).filter(|m| !m.is_empty()),
            };
            let rows: Vec<Value> = (from..end).map(|r| s.row_json(r, &lc, &rc, m.as_ref(), side, m2.as_ref())).collect();
            Ok(json!({"rows": rows, "total": s.view.total(), "lver": s.lver, "rver": s.rver}))
        }
        "diff/nav" => {
            let s = app.sess(p)?;
            let mut s = s.lock().unwrap();
            s.sync();
            let row = p.get("row").and_then(|v| v.as_i64()).unwrap_or(-1);
            let dir = p.get("dir").and_then(|v| v.as_i64()).unwrap_or(1);
            let ch = &s.changes;
            if ch.is_empty() {
                return Ok(json!({"none": true}));
            }
            let (idx, wrapped) = if dir >= 0 {
                let i = ch.partition_point(|&c| (c as i64) <= row);
                if i < ch.len() { (i, false) } else { (0, true) }
            } else {
                let i = ch.partition_point(|&c| (c as i64) < row);
                if i > 0 { (i - 1, false) } else { (ch.len() - 1, true) }
            };
            Ok(json!({"row": ch[idx], "index": idx, "total": ch.len(), "wrapped": wrapped}))
        }
        "diff/rank" => {
            let s = app.sess(p)?;
            let s = s.lock().unwrap();
            let row = p.get("row").and_then(|v| v.as_i64()).unwrap_or(0);
            Ok(json!({"rank": s.changes.partition_point(|&c| (c as i64) <= row), "total": s.changes.len()}))
        }
        "diff/ruler" => {
            let s = app.sess(p)?;
            let mut s = s.lock().unwrap();
            s.sync();
            let b = (gu(p, "buckets")? as usize).clamp(1, 4096);
            Ok(json!({"cells": s.view.ruler(b)}))
        }
        "diff/opts" => {
            let s = app.sess(p)?;
            let mut s = s.lock().unwrap();
            if let Some(h) = gb(p, "hide_unchanged") {
                s.ctx = if h { Some(gu(p, "ctx").unwrap_or(3) as usize) } else { None };
            }
            if let Some(v) = gb(p, "ws") {
                s.ws = v;
            }
            if let Some(v) = gb(p, "case") {
                s.case = v;
            }
            if let Some(v) = gb(p, "mask") {
                s.mask = v;
            }
            s.recompute();
            Ok(s.state())
        }
        "diff/apply" => {
            let s = app.sess(p)?;
            let mut s = s.lock().unwrap();
            s.sync();
            let to_right = gs(p, "dir") == Some("right");
            s.apply_row(gu(p, "row")? as usize, to_right)?;
            Ok(s.state())
        }
        "diff/edit" => {
            // type over one line of one side (the cell the user double-clicked)
            let s = app.sess(p)?;
            let mut s = s.lock().unwrap();
            s.sync();
            let doc = if gs(p, "side") == Some("right") { s.right.clone() } else { s.left.clone() };
            let line = gu(p, "line")? as usize;
            let Some(text) = gs(p, "text") else { return bad("missing text") };
            let text = text.replace("\r\n", "\n").replace('\r', "\n");
            let cur = doc.current();
            if line == 0 || line > cur.count() {
                return bad("line out of range");
            }
            // the typed text may hold line breaks (Enter in the box): they become the file's own line ending
            let eol = cur.eol(line - 1).to_vec();
            let sep: &[u8] = if eol.is_empty() { b"\n" } else { &eol };
            let mut ins: Vec<u8> = Vec::new();
            for (k, part) in text.split('\n').enumerate() {
                if k > 0 {
                    ins.extend_from_slice(sep);
                }
                ins.extend_from_slice(part.as_bytes());
            }
            ins.extend_from_slice(&eol);
            doc.splice(line - 1, 1, &ins)?;
            s.undo.push(doc);   // a typed line change can be undone with Undo / Ctrl+Z like a copied one
            s.redo.clear();
            s.sync();
            Ok(s.state())
        }
        "diff/apply_hunk" => {
            let s = app.sess(p)?;
            let mut s = s.lock().unwrap();
            s.sync();
            let to_right = gs(p, "dir") == Some("right");
            s.apply_hunk(gu(p, "op")? as usize, to_right)?;
            Ok(s.state())
        }
        "diff/apply_all" => {
            let s = app.sess(p)?;
            let mut s = s.lock().unwrap();
            s.sync();
            s.apply_all(gs(p, "dir") == Some("right"))?;
            Ok(s.state())
        }
        "diff/undo" => {
            let s = app.sess(p)?;
            let mut s = s.lock().unwrap();
            s.sync();
            match s.undo.pop() {
                Some(d) => {
                    d.undo();
                    s.redo.push(d);
                    s.recompute();
                    Ok(s.state())
                }
                None => bad("nothing to undo here"),
            }
        }
        "diff/redo" => {
            let s = app.sess(p)?;
            let mut s = s.lock().unwrap();
            s.sync();
            match s.redo.pop() {
                Some(d) => {
                    d.redo();
                    s.undo.push(d);
                    s.recompute();
                    Ok(s.state())
                }
                None => bad("nothing to redo here"),
            }
        }
        "diff/find" => {
            let s = app.sess(p)?;
            let m = matcher_from(p)?;
            let Some(m) = m else { return Ok(json!({"none": true})) };
            let mut s = s.lock().unwrap();
            s.sync();
            let lc = s.left.current();
            let rc = s.right.current();
            let total = s.view.total();
            if total == 0 {
                return Ok(json!({"none": true}));
            }
            let from = p.get("row").and_then(|v| v.as_i64()).unwrap_or(-1);
            let dir = p.get("dir").and_then(|v| v.as_i64()).unwrap_or(1);
            let side = side_of(p);
            for step in 1..=total as i64 {
                let r = if dir >= 0 { (from + step).rem_euclid(total as i64) } else { (from - step).rem_euclid(total as i64) } as usize;
                let row = s.view.row(r);
                if row.kind == RowKind::Fold {
                    continue;
                }
                let hit = (side != 2 && row.left.is_some_and(|i| m.line_matches(lc.line(i)))) || (side != 1 && row.right.is_some_and(|i| m.line_matches(rc.line(i))));
                if hit {
                    let wrapped = if dir >= 0 { (r as i64) <= from } else { (r as i64) >= from };
                    // how many rows match in all, and which one this is (counting stops at 20,000)
                    let (mut n, mut k, mut cap) = (0usize, 0usize, false);
                    for q in 0..total {
                        let row = s.view.row(q);
                        if row.kind == RowKind::Fold {
                            continue;
                        }
                        if (side != 2 && row.left.is_some_and(|i| m.line_matches(lc.line(i)))) || (side != 1 && row.right.is_some_and(|i| m.line_matches(rc.line(i)))) {
                            n += 1;
                            if q <= r {
                                k = n;
                            }
                            if n >= 20000 {
                                cap = true;
                                break;
                            }
                        }
                    }
                    return Ok(json!({"row": r, "wrapped": wrapped, "n": n, "k": k, "cap": cap}));
                }
            }
            Ok(json!({"none": true}))
        }
        "diff/set_lines" => {
            // replace a run of lines of one side with new text (paste over a selection)
            let s = app.sess(p)?;
            let mut s = s.lock().unwrap();
            s.sync();
            let doc = if gs(p, "side") == Some("right") { s.right.clone() } else { s.left.clone() };
            let from = gu(p, "from")? as usize;
            let count = gu(p, "count")? as usize;
            let Some(text) = gs(p, "text") else { return bad("missing text") };
            let text = text.replace("\r\n", "\n").replace('\r', "\n");
            let cur = doc.current();
            if from == 0 || count == 0 || from - 1 + count > cur.count() {
                return bad("line range out of range");
            }
            let last_eol = cur.eol(from - 1 + count - 1).to_vec();
            let first_eol = cur.eol(from - 1).to_vec();
            let sep: Vec<u8> = if first_eol.is_empty() { b"\n".to_vec() } else { first_eol };
            let body = text.strip_suffix('\n').unwrap_or(&text);
            let mut ins: Vec<u8> = Vec::new();
            for (k, part) in body.split('\n').enumerate() {
                if k > 0 {
                    ins.extend_from_slice(&sep);
                }
                ins.extend_from_slice(part.as_bytes());
            }
            ins.extend_from_slice(&last_eol);
            doc.splice(from - 1, count, &ins)?;
            s.undo.push(doc);
            s.redo.clear();
            s.sync();
            Ok(s.state())
        }
        "diff/folds" => {
            // foldable blocks of each file, as rows of the comparison: first row, last row, closing text, and the file's own line number
            let s = app.sess(p)?;
            let mut s = s.lock().unwrap();
            s.sync();
            let total = s.view.total();
            let mut out = serde_json::Map::new();
            for (key, doc) in [("l", s.left.clone()), ("r", s.right.clone())] {
                let i = doc.info();
                let c = doc.current();
                let folds = fold_list(&i, &c);
                let (mut fs, mut fe, mut ft, mut fl) = (vec![], vec![], vec![], vec![]);
                if !folds.is_empty() {
                    let mut row_of = vec![u32::MAX; c.count()];
                    for r in 0..total {
                        let row = s.view.row(r);
                        if row.kind == RowKind::Fold {
                            continue;
                        }
                        if let Some(x) = if key == "l" { row.left } else { row.right } {
                            if x < row_of.len() {
                                row_of[x] = r as u32;
                            }
                        }
                    }
                    for f in &folds {
                        let (a, b) = (row_of[f.start], row_of[f.end]);
                        if a != u32::MAX && b != u32::MAX && b > a {
                            fs.push(a);
                            fe.push(b);
                            ft.push(f.tail.clone());
                            fl.push(f.start);
                        }
                    }
                }
                out.insert(key.to_string(), json!({"s": fs, "e": fe, "t": ft, "n": fl}));
            }
            Ok(Value::Object(out))
        }
        "diff/locate" => {
            // the row that shows line `line` (1-based) of one side: for jumping to a marker
            let s = app.sess(p)?;
            let mut s = s.lock().unwrap();
            s.sync();
            let line = gu(p, "line")? as usize;
            let left = gs(p, "side") != Some("right");
            let total = s.view.total();
            for r in 0..total {
                let row = s.view.row(r);
                if row.kind == RowKind::Fold {
                    continue;
                }
                let at = if left { row.left } else { row.right };
                if at == Some(line.wrapping_sub(1)) {
                    return Ok(json!({"row": r}));
                }
            }
            Ok(json!({"none": true}))
        }
        "diff/close" => {
            app.diffs.lock().unwrap().remove(&gu(p, "sid")?);
            Ok(json!({"ok": true}))
        }
        "quit" => {
            crate::service::clear_instance();
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_millis(200));
                std::process::exit(0);
            });
            Ok(json!({"ok": true}))
        }
        _ => Err(ApiError { status: 404, msg: format!("unknown API '{name}'") }),
    }
}

// ───────────────────────────── HTTP plumbing ─────────────────────────────

/// which side a compare search is limited to: 0 both, 1 left, 2 right
/// the foldable blocks of a document: brackets for JSON and code, tags for XML and HTML, indentation for Python and YAML. A plain text
/// file (or one without an ending) that holds JSON or XML counts as that; nothing for other files
fn fold_list(i: &DocInfo, c: &Copy) -> Vec<crate::folds::Fold> {
    let n = c.count();
    let lower = i.name.to_ascii_lowercase();
    let by_indent = matches!(i.kind, "text" | "code") && (lower.ends_with(".py") || lower.ends_with(".yaml") || lower.ends_with(".yml"));
    let html = [".html", ".htm", ".xhtml", ".vue"].iter().any(|e| lower.ends_with(e));
    let looks = if i.kind == "text" && !by_indent { crate::docs::looks_like(c.bytes()) } else { None };
    let by_tags = i.kind == "xml" || (i.kind == "code" && html) || looks == Some("xml");
    let by_brackets = matches!(i.kind, "json" | "code") || looks == Some("json");
    if n > 3_000_000 || !(by_indent || by_brackets || by_tags) {
        return vec![];
    }
    let get = |k: usize| c.line(k).to_vec();
    if by_tags { crate::folds::tags(n, get, html) } else if by_indent { crate::folds::indents(n, get) } else { crate::folds::brackets(n, get, i.kind == "code") }
}

fn side_of(p: &Value) -> u8 {
    match p.get("spec").and_then(|s| s.get("side")).and_then(|v| v.as_str()) {
        Some("left") => 1,
        Some("right") => 2,
        _ => 0,
    }
}

fn hdr(k: &str, v: &str) -> Header {
    Header::from_bytes(k.as_bytes(), v.as_bytes()).unwrap()
}

fn respond_json(req: tiny_http::Request, status: u16, v: &Value) {
    let body = v.to_string();
    let r = Response::from_string(body)
        .with_status_code(status)
        .with_header(hdr("Content-Type", "application/json; charset=utf-8"))
        .with_header(hdr("X-Content-Type-Options", "nosniff"))
        .with_header(hdr("Cache-Control", "no-store"));
    let _ = req.respond(r);
}

/// Compares two secrets without stopping at the first differing byte.
fn same_secret(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

fn header_value(req: &tiny_http::Request, name: &str) -> Option<String> {
    req.headers().iter().find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name)).map(|h| h.value.as_str().to_string())
}

fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let hex = |c: u8| (c as char).to_digit(16);
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn query_param(url: &str, key: &str) -> Option<String> {
    let q = url.split_once('?')?.1;
    q.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        if k == key { Some(v.to_string()) } else { None }
    })
}

/// a file dragged into the window: the browser cannot say where it came from, so it is sent here and copied into Kempt's own folder
fn handle_upload(app: &Arc<App>, mut req: tiny_http::Request, url: &str) {
    const MAX: u64 = 10 << 30;
    let Some(len) = req.body_length().map(|n| n as u64) else { return respond_json(req, 411, &json!({"error": "the file size is missing"})) };
    if len > MAX {
        return respond_json(req, 413, &json!({"error": "that file is larger than 10 GB"}));
    }
    let name = safe_name(&pct_decode(&query_param(url, "name").unwrap_or_default()));
    let dir = drops_dir().join(&random_token()[..16]);
    let path = dir.join(&name);
    let copied = (|| -> std::io::Result<u64> {
        std::fs::create_dir_all(&dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(drops_dir(), std::fs::Permissions::from_mode(0o700));
        }
        let mut f = std::fs::File::create_new(&path)?;
        std::io::copy(&mut req.as_reader().take(MAX), &mut f)
    })();
    match copied {
        Ok(n) if n == len => {}
        Ok(_) => {
            let _ = std::fs::remove_dir_all(&dir);
            return respond_json(req, 400, &json!({"error": "the file was cut short while it was copied"}));
        }
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            return respond_json(req, 500, &json!({"error": format!("cannot copy the file: {e}")}));
        }
    }
    match build_tabs(app, &[path], true) {
        Ok(tabs) => respond_json(req, 200, &json!({"tabs": tabs})),
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            respond_json(req, e.status, &json!({"error": e.msg}))
        }
    }
}

fn handle(app: &Arc<App>, mut req: tiny_http::Request) {
    // DNS-rebinding protection: only accept our own loopback host names
    let host_ok = header_value(&req, "Host").is_some_and(|h| h == format!("127.0.0.1:{}", app.port) || h == format!("localhost:{}", app.port));
    if !host_ok {
        return respond_json(req, 403, &json!({"error": "bad host"}));
    }
    let url = req.url().to_string();
    let path = url.split('?').next().unwrap_or("").to_string();

    if *req.method() == Method::Get && (path == "/" || path == "/index.html") {
        if !query_param(&url, "t").is_some_and(|t| same_secret(&t, &app.token)) {
            let r = Response::from_string("kempt: open the exact URL printed in the terminal (it contains the access token).").with_status_code(403);
            let _ = req.respond(r);
            return;
        }
        // embed the saved settings so the page starts in the right theme with no flash (`<` escaped: safe inside <script>)
        let state = app.store.get().to_string().replace('<', "\\u003c");
        let page = INDEX_HTML.replacen("/*@STATE@*/{}/*@END@*/", &state, 1).replace("@VERSION@", env!("CARGO_PKG_VERSION"));
        let r = Response::from_string(page)
            .with_header(hdr("Content-Type", "text/html; charset=utf-8"))
            .with_header(hdr("Cache-Control", "no-store"))
            .with_header(hdr("X-Frame-Options", "DENY"))
            .with_header(hdr("Referrer-Policy", "no-referrer"))
            .with_header(hdr("Content-Security-Policy", "default-src 'self'; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'; connect-src 'self'; img-src 'self' data:; font-src 'self' data:; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"))
            .with_header(hdr("X-Content-Type-Options", "nosniff"));
        let _ = req.respond(r);
        return;
    }

    if *req.method() == Method::Get && matches!(path.as_str(), "/favicon.svg" | "/favicon.png" | "/favicon.ico" | "/logo-dark.png" | "/logo-light.png") {
        // the tab icon: no token needed (browsers fetch it without one), nothing sensitive in it
        let r = if path == "/favicon.svg" {
            Response::from_data(FAVICON_SVG.as_bytes().to_vec()).with_header(hdr("Content-Type", "image/svg+xml"))
        } else if path == "/logo-light.png" {
            Response::from_data(LOGO_LIGHT.to_vec()).with_header(hdr("Content-Type", "image/png"))
        } else {
            Response::from_data(FAVICON_PNG.to_vec()).with_header(hdr("Content-Type", "image/png"))
        };
        let _ = req.respond(r.with_header(hdr("Cache-Control", "max-age=86400")).with_header(hdr("X-Content-Type-Options", "nosniff")));
        return;
    }

    if *req.method() == Method::Get && path == "/kempt-calendar.js" {
        // the calendar module: plain code, nothing private in it
        let r = Response::from_string(include_str!("../ui/kempt-calendar.js"))
            .with_header(hdr("Content-Type", "text/javascript; charset=utf-8"))
            .with_header(hdr("Cache-Control", "no-store"))
            .with_header(hdr("X-Content-Type-Options", "nosniff"));
        let _ = req.respond(r);
        return;
    }

    if *req.method() == Method::Get && path == "/kempt-pdf.js" {
        // the PDF tab's code: plain code, nothing private in it
        let r = Response::from_string(include_str!("../ui/kempt-pdf.js"))
            .with_header(hdr("Content-Type", "text/javascript; charset=utf-8"))
            .with_header(hdr("Cache-Control", "no-store"))
            .with_header(hdr("X-Content-Type-Options", "nosniff"));
        let _ = req.respond(r);
        return;
    }

    if *req.method() == Method::Get && path == "/kempt-calendar.js" {
        // the calendar module: plain code, nothing private in it
        let r = Response::from_string(include_str!("../ui/kempt-calendar.js"))
            .with_header(hdr("Content-Type", "text/javascript; charset=utf-8"))
            .with_header(hdr("Cache-Control", "no-store"))
            .with_header(hdr("X-Content-Type-Options", "nosniff"));
        let _ = req.respond(r);
        return;
    }

    if *req.method() == Method::Get && (path == "/pdf/lib.mjs" || path == "/pdf/worker.mjs") {
        // the page-drawing library for the PDF tab: plain code, nothing private in it (kept compressed inside the program)
        let body: &[u8] = if path == "/pdf/lib.mjs" { include_bytes!("../ui/pdf/lib.mjs.gz") } else { include_bytes!("../ui/pdf/worker.mjs.gz") };
        let r = Response::from_data(body.to_vec())
            .with_header(hdr("Content-Type", "text/javascript; charset=utf-8"))
            .with_header(hdr("Content-Encoding", "gzip"))
            .with_header(hdr("Cache-Control", "max-age=86400"))
            .with_header(hdr("X-Content-Type-Options", "nosniff"));
        let _ = req.respond(r);
        return;
    }

    if *req.method() == Method::Get && path == "/pdf/bytes" {
        // the working copy of an open PDF, for the PDF tab to draw (token required)
        if !query_param(&url, "t").is_some_and(|t| same_secret(&t, &app.token)) {
            return respond_json(req, 403, &json!({"error": "missing or wrong token"}));
        }
        let Some(b) = crate::pdf::bytes_of(&query_param(&url, "id").unwrap_or_default()) else { return respond_json(req, 404, &json!({"error": "not open"})) };
        let r = Response::from_data(b).with_header(hdr("Content-Type", "application/pdf")).with_header(hdr("Cache-Control", "no-store")).with_header(hdr("X-Content-Type-Options", "nosniff"));
        let _ = req.respond(r);
        return;
    }

    if *req.method() == Method::Get && path == "/media" {
        // a picture or PDF from disk, shown by the browser itself (token required; only these file types)
        if !query_param(&url, "t").is_some_and(|t| same_secret(&t, &app.token)) {
            return respond_json(req, 403, &json!({"error": "missing or wrong token"}));
        }
        let p = pct_decode(&query_param(&url, "path").unwrap_or_default());
        let pb = expand(p.trim());
        let ext = pb.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        let ct = match ext.as_str() {
            "png" => "image/png", "jpg" | "jpeg" => "image/jpeg", "gif" => "image/gif", "webp" => "image/webp", "bmp" => "image/bmp",
            "ico" => "image/x-icon", "svg" => "image/svg+xml", "avif" => "image/avif", "pdf" => "application/pdf",
            _ => return respond_json(req, 415, &json!({"error": "not a picture or PDF"})),
        };
        let Ok(f) = std::fs::File::open(&pb) else { return respond_json(req, 404, &json!({"error": "cannot open the file"})) };
        let mut r = Response::from_file(f)
            .with_header(hdr("Content-Type", ct))
            .with_header(hdr("Cache-Control", "no-store"))
            .with_header(hdr("X-Frame-Options", "SAMEORIGIN"))
            .with_header(hdr("X-Content-Type-Options", "nosniff"));
        if ext == "svg" {
            r = r.with_header(hdr("Content-Security-Policy", "default-src 'none'; style-src 'unsafe-inline'; sandbox"));
        }
        let _ = req.respond(r);
        return;
    }

    if *req.method() == Method::Get {
        if let Some(rest) = path.strip_prefix("/hf/") {
            return serve_html(app, req, rest);
        }
    }

    if *req.method() == Method::Get && path == "/ping" {
        let _ = req.respond(Response::from_string("kempt"));
        return;
    }
    let Some(name) = path.strip_prefix("/api/") else {
        return respond_json(req, 404, &json!({"error": "not found"}));
    };
    if *req.method() != Method::Post {
        return respond_json(req, 405, &json!({"error": "POST only"}));
    }
    if !header_value(&req, "X-Token").is_some_and(|t| same_secret(&t, &app.token)) {
        return respond_json(req, 403, &json!({"error": "missing or wrong token"}));
    }
    // only Kempt's own page (or a program, which sends no Origin) may call the API; a previewed HTML page never can
    if header_value(&req, "Origin").is_some_and(|o| o != format!("http://127.0.0.1:{}", app.port) && o != format!("http://localhost:{}", app.port)) {
        return respond_json(req, 403, &json!({"error": "not from Kempt's page"}));
    }
    if name == "upload" {
        return handle_upload(app, req, &url);
    }
    let mut body = String::new();
    if req.as_reader().take(12 << 20).read_to_string(&mut body).is_err() {
        return respond_json(req, 400, &json!({"error": "bad request body"}));
    }
    let params: Value = if body.trim().is_empty() { json!({}) } else { serde_json::from_str(&body).unwrap_or(Value::Null) };
    if params.is_null() {
        return respond_json(req, 400, &json!({"error": "invalid JSON body"}));
    }
    let name = name.to_string();
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| api(app, &name, &params)));
    match res {
        Ok(Ok(v)) => respond_json(req, 200, &v),
        Ok(Err(e)) => respond_json(req, e.status, &json!({"error": e.msg})),
        Err(_) => respond_json(req, 500, &json!({"error": "internal error (see the terminal)"})),
    }
}

/// Announces reminders from the program itself (desktop notification + sound), so they work with no browser open.
/// It sleeps until the next due time; saving a note wakes it. `n` marks an item as already announced.
fn reminder_loop(app: Arc<App>) {
    let now_ms = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    loop {
        let now = now_ms();
        let doc = app.notes.get();
        let mut due: Vec<(String, Value, String)> = vec![];
        let mut next: Option<i64> = None;
        for it in doc["items"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
            let (Some(id), Some(d)) = (it["id"].as_str(), it["due"].as_f64()) else { continue };
            if it["done"] == true || it["n"] == true {
                continue;
            }
            if (d as i64) <= now {
                due.push((id.to_string(), it["due"].clone(), it["t"].as_str().unwrap_or("").to_string()));
            } else {
                next = Some(next.map_or(d as i64, |n| n.min(d as i64)));
            }
        }
        if !due.is_empty() {
            let flagged = app.notes.modify(|m| {
                if let Some(a) = m.get_mut("items").and_then(Value::as_array_mut) {
                    for it in a.iter_mut() {
                        if due.iter().any(|(id, d, _)| it["id"].as_str() == Some(id) && it["due"] == *d) {
                            it["n"] = json!(true);
                        }
                    }
                }
            });
            if flagged.is_ok() {
                let body = if due.len() == 1 { due[0].2.clone() } else { format!("{} reminders: {}", due.len(), due.iter().take(3).map(|d| d.2.as_str()).collect::<Vec<_>>().join(", ")) };
                crate::service::notify("Kempt reminder", &body);
                if app.store.get()["sound"] != false {
                    crate::service::play_alert();
                }
            }
            continue;
        }
        let wait = next.map_or(30_000, |n| (n - now).clamp(1, 30_000)) as u64;
        let (m, c) = &app.wake;
        let g = m.lock().unwrap();
        let _ = c.wait_timeout(g, Duration::from_millis(wait));
    }
}

/// An HTML file shown rendered: its text (as typed, saved or not), the folder its links point into, and what it may do.
pub struct HtmlSite {
    dir: Option<PathBuf>,
    name: String,
    text: String,
    scripts: bool,
    web: bool,
}

fn web_mime(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "html" | "htm" | "xhtml" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" | "cjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json; charset=utf-8",
        "txt" | "md" | "csv" => "text/plain; charset=utf-8",
        "xml" => "application/xml",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "bmp" => "image/bmp",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "wasm" => "application/wasm",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    }
}

/// `/hf/<key>/<path>`: an HTML preview and the files next to it. The key is random per file and is not the access token, so the
/// page cannot reach Kempt's API. Everything is sent with a sandbox policy without same-origin: the page runs as an unknown origin,
/// cannot read Kempt's window, and loads from the web only when the person allowed that.
fn serve_html(app: &Arc<App>, req: tiny_http::Request, rest: &str) {
    let (key, file) = rest.split_once('/').unwrap_or((rest, ""));
    let file = pct_decode(file);
    let sites = app.sites.lock().unwrap();
    let Some((_, site)) = sites.values().find(|(k, _)| same_secret(k, key)) else {
        drop(sites);
        let _ = req.respond(Response::from_string("This preview has been closed.").with_status_code(404));
        return;
    };
    let src = if site.web { "'self' data: blob: https: http:" } else { "'self' data: blob:" };
    let script = if site.scripts { format!("{src} 'unsafe-inline' 'unsafe-eval'") } else { "'none'".to_string() };
    let sandbox = if site.scripts { "sandbox allow-scripts allow-modals allow-popups allow-popups-to-escape-sandbox allow-forms" } else { "sandbox allow-popups allow-popups-to-escape-sandbox" };
    let csp = format!(
        "default-src {src}; script-src {script}; style-src {src} 'unsafe-inline'; connect-src {}; worker-src {src}; form-action 'none'; base-uri 'self'; {sandbox}",
        if site.web { "'self' https: http: wss: ws:" } else { "'self'" }
    );
    let head = |r: Response<std::io::Cursor<Vec<u8>>>, ct: &str| {
        r.with_header(hdr("Content-Type", ct))
            .with_header(hdr("Content-Security-Policy", &csp))
            .with_header(hdr("Access-Control-Allow-Origin", "*"))
            .with_header(hdr("Cache-Control", "no-store"))
            .with_header(hdr("Referrer-Policy", "no-referrer"))
            .with_header(hdr("X-Content-Type-Options", "nosniff"))
    };
    if file.is_empty() || file == site.name {
        // the page itself, as typed; a small script keeps the scroll place across live updates (when scripts may run)
        let mut page = site.text.clone();
        if site.scripts {
            page.push_str("\n<script>(function(){try{var y=+(new URLSearchParams(location.search).get('kempt-y')||0);if(y)addEventListener('load',function(){scrollTo(0,y)});var t;addEventListener('scroll',function(){clearTimeout(t);t=setTimeout(function(){parent.postMessage({kemptScroll:scrollY},'*')},120)})}catch(e){}})();</script>\n");
        }
        drop(sites);
        let _ = req.respond(head(Response::from_data(page.into_bytes()), "text/html; charset=utf-8"));
        return;
    }
    // another file: only inside the page's own folder
    let found = site.dir.as_ref().and_then(|d| {
        let root = d.canonicalize().ok()?;
        let p = root.join(file.trim_start_matches('/')).canonicalize().ok()?;
        (p.starts_with(&root) && p.is_file()).then_some(p)
    });
    drop(sites);
    let Some(p) = found else {
        let _ = req.respond(Response::from_string("Not found next to this page.").with_status_code(404).with_header(hdr("Access-Control-Allow-Origin", "*")));
        return;
    };
    match std::fs::read(&p) {
        Ok(b) => {
            let _ = req.respond(head(Response::from_data(b), web_mime(&p.to_string_lossy())));
        }
        Err(_) => {
            let _ = req.respond(Response::from_string("Cannot read that file.").with_status_code(404));
        }
    }
}

fn random_token() -> String {
    let mut b = [0u8; 16];
    crate::plat::random_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub struct GuiOpts {
    pub files: Vec<PathBuf>,
    pub port: u16,
    pub no_open: bool,
    pub as_tabs: bool,
    pub background: bool,
    pub app_window: bool,
    pub view: Option<String>,
}

/// Start the server (blocking). Prints the URL; opens the browser unless `no_open`.
/// the tabs for files given to `kempt gui` (a spreadsheet workbook becomes one table tab per sheet; exactly two files are compared unless `as_tabs`)
fn build_tabs(app: &Arc<App>, files: &[PathBuf], as_tabs: bool) -> std::result::Result<Vec<Value>, ApiError> {
    let is_book = |f: &std::path::Path| {
        let l = f.display().to_string().to_ascii_lowercase();
        [".xlsx", ".xlsm", ".xltx", ".xltm", ".xlsb"].iter().any(|e| l.ends_with(e))
    };
    // launches that arrive together must not each open (and index) the same big file: one at a time, the later ones find it already open
    static OPEN_ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = OPEN_ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut opened: Vec<Arc<Doc>> = Vec::new();
    let mut tabs = Vec::new();
    let any_book = files.iter().any(|f| is_book(f));
    for f in files {
        let lower = f.display().to_string().to_ascii_lowercase();
        if crate::office::is_office(&lower) {
            // Word, OpenDocument and PowerPoint files: their text, as the Open dialog shows it (not the raw zip bytes)
            let r = app.open_office(&f.display().to_string())?;
            tabs.push(json!({"kind": "doc", "info": r["info"], "minified": false}));
        } else if [".pdf", ".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp", ".ico", ".svg", ".avif"].iter().any(|e| lower.ends_with(e)) {
            // pictures and PDFs have their own viewer tab
            tabs.push(json!({"kind": "media", "path": f.display().to_string()}));
        } else if is_book(f) {
            let r = app.open_book(&f.display().to_string())?;
            tabs.push(json!({"kind": "doc", "info": r["info"], "minified": false}));
            for i in r["also"].as_array().cloned().unwrap_or_default() {
                tabs.push(json!({"kind": "doc", "info": i, "minified": false}));
            }
        } else {
            // already open and unedited: reuse it (no second read of a multi-GB file, no duplicate tab)
            let same = app.docs.lock().unwrap().values().find(|d| d.version() <= 1 && d.path().is_some_and(|p| p == *f)).cloned();
            if let Some(d) = same {
                tabs.push(json!({"kind": "doc", "info": info_json(&d.info()), "minified": looks_minified(&d.info()), "reuse": true}));
            } else {
                opened.push(app.open_path(&f.display().to_string())?);
            }
        }
    }
    if opened.len() == 2 && !as_tabs && !any_book && tabs.is_empty() {
        let (sid, state) = app.new_diff(opened[0].clone(), opened[1].clone());
        tabs.push(json!({"kind": "diff", "sid": sid, "state": state}));
    } else {
        for d in &opened {
            let i = d.info();
            tabs.push(json!({"kind": "doc", "info": info_json(&i), "minified": looks_minified(&i)}));
        }
    }
    Ok(tabs)
}

/// a line for the terminal that never stops Kempt when nobody can read it (a key shortcut's output closed, or a full disk)
macro_rules! out_line { ($($t:tt)*) => {{ use std::io::Write as _; let _ = writeln!(std::io::stdout(), $($t)*); }} }
macro_rules! err_line { ($($t:tt)*) => {{ use std::io::Write as _; let _ = writeln!(std::io::stderr(), $($t)*); }} }

pub fn run(o: GuiOpts) -> Result<()> {
    // one Kempt per user: a second `kempt gui` just opens the running one (with the files you gave)
    if let Some(i) = crate::service::running_instance() {
        if !o.background {
            let abs: Vec<String> = o.files.iter().map(|f| crate::plat::canonical(f).unwrap_or_else(|_| f.clone()).display().to_string()).collect();
            if !o.no_open && (!abs.is_empty() || o.view.is_some()) {
                match crate::service::hand_over(&i, &abs, o.as_tabs, o.view.as_deref(), false) {
                    Ok(()) => {
                        crate::service::log_launch(&format!("handed over to the open window: {}", abs.join(" ")));
                        crate::service::raise_window();
                        out_line!("Kempt is already open; added to it.");
                        return Ok(());
                    }
                    Err(why) => {
                        let own = o.app_window || crate::server::own_window_pref();
                        // Kempt's own window that is minimised or behind other windows still gets the file as a new tab, and comes forward:
                        // everything opens in the one window that is open, nothing is closed or moved
                        if own && crate::service::hand_over(&i, &abs, o.as_tabs, o.view.as_deref(), true).is_ok() {
                            crate::service::log_launch(&format!("handed over to the hidden window: {}", abs.join(" ")));
                            crate::service::raise_window();
                            out_line!("Kempt is already open; added to it.");
                            return Ok(());
                        }
                        // No window is listening yet. Several launches can arrive together while the browser is still starting, so exactly one
                        // of them (claim_opening) opens the tab; all of them then wait for it to load and hand their file to it.
                        let first = crate::service::claim_opening();
                        if first {
                            let mut url = format!("http://127.0.0.1:{}/?t={}", i.port, i.token);
                            if let Some(v) = &o.view {
                                url.push_str(&format!("&view={v}"));
                            }
                            crate::service::log_launch(&format!("no window yet ({why}); opened a browser tab and waiting to hand over: {}", abs.join(" ")));
                            crate::service::retire_hidden(&i);
                            crate::service::open_ui(&url, own);
                        }
                        if first || crate::service::opening_recently() {
                            for _ in 0..75 {
                                std::thread::sleep(std::time::Duration::from_millis(200));
                                if crate::service::hand_over(&i, &abs, o.as_tabs, o.view.as_deref(), true).is_ok() {
                                    crate::service::log_launch(&format!("handed over after waiting for the new tab to load: {}", abs.join(" ")));
                                    crate::service::raise_window();
                                    out_line!("Kempt is already open; added to it.");
                                    return Ok(());
                                }
                            }
                        }
                        crate::service::log_launch(&format!("the new tab never answered; opening one with the file in its address: {}", abs.join(" ")));
                        err_line!("Could not add to the open Kempt window: {why}. Opening a new browser tab instead.")
                    }
                }
            }
            // started again with nothing to open (the Apps menu): bring the window that is already open to the front instead of opening
            // another tab. Only when no window can be found is a fresh tab opened (which comes to the front by itself).
            let found = if !o.no_open && abs.is_empty() && o.view.is_none() {
                match crate::service::hand_over(&i, &[], o.as_tabs, None, true) {
                    Ok(()) => true,
                    Err(why) => { crate::service::log_launch(&format!("no open Kempt tab answered ({why}); opening a new one")); false }
                }
            } else { false };
            if found {   // any=true: a browser window that is fully covered counts as hidden, but it is still the one to bring forward
                use crate::service::Raise;
                match crate::service::raise_until(800) {   // the tab already has its title, so a long wait only slows the Kempt-behind-another-tab case
                    Raise::Raised | Raise::Found => {
                        out_line!("Kempt is already open; brought it to the front.");
                        return Ok(());
                    }
                    Raise::NoTools => {
                        out_line!("Kempt is already open. (Install wmctrl, with: sudo apt install wmctrl, and Kempt can bring its window to the front.)");
                        return Ok(());
                    }
                    Raise::NotFound => {
                        // the Kempt tab is not the one showing in its browser window (or the tab was just closed): open a fresh tab, which
                        // comes to the front, and retire the old ones so only one stays. No key presses are ever sent to the browser: stepping
                        // through its tabs looking for Kempt made the whole window flick through every tab.
                        crate::service::log_launch("no Kempt window found to raise; opening a new tab");
                        crate::service::retire_hidden(&i);
                    }
                }
            }
            let mut url = format!("http://127.0.0.1:{}/?t={}", i.port, i.token);
            for f in &o.files {
                let abs = crate::plat::canonical(f).unwrap_or_else(|_| f.clone());
                url.push_str(&format!("&open={}", crate::service::pct(&abs.display().to_string())));
            }
            if let Some(v) = &o.view {
                url.push_str(&format!("&view={v}"));
            }
            out_line!("Kempt is already running; opening it.");
            if o.no_open {
                out_line!("{url}");
            }
            if !o.no_open {
                let own = o.app_window || crate::server::own_window_pref();
                crate::service::open_ui(&url, own);
                let _ = crate::service::raise_until(6000);   // a browser that was just started needs a moment before its window exists
            }
        }
        return Ok(());
    }
    // "Keep the same address between runs" (Settings, on by default): reuse the last port and token when the port is free, so links in the
    // browser history and bookmarks still work after Kempt was restarted. Not used with an explicit --port.
    let stable = o.port == 0 && crate::state::Store::new().get()["stableAddr"] != false;
    let saved = if stable { crate::service::read_address() } else { None };
    if !stable {
        crate::service::forget_address();
    }
    let server = match &saved {
        Some((p, _)) => Server::http(("127.0.0.1", *p)).or_else(|_| Server::http(("127.0.0.1", 0u16))),
        None => Server::http(("127.0.0.1", o.port)),
    }
    .map_err(|e| anyhow::anyhow!("cannot start the server: {e}"))?;
    let port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(o.port);
    // the same address again: a Kempt tab that was open before the restart finds this server by itself
    let reused = saved.as_ref().is_some_and(|(p, _)| *p == port);
    let token = saved.map(|(_, t)| t).unwrap_or_else(random_token);
    if stable {
        crate::service::write_address(port, &token);
    }
    let app = Arc::new(App {
        token,
        port,
        next: AtomicU64::new(1),
        docs: Mutex::new(HashMap::new()),
        jobs: Mutex::new(HashMap::new()),
        doc_jobs: Mutex::new(HashMap::new()),
        diffs: Mutex::new(HashMap::new()),
        startup: Mutex::new(vec![]),
        tables: Mutex::new(HashMap::new()),
        store: crate::state::Store::new(),
        notes: crate::state::Store::notes(),
        calendar: crate::state::Store::calendar(),
        clip: Arc::new(crate::state::Store::clip()),
        wake: (Mutex::new(false), std::sync::Condvar::new()),
        own_window: o.app_window || crate::server::own_window_pref(),
        inbox: (Mutex::new(Vec::new()), std::sync::Condvar::new()),
        pollers: AtomicUsize::new(0),
        seen: Mutex::new(HashMap::new()),
        retire_at: AtomicU64::new(0),
        pages: Mutex::new(HashMap::new()),
        shots: Mutex::new(Vec::new()),
        sites: Mutex::new(HashMap::new()),
        views: Mutex::new(HashMap::new()),
    });
    // GNOME: Kempt's screenshot and clipboard keys, set once and kept pointing at this program (see desk::auto)
    std::thread::spawn(|| crate::desk::auto(&crate::state::Store::new()));
    clean_drops();

    // files given on the command line (a spreadsheet workbook becomes one table tab per sheet)
    let tabs = build_tabs(&app, &o.files, o.as_tabs).map_err(|e| anyhow::anyhow!("{}", e.msg))?;
    *app.startup.lock().unwrap() = tabs;

    let url = format!("http://127.0.0.1:{port}/?t={}", app.token);
    crate::service::note_previous_exit();
    crate::service::write_instance(port, &app.token);
    if !o.background {
        println!("kempt GUI is running:\n\n    {url}\n");
        println!("Press Ctrl+C to stop.  (Remote machine? forward the port: ssh -L {port}:127.0.0.1:{port} <host>)");
        crate::plat::detach_own_console();
        if !o.no_open {
            // Kempt was restarted while a tab was open: that tab reconnects within a few seconds (same address), so give it a moment
            // before opening another one beside it. Nothing came back (browser closed, tab discarded): open the tab as usual.
            let wait_old = reused && o.view.is_none() && crate::service::tabs_may_return();
            if wait_old {
                crate::service::mark_opening();
            }
            let (a, u, own) = (app.clone(), o.view.as_ref().map_or(url.clone(), |v| format!("{url}&view={v}")), app.own_window);
            std::thread::spawn(move || {
                if wait_old {
                    let came_back = (0..40).any(|_| {
                        std::thread::sleep(std::time::Duration::from_millis(100));
                        a.pages.lock().unwrap().values().any(|v| v.0 > Instant::now())
                    });
                    if came_back {
                        crate::service::log_launch("restarted: the Kempt tab that was open reconnected, so no new tab was opened");
                        let _ = crate::service::raise_until(2500);
                        return;
                    }
                    crate::service::log_launch("restarted: no open Kempt tab came back; opening a new one");
                }
                crate::service::open_ui(&u, own);
                if own {
                    // Kempt's own window is a trick some browsers do not support (a guest profile, a browser that ignores the flag): when
                    // no page has connected after 12 seconds, open the address in the default browser as a plain tab
                    let (a2, u2) = (a.clone(), u.clone());
                    std::thread::spawn(move || {
                        let loaded = (0..120).any(|_| {
                            std::thread::sleep(std::time::Duration::from_millis(100));
                            a2.pages.lock().unwrap().values().any(|v| v.0 > Instant::now())
                        });
                        if !loaded {
                            crate::service::log_launch("the Kempt window did not load the page; opening it in the default browser");
                            crate::plat::open_browser(&u2);
                        }
                    });
                }
                let _ = crate::service::raise_until(6000);
            });
        }
    }
    {
        let a = app.clone();
        std::thread::spawn(move || reminder_loop(a));
    }
    {   // every window closed (and none came back within about 6 s, so a reload does not count): the vault locks, and asks for the master password again
        let a = app.clone();
        std::thread::spawn(move || {
            let (mut had, mut empty) = (false, 0u32);
            loop {
                std::thread::sleep(Duration::from_secs(3));
                let open = a.pages.lock().map(|g| g.values().any(|v| v.0 > Instant::now())).unwrap_or(true);
                if open {
                    had = true;
                    empty = 0;
                } else if had {
                    empty += 1;
                    if empty >= 2 {
                        crate::vault::lock();
                        had = false;
                    }
                }
            }
        });
    }
    crate::clip::start(app.clip.clone());
    if std::env::var_os("KEMPT_NO_TRAY").is_none() {
        let a = app.clone();
        let page_open = Box::new(move || a.pages.lock().map(|g| g.values().any(|v| v.0 > Instant::now())).unwrap_or(true));
        crate::service::start_tray(url.clone(), app.own_window, app.clip.clone(), page_open);
    }

    let server = Arc::new(server);
    let mut handles = Vec::new();
    for _ in 0..8 {
        let s = server.clone();
        let a = app.clone();
        handles.push(std::thread::spawn(move || {
            for req in s.incoming_requests() {
                handle(&a, req);
            }
        }));
    }
    for h in handles {
        let _ = h.join();
    }
    Ok(())
}

/// `kempt shot`: grab the screen, let the person pick an area or a window, then open it in Kempt's picture editor. Meant for the tray
/// and for a key shortcut such as Print. Starts Kempt in the background first if it is not running.
/// A problem in `kempt shot` / `kempt clip`. These usually run from a key shortcut or the tray, where nobody sees the terminal, so
/// it also goes to the launch log and to a desktop notification.
fn shortcut_problem(what: &str, msg: &str) {
    use std::io::{IsTerminal, Write};
    let _ = writeln!(std::io::stderr(), "{msg}");
    crate::service::log_launch(&format!("kempt {what}: {msg}"));
    if !std::io::stderr().is_terminal() {
        crate::service::notify(&format!("Kempt {what}"), msg);
    }
}

pub fn shot_command(out: Option<PathBuf>, screen: Option<String>, list: bool, edit: bool) -> Result<i32> {
    let r = shot_inner(out, screen, list, edit);
    if let Err(e) = &r {
        shortcut_problem("screenshot", &format!("{e:#}"));
    }
    r
}

fn shot_inner(out: Option<PathBuf>, screen: Option<String>, list: bool, edit: bool) -> Result<i32> {
    if list {
        match crate::shot::screens() {
            Ok(v) => {
                for (i, (r, primary)) in v.iter().enumerate() {
                    println!("{}: {} x {} at {},{}{}", i + 1, r.w, r.h, r.x, r.y, if *primary { "  (primary)" } else { "" });
                }
                return Ok(0);
            }
            Err(e) => {
                eprintln!("{e}");
                return Ok(1);
            }
        }
    }
    let pick = match screen.as_deref().map(crate::shot::Pick::parse) {
        None => crate::shot::Pick::Choose,
        Some(Ok(p)) => p,
        Some(Err(e)) => {
            eprintln!("{e}");
            return Ok(2);
        }
    };
    let sh = match crate::shot::take(pick) {
        crate::shot::Outcome::Taken(s) => s,
        crate::shot::Outcome::Cancelled => return Ok(0),
        crate::shot::Outcome::Unsupported(why) => {
            shortcut_problem("screenshot", &format!("{why}\nOpen Kempt and press the camera button to use the browser's screen picker instead."));
            return Ok(1);
        }
    };
    crate::service::log_launch(&format!("kempt shot: took {} x {}", sh.width, sh.height));
    if let Some(f) = out {
        std::fs::write(&f, &sh.png)?;
        println!("saved {} ({} x {})", f.display(), sh.width, sh.height);
        return Ok(0);
    }
    let prefs = crate::state::Store::new().get();
    // `kempt shot --edit` opens the editor at once; plain `kempt shot` copies and/or saves, and the notice offers Edit
    let mode = match prefs["shotAfter"].as_str() { Some(m @ ("save" | "both")) => m.to_string(), _ => "copy".to_string() };
    if !edit && !shot_finish_quietly(&sh.png, &mode, prefs["shotDir"].as_str().unwrap_or("")) {
        return Ok(0);
    }
    let i = ensure_running()?;
    crate::service::log_launch(&format!("kempt shot: handing the picture to Kempt on port {}", i.port));
    let id = crate::service::call(&i, "shot/put", &json!({"png": crate::shot::b64(&sh.png)}))?["id"]
        .as_u64().ok_or_else(|| anyhow::anyhow!("the running Kempt did not take the screenshot (an older version? quit it with: pkill -x kempt)"))?;
    run(GuiOpts { files: vec![], port: 0, no_open: false, as_tabs: false, background: false, app_window: false, view: Some(format!("shot:{id}")) })?;
    Ok(0)
}

/// Copy and/or save the screenshot without opening Kempt. Returns true when the editor should open after all:
/// the person clicked Edit on the notice, or neither the copy nor the save worked (so the picture is not lost).
fn shot_finish_quietly(png: &[u8], mode: &str, dir: &str) -> bool {
    let (copy, save) = (matches!(mode, "copy" | "both"), matches!(mode, "save" | "both"));
    let mut done: Vec<String> = vec![];
    let mut why: Vec<String> = vec![];
    if copy {
        match crate::clip::write_image(png) {
            Ok(()) => done.push("copied".into()),
            Err(e) => why.push(e),
        }
    }
    let mut at = String::new();
    if save {
        match shot_save(png, dir) {
            Ok(p) => {
                at = p;
                done.push("saved".into());
            }
            Err(e) => why.push(e),
        }
    }
    if done.is_empty() {
        shortcut_problem("screenshot", &format!("{} Opening the editor instead.", why.join(" ")));
        return true;
    }
    if !why.is_empty() {
        crate::service::log_launch(&format!("kempt shot: {}", why.join(" ")));
    }
    let title = format!("Screenshot {}", done.join(" and "));
    let body = if at.is_empty() { "Click Edit to change it.".to_string() } else { at };
    crate::service::notify_edit(&title, &body)
}

fn shot_save(png: &[u8], dir: &str) -> Result<String, String> {
    let d = if dir.trim().is_empty() {
        crate::plat::home_dir().join("Pictures").join("Screenshots")
    } else if let Some(rest) = dir.trim().strip_prefix("~/") {
        crate::plat::home_dir().join(rest)
    } else {
        PathBuf::from(dir.trim())
    };
    std::fs::create_dir_all(&d).map_err(|e| format!("Could not make the folder {}: {e}.", d.display()))?;
    let stamp = std::process::Command::new("date").arg("+%Y-%m-%d_%H-%M-%S").output().ok().and_then(|o| String::from_utf8(o.stdout).ok()).map(|s| s.trim().to_string()).filter(|s| s.len() == 19).unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|t| t.as_secs().to_string()).unwrap_or_default());
    let mut f = d.join(format!("kempt-{stamp}.png"));
    let mut n = 2;
    while f.exists() {
        f = d.join(format!("kempt-{stamp}-{n}.png"));
        n += 1;
    }
    std::fs::write(&f, png).map_err(|e| format!("Could not save to {}: {e}.", f.display()))?;
    Ok(f.display().to_string())
}

/// the running Kempt, started in the background first if needed
fn ensure_running() -> Result<crate::service::Instance> {
    let mut inst = crate::service::running_instance();
    if inst.is_none() {
        crate::service::spawn_detached()?;
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(100));
            inst = crate::service::running_instance();
            if inst.is_some() {
                break;
            }
        }
    }
    inst.ok_or_else(|| anyhow::anyhow!("Kempt did not start in the background within 10 seconds (see the launch log: kempt doctor)"))
}


/// `kempt vault`: the vault in a small window at the mouse. Picking a login types it into the app you were in (X11).
pub fn vault_command() -> Result<i32> {
    let r = (|| -> Result<i32> {
        let i = ensure_running()?;
        let (target, x, y, sw, sh) = crate::clip::where_you_are().unwrap_or((0, 200, 200, 1920, 1080));
        crate::service::call(&i, "vault/arm", &json!({"target": target}))?;
        let (w, h) = (440, 470);
        let (px, py) = ((x - w / 2).clamp(0, (sw - w).max(0)), (y - 40).clamp(0, (sh - h).max(0)));
        let url = format!("http://127.0.0.1:{}/?t={}&popup=vault", i.port, i.token);
        if !crate::service::open_popup(&url, px, py, w, h) {
            run(GuiOpts { files: vec![], port: 0, no_open: false, as_tabs: false, background: false, app_window: false, view: Some("vault".into()) })?;
        }
        Ok(0)
    })();
    if let Err(e) = &r {
        shortcut_problem("vault", &format!("{e:#}"));
    }
    r
}

/// `kempt clip`: the clipboard history in a small window at the mouse. Picking an entry copies it, closes the window and
/// pastes it into the app you were in (X11; elsewhere press Ctrl+V yourself). Bind it to a key (Settings → General).
pub fn clip_command(no_paste: bool) -> Result<i32> {
    let r = clip_inner(no_paste);
    if let Err(e) = &r {
        shortcut_problem("clipboard", &format!("{e:#}"));
    }
    r
}

fn clip_inner(no_paste: bool) -> Result<i32> {
    let i = ensure_running()?;
    let (target, x, y, sw, sh) = crate::clip::where_you_are().unwrap_or((0, 200, 200, 1920, 1080));
    crate::service::call(&i, "clip/arm", &json!({"target": target, "paste": !no_paste && target != 0}))?;
    let (mut w, mut h) = (460, 560);
    // next to the pointer, kept on the screen
    let (mut px, mut py) = ((x - w / 2).clamp(0, (sw - w).max(0)), (y - 40).clamp(0, (sh - h).max(0)));
    // where you left the window last time, at that size, if that place is still on a screen (a monitor may be gone)
    let b = &crate::state::Store::new().get()["clipWin"];
    if let (Some(bx), Some(by), Some(bw), Some(bh)) = (b["x"].as_i64(), b["y"].as_i64(), b["w"].as_i64(), b["h"].as_i64()) {
        let (bx, by, bw, bh) = (bx as i32, by as i32, bw.clamp(300, 2000) as i32, bh.clamp(260, 2000) as i32);
        let (cx, cy) = (bx + bw / 2, by + 30);
        let on_screen = match crate::shot::screens() {
            Ok(v) if !v.is_empty() => v.iter().any(|(r, _)| cx >= r.x && cx < r.x + r.w && cy >= r.y && cy < r.y + r.h),
            _ => cx >= 0 && cx < sw && cy >= 0 && cy < sh,
        };
        if on_screen {
            (px, py, w, h) = (bx, by, bw, bh);
        }
    }
    let url = format!("http://127.0.0.1:{}/?t={}&popup=clip", i.port, i.token);
    if !crate::service::open_popup(&url, px, py, w, h) {
        // no Chrome-type browser: the clipboard opens in Kempt's own window instead
        run(GuiOpts { files: vec![], port: 0, no_open: false, as_tabs: false, background: false, app_window: false, view: Some("clip".into()) })?;
    }
    Ok(0)
}
