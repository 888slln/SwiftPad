# Measure memory and processor use while idle, in use and after closing files.
# Everything: .\benchmarks\memory.ps1
# One case:   .\benchmarks\memory.ps1 -Case tabs
param([ValidateSet('empty','code','tabs','large','folder','paged')][string]$Case,[int]$Rounds=5)
$cases='empty','code','tabs','large','folder','paged'
if(!$Case){
 # Each case has its own processes, so they can run side by side.
 & "$PSScriptRoot\..\tests\run.ps1" -Exe dist/SwiftPad/SwiftPad.exe -Seconds 900 -Tests ($cases|ForEach-Object{"benchmarks\memory.ps1 -Case $_ -Rounds $Rounds"})
 if($LASTEXITCODE){exit 1}
 $cases|ForEach-Object{Import-Csv "$PSScriptRoot\..\target\memory-$_.csv"}|Export-Csv "$PSScriptRoot\results\memory.csv" -NoTypeInformation
 exit
}
. "$PSScriptRoot\..\tests\probe.ps1"
Add-Type @'
using System;using System.Diagnostics;using System.Runtime.InteropServices;using System.Threading;
public class Mem{
 [StructLayout(LayoutKind.Sequential)]struct Counters{public uint cb,faults;public UIntPtr peakSet,set,a,b,c,d,pagefile,peakPagefile,commit,privateSet;public ulong shared;}
 [DllImport("psapi.dll",SetLastError=true)]static extern bool GetProcessMemoryInfo(IntPtr p,out Counters c,uint n);
 [DllImport("user32.dll")]static extern uint GetWindowThreadProcessId(IntPtr h,IntPtr id);
 [DllImport("user32.dll")]static extern bool AttachThreadInput(uint a,uint b,bool on);
 [DllImport("user32.dll")]static extern IntPtr SetFocus(IntPtr h);
 [DllImport("kernel32.dll")]static extern uint GetCurrentThreadId();
 // The number Task Manager shows, and all memory the program has reserved.
 public static double[] Now(Process p){Counters c;if(!GetProcessMemoryInfo(p.Handle,out c,(uint)Marshal.SizeOf(typeof(Counters))))throw new System.ComponentModel.Win32Exception();return new[]{(ulong)c.privateSet/1048576.0,(ulong)c.commit/1048576.0};}
 static double peak;static bool on;static Thread t;
 public static void Watch(Process p){peak=0;on=true;t=new Thread(()=>{while(on){try{peak=Math.Max(peak,Now(p)[0]);}catch{}Thread.Sleep(15);}});t.Start();}
 public static double Peak(){on=false;t.Join();return peak;}
 public static void Focus(IntPtr h){uint a=GetCurrentThreadId(),b=GetWindowThreadProcessId(h,IntPtr.Zero);AttachThreadInput(a,b,true);SetFocus(h);AttachThreadInput(a,b,false);}
}
'@
$dir=Join-Path $work "memory-$Case"
[void][IO.Directory]::CreateDirectory($dir)
# Notepad++ starts from its default settings.
$copy=Join-Path $dir 'npp'
if(!(Test-Path $copy)){Copy-Item (Split-Path $npp) $copy -Recurse;Remove-Item "$copy\config.xml","$copy\session.xml" -ErrorAction SilentlyContinue}
$npp=Join-Path $copy 'notepad++.exe'
# Every file has its own length, so a check can tell the tabs apart.
function New-Code($path,$lines,$n){
 $s=[Text.StringBuilder]::new("// needle$n`n")
 for($i=0;$i -lt $lines;$i++){[void]$s.Append("function item$i(value, index) { // step $i`n    const total = value * $i + index;`n    return total > 100 ? `"large`" : `"small`";`n}`n")}
 [void]$s.Append("// "+('x'*$n)+"`n// needle$n`n");[IO.File]::WriteAllText($path,$s)
}
$files=@();$open=@();$count=0
switch($Case){
 'code'{1..10|ForEach-Object{$f="$dir\file$_.js";New-Code $f 750 $_;$files+=$f}}
 'tabs'{1..100|ForEach-Object{$f="$dir\f$_.js";New-Code $f 150 $_;$files+=$f}}
 'folder'{
  $count=10000;$open=@("$work\folder10000");[void][IO.Directory]::CreateDirectory($open[0])
  for($i=0;$i -lt $count;$i++){$f="$($open[0])\record-$i.txt";if(![IO.File]::Exists($f)){[IO.File]::WriteAllText($f,"Record $i")}}
 }
 {$_ -in 'large','paged'}{
  $mb=if($Case -eq 'large'){256}else{1024};$f="$dir\$mb.txt";$files=@($f)
  if(!(Test-Path $f) -or (Get-Item $f).Length -lt $mb*1MB){
   $chunk=[Text.Encoding]::ASCII.GetBytes((('a'*125+"`r`n"+'x')*8192));$n=[Text.Encoding]::ASCII.GetBytes("needle1`r`n")
   $o=[IO.File]::Create($f);try{$o.Write($n,0,9);for($i=0;$i -lt $mb;$i++){$o.Write($chunk,0,$chunk.Length)};$o.Write($n,0,9)}finally{$o.Dispose()}
  }
 }
}
$sizes=@($files|ForEach-Object{(Get-Item $_).Length})
function Get-Editor {[Probe]::Children($h,'Scintilla')[0]}
# Wait until the program has stopped working.
function Wait-Quiet {
 $calm=0;foreach($i in 1..240){
  $p.Refresh();$a=$p.TotalProcessorTime.TotalMilliseconds;Start-Sleep -Milliseconds 250;$p.Refresh()
  if($p.TotalProcessorTime.TotalMilliseconds-$a -lt 20){$calm++}else{$calm=0};if($calm -ge 4){return}
 }
 throw 'The program never settled'
}
function Test-Step($ok,$what){if(!$ok){throw "$app failed: $what"}}
function Measure-Peak([scriptblock]$step){[Mem]::Watch($p);try{. $step}finally{$script:top=[Mem]::Peak()};[math]::Round($top,1)}
$rows=@()
foreach($r in 0..$Rounds){
 foreach($exe in $(if($r%2){$swift,$npp}else{$npp,$swift})){
  $sp=$exe -eq $swift
  # Only SwiftPad can open a huge file one page at a time.
  if($Case -eq 'paged' -and !$sp){continue}
  $app=if($sp){'SwiftPad'}else{'Notepad++'}
  $a=@($(if(!$sp){'-multiInst','-nosession'}elseif($Case -eq 'large'){'--full'}))
  if($count -and !$sp){$a+='-openFoldersAsWorkspace'}
  # Short names keep a hundred files within the command line limit.
  $a+=$files|ForEach-Object{Split-Path $_ -Leaf};$a+=$open|ForEach-Object{"`"$_`""}
  $start=@{FilePath=$exe;WorkingDirectory=$dir;PassThru=$true};if($a){$start.ArgumentList=$a}
  $p=Start-Process @start
  try{
   $h=[Probe]::Opened($p.Id);Wait-Quiet;$e=Get-Editor
   if($count){Test-Step (@([Probe]::Children($h,$(if($sp){'ListBox'}else{'SysTreeView32'}))|Where-Object{[Probe]::S($_,$(if($sp){395}else{4357})) -ge $count+1}).Count) 'list the folder'}
   [Mem]::Focus($e);Start-Sleep 3
   $idle=[Mem]::Now($p)
   $p.Refresh();$cpu=$p.TotalProcessorTime.TotalMilliseconds;Start-Sleep 10;$p.Refresh();$cpu=($p.TotalProcessorTime.TotalMilliseconds-$cpu)/10
   $v=[ordered]@{Case=$Case;App=$app;Round=$r;IdleMiB=[math]::Round($idle[0],1);IdleCommitMiB=[math]::Round($idle[1],1);IdleCpuMsPerS=[math]::Round($cpu,2)}
   if($Case -ne 'paged'){
    # Visit every tab before editing, while the lengths still match the files.
    $v.TabsMiB=if($files.Count -gt 1){Measure-Peak {
     $seen=@{};foreach($f in $files){$seen[[Probe]::S((Get-Editor),2006)]=1;[void][Probe]::SendMessage($h,273,[IntPtr]$(if($sp){9}else{44095}),[IntPtr]::Zero);Start-Sleep -Milliseconds 40}
     Test-Step (@($sizes|Where-Object{!$seen[[long]$_]}).Count -eq 0) "show all $($files.Count) tabs"
    }}
    $e=Get-Editor;[Mem]::Focus($e);$n=[Probe]::S($e,2006);$long=$n -gt 100
    $v.TypeMiB=Measure-Peak {
     [void][Probe]::S($e,2025,0)
     foreach($line in 1..40){foreach($c in 'let total = first + second * 3; // more text here.'.ToCharArray()){[void][Probe]::PostMessage($e,258,[int]$c,1)};[void][Probe]::PostMessage($e,2329,0,0);Start-Sleep -Milliseconds 40}
     Wait-Quiet;Test-Step ([Probe]::S($e,2006) -ge $n+1900) 'type 40 lines'
    }
    $v.ScrollMiB=if($long){Measure-Peak {
     $lines=[Probe]::S($e,2154);foreach($i in 0..150){[void][Probe]::S($e,2613,[int]($lines*$i/150));Start-Sleep -Milliseconds 12};Wait-Quiet
     Test-Step ([Probe]::S($e,2152) -gt $lines*.8) 'scroll to the end'
    }}
    $v.SearchMiB=if($long){Measure-Peak {
     # Select the word in the first line of the file, then look for the next one.
     $row=[Probe]::S($e,2166,[int][Probe]::S($e,2025));$at=-1
     foreach($i in 38..45){$x=[Probe]::S($e,2167,$i);foreach($k in 0,3){if([Probe]::S($e,2007,[int]($x+$k)) -eq 110 -and [Probe]::S($e,2007,[int]($x+$k+1)) -eq 101 -and [Probe]::S($e,2007,[int]($x+$k+2)) -eq 101){$at=[int]($x+$k)}}}
     Test-Step ($at -gt 0) 'reach the first line'
     $to=[int][Probe]::S($e,2267,$at,1);[void][Probe]::S($e,2160,$at,$to)
     [void][Probe]::SendMessage($h,273,[IntPtr]$(if($sp){336}else{43014}),[IntPtr]::Zero);Wait-Quiet
     Test-Step ([Probe]::S($e,2008) -gt [Probe]::S($e,2006)-40) 'find the word in the last line'
    }}
    $v.UseMiB=($v.TabsMiB,$v.TypeMiB,$v.ScrollMiB,$v.SearchMiB|Measure-Object -Maximum).Maximum
    Start-Sleep 5;$v.RestMiB=[math]::Round([Mem]::Now($p)[0],1)
    # An untitled tab stays open unless it's empty.
    if(!$long){[void][Probe]::S($e,2004)}
    # Mark the typed text as saved, so closing doesn't ask about it.
    [void][Probe]::S($e,2014);[void][Probe]::PostMessage($h,273,$(if($sp){303}else{41004}),0)
    Start-Sleep 1;Wait-Quiet;Start-Sleep 3
    Test-Step ([Probe]::S((Get-Editor),2006) -eq 0) 'close every file'
    $v.ClosedMiB=[math]::Round([Mem]::Now($p)[0],1)
   }
   $row=[pscustomobject]$v;$row|ConvertTo-Json -Compress
   # The first round only warms up the disk cache.
   if($r){$rows+=$row}
  }finally{if(!$p.HasExited){$p.Kill();$p.WaitForExit()}}
 }
}
$rows|Select-Object Case,App,Round,IdleMiB,IdleCommitMiB,IdleCpuMsPerS,TabsMiB,TypeMiB,ScrollMiB,SearchMiB,UseMiB,RestMiB,ClosedMiB|Export-Csv "$root\target\memory-$Case.csv" -NoTypeInformation
