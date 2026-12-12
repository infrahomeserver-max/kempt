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
import json, sys
db = {db!r}; d = json.load(open(db)); a = sys.argv[1:]
if a[0] == "get":
    k = a[1] + " " + a[2]
    if k in d: print(d[k])
    elif a[2] in ("binding", "name", "command"): print("''")
    elif a[2] == "screenshot": print("@as []")
    else: sys.exit(1)
elif a[0] == "set": d[a[1] + " " + a[2]] = a[3]
elif a[0] == "reset": d.pop(a[1] + " " + a[2], None)
json.dump(d, open(db, "w"))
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
    pg.click("#btn-settings"); pg.click(".s-nav [data-p=startup]"); pg.wait_for_selector("#set-key-shot:not([disabled])"); pg.wait_for_function("document.querySelector('#set-key-clip').textContent !== '…'")
    check("both start as 'Not set'", pg.inner_text("#set-key-shot") == "Not set" and pg.inner_text("#set-key-clip") == "Not set")
    pg.click("#set-key-shot"); check("clicking asks for the keys", "Press" in pg.inner_text("#set-key-shot"))
    with pg.expect_response(lambda r: "desk/keys/set" in r.url, timeout=30000): pg.keyboard.press("PrintScreen")
    until(lambda: pg.inner_text("#set-key-shot") == "Print")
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
    with pg.expect_response(lambda r: "desk/keys/set" in r.url, timeout=30000): pg.keyboard.press("v")
    pg.keyboard.up("Alt"); pg.keyboard.up("Control"); until(lambda: pg.inner_text("#set-key-clip") == "Ctrl+Alt+V")
    d = gs(); one = f"{MK}.custom-keybinding:{K}kempt-clip/"
    check("Ctrl+Alt+V opens the clipboard", d.get(f"{one} binding") == "'<Control><Alt>v'" and d.get(f"{one} command", "").endswith(" clip'"), d.get(f"{one} binding"))
    check("shown as Ctrl+Alt+V", pg.inner_text("#set-key-clip") == "Ctrl+Alt+V", pg.inner_text("#set-key-clip"))
    # Escape while recording changes nothing
    pg.click("#set-key-clip"); pg.keyboard.press("Escape"); until(lambda: "Press" not in pg.inner_text("#set-key-clip"))
    check("Escape keeps the old key", pg.inner_text("#set-key-clip") == "Ctrl+Alt+V")
    # Remove gives Print back to GNOME
    with pg.expect_response(lambda r: "desk/keys/set" in r.url, timeout=30000): pg.click(".kb-del[data-w=shot]")
    until(lambda: pg.inner_text("#set-key-shot") == "Not set"); d = gs()
    check("Remove takes Kempt's screenshot key away", "kempt-shot" not in d[f"{MK} custom-keybindings"] and "custom0" in d[f"{MK} custom-keybindings"], d[f"{MK} custom-keybindings"])
    check("and gives Print back to GNOME", d["org.gnome.shell.keybindings show-screenshot-ui"] == "['Print']", d["org.gnome.shell.keybindings show-screenshot-ui"])
    check("shown as Not set again", pg.inner_text("#set-key-shot") == "Not set")
    # with no desktop key, Kempt's own Alt+Shift+S tells once where to get one that works everywhere
    pg.evaluate("deskKeyTip()"); until(lambda: pg.locator("#toasts .dk-tip").count() == 1, 5)
    check("the in-app key offers once to work everywhere", pg.locator("#toasts .dk-tip .dk-yes").count() == 1 and pg.evaluate("prefs.get('deskTip')") is True)
    with pg.expect_response(lambda r: "desk/keys/set" in r.url, timeout=30000): pg.click("#toasts .dk-yes")
    d = gs(); one = f"{MK}.custom-keybinding:{K}kempt-shot/"
    check("one click makes Alt+Shift+S a desktop shortcut for kempt shot", d.get(f"{one} binding") == "'<Alt><Shift>s'" and "shot" in d.get(f"{one} command", "") and "kempt-shot" in d[f"{MK} custom-keybindings"], {k: v for k, v in d.items() if "kempt" in k})
    until(lambda: "from any app" in pg.inner_text("#toasts"), 5)
    check("and says so", "from any app" in pg.inner_text("#toasts"))
    pg.evaluate("document.querySelector('#toasts').innerHTML = ''; prefs.set('deskTip', false)"); pg.wait_for_timeout(300)
    pg.evaluate("deskKeyTip()"); pg.wait_for_timeout(1000)
    check("not offered again once a desktop key is set", pg.locator("#toasts .dk-tip").count() == 0)
    # the start page's Keys box: the key in Kempt and the one for every app, side by side, set in one click
    pg.evaluate("document.querySelectorAll('#modals .modal-back').forEach(m => m.remove())"); pg.evaluate("api('desk/keys/set', { which: 'clip', binding: '' })"); until(lambda: "kempt-clip" not in gs().get(f"{MK} custom-keybindings", ""), 10)
    pg.evaluate("Welcome.deskKeys(document.querySelector('.wl'))")
    until(lambda: pg.locator(".wl .dkrow[data-w=shot] .dk-key").count() == 1, 10)
    check("start page: the screenshot row shows its key for every app", "Alt+Shift+S" in pg.inner_text(".wl .dkrow[data-w=shot] .dk") and "anywhere in the system" in pg.inner_text(".wl .dkrow[data-w=shot]"), pg.inner_text(".wl .dkrow[data-w=shot]"))
    check("start page: the clipboard row offers one click to set Ctrl+Alt+V", until(lambda: pg.locator(".wl .dkrow[data-w=clip] .dk-set").count() == 1, 10) and "Ctrl+Alt+V" in pg.inner_text(".wl .dkrow[data-w=clip] .dk-set"), (pg.locator(".wl").count(), pg.locator(".wl .dkrow").count(), pg.inner_text(".wl .dkrow[data-w=clip]") if pg.locator(".wl .dkrow[data-w=clip]").count() else "", gs().get(f"{MK} custom-keybindings")))
    with pg.expect_response(lambda r: "desk/keys/set" in r.url, timeout=30000): pg.click(".wl .dkrow[data-w=clip] .dk-set")
    one = f"{MK}.custom-keybinding:{K}kempt-clip/"
    check("one click makes Ctrl+Alt+V a desktop shortcut for kempt clip", until(lambda: gs().get(f"{one} binding") == "'<Control><Alt>v'" or gs().get(f"{one} binding") == "'<Ctrl><Alt>v'", 10) and "clip" in gs().get(f"{one} command", ""), gs())
    check("and the row now shows the key", until(lambda: pg.locator(".wl .dkrow[data-w=clip] .dk-key").count() == 1, 10))
    pg.click(".wl .dkrow[data-w=clip] .dk-key"); pg.wait_for_selector("#set-key-clip:visible")
    check("clicking the key opens the place to change it", pg.is_visible("#set-key-clip"))
    check("no page errors", not errs, errs)
    br.close()
g.p.kill()
# not GNOME: the commands to add by hand
os.environ["XDG_CURRENT_DESKTOP"] = "KDE"; os.environ.pop("KEMPT_GSETTINGS")
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); pg = br.new_page(viewport={"width": 1300, "height": 860}); pg.goto(g.url); pg.wait_for_timeout(1200)
    pg.click("#btn-settings"); pg.click(".s-nav [data-p=startup]"); pg.wait_for_selector("#set-key-note:not([hidden])")
    t = pg.inner_text("#set-key-note")
    check("elsewhere: says which commands to bind", " shot" in t and " clip" in t and pg.is_disabled("#set-key-shot"), t)
    pg.evaluate("document.querySelectorAll('#modals .modal-back').forEach(m => m.remove())"); pg.wait_for_timeout(300)
    check("elsewhere: the start page shows the command to bind", until(lambda: "kempt" in pg.inner_text(".wl .dkrow[data-w=clip] .dk") and " clip" in pg.inner_text(".wl .dkrow[data-w=clip] .dk"), 10))
    br.close()
g.p.kill()
print("\n%s" % ("all passed" if ok else "FAILED")); sys.exit(0 if ok else 1)
