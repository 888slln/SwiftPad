# Benchmarks

SwiftPad compared with Notepad++ 8.9.9.1 on the same PC. The memory results also include Windows Notepad.

## Speed

SwiftPad 0.5, with both programs measured in the same session.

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

<picture><source media="(prefers-color-scheme: dark)" srcset="images/speed-files-dark.svg"><img src="images/speed-files-light.svg" alt="Bar chart of the time to open files of different sizes"></picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="images/speed-folders-dark.svg"><img src="images/speed-folders-light.svg" alt="Bar chart of the time to open folders of different sizes"></picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="images/memory-dark.svg"><img src="images/memory-light.svg" alt="Bar chart of memory use with files of different sizes"></picture>

## Memory while idle and in use

SwiftPad 0.6.1. These are the numbers Task Manager shows for each program. Windows Notepad is the classic version, which has one file per window and no folder view, so three tests don't apply to it.

<!-- memory -->

| In use | SwiftPad | Notepad++ | Windows Notepad |
|---|---:|---:|---:|
| Empty window | 4.1 MiB | 32.9 MiB | 3.7 MiB |
| 1 code file | 4.6 MiB | 32.2 MiB | 2.3 MiB |
| 10 code files | 5.0 MiB | 35.0 MiB | — |
| 100 code files | 11.4 MiB | 39.3 MiB | — |
| 10,000-file folder | 3.4 MiB | 32.9 MiB | — |
| 64 MiB log | 73.6 MiB | 173 MiB | 202 MiB |
| 120 MiB UTF-16 | 70.1 MiB | 280 MiB | 126 MiB |
| 256 MiB file | 268 MiB | 304 MiB | 524 MiB |

| Idle, then after closing | SwiftPad idle | closed | Notepad++ idle | closed | Windows Notepad idle | closed |
|---|---:|---:|---:|---:|---:|---:|
| Empty window | 4.0 MiB | 4.1 MiB | 32.6 MiB | 32.9 MiB | 3.7 MiB | 3.7 MiB |
| 1 code file | 4.3 MiB | 4.4 MiB | 31.4 MiB | 32.3 MiB | 2.1 MiB | 2.2 MiB |
| 10 code files | 4.6 MiB | 2.4 MiB | 33.7 MiB | 32.3 MiB | — | — |
| 100 code files | 11.2 MiB | 3.5 MiB | 37.8 MiB | 31.5 MiB | — | — |
| 10,000-file folder | 3.3 MiB | 3.4 MiB | 32.8 MiB | 32.9 MiB | — | — |
| 64 MiB log | 72.7 MiB | 2.0 MiB | 173 MiB | 31.5 MiB | 138 MiB | 6.9 MiB |
| 120 MiB UTF-16 | 67.8 MiB | 2.1 MiB | 280 MiB | 31.7 MiB | 126 MiB | 4.0 MiB |
| 256 MiB file | 267 MiB | 2.0 MiB | 304 MiB | 31.1 MiB | 524 MiB | 10.0 MiB |

<!-- /memory -->

<picture><source media="(prefers-color-scheme: dark)" srcset="images/memory-use-dark.svg"><img src="images/memory-use-light.svg" alt="Bar chart of the most memory used during everyday tasks"></picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="images/memory-big-dark.svg"><img src="images/memory-big-light.svg" alt="Bar chart of the most memory used with large files"></picture>

- **Everyday files:** SwiftPad used 3 to 12 MiB and Notepad++ used 32 to 40 MiB. Typing, scrolling, searching and changing tabs added less than 1 MiB in SwiftPad.
- **Very large files:** SwiftPad needs little more than the text itself. Editing a 256 MiB file took 268 MiB, down from 508 MiB in SwiftPad 0.6.0.
- **Windows Notepad:** it used less than SwiftPad with an empty window (3.7 against 4.1 MiB) and with one code file (2.3 against 4.6 MiB). It has no tabs or syntax colours. With large files it used 1.8 to 2.7 times as much as SwiftPad.
- **Highlighting:** Notepad++ keeps style information for the log and the UTF-16 file, which takes as much memory as the text. SwiftPad shows files over 8 MiB without syntax colours, which is a large part of the difference there.
- **A huge edit:** doubling the text of the 64 MiB log peaked at 267 MiB in SwiftPad and 475 MiB in Notepad++.
- **One page at a time:** a 1 GiB file used 6.0 MiB in SwiftPad's default view, which loads only the current page.
- **After closing files:** all three programs gave most of the memory for large files back to Windows.
- **Idle processor use:** SwiftPad used 1.2 to 2.9 ms per second and Notepad++ used 5.1 to 6.5 ms. Windows Notepad does almost nothing while idle and stayed under 0.3 ms. All of them are well under 1% of one processor core.

### How memory was measured

- **Steps:** open the files, wait until the program settles, leave it idle for 10 seconds, show every tab, type 40 lines, scroll to the end, search the whole file, wait 5 seconds, then close everything. The script checks that each step worked. An empty window and the folder only had the typing step. The log was also saved. In the log and the UTF-16 file only two lines were typed, because Notepad++ took over a minute to handle more. Windows Notepad also typed two lines in the 256 MiB file.
- **In use:** the highest reading during those steps, checked about every 15 ms.
- **Runs:** one warm-up, then five measured runs of each program, alternating which went first. The tables show medians. The cases ran side by side on a hidden desktop. Windows Notepad and the single code file were measured afterwards in a separate session on the same PC, with the programs running at the same time.
- **Files:** the single code file and the 10 code files are about 100 KB of JavaScript each, and the 100 code files about 20 KB each. The log has 1.3 million short lines. SwiftPad loaded the 256 MiB file in full.
- **Notepad++:** the portable version with default settings and its bundled plugins.
- **Windows Notepad:** the classic `notepad.exe` included with Windows 11. The newer Notepad app reopens the tabs from last time, so it wasn't tested. Doubling the text and undoing it was only tested in SwiftPad and Notepad++.
- **Why the speed table shows more:** it uses the full working set, which includes Windows files shared with other programs. These numbers leave that out.

## How speed was measured

- **PC:** AMD Ryzen 5 5600X, 16 GB of memory, NVMe SSD, Windows 11 Pro.
- **Runs:** one warm-up, then five measured launches of each program for each task, alternating which went first. The 100,000-file folder had three. The table shows medians.
- **What counts as ready:** the window is visible, the editor holds every byte of the file or the list holds every file name, and the window responds. It isn't the time until the first pixel or the first keystroke.
- **Files:** generated text in 128-byte lines. SwiftPad ran with `--full`, which loads the whole file. Without it, files over 128 MiB open one page at a time and appear sooner.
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
| 0.6 → 0.6.1 | 49.2 → 49.9 ms | 152.1 → 136.7 ms | 51.9 → 52.8 ms |

## Run them yourself

1. [Build SwiftPad](building.md).
2. Extract [Notepad++ portable 8.9.9.1](https://github.com/notepad-plus-plus/notepad-plus-plus/releases/download/v8.9.9.1/npp.8.9.9.1.portable.x64.zip) to `target/npp`.
3. Run these in PowerShell 7, and avoid using the PC until they finish:

```powershell
.\benchmarks\benchmark.ps1
.\benchmarks\stress.ps1
.\benchmarks\memory.ps1
.\benchmarks\report.ps1
```

They need about 3 GB in your temporary folder and create 160,000 small files there. Every run is recorded in [`benchmarks/results`](../benchmarks/results).
