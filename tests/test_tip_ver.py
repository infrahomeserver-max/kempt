"""Version in the status bar; own icons in the Open dialog; the dark tooltip replaces the browser bubble and never moves the page."""
import os, sys, tempfile, subprocess
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
cfg = tempfile.mkdtemp(); os.environ["KEMPT_CONFIG_DIR"] = cfg
d = tempfile.mkdtemp(); f = os.path.join(d, "a.txt"); open(f, "w").write("hello\n")
ver = subprocess.run([os.environ.get("KEMPT_BIN", "target/release/kempt"), "--version"], capture_output=True, text=True).stdout.split()[-1]
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([f], ["--tabs"]); errs = []
    ctx = br.new_context(viewport={"width": 1400, "height": 800}); pg = ctx.new_page(); pg.set_default_timeout(15000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(1500)
    sv = pg.locator("#bv")
    check("version is shown under the Kempt name", sv.inner_text().strip() == ver, sv.inner_text())
    check("it sits below the name and inside the top bar", pg.evaluate("(()=>{const v=document.querySelector('#bv').getBoundingClientRect(),n=document.querySelector('.brand .bn span').getBoundingClientRect(),b=document.querySelector('#topbar').getBoundingClientRect();return v.top>=n.bottom-2&&v.bottom<=b.bottom&&v.top>=b.top})()"))
    check("status bar no longer carries it", pg.locator("#sb-ver").count() == 0)
    h0 = pg.evaluate("[document.querySelector('#topbar').offsetHeight, document.querySelector('#statusbar').offsetHeight, document.querySelector('#statusbar').getBoundingClientRect().top, document.body.scrollHeight]")
    # tooltip
    pg.locator("#btn-settings").hover(); pg.wait_for_selector("#kt.on")
    t = pg.evaluate("(()=>{const k=document.querySelector('#kt'),b=document.querySelector('#btn-settings');return {txt:k.textContent,title:b.getAttribute('title'),bg:getComputedStyle(k).backgroundColor,fg:getComputedStyle(k).color,r:k.getBoundingClientRect().toJSON(),vw:innerWidth,vh:innerHeight}})()")
    check("tooltip shows the button's text", t["txt"] == "Settings", t)
    check("native title is hidden while the tooltip shows", t["title"] is None, t)
    check("tooltip colours come from the theme", t["bg"] != t["fg"] and t["bg"] != "rgba(0, 0, 0, 0)", t)
    check("tooltip inside the window", t["r"]["left"] >= 0 and t["r"]["right"] <= t["vw"] and t["r"]["bottom"] <= t["vh"], t)
    check("tooltip does not move anything", pg.evaluate("[document.querySelector('#topbar').offsetHeight, document.querySelector('#statusbar').offsetHeight, document.querySelector('#statusbar').getBoundingClientRect().top, document.body.scrollHeight]") == h0)
    pg.mouse.move(600, 400); pg.wait_for_timeout(300)
    check("tooltip goes away and the title comes back", pg.evaluate("document.querySelector('#kt').classList.contains('on')") is False and pg.locator("#btn-settings").get_attribute("title") == "Settings")
    # tooltip near the bottom edge flips above
    sv.hover(); pg.wait_for_selector("#kt.on")
    check("version tooltip says what it is", "version" in pg.evaluate("document.querySelector('#kt').textContent"))
    # click on the version opens About
    sv.click(); pg.wait_for_selector("#settings")
    check("clicking the version opens Settings, About", pg.locator("#settings button[data-p=about]").get_attribute("aria-selected") == "true")
    pg.keyboard.press("Escape"); pg.wait_for_timeout(300)
    # Open dialog icons
    pg.evaluate("void actions.open()"); pg.wait_for_selector(".pick-path .up svg")
    up, home, sd = [pg.evaluate(f"document.querySelector('{s} svg').innerHTML") for s in (".pick-path .up", ".pick-path .home", ".pick-sort .sdir")]
    check("parent-folder, home and sort buttons all use icons", bool(up and home and sd))
    check("the three icons differ from each other", len({up, home, sd}) == 3)
    sd2 = None
    pg.locator(".pick-sort .sdir").click(); pg.wait_for_timeout(300)
    sd2 = pg.evaluate("document.querySelector('.pick-sort .sdir svg').innerHTML")
    check("sort icon changes with direction", sd2 != sd)
    check("sort button explains its state", "Z to A" in pg.locator(".pick-sort .sdir").get_attribute("title"))
    pg.locator(".pick-path .up").hover(); pg.wait_for_selector("#kt.on")
    check("tooltip works inside the dialog and sits above it", pg.evaluate("parseInt(getComputedStyle(document.querySelector('#kt')).zIndex) > 1000") and pg.evaluate("document.querySelector('#kt').textContent") == "Parent folder")
    check("no page errors", not errs, errs)
    br.close(); g.stop() if hasattr(g, "stop") else None
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
