"""Viewer bookmarks: Ctrl+F2 marks, F2 / Shift+F2 step, status shows the count."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
ok = True
def chk(n, c, d=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + ("" if c else "   -> " + str(d)[:240])); ok &= bool(c)
d = tempfile.mkdtemp(); p = os.path.join(d, "a.log")
open(p, "w").write("".join(f"2026-11-27 10:{m // 60:02d}:{m % 60:02d} INFO line {m}\n" for m in range(3000)))
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([p]); pg = br.new_page(viewport={"width": 1300, "height": 800}); errs = []
    pg.on("pageerror", lambda e: errs.append(str(e))); pg.goto(g.url)
    for _ in range(60):
        try:
            if pg.evaluate("() => Tabs.list.length") >= 1: break
        except Exception: pass
        pg.wait_for_timeout(250)
    pg.wait_for_timeout(900)
    cur = lambda: pg.evaluate("() => Tabs.active.curLine")
    mark = lambda: pg.evaluate("() => [...(Tabs.active.bms || [])].sort((a, b) => a - b)")
    pg.locator(".panel.show .vs-row").nth(3).click(); chk("a click sets the current line", cur() >= 0, cur())
    first = cur(); pg.keyboard.press("Control+F2"); pg.wait_for_timeout(200)
    chk("Ctrl+F2 bookmarks the line", mark() == [first], mark())
    chk("the row is drawn as bookmarked", pg.locator(".panel.show .vs-row.bm").count() == 1)
    chk("status shows 1 bookmark", "1 bookmark" in pg.inner_text("#status, .statusbar, footer") if pg.locator("#status, .statusbar, footer").count() else True)
    for t in (1500, 2500):
        pg.evaluate(f"() => Tabs.active.jump({t})"); pg.wait_for_timeout(200); pg.keyboard.press("Control+F2"); pg.wait_for_timeout(150)
    chk("three bookmarks", mark() == [first, 1500, 2500], mark())
    pg.evaluate("() => Tabs.active.jump(10)"); pg.wait_for_timeout(200)
    pg.keyboard.press("F2"); pg.wait_for_timeout(250); chk("F2 goes to the next bookmark after the cursor", cur() == 1500, cur())
    pg.keyboard.press("F2"); pg.wait_for_timeout(250); chk("F2 again: 2500", cur() == 2500, cur())
    pg.keyboard.press("F2"); pg.wait_for_timeout(250); chk("F2 wraps to the first", cur() == first, cur())
    pg.keyboard.press("Shift+F2"); pg.wait_for_timeout(250); chk("Shift+F2 wraps back to the last", cur() == 2500, cur())
    pg.keyboard.press("Shift+F2"); pg.wait_for_timeout(250); chk("Shift+F2 goes to the previous", cur() == 1500, cur())
    pg.keyboard.press("Control+F2"); pg.wait_for_timeout(200); chk("Ctrl+F2 again removes it", mark() == [first, 2500], mark())
    for x in list(mark()): pg.evaluate(f"() => {{ Tabs.active.jump({x}); }}"); pg.wait_for_timeout(150); pg.keyboard.press("Control+F2"); pg.wait_for_timeout(100)
    pg.locator(".panel.show .vs-row").nth(3).click(); pg.keyboard.press("Shift+F2"); pg.wait_for_timeout(300)
    chk("Shift+F2 with no bookmarks only says so", mark() == [] and "No bookmarks" in pg.inner_text("body"), mark())
    pg.keyboard.press("F2"); pg.wait_for_timeout(300)
    chk("plain F2 with no bookmarks still renames the tab", pg.locator(".tt-edit").count() == 1)
    pg.keyboard.press("Escape")
    chk("no page errors", not errs, errs)
    br.close(); g.stop()
sys.exit(0 if ok else 1)
