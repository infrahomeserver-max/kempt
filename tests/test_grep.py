"""grep without commands: with something in the find bar, the funnel button (or Alt+G) asks two things (lines around each, or the
lines WITHOUT it) and opens just those lines in a tab of their own; its line numbers are the original ones, "--" separates groups
when there are lines around; double-click goes to that line in the original; Back returns; nothing typed yet says what to do."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
ok = True
def check(n, c, extra=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + (f"  {str(extra)[:300]}" if extra and not c else "")); ok &= bool(c)
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()
f = os.path.join(tempfile.mkdtemp(), "app.log")
open(f, "w").write("".join(f"2026-11-27 10:{i // 60:02}:{i % 60:02} {'ERROR db down' if i in (10, 11, 50) else 'INFO ok'} {i}\n" for i in range(100)))
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([f]); errs = []
    pg = br.new_page(viewport={"width": 1300, "height": 800}); pg.set_default_timeout(15000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_function("() => Tabs.active && Tabs.active.info"); pg.wait_for_timeout(600)
    pg.keyboard.press("Alt+g"); pg.wait_for_timeout(400)
    check("nothing typed yet: Alt+G opens the find bar and says what to do", pg.is_visible(".panel.show .find") and "Alt+G" in pg.inner_text("#toasts"))
    pg.keyboard.type("ERROR"); pg.wait_for_function("() => /3/.test(document.querySelector('.panel.show .find .cnt').textContent)")
    pg.click(".panel.show .find .grp"); pg.wait_for_selector(".gp-pop")
    check("the funnel asks only two things", pg.locator(".gp-pop .gp-ctx button").count() == 6 and pg.locator(".gp-pop .gp-inv input").count() == 1 and "3 matching lines" in pg.inner_text(".gp-pop"))
    pg.keyboard.press("Enter"); pg.wait_for_function("() => Tabs.active && Tabs.active.opt && Tabs.active.opt.grep"); pg.wait_for_timeout(600)
    txt = lambda: pg.evaluate("(async () => (await api('doc/text', { id: Tabs.active.info.id })).text)()")
    check("Enter opens just the matching lines in a new tab", txt().count("\n") == 3 and "ERROR db down 10" in txt() and "INFO" not in txt(), txt())
    nums = lambda: pg.eval_on_selector_all(".panel.show .vs-row .ln", "e => e.map(x => x.textContent).filter(Boolean)")
    check("its line numbers are the original ones (11, 12, 51)", nums()[:3] == ["11", "12", "51"], nums())
    check("the banner says what it is, with a way back", "3 of 100 lines with “ERROR”" in pg.inner_text(".panel.show .b-banner") and "Back to app.log" in pg.inner_text(".panel.show .b-banner"))
    check("it opens as a read-only view, not the editor", pg.evaluate("Tabs.active.mode") != "edit")
    check("the matches are marked", pg.locator(".panel.show .vs-row mark, .panel.show .vs-row .fm").count() >= 1 or pg.evaluate("!!Tabs.active.spec"))
    row = pg.locator(".panel.show .vs-row", has_text="ERROR db down 50"); row.dblclick(); pg.wait_for_timeout(600)
    check("double-click goes to that line in the original", pg.evaluate("Tabs.active.info.name") == "app.log" and pg.evaluate("Tabs.active.curLine") == 50, (pg.evaluate("Tabs.active.info.name"), pg.evaluate("Tabs.active.curLine")))
    # context lines and a group separator
    pg.keyboard.press("Control+f"); pg.wait_for_timeout(200); pg.keyboard.press("Alt+g"); pg.wait_for_selector(".gp-pop")
    pg.click(".gp-pop .gp-ctx button[data-n='1']"); pg.click(".gp-pop .gp-go"); pg.wait_for_function("() => Tabs.active.opt.grep && Tabs.active.opt.grep.context === 1"); pg.wait_for_timeout(600)
    t = txt().splitlines()
    check("1 line around each: neighbours, groups joined, -- between them", t[:4] == ["2026-11-27 10:00:09 INFO ok 9", "2026-11-27 10:00:10 ERROR db down 10", "2026-11-27 10:00:11 ERROR db down 11", "2026-11-27 10:00:12 INFO ok 12"] and t[4] == "--" and len(t) == 8, t)
    check("the -- line has no number", nums()[4] == "⋯", nums())
    check("the choice is remembered", pg.evaluate("prefs.get('grepCtx')") == 1)
    pg.click(".panel.show .b-banner button.primary"); pg.wait_for_timeout(300)
    check("Back returns to the original", pg.evaluate("Tabs.active.info.name") == "app.log")
    pg.keyboard.press("Control+f"); pg.wait_for_timeout(200); pg.keyboard.press("Alt+g"); pg.wait_for_selector(".gp-pop")
    pg.click(".gp-pop .gp-ctx button[data-n='0']"); pg.check(".gp-pop .gp-inv input"); pg.click(".gp-pop .gp-go")
    pg.wait_for_function("() => Tabs.active.opt.grep && Tabs.active.opt.grep.invert"); pg.wait_for_timeout(500)
    check("the lines WITHOUT it (like grep -v)", txt().count("\n") == 97 and "ERROR" not in txt() and "without" in pg.inner_text(".panel.show .b-banner"))
    pg.keyboard.press("Escape"); pg.keyboard.press("Escape")
    pg.evaluate("Tabs.activate(Tabs.list.find(t => t.info && t.info.name === 'app.log'))"); pg.wait_for_timeout(300)
    pg.keyboard.press("Control+f"); pg.wait_for_timeout(200); pg.keyboard.press("Alt+g"); pg.wait_for_selector(".gp-pop"); pg.keyboard.press("Escape"); pg.wait_for_timeout(200)
    check("Escape closes the little box", pg.locator(".gp-pop").count() == 0)
    check("no page errors", not errs, errs)
    br.close()
g.p.kill()
print("\n%s" % ("all passed" if ok else "FAILED")); sys.exit(0 if ok else 1)
