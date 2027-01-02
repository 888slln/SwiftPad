# The Themes menu, and the theme that the next start uses.
. "$PSScriptRoot\probe.ps1"
Add-Type 'using System;using System.Runtime.InteropServices;public class Rows{[DllImport("user32.dll")]public static extern int GetMenuItemCount(IntPtr m);}'
# How many rows the menu has that Alt and this key open.
function Get-Rows($key){
 [Probe]::Press($e,$key,'a');foreach($i in 1..60){$m=[Probe]::Popup($p.Id,'#32768');if($m -ne 0){break};Start-Sleep -Milliseconds 50}
 if($m -eq 0){throw 'FAILED no menu opened'};Wait-App 200;[Rows]::GetMenuItemCount([IntPtr][Probe]::S($m,0x1e1))
 [void][Probe]::PostMessage($h,256,27,1);foreach($i in 1..60){if([Probe]::Popup($p.Id,'#32768') -eq 0){break};Start-Sleep -Milliseconds 50}
}
$file="$env:LOCALAPPDATA\SwiftPad\appearance";[IO.File]::WriteAllText($file,'dark')
function Get-Back{'{0:x6}' -f [Probe]::S($e,2482,32)}
function Start-It{$script:p=Start-Process $swift -PassThru;$script:h=[Probe]::Opened($p.Id);$script:e=Get-Editor;Wait-App 200}
try{
 Start-It
 # The engine keeps colours the other way around.
 Assert-Editor ((Get-Back) -eq '29201e') 'the file of an earlier version still gives the dark theme'
 Assert-Editor ((Get-Rows 65) -eq 31 -and (Get-Rows 72) -in 1,3) 'Alt+A opens Themes and Alt+H opens Help'
 $seen=foreach($id in 600..624){Send-Command $id;if($p.HasExited){throw "FAILED theme $id"};([IO.File]::ReadAllText($file) -split "`n")[0]}
 Assert-Editor (@($seen|Sort-Object -Unique).Count -eq 25) 'every theme can be picked'
 Send-Command 612;$nord=Get-Back
 Assert-Editor ($nord -eq '40342e') 'a theme colours the text area'
 Send-Command 622;$paper=Get-Back
 Send-Command 15;Assert-Editor ((Get-Back) -eq $nord) 'the theme button goes back to the last dark theme'
 Send-Command 15;Assert-Editor ((Get-Back) -eq $paper) 'and to the last light theme'
 Stop-Editor;Start-It
 Assert-Editor ((Get-Back) -eq $paper) 'the next start has the same theme'
 Send-Command 15;Assert-Editor ((Get-Back) -eq $nord) 'and the same one to switch to'
 # Themes of your own. This one starts as a copy of the one in use.
 $own="$env:LOCALAPPDATA\SwiftPad\themes";Send-Command 622;Send-Command 730 600;$mine="$own\My theme.txt";$e=Get-Editor
 Assert-Editor ((Test-Path $mine) -and (Get-Back) -eq $paper -and [Probe]::Text($h) -like '*My theme.txt*') "making one opens its file and looks the same at first ($(Test-Path $mine), $(Get-Back), $([Probe]::Text($h)))"
 [void][Probe]::S($e,2004);foreach($c in "background = #C7EDCC`ntext = #000000".ToCharArray()){[void][Probe]::S($e,2025,[Probe]::S($e,2006));[void][Probe]::PostMessage($e,258,[int]$c,1);[void][Probe]::S($e,2006)}
 Save-File $mine {Send-Command 4};Wait-App 300
 Assert-Editor ((Get-Back) -eq 'cceDc7' -and [Probe]::S($e,2481,32) -eq 0) "saving it shows the colors at once ($(Get-Back))"
 Assert-Editor ((Get-Rows 65) -eq 32) 'it is in the menu'
 # A theme of Notepad++, put in the folder while SwiftPad is open.
 [IO.File]::WriteAllText("$own\Old.xml",'<NotepadPlus><GlobalStyles><WidgetStyle name="Default Style" styleID="32" fgColor="FFFFFF" bgColor="102030" /></GlobalStyles></NotepadPlus>')
 Assert-Editor ((Get-Rows 65) -eq 33 -and (Get-Back) -eq 'cceDc7') 'another file shows up without a restart'
 Send-Command 626;Assert-Editor ((Get-Back) -eq '302010') "and a theme of Notepad++ works ($(Get-Back))"
 Stop-Editor;Start-It;Assert-Editor ((Get-Back) -eq '302010') 'the next start has it too'
 Stop-Editor;Remove-Item "$own\Old.xml";Start-It;Assert-Editor ((Get-Back) -eq '29201e') 'without its file the usual theme is back'
}finally{Stop-Editor;[IO.File]::WriteAllText($file,'dark')}
