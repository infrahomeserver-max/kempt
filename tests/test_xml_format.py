"""XML folds like JSON, Format repairs broken files and lists its guesses, the query works on XML, and spell check leaves code alone."""
import json, os, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ["UI_EDITABLE"] = "1"
from ui_common import *
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:400]}")
d = tempfile.mkdtemp()
def W(n, s):
    p = os.path.join(d, n); open(p, "w", encoding="utf-8").write(s); return p
def worker(i): return f"""      <wd:Worker>
        <wd:Worker_Reference>
          <wd:ID wd:type="WID">{i:03d}</wd:ID>
          <wd:ID wd:type="Employee_ID">EMP-{i}</wd:ID>
        </wd:Worker_Reference>
        <wd:Pay>{i}00.50</wd:Pay>
      </wd:Worker>
"""
XML = '<?xml version="1.0" encoding="UTF-8"?>\n<env:Envelope xmlns:env="http://schemas.xmlsoap.org/soap/envelope/">\n  <env:Body>\n    <wd:Response_Data xmlns:wd="urn:x">\n' + worker(1) + worker(2) + worker(3) + "    </wd:Response_Data>\n  </env:Body>\n</env:Envelope>\n"
good = json.dumps({"page": 1, "rows": [{"id": 1}, {"id": 2}]}, indent=2) + "\n"
x = W("a.xml", XML); xt = W("soap.txt", XML); jt = W("data.txt", good); noext = W("data", good); html = W("p.html", "<html>\n  <body>\n    <div>\n      hi\n    </div>\n  </body>\n</html>\n")
one = W("one.json", '{"a":{"b":1}}'); xb = W("broken.xml", XML.replace("        </wd:Worker_Reference>\n", "", 1)); txt = W("letter.txt", "Ths is a lettr.\nbye\n"); log = W("x.log.txt", "[2026-01-01 10:00:00] started\n[2026-01-01 10:00:01] {\n")
jb = W("broken.json", '{\n  "user": {\n    "id": 1,\n    "name": "Ana"\n  ,\n  "ids": [1, 2,\n  "page": 1,\n}\n'); many = W("many.json", '{\n' + "".join(f'  "k{i}": {{\n    "v": {i}\n  ,\n' for i in range(20)) + '  "end": 1\n}\n')
unp = W("log.json", '{"body":"{\\"k\\": 1}"}')
T = "Tabs.active"; SH = os.environ.get("SHOTS")
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); errs = []
    pg = br.new_page(viewport={"width": 1000, "height": 700}, color_scheme="dark"); pg.set_default_timeout(10000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(900); pg.keyboard.press("Escape")
    def shot(n):
        if SH: pg.screenshot(path=f"{SH}/{n}.png")
    def opn(p):
        pg.evaluate("p => { actions.openPath(p) }", p)
        for _ in range(60):
            if pg.evaluate("p => !!Tabs.active && !!Tabs.active.info && Tabs.active.info.path === p", p): break
            pg.wait_for_timeout(100)
        pg.wait_for_timeout(900)
    val = lambda: pg.evaluate(T + ".ce.value"); mode = lambda: pg.evaluate(T + ".mode")
    arrow = lambda l: pg.locator(f".panel.show .ce:not(.ghost) .gr[data-l='{l}'] .fo")
    n_arrows = lambda: pg.locator(".panel.show .ce:not(.ghost) .gr .fo").count()
    seen = lambda: pg.evaluate("[...document.querySelectorAll('.panel.show .vsroot .vs-row')].filter(r => r.offsetHeight && r.querySelector('.tx')).map(r => r.querySelector('.tx').textContent)")
    hidden = lambda: pg.evaluate("Tabs.active.coll.size")
    # ---- folding
    opn(x)
    check("XML: an arrow on every element that spans lines, none on one-line elements", arrow(1).count() == 1 and arrow(3).count() == 1 and arrow(4).count() == 1 and arrow(5).count() == 1 and arrow(6).count() == 0 and arrow(0).count() == 0)
    shot("xml_arrows")
    arrow(4).click(); pg.wait_for_timeout(600)
    check("a click on the arrow folds the element", hidden() == 1 and not any("EMP-1" in t for t in seen()) and any("EMP-2" in t for t in seen()), seen()[:8])
    check("... and shows what closes it", "</wd:Worker>" in pg.evaluate("document.querySelector('.panel.show .vsroot').textContent"))
    shot("xml_folded")
    def menu(a): pg.click(".panel.show .b-fold"); pg.wait_for_timeout(200); pg.click(f"[data-a='{a}']"); pg.wait_for_timeout(600)
    menu("none"); check("Unfold all opens it again", hidden() == 0 and mode() == "edit")
    menu("all"); check("Fold all", hidden() >= 9, hidden()); menu("none")
    menu("l3"); check("Fold level 3 folds the third level only", hidden() == 1, hidden()); menu("none")
    check("the text is untouched", val() == XML)
    opn(html); check("HTML folds by its tags", arrow(0).count() == 1 and arrow(2).count() == 1)
    for p, n in ((xt, "XML in a .txt file"), (jt, "JSON in a .txt file"), (noext, "JSON in a file without an ending")):
        opn(p); check(f"{n}: arrows and Format", n_arrows() >= 3 and not pg.locator(".panel.show .b-fmt").is_disabled(), n_arrows())
    opn(log); check("a log that starts with [ is not taken for JSON", pg.locator(".panel.show .b-fmt").is_disabled() and n_arrows() == 0)
    opn(one); pg.click(".panel.show .b-fold"); pg.click("[data-a='all']"); pg.wait_for_timeout(300)
    check("one line: says to press Format first", "Press Format first" in pg.inner_text("#toasts"), pg.inner_text("#toasts"))
    pg.click(".panel.show .b-fmt"); pg.wait_for_timeout(900); check("... and then there are arrows", n_arrows() == 2)
    # ---- one button
    check("there is no Fix button any more", pg.locator(".b-fix").count() == 0)
    opn(jb); pg.evaluate("document.querySelectorAll('#toasts > *').forEach(t => t.remove())"); pg.click(".panel.show .b-fmt"); pg.wait_for_selector(".toast.mend"); pg.wait_for_timeout(500); shot("json_guesses")
    check("Format repairs broken JSON", json.loads(val()) == {"user": {"id": 1, "name": "Ana"}, "ids": [1, 2], "page": 1}, val())
    card = pg.inner_text(".toast.mend"); check("the card lists both guesses with their lines", "Added }" in card and "line 5" in card and "Added ]" in card and "line 9" in card, card)
    check("... and the other repair", "trailing commas removed" in card, card)
    pg.click(".toast.mend [data-l='9']"); pg.wait_for_timeout(300); check("a click on a guess goes to its line", pg.evaluate(T + ".ce.ln") == 8 and pg.locator(".toast.mend").count() == 1)
    pg.locator(".panel.show .ce-ta").focus(); pg.keyboard.press("Control+z"); pg.wait_for_timeout(900)
    check("Ctrl+Z brings the broken text back and closes the card", val() == open(jb).read() and pg.locator(".toast.mend").count() == 0, val())
    pg.keyboard.press("Control+Shift+f"); pg.wait_for_selector(".toast.mend"); pg.click(".toast.mend .mx"); check("Ctrl+Shift+F repairs too; × closes the card", pg.locator(".toast.mend").count() == 0)
    opn(many); pg.click(".panel.show .b-fmt"); pg.wait_for_selector(".toast.mend"); pg.wait_for_timeout(400); shot("many")
    b = pg.locator(".toast.mend").bounding_box(); check("20 guesses: the card stays small and scrolls", b["height"] < 340 and pg.locator(".toast.mend [data-l]").count() == 20, b)
    opn(x); check("another tab: the card is gone", pg.locator(".toast.mend").count() == 0)
    pg.click(".panel.show .b-fmt"); pg.wait_for_timeout(700); check("a good file: Format lists nothing", pg.locator(".toast.mend").count() == 0 and val() == XML)
    opn(xb); pg.click(".panel.show .b-fmt"); pg.wait_for_selector(".toast.mend"); pg.wait_for_timeout(400); shot("xml_guess")
    check("XML: the missing tag goes where it belongs", val() == XML and "</wd:Worker_Reference>" in pg.inner_text(".toast.mend"), val()[:600])
    # ---- the { } menu
    def dm(): pg.click(".panel.show .b-data"); pg.wait_for_selector(".dmenu"); return pg.locator(".dmenu button").evaluate_all("b => b.map(x => x.id)")
    opn(x); ids = dm(); check("the menu of an XML file: query and redact, nothing that is only for JSON", ids == ["dm-query", "dm-redact"], ids)
    pg.click("#dm-query"); pg.wait_for_selector("#jq-q"); pg.wait_for_timeout(200); shot("xml_query")
    chips = pg.locator("#jq-ex button").evaluate_all("b => b.map(x => x.textContent)"); check("the examples use the names in this file", any("Worker" in c for c in chips), chips)
    for c in chips:
        pg.click(f"#jq-ex button[data-x='{c}']"); pg.wait_for_timeout(250); r = pg.inner_text("#jq-out"); check(f"example {c} finds something", "result" in r and "No matches" not in r, r)
    def q(s): pg.fill("#jq-q", s); pg.press("#jq-q", "Enter"); pg.wait_for_timeout(300); return pg.inner_text("#jq-out")
    check("..Worker_Reference: 3 results", "3 results" in q("..Worker_Reference"))
    r = q('..Worker[?(@.Pay > 150)].Worker_Reference.ID[1].#text'); check("a filter with a number, then the text of an element", "2 results" in r and "EMP-2" in r and "EMP-3" in r, r); shot("xml_result")
    check("a wrong query is explained", "Query error" in q("..Worker[")); pg.keyboard.press("Escape"); pg.wait_for_timeout(200)
    opn(unp); ids = dm(); check("the menu of a JSON file has everything", ids == ["dm-query", "dm-schema", "dm-convert", "dm-unpack", "dm-redact"], ids); shot("json_menu"); pg.keyboard.press("Escape")
    pg.click(".panel.show .b-fmt"); pg.wait_for_timeout(700); check("Format leaves JSON inside text alone", json.loads(val()) == {"body": '{"k": 1}'}, val())
    dm(); pg.click("#dm-unpack"); pg.wait_for_timeout(800); check("Unpack turns it into real JSON", json.loads(val()) == {"body": {"k": 1}}, val())
    # ---- spell check
    rc = lambda: (pg.evaluate(T + ".ce.ta.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 300, clientY: 200 }))"), pg.wait_for_selector(".tmenu.fmenu"), pg.inner_text(".tmenu.fmenu"))[2]
    opn(x); check("the right-click menu of an XML file has no spell check", "spell check" not in rc().lower()); pg.keyboard.press("Escape")
    opn(txt); check("... that of a text file has", "spell check" in rc().lower()); pg.click(".tmenu.fmenu button:has-text('Spell check')"); pg.wait_for_timeout(200)
    sp = lambda: pg.evaluate(T + ".ce.ta.spellcheck")
    opn(txt); check("spell check on: a letter is checked", sp() is True)
    opn(x); check("... an XML file is not", sp() is False); opn(xt); check("... nor XML in a .txt file", sp() is False); opn(unp); check("... nor JSON", sp() is False)
    check("no errors on the page", not errs, errs); br.close(); g.stop()
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
