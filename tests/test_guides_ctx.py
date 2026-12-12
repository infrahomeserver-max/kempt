"""Indent guides (faded vertical lines for each level, optional) and the right-click menu in the file text, the editor and Compare."""
import os, sys, tempfile, json
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()
d = tempfile.mkdtemp(); a = os.path.join(d, "a.json"); b = os.path.join(d, "b.json")
A = {"id": 1, "roles": ["admin", "editor"], "address": {"street": "123 Main", "geo": {"lat": 1, "lng": 2}}}
B = json.loads(json.dumps(A)); B["address"]["street"] = "9 Side"
open(a, "w").write(json.dumps(A, indent=2) + "\n"); open(b, "w").write(json.dumps(B, indent=2) + "\n")
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([a]); errs = []
    pg = br.new_context(viewport={"width": 1200, "height": 640}).new_page(); pg.set_default_timeout(15000); pg.on("pageerror", lambda x: errs.append(str(x)))
    pg.goto(g.url); pg.wait_for_function("() => typeof Tabs !== 'undefined' && Tabs.active && Tabs.active.setMode"); pg.evaluate("Tabs.active.setMode('viewer')"); pg.wait_for_timeout(1200)
    ig = lambda: pg.evaluate("[...document.querySelectorAll('.panel.show .vs-row .in.ig')].map(x => [x.style.getPropertyValue('--n'), x.style.getPropertyValue('--u')])")
    for _ in range(60):   # a slow machine needs a moment to load the text
        if len(ig()) >= 8: break
        pg.wait_for_timeout(250)
    r = ig()
    check("indented lines get guides", len(r) >= 8, r)
    check("the step is found from the file (2 spaces)", all(x[1] == '2' for x in r) and {x[0] for x in r} >= {'2', '4', '6'}, r)
    check("a line at the left edge has none", pg.evaluate("[...document.querySelectorAll('.panel.show .vs-row')].filter(r => r.textContent.replace(/^\\s*\\d+/, '').startsWith('{') && !r.querySelector('.ig')).length") >= 1)
    check("the guide is drawn (a gradient on the text)", "gradient" in pg.evaluate("getComputedStyle(document.querySelector('.panel.show .vs-row .in.ig')).backgroundImage"))
    # the Fold menu switches them
    pg.click(".panel.show .b-fold"); pg.wait_for_selector(".tmenu.fmenu button[data-a='ig']")
    check("the Fold menu has Indent guides, ticked", "✓" in pg.inner_text(".tmenu.fmenu button[data-a='ig']"))
    pg.click(".tmenu.fmenu button[data-a='ig']"); pg.wait_for_timeout(400)
    check("off: no guides", len(ig()) == 0, ig()); check("the choice is saved", pg.evaluate("api('state/get')")["iguides"] is False)
    pg.click(".panel.show .b-fold"); pg.wait_for_selector(".tmenu.fmenu button[data-a='ig']"); pg.click(".tmenu.fmenu button[data-a='ig']"); pg.wait_for_timeout(400)
    check("on again: guides are back", len(ig()) >= 8)
    pg.screenshot(path="/tmp/kt/shots/guides-viewer.png")
    # right click in the text
    row = ".panel.show .vs-row:has-text('\"geo\"')"
    pg.click(row, button="right"); pg.wait_for_selector(".tmenu.fmenu")
    txt = pg.inner_text(".tmenu.fmenu"); check("the menu has Copy, Find, Bookmark and Fold", all(w in txt for w in ["Copy line", "Find…", "Bookmark this line", "Fold here", "Fold all"]), txt)
    pg.click(".tmenu.fmenu button:has-text('Bookmark this line')"); pg.wait_for_timeout(300)
    check("Bookmark this line marks it", pg.locator(".panel.show .vs-row.bm").count() == 1)
    pg.click(row, button="right"); pg.wait_for_selector(".tmenu.fmenu"); check("the menu now offers to remove it", "Remove bookmark" in pg.inner_text(".tmenu.fmenu"))
    pg.click(".tmenu.fmenu button:has-text('Fold here')"); pg.wait_for_timeout(400)
    check("Fold here folds the block", pg.locator(".panel.show .vs-row .fdot").count() == 1)
    pg.click(".panel.show .vs-row", button="right", position={"x": 300, "y": 8}); pg.wait_for_selector(".tmenu.fmenu"); pg.click(".tmenu.fmenu button:has-text('Find…')"); pg.wait_for_timeout(300)
    check("Find… opens the find bar", pg.locator(".panel.show .find:not([hidden])").count() == 1)
    pg.keyboard.press("Escape"); pg.mouse.click(5, 5)
    # the editor keeps the browser's own menu
    pg.evaluate("Tabs.active.setMode('edit')"); pg.wait_for_timeout(800)
    if pg.locator(".panel.show .ce-ta").count():
        pg.locator(".panel.show .ce-ta").click(button="right"); pg.wait_for_timeout(300)
        check("the editor has Kempt's own menu with Paste", pg.locator(".tmenu.fmenu").count() == 1 and "Paste" in pg.inner_text(".tmenu.fmenu"))
    check("no script errors", not errs, errs)
    br.close(); g.stop()
    # Compare
    g = Gui([a, b]); br = pw.chromium.launch(); pg = br.new_context(viewport={"width": 1280, "height": 600}).new_page(); pg.set_default_timeout(15000); pg.on("pageerror", lambda x: errs.append(str(x)))
    pg.goto(g.url); pg.wait_for_selector(".panel.show .drow .cell"); pg.wait_for_timeout(800)
    for _ in range(60):
        if pg.locator(".panel.show .drow .in.ig").count() >= 12: break
        pg.wait_for_timeout(250)
    check("Compare shows guides on both sides", pg.locator(".panel.show .drow .in.ig").count() >= 12, pg.locator(".panel.show .drow .in.ig").count())
    cell = ".panel.show .drow:has(.ln[data-n='10']) .cell"
    pg.locator(cell).nth(1).click(button="right"); pg.wait_for_selector(".tmenu.fmenu")
    txt = pg.inner_text(".tmenu.fmenu"); check("Compare menu names the file", "Find in the right file" in txt and "Mark this line" in txt, txt)
    check("right click did not start editing", pg.locator("textarea.cell-edit").count() == 0)
    pg.click(".tmenu.fmenu button:has-text('Mark this line')"); pg.wait_for_timeout(300)
    check("Mark this line puts a marker", pg.locator(".panel.show .drow .ln.mk").count() == 1)
    pg.locator(cell).nth(0).click(button="right"); pg.wait_for_selector(".tmenu.fmenu"); pg.click(".tmenu.fmenu button:has-text('Find in the left file')"); pg.wait_for_timeout(300)
    check("Find in the left file opens that bar", pg.locator(".find.pane-left:not([hidden])").count() == 1)
    pg.keyboard.press("Escape")
    pg.locator(cell).nth(1).click(button="right"); pg.wait_for_selector(".tmenu.fmenu"); pg.click(".tmenu.fmenu button:has-text('Fold here')"); pg.wait_for_timeout(500)
    check("Fold here works in Compare", pg.evaluate("Tabs.active.coll.size") >= 1)
    pg.screenshot(path="/tmp/kt/shots/guides-compare.png")
    check("no script errors in Compare", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
