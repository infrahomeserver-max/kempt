"""Open dialog: folders open with a slow, human double-click, and a click does not rebuild the list."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
d = tempfile.mkdtemp(); os.mkdir(os.path.join(d, "sub")); open(os.path.join(d, "sub", "in.json"), "w").write("{}")
ok = True
def chk(n, c):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n); ok &= bool(c)
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); pg = br.new_page()
    pg.goto(g.url); pg.wait_for_selector("#welcome")
    pg.keyboard.press("Control+o"); pg.wait_for_selector(".pick-list")
    pg.fill(".pp", d); pg.keyboard.press("Enter"); pg.wait_for_selector(".pick-item >> text=sub")
    bb = pg.locator(".pick-item >> text=sub").bounding_box(); x, y = bb["x"] + 20, bb["y"] + bb["height"] / 2
    pg.mouse.move(x, y); pg.mouse.down(); pg.mouse.up(); pg.wait_for_timeout(250)
    pg.mouse.down(click_count=2); pg.mouse.up(click_count=2); pg.wait_for_timeout(500)
    chk("slow double-click opens the folder", "in.json" in pg.inner_text(".pick-list"))
    # one click selects but keeps the same element
    pg.fill(".pp", d); pg.keyboard.press("Enter"); pg.wait_for_selector(".pick-item >> text=sub")
    pg.evaluate("document.querySelector('.pick-item').dataset.mark='1'")
    pg.click(".pick-item >> text=sub")
    chk("a click keeps the row element", pg.evaluate("document.querySelector('.pick-item').dataset.mark") == "1")
    chk("a click selects the row", pg.locator(".pick-item.sel").count() == 1)
    pg.keyboard.press("Enter"); pg.wait_for_timeout(400)
    chk("Enter opens the selected folder", "in.json" in pg.inner_text(".pick-list"))
    br.close(); g.stop()
sys.exit(0 if ok else 1)
