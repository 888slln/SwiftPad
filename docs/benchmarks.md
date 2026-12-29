# Benchmarks

SwiftPad 0.6.1 compared with Notepad++ 8.9.9.1 and the classic Windows Notepad on the same PC.

## Speed

The time from launch until everything is loaded and ready. The number in brackets is how many times as long it took as SwiftPad. Windows Notepad has no folder view, and it can't open the 1 GiB file because it's "too large for Notepad".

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

<picture><source media="(prefers-color-scheme: dark)" srcset="images/speed-files-dark.svg"><img src="images/speed-files-light.svg" alt="Bar chart of the time to open files of different sizes"></picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="images/speed-folders-dark.svg"><img src="images/speed-folders-light.svg" alt="Bar chart of the time to open folders of different sizes"></picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="images/memory-dark.svg"><img src="images/memory-light.svg" alt="Bar chart of memory use with files of different sizes"></picture>

This is the full working set just after opening, which includes Windows files shared with other programs:

<!-- sets -->

| Open | SwiftPad | Notepad++ | Windows Notepad |
|---|---:|---:|---:|
| Empty window | 11 MiB | 65 MiB | 17 MiB |
| 1 code file | 12 MiB | 67 MiB | 18 MiB |
| 32 MiB file | 45 MiB | 134 MiB | 85 MiB |
| 256 MiB file | 276 MiB | 339 MiB | 540 MiB |
| 1 GiB file | 1,068 MiB | 1,155 MiB | — |
| 10,000 files | 13 MiB | 70 MiB | — |
| 50,000 files | 18 MiB | 86 MiB | — |
| 100,000 files | 25 MiB | 106 MiB | — |

<!-- /sets -->

## Memory while idle and in use

These are the numbers Task Manager shows for each program, without the shared files. Windows Notepad has one file per window and no folder view, so three tests don't apply to it.

<!-- memory -->

| In use | SwiftPad | Notepad++ | Windows Notepad |
|---|---:|---:|---:|
| Empty window | 1.5 MiB | 30.8 MiB | 1.7 MiB |
| 1 code file | 2.0 MiB | 31.7 MiB | 2.3 MiB |
| 10 code files | 4.4 MiB | 34.9 MiB | — |
| 100 code files | 10.9 MiB | 41.3 MiB | — |
| 10,000-file folder | 2.9 MiB | 34.8 MiB | — |
| 64 MiB log | 72.4 MiB | 173 MiB | 202 MiB |
| 120 MiB UTF-16 | 69.7 MiB | 280 MiB | 125 MiB |
| 256 MiB file | 268 MiB | 302 MiB | 524 MiB |

| Idle, then after closing | SwiftPad idle | closed | Notepad++ idle | closed | Windows Notepad idle | closed |
|---|---:|---:|---:|---:|---:|---:|
| Empty window | 1.4 MiB | 1.4 MiB | 30.5 MiB | 30.8 MiB | 1.7 MiB | 1.7 MiB |
| 1 code file | 1.7 MiB | 1.5 MiB | 31.1 MiB | 31.6 MiB | 2.0 MiB | 2.1 MiB |
| 10 code files | 4.1 MiB | 1.8 MiB | 33.7 MiB | 32.2 MiB | — | — |
| 100 code files | 10.6 MiB | 2.9 MiB | 39.7 MiB | 33.4 MiB | — | — |
| 10,000-file folder | 2.8 MiB | 2.8 MiB | 34.8 MiB | 34.8 MiB | — | — |
| 64 MiB log | 71.4 MiB | 1.4 MiB | 172 MiB | 31.2 MiB | 138 MiB | 6.9 MiB |
| 120 MiB UTF-16 | 66.6 MiB | 1.6 MiB | 280 MiB | 31.5 MiB | 125 MiB | 4.0 MiB |
| 256 MiB file | 266 MiB | 1.4 MiB | 302 MiB | 29.1 MiB | 524 MiB | 9.9 MiB |

<!-- /memory -->

<picture><source media="(prefers-color-scheme: dark)" srcset="images/memory-use-dark.svg"><img src="images/memory-use-light.svg" alt="Bar chart of the most memory used during everyday tasks"></picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="images/memory-big-dark.svg"><img src="images/memory-big-light.svg" alt="Bar chart of the most memory used with large files"></picture>

- **Everyday files:** SwiftPad used 2 to 11 MiB and Notepad++ used 31 to 41 MiB. Typing, scrolling, searching and changing tabs added less than half a MiB in SwiftPad.
- **Windows Notepad:** it came close with an empty window (1.7 against 1.5 MiB) and with one code file (2.3 against 2.0 MiB). It has no tabs or syntax colours. With large files it used 1.8 to 2.8 times as much as SwiftPad.
- **Very large files:** SwiftPad needs little more than the text itself. Editing a 256 MiB file took 268 MiB, down from 508 MiB in SwiftPad 0.6.0.
- **Highlighting:** Notepad++ keeps style information for the log and the UTF-16 file, which takes as much memory as the text. SwiftPad shows files over 8 MiB without syntax colours, which is a large part of the difference there.
- **A huge edit:** doubling the text of the 64 MiB log peaked at 266 MiB in SwiftPad and 475 MiB in Notepad++. Both keep the extra text for undo until the file is closed.
- **One page at a time:** a 1 GiB file used 3.5 MiB in SwiftPad's default view, which loads only the current page.
- **After closing files:** all three programs gave most of the memory for large files back to Windows.
- **Idle processor use:** none that could be measured in SwiftPad and Windows Notepad. Notepad++ used about 0.9 ms per second, which is under 0.1% of one processor core.

### How memory was measured

- **Steps:** open the files, wait until the program settles, wait 7 more seconds, leave it idle for 10 seconds, show every tab, type 40 lines, scroll to the end, search the whole file, wait 5 seconds, then close everything. The script checks that each step worked. An empty window and the folder only had the typing step. The log was also saved. In the log and the UTF-16 file only two lines were typed, because Notepad++ took over a minute to handle more. Windows Notepad also typed two lines in the 256 MiB file.
- **In use:** the highest reading during those steps, checked about every 15 ms.
- **Runs:** one warm-up, then five measured runs of each program, alternating which went first. The tables show medians. All three programs were measured in one session. The cases ran side by side on a hidden desktop.
- **A fair start:** every program was started with the usual Windows environment variables, as if from File Explorer. SwiftPad used its default settings, with no tabs from an earlier run.
- **Idle:** text boxes in Windows stop blinking the caret after 5 seconds without a key press. The 7-second wait lets that happen first.
- **Files:** the single code file and the 10 code files are about 100 KB of JavaScript each, and the 100 code files about 20 KB each. The log has 1.3 million short lines. SwiftPad loaded the 256 MiB file in full.
- **Notepad++:** the portable version with default settings and its bundled plugins.
- **Windows Notepad:** the classic `notepad.exe` included with Windows 11. The newer Notepad app reopens the tabs from last time, so it wasn't tested. Doubling the text and undoing it was only tested in SwiftPad and Notepad++.

## How speed was measured

- **PC:** AMD Ryzen 5 5600X, 16 GB of memory, NVMe SSD, Windows 11 Pro.
- **Runs:** one warm-up, then five measured launches of each program for each task, alternating which went first. The 1 GiB file had seven and the 100,000-file folder three. The tables show medians. A first set of 1 GiB runs varied too much, so both programs were measured again.
- **What counts as ready:** the window is visible, the editor holds every byte of the file or the list holds every file name, and the window responds. It isn't the time until the first pixel or the first keystroke. SwiftPad only shows its window once the file is ready. The others can show an empty one sooner while they're still loading: Windows Notepad did for files of 32 MiB and more, and Notepad++ for the 1 GiB file.
- **Files:** a small JavaScript file of about 70 KB, and generated text in 128-byte lines for the large ones. SwiftPad ran with `--full`, which loads the whole file. Without it, files over 128 MiB open one page at a time and appear sooner.
- **Folders:** one flat folder of small text files. Notepad++ opened it with Folder as Workspace. Only names are listed, and no contents are read.
- **Notepad++:** the portable version with its bundled plugins, started without a session.
- **Memory:** the full working set 120 ms after ready, not the peak.

The folders are deliberately extreme. With a few hundred files, both programs feel instant. Every file had been read once before, so Windows had it cached. Your results will depend on your disk, antivirus and plugins.

The speed of saving, typing and searching wasn't measured.

## Between versions

Each comparison ran two SwiftPad versions side by side in its own session. Compare numbers within a row, not between rows.

| Versions | Empty window | 256 MiB file | 10,000 files |
|---|---:|---:|---:|
| 0.1 → 0.2 | 49.5 → 47.4 ms | 299.0 → 149.3 ms | 50.2 → 50.6 ms |
| 0.2 → 0.3 | 49.0 → 47.4 ms | 146.4 → 136.3 ms | 49.4 → 49.6 ms |
| 0.3 → 0.4 | 56.8 → 58.8 ms | 156.0 → 158.9 ms | 59.2 → 65.8 ms |
| 0.4 → 0.5 | 48.7 → 49.9 ms | 149.3 → 148.7 ms | 54.1 → 56.2 ms |
| 0.5 → 0.6 | 48.9 → 49.5 ms | 165.7 → 165.4 ms | 59.6 → 57.8 ms |
| 0.6 → 0.6.1 | 50.1 → 38.1 ms | 151.6 → 118.4 ms | 48.9 → 38.1 ms |

## Run them yourself

1. [Build SwiftPad](building.md).
2. Extract [Notepad++ portable 8.9.9.1](https://github.com/notepad-plus-plus/notepad-plus-plus/releases/download/v8.9.9.1/npp.8.9.9.1.portable.x64.zip) to `target/npp`.
3. Run these in PowerShell 7, and avoid using the PC until they finish:

```powershell
.\benchmarks\benchmark.ps1
.\benchmarks\memory.ps1
.\benchmarks\report.ps1
```

They need about 3 GB in your temporary folder and create 160,000 small files there. Every run behind these tables is recorded in [`benchmarks/results`](../benchmarks/results).
