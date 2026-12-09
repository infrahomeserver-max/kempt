//! Screenshots taken by Kempt itself: the screen is grabbed first and shown frozen over everything, then you drag the
//! area you want or click a window, and only that part goes to the picture editor. Escape or a right click cancels.
//!
//! On Linux with X11 this talks to the X server directly (no helper program, no browser "share your screen" question). Elsewhere
//! (Wayland, Windows) [`take`] says it cannot, and the interface falls back to the browser's screen picker. On a Mac the system's own
//! `screencapture -i` does the selecting.

use std::io::Write;

/// A finished screenshot as PNG bytes.
pub struct Shot {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// What [`take`] can end with.
pub enum Outcome {
    Taken(Shot),
    Cancelled,
    /// this desktop cannot be captured from here; the reason is for the person
    Unsupported(String),
}

/// What to take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// freeze the screen and let the person drag an area, click a window or pick a screen
    Choose,
    /// one screen (monitor), counted from 1, left to right
    Screen(usize),
    /// all screens together
    All,
}

impl Pick {
    /// `--screen` on the command line: a number, or "all"
    pub fn parse(s: &str) -> Result<Pick, String> {
        let s = s.trim().to_ascii_lowercase();
        if s == "all" {
            return Ok(Pick::All);
        }
        match s.parse::<usize>() {
            Ok(n) if n >= 1 => Ok(Pick::Screen(n)),
            _ => Err(format!("--screen takes a screen number (1, 2, ...) or 'all', not '{s}'")),
        }
    }
}

/// The screens (monitors) as Kempt numbers them: left to right, then top to bottom. (area, is it the primary screen)
pub fn screens() -> Result<Vec<(Rect, bool)>, String> {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("DISPLAY").is_none() {
            return Err("No X11 display.".into());
        }
        x11::list_screens().map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err("Listing screens works on Linux with X11.".into())
    }
}

/// Grab the screen and let the person choose an area or a window (or take a given screen at once). Blocks until done or cancelled.
pub fn take(pick: Pick) -> Outcome {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("DISPLAY").is_none() {
            return Outcome::Unsupported("No X11 display: on Wayland the screenshot uses the browser's screen picker.".into());
        }
        if std::env::var("XDG_SESSION_TYPE").map(|s| s == "wayland").unwrap_or(false) && std::env::var_os("KEMPT_SHOT_X11").is_none() {
            // XWayland only shows X11 windows, so a grab there would come out mostly black
            return Outcome::Unsupported("This is a Wayland session: the screenshot uses the browser's screen picker.".into());
        }
        match x11::take(pick) {
            Ok(Some(s)) => Outcome::Taken(s),
            Ok(None) => Outcome::Cancelled,
            Err(e) => Outcome::Unsupported(format!("Could not capture the screen: {e}")),
        }
    }
    #[cfg(target_os = "macos")]
    {
        let p = std::env::temp_dir().join(format!("kempt-shot-{}.png", std::process::id()));
        let mut cmd = std::process::Command::new("screencapture");
        cmd.arg("-x");
        match pick {
            Pick::Choose => {
                cmd.arg("-i");
            }
            Pick::Screen(n) => {
                cmd.arg(format!("-D{n}"));
            }
            Pick::All => {}
        }
        let ok = cmd.arg(&p).status().map(|s| s.success()).unwrap_or(false);
        let r = match std::fs::read(&p) {
            Ok(b) if ok && b.len() > 24 => {
                let (w, h) = png_size(&b).unwrap_or((0, 0));
                Outcome::Taken(Shot { png: b, width: w, height: h })
            }
            _ => Outcome::Cancelled,
        };
        let _ = std::fs::remove_file(&p);
        r
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = pick;
        Outcome::Unsupported("Kempt uses the browser's screen picker here.".into())
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn b64(b: &[u8]) -> String {
    let mut o = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            o.push(if i <= c.len() { B64[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    o
}

pub fn unb64(s: &str) -> Option<Vec<u8>> {
    let s = s.trim_end_matches('=');
    let mut o = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for ch in s.bytes() {
        let v = B64.iter().position(|x| *x == ch)? as u32;
        acc = acc << 6 | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            o.push((acc >> bits) as u8);
        }
    }
    Some(o)
}

/// width and height from a PNG header
pub fn png_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() < 24 || &b[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    Some((u32::from_be_bytes(b[16..20].try_into().ok()?), u32::from_be_bytes(b[20..24].try_into().ok()?)))
}

/// Encode 8-bit RGBA pixels as a PNG (fast compression: screenshots are mostly flat colour and compress well anyway).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn encode_png(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut c = flate2::Crc::new();
        c.update(kind);
        c.update(data);
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        out.extend_from_slice(&c.sum().to_be_bytes());
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8 bits, RGBA, deflate, no filter method, no interlace
    chunk(&mut out, b"IHDR", &ihdr);
    let row = w as usize * 4;
    let mut z = flate2::write::ZlibEncoder::new(Vec::with_capacity(rgba.len() / 4), flate2::Compression::fast());
    let mut prev: Vec<u8> = vec![0; row];
    let mut line = vec![0u8; row + 1];
    for y in 0..h as usize {
        let cur = &rgba[y * row..(y + 1) * row];
        // filter "Up": identical rows (common in screenshots) become zeros
        line[0] = 2;
        for i in 0..row {
            line[i + 1] = cur[i].wrapping_sub(prev[i]);
        }
        let _ = z.write_all(&line);
        prev.copy_from_slice(cur);
    }
    let data = z.finish().unwrap_or_default();
    chunk(&mut out, b"IDAT", &data);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// A rectangle on the screen.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
impl Rect {
    pub fn from_points(a: (i32, i32), b: (i32, i32)) -> Rect {
        Rect { x: a.0.min(b.0), y: a.1.min(b.1), w: (a.0 - b.0).abs() + 1, h: (a.1 - b.1).abs() + 1 }
    }
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    /// the part inside a w x h screen (None when nothing is left)
    pub fn clip(&self, sw: i32, sh: i32) -> Option<Rect> {
        let x0 = self.x.max(0);
        let y0 = self.y.max(0);
        let x1 = (self.x + self.w).min(sw);
        let y1 = (self.y + self.h).min(sh);
        (x1 > x0 && y1 > y0).then(|| Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 })
    }
    pub fn union(&self, o: &Rect) -> Rect {
        let x0 = self.x.min(o.x);
        let y0 = self.y.min(o.y);
        Rect { x: x0, y: y0, w: (self.x + self.w).max(o.x + o.w) - x0, h: (self.y + self.h).max(o.y + o.h) - y0 }
    }
}

/// Cut a rectangle out of RGBA pixels.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn crop(rgba: &[u8], sw: u32, r: Rect) -> Vec<u8> {
    let mut out = Vec::with_capacity((r.w * r.h * 4) as usize);
    for y in r.y..r.y + r.h {
        let s = (y as usize * sw as usize + r.x as usize) * 4;
        out.extend_from_slice(&rgba[s..s + r.w as usize * 4]);
    }
    out
}

/// The darker copy shown outside the selection.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn dim(rgba: &mut [u8]) {
    for p in rgba.chunks_exact_mut(4) {
        p[0] = (p[0] as u16 * 5 / 11) as u8;
        p[1] = (p[1] as u16 * 5 / 11) as u8;
        p[2] = (p[2] as u16 * 5 / 11) as u8;
    }
}

#[cfg(target_os = "linux")]
mod x11 {
    use super::{Rect, Shot, crop, dim, encode_png};
    use x11rb::connection::{Connection, RequestConnection};
    use x11rb::protocol::xproto::*;
    use x11rb::rust_connection::RustConnection;
    use x11rb::wrapper::ConnectionExt as _;

    type Res<T> = Result<T, Box<dyn std::error::Error>>;

    /// what the screen looks like in memory and how to turn it into RGBA
    struct Fmt {
        bpp: usize,
        masks: [u32; 3],
        msb: bool,
    }

    fn shift(m: u32) -> (u32, u32) {
        if m == 0 { (0, 0) } else { (m.trailing_zeros(), 32 - m.leading_zeros() - m.trailing_zeros()) }
    }

    fn to_rgba(data: &[u8], w: usize, h: usize, f: &Fmt) -> Res<Vec<u8>> {
        let bytes = f.bpp / 8;
        if !(bytes == 4 || bytes == 3 || bytes == 2) {
            return Err(format!("unsupported screen format ({} bits per pixel)", f.bpp).into());
        }
        let stride = data.len() / h.max(1);
        let sh: Vec<(u32, u32)> = f.masks.iter().map(|m| shift(*m)).collect();
        let mut out = vec![255u8; w * h * 4];
        for y in 0..h {
            let row = &data[y * stride..];
            for x in 0..w {
                let p = &row[x * bytes..x * bytes + bytes];
                let v: u32 = match (bytes, f.msb) {
                    (4, false) => u32::from_le_bytes([p[0], p[1], p[2], p[3]]),
                    (4, true) => u32::from_be_bytes([p[0], p[1], p[2], p[3]]),
                    (3, false) => u32::from_le_bytes([p[0], p[1], p[2], 0]),
                    (3, true) => u32::from_be_bytes([0, p[0], p[1], p[2]]),
                    (_, false) => u16::from_le_bytes([p[0], p[1]]) as u32,
                    (_, true) => u16::from_be_bytes([p[0], p[1]]) as u32,
                };
                let o = &mut out[(y * w + x) * 4..(y * w + x) * 4 + 3];
                for c in 0..3 {
                    let (s, n) = sh[c];
                    let raw = (v & f.masks[c]) >> s;
                    o[c] = if n >= 8 { (raw >> (n - 8)) as u8 } else if n == 0 { 0 } else { ((raw * 255) / ((1 << n) - 1)) as u8 };
                }
            }
        }
        Ok(out)
    }

    fn from_rgba(rgba: &[u8], f: &Fmt) -> Vec<u8> {
        // back to the screen's own format, for the frozen picture shown during the selection
        let bytes = f.bpp / 8;
        let sh: Vec<(u32, u32)> = f.masks.iter().map(|m| shift(*m)).collect();
        let mut out = Vec::with_capacity(rgba.len() / 4 * bytes);
        for p in rgba.chunks_exact(4) {
            let mut v = 0u32;
            for c in 0..3 {
                let (s, n) = sh[c];
                let raw = if n >= 8 { (p[c] as u32) << (n - 8) } else { (p[c] as u32 * ((1 << n) - 1)) / 255 };
                v |= (raw << s) & f.masks[c];
            }
            match (bytes, f.msb) {
                (4, false) => out.extend_from_slice(&v.to_le_bytes()),
                (4, true) => out.extend_from_slice(&v.to_be_bytes()),
                (3, false) => out.extend_from_slice(&v.to_le_bytes()[..3]),
                (3, true) => out.extend_from_slice(&v.to_be_bytes()[1..]),
                (_, false) => out.extend_from_slice(&(v as u16).to_le_bytes()),
                (_, true) => out.extend_from_slice(&(v as u16).to_be_bytes()),
            }
        }
        out
    }

    /// upload pixels to a pixmap in pieces small enough for one request
    fn put(c: &RustConnection, pm: Pixmap, gc: Gcontext, depth: u8, w: u16, h: u16, data: &[u8], f: &Fmt) -> Res<()> {
        let pad = c.setup().bitmap_format_scanline_pad as usize;
        let row = w as usize * f.bpp / 8;
        let stride = row.div_ceil(pad / 8) * (pad / 8);
        let max = c.maximum_request_bytes().saturating_sub(64).max(stride);
        let rows = (max / stride).max(1);
        let mut y = 0usize;
        let mut buf = Vec::new();
        while y < h as usize {
            let n = rows.min(h as usize - y);
            buf.clear();
            for r in y..y + n {
                buf.extend_from_slice(&data[r * row..(r + 1) * row]);
                buf.resize(buf.len() + (stride - row), 0);
            }
            c.put_image(ImageFormat::Z_PIXMAP, pm, gc, w, n as u16, 0, y as i16, 0, depth, &buf)?;
            y += n;
        }
        Ok(())
    }

    fn atom(c: &RustConnection, name: &str) -> Res<Atom> {
        Ok(c.intern_atom(false, name.as_bytes())?.reply()?.atom)
    }

    fn card32s(c: &RustConnection, w: Window, a: Atom) -> Vec<u32> {
        c.get_property(false, w, a, AtomEnum::ANY, 0, 1024)
            .ok()
            .and_then(|r| r.reply().ok())
            .and_then(|r| r.value32().map(|v| v.collect()))
            .unwrap_or_default()
    }

    /// the visible application windows, topmost first, with the area a person would call "the window" (title bar in, shadow out)
    fn windows(c: &RustConnection, root: Window) -> Vec<Rect> {
        let (Ok(stack), Ok(fe), Ok(gfe), Ok(st), Ok(hid)) = (
            atom(c, "_NET_CLIENT_LIST_STACKING"),
            atom(c, "_NET_FRAME_EXTENTS"),
            atom(c, "_GTK_FRAME_EXTENTS"),
            atom(c, "_NET_WM_STATE"),
            atom(c, "_NET_WM_STATE_HIDDEN"),
        ) else {
            return Vec::new();
        };
        let mut ids = card32s(c, root, stack);
        if ids.is_empty() {
            // no window manager list: fall back to the root's children (bottom to top)
            ids = c.query_tree(root).ok().and_then(|r| r.reply().ok()).map(|r| r.children).unwrap_or_default();
        }
        let mut out = Vec::new();
        for w in ids.into_iter().rev() {
            let Some(a) = c.get_window_attributes(w).ok().and_then(|r| r.reply().ok()) else { continue };
            if a.map_state != MapState::VIEWABLE {
                continue;
            }
            if card32s(c, w, st).contains(&hid) {
                continue;
            }
            let Some(g) = c.get_geometry(w).ok().and_then(|r| r.reply().ok()) else { continue };
            let Some(t) = c.translate_coordinates(w, root, 0, 0).ok().and_then(|r| r.reply().ok()) else { continue };
            let mut r = Rect { x: t.dst_x as i32, y: t.dst_y as i32, w: g.width as i32, h: g.height as i32 };
            let gtk = card32s(c, w, gfe);
            let net = card32s(c, w, fe);
            if gtk.len() == 4 {
                // client-side decorations: the window includes its shadow
                r = Rect { x: r.x + gtk[0] as i32, y: r.y + gtk[2] as i32, w: r.w - (gtk[0] + gtk[1]) as i32, h: r.h - (gtk[2] + gtk[3]) as i32 };
            } else if net.len() == 4 {
                // the window manager's title bar and border sit around it
                r = Rect { x: r.x - net[0] as i32, y: r.y - net[2] as i32, w: r.w + (net[0] + net[1]) as i32, h: r.h + (net[2] + net[3]) as i32 };
            }
            if r.w > 8 && r.h > 8 {
                out.push(r);
            }
        }
        out
    }

    fn keycodes(c: &RustConnection, keysyms: &[u32]) -> Vec<Keycode> {
        let s = c.setup();
        let (min, max) = (s.min_keycode, s.max_keycode);
        let Some(m) = c.get_keyboard_mapping(min, max - min + 1).ok().and_then(|r| r.reply().ok()) else { return Vec::new() };
        let per = m.keysyms_per_keycode as usize;
        let mut out = Vec::new();
        for (i, ks) in m.keysyms.chunks(per.max(1)).enumerate() {
            if ks.iter().any(|k| keysyms.contains(k)) {
                out.push(min + i as u8);
            }
        }
        out
    }

    /// the monitors from RandR, numbered left to right (then top to bottom); the whole screen when RandR has none
    fn monitors(c: &RustConnection, root: Window, sw: i32, sh: i32) -> Vec<(Rect, bool)> {
        use x11rb::protocol::randr::ConnectionExt as _;
        let mut v: Vec<(Rect, bool)> = c
            .randr_get_monitors(root, true)
            .ok()
            .and_then(|r| r.reply().ok())
            .map(|r| {
                r.monitors
                    .iter()
                    .filter_map(|m| Rect { x: m.x as i32, y: m.y as i32, w: m.width as i32, h: m.height as i32 }.clip(sw, sh).map(|r| (r, m.primary)))
                    .collect()
            })
            .unwrap_or_default();
        v.sort_by_key(|(r, _)| (r.x, r.y));
        v.dedup_by_key(|(r, _)| *r);
        // a "monitor" that holds two or more of the others (the whole desktop, as Xvfb and some setups list it) is not a screen
        let inside = |a: &Rect, b: &Rect| a != b && b.x >= a.x && b.y >= a.y && b.x + b.w <= a.x + a.w && b.y + b.h <= a.y + a.h;
        let all = v.clone();
        v.retain(|(a, _)| all.iter().filter(|(b, _)| inside(a, b)).count() < 2);
        if v.is_empty() {
            v.push((Rect { x: 0, y: 0, w: sw, h: sh }, true));
        }
        v
    }

    pub fn list_screens() -> Res<Vec<(Rect, bool)>> {
        let (c, n) = x11rb::connect(None)?;
        let scr = &c.setup().roots[n];
        Ok(monitors(&c, scr.root, scr.width_in_pixels as i32, scr.height_in_pixels as i32))
    }

    /// what a held mouse button is doing: a new area from a point, moving the area, or resizing it at some sides
    #[derive(Clone, Copy)]
    enum Op {
        Fresh(i32, i32),
        Move(i32, i32, Rect),
        /// sides (1 left, 2 top, 4 right, 8 bottom), the area when it started, where it started
        Size(u8, Rect, i32, i32),
    }

    /// where (x, y) is on the area: Some(0) inside, Some(sides) on a side or corner (a few pixels either way), None outside
    fn zone(r: &Rect, x: i32, y: i32) -> Option<u8> {
        let t = 7;
        if x < r.x - t || x > r.x + r.w + t || y < r.y - t || y > r.y + r.h + t {
            return None;
        }
        let mut m = 0u8;
        if (x - r.x).abs() <= t { m |= 1; }
        if (x - (r.x + r.w)).abs() <= t { m |= 4; }
        if (y - r.y).abs() <= t { m |= 2; }
        if (y - (r.y + r.h)).abs() <= t { m |= 8; }
        if m & 5 == 5 { m &= !1; } // a very thin area: prefer the right and bottom sides
        if m & 10 == 10 { m &= !2; }
        if m == 0 && !r.contains(x, y) { return None; }
        Some(m)
    }

    /// the 8 handles: corners and the middle of each side
    fn handle_points(r: &Rect) -> [(i32, i32); 8] {
        let (l, t, rr, b, cx, cy) = (r.x, r.y, r.x + r.w - 1, r.y + r.h - 1, r.x + r.w / 2, r.y + r.h / 2);
        [(l, t), (cx, t), (rr, t), (rr, cy), (rr, b), (cx, b), (l, b), (l, cy)]
    }

    pub fn take(pick: super::Pick) -> Res<Option<Shot>> {
        use super::Pick;
        let (c, n) = x11rb::connect(None)?;
        let scr = c.setup().roots[n].clone();
        let (root, sw, sh, depth) = (scr.root, scr.width_in_pixels, scr.height_in_pixels, scr.root_depth);
        let mons: Vec<Rect> = monitors(&c, root, sw as i32, sh as i32).into_iter().map(|m| m.0).collect();
        let full = Rect { x: 0, y: 0, w: sw as i32, h: sh as i32 };
        let fixed = match pick {
            Pick::All => Some(full),
            Pick::Screen(i) => Some(*mons.get(i - 1).ok_or_else(|| format!("there is no screen {i}: this computer has {} (see kempt shot --list-screens)", mons.len()))?),
            Pick::Choose if std::env::var_os("KEMPT_SHOT_FULL").is_some() => Some(full),   // tests, or a "whole screen" shortcut
            Pick::Choose => None,
        };
        let wins = windows(&c, root);
        // the screen as it is right now
        let img = c.get_image(ImageFormat::Z_PIXMAP, root, 0, 0, sw, sh, !0)?.reply()?;
        let vis = scr
            .allowed_depths
            .iter()
            .flat_map(|d| d.visuals.iter())
            .find(|v| v.visual_id == img.visual)
            .ok_or("unknown screen colour format")?;
        let bpp = c.setup().pixmap_formats.iter().find(|f| f.depth == img.depth).map(|f| f.bits_per_pixel as usize).ok_or("unknown pixel size")?;
        let f = Fmt { bpp, masks: [vis.red_mask, vis.green_mask, vis.blue_mask], msb: c.setup().image_byte_order == ImageOrder::MSB_FIRST };
        let rgba = to_rgba(&img.data, sw as usize, sh as usize, &f)?;
        drop(img);

        if let Some(r) = fixed {
            // no selection: one screen, or all of them
            let part = if r == full { rgba } else { crop(&rgba, sw as u32, r) };
            return Ok(Some(Shot { png: encode_png(r.w as u32, r.h as u32, &part), width: r.w as u32, height: r.h as u32 }));
        }

        // two frozen copies on the X server: bright (the selection) and dimmed (everything else)
        let gc = c.generate_id()?;
        let bright = c.generate_id()?;
        let dark = c.generate_id()?;
        c.create_pixmap(depth, bright, root, sw, sh)?;
        c.create_pixmap(depth, dark, root, sw, sh)?;
        c.create_gc(gc, bright, &CreateGCAux::new().graphics_exposures(0))?;
        put(&c, bright, gc, depth, sw, sh, &from_rgba(&rgba, &f), &f)?;
        let mut d = rgba.clone();
        dim(&mut d);
        put(&c, dark, gc, depth, sw, sh, &from_rgba(&d, &f), &f)?;
        drop(d);

        let accent = {
            // Kempt's accent, #22c4ea, in the screen's format
            let px = from_rgba(&[0x22, 0xc4, 0xea, 255], &f);
            let mut b = [0u8; 4];
            b[..px.len()].copy_from_slice(&px);
            if f.msb { u32::from_be_bytes(b) >> (8 * (4 - px.len())) } else { u32::from_le_bytes(b) }
        };
        let pen = c.generate_id()?;
        c.create_gc(pen, bright, &CreateGCAux::new().foreground(accent).line_width(2).graphics_exposures(0))?;
        let font = c.generate_id()?;
        let label = c.generate_id()?;
        let have_font = c.open_font(font, b"fixed")?.check().is_ok();
        c.create_gc(label, bright, &CreateGCAux::new().foreground(scr.white_pixel).background(scr.black_pixel).graphics_exposures(0).font(if have_font { Some(font) } else { None }))?;

        if have_font {
            // what to do, once per screen on both copies (so it stays put, also where the highlight is)
            for (i, m) in mons.iter().enumerate() {
                let hint = if mons.len() > 1 {
                    format!("  Screen {}:  drag an area (then adjust it) or click a window.  Enter: take.  1-{}: that screen.  A: all screens.  Esc: cancel.  ", i + 1, mons.len())
                } else {
                    "  Drag an area (then adjust it) or click a window.  Enter: take (no area: whole screen).  Esc or right click: cancel.  ".to_string()
                };
                let x = m.x + (m.w - hint.len() as i32 * 6).max(8) / 2;
                for pm in [dark, bright] {
                    c.image_text8(pm, label, x as i16, (m.y + 22) as i16, hint.as_bytes())?;
                }
            }
        }
        // a borderless window over everything, showing the frozen screen
        let win = c.generate_id()?;
        let cursor_font = c.generate_id()?;
        let cursor = c.generate_id()?;
        c.open_font(cursor_font, b"cursor")?;
        c.create_glyph_cursor(cursor, cursor_font, cursor_font, 34, 35, 0, 0, 0, 0xffff, 0xffff, 0xffff)?; // XC_crosshair
        // pointers over a selection: move (fleur), the four sides, the four corners
        let mut shapes: Vec<(u8, Cursor)> = Vec::new();
        for (m, glyph) in [(0u8, 52u16), (1, 70), (4, 96), (2, 138), (8, 16), (3, 134), (6, 136), (9, 12), (12, 14)] {
            let cid = c.generate_id()?;
            c.create_glyph_cursor(cid, cursor_font, cursor_font, glyph, glyph + 1, 0, 0, 0, 0xffff, 0xffff, 0xffff)?;
            shapes.push((m, cid));
        }
        c.create_window(
            depth,
            win,
            root,
            0,
            0,
            sw,
            sh,
            0,
            WindowClass::INPUT_OUTPUT,
            scr.root_visual,
            &CreateWindowAux::new()
                .background_pixmap(dark)
                .override_redirect(1)
                .cursor(cursor)
                .event_mask(EventMask::EXPOSURE | EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION | EventMask::KEY_PRESS),
        )?;
        c.change_property8(PropMode::REPLACE, win, AtomEnum::WM_NAME, AtomEnum::STRING, b"Kempt screenshot")?;
        c.change_property8(PropMode::REPLACE, win, AtomEnum::WM_CLASS, AtomEnum::STRING, b"kempt-shot\0Kempt\0")?;
        c.map_window(win)?;
        c.flush()?;
        // the tray menu or a key shortcut may still hold the pointer for a moment
        let mut grabbed = false;
        for _ in 0..40 {
            let p = c.grab_pointer(false, win, EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION, GrabMode::ASYNC, GrabMode::ASYNC, win, cursor, x11rb::CURRENT_TIME)?.reply()?;
            let k = c.grab_keyboard(false, win, x11rb::CURRENT_TIME, GrabMode::ASYNC, GrabMode::ASYNC)?.reply()?;
            if p.status == GrabStatus::SUCCESS && k.status == GrabStatus::SUCCESS {
                grabbed = true;
                break;
            }
            let _ = c.ungrab_pointer(x11rb::CURRENT_TIME);
            let _ = c.ungrab_keyboard(x11rb::CURRENT_TIME);
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let _ = c.set_input_focus(InputFocus::PARENT, win, x11rb::CURRENT_TIME);
        let esc = keycodes(&c, &[0xff1b]); // Escape
        let enter = keycodes(&c, &[0xff0d, 0xff8d, 0x20]); // Return, keypad Enter, space: the screen under the mouse
        let all_key = keycodes(&c, &[0x61, 0x41]); // A: all screens
        let arrows: Vec<Vec<Keycode>> = [0xff51u32, 0xff52, 0xff53, 0xff54].iter().map(|k| keycodes(&c, &[*k])).collect(); // left up right down
        let digits: Vec<Vec<Keycode>> = (0..9u32).map(|i| keycodes(&c, &[0x31 + i, 0xffb1 + i])).collect(); // 1-9, also on the keypad
        let mut ptr = c.query_pointer(root).ok().and_then(|r| r.reply().ok()).map(|p| (p.root_x as i32, p.root_y as i32)).unwrap_or((0, 0));
        let screen_at = |x: i32, y: i32| mons.iter().find(|m| m.contains(x, y)).copied().unwrap_or(full);
        let mut shown: Option<Rect> = None; // what is drawn bright right now (plus its label)
        let mut dragging = false;
        let mut hover: Option<Rect> = None;
        let mut result: Option<Rect> = None;
        let mut cur: Option<Rect> = None; // what is highlighted now
        // after a drag the area stays and can be adjusted (like screenshot tools): moved, resized at its sides and corners, nudged with the
        // arrow keys; Enter or a double click takes it
        let mut sel: Option<Rect> = None;
        let mut op: Option<Op> = None;
        let mut last_click: Option<(u32, i32, i32)> = None;
        let mut pointer_shape: Option<u8> = None;

        let draw = |c: &RustConnection, shown: &mut Option<Rect>, r: Option<Rect>, handles: bool| -> Res<()> {
            // put back the dimmed picture where the last selection was, then draw the new one bright with a frame and its size
            if let Some(o) = shown.take() {
                c.clear_area(false, win, o.x as i16, o.y as i16, o.w as u16, o.h as u16)?;
            }
            if let Some(r) = r.and_then(|r| r.clip(sw as i32, sh as i32)) {
                c.copy_area(bright, win, gc, r.x as i16, r.y as i16, r.x as i16, r.y as i16, r.w as u16, r.h as u16)?;
                c.poly_rectangle(win, pen, &[Rectangle { x: r.x as i16, y: r.y as i16, width: (r.w - 1).max(0) as u16, height: (r.h - 1).max(0) as u16 }])?;
                let text = if handles { format!(" {} x {}   Enter or double-click: take ", r.w, r.h) } else { format!(" {} x {} ", r.w, r.h) };
                let (lx, ly) = (r.x + 4, if r.y > 22 { r.y - 6 } else { r.y + r.h + 16 });
                if have_font {
                    c.image_text8(win, label, lx as i16, ly.min(sh as i32 - 4) as i16, text.as_bytes())?;
                }
                let lab = Rect { x: lx - 2, y: ly.min(sh as i32 - 4) - 16, w: text.len() as i32 * 8 + 8, h: 22 };
                let mut area = Rect { x: r.x - 2, y: r.y - 2, w: r.w + 4, h: r.h + 4 };
                if handles {
                    let boxes: Vec<Rectangle> = handle_points(&r).iter().map(|(x, y)| Rectangle { x: (x - 4) as i16, y: (y - 4) as i16, width: 8, height: 8 }).collect();
                    c.poly_fill_rectangle(win, pen, &boxes)?;
                    c.poly_rectangle(win, label, &boxes)?;
                    area = Rect { x: r.x - 6, y: r.y - 6, w: r.w + 12, h: r.h + 12 };
                }
                *shown = Some(area.union(&lab));
            }
            c.flush()?;
            Ok(())
        };

        if grabbed {
            loop {
                let ev = c.wait_for_event()?;
                use x11rb::protocol::Event;
                match ev {
                    Event::Expose(e) if e.count == 0 => {
                        // the window was (re)drawn with its dimmed background: put the highlight back
                        shown = None;
                        draw(&c, &mut shown, cur, sel.is_some())?;
                    }
                    Event::KeyPress(k) => {
                        if esc.contains(&k.detail) {
                            break;
                        }
                        if enter.contains(&k.detail) {
                            result = Some(sel.unwrap_or_else(|| screen_at(ptr.0, ptr.1)));
                            break;
                        }
                        if let (Some(r), Some(i)) = (sel, arrows.iter().position(|d| d.contains(&k.detail))) {
                            // arrows move the area by a pixel; with Shift they make it bigger or smaller
                            let (dx, dy) = [(-1, 0), (0, -1), (1, 0), (0, 1)][i];
                            let n = if k.state.contains(KeyButMask::SHIFT) {
                                Rect { x: r.x, y: r.y, w: (r.w + dx).max(2), h: (r.h + dy).max(2) }
                            } else {
                                Rect { x: (r.x + dx).clamp(0, sw as i32 - r.w), y: (r.y + dy).clamp(0, sh as i32 - r.h), w: r.w, h: r.h }
                            };
                            sel = n.clip(sw as i32, sh as i32);
                            cur = sel;
                            draw(&c, &mut shown, cur, true)?;
                            continue;
                        }
                        if all_key.contains(&k.detail) {
                            result = Some(full);
                            break;
                        }
                        if let Some(i) = digits.iter().position(|d| d.contains(&k.detail)) {
                            if let Some(m) = mons.get(i) {
                                result = Some(*m);
                                break;
                            }
                        }
                    }
                    Event::ButtonPress(b) => {
                        if b.detail == 3 {
                            break; // right click cancels
                        }
                        if b.detail == 1 {
                            let (x, y) = (b.root_x as i32, b.root_y as i32);
                            if let Some(r) = sel {
                                let double = last_click.is_some_and(|(t, lx, ly)| b.time.wrapping_sub(t) < 400 && (lx - x).abs() < 6 && (ly - y).abs() < 6);
                                if double && r.contains(x, y) {
                                    result = Some(r);
                                    break;
                                }
                                op = Some(match zone(&r, x, y) {
                                    Some(0) => Op::Move(x, y, r),
                                    Some(m) => Op::Size(m, r, x, y),
                                    None => Op::Fresh(x, y),
                                });
                            } else {
                                op = Some(Op::Fresh(x, y));
                            }
                            last_click = Some((b.time, x, y));
                            dragging = false;
                        }
                    }
                    Event::MotionNotify(m) => {
                        let (x, y) = (m.root_x as i32, m.root_y as i32);
                        ptr = (x, y);
                        match op {
                            Some(Op::Fresh(sx, sy)) => {
                                if !dragging && ((x - sx).abs() > 3 || (y - sy).abs() > 3) {
                                    dragging = true;
                                    sel = None;
                                }
                                if dragging {
                                    cur = Some(Rect::from_points((sx, sy), (x, y)));
                                    draw(&c, &mut shown, cur, false)?;
                                }
                            }
                            Some(Op::Move(px, py, r)) => {
                                sel = Some(Rect { x: (r.x + x - px).clamp(0, (sw as i32 - r.w).max(0)), y: (r.y + y - py).clamp(0, (sh as i32 - r.h).max(0)), w: r.w, h: r.h });
                                cur = sel;
                                draw(&c, &mut shown, cur, true)?;
                            }
                            Some(Op::Size(mask, r, px, py)) => {
                                let (dx, dy) = (x - px, y - py);
                                let (mut l, mut t, mut rr, mut bb) = (r.x, r.y, r.x + r.w - 1, r.y + r.h - 1); // corners, both inside the area
                                if mask & 1 != 0 { l += dx; }
                                if mask & 4 != 0 { rr += dx; }
                                if mask & 2 != 0 { t += dy; }
                                if mask & 8 != 0 { bb += dy; }
                                sel = Rect::from_points((l, t), (rr, bb)).clip(sw as i32, sh as i32).filter(|n| n.w >= 2 && n.h >= 2).or(sel);
                                cur = sel;
                                draw(&c, &mut shown, cur, true)?;
                            }
                            None => {
                                if let Some(r) = sel {
                                    // over the selection: show what dragging would do
                                    let z = zone(&r, x, y);
                                    if z != pointer_shape {
                                        pointer_shape = z;
                                        let cid = z.and_then(|z| shapes.iter().find(|(m, _)| *m == z).map(|(_, c)| *c)).unwrap_or(cursor);
                                        let _ = c.change_active_pointer_grab(cid, x11rb::CURRENT_TIME, EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION);
                                        let _ = c.flush();
                                    }
                                } else {
                                    // no button down: light up the window under the pointer (a click takes it); over the bare desktop
                                    // with more than one screen, light up that screen
                                    let h = wins.iter().find(|r| r.contains(x, y)).copied().or_else(|| if mons.len() > 1 { Some(screen_at(x, y)) } else { None });
                                    if h != hover {
                                        hover = h;
                                        cur = h;
                                        draw(&c, &mut shown, cur, false)?;
                                    }
                                }
                            }
                        }
                    }
                    Event::ButtonRelease(b) if b.detail == 1 => {
                        let (x, y) = (b.root_x as i32, b.root_y as i32);
                        match op.take() {
                            Some(Op::Fresh(sx, sy)) => {
                                if dragging {
                                    // keep the area for adjusting
                                    let r = Rect::from_points((sx, sy), (x, y));
                                    sel = r.clip(sw as i32, sh as i32).filter(|n| n.w >= 2 && n.h >= 2);
                                    cur = sel;
                                    pointer_shape = None;
                                    draw(&c, &mut shown, cur, sel.is_some())?;
                                } else if sel.is_some() {
                                    // a click away from the area drops it: back to picking
                                    sel = None;
                                    cur = None;
                                    hover = None;
                                    pointer_shape = None;
                                    let _ = c.change_active_pointer_grab(cursor, x11rb::CURRENT_TIME, EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION);
                                    draw(&c, &mut shown, None, false)?;
                                } else {
                                    result = Some(wins.iter().find(|r| r.contains(x, y)).copied().unwrap_or_else(|| screen_at(x, y)));
                                    break;
                                }
                            }
                            Some(_) => {
                                pointer_shape = None; // the next motion sets the right pointer
                            }
                            None => {}
                        }
                        dragging = false;
                    }
                    _ => {}
                }
            }
        }
        let _ = c.ungrab_pointer(x11rb::CURRENT_TIME);
        let _ = c.ungrab_keyboard(x11rb::CURRENT_TIME);
        let _ = c.destroy_window(win);
        let _ = c.free_pixmap(bright);
        let _ = c.free_pixmap(dark);
        let _ = c.flush();
        if !grabbed {
            return Err("another program holds the mouse; try again".into());
        }
        let Some(r) = result.and_then(|r| r.clip(sw as i32, sh as i32)) else { return Ok(None) };
        if r.w < 2 || r.h < 2 {
            return Ok(None);
        }
        let part = crop(&rgba, sw as u32, r);
        Ok(Some(Shot { png: encode_png(r.w as u32, r.h as u32, &part), width: r.w as u32, height: r.h as u32 }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_round_trip_header_and_crop() {
        let (w, h) = (5u32, 3u32);
        let px: Vec<u8> = (0..w * h * 4).map(|i| (i * 7) as u8).collect();
        let png = encode_png(w, h, &px);
        assert_eq!(png_size(&png), Some((5, 3)));
        // the pixels survive: inflate IDAT and undo the Up filter
        let idat = png.windows(4).position(|x| x == b"IDAT").unwrap();
        let len = u32::from_be_bytes(png[idat - 4..idat].try_into().unwrap()) as usize;
        let mut raw = Vec::new();
        use std::io::Read;
        flate2::read::ZlibDecoder::new(&png[idat + 4..idat + 4 + len]).read_to_end(&mut raw).unwrap();
        let row = (w * 4) as usize;
        let mut prev = vec![0u8; row];
        let mut back = Vec::new();
        for y in 0..h as usize {
            let l = &raw[y * (row + 1)..(y + 1) * (row + 1)];
            assert_eq!(l[0], 2);
            let cur: Vec<u8> = l[1..].iter().zip(&prev).map(|(a, b)| a.wrapping_add(*b)).collect();
            back.extend_from_slice(&cur);
            prev = cur;
        }
        assert_eq!(back, px);
        let r = Rect::from_points((3, 2), (1, 1));
        assert_eq!(r, Rect { x: 1, y: 1, w: 3, h: 2 });
        let c = crop(&px, w, r);
        assert_eq!(c.len(), 3 * 2 * 4);
        assert_eq!(&c[..4], &px[(5 + 1) * 4..(5 + 1) * 4 + 4]);
        assert_eq!(Rect { x: -5, y: 2, w: 10, h: 10 }.clip(5, 3), Some(Rect { x: 0, y: 2, w: 5, h: 1 }));
        assert_eq!(Rect { x: 9, y: 9, w: 2, h: 2 }.clip(5, 3), None);
        for t in [&b""[..], b"a", b"ab", b"abc", b"abcd", &png[..]] {
            assert_eq!(unb64(&b64(t)).unwrap(), t);
        }
        assert_eq!(b64(b"hi!?"), "aGkhPw==");
    }
}
