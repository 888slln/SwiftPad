# Longer unsaved text is stored once, and after that only what changed.
. "$PSScriptRoot\probe.ps1"
Add-Type 'using System;using System.Runtime.InteropServices;public class Io{[StructLayout(LayoutKind.Sequential)]public struct C{public ulong ro,wo,oo,rb,wb,ob;}[DllImport("kernel32.dll")]static extern bool GetProcessIoCounters(IntPtr h,out C c);public static long Written(IntPtr h){C c;GetProcessIoCounters(h,out c);return (long)c.wb;}}'
$home1=Join-Path $env:LOCALAPPDATA ([guid]::NewGuid().ToString('N'));$state="$home1\SwiftPad\tabs"
[void][IO.Directory]::CreateDirectory($home1)
function Check($ok,$what){if(!$ok){throw $what};"PASS $what"}
function Open-Editor([string[]]$a){
 $i=[Diagnostics.ProcessStartInfo]::new($swift);$i.UseShellExecute=$false;$i.Environment['LOCALAPPDATA']=$home1
 foreach($x in $a){$i.ArgumentList.Add($x)}
 $script:p=[Diagnostics.Process]::Start($i);$script:h=[Probe]::Opened($p.Id)
 $script:e=[Probe]::Children($h,'Scintilla')[0]
 foreach($n in 1..100){if([Probe]::S($e,2006) -ge $text.Length){break};Start-Sleep -Milliseconds 50}
 Start-Sleep -Milliseconds 300
}
function Stop-Editor {if(!$p.HasExited){$p.Kill();$p.WaitForExit()}}
function Send-Action($id){[void][Probe]::PostMessage($h,0x8001,$id,0);Start-Sleep -Milliseconds 250}
# Type here and in the copy that the result is compared with.
function Add-Text($at,$s){
 [void][Probe]::S($e,2025,$at);foreach($c in $s.ToCharArray()){[void][Probe]::PostMessage($e,258,[int]$c,1)}
 $script:text=$text.Insert($at,$s);foreach($n in 1..60){if([Probe]::S($e,2006) -eq $text.Length){break};Start-Sleep -Milliseconds 50}
}
function Remove-Text($at,$n){
 [void][Probe]::S($e,2160,$at,$at+$n);[void][Probe]::PostMessage($e,256,46,1)
 $script:text=$text.Remove($at,$n);foreach($n in 1..60){if([Probe]::S($e,2006) -eq $text.Length){break};Start-Sleep -Milliseconds 50}
}
function Wait-For([scriptblock]$ok){foreach($n in 1..150){if(& $ok){return $true};Start-Sleep -Milliseconds 100};$false}
function Get-Copies($kind){@(Get-ChildItem $state -Filter "*.$kind" -EA 0|Where-Object Name -match '^\d')}
function Assert-Saved($what){
 Send-Action 4;Check (Wait-For {[IO.File]::ReadAllText($file) -ceq $text}) $what
 [void](Wait-For {!(Get-Copies txt) -and !(Get-Copies edit)})
}
$file="$home1\long.txt"
$text=-join(1..20000|ForEach-Object{"line $($_*7919%20011) with some ordinary words`r`n"})
[IO.File]::WriteAllText($file,$text)
try{
 Open-Editor $file
 Add-Text 400000 'first'
 Check (Wait-For {(Get-Copies txt).Count -eq 1}) 'the whole text is stored once'
 Start-Sleep -Milliseconds 500;$before=[Io]::Written($p.Handle)
 Add-Text 10 'near the top ';Remove-Text 200000 900;Add-Text ($text.Length-3) 'near the end'
 Check (Wait-For {(Get-Copies edit).Count -eq 1}) 'then only the changes are'
 Add-Text 500000 'more';Start-Sleep -Milliseconds 2800
 $n=[Io]::Written($p.Handle)-$before
 Check ($n -lt 20000) "that takes $n bytes instead of $($text.Length)"
 Stop-Editor;Open-Editor
 Check ([Probe]::S($e,2006) -eq $text.Length) 'changes survive a crash'
 Add-Text 300000 'after coming back ';Remove-Text 5 30;Start-Sleep -Milliseconds 2800;Stop-Editor;Open-Editor
 Assert-Saved 'and more changes after that, down to the last letter'
 Check (Wait-For {!(Get-Copies txt) -and !(Get-Copies edit)}) 'saving removes the copies'
 # A change to all of it needs a new copy.
 Add-Text 77 'x';[void](Wait-For {(Get-Copies txt).Count -eq 1});Add-Text 99 'y';[void](Wait-For {(Get-Copies edit).Count -eq 1})
 $old=(Get-Copies txt).Name
 Send-Action 312;$lines=$text.TrimEnd().Split("`r`n");[array]::Reverse($lines);$text=($lines -join "`r`n")+"`r`n"
 Check (Wait-For {$t=Get-Copies txt;$t.Count -eq 1 -and $t[0].Name -ne $old -and !(Get-Copies edit)}) 'a change everywhere is stored as a new copy'
 Add-Text 1234 'last words';Check (Wait-For {(Get-Copies edit).Count -eq 1}) 'followed by changes again'
 Stop-Editor;Open-Editor;Assert-Saved 'nothing is lost or mixed up'
 # Another program can change the text without SwiftPad being told what.
 Add-Text 20 'a';[void](Wait-For {(Get-Copies txt).Count -eq 1});Add-Text 30 'b'
 [void][Probe]::S($e,2645,40,5);$text=$text.Remove(40,5);[void][Probe]::S($e,2645,900,300);$text=$text.Remove(900,300)
 Start-Sleep -Milliseconds 2800;Stop-Editor;Open-Editor;Assert-Saved 'changes made by another program are noticed'
 # A damaged file with changes leaves the copy usable.
 Add-Text 50 'kept ';[void](Wait-For {(Get-Copies txt).Count -eq 1});$kept=$text;Add-Text 60 'lost ';[void](Wait-For {(Get-Copies edit).Count -eq 1});Stop-Editor
 $f=(Get-Copies edit)[0].FullName;[IO.File]::WriteAllBytes($f,[IO.File]::ReadAllBytes($f)[0..20]);$text=$kept
 Open-Editor;Assert-Saved 'a damaged file with changes does no harm'
 # Saving again without a change leaves the disk alone.
 $before=[Io]::Written($p.Handle);$time=[IO.File]::GetLastWriteTimeUtc($file);Send-Action 4;Start-Sleep -Milliseconds 400
 Check ([Io]::Written($p.Handle) -eq $before -and [IO.File]::GetLastWriteTimeUtc($file) -eq $time) 'saving without changes writes nothing'
 [void][Probe]::PostMessage($h,16,0,0);Check ($p.WaitForExit(8000)) 'the window closes by itself'
}finally{Stop-Editor}
