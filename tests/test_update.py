"""Update check: what it sends, what it accepts, that it asks first, and that nothing else in Kempt goes online."""
import http.server, json, os, re, sys, tempfile, threading
sys.path.insert(0, os.path.dirname(__file__))
import api_common as T
from api_common import check, Server
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# ---- a fake release page on this computer; it records every request it gets
seen, answer = [], {"body": b"", "code": 200}
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        seen.append((self.path, dict(self.headers)))
        self.send_response(answer["code"]); self.send_header("Content-Type", "application/json"); self.end_headers(); self.wfile.write(answer["body"])
    def log_message(self, *a): pass
srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=srv.serve_forever, daemon=True).start()
os.environ["KEMPT_UPDATE_URL"] = f"http://127.0.0.1:{srv.server_port}/repos/a/b/releases/latest"
os.environ["KEMPT_REPO"] = "a/b"
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp(); os.environ["KEMPT_NO_TRAY"] = "1"
d = tempfile.mkdtemp(); f = os.path.join(d, "SECRET-customer-name.json"); open(f, "w").write('{"password":"hunter2"}')
s = Server([f])
def rel(tag, url="https://github.com/a/b/releases/tag/x"):
    answer["body"] = json.dumps({"tag_name": tag, "html_url": url}).encode(); answer["code"] = 200
def chk(**kw):
    return s.api("update/check", kw, ok=False)

rel("v99.0.0"); st, j = chk()
check("newer version is reported", st == 200 and j["newer"] is True and j["latest"] == "99.0.0", (st, j))
check("link to this project's release page is kept", j.get("url", "").startswith("https://github.com/a/b/releases/"), j)
rel("v0.0.1"); st, j = chk(); check("older version is not 'newer'", st == 200 and j["newer"] is False, j)

# what went over the wire
path, hdr = seen[-1]; blob = (path + json.dumps(hdr)).lower()
check("request is one GET to the fixed path", path == "/repos/a/b/releases/latest", path)
check("request carries no file name, content, token or version", not any(w in blob for w in ("secret", "hunter2", "customer", s.token.lower(), "0.2.", "x-token", "cookie", "authorization", d.lower())), hdr)
check("only a plain user-agent is sent", hdr.get("User-Agent") == "kempt-update-check", hdr)

# hostile answers
rel("v1.0.0", "https://evil.example/phish"); st, j = chk(); check("a link to another site is dropped", st == 200 and j["url"] == "", j)
rel("v1.0.0", "javascript:alert(1)"); st, j = chk(); check("javascript: link is dropped", st == 200 and j["url"] == "", j)
rel("<img src=x onerror=alert(1)>"); st, j = chk(); check("tag with markup is refused", st != 200, (st, j))
rel("v1.0.0-rc1\nX: y"); st, j = chk(); check("tag with odd characters is refused", st != 200, (st, j))
answer["body"] = b"not json"; st, j = chk(); check("non-JSON answer is refused", st != 200, (st, j))
answer["body"] = b"[" + b"1," * 600000 + b"1]"; st, j = chk(); check("1.2 MB answer is refused", st != 200, (st, j))
answer["body"] = b"{}"; answer["code"] = 404; st, j = chk(); check("HTTP error is reported, no crash", st != 200, (st, j))
n = len(seen)
st, j = chk(repo="evil/repo"); check("the repository can no longer be chosen", st in (400, 502) and len(seen) == n, (st, j))
check("server still alive", s.api("state/get") is not None)

# ---- the question: asked once, in the page, only when no choice was ever made
from playwright.sync_api import sync_playwright
def run(pw, ask=True, pre=None):
    b = pw.chromium.launch(); p = b.new_page(); p.set_default_timeout(20000)
    p.goto(f"http://127.0.0.1:{s.port}/?t={s.token}" + ("&updask" if ask else ""))
    p.wait_for_selector("#welcome, .tab", state="attached")
    return b, p
with sync_playwright() as pw:
    s.api("state/set", {"patch": {"tourDone": True, "updchk": None}})
    rel("v99.0.0"); n = len(seen)
    b, p = run(pw, ask=False); p.wait_for_timeout(7000)
    check("first run: no pop-up and nothing goes online", p.locator("#upd-ask, .toast:has-text('new Kempt version')").count() == 0 and len(seen) == n, len(seen) - n)
    p.click("#btn-settings"); p.wait_for_selector("#au-yes")
    check("Settings opens on About, which asks the one question inline", p.is_visible("#au-no") and p.evaluate("document.querySelector('.s-nav [data-p=about]').getAttribute('aria-selected')") == "true")
    p.click("#au-no"); p.wait_for_timeout(500)
    check("'No' is remembered as off and nothing was requested", s.api("state/get").get("updchk") is False and len(seen) == n)
    b.close()
    b, p = run(pw); p.wait_for_timeout(7500); p.click("#btn-settings"); p.wait_for_selector("#au-msg")
    check("after 'No' it neither asks again nor goes online", p.locator("#au-yes").count() == 0 and len(seen) == n)
    b.close()
    s.api("state/set", {"patch": {"updchk": None}})
    b, p = run(pw); p.click("#btn-settings"); p.wait_for_selector("#au-yes"); p.click("#au-yes")
    for _ in range(40):
        if len(seen) > n: break
        p.wait_for_timeout(250)
    check("'Yes' checks once and shows the new version", len(seen) == n + 1 and s.api("state/get").get("updchk") is True)
    p.wait_for_selector("#btn-settings.has-upd")
    check("a newer version shows as a small dot, not a popup", p.locator(".toast:has-text('99.0.0')").count() == 0)
    p.wait_for_selector("#au-msg:has-text('99.0.0')")   # Settings is still open on About
    check("About says which version is available", "99.0.0" in p.inner_text("#au-msg"), p.inner_text("#au-msg"))
    check("About shows the install command for this project", "https://github.com/a/b/releases/latest/download/install" in p.eval_on_selector("#au-how", "e=>e.textContent"), p.inner_text("#au-how"))
    check("the release link opens safely in a new tab", p.locator("#au-how a[href='https://github.com/a/b/releases/tag/x'][rel*=noopener][target=_blank]").count() == 1)
    check("General has only the switch (no extra button)", p.locator(".s-body [data-p=general] #au-check, #set-updnow").count() == 0)
    n2 = len(seen); p.evaluate("Update.run(true)"); p.wait_for_timeout(1500)
    check("'Check for updates' in About asks again", len(seen) == n2 + 1, len(seen) - n2)
    b.close()
    s.api("state/set", {"patch": {"updlast": 0}}); n = len(seen)
    b, p = run(pw, ask=False); p.wait_for_timeout(8000)
    check("once on: it checks at start without asking", len(seen) == n + 1, len(seen) - n); b.close()
    n = len(seen); import time; s.api("state/set", {"patch": {"updlast": int(time.time() * 1000)}})
    b, p = run(pw, ask=False); p.wait_for_timeout(8000)
    check("but not again within 12 hours", len(seen) == n, len(seen) - n); b.close()

# ---- nothing else may go online (source scan)
src = {}
for dp, _, fs in os.walk(os.path.join(ROOT, "src")):
    for fn in fs:
        if fn.endswith(".rs"): src[os.path.join(dp, fn)] = open(os.path.join(dp, fn), encoding="utf-8").read()
code = "\n".join(re.sub(r"(?m)^\s*//.*$", "", v) for v in src.values())
deps = open(os.path.join(ROOT, "Cargo.toml")).read().split("[dependencies]")[1].split("[profile")[0]
check("no HTTP/TLS/socket crate is a dependency", not re.search(r"(?im)^(ureq|reqwest|hyper|isahc|attohttpc|surf|curl|openssl|rustls|native-tls|tokio|async-std|socket2|trust-dns|hickory)\b", deps), deps[:400])
conn = [os.path.basename(k) for k, v in src.items() if re.search(r"TcpStream::connect|UdpSocket|ToSocketAddrs", re.sub(r"(?m)^\s*//.*$", "", v))]
check("outgoing sockets only talk to 127.0.0.1 (service.rs)", set(conn) <= {"service.rs"} and "TcpStream::connect_timeout(&addr" in src[os.path.join(ROOT, "src/service.rs")], conn)
curl_users = [os.path.basename(k) for k, v in src.items() if re.search(r'Command::new\("(curl|wget|pwsh|nc|ncat|ssh|scp|ftp)"', v)]
check("only service.rs starts curl", curl_users == ["service.rs"], curl_users)
# PowerShell is also how Windows hands over the clipboard text (clip.rs). It may only run fixed Get-Clipboard / Set-Clipboard commands, never anything built from data.
ps_users = sorted(os.path.basename(k) for k, v in src.items() if re.search(r'Command::new\("powershell"', v))
clipsrc = src[os.path.join(ROOT, "src/clip.rs")]
ps_args = re.findall(r'Command::new\("powershell"\);\s*c\.args\(\[(.*?)\]\);', clipsrc, re.S)
check("PowerShell is started only by service.rs and clip.rs, and clip.rs runs only fixed Get-Clipboard / Set-Clipboard text", ps_users == ["clip.rs", "service.rs"] and len(ps_args) == 2 and all("format!" not in a and ("Get-Clipboard" in a or "Set-Clipboard" in a) for a in ps_args), (ps_users, ps_args))
sv = src[os.path.join(ROOT, "src/service.rs")]
check("the update address is built from a fixed host", 'format!("https://api.github.com/repos/{r}/releases/latest")' in sv)
check("curl is told: ignore .curlrc, https only, size and time limits", all(x in sv for x in ('"-q"', '"--proto"', '"--max-filesize"', '"--max-time"')))
cmds = re.findall(r'Command::new\("curl"\)(.*?)\.(?:output|spawn)\(\)', sv, re.S)
bad = r'"(-d|--data|-F|--form|-T|--upload-file|-X|--json|-b|--cookie)"|--data'
# two places: the check (a plain read, by itself) and the Update now download (only when you click it); neither can send anything
check("curl runs in two places only (the check; the Update now download), and neither can upload", len(cmds) == 2 and not any(re.search(bad, c) for c in cmds) and all('"--proto"' in c and '"--max-filesize"' in c for c in cmds), cmds)
check("Update now's download only starts from the click and only from this project's release address", sv.count("fn update_deb") == 1 and "releases/download/{tag}" in sv and "update_deb(&tag)" in sv)
ui = open(os.path.join(ROOT, "ui/index.html"), encoding="utf-8").read()
check("page CSP still only allows its own origin", "connect-src 'self'" in src[os.path.join(ROOT, "src/server.rs")] and "connect-src 'self';" in src[os.path.join(ROOT, "src/server.rs")])
ext = set(re.findall(r"""(?:src|href)\s*=\s*["'](https?://[^"']+)""", ui)) | set(re.findall(r"""@import\s+url\(["']?(https?://[^)"']+)""", ui)) | set(re.findall(r"""fetch\(\s*[`'"](https?://[^`'"]+)""", ui))
check("the page loads nothing from other sites", not [u for u in ext if "127.0.0.1" not in u and not u.startswith("https://github.com/")] , ext)
check("the page has no beacon/WebSocket/EventSource/worker script", not re.search(r"sendBeacon|new WebSocket|new EventSource|importScripts|new Worker|serviceWorker", ui))
check("every XHR/fetch goes to its own /api/ address", all(u.startswith("/api/") or u.startswith("'/api/") for u in re.findall(r"""(?:\.open\(\s*'POST',\s*|fetch\(\s*)['`"]?([^'`",)\s]+)""", ui) if not u.startswith(("c", "this"))) and not re.search(r"fetch\(\s*['`\"]https?:", ui))
print(f"\n{T.PASS} passed, {T.FAIL} failed"); sys.exit(1 if T.FAIL else 0)
