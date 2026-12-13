# Terminal output style for scripts

One style for every script that talks to a person: `scripts/apply-update.sh`, `scripts/release.sh`, and anything else that runs for more
than a moment. It is a plain timestamped log: one event per line, a clock time, a coloured symbol, the message, and how long it took.
`scripts/ui.sh` implements it for bash. Nothing in it is specific to Kempt, so another project can copy the file or follow the rules below.

## What it looks like

```
Kempt release  ·  0.2.56 → 0.2.57
──────────────────────────────────────────────────────────────────────────────
15:21:04  ●  Checking the clone
15:21:05  ✔  on main · clean · in sync with GitHub   1s
15:21:05  ●  Waiting for CI
             ━━━━━━━━━━╸━━━━━━━━━  54%  7/13 jobs  4m 12s      <- one live line, replaced when the step ends
15:30:07  ✔  CI and Security audit green on 04e1860   9m 02s
15:30:07  ●  Building
15:31:03  ✔  Compiling   56s
             CHANGELOG.md | 2 ++                                 <- details sit under the message column
15:40:17  ✔  v0.2.57 is published   9m 11s
──────────────────────────────────────────────────────────────────────────────
15:40:17  ✔  v0.2.57 is released   total 18m 20s
             Linux    curl -fsSL https://github.com/…/install.sh | bash
```

## The grid

| Part | Rule |
|---|---|
| Time | `HH:MM:SS`, the local clock when the event was printed, dim grey. Columns 1 to 8. |
| Symbol | Column 11, between two spaces. One symbol per line (below). |
| Message | Starts at column 14. Everything that belongs to an event (details, the progress line, the last lines of a failed command, file lists) is indented to column 14 with 13 spaces, so the message column stays one straight line. |
| Duration | After the message, three spaces, dim. Only on events that finished something (`4s`, `9m 02s`, `1h 05m`). |
| Header | Bold title, then ` · ` and a dim one-line description. A full-width dim rule under it. |
| Footer | The same rule, then the final event with `total <time>`. |
| Width | The terminal width, but never more than 78 or fewer than 56 columns. Long details are shortened to fit, never wrapped. |

## Symbols and colours

Plain ANSI colours (the bright variants), so they follow the terminal's theme. Bold is used only for step titles and the final message.

| Symbol | Meaning | Colour | ANSI |
|---|---|---|---|
| `●` | a step starts (title in bold) | cyan | `96` |
| `✔` | something finished | green | `92` |
| `!` | a warning, the run continues | yellow | `93` |
| `✖` | it failed (message in red) | red | `91` |
| `·` | a note | grey | `90` |

Other colours, used inside messages: commit ids and short ids yellow `93`, versions magenta `95`, times and details grey `90`, commands cyan `96`.
Added and removed lines of a file list keep git's own green and red (`git diff --stat --color=always`).

## Progress

* One live line per running command, under its `●` event, replaced in place (carriage return and erase-line). When the command ends the
  line is removed and one `✔` event with the duration takes its place.
* The line is a thin bar, `━` for the line, a bright finished part ending in `╸`, grey for the rest. It is 20 columns, then the
  percentage, then a short detail, then the elapsed time.
* A percentage is shown only when it is a real count: crates compiled (cargo's `n/total` units) or CI jobs finished (a running job counts
  by its finished steps). Never an estimate made from time.
* When there is nothing to count (for example only one crate to build), no percentage is shown. A short bright piece moves along the line
  and the detail says `usually 55s` (the last time this step took, remembered in `~/.cache/<name>-scripts/`).
* Waiting for something outside (CI, a release) redraws every second so the clock keeps moving, and asks GitHub every 20 seconds.

## Failures

`✖` event with the step name and `(failed after <time>)`, then the last 25 lines of its output in dim grey at column 14. The script then
stops with a short, plain sentence saying what to do next. Nothing is retried silently, except where the script says so in an event
(`GitHub had a hiccup ... rerunning`).

## Not a terminal

In a pipe or a log file: no colours, no live line, no carriage returns. Events print as plain lines, and a waiting step prints one
`label: 54% · 4m 12s elapsed` line a minute. `NO_COLOR=1` turns the colours off on a terminal.

## Using it from bash

```bash
UI_NAME=postern                      # optional: keeps the "usually" times of this project apart
source "$(dirname "${BASH_SOURCE[0]}")/ui.sh"

ui_head "Postern release" "0.4.1 → 0.4.2"
ui_step "Checking the clone"
ui_ok   "on main · clean · in sync with GitHub"
ui_step "Building"
ui_run  "Compiling" build 60 cargo build --release || die "the build failed (output above)."
ui_warn "cargo-audit is not installed"
ui_line "$(git --no-pager diff --stat --color="$GIT_COLOR")"     # details under the message column
ui_done "v0.4.2 is released"
```

| Function | Prints |
|---|---|
| `ui_head TITLE [TEXT]` | the header and the rule |
| `ui_step TITLE` | `●` event, bold |
| `ui_ok MSG` · `ui_warn MSG` · `ui_info MSG` | `✔` · `!` · `·` events |
| `ui_run LABEL KEY ESTIMATE CMD...` | runs CMD under the live line, then one `✔` event with its time (or `✖` and its last lines). Output is in `$UI_LOG`. Returns CMD's status. |
| `ui_wait SECONDS LABEL PERCENT DETAIL T0` | redraws the live line each second while waiting. `PERCENT` empty: the moving piece. |
| `ui_finished LABEL SECONDS` | removes the live line, prints the `✔` event with the time |
| `ui_line TEXT` | a line indented to the message column |
| `ui_done MSG` | the closing rule and the final event with the total time |
| `die MSG` | `✖` event on stderr, exit 1 (extra lines are indented) |

## Using it somewhere that is not bash

The rules above are the whole style. Keep the 13-column indent, the symbols and colours, one live line that is replaced by one finished
event, real percentages only, and plain lines when the output is not a terminal.
