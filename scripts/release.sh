#!/usr/bin/env bash
# One safe way to release Kempt.
#
#   scripts/release.sh            # patch release: 0.2.7 -> 0.2.8
#   scripts/release.sh minor      # 0.2.7 -> 0.3.0
#   scripts/release.sh 1.0.0      # an explicit version
#   scripts/release.sh --dry-run  # do all the checks and show what would change, write nothing
#   scripts/release.sh --resume   # finish a release that stopped: CI failed on the release commit (rerun, wait, tag), or the
#                                 # Release workflow failed after the tag (rerun its failed jobs, wait until the release is published)
#
# A release takes about 20 minutes: CI on your last commit (Linux), then the Release workflow (all platforms, with tests).
#
# Day to day: write what changed under "## [Unreleased]" in CHANGELOG.md, commit and push as usual, wait for CI to go green,
# then run this script from the main branch. It stops with a clear message if anything is not right. If this clone is only behind
# GitHub (a merged pull request), it updates itself first; if GitHub changes while it works, it undoes its own version bump.
set -euo pipefail

BUMP=patch; DRY=0; YES=0; RESUME=0; RELONLY=0
for a in "$@"; do
  case "$a" in
    --dry-run) DRY=1 ;; --yes|-y) YES=1 ;; --resume) RESUME=1 ;; -h|--help) sed -n 2,13p "$0"; exit 0 ;;
    patch|minor|major) BUMP="$a" ;; [0-9]*.[0-9]*.[0-9]*) BUMP="$a" ;;
    *) echo "unknown argument: $a (try --help)" >&2; exit 2 ;;
  esac
done
cd "$(git rev-parse --show-toplevel)"
source "$(dirname "${BASH_SOURCE[0]}")/ui.sh"
# gh finds the repository from the git remote, but not through an SSH host alias (git@github-infra:owner/repo): tell it directly
if [[ -z ${GH_REPO:-} ]]; then
  GH_REPO=$(git remote get-url origin 2>/dev/null | sed -E 's#\.git$##; s#^.*[:/]([^/:]+/[^/:]+)$#\1#')
  [[ $GH_REPO == */* ]] || GH_REPO=infrahomeserver-max/kempt
  export GH_REPO
fi

CUR=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
[[ $CUR =~ ^([0-9]+)\.([0-9]+)\.([0-9]+)$ ]] || die "cannot read the version from Cargo.toml"
IFS=. read -r MA MI PA <<<"$CUR"
case "$BUMP" in
  patch) NEW="$MA.$MI.$((PA + 1))" ;; minor) NEW="$MA.$((MI + 1)).0" ;; major) NEW="$((MA + 1)).0.0" ;; *) NEW="$BUMP" ;;
esac
TAG="v$NEW"
# a release commit that is pushed but not tagged yet (CI failed on it): never bump again, finish that release instead
git fetch --quiet --force origin "refs/tags/*:refs/tags/*" 2>/dev/null || true
HEADSUB=$(git log -1 --format=%s)
if [[ $HEADSUB == "Release $CUR" ]] && ! git rev-parse -q --verify "refs/tags/v$CUR" >/dev/null; then
  if (( ! RESUME )); then die "the release commit for $CUR is pushed but not tagged (CI failed on it?). Do not bump again. Run:
    scripts/release.sh --resume
It reruns the failed CI jobs, waits for green and tags v$CUR."; fi
  NEW=$CUR; TAG="v$CUR"; say "resuming release $NEW: rerun the failed jobs on $(git rev-parse --short HEAD), wait for CI, then tag $TAG"
elif (( RESUME )); then
  if [[ $HEADSUB == "Release $CUR" ]]; then
    # tagged already: what is left is the Release workflow that builds and publishes the packages
    RELONLY=1; NEW=$CUR; TAG="v$CUR"; say "v$CUR is tagged; checking the Release workflow that publishes it"
  else
    die "nothing to resume: HEAD is '$HEADSUB', not a release commit."
  fi
fi

if (( RESUME )); then ui_head "Kempt release" "resuming ${C_M}$TAG${C_0}"; else ui_head "Kempt release" "$CUR → ${C_M}$NEW${C_0}"; fi
(( RELONLY )) || ui_step "Checking this clone"
# ---- checks: everything that has gone wrong by hand before ----
[[ $(git rev-parse --abbrev-ref HEAD) == main ]] || die "you are on '$(git rev-parse --abbrev-ref HEAD)'; releases are made from main"
git diff --quiet && git diff --cached --quiet || die "you have uncommitted changes. Commit them first (git add -A && git commit -m ...), push, wait for CI, then run this again.
$(git status --short)"
[[ -z $(git ls-files --others --exclude-standard) ]] || die "there are untracked files; add or remove them first:
$(git ls-files --others --exclude-standard)"
git fetch --quiet --force origin "refs/tags/*:refs/tags/*" || die "cannot fetch from GitHub (network or login?). Run: git fetch origin --tags --force   and read the message"
git fetch --quiet origin || die "cannot fetch from GitHub (network or login?)"
LOCAL=$(git rev-parse HEAD); REMOTE=$(git rev-parse origin/main)
if [[ $LOCAL != "$REMOTE" ]]; then
  if git merge-base --is-ancestor "$LOCAL" "$REMOTE"; then
    # only behind (for example a merged pull request): bring it up to date by itself; nothing is lost, the work tree is clean
    say "this clone was behind origin/main; updating it (git merge --ff-only)"
    git merge --ff-only --quiet origin/main || die "could not update this clone. Run: git pull --ff-only"
    LOCAL=$(git rev-parse HEAD); say "now at ${LOCAL:0:7}: $(git log -1 --format=%s)"
  elif git merge-base --is-ancestor "$REMOTE" "$LOCAL"; then die "you have commits that are not pushed yet. Run: git push, wait for CI to go green, then run this again."
  else die "this clone and origin/main have diverged. Run: git pull --rebase, then push and wait for CI."; fi
fi
if (( ! RESUME )); then   # a resumed release was already bumped and committed: these were checked then
git rev-parse -q --verify "refs/tags/$TAG" >/dev/null && die "tag $TAG already exists. Pick another version."
python3 scripts/check-changelog.py || die "CHANGELOG.md sections are out of order (see above). Run: scripts/check-changelog.py --fix, check the file, commit, push."
grep -q '^## \[Unreleased\]' CHANGELOG.md || die "CHANGELOG.md has no '## [Unreleased]' section. Add one above the newest version and list what changed."
python3 - <<'PY' || die "the [Unreleased] section of CHANGELOG.md is empty: write what changed first."
import re, sys
s = open("CHANGELOG.md", encoding="utf-8").read()
m = re.search(r"^## \[Unreleased\][^\n]*\n(.*?)(?=^## \[|\Z)", s, re.M | re.S)
body = [l for l in (m.group(1) if m else "").splitlines() if l.strip() and not l.startswith("#")]
sys.exit(0 if body else 1)
PY
fi

# the Security audit on GitHub runs cargo audit; run it here first so a new advisory is found before CI, with the fix shown
if command -v cargo-audit >/dev/null; then
  AUD=$(cargo audit -q 2>&1) || die "cargo audit found a problem in a dependency (the Security audit on GitHub will fail the same way):
$(grep -E '^(Crate|Version|Title|Solution):' <<<"$AUD" | head -24)
Usually: cargo update -p <crate>, then commit and push Cargo.lock, wait for CI, and run this again."
fi

# Ctrl+C is safe everywhere: before the version change nothing was touched; during it the change is undone; once the release commit is
# pushed, "scripts/release.sh --resume" carries on (CI, tag, publish)
STAGE=check; (( RESUME || RELONLY )) && STAGE=pushed
on_int() {
  ui_live_end 2>/dev/null || true; ui_stop_child; echo
  case $STAGE in
    bump) git reset -q --hard "${LOCAL:-HEAD}"; die "Stopped with Ctrl+C. The version change was undone; nothing was pushed. Run this again." ;;
    pushed) die "Stopped with Ctrl+C. The release is already under way on GitHub. To carry on: scripts/release.sh --resume" ;;
    *) die "Stopped with Ctrl+C. Nothing was changed. Run this again." ;;
  esac
}
trap on_int INT TERM
(( RELONLY )) || ui_ok "on main · clean · in sync with GitHub"
# the real share of finished jobs for a workflow on a commit: prints "PERCENT|done/total jobs", or nothing when GitHub cannot be asked
gh_progress() { # $1 = commit; the rest = workflow names
  command -v gh >/dev/null 2>&1 || return 0
  python3 - "$@" <<'PY' 2>/dev/null || true
import json, subprocess, sys
def gh(*a): return json.loads(subprocess.check_output(["gh", *a], text=True, stderr=subprocess.DEVNULL))
runs = [r for r in gh("run", "list", "--commit", sys.argv[1], "--json", "databaseId,workflowName,createdAt", "--limit", "20") if r["workflowName"] in sys.argv[2:]]
if not runs: sys.exit(0)
newest = {}
for r in runs:
    if r["workflowName"] not in newest or r["createdAt"] > newest[r["workflowName"]]["createdAt"]: newest[r["workflowName"]] = r
n = d = 0; done = 0.0
for r in newest.values():
    for j in gh("run", "view", str(r["databaseId"]), "--json", "jobs")["jobs"]:
        n += 1
        if j["status"] == "completed": d += 1; done += 1
        elif j["status"] == "in_progress":
            st = j.get("steps") or []
            if st: done += sum(1 for s in st if s["status"] == "completed") / len(st)
if n: print(f"{min(99, int(100 * done / n))}|{d}/{n} jobs")
PY
}
# CI must be green on the commit that is about to be released
ci_state() { # prints success / failure / pending / unknown
  command -v gh >/dev/null && gh auth status >/dev/null 2>&1 || { echo unknown; return; }
  local j; j=$(gh run list --commit "$1" --json workflowName,status,conclusion --limit 20 2>/dev/null) || { echo unknown; return; }
  python3 - "$j" <<'PY'
import json, sys
runs = [r for r in json.loads(sys.argv[1]) if r["workflowName"] in ("CI", "Security audit")]
if not runs: print("pending")
elif any(r["status"] != "completed" for r in runs): print("pending")
elif all(r["conclusion"] == "success" for r in runs): print("success")
else: print("failure")
PY
}
# A run that failed only because GitHub itself had trouble (no runner, cancelled job, "internal server error") is not our fault:
# rerun its failed jobs, at most twice per commit. A real failure (a test, the audit) stops with the names of the failed jobs.
RERUNS=0
infra_rerun() { # $1 = commit; prints what it did; returns 0 if it started a rerun
  (( RERUNS < 2 )) || return 1
  local ids; ids=$(gh run list --commit "$1" --json databaseId,workflowName,conclusion --limit 20 -q '.[]|select((.workflowName=="CI" or .workflowName=="Security audit") and .conclusion!="success")|.databaseId') || return 1
  local id any=1
  for id in $ids; do
    local j; j=$(gh run view "$id" --json jobs 2>/dev/null) || return 1
    python3 - "$j" <<'PY' || return 1
import json, sys
jobs = json.loads(sys.argv[1])["jobs"]
bad = [j for j in jobs if j["conclusion"] not in ("success", "skipped", "neutral")]
real = [j for j in bad if j["conclusion"] not in ("cancelled", "startup_failure") and any(s["conclusion"] == "failure" for s in j.get("steps", []))]
for j in bad: print(f"    {j['name']}: {j['conclusion']}", file=sys.stderr)
sys.exit(1 if real or not bad else 0)
PY
  done
  for id in $ids; do gh run rerun "$id" --failed >/dev/null && any=0; done
  (( any == 0 )) && { RERUNS=$((RERUNS + 1)); say "GitHub had a hiccup (no runner / cancelled), not a real failure: rerunning the failed jobs (try $RERUNS of 2)"; sleep 15; }
  return $any
}
# a dropped connection is not an answer: ask again every 20 seconds, for up to 30 minutes in a row, before giving up.
# If GitHub never answered at all (gh is not signed in), three tries are enough.
MISSES=0; GH_SEEN=0
gh_retry() { # $1 = start time for the progress line; returns 1 when asking again makes no sense
  command -v gh >/dev/null || return 1
  MISSES=$((MISSES + 1)); (( MISSES <= (GH_SEEN ? 90 : 3) )) || return 1
  (( MISSES > 1 )) || { ui_live_end 2>/dev/null || true; say "no answer from GitHub; still trying (the work there goes on)"; }
  ui_wait 20 "no answer from GitHub, trying again" "" "" "$1"
}
wait_ci() { # $1 = commit
  local st w0=$SECONDS; st=$(ci_state "$1")
  while [[ $st == unknown && ${CI_OK:-} != 1 ]] && gh_retry "$w0"; do st=$(ci_state "$1"); done
  [[ $st == unknown ]] || { MISSES=0; GH_SEEN=1; }
  case "$st" in
    success) ui_ok "CI and Security audit are green on ${C_Y}${1:0:7}${C_0}"; return 0 ;;
    failure) if infra_rerun "$1"; then wait_ci "$1"; return; fi
             if (( RESUME && RERUNS < 2 )); then
               local ids; ids=$(gh run list --commit "$1" --json databaseId,workflowName,conclusion --limit 20 -q '.[]|select((.workflowName=="CI" or .workflowName=="Security audit") and .conclusion!="success")|.databaseId')
               local id; for id in $ids; do gh run rerun "$id" --failed >/dev/null || true; done
               RERUNS=$((RERUNS + 1)); say "rerunning the failed jobs (try $RERUNS of 2)"; sleep 20; wait_ci "$1"; return
             fi
             if [[ $(git log -1 --format=%s "$1") == Release\ * ]]; then die "CI failed on the release commit ${1:0:7} (failed jobs above). If it is a flaky test, run:  scripts/release.sh --resume"; fi
             die "CI failed on ${1:0:7} (failed jobs above). See: gh run list --commit $1" ;;
    unknown) if [[ ${CI_OK:-} == 1 ]]; then return 0; fi
             read -r -p "==> Cannot check CI from here. Is CI AND Security audit green on ${1:0:7} on GitHub? Type yes: " r; [[ $r == yes ]] || die "stopped: wait for CI to go green." ;;
    pending) local t0=$SECONDS P; ui_info "CI and Security audit are running on ${1:0:7}"
             while [[ $(ci_state "$1") == pending ]]; do P=$(gh_progress "$1" CI "Security audit"); ui_wait 20 "CI running" "${P%%|*}" "${P#*|}" "$t0"; done
             ui_finished "CI and Security audit finished" $(( SECONDS - t0 )); wait_ci "$1" ;;
  esac
}
# After the tag: the Release workflow builds the packages on GitHub's machines and publishes them. A job that failed because GitHub
# had no machine for it ("not acquired by Runner", cancelled) is rerun, at most twice; a real build failure stops with its name.
rel_state() { # $1 = commit; prints "none", "running", "success" or "failure <id>"
  command -v gh >/dev/null && gh auth status >/dev/null 2>&1 || { echo unknown; return; }
  local j; j=$(gh run list --workflow Release --commit "$1" --json databaseId,status,conclusion --limit 5 2>/dev/null) || { echo unknown; return; }
  python3 - "$j" <<'PY'
import json, sys
runs = json.loads(sys.argv[1])
if not runs: print("none")
else:
    r = runs[0]
    if r["status"] != "completed": print("running")
    elif r["conclusion"] == "success": print("success")
    else: print("failure", r["databaseId"])
PY
}
RELRERUNS=0
wait_release() { # $1 = commit
  local st waited=0 t0=$SECONDS P
  ui_info "the Release workflow builds and publishes $TAG on all platforms (10 to 20 minutes; Ctrl+C is safe, then: scripts/release.sh --resume)"
  while :; do
    st=$(rel_state "$1"); [[ $st == unknown ]] || { MISSES=0; GH_SEEN=1; }
    case "$st" in
      success) ui_finished "$TAG is published on GitHub" $(( SECONDS - t0 )); return 0 ;;
      unknown) gh_retry "$t0" && continue
               die "could not find out whether $TAG was published: no answer from GitHub. It may well be out. When you are online again, run:
    scripts/release.sh --resume
It only looks (and reruns a job that got no machine); it does not release anything twice." ;;
      none) (( waited > 300 )) && die "no Release workflow started for $TAG after 5 minutes. See the Actions page."; ui_wait 20 "waiting for the Release workflow to start" "" "" "$t0"; waited=$((waited + 20)) ;;
      running) P=$(gh_progress "$1" Release); ui_wait 20 "building packages" "${P%%|*}" "${P#*|}" "$t0" ;;
      failure*)
        local id=${st#failure }
        local j; j=$(gh run view "$id" --json jobs 2>/dev/null) || { gh_retry "$t0" && continue; die "the Release workflow failed (run $id): gh run view $id"; }
        if python3 - "$j" <<'PY'
import json, sys
jobs = json.loads(sys.argv[1])["jobs"]
bad = [j for j in jobs if j["conclusion"] not in ("success", "skipped", "neutral")]
for j in bad: print(f"    {j['name']}: {j['conclusion']}", file=sys.stderr)
# a job with a failed step is a real build failure; one that never got a machine, or was cancelled, is GitHub's hiccup
real = [j for j in bad if j["conclusion"] not in ("cancelled", "startup_failure") and any(s["conclusion"] == "failure" for s in j.get("steps", []))]
sys.exit(1 if real or not bad else 0)
PY
        then
          (( RELRERUNS < 2 )) || die "the Release workflow still fails after 2 reruns (run $id). See: gh run view $id"
          RELRERUNS=$((RELRERUNS + 1)); gh run rerun "$id" --failed >/dev/null || die "could not rerun the Release workflow (run $id)"
          say "GitHub had a hiccup (no machine for a job), not a build failure: rerunning the failed jobs (try $RELRERUNS of 2)"; sleep 30
        else
          die "a package failed to build (run $id, failed jobs above). See: gh run view $id --log-failed"
        fi ;;
    esac
  done
}
if (( RELONLY )); then
  ui_step "Publishing $TAG"
  wait_release "$(git rev-list -n 1 "$TAG")"
  ui_done "$TAG is released"
  exit 0
fi
if (( RESUME )); then
  ui_step "Waiting for CI"
  wait_ci "$LOCAL"
  ui_step "Tagging $TAG"
  git tag "$TAG" && git push -q origin "$TAG"
  ui_ok "tagged ${C_M}$TAG${C_0}"
  ui_step "Publishing $TAG"
  wait_release "$LOCAL"
  ui_done "$TAG is released"
  exit 0
fi
ui_step "Waiting for CI on your last commit"
wait_ci "$LOCAL"

# ---- changes ----
if (( DRY )); then say "dry run: all checks passed. It would bump to $NEW, move [Unreleased] to [$NEW] in CHANGELOG.md, build, commit, push, wait for CI and tag $TAG."; exit 0; fi
STAGE=bump
TODAY=$(date +%F)
python3 - "$NEW" "$TODAY" <<'PY'
import re, sys
new, today = sys.argv[1:3]
s = open("CHANGELOG.md", encoding="utf-8").read()
s = re.sub(r"^## \[Unreleased\][^\n]*\n", f"## [Unreleased]\n\n## [{new}] - {today}\n", s, count=1, flags=re.M)
open("CHANGELOG.md", "w", encoding="utf-8").write(s)
PY
OLDRE=${CUR//./\\.}
sed -i "0,/^version = \"$OLDRE\"/s//version = \"$NEW\"/" Cargo.toml
for f in install.sh install.ps1 README.md; do [[ -f $f ]] && sed -i "s/$OLDRE/$NEW/g" "$f"; done
ui_step "Bumping the version and building"
ui_run "Built kempt $NEW|Build failed" release_build 60 cargo build --release || die "the build failed (output above)."
BIN="${CARGO_TARGET_DIR:-target}/release/kempt"; [[ $("$BIN" --version) == "kempt $NEW" ]] || die "the built program reports '$("$BIN" --version)', expected 'kempt $NEW'"
LEFT=$(grep -rn --include=*.toml --include=*.sh --include=*.ps1 --include=*.cmd --include=*.md "$OLDRE" . 2>/dev/null | grep -v 'CHANGELOG\|THIRD_PARTY\|target/\|Cargo.lock' || true)
[[ -z $LEFT ]] || { echo "warning: the old version $CUR is still mentioned:"; echo "$LEFT"; }
git --no-pager diff --stat --color="$GIT_COLOR" | sed "s/^ */$IND/"
ui_step "Pushing and tagging $TAG"
# no question here: CI and Security audit were already checked green above, and --dry-run stops before this point

# last look before publishing: if origin/main moved while this ran (a merge on GitHub, another laptop), undo the version bump and say so,
# instead of leaving a half-made release behind
undo_bump() { git reset -q --hard "$LOCAL"; die "$1 The version change was undone (nothing is lost). Run: git pull --ff-only   and then this script again."; }
git fetch --quiet origin || undo_bump "cannot reach GitHub."
[[ $(git rev-parse origin/main) == "$LOCAL" ]] || undo_bump "origin/main moved while the release was being prepared."
git add -A && git commit -q -m "Release $NEW"
git push -q origin main || undo_bump "GitHub refused the push (origin/main changed)."
STAGE=pushed
REL=$(git rev-parse HEAD)
# the release commit only changes the version (and the CHANGELOG heading); the commit before it was just tested green. Waiting
# for CI a second time on it adds a quarter of an hour and tests nothing new, so tag right away. If it touched anything else,
# wait as before. CI still runs on it, and the Release workflow runs the unit tests on every platform before publishing.
OTHER=$(git diff --name-only "$LOCAL" "$REL" | grep -vxE 'CHANGELOG\.md|Cargo\.toml|Cargo\.lock|install\.sh|install\.ps1|README\.md' || true)
if [[ -z $OTHER ]]; then ui_ok "pushed ${C_Y}${REL:0:7}${C_0} (version change only; ${LOCAL:0:7} was green)"
else ui_warn "pushed ${REL:0:7}; it changes more than the version ($(tr '\n' ' ' <<<"$OTHER")), so waiting for CI on it"; wait_ci "$REL"; fi
git tag "$TAG" && git push -q origin "$TAG"
ui_ok "tagged ${C_M}$TAG${C_0}"
ui_step "Publishing $TAG"
wait_release "$REL"
ui_done "$TAG is released"
ui_line "Linux     curl -fsSL https://github.com/infrahomeserver-max/kempt/releases/latest/download/install.sh | bash"
ui_line "Windows   irm https://github.com/infrahomeserver-max/kempt/releases/latest/download/install.ps1 | iex"
