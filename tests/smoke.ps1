. "$PSScriptRoot\probe.ps1"
$path="$work\edit.txt"
[IO.File]::WriteAllText($path,"alpha beta")
$p=Start-Process $swift -ArgumentList ('"'+$path+'" src') -PassThru
try{
 Start-Sleep -Milliseconds 600
 $h=[Probe]::Opened($p.Id)
 $e=[Probe]::Children($h,'Scintilla')[0]
 Assert-Editor ([Probe]::S($e,2006) -eq 10) "file opened"
 Send-Command 11
 $inputs=Get-Fields
 [void][Probe]::SetWindowText($inputs[0],'beta')
 [void][Probe]::SetWindowText($inputs[1],'gamma')
 Send-Command 61
 Assert-Editor ([Probe]::S($e,2143) -eq 6 -and [Probe]::S($e,2145) -eq 10) 'finds the exact match'
 Send-Command 62
 Assert-Editor ([Probe]::S($e,2006) -eq 11) 'replaces it'
 Send-Command 2176
 Assert-Editor ([Probe]::S($e,2006) -eq 10) 'undo'
 Send-Command 2011
 Save-File $path {Send-Command 4}
 Assert-Editor ([IO.File]::ReadAllText($path) -eq 'alpha gamma') 'redo and save'
 Send-Command 1
 Assert-Editor ([Probe]::S([Probe]::Children($h,'Scintilla')[0],2006) -eq 0) 'new tab'
 Send-Command 7
 Assert-Editor ([Probe]::Children($h,'Scintilla')[0] -eq $e) 'close tab'
 Send-Command 15
 Send-Command 67
 Send-Command 42
 [void][Probe]::SetWindowText(@(Get-Fields)[0],"io.rs")
 Start-Sleep -Milliseconds 180
 $list=[Probe]::Children($h,"ListBox")[0]
 Assert-Editor ([Probe]::S($list,395) -eq 1) "filter folder"
 Send-Command 61
 $size=(Get-Item src/io.rs).Length
 foreach($i in 1..40){if([Probe]::S([Probe]::Children($h,"Scintilla")[0],2006) -eq $size){break};Start-Sleep -Milliseconds 50}
 Assert-Editor ([Probe]::S([Probe]::Children($h,"Scintilla")[0],2006) -eq $size) "open filtered file"
 Send-Command 43
 Start-Sleep -Milliseconds 150
 Assert-Editor ([Probe]::S($list,395) -eq ((Get-ChildItem src).Count+1)) "refresh directory"
 Assert-Editor ([Probe]::PostMessage([Probe]::Window($p.Id),16,0,0) -and $p.WaitForExit(10000)) 'clean exit'
}finally{if(!$p.HasExited){$p.Kill()}}
[Probe]::Run($swift,('"'+$path+'"'),11,0)
if(Test-Path "$work\256.txt"){[Probe]::Run($swift,('--full "'+$work+'\256.txt"'),256MB,0)}


$path=Join-Path $work "page.txt"
$f=[IO.File]::Create($path);$f.SetLength(129MB+19);$f.Dispose()
$before=(Get-Item $path).LastWriteTimeUtc
$p=Start-Process $swift -ArgumentList ('"'+$path+'"') -PassThru
try{
 Start-Sleep -Milliseconds 550
 $h=[Probe]::Opened($p.Id);$e=[Probe]::Children($h,'Scintilla')[0]
 Assert-Editor ([Probe]::S($e,2140) -eq 1 -and [Probe]::S($e,2006) -eq 1MB) "read-only initial page"
 Send-Command 40
 Assert-Editor ([Probe]::S($e,2006) -eq 19) 'last partial page'
 Send-Command 16
 Assert-Editor ([Probe]::S($e,2006) -eq 1MB) 'previous page'
 Assert-Editor ([Probe]::PostMessage([Probe]::Window($p.Id),16,0,0) -and $p.WaitForExit(10000) -and (Get-Item $path).LastWriteTimeUtc -eq $before) 'viewer closed without writing file'
}finally{if(!$p.HasExited){$p.Kill()}}
