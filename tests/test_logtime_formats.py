"""Go to time / Extract work for more than one log layout (nginx, syslog, level first, Unix time, day-first)."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
ok = True
def chk(n, c, d=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + ("" if c else "  " + str(d)[:200])); ok &= bool(c)
d = tempfile.mkdtemp()
def mk(name, fmt, n=3000):
    p = os.path.join(d, name)
    with open(p, "w") as f:
        for m in range(n): f.write(fmt(m) + "\n")
    return p
hms = lambda m: (10 + m // 1200, (m // 20) % 60, (m % 20) * 3)
files = {
  "nginx.log": mk("nginx.log", lambda m: '10.0.0.1 - - [27/Nov/2026:%02d:%02d:%02d +0000] "GET /r%d HTTP/1.1" 200 5' % (*hms(m), m)),
  "nginx2.log": mk("nginx2.log", lambda m: '27/Nov/2026:%02d:%02d:%02d +0000 GET /r%d' % (*hms(m), m)),
  "syslog.log": mk("syslog.log", lambda m: 'Nov 27 %02d:%02d:%02d host app[1]: request %d' % (*hms(m), m)),
  "level.log": mk("level.log", lambda m: 'INFO  2026-11-27 %02d:%02d:%02d.000 request %d' % (*hms(m), m)),
  "dmy.log": mk("dmy.log", lambda m: '27.11.2026 %02d:%02d:%02d request %d' % (*hms(m), m)),
  "epoch.log": mk("epoch.log", lambda m: '%d request %d' % (1795773600 + m * 3, m)),
}
def run(name, want_line_near):
    with sync_playwright() as pw:
        br = pw.chromium.launch(); g = Gui([files[name]]); errs = []
        pg = br.new_page(viewport={"width": 1400, "height": 860}); pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.goto(g.url); 
        for _ in range(60):
            try:
                if pg.evaluate("() => Tabs.list.length") >= 1: break
            except Exception: pass
            pg.wait_for_timeout(250)
        pg.wait_for_timeout(800)
        pg.evaluate("() => Tabs.active.openFind(false)"); pg.wait_for_timeout(300)
        pg.wait_for_selector(".find .gtt:visible"); pg.locator(".find .gtt:visible").first.click(); pg.wait_for_timeout(600)
        m = pg.locator("#sb-msg").first.inner_text()
        chk(f"{name}: shows span", "→" in m and "Log covers" in m, m)
        pg.fill(".find .gt:visible", "11:15"); pg.press(".find .gt:visible", "Enter"); pg.wait_for_timeout(700)
        m = pg.locator("#sb-msg").first.inner_text()
        chk(f"{name}: go to 11:15 lands near line {want_line_near}", f"Line {want_line_near:,}" in m, m)
        pg.locator(".find .rgt:visible").first.click(); pg.wait_for_timeout(300); pg.fill(".find .rf:visible", "11:15"); pg.fill(".find .rt:visible", "11:16"); pg.press(".find .rt:visible", "Enter"); pg.wait_for_timeout(1200)
        chk(f"{name}: extract opens a tab", pg.evaluate("() => Tabs.list.length") == 2, pg.evaluate("() => Tabs.list.length"))
        chk(f"{name}: no page errors", not errs, errs)
        br.close(); g.stop()
for n in files: run(n, 1501)
sys.exit(0 if ok else 1)
