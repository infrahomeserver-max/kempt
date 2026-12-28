"""Vault: a file opens inside Kempt (text) and can be saved elsewhere, the X closes the card, and the vault locks when every window is closed."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
cfg = tempfile.mkdtemp(); os.environ["KEMPT_CONFIG_DIR"] = cfg
d = tempfile.mkdtemp(); f = os.path.join(d, "secret-notes.txt"); open(f, "w").write("line one\nline two\n")
from reportlab.pdfgen import canvas
pf = os.path.join(d, "contract.pdf"); c = canvas.Canvas(pf); c.drawString(72, 700, "Vault PDF text"); c.showPage(); c.save()
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); errs = []
    pg = br.new_page(viewport={"width": 1300, "height": 800}, color_scheme="dark"); pg.set_default_timeout(15000)
    pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(1200)
    pg.evaluate("(async () => { await api('vault/create', { password: 'correct horse 42' }); await api('vault/confirm', { password: 'correct horse 42' }); })()"); pg.wait_for_timeout(1500)
    pg.evaluate(f"api('vault/addfile', {{ path: {f!r} }})"); pg.wait_for_timeout(800)
    pg.evaluate("actions.vault()"); pg.wait_for_selector(".vt-row"); pg.click(".vt-row"); pg.wait_for_selector(".vt-card .x-open")
    check("the file card has Open and Save to", pg.locator(".vt-card .x-open").inner_text() == "Open" and pg.locator(".vt-card .x-save").inner_text() == "Save to…")
    check("the card has an X", pg.locator(".vt-card .vt-x").count() == 1)
    pg.click(".vt-card .x-open"); pg.wait_for_timeout(1500)
    txt = pg.evaluate("Tabs.list.filter(t => t.kind === 'doc').map(t => t.info.name)")
    check("Open shows the file in a Kempt tab", "secret-notes.txt" in txt, txt)
    pg.evaluate("actions.vault()"); pg.wait_for_selector(".vt-row"); pg.click(".vt-row"); pg.wait_for_selector(".vt-card .vt-x"); pg.click(".vt-card .vt-x"); pg.wait_for_timeout(300)
    check("the X closes the card", pg.locator(".vt-card").count() == 0 and pg.locator(".vt-det .vt-empty").count() == 1)
    pg.evaluate("actions.vault()"); pg.wait_for_selector(".vt-row"); pg.click(".vt-row"); pg.wait_for_selector(".vt-card .vt-x"); pg.click(".vt-card .vt-x")
    pg.evaluate(f"api('vault/addfile', {{ path: {pf!r} }})"); pg.wait_for_timeout(800)
    pg.evaluate("actions.vault()"); pg.wait_for_selector(".vt-row"); pg.locator(".vt-row", has_text="contract.pdf").click(); pg.wait_for_selector(".vt-card .x-open"); pg.click(".vt-card .x-open"); pg.wait_for_timeout(3500)
    kinds = pg.evaluate("Tabs.list.map(t => t.kind + ':' + (t.name || ''))")
    check("a PDF from the vault opens in a PDF tab", "pdf:contract.pdf" in kinds, kinds)
    check("the PDF tab shows its page", pg.evaluate("document.querySelectorAll('.pd-pg canvas').length") >= 1)
    pg.evaluate("actions.vault()"); pg.wait_for_selector(".vt-row"); pg.locator(".vt-row", has_text="secret-notes").click(); pg.wait_for_timeout(300)
    st = pg.evaluate("api('vault/status', {})"); check("the vault is unlocked while a window is open", st["locked"] is False, st)
    pg.close(); import time; time.sleep(30)
    pg2 = br.new_page(viewport={"width": 1300, "height": 800}); pg2.goto(g.url); pg2.wait_for_timeout(1500)
    st = pg2.evaluate("api('vault/status', {})"); check("closing every window locks the vault", st["locked"] is True, st)
    check("no page errors", not errs, errs)
    br.close()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
