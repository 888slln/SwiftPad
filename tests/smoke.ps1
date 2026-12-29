. "$PSScriptRoot\probe.ps1"
function Assert-Editor($ok,$description){if(!$ok){throw $description};"PASS $description"}
function Send-Action($id){
 [void][Probe]::PostMessage($h,273,$id,0)
 Start-Sleep -Milliseconds 110
}
$path="$work\edit.txt"
[IO.File]::WriteAllText($path,"alpha beta")
$p=Start-Process $swift -ArgumentList ('"'+$path+'" src') -PassThru
try{
 Start-Sleep -Milliseconds 600
 $h=[Probe]::Opened($p.Id)
 $e=[Probe]::Children($h,'Scintilla')[0]
 Assert-Editor ([Probe]::S($e,2006) -eq 10) "file opened"
 Send-Action 11
 $inputs=[Probe]::Children($h,'Edit')
 [void][Probe]::SetWindowText($inputs[0],'beta')
 [void][Probe]::SetWindowText($inputs[1],'gamma')
 $btn=[Probe]::Children($h,'Button')
 [void][Probe]::S($btn[0],245)
 Start-Sleep -Milliseconds 150
 "fields $([Probe]::S($inputs[0],14)) $([Probe]::S($inputs[1],14)) sel $([Probe]::S($e,2143)) $([Probe]::S($e,2145))";Assert-Editor ([Probe]::S($e,2143) -eq 6 -and [Probe]::S($e,2145) -eq 10) 'find button selects exact match'
 [void][Probe]::S($btn[1],245)
 Start-Sleep -Milliseconds 150
 Assert-Editor ([Probe]::S($e,2006) -eq 11) 'replace button'
 Send-Action 2176
 Assert-Editor ([Probe]::S($e,2006) -eq 10) 'undo'
 Send-Action 2011
 Save-File $path {Send-Action 4}
 Assert-Editor ([IO.File]::ReadAllText($path) -eq 'alpha gamma') 'redo and save'
 Send-Action 1
 Assert-Editor ([Probe]::S([Probe]::Children($h,'Scintilla')[0],2006) -eq 0) 'new tab'
 Send-Action 7
 Assert-Editor ([Probe]::Children($h,'Scintilla')[0] -eq $e) 'close tab'
 Send-Action 15
 Send-Action 67
 Send-Action 42
 [void][Probe]::SetWindowText([Probe]::Children($h,"Edit")[0],"io.rs")
 Start-Sleep -Milliseconds 180
 $list=[Probe]::Children($h,"ListBox")[0]
 Assert-Editor ([Probe]::S($list,395) -eq 1) "filter folder"
 Send-Action 61
 Assert-Editor ([Probe]::S([Probe]::Children($h,"Scintilla")[0],2006) -eq (Get-Item src/io.rs).Length) "open filtered file"
 Send-Action 43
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
 Send-Action 40
 Assert-Editor ([Probe]::S($e,2006) -eq 19) 'last partial page'
 Send-Action 16
 Assert-Editor ([Probe]::S($e,2006) -eq 1MB) 'previous page'
 Assert-Editor ([Probe]::PostMessage([Probe]::Window($p.Id),16,0,0) -and $p.WaitForExit(10000) -and (Get-Item $path).LastWriteTimeUtc -eq $before) 'viewer closed without writing file'
}finally{if(!$p.HasExited){$p.Kill()}}
