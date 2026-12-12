"""Find bar: several words (any / all), phrases, exclusions, case, whole word, regex, hints, chips, keys."""
import os, re, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
ok = True
def chk(n, c, d=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + ("" if c else "   -> " + str(d)[:240])); ok &= bool(c)
d = tempfile.mkdtemp(); path = os.path.join(d, "app.log")
LINES = ["INFO Payload 8837 bytes received", "INFO Payload    8837 bytes sent", "ERROR Payload 12 bytes timeout",
         "WARN connection reset by peer", "DEBUG connection reset by peer", "Connection Reset", "INFO other", "INFO Payload\t8837\tbytes tab"]
open(path, "w").write("\n".join(LINES) + "\n")
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([path]); errs = []
    pg = br.new_page(viewport={"width": 1400, "height": 800}); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url)
    for _ in range(60):
        try:
            if pg.evaluate("() => Tabs.list.length") >= 1: break
        except Exception: pass
        pg.wait_for_timeout(250)
    pg.wait_for_timeout(700); pg.evaluate("() => Tabs.active.openFind(false)"); pg.wait_for_timeout(300)
    F = ".panel.show .find"; Q = F + " .q"
    def setq(v):
        pg.fill(Q, v); pg.wait_for_timeout(700)
    def cnt():
        for _ in range(40):
            t = pg.inner_text(F + " .cnt")
            if re.search(r"lines|of|No results|\d", t): return t
            pg.wait_for_timeout(100)
        return pg.inner_text(F + " .cnt")
    def total():
        t = cnt()
        if "No results" in t: return 0
        m = re.search(r"of ([\d,]+)", t) or re.search(r"([\d,]+) lines?", t) or re.search(r"([\d,]+)", t)
        return int(m.group(1).replace(",", "")) if m else None
    def tog(k, on=None):
        b = pg.locator(F + " ." + k); cur = "on" in (b.get_attribute("class") or "")
        if on is None or on != cur: b.click(); pg.wait_for_timeout(500)
    def reset():
        for k in ("case", "word", "re", "ph"): tog(k, False)
        pg.evaluate("() => { document.querySelector('.panel.show .find .mode').value = 'or'; }"); setq("")
    # --- plain words
    reset(); setq("8837 timeout"); chk("two words, Any: 4 lines (3 with 8837 + 1 timeout)", total() == 4, cnt())
    chk("Any/All box is shown for two words", pg.locator(F + " .mode").is_visible())
    chk("chips: two words + label", pg.locator(F + " .chips .chip").count() == 2 and "any" in pg.inner_text(F + " .chips .lab"))
    reset(); setq("8837"); chk("one word: Any/All box hidden", not pg.locator(F + " .mode").is_visible())
    chk("one word: 3 lines", total() == 3, cnt())
    setq("8837 sent"); pg.eval_on_selector(F + " .mode", "(e, v) => { if (e.value !== v) e.click(); }", "and"); pg.wait_for_timeout(600); chk("All words: 1 line", total() == 1, cnt())
    chk("chips label says all", "all" in pg.inner_text(F + " .chips .lab"))
    setq("8837 timeout"); pg.wait_for_timeout(500); chk("All words, no line has both: No results", total() == 0, cnt())
    chk("hint offers 'Match any word'", pg.locator(F + " .hint .hb", has_text="Match any word").count() == 1, pg.inner_text(F + " .hint") if pg.locator(F + " .hint").count() else "")
    pg.click(F + " .hint .hb"); pg.wait_for_timeout(700); chk("clicking it switches to Any: 4 lines", total() == 4 and pg.eval_on_selector(F + " .mode", "e => e.value") == "or", cnt())
    # Alt+A
    pg.focus(Q); pg.keyboard.press("Alt+a"); pg.wait_for_timeout(600); chk("Alt+A switches to All", pg.eval_on_selector(F + " .mode", "e => e.value") == "and")
    pg.keyboard.press("Alt+a"); pg.wait_for_timeout(300); chk("Alt+A switches back to Any", pg.eval_on_selector(F + " .mode", "e => e.value") == "or")
    # exclusions, quotes
    reset(); setq("connection -debug"); chk("exclusion: 2 lines (WARN + Connection Reset)", total() == 2, cnt())
    chk("chips show the excluded word struck through", pg.locator(F + " .chips .chip.neg").count() == 1)
    setq('"connection reset" -debug'); chk("quoted phrase + exclusion: 2 lines", total() == 2, cnt())
    # chip click removes a word
    setq("8837 timeout sent"); pg.locator(F + " .chips .chip").nth(1).click(); pg.wait_for_timeout(500)
    chk("clicking a chip removes that word", pg.input_value(Q) == "8837 sent", pg.input_value(Q))
    # --- phrase with odd spacing
    reset(); setq('"Payload 8837 bytes"'); chk('quoted phrase finds single, multiple and tab spaces: 3 lines', total() == 3, cnt())
    reset(); setq("Payload    8837 bytes"); tog("ph", True); chk("phrase button, typed with 4 spaces: 3 lines", total() == 3, cnt())
    chk("phrase mode: no chips, Any/All hidden", pg.locator(F + " .chips .chip").count() == 0 and not pg.locator(F + " .mode").is_visible())
    # paste turns on phrase
    reset(); pg.focus(Q)
    pg.evaluate("""() => { const q = document.querySelector('.panel.show .find .q'); const dt = new DataTransfer(); dt.setData('text', 'Payload   8837 bytes');
      q.dispatchEvent(new ClipboardEvent('paste', { clipboardData: dt, bubbles: true, cancelable: true })); }""")
    pg.wait_for_timeout(700); chk("pasting a phrase searches it as one phrase (3 lines)", total() == 3 and "on" in pg.get_attribute(F + " .ph", "class"), cnt())
    # --- case / word
    reset(); setq("Connection"); chk("case-insensitive by default: 3 lines", total() == 3, cnt())
    tog("case", True); chk("Match case: 1 line", total() == 1, cnt())
    setq("connectionX"); chk("no results with Match case on: hint offers to turn it off", pg.locator(F + " .hint .hb", has_text="Turn it off").count() == 1)
    reset(); setq("Pay"); tog("word", True); chk("Whole word 'Pay': none", total() == 0, cnt())
    chk("hint: Whole word is on", "Whole word" in pg.inner_text(F + " .hint"))
    pg.click(F + " .hint .hb"); pg.wait_for_timeout(600); chk("turning it off finds 4 lines", total() == 4, cnt())
    reset(); setq("Payload"); tog("word", True); chk("Whole word 'Payload': 4 lines", total() == 4, cnt())
    # --- regex (the screenshot case)
    reset(); tog("re", True); setq(r"Payload\s+8837"); chk("regex Payload\\s+8837: 3 lines", total() == 3, cnt())
    chk("no plain-words hint for a real regex", not pg.locator(F + " .hint").is_visible())
    setq("Payload 8837 bytes"); chk("regex with plain words, single space: 1 line", total() == 1, cnt())
    chk("hint explains regex is on", pg.locator(F + " .hint").is_visible() and "Regex is on" in pg.inner_text(F + " .hint"), pg.inner_text(F + " .hint"))
    setq("Payload     8837 bytes"); pg.wait_for_timeout(300); chk("regex with 5 spaces: none, hint still there", total() == 0 and "Regex is on" in pg.inner_text(F + " .hint"), cnt())
    pg.click(F + " .hint .hb"); pg.wait_for_timeout(800); chk("'Turn off regex' works: the 3 words are now searched separately (Any: 4 lines)", total() == 4 and "on" not in (pg.get_attribute(F + " .re", "class") or "").split(), cnt())
    reset(); tog("re", True); setq("(unclosed"); pg.wait_for_timeout(500); chk("bad regex shows an error, no crash", pg.locator(F + " .q.bad").count() == 1, cnt())
    # --- navigation and keys
    reset(); setq("connection"); pg.press(Q, "Enter"); pg.wait_for_timeout(400); a = cnt(); pg.press(Q, "Enter"); pg.wait_for_timeout(400); b = cnt()
    chk("Enter steps to the next match", a != b or total() == 1, (a, b))
    pg.press(Q, "Shift+Enter"); pg.wait_for_timeout(300)
    setq(""); chk("clearing the box clears the count and chips", cnt().strip() == "" and pg.locator(F + " .chips .chip").count() == 0, cnt())
    setq("8837 sent"); pg.screenshot(path="/tmp/ui_find_multi.png", clip={"x": 300, "y": 0, "width": 1100, "height": 200})
    pg.keyboard.press("Escape"); pg.wait_for_timeout(300); chk("Esc closes the bar", not pg.locator(F).is_visible())
    chk("no page errors", not errs, errs)
    br.close(); g.stop()
sys.exit(0 if ok else 1)
