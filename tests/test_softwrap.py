"""Soft wrap in the editor (small files) and the bottom panel (big files); New "+" next to the tabs; Close all tabs; About logo."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
ok = True
def chk(n, c, d=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + ("  " + str(d)[:200] if not c else "")); ok &= bool(c)
d = tempfile.mkdtemp(); cfg = os.path.join(d, "cfg"); os.makedirs(cfg); os.environ["KEMPT_CONFIG_DIR"] = cfg
open(os.path.join(cfg, "state.json"), "w").write('{"readonly": false}')
small = os.path.join(d, "small.txt"); open(small, "w").write("short line\n" + "word " * 120 + "\nthird\n\nfifth " + "x" * 400 + "\n")
big = os.path.join(d, "big.txt"); open(big, "w").write("".join("line %d " % i + "y" * 60 + "\n" for i in range(6000)))
with sync_playwright() as pw:
    g = Gui([small]); br = pw.chromium.launch(); pg = br.new_page(viewport={"width": 1100, "height": 700})
    errs = []; pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_selector(".ce-ta", timeout=15000); pg.wait_for_timeout(800)
    chk("the New button sits right after the last tab", pg.evaluate("(()=>{const t=document.querySelector('#tabs').getBoundingClientRect(), b=document.querySelector('#btn-new').getBoundingClientRect(); return b.left - t.right < 12 && b.left >= t.right - 1 && b.right < 400})()"))
    chk("header icons have no words", pg.evaluate("[...document.querySelectorAll('#topbar .topright button .lbl')].every(e => getComputedStyle(e).display === 'none')"))
    pg.click(".b-wrap"); pg.wait_for_timeout(500)
    chk("Wrap wraps inside the editor", pg.evaluate("document.querySelector('.ce').classList.contains('wrap')") and pg.locator(".wrapp").is_hidden())
    chk("no sideways scrolling", pg.evaluate("(()=>{const s=document.querySelector('.ce-s'); return s.scrollWidth <= s.clientWidth + 1})()"))
    r = pg.evaluate("""(()=>{const ta=document.querySelector('.ce-ta'), hl=document.querySelector('.ce-hl'), H=hl.offsetHeight; const old=ta.style.height; ta.style.height='0px'; const sh=ta.scrollHeight; ta.style.height=old; return [H, sh, document.querySelectorAll('.ce-gi > div').length, hl.children.length]})()""")
    chk("the textarea wraps exactly like the highlighted text (%s)" % r, abs(r[0] - r[1]) <= 1 and r[2] == r[3] == 6, r)
    hs = pg.evaluate("[...document.querySelectorAll('.ce-gi > div')].map(e => e.offsetHeight)")
    chk("long lines have a taller line number row (%s)" % hs, hs[0] == 20 and hs[1] > 20 and hs[2] == 20 and hs[3] == 20 and hs[4] > 20, hs)
    pg.click(".ce-ta"); pg.keyboard.press("Control+End"); pg.keyboard.type(" tail"); pg.wait_for_timeout(400)
    r = pg.evaluate("""(()=>{const ta=document.querySelector('.ce-ta'), hl=document.querySelector('.ce-hl'); const old=ta.style.height; ta.style.height='0px'; const sh=ta.scrollHeight; ta.style.height=old; return [hl.offsetHeight, sh]})()""")
    chk("still aligned after typing (%s)" % r, abs(r[0] - r[1]) <= 1, r)
    pg.set_viewport_size({"width": 700, "height": 700}); pg.wait_for_timeout(600)
    r = pg.evaluate("""(()=>{const ta=document.querySelector('.ce-ta'), hl=document.querySelector('.ce-hl'); const old=ta.style.height; ta.style.height='0px'; const sh=ta.scrollHeight; ta.style.height=old; return [hl.offsetHeight, sh]})()""")
    chk("still aligned after the window got narrower (%s)" % r, abs(r[0] - r[1]) <= 1, r)
    # a click in the empty space below the text puts the cursor at the very end
    def blank_click(label):
        pg.evaluate("document.querySelector('.ce-ta').setSelectionRange(0, 0)"); pg.click(".ce-gi", position={"x": 5, "y": 5}) if False else None
        b = pg.locator(".ce-s").bounding_box(); pg.mouse.click(b["x"] + b["width"] / 2, b["y"] + b["height"] - 40); pg.wait_for_timeout(200)
        r = pg.evaluate("(()=>{const t=document.querySelector('.ce-ta'); return [document.activeElement===t, t.selectionStart, t.selectionEnd, t.value.length]})()")
        chk("a click below the text puts the cursor at the very end (%s) %s" % (label, r), r[0] and r[1] == r[2] == r[3], r)
    blank_click("wrapped")
    pg.screenshot(path="/tmp/softwrap.png")
    pg.click(".b-wrap"); pg.wait_for_timeout(400)
    chk("Wrap off: lines run on again", not pg.evaluate("document.querySelector('.ce').classList.contains('wrap')"))
    blank_click("not wrapped")
    # big file: panel
    pg.evaluate(f"actions.openPath({big!r})"); pg.wait_for_timeout(1500)
    pg.evaluate("prefs.set('wrap', true); Tabs.list.forEach(t => t.wrapPane && t.wrapPane())"); pg.wait_for_timeout(400)
    chk("a big file keeps the bottom panel", pg.locator(".panel.show .wrapp").is_visible(), pg.evaluate("Tabs.active.mode"))
    # tabs: close all
    pg.keyboard.press("Alt+n"); pg.wait_for_timeout(700); pg.keyboard.press("Alt+n"); pg.wait_for_timeout(700)
    n = pg.locator("#tabs .tab").count(); chk("three or more tabs open (%d)" % n, n >= 3)
    pg.locator("#tabs .tab").first.click(button="right"); pg.wait_for_timeout(200)
    chk("the tab menu has Close all tabs", pg.locator(".ctxm button", has_text="Close all tabs").count() == 1)
    pg.locator(".ctxm button", has_text="Close all tabs").click(); pg.wait_for_timeout(500)
    chk("one question lists the tabs with unsaved changes", pg.locator("#modals .modal").count() == 1 and "unsaved" in pg.inner_text("#modals").lower())
    pg.locator("#modals .modal .primary").click(); pg.wait_for_timeout(800)
    chk("all tabs are closed (%d)" % pg.locator("#tabs .tab").count(), pg.locator("#tabs .tab").count() == 0)
    pg.click("#btn-settings"); pg.wait_for_timeout(300); pg.click("button[data-p=about]"); pg.wait_for_timeout(300)
    chk("About shows the real logo", pg.locator("section[data-p=about] img.logo").count() >= 1 and pg.locator("section[data-p=about] svg").count() == 0)
    chk("no page errors", not errs, errs)
    br.close(); g.stop()
sys.exit(0 if ok else 1)
