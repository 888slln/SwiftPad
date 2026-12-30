. "$PSScriptRoot\probe.ps1"
Add-Type 'using System;using System.Runtime.InteropServices;public class Frame{[DllImport("user32.dll")]public static extern bool IsZoomed(IntPtr h);[DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr h);[DllImport("user32.dll")]static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);[DllImport("user32.dll")]static extern bool GetGUIThreadInfo(uint t,long[] i);public static long Focus(IntPtr h){uint p;var i=new long[9];i[0]=72;GetGUIThreadInfo(GetWindowThreadProcessId(h,out p),i);return i[2];}[DllImport("user32.dll")]public static extern int GetDpiForWindow(IntPtr h);[DllImport("user32.dll")]public static extern bool GetClientRect(IntPtr h,[Out]int[] r);}'
function Frame-Width($win){$r=New-Object int[] 4;[void][Frame]::GetClientRect($win,$r);$r[2]}
function Press-Point([int]$x,[int]$y,[int]$to=0){
 $u=[Frame]::GetDpiForWindow($h)/96
 $at=[int]($x*$u)+65536*[int]($y*$u)
 [void][Probe]::PostMessage($h,513,1,$at)
 if($to){$at=[int]($to*$u)+65536*[int]($y*$u);[void][Probe]::PostMessage($h,512,1,$at)}
 [void][Probe]::PostMessage($h,514,0,$at)
 Start-Sleep -Milliseconds 220
}
$p=Start-Process $swift -ArgumentList "src src/io.rs src/find.rs" -PassThru
try{
 Start-Sleep -Milliseconds 700
 $h=[Probe]::Opened($p.Id)
 $w=(Frame-Width $h)*96/[Frame]::GetDpiForWindow($h)
 Press-Point 230 75
 Assert-Editor ([Probe]::S([Probe]::Children($h,'Scintilla')[0],2006) -eq (Get-Item src/io.rs).Length) 'tab hit area'
 Press-Point 398 75
 Assert-Editor ([Probe]::S([Probe]::Children($h,'Scintilla')[0],2006) -eq 0) 'plus creates empty tab'
 Press-Point 466 75
 Assert-Editor ([Probe]::S([Probe]::Children($h,'Scintilla')[0],2006) -eq (Get-Item src/find.rs).Length) 'close tab'
 $list=[Probe]::Children($h,'ListBox')[0];$before=Frame-Width $list
 Press-Point 206 256 315
 Assert-Editor ((Frame-Width $list) -gt $before) 'drag explorer divider'
 $wide=Frame-Width $list
 [void][Probe]::PostMessage($list,513,1,0x140014);[void][Probe]::PostMessage($list,514,0,0x140014);Start-Sleep -Milliseconds 200
 Assert-Editor ([Frame]::Focus($h) -eq [long]$list) 'folder panel takes the keyboard'
 Press-Point 297 75
 Assert-Editor (![Frame]::IsWindowVisible($list)) 'close button hides the folder panel'
 Assert-Editor ([Frame]::Focus($h) -eq [long](Get-Editor)) 'the text has the keyboard again'
 Send-Command 43
 Assert-Editor (![Frame]::IsWindowVisible($list)) 'refreshing leaves the panel closed'
 Send-Command 14
 Assert-Editor ([Frame]::IsWindowVisible($list) -and (Frame-Width $list) -eq $wide) 'panel comes back as wide as before'
 Press-Point ($w-20) 45
 Assert-Editor (Test-Path "$env:LOCALAPPDATA\SwiftPad\appearance") 'theme persistence'
 Press-Point 393 45
 Assert-Editor ([Probe]::Children($h,'Scintilla').Count -eq 2) 'split toolbar'
 Press-Point 393 45
 Press-Point 193 45
 Assert-Editor (@(Get-Fields).Count -eq 1) 'find toolbar'
 Press-Point ($w-66) 15
 Assert-Editor ([Frame]::IsZoomed($h)) 'maximize'
 $mw=(Frame-Width $h)*96/[Frame]::GetDpiForWindow($h)
 Press-Point ($mw-66) 15
 Assert-Editor (![Frame]::IsZoomed($h)) 'restore'
 Press-Point ($w-22) 15
 Assert-Editor ($p.WaitForExit(10000)) 'caption close'
}finally{if(!$p.HasExited){$p.Kill()}}
$p=Start-Process $swift -PassThru
try{
 Start-Sleep -Milliseconds 650
 $h=[Probe]::Opened($p.Id)
 Assert-Editor ([Probe]::Children($h,'SwiftPadWelcome').Count -eq 1) 'welcome shortcuts'
 $e=[Probe]::Children($h,'Scintilla')[0]
 [void][Probe]::PostMessage($e,258,65,1)
 Start-Sleep -Milliseconds 180
 Assert-Editor ([Probe]::Children($h,'SwiftPadWelcome').Count -eq 0 -and [Probe]::S($e,2006) -eq 1) 'typing dismisses welcome immediately'
 [void][Probe]::S($e,2176)
 [void][Probe]::PostMessage([Probe]::Window($p.Id),16,0,0)
 [void]$p.WaitForExit(1200)
}finally{if(!$p.HasExited){$p.Kill()}}
