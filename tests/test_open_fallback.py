"""When Kempt's own browser window does not load the page, the address is opened in the default browser after about 12 seconds."""
import os, subprocess, sys, tempfile, time, stat
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
if sys.platform != "linux":
    print("0 passed, 0 failed (Linux only)"); sys.exit(0)
exe = os.path.join(os.path.dirname(__file__), "..", "target", "release", "kempt")
d = tempfile.mkdtemp(); b = os.path.join(d, "bin"); os.makedirs(b); cfg = os.path.join(d, "cfg"); os.makedirs(cfg)
calls = os.path.join(d, "calls"); open(calls, "w").close()
for name in ("google-chrome", "xdg-open"):
    p = os.path.join(b, name)
    open(p, "w").write(f'#!/bin/bash\necho {name} "$@" >> {calls}\nexit 0\n'); os.chmod(p, 0o755)
env = dict(os.environ, PATH=b + os.pathsep + os.environ["PATH"], KEMPT_CONFIG_DIR=cfg, KEMPT_NO_TRAY="1")
pr = subprocess.Popen([exe, "gui"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, cwd=d)
try:
    time.sleep(5); c = open(calls).read()
    check("the own window is tried first", "google-chrome" in c and "--app=" in c, c)
    check("not yet opened in the default browser", "xdg-open" not in c, c)
    time.sleep(10); c = open(calls).read()
    check("then the default browser gets the address", "xdg-open http://127.0.0.1:" in c, c)
    log = open(os.path.join(cfg, "launch.log")).read()
    check("the launch log says why", "did not load the page" in log, log[-300:])
finally:
    pr.terminate(); pr.wait(timeout=10)
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
