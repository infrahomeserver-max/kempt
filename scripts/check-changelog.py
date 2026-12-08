#!/usr/bin/env python3
"""Check (or, with --fix, repair) the order of CHANGELOG.md: "## [Unreleased]" first, then the versions newest first.

A rebase once put released sections above [Unreleased]; release.sh and apply-update.sh run this so it cannot happen silently again.
Usage: scripts/check-changelog.py [--fix] [CHANGELOG.md]     exit 0 = fine (or fixed), 1 = wrong order (not fixed)
"""
import re, sys

def ver(h):
    m = re.match(r"## \[(\d+)\.(\d+)\.(\d+)\]", h)
    return tuple(int(x) for x in m.groups()) if m else None

def split(s):
    parts = re.split(r"(?m)^(?=## \[)", s)
    return parts[0], parts[1:]   # the text before the first section, then one string per section

def problems(secs):
    out = []
    if not secs or not secs[0].startswith("## [Unreleased]"):
        out.append("## [Unreleased] is not the first section")
    if sum(1 for x in secs if x.startswith("## [Unreleased]")) != 1:
        out.append("there must be exactly one ## [Unreleased] section")
    vs = [ver(x) for x in secs if ver(x)]
    for a, b in zip(vs, vs[1:]):
        if a <= b:
            out.append(f"{'.'.join(map(str, a))} comes before {'.'.join(map(str, b))} (newest must be first)")
    return out

def fixed(s):
    head, secs = split(s)
    unrel = [x for x in secs if x.startswith("## [Unreleased]")]
    body = "".join(x.split("\n", 1)[1] if "\n" in x else "" for x in unrel)   # keep anything written under a duplicate [Unreleased]
    rest = sorted((x for x in secs if ver(x)), key=ver, reverse=True)
    other = [x for x in secs if not x.startswith("## [Unreleased]") and not ver(x)]
    first = "## [Unreleased]\n" + body.strip("\n") + ("\n\n" if body.strip() else "\n")
    return head + "".join([first] + [x if x.endswith("\n\n") else x.rstrip("\n") + "\n\n" for x in rest + other]).rstrip("\n") + "\n"

if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if a != "--fix"]
    path = args[0] if args else "CHANGELOG.md"
    s = open(path, encoding="utf-8").read()
    p = problems(split(s)[1])
    if not p:
        sys.exit(0)
    if "--fix" in sys.argv:
        t = fixed(s)
        if problems(split(t)[1]):
            print("CHANGELOG.md: could not put the sections in order by itself: " + "; ".join(problems(split(t)[1])), file=sys.stderr)
            sys.exit(1)
        open(path, "w", encoding="utf-8").write(t)
        print("CHANGELOG.md: sections put back in order (" + "; ".join(p) + ")")
        sys.exit(0)
    print("CHANGELOG.md is out of order: " + "; ".join(p) + "\n    Fix it with: scripts/check-changelog.py --fix", file=sys.stderr)
    sys.exit(1)
