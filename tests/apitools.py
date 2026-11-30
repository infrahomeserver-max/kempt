"""Small helpers for tests that talk to `kempt gui` over HTTP."""
import http.client, json, os, re, subprocess, tempfile
BIN = os.environ.get("KEMPT_BIN") or os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "target", "release", "kempt" + (".exe" if os.name == "nt" else ""))

class Server:
    def __init__(self, files=()):
        self.cfg = tempfile.mkdtemp()
        self.p = subprocess.Popen([BIN, "gui", "--no-open", *files], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, env=dict(os.environ, KEMPT_CONFIG_DIR=self.cfg))
        line = ""
        while "http://" not in line:
            line = self.p.stdout.readline()
            if not line and self.p.poll() is not None:
                raise RuntimeError(self.p.stderr.read())
        m = re.search(r"http://127.0.0.1:(\d+)/\?t=([0-9a-f]+)", line)
        self.port, self.token = int(m.group(1)), m.group(2)
    def api(self, name, body=None, ok=True):
        c = http.client.HTTPConnection("127.0.0.1", self.port, timeout=600)
        c.request("POST", "/api/" + name, json.dumps(body or {}), {"Host": f"127.0.0.1:{self.port}", "X-Token": self.token, "Content-Type": "application/json"})
        r = c.getresponse(); raw = r.read(); c.close(); j = json.loads(raw)
        if ok and r.status != 200:
            raise AssertionError(f"{name}: {r.status} {j}")
        return j if ok else (r.status, j)
    def rss_mb(self):
        for l in open(f"/proc/{self.p.pid}/status"):
            if l.startswith("VmRSS"): return int(l.split()[1]) // 1024
    def stop(self):
        self.p.terminate(); self.p.wait(timeout=5)

def make_checker():
    st = {"p": 0, "f": 0}
    def check(name, cond, detail=""):
        if cond: st["p"] += 1; print(f"  PASS  {name}")
        else: st["f"] += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
    return check, st

def lines_of(srv, doc_id, start=0, count=500):
    return [l["t"] for l in srv.api("lines", {"id": doc_id, "from": start, "count": count})["lines"]]
