. "$PSScriptRoot\probe.ps1"
function Assert-Editor($ok,$description){if(!$ok){throw $description};"PASS $description"}
function Send-Action($id){
 [void][Probe]::PostMessage($h,273,$id,0)
 Start-Sleep -Milliseconds 130
}
$testRoot=Join-Path $work 'search'
[void][IO.Directory]::CreateDirectory("$testRoot\deep")
[IO.File]::WriteAllText("$testRoot\deep\needle.txt","here is a swiftpad hit")
$path="$work\macro.txt"
[IO.File]::WriteAllText($path,"ABC")
$p=Start-Process $swift -ArgumentList ('"'+$path+'" "'+$testRoot+'"') -PassThru
try{
 Start-Sleep -Milliseconds 750
 $h=[Probe]::Opened($p.Id)
 $e=[Probe]::Children($h,'Scintilla')[0]
 Send-Action 51
 [void][Probe]::PostMessage($e,258,90,1)
 Start-Sleep -Milliseconds 100
 Send-Action 51
 Assert-Editor ([Probe]::S($e,2006) -eq 4) "typing while recording"
 Send-Action 52
 Assert-Editor ([Probe]::S($e,2006) -eq 5) 'macro playback'
 Send-Action 53
 Assert-Editor ([Probe]::S($e,2006) -eq 15) 'repeat macro ten times'
 Send-Action 2176
 Assert-Editor ([Probe]::S($e,2006) -eq 5) 'single undo group'
 Save-File $path {Send-Action 4}
 Assert-Editor ([IO.File]::ReadAllText($path) -eq 'ZZABC') 'save from Scintilla buffer'
 Send-Action 48
 [void][Probe]::SetWindowText([Probe]::Children($h,'Edit')[0],'swiftpad hit')
 Send-Action 61
 Start-Sleep -Milliseconds 250
 $list=[Probe]::Children($h,"ListBox")[0]
 Assert-Editor ([Probe]::S($list,395) -eq 2) "recursive search"
 [void][Probe]::S($list,390,0)
 Send-Action 131122
 $e=[Probe]::Children($h,'Scintilla')[0]
 Assert-Editor ([Probe]::S($e,2143) -eq 10 -and [Probe]::S($e,2145) -eq 22) 'open and select match'
 Send-Action 49
 Assert-Editor ([Probe]::Children($h,'Scintilla').Count -eq 2) 'split tabs'
 Send-Action 49
 Assert-Editor ([Probe]::Children($h,'Scintilla').Count -eq 1) 'unsplit'
 Assert-Editor ([Probe]::PostMessage([Probe]::Window($p.Id),16,0,0) -and $p.WaitForExit(10000)) 'clean exit'
}finally{if(!$p.HasExited){$p.Kill()}}
$path="$work\editpage.txt"
$f=[IO.File]::Create($path)
$f.SetLength(129MB+9)
$f.Position=129MB-1
$f.Write([Text.Encoding]::ASCII.GetBytes("!123456789"))
$f.Dispose()
$p=Start-Process $swift -ArgumentList ('"'+$path+'"') -PassThru
try{
 Start-Sleep -Milliseconds 650
 $h=[Probe]::Opened($p.Id)
 $e=[Probe]::Children($h,'Scintilla')[0]
 Send-Action 40
 Send-Action 45
 Assert-Editor ([Probe]::S($e,2140) -eq 0) "unlock UTF-8 page"
 [void][Probe]::PostMessage($e,258,90,1)
 Start-Sleep -Milliseconds 130
 Save-File $path {Send-Action 4}
 $f=[IO.File]::OpenRead($path)
 $f.Position=129MB-1
 $b=[byte[]]::new(11)
 [void]$f.Read($b,0,11);$f.Dispose()
 Assert-Editor ([Text.Encoding]::ASCII.GetString($b) -eq '!Z123456789') 'page write preserves adjacent bytes'
 Assert-Editor ([Probe]::PostMessage([Probe]::Window($p.Id),16,0,0) -and $p.WaitForExit(10000)) 'page reloaded cleanly'
}finally{if(!$p.HasExited){$p.Kill()}}
$path="$work\lines.txt"
$r=[Random]::new(17)
$b=[Text.StringBuilder]::new()
foreach($i in 1..15000){[void]$b.Append(('é'*$r.Next(0,180))+"🙂"+@("`r`n","`r","`n")[$i%3])}
[IO.File]::WriteAllText($path,$b.ToString())
$p=Start-Process $swift -ArgumentList ('"'+$path+'"') -PassThru
try{
 Start-Sleep -Milliseconds 700
 $h=[Probe]::Opened($p.Id);$e=[Probe]::Children($h,'Scintilla')[0]
 Assert-Editor ([Probe]::S($e,2154) -eq 15001) "mixed CRLF, CR, LF with Unicode"
 Assert-Editor ([Probe]::PostMessage([Probe]::Window($p.Id),16,0,0) -and $p.WaitForExit(10000)) 'line test clean exit'
}finally{if(!$p.HasExited){$p.Kill()}}

