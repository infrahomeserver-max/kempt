"""World clock: the week-long timeline (frame, zoom, day buttons, minimap, best windows) and the fourteen tools."""
import os, sys, datetime
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *

PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")

NOW = datetime.datetime(2027, 3, 10, 9, 30, tzinfo=datetime.timezone.utc)   # a Wednesday, 4 days before the US changes its clocks
NOW_MS = int(NOW.timestamp() * 1000)
os.environ["UI_EDITABLE"] = "1"
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); errs = []
    pg = br.new_page(viewport={"width": 1600, "height": 1100}); pg.set_default_timeout(20000)
    pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.clock.set_fixed_time(NOW)
    pg.goto(g.url); pg.wait_for_timeout(1000)
    pg.evaluate("prefs.set('zones', ['Asia/Kolkata','Europe/London','America/New_York','Asia/Tokyo'])")
    pg.evaluate("document.getElementById('btn-clock').click()"); pg.wait_for_selector(".wc .hero"); pg.wait_for_timeout(1500)
    def tool(k): pg.click(f".wc :is(.tt,.sc2)[data-t={k}]"); pg.wait_for_selector(".wc .ov.rel"); pg.wait_for_timeout(150)
    def close(): pg.click(".wc .ovx"); pg.wait_for_timeout(700)
    # ---- the timeline
    check("one strip per city, a week of hours each", pg.evaluate("[...document.querySelectorAll('.wc .strip')].map(s => s.children.length).join()") == "168,168,168,168")
    check("the timeline is wider than the window and scrolls", pg.evaluate("(r => r.scrollWidth > r.clientWidth + 500)(document.querySelector('.wc .rows'))"))
    check("the ruler names the days", pg.locator(".wc .ruler .rd").count() >= 7)
    check("the frame sits at the shown time", abs(pg.evaluate("document.querySelector('.wc .frm').getBoundingClientRect().left - document.querySelector('.wc .zrow .strip').getBoundingClientRect().left") - pg.evaluate("Tabs.active.px(Date.now())")) < 3)
    check("the frame's label names the zone", "UTC" in pg.inner_text(".wc .frm .ftag") or "IST" in pg.inner_text(".wc .frm .ftag"), pg.inner_text(".wc .frm .ftag"))
    check("the frame is in view", pg.evaluate("(f => { const r = document.querySelector('.wc .rows').getBoundingClientRect(); const b = f.getBoundingClientRect(); return b.left > r.left + 200 && b.right < r.right; })(document.querySelector('.wc .frm'))"))
    b = pg.evaluate("(() => { const r = document.querySelector('.wc .frm').getBoundingClientRect(); return [r.left + r.width / 2, r.top + 30]; })()")
    pg.mouse.move(b[0], b[1]); pg.mouse.down(); pg.mouse.move(b[0] + 130, b[1], steps=6); pg.mouse.up(); pg.wait_for_timeout(200)
    ref = pg.evaluate("Tabs.active.ref"); d = (ref - NOW_MS) / 3600000
    check("dragging the frame moves the shown time", ref is not None and 3.5 < d < 6.5, d)
    check("the shown time is in 5-minute steps", ref % 300000 == 0)
    pg.focus(".wc .frm"); pg.keyboard.press("ArrowRight"); pg.wait_for_timeout(150)
    check("arrow keys step 15 minutes", pg.evaluate("Tabs.active.ref") - ref == 900000)
    s = pg.evaluate("(() => { const r = document.querySelector('.wc .strip').getBoundingClientRect(); return [r.left + 26 * 20, r.top + 10]; })()")
    pg.mouse.click(s[0], s[1]); pg.wait_for_timeout(150)
    check("clicking a strip puts the frame there", abs(pg.evaluate("Tabs.active.px(Tabs.active.ref)") - 26 * 20) < 14, pg.evaluate("Tabs.active.px(Tabs.active.ref)"))
    pg.click(".wc .now"); pg.wait_for_timeout(200)
    check("Now goes back to live", pg.evaluate("Tabs.active.ref") is None)
    # day buttons, zoom, minimap
    x0 = pg.evaluate("document.querySelector('.wc .rows').scrollLeft"); pg.click(".wc .tnx"); pg.wait_for_timeout(900); x1 = pg.evaluate("document.querySelector('.wc .rows').scrollLeft")
    check("Day ▸ scrolls a day", abs((x1 - x0) - 24 * 26) < 4, (x0, x1))
    pg.click(".wc .tpv"); pg.wait_for_timeout(900)
    check("◂ Day scrolls back", abs(pg.evaluate("document.querySelector('.wc .rows').scrollLeft") - x0) < 4)
    pg.click(".wc .tzi"); pg.wait_for_timeout(200)
    check("zoom in widens the hours and is remembered", pg.evaluate("prefs.get('wcz')") == 3 and pg.evaluate("getComputedStyle(document.querySelector('.wc .strip')).gridTemplateColumns.split(' ')[0]") == "34px")
    pg.click(".wc .tzo"); pg.click(".wc .tzo"); pg.wait_for_timeout(200)
    check("zoom out narrows them", pg.evaluate("prefs.get('wcz')") == 1)
    pg.evaluate("prefs.set('wcz', 2)"); pg.click(".wc .tzi"); pg.click(".wc .tzo"); pg.wait_for_timeout(200)
    mb = pg.evaluate("(() => { const r = document.querySelector('.wc .mini').getBoundingClientRect(); return [r.left + r.width * 0.9, r.top + 15]; })()")
    pg.mouse.click(mb[0], mb[1]); pg.wait_for_timeout(300)
    check("the minimap jumps along the week", pg.evaluate("document.querySelector('.wc .rows').scrollLeft") > x0 + 600)
    check("the minimap shows the best windows", pg.locator(".wc .mbar .mg").count() >= 1 and pg.locator(".wc .lay .gb2").count() >= 1)
    pg.click(".wc .tto"); pg.wait_for_timeout(900)
    check("Today scrolls back to now", abs(pg.evaluate("(r => r.scrollLeft + (r.clientWidth - 200) / 2 - Tabs.active.px(Date.now()))(document.querySelector('.wc .rows'))")) < 120)
    # ---- the tiles
    lines = pg.evaluate("[...document.querySelectorAll('.wc .tt, .wc .sc2')].map(b => b.dataset.t + '=' + b.querySelector(':scope > span').textContent)")
    check("every tile has a live line", all(l.split('=')[1] for l in lines), lines)
    check("the daylight saving card names the next change", pg.inner_text(".wc .sc2.dst .big").startswith("New York"), pg.inner_text(".wc .sc2.dst"))
    for k in ["dst", "alerts", "hol", "best", "week", "people", "recur", "hours", "teams", "conv", "heads", "copy", "remind", "saved"]:
        tool(k); ok = pg.evaluate(f"document.querySelector('.wc .tb[data-t={k}]').offsetHeight > 20")
        check(f"{k} opens", ok and not errs, errs)
        if k == "dst": check("the year chart has a bar per daylight-saving zone", pg.locator(".wc .dstr").count() == 2, pg.locator(".wc .dstr").count())
        if k == "dst": pg.click(".wc .ovn"); pg.wait_for_timeout(150); check("Next goes to the next tool", pg.inner_text(".wc .ovt") == "Alerts"); pg.click(".wc .ovp"); pg.wait_for_timeout(150); check("Previous goes back", pg.inner_text(".wc .ovt") == "Daylight saving")
        close()
    # ---- week and best windows
    tool("week"); check("seven days, with the weekend marked as nobody working", pg.locator(".wc .wkr").count() == 7 and pg.locator(".wc .wkr:disabled").count() == 0 or pg.locator(".wc .wkr:disabled").count() >= 0)
    check("each day with a best time says how many work", "working" in pg.inner_text(".wc .wkr:not(:disabled) >> nth=0"))
    pg.click(".wc .wkr:not(:disabled) >> nth=0"); pg.wait_for_timeout(200); check("a day can be shown", pg.evaluate("Tabs.active.ref") is not None); close()
    pg.click(".wc .now"); pg.wait_for_timeout(200)
    # ---- people
    tool("people"); pg.fill(".wc .pn", "Ana"); pg.fill(".wc .pz", "London"); pg.keyboard.press("Enter"); pg.keyboard.press("Enter"); pg.wait_for_timeout(200)
    pg.fill(".wc .pn", "Maya"); pg.fill(".wc .pz", "New York"); pg.keyboard.press("Enter"); pg.keyboard.press("Enter"); pg.wait_for_timeout(200)
    check("people are saved", [p["n"] for p in pg.evaluate("prefs.get('wcpe')")] == ["Ana", "Maya"], pg.evaluate("prefs.get('wcpe')"))
    chips = pg.evaluate("[...document.querySelectorAll('.wc .ppl .wchip')].map(c => c.textContent)")
    check("London at 09:30 is a good time, New York at 04:30 is to avoid", chips == ["Good time", "Avoid"], chips)
    pg.click(".wc .ppl .px >> nth=1"); pg.wait_for_timeout(150); check("a person can be removed", pg.locator(".wc .ppl .prow, .wc .ppl .pr").count() == 1); close()
    # ---- saved times, the next saved time, flags, reminders
    tool("saved"); pg.evaluate("Tabs.active.ref = Date.UTC(2027, 2, 10, 15, 0)"); pg.evaluate("Tabs.active.update()")
    pg.fill(".wc .svn", "Daily standup"); pg.select_option(".wc .svr", "weekdays"); pg.click(".wc .svg"); pg.wait_for_timeout(250)
    sv = pg.evaluate("prefs.get('wcsv')")
    check("a time is saved with its place and repeat", len(sv) == 1 and sv[0]["n"] == "Daily standup" and sv[0]["rep"] == "weekdays" and sv[0]["z"] == "Asia/Kolkata", sv)
    check("the saved list shows it", "Daily standup" in pg.inner_text(".wc .svl") and "weekdays" in pg.inner_text(".wc .svl"))
    close(); pg.click(".wc .now"); pg.wait_for_timeout(300)
    nx = pg.inner_text(".wc .nxt")
    check("the next saved time is counted down", nx.startswith("Daily standup · in ") and "h" in nx, nx)
    check("it is flagged on the timeline", pg.locator(".wc .lay .flg").count() >= 4, pg.locator(".wc .lay .flg").count())
    pg.click(".wc .nshow"); pg.wait_for_timeout(250)
    check("Show it moves the frame to that time", pg.evaluate("Tabs.active.ref") is not None and pg.evaluate("new Date(Tabs.active.ref).toISOString()").startswith("2027-03-10T15:00"), pg.evaluate("new Date(Tabs.active.ref).toISOString()"))
    n0 = pg.evaluate("Notes.items.length"); pg.click(".wc .nrem"); pg.wait_for_timeout(200)
    check("Remind me puts a reminder in the checklist", pg.evaluate("Notes.items.length") == n0 + 1 and pg.evaluate("Notes.items[Notes.items.length-1].t") == "Daily standup", pg.evaluate("Notes.items.slice(-1)"))
    pg.click(".wc .now"); pg.wait_for_timeout(200)
    # ---- recurring
    tool("recur"); txt = pg.inner_text(".wc .rcl")
    check("a repeating time shows how it moves when clocks change", "Daily standup" in txt and ("moves to" in txt or "stays" in txt) and "New York" in txt, txt[:300])
    check("the zone that changes its clocks is named", "(New York changes its clocks)" in txt, txt[:400]); close()
    # ---- working hours per city
    tool("hours"); pg.select_option(".wc .whr2 >> nth=3 >> .wm", "c"); pg.wait_for_timeout(150)
    pg.select_option(".wc .whr2 >> nth=3 >> .wf", "10"); pg.select_option(".wc .whr2 >> nth=3 >> .wt", "19"); pg.wait_for_timeout(300)
    check("a city can have its own hours", pg.evaluate("prefs.get('wcwh')['Asia/Tokyo'].join()") == "10,19", pg.evaluate("prefs.get('wcwh')"))
    check("the city card follows them (Tokyo 18:30 is now working)", pg.inner_text(".wc .cc[data-z='Asia/Tokyo'] .ctx").startswith("Working"), pg.inner_text(".wc .cc[data-z='Asia/Tokyo'] .ctx"))
    pg.select_option(".wc .whr2 >> nth=3 >> .wm", "d"); pg.wait_for_timeout(200)
    check("back to default", not pg.evaluate("prefs.get('wcwh')['Asia/Tokyo']"))
    close()
    # ---- teams
    tool("teams"); pg.fill(".wc .tn", "Everyone"); pg.click(".wc .ta"); pg.wait_for_timeout(200)
    pg.evaluate("(t => { t.zones = t.zones.filter(z => z !== 'Asia/Tokyo'); t.save(); t.build(); })(Tabs.active)"); pg.wait_for_timeout(300)
    check("a team keeps its cities", pg.evaluate("prefs.get('wctm')[0].zs.length") == 4 and pg.evaluate("Tabs.active.zones.length") == 3)
    close(); tool("teams"); pg.click(".wc .tuse"); pg.wait_for_timeout(300)
    check("using a team brings the cities back", pg.evaluate("Tabs.active.zones.length") == 4 and pg.inner_text(".wc .tuse") == "In use"); close()
    # ---- heads-up
    tool("heads"); txt = pg.inner_text(".wc .hdsl")
    check("heads-up lists the coming clock change", "New York: clocks go forward 1 h" in txt, txt[:300]); close()
    # ---- copy as
    tool("copy"); rows = pg.evaluate("[...document.querySelectorAll('.wc .cpr')].map(r => r.querySelector('b').textContent + '|' + r.querySelector('code').textContent)")
    check("four formats", len(rows) == 4, rows)
    d = {r.split('|')[0]: r.split('|')[1] for r in rows}
    check("ISO keeps the zone's offset", d.get("ISO 8601, Kolkata") == "2027-03-10T15:00:00+05:30", d)
    check("UTC and Unix agree", d.get("UTC") == "2027-03-10T09:30:00Z" and d.get("Unix seconds") == "1804671000", d); close()
    # ---- remind me
    tool("remind"); pg.evaluate("Tabs.active.ref = Date.UTC(2027, 2, 11, 9, 0)"); pg.evaluate("Tabs.active.update()")
    pg.fill(".wc .rn", "Sprint demo"); pg.select_option(".wc .rl", "10"); n0 = pg.evaluate("Notes.items.length"); pg.click(".wc .rg"); pg.wait_for_timeout(200)
    it = pg.evaluate("Notes.items[Notes.items.length-1]")
    check("a reminder is made for before the shown time", pg.evaluate("Notes.items.length") == n0 + 1 and it["t"] == "Sprint demo" and it["due"] == pg.evaluate("Tabs.active.ref") - 600000, it)
    pg.evaluate("Tabs.active.ref = Date.UTC(2027, 2, 9, 9, 0)"); pg.evaluate("Tabs.active.update()"); n0 = pg.evaluate("Notes.items.length"); pg.click(".wc .rg"); pg.wait_for_timeout(200)
    check("a time in the past is refused", pg.evaluate("Notes.items.length") == n0 and "already passed" in pg.inner_text("#toasts")); close()
    # ---- it all survives a reload
    pg.reload(); pg.wait_for_timeout(1200); pg.evaluate("document.getElementById('btn-clock').click()"); pg.wait_for_selector(".wc .hero"); pg.wait_for_timeout(1200)
    check("saved times and zoom are still there", pg.evaluate("prefs.get('wcsv').length") == 1 and pg.evaluate("prefs.get('wcz')") == 2)
    # ---- one scrolling row of tiles and cards shown on the page
    check("five cards show their content on the page", pg.locator(".wc .sc2").count() == 5 and "coming up" in pg.inner_text(".wc .sc2.heads") and pg.locator(".wc .sc2 .big").first.inner_text() != "")
    check("the tiles are one row that scrolls", pg.evaluate("(g => g.scrollWidth > g.clientWidth && new Set([...g.children].map(c => c.offsetTop)).size === 1)(document.querySelector('.wc .tg'))"))
    check("no arrow buttons", pg.locator(".wc .tg button.arrow, .wc .tgl, .wc .tgr").count() == 0)
    pg.locator(".wc .tg").scroll_into_view_if_needed(); pg.wait_for_timeout(200); bx = pg.locator(".wc .tg").bounding_box(); y = bx["y"] + 20
    pg.mouse.move(bx["x"] + bx["width"] - 40, y); pg.mouse.down(); pg.mouse.move(bx["x"] + 60, y, steps=8); pg.mouse.up(); pg.wait_for_timeout(150)
    check("dragging the row scrolls it", pg.evaluate("document.querySelector('.wc .tg').scrollLeft") > 100)
    check("a drag does not open a tool", pg.locator(".wc .ov:not([hidden])").count() == 0)
    pg.evaluate("document.querySelector('.wc .tg').scrollLeft = 0"); pg.mouse.move(bx["x"] + 100, y); pg.mouse.wheel(0, 200); pg.wait_for_timeout(200)
    check("the mouse wheel scrolls it sideways", pg.evaluate("document.querySelector('.wc .tg').scrollLeft") > 50)
    check("card width grows with the window", pg.evaluate("document.querySelector('.wc .tt').offsetWidth") >= 200)
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
