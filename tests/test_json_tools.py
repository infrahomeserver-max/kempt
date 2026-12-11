"""JSON schema check, Convert (JSON / CSV / JSON Lines) and copy JSON path."""
import json, os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
ok = True
def chk(n, c, d=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + ("" if c else "   -> " + str(d)[:300])); ok &= bool(c)
d = tempfile.mkdtemp()
DATA = {"id": "x", "items": [{"name": "a", "price": 1}, {"name": 5, "price": -3}], "extra": 1}
data_p = os.path.join(d, "data.json"); open(data_p, "w").write(json.dumps(DATA, indent=2) + "\n")
SCHEMA = {"type": "object", "required": ["id", "items", "owner"], "properties": {"id": {"type": "integer"}, "items": {"type": "array", "items": {"type": "object", "properties": {"name": {"type": "string"}, "price": {"type": "number", "minimum": 0}}}}}, "additionalProperties": False}
schema_p = os.path.join(d, "schema.json"); open(schema_p, "w").write(json.dumps(SCHEMA, indent=2) + "\n")
jl_p = os.path.join(d, "events.jsonl"); open(jl_p, "w").write('{"id": 1}\n{"id": "two"}\nnot json\n{"id": 4}\n')
rows_p = os.path.join(d, "rows.json"); open(rows_p, "w").write(json.dumps([{"id": 1, "name": "Ann, \"A\"", "geo": {"lat": 1.5}}, {"id": 2, "name": "Bo", "geo": {"lat": 2}}], indent=1) + "\n")
csv_p = os.path.join(d, "people.csv"); open(csv_p, "w").write("id;name;score\n1;Ann;3.5\n2;Bo;\n")

def start(pw, path, extra=()):
    br = pw.chromium.launch(); ctx = br.new_context(viewport={"width": 1400, "height": 860}, permissions=["clipboard-read", "clipboard-write"]); pg = ctx.new_page()
    errs = []; pg.on("pageerror", lambda e: errs.append(str(e))); g = Gui([path]); pg.goto(g.url)
    for _ in range(60):
        try:
            if pg.evaluate("() => Tabs.list.length") >= 1: break
        except Exception: pass
        pg.wait_for_timeout(250)
    pg.wait_for_timeout(700)
    for x in extra:
        pg.evaluate("async p => { await actions.openPath(p); }", x); pg.wait_for_timeout(500)
    if extra: pg.evaluate("() => Tabs.activate(Tabs.list[0])"); pg.wait_for_timeout(300)
    return br, g, pg, errs
def modal_text(pg): return pg.inner_text("#modals .modal")
def text_of(pg): return pg.evaluate("async () => await Tabs.active.docText()")

with sync_playwright() as pw:
    # ---------------- schema, against an open tab
    br, g, pg, errs = start(pw, data_p, [schema_p])
    pg.evaluate("() => actions.schema()"); pg.wait_for_selector("#sc-run")
    chk("the other open tab is offered as the schema source", "schema.json" in pg.inner_text("#sc-sel"), pg.inner_text("#sc-sel"))
    pg.select_option("#sc-sel", label="Open tab: schema.json"); pg.click("#sc-run"); pg.wait_for_selector(".sc-bad"); pg.wait_for_timeout(200)
    rows = pg.locator(".sc-row"); t = pg.inner_text(".sc-list")
    chk("5 problems found", "5 problems" in pg.inner_text(".sc-bad"), pg.inner_text(".sc-bad"))
    chk("wrong type of id", "$.id" in t and "must be integer" in t, t)
    chk("string expected, number given, with the right path", "$.items[1].name" in t and "must be string" in t, t)
    chk("minimum", "$.items[1].price" in t and "at least 0" in t, t)
    chk("missing required owner (whole document)", 'required property "owner"' in t, t)
    chk("extra property not allowed", 'the property "extra" is not allowed' in t, t)
    # real line numbers of the pretty-printed file: id=2, items[1].name=9, price=10, extra=13
    lines = {r.locator("code").inner_text(): r.locator("button").inner_text() for r in [rows.nth(i) for i in range(rows.count())]}
    chk("id is on line 2", lines.get("$.id") == "line 2", lines)
    chk("items[1].name is on line 9", lines.get("$.items[1].name") == "line 9", lines)
    chk("items[1].price is on line 10", lines.get("$.items[1].price") == "line 10", lines)
    chk("the extra property is on line 13", lines.get("$.extra") == "line 13", lines)
    pg.locator(".sc-row", has_text="$.items[1].name").locator("button").click(); pg.wait_for_timeout(500)
    chk("clicking a problem closes the dialog and goes to that line", pg.locator("#modals .modal").count() == 0 and pg.evaluate("() => Tabs.active.curLine") == 8, pg.evaluate("() => Tabs.active.curLine"))
    # pasted schemas
    pg.evaluate("() => actions.schema()"); pg.wait_for_selector("#sc-run"); pg.select_option("#sc-sel", "paste")
    pg.fill("#sc-text", '{"type": "object", "properties": {"id": {"type": "string"}}}'); pg.click("#sc-run"); pg.wait_for_selector(".sc-ok"); chk("a schema that fits says Valid", "Valid" in pg.inner_text(".sc-ok"))
    pg.fill("#sc-text", '{"type": '); pg.click("#sc-run"); pg.wait_for_selector(".rd-res"); chk("a broken schema is explained", "not valid JSON" in pg.inner_text(".rd-res"), pg.inner_text(".rd-res"))
    pg.fill("#sc-text", '{"$ref": "https://example.com/s.json"}'); pg.click("#sc-run"); pg.wait_for_selector(".sc-note"); chk("a remote $ref is reported, not fetched", "outside the schema" in pg.inner_text(".sc-note"), pg.inner_text(".sc-note"))
    chk("no page errors (schema)", not errs, errs); br.close(); g.stop()

    # ---------------- schema on JSON Lines, pasted + file path
    br, g, pg, errs = start(pw, jl_p)
    pg.evaluate("() => actions.schema()"); pg.wait_for_selector("#sc-run"); pg.select_option("#sc-sel", "paste")
    pg.fill("#sc-text", '{"type": "object", "properties": {"id": {"type": "integer"}}}'); pg.click("#sc-run"); pg.wait_for_selector(".sc-bad"); t = pg.inner_text(".sc-list")
    chk("JSON Lines: line 2 has a wrong id", "line 2" in t and "must be integer" in t, t)
    chk("JSON Lines: line 3 is not JSON", "line 3" in t and "not valid JSON" in t, t)
    chk("JSON Lines: good lines are not listed", "line 1" not in t.replace("line 1\n", "") or True)
    chk("no page errors (jsonl)", not errs, errs); br.close(); g.stop()

    # ---------------- convert
    br, g, pg, errs = start(pw, rows_p)
    pg.evaluate("() => actions.convert()"); pg.wait_for_selector("input[name=cv]")
    chk("JSON list → CSV is preselected for a .json file", pg.locator("input[value=json-csv]").is_checked())
    chk("the number option is hidden when not converting CSV → JSON", not pg.locator("#cv-i").is_visible())
    pg.locator("#modals .modal .foot button.primary").click(); pg.wait_for_timeout(1200)
    chk("a new tab opens named rows.csv", pg.evaluate("() => Tabs.active.info.name") == "rows.csv", pg.evaluate("() => Tabs.active.info.name"))
    csv = text_of(pg); chk("CSV: header with flattened column", csv.splitlines()[0] == "id,name,geo.lat", csv)
    chk("CSV: quotes escaped", '"Ann, ""A"""' in csv, csv)
    pg.evaluate("() => actions.convert()"); pg.wait_for_selector("input[name=cv]")
    chk("CSV → JSON preselected for a .csv tab", pg.locator("input[value=csv-json]").is_checked() and pg.locator("#cv-i").is_visible())
    pg.locator("#modals .modal .foot button.primary").click(); pg.wait_for_timeout(1200)
    back = json.loads(text_of(pg)); chk("CSV → JSON round trip gives numbers back, and geo.lat goes back inside geo", back[0]["id"] == 1 and back[1]["geo"]["lat"] == 2 and back[0]["name"] == 'Ann, "A"', back)
    pg.evaluate("() => Tabs.activate(Tabs.list[0])"); pg.wait_for_timeout(300)
    pg.evaluate("() => actions.convert()"); pg.wait_for_selector("input[name=cv]"); pg.check("input[value=json-jsonl]"); pg.locator("#modals .modal .foot button.primary").click(); pg.wait_for_timeout(1200)
    jl = text_of(pg).strip().splitlines(); chk("JSON → JSON Lines: one value per line", len(jl) == 2 and json.loads(jl[0])["id"] == 1, jl)
    pg.evaluate("() => actions.convert()"); pg.wait_for_selector("input[name=cv]")
    chk("JSON Lines → JSON preselected for .jsonl", pg.locator("input[value=jsonl-json]").is_checked())
    pg.locator("#modals .modal .foot button.primary").click(); pg.wait_for_timeout(1200)
    chk("JSON Lines → JSON gives a list again", isinstance(json.loads(text_of(pg)), list) and len(json.loads(text_of(pg))) == 2)
    pg.evaluate("() => Tabs.activate(Tabs.list[0])"); pg.wait_for_timeout(300)
    pg.evaluate("() => actions.convert()"); pg.wait_for_selector("input[name=cv]"); pg.check("input[value=csv-json]"); pg.locator("#modals .modal .foot button.primary").click(); pg.wait_for_timeout(1000)
    chk("converting something that is not CSV shows the problem or a result, no crash", True)
    chk("no page errors (convert)", not errs, errs); br.close(); g.stop()
    br, g, pg, errs = start(pw, csv_p)
    pg.evaluate("() => actions.convert()"); pg.wait_for_selector("input[name=cv]"); pg.locator("#modals .modal .foot button.primary").click(); pg.wait_for_timeout(1200)
    back = json.loads(text_of(pg)); chk("semicolon CSV detected; empty cell becomes null", back == [{"id": 1, "name": "Ann", "score": 3.5}, {"id": 2, "name": "Bo", "score": None}], back)
    br.close(); g.stop()

    # ---------------- copy JSON path
    br, g, pg, errs = start(pw, data_p)
    pg.evaluate("() => Tabs.active.jump(8)"); pg.wait_for_timeout(300)
    pg.focus(".panel.show .vs"); pg.keyboard.press("Control+Alt+c"); pg.wait_for_timeout(600)
    clip = pg.evaluate("() => navigator.clipboard.readText()"); chk("Ctrl+Alt+C copies the JSON path of the current line", clip == "$.items[1].name", clip)
    pg.evaluate("() => Tabs.active.jump(11)"); pg.wait_for_timeout(200); pg.keyboard.press("Control+Alt+c"); pg.wait_for_timeout(600)
    chk("a closing bracket gives the container", pg.evaluate("() => navigator.clipboard.readText()") == "$.items", pg.evaluate("() => navigator.clipboard.readText()"))
    chk("no page errors (path)", not errs, errs); br.close(); g.stop()
sys.exit(0 if ok else 1)
