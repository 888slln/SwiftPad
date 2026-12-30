# Changes the scale of the display while SwiftPad is open. Only build servers do that;
# anywhere else this just reads the scale.
. "$PSScriptRoot\probe.ps1"
Add-Type @'
using System;using System.Runtime.InteropServices;
public class Monitor{
 [DllImport("user32.dll")]static extern int GetDisplayConfigBufferSizes(int f,out int paths,out int modes);
 [DllImport("user32.dll")]static extern int QueryDisplayConfig(int f,ref int paths,byte[] p,ref int modes,byte[] m,IntPtr t);
 [DllImport("user32.dll")]static extern int DisplayConfigGetDeviceInfo(int[] v);
 [DllImport("user32.dll")]static extern int DisplayConfigSetDeviceInfo(int[] v);
 [DllImport("user32.dll")]public static extern int GetDpiForWindow(IntPtr h);
 [DllImport("user32.dll")]static extern bool GetWindowRect(IntPtr h,[Out]int[] r);
 [DllImport("user32.dll")]static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
 // In real pixels. Otherwise Windows converts them to the scale that this script started with.
 public static int[] Box(IntPtr h){var r=new int[4];var old=SetThreadDpiAwarenessContext((IntPtr)(-4));GetWindowRect(h,r);SetThreadDpiAwarenessContext(old);return r;}
 static int[] Ask(int type,int length){int p,m;GetDisplayConfigBufferSizes(2,out p,out m);var a=new byte[72*Math.Max(p,1)];var b=new byte[64*Math.Max(m,1)];if(QueryDisplayConfig(2,ref p,a,ref m,b,IntPtr.Zero)!=0||p==0)return null;
  var v=new int[length];v[0]=type;v[1]=length*4;for(int i=0;i<3;i++)v[2+i]=BitConverter.ToInt32(a,i*4);return v;}
 // The lowest, current and highest step, counted from the recommended scale.
 public static int[] Steps(){var v=Ask(-3,8);if(v==null||DisplayConfigGetDeviceInfo(v)!=0)return null;return new[]{v[5],v[6],v[7]};}
 public static int Set(int step){var v=Ask(-4,6);v[5]=step;return DisplayConfigSetDeviceInfo(v);}
}
'@
function Assert-Editor($ok,$description){if(!$ok){throw "FAILED $description"};"PASS $description"}
$steps=[Monitor]::Steps()
if(!$steps){'This display has no scale to change.';exit 0}
# Without a choice of its own, the display has the recommended scale. That's step 0.
if($steps[1] -lt $steps[0] -or $steps[1] -gt $steps[2]){$steps[1]=0}
"Steps from $($steps[0]) to $($steps[2]), now $($steps[1])"
if(!$env:CI -or $steps[2] -le $steps[1]){exit 0}
$p=Start-Process $swift -ArgumentList 'src/io.rs' -PassThru
try{
 Start-Sleep -Milliseconds 700;$h=[Probe]::Opened($p.Id);$e=[Probe]::Children($h,'Scintilla')[0]
 function Get-Look{$a=[Monitor]::Box($h);$b=[Monitor]::Box($e)
  [pscustomobject]@{Dpi=[Monitor]::GetDpiForWindow($h);Line=[Probe]::S($e,2279);Top=$b[1]-$a[1];Wide=$a[2]-$a[0]}}
 function Set-Step($n){$old=[Monitor]::GetDpiForWindow($h);"set: $([Monitor]::Set($n))";foreach($i in 1..50){Start-Sleep -Milliseconds 100;if([Monitor]::GetDpiForWindow($h) -ne $old){break}};Start-Sleep -Milliseconds 700}
 $one=Get-Look;"$one"
 Set-Step ([math]::Min($steps[2],$steps[1]+2));$two=Get-Look;"$two"
 $by=$two.Dpi/$one.Dpi
 Assert-Editor ($by -gt 1) 'the window knows the new scale'
 Assert-Editor ([math]::Abs($two.Line/$one.Line-$by) -lt 0.12) 'text grows with it'
 Assert-Editor ([math]::Abs($two.Top/$one.Top-$by) -lt 0.06) 'so do the toolbar and tabs'
 Set-Step $steps[1];$back=Get-Look;"$back"
 Assert-Editor ($back.Line -eq $one.Line -and $back.Top -eq $one.Top) 'and everything goes back'
}finally{[void][Monitor]::Set($steps[1]);if(!$p.HasExited){$p.Kill()}}
