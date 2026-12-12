"""Log overview analysis: rows read as messages (no time in front) and group the same message (numbers glued to words, short hex
ids); Find all puts the pattern into the find bar; Sources, Busiest moments and Quiet gaps; first / last error; the legend hides a
level; a drag across the chart picks a range: Zoom in (and back) or Extract; the filter box; Copy report."""
import os, sys, tempfile, json
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
ok = True
def check(n, c, extra=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + (f"  {str(extra)[:300]}" if extra and not c else "")); ok &= bool(c)
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()
L = []
t = 0
for i in range(240):
    t += 2 if i != 120 else 600          # ten quiet minutes in the middle
    h, mi, s = 9 + t // 3600, (t // 60) % 60, t % 60
    w = i % 4 + 1
    ts = f"[2025-01-15 {h:02}:{mi:02}:{s:02},{100 + i}: "
    if i % 20 == 5: L.append(ts + f"ERROR/ForkPoolWorker-{w}] Task tasks.send_alert[{i:04x}abcd-{(i * 7) % 65536:04x}] raised: ConnectionRefusedError")
    elif i % 10 == 3: L.append(ts + f"WARNING/ForkPoolWorker-{w}] API response slow: {100 + i * 3}ms for GET /api/orders")
    else: L.append(ts + f"INFO/ForkPoolWorker-{w}] Task tasks.sync[{i:08x}] succeeded in {i % 9}.{i % 7}s")
f = os.path.join(tempfile.mkdtemp(), "celery.log"); open(f, "w").write("\n".join(L) + "\n")
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([f]); errs = []
    ctx = br.new_context(viewport={"width": 1200, "height": 950}, permissions=["clipboard-read", "clipboard-write"])
    pg = ctx.new_page(); pg.set_default_timeout(15000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_function("() => typeof Tabs !== 'undefined' && Tabs.active && Tabs.active.info"); pg.wait_for_timeout(800)
    pg.evaluate("Tabs.active.logOverview()"); pg.wait_for_selector(".lo-wrap .lo-row")
    rows = pg.eval_on_selector_all(".lo-wrap .lo-row", "e => e.map(r => [r.querySelector('.cnt').textContent, r.querySelector('code').textContent])")
    check("errors that differ only by ids are one row (12×)", any(c == "12×" and "send_alert" in m for c, m in rows), rows)
    check("warnings with different numbers in '…ms' are one row (24×)", any(c == "24×" and "API response slow" in m for c, m in rows), rows)
    check("rows start with the message, not the time", all(not m.startswith("[2025") for c, m in rows), rows[:2])
    facts = pg.inner_text(".lo-facts")
    check("first and last error, and the longest quiet gap", "First error" in facts and "last" in facts and "quiet gap 10 min" in facts, facts)
    pg.click(".lo-tabs button[data-k=sources]")
    src = pg.eval_on_selector_all(".lo-wrap .lo-row code", "e => e.map(x => x.textContent)")
    check("Sources: the four workers", sorted(src) == ["ForkPoolWorker-1", "ForkPoolWorker-2", "ForkPoolWorker-3", "ForkPoolWorker-4"], src)
    pg.click(".lo-tabs button[data-k=gaps]")
    check("Quiet gaps: the ten minutes", "10 min" in pg.inner_text(".lo-wrap .lo-list"))
    pg.click(".lo-tabs button[data-k=busy]")
    check("Busiest moments: listed, with errors first", pg.locator(".lo-wrap .lo-row").count() >= 5 and "error" in pg.locator(".lo-wrap .lo-row").first.inner_text())
    pg.click(".lo-tabs button[data-k=top]"); pg.fill(".lo-q", "slow")
    check("the filter box narrows the list", pg.locator(".lo-wrap .lo-row").count() == 1)
    pg.fill(".lo-q", "")
    # legend: hide info
    pg.click(".lo-leg[data-c=i]")
    check("the legend hides a level (chart and lists)", pg.locator(".lo-leg[data-c=i].off").count() == 1 and pg.locator(".lo-b i.i").count() == 0)
    pg.click(".lo-leg[data-c=i]")
    check("and shows it again", pg.locator(".lo-b i.i").count() > 0)
    # drag a range
    ch = pg.locator(".lo-chart").bounding_box()
    pg.mouse.move(ch["x"] + 20, ch["y"] + ch["height"] - 10); pg.mouse.down(); pg.mouse.move(ch["x"] + ch["width"] * .3, ch["y"] + ch["height"] - 10, steps=6); pg.mouse.up()
    pg.wait_for_selector(".lo-selact:not([hidden])")
    check("a drag picks a range and says what is in it", "lines" in pg.inner_text(".lo-selact") and pg.is_visible(".lo-selbox"))
    n_all = pg.evaluate("Tabs.active._ov.r.lines")
    pg.click(".lo-selact .lo-zoom"); pg.wait_for_selector(".lo-back")
    z = pg.inner_text(".lo-sum")
    check("Zoom in shows only that range", "Whole log" in z and int(z.split("lines")[0].replace("← Whole log", "").strip().replace(",", "")) < 240, z)
    pg.click(".lo-back"); pg.wait_for_function("() => !document.querySelector('.lo-back')")
    check("← Whole log goes back", "240 lines" in pg.inner_text(".lo-sum"), pg.inner_text(".lo-sum"))
    pg.click(".lo-copy"); pg.wait_for_timeout(300)
    rep = pg.evaluate("navigator.clipboard.readText()")
    check("Copy report: a Markdown summary", rep.startswith("# Log overview: celery.log") and "## Errors and warnings that repeat" in rep and "## Sources" in rep and "## Quiet gaps" in rep, rep[:300])
    pg.click(".lo-tabs button[data-k=top_err]")
    pg.locator(".lo-wrap .lo-row", has_text="send_alert").first.locator(".lo-fa").click()
    pg.wait_for_function("() => document.querySelector('.panel.show .find .cnt') && /12/.test(document.querySelector('.panel.show .find .cnt').textContent)", timeout=10000)
    check("Find all: the find bar finds all 12 of them", "12" in pg.inner_text(".panel.show .find .cnt"), pg.inner_text(".panel.show .find .cnt"))
    check("no page errors", not errs, errs)
    br.close()
g.p.kill()
print("\n%s" % ("all passed" if ok else "FAILED")); sys.exit(0 if ok else 1)
