"""Folding in Compare: arrows beside each file's { } [ ] blocks, a collapsed block hides its rows on both sides, Fold all / levels / menu,
navigating or searching into a folded block opens it, edits keep working, and the arrows can be turned off."""
import json, os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()
d = tempfile.mkdtemp(); a = os.path.join(d, "a.json"); b = os.path.join(d, "b.json")
A = {"name": "x", "items": [{"id": i, "tags": ["a", "b"]} for i in range(4)], "end": 1}
B = json.loads(json.dumps(A)); B["items"][2]["id"] = 99; B["extra"] = {"k": [1, 2]}
open(a, "w").write(json.dumps(A, indent=2) + "\n"); open(b, "w").write(json.dumps(B, indent=2) + "\n")
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([a, b]); errs = []
    pg = br.new_context(viewport={"width": 1500, "height": 800}).new_page(); pg.set_default_timeout(15000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_selector(".panel.show .drow .cell"); pg.wait_for_function("() => Tabs.active.cf !== null"); pg.wait_for_timeout(300)
    T = "Tabs.active"
    nums = lambda sd: pg.evaluate("s => [...document.querySelectorAll('.panel.show .drow')].filter(r => r.style.display !== 'none').map(r => { const n = r.querySelector('.ln[data-s=' + s + ']'); return n ? +n.dataset.i || +n.dataset.n || 0 : 0; })", sd)
    rows = lambda: pg.evaluate("[...document.querySelectorAll('.panel.show .drow')].filter(r => r.style.display !== 'none').map(r => +r.dataset.i)")
    total = pg.evaluate(T + ".st.total")
    check("fold arrows appear on both sides", pg.locator(".panel.show .drow .fo[data-s='l']").count() >= 2 and pg.locator(".panel.show .drow .fo[data-s='r']").count() >= 2)
    check("the Fold button is in the toolbar", pg.locator(".panel.show .b-fold").is_visible())
    check("all rows are shown to start with", pg.evaluate(T + ".scroller.total") == total, [total, pg.evaluate(T + ".scroller.total")])
    pg.evaluate("document.querySelector('.panel.show .drow .fo[data-s=l]').dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }))"); pg.wait_for_timeout(300)
    check("collapsing the left file's first block hides all the rows under it", rows() == [0], rows())
    txt = pg.inner_text(".panel.show .drow .fdot")
    check("the collapsed row says how many rows it hides", "rows" in txt, txt)
    check("the left cell is not turned into an edit box by that click", pg.locator("textarea.cell-edit").count() == 0)
    pg.evaluate("document.querySelector('.panel.show .drow .fdot').dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }))"); pg.wait_for_timeout(300)
    check("clicking the dots expands it", pg.evaluate(T + ".scroller.total") == total, pg.evaluate(T + ".scroller.total"))
    pg.evaluate(T + ".foldCmd('level', 2)"); pg.wait_for_timeout(300); r = rows()
    check("Fold level 2 folds the blocks one step down on both sides", 3 < pg.evaluate(T + ".scroller.total") < total and r[0] == 0, r)
    pg.evaluate(T + ".foldCmd('none')"); pg.wait_for_timeout(200)
    pg.evaluate(T + ".foldCmd('all')"); pg.wait_for_timeout(300)
    check("Fold all collapses everything to one row", rows() == [0], rows())
    # a change inside a fold: F7 opens it
    pg.evaluate(T + ".cur = -1; " + T + ".curRowOfChange = null; " + T + ".scroller.root.focus()"); pg.keyboard.press("F7"); pg.wait_for_timeout(800)
    check("jumping to the next change opens the blocks around it", len(rows()) > 1, rows())
    pg.evaluate(T + ".foldCmd('none')"); pg.wait_for_timeout(200)
    # keyboard
    pg.evaluate(T + ".curPane = 'left'; " + T + ".curRow = 8; " + T + ".scroller.root.focus()"); pg.keyboard.press("Control+Shift+BracketLeft"); pg.wait_for_timeout(300); r = rows()
    check("Ctrl+Shift+[ folds the block around the current row", pg.evaluate(T + ".scroller.total") < total and 8 not in r, r)
    pg.keyboard.press("Control+Shift+BracketRight"); pg.wait_for_timeout(300)
    check("Ctrl+Shift+] opens it again", pg.evaluate(T + ".scroller.total") == total, pg.evaluate(T + ".scroller.total"))
    # a hidden row is not left in the middle of a fold
    pg.evaluate(T + ".foldCmd('all')"); pg.wait_for_timeout(200)
    pg.evaluate(T + ".fw('right').open(false)"); pg.keyboard.type("extra"); pg.wait_for_timeout(1200)
    check("a search hit inside a fold opens it", len(rows()) > 1, rows())
    pg.keyboard.press("Escape"); pg.evaluate(T + ".foldCmd('none')"); pg.wait_for_timeout(300)
    # menu
    pg.click(".panel.show .b-fold"); pg.wait_for_selector(".tmenu button[data-a='all']"); pg.click(".tmenu button[data-a='all']"); pg.wait_for_timeout(300)
    check("the Fold menu's Fold all works", rows() == [0], rows())
    pg.click(".panel.show .b-fold"); pg.wait_for_selector(".tmenu button[data-a='none']"); pg.click(".tmenu button[data-a='none']"); pg.wait_for_timeout(300)
    check("the Fold menu's Unfold all works", pg.evaluate(T + ".scroller.total") == total)
    # editing still works and folds survive it
    pg.evaluate(T + ".toggleFold('l', 0)"); pg.wait_for_timeout(200)
    pg.evaluate(T + ".toggleFold('l', 0)"); pg.wait_for_timeout(200)
    pg.locator(".panel.show .drow:has(.ln[data-n='2']) .cell").nth(1).click(); pg.wait_for_selector("textarea.cell-edit")
    pg.keyboard.press("End"); pg.keyboard.type(" "); pg.keyboard.press("Control+Enter"); pg.wait_for_timeout(1200)
    check("editing a line works with fold arrows on", pg.locator("textarea.cell-edit").count() == 0 and pg.evaluate("Tabs.active.cf !== null"))
    # the arrows can be turned off
    pg.click(".panel.show .b-fold"); pg.wait_for_selector(".tmenu button[data-a='off']"); pg.click(".tmenu button[data-a='off']"); pg.wait_for_timeout(1200)
    check("with the arrows off there are none, the Fold button stays", pg.locator(".panel.show .drow .fo").count() == 0 and pg.locator(".panel.show .b-fold").is_visible())
    pg.evaluate("prefs.set('fcode', true); Tabs.active.loadFolds()"); pg.wait_for_timeout(1200)
    check("and they come back", pg.locator(".panel.show .drow .fo").count() >= 2)
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
