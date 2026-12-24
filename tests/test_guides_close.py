"""Indent guides: the closing bracket or closing tag highlights the same guide as its opening line."""
import os, sys, tempfile, json
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()
js = json.dumps({"a": {"x": 1, "y": [1, 2, {"z": 3}]}, "b": [{"p": 1}, {"q": 2}], "c": 5}, indent=2).split("\n")
xml = "<root>\n  <item>\n    <id>1</id>\n    <name>n</name>\n  </item>\n  <item>\n    <id>2</id>\n  </item>\n  <ul>\n    <li>\n      <b>x</b>\n    </li>\n  </ul>\n</root>".split("\n")
def pairs(L, opens, closes):
    return list(zip(opens, closes))
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([], ["--tabs"])
    pg = br.new_context().new_page(); pg.goto(g.url); pg.wait_for_timeout(1500)
    act = lambda L, i: pg.evaluate("([L,i]) => IG.active(k => L[k], i, 2, 4)", [L, i])
    for nm, L, prs in (("json", js, [(3, 9), (6, 8), (11, 18), (12, 14), (15, 17), (1, 10)]),
                       ("xml", xml, [(1, 4), (5, 7), (8, 12), (9, 11), (0, 13)])):
        for o, c in prs:
            a, b = act(L, o), act(L, c)
            check(f"{nm}: closing line {c + 1} highlights like opening line {o + 1}", a is not None and a == b, (a, b))
    check("xml: the closing tag lights its own block, not the parent", act(xml, 4)["a"] == 2 and act(xml, 4)["k"] == 1, act(xml, 4))
    br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
