<p align="center"><img src="docs/images/hero.png" alt="SwiftPad showing a Rust file with the folder panel, document map and function list"></p>

<h3 align="center">A fast, compact text and code editor for Windows</h3>

<p align="center">
Opens in about 50 ms. Loads a 1 GiB file in about half a second.<br>
No installer, no account, no telemetry.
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

SwiftPad is a native Windows editor in the spirit of Notepad++. It has the everyday tools you'd expect, a small and tidy interface, and it stays quick when files and folders get huge. It's written in Rust around [Scintilla](https://www.scintilla.org), the same editing engine Notepad++ uses.

## Install

1. Download `SwiftPad-x64.zip` from the [latest release](https://github.com/888slln/SwiftPad/releases/latest).
2. Extract it anywhere.
3. Run `SwiftPad.exe`.

SwiftPad isn't code-signed, so Windows may warn you the first time. Each release lists the ZIP's SHA-256 hash so you can check your download. SwiftPad was tested on Windows 11. It should also run on 64-bit Windows 10, but nobody has tried that yet.

To uninstall, delete the SwiftPad folder and `%LOCALAPPDATA%\SwiftPad`, which holds its settings and backups.

## What it does

### Put text or numbers on many lines at once

Press Alt+C, then type some text or let SwiftPad count for you.

<p align="center"><img src="docs/images/column-editor.gif" alt="The column editor numbering the lines of a CSV file"></p>

### Replace across a whole folder, safely

See every matching file and its count before anything changes. Encodings and line endings are kept, the originals are copied first, and one command puts everything back.

<p align="center"><img src="docs/images/replace-in-files.png" alt="Replace in files listing matching files in the light theme"></p>

### Everything else

| Area | What you get |
|---|---|
| **Code** | Syntax highlighting for 33 languages, function list, folding, bracket matching, word suggestions, auto-indent and comment toggles |
| **Editing** | Column and multiple selections, line sorting and clean-up, case conversion, bookmarks and macros |
| **Finding** | Find and replace with regular expressions, count and mark all, find in files, filter files by name |
| **Files** | Folder panel, tabs you can drag, split view, recent files, sessions, crash backups, live log following |
| **Big files** | Edit files up to 2 GB in full, or open larger ones instantly a page at a time |
| **Formats** | UTF-8, UTF-16 and ANSI, with Windows, Unix and old Mac line endings |
| **Look** | Dark and light themes, document map, full screen, zoom, printing |

The [guide](docs/guide.md) covers all of it.

## Benchmarks

SwiftPad 0.5 against Notepad++ 8.9.9.1 on the same PC. Times run from launch until everything is loaded and ready.

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/speed-files-dark.svg"><img src="docs/images/speed-files-light.svg" alt="Bar chart of the time to open files of different sizes"></picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/speed-folders-dark.svg"><img src="docs/images/speed-folders-light.svg" alt="Bar chart of the time to open folders of different sizes"></picture>

<!-- results -->

| Open | SwiftPad | Notepad++ | Speedup | SwiftPad memory | Notepad++ memory |
|---|---:|---:|---:|---:|---:|
| Empty window | **52 ms** | 338 ms | 6.5× | 28 MiB | 66 MiB |
| 32 MiB file | **66 ms** | 369 ms | 5.6× | 61 MiB | 135 MiB |
| 256 MiB file | **173 ms** | 590 ms | 3.4× | 293 MiB | 340 MiB |
| 1 GiB file | **490 ms** | 1.36 s | 2.8× | 1,086 MiB | 1,156 MiB |
| 10,000 files | **56 ms** | 706 ms | 13× | 30 MiB | 70 MiB |
| 50,000 files | **57 ms** | 7.49 s | 131× | 35 MiB | 86 MiB |
| 100,000 files | **68 ms** | 23.5 s | 344× | 41 MiB | 107 MiB |

<!-- /results -->

These are medians on a Ryzen 5 5600X with an NVMe SSD and Windows 11. The folders are extreme on purpose: with a few hundred files, both programs feel instant. [How it was measured, and how to run it yourself](docs/benchmarks.md).

## Should you switch from Notepad++?

Notepad++ is mature and does more. SwiftPad is new, and it's a good fit if you want speed and a cleaner window. It doesn't have these yet:

- A plugin library. It can load a few simple Notepad++ command plugins, but most won't work.
- Saved macros, a shortcut editor and custom languages.
- Project workspaces, and regular expressions when searching folders.
- Text encodings beyond UTF-8, UTF-16 and your PC's own ANSI code page.

It's an early release, so keep backups of important files.

## Build it

With [Rust](https://rustup.rs) and PowerShell 7:

```powershell
git clone https://github.com/888slln/SwiftPad
cd SwiftPad
.\build.ps1 -Test
```

See [building and testing](docs/building.md) for the details.

## Code signing policy

SwiftPad is applying for free code signing by SignPath.io with a certificate from SignPath Foundation. Releases aren't signed yet. The [code signing policy](docs/code-signing.md) covers what will be signed, who approves it, and privacy.

## License

SwiftPad is under the [MIT License](LICENSE). It includes [Scintilla and Lexilla](https://www.scintilla.org) by Neil Hodgson, under [their own license](vendor/Scintilla-License.txt). SwiftPad is an independent project and isn't affiliated with Notepad++.
