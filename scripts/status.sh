#!/usr/bin/env bash
# Where do things stand? Read-only: changes nothing, pushes nothing.
#
#   scripts/status.sh         # last 10 updates and last 10 releases
#   scripts/status.sh 20      # last 20 updates (and releases)
#
# Ctrl+C is always safe here.
#
# Shows: this clone against GitHub, each release (published or not), each applied update (which release has it, CI result),
# and the latest failed run on GitHub with the failing jobs. CI and release results need the "gh" tool signed in; without it
# you still get the git part.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1
if [[ -z ${GH_REPO:-} ]]; then
  GH_REPO=$(git remote get-url origin 2>/dev/null | sed -E 's#\.git$##; s#^.*[:/]([^/:]+/[^/:]+)$#\1#')
  [[ $GH_REPO == */* ]] || GH_REPO=infrahomeserver-max/kempt
  export GH_REPO
fi
git fetch --quiet --force origin "refs/tags/*:refs/tags/*" 2>/dev/null || true
git fetch --quiet origin 2>/dev/null || true
exec python3 - "${1:-10}" <<'PY'
import json, os, re, subprocess, sys

N = int(sys.argv[1]) if sys.argv[1].isdigit() else 10
tty = sys.stdout.isatty()
def c(code, s): return f"\033[{code}m{s}\033[0m" if tty else s
G, R, Y, D, B = (lambda s: c(92, s)), (lambda s: c(91, s)), (lambda s: c(93, s)), (lambda s: c(90, s)), (lambda s: c(1, s))

def run(*a):
    p = subprocess.run(a, capture_output=True, text=True)
    return p.stdout if p.returncode == 0 else None

version = ""
for line in open("Cargo.toml"):
    if line.startswith("version"):
        version = line.split('"')[1]; break
branch = (run("git", "symbolic-ref", "-q", "--short", "HEAD") or "(detached)").strip()
ahead = behind = None
lr = run("git", "rev-list", "--left-right", "--count", "HEAD...origin/main")
if lr:
    ahead, behind = (int(x) for x in lr.split())
last_tag = (run("git", "describe", "--tags", "--abbrev=0", "--match", "v*") or "").strip()
since = int((run("git", "rev-list", "--count", f"{last_tag}..HEAD") or "0").strip()) if last_tag else 0

gh_ok = subprocess.run("command -v gh >/dev/null && gh auth status >/dev/null 2>&1", shell=True).returncode == 0
runs = []
rels = {}
if gh_ok:
    j = run("gh", "run", "list", "--limit", "200", "--json",
            "databaseId,workflowName,headBranch,headSha,status,conclusion,createdAt,url,displayTitle")
    runs = json.loads(j) if j else []
    j = run("gh", "release", "list", "--limit", "50", "--json", "tagName,isDraft")
    rels = {r["tagName"]: r for r in json.loads(j)} if j else {}

def state(r):
    if r["status"] != "completed": return "running"
    return r["conclusion"] or "unknown"
def mark(s):
    return {"success": G("✔ passed"), "failure": R("✖ FAILED"), "running": Y("… running"), "cancelled": D("– cancelled"),
            "skipped": D("– skipped")}.get(s, D(s))

print(B("Kempt status"), D(" ·  " + os.environ.get("GH_REPO", "")))
line = f"  this clone   version {version}, branch {branch}"
if ahead is not None:
    if ahead == 0 and behind == 0: line += ", same as GitHub"
    if ahead: line += Y(f", {ahead} commit(s) not pushed")
    if behind: line += Y(f", {behind} commit(s) behind GitHub (git pull --ff-only)")
print(line)
if last_tag:
    print(f"  last release {last_tag}" + (Y(f"   +{since} commit(s) since, not released yet  (scripts/release.sh)") if since else G("   nothing waiting")))
sub = (run("git", "log", "-1", "--format=%s") or "").strip()
if sub == f"Release {version}" and not run("git", "tag", "--list", f"v{version}").strip():
    print(Y(f"  a release stopped: {version} is committed but not tagged.  Carry on with: scripts/release.sh --resume"))
if not gh_ok:
    print(Y("  gh is not installed or not signed in: CI and release results are not shown (gh auth login)"))

# ---- releases ----
print("\n" + B("Releases"))
tags = (run("git", "tag", "--list", "v*", "--sort=-creatordate", "--format=%(refname:short) %(creatordate:short)") or "").split("\n")
tags = [t.split() for t in tags if t.strip()][:N]
for tag, date in tags:
    if not gh_ok:
        print(f"  {tag:9} {date}"); continue
    rr = [r for r in runs if r["workflowName"] == "Release" and r["headBranch"] == tag]
    pub = rels.get(tag)
    if pub and not pub["isDraft"]: m = G("✔ published")
    elif rr: s = state(rr[0]); m = (R("✖ release build FAILED  (scripts/release.sh --resume)") if s == "failure" else
                                    Y("… building") if s == "running" else mark(s))
    else: m = D("no release run found")
    print(f"  {tag:9} {date}  {m}")

# ---- updates ----
print("\n" + B("Updates"))
raw = run("git", "log", "-n", "600", "--format=%H%x1f%h%x1f%s%x1f%cs%x1f%B%x1e") or ""
ups = []
for rec in raw.split("\x1e"):
    f = rec.strip("\n").split("\x1f")
    if len(f) < 5: continue
    m = re.search(r"^Applied: (kempt-update(\d+))\s*$", f[4], re.M)
    if m: ups.append((int(m.group(2)), f[0], f[1], f[2], f[3]))
if not ups:
    print(D("  no applied updates found in this clone's history"))
for num, full, short, subj, date in ups[:N]:
    tags_in = (run("git", "tag", "--contains", full, "--list", "v*", "--sort=creatordate") or "").split()
    rel = G(f"{tags_in[0]:<16}") if tags_in else Y(f"{'not released yet':<16}")
    ci = ""
    if gh_ok:
        mine = [r for r in runs if r["headSha"] == full and r["workflowName"] in ("CI", "Security audit")]
        if not mine: ci = D("no CI run")
        else:
            ss = [state(r) for r in mine]
            ci = ("CI " + (R("✖ FAILED") if "failure" in ss else Y("… running") if "running" in ss else
                           G("✔ passed") if all(s == "success" for s in ss) else D("/".join(ss))))
    print(f"  {num:>3}  {date}  {short}  {rel}  {ci}  {D(subj[:44])}")

# ---- latest failure ----
if gh_ok:
    print("\n" + B("Latest failure"))
    bad = [r for r in runs if state(r) == "failure"]
    if not bad:
        print(G("  none in the last 200 runs"))
    else:
        r = bad[0]
        later = [x for x in runs if x["workflowName"] == r["workflowName"] and x["headBranch"] == r["headBranch"]
                 and x["createdAt"] > r["createdAt"] and state(x) == "success"]
        print(f"  {r['workflowName']} on {r['headBranch']}, {r['createdAt'][:16].replace('T', ' ')} UTC, commit {r['headSha'][:7]}")
        print(f"  {D(r['displayTitle'][:70])}")
        print("  " + (G("a later run of the same workflow passed: fixed since") if later else R("not fixed yet: no later run has passed")))
        jv = run("gh", "run", "view", str(r["databaseId"]), "--json", "jobs")
        if jv:
            for jb in json.loads(jv)["jobs"]:
                if jb["conclusion"] == "failure":
                    st = [s["name"] for s in jb.get("steps", []) if s.get("conclusion") == "failure"]
                    print(f"    failed job: {jb['name']}" + (f"  (step: {st[0]})" if st else ""))
        print(f"  details: gh run view {r['databaseId']} --log-failed")
        print(D(f"  {len(bad)} failed run(s) in the last {len(runs)}"))
PY
