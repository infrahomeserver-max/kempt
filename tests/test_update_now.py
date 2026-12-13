"""Update now: runs the installer only when a newer release exists, from the fixed address, into this copy's folder; reports success and failure."""
import http.server, json, os, shutil, sys, tempfile, threading, time
sys.path.insert(0, os.path.dirname(__file__))
import api_common as T
from api_common import check
root = tempfile.mkdtemp(); os.makedirs(os.path.join(root, "bin")); inst = os.path.join(root, "bin", "kempt"); shutil.copy(T.BIN, inst); T.BIN = inst
marker = os.path.join(root, "marker")
mode = {"tag": "v99.0.0", "script": ""}
import hashlib, platform
DEB = b"not really a package"
ARCH = {"x86_64": "amd64", "aarch64": "arm64"}.get(platform.machine(), "amd64"); DEBNAME = f"kempt_99.0.0-1_{ARCH}.deb"
mode["sums"] = lambda: f"{hashlib.sha256(DEB).hexdigest()}  {DEBNAME}\n"
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if "SHA256SUMS" in self.path:
            body = mode["sums"]().encode(); ct = "text/plain"
        elif self.path.endswith(".deb"):
            body = DEB; ct = "application/octet-stream"
        elif "installer" in self.path:
            body = mode["script"].encode(); ct = "text/plain"
        else:
            body = json.dumps({"tag_name": mode["tag"], "html_url": "https://github.com/a/b/releases/tag/x"}).encode(); ct = "application/json"
        self.send_response(200); self.send_header("Content-Type", ct)
        if self.path.endswith(".deb"): self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        if self.path.endswith(".deb") and mode.get("slow"):
            for i in range(0, len(body), len(body) // 12):
                self.wfile.write(body[i:i + len(body) // 12]); self.wfile.flush(); time.sleep(0.25)
        else: self.wfile.write(body)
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
check("a finished update reports 100 percent", j.get("pct") == 100, j)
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

# ---- .deb copies: the package is downloaded and checked as the person, then handed to the root helper through pkexec
import re, subprocess
d2 = tempfile.mkdtemp(); plog = os.path.join(d2, "pk.log"); rcf = os.path.join(d2, "rc"); errf = os.path.join(d2, "err"); pcl = os.path.join(d2, "pkcon.log")
open(os.path.join(d2, "pkexec"), "w").write(f'#!/bin/sh\necho "$@" > {plog}\nif [ -e {errf} ]; then cat {errf} >&2; fi\nexit $(cat {rcf} 2>/dev/null || echo 0)\n')
open(os.path.join(d2, "pkcon"), "w").write(f'#!/bin/sh\necho "$@" > {pcl}\nexit 0\n')
helper = os.path.join(d2, "helper"); open(helper, "w").write("#!/bin/sh\nexit 0\n")
for n in ("pkexec", "pkcon", "helper"): os.chmod(os.path.join(d2, n), 0o755)
os.environ.update({"PATH": d2 + os.pathsep + "/usr/bin" + os.pathsep + "/bin", "KEMPT_UPDATE_FORCE_DEB": "1", "KEMPT_UPDATE_HELPER": helper, "KEMPT_UPDATE_DEB_BASE": f"http://127.0.0.1:{srv.server_port}/debs"})
os.environ.pop("KEMPT_UPDATE_FORCE_ELEVATE", None)
mode["tag"] = "v99.0.0"
s5 = T.Server([])
def run5():
    for f in (plog, pcl):
        if os.path.exists(f): os.remove(f)
    s5.api("update/install", {}, ok=False)
    for _ in range(80):
        j = s5.api("update/status")
        if j["state"] in ("done", "failed"): return j
        time.sleep(0.3)
    return j
j = run5(); a = open(plog).read().split() if os.path.exists(plog) else []
check("a .deb copy installs through the helper", j["state"] == "done" and a[:1] == [helper] and re.fullmatch(r"/tmp/kempt-update-[A-Za-z0-9]+/" + DEBNAME, a[1] or "") and a[2] == hashlib.sha256(DEB).hexdigest(), (j, a))
check("the downloaded package folder is removed afterwards", not os.path.exists(os.path.dirname(a[1])), a)
# a slow download: the percentage must move while it runs (not sit still, then jump)
DEB = os.urandom(1_200_000); mode["slow"] = True
s5.api("update/install", {}, ok=False); seen = []
for _ in range(120):
    j = s5.api("update/status")
    if j["state"] == "working" and isinstance(j.get("pct"), int): seen.append(j["pct"])
    if j["state"] in ("done", "failed"): break
    time.sleep(0.1)
mid = sorted({x for x in seen if 6 <= x <= 87})
check("the percentage moves while a package downloads", len(mid) >= 3 and seen == sorted(seen), (seen, j))
mode["slow"] = False; DEB = b"not really a package"
mode["sums"] = lambda: f"{'0' * 64}  {DEBNAME}\n"
j = run5(); check("a package that does not match its checksum is refused before any password prompt", j["state"] == "failed" and "checksum" in j["msg"] and not os.path.exists(plog), (j, os.path.exists(plog)))
mode["sums"] = lambda: f"{hashlib.sha256(DEB).hexdigest()}  other.deb\n"
j = run5(); check("a release without the checksum is refused", j["state"] == "failed" and not os.path.exists(plog), j)
mode["sums"] = lambda: f"{hashlib.sha256(DEB).hexdigest()}  {DEBNAME}\n"
s5.stop(); os.environ["KEMPT_UPDATE_HELPER"] = os.path.join(d2, "missing"); s5 = T.Server([])
j = run5(); a = open(plog).read() if os.path.exists(plog) else ""
check("an older copy without the helper falls back to apt-get through pkexec", j["state"] == "done" and a.startswith("env DEBIAN_FRONTEND=noninteractive apt-get install -y /tmp/kempt-update-"), (j, a))
open(rcf, "w").write("126"); j = run5()
check("a closed password prompt says nothing was changed", j["state"] == "failed" and "nothing was changed" in j["msg"], j)
open(rcf, "w").write("127"); open(errf, "w").write("pkexec must be setuid root\n"); j = run5()
check("a restricted start uses PackageKit", j["state"] == "done" and os.path.exists(pcl) and "install-local" in open(pcl).read(), (j, os.path.exists(pcl)))
s5.stop()
# the helper itself refuses anything odd before it touches the package manager
hp = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "packaging", "polkit", "kempt-update")
def h(args, env=None): return subprocess.run(["/bin/sh", hp] + args, capture_output=True, env={"PATH": "/usr/bin:/bin", **(env or {})}).returncode
okp = "/tmp/kempt-update-abc123/kempt_1.0.0-1_amd64.deb"
check("the helper refuses to run outside pkexec", h([okp, "a" * 64]) == 64)
check("the helper refuses a path that is not a downloaded Kempt package", h(["/tmp/evil.deb", "a" * 64], {"PKEXEC_UID": "0"}) == 64 and h(["/tmp/kempt-update-x/../../etc/x/kempt_1-1_amd64.deb", "a" * 64], {"PKEXEC_UID": "0"}) == 64)
check("the helper refuses a bad checksum text", h([okp, "xyz"], {"PKEXEC_UID": "0"}) == 64)
check("the helper refuses a file that is not there", h([okp, "a" * 64], {"PKEXEC_UID": "0"}) == 66)

r = subprocess.run(["/bin/bash", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "packaging", "install.sh"), "-y", "-h"], capture_output=True, text=True)
check("the released installer still accepts -y (older copies send it)", "unknown option" not in r.stderr, r.stderr[-200:])
print(f"\n{T.PASS} passed, {T.FAIL} failed"); sys.exit(1 if T.FAIL else 0)
