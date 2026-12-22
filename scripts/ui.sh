# Terminal output style for scripts (the "timestamped log"): one event per line, a clock time, a coloured symbol, the message, how long it took.
# Sourced by apply-update.sh and release.sh. Nothing here is specific to Kempt: copy this file to reuse the style (see docs/CLI_STYLE.md).
#
#   12:41:07  ●  Checking the clone                       a step starts
#   12:41:08  ✔  on main · clean · in sync with GitHub    1s      something finished, and how long it took
#             ━━━━━━━╸━━━━━━━━━━━━  35%  7/20 serde         a live progress line while a command runs
#   12:41:30  ✖  the build failed                          something went wrong (the last output lines follow)
#
# Colours and live lines only on a terminal (NO_COLOR=1 turns the colours off); in a pipe or a log it prints plain lines.
# A percentage is shown only when it is a real count. Otherwise a short piece moves along the line and the usual time is shown.
if [[ -t 1 ]]; then TTY=1; else TTY=0; fi
if (( TTY )) && [[ -z ${NO_COLOR:-} ]]; then
  C_B=$'\e[1m'; C_G=$'\e[92m'; C_C=$'\e[96m'; C_Y=$'\e[93m'; C_M=$'\e[95m'; C_R=$'\e[91m'; C_E=$'\e[90m'; C_0=$'\e[0m'
else C_B=""; C_G=""; C_C=""; C_Y=""; C_M=""; C_R=""; C_E=""; C_0=""; fi
COLS=$(tput cols 2>/dev/null || echo 80); [[ $COLS =~ ^[0-9]+$ ]] || COLS=80; (( COLS > 78 )) && COLS=78; (( COLS < 56 )) && COLS=56
GIT_COLOR=never; [[ -n $C_B ]] && GIT_COLOR=always   # for `git diff --stat --color="$GIT_COLOR"`: coloured +/- only when we are
IND="             "   # 13 columns: the time (8), two spaces, the symbol, two spaces. Everything under an event lines up with its message.
UI_T0=$SECONDS; UI_LOG=""
UI_NAME=${UI_NAME:-kempt}   # set it before sourcing to keep this project's "usual time" files apart
TIMES_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/$UI_NAME-scripts"; mkdir -p "$TIMES_DIR" 2>/dev/null || true

ui_dur() { local s=$1; if (( s >= 3600 )); then printf '%dh %02dm' $(( s / 3600 )) $(( s % 3600 / 60 )); elif (( s >= 60 )); then printf '%dm %02ds' $(( s / 60 )) $(( s % 60 )); else printf '%ds' "$s"; fi; }
ui_rule() { local i; printf '%s' "$C_E"; for (( i = 0; i < COLS; i++ )); do printf '─'; done; printf '%s\n' "$C_0"; }
ui_bar() { # ui_bar PERCENT [WIDTH]: a thin line, the finished part bright with a small head
  local p=$1 w=${2:-20} f i a="" b=""; (( p > 100 )) && p=100; f=$(( p * w / 100 ))
  for (( i = 0; i < f; i++ )); do a+="━"; done; if (( f < w )); then a+="╸"; i=$(( f + 1 )); fi; for (( ; i < w; i++ )); do b+="━"; done
  printf '%s%s%s%s%s%s' "$C_C" "$a" "$C_0" "$C_E" "$b" "$C_0"
}
ui_marquee() { # ui_marquee TICK [WIDTH]: a short bright piece moving along the line, for work whose size is not known
  local t=$1 w=${2:-20} k=4 i pre="" blk="" post="" pos; pos=$(( t % (2 * (w - k)) )); (( pos > w - k )) && pos=$(( 2 * (w - k) - pos ))
  for (( i = 0; i < w; i++ )); do if (( i < pos )); then pre+="━"; elif (( i < pos + k )); then blk+="━"; else post+="━"; fi; done
  printf '%s%s%s%s%s%s%s%s%s' "$C_E" "$pre" "$C_0" "$C_C" "$blk" "$C_0" "$C_E" "$post" "$C_0"
}

# ui_ev SYMBOL COLOUR MESSAGE [DURATION]: the one line every event is printed with
ui_ev() { printf '%s%s%s  %s%s%s  %s' "$C_E" "$(date +%H:%M:%S)" "$C_0" "$2" "$1" "$C_0" "$3"; [[ -n ${4:-} ]] && printf '   %s%s%s' "$C_E" "$4" "$C_0"; printf '\n'; }
ui_head() { # ui_head "Title" "what it does"
  printf '\n%s%s%s' "$C_B" "$1" "$C_0"; [[ -n ${2:-} ]] && printf '  %s·  %s%s' "$C_E" "$2" "$C_0"; printf '\n'; ui_rule
}
ui_total() { :; }
ui_step() { ui_ev "●" "$C_C" "$C_B$1$C_0"; }
ui_ok() { ui_ev "✔" "$C_G" "$*"; }
ui_info() { ui_ev "·" "$C_E" "$*"; }
ui_warn() { ui_ev "!" "$C_Y" "$*"; }
ui_line() { printf '%s%s\n' "$IND" "$*"; }
ui_done() { # the last event: a rule, what happened, how long it all took
  ui_rule; ui_ev "✔" "$C_G" "$C_G$C_B$*$C_0" "total $(ui_dur $(( SECONDS - UI_T0 )))"
}
say() { ui_info "$*"; }
die() { local m="$*"; ui_ev "✖" "$C_R" "$C_R${m//$'\n'/$'\n'$IND}$C_0" >&2; exit 1; }

# ui_live LABEL PERCENT DETAIL ELAPSED_SECONDS TICK: the progress line under an event. PERCENT empty: the size is not known.
ui_live() {
  local label=$1 p=$2 detail=$3 e=$4 t=${5:-0} room=$(( COLS - 13 - 20 - 6 - 9 ))
  (( room < 8 )) && room=8; detail=${detail:0:room}
  if (( TTY )); then
    if [[ -n $p ]]; then printf '\r\e[K%s%s %s%3d%%%s  %s%s%s  %s%s%s' "$IND" "$(ui_bar "$p")" "$C_B" "$p" "$C_0" "$C_E" "$detail" "$C_0" "$C_E" "$(ui_dur "$e")" "$C_0"
    else printf '\r\e[K%s%s       %s%s%s  %s%s%s' "$IND" "$(ui_marquee "$t")" "$C_E" "$detail" "$C_0" "$C_E" "$(ui_dur "$e")" "$C_0"; fi
  elif (( e % 60 < 2 )); then printf '%s%s: %s%s elapsed\n' "$IND" "$label" "${p:+$p% · }" "$(ui_dur "$e")"; fi
}
ui_live_end() { (( TTY )) && printf '\r\e[K'; return 0; }
# ui_wait SECONDS LABEL PERCENT DETAIL T0: sleep while redrawing every second so the clock and the line keep moving
ui_wait() { local i; for (( i = 0; i < $1; i++ )); do ui_live "$2" "$3" "$4" $(( SECONDS - $5 )) $(( SECONDS * 2 )); sleep 1; done; }
ui_finished() { ui_live_end; ui_ev "✔" "$C_G" "$1" "$(ui_dur "$2")"; }

# Ctrl+C: a command started by ui_run runs in the background (which ignores Ctrl+C), so the scripts stop it by hand
ui_stop_child() { [[ -n ${UI_PID:-} ]] || return 0; pkill -TERM -P "$UI_PID" 2>/dev/null || true; kill -TERM "$UI_PID" 2>/dev/null || true; wait "$UI_PID" 2>/dev/null || true; UI_PID=""; }
# ui_run LABEL KEY ESTIMATE command...   runs a command under a live line. The output goes to $UI_LOG; a failure shows its last lines.
# cargo reports "n/total" units while it builds: that is the real percentage. With only one unit to build there is nothing to count,
# so the line moves and shows the usual time (the last time this KEY took, else ESTIMATE seconds).
ui_run() {
  local label=$1 key=$2 est=$3; shift 3
  local hist="$TIMES_DIR/$key" t0=$SECONDS rc=0 pid e p det m n tot name usual=""
  [[ -s $hist ]] && usual=$(cat "$hist" 2>/dev/null || true); [[ $usual =~ ^[0-9]+$ ]] || usual=$est
  UI_LOG=$(mktemp)
  CARGO_TERM_PROGRESS_WHEN=always CARGO_TERM_PROGRESS_WIDTH=100 CARGO_TERM_COLOR=never "$@" >"$UI_LOG" 2>&1 & pid=$!; UI_PID=$pid
  while kill -0 "$pid" 2>/dev/null; do
    e=$(( SECONDS - t0 )); p=""; det="usually $(ui_dur "$usual")"
    m=$(tail -c 700 "$UI_LOG" 2>/dev/null | tr '\r' '\n' | grep -oE '[0-9]+/[0-9]+: *[^ ]*' | tail -1 || true)
    if [[ -n $m ]]; then n=${m%%/*}; tot=${m#*/}; tot=${tot%%:*}; name=${m#*: }; name=${name# }
      if (( tot > 3 )); then p=$(( n * 100 / tot )); det="$n/$tot  ${name%%(*}"; fi; fi
    (( TTY )) && ui_live "$label" "$p" "$det" "$e" $(( SECONDS * 3 ))
    (( TTY )) && sleep 0.3 || sleep 1
  done
  wait "$pid" && rc=0 || rc=$?; UI_PID=""
  e=$(( SECONDS - t0 ))
  tr '\r' '\n' <"$UI_LOG" | grep -v '^ *Building \[' >"$UI_LOG.t" 2>/dev/null; mv -f "$UI_LOG.t" "$UI_LOG"
  if (( rc == 0 )); then echo "$e" >"$hist" 2>/dev/null || true; ui_finished "$label" "$e"
  else ui_live_end; ui_ev "✖" "$C_R" "$label  (failed after $(ui_dur "$e"))"; tail -n 25 "$UI_LOG" | sed "s/^/$IND$C_E/; s/\$/$C_0/"; fi
  return "$rc"
}
