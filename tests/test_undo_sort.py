"""Compare edit box shows the whole line; Ctrl+Z / Ctrl+Y work from the box, the compare view and the file's own editor; the Open dialog can sort."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
os.environ["UI_EDITABLE"] = "1"
cfg = tempfile.mkdtemp(); os.environ["KEMPT_CONFIG_DIR"] = cfg
d = tempfile.mkdtemp()
LONG = "    " + "word " * 40 + "END"
L = ["alpha", "beta " + LONG, "gamma", "delta"]
R = ["alpha", "beta " + LONG + " changed", "gamma", "delta two"]
fl, fr = os.path.join(d, "a.txt"), os.path.join(d, "b.txt")
open(fl, "w").write("\n".join(L) + "\n"); open(fr, "w").write("\n".join(R) + "\n")
# files for the sort test (different sizes and names)
sd = tempfile.mkdtemp()
for n, sz in (("b_mid.txt", 500), ("a_big.txt", 9000), ("c_small.txt", 10)): open(os.path.join(sd, n), "w").write("x" * sz)
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([fl, fr], ["--tabs"]); errs = []
    ctx = br.new_context(viewport={"width": 1500, "height": 800}); pg = ctx.new_page(); pg.set_default_timeout(20000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(2000)
    tabs = pg.locator("#tabs .tab"); tabs.nth(0).click(modifiers=["Control"]); tabs.nth(1).click(modifiers=["Control"]); pg.locator("#cb-go").click(); pg.wait_for_selector(".panel.show .drow .cell"); pg.wait_for_timeout(800)
    txt = lambda i: pg.evaluate(f"api('doc/text',{{id:Tabs.list[{i}].info.id}}).then(r=>r.text)")
    rows = lambda: pg.locator(".panel.show .drow")
    # --- the edit box starts at the beginning of the line
    r = rows().nth(1).locator(".cell").nth(1); r.click(); pg.wait_for_selector(".cell-edit")
    sl = pg.evaluate("document.querySelector('.cell-edit').scrollLeft")
    check("edit box opens at the start of the line (not scrolled to the end)", sl == 0, sl)
    check("edit box holds the whole line", pg.evaluate("document.querySelector('.cell-edit').value").endswith("changed"))
    pg.keyboard.press("End"); pg.keyboard.type("!"); pg.keyboard.press("Control+Enter"); pg.wait_for_timeout(600)
    check("the edit reached the real file", (txt(1)).splitlines()[1].endswith("changed!"), txt(1)[-40:])
    # --- Ctrl+Z from inside an untouched edit box undoes that edit
    rows().nth(3).locator(".cell").nth(1).click(); pg.wait_for_selector(".cell-edit")
    pg.keyboard.press("Control+z"); pg.wait_for_timeout(700)
    check("Ctrl+Z in an untouched edit box undoes the last file edit", not txt(1).splitlines()[1].endswith("!"), txt(1)[-40:])
    check("the edit box is closed afterwards", pg.locator(".cell-edit").count() == 0)
    pg.keyboard.press("Control+y"); pg.wait_for_timeout(700)
    check("Ctrl+Y (compare view) brings it back", txt(1).splitlines()[1].endswith("changed!"), txt(1)[-40:])
    pg.keyboard.press("Control+z"); pg.wait_for_timeout(700)
    check("Ctrl+Z (compare view) undoes again", not txt(1).splitlines()[1].endswith("!"))
    pg.keyboard.press("Control+y"); pg.wait_for_timeout(500)
    # --- the file's own editor: its last change came from the compare, Ctrl+Z must still undo it
    tabs.nth(1).click(); pg.wait_for_timeout(900)
    pg.evaluate("Tabs.active.ce && Tabs.active.ce.ta.focus()"); pg.wait_for_timeout(200)
    check("the file is shown in the editor", pg.evaluate("!!(Tabs.active.ce && document.activeElement === Tabs.active.ce.ta)"))
    pg.keyboard.press("Control+z"); pg.wait_for_timeout(900)
    check("Ctrl+Z in the file's editor undoes the change made in the compare", not txt(1).splitlines()[1].endswith("!"), txt(1)[-40:])
    # --- the Open dialog: sort
    pg.evaluate("void actions.open()"); pg.wait_for_selector(".pick-list"); pg.fill(".pp", sd); pg.press(".pp", "Enter"); pg.wait_for_selector(".pick-item .pi")
    pg.wait_for_selector(".pick-item >> text=c_small.txt"); pg.wait_for_timeout(300)
    names = lambda: pg.evaluate("[...document.querySelectorAll('.pick-item')].map(e => e.children[1].textContent)")
    check("sorted by name by default", names() == ["a_big.txt", "b_mid.txt", "c_small.txt"], names())
    pg.select_option(".srt", "s"); pg.wait_for_timeout(200)
    check("sort by size (small first)", names() == ["c_small.txt", "b_mid.txt", "a_big.txt"], names())
    pg.click(".sdir"); pg.wait_for_timeout(200)
    check("direction button reverses it", names() == ["a_big.txt", "b_mid.txt", "c_small.txt"][::-1][::-1] and names()[0] == "a_big.txt", names())
    check("modified date is shown", pg.evaluate("/\\d{4}-\\d\\d-\\d\\d \\d\\d:\\d\\d/.test(document.querySelector('.pick-item .dt').textContent)"))
    pg.click(".pick-list .pick-item >> nth=0"); pg.keyboard.press("Escape"); pg.wait_for_timeout(300)
    pg.evaluate("void actions.open()"); pg.wait_for_selector(".pick-list"); pg.wait_for_timeout(500)
    check("the sort choice is remembered", pg.evaluate("document.querySelector('.srt').value") == "s")
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
