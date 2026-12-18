"""Checklist: plain-words quick add, Top 3, today plan with free gaps, next meeting, carried over, standup text, meeting notes, undo."""
import os, sys, time, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from ui_common import *

PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:400]}")

os.environ["UI_EDITABLE"] = "1"
CFG = tempfile.mkdtemp(); os.environ["KEMPT_CONFIG_DIR"] = CFG
NOW = int(time.mktime((2027, 3, 10, 13, 35, 0, 0, 0, -1)) * 1000)   # Wed 10 Mar 2027 13:35 local
def at(d, h, m=0): return int(time.mktime((2027, 3, d, h, m, 0, 0, 0, -1)) * 1000)
with sync_playwright() as pw:
    br = pw.chromium.launch(); g = Gui([]); errs = []
    pg = br.new_page(viewport={"width": 1700, "height": 1100}); pg.set_default_timeout(20000)
    pg.on("pageerror", lambda e: errs.append(str(e)))
    import datetime; pg.clock.set_fixed_time(datetime.datetime.fromtimestamp(NOW / 1000))
    pg.goto(g.url); pg.wait_for_timeout(800)
    P = lambda txt: pg.evaluate("t => NLQ.parse(t, %d)" % NOW, txt)
    r = P("Call Ana tomorrow 5pm 30m !high")
    check("tomorrow 5pm, 30 minutes, important", r["title"] == "Call Ana" and r["due"] == at(11, 17) and r["m"] == 30 and r.get("s") == 1, r)
    r = P("Renew SSL certificate friday 10am @work every week")
    check("weekday, time, work, repeat", r["title"] == "Renew SSL certificate" and r["due"] == at(12, 10) and r["c"] == "w" and r["rep"] == "weekly", r)
    r = P("Pay rent in 2 hours")
    check("in 2 hours", r["title"] == "Pay rent" and r["due"] == NOW + 7200000, r)
    r = P("stretch at 9am")
    check("a time that has passed means tomorrow", r["due"] == at(11, 9), r)
    r = P("Review monitor settings")
    check("ordinary words are left alone", r["title"] == "Review monitor settings" and "due" not in r and not r["chips"], r)
    r = P("tomorrow")
    check("only a date word keeps the text", r["title"] == "tomorrow" and "due" not in r, r)
    r = P("Dentist 18 dec")
    check("a date with no time is 9:00", r["due"] == int(time.mktime((2027, 12, 18, 9, 0, 0, 0, 0, -1)) * 1000) and r["title"] == "Dentist", r)
    r = P("Team lunch on monday 12:30 1h")
    check("monday 12:30 and one hour", r["due"] == at(15, 12, 30) and r["m"] == 60 and r["title"] == "Team lunch", r)
    r = P("call wed 3pm")
    check("same weekday later today stays today", r["due"] == at(10, 15), r)
    r = P("call wed 9am")
    check("same weekday already past goes to next week", r["due"] == at(17, 9), r)
    r = P("water plants daily")
    check("repeat with no date starts tomorrow 9:00", r["rep"] == "daily" and r["due"] == at(11, 9), r)

    # data for the board
    pg.evaluate("""(a) => { const H = 3600e3; Notes.items = [
      {id:'od', t:'Reply to landlord', due:a.y, c:'p', fired:true},
      {id:'t1', t:'Send invoice', due:a.t16, c:'w', m:30},
      {id:'t2', t:'Review pull request', due:a.t18, c:'w', m:45},
      {id:'yd', t:'Backed up server', done:true, dt:a.y + 3*H, c:'w'},
      {id:'p1', t:'Pin one', c:'w'},{id:'p2', t:'Pin two', c:'w'},{id:'p3', t:'Pin three', c:'w'},{id:'p4', t:'Pin four', c:'w'}];
      Notes.docs = []; CAL.events = [{id:'m1', t:'Daily standup', s:a.s9, e:a.s9 + 900e3, k:'m'}, {id:'m2', t:'Design review', s:a.s14, e:a.s14 + H, k:'m'}]; CAL.loaded = true; }""",
        {"y": at(9, 17), "t16": at(10, 16), "t18": at(10, 18), "s9": at(10, 9, 30), "s14": at(10, 14)})
    pg.evaluate("document.getElementById('btn-notes').click()"); pg.wait_for_selector(".nt .it"); pg.wait_for_timeout(900)
    sm = pg.evaluate("[...document.querySelectorAll('.nt .sum > div')].map(d => d.innerText.replace(/\\s+/g,' '))")
    check("summary: two meetings", sm and sm[0].startswith("2 meetings"), sm)
    check("summary: two tasks with time needed", len(sm) > 1 and sm[1].startswith("2 tasks") and "1 h 15 min" in sm[1], sm)
    check("summary: free time from now", len(sm) > 2 and "1 h 55 min free" in sm[2] and "longest gap 1 h" in sm[2], sm)
    rows = pg.evaluate("[...document.querySelectorAll('.nt .plan .pr, .nt .plan .free, .nt .plan .nowl')].map(d => d.className.split(' ')[0] + ':' + d.innerText.replace(/\\s+/g,' ').trim())")
    check("plan lists meetings and tasks in time order", [x.split(':')[0] for x in rows].count("pr") == 4, rows)
    check("plan has a line for now between the past and the future", any(x.startswith("nowl") and ("1:35" in x) for x in rows) and rows.index([x for x in rows if x.startswith("nowl")][0]) == 1, rows)
    check("free gaps of 30 minutes or more inside working hours are shown", any("4 h 15 min free" in x for x in rows) and any(x.startswith("free:1 h free") for x in rows) and not any("1 h 30 min free" in x for x in rows), rows)
    nx = pg.inner_text(".nt .nxm")
    check("next meeting in 25 minutes", "next meeting" in nx.lower() and "in 25 min" in nx and "Design review" in nx, nx)
    check("carried over lists the old item", "Reply to landlord" in pg.inner_text(".nt .carry"))
    st = pg.inner_text(".nt .stand pre")
    check("standup: yesterday, today, late", "Yesterday\n- Backed up server" in st and "Today" in st and "Design review" in st and "Late\n- Reply to landlord" in st, st)

    # carried over: move to today, then undo
    pg.click(".nt .carry .td"); pg.wait_for_timeout(300)
    due = pg.evaluate("Notes.items.find(i => i.id === 'od').due")
    check("Today moves it to this evening", at(10, 18) <= due < at(11, 0), due)
    check("the carried-over card goes away", pg.locator(".nt .carry").is_hidden())
    pg.click(".toast.remind .primary"); pg.wait_for_timeout(300)
    check("Undo brings it back", pg.evaluate("Notes.items.find(i => i.id === 'od').due") == at(9, 17) and pg.locator(".nt .carry").is_visible())
    pg.click(".nt .carry .dr"); pg.wait_for_timeout(300)
    check("Drop removes it", pg.evaluate("Notes.items.some(i => i.id === 'od')") is False)
    pg.evaluate("document.activeElement && document.activeElement.blur()"); pg.keyboard.press("Control+z"); pg.wait_for_timeout(300)
    check("Ctrl+Z undoes the drop", pg.evaluate("Notes.items.some(i => i.id === 'od')"))

    # delete and clear done are undoable
    pg.click(".nt .it[data-id=p4] .x"); pg.wait_for_timeout(250)
    check("delete removes it", pg.evaluate("Notes.items.some(i => i.id === 'p4')") is False)
    pg.click(".toast.remind .primary"); pg.wait_for_timeout(250)
    check("delete can be undone", pg.evaluate("Notes.items.some(i => i.id === 'p4')"))

    # Top 3: three fit, a fourth is refused
    for k in ("p1", "p2", "p3"): pg.click(f".nt .it[data-id={k}] .pn"); pg.wait_for_timeout(150)
    pg.click(".nt .it[data-id=p4] .pn"); pg.wait_for_timeout(250)
    check("Top 3 shows three", pg.locator(".nt .top3 .t3").count() == 3)
    check("a fourth is refused", pg.evaluate("Notes.items.find(i => i.id === 'p4').top") is None and "Top 3 is full" in pg.inner_text("#toasts"))
    pg.click(".nt .top3 .t3:first-child input"); pg.wait_for_timeout(250)
    d1 = pg.evaluate("Notes.items.find(i => i.id === 'p1').done"); n1 = pg.locator(".nt .top3 .t3").count()
    check("ticking one in Top 3 marks it done and frees a place", d1 is True and n1 == 2, (d1, n1))
    check("done time is recorded", pg.evaluate("Notes.items.find(i => i.id === 'p1').dt") == NOW)

    # time needed cycles
    pg.click(".nt .it[data-id=p2] .est"); pg.wait_for_timeout(200)
    check("clicking the clock sets 15 minutes", pg.evaluate("Notes.items.find(i => i.id === 'p2').m") == 15)

    # quick add with chips
    pg.click(".nt .t"); pg.keyboard.type("Prepare slides tomorrow 4pm 45m !high @work")
    chips = pg.evaluate("[...document.querySelectorAll('.nt .parsed .chip')].map(c => c.textContent)")
    check("chips show what was understood", len(chips) >= 4 and "45 min" in chips and "Important" in chips and "Work" in chips, chips)
    pg.keyboard.press("Enter"); pg.wait_for_timeout(300)
    it = pg.evaluate("Notes.items.find(i => i.t === 'Prepare slides')")
    check("the item has the understood fields", it and it["due"] == at(11, 16) and it["m"] == 45 and it["s"] == 1 and it["c"] == "w", it)
    check("chips clear after adding", pg.locator(".nt .parsed").is_hidden())
    # the manual time field still wins
    pg.fill(".nt .t", "Call Bob tomorrow 8am"); pg.fill(".nt .w", "2027-03-12T10:00"); pg.press(".nt .t", "Enter"); pg.wait_for_timeout(250)
    check("a time picked by hand wins over the words", pg.evaluate("Notes.items.find(i => i.t === 'Call Bob').due") == at(12, 10))

    # keys
    pg.evaluate("document.activeElement && document.activeElement.blur()"); pg.keyboard.press("n"); pg.wait_for_timeout(150)
    check("N focuses the new item box", pg.evaluate("document.activeElement.classList.contains('t')"))
    pg.evaluate("document.activeElement.blur()"); pg.keyboard.press("/"); pg.wait_for_timeout(150)
    check("/ focuses search", pg.evaluate("document.activeElement.classList.contains('fq')"))
    pg.evaluate("document.activeElement.blur()")

    # meeting notes: one note per meeting, action items become tasks
    pg.click(".nt .nxm .nn2"); pg.wait_for_timeout(400)
    ttl = pg.evaluate("Notes.docs[0] && Notes.docs[0].t")
    check("a note is made for the meeting", ttl and ttl.startswith("Design review · "), ttl)
    check("it has agenda, notes and action items", all(w in pg.input_value(".nt .pad") for w in ["Agenda", "Notes", "Action items", "- [ ]"]))
    pg.fill(".nt .pad", "Agenda\n- pricing\n\nAction items\n- [ ] Send the mock to Ana\n- [ ] Confirm launch date\n- [x] Already done\n"); pg.wait_for_timeout(200)
    pg.click(".nt .nmk"); pg.wait_for_timeout(300)
    mk = pg.evaluate("Notes.items.filter(i => ['Send the mock to Ana', 'Confirm launch date'].includes(i.t)).length")
    check("two tasks are made from the [ ] lines", mk == 2, mk)
    body = pg.input_value(".nt .pad")
    check("the lines are marked so they are not made twice", "[x] Send the mock to Ana" in body and "[ ]" not in body, body)
    pg.click(".nt .nmk"); pg.wait_for_timeout(250)
    check("pressing it again adds nothing", pg.evaluate("Notes.items.filter(i => i.t === 'Send the mock to Ana').length") == 1)
    pg.click(".nt .plan .pr.ev .mn >> nth=1"); pg.wait_for_timeout(300)
    check("Notes on the same meeting opens the same note", pg.evaluate("Notes.docs.filter(n => n.t.startsWith('Design review')).length") == 1)
    # standup copy
    pg.evaluate("window.__cp = null; navigator.clipboard.writeText = async t => { window.__cp = t; }"); pg.click(".nt .scp"); pg.wait_for_timeout(200)
    check("Copy puts the standup text on the clipboard", "Yesterday" in (pg.evaluate("window.__cp") or ""))
    check("no page errors", not errs, errs)
    print(f"\n{PASS} passed, {FAIL} failed")
    br.close()
sys.exit(1 if FAIL else 0)
