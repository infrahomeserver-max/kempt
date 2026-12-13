# Shared by apply-update.sh and release.sh: numbered steps, live progress bars, aligned results.
# Sourced, not run. Colours and live bars only on a terminal (NO_COLOR=1 turns the colours off); in a pipe or a log it prints plain lines.
# A percentage is shown only when it is a real count (crates compiled, CI jobs finished). Otherwise the bar just moves and says so.
if [[ -t 1 ]]; then TTY=1; else TTY=0; fi
if (( TTY )) && [[ -z ${NO_COLOR:-} ]]; then
  C_B=$'\e[1m'; C_D=$'\e[2m'; C_G=$'\e[32m'; C_Y=$'\e[33m'; C_R=$'\e[31m'; C_C=$'\e[36m'; C_E=$'\e[90m'; C_0=$'\e[0m'
else C_B=""; C_D=""; C_G=""; C_Y=""; C_R=""; C_C=""; C_E=""; C_0=""; fi
IND="         "   # results sit under the step title: "  [2/5]  Title"
UI_TOTAL=1; UI_N=0; UI_T0=$SECONDS; UI_LOG=""
TIMES_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/kempt-scripts"; mkdir -p "$TIMES_DIR" 2>/dev/null || true

ui_bar() { # ui_bar PERCENT [WIDTH] [COLOUR]: two-tone, the filled part bright, the rest grey
  local p=$1 w=${2:-28} col=${3:-$C_C} f i a="" b=""; (( p > 100 )) && p=100; f=$(( p * w / 100 ))
  for (( i = 0; i < f; i++ )); do a+="█"; done; for (( ; i < w; i++ )); do b+="░"; done
  printf '%s%s%s%s%s%s' "$col" "$a" "$C_0" "$C_E" "$b" "$C_0"
}
ui_marquee() { # ui_marquee TICK [WIDTH]: a block moving along the bar, for work whose size is not known
  local t=$1 w=${2:-28} k=6 i pre="" blk="" post="" pos; pos=$(( t % (2 * (w - k)) )); (( pos > w - k )) && pos=$(( 2 * (w - k) - pos ))
  for (( i = 0; i < w; i++ )); do if (( i < pos )); then pre+="░"; elif (( i < pos + k )); then blk+="█"; else post+="░"; fi; done
  printf '%s%s%s%s%s%s%s%s%s' "$C_E" "$pre" "$C_0" "$C_C" "$blk" "$C_0" "$C_E" "$post" "$C_0"
}
ui_dur() { local s=$1; if (( s >= 3600 )); then printf '%dh %02dm' $(( s / 3600 )) $(( s % 3600 / 60 )); elif (( s >= 60 )); then printf '%dm %02ds' $(( s / 60 )) $(( s % 60 )); else printf '%ds' "$s"; fi; }

ui_head() { # ui_head "Title" "what it does"
  printf '\n  %s%s%s' "$C_B" "$1" "$C_0"; [[ -n ${2:-} ]] && printf '  %s·  %s%s' "$C_E" "$2" "$C_0"; printf '\n  %s' "$C_E"
  local i; for (( i = 0; i < 66; i++ )); do printf '─'; done; printf '%s\n' "$C_0"
}
ui_total() { UI_TOTAL=$1; UI_N=0; }
ui_step() { UI_N=$(( UI_N + 1 )); printf '\n  %s[%d/%d]%s  %s%s%s\n' "$C_C" "$UI_N" "$UI_TOTAL" "$C_0" "$C_B" "$1" "$C_0"; }
ui_ok() { printf '%s%s✔%s %s\n' "$IND" "$C_G" "$C_0" "$*"; }
ui_info() { printf '%s%s•%s %s\n' "$IND" "$C_E" "$C_0" "$*"; }
ui_warn() { printf '%s%s!%s %s\n' "$IND" "$C_Y" "$C_0" "$*"; }
ui_line() { printf '%s%s\n' "$IND" "$*"; }
ui_done() { # the last line: a full bar, what happened, how long it all took
  printf '\n%s%s  %s100%%%s  %s✔ %s%s  %s(%s)%s\n' "$IND" "$(ui_bar 100 28 "$C_G")" "$C_B" "$C_0" "$C_G" "$*" "$C_0" "$C_E" "$(ui_dur $(( SECONDS - UI_T0 )))" "$C_0"
}
say() { ui_info "$*"; }
die() { printf '\n%s%s✖ %s%s\n' "$IND" "$C_R" "$*" "$C_0" >&2; exit 1; }

# ui_live LABEL PERCENT DETAIL ELAPSED_SECONDS TICK   one progress line. PERCENT empty: the size is not known, so no percentage is made up.
ui_live() {
  local label=$1 p=$2 detail=$3 e=$4 t=${5:-0}
  if (( TTY )); then
    if [[ -n $p ]]; then printf '\r\e[K%s%s  %s%3d%%%s  %s %s%s%s  %s%s%s' "$IND" "$(ui_bar "$p")" "$C_B" "$p" "$C_0" "$label" "$C_E" "$detail" "$C_0" "$C_E" "$(ui_dur "$e")" "$C_0"
    else printf '\r\e[K%s%s   %s…%s   %s %s%s%s  %s%s%s' "$IND" "$(ui_marquee "$t")" "$C_E" "$C_0" "$label" "$C_E" "$detail" "$C_0" "$C_E" "$(ui_dur "$e")" "$C_0"; fi
  elif (( e % 60 < 2 )); then printf '%s%s: %s%s elapsed\n' "$IND" "$label" "${p:+$p% · }" "$(ui_dur "$e")"; fi
}
ui_live_end() { (( TTY )) && printf '\r\e[K'; return 0; }
# ui_wait SECONDS LABEL PERCENT DETAIL T0: sleep while redrawing every second so the clock and the bar keep moving
ui_wait() { local i; for (( i = 0; i < $1; i++ )); do ui_live "$2" "$3" "$4" $(( SECONDS - $5 )) $(( SECONDS * 2 )); sleep 1; done; }
ui_finished() { # ui_finished LABEL SECONDS: the line a finished step leaves behind
  ui_live_end; printf '%s%s✔%s %-46s %s%8s%s\n' "$IND" "$C_G" "$C_0" "$1" "$C_E" "$(ui_dur "$2")" "$C_0"
}

# ui_run LABEL KEY ESTIMATE command...   runs a command with a live bar. The output goes to $UI_LOG; a failure shows its last lines.
# cargo reports "n/total" units while it builds: that is the real percentage. When it has only one unit to build (an update to this
# program alone), there is nothing to count, so the bar moves and shows the usual time instead.
ui_run() {
  local label=$1 key=$2 est=$3; shift 3
  local hist="$TIMES_DIR/$key" t0=$SECONDS rc=0 pid e p det m n tot name usual=""
  [[ -s $hist ]] && usual=$(cat "$hist" 2>/dev/null || true); [[ $usual =~ ^[0-9]+$ ]] || usual=$est
  UI_LOG=$(mktemp)
  CARGO_TERM_PROGRESS_WHEN=always CARGO_TERM_PROGRESS_WIDTH=100 CARGO_TERM_COLOR=never "$@" >"$UI_LOG" 2>&1 & pid=$!
  while kill -0 "$pid" 2>/dev/null; do
    e=$(( SECONDS - t0 )); p=""; det="usually $(ui_dur "$usual")"
    m=$(tail -c 700 "$UI_LOG" 2>/dev/null | tr '\r' '\n' | grep -oE '[0-9]+/[0-9]+: *[^ ]*' | tail -1 || true)
    if [[ -n $m ]]; then n=${m%%/*}; tot=${m#*/}; tot=${tot%%:*}; name=${m#*: }; name=${name# }
      if (( tot > 3 )); then p=$(( n * 100 / tot )); det="$n/$tot  ${name%%(*}"; fi; fi
    (( TTY )) && ui_live "$label" "$p" "$det" "$e" $(( SECONDS * 3 ))
    (( TTY )) && sleep 0.3 || sleep 1
  done
  wait "$pid" && rc=0 || rc=$?
  e=$(( SECONDS - t0 ))
  tr '\r' '\n' <"$UI_LOG" | grep -v '^ *Building \[' >"$UI_LOG.t" 2>/dev/null; mv -f "$UI_LOG.t" "$UI_LOG"
  if (( rc == 0 )); then echo "$e" >"$hist" 2>/dev/null || true; ui_finished "$label" "$e"
  else ui_live_end; printf '%s%s✖%s %s  %s(failed after %s)%s\n' "$IND" "$C_R" "$C_0" "$label" "$C_E" "$(ui_dur "$e")" "$C_0"; tail -n 25 "$UI_LOG" | sed "s/^/$IND  /"; fi
  return "$rc"
}
