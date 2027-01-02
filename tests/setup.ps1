# The setup program and removing SwiftPad again. Installing changes the registry of
# the current user, so that part only runs with -Full. Not part of the usual tests.
param([switch]$Full)
. "$PSScriptRoot\probe.ps1"
Add-Type 'using System;using System.Text;using System.Runtime.InteropServices;public class Box{[DllImport("kernel32.dll",CharSet=CharSet.Unicode)]static extern int GetLongPathName(string a,StringBuilder b,int n);public static string Full(string a){var b=new StringBuilder(1024);return GetLongPathName(a,b,1024)>0?b.ToString():a;}}'
$setup=if($env:SWIFTPAD_SETUP){$env:SWIFTPAD_SETUP}else{"$root\dist\SwiftPad-Setup-$arch.exe"}
$dir="$env:LOCALAPPDATA\Programs\SwiftPad";$exe="$dir\SwiftPad.exe"
$link="$env:APPDATA\Microsoft\Windows\Start Menu\Programs\SwiftPad.lnk"
$entry='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\SwiftPad'
function Get-Popup($p,$title){
 foreach($i in 1..200){$w=[Probe]::Popup($p.Id,'SwiftPadPopup');if($w -ne 0 -and [Probe]::Text($w) -like $title){return $w};Start-Sleep -Milliseconds 50}
 throw "FAILED $title did not open"
}
function Wait-Exit($p){if(!$p.WaitForExit(20000)){throw 'FAILED it did not close'};$p.ExitCode}
# Cancel changes nothing.
$p=Start-Process $setup -PassThru
try{$w=Get-Popup $p 'Install SwiftPad *';Send-Key $w 27;$code=Wait-Exit $p}finally{if(!$p.HasExited){$p.Kill()}}
Assert-Editor ($code -eq 2 -and !(Test-Path $dir) -and !(Test-Path $link)) 'Cancel installs nothing'
# A file in the downloads folder with the name of a Windows library is never used.
$downloads="$work\downloads";[void][IO.Directory]::CreateDirectory($downloads)
$copy="$downloads\setup.exe";Copy-Item $setup $copy
foreach($n in 'cabinet','uxtheme','coreuicomponents'){Copy-Item "$env:SystemRoot\System32\$n.dll" $downloads}
$p=Start-Process $copy -PassThru
try{$w=Get-Popup $p 'Install SwiftPad *';Start-Sleep -Milliseconds 300;$p.Refresh();$near=@($p.Modules|Where-Object{$_.FileName -like '*\downloads\*.dll'}|ForEach-Object ModuleName);Send-Key $w 27;[void](Wait-Exit $p)}finally{if(!$p.HasExited){$p.Kill()}}
Assert-Editor (!$near) "libraries only come from the Windows folder $near"
# The copy from the ZIP isn't installed, so it has nothing to remove.
$had=Test-Path $entry
$p=Start-Process $swift -ArgumentList '--uninstall','--quiet' -PassThru
Assert-Editor ((Wait-Exit $p) -eq 1 -and (Test-Path $swift) -and (Test-Path $entry) -eq $had) 'a copy from the ZIP is left alone'
if(!$Full){return}
if($had){throw 'SwiftPad is installed here, so this test would replace it.'}
$p=Start-Process $setup -PassThru
$w=Get-Popup $p 'Install SwiftPad *';Send-Key $w 13;$w=Get-Popup $p 'SwiftPad is installed';Send-Key $w 27
Assert-Editor ((Wait-Exit $p) -eq 0 -and (Test-Path $exe) -and (Test-Path $link)) 'install the program and a Start menu entry'
$same=!(Get-ChildItem $dir|Where-Object{(Get-FileHash $_).Hash -ne (Get-FileHash (Join-Path (Split-Path $swift) $_.Name)).Hash})
Assert-Editor $same 'the files are the same as in the ZIP'
$target=(New-Object -ComObject WScript.Shell).CreateShortcut($link).TargetPath
# Windows writes out short folder names like RUNNER~1 in full.
Assert-Editor ([Box]::Full($target) -eq [Box]::Full($exe)) "the Start menu entry opens the installed copy ($target)"
$e=Get-ItemProperty $entry
Assert-Editor ($e.DisplayName -eq 'SwiftPad' -and $e.InstallLocation -eq $dir -and $e.EstimatedSize -gt 1000) 'Windows lists it with the installed apps'
$menu='HKCU:\Software\Classes\*\shell\SwiftPad'
Assert-Editor ((Get-Item -LiteralPath $menu).GetValue('') -eq 'Edit with SwiftPad' -and (Get-Item -LiteralPath "$menu\command").GetValue('') -eq "`"$exe`" `"%1`"") 'files have Edit with SwiftPad in their menu'
# Installing over a window that is open.
$app=Start-Process $exe -PassThru
try{
 $h=[Probe]::Opened($app.Id);[IO.File]::WriteAllText("$dir\Lexilla.dll",'old')
 $p=Start-Process $setup -PassThru
 $w=Get-Popup $p 'Update to SwiftPad *';Send-Key $w 13;$w=Get-Popup $p 'SwiftPad is up to date';Send-Key $w 27
 Assert-Editor ((Wait-Exit $p) -eq 0 -and (Get-Item "$dir\Lexilla.dll").Length -gt 1MB) 'update while a window is open'
 $p=Start-Process $exe -ArgumentList '--uninstall','--quiet' -PassThru
 Assert-Editor ((Wait-Exit $p) -eq 2 -and (Test-Path $exe)) 'an open window is never removed'
 $p=Start-Process $exe -ArgumentList '--uninstall' -PassThru
 $w=Get-Popup $p 'Remove SwiftPad[?]';Send-Key $w 13;$w=Get-Popup $p 'SwiftPad is still open'
 [void][Probe]::PostMessage($h,16,0,0);[void](Wait-Exit $app)
 Send-Key $w 13;$w=Get-Popup $p 'SwiftPad was removed';Send-Key $w 13
 Assert-Editor ((Wait-Exit $p) -eq 0 -and !(Test-Path $dir) -and !(Test-Path $link) -and !(Test-Path $entry) -and !(Test-Path -LiteralPath $menu)) 'remove everything that was installed'
 Assert-Editor (Test-Path "$env:LOCALAPPDATA\SwiftPad") 'settings and tabs stay'
}finally{if(!$app.HasExited){$app.Kill()}}
