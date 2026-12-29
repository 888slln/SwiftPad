# Run test scripts at the same time on a hidden desktop, away from open windows.
# Example: .\quiet.ps1 'smoke.ps1','features-test.ps1 -Part edit'
param([string[]]$Tests,[string]$Exe='target/release/SwiftPad.exe',[int]$Seconds=100)
$ErrorActionPreference='Stop'
Set-Location -LiteralPath $PSScriptRoot
$env:SWIFTPAD=(Resolve-Path $Exe).Path
[void][IO.Directory]::CreateDirectory("$PSScriptRoot\target\logs")
Add-Type @'
using System;using System.Runtime.InteropServices;
public class Quiet{
 [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)]struct Start{public int cb;public string a,desktop,title;public int x,y,w,h,cx,cy,fill,flags;public short show,more;public IntPtr extra,i,o,e;}
 [StructLayout(LayoutKind.Sequential)]struct Info{public IntPtr process,thread;public int id,tid;}
 [DllImport("user32.dll",CharSet=CharSet.Unicode,SetLastError=true)]static extern IntPtr CreateDesktop(string n,IntPtr a,IntPtr b,int f,uint access,IntPtr s);
 [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]static extern bool CreateProcess(string app,string cmd,IntPtr a,IntPtr b,bool inherit,int flags,IntPtr env,string dir,ref Start s,out Info i);
 [DllImport("kernel32.dll")]static extern int WaitForSingleObject(IntPtr h,int ms);
 [DllImport("kernel32.dll")]static extern bool GetExitCodeProcess(IntPtr h,out int code);
 public static void Desktop(string n){if(CreateDesktop(n,IntPtr.Zero,IntPtr.Zero,0,0x10000000,IntPtr.Zero)==IntPtr.Zero)throw new System.ComponentModel.Win32Exception();}
 public static IntPtr Run(string desktop,string cmd,string dir){var s=new Start();s.cb=Marshal.SizeOf(s);s.desktop=desktop;Info i;if(!CreateProcess(null,cmd,IntPtr.Zero,IntPtr.Zero,false,0x08000000,IntPtr.Zero,dir,ref s,out i))throw new System.ComponentModel.Win32Exception();return i.process;}
 public static int Wait(IntPtr p,int ms){if(WaitForSingleObject(p,ms)!=0)return -1;int c;GetExitCodeProcess(p,out c);return c;}
}
'@
$desktop="SwiftPadTests$PID";[Quiet]::Desktop($desktop)
$shell=(Get-Process -Id $PID).Path
$runs=foreach($t in $Tests){
 $file,$rest=$t -split ' ',2
 $name=($t -replace '\.ps1','' -replace '[^\w]+','-')
 $log="$PSScriptRoot\target\logs\$name.log"
 $line="try{& '.\$file' $rest *> '$log'}catch{`$_|Out-String|Add-Content '$log';exit 1}"
 $code=[Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($line))
 [pscustomobject]@{Name=$name;Log=$log;Handle=[Quiet]::Run($desktop,"`"$shell`" -NoProfile -EncodedCommand $code",$PSScriptRoot)}
}
$end=[DateTime]::Now.AddSeconds($Seconds);$bad=0
foreach($r in $runs){
 $code=[Quiet]::Wait($r.Handle,[math]::Max(0,($end-[DateTime]::Now).TotalMilliseconds))
 $passed=@(Select-String -LiteralPath $r.Log -Pattern '^PASS' -ErrorAction SilentlyContinue).Count
 "{0,-28} {1,3} passed   {2}" -f $r.Name,$passed,$(if($code -eq 0){'ok'}elseif($code -eq -1){'TIMED OUT'}else{'FAILED'})
 if($code -ne 0){$bad++;Get-Content -LiteralPath $r.Log -Tail 6}
}
exit $bad
