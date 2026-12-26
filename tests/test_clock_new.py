"""World clock: live seconds, long timeline, tool tiles, company holidays and weekend days."""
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
    pg = br.new_page(viewport={"width": 1600, "height": 1000}); pg.set_default_timeout(20000)
    pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(1000); pg.evaluate("document.getElementById('btn-clock').click()"); pg.wait_for_selector(".wc .hero"); pg.wait_for_timeout(1200)
    t1 = pg.inner_text(".wc .hc1"); pg.wait_for_timeout(2200); t2 = pg.inner_text(".wc .hc1")
    check("big clock shows seconds and ticks", t1 != t2 and t1.count(":") == 2, (t1, t2))
    check("zone rows show seconds", pg.inner_text(".wc .zrow .tm b").count(":") == 2)
    w = pg.evaluate("document.querySelector('.wc .grid').getBoundingClientRect().width")
    check("page uses the full width", w > 1400, w)
    check("nine tool tiles and five at-a-glance cards, none open", pg.locator(".wc .tt, .wc .sc2").count() == 14 and pg.locator(".wc .ov:not([hidden])").count() == 0)
    # the holidays tool opens (the tile grows into the working area) and closes again
    pg.click(".wc :is(.tt,.sc2)[data-t=hol]"); pg.wait_for_selector(".wc .ov.rel"); pg.wait_for_timeout(200)
    check("the tool is open and shows its title", pg.inner_text(".wc .ovt") == "Holidays" and pg.locator(".wc .tg:visible").count() == 0)
    # company holidays: add, scope, import, hide a built-in, weekend days
    pg.select_option(".wc .hc", "IN"); pg.fill(".wc .hd", "2027-03-10"); pg.fill(".wc .hn", "Founders day"); pg.select_option(".wc .hs", "IN"); pg.click(".wc .hgo")
    pg.click(".wc .hbulk"); pg.fill(".wc .hta", "2027-04-01 Offsite\n15/08/2027, Company day\nnot a date"); pg.click(".wc .hdo"); pg.wait_for_timeout(300)
    own = pg.evaluate("HOL.custom()")
    check("own holidays added and imported", len(own) == 3 and own[0]["c"] == "IN", own)
    check("bad import lines stay in the box", pg.input_value(".wc .hta").strip() == "not a date")
    check("scoped holiday applies only to its country", pg.evaluate("HOL.on('2027-03-10','IN').join()") == "Founders day" and pg.evaluate("HOL.on('2027-03-10','US').length") == 0)
    n0 = pg.locator(".wc .hl:not(.hl2) > div").count(); first = pg.inner_text(".wc .hl:not(.hl2) .hnm >> nth=0"); pg.click(".wc .hhide >> nth=0"); pg.wait_for_timeout(200)
    check("a built-in holiday can be hidden", pg.locator(".wc .hl:not(.hl2) > div").count() < n0 and not pg.evaluate("(nm) => { const t = new Date(); for (let i = 0; i < 400; i++) { const d = new Date(t.getFullYear(), t.getMonth(), t.getDate() + i); const iso = d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0'); if (HOL.on(iso, 'IN').some(x => x.indexOf(nm) === 0)) return true; } return false; }", first), first)
    pg.click(".wc .hrest"); pg.wait_for_timeout(200)
    check("and restored", pg.evaluate("(nm) => { const t = new Date(); for (let i = 0; i < 400; i++) { const d = new Date(t.getFullYear(), t.getMonth(), t.getDate() + i); const iso = d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0'); if (HOL.on(iso, 'IN').some(x => x.indexOf(nm) === 0)) return true; } return false; }", first))
    pg.check(".wc .hwe input[data-d='5']"); pg.wait_for_timeout(200)
    check("weekend days are configurable", pg.evaluate("HOL.weekend()") == [0, 5, 6])
    pg.locator(".wc .hdl >> nth=0").click(); pg.wait_for_timeout(200)
    check("a company holiday can be removed", len(pg.evaluate("HOL.custom()")) == 2)
    check("meeting finder lives in the calendar now", pg.locator(".wc .meet").count() == 0)
    pg.evaluate("document.activeElement.blur()"); pg.keyboard.press("Escape"); pg.wait_for_timeout(700)
    check("Escape closes the tool and the tiles come back", pg.locator(".wc .tg:visible").count() == 1 and pg.locator(".wc .ov:not([hidden])").count() == 0)
    pg.click(".wc :is(.tt,.sc2)[data-t=hol]"); pg.wait_for_selector(".wc .ov.rel"); pg.wait_for_timeout(200)
    pg.evaluate("prefs.set('dfmt', 'dmy/'); Tabs.list.find(x => x.kind === 'clock').holidays()"); pg.wait_for_timeout(200)
    txt = pg.inner_text(".wc .hl2")
    import re as _re
    check("holiday date format setting applies", bool(_re.search(r"\b\d\d/\d\d/\d{4}\b", txt)), txt[:120])
    check("add row sits above the company list", pg.evaluate("(()=>{const a=document.querySelector('.wc .hadd').getBoundingClientRect().top,l=document.querySelector('.wc .hl2').getBoundingClientRect().top;return a<l})()"))
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
