# Changelog

## 0.14.0

- SwiftPad is available in Brazilian Portuguese and Simplified Chinese. It uses the language of Windows if it has it, and English if not. Settings > SwiftPad language picks another. You can [add a language](docs/translating.md) with a text file. Thanks to Joe-rq for the Chinese texts.
- Folders in the folder panel have an arrow that shows what is inside, without leaving the folder you are in.
- Make your own theme with Themes > Make your own theme, or put a theme of Notepad++ in the themes folder.
- There is a theme with the usual colors of Notepad++.
- A new tab recognizes the language of the code you put in it and colors it. Click the language in the status bar to choose another.
- There is a version for Windows on Arm, as a setup program and a ZIP. It runs plugins made for Arm64. For other plugins, use the x64 version.

## 0.13.0

- Change any keyboard shortcut in Settings > Shortcut mapper, as in Notepad++. Search for a command, press the keys you want, and it tells you if something else has them. You can close tabs with Esc, for example.
- Web and mail addresses are underlined in every file, and Ctrl+click opens them.
- Tabs without a file are called new 1, new 2 and so on. Right-click one and choose Rename to call it something else without saving it. The name comes back after a restart, and is suggested when you save.
- Right-click one or more files in File Explorer and choose Edit with SwiftPad. Setup adds it. If you use the ZIP, turn it on with Settings > Text files in Windows.
- The downloads of the offline version are now called Without-Updater, because that is the only difference.

## 0.12.0

- Coming from Notepad++? The first time SwiftPad starts, it opens the tabs you had there, with your place in each file, bookmarks, unsaved text and the folder. Notepad++ keeps its own tabs. If you already use SwiftPad, File > Open tabs from Notepad++ does the same.

## 0.11.1

- The icons show on Windows 10. Before, they came from a font that only Windows 11 has, so Windows 10 drew empty boxes in their place.

## 0.11.0

- See Markdown formatted with F9, and keep typing in it. Symbols are hidden until the caret is next to them. Ctrl+B and Ctrl+I make text bold and italic, and Ctrl+click opens links.
- SwiftPad tells you when there is a new version. Once a day it looks on GitHub, and a small box at the top offers the update. Click it and agree to update and restart, or ignore it. All tabs and unsaved text come back. It sends nothing about you or your PC, and Settings > Look for updates turns it off. Help > Check for updates looks right away.
- There is also an offline version for people who want no connection at all. It has no updater in it, and you update it yourself.
- Text that was rescued from a crashed extra window is no longer overwritten when you open another one.
- A language that you picked for a tab without a file is still used after a restart.
- Markdown files and makefiles have their colors. Before, they stayed plain until you typed in them.
- Markdown headings are colored to the end of the line, and text in italics is slanted.

## 0.10.1

- 22 more themes, with Dracula, Nord, Monokai, One Dark, Tokyo Night, Gruvbox, Solarized, Catppuccin and GitHub among them. They are in the new Themes menu, next to Plugins, which shows the colors of each one. The sun and moon button goes between your last dark and last light theme.
- Save as lists 95 types of files. It starts with the type of the file you have open, adds the right extension when you leave it out, and opens in the folder of the file.
- Saving keeps the creation date of a file, and whether it is hidden. It also keeps its permissions, so a file that only you could open stays that way.
- Cut and copy take the whole line when nothing is selected. Before, their buttons were grey and the keys did nothing.
- Typing in a very long line is up to four times faster.
- SwiftPad can open as fast after a restart as it does later on. Turn on Settings > Get ready when Windows starts. It loads once after you sign in, then closes again.
- The first start after installing or updating with the setup program is faster.
- Menus open at once, without a light outline that stayed until the pointer moved over them.
- Security: the setup program only loads Windows libraries from the Windows folder. Before, a harmful file with the right name in your downloads folder could have run with it.

## 0.10.0

- CSV and TSV files show their columns lined up, with lines between them. The file itself doesn't change. Turn it on or off with F9, the toolbar button or View > Show CSV columns, and SwiftPad remembers your choice.

## 0.9.0

- SwiftPad now runs plugins made for 64-bit Notepad++, with their menus, panels, toolbar buttons and shortcuts. Plugins > Add plugin takes the `.zip` or `.dll` file.
- Plugins load by themselves when SwiftPad opens. You can turn each one off or remove it from its menu.
- Languages that plugins bring along are in the Language menu, and color the files they are for.
- ComparePlus, NppExec, XML Tools, JSON Viewer, Python Script and other popular plugins have been tried. [The guide](docs/guide.md#plugins) has the list. Support for more will come over time.
- SwiftPad usually keeps running when a plugin crashes.

## 0.8.2

- The folder panel stays closed after a restart if you closed it.
- A slow or busy disk no longer holds up replacing.

## 0.8.1

- The folder panel has a button to close it. The folder button in the toolbar opens it again.
- F5 no longer opens the folder panel after you closed it.

## 0.8.0

- Find and replace is now a popup that you can drag anywhere, with all options written out. It stays open while you work and moves aside when it would cover a match.
- Matches light up as you type, with a live count such as 3 of 12.
- With a regular expression or Keep capitals, see what a match will become before you replace it.
- Replace only in the selection or in all open tabs, and keep capitals as they were.
- Select all matches to type in every place at once, or bookmark their lines.
- Up brings back earlier searches and replacements.
- `\n` and `\t` can stand for line breaks and tabs without regular expressions.
- Regular expressions are the same everywhere. They can match across lines, and Replace in files has them too.
- Go to line, Filter files and the column editor use the same popup.
- A screen full of marked or highlighted matches is drawn about five times faster.
- Smaller fixes in regular expressions, such as replacing `^` or `$` on every line.

## 0.7.0

- Compare two files side by side with F8. The same lines stay next to each other, changed words are marked, and F7 goes to the next difference. Tools > Compare with the saved version shows what you've changed since you last saved.
- Tidy, minify and check JSON and XML from the Tools menu. A mistake is explained right under its line.
- Find in files can ignore case, match whole words and use regular expressions. It lists the matching lines, and also searches UTF-16 and ANSI files.
- Text stays sharp when you move the window to a monitor with a different display scale.
- The contents of the window follow while you drag its edge.
- Fixed regular expressions in the Find bar that sometimes missed a match or found the wrong text.

## 0.6.2

- Writes far less to your disk. Unsaved text used to be stored in full about every two seconds while you typed. Now SwiftPad stores longer text once and then only what changed. Typing in a 7 MiB file for 19 seconds wrote 7 MiB instead of 63.
- Gives its memory back to Windows about 10 seconds after you stop using it, which leaves about 0.1 MiB in use. With a very large file open, it waits until you've been in another window for a minute.
- Counting, marking and replacing text, and changing line endings, is at least 4 times faster in large files. Undoing a big replacement is too.
- Find in files and Replace in files search several files at once.
- Find goes on from the other end of the file when it reaches the end or the start.
- Saving a file that hasn't changed no longer writes it again.
- Text typed just after moving the caret is stored on time.

## 0.6.1

- Open tabs and unsaved text come back when you open SwiftPad again, even after a restart, a crash or a power cut. This replaces crash backups. You can turn it off in Settings.
- New setup program that installs SwiftPad for your account. The ZIP is still available.
- Opens faster. An empty window and a large file both take about a quarter less time than in 0.6.0.
- Opening another file adds a tab to the open window. File > Open new window opens a separate one.
- SwiftPad does nothing at all while it's idle, and the caret stops blinking after a while, as in other Windows text boxes.
- Lower memory use, with or without files open.
- Editing a very large file no longer needs a second copy of it in memory.
- Each open tab uses less memory, and hidden tabs give back what they used for drawing.
- Large UTF-16 files load a piece at a time and use far less memory.
- Settings > Text files in Windows adds SwiftPad to Open with and gives text files their own icon.
- Other apps now show the name SwiftPad instead of SwiftPad.exe.
- Saving and undoing a replacement try again for a moment if another program, such as a virus scanner, is using the file.
- Clearer menu names and error messages.

## 0.6.0

- Menus, messages and questions now match the rest of the app, in dark and light. Buttons say what they do, like Save or Replace all.
- New font picker with a preview. It lists only code fonts unless you ask for all of them.
- New print window for choosing the printer, number of copies, and whole file or selection.
- Text fields and the title bar have matching right-click menus.
- Open folder uses the current Windows folder picker.

## 0.5.0

- Function list for 28 languages. It follows the caret and updates as you type.
- Column editor for putting text or counting numbers on many lines.
- Replace in files, with a preview, safety copies and undo.
- Version details in the program's file properties.

Versions before 0.5.0 were never published.

## 0.4.0

- Smaller text and a compact layout with a menu bar and an icon toolbar.
- Auto-indent, word suggestions, comment toggles, line sorting and clean-up, and case conversion.
- Document map, bracket matching, highlighted copies of the selected word, and markers for edited lines.
- Recent files, reopen closed tab, tab dragging, and a prompt when another program changes a file.
- Log following, printing, full screen, file hashes, ANSI files and saved settings.

## 0.3.0

- Tabs in the title bar, a resizable folder panel, and light and dark themes that are remembered.
- Layout inspired by [Smooth](https://github.com/fursonek/smooth) and [RustyFiles](https://www.rustyfiles.com/).

## 0.2.0

- Loading a 256 MiB document takes about half as long as in 0.1.
- Lower memory use for very large folders.

## 0.1.0

- First version.
