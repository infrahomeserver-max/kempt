"""Compare view: selection stays on one side, survives scrolling, Ctrl+A / Ctrl+C work, and edits made in the compare reach the open tabs."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
os.environ["UI_EDITABLE"] = "1"
cfg = tempfile.mkdtemp(); os.environ["KEMPT_CONFIG_DIR"] = cfg
d = tempfile.mkdtemp()
L = [f"line {i} left" if i % 7 else f"line {i} CHANGED left" for i in range(1, 301)]
R = [f"line {i} left" if i % 11 else f"line {i} CHANGED right" for i in range(1, 301)]
fl, fr = os.path.join(d, "a.txt"), os.path.join(d, "b.txt")
open(fl, "w").write("\n".join(L) + "\n"); open(fr, "w").write("\n".join(R) + "\n")
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([fl, fr], ["--tabs"]); errs = []
    ctx = br.new_context(viewport={"width": 1500, "height": 800}); ctx.grant_permissions(["clipboard-read", "clipboard-write"])
    pg = ctx.new_page(); pg.set_default_timeout(20000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(2000)
    tabs = pg.locator("#tabs .tab"); tabs.nth(0).click(modifiers=["Control"]); tabs.nth(1).click(modifiers=["Control"]); pg.locator("#cb-go").click(); pg.wait_for_selector(".panel.show .drow .cell"); pg.wait_for_timeout(800)
    rows = lambda: pg.locator(".panel.show .drow")
    def cell(i, side):  # i = index in the visible pool
        return rows().nth(i).locator(".cell").nth(0 if side == "l" else 1)
    # --- drag on the left side over several rows
    b0 = cell(3, "l").bounding_box(); b1 = cell(9, "l").bounding_box()
    pg.mouse.move(b0["x"] + 30, b0["y"] + 8); pg.mouse.down(); pg.mouse.move(b1["x"] + 60, b1["y"] + 8, steps=6); pg.mouse.up(); pg.wait_for_timeout(200)
    nl, nr = pg.locator(".panel.show .drow.sl-l").count(), pg.locator(".panel.show .drow.sl-r").count()
    check("drag selects rows on the left side only", nl >= 6 and nr == 0, (nl, nr))
    check("no browser selection (so nothing is painted on the other side)", pg.evaluate("getSelection().toString()") == "", pg.evaluate("getSelection().toString()"))
    # --- scroll: the selection must not spread to other lines
    pg.mouse.move(b0["x"] + 200, b0["y"] + 200); pg.mouse.wheel(0, 400); pg.wait_for_timeout(300)
    n2 = pg.locator(".panel.show .drow.sl-l").count()
    check("after scrolling no other row is painted as selected", n2 == 0, n2)
    pg.mouse.wheel(0, -400); pg.wait_for_timeout(300)
    check("scrolling back shows the same selection", pg.locator(".panel.show .drow.sl-l").count() == nl, pg.locator(".panel.show .drow.sl-l").count())
    # --- Ctrl+C copies those lines
    pg.keyboard.press("Control+c"); pg.wait_for_timeout(600)
    clip = pg.evaluate("navigator.clipboard.readText()")
    lines = clip.split("\n")
    check("Ctrl+C copies the selected left lines", len(lines) == nl and all(x.startswith("line ") for x in lines) and "right" not in clip, (len(lines), nl, clip[:80]))
    # --- right side drag does not touch the left
    b0 = cell(2, "r").bounding_box(); b1 = cell(5, "r").bounding_box()
    pg.mouse.move(b0["x"] + 30, b0["y"] + 8); pg.mouse.down(); pg.mouse.move(b1["x"] + 60, b1["y"] + 8, steps=4); pg.mouse.up(); pg.wait_for_timeout(200)
    check("a new drag on the right clears the left", pg.locator(".panel.show .drow.sl-l").count() == 0 and pg.locator(".panel.show .drow.sl-r").count() >= 3)
    # --- Ctrl+A / Ctrl+C: whole right file
    pg.keyboard.press("Control+a"); pg.wait_for_timeout(300)
    check("Ctrl+A selects every visible row of the side", pg.locator(".panel.show .drow.sl-r").count() >= 15 and pg.locator(".panel.show .drow.sl-l").count() == 0)
    pg.keyboard.press("Control+c"); pg.wait_for_timeout(800)
    clip = pg.evaluate("navigator.clipboard.readText()")
    check("Ctrl+C after Ctrl+A copies the whole file", clip == "\n".join(R), (len(clip), len("\n".join(R))))
    pg.keyboard.press("Escape"); pg.wait_for_timeout(200)
    check("Esc clears the selection", pg.locator(".panel.show .drow.sl-r").count() == 0)
    # --- a click on a cell still edits, a plain click does not leave a selection
    # --- edits made in the compare reach the open tab
    orig = ["\n".join(L) + "\n", "\n".join(R) + "\n"]
    # first row that differs: copy the right line into the left file (the ‹ button)
    pg.locator(".panel.show .drow button.cp[data-d=left][data-a=row]").first.click(); pg.wait_for_timeout(700)
    pg.locator("#tabs .tab").nth(0).click(); pg.wait_for_timeout(1500)
    txt0 = pg.evaluate("Tabs.list[0].docText()")
    shown = pg.evaluate("(() => { const t = Tabs.list[0]; return t.ce ? t.ce.value : [...document.querySelectorAll('.panel.show .vs-row .tx')].map(e => e.textContent).join('\\n'); })()")
    check("the left file really changed", txt0 != orig[0], txt0[:80])
    check("the open tab shows the changed text (not the old one)", shown.rstrip("\n") == txt0.rstrip("\n") or shown[:400] == txt0[:400], (shown[:120], txt0[:120]))
    # --- Ctrl+Z / Ctrl+Y / Ctrl+Shift+Z in the compare
    pg.locator("#tabs .tab").nth(2).click(); pg.wait_for_timeout(600)
    st = lambda: pg.evaluate("(() => { const t = Tabs.active; return [t.st.can_undo, t.st.can_redo, t.st.stats.hunks]; })()")
    s0 = st(); check("compare has something to undo after the copy", s0[0] is True, s0)
    pg.locator(".panel.show .drow").first.click(); pg.keyboard.press("Escape")
    pg.keyboard.press("Control+z"); pg.wait_for_timeout(500); s1 = st()
    check("Ctrl+Z undoes the copy in the compare", s1[1] is True and s1[2] > s0[2], (s0, s1))
    pg.keyboard.press("Control+y"); pg.wait_for_timeout(500); s2 = st()
    check("Ctrl+Y redoes it", s2[2] == s0[2] and s2[1] is False and s2[0] is True, s2)
    pg.keyboard.press("Control+z"); pg.wait_for_timeout(400); pg.keyboard.press("Control+Shift+z"); pg.wait_for_timeout(500)
    check("Ctrl+Shift+Z redoes too", st()[2] == s0[2], st())
    pg.locator(".panel.show .b-undo").click(); pg.wait_for_timeout(400); pg.locator(".panel.show .b-redo").click(); pg.wait_for_timeout(400)
    check("the Redo button works", st()[2] == s0[2], st())
    # --- a new empty file closes without asking
    n0 = pg.evaluate("Tabs.list.length"); pg.evaluate("() => actions.newFile()"); pg.wait_for_timeout(800)
    t = pg.evaluate("(() => { const t = Tabs.active; return [Tabs.list.length, !!t.info && !t.info.path, t.info && t.info.size, unsaved(t), t.dirty()]; })()")
    check("a new empty file counts as nothing to lose (but still shows the unsaved dot)", t[0] == n0 + 1 and t[1] and not t[3] and t[4], t)
    pg.evaluate("() => Tabs.close(Tabs.active)"); pg.wait_for_timeout(500)
    check("closing it does not ask to discard", pg.locator(".modal, #confirm, .confirm").count() == 0 and pg.evaluate("Tabs.list.length") == n0, pg.evaluate("Tabs.list.length"))
    check("no page errors", not errs, errs)
    g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
