# SwiftPad guide

SwiftPad is a text editor for 64-bit Windows. There are two ways to get it:

- **Setup:** run `SwiftPad-Setup-x64.exe`. It installs SwiftPad for your account in `%LOCALAPPDATA%\Programs\SwiftPad`. Remove SwiftPad in Windows Settings > Apps.
- **ZIP:** extract it, keep the files together and run `SwiftPad.exe`. To remove it, turn off Settings > Text files in Windows if you set it up, then delete the folder.

Both keep settings, recent files and remembered tabs in `%LOCALAPPDATA%\SwiftPad`. Removing the program leaves that folder, so delete it as well if you don't want to keep them.

If your PC has an Arm processor, such as a Snapdragon, get the files with `arm64` in their name instead of `x64`. Plugins are the only reason not to, see [Which plugins work](#which-plugins-work).

Each of them also comes without the updater, with `Without-Updater` in its file name (`Offline` in 0.11 and 0.12). That version never goes online by itself and won't tell you about new versions. See [Updates](#updates).

- [The window](#the-window)
- [Open and navigate](#open-and-navigate)
- [Find and replace](#find-and-replace)
- [Editing](#editing)
- [Compare two files](#compare-two-files)
- [Markdown](#markdown)
- [CSV files](#csv-files)
- [JSON and XML](#json-and-xml)
- [Large files](#large-files)
- [Remembered tabs](#remembered-tabs)
- [Sessions and macros](#sessions-and-macros)
- [Plugins](#plugins)
- [Updates](#updates)
- [Limits and safety](#limits-and-safety)

## The window

- **Menu bar:** the menus share a row with the window buttons. Alt plus a letter opens one (F, E, S, V, N for Encoding, L, T for Settings, O for Tools, M, P, A for Themes, H) and F10 opens File. Left and Right move between menus. In a narrow window they become one button.
- **Toolbar:** hover over a button for its name and shortcut. A grey button isn't available right now. The folder path is on the right. Click any part of it to go there.
- **Tabs:** drag to reorder, middle-click to close, right-click for more, double-click the empty strip for a new tab. A dot marks unsaved changes. Ctrl+Shift+T reopens a closed tab. Tabs without a file are called new 1, new 2 and so on. To give one another name without saving it, right-click it and choose Rename.
- **Folder panel:** drag its right edge to resize it. The X in its corner closes it, and the folder button in the toolbar opens it again. Click the arrow of a folder to see what is inside, or use the Right and Left keys.
- **Status bar:** click the language, line and column, line ending, encoding, INS or zoom to change it.
- **Themes:** pick one of 25 in the Themes menu, which shows the colors of each. Notepad++ has the usual colors of that editor. The sun or moon at the far right goes between your last dark and last light one. SwiftPad starts dark.
- **Your own theme:** choose Themes > Make your own theme. It opens a small text file with the colors in use, such as `background = #C7EDCC`. Change them and save to see the result. The file is in `%LOCALAPPDATA%\SwiftPad\themes`, and its name is the name of the theme. You can put a theme of Notepad++ there too, or its `stylers.xml`. SwiftPad takes the background, text, selection and C++ colors from it.
- **Language:** SwiftPad uses the language of Windows if it has it, and English if not. It comes in English, Brazilian Portuguese and Simplified Chinese. Settings > SwiftPad language picks another. You can also [add one or improve one](translating.md).

Settings has the editor font and size, tab width, spaces for tabs, auto-indent, word suggestions, bracket closing and remembering tabs.

The first start after a restart takes a little longer, because Windows checks the program and reads it from the disk. To avoid that, turn on Settings > Get ready when Windows starts. SwiftPad then loads for a moment after you sign in and closes again, so nothing keeps running.

**Text files in Windows:** Settings > Text files in Windows adds SwiftPad to Open with, puts Edit with SwiftPad in the menu that a right-click on a file opens, and gives the text files it opens their own icon. That menu item also works with several files selected. On Windows 11 it is under Show more options. The setup program has already done this. Windows only lets you choose the default app yourself, so SwiftPad offers to open that page in Windows Settings. Choose the same menu item again to update it after moving the SwiftPad folder, or to remove it. `SwiftPad.exe --register` and `SwiftPad.exe --unregister` do the same without a window.

**Shortcuts:** Settings > Shortcut mapper lists every command with its keys. Search for a command or for keys such as Ctrl+K, then:

- Press Enter or choose Change, press the keys you want, and save. If another command has them, it says so, and that one loses them when you save.
- Clear takes a shortcut away, Reset brings back the usual one, and Reset all does that for everything.
- Esc can be a shortcut too. It still closes popups and suggestions first.

Commands of plugins are in the list as well. Languages and themes aren't. Your changes are in `%LOCALAPPDATA%\SwiftPad\shortcuts.txt`. Other SwiftPad windows use them after a restart.

## Open and navigate

- **Open:** Ctrl+O opens files and Ctrl+Shift+O opens a folder. You can also drop either onto the window.
- **Folder panel:** double-click a file to open it. The arrow next to a folder shows what is inside below it, and a double-click goes to that folder. Ctrl+P filters the list by name, with the folders you opened, and Enter opens the first match. F5 refreshes it.
- **Links:** web and mail addresses are underlined in every file. Ctrl+click opens one, and a normal click shows the address in the status bar.
- **Go to:** Ctrl+G goes to a line. Ctrl+F2 sets a bookmark, and F2 goes to the next one.
- **Fold code:** click the margin or use the View menu.
- **Tabs:** Ctrl+Tab goes to the next tab. Ctrl+W closes the current one.
- **Split view:** F6 shows two tabs side by side. Click a side to edit it, and press F6 again to close the split.
- **Save:** Ctrl+S saves and Ctrl+Shift+S saves under another name. Line endings are in the Edit menu, and encodings have their own menu.

## Find and replace

Ctrl+F finds, Ctrl+H replaces and Ctrl+Shift+F searches the open folder. They share one popup that stays open while you work. Drag it by any empty part. It moves out of the way if it would cover a match.

- **Matches:** they light up in the text as you type, and the field shows how many there are. Enter goes to the next one and Shift+Enter to the previous one. F3 and Shift+F3 do the same after you close the popup, and Ctrl+F3 finds the selected word.
- **Replace:** changes the current match and goes to the next one. With a regular expression or Keep capitals, you see what it will become under the options first. Replace all changes the whole file in one undo step. All tabs does it in every open tab, after showing you how many matches each one has.
- **Only in selection:** searches just the text you selected. It's switched on for you if you select several lines before you open the popup.
- **Keep capitals:** if you replace *one* with *two*, One becomes Two and ONE becomes TWO.
- **Use \n and \t:** type `\n` for a line break, `\t` for a tab and `\x41` or `\u00e9` for any other character.
- **Regular expression:** in the new text, `$1` is the first group and `$0` the whole match. `\U` and `\L` turn what follows into capitals or small letters until `\E`, and `\u` and `\l` do that for one letter. If a pattern isn't valid, the popup says why.
- **Select all:** selects every match, so you can type in all places at once. The ⋯ menu can also mark the matches or bookmark their lines.
- **Earlier texts:** press Up in a field, or click its arrow. They are stored in `%LOCALAPPDATA%\SwiftPad\searches.txt`, unless you turn off Settings > Remember tabs and unsaved text. The arrow's menu can clear them.

### In a folder

Find all lists the matching lines under each file. Double-click one to go to it. F5 stops the search or returns to the folder. The list shows up to 100 lines of a file and 20,000 rows in total, but every match is counted.

Replace all shows the files with their counts and asks before it writes anything.

- Subfolders are included. Binary files, symbolic links and `.git`, `.hg`, `.svn` and `.jj` folders are skipped. Replace also skips files over 128 MiB and open files with unsaved changes.
- SwiftPad keeps encodings and line endings. If it can't change a file safely, it leaves the file alone and tells you.
- Search > Undo replace in files restores the last run until SwiftPad closes. Files changed again since then are left alone.
- The original files are copied to `%LOCALAPPDATA%\SwiftPad\replaced` first. Copies from earlier sessions are deleted after a week.

## Editing

- **Lines (Edit > Lines):** duplicate, delete, move, join, reverse, sort by text or number, remove duplicates or blanks. Sorting and clean-up use the selected lines, or the whole file when nothing is selected.
- **Typing help:** new lines keep the indentation, and files indented with spaces stay that way. Suggestions appear after three letters in code; Ctrl+Space asks for them anywhere. Tab or Enter accepts.
- **Comments:** Ctrl+Q for lines, Ctrl+Shift+Q for a block.
- **Highlights:** matching brackets, and other copies of a selected word. A bar beside the text marks edited lines (orange) and saved edits (green).
- **Function list (View):** the functions, types and headings in the file. Click one to go there. The list follows the caret and updates when you pause typing. It isn't available for HTML, XML, JSON, YAML, Diff, plain text or files over 4 MiB. It can miss names in unusual code.
- **Column editor (Alt+C):** puts the same text, or counting numbers, on many lines. It uses the selected lines or column selection (Alt+drag). With nothing selected it fills from the caret down to the last line. Leading zeros gives all numbers the same width.
- **Document map (View):** a miniature of the file. Click or drag to scroll.
- **Follow file changes (View):** keeps a growing log up to date. Other files ask before reloading when another program changes them.
- **Tools:** word count and MD5, SHA-1, SHA-256 or SHA-512, copied to the clipboard.
- **Printing:** File > Print chooses the printer, number of copies, and whole file or selection.

SwiftPad highlights 33 languages. It picks one from the file name, or you can choose it from the Language menu.

A new tab has no file name, so SwiftPad looks at the text instead. Put some C++ in it and the status bar says C++. It stays on Plain text when it isn't sure, and it never picks Markdown by itself. If it gets one wrong, click the language in the status bar and choose another. That tab then keeps your choice.

## Compare two files

Open both files and press F8. With more than two tabs, SwiftPad asks which one to compare with. You can also right-click a tab and choose Compare with.

- The same lines stay next to each other, and empty rows fill the gaps. Lines that are only on the left are red, lines that are only on the right are green, and lines that changed are purple with the different words marked.
- F7 and Shift+F7 go to the next and previous difference. The strip on the right shows where they are. Click it to go there.
- Both sides scroll and zoom together. You can edit either one, and the comparison updates when you pause typing.
- Different line endings don't count as a difference. Tools > Ignore spaces when comparing leaves out spaces and tabs too.
- Tools > Compare with the saved version shows what you've changed since you last saved.
- Other tabs still work normally. Go back to either file to see the comparison again, and press F8 to end it.

Files that are shown a page at a time, or are larger than 64 MiB, can't be compared.

## Markdown

Press F9 in a Markdown file to see it formatted. Headings are larger, bold and italic text looks that way, and lists, checkboxes, quotes, links and code have their own look. Only the view changes, so the file stays plain Markdown.

- **Typing:** keep editing as usual. Symbols such as `**` are hidden until the caret is in the text they belong to.
- **Bold and italic:** Ctrl+B and Ctrl+I change the selection or the word at the caret, and change it back.
- **Links:** Ctrl+click opens web and mail links. A normal click shows the address in the status bar.
- **Tables:** these keep their symbols and a font of one width, so columns that line up in the file still do.
- **On or off:** F9, the toolbar button or View > Show formatted Markdown. SwiftPad remembers your choice. While you compare files you always see the source.

Pictures aren't shown, only their description. Bold or italic text that continues on the next line keeps its symbols, and so do lines with more than 16,000 characters. Files over 8 MiB are always shown as source.

## CSV files

SwiftPad lines up the columns of `.csv`, `.tsv` and `.tab` files and draws lines between them. Only the view changes. The file keeps its commas, and you edit it as usual.

- **On or off:** press F9, click the table button in the toolbar, or choose View > Show CSV columns. SwiftPad remembers your choice.
- **Separators:** commas, semicolons, tabs and vertical bars all work, and SwiftPad picks the right one. A separator inside quotes stays part of its cell.
- **Long cells:** a cell with more than 100 characters pushes the rest of its row to the right.
- **Cells with line breaks:** each line is lined up by itself, so these rows can look uneven.

Word wrap has no effect while columns show.

## JSON and XML

The Tools menu can tidy a file with one item per line (Ctrl+Shift+J), minify it, or only check it. If there's a mistake, SwiftPad goes to it, says what's wrong under the line, and leaves the text as it was.

- Values and their order never change. In XML, neither does text that is mixed with tags. Comments stay too, except when you minify.
- With something selected, only that part changes.
- Undo brings back the old layout in one step.

## Large files

SwiftPad shows files over 128 MiB one page at a time, about 1 MiB each. Alt+Left and Alt+Right change the page, and Ctrl+J jumps to one. Line numbers, undo, selections and Find apply to the current page. A very long line can continue on the next page.

- **Edit one page (UTF-8 only):** choose File > Large file > Edit this page. Save or undo your edits before you change pages. Saving writes a complete new copy before it replaces the original, so you need enough free disk space for one. If another program has changed the file, SwiftPad cancels the save.
- **Edit the whole file:** choose File > Large file > Load whole file, or run `SwiftPad.exe --full "D:\logs\example.txt"`. This works up to 2 GB. The window doesn't respond until the file has loaded. You also need this for Save as and for changing the encoding.

Files over 8 MiB are shown without syntax highlighting.

## Remembered tabs

SwiftPad picks up where you left off. When you open it again, your tabs are back with the text you hadn't saved, your place in each file, bookmarks, the folder and the window's position. This also works after a restart, a crash or a power cut.

- **When it's stored:** about two seconds after a change, and when you close SwiftPad. After a power cut you could lose the last few seconds of typing.
- **Closing:** SwiftPad closes without asking, because unsaved text is kept. Closing a single tab still asks.
- **Longer text:** SwiftPad stores it in full once, and after that only what changed. This keeps the wear on your SSD low.
- **Large text:** the full copy is made when you pause typing if the text is over 8 MiB, and only when you close SwiftPad if it's over 64 MiB.
- **Changed files:** if another program changed a file that you also have unsaved edits in, SwiftPad asks which version to keep. Deleted files are left out. Files on a drive that isn't connected stay on the list for next time.
- **One window:** opening another file adds a tab to the window that's already open. File > Open new window (Ctrl+Shift+N) opens a separate one. Its tabs aren't remembered, so it asks about unsaved text when you close it.
- **Privacy:** the copies in `%LOCALAPPDATA%\SwiftPad\tabs` aren't encrypted. If you work with sensitive text, turn off Settings > Remember tabs and unsaved text. That deletes them, and SwiftPad asks about unsaved text when you close it.

Remembered text isn't a replacement for saving. Save anything important to a file.

### Coming from Notepad++

The first time SwiftPad starts, it opens the tabs you had in Notepad++, in the same order and at the same place in each file. Bookmarks and unsaved text come along too, and so does the folder if Folder as Workspace was showing. Notepad++ keeps its own tabs, and nothing in its folder is changed.

- **Close Notepad++ first:** it writes its list of tabs when it closes, so SwiftPad may see an older one while it's open.
- **Only once:** this happens by itself when SwiftPad has never been used on your PC. After that, each program has its own tabs.
- **Any time:** File > Open tabs from Notepad++ adds them to the tabs you have open. Files that are open already aren't opened twice, and a folder that is open stays.
- **What's left out:** files that no longer exist, all but the first folder, and the tabs of a portable Notepad++. Nothing is opened if Notepad++ is set not to remember its tabs.

## Sessions and macros

- **Sessions:** File > Save session keeps the folder, the open files and your place in each one. Restore session opens them again. Unsaved text isn't included.
- **Macros:** Ctrl+Shift+R starts and stops recording, and Ctrl+Shift+P plays the macro. Macro > Play ten times counts as one undo step. SwiftPad keeps one macro until you close it. Changing tabs stops the recording. Menus and dialogs aren't recorded.

## Plugins

SwiftPad runs plugins made for the 64-bit version of Notepad++. Download one from its author, then choose Plugins > Add plugin and pick the `.zip` or `.dll` file. It's ready right away, and SwiftPad loads it from then on. A plugin can do anything your account can, so add only ones you trust.

- **Commands:** each plugin has its own menu under Plugins. Its keyboard shortcuts and toolbar buttons work too. If SwiftPad already uses a shortcut, SwiftPad keeps it. Settings > Shortcut mapper can change them.
- **Panels:** drag the edge to resize a panel. Right-click its heading to move it to another side or into its own window, or double-click the heading to switch. Open panels come back the next time.
- **Languages:** some plugins color a type of file. Their languages are at the end of the Language menu, and SwiftPad picks them by file type.
- **Turning one off:** choose Turn off or remove at the end of the plugin's menu.
- **Updating:** add the newer version the same way, then open SwiftPad again.
- **Files:** Plugins > Open plugins folder shows where they are. Each plugin has a folder with the same name as its `.dll` file, and `Config` holds their settings.

### Which plugins work

These have been tried in SwiftPad, and most of their commands do the same as in Notepad++:

- **Comparing and files:** ComparePlus, Explorer, NavigateTo, NppFavorites
- **Data:** CSV Lint, CSV Query, JSON Viewer, JsonTools, XML Tools, XML Treeview, Poor Man's T-SQL Formatter
- **Writing and code:** Code Alignment, Columns++, DSpellCheck, EditorConfig, MarkdownPanel, MarkdownViewer++, NppSnippets, Task List, TextFX
- **Scripts and tools:** HEX-Editor, jN, LuaScript, NppExec, Python Script

Others may work too, and support for more will come over time. Plugins that draw on top of the text or change Notepad++'s own windows are the most likely to have trouble. 32-bit plugins don't work.

The Arm64 version of SwiftPad only runs plugins made for Arm64, and many plugins don't have one. If you need one of the others on an Arm PC, use the x64 version of SwiftPad.

### If a plugin crashes

SwiftPad usually keeps running. If a command crashes, SwiftPad tells you and the plugin stays on. If a plugin crashes on its own, SwiftPad turns it off until the next start. A plugin that closes SwiftPad while loading stays off until you turn it on again.

## Updates

About once a day, SwiftPad looks for a new version on GitHub. If there is one, a small **Update available** box appears at the top, next to the window buttons. Nothing is downloaded or changed until you click it and agree.

- **Update:** click the box, then Update and restart. SwiftPad downloads the new version, puts it in place and restarts.
- **Your text:** all tabs and unsaved text come back, even if Settings > Remember tabs and unsaved text is off. You can keep typing while it downloads. The restart waits until you pause.
- **What doesn't come back:** undo history, a comparison, a split view, search results and a recorded macro. SwiftPad names the ones you have before you agree. If you start one of them after that, it doesn't restart until you click the box again.
- **Not now:** ignore the box and keep working. It stays there for when you want it.
- **Check yourself:** Help > Check for updates looks right away.
- **Off:** turn off Settings > Look for updates. Help > Check for updates still works.
- **What is sent:** the name SwiftPad, and nothing about you, your PC or your version. GitHub sees your IP address, like any website.
- **Safety:** the download must match the SHA-256 hash that GitHub lists for it. If anything goes wrong, all files stay as they were.

If SwiftPad is in a folder that you can't change without administrator rights, it can't update itself there.

**The version without the updater** (`SwiftPad-Without-Updater-Setup-x64.exe` or `SwiftPad-Without-Updater-x64.zip`) has none of these menu items, and it never goes online by itself. To update it, run its newer setup, or close SwiftPad and extract its newer ZIP over the old files. Help > About says "offline" if you have this one. To change to the other one, install or extract that one in the same place. Your settings and tabs stay.

## Limits and safety

This is an early release, so keep backups of important files.

- **Not included yet:** saved macros, custom languages and project workspaces.
- **Encodings:** UTF-8, UTF-16 with a byte order mark, and your PC's ANSI code page. ANSI files of 8 MiB or more show accented letters as codes. SwiftPad won't save as ANSI if that would lose a character.
- **Binary files:** don't edit these in SwiftPad.
- **Links:** saving can break hard links and reset some file properties. SwiftPad doesn't save through symbolic links. Open the original file instead.
