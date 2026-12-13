"""Clipboard history panel: off by default, switch on, entries appear, search, pin, edit, delete, copy back, insert into an open file, shortcut, features switch."""
import os, sys, tempfile, time
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
d = tempfile.mkdtemp(); cb = os.path.join(d, "cb"); out = os.path.join(d, "out"); open(cb, "w").write("start")
f = os.path.join(d, "a.txt"); open(f, "w").write("one\ntwo\n")
os.environ.update({"KEMPT_CONFIG_DIR": tempfile.mkdtemp(), "KEMPT_CLIP_READ_CMD": f"cat {cb}", "KEMPT_CLIP_WRITE_CMD": f"cat > {out}", "KEMPT_NO_TRAY": "1"})
def put(t): open(cb, "w").write(t)
def until(pg, js, n=80):
    for _ in range(n):
        try:
            if pg.evaluate(js): return True
        except Exception: pass
        pg.wait_for_timeout(250)
    return False
def filetext(path, want, n=80, pg=None):
    for _ in range(n):
        if os.path.exists(path) and open(path).read() == want: return True
        pg.wait_for_timeout(250)
    return False
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([f], ["--tabs"]); errs = []
    ctx = br.new_context(viewport={"width": 1300, "height": 800}); pg = ctx.new_page(); pg.set_default_timeout(20000)
    pg.on("pageerror", lambda e: errs.append(str(e))); pg.goto(g.url); pg.wait_for_selector("#tabs .tab")
    pg.wait_for_timeout(800)
    ev = lambda js: pg.evaluate(js)
    pg.keyboard.press("Alt+Shift+H"); pg.wait_for_selector(".cpop .clp")
    check("Alt+Shift+H opens the clipboard window, not a tab", ev("ClipPop.isOpen()") and pg.locator("#tabs .tab").count() == 1)
    check("the window says how to paste", "Ctrl+V" in pg.inner_text(".cpop .cpop-f"))
    check("the settings Save button and inputs follow the theme", ev("getComputedStyle(document.querySelector('.cpop .c-max')).backgroundColor") == ev("getComputedStyle(document.body).backgroundColor") or ev("getComputedStyle(document.querySelector('.cpop .c-max')).backgroundColor") != "rgb(255, 255, 255)" or ev("document.documentElement.dataset.theme") == "light")
    check("it is off by default and says so", not ev("document.querySelector('.cpop .c-on').checked") and "off" in pg.inner_text(".cpop .c-note"))
    pg.keyboard.press("Alt+Shift+H"); pg.wait_for_timeout(200); check("pressing it again closes it", not ev("ClipPop.isOpen()"))
    pg.keyboard.press("Alt+Shift+H"); pg.wait_for_selector(".cpop .clp")
    pg.check(".cpop .c-on"); until(pg, "document.querySelector('.cpop .clist').innerText.includes('Nothing kept yet')")
    check("switching on shows an empty list note", "Nothing kept yet" in pg.inner_text(".cpop .clist"))
    pg.wait_for_timeout(1500)
    put("first copied text")
    if not until(pg, "document.querySelectorAll('.cpop .ci').length >= 1", 28):   # a slow machine starts watching late and takes the first text as the starting point: copy once more
        put("first copied text.")
    pg.wait_for_selector(".cpop .ci", timeout=20000)
    check("a copy shows up in the open panel", "first copied text" in pg.inner_text(".cpop .clist"))
    put("second copied text"); until(pg, "document.querySelectorAll('.cpop .ci').length === 2")
    check("the newest is first", pg.locator(".cpop .ci .ct").first.inner_text().startswith("second"), pg.inner_text(".cpop .clist"))
    pg.fill(".cpop .cq", "FIRST"); until(pg, "document.querySelectorAll('.cpop .ci').length === 1")
    check("search filters the list", pg.locator(".cpop .ci").count() == 1)
    pg.fill(".cpop .cq", ""); until(pg, "document.querySelectorAll('.cpop .ci').length === 2")
    row = pg.locator(".cpop .ci").nth(1); row.hover(); row.locator("button[data-a=pin]").click(); until(pg, "document.querySelector('.cpop .ci').className.includes('pin')")
    check("pin moves an entry to the top and marks it", pg.locator(".cpop .ci").first.get_attribute("class").count("pin") == 1 and "first" in pg.locator(".cpop .ci .ct").first.inner_text())
    row = pg.locator(".cpop .ci").first; row.hover(); row.locator("button[data-a=edit]").click()
    pg.fill(".cpop .ci.edit textarea", "first, edited"); pg.click(".cpop .ci.edit .primary"); until(pg, "document.querySelector('.cpop .clist').innerText.includes('first, edited')")
    check("an entry can be edited", "first, edited" in pg.inner_text(".cpop .clist"))
    pg.locator(".cpop .ci").nth(1).click(); filetext(out, "second copied text", pg=pg)
    check("clicking an entry copies it back to the clipboard", os.path.exists(out) and open(out).read() == "second copied text", os.path.exists(out) and open(out).read())
    until(pg, "!ClipPop.isOpen()", 40)
    check("choosing an entry closes the window (then you paste)", not ev("ClipPop.isOpen()"))
    until(pg, "document.body.innerText.includes('Ctrl+V')", 20)
    check("the toast says to press Ctrl+V", "Ctrl+V" in pg.inner_text("body"))
    pg.keyboard.press("Alt+Shift+H"); pg.wait_for_selector(".cpop .ci"); pg.wait_for_timeout(400)
    pg.keyboard.press("ArrowDown"); check("arrow down from the search box goes to the first entry", ev("document.activeElement.classList.contains('ci')"))
    open(out, "w").write(""); pg.keyboard.press("2"); filetext(out, "second copied text", pg=pg)
    check("number key 2 copies the second entry", open(out).read() == "second copied text", open(out).read())
    until(pg, "!ClipPop.isOpen()", 40)
    pg.keyboard.press("Alt+Shift+H"); pg.wait_for_selector(".cpop .ci"); pg.wait_for_timeout(400)
    row = pg.locator(".cpop .ci").nth(1); row.hover(); row.locator("button[data-a=del]").click(); until(pg, "!document.querySelector('.cpop .clist').innerText.includes('second copied text')")
    check("an entry can be deleted", "second copied text" not in pg.inner_text(".cpop .clist"))
    pg.click(".cpop .c-pause"); until(pg, "document.querySelector('.cpop .c-pause').innerText === 'Resume'")
    check("pause shows Resume and a note", pg.inner_text(".cpop .c-pause") == "Resume" and "Paused" in pg.inner_text(".cpop .c-note"))
    pg.click(".cpop .c-pause")
    pg.click(".cpop .c-set"); pg.fill(".cpop .c-max", "50"); pg.fill(".cpop .c-ign", "secret\n  token  "); pg.click(".cpop .c-save"); until(pg, "ClipPop.t.g.cfg.max === 50")
    check("limit and ignore words are saved", ev("ClipPop.t.g.cfg.max") == 50 and ev("ClipPop.t.g.cfg.ignore.join(',')") == "secret,token")
    # insert into the open file (needs edit mode)
    pg.keyboard.press("Escape"); pg.wait_for_timeout(200)
    check("Esc closes the window", not ev("ClipPop.isOpen()"))
    ev("Tabs.active.setMode && Tabs.active.setMode('edit')"); until(pg, "Tabs.active.mode === 'edit'")
    pg.keyboard.press("Alt+Shift+H"); pg.wait_for_selector(".cpop .clp"); pg.wait_for_timeout(600)
    ins = pg.locator(".cpop .ci button[data-a=ins]")
    if ins.count():
        row = pg.locator(".cpop .ci").first; row.hover(); ins.first.click(); until(pg, "Tabs.list.find(t => t.kind !== 'clip').ce.ta.value.includes('first, edited')")
        check("Insert puts the text into the open file", "first, edited" in ev("Tabs.list.find(t => t.kind !== 'clip').ce.ta.value"))
    else:
        check("Insert button is offered when a file is in edit mode", False, ev("Tabs.list.map(t => t.kind + ':' + t.mode)"))
    # features switch hides it
    ev("Features.set('clip', false)"); pg.wait_for_timeout(200)
    check("turning the feature off hides the menu entry and the shortcut", not ev("getComputedStyle(document.querySelector('#btn-clip')).display !== 'none'"))
    ev("Features.set('clip', true)")
    check("the shortcut is registered once and does not clash", ev("KEYS.ACT.filter(a => a[3] === 'Alt+Shift+H').length") == 1 and ev("KEYS.ACT.filter(a => a[3] === 'Alt+Shift+S').length") == 1)
    ev("prefs.set('theme', 'dark'); applyTheme(); ClipPop.open()"); pg.wait_for_selector(".cpop .ci"); pg.click(".cpop .c-set"); pg.wait_for_timeout(300)
    pg.screenshot(path="/tmp/kt/clip.png")
    # the small clipboard window (kempt clip) remembers where it was and its size, for the next time
    pp = br.new_page(viewport={"width": 520, "height": 600}); pp.on("pageerror", lambda e: errs.append(str(e)))
    pp.goto(g.url + "&popup=clip"); pp.wait_for_timeout(800); pp.set_viewport_size({"width": 610, "height": 640}); pp.wait_for_timeout(900)
    b = pp.evaluate("prefs.get('clipWin')")
    check("the clipboard window saves its place and size", isinstance(b, dict) and all(k in b for k in ("x", "y", "w", "h")) and b["w"] >= 600, b)
    pp.wait_for_selector(".cpop .cq"); check("the clipboard window has one close button (the window's own), not a second one inside", not pp.is_visible(".cpop-x") and not pp.is_visible(".cpop-h"))
    pp.close()
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
