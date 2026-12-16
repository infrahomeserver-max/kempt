"""Closing a tab with unsaved changes asks like a desktop app: a compact box in the middle, "Save changes to “name”?", Save (Enter,
the default), Cancel, and Don't save (red, on its own at the left). Save writes the file and closes the tab; for a file that was never
saved, Save as opens, and cancelling it keeps the tab."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
ok = True
def check(n, c, extra=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + (f"  {str(extra)[:300]}" if extra and not c else "")); ok &= bool(c)
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()
d = tempfile.mkdtemp(); f = os.path.join(d, "notes.txt"); open(f, "w").write("one\n")
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([f]); errs = []
    pg = br.new_page(viewport={"width": 1300, "height": 800}); pg.set_default_timeout(15000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url)
    # CI machines can be slow; wait for the tab, then for its editor, and say what was on screen if it never came
    try: pg.wait_for_function("() => Tabs.active && Tabs.active.ce", timeout=40000)
    except Exception:
        print("  state:", pg.evaluate("(() => ({ tabs: Tabs.list.map(t => [t.info && t.info.name, t.mode, !!t.ce]), active: Tabs.active && Tabs.active.info && Tabs.active.info.name, readonly: prefs.get('readonly', null), modals: [...document.querySelectorAll('#modals .modal')].map(m => m.textContent.slice(0, 120)), welcome: !!document.querySelector('#welcome:not([hidden])') }))()"), errs)
        raise
    pg.wait_for_timeout(400)
    def type_and_close():
        pg.evaluate("(() => { const c = Tabs.active.ce; c.ta.focus(); c.ta.setSelectionRange(c.value.length, c.value.length); })()")
        pg.keyboard.type("two\n"); pg.wait_for_timeout(300)
        pg.evaluate("Tabs.close(Tabs.active); 0"); pg.wait_for_selector("#modals .modal.compact")
    type_and_close()
    m = pg.locator("#modals .modal.compact")
    check("asks: Save changes to “notes.txt”?", "Save changes to “notes.txt”?" in m.inner_text(), m.inner_text())
    btns = m.locator(".foot button").all_inner_texts()
    check("three choices: Don't save, Cancel, Save", btns == ["Don't save", "Cancel", "Save"], btns)
    b = m.bounding_box()
    check("compact (about 440 px) and in the middle of the window", 380 <= b["width"] <= 460 and abs((b["y"] + b["height"] / 2) - 400) < 80, b)
    check("Save is the default (it has the keyboard)", pg.evaluate("document.activeElement.textContent") == "Save")
    ds = m.locator(".foot button", has_text="Don't save").bounding_box(); cb = m.locator(".foot button", has_text="Cancel").bounding_box()
    check("Don't save stands apart on the left", cb["x"] - (ds["x"] + ds["width"]) > 60, (ds, cb))
    m.locator(".foot button", has_text="Cancel").click(); pg.wait_for_timeout(300)
    check("Cancel keeps the tab and the changes", pg.evaluate("Tabs.list.length") == 1 and "two" in pg.evaluate("Tabs.active.ce.value"))
    pg.evaluate("Tabs.close(Tabs.active); 0"); pg.wait_for_selector("#modals .modal.compact")
    pg.keyboard.press("Enter"); pg.wait_for_timeout(1000)
    check("Enter saves the file and closes the tab", open(f).read() == "one\ntwo\n" and pg.evaluate("Tabs.list.length") == 0, (open(f).read(), pg.evaluate("Tabs.list.length")))
    pg.evaluate(f"actions.openPath({f!r})"); pg.wait_for_function("() => Tabs.active && Tabs.active.ce"); pg.wait_for_timeout(300)
    type_and_close()
    pg.locator("#modals .modal.compact .foot button", has_text="Don't save").click(); pg.wait_for_timeout(500)
    check("Don't save closes it and leaves the file as it was", open(f).read() == "one\ntwo\n" and pg.evaluate("Tabs.list.length") == 0)
    # a file never saved: Save opens Save as; cancelling that keeps the tab
    pg.evaluate("actions.newFile ? actions.newFile() : null"); pg.wait_for_timeout(600)
    if pg.evaluate("Tabs.list.length") == 1 and pg.evaluate("!!(Tabs.active && Tabs.active.ce)"):
        pg.evaluate("(() => { const c = Tabs.active.ce; c.ta.focus(); })()"); pg.keyboard.type("draft"); pg.wait_for_timeout(300)
        pg.evaluate("window.__sd = window.saveDialog; window.saveDialog = async () => null; 0")
        pg.evaluate("Tabs.close(Tabs.active); 0"); pg.wait_for_selector("#modals .modal.compact"); pg.keyboard.press("Enter"); pg.wait_for_timeout(800)
        check("never saved: cancelling Save as keeps the tab", pg.evaluate("Tabs.list.length") == 1 and pg.locator("#modals .modal").count() == 0)
    # Save as starts from a free name with its own title; Replace is a compact alert
    pg.evaluate("if (window.__sd) window.saveDialog = window.__sd; 0")   # the stub above is gone
    pg.evaluate(f"actions.openPath({f!r})"); pg.wait_for_function("() => Tabs.active && Tabs.active.info && Tabs.active.info.path", timeout=20000); pg.wait_for_timeout(400)
    pg.evaluate("void Tabs.active.saveAs(); 0"); pg.wait_for_selector("#nf-name")
    check("Save as has its own title and suggests a new name", pg.inner_text("#modals .modal h3") == "Save as" and pg.input_value("#nf-name") == "notes-2.txt", (pg.inner_text("#modals .modal h3"), pg.input_value("#nf-name")))
    pg.fill("#nf-name", "notes.txt"); pg.keyboard.press("Enter"); pg.wait_for_selector("#modals .modal.compact")
    mb = pg.locator("#modals .modal.compact"); bb = mb.bounding_box()
    check("Replace is a compact alert with the file name", "Replace “notes.txt”?" in mb.inner_text() and bb["height"] < 190, (mb.inner_text(), bb))
    mb.locator(".foot button", has_text="Cancel").click(); pg.wait_for_selector("#nf-name"); pg.keyboard.press("Escape"); pg.wait_for_timeout(300)
    # pasted Markdown in an unsaved text file becomes untitled.md and gets the preview button
    pg.evaluate("actions.newFile()"); pg.wait_for_function("() => Tabs.active && Tabs.active.ce && !Tabs.active.info.path"); pg.wait_for_timeout(300)
    pg.evaluate("(() => { const c = Tabs.active.ce; c.ta.focus(); })()")
    pg.evaluate("document.execCommand('insertText', false, '# Title\\n\\n## Part\\n\\n- one\\n- two\\n')"); pg.wait_for_timeout(1200)
    check("Markdown text is named .md and shows the preview button", pg.evaluate("Tabs.active.info.name").endswith(".md") and pg.evaluate("!document.querySelector('.panel.show .b-view').hidden"), pg.evaluate("Tabs.active.info.name"))
    check("no page errors", not errs, errs)
    br.close()
g.p.kill()
print("\n%s" % ("all passed" if ok else "FAILED")); sys.exit(0 if ok else 1)
