"""A second `kempt gui <file>` brings the browser window with Kempt to the front when another program covers it (X11 + wmctrl/xdotool).
Skipped when Xvfb, a window manager or wmctrl are missing."""
import os, sys, shutil, subprocess, tempfile, time
sys.path.insert(0, os.path.dirname(__file__))
if sys.platform != "linux" or not all(shutil.which(x) for x in ("Xvfb", "openbox", "wmctrl", "xterm")):
    print("  SKIP  needs Linux with Xvfb, openbox, wmctrl and xterm"); sys.exit(0)
from ui_common import *
d = tempfile.mkdtemp(); a = os.path.join(d, "a.log"); b = os.path.join(d, "b.log")
open(a, "w").write("one\n"); open(b, "w").write("two\n")
ok = True
def chk(n, c):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n); ok &= bool(c)
disp = ":97"; env = dict(os.environ, DISPLAY=disp)
xv = subprocess.Popen(["Xvfb", disp, "-screen", "0", "1280x800x24"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); time.sleep(1.5)
wm = subprocess.Popen(["openbox"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); time.sleep(1)
def active():
    return subprocess.run(["xdotool", "getactivewindow", "getwindowname"], env=env, capture_output=True, text=True).stdout.strip()
try:
    with sync_playwright() as pw:
        g = Gui([a]); br = pw.chromium.launch(headless=False, env=env, args=["--window-size=900,600"]); pg = br.new_page()
        pg.goto(g.url); pg.wait_for_selector("#tabs .tab", timeout=15000); pg.wait_for_timeout(1500)
        # another program covers the browser and has the focus
        xt = subprocess.Popen(["xterm", "-geometry", "200x60+0+0", "-fa", "monospace", "-e", "sleep", "300"], env=env); time.sleep(1.5)
        chk("another program is in front first (%s)" % active(), "Kempt" not in active())
        print(subprocess.run(["wmctrl","-lx"],env=env,capture_output=True,text=True).stdout)
        cfg = [x for x in open("/proc/%d/environ" % g.p.pid).read().split("\0") if x.startswith("KEMPT_CONFIG_DIR=")][0]
        r = subprocess.run([BIN, "gui", b], env=dict(env, KEMPT_CONFIG_DIR=cfg.split("=", 1)[1]), capture_output=True, text=True, timeout=30)
        time.sleep(1)
        chk("the file was added to the open window (%s)" % r.stdout.strip(), "added" in r.stdout)
        chk("the browser window with Kempt is now in front (%s)" % active(), "Kempt" in active())
        xt.terminate(); br.close(); g.stop()
finally:
    wm.terminate(); xv.terminate()
sys.exit(0 if ok else 1)
