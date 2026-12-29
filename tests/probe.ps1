$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot
Set-Location -LiteralPath $root
Add-Type -Path "$PSScriptRoot\Probe.cs"
$swift=if($env:SWIFTPAD){$env:SWIFTPAD}else{(Resolve-Path dist/SwiftPad/SwiftPad.exe).Path}
$npp=Join-Path $root "target/npp/notepad++.exe"
$work=Join-Path $env:TEMP 'SwiftPad-bench-01a2c184'
[void][IO.Directory]::CreateDirectory($work)
# Keep test windows away from the real settings, session and recent files.
$env:LOCALAPPDATA=Join-Path $work "profile-$PID"
[void][IO.Directory]::CreateDirectory("$env:LOCALAPPDATA\SwiftPad")
# Tests start and stop many windows, so tabs must not carry over between them.
# session.ps1 has its own settings and checks that they do.
if(!(Test-Path "$env:LOCALAPPDATA\SwiftPad\settings.txt")){[IO.File]::WriteAllText("$env:LOCALAPPDATA\SwiftPad\settings.txt",'remember=off')}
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
