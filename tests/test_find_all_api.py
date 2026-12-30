"""Find everywhere, API level: correctness, access control, odd folders, odd input, many files, many requests at once, speed."""
import json, os, random, sys, tempfile, threading, time, zipfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import api_common as A
from api_common import check, Server
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()
d = tempfile.mkdtemp()
def w(rel, t, mode="w"):
    p = os.path.join(d, rel); os.makedirs(os.path.dirname(p), exist_ok=True); open(p, mode).write(t); return p
w("a.txt", "x\nNeedle one\nNEEDLE two\n"); w("sub/b.log", "needle three\n"); w("sub/deeper/c.md", "no\nneedle four\n")
w("bin.dat", b"needle\0\0", "wb"); w(".hidden/h.txt", "needle hidden\n"); w("node_modules/n.txt", "needle nm\n"); w("empty.txt", "")
w("crlf.txt", "a\r\nneedle crlf\r\n"); w("uni.txt", "ünïcode needle ✓ ".encode().decode() + "\n"); w("long.txt", "x" * 100000 + " needle " + "y" * 100000 + "\n")
os.symlink(d, os.path.join(d, "loop"))
s = Server([w("open.txt", "needle open\n")])
spec = lambda q, **k: dict({"q": q}, **k)
def fa(sp, folder="", ids=(), sources=()): return s.api("find/all", {"spec": sp, "ids": list(ids), "folder": folder, "sources": list(sources)})
r = fa(spec("needle"), d)
names = [h["name"] for h in r["hits"]]
check("finds text in nested folders, case-insensitively", {"a.txt", "b.log", "c.md", "crlf.txt", "uni.txt", "long.txt"} <= set(names), names)
check("skips binary files, hidden folders, node_modules and empty files", not ({"bin.dat", "h.txt", "n.txt", "empty.txt"} & set(names)), names)
check("a symlink loop does not hang or repeat files", not any("/loop/" in h["path"] for h in r["hits"] if h["path"]) and len({h["path"] for h in r["hits"] if h["name"] == "b.log"}) == 1)
check("line numbers are right (0-based) and CRLF does not leak into the text", [h for h in r["hits"] if h["name"] == "crlf.txt"][0]["line"] == 1 and "\r" not in [h for h in r["hits"] if h["name"] == "crlf.txt"][0]["text"])
lh = [h for h in r["hits"] if h["name"] == "long.txt"][0]
check("a 200 KB line is cut down around the match and the match span fits", len(lh["text"]) <= 260 and lh["text"][lh["spans"][0][0]:lh["spans"][0][1]].lower() == "needle", lh["spans"])
uh = [h for h in r["hits"] if h["name"] == "uni.txt"][0]
check("match spans count characters, not bytes (non-ASCII text)", uh["text"][uh["spans"][0][0]:uh["spans"][0][1]] == "needle", uh)
check("empty search returns nothing", fa(spec(""), d)["hits"] == [])
check("a folder that does not exist is refused with a message", s.api("find/all", {"spec": spec("x"), "folder": os.path.join(d, "nope")}, ok=False)[0] == 400)
check("a file given as the folder is refused", s.api("find/all", {"spec": spec("x"), "folder": os.path.join(d, "a.txt")}, ok=False)[0] == 400)
check("a bad regular expression is refused cleanly", s.api("find/all", {"spec": spec("(", regex=True), "folder": d}, ok=False)[0] == 400)
w("ww.txt", "needles only\nneedle alone\n")
check("whole word: 'needles' is not a match for 'needle'", [h["text"] for h in fa(spec("needle", word=True), d)["hits"] if h["name"] == "ww.txt"] == ["needle alone"])
cs = fa(spec("NEEDLE", case=True), d)["hits"]; check("match case finds only the upper-case line", [h["text"] for h in cs] == ["NEEDLE two"], cs)
# access control
st, _ = s.req("POST", "/api/find/all", {"spec": spec("x"), "folder": d}); check("no token: refused", st in (401, 403), st)
st, _ = s.req("POST", "/api/find/all", {"spec": spec("x"), "folder": d}, {"X-Token": "0" * 32}); check("wrong token: refused", st in (401, 403), st)
st, _ = s.req("POST", "/api/find/all", {"spec": spec("x"), "folder": d}, {"X-Token": s.token}, host="evil.example"); check("foreign Host header (DNS rebinding): refused", st in (400, 403, 421), st)
st, _ = s.req("POST", "/api/find/all", {"spec": spec("x"), "folder": d}, {"X-Token": s.token, "Origin": "http://evil.example"}); check("foreign Origin: refused", st in (400, 403), st)
st, _ = s.req("GET", "/api/find/all", None, {"X-Token": s.token}); check("GET is not an API call", st != 200, st)
# junk input
for name, body in [("spec missing", {}), ("spec a string", {"spec": "needle"}), ("ids not a list", {"spec": spec("n"), "ids": "x"}), ("ids huge numbers", {"spec": spec("n"), "ids": [2**63, -1, 1.5, None, "a"]}),
                   ("folder a number", {"spec": spec("n"), "folder": 5}), ("sources junk", {"spec": spec("n"), "sources": [1, None, {"a": 1}]}), ("100000 ids", {"spec": spec("n"), "ids": list(range(100000))})]:
    st, j = s.api("find/all", body, ok=False)
    check(f"junk input ({name}) gives an answer, not a crash", st in (200, 400), (st, j))
oid = s.api("open", {"path": os.path.join(d, "open.txt")})["info"]["id"]
r = fa(spec("needle"), d, ids=[oid]); op = [h for h in r["hits"] if h["name"] == "open.txt"]
check("a file that is open is searched as the open file, once, not again from the folder", len(op) == 1 and op[0].get("doc") == oid, op)
check("the server still answers after the junk", s.api("find/all", {"spec": spec("needle"), "folder": d})["files"] >= 5)
# regex fuzz
random.seed(7); bad = 0; t0 = time.time()
alphabet = "()[]{}*+?.|\\^$ab-,x"
for i in range(300):
    p = "".join(random.choice(alphabet) for _ in range(random.randint(1, 12)))
    st, j = s.api("find/all", {"spec": spec(p, regex=True), "folder": d}, ok=False)
    if st not in (200, 400): bad += 1
check("300 random regular expressions: never a crash or a 5xx", bad == 0, bad)
check("and the pathological ones (nested repeats) finish quickly", time.time() - t0 < 60, time.time() - t0)
t1 = time.time(); st, j = s.api("find/all", {"spec": spec("(a+)+$", regex=True), "folder": d}, ok=False); check("catastrophic-backtracking pattern returns in under 5 s", time.time() - t1 < 5, time.time() - t1)
# files that try to break the search
import struct, zlib
def fresh(): return tempfile.mkdtemp()
def docx(p, xml, forge=None):
    with zipfile.ZipFile(p, "w", zipfile.ZIP_DEFLATED) as z: z.writestr("word/document.xml", xml)
    if forge is not None:
        b = bytearray(open(p, "rb").read()); i = b.rfind(b"PK\x01\x02"); b[i + 24:i + 28] = struct.pack("<I", forge); open(p, "wb").write(b)
W = '<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>%s</w:t></w:r></w:p></w:body></w:document>'
def timed(body):
    out = []; th = threading.Thread(target=lambda: out.append(s.api("find/all", body, ok=False)), daemon=True); t = time.time(); th.start(); th.join(15); return (out[0] if out else (0, "no answer")), time.time() - t
if hasattr(os, "mkfifo"):
    e = fresh()
    for n in ("a.pdf", "b.docx", "c.xlsx", "d.txt"): os.mkfifo(os.path.join(e, n))
    (st, j), dt = timed({"spec": spec("needle"), "folder": e}); check("named pipes with document names do not hang the search", st == 200 and dt < 3, (st, dt))
def peak():
    try: return int([l for l in open(f"/proc/{s.p.pid}/status") if l.startswith("VmHWM")][0].split()[1]) // 1024
    except OSError: return 0
e = fresh(); docx(os.path.join(e, "bomb.docx"), W % (" " * (400 << 20))); docx(os.path.join(e, "forged.docx"), W % ("needle" + " " * (400 << 20)), forge=1000); docx(os.path.join(e, "good.docx"), W % "needle ok")
m0 = peak(); (st, j), dt = timed({"spec": spec("needle"), "folder": e})
check("a document that unpacks to 400 MB is left out, the good one beside it is found, and the page is told", st == 200 and [h["name"] for h in j["hits"]] == ["good.docx"] and j["skipped"] == 1, (st, str(j)[:200]))
check(f"and memory stays low (peak {m0} -> {peak()} MB)", peak() - m0 < 150, peak())
st, j = s.api("open", {"path": os.path.join(e, "forged.docx")}, ok=False); check("opening a file with a forged size is refused with a message", st == 400, (st, str(j)[:200]))
e = fresh(); body = zlib.compress(b" " * (300 << 20), 9)
objs = [b"<</Type/Catalog/Pages 2 0 R>>", b"<</Type/Pages/Kids[3 0 R]/Count 1>>", b"<</Type/Page/Parent 2 0 R/MediaBox[0 0 9 9]/Contents 4 0 R>>", b"<</Length %d/Filter/FlateDecode>>stream\n" % len(body) + body + b"\nendstream"]
b = b"%PDF-1.4\n"; off = []
for i, o in enumerate(objs): off.append(len(b)); b += b"%d 0 obj" % (i + 1) + o + b"endobj\n"
x = len(b); b += b"xref\n0 5\n0000000000 65535 f \n" + b"".join(b"%010d 00000 n \n" % o for o in off) + b"trailer<</Size 5/Root 1 0 R>>\nstartxref\n%d\n%%%%EOF" % x
open(os.path.join(e, "bomb.pdf"), "wb").write(b); w0 = peak(); (st, j), dt = timed({"spec": spec("needle"), "folder": e})
check(f"a PDF page that unpacks to 300 MB: answered in {dt:.1f} s, memory low ({w0} -> {peak()} MB)", st == 200 and dt < 5 and peak() - w0 < 150, (st, dt, peak()))
e = fresh(); open(os.path.join(e, ".secret.txt"), "w").write("needle\n"); check("a hidden file is not searched", fa(spec("needle"), e)["hits"] == [])
e = fresh(); xl = os.path.join(e, "book.xlsx")
with zipfile.ZipFile(xl, "w") as z:
    z.writestr("xl/workbook.xml", '<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="One" sheetId="1" r:id="r1"/><sheet name="Two" sheetId="2" r:id="r2"/></sheets></workbook>')
    z.writestr("xl/_rels/workbook.xml.rels", '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="x" Target="worksheets/sheet1.xml"/><Relationship Id="r2" Type="x" Target="worksheets/sheet2.xml"/></Relationships>')
    for i in (1, 2): z.writestr(f"xl/worksheets/sheet{i}.xml", '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>needle</t></is></c></row></sheetData></worksheet>')
check("both sheets of a workbook are searched", [h["sheet"] for h in fa(spec("needle"), e)["hits"]] == ["One", "Two"])
check("a sheet that is open is not listed again, the other sheet still is", [h["sheet"] for h in fa(spec("needle"), e, sources=[xl + "\u0001One"])["hits"]] == ["Two"])
e = fresh(); open(os.path.join(e, "many.txt"), "w").write("needle\n" * 500); open(os.path.join(e, "z.txt"), "w").write("needle\n"); j = fa(spec("needle"), e)
check("500 matches in one file: 200 are listed, it says there are more, and the next file is still searched", len(j["hits"]) == 201 and j["truncated"], (len(j["hits"]), j["truncated"]))
e = fresh(); open(os.path.join(e, "e.txt"), "w", encoding="utf-8").write("\U0001F600\U0001F600 needle\n"); check("after two emoji the highlight still starts at the word (UTF-16 positions)", fa(spec("needle"), e)["hits"][0]["spans"] == [[5, 11]])
random.seed(3); e = fresh(); docx(os.path.join(e, "ok.docx"), W % "needle"); raw = open(os.path.join(e, "ok.docx"), "rb").read(); pdf = b
for i in range(300):
    src = bytearray(raw if i % 2 else pdf[:4000])
    for _ in range(random.randint(1, 20)): src[random.randrange(len(src))] = random.randrange(256)
    open(os.path.join(e, f"f{i}." + (random.choice(["docx", "xlsx", "odt", "pptx"]) if i % 2 else "pdf")), "wb").write(src)
(st, j), dt = timed({"spec": spec("needle"), "folder": e}); check("300 damaged documents: answered, the good one is found", st == 200 and "ok.docx" in [h["name"] for h in j["hits"]], (st, dt))
# many files
big = tempfile.mkdtemp()
for i in range(3000):
    p = os.path.join(big, f"d{i % 30}"); os.makedirs(p, exist_ok=True); open(os.path.join(p, f"f{i}.txt"), "w").write("line\n" * 20 + ("needle\n" if i % 2 == 0 else ""))
t0 = time.time(); r = s.api("find/all", {"spec": spec("needle"), "folder": big}); dt = time.time() - t0
check(f"3000 files / 1500 matches: capped at 1000 and marked truncated ({dt:.1f} s)", len(r["hits"]) == 1000 and r["truncated"], (len(r["hits"]), r["truncated"]))
check("a big folder is answered in under 9 s (the search budget is 8 s)", dt < 9, dt)
t0 = time.time(); r = s.api("find/all", {"spec": spec("zzzzqqq"), "folder": big}); dt = time.time() - t0
check(f"3000 files, no match: all read, no truncation ({dt:.1f} s)", r["hits"] == [] and not r["truncated"] and dt < 8, dt)
# at once
res = []
def one():
    try: res.append(s.api("find/all", {"spec": spec("needle"), "folder": d})["files"])
    except Exception as e: res.append(str(e))
th = [threading.Thread(target=one) for _ in range(30)]; t0 = time.time(); [t.start() for t in th]; [t.join() for t in th]
check(f"30 searches at the same time all succeed ({time.time() - t0:.1f} s)", all(isinstance(x, int) and x >= 5 for x in res), res[:5])
check("the server is still healthy afterwards", s.api("find/all", {"spec": spec("needle"), "folder": d})["files"] >= 5)
s.stop()
print(f"{A.PASS} passed, {A.FAIL} failed"); sys.exit(1 if A.FAIL else 0)
