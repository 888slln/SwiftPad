. "$PSScriptRoot\probe.ps1"
Add-Type 'using System;using System.Runtime.InteropServices;public class Pop{[DllImport("user32.dll")]public static extern bool IsWindowEnabled(IntPtr h);[DllImport("user32.dll")]public static extern int GetDlgCtrlID(IntPtr h);[DllImport("user32.dll")]static extern IntPtr GetWindowDC(IntPtr h);[DllImport("user32.dll")]static extern int ReleaseDC(IntPtr h,IntPtr d);[DllImport("gdi32.dll")]static extern uint GetPixel(IntPtr d,int x,int y);public static uint Edge(IntPtr h){var d=GetWindowDC(h);var c=GetPixel(d,60,0);ReleaseDC(h,d);return c;}}'
function Wait-For($what,[scriptblock]$test){foreach($i in 1..100){$r=& $test;if($r){return $r};Start-Sleep -Milliseconds 50};throw "FAILED $what"}
function Get-Popup($title){Wait-For "$title did not open" {$w=[Probe]::Popup($p.Id,'SwiftPadPopup');if($w -ne 0 -and [Probe]::Text($w) -eq $title){$w}}}
function Wait-Closed {[void](Wait-For 'a popup stayed open' {[Probe]::Popup($p.Id,'SwiftPadPopup') -eq 0 -and [Pop]::IsWindowEnabled($h)})}
function Get-Part($w,$id){[Probe]::Children($w,'')|Where-Object{[Pop]::GetDlgCtrlID($_) -eq $id}|Select-Object -First 1}
function Send-Action($id){[void][Probe]::PostMessage($h,273,$id,0)}
function Get-Menu {Wait-For 'no menu opened' {$m=[Probe]::Popup($p.Id,'#32768');if($m -ne 0){$m}}}
$path="$work\popups-$PID.txt"
[IO.File]::WriteAllText($path,'one two')
$p=Start-Process $swift -ArgumentList "`"$path`"" -PassThru
try{
 Wait-App 700
 $h=[Probe]::Opened($p.Id);$e=[Probe]::Children($h,'Scintilla')[0]
 Send-Action 41;$w=Get-Popup 'About SwiftPad'
 Assert-Editor (![Pop]::IsWindowEnabled($h)) 'the editor waits while a popup is open'
 Send-Key $w 27;Wait-Closed;'PASS Escape closes a popup'
 Send-Action 339;$w=Get-Popup (Split-Path $path -Leaf)
 $all=[Probe]::Children($w,'Static')|ForEach-Object{[Probe]::Text($_)}
 Assert-Editor ($all -contains 'Words' -and $all -contains '2' -and $all -contains '7') 'the summary counts words and characters'
 Send-Key $w 13;Wait-Closed;'PASS Enter presses the marked button'
 [void][Probe]::PostMessage($e,258,88,1);Wait-App 200
 Send-Action 301;$w=Get-Popup 'Reload from disk?';Send-Key $w 13;Wait-Closed
 Assert-Editor ([Probe]::S($e,2006) -eq 8) 'Enter keeps your changes when an action would lose them'
 Send-Action 301;$w=Get-Popup 'Reload from disk?';Send-Key $w 82;Wait-Closed;Wait-App 300
 Assert-Editor ([Probe]::S([Probe]::Children($h,'Scintilla')[0],2006) -eq 7) 'the first letter presses a button'
 $e=[Probe]::Children($h,'Scintilla')[0]
 $size=[Probe]::S($e,2485,32)
 Send-Action 380;$w=Get-Popup 'Editor font'
 $list=Get-Part $w 110;Assert-Editor ([Probe]::S($list,0x18b) -gt 0) 'the font list has fonts'
 $few=[Probe]::S($list,0x18b);[void][Probe]::PostMessage($w,273,114,0);Wait-App 300
 Assert-Editor ([Probe]::S($list,0x18b) -ne $few) 'code fonts can be shown alone'
 $n=[int][Probe]::Text((Get-Part $w 112));[void][Probe]::PostMessage($w,273,113,0);Wait-App 200
 Assert-Editor ([int][Probe]::Text((Get-Part $w 112)) -eq $n+1) 'plus makes the font bigger'
 [void][Probe]::PostMessage($w,273,1,0);Wait-Closed;Wait-App 300
 Assert-Editor ([Probe]::S($e,2485,32) -eq $size+1) 'the new font size is used'
 # Windows on a build server may have no printer, which has its own message.
 Send-Action 346;$w=Wait-For 'print did not open' {$x=[Probe]::Popup($p.Id,'SwiftPadPopup');if($x -ne 0){$x}}
 Assert-Editor ([Probe]::Text($w) -in 'Print','No printer found') 'the print window opens'
 Send-Key $w 27;Wait-Closed
 Send-Action 509;$w=Get-Popup 'Text files in Windows'
 Assert-Editor ((Get-Part $w 6) -and [Probe]::Text((Get-Part $w 2)) -eq 'Cancel') 'the text file setup asks first'
 Send-Key $w 27;Wait-Closed
 $at=47+65536*14;[void][Probe]::PostMessage($h,513,1,$at);$m=Get-Menu;Wait-App 500
 # The line colour of the dark theme, in the order Windows keeps it.
 Assert-Editor ([Pop]::Edge($m) -eq 0x3c2f2c) 'a menu has its own frame before the pointer touches it'
 $p.Refresh();$busy=$p.TotalProcessorTime.TotalMilliseconds;Start-Sleep -Milliseconds 1000;$p.Refresh()
 Assert-Editor ($p.TotalProcessorTime.TotalMilliseconds-$busy -lt 100) 'an open menu does no work'
 # No other row in the File menu starts with N.
 [void][Probe]::PostMessage($h,258,110,1);Wait-App 600
 Assert-Editor ([Probe]::Popup($p.Id,'#32768') -eq 0 -and [Probe]::S([Probe]::Children($h,'Scintilla')[0],2006) -eq 0) 'a letter picks a menu row'
 Send-Action 10;$f=Wait-For 'the find popup did not open' {Get-Fields|Select-Object -First 1}
 [void][Probe]::PostMessage($f,258,97,1);Wait-App 150
 [void][Probe]::PostMessage($f,0x7b,[int]$f,-1);[void](Get-Menu)
 [void][Probe]::PostMessage($h,258,117,1);Wait-App 400
 Assert-Editor ([Probe]::Text($f) -eq '') 'the menu in a text field works'
 Assert-Editor ([Probe]::Popup($p.Id,'#32770') -eq 0 -and !$p.HasExited) 'no standard Windows message appeared'
}finally{if(!$p.HasExited){$p.Kill();$p.WaitForExit()}}
