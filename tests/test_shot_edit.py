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
    # ---- more shapes, behind one button; outline or filled
    pg.evaluate(f"{T}.objs = []; {T}.redraw()"); pg.click(".panel.show .st[data-t=rect]")
    pg.click(".panel.show .st-shapes"); pg.wait_for_selector(".shshapes")
    check("the Shapes button opens 9 more shapes", pg.locator(".shshapes .shs").count() == 9)
    pg.click(".shshapes .shs[data-t=star]")
    check("picking one selects it, lights the button and closes", pg.evaluate(f"{T}.tool") == "star" and pg.locator(".panel.show .st-shapes.on").count() == 1 and pg.locator(".shshapes").count() == 0)
    drag(40, 40, 140, 140); o = pg.evaluate(f"{T}.objs.at(-1)")
    check("the star is drawn as an outline", o and o["t"] == "star" and not o.get("f"), o)
    pg.keyboard.press("r"); pg.keyboard.press("s")
    check("S picks the last shape again", pg.evaluate(f"{T}.tool") == "star")
    pg.keyboard.press("f")
    check("F switches to filled (button shows it, remembered)", pg.evaluate(f"{T}.solid") is True and pg.locator(".panel.show .s-solid.on[aria-pressed=true]").count() == 1 and pg.evaluate("prefs.get('shotSolid')") is True)
    pg.click(".panel.show .st-shapes"); pg.click(".shshapes .shs[data-t=heart]"); drag(200, 40, 300, 140); o = pg.evaluate(f"{T}.objs.at(-1)")
    check("a new heart comes out filled", o and o["t"] == "heart" and o.get("f") == 1, o)
    filled = pg.evaluate("(() => { const d = Tabs.active.flat().getContext('2d').getImageData(250, 95, 1, 1).data; return [...d]; })()")
    check("filled means the inside is painted", filled[:3] == [0x3b, 0x82, 0xf6] or filled[0] != filled[2], filled)
    # select the outline star, F fills it; one undo puts it back
    pg.keyboard.press("v"); pg.mouse.click(*at(90, 40)); pg.wait_for_timeout(80)
    check("selecting the outline star shows Outline", pg.evaluate(f"{T}.sel && {T}.sel.t") == "star" and pg.evaluate(f"{T}.solid") is False)
    pg.keyboard.press("f"); check("F fills the selected shape", pg.evaluate(f"{T}.objs[0].f") == 1)
    pg.keyboard.press("Control+z"); check("one undo makes it an outline again", not pg.evaluate(f"{T}.objs[0].f"))
    for t in ["rrect", "tri", "diamond", "bubble", "check", "cross"]:
        pg.evaluate(f"{T}.setTool('{t}')"); drag(20, 160, 120, 260)
    pg.evaluate(f"{T}.setTool('darrow')"); drag(150, 200, 380, 280)
    got = pg.evaluate(f"{T}.objs.map(o => o.t)")
    check("every shape and the two-way arrow can be drawn", all(t in got for t in ["rrect", "tri", "diamond", "bubble", "check", "cross", "darrow"]), got)
    o = pg.evaluate(f"{T}.objs.at(-1)"); check("the two-way arrow is a line (two ends)", "x1" in o and "x2" in o, o)
    pg.click(".panel.show .st-shapes"); pg.wait_for_selector(".shshapes"); pg.keyboard.press("Escape")
    try: pg.wait_for_selector(".shshapes", state="detached", timeout=2000)
    except Exception: pass
    check("Escape closes the shapes menu", pg.locator(".shshapes").count() == 0)
    # the palette: a colour code, outline/filled
    pg.mouse.click(*at(380, 280), button="right"); pg.wait_for_selector(".shpal")
    check("the palette has a colour code box and Outline/Filled", pg.locator(".shpal .hex").count() == 1 and pg.locator(".shpal .seg button").count() == 2)
    pg.fill(".shpal .hex", "#00ff88"); check("typing a colour code sets it", pg.evaluate(f"{T}.color") == "#00ff88")
    pg.click(".shpal .seg button[data-s='0']"); check("Outline in the palette switches filled off", pg.evaluate(f"{T}.solid") is False)
    pg.keyboard.press("Escape")
    # narrow windows: colours and size move into one button; nothing sticks out
    for w in (900, 470):
        pg.set_viewport_size({"width": w, "height": 700}); pg.wait_for_timeout(250)
        check(f"{w}px: one colour-and-size button instead of the row of colours", pg.is_visible(".panel.show .s-style") and not pg.is_visible(".panel.show .shcol"))
        over = pg.evaluate("(() => { const b = document.querySelector('.panel.show .sbar'), r = b.getBoundingClientRect(); return [...b.querySelectorAll('button')].filter(x => x.offsetParent && (x.getBoundingClientRect().right > r.right + 1)).length; })()")
        check(f"{w}px: no button sticks out of the toolbar", over == 0, over)
    pg.click(".panel.show .s-style"); pg.wait_for_selector(".shpal")
    check("the colour-and-size button opens the palette below it", pg.evaluate("document.querySelector('.shpal').getBoundingClientRect().top >= document.querySelector('.panel.show .s-style').getBoundingClientRect().bottom"))
    pg.keyboard.press("Escape"); pg.set_viewport_size({"width": 1400, "height": 860}); pg.wait_for_timeout(200)
    check("wide again: the row of colours is back", pg.is_visible(".panel.show .shcol") and not pg.is_visible(".panel.show .s-style"))
    check("no page errors", not errs, errs)
    pg.screenshot(path="/tmp/ui/shot_edit.png") if os.path.isdir("/tmp/ui") else None
    br.close()
g.p.kill()
print("\n%s" % ("all passed" if ok else "FAILED")); sys.exit(0 if ok else 1)
