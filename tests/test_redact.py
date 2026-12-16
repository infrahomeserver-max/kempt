"""Redaction: masked copies of a document (API level)."""
import os, sys, tempfile, time
sys.path.insert(0, os.path.dirname(__file__))
from apitools import *
check, st = make_checker()
d = tempfile.mkdtemp(); P = lambda n: os.path.join(d, n)
src = P("app.log")
rows = ["[2025-06-07 14:57:44.000] INFO user bob@example.com logged in from 10.1.2.3",
        "[2025-06-07 14:57:45.000] WARN password=hunter2 for 192.168.0.9",
        "Authorization: Bearer abcdefghijklmnop12345",
        "paid with 4111 1111 1111 1111 order 1234567890123",
        "token eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0In0.sigpart_1 end",
        "plain line with time 10:24:31 and version 1.2.3.4.5",
        "project falcon is secret-ish", "last line without newline bob@example.com"]
open(src, "w").write("\n".join(rows))
s = Server([src])
try:
    doc = s.api("startup")["tabs"][0]["info"]["id"]
    r = s.api("redact", {"id": doc})
    got = lines_of(s, r["info"]["id"])
    check("opens a new document", r["info"] and r["info"]["name"] == "app.redacted.log", r["info"])
    check("same number of lines", r["lines"] == len(rows) and len(got) == len(rows), (r["lines"], len(got)))
    check("email masked", "bob@example.com" not in "".join(got) and "[EMAIL]" in got[0])
    check("addresses masked", "[IP]" in got[0] and "[IP]" in got[1] and "10.1.2.3" not in "".join(got))
    check("password masked, name kept", "password=[SECRET]" in got[1])
    check("bearer masked", got[2] == "Authorization: Bearer [TOKEN]", got[2])
    check("valid card masked, order number kept", "[CARD]" in got[3] and "1234567890123" in got[3], got[3])
    check("jwt masked", "[JWT]" in got[4] and "eyJ" not in got[4], got[4])
    check("times and versions untouched", got[5] == rows[5], got[5])
    check("last line without newline stays that way", got[7] == "last line without newline [EMAIL]", got[7])
    check("report lists what was masked", r["total"] >= 8 and any(b["rule"] == "email addresses" and b["count"] == 2 for b in r["by"]), r["by"])
    check("the original is untouched", open(src).read() == "\n".join(rows))
    # switches and custom words
    r2 = s.api("redact", {"id": doc, "rules": {"email": False, "ipv4": False}, "custom": "project falcon\n/secret-\\w+/"})
    g2 = lines_of(s, r2["info"]["id"])
    check("switched-off rules are left", "bob@example.com" in g2[0] and "10.1.2.3" in g2[0], g2[0])
    check("custom words are masked", g2[6] == "[REDACTED] is [REDACTED]", g2[6])
    # errors
    st1, j1 = s.api("redact", {"id": doc, "custom": "/(/"}, ok=False)
    check("bad pattern is explained", st1 == 400 and "Cannot use" in j1["error"], j1)
    st2, j2 = s.api("redact", {"id": doc, "rules": {k: False for k in ("urlcreds", "jwt", "bearer", "secrets", "keys", "email", "card", "ipv4", "ipv6")}}, ok=False)
    check("nothing switched on is an error", st2 == 400, j2)
    st3, j3 = s.api("redact", {"id": 99999}, ok=False)
    check("unknown document is an error", st3 in (400, 404), j3)
    # save to a file
    out = P("out.log")
    r3 = s.api("redact", {"id": doc, "out": out})
    check("save to file: file written, no tab", r3["info"] is None and r3["saved"] == out and os.path.exists(out))
    check("file content is masked", "bob@example.com" not in open(out).read() and "[EMAIL]" in open(out).read())
    st4, j4 = s.api("redact", {"id": doc, "out": out}, ok=False)
    check("existing file is not overwritten", st4 == 400 and "already exists" in j4["error"], j4)
    r5 = s.api("redact", {"id": doc, "out": out, "overwrite": True})
    check("overwrite when asked", r5["saved"] == out)
    st6, j6 = s.api("redact", {"id": doc, "out": src, "overwrite": True}, ok=False)
    check("never overwrites the source", st6 == 400 and open(src).read() == "\n".join(rows), j6)
    st7, j7 = s.api("redact", {"id": doc, "out": "/nonexistent-dir/x.log"}, ok=False)
    check("unwritable path is an error, server alive", st7 == 400 and s.api("startup") is not None, j7)
    # nothing to mask: no copy, no file, an existing file is left alone
    clean = P("clean.log"); open(clean, "w").write("hello\nworld\n")
    cd = s.api("open", {"path": clean})["info"]["id"]
    nd = len(s.api("startup")["tabs"])
    rc = s.api("redact", {"id": cd})
    check("nothing found: no copy is made", rc["info"] is None and rc["total"] == 0 and len(s.api("startup")["tabs"]) == nd, rc)
    outc = P("clean.redacted.log"); rc2 = s.api("redact", {"id": cd, "out": outc})
    check("nothing found: no file is written", rc2["saved"] is None and rc2["total"] == 0 and not os.path.exists(outc) and not any(".kempt-part" in x for x in os.listdir(d)), (rc2, os.listdir(d)))
    keep = P("keep.log"); open(keep, "w").write("keep me\n")
    rc3 = s.api("redact", {"id": cd, "out": keep, "overwrite": True})
    check("nothing found: a file that was there stays as it was", rc3["saved"] is None and open(keep).read() == "keep me\n", rc3)
    # big file: parallel, in order, memory stays small
    big = P("big.log")
    with open(big, "w") as f:
        for i in range(1_500_000):
            f.write(f"2025-06-07 14:57:44.{i%1000:03d} INFO user{i}@example.com from 10.0.{i%250}.{i%200} ok\n")
    bd = s.api("open", {"path": big})["info"]["id"]
    rss0 = s.rss_mb(); t0 = time.time()
    out2 = P("big.redacted.log")
    r6 = s.api("redact", {"id": bd, "out": out2})
    dt = time.time() - t0
    check("1.5 million lines masked (%.1fs)" % dt, r6["lines"] == 1_500_000 and r6["total"] == 3_000_000, (r6["lines"], r6["total"]))
    with open(out2) as f:
        first = f.readline(); n = 1
        for last in f: n += 1
    check("big output in order, same line count", first.startswith("2025-06-07 14:57:44.000 INFO [EMAIL] from [IP]") and last.startswith("2025-06-07 14:57:44.") and "[EMAIL]" in last and n == 1_500_000, (first, last, n))
    check("memory stayed small (%d -> %d MB)" % (rss0, s.rss_mb()), s.rss_mb() - rss0 < 400, (rss0, s.rss_mb()))
    r7 = s.api("redact", {"id": bd})
    check("big redacted copy opens as a tab too", r7["info"]["lines"] == 1_500_000 if "lines" in r7["info"] else True, r7["info"])
    # Quit Kempt in the tray: refused while a tab has unsaved changes, and the server keeps running
    qd = s.api("open", {"path": keep})["info"]["id"]
    s.api("doc/replace", {"id": qd, "spec": {"q": "keep"}, "replacement": "KEEP"})
    rq = s.api("service/quit", {"check": True})
    check("tray quit is refused while a tab has unsaved changes", rq["ok"] is False and s.api("startup") is not None, rq)
finally:
    s.stop()
print(f"\n{st['p']} passed, {st['f']} failed"); sys.exit(1 if st["f"] else 0)
