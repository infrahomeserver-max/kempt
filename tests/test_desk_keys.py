"""Settings → General → Desktop shortcuts on GNOME: Kempt adds its own custom shortcuts (`kempt shot`, `kempt clip`) next to yours,
takes Print from GNOME's screenshot tool only while Kempt has it, and gives it back on Remove. gsettings is faked here (a JSON file)."""
import os, sys, tempfile, json, stat
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
ok = True
def check(n, c, extra=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + (f"  {str(extra)[:300]}" if extra and not c else "")); ok &= bool(c)
tmp = tempfile.mkdtemp(); db = os.path.join(tmp, "gs.json")
MK = "org.gnome.settings-daemon.plugins.media-keys"
json.dump({f"{MK} custom-keybindings": "['/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/custom0/']",
           "org.gnome.shell.keybindings show-screenshot-ui": "['Print']"}, open(db, "w"))
fake = os.path.join(tmp, "gsettings")
open(fake, "w").write(f"""#!/usr/bin/env python3
import json, sys, fcntl
db = {db!r}; lk = open(db + ".lock", "w"); fcntl.flock(lk, fcntl.LOCK_EX)
d = json.load(open(db)); a = sys.argv[1:]
if a[0] == "get":
    k = a[1] + " " + a[2]
    if k in d: print(d[k])
    elif a[2] in ("binding", "name", "command"): print("''")
    elif a[2] == "screenshot": print("@as []")
    else: sys.exit(1)
elif a[0] == "set": d[a[1] + " " + a[2]] = a[3]
elif a[0] == "reset": d.pop(a[1] + " " + a[2], None)
if a[0] in ("set", "reset"):
    json.dump(d, open(db + ".tmp", "w")); import os; os.replace(db + ".tmp", db)
""")
os.chmod(fake, os.stat(fake).st_mode | stat.S_IEXEC)
os.environ.update(KEMPT_GSETTINGS=fake, XDG_CURRENT_DESKTOP="ubuntu:GNOME", KEMPT_CONFIG_DIR=tempfile.mkdtemp())
gs = lambda: json.load(open(db))
import time
def until(f, secs=20):
    """wait for f() to be true (each GNOME change runs several gsettings calls, slow on a busy machine)"""
    end = time.time() + secs
    while time.time() < end:
        try:
            if f(): return True
        except Exception: pass
        time.sleep(0.1)
    return False
K = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/"
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); errs = []
    pg = br.new_page(viewport={"width": 1300, "height": 860}); pg.set_default_timeout(15000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(1200)
    # on GNOME Kempt gives both their keys by itself at start: Super+Shift+S and Super+Shift+V (no click needed)
    shot1, clip1 = f"{MK}.custom-keybinding:{K}kempt-shot/", f"{MK}.custom-keybinding:{K}kempt-clip/"
    check("at start Kempt sets Super+Shift+S and Super+Shift+V by itself", until(lambda: gs().get(f"{shot1} binding") == "'<Super><Shift>s'" and gs().get(f"{clip1} binding") == "'<Super><Shift>v'", 20), {k: v for k, v in gs().items() if "kempt" in k})
    se = f"{MK}.custom-keybinding:{K}kempt-shotedit/"
    check("Alt+Shift+S takes a screenshot and opens the editor (kempt shot --edit)", until(lambda: gs().get(f"{se} binding") == "'<Alt><Shift>s'", 10) and gs().get(f"{se} command", "").endswith(" shot --edit'"), {k: v for k, v in gs().items() if "shotedit" in k})
    check("and keeps your own shortcut", "custom0" in gs()[f"{MK} custom-keybindings"])
    pg.click("#btn-settings"); pg.click(".s-nav [data-p=keys]"); pg.wait_for_selector("#set-key-shot:not([disabled])"); pg.wait_for_function("document.querySelector('#set-key-clip').textContent !== '…'")
    check("Settings → Keys shows them", pg.inner_text("#set-key-shot") == "Super+Shift+S" and pg.inner_text("#set-key-clip") == "Super+Shift+V", (pg.inner_text("#set-key-shot"), pg.inner_text("#set-key-clip")))
    check("Settings → Keys shows Alt+Shift+S for screenshot and edit", pg.wait_for_function("() => document.querySelector('#set-key-shotedit').textContent === 'Alt+Shift+S'") is not None)
    check("Settings → Keys: after a screenshot, copy is the default; the folder shows only for save", pg.input_value("#set-shotafter") == "copy" and not pg.is_visible("#set-shotdir"))
    pg.select_option("#set-shotafter", "both"); pg.wait_for_function("() => !document.querySelector('#set-shotdir-row').hidden")
    pg.fill("#set-shotdir", "~/Shots"); pg.press("#set-shotdir", "Tab"); pg.wait_for_timeout(500)
    check("the choice is kept", pg.evaluate("() => prefs.get('shotAfter') + '|' + prefs.get('shotDir')") == "both|~/Shots")
    pg.select_option("#set-shotafter", "copy")
    check("Settings → Keys also lists every key inside Kempt", pg.locator("#set-keys .hp-k").count() > 20)
    check("Save is off while nothing changed", pg.is_disabled("#set-keys-save"))
    for w in ("shot", "clip"): pg.click(f".kb-del[data-w={w}]")
    check("Remove waits for Save: the desktop key is still there", "kempt-shot/" in gs()[f"{MK} custom-keybindings"] and not pg.is_disabled("#set-keys-save"))
    with pg.expect_response(lambda r: "desk/keys/set" in r.url, timeout=30000): pg.click("#set-keys-save")
    until(lambda: pg.inner_text("#set-key-shot") == "Not set" and pg.inner_text("#set-key-clip") == "Not set")
    check("Remove takes both away", pg.inner_text("#set-key-shot") == "Not set" and pg.inner_text("#set-key-clip") == "Not set")
    pg.click("#set-key-shot"); check("clicking asks for the keys", "Press" in pg.inner_text("#set-key-shot"))
    pg.keyboard.press("PrintScreen"); until(lambda: pg.inner_text("#set-key-shot") == "Print")
    with pg.expect_response(lambda r: "desk/keys/set" in r.url, timeout=30000): pg.click("#set-keys-save")
    until(lambda: pg.inner_text("#set-key-shot") == "Print" and not pg.locator("#set-keys-save").is_enabled(), 10)
    d = gs()
    check("Print is shown as the screenshot key", pg.inner_text("#set-key-shot") == "Print", pg.inner_text("#set-key-shot"))
    lst = d[f"{MK} custom-keybindings"]
    check("Kempt's shortcut is added and yours is kept", "custom0" in lst and "kempt-shot" in lst, lst)
    one = f"{MK}.custom-keybinding:{K}kempt-shot/"
    check("it runs `kempt shot` on Print", d.get(f"{one} binding") == "'Print'" and d.get(f"{one} command", "").endswith(" shot'"), {k: v for k, v in d.items() if "kempt-shot" in k})
    check("GNOME's screenshot tool lets go of Print", d["org.gnome.shell.keybindings show-screenshot-ui"] == "@as []", d["org.gnome.shell.keybindings show-screenshot-ui"])
    # the clipboard on Ctrl+Alt+V; a modifier alone waits for the key
    pg.click("#set-key-clip"); pg.keyboard.down("Control"); pg.keyboard.down("Alt"); pg.wait_for_timeout(100)
    check("modifiers alone keep waiting", "Press" in pg.inner_text("#set-key-clip"))
    pg.keyboard.press("v"); pg.keyboard.up("Alt"); pg.keyboard.up("Control"); until(lambda: pg.inner_text("#set-key-clip") == "Ctrl+Alt+V")
    with pg.expect_response(lambda r: "desk/keys/set" in r.url, timeout=30000): pg.click("#set-keys-save")
    until(lambda: gs().get(f"{MK}.custom-keybinding:{K}kempt-clip/ binding") == "'<Control><Alt>v'" and not pg.locator("#set-keys-save").is_enabled(), 10)
    d = gs(); one = f"{MK}.custom-keybinding:{K}kempt-clip/"
    check("Ctrl+Alt+V opens the clipboard", d.get(f"{one} binding") == "'<Control><Alt>v'" and d.get(f"{one} command", "").endswith(" clip'"), d.get(f"{one} binding"))
    check("shown as Ctrl+Alt+V", pg.inner_text("#set-key-clip") == "Ctrl+Alt+V", pg.inner_text("#set-key-clip"))
    # Escape while recording changes nothing
    pg.click("#set-key-clip"); pg.keyboard.press("Escape"); until(lambda: "Press" not in pg.inner_text("#set-key-clip"))
    check("Escape keeps the old key", pg.inner_text("#set-key-clip") == "Ctrl+Alt+V")
    # a key given to two things is refused at Save, and nothing is written
    pg.click("#set-key-clip"); pg.keyboard.press("Alt+Shift+s"); until(lambda: pg.inner_text("#set-key-clip") == "Alt+Shift+S")
    before = gs().get(f"{MK}.custom-keybinding:{K}kempt-clip/ binding")
    pg.click("#set-keys-save"); pg.wait_for_timeout(600)
    check("Save refuses a key used twice and says which", "used for" in pg.inner_text("#set-keys-msg") and pg.locator(".kb-set.dup").count() == 2, pg.inner_text("#set-keys-msg"))
    check("and writes nothing", gs().get(f"{MK}.custom-keybinding:{K}kempt-clip/ binding") == before == "'<Control><Alt>v'", before)
    pg.click("#set-key-clip"); pg.keyboard.press("Control+Alt+v"); until(lambda: pg.inner_text("#set-key-clip") == "Ctrl+Alt+V")
    check("changing it back clears the warning and Save is off", pg.locator(".kb-set.dup").count() == 0 and pg.is_disabled("#set-keys-save"))
    # Remove gives Print back to GNOME
    pg.click(".kb-del[data-w=shot]")
    with pg.expect_response(lambda r: "desk/keys/set" in r.url, timeout=30000): pg.click("#set-keys-save")
    until(lambda: pg.inner_text("#set-key-shot") == "Not set"); d = gs()
    check("Remove takes Kempt's screenshot key away", "kempt-shot/" not in d[f"{MK} custom-keybindings"] and "custom0" in d[f"{MK} custom-keybindings"], d[f"{MK} custom-keybindings"])
    check("and gives Print back to GNOME", d["org.gnome.shell.keybindings show-screenshot-ui"] == "['Print']", d["org.gnome.shell.keybindings show-screenshot-ui"])
    check("shown as Not set again", pg.inner_text("#set-key-shot") == "Not set")
    # with no desktop key, Kempt's own Alt+Shift+S tells once where to get one that works everywhere
    pg.evaluate("deskKeyTip()"); until(lambda: pg.locator("#toasts .dk-tip").count() == 1, 5)
    check("the in-app key offers once to work everywhere", pg.locator("#toasts .dk-tip .dk-yes").count() == 1 and pg.evaluate("prefs.get('deskTip')") is True)
    with pg.expect_response(lambda r: "desk/keys/set" in r.url, timeout=30000): pg.click("#toasts .dk-yes")
    d = gs(); one = f"{MK}.custom-keybinding:{K}kempt-shot/"
    check("one click makes Super+Shift+S a desktop shortcut for kempt shot", d.get(f"{one} binding") == "'<Super><Shift>s'" and "shot" in d.get(f"{one} command", "") and "kempt-shot" in d[f"{MK} custom-keybindings"], {k: v for k, v in d.items() if "kempt" in k})
    until(lambda: "from any app" in pg.inner_text("#toasts"), 5)
    check("and says so", "from any app" in pg.inner_text("#toasts"))
    pg.evaluate("document.querySelector('#toasts').innerHTML = ''; prefs.set('deskTip', false)"); pg.wait_for_timeout(300)
    pg.evaluate("deskKeyTip()"); pg.wait_for_timeout(1000)
    check("not offered again once a desktop key is set", pg.locator("#toasts .dk-tip").count() == 0)
    # the start page's Keys box: the key in Kempt and the one for every app, side by side, set in one click
    pg.evaluate("document.querySelectorAll('#modals .modal-back').forEach(m => m.remove())"); pg.evaluate("api('desk/keys/set', { which: 'clip', binding: '' })"); until(lambda: "kempt-clip" not in gs().get(f"{MK} custom-keybindings", ""), 10)
    pg.evaluate("Welcome.deskKeys(document.querySelector('.wl'))")
    until(lambda: pg.locator(".wl .dkrow[data-w=shot] kbd.dk-on").count() == 1, 10)
    sh = pg.inner_text(".wl .dkrow[data-w=shot]")
    check("start page: one key per row; the screenshot key works in every app", pg.locator(".wl .dkrow[data-w=shot] kbd").count() == 1 and "Super+Shift+S" in sh and "every app" in sh, sh)
    cl = pg.inner_text(".wl .dkrow[data-w=clip]")
    check("start page: with no key for every app, the clipboard row shows Kempt's own key and one click to use Super+Shift+V everywhere", until(lambda: pg.locator(".wl .dkrow[data-w=clip] .dk-set").count() == 1, 10) and pg.locator(".wl .dkrow[data-w=clip] kbd").count() == 1 and "Alt+Shift+H" in pg.inner_text(".wl .dkrow[data-w=clip] kbd") and "Super+Shift+V" in pg.inner_text(".wl .dkrow[data-w=clip] .dk-set"), pg.inner_text(".wl .dkrow[data-w=clip]"))
    with pg.expect_response(lambda r: "desk/keys/set" in r.url, timeout=30000): pg.click(".wl .dkrow[data-w=clip] .dk-set")
    one = f"{MK}.custom-keybinding:{K}kempt-clip/"
    check("one click gives Super+Shift+V to the whole system", until(lambda: gs().get(f"{one} binding") == "'<Super><Shift>v'", 10) and "clip" in gs().get(f"{one} command", ""), gs().get(f"{one} binding"))
    check("and the row says it works in every app", until(lambda: pg.locator(".wl .dkrow[data-w=clip] kbd.dk-on").count() == 1 and pg.locator(".wl .dkrow[data-w=clip] .dk-set:visible").count() == 0, 10))
    pg.click(".wl .dkrow[data-w=clip] kbd"); pg.wait_for_selector("#set-key-clip:visible")
    check("clicking the key opens the place to change it", pg.is_visible("#set-key-clip"))
    # next start: a key you removed stays removed, and a key pointing at a program that is gone is pointed at this one
    with pg.expect_response(lambda r: "desk/keys/set" in r.url, timeout=30000): pg.evaluate("api('desk/keys/set', { which: 'shot', binding: '' })")
    check("no page errors", not errs, errs)
    br.close()
g.p.kill()
d = json.load(open(db)); d[f"{clip1} command"] = "'\\'/gone/kempt\\' clip'"; json.dump(d, open(db, "w"))
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); pg = br.new_page(); pg.goto(g.url); pg.wait_for_timeout(1500)
    check("after a restart a removed key stays removed", until(lambda: "kempt-shot/" not in gs()[f"{MK} custom-keybindings"], 5) and "kempt-shot/" not in gs()[f"{MK} custom-keybindings"], gs()[f"{MK} custom-keybindings"])
    check("a key that names a program that is gone now runs this Kempt", until(lambda: "/gone/" not in gs().get(f"{clip1} command", "") and gs().get(f"{clip1} command", "").endswith(" clip'"), 15) and gs().get(f"{clip1} binding") == "'<Super><Shift>v'", gs().get(f"{clip1} command"))
    br.close()
g.p.kill()
# not GNOME: the commands to add by hand
os.environ["XDG_CURRENT_DESKTOP"] = "KDE"; os.environ.pop("KEMPT_GSETTINGS")
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); pg = br.new_page(viewport={"width": 1300, "height": 860}); pg.goto(g.url); pg.wait_for_timeout(1200)
    pg.click("#btn-settings"); pg.click(".s-nav [data-p=keys]"); pg.wait_for_selector("#set-key-note:not([hidden])")
    t = pg.inner_text("#set-key-note")
    check("elsewhere: says which commands to bind", " shot" in t and " clip" in t and pg.is_disabled("#set-key-shot"), t)
    pg.evaluate("document.querySelectorAll('#modals .modal-back').forEach(m => m.remove())"); pg.wait_for_timeout(300)
    check("elsewhere: the start page keeps one key and shows the command to bind", until(lambda: " clip" in pg.inner_text(".wl .dkrow[data-w=clip] .dk"), 10) and pg.locator(".wl .dkrow[data-w=clip] kbd").count() == 1)
    br.close()
g.p.kill()
print("\n%s" % ("all passed" if ok else "FAILED")); sys.exit(0 if ok else 1)
