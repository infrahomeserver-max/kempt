"""Table view: the column headings stay over their columns when the table is scrolled sideways, also when it stops part-way
into a column (they used to slide off by that part)."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
os.environ.pop("KEMPT_CONFIG_DIR", None)   # Gui() starts read-only, so a CSV opens straight in the table
d = tempfile.mkdtemp(); f = os.path.join(d, "gl.csv")
open(f, "w").write(",".join(f"column_{c}" for c in range(14)) + "\n" + "".join(",".join(f"r{r}c{c}" for c in range(14)) + "\n" for r in range(200)))
LINE_UP = """(() => { const p = document.querySelector('.panel.show'), r = p.querySelector('.trow:not(.loading)');
  const hs = Object.fromEntries([...p.querySelectorAll('.thc .hc')].map(h => [h.dataset.c, Math.round(h.getBoundingClientRect().left)]));
  const cs = [...r.querySelectorAll('.cells > *')].map(c => Math.round(c.getBoundingClientRect().left));
  const t = Tabs.active.tv, [a] = t.visCols(); return { off: t.hoff - t.x[a], pairs: cs.map((x, i) => [hs[a + i], x]) }; })()"""
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([f]); errs = []
    pg = br.new_page(viewport={"width": 1300, "height": 760}); pg.set_default_timeout(20000)
    pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url)
    try:
        pg.wait_for_function("() => Tabs.active && Tabs.active.info && Tabs.active.mode")   # the file is open (whatever mode it chose)
        if pg.evaluate("Tabs.active.mode") != "table": pg.evaluate("Tabs.active.setMode('table')")   # a slow machine may start it in text: ask for the table
        pg.wait_for_function("() => Tabs.active && Tabs.active.mode === 'table' && document.querySelector('.panel.show .trow:not(.loading)')")
    except Exception:
        print("STATE", pg.evaluate("({tabs: Tabs.list.map(t => [t.kind, t.mode, t.info && t.info.name]), body: document.body.innerText.slice(0, 300)})"), errs); raise
    tb = pg.locator(".panel.show .tbody").bounding_box(); pg.mouse.move(tb["x"] + 400, tb["y"] + 100)
    for dx in (137, 137, 51, 260):
        pg.mouse.wheel(dx, 0); pg.wait_for_timeout(400)
        r = pg.evaluate(LINE_UP)
        check(f"after scrolling {dx}px more ({r['off']}px into a column): every heading is over its column", r["pairs"] and all(h is not None and abs(h - x) <= 1 for h, x in r["pairs"]), r)
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
