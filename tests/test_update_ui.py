"""About → Update now: the button runs the installer, shows progress/failure in the page, and the restart offer appears afterwards."""
import http.server, json, os, shutil, sys, tempfile, threading
sys.path.insert(0, os.path.dirname(__file__))
import ui_common
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
root = tempfile.mkdtemp(); os.makedirs(os.path.join(root, "bin")); inst = os.path.join(root, "bin", "kempt"); shutil.copy(ui_common.BIN, inst); ui_common.BIN = inst
mode = {"script": ""}
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if "installer" in self.path: body, ct = mode["script"].encode(), "text/plain"
        else: body, ct = json.dumps({"tag_name": "v99.0.0", "html_url": "https://github.com/a/b/releases/tag/x"}).encode(), "application/json"
        self.send_response(200); self.send_header("Content-Type", ct); self.end_headers(); self.wfile.write(body)
    def log_message(self, *a): pass
srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=srv.serve_forever, daemon=True).start()
os.environ.update({"KEMPT_UPDATE_URL": f"http://127.0.0.1:{srv.server_port}/repos/a/b/releases/latest", "KEMPT_UPDATE_INSTALLER_URL": f"http://127.0.0.1:{srv.server_port}/installer.sh",
                   "KEMPT_REPO": "a/b", "KEMPT_CONFIG_DIR": tempfile.mkdtemp(), "KEMPT_NO_TRAY": "1", "KEMPT_STALE_ANY_VERSION": "1"})
d = tempfile.mkdtemp(); f = os.path.join(d, "x.txt"); open(f, "w").write("hi\n")
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([f], ["--tabs"]); errs = []
    pg = br.new_context(viewport={"width": 1400, "height": 800}).new_page(); pg.set_default_timeout(15000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(1800)
    pg.evaluate("Update.run(true)"); pg.wait_for_timeout(800); pg.click("#btn-settings"); pg.click('button[data-p="about"]'); pg.wait_for_selector("#au-upd")
    check("Update now button is shown with the new version", "99.0.0" in pg.inner_text("#au-msg") and pg.inner_text("#au-upd") == "Update now")
    # failure first
    mode["script"] = 'echo "error: checksum does not match" >&2\nexit 1\n'
    pg.click("#au-upd"); pg.wait_for_timeout(3500)
    check("the terminal command opens by itself after a failure", pg.locator(".au-more[open] .au-cmd").count() == 1)
    check("a failed update says why and the button is usable again", "checksum does not match" in pg.inner_text("#au-umsg") and pg.locator("#au-upd").is_enabled(), pg.inner_text("#au-umsg"))
    # success: the installer replaces the program; Kempt offers a restart
    mode["script"] = f'cp "{inst}" "{inst}.new"\necho x >> "{inst}.new"\nmv "{inst}.new" "{inst}"\n'
    pg.click("#au-upd"); pg.wait_for_selector("#au-restart", timeout=20000)
    check("after a good update there is no extra pop-up", pg.locator("#stale-note").count() == 0)
    check("About shows only 'installed' and Restart now", pg.inner_text("#au-restart") == "Restart now" and "installed" in pg.inner_text("#au-msg"), pg.inner_text("#au-msg"))
    check("Update now, Check for updates, the terminal command are gone", pg.locator("#au-upd").count() == 0 and not pg.locator("#au-check").is_visible() and pg.locator(".au-cmd").count() == 0)
    check("no page errors", not errs, errs)
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
