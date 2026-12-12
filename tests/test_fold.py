"""Folding in the file viewer: arrows beside { } [ ] blocks, a collapsed line that says how many lines it hides, Fold all / Unfold all / levels,
Ctrl+Shift+[ and ], searching or jumping into a folded block opens it, and the arrows can be turned off."""
import json, os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()
d = tempfile.mkdtemp(); f = os.path.join(d, "data.json"); big = os.path.join(d, "big.json")
obj = {"name": "x", "list": [{"id": i, "tags": ["a", "b"], "needle%d" % i: True} for i in range(3)], "tail": {"k": 1}}
open(f, "w").write(json.dumps(obj, indent=2) + "\n")
n_lines = len(open(f).read().splitlines())
open(big, "w").write(json.dumps({"rows": [{"id": i, "v": "row %d" % i} for i in range(1500)], "end": 1}, indent=2) + "\n")
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([f]); errs = []
    pg = br.new_context(viewport={"width": 1400, "height": 800}).new_page(); pg.set_default_timeout(15000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(1000)
    pg.evaluate("Tabs.active.setMode('viewer')"); pg.wait_for_timeout(900)
    T = "Tabs.active"
    shown = lambda: pg.evaluate("[...document.querySelectorAll('.panel.show .vs-row.line')].filter(r => r.style.display !== 'none').map(r => +r.querySelector('.ln').textContent)")
    check("fold arrows appear beside blocks", pg.locator(".panel.show .vs-row .fo").count() >= 3, pg.locator(".panel.show .vs-row .fo").count())
    check("the Fold button is in the toolbar", pg.locator(".panel.show .b-fold").is_visible())
    check("every line is shown to start with", shown() == list(range(1, n_lines + 1)), shown())
    # collapse the whole document from line 1
    pg.evaluate("document.querySelector('.panel.show .vs-row .fo').dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true, button: 0 }))"); pg.wait_for_timeout(300)
    check("clicking the arrow on line 1 collapses everything", shown() == [1], shown())
    txt = pg.inner_text(".panel.show .vs-row .fdot")
    check("the collapsed line says how many lines it hides", f"{n_lines - 1} lines" in txt, txt)
    check("the closing bracket is shown after the dots", pg.inner_text(".panel.show .vs-row .tx").rstrip().endswith("}"), pg.inner_text(".panel.show .vs-row .tx"))
    pg.evaluate("document.querySelector('.panel.show .vs-row .fdot').dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true, button: 0 }))"); pg.wait_for_timeout(300)
    check("clicking the dots expands it again", shown() == list(range(1, n_lines + 1)), shown())
    # a nested block: "list": [ ... ] starts on line 3
    pg.evaluate(T + ".toggleFold(2)"); pg.wait_for_timeout(300); sh = shown()
    check("a nested block hides only its own lines", sh[:3] == [1, 2, 3] and sh[3] > 4 and sh[-1] == n_lines, sh)
    pg.evaluate(T + ".foldCmd('none')"); pg.wait_for_timeout(200)
    pg.evaluate(T + ".foldCmd('level', 2)"); pg.wait_for_timeout(300); sh = shown()
    check("Fold level 2 collapses the blocks one step down", len(sh) < n_lines and sh[0] == 1 and sh[-1] == n_lines and len(sh) > 3, sh)
    pg.evaluate(T + ".foldCmd('all')"); pg.wait_for_timeout(300)
    check("Fold all leaves one line", shown() == [1], shown())
    # jumping into a folded block opens the blocks around it
    pg.evaluate(T + ".jump(8)"); pg.wait_for_timeout(300); sh = shown()
    check("jumping to a hidden line opens the blocks around it", 9 in sh, sh)
    pg.evaluate(T + ".foldCmd('none')"); pg.wait_for_timeout(200)
    check("Unfold all shows every line", shown() == list(range(1, n_lines + 1)))
    # keyboard
    pg.evaluate(T + ".curLine = 10; " + T + ".scroller.root.focus()"); pg.keyboard.press("Control+Shift+BracketLeft"); pg.wait_for_timeout(300); sh = shown()
    check("Ctrl+Shift+[ folds the block around the cursor", len(sh) < n_lines and 10 not in sh, sh)
    pg.keyboard.press("Control+Shift+BracketRight"); pg.wait_for_timeout(300)
    check("Ctrl+Shift+] opens it again", shown() == list(range(1, n_lines + 1)), [shown(), pg.evaluate("[[...Tabs.active.coll], Tabs.active.curLine]")])
    # search into a folded block
    pg.evaluate(T + ".foldCmd('all')"); pg.wait_for_timeout(200)
    pg.evaluate("(async () => { await " + T + ".setSpec({ q: 'needle2', case: false, word: false, regex: false, phrase: false, mode: 'or' }); })()"); pg.wait_for_timeout(1500)
    check("a search hit inside a folded block opens it", len(shown()) > 1, shown())
    pg.evaluate(T + ".find.close()"); pg.wait_for_timeout(200)
    # the menu
    pg.evaluate(T + ".foldCmd('none')"); pg.click(".panel.show .b-fold"); pg.wait_for_selector(".tmenu button[data-a='all']")
    pg.click(".tmenu button[data-a='all']"); pg.wait_for_timeout(300)
    check("the Fold menu's Fold all works", shown() == [1], shown())
    pg.click(".panel.show .b-fold"); pg.wait_for_selector(".tmenu button[data-a='none']"); pg.click(".tmenu button[data-a='none']"); pg.wait_for_timeout(300)
    check("the Fold menu's Unfold all works", len(shown()) == n_lines)
    # the arrows can be turned off
    pg.click(".panel.show .b-fold"); pg.wait_for_selector(".tmenu button[data-a='off']"); pg.click(".tmenu button[data-a='off']"); pg.wait_for_timeout(900)
    check("with the arrows off there are none, the Fold button stays", pg.locator(".panel.show .vs-row .fo").count() == 0 and pg.locator(".panel.show .b-fold").is_visible())
    pg.evaluate("prefs.set('fcode', true); Tabs.list.forEach(t => t.loadFolds && t.loadFolds())"); pg.wait_for_timeout(900)
    check("and they come back", pg.locator(".panel.show .vs-row .fo").count() >= 3)
    # a long file: scrolling and the scrollbar follow the shown lines
    g.stop(); g = Gui([big]); pg.goto(g.url); pg.wait_for_timeout(1200)
    pg.evaluate("Tabs.active.setMode('viewer')"); pg.wait_for_timeout(1200)
    total = pg.evaluate("Tabs.active.info.lines")
    pg.evaluate("Tabs.active.toggleFold(1)"); pg.wait_for_timeout(300)
    check("folding the big array shrinks the scroll range", pg.evaluate("Tabs.active.scroller.total") < 10, pg.evaluate("Tabs.active.scroller.total"))
    pg.evaluate("Tabs.active.toggleFold(1)"); pg.wait_for_timeout(300)
    pg.evaluate("Tabs.active.foldCmd('level', 3)"); pg.wait_for_timeout(500)
    tot = pg.evaluate("Tabs.active.scroller.total"); check("folding every row leaves one line per row", 1400 < tot < 1600, tot)
    pg.evaluate("Tabs.active.scroller.setTop(Tabs.active.scroller.maxTop())"); pg.wait_for_timeout(500)
    last = pg.evaluate("[...document.querySelectorAll('.panel.show .vs-row.line')].filter(r => r.style.display !== 'none').map(r => +r.querySelector('.ln').textContent).pop()")
    check("the end of the file is reachable when folded", last == total, [last, total])
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
