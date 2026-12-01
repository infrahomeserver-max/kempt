"""A double-click must not make two files or dismiss the 'Unsaved changes' question the instant it appears."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
ok = True
def chk(n, c):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n); ok &= bool(c)
cfg = tempfile.mkdtemp(); os.environ["KEMPT_CONFIG_DIR"] = cfg
open(os.path.join(cfg, "state.json"), "w").write('{"readonly": false}')
with sync_playwright() as pw:
    g = Gui(); br = pw.chromium.launch(); pg = br.new_page(viewport={"width": 1280, "height": 800})
    pg.goto(g.url); pg.wait_for_selector("#btn-new", timeout=15000); pg.wait_for_timeout(800)
    n = lambda: pg.locator("#tabs .tab").count()
    pg.dblclick("#btn-new"); pg.wait_for_timeout(1200)
    chk("a double-click on New makes one file (%d tabs)" % n(), n() == 1)
    pg.click("#btn-new"); pg.wait_for_timeout(1200)
    chk("a later click makes the next file (%d tabs)" % n(), n() == 2)
    pg.keyboard.down("Alt"); [pg.keyboard.down("n") for _ in range(6)]; pg.keyboard.up("n"); pg.keyboard.up("Alt"); pg.wait_for_timeout(1500)
    chk("a held Alt+N makes one file (%d tabs)" % n(), n() == 3)
    # make the active tab dirty, then double-click its close button
    pg.click("#main .show .cm-content, #main .show textarea, #main .show [contenteditable]", timeout=3000) if pg.locator("#main .show .cm-content, #main .show textarea, #main .show [contenteditable]").count() else None
    pg.keyboard.type("hello"); pg.wait_for_timeout(500)
    x = pg.locator("#tabs .tab.active .x")
    x.dblclick(); pg.wait_for_timeout(250)
    chk("the question is still there after a double-click on the tab's x", pg.locator("#modals .modal").count() == 1)
    pg.wait_for_timeout(600)
    pg.mouse.click(5, 400); pg.wait_for_timeout(300)   # a real click on the backdrop later still dismisses it
    chk("a later click outside closes the question", pg.locator("#modals .modal").count() == 0 and n() == 3)
    br.close(); g.stop()
sys.exit(0 if ok else 1)
