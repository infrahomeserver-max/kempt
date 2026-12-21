"""Compare view: Ctrl+A then paste replaces that whole file; paste over a few selected rows; Undo brings it back; the find bar shows 'n of N' and can be dragged and widened."""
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
L = [f"line {i} left" if i % 7 else f"line {i} CHANGED left" for i in range(1, 101)]
R = [f"line {i} left" if i % 11 else f"line {i} CHANGED right" for i in range(1, 101)]
fl, fr = os.path.join(d, "a.txt"), os.path.join(d, "b.txt")
open(fl, "w").write("\n".join(L) + "\n"); open(fr, "w").write("\n".join(R) + "\n")
NEW = "alpha\nbeta\ngamma\n"
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([fl, fr], ["--tabs"]); errs = []
    ctx = br.new_context(viewport={"width": 1500, "height": 800}); pg = ctx.new_page(); pg.set_default_timeout(20000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(2000)
    tabs = pg.locator("#tabs .tab"); tabs.nth(0).click(modifiers=["Control"]); tabs.nth(1).click(modifiers=["Control"]); pg.locator("#cb-go").click(); pg.wait_for_selector(".panel.show .drow .cell")
    rows = lambda: pg.locator(".panel.show .drow")
    def paste(text):
        pg.evaluate("""t => { const root = document.activeElement; const dt = new DataTransfer(); dt.setData('text/plain', t); root.dispatchEvent(new ClipboardEvent('paste', { clipboardData: dt, bubbles: true, cancelable: true })); }""", text)
        pg.wait_for_timeout(500)
    pg.wait_for_function("document.querySelectorAll('.panel.show .drow .cell').length >= 16"); pg.wait_for_timeout(500)
    cell = lambda i, sd: rows().nth(i).locator(".cell").nth(0 if sd == "l" else 1)
    stl = lambda: pg.evaluate("(() => { const t = Tabs.active; return [t.st.left.lines, t.st.right.lines]; })()")
    b0 = cell(2, "r").bounding_box(); b1 = cell(5, "r").bounding_box()
    pg.mouse.move(b0["x"] + 30, b0["y"] + 8); pg.mouse.down(); pg.mouse.move(b1["x"] + 60, b1["y"] + 8, steps=4); pg.mouse.up(); pg.wait_for_timeout(200)
    pg.keyboard.press("Control+a"); pg.wait_for_timeout(300)
    check("Ctrl+A selects the file and the status line says Ctrl+V replaces it", "Ctrl+V replaces" in pg.inner_text("body"))
    paste(NEW)
    check("pasting replaced the whole right file: three lines, the left file unchanged", stl() == [100, 3], stl())
    check("the new text is shown", "gamma" in pg.inner_text(".panel.show"), pg.inner_text(".panel.show")[:200])
    check("a message says how to undo", "Ctrl+Z" in pg.inner_text("body"))
    pg.keyboard.press("Control+z"); pg.wait_for_timeout(600)
    check("Ctrl+Z brings the right file back", stl() == [100, 100], stl())
    # paste over a few selected rows only
    b0 = cell(3, "l").bounding_box(); b1 = cell(5, "l").bounding_box()
    pg.mouse.move(b0["x"] + 30, b0["y"] + 8); pg.mouse.down(); pg.mouse.move(b1["x"] + 60, b1["y"] + 8, steps=4); pg.mouse.up(); pg.wait_for_timeout(200)
    paste("only one line")
    n = stl()
    check("pasting over three selected left rows replaces just those lines", n[0] == 100 - 3 + 1 and n[1] == 100, n)
    pg.keyboard.press("Control+z"); pg.wait_for_timeout(500)
    # --- find bar: n of N, drag, widen
    pg.keyboard.press("Control+f"); pg.wait_for_timeout(300); pg.keyboard.type("CHANGED"); pg.wait_for_timeout(900)
    cnt = pg.inner_text(".find.pane:not([hidden]) .cnt")
    check("the find bar shows the position and the total, like 1 of 9", "of" in cnt and cnt.split(" of ")[0].strip().isdigit(), cnt)
    pg.keyboard.press("Enter"); pg.wait_for_timeout(600); cnt2 = pg.inner_text(".find.pane:not([hidden]) .cnt")
    check("Enter goes to the next one and the number moves", cnt2 != cnt, (cnt, cnt2))
    fb = pg.locator(".find.pane:not([hidden])").first; b0 = fb.bounding_box()
    grip = pg.locator(".find.pane:not([hidden]) .rsz-w").first
    gb = grip.bounding_box()
    pg.mouse.move(gb["x"] + 2, gb["y"] + gb["height"] / 2); pg.mouse.down(); pg.mouse.move(gb["x"] - 80, gb["y"] + gb["height"] / 2, steps=6); pg.mouse.up(); pg.wait_for_timeout(200)
    b1 = fb.bounding_box()
    check("the left edge widens the find bar to the left", b1["width"] > b0["width"] + 40 and b1["x"] < b0["x"] - 40, (b0, b1))
    pg.mouse.move(b1["x"] + b1["width"] / 2, b1["y"] + 2); pg.mouse.down(); pg.mouse.move(b1["x"] + b1["width"] / 2 - 120, b1["y"] + 40, steps=6); pg.mouse.up(); pg.wait_for_timeout(200)
    b2 = fb.bounding_box()
    check("the bar can be dragged", abs(b2["x"] - b1["x"]) > 60 or abs(b2["y"] - b1["y"]) > 20, (b1, b2))
    # --- a selected word seeds the find bar on Ctrl+F
    pg.keyboard.press("Escape"); pg.wait_for_timeout(200)
    c = rows().nth(4).locator(".cell").nth(1); bb = c.bounding_box(); pg.mouse.dblclick(bb["x"] + 60, bb["y"] + 8); pg.wait_for_timeout(300)
    word = pg.evaluate("getSelection().toString().trim()")
    pg.keyboard.press("Control+f"); pg.wait_for_timeout(500)
    check("selecting a word in the data and pressing Ctrl+F searches for it", word != "" and pg.locator(".find.pane:not([hidden]) input").first.input_value() == word, (word, pg.locator(".find.pane:not([hidden]) input").first.input_value()))
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
