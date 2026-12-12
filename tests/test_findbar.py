"""Find bar (update21): clear button in the box, toggles work on one click, drag and resize (remembered), each tool opens one line of its own, saved searches for every file."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
ok = True
def chk(n, c, d=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + ("" if c else "   -> " + str(d)[:240])); ok &= bool(c)
d = tempfile.mkdtemp(); log = os.path.join(d, "app.log"); txt = os.path.join(d, "notes.txt")
open(log, "w").write("".join(f"2025-01-15 10:{i%60:02d}:00 INFO request {i} subject\n" for i in range(2000)))
open(txt, "w").write("alpha beta\ngamma\n")
def lum(c):
    import re
    v = [int(x) for x in re.findall(r"[\d.]+", c)[:3]]; return 0.2126*v[0] + 0.7152*v[1] + 0.0722*v[2]
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([log, txt], ["--tabs"]); errs = []
    pg = br.new_page(viewport={"width": 1400, "height": 800}); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_function("() => Tabs.list.length >= 2"); pg.wait_for_timeout(700)
    pg.evaluate("() => Tabs.activate(Tabs.list.find(t => t.info && t.info.name === 'app.log'))"); pg.wait_for_timeout(400)
    pg.keyboard.press("Control+f"); pg.wait_for_timeout(300)
    F = ".panel.show .find"; Q = F + " .q"
    chk("clear button hidden while the box is empty", pg.eval_on_selector(F + " .qx", "e => getComputedStyle(e).visibility") == "hidden")
    pg.keyboard.type("request subject"); pg.wait_for_timeout(500)
    chk("clear button shows once something is typed", pg.eval_on_selector(F + " .qx", "e => getComputedStyle(e).visibility") == "visible")
    pg.click(F + " .qx"); pg.wait_for_timeout(300)
    chk("clear button empties the box and keeps the bar open", pg.input_value(Q) == "" and pg.locator(F).is_visible())
    chk("focus stays in the box after clearing", pg.evaluate("() => document.activeElement.classList.contains('q')"))
    pg.keyboard.type("request")
    for k in ["case", "word", "re", "ph", "re", "case"]:
        b = pg.locator(F + " ." + k); before = "on" in b.get_attribute("class"); b.click(); pg.wait_for_timeout(150)
        chk(f"one click toggles {k}", ("on" in b.get_attribute("class")) != before)
    chk("toggles keep the keyboard in the search box", pg.evaluate("() => document.activeElement.classList.contains('q')"))
    chk("toggle buttons fill the search box height (22 px inside a 28 px box)", pg.eval_on_selector(F + " .case", "e => e.getBoundingClientRect().height") >= 21.5 and pg.eval_on_selector(F + " .qw", "e => e.getBoundingClientRect().height") >= 27.5)
    # a tool icon is readable when on, and its line is the only one open
    pg.wait_for_selector(F + " .lvb:visible"); lb = pg.locator(F + " .lvb"); lb.click(); pg.wait_for_timeout(300)
    col, bg = pg.eval_on_selector(F + " .lvb", "e => [getComputedStyle(e).color, getComputedStyle(e.closest('.find')).backgroundColor]")
    chk("a tool icon stands out from the bar when on", abs(lum(col) - lum(bg)) > 60, (col, bg))
    chk("one tool line open, under the search line", pg.locator(F + " .tl:visible").count() == 1 and pg.locator(F + " .lg:visible").count() == 1)
    pg.locator(F + " .gtt").click(); pg.wait_for_timeout(200)
    chk("another tool replaces it, still one line", pg.locator(F + " .tl:visible").count() == 1 and pg.locator(F + " .tl-gt:visible").count() == 1)
    pg.locator(F + " .gtt").click(); pg.wait_for_timeout(200)
    chk("the same icon again closes it", pg.locator(F + " .tl:visible").count() == 0)
    chk("no drop-downs left in the bar", pg.locator(F + " select").count() == 0)
    # drag
    # an empty spot of the bar (no box, button, link or edge under it): the bar moves by any such spot
    EMPTY = """(() => { const f = [...document.querySelectorAll('.find')].find(x => x.offsetParent), r = f.getBoundingClientRect();
      for (let y = r.top + 3; y < r.bottom - 3; y += 3) for (let x = r.left + 12; x < r.right - 20; x += 4) { const e = document.elementFromPoint(x, y);
        if (e && f.contains(e) && !e.closest('input, button, select, textarea, a, label, .lnk, .rsz, .rsz-e, .rsz-w, .chips')) return {x, y}; } return null; })()"""
    box = pg.locator(F).bounding_box(); gb = pg.evaluate(EMPTY)
    chk("there is no separate drag handle", pg.locator(F + " .grip").count() == 0)
    qb = pg.locator(F + " input.q").bounding_box()
    pg.mouse.move(qb["x"] + 20, qb["y"] + 8); pg.mouse.down(); pg.mouse.move(qb["x"] + 80, qb["y"] + 60, steps=5); pg.mouse.up(); pg.wait_for_timeout(150)
    chk("dragging inside the search box selects text, it does not move the bar", abs(pg.locator(F).bounding_box()["y"] - box["y"]) < 2)
    pg.mouse.move(gb["x"], gb["y"]); pg.mouse.down(); pg.mouse.move(gb["x"] - 300, gb["y"] + 200, steps=8); pg.mouse.up(); pg.wait_for_timeout(200)
    nb = pg.locator(F).bounding_box()
    chk("drag moves the bar", abs(nb["x"] - (box["x"] - 304)) < 12 and abs(nb["y"] - (box["y"] + 194)) < 12, (box, nb))
    chk("the place is remembered", pg.evaluate("() => !!prefs.get('findPos', null)"))
    rb = pg.locator(F + " .rsz").bounding_box()
    pg.mouse.move(rb["x"] + 6, rb["y"] + 6); pg.mouse.down(); pg.mouse.move(rb["x"] - 200, rb["y"] + 6, steps=6); pg.mouse.up(); pg.wait_for_timeout(200)
    nb2 = pg.locator(F).bounding_box()
    chk("corner handle changes the width", abs(nb2["width"] - (nb["width"] - 206)) < 14 and abs(nb2["x"] - nb["x"]) < 2, (nb, nb2))
    pg.keyboard.press("Escape"); pg.wait_for_timeout(200); pg.keyboard.press("Control+f"); pg.wait_for_timeout(300)
    nb3 = pg.locator(F).bounding_box()
    chk("reopened in the same place and size", abs(nb3["x"] - nb2["x"]) < 3 and abs(nb3["width"] - nb2["width"]) < 3, (nb2, nb3))
    # the side edges resize too (update23): left edge keeps the right side where it is
    eb = pg.locator(F + " .rsz-w").bounding_box()
    pg.mouse.move(eb["x"] + 3, eb["y"] + eb["height"] / 2); pg.mouse.down(); pg.mouse.move(eb["x"] + 83, eb["y"] + eb["height"] / 2, steps=6); pg.mouse.up(); pg.wait_for_timeout(200)
    nb5 = pg.locator(F).bounding_box()
    chk("dragging the left edge narrows it from the left, the right side stays", abs(nb5["width"] - (nb3["width"] - 80)) < 14 and abs((nb5["x"] + nb5["width"]) - (nb3["x"] + nb3["width"])) < 3, (nb3, nb5))
    eb = pg.locator(F + " .rsz-e").bounding_box()
    pg.mouse.move(eb["x"] + 3, eb["y"] + eb["height"] / 2); pg.mouse.down(); pg.mouse.move(eb["x"] - 60, eb["y"] + eb["height"] / 2, steps=6); pg.mouse.up(); pg.wait_for_timeout(200)
    nb6 = pg.locator(F).bounding_box()
    chk("dragging the right edge narrows it", (abs(nb6["width"] - (nb5["width"] - 63)) < 14 or abs(nb6["width"] - 320) < 3) and nb6["width"] < nb5["width"] and abs(nb6["x"] - nb5["x"]) < 2, (nb5, nb6))
    # kept after a reload: the place used to be dropped by the server (update23 fix)
    pg.wait_for_timeout(500); pg.reload(); pg.wait_for_function("() => Tabs.list.length >= 2"); pg.wait_for_timeout(500)
    pg.evaluate("() => Tabs.activate(Tabs.list.find(t => t.info && t.info.name === 'app.log'))"); pg.wait_for_timeout(300)
    pg.keyboard.press("Control+f"); pg.wait_for_timeout(400)
    nb7 = pg.locator(F).bounding_box()
    chk("place and size are kept after a reload", abs(nb7["x"] - nb6["x"]) < 3 and abs(nb7["width"] - nb6["width"]) < 3, (nb6, nb7))
    pg.screenshot(path="/tmp/kt/findbar_moved.png")
    # made as narrow as it goes (also with the log tools open): everything stays inside the bar
    outside = """(() => { const f = [...document.querySelectorAll('.find')].find(x => x.offsetParent), r = f.getBoundingClientRect();
      return [...f.querySelectorAll('button, input, select, .cnt')].filter(x => x.offsetParent && getComputedStyle(x).visibility !== 'hidden' && (x.getBoundingClientRect().right > r.right + 1 || x.getBoundingClientRect().bottom > r.bottom + 1 || x.getBoundingClientRect().left < r.left - 1)).map(x => x.className); })()"""
    nb8 = pg.locator(F).bounding_box(); pg.mouse.move(nb8["x"] + nb8["width"] - 1, nb8["y"] + 16); pg.mouse.down(); pg.mouse.move(nb8["x"] + 50, nb8["y"] + 16, steps=8); pg.mouse.up(); pg.wait_for_timeout(250)
    nb9 = pg.locator(F).bounding_box()
    chk("narrowest: 320 px or a little more, never less", 318 <= nb9["width"] <= 400, nb9)
    chk("narrowest: every button and box stays inside the bar", pg.evaluate(outside) == [], pg.evaluate(outside))
    for t in ("rep", "grp", "sv", "lv", "gt", "rg"):
        pg.evaluate(f"() => Tabs.active.find.openTool('{t}', true)"); pg.wait_for_timeout(200)
        chk(f"narrowest with the {t} line open: all inside too", pg.evaluate(outside) == [], pg.evaluate(outside))
    pg.evaluate("() => Tabs.active.find.openTool(null)"); pg.wait_for_timeout(150)
    e2 = pg.evaluate(EMPTY); pg.mouse.dblclick(e2["x"], e2["y"]); pg.wait_for_timeout(200)
    nb4 = pg.locator(F).bounding_box()
    chk("double-click on an empty spot puts it back", abs(nb4["x"] - box["x"]) < 3 and abs(nb4["y"] - box["y"]) < 3, (box, nb4))
    pg.screenshot(path="/tmp/kt/findbar.png", clip={"x": 300, "y": 0, "width": 1100, "height": 200})
    # saved searches also for a plain text file
    pg.keyboard.press("Escape"); pg.evaluate("() => Tabs.activate(Tabs.list.find(t => t.info && t.info.name === 'notes.txt'))"); pg.wait_for_timeout(300)
    pg.keyboard.press("Control+f"); pg.wait_for_timeout(300)
    chk("bookmark (saved searches) button on a non-log file", pg.locator(F + " .svm").is_visible())
    chk("no errors", not errs, errs)
    br.close(); g.stop()
sys.exit(0 if ok else 1)
