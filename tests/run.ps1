# Run the GUI tests at the same time on a hidden desktop, away from open windows.
# All of them:  .\tests\run.ps1
# Some of them: .\tests\run.ps1 'smoke.ps1','features.ps1 -Part edit'
param([string[]]$Tests,[string]$Exe='target/release/SwiftPad.exe',[int]$Seconds=100)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot
Set-Location -LiteralPath $root
if(!$Tests){
 $Tests=@('smoke.ps1','extended.ps1','session.ps1','npp.ps1','links.ps1','guess.ps1','tree.ps1','translation.ps1','shortcuts.ps1','long-text.ps1','design.ps1','popups.ps1','search.ps1','scale.ps1','tidy.ps1','table.ps1','languages.ps1','markdown.ps1','compare.ps1','replace.ps1','plugins.ps1','saving.ps1','themes.ps1','updates.ps1','update-text.ps1 -Part tabs','update-text.ps1 -Part wait','update-text.ps1 -Part carry','clipboard.ps1')
 $Tests+='edit','files','menu','keys','outline','column','replace'|ForEach-Object{"features.ps1 -Part $_"}
}
$env:SWIFTPAD=(Resolve-Path $Exe).Path
[void][IO.Directory]::CreateDirectory("$root\target\logs")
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
 [DllImport("kernel32.dll")]static extern bool TerminateProcess(IntPtr h,int code);
 [DllImport("kernel32.dll")]static extern int GetProcessId(IntPtr h);
 public static void End(IntPtr p){TerminateProcess(p,0);}
 public static bool Hosts(IntPtr p,int ms){for(int t=0;t<ms;t+=100){try{using(var q=System.Diagnostics.Process.GetProcessById(GetProcessId(p)))foreach(System.Diagnostics.ProcessModule m in q.Modules)if(m.ModuleName.ToLowerInvariant()=="msctfmonitor.dll")return true;}catch{}System.Threading.Thread.Sleep(100);}return false;}
 public static int Wait(IntPtr p,int ms){if(WaitForSingleObject(p,ms)!=0)return -1;int c;GetExitCodeProcess(p,out c);return c;}
}
'@
$desktop="SwiftPadTests$PID";[Quiet]::Desktop($desktop)
$shell=(Get-Process -Id $PID).Path
$keep=[Quiet]::Run($desktop,"`"$shell`" -NoProfile -File `"$PSScriptRoot\host.ps1`"",$root)
if(![Quiet]::Hosts($keep,15000)){Write-Warning 'The language bar did not load, so memory results may be about 2 MiB too high.'}
$runs=foreach($t in $Tests){
 $file,$rest=$t -split ' ',2
 $path=if(Test-Path "$PSScriptRoot\$file"){"$PSScriptRoot\$file"}else{"$root\$file"}
 $name=($t -replace '\.ps1','' -replace '[^\w]+','-')
 $log="$root\target\logs\$name.log"
 $line="try{& '$path' $rest *> '$log'}catch{`$_|Out-String|Add-Content '$log';exit 1}"
 $code=[Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($line))
 [pscustomobject]@{Name=$name;Log=$log;Handle=[Quiet]::Run($desktop,"`"$shell`" -NoProfile -EncodedCommand $code",$root)}
}
$end=[DateTime]::Now.AddSeconds($Seconds);$bad=0
foreach($r in $runs){
 $code=[Quiet]::Wait($r.Handle,[math]::Max(0,($end-[DateTime]::Now).TotalMilliseconds))
 $passed=@(Select-String -LiteralPath $r.Log -Pattern '^PASS' -ErrorAction SilentlyContinue).Count
 "{0,-28} {1,3} passed   {2}" -f $r.Name,$passed,$(if($code -eq 0){'ok'}elseif($code -eq -1){'TIMED OUT'}else{'FAILED'})
 if($code -ne 0){$bad++;Get-Content -LiteralPath $r.Log -Tail 6}
}
[Quiet]::End($keep)
exit $bad
