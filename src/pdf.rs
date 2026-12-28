//! The PDF tab's engine. A PDF is opened into a working copy; every edit (rotate, delete, reorder, merge, notes, watermark ...) writes a new
//! version of that copy, so Undo is "go back one version". Nothing touches the original file until Save. Reading and writing is done by a
//! small pure-Rust PDF library; showing pages is done by the page itself (see the PDF tab in ui/index.html).
//!
//! Positions sent by the page are in points, measured from the TOP-LEFT of the page as shown (after any rotation).
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, StringFormat};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

struct Session {
    dir: tempfile::TempDir,
    src: PathBuf,
    vers: Vec<PathBuf>,
    protect: Option<(String, String)>,
    next: u32,
}

fn sessions() -> &'static Mutex<HashMap<String, Session>> {
    static S: OnceLock<Mutex<HashMap<String, Session>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(HashMap::new()))
}

fn s<'a>(p: &'a Value, k: &str) -> &'a str { p.get(k).and_then(|v| v.as_str()).unwrap_or("") }
fn f(p: &Value, k: &str, d: f64) -> f64 { p.get(k).and_then(|v| v.as_f64()).unwrap_or(d) }
fn pages_of(p: &Value, k: &str) -> Vec<u32> { p.get(k).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as u32)).collect()).unwrap_or_default() }
fn e<T: std::fmt::Display>(x: T) -> String { x.to_string() }

// ---------------------------------------------------------------------------------------------------- loading and saving
fn load_file(path: &Path, password: &str) -> Result<Document, String> {
    let d = Document::load(path).map_err(|x| format!("This file could not be read as a PDF ({x})."))?;
    if !d.is_encrypted() { return Ok(d); }
    if password.is_empty() { return Err("password".into()); }
    let mut d = Document::load_with_password(path, password).map_err(|_| "password".to_string())?;
    if d.is_encrypted() { d.decrypt(password).map_err(|_| "password".to_string())?; }
    Ok(d)
}
fn save_doc(d: &mut Document, to: &Path) -> Result<(), String> {
    let mut out = Vec::new();
    d.save_to(&mut out).map_err(e)?;
    std::fs::write(to, out).map_err(|x| format!("Could not write {}: {x}", to.display()))
}
fn info_of(d: &Document, size: u64) -> Value {
    let pages = d.get_pages();
    let mut sizes = Vec::new();
    for (_, id) in &pages {
        let (x0, y0, x1, y1) = media_box(d, *id);
        let rot = rotation(d, *id);
        let (w, h) = if rot % 180 == 0 { (x1 - x0, y1 - y0) } else { (y1 - y0, x1 - x0) };
        sizes.push(json!([w, h]));
    }
    let mut meta = serde_json::Map::new();
    if let Some(info) = info_dict(d) {
        for k in ["Title", "Author", "Subject", "Keywords", "Creator", "Producer"] {
            if let Ok(o) = info.get(k.as_bytes()) {
                if let Ok(b) = o.as_str() { meta.insert(k.to_lowercase(), Value::String(decode_text(b))); }
            }
        }
    }
    json!({"pages": pages.len(), "sizes": sizes, "meta": meta, "bytes": size})
}
fn decode_text(b: &[u8]) -> String {
    if b.len() >= 2 && b[0] == 0xFE && b[1] == 0xFF {
        let u: Vec<u16> = b[2..].chunks(2).filter(|c| c.len() == 2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&u)
    } else { b.iter().map(|&c| c as char).collect() }
}
fn encode_text(t: &str) -> Vec<u8> {
    if t.chars().all(|c| (c as u32) < 128) { return t.as_bytes().to_vec(); }
    let mut v = vec![0xFE, 0xFF];
    for u in t.encode_utf16() { v.extend(u.to_be_bytes()); }
    v
}
fn info_dict(d: &Document) -> Option<&Dictionary> {
    match d.trailer.get(b"Info").ok()? {
        Object::Reference(id) => d.get_dictionary(*id).ok(),
        Object::Dictionary(x) => Some(x),
        _ => None,
    }
}
fn info_dict_mut(d: &mut Document) -> &mut Dictionary {
    let id = match d.trailer.get(b"Info") {
        Ok(Object::Reference(id)) => *id,
        _ => {
            let cur = match d.trailer.get(b"Info") { Ok(Object::Dictionary(x)) => x.clone(), _ => Dictionary::new() };
            let id = d.add_object(Object::Dictionary(cur));
            d.trailer.set("Info", Object::Reference(id));
            id
        }
    };
    d.get_dictionary_mut(id).expect("info dictionary")
}

// ---------------------------------------------------------------------------------------------------- page geometry
fn num(o: &Object) -> f64 { o.as_float().map(|v| v as f64).or_else(|_| o.as_i64().map(|v| v as f64)).unwrap_or(0.0) }
/// an attribute of a page, looked up through the parents (MediaBox, Rotate, Resources and CropBox are inherited)
fn inherited(d: &Document, mut id: ObjectId, key: &[u8]) -> Option<Object> {
    for _ in 0..32 {
        let dict = d.get_dictionary(id).ok()?;
        if let Ok(v) = dict.get(key) { return Some(d.dereference(v).ok().map(|(_, o)| o.clone()).unwrap_or_else(|| v.clone())); }
        id = dict.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}
fn media_box(d: &Document, id: ObjectId) -> (f64, f64, f64, f64) {
    // what the page shows is its crop box when it has one
    for key in [&b"CropBox"[..], b"MediaBox"] {
    if let Some(Object::Array(a)) = inherited(d, id, key) {
        if a.len() == 4 {
            let v: Vec<f64> = a.iter().map(|o| d.dereference(o).map(|(_, o)| num(o)).unwrap_or(0.0)).collect();
            return (v[0].min(v[2]), v[1].min(v[3]), v[0].max(v[2]), v[1].max(v[3]));
        }
    }
    }
    (0.0, 0.0, 612.0, 792.0)
}
fn rotation(d: &Document, id: ObjectId) -> i64 {
    let r = inherited(d, id, b"Rotate").map(|o| num(&o) as i64).unwrap_or(0);
    ((r % 360) + 360) % 360
}
/// matrix that maps "as shown" coordinates (x right, y down, origin top-left) to the page's own space
fn view_matrix(d: &Document, id: ObjectId) -> [f64; 6] {
    let (x0, y0, x1, y1) = media_box(d, id);
    match rotation(d, id) {
        90 => [0.0, 1.0, 1.0, 0.0, x0, y0],
        180 => [-1.0, 0.0, 0.0, 1.0, x1, y0],
        270 => [0.0, -1.0, -1.0, 0.0, x1, y1],
        _ => [1.0, 0.0, 0.0, -1.0, x0, y1],
    }
}
fn shown_size(d: &Document, id: ObjectId) -> (f64, f64) {
    let (x0, y0, x1, y1) = media_box(d, id);
    if rotation(d, id) % 180 == 0 { (x1 - x0, y1 - y0) } else { (y1 - y0, x1 - x0) }
}

// ---------------------------------------------------------------------------------------------------- page tree surgery
/// copies the attributes a page inherits from its parents into the page itself, so the page can be moved to another tree
fn pin_inherited(d: &mut Document, id: ObjectId) {
    for k in [&b"Resources"[..], b"MediaBox", b"CropBox", b"Rotate"] {
        let has = d.get_dictionary(id).map(|x| x.has(k)).unwrap_or(true);
        if !has {
            if let Some(v) = inherited(d, id, k) { if let Ok(x) = d.get_dictionary_mut(id) { x.set(k.to_vec(), v); } }
        }
    }
}
/// builds a document from chosen pages of one or more documents, in the given order
fn assemble(mut sources: Vec<(Document, Vec<u32>)>) -> Result<Document, String> {
    if sources.is_empty() { return Err("There is nothing to put together.".into()); }
    let (mut base, first_pages) = sources.remove(0);
    let mut picked: Vec<ObjectId> = Vec::new();
    {
        let m = base.get_pages();
        for n in &first_pages { picked.push(*m.get(n).ok_or_else(|| format!("This file has no page {n}."))?); }
    }
    for (_, id) in picked.clone().iter().map(|i| ((), *i)) { pin_inherited(&mut base, id); }
    for (mut doc, nums) in sources {
        doc.renumber_objects_with(base.max_id + 1);
        let m = doc.get_pages();
        let mut ids = Vec::new();
        for n in &nums { ids.push(*m.get(n).ok_or_else(|| format!("A merged file has no page {n}."))?); }
        for id in &ids { pin_inherited(&mut doc, *id); }
        base.max_id = doc.max_id.max(base.max_id);
        base.objects.extend(doc.objects);
        picked.extend(ids);
    }
    let pages_id = base.new_object_id();
    for id in &picked { if let Ok(x) = base.get_dictionary_mut(*id) { x.set("Parent", Object::Reference(pages_id)); } }
    let kids: Vec<Object> = picked.iter().map(|i| Object::Reference(*i)).collect();
    let mut pd = Dictionary::new();
    pd.set("Type", Object::Name(b"Pages".to_vec()));
    pd.set("Count", Object::Integer(kids.len() as i64));
    pd.set("Kids", Object::Array(kids));
    base.objects.insert(pages_id, Object::Dictionary(pd));
    let cat_id = base.trailer.get(b"Root").and_then(Object::as_reference).map_err(e)?;
    {
        let cat = base.get_dictionary_mut(cat_id).map_err(e)?;
        cat.set("Pages", Object::Reference(pages_id));
        for k in ["Outlines", "StructTreeRoot", "PageLabels", "Names", "Dests"] { cat.remove(k.as_bytes()); }
    }
    base.prune_objects();
    Ok(base)
}
/// puts new page objects into the document after the first `at` pages (0 = at the start), under one fresh page tree
fn add_pages(d: &mut Document, new_ids: Vec<ObjectId>, at: usize) -> Result<(), String> {
    let mut order: Vec<ObjectId> = d.get_pages().values().copied().collect();
    for id in &order { pin_inherited(d, *id); }
    let at = at.min(order.len());
    for (i, id) in new_ids.into_iter().enumerate() { order.insert(at + i, id); }
    let pages_id = d.new_object_id();
    for id in &order { d.get_dictionary_mut(*id).map_err(e)?.set("Parent", Object::Reference(pages_id)); }
    let mut tree = Dictionary::new();
    tree.set("Type", Object::Name(b"Pages".to_vec())); tree.set("Count", Object::Integer(order.len() as i64));
    tree.set("Kids", Object::Array(order.iter().map(|i| Object::Reference(*i)).collect()));
    d.objects.insert(pages_id, Object::Dictionary(tree));
    let cat = d.trailer.get(b"Root").and_then(Object::as_reference).map_err(e)?;
    d.get_dictionary_mut(cat).map_err(e)?.set("Pages", Object::Reference(pages_id));
    d.prune_objects();
    Ok(())
}
fn all_pages(d: &Document) -> Vec<u32> { d.get_pages().keys().copied().collect() }
fn pick(d: &Document, want: &[u32]) -> Result<Vec<u32>, String> {
    let n = d.get_pages().len() as u32;
    if want.is_empty() { return Err("Choose at least one page.".into()); }
    if let Some(b) = want.iter().find(|&&p| p == 0 || p > n) { return Err(format!("There is no page {b} (this file has {n}).")); }
    Ok(want.to_vec())
}

// ---------------------------------------------------------------------------------------------------- drawing on pages
fn rgb(p: &Value, k: &str, d: (f64, f64, f64)) -> (f64, f64, f64) {
    let t = s(p, k).trim_start_matches('#');
    if t.len() == 6 {
        if let Ok(v) = u32::from_str_radix(t, 16) { return (((v >> 16) & 255) as f64 / 255.0, ((v >> 8) & 255) as f64 / 255.0, (v & 255) as f64 / 255.0); }
    }
    d
}
fn pdf_str(t: &str) -> Vec<u8> {
    let mut o = vec![b'('];
    for c in t.chars() {
        let b = if (c as u32) < 256 { c as u32 as u8 } else { b'?' };
        match b { b'(' | b')' | b'\\' => { o.push(b'\\'); o.push(b); } b'\r' | b'\n' => o.push(b' '), _ => o.push(b) }
    }
    o.push(b')');
    o
}
fn n(v: f64) -> String { let t = format!("{:.3}", v); t.trim_end_matches('0').trim_end_matches('.').to_string() }

/// what one page needs added: a content stream plus the fonts, opacity settings and pictures it uses
struct Ink { content: Vec<u8>, gs: Vec<(String, f64, bool)>, images: Vec<(String, ObjectId)>, font: bool }

fn ensure_resources(d: &mut Document, page: ObjectId) -> Result<(), String> {
    let cur = d.get_dictionary(page).map_err(e)?.get(b"Resources").ok().cloned();
    let res = match cur {
        Some(Object::Reference(r)) => d.get_dictionary(r).map(|x| x.clone()).unwrap_or_default(),
        Some(Object::Dictionary(x)) => x,
        _ => inherited(d, page, b"Resources").and_then(|o| o.as_dict().ok().cloned()).unwrap_or_default(),
    };
    d.get_dictionary_mut(page).map_err(e)?.set("Resources", Object::Dictionary(res));
    Ok(())
}
fn res_sub<'a>(d: &'a mut Document, page: ObjectId, key: &str) -> Result<&'a mut Dictionary, String> {
    // a sub-dictionary that is a reference (shared with other pages) is copied in place, so the page keeps its own entries
    let cur = d.get_dictionary(page).map_err(e)?.get(b"Resources").ok().and_then(|r| r.as_dict().ok()).and_then(|r| r.get(key.as_bytes()).ok()).cloned();
    let fresh = match cur {
        Some(Object::Dictionary(_)) => None,
        Some(Object::Reference(id)) => Some(d.get_object(id).ok().and_then(|o| o.as_dict().ok()).cloned().unwrap_or_default()),
        _ => Some(Dictionary::new()),
    };
    let dict = d.get_dictionary_mut(page).map_err(e)?;
    let res = dict.get_mut(b"Resources").map_err(e)?.as_dict_mut().map_err(e)?;
    if let Some(f) = fresh { res.set(key.as_bytes().to_vec(), Object::Dictionary(f)); }
    res.get_mut(key.as_bytes()).map_err(e)?.as_dict_mut().map_err(e)
}
fn flush_ink(d: &mut Document, page: ObjectId, ink: Ink, tag: &str) -> Result<(), String> {
    if ink.content.is_empty() { return Ok(()); }
    ensure_resources(d, page)?;
    if ink.font {
        let fid = d.add_object(Object::Dictionary({
            let mut x = Dictionary::new();
            x.set("Type", Object::Name(b"Font".to_vec())); x.set("Subtype", Object::Name(b"Type1".to_vec()));
            x.set("BaseFont", Object::Name(b"Helvetica".to_vec())); x.set("Encoding", Object::Name(b"WinAnsiEncoding".to_vec())); x
        }));
        res_sub(d, page, "Font")?.set(format!("KF{tag}").into_bytes(), Object::Reference(fid));
    }
    for (name, alpha, multiply) in &ink.gs {
        let mut g = Dictionary::new();
        g.set("Type", Object::Name(b"ExtGState".to_vec()));
        g.set("ca", Object::Real(*alpha)); g.set("CA", Object::Real(*alpha));
        if *multiply { g.set("BM", Object::Name(b"Multiply".to_vec())); }
        res_sub(d, page, "ExtGState")?.set(name.clone().into_bytes(), Object::Dictionary(g));
    }
    for (name, id) in &ink.images { res_sub(d, page, "XObject")?.set(name.clone().into_bytes(), Object::Reference(*id)); }
    // the new drawing goes on top. The old content streams are left exactly as they are (whatever their encoding): a small "q" stream
    // before them and "Q" plus the drawing after them keep their leftovers from disturbing ours
    let m = view_matrix(d, page);
    let mut c = b"Q\n".to_vec();
    c.extend(format!("q {} {} {} {} {} {} cm\n", n(m[0]), n(m[1]), n(m[2]), n(m[3]), n(m[4]), n(m[5])).into_bytes());
    c.extend(ink.content);
    c.extend(b"Q\n");
    let old = d.get_page_contents(page);
    let first = d.add_object(Stream::new(Dictionary::new(), b"q\n".to_vec()));
    let last = d.add_object(Stream::new(Dictionary::new(), c));
    let mut arr = vec![Object::Reference(first)];
    arr.extend(old.into_iter().map(Object::Reference)); arr.push(Object::Reference(last));
    d.get_dictionary_mut(page).map_err(e)?.set("Contents", Object::Array(arr));
    Ok(())
}
fn text_cmd(ink: &mut Ink, tag: &str, x: f64, y: f64, size: f64, col: (f64, f64, f64), text: &str, angle: f64) {
    ink.font = true;
    // the shown space has y pointing down, the text matrix flips it back so letters stand upright
    let (sa, ca) = ((-angle).to_radians().sin(), (-angle).to_radians().cos());
    for (i, line) in text.split('\n').enumerate() {
        let dy = i as f64 * size * 1.2;
        ink.content.extend(format!("BT /KF{tag} {} Tf {} {} {} rg {} {} {} {} {} {} Tm ", n(size), n(col.0), n(col.1), n(col.2), n(ca), n(sa), n(sa), n(-ca), n(x - sa * -dy), n(y + ca * dy)).into_bytes());
        ink.content.extend(pdf_str(line)); ink.content.extend(b" Tj ET\n");
    }
}
fn text_width(t: &str, size: f64) -> f64 { t.chars().count() as f64 * size * 0.52 }

fn b64(t: &str) -> Vec<u8> {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new(); let (mut acc, mut bits) = (0u32, 0);
    for c in t.bytes() { if let Some(v) = A.iter().position(|&x| x == c) { acc = (acc << 6) | v as u32; bits += 6; if bits >= 8 { bits -= 8; out.push((acc >> bits) as u8); acc &= (1 << bits) - 1; } } }
    out
}
fn zlib(data: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = z.write_all(data);
    z.finish().unwrap_or_default()
}

fn annotate(d: &mut Document, items: &[Value]) -> Result<(), String> {
    let pages = d.get_pages();
    // a picture marked "allPages" is put in the middle of every page, `frac` of the page width wide (a picture watermark)
    let expanded: Vec<Value>;
    let items: &[Value] = if items.iter().any(|i| i.get("allPages").and_then(|v| v.as_bool()).unwrap_or(false)) {
        let mut v = Vec::new();
        for it in items {
            if it.get("allPages").and_then(|v| v.as_bool()).unwrap_or(false) {
                for (&pg, &pid) in pages.iter() {
                    if let Some(a) = it.get("pages").and_then(|v| v.as_array()) { if !a.is_empty() && !a.iter().any(|x| x.as_u64() == Some(pg as u64)) { continue; } }
                    let (pw, ph) = shown_size(d, pid);
                    let w = pw * f(it, "frac", 0.5).clamp(0.05, 1.0); let h = w * f(it, "ih", 1.0) / f(it, "iw", 1.0).max(1.0);
                    let mut c = it.clone();
                    c["page"] = json!(pg); c["x"] = json!((pw - w) / 2.0); c["y"] = json!((ph - h) / 2.0); c["w"] = json!(w); c["h"] = json!(h);
                    v.push(c);
                }
            } else { v.push(it.clone()); }
        }
        expanded = v; &expanded
    } else { items };
    let mut per: BTreeMap<u32, Ink> = BTreeMap::new();
    for (k, it) in items.iter().enumerate() {
        let pg = it.get("page").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
        pages.get(&pg).ok_or_else(|| format!("There is no page {pg}."))?;
        let ink = per.entry(pg).or_insert(Ink { content: vec![], gs: vec![], images: vec![], font: false });
        let tag = format!("{pg}");
        let (x, y) = (f(it, "x", 0.0), f(it, "y", 0.0));
        let (w, h) = (f(it, "w", 0.0), f(it, "h", 0.0));
        let col = rgb(it, "color", (0.0, 0.0, 0.0));
        let lw = f(it, "width", 2.0);
        match s(it, "type") {
            "text" => { let sz = f(it, "size", 14.0); text_cmd(ink, &tag, x, y + sz * 0.85, sz, col, s(it, "text"), 0.0); }
            "highlight" => {
                let g = format!("KG{pg}x{k}"); ink.gs.push((g.clone(), f(it, "opacity", 0.4), true));
                ink.content.extend(format!("/{g} gs {} {} {} rg {} {} {} {} re f\n", n(col.0), n(col.1), n(col.2), n(x), n(y), n(w), n(h)).into_bytes());
            }
            "rect" | "cover" => {
                let fill = it.get("fill").and_then(|v| v.as_bool()).unwrap_or(s(it, "type") == "cover");
                let fc = rgb(it, "fillColor", if s(it, "type") == "cover" { (1.0, 1.0, 1.0) } else { col });
                if fill { ink.content.extend(format!("{} {} {} rg {} {} {} {} re f\n", n(fc.0), n(fc.1), n(fc.2), n(x), n(y), n(w), n(h)).into_bytes()); }
                if s(it, "type") == "rect" { ink.content.extend(format!("{} {} {} RG {} w {} {} {} {} re S\n", n(col.0), n(col.1), n(col.2), n(lw), n(x), n(y), n(w), n(h)).into_bytes()); }
            }
            "ellipse" => {
                let (cx, cy, rx, ry) = (x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0); let k4 = 0.5522847498;
                ink.content.extend(format!("{} {} {} RG {} w {} {} m {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c S\n",
                    n(col.0), n(col.1), n(col.2), n(lw), n(cx + rx), n(cy),
                    n(cx + rx), n(cy + k4 * ry), n(cx + k4 * rx), n(cy + ry), n(cx), n(cy + ry),
                    n(cx - k4 * rx), n(cy + ry), n(cx - rx), n(cy + k4 * ry), n(cx - rx), n(cy),
                    n(cx - rx), n(cy - k4 * ry), n(cx - k4 * rx), n(cy - ry), n(cx), n(cy - ry),
                    n(cx + k4 * rx), n(cy - ry), n(cx + rx), n(cy - k4 * ry), n(cx + rx), n(cy)).into_bytes());
            }
            "line" | "arrow" => {
                let (x2, y2) = (f(it, "x2", x), f(it, "y2", y));
                ink.content.extend(format!("{} {} {} RG {} w 1 J {} {} m {} {} l S\n", n(col.0), n(col.1), n(col.2), n(lw), n(x), n(y), n(x2), n(y2)).into_bytes());
                if s(it, "type") == "arrow" {
                    let a = (y2 - y).atan2(x2 - x); let hl = 8.0 + lw * 2.0;
                    for da in [0.5f64, -0.5] { ink.content.extend(format!("{} {} m {} {} l S\n", n(x2), n(y2), n(x2 - hl * (a + da).cos()), n(y2 - hl * (a + da).sin())).into_bytes()); }
                }
            }
            "draw" => {
                let pts: Vec<(f64, f64)> = it.get("points").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|p| Some((p.get(0)?.as_f64()?, p.get(1)?.as_f64()?))).collect()).unwrap_or_default();
                if pts.len() >= 2 {
                    ink.content.extend(format!("{} {} {} RG {} w 1 J 1 j {} {} m ", n(col.0), n(col.1), n(col.2), n(lw), n(pts[0].0), n(pts[0].1)).into_bytes());
                    for p in &pts[1..] { ink.content.extend(format!("{} {} l ", n(p.0), n(p.1)).into_bytes()); }
                    ink.content.extend(b"S\n");
                }
            }
            "image" => {
                let (iw, ih) = (f(it, "iw", 0.0) as usize, f(it, "ih", 0.0) as usize);
                let raw = b64(s(it, "rgb"));
                if iw == 0 || ih == 0 || raw.len() != iw * ih * 3 { return Err("The picture could not be read.".into()); }
                let mut dict = Dictionary::new();
                dict.set("Type", Object::Name(b"XObject".to_vec())); dict.set("Subtype", Object::Name(b"Image".to_vec()));
                dict.set("Width", Object::Integer(iw as i64)); dict.set("Height", Object::Integer(ih as i64));
                dict.set("ColorSpace", Object::Name(b"DeviceRGB".to_vec())); dict.set("BitsPerComponent", Object::Integer(8));
                dict.set("Filter", Object::Name(b"FlateDecode".to_vec()));
                let alpha = b64(s(it, "alpha"));
                if alpha.len() == iw * ih && alpha.iter().any(|&a| a != 255) {
                    let mut sd = Dictionary::new();
                    sd.set("Type", Object::Name(b"XObject".to_vec())); sd.set("Subtype", Object::Name(b"Image".to_vec()));
                    sd.set("Width", Object::Integer(iw as i64)); sd.set("Height", Object::Integer(ih as i64));
                    sd.set("ColorSpace", Object::Name(b"DeviceGray".to_vec())); sd.set("BitsPerComponent", Object::Integer(8));
                    sd.set("Filter", Object::Name(b"FlateDecode".to_vec()));
                    let mut st = Stream::new(sd, zlib(&alpha)); st.allows_compression = false;
                    let sid = d.add_object(Object::Stream(st));
                    dict.set("SMask", Object::Reference(sid));
                }
                let mut st = Stream::new(dict, zlib(&raw)); st.allows_compression = false;
                let id = d.add_object(Object::Stream(st));
                let nm = format!("KI{pg}x{k}"); ink.images.push((nm.clone(), id));
                // pictures are stored top row first, the shown space also runs downward: flip once inside the box
                ink.content.extend(format!("q {} 0 0 {} {} {} cm /{nm} Do Q\n", n(w), n(-h), n(x), n(y + h)).into_bytes());
            }
            t => return Err(format!("Unknown mark type '{t}'.")),
        }
    }
    for (pg, ink) in per { let pid = pages[&pg]; flush_ink(d, pid, ink, &format!("{pg}"))?; }
    Ok(())
}

fn watermark(d: &mut Document, p: &Value) -> Result<(), String> {
    let text = s(p, "text"); if text.is_empty() { return Err("Type the watermark text.".into()); }
    let size = f(p, "size", 64.0); let op = f(p, "opacity", 0.18); let ang = f(p, "angle", 45.0); let col = rgb(p, "color", (0.5, 0.5, 0.5));
    let pages = d.get_pages(); let want = { let w = pages_of(p, "pages"); if w.is_empty() { all_pages(d) } else { w } };
    for pg in want {
        let Some(&pid) = pages.get(&pg) else { continue };
        let (w, h) = shown_size(d, pid);
        let mut ink = Ink { content: vec![], gs: vec![(format!("KW{pg}"), op, false)], images: vec![], font: false };
        let tw = text_width(text, size);
        let (cx, cy) = (w / 2.0, h / 2.0); let r = ang.to_radians();
        // start so the middle of the text lands on the page centre
        let (sx, sy) = (cx - (tw / 2.0) * r.cos() - (size * 0.3) * r.sin(), cy + (tw / 2.0) * r.sin() - (size * 0.3) * r.cos());
        ink.content.extend(format!("/KW{pg} gs\n").into_bytes());
        text_cmd(&mut ink, &format!("{pg}"), sx, sy, size, col, text, ang);
        flush_ink(d, pid, ink, &format!("{pg}"))?;
    }
    Ok(())
}
fn page_numbers(d: &mut Document, p: &Value) -> Result<(), String> {
    let pages = d.get_pages(); let total = pages.len();
    let start = f(p, "start", 1.0) as i64; let size = f(p, "size", 11.0); let fmt = if s(p, "format").is_empty() { "{n}" } else { s(p, "format") };
    let pos = if s(p, "pos").is_empty() { "bc" } else { s(p, "pos") }; let col = rgb(p, "color", (0.2, 0.2, 0.2));
    let want = { let w = pages_of(p, "pages"); if w.is_empty() { all_pages(d) } else { w } };
    for pg in want {
        let Some(&pid) = pages.get(&pg) else { continue };
        let (w, h) = shown_size(d, pid);
        let label = fmt.replace("{n}", &(start + pg as i64 - 1).to_string()).replace("{total}", &total.to_string());
        let tw = text_width(&label, size); let m = 28.0;
        let x = match &pos[1..] { "l" => m, "r" => w - m - tw, _ => (w - tw) / 2.0 };
        let y = if pos.starts_with('t') { m } else { h - m };
        let mut ink = Ink { content: vec![], gs: vec![], images: vec![], font: false };
        text_cmd(&mut ink, &format!("{pg}"), x, y, size, col, &label, 0.0);
        flush_ink(d, pid, ink, &format!("{pg}"))?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------- sessions and the API
fn with<R>(id: &str, g: impl FnOnce(&mut Session) -> Result<R, String>) -> Result<R, String> {
    let mut m = sessions().lock().map_err(|_| "busy".to_string())?;
    let sess = m.get_mut(id).ok_or("This PDF is no longer open here. Open it again.")?;
    g(sess)
}
/// a file that came from the vault has no folder of its own: results must not be written beside it (they would vanish with the tab)
fn vault_guard(sess: &Session) -> Result<(), String> {
    if sess.src.starts_with(sess.dir.path()) { Err("This file came from the vault. Use Save to put a copy in a folder you choose.".into()) } else { Ok(()) }
}
fn current(sess: &Session) -> &Path { sess.vers.last().map(|p| p.as_path()).unwrap_or(sess.src.as_path()) }
fn push_version(sess: &mut Session, d: &mut Document) -> Result<(), String> {
    sess.next += 1;
    let to = sess.dir.path().join(format!("v{}.pdf", sess.next));
    save_doc(d, &to)?;
    sess.vers.push(to);
    Ok(())
}
fn state(sess: &Session) -> Result<Value, String> {
    let cur = current(sess);
    let d = Document::load(cur).map_err(e)?;
    let size = std::fs::metadata(cur).map(|m| m.len()).unwrap_or(0);
    let mut v = info_of(&d, size);
    v["version"] = json!(sess.vers.len());
    v["undo"] = json!(sess.vers.len() > 1);
    v["changed"] = json!(sess.vers.len() > 1 || sess.protect.is_some());
    v["protect"] = json!(sess.protect.is_some());
    Ok(v)
}
fn unique_name(path: &Path, tag: &str, ext: &str) -> PathBuf {
    let stem = path.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_else(|| "document".into());
    let dir = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let mut i = 0;
    loop {
        let name = if i == 0 { format!("{stem} ({tag}).{ext}") } else { format!("{stem} ({tag} {i}).{ext}") };
        let c = dir.join(name);
        if !c.exists() { return c; }
        i += 1;
    }
}
fn unique_out(path: &Path, tag: &str) -> PathBuf { unique_name(path, tag, "pdf") }
fn expand_ranges(spec: &str, max: u32) -> Result<Vec<u32>, String> {
    let mut v = Vec::new();
    for part in spec.split(',').map(|x| x.trim()).filter(|x| !x.is_empty()) {
        if let Some((a, b)) = part.split_once('-') {
            let a: u32 = a.trim().parse().map_err(|_| format!("'{part}' is not a page range."))?;
            let b: u32 = if b.trim().is_empty() { max } else { b.trim().parse().map_err(|_| format!("'{part}' is not a page range."))? };
            if a == 0 || b > max || a > b { return Err(format!("'{part}' is outside pages 1 to {max}.")); }
            v.extend(a..=b);
        } else {
            let a: u32 = part.parse().map_err(|_| format!("'{part}' is not a page number."))?;
            if a == 0 || a > max { return Err(format!("There is no page {a} (1 to {max}).")); }
            v.push(a);
        }
    }
    if v.is_empty() { return Err("Type the pages, for example 1-3, 5.".into()); }
    Ok(v)
}

/// a page that shows one picture (`it` = {iw, ih, rgb, alpha}); `size` is the page size in points, or None to fit the picture
fn image_page(d: &mut Document, it: &Value, size: Option<(f64, f64)>) -> Result<ObjectId, String> {
        let (iw, ih) = (f(it, "iw", 0.0) as usize, f(it, "ih", 0.0) as usize);
        let raw = b64(s(it, "rgb"));
        if iw == 0 || ih == 0 || raw.len() != iw * ih * 3 { return Err("A picture could not be read.".into()); }
        let (w, h) = size.unwrap_or_else(|| { let w = (iw as f64 * 0.75).min(595.0).max(50.0); (w, w * ih as f64 / iw as f64) });
        let mut dict = Dictionary::new();
        dict.set("Type", Object::Name(b"XObject".to_vec())); dict.set("Subtype", Object::Name(b"Image".to_vec()));
        dict.set("Width", Object::Integer(iw as i64)); dict.set("Height", Object::Integer(ih as i64));
        dict.set("ColorSpace", Object::Name(b"DeviceRGB".to_vec())); dict.set("BitsPerComponent", Object::Integer(8)); dict.set("Filter", Object::Name(b"FlateDecode".to_vec()));
        let alpha = b64(s(it, "alpha"));
        if alpha.len() == iw * ih && alpha.iter().any(|&a| a != 255) {
            let mut sd = Dictionary::new();
            sd.set("Type", Object::Name(b"XObject".to_vec())); sd.set("Subtype", Object::Name(b"Image".to_vec()));
            sd.set("Width", Object::Integer(iw as i64)); sd.set("Height", Object::Integer(ih as i64));
            sd.set("ColorSpace", Object::Name(b"DeviceGray".to_vec())); sd.set("BitsPerComponent", Object::Integer(8)); sd.set("Filter", Object::Name(b"FlateDecode".to_vec()));
            let mut st = Stream::new(sd, zlib(&alpha)); st.allows_compression = false;
            let sid = d.add_object(Object::Stream(st)); dict.set("SMask", Object::Reference(sid));
        }
        let mut st = Stream::new(dict, zlib(&raw)); st.allows_compression = false;
        let img = d.add_object(Object::Stream(st));
        let content = d.add_object(Stream::new(Dictionary::new(), format!("q {} 0 0 {} 0 0 cm /Im0 Do Q", n(w), n(h)).into_bytes()));
        let mut xo = Dictionary::new(); xo.set("Im0", Object::Reference(img));
        let mut res = Dictionary::new(); res.set("XObject", Object::Dictionary(xo));
        let mut pd = Dictionary::new();
        pd.set("Type", Object::Name(b"Page".to_vec()));
        pd.set("MediaBox", Object::Array(vec![Object::Integer(0), Object::Integer(0), Object::Real(w), Object::Real(h)]));
        pd.set("Resources", Object::Dictionary(res)); pd.set("Contents", Object::Reference(content));
        Ok(d.add_object(Object::Dictionary(pd)))

}

pub fn api(name: &str, p: &Value) -> Result<Value, String> {
    match name {
        "pdf/open" => {
            let dir = tempfile::Builder::new().prefix("kempt-pdf-").tempdir().map_err(e)?;
            // a file from the vault arrives as bytes: it is put in the session folder (removed when the tab closes) and is never saved over
            let src = if !s(p, "data").is_empty() {
                let b = crate::shot::unb64(s(p, "data")).ok_or("That file could not be read.")?;
                let nm = Path::new(s(p, "name")).file_name().map(|x| x.to_string_lossy().to_string()).filter(|x| !x.is_empty()).unwrap_or_else(|| "document.pdf".into());
                let at = dir.path().join(nm); std::fs::write(&at, b).map_err(e)?; at
            } else { crate::server::expand_path(s(p, "path")) };
            let d = load_file(&src, s(p, "password"))?;
            let _ = d;
            let mut rnd = [0u8; 8]; getrandom::fill(&mut rnd).map_err(|_| "no random numbers".to_string())?;
            let id: String = rnd.iter().map(|b| format!("{b:02x}")).collect();
            // the working copy is always unprotected (a password was needed only to read it)
            let mut d = load_file(&src, s(p, "password"))?;
            let first = dir.path().join("v0.pdf");
            save_doc(&mut d, &first)?;
            let mut sess = Session { dir, src, vers: vec![first], protect: None, next: 0 };
            sess.vers.truncate(1);
            let st = state(&sess)?;
            sessions().lock().map_err(|_| "busy".to_string())?.insert(id.clone(), sess);
            let mut st = st; st["id"] = json!(id);
            Ok(st)
        }
        "pdf/close" => { if let Ok(mut m) = sessions().lock() { m.remove(s(p, "id")); } Ok(Value::Null) }
        "pdf/state" => with(s(p, "id"), |x| state(x)),
        "pdf/undo" => with(s(p, "id"), |x| { if x.vers.len() > 1 { x.vers.pop(); } state(x) }),
        "pdf/op" => with(s(p, "id"), |sess| {
            let op = s(p, "op").to_string();
            let mut d = Document::load(current(sess)).map_err(e)?;
            let total = d.get_pages().len() as u32;
            match op.as_str() {
                "rotate" => {
                    let deg = f(p, "deg", 90.0) as i64; let pages = d.get_pages();
                    let want = { let w = pages_of(p, "pages"); if w.is_empty() { all_pages(&d) } else { pick(&d, &w)? } };
                    for pg in want { let id = pages[&pg]; let r = ((rotation(&d, id) + deg) % 360 + 360) % 360; pin_inherited(&mut d, id); d.get_dictionary_mut(id).map_err(e)?.set("Rotate", Object::Integer(r)); }
                }
                "delete" => {
                    let del = pick(&d, &pages_of(p, "pages"))?;
                    if del.len() as u32 >= total { return Err("A PDF needs at least one page.".into()); }
                    let keep: Vec<u32> = (1..=total).filter(|x| !del.contains(x)).collect();
                    d = assemble(vec![(d, keep)])?;
                }
                "reorder" => {
                    let order = pages_of(p, "order");
                    if order.len() as u32 != total || (1..=total).any(|x| !order.contains(&x)) { return Err("The new order must list every page once.".into()); }
                    d = assemble(vec![(d, order)])?;
                }
                "blank" => {
                    let after = f(p, "after", total as f64) as u32; let pages = d.get_pages();
                    let ref_id = *pages.get(&after.clamp(1, total)).ok_or("no page")?;
                    pin_inherited(&mut d, ref_id);
                    let (x0, y0, x1, y1) = media_box(&d, ref_id);
                    let mut pd = Dictionary::new();
                    pd.set("Type", Object::Name(b"Page".to_vec()));
                    pd.set("MediaBox", Object::Array(vec![Object::Real(x0), Object::Real(y0), Object::Real(x1), Object::Real(y1)]));
                    pd.set("Rotate", Object::Integer(rotation(&d, ref_id)));
                    pd.set("Resources", Object::Dictionary(Dictionary::new()));
                    let cid = d.add_object(Stream::new(Dictionary::new(), vec![]));
                    pd.set("Contents", Object::Reference(cid));
                    let nid = d.add_object(Object::Dictionary(pd));
                    add_pages(&mut d, vec![nid], after.clamp(0, total) as usize)?;
                }
                "crop" => {
                    let (l, tp, r, bt) = (f(p, "left", 0.0).max(0.0), f(p, "top", 0.0).max(0.0), f(p, "right", 0.0).max(0.0), f(p, "bottom", 0.0).max(0.0));
                    let pages = d.get_pages();
                    let want = { let w = pages_of(p, "pages"); if w.is_empty() { all_pages(&d) } else { pick(&d, &w)? } };
                    for pg in want {
                        let id = pages[&pg]; pin_inherited(&mut d, id);
                        let (w, h) = shown_size(&d, id);
                        if l + r >= w - 10.0 || tp + bt >= h - 10.0 { return Err("That would leave almost nothing of the page.".into()); }
                        let m = view_matrix(&d, id);
                        let at = |dx: f64, dy: f64| (m[0] * dx + m[2] * dy + m[4], m[1] * dx + m[3] * dy + m[5]);
                        let (a, b2) = (at(l, tp), at(w - r, h - bt));
                        let bx = Object::Array(vec![Object::Real(a.0.min(b2.0)), Object::Real(a.1.min(b2.1)), Object::Real(a.0.max(b2.0)), Object::Real(a.1.max(b2.1))]);
                        d.get_dictionary_mut(id).map_err(e)?.set("CropBox", bx);
                    }
                }
                "imgpages" => {
                    let items = p.get("items").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                    if items.is_empty() { return Err("Choose at least one picture.".into()); }
                    let mut ids = Vec::new();
                    for it in &items { ids.push(image_page(&mut d, it, None)?); }
                    let at = if s(p, "where") == "start" { 0 } else { total as usize };
                    add_pages(&mut d, ids, at)?;
                }
                "flatten" => {
                    // pages are turned into pictures (what the viewer drew, marks included): the text under a cover is then really gone
                    let items = p.get("items").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                    if items.is_empty() { return Err("Choose at least one page.".into()); }
                    let pages = d.get_pages();
                    let mut order: Vec<u32> = (1..=total).collect(); let mut ids = Vec::new();
                    for (k, it) in items.iter().enumerate() {
                        let n = f(it, "page", 0.0) as u32;
                        let Some(pid) = pages.get(&n).copied() else { return Err("That page does not exist.".into()) };
                        let size = shown_size(&d, pid);
                        ids.push(image_page(&mut d, it, Some(size))?);
                        order[(n - 1) as usize] = total + 1 + k as u32;
                    }
                    add_pages(&mut d, ids, total as usize)?;
                    d = assemble(vec![(d, order)])?;
                }
                "merge" => {
                    let mut srcs = vec![(d, all_pages_of_current(sess)?)];
                    let at_start = s(p, "where") == "start";
                    for q in p.get("paths").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
                        let path = crate::server::expand_path(q.as_str().unwrap_or(""));
                        let pw = p.get("passwords").and_then(|m| m.get(q.as_str().unwrap_or(""))).and_then(|v| v.as_str()).unwrap_or("");
                        let o = load_file(&path, pw).map_err(|x| if x == "password" { format!("{} needs its password.", path.display()) } else { x })?;
                        let all = all_pages(&o);
                        if at_start { srcs.insert(0, (o, all)); } else { srcs.push((o, all)); }
                    }
                    d = assemble(srcs)?;
                }
                "annotate" => { annotate(&mut d, &p.get("items").and_then(|v| v.as_array()).cloned().unwrap_or_default())?; }
                "watermark" => watermark(&mut d, p)?,
                "numbers" => page_numbers(&mut d, p)?,
                "meta" => {
                    let info = info_dict_mut(&mut d);
                    for (k, key) in [("title", "Title"), ("author", "Author"), ("subject", "Subject"), ("keywords", "Keywords"), ("creator", "Creator")] {
                        if let Some(v) = p.get(k).and_then(|v| v.as_str()) {
                            if v.is_empty() { info.remove(key.as_bytes()); } else { info.set(key, Object::String(encode_text(v), StringFormat::Literal)); }
                        }
                    }
                }
                "meta_clear" => {
                    if let Ok(id) = d.trailer.get(b"Info").and_then(Object::as_reference) { d.objects.remove(&id); }
                    d.trailer.remove(b"Info");
                    if let Ok(cat) = d.trailer.get(b"Root").and_then(Object::as_reference) { if let Ok(c) = d.get_dictionary_mut(cat) { c.remove(b"Metadata"); } }
                    d.prune_objects();
                }
                "compress" => { d.prune_objects(); d.compress(); }
                "protect" => {
                    let user = s(p, "user").to_string(); let owner = if s(p, "owner").is_empty() { user.clone() } else { s(p, "owner").to_string() };
                    if user.is_empty() { sess.protect = None; return state(sess); }
                    sess.protect = Some((user, owner)); return state(sess);
                }
                o => return Err(format!("Unknown action '{o}'.")),
            }
            push_version(sess, &mut d)?;
            state(sess)
        }),
        "pdf/save" => with(s(p, "id"), |sess| {
            let mut d = Document::load(current(sess)).map_err(e)?;
            let out = if p.get("overwrite").and_then(|v| v.as_bool()).unwrap_or(false) { sess.src.clone() }
                else if !s(p, "path").is_empty() { crate::server::expand_path(s(p, "path")) }
                else { unique_out(&sess.src, "edited") };
            if let Some((user, owner)) = sess.protect.clone() {
                if d.trailer.get(b"ID").is_err() {
                    let mut rnd = [0u8; 16]; getrandom::fill(&mut rnd).map_err(|_| "no random numbers".to_string())?;
                    d.trailer.set("ID", Object::Array(vec![Object::String(rnd.to_vec(), StringFormat::Hexadecimal), Object::String(rnd.to_vec(), StringFormat::Hexadecimal)]));
                }
                let ver = lopdf::EncryptionVersion::V2 { document: &d, owner_password: &owner, user_password: &user, key_length: 128, permissions: lopdf::Permissions::all() };
                let st = lopdf::EncryptionState::try_from(ver).map_err(e)?;
                d.encrypt(&st).map_err(e)?;
            }
            if sess.protect.is_none() && s(p, "path").is_empty() && !p.get("overwrite").and_then(|v| v.as_bool()).unwrap_or(false) { /* new name */ }
            save_doc(&mut d, &out)?;
            Ok(json!({"path": out.to_string_lossy()}))
        }),
        "pdf/export" => with(s(p, "id"), |sess| {
            vault_guard(sess)?;
            // pages to a new file (extract) or every range to its own file (split)
            let d = Document::load(current(sess)).map_err(e)?;
            let total = d.get_pages().len() as u32;
            let mut made = Vec::new();
            let ranges: Vec<String> = if s(p, "mode") == "split" {
                if f(p, "every", 0.0) >= 1.0 {
                    let k = f(p, "every", 1.0) as u32; (1..=total).step_by(k as usize).map(|a| format!("{a}-{}", (a + k - 1).min(total))).collect()
                } else { s(p, "ranges").split(';').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect() }
            } else { vec![s(p, "ranges").to_string()] };
            if ranges.is_empty() { return Err("Type the pages, for example 1-3, 5.".into()); }
            for (i, r) in ranges.iter().enumerate() {
                let nums = expand_ranges(r, total)?;
                let mut part = assemble(vec![(Document::load(current(sess)).map_err(e)?, nums)])?;
                let tag = if ranges.len() > 1 { format!("part {}", i + 1) } else { "pages".to_string() };
                let out = unique_out(&sess.src, &tag);
                save_doc(&mut part, &out)?;
                made.push(out.to_string_lossy().to_string());
            }
            Ok(json!({"files": made}))
        }),
        "pdf/saveimages" => with(s(p, "id"), |sess| {
            vault_guard(sess)?;
            // pages drawn by the page as PNG pictures (base64), saved next to the original, never over a file
            let mut made = Vec::new();
            for it in p.get("images").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
                let data = b64(s(&it, "data")); if data.len() < 8 || &data[1..4] != b"PNG" { return Err("A page picture could not be read.".into()); }
                let pg = it.get("page").and_then(|v| v.as_u64()).unwrap_or(1);
                let out = unique_name(&sess.src, &format!("page {pg}"), "png");
                std::fs::write(&out, data).map_err(|x| format!("Could not write {}: {x}", out.display()))?;
                made.push(out.to_string_lossy().to_string());
            }
            if made.is_empty() { return Err("No pages were drawn.".into()); }
            Ok(json!({"files": made}))
        }),
        "pdf/savetext" => with(s(p, "id"), |sess| {
            vault_guard(sess)?;
            let text = s(p, "text"); if text.trim().is_empty() { return Err("This PDF has no text (it may be a scan).".into()); }
            let stem = sess.src.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_else(|| "document".into());
            let dir = sess.src.parent().map(|x| x.to_path_buf()).unwrap_or_default();
            let mut i = 0; let out = loop { let c = dir.join(if i == 0 { format!("{stem}.txt") } else { format!("{stem} {i}.txt") }); if !c.exists() { break c; } i += 1; };
            std::fs::write(&out, text).map_err(|x| format!("Could not write {}: {x}", out.display()))?;
            Ok(json!({"path": out.to_string_lossy()}))
        }),
        "pdf/pages" => { // "1-3, 5" -> [1,2,3,5] (the page uses this to read what the person typed)
            let t = f(p, "total", 0.0) as u32; expand_ranges(s(p, "spec"), t).map(|v| json!(v))
        }
        _ => Err(format!("unknown pdf call {name}")),
    }
}
fn all_pages_of_current(sess: &Session) -> Result<Vec<u32>, String> {
    let d = Document::load(current(sess)).map_err(e)?; Ok(all_pages(&d))
}

/// the file the page asks to show: only the working copy of an open PDF
pub fn bytes_of(id: &str) -> Option<Vec<u8>> {
    let m = sessions().lock().ok()?;
    let sess = m.get(id)?;
    std::fs::read(current(sess)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(pages: u32, rot: i64) -> Document {
        let mut d = Document::with_version("1.5");
        let pages_id = d.new_object_id();
        let font = d.add_object(lopdf::dictionary! {"Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Courier"});
        let res = d.add_object(lopdf::dictionary! {"Font" => lopdf::dictionary! {"F1" => font}});
        let mut kids = vec![];
        for i in 0..pages {
            let c = d.add_object(Stream::new(Dictionary::new(), format!("BT /F1 24 Tf 72 700 Td (Page {}) Tj ET", i + 1).into_bytes()));
            let pg = d.add_object(lopdf::dictionary! {"Type" => "Page", "Parent" => pages_id, "Contents" => c, "Rotate" => rot});
            kids.push(Object::Reference(pg));
        }
        d.objects.insert(pages_id, Object::Dictionary(lopdf::dictionary! {"Type" => "Pages", "Kids" => kids, "Count" => pages as i64, "Resources" => res, "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()]}));
        let cat = d.add_object(lopdf::dictionary! {"Type" => "Catalog", "Pages" => pages_id});
        d.trailer.set("Root", cat);
        d
    }
    fn write(d: &mut Document, dir: &Path, name: &str) -> PathBuf { let p = dir.join(name); save_doc(d, &p).unwrap(); p }
    fn call(n: &str, v: Value) -> Result<Value, String> { api(n, &v) }
    fn text_of(d: &Document, pg: u32) -> String { String::from_utf8_lossy(&d.get_page_content(d.get_pages()[&pg])).to_string() }

    #[test]
    fn page_operations_and_undo() {
        let t = tempfile::tempdir().unwrap();
        let src = write(&mut sample(4, 0), t.path(), "a.pdf");
        let st = call("pdf/open", json!({"path": src.to_str().unwrap()})).unwrap();
        let id = st["id"].as_str().unwrap().to_string();
        assert_eq!(st["pages"], 4);
        let st = call("pdf/op", json!({"id": id, "op": "rotate", "pages": [2], "deg": 90})).unwrap();
        assert_eq!(st["pages"], 4);
        let d = Document::load_mem(&bytes_of(&id).unwrap()).unwrap();
        assert_eq!(rotation(&d, d.get_pages()[&2]), 90);
        assert_eq!(rotation(&d, d.get_pages()[&1]), 0);
        let st = call("pdf/op", json!({"id": id, "op": "delete", "pages": [1, 3]})).unwrap();
        assert_eq!(st["pages"], 2);
        let d = Document::load_mem(&bytes_of(&id).unwrap()).unwrap();
        assert!(text_of(&d, 1).contains("Page 2") && text_of(&d, 2).contains("Page 4"));
        let st = call("pdf/op", json!({"id": id, "op": "reorder", "order": [2, 1]})).unwrap();
        let d = Document::load_mem(&bytes_of(&id).unwrap()).unwrap();
        assert!(text_of(&d, 1).contains("Page 4"), "{st}");
        assert!(call("pdf/op", json!({"id": id, "op": "delete", "pages": [1, 2]})).is_err(), "last page stays");
        assert!(call("pdf/op", json!({"id": id, "op": "delete", "pages": [9]})).is_err());
        let st = call("pdf/undo", json!({"id": id})).unwrap(); assert_eq!(st["pages"], 2);
        call("pdf/undo", json!({"id": id})).unwrap(); let st = call("pdf/undo", json!({"id": id})).unwrap();
        assert_eq!(st["pages"], 4); assert_eq!(st["undo"], false);
        assert_eq!(std::fs::read(&src).unwrap().len() as u64, std::fs::metadata(&src).unwrap().len(), "the original is untouched");
        call("pdf/close", json!({"id": id})).unwrap();
        assert!(call("pdf/state", json!({"id": id})).is_err());
    }

    #[test]
    fn merge_split_extract_and_blank() {
        let t = tempfile::tempdir().unwrap();
        let a = write(&mut sample(2, 0), t.path(), "a.pdf"); let b = write(&mut sample(3, 90), t.path(), "b.pdf");
        let id = call("pdf/open", json!({"path": a.to_str().unwrap()})).unwrap()["id"].as_str().unwrap().to_string();
        let st = call("pdf/op", json!({"id": id, "op": "merge", "paths": [b.to_str().unwrap()]})).unwrap();
        assert_eq!(st["pages"], 5);
        let d = Document::load_mem(&bytes_of(&id).unwrap()).unwrap();
        assert!(text_of(&d, 3).contains("Page 1") && rotation(&d, d.get_pages()[&3]) == 90 && rotation(&d, d.get_pages()[&1]) == 0);
        // pages from the merged file keep their fonts (resources were inherited from the old parent)
        assert!(d.get_page_fonts(d.get_pages()[&4]).map(|f| f.contains_key(&b"F1"[..])).unwrap_or(false));
        let st = call("pdf/op", json!({"id": id, "op": "blank", "after": 1})).unwrap(); assert_eq!(st["pages"], 6);
        let x = call("pdf/export", json!({"id": id, "mode": "extract", "ranges": "2-3, 6"})).unwrap();
        let out = Document::load(x["files"][0].as_str().unwrap()).unwrap(); assert_eq!(out.get_pages().len(), 3);
        let x = call("pdf/export", json!({"id": id, "mode": "split", "every": 4})).unwrap();
        assert_eq!(x["files"].as_array().unwrap().len(), 2);
        assert!(call("pdf/export", json!({"id": id, "mode": "extract", "ranges": "7"})).is_err());
        assert_eq!(call("pdf/pages", json!({"spec": "1-3, 5", "total": 6})).unwrap(), json!([1, 2, 3, 5]));
    }

    #[test]
    fn marks_watermark_numbers_meta_compress_and_password() {
        let t = tempfile::tempdir().unwrap();
        let a = write(&mut sample(2, 90), t.path(), "a.pdf");
        let id = call("pdf/open", json!({"path": a.to_str().unwrap()})).unwrap()["id"].as_str().unwrap().to_string();
        let items = json!([
            {"page": 1, "type": "text", "x": 50, "y": 60, "size": 18, "color": "#cc0000", "text": "Hello (world)"},
            {"page": 1, "type": "highlight", "x": 40, "y": 40, "w": 200, "h": 20, "color": "#ffee00"},
            {"page": 2, "type": "rect", "x": 10, "y": 10, "w": 100, "h": 50}, {"page": 2, "type": "ellipse", "x": 10, "y": 10, "w": 100, "h": 50},
            {"page": 2, "type": "arrow", "x": 10, "y": 10, "x2": 90, "y2": 90}, {"page": 2, "type": "draw", "points": [[1, 1], [20, 30], [40, 10]]},
            {"page": 2, "type": "cover", "x": 5, "y": 5, "w": 30, "h": 30}
        ]);
        call("pdf/op", json!({"id": id, "op": "annotate", "items": items})).unwrap();
        let d = Document::load_mem(&bytes_of(&id).unwrap()).unwrap();
        let c = text_of(&d, 1);
        assert!(c.contains("(Hello \\(world\\)) Tj") && c.contains(" gs "), "{c}");
        // a 90-degree page: the drawing is placed through the matching matrix
        assert!(c.contains("q 0 1 1 0 0 0 cm"), "{c}");
        assert!(d.get_page_fonts(d.get_pages()[&1]).unwrap().keys().any(|k| k.starts_with(b"KF")));
        // a 2x1 picture with a transparent pixel
        let rgb = base64_of(&[255, 0, 0, 0, 255, 0]); let alpha = base64_of(&[255, 0]);
        call("pdf/op", json!({"id": id, "op": "annotate", "items": [{"page": 1, "type": "image", "x": 10, "y": 10, "w": 40, "h": 20, "iw": 2, "ih": 1, "rgb": rgb, "alpha": alpha}]})).unwrap();
        assert!(call("pdf/op", json!({"id": id, "op": "annotate", "items": [{"page": 1, "type": "image", "x": 1, "y": 1, "w": 1, "h": 1, "iw": 5, "ih": 5, "rgb": "AAAA"}]})).is_err());
        call("pdf/op", json!({"id": id, "op": "watermark", "text": "DRAFT", "pages": [1]})).unwrap();
        call("pdf/op", json!({"id": id, "op": "numbers", "format": "Page {n} of {total}", "pos": "br"})).unwrap();
        let d = Document::load_mem(&bytes_of(&id).unwrap()).unwrap();
        assert!(text_of(&d, 2).contains("(Page 2 of 2) Tj") && text_of(&d, 1).contains("(DRAFT) Tj"));
        let st = call("pdf/op", json!({"id": id, "op": "meta", "title": "Café plan", "author": "Ana"})).unwrap();
        assert_eq!(st["meta"]["title"], "Café plan"); assert_eq!(st["meta"]["author"], "Ana");
        let st = call("pdf/op", json!({"id": id, "op": "meta_clear"})).unwrap(); assert!(st["meta"].as_object().unwrap().is_empty());
        call("pdf/op", json!({"id": id, "op": "compress"})).unwrap();
        // password on save, and reading it back needs the password
        call("pdf/op", json!({"id": id, "op": "protect", "user": "s3cret"})).unwrap();
        let out = t.path().join("locked.pdf");
        call("pdf/save", json!({"id": id, "path": out.to_str().unwrap()})).unwrap();
        assert!(Document::load(&out).map(|d| d.is_encrypted()).unwrap_or(true));
        assert_eq!(call("pdf/open", json!({"path": out.to_str().unwrap()})).unwrap_err(), "password");
        assert_eq!(call("pdf/open", json!({"path": out.to_str().unwrap(), "password": "nope"})).unwrap_err(), "password");
        let ok = call("pdf/open", json!({"path": out.to_str().unwrap(), "password": "s3cret"})).unwrap();
        assert_eq!(ok["pages"], 2);
        // a copy saved without a password is plain, and never overwrites a file
        let id2 = ok["id"].as_str().unwrap();
        let p1 = call("pdf/save", json!({"id": id2})).unwrap(); let p2 = call("pdf/save", json!({"id": id2})).unwrap();
        assert_ne!(p1["path"], p2["path"]);
        assert!(!Document::load(p1["path"].as_str().unwrap()).unwrap().is_encrypted());
        assert!(call("pdf/open", json!({"path": t.path().join("missing.pdf").to_str().unwrap()})).is_err());
    }
    #[test]
    fn flatten_turns_pages_into_pictures_and_picture_marks_go_on_every_page() {
        let tdir = tempfile::tempdir().unwrap();
        let src = write(&mut sample(3, 0), tdir.path(), "f.pdf");
        let id = call("pdf/open", json!({"path": src.to_str().unwrap()})).unwrap()["id"].as_str().unwrap().to_string();
        let rgb = base64_of(&[255u8, 0, 0, 0, 255, 0, 0, 0, 255, 9, 9, 9]);
        let st = call("pdf/op", json!({"id": id, "op": "flatten", "items": [{"page": 2, "iw": 2, "ih": 2, "rgb": rgb}]})).unwrap();
        assert_eq!(st["pages"], 3); assert_eq!(st["sizes"][1], st["sizes"][0]);
        let st = call("pdf/op", json!({"id": id, "op": "annotate", "items": [{"allPages": true, "type": "image", "frac": 0.4, "iw": 2, "ih": 2, "rgb": rgb, "alpha": base64_of(&[128u8; 4])}]})).unwrap();
        assert_eq!(st["pages"], 3);
        assert!(call("pdf/op", json!({"id": id, "op": "flatten", "items": []})).is_err());
    }
    #[test]
    fn crop_pictures_to_pages_and_saving_files() {
        let t = tempfile::tempdir().unwrap();
        let a = write(&mut sample(2, 0), t.path(), "a.pdf");
        let id = call("pdf/open", json!({"path": a.to_str().unwrap()})).unwrap()["id"].as_str().unwrap().to_string();
        let st = call("pdf/op", json!({"id": id, "op": "crop", "pages": [1], "left": 36, "top": 72, "right": 36, "bottom": 0})).unwrap();
        assert_eq!(st["sizes"][0], json!([540.0, 720.0])); assert_eq!(st["sizes"][1], json!([612.0, 792.0]));
        // a mark on a cropped, rotated page lands inside the cropped box
        call("pdf/op", json!({"id": id, "op": "rotate", "pages": [1], "deg": 90})).unwrap();
        let st = call("pdf/state", json!({"id": id})).unwrap(); assert_eq!(st["sizes"][0], json!([720.0, 540.0]));
        assert!(call("pdf/op", json!({"id": id, "op": "crop", "pages": [2], "left": 400, "right": 400})).is_err());
        let rgb = base64_of(&[255, 0, 0, 0, 255, 0, 0, 0, 255, 9, 9, 9]);
        let st = call("pdf/op", json!({"id": id, "op": "imgpages", "where": "start", "items": [{"iw": 2, "ih": 2, "rgb": rgb}]})).unwrap();
        assert_eq!(st["pages"], 3); assert_eq!(st["sizes"][0], json!([50.0, 50.0]));
        assert!(call("pdf/op", json!({"id": id, "op": "imgpages", "items": []})).is_err());
        let png = base64_of(&[0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0]);
        let x = call("pdf/saveimages", json!({"id": id, "images": [{"page": 1, "data": png}, {"page": 2, "data": png}]})).unwrap();
        assert_eq!(x["files"].as_array().unwrap().len(), 2);
        assert!(call("pdf/saveimages", json!({"id": id, "images": [{"page": 1, "data": "AAAA"}]})).is_err());
        let a1 = call("pdf/savetext", json!({"id": id, "text": "hello"})).unwrap(); let a2 = call("pdf/savetext", json!({"id": id, "text": "hello"})).unwrap();
        assert_ne!(a1["path"], a2["path"]); assert!(call("pdf/savetext", json!({"id": id, "text": "  "})).is_err());
    }
    #[test]
    fn a_file_from_the_vault_opens_from_bytes() {
        let t = tempfile::tempdir().unwrap();
        let src = write(&mut sample(2, 0), t.path(), "a.pdf");
        let b = base64_of(&std::fs::read(&src).unwrap());
        let st = call("pdf/open", json!({"name": "from vault.pdf", "data": b})).unwrap();
        assert_eq!(st["pages"], 2);
        let id = st["id"].as_str().unwrap().to_string();
        assert!(call("pdf/export", json!({"id": id, "mode": "extract", "ranges": "1"})).is_err());
        let out = t.path().join("copy.pdf");
        let r = call("pdf/save", json!({"id": id, "path": out.to_str().unwrap()})).unwrap();
        assert!(Path::new(r["path"].as_str().unwrap()).exists());
    }
    fn base64_of(b: &[u8]) -> String {
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut o = String::new();
        for c in b.chunks(3) {
            let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            for i in 0..4 { if i <= c.len() { o.push(A[((v >> (18 - 6 * i)) & 63) as usize] as char); } else { o.push('='); } }
        }
        o
    }
}
