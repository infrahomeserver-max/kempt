"""Table view: cells can be edited (double-click, F2, Enter); filters stay; quotes are kept; the JSON tree finds paths; the apply buttons sit at the left."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
os.environ["UI_EDITABLE"] = "1"
cfg = tempfile.mkdtemp(); os.environ["KEMPT_CONFIG_DIR"] = cfg
d = tempfile.mkdtemp(); f = os.path.join(d, "p.csv"); j = os.path.join(d, "a.json")
open(f, "w").write('id,name,age,city\n1,Alice,28,New York\n2,"Bob, Jr",34,Los Angeles\n3,Charlie,22,Chicago\n')
open(j, "w").write('{"id":1,"address":{"street":"123 Main","city":"X"},"roles":["admin","editor"]}')
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([f, j], ["--tabs"]); errs = []
    pg = br.new_context(viewport={"width": 1500, "height": 800}).new_page(); pg.set_default_timeout(15000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(1800)
    disk = lambda: pg.evaluate("api('doc/text',{id:Tabs.list[0].info.id}).then(r=>r.text)")   # the open document (a save writes it to disk)
    pg.locator("#tabs .tab").nth(0).click(); pg.wait_for_selector(".panel.show .tgrid .td")
    cell = lambda r, c: pg.locator(".panel.show .tgrid .vs-row").nth(r).locator(".td").nth(c)
    # edit by double-click, Enter saves and moves down
    cell(0, 1).dblclick(); pg.wait_for_selector(".tcell-edit")
    check("double-click opens an edit box with the cell text", pg.evaluate("document.querySelector('.tcell-edit').value") == "Alice")
    pg.keyboard.press("Control+a"); pg.keyboard.type("Alicia"); pg.keyboard.press("Enter"); pg.wait_for_timeout(700)
    check("the change is in the document", "1,Alicia,28,New York" in disk(), disk())
    check("the other lines are untouched", '2,"Bob, Jr",34,Los Angeles' in disk() and disk().startswith("id,name,age,city\n"))
    check("the grid shows the new text", cell(0, 1).inner_text() == "Alicia")
    check("Enter moved the selection down", pg.evaluate("document.querySelector('.panel.show .td.act') && document.querySelector('.panel.show .td.act').innerText") == "Bob, Jr")
    # a quoted field keeps its quotes, a comma gets quoted
    pg.keyboard.press("F2"); pg.wait_for_selector(".tcell-edit"); pg.keyboard.press("Control+a"); pg.keyboard.type("Bobby, Sr"); pg.keyboard.press("Tab"); pg.wait_for_timeout(700)
    check("quoted field stays quoted", '2,"Bobby, Sr",34,Los Angeles' in disk(), disk())
    cell(2, 3).dblclick(); pg.wait_for_selector(".tcell-edit"); pg.keyboard.press("Control+a"); pg.keyboard.type('say "hi", ok'); pg.keyboard.press("Enter"); pg.wait_for_timeout(700)
    check("a comma and quotes in a value are escaped", '3,Charlie,22,"say ""hi"", ok"' in disk(), disk())
    # Esc cancels
    before = disk(); cell(1, 2).dblclick(); pg.wait_for_selector(".tcell-edit"); pg.keyboard.type("999"); pg.keyboard.press("Escape"); pg.wait_for_timeout(400)
    check("Esc cancels without touching the file", disk() == before and pg.locator(".tcell-edit").count() == 0)
    # undo
    pg.evaluate("document.querySelector('.panel.show .b-undo').click()"); pg.wait_for_timeout(900)
    check("Undo brings the previous text back", 'say ""hi""' not in disk() and "Charlie,22,Chicago" in disk(), disk())
    # filter stays after an edit
    pg.evaluate("document.querySelector('.panel.show .t-filter').click()"); pg.wait_for_selector(".tdetail .f-apply")
    order = pg.evaluate("[...document.querySelectorAll('.tdetail .facts > *')].map(x=>x.className.split(' ')[0])")
    check("Apply comes first, then Add and Clear, the close button last", order[:3] == ["f-apply", "f-add", "f-clear"] and order[-1] == "d-close", order)
    pg.locator(".tdetail .f-col").select_option("1"); pg.locator(".tdetail .f-v").fill("Bobby"); pg.locator(".tdetail .f-apply").click(); pg.wait_for_timeout(700)
    check("one row after filtering", "1 row of 3" in pg.evaluate("document.querySelector('#sb-right').textContent"), pg.evaluate("document.querySelector('#sb-right').textContent"))
    cell(0, 2).dblclick(); pg.wait_for_selector(".tcell-edit"); pg.keyboard.press("Control+a"); pg.keyboard.type("35"); pg.keyboard.press("Enter"); pg.wait_for_timeout(800)
    check("edit while filtered changes the right line", '2,"Bobby, Sr",35,Los Angeles' in disk(), disk())
    check("the filter is still on", "filtered" in pg.evaluate("document.querySelector('#sb-right').textContent"))
    # read-only setting blocks editing
    pg.evaluate("prefs.set('readonly', true)"); cell(0, 1).dblclick(); pg.wait_for_timeout(500)
    check("read-only mode shows a note instead of an edit box", pg.locator(".tcell-edit").count() == 0 and "read-only" in pg.evaluate("document.querySelector('.toast, #toasts')?.innerText || ''"))
    pg.evaluate("prefs.set('readonly', false)")
    # JSON path search
    pg.locator("#tabs .tab").nth(1).click(); pg.wait_for_timeout(800)
    if pg.locator(".panel.show .jt-q").count() == 0: pg.evaluate("document.querySelector('.panel.show .b-view').click()"); pg.wait_for_selector(".panel.show .jt-q")
    check("no big line bar above the JSON tree", pg.evaluate("(()=>{const w=document.querySelector('.panel.show .wrapp');return !w||w.hidden||w.offsetHeight===0})()"))
    q = pg.locator(".panel.show .jt-q"); q.fill("address.street"); pg.wait_for_timeout(500)
    check("path search jumps to the node", pg.locator(".panel.show .jt-hit").count() == 1 and "street" in pg.locator(".panel.show .jt-hit").inner_text(), pg.locator(".panel.show .jt-cnt").inner_text())
    q.fill("roles[1]"); pg.wait_for_timeout(500)
    check("array path works", "editor" in pg.locator(".panel.show .jt-hit").inner_text())
    q.fill("roles.0"); pg.wait_for_timeout(500)
    check("dotted index works", "admin" in pg.locator(".panel.show .jt-hit").inner_text())
    q.fill("editor"); pg.wait_for_timeout(500)
    check("plain words still search values", pg.locator(".panel.show .jt-hit").count() == 1)
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
