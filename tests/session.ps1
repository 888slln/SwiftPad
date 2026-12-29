# Tabs and unsaved text have to survive closing, crashes and Windows restarts.
. "$PSScriptRoot\probe.ps1"
Add-Type 'using System;using System.Text;using System.Collections.Generic;using System.Runtime.InteropServices;public class Win{[DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr FindWindowEx(IntPtr p,IntPtr a,string c,string t);[DllImport("user32.dll")]static extern int GetWindowThreadProcessId(IntPtr h,out int id);public static IntPtr Popup(int pid){IntPtr h=IntPtr.Zero;while((h=FindWindowEx(IntPtr.Zero,h,"SwiftPadPopup",null))!=IntPtr.Zero){int id;GetWindowThreadProcessId(h,out id);if(id==pid)return h;}return h;}[StructLayout(LayoutKind.Sequential)]public struct R{public int l,t,r,b;}[DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);[DllImport("user32.dll")]public static extern bool MoveWindow(IntPtr h,int x,int y,int w,int t,bool p);[DllImport("user32.dll")]public static extern bool IsZoomed(IntPtr h);[DllImport("user32.dll")]public static extern bool ShowWindow(IntPtr h,int n);public static string At(IntPtr h){R r;GetWindowRect(h,out r);return r.l+","+r.t+","+r.r+","+r.b;}delegate bool CB(IntPtr h,IntPtr p);[DllImport("user32.dll")]static extern bool EnumChildWindows(IntPtr h,CB f,IntPtr p);[DllImport("user32.dll")]static extern int GetDlgCtrlID(IntPtr h);public static IntPtr[] Tabs(IntPtr h){var l=new List<IntPtr>();EnumChildWindows(h,(c,p)=>{if(GetDlgCtrlID(c)==99)l.Add(c);return true;},IntPtr.Zero);return l.ToArray();}}'
$home1=Join-Path $env:LOCALAPPDATA ([guid]::NewGuid().ToString('N'));$state="$home1\SwiftPad\tabs"
[void][IO.Directory]::CreateDirectory("$home1\files")
function Check($ok,$what){if(!$ok){throw $what};"PASS $what"}
function Open-Editor([string[]]$a,[switch]$Quick){
 $i=[Diagnostics.ProcessStartInfo]::new($swift);$i.UseShellExecute=$false;$i.Environment['LOCALAPPDATA']=$home1
 foreach($x in $a){$i.ArgumentList.Add($x)}
 $script:p=[Diagnostics.Process]::Start($i);if($Quick){return}
 $script:h=[Probe]::Opened($p.Id);Start-Sleep -Milliseconds 400
}
function Get-Shown {[Probe]::Children($h,'Scintilla')[0]}
function Get-Text($e){$n=[Probe]::S($e,2006);$b=[byte[]]@(for($i=0;$i -lt $n;$i++){[Probe]::S($e,2007,$i) -band 255});[Text.Encoding]::UTF8.GetString($b)}
function Send-Keys($s){$e=Get-Shown;foreach($c in $s.ToCharArray()){[void][Probe]::PostMessage($e,258,[int]$c,1)};Start-Sleep -Milliseconds 250}
function Send-Action($id,$arg=0){[void][Probe]::PostMessage($h,0x8001,$id,$arg);Start-Sleep -Milliseconds 250}
function Close-Editor {[void][Probe]::PostMessage($h,16,0,0);if(!$p.WaitForExit(8000)){throw 'The window did not close by itself'}}
function Stop-Editor {if(!$p.HasExited){$p.Kill();$p.WaitForExit()}}
function Get-All {@([Win]::Tabs($h)|ForEach-Object{Get-Text $_})}
$a="$home1\files\a.txt";$b="$home1\files\b.txt";$c="$home1\files\c.txt"
[IO.File]::WriteAllText($a,"one`r`ntwo`r`nthree");[IO.File]::WriteAllText($b,'second');[IO.File]::WriteAllText($c,'third')
try{
 # Closing: a clean file, an edited file and a tab that was never saved.
 Open-Editor $a,$b
 Send-Keys 'X';Send-Action 1;Send-Keys 'never saved';Send-Action 100 1
 [void][Probe]::S((Get-Shown),2160,2,7);[void][Win]::MoveWindow($h,140,120,900,640,$true);Start-Sleep -Milliseconds 200
 $spot=[Win]::At($h);Close-Editor
 Check ([IO.File]::ReadAllText($b) -eq 'second') 'closing leaves the files alone and asks nothing'
 Open-Editor
 $all=Get-All
 Check ($all.Count -eq 3 -and $all -contains "one`r`ntwo`r`nthree" -and $all -contains 'Xsecond' -and $all -contains 'never saved') 'every tab and unsaved text comes back'
 $e=Get-Shown;Check ((Get-Text $e) -like 'one*' -and [Probe]::S($e,2009) -eq 2 -and [Probe]::S($e,2008) -eq 7) 'the same tab and selection come back'
 Check ([Win]::At($h) -eq $spot) 'the window comes back in the same place'
 # A crash, a few seconds after typing.
 Send-Action 100 2;Send-Keys 'Y';Start-Sleep -Milliseconds 3200;Stop-Editor
 Open-Editor
 Check ((Get-All) -contains 'XYsecond' -and (Get-All).Count -eq 3) 'unsaved text survives a crash'
 # Windows restarts: the program is asked, told, and then ended.
 Send-Action 100 3;Send-Keys 'Z'
 Check ([Probe]::S($h,0x11) -eq 1) 'a Windows restart is not held up'
 [void][Probe]::S($h,0x16,1);Stop-Editor
 Open-Editor
 Check ((Get-All) -contains 'never savedZ') 'text typed just before a restart survives'
 # Saving and closing a tab clean up after themselves.
 Send-Action 100 2;Send-Action 4;Start-Sleep -Milliseconds 300
 Check ([IO.File]::ReadAllText($b) -eq 'XYsecond') 'restored text saves to its own file'
 Close-Editor
 Check (@(Get-ChildItem $state -Filter '*.txt'|Where-Object Name -match '^\d').Count -eq 1) 'copies of saved text are removed'
 # Opening files while SwiftPad runs adds tabs to the same window.
 Open-Editor;$first=$p;$window=$h
 Open-Editor $c -Quick;Check ($p.WaitForExit(6000)) 'a second start hands its file over'
 $p=$first;$h=$window;Start-Sleep -Milliseconds 500
 Check ((Get-Text (Get-Shown)) -eq 'third' -and (Get-All).Count -eq 4) 'the file opens in the window that was there'
 Close-Editor
 # Several files opened at once in File Explorer start several copies.
 1..6|ForEach-Object{[IO.File]::WriteAllText("$home1\files\m$_.txt","many $_")}
 $many=1..6|ForEach-Object{Open-Editor "$home1\files\m$_.txt" -Quick;$p}
 Start-Sleep 3;$alive=@($many|Where-Object{!$_.HasExited})
 Check ($alive.Count -eq 1) 'files opened together share one window'
 $p=$alive[0];$h=[Probe]::Opened($p.Id);Check ((Get-All).Count -eq 10) 'none of them is lost'
 Close-Editor
 # Files that are gone, and a list damaged by a power cut.
 Remove-Item "$home1\files\m1.txt"
 Open-Editor;Check ((Get-All).Count -eq 9) 'a deleted file is skipped';Close-Editor
 [IO.File]::WriteAllBytes("$state\tabs.txt",[byte[]]::new(300))
 Open-Editor;Check ((Get-All) -contains 'never savedZ') 'unsaved text survives a damaged list'
 # Another program changed a file that has unsaved edits here.
 Send-Action 1;Close-Editor
 Open-Editor $c;Send-Keys 'mine ';Close-Editor;[IO.File]::WriteAllText($c,'theirs');Open-Editor
 Check ((Get-Text (Get-Shown)) -eq 'mine third' -and [IO.File]::ReadAllText($c) -eq 'theirs') 'both versions are kept when a file changed meanwhile'
 Stop-Editor
 # An extra window that crashed is picked up by the main one.
 Open-Editor '--new';Send-Keys 'extra window';Start-Sleep -Milliseconds 3200;Stop-Editor
 Open-Editor;Check ((Get-All) -contains 'extra window') 'text from a crashed extra window is rescued'
 Start-Sleep -Milliseconds 3000;Check (!(Test-Path "$home1\SwiftPad\tabs-2")) 'its folder is cleaned up, even with a question open'
 # Answer the question about the file that another program changed.
 $box=[Win]::Popup($p.Id);Check ($box -ne 0) 'a file that changed meanwhile is pointed out'
 [void][Probe]::PostMessage($box,256,27,1);Start-Sleep -Milliseconds 400
 # A maximised window, and backups from SwiftPad 0.6.
 [void][Win]::ShowWindow($h,3);Start-Sleep -Milliseconds 300;Close-Editor
 [IO.File]::WriteAllText("$home1\SwiftPad\1-2-3.recovery",'old backup')
 Open-Editor;Check ([Win]::IsZoomed($h)) 'a maximised window comes back maximised'
 Check ((Get-All) -contains 'old backup') 'backups from version 0.6 are opened'
 # Off means nothing is kept.
 Send-Action 388;Check (!(Test-Path $state)) 'switching it off deletes the copies'
 Check ([Probe]::S($h,0x11) -eq 0) 'a restart waits when unsaved text would be lost'
}finally{Stop-Editor}
