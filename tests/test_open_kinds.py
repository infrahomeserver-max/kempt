import os, sys, tempfile, zipfile
sys.path.insert(0, "/home/claude/kempt/tests")
from ui_common import *
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp(); os.environ["UI_EDITABLE"] = "1"
d = tempfile.mkdtemp(); c = os.path.join(d, "t.csv"); open(c, "w").write("id,name\n1,Asha\n2,Rohan\n")
dx = os.path.join(d, "s.docx")
with zipfile.ZipFile(dx, "w") as z:
    z.writestr("[Content_Types].xml", '<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>')
    z.writestr("word/document.xml", '<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Hello docx world</w:t></w:r></w:p></w:body></w:document>')
pdf = os.path.join(d, "a.pdf"); open(pdf, "wb").write(b"%PDF-1.1\n1 0 obj<</Type/Catalog>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF\n")
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([dx, pdf, c]); pg = br.new_context(viewport={"width": 1300, "height": 800}).new_page(); pg.set_default_timeout(8000)
    pg.goto(g.url); pg.wait_for_timeout(2500)
    res = []
    def check(name, ok):
        res.append(ok); print(("  ok    " if ok else "  FAIL  ") + name)
    kinds = pg.evaluate("Tabs.list.map(t => t.kind + ':' + (t.info ? t.info.name : ''))")
    check("a PDF given at start opens in the viewer, not as raw text", any(k.startswith(("media:", "pdf:")) for k in kinds))
    check("a Word file given at start opens as its text", pg.evaluate("Tabs.list.some(t => t.info && t.info.name.startsWith('s.docx'))"))
    pg.evaluate("Tabs.activate(Tabs.list.find(t => t.info && t.info.name.startsWith('s.docx')))"); pg.wait_for_timeout(400)
    txt = pg.evaluate("(async () => (await api('doc/text', {id: Tabs.active.info.id})).text)()")
    check("the Word text is readable (no zip bytes)", "Hello docx world" in txt and "PK" not in txt[:4])
    pg.evaluate("Tabs.activate(Tabs.list.find(t => t.info && t.info.name === 't.csv'))"); pg.wait_for_timeout(400)
    pg.evaluate("Tabs.active.setMode('table')"); pg.wait_for_timeout(800)
    pg.keyboard.press("Control+f"); pg.wait_for_timeout(1200)
    check("Find on a table keeps the table view", pg.evaluate("Tabs.active.mode") == "table")
    w = pg.evaluate("[...document.querySelectorAll('#tabs .tab')].map(t => t.offsetWidth)")
    check("with room to spare, tabs keep a comfortable width", len(w) >= 3 and min(w) >= 150)
    png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=="
    n0 = pg.evaluate("Tabs.list.length")
    sid = pg.evaluate("async (b) => (await api('shot/put', { png: b })).id", png)
    pg.evaluate("(i) => { openView('shot:' + i); openView('shot:' + i); }", sid); pg.wait_for_timeout(1500)
    check("a screenshot asked for twice (address and hand-over) opens one tab", pg.evaluate("Tabs.list.length") == n0 + 1)
    br.close(); g.stop()
print(f"{sum(res)} passed, {len(res) - sum(res)} failed"); sys.exit(0 if all(res) else 1)
