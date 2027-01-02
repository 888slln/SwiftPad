<p align="center"><img src="docs/images/hero.png" alt="SwiftPad showing a Rust file with the folder panel, document map and function list"></p>

<h1 align="center">SwiftPad</h1>

<h3 align="center">A fast Notepad++ alternative for Windows, made in Rust</h3>

<p align="center">
Opens in about 30 ms. Loads a 1 GiB file in under half a second. Runs many Notepad++ plugins.<br>
No account, no telemetry, no administrator rights.
</p>

<p align="center">
<a href="https://github.com/888slln/SwiftPad/releases/latest/download/SwiftPad-Setup-x64.exe"><b>Download</b></a> ·
<a href="docs/guide.md">Guide</a> ·
<a href="docs/shortcuts.md">Shortcuts</a> ·
<a href="docs/benchmarks.md">Benchmarks</a> ·
<a href="CHANGELOG.md">Changelog</a>
</p>

<p align="center">
<img src="https://img.shields.io/badge/Windows-x64_%7C_Arm64-6a4ce2" alt="Windows x64 and Arm64">
<img src="https://img.shields.io/badge/download-2_MB-6a4ce2" alt="2 MB download">
<img src="https://img.shields.io/badge/made_with-Rust-6a4ce2" alt="Made with Rust">
<a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-6a4ce2" alt="MIT License"></a>
</p>

SwiftPad is a free, open-source text and code editor for people who like Notepad++ and want something lighter. It has the everyday tools you'd expect in a small, tidy window, and it stays quick with very large files and folders. It's a native Windows app written in Rust and built on [Scintilla](https://www.scintilla.org), the same editing engine Notepad++ uses. Many [Notepad++ plugins](docs/guide.md#plugins) run in it too.

## Install

### [⬇ Download SwiftPad for Windows](https://github.com/888slln/SwiftPad/releases/latest/download/SwiftPad-Setup-x64.exe)

Not sure which one? Get this. It installs SwiftPad for your account, adds it to the Start menu and to Open with for text files, and tells you when there is a new version.

**Other downloads**

- **[Portable ZIP](https://github.com/888slln/SwiftPad/releases/latest/download/SwiftPad-x64.zip):** nothing to install. Extract it anywhere and run `SwiftPad.exe`. It tells you about new versions too.
- **Windows on Arm:** [setup](https://github.com/888slln/SwiftPad/releases/latest/download/SwiftPad-Setup-arm64.exe) or [ZIP](https://github.com/888slln/SwiftPad/releases/latest/download/SwiftPad-arm64.zip), for PCs with an Arm processor such as a Snapdragon. It only runs plugins made for Arm64. If you need others, use the normal download.
- **[Without the updater](https://github.com/888slln/SwiftPad/releases/latest):** the same editor, but it never goes online by itself and won't tell you about new versions. Most people don't need this one. It comes as a setup program and a ZIP, both on the release page.

When there is a new version, a small **Update available** box appears at the top. Click it and agree to update and restart, or ignore it. Open tabs and unsaved text come back. To update the version without the updater, run its newer setup, or extract its newer ZIP over the old files.

SwiftPad isn't code-signed, so Windows may warn you the first time. Each release lists the SHA-256 hash of every file so you can check your download. It's tested on Windows 11. 64-bit Windows 10 should work but hasn't been tested.

To uninstall, remove SwiftPad in Windows Settings > Apps. If you used the ZIP, turn off Settings > Text files in Windows if you set it up, then delete the folder. Settings and remembered tabs stay in `%LOCALAPPDATA%\SwiftPad` until you delete that too.

## What it does

### Put text or numbers on many lines at once

Press Alt+C, then type some text or let SwiftPad count for you.

<p align="center"><img src="docs/images/column-editor.gif" alt="The column editor numbering the lines of a CSV file"></p>

### See a replacement before you make it

Matches light up while you type. With a regular expression, SwiftPad shows what the next one will become. Replace in the selection, the file or every open tab, keep capitals as they were, or select all matches and type in all of them at once.

<p align="center"><img src="docs/images/find-and-replace.png" alt="The find and replace popup turning dates around with a regular expression"></p>

### Replace across a whole folder, safely

See every matching line before anything changes. SwiftPad keeps encodings and line endings, copies the originals first, and can put everything back with one command.

<p align="center"><img src="docs/images/replace-in-files.png" alt="Replace in files listing the matching lines in the light theme"></p>

### See what changed between two files

Press F8 to put two files side by side. The same lines stay next to each other, changed words are marked, and F7 takes you from one difference to the next. You can edit both sides while you compare.

<p align="center"><img src="docs/images/compare.png" alt="Two versions of a file side by side with their differences highlighted"></p>

### Everything else

| Area | What you get |
|---|---|
| **Code** | Syntax highlighting for 33 languages, function list, folding, bracket matching, word suggestions, auto-indent and comment toggles |
| **Editing** | Column and multiple selections, line sorting and clean-up, case conversion, bookmarks and macros |
| **Finding** | Find and replace with regular expressions in a file, all open tabs or a whole folder, mark or select all matches, earlier searches, filter files by name |
| **Links** | Web and mail addresses are underlined in every file, and Ctrl+click opens them |
| **Shortcuts** | Change any of them in a shortcut mapper like the one in Notepad++ |
| **Tabs** | Open tabs and unsaved text come back after you close SwiftPad or restart the PC. The first start brings over your tabs from Notepad++. Name a tab without saving it, drag tabs, split the view, or save sets of files as sessions |
| **Files** | Folder panel with folders that expand, recent files and live log following |
| **Large&nbsp;files** | Edit files up to 2 GB in full, or open larger ones a page at a time |
| **Markdown** | Press F9 to see it formatted and keep typing. Symbols hide until the caret is next to them |
| **CSV** | See columns lined up with lines between them, without changing the file. F9 turns it on or off |
| **JSON&nbsp;and&nbsp;XML** | Tidy, minify and check, with mistakes shown right under their line |
| **Plugins** | Runs plugins made for 64-bit Notepad++, with their menus, panels, toolbar buttons and shortcuts |
| **Formats** | UTF-8, UTF-16 and ANSI, with Windows, Unix and old Mac line endings |
| **Look** | 25 dark and light themes, one of them with the colors of Notepad++, or make your own. Also sharp text on every monitor, document map, full screen, zoom, printing |
| **Languages** | English, Brazilian Portuguese and Simplified Chinese, and you can [add another](docs/translating.md) |

See the [guide](docs/guide.md) for details.

## Benchmarks

SwiftPad 0.6.2 compared with Notepad++ 8.9.9.1 on the same PC.

### Speed

Times run from launch until everything is loaded and ready.

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/speed-files-dark.svg"><img src="docs/images/speed-files-light.svg" alt="Bar chart of the time to open files of different sizes"></picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/speed-folders-dark.svg"><img src="docs/images/speed-folders-light.svg" alt="Bar chart of the time to open folders of different sizes"></picture>

<!-- results -->

| Open | SwiftPad | Notepad++ | Speedup |
|---|---:|---:|---:|
| Empty window | **28 ms** | 314 ms | 11× |
| 1 code file | **29 ms** | 274 ms | 9.5× |
| 32 MiB file | **44 ms** | 296 ms | 6.7× |
| 256 MiB file | **111 ms** | 487 ms | 4.4× |
| 1 GiB file | **336 ms** | 1.16 s | 3.4× |
| 10,000 files | **34 ms** | 660 ms | 19× |
| 50,000 files | **42 ms** | 6.10 s | 145× |
| 100,000 files | **55 ms** | 22.0 s | 399× |

<!-- /results -->

### Working in large files

The same jobs in a 64 MiB log with 1.3 million lines, and in a folder of 10,000 files.

<!-- jobs -->

| Job | SwiftPad | Notepad++ | Speedup |
|---|---:|---:|---:|
| Search the whole log | **11 ms** | 290 ms | 26× |
| Count 1.3 million matches | **17 ms** | 402 ms | 23× |
| Replace 1.3 million matches | **200 ms** | 2.69 s | 13× |
| Undo the replacement | **106 ms** | 56.5 s | 531× |
| Change all line endings | **185 ms** | 15.8 s | 85× |
| Save the log | **79 ms** | 579 ms | 7.4× |
| Search 10,000 files | **125 ms** | 1.56 s | 13× |

<!-- /jobs -->

### Memory

With everyday files, SwiftPad uses 1 to 11 MiB and Notepad++ uses 31 to 41 MiB, as shown in Task Manager. About 10 seconds after you stop using it, SwiftPad gives its memory back to Windows and drops to about 0.1 MiB.

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/memory-use-dark.svg"><img src="docs/images/memory-use-light.svg" alt="Bar chart of the most memory used during everyday tasks"></picture>

All results are medians on a Ryzen 5 5600X with an NVMe SSD and Windows 11. [Full results, how they were measured, and how to run them yourself](docs/benchmarks.md).

## SwiftPad as a Notepad++ alternative

SwiftPad is a separate project, not a version of Notepad++, and isn't affiliated with it. Notepad++ is mature and has more features. SwiftPad is new and focuses on speed and a simple window. It doesn't have these yet:

- Support for every plugin. [Many popular Notepad++ plugins](docs/guide.md#plugins) already run in SwiftPad, and support for more will come over time. You download plugins yourself for now.
- Saved macros and custom languages.
- Project workspaces.
- Text encodings other than UTF-8, UTF-16 and your PC's ANSI code page.

This is an early release, so keep backups of important files.

## Build from source

With [Rust](https://rustup.rs) and PowerShell 7:

```powershell
git clone https://github.com/888slln/SwiftPad
cd SwiftPad
.\build.ps1 -Test
```

See [building and testing](docs/building.md) for more.

## Privacy

SwiftPad has no telemetry and no accounts. The only thing it does online by itself is look for a new version once a day. For that it asks GitHub about the [latest release](https://github.com/888slln/SwiftPad/releases/latest). Only if you choose to update, it downloads the same ZIP file you can get there. It sends the name SwiftPad and nothing else: no version, no ID and nothing about you or your PC. As with any website, GitHub sees your IP address. You can turn this off with Settings > Look for updates.

The version without the updater never goes online by itself. Clicking a web link still opens your browser. Plugins are separate programs and may do so in either version.

Settings, sessions, remembered tabs and earlier searches stay on your PC in `%LOCALAPPDATA%\SwiftPad`. Plugins are separate software and may behave differently.

## License

SwiftPad is under the [MIT License](LICENSE). It includes [Scintilla and Lexilla](https://www.scintilla.org) by Neil Hodgson, under [their own license](vendor/Scintilla-License.txt). SwiftPad is an independent project and isn't affiliated with Notepad++.
