"""Decode: every example chip fills the box, explains itself and decodes to the right thing (also chained), the JWT example checks
its signature with the secret it fills in, a wrong secret fails, and typing your own text puts the explanation away."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *
ok = True
def check(n, c, extra=""):
    global ok; print(("  PASS  " if c else "  FAIL  ") + n + (f"  {str(extra)[:300]}" if extra and not c else "")); ok &= bool(c)
os.environ["KEMPT_CONFIG_DIR"] = tempfile.mkdtemp()
WANT = {  # chip: (a card label that must be there, text that card must contain)
    "Base64": ("Base64", "Hello from Kempt! This line was Base64."),
    "Base64 URL-safe": ("Base64 (URL-safe)", '"next": "/a?b>c"'),
    "JWT": ("JWT (header, payload, times)", '"name": "Ana Silva"'),
    "URL-encoded": ("URL-encoded", "name=José Pérez&city=São Paulo&q=50% off"),
    "Hex": ("Hex → text", "Hello world 👋"),
    "Hex bytes": ("Hex → 16 bytes (not text)", ".PNG"),
    "Escapes": ("Escaped text", 'Café ☕ A\nsecond line with a "quote"'),
    "Unix time": ("Unix time (seconds)", "2026-01-01 00:00:00 UTC"),
    "Unix ms": ("Unix time (milliseconds)", "2026-01-01 00:00:00 UTC"),
    "Layered": ("Base64 → URL-encoded", '{"q":"café","page":2}'),
}
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); errs = []
    pg = br.new_page(viewport={"width": 1100, "height": 900}); pg.set_default_timeout(15000); pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(g.url); pg.wait_for_timeout(1200)
    pg.evaluate("actions.decode('')"); pg.wait_for_selector(".dc-ex")
    chips = pg.eval_on_selector_all(".dc-ex [data-x]", "e => e.map(x => x.textContent)")
    check("an example for every decoder", sorted(chips) == sorted(WANT), chips)
    cards = lambda: pg.eval_on_selector_all("#dc-out .dc-card", "e => e.map(c => [c.querySelector('.dh span').textContent, c.querySelector('pre').textContent])")
    for name, (label, text) in WANT.items():
        pg.click(f".dc-ex [data-x]:text-is('{name}')")
        try: pg.wait_for_function("(l) => [...document.querySelectorAll('#dc-out .dc-card .dh span:first-child')].some(s => s.textContent === l)", arg=label, timeout=5000)
        except Exception: pass
        got = dict(cards())
        check(f"{name}: decodes to what it says", label in got and text in got[label], got)
        check(f"{name}: is lit and explained", pg.locator(".dc-ex .on").count() == 1 and pg.is_visible("#dc-exnote") and name in pg.inner_text("#dc-exnote"))
    pg.click(".dc-ex [data-x]:text-is('JWT')"); pg.wait_for_function("document.querySelector('#dc-out').textContent.includes('Signature is valid')")
    check("the JWT example fills its secret and the signature is valid", pg.input_value("#dc-secret") == "demo-secret")
    pg.fill("#dc-secret", "wrong"); pg.wait_for_timeout(700)
    check("a wrong secret says it does not match", "valid (HS256)" not in pg.inner_text("#dc-out"), pg.inner_text("#dc-out")[:200])
    pg.fill("#dc-in", "S2VtcHQgcm9ja3M="); pg.wait_for_timeout(400)
    check("typing your own text puts the explanation away", not pg.is_visible("#dc-exnote") and pg.locator(".dc-ex .on").count() == 0)
    check("and decodes it", "Kempt rocks" in dict(cards()).get("Base64", ""), cards())
    pg.set_viewport_size({"width": 560, "height": 800}); pg.wait_for_timeout(200)
    over = pg.evaluate("(() => { const m = document.querySelector('.dc-ex').getBoundingClientRect(); return [...document.querySelectorAll('.dc-ex button')].filter(b => b.getBoundingClientRect().right > m.right + 1).length; })()")
    check("on a narrow window the examples wrap, nothing sticks out", over == 0, over)
    check("no page errors", not errs, errs)
    br.close()
g.p.kill()
print("\n%s" % ("all passed" if ok else "FAILED")); sys.exit(0 if ok else 1)
