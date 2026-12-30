# Time everyday jobs in a 64 MiB log and a folder of 10,000 files, and compare them
# with Notepad++. The script checks the result of every job except the count, which
# neither program lets others read. The replacement after it finds the same matches.
# Run .\benchmarks\benchmark.ps1 and .\benchmarks\memory.ps1 first. They make the files.
param([ValidateSet('log','folder')][string[]]$Case=('log','folder'),[int]$Rounds=5,[string]$Out='benchmarks/results/editing.csv')
. "$PSScriptRoot\common.ps1"
Add-Type @'
using System;using System.Diagnostics;using System.Runtime.InteropServices;using System.Text;using System.Threading;
public class Job{
 [DllImport("user32.dll")]static extern bool PostMessage(IntPtr h,int m,IntPtr a,IntPtr b);
 [DllImport("user32.dll")]static extern IntPtr SendMessage(IntPtr h,int m,IntPtr a,IntPtr b);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr FindWindowEx(IntPtr p,IntPtr a,string c,string t);
 [DllImport("user32.dll")]static extern uint GetWindowThreadProcessId(IntPtr h,out uint id);
 [DllImport("user32.dll")]static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")]static extern int GetDlgCtrlID(IntPtr h);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern int GetWindowText(IntPtr h,StringBuilder s,int n);
 public static string Text(IntPtr h){var s=new StringBuilder(200);GetWindowText(h,s,200);return s.ToString();}
 public static IntPtr Dialog(int pid){IntPtr h=IntPtr.Zero;while((h=FindWindowEx(IntPtr.Zero,h,"#32770",null))!=IntPtr.Zero){uint id;GetWindowThreadProcessId(h,out id);if(id==pid&&IsWindowVisible(h))return h;}return h;}
 static int n=100000;
 // SwiftPad takes commands from its queue. The editor gets a number after the
 // command, and has it as soon as the command is done.
 public static void Queue(IntPtr h,IntPtr e,int id){PostMessage(h,0x8001,(IntPtr)id,IntPtr.Zero);PostMessage(e,2264,(IntPtr)(++n),IntPtr.Zero);var s=Stopwatch.StartNew();while((int)SendMessage(e,2265,IntPtr.Zero,IntPtr.Zero)!=n){if(s.ElapsedMilliseconds>90000)throw new Exception("No answer to "+id);Thread.Sleep(0);}}
 public static void Click(IntPtr box,IntPtr button){SendMessage(box,273,(IntPtr)GetDlgCtrlID(button),button);}
}
'@
$source="$work\memory-log\master.log";$folder="$work\folder10000"
if(!(Test-Path $source) -or !(Test-Path $folder)){throw 'Run benchmark.ps1 and memory.ps1 first. They make the files for this.'}
$npp="$work\editing-npp\notepad++.exe"
if(!(Test-Path $npp)){Copy-Item 'target\npp' (Split-Path $npp) -Recurse;Remove-Item "$(Split-Path $npp)\config.xml","$(Split-Path $npp)\session.xml" -EA 0}
$file="$work\editing-$PID.log"
function Check($ok,$what){if(!$ok){throw "$app didn't finish: $what"}}
function Measure-Job($name,[scriptblock]$do,[scriptblock]$ok){
 $w=[Diagnostics.Stopwatch]::StartNew();. $do;[void][Probe]::S($e,15);$ms=$w.Elapsed.TotalMilliseconds
 Check (. $ok) $name;$script:rows+=[pscustomobject]@{Job=$name;App=$app;Round=$r;Ms=[math]::Round($ms,1)}
}
function Get-Length {[Probe]::S($e,2006)}
# Find a text that is in one of 10,000 files.
function Measure-Folder {
 Reset-Tabs
 $p=Start-Process $exe -ArgumentList $(if($sp){"`"$folder`""}else{'-multiInst','-nosession'}) -PassThru
 try{
  $h=[Probe]::Opened($p.Id);Start-Sleep 1;$e=[Probe]::Children($h,'Scintilla')[0]
  if($sp){
   [Job]::Queue($h,$e,48);$list=[Probe]::Children($h,'ListBox')[0];$field=[Probe]::Children($h,'Edit')[0]
   $find={[Job]::Queue($h,$e,61);foreach($i in 1..60000){if([Probe]::S($list,395) -eq 2){break};[Threading.Thread]::Sleep(1)}}
   $done={[Probe]::S($list,395) -eq 2}
  }else{
   [void][Probe]::S($h,273,43013);$box=[Job]::Dialog($p.Id);Check ($box -ne 0) 'open Find in Files'
   $edits=[Probe]::Children($box,'Edit');$field=$edits[0];[void][Probe]::SetWindowText($edits[-1],$folder)
   $b=[Probe]::Children($box,'Button')|Where-Object{[Job]::Text($_).Replace('&','') -eq 'Find All'}|Select-Object -First 1
   $find={[Job]::Click($box,$b)}
   # The results panel lists the file and the line.
   $done={@([Probe]::Children($h,'Scintilla')|Where-Object{[Probe]::S($_,2154) -ge 3 -and [Probe]::S($_,2006) -gt 40}).Count -gt 0}
  }
  # The first time only gets the files into Windows' cache.
  [void][Probe]::SetWindowText($field,'Record 8888');. $find;Start-Sleep 1
  [void][Probe]::SetWindowText($field,'Record 9999')
  Measure-Job 'Search 10,000 files' $find $done
 }finally{if(!$p.HasExited){$p.Kill();$p.WaitForExit()}}
}
$rows=@()
try{foreach($r in 0..$Rounds){foreach($exe in $(if($r%2){$swift,$npp}else{$npp,$swift})){
 $sp=$exe -eq $swift;$app=if($sp){'SwiftPad'}else{'Notepad++'}
 if($Case -contains 'folder'){Measure-Folder}
 if($Case -notcontains 'log'){continue}
 Copy-Item $source $file -Force;Reset-Tabs
 $p=Start-Process $exe -ArgumentList $(if($sp){'--full',"`"$file`""}else{'-multiInst','-nosession',"`"$file`""}) -PassThru
 try{
  $h=[Probe]::Opened($p.Id);$e=0
  foreach($i in 1..200){$e=[Probe]::Children($h,'Scintilla')|Where-Object{[Probe]::S($_,2006) -gt 60MB}|Select-Object -First 1;if($e){break};Start-Sleep -Milliseconds 50}
  Start-Sleep 2;$size=Get-Length;$lines=[Probe]::S($e,2154)
  if($sp){
   $fields={[Probe]::Children($h,'Edit')};[Job]::Queue($h,$e,11)
   $press=@{Count=333;Next=20;Replace=63};$run={param($what)[Job]::Queue($h,$e,$press[$what])}
   $undo={[Job]::Queue($h,$e,2176)};$dos={[Job]::Queue($h,$e,31)};$save={[Job]::Queue($h,$e,4)}
  }else{
   # Count is on the Find page, and the rest on the Replace page.
   $page={param($id)[void][Probe]::S($h,273,$id);$script:box=[Job]::Dialog($p.Id);Check ($box -ne 0) 'open Find'}
   & $page 43001
   $fields={[Probe]::Children($box,'Edit')}
   $names=@{Count='Coun&t';Next='Find Next';Replace='Replace &All'}
   $run={param($what)$b=[Probe]::Children($box,'Button')|Where-Object{[Job]::Text($_).Replace('&','') -eq $names[$what].Replace('&','')}|Select-Object -First 1;if(!$b){throw "No button for $what`: $([Probe]::Children($box,'Button')|ForEach-Object{[Job]::Text($_)})"};[Job]::Click($box,$b)}
   $undo={[void][Probe]::S($h,273,42003)};$dos={[void][Probe]::S($h,273,45001)};$save={[void][Probe]::S($h,273,41006)}
  }
  Start-Sleep -Milliseconds 300
   [void][Probe]::SetWindowText((& $fields)[0],'not in this file')
  [void][Probe]::S($e,2025,0)
  Measure-Job 'Search the whole log' {& $run Next} {[Probe]::S($e,2143) -eq [Probe]::S($e,2145)}
  [void][Probe]::SetWindowText((& $fields)[0],'request')
  Measure-Job 'Count 1.3 million matches' {& $run Count} {$true}
  if(!$sp){& $page 43003}
  $f=& $fields;[void][Probe]::SetWindowText($f[0],'request');[void][Probe]::SetWindowText($f[1],'call')
  [void][Probe]::S($e,2025,0)
  Measure-Job 'Replace 1.3 million matches' {& $run Replace} {$size-(Get-Length) -ge 3*1290000}
  Measure-Job 'Undo the replacement' $undo {(Get-Length) -eq $size}
  $start=[Probe]::S($e,2030)
  if($start -eq 0){if($sp){[Job]::Queue($h,$e,32)}else{[void][Probe]::S($h,273,45002)}};$unix=Get-Length
  Measure-Job 'Change all line endings' $dos {(Get-Length)-$unix -ge 1290000}
  Measure-Job 'Save the log' $save {[Probe]::S($e,2159) -eq 0 -and [math]::Abs((Get-Item $file).Length-(Get-Length)) -lt 4}
 }finally{if(!$p.HasExited){$p.Kill();$p.WaitForExit()}}
 "round $r $app`: "+(($rows|Where-Object{$_.Round -eq $r -and $_.App -eq $app}|ForEach-Object{"$($_.Job) $($_.Ms)"}) -join ', ')
}}}finally{Remove-Item $file -EA 0}
$rows|Where-Object Round -gt 0|Export-Csv $Out
$rows|Where-Object Round -gt 0|Group-Object Job,App|ForEach-Object{$s=@($_.Group.Ms|Sort-Object);"{0,-44}{1,10:n1} ms" -f $_.Name,$s[[int][math]::Floor($s.Count/2)]}
