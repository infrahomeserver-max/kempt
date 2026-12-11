"""README, section 2 (Install): every link inside the README points at a heading that exists, each system has its own section, and the
command boxes hold only commands (explanations stay outside them, so a copy button gives something that can be pasted as it is)."""
import os, re, sys
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PASS = FAIL = 0
def check(name, cond, detail=""):
    global PASS, FAIL
    if cond: PASS += 1; print(f"  PASS  {name}")
    else: FAIL += 1; print(f"  FAIL  {name}  {str(detail)[:300]}")
rm = open(os.path.join(ROOT, "README.md"), encoding="utf-8").read()
def slug(h):
    h = re.sub(r"[`*_]{0}", "", h.strip().lower())
    h = re.sub(r"[^\w\- ]", "", h)
    return h.replace(" ", "-")
body = re.sub(r"```.*?```", lambda m: "\n" * m.group(0).count("\n"), rm, flags=re.S)   # headings inside code boxes do not count
heads = {slug(m.group(2)) for m in re.finditer(r"^(#{1,6})\s+(.+?)\s*$", body, re.M)}
links = re.findall(r"\]\(#([^)]+)\)", rm)
missing = sorted({l for l in links if l not in heads})
check("every #link in the README points at a heading", not missing, missing)
for h in ("2-install", "quick-install-one-command", "21-ubuntu-debian-linux-mint-pop_os-deb-package", "22-other-linux-fedora-rhel-opensuse-arch", "23-macos", "24-windows", "25-build-from-source", "26-apt-and-homebrew-when-published"):
    check("section " + h + " exists", h in heads)
a = rm.index("## 2. Install"); b = rm.index("### Installer options")
sec = rm[a:b]
boxes = re.findall(r"```(?:bash|powershell)\n(.*?)```", sec, re.S)
check("section 2 has command boxes", len(boxes) >= 15, len(boxes))
bad = [l for bx in boxes for l in bx.splitlines() if re.search(r"\s#\s", l) or l.lstrip().startswith("#")]
check("command boxes hold no comments (explanations are outside)", not bad, bad[:3])
check("the jump links to every system are there", all(x in sec for x in ("](#21-", "](#22-", "](#23-", "](#24-", "](#25-")))
check("a one-command install exists for Linux/macOS and for Windows", "install.sh | bash" in sec and "install.ps1 | iex" in sec)
print(f"\n{PASS} passed, {FAIL} failed"); sys.exit(1 if FAIL else 0)
