. "$PSScriptRoot\probe.ps1"
Add-Type 'using System;using System.Runtime.InteropServices;public class Frame{[DllImport("user32.dll")]public static extern bool IsZoomed(IntPtr h);[DllImport("user32.dll")]public static extern int GetDpiForWindow(IntPtr h);[DllImport("user32.dll")]public static extern bool GetClientRect(IntPtr h,[Out]int[] r);}'
function Check-Ui($ok,$desc){if(!$ok){throw $desc};"PASS $desc"}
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
 Check-Ui ([Probe]::S([Probe]::Children($h,'Scintilla')[0],2006) -eq (Get-Item src/io.rs).Length) 'tab hit area'
 Press-Point 398 75
 Check-Ui ([Probe]::S([Probe]::Children($h,'Scintilla')[0],2006) -eq 0) 'plus creates empty tab'
 Press-Point 466 75
 Check-Ui ([Probe]::S([Probe]::Children($h,'Scintilla')[0],2006) -eq (Get-Item src/find.rs).Length) 'close tab'
 $list=[Probe]::Children($h,'ListBox')[0];$before=Frame-Width $list
 Press-Point 206 256 315
 Check-Ui ((Frame-Width $list) -gt $before) 'drag explorer divider'
 Press-Point ($w-20) 45
 Check-Ui (Test-Path "$env:LOCALAPPDATA\SwiftPad\appearance") 'theme persistence'
 Press-Point 393 45
 Check-Ui ([Probe]::Children($h,'Scintilla').Count -eq 2) 'split toolbar'
 Press-Point 393 45
 Press-Point 193 45
 Check-Ui ([Probe]::Children($h,'Edit').Count -eq 1) 'find toolbar'
 Press-Point ($w-66) 15
 Check-Ui ([Frame]::IsZoomed($h)) 'maximize'
 $mw=(Frame-Width $h)*96/[Frame]::GetDpiForWindow($h)
 Press-Point ($mw-66) 15
 Check-Ui (![Frame]::IsZoomed($h)) 'restore'
 Press-Point ($w-22) 15
 Check-Ui ($p.WaitForExit(10000)) 'caption close'
}finally{if(!$p.HasExited){$p.Kill()}}
$p=Start-Process $swift -PassThru
try{
 Start-Sleep -Milliseconds 650
 $h=[Probe]::Opened($p.Id)
 Check-Ui ([Probe]::Children($h,'SwiftPadWelcome').Count -eq 1) 'welcome shortcuts'
 $e=[Probe]::Children($h,'Scintilla')[0]
 [void][Probe]::PostMessage($e,258,65,1)
 Start-Sleep -Milliseconds 180
 Check-Ui ([Probe]::Children($h,'SwiftPadWelcome').Count -eq 0 -and [Probe]::S($e,2006) -eq 1) 'typing dismisses welcome immediately'
 [void][Probe]::S($e,2176)
 [void][Probe]::PostMessage([Probe]::Window($p.Id),16,0,0)
 [void]$p.WaitForExit(1200)
}finally{if(!$p.HasExited){$p.Kill()}}
