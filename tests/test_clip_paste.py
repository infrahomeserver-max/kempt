"""`kempt clip`: its small window shows only the clipboard, and picking an entry copies it, closes the window and pastes it
into the app you were in: Ctrl+V, or Ctrl+Shift+V in a terminal (X11, through the XTest extension). Pictures are kept too.
Needs Xvfb and python-xlib (pip install python-xlib); the clipboard itself is a file here (KEMPT_CLIP_*_CMD)."""
import os, sys, subprocess, tempfile, time, json, shutil, urllib.request, base64
sys.path.insert(0, os.path.dirname(__file__))
try:
    from Xlib import X, Xatom, display as xdisplay
except ImportError:
    print("  SKIP  needs python-xlib (pip install python-xlib)"); sys.exit(0)
if not shutil.which("Xvfb"):
    print("  SKIP  needs Xvfb"); sys.exit(0)
ok = True
def check(n, c, extra=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + (f"  {str(extra)[:300]}" if extra and not c else "")); ok &= bool(c)

disp = ":%d" % (80 + os.getpid() % 9)
xv = subprocess.Popen(["Xvfb", disp, "-screen", "0", "1024x700x24", "-nolisten", "tcp"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
tmp = tempfile.mkdtemp(); cb = os.path.join(tmp, "clip.txt"); open(cb, "w").write("start")
os.environ.update(DISPLAY=disp, XDG_SESSION_TYPE="x11", KEMPT_CONFIG_DIR=tempfile.mkdtemp(),
                  KEMPT_CLIP_READ_CMD=f"cat {cb}", KEMPT_CLIP_WRITE_CMD=f"cat > {cb}")
from ui_common import Gui, sync_playwright
g = None
try:
    for _ in range(50):
        try: d = xdisplay.Display(disp); break
        except Exception: time.sleep(0.1)
    root = d.screen().root
    def window(cls):
        w = root.create_window(50, 50, 300, 200, 0, d.screen().root_depth, X.InputOutput, X.CopyFromParent, event_mask=X.KeyPressMask | X.KeyReleaseMask)
        w.set_wm_class(cls, cls); w.map(); d.sync(); return w
    g = Gui([])
    base, tok = g.url.split("/?")[0], g.url.split("t=")[1].split("&")[0]
    def api(name, body):
        rq = urllib.request.Request(f"{base}/api/{name}", data=json.dumps(body).encode(), headers={"X-Token": tok, "Content-Type": "application/json"})
        return json.loads(urllib.request.urlopen(rq, timeout=20).read() or b"null")
    api("clip/set", {"cfg": {"enabled": True}}); time.sleep(1.5)
    open(cb, "w").write("hello from the history"); time.sleep(1.8)
    items = api("clip/get", {})["items"]
    check("a copy is kept", items and items[0]["text"] == "hello from the history", items)
    NET_ACTIVE = d.intern_atom("_NET_ACTIVE_WINDOW")
    def pasted_into(cls):
        w = window(cls)
        root.change_property(NET_ACTIVE, Xatom.WINDOW, 32, [w.id]); w.set_input_focus(X.RevertToParent, X.CurrentTime); d.sync()
        open(cb, "w").write("something else")
        api("clip/arm", {"target": w.id, "paste": True})
        r = api("clip/copy", {"id": items[0]["id"], "paste": True})
        keys = []; end = time.time() + 4
        while time.time() < end:
            while d.pending_events():
                e = d.next_event()
                if e.type == X.KeyPress and e.window.id == w.id: keys.append((d.keycode_to_keysym(e.detail, 0), e.state))
            if keys and any(k[0] == ord("v") for k in keys): break
            time.sleep(0.05)
        w.destroy(); d.sync()
        return r, keys
    r, keys = pasted_into("gedit")
    check("picking puts it back on the clipboard", open(cb).read() == "hello from the history")
    check("and says it pastes", r and r.get("pasting") is True, r)
    v = [k for k in keys if k[0] == ord("v")]
    check("Ctrl+V reaches the app you were in", v and v[0][1] & X.ControlMask and not v[0][1] & X.ShiftMask, keys)
    r, keys = pasted_into("gnome-terminal-server")
    v = [k for k in keys if k[0] == ord("v")]
    check("a terminal gets Ctrl+Shift+V", v and v[0][1] & X.ControlMask and v[0][1] & X.ShiftMask, keys)
    # a copy without arming (the panel inside Kempt) does not paste anything
    r = api("clip/copy", {"id": items[0]["id"], "paste": True})
    check("no window to paste into: just copies", not (r or {}).get("pasting"), r)
    # pictures: a screenshot handed to Kempt is kept in the history
    W, H = 3, 2
    import struct, zlib
    ch = lambda t, dd: struct.pack(">I", len(dd)) + t + dd + struct.pack(">I", zlib.crc32(t + dd))
    pngb = b"\x89PNG\r\n\x1a\n" + ch(b"IHDR", struct.pack(">IIBBBBB", W, H, 8, 2, 0, 0, 0)) + ch(b"IDAT", zlib.compress(b"".join(b"\0" + b"\xff\0\0" * W for _ in range(H)))) + ch(b"IEND", b"")
    api("shot/put", {"png": base64.b64encode(pngb).decode()})
    it = api("clip/get", {})["items"][0]
    check("a screenshot is remembered as a picture", it.get("img") and it["w"] == 3 and it["h"] == 2, it)
    back = base64.b64decode(api("clip/img", {"id": it["id"]})["png"])
    check("the picture comes back the same", back == pngb)
    pics = [f for f in os.listdir(os.path.join(os.environ["KEMPT_CONFIG_DIR"], "clippics"))]
    raw = open(os.path.join(os.environ["KEMPT_CONFIG_DIR"], "clippics", pics[0]), "rb").read()
    check("and is stored encrypted", len(pics) == 1 and raw.startswith(b"KEMPTENC1") and b"IHDR" not in raw)
    api("clip/delete", {"id": it["id"]})
    check("deleting it removes the file", not os.listdir(os.path.join(os.environ["KEMPT_CONFIG_DIR"], "clippics")))
    # the window of `kempt clip`
    with sync_playwright() as pw:
        br = pw.chromium.launch(); pg = br.new_page(viewport={"width": 460, "height": 560}); errs = []; calls = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.on("request", lambda rq: calls.append((rq.url.split("/api/")[-1], rq.post_data)) if "/api/" in rq.url else None)
        pg.goto(g.url + "&popup=clip"); pg.wait_for_selector(".cpop .ci")
        check("the popup shows only the clipboard", pg.evaluate("[...document.body.children].filter(e => e.offsetParent !== null || getComputedStyle(e).position === 'fixed' && getComputedStyle(e).display !== 'none').map(e => e.id || e.className)") == ["toasts", "cpop"],
              pg.evaluate("[...document.body.children].filter(e => getComputedStyle(e).display !== 'none').map(e => e.id || e.className)"))
        check("it fills its window", pg.evaluate("(() => { const r = document.querySelector('.cpop').getBoundingClientRect(); return r.width >= 455 && r.height >= 555; })()"))
        check("the search box has the focus", pg.evaluate("document.activeElement.classList.contains('cq')"))
        check("it never registers as a Kempt window (no inbox calls)", not any(c[0].startswith("inbox") for c in calls), calls)
        # a test page has history, so the browser would refuse window.close(); the real --app window has none
        pg.evaluate("window.__closed = 0; window.close = () => { window.__closed++; }; 0")   # "; 0": Playwright would call a function it gets back
        # the desktop may take the focus away right after the popup opens: that must not close it; a real click elsewhere later does
        pg.evaluate("document.__hf = document.hasFocus; document.hasFocus = () => false; Popup.since = Date.now(); dispatchEvent(new Event('blur'))"); pg.wait_for_timeout(450)
        check("losing the focus right after opening does not close it", pg.evaluate("window.__closed") == 0, pg.evaluate("window.__closed"))
        pg.evaluate("Popup.since = Date.now() - 2000; dispatchEvent(new Event('blur'))"); pg.wait_for_timeout(450)
        check("a click elsewhere later closes it", pg.evaluate("window.__closed") >= 1)
        pg.evaluate("document.hasFocus = document.__hf; window.__closed = 0")
        pg.keyboard.press("Enter"); pg.wait_for_timeout(600)
        cp = [c for c in calls if c[0] == "clip/copy"]
        check("Enter copies the first entry and asks to paste", cp and json.loads(cp[0][1]).get("paste") is True, cp)
        check("and the window closes", pg.evaluate("window.__closed") >= 1)
        check("no page errors", not errs, errs)
        br.close()
finally:
    if g: g.p.kill()
    xv.kill()
print("\n%s" % ("all passed" if ok else "FAILED")); sys.exit(0 if ok else 1)
