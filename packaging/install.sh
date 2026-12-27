#!/usr/bin/env bash
# Kempt: one-line install, upgrade or clean reinstall of the newest release.
# Works on Debian/Ubuntu (installs the .deb), other Linux (Fedora, RHEL, Arch, openSUSE, ...) and macOS (installs for you, no sudo).
#
#   curl -fsSL https://github.com/infrahomeserver-max/kempt/releases/latest/download/install.sh | bash
#   curl -fsSL https://github.com/infrahomeserver-max/kempt/releases/latest/download/install.sh | bash -s -- --purge
#
#   --purge | --fresh   also delete your Kempt data (settings, notes, calendar, checklist, notes key): a first-run clean install
#   --version vX.Y.Z    install that release instead of the newest
#   --repo OWNER/REPO   use another GitHub repository
#   --archive           use the .tar.gz release even on Debian/Ubuntu (installs under ~/.local, no sudo)
#   --deb               use the .deb package (Debian/Ubuntu only; the default there)
#   --system            (archive install) install for everyone under /usr/local (asks for sudo)
#   --prefix DIR        (archive install) install under DIR
#   --no-desktop        (archive install) no menu entry / app bundle
#   --with-tools        (archive install) also install the optional formatters (HTML/CSS/JS/YAML/MD, Python, SQL, shell, C/Java)
#   -h, --help          this text
#
# Needs: bash, curl, tar, awk and one of sha256sum / shasum / openssl. The .deb path also needs dpkg, apt-get and sudo (or root).
# The download is checked against the release's SHA256SUMS, test-unpacked, and the new program is started once (--version)
# before anything on your computer is changed. KEMPT_LIMIT_RATE=500k slows the download (to watch the progress bar).
# To read this script first:  curl -fsSLO <URL>/install.sh ; less install.sh ; bash install.sh
#
# Safety: runs only when the whole file has arrived (everything is inside main, called on the last line), uses HTTPS only,
# installs over the old version in place (a failed install never leaves you without Kempt) and never kills a running Kempt.

# --- plain-sh part: this must stay POSIX, because `| sh` on Debian/Ubuntu is dash, which cannot run the rest -----------
if [ -z "${BASH_VERSION:-}" ]; then
  if [ -f "$0" ] && command -v bash >/dev/null 2>&1; then exec bash "$0" "$@"; fi
  echo "This installer needs bash. Run it like this instead:" >&2
  echo "  curl -fsSL https://github.com/infrahomeserver-max/kempt/releases/latest/download/install.sh | bash" >&2
  exit 1
fi

set -euo pipefail
main() {

REPO="${KEMPT_REPO:-infrahomeserver-max/kempt}"; TAG=""; PURGE=0; FORCE=""; PASS=()
while [ $# -gt 0 ]; do
  case "$1" in
    --purge|--fresh) PURGE=1 ;;
    --version) TAG="${2:?--version needs a tag such as v0.2.0}"; shift ;;
    --repo) REPO="${2:?--repo needs owner/repo}"; shift ;;
    --archive) FORCE=archive ;;
    --deb) FORCE=deb ;;
    --system|--no-desktop|--with-tools|--build) PASS+=("$1") ;;
    --prefix) PASS+=("--prefix" "${2:?--prefix needs a directory}"); shift ;;
    -h|--help) sed -n '2,26p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    -y|--yes) ;;   # accepted for compatibility: the installer never asks questions
    *) echo "unknown option: $1 (try --help)" >&2; exit 2 ;;
  esac
  shift
done

# HTTPS only (also for redirects), TLS 1.2+. The test hook KEMPT_BASE_URL may point at a plain http test server.
case "${KEMPT_BASE_URL:-https://}" in https://*) curl() { command curl --proto '=https' --tlsv1.2 "$@"; } ;; esac

TTY=0; [ -t 2 ] && TTY=1
if [ "$TTY" = 1 ]; then B=$'\033[1;34m'; E=$'\033[1;31m'; Z=$'\033[0m'; else B=""; E=""; Z=""; fi
say() { printf '%s==>%s %s\n' "$B" "$Z" "$*" >&2; }
die() { printf '%serror:%s %s\n' "$E" "$Z" "$*" >&2; exit 1; }
STEP=0; TOTAL=5
step() { STEP=$((STEP + 1)); printf '%s==> [%d/%d]%s %s\n' "$B" "$STEP" "$TOTAL" "$Z" "$*" >&2; }

CURL_PID=""; TMP=""
cursor_on() { if [ "$TTY" = 1 ]; then printf '\033[?25h' >&2; fi; }
cleanup() { cursor_on; if [ -n "$TMP" ]; then rm -rf "$TMP"; fi; return 0; }
on_signal() { if [ -n "$CURL_PID" ]; then kill "$CURL_PID" 2>/dev/null || true; fi; cursor_on; printf '\n' >&2; cleanup; exit 130; }
trap cleanup EXIT; trap on_signal INT TERM

# ---- progress bar --------------------------------------------------------------------------------------
UTF=0; case "${LC_ALL:-${LC_CTYPE:-${LANG:-}}}" in *UTF-8*|*utf-8*|*UTF8*|*utf8*) UTF=1 ;; esac
human() { awk -v b="$1" 'BEGIN{ if (b>=1073741824) printf "%.1f GB", b/1073741824; else if (b>=1048576) printf "%.1f MB", b/1048576; else if (b>=1024) printf "%.0f KB", b/1024; else printf "%d B", b }'; }
mmss() { awk -v s="$1" 'BEGIN{ s=int(s); printf "%d:%02d", s/60, s%60 }'; }
bar() {  # bar PERCENT*100 WIDTH  ->  █████▍░░░░  (sub-cell precision, eighths)
  local p="$1" w="$2" units full part i out=""
  units=$(( p * w * 8 / 10000 )); full=$(( units / 8 )); part=$(( units % 8 ))
  [ "$full" -gt "$w" ] && full="$w" && part=0
  if [ "$UTF" = 1 ]; then
    local partial=( "" "▏" "▎" "▍" "▌" "▋" "▊" "▉" ) fill="█" rest="░"
    for ((i = 0; i < full; i++)); do out+="$fill"; done
    local used="$full"; if [ "$part" -gt 0 ] && [ "$full" -lt "$w" ]; then out+="${partial[$part]}"; used=$((full + 1)); fi
    for ((i = used; i < w; i++)); do out+="$rest"; done
  else
    for ((i = 0; i < full; i++)); do out+="#"; done
    for ((i = full; i < w; i++)); do out+="-"; done
  fi
  printf '%s' "$out"
}
# portable: bash 3.2 and BSD tools (macOS) have no EPOCHREALTIME, `date +%N` or `stat -c`
now() {
  if [ -n "${EPOCHREALTIME:-}" ]; then echo "${EPOCHREALTIME/,/.}"
  elif command -v perl >/dev/null 2>&1; then perl -MTime::HiRes=time -e 'printf "%.3f\n", time'
  else date +%s; fi
}
fsize() { stat -c %s "$1" 2>/dev/null || stat -f %z "$1" 2>/dev/null || echo 0; }
# sha_of FILE -> the SHA-256 as 64 hex digits (sha256sum on Linux, shasum on macOS, openssl as the last resort)
sha_of() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then shasum -a 256 "$1" | awk '{print $1}'
  else openssl dgst -sha256 -r "$1" | awk '{print $1}'; fi
}

# download URL OUTFILE LABEL
download() {
  local url="$1" out="$2" label="$3" total=0 limit=() rc=0 start last size=0 spd=0 pct tick=0
  [ -n "${KEMPT_LIMIT_RATE:-}" ] && limit=(--limit-rate "$KEMPT_LIMIT_RATE")
  total="$(curl -fsSLI "$url" 2>/dev/null | tr -d '\r' | awk 'tolower($1)=="content-length:"{v=$2} END{print v+0}')" || total=0
  [ -z "$total" ] && total=0
  if [ "$total" -gt 0 ]; then step "Downloading $label ($(human "$total"))"; else step "Downloading $label"; fi
  if [ "$TTY" != 1 ]; then
    curl -fL --retry 3 -sS ${limit[@]+"${limit[@]}"} -o "$out" "$url" || { echo "Download failed. Check your connection and try again." >&2; return 1; }
    echo "Downloaded $(human "$(fsize "$out")")" >&2; return 0
  fi
  local cols w; cols="$(tput cols 2>/dev/null || echo 80)"; case "$cols" in ''|*[!0-9]*) cols=80 ;; esac
  w=$(( cols - 60 )); [ "$w" -lt 16 ] && w=16; [ "$w" -gt 60 ] && w=60
  printf '\033[?25l' >&2
  curl -fL --retry 3 -sS ${limit[@]+"${limit[@]}"} -o "$out" "$url" & CURL_PID=$!
  start="$(now)"; last="$start"; local prev=0 spin='|/-'$'\\' now_t
  while kill -0 "$CURL_PID" 2>/dev/null; do
    sleep 0.1
    size="$(fsize "$out")"; now_t="$(now)"
    spd="$(awk -v o="$spd" -v s="$size" -v p="$prev" -v n="$now_t" -v l="$last" 'BEGIN{ dt=n-l; if (dt<=0) dt=0.001; d=s-p; if (d<0) d=0; r=d/dt; if (o==0) o=r; printf "%.0f", 0.85*o+0.15*r }')"
    prev="$size"; last="$now_t"; tick=$((tick + 1))
    if [ "$total" -gt 0 ]; then
      pct=$(( size * 10000 / total )); [ "$pct" -gt 10000 ] && pct=10000
      local eta="--:--"; [ "$spd" -gt 0 ] && eta="$(mmss "$(awk -v t="$total" -v s="$size" -v v="$spd" 'BEGIN{ x=(t-s)/v; if (x<0) x=0; printf "%d", x }')")"
      printf '\r%s  %3d%%  %s / %s  %s/s  ETA %s\033[K' "$(bar "$pct" "$w")" $(( pct / 100 )) "$(human "$size")" "$(human "$total")" "$(human "$spd")" "$eta" >&2
    else
      printf '\r%s  %s  %s/s\033[K' "${spin:$((tick % 4)):1}" "$(human "$size")" "$(human "$spd")" >&2
    fi
  done
  wait "$CURL_PID" || rc=$?; CURL_PID=""
  if [ "$rc" -ne 0 ]; then printf '\033[?25h\n' >&2; echo "Download failed. Check your connection and try again." >&2; return 1; fi
  size="$(fsize "$out")"; local secs; secs="$(awk -v n="$(now)" -v s="$start" 'BEGIN{ d=n-s; if (d<0.05) d=0.05; printf "%.1f", d }')"
  local avg; avg="$(awk -v z="$size" -v d="$secs" 'BEGIN{ printf "%.0f", z/d }')"
  printf '\r%s  100%%  %s in %ss  (%s/s)\033[K\n\033[?25h' "$(bar 10000 "$w")" "$(human "$size")" "$secs" "$(human "$avg")" >&2
}

# ---- waiting feedback ----------------------------------------------------------------------------------
# waitrun LABEL OUTFILE curl-args...   runs curl (output goes to OUTFILE) and, on a terminal, shows a live "Contacting GitHub  12s" line,
# so a slow connection or DNS never looks like a hang. Every request has a time limit, so it ends with an error instead of waiting forever.
waitrun() {
  local label="$1" out="$2" rc=0 t0 t k=0 hint spin='|/-'$'\\'; shift 2
  if [ "$TTY" != 1 ]; then
    curl --connect-timeout 20 --max-time 120 --retry 2 "$@" > "$out" 2>/dev/null || return $?
    return 0
  fi
  curl --connect-timeout 20 --max-time 120 --retry 2 "$@" > "$out" 2>/dev/null & CURL_PID=$!
  t0=$SECONDS; printf '\033[?25l' >&2
  while kill -0 "$CURL_PID" 2>/dev/null; do
    sleep 0.2; k=$((k + 1)); t=$((SECONDS - t0)); hint=""
    if [ "$t" -ge 8 ]; then hint="   slow connection or name lookup; Ctrl+C cancels"; fi
    printf '\r%s  %s  %ss%s\033[K' "${spin:$((k % 4)):1}" "$label" "$t" "$hint" >&2
  done
  wait "$CURL_PID" || rc=$?; CURL_PID=""
  printf '\r\033[K\033[?25h' >&2
  return "$rc"
}
reach_hint() { [ "$1" = 28 ] && echo "timed out talking to GitHub (slow network or DNS). Try again, or download the .deb from the release page." || echo "$2"; }

# ---- 1. which system is this, and which package fits ----------------------------------------------------------
# (KEMPT_FAKE_OS / KEMPT_FAKE_ARCH exist so this detection can be tested for other systems)
OS="${KEMPT_FAKE_OS:-$(uname -s 2>/dev/null || echo unknown)}"
M="${KEMPT_FAKE_ARCH:-$(uname -m 2>/dev/null || echo unknown)}"
case "$M" in x86_64|amd64) M=x86_64 ;; aarch64|arm64) M=arm64 ;; esac
if [ "$OS" = Darwin ] && [ -z "${KEMPT_FAKE_ARCH:-}" ] && [ "$(sysctl -n sw.optional.arm64 2>/dev/null || echo 0)" = 1 ]; then M=arm64; fi   # a terminal running under Rosetta still gets the native build
case "$OS" in
  Linux|Darwin) ;;
  MINGW*|MSYS*|CYGWIN*) die "this is the Linux and macOS installer. On Windows run in PowerShell:  irm https://github.com/$REPO/releases/latest/download/install.ps1 | iex" ;;
  *) die "unsupported system '$OS' (Kempt supports Linux, macOS and Windows)" ;;
esac
case "$M" in x86_64|arm64) ;; *) die "unsupported CPU '$M' (Kempt provides x86_64 and arm64/aarch64 builds)" ;; esac

HAVE_DEB=0
if [ "$OS" = Linux ] && command -v dpkg >/dev/null 2>&1 && command -v dpkg-deb >/dev/null 2>&1 && command -v apt-get >/dev/null 2>&1; then HAVE_DEB=1; fi
case "$FORCE" in
  deb) [ "$HAVE_DEB" = 1 ] || die "--deb needs Debian or Ubuntu (dpkg and apt-get). Leave it out and Kempt installs under ~/.local instead."; METHOD=deb ;;
  archive) METHOD=archive ;;
  *) if [ "$HAVE_DEB" = 1 ]; then METHOD=deb; else METHOD=archive; fi ;;
esac
# older copies of Kempt (Update now) say --prefix /usr for a copy that came from the .deb; that is the .deb, so there is nothing to ask for
if [ "$METHOD" = deb ] && [ -z "$FORCE" ] && [ "${#PASS[@]}" -eq 2 ] && [ "${PASS[0]}" = --prefix ] && [ "${PASS[1]}" = /usr ]; then PASS=(); fi
if [ "$METHOD" = deb ] && [ "${#PASS[@]}" -gt 0 ]; then die "${PASS[*]} only applies to the archive install; add --archive"; fi

# ---- 2. preflight: everything this path needs, checked before anything is downloaded ---------------------------------
missing=""
for c in curl tar awk; do command -v "$c" >/dev/null 2>&1 || missing="$missing $c"; done
if ! command -v sha256sum >/dev/null 2>&1 && ! command -v shasum >/dev/null 2>&1 && ! command -v openssl >/dev/null 2>&1; then missing="$missing sha256sum(or:shasum,openssl)"; fi
if [ "$METHOD" = deb ]; then for c in dpkg dpkg-deb apt-get; do command -v "$c" >/dev/null 2>&1 || missing="$missing $c"; done; fi
[ -z "$missing" ] || die "missing on this computer:$missing. Install them with your package manager and run this again."
SUDO=""
if [ "$METHOD" = deb ]; then
  if [ "$(id -u)" -ne 0 ]; then command -v sudo >/dev/null 2>&1 || die "run as root, or install sudo"; SUDO="sudo"; fi
fi
if [ -n "${SUDO_USER:-}" ] && [ "$SUDO_USER" != root ] && command -v getent >/dev/null 2>&1; then UHOME="$(getent passwd "$SUDO_USER" | cut -d: -f6)"; else UHOME="${HOME:-}"; fi
[ -n "$UHOME" ] || die "HOME is not set"

# ---- 3. package name -------------------------------------------------------------------------------------------------
if [ "$METHOD" = deb ]; then
  ARCH="$(dpkg --print-architecture)"
  case "$ARCH" in amd64|arm64) ;; *) die "unsupported CPU architecture '$ARCH' (the .deb is built for amd64 and arm64; try --archive)" ;; esac
  LABEL="$ARCH"
else
  if [ "$OS" = Darwin ]; then PLATN="macos-$M"; else PLATN="linux-$([ "$M" = x86_64 ] && echo x86_64 || echo aarch64)"; fi
  LABEL="$PLATN"
fi

# ---- 4. version: the redirect of /releases/latest names the newest published tag (no API, no token) ------------------
BASE="${KEMPT_BASE_URL:-}"      # test hook: a URL that serves the release files
if [ -z "$BASE" ]; then
  if [ -z "$TAG" ]; then
    LT="$(mktemp)"; rc=0
    waitrun "Contacting GitHub" "$LT" -fsSIL -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest" || rc=$?
    url="$(cat "$LT")"; rm -f "$LT"
    [ "$rc" -eq 0 ] || die "$(reach_hint "$rc" "cannot reach github.com/$REPO")"
    TAG="${url##*/}"
    case "$TAG" in v[0-9]*) ;; *) die "$REPO has no published release yet" ;; esac
  fi
  BASE="https://github.com/$REPO/releases/download/$TAG"
fi
VER="${TAG#v}"; [ -n "$VER" ] || die "no version given (use --version vX.Y.Z together with KEMPT_BASE_URL)"
case "$VER" in *[!0-9A-Za-z.+~-]*|"") die "'$VER' is not a version number" ;; esac
if [ "$METHOD" = deb ]; then PKG="kempt_${VER}-1_${ARCH}.deb"; else PKG="kempt-${VER}-${PLATN}.tar.gz"; DIRN="kempt-${VER}-${PLATN}"; fi
if [ "$METHOD" = deb ]; then TOTAL=5; else TOTAL=4; fi
step "Found Kempt $VER for $LABEL"

# ---- 5. download -----------------------------------------------------------------------------------------------------
TMP="$(mktemp -d)"
rc=0; waitrun "Checking the release" "$TMP/SHA256SUMS" -fsSL "$BASE/SHA256SUMS" || rc=$?
[ "$rc" -eq 0 ] || die "$(reach_hint "$rc" "release ${TAG:-$VER} not found (no SHA256SUMS at $BASE)")"
rc=0; waitrun "Checking the package" /dev/null -fsSIL -o /dev/null "$BASE/$PKG" || rc=$?
[ "$rc" -eq 0 ] || die "$(reach_hint "$rc" "release ${TAG:-$VER} has no $PKG (no package for this system?)")"
download "$BASE/$PKG" "$TMP/$PKG" "$PKG" || exit 1

# ---- 6. verify before anything is installed --------------------------------------------------------------------------
step "Checking the download against the published checksum"
WANT="$(awk -v f="$PKG" '$2==f || $2=="*" f {print $1}' "$TMP/SHA256SUMS")"
case "$WANT" in *[!0-9a-f]*|"") die "$PKG is not listed in SHA256SUMS; nothing was installed" ;; esac
[ "${#WANT}" -eq 64 ] || die "$PKG is not listed (once) in SHA256SUMS; nothing was installed"
[ "$(sha_of "$TMP/$PKG")" = "$WANT" ] || die "checksum mismatch for $PKG; nothing was installed"

RUNNING=0; pgrep -x kempt >/dev/null 2>&1 && RUNNING=1
purge_data() {
  if [ "$RUNNING" -eq 1 ]; then pkill -x kempt 2>/dev/null || true; RUNNING=0; fi   # a clean start was asked for: stop it so it cannot write its settings back
  local d
  for d in "${XDG_CONFIG_HOME:-$UHOME/.config}/kempt" "$UHOME/.config/kempt" "$UHOME/.config/autostart/kempt.desktop" "$UHOME/Library/Application Support/kempt"; do
    if [ -e "$d" ]; then say "Removing $d"; rm -rf "$d"; fi
  done
}

if [ "$METHOD" = deb ]; then
  dpkg-deb --fsys-tarfile "$TMP/$PKG" | tar -t >/dev/null || die "$PKG is truncated or corrupt; nothing was installed"
  dpkg-deb -I "$TMP/$PKG" >/dev/null || die "$PKG has no valid control data; nothing was installed"
  step "Installing the package"
  [ "$PURGE" -eq 1 ] && purge_data
  # ask for the password first, on a clean line, so the progress line below never hides the question
  if [ -n "$SUDO" ]; then say "Your password is needed once to install the package (nothing is shown while you type it)"; $SUDO -v || die "no administrator rights; nothing was installed"; fi
  # installs over the old version in place: if it fails, the old version is still there
  $SUDO apt-get install -y --reinstall --allow-downgrades "$TMP/$PKG" > "$TMP/apt.log" 2>&1 & CURL_PID=$!
  t0=$SECONDS; k=0; spin='|/-'$'\\'
  while kill -0 "$CURL_PID" 2>/dev/null; do
    if [ "$TTY" = 1 ]; then k=$((k + 1)); printf '\r%s  installing (menu entry, icon, program)  %ss\033[K' "${spin:$((k % 4)):1}" $((SECONDS - t0)) >&2; fi
    sleep 0.2
  done
  rc=0; wait "$CURL_PID" || rc=$?; CURL_PID=""
  if [ "$TTY" = 1 ]; then printf '\r\033[K' >&2; fi
  if [ "$rc" -ne 0 ]; then tail -n 8 "$TMP/apt.log" >&2; die "apt could not install $PKG; your previous version (if any) was left as it was"; fi
  step "Done. $(kempt --version 2>/dev/null || echo "Kempt $VER") is installed. Start it with:  kempt gui"
else
  # the archive holds one folder with the program and the full installer; list it first so nothing can land outside the temp folder
  tar -tzf "$TMP/$PKG" > "$TMP/list.txt" 2>/dev/null || die "$PKG is truncated or corrupt; nothing was installed"
  if grep -Eq '(^/|(^|/)\.\.(/|$))' "$TMP/list.txt" || grep -qv "^$DIRN/" "$TMP/list.txt"; then die "$PKG has unexpected paths; nothing was installed"; fi
  mkdir "$TMP/x"; tar -xzf "$TMP/$PKG" -C "$TMP/x" || die "$PKG could not be unpacked; nothing was installed"
  D="$TMP/x/$DIRN"
  [ -f "$D/install.sh" ] && [ -f "$D/kempt" ] || die "$PKG does not contain the program and its installer; nothing was installed"
  chmod +x "$D/kempt" "$D/install.sh"
  # start the new program once: this is what tells us it runs on THIS computer (for example, the C library is new enough)
  if [ -z "${KEMPT_SKIP_RUN_CHECK:-}" ]; then
    got="$("$D/kempt" --version 2>&1 | head -n 3)" || true
    case "$got" in *"$VER"*) ;; *) die "the downloaded program does not start on this computer (${got:-no output}). On an older system build it from source: https://github.com/$REPO#25-build-from-source; nothing was installed" ;; esac
  fi
  WHERE="under ~/.local, no sudo"
  if [ "$(id -u)" -eq 0 ]; then WHERE="for everyone under /usr/local (you are root)"; fi
  prev=""; for a in ${PASS[@]+"${PASS[@]}"}; do case "$a" in --system) WHERE="for everyone under /usr/local" ;; esac; [ "$prev" = --prefix ] && WHERE="under $a"; prev="$a"; done
  step "Installing $WHERE"
  [ "$PURGE" -eq 1 ] && purge_data
  # the bundled installer detects the system, writes a manifest and a kempt-uninstall command, and says what to add to PATH if needed
  bash "$D/install.sh" ${PASS[@]+"${PASS[@]}"} < /dev/null || die "the installer failed; see the messages above"
  if [ "$RUNNING" -eq 1 ]; then say "Kempt is still running the old version: quit it (Settings > About > Quit Kempt) and start it again."; fi
fi
}

main "$@"
