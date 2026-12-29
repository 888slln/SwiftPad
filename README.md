<p align="center"><img src="docs/images/hero.png" alt="SwiftPad showing a Rust file with the folder panel, document map and function list"></p>

<h3 align="center">A fast, compact text and code editor for Windows</h3>

<p align="center">
Opens in about 35 ms. Loads a 1 GiB file in under half a second.<br>
No account, no telemetry, no administrator rights.
</p>

<p align="center">
<a href="https://github.com/888slln/SwiftPad/releases/latest"><b>Download</b></a> ·
<a href="docs/guide.md">Guide</a> ·
<a href="docs/shortcuts.md">Shortcuts</a> ·
<a href="docs/benchmarks.md">Benchmarks</a> ·
<a href="CHANGELOG.md">Changelog</a>
</p>

<p align="center">
<img src="https://img.shields.io/badge/Windows-x64-6a4ce2" alt="Windows x64">
<img src="https://img.shields.io/badge/download-2_MB-6a4ce2" alt="2 MB download">
<img src="https://img.shields.io/badge/made_with-Rust-6a4ce2" alt="Made with Rust">
<a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-6a4ce2" alt="MIT License"></a>
</p>

SwiftPad is a native Windows editor in the spirit of Notepad++. It has the everyday tools you'd expect in a small, tidy window, and it stays quick with very large files and folders. It's written in Rust and built on [Scintilla](https://www.scintilla.org), the same editing engine Notepad++ uses.

## Install

Pick one from the [latest release](https://github.com/888slln/SwiftPad/releases/latest):

- **`SwiftPad-Setup-x64.exe`** installs SwiftPad for your account and adds it to the Start menu and to Open with for text files. Run a newer one to update.
- **`SwiftPad-x64.zip`** needs no installation. Extract it anywhere and run `SwiftPad.exe`.

SwiftPad isn't code-signed, so Windows may warn you the first time. Each release lists the SHA-256 hash of both files so you can check your download. It's tested on Windows 11. 64-bit Windows 10 should work but hasn't been tested.

To uninstall, remove SwiftPad in Windows Settings > Apps. If you used the ZIP, turn off Settings > Text files in Windows if you set it up, then delete the folder. Settings and remembered tabs stay in `%LOCALAPPDATA%\SwiftPad` until you delete that too.

## What it does

### Put text or numbers on many lines at once

Press Alt+C, then type some text or let SwiftPad count for you.

<p align="center"><img src="docs/images/column-editor.gif" alt="The column editor numbering the lines of a CSV file"></p>

### Replace across a whole folder, safely

See every matching file and its count before anything changes. SwiftPad keeps encodings and line endings, copies the originals first, and can put everything back with one command.

<p align="center"><img src="docs/images/replace-in-files.png" alt="Replace in files listing matching files in the light theme"></p>

### Everything else

| Area | What you get |
|---|---|
| **Code** | Syntax highlighting for 33 languages, function list, folding, bracket matching, word suggestions, auto-indent and comment toggles |
| **Editing** | Column and multiple selections, line sorting and clean-up, case conversion, bookmarks and macros |
| **Finding** | Find and replace with regular expressions, count and mark all, find in files, filter files by name |
| **Tabs** | Open tabs and unsaved text come back after you close SwiftPad or restart the PC. Drag tabs, split the view, or save sets of files as sessions |
| **Files** | Folder panel, recent files and live log following |
| **Large files** | Edit files up to 2 GB in full, or open larger ones a page at a time |
| **Formats** | UTF-8, UTF-16 and ANSI, with Windows, Unix and old Mac line endings |
| **Look** | Dark and light themes, document map, full screen, zoom, printing |

See the [guide](docs/guide.md) for details.

## Benchmarks

SwiftPad 0.6.1 compared with Notepad++ 8.9.9.1 and the classic Windows Notepad on the same PC.

### Speed

Times run from launch until everything is loaded and ready. The number in brackets is how many times as long it took as SwiftPad. Windows Notepad has no folder view and can't open the 1 GiB file.

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/speed-files-dark.svg"><img src="docs/images/speed-files-light.svg" alt="Bar chart of the time to open files of different sizes"></picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/speed-folders-dark.svg"><img src="docs/images/speed-folders-light.svg" alt="Bar chart of the time to open folders of different sizes"></picture>

<!-- results -->

| Open | SwiftPad | Notepad++ | Windows Notepad |
|---|---:|---:|---:|
| Empty window | **35 ms** | 360 ms (10×) | 42 ms (1.2×) |
| 1 code file | **31 ms** | 288 ms (9.3×) | 54 ms (1.7×) |
| 32 MiB file | **44 ms** | 316 ms (7.1×) | 146 ms (3.3×) |
| 256 MiB file | **139 ms** | 594 ms (4.3×) | 779 ms (5.6×) |
| 1 GiB file | **358 ms** | 1.17 s (3.3×) | — |
| 10,000 files | **41 ms** | 677 ms (17×) | — |
| 50,000 files | **44 ms** | 6.66 s (153×) | — |
| 100,000 files | **68 ms** | 28.1 s (411×) | — |

<!-- /results -->

### Memory

With everyday files, SwiftPad uses 2 to 11 MiB and Notepad++ uses 31 to 41 MiB, as shown in Task Manager. The classic Windows Notepad comes close with one small file, at 2.3 MiB against 2.0 MiB. For large files it needs 1.8 to 2.8 times as much as SwiftPad.

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/memory-use-dark.svg"><img src="docs/images/memory-use-light.svg" alt="Bar chart of the most memory used during everyday tasks"></picture>

All results are medians on a Ryzen 5 5600X with an NVMe SSD and Windows 11. The folders are deliberately extreme. With a few hundred files, both programs feel instant. [How it was measured, and how to run it yourself](docs/benchmarks.md).

## Compared with Notepad++

Notepad++ is mature and has more features. SwiftPad is new and focuses on speed and a simple window. It doesn't have these yet:

- A plugin library. SwiftPad can run a few simple Notepad++ plugins, but most won't work.
- Saved macros, a shortcut editor and custom languages.
- Project workspaces, and regular expressions when searching folders.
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

## Code signing policy

SwiftPad is applying for free code signing by SignPath.io with a certificate from SignPath Foundation. Releases aren't signed yet. The [code signing policy](docs/code-signing.md) covers what will be signed, who approves it, and privacy.

## License

SwiftPad is under the [MIT License](LICENSE). It includes [Scintilla and Lexilla](https://www.scintilla.org) by Neil Hodgson, under [their own license](vendor/Scintilla-License.txt). SwiftPad is an independent project and isn't affiliated with Notepad++.
