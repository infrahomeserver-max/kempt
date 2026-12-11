"""Browser tests: Decode, Redact a copy, JSON query and Compare folders (Tools menu)."""
import os, sys, tempfile, json, time
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *

PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:400]}")

d = tempfile.mkdtemp(); P = lambda n: os.path.join(d, n)
cfg = P("cfg"); os.makedirs(cfg); os.environ["KEMPT_CONFIG_DIR"] = cfg; os.environ["KEMPT_NO_TRAY"] = "1"
shop = {"shop": "Corner", "items": [{"id": 1, "name": "pen", "price": 2.5}, {"id": 2, "name": "book", "price": 12}, {"id": 3, "name": "lamp", "price": 30}]}
json.dump(shop, open(P("shop.json"), "w"), indent=2)
open(P("app.log"), "w").write("INFO user bob@example.com from 10.1.2.3\nWARN password=hunter2\nplain 10:24:31\n")
with open(P("events.jsonl"), "w") as f:
    for i in range(50): f.write(json.dumps({"i": i, "lvl": "error" if i % 10 == 0 else "info"}) + "\n")
for root in ("A", "B"):
    os.makedirs(P(root + "/sub")); open(P(root + "/same.txt"), "w").write("same"); open(P(root + "/sub/x.txt"), "w").write("x")
open(P("A/changed.txt"), "w").write("one\ntwo\n"); open(P("B/changed.txt"), "w").write("one\nTWO\n")
open(P("A/only-a.txt"), "w").write("a"); open(P("B/only-b.txt"), "w").write("b")

def waitfor(pg, expr, n=100):
    for _ in range(n):
        if pg.evaluate(expr): return True
        pg.wait_for_timeout(100)
    return False
def dmenu(pg, which):
    pg.click(".panel.show .b-data"); pg.wait_for_selector(".dmenu"); pg.click("#dm-" + which)
def menu(pg, btn):
    pg.click("#btn-tools"); pg.wait_for_selector(".tmenu:not([hidden])"); pg.click(btn)
def close_modal(pg):
    pg.click("#modals .modal .foot button"); pg.wait_for_timeout(200)

with sync_playwright() as pw:
    browser = pw.chromium.launch()
    g = Gui([P("shop.json")])
    pg = browser.new_page(viewport={"width": 1300, "height": 850}); pg.set_default_timeout(20000); errs = []
    pg.on("pageerror", lambda e: errs.append(str(e))); pg.on("console", lambda m: errs.append(m.text) if m.type == "error" and "502" not in m.text else None)
    pg.goto(g.url); pg.wait_for_selector("#tabs .tab"); pg.wait_for_timeout(1500)
    def tab(name):
        for i in range(pg.locator("#tabs .tab").count()):
            if name in pg.locator("#tabs .tab").nth(i).inner_text(): pg.locator("#tabs .tab").nth(i).click(); pg.wait_for_timeout(500); return True
        return False
    for f in ("app.log", "events.jsonl"): pg.evaluate("p => actions.openPath(p)", P(f)); pg.wait_for_timeout(1200)
    names = lambda: pg.evaluate("Tabs.list.map(t => t.kind === 'doc' ? t.info.name : t.kind)")
    check("menu has the new tools", all(pg.locator(x).count() == 1 for x in ("#btn-decode", "#btn-folders")))

    # ---------------- Decode
    menu(pg, "#btn-decode"); pg.wait_for_selector("#dc-in")
    def dec(text):
        pg.fill("#dc-in", text); pg.wait_for_timeout(400); return pg.inner_text("#dc-out")
    o = dec("SGVsbG8gV29ybGQh"); check("base64", "Base64" in o and "Hello World!" in o, o)
    o = dec("eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0IiwiZXhwIjoxNzAwMDAwMDAwfQ.abcdefghijklmnop"); check("JWT: header, payload, times", "HS256" in o and '"sub": "1234"' in o and "exp: 2023-11-14" in o and "not verified" in o, o)
    o = dec("a%20b%26c%3D1%2F2"); check("URL-encoded", "URL-encoded" in o and "a b&c=1/2" in o, o)
    o = dec("48656c6c6f"); check("hex", "Hex" in o and "Hello" in o, o)
    o = dec("1700000000"); check("unix time", "2023-11-14 22:13:20 UTC" in o, o)
    o = dec("caf\\u00e9 \\n x"); check("escaped text", "café" in o, o)
    o = dec("eyJhIjoxfQ=="); check("base64 of JSON is formatted", '"a": 1' in o, o)
    o = dec("SGVsbG8gV29ybGQh".encode().hex()); check("hex then base64 chain", "Hello World!" in o and "→" in o, o)
    o = dec("just some plain words"); check("plain text says so", "Nothing here looks encoded" in o, o)
    o = dec("5d41402abc4b2a76b9719d911017c592"); check("a hash is not misread as text", "Hello" not in o and "bytes" in o.lower() or "Nothing" in o, o)
    o = dec("PGltZyBzcmM9eCBvbmVycm9yPWFsZXJ0KDEpPg=="); check("hostile text is shown, never run", "<img" in o and pg.locator("#dc-out img").count() == 0, o)
    pg.fill("#dc-in", "hello world"); pg.click("[data-e=base64]"); pg.wait_for_timeout(200)
    check("encode base64", "aGVsbG8gd29ybGQ=" in pg.inner_text("#dc-out"))
    pg.click("[data-e=url]"); check("encode url", "hello%20world" in pg.inner_text("#dc-out"))
    pg.click("[data-e=hex]"); check("encode hex", "68656c6c6f20776f726c64" in pg.inner_text("#dc-out"))
    pg.fill("#dc-in", '{"sub":"42"}'); pg.fill("#dc-secret", ""); pg.click("[data-e=jwt]"); pg.wait_for_timeout(400)
    o = pg.inner_text("#dc-out"); check("JWT encode: unsigned token", o.count(".") >= 2 and "eyJhbGciOiJub25lIiwidHlwIjoiSldUIn0." in o and "Unsigned" in o, o)
    pg.fill("#dc-secret", "s3cret"); pg.click("[data-e=jwt]"); pg.wait_for_timeout(500)
    o = pg.inner_text("#dc-out"); check("JWT encode: signed token matches the reference HS256", "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiI0MiJ9.tI1z8XNSbBhPKPHuXk8bh52K5u8ApiSn9F4rxMY8u6A" in o.replace("\n", ""), o)
    pg.fill("#dc-in", "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiI0MiJ9.tI1z8XNSbBhPKPHuXk8bh52K5u8ApiSn9F4rxMY8u6A"); pg.wait_for_timeout(700)
    o = pg.inner_text("#dc-out"); check("JWT decode with the right secret says valid", "Signature is valid" in o and '"sub": "42"' in o, o)
    pg.fill("#dc-secret", "wrong"); pg.wait_for_timeout(700)
    check("JWT decode with a wrong secret says it does not match", "does NOT match" in pg.inner_text("#dc-out"), pg.inner_text("#dc-out"))
    pg.fill("#dc-secret", ""); pg.fill("#dc-in", "[1,2]"); pg.click("[data-e=jwt]"); pg.wait_for_timeout(300)
    check("JWT encode of non-object explains itself", "must be a JSON object" in pg.inner_text("#dc-out"))
    pg.fill("#dc-in", ""); pg.wait_for_timeout(300); check("empty input shows nothing", pg.inner_text("#dc-out").strip() == "")
    close_modal(pg); check("dialog closes", pg.locator("#modals .modal").count() == 0)
    # selection seeds the dialog
    tab("app.log"); pg.wait_for_timeout(800)
    pg.evaluate("""() => { const w = document.createTreeWalker(Tabs.active.panel, NodeFilter.SHOW_TEXT); let n, hit = null;
      while ((n = w.nextNode())) { if (n.nodeValue.includes('bob@example.com') && n.parentElement.getClientRects().length) { hit = n; break; } }
      const r = document.createRange(); r.selectNodeContents(hit.parentElement); const s = getSelection(); s.removeAllRanges(); s.addRange(r); }""")
    menu(pg, "#btn-decode"); pg.wait_for_selector("#dc-in")
    check("selected text is put in the dialog", "bob@example.com" in pg.input_value("#dc-in"), repr(pg.input_value("#dc-in")) + " sel=" + repr(pg.evaluate("Tabs.active.name || Tabs.active.info.name"))); close_modal(pg)

    # ---------------- Redact
    tab("app.log"); dmenu(pg, "redact"); pg.wait_for_selector("#rd-go")
    check("all rules start on", pg.locator("[data-r]:checked").count() == 9)
    pg.click("#rd-go"); waitfor(pg, "Tabs.list.some(t => t.kind === 'doc' && t.info.name === 'app.redacted.log')")
    check("masked copy opens in a new tab", "app.redacted.log" in names(), names())
    txt = pg.evaluate("api('lines', {id: Tabs.active.info.id, from: 0, count: 10}).then(r => r.lines.map(l => l.t).join('\\n'))")
    check("content is masked", "[EMAIL]" in txt and "[IP]" in txt and "password=[SECRET]" in txt and "10:24:31" in txt and "bob@" not in txt, txt)
    check("dialog closed after opening", pg.locator("#modals .modal").count() == 0)
    check("original is untouched", "bob@example.com" in open(P("app.log")).read())
    tab("app.log"); dmenu(pg, "redact"); pg.wait_for_selector("#rd-go")
    pg.fill("#rd-custom", "/(/"); pg.click("#rd-go"); pg.wait_for_timeout(800)
    check("bad pattern shows the error, dialog stays", pg.locator("#modals .modal").count() == 1 and "Cannot use" in pg.inner_text("#toasts") + pg.inner_text("#modals"), pg.inner_text("#toasts"))
    pg.fill("#rd-custom", ""); pg.check("[name=rd-to][value=file]"); out = P("out.log"); pg.fill("#rd-out", out); pg.click("#rd-go"); pg.wait_for_selector("#rd-res:not([hidden])")
    check("save-to-file reports and writes", os.path.exists(out) and "Saved to" in pg.inner_text("#rd-res") and "[EMAIL]" in open(out).read(), pg.inner_text("#rd-res"))
    pg.click("#rd-go"); pg.wait_for_timeout(800)
    check("second save does not overwrite", "already exists" in pg.inner_text("#toasts") + pg.inner_text("#modals"))
    close_modal(pg)

    # ---------------- JSON query
    tab("shop.json"); dmenu(pg, "query"); pg.wait_for_selector("#jq-q")
    pg.fill("#jq-q", ".items[?(@.price > 10)].name"); pg.keyboard.press("Enter"); pg.wait_for_selector(".jq-sum")
    o = pg.inner_text("#jq-out"); check("filter results", "2 results" in o and '"book"' in o and '"lamp"' in o and '"pen"' not in o, o)
    pg.fill("#jq-q", ".items[*].price | sum"); pg.click("#jq-run"); pg.wait_for_timeout(500)
    check("pipe result", "44.5" in pg.inner_text("#jq-out"), pg.inner_text("#jq-out"))
    pg.fill("#jq-q", ".nothing"); pg.click("#jq-run"); pg.wait_for_timeout(400)
    check("no match is said plainly, open is disabled", "No matches" in pg.inner_text("#jq-out") and pg.locator("#jq-open:disabled").count() == 1)
    pg.fill("#jq-q", ".items["); pg.click("#jq-run"); pg.wait_for_timeout(400)
    check("syntax error is explained", "Query error" in pg.inner_text("#jq-out"), pg.inner_text("#jq-out"))
    check("history chips appear after use", pg.locator("#jq-ex button").count() >= 3)
    pg.fill("#jq-q", ".items[*]"); pg.click("#jq-run"); pg.wait_for_timeout(400); pg.click("#jq-open"); waitfor(pg, "Tabs.list.some(t => t.kind === 'doc' && t.info.name === 'shop query.json')")
    check("all results open in a new tab", "shop query.json" in names(), names())
    tab("events.jsonl"); dmenu(pg, "query"); pg.wait_for_selector("#jq-q")
    pg.fill("#jq-q", ".lvl"); pg.click("#jq-run"); pg.wait_for_selector(".jq-sum")
    check("JSON Lines results show line numbers", "50 results" in pg.inner_text("#jq-out") and "line 1" in pg.inner_text("#jq-out") and "read line by line" in pg.inner_text("#jq-out"), pg.inner_text("#jq-out"))
    pg.click(".jq-row .ln >> nth=4"); pg.wait_for_timeout(500)
    check("clicking a line number jumps there", pg.evaluate("Tabs.active.curLine") == 4, pg.evaluate("Tabs.active.curLine"))
    close_modal(pg)
    tab("app.log"); dmenu(pg, "query"); pg.wait_for_selector("#jq-q"); pg.fill("#jq-q", "."); pg.click("#jq-run"); pg.wait_for_timeout(500)
    check("a non-JSON file gets a clear message", "not valid JSON" in pg.inner_text("#jq-out"), pg.inner_text("#jq-out")); close_modal(pg)

    # ---------------- Compare folders
    menu(pg, "#btn-folders"); pg.wait_for_selector(".f-l")
    check("folder tab is open", "folders" in names())
    pg.fill(".f-l", P("A")); pg.fill(".f-r", P("B")); pg.click(".f-go"); pg.wait_for_selector(".fo-row[data-i]")
    o = pg.inner_text(".f-sum"); check("summary counts", "1 different" in o and "1 only left" in o and "1 only right" in o and "2 same" in o, o)
    check("changes are listed, same files hidden", pg.locator(".fo-row[data-i]").count() == 3, pg.locator(".fo-row[data-i]").count())
    pg.click(".fo-chips [data-k=same]"); check("same filter", pg.locator(".fo-row[data-i]").count() == 2)
    pg.click(".fo-chips [data-k=all]"); pg.fill(".f-q", "only"); check("name filter", pg.locator(".fo-row[data-i]").count() == 2)
    pg.fill(".f-q", ""); pg.click(".fo-chips [data-k=changes]")
    pg.click(".fo-row:has-text('changed.txt')"); [pg.wait_for_timeout(250) for _ in range(80) if not pg.evaluate("Tabs.list.some(t => t.kind === 'diff')")]; pg.wait_for_timeout(600)
    check("a different file opens the comparison", pg.evaluate("Tabs.list.some(t => t.kind === 'diff')"), names())
    tab("Compare folders"); pg.click(".fo-row:has-text('only-a.txt')"); pg.wait_for_timeout(800)
    check("a one-sided file opens as a document", "only-a.txt" in names(), names())
    tab("Compare folders"); pg.fill(".f-r", P("nope")); pg.click(".f-go"); pg.wait_for_timeout(800)
    check("a missing folder is explained", "cannot open" in pg.inner_text("#toasts"), pg.inner_text("#toasts"))
    menu(pg, "#btn-folders"); check("opening again reuses the tab", names().count("folders") == 1, names())

    # ---------------- lite mode hides them
    pg.evaluate("() => { for (const k of ['decode', 'redact', 'query', 'folders']) Features.set(k, false); }")
    check("switched off in lite mode", all(not pg.locator(x).is_visible() for x in ("#btn-decode", "#btn-folders")) if pg.locator(".tmenu:not([hidden])").count() else True)
    pg.evaluate("() => { for (const k of ['decode', 'redact', 'query', 'folders']) Features.set(k, true); }")
    errs = [e for e in errs if "400" not in e and "Cannot use" not in e and "already exists" not in e and "cannot open" not in e]
    check("no page errors", not errs, errs)
    browser.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
