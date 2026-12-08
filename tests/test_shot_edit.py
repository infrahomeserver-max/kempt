""" controls in the screenshot editor: the wheel changes the size (and the selected mark), Ctrl+wheel zooms, a right
click opens the colour palette, any colour can be picked and is remembered, blur strength follows the size, circle and marker tools."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
ok = True
def check(n, c, extra=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + (f"  {str(extra)[:300]}" if extra and not c else "")); ok &= bool(c)
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); errs = []
    pg = br.new_page(viewport={"width": 1400, "height": 860}); pg.set_default_timeout(15000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(1500)
    # a 400 x 300 picture with a colour gradient (so pixelation shows as steps) opened in the editor
    pg.evaluate("""() => { const c = document.createElement('canvas'); c.width = 400; c.height = 300; const x = c.getContext('2d');
      const gr = x.createLinearGradient(0, 0, 400, 0); gr.addColorStop(0, '#ff0000'); gr.addColorStop(1, '#0000ff'); x.fillStyle = gr; x.fillRect(0, 0, 400, 300);
      Tabs.add(new ShotTab(c, 'Test')); }""")
    pg.wait_for_selector(".panel.show .scv")
    box = lambda: pg.evaluate("(() => { const r = document.querySelector('.panel.show .scv').getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; })()")
    def at(x, y):
        l, t, w, h = box(); return l + x * w / 400, t + y * h / 300
    def drag(x1, y1, x2, y2):
        pg.mouse.move(*at(x1, y1)); pg.mouse.down(); pg.mouse.move(*at((x1 + x2) / 2, (y1 + y2) / 2)); pg.mouse.move(*at(x2, y2)); pg.mouse.up(); pg.wait_for_timeout(80)
    T = "Tabs.active"
    check("size starts at 4 with a slider", pg.evaluate(f"{T}.lw") == 4 and pg.locator(".panel.show input.sw[type=range]").count() == 1)
    pg.mouse.move(*at(200, 150))
    for _ in range(3): pg.mouse.wheel(0, -100); pg.wait_for_timeout(40)
    check("wheel up makes it bigger (7)", pg.evaluate(f"{T}.lw") == 7, pg.evaluate(f"{T}.lw"))
    check("the slider and number follow", pg.input_value(".panel.show input.sw") == "7" and pg.inner_text(".panel.show .swv") == "7")
    check("a size ring shows at the pointer", pg.evaluate("!!document.querySelector('.shring.on')"))
    pg.mouse.wheel(0, 100); check("wheel down makes it smaller", pg.evaluate(f"{T}.lw") == 6)
    pg.keyboard.press("]"); pg.keyboard.press("]"); check("] still works (8)", pg.evaluate(f"{T}.lw") == 8)
    # Ctrl+wheel zooms instead
    w0 = box()[2]; pg.keyboard.down("Control"); pg.mouse.wheel(0, -100); pg.keyboard.up("Control"); pg.wait_for_timeout(80)
    check("Ctrl+wheel zooms the picture, size unchanged", box()[2] > w0 * 1.1 and pg.evaluate(f"{T}.lw") == 8, (w0, box()[2]))
    pg.click(".panel.show .s-fit"); pg.wait_for_timeout(80)
    # right click: palette
    pg.mouse.click(*at(200, 150), button="right"); pg.wait_for_selector(".shpal")
    check("right click opens the palette with 16 colours", pg.locator(".shpal .g .shc").count() == 16)
    pg.click(".shpal .shc[data-c='#3b82f6']")
    check("picking one sets the colour and closes", pg.evaluate(f"{T}.color") == "#3b82f6" and pg.locator(".shpal").count() == 0)
    pg.mouse.click(*at(200, 150), button="right"); pg.wait_for_selector(".shpal")
    pg.keyboard.press("Escape")
    try: pg.wait_for_selector(".shpal", state="detached", timeout=2000)
    except Exception: pass
    check("Escape closes the palette", pg.locator(".shpal").count() == 0,
          pg.evaluate("(() => { const a = document.activeElement; return {open: document.querySelectorAll('.shpal').length, focus: a ? a.tagName + '.' + a.className : null}; })()"))
    # any colour, remembered
    pg.evaluate("(() => { const i = document.querySelector('.panel.show .shany'); i.value = '#123456'; i.dispatchEvent(new Event('input')); i.dispatchEvent(new Event('change')); })()")
    check("any colour can be picked", pg.evaluate(f"{T}.color") == "#123456")
    check("and it is kept as a swatch", pg.locator(".panel.show .shc.cu[data-c='#123456']").count() == 1)
    pg.wait_for_timeout(600)
    check("and remembered for next time", "#123456" in pg.evaluate("prefs.get('shotColors', [])"))
    # circle tool
    pg.keyboard.press("o"); drag(40, 40, 140, 100)
    o = pg.evaluate(f"{T}.objs.at(-1)")
    check("O draws a circle / ellipse in the chosen colour and size", o and o["t"] == "ellipse" and o["c"] == "#123456" and o["lw"] == 8, o)
    # wheel on a selected mark changes that mark, and one undo puts it back
    pg.keyboard.press("v"); pg.mouse.click(*at(40, 70)); pg.wait_for_timeout(80)
    check("the circle can be selected", pg.evaluate(f"!!{T}.sel && {T}.sel.t === 'ellipse'"))
    pg.mouse.move(*at(300, 250))
    for _ in range(4): pg.mouse.wheel(0, -100); pg.wait_for_timeout(30)
    check("wheel resizes the selected mark", pg.evaluate(f"{T}.sel.lw") == 12, pg.evaluate(f"{T}.sel.lw"))
    pg.wait_for_timeout(700); pg.keyboard.press("Control+z")
    check("one undo puts the old size back", pg.evaluate(f"{T}.objs.at(-1).lw") == 8, pg.evaluate(f"{T}.objs.at(-1).lw"))
    # marker
    pg.keyboard.press("m"); drag(20, 200, 200, 200)
    o = pg.evaluate(f"{T}.objs.at(-1)"); check("M draws a see-through marker stroke", o and o["t"] == "marker", o)
    px = pg.evaluate("(() => { const c = Tabs.active.flat().getContext('2d'); return [...c.getImageData(100, 200, 1, 1).data]; })()")
    check("the marker lets the picture show through", 0 < px[0] < 255 or 0 < px[1] < 255 or 0 < px[2] < 255, px)
    # blur strength follows the size
    def blocks(lw):
        pg.evaluate(f"{T}.objs = [{{ t: 'blur', x: 200, y: 20, w: 180, h: 160, lw: {lw} }}]; {T}.redraw()")
        row = pg.evaluate("(() => { const d = Tabs.active.flat().getContext('2d').getImageData(200, 100, 180, 1).data; let n = 0; for (let i = 4; i < d.length; i += 4) if (d[i] !== d[i - 4]) n++; return n; })()")
        return row
    small, big = blocks(2), blocks(15)
    check("a bigger size gives bigger blur blocks (fewer changes across a row)", big < small, (small, big))
    check("no page errors", not errs, errs)
    pg.screenshot(path="/tmp/ui/shot_edit.png") if os.path.isdir("/tmp/ui") else None
    br.close()
g.p.kill()
print("\n%s" % ("all passed" if ok else "FAILED")); sys.exit(0 if ok else 1)
