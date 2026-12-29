# Benchmarks

SwiftPad compared with Notepad++ 8.9.9.1 on the same PC.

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

SwiftPad 0.6. These are the numbers Task Manager shows for each program.

<!-- memory -->

| Open | SwiftPad idle | in use | after closing | Notepad++ idle | in use | after closing |
|---|---:|---:|---:|---:|---:|---:|
| Empty window | 4.0 MiB | 4.1 MiB | 4.1 MiB | 28.6 MiB | 28.8 MiB | 28.9 MiB |
| 10 code files | 5.2 MiB | 5.7 MiB | 2.5 MiB | 29.7 MiB | 31.0 MiB | 28.1 MiB |
| 100 code files | 17.9 MiB | 18.5 MiB | 3.6 MiB | 35.7 MiB | 37.4 MiB | 29.3 MiB |
| 10,000-file folder | 3.4 MiB | 3.5 MiB | 3.5 MiB | 30.8 MiB | 30.9 MiB | 30.9 MiB |
| 256 MiB file | 267 MiB | 508 MiB | 2.1 MiB | 298 MiB | 298 MiB | 25.1 MiB |

<!-- /memory -->

<picture><source media="(prefers-color-scheme: dark)" srcset="images/memory-use-dark.svg"><img src="images/memory-use-light.svg" alt="Bar chart of the most memory used during everyday tasks"></picture>

- **Everyday files:** SwiftPad used 3 to 19 MiB and Notepad++ used 29 to 37 MiB. Typing, scrolling, searching and changing tabs added less than 2 MiB.
- **Very large files:** loading 256 MiB took less memory in SwiftPad, but editing took more. SwiftPad peaked at 508 MiB when typing started, then settled at 330 MiB. Notepad++ stayed at 298 MiB.
- **One page at a time:** a 1 GiB file used 6.1 MiB in SwiftPad's default view, which loads only the current page.
- **After closing files:** both programs gave most of the memory for large files back to Windows.
- **Idle processor use:** both averaged less than 1% of one processor core.

### How memory was measured

- **Steps:** open the files, wait until the program settles, leave it idle for 10 seconds, show every tab, type 40 lines, scroll to the end, search the whole file, wait 5 seconds, then close everything. The script checks that each step worked. An empty window and the folder only had the typing step.
- **In use:** the highest reading during those steps, checked about every 15 ms.
- **Runs:** one warm-up, then five measured runs of each program, alternating which went first. The table shows medians. The cases ran side by side on a hidden desktop.
- **Files:** the 10 code files are about 100 KB of JavaScript each, and the 100 code files about 20 KB each. SwiftPad loaded the 256 MiB file in full.
- **Notepad++:** the portable version with default settings and its bundled plugins.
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
