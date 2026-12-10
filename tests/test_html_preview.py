"""HTML preview: a page renders with its own CSS, JS, pictures and fetched files from its folder; nothing from the web unless
allowed; the page can reach neither Kempt's window nor its API; scripts can be switched off; Live shows the page beside the editor
and follows typing (also for Markdown); a closed file's preview is gone."""
import os, sys, tempfile, json, urllib.request, urllib.error, re, zlib, struct
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
ok = True
def check(n, c, extra=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + (f"  {str(extra)[:300]}" if extra and not c else "")); ok &= bool(c)
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()
site = tempfile.mkdtemp(); os.makedirs(os.path.join(site, "img"))
open(os.path.join(site, "index.html"), "w").write("""<!DOCTYPE html>
<html><head><meta charset="utf-8"><title>Demo</title><link rel="stylesheet" href="style.css"><script src="https://cdn.example.invalid/lib.js"></script></head>
<body><h1 id="t">Static title</h1><img id="pic" src="img/dot.png"><p id="data">no data</p><p id="cdn"></p><p id="esc"></p><div style="height:2000px"></div><p id="end">end</p>
<script src="app.js"></script></body></html>
""")
open(os.path.join(site, "style.css"), "w").write("h1 { color: rgb(200, 30, 30); }")
open(os.path.join(site, "app.js"), "w").write("""document.getElementById('t').textContent = 'Changed by app.js';
fetch('data.json').then(r => r.json()).then(j => { document.getElementById('data').textContent = 'data: ' + j.msg; }).catch(e => { document.getElementById('data').textContent = 'fetch failed'; });
document.getElementById('cdn').textContent = typeof window.CDNLIB === 'undefined' ? 'cdn blocked' : 'cdn loaded';
var out = []; try { out.push('parent:' + (parent.document ? 'READ' : 'none')); } catch (e) { out.push('parent:blocked'); }
fetch('/api/info', { method: 'POST', body: '{}' }).then(r => { document.getElementById('esc').textContent = out.join(' ') + ' api:' + r.status; }).catch(() => { document.getElementById('esc').textContent = out.join(' ') + ' api:blocked'; });
""")
open(os.path.join(site, "data.json"), "w").write('{"msg":"hello from data.json"}')
def chunk(t, d): return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
open(os.path.join(site, "img", "dot.png"), "wb").write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 4, 4, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(b"".join(b"\x00" + b"\x00\x80\xff" * 4 for _ in range(4)))) + chunk(b"IEND", b""))
secret = os.path.join(os.path.dirname(site), "kempt-secret-%d.txt" % os.getpid()); open(secret, "w").write("SECRET")
md = os.path.join(site, "notes.md"); open(md, "w").write("# Notes\n\nfirst\n")

with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([os.path.join(site, "index.html")]); errs = []
    pg = br.new_page(viewport={"width": 1300, "height": 800}); pg.set_default_timeout(15000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_selector(".panel.show .b-view"); pg.click(".panel.show .b-view")
    pg.wait_for_selector(".panel.show .rv iframe.hp-frame")
    f = pg.frame_locator(".panel.show .rv iframe.hp-frame")
    try: f.locator("#esc:not(:empty)").wait_for(timeout=8000); f.locator("#data:text('data:')").wait_for(timeout=8000)
    except Exception: pass
    check("the page's own script runs", f.locator("#t").inner_text() == "Changed by app.js")
    check("its stylesheet next to it loads", f.locator("#t").evaluate("e => getComputedStyle(e).color") == "rgb(200, 30, 30)")
    check("its picture in a subfolder loads", f.locator("#pic").evaluate("e => e.naturalWidth") == 4)
    check("it can fetch a file next to it", f.locator("#data").inner_text() == "data: hello from data.json", f.locator("#data").inner_text())
    check("nothing from the web by default", f.locator("#cdn").inner_text() == "cdn blocked")
    check("it cannot touch Kempt's window or API", f.locator("#esc").inner_text() == "parent:blocked api:blocked", f.locator("#esc").inner_text())
    check("the bar says files next to it load", "Files next to it load" in pg.inner_text(".panel.show .hp-note"))
    url = pg.evaluate("document.querySelector('.panel.show iframe.hp-frame').src").split("?")[0]
    base = url.rsplit("/", 1)[0]
    def get(u, hdrs={}):
        try:
            r = urllib.request.urlopen(urllib.request.Request(u, headers=hdrs), timeout=10); return r.status, r.read().decode("utf-8", "replace"), dict(r.headers)
        except urllib.error.HTTPError as e: return e.code, e.read().decode("utf-8", "replace"), dict(e.headers)
    st, body, h = get(url)
    csp = h.get("Content-Security-Policy", "")
    check("the page is sent sandboxed, without same-origin", "sandbox allow-scripts" in csp and "allow-same-origin" not in csp, csp)
    check("and without the web", "https:" not in csp, csp)
    rel = os.path.relpath(secret, site)
    check("a file outside the page's folder cannot be read", get(base + "/" + rel.replace(os.sep, "/"))[0] == 404 and get(base + "/..%2F" + os.path.basename(secret))[0] == 404)
    check("a wrong key gets nothing", get(re.sub(r"/hf/[0-9a-f]+/", "/hf/0123456789abcdef0123456789abcdef/", url))[0] == 404)
    tok = re.search(r"[?&]t=([^&]+)", g.url).group(1)
    req = urllib.request.Request(g.url.split("/?")[0] + "/api/info", data=b"{}", headers={"X-Token": tok, "Origin": "null", "Content-Type": "application/json"})
    try: code = urllib.request.urlopen(req, timeout=10).status
    except urllib.error.HTTPError as e: code = e.code
    check("the API refuses calls from another origin even with the token", code == 403, code)
    # scripts off
    pg.uncheck(".panel.show .hp-js"); pg.wait_for_timeout(1200)
    f = pg.frame_locator(".panel.show .rv iframe.hp-frame")
    check("Run scripts off: the page stays as written", f.locator("#t").inner_text() == "Static title")
    check("and that is remembered", pg.evaluate("prefs.get('htmlScripts')") is False)
    pg.check(".panel.show .hp-web"); pg.wait_for_timeout(800)   # scripts still off, so the test page does not try the network
    st, body, h = get(pg.evaluate("document.querySelector('.panel.show iframe.hp-frame').src").split("?")[0])
    check("Load from the web on: the page may use https", "https:" in h.get("Content-Security-Policy", ""))
    pg.uncheck(".panel.show .hp-web"); pg.wait_for_timeout(300); pg.check(".panel.show .hp-js"); pg.wait_for_timeout(300)
    # live
    pg.click(".panel.show .b-live"); pg.wait_for_selector(".panel.show .lp iframe.hp-frame")
    check("Live: the editor and the page side by side", pg.is_visible(".panel.show .ce-pane") and pg.is_visible(".panel.show .lp"))
    f = pg.frame_locator(".panel.show .lp iframe.hp-frame")
    f.locator("#end").scroll_into_view_if_needed(); pg.wait_for_timeout(500)
    pg.evaluate("(() => { const t = Tabs.active.ce; t.ta.focus(); t.ta.setSelectionRange(0, 0); })()")
    pg.evaluate("(() => { const c = Tabs.active.ce, i = c.value.indexOf('Static title'); c.ta.setSelectionRange(i, i + 12); })()")
    pg.keyboard.type("Typed live")
    try: f.locator("#t").wait_for(timeout=1); 
    except Exception: pass
    pg.wait_for_timeout(2500)
    pg.uncheck(".panel.show .hp-js"); pg.wait_for_timeout(1500)
    f = pg.frame_locator(".panel.show .lp iframe.hp-frame")
    check("typing shows up in the page (not saved yet)", f.locator("#t").inner_text() == "Typed live", f.locator("#t").inner_text())
    pg.check(".panel.show .hp-js"); pg.wait_for_timeout(300)
    pg.keyboard.press("Alt+Shift+V"); pg.wait_for_timeout(300)
    check("Alt+Shift+V puts the live page away", pg.is_hidden(".panel.show .lp"))
    # markdown live
    pg.evaluate(f"actions.openPath({json.dumps(md)})"); pg.wait_for_function("Tabs.active && Tabs.active.info && Tabs.active.info.name === 'notes.md'")
    pg.wait_for_timeout(600); pg.click(".panel.show .b-live"); pg.wait_for_selector(".panel.show .lp article.md h1")
    pg.evaluate("(() => { const c = Tabs.active.ce; c.ta.focus(); c.ta.setSelectionRange(c.value.length, c.value.length); })()")
    pg.keyboard.type("\n## Second heading\n"); pg.wait_for_timeout(1200)
    check("Markdown live preview follows typing", "Second heading" in pg.inner_text(".panel.show .lp article.md"))
    # a closed file's preview is gone
    pg.evaluate("(async () => { for (const t of [...Tabs.list]) await Tabs.close(t, true); })()"); pg.wait_for_timeout(800)
    check("closing the file takes its preview away", get(url)[0] == 404)
    check("no page errors", not errs, errs)
    br.close()
g.p.kill()
try: os.remove(secret)
except OSError: pass
print("\n%s" % ("all passed" if ok else "FAILED")); sys.exit(0 if ok else 1)
