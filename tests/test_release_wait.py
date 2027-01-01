"""scripts/release.sh --resume when the connection to GitHub drops: it asks again, and never says "released" without an answer. Uses a throwaway repository and a stand-in gh."""
import os, shutil, subprocess, sys, tempfile
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[-700:]}")
def run(answers, gh=True, ci=None, signed=True):
    """answers: what GitHub says each time the script asks for the Release run (the last one repeats): x = no answer"""
    d = tempfile.mkdtemp(); r = d + "/r"; b = d + "/bin"; os.makedirs(r + "/scripts"); os.makedirs(b)
    for f in ("release.sh", "ui.sh", "check-changelog.py"): shutil.copy(f"{ROOT}/scripts/{f}", r + "/scripts/" + f)
    open(r + "/Cargo.toml", "w").write('[package]\nname = "kempt"\nversion = "9.9.9"\n'); open(d + "/n", "w").write("0"); open(d + "/a", "w").write(" ".join(answers))
    G = lambda *a: subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *a], cwd=r, check=True, capture_output=True)
    subprocess.run(["git", "init", "-q", "--bare", "-b", "main", d + "/o.git"], check=True); G("init", "-q", "-b", "main"); G("add", "-A"); G("commit", "-qm", "Release 9.9.9"); G("remote", "add", "origin", d + "/o.git"); G("push", "-q", "origin", "main")
    if ci is None: G("tag", "v9.9.9"); G("push", "-q", "origin", "v9.9.9")
    open(d + "/c", "w").write(" ".join(ci or ["ok"])); open(d + "/cn", "w").write("0")
    open(b + "/sleep", "w").write("#!/bin/sh\nexit 0\n"); open(b + "/cargo-audit", "w").write("#!/bin/sh\nexit 0\n"); open(b + "/cargo", "w").write("#!/bin/sh\nexit 0\n")
    if gh:
        open(b + "/gh", "w").write(f'''#!{sys.executable}
import sys
a = sys.argv[1:]
if a[:2] == ["auth", "status"]: sys.exit({0 if signed else 1})
if a[:2] == ["run", "rerun"]: open({d!r} + "/reruns", "a").write("x"); sys.exit(0)
if a[:2] == ["run", "view"]: print('{{"jobs": [{{"name": "macos-arm64", "status": "completed", "conclusion": "%s", "steps": [%s]}}]}}' % (("failure", '{{"conclusion": "failure", "status": "completed"}}') if "BAD" in open({d!r} + "/a").read() else ("cancelled", ""))); sys.exit(0)
if "--workflow" in a:
    n = int(open({d!r} + "/n").read()); w = open({d!r} + "/a").read().split(); open({d!r} + "/n", "w").write(str(n + 1)); s = w[min(n, len(w) - 1)]
    if s == "x": sys.exit(1)
    print({{"none": "[]", "run": '[{{"databaseId": 1, "status": "in_progress", "conclusion": ""}}]', "ok": '[{{"databaseId": 1, "status": "completed", "conclusion": "success"}}]'}}.get(s, '[{{"databaseId": 1, "status": "completed", "conclusion": "failure"}}]')); sys.exit(0)
if "workflowName,status,conclusion" in a:
    n = int(open({d!r} + "/cn").read()); w = open({d!r} + "/c").read().split(); open({d!r} + "/cn", "w").write(str(n + 1)); s = w[min(n, len(w) - 1)]
    if s == "x": sys.exit(1)
    st, co = ("in_progress", "") if s == "run" else ("completed", "success"); print('[' + ", ".join('{{"workflowName": "%s", "status": "%s", "conclusion": "%s"}}' % (k, st, co) for k in ("CI", "Security audit")) + ']'); sys.exit(0)
print("[]")
''')
    for f in os.listdir(b): os.chmod(b + "/" + f, 0o755)
    path = b + ":" + os.environ["PATH"]
    if not gh:   # a PATH without any gh
        for t in ("bash", "git", "python3", "grep", "sed", "cut", "dirname", "tr", "tail", "head", "date", "mktemp", "cat", "tput", "pkill", "mkdir", "stty", "env", "basename", "wc", "rm"):
            if shutil.which(t) and not os.path.exists(b + "/" + t): os.symlink(shutil.which(t), b + "/" + t)
        path = b
    p = subprocess.run(["bash", "scripts/release.sh", "--resume"], cwd=r, env=dict(os.environ, PATH=path, HOME=d, GH_REPO="a/b"), capture_output=True, text=True, timeout=240, stdin=subprocess.DEVNULL)
    return p.returncode, p.stdout + p.stderr, int(open(d + "/n").read()), os.path.exists(d + "/reruns")
rc, o, n, _ = run(["run", "ok"]); check("a normal release ends with 'is released'", rc == 0 and "v9.9.9 is released" in o, (rc, o))
rc, o, n, _ = run(["run", "x", "x", "x", "run", "ok"]); check("the connection drops for a minute: it goes on and then says released", rc == 0 and "is released" in o and n == 6 and o.count("no answer from GitHub; still trying") == 1, (rc, n, o))
rc, o, n, _ = run(["run", "x", "run", "x", "ok"]); check("two drops in one release are fine too", rc == 0 and "is released" in o, (rc, o))
rc, o, n, _ = run(["run", "x"]); check("no connection for half an hour: it stops and does NOT say released", rc != 0 and "is released" not in o and "could not find out whether v9.9.9 was published" in o and "--resume" in o and n > 80, (rc, n, o))
rc, o, n, rr = run(["run", "x", "fail", "run", "ok"]); check("a job that got no machine is still rerun", rc == 0 and rr and "is released" in o, (rc, rr, o))
rc, o, n, rr = run(["BAD"]); check("a real build failure still stops, without a rerun", rc != 0 and not rr and "failed to build" in o and "is released" not in o, (rc, rr, o))
rc, o, n, _ = run(["ok"], gh=False); check("without the gh program: it says so at once, not 'released'", rc != 0 and "is released" not in o and "could not find out" in o, (rc, o))
rc, o, n, _ = run(["ok"], signed=False); check("gh is not signed in: three tries, then it says what to do", rc != 0 and "is released" not in o and "could not find out" in o, (rc, o))
rc, o, n, _ = run(["run", "ok"], ci=["run", "x", "x", "run", "ok"]); check("the connection drops while waiting for CI: it goes on, tags and releases, without asking anything", rc == 0 and "CI and Security audit are green" in o and "tagged" in o and "v9.9.9 is released" in o, (rc, o))
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
