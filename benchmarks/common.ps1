# Set-up shared by the benchmarks.
. "$PSScriptRoot\..\tests\probe.ps1"
# Start programs with the variables that File Explorer would give them. Each one
# keeps copies, and a terminal can have many more.
$usual='ALLUSERSPROFILE','APPDATA','CommonProgramFiles','CommonProgramFiles(x86)','CommonProgramW6432','COMPUTERNAME','ComSpec','DriverData','HOMEDRIVE','HOMEPATH','LOCALAPPDATA','LOGONSERVER','NUMBER_OF_PROCESSORS','OneDrive','OS','Path','PATHEXT','PROCESSOR_ARCHITECTURE','PROCESSOR_IDENTIFIER','PROCESSOR_LEVEL','PROCESSOR_REVISION','ProgramData','ProgramFiles','ProgramFiles(x86)','ProgramW6432','PSModulePath','PUBLIC','SESSIONNAME','SystemDrive','SystemRoot','TEMP','TMP','USERDOMAIN','USERDOMAIN_ROAMINGPROFILE','USERNAME','USERPROFILE','windir'
$env:Path=[Environment]::GetEnvironmentVariable('Path','Machine')+';'+[Environment]::GetEnvironmentVariable('Path','User')
Get-ChildItem env:|Where-Object Name -notin $usual|ForEach-Object{Remove-Item "env:$($_.Name)"}
$env:SWIFTPAD_UPDATES='off'
# SwiftPad uses its default settings and remembers tabs, but each run starts
# without any from the run before.
function Reset-Tabs {foreach($x in 'settings.txt','tabs'){if(Test-Path "$env:LOCALAPPDATA\SwiftPad\$x"){Remove-Item "$env:LOCALAPPDATA\SwiftPad\$x" -Recurse}}}
# The classic Notepad, from a renamed copy. The original name opens the newer app,
# which brings back the tabs someone left open, so it can't be tested safely.
$classic="$work\classic\classic-notepad.exe"
if(!(Test-Path $classic)){
 [void][IO.Directory]::CreateDirectory((Split-Path $classic))
 Get-ChildItem "$env:SystemRoot\System32\*-*\notepad.exe.mui"|ForEach-Object{$d="$work\classic\$($_.Directory.Name)";[void][IO.Directory]::CreateDirectory($d);Copy-Item $_ "$d\classic-notepad.exe.mui" -Force}
 Copy-Item "$env:SystemRoot\System32\notepad.exe" $classic -Force
}
