"""Tools menu shows file-only tools only when a file is open; dark theme is the logo's navy, Graphite keeps the grey; Save as is not a download arrow."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()
d = tempfile.mkdtemp(); f = os.path.join(d, "a.json"); open(f, "w").write('{"a":1}')
vis = lambda pg, i: pg.evaluate(f"getComputedStyle(document.querySelector('#{i}')).display") != "none"
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([], ["--tabs"]); errs = []
    pg = br.new_context(viewport={"width": 1300, "height": 700}).new_page(); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(1800)
    check("no file: query, schema, convert, redact are hidden", not any(vis(pg, i) for i in ("btn-query", "btn-schema", "btn-convert", "btn-redact")))
    check("no file: Decode and the panels stay", all(vis(pg, i) for i in ("btn-decode", "btn-clock", "btn-paste")))
    pg.evaluate(f"actions.openPath({f!r})"); pg.wait_for_timeout(1500)
    check("a file is open: they appear", all(vis(pg, i) for i in ("btn-query", "btn-schema", "btn-convert", "btn-redact")))
    pg.evaluate("Tabs.close(Tabs.active, true)"); pg.wait_for_timeout(500)
    check("closing the last file hides them again", not vis(pg, "btn-query"))
    bg = lambda t: (pg.evaluate(f"document.documentElement.dataset.theme='{t}'"), pg.wait_for_timeout(150), pg.evaluate("getComputedStyle(document.body).backgroundColor"))[2]
    check("dark is the logo navy", bg("dark") == "rgb(15, 24, 36)")
    check("graphite keeps the neutral grey", bg("graphite") == "rgb(30, 30, 30)")
    check("Save as no longer uses the download arrow icon", "M12 3v12m0 0-4-4m4 4 4-4" not in pg.evaluate("IC.saveas"))
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
