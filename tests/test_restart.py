"""After an update replaced the program file, a running Kempt notices it, says so, and restarts itself on the same address."""
import json, os, re, shutil, subprocess, sys, tempfile, time
sys.path.insert(0, os.path.dirname(__file__))
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.environ.get("KEMPT_BIN") or os.path.join(ROOT, "target", "release", "kempt")
tmp = tempfile.mkdtemp(); exe = os.path.join(tmp, "kempt"); shutil.copy(SRC, exe)
os.environ["KEMPT_BIN"] = exe; os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp(); os.environ["KEMPT_NO_TRAY"] = "1"; os.environ["KEMPT_STALE_ANY_VERSION"] = "1"
import api_common as T
from api_common import check, Server
s = Server([])
check("no restart is asked for while the file is unchanged", s.api("service/stale")["version"] is None)
# the installer replaces the file (write a new file, then rename it over the old one, as dpkg and install.sh do)
new = exe + ".new"; shutil.copy(SRC, new)
with open(new, "ab") as f: f.write(b"\0" * 16)
os.chmod(new, 0o755); os.replace(new, exe)
v = s.api("service/stale")["version"]
check("the replaced file is noticed and its version is reported", bool(v) and re.fullmatch(r"\d+\.\d+\.\d+", v), v)
# the page: one note, in places that do not move the content
from playwright.sync_api import sync_playwright
with sync_playwright() as pw:
    br = pw.chromium.launch(); pg = br.new_page(viewport={"width": 1300, "height": 800}); pg.set_default_timeout(30000)
    pg.goto(f"http://127.0.0.1:{s.port}/?t={s.token}"); pg.wait_for_selector("#welcome, .tab", state="attached")
    h0 = pg.evaluate("document.querySelector('#main').getBoundingClientRect().height")
    pg.wait_for_selector("#btn-settings.has-upd", timeout=40000)
    check("the Settings button shows its dot, no pop-up and no red message", pg.locator("#stale-note").count() == 0 and "Restart Kempt" not in pg.inner_text("#sb-msg"))
    pg.click("#btn-settings"); pg.click(".s-nav [data-p=about]")
    check("About offers Restart now", pg.locator("#au-restart").count() == 1 and "installed" in pg.inner_text("#au-msg"), pg.inner_text("#au-msg"))
    check("About hides Check for updates", not pg.locator("#au-check").is_visible())
    h1 = pg.evaluate("document.querySelector('#main').getBoundingClientRect().height")
    check("nothing on the page moved or resized", abs(h0 - h1) < 0.5, (h0, h1))
    # with an unsaved tab: Restart asks once, then the page comes back by itself (no second "Reload app?" question, no stuck old window)
    dialogs = []; pg.on("dialog", lambda d: (dialogs.append(d.type), d.dismiss()))
    pg.keyboard.press("Escape"); pg.wait_for_selector("#settings", state="detached")
    pg.evaluate("actions.newFile()"); pg.wait_for_selector(".panel.show .ce-ta"); pg.click(".panel.show .ce-ta"); pg.keyboard.type("unsaved words")
    pg.wait_for_function("Tabs.list.some(t => unsaved(t))")
    pg.evaluate("window.__still_here = 1")
    pg.click("#btn-settings"); pg.click(".s-nav [data-p=about]"); pg.click("#au-restart")
    pg.wait_for_selector("#au-restart-yes")
    check("with unsaved tabs the question is asked inside About, not in a pop-up", pg.locator("#modals .modal").count() == 1 and "unsaved changes" in pg.inner_text("#au-how"), pg.inner_text("#au-how"))
    pg.click("#au-restart-yes")
    reloaded = False
    for _ in range(80):
        time.sleep(0.5)
        try:
            if pg.evaluate("window.__still_here === undefined"): reloaded = True; break
        except Exception: pass
    check("after Restart the page reloads by itself", reloaded)
    check("and no browser question 'Reload app?' appeared", dialogs == [], dialogs)
    br.close()
port, token = s.port, s.token
gone = True
up = False
for _ in range(40):
    time.sleep(0.5)
    try:
        st, raw = s.req("POST", "/api/state/get", {}, {"X-Token": token})
        if st == 200: up = True; break
    except Exception: pass
check("the new Kempt answers on the same address and token", up)
if up:
    check("the restarted Kempt runs the new file (no second restart asked)", s.api("service/stale")["version"] is None)
    s.api("service/quit")
s.p.terminate()
subprocess.run(["pkill", "-f", exe])
print(f"\n{T.PASS} passed, {T.FAIL} failed"); sys.exit(1 if T.FAIL else 0)
