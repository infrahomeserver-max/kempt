"""The small window of the tray icon (?popup=today): events, checklist, clock, Open Kempt."""
import os, sys, tempfile, json, datetime
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp(); os.environ["KEMPT_NO_TRAY"] = "1"
T0 = datetime.datetime(2026, 11, 11, 10, 0, tzinfo=datetime.timezone.utc)   # a Wednesday
ms = lambda day, h, m=0: int(datetime.datetime(2026, 11, day, h, m, tzinfo=datetime.timezone.utc).timestamp() * 1000)
LONG = "A very long item that does not fit in one line of such a small window at all, whatever you do with it"
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); errs = []
    ctx = br.new_context(viewport={"width": 380, "height": 600}, timezone_id="UTC", locale="en-GB")
    def page(q=""):
        p = ctx.new_page(); p.add_init_script("window.__rs = []; window.resizeTo = (w, h) => window.__rs.push([w, h]); Object.defineProperty(window, 'outerHeight', { get: () => innerHeight + 30 })"); p.set_default_timeout(8000); p.on("pageerror", lambda e: errs.append(str(e))); p.clock.install(time=T0); p.goto(g.url + q); p.wait_for_timeout(1200); return p
    call = lambda p, n, b: p.evaluate("([n, b]) => api(n, b)", [n, b])
    e = page("&popup=today"); t = e.inner_text(".tdw")
    check("nothing planned: it says so, and the clock is there", "No events today." in t and "Nothing to do." in t and e.locator(".td-c span").count() >= 1, t)
    gap = lambda p: p.evaluate("(() => { const b = document.querySelector('.td-b'), l = b.lastElementChild; return [window.__rs, b.getBoundingClientRect().bottom - l.getBoundingClientRect().bottom, prefs.get('todayH')] })()")
    rs, below, kept = gap(e); left = below - (630 - rs[0][1]) if rs else 999
    check("with little to show the window asks to be as high as its content, no empty area", len(rs) == 1 and rs[0][1] < 420 and 8 <= left <= 24 and kept == rs[0][1], (rs, below, left, kept))
    ev = lambda i, t, a, b, **k: dict({"id": i, "t": t, "s": a, "e": b, "c": "w"}, **k)
    evs = e.evaluate("""([a]) => a""", [[ev("e1", "Early call", ms(11, 8), ms(11, 8, 30)), ev("e2", "Standup", ms(11, 11), ms(11, 11, 30)), ev("e3", "Dentist <b>x</b>", ms(11, 16, 30), ms(11, 18)), ev("e4", "Tomorrow thing", ms(12, 9), ms(12, 10))]])
    call(e, "calendar/set", {"patch": {"events": evs}})
    items = [{"id": "a1", "t": "Send invoice", "done": False, "due": None}, {"id": "a2", "t": "Renew domain", "done": False, "due": ms(13, 9)}, {"id": "a3", "t": "Late one", "done": False, "due": ms(10, 9), "fired": True},
             {"id": "a4", "t": "Finished", "done": True, "due": None}, {"id": "a5", "t": LONG, "done": False, "due": ms(11, 15)}, {"id": "a6", "t": "Water plants", "done": False, "due": ms(11, 9, 0) + 7200000, "rep": "daily", "base": ms(11, 9, 0) + 7200000},
             {"id": "cal:x", "k": "cal", "t": "hidden reminder", "done": False, "due": ms(11, 20)}]
    call(e, "notes/set", {"patch": {"items": items}}); call(e, "state/set", {"patch": {"prefs": {"zones": ["Asia/Kolkata", "Europe/London"]}}}) if False else e.evaluate("prefs.set('zones', ['Asia/Kolkata', 'Europe/London'])"); e.wait_for_timeout(1200); e.close()
    p = page("&popup=today"); t = p.inner_text(".tdw"); rows = lambda: p.evaluate("[...document.querySelectorAll('label.td-r')].map(r => [r.querySelector('.t').textContent.slice(0, 14), r.querySelector('small').textContent])")
    check("the date and Open Kempt are at the top", "Wed" in p.inner_text(".td-d") and "11 Nov" in p.inner_text(".td-d") and p.inner_text(".td-open") == "Open Kempt", p.inner_text(".td-h"))
    check("today's coming events with time and length; what is over and tomorrow's are left out", "11:00" in t and "Standup" in t and "30 min" in t and "16:30" in t and "1 h 30 min" in t and "Early call" not in t and "Tomorrow thing" not in t, t)
    check("text from an event is shown as text, never as HTML", "Dentist <b>x</b>" in t, t)
    check("open items, the soonest first, with when they are due; done and hidden ones are left out", rows() == [["Late one", "10 Nov"], ["Water plants", "11:00"], [LONG[:14], "15:00"], ["Renew domain", "Fri"], ["Send invoice", ""]], rows())
    check("the overdue one is marked", p.locator("small.late").count() == 1 and "Late one" in p.locator("label.td-r", has=p.locator("small.late")).inner_text())
    check("clocks of your cities", "Kolkata" in t and "15:30" in t and "London" in t and "10:00" in t, t)
    box = p.evaluate("(() => { const d = document.documentElement, b = document.querySelector('.td-b'); return [d.scrollWidth <= innerWidth, b.scrollWidth <= b.clientWidth, [...document.querySelectorAll('.td-r')].every(r => r.getBoundingClientRect().height >= 34), document.querySelector('.td-h').getBoundingClientRect().left === 0] })()")
    check("nothing sticks out sideways, a long item is cut with dots", all(box), box)
    saved = lambda: {i["id"]: i for i in call(p, "notes/get", {})["items"]}
    check("with more to show it is higher, never above 640", gap(p)[2] > kept and gap(p)[2] <= 640, gap(p))
    p.locator("label.td-r", has_text="Send invoice").locator("input").click(); p.wait_for_timeout(500)
    check("ticking an item saves it and strikes it through", saved()["a1"]["done"] is True and p.locator("label.td-r.done").count() == 1)
    p.locator("label.td-r", has_text="Send invoice").locator("input").click(); p.wait_for_timeout(500)
    check("ticking again takes it back", saved()["a1"]["done"] is False and p.locator("label.td-r.done").count() == 0)
    p.locator("label.td-r", has_text="Water plants").locator("input").click(); p.wait_for_timeout(500); w = saved()["a6"]
    check("a repeating item moves on to the next day", w["done"] is False and w["due"] == ms(12, 11) and ["Water plants", "Tomorrow"] in rows(), (w, rows()))
    call(p, "notes/set", {"patch": {"items": list(saved().values()) + [{"id": "zz", "t": "added elsewhere", "done": False, "due": None}]}})
    p.locator("label.td-r", has_text="Late one").locator("input").click(); p.wait_for_timeout(500); s = saved()
    check("an item added elsewhere meanwhile is not lost", "zz" in s and s["a3"]["done"] is True and len(s) == 8, list(s))
    n0 = p.inner_text(".td-c"); p.clock.run_for(61000); p.wait_for_timeout(200); check("the clocks go on", p.inner_text(".td-c") != n0 and "15:31" in p.inner_text(".td-c"), p.inner_text(".td-c"))
    # with Kempt open at the same time: its window takes the tick over and does not undo it with its older copy
    m = ctx.new_page(); m.on("pageerror", lambda e: errs.append(str(e))); m.goto(g.url); m.wait_for_timeout(1500); m.evaluate("actions.notes()"); m.wait_for_timeout(500)
    p.locator("label.td-r", has_text="Renew domain").locator("input").click(); p.wait_for_timeout(1200)
    check("an open Kempt window shows the tick at once", m.evaluate("Notes.items.find(i => i.id === 'a2').done") is True)
    m.evaluate("Notes.items.find(i => i.id === 'a1').t = 'Send invoice 2'; Notes.save()"); m.wait_for_timeout(1200); s2 = saved()
    check("saving there afterwards keeps the tick, and its own change", s2["a2"]["done"] is True and s2["a1"]["t"] == "Send invoice 2", (s2["a2"], s2["a1"]))
    bad = p.evaluate("api('tray/ticked', { item: { id: 5 } }).then(() => 'taken', () => 'refused')"); check("junk is refused", bad == "refused"); m.close()
    st = call(p, "vault/status", {}); sent = []; p.on("request", lambda r: sent.append(r.url.split("/api/")[-1]) if "/api/" in r.url else None)
    p.clock.run_for(30000); p.wait_for_timeout(300); check("the small window does not count as an open Kempt window", not any("inbox" in u for u in sent), sent)
    p.keyboard.press("Escape"); p.wait_for_timeout(400); check("Esc closes it", p.is_closed() or any("tray/closed" in u for u in sent), sent)
    if not p.is_closed(): p.close()
    q = page("&popup=today"); q.evaluate("prefs.set('features', { cal: false, clock: false })"); q.wait_for_timeout(800); q.close(); q = page("&popup=today"); t = q.inner_text(".tdw")
    check("tools that are switched off are not shown", "Checklist" in t and "No events" not in t and q.locator(".td-c").count() == 0, t)
    check("no page errors", not errs, errs)
    br.close()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
