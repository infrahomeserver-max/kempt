"""JSON query route (API level): documents, JSON Lines, errors, limits."""
import json, os, sys, tempfile, time
sys.path.insert(0, os.path.dirname(__file__))
from apitools import *
check, st = make_checker()
d = tempfile.mkdtemp(); P = lambda n: os.path.join(d, n)
shop = {"shop": "Corner", "items": [{"id": 1, "name": "pen", "price": 2.5, "tags": ["a", "b"]}, {"id": 2, "name": "book", "price": 12, "tags": []}, {"id": 3, "name": "lamp", "price": 30, "tags": ["x"]}], "z": 1, "a": 2}
json.dump(shop, open(P("shop.json"), "w"), indent=2)
with open(P("events.jsonl"), "w") as f:
    for i in range(300000):
        f.write(json.dumps({"ts": i, "level": "error" if i % 1000 == 0 else "info", "user": {"id": i % 50}, "msg": f"event {i}"}) + "\n")
    f.write("not json at all\n")
open(P("bad.json"), "w").write('{"a": [1, 2,')
open(P("text.log"), "w").write("hello\nworld\nthis is not json\nat all\nreally\n")
s = Server([P("shop.json")])
try:
    sid = s.api("startup")["tabs"][0]["info"]["id"]
    q = lambda doc, qs, **k: s.api("json/query", dict({"id": doc, "q": qs}, **k))
    r = q(sid, ".items[?(@.price > 10)].name")
    check("filter result", r["count"] == 2 and r["preview"] == ['"book"', '"lamp"'] and r["mode"] == "document", r)
    check("count pipe", q(sid, ".items[*] | count")["preview"] == ["3"])
    check("sum pipe", q(sid, ".items[*].price | sum")["preview"] == ["44.5"])
    check("recursion", q(sid, "..name")["count"] == 3)
    check("no match is a result of zero", q(sid, ".nope")["count"] == 0)
    o = q(sid, ".items[*]", open=True)
    check("open results in a new document", o["info"] and o["info"]["name"] == "shop query.json", o["info"])
    got = "".join(l["t"] + "\n" for l in s.api("lines", {"id": o["info"]["id"], "from": 0, "count": 500})["lines"])
    check("results are valid JSON with the original key order", json.loads(got)[0] == shop["items"][0] and list(json.loads(got)[0].keys()) == ["id", "name", "price", "tags"], got[:120])
    whole = q(sid, ".", open=True)
    got = "".join(l["t"] + "\n" for l in s.api("lines", {"id": whole["info"]["id"], "from": 0, "count": 500})["lines"])
    check("whole document comes back with its key order", list(json.loads(got)[0].keys()) == ["shop", "items", "z", "a"], got[:60])
    # errors
    for qs, want in [("", "Type a query"), (".a[", "Query error"), (".a | wobble", "not a known step"), ("a b", "unexpected")]:
        c, j = s.api("json/query", {"id": sid, "q": qs}, ok=False)
        check("error for %r" % qs, c == 400 and want in j["error"], j)
    c, j = s.api("json/query", {"id": sid}, ok=False); check("missing query is an error", c == 400, j)
    # JSON Lines
    ev = s.api("open", {"path": P("events.jsonl")})["info"]["id"]
    t0 = time.time(); rss0 = s.rss_mb()
    r = q(ev, ".level")
    check("JSON Lines: mode and count (%.1fs)" % (time.time() - t0), r["mode"] == "lines" and r["count"] == 300000 and r["skipped"] == 1, r)
    r = q(ev, ".[?(@.level == \"error\")]") if False else q(ev, "level")
    r = q(ev, ".user.id | count")
    check("JSON Lines: pipes work over all lines", r["preview"] == ["300000"], r)
    e = q(ev, ".msg")
    check("JSON Lines: preview and line numbers", e["preview"][0] == '"event 0"' and e["lines"][:3] == [1, 2, 3] and e["truncated"], e)
    err_only = s.api("json/query", {"id": ev, "q": "..msg", "open": True})
    check("JSON Lines: results open as .jsonl", err_only["info"]["name"] == "events query.jsonl", err_only["info"])
    check("memory stayed reasonable (%d -> %d MB)" % (rss0, s.rss_mb()), s.rss_mb() - rss0 < 700, (rss0, s.rss_mb()))
    # broken / not json
    bd = s.api("open", {"path": P("bad.json")})["info"]["id"]
    c, j = s.api("json/query", {"id": bd, "q": "."}, ok=False)
    check("broken JSON is explained", c == 400 and "not valid JSON" in j["error"], j)
    td = s.api("open", {"path": P("text.log")})["info"]["id"]
    c, j = s.api("json/query", {"id": td, "q": "."}, ok=False)
    check("plain text is explained", c == 400 and "not valid JSON" in j["error"], j)
    # one huge single-line JSON: refused, memory does not blow up
    with open(P("huge.json"), "w") as f:
        f.write('{"rows":[' + ",".join('{"k":%d,"v":"xxxxxxxxxxxxxxxx"}' % i for i in range(2_200_000)) + ']}')
    sz = os.path.getsize(P("huge.json"))
    hd = s.api("open", {"path": P("huge.json")})["info"]["id"]
    rss0 = s.rss_mb()
    c, j = s.api("json/query", {"id": hd, "q": ".rows[0]"}, ok=False)
    check("huge single JSON (%d MB) is refused politely" % (sz >> 20), c == 400 and ("48 MB" in j["error"] or "not valid" in j["error"]), j)
    check("and memory stayed small (%d -> %d MB)" % (rss0, s.rss_mb()), s.rss_mb() - rss0 < 300, (rss0, s.rss_mb()))
    check("server still answers", s.api("startup") is not None)
finally:
    s.stop()
print(f"\n{st['p']} passed, {st['f']} failed"); sys.exit(1 if st["f"] else 0)
