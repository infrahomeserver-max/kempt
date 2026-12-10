"""JSON tree view editing: double-click a value, a key, or an object/array summary to edit it in place. Only those characters change
in the text (4-space indent, big integers and 1.50 elsewhere stay as they were); numbers stay numbers; a duplicate key is refused;
Esc cancels; open nodes stay open; Ctrl+Z undoes; Ctrl+S saves; JSON Lines too; read-only mode refuses."""
import os, sys, tempfile, json
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
ok = True
def check(n, c, extra=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + (f"  {str(extra)[:400]}" if extra and not c else "")); ok &= bool(c)
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()
d = tempfile.mkdtemp(); f = os.path.join(d, "user.json"); jl = os.path.join(d, "events.jsonl")
ORIG = '''{
    "id": 12345678901234567890,
    "name": "John Doe",
    "email": "john@example.com",
    "age": 30,
    "price": 1.50,
    "roles": ["admin", "editor"],
    "address": {
        "city": "Pune",
        "zip": "411001"
    }
}
'''
open(f, "w").write(ORIG)
open(jl, "w").write('{"n":1,"ev":"start"}\n\n{"n":2,"ev":"stop"}\n')
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([f]); errs = []
    pg = br.new_page(viewport={"width": 1200, "height": 800}); pg.set_default_timeout(15000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_selector(".panel.show .b-view")
    if not pg.locator(".panel.show .jt-body").is_visible(): pg.click(".panel.show .b-view")
    pg.wait_for_selector(".panel.show .jt-body .jt-row")
    text = lambda: pg.evaluate("(async () => (await api('doc/text', { id: Tabs.active.info.id })).text)()")
    row = lambda p: pg.locator(f".panel.show .jt-row[data-path='{p}']")
    def edit(path, part, value, key="Enter"):
        row(path).locator(part).first.dblclick(); pg.wait_for_selector(".panel.show .jt-edit")
        box = pg.locator(".panel.show .jt-edit"); box.fill(value)
        if key == "Enter":
            with pg.expect_response(lambda r: "doc/set" in r.url): box.press("Enter")
            pg.wait_for_timeout(400)
        else: box.press(key); pg.wait_for_timeout(200)
    # open address first: it must stay open after edits
    row("$.address").locator(".jt-t").click(); pg.wait_for_timeout(150)
    edit("$.roles", ".jt-sum", '["admin", "editor"]', "Escape")   # nothing (opens block editor; Esc)
    check("Esc cancels without changing anything", text() == ORIG and pg.locator(".panel.show .jt-edit").count() == 0)
    edit("$.name", ".jt-s", "Jane Roe")
    check("a text value changes in place, nothing else in the file", text() == ORIG.replace('"John Doe"', '"Jane Roe"'), text())
    check("the changed row shows the new value", "Jane Roe" in row("$.name").inner_text())
    check("open parts stay open after an edit", row("$.address.city").is_visible())
    edit("$.age", ".jt-n", "31")
    check("a number stays a number", '"age": 31,' in text())
    edit("$.age", ".jt-n", "thirty")
    check("a number changed to words becomes text", '"age": "thirty",' in text())
    edit("$.email", ".jt-k", "mail")
    check("a key can be renamed, its value kept", '"mail": "john@example.com"' in text() and '"email"' not in text())
    row("$.mail").locator(".jt-k").dblclick(); pg.wait_for_selector(".panel.show .jt-edit")
    pg.locator(".panel.show .jt-edit").fill("name"); pg.locator(".panel.show .jt-edit").press("Enter"); pg.wait_for_timeout(400)
    check("renaming to a key that exists is refused", '"mail"' in text() and "already a key" in pg.inner_text("#toasts"))
    pg.locator(".panel.show .jt-edit").press("Escape"); pg.wait_for_timeout(200)
    row("$.roles").locator(".jt-sum").dblclick(); pg.wait_for_selector(".panel.show textarea.jt-edit")
    pg.locator(".panel.show .jt-edit").fill('["owner",\n "viewer", 3]')
    with pg.expect_response(lambda r: "doc/set" in r.url): pg.locator(".panel.show .jt-edit").press("Control+Enter")
    pg.wait_for_timeout(400)
    t = text()
    check("a whole array can be edited as JSON", json.loads(t)["roles"] == ["owner", "viewer", 3], t)
    row("$.roles").locator(".jt-sum").dblclick(); pg.wait_for_selector(".panel.show textarea.jt-edit")
    pg.locator(".panel.show .jt-edit").fill('["broken"'); pg.locator(".panel.show .jt-edit").press("Control+Enter"); pg.wait_for_timeout(300)
    check("invalid JSON in a block is refused", text() == t and "Not valid JSON" in pg.inner_text("#toasts"))
    pg.locator(".panel.show .jt-edit").press("Escape")
    check("big integers and 1.50 elsewhere are untouched", "12345678901234567890," in text() and '"price": 1.50,' in text())
    check("4-space indenting kept", '\n    "address": {\n        "city": "Pune",' in text())
    before = text()
    pg.locator(".panel.show .jt-body").click(position={"x": 600, "y": 400}); pg.keyboard.press("Control+z"); pg.wait_for_timeout(800)
    check("Ctrl+Z undoes the last edit", json.loads(text())["roles"] == ["admin", "editor"] and text() != before, text())
    check("and the open parts are still open", row("$.address.city").is_visible())
    pg.keyboard.press("Control+s"); pg.wait_for_timeout(800)
    check("Ctrl+S saves it to the file", open(f).read() == text())
    # JSON Lines
    pg.evaluate(f"actions.openPath({json.dumps(jl)})"); pg.wait_for_function("Tabs.active && Tabs.active.info && Tabs.active.info.name === 'events.jsonl'")
    pg.wait_for_timeout(500)
    if not pg.locator(".panel.show .jt-body").is_visible(): pg.click(".panel.show .b-view")
    pg.wait_for_selector(".panel.show .jt-row[data-path='$[1]']"); row("$[1]").locator(".jt-t").click(); pg.wait_for_timeout(150)
    edit("$[1].ev", ".jt-s", "end")
    check("JSON Lines: the right line changes (blank lines kept)", text() == '{"n":1,"ev":"start"}\n\n{"n":2,"ev":"end"}\n', text())
    pg.evaluate("prefs.set('readonly', true)")
    row("$[1].ev").locator(".jt-s").dblclick(); pg.wait_for_timeout(300)
    check("read-only mode: no editing, says why", pg.locator(".panel.show .jt-edit").count() == 0 and "Editing is off" in pg.inner_text("#toasts"))
    pg.evaluate("prefs.set('readonly', false)")
    check("no page errors", not errs, errs)
    br.close()
g.p.kill()
print("\n%s" % ("all passed" if ok else "FAILED")); sys.exit(0 if ok else 1)
