# Changelog

All notable changes are listed here. Format: [Keep a Changelog](https://keepachangelog.com/);
versioning: [SemVer](https://semver.org/).

## [Unreleased]

## [0.2.96] - 2027-01-01

### Added
- **XML and HTML fold** by their tags, like JSON. JSON or XML in a `.txt` file, or in a file without an ending, folds and formats too.
- **Query works on XML**: `..Worker[?(@.Pay > 150)].Name`. The examples in the window use the names in your file.
- **Unpack JSON in text** in the { } menu turns JSON that is stored as text inside a value into real JSON.

### Changed
- **One Format button**: it indents, and repairs the file first if it is broken. The Fix button is gone. A valid file only gets a new layout.
- **Missing, extra and wrong brackets or tags** are put where the indentation says they belong, in JSON and XML. Every guess is listed with its line; a click goes there, and Ctrl+Z undoes it all.
- Spell check is for text and Markdown files only; it no longer underlines tags and code.
- The { } menu of an XML file leaves out the tools that are only for JSON.

### Fixed
- After Format, some of the fold arrows could be missing.
- Repairing a feed no longer turns `<link>` elements that have text into empty ones.

## [0.2.95] - 2027-01-01

### Fixed
- **Making a release** (for maintainers): `scripts/release.sh` keeps asking when the connection to GitHub drops and no longer says "released" without an answer. The Release workflow uses the current versions of its GitHub actions.

## [0.2.94] - 2027-01-01

### Added
- **Fold and mark while you edit**: the arrows beside `{ }` and `[ ]` blocks and the red dots (click a line number) are now always there. Folding does not move the text, and Ctrl+Z and the cursor are kept; a click in the text goes on typing, which opens the folded blocks. Dots stay on their line when lines are added or removed above.
- **Find everywhere from a PDF**: Alt+Shift+F works while a PDF is in front.

### Changed
- **One view for text files**: the button that switched between Editing and Reading is gone.
- **Find a time** lists the best times of the week with the local time in every city; one click takes one. Times when you have another event are left out. The bars are under *Show the whole week*.
- Selected buttons in the find bar have easier-to-read text.

### Fixed
- Python files can be folded.

### Added
- **Today in the tray menu** (Linux): the small window with today's events, checklist and clocks is now the first line of the menu, because on GNOME and Ubuntu one click on the icon only opens the menu.

### Changed
- The small window is as high as what it shows, and an item ticked there is updated at once in an open Kempt window.

### Fixed
- *Open huge files* on the start page no longer says "Not tried yet" when the largest file you opened is a huge one.

## [0.2.93] - 2026-12-31

### Added
- **Tray icon: a small window when Kempt is closed** (Linux): a click (a double-click on GNOME and Ubuntu) shows today's events, the checklist (items can be ticked off right there), your clocks and *Open Kempt*. A second click, a click elsewhere or Esc closes it. With a Kempt window open the click brings it to the front, as before.

### Fixed
- **Small windows and newer Chrome**: Kempt could not recognise its own windows with newer Chrome versions, so *Close Kempt window* in the tray menu, and closing the clipboard and vault windows from outside, could do nothing.

## [0.2.92] - 2026-12-31

### Added
- **Vault: documents and spreadsheets open in Kempt**: a document shows its text, a workbook one table for each sheet. The file in the vault does not change, and no readable copy is left on the disk. *Save to…* still gives back the original file.

## [0.2.91] - 2026-12-31

### Fixed
- **Releases no longer wait for an Apple Silicon machine**: version 0.2.90 was never published because GitHub had none free. The package for Macs with an Apple chip is now compiled on an Intel Mac machine. This version contains everything that was meant for 0.2.90.

## [0.2.90] - 2026-12-30

### Fixed
- **Find everywhere, hardened**: a named pipe in the folder no longer makes the search wait forever; a small document that unpacks to a huge one is left out instead of filling the memory (opening one with a forged size is refused); a file with more than 200 matches is marked with a `+`; the highlight is right after an emoji; a document or sheet with the same name as an open one is found and opened. Typing waits for a short pause before searching, and the results list works from the keyboard.

## [0.2.89] - 2026-12-30

### Fixed
- **README link to Quick compare**: the contents line pointed at the old section name.

### Added
- **Find everywhere**: the find bar has a new globe button (Alt+Shift+F). It searches every open tab and, if you choose, a folder, including the text of document, spreadsheet and PDF files (the vault is never searched). The matches are listed beside the file; the arrows, Enter and F3 walk through them, opening each file at its match.

### Changed
- **Quick compare**: *Paste & compare* has a shorter name. It works as before.

## [0.2.88] - 2026-12-29

### Fixed
- **Redact secrets**: the "Passwords and secrets" rule now catches names with words around the keyword, such as `EMAIL_HOST_PASSWORD`, `DB_PASS` or `my.api-secret-2`, and masks a quoted value whole, spaces included.

### Added
- **Key names with \***: in "Mask the values of these keys", a `*` matches any letters (`*_PASSWORD`, `DB_*`).

## [0.2.87] - 2026-12-28

### Added
- **Vault PDFs**: a PDF in the vault opens in a PDF tab with **Open**; Save puts a copy in the folder you choose.

### Changed
- **Dialogs**: three widths (small, normal, wide) instead of one very wide one, and the long explanations are one short line.

### Fixed
- **Compare two files**: the Browse buttons are no longer cut off.

## [0.2.86] - 2026-12-28

### Fixed
- **Vault card X**: the close button on a vault card is the same small size as the other close buttons.

### Added
- **Vault files open in Kempt**: a file in the vault has **Open** (text and pictures show in a Kempt tab, nothing written to disk) and **Save to…**; an **X** closes the card.

### Changed
- **The vault locks when every Kempt window is closed**: opening Kempt again asks for the master password.

### Fixed
- **Copy from a PDF**: drag over the text of a page to select it, then copy it (the layer for marks was covering the text).

## [0.2.85] - 2026-12-28

### Fixed
- **Test folders**: the PDF and vault tests no longer write to a folder that only exists on the author's computer.

### Fixed
- **Test setup**: the automatic tests now install the libraries the PDF test needs, and two older tests were adjusted to the new PDF tab and the 30 px buttons.

### Fixed
- **Field heights**: number fields in the PDF dialogs were squeezed to 18 px next to 30 px drop-downs; they are all 30 px now. The Split dialog's ranges line no longer wraps. Settings drop-downs, the notes search and menu rows use the same 30 px.

### Added
- **PDF: Redact, Compare, picture watermark**: black boxes that remove the text under them for good (the page becomes a picture); compare the text of two PDFs side by side; a picture can be the watermark.

### Changed
- **PDF toolbar** is one row of icons with their names on hover (the turn icons no longer look like undo).
- **Vault**: a login is a site, a user name and a password; the name, tags and other addresses are folded under "More". The name comes from the site, pasted addresses are tidied, and a login saves itself when a field is left. Password boxes show eye, copy and dice inside the box, so nothing runs out of the card.
- **Same size everywhere**: single-line fields and buttons share one height, and cards and dialogs end in the same darker bottom bar.

### Changed
- **Vault look**: one list beside one detail card (the extra left menu is gone: search, All / Logins / Files and tag chips sit above the list; entries have letter badges). Every password box has an eye; the Create box also has a copy button and a dice that fills both boxes with a strong random password.

### Added
- **PDF tab**: a `.pdf` opens in its own tab with its pages on the left. Turn, delete, reorder, crop, extract, split and merge pages; add text, highlights, pen, shapes, arrows, a cover box and pictures; watermark, page numbers, details, a smaller file and an open password; pictures in and pictures out; copy or save the text. It works on a copy: Undo steps back, Save writes `name (edited).pdf` and never changes the original. Not included: scanned-page text, forms, safe blacking-out.

### Changed
- README: the Windows setup program (`Kempt-Setup.exe`) is its own option under Quick install, with Download, Run, Start and Remove steps.

## [0.2.84] - 2026-12-28

### Fixed
- Windows: the build of `Kempt-Setup.exe` now passes its version to the setup compiler in a form it accepts, so the setup program is published with the release.

## [0.2.83] - 2026-12-27

### Added
- Windows: `Kempt-Setup.exe` in every release, a double-click installer that runs the same install as the PowerShell command (one uninstaller in Settings, Apps). It is built and tried on the Windows build machine before it is published.

### Fixed
- Windows: Update now (or the one-line install) while Kempt is running no longer fails with "The installer failed (exit 1)": the running kempt.exe is moved aside and replaced, and the leftover copy is removed by the next install or by the uninstaller.

### Fixed
- README: after a `.deb` install (Ubuntu, Debian, Mint) Kempt is removed with `sudo apt remove kempt`; the `kempt-uninstall` command exists only for the other installs. Quick install now lists the commands per system in order.

## [0.2.82] - 2026-12-27

### Changed
- The one-line installers now show numbered steps from start to finish. Linux and macOS ask for the password on its own line and show a running timer while the package installs. The Windows installer shows a live download bar with percent, size and speed, then names each step (checking, installing, PATH, Start menu).

## [0.2.81] - 2026-12-27

### Security
- The tray library is updated to a version that uses the patched D-Bus library (RUSTSEC-2026-0724: a malformed message could cut Kempt off from D-Bus). serde moves off a yanked version.

### Fixed
- A file opened with Kempt while its window is minimised or behind other windows is added to that window as a new tab, and the window comes forward (Windows: restored and focused). Before, a second window was opened.

### Fixed
- Windows installer: the PATH entry is written straight to the registry and announced with a time limit, so one busy window can no longer stall the install; it now says "Adding Kempt to PATH" and "Creating the Start menu entry". The uninstaller does the same.
- Opening a file with Kempt while another Kempt window has edits no longer asks "Leave app?": the edits are already in the new window.

## [0.2.80] - 2026-12-27

### Added
- **Vault** (Tools -> Vault): logins and files sealed with a master password on this computer (Argon2id and AES-256-GCM), with a recovery key shown once.
  It locks after 1 hour, asks for the password again every 5 minutes before a password is shown, copied or a file is opened, and clears a copied password after 30 seconds. All three are in Settings -> Vault.
- One user name can have several addresses, each with its own password (for example a whole site, one account on it and one project). The most specific address that fits a page is used first; *Try an address* shows which one.
- **Quick pick**: Alt+Shift+K, `kempt vault` (bind it to a key) or the tray menu. Click a login: on Linux with X11 Kempt types the user name, Tab and the password into the app you were in, so it works in every browser; elsewhere the password is copied.
- Copies made by the vault never enter the clipboard history.

## [0.2.79] - 2026-12-26

### Changed
- Welcome screen: **Compare files** (pick two files, with its own icon) and **Compare** (paste two texts, the split-panel icon).
- The compare-files dialog no longer opens with the recent-files list dropped down.
- The tray K is smaller.

## [0.2.78] - 2026-12-26

### Changed
- **Uninstall asks before removing the helper formatters** (with their size) and any system package the installer added; the README states the download and disk size and gives the full install and remove commands.
- **Tray icon blends in with the system**: the K is drawn in one colour (white on a dark panel, dark on a light one) instead of a blue square, like the other tray icons.
- **README in a clear order**: five parts (Get Kempt, Use it, Reference, Help, Project) with a reading-order table at the top; install facts are said once; repeated text removed.
- The Windows installers now print the download size and the size on disk.

### Changed
- **Installer (Windows)**: installs Kempt and nothing else. It no longer offers to download Node.js, Python, LLVM, Go or other programs with winget. The extra formatters stay optional (`kempt doctor` lists them; `-WithTools` adds prettier and ruff).
- **Installers**: no longer run `kempt doctor` at the end; one line points to it.
- `kempt doctor` says that none of the MISSING tools is needed for JSON, XML, logs, SQL, CSS, HTML, YAML, TOML or Markdown.

### Fixed
- **Start**: when Kempt's own window did not load the page within 12 seconds (a guest browser profile, a browser that ignores the window flag), the address is opened in the default browser as a normal tab. The launch log says so.

## [0.2.77] - 2026-12-24

### Changed
- **Windows**: starting Kempt from the Start menu no longer leaves a black console window open. Started from PowerShell or cmd, the window you typed in is left alone.
- **Windows installer**: installs the formatter tools by default (prettier with Node.js, ruff and sqlformat with Python, private to Kempt) and asks once whether to install what is missing with winget (Node.js, Python, shfmt, LLVM, Go, Terraform). `-NoTools` skips it, `-Yes` answers the question.
- `kempt doctor` shows ok in green and MISSING in yellow on a terminal.

## [0.2.76] - 2026-12-24

### Fixed
- **Guide**: the "Every file is a tab" step outlines the whole tab strip instead of a thin sliver, and the last card lists Close before All topics.
- **Dialogs**: Don't save has its border again in the unsaved-changes dialog.
- **Status bar**: shows the arrow pointer, not the text cursor.
- **Editor**: the indent guide of a block is highlighted from its closing tag (XML, HTML) as well as from its opening tag. Before, a closing tag lit the guide of the parent block.
- **Viewer**: Ctrl+A then Ctrl+C copies the whole file for files up to 128 MB. Before, a file over 16 MB showed "the viewer is limited to 16 MB. Use the text view" and nothing was copied.

## [0.2.75] - 2026-12-23

### Fixed
- **Viewer**: Ctrl+A then Ctrl+C copies the whole file for files up to 128 MB. Before, a file over 16 MB showed "the viewer is limited to 16 MB. Use the text view" and nothing was copied.

### Added
- **Scripts**: `scripts/status.sh` shows where things stand: this clone against GitHub, each release (published or failed), each applied update with the release that contains it and its CI result, and the latest failed run with the failing jobs.

### Changed
- **Scripts**: Ctrl+C is safe in `apply-update.sh` (everything is put back before the commit) and in `release.sh` (the version change is undone, or `release.sh --resume` carries on). A build in progress is stopped as well.

## [0.2.74] - 2026-12-22

### Added
- **Compare**: select a whole file with Ctrl+A, or drag over some rows, then paste with Ctrl+V to replace those lines of that file. Ctrl+Z undoes it.
- **Compare**: Ctrl+F searches for the word you selected in the data.
- **Compare**: the find bar shows the position and the total (for example 4 of 5), and it can be dragged and widened to the left.

## [0.2.73] - 2026-12-21

### Added
- **Compare**: select a whole file with Ctrl+A, or drag over some rows, then paste with Ctrl+V to replace those lines of that file. Ctrl+Z undoes it.
- **Compare**: the find bar shows the position and the total (for example 4 of 5), and it can be dragged and widened to the left.

## [0.2.72] - 2026-12-21

### Added
- **World clock**: Day back and Day forward move the shown time one day at a time, also into the past; Today returns to the live time.
- **Holidays**: step to the previous or next year.

### Fixed
- Two tooltips could show at once, and a tooltip on a wide row appeared far from the pointer.
- A stray text cursor appeared when clicking next to buttons and cards.
- The count under an open tool (for example "0 saved") stayed old after you changed the list.
- The Convert hint looked like an input box.
- City names and offsets were cut off in the Find a time list on narrow windows.

### Changed
- World clock: city cards and tool tiles are whole cards in one row. The mouse wheel scrolls the row only.
- The Unsaved changes dialog uses calmer colours.

## [0.2.71] - 2026-12-20

### Changed
- **World clock**: Heads-up, Daylight saving, Alerts, Best times and Week show their content on the page itself. The other tools are larger tiles in one row that you scroll or drag; they grow with the window.

## [0.2.70] - 2026-12-20

### Added
- **One popup card**: reminders, warnings and dialogs share one card style that follows the theme (Kempt logo, coloured edge, buttons on the right, the main one last).
- **Early warning**: a corner card shows "In 10 minutes" before an item (Settings, General: Off, 5, 10, 15 or 30 minutes). It hides by itself and waits while the mouse is on it.
- **Clash warning**: two timed items that overlap show a card once, with a link to the calendar.
- **Missed items on opening**: what came due while Kempt was closed is listed in the middle, once a day, with Done for each, Snooze all and Done with all.
- **Clock changes**: a card in the middle tells you when a city in your world clock changes its clocks within 3 days.
- **Missed bar**: a slim bar for a reminder you closed and left for 15 minutes.

### Changed
- Unsaved changes, Replace file and other questions use the new card.
- A reminder at the time is a card in the middle (Open, Snooze 10 min, Done). The browser notice is used only when Kempt is out of sight.
- The question after Kempt did not close properly is a corner card.

## [0.2.69] - 2026-12-20

### Fixed
- **Two Kempt tabs after opening Kempt again**: when Kempt opens a new browser tab because the old one was hidden, the old tab now closes by itself, even with an unsaved new file in it; the text moves to the new tab. Before, it stayed open with an orange "Kempt moved to a newer tab" note.

## [0.2.68] - 2026-12-18

### Fixed
- **Quit Kempt in the tray** now also closes Kempt's tabs in your browser (only those; the browser and its other tabs stay open). Before, the tab stayed open with "Cannot reach the kempt server".

## [0.2.67] - 2026-12-18

### Added
- **World clock: a week-long "Find a time"**: one strip per city for seven days, with a frame you drag (or move with the arrow keys, 15 minutes at a time), zoom, Day buttons, a minimap of the week and green windows where most of your zones are working
- **World clock: three cards** for the shown time (copy, calendar file), the next saved time (counting down, Show it, Remind me) and the best times
- **World clock: fourteen tools** that grow open in place: Daylight saving, Alerts, Holidays, Best times, Week, People, Recurring, Working hours, Teams, Convert, Heads-up, Copy as, Remind me and Saved times. Each has Previous, Next and Close, and Esc closes it
- **World clock: saved times** that can repeat (daily, weekdays, weekly), shown as flags on the timeline, and **working hours for each city**
- **World clock: best times, share and convert**: the best meeting times for your zones, Copy as message, a calendar file (.ics) for the shown time, and Quick convert (type 10:00 Tokyo)
- **World clock: a card per city** with the time, date, a bar of the working hours with a mark for now, and whether people there are working, after hours or asleep
- **Checklist in plain words**: type "call Ana tomorrow 5pm 30m !high every week"; a line under the box shows what was understood
- **Checklist: today at a glance**: meetings and tasks on one plan with free gaps, the next meeting, Top 3, items carried over from earlier days, standup text to copy, and a note for each meeting whose "[ ]" lines become tasks
- **Checklist: Undo** after deleting, clearing done items, or dropping a carried-over item (button or Ctrl+Z)
- **About: Install on another computer** with Linux, macOS and Windows tabs and a Copy button

### Changed
- **World clock layout**: the sections and their folds are gone; the page is the clocks, the timeline, three cards and a grid of tools
- **Checklist layout**: a sidebar with search, lists (Today, Upcoming, All, Starred, Repeating, Done), categories and view, a week strip, and tasks as cards
- **World clock colours** are flat by default; the seasonal colours are still in Settings
- **The update tone switch** is now in Settings → General, under "Tell me when a new version is out" (it was in About)

### Fixed
- **Tray: Close Kempt tab** closed the whole browser window, with the other tabs in it, when Kempt was not set to open in its own window. It now closes only Kempt's own tab. If the browser refuses to let a page close itself, Kempt says to press Ctrl+W. The menu follows the "Open in its own window" setting without a restart.

## [0.2.66] - 2026-12-16

### Added
- **Quit Kempt in the tray menu**: closes the window, the server and the icon in one step; it waits (with a notice) while a tab has unsaved changes

## [0.2.65] - 2026-12-16

### Changed
- Settings opens on About. About now holds the update check, "Restart now" and the one question about checking for updates, so there are no pop-ups for them; if tabs have unsaved changes the restart question appears right there
- Appearance page redone: theme previews, text and accent cards with a live sample
- Save as starts from a free name (notes-2.txt) and says "Save as"; Replace and other confirmations are compact

### Fixed
- Redact a copy no longer makes a copy (or a file) when nothing was found; it says so
- Pasted Markdown in an unsaved text file is named .md and gets the preview button
- Log overview no longer shows the level twice (ERROR ERROR)

## [0.2.64] - 2026-12-15

### Fixed
- Restart now: no second "Reload app?" question after you agreed to discard unsaved tabs, and no second window opens after the restart

## [0.2.63] - 2026-12-15

### Changed
- The Data tools button sits at the right end of the toolbar, because it works on its own and not as part of editing

## [0.2.62] - 2026-12-14

### Fixed
- Scrolling while a line is being edited in Compare, or a cell in a table, keeps what you typed and closes the edit box; it no longer stays on the screen while the lines move

### Fixed
- Every new file was called untitled.json once it was recognised as JSON; new files are now numbered (untitled.json, untitled-2.json, untitled-3.json)

### Changed
- "Reopen your last tabs?" is asked only after Kempt did not close properly (killed, crashed, power loss); a normal quit no longer asks
- The question closes by itself after 10 seconds when nobody answers

## [0.2.61] - 2026-12-13

### Added
- scripts/apply-update.sh --release applies an update, waits for CI to go green and then releases (scripts/release.sh does the waiting and stops if CI fails)

## [0.2.60] - 2026-12-13

### Fixed
- Update now: the progress bar no longer jumps back during the download

## [0.2.59] - 2026-12-13

### Fixed
- Update now: the progress bar moves while the new version downloads, instead of staying at 2% and then jumping to done

## [0.2.58] - 2026-12-13

### Changed
- The update and release scripts print a timestamped log: one line per event with a coloured symbol, the message and how long it took, and a single live progress line
- docs/CLI_STYLE.md describes the style

## [0.2.57] - 2026-12-13

### Fixed
- README.md and the Homebrew file are restored (an update emptied them) and carry the new slogan

### Changed
- The update and release scripts show a thin pip-style progress line

### Changed
- The update and release scripts show aligned steps with a real progress bar (crates compiled, CI jobs finished)
- New slogan: A fast, private workbench for large JSON, XML, CSV and log files

### Fixed
- The Keys Save / Reset all bar no longer lets rows show above it

## [0.2.56] - 2026-12-13

### Changed
- The update and release scripts show numbered steps with a progress bar and percentage, and a clear last line

### Fixed
- The Keys Save button no longer shares a class with the dialogs' main button

### Fixed
- Find on a CSV or TSV table marks the matching cells and steps through them; on a JSON tree it uses the tree's search box, so the view no longer changes
- Settings, Keys: changes wait for Save, which refuses a key given to two things
- The tray offers Close Kempt window, and Bring Kempt to front only when Kempt is behind other windows; Screenshot and edit is only in Settings
- Tabs keep a comfortable width when there is room
- A screenshot opens one tab, not two

## [0.2.55] - 2026-12-13

### Fixed
- The tray offers Close Kempt window whenever the window is open
- The clipboard window no longer repeats a heading under its title
- Log level chips also narrow the lines while you edit the file
- Word, PowerPoint and PDF files opened from a file manager or the command line no longer show raw bytes
- Find on a table or tree view opens the editor instead of the read-only text view

## [0.2.54] - 2026-12-13

### Added
- Two screenshot keys on GNOME: Super+Shift+S copies the picture and offers Edit, Alt+Shift+S opens it in the editor at once (`kempt shot --edit`)
- The tray offers Open Kempt, Bring Kempt to front or Close Kempt window, whichever fits where the window is
- The guide window can be moved by its top line

### Changed
- Log level chips narrow what you typed instead of replacing it in the search box
- Stop Kempt also closes Kempt's own window
- The clipboard window has one close button
- Shortcut texts in the guide, tips and tooltips show the keys that are set

### Fixed
- Notices are no longer hidden under the guide; the log overview no longer covers the first step of the next guide topic

## [0.2.53] - 2026-12-13

### Added
- Settings, Keys: "After taking a screenshot": copy to the clipboard (default), open the editor, save to a folder, or copy and save. Copy or save needs no open window; the notice has an Edit button that opens the editor

## [0.2.52] - 2026-12-13

### Fixed
- Setting the desktop shortcuts at start and clicking one at the same moment can no longer clash

### Added
- Settings has a Keys tab: change the keys that work in every app and the keys inside Kempt
- On GNOME, Super+Shift+S (screenshot) and Super+Shift+V (clipboard history) are set up automatically; a key you remove stays removed
- The clipboard window reopens at the place and size you left it
- Settings, General: Stop Kempt in the background

### Changed
- Tray menu regrouped: Clipboard history, Take screenshot, Checklist and reminders, World clock, Open Kempt (no Pause or Quit)
- Start with the computer moved from the tray to Settings, General
- The .deb now recommends xclip, xsel or wl-clipboard for the clipboard

## [0.2.51] - 2026-12-13

### Changed
- Screenshot and Clipboard history: one key each (Alt+Shift+S, Alt+Shift+H); "Make it work in every app" on the start page gives that same key to the whole system (GNOME)

### Fixed
- Find bar: Esc closes an open tool line first and keeps the bar, even right after the line opened

## [0.2.50] - 2026-12-12

### Added
- Start page: Screenshot and Clipboard history show their key for every app next to the key in Kempt, set in one click (GNOME)

## [0.2.49] - 2026-12-12

### Changed
- Find bar: one line, with the switches inside the search box and the tools as icons; each tool (replace, filter, saved searches, levels, go to time, extract) opens one line of its own, one at a time, with no popups
- Filter: with or without the search, any number of lines around (0 to 20), in a new tab
- Saved searches: the last used come first, a box narrows them, right-click renames or deletes, up to 200, and the same search is not saved twice
- Log levels: add your own level words; the log icons show only in log files
- Tray: one "Clipboard history…" entry opens the small clipboard window at the mouse instead of listing every copied item
- Switching the clipboard history on offers Ctrl+Alt+V as a desktop key that works from any app (GNOME)

## [0.2.48] - 2026-12-12

### Changed
- Closing the last tab forgets the old session, so Kempt no longer asks to reopen tabs you had closed
- Compare: the change counter sits beside the statistics, not among the icons
- Right-click: Open with is a heading; Link and File path work on the word under the cursor
- The Settings button opens About, with that tab focused, when an update is waiting

## [0.2.47] - 2026-12-12

### Added
- **Right-click, Open with**: the selection in a new tab or as JSON, a link, a file path, Decode; **Spell check** (off until switched on); **Meaning** and **Translate** open an address you set in Settings, only when clicked

### Changed
- On start with nothing open, Kempt asks "Reopen your last tabs?"; returning users no longer see the first-time note on the start page
- The tray's clipboard entry opens the small clipboard window, like the shortcut
- Compare: editing a line has no frame at all

### Added
- **Right-click menu in the editor**: undo, redo, cut, copy, paste, select all, find and replace; no more browser menu on empty areas
- **Indent guides in the editing view**, and Fold works from it; a Reading/Editing switch in the toolbar

### Changed
- Settings, About: Check for updates, Update now and Restart share one fixed button slot, so nothing moves
- Compare: a line is edited in place with no frame; the keys are shown in the status bar

### Added
- **Indent guides**: faded vertical lines for each indentation level in the file view and in Compare; switch them off or on in the Fold menu
- **Right-click menu** in the file text and in Compare: copy, find, bookmark or mark a line, fold and unfold

## [0.2.46] - 2026-12-12

### Fixed
- A browser test of opening a file no longer fails on a slow build machine

## [0.2.45] - 2026-12-12

### Fixed
- **Ctrl+F works while a line is being edited in Compare** (before, the browser's own find bar opened), the two find bars sit on one tidy row, the stray box in the middle of Compare is gone, the Fold button is always shown and its menu is aligned, and the Markers count can be read

### Changed
- The gear opens Settings on About when an update is waiting; shorter texts in Settings; the interface, README and changelog no longer name other programs

## [0.2.44] - 2026-12-12

### Added
- **Code folding.** Fold arrows beside the line numbers collapse { } and [ ] blocks (JSON and code) and indented blocks (Python, YAML) to one line that says how many lines it hides; click the arrow or the dots to open it again. It works in the file viewer and in Compare, where each file has its own arrows and a folded block hides its rows on both sides. A Fold menu in the toolbar has Fold all, Unfold all, Fold level 1 to 3, Fold here, Unfold here and an on/off switch for the arrows; Ctrl+Shift+[ and ] fold and unfold at the cursor when the text has the focus. Jumping to a change, a marker or a search hit opens the blocks around it. The editor itself cannot fold yet.

## [0.2.43] - 2026-12-11

### Changed
- **Compare: a find bar for each file.** Like two editors side by side, each file has its own find bar over it, searching and highlighting only that file; both can be open at once. Ctrl+F opens the bar of the side you last clicked, the search button in each file's header opens that file's bar, and Esc closes one bar at a time. This replaces the Both / Left / Right choice.

## [0.2.42] - 2026-12-11

### Changed
- **Compare: editing a line.** The edit box puts the cursor where you clicked and selects nothing, so pressing Enter or typing no longer replaces the whole line.
- **Compare: search one file.** Each file's header has a search button that searches only that file.
- **Faster, steadier CI.** The browser tests run in four parallel groups, and a test that fails once is run again (reported as FLAKY if it then passes).
- **Release script.** `scripts/release.sh` no longer asks before it commits, pushes and tags; it still refuses unless CI and the Security audit are green.

## [0.2.41] - 2026-12-11

### Added
- **Markers in Compare.** Click a line number to mark that line (a dot appears beside it), like a breakpoint, to find your way back later. F2 and Shift+F2 jump to the next and previous marker, Ctrl+F2 marks the current row, and the Markers button does the same (Shift+click clears them all). Markers follow line numbers, so they do not move if you insert lines above them. In a single file, clicking a line number toggles the existing bookmark.
- **Search one side in Compare.** Find has a Both files / Left file / Right file choice.

### Changed
- **Editing a line in Compare.** Enter now adds a new line; Ctrl+Enter or clicking elsewhere saves, Esc cancels. Pasted text keeps its line breaks.

### Changed
- **Find and Replace work inside the editor.** Press Ctrl+F while editing and the text stays editable: type, delete and select as usual while the hits are painted in the editor, Enter and Shift+Enter step through them, Replace and Replace all work (one Ctrl+Z undoes Replace all). Esc closes Find and leaves you where you were; before, closing it reloaded the editor at the top. The time-range, overview and grep tools in the Find box still use the read-only view and now bring you back to the same place.

## [0.2.40] - 2026-12-11

### Changed
- **README, Install:** one command first (Linux/macOS and Windows), a row of links to each system, and one section per system in the same order (install, check and start, good to know, remove). The command boxes hold only commands, so the copy button gives something you can paste as it is.

### Changed
- A CSV could stay as plain text on a busy machine; the page now asks the server again.
- Typing or deleting while Find is open now explains that the file is read-only until Esc.

## [0.2.39] - 2026-12-11

### Changed
- Table-heading browser test: reports why it cannot start (tests only).

### Changed
- Steadier folder-compare browser test (tests only).

### Changed
- Steadier browser test after a page reload (tests only).

### Added
- **Redact: mask the values of named keys.** List key names (`name`, `email`, `phone` …) and only their values are replaced, in JSON (`"name": "[REDACTED]"`), YAML and `key=value` text; the keys and everything else stay. Before, typing a name only masked that word wherever it appeared. A number under a named key becomes a string, so the file is still valid JSON.
- **CSV → JSON can rebuild nested data.** A column named `address.city` goes back inside `address`, and a cell holding a list or object as JSON text becomes a real list or object, so JSON → CSV → JSON gives back what you started with. On by default; switch it off in the Convert dialog.
- **Right-click a tab → Compare the selected tabs.** With two or more tabs ticked (Ctrl+click), the menu compares them; with one ticked, it offers to compare it with the tab you clicked.

### Changed
- **Tabs share the bar.** The more tabs you open, the narrower they get, down to just the x (the open tab keeps its name), instead of running off the edge.
- **The JSON view button has a tree icon**; Markdown and HTML keep the eye.
- **Convert** explains each choice, including what JSON Lines is for (one record per line, for logs and big-data tools).
- **Check against a JSON schema** says what a schema is, with an example, and says plainly when the tab you chose holds data (a list) instead of a schema.

## [0.2.38] - 2026-12-10

### Fixed
- **Table view**: after scrolling sideways and stopping part-way into a column, the column headings sat to the right of their columns. They now stay over them.

### Changed
- **Start page**: the middle row is only as tall as what is in it (the six most recent files), and in a tall window the page sits in the middle instead of stretching empty boxes. The two sideways rows glide smoothly with the mouse wheel, a drag or the dots. The "What Kempt can do" cards are larger. A missing file in Recent reads "missing · Tue", and a long file name under Largest file ends with "…".

## [0.2.37] - 2026-12-10

### Added
- **A tone when a new version is found**: a short, soft chime, once per version, next to the dot on Settings (no pop-up). Turn it off in Settings → About ("Play a short tone when a new version is found").
- **Kempt's own window opens where you left it**: the same size and place, or maximized, on the same screen. If that screen is no longer connected, it opens at the same size where the desktop puts it.
- **What Kempt can do** on the start page: twelve features, each with **Show me** to open its guide topic. The ones you use most and the ones you have not tried yet are mixed together, and untried ones are marked **Not tried yet**.

### Changed
- **The start page fits the window, with no scrolling.**
  - Your numbers are big cards, four at a time, in a sideways row with two more: **Searches** and **Formatted**. Scroll it with the mouse wheel or drag it; it always stops on whole cards, and dots under it show the pages.
  - **What Kempt can do** scrolls the same way.
  - **Restore last tab** is now at the top of Pinned and names the files it will reopen.
  - Under "Welcome back", one short line: the 1-minute tour and the interactive guide.
  - The header buttons drop their key hints, then their words, in narrow windows, so the header stays one line.
  - **Did you know?** tips and the key list say where each one works ("In the find bar", "Anywhere", "In a file").
  - **Recently added** lists the newest features; click one to see it in the guide.
- **The 1-minute tour is the first topic** of the interactive guide.
- **Faster releases.** A push to main is tested on Linux only, so CI finishes sooner. macOS and Windows are still tested on every pull request, once a week, and by the Release workflow, which now runs the unit tests on each platform before anything is published. `scripts/release.sh` tags right after the version commit when it changes only version files, instead of waiting for CI a second time.

## [0.2.36] - 2026-12-10

### Added
- **Edit JSON in the tree view**: double-click a value to change it, a key to rename it, or an object or array to edit it as JSON. Only those characters change in the file, so its indenting, key order and numbers like `1.50` or big integers stay exactly as they were. A number stays a number; a key that already exists is refused; Enter saves, Esc cancels; Ctrl+Z undoes; open parts stay open. Works for JSON Lines too.
- **Grep without commands**: with something in the find bar, the funnel button (or **Alt+G**) opens only the matching lines in a tab of their own, like `grep`. Two choices: lines around each (0 to 10, like `grep -C`) and the lines *without* it (like `grep -v`). The numbers on the left are the lines in the original file; double-click a line to see it there.
- **Log overview, made for analysis**:
  - Messages are shown without the time in front, and repeats group better (`55ms` and `693ms`, or short ids, count as the same message).
  - **Find all** puts a message's pattern into the find bar.
  - New tabs: **Sources** (which worker, thread, logger or module the errors come from), **Busiest moments** and **Quiet gaps** (stretches with nothing logged).
  - The first and the last error are shown at the top.
  - Click a level in the legend to hide it.
  - Drag across the chart to pick a time range: **Zoom in** (and back) or **Extract lines**.
  - A filter box for the lists, and **Copy report** (Markdown).

### Changed
- **Kempt's own window shows Kempt's icon** in the dock, not the browser's: it runs with a small browser profile of its own (`~/.config/kempt/app-browser`), and a `kempt.desktop` is written when none is installed.
- **Save changes?** when closing a tab with unsaved changes, like a desktop app: Save (the default), Cancel, or Don't save. Saving a file that was never saved opens Save as.
- **One welcome page for both themes**: the light theme now has the same page (pinned files, news, tips), with a clear **Try the interactive guide** link under the greeting, and lighter cards.
- **The find bar moves by any empty part of it**; the dotted handle is gone. Double-click an empty part puts it back.
- The screenshot editor has no camera button and no wheel hint in the palette.
- Live preview moved to **Alt+Shift+V** (Alt+L is the calendar).

### Fixed
- The clipboard popup no longer closes by itself right after it opens (the desktop may take the focus away for a moment).

## [0.2.35] - 2026-12-09

### Fixed
- **Find bar made narrower**: its buttons no longer stick out of it. They move to a second line inside the bar (the match count and the arrows stay together), also with the log tools open, and the bar cannot be made narrower than its widest piece.

### Changed
- Pressing Alt+Shift+S inside Kempt when no desktop shortcut is set now offers, once, **Make it work everywhere**: one click makes Alt+Shift+S a GNOME shortcut that takes a screenshot from any app, also with Kempt's window closed.

## [0.2.34] - 2026-12-09

### Added
- **Adjust the screenshot area before taking it**: after a drag the area stays with 8 handles. Drag a corner or side to resize, drag inside to move, or drag outside for a new area; the arrow keys move it by a pixel and Shift+arrows resize it. **Enter** or a **double click** takes it; a click away drops it; Esc cancels. The pointer shows what a drag will do. A click on a window (without dragging) still takes it at once.
- **HTML files render for real**: *View* runs the page's scripts and loads the stylesheets, scripts, pictures and data files next to it. The page runs sealed off: it cannot see Kempt's window, its API or files outside its folder. *Run scripts* and *Load from the web* switches (the web is off by default, so Kempt stays offline), *Reload* and *Open in browser*.
- **Live preview** (Alt+L, the new *Live* button) for HTML and Markdown: the editor and the rendered page side by side, updated as you type, keeping the scroll place.

### Changed
- Pressing Alt+Shift+S inside Kempt with no desktop shortcut set says once where to set a key that works everywhere, also with Kempt's window closed (Settings → General → Desktop shortcuts).
- Kempt's API refuses calls from any other web page origin, even with the right token.

## [0.2.33] - 2026-12-09

### Added
- **More shapes** in the screenshot editor, behind one *Shapes* button (key **S** picks the last one): rounded box, triangle, diamond, star, heart, speech bubble, two-way arrow, tick and cross.
- **Outline or filled** shapes: the new button next to the colours, or **F**; it also changes the selected shape (one undo puts it back).
- **Pick a screen** when more than one is connected: in the frozen screen **Enter** takes the screen under the mouse, **1**–**9** that screen, **A** all of them, and a click on the bare desktop takes that screen. Each screen shows its number. `kempt shot --screen 2` (or `all`) takes one without choosing; `kempt shot --list-screens` shows the numbers.
- **Decode: Try an example** for every decoder (Base64, URL-safe Base64, a signed JWT with its secret, URL-encoded, hex text, hex bytes, escapes, Unix time in seconds and milliseconds, and a layered one), each with a short explanation.

### Changed
- **New colour palette** (right-click the picture): bigger swatches with a tick on the chosen one, a colour code box, *Outline / Filled*, up to 8 of your own colours, and a size slider with a live preview.
- **The screenshot toolbar fits narrow windows**: below about 1060 px the colours and size move into one button and the tools get their own row; very narrow windows get an even grid of tools. Nothing wraps into odd places.
- `kempt shot` and `kempt clip` run from a key shortcut or the tray: every step and any problem goes to the launch log, and a problem also shows as a desktop notification instead of failing silently.

### Fixed
- `kempt shot` no longer crashes when its output cannot be written (exit code 101 under some shortcut runners).
- A "monitor" that only spans other monitors (as Xvfb and some setups list the whole desktop) is not counted as a screen.

## [0.2.32] - 2026-12-09

### Fixed
- Settings → Desktop shortcuts: the *Screenshot* and *Clipboard* buttons stay disabled until the current keys have been read from GNOME. Their test waits for each change to finish (it failed on a slow CI machine).

## [0.2.31] - 2026-12-09

### Fixed
- Screenshot editor: **Escape** always closes the colour palette (it takes the keyboard when it opens, and the editor's own Escape closes it too).

### Added
- **Screenshots of an area or a window** (Linux X11; macOS uses its own picker): the screen freezes and dims, the window under the mouse is outlined with its size; drag an area, click a window, **Enter** for the whole screen, **Esc** or right click to cancel. Start it from the tray (*Take screenshot*), **Alt+Shift+S**, `kempt shot` (`--out FILE` saves straight to a file) or a key of your choice. It works while another tab is being edited.
- **Screenshot editor**: mouse wheel changes the size (a ring shows it), right click opens a palette, any colour with the picker (your colours are remembered), a size slider, **[** and **]**, Ctrl+wheel zooms; new *Ellipse* (O) and *Marker* (M); the blur strength follows the size.
- **Clipboard for all your apps**: `kempt clip` opens a small list at the mouse; picking an entry pastes it into the app you were in (Ctrl+Shift+V in terminals). Needs `xclip` on X11.
- **Pictures in the clipboard history** (screenshots too), stored encrypted; switch off with *Pictures too*. A picture opens in the screenshot editor.
- **Settings → General → Desktop shortcuts** (GNOME): press a key for *Screenshot* (for example Print) and *Clipboard* (for example Ctrl+Alt+V). Taking Print from GNOME is undone by *Remove*.
- The find bar can be made wider or narrower from its left and right edges; the size is remembered.

### Fixed
- **Compare: editing a JSON cell** opens a box over the cell that grows to show the whole value and wraps at spaces, instead of a narrow box that hid most of it.
- 17 settings (find bar place, Redact rules, jq history, schema, paste options and more) were forgotten after a restart. A test now fails if a new setting is not kept.

### Changed
- Bigger tab close button. On the welcome screen *Paste* is now *Paste & compare*, and *Open a file* is no longer in the accent colour.
- `scripts/release.sh` waits after tagging until the Release workflow has published the packages, reruns jobs that failed because GitHub had no machine for them, and `--resume` finishes a tagged release whose workflow failed.

## [0.2.30] - 2026-12-08

### Fixed
- **Save as** offers the full save dialog with a folder picker and *Browse…* (also when saving one side of a Compare), instead of a box for the full path.
- **No flicker after saving**: the tab bar is updated in place and the rows stay on screen while they reload.
- **No extra empty line at the end of JSON**: Format, Fix and Beautify keep the file's own ending (a final newline only if it had one, CRLF kept). XML the same.

### Changed
- **Tab menu**: the dropdown button next to **+** is gone; right-click the tab bar (also its empty part). The menu shows *Close other tabs* / *Close all tabs* and *Reopen closed tab* with the recently closed files; tools stay in the Tools menu. **Alt+Shift+T** reopens the last closed file.
- **Open in its own window** is on by default (Chrome, Edge, Brave or Chromium). It stays off if you switched it off or chose Firefox.
- `scripts/release.sh --resume`: when CI fails on the release commit (a flaky test), it reruns the failed jobs, waits for green and tags. A plain run no longer bumps the version again over an untagged release. `gh` finds the repository from the git remote, also through an SSH host alias.
- The welcome-screen restore test waits for the tabs themselves (it failed on a slow CI machine).

## [0.2.29] - 2026-12-08

### Fixed
- **Tray "Open" with no Kempt tab open** no longer flicks through every browser tab: Kempt never presses keys in the browser any more. When its window cannot be brought forward it opens one fresh tab. Kempt's own app window is now recognised too.
- **Find bar toggles** (Aa, ab, .*, “ ”) react to a single click: they are bigger, do not move while pressed and keep the keyboard in the search box.
- **Log button** is readable when switched on.
- **Clipboard settings** follow the theme (inputs and the Save button).
- **Interactive guide**: the topic list is aligned, never scrolls sideways and uses Kempt's own icons instead of emoji that some systems lack.
- CHANGELOG.md sections put back in order.

### Added
- **Find bar**: a clear button inside the search box; drag the bar by its grip and widen it by the corner (remembered; double-click the grip to put it back). Saved searches moved to a bookmark menu that works in every file, with a plain *Delete* per entry.
- **Close all**: a tab-list button next to **+** with *Close all tabs* (one question about unsaved changes) and the recently closed files and tools; **Alt+Shift+T** reopens the last closed tab. The tab menu is grouped: This tab, Tabs, Reopen, Recent files, Tools.
- **Clipboard window**: Alt+Shift+H or Tools → Clipboard opens a small window over Kempt instead of a tab. Type to filter; click, Enter or 1–9 puts an entry on the clipboard and closes it, then paste with Ctrl+V. The tray's Clipboard menu says so and confirms with a notification.
- **Guide topics**: *The search bar in detail*, *Log tools* (levels, go to time, extract, overview versus search) and *Clipboard history*.
- `scripts/check-changelog.py`: release.sh and apply-update.sh stop when CHANGELOG.md is out of order (`--fix` repairs it).

### Changed
- The log tools row sits under Replace instead of between Find and Replace, and stays open next time if you leave it open.

## [0.2.28] - 2026-12-08

### Security
- serde_json updated to 1.0.157 (RUSTSEC-2026-0649, RUSTSEC-2026-0650); pin-project-lite 0.2.17 (yanked) replaced by 0.2.19.

### Added
- **Clipboard history** (off until you tick "Keep history"): Kempt keeps the text you copy, also with no window open, and the tray icon lists the newest copies (click one to put it back). Open the full panel from Tools, Alt+Shift+H, or the tray: search, pin, edit, delete, click to copy back, insert into the open file, pause, a limit and an ignore list. Text only, stored encrypted on this computer; nothing is looked at while it is off or paused; copies marked secret by a password manager are skipped. Needs `xclip` (or `xsel`, or `wl-clipboard` on Wayland) on Linux.
- **Update now** shows a **Restart now** button right in About once the update is installed.

### Changed
- **Update now** shows a progress bar with a percentage while it downloads. When it is installed, About shows just "installed" and one **Restart now** button: no extra pop-up, and the terminal command is tucked under "Do it in a terminal instead" (it opens by itself only if the update failed).
- The tray icon's **Open Kempt** (and Checklist, World clock, Clipboard) brings the tab that is already open to the front instead of opening another one.
- Every Settings page uses the same grouped cards with the explanation shown under each setting (no hidden "i" buttons). Pages reordered: Appearance, General, Editor, Calendar & tools, Features, About. The fonts credit line left About (the licences stay in the README and THIRD_PARTY_NOTICES.md).

## [0.2.27] - 2026-12-07
### Changed
- **Update now** on a copy installed from the .deb now downloads the package and checks its checksum as you, never as root, then asks for your password through a small helper the package installs. The password window reads "Kempt needs your permission to install an update" instead of showing a command. Older copies without the helper use apt-get through the same window; a restricted start (no setuid) falls back to PackageKit.

### Changed
- **Update now** on a copy installed from the .deb now downloads the package and checks its checksum as you, never as root, then asks for your password through a small helper the package installs. The password window reads "Kempt needs your permission to install an update" instead of showing a command. Older copies without the helper use apt-get through the same window; a restricted start (no setuid) falls back to PackageKit.

### Fixed
- **Update now** on a copy installed from the .deb (in /usr) failed with "--prefix /usr only applies to the archive install". Copies in other folders now ask the installer for an archive install by name, so Debian and Ubuntu do not pick the .deb for them. The installer also accepts the old `--prefix /usr` for a .deb copy.

## [0.2.26] - 2026-12-07

### Fixed
- **Restore** on the welcome screen retries a file that fails to open and names it if it still cannot; a picture tab asks again (up to 4 times) if its picture hangs or does not load.

## [0.2.25] - 2026-12-06

### Fixed
- **Update now** failed with "unknown option: -y": the installer now accepts `-y`, and Kempt no longer sends it. The administrator password window shows a short command instead of a long one with settings in it.

## [0.2.24] - 2026-12-06

### Added
- **Screenshot and picture markup** (Tools → Screenshot, Alt+Shift+S, the welcome screen, or **Mark up** on any picture tab): capture a screen or window into a tab and mark it up. One letter per tool: V select, R rectangle, H highlight, A arrow, L line, P pencil, T text, N numbered step, B blur, X black box, C crop; 1-7 colours; Ctrl+Z / Ctrl+Y; Ctrl+C copies; Ctrl+S saves a PNG. Blur and black boxes really replace the pixels, and the saved picture has no camera or location data.
- **Go to line** (and Go to row) is a slim bar at the top instead of a dialog, and now works in the editor.
- **Interactive guide** has a Screenshot topic.

### Changed
- **JSON tree search** matches pieces of names (`addr.stre` finds `address.street`); the two expand/collapse buttons are one toggle.
- **Settings → Features** is grouped (Files, Panels, Data tools) in cards like the other pages; the update message no longer repeats the version.
- **JSON query, schema, convert and redact** moved from the Tools menu to a `{ }` Data button on the file's own toolbar.

### Fixed
- The interactive guide card opened half off the bottom of the window.

## [0.2.23] - 2026-12-06

### Fixed
- **Update now works for a copy installed for all users** (in /usr/local): a password window (pkexec on Linux, the system dialog on macOS) asks once. Without one it points to the terminal command.

## [0.2.22] - 2026-12-06

### Changed
- **New dark theme from the logo**: deep navy with the logo's cyan as the accent. The old neutral grey is still there as **Graphite** (Settings → Appearance).
- **Tools menu**: JSON query, JSON schema, Convert and Redact only appear when a file is open (Decode, the panels and the compare tools are always there).
- **Save as** has its own icon (a disk with a pencil) instead of a download arrow.

## [0.2.21] - 2026-12-06

### Added
- **Interactive guide** (Help → Interactive guide, Settings, or the welcome screen): eight hands-on topics on small sample files. The real button is outlined, "Show me" does the step, nothing in the page moves, and the samples close with the guide. The introduction and Help text now cover the new features.
- **Update now** (Settings → About): when a newer version exists, one button downloads, checks and installs it with the project's own installer, then offers to restart. A copy installed for all users, or built from source, is told to use the terminal command instead.

## [0.2.20] - 2026-12-06

### Added
- **More built-in formatters**: SQL, CSS/SCSS/Less, HTML, YAML, TOML and Markdown format with nothing installed (JSON, JSONL and XML as before). Broken input is refused, never damaged.
- The formatter libraries are built for size, which keeps the program about 0.6 MB smaller; JSON and log handling stays at full speed.
- **Filters can be "or"**: click `and` between two conditions to switch to `or` (any condition matches).
- **JSON path search finds nested keys**: `address.street` also inside lists, `address.city=spring` checks the value too.
- **Tools menu is grouped** (Panels, Compare, JSON and data) and the Formats help lists each tool once with what it formats.
- **Edit cells in table view**: double-click a cell (or F2 / Enter) and type; Enter saves and moves down, Tab moves right, Esc cancels. Only that field of that line changes (quotes and separators handled), filters and sorting stay, Ctrl+Z undoes it.
- **JSON tree finds paths**: type `address.street` or `roles[0]` in the find box to jump straight to that node.
- **Version under the Kempt name** (top left; click it for About).
- **Cleaner screens**: the toolbar is icons only (the tooltip names each button), no hint text in the Open dialog or under the Wrap button in table view, and the Filter and Sort bars are tidied (Apply first, then Add and Clear), and the wrapped-line bar no longer shows above the JSON tree.
- **New tooltip**: follows your theme, soft rounded card, never moves the page. The Open dialog's parent-folder, home and sort buttons now have their own icons, and the sort button says which way it sorts.

## [0.2.19] - 2026-12-05

### Fixed
- A plain `cargo build` now checks this project's repository for updates (it said the update address was not set up).

### Changed
- **Updates live in Settings, About**: the result of the check, *Check for updates* and the install command are there; a small dot on the Settings button shows a newer version. No popup; General keeps only the on/off switch.

## [0.2.18] - 2026-12-05

### Added
- **Restart after an update**: when a new version was installed while Kempt is running, it says so (status bar and a note) and offers *Restart now*; it comes back on the same address.
- **Open dialog sorting** by name, size, modified time or type, with the modified date shown.

### Fixed
- The compare edit box showed only the end of a long line; it now starts at the beginning.
- Ctrl+Z / Ctrl+Y now work from the compare edit box, the compare view and the file editor, and a line typed in the compare can be undone.

## [0.2.17] - 2026-12-05

### Added
- **New-version notice, asked once**: Kempt asks whether it may check for a newer release and then checks at start (at most twice a day). Read-only, fixed address, nothing about you or your files is sent; the answer is validated. Off = never online.
- **One installer for every system**: the one-line installer now also works on macOS and non-Debian Linux (archive install under `~/.local`, checksum-verified, test-run before install), not only Debian/Ubuntu.

### Changed
- The update repository can no longer be chosen in Settings (fixed address).

## [0.2.16] - 2026-12-04

### Added
- **Log overview** (Overview button in the log tools row, under Find): errors, warnings and other lines over time as a bar chart (click a bar to go there), and the messages that repeat the most (numbers and ids are ignored when grouping), with the first and last line of each.
- **Bookmarks** in the viewer: Ctrl+F2 marks or unmarks the current line, F2 and Shift+F2 go to the next and previous one (plain F2 still renames the tab when there are no bookmarks). Marked lines are drawn with an amber edge; the status bar shows the count.
- **JSON schema** (Tools menu): checks the open JSON file against a schema taken from another open tab, a file, or pasted text (drafts 4, 7 and 2020-12 keywords, local $ref). Every problem shows its path and line; click to go there. A JSON Lines file is checked line by line.
- **Convert** (Tools menu): JSON list to CSV, CSV to JSON records (separator detected, numbers optional), JSON list to JSON Lines and back. The result opens in a new tab; the original is unchanged.
- **Copy JSON path** (Ctrl+Alt+C): copies the path of the current line, for example `$.items[3].name`.
- Lite mode has two new switches, JSON schema and Convert.

## [0.2.15] - 2026-12-02

### Added
- **Find bar redesigned**: a wider box; with two or more words an "Any word / All words" switch appears (Alt+A) and the words show as chips (click a chip to drop that word); the Aa / ab / .* / "" options sit together and light up when on. Short tips appear under the box when nothing is found, or when regex is on with plain words, each with a button that fixes it (Match any word, Turn off regex, Turn off Whole word or Match case).
- **Log tools (go to time, extract range) read more log layouts**: nginx/Apache `27/Nov/2026:10:30:15`, syslog `Nov 27 10:30:15`, day-first `27.11.2026 10:30:15`, a Unix time in seconds or milliseconds, and an ISO time after a level, host or thread name (`INFO 2026-11-27 10:30:15`).

### Fixed
- Multi-word search: extra spaces or tabs inside a phrase or quoted words now match any run of white space, so "Payload    8837 bytes" (copied from an aligned log) finds "Payload 8837 bytes" and the other way round.
- Decode footer no longer says a JWT's signature is never checked (it is, when you enter the secret).
- Restored the 0.2.13 launch code (`alive` file, tab hand-over timing) that an old package had overwritten after 0.2.14.

## [0.2.14] - 2026-12-01

### Fixed
- Open file dialog: a folder opens with a double-click on every desktop (a click no longer rebuilds the list, so the second click is not lost). Select a folder and press Enter, or press Open, to go into it.


## [0.2.13] - 2026-12-01

### Fixed
- Starting Kempt again from the Apps menu while it is already open no longer opens another tab on every click: it uses the open one and brings its browser window to the front.
- The header icons (Open, Tools, Help, Settings) are one size and shape, flat, in one line with the same hover; the Tools button lost its drop-down arrow and square outline.

### Fixed
- Starting Kempt again from the Apps menu while it is already open no longer opens another tab on every click: it uses the open one and brings its browser window to the front.
- **Reopen closed tab**: right-click a tab to bring back the file (or tool) you closed last, or pick from the recently closed list. The list is kept between runs.
- The calendar has one **+ New** button; the separate **+ Meeting** button opened the same dialog (choose the type there).
- Menus, drop-downs, dialogs and buttons share one look: the same corners, hover colour and focus ring; the lists of drop-downs follow the dark or light theme.

### Fixed
- Starting Kempt again from the Apps menu while it is already open no longer opens another tab on every click: it uses the open one and brings its browser window to the front.
- A click in the empty space below the last line of the editor puts the cursor at the very end of the text.
- Drop-down lists in the calendar's event dialog no longer cut off the bottom of their text.

### Fixed
- Starting Kempt again from the Apps menu while it is already open no longer opens another tab on every click: it uses the open one and brings its browser window to the front.
- **Wrap** now wraps long lines inside the editor for small files (the line numbers follow the wrapped rows); big files keep the panel under the file that shows the current line wrapped.
- The New file button is a “+” right after the last tab. Header icons (Tools, Help, Settings) no longer show words. The About page shows the real Kempt logo.
- **Close all tabs** (and Close other tabs): right-click a tab, or press Alt+Shift+W. One question lists the tabs with unsaved changes.

### Fixed
- Starting Kempt again from the Apps menu while it is already open no longer opens another tab on every click: it uses the open one and brings its browser window to the front.
- A double-click on a tab's close button no longer dismisses the “Unsaved changes” question the instant it appears, and a double-click on New (or a held Alt+N) makes one file, not several.
- Hover text on the toolbar icons is shorter (for example “New file (Alt+N)”, “Find & replace (Ctrl+F)”).
- Clicking Kempt in the Apps menu while another app covers a browser whose front tab is not Kempt is quicker (about 1.4 s instead of 3.7 s).

### Fixed
- Starting Kempt again from the Apps menu while it is already open no longer opens another tab on every click: it uses the open one and brings its browser window to the front.
- Restarting Kempt while its tab is open no longer opens a second tab beside it: the open tab reconnects by itself (same address), so a new tab is opened only if none comes back within a few seconds.
- Clicking Kempt in the Apps menu right after the Kempt tab came to the front no longer opens a new tab (the server forgot the tab for a few seconds after a quick “tab is visible” signal).

### Fixed
- Starting Kempt again from the Apps menu while it is already open no longer opens another tab on every click: it uses the open one and brings its browser window to the front.
- When Kempt's tab is behind another tab of the same browser window, Kempt now steps through that window's tabs (Ctrl+Tab, needs xdotool) to the Kempt tab instead of opening a second one.
- A Kempt tab that has unsaved changes is no longer closed or wiped when Kempt moves to a newer tab (that triggered the “Leave site?” box); it stays as it is with a note.
- The Debian package now recommends wmctrl and xdotool, which Kempt needs on Linux/X11 to bring its window to the front.

## [0.2.12] - 2026-11-30

### Changed
- The introduction is now animated: a small looping scene for each step, and slides that glide in. Motion is limited to cheap transforms, exists only while the introduction is open, and is off when the system asks for reduced motion.

### Fixed
- Starting Kempt from the applications menu now brings its browser window to the front (Linux/X11 with wmctrl or xdotool): it keeps trying while the browser starts, checks that the window really got the focus, and logs what it did to launch.log. It no longer picks another browser window that merely has a page titled “Kempt”.

### Fixed
- The Debian/Ubuntu one-line installer no longer looks frozen on a slow connection: it shows a live “Contacting GitHub 12s” line and gives up with a clear message after a time limit.

### Added
- Decode can also encode a JSON object as a JWT, signed (HS256) when a secret is given, and checks a pasted token's signature against a secret.

### Added
- **Decode** (Tools menu): paste or select text and see it decoded as base64, JWT (header, payload, times), URL-encoding, hex, escapes or a Unix timestamp. Runs in the page; nothing is sent anywhere.
- **Redact a copy**: makes a copy of a file with emails, IP addresses, passwords, tokens, keys, card numbers and your own words masked. Streams, so a huge file does not grow memory. The original is never changed.
- **JSON query**: filter a JSON file with a path such as `.items[?(@.price > 10)].name`; JSON Lines files of any size are queried line by line.
- **Compare folders**: two folders side by side, showing what differs and what exists on one side only; click a file to compare or open it.
- winget and Scoop manifests are generated for every release and attached to it.

### Changed
- JSON key order is kept as in the file when results are shown (the structural compare still ignores key order).

## [0.2.11] - 2026-11-28

### Fixed
- Kempt now raises the browser window when a double-clicked file opens in it while another program covers it (Linux/X11 with wmctrl or xdotool; no key presses are sent; KEMPT_RAISE=0 turns it off).

## [0.2.10] - 2026-11-28

### Fixed
- Double-clicking a file again right after Kempt opened now brings a fresh tab forward when you have switched to another browser tab (before, the file was added to the hidden tab and nothing came to the front for about 20 seconds).

## [0.2.9] - 2026-11-28

### Fixed
- Open dialog no longer shows a folder you did not ask for when its first (slow) listing arrives after you typed a path.

### Fixed
- Opening a pipe, device or socket as a file is refused instead of waiting on it forever. Settings, notes and the launch log are written readable by you only. Closing a big file gives its memory back at once.
- New automated checks: junk requests against every route, damaged and hostile files, script-injection payloads, file permissions and 16-thread load (tests/test_fuzz_api.py, test_fuzz_files.py, test_xss.py, test_perms.py).

### Fixed
- Several double-clicks while the browser is starting now open a single tab: exactly one launch opens the browser, the others wait and hand their file to it, and a big file is read only once.

### Fixed
- Double-clicking a file that is already open switches to its tab instead of adding a second copy, and the page starts listening for double-clicked files immediately (faster when the browser was just started).

### Fixed
- Double-clicking several times while the browser is still starting adds the files to the tab that is loading, instead of opening one tab per click.
- Rows that fail to load while a page is still starting are tried again, and a tab that loaded in the background draws itself when you switch to it (it could stay blank).
- `scripts/release.sh` no longer stops silently when a local tag differs from GitHub's; it fetches tags with force and says what failed.

## [0.2.8] - 2026-11-28

### Fixed
- Each `kempt gui <file>` launch writes one line to `launch.log` in the config folder (handed to the open window, or why not), to help track down double-clicks that seem to do nothing.

### Fixed
- Double-clicking a file while the Kempt tab is hidden behind other browser tabs now opens a new browser tab that comes to the front, instead of opening the file in the hidden tab where nothing seemed to happen.

### Fixed
- A file cut shorter or regenerated under the same name while open no longer crashes Kempt (blank window); it asks you to reopen the file instead.
- A file deleted or renamed while Kempt runs is no longer brought back as an empty tab when the window reloads or reconnects.

### Added
- Log tools in the Find box (⏱): level chips, go to a time (binary search), extract a time range into a new tab, and named saved searches. All on demand.

## [0.2.7] - 2026-11-28

### Added
- **First-run introduction**: a seven-step tour of what Kempt can do, shown once to new users (not to anyone who already has recent files) and available later from Settings → About, Help and the welcome screen.
- **Same address after a restart**: Kempt reuses its last port and access token when that port is free, so a link from the browser history or a bookmark opens again after Kempt was restarted. Settings → General → *Keep the same address between runs* (on by default) turns it off. The token is kept in a private file (`address.json`, owner-only) outside the settings backup. `--port` is unchanged.

## [0.2.6] - 2026-11-27

### Fixed
- **Paste & compare**: Beautify, Beautify both, Clear, Swap and Paste can now be undone with Ctrl+Z, and each side has an Undo button.

## [0.2.5] - 2026-11-27

### Added
- **Lite mode** (Settings → Features): switch off the parts you do not use (files, Compare, Paste & compare, Checklist & notes, Calendar, World clock). They disappear from the menus, welcome screen and shortcuts and are not started; with one thing left Kempt opens straight into it. Presets: Everything, Files only, Just the clock, Clock + calendar, Checklist only.
- **Settings redesign**: a larger window with a search box, switches instead of tick boxes, cards for each group and new *Calendar & tools* and *Features* pages.
- **Welcome screen** counters: files opened this week, largest file, JSON files fixed and comparisons made (kept only on this computer), and a "Restore them" link when the last session had tabs.
- **Windows one-line installer**: `irm https://github.com/infrahomeserver-max/kempt/releases/latest/download/install.ps1 | iex` (checks the download against `SHA256SUMS`, adds "Open with Kempt").

### Changed
- **Big files open much faster on Windows.** Files of 64 MB and over are opened directly instead of being copied first (a 766 MB log no longer waits for a 766 MB copy). Saving over such a file needs Save As and says so.
- The line index is built in parallel on all cores (about 25 % faster to open a 766 MB log with two cores; more with more cores).
- Calendar, clock and reminder settings moved to *Calendar & tools*.

### Fixed
- **Tabs and unsaved edits are no longer lost** when the browser page is discarded or reloaded (for example after the laptop sleeps): the page takes the open files back from the running program.
- Flaky welcome-screen and find-mode tests on slow CI machines.

## [0.2.4] - 2026-11-27

### Added
- New landing page (dark and light designs) with recent files, pinned files and "restore last session".
- Opening a file from the command line while Kempt is running now adds it to the open window (drag and drop supported too).
- Compare any two open tabs (Ctrl+click, or right-click "Compare with...").
- Same-word highlighting when text is selected.
- Optional desktop notification and tab flash when a new file arrives.

### Fixed
- Selection colour no longer hides text in the editor.
- Windows installer now shows the correct version.

## [0.2.3] - 2026-11-27

### Added
- **Compare open tabs**: Ctrl+click (or Shift+click) two or more file tabs to select them, then press Compare in the bar that appears (with more than two, the first is compared with each of the others). Right-click a tab for "Compare with…", listing the other open files. Unsaved edits are included.
- **Same word highlighted everywhere**: select a word (double-click) in the viewer, editor, table, compare or notes and every other place it appears on screen is highlighted.
- **Open more files in the same window.** Double-clicking (or running `kempt gui`) on a second file now adds it as a new tab in the Kempt window that is already open, instead of a new browser tab, so two files can be compared. If no window is open, a browser tab opens as before.
- **Drag & drop**: drag files into the Kempt window to open each in a new tab. When the browser does not reveal the file's location, a copy is opened; Save then asks where to put it.

## [0.2.2] - 2026-11-25

### Changed
- **New logo**: a K with circuit lines. It is used for the browser tab icon, the app header and welcome screen (a light-tile version is shown in the light theme), the tray icon, the Linux, Windows (`.ico`) and macOS (`.icns`) icons and the README header.
- **New** (Alt+N) opens an empty `untitled.txt` at once, with no dialog. The folder, file name and extension chips are asked when you first save it (Ctrl+S); an existing name asks before it is replaced.
- Tabs of files show the unsaved dot once (it was shown twice).
- Closing one dialog no longer takes the keyboard focus away from the next one that opens (Esc and Enter work in it).

### Added
- Typing JSON or XML into an unsaved `untitled.txt` names it `.json` / `.xml` by itself, so it is coloured and Format and Fix work. Renaming a tab or choosing another extension in Save now also changes the editor's colours (they used to stay plain).
- **Rename a tab**: double-click its name or press F2. An unsaved file just changes its name (the extension changes its colours and tools); a file on disk is renamed in its folder and never over another file.

## [0.2.1] - 2026-11-25

### Added
- `install.sh` release asset: one-line install or clean reinstall of the newest `.deb` (amd64 / arm64) with a live download progress bar (percent, size, speed, ETA), verified against `SHA256SUMS`, `--purge` to start from a first-run state, `--version vX.Y.Z` to pin. The release job now checks the checksums and unpacks every `.deb` before publishing.
- **Paste & compare** (Tools menu, Alt+P): paste text into two panels, **Beautify** JSON or XML on either side (broken JSON is repaired), and **Compare** them in the usual diff tab, with no file saved anywhere. Ctrl+Enter compares; Swap, Copy, Clear and Paste buttons on each side.

## [0.2.0] - 2026-11-24

### Added
- More settings: accent colour, code font, 12/24-hour clock, working hours for meetings, checklist sort and ticked items, wrapped-line pane, hidden files in Open, and **Reset preferences**. About shows the version; Help → Formats shows which formatters are installed.
- One **Tools** menu in the top bar (Clock, Calendar, Checklist); the second Compare button is gone (use the toolbar's Compare with…).
- Pictures (PNG, JPG, GIF, WebP, BMP, SVG, ICO, AVIF) and **PDF** open in a viewer tab; Word (.docx), OpenDocument (.odt, .odp, .ods) and PowerPoint (.pptx) open as read-only text.
- Date format setting (default YYYY/MM/DD) with a new date and time picker used everywhere; a shared time-zone search that shows offsets and understands cst, cdt, cst6cdt, central, -6 and more.
- Checklist: sort by date, importance, newest or A–Z; Clear done says when there is nothing to clear.
- Folders and files have different, per-type colours in the file picker.
- Table and Fix are only enabled for files they apply to (Alt+T still forces the table).
- Wrap pane for long lines (Alt+Z), selected-lines count in the status bar, a clearer "Changes" button, and a calmer light theme.
- Help has a Formats tab listing every language Kempt can format.
- Notes and the checklist are stored encrypted (AES-256-GCM); the key is a separate owner-only file. `kempt notes-export` prints them as JSON.
- Notes need some text to be kept. The checklist no longer has its own calendar: it lists what is coming up, and Calendar opens from its button.
- Calendar: **drag an event** to another day (month view) or another day and time in 15-minute steps (week and day views); all-day events move by whole days. Dragging one occurrence of a repeating event moves only that one; Esc cancels a drag.
- Calendar: **Export** in the toolbar downloads every event as one `.ics` file (titles, places, notes, all-day, repeat rules, skipped days and reminders) that Google Calendar, Apple Calendar and Outlook import.
- Calendar: choose the first day of the week (Settings), meetings in their own colour, and a **Find a time** tab inside every event that marks free times for all your zones. The meeting finder is gone from the clock.
- Company holidays: add row above the list; choose the date format in Settings.
- Find: a pasted phrase is searched as one phrase; **Ctrl+E** adds the selected word to Find.
- Help is a compact three-tab view, and every main shortcut can be changed there.
- Panels (clock, calendar, checklist) have their own tab border and their top-bar button lights up while open.
- More formatter languages: Go, Rust, TOML, Lua, Terraform (tools you install), plus C#, Protobuf, MDX and more.
- World clock: live seconds, a big clock for your first zone, full-width layout, draggable sections (or Alt+Up/Down), a calendar in the meeting finder, and short zone names (IST, CST, EST, PST, CET and more; `cst6cdt`-style names are understood).
- Company holidays: add, import, scope to a country, hide built-in ones, and choose your weekend days.
- Checklist redesign: grouped by Overdue, Today, Tomorrow, This week, Later, No date and Done; quick Today/Tomorrow/Next week chips, important star, search, and a month calendar plus a "Coming up" list that includes calendar events.
- Notes: keep many notes, each with a title, a list and search. The old single scratchpad becomes the first note.
- Top bar buttons carry words on wide windows. Diff gutter buttons are smaller. No scrollbar in the tab bar.
- Built-in calendar (Alt+L): Day, Week, Month, Year and Schedule views, repeating events, per-event reminders, and checklist items shown on their day. Stored locally in `calendar.json`; the view code is a separate reusable file.
- New file can start in memory and is written only on the first Save.
- Fix unescapes backslash-escaped JSON and expands JSON stored inside string values.
- spreadsheet binary workbooks (`.xlsb`) open like `.xlsx`, one tab per sheet.
- Open dialog: folders are amber and bold, files plain. No stray scrollbar in the tab bar.
- Meeting finder: neighbouring free times are joined into one block; the rare options are folded away.
- Help lists the terminal commands.

### Fixed
- Log viewer: dragging a selection past the top or bottom edge now scrolls and keeps selecting; Shift+click and Shift+drag extend the selection even after scrolling away from the starting point; Ctrl+C / Copy copies the whole range.
- Find: Next / Previous now paint the current match in a distinct orange so you can tell which hit is selected.
- A repeating calendar event that ends **on a date** now includes that last day (timed events used to stop one day early).

## [0.1.0] - 2026-11-09

First public release.

- Streaming JSON/XML formatter, memory-mapped log viewer, Fix for broken JSON/XML, side-by-side compare.
- Browser GUI (`kempt gui`) with tabs, find/replace, tables, tools, dark/light themes; fully offline.
- World clock: DST badges and comparison, clock-change alerts, meeting finder (any zone), working hours with weekend/holiday shading.
- Checklist and reminders: repeating reminders, Work/Personal categories, notes.
- Settings: appearance, editor, startup, browser auto-detect; backup export/import.
- Log viewer: double-click, triple-click and drag selection and Ctrl+F work reliably (selection survives the word highlight; a plain click no longer redraws lines mid-drag).
- Find: typing no longer makes the view jump per letter or the match counter flicker; the view moves only when typing pauses and never when a match is already on screen.
- Opt-in update check; packages: .deb (amd64/arm64), tar.gz, Windows zip; apt/Homebrew publishing scripts.
