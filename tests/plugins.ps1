# Load a plugin and check what it can see and do. The plugin is tests/plugin/probe.rs.
. "$PSScriptRoot\probe.ps1"
$folder="$env:LOCALAPPDATA\SwiftPad\plugins"
$dll="$root\target\probe-plugin\Probe.dll"
function Build-Probe{
 [void][IO.Directory]::CreateDirectory((Split-Path $dll))
 $source="$PSScriptRoot\plugin\probe.rs"
 if((Test-Path $dll) -and (Get-Item $dll).LastWriteTime -gt (Get-Item $source).LastWriteTime){return}
 # The same tools as in build.ps1.
 $with=@()
 if(Test-Path target/w64devkit/bin/gcc.exe){
  $env:PATH="$root\target\w64devkit\bin;$env:PATH";$with=@('+1.98.1-x86_64-pc-windows-gnu')
 }
 rustc @with --edition 2021 -O -C panic=abort -o $dll $source
 if($LASTEXITCODE){throw 'The test plugin was not built'}
}
function Start-Editor($files){
 $list=($files|ForEach-Object{"`"$_`""}) -join ' '
 $script:p=if($list){Start-Process $swift -ArgumentList $list -PassThru}else{Start-Process $swift -PassThru}
 $script:h=[Probe]::Opened($p.Id);Wait-App 700
}
# Let the plugin send these messages. Returns the answers.
function Ask([string[]]$requests,[scriptblock]$meanwhile={}){
 $to="$folder\Config\answer.txt";Remove-Item $to -ErrorAction Ignore
 [void][IO.Directory]::CreateDirectory("$folder\Config")
 [IO.File]::WriteAllLines("$folder\Config\ask.txt",$requests)
 Send-Command 22000 50;. $meanwhile
 $w=[Diagnostics.Stopwatch]::StartNew()
 while(!(Test-Path $to)){if($w.ElapsedMilliseconds -gt 8000){throw "no answer to: $requests"};Start-Sleep -Milliseconds 20}
 [IO.File]::ReadAllLines($to)
}
function Close-Editor{[void][Probe]::PostMessage($h,16,0,0);Assert-Editor ($p.WaitForExit(10000)) 'clean exit'}
function Wait-For($what,[scriptblock]$test){foreach($i in 1..120){$r=& $test;if($r){return $r};Start-Sleep -Milliseconds 50};throw "FAILED $what"}
function Get-Popup($title){Wait-For "$title did not open" {$w=[Probe]::Popup($p.Id,'SwiftPadPopup');if($w -ne 0 -and [Probe]::Text($w) -eq $title){$w}}}
function Wait-Closed {[void](Wait-For 'a popup stayed open' {[Probe]::Popup($p.Id,'SwiftPadPopup') -eq 0});Wait-App 200}
# Click right of the last own button, which is where those of plugins start.
Add-Type 'using System;using System.Runtime.InteropServices;public class Pick{[DllImport("user32.dll")]public static extern int GetDpiForWindow(IntPtr h);[DllImport("user32.dll")]public static extern IntPtr GetDlgItem(IntPtr h,int id);}'
function Get-Tool{$u=[Pick]::GetDpiForWindow($h)/96;$at=[int](664*$u)+65536*[int](45*$u);[void][Probe]::PostMessage($h,513,1,$at);[void][Probe]::PostMessage($h,514,0,$at);Wait-App 200}
# Pick a file in the window of "Add plugin…".
function Add-Plugin($file){
 Send-Command 64 100;$w=Wait-For 'no window to pick a file' {$w=[Probe]::Popup($p.Id,'#32770');if($w -ne 0 -and [Pick]::GetDlgItem($w,1148) -ne 0){$w}}
 Start-Sleep -Milliseconds 300;[void][Probe]::SendMessage([Pick]::GetDlgItem($w,1148),12,0,$file);[void][Probe]::PostMessage($w,273,1,0)
}
function Get-Panels{@([Probe]::Children($h,'SwiftPadPanel'))}
function Get-Width($w){$b=[Probe]::Box($w);$b[2]-$b[0]}
$pack="$work\pack $PID";$one="$work\one $PID.cs";$two="$work\two $PID.txt";$three="$work\three $PID.txt";$four="$work\four $PID.txt";$five="$work\five $PID.words"
[IO.File]::WriteAllText($one,"int first;`r`nint second;`r`n");[IO.File]::WriteAllText($two,"plain`n")
[IO.File]::WriteAllText($five,"; note`nname=value`n");Remove-Item $three,$four -ErrorAction Ignore
try{
 Build-Probe
 [void][IO.Directory]::CreateDirectory("$folder\Probe");Copy-Item $dll "$folder\Probe\Probe.dll"
 [void][IO.Directory]::CreateDirectory("$folder\Config")
 [IO.File]::WriteAllText("$folder\Config\Probe.xml",'<NotepadPlus><Languages><Language name="Probe words" ext="words" commentLine=";"/></Languages><LexerStyles><LexerType name="Probe words"><!-- <WordsStyle styleID="1" fgColor="111111"/> --><WordsStyle styleID="0" fgColor="000000" bgColor="FFFFFF"/><WordsStyle styleID="1" fgColor="102030" bgColor="FFFFFF" fontStyle="1"/></LexerType></LexerStyles></NotepadPlus>')
 Start-Editor $one,$two
 $a=Ask 'setups','events','main 60 0 0','main 59 0 0'
 $ids=$a[2],$a[3]
 Assert-Editor ($a[0] -eq 1 -and $a[1] -match "^1002:main:0:0 .*1004:main:$($ids[1]):0 .*1004:main:$($ids[0]):0 1010:main:$($ids[0]):0 1001:main:0:0") 'a plugin loads and hears about the open files'
 $a=Ask 'main 7 0 0','main 5 0 *','file 1 0 *','file 2 0 *','file 3 0 *','file 4 0 *','file 5 0 *','main 23 0 0','main 23 0 1','names 8','main 80 0 0','file 7 0 *'
 $name=Split-Path $two -Leaf
 Assert-Editor ($a[0] -eq 2 -and $a[7] -eq 1 -and $a[8] -eq -1 -and $a[9] -eq "$one|$two" -and $a[10] -eq 1 -and $a[11].EndsWith("|$(Split-Path $folder)")) 'it knows the tabs'
 Assert-Editor ($a[2].EndsWith("|$two") -and $a[3].EndsWith("|$work") -and $a[4].EndsWith("|$name") -and $a[5].EndsWith("|two $PID") -and $a[6].EndsWith('|.txt')) 'and each part of a path'
 $a=Ask 'events',"main 77 0 `"$one`"",'main 5 0 *','left 2006 0 0','direct 2006 0 0','file 12 0 *','left 2024 1 0','file 8 0 0','file 12 0 *',"main 58 $($ids[0]) *",'events'
 Assert-Editor ($a[1] -eq 1 -and $a[2] -match '^1\|4' -and $a[3] -eq 25 -and $a[4] -eq 25) 'it can switch tabs, and its editor follows'
 Assert-Editor ($a[5].EndsWith('|int first;') -and $a[7] -eq 1 -and $a[8].EndsWith('|int second;') -and $a[9].EndsWith("|$two")) 'it can read lines and other tabs'
 Assert-Editor ($a[10] -match "1010:main:$($ids[1]):0") 'it hears about the switch'
 $a=Ask 'ranges left','ranges own'
 Assert-Editor ($a[0] -eq 'nt f,int,2,2,3|nt f,int,2,2,3' -and $a[1] -eq 'ne t,one,4,4,5|ne t,one,4,4,5') 'text ranges have 64-bit positions, as in Notepad++'
 $b=Ask "left 2003 0 '// new '",'direct 2003 0 "x"','events'
 $a=Ask 'main 48 0 42028','events','main 48 0 42028','main 38 0 0','events'
 Assert-Editor ($b[2] -match '2008:left:99:1' -and $a[1] -match "1016:$($ids[1]):3:0" -and $a[4] -match "1007:main:$($ids[1]):0.*1008:main:$($ids[1]):0" -and [IO.File]::ReadAllText($one).EndsWith("// new int first;`r`nint second;`r`n")) 'it can change and save text, and hears about both'
 $a=Ask "main 78 1 `"$three`"",'names 8',"main 78 0 `"$four`"",'names 8','main 5 0 *'
 Assert-Editor ($a[1] -eq "$one|$two" -and [IO.File]::Exists($three) -and $a[3] -eq "$four|$two" -and $a[4] -match '^1\|0' -and [IO.File]::Exists($four)) 'it can save a copy, or under another name'
 $a=Ask "main 77 0 `"$one`"","main 65 $($ids[1]) 57","main 64 $($ids[1]) 0",'main 6 0 9','main 5 0 *',"main 69 $($ids[0]) 0","main 68 $($ids[0]) 0","main 67 $($ids[0]) 3","main 66 $($ids[0]) 0"
 Assert-Editor ($a[1] -eq 1 -and $a[2] -eq 57 -and $a[4] -match '^1\|9' -and $a[6] -eq 0 -and $a[8] -eq 3) 'it can change the language, line endings and encoding'
 # Settings that count for every tab in Notepad++.
 $a=Ask 'left 2040 5 2','left 2529 5 0','main 28 0 0','left 2529 5 0','main 28 0 2','left 2529 5 0','left 2529 20 0'
 Assert-Editor ($a[1] -eq 2 -and $a[3] -eq 2 -and $a[5] -eq 2 -and $a[6] -eq 31) 'a marker that it sets up is there in every tab'
 $a=Ask 'main 111 0 0','main 82 3 *','main 82 3 *','main 82 9 *','main 113 2 *','main 81 10 *','main 107 0 0','main 105 0 0'
 Assert-Editor ($a[0] -eq 20 -and $a[1] -eq '1|1|' -and $a[2] -match '^1\|4' -and $a[3] -eq '0|0|' -and $a[4] -eq '1|13|' -and $a[5] -match '^1\|25000' -and $a[6] -eq 1) 'markers, indicators and commands are handed out'
 [void](Ask 'watch','events');$e=Get-Editor;$n=[Probe]::S($e,2006)
 [void][Probe]::PostMessage($e,258,65,1);Wait-App 200
 $a=Ask 'keys','events'
 Assert-Editor ($a[0] -eq 1 -and [Probe]::S($e,2006) -eq $n+1 -and $a[1] -match '2001:left:99') 'it can watch keys on their way to the editor'
 [void](Ask 'main 48 0 41003' {$w=Get-Popup "Save changes to $(Split-Path $one -Leaf)?";Send-Key $w 68;Wait-Closed})
 $a=Ask 'events','names 8'
 Assert-Editor ($a[0] -match '1003:main:\d+:0 .*1005:main:\d+:0 .*1010:main' -and $a[1] -eq "$four|$two") "a command of Notepad++'s own menu works"
 $a=Ask 'command 0 10001 0','main 23 0 1','main 7 0 2','main 88 0 0','right 2006 0 0','left 2006 0 0','names 17','names 18','command 0 10001 0','main 23 0 1'
 Assert-Editor ($a[2] -eq 1 -and $a[3] -eq 1 -and $a[4] -ne $a[5] -and $a[6] -and $a[7] -and $a[6] -ne $a[7] -and $a[9] -eq -1) 'both sides of the split view have their own editor'
 Remove-Item "$folder\Config\thread.txt" -ErrorAction Ignore;[void](Ask 'thread 7 0 0')
 $n=Wait-For 'no answer for the thread' {if(Test-Path "$folder\Config\thread.txt"){Get-Content "$folder\Config\thread.txt"}}
 Assert-Editor ($n -eq 2) 'it can ask from another thread'
 $a=Ask "main 16 0 `"$work\session $PID.xml`"","main 13 0 `"$work\session $PID.xml`"","main 13 0 `"$two`""
 Assert-Editor ($a[1] -eq 2 -and $a[2] -eq 0) 'it can save and read sessions'
 # Its own menu.
 Assert-Editor (@(Ask 'menu')[0] -match '^Probe\|\|Add plugin') 'the plugin is in the menu'
 $a=Ask 'bar','menu'
 Assert-Editor ($a[0] -match '^File\|.*\|Macro\|&Extra\|Plugins\|Themes\|Help$' -and $a[1] -match '^Probe\|') 'it can add a menu of its own to the bar'
 # A language.
 $a=Ask "main 77 0 `"$five`"",'main 5 0 *','main 83 95 *','left 4003 0 -1','left 2010 2 0','left 2481 1 0','left 2483 1 0','main 84 95 *'
 Assert-Editor ($a[1] -match '^1\|95\|' -and $a[2].EndsWith('|Probe words') -and $a[4] -eq 1 -and $a[5] -eq 0x302010 -and $a[6] -eq 1) 'its language colours the files it is for'
 [void](Ask 'main 48 0 41003')
 Send-Command 22004;$a=@(Ask 'ticked 22004');Send-Command 22004;$a+=Ask 'ticked 22004'
 Assert-Editor ($a[0] -eq 1 -and $a[1] -eq 0) 'its command has a tick while it is on'
 [Probe]::Press((Get-Editor),81,'ca')
 Assert-Editor (@(Ask 'ticked 22004')[0] -eq 1) 'its shortcut works'
 # Its shortcut can be changed like any other.
 [void][Probe]::PostMessage($h,0x8001,379,0);$m=Get-Popup 'Shortcut mapper';[void][Probe]::SetWindowText([Pick]::GetDlgItem($m,112),'probe mark');Start-Sleep -Milliseconds 200
 [void][Probe]::PostMessage($m,0x111,114,0);$w=Wait-For 'the keys window' {$x=[Probe]::Popup($p.Id,'SwiftPadPopup');if($x -ne 0 -and [Probe]::Text($x) -like 'Shortcut for *Mark'){$x}}
 [Probe]::Press([Pick]::GetDlgItem($w,112),74,'ca');[void][Probe]::PostMessage($w,0x111,1,0);$m=Get-Popup 'Shortcut mapper';[void][Probe]::PostMessage($m,0x111,1,0);Wait-Closed
 [Probe]::Press((Get-Editor),81,'ca');$a=@(Ask 'ticked 22004');[Probe]::Press((Get-Editor),74,'ca');$a+=Ask 'ticked 22004';[Probe]::Press((Get-Editor),74,'ca')
 Assert-Editor ($a[0] -eq 1 -and $a[1] -eq 0 -and (Get-Content "$env:LOCALAPPDATA\SwiftPad\shortcuts.txt") -match '^Probe.dll\|Mark=Ctrl\+Alt\+J$') 'and can be changed'
 Get-Tool;Assert-Editor (@(Ask 'ticked 22004')[0] -eq 0) 'and so does its button in the toolbar'
 # A panel.
 $e=Get-Editor;$wide=Get-Width $e
 $w=(Ask 'panel 1')[0];$panels=Get-Panels
 Assert-Editor ($panels.Count -eq 1 -and (Get-Width $e) -lt $wide-200 -and [Probe]::Box($panels[0])[0] -ge [Probe]::Box($e)[2]) 'its panel is to the right of the text'
 $b=[Probe]::Box($panels[0]);$n=$b[2]-$b[0]
 [void][Probe]::PostMessage($panels[0],513,1,65536*200+1);[void][Probe]::PostMessage($panels[0],512,1,65536*200-99 -band 0xffffffffL);[void][Probe]::PostMessage($panels[0],514,0,65536*200+1);Wait-App 300
 Assert-Editor ((Get-Width $panels[0]) -gt $n+80) 'its edge can be dragged'
 [void](Ask 'main 31 0 panel');Assert-Editor (!(Get-Panels) -and (Get-Width $e) -eq $wide) 'the text gets the room back'
 [void](Ask 'main 30 0 panel');$n=Get-Width (Get-Panels)[0]
 [void][Probe]::PostMessage((Get-Panels)[0],515,1,65536*10+40);Wait-App 400
 Assert-Editor ((Get-Width $e) -eq $wide -and [Probe]::Popup($p.Id,'SwiftPadPanel') -ne 0) 'a double-click gives it a window of its own'
 [void][Probe]::PostMessage([Probe]::Popup($p.Id,'SwiftPadPanel'),163,2,0);Wait-App 400
 Assert-Editor ((Get-Panels).Count -eq 1) 'and another one puts it back'
 [void](Ask 'events');Send-Command 15;$a=Ask 'events','main 107 0 0';Send-Command 15
 Assert-Editor ($a[0] -match '1027:main' -and $a[1] -eq 0) 'it hears about the light theme'
 [void](Ask 'main 39 0 0');Close-Editor
 Assert-Editor ([IO.File]::ReadAllText("$folder\Config\last.txt") -match '1019:main.*1009:main' -and (Test-Path "$folder\Config\unloaded.txt")) 'it hears that SwiftPad closes, and is unloaded'
 Start-Editor $two
 Assert-Editor ((Get-Panels).Count -eq 1 -and (Get-Width (Get-Panels)[0]) -eq $n) 'an open panel comes back with its size'
 Send-Command 22003 100;$w=Get-Popup 'Probe had a problem';Send-Key $w 13;Wait-Closed
 Assert-Editor (@(Ask 'setups')[0] -eq 1) 'a plugin stays on when one of its commands crashed'
 [void](Ask 'fall');Send-Command 1 100;$w=Get-Popup 'Probe stopped working';Send-Key $w 13;Wait-Closed
 Send-Command 22000;Send-Command 1;[void][Probe]::PostMessage((Get-Editor),258,65,1);Wait-App 200
 Assert-Editor (!$p.HasExited -and [Probe]::S((Get-Editor),2006) -eq 1) 'SwiftPad goes on after a plugin crashed'
 Stop-Editor
 # Stopped while it was loading this plugin.
 [IO.File]::WriteAllText("$env:LOCALAPPDATA\SwiftPad\plugins.loading","$($p.Id)`tProbe")
 Start-Editor $two;$w=Get-Popup 'Probe is turned off';Send-Key $w 13;Wait-Closed
 Assert-Editor (!(Get-Panels)) 'a plugin that ended SwiftPad stays off'
 Send-Command 21000 100;$w=Get-Popup 'Probe';Send-Key $w 13;Wait-Closed
 $a=Ask 'setups','names 8'
 Assert-Editor ($a[0] -eq 1 -and $a[1] -eq $two) 'until you turn it on again'
 Send-Command 21000 100;$w=Get-Popup 'Probe';Send-Key $w 82;Wait-App 200;$w=Get-Popup 'Remove Probe?';Send-Key $w 82;Wait-Closed
 Close-Editor;Start-Editor $two;Wait-App 200
 Assert-Editor (!(Test-Path "$folder\Probe") -and !$p.HasExited) 'a removed plugin is gone after the next start'
 [void][IO.Directory]::CreateDirectory("$pack\Probe-1.0\doc");Copy-Item $dll "$pack\Probe-1.0\Probe.dll";[IO.File]::WriteAllText("$pack\Probe-1.0\doc\read me.txt",'Hello')
 Compress-Archive "$pack\*" "$pack.zip" -Force
 Add-Plugin "$pack.zip";$w=Get-Popup 'Add Probe?';Send-Key $w 27;Wait-Closed
 Assert-Editor (!(Get-ChildItem $folder -Directory -Force|Where-Object Name -ne 'Config')) 'nothing is added when you say no'
 Add-Plugin "$pack.zip";$w=Get-Popup 'Add Probe?';Send-Key $w 65;Wait-Closed
 $a=Ask 'setups','names 8','events'
 Assert-Editor ($a[0] -eq 1 -and $a[1] -eq $two -and $a[2] -match '^1002:main.*1001:main.*1010:main' -and (Test-Path "$folder\Probe\doc\read me.txt")) 'a plugin from a ZIP file works at once'
 Add-Plugin "$pack.zip";$w=Get-Popup 'Add Probe?';Send-Key $w 65;Wait-Closed
 Assert-Editor (Test-Path "$folder\Probe.new") 'an update waits until SwiftPad opens again'
 Copy-Item "$(Split-Path $swift)\Lexilla.dll" "$pack\other.dll"
 Add-Plugin "$pack\other.dll";$w=Get-Popup "Couldn't add the plugin";Send-Key $w 13;Wait-Closed
 Close-Editor;Start-Editor $two
 Assert-Editor (!(Test-Path "$folder\Probe.new") -and @(Ask 'setups')[0] -eq 1) 'and is there after that'
 Close-Editor
}catch{"The latest answers: $($a -join ' ; ')";throw}finally{Stop-Editor;Remove-Item $pack,"$pack.zip" -Recurse -ErrorAction Ignore;Remove-Item $one,$two,$three,$four,$five,"$work\session $PID.xml" -ErrorAction Ignore}
