# Tabs and unsaved text have to survive closing, crashes and Windows restarts.
. "$PSScriptRoot\probe.ps1"
Add-Type 'using System;using System.Collections.Generic;using System.Runtime.InteropServices;public class Win{[DllImport("user32.dll")]public static extern bool MoveWindow(IntPtr h,int x,int y,int w,int t,bool p);[DllImport("user32.dll")]public static extern bool IsZoomed(IntPtr h);[DllImport("user32.dll")]public static extern bool ShowWindow(IntPtr h,int n);delegate bool CB(IntPtr h,IntPtr p);[DllImport("user32.dll")]static extern bool EnumChildWindows(IntPtr h,CB f,IntPtr p);[DllImport("user32.dll")]static extern int GetDlgCtrlID(IntPtr h);public static IntPtr[] Tabs(IntPtr h){var l=new List<IntPtr>();EnumChildWindows(h,(c,p)=>{if(GetDlgCtrlID(c)==99)l.Add(c);return true;},IntPtr.Zero);return l.ToArray();}}'
$home1=Join-Path $env:LOCALAPPDATA ([guid]::NewGuid().ToString('N'));$state="$home1\SwiftPad\tabs"
[void][IO.Directory]::CreateDirectory("$home1\files")
function Open-Editor([string[]]$a,[switch]$Quick){
 $i=[Diagnostics.ProcessStartInfo]::new($swift);$i.UseShellExecute=$false;$i.Environment['LOCALAPPDATA']=$home1
 foreach($x in $a){$i.ArgumentList.Add($x)}
 $script:p=[Diagnostics.Process]::Start($i);if($Quick){return}
 $script:h=[Probe]::Opened($p.Id);Wait-App 400
}
function Get-Shown {[Probe]::Children($h,'Scintilla')[0]}
function Get-Text($e){$n=[Probe]::S($e,2006);$b=[byte[]]@(for($i=0;$i -lt $n;$i++){[Probe]::S($e,2007,$i) -band 255});[Text.Encoding]::UTF8.GetString($b)}
function Send-Keys($s){$e=Get-Shown;foreach($c in $s.ToCharArray()){[void][Probe]::PostMessage($e,258,[int]$c,1)};Wait-App 250}
function Close-Editor {[void][Probe]::PostMessage($h,16,0,0);if(!$p.WaitForExit(8000)){throw 'The window did not close by itself'}}
function Get-All {@([Win]::Tabs($h)|ForEach-Object{Get-Text $_})}
$a="$home1\files\a.txt";$b="$home1\files\b.txt";$c="$home1\files\c.txt"
[IO.File]::WriteAllText($a,"one`r`ntwo`r`nthree");[IO.File]::WriteAllText($b,'second');[IO.File]::WriteAllText($c,'third')
try{
 # Closing: a clean file, an edited file and a tab that was never saved.
 Open-Editor $a,$b
 Send-Keys 'X';Send-Command 1;Send-Keys 'never saved';Send-Command 100 250 1
 [void][Probe]::S((Get-Shown),2160,2,7);[void][Win]::MoveWindow($h,140,120,900,640,$true);Wait-App 200
 $spot="$([Probe]::Box($h))";Close-Editor
 Assert-Editor ([IO.File]::ReadAllText($b) -eq 'second') 'closing leaves the files alone and asks nothing'
 Open-Editor
 $all=Get-All
 Assert-Editor ($all.Count -eq 3 -and $all -contains "one`r`ntwo`r`nthree" -and $all -contains 'Xsecond' -and $all -contains 'never saved') 'every tab and unsaved text comes back'
 $e=Get-Shown;Assert-Editor ((Get-Text $e) -like 'one*' -and [Probe]::S($e,2009) -eq 2 -and [Probe]::S($e,2008) -eq 7) 'the same tab and selection come back'
 Assert-Editor ("$([Probe]::Box($h))" -eq $spot) 'the window comes back in the same place'
 # A crash, a few seconds after typing.
 Send-Command 100 250 2;Send-Keys 'Y';Wait-App 3200;Stop-Editor
 Open-Editor
 Assert-Editor ((Get-All) -contains 'XYsecond' -and (Get-All).Count -eq 3) 'unsaved text survives a crash'
 # Windows restarts: the program is asked, told, and then ended.
 Send-Command 100 250 3;Send-Keys 'Z'
 Assert-Editor ([Probe]::S($h,0x11) -eq 1) 'a Windows restart is not held up'
 [void][Probe]::S($h,0x16,1);Stop-Editor
 Open-Editor
 Assert-Editor ((Get-All) -contains 'never savedZ') 'text typed just before a restart survives'
 # Saving and closing a tab clean up after themselves.
 Send-Command 100 250 2;Send-Command 4;Wait-App 300
 Assert-Editor ([IO.File]::ReadAllText($b) -eq 'XYsecond') 'restored text saves to its own file'
 Close-Editor
 Assert-Editor (@(Get-ChildItem $state -Filter '*.txt'|Where-Object Name -match '^\d').Count -eq 1) 'copies of saved text are removed'
 # Opening files while SwiftPad runs adds tabs to the same window.
 Open-Editor;$first=$p;$window=$h
 Open-Editor $c -Quick;Assert-Editor ($p.WaitForExit(6000)) 'a second start hands its file over'
 $p=$first;$h=$window;Wait-App 500
 Assert-Editor ((Get-Text (Get-Shown)) -eq 'third' -and (Get-All).Count -eq 4) 'the file opens in the window that was there'
 Close-Editor
 # Several files opened at once in File Explorer start several copies.
 1..6|ForEach-Object{[IO.File]::WriteAllText("$home1\files\m$_.txt","many $_")}
 $many=1..6|ForEach-Object{Open-Editor "$home1\files\m$_.txt" -Quick;$p}
 Start-Sleep 3;$alive=@($many|Where-Object{!$_.HasExited})
 Assert-Editor ($alive.Count -eq 1) 'files opened together share one window'
 $p=$alive[0];$h=[Probe]::Opened($p.Id);Assert-Editor ((Get-All).Count -eq 10) 'none of them is lost'
 Close-Editor
 # Files that are gone, and a list damaged by a power cut.
 Remove-Item "$home1\files\m1.txt"
 Open-Editor;Assert-Editor ((Get-All).Count -eq 9) 'a deleted file is skipped';Close-Editor
 [IO.File]::WriteAllBytes("$state\tabs.txt",[byte[]]::new(300))
 Open-Editor;Assert-Editor ((Get-All) -contains 'never savedZ') 'unsaved text survives a damaged list'
 # Another program changed a file that has unsaved edits here.
 Send-Command 1;Close-Editor
 Open-Editor $c;Send-Keys 'mine ';Close-Editor;[IO.File]::WriteAllText($c,'theirs');Open-Editor
 Assert-Editor ((Get-Text (Get-Shown)) -eq 'mine third' -and [IO.File]::ReadAllText($c) -eq 'theirs') 'both versions are kept when a file changed meanwhile'
 Stop-Editor
 # An extra window that crashed is picked up by the main one.
 Open-Editor '--new';Send-Keys 'extra window';Wait-App 3200;Stop-Editor
 Open-Editor;Assert-Editor ((Get-All) -contains 'extra window') 'text from a crashed extra window is rescued'
 Wait-App 3000;Assert-Editor (!(Test-Path "$home1\SwiftPad\tabs-2")) 'its folder is cleaned up, even with a question open'
 # Answer the question about the file that another program changed.
 $box=[Probe]::Popup($p.Id,'SwiftPadPopup');Assert-Editor ($box -ne 0) 'a file that changed meanwhile is pointed out'
 [void][Probe]::PostMessage($box,256,27,1);Wait-App 400
 # A maximised window, and backups from SwiftPad 0.6.
 [void][Win]::ShowWindow($h,3);Wait-App 300;Close-Editor
 [IO.File]::WriteAllText("$home1\SwiftPad\1-2-3.recovery",'old backup')
 Open-Editor;Assert-Editor ([Win]::IsZoomed($h)) 'a maximised window comes back maximised'
 Assert-Editor ((Get-All) -contains 'old backup') 'backups from version 0.6 are opened'
 # The folder panel comes back unless it was closed.
 Close-Editor;Open-Editor "$home1\files";Close-Editor;Open-Editor;Assert-Editor (@([Probe]::Children($h,'ListBox')).Count -eq 1) 'the folder comes back'
 Send-Command 14;Close-Editor;Open-Editor;Assert-Editor (@([Probe]::Children($h,'ListBox')).Count -eq 0) 'a closed folder panel stays closed'
 # Off means nothing is kept.
 [IO.File]::WriteAllText("$home1\SwiftPad\searches.txt","find`tone`n")
 Send-Command 388;Assert-Editor (!(Test-Path $state)) 'switching it off deletes the copies'
 Assert-Editor (!(Test-Path "$home1\SwiftPad\searches.txt")) 'and earlier searches'
 Assert-Editor ([Probe]::S($h,0x11) -eq 0) 'a restart waits when unsaved text would be lost'
 # An extra window crashed. Another one must not write over its text.
 Stop-Editor;$home1+='-crash';[void][IO.Directory]::CreateDirectory($home1)
 Open-Editor;$main=$p;Open-Editor '--new';Send-Keys 'rescued';Wait-App 3200;Stop-Editor
 Open-Editor '--new';Send-Keys 'other';Wait-App 3200
 $kept=@(Get-ChildItem "$home1\SwiftPad\tabs-*" -Recurse -Filter '*.txt'|ForEach-Object{[IO.File]::ReadAllText($_)})
 Stop-Editor;$p=$main
 Assert-Editor ($kept -ccontains 'rescued' -and $kept -ccontains 'other') 'a new extra window leaves the text of a crashed one alone'
}finally{Stop-Editor}
# Tabs without a file are numbered, and keep their names.
$home1=Join-Path $env:LOCALAPPDATA ([guid]::NewGuid().ToString('N'));[void][IO.Directory]::CreateDirectory($home1)
function Get-Title {[Probe]::Text($h).TrimStart('*') -replace ' \W SwiftPad$'}
try{
 Open-Editor;Assert-Editor ((Get-Title) -eq 'new 1') 'the first tab is new 1'
 Send-Keys 'one';Send-Command 1;Send-Keys 'two';$second=Get-Title;Send-Command 1;Send-Keys 'three'
 Assert-Editor ($second -eq 'new 2' -and (Get-Title) -eq 'new 3') 'new tabs count up'
 Send-Command 100 250 2;Send-Command 2176;Send-Command 7;Close-Editor;Open-Editor;Send-Command 100 250 2
 Assert-Editor ((Get-Title) -eq 'new 3' -and (Get-Text (Get-Shown)) -eq 'three') 'their names come back after a restart'
 Send-Command 1;Assert-Editor ((Get-Title) -eq 'new 2') 'a free number is used again'
 # Another name, without saving.
 function Rename-Tab($name){Send-Command 98;$f=@([Probe]::Children([Probe]::Popup($p.Id,'SwiftPadPrompt'),'Edit'))[0];$script:was=[Probe]::Text($f);[void][Probe]::SetWindowText($f,$name);Send-Command 61}
 Send-Keys 'list';Rename-Tab '  shopping: list ';Assert-Editor ($was -eq 'new 2' -and (Get-Title) -eq 'shopping: list') 'a tab gets another name without saving'
 Send-Command 1;Rename-Tab 'shopping: list';Assert-Editor ((Get-Title) -eq 'new 2' -and [Probe]::Popup($p.Id,'SwiftPadPrompt') -ne 0) 'two tabs never have the same name'
 Send-Command 67;Send-Command 7;Close-Editor;Open-Editor;Send-Command 100 250 3
 Assert-Editor ((Get-Title) -eq 'shopping: list' -and (Get-Text (Get-Shown)) -eq 'list') 'the new name comes back after a restart'
 [void][Probe]::PostMessage($h,0x8001,5,0);foreach($i in 1..100){$d=[Probe]::Popup($p.Id,'#32770');if($d -ne 0 -and @([Probe]::Children($d,'Edit')).Count){break};Start-Sleep -Milliseconds 50};Start-Sleep -Milliseconds 500
 $name=[Probe]::Text(@([Probe]::Children($d,'Edit'))[0]);[void][Probe]::PostMessage($d,273,2,0);Wait-App 300
 Assert-Editor ($name -like 'shopping- list*') "saving suggests the name ($name)"
}finally{Stop-Editor}
