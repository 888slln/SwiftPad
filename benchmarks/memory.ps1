# Measure memory and processor use while idle, in use and after closing files.
# Everything: .\benchmarks\memory.ps1
# One case:   .\benchmarks\memory.ps1 -Case tabs
# One program, keeping the saved results of the others: .\benchmarks\memory.ps1 -Only Notepad
param([ValidateSet('empty','one','code','tabs','large','log','utf16','folder','paged')][string]$Case,[int]$Rounds=5,[ValidateSet('SwiftPad','Notepad++','Notepad')][string]$Only)
$cases='empty','one','code','tabs','large','log','utf16','folder','paged'
# Windows Notepad opens one file per window and has no folder view.
$single='empty','one','log','utf16','large'
if(!$Case){
 if($Only -eq 'Notepad'){$cases=$single}
 # Each case has its own processes, so they can run side by side.
 & "$PSScriptRoot\..\tests\run.ps1" -Exe dist/SwiftPad/SwiftPad.exe -Seconds 1800 -Tests ($cases|ForEach-Object{"benchmarks\memory.ps1 -Case $_ -Rounds $Rounds$(if($Only){" -Only $Only"})"})
 if($LASTEXITCODE){exit 1}
 $file="$PSScriptRoot\results\memory.csv"
 $rows=@(if($Only){Import-Csv $file|Where-Object App -ne $Only})
 $rows+=$cases|ForEach-Object{Import-Csv "$PSScriptRoot\..\target\memory-$_$Only.csv"}
 $rows|Export-Csv $file -NoTypeInformation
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
 [DllImport("kernel32.dll",SetLastError=true)]static extern bool QueryProcessCycleTime(IntPtr p,out ulong n);
 // Processor time in ms. The usual counter only moves in steps of 16 ms.
 static double mhz=Convert.ToDouble(Microsoft.Win32.Registry.GetValue(@"HKEY_LOCAL_MACHINE\HARDWARE\DESCRIPTION\System\CentralProcessor\0","~MHz",0));
 public static double Busy(Process p){ulong n;if(!QueryProcessCycleTime(p.Handle,out n))throw new System.ComponentModel.Win32Exception();return n/mhz/1000;}
 static double peak;static bool on;static Thread t;
 public static void Watch(Process p){peak=0;on=true;t=new Thread(()=>{while(on){try{peak=Math.Max(peak,Now(p)[0]);}catch{}Thread.Sleep(15);}});t.Start();}
 public static double Peak(){on=false;t.Join();return peak;}
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr FindWindowEx(IntPtr p,IntPtr a,string c,string t);
 [DllImport("user32.dll")]static extern uint GetWindowThreadProcessId(IntPtr h,out uint id);
 [DllImport("user32.dll")]static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")]public static extern int GetDlgCtrlID(IntPtr h);
 // A standard dialog that belongs to this program.
 public static IntPtr Dialog(int pid){IntPtr h=IntPtr.Zero;while((h=FindWindowEx(IntPtr.Zero,h,"#32770",null))!=IntPtr.Zero){uint id;GetWindowThreadProcessId(h,out id);if(id==pid&&IsWindowVisible(h))return h;}return h;}
 public static void Focus(IntPtr h){uint a=GetCurrentThreadId(),b=GetWindowThreadProcessId(h,IntPtr.Zero);AttachThreadInput(a,b,true);SetFocus(h);AttachThreadInput(a,b,false);}
}
'@
$dir=Join-Path $work "memory-$Case"
[void][IO.Directory]::CreateDirectory($dir)
# Notepad++ starts from its default settings.
$copy=Join-Path $dir 'npp'
if(!(Test-Path $copy)){Copy-Item (Split-Path $npp) $copy -Recurse;Remove-Item "$copy\config.xml","$copy\session.xml" -ErrorAction SilentlyContinue}
$npp=Join-Path $copy 'notepad++.exe'
# The classic Notepad, from a renamed copy. The original name opens the newer app,
# which brings back the tabs someone left open, so it can't be tested safely.
$classic="$work\classic\classic-notepad.exe"
if(!(Test-Path $classic)){
 [void][IO.Directory]::CreateDirectory((Split-Path $classic))
 Get-ChildItem "$env:SystemRoot\System32\*-*\notepad.exe.mui"|ForEach-Object{$d="$work\classic\$($_.Directory.Name)";[void][IO.Directory]::CreateDirectory($d);Copy-Item $_ "$d\classic-notepad.exe.mui" -Force}
 Copy-Item "$env:SystemRoot\System32\notepad.exe" $classic -Force
}
# Every file has its own length, so a check can tell the tabs apart.
function New-Code($path,$lines,$n){
 $s=[Text.StringBuilder]::new("// needle$n`n")
 for($i=0;$i -lt $lines;$i++){[void]$s.Append("function item$i(value, index) { // step $i`n    const total = value * $i + index;`n    return total > 100 ? `"large`" : `"small`";`n}`n")}
 [void]$s.Append("// "+('x'*$n)+"`n// needle$n`n");[IO.File]::WriteAllText($path,$s)
}
$files=@();$open=@();$count=0
switch($Case){
 'one'{$f="$dir\one.js";if(!(Test-Path $f)){New-Code $f 750 1};$files+=$f}
 'code'{1..10|ForEach-Object{$f="$dir\file$_.js";New-Code $f 750 $_;$files+=$f}}
 'tabs'{1..100|ForEach-Object{$f="$dir\f$_.js";New-Code $f 150 $_;$files+=$f}}
 'folder'{
  $count=10000;$open=@("$work\folder10000");[void][IO.Directory]::CreateDirectory($open[0])
  for($i=0;$i -lt $count;$i++){$f="$($open[0])\record-$i.txt";if(![IO.File]::Exists($f)){[IO.File]::WriteAllText($f,"Record $i")}}
 }
 'log'{
  # Saving changes the file, so each run opens its own copy.
  $f="$dir\master.log";$files=@("$dir\server.log")
  if(!(Test-Path $f)){
   $s=[Text.StringBuilder]::new("needle1`n");for($i=0;$i -lt 20000;$i++){[void]$s.Append("2026-01-01 12:00:00 INFO request $i done in $($i%97) ms`n")}
   $chunk=[Text.Encoding]::ASCII.GetBytes($s.ToString(8,$s.Length-8));$n=[Text.Encoding]::ASCII.GetBytes("needle1`n")
   $o=[IO.File]::Create($f);try{$o.Write($n,0,8);while($o.Length -lt 64MB){$o.Write($chunk,0,$chunk.Length)};$o.Write($n,0,8)}finally{$o.Dispose()}
  }
  Copy-Item $f $files[0] -Force
 }
 'utf16'{
  $f="$dir\wide.txt";$files=@($f)
  if(!(Test-Path $f)){
   $chunk=("Name: Zo$([char]0xeb), city: $([char]0x6771)$([char]0x4eac), note: "+('a'*90)+"`r`n")*8192
   $o=[IO.StreamWriter]::new($f,$false,[Text.Encoding]::Unicode);try{$o.Write("needle1`r`n");while($o.BaseStream.Length -lt 120MB){$o.Write($chunk)};$o.Write("needle1`r`n")}finally{$o.Dispose()}
  }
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
# Notepad++ checks the whole text for word suggestions on every key press, which
# takes over a minute in files this long, so type less there.
$typed=if($Case -in 'log','utf16'){2}else{40}
# The steps for Windows Notepad, which has a standard Windows text box.
function Measure-Classic {
 $app='Notepad';$start=@{FilePath=$classic;WorkingDirectory=$dir;PassThru=$true}
 if($files){$start.ArgumentList="`"$($files[0])`""}
 $p=Start-Process @start;[Mem]::Watch($p)
 try{
  try{$h=[Probe]::Opened($p.Id);Wait-Quiet}finally{$load=[Mem]::Peak()}
  $e=[Probe]::Children($h,'Edit')[0];$n=[Probe]::S($e,14);$long=$n -gt 100
  Test-Step ($n -ge $(if($Case -eq 'utf16'){60MB}elseif($files){$sizes[0]}else{0})) 'open the whole file'
  [Mem]::Focus($e);Start-Sleep 3;$idle=[Mem]::Now($p)
  $cpu=[Mem]::Busy($p);Start-Sleep 10;$cpu=([Mem]::Busy($p)-$cpu)/10
  $v=[ordered]@{Case=$Case;App=$app;Round=$r;OpenMiB=[math]::Round($load,1);IdleMiB=[math]::Round($idle[0],1);IdleCommitMiB=[math]::Round($idle[1],1);IdleCpuMsPerS=[math]::Round($cpu,2)}
  # It moves the whole text on every key press, which is slow in a 256 MiB file.
  $typed=if($n -gt 1MB){2}else{40}
  $v.TypeMiB=Measure-Peak {
   [void][Probe]::S($e,0xB1,0,0)
   foreach($line in 1..$typed){foreach($c in "let total = first + second * 3; // more text here.`r".ToCharArray()){[void][Probe]::PostMessage($e,258,[int]$c,1)};Start-Sleep -Milliseconds 40}
   Wait-Quiet;Test-Step ([Probe]::S($e,14) -ge $n+$typed*48) "type $typed lines"
  }
  if($long){
   $lines=[Probe]::S($e,0xBA)
   $v.ScrollMiB=Measure-Peak {
    foreach($i in 0..150){[void][Probe]::S($e,0xB6,0,[int]($lines*$i/150)-[int][Probe]::S($e,0xCE));Start-Sleep -Milliseconds 12};Wait-Quiet
    Test-Step ([Probe]::S($e,0xCE) -gt $lines*.8) 'scroll to the end'
   }
   $v.SearchMiB=Measure-Peak {
    # Find the word in the first line of the file, then the next one.
    [void][Probe]::S($e,0xB1,0,0);[void][Probe]::S($e,0xB7);Test-Step ([Probe]::S($e,0xCE) -eq 0) 'go back to the top'
    [void][Probe]::PostMessage($h,273,21,0);$box=0
    foreach($i in 1..100){Start-Sleep -Milliseconds 50;$box=[Mem]::Dialog($p.Id);if($box -ne 0){break}}
    Test-Step ($box -ne 0) 'open Find'
    [void][Probe]::SetWindowText([Probe]::Children($box,'Edit')[0],'needle1')
    # It remembers the last direction, so choose Down.
    $down=[Probe]::Children($box,'Button')|Where-Object{[Mem]::GetDlgCtrlID($_) -eq 1057}
    [void][Probe]::S($down,0xF5);Test-Step ([Probe]::S($down,0xF0) -eq 1) 'search down';Start-Sleep -Milliseconds 200
    foreach($i in 1,2){[void][Probe]::PostMessage($box,273,1,0);Start-Sleep -Milliseconds 300;Wait-Quiet}
    Test-Step ([Probe]::S($e,0xCE) -gt $lines*.8) 'find the word in the last line'
    [void][Probe]::PostMessage($box,273,2,0)
   }
  }
  if($Case -eq 'log'){
   $v.SaveMiB=Measure-Peak {[void][Probe]::PostMessage($h,273,3,0);Start-Sleep 1;Wait-Quiet;Test-Step ([Probe]::S($e,0xB8) -eq 0 -and (Get-Item $files[0]).Length -ge $sizes[0]+90) 'save the file'}
  }
  $v.UseMiB=($v.TypeMiB,$v.ScrollMiB,$v.SearchMiB,$v.SaveMiB|Measure-Object -Maximum).Maximum
  Start-Sleep 5;$v.RestMiB=[math]::Round([Mem]::Now($p)[0],1)
  # Mark the text as saved, then choose New.
  [void][Probe]::S($e,0xB9,0);[void][Probe]::PostMessage($h,273,1,0);Start-Sleep 1;Wait-Quiet;Start-Sleep 3
  Test-Step ([Probe]::S($e,14) -eq 0) 'close the file'
  $v.ClosedMiB=[math]::Round([Mem]::Now($p)[0],1)
  [pscustomobject]$v
 }finally{if(!$p.HasExited){$p.Kill();$p.WaitForExit()}}
}
$rows=@()
foreach($r in 0..$Rounds){
 $order=$(if($r%2){$swift,$npp,$classic}else{$classic,$npp,$swift})
 foreach($exe in $order){
  if($Only -and $Only -ne $(if($exe -eq $swift){'SwiftPad'}elseif($exe -eq $npp){'Notepad++'}else{'Notepad'})){continue}
  if($exe -eq $classic){
   if($Case -notin $single){continue}
   if($Case -eq 'log'){Copy-Item $f $files[0] -Force}
   $row=Measure-Classic;$row|ConvertTo-Json -Compress;if($r){$rows+=$row}
   continue
  }
  $sp=$exe -eq $swift
  # Only SwiftPad can open a huge file one page at a time.
  if($Case -eq 'paged' -and !$sp){continue}
  $app=if($sp){'SwiftPad'}else{'Notepad++'}
  $a=@($(if(!$sp){'-multiInst','-nosession'}elseif($Case -eq 'large'){'--full'}))
  if($count -and !$sp){$a+='-openFoldersAsWorkspace'}
  # Short names keep a hundred files within the command line limit.
  $a+=$files|ForEach-Object{Split-Path $_ -Leaf};$a+=$open|ForEach-Object{"`"$_`""}
  $start=@{FilePath=$exe;WorkingDirectory=$dir;PassThru=$true};if($a){$start.ArgumentList=$a}
  if($Case -eq 'log'){Copy-Item $f $files[0] -Force}
  $p=Start-Process @start;[Mem]::Watch($p)
  try{
   try{$h=[Probe]::Opened($p.Id);Wait-Quiet}finally{$load=[Mem]::Peak()}
   $e=Get-Editor;if($Case -eq 'log'){Test-Step ([Probe]::S($e,2006) -eq $sizes[0]) 'open the whole file'}
   if($count){Test-Step (@([Probe]::Children($h,$(if($sp){'ListBox'}else{'SysTreeView32'}))|Where-Object{[Probe]::S($_,$(if($sp){395}else{4357})) -ge $count+1}).Count) 'list the folder'}
   [Mem]::Focus($e);Start-Sleep 3
   $idle=[Mem]::Now($p)
   $cpu=[Mem]::Busy($p);Start-Sleep 10;$cpu=([Mem]::Busy($p)-$cpu)/10
   $v=[ordered]@{Case=$Case;App=$app;Round=$r;OpenMiB=[math]::Round($load,1);IdleMiB=[math]::Round($idle[0],1);IdleCommitMiB=[math]::Round($idle[1],1);IdleCpuMsPerS=[math]::Round($cpu,2)}
   if($Case -ne 'paged'){
    # Visit every tab before editing, while the lengths still match the files.
    $v.TabsMiB=if($files.Count -gt 1){Measure-Peak {
     $seen=@{};foreach($f in $files){$seen[[Probe]::S((Get-Editor),2006)]=1;[void][Probe]::SendMessage($h,273,[IntPtr]$(if($sp){9}else{44095}),[IntPtr]::Zero);Start-Sleep -Milliseconds 40}
     Test-Step (@($sizes|Where-Object{!$seen[[long]$_]}).Count -eq 0) "show all $($files.Count) tabs"
    }}
    $e=Get-Editor;[Mem]::Focus($e);$n=[Probe]::S($e,2006);$long=$n -gt 100
    $v.TypeMiB=Measure-Peak {
     [void][Probe]::S($e,2025,0)
     foreach($line in 1..$typed){foreach($c in 'let total = first + second * 3; // more text here.'.ToCharArray()){[void][Probe]::PostMessage($e,258,[int]$c,1)};[void][Probe]::PostMessage($e,2329,0,0);Start-Sleep -Milliseconds 40}
     Wait-Quiet;Test-Step ([Probe]::S($e,2006) -ge $n+$typed*48-20) "type $typed lines"
    }
    $v.ScrollMiB=if($long){Measure-Peak {
     $lines=[Probe]::S($e,2154);foreach($i in 0..150){[void][Probe]::S($e,2613,[int]($lines*$i/150));Start-Sleep -Milliseconds 12};Wait-Quiet
     Test-Step ([Probe]::S($e,2152) -gt $lines*.8) 'scroll to the end'
    }}
    $v.SearchMiB=if($long){Measure-Peak {
     # Select the word in the first line of the file, then look for the next one.
     $row=[Probe]::S($e,2166,[int][Probe]::S($e,2025));$at=-1
     foreach($i in ($typed-2)..($typed+5)){$x=[Probe]::S($e,2167,$i);foreach($k in 0,3){if([Probe]::S($e,2007,[int]($x+$k)) -eq 110 -and [Probe]::S($e,2007,[int]($x+$k+1)) -eq 101 -and [Probe]::S($e,2007,[int]($x+$k+2)) -eq 101){$at=[int]($x+$k)}}}
     Test-Step ($at -gt 0) 'reach the first line'
     $to=[int][Probe]::S($e,2267,$at,1);[void][Probe]::S($e,2160,$at,$to)
     [void][Probe]::SendMessage($h,273,[IntPtr]$(if($sp){336}else{43014}),[IntPtr]::Zero);Wait-Quiet
     Test-Step ([Probe]::S($e,2008) -gt [Probe]::S($e,2006)-40) 'find the word in the last line'
    }}
    if($Case -eq 'log'){
     $v.SaveMiB=Measure-Peak {[void][Probe]::PostMessage($h,273,$(if($sp){4}else{41006}),0);Start-Sleep 1;Wait-Quiet;Test-Step ([Probe]::S($e,2159) -eq 0 -and (Get-Item $files[0]).Length -eq [Probe]::S($e,2006)) 'save the file'}
     $whole=[Probe]::S($e,2006)
     $v.DoubleMiB=Measure-Peak {[void][Probe]::S($e,2013);[void][Probe]::S($e,2469);Wait-Quiet;Test-Step ([Probe]::S($e,2006) -eq 2*$whole) 'double the text'}
     $v.UndoMiB=Measure-Peak {[void][Probe]::S($e,2176);Wait-Quiet;Test-Step ([Probe]::S($e,2006) -eq $whole) 'undo it'}
    }
    $v.UseMiB=($v.TabsMiB,$v.TypeMiB,$v.ScrollMiB,$v.SearchMiB,$v.SaveMiB|Measure-Object -Maximum).Maximum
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
$rows|Select-Object Case,App,Round,OpenMiB,IdleMiB,IdleCommitMiB,IdleCpuMsPerS,TabsMiB,TypeMiB,ScrollMiB,SearchMiB,SaveMiB,DoubleMiB,UndoMiB,UseMiB,RestMiB,ClosedMiB|Export-Csv "$root\target\memory-$Case$Only.csv" -NoTypeInformation
