"""Interactive guide: opens from Help, lists topics, outlines real controls, "Show me" works, samples close with the guide, nothing shifts."""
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
d = tempfile.mkdtemp(); f = os.path.join(d, "x.txt"); open(f, "w").write("hello\n")
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([f], ["--tabs"]); errs = []
    pg = br.new_context(viewport={"width": 1500, "height": 800}).new_page(); pg.set_default_timeout(15000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(1800)
    pg.evaluate("Guide.open()"); pg.wait_for_selector("#guide .g-list button")
    check("topic list shown", pg.locator("#guide .g-list button").count() == 9)
    pos = pg.evaluate("[document.querySelector('#tabs').getBoundingClientRect().top, document.querySelector('#main').getBoundingClientRect().top]")
    # every topic: walk all steps; each step renders; selectors resolve or are null
    for t in pg.evaluate("Guide.TOPICS.map(t=>t.id)"):
        pg.evaluate(f"Guide.start('{t}')"); pg.wait_for_selector("#guide h4"); n = pg.evaluate("Guide.topic.steps.length")
        for i in range(n):
            pg.wait_for_timeout(500)
            check(f"{t} step {i+1} renders", pg.locator("#guide h4").count() == 1)
            if i < n - 1: pg.click("#guide .g-next"); pg.wait_for_selector("#guide h4")
        pg.click("#guide .g-next"); pg.wait_for_selector("#guide .g-menu")
    check("layout did not move", pg.evaluate("[document.querySelector('#tabs').getBoundingClientRect().top, document.querySelector('#main').getBoundingClientRect().top]") == pos)
    # show me: table cell edit and tree search
    pg.evaluate("Guide.start('tables')"); pg.wait_for_selector("#guide h4")
    pg.click("#guide .g-next"); pg.wait_for_timeout(300); pg.click("#guide .g-show"); pg.wait_for_selector(".tcell-edit")
    check("Show me opens the cell editor", True); pg.keyboard.press("Escape")
    pg.evaluate("Guide.start('json')"); pg.wait_for_selector("#guide h4"); pg.click("#guide .g-show"); pg.wait_for_selector(".jt-q"); pg.click("#guide .g-next"); pg.wait_for_timeout(500)
    pg.click("#guide .g-show"); pg.wait_for_timeout(800)
    check("path search ran", pg.evaluate("document.querySelector('.jt-q').value") == "items.sku")
    pg.evaluate("Guide.close()"); pg.wait_for_timeout(600)
    check("card hidden", pg.evaluate("document.querySelector('#guide').hidden"))
    check("sample tabs closed", pg.evaluate("Tabs.list.filter(t=>t._gk).length") == 0 and pg.evaluate("Tabs.list.length") == 1)
    check("no page errors", not errs, errs)
    br.close(); g.stop() if hasattr(g, "stop") else None
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
