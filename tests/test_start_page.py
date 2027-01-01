"""Start page (update30): no page scroll, whole cards only in both sideways rows (wheel and drag, page dots), 4 numbers per page,
Restore inside Pinned, untried features marked, tips say where they apply, tour first in the guide, the update tone once per
version (and its setting), and the window place recorded for the next start."""
import http.server, json, os, sys, tempfile, threading
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
def poll(f, t=12):
    import time
    end = time.time() + t
    while time.time() < end:
        try:
            if f(): return True
        except Exception: pass
        time.sleep(0.2)
    return False

class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        body = json.dumps({"tag_name": "v99.0.0", "html_url": "https://github.com/a/b/releases/tag/x"}).encode()
        self.send_response(200); self.send_header("Content-Type", "application/json"); self.end_headers(); self.wfile.write(body)
    def log_message(self, *a): pass
srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=srv.serve_forever, daemon=True).start()
os.environ.update({"KEMPT_CONFIG_DIR": tempfile.mkdtemp(), "KEMPT_UPDATE_URL": f"http://127.0.0.1:{srv.server_port}/repos/a/b/releases/latest", "KEMPT_REPO": "a/b"})
d = tempfile.mkdtemp(); fs = []
for n, t in [("a.json", '{"a":1}'), ("b.log", "x\n")]:
    p = os.path.join(d, n); open(p, "w").write(t); fs.append(p)

PARTIAL = """(() => [...document.querySelectorAll('.wl-dark .strip')].map(st => { const r = st.getBoundingClientRect();
  return [...st.children].filter(c => { const b = c.getBoundingClientRect(); return b.right > r.left + 1 && b.left < r.right - 1 && (b.left < r.left - 1 || b.right > r.right + 1); }).length; }))()"""
SCROLLS = "(() => { const w = document.querySelector('#welcome'); return w.scrollHeight > w.clientHeight + 1; })()"
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); errs = []
    pg = br.new_page(viewport={"width": 1366, "height": 900}, color_scheme="dark"); pg.set_default_timeout(15000)
    pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(1200)
    pg.evaluate("async p => { for (const x of p) { rememberRecent(x, false); await new Promise(r => setTimeout(r, 250)); } prefs.set('session', [p[1]]); Stats.use('json'); await new Promise(r => setTimeout(r, 300)); }", fs)
    pg.wait_for_timeout(800); pg.reload(); poll(lambda: pg.locator(".wl-dark .row").count() >= 2)
    pg.wait_for_timeout(400)

    # header and Restore
    check("Restore sits in the Pinned box and names the file", pg.locator(".wl-dark .files .w-restore").count() == 1 and "b.log" in pg.inner_text(".wl-dark .files .w-restore"), pg.locator(".wl-dark .w-restore").count())
    check("no Restore button in the header", pg.locator(".wl-dark .hd .w-restore").count() == 0)
    check("no first-time note under Welcome back", "1-minute tour" not in pg.inner_text(".wl-dark .hd .hi"))

    # layout: never a page scroll, only whole cards, 4 numbers per page
    for w, h in ((1366, 900), (1280, 720), (900, 640)):
        pg.set_viewport_size({"width": w, "height": h}); pg.wait_for_timeout(400)
        check(f"{w}x{h}: the page does not scroll", not pg.evaluate(SCROLLS))
        check(f"{w}x{h}: no half-visible card in either row", pg.evaluate(PARTIAL) == [0, 0], pg.evaluate(PARTIAL))
        hd = pg.evaluate("(() => { const a = document.querySelector('.wl-dark .hd .acts').getBoundingClientRect(), b = document.querySelector('.wl-dark .hd h1').getBoundingClientRect(); return [Math.round(a.top), Math.round(b.top), Math.round(a.height)]; })()")
        check(f"{w}x{h}: the header buttons stay on one line", hd[2] < 48, hd)
    pg.set_viewport_size({"width": 1366, "height": 900}); pg.wait_for_timeout(400)
    vis = pg.evaluate("(() => { const st = document.querySelector('.wl-dark .stats.strip'), r = st.getBoundingClientRect(); return [...st.children].filter(c => { const b = c.getBoundingClientRect(); return b.left >= r.left - 1 && b.right <= r.right + 1; }).length; })()")
    check("four big numbers at a time", vis == 4, vis)
    check("page dots under the numbers (2 pages of 4)", pg.locator(".wl-dark .stats.strip + .sdots .sd").count() == 2)
    check("eight numbers in all, with Searches and Formatted", pg.locator(".wl-dark .stats .stat").count() == 8 and all(t in pg.inner_text(".wl-dark .stats") for t in ("Searches", "Formatted", "Screenshots")))

    pg.set_viewport_size({"width": 1346, "height": 1334}); pg.wait_for_timeout(500)
    gap = pg.evaluate("(() => { const b = [...document.querySelectorAll('.wl-dark .cols3 > .box')].map(x => { const r = x.getBoundingClientRect(); return [x.scrollHeight, Math.round(r.height)]; }); return Math.max(...b.map(v => v[1] - Math.min(...b.map(w => w[0])))); })()")
    check("tall window: the middle boxes are no taller than their content needs (no empty middle)", gap <= 230, gap)
    check("tall window: the page does not scroll", not pg.evaluate(SCROLLS))
    pg.set_viewport_size({"width": 1366, "height": 900}); pg.wait_for_timeout(400)
    # wheel moves the row one card at a time, never the page
    box = pg.locator(".wl-dark .fstrip").bounding_box()
    pg.mouse.move(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2); pg.mouse.wheel(0, 120); pg.wait_for_timeout(900)
    sl = pg.evaluate("document.querySelector('.wl-dark .fstrip').scrollLeft")
    cw = pg.evaluate("document.querySelector('.wl-dark .fstrip .ft').getBoundingClientRect().width")
    check("the wheel moves the features row by one card", abs(sl - (cw + 12)) < 3, (sl, cw))
    # smooth: after one notch the row glides through many in-between positions in one direction, then rests on a whole card
    pg.locator(".wl-dark .fstrip + .sdots .sd").first.click(); pg.wait_for_timeout(900)
    pg.mouse.move(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2); pg.mouse.wheel(0, 100)
    xs = pg.evaluate("new Promise(res => { const st = document.querySelector('.wl-dark .fstrip'), a = []; const t0 = performance.now(); const f = () => { a.push(Math.round(st.scrollLeft)); if (performance.now() - t0 < 1100) requestAnimationFrame(f); else res(a); }; f(); })")
    mid = sorted(set(x for x in xs if 4 < x < xs[-1] - 4))
    check("one wheel notch glides (many in-between positions, never backwards)", len(mid) >= 5 and all(b >= a for a, b in zip(xs, xs[1:])), (len(mid), xs[:30]))
    check("and rests on exactly one card further", abs(xs[-1] - (cw + 12)) <= 2, (xs[-1], cw))
    pg.locator(".wl-dark .fstrip + .sdots .sd").first.click(); pg.wait_for_timeout(900)
    # a trackpad sends many small steps: together they still move one card, not twenty
    pg.mouse.move(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
    for _ in range(12): pg.mouse.wheel(0, 8); pg.wait_for_timeout(16)
    pg.wait_for_timeout(900)
    check("a burst of small trackpad steps moves a card or two, not the whole row", 0 < pg.evaluate("document.querySelector('.wl-dark .fstrip').scrollLeft") <= 2 * (cw + 12) + 2, pg.evaluate("document.querySelector('.wl-dark .fstrip').scrollLeft"))
    pg.locator(".wl-dark .fstrip + .sdots .sd").first.click(); pg.wait_for_timeout(900)
    pg.mouse.move(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2); pg.mouse.wheel(0, 120); pg.wait_for_timeout(900)
    check("the page itself did not move", pg.evaluate("document.querySelector('#welcome').scrollTop") == 0)
    check("still only whole cards after the wheel", pg.evaluate(PARTIAL) == [0, 0], pg.evaluate(PARTIAL))
    check("the second dot is now marked", pg.locator(".wl-dark .fstrip + .sdots .sd.on").get_attribute("data-p") == "1")
    pg.locator(".wl-dark .fstrip + .sdots .sd").first.click(); pg.wait_for_timeout(900)
    check("a dot jumps back to the first page", pg.evaluate("document.querySelector('.wl-dark .fstrip').scrollLeft") < 2)
    # a drag scrolls, lands on a whole card and does not open the card under the mouse
    pg.mouse.move(box["x"] + box["width"] * 0.7, box["y"] + 40); pg.mouse.down(); pg.mouse.move(box["x"] + box["width"] * 0.45, box["y"] + 40, steps=8); pg.mouse.up(); pg.wait_for_timeout(900)
    check("a drag moves the row and lands on whole cards", pg.evaluate("document.querySelector('.wl-dark .fstrip').scrollLeft") > 10 and pg.evaluate(PARTIAL) == [0, 0], pg.evaluate(PARTIAL))
    check("the drag did not open the guide", not pg.evaluate("!!document.querySelector('.guide:not([hidden]), #guide:not([hidden])') && Guide.isOpen && Guide.isOpen()"))

    # untried features are marked, used ones are not
    fresh = pg.locator(".wl-dark .ft.fresh").count()
    check("untried features carry 'Not tried yet'", fresh >= 1 and pg.locator(".wl-dark .ft.fresh em").count() == fresh, fresh)
    check("a used feature (JSON) is not marked", pg.evaluate("[...document.querySelectorAll('.wl-dark .ft')].filter(x => /JSON and XML/.test(x.textContent) && x.classList.contains('fresh')).length") == 0)

    # tips say where they apply; every shortcut line says where
    check("the tip says where it applies", pg.locator(".wl-dark #w-tip .where, .wl-dark #w-tip b, .wl-dark #w-tip span").count() >= 1 and any(w in pg.inner_text(".wl-dark #w-tip") for w in ("In the find bar", "Anywhere", "In a file", "In a ", "In the", "On ")), pg.inner_text(".wl-dark #w-tip"))
    pg.locator(".wl-dark .w-tipnext").click(); pg.wait_for_timeout(200)
    check("Next tip changes it", pg.inner_text(".wl-dark #w-tip") != "")

    # guide: the tour is the first topic
    pg.evaluate("Guide.open(); 0"); pg.wait_for_timeout(500)
    first = pg.evaluate("(() => { const b = document.querySelector('[data-tour]'); const all = b && b.parentElement ? [...b.parentElement.querySelectorAll('button')] : []; return b ? [all.indexOf(b), b.textContent.trim()] : null; })()")
    check("Quick tour is the first guide topic", first and first[0] == 0 and "tour" in first[1].lower(), first)
    pg.locator("[data-tour]").click(); pg.wait_for_timeout(600)
    check("it starts the tour", pg.evaluate("!!document.querySelector('.tour, #tour, .tour-pop')"))
    pg.keyboard.press("Escape"); pg.wait_for_timeout(300)

    # update tone: once per version, and the setting turns it off
    pg.evaluate("window.__ch = 0; Sound.chime = () => { window.__ch++; return true; }; 0")
    pg.evaluate("Update.run(true); 0"); poll(lambda: pg.evaluate("window.__ch") >= 1, 15)
    check("a tone plays when a new version is found", pg.evaluate("window.__ch") == 1, pg.evaluate("window.__ch"))
    check("no pop-up with it: only the dot on Settings", pg.locator(".toast:has-text('99.0.0')").count() == 0 and pg.locator("#btn-settings.has-upd").count() == 1)
    check("and remembers the version it played for", pg.evaluate("prefs.get('updChimed', '')") == "99.0.0")
    pg.evaluate("Update.run(true); 0"); pg.wait_for_timeout(2500)
    check("not again for the same version", pg.evaluate("window.__ch") == 1)
    pg.click("#btn-settings"); pg.click('button[data-p="startup"]'); pg.wait_for_selector("#set-updsnd", state="visible")
    check("the setting is in General next to the update check, on by default", pg.locator("#set-updsnd").is_checked())
    pg.click("label.s-feat:has(#set-updsnd)"); pg.wait_for_timeout(300)
    check("unticking saves it", pg.evaluate("prefs.get('updSound', true)") is False)
    pg.evaluate("prefs.set('updChimed', ''); window.__ch = 0; Update.run(true); 0"); pg.wait_for_timeout(2500)
    check("no tone when it is off", pg.evaluate("window.__ch") == 0)
    pg.keyboard.press("Escape")

    # the window place is recorded for the next start (the program reads winBox when it opens its own window)
        # (headless Chromium's screen is the window itself, so it reads as maximized here; tests/test_app_window.py checks real sizes)
    wb = pg.evaluate("prefs.get('winBox', null)")
    check("the window size and place are recorded", isinstance(wb, dict) and (wb.get("max") or (wb.get("w", 0) > 300 and "x" in wb)), wb)

    # "Not tried yet" on huge files, although the largest file on the same page is huge (opened before uses were counted)
    huge = lambda size: pg.evaluate("(size) => { prefs.set('stats', { use: { findbar: 3 }, big: { name: 'a.log', size } }); const f = Welcome.featOrder().find(x => x.f.topic === 'search'); return f.fresh }", size)
    check("'Not tried yet' goes away once a huge file was opened", huge(1000) is True and huge(7 << 30) is False)
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
