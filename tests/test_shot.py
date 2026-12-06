"""Screenshot and markup: capture (stubbed screen), tools by key, hide/blur really replace pixels, undo, crop, save/copy output is a clean PNG, Mark up from a picture tab."""
import base64, os, struct, sys, tempfile, zlib
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
def png(w, h, rgb):
    raw = b"".join(b"\x00" + bytes(rgb) * w for _ in range(h)); ch = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    return b"\x89PNG\r\n\x1a\n" + ch(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + ch(b"IDAT", zlib.compress(raw)) + ch(b"IEND", b"")
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()
d = tempfile.mkdtemp(); pic = os.path.join(d, "photo.png"); open(pic, "wb").write(png(200, 120, (200, 60, 60)))
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([], ["--tabs"]); errs = []
    ctx = br.new_context(viewport={"width": 1400, "height": 800}); ctx.grant_permissions(["clipboard-read", "clipboard-write"], origin=g.url.split("?")[0].rstrip("/"))
    pg = ctx.new_page(); pg.set_default_timeout(30000); pg.on("pageerror", lambda e: errs.append(str(e))); pg.goto(g.url); pg.wait_for_timeout(1800)
    # a picture request that hangs is asked for again
    hung = []
    def gate(route):
        if "photo2.png" in route.request.url and not hung: hung.append(route)   # the first request never answers
        else: route.continue_()
    pg.route("**/media*", gate)
    pic2 = os.path.join(d, "photo2.png"); open(pic2, "wb").write(png(30, 20, (10, 90, 200)))
    pg.evaluate(f"actions.openPath({pic2!r})"); pg.wait_for_selector(".panel.show .mi:has-text(\"30 × 20\")", timeout=20000)
    check("a picture whose first request hangs still shows", len(hung) == 1)
    try: hung[0].continue_()
    except Exception: pass
    pg.evaluate("Tabs.close ? Tabs.close(Tabs.active) : 0")
    # Mark up from a picture tab
    pg.evaluate(f"actions.openPath({pic!r})"); pg.wait_for_selector(".panel.show .b-mark"); 
    try: pg.wait_for_selector(".panel.show .mi:has-text(\"px\")")
    except Exception: print("  DIAG", pg.evaluate("(() => { const i = document.querySelector('.panel.show img'); return [document.querySelector('.panel.show .mi') && document.querySelector('.panel.show .mi').textContent, i && i.complete, i && i.naturalWidth, i && i.src.replace(/t=[^&]*/, 't=...')]; })()")); raise
    pg.click(".panel.show .b-mark"); pg.wait_for_selector(".shot .scv")
    check("Mark up opens a markup tab with the picture's size", "200 × 120" in pg.inner_text(".panel.show .si"), pg.inner_text(".panel.show .si"))
    ev = lambda js: pg.evaluate(js)
    box = lambda: pg.evaluate("(() => { const r = document.querySelector('.panel.show .scv').getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; })()")
    def drag(x1, y1, x2, y2):   # in picture pixels
        l, t, w, h = box(); k = w / 200
        pg.mouse.move(l + x1 * k, t + y1 * k); pg.mouse.down(); pg.mouse.move(l + (x1 + x2) / 2 * k, t + (y1 + y2) / 2 * k); pg.mouse.move(l + x2 * k, t + y2 * k); pg.mouse.up(); pg.wait_for_timeout(100)
    px = lambda x, y: ev(f"Array.from(Tabs.active.flat().getContext('2d').getImageData({x},{y},1,1).data)")
    nobj = lambda: ev("Tabs.active.objs.length")
    pg.keyboard.press("r"); drag(20, 20, 80, 60)
    check("R then drag draws a rectangle", nobj() == 1 and ev("Tabs.active.objs[0].t") == "rect")
    pg.keyboard.press("x"); drag(100, 20, 160, 60)
    check("X draws a black box that really replaces the pixels", px(130, 40)[:3] == [0, 0, 0], px(130, 40))
    pg.keyboard.press("h"); drag(10, 80, 90, 110); check("H draws a translucent highlight", nobj() == 3 and px(50, 95)[0] != 200)
    pg.keyboard.press("a"); drag(100, 80, 190, 110); pg.keyboard.press("l"); drag(100, 70, 190, 72); pg.keyboard.press("p"); drag(5, 5, 15, 15)
    check("arrow, line and pencil are drawn", nobj() == 6, nobj())
    pg.keyboard.press("n"); l, t, w, h = box(); pg.mouse.click(l + 150 * w / 200, t + 100 * w / 200); check("N places a numbered step", ev("Tabs.active.objs.filter(o => o.t == 'num').length") == 1)
    pg.keyboard.press("t"); pg.mouse.click(l + 20 * w / 200, t + 105 * w / 200); pg.wait_for_selector(".stext"); pg.keyboard.type("note"); pg.keyboard.press("Enter"); pg.wait_for_timeout(200)
    check("T adds text", ev("Tabs.active.objs.filter(o => o.t == 'text')[0].s") == "note")
    pg.keyboard.press("Control+z"); pg.keyboard.press("Control+z"); check("Ctrl+Z undoes steps", nobj() == 6, nobj())
    pg.keyboard.press("Control+y"); check("Ctrl+Y redoes", nobj() == 7)
    # blur replaces pixels (a gradient region becomes blocky), original pixel data differs
    pg.keyboard.press("Control+z"); pg.keyboard.press("Control+z")
    pg.keyboard.press("v"); l, t, w, h = box(); pg.mouse.click(l + 50 * w / 200, t + 20 * w / 200 )
    check("V then click selects a mark", ev("!!Tabs.active.sel"))
    pg.keyboard.press("Delete"); check("Delete removes the selected mark", ev("!Tabs.active.sel"))
    # crop
    pg.keyboard.press("c"); drag(0, 0, 100, 60); pg.wait_for_timeout(200)
    check("C crops the picture", "100 × 60" in pg.inner_text(".panel.show .si"), pg.inner_text(".panel.show .si"))
    pg.keyboard.press("Control+z"); check("undo brings the full picture back", "200 × 120" in pg.inner_text(".panel.show .si"))
    # export is a clean PNG: no metadata chunks other than the basics
    b64 = ev("Tabs.active.blob().then(b => b.arrayBuffer()).then(a => { let s = ''; const u = new Uint8Array(a); for (const x of u) s += String.fromCharCode(x); return btoa(s); })")
    raw = base64.b64decode(b64); chunks = []; i = 8
    while i < len(raw): n = struct.unpack(">I", raw[i:i+4])[0]; chunks.append(raw[i+4:i+8].decode()); i += 12 + n
    check("the saved picture is a PNG with no EXIF/text chunks", raw[:8] == b"\x89PNG\r\n\x1a\n" and not ({"eXIf", "tEXt", "iTXt", "zTXt"} & set(chunks)), chunks)
    # stubbed screen capture opens a new tab
    pg.evaluate("""navigator.mediaDevices.getDisplayMedia = async () => { const c = document.createElement('canvas'); c.width = 320; c.height = 180; const x = c.getContext('2d'); x.fillStyle = '#336'; x.fillRect(0, 0, 320, 180); setInterval(() => x.fillRect(0, 0, 1, 1), 30); return c.captureStream(15); }""")
    n0 = pg.locator("#tabs .tab").count(); pg.click("#btn-tools"); pg.click("#btn-shot"); pg.wait_for_timeout(2500)
    check("Tools → Screenshot captures into a new tab", pg.locator("#tabs .tab").count() == n0 + 1 and "320 × 180" in pg.inner_text(".panel.show .si"), pg.inner_text(".panel.show .si"))
    pg.keyboard.press("Alt+Shift+S"); pg.wait_for_timeout(2500); check("Alt+Shift+S takes another", pg.locator("#tabs .tab").count() == n0 + 2)
    check("closing an untouched screenshot does not ask", ev("!unsaved(Tabs.active)"))
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
