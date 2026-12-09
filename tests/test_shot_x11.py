"""`kempt shot` on a real (virtual) X11 screen: the frozen screen comes up, a click takes the window under the pointer, a drag takes
an area, Escape and a right click cancel, Enter takes the whole screen. Needs Xvfb and python-xlib (pip install python-xlib)."""
import os, sys, subprocess, tempfile, time, zlib, shutil, struct
sys.path.insert(0, os.path.dirname(__file__))
BIN = os.environ.get("KEMPT_BIN") or os.path.join(os.path.dirname(__file__), "..", "target", "release", "kempt")
try:
    from Xlib import X, display as xdisplay
    from Xlib.ext import xtest
except ImportError:
    print("  SKIP  needs python-xlib (pip install python-xlib)"); sys.exit(0)
if not shutil.which("Xvfb"):
    print("  SKIP  needs Xvfb"); sys.exit(0)

ok = True
def check(n, c, extra=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + (f"  {extra}" if extra and not c else "")); ok &= bool(c)

def png(path):
    """(width, height, rgba bytes) of a PNG made by Kempt (filter 2 = Up, or 0)"""
    b = open(path, "rb").read(); assert b[:8] == b"\x89PNG\r\n\x1a\n"
    i, w, h, idat = 8, 0, 0, b""
    while i < len(b):
        n = struct.unpack(">I", b[i:i + 4])[0]; k = b[i + 4:i + 8]; d = b[i + 8:i + 8 + n]; i += 12 + n
        if k == b"IHDR": w, h = struct.unpack(">II", d[:8])
        elif k == b"IDAT": idat += d
    raw = zlib.decompress(idat); row = w * 4; prev = bytes(row); out = bytearray()
    for y in range(h):
        f = raw[y * (row + 1)]; line = raw[y * (row + 1) + 1:(y + 1) * (row + 1)]
        cur = bytes((a + p) & 255 for a, p in zip(line, prev)) if f == 2 else line
        out += cur; prev = cur
    return w, h, bytes(out)

disp = ":%d" % (90 + os.getpid() % 9)
xv = subprocess.Popen(["Xvfb", disp, "-screen", "0", "800x600x24", "-nolisten", "tcp"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
try:
    for _ in range(50):
        try: d = xdisplay.Display(disp); break
        except Exception: time.sleep(0.1)
    scr = d.screen(); root = scr.root
    cm = scr.default_colormap
    red = cm.alloc_color(0xffff, 0, 0).pixel
    # a red "application window" at 100,80 (300 x 200)
    w = root.create_window(100, 80, 300, 200, 0, scr.root_depth, X.InputOutput, X.CopyFromParent, background_pixel=red)
    w.map(); d.sync(); time.sleep(0.3)
    env = dict(os.environ, DISPLAY=disp, XDG_SESSION_TYPE="x11")
    out = os.path.join(tempfile.mkdtemp(), "s.png")

    alive = []
    def run(actions):
        alive.clear()
        if os.path.exists(out): os.remove(out)
        p = subprocess.Popen([BIN, "shot", "--out", out], env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        time.sleep(1.2)   # the frozen screen is up and holds the mouse
        for a in actions:
            if a[0] == "move": xtest.fake_input(d, X.MotionNotify, x=a[1], y=a[2])
            elif a[0] == "down": xtest.fake_input(d, X.ButtonPress, a[1])
            elif a[0] == "up": xtest.fake_input(d, X.ButtonRelease, a[1])
            elif a[0] == "key":
                kc = d.keysym_to_keycode(a[1]); xtest.fake_input(d, X.KeyPress, kc); xtest.fake_input(d, X.KeyRelease, kc)
            elif a[0] == "shiftkey":
                sk = d.keysym_to_keycode(0xffe1); kc = d.keysym_to_keycode(a[1])
                xtest.fake_input(d, X.KeyPress, sk); xtest.fake_input(d, X.KeyPress, kc); xtest.fake_input(d, X.KeyRelease, kc); xtest.fake_input(d, X.KeyRelease, sk)
            elif a[0] == "probe": alive.append(p.poll() is None and not os.path.exists(out))
            d.sync(); time.sleep(0.15)
        try: so, se = p.communicate(timeout=15)
        except subprocess.TimeoutExpired: p.kill(); return None, b"timeout"
        return p.returncode, so + se

    # 1. a click takes the window under the pointer
    rc, o = run([("move", 200, 150), ("move", 210, 160), ("down", 1), ("up", 1)])
    check("click on a window: saved", rc == 0 and os.path.exists(out), (rc, o))
    if os.path.exists(out):
        W, H, px = png(out)
        check("click on a window: exactly that window (300 x 200)", (W, H) == (300, 200), (W, H))
        mid = ((H // 2) * W + W // 2) * 4
        check("the window comes out red (not dimmed)", px[mid:mid + 3] == b"\xff\x00\x00", px[mid:mid + 4])
    # 2. a drag marks an area that stays for adjusting; Enter takes it
    drag = [("move", 10, 20), ("down", 1), ("move", 30, 30), ("move", 60, 50), ("up", 1)]
    rc, o = run(drag + [("probe",), ("key", 0xff0d)])
    check("drag: the area waits to be adjusted (nothing taken yet)", alive == [True], alive)
    check("drag, then Enter: saved", rc == 0 and os.path.exists(out), (rc, o))
    if os.path.exists(out):
        W, H, px = png(out); check("drag: the dragged area (51 x 31)", (W, H) == (51, 31), (W, H))
    size = lambda: png(out)[:2] if os.path.exists(out) else None
    # 2b. resize at the bottom-right corner, then Enter
    run(drag + [("move", 60, 50), ("down", 1), ("move", 70, 60), ("move", 80, 70), ("up", 1), ("key", 0xff0d)])
    check("dragging the corner handle makes it bigger (71 x 51)", size() == (71, 51), size())
    # 2c. resize at the left side only
    run(drag + [("move", 10, 35), ("down", 1), ("move", 5, 35), ("move", 0, 40), ("up", 1), ("key", 0xff0d)])
    check("dragging the left side changes only the width (61 x 31)", size() == (61, 31), size())
    # 2d. drag inside moves it (onto the red window): same size, red inside
    run(drag + [("move", 35, 35), ("down", 1), ("move", 100, 100), ("move", 185, 135), ("up", 1), ("key", 0xff0d)])
    if os.path.exists(out):
        W, H, px = png(out); mid = ((H // 2) * W + W // 2) * 4
        check("dragging inside moves it, same size (51 x 31)", (W, H) == (51, 31), (W, H))
        check("and takes what is under it now (red)", px[mid:mid + 3] == b"\xff\x00\x00", px[mid:mid + 4])
    else: check("dragging inside moves it", False, "no file")
    # 2e. arrow keys: Shift+Right three times makes it 3 px wider
    run(drag + [("shiftkey", 0xff53), ("shiftkey", 0xff53), ("shiftkey", 0xff53), ("key", 0xff0d)])
    check("Shift+arrow resizes by a pixel (54 x 31)", size() == (54, 31), size())
    # 2f. a double click inside takes it
    rc, o = run(drag + [("move", 30, 30), ("down", 1), ("up", 1), ("down", 1), ("up", 1)])
    check("a double click inside takes it", size() == (51, 31), (size(), rc, o))
    # 2g. Escape with an area: nothing
    rc, o = run(drag + [("key", 0xff1b)])
    check("Escape with an area marked: nothing saved", rc == 0 and not os.path.exists(out), (rc, o))
    # 2h. a click away drops the area; then a click on the window takes the window
    rc, o = run(drag + [("move", 600, 500), ("down", 1), ("up", 1), ("probe",), ("move", 210, 160), ("move", 200, 150), ("down", 1), ("up", 1)])
    check("a click away drops the area, then a click takes a window (300 x 200)", alive == [True] and size() == (300, 200), (alive, size()))
    # 3. a drag across the red window's edge keeps both parts, full brightness
    rc, o = run([("move", 90, 70), ("down", 1), ("move", 120, 100), ("move", 130, 110), ("up", 1), ("key", 0xff0d)])
    if os.path.exists(out):
        W, H, px = png(out); last = ((H - 1) * W + (W - 1)) * 4
        check("drag over the window: its corner is red", px[last:last + 3] == b"\xff\x00\x00", px[last:last + 4])
    # 4. Escape cancels: nothing saved, no error
    rc, o = run([("move", 300, 300), ("key", 0xff1b)])
    check("Escape cancels without a file", rc == 0 and not os.path.exists(out), (rc, o))
    # 5. a right click cancels
    rc, o = run([("move", 300, 300), ("down", 3), ("up", 3)])
    check("right click cancels", rc == 0 and not os.path.exists(out), (rc, o))
    # 6. Enter takes the whole screen
    rc, o = run([("key", 0xff0d)])
    if os.path.exists(out):
        W, H, px = png(out); check("Enter: the whole screen (800 x 600)", (W, H) == (800, 600), (W, H))
    else: check("Enter: the whole screen", False, (rc, o))
    # 7. the screen is left as it was (the frozen copy is gone)
    img = root.get_image(0, 0, 800, 600, X.ZPixmap, 0xffffffff)
    a = img.data[(150 * 800 + 200) * 4:(150 * 800 + 200) * 4 + 3]
    check("afterwards the real screen shows again (red window, not dimmed)", bytes(a)[::-1] == b"\xff\x00\x00", bytes(a))
    # 8. Wayland: says so instead of a black picture
    r = subprocess.run([BIN, "shot", "--out", out], env=dict(env, XDG_SESSION_TYPE="wayland"), capture_output=True, text=True, timeout=10)
    check("Wayland: a clear message, exit 1", r.returncode == 1 and "Wayland" in r.stderr, (r.returncode, r.stderr))
    # 9. inside Kempt: the camera button and `kempt shot` (tray, Print key) both end in the picture editor
    try:
        from playwright.sync_api import sync_playwright
        from ui_common import Gui
    except ImportError:
        print("  SKIP  the window part needs playwright")
    else:
        os.environ.update(DISPLAY=disp, XDG_SESSION_TYPE="x11", KEMPT_SHOT_FULL="1", KEMPT_CONFIG_DIR=tempfile.mkdtemp())
        g = Gui([])
        try:
            with sync_playwright() as pw:
                br = pw.chromium.launch(); pg = br.new_page(viewport={"width": 1300, "height": 800}); errs = []
                pg.on("pageerror", lambda e: errs.append(str(e)))
                pg.goto(g.url); pg.wait_for_timeout(1500)
                pg.keyboard.press("Alt+Shift+S"); pg.wait_for_selector(".shot .si", timeout=15000)
                check("Alt+Shift+S: Kempt's own capture opens in the editor (800 x 600)", "800 × 600" in pg.inner_text(".shot .si"), pg.inner_text(".shot .si"))
                n = pg.locator("#tabs .tab").count()
                r = subprocess.run([BIN, "shot"], env=dict(os.environ), capture_output=True, text=True, timeout=30)
                for _ in range(60):
                    if pg.locator("#tabs .tab").count() > n: break
                    pg.wait_for_timeout(250)
                check("`kempt shot` hands the picture to the open window", pg.locator("#tabs .tab").count() == n + 1, (r.returncode, r.stderr[-300:]))
                check("no page errors", not errs, errs)
                br.close()
        finally:
            g.p.kill()
finally:
    xv.kill()
print("\n%s" % ("all passed" if ok else "FAILED")); sys.exit(0 if ok else 1)
