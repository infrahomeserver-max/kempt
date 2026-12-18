"""Tray "Close Kempt window" while Kempt is a browser tab: only that tab closes, never the browser or its other tabs."""
import os, sys, subprocess
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *

PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")

os.environ["UI_EDITABLE"] = "1"
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); errs = []
    ctx = br.new_context()
    other = ctx.new_page(); other.goto("about:blank")
    # a tab the browser may close (the way a tab opened from the command line is: one history entry), next to another tab
    with ctx.expect_page() as ev: other.evaluate(f"window.open('{g.url}')")
    pg = ev.value; pg.set_default_timeout(15000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.wait_for_timeout(1500)
    pg.bring_to_front(); pg.wait_for_timeout(300)
    check('opened with one history entry', pg.evaluate('history.length') == 1)
    r = pg.evaluate("api('service/close_window', {})")
    check("server answers ok", r.get("ok") is True, r)
    for _ in range(40):
        if pg.is_closed(): break
        try: pg.wait_for_timeout(250)
        except Exception: break
    check("the Kempt tab closed itself", pg.is_closed())
    check("the other tab and the browser are still there", not other.is_closed() and len(ctx.pages) == 1 and br.is_connected())
    check("no page errors", not errs, errs)
    # a tab the browser refuses to close keeps open and says how to close it by hand
    pg2 = ctx.new_page(); pg2.goto(g.url); pg2.wait_for_timeout(1200)
    pg2.evaluate("window.close = () => {}")
    pg2.evaluate("api('service/close_window', {})"); pg2.wait_for_timeout(2500)
    check("a refused close shows how to close it by hand", "Ctrl+W" in pg2.inner_text("body"))
    # Quit Kempt from the tray: every Kempt tab closes itself (the other tab stays), then the server stops
    with ctx.expect_page() as ev2: other.evaluate(f"window.open('{g.url}')")
    q1 = ev2.value; q1.wait_for_timeout(1500)
    with ctx.expect_page() as ev3: other.evaluate(f"window.open('{g.url}')")
    q2 = ev3.value; q2.wait_for_timeout(1500); q2.bring_to_front(); q2.wait_for_timeout(300)
    try: q2.evaluate("api('service/quit', {check: true})")
    except Exception: pass   # this very page closes itself while the answer comes back
    for _ in range(40):
        if q1.is_closed() and q2.is_closed(): break
        try: other.wait_for_timeout(250)
        except Exception: break
    check("Quit closes every Kempt tab", q1.is_closed() and q2.is_closed(), (q1.is_closed(), q2.is_closed()))
    check("and leaves the other tab and the browser alone", not other.is_closed() and br.is_connected())
    g.stop(); br.close()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
