$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot
$arch=if([Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -eq 'Arm64'){'arm64'}else{'x64'}
Set-Location -LiteralPath $root
Add-Type -Path "$PSScriptRoot\Probe.cs"
$swift=if($env:SWIFTPAD){$env:SWIFTPAD}else{(Resolve-Path dist/SwiftPad/SwiftPad.exe).Path}
# Tests use the program that was just built, so it must not replace itself.
$env:SWIFTPAD_UPDATES='off'
$npp=Join-Path $root "target/npp/notepad++.exe"
$work=Join-Path $env:TEMP 'SwiftPad-bench-01a2c184'
[void][IO.Directory]::CreateDirectory($work)
# Keep test windows away from the real settings, session and recent files.
$env:LOCALAPPDATA=Join-Path $work "profile-$PID"
# Windows uses process numbers again, so an earlier test can have left something here.
Remove-Item -LiteralPath $env:LOCALAPPDATA -Recurse -Force -ErrorAction Ignore
[void][IO.Directory]::CreateDirectory("$env:LOCALAPPDATA\SwiftPad")
# A click on a link writes the address here instead of opening a browser.
$env:SWIFTPAD_LINKS="$env:LOCALAPPDATA\link.txt"
# The first start opens the files of Notepad++, so keep away from the real ones too.
$env:APPDATA=Join-Path $env:LOCALAPPDATA 'Roaming';[void][IO.Directory]::CreateDirectory($env:APPDATA)
# Tests start and stop many windows, so tabs must not carry over between them.
# session.ps1 has its own settings and checks that they do.
[IO.File]::WriteAllText("$env:LOCALAPPDATA\SwiftPad\settings.txt",'remember=off')
# Save, then wait for the file on disk to change. Only its date is read while
# waiting, because an open file could get in the way of the save.
function Save-File($path,[scriptblock]$save){
 $before=[IO.File]::GetLastWriteTimeUtc($path);$w=[Diagnostics.Stopwatch]::StartNew()
 . $save
 while($w.ElapsedMilliseconds -lt 20000){
  if([IO.File]::Exists($path) -and [IO.File]::GetLastWriteTimeUtc($path) -ne $before){break}
  Start-Sleep -Milliseconds 25
 }
 Start-Sleep -Milliseconds 300
}
function Assert-Editor($ok,$description){if(!$ok){throw "FAILED $description"};"PASS $description"}
# Wait a moment, and longer if the program with the window $h is still busy.
function Wait-App($ms){Start-Sleep -Milliseconds $ms;if($h){[Probe]::Settle($h)}}
# Run a command of the program in $p, whose window is $h.
function Send-Command($id,$wait=200,$value=0){[void][Probe]::PostMessage($h,0x8001,$id,$value);Wait-App $wait}
function Send-Key($w,$key){[void][Probe]::PostMessage($w,256,$key,1)}
function Get-Editor{[Probe]::Children($h,'Scintilla')[0]}
# The text fields of the popup for find, replace and the like.
function Get-Fields{$w=[Probe]::Popup($p.Id,'SwiftPadPrompt');if($w -ne 0){[Probe]::Children($w,'Edit')}}
function Stop-Editor{if(!$p.HasExited){$p.Kill();$p.WaitForExit()}}
