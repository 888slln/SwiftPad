. "$PSScriptRoot\..\tests\probe.ps1"
$base=(Resolve-Path target/old/SwiftPad/SwiftPad.exe).Path
$lines="$work\lines.txt"
$expected=@()
foreach($exe in $base,$swift){
 $p=Start-Process $exe -ArgumentList ('"'+$lines+'"') -PassThru
 try{
 Start-Sleep -Milliseconds 1500
 $h=[Probe]::Window($p.Id);$e=[Probe]::Children($h,'Scintilla')[0]
 $count=[Probe]::S($e,2154)
 if($count -ne 15001){throw 'Bad line count'}
 for($i=0;$i -lt $count;$i+=17){
 $pos=[Probe]::S($e,2167,$i)
 if($exe -eq $base){$expected+=$pos}elseif($pos -ne $expected[$i/17]){throw "Line $i mismatch"}
 }
 [void][Probe]::PostMessage([Probe]::Window($p.Id),16,0,0);[void]$p.WaitForExit(3000)
 }finally{if(!$p.HasExited){$p.Kill()}}
}
"PASS original and modified control agree on mixed line endings and $($expected.Count) offsets"
$path=Join-Path $work "stream-check.txt"
Copy-Item "$work\32.txt" $path
$f=[IO.File]::OpenWrite($path)
$f.Position=2MB+2;$f.Write([Text.Encoding]::UTF8.GetBytes('🌳'))
$f.Dispose()
$before=(Get-FileHash $path).Hash
$p=Start-Process $swift -ArgumentList ('"'+$path+'"') -PassThru
try{
 Start-Sleep -Milliseconds 1500
 $h=[Probe]::Window($p.Id);$e=[Probe]::Children($h,'Scintilla')[0]
 if(!$e){throw "Missing editor - $($p.MainWindowTitle) $h $($p.HasExited)"};if([Probe]::S($e,2154) -ne 262145){throw 'Incorrect count across chunks'}
 [void][Probe]::PostMessage($h,273,4,0)
 Start-Sleep -Milliseconds 500
 if((Get-FileHash $path).Hash -ne $before){throw 'Save differed'}
 if(![Probe]::PostMessage([Probe]::Window($p.Id),16,0,0) -or !$p.WaitForExit(3000)){throw 'Clean exit failed'}
 'PASS 32 MiB round trip with four-byte character spanning streaming buffers'
}finally{if(!$p.HasExited){$p.Kill()}}

