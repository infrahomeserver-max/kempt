# Shared by apply-update.sh and release.sh: steps, progress bars with percentages, clear messages.
# Sourced, not run. Colours and live bars only on a terminal (NO_COLOR=1 turns the colours off); in a pipe or a log it prints plain lines.
if [[ -t 1 ]]; then TTY=1; else TTY=0; fi
if (( TTY )) && [[ -z ${NO_COLOR:-} ]]; then
  C_B=$'\e[1m'; C_D=$'\e[2m'; C_G=$'\e[32m'; C_Y=$'\e[33m'; C_R=$'\e[31m'; C_C=$'\e[36m'; C_0=$'\e[0m'
else C_B=""; C_D=""; C_G=""; C_Y=""; C_R=""; C_C=""; C_0=""; fi
UI_TOTAL=1; UI_N=0; UI_T0=$SECONDS
TIMES_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/kempt-scripts"; mkdir -p "$TIMES_DIR" 2>/dev/null || true

ui_bar() { # ui_bar PERCENT [WIDTH]: ██████░░░░
  local p=$1 w=${2:-24} f i s=""; (( p > 100 )) && p=100; f=$(( p * w / 100 ))
  for (( i = 0; i < w; i++ )); do if (( i < f )); then s+="█"; else s+="░"; fi; done; printf '%s' "$s"
}
ui_dur() { local s=$1; if (( s >= 60 )); then printf '%dm %02ds' $(( s / 60 )) $(( s % 60 )); else printf '%ds' "$s"; fi; }
ui_head() { # ui_head "Title" "subtitle"
  printf '\n%s%s%s' "$C_B" "$1" "$C_0"; [[ -n ${2:-} ]] && printf '  %s%s%s' "$C_D" "$2" "$C_0"; printf '\n'
  printf '%s%s%s\n' "$C_D" "$(ui_bar 100 ${#1})" "$C_0" | tr '█' '─'
}
ui_total() { UI_TOTAL=$1; UI_N=0; }
ui_step() { # ui_step "What now": the overall bar counts finished steps
  UI_N=$(( UI_N + 1 )); local pct=$(( (UI_N - 1) * 100 / UI_TOTAL ))
  printf '\n%s[%d/%d]%s %s%s%s\n      %s%s%s %3d%% overall\n' "$C_C" "$UI_N" "$UI_TOTAL" "$C_0" "$C_B" "$1" "$C_0" "$C_D" "$(ui_bar "$pct" 30)" "$C_0" "$pct"
}
ui_ok() { printf '  %s✔%s %s\n' "$C_G" "$C_0" "$*"; }
ui_info() { printf '  %s•%s %s\n' "$C_D" "$C_0" "$*"; }
ui_warn() { printf '  %s!%s %s\n' "$C_Y" "$C_0" "$*"; }
ui_done() { # ui_done "message": the last line, at 100%
  printf '\n%s%s%s 100%% %s✔ %s%s  %s(%s)%s\n' "$C_G" "$(ui_bar 100 30)" "$C_0" "$C_B" "$*" "$C_0" "$C_D" "$(ui_dur $(( SECONDS - UI_T0 )))" "$C_0"
}
say() { ui_info "$*"; }
die() { printf '\n  %s✖ %s%s\n' "$C_R" "$*" "$C_0" >&2; exit 1; }

# ui_run "label" key estimate_seconds command...   runs a command with a live bar (the estimate is the last time this key took)
# The command's output goes to $UI_LOG; a failure shows its last lines and returns the command's status.
ui_run() {
  local label=$1 key=$2 est=$3; shift 3
  local hist="$TIMES_DIR/$key" t0=$SECONDS rc=0 pid e p
  [[ -s $hist ]] && est=$(cat "$hist" 2>/dev/null || echo "$est"); [[ $est =~ ^[0-9]+$ ]] && (( est > 0 )) || est=30
  UI_LOG=$(mktemp)
  "$@" >"$UI_LOG" 2>&1 & pid=$!
  if (( TTY )); then
    while kill -0 "$pid" 2>/dev/null; do
      e=$(( SECONDS - t0 )); p=$(( e * 100 / est )); (( p > 99 )) && p=99
      printf '\r\e[K  %s%s%s %3d%%  %s  %s%s%s' "$C_C" "$(ui_bar "$p")" "$C_0" "$p" "$label" "$C_D" "$(ui_dur "$e")" "$C_0"; sleep 0.3
    done
    printf '\r\e[K'
  fi
  wait "$pid" && rc=0 || rc=$?
  e=$(( SECONDS - t0 ))
  if (( rc == 0 )); then
    echo "$e" >"$hist" 2>/dev/null || true
    printf '  %s✔%s %s %s%s  100%%%s\n' "$C_G" "$C_0" "$label" "$C_D" "$(ui_dur "$e")" "$C_0"
  else
    printf '  %s✖%s %s %s(failed after %s)%s\n' "$C_R" "$C_0" "$label" "$C_D" "$(ui_dur "$e")" "$C_0"
    tail -n 25 "$UI_LOG" | sed 's/^/    /'
  fi
  return "$rc"
}

# ui_tick "label" elapsed_seconds estimate_seconds: one progress line while waiting for GitHub (a bar on a terminal, a line a minute in a log)
ui_tick() {
  local label=$1 e=$2 est=$3 p; p=$(( e * 100 / est )); (( p > 99 )) && p=99
  if (( TTY )); then printf '\r\e[K  %s%s%s %3d%%  %s  %s%s%s' "$C_C" "$(ui_bar "$p")" "$C_0" "$p" "$label" "$C_D" "$(ui_dur "$e")" "$C_0"
  elif (( e % 60 < 20 )); then printf '  %s: %s elapsed (about %d%%)\n' "$label" "$(ui_dur "$e")" "$p"; fi
}
ui_tick_end() { (( TTY )) && printf '\r\e[K'; return 0; }
