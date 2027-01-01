<h1 align="center">Kempt</h1>

<p align="center"><b>View, search, fix and compare big JSON, XML, CSV and log files.</b><br>
One small program (a 4 to 5 MB download, about 12 MB on disk) · works offline · Linux, macOS and Windows</p>

<p align="center">MIT licence · no account, no cloud, no telemetry</p>

---

## What you get

| | | |
|---|---|---|
| **Open huge files**<br>A 325 MB log shows its first rows in about 0.2 s | **Find**<br>Several words at once (AND / OR), exact phrases, regex, only the matching lines | **Format and repair**<br>One button: indents any size, and repairs broken JSON and XML |
| **Compare**<br>Two files side by side, copy any changed line, undo, save | **More built in**<br>Tables, Markdown / HTML / JSON-tree views, pictures and PDFs, world clock, calendar, checklist | **Private**<br>Everything stays on your computer; the interface works offline |

Kempt has a graphical interface in your browser (`kempt gui`), a terminal viewer and a command line for scripts and CI.

## How it works

```mermaid
flowchart LR
    A([Open a file]) --> B[Find and filter]
    B --> E[Format, repairs if broken]
    E --> F[Compare]
    F --> G([Save])
```

## Five keys to start

| Do this | Press |
|---|---|
| Open a file | <kbd>Ctrl</kbd> + <kbd>O</kbd> |
| Find | <kbd>Ctrl</kbd> + <kbd>F</kbd> |
| Format | <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>F</kbd> |
| Next change in a comparison | <kbd>F7</kbd> |
| Help and every shortcut | <kbd>F1</kbd> |

## How this page is ordered

Read it in this order. Each part says what it is for, so you can skip to the one you need.

| Part | Name | Read it when you want to |
|:---:|---|---|
| **A** | [Get Kempt](#part-a-get-kempt) | download, install, start, update or remove it |
| **B** | [Use it](#part-b-use-it) | open a file, search, fix, format, compare, use tables, the clock and the checklist |
| **C** | [Reference](#part-c-reference) | look up a setting, a shortcut, a command or a speed |
| **D** | [Help](#part-d-help) | fix a problem, check a limit, read how privacy works |
| **E** | [Project](#part-e-project) | build it, test it, release it, contribute |

> [!TIP]
> New here? Read **Part A**, then the first four sections of **Part B**. That is all you need to start.

---

# Part A: Get Kempt

Order: [1 Download](#1-download-and-verify) → [2 Install](#2-install) → [3 First run](#3-first-run) → [4 Update](#4-update) → [5 Uninstall](#5-uninstall) → [6 Platforms](#6-supported-platforms) → [7 Optional formatters](#7-optional-formatters-for-other-languages)

## 1. Download and verify

```mermaid
flowchart TD
    S{Your system} -->|Windows| W[windows-x86_64.zip]
    S -->|Ubuntu, Debian, Mint| D[.deb file]
    S -->|Other Linux| L[linux tar.gz]
    S -->|Mac| M[macos tar.gz]
    S -->|Old or unusual| R[src tar.gz]
```

The easy way is the one-command install in section 2. To download a file yourself, open the project's **Releases** page on GitHub, pick the newest version, then *Assets*.

| You use | Works on | Download this file | Size |
|---|---|---|---:|
| Ubuntu, Debian, Mint, Pop!_OS, normal PC | Ubuntu 22.04+, Debian 12+, Mint 21+ | `kempt_0.2.95-1_amd64.deb` | 3.8 MB |
| Ubuntu / Debian on ARM (Raspberry Pi 4/5 64-bit, ARM servers) | same | `kempt_0.2.95-1_arm64.deb` | 3.3 MB |
| Fedora, RHEL, openSUSE, Arch, other Linux (PC) | Fedora 36+, RHEL-family 9+, current openSUSE and Arch | `kempt-0.2.95-linux-x86_64.tar.gz` | 5.1 MB |
| Other Linux on ARM | same | `kempt-0.2.95-linux-aarch64.tar.gz` | 4.8 MB |
| Mac with Apple chip (M1, M2, M3, M4) | macOS 11 Big Sur and newer | `kempt-0.2.95-macos-arm64.tar.gz` | 5.3 MB |
| Mac with Intel chip | macOS 11 Big Sur and newer | `kempt-0.2.95-macos-x86_64.tar.gz` | 5.5 MB |
| Windows (PC) | Windows 10 and 11 (Windows 11 on ARM through emulation) | `kempt-0.2.95-windows-x86_64.zip` | 3.9 MB |
| Build it yourself | anything with Rust 1.85+ | `kempt-0.2.95-src.tar.gz` | source |

Older systems (Ubuntu 20.04, Debian 11, CentOS 7, Alpine) need the source file: `./install.sh` builds it for you.

Not sure about your CPU? Linux/macOS: run `uname -m` (`x86_64` = PC/Intel, `aarch64` or `arm64` = ARM). Windows: Settings → System → About.

**Check the download (recommended).** Every release has a `SHA256SUMS` file. Put it in the same folder as the download, then:

```bash
# Linux
sha256sum --ignore-missing -c SHA256SUMS
# macOS
shasum -a 256 -c SHA256SUMS 2>/dev/null | grep kempt-0.2.95
```
```powershell
# Windows PowerShell: compare this value with the line for your file in SHA256SUMS
Get-FileHash .\kempt-0.2.95-windows-x86_64.zip -Algorithm SHA256
```
You want `OK` (Linux/macOS) or identical text (Windows). If it differs, download again and do not install it.

## 2. Install

Kempt installs a few files and stores nothing else, so it can be removed completely. You never need to be an administrator except for the optional all-users installs.

**Jump to your system:**
[**Ubuntu / Debian**](#21-ubuntu-debian-linux-mint-pop_os-deb-package) · [**Other Linux**](#22-other-linux-fedora-rhel-opensuse-arch) · [**macOS**](#23-macos) · [**Windows**](#24-windows) · [**Build from source**](#25-build-from-source)

Every command box has a **copy button** at its right edge. Boxes hold only commands, so copy one whole and paste it. The explanations are outside the boxes.

### Quick install: one command

> [!IMPORTANT]
> **One command per system. Copy the box, paste it, press Enter.** It downloads Kempt only (4 to 5 MB, about 12 MB on disk), checks it, installs it. No other program, no administrator prompt for the per-user install.

#### Windows, option 1: PowerShell command (close Kempt first)

1. **Install**
```powershell
irm https://github.com/infrahomeserver-max/kempt/releases/latest/download/install.ps1 | iex
```
2. **Start** from the Start menu, or in a **new** PowerShell window
```powershell
kempt gui
```
3. **Remove**
```powershell
& "$env:LOCALAPPDATA\Programs\Kempt\uninstall.cmd"
```

#### Windows, option 2: setup program (double-click, no PowerShell)

1. **Download** [Kempt-Setup.exe](https://github.com/infrahomeserver-max/kempt/releases/latest/download/Kempt-Setup.exe)
2. **Run** it with a double-click. If Windows says "unknown publisher", choose **More info**, then **Run anyway**.
3. **Start** from the Start menu.
4. **Remove**: Settings, Apps, Installed apps, Kempt, Uninstall.

#### Ubuntu, Debian, Mint, other Linux, macOS (terminal)

1. **Install**
```bash
curl -fsSL https://github.com/infrahomeserver-max/kempt/releases/latest/download/install.sh | bash
```
2. **Start** (if `kempt` is not found, open a **new** terminal first)
```bash
kempt gui
```
3. **Remove**, Ubuntu, Debian, Mint (installed as the `.deb`)
```bash
sudo apt remove kempt
```
3. **Remove**, other Linux and macOS
```bash
kempt-uninstall
```

The uninstaller lists what it will delete and asks before it removes anything else it installed. Your settings, notes and calendar are kept unless you say so.

More options for the Linux and macOS installer.

Clean reinstall that also deletes your Kempt settings and notes:
```bash
curl -fsSL https://github.com/infrahomeserver-max/kempt/releases/latest/download/install.sh | bash -s -- --purge
```

A particular release, not the newest:
```bash
curl -fsSL https://github.com/infrahomeserver-max/kempt/releases/latest/download/install.sh | bash -s -- --version v0.2.95
```

Read the script before running it:
```bash
curl -fsSLO https://github.com/infrahomeserver-max/kempt/releases/latest/download/install.sh
bash install.sh
```

Windows: to skip the right-click entry, add `-NoContextMenu`:
```powershell
& ([scriptblock]::Create((irm https://github.com/infrahomeserver-max/kempt/releases/latest/download/install.ps1))) -NoContextMenu
```

If you prefer to download the file yourself first, use the steps for your system below.

### 2.1 Ubuntu, Debian, Linux Mint, Pop!_OS (.deb package)

Needs Ubuntu 22.04 or newer, Debian 12 or newer (any release with glibc 2.34+).

**Install** the downloaded file (PC, 64-bit):
```bash
cd ~/Downloads
sudo apt install ./kempt_0.2.95-1_amd64.deb
```
On an ARM machine (Raspberry Pi 4/5 64-bit, ARM servers) use the other file:
```bash
cd ~/Downloads
sudo apt install ./kempt_0.2.95-1_arm64.deb
```
**Check and start:**
```bash
kempt --version
kempt gui
```
`kempt --version` should print `kempt 0.2.95`; `kempt gui` opens Kempt in your browser. You can also start it from the application menu ("Kempt").

**Good to know**
- Keep the `./` in front of the file name; without it `apt` looks for a package in the online lists instead of your file.
- It installs `/usr/bin/kempt`, an application-menu entry, an icon and the documentation. You can also double-click the `.deb` in the file manager and press *Install*.

To remove it, see [section 5](#5-uninstall).

### 2.2 Other Linux (Fedora, RHEL, openSUSE, Arch)

**Install** the downloaded file (PC, 64-bit). It installs for you only, into `~/.local`, without `sudo`:
```bash
cd ~/Downloads
tar xzf kempt-0.2.95-linux-x86_64.tar.gz
cd kempt-0.2.95-linux-x86_64
./install.sh
```
On an ARM machine, use `kempt-0.2.95-linux-aarch64.tar.gz` and the folder `kempt-0.2.95-linux-aarch64` instead.

To see first what the installer found and what it would do, without changing anything, run `./install.sh --dry-run` before `./install.sh`.

**Check and start.** Open a new terminal, then:
```bash
kempt --version
kempt gui
```
If it says *command not found*, add `~/.local/bin` to your PATH once:
```bash
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.bashrc && source ~/.bashrc
```

**For everyone on the machine,** run `sudo ./install.sh --system` instead (it installs into `/usr/local`).

To remove it, see [section 5](#5-uninstall).

### 2.3 macOS

Needs macOS 11 (Big Sur) or newer.

**Install** the downloaded file. This is for a Mac with an Apple chip (M1 to M4):
```bash
cd ~/Downloads
tar xzf kempt-0.2.95-macos-arm64.tar.gz
cd kempt-0.2.95-macos-arm64
./install.sh
```
On a Mac with an Intel chip, use `kempt-0.2.95-macos-x86_64.tar.gz` and the folder `kempt-0.2.95-macos-x86_64` instead.

**Check and start.** Add the program folder to your PATH once, then:
```bash
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc && source ~/.zshrc
kempt --version
kempt gui
```
**Good to know**
- The installer also creates `~/Applications/Kempt.app`, removes the download quarantine flag and ad-hoc signs the binary.
- The program is **not notarised by Apple**. If macOS still says it cannot verify the developer, right-click `Kempt.app` → *Open* → *Open*, or run:
```bash
xattr -dr com.apple.quarantine ~/.local/bin/kempt
```

To remove it, see [section 5](#5-uninstall).

### 2.4 Windows

Needs Windows 10 or 11 (64-bit).

**Option A, one command (PowerShell).** See [Quick install](#quick-install-one-command) above. It includes the right-click "Open with Kempt" entry.

**Option B, from the downloaded zip:**

1. Right-click the downloaded zip → **Extract All…** (do not run it from inside the zip).
2. Open the extracted folder and **double-click `install.cmd`**. (Or in PowerShell, from that folder: `.\install.ps1`.) No administrator rights are needed; it installs to `%LOCALAPPDATA%\Programs\Kempt`.
3. Open a **new** terminal window (PATH changes only reach new windows) and run `kempt --version`, or use the **Kempt** entry in the Start menu.

**Good to know**
- Windows SmartScreen may warn "Windows protected your PC" because the program is not code-signed. Choose *More info* → *Run anyway*.
- Options for `install.ps1`: `-ContextMenu` adds "Open with Kempt" to the right-click menu, `-System` installs for all users (run PowerShell as administrator), `-DryRun` previews.

To remove it, see [section 5](#5-uninstall).

### 2.5 Build from source

Needs Rust 1.85+ and a C compiler (`build-essential` on Ubuntu, Xcode command-line tools on macOS).

```bash
git clone https://github.com/infrahomeserver-max/kempt.git
cd kempt
cargo build --release
./target/release/kempt --version
```
Or unpack `kempt-0.2.95-src.tar.gz` instead of cloning. The program is `target/release/kempt`. On Linux and macOS you can also install it:
```bash
./install.sh
```
`./install.sh` on its own also builds from source when no prebuilt binary suits your system (for example Alpine or very old distributions).

### 2.6 apt and Homebrew (when published)

If the maintainer has published the package repositories (see [Publishing](#publishing-updates-apt-and-homebrew)), you install and update with your normal tools.

Ubuntu / Debian (the repository address and key come from the project's Releases page):
```bash
sudo apt update && sudo apt install kempt && sudo apt upgrade
```
macOS or Linux with Homebrew:
```bash
brew tap infrahomeserver-max/kempt && brew install kempt && brew upgrade kempt
```

### Installer options (Linux / macOS)

| Option | Meaning |
|---|---|
| `--user` / `--system` / `--prefix DIR` | where to install (default `~/.local`, or `/usr/local` when run as root) |
| `--with-tools` | also install helper formatters (see below) |
| `--no-system-packages` | never call the package manager; only private tools |
| `--dry-run` | print the plan, change nothing |
| `--no-desktop` | skip the menu entry, icon and `Kempt.app` |
| `--build` / `--install-rust` | build from source even if a binary exists / allow installing Rust if the build needs it |

Uninstaller: `kempt-uninstall [--dry-run] [-y] [--purge-tools] [--user|--system|--prefix DIR]`. Every file and folder the installer creates is listed in `<prefix>/share/kempt/manifest.txt`; the uninstaller removes exactly those and touches nothing of yours. Running `install.sh` again upgrades in place.

## 3. First run

```bash
kempt gui                      # opens the app in your browser (a fresh tab)
kempt gui app.log              # open a file straight away
kempt gui old.json new.json    # two files open as a side-by-side comparison
kempt gui --no-open            # only print the address (use this over SSH)
```
0. The first time you start Kempt (and only if it has no recent files yet) a short **introduction** (seven steps: what Kempt is, opening files, find, fix and format, compare, the toolbar tools, settings) is shown. Use the arrow keys or Next, Skip it any time, and open it again from **Settings → About → Show the introduction**, the **Introduction** button in Help, or *Take the tour* on the welcome screen.
1. Your browser opens at an address like `http://127.0.0.1:41873/?t=…`. The long `t=` value is a private key for this session; only your browser tab knows it.
2. Press **Open** (or drag a file in) and pick a file. Huge files open in a fraction of a second.
3. Try **Find** (Ctrl+F), **Format** (it also repairs broken JSON/XML), **Compare**, and the clock and checklist buttons at the top. Press the **?** (Help) button for all shortcuts.
4. Nothing is written to your file until you press **Save**.
5. Open *Settings* (gear) to choose theme, browser, and (optionally) update checks.

On Ubuntu you can also start it from the application menu ("Kempt"). Check that everything is in order with `kempt doctor`.

## 4. Update

- **.deb:** download the new `.deb` and run `sudo apt install ./kempt_<new version>_amd64.deb` (it upgrades in place), or use `sudo apt update && sudo apt upgrade` if the apt repository is published.
- **tarball / zip:** unpack the new version and run its installer again; it replaces the old files.
- **Notice of new versions:** off unless you say yes when Kempt asks (once, on a later start). Details and the exact request are under [Privacy](#privacy-and-security); *Settings → General → Updates* switches it on or off and has *Check now*.

Your settings, notes and reminders are kept across updates. Back them up any time with *Settings → General → Backup → Export…*.

## 5. Uninstall

| System | Command |
|---|---|
| Ubuntu / Debian (.deb) | `sudo apt remove kempt` |
| Other Linux / macOS (install.sh) | `kempt-uninstall` (add `--dry-run` to preview). There is no such command after a `.deb` install: use the line above |
| Windows | Settings → Apps → Installed apps → Kempt → Uninstall, or `uninstall.cmd` in the install folder |

Not sure which one you have? Run `dpkg -S /usr/bin/kempt`: if it prints `kempt: /usr/bin/kempt` it is the `.deb` (use `sudo apt remove kempt`). If `command -v kempt-uninstall` prints a path, use that.

Your personal data (settings, notes, reminders) is a few small files in the config folder (`~/.config/kempt` on Linux, `~/Library/Application Support/kempt` on macOS, `%APPDATA%\kempt` on Windows). Delete that folder too if you want no trace left. If you enabled "start in background at login", turn it off first with `kempt autostart off`.

## 6. Supported platforms

Which systems and versions each download works on is in the table in [section 1](#1-download-and-verify).

**How well each is tested.** Linux (Ubuntu 24.04, x86_64) runs the complete automated test suite for every release, in Chromium and Firefox. The Linux binary is built against glibc 2.35, so it also runs on Ubuntu 22.04. macOS and Windows builds are cross-compiled; the Windows build's core commands and GUI server were run under Wine, and the installers' file logic is tested. They have **not yet been run on real macOS or Windows hardware** and the macOS and Windows packages are **unsigned**. The repository's CI (`.github/workflows/ci.yml`) builds and tests on real Ubuntu, macOS and Windows runners; treat a platform as verified once that is green. Real Ubuntu desktop integration (tray icon, dock, notifications) is likewise unverified.

**Browsers.** Chrome and Chromium, Firefox: tested. Edge, Brave, Vivaldi: Chromium-based, expected to behave the same, not run directly. Safari and DuckDuckGo use the system web view and were not tested.

## 7. Optional formatters for other languages

**Nothing here is needed** for JSON, JSONL, XML, logs, viewing, find, replace, format and compare. These are built in too: SQL, CSS, SCSS, Less, HTML, YAML, TOML and Markdown.

Only these languages use a separate tool. Kempt finds them if they are installed, and never installs them for you:

| Language | Tool | To get it |
|---|---|---|
| JS / TS, JSX / TSX, Vue, MDX, GraphQL, Handlebars, JSON5 | prettier | `npm i -g prettier` |
| Python | ruff | `pip install ruff` (Windows also `winget install astral-sh.ruff`) |
| Shell | shfmt | your OS package; Windows `winget install mvdan.shfmt` |
| C, C++, C#, Java, Objective-C, Protobuf | clang-format | your OS package; Windows `winget install LLVM.LLVM` (large) |
| Go, Rust, Lua, Terraform | gofmt, rustfmt, stylua, terraform | their usual installers |

The installer can add prettier and ruff privately inside Kempt's folder if you ask: `--with-tools` (Linux / macOS) or `-WithTools` (Windows). They need Node.js and Python, and they disappear with Kempt. Run `kempt doctor`, or open **Help → Formats**, to see which tools are found.


---

# Part B: Use it

Order: [Start](#start-the-interface) → [Welcome screen](#the-welcome-screen) → [Tabs](#several-files-at-once-tabs) → [Find](#find-and-replace-one-button-ctrlf--ctrlh) → [Log tools](#log-tools-the--button-in-the-find-box) → [Format and repair](#format-and-repair) → [Compare](#compare) → [Quick compare](#quick-compare-no-file-needed) → [Tables](#table-view-csv-tsv-and-other-delimited-files) → [Viewers](#viewers-markdown-html-and-a-json-tree) → [Edit](#new-file-editing-spreadsheet-files-and-syntax-colours) → [World clock](#world-clock) → [Checklist](#checklist-notes-and-reminders) → [Background](#running-in-the-background-reminders-tray-icon-own-window)

## Start the interface

Start it with `kempt gui` (more ways in [section 3](#3-first-run)), or from the application menu, or right-click a file and choose Open With. Over SSH, forward the port: `ssh -L PORT:127.0.0.1:PORT host`, then open the printed address on your computer.

> [!IMPORTANT]
> Nothing is written to your file until you press **Save**. Every edit (replace, format, fix, copy a line) makes a separate working copy and can be undone with Ctrl+Z (the last 6 versions are kept).

## The welcome screen

With no file open Kempt shows a welcome screen: **Continue where you left off** (restores the tabs of last time), four counters kept on this computer (files opened this week, largest file opened, JSON files fixed, comparisons made), your **pinned** files (click the star next to a recent file) and **recent** files with their size and age, what is new in this version, a tip and the main keys. The counters are stored only in the settings file and never leave the computer. It switches to a lighter introduction in the light theme.

## Several files at once (tabs)

Every file opens in its own tab, and so does every comparison. Each tab keeps its own scroll position, search,
undo history, and table state (sort, duplicates). Opening a file that is already open just switches to its tab.
Closing a tab with unsaved changes asks first.

**Tabs survive a reload.** If the browser discards or reloads the Kempt page (a laptop waking from sleep, a browser that frees background tabs, F5), the page asks the running program for the files it still holds and puts the tabs back in the same order, with unsaved edits and undo history. This needs no fixed port. If you have another Kempt window open it keeps its own tabs. If the Kempt program itself was stopped (for example the computer was shut down), only the files that were saved on disk come back, through *Continue where you left off*.

## Find and Replace (one button; Ctrl+F / Ctrl+H)

The **Find & Replace** button opens the find box with the Replace row visible. `Ctrl+F` opens Find only (click ▸ to
add Replace) and `Ctrl+H` opens it with Replace. **Replace** changes the current line; **Replace All** changes every
match, and both can be undone. In regex mode, `$1` groups work.

**How the box splits what you type into items**
- Spaces separate items: `error timeout` finds lines containing **any** of them. Choose **AND** (instead of the default **OR**) to require all of them on the same line. The chips under the box show exactly how your text was split.
- **To keep spaces inside one item, use quotes:** `"connection timeout"`.
- A leading dash excludes: `-debug` drops lines containing `debug`. To search for text that really starts with a dash, quote it (`"-1"`) or escape it (`\-1`).
- To search for a literal double quote, escape it: `\"status\":`. Any other backslash is just a backslash, so Windows paths like `C:\temp` need no escaping.
- Symbols such as `( ) [ ] * + ? . $` are plain text unless the **.\*** (regex) toggle is on.
- **Everything as one item:** the **“ ”** toggle (Alt+P) searches for exactly what you typed, as a single phrase, with spaces, quotes and dashes untouched. Use it to paste in a whole sentence or a snippet of code without quoting anything.
- Toggles: **Aa** match case, **ab** whole word, **.\*** regular expression, **“ ”** one phrase.
- Every keyword has its own colour in the text, in the chips under the box, and as ticks on the right-edge ruler.
- `Enter`, `Shift+Enter` or `F3` step through matches ("3 of 120 lines"). Double-click any word to highlight all of its occurrences.
- **Find everywhere (the globe button, Alt+Shift+F):** searches every open tab at once, or, with **Tabs + folder**, a folder too (nested folders, documents, spreadsheets and PDFs included; hidden folders, `node_modules` and `target` are skipped; files over 64 MB and documents that unpack to more than 256 MB are left out; the vault itself is never searched). At most 200 matches per file and 1000 in all are listed; a `+` in the counter says there are more. The matches are listed beside the file, grouped by file. The arrows, `Enter` and `F3` walk through them and open each file in its own tab at the match; clicking a line does the same. The globe button or `Esc` goes back to searching one file.

## Log tools (the ⏱ button in the Find box)

<details>
<summary><b>Level chips, go to time, extract, saved searches</b></summary>

Open Find (`Ctrl+F`) and click **⏱** to show a row of log helpers. Nothing is read or indexed until you use one.
- **Level chips** (Error, Warn, Info, Debug, Trace): click one or several to show only those levels; click again to clear.
- **Go to time**: type `10:30`, `10:30:15` or `2026-11-27 10:30` and press Enter. Kempt jumps to the first line at or after that time with a binary search, so it is instant even in a multi-GB log. The log must be in time order. Stack-trace lines without their own timestamp are skipped over.
- **Extract**: fill **From** and **To** (for example `10:30` and `10:45`) and click Extract to open just those lines in a new tab. The end time includes the whole minute. Limit 256 MB.
- **Saved searches**: **Save** stores the current search (text and toggles) under a name; pick it later from the list; ✕ deletes it.
Recognised timestamps: `2026-11-27 10:30:15`, `2026-11-27T10:30:15.123Z`, `[2026-11-27 10:30:15,123]`, with `-` or `/`.

</details>

## Format and repair

One button does both. **Format** (Ctrl+Shift+F) indents JSON and XML at any size, and other languages through their tools. A valid file
only gets a new layout. A **broken JSON or XML** file is repaired first. Indentation comes from Settings. From the command line:
`kempt format --indent 4 f.json` or `--indent tab` (the command line never repairs; it reports the error).

**What it repairs in JSON:** trailing, missing or extra commas; single quotes; unquoted keys or values; `//` and `/* */` comments
(they are removed); `True`, `False`, `None`, `NaN`, `undefined`; hex and `+5` / `.5` numbers; raw newlines in strings; missing, extra or
wrong brackets; unterminated strings. **In XML:** missing, extra or misspelled closing tags, stray `&`, unquoted or valueless
attributes, and `<br>`-style void tags.

**Missing brackets and tags.** Kempt uses the indentation and what comes next to decide where a bracket belongs, and lists every guess
("Added } · line 5"). Click one to go to its line. Ctrl+Z undoes the whole repair. In a file on one line there is no indentation to go
by, so look at the list with more care. Files over 32 MB are repaired without this look at the whole file.

**JSON inside text.** A value such as `"{\"status\":…}"` stays text when you press Format. **Unpack JSON in text** in the **{ }** menu opens it
as real structure, up to three levels deep. Text that only looks like JSON is left alone; Undo reverts it.

**Query.** The **{ }** menu also has **Query…** for JSON and XML. In XML an element is a key, an attribute is `@name` and the text
beside it is `#text`; leave out the prefix (`wd:Worker` is `Worker`). Example: `..Worker[?(@.Pay > 150)].Name`.

**Folding.** The arrows beside the line numbers fold `{ }` and `[ ]` blocks, XML and HTML elements, and indented blocks. JSON or XML in a
`.txt` file, or in a file without an ending, folds too.

## Compare

- Per row: **›** copies the line left to right, **‹** right to left, **✕** removes a line from its side. The first row of a multi-line change also has **»** / **«** to copy the whole block.
- `F7` / `Shift+F7` jump to the next or previous change. An overview ruler shows where the changes are.
- Toggles: hide unchanged, ignore whitespace, ignore case, mask ids (timestamps, UUIDs, IPs), swap sides, find inside the comparison.
- **Left ⇒ all** and **⇐ Right all** copy every change in one direction. **Save** each side when you are done.
- **Changes** (the ± button) shows exactly what your edits changed compared with the file on disk.
- Small JSON files are compared by structure (key order and layout ignored); larger files line by line.

## Quick compare (no file needed)

**Tools → Quick compare** (or **Alt+P**) opens two empty panels. Paste anything into either one: **Beautify** indents JSON or XML (JSON with single quotes, comments, trailing commas or other damage is repaired first), and **Compare** shows the two sides in the normal diff tab with changed lines marked and the copy-across buttons. Nothing is written to a file; close the tab and the text is gone. **Ctrl+Enter** compares, **Beautify before comparing** (on by default) removes formatting-only differences, and each side has Paste, Copy and Clear.

## Table view (CSV, TSV and other delimited files)

<details>
<summary><b>Filter, sort, duplicates, selecting</b></summary>

`.csv`, `.tsv`, `.psv` and `.tab` files open as a table automatically. Any other text file (a `|`-separated log, say)
can be shown the same way with the **Table** button; click it again to return to the text.

- **Icons first.** The strip above the table has icons only (hover for the name): **separator**, **header row**,
  **funnel (filter)**, **sort**, **duplicates** and ✕ (reset the view). Whatever needs options opens in one slim
  *detail bar* under the strip, so there are no pop-up dialogs to hunt for. Click the icon again to close the bar.
- **Columns:** lettered A, B, C… with the first row used as the header (click the header icon to switch that off).
  Drag a column border to resize it, double-click the border to fit the width.
- **Separator:** comma, tab, semicolon, pipe `|` and space are built in and auto-detected. Pipe is fully supported, and
  so is **any other single character** (`^`, `~`, `:`, `#`…) via *Other character…* in the separator bar. A separator
  inside quotes (`"a|b"`) stays in the field. Not supported: separators longer than one character (`||`, `::`) and
  fixed-width files.
- **Filter (the funnel).** Click the funnel on a column header for a spreadsheet-style list of that column's values with
  counts: search, tick the ones to keep, OK. The funnel turns blue on filtered columns. *Text filters…* (or the funnel
  in the strip) opens the filter bar with conditions: contains, does not contain, equals, does not equal, begins with,
  ends with, is blank, is not blank, `>`, `≥`, `<`, `≤`, between. Several conditions (on different or the same
  columns) must all match. Text comparisons ignore case (the **Aa** button switches to exact case); number
  comparisons read `$1,234`, `12%` and so on, and a word in a number box is reported instead of being ignored. The
  status bar shows `3 rows of 6 (filtered)`, the strip lists the active conditions with a *clear* link, and column
  statistics, sorting and duplicates all work on the filtered rows.
- **Sort:** click the ⇅ button in a column header (ascending, descending, off), or open the ▾ menu and pick a *kind* of
  sort with its ▲ / ▼ buttons. Blank cells always go last, and the bottom bar says which kind is in use.

  | Kind | What it does | Example |
  |---|---|---|
  | Automatic | numeric if the whole column is numbers, otherwise alphabetical | |
  | Alphabetical | A → Z, ignores upper/lower case | `apple`, `Banana`, `cherry` |
  | Lexicographic | exact character order: capitals before lower case, `10` before `2` | `Banana`, `apple` |
  | Numeric | by value; also reads `$1,234.50`, `12%`, `(5)` as −5 and `1 234` | `7`, `12%`, `$1,200` |
  | Natural | numbers inside text count by value, ignoring case | `file2`, `file10` |
  | Version | `1.2.9` before `1.2.10`; a leading `v` and the separators `. - _ +` are ignored | `1.2.9`, `v1.2.10`, `1.10.0` |
  | Date / time | year-first (`2026-11-03`, with optional time and `Z`/`+05:30`), day-first (`03/11/2026`), `3 Nov 2026`, `Nov 3, 2026`, `3:30 PM`, `14:30` | |
  | Date / time (US) | same, but `03/11/2026` means 11 March | |
  | Length | number of characters, shortest first | |
  | Frequency | how often the value repeats: ▲ least repeated first, ▼ most repeated first | |

  **Sorting by several columns ("by city, then by score").** *Shift+click* the ⇅ button of a second column to add it as
  another level (again to flip it, a third time to remove it); the headers show the level numbers (▲¹ ▼²). Or press
  the **sort** icon above the table, add levels, pick a column, a kind and a direction for each, and reorder them with ↑ ↓.
  Rows are ordered by level 1; rows that tie are ordered by level 2, and so on (up to 8 levels). The order of the levels
  matters. The kind of sort (for example lexicographic) only decides how the text *inside one column* is compared.

  The header button remembers the kind you chose for that column. Values that are not valid for the kind (text in a numeric
  sort, an unreadable date) go last with the blanks. Sorting also works inside a duplicates list. European decimals such as `1.234,56` are not understood.
- **Duplicates:** the duplicates icon opens a bar with a chip for every column. Tick **one** column to find repeated
  values in it, tick **several** to treat the combination as the key (`name` + `city` finds rows where both match another
  row), or leave *Entire row* ticked to compare the whole line; *Ignore case* is optional. Blank keys are never counted
  as duplicates. Results are grouped, colour-banded and marked `×N`; the strip says how many groups and extra copies
  there are, and *show all rows* brings everything back. Duplicates are searched inside the current filter, and
  sorting works inside the list.
- **Counts on the bottom bar:** the number of rows and columns, what you have selected (`12 rows selected`,
  `6 cells selected (3 × 2)`, `column D selected`) and, for a number selection, `Count`, `Sum` and `Avg`. Selecting a
  whole column adds `unique`, `blank` and `duplicate rows` counts plus `Sum / Avg / Min / Max`.
- **Selecting:** click or drag cells, click a row number or a column header, Shift-click or Shift-arrows to extend,
  Ctrl+A for everything. **Ctrl+C** copies the selection as tab-separated text, ready to paste into a spreadsheet.
- Large files are fine: a 1,000,000-row CSV opens instantly, sorts in under a second (natural and version sorts: about 1.5 s) and lists duplicates in about a second.
  The table only holds a list of row numbers (4 bytes per row) on top of the memory-mapped file.

</details>

## Viewers: Markdown, HTML and a JSON tree

<details>
<summary><b>What each viewer shows</b></summary>

The **eye** icon in the toolbar (or **Alt+V**) switches a file between its source and a rendered view.

- **Markdown** (`.md`, `.markdown`) opens rendered: headings, bold / italic / strikethrough, inline and fenced code,
  block quotes, nested bullet / numbered / task lists, tables with alignment, links (open in a new tab), horizontal
  rules, front matter (folded) and `:rocket:`-style emoji shortcodes. Raw HTML inside Markdown is shown as text, never
  run. Images are shown only when embedded as `data:` images; other images appear as a labelled placeholder because
  Kempt does not fetch files or web addresses for you.
- **HTML** (`.html`, `.htm`) opens as a preview in a locked-down sandbox: **no scripts, no forms, no outside resources**
  (images, fonts and styles from the web are blocked), and the page cannot touch Kempt. Pages that rely on JavaScript
  or web styles will look plainer than in a browser; use the source view to read or edit them.
- **JSON** opens as text first (large files stay instant); the eye icon turns it into a collapsible **tree**: counts
  next to every object and array (`{8}`, `[500]`), arrays shown 200 items at a time, *expand all* / *collapse all*, and a
  search box that steps through matching keys and values and opens the path to each. Click a key to copy its path
  (`$.nested.deep.k[2]`), double-click a value to copy it. Invalid JSON gets an explanation and a **Repair it** button;
  JSON Lines files show as a list of records. The viewers load the whole file, so they are limited to 16 MB; larger
  files stay in the text view. Numbers beyond 15–16 significant digits lose precision in the tree (the text view is exact).
- Viewers update after Format or Replace, and Find switches back to the source automatically.

**Emoji and Unicode.** Emoji, accents, CJK and right-to-left text display and can be found: searching for `😀` highlights
exactly that character, JSON `\ud83d\ude00` escapes show as 😀, and long lines are cut on a character boundary, never in
the middle of an emoji. They are drawn with your system's emoji font (Noto Color Emoji on Ubuntu: `sudo apt install fonts-noto-color-emoji`
if you see empty boxes). In the monospaced source view an emoji is wider than one letter, so the horizontal-scroll
column counter is approximate on lines that contain them.

</details>

## New file, editing, spreadsheet files and syntax colours

<details>
<summary><b>Editing and other file types</b></summary>

- **New** (top bar, **Alt+N**) creates a file with the name and extension you choose, in a folder you type or pick with **Browse…**, (quick buttons for `.txt .md .json .xml .csv .html .js .py .sh .log .yaml .sql`) in a folder of your choice, and opens it ready to type in. JSON, XML, HTML, shell and Python files get a small starter. An existing file is never overwritten. **Start without saving** keeps the new file only in memory: nothing is written until you press **Ctrl+S** and choose a place (closing it asks first); **Create file now** writes it straight away.
- **Files are always editable.** Every file up to **2 MB** opens ready to type in; there is no Edit button to press. You get line numbers, colours as you type, **Tab / Shift+Tab** to indent a line or a block, **Enter** keeps the indentation (and adds one level after `{ [ ( :`), **Ctrl+/** comments or uncomments lines, **Ctrl+D** duplicates a line, and **Ctrl+Z / Ctrl+Y** undo and redo (including a Format). Your typing reaches the document a moment after you stop (and immediately before Save, Format, Fix, Compare or a view switch), so everything always sees it. **Find & Replace** switches to the search view and returns to the editor when you press Esc. Larger files open in the read-only viewer (Find & Replace, Format and Fix still work). Settings ▸ Formatting ▸ *Open files read-only* turns typing off if you prefer to browse safely. Line endings (LF / CRLF) and a byte-order mark are preserved. CSV / TSV and spreadsheet sheets open as tables; the table icon switches them to the text editor.
- **Long lines.** The **Wrap** button (**Alt+Z**) shows the current line wrapped in a pane under the editor, with a Copy button, so you can read a very long line without scrolling sideways. The editor itself keeps one row per line so huge files stay fast. The status bar shows how many lines and characters are selected.
- **Table and Format** are enabled only where they apply: Table for CSV, TSV, spreadsheet and text split by tabs, commas, semicolons or `|` (Alt+T forces it); Format for file types it knows, and for JSON or XML in a text file.
- **Copy** (the copy icon next to Save, or **Ctrl+Shift+C**) puts the whole file on the clipboard, or just the selected text if you have selected some.
- **In a comparison** every line is editable: click a line on either side, retype it and press Enter (Esc cancels); the comparison updates at once and the **Save L / Save R** buttons write the files. The **copy L / copy R** buttons copy a whole side to the clipboard, and the arrow buttons still copy changes across.
- **JSON stored inside strings** (for example `"parameters": "{\"format\":\"%Y\"}"`): with *Settings ▸ Editor ▸ Expand JSON stored inside strings* on, **Format** and **Compare** show it as normal indented JSON (any depth). Only text that is valid JSON is expanded. This changes the data (a string becomes an object), so it is off by default and Ctrl+Z undoes it. On the command line: `kempt fmt --expand-embedded file.json`.
- **Spreadsheets (`.xlsx`, `.xlsm`, `.xlsb`)** opens as a table with **one tab per sheet** (up to 50 sheets; empty sheets are skipped): values and dates look as spreadsheet shows them, formulas show their last calculated result, and line breaks inside a cell show as ⏎. Formatting, colours, charts and images are not shown. **Save writes CSV** (use Save as and give a `.csv` name); the original workbook is never changed. Old `.xls`, `.ods` and `.numbers` files cannot be read: save them as `.xlsx` or `.csv` first.
- **Word, OpenDocument and PowerPoint (`.docx`, `.odt`, `.odp`, `.ods`, `.pptx`)** open as read-only text: paragraphs, table cells (tab-separated) and one block per slide. Layout, pictures and charts are not shown. Older `.doc`, `.ppt`, `.xls`, `.pages`, `.key` and `.numbers` cannot be read; save them in the newer format first.
- **Pictures and PDFs** (PNG, JPG, GIF, WebP, BMP, ICO, SVG, AVIF, PDF) open in a viewer tab: pictures with Fit, 100% and zoom buttons, PDFs in the browser's own PDF viewer. They are read from disk by the local server and never leave your computer.
- **Delimited text**: `.txt` / `.dat` files whose lines are split by tabs, pipes, semicolons or commas (same number of columns on every line) open as a **table**. To see the raw text, use the **Open as** dropdown in the Open dialog (Automatic, Plain text, Table with a detected / comma / tab / semicolon / pipe separator, JSON, XML), switch the tab with the table icon, or turn on *Settings ▸ Formatting ▸ Opening files* to always open them as text. `.csv` and `.tsv` always open as tables.
- **Syntax colours** follow the selected theme: a dark palette in the dark theme, a light palette in the light theme, and a colour-blind-safe variant. Covered: JSON, XML / HTML, CSS, JavaScript / TypeScript, Python, shell, SQL, YAML, TOML / INI, Markdown, diff / patch, C-family languages (C, C++, C#, Java, Go, Rust, Kotlin, Swift, PHP…) and **logs** (timestamps, ERROR / WARN / INFO / DEBUG, stack traces, exception names, URLs). Markdown code blocks are coloured by their language. This is a lightweight highlighter (it tracks multi-line comments and strings while you edit, not every corner of every language), so unusual syntax may be left uncoloured; the viewer colours each line on its own, so a comment that starts on an earlier, off-screen line is not coloured there.

</details>

## World clock

The **Tools** menu in the top bar (Clock, Calendar, Quick compare, Checklist; or **Alt+K**) opens a **World clock** tab: this computer's zone and UTC by default. Type a city, a zone id, an abbreviation or an offset to add one (`pst`, `cst`, `cst6cdt`, `central`, `-6`, `kolkata`); each suggestion shows the city, abbreviation, offset and whether it observes daylight saving, for example *Chicago · CST · UTC-6*. The same search is used in the daylight-saving, clock-change-alert and meeting-finder boxes. Drag the ⋮⋮ handle to reorder, × to remove. Each zone has a 24-hour strip (three tones only: night, day, working hours 9–17, tinted by season: spring greens, summer golds, autumn rust and plum, winter blues; the season is set in Settings → Appearance and defaults to *Auto*, which follows the shown date using northern-hemisphere seasons, and has light and dark versions); click or drag on any strip, or use the arrow keys, and one marker moves across every zone. A date-and-time box (type it or use the calendar) jumps every zone to that moment; the **in …** menu beside it says which zone you are typing in (the chosen zone's row gets a blue edge, and changing the menu re-reads the same moment in the new zone), **Now** returns to live time, and 12 h / 24 h is a toggle. Zones are remembered. It uses the browser's built-in time-zone data and your computer's clock, so it works offline and adds no code to the server; its one-minute timer only runs while the tab is visible.

**Holidays.** Under the clock, pick a country (India, United States, United Kingdom, Germany, France, Australia) to see its next ten public holidays; a ★ with the holiday's name appears on any zone row whose date falls on one. The built-in rules cover fixed dates, weekday rules (e.g. US Thanksgiving) and Easter-based days, including observed/substitute days for the US, UK and Australia. Holidays that follow the moon (Diwali, Eid, Holi, Chinese New Year…) change every year and cannot be worked out offline, so add them under "Your own dates" (tick *every year* to repeat). State, regional and company holidays are not included; check official calendars.

**Calendar.** **Tools → Calendar** (or **Alt+L**) opens a built-in calendar with Day, Week, Month, Year and Schedule views (keys `d w m y a`, `t` for today, `j`/`k` for next/previous, `c` for a new event). Events can be all-day or timed, repeat daily, weekly (chosen weekdays), monthly or yearly (ending never, on a date or after a number of times), carry a category, place and notes, and ask for reminders (at the time, 10 minutes, 1 hour or 1 day before). Drag an event to move it: to another day in the month view, or to another day and time (15-minute steps) in the week and day views; Esc cancels, and dragging one occurrence of a repeating event moves only that one. Deleting one occurrence of a repeating event only removes that day. **Export** (toolbar) saves every event as one `kempt-calendar.ics` file that Google Calendar, Apple Calendar and Outlook can import: titles, places, notes, all-day events, repeat rules, skipped days and reminders. A monthly event on the 29th or 30th follows Kempt's rule (the last day of a short month); other calendar apps may skip that month. **Meetings** have their own colour; the **+ Meeting** button opens the event window on its **Find a time** tab. Dates and times use the date-format setting and a built-in picker (a month grid and a half-hour list). Checklist items that have a time appear on the calendar as dashed entries; click one to tick it. Reminders use the same desktop notification and sound as the checklist. Everything is saved in `calendar.json` next to the settings: nothing leaves your computer. The drawing code is one dependency-free file (`ui/kempt-calendar.js`) that knows nothing about storage, so the same file can be reused elsewhere.

## Checklist, notes and reminders

**Tools → Checklist** (or **Alt+J**) opens three columns: the checklist (items marked **Work** or **Personal**, with optional reminders and repeats, grouped by Overdue, Today, Tomorrow, This week, Later, No date and Done, or sorted by date, importance, newest or A to Z with the sort box; a star marks important ones; **Clear done** says so when nothing is ticked), what is coming up from your tasks and calendar, and your **notes** (any number, each with a title and text; empty notes are not kept). Items and notes are saved in `notes.json` next to the settings (limit 512 KB), **encrypted** with AES-256-GCM; the key is a separate owner-only file in `keys/` in the same folder. `kempt notes-export` prints the decrypted data. A single timer is armed for the next reminder only, so nothing runs when there are none. Reminders pop up (with **Snooze 10 min** and **Done**, plus a desktop notification if you allow it) **while Kempt is open in a browser tab**; a background or minimised tab is fine. Kempt cannot wake itself when it is closed, so anything that came due then is shown the next time you open it, and the top-bar button carries a red count of due items. **Repeat:** a reminder can repeat daily, on weekdays, weekly or monthly (the 31st falls back to the month's last day). The item itself is always the next occurrence; the following ones are stored ahead of time (30 daily, 22 weekday, 13 weekly or 12 monthly) as hidden reminders, so the background service announces them with no page open. Ticking a repeating item moves it to the next time instead of finishing it; clearing its time or deleting it stops the series. Open Kempt at least once in that span to schedule more. A due reminder also plays a short three-tone sound (switch it off or test it in Settings → General; browsers only allow sound after you have clicked or typed in the page once) and flashes the tab title when the tab is in the background.

## PDF files

A `.pdf` opens in its own tab, like any other file (Open, the recent list, or `kempt file.pdf`). Pages are drawn on the right; a strip of small pages on the left lets you click, select several (Ctrl or Shift) and drag to reorder.

| Group | What you can do |
|---|---|
| **Pages** | Turn left or right, delete, add a blank page, crop, drag to reorder, **Extract** pages into a new file, **Split** by every N pages or by ranges, **Merge** other PDFs in, **Pictures in** (make pages from pictures), **Pictures out** (save every page as a picture). |
| **Mark up** | Text, highlight, pen, rectangle, ellipse, arrow, line, a white **cover** box and pictures. Click a mark to move or change it; **Delete** removes it. **Put the marks in the file** writes them into the page. |
| **Whole file** | Watermark (a text or a picture), page numbers, **Redact** (black boxes; the text under them is removed for good), **Details** (title, author, subject, keywords; clear them all), **Smaller** (shrinks the file), **Password** (open password), **Copy text** / save the text as a `.txt`, and **Compare** with another PDF (the text of both is compared side by side). |

Everything works on a copy. **Undo** steps back through every change, and **Save** writes `name (edited).pdf` next to the original (a number is added if that name exists): the original file is never changed. A password-protected file asks for its password when it opens. The tab shows when there is work not saved yet.

> [!NOTE]
> Not included: scanned pages are not turned into text (no OCR), forms cannot be filled, and the white box only paints over text (use **Redact** to remove it). Redacted pages become pictures. Text marks use a standard Latin font, so other scripts show as `?`. PDF files are opened in the browser window only; there is no phone version yet.

## Vault (logins and files)

**Tools → Vault** keeps passwords and files in one sealed vault on this computer. Nothing is sent anywhere.

| Step | What happens |
|---|---|
| **Create it** | Choose a master password, or press the dice for a strong random one (the eye shows what is typed, the clipboard button copies it). Kempt shows a **recovery key** once: write it down, it is the only way back if you forget the password. |
| **Unlock it** | One password box. The list (names, user names, addresses, file names) opens. It locks by itself after **1 hour** of no use (Settings → Vault). |
| **Use a password** | Showing or copying a password, or opening a file, asks for the master password again. It then stays open for **5 minutes** (also a setting). |
| **Open a file** | Text, pictures and PDFs open in their own tab. Documents (.docx, .odt, .pptx and the like) show their text, and workbooks (.xlsx, .xlsm, .xlsb) one table for each sheet, without changing the file in the vault. **Save to…** gives back the original file. |
| **Copy** | A copied password leaves the clipboard after **30 seconds**, when the vault locks, and when Kempt closes. It is never kept in the clipboard history. |

**Several addresses for one user name.** A login has one user name and any number of addresses, each with its own password, for example `github.com/me/project`, `github.com/me` and `github.com`. The most specific address that fits the page is used first; the others that also fit follow. *Try an address* shows which one a page would use.

**Quick pick.** **Alt+Shift+K** (or `kempt vault` bound to a key in your desktop's keyboard settings, or the tray menu) opens a small window: type a site address, click a login. On Linux with X11 Kempt types the user name, Tab and the password into the app you were in, so it works in every browser. On other systems the password is copied instead.

**How it is sealed.** The master password is stretched with Argon2id into two keys, one for the list and one for passwords and files. Everything is encrypted with AES-256-GCM. Wrong passwords are slowed down. The keys exist only in memory and are wiped when the vault locks. The recovery key can open the vault and set a new master password.

> [!NOTE]
> There is one vault per Kempt (kept in the `vault` folder next to Kempt's settings). Back that folder up with the recovery key kept apart. Files up to 50 MB (changeable) can be added. Typing into other apps needs Linux with X11; Wayland, macOS and Windows copy the password.

## Running in the background (reminders, tray icon, own window)

<details>
<summary><b>Reminders, tray icon, own window</b></summary>

Reminders need something running. Kempt can now stay running quietly with no browser open:

- `kempt gui --background` starts it with no window; add `--detach` to get your terminal back. `kempt stop` stops it.
- `kempt autostart on` (or Settings → General → "Start Kempt in the background when I log in") starts it at every login: a `.desktop` entry on Linux, a Run key on Windows, a LaunchAgent on macOS. `kempt autostart off` undoes it.
- While it runs, **reminders are announced by the program itself**: a desktop notification (`notify-send` on Linux, a toast on Windows, Notification Centre on macOS) and the three-tone sound (`paplay`, `pw-play`, `aplay`, `play` or `ffplay` on Linux, `afplay` on macOS, PowerShell on Windows). No browser tab is needed. If a helper is missing, the open page does it instead.
- **Tray icon (Linux):** a Kempt icon appears in the system tray (the StatusNotifier protocol: KDE, XFCE, Cinnamon, and GNOME/Ubuntu with the AppIndicator extension, which Ubuntu enables by default). Click it to bring Kempt to the front (on GNOME and Ubuntu, double-click: there a single click opens the menu). When no Kempt window is open, a click shows a small window instead: today's events, your checklist (tick items off right there), your clocks and **Open Kempt**; a second click, a click elsewhere or `Esc` closes it. It needs a Chrome-type browser; without one the click opens Kempt. The menu has the same small window as **Today**, Open Kempt, Checklist & reminders, World clock and Quit. If your desktop has no tray host, there is simply no icon. Windows and macOS have no tray icon yet.
- Only one Kempt runs per user: `kempt gui file.json` while it is running just opens that file in the running copy.
- **Which browser:** Settings → General → "Browser" (System default plus whichever of Chrome, Firefox, Edge, Brave, Chromium, Vivaldi, Safari it finds installed; the list is detected each time Settings opens). It applies whenever Kempt opens itself (`kempt gui`, the tray icon, start at login); if the chosen one is not installed the system default is used.
- **Own window:** Settings → "Open Kempt in its own window…" (or `kempt gui --app`) opens it as an app window with its own taskbar entry, using Chrome, Edge, Brave or Chromium if installed (Firefox has no app-window mode).

**On Ubuntu (GNOME).** Three different places, three different mechanisms:
- *Top bar, right side:* the tray icon. Ubuntu ships the AppIndicator extension enabled; if you ever see no icon, run `gnome-extensions list | grep appindicator` and make sure it is enabled. It appears while Kempt is running (background mode or not).
- *Dock (the launcher on the left/bottom):* Kempt's own icon appears when a Kempt **window** is open. A normal browser tab shows the browser's icon, so turn on Settings → "Open Kempt in its own window…" (needs Chrome, Chromium, Brave or Edge). That window carries the window class `Kempt`, which `kempt.desktop` matches (`StartupWMClass`), so the dock groups it under Kempt's icon, and right-clicking the dock icon offers *Checklist & reminders* and *World clock*. Pin it to keep it there.
- *Notifications:* reminders use Ubuntu's own notification system (`notify-send`), so they appear as normal Ubuntu notifications at the top of the screen and in the notification list, with Kempt's icon.

Cost: the background copy is one sleeping thread that wakes only when a reminder is due (or every 30 s to re-check); no polling of the page.

**Working hours.** The 9-17 colour only applies on working days: on a Saturday or Sunday (in that zone) or on a holiday (the zone's country from the Holidays list, or your own dates) those hours are shown as plain day with a hatch, and the tooltip says why. Countries with a Friday/Saturday weekend are not modelled.

**Clock-change alerts.** The *Clock-change alerts* section lets you watch any zones (they need not be on the clock), pick how long before to be alerted (2 weeks, 1 week, 3 days, 1 day, 1 hour; several allowed) and shows the next 12 months of changes. Each alert is stored as an ordinary reminder (hidden from the checklist), so it uses the same desktop notification and sound, also with no browser open when Kempt runs in the background. The browser works out the dates, so Kempt schedules the next 12 months every time it is opened; if you never open it for a year, alerts stop until you do.

**Meeting finder.** It lives in the calendar: open or create an event, choose the **Find a time** tab, tick the zones everyone is in (add more by city or abbreviation), and the best times of the week are listed: first those inside everyone's working hours, then those that suit all but one city (it says which). Weekends, holidays, times in the past and times when you have another event are left out, and each row shows the local time in every city. Click a row to take it. **Show the whole week** opens the bars: green for everyone, amber for all but one. Set working hours, weekend days and company holidays under the World clock.

**Daylight saving.** A zone that is currently on daylight saving time gets an amber **DST** badge next to its name. Under the strips, **Daylight saving through the year** draws one bar per zone for the calendar year being shown: shaded where the clocks are shifted, with short points per zone (DST now or standard, "▲ Mar 8 +1 h", "▼ Nov 1 −1 h", next change) and a marker for the date shown. Its rows follow the zone list, so dragging a zone reorders both. The section is empty until a zone you added observes daylight saving. To compare a zone without adding it to the clock, type it in the box at the top of the DST section; it is listed as "comparison only" until you remove it (× next to its name). Click the **Daylight saving** or **Holidays** bar to fold it away (remembered; a folded section is not drawn at all). Southern-hemisphere zones (e.g. Sydney) show their two stretches the other way round, and zones that never change are marked "No DST". The rules come from the browser's own time-zone database, so they work offline and follow whatever your browser knows (keep the browser updated for law changes).

</details>

---

# Part C: Reference

Order: [Settings](#settings-gear-icon-top-right) → [Saved settings](#saved-settings-and-the-last-folder) → [Keyboard shortcuts](#keyboard-shortcuts) → [Command line](#command-line) → [Speed and memory](#how-it-handles-big-data)

## Settings (gear icon, top right)

<details>
<summary><b>All settings, page by page</b></summary>

The **Search settings** box at the top finds a setting on any page.
- **Appearance:** theme (System, Dark, Light, Colour-blind safe), code font size, **code font** (built-in JetBrains Mono or your system's monospace font), **accent colour** (eight choices) and the World clock colour season.
- **Editor:** indentation for Format (2 spaces, 4 spaces or Tab; changing it re-indents the JSON or XML file you have open), opening files read-only, opening delimited .txt/.csv as plain text, expanding JSON stored inside strings, the wrapped-line pane for long lines, and showing hidden files in the Open dialog.
- **Calendar & tools:** first day of the week, **date format** (YYYY/MM/DD by default; ten others), 12- or 24-hour clock, the working hours the meeting finder uses, the World clock colour season, the reminder sound (with a Test button) and the checklist sort order and whether ticked items show.
- **Features (lite mode):** everything is on by default. Switch off what you do not use (open and edit files, Compare, Quick compare, Checklist & notes, Calendar, World clock) and it disappears from the menus, welcome screen and shortcuts and is not started; for example *Just the clock* makes Kempt open straight into the world clock. The presets *Everything*, *Files only*, *Just the clock*, *Clock + calendar* and *Checklist only* set the switches in one click.
- **General:** **Keep the same address between runs** (on by default: old links in the browser history and bookmarks open again after a restart), start Kempt in the background at login, which browser Kempt opens in, and its own-window mode.
- **General** also holds **Updates** (tell me when a new version is out: asked once, switch on or off any time, *Check now*), **Backup** (Export / Import one JSON file with settings, zones, alerts, checklist and notes) and **Reset preferences**, which returns theme, fonts, accent, formats, shortcuts and sorting to their defaults and keeps your files, notes, checklist, calendar, zones and holidays.
- **About:** the version, a short description, **Show the introduction** (the first-run tour) and Quit Kempt.
- **Help (F1)** has four tabs: **Shortcuts** (click any shortcut to change it), **Features**, **Formats** (every language Kempt can format, with a ✓ for each tool found on your computer and the command to install the others) and **Terminal**.

</details>

## Saved settings and the last folder

<details>
<summary><b>Where settings are kept</b></summary>

Your theme, code font size, indentation, recent files and the **last folder you opened a file from** are remembered
between runs. They live in one small JSON file (no database):

| System | File |
|---|---|
| Linux | `~/.config/kempt/state.json` (or `$XDG_CONFIG_HOME/kempt/state.json`) |
| macOS | `~/Library/Application Support/kempt/state.json` |
| Windows | `%APPDATA%\kempt\state.json` |

Open (Ctrl+O) starts in the last folder; if it no longer exists it falls back to your home folder. Use **Settings → General → Reset preferences** to restore the defaults without losing your data, or delete the file to
reset everything. Only settings are stored, never file contents. The checklist and notes (`notes.json`, encrypted) and the calendar (`calendar.json`) sit in the same folder. The uninstaller keeps the file unless you
pass `--purge-settings` (Windows: `-PurgeSettings`), which also deletes the checklist, notes, calendar and the notes key. Export a backup first (Settings → General → Backup) if you want to keep them.

</details>

## Keyboard shortcuts

<details>
<summary><b>Every shortcut</b></summary>

On macOS use Cmd in place of Ctrl.

| Keys | Action |
|---|---|
| Ctrl+O | open a file |
| Alt+N | new file |
| Ctrl+Shift+C | copy the whole file or the selection |
| Tab / Shift+Tab, Ctrl+/, Ctrl+D | (while editing) indent / outdent, comment, duplicate line |
| Ctrl+S / Ctrl+Shift+S | save / save as |
| Ctrl+Z / Ctrl+Y (Ctrl+Shift+Z) | undo / redo |
| Ctrl+F / Ctrl+H | find / find and replace |
| Enter / Shift+Enter / F3 / Shift+F3 | next / previous match |
| Ctrl+G | go to line (or row in a table) |
| Ctrl+A, Ctrl+C | select everything, copy it (text view: the whole file, up to 16 MB; table: the selected cells as tab-separated text) |
| Ctrl+Shift+F | format |
| Alt+V | switch between source and the rendered view (Markdown, HTML, JSON tree) |
| Alt+T | switch between text and table |
| Alt+W | close the current tab |
| Alt+Z | wrapped-line pane for the current line |
| Alt+K / Alt+L / Alt+J | world clock / calendar / checklist (also in the **Tools** menu) |
| Ctrl+E | in Find: add the selected word as another keyword |
| Alt+PageDown / Alt+PageUp (also Alt+. / Alt+,) | next / previous tab (browsers keep Ctrl+Tab and Ctrl+PageDown for themselves) |
| Alt+1 … Alt+8, Alt+9 | jump to that tab, last tab |
| Ctrl+Shift+] / Ctrl+Shift+[ | next / previous tab (also Ctrl+PageDown / Ctrl+PageUp where the browser allows it) |
| Ctrl+Shift+[ / Ctrl+Shift+] in the text of a file with blocks | fold / unfold the block at the cursor |
| Ctrl+F2, then F2 / Shift+F2 | put a red dot on a line (or click its number); go to the next / previous dot |
| F7 / Shift+F7 | next / previous change (compare) |
| Arrows, PageUp / PageDown, Ctrl+Home / Ctrl+End | move around |
| F1 | help and shortcuts (click a shortcut there to change it) |
| Esc | close the find box, a menu or a dialog; clear a selection |

Ctrl+W, Ctrl+T, Ctrl+N and Ctrl+Tab belong to your web browser, which does not pass them to web pages, so Kempt uses the
Alt and Ctrl+Shift alternatives above. Kempt runs in your browser, so these are also the shortcuts the browser itself does not use.

</details>

## Command line

<details>
<summary><b>All commands, terminal keys and colours</b></summary>

```bash

</details>

# format
kempt format data.json config.xml script.py      # in place, atomic (temp file, then rename)
kempt format src/                                # a whole directory, in parallel
kempt format --check data.json                   # exit 1 if it would change (for CI)
kempt format --minify big.json                   # compact output
kempt format --indent tab data.json              # 1-8 spaces or tab
cat x.json | kempt format - --lang json          # stdin to stdout

# view in the terminal
kempt view app.log                               # interactive viewer
kempt view data.json                             # JSON/XML pretty-printed on open
kempt view -f /var/log/syslog                    # follow (tail -f), survives log rotation
kempt view app.log | head                        # in a pipe: plain text

# compare
kempt diff a.json b.json                         # structural: key order and layout ignored
kempt diff old.log new.log --mask                # ignore timestamps, UUIDs, IPs
kempt diff a.txt b.txt -y                        # side by side
kempt diff a b --patch fix.patch --html r.html   # export (the patch applies with patch(1))

kempt doctor                                     # which helper tools are installed
```
`kempt fmt` is accepted as an alias of `kempt format`. The command is `kempt`, not `fmt`, which is a coreutils program.

### Terminal viewer keys

`j k ↑ ↓ space b g G` move · `/` search (regex, smart-case), `n N` · `&` filter lines · `e` / `w` errors / warnings
and errors only · `:` go to line · `t` go to timestamp · `Enter` detail pane (pretty-prints a JSON log line, `J K`
scroll) · `F` follow · `← →` scroll sideways · mouse wheel · `?` help · `q` quit.

### Terminal compare keys

`n` / `p` next / previous difference · `c` changes only / full file · `← →` scroll · click the right-edge ruler to
jump · `?` help · `q` quit.

### Colours in the terminal

Green means added (only on the right), red means removed (only on the left), a yellow `~` marks a changed line,
bold bright text marks the exact characters that differ, and cyan marks type changes in structural JSON diffs.
Colour depth (truecolor, 256 or 16 colours) is detected automatically. `--theme colorblind` uses blue and orange.
`--no-color` or `NO_COLOR` gives plain output; the `+ - ~` markers always remain, so colour is never the only signal.

## How it handles big data

<details>
<summary><b>Method and measured speed</b></summary>

| Area | Approach |
|---|---|
| JSON, JSONL, XML formatting | byte-streaming state machine that never builds a tree: constant memory (about 14 MB) at any size |
| `format --check` | streamed comparison with early exit, no second copy |
| Writing files | temp file in the same folder, then atomic rename. Invalid input leaves the original untouched; symlinks and permissions are preserved |
| Viewer | memory-mapped file with a background line index; only the visible rows are rendered; search and filter run on background threads |
| Opening | the line index is built on all CPU cores, in 8 MB slices read in parallel (at least six at once, which also helps a cold disk). On Windows files of 64 MB and over are mapped directly, with no private copy, so a 700 MB log shows its first rows at once |
| Text diff | line hashes, then unique-line anchors, then Myers only inside the gaps; memory grows with the number of lines |
| JSON diff | structural (arrays aligned by element) up to `--struct-limit` (default 40 MB per file); above that, streamed format then diff |

Measured in a real browser on a 2-core sandbox, warm cache:

| Task | Size | Time |
|---|---|---|
| Open a log and show the first rows | 325 MB, 2.3 M lines | 0.18 s |
| Jump to the end / start of the file | same | 13–35 ms |
| OR / AND / regex search over every line, with highlights and ruler | same | 0.37–0.42 s |
| Replace All (143,750 lines) | same | 1.3 s |
| Undo | same | 0.06 s |
| Save atomically | 325 MB | 0.85 s |
| Format a one-line JSON into 31 M lines | 250 MB to 519 MB | 3.4 s |
| Repair and format | 250 MB | 5.4 s |
| Open a comparison of two logs | 2 × 325 MB | 0.19 s |
| Next change (F7) | same | 11–30 ms |
| Copy one line across and re-diff | same | 1.3 s |

From the command line, on the same machine:

| Task | Size | Time | Peak memory |
|---|---|---|---|
| Format minified JSON | 250 MB / 1 GB | 2.1 s / 8.0 s | 14 MB |
| Format single-line XML | 250 MB | 3.4 s | 14 MB |
| `format --check`, already formatted | 2.1 GB | 10 s | 14 MB |
| Open a log in the viewer, first screen | 325 MB | 24 ms | 4 MB |
| Viewer: search, filter, jump to a time | 325 MB | 0.2–0.35 s | +15 MB |
| Diff, 0.1 % of lines changed | 2 × 325 MB | 1.05 s | about 250 MB |
| Diff with `--mask` | 2 × 325 MB | 3.3 s | about 250 MB |

Formatting is lossless: minifying the formatted output gives back the original, byte for byte (checked on files from 250 MB to 1 GB).

</details>

---

# Part D: Help

Order: [Troubleshooting](#troubleshooting) → [Known limits](#known-limits) → [Privacy and security](#privacy-and-security)

## Troubleshooting

<details>
<summary><b>Problem and fix table</b></summary>

| Problem | Fix |
|---|---|
| `kempt: command not found` after a per-user install | add `~/.local/bin` to PATH: `export PATH="$HOME/.local/bin:$PATH"`. On Windows open a **new** terminal (PATH changes apply to new windows) |
| ``version `GLIBC_2.xx' not found`` | the system is older than Ubuntu 22.04 / Debian 12; build from source (`./install.sh` does this by itself if the source is present) |
| macOS says the app "cannot be opened because the developer cannot be verified" | the installer clears this; if it still appears, right-click the app and choose Open, or run `xattr -dr com.apple.quarantine ~/.local/bin/kempt` |
| Windows SmartScreen warns about `kempt.exe` | the build is unsigned; choose "More info" then "Run anyway". Code signing needs a paid certificate |
| PowerShell says scripts are disabled | run `install.cmd` instead, or `powershell -ExecutionPolicy Bypass -File install.ps1` |
| The browser doesn't open | run `kempt gui --no-open` and open the printed address yourself |
| Using it over SSH | `kempt gui --no-open --port 8765`, then `ssh -L 8765:127.0.0.1:8765 host` and open the address locally |
| "`prettier` is not installed" (or ruff, shfmt, ...) | install the helper tools with `--with-tools`, then check `kempt doctor` |
| `--with-tools` skipped something | the installer says what and why (for example "Node.js too old", "no python3-venv"); `--no-system-packages` means you install OS packages yourself |
| The page says it can't reach the server, or an old link from the browser history shows "This site can't be reached" | Kempt is not running. Start it with `kempt gui` (or open any file with Kempt): it reuses its last address, so the same link works again. If it was started with `--port`, or **Settings → General → Keep the same address between runs** is off, or that port is now used by another program, the address is new: use the one it prints. Keep Kempt running with **Start in the background at login** and the link always works |
| Theme, font size or last folder were forgotten | they are stored in the settings file shown under *Saved settings*; check that the folder is writable, or delete the file to start fresh |
| The browser tab has no icon | restart `kempt gui` (the icon is served by the program); some browsers cache a missing icon until the tab is reopened |
| Windows: "Access denied" when saving | another program has the file open without sharing; close it and save again |
| Windows: "cannot save over ... large file" | files of 64 MB and over are opened directly (for speed) and Windows locks them while Kempt has them open; use **Save As** to write a new file, or close the tab first |
| The tabs were gone after the laptop slept | update to the newest version: the page now takes its tabs back after a reload (see *Tabs survive a reload*) |

</details>

## Known limits

<details>
<summary><b>Every limit, by area</b></summary>

- **Windows: a file you are viewing cannot be shortened by another program** (Windows blocks shrinking a memory-mapped file). Files under 64 MB are opened as a private copy, so this and saving over them are never a problem; bigger files are opened directly for speed and need **Save As**. Appending to it, which is what normal logging does, works and follow mode picks it up. Close the file in Kempt before truncating or emptying it.

- Formatters that need the whole document and use an outside tool (JS/TS, Python, shell, C-family) skip files over `--max-size` (20 MB) unless you pass `--force`. JSON, JSONL, XML, SQL, CSS, HTML, YAML, TOML and Markdown are built in.
- XML mixed content that starts with a child element (`<p><b>x</b> text</p>`) is indented before the first child. Text-first mixed content is preserved exactly.
- Structural JSON diff holds both documents in memory (about 30 times the file size), hence the 40 MB default limit. Key order is not normalised in the streamed fallback.
- `--patch` can't be combined with `-i`, `-w` or `--mask`, because the patch would not apply exactly.
- The text diff and the viewer work by lines; very wide characters (CJK) count as one column in side-by-side layouts.
- The terminal viewer needs a real terminal. The mouse wheel is captured while it runs; hold Shift to select text.

**Platforms**
- Windows: log-rotation detection in `kempt view -f` is not available (no inode); the file picker starts in your user folder and has no drive list (type `D:\`).
- macOS and Windows builds are unsigned (no Apple Developer ID / Authenticode certificate).
- Unix file permissions are preserved on Linux and macOS only.

**Graphical interface**
- Typing works up to 2 MB per file; the editor draws only the visible lines but keeps the whole text in the page, so very long single lines (over about 4,000 characters) are shown without colours. Spell-check and auto-close brackets are not provided. Typing is committed as one working copy per pause, so the 6-version history covers your last few pauses, not every keystroke (Ctrl+Z inside the editor undoes typing itself).
- Word, OpenDocument and PowerPoint files show their text only (no layout, pictures or charts); PDFs and pictures are shown by the browser.
- spreadsheet: values only (no formulas, formatting, charts, merged-cell layout or hidden-sheet handling); at most 50 sheets are opened, hidden sheets are shown like the others; saving produces CSV.
- Each edit creates a new working copy of the file, so very large files take about a second per edit, and history is limited to the last 6 versions. Memory grows with the number of lines (8 bytes per line per copy).
- Table view: every line is one record, so a quoted CSV field that contains a line break is split across two rows; at most 1,000 columns are shown; cells are clipped to 400 characters on screen (Ctrl+C copies the full text); duplicate detection compares 64-bit hashes (the chance of a false match is about one in 10 billion for a million rows). The table is a read-only view; edit in Text view (Find/Replace switch to it automatically). Separators are one character (no `||` or fixed-width files); the funnel's value list shows the 500 most frequent values of a column (use a text filter for the rest); filters and duplicate keys are applied to the first 300 columns in the pickers.
- AND / OR combine keywords within a line; there is no multi-line search.
- Lines longer than 8,000 bytes are shown truncated. Use Format to break up minified data.
- Find in the compare window highlights and steps through matches but does not count them.
- There is no timestamp jump in the browser interface (the terminal viewer has `t`); use Find with the timestamp text.

</details>

## Privacy and security

- The GUI is a small web server that listens on `127.0.0.1` only. It requires a random access token (new each run, or the same as last time while *Keep the same address between runs* is on; it is stored in a private file, `address.json`, readable only by you, and never in the settings backup) and a loopback `Host` header, so other machines and other web pages cannot talk to it. It sends a strict Content-Security-Policy.
- The [vault](#vault-logins-and-files) is sealed with a key made from your master password (Argon2id, AES-256-GCM) and never leaves this computer.
- Nothing is uploaded. The interface and its fonts are embedded in the program, so it works offline. The one exception is the opt-in update check: the program runs the system `curl` once a day to read `api.github.com/repos/<owner>/<repo>/releases/latest` and shows a notice; it never downloads or installs anything.
- Kempt writes only to files you explicitly save, and does so atomically. The only other thing it stores is the small settings file described above (theme, last folder, recent file names). Working copies are anonymous temporary files that disappear when the program exits.


---

# Part E: Project

Order: [Development](#development) → [Releasing](#releasing-for-maintainers) → [Publishing](#publishing-updates-apt-and-homebrew) → [Contributing and licence](#contributing-licence-and-security)

## Development

<details>
<summary><b>Build and test commands</b></summary>

```bash
cargo build --release                 # needs Rust 1.85+, produces target/release/kempt (kempt.exe on Windows)
cargo test --release                  # unit tests

python3 tests/test_api.py             # backend checks: auth, find, replace, fix, compare
python3 tests/test_security.py        # security checks: token, Host/DNS-rebinding, headers, injection, limits, secrets scan
python3 tests/test_filter.py          # column filters, duplicates, custom separators
python3 tests/test_table.py           # saved settings, favicon, table sort/duplicates, 1,000,000-row timings
python3 tests/test_files.py           # command line: format, check, diff, view, doctor
python3 tests/test_service.py         # background service, autostart, notifications, update check
python3 tests/test_ui.py              # browser end-to-end (pip install playwright; playwright install chromium)
python3 tests/test_ui_clock.py        # world clock, DST, meeting finder
python3 tests/test_ui_notes.py        # checklist, reminders, repeats
python3 tests/test_ui_tools.py        # update check, backup
python3 tests/test_ui_select.py       # selecting text (double/triple-click, drag), Ctrl+F
python3 tests/test_ui_edit.py         # editing, find/replace, compare
python3 tests/test_ui_layout.py       # layout and responsive checks
python3 tests/test_ui_viewers.py      # Markdown / HTML / JSON-tree viewers
python3 tests/test_ui_table.py        # table view
python3 tests/test_tui.py             # terminal UI in a pseudo-terminal (pip install pyte)
python3 tests/test_edge.py            # command-line robustness
python3 tests/test_packaging.py       # apt repository and Homebrew formula scripts (needs apt, gpg)
python3 tests/test_release_integrity.py dist   # version consistency, documents, checksums, package contents
tests/test_install.sh [--system] [--deb] [--tools] [--ps]   # installers: install/upgrade/removal, simulated distributions

</details>

# test another build, e.g. an installed or Windows binary under Wine:
KEMPT_BIN=/path/to/kempt python3 tests/test_files.py
```

**Releases.** `.github/workflows/ci.yml` builds and tests on Ubuntu 22.04 / 24.04 (x86_64 and arm64), macOS (Apple Silicon and Intel) and Windows. `.github/workflows/audit.yml` runs `cargo audit` and a licence check weekly. `.github/workflows/release.yml` builds the packages when you push a tag (`v*`) and attaches them to a GitHub release. Without GitHub, `packaging/build-release.sh` cross-compiles everything from one Linux machine with Zig (`cargo zigbuild`) and writes `dist/`: archives, `.deb` packages, a source archive and `SHA256SUMS`.

**Layout.** `src/` Rust (formatters, search, diff, viewer, GUI server, `plat.rs` for OS differences) · `ui/index.html` the whole browser interface · `packaging/` menu entry, icons, `.deb`/release builders, apt and Homebrew scripts · `install.*` / `uninstall.*` installers · `.github/` workflows and templates · `tests/`.

## Releasing (for maintainers)

One script does a release safely: `scripts/release.sh` (or `scripts/release.sh minor`, `... 1.0.0`, `... --dry-run` to only check).

1. While you work, write what changed under `## [Unreleased]` in `CHANGELOG.md`, commit and `git push` as usual.
2. Wait until **CI** and **Security audit** are green on GitHub.
3. On the main branch, in an up-to-date clone with nothing uncommitted, run `scripts/release.sh`.

It stops with a clear message if the tree is dirty, the clone is behind or has unpushed commits, the tag already exists, the changelog entry is empty or CI is not green. Otherwise it bumps the version everywhere (`Cargo.toml`, `Cargo.lock`, `install.sh`, `install.ps1`, this README), turns `[Unreleased]` into the new version with today's date, builds and checks `kempt --version`, commits, pushes, waits for CI on that commit, then tags `vX.Y.Z`; the tag starts the Release workflow that builds the packages. With the GitHub CLI (`gh auth login`) it checks CI by itself; without it, it asks you to confirm. Never tag by hand and never re-use a tag that was already released.

## Publishing updates (apt and Homebrew)

`packaging/PUBLISHING.md` explains how to publish a signed apt repository and a Homebrew tap from a tag push, so installed copies update with `sudo apt update && sudo apt upgrade` or `brew upgrade`.

## Contributing, licence and security

Kempt is released under the [MIT licence](LICENSE). Contributions are welcome: read [CONTRIBUTING.md](CONTRIBUTING.md) (commits are signed off under the DCO) and the [Code of Conduct](CODE_OF_CONDUCT.md). Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md). Changes are listed in [CHANGELOG.md](CHANGELOG.md); third-party licences in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

The interface uses **Inter** and code is shown in **JetBrains Mono**, both under the SIL Open Font License 1.1 and embedded in the program (Latin subsets).
