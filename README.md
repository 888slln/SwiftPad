# SwiftPad 0.5 for Windows x64

Extract the ZIP and run SwiftPad.exe. Keep Scintilla.dll and Lexilla.dll next to it. No installation is required. This is an unsigned, independent editor written in Rust with a native Scintilla editing control.

## The window

- **Menu bar:** File to Help sit in the title row. Alt plus a letter opens one (F, E, S, V, N for Encoding, L, T for Settings, O for Tools, M, P, H) and F10 opens File. Left and Right move between menus. In a narrow window they fold into one button.
- **Toolbar:** hover over a button for its name and shortcut. Grey buttons have nothing to act on. The folder path is on the right: click a folder to show it.
- **Tabs:** drag to reorder, middle-click to close, right-click for more, double-click the empty strip for a new tab. A dot marks unsaved changes. Ctrl+Shift+T reopens a closed tab.
- **Folder panel:** drag its right edge to resize it.
- **Status bar:** click the language, line and column, line ending, encoding, INS or zoom to change it.
- **Theme:** the sun or moon at the far right switches it. SwiftPad starts dark.

Settings has the editor font and size, tab width, spaces for tabs, auto-indent, word suggestions, bracket closing and reopening the last session. Everything is kept in %LOCALAPPDATA%\SwiftPad.

## Replace in files

Open a folder, then press Ctrl+Shift+H. Find all lists the matching files with their counts. Replace all shows the totals and asks before it writes anything.

- Subfolders are included. Binary files, links, files over 128 MiB and .git, .hg, .svn and .jj folders are skipped. So are open files with unsaved changes.
- Encodings and line endings are kept. A file that cannot be changed safely keeps its original text and is reported.
- Search > Undo replace in files restores the last run until SwiftPad closes. Files changed again since then are left alone.
- The original files are copied to %LOCALAPPDATA%\SwiftPad\replaced first. Copies from earlier sessions are deleted after a week.

## Editing

- **Lines (Edit > Lines):** duplicate, delete, move, join, reverse, sort by text or number, remove duplicates or blanks. Sorting and clean-up use the selected lines, or the whole file when nothing is selected.
- **Typing help:** new lines keep the indentation, and files indented with spaces stay that way. Suggestions appear after three letters in code; Ctrl+Space asks for them anywhere. Tab or Enter accepts.
- **Comments:** Ctrl+Q for lines, Ctrl+Shift+Q for a block.
- **Highlights:** matching brackets, and other copies of a selected word. A bar beside the text marks edited lines (orange) and saved edits (green).
- **Function list (View):** the functions, types and headings in the file. Click one to go there. It follows the caret and updates when you pause typing. HTML, XML, JSON, YAML, Diff and plain text have no list, nor do files over 4 MiB. Names are found by a quick scan, so unusual code can be missed.
- **Column editor (Alt+C):** puts the same text, or counting numbers, on many lines. It uses the selected lines or column selection (Alt+drag). With nothing selected it fills from the caret down to the last line. Zeros pads the numbers to equal width.
- **Document map (View):** a miniature of the file. Click or drag to scroll.
- **Follow file changes (View):** keeps a growing log up to date. Other files ask before reloading when another program changes them.
- **Tools:** word count and MD5, SHA-1, SHA-256 or SHA-512, copied to the clipboard.
- **Printing:** File > Print.

There are 34 languages, picked by file name or from the Language menu.

## Open and navigate

- Drop files or a folder onto the window. Ctrl+O opens multiple files. Ctrl+Shift+O opens a folder.
- Double-click items in the folder panel to navigate. Ctrl+P filters the current directory by filename. Enter opens the first match. F5 reloads the folder.
- Ctrl+Shift+F searches the current folder and subfolders for exact, case-sensitive UTF-8 text on disk. Click **Scan**, then double-click a result to select the first match in that file. F5 cancels a scan or restores the directory view. Results exclude unreadable files and symbolic links. A match crossing pages can be only partly highlighted.
- Ctrl+F finds text in the current document or page. Ctrl+H opens Replace. Aa matches case, W whole words and .* regular expressions. Count and Mark all act on every match. F3 and Shift+F3 navigate matches, and Ctrl+F3 finds the selected word. Replace all stops at an empty match.
- Ctrl+G jumps to a line. Ctrl+F2 toggles bookmarks and F2 navigates them. Click the bookmark margin or use View to fold code.
- Ctrl+Tab cycles tabs. F6 splits the current document and another tab into side-by-side editors. With only one tab it opens a second blank document. Click either pane to edit it. F6 returns to a single pane.
- Ctrl+S saves, Ctrl+Shift+S saves under another name, Ctrl+W closes a tab. Edits can be undone and redone. Line endings are under Edit and encodings have their own menu.

## Large files

Above 128 MiB the default view shows roughly 1 MiB at a time. Alt+Left and Alt+Right navigate pages. Ctrl+J jumps to a page. Use File > Large file for first and last page. A long line may span pages. Line numbers, undo, selections and document search are local to each page.

**Edit part of a large UTF-8 file** with File > Large file > Enable editing this UTF-8 page. Save or undo edits before changing pages. Ctrl+S writes a complete temporary file, replaces the original and reloads the page in read-only mode. This requires free space for another copy and can take time. Save As and encoding conversion require a full load. Concurrent changes detected by timestamp or size cancel the page save.

**Edit the whole file** with File > Large file > Load entire file for editing, or launch `SwiftPad.exe --full "D:\logs\example.txt"`. Full loads block the UI until ready. UTF-8 text uses a bounded input buffer and one editable document. UTF-16 conversion consumes additional memory. The input limit for full editing is 2,000,000,000 bytes. Syntax styling is disabled for files above 8 MiB.

## Sessions, recovery and macros

- File > Save session records the folder, named file paths and caret or page positions in %LOCALAPPDATA%\SwiftPad\session.txt. Restore session reopens them on request. This does not save unsaved edits.
- Settings > Keep crash backups opts into unencrypted local snapshots at most every 10 seconds, for modified full documents up to 8 MiB. Backups for the current window are removed on clean exit. File > Recover interrupted edits opens surviving snapshots as untitled copies. Save recovered work under a name. After verifying the saved files, old .recovery files can be removed from %LOCALAPPDATA%\SwiftPad. Never enable this option for sensitive data unless local plaintext copies are acceptable.
- Ctrl+Shift+R starts or stops recording in the active editor. Ctrl+Shift+P replays the recorded edits. Macro > Play ten times groups the repetitions into one undo step. Switching tabs ends recording. One in-memory macro of up to 50,000 supported operations is kept per process. Clipboard commands use the current clipboard. Menu workflows and dialogs are excluded.
- Plugins > Load trusted x64 command DLL loads a manually selected Unicode Notepad++ plugin for this process. Only basic Scintilla selection commands are supported. NppConverter ASCII to HEX was tested. Other commands, docked panels, plugin notifications, plugin management, and broader host APIs are unsupported. Plugins have full process privileges and may crash SwiftPad. Load only DLLs you trust.

## Limits and safety

Use copies for important work. This release has partial Notepad++ compatibility. It lacks saved macros, user-defined languages, a shortcut editor, project workspaces, regular expressions in folder searches, and code pages other than the one Windows uses. UTF-8, BOM-marked UTF-16 LE/BE and ANSI are supported. ANSI files of 8 MiB or more show accented characters as raw bytes. Saving as ANSI stops if a character would be lost. Avoid editing binary files. Temporary-file replacement may change metadata and hard links. Saving through a symbolic link is disabled.

## Source and tests

Run `.\build.ps1 -Test` in PowerShell 7 from the source folder. This machine uses project-local w64devkit 2.12.1 with Rust GNU 1.98.1. A standard Rust MSVC setup with Windows SDK also works with the bundled DLLs. Lexilla comes from the official [SciTE x64 archive](https://www.scintilla.org/wscite570.zip). Scintilla 5.7.0 was rebuilt with an SSE2 line-break scan. See engine.ps1 to reproduce the modified build using the project-local MinGW compiler. Copy target/scintilla/bin/Scintilla.dll to vendor before rebuilding the app to use a regenerated engine. See License.txt for the third-party license.

quiet.ps1 runs test scripts at the same time on a hidden desktop. Run features-test.ps1, design-test.ps1, smoke.ps1, extended.ps1 and recovery.ps1 for the native GUI tests. They generate disposable files and open test windows. To reproduce the benchmark, extract [Notepad++ portable x64 8.9.9.1](https://github.com/notepad-plus-plus/notepad-plus-plus/releases/download/v8.9.9.1/npp.8.9.9.1.portable.x64.zip) to target/npp and run benchmark.ps1. It creates about 1.3 GiB of test data and 60,000 small files under the temporary directory. The 0.2 benchmark report is retained for historical reference. See REDESIGN.md and redesign.csv for the separate interface comparisons.

