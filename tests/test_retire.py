"""A hidden Kempt tab steps aside when a launch has to open a fresh tab, and its files move to the new one."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
d = tempfile.mkdtemp(); a = os.path.join(d, "a.log")
open(a, "w").write("one\ntwo\n")
ok = True
def chk(n, c):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n); ok &= bool(c)
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([a]); pa = br.new_page(); pa.goto(g.url)
    for _ in range(100):
        if pa.evaluate("() => Tabs.list.length"): break
        pa.wait_for_timeout(200)
    pa.evaluate("() => { Object.defineProperty(document, 'hidden', {get: () => true}); document.dispatchEvent(new Event('visibilitychange')); }")
    pa.wait_for_timeout(500)
    r = pa.evaluate("() => api('gui/open', {files: [%s]})" % __import__("json").dumps(a)); pa.evaluate("() => api('gui/retire', {})")
    chk("nobody visible: caller must open a tab (%s)" % r, r.get("delivered") is False)
    pb = br.new_page(); pb.goto(g.url)
    pb.wait_for_timeout(5000)
    chk("old tab stepped aside", "moved to a newer tab" in pa.inner_text("body"))
    names = pb.evaluate("() => Tabs.list.map(t => t.info && t.info.name)")
    chk("new tab holds the file once: %s" % names, names == ["a.log"])
    # a tab the browser froze (cannot answer) while the new tab opened still steps aside when it wakes up
    pc = br.new_page(); pc.goto(g.url); pc.wait_for_timeout(1500)
    pc.route("**/api/inbox", lambda r: r.abort()); pc.wait_for_timeout(500)
    pa.evaluate("() => api('gui/retire', {})")
    pd = br.new_page(); pd.goto(g.url); pd.wait_for_timeout(1500)
    pc.unroute("**/api/inbox"); pc.wait_for_timeout(5000)
    chk("frozen tab steps aside when it wakes", "moved to a newer tab" in pc.inner_text("body"))
    chk("the newest tab is untouched", "moved to a newer tab" not in pd.inner_text("body"))
    br.close(); g.stop()
if not ok: sys.exit(1)

# ---- a tab with unsaved changes is kept, not wiped or closed, when Kempt moves to a newer tab
import tempfile as _tf
def _dirty_case():
    from playwright.sync_api import sync_playwright as _sp
    d = _tf.mkdtemp(); os.environ["KEMPT_CONFIG_DIR"] = d; os.environ["KEMPT_NO_TRAY"] = "1"
    f = os.path.join(d, "a.txt"); open(f, "w").write("hello\n")
    g = Gui([f])
    with _sp() as pw:
        b = pw.chromium.launch(); pg = b.new_page(); pg.goto(g.url); pg.wait_for_selector("#tabs .tab"); pg.wait_for_timeout(800)
        pg.click("#btn-new"); pg.wait_for_selector(".tab.active:has-text('untitled.txt')"); pg.wait_for_timeout(400)   # a new untitled tab = unsaved
        dirty = pg.evaluate("Tabs.list.some(t => t.dirty && t.dirty())")
        pg.evaluate("retireThisTab()"); pg.wait_for_timeout(300)
        kept = pg.evaluate("Tabs.list.length >= 2 && !!document.querySelector('#tabs .tab')")
        banner = pg.evaluate("[...document.querySelectorAll('[role=alert]')].some(e => e.textContent.includes('unsaved changes'))")
        b.close()
    g.stop()
    return dirty, kept, banner
try:
    _d, _k, _b = _dirty_case()
    print("  PASS  dirty tab is kept when retired" if (_d and _k and _b) else f"  FAIL  dirty tab is kept when retired {_d, _k, _b}")
    if not (_d and _k and _b): sys.exit(1)
except Exception as e:
    print("  FAIL  dirty retire test:", e); sys.exit(1)
sys.exit(0)
