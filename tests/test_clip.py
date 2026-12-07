"""Clipboard history: off until switched on, text only, encrypted on disk, pin/edit/delete/limit/pause/ignore, copy back.
A stand-in clipboard (a file) is used through KEMPT_CLIP_READ_CMD / KEMPT_CLIP_WRITE_CMD, so the real watcher thread runs."""
import os, sys, tempfile, time
sys.path.insert(0, os.path.dirname(__file__))
import api_common as T
from api_common import check
d = tempfile.mkdtemp(); cb = os.path.join(d, "clipboard"); out = os.path.join(d, "written"); cfg = tempfile.mkdtemp()
def put(t): open(cb, "w", encoding="utf-8").write(t)
put("before anything")
os.environ.update({"KEMPT_CLIP_READ_CMD": f"cat {cb}", "KEMPT_CLIP_WRITE_CMD": f"cat > {out}", "KEMPT_CONFIG_DIR": cfg, "KEMPT_NO_TRAY": "1"})
s = T.Server([])
def get(q=""): return s.api("clip/get", {"q": q})
def texts(q=""): return [i["text"] for i in get(q)["items"]]
def wait_for(pred, secs=8):
    t = time.time()
    while time.time() - t < secs:
        if pred(): return True
        time.sleep(0.2)
    return False
g = get()
check("off by default, nothing kept, and a clipboard tool is found", g["cfg"]["enabled"] is False and g["items"] == [] and g["tool"] == "custom", g)
put("copied while off"); time.sleep(1.6)
check("what is copied while it is off is not looked at", texts() == [])
s.api("clip/set", {"cfg": {"enabled": True}}); time.sleep(1.5)
check("switching on does not take what is already on the clipboard", texts() == [], texts())
put("hello world"); check("a new copy is kept", wait_for(lambda: texts() == ["hello world"]), texts())
put("second one"); check("newest first", wait_for(lambda: texts() == ["second one", "hello world"]), texts())
put("hello world"); check("the same text again moves up instead of repeating", wait_for(lambda: texts() == ["hello world", "second one"]), texts())
check("search finds part of a word, ignoring case", texts("SECOND") == ["second one"])
g = get(); it = g["items"][0]
check("an entry has an id, a time, a length and no pin", it["id"] and it["ts"] > 0 and it["n"] == 11 and it["pinned"] is False, it)
# ignore list
s.api("clip/set", {"cfg": {"ignore": ["secret", "  "]}})
put("my Secret token"); time.sleep(1.6); put("fine to keep")
check("a copy with an ignored word is skipped", wait_for(lambda: texts()[:1] == ["fine to keep"]) and "my Secret token" not in texts(), texts())
check("the ignore list is saved without blanks", get()["cfg"]["ignore"] == ["secret"], get()["cfg"])
# too long
put("x" * 100001); time.sleep(1.6); put("after the long one")
check("a copy over 100000 bytes is skipped, not cut", wait_for(lambda: texts()[:1] == ["after the long one"]) and not any(len(t) > 5000 for t in texts()), [len(t) for t in texts()])
# pin, edit, text, delete
ids = {i["text"]: i["id"] for i in get()["items"]}
s.api("clip/pin", {"id": ids["second one"], "pinned": True})
check("a pinned entry is listed first", texts()[0] == "second one", texts())
s.api("clip/edit", {"id": ids["hello world"], "text": "hello, edited"})
check("an entry can be edited", s.api("clip/text", {"id": ids["hello world"]})["text"] == "hello, edited")
st, j = s.api("clip/edit", {"id": ids["hello world"], "text": "   "}, ok=False)
check("an empty edit is refused", st == 400, (st, j))
s.api("clip/delete", {"id": ids["fine to keep"]})
check("an entry can be deleted", "fine to keep" not in texts(), texts())
# copy back
s.api("clip/copy", {"id": ids["second one"]})
check("copy puts the text back on the clipboard", wait_for(lambda: os.path.exists(out) and open(out).read() == "second one"), os.path.exists(out) and open(out).read())
# pause
s.api("clip/set", {"cfg": {"paused": True}}); time.sleep(1.2)
put("while paused"); time.sleep(1.8)
check("nothing is kept while paused", "while paused" not in texts(), texts())
s.api("clip/set", {"cfg": {"paused": False}}); time.sleep(1.5); put("after resume")
check("it keeps watching after resume", wait_for(lambda: "after resume" in texts()) and "while paused" not in texts(), texts())
# limit is kept in range; clear keeps pins
check("the limit is kept between 10 and 1000", s.api("clip/set", {"cfg": {"max": 2}})["cfg"]["max"] == 10 and s.api("clip/set", {"cfg": {"max": 5000}})["cfg"]["max"] == 1000 and s.api("clip/set", {"cfg": {"max": 100}})["cfg"]["max"] == 100)
s.api("clip/clear", {})
check("clear removes everything except pinned entries", texts() == ["second one"], texts())
s.api("clip/clear", {"all": True}); check("clear all removes pinned too", texts() == [])
# stored encrypted
put("visible only inside"); wait_for(lambda: texts() == ["visible only inside"])
f = os.path.join(cfg, "clipboard.json"); raw = open(f, "rb").read() if os.path.exists(f) else b""
check("the history file is encrypted", raw.startswith(b"KEMPTENC1") and b"visible only inside" not in raw, raw[:20])
check("the history file is private to the owner", (os.stat(f).st_mode & 0o077) == 0 if os.name != "nt" else True)
st, j = s.api("clip/nope", {}, ok=False); check("an unknown action is refused", st == 400)
st, j = s.api("clip/pin", {"id": "zz", "pinned": True}, ok=False); check("an entry that is gone is reported", st == 400, (st, j))
s.stop()
# a restart keeps the list and the switch
s = T.Server([]); g = get()
check("the list and the switch survive a restart", g["cfg"]["enabled"] is True and [i["text"] for i in g["items"]] == ["visible only inside"], g)
s.stop()
print(f"\n{T.PASS} passed, {T.FAIL} failed"); sys.exit(1 if T.FAIL else 0)
