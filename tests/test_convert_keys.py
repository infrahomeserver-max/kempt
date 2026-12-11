"""CSV -> JSON puts nested data back (a.b columns, JSON text in cells); Redact masks the values of named keys; the schema error says what is wrong."""
import json, os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from apitools import *
check, st = make_checker()
d = tempfile.mkdtemp(); P = lambda n: os.path.join(d, n)
data = [{"id": 1, "name": "John Doe", "email": "john@example.com", "age": 30, "roles": ["admin", "editor"], "address": {"city": "Springfield", "geo": {"lat": 1.5}}, "tags": []},
        {"id": 2, "name": "Ann", "email": "ann@example.com", "age": 41, "roles": [], "address": {"city": "Salem", "geo": {"lat": 2}}, "tags": ["x"]}]
open(P("people.json"), "w").write(json.dumps(data, indent=2))
open(P("list.json"), "w").write(json.dumps([{"a": 1}]))
s = Server([P("people.json")])
try:
    people = s.api("startup")["tabs"][0]["info"]["id"]; lst = s.api("open", {"path": P("list.json")})["info"]["id"]
    text = lambda i: "\n".join(lines_of(s, i, 0, 2000))
    # JSON -> CSV -> JSON gives back what it started from
    c = s.api("json/convert", {"id": people, "kind": "json-csv"})
    csv_id = c["info"]["id"]
    flat = s.api("json/convert", {"id": csv_id, "kind": "csv-json", "infer": True, "nest": False})
    fj = json.loads(text(flat["info"]["id"]))
    check("without the option the file stays flat (a.b keys, JSON text in cells)", fj[0].get("address.city") == "Springfield" and fj[0]["roles"] == '["admin","editor"]', fj[0])
    back = s.api("json/convert", {"id": csv_id, "kind": "csv-json", "infer": True, "nest": True})
    bj = json.loads(text(back["info"]["id"]))
    check("with it, the original data comes back exactly", bj == data, bj)
    check("key order is kept", list(bj[0].keys()) == list(data[0].keys()), list(bj[0].keys()))
    # redact the values of named keys
    r = s.api("redact", {"id": people, "keys": "name\nEmail"})
    out = text(r["info"]["id"])
    oj = json.loads(out)
    check("the values of those keys are masked, in every record", [x["name"] for x in oj] == ["[REDACTED]"] * 2 and [x["email"] for x in oj] == ["[REDACTED]"] * 2, out[:300])
    check("the keys stay and other values are untouched", oj[0]["age"] == 30 and oj[1]["address"]["city"] == "Salem" and oj[0]["roles"] == ["admin", "editor"])
    check("the report names the rule", any("keys you named" in b["rule"] and b["count"] == 4 for b in r["by"]), r["by"])
    r2 = s.api("redact", {"id": people, "keys": "age", "rules": {k: False for k in ("urlcreds", "jwt", "bearer", "secrets", "keys", "email", "card", "ipv4", "ipv6")}})
    o2 = json.loads(text(r2["info"]["id"]))
    check("a number under a named key becomes a string, so the file is still valid JSON", [x["age"] for x in o2] == ["[REDACTED]"] * 2 and o2[0]["name"] == "John Doe", o2[0])
    r3 = s.api("redact", {"id": people, "keys": "name", "custom": "Springfield"})
    o3 = json.loads(text(r3["info"]["id"]))
    check("it combines with your own words", o3[0]["name"] == "[REDACTED]" and o3[0]["address"]["city"] == "[REDACTED]", o3[0])
    # the schema error
    st2, j2 = s.api("json/validate", {"id": lst, "schema": "[1, 2]"}, ok=False)
    check("a list given as the schema is explained, with an example", st2 == 400 and "not a schema" in j2["error"] and "a list" in j2["error"] and "required" in j2["error"], j2)
    j3 = s.api("json/validate", {"id": lst, "schema": '{"type": "array", "items": {"type": "object", "required": ["a"]}}'})
    check("a real schema still works", j3["valid"] is True, j3)
finally:
    s.stop()
print(f"\n{st['p']} passed, {st['f']} failed"); sys.exit(1 if st["f"] else 0)
