"""A file above 16 MB: Ctrl+A then Ctrl+C copies the whole file (it used to say the viewer is limited to 16 MB)."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
cfg = tempfile.mkdtemp(); os.environ["KEMPT_CONFIG_DIR"] = cfg
d = tempfile.mkdtemp(); f = os.path.join(d, "big.xml")
row = "<wd:Item><wd:ID>d5400bafd4</wd:ID><wd:Note>some text to make the line longer</wd:Note></wd:Item>\n"
with open(f, "w") as fh:
    for _ in range(3): fh.write(row * ((11 << 20) // len(row)))
size = os.path.getsize(f)
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([f], ["--tabs"]); errs = []
    ctx = br.new_context(viewport={"width": 1400, "height": 800}); ctx.grant_permissions(["clipboard-read", "clipboard-write"])
    pg = ctx.new_page(); pg.set_default_timeout(30000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(3000)
    pg.wait_for_selector(".panel.show .vs-rows, .panel.show .row, .panel.show .ln", state="attached")
    check("file is over 16 MB", size > (16 << 20), size)
    pg.locator(".panel.show").first.click(position={"x": 300, "y": 200}); pg.keyboard.press("Control+a"); pg.wait_for_timeout(300)
    check("all lines selected status", "all" in pg.inner_text("body") and "selected" in pg.inner_text("body"))
    pg.keyboard.press("Control+c"); pg.wait_for_timeout(4000)
    body = pg.inner_text("body")
    check("no 'limited to 16 MB' message", "limited to 16 MB" not in body and "Use the text view" not in body, body[-300:])
    got = pg.evaluate("navigator.clipboard.readText().then(t => t.length)")
    check("clipboard holds the whole file", abs(got - size) < 10, (got, size))
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
