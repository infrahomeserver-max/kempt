"""Find shows the file read-only; typing or deleting then says why (it used to do nothing), and Esc brings the editor back."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
os.environ["UI_EDITABLE"] = "1"; os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()
d = tempfile.mkdtemp(); j = os.path.join(d, "a.json")
open(j, "w").write('{\n  "id": 1,\n  "name": "alpha"\n}\n')
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([j]); errs = []
    pg = br.new_context(viewport={"width": 1400, "height": 800}).new_page(); pg.set_default_timeout(15000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_function("() => Tabs.active && Tabs.active.mode === 'edit' && Tabs.active.ce")
    pg.keyboard.press("Control+f"); pg.wait_for_selector(".panel.show .find:not([hidden])"); pg.wait_for_timeout(500)
    check("Find shows the file read-only", pg.evaluate("Tabs.active.mode") == "text")
    pg.evaluate("Tabs.active.scroller.root.focus()"); pg.keyboard.press("Delete"); pg.wait_for_timeout(300)
    check("Delete explains why nothing happens", "read-only" in pg.inner_text("#toasts"), pg.inner_text("#toasts"))
    pg.keyboard.press("Escape"); pg.wait_for_function("() => Tabs.active.mode === 'edit'")
    check("Esc closes Find and the editor is back", pg.evaluate("Tabs.active.mode") == "edit")
    pg.evaluate("(() => { const t = Tabs.active.ce.ta; t.focus(); t.setSelectionRange(2, 2); })()"); pg.keyboard.press("Shift+End"); pg.keyboard.press("Delete"); pg.wait_for_timeout(300)
    check("deleting works again", '"id"' not in pg.evaluate("Tabs.active.ce.ta.value"), pg.evaluate("Tabs.active.ce.ta.value"))
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
