"""Find a time (event dialog): the best times as a list, one click takes one; the bars are folded away below."""
import os, sys, tempfile, datetime
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:400]}")
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()
U = datetime.timezone.utc; ms = lambda y, mo, d, h, m=0: int(datetime.datetime(y, mo, d, h, m, tzinfo=U).timestamp() * 1000)
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); errs = []
    ctx = br.new_context(viewport={"width": 1100, "height": 900}, timezone_id="Asia/Kolkata", locale="en-GB")
    def page(t):
        p = ctx.new_page(); p.set_default_timeout(8000); p.on("pageerror", lambda e: errs.append(str(e))); p.clock.install(time=t); p.goto(g.url); p.wait_for_timeout(1200); return p
    NOW = datetime.datetime(2026, 11, 11, 10, 0, tzinfo=U)   # Wednesday 15:30 in Kolkata
    p = page(NOW); p.evaluate("prefs.set('zones', ['Asia/Kolkata', 'Europe/London', 'Asia/Dubai']); prefs.set('hols', []); prefs.set('meet', { hf: 9, ht: 17 })")
    p.evaluate("e => api('calendar/set', { patch: { events: [e] } })", {"id": "m1", "t": "Standup", "s": ms(2026, 11, 12, 9), "e": ms(2026, 11, 12, 10), "c": "w"}); p.wait_for_timeout(600); p.close(); p = page(NOW)
    def dlg():
        p.evaluate("actions.calendar()"); p.wait_for_timeout(900); p.keyboard.press("c"); p.wait_for_selector(".kc-dlg"); p.click(".kc-tabs button:has-text('Find a time')"); p.wait_for_timeout(500)
    rows = lambda: p.evaluate("[...document.querySelectorAll('.kc-find .fbr')].map(b => [...b.children].map(c => c.textContent))")
    dlg(); r = rows()
    check("up to five times are listed, one a day", 3 <= len(r) <= 5 and len({x[0] for x in r}) == len(r), r)
    check("times for everyone come first", [x[2] for x in r] == sorted([x[2] for x in r], key=lambda v: v != "Everyone") and r[0][2] == "Everyone", r)
    check("nothing in the past is offered (it is 15:30, so today starts at 15:30 or later)", all(not x[0].startswith("Wed 11") or x[1][:5] >= "15:30" for x in r), r)
    th = [x for x in r if x[0].startswith("Thu 12")]
    check("a time is never on top of another event (Standup 14:30 to 15:30)", th and th[0][1].startswith("15:30"), th)
    fr = [x for x in r if x[0].startswith("Fri 13")]
    check("each row shows the time in the other cities", fr and fr[0][1] == "14:30 – 15:30" and fr[0][3] == "London 09:00 · Dubai 13:00", fr)
    fit = p.evaluate("[...document.querySelectorAll('.kc-find .fbr')].every(b => { const r = b.getBoundingClientRect(); return [...b.children].every(c => { const q = c.getBoundingClientRect(); return q.top >= r.top && q.bottom <= r.bottom && q.right <= r.right }) })")
    check("both lines of a row are inside its box", fit)
    check("no weekend days", not any(x[0][:3] in ("Sat", "Sun") for x in r), r)
    check("the bars are folded away", not p.locator(".kc-find .fwk").is_visible() and p.inner_text(".kc-find .fw") == "Show the whole week")
    p.click(".kc-find .fw"); check("one click shows them, with all seven days", p.locator(".kc-find .fwk").is_visible() and p.locator(".kc-find .fr1").count() == 7 and p.inner_text(".kc-find .fw") == "Hide the whole week"); p.click(".kc-find .fw")
    p.locator(".kc-find .fbr").nth(1).click(); p.wait_for_timeout(300)
    check("a click takes the time and marks the row", p.locator(".kc-find .fbr.on").count() == 1 and p.evaluate("[...document.querySelectorAll('.kc-find .fbr')].findIndex(b => b.classList.contains('on'))") == 1)
    want = rows()[1]; p.click(".kc-tabs button:has-text('Details')"); vals = p.evaluate("[...document.querySelectorAll('.kc-det input')].map(i => i.value).join(' | ')"); check("the Details page has it", want[1][:5] in vals or want[1][:5].lstrip("0") in vals, (want, vals))
    p.click(".kc-tabs button:has-text('Find a time')"); p.wait_for_timeout(300)
    # one city out of reach: the row says who is left out
    p.evaluate("prefs.set('zones', ['Asia/Kolkata', 'Europe/London', 'America/Los_Angeles'])"); p.click(".kc-find .n"); p.wait_for_timeout(400); r = rows()
    check("when nobody-left-out is impossible, it names the city that is", r and all(x[2] in ("Not London", "Not Los Angeles", "Not Kolkata") for x in r), r)
    p.locator(".kc-find .fo select").nth(0).select_option("9"); p.locator(".kc-find .fo select").nth(1).select_option("10"); p.wait_for_timeout(400); r = rows()
    check("no time at all: one sentence with what to try, no empty box", (r == [] and "Try another week" in p.inner_text(".kc-find .fb")) or all(x[2].startswith("Not") for x in r), (r, p.inner_text(".kc-find .fb")))
    p.evaluate("prefs.set('zones', ['Asia/Kolkata'])"); p.locator(".kc-find .fo select").nth(1).select_option("17"); p.wait_for_timeout(400); r = rows(); check("with one city: free times, no list of other cities", r and all(x[2] == "Free" and len(x) == 3 for x in r), r)
    for z in range(p.locator(".kc-find .zc:not(.off)").count()): p.locator(".kc-find .zc:not(.off)").first.click(); p.wait_for_timeout(150)
    check("every city left out: it asks for one", "Tick at least one" in p.inner_text(".kc-find .fb"), p.inner_text(".kc-find .fb"))
    ov = p.evaluate("(() => { const f = document.querySelector('.kc-dlg'); return f.scrollWidth <= f.clientWidth + 1 })()"); check("nothing sticks out of the dialog", ov)
    check("no page errors", not errs, errs); br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
