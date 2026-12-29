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
[void][IO.Directory]::CreateDirectory($env:LOCALAPPDATA)
