"""About page: install on another computer (Linux, macOS, Windows tabs and a Copy button)."""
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
    ctx = br.new_context(viewport={"width": 1400, "height": 900}); ctx.grant_permissions(["clipboard-read", "clipboard-write"])
    pg = ctx.new_page(); pg.set_default_timeout(20000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(800)
    pg.click("#btn-settings"); pg.click('button[data-p="about"]'); pg.wait_for_selector("#ie-cmd")
    cmd = lambda: pg.inner_text("#ie-cmd")
    pg.click('.ie-tabs button[data-os="linux"]')
    check("Linux shows the install.sh command", cmd().startswith("curl -fsSL https://github.com/") and cmd().endswith("install.sh | bash"), cmd())
    pg.click('.ie-tabs button[data-os="mac"]')
    check("macOS shows the same shell command", "install.sh" in cmd(), cmd())
    pg.click('.ie-tabs button[data-os="win"]')
    check("Windows shows the PowerShell command", cmd().startswith("irm ") and cmd().endswith("install.ps1 | iex"), cmd())
    check("Windows note mentions PowerShell", "PowerShell" in pg.inner_text("#ie-note"))
    check("exactly one tab is selected", pg.locator(".ie-tabs button[aria-selected=true]").count() == 1)
    pg.click("#ie-copy"); pg.wait_for_timeout(300)
    check("Copy puts the command on the clipboard", pg.evaluate("navigator.clipboard.readText()") == cmd())
    txt = pg.inner_text(".s-row.ie").lower()
    check("no other product names", not any(w in txt for w in ("homebrew", "npm", "docker", "postern")), txt)
    check("no page errors", not errs, errs)
    print(f"{PASS} passed, {FAIL} failed")
    br.close(); g.stop() if hasattr(g, "stop") else None
sys.exit(1 if FAIL else 0)
