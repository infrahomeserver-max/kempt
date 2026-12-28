"""Vault: create, recovery key, lock/unlock, logins with several addresses, the quick pick, Settings page, nothing readable on disk."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
def until(pg, js, n=60):
    for _ in range(n):
        if pg.evaluate(js): return True
        pg.wait_for_timeout(100)
    return False
cfg = tempfile.mkdtemp(); os.environ["KEMPT_CONFIG_DIR"] = cfg
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); errs = []
    pg = br.new_page(viewport={"width": 1400, "height": 860}, color_scheme="dark"); pg.set_default_timeout(20000)
    pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(1200)
    pg.evaluate("actions.vault()"); pg.wait_for_selector(".vt-auth .p1")
    check("sign-up asks for a master password", pg.locator(".vt-auth h2").inner_text() == "Create your vault")
    check("each password box has an eye", pg.locator(".vt-auth .pwbox .eye").count() == 2)
    pg.click(".vt-auth .pwbox .eye"); check("the eye shows the password", pg.get_attribute(".p1", "type") == "text")
    pg.click(".vt-auth .pwbox .eye"); check("the eye hides it again", pg.get_attribute(".p1", "type") == "password")
    pg.click(".vt-auth .pwbox .dice"); pg.wait_for_timeout(400)
    check("the dice fills both boxes with the same strong password", len(pg.input_value(".p1")) == 20 and pg.input_value(".p1") == pg.input_value(".p2"))
    pg.fill(".p1", ""); pg.fill(".p2", "")
    pg.fill(".p1", "short"); pg.fill(".p2", "short"); pg.click(".vt-auth button.primary"); pg.wait_for_timeout(500)
    check("a short password is refused", "8 characters" in pg.locator(".vt-auth .err").inner_text(), pg.locator(".vt-auth .err").inner_text())
    pg.fill(".p1", "correct horse 42"); pg.fill(".p2", "correct horse 43"); pg.click(".vt-auth button.primary")
    check("two different passwords are refused", "differ" in pg.locator(".vt-auth .err").inner_text())
    pg.fill(".p2", "correct horse 42"); pg.click(".vt-auth button.primary"); pg.wait_for_selector(".vt-rec")
    rec = pg.locator(".vt-rec").inner_text()
    check("a recovery key is shown", len(rec.replace("-", "")) == 32, rec)
    check("Open is disabled until the key is saved", pg.locator(".vt-auth .go").is_disabled())
    pg.check(".vt-auth .sv"); pg.click(".vt-auth .go"); pg.wait_for_selector(".vt-main")
    pg.screenshot(path="/tmp/kt/vm/vault_empty.png")
    # a login with three addresses
    pg.click(".v-new"); pg.wait_for_selector(".vt-addr .a")
    check("a login shows only a site, a user name and a password at first", not pg.locator(".x-name").is_visible() and pg.locator(".vt-addr .p").is_visible())
    pg.evaluate("document.querySelector('.vt-more').open = true")
    pg.fill(".x-name", "GitHub"); pg.fill(".x-user", "me"); pg.fill(".x-tags", "Work")
    pg.locator(".vt-addr .a").nth(0).fill("https://github.com"); pg.locator(".vt-addr .p").nth(0).fill("site-pw")
    pg.click(".x-add"); pg.wait_for_selector(".vt-dlg input")   # leaving the password box saves the login, and that asks for the master password
    pg.fill(".vt-dlg input", "wrong password"); pg.press(".vt-dlg input", "Enter"); until(pg, "document.querySelector('.vt-dlg .err').textContent.length > 0")
    check("a wrong password stays in the dialog", "Wrong" in pg.locator(".vt-dlg .err").inner_text())
    pg.fill(".vt-dlg input", "correct horse 42"); pg.press(".vt-dlg input", "Enter"); pg.wait_for_selector(".vt-row")
    check("the login saved itself when the password box was left", until(pg, "document.querySelector('.vt-st').textContent === 'Saved'") and pg.locator(".vt-addr .a").first.input_value() == "github.com")
    pg.locator(".vt-addr .a").nth(1).fill("github.com/me/kempt"); pg.locator(".vt-addr .p").nth(1).fill("repo-pw"); pg.click(".x-ok")
    until(pg, "document.querySelector('.vt-row em') && document.querySelector('.vt-row em').textContent.includes('2 addresses')")
    check("the login is listed", pg.locator(".vt-row b").first.inner_text() == "GitHub" and "2 addresses" in pg.locator(".vt-row em").first.inner_text())
    pg.locator(".vt-row").first.click(); pg.wait_for_selector(".x-try")
    pg.fill(".x-try", "https://github.com/me/kempt/issues"); until(pg, "document.querySelector('.x-res').textContent.includes('github.com/me/kempt')")
    check("Try an address names the most specific one", "github.com/me/kempt" in pg.locator(".x-res").inner_text(), pg.locator(".x-res").inner_text())
    pg.fill(".x-try", "https://github.com/someone"); until(pg, "document.querySelector('.x-res').textContent.includes('uses') && !document.querySelector('.x-res').textContent.includes('kempt')")
    check("another page falls back to the site address", pg.locator(".x-res b").inner_text() == "github.com")
    # the password is not in the page until it is asked for, and shows once confirmed (the confirmation is still open)
    check("a stored password is not in the page", "repo-pw" not in pg.content())
    pg.locator(".vt-addr .s-show").nth(1).click(); pg.wait_for_timeout(500)
    check("Show gives the password after the confirmation", pg.locator(".vt-addr .p").nth(1).input_value() == "repo-pw", pg.locator(".vt-addr .p").nth(1).input_value())
    pg.screenshot(path="/tmp/kt/vm/vault_tab.png")
    # nothing readable on disk
    raw = open(os.path.join(cfg, "vault", "vault.json")).read()
    check("nothing is readable on disk", not any(w in raw for w in ["repo-pw", "site-pw", "GitHub", "github", "correct horse"]))
    # the quick pick in the page
    pg.evaluate("actions.vaultPop()"); pg.wait_for_selector(".cpop .vt-pr")
    rows = pg.locator(".cpop .vt-pr").count(); check("quick pick lists the logins", rows == 2, rows)
    pg.fill(".cpop .q", "https://github.com/me/kempt/pulls"); pg.wait_for_timeout(600)
    first = pg.locator(".cpop .vt-pr").first.inner_text()
    check("the most specific address is first", "github.com/me/kempt" in first and "page" in first.lower() or "section" in first.lower(), first)
    pg.screenshot(path="/tmp/kt/vm/vault_pop.png")
    pg.keyboard.press("Escape"); pg.wait_for_timeout(300)
    # lock and unlock
    pg.click(".v-lock"); pg.wait_for_selector(".panel .vt-auth .pw")
    pg.fill(".panel .pw", "nope nope nope"); pg.press(".panel .pw", "Enter"); until(pg, "document.querySelector('.panel .vt-auth .err').textContent.length > 0")
    check("unlock refuses a wrong password", "Wrong" in pg.locator(".panel .vt-auth .err").inner_text())
    pg.fill(".panel .pw", "correct horse 42"); pg.press(".panel .pw", "Enter"); pg.wait_for_selector(".vt-row")
    check("unlock opens the list", pg.locator(".vt-row").count() == 1)
    # Settings page
    pg.evaluate("openSettings()"); pg.wait_for_selector(".settings"); pg.click(".s-nav [data-p=vault]"); pg.wait_for_timeout(300)
    check("settings show the defaults", pg.input_value("#set-vlock") == "60" and pg.input_value("#set-vask") == "5" and pg.input_value("#set-vclr") == "30" and pg.input_value("#set-vmax") == "50",
          [pg.input_value(x) for x in ("#set-vlock", "#set-vask", "#set-vclr", "#set-vmax")])
    pg.fill("#set-vlock", "15"); pg.press("#set-vlock", "Tab"); pg.wait_for_timeout(300)
    check("a changed time is kept", pg.evaluate("prefs.get('vaultLock')") == 15)
    pg.screenshot(path="/tmp/kt/vm/vault_settings.png")
    pg.keyboard.press("Escape")
    # the Features switch hides it
    pg.evaluate("Features.set('vault', false)"); pg.wait_for_timeout(200)
    check("switching the feature off hides the menu entry", not pg.locator("#btn-vault").is_visible())
    pg.evaluate("Features.set('vault', true)")
    check("no page errors", not errs, errs)
    g.stop(); br.close()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
