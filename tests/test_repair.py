"""Format repairs broken JSON and XML: good files are broken at random (a bracket or tag missing, extra or wrong) and the result is compared with the original."""
import atexit, json, os, random, re, sys, tempfile
import xml.etree.ElementTree as ET
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()   # its own Kempt, never one that is already running
import api_common
from api_common import *

R = random.Random(int(os.environ.get("SEED", "7"))); N = int(os.environ.get("N", "150")); OLD = os.environ.get("OLD_FIX") == "1"
WORDS = ["id", "name", "user", "rows", "page", "tags", "data", "items", "total", "address", "city", "note", "}", "]", "a,b", "x: y", "{"]


def val(d):
    k = R.random()
    if d < 4 and k < .28: return obj(d + 1)
    if d < 4 and k < .5: return [val(d + 1) for _ in range(R.randint(1, 4))] if R.random() < .5 else [obj(d + 2) for _ in range(R.randint(1, 4))]
    return R.choice([1, 2.5, True, None, "text", "a } b", "x ] , y", "it's \"q\"", "http://x/y"])


def obj(d=0): return {w + (str(i) if R.random() < .5 else ""): val(d) for i, w in enumerate(R.sample(WORDS[:12], R.randint(2, 5)))}


def struct(t):   # places of the closing brackets outside strings
    out, q, e = [], False, False
    for i, c in enumerate(t):
        if q: q, e = (c != '"' or e), (c == "\\" and not e)
        elif c == '"': q = True
        elif c in "}]": out.append(i)
    return out


def drop(t):
    i = R.choice(struct(t)); return t[:i] + t[i + 1:]


def drop_line(t):   # the whole line of a closing bracket is gone, comma too
    i = R.choice(struct(t)); a = t.rfind("\n", 0, i) + 1; b = t.find("\n", i); b = len(t) if b < 0 else b + 1
    return t[:a] + t[b:] if t[a:i].strip() == "" else t[:i] + t[i + 1:]


def extra(t):
    i = R.choice(struct(t)); return t[:i] + t[i] + t[i:]


def wrong(t):
    i = R.choice(struct(t)); return t[:i] + ("]" if t[i] == "}" else "}") + t[i + 1:]


def el(d=0):
    n = R.choice(["Worker", "Name", "ID", "Data", "Item", "w:Ref", "Address"]); a = R.choice(["", ' type="a > b"', " n='1'"])
    if d >= 4 or (d > 0 and R.random() < .45): return f"{'  ' * d}<{n}{a}>{R.choice(['x', '12', 'a &amp; b', 'two words'])}</{n}>\n"
    return f"{'  ' * d}<{n}{a}>\n" + "".join(el(d + 1) for _ in range(R.randint(1, 4))) + f"{'  ' * d}</{n}>\n"


def xdrop(t):
    m = R.choice(list(re.finditer(r"</[^>]+>", t))); return t[:m.start()] + t[m.end():]


def xwrong(t):
    m = R.choice(list(re.finditer(r"</([^>]+)>", t))); return t[:m.start()] + "</" + m[1][:-1] + "q>" + t[m.end():]


def shape(t):
    f = lambda e: (e.tag, sorted(e.attrib.items()), (e.text or "").strip(), [f(c) for c in e]); return f(ET.fromstring(re.sub(r"(</?)w:", r"\1w_", t)))


def main():
    s = Server(); atexit.register(s.p.kill)
    def tidy(t, name):
        i = opened(t, name)
        if OLD:
            st, r = s.api("doc/fix", {"id": i, "indent": 2}, ok=False); r["notes"] = {"list": [], "count": 0}
        else: st, r = s.api("doc/format", {"id": i, "indent": 2, "repair": True}, ok=False)
        txt = s.api("doc/text", {"id": i})["text"]; s.api("doc/close", {"id": i})
        return st, r, txt
    d = tempfile.mkdtemp()
    def opened(t, name):
        p = os.path.join(d, name); open(p, "w", newline="").write(t); return s.api("open", {"path": p})["info"]["id"]
    def rate(what, make, brk, same, name, least, where=None):
        good = lines = broke = 0; worst = None
        for _ in range(N):
            o = make(); b = brk(o); st, r, out = tidy(b, name)
            if st != 200: broke += 1; worst = worst or ("error", b, r); continue
            try: eq = same(out, o)
            except Exception as e: broke += 1; worst = ("not valid", b, out); continue
            good += eq
            if not eq and worst is None: worst = ("differs", b, out)
            L = out.split("\n"); lines += all(0 < n["line"] <= len(L) and (n["act"] == "removed" or n["what"] in L[n["line"] - 1]) for n in r["notes"]["list"]) and r["notes"]["count"] > 0
        pct = 100 * good // N; print(f"        {what}: {pct}% exactly as before, {broke} not repaired, line numbers right in {lines}")
        if os.environ.get("SHOW") and worst: print(worst[0], "\n" + worst[1], "\n-->\n", worst[2])
        check(f"{what}: at least {least}% come back exactly as they were", OLD or pct >= least, pct); check(f"{what}: the result is always valid", OLD or not broke, worst); check(f"{what}: every guess names the right line", OLD or lines == N - broke, lines)
    def J():   # with at least three blocks, so there is something to get wrong
        while True:
            t = json.dumps(obj(), indent=2) + "\n"
            if len(struct(t)) >= 3: return t
    js = lambda a, b: json.loads(a) == json.loads(b); X = lambda: '<?xml version="1.0"?>\n' + el(); xs = lambda a, b: shape(a) == shape(b)
    rate("JSON, a closing bracket missing", J, drop, js, "a.json", 97)
    rate("JSON, the line of a closing bracket missing", J, drop_line, js, "a.json", 97)
    rate("JSON, two missing", J, lambda t: drop(drop(t)), js, "a.json", 93)
    rate("JSON, one too many", J, extra, js, "a.json", 90)
    rate("JSON, the wrong kind", J, wrong, js, "a.json", 95)
    J1 = lambda: json.dumps(json.loads(J()), separators=(",", ":"))   # everything on one line: there is nothing to go by but what comes next
    rate("one-line JSON, a closing bracket missing", J1, drop, js, "a.json", 60)
    rate("one-line JSON, one too many", J1, extra, js, "a.json", 50)
    rate("one-line JSON, the wrong kind", J1, wrong, js, "a.json", 85)
    rate("XML, a closing tag missing", X, xdrop, xs, "a.xml", 90)
    rate("XML, a closing tag with a wrong name", X, xwrong, xs, "a.xml", 95)
    for _ in range(40):
        o = J(); st, r, out = tidy(o, "a.json")
        if not (st == 200 and r["changed"] is False if not OLD else True) or not js(out, o): check("a good file is left alone", False, out); break
    else: check("40 good files: nothing is changed, nothing is reported", True)
    st, r, out = tidy('{"body":"{\\"k\\": 1}"}', "a.json"); check("text inside a value stays text", OLD or json.loads(out) == {"body": "{\"k\": 1}"}, out)
    st, r, out = tidy('[2026-01-01 10:00] started\n[2026-01-01 10:01] {"a": 1\n', "a.txt"); check("a log in a text file is not 'repaired'", OLD or st != 200, out)
    st, r, out = tidy('{\n  "a": [1,\n  "b": 2\n}\n', "a.txt"); check("broken JSON in a text file is", OLD or (st == 200 and json.loads(out) == {"a": [1], "b": 2}), out)
    i = opened('{"a": 1', "b.json"); st, r = s.api("doc/format", {"id": i, "indent": 2}, ok=False); check("without 'repair' a broken file is still an error", st != 200, r)
    s.stop(); print(f"\n{api_common.PASS} passed, {api_common.FAIL} failed"); sys.exit(1 if api_common.FAIL else 0)


main()
