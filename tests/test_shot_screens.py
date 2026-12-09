"""Screenshots with two screens (monitors), on a virtual X11 display split in two with RandR: `kempt shot --list-screens`,
`--screen N|all`, and in the frozen screen Enter (the screen under the mouse), 1/2 (that screen), A (all screens) and a click on the
bare desktop (that screen). Needs Xvfb and python-xlib (pip install python-xlib)."""
import os, sys, subprocess, tempfile, time, shutil
sys.path.insert(0, os.path.dirname(__file__))
BIN = os.environ.get("KEMPT_BIN") or os.path.join(os.path.dirname(__file__), "..", "target", "release", "kempt")
try:
    from Xlib import X, display as xdisplay
    from Xlib.ext import xtest, randr
except ImportError:
    print("  SKIP  needs python-xlib (pip install python-xlib)"); sys.exit(0)
if not shutil.which("Xvfb"):
    print("  SKIP  needs Xvfb"); sys.exit(0)
import zlib, struct
def png(path):
    """(width, height, rgba bytes) of a PNG made by Kempt (filter 2 = Up, or 0)"""
    b = open(path, "rb").read(); i, w, h, idat = 8, 0, 0, b""
    while i < len(b):
        n = struct.unpack(">I", b[i:i + 4])[0]; k = b[i + 4:i + 8]; dd = b[i + 8:i + 8 + n]; i += 12 + n
        if k == b"IHDR": w, h = struct.unpack(">II", dd[:8])
        elif k == b"IDAT": idat += dd
    raw = zlib.decompress(idat); row = w * 4; prev = bytes(row); out = bytearray()
    for y in range(h):
        f = raw[y * (row + 1)]; line = raw[y * (row + 1) + 1:(y + 1) * (row + 1)]
        cur = bytes((a + q) & 255 for a, q in zip(line, prev)) if f == 2 else line
        out += cur; prev = cur
    return w, h, bytes(out)

ok = True
def check(n, c, extra=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + (f"  {extra}" if extra and not c else "")); ok &= bool(c)

from Xlib.protocol import rq
class SetMon(rq.Request):
    """RandR SetMonitor with no CRTCs (python-xlib's own set_monitor cannot pack its request)"""
    _request = rq.Struct(rq.Card8("opcode"), rq.Opcode(43), rq.RequestLength(), rq.Window("window"), rq.Card32("name"), rq.Bool("primary"),
                         rq.Bool("automatic"), rq.Card16("ncrtcs"), rq.Int16("x"), rq.Int16("y"), rq.Card16("w"), rq.Card16("h"), rq.Card32("mmw"), rq.Card32("mmh"))

disp = ":%d" % (70 + os.getpid() % 9)
xv = subprocess.Popen(["Xvfb", disp, "-screen", "0", "1200x600x24", "-nolisten", "tcp"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
try:
    for _ in range(50):
        try: d = xdisplay.Display(disp); break
        except Exception: time.sleep(0.1)
    scr = d.screen(); root = scr.root; cm = scr.default_colormap
    # two screens side by side: blue on the left (600 wide), green on the right (600 wide)
    for name, x, primary in (("LEFT", 0, 1), ("RIGHT", 600, 0)):
        SetMon(display=d.display, opcode=d.display.get_extension_major(randr.extname), window=root, name=d.intern_atom(name), primary=primary,
               automatic=0, ncrtcs=0, x=x, y=0, w=600, h=600, mmw=160, mmh=160)
    # as the desktop background, so the X server paints it back after the frozen screen closes
    bg = root.create_pixmap(1200, 600, scr.root_depth)
    for x, rgb in ((0, (0, 0, 0xffff)), (600, (0, 0xffff, 0))):
        gc = bg.create_gc(foreground=cm.alloc_color(*rgb).pixel); bg.fill_rectangle(gc, x, 0, 600, 600)
    root.change_attributes(background_pixmap=bg); root.clear_area(0, 0, 1200, 600)
    d.sync(); time.sleep(0.3)
    env = dict(os.environ, DISPLAY=disp, XDG_SESSION_TYPE="x11", KEMPT_CONFIG_DIR=tempfile.mkdtemp())
    out = os.path.join(tempfile.mkdtemp(), "s.png")

    def colour(path):
        w, h, px = png(path); i = ((h // 2) * w + w // 2) * 4
        return w, h, tuple(px[i:i + 3])

    r = subprocess.run([BIN, "shot", "--list-screens"], env=env, capture_output=True, text=True, timeout=20)
    check("--list-screens lists both, left to right", r.stdout.strip().splitlines() == ["1: 600 x 600 at 0,0  (primary)", "2: 600 x 600 at 600,0"], r.stdout + r.stderr)
    r = subprocess.run([BIN, "shot", "--screen", "2", "--out", out], env=env, capture_output=True, text=True, timeout=20)
    check("--screen 2 takes the right screen at once", r.returncode == 0 and colour(out) == (600, 600, (0, 255, 0)), (r.returncode, r.stderr, os.path.exists(out) and colour(out)))
    r = subprocess.run([BIN, "shot", "--screen", "all", "--out", out], env=env, capture_output=True, text=True, timeout=20)
    check("--screen all takes both", r.returncode == 0 and colour(out)[:2] == (1200, 600), r.stderr)
    os.remove(out)
    r = subprocess.run([BIN, "shot", "--screen", "3", "--out", out], env=env, capture_output=True, text=True, timeout=20)
    check("--screen 3 says there are only 2", r.returncode != 0 and "no screen 3" in r.stderr and "has 2" in r.stderr and not os.path.exists(out), (r.returncode, r.stderr))
    lg = open(os.path.join(env["KEMPT_CONFIG_DIR"], "launch.log")).read() if os.path.exists(os.path.join(env["KEMPT_CONFIG_DIR"], "launch.log")) else ""
    check("the problem is also in the launch log (a shortcut has no terminal)", "kempt screenshot:" in lg and "no screen 3" in lg, lg[-300:])
    r = subprocess.run([BIN, "shot", "--screen", "x"], env=env, capture_output=True, text=True, timeout=20)
    check("--screen x is refused with a hint", r.returncode == 2 and "'all'" in r.stderr, r.stderr)

    def run(actions):
        if os.path.exists(out): os.remove(out)
        p = subprocess.Popen([BIN, "shot", "--out", out], env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        time.sleep(1.2)
        for a in actions:
            if a[0] == "move": xtest.fake_input(d, X.MotionNotify, x=a[1], y=a[2])
            elif a[0] == "click": xtest.fake_input(d, X.ButtonPress, 1); d.sync(); xtest.fake_input(d, X.ButtonRelease, 1)
            elif a[0] == "key":
                kc = d.keysym_to_keycode(a[1]); xtest.fake_input(d, X.KeyPress, kc); xtest.fake_input(d, X.KeyRelease, kc)
            d.sync(); time.sleep(0.15)
        try: p.communicate(timeout=15)
        except subprocess.TimeoutExpired: p.kill(); return None
        return colour(out) if os.path.exists(out) else None

    from Xlib import XK
    check("Enter takes the screen under the mouse (right)", run([("move", 900, 300), ("key", XK.XK_Return)]) == (600, 600, (0, 255, 0)))
    _r = run([("move", 100, 300), ("key", XK.XK_Return)]); check("Enter on the left screen takes the left one", _r == (600, 600, (0, 0, 255)), _r)
    check("1 takes screen 1 wherever the mouse is", run([("move", 900, 300), ("key", XK.XK_1)]) == (600, 600, (0, 0, 255)))
    check("2 takes screen 2", run([("move", 100, 300), ("key", XK.XK_2)]) == (600, 600, (0, 255, 0)))
    check("A takes all screens", (run([("key", XK.XK_a)]) or (0,))[:2] == (1200, 600))
    check("a click on the bare desktop takes that screen", run([("move", 950, 200), ("click",)]) == (600, 600, (0, 255, 0)))
finally:
    xv.kill()
print("\n%s" % ("all passed" if ok else "FAILED")); sys.exit(0 if ok else 1)
