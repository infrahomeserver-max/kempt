"""Welcome buttons: Compare files (pick two files) and Compare (paste two texts); the dialog does not open on a dropped-down list."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); errs = []
    pg = br.new_page(viewport={"width": 1400, "height": 860}, color_scheme="dark"); pg.set_default_timeout(15000)
    pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(1200)
    pg.evaluate("rememberRecent('/tmp/a.json', false)"); pg.wait_for_timeout(300)
    labels = pg.evaluate("[...document.querySelectorAll('.wl-dark .w-cmp .lb, .wl-dark .w-paste .lb')].map(x => x.textContent)")
    check("button names", labels == ["Compare files", "Compare"], labels)
    ic = pg.evaluate("[...document.querySelectorAll('.wl-dark .w-cmp svg, .wl-dark .w-paste svg')].map(x => x.innerHTML.length)")
    check("the two buttons have different icons", len(ic) == 2 and ic[0] != ic[1], ic)
    pg.click(".wl-dark .w-cmp"); pg.wait_for_selector(".modal #cl"); pg.wait_for_timeout(300)
    check("dialog opens without the text box focused", pg.evaluate("document.activeElement && document.activeElement.id") == "bl", pg.evaluate("document.activeElement && document.activeElement.id"))
    pg.screenshot(path="/tmp/kt/rm/dlg.png")
    pg.keyboard.press("Escape"); pg.wait_for_timeout(200)
    pg.click(".wl-dark .w-paste"); pg.wait_for_timeout(500)
    check("Compare opens the two paste panels", pg.locator(".pc .cols").count() >= 1)
    check("no page errors", not errs, errs)
    g.stop(); br.close()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
