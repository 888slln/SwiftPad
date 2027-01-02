# Building and testing

## Build

You need [Rust](https://rustup.rs) and [PowerShell 7](https://github.com/PowerShell/PowerShell). With Rust's default Windows setup you also need the Visual Studio C++ build tools and a Windows SDK.

```powershell
.\build.ps1
```

The build goes to `dist/SwiftPad`, and the offline version without the updater to `dist/SwiftPad-Without-Updater`. Next to them are a ZIP and a setup program for each. To build only the offline version, use `cargo build --release --features offline`. Add `-Test` to run the unit tests too.

If `target/w64devkit` holds [w64devkit](https://github.com/skeeto/w64devkit) 2.12.1, the script uses it with Rust 1.98.1 for GNU instead. The published x64 builds are made that way.

On an Arm PC, `build.ps1` makes the Arm64 version, with `arm64` in the file names. The published ones come from the Arm machine that also tests them on GitHub.

## Test

```powershell
cargo test
.\tests\run.ps1
```

`tests/run.ps1` runs the GUI test suites against the real app at the same time. It uses a hidden desktop and temporary settings, so it doesn't affect your open windows or preferences. To run one suite, name it:

```powershell
.\tests\run.ps1 'features.ps1 -Part column'
```

The test for the setup program isn't part of these, because installing changes your registry. `.\tests\run.ps1 'setup.ps1'` only opens it and cancels. Adding `-Full` installs SwiftPad and removes it again, so use a spare PC or a virtual machine for that. `.\tests\monitor.ps1` changes the scale of the display, but only on a build server.

The update tests use a small server on your PC in place of GitHub. A copy that Cargo just built never updates itself, and setting `SWIFTPAD_UPDATES` to `off` stops any copy from looking. The offline version has its own test:

```powershell
.\tests\run.ps1 'offline.ps1' -Exe dist/SwiftPad-Without-Updater/SwiftPad.exe
```

The plugin tests build a small plugin from `tests/plugin` and load that.

Two unit tests are skipped by default because they need the Microsoft Print to PDF printer.

## Project layout

| Path | Contents |
|---|---|
| `src/main.rs` | Window, commands and documents |
| `src/chrome.rs` | Everything drawn around the editor |
| `src/edit.rs`, `src/column.rs` | Text commands and the column editor |
| `src/scan.rs` | Fast text search |
| `src/prompt.rs` | The popup for find, replace, go to line and the like |
| `src/find.rs`, `src/replace.rs` | Folder search and replace |
| `src/pattern.rs` | Regular expressions |
| `src/compare.rs`, `src/diff.rs` | Two files side by side, and what differs between them |
| `src/tidy.rs` | JSON and XML |
| `src/table.rs` | Columns of CSV files |
| `src/markdown.rs` | Markdown with its formatting |
| `src/outline.rs`, `src/lang.rs` | Function list and languages |
| `src/io.rs`, `src/large.rs` | Loading, saving, encodings and very large files |
| `src/menus.rs`, `src/sheet.rs` | Menus, messages, and the font, print and shortcut windows |
| `src/keys.rs` | Changed keyboard shortcuts |
| `src/links.rs` | Web addresses in every file |
| `src/view.rs`, `src/prefs.rs` | Document map, printing and settings |
| `src/session.rs`, `src/changes.rs` | Remembered tabs, unsaved text and the shared window |
| `src/features.rs` | Macros and saved sessions |
| `src/plugin.rs`, `src/answer.rs` | Loading plugins, and answering what they ask |
| `src/dock.rs`, `src/dark.rs` | Panels of plugins, and the dark theme for their windows |
| `src/install.rs`, `src/shell.rs` | Setup, removal, Open with and file icons |
| `src/update.rs` | New versions from GitHub |
| `src/guess.rs` | Guessing the language of a new tab |
| `src/late.rs`, `src/hook.rs` | Windows functions loaded when needed, and changes to controls |
| `tests/` | GUI tests |
| `benchmarks/` | Speed and memory measurements, with their results |
| `vendor/` | Scintilla and Lexilla, with those for Arm in `vendor/arm64` |

## The editing engine

`vendor/Lexilla.dll` comes from the official [SciTE archive](https://www.scintilla.org/wscite570.zip). `vendor/Scintilla.dll` is Scintilla 5.7.0 with the changes in [`tools/engine.patch`](../tools/engine.patch):

- A faster scan for line breaks.
- Large text buffers grow in place, so the text is never copied to make room.
- Styles, keyboard shortcuts and control character names are shared between tabs until one of them changes.
- Hidden tabs keep no drawing data.
- C++ objects share the memory pool of the main program.
- Drag and drop gets ready just after the window opens, not before.
- The coloured boxes behind matches are drawn about five times faster.
- Notes between lines can fill the whole row with a colour and have any number of rows. Comparing files uses that.
- Text with separators can be drawn as a table. CSV files use that.

`tools/build-engine.ps1` downloads the original source, checks its hash, applies the patch and builds it. Copy the result from `target/scintilla/bin` to `vendor` to use it.

For Arm, extract [llvm-mingw](https://github.com/mstorsjo/llvm-mingw) 20261215 to `target/llvm` and add `-Arm64`. That builds Lexilla too, which is unchanged. Copy both to `vendor/arm64`.

`tests/engine.c` checks the changed engine against the original. It makes the same random edits in both and stops at the first difference. The top of the file shows how to run it.
