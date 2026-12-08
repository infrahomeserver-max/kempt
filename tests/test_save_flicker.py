"""update22: saving never rebuilds the tab bar or blanks the lines (no flicker), and saving a pasted side of a compare opens the
normal Save dialog with a folder browser instead of a bare path box."""
import os, sys, tempfile, json
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
ok = True
def chk(n, c, d=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + ("" if c else "   -> " + str(d)[:240])); ok &= bool(c)
d = tempfile.mkdtemp(); a = os.path.join(d, "a.json"); b = os.path.join(d, "b.txt")
open(a, "w").write(json.dumps({"k%d" % i: i for i in range(400)}, indent=2)); open(b, "w").write("one\ntwo\n")
PROBE = """() => { window._loading = 0; window._bar = 0; const o = new MutationObserver(ms => { for (const m of ms) {
    if (m.target.id === 'tabs' && m.type === 'childList') window._bar++;
    if (m.target.classList && m.target.classList.contains('vs-row') && m.target.classList.contains('loading')) window._loading++; } });
  o.observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ['class'] }); }"""
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([a, b], ["--tabs"]); errs = []
    pg = br.new_page(viewport={"width": 1300, "height": 800}); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_function("() => Tabs.list.length >= 2"); pg.wait_for_timeout(800)
    pg.evaluate("Tabs.activate(Tabs.list[0])"); pg.wait_for_timeout(300)
    els = pg.evaluate("() => { window._t0 = [...document.querySelectorAll('#tabs .tab')]; return window._t0.length; }")
    pg.evaluate("Tabs.active.setMode('edit')"); pg.wait_for_timeout(700)
    pg.keyboard.press("Control+End"); pg.keyboard.type("\n"); pg.keyboard.press("Backspace"); pg.wait_for_timeout(300)
    pg.evaluate(PROBE); pg.keyboard.press("Control+s"); pg.wait_for_timeout(1200)
    chk("saving keeps the same tab elements (the bar is not rebuilt)", pg.evaluate("() => [...document.querySelectorAll('#tabs .tab')].every((e, i) => e === window._t0[i])") and pg.evaluate("window._bar") == 0, pg.evaluate("window._bar"))
    chk("saving does not blank the lines", pg.evaluate("window._loading") == 0, pg.evaluate("window._loading"))
    pg.evaluate("Tabs.active.setMode('view')"); pg.wait_for_timeout(500); pg.evaluate(PROBE)
    pg.evaluate(f"(async () => {{ const t = Tabs.active; const r = await api('doc/save', {{ id: t.info.id, path: {os.path.join(d, 'c.json')!r} }}); t.info = r.info; t.nameChanged(); t.refreshInfo(); Tabs.renderBar(); }})()"); pg.wait_for_timeout(900)
    chk("Save as keeps the lines on screen", pg.evaluate("window._loading") == 0, pg.evaluate("window._loading"))
    chk("Save as renames only that tab, in place", pg.evaluate("document.querySelector('#tabs .tab.active .tt').textContent") == "c.json" and pg.evaluate("window._bar") == 0)
    # compare of pasted text: saving a side uses the Save dialog
    pg.evaluate("document.getElementById('btn-paste').click()"); pg.wait_for_selector(".pc")
    pg.locator("[data-s=left] textarea").fill("alpha\nbeta\n"); pg.locator("[data-s=right] textarea").fill("alpha\ngamma\n")
    pg.locator(".pc .b-cmp").click(); pg.wait_for_timeout(1500)
    pg.locator(".panel.show .b-sl").click(); pg.wait_for_selector(".modal", timeout=5000)
    chk("saving a pasted side opens the Save dialog with a folder browser", pg.locator(".modal #nf-dir").count() == 1 and pg.locator(".modal #nf-browse").count() == 1, pg.inner_text(".modal"))
    pg.fill(".modal #nf-dir", d); pg.fill(".modal #nf-name", "left.txt"); pg.locator(".modal button", has_text="Save").click(); pg.wait_for_timeout(1000)
    chk("the side is saved where chosen", os.path.exists(os.path.join(d, "left.txt")) and open(os.path.join(d, "left.txt")).read().startswith("alpha\nbeta"))
    chk("no errors", not errs, errs)
    br.close(); g.stop()
sys.exit(0 if ok else 1)
