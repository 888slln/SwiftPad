# Two files side by side.
. "$PSScriptRoot\probe.ps1"
function Assert-Editor($ok,$description){if(!$ok){throw "FAILED $description"};"PASS $description"}
function Send-Command($id){[void][Probe]::PostMessage($h,0x8001,$id,0);Start-Sleep -Milliseconds 200}
function S($e,$m,$a=0,$b=0){[Probe]::S($e,$m,$a,$b)}
function Wait-Until([scriptblock]$ok){$w=[Diagnostics.Stopwatch]::StartNew();while($w.ElapsedMilliseconds -lt 5000){if(& $ok){return $true};Start-Sleep -Milliseconds 50};$false}
function Get-Editors{@([Probe]::Children($h,'Scintilla')|Sort-Object {$r=New-Object int[] 4;[void][Side]::GetWindowRect($_,$r);$r[0]})}
# How far down a line is on the screen.
function Get-Y($e,$line){$r=New-Object int[] 4;[void][Side]::GetWindowRect($e,$r);$r[1]+(S $e 2165 0 (S $e 2167 $line))}
Add-Type 'using System;using System.Runtime.InteropServices;public class Side{[DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,[Out]int[] r);}'
$folder="$work\compare-$PID";[void][IO.Directory]::CreateDirectory($folder)
$body=1..200|ForEach-Object{"line number $_"}
$old=@($body[0..19])+'only in the old file'+@($body[20..99])+'let size = 10;'+@($body[100..199])
$new=@('first','second')+$body[0..59]+@('a','b','c')+$body[60..99]+'let size = 12;'+@($body[100..199])
[IO.File]::WriteAllText("$folder\old.txt",($old -join "`n"));[IO.File]::WriteAllText("$folder\new.txt",($new -join "`n"));[IO.File]::WriteAllText("$folder\other.txt",'other')
[IO.File]::WriteAllText("$folder\spaces 1.txt","a b`nc`n");[IO.File]::WriteAllText("$folder\spaces 2.txt","a  b`r`nc`r`n")
$p=Start-Process $swift -ArgumentList "`"$folder\other.txt`" `"$folder\old.txt`" `"$folder\new.txt`"" -PassThru
try{
 Start-Sleep -Milliseconds 700;$h=[Probe]::Opened($p.Id)
 $wrap=S ([Probe]::Children($h,'Scintilla')[0]) 2269
 # With the second tab. With more than two tabs, F8 asks which one.
 Send-Command 521
 $l,$r=Get-Editors
 Assert-Editor (@(Get-Editors).Count -eq 2 -and (S $l 2154) -eq $old.Count -and (S $r 2154) -eq $new.Count) 'both files are on screen'
 Assert-Editor ((S $l 2046 20) -eq 2048 -and (S $r 2046 0) -eq 4096 -and (S $r 2046 62) -eq 4096 -and (S $l 2046 101) -eq 1024 -and (S $r 2046 105) -eq 1024) 'lines have the colour of their difference'
 Assert-Editor ((S $r 2546 21) -eq 1 -and (S $l 2546 60) -eq 3 -and (S $l 2546 61) -eq 0) 'missing lines leave empty rows'
 $w=S $r 2167 105
 Assert-Editor ((S $r 2507 10 $w) -eq 0 -and (S $r 2507 10 ($w+11)) -eq 1 -and (S $r 2507 10 ($w+13)) -eq 0) 'the word that differs is marked'
 Assert-Editor ((Get-Y $l 0) -eq (Get-Y $r 2) -and (Get-Y $l 10) -eq (Get-Y $r 12)) 'the same lines are next to each other at the top'
 [void](S $l 2613 90);Start-Sleep -Milliseconds 200
 Assert-Editor ((S $r 2152) -eq 92 -and (Get-Y $l 95) -eq (Get-Y $r 99)) 'the right side follows the left'
 [void](S $r 2613 30);Start-Sleep -Milliseconds 200
 Assert-Editor ((S $l 2152) -eq 28 -and (Get-Y $l 40) -eq (Get-Y $r 41)) 'the left side follows the right'
 [void](S $l 2613 0);Start-Sleep -Milliseconds 200
 Assert-Editor ((Get-Y $l 0) -eq (Get-Y $r 2)) 'back at the top'
 [void][Probe]::PostMessage($r,0x20A,-(120*65536),0);Start-Sleep -Milliseconds 200
 Assert-Editor ((S $r 2152) -gt 0 -and (Get-Y $l 5) -eq (Get-Y $r 7)) 'the wheel moves both'
 [void](S $r 2025 0)
 $stops=foreach($i in 1..5){Send-Command 516;S $r 2166 (S $r 2008)}
 Assert-Editor (($stops -join ' ') -eq '22 62 105 0 22') "next difference, and around ($stops)"
 $stops=foreach($i in 1..2){Send-Command 517;S $r 2166 (S $r 2008)}
 Assert-Editor (($stops -join ' ') -eq '0 105') "previous difference ($stops)"
 [void](S $r 2025 0);foreach($c in 'new','row'){foreach($k in $c.ToCharArray()){[void][Probe]::PostMessage($r,258,[int]$k,1)};[void](S $r 2329)}
 Assert-Editor (Wait-Until {(S $r 2046 3) -eq 4096 -or (S $r 2046 2) -eq 4096}) 'typing updates the differences'
 Start-Sleep -Milliseconds 300;[void](S $l 2613 0);Start-Sleep -Milliseconds 300
 $at=(S $r 2154)-$new.Count+12
 Assert-Editor ((Get-Y $l 10) -eq (Get-Y $r $at)) 'and keeps the same lines together'
 while(S $r 2174){Send-Command 2176}
 foreach($i in 1..3){Send-Command 2333}
 Assert-Editor (Wait-Until {(S $l 2374) -eq 3 -and (Get-Y $l 10) -eq (Get-Y $r 12)}) 'both zoom'
 [void][Probe]::PostMessage($h,0x8001,100,1)
 Assert-Editor (Wait-Until {@([Probe]::Children($h,'Scintilla')).Count -eq 1}) 'another tab shows up alone'
 $frame=New-Object int[] 4;$area=New-Object int[] 4;[void][Side]::GetWindowRect(@([Probe]::Children($h,'Scintilla'))[0],$area);[void][Side]::GetWindowRect($h,$frame)
 Assert-Editor ($area[2]-$area[0] -gt ($frame[2]-$frame[0])*0.8) 'with all the room'
 [void][Probe]::PostMessage($h,0x8001,100,2);Start-Sleep -Milliseconds 300
 Assert-Editor (@(Get-Editors).Count -eq 2 -and (Get-Y $l 10) -eq (Get-Y $r 12)) 'and both are back with either of them'
 [void][Probe]::PostMessage($h,0x8001,100,1);Start-Sleep -Milliseconds 300
 Send-Command 304;$one=@([Probe]::Children($h,'Scintilla'))
 Assert-Editor ($one.Count -eq 1 -and (S $one[0] 2006) -eq 5) 'closing both files ends it'
}finally{if(!$p.HasExited){$p.Kill()}}
$p=Start-Process $swift -ArgumentList "`"$folder\old.txt`" `"$folder\new.txt`"" -PassThru
try{
 Start-Sleep -Milliseconds 700;$h=[Probe]::Opened($p.Id)
 Send-Command 514;$l,$r=Get-Editors;Send-Command 514
 $one=@([Probe]::Children($h,'Scintilla'))
 Assert-Editor ($one.Count -eq 1 -and $one[0] -eq $r) 'stopping leaves the file that was in use'
 Assert-Editor ((S $r 2046 0) -eq 0 -and (S $r 2546 21) -eq 0 -and (S $r 2507 10 (S $r 2167 105)) -eq 0 -and (S $l 2546 60) -eq 0) 'without any traces'
 Assert-Editor ((S $r 2269) -eq $wrap -and (S $l 2269) -eq $wrap -and (S $r 2281) -eq 1) 'and with its own settings'
 # What changed since the last save.
 foreach($k in 'typed '.ToCharArray()){[void][Probe]::PostMessage($r,258,[int]$k,1)};Start-Sleep -Milliseconds 300
 Send-Command 515;Start-Sleep -Milliseconds 300
 $l,$r2=Get-Editors
 Assert-Editor ($r2 -eq $r -and (S $l 2140) -eq 1 -and (S $l 2006) -eq (S $r 2006)-6 -and (S $l 2046 0) -eq 1024) 'compare with the saved version'
 Send-Command 514
 Assert-Editor (@([Probe]::Children($h,'Scintilla')).Count -eq 1 -and @([Probe]::Children($h,'Scintilla'))[0] -eq $r) 'the saved version goes away again'
 while(S $r 2174){Send-Command 2176}
 [void][Probe]::PostMessage($h,16,0,0);Assert-Editor ($p.WaitForExit(10000)) 'clean exit'
}finally{if(!$p.HasExited){$p.Kill()}}
$p=Start-Process $swift -ArgumentList "`"$folder\spaces 1.txt`" `"$folder\spaces 2.txt`"" -PassThru
try{
 Start-Sleep -Milliseconds 700;$h=[Probe]::Opened($p.Id)
 Send-Command 514;$l,$r=Get-Editors
 Assert-Editor ((S $l 2046 0) -eq 1024 -and (S $r 2046 0) -eq 1024 -and (S $r 2046 1) -eq 0) 'line endings do not count, spaces do'
 Send-Command 518
 Assert-Editor ((S $l 2046 0) -eq 0 -and (S $r 2046 0) -eq 0) 'ignore spaces'
 Send-Command 518
 Assert-Editor ((S $r 2046 0) -eq 1024) 'and count them again'
}finally{if(!$p.HasExited){$p.Kill()};Remove-Item -LiteralPath $folder -Recurse -Force -ErrorAction SilentlyContinue}
