"""Restarting Kempt while its tab is open, and clicking Kempt in the Apps menu afterwards, never leaves a second Kempt tab
(real Chrome on Xvfb + openbox + wmctrl + xdotool; skipped when those are missing)."""
import os, sys, shutil, subprocess, tempfile, time, json, urllib.request
sys.path.insert(0, os.path.dirname(__file__))
chrome = shutil.which("google-chrome") or shutil.which("chromium") or shutil.which("chromium-browser")
if sys.platform != "linux" or not chrome or not all(shutil.which(x) for x in ("Xvfb", "openbox", "wmctrl", "xdotool")):
    print("  SKIP  needs Linux with Chrome, Xvfb, openbox, wmctrl and xdotool"); sys.exit(0)
BIN = os.environ.get("KEMPT_BIN") or os.path.join(os.path.dirname(__file__), "..", "target", "release", "kempt")
ok = True
def chk(n, c):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n); ok &= bool(c)
d = tempfile.mkdtemp(); cfg = os.path.join(d, "cfg"); os.makedirs(cfg)
wrap = os.path.join(d, "browser"); port = 9347
open(wrap, "w").write('#!/bin/sh\nexec %s --no-sandbox --user-data-dir=%s/prof --no-first-run --disable-gpu --remote-debugging-port=%d "$@"\n' % (chrome, d, port)); os.chmod(wrap, 0o755)
disp = ":95"; env = dict(os.environ, DISPLAY=disp, KEMPT_CONFIG_DIR=cfg, BROWSER=wrap, PATH=d + ":" + os.environ["PATH"])
env.pop("KEMPT_RAISE", None)
def pages():
    return [x for x in json.load(urllib.request.urlopen("http://127.0.0.1:%d/json" % port)) if x["type"] == "page"]
def kempts(): return [p for p in pages() if p["url"].startswith("http://127.0.0.1:") and "?t=" in p["url"]]
def click():
    subprocess.run([BIN, "gui"], env=env, capture_output=True, timeout=30); time.sleep(2.5)
procs = []
xv = subprocess.Popen(["Xvfb", disp, "-screen", "0", "1280x800x24"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); time.sleep(1.5)
wm = subprocess.Popen(["openbox"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); time.sleep(1)
try:
    srv = subprocess.Popen([BIN, "gui"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); time.sleep(7)
    chk("one Kempt tab after the first start", len(kempts()) == 1)
    urllib.request.urlopen(urllib.request.Request("http://127.0.0.1:%d/json/new?https://example.com/" % port, method="PUT")); time.sleep(2)
    # restart Kempt while the tab is open: the tab reconnects by itself, no second tab is opened
    srv.terminate(); srv.wait(); time.sleep(1.5)
    srv = subprocess.Popen([BIN, "gui"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); time.sleep(9)
    chk("still one Kempt tab after a restart (%d)" % len(kempts()), len(kempts()) == 1)
    for i in range(3):   # the other tab is in front each time; Kempt is clicked in the Apps menu
        ex = [p for p in pages() if "example.com" in p["url"]][0]
        urllib.request.urlopen("http://127.0.0.1:%d/json/activate/%s" % (port, ex["id"])); time.sleep(2)
        click()
    chk("still one Kempt tab after three Apps-menu clicks (%d)" % len(kempts()), len(kempts()) == 1)
    for i in range(3): click()   # clicks in quick succession while Kempt is in front
    chk("still one Kempt tab after more clicks (%d)" % len(kempts()), len(kempts()) == 1)
    srv.terminate()
finally:
    subprocess.run(["pkill", "-f", "remote-debugging-port=%d" % port]); wm.terminate(); xv.terminate()
sys.exit(0 if ok else 1)
