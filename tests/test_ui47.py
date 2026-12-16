"""Compare and Settings polish: Ctrl+F works while a line is being edited (the browser's own find bar must not open), the find bars sit on one
tidy row, the Fold button is always there and its menu is aligned, the gutter has no stray box, the gear opens About when an update is waiting,
and the interface names no other programs."""
import os, sys, tempfile, re
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()
d = tempfile.mkdtemp(); a = os.path.join(d, "a.json"); b = os.path.join(d, "b.json"); c = os.path.join(d, "c.txt"); e = os.path.join(d, "e.txt")
open(a, "w").write("[\n" + ",\n".join('  { "id": %d, "name": "n%d" }' % (i, i) for i in range(5)) + "\n]\n")
open(b, "w").write('{\n  "id": 1,\n  "name": "John",\n  "roles": ["a", "b"]\n}\n')
open(c, "w").write("".join(f"line {i}\n" for i in range(30))); open(e, "w").write("".join(f"line {i}\n" for i in range(31)))
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([a, b]); errs = []
    pg = br.new_context(viewport={"width": 1280, "height": 700}).new_page(); pg.set_default_timeout(15000); pg.on("pageerror", lambda x: errs.append(str(x)))
    pg.goto(g.url); pg.wait_for_selector(".panel.show .drow .cell"); pg.wait_for_timeout(500)
    shown = lambda: pg.evaluate("[...document.querySelectorAll('.find')].filter(f => !f.hidden).map(f => f.className)")
    # Ctrl+F while a line is being edited
    pg.evaluate("window.__f = []; document.addEventListener('keydown', ev => { if (ev.key === 'f') window.__f.push(ev); }, true)")
    pg.locator(".panel.show .drow:has(.ln[data-n='3']) .cell").nth(1).click(); pg.wait_for_selector("textarea.cell-edit")
    pg.keyboard.press("Control+f"); pg.wait_for_timeout(400)
    check("Ctrl+F in the edit box opens a find bar", len(shown()) == 1, shown())
    check("the edit box is closed and the line is unchanged", pg.locator("textarea.cell-edit").count() == 0 and pg.evaluate("Tabs.active.st.right.lines") == 5)
    check("the browser's own find was blocked", pg.evaluate("window.__f.length > 0 && window.__f[window.__f.length - 1].defaultPrevented") is True)
    pg.keyboard.press("Escape"); pg.wait_for_timeout(200)
    # the find bars are one tidy row: box and buttons centred on the same line
    pg.locator(".panel.show .dhead .rh .hs").click(); pg.wait_for_timeout(300)
    geo = pg.evaluate("""(() => { const f = document.querySelector('.find.pane-right'), r = x => { const b = f.querySelector(x).getBoundingClientRect(); return b.top + b.height / 2; };
       return { q: r('input.q'), t: r('.tg.case'), n: r('.next'), x: r('.x'), h: f.getBoundingClientRect().height, w: f.getBoundingClientRect().width }; })()""")
    check("box and buttons share one row", max(geo['q'], geo['t'], geo['n'], geo['x']) - min(geo['q'], geo['t'], geo['n'], geo['x']) < 3 and geo['h'] < 50, geo)
    pg.keyboard.press("Escape"); pg.wait_for_timeout(200)
    # Fold button is always there, the menu is aligned
    check("Fold button is shown", pg.locator(".panel.show .b-fold").is_visible())
    pg.click(".panel.show .b-fold"); pg.wait_for_selector(".tmenu.fmenu button[data-a='fold']")
    al = pg.evaluate("""(() => { const m = document.querySelector('.tmenu.fmenu'), mr = m.getBoundingClientRect(); const out = [];
       for (const bt of m.querySelectorAll('button')) { const t = bt.querySelector('.tl').getBoundingClientRect(), kk = bt.querySelector('.tk'); out.push([Math.round(t.left - mr.left), kk ? Math.round(mr.right - kk.getBoundingClientRect().right) : null]); } return out; })()""")
    check("menu text starts at the same left edge", len({x[0] for x in al}) == 1 and al[0][0] < 20, al)
    check("shortcut keys end at the same right edge", len({x[1] for x in al if x[1] is not None}) == 1, al)
    txt = pg.inner_text(".tmenu.fmenu"); check("the arrows item has a plain name", "Arrows beside line numbers" in txt and "Turn fold arrows" not in txt, txt)
    pg.keyboard.press("Escape")
    # no stray box in the gutter
    pg.evaluate("Tabs.active.curRow = 2; Tabs.active.scroller.render()"); pg.wait_for_timeout(200)
    gs = pg.evaluate("getComputedStyle(document.querySelector('.panel.show .drow.cur .gut')).boxShadow"); check("no box around the gutter of the current row", gs == 'none', gs)
    # the Markers count can be read when the button is lit
    for n in (1, 3): pg.locator(f".panel.show .drow .ln[data-n='{n}']").first.click()
    pg.wait_for_timeout(200)
    col = pg.evaluate("(() => { const m = document.querySelector('.panel.show .b-mk'); return [getComputedStyle(m.querySelector('.mkn')).color, getComputedStyle(m).backgroundColor, m.querySelector('.mkn').textContent]; })()")
    check("marker count differs from the button colour", col[0] != col[1] and col[2] != '', col)
    # the interface names no other programs
    html = pg.content(); bad = re.findall("|".join(["Copy" + "Q", "Flame" + "shot", "VS " + "Code", "Ex" + "cel"]), html); check("no other programs are named in the page", not bad, bad)
    # the gear opens on About
    pg.click("#btn-settings"); pg.wait_for_selector("#modals .settings"); pg.wait_for_timeout(200)
    ab = lambda: pg.evaluate("!document.querySelector('.settings .s-body section[data-p=about]').hidden")
    check("the gear opens on About (the first page) whether or not an update is waiting", ab())
    pg.click("#settings .s-close"); pg.wait_for_selector("#settings", state="detached")
    pg.evaluate("document.querySelector('#btn-settings').classList.add('has-upd')"); pg.click("#btn-settings"); pg.wait_for_selector("#modals .settings"); pg.wait_for_timeout(200)
    check("with an update waiting the gear opens About", ab())
    check("no script errors", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
