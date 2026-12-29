# Benchmarks

SwiftPad 0.6.1 compared with Notepad++ 8.9.9.1 on the same PC.

## Speed

The time from launch until everything is loaded and ready.

<picture><source media="(prefers-color-scheme: dark)" srcset="images/speed-files-dark.svg"><img src="images/speed-files-light.svg" alt="Bar chart of the time to open files of different sizes"></picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="images/speed-folders-dark.svg"><img src="images/speed-folders-light.svg" alt="Bar chart of the time to open folders of different sizes"></picture>

<!-- results -->

| Open | SwiftPad | Notepad++ | Speedup |
|---|---:|---:|---:|
| Empty window | **35 ms** | 360 ms | 10× |
| 1 code file | **31 ms** | 288 ms | 9.3× |
| 32 MiB file | **44 ms** | 316 ms | 7.1× |
| 256 MiB file | **139 ms** | 594 ms | 4.3× |
| 1 GiB file | **358 ms** | 1.17 s | 3.3× |
| 10,000 files | **41 ms** | 677 ms | 17× |
| 50,000 files | **44 ms** | 6.66 s | 153× |
| 100,000 files | **68 ms** | 28.1 s | 411× |

<!-- /results -->

## Memory while idle and in use

These are the numbers Task Manager shows for each program, without the Windows files that all programs share.

<picture><source media="(prefers-color-scheme: dark)" srcset="images/memory-use-dark.svg"><img src="images/memory-use-light.svg" alt="Bar chart of the most memory used during everyday tasks"></picture>

<!-- memory -->

| In use | SwiftPad | Notepad++ | Notepad++ uses |
|---|---:|---:|---:|
| Empty window | **1.5 MiB** | 30.8 MiB | 21× as much |
| 1 code file | **2.0 MiB** | 31.7 MiB | 16× as much |
| 10 code files | **4.4 MiB** | 34.9 MiB | 7.9× as much |
| 100 code files | **10.9 MiB** | 41.3 MiB | 3.8× as much |
| 10,000-file folder | **2.9 MiB** | 34.8 MiB | 12× as much |
| 64 MiB log | **72.4 MiB** | 173 MiB | 2.4× as much |
| 120 MiB UTF-16 | **69.7 MiB** | 280 MiB | 4.0× as much |
| 256 MiB file | **268 MiB** | 302 MiB | 1.1× as much |

| Idle, then after closing | SwiftPad idle | closed | Notepad++ idle | closed |
|---|---:|---:|---:|---:|
| Empty window | 1.4 MiB | 1.4 MiB | 30.5 MiB | 30.8 MiB |
| 1 code file | 1.7 MiB | 1.5 MiB | 31.1 MiB | 31.6 MiB |
| 10 code files | 4.1 MiB | 1.8 MiB | 33.7 MiB | 32.2 MiB |
| 100 code files | 10.6 MiB | 2.9 MiB | 39.7 MiB | 33.4 MiB |
| 10,000-file folder | 2.8 MiB | 2.8 MiB | 34.8 MiB | 34.8 MiB |
| 64 MiB log | 71.4 MiB | 1.4 MiB | 172 MiB | 31.2 MiB |
| 120 MiB UTF-16 | 66.6 MiB | 1.6 MiB | 280 MiB | 31.5 MiB |
| 256 MiB file | 266 MiB | 1.4 MiB | 302 MiB | 29.1 MiB |

<!-- /memory -->

- **Everyday files:** SwiftPad used 2 to 11 MiB and Notepad++ used 31 to 41 MiB. Typing, scrolling, searching and changing tabs added less than half a MiB in SwiftPad.
- **Very large files:** both programs keep the whole text in memory while you edit it, so the results are closer. A 256 MiB file took 268 MiB in SwiftPad and 302 MiB in Notepad++. SwiftPad 0.6.0 needed 508 MiB.
- **Highlighting:** Notepad++ keeps style information for the log and the UTF-16 file, which takes as much memory as the text. SwiftPad shows files over 8 MiB without syntax colours, which is a large part of the difference there.
- **A huge edit:** doubling the text of the 64 MiB log peaked at 266 MiB in SwiftPad and 475 MiB in Notepad++. Both keep the extra text for undo until the file is closed.
- **One page at a time:** SwiftPad opens files over 128 MiB as pages unless you ask for the whole file. A 1 GiB file opened in under 40 ms and used 3.5 MiB.
- **After closing files:** both programs gave the memory for large files back to Windows.
- **Idle processor use:** none that could be measured in SwiftPad. Notepad++ used about 0.9 ms per second, which is under 0.1% of one processor core.

### How memory was measured

- **Steps:** open the files, wait until the program settles, wait 7 more seconds, leave it idle for 10 seconds, show every tab, type 40 lines, scroll to the end, search the whole file, wait 5 seconds, then close everything. The script checks that each step worked. An empty window and the folder only had the typing step. The log was also saved. In the log and the UTF-16 file only two lines were typed, because Notepad++ took over a minute to handle more.
- **In use:** the highest reading during those steps, checked about every 15 ms.
- **Runs:** one warm-up, then five measured runs of each program, alternating which went first. The tables show medians. All programs were measured in one session. The cases ran side by side on a hidden desktop.
- **A fair start:** every program was started with the usual Windows environment variables, as if from File Explorer. SwiftPad used its default settings, with no tabs from an earlier run.
- **Idle:** text boxes in Windows stop blinking the caret after 5 seconds without a key press. The 7-second wait lets that happen first.
- **Files:** the single code file and the 10 code files are about 100 KB of JavaScript each, and the 100 code files about 20 KB each. The log has 1.3 million short lines. SwiftPad loaded the 256 MiB file in full.
- **Notepad++:** the portable version with default settings and its bundled plugins.
- **Windows Notepad:** the raw results also include the classic `notepad.exe`. It isn't in the tables because it has no tabs, folder view or syntax colours.

## How speed was measured

- **PC:** AMD Ryzen 5 5600X, 16 GB of memory, NVMe SSD, Windows 11 Pro.
- **Runs:** one warm-up, then five measured launches of each program for each task, alternating which went first. The 1 GiB file had seven and the 100,000-file folder three. The tables show medians. A first set of 1 GiB runs varied too much, so both programs were measured again.
- **What counts as ready:** the window is visible, the editor holds every byte of the file or the list holds every file name, and the window responds. It isn't the time until the first pixel or the first keystroke. SwiftPad only shows its window once the file is ready. With the 1 GiB file, Notepad++ shows an empty one sooner while it's still loading.
- **Files:** a small JavaScript file of about 70 KB, and generated text in 128-byte lines for the large ones. SwiftPad ran with `--full`, which loads the whole file. The page view of the 1 GiB file was timed separately, seven times.
- **Folders:** one flat folder of small text files. Notepad++ opened it with Folder as Workspace. Only names are listed, and no contents are read.
- **Notepad++:** the portable version with its bundled plugins, started without a session.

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
