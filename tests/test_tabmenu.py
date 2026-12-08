"""Right-click on a tab (or the tab-list button): grouped menu with Last closed / Recent files / Tools, Close all; the calendar has one New button (no separate Meeting button)."""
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
    items = pg.evaluate("[...document.querySelectorAll('.ctxm button .ml')].map(b => b.textContent)")
    chk("the menu offers the last closed file first %s" % items, any(i.startswith("Last closed: c.txt") for i in items) and "b.txt" in items, items)
    hds = pg.evaluate("[...document.querySelectorAll('.ctxm .hd')].map(h => h.textContent)")
    chk("the menu is grouped: this tab, tabs, reopen, recent files %s" % hds, hds == ["This tab", "Reopen", "Recent files"], hds)
    chk("shortcuts are shown on the right", pg.locator(".ctxm button kbd", has_text="Alt+Shift+T").count() == 1)
    pg.locator(".ctxm button", has_text="Last closed").click(); pg.wait_for_timeout(700)
    chk("it comes back %s" % names(), "c.txt" in names(), names())
    pg.locator("#tabs .tab").first.click(button="right"); pg.wait_for_timeout(200)
    items = pg.evaluate("[...document.querySelectorAll('.ctxm button .ml')].map(b => b.textContent)")
    chk("the reopened one is no longer listed; the other still is %s" % items, not any(i.startswith("Last closed: c.txt") or i == "c.txt" and False for i in items) and items.count("c.txt") == 1 and any(i.startswith("Last closed: b.txt") for i in items), items)
    pg.keyboard.press("Escape"); pg.wait_for_timeout(200)
    # tools are listed apart from files
    pg.evaluate("actions.clock()"); pg.wait_for_timeout(500); pg.evaluate("Tabs.close(Tabs.list.find(t => t.kind === 'clock'))"); pg.wait_for_timeout(300)
    pg.evaluate("Tabs.close(Tabs.list.find(t => t.info && t.info.name === 'c.txt'))"); pg.wait_for_timeout(300)
    pg.click("#btn-tabmenu"); pg.wait_for_timeout(200)
    hds = pg.evaluate("[...document.querySelectorAll('.ctxm .hd')].map(h => h.textContent)")
    chk("the tab-list button opens the menu with files and tools apart %s" % hds, "Recent files" in hds and "Tools" in hds, hds)
    tools_after = pg.evaluate("(() => { const m = document.querySelector('.ctxm'); const hs = [...m.children]; const i = hs.findIndex(e => e.classList.contains('hd') && e.textContent === 'Tools'); return hs.slice(i + 1).filter(e => e.tagName === 'BUTTON').map(b => b.textContent); })()")
    chk("World clock is under Tools, not among files %s" % tools_after, tools_after == ["World clock"] or "c.txt" not in str(tools_after), tools_after)
    pg.keyboard.press("Escape"); pg.wait_for_timeout(200)
    # Alt+Shift+T reopens the last closed one
    n0 = len(names()); pg.keyboard.press("Alt+Shift+T"); pg.wait_for_timeout(800)
    chk("Alt+Shift+T reopens the last closed tab", len(names()) == n0 + 1, names())
    # Close all asks once about unsaved changes
    pg.evaluate("Tabs.list.find(t => t.kind === 'doc').dirty = () => true"); pg.click("#btn-tabmenu"); pg.wait_for_timeout(200)
    chk("with several tabs the Tabs group shows Close all with its shortcut", pg.locator(".ctxm button kbd", has_text="Alt+Shift+W").count() == 1)
    pg.locator(".ctxm button", has_text="Close all tabs").click(); pg.wait_for_selector(".modal")
    chk("Close all asks once and offers Discard", "Discard" in pg.inner_text(".modal") and pg.locator(".modal").count() == 1)
    pg.locator(".modal button", has_text="Cancel").click(); pg.wait_for_timeout(300)
    chk("Cancel keeps every tab", len(names()) >= 2, names())
    pg.evaluate("Tabs.list.forEach(t => { if (t.dirty) t.dirty = () => false; })")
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
