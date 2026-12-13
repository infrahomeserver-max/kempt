"""`kempt shot` with "After taking a screenshot" set to copy / save / both: the picture is copied (xclip is faked here) and/or saved,
Kempt does not open, and a notice with an Edit button is shown. Needs Xvfb."""
import os, sys, subprocess, tempfile, time, shutil, json, stat
sys.path.insert(0, os.path.dirname(__file__))
BIN = os.environ.get("KEMPT_BIN") or os.path.join(os.path.dirname(__file__), "..", "target", "release", "kempt")
if not shutil.which("Xvfb"):
    print("  SKIP  needs Xvfb"); sys.exit(0)
ok = True
def check(n, c, extra=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + (f"  {str(extra)[:300]}" if extra and not c else "")); ok &= bool(c)
tmp = tempfile.mkdtemp(); bindir = os.path.join(tmp, "bin"); os.mkdir(bindir)
def script(path, body):
    open(path, "w").write("#!/bin/sh\n" + body); os.chmod(path, os.stat(path).st_mode | stat.S_IEXEC)
clipf = os.path.join(tmp, "clip.png"); notef = os.path.join(tmp, "notice.txt")
script(os.path.join(bindir, "xclip"), f'cat > {clipf}\n')                      # stands in for the clipboard
script(os.path.join(tmp, "notify.sh"), f'printf "%s|%s|%s\\n" "$1" "$2" "$3" >> {notef}\n')   # stands in for the notice; prints nothing = Edit not clicked
disp = ":%d" % (60 + os.getpid() % 9)
xv = subprocess.Popen(["Xvfb", disp, "-screen", "0", "800x500x24", "-nolisten", "tcp"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
try:
    time.sleep(1.5)
    def run(mode, folder=""):
        cfg = tempfile.mkdtemp(); json.dump({"shotAfter": mode, "shotDir": folder}, open(os.path.join(cfg, "state.json"), "w"))
        for f in (clipf, notef):
            if os.path.exists(f): os.remove(f)
        env = dict(os.environ, DISPLAY=disp, XDG_SESSION_TYPE="x11", KEMPT_CONFIG_DIR=cfg, KEMPT_SHOT_FULL="1", KEMPT_NOTIFY_CMD=os.path.join(tmp, "notify.sh"),
                   PATH=bindir + ":" + os.environ["PATH"], HOME=tmp)
        r = subprocess.run([BIN, "shot"], env=env, capture_output=True, text=True, timeout=40)
        return r, cfg, (open(notef).read() if os.path.exists(notef) else "")
    isPng = lambda p: os.path.exists(p) and open(p, "rb").read(8) == b"\x89PNG\r\n\x1a\n"
    r, cfg, note = run("copy")
    check("copy: the picture is on the clipboard", r.returncode == 0 and isPng(clipf), (r.returncode, r.stderr))
    check("copy: a notice says so and offers Edit; Kempt did not open", note.startswith("Screenshot copied|Click Edit to change it.|edit") and not os.path.exists(os.path.join(cfg, "instance.json")), note)
    folder = os.path.join(tmp, "shots")
    r, cfg, note = run("save", folder)
    files = os.listdir(folder) if os.path.isdir(folder) else []
    check("save: a PNG is in the chosen folder, nothing on the clipboard", r.returncode == 0 and len(files) == 1 and isPng(os.path.join(folder, files[0])) and not os.path.exists(clipf), (r.stderr, files))
    check("save: the notice names the file", files and "Screenshot saved|" + os.path.join(folder, files[0]) in note, note)
    r, cfg, note = run("both", folder)
    check("both: copied and saved", r.returncode == 0 and isPng(clipf) and len(os.listdir(folder)) == 2 and note.startswith("Screenshot copied and saved|"), (r.stderr, note))
    r, cfg, note = run("save", "")
    check("save with no folder: Pictures/Screenshots in the home folder", os.path.isdir(os.path.join(tmp, "Pictures", "Screenshots")) and len(os.listdir(os.path.join(tmp, "Pictures", "Screenshots"))) == 1, r.stderr)
finally:
    xv.terminate()
print("all passed" if ok else "FAILED"); sys.exit(0 if ok else 1)
