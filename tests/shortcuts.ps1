# Settings > Shortcut mapper: change, clear and reset shortcuts, and use them.
. "$PSScriptRoot\probe.ps1"
Add-Type 'using System;using System.Text;using System.Runtime.InteropServices;public class Map{[DllImport("user32.dll")]public static extern IntPtr GetDlgItem(IntPtr h,int id);[DllImport("user32.dll")]public static extern bool IsWindowEnabled(IntPtr h);[DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr SendMessage(IntPtr h,int m,IntPtr w,StringBuilder s);public static string Row(IntPtr l,int i){var b=new StringBuilder(600);SendMessage(l,0x189,(IntPtr)i,b);return b.ToString();}}'
$file="$env:LOCALAPPDATA\SwiftPad\shortcuts.txt"
$a="$work\keys-a-$PID.txt";$b="$work\keys-b-$PID.txt"
function Wait-For($what,[scriptblock]$test){foreach($i in 1..120){$r=& $test;if($r){return $r};Start-Sleep -Milliseconds 50};throw "FAILED $what"}
function Get-Popup($title){Wait-For "$title did not open" {$w=[Probe]::Popup($p.Id,'SwiftPadPopup');if($w -ne 0 -and [Probe]::Text($w) -like $title){$w}}}
function Get-Part($w,$id){[Map]::GetDlgItem($w,$id)}
function Push($w,$id){[void][Probe]::PostMessage($w,0x111,$id,0);Start-Sleep -Milliseconds 250}
function Open-Map{[void][Probe]::PostMessage($h,0x8001,379,0);$script:m=Get-Popup 'Shortcut mapper';$script:list=Get-Part $m 110;Start-Sleep -Milliseconds 200}
function Close-Map{Push $m 1;[void](Wait-For 'the mapper closes' {[Probe]::Popup($p.Id,'SwiftPadPopup') -eq 0});Wait-App 200}
function Search($text){[void][Probe]::SetWindowText((Get-Part $m 112),$text);Start-Sleep -Milliseconds 200}
function Get-Row{[Map]::Row($list,[Probe]::S($list,0x188))}
# Press keys for the chosen command. Returns what the window says about them.
function Set-Keys($key,$with='',$button=1){
 Push $m 114;$script:w=Get-Popup 'Shortcut for *';[Probe]::Press((Get-Part $w 112),$key,$with)
 $script:says=[Probe]::Text((Get-Part $w 101));$script:field=[Probe]::Text((Get-Part $w 112));Push $w $button;[void](Get-Popup 'Shortcut mapper')
}
function Start-Editor($list){$script:p=Start-Process $swift -ArgumentList ($list|ForEach-Object{"`"$_`""}) -PassThru;$script:h=[Probe]::Opened($p.Id);Wait-App 400}
function Close-Editor{[void][Probe]::PostMessage($h,16,0,0);Assert-Editor ($p.WaitForExit(10000)) 'clean exit'}
function Get-Shown{[Probe]::Children($h,'Scintilla')|Where-Object{[Probe]::S($_,2381) -ne 0}|Select-Object -First 1}
function Press($key,$with=''){$e=@([Probe]::Children($h,'Scintilla'))[0];[Probe]::Press($e,$key,$with);Wait-App 250}
function Get-Title{[Probe]::Text($h)}
[IO.File]::WriteAllText($a,"one`ntwo`n");[IO.File]::WriteAllText($b,"three`nfour`n")
try{
 Start-Editor $a,$b
 Press 27;Assert-Editor ((Get-Title) -like '*keys-b*') 'Esc closes nothing at first'
 Open-Map;$all=[Probe]::S($list,0x18b)
 Assert-Editor ($all -gt 150) "the list has every command ($all)"
 Search 'file close ctrl+w';Assert-Editor ([Probe]::S($list,0x18b) -eq 1 -and (Get-Row) -eq 'File > Close  Ctrl+W') "search finds one ($(Get-Row))"
 Search 'nothing like this';Assert-Editor ([Probe]::S($list,0x18b) -eq 0 -and ![Map]::IsWindowEnabled((Get-Part $m 114))) 'nothing found'
 # What issue 4 asks for.
 Search 'file close ctrl+w';Set-Keys 27 '' 2
 Assert-Editor ($field -eq 'Esc' -and (Get-Row) -like '*Ctrl+W' -and !(Test-Path $file)) 'Cancel changes nothing'
 Push $m 114;$w=Get-Popup 'Shortcut for Close';[Probe]::Press((Get-Part $w 112),65)
 Assert-Editor ([Probe]::Text((Get-Part $w 101)) -like 'You need this key*') 'a letter alone is refused';Push $w 1;[void](Get-Popup 'Shortcut mapper')
 Assert-Editor ((Get-Row) -like '*Ctrl+W') 'and not saved'
 Set-Keys 27;Search 'close esc'
 Assert-Editor ((Get-Row) -eq 'File > Close  Esc' -and [Probe]::Text((Get-Part $m 101)) -eq 'Changed. Usually Ctrl+W.') "Esc closes tabs from now on ($(Get-Row))"
 Assert-Editor ((Get-Content $file) -contains '7=Esc') 'it is saved'
 Close-Map
 Press 87 'c';Assert-Editor ((Get-Title) -like '*keys-b*') 'the old shortcut does nothing'
 Send-Command 10;$f=@(Get-Fields)[0];[Probe]::Press($f,27);Wait-App 250
 Assert-Editor ((Get-Title) -like '*keys-b*' -and [Probe]::Popup($p.Id,'SwiftPadPrompt') -eq 0) 'Esc still closes the find popup first'
 $e=@([Probe]::Children($h,'Scintilla'))[0];[void][Probe]::S($e,2573,2,2);Press 27
 Assert-Editor ((Get-Title) -like '*keys-b*' -and [Probe]::S($e,2570) -eq 1) 'and more than one caret'
 [void][Probe]::PostMessage($e,256,27,0x40000001);Wait-App 250;Assert-Editor ((Get-Title) -like '*keys-b*') 'holding it down does not close more tabs'
 Press 27;Assert-Editor ((Get-Title) -like '*keys-a*' -and !$p.HasExited) 'Esc closes an unchanged file'
 [void][Probe]::PostMessage(@([Probe]::Children($h,'Scintilla'))[0],258,88,1);Wait-App 200;Press 27
 $ask=[Probe]::Popup($p.Id,'SwiftPadPopup');Assert-Editor ($ask -ne 0) 'a changed file asks first'
 Send-Key $ask 27;Wait-App 300;Assert-Editor ((Get-Title) -like '*keys-a*' -and [IO.File]::ReadAllText($a) -eq "one`ntwo`n") 'Cancel keeps it open'
 [void][Probe]::S(@([Probe]::Children($h,'Scintilla'))[0],2176);Wait-App 200
 # Keys that something else has.
 Open-Map;Search 'file save ctrl+s';while((Get-Row) -ne 'File > Save  Ctrl+S'){[void][Probe]::S($list,0x186,[Probe]::S($list,0x188)+1)}
 [void][Probe]::PostMessage($m,0x111,110+65536,0);Start-Sleep -Milliseconds 150
 Set-Keys 81 'c';Assert-Editor ($says -like '*Toggle line comment has this shortcut now, and loses it*') "it says what has the keys ($says)"
 Search 'toggle line comment';Assert-Editor ((Get-Row).Trim() -eq 'Edit > Comment > Toggle line comment') "the other one lost them ($(Get-Row))"
 # Shortcuts of the editor itself, and Ctrl+Alt.
 Search 'duplicate line';Set-Keys 75 'ca';Search 'word left ctrl+left';Set-Keys 120 's'
 Search 'undo ctrl+z';[void][Probe]::PostMessage($m,0x111,115,0);Start-Sleep -Milliseconds 250;Assert-Editor ((Get-Row).Trim() -eq 'Edit > Undo') "a shortcut can go away ($(Get-Row))"
 Close-Map
 $e=@([Probe]::Children($h,'Scintilla'))[0];[void][Probe]::S($e,2025,0)
 Press 75 'ca';Assert-Editor ([Probe]::S($e,2154) -eq 4) 'Ctrl+Alt+K duplicates the line'
 Press 90 'c';Assert-Editor ([Probe]::S($e,2154) -eq 4) 'Ctrl+Z without a command does nothing'
 Press 68 'c';Assert-Editor ([Probe]::S($e,2154) -eq 4) 'nor does the old Ctrl+D, which the editor knows by itself'
 [void][Probe]::S($e,2025,3);Press 120 's';Assert-Editor ([Probe]::S($e,2008) -eq 0) 'Shift+F9 goes a word to the left'
 [void][Probe]::S($e,2025,3);Press 37 'c';Assert-Editor ([Probe]::S($e,2008) -eq 3) 'and Ctrl+Left no longer does'
 Save-File $a {Press 81 'c'};Assert-Editor ([IO.File]::ReadAllText($a).StartsWith("one`none`n")) 'Ctrl+Q saves'
 Press 70 'c';Assert-Editor ([Probe]::Popup($p.Id,'SwiftPadPrompt') -ne 0) 'other shortcuts still work';Send-Command 67
 Close-Editor;Start-Editor $a,$b
 Press 27;Assert-Editor ((Get-Title) -like '*keys-a*') 'the changes are still there after a restart'
 # Reset one that lost its keys, then everything.
 Open-Map;Search 'toggle line comment';[void][Probe]::PostMessage($m,0x111,116,0);$w=Get-Popup 'Ctrl+Q is in use';Push $w 7;[void](Get-Popup 'Shortcut mapper')
 Assert-Editor ((Get-Row).Trim() -eq 'Edit > Comment > Toggle line comment') 'Reset asks before it takes keys away'
 Search 'file close esc';Push $m 116;Search 'file close ctrl+w';Assert-Editor ((Get-Row) -eq 'File > Close  Ctrl+W') 'one can be reset'
 [void][Probe]::PostMessage($m,0x111,117,0);$w=Get-Popup 'Reset all shortcuts[?]';Push $w 6;[void](Get-Popup 'Shortcut mapper')
 Search 'duplicate';Assert-Editor ((Get-Row) -like '*Ctrl+D' -and !(Get-Content $file)) "all can be reset ($(Get-Row))"
 Close-Map;Press 27;Assert-Editor ((Get-Title) -like '*keys-a*') 'Esc closes nothing again'
 Press 87 'c';Assert-Editor ((Get-Title) -notlike '*keys-a*') 'and Ctrl+W closes the tab'
}finally{Stop-Editor;Remove-Item $a,$b -ErrorAction Ignore}
