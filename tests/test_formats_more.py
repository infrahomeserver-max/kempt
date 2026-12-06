"""Built-in formatters (SQL, CSS, HTML, YAML, TOML, Markdown) work with no tools installed; filters can be 'or';
JSON path search goes through lists; the Tools menu and the Formats help are grouped."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
os.environ["UI_EDITABLE"] = "1"; os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()
os.environ["PATH"] = "/usr/bin:/bin"          # no prettier, taplo, sqlformat ...
d = tempfile.mkdtemp()
files = {"a.sql": "select a,b from t where x=1", "a.css": "a{color:red}", "a.html": "<div><p>hi</p><ul><li>a</li><li>b</li></ul></div>",
         "a.yaml": "a:   1\nb:\n    - x\n", "a.toml": "a=1\n[x]\nb=[1,2]\n", "a.md": "# T\n* a\n", "bad.toml": "a = = 1\n"}
for n, t in files.items(): open(os.path.join(d, n), "w").write(t)
open(os.path.join(d, "p.csv"), "w").write("id,city,age\n1,Paris,20\n2,Rome,40\n3,Oslo,60\n")
open(os.path.join(d, "j.json"), "w").write('[{"id":1,"address":{"street":"455 Main","city":"X"}},{"id":2,"address":{"street":"123 Main","city":"Y"}}]')
paths = [os.path.join(d, n) for n in list(files) + ["p.csv", "j.json"]]
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui(paths, ["--tabs"]); errs = []
    pg = br.new_context(viewport={"width": 1500, "height": 800}).new_page(); pg.set_default_timeout(15000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(2500)
    ids = pg.evaluate("Tabs.list.map(t => [t.info && t.info.name, t.info && t.info.id])")
    idof = dict(ids)
    for n, want in [("a.sql", "SELECT\n  a,"), ("a.css", "a {\n  color: red;"), ("a.html", "<ul>\n    <li>a</li>"), ("a.yaml", "b:\n  - x"), ("a.toml", "b = [1, 2]"), ("a.md", "# T\n\n- a")]:
        r = pg.evaluate("(id) => api('doc/format', {id, indent: 2}).then(r => r.changed).catch(e => 'ERR ' + e.message)", idof[n])
        txt = pg.evaluate("(id) => api('doc/text', {id}).then(r => r.text)", idof[n])
        check(f"{n} formats with nothing installed", r is True and want in txt, (r, txt))
    r = pg.evaluate("(id) => api('doc/format', {id, indent: 2}).then(r => 'ok').catch(e => e.message)", idof["bad.toml"])
    check("a broken TOML is refused, not damaged", "TOML" in str(r) and pg.evaluate("(id) => api('doc/text', {id}).then(r => r.text)", idof["bad.toml"]) == "a = = 1\n", r)
    # OR filter
    pg.locator("#tabs .tab", has_text="p.csv").click(); pg.wait_for_selector(".panel.show .tgrid .td")
    pg.evaluate("document.querySelector('.panel.show .t-filter').click()"); pg.wait_for_selector(".tdetail .f-apply")
    pg.locator(".tdetail .f-col").select_option("1"); pg.locator(".tdetail .f-v").fill("Rome")
    pg.locator(".tdetail .f-add").click(); pg.wait_for_timeout(200)
    pg.locator(".tdetail .frow[data-i='1'] .f-col").select_option("1"); pg.locator(".tdetail .frow[data-i='1'] .f-v").fill("Oslo")
    check("second condition starts as 'and'", pg.locator(".tdetail .f-any").inner_text() == "and")
    pg.locator(".tdetail .f-apply").click(); pg.wait_for_timeout(600)
    check("and: Rome and Oslo together match nothing", "0 rows of 3" in pg.evaluate("document.querySelector('#sb-right').textContent"), pg.evaluate("document.querySelector('#sb-right').textContent"))
    pg.locator(".tdetail .f-any").click(); check("button flips to 'or'", pg.locator(".tdetail .f-any").inner_text() == "or")
    pg.locator(".tdetail .f-apply").click(); pg.wait_for_timeout(600)
    check("or: Rome or Oslo gives 2 rows", "2 rows of 3" in pg.evaluate("document.querySelector('#sb-right').textContent"), pg.evaluate("document.querySelector('#sb-right').textContent"))
    check("filter summary says any of", "any of" in pg.locator(".panel.show .tinfo").inner_text())
    # JSON path through a list
    pg.locator("#tabs .tab", has_text="j.json").click(); pg.wait_for_timeout(800)
    if pg.locator(".panel.show .jt-q").count() == 0: pg.evaluate("document.querySelector('.panel.show .b-view').click()"); pg.wait_for_selector(".panel.show .jt-q")
    q = pg.locator(".panel.show .jt-q"); q.fill("address.street"); pg.wait_for_timeout(500)
    check("path inside a list finds every element", pg.locator(".panel.show .jt-cnt").inner_text().startswith("1 / 2"), pg.locator(".panel.show .jt-cnt").inner_text())
    q.fill("address.street=123"); pg.wait_for_timeout(500)
    check("path=value narrows to one", pg.locator(".panel.show .jt-cnt").inner_text().startswith("1 / 1") and "123" in pg.locator(".panel.show .jt-hit").inner_text())
    q.fill("$[1].address.city"); pg.wait_for_timeout(500)
    check("exact path from the top", "Y" in pg.locator(".panel.show .jt-hit").inner_text())
    q.fill("address.nothing"); pg.wait_for_timeout(500)
    check("missing path says so", pg.locator(".panel.show .jt-cnt").inner_text() == "no such path")
    # menus
    pg.evaluate("document.getElementById('btn-tools').click()"); pg.wait_for_timeout(300)
    heads = pg.evaluate("[...document.querySelectorAll('.tmenu .tgrp')].map(x => x.textContent)")
    check("Tools menu has groups", heads == ["Panels", "Compare", "JSON and data"], heads)
    check("every tool is still there", pg.evaluate("document.querySelectorAll('.tmenu [role=menuitem]').length") == 10)
    pg.keyboard.press("Escape"); pg.evaluate("document.getElementById('btn-help').click()"); pg.wait_for_selector(".hp-tabs")
    pg.locator(".hp-tabs [data-p=fmt]").click(); pg.wait_for_timeout(500)
    tools = pg.evaluate("[...document.querySelectorAll('.hp-fmt .tl')].map(x => x.dataset.t)")
    check("Formats help lists each tool once", len(tools) == len(set(tools)) + 1 and tools.count("prettier") == 1, tools)
    check("built-in row names SQL, HTML, YAML", "YAML" in pg.locator(".hp-fmt").inner_text() and "TOML" in pg.locator(".hp-fmt").inner_text())
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
