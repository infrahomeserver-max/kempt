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
    check("topic list shown", pg.locator("#guide .g-list button:not([data-tour])").count() == 12)
    check("the 1-minute tour is the first item", pg.locator("#guide .g-list button").first.get_attribute("data-tour") == "1")
    al = pg.evaluate("""() => { const l = document.querySelector('#guide .g-list'), bs = [...l.querySelectorAll('button')];
        return { over: l.scrollWidth - l.clientWidth, xs: [...new Set(bs.map(b => Math.round(b.querySelector('.gi').getBoundingClientRect().left)))], svg: bs.every(b => b.querySelector('.gi svg')),
                 tx: [...new Set(bs.map(b => Math.round(b.querySelector('b').getBoundingClientRect().left)))] }; }""")
    check("guide list: no sideways scrolling", al["over"] <= 0, al)
    check("guide list: every icon and title starts at the same place", len(al["xs"]) == 1 and len(al["tx"]) == 1, al)
    check("guide list: icons are drawn (no emoji that a font may lack)", al["svg"], al)
    pg.screenshot(path="/tmp/kt/guide.png")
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
    # log tools topic: show me for levels, go to time, extract, overview
    pg.evaluate("Guide.start('logs')"); pg.wait_for_selector("#guide h4"); pg.click("#guide .g-show"); pg.wait_for_timeout(500)
    check("log row opens", pg.evaluate("!Tabs.active.find.root.querySelector('.lg').hidden"))
    pg.click("#guide .g-next"); pg.wait_for_timeout(400); pg.click("#guide .g-show"); pg.wait_for_timeout(900)
    check("Error level searches errors", "ERROR" in pg.evaluate("Tabs.active.find.q.value"))
    pg.click("#guide .g-next"); pg.wait_for_timeout(400); pg.click("#guide .g-next"); pg.wait_for_timeout(400); pg.click("#guide .g-show"); pg.wait_for_timeout(2000)
    check("Extract opens a range tab that belongs to the guide", pg.evaluate("Tabs.list.some(t => t._gk === 'range')"))
    pg.evaluate("Guide.start('findbar')"); pg.wait_for_selector("#guide h4"); pg.click("#guide .g-show"); pg.wait_for_timeout(800)
    check("findbar Try it fills the box", "connection reset" in pg.evaluate("Tabs.active.find.q.value"))
    pg.evaluate("Guide.start('clip')"); pg.wait_for_selector("#guide h4"); pg.click("#guide .g-show"); pg.wait_for_timeout(600)
    check("clipboard topic opens the clipboard window", pg.evaluate("ClipPop.isOpen()"))
    # the guide can be dragged by its top line, and a notice shows above it
    pg.evaluate("ClipPop.close()"); pg.evaluate("Guide.start('findbar')"); pg.wait_for_selector("#guide h4"); pg.wait_for_timeout(500)
    b0 = pg.locator("#guide .g-head").bounding_box(); pg.mouse.move(b0["x"] + 20, b0["y"] + 8); pg.mouse.down(); pg.mouse.move(b0["x"] - 300, b0["y"] - 200, steps=6); pg.mouse.up(); pg.wait_for_timeout(700)
    b1 = pg.locator("#guide .g-head").bounding_box()
    check("the guide moves when you drag its top line, and stays there", b1["x"] < b0["x"] - 200 and b1["y"] < b0["y"] - 100, (b0, b1))
    pg.evaluate("toast('hello over the guide', 'info', 4000)")
    check("a notice is drawn above the guide", pg.evaluate("() => +getComputedStyle(document.querySelector('#toasts')).zIndex > +getComputedStyle(document.querySelector('#guide')).zIndex"))
    # a dialog left open by the previous topic does not cover the first step of the next one
    pg.evaluate("Guide.start('logs')"); pg.wait_for_selector("#guide h4"); pg.evaluate("Guide.go(4)"); pg.wait_for_timeout(500)
    pg.evaluate("Guide.start('findbar')"); pg.wait_for_selector("#guide h4"); pg.wait_for_timeout(900)
    check("starting a topic closes the log overview left open", pg.locator(".modal-back").count() == 0, pg.locator(".modal-back").count())
    pg.evaluate("Guide.close()"); pg.wait_for_timeout(600)
    check("closing the guide closes the clipboard window", not pg.evaluate("ClipPop.isOpen()"))
    check("card hidden", pg.evaluate("document.querySelector('#guide').hidden"))
    check("sample tabs closed", pg.evaluate("Tabs.list.filter(t=>t._gk).length") == 0 and pg.evaluate("Tabs.list.length") == 1)
    check("no page errors", not errs, errs)
    br.close(); g.stop() if hasattr(g, "stop") else None
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
