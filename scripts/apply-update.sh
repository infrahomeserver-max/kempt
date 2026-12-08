#!/usr/bin/env bash
# Apply one kempt-updateN.tar.gz safely: check, apply, build, test, audit, commit, push.
#
#   scripts/apply-update.sh                       # the newest ~/Downloads/kempt-update*.tar.gz
#   scripts/apply-update.sh ~/Downloads/kempt-update20.tar.gz
#   scripts/apply-update.sh --no-push             # stop after the commit
#
# It never leaves you half-way: it refuses to start in the middle of a rebase or merge, with uncommitted work, or off main;
# it brings this clone up to date with GitHub BEFORE applying; nothing is committed if the build or the tests fail;
# and if GitHub refuses the push it puts the commit on top of GitHub's (or, on a conflict, undoes that and says what to do).
set -euo pipefail
PUSH=1; PKG=""
for a in "$@"; do
  case "$a" in
    --no-push) PUSH=0 ;; -h|--help) sed -n 2,10p "$0"; exit 0 ;;
    -*) echo "unknown option: $a (try --help)" >&2; exit 2 ;;
    *) PKG="$a" ;;
  esac
done
cd "$(git rev-parse --show-toplevel)"
die() { echo "error: $*" >&2; exit 1; }
say() { echo "==> $*"; }
G=$(git rev-parse --git-dir)

# ---- the state must be clean before anything is touched ----
[[ -d $G/rebase-merge || -d $G/rebase-apply ]] && die "a rebase is still in progress. Finish it (git status says how) or undo it: git rebase --abort"
[[ -f $G/MERGE_HEAD ]] && die "a merge is still in progress. Finish it or undo it: git merge --abort"
[[ -f $G/CHERRY_PICK_HEAD ]] && die "a cherry-pick is still in progress. Finish it or undo it: git cherry-pick --abort"
BR=$(git symbolic-ref -q --short HEAD || true)
[[ $BR == main ]] || die "you are ${BR:+on '$BR'}${BR:-not on any branch (detached)}. Run: git switch main"
git diff --quiet && git diff --cached --quiet || die "you have uncommitted changes. Commit or stash them first:
$(git status --short)"
UNTR=$(git ls-files --others --exclude-standard)
[[ -z $UNTR ]] || die "there are untracked files (a left-over update folder?). Remove or add them first:
$UNTR"

# ---- the package: the newest download unless one is named (downloads may be called 'kempt-update20 (1).tar.gz') ----
if [[ -z $PKG ]]; then
  PKG=$(ls -t "$HOME"/Downloads/kempt-update*.tar.gz 2>/dev/null | head -1 || true)
  [[ -n $PKG ]] || die "no kempt-update*.tar.gz in ~/Downloads. Name the file: scripts/apply-update.sh <file>"
fi
[[ -f $PKG ]] || die "not found: $PKG"
TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT
tar -xzf "$PKG" -C "$TMP" || die "cannot unpack $PKG (is the download complete?)"
AP=$(find "$TMP" -maxdepth 2 -name apply.py | head -1); [[ -n $AP ]] || die "$PKG has no apply.py"
NAME=$(basename "$(dirname "$AP")")
say "package: $NAME  ($PKG, $(date -r "$PKG" '+%d %b %H:%M'))"
if git log --format=%B -n 200 | grep -q "^Applied: $NAME\$"; then die "$NAME was already applied (see git log). Nothing was changed."; fi

# ---- up to date with GitHub first, so the push cannot be refused later ----
git fetch --quiet origin || die "cannot reach GitHub (network or login?)"
L=$(git rev-parse HEAD); R=$(git rev-parse origin/main)
if [[ $L != "$R" ]]; then
  if git merge-base --is-ancestor "$L" "$R"; then say "GitHub has newer commits (for example a release); updating first"; git merge --ff-only --quiet origin/main
  elif git merge-base --is-ancestor "$R" "$L"; then say "note: you have $(git rev-list --count "$R..$L") commit(s) not pushed yet; they are pushed with this one"
  else die "this clone and GitHub have both changed. Run: git pull --rebase   (then this again)"; fi
fi
START=$(git rev-parse HEAD)
undo() { git reset -q --hard "$START"; git clean -qfd; die "$1 Everything was put back as it was (nothing committed)."; }

# ---- apply, build, test ----
python3 "$AP" || undo "apply.py stopped."
python3 scripts/check-changelog.py || undo "CHANGELOG.md is out of order after applying (see above)."
say "building"; if ! cargo build --release 2>&1 | tail -3; then undo "the build failed (output above)."; fi
say "testing"; LOG=$(mktemp); if ! cargo test --release >"$LOG" 2>&1; then grep -E "FAILED|panicked|error" "$LOG" | head -20; undo "tests failed."; fi
grep -E "^test result" "$LOG" | tail -1
if command -v cargo-audit >/dev/null; then
  say "checking dependencies (cargo audit)"
  if ! cargo audit -q >"$LOG" 2>&1; then grep -E "^(Crate|Version|Title|Solution):" "$LOG" | head -24
    echo "    The Security audit on GitHub will fail the same way. Usually: cargo update -p <crate>, then commit Cargo.lock."
    read -r -p "==> Commit anyway? [y/N] " r; [[ $r == y || $r == Y ]] || undo "stopped at the audit."
  fi
else echo "    (tip: cargo install cargo-audit --locked   finds Security-audit problems here, before GitHub does)"; fi

# ---- commit and push ----
MSG=$(python3 - "$AP" <<'PY'
import ast, sys
doc = ast.get_docstring(ast.parse(open(sys.argv[1]).read())) or ""
first = " ".join((doc.split(":", 1)[1] if ":" in doc.split("\n")[0] else doc).split())
first = first.split(". ")[0].rstrip(".")  # the first sentence
print(first if len(first) <= 72 else first[:72].rsplit(" ", 1)[0])
PY
)
[[ -n $MSG ]] || MSG="$NAME"
git add -A && git commit -q -m "$MSG" -m "Applied: $NAME"
C=$(git rev-parse HEAD)
fix_changelog() { # $1 = our commit
  python3 - "$1" <<'PY'
import subprocess, sys
c = sys.argv[1]
git = lambda *a: subprocess.check_output(["git", *a], text=True)
theirs = git("show", "origin/main:CHANGELOG.md")
diff = git("diff", "-U0", f"{c}~1", c, "--", "CHANGELOG.md").splitlines()
if any(l.startswith("-") and not l.startswith("---") for l in diff): sys.exit(1)   # we removed lines: leave it to a person
add = [l[1:] for l in diff if l.startswith("+") and not l.startswith("+++")]
h = "## [Unreleased]\n"
if h not in theirs or not add: sys.exit(1)
block = "\n".join(add).strip("\n")
i = theirs.index(h) + len(h)
out = theirs[:i] + "\n" + block + "\n" + theirs[i:]
j = out.index(h) + len(h); k = out.find("\n## [", j)
if block not in out[j:k if k >= 0 else len(out)]: sys.exit(1)
open("CHANGELOG.md", "w", encoding="utf-8").write(out)
PY
}
say "committed $(git rev-parse --short HEAD): $MSG"
(( PUSH )) || { say "not pushed (--no-push). Push with: git push"; exit 0; }
if ! git push -q origin main; then
  say "GitHub refused the push; putting this commit on top of GitHub's"
  git fetch --quiet origin
  if ! git rebase -q origin/main 2>/dev/null; then
    # the usual clash: a release rewrote CHANGELOG.md. Take GitHub's file and put this update's new lines back under [Unreleased].
    if [[ $(git diff --name-only --diff-filter=U) == CHANGELOG.md ]] && fix_changelog "$C"; then
      git add CHANGELOG.md && GIT_EDITOR=true git rebase --continue >/dev/null && say "CHANGELOG.md clashed with GitHub's; merged it (this update's lines are under [Unreleased])"
    fi
  fi
  if [[ -d $G/rebase-merge || -d $G/rebase-apply ]]; then
    git rebase --abort
    die "that needs a hand merge. Your commit is safe on main (not pushed). Run: git pull --rebase   fix the file it names, git add it, git rebase --continue, git push"
  fi
  # even without a clash git can slide the new lines under the just-released version: rebuild the file the sure way
  if ! git diff --quiet "$C~1" "$C" -- CHANGELOG.md; then
    fix_changelog "$C" || { git reset -q --hard "$C"; die "could not place this update's CHANGELOG lines under [Unreleased]. Your commit is safe on main (not pushed). Run: git pull --rebase, check CHANGELOG.md, git push"; }
    git diff --quiet -- CHANGELOG.md || git commit -q --amend --no-edit -a
  fi
  git push -q origin main || die "the push failed again. Your commit is safe on main. Run: git push"
fi
H=$(git rev-parse HEAD); say "pushed ${H:0:7}"
R=$(git remote get-url origin 2>/dev/null | sed -E 's#\.git$##; s#^.*[:/]([^/:]+/[^/:]+)$#\1#')
echo "    CI status:  gh run list -R $R --commit $H"
echo "    when green: scripts/release.sh"
