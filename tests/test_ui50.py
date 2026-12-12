"""Right-click menu in the editor, guides and Fold in the editing view, one fixed slot for the update button, direct editing in Compare."""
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
def wait(pg, js, n=60):
    for _ in range(n):
        if pg.evaluate(js): return True
        pg.wait_for_timeout(250)
    return False
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([a]); errs = []
    pg = br.new_context(viewport={"width": 1200, "height": 640}).new_page(); pg.set_default_timeout(15000); pg.on("pageerror", lambda x: errs.append(str(x)))
    pg.goto(g.url); pg.wait_for_function("() => typeof Tabs !== 'undefined' && Tabs.active && Tabs.active.setMode")
    pg.evaluate("Tabs.active.setMode('edit')"); wait(pg, "Tabs.active.mode === 'edit'")
    check("the editing view is on", pg.evaluate("Tabs.active.mode") == "edit")
    check("the Editing/Reading switch is shown", pg.locator(".panel.show .b-mode").is_visible() and "Editing" in pg.text_content(".panel.show .b-mode"), pg.text_content(".panel.show .b-mode"))
    check("Fold is usable while editing", pg.locator(".panel.show .b-fold").is_enabled())
    check("indent guides in the editor", wait(pg, "document.querySelectorAll('.panel.show .ce-i.ig').length >= 6"), pg.evaluate("document.querySelectorAll('.panel.show .ce-i.ig').length"))
    pg.click(".panel.show .ce-ta", button="right"); pg.wait_for_selector(".tmenu.fmenu")
    t = pg.inner_text(".tmenu.fmenu")
    check("Kempt's own menu in the editor", all(w in t for w in ["Undo", "Redo", "Cut", "Copy", "Paste", "Select all", "Find", "Replace"]), t)
    pg.keyboard.press("Escape"); pg.mouse.click(5, 5)
    pg.click(".panel.show .ce-ta", button="right"); pg.click(".tmenu.fmenu button:has-text('Select all')")
    check("Select all works", pg.evaluate("(() => { const t = Tabs.active.ce.ta; return t.selectionEnd - t.selectionStart === t.value.length; })()"))
    pg.mouse.click(5, 5)
    # no browser menu on empty places
    prevented = pg.evaluate("(() => { const e = new MouseEvent('contextmenu', { bubbles: true, cancelable: true }); document.querySelector('#statusbar').dispatchEvent(e); return e.defaultPrevented; })()")
    check("no browser menu on the status bar", prevented)
    pg.click(".panel.show .b-fold"); pg.wait_for_selector(".tmenu.fmenu")
    check("Fold in the editing view opens the reading view with the menu", pg.evaluate("Tabs.active.mode") == "text" and pg.locator(".tmenu.fmenu").count() == 1, pg.evaluate("Tabs.active.mode"))
    pg.keyboard.press("Escape"); pg.mouse.click(5, 5)
    check("the switch now says Reading", "Reading" in pg.text_content(".panel.show .b-mode"))
    pg.click(".panel.show .b-mode"); wait(pg, "Tabs.active.mode === 'edit'")
    check("the switch goes back to editing", pg.evaluate("Tabs.active.mode") == "edit")
    # About: one slot, fixed width
    pg.click("#btn-settings"); pg.click('button[data-p="about"]'); pg.wait_for_selector("#au-slot")
    w1 = pg.evaluate("document.querySelector('#au-slot').getBoundingClientRect().toJSON()")
    pg.evaluate("Update.installed = '9.9.9'; Update.render && Update.render()")
    wait(pg, "!!document.querySelector('#au-restart')", 20)
    w2 = pg.evaluate("document.querySelector('#au-slot').getBoundingClientRect().toJSON()")
    check("Restart sits in the same slot", pg.locator("#au-slot #au-restart").count() == 1)
    check("the slot does not move or change size", all(abs(w1[k] - w2[k]) < 1 for k in ("left", "top", "width", "height")), (w1, w2))
    pg.click("#settings .s-close")
    pg.close(); g.stop(); g2 = Gui([a, b])
    pg = br.new_context(viewport={"width": 1500, "height": 800}).new_page(); pg.set_default_timeout(15000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g2.url); pg.wait_for_selector(".panel.show .drow .cell")
    pg.locator(".panel.show .drow:has(.ln[data-n='3']) .cell").nth(1).click(); pg.wait_for_selector("textarea.cell-edit")
    st = pg.evaluate("(() => { const s = getComputedStyle(document.querySelector('textarea.cell-edit')); return [s.borderTopWidth, s.borderLeftWidth]; })()")
    check("the edit has no frame", st == ["0px", "0px"], st)
    check("no floating hint box", pg.locator(".cell-edit-hint").count() == 0)
    check("the hint is in the status bar", "Ctrl+Enter" in pg.inner_text("#sb-msg"), pg.inner_text("#sb-msg"))
    pg.keyboard.press("Escape"); pg.wait_for_selector("textarea.cell-edit", state="detached")
    check("the hint goes away", "Ctrl+Enter" not in pg.inner_text("#sb-msg"))
    br.close(); g2.stop()
print(f"{PASS} passed, {FAIL} failed", errs[:3]); sys.exit(1 if FAIL or errs else 0)
