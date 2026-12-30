# The window follows a drag of its edge, and everything follows the scale of the display.
. "$PSScriptRoot\probe.ps1"
Add-Type 'using System;using System.Runtime.InteropServices;public class Edge{[DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,[Out]int[] r);[DllImport("user32.dll")]public static extern bool SetWindowPos(IntPtr h,IntPtr a,int x,int y,int w,int t,int f);[DllImport("user32.dll")]public static extern int GetDpiForWindow(IntPtr h);[DllImport("user32.dll")]static extern IntPtr GetWindowDpiAwarenessContext(IntPtr h);[DllImport("user32.dll")]static extern int GetAwarenessFromDpiAwarenessContext(IntPtr c);public static int Aware(IntPtr h){return GetAwarenessFromDpiAwarenessContext(GetWindowDpiAwarenessContext(h));}public static int[] Box(IntPtr h){var r=new int[4];GetWindowRect(h,r);return new[]{r[2]-r[0],r[3]-r[1],r[0],r[1]};}}'
function Assert-Editor($ok,$description){if(!$ok){throw "FAILED $description"};"PASS $description"}
function Send-Command($id){[void][Probe]::PostMessage($h,0x8001,$id,0);Start-Sleep -Milliseconds 200}
function Get-One($class,$i=0){[Probe]::Children($h,$class)[$i]}
$p=Start-Process $swift -ArgumentList 'src src/find.rs' -PassThru
try{
 Start-Sleep -Milliseconds 700
 $h=[Probe]::Opened($p.Id);$e=Get-One 'Scintilla'
 $gap=[Edge]::Box($h)[0]-[Edge]::Box($e)[0]
 # The size loop of Windows, as when an edge is held with the mouse.
 [void][Probe]::PostMessage($h,0x112,0xF000,0);Start-Sleep -Milliseconds 200
 $box=[Edge]::Box($h)
 [void][Edge]::SetWindowPos($h,0,0,0,$box[0]-120,$box[1]-60,0x16);Start-Sleep -Milliseconds 250
 $inside=[Edge]::Box($h)[0]-[Edge]::Box($e)[0]
 [void][Probe]::PostMessage($h,256,27,1);Start-Sleep -Milliseconds 200
 Assert-Editor ($inside -eq $gap) 'the editor follows while an edge is dragged'
 Assert-Editor ([Edge]::Aware($h) -eq 2) 'Windows never has to stretch the window'
 # What Windows sends when the window reaches a monitor with another scale.
 function Set-Scale($dpi){[void][Probe]::PostMessage($h,0x8001,110,$dpi);Start-Sleep -Milliseconds 400}
 function Get-Look {
  $list=Get-One 'ListBox';$w=[Edge]::Box($h);$e2=[Edge]::Box($e);$l=[Edge]::Box($list)
  [pscustomobject]@{Row=[Probe]::S($list,0x1A1);Panel=$l[0];Top=$e2[3]-$w[3];Mark=[Probe]::S($e,2243,1);Fold=[Probe]::S($e,2243,2)}
 }
 $scale=[Edge]::GetDpiForWindow($h);$one=Get-Look
 Set-Scale 192;$two=Get-Look

 Assert-Editor ($two.Row -eq 44 -and $two.Mark -eq 28 -and $two.Fold -eq 26) 'rows and margins grow with the display scale'
 Assert-Editor ($two.Top -eq 186) 'the editor starts below the larger toolbar'
 Send-Command 10;$box=Get-One 'Edit'
 Assert-Editor ([Edge]::Box($box)[1] -eq 34) 'so do text fields made later'
 Set-Scale 144;Assert-Editor ([Edge]::Box((Get-One 'Edit'))[1] -eq 25) 'text fields change with the scale'
 Send-Command 67;Set-Scale $scale;$back=Get-Look
 Assert-Editor ("$back" -eq "$one") 'everything is back to normal on the first monitor'
 [void][Probe]::PostMessage($h,16,0,0);Assert-Editor ($p.WaitForExit(10000)) 'clean exit'
}finally{if(!$p.HasExited){$p.Kill()}}
