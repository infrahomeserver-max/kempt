"""Update now: runs the installer only when a newer release exists, from the fixed address, into this copy's folder; reports success and failure."""
import http.server, json, os, shutil, sys, tempfile, threading, time
sys.path.insert(0, os.path.dirname(__file__))
import api_common as T
from api_common import check
root = tempfile.mkdtemp(); os.makedirs(os.path.join(root, "bin")); inst = os.path.join(root, "bin", "kempt"); shutil.copy(T.BIN, inst); T.BIN = inst
marker = os.path.join(root, "marker")
mode = {"tag": "v99.0.0", "script": ""}
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if "installer" in self.path:
            body = mode["script"].encode(); ct = "text/plain"
        else:
            body = json.dumps({"tag_name": mode["tag"], "html_url": "https://github.com/a/b/releases/tag/x"}).encode(); ct = "application/json"
        self.send_response(200); self.send_header("Content-Type", ct); self.end_headers(); self.wfile.write(body)
    def log_message(self, *a): pass
srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=srv.serve_forever, daemon=True).start()
os.environ.update({"KEMPT_UPDATE_URL": f"http://127.0.0.1:{srv.server_port}/repos/a/b/releases/latest", "KEMPT_UPDATE_INSTALLER_URL": f"http://127.0.0.1:{srv.server_port}/installer.sh",
                   "KEMPT_REPO": "a/b", "KEMPT_CONFIG_DIR": tempfile.mkdtemp(), "KEMPT_NO_TRAY": "1"})
s = T.Server([])
def wait(want):
    for _ in range(60):
        j = s.api("update/status"); 
        if j["state"] in want: return j
        time.sleep(0.3)
    return j
check("idle at the start", s.api("update/status")["state"] == "idle")
# installer succeeds: it is run with --prefix <our folder>
mode["script"] = f'echo "$@" > {marker}\necho done\n'
st, j = s.api("update/install", {}, ok=False); check("install starts", st == 200 and j["state"] in ("working", "done"), (st, j))
j = wait(("done", "failed")); check("it finishes as done", j["state"] == "done", j)
args = open(marker).read().split() if os.path.exists(marker) else []
check("the installer got --prefix of this copy ", args == ["--archive", "--prefix", root], args)
# no newer release: refused, installer not run
os.remove(marker); mode["tag"] = "v0.0.1"
st, j = s.api("update/install", {}, ok=False); check("refused when already up to date", st == 409 and "latest" in j["error"] if isinstance(j, dict) and "error" in j else st == 409, (st, j))
check("installer was not run", not os.path.exists(marker))
# installer fails: its last lines are shown, plainly
mode["tag"] = "v99.0.0"; mode["script"] = 'printf "\\033[1;31merror:\\033[0m checksum does not match\\n" >&2\nexit 1\n'
st, j = s.api("update/install", {}, ok=False); j = wait(("done", "failed"))
check("a failing installer is reported with its message", j["state"] == "failed" and "checksum does not match" in j["msg"] and "\x1b" not in j["msg"], j)
# not an installed layout
other = tempfile.mkdtemp(); odd = os.path.join(other, "kempt"); shutil.copy(inst, odd); T.BIN = odd
s.stop(); s2 = T.Server([]); st, j = s2.api("update/install", {}, ok=False)
check("a copy outside bin/ is refused with advice", st == 409, (st, j))
s2.stop()
# installed for all users: the update goes through pkexec (the desktop password dialog); here a stand-in that records and runs its arguments
T.BIN = inst; fb = tempfile.mkdtemp(); pk = os.path.join(fb, "pkexec"); log = os.path.join(root, "pk.log")
open(pk, "w").write(f'#!/bin/sh\necho "$@" > {log}\nif [ -e {root}/deny ]; then exit 126; fi\nexec "$@"\n'); os.chmod(pk, 0o755)
os.environ["KEMPT_UPDATE_FORCE_ELEVATE"] = "1"; os.environ["PATH"] = fb + os.pathsep + os.environ["PATH"]
mode["tag"] = "v99.0.0"; mode["script"] = f'echo "$@" > {marker}\n'
s3 = T.Server([]); st, j = s3.api("update/install", {}, ok=False); wait3 = lambda: [s3.api("update/status") for _ in range(1)][0]
for _ in range(60):
    j = s3.api("update/status")
    if j["state"] in ("done", "failed"): break
    time.sleep(0.3)
check("a system-wide copy updates through pkexec", j["state"] == "done" and os.path.exists(log) and root in open(log).read() and "KEMPT_" not in open(log).read().split("curl")[0], (j, open(log).read() if os.path.exists(log) else ""))
check("the installer still got --prefix ", open(marker).read().split() == ["--archive", "--prefix", root], open(marker).read())
open(os.path.join(root, "deny"), "w").write("x")
st, j = s3.api("update/install", {}, ok=False)
for _ in range(60):
    j = s3.api("update/status")
    if j["state"] in ("done", "failed"): break
    time.sleep(0.3)
check("a refused password prompt says nothing was changed", j["state"] == "failed" and "nothing was changed" in j["msg"], j)
s3.stop()
only = tempfile.mkdtemp(); os.symlink(shutil.which("curl"), os.path.join(only, "curl")); os.environ["PATH"] = only   # a PATH with curl and nothing else (CI machines have a real pkexec)
s4 = T.Server([]); st, j = s4.api("update/install", {}, ok=False)
check("without pkexec it points to the terminal command", st == 409 and "sudo" in json.dumps(j), (st, j))
s4.stop()
import subprocess
r = subprocess.run(["/bin/bash", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "packaging", "install.sh"), "-y", "-h"], capture_output=True, text=True)
check("the released installer still accepts -y (older copies send it)", "unknown option" not in r.stderr, r.stderr[-200:])
print(f"\n{T.PASS} passed, {T.FAIL} failed"); sys.exit(1 if T.FAIL else 0)
