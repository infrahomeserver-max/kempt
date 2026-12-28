"""PDF tab: pages are drawn, text is found, page tools (turn, delete, undo), marks written into the file, save as a new file,
extract, details, crop, pictures out, password-protected files, closing."""
import shutil
import os, sys, tempfile, glob
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
def until(pg, js, n=100):
    for _ in range(n):
        try:
            if pg.evaluate(js): return True
        except Exception: pass
        pg.wait_for_timeout(100)
    return False
from reportlab.pdfgen import canvas
from pypdf import PdfReader, PdfWriter
d = tempfile.mkdtemp(); cfg = tempfile.mkdtemp(); os.environ["KEMPT_CONFIG_DIR"] = cfg
src = os.path.join(d, "report.pdf")
c = canvas.Canvas(src)
for i in range(1, 4):
    c.setFont("Helvetica", 28); c.drawString(72, 700, f"Alpha page {i}"); c.setFont("Helvetica", 12); c.drawString(72, 660, "The quick brown fox jumps over the lazy dog"); c.showPage()
c.save()
locked = os.path.join(d, "locked.pdf"); w = PdfWriter(); [w.add_page(p) for p in PdfReader(src).pages]; w.encrypt("open sesame"); w.write(open(locked, "wb"))
size0 = os.path.getsize(src)
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); errs = []
    pg = br.new_page(viewport={"width": 1500, "height": 900}, color_scheme="dark"); pg.set_default_timeout(20000)
    pg.on("pageerror", lambda e: errs.append(str(e))); pg.on("console", lambda m: errs.append("console: " + m.text) if m.type == "error" and "favicon" not in m.text else None)
    pg.goto(g.url); pg.wait_for_timeout(1200)
    pg.evaluate(f"actions.openPath({src!r})")
    check("a PDF opens in the PDF tab", until(pg, "Tabs.active && Tabs.active.kind === 'pdf' && !!Tabs.active.doc"))
    check("three pages and three thumbnails", pg.locator(".pd-pg").count() == 3 and pg.locator(".pd-t").count() == 3)
    check("page 1 is drawn (not blank)", until(pg, "(() => { const c = document.querySelector('.pd-pg canvas'); if (!c || !c.width) return false; const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; for (let i = 0; i < d.length; i += 4) if (d[i] < 200) return true; return false; })()"))
    check("the text layer holds the words", until(pg, "document.querySelector('.pd-pg .textLayer span') && document.querySelector('.pd-pg .textLayer').textContent.includes('Alpha')"))
    sp = pg.locator(".pd-pg .textLayer span").first; bb = sp.bounding_box()
    pg.mouse.move(bb["x"] + 3, bb["y"] + bb["height"] / 2); pg.mouse.down(); pg.mouse.move(bb["x"] + bb["width"] - 3, bb["y"] + bb["height"] / 2, steps=8); pg.mouse.up()
    check("dragging over the page text selects it (so it can be copied)", "Alpha" in pg.evaluate("getSelection().toString()"), pg.evaluate("getSelection().toString()"))
    pg.mouse.click(5, 5); pg.wait_for_timeout(100)
    pg.fill(".pd-q", "alpha"); pg.wait_for_timeout(1500)
    check("find lists the pages with a match", until(pg, "Tabs.active.hitPages.length === 3"), pg.evaluate("Tabs.active.hitPages"))
    pg.fill(".pd-q", "")
    # page tools
    pg.click(".pd-t[data-n='2']"); pg.click(".pd-k[data-k='rotr']")
    check("turning page 2 right swaps its size", until(pg, "Tabs.active.s.sizes[1][0] > Tabs.active.s.sizes[1][1] && Tabs.active.s.sizes[0][0] < Tabs.active.s.sizes[0][1]"), pg.evaluate("Tabs.active.s.sizes"))
    pg.click(".pd-k[data-k='undo']")
    check("undo puts it back", until(pg, "Tabs.active.s.sizes[1][0] < Tabs.active.s.sizes[1][1] && !Tabs.active.s.undo"))
    pg.click(".pd-t[data-n='3']"); pg.click(".pd-k[data-k='del']")
    check("deleting page 3 leaves two pages", until(pg, "Tabs.active.s.pages === 2 && document.querySelectorAll('.pd-pg').length === 2"))
    pg.click(".pd-k[data-k='undo']"); check("undo brings page 3 back", until(pg, "Tabs.active.s.pages === 3 && document.querySelectorAll('.pd-pg').length === 3"))
    # a text mark written into the file
    pg.evaluate("Tabs.active.goto(1)"); until(pg, "!!document.querySelector('.pd-pg[data-n=\"1\"] .textLayer span')"); pg.wait_for_timeout(900); pg.click(".pd-tool[data-t='text']"); box = pg.locator(".pd-pg[data-n='1'] svg.ov").bounding_box()
    pg.mouse.click(box["x"] + 120, box["y"] + 200); pg.wait_for_selector(".ted"); pg.wait_for_timeout(150); pg.keyboard.type("Hello mark"); pg.keyboard.press("Enter")
    check("a text mark waits on the page", until(pg, "Tabs.active.marks.length === 1 && document.querySelector('.pd-pg[data-n=\"1\"] svg.ov text')"))
    check("the tab shows unsaved work", pg.evaluate("unsaved(Tabs.active)") is True)
    pg.click(".pd-tool[data-t='rect']"); pg.mouse.move(box["x"] + 60, box["y"] + 300); pg.mouse.down(); pg.mouse.move(box["x"] + 200, box["y"] + 360, steps=5); pg.mouse.up()
    check("a rectangle is drawn by dragging", until(pg, "Tabs.active.marks.length === 2 && Tabs.active.marks[1].type === 'rect'"))
    pg.click(".pd-apply"); check("the marks go into the file", until(pg, "Tabs.active.marks.length === 0 && Tabs.active.s.undo"))
    pg.click(".pd-k[data-k='save']"); pg.wait_for_selector(".modal.compact", timeout=10000); pg.click(".modal.compact .foot button:first-child")
    outs = glob.glob(os.path.join(d, "report (edited*.pdf"))
    check("Save writes a new file and keeps the original", len(outs) == 1 and os.path.getsize(src) == size0, outs)
    txt = PdfReader(outs[0]).pages[0].extract_text() if outs else ""
    check("the saved file contains the mark and the old text", "Hello mark" in txt and "Alpha page 1" in txt, txt)
    check("nothing is unsaved after saving", pg.evaluate("unsaved(Tabs.active)") is False)
    # extract opens the result in the same window
    pg.click(".pd-k[data-k='extract']"); pg.wait_for_selector(".pd-dlg .rg"); pg.fill(".pd-dlg .rg", "1-2"); pg.click(".modal-back .foot button.primary")
    check("extract saves pages 1-2 and opens them in a new tab", until(pg, "Tabs.list.filter(t => t.kind === 'pdf').length === 2 && Tabs.active.s && Tabs.active.s.pages === 2"))
    ex = glob.glob(os.path.join(d, "report (pages*.pdf")); check("the extracted file has two pages", ex and len(PdfReader(ex[0]).pages) == 2, ex)
    # details, crop, pictures out on the first tab
    first = "Tabs.list.find(t => t.kind === 'pdf' && t.path === " + repr(src) + ")"
    pg.evaluate(f"Tabs.activate({first})"); pg.wait_for_timeout(300)
    pg.click(".pd-k[data-k='info']:visible"); pg.wait_for_selector(".pd-dlg .ti"); pg.fill(".pd-dlg .ti", "Quarterly"); pg.click(".modal-back .foot button.primary")
    check("details: the title is set", until(pg, f"{first}.s.meta.title === 'Quarterly'"))
    pg.click(".pd-k[data-k='crop']:visible"); pg.wait_for_selector(".pd-dlg .ct"); pg.click(".modal-back .foot button.primary")
    check("crop trims the selected page only", until(pg, f"{first}.s.sizes.some(z => z[0] < 590) && {first}.s.sizes.some(z => z[0] > 590)"), pg.evaluate(f"{first}.s.sizes"))
    pg.click(".pd-k[data-k='topics']:visible"); pngs_ok = until(pg, "true") and False
    for _ in range(60):
        if glob.glob(os.path.join(d, "report (page*.png")): break
        pg.wait_for_timeout(200)
    pngs = glob.glob(os.path.join(d, "report (page*.png"))
    check("pictures out writes a real PNG", pngs and open(pngs[0], "rb").read(8)[1:4] == b"PNG", pngs)
    pg.click(".pd-k[data-k='txt']:visible")
    check("text is saved and opened", until(pg, "Tabs.active.kind === 'doc'") and glob.glob(os.path.join(d, "report*.txt")) and "Alpha page 1" in open(glob.glob(os.path.join(d, "report*.txt"))[0]).read())
    # a file with a password asks for it
    pg.evaluate(f"actions.openPath({locked!r})"); pg.wait_for_selector(".pd-dlg .pw")
    pg.fill(".pd-dlg .pw", "wrong"); pg.click(".modal-back .foot button.primary"); pg.wait_for_selector(".pd-dlg .pw"); pg.wait_for_timeout(300)
    check("a wrong password asks again", pg.locator(".pd-dlg .pw").count() == 1)
    pg.fill(".pd-dlg .pw", "open sesame"); pg.click(".modal-back .foot button.primary")
    check("the right password opens it", until(pg, "Tabs.active.kind === 'pdf' && Tabs.active.path.endsWith('locked.pdf') && Tabs.active.s.pages === 3"))
    # redact: a black box removes the text under it for good (the page becomes a picture)
    src2 = os.path.join(d, "secret.pdf"); c2 = canvas.Canvas(src2); c2.setFont("Helvetica", 28); c2.drawString(72, 700, "Top secret code 4711"); c2.showPage(); c2.save()
    pg.evaluate(f"actions.openPath({src2!r})"); until(pg, "Tabs.active.kind === 'pdf' && Tabs.active.path.endsWith('secret.pdf') && !!Tabs.active.doc"); pg.wait_for_timeout(1200)
    pg.click(".pd-k[data-k='redact']:visible"); pg.wait_for_timeout(300)
    check("Redact without a box says what to do", pg.evaluate("Tabs.active.tool") == "redact")
    box = pg.locator(".pd-pg[data-n='1'] svg.ov:visible").bounding_box()
    pg.mouse.move(box["x"] + 20, box["y"] + 50); pg.mouse.down(); pg.mouse.move(box["x"] + box["width"] - 20, box["y"] + 200, steps=6); pg.mouse.up()
    check("a black box waits on the page", until(pg, "Tabs.active.marks.length === 1 && Tabs.active.marks[0].fillColor === '#000000'"))
    pg.click(".pd-k[data-k='redact']:visible"); pg.wait_for_selector(".pd-dlg"); pg.click(".modal-back .foot button.primary")
    check("redacting makes the page a picture", until(pg, "Tabs.active.s.undo && Tabs.active.marks.length === 0", 150))
    pg.wait_for_timeout(1500)
    txt_gone = pg.evaluate("(async () => { const t = Tabs.active; t.texts = {}; const x = await t.pageText(1); return x.trim(); })()")
    check("no text can be found on the redacted page", txt_gone == "", txt_gone)
    # closing ends the session
    tid = pg.evaluate("Tabs.active.id"); pg.evaluate("Tabs.close(Tabs.active, true)"); pg.wait_for_timeout(500)
    r = pg.evaluate("(id) => api('pdf/state', { id }).then(() => 'open', e => e.message)", tid)
    check("closing the tab closes its working copy", "no longer open" in r, r)
    errs = [e for e in errs if "status of 400" not in e]
    check("no page errors", not errs, errs[:3])
    g.stop(); br.close()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
