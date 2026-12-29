# Building and testing

## Build

You need [Rust](https://rustup.rs) and [PowerShell 7](https://github.com/PowerShell/PowerShell). With Rust's default Windows setup you also need the Visual Studio C++ build tools and a Windows SDK.

```powershell
.\build.ps1
```

The build goes to `dist/SwiftPad`, with a ZIP next to it. Add `-Test` to run the unit tests too.

If `target/w64devkit` holds [w64devkit](https://github.com/skeeto/w64devkit) 2.12.1, the script uses it with Rust 1.98.1 for GNU instead. The published builds are made that way.

## Test

```powershell
cargo test
.\tests\run.ps1
```

`tests/run.ps1` runs twelve GUI test suites against the real app at the same time. It uses a hidden desktop and temporary settings, so it doesn't affect your open windows or preferences. To run one suite, name it:

```powershell
.\tests\run.ps1 'features.ps1 -Part column'
```

Three unit tests are skipped by default. Two need the Microsoft Print to PDF printer and the other needs a Notepad++ plugin in `target/npp`.

## Project layout

| Path | Contents |
|---|---|
| `src/main.rs` | Window, commands and documents |
| `src/chrome.rs` | Everything drawn around the editor |
| `src/edit.rs`, `src/column.rs` | Text commands and the column editor |
| `src/find.rs`, `src/replace.rs` | Folder search and replace |
| `src/outline.rs`, `src/lang.rs` | Function list and languages |
| `src/io.rs`, `src/large.rs` | Loading, saving, encodings and very large files |
| `src/menus.rs`, `src/sheet.rs` | Menus, messages, and the font and print windows |
| `src/view.rs`, `src/prefs.rs` | Document map, printing and settings |
| `src/features.rs`, `src/plugin.rs` | Macros, sessions, recovery and plugins |
| `tests/` | GUI tests |
| `benchmarks/` | Speed and memory measurements, with their results |
| `vendor/` | Scintilla and Lexilla |

## The editing engine

`vendor/Lexilla.dll` comes from the official [SciTE archive](https://www.scintilla.org/wscite570.zip). `vendor/Scintilla.dll` is Scintilla 5.7.0 with the changes in [`tools/engine.patch`](../tools/engine.patch):

- A faster scan for line breaks.
- Large text buffers grow in place, so the text is never copied to make room.
- Styles, keyboard shortcuts and control character names are shared between tabs until one of them changes.
- Hidden tabs keep no drawing data.

`tools/build-engine.ps1` downloads the original source, checks its hash, applies the patch and builds it. Copy the result from `target/scintilla/bin` to `vendor` to use it.

`tests/engine.c` checks the changed engine against the original. It makes the same random edits in both and stops at the first difference. The top of the file shows how to run it.
