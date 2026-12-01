"""Right-click on a tab: Reopen closed tab / Recently closed, Close all; the calendar has one New button (no separate Meeting button)."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
ok = True
def chk(n, c, d=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + ("  " + str(d)[:200] if not c else "")); ok &= bool(c)
d = tempfile.mkdtemp(); cfg = os.path.join(d, "cfg"); os.makedirs(cfg); os.environ["KEMPT_CONFIG_DIR"] = cfg
open(os.path.join(cfg, "state.json"), "w").write('{"readonly": false}')
fs = []
for n in ("a.txt", "b.txt", "c.txt"):
    p = os.path.join(d, n); open(p, "w").write(n + "\n"); fs.append(p)
with sync_playwright() as pw:
    g = Gui(fs[:1]); br = pw.chromium.launch(); pg = br.new_page(viewport={"width": 1200, "height": 800})
    errs = []; pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_selector("#tabs .tab", timeout=15000); pg.wait_for_timeout(600)
    for p in fs[1:]:
        pg.evaluate(f"actions.openPath({p!r})"); pg.wait_for_timeout(500)
    names = lambda: pg.evaluate("[...document.querySelectorAll('#tabs .tab .tt')].map(e => e.textContent)")
    chk("three files open %s" % names(), len(names()) == 3)
    pg.evaluate("Tabs.close(Tabs.list[1])"); pg.wait_for_timeout(300); pg.evaluate("Tabs.close(Tabs.list[1])"); pg.wait_for_timeout(300)
    chk("two were closed %s" % names(), names() == ["a.txt"], names())
    pg.locator("#tabs .tab").first.click(button="right"); pg.wait_for_timeout(200)
    items = pg.evaluate("[...document.querySelectorAll('.ctxm button')].map(b => b.textContent)")
    chk("the menu offers the last closed file first %s" % items, any(i.startswith("Reopen closed tab: c.txt") for i in items) and "b.txt" in items, items)
    pg.locator(".ctxm button", has_text="Reopen closed tab").click(); pg.wait_for_timeout(700)
    chk("it comes back %s" % names(), "c.txt" in names(), names())
    pg.locator("#tabs .tab").first.click(button="right"); pg.wait_for_timeout(200)
    items = pg.evaluate("[...document.querySelectorAll('.ctxm button')].map(b => b.textContent)")
    chk("the reopened one is no longer listed; the other still is %s" % items, not any(i.startswith("Reopen closed tab: c.txt") for i in items) and any(i.startswith("Reopen closed tab: b.txt") for i in items), items)
    pg.keyboard.press("Escape")
    pg.reload(); pg.wait_for_selector("#tabs .tab", timeout=15000); pg.wait_for_timeout(1500)
    pg.evaluate("Tabs.list.forEach(t => t.kind === 'doc' && Tabs.close(t, true))") ; pg.wait_for_timeout(500)
    chk("the list survives a reload (stored with the settings)", pg.evaluate("Closed.list().length") >= 1)
    pg.evaluate("document.getElementById('btn-cal').click()"); pg.wait_for_selector(".kc-month"); pg.wait_for_timeout(300)
    chk("the calendar has one New button, no Meeting button", pg.locator(".kc-btn.add").count() == 1 and pg.locator(".kc-btn.meet").count() == 0)
    pg.click(".kc-btn.add"); pg.wait_for_selector(".kc-dlg")
    chk("the type list is in the dialog", pg.locator("#kc-k option").count() == 2)
    chk("drop-downs follow the theme", pg.evaluate("getComputedStyle(document.querySelector('#kc-k')).colorScheme") in ("dark", "light"))
    r = pg.evaluate("[...document.querySelectorAll('#topbar .topright > button, #topbar .topright .tools > button')].map(b => { const r = b.getBoundingClientRect(); return [Math.round(r.width), Math.round(r.height), Math.round(r.top + r.height / 2), getComputedStyle(b).borderTopWidth, getComputedStyle(b, '::after').content] })")
    chk("header buttons are the same size, on one line, flat %s" % r, len(r) == 4 and len({(a[0], a[1]) for a in r}) == 1 and max(a[2] for a in r) - min(a[2] for a in r) <= 1 and all(a[3] == "0px" and a[4] in ("none", "normal") for a in r), r)
    chk("no page errors", not errs, errs)
    br.close(); g.stop()
sys.exit(0 if ok else 1)
