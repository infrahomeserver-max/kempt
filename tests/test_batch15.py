"""Go to line as a top bar (works in the editor too), tree search by 'contains' with one expand/collapse button, grouped Features, About text, guide card inside the window."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
os.environ["UI_EDITABLE"] = "1"; os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()
d = tempfile.mkdtemp(); t = os.path.join(d, "big.txt"); j = os.path.join(d, "a.json")
open(t, "w").write("".join(f"line {i}\n" for i in range(1, 301)))
open(j, "w").write('[{"id":1,"address":{"street":"123 Main","city":"X"}},{"id":2,"address":{"street":"9 Elm"}},{"roles":["a","b"]}]')
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([t, j], ["--tabs"]); errs = []
    pg = br.new_context(viewport={"width": 1400, "height": 800}).new_page(); pg.set_default_timeout(15000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(1800)
    pg.locator("#tabs .tab").nth(0).click(); pg.wait_for_timeout(500)
    # go to line: a slim bar at the top, no dialog
    pg.keyboard.press("Control+g"); pg.wait_for_selector(".qbox input")
    check("Go to line is a bar, not a dialog", pg.locator("#modals .modal").count() == 0 and pg.locator(".qbox").count() == 1)
    pg.keyboard.type("250"); check("it says where Enter goes", "250" in pg.inner_text(".qbox .qh"))
    pg.keyboard.press("Enter"); pg.wait_for_timeout(500)
    check("the bar closes and the status shows line 250", pg.locator(".qbox").count() == 0 and "Ln 250" in pg.inner_text(".status, #status, body"), pg.inner_text("body")[-200:])
    # in the editor too
    pg.evaluate("Tabs.active.setMode('edit')"); pg.wait_for_selector(".panel.show .ce-ta"); pg.wait_for_timeout(300)
    pg.keyboard.press("Control+g"); pg.wait_for_selector(".qbox input"); pg.keyboard.type("120"); pg.keyboard.press("Enter"); pg.wait_for_timeout(500)
    check("Go to line works in the editor", pg.evaluate("Tabs.active.ce.lineOf(Tabs.active.ce.ta.selectionStart)") == 119, pg.evaluate("Tabs.active.ce.lineOf(Tabs.active.ce.ta.selectionStart)"))
    pg.keyboard.press("Control+g"); pg.wait_for_selector(".qbox input"); pg.keyboard.press("Escape"); pg.wait_for_timeout(300)
    check("Esc closes the bar", pg.locator(".qbox").count() == 0)
    # JSON tree
    pg.locator("#tabs .tab").nth(1).click(); pg.click(".panel.show .b-view"); pg.wait_for_selector(".panel.show .jt-node")
    q = pg.locator(".panel.show .jt-q"); q.fill("addr.stre"); pg.wait_for_timeout(500)
    check("a piece of a path matches (addr.stre finds address.street)", "1 / 2" in pg.inner_text(".panel.show .jt-cnt"), pg.inner_text(".panel.show .jt-cnt"))
    q.fill("address.stre"); pg.wait_for_timeout(500); check("address.stre finds both", "/ 2" in pg.inner_text(".panel.show .jt-cnt"))
    q.fill("$[2].roles[0]"); pg.wait_for_timeout(500); check("an exact $ path still works", pg.locator(".panel.show .jt-hit").count() == 1)
    q.fill("roles.1"); pg.wait_for_timeout(500); check("array numbers stay exact", pg.locator(".panel.show .jt-hit").count() == 1 and "b" in pg.locator(".panel.show .jt-hit").inner_text())
    check("one expand/collapse button, not two", pg.locator(".panel.show .jt-tog").count() == 1 and pg.locator(".panel.show .jt-exp, .panel.show .jt-col").count() == 0)
    # settings
    pg.click("#btn-settings"); pg.click('button[data-p="features"]'); pg.wait_for_selector("#set-features .s-fgrp")
    check("features are grouped in cards", pg.locator("#set-features .s-fgrp").count() == 3 and pg.locator("#set-features .s-grp").count() == 3)
    pg.click('button[data-p="about"]'); pg.wait_for_timeout(300)
    check("About does not repeat the version", "(0." not in pg.inner_text("#au-msg"), pg.inner_text("#au-msg"))
    pg.keyboard.press("Escape"); pg.wait_for_timeout(200)
    # the guide card is inside the window
    pg.evaluate("Guide.open()"); pg.wait_for_selector("#guide .g-list"); pg.wait_for_timeout(600)
    r = pg.evaluate("(() => { const b = document.querySelector('#guide').getBoundingClientRect(); return [b.left, b.top, b.right, b.bottom, innerWidth, innerHeight]; })()")
    check("the guide card sits fully inside the window", r[0] >= 0 and r[1] >= 0 and r[2] <= r[4] and r[3] <= r[5], r)
    pg.evaluate("Guide.close()")
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
