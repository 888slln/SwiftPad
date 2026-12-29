. "$PSScriptRoot\probe.ps1"
function Assert-Editor($ok,$description){if(!$ok){throw $description};"PASS $description"}
function Send-Action($id){
 [void][Probe]::PostMessage($h,273,$id,0)
 Start-Sleep -Milliseconds 220
}
$test=Join-Path $work ('profile-'+[guid]::NewGuid().ToString('N'))
$dir=Join-Path $test 'SwiftPad'
[void][IO.Directory]::CreateDirectory($dir)
function Start-TestEditor {
 $info=[Diagnostics.ProcessStartInfo]::new($swift)
 $info.UseShellExecute=$false
 $info.Environment['LOCALAPPDATA']=$test
 $p=[Diagnostics.Process]::Start($info)
 Start-Sleep -Milliseconds 800
 $p
}
$path=Join-Path $test 'specimen.txt'
[IO.File]::WriteAllText($path,"verify recovery")
[IO.File]::WriteAllText("$dir\session.txt","A"+[char]9+"5"+[char]9+$path)
[IO.File]::WriteAllText("$dir\recovery.enabled","")
$p=Start-TestEditor
try{
 $h=[Probe]::Opened($p.Id)
 Send-Action 55
 $e=[Probe]::Children($h,'Scintilla')[0]
 Assert-Editor ([Probe]::S($e,2006) -eq 15 -and [Probe]::S($e,2008) -eq 5) 'session path and caret position restored'
 [void][Probe]::PostMessage($e,258,90,1)
 Start-Sleep -Seconds 11
 $snapshot=Get-ChildItem $dir -Filter '*.recovery' | Select-Object -First 1
 Assert-Editor ($snapshot -and [IO.File]::ReadAllText($snapshot.FullName) -eq 'verifZy recovery') 'opt-in backup contains unsaved text'
}finally{if(!$p.HasExited){$p.Kill();$p.WaitForExit()}}
$p=Start-TestEditor
try{
 $h=[Probe]::Opened($p.Id)
 Send-Action 57
 $e=[Probe]::Children($h,'Scintilla')[0]
 Assert-Editor ([Probe]::S($e,2006) -eq 16 -and [Probe]::S($e,2007,5) -eq 90) 'interrupted edits recovered in new tab'
 Assert-Editor ([IO.File]::ReadAllText($path) -eq 'verify recovery') 'recovery leaves original file intact'
}finally{if(!$p.HasExited){$p.Kill();$p.WaitForExit()}}
