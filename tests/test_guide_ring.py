"""Guide: the tab step outlines the tab strip, the last card lists Close before All topics; the status bar shows the arrow pointer; Don't save keeps its border."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp(); os.environ["UI_EDITABLE"] = "1"
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([], ["--tabs"]); errs = []
    pg = br.new_context(viewport={"width": 1300, "height": 700}).new_page(); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(2000)
    check("status bar: arrow pointer, text not selectable", pg.evaluate("[getComputedStyle(document.querySelector('#sb-left')).cursor, getComputedStyle(document.querySelector('#sb-left')).userSelect]") == ["default", "none"])
    pg.evaluate("Guide.open()"); pg.wait_for_timeout(400); pg.evaluate("Guide.start('screen', 1)"); pg.wait_for_timeout(900)
    w = pg.evaluate("Guide.ring.getBoundingClientRect().width")
    check("tab step: the outline is wide enough to see (not a 6 px sliver)", w >= 200, w)
    pg.evaluate("Guide.done(Guide.TOPICS[1])"); pg.wait_for_timeout(400)
    check("last card: Close comes before All topics", pg.evaluate("[...document.querySelectorAll('.guide .g-foot button')].map(b => b.textContent.trim())") == ["Search a big file", "Close", "All topics"])
    pg.evaluate("Guide.close()")
    pg.click("#btn-new"); pg.wait_for_timeout(700); pg.keyboard.type("x"); pg.wait_for_timeout(200)
    pg.click("#tabs .tab button"); pg.wait_for_timeout(600)
    bw = pg.evaluate("(() => { const b = [...document.querySelectorAll('.modal.compact .foot button')].find(x => x.textContent.trim() === \"Don't save\"); return b ? getComputedStyle(b).borderTopWidth : null; })()")
    check("Don't save has a border", bw == "1px", bw)
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
