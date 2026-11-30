"""Folder compare route (API level)."""
import os, sys, tempfile, time
sys.path.insert(0, os.path.dirname(__file__))
from apitools import *
check, st = make_checker()
t = tempfile.mkdtemp(); A = os.path.join(t, "A"); B = os.path.join(t, "B")
def w(root, rel, text):
    p = os.path.join(root, rel); os.makedirs(os.path.dirname(p), exist_ok=True); open(p, "w").write(text)
for root in (A, B):
    w(root, "same.txt", "hello"); w(root, "docs/readme.md", "# hi"); w(root, ".git/config", "x")
w(A, "changed.json", '{"a": 1}'); w(B, "changed.json", '{"a": 2}')
w(A, "only-a.txt", "a"); w(B, "sub/only-b.txt", "b")
s = Server()
try:
    r = s.api("dir/compare", {"left": A, "right": B})
    by = {x["p"]: x["s"] for x in r["rows"]}
    check("same files", by["same.txt"] == "same" and by["docs/readme.md"] == "same", by)
    check("different file", by["changed.json"] == "diff")
    check("one-sided files", by["only-a.txt"] == "left" and by["sub/only-b.txt"] == "right")
    check("ignored folders left out by default", not any(k.startswith(".git") for k in by), list(by))
    check("counts add up", r["counts"] == {"same": 2, "diff": 1, "left": 1, "right": 1}, r["counts"])
    r2 = s.api("dir/compare", {"left": A, "right": B, "skip": ""})
    check("empty skip list shows everything", any(x["p"] == ".git/config" for x in r2["rows"]))
    r3 = s.api("dir/compare", {"left": A + "/", "right": B, "content": False})
    check("trailing slash and quick mode work", r3["counts"]["left"] == 1)
    check("canonical roots returned", r["left"].endswith("/A") and r["right"].endswith("/B"), (r["left"], r["right"]))
    for body, want in [({}, "Choose both"), ({"left": A}, "Choose both"), ({"left": A, "right": os.path.join(t, "nope")}, "cannot open"), ({"left": A, "right": os.path.join(A, "same.txt")}, "not a folder")]:
        c, j = s.api("dir/compare", body, ok=False)
        check("error %s" % list(body.values())[-1:] , c == 400 and want in j["error"], j)
    # compare a folder with itself through a link, and a loop
    os.symlink(A, os.path.join(B, "loop"))
    r4 = s.api("dir/compare", {"left": A, "right": B})
    check("a link to a folder is not followed", any(x["p"] == "loop" and x["s"] == "right" for x in r4["rows"]))
    # many files
    for i in range(20000):
        w(A, f"many/d{i % 100}/f{i}.txt", "x" * (i % 7)); w(B, f"many/d{i % 100}/f{i}.txt", "x" * (i % 7))
    t0 = time.time(); r5 = s.api("dir/compare", {"left": A, "right": B}); dt = time.time() - t0
    check("20000 files compared (%.1fs)" % dt, r5["counts"]["same"] >= 20000 and dt < 30, r5["counts"])
    check("server still answers", s.api("startup") is not None)
finally:
    s.stop()
print(f"\n{st['p']} passed, {st['f']} failed"); sys.exit(1 if st["f"] else 0)
