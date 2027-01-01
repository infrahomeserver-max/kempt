"""One view for text files: fold arrows and red dots while editing. Folding must not move the text, lose what was typed (Ctrl+Z) or the cursor."""
import os, sys, tempfile, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ["UI_EDITABLE"] = "1"
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
d = tempfile.mkdtemp(); f = os.path.join(d, "a.json"); big = os.path.join(d, "long.json"); wide = os.path.join(d, "wide.json"); py = os.path.join(d, "x.py"); huge = os.path.join(d, "huge.json"); txt = os.path.join(d, "flat.txt")
R = lambda i: {"id": i, "name": f"run {i}", "data": {"g": 1, "nodes": [1, 2]}}
json.dump({"page": 1, "results": [R(1), R(2), R(3)]}, open(f, "w"), indent=2); json.dump({"rows": [R(i) for i in range(400)]}, open(big, "w"), indent=2)
json.dump({"a": {"k": "x" * 700, "z": 1}, "b": {"q": 2}}, open(wide, "w"), indent=2); open(py, "w").write("def a():\n    x = 1\n    y = 2\n\ndef b():\n    return 3\n"); open(txt, "w").write("one\ntwo\n")
json.dump({"rows": [R(i) for i in range(16000)]}, open(huge, "w"), indent=2)
T = "Tabs.active"
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); errs = []
    ctx = br.new_context(viewport={"width": 1000, "height": 700}); pg = ctx.new_page(); pg.set_default_timeout(10000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(900); pg.keyboard.press("Escape")
    def opn(p):
        pg.evaluate("p => { actions.openPath(p) }", p)
        for _ in range(60):
            if pg.evaluate("p => !!Tabs.active && !!Tabs.active.info && Tabs.active.info.path === p", p): break
            pg.wait_for_timeout(100)
        pg.wait_for_timeout(900)
    mode = lambda: pg.evaluate(T + ".mode")
    val = lambda: pg.evaluate(T + ".ce.value")
    marks = lambda: pg.evaluate("[...(Tabs.active.bms || [])].sort((a, b) => a - b)")
    GR = ".panel.show .ce:not(.ghost) .gr"
    arrow = lambda l: pg.locator(f"{GR}[data-l='{l}'] .fo")
    # where the text of a line starts on screen, in either view
    AT = """(l) => { const t = Tabs.active; const first = (n) => { const w = document.createTreeWalker(n, NodeFilter.SHOW_TEXT); let x; while ((x = w.nextNode())) { const k = x.nodeValue.search(/\\S/); if (k >= 0) { const r = document.createRange(); r.setStart(x, k); r.setEnd(x, k + 1); const b = r.getBoundingClientRect(); return [Math.round(b.left * 2) / 2, Math.round(b.top * 2) / 2]; } } return null; };
      if (t.mode === 'edit') { const c = t.ce, f0 = Math.max(0, Math.floor((c.s.scrollTop - 8) / 20) - 3); const row = c.wrap ? c.hl.children[l] : c.hl.querySelectorAll(':scope > .ce-i')[l - f0]; return row ? first(row) : null; }
      const r = t.scroller.rowOf(l); return r ? first(r.querySelector('.tx')) : null; }"""
    at = lambda l: pg.evaluate(AT, l)
    num = lambda l: pg.evaluate("""(l) => { const t = Tabs.active, e = t.mode === 'edit' ? t.ce.gi.querySelector(`.gr[data-l="${l}"]`) : t.scroller.rowOf(l).querySelector('.ln'), r = document.createRange(); r.selectNodeContents(e.firstChild); const b = r.getBoundingClientRect(); return [Math.round(b.left * 2) / 2, Math.round(b.top * 2) / 2] }""", l)
    opn(f)
    check("a JSON file opens for typing, with an arrow on every block", mode() == "edit" and arrow(0).count() == 1 and arrow(2).count() == 1 and arrow(3).count() == 1 and arrow(1).count() == 0)
    check("no Reading / Editing button any more", not pg.locator(".panel.show .b-mode").is_visible())
    a0, n0, a14 = at(3), num(3), at(2); arrow(3).click(); pg.wait_for_timeout(500)
    check("an arrow folds the block", pg.locator(".panel.show .fdot").count() == 1 and pg.evaluate(T + ".scroller.hcount") > 5, mode())
    check("and nothing moves: text and line numbers are where they were", at(3) == a0 and num(3) == n0 and at(2) == a14, (a0, at(3), n0, num(3)))
    pg.locator(".panel.show .vs-row .fo.c").click(); pg.wait_for_timeout(500)
    check("opening it again: back to typing, still nothing moved", mode() == "edit" and at(3) == a0 and num(3) == n0, (mode(), at(3)))
    # undo survives
    pg.evaluate("Tabs.active.ce.goto(1)"); pg.keyboard.press("End"); pg.keyboard.type(" "); pg.keyboard.type("AB"); before = val(); pos = pg.evaluate(T + ".ce.ta.selectionStart")
    arrow(3).click(); pg.wait_for_timeout(600); check("folding right after typing works (what was typed is in it)", pg.evaluate(T + ".scroller.hcount") > 0 and "AB" in pg.inner_text(".panel.show .vs-rows"))
    pg.locator(".panel.show .vs-row .fo.c").click(); pg.wait_for_timeout(500)
    check("the text and the cursor are kept", val() == before and pg.evaluate(T + ".ce.ta.selectionStart") == pos, (pos, pg.evaluate(T + ".ce.ta.selectionStart")))
    pg.keyboard.press("Control+z"); pg.wait_for_timeout(200); one = val(); pg.keyboard.press("Control+z"); pg.wait_for_timeout(200)
    check("Ctrl+Z still takes back what was typed before the fold", "AB" not in one and len(val()) < len(before), len(before) - len(val()))
    for _ in range(4): pg.keyboard.press("Control+z")
    pg.wait_for_timeout(1300)
    # typing and clicking while folded
    arrow(3).click(); pg.wait_for_timeout(500); nl = pg.evaluate("Tabs.active.folds.e[Tabs.active.folds.by.get(3)] + 1"); tgt = pg.evaluate("""l => { const r = Tabs.active.scroller.rowOf(l + 1).querySelector('.tx .in').getBoundingClientRect(); return [r.right, r.top + 10, r.top] }""", nl); y0 = tgt[2]
    pg.mouse.click(tgt[0] - 2, tgt[1]); pg.wait_for_timeout(500)
    ln = pg.evaluate(T + ".ce.ln"); check("a click in the text while folded: typing at that line", mode() == "edit" and ln == nl + 1, (mode(), ln, nl + 1))
    check("the cursor is at the character that was clicked", abs(pg.evaluate(T + ".ce.col") - len(pg.evaluate(T + ".ce.lines")[nl + 1])) <= 1, pg.evaluate(T + ".ce.col"))
    pg.keyboard.type("Q"); check("and the letter lands there", "Q" in pg.evaluate(T + ".ce.lines")[nl + 1]); pg.keyboard.press("Control+z"); pg.wait_for_timeout(1300)
    pg.evaluate("Tabs.active.ce.goto(0)"); pg.keyboard.press("End"); arrow(3).click(); pg.wait_for_timeout(500); pg.keyboard.type("W"); pg.wait_for_timeout(500)
    check("typing while folded goes on where the cursor was", mode() == "edit" and pg.evaluate(T + ".ce.lines")[0] == "{W", pg.evaluate(T + ".ce.lines")[0])
    pg.keyboard.press("Control+z"); pg.wait_for_timeout(1300)
    # keyboard and menu
    pg.evaluate("Tabs.active.ce.goto(5)"); pg.keyboard.press("Control+Shift+BracketLeft"); pg.wait_for_timeout(600); check("Ctrl+Shift+[ folds from the editor", pg.evaluate(T + ".coll.size") == 1 and mode() == "text", (mode(), pg.evaluate("[...Tabs.active.coll]")))
    pg.keyboard.press("Control+Shift+BracketRight"); pg.wait_for_timeout(600); check("Ctrl+Shift+] opens it and typing is back", mode() == "edit")
    pg.click(".panel.show .b-fold"); pg.click(".tmenu button[data-a='l2']"); pg.wait_for_timeout(600); check("the Fold menu works from the editor", pg.evaluate(T + ".coll.size") >= 1)
    pg.click(".panel.show .b-fold"); pg.click(".tmenu button[data-a='none']"); pg.wait_for_timeout(600); check("Unfold all: typing is back", mode() == "edit" and pg.evaluate(T + ".coll.size") == 0)
    pg.keyboard.press("Control+Shift+BracketLeft"); pg.wait_for_timeout(600); pg.keyboard.press("Control+f"); pg.wait_for_timeout(500); check("Find while folded opens in the editor", mode() == "edit" and pg.locator(".panel.show .find:not([hidden])").count() == 1); pg.keyboard.press("Escape"); pg.wait_for_timeout(300)
    # red dots
    pg.locator(f"{GR}[data-l='4']").click(position={"x": 25, "y": 10}); pg.wait_for_timeout(200)
    check("a click on a line number puts a red dot there", marks() == [4] and pg.locator(GR + ".bm").count() == 1 and pg.locator(".panel.show .ce-bml div").count() == 1, marks())
    check("no message for it, the status line counts it", "bookmarked" not in pg.evaluate("[...document.querySelectorAll('.toast')].map(t => t.textContent).join()") and "1 bookmark" in pg.inner_text("#statusbar"))
    col = pg.evaluate("getComputedStyle(document.querySelector('.panel.show .ce .gr.bm'), '::before').backgroundColor"); check("it is red", col == "rgb(229, 72, 77)", col)
    pg.evaluate("Tabs.active.ce.goto(0)"); pg.keyboard.press("End"); pg.keyboard.press("Enter"); pg.keyboard.press("Enter"); pg.wait_for_timeout(200); check("lines added above: the dot stays on its line", marks() == [6], marks())
    check("and the arrows too", arrow(5).count() == 1 and arrow(2).count() == 0)
    pg.keyboard.press("Control+z"); pg.keyboard.press("Control+z"); pg.keyboard.press("Control+z"); pg.wait_for_timeout(300); check("lines removed: it moves back", marks() == [4], (marks(), pg.evaluate(T + ".ce.lines.length")))
    pg.wait_for_timeout(1200); pg.evaluate("Tabs.active.ce.goto(9)"); pg.keyboard.press("Control+F2"); pg.wait_for_timeout(200); check("Ctrl+F2 marks the cursor's line", marks() == [4, 9], marks())
    pg.evaluate("Tabs.active.ce.goto(0)"); pg.keyboard.press("F2"); pg.wait_for_timeout(200); l1 = pg.evaluate(T + ".ce.ln"); pg.keyboard.press("F2"); pg.wait_for_timeout(200); l2 = pg.evaluate(T + ".ce.ln"); pg.keyboard.press("Shift+F2"); pg.wait_for_timeout(200)
    check("F2 and Shift+F2 go from dot to dot", (l1, l2, pg.evaluate(T + ".ce.ln")) == (4, 9, 4), (l1, l2))
    arrow(0).click(); pg.wait_for_timeout(500); pg.locator(".panel.show .vs-row .fo.c").click(); pg.wait_for_timeout(500); check("dots survive folding", marks() == [4, 9] and pg.locator(GR + ".bm").count() == 2)
    pg.locator(f"{GR}[data-l='4']").click(position={"x": 25, "y": 10}); check("a second click takes the dot away", marks() == [9])
    pg.wait_for_timeout(200); saved = open(f).read(); check("dots and folds never change the file", json.loads(saved)["page"] == 1)
    # a long file, scrolled to an odd pixel
    opn(big); pg.evaluate("Tabs.active.ce.s.scrollTop = 4013"); pg.wait_for_timeout(300)
    L = pg.evaluate("(() => { const t = Tabs.active; return t.folds.s.find((s, k) => s * 20 + 8 > 4013 + 200 && t.folds.depth[k] === 2) })()"); a, up = at(L), at(L - 3); arrow(L).click(); pg.wait_for_timeout(600)
    check("a long file scrolled to an odd pixel: nothing moves when folding", at(L) == a and at(L - 3) == up, (a, at(L), up, at(L - 3)))
    check("the last rows on screen are drawn (no gap at the bottom)", pg.evaluate("(() => { const s = Tabs.active.scroller, b = s.root.getBoundingClientRect().bottom, r = s.pool.filter(x => x.style.display !== 'none').map(x => x.getBoundingClientRect().bottom); return Math.max(...r) >= b })()"))
    pg.locator(".panel.show .vs-row .fo.c").click(); pg.wait_for_timeout(600); check("nor when opening it", at(L) == a and mode() == "edit", (a, at(L)))
    arrow(L).click(); pg.wait_for_timeout(500); pg.mouse.move(500, 400); pg.mouse.wheel(0, 600); pg.wait_for_timeout(300)
    r = pg.evaluate("(() => { const s = Tabs.active.scroller, l = s.lineOf(Math.floor(s.top) + 8), b = s.rowOf(l).querySelector('.tx .in').getBoundingClientRect(); return [l, b.left + 20, b.top + 10] })()"); y = at(r[0]); pg.mouse.click(r[1], r[2]); pg.wait_for_timeout(600)
    check("scrolled while folded, then clicked: that line stays under the pointer", mode() == "edit" and pg.evaluate(T + ".ce.ln") == r[0] and at(r[0])[0] == y[0] and abs(at(r[0])[1] - y[1]) <= 1, (r, y, at(r[0])))
    # no flash: every frame while folding shows text
    pg.evaluate("""() => { window.__fr = []; const go = () => { const t = Tabs.active, e = [...document.querySelectorAll('.panel.show .ce-hl, .panel.show .vs-rows')].filter(x => x.offsetParent); window.__fr.push(e.some(x => /"/.test(x.textContent))); if (window.__fr.length < 60) requestAnimationFrame(go); }; go(); }""")
    L = pg.evaluate("(() => { const t = Tabs.active, top = t.ce.s.scrollTop; return t.folds.s.find((s, k) => s * 20 + 8 > top + 100 && t.folds.depth[k] === 2) })()"); arrow(L).click(); pg.wait_for_timeout(1300)
    fr = pg.evaluate("window.__fr"); check(f"no blank frame while it folds ({len(fr)} frames)", len(fr) >= 10 and all(fr), fr.count(False))
    # sideways, wrap, other kinds of files
    opn(wide); pg.evaluate("Tabs.active.ce.s.scrollLeft = 160"); pg.wait_for_timeout(300); x = at(6) if pg.evaluate("Tabs.active.ce.lines.length") > 6 else at(5); arrow(5).click(); pg.wait_for_timeout(600)
    check("scrolled sideways: the text keeps its place", pg.evaluate("Math.round(Tabs.active.hoff)") == 160, pg.evaluate("Tabs.active.hoff")); pg.evaluate("Tabs.active.foldCmd('none')"); pg.wait_for_timeout(500); check("also on the way back", pg.evaluate("Math.round(Tabs.active.ce.s.scrollLeft)") == 160)
    pg.evaluate("prefs.set('wrap', true); Tabs.list.forEach(t => t.wrapPane && t.wrapPane())"); pg.wait_for_timeout(400); arrow(5).click(); pg.wait_for_timeout(600); w1 = pg.evaluate(T + ".coll.size"); pg.evaluate("Tabs.active.foldCmd('none')"); pg.wait_for_timeout(500)
    check("with wrapped lines folding works too", w1 == 1 and mode() == "edit" and pg.evaluate(T + ".ce.wrap") is True); pg.evaluate("prefs.set('wrap', false); Tabs.list.forEach(t => t.wrapPane && t.wrapPane())")
    opn(py); check("Python folds by indentation", arrow(0).count() == 1 and arrow(4).count() == 1); arrow(0).click(); pg.wait_for_timeout(500); check("and folds", pg.evaluate(T + ".scroller.hcount") >= 2); pg.keyboard.press("Control+z"); pg.wait_for_timeout(400); check("Ctrl+Z while folded comes back to typing", mode() == "edit")
    opn(txt); check("a plain text has no arrows but takes dots", pg.locator(GR + " .fo").count() == 0); pg.locator(f"{GR}[data-l='1']").click(position={"x": 25, "y": 10}); check("(dot on line 2)", marks() == [1])
    opn(huge); check("a file over 2 MB: same arrows and dots, no typing", mode() == "text" and pg.locator(".panel.show .vs-row .fo").count() > 3 and not pg.locator(".panel.show .b-mode").is_visible())
    pg.locator(".panel.show .vs-row .ln").nth(2).click(position={"x": 25, "y": 10}); check("(dot there)", marks() == [2]); pg.locator(".panel.show .vs-row .fo").nth(2).click(); pg.wait_for_timeout(300); check("(fold there)", pg.evaluate(T + ".scroller.hcount") > 0 and mode() == "text")
    # the 100 % ordinary case still types fast
    opn(big); ms = pg.evaluate("(() => { const c = Tabs.active.ce; c.ta.focus(); c.goto(500); const t = performance.now(); for (let i = 0; i < 30; i++) document.execCommand('insertText', false, 'x'); return (performance.now() - t) / 30 })()"); check(f"typing in a {len(open(big).read()) // 1024} KB file stays quick ({ms:.1f} ms a key)", ms < 40, ms)
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
