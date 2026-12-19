"""World clock: flat colours, best times, copy as message, calendar file, quick convert, shared working hours."""
import os, sys
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *

PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")

os.environ["UI_EDITABLE"] = "1"
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); errs = []
    ctx = br.new_context(viewport={"width": 1600, "height": 1200}, accept_downloads=True); pg = ctx.new_page(); pg.set_default_timeout(20000)
    pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(1000)
    pg.evaluate("prefs.set('zones', ['Asia/Kolkata','UTC','America/New_York','Asia/Tokyo'])")
    pg.evaluate("document.getElementById('btn-clock').click()"); pg.wait_for_selector(".wc .hero"); pg.wait_for_timeout(1200)
    # flat colours by default
    check("default colours are flat", pg.evaluate("getComputedStyle(document.querySelector('.wc')).getPropertyValue('--nt').trim()") in ("#222830", "#dde1e8"))
    check("seasons are still a choice", pg.evaluate("Object.keys(WC.SEASONS).includes('summer')"))
    # best times
    pg.wait_for_selector(".wc .tbest .sb"); n = pg.locator(".wc .tbest .sb").count()
    check("up to three suggestions", 1 <= n <= 3, n)
    check("each says how many zones are working", "working" in pg.inner_text(".wc .tbest .sb"))
    check("suggestions are in working hours for the most zones", pg.evaluate("""(() => { const b = document.querySelector('.wc .sbest .sb'); const t = +b.dataset.t, c = FIND.cfg(); return ['Asia/Kolkata','UTC','America/New_York','Asia/Tokyo'].filter(z => FIND.ok([z], c, t, 60)).length >= 2; })()"""))
    pg.click(".wc .tbest .sb"); pg.wait_for_timeout(300)
    check("clicking a suggestion moves the planner to it", pg.evaluate("Tabs.active.ref") == pg.evaluate("+document.querySelector('.wc .sbest .sb').dataset.t"))
    check("the chosen suggestion is marked", pg.locator(".wc .tbest .sb.on").count() == 1)
    # meeting length and working hours are saved and shared with the calendar's Find a time
    pg.click(".wc :is(.tt,.sc2)[data-t=best]"); pg.wait_for_selector(".wc .ov.rel"); pg.wait_for_timeout(200)
    pg.select_option(".wc .sl", "30"); pg.wait_for_timeout(200)
    check("length is saved", pg.evaluate("(prefs.get('meet')||{}).len") == 30)
    pg.select_option(".wc .wa2", "10"); pg.select_option(".wc .wb2", "18"); pg.wait_for_timeout(300)
    check("working hours are the shared setting", pg.evaluate("FIND.cfg().from + '-' + FIND.cfg().to") == "10-18")
    check("legend shows the hours", pg.inner_text(".wc .whr") == "10–18")
    check("strip cells follow the hours", pg.evaluate("""(() => { const t = Tabs.active, z = t.zone(), st = document.querySelector('.wc .zrow[data-z="'+z+'"] .strip'); const cells = [...st.children]; const k = cells.findIndex((c, i) => Math.floor(WC.mins(z, t.t0 + i * 3600000) / 60) === 12 && !c.classList.contains('o')); return cells[k].classList.contains('w'); })()"""))
    pg.select_option(".wc .wa2", "20"); pg.wait_for_timeout(200)
    check("start after end moves the end", pg.evaluate("FIND.cfg().to > FIND.cfg().from"))
    pg.select_option(".wc .wa2", "9"); pg.select_option(".wc .wb2", "17"); pg.select_option(".wc .sl", "60"); pg.wait_for_timeout(200)
    pg.keyboard.press("Escape"); pg.wait_for_timeout(700)
    # copy as message
    pg.evaluate("Tabs.active.ref = Date.UTC(2027, 0, 12, 9, 30); Tabs.active.update()"); pg.wait_for_timeout(200)
    msg = pg.evaluate("Tabs.active.message()")
    check("message names every zone", all(w in msg for w in ["Kolkata", "UTC", "New York", "Tokyo"]), msg)
    check("message first line is the meeting day", msg.startswith("Meeting: "), msg)
    check("message shows the length as a range", "–" in msg.split("\n")[1], msg)
    # calendar file
    with pg.expect_download() as dl: pg.click(".wc .sics")
    d = dl.value; txt = open(d.path(), newline="").read()
    check("file is named meeting.ics", d.suggested_filename == "meeting.ics")
    check("file is a calendar event", "BEGIN:VEVENT" in txt and "END:VCALENDAR" in txt and "\r\n" in txt)
    check("start and end are in UTC", "DTSTART:20270112T093000Z" in txt and "DTEND:20270112T103000Z" in txt, txt)
    check("description lists the zones", "Tokyo" in txt)
    # quick convert
    pg.click(".wc :is(.tt,.sc2)[data-t=conv]"); pg.wait_for_selector(".wc .ov.rel"); pg.wait_for_timeout(200)
    pg.fill(".wc .cvi", "10:00 Tokyo"); pg.wait_for_timeout(300)
    rows = pg.evaluate("[...document.querySelectorAll('.wc .cvr .cr')].map(r => r.innerText.replace(/\\s+/g,' '))")
    check("first row is the typed place", rows and rows[0].startswith("Tokyo 10:00"), rows)
    check("other zones follow", any(r.startswith("UTC 01:00") for r in rows), rows)
    check("a day before is said", any("Kolkata 06:30" in r for r in rows), rows)
    pg.fill(".wc .cvi", "3pm PST"); pg.wait_for_timeout(300)
    rows = pg.evaluate("[...document.querySelectorAll('.wc .cvr .cr')].map(r => r.innerText.replace(/\\s+/g,' '))")
    check("12-hour input with a zone name works", rows and "15:00" in rows[0], rows)
    pg.fill(".wc .cvi", "banana"); pg.wait_for_timeout(200)
    check("nonsense gets a hint, not an error", "Type a time" in pg.inner_text(".wc .cvr"))
    pg.fill(".wc .cvi", "9am Atlantis"); pg.wait_for_timeout(200)
    check("unknown place is explained", "No place matches" in pg.inner_text(".wc .cvr"))
    pg.fill(".wc .cvi", ""); pg.wait_for_timeout(100)
    check("clearing the box clears the result", pg.locator(".wc .cvr .cr").count() == 0)
    pg.keyboard.press("Escape"); pg.wait_for_timeout(700)
    # city cards
    pg.evaluate("Tabs.active.ref = Date.UTC(2027, 0, 12, 9, 30); Tabs.active.update()"); pg.wait_for_timeout(300)
    cards = pg.evaluate("[...document.querySelectorAll('.wc .cc')].map(c => c.dataset.z.split('/').pop() + '|' + c.querySelector('.ct').textContent + '|' + c.querySelector('.ctx').textContent)")
    check("one card per city", len(cards) == 4, cards)
    d = {c.split("|")[0]: c.split("|")[1:] for c in cards}
    check("Kolkata is working, 2 h left", d.get("Kolkata") == ["15:00", "Working · ends in 2 h"], d)
    check("UTC is working, 7 h 30 min left", d.get("UTC") == ["09:30", "Working · ends in 7 h 30 min"], d)
    check("New York is asleep", d.get("New_York", [0, ""])[1].startswith("Asleep"), d)
    check("Tokyo is after hours", d.get("Tokyo", [0, ""])[1] == "After hours", d)
    check("this computer's card is marked", pg.locator(".wc .cc.home").count() == 1)
    pg.evaluate("Tabs.active.ref = Date.UTC(2027, 0, 16, 9, 30); Tabs.active.update()"); pg.wait_for_timeout(300)
    check("a Saturday is a day off", "Day off" in pg.inner_text(".wc .cc >> nth=1"), pg.inner_text(".wc .cc >> nth=1"))
    wbar = pg.evaluate("(() => { const i = document.querySelector('.wc .cc .cb i'); return [i.style.left, i.style.width]; })()")
    check("the bar shows the working hours", wbar == ["37.5%", "33.3333%"], wbar)
    check("no page errors", not errs, errs)
    print(f"{PASS} passed, {FAIL} failed")
    br.close(); g.stop() if hasattr(g, "stop") else None
sys.exit(1 if FAIL else 0)
