"""The popup card: reminders (centre), early warnings and clashes (corner), a short missed notice (bar), the catch-up list,
time-change notice, and the same card style for dialogs in every theme."""
import os, sys, tempfile, json, datetime
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *

PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")

d = tempfile.mkdtemp(); P = lambda n: os.path.join(d, n)
cfg = P("cfg"); os.makedirs(cfg); os.environ["KEMPT_CONFIG_DIR"] = cfg; os.environ["KEMPT_NO_TRAY"] = "1"; os.environ["UI_EDITABLE"] = "1"
START = datetime.datetime(2026, 11, 7, 10, 0, tzinfo=datetime.timezone.utc)
MIN = 60000
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); errs = []
    ctx = br.new_context(viewport={"width": 1300, "height": 800}, timezone_id="UTC", locale="en-US")
    pg = ctx.new_page(); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.add_init_script("window.__n = []; window.Notification = function (t, o) { window.__n.push(o.body); }; Notification.permission = 'granted'; Notification.requestPermission = () => Promise.resolve('granted');")
    pg.clock.install(time=START)
    pg.goto(g.url); pg.wait_for_selector("#tabs .tab, #welcome"); pg.wait_for_timeout(800)
    # an item due in 15 minutes, made an hour ago
    pg.evaluate("""() => { const n = Date.now(); Notes.items = [{ id: (n - 3600000).toString(36) + 'aaaa', t: 'call anna', due: n + 15 * 60000, c: 'p' }]; Notes.save(); Notes.arm(); }""")
    pg.clock.run_for(4 * MIN); pg.wait_for_timeout(100)
    check("nothing yet, five minutes before the early warning", pg.locator(".kp").count() == 0)
    pg.clock.run_for(MIN + 1000); pg.wait_for_selector(".kp.corner", timeout=5000)
    t = pg.inner_text(".kp.corner")
    check("ten minutes before: a corner card with the item and its category", "IN 10 MINUTES" in t.upper() and "call anna" in t and "Personal" in t, t)
    check("it has Open, Snooze and Done, the main one last", pg.eval_on_selector_all(".kp.corner .kp-f button", "b => b.map(x => x.textContent).join()") == "Open,Snooze,Done")
    check("the card shows Kempt's own logo for the theme", pg.evaluate("[...document.querySelectorAll('.kp.corner .kp-h img')].filter(i => getComputedStyle(i).display !== 'none').length") == 1)
    pg.clock.run_for(13 * 1000); pg.wait_for_timeout(300)
    check("it goes away by itself after about twelve seconds", pg.locator(".kp.corner").count() == 0)
    pg.clock.run_for(10 * MIN); pg.wait_for_selector(".kp.center.remind", timeout=5000)
    t = pg.inner_text(".kp.center")
    check("at the time: a centre card, Happening now, with the time and the item", "HAPPENING NOW" in t.upper() and "call anna" in t and "10:15" in t, t)
    check("no browser notice while Kempt is in view", pg.evaluate("window.__n.length") == 0)
    pg.click(".kp.center .sn"); pg.wait_for_timeout(200)
    check("Snooze closes it and moves the time 10 minutes on", pg.locator(".kp.center").count() == 0 and pg.evaluate("Notes.items[0].due - Date.now()") > 9 * MIN)
    pg.clock.run_for(10 * MIN + 1000); pg.wait_for_selector(".kp.center.remind", timeout=5000)
    pg.click(".kp-x"); pg.wait_for_timeout(200)
    check("the X closes it and the item stays open", pg.locator(".kp").count() == 0 and not pg.evaluate("Notes.items[0].done"))
    pg.clock.run_for(15 * MIN + 2000); pg.wait_for_selector(".kp.bar", timeout=5000)
    check("a quarter of an hour later a slim bar says it was missed", "missed" in pg.inner_text(".kp.bar") and "call anna" in pg.inner_text(".kp.bar"))
    pg.click(".kp.bar .dn, .kp.bar .primary"); pg.wait_for_timeout(200)
    check("Done on the bar ticks it off", pg.evaluate("Notes.items[0].done") is True and pg.locator(".kp").count() == 0)
    # a clash
    pg.evaluate("""() => { const n = Date.now() + 5 * 3600000, o = Date.now() - 7200000; Notes.items = [{ id: o.toString(36) + 'bbbb', t: 'Design review', due: n, m: 60 }, { id: o.toString(36) + 'cccc', t: 'Call Ben', due: n + 30 * 60000, m: 30 }]; Notes.save(); Notes.arm(); }""")
    pg.wait_for_selector(".kp.corner.warn", timeout=5000)
    t = pg.inner_text(".kp.corner")
    check("two overlapping items: a Clash card names both", "CLASH" in t.upper() and "Design review" in t and "Call Ben" in t, t)
    n = pg.locator(".kp").count(); pg.evaluate("Notes.arm()"); pg.wait_for_timeout(200)
    check("it is said once for the same pair", pg.locator(".kp").count() == n)
    pg.click(".kp.corner .kp-x"); pg.wait_for_timeout(100)
    # early warning can be switched off; the time itself still shows
    pg.evaluate("prefs.set('popLead', 0)"); pg.evaluate("""() => { const n = Date.now(), o = n - 7200000; Notes.items = [{ id: o.toString(36) + 'dddd', t: 'late one', due: n + 20 * 60000 }]; Notes.save(); Notes.arm(); }""")
    pg.clock.run_for(12 * MIN); pg.wait_for_timeout(200)
    check("with the warning off there is no card before the time", pg.locator(".kp").count() == 0)
    pg.clock.run_for(9 * MIN); pg.wait_for_selector(".kp.center.remind", timeout=5000)
    check("and the reminder at the time still shows", "late one" in pg.inner_text(".kp.center"))
    pg.click(".kp.center .dn"); pg.wait_for_timeout(200)
    # the browser notice only when Kempt is out of sight
    pg.evaluate("prefs.set('popLead', 10); Object.defineProperty(document, 'hidden', { get: () => true, configurable: true });")
    pg.evaluate("""() => { const n = Date.now(), o = n - 7200000; Notes.items = [{ id: o.toString(36) + 'eeee', t: 'away one', due: n + 2 * 60000 }]; Notes.save(); Notes.arm(); }""")
    pg.clock.run_for(3 * MIN); pg.wait_for_timeout(300)
    check("out of sight: the one system notice is used", pg.evaluate("window.__n.length") == 1)
    pg.evaluate("delete document.hidden"); pg.evaluate("Notes.items = []; Notes.save(); Pop.cur && Pop.cur.close()")
    # catch-up when Kempt opens, once a day
    pg.evaluate("""() => { const n = Date.now(), o = n - 5 * 86400000; Notes.items = [{ id: o.toString(36) + 'ffff', t: 'Pay rent', due: n - 30 * 3600000, fired: true }, { id: o.toString(36) + 'gggg', t: 'Send invoice', due: n - 2 * 3600000 }]; prefs.set('popCatch', ''); Notes.save(); }""")
    pg.wait_for_timeout(700); pg.reload(); pg.wait_for_selector(".kp.center", timeout=15000)
    t = pg.inner_text(".kp.center")
    check("on opening, a centre card lists what was missed", "2 things were missed" in t and "Pay rent" in t and "Send invoice" in t, t)
    check("it has Open checklist, Snooze all and Done with all", pg.eval_on_selector_all(".kp.center .kp-f button", "b => b.map(x => x.textContent).join()") == "Open checklist,Snooze all,Done with all")
    pg.click(".kp.center .kp-list button >> nth=0"); pg.wait_for_timeout(300)
    check("Done on a row ticks that one off", pg.evaluate("Notes.items.filter(i => i.done).length") == 1 and pg.locator(".kp-list div").count() == 1)
    pg.click(".kp.center .kp-x"); pg.wait_for_timeout(200); pg.reload(); pg.wait_for_timeout(2500)
    check("it is not shown again on the same day", pg.locator(".kp.center").count() == 0)
    pg.evaluate("prefs.set('popCatch', 'Mon Jan 01 2001')"); pg.wait_for_timeout(500); pg.reload(); pg.wait_for_selector(".kp.center", timeout=15000)
    check("the next day it is shown again until it is dealt with", "Send invoice" in pg.inner_text(".kp.center"))
    pg.click(".kp.center .primary"); pg.wait_for_timeout(300)
    check("Done with all clears the list", pg.locator(".kp").count() == 0 and all(i["done"] for i in pg.evaluate("Notes.items")))
    # a clock change soon
    pg.evaluate("""() => { prefs.set('zones', ['America/New_York']); prefs.set('popSeen', []); }""")
    pg.clock.set_fixed_time(datetime.datetime(2026, 11, 1, 3, 0, tzinfo=datetime.timezone.utc)); pg.wait_for_timeout(300)
    pg.evaluate("Notes.tzCheck()"); pg.wait_for_selector(".kp.center", timeout=5000)
    t = pg.inner_text(".kp.center")
    check("a clock change within three days: a centre card names the city and the hour", "TIME CHANGE" in t.upper() and "New York" in t and "1 h" in t, t)
    pg.click(".kp.center .primary"); pg.wait_for_timeout(200); pg.evaluate("Notes.tzCheck()"); pg.wait_for_timeout(300)
    check("said once", pg.locator(".kp.center").count() == 0)
    # dialogs use the same card, and the light theme gets its soft shadow
    pg.evaluate("document.documentElement.dataset.theme = 'light'")
    pg.evaluate("void confirmBox('Replace “a.txt”?', 'It will be overwritten.', 'Replace', { label: 'Replace file', sev: 'err' })"); pg.wait_for_selector("#modals .modal.compact")
    check("a confirm dialog has the card header with the label and the logo", pg.inner_text("#modals .modal.compact .kp-h").strip().upper().startswith("REPLACE FILE") and pg.locator("#modals .modal.compact .kp-h img").count() == 2)
    check("with a red edge for a risky action", pg.evaluate("getComputedStyle(document.querySelector('#modals .modal.compact')).getPropertyValue('--sev')") != "" and pg.evaluate("document.querySelector('#modals .modal.compact').classList.contains('err')"))
    check("buttons: Cancel first, the main one last", pg.eval_on_selector_all("#modals .modal.compact .foot button", "b => b.map(x => x.textContent).join()") == "Cancel,Replace")
    check("the light theme has a soft shadow", "rgba(16, 24, 40" in pg.evaluate("getComputedStyle(document.querySelector('#modals .modal.compact')).boxShadow"))
    pg.keyboard.press("Escape"); pg.wait_for_timeout(200)
    # the setting
    pg.click("#btn-settings"); pg.click('.s-nav [data-p=startup]'); pg.wait_for_selector("#set-lead", state="visible")
    pg.select_option("#set-lead", "15"); pg.wait_for_timeout(200)
    check("the early warning is a setting and is kept", pg.evaluate("prefs.get('popLead')") == 15)
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
