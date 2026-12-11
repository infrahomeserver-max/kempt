"""Compare view: a line can be edited with Enter for a new line (Ctrl+Enter saves), each file can be searched on its own, and line numbers
can be clicked to mark lines (like breakpoints) and revisited with F2. In a single file, clicking a line number bookmarks the line."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()
d = tempfile.mkdtemp(); a = os.path.join(d, "a.txt"); b = os.path.join(d, "b.txt")
open(a, "w").write("".join(f"line {i} alpha\n" for i in range(1, 41)))
open(b, "w").write("".join(f"line {i} {'beta' if i % 10 == 0 else 'alpha'}\n" for i in range(1, 41)))
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([a, b]); errs = []
    pg = br.new_context(viewport={"width": 1500, "height": 800}).new_page(); pg.set_default_timeout(15000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_selector(".panel.show .drow .cell")
    rows = lambda: pg.locator(".panel.show .drow")
    # ---- editing a line: Enter adds a line, Ctrl+Enter saves
    pg.locator(".panel.show .drow:has(.ln[data-n='3']) .cell").nth(1).click()
    pg.wait_for_selector("textarea.cell-edit")
    check("the box says how to save", "Ctrl+Enter" in pg.inner_text(".cell-edit-hint"), pg.inner_text(".cell-edit-hint"))
    pg.keyboard.press("End"); pg.keyboard.press("Enter"); pg.keyboard.type("an extra line")
    check("Enter adds a line in the box", "\n" in pg.eval_on_selector("textarea.cell-edit", "t => t.value"))
    pg.keyboard.press("Control+Enter"); pg.wait_for_selector("textarea.cell-edit", state="detached"); pg.wait_for_timeout(400)
    st = pg.evaluate("Tabs.active.st"); check("one typed line became two lines in the file", st["right"]["lines"] == 41, st["right"]["lines"])
    pg.keyboard.press("Control+z"); pg.wait_for_timeout(500)
    check("Ctrl+Z undoes it", pg.evaluate("Tabs.active.st.right.lines") == 40, pg.evaluate("Tabs.active.st.right.lines"))
    # paste of several lines keeps them
    pg.locator(".panel.show .drow:has(.ln[data-n='4']) .cell").nth(1).click(); pg.wait_for_selector("textarea.cell-edit")
    pg.evaluate("(() => { const t = document.querySelector('textarea.cell-edit'); t.focus(); t.select(); document.execCommand('insertText', false, 'x1\\nx2\\nx3'); })()")
    pg.keyboard.press("Control+Enter"); pg.wait_for_timeout(500)
    check("a pasted block of lines is kept as lines", pg.evaluate("Tabs.active.st.right.lines") == 42, pg.evaluate("Tabs.active.st.right.lines"))
    pg.keyboard.press("Control+z"); pg.wait_for_timeout(500)
    # ---- search one file
    pg.keyboard.press("Control+f"); pg.wait_for_selector(".panel.show .find:not([hidden])")
    check("compare Find has a which-file choice", pg.is_visible(".panel.show .find select.side"))
    pg.fill(".panel.show .find input.q", "beta"); pg.wait_for_timeout(700)
    marks = lambda: pg.evaluate("(() => { let l = 0, r = 0; document.querySelectorAll('.panel.show .drow').forEach(w => { const c = w.querySelectorAll('.cell'); if (c[0]) l += c[0].querySelectorAll('mark').length; if (c[1]) r += c[1].querySelectorAll('mark').length; }); return [l, r]; })()")
    m = marks(); check("both files: only the right file has 'beta'", m[0] == 0 and m[1] >= 1, m)
    pg.fill(".panel.show .find input.q", "alpha"); pg.wait_for_timeout(700); m = marks(); check("both files: hits on both sides", m[0] > 0 and m[1] > 0, m)
    pg.select_option(".panel.show .find select.side", "right"); pg.wait_for_timeout(700); m = marks(); check("right file only: nothing is marked on the left", m[0] == 0 and m[1] > 0, m)
    pg.select_option(".panel.show .find select.side", "left"); pg.wait_for_timeout(700); m = marks(); check("left file only: nothing is marked on the right", m[1] == 0 and m[0] > 0, m)
    pg.fill(".panel.show .find input.q", "beta"); pg.wait_for_timeout(700)
    pg.keyboard.press("Enter"); pg.wait_for_timeout(400)
    check("left file only: 'beta' is not in the left file", "No results" in pg.inner_text(".panel.show .find .cnt"), pg.inner_text(".panel.show .find .cnt"))
    pg.select_option(".panel.show .find select.side", "both"); pg.keyboard.press("Escape"); pg.wait_for_timeout(300)
    # ---- markers
    pg.locator(".panel.show .drow .ln[data-n='5']").first.click(); pg.wait_for_timeout(200)
    pg.locator(".panel.show .drow .ln[data-n='30'][data-s='r']").first.scroll_into_view_if_needed() if pg.locator(".panel.show .drow .ln[data-n='30'][data-s='r']").count() else None
    pg.evaluate("Tabs.active.scroller.scrollToRow(29, true); Tabs.active.scroller.render()"); pg.wait_for_timeout(300)
    pg.locator(".panel.show .drow .ln[data-n='30'][data-s='r']").first.click(); pg.wait_for_timeout(200)
    check("a clicked line number is marked", pg.evaluate("document.querySelectorAll('.panel.show .drow .ln.mk').length") >= 1)
    check("the toolbar counts the markers", pg.inner_text(".panel.show .b-mk .mkn").strip() == "2", pg.inner_text(".panel.show .b-mk .mkn"))
    pg.evaluate("Tabs.active.scroller.scrollToRow(0, true); Tabs.active.scroller.render(); Tabs.active.curRow = -1"); pg.wait_for_timeout(200)
    pg.evaluate("Tabs.active.scroller.root.focus()"); pg.keyboard.press("F2"); pg.wait_for_timeout(500)
    check("F2 goes to the first marker (line 5)", pg.evaluate("Tabs.active.curRow") == 4, pg.evaluate("Tabs.active.curRow"))
    pg.keyboard.press("F2"); pg.wait_for_timeout(500)
    check("F2 again goes to the next (line 30)", pg.evaluate("Tabs.active.curRow") == 29, pg.evaluate("Tabs.active.curRow"))
    pg.keyboard.press("Shift+F2"); pg.wait_for_timeout(500)
    check("Shift+F2 goes back", pg.evaluate("Tabs.active.curRow") == 4, pg.evaluate("Tabs.active.curRow"))
    pg.click(".panel.show .b-mk", modifiers=["Shift"]); pg.wait_for_timeout(300)
    check("Shift+click on Markers clears them", pg.evaluate("Tabs.active.mkTotal()") == 0)
    # ---- single file: the line number marks (bookmarks) the line
    c = os.path.join(d, "c.txt"); open(c, "w").write("".join(f"row {i}\n" for i in range(1, 30)))
    g.stop(); g = Gui([c]); pg.goto(g.url); pg.wait_for_timeout(1000)
    pg.evaluate("Tabs.active.setMode('viewer')"); pg.wait_for_timeout(800)
    pg.wait_for_selector(".panel.show .vs-row.line .ln:visible")
    pg.locator(".panel.show .vs-row.line .ln:visible").nth(2).click(); pg.wait_for_timeout(200)
    check("clicking a line number bookmarks the line", pg.evaluate("document.querySelectorAll('.panel.show .vs-row.bm').length") == 1 and pg.evaluate("Tabs.active.bms.size") == 1)
    pg.locator(".panel.show .vs-row.line .ln:visible").nth(2).click(); pg.wait_for_timeout(200)
    check("clicking again removes it", pg.evaluate("Tabs.active.bms.size") == 0)
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
