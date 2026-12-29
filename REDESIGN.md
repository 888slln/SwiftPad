# SwiftPad 0.5 function list, column editor and replace in files

| Workload | SwiftPad 0.4 | SwiftPad 0.5 | 0.5 working set |
|---|---:|---:|---:|
| Empty document | 48.7 ms | 49.9 ms | 27.9 MiB |
| 256 MiB fully editable | 149.3 ms | 148.7 ms | 293.5 MiB |
| Folder with 10,000 text files | 54.1 ms | 56.2 ms | 29.5 MiB |

Median launch-to-ready times from seven rounds per build, with the function list closed. The differences are within the spread between runs. Both builds ran on a hidden desktop, so compare within this table only.

# SwiftPad 0.4 compact interface

The interface text went from 14 to 12 px and the editor from 11 to 10 pt. The menu bar, toolbar and tabs take 89 px instead of 108, list rows 22 instead of 32, and panels meet at single lines instead of floating as rounded cards. The menu bar is always visible, and the toolbar follows Notepad++.

| Workload | SwiftPad 0.3 | SwiftPad 0.4 | 0.4 working set |
|---|---:|---:|---:|
| Empty document | 56.8 ms | 58.8 ms | 18.8 MiB |
| 256 MiB fully editable | 156.0 ms | 158.9 ms | 283.1 MiB |
| Folder with 10,000 text files | 59.2 ms | 65.8 ms | 20.3 MiB |

Median launch-to-ready times from seven rounds per build after warm-up, alternating the order. Opening a very large folder is about 7 ms slower. The other differences are within the spread between runs. These were measured in a later session than the 0.3 table below, so compare within a table only.

# SwiftPad 0.3 interface and performance check

This release moves tabs into the title bar. A central path control separates file actions from editing tools. The main menu lives behind the SwiftPad name and F10. The sidebar can be resized, both themes are persistent, and Find and Replace adapt to available width.

The design draws on the grouped controls in [Smooth](https://github.com/fursonek/smooth) and file navigation in [RustyFiles](https://www.rustyfiles.com/). SwiftPad uses its own icon and native drawing, with a tinted gradient for depth and an opaque editor. System dialogs and popup menus follow Windows styling.

## Direct comparison on this PC

| Workload | SwiftPad 0.2 | SwiftPad 0.3 | 0.3 working set |
|---|---:|---:|---:|
| Empty document | 49.0 ms | 47.4 ms | 16.5 MiB |
| 256 MiB fully editable | 146.4 ms | 136.3 ms | 281.9 MiB |
| Folder with 10,000 text files | 49.4 ms | 49.6 ms | 17.9 MiB |

These are median launch-to-ready times from five measured rounds per build after warm-up, alternating the launch order. The small differences may reflect ordinary run-to-run variation. No substantial slowdown appeared in these tests.

The probe waits for a visible editor with the expected editable byte count, a complete folder list where applicable, and a response from the main window. Memory is the working set after another 120 ms. The folder trial enumerates names. The 256 MiB trial uses --full on generated CRLF text. See redesign.csv for the raw measurements. Historical timings against Notepad++ in BENCHMARK.md are for SwiftPad 0.2.

To reproduce, extract the previous release into target/v02 and run redesign-benchmark.ps1 from the source root. For the UI checks use design-test.ps1 on the Windows desktop. It exercises the tab strip, divider, theme switch, split view, search, window controls and the welcome screen.
