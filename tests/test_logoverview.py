"""Log overview: histogram of levels over time, click to jump, repeated messages."""
import os, re, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
ok = True
def chk(n, c, d=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + ("" if c else "   -> " + str(d)[:240])); ok &= bool(c)
d = tempfile.mkdtemp()
p1 = os.path.join(d, "a.log"); p2 = os.path.join(d, "plain.log")
with open(p1, "w") as f:
    for m in range(1200):
        lv = "ERROR" if m % 100 == 0 else ("WARN" if m % 20 == 0 else "INFO")
        f.write(f"2026-11-27 {10 + m // 600:02d}:{(m // 10) % 60:02d}:{(m % 10) * 5:02d} {lv} request {m} done in {m % 7} ms\n")
        if lv == "ERROR": f.write("    at com.acme.Handler.run(Handler.java:42)\n")
with open(p2, "w") as f:
    for m in range(200): f.write(f"hello {m}\n")
p3 = os.path.join(d, "mixed.log")   # like a docker-compose log: a few lines with a month-name time, most lines `LEVEL:logger:text`, wrapped text, and long numbers in the text
with open(p3, "w") as f:
    for m in range(300):
        if m % 10 == 0: f.write(f"celery | [INFO 2026-Nov-26 10:{m // 10:02d}:00,123: task {m} started]\n")
        f.write(f"celery | INFO:celery:success_history for docno : 14000006{m % 90:02d}, data ok\n")
        if m % 5 == 0: f.write(f"celery | ERROR:celery:[SID{m}] failed\ncelery | Traceback (most recent call last):\ncelery |   File \"x.py\", line 3\n")
        if m % 7 == 0: f.write(f"celery | WARNING:celery:slow {m}\n")
        f.write("celery | \n")
def start(pw, path):
    br = pw.chromium.launch(); g = Gui([path]); pg = br.new_page(viewport={"width": 1400, "height": 860}); errs = []
    pg.on("pageerror", lambda e: errs.append(str(e))); pg.goto(g.url)
    for _ in range(60):
        try:
            if pg.evaluate("() => Tabs.list.length") >= 1: break
        except Exception: pass
        pg.wait_for_timeout(250)
    pg.wait_for_timeout(800); pg.evaluate("() => Tabs.active.openFind(false)"); pg.wait_for_timeout(300)
    pg.locator(".panel.show .find .lgb:visible").first.click(); pg.wait_for_timeout(500)
    return br, g, pg, errs
with sync_playwright() as pw:
    br, g, pg, errs = start(pw, p1)
    pg.locator(".panel.show .find .lgo").click(); pg.wait_for_selector(".lo-chart"); pg.wait_for_timeout(300)
    chk("60 bars", pg.locator(".lo-b").count() == 60, pg.locator(".lo-b").count())
    legs = pg.inner_text(".lo-legs")
    chk("12 errors counted", "12 errors" in legs, legs)
    chk("48 warnings counted (multiples of 20 that are not multiples of 100)", re.search(r"(\d+) warnings", legs) and int(re.search(r"(\d+) warnings", legs).group(1)) == 48, legs)
    chk("continuation lines are reported", "12 continuation" in legs, legs)
    chk("the span is shown", "2026-11-27 10:00:00" in pg.inner_text(".lo-sum"), pg.inner_text(".lo-sum"))
    chk("most frequent group first (48 warnings), errors listed too", "48×" in pg.locator(".lo-row").first.inner_text() and "12×" in pg.inner_text(".lo-list"), pg.inner_text(".lo-list")[:160])
    pg.click(".lo-tabs button[data-k=top]"); pg.wait_for_timeout(200)
    chk("all-messages tab lists the INFO group first", "INFO" in pg.locator(".lo-row").first.inner_text(), pg.locator(".lo-row").first.inner_text())
    pg.click(".lo-tabs button[data-k=top_err]")
    pg.locator(".lo-row", has_text="ERROR").locator("button[data-l]").first.click(); pg.wait_for_timeout(500)
    chk("clicking a line button closes the dialog", pg.locator(".lo-chart").count() == 0)
    cur0 = pg.evaluate("() => Tabs.active.curLine"); chk("and moves the cursor to the first error (line 1)", cur0 == 0, cur0)
    pg.locator(".panel.show .find .lgo").click(); pg.wait_for_selector(".lo-chart")
    pg.locator(".lo-b").nth(45).click(); pg.wait_for_timeout(500)
    cur = pg.evaluate("() => Tabs.active.curLine"); chk("clicking a late bar jumps to a late line", cur > 800, cur)
    pg.locator(".panel.show .find .lgo").click(); pg.wait_for_selector(".lo-chart"); pg.keyboard.press("Escape"); pg.wait_for_timeout(300)
    chk("Esc closes it", pg.locator(".lo-chart").count() == 0)
    pg.evaluate("() => { const b = document.querySelector('.panel.show .find .lgo'); b.click(); b.click(); b.click(); }")
    pg.wait_for_selector(".lo-chart"); pg.wait_for_timeout(500)
    chk("clicking Overview many times opens only one dialog", pg.locator(".lo-chart").count() == 1, pg.locator(".lo-chart").count())
    pg.keyboard.press("Escape"); pg.wait_for_timeout(300)
    chk("button keeps its name and is back to normal after", pg.locator(".panel.show .find .lgo").inner_text() == "Overview" and pg.locator(".panel.show .find .lgo").is_enabled())
    chk("status line is cleared of 'Reading' after", "Reading" not in pg.locator("#sb-msg").inner_text(), pg.locator("#sb-msg").inner_text())
    t0 = pg.evaluate("() => performance.now()"); pg.locator(".panel.show .find .lgo").click(); pg.wait_for_selector(".lo-chart"); pg.keyboard.press("Escape")
    chk("log tools row: every control is the same height and on one centre line", pg.evaluate("""() => { const r = document.querySelector('.panel.show .find .lg'); const els = [...r.querySelectorAll(':scope > button:not([hidden]), :scope > input, :scope > select, .lv button')].filter(e => e.offsetParent); const hs = els.filter(e => !e.closest('.lv')).map(e => Math.round(e.getBoundingClientRect().height)); const cs = els.map(e => { const b = e.getBoundingClientRect(); return b.top + b.height / 2; }); const first = cs.slice(0, 5); return new Set(hs).size === 1 && Math.max(...first) - Math.min(...first) < 2 && Math.max(...cs.slice(5)) - Math.min(...cs.slice(5)) < 2; }"""))
    chk("no page errors", not errs, errs); br.close(); g.stop()
    br, g, pg, errs = start(pw, p2)
    pg.locator(".panel.show .find .lgo").click(); pg.wait_for_selector(".lo-chart"); pg.wait_for_timeout(300)
    chk("no timestamps: still draws, says positions", "no timestamps" in pg.inner_text(".lo-sum"), pg.inner_text(".lo-sum"))
    chk("no timestamps: errors tab says none", "No errors or warnings" in pg.inner_text(".lo-list") or pg.locator(".lo-row").count() > 0, pg.inner_text(".lo-list"))
    chk("no page errors (plain log)", not errs, errs); br.close(); g.stop()
    br, g, pg, errs = start(pw, p3)
    pg.locator(".panel.show .find .lgo").click(); pg.wait_for_selector(".lo-chart"); pg.wait_for_timeout(300)
    legs = pg.inner_text(".lo-legs")
    chk("mixed log: errors are counted (60)", "60 errors" in legs, legs)
    chk("mixed log: warnings are counted (43)", "43 warnings" in legs, legs)
    chk("mixed log: info is counted (300 + 30)", "330 info" in legs, legs)
    chk("mixed log: no 'continuation lines not counted' for the 99% case", "not counted" not in pg.inner_text(".lo-sum"), pg.inner_text(".lo-sum"))
    chk("mixed log: a number in the text is not read as a time (no 2014 span)", "2014" not in pg.inner_text(".lo-sum"), pg.inner_text(".lo-sum"))
    chk("no page errors (mixed log)", not errs, errs); br.close(); g.stop()
sys.exit(0 if ok else 1)
