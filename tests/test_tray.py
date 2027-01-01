"""Linux tray icon against a simulated StatusNotifierWatcher on a private session bus.
Run:  pip install dbus-next && dbus-run-session -- python3 tests/test_tray.py"""
import asyncio, os, sys, subprocess, tempfile, time, json
from dbus_next.aio import MessageBus
from dbus_next.service import ServiceInterface, method, dbus_property, signal
from dbus_next import Variant, BusType
from dbus_next.constants import PropertyAccess

BIN = os.environ.get("KEMPT_BIN") or os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "target", "release", "kempt")
registered = []
class Watcher(ServiceInterface):
    def __init__(self): super().__init__("org.kde.StatusNotifierWatcher")
    @method()
    def RegisterStatusNotifierItem(self, service: 's'): registered.append(service)
    @method()
    def RegisterStatusNotifierHost(self, service: 's'): pass
    @dbus_property(access=PropertyAccess.READ)
    def RegisteredStatusNotifierItems(self) -> 'as': return registered
    @dbus_property(access=PropertyAccess.READ)
    def IsStatusNotifierHostRegistered(self) -> 'b': return True
    @dbus_property(access=PropertyAccess.READ)
    def ProtocolVersion(self) -> 'i': return 0
    @signal()
    def StatusNotifierItemRegistered(self) -> 's': return ""

def lines(*files): return [l for f in files if os.path.exists(f) for l in open(f).read().splitlines()]
async def grows(n, *files):   # wait until something was opened; how long it took, or None
    t = time.time()
    while time.time() - t < 15:
        if len(lines(*files)) > n: return round(time.time() - t, 1)
        await asyncio.sleep(0.1)

async def main():
    bus = await MessageBus(bus_type=BusType.SESSION).connect()
    bus.export("/StatusNotifierWatcher", Watcher())
    await bus.request_name("org.kde.StatusNotifierWatcher")
    d = tempfile.mkdtemp(); log = os.path.join(d, "open.log")
    os.makedirs(d + "/bin"); open(d + "/bin/xdg-open", "w").write(f'#!/bin/sh\necho "$@" >> {log}\n'); os.chmod(d + "/bin/xdg-open", 0o755)
    env = dict(os.environ, KEMPT_CONFIG_DIR=d + "/cfg", PATH=d + "/bin")
    import shutil
    for t in ("sh", "kill", "cat"): os.symlink(shutil.which(t), d + "/bin/" + t)
    env.pop("KEMPT_NO_TRAY", None)
    p = subprocess.Popen([BIN, "gui", "--background"], env=env)
    for _ in range(50):
        if registered: break
        await asyncio.sleep(0.2)
    print("registered:", registered)
    ok = bool(registered)
    if ok:
        svc = registered[0]; name = svc.split("/")[0]; path = "/" + svc.split("/", 1)[1] if "/" in svc else "/StatusNotifierItem"
        intro = await bus.introspect(name, path); obj = bus.get_proxy_object(name, path, intro)
        props = obj.get_interface("org.freedesktop.DBus.Properties")
        title = (await props.call_get("org.kde.StatusNotifierItem", "Title")).value
        pix = (await props.call_get("org.kde.StatusNotifierItem", "IconPixmap")).value
        print("title:", title, "pixmap:", [(w, h, len(b)) for w, h, b in pix])
        ok &= title == "Kempt" and pix and pix[0][0] == 32 and len(pix[0][2]) == 32 * 32 * 4
        sni = obj.get_interface("org.kde.StatusNotifierItem"); await sni.call_activate(0, 0)
        print("no browser for small windows: opened Kempt after", await grows(0, log), "s")
        print("left click opened:", open(log).read().strip() if os.path.exists(log) else None)
        ok &= os.path.exists(log) and "http://127.0.0.1:" in open(log).read()
        # with a browser that can show small windows: no page open = the small window, a page open = Kempt itself
        plog = os.path.join(d, "popup.log"); open(d + "/bin/google-chrome", "w").write(f"#!{sys.executable}\nimport sys, time\nopen({plog!r}, 'a').write(' '.join(sys.argv[1:]) + chr(10))\ntime.sleep(60)\n"); os.chmod(d + "/bin/google-chrome", 0o755)
        popups = lambda: [l for l in (open(plog).read().splitlines() if os.path.exists(plog) else []) if "popup=today" in l]
        alive = lambda: subprocess.run(["pgrep", "-f", "app=.*popup=today"], capture_output=True).stdout.split()
        await sni.call_activate(0, 0); await asyncio.sleep(1.5)
        print("no window: small window opened", len(popups()), "size and place", [a for a in popups()[0].split() if a.startswith("--window")] if popups() else None); ok &= len(popups()) == 1 and len(alive()) == 1
        await sni.call_activate(0, 0); await asyncio.sleep(1.5)
        print("second click closed it:", not alive()); ok &= not alive() and len(popups()) == 1
        inst = json.load(open(d + "/cfg/instance.json")); import urllib.request
        def call(n, b): return urllib.request.urlopen(urllib.request.Request(f"http://127.0.0.1:{inst['port']}/api/{n}", json.dumps(b).encode(), {"X-Token": inst["token"], "Content-Type": "application/json"})).read()
        call("inbox", {"touch": True, "cid": "page1", "vis": True})
        await sni.call_activate(0, 0); await asyncio.sleep(1.5)
        print("a page is open: no small window", len(popups()) == 1); ok &= len(popups()) == 1
        call("inbox", {"bye": True, "cid": "page1"}); before = len(lines(plog, log))
        call("tray/open", {}); took = await grows(before, plog, log)
        print("Open Kempt in the small window opens Kempt after", took, "s"); ok &= took is not None and len(popups()) == 1
        call("inbox", {"touch": True, "cid": "page2", "vis": True}); call("inbox", {"bye": True, "cid": "page2"})
        shutil.move(d + "/bin/google-chrome", d + "/chrome.stub")
        menu_path = (await props.call_get("org.kde.StatusNotifierItem", "Menu")).value
        mi = await bus.introspect(name, menu_path); mo = bus.get_proxy_object(name, menu_path, mi)
        dm = mo.get_interface("com.canonical.dbusmenu")
        rev, layout = await dm.call_get_layout(0, -1, [])
        labels = [c.value[1].get("label", Variant("s", "—")).value for c in layout[2]]
        print("menu:", labels)
        ok &= {"Take screenshot", "Open Kempt", "Checklist & reminders", "World clock", "Quit Kempt"} <= set(labels)
        ids = [c.value[0] for c in layout[2]]
        ok &= labels[0] == "Today"; n0 = len(lines(plog))   # one click on GNOME opens only the menu: the small window is its first line
        shutil.copy(d + "/chrome.stub", d + "/bin/google-chrome"); await dm.call_event(ids[0], "clicked", Variant("i", 0), 0); took = await grows(n0, plog)
        print("Today in the menu opened the small window after", took, "s"); ok &= took is not None and "popup=today" in lines(plog)[-1]; os.remove(d + "/bin/google-chrome")
        await dm.call_event(ids[labels.index("Checklist & reminders")], "clicked", Variant("i", 0), 0)
        for _ in range(100):
            if lines(log)[-1].endswith("&view=notes"): break
            await asyncio.sleep(0.1)
        last = open(log).read().strip().splitlines()[-1]
        print("menu item opened:", last); ok &= last.endswith("&view=notes")
        try: await dm.call_event(ids[labels.index("Quit Kempt")], "clicked", Variant("i", 0), 0)
        except Exception as e: print("(no reply, process exited as expected)")
        for _ in range(30):
            if p.poll() is not None: break
            await asyncio.sleep(0.2)
        print("quit exited:", p.poll()); ok &= p.poll() == 0 and not os.path.exists(d + "/cfg/instance.json")
    p.kill() if p.poll() is None else None
    print("TRAY", "OK" if ok else "FAILED"); sys.exit(0 if ok else 1)
asyncio.run(asyncio.wait_for(main(), 60))
