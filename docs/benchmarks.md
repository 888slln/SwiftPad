# Benchmarks

SwiftPad 0.6.2 compared with Notepad++ 8.9.9.1 on the same PC.

## Speed

The time from launch until everything is loaded and ready.

<!-- results -->

| Open | SwiftPad | Notepad++ | Speedup |
|---|---:|---:|---:|
| Empty window | **28 ms** | 314 ms | 11× |
| 1 code file | **29 ms** | 274 ms | 9.5× |
| 32 MiB file | **44 ms** | 296 ms | 6.7× |
| 256 MiB file | **111 ms** | 487 ms | 4.4× |
| 1 GiB file | **336 ms** | 1.16 s | 3.4× |
| 10,000 files | **34 ms** | 660 ms | 19× |
| 50,000 files | **42 ms** | 6.10 s | 145× |
| 100,000 files | **55 ms** | 22.0 s | 399× |

<!-- /results -->

<picture><source media="(prefers-color-scheme: dark)" srcset="images/speed-files-dark.svg"><img src="images/speed-files-light.svg" alt="Bar chart of the time to open files of different sizes"></picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="images/speed-folders-dark.svg"><img src="images/speed-folders-light.svg" alt="Bar chart of the time to open folders of different sizes"></picture>

## Working in large files

The first six jobs use a 64 MiB log with 1.3 million lines. The last one looks for a text that is in one of 10,000 files.

<!-- jobs -->

| Job | SwiftPad | Notepad++ | Speedup |
|---|---:|---:|---:|
| Search the whole log | **11 ms** | 290 ms | 26× |
| Count 1.3 million matches | **17 ms** | 402 ms | 23× |
| Replace 1.3 million matches | **200 ms** | 2.69 s | 13× |
| Undo the replacement | **106 ms** | 56.5 s | 531× |
| Change all line endings | **185 ms** | 15.8 s | 85× |
| Save the log | **79 ms** | 579 ms | 7.4× |
| Search 10,000 files | **125 ms** | 1.56 s | 13× |

<!-- /jobs -->

## Memory while idle and in use

These are the numbers Task Manager shows for each program, without the Windows files that all programs share.

<!-- memory -->

| In use | SwiftPad | Notepad++ | Notepad++ uses |
|---|---:|---:|---:|
| Empty window | **1.4 MiB** | 30.8 MiB | 22× as much |
| 1 code file | **1.7 MiB** | 31.8 MiB | 19× as much |
| 10 code files | **4.1 MiB** | 33.1 MiB | 8.1× as much |
| 100 code files | **10.5 MiB** | 41.3 MiB | 3.9× as much |
| 10,000-file folder | **2.8 MiB** | 34.8 MiB | 12× as much |
| 64 MiB log | **72.4 MiB** | 173 MiB | 2.4× as much |
| 120 MiB UTF-16 | **69.7 MiB** | 280 MiB | 4.0× as much |
| 256 MiB file | **268 MiB** | 302 MiB | 1.1× as much |

| Idle, then after closing | SwiftPad idle | closed | Notepad++ idle | closed |
|---|---:|---:|---:|---:|
| Empty window | 0.1 MiB | 1.1 MiB | 30.5 MiB | 30.7 MiB |
| 1 code file | 0.1 MiB | 1.2 MiB | 31.1 MiB | 31.8 MiB |
| 10 code files | 0.1 MiB | 1.4 MiB | 31.8 MiB | 30.6 MiB |
| 100 code files | 0.1 MiB | 2.4 MiB | 39.7 MiB | 33.3 MiB |
| 10,000-file folder | 0.1 MiB | 1.2 MiB | 34.7 MiB | 34.8 MiB |
| 64 MiB log | 71.4 MiB | 1.4 MiB | 172 MiB | 31.3 MiB |
| 120 MiB UTF-16 | 66.6 MiB | 1.5 MiB | 280 MiB | 31.5 MiB |
| 256 MiB file | 266 MiB | 1.4 MiB | 302 MiB | 29.2 MiB |

<!-- /memory -->

<picture><source media="(prefers-color-scheme: dark)" srcset="images/memory-use-dark.svg"><img src="images/memory-use-light.svg" alt="Bar chart of the most memory used during everyday tasks"></picture>

- **Everyday files:** SwiftPad used 1 to 11 MiB and Notepad++ used 31 to 41 MiB.
- **Idle:** about 10 seconds after you stop, SwiftPad gives its memory back to Windows, so other programs can use it. Task Manager then shows about 0.1 MiB. Your text isn't lost, and the next key press brings back what it needs in about 7 ms. The memory Windows sets aside for it (the commit size) stays the same: 2 MiB for an empty window and 11 MiB for 100 code files.
- **Idle with a very large file:** SwiftPad keeps the memory while its window is in front. After a minute in another window it gives that back too.
- **Very large files:** both programs keep the whole text in memory while you edit it, so the results are closer. A 256 MiB file took 268 MiB in SwiftPad and 302 MiB in Notepad++. SwiftPad 0.6.0 needed 508 MiB.
- **Highlighting:** Notepad++ keeps style information for the log and the UTF-16 file, which takes as much memory as the text. SwiftPad doesn't highlight files over 8 MiB, which is a large part of the difference there.
- **A huge edit:** doubling the text of the 64 MiB log peaked at 262 MiB in SwiftPad and 475 MiB in Notepad++. Both keep the extra text for undo until the file is closed.
- **One page at a time:** SwiftPad opens files over 128 MiB as pages unless you ask for the whole file. A 1 GiB file opened in under 40 ms and used 3.5 MiB.
- **After closing files:** both programs gave the memory for large files back to Windows.
- **Idle processor use:** none that could be measured in SwiftPad. Notepad++ used about 0.8 ms per second, which is under 0.1% of one processor core.

### How memory was measured

- **Steps:** open the files, wait until the program settles, wait 7 more seconds, leave it idle for 10 seconds, show every tab, type 40 lines, scroll to the end, search the whole file, wait 5 seconds, then close everything. The script checks that each step worked. An empty window and the folder only had the typing step. The log was also saved. In the log and the UTF-16 file only two lines were typed, because Notepad++ took over a minute to handle more.
- **In use:** the highest reading during those steps, including opening the files, checked about every 15 ms. Doubling the text isn't included.
- **Runs:** one warm-up, then five measured runs of each program, alternating which went first. The tables show medians. All programs were measured in one session. The cases ran side by side on a hidden desktop.
- **A fair start:** every program was started with the usual Windows environment variables, as if from File Explorer. SwiftPad used its default settings, with no tabs from an earlier run.
- **Idle:** text boxes in Windows stop blinking the caret after 5 seconds without a key press. The 7-second wait lets that happen first.
- **Files:** the single code file and the 10 code files are about 100 KB of JavaScript each, and the 100 code files about 20 KB each. The log has 1.3 million short lines. SwiftPad loaded the 256 MiB file in full.
- **Notepad++:** the portable version with default settings and its bundled plugins.
- **Windows Notepad:** the raw results also include the classic `notepad.exe`. It isn't in the tables because it has no tabs, folder view or syntax highlighting.

## How speed was measured

- **PC:** AMD Ryzen 5 5600X, 16 GB of memory, NVMe SSD, Windows 11 Pro.
- **Runs:** one warm-up, then five measured launches of each program for each task, alternating which went first. The 1 GiB file had seven and the 100,000-file folder three. The tables show medians.
- **What counts as ready:** the window is visible, the editor holds every byte of the file or the list holds every file name, and the window responds. It isn't the time until the first pixel or the first keystroke. SwiftPad only shows its window once the file is ready. With the 1 GiB file, Notepad++ shows an empty one sooner while it's still loading.
- **Files:** a small JavaScript file of about 70 KB, and generated text in 128-byte lines for the large ones. SwiftPad ran with `--full`, which loads the whole file. The page view of the 1 GiB file was timed separately, seven times.
- **Folders:** one flat folder of small text files. Notepad++ opened it with Folder as Workspace. Only names are listed, and no contents are read.
- **Notepad++:** the portable version with its bundled plugins, started without a session.

The folders are deliberately extreme. With a few hundred files, both programs feel instant. Every file had been read once before, so Windows had it cached. Your results will depend on your disk, antivirus and plugins.

### How the jobs were measured

- **Runs:** one warm-up, then three measured runs of each program for the log and five for the folder, alternating which went first. The table shows medians.
- **Time:** from the command until the program has finished and can take the next one. The script checks each result, such as the length of the text after a replacement. It can't read the count, but the replacement after it finds the same matches.
- **Search the whole log:** Find next with a text that isn't in the file.
- **Replacing:** "request" becomes "call" on every line.
- **Searching the folder:** each program had searched it once before, so Windows had the files cached.

Typing speed wasn't compared.

## Between versions

Each comparison ran two SwiftPad versions side by side in its own session. Compare numbers within a row, not between rows.

| Versions | Empty window | 256 MiB file | 10,000 files |
|---|---:|---:|---:|
| 0.5 → 0.6 | 48.9 → 49.5 ms | 165.7 → 165.4 ms | 59.6 → 57.8 ms |
| 0.6 → 0.6.1 | 50.1 → 38.1 ms | 151.6 → 118.4 ms | 48.9 → 38.1 ms |
| 0.6.1 → 0.6.2 | 25.2 → 25.0 ms | 106.7 → 106.3 ms | 37.4 → 37.1 ms |
| 0.6.2 → 0.7.0 | 24.7 → 24.8 ms | 108.3 → 108.7 ms | 29.1 → 29.1 ms |
| 0.7.0 → 0.8.0 | 26.2 → 26.1 ms | 122.0 → 110.1 ms | 38.7 → 38.4 ms |

## Run them yourself

1. [Build SwiftPad](building.md).
2. Extract [Notepad++ portable 8.9.9.1](https://github.com/notepad-plus-plus/notepad-plus-plus/releases/download/v8.9.9.1/npp.8.9.9.1.portable.x64.zip) to `target/npp`.
3. Run these in PowerShell 7, and avoid using the PC until they finish:

```powershell
.\benchmarks\benchmark.ps1
.\benchmarks\memory.ps1
.\benchmarks\editing.ps1
.\benchmarks\report.ps1
```

They need about 3 GB in your temporary folder and create 160,000 small files there. Every run behind the tables above is in [`benchmarks/results`](../benchmarks/results).

To compare your build with an older version:

```powershell
.\benchmarks\versions.ps1 -Old path\to\SwiftPad.exe
```
