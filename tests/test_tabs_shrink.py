"""Many tabs share the bar and get narrower (down to icon + x, the open one keeps its name); the right-click menu can compare the tabs ticked for compare;
the JSON view button shows a tree icon (Markdown keeps the eye)."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
ok = True
def chk(n, c, d=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + ("  " + str(d)[:300] if not c else "")); ok &= bool(c)
d = tempfile.mkdtemp(); cfg = os.path.join(d, "cfg"); os.makedirs(cfg); os.environ["KEMPT_CONFIG_DIR"] = cfg
open(os.path.join(cfg, "state.json"), "w").write('{"readonly": false, "tourDone": true}')
fs = []
for i in range(12):
    p = os.path.join(d, f"a_rather_long_file_name_number_{i:02d}.json"); open(p, "w").write('{"n": %d}\n' % i); fs.append(p)
md = os.path.join(d, "notes.md"); open(md, "w").write("# hi\n")
with sync_playwright() as pw:
    g = Gui(fs[:1]); br = pw.chromium.launch(); pg = br.new_page(viewport={"width": 1200, "height": 800}); errs = []
    pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_selector("#tabs .tab", timeout=15000); pg.wait_for_timeout(600)
    one = pg.evaluate("document.querySelector('#tabs .tab').getBoundingClientRect().width")
    for p in fs[1:]:
        pg.evaluate(f"actions.openPath({p!r}); 0"); pg.wait_for_timeout(250)
    pg.wait_for_timeout(500)
    G = """(() => { const bar = document.querySelector('#tabs'), r = bar.getBoundingClientRect(), tabs = [...bar.querySelectorAll('.tab')];
      return { n: tabs.length, scroll: bar.scrollWidth > bar.clientWidth + 1, w: tabs.map(t => Math.round(t.getBoundingClientRect().width)),
        active: Math.round(bar.querySelector('.tab.active').getBoundingClientRect().width),
        xin: tabs.every(t => { const a = t.getBoundingClientRect(), b = t.querySelector('.x').getBoundingClientRect(); return b.left >= a.left - 1 && b.right <= a.right + 1 && b.width > 10; }),
        allIn: tabs.every(t => { const a = t.getBoundingClientRect(); return a.left >= r.left - 1 && a.right <= r.right + 1; }) }; })()"""
    m = pg.evaluate(G); print("  bar width", pg.evaluate("document.querySelector('#tabs').clientWidth"))
    chk("12 tabs all fit in the bar (no sideways scrolling)", m["n"] == 12 and not m["scroll"] and m["allIn"], m)
    chk("the other tabs got narrower than one tab alone (%d -> %s)" % (one, sorted(set(m["w"]))), max(w for w in m["w"] if w != m["active"]) < one - 20, m["w"])
    chk("no tab is narrower than 54px, and the narrow ones show just the x", min(m["w"]) >= 53 and pg.evaluate("[...document.querySelectorAll('#tabs .tab.nar')].every(t => getComputedStyle(t.querySelector('.ico')).display === 'none')"), m["w"])
    chk("the x button stays inside every tab", m["xin"], m)
    chk("the open tab keeps a wide, readable title (%d px)" % m["active"], m["active"] >= 120, m["active"])
    # closing tabs gives the width back
    for _ in range(8): pg.evaluate("Tabs.close(Tabs.list[1]); 0"); pg.wait_for_timeout(120)
    m2 = pg.evaluate(G)
    chk("fewer tabs: they are wider again", min(m2["w"]) > min(m["w"]) + 20, (m["w"], m2["w"]))
    # compare selected, from the right-click menu
    pg.evaluate("Tabs.activate(Tabs.list[0]); 0")
    tabs = pg.locator("#tabs .tab")
    tabs.nth(0).click(modifiers=["Control"]); tabs.nth(1).click(modifiers=["Control"]); pg.wait_for_timeout(300)
    chk("two tabs ticked", pg.evaluate("Tabs.marks.length") == 2, pg.evaluate("Tabs.marks.length"))
    tabs.nth(2).click(button="right"); pg.wait_for_timeout(250)
    items = pg.evaluate("[...document.querySelectorAll('.ctxm button .ml')].map(b => b.textContent)")
    chk("the menu offers 'Compare the 2 selected tabs' first %s" % items[:2], items and items[0] == "Compare the 2 selected tabs", items)
    n0 = pg.evaluate("Tabs.list.length")
    pg.locator(".ctxm button", has_text="Compare the 2 selected tabs").click(); pg.wait_for_timeout(1500)
    chk("it opens the compare", pg.evaluate("Tabs.list.length") == n0 + 1 and pg.evaluate("Tabs.active.kind") == "diff", (n0, pg.evaluate("Tabs.list.length"), pg.evaluate("Tabs.active.kind")))
    chk("and clears the ticks", pg.evaluate("Tabs.marks.length") == 0)
    # one tick, right-click another tab
    pg.evaluate("Tabs.activate(Tabs.list[0]); 0")
    tabs = pg.locator("#tabs .tab"); tabs.nth(0).click(modifiers=["Control"]); pg.wait_for_timeout(200)
    tabs.nth(2).click(button="right"); pg.wait_for_timeout(250)
    items = pg.evaluate("[...document.querySelectorAll('.ctxm button .ml')].map(b => b.textContent)")
    chk("one ticked: 'Compare with the selected tab: name' %s" % items[:1], items and items[0].startswith("Compare with the selected tab: a_rather_long"), items)
    pg.keyboard.press("Escape"); pg.mouse.click(600, 500); pg.wait_for_timeout(200)
    # the view button icon
    pg.evaluate("Tabs.activate(Tabs.list.find(t => t.kind === 'doc')); 0"); pg.wait_for_timeout(500)
    sv = pg.evaluate("Tabs.active.panel.querySelector('.b-view svg').innerHTML")
    chk("JSON: the view button shows a tree, not an eye", "<rect" in sv and "circle" not in sv, sv[:120])
    pg.evaluate(f"actions.openPath({md!r}); 0"); pg.wait_for_timeout(1200)
    sv2 = pg.evaluate("Tabs.active.panel.querySelector('.b-view svg').innerHTML")
    chk("Markdown keeps the eye", "circle" in sv2, sv2[:120])
    chk("no page errors", not errs, errs)
    br.close(); g.stop()
print("\nall passed" if ok else "\nFAILED"); sys.exit(0 if ok else 1)
