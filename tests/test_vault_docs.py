"""Vault: documents and workbooks open read-only inside Kempt, nothing readable is left on the disk, and bad files are refused with a message."""
import os, sys, tempfile, zipfile, glob
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
cfg = tempfile.mkdtemp(); os.environ["KEMPT_CONFIG_DIR"] = cfg
tmp = tempfile.mkdtemp(); os.environ["TMPDIR"] = tmp
d = tempfile.mkdtemp(dir="/tmp" if os.path.isdir("/tmp") else None); P = lambda n: os.path.join(d, n)
MARK = "SEALEDMARK77"
W = '<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Salary letter</w:t></w:r></w:p><w:p><w:r><w:t>%s</w:t></w:r></w:p></w:body></w:document>'
def docx(n, xml):
    with zipfile.ZipFile(P(n), "w", zipfile.ZIP_DEFLATED) as z: z.writestr("word/document.xml", xml)
docx("letter.docx", W % MARK)
docx("huge.docx", W % (" " * (300 << 20)))
NS = 'xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"'
with zipfile.ZipFile(P("Budget 2026.XLSX"), "w") as z:
    z.writestr("xl/workbook.xml", f'<workbook {NS} xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Income" sheetId="1" r:id="r1"/><sheet name="Costs" sheetId="2" r:id="r2"/></sheets></workbook>')
    z.writestr("xl/_rels/workbook.xml.rels", '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="x" Target="worksheets/sheet1.xml"/><Relationship Id="r2" Type="x" Target="worksheets/sheet2.xml"/></Relationships>')
    for i, t in ((1, "pay"), (2, "rent")): z.writestr(f"xl/worksheets/sheet{i}.xml", f'<worksheet {NS}><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>item</t></is></c><c r="B1" t="inlineStr"><is><t>sum</t></is></c></row><row r="2"><c r="A2" t="inlineStr"><is><t>{t}{MARK}</t></is></c><c r="B2"><v>{i}200</v></c></row></sheetData></worksheet>')
open(P("fake.docx"), "wb").write(b"\x00\x01 not a document"); open(P("old.doc"), "wb").write(b"\xd0\xcf\x11\xe0\0\0\0"); open(P("server.key"), "w").write("-----BEGIN " + "PRIVATE KEY-----\nabc\n")
FILES = ["letter.docx", "Budget 2026.XLSX", "huge.docx", "fake.docx", "old.doc", "server.key"]
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); errs = []; sent = []
    pg = br.new_page(viewport={"width": 1300, "height": 800}); pg.set_default_timeout(15000)
    pg.on("pageerror", lambda e: errs.append(str(e))); pg.on("request", lambda r: sent.append(r.url.split("/api/")[-1]) if "/api/" in r.url else None)
    pg.goto(g.url); pg.wait_for_timeout(1000)
    call = lambda n, b: pg.evaluate("([n, b]) => api(n, b).then(r => ({ ok: r }), e => ({ err: e.message }))", [n, b])
    call("vault/create", {"password": "correct horse 42"}); call("vault/confirm", {"password": "correct horse 42"}); pg.wait_for_timeout(800)
    for n in FILES:
        r = call("vault/addfile", {"path": P(n)}); assert "ok" in r, r
    tabs = lambda: pg.evaluate("Tabs.list.map(t => t.info ? t.info.name : t.kind)")
    def opn(n, wait=1500):
        pg.evaluate("document.querySelectorAll('.toast').forEach(t => t.remove())")
        pg.evaluate("actions.vault()"); pg.wait_for_selector(".vt-row"); pg.locator(".vt-row", has_text=n).click(); pg.click(".vt-card .x-open"); pg.wait_for_timeout(wait)
    toast = lambda: pg.evaluate("[...document.querySelectorAll('.toast')].map(t => t.textContent).join(' | ')")
    opn("letter.docx"); check("a document opens as its text", pg.evaluate("Tabs.active.info && Tabs.active.info.name") == "letter.docx (text)" and MARK in pg.inner_text(".panel.show"), tabs())
    check("and says so in one short line", "Text only" in toast(), toast())
    opn("Budget"); check("a workbook opens with one tab for each sheet, the first in front", {"Income (Budget 2026.XLSX)", "Costs (Budget 2026.XLSX)"} <= set(tabs()) and pg.evaluate("Tabs.active.info.name").startswith("Income"), tabs())
    check("the sheet shows as a table with its values", pg.evaluate("Tabs.active.mode") == "table" and "pay" + MARK in pg.inner_text(".panel.show") and "1200" in pg.inner_text(".panel.show"), pg.evaluate("Tabs.active.mode"))
    check("the unsealed file did not go through the page", not any("vault/readfile" in u for u in sent) and any("vault/opendoc" in u for u in sent))
    def leak():
        out = []
        for root in (cfg, tmp):
            for p in glob.glob(root + "/**/*", recursive=True) + glob.glob(root + "/**/.*", recursive=True):
                try:
                    b = open(p, "rb").read()
                    if MARK.encode() in b or b[:4] == b"PK\x03\x04": out.append(p)
                except OSError: pass
        return out
    pg.wait_for_timeout(1200); check("no readable copy is left in Kempt's folder or the temporary folder", leak() == [], leak())
    check("reopening Kempt cannot bring the tabs back without the vault", not any(MARK in str(x) or ".docx" in str(x) for x in (pg.evaluate("prefs.get('session', [])") or [])))
    docs0 = pg.evaluate("Tabs.list.filter(t => t.kind === 'doc').length")
    for n, want in (("huge.docx", "too large"), ("fake.docx", "damaged"), ("old.doc", "older or closed format")):
        opn(n, 2500); check(f"{n} is refused with a clear message, no tab", want in toast() and pg.evaluate("Tabs.list.filter(t => t.kind === 'doc').length") == docs0, toast())
    n0 = len(tabs()); opn("server.key"); check("a private key (.key) still opens as text", "server.key" in tabs() and len(tabs()) == n0 + 1, tabs())
    ids = {x["name"]: x["id"] for x in call("vault/list", {})["ok"]}
    check("the test found the item ids", "letter.docx" in ids, ids)
    check("an unknown id is refused", "err" in call("vault/opendoc", {"id": "../../etc/passwd"}) and "err" in call("vault/opendoc", {}))
    call("vault/lock", {}); r = call("vault/opendoc", {"id": ids.get("letter.docx", "x")}); check("a locked vault opens nothing", "err" in r, r)
    check("no page errors", not errs, errs)
    br.close()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
