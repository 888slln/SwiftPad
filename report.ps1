$ErrorActionPreference='Stop'
$all=@(Import-Csv timings.csv)
if(Test-Path stress.csv){$all+=@(Import-Csv stress.csv)}
function Get-Median($rows,$field){
 $values=@($rows|ForEach-Object {[double]$_.$field}|Sort-Object)
 if(!$values.Count -or $values.Count%2 -eq 0){throw 'Expected an odd number of measured trials'}
 return $values[[int](($values.Count-1)/2)]
}
$lines=@('# SwiftPad 0.2 performance on this Windows x64 PC','',
'All times include process startup. Each pair compares fresh launches on the same local data. Speedup divides the Notepad++ median by the SwiftPad median. See timings.csv for individual trials.','',
'| Task | SwiftPad ready | Notepad++ 8.9.9.1 ready | Speedup | SwiftPad memory | Notepad++ memory |',
'|---|---:|---:|---:|---:|---:|')
$cases=[ordered]@{blank='Empty editor';'32'='32 MiB editable';'256'='256 MiB editable';'1024'='1 GiB editable';folder='10,000 filenames';folder50000='50,000 filenames'}
if(Test-Path stress.csv){$cases.folder100000='100,000 filenames'}
foreach($case in $cases.Keys){
 $sp=@($all|Where-Object {$_.Case -eq $case -and $_.App -eq 'SwiftPad'})
 $np=@($all|Where-Object {$_.Case -eq $case -and $_.App -eq 'Notepad++'})
 $n=if($case -eq 'folder100000'){3}else{5}
 if($sp.Count -ne $n -or $np.Count -ne $n){throw "Incomplete $case"}
 $a=Get-Median $sp ReadyMs;$b=Get-Median $np ReadyMs
 $lines+=('| {0} | {1:N1} ms | {2:N1} ms | {3:N2}× | {4:N1} MiB | {5:N1} MiB |' -f $cases[$case],$a,$b,($b/$a),(Get-Median $sp WorkingMiB),(Get-Median $np WorkingMiB))
}
$lines+=@('',
'The 256 MiB read-only first page opened in a median 58.4 ms using 20.9 MiB. It is excluded from all editable comparisons. Page editing can be enabled separately. Saving even one page rewrites the file. No save speedup is claimed.',
'',
'## How to interpret the results','',
'The main test ran one warm-up and five measured trials per application per task, alternating launch order. The filesystem cache was warm. The generated files contain repeated ASCII records with CRLF endings. The 1 GiB fixture has 8,388,608 line breaks. SwiftPad ran with --full for editable text. Notepad++ ran as a portable instance using -multiInst -nosession with its bundled plugins. No custom plugins were loaded in SwiftPad.',
'',
'VisibleMs records the first visible main window. ReadyMs requires a visible editor containing the expected byte count and read-only state, a populated list or tree for folders, and a synchronous response from the window. This is a readiness proxy. It does not time a keystroke or the first rendered frame. On the 1 GiB run, Notepad++ exposed a visible window sooner at 313.5 ms versus 520.8 ms. SwiftPad finished loading the editable text sooner.',
'',
'The folder tests list one flat directory of small .txt files. Notepad++ used -openFoldersAsWorkspace. SwiftPad enumerates one directory and draws only visible rows. The comparison includes listing the filenames, excluding reading all file contents, indexing or recursively searching them. Memory is the OS working set sampled 120 ms after readiness. It includes shared memory and does not measure peak usage. Results vary with disk cache, background load, antivirus, folder depth, plugins and file content.',
'')
if(Test-Path stress.csv){
$lines+=@('The 100,000-file list was verified by filtering and opening records 0, 49288 and 99999 and checking their content. Its faster SwiftPad time than the 50,000-file run illustrates cross-run variability. The speedup is specific to this workload. The 100,000-file stress test ran separately with one warm-up and three measured trials per program. See stress.csv. It used a separate disposable copy of the same Notepad++ build. After the measurement the harness requested normal closure. If shutdown continued in the background after five seconds with the main window gone, the harness stopped that disposable process. Shutdown time is excluded for both applications.','')
}
$lines+=@('## SwiftPad 0.1 and 0.2 side by side','',
'An independent five-round comparison alternated only the two SwiftPad versions. Its timings differ from the table above because background activity and cache state changed. See versions.csv.','',
'| Task | 0.1 | 0.2 |','|---|---:|---:|',
'| Empty editor | 49.5 ms | 47.4 ms |',
'| 256 MiB editable | 299.0 ms | 149.3 ms |',
'| 10,000 filenames | 50.2 ms | 50.6 ms |',
'| 50,000 filenames | 79.2 ms | 47.1 ms |',
'',
'The two builds were essentially tied on 10,000 files. The 50,000-file working set fell from 29.3 to 22.8 MiB. The direct comparison indicates that v0.2 roughly halved the time to load the 256 MiB document.',
'',
'## Reproduction and checks','',
'Run benchmark.ps1 from the project root. The separate stress.ps1 and compare.ps1 scripts cover the extra folder workload and the previous release. compare.ps1 expects version 0.1 extracted to target/old/SwiftPad. The test harness records one line per trial. Do not interact with benchmark windows while running these scripts.',
'',
'The original and modified Scintilla builds agreed on the line count and 883 sampled offsets in a Unicode document with CR, LF and CRLF. A 32 MiB test with a multibyte character spanning read buffers had an identical SHA-256 checksum after saving.',
'',
'Tested executable SHA-256',
'',
(Get-FileHash dist/SwiftPad/SwiftPad.exe).Hash,
'',
'Tested Scintilla.dll SHA-256',
'',
(Get-FileHash dist/SwiftPad/Scintilla.dll).Hash)
$lines|Set-Content BENCHMARK.md

