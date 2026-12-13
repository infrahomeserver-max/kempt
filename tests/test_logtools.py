"""Log tools in the Find box: level chips, go to time, extract a time range, saved searches."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
def poll(f, t=12):
    end = time.time() + t
    while time.time() < end:
        try:
            if f(): return True
        except Exception: pass
        time.sleep(0.2)
    return False
d = tempfile.mkdtemp(); path = os.path.join(d, "app.log")
lv = ["INFO", "INFO", "WARN", "INFO", "ERROR"]
with open(path, "w") as f:
    for m in range(600):
        f.write(f"2026-11-27 {10 + m // 120:02d}:{(m // 2) % 60:02d}:{(m % 2) * 30:02d}.000 {lv[m % 5]} [w{m % 3}] request {m}\n")
        if m % 50 == 7: f.write("    at com.example.Foo.bar(Foo.java:12)\n    at com.example.Main.run(Main.java:9)\n")
plain = os.path.join(d, "plain.txt"); open(plain, "w").write("hello\nworld\n")
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([path]); errs = []
    pg = br.new_page(viewport={"width": 1400, "height": 860}); pg.set_default_timeout(15000)
    pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); poll(lambda: pg.evaluate("() => Tabs.list.length") >= 1); pg.wait_for_timeout(800)
    pg.evaluate("() => Tabs.activate(Tabs.list.find(t => t.info && t.info.name === 'app.log'))"); pg.wait_for_timeout(500)
    pg.evaluate("() => Tabs.active.openFind(false)"); pg.wait_for_timeout(300)
    check("the log icons are there", poll(lambda: pg.locator(".find .lvb:visible").count() >= 1))
    pg.locator(".find .gtt:visible").first.click(); pg.wait_for_timeout(600)
    msg = pg.locator("#sb-msg").first.inner_text()
    check("shows the span of the log", "2026-11-27 10:00:00" in msg and "→" in msg, msg)
    # level chip
    pg.locator(".find .lvb:visible").first.click(); pg.wait_for_timeout(200)
    pg.locator(".find .lv button:visible").nth(0).click()
    check("error chip searches errors", poll(lambda: "120" in pg.locator(".find .cnt:visible").first.inner_text()), pg.locator(".find .cnt:visible").first.inner_text())
    pg.locator(".find .lv button:visible").nth(1).click()
    check("the level is not typed into the box", pg.locator(".find .q:visible").first.input_value() == "")
    check("error+warn together", poll(lambda: "240" in pg.locator(".find .cnt:visible").first.inner_text()), pg.locator(".find .cnt:visible").first.inner_text())
    pg.locator(".find .lv button:visible").nth(0).click(); pg.locator(".find .lv button:visible").nth(1).click(); pg.wait_for_timeout(400)
    check("chips off clears the search", pg.locator(".find .q:visible").first.input_value() == "")
    # go to time
    pg.locator(".find .gtt:visible").first.click(); pg.wait_for_timeout(300)
    check("one tool line at a time", pg.locator(".find .tl:visible").count() == 1)
    gt = pg.locator(".find .gt:visible").first; gt.fill("10:30"); gt.press("Enter"); pg.wait_for_timeout(500)
    msg = pg.locator("#sb-msg").first.inner_text()
    check("go to time lands on 10:30", "10:30:00" in msg and "Line" in msg, msg)
    check("status bar moved", pg.evaluate("() => Tabs.active.curLine") > 40, pg.evaluate("() => Tabs.active.curLine"))
    gt.fill("nonsense"); gt.press("Enter"); pg.wait_for_timeout(400)
    check("bad time says so", "Could not read" in pg.locator("#sb-msg").first.inner_text())
    # extract
    pg.locator(".find .rgt:visible").first.click(); pg.wait_for_timeout(300)
    pg.locator(".find .rf:visible").first.fill("10:10"); pg.locator(".find .rt:visible").first.fill("10:19"); pg.locator(".find .rgb:visible").first.click()
    check("range opens a new tab", poll(lambda: pg.evaluate("() => Tabs.list.some(t => /10\\.10-10\\.19/.test((t.info && t.info.name) || ''))")))
    check("range has 10 minutes of lines", poll(lambda: pg.evaluate("() => { const t = Tabs.active; return t && t.info && t.info.lines >= 20 && t.info.lines < 26; }")), pg.evaluate("() => Tabs.active.info.lines"))
    # saved searches
    pg.evaluate("() => Tabs.activate(Tabs.list.find(t => t.info && t.info.name === 'app.log'))"); pg.wait_for_timeout(400)
    if not pg.locator(".find .q:visible").count(): pg.evaluate("() => Tabs.active.openFind(false)")
    q = pg.locator(".find .q:visible").first; q.fill("request 5"); pg.wait_for_timeout(500)
    pg.locator(".find .svm:visible").first.click(); pg.wait_for_timeout(300)
    pg.locator(".find .sv-save:visible").click(); pg.wait_for_timeout(300)
    pg.locator("input[type=text]:visible").last.fill("fives"); pg.keyboard.press("Enter"); pg.wait_for_timeout(500)
    check("saved search is stored", poll(lambda: "fives" in str(pg.evaluate("() => prefs.get('saved', [])"))))
    check("saving the same search again makes no copy", pg.evaluate("() => { const n = prefs.get('saved', []).length; document.querySelector('.panel.show .find .sv-save').click(); return n; }") == 1 and poll(lambda: "Already saved" in pg.locator("#sb-msg").first.inner_text()))
    q.fill(""); pg.wait_for_timeout(300)
    check("saved search is listed on the saved line", poll(lambda: "fives" in pg.locator(".find .svc:visible").inner_text()))
    pg.locator(".find .svc .sv-chip", has_text="fives").click(); pg.wait_for_timeout(400)
    check("saved search restores the text", q.input_value() == "request 5")
    pg.evaluate("() => prefs.set('saved', [{ n: 'zzz', s: { q: 'zzz' } }, ...prefs.get('saved', [])])"); pg.evaluate("() => Tabs.active.find.svRender()")
    pg.locator(".find .svc .sv-chip", has_text="fives").click(); pg.wait_for_timeout(300)
    check("the last used comes first", pg.evaluate("() => prefs.get('saved', [])[0].n") == "fives")
    pg.fill(".panel.show .find .svq", "fiv"); pg.wait_for_timeout(200)
    check("the box narrows the saved searches", pg.locator(".find .svc .sv-chip:visible").count() == 1 and "1 of 2" in pg.locator(".find .svn:visible").inner_text())
    pg.locator(".find .svc .sv-chip", has_text="fives").click(button="right"); pg.wait_for_timeout(200)
    pg.locator(".fmenu button", has_text="Delete").first.click(); pg.wait_for_timeout(300)
    check("saved search can be deleted from its right-click menu", "fives" not in str(pg.evaluate("() => prefs.get('saved', [])")))
    pg.keyboard.press("Escape"); pg.wait_for_timeout(200)
    # a file without timestamps
    pg.evaluate("p => actions.openPath(p)", plain); pg.wait_for_timeout(1000)
    pg.evaluate("() => Tabs.active.openFind(false)"); pg.wait_for_timeout(300)
    pg.wait_for_timeout(800)
    check("a file without timestamps has no log icons", pg.locator(".panel.show .find .lvb:visible").count() == 0)
    pg.evaluate("() => Tabs.active.find.openTool('gt', true)"); pg.wait_for_timeout(500)
    check("plain text explains there are no timestamps", "No timestamps" in pg.locator("#sb-msg").first.inner_text())
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
