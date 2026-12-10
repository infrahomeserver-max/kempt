"""Kempt's own window on Linux: started with a browser profile of its own and --class=Kempt (so the dock shows Kempt's icon, not the
browser's, even with your browser already open), and a kempt.desktop with StartupWMClass=Kempt is written when none exists; an
existing one is left alone. Uses a fake google-chrome that only writes down how it was started."""
import signal, os, sys, subprocess, tempfile, time, json
BIN = os.environ.get("KEMPT_BIN") or os.path.join(os.path.dirname(__file__), "..", "target", "release", "kempt")
if not sys.platform.startswith("linux"):
    print("  SKIP  Linux only"); sys.exit(0)
ok = True
def check(n, c, extra=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + (f"  {str(extra)[:400]}" if extra and not c else "")); ok &= bool(c)
def run_once(data_home, sysdirs, box=None):
    cfg = tempfile.mkdtemp(); fake = tempfile.mkdtemp(); log = os.path.join(fake, "args.json")
    open(os.path.join(fake, "google-chrome"), "w").write(f"#!/usr/bin/env python3\nimport sys, json\njson.dump(sys.argv[1:], open({log!r}, 'w'))\n")
    os.chmod(os.path.join(fake, "google-chrome"), 0o755)
    json.dump({"browser": "chrome", **({"winBox": box} if box else {})}, open(os.path.join(cfg, "state.json"), "w"))
    env = dict(os.environ, KEMPT_CONFIG_DIR=cfg, PATH=fake + ":/usr/bin:/bin", XDG_DATA_HOME=data_home, XDG_DATA_DIRS=sysdirs, DISPLAY=":97")
    env.pop("BROWSER", None)
    p = subprocess.Popen([BIN, "gui"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    for _ in range(100):
        if os.path.exists(log): break
        time.sleep(0.1)
    # stop it and anything it started (it has its own process group), so nothing is left running for the next test
    time.sleep(0.3)
    try: os.killpg(p.pid, signal.SIGKILL)
    except ProcessLookupError: pass
    p.wait()
    return cfg, (json.load(open(log)) if os.path.exists(log) else None)
dh = tempfile.mkdtemp()
cfg, args = run_once(dh, tempfile.mkdtemp())
check("the window is opened as an app window", args and any(a.startswith("--app=http://127.0.0.1:") for a in args), args)
check("with a browser profile of Kempt's own", args and f"--user-data-dir={os.path.join(cfg, 'app-browser')}" in args, args)
check("and --class=Kempt, for Kempt's icon in the dock", args and "--class=Kempt" in args, args)
desk = os.path.join(dh, "applications", "kempt.desktop")
txt = open(desk).read() if os.path.exists(desk) else ""
check("a kempt.desktop is written when there is none", "StartupWMClass=Kempt" in txt and "Exec=" in txt and " gui %f" in txt, txt)
icon = next((l[5:] for l in txt.splitlines() if l.startswith("Icon=")), "")
check("with Kempt's icon next to it", icon and os.path.exists(icon) and open(icon, "rb").read(8) == b"\x89PNG\r\n\x1a\n", icon)
# an installed one (system or user) is left alone
sysd = tempfile.mkdtemp(); os.makedirs(os.path.join(sysd, "applications")); open(os.path.join(sysd, "applications", "kempt.desktop"), "w").write("[Desktop Entry]\nName=Kempt\n")
dh2 = tempfile.mkdtemp(); run_once(dh2, sysd)
check("an installed kempt.desktop is left alone (none added)", not os.path.exists(os.path.join(dh2, "applications", "kempt.desktop")))
# the window comes back where it was (the browser cannot remember: Kempt's address changes every run)
_, args = run_once(tempfile.mkdtemp(), tempfile.mkdtemp(), {"x": 1940, "y": 60, "w": 1200, "h": 800})
check("last size and place are given to the window", args and "--window-size=1200,800" in args and "--window-position=1940,60" in args, args)
_, args = run_once(tempfile.mkdtemp(), tempfile.mkdtemp(), {"max": True})
check("a maximized window comes back maximized", args and "--start-maximized" in args, args)
_, args = run_once(tempfile.mkdtemp(), tempfile.mkdtemp(), {"x": 0, "y": 0, "w": 50, "h": 20})
check("a nonsense size is not used", args and not any(a.startswith("--window-") for a in args), args)
print("\n%s" % ("all passed" if ok else "FAILED")); sys.exit(0 if ok else 1)
