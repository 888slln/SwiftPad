# The first start continues with the tabs of Notepad++, and later ones don't.
. "$PSScriptRoot\probe.ps1"
Add-Type 'using System;using System.Collections.Generic;using System.Runtime.InteropServices;public class Win{delegate bool CB(IntPtr h,IntPtr p);[DllImport("user32.dll")]static extern bool EnumChildWindows(IntPtr h,CB f,IntPtr p);[DllImport("user32.dll")]static extern int GetDlgCtrlID(IntPtr h);public static IntPtr[] Tabs(IntPtr h){var l=new List<IntPtr>();EnumChildWindows(h,(c,p)=>{if(GetDlgCtrlID(c)==99)l.Add(c);return true;},IntPtr.Zero);return l.ToArray();}}'
$base=$env:LOCALAPPDATA;$files="$base\it's a & b";$npp="$env:APPDATA\Notepad++"
foreach($d in $files,"$npp\backup"){[void][IO.Directory]::CreateDirectory($d)}
# Each start with another name is a PC where SwiftPad never ran.
function Open-Editor($name,[string[]]$a){
 $i=[Diagnostics.ProcessStartInfo]::new($swift);$i.UseShellExecute=$false;$i.Environment['LOCALAPPDATA']="$base\$name"
 foreach($x in $a){$i.ArgumentList.Add($x)}
 $script:p=[Diagnostics.Process]::Start($i);$script:h=[Probe]::Opened($p.Id);Wait-App 500
}
function Get-Text($e){$n=[Probe]::S($e,2006);$b=[byte[]]@(for($i=0;$i -lt $n;$i++){[Probe]::S($e,2007,$i) -band 255});[Text.Encoding]::UTF8.GetString($b)}
function Close-Editor {[void][Probe]::PostMessage($h,16,0,0);if(!$p.WaitForExit(8000)){throw 'The window did not close by itself'}}
function Get-All {@([Win]::Tabs($h)|ForEach-Object{Get-Text $_})}
function New-File($path,$view,$more){"<File $view filename=`"$($path.Replace('&','&amp;'))`" $more"}
function Save-Config($remember,$panel){[IO.File]::WriteAllText("$npp\config.xml","<NotepadPlus><FileBrowser latestSelectedItem=`"`"><root foldername=`"$($files.Replace('&','&amp;'))`" /></FileBrowser><GUIConfigs><GUIConfig name=`"RememberLastSession`">$remember</GUIConfig><GUIConfig name=`"DockingManager`"><PluginDlg pluginName=`"Notepad++::InternalFunction`" id=`"44085`" isVisible=`"$panel`" /></GUIConfig></GUIConfigs></NotepadPlus>")}
$a="$files\a.txt";$b="$files\b.txt";$c="$files\c.txt"
[IO.File]::WriteAllText($a,"one`r`ntwo`r`nthree");[IO.File]::WriteAllText($b,'saved');[IO.File]::WriteAllText($c,'third')
[IO.File]::WriteAllText("$npp\backup\b.txt@1",'not saved');[IO.File]::WriteAllText("$npp\backup\new 1@1","n$([char]0xeb)w",[Text.Encoding]::Unicode)
$date=[IO.File]::GetLastWriteTimeUtc($b).ToFileTimeUtc();$stamp="originalFileLastModifTimestamp=`"$($date -band 0xffffffffL)`" originalFileLastModifTimestampHigh=`"$($date -shr 32)`""
$list="<?xml version=`"1.0`" encoding=`"UTF-8`"?><NotepadPlus><Session activeView=`"0`"><mainView activeIndex=`"1`">"+
 (New-File "$files\gone.txt" '' '/>')+(New-File $a 'startPos="2" endPos="7"' '><Mark line="1" /></File>')+(New-File $b '' "backupFilePath=`"$npp\backup\b.txt@1`" $stamp />")+
 (New-File 'new 1' '' "backupFilePath=`"$npp\backup\new 1@1`" />")+(New-File 'new 2' '' 'backupFilePath="" />')+"</mainView><subView activeIndex=`"0`">"+(New-File $a '' '/>')+(New-File $c '' '/>')+'</subView></Session></NotepadPlus>'
[IO.File]::WriteAllText("$npp\session.xml",$list);Save-Config yes yes
function Get-State {(Get-ChildItem $npp -Recurse -File|ForEach-Object{"$($_.FullName) $($_.LastWriteTimeUtc.Ticks) $((Get-FileHash -LiteralPath $_.FullName).Hash)"}) -join "`n"}
$before=Get-State
try{
 Open-Editor one;$all=Get-All
 Assert-Editor ($all.Count -eq 4 -and $all -contains "one`r`ntwo`r`nthree" -and $all -contains 'third') 'the first start opens the files of both views'
 Assert-Editor ($all -contains 'not saved' -and $all -contains "n$([char]0xeb)w") 'unsaved text comes along'
 Send-Command 100 250 3;$name=[Probe]::Text($h);Send-Command 100 250 1
 Assert-Editor ($name -like '*new 1 *') 'and keeps its name'
 $e=[Probe]::Children($h,'Scintilla')[0]
 Assert-Editor ((Get-Text $e) -like 'one*' -and [Probe]::S($e,2009) -eq 2 -and [Probe]::S($e,2008) -eq 7) 'the same tab and selection are shown'
 Assert-Editor ([Probe]::S($e,2047,0,-1) -eq 1) 'bookmarks come along'
 Assert-Editor (@([Probe]::Children($h,'ListBox')).Count -eq 1) 'the folder comes along'
 # The second tab is the file with unsaved text. It saves without a question.
 Send-Command 100 250 2;Send-Command 4;Wait-App 300
 Assert-Editor ([IO.File]::ReadAllText($b) -eq 'not saved') 'unsaved text saves to its own file'
 Send-Command 100 250 1;Close-Editor
 Assert-Editor ((Get-State) -eq $before) 'nothing of Notepad++ is changed'
 [IO.File]::WriteAllText("$npp\session.xml",$list.Replace('c.txt','b.txt'))
 Open-Editor one;Assert-Editor ((Get-All).Count -eq 4 -and (Get-All) -contains 'third') 'the next start has the tabs of SwiftPad';Stop-Editor
 # As Notepad++ last saw it, or SwiftPad asks which version to keep.
 [IO.File]::WriteAllText($b,'saved');[IO.File]::SetLastWriteTimeUtc($b,[DateTime]::FromFileTimeUtc($date))
 # Opening a file for the first time keeps it in front.
 [IO.File]::WriteAllText("$files\d.txt",'mine');Open-Editor two @("$files\d.txt")
 Assert-Editor ((Get-Text ([Probe]::Children($h,'Scintilla')[0])) -eq 'mine' -and (Get-All).Count -eq 4) 'a file from the command line is in front';Stop-Editor
 # Settings mean that SwiftPad ran before.
 [void][IO.Directory]::CreateDirectory("$base\three\SwiftPad");[IO.File]::WriteAllText("$base\three\SwiftPad\settings.txt",'size=11')
 Open-Editor three;Assert-Editor ("$(Get-All)" -eq '') 'people who know SwiftPad keep what they have';Stop-Editor
 # The menu item adds them to the tabs that are open. A new window starts with an empty one.
 Open-Editor three;Send-Command 305 600;$all=Get-All
 Assert-Editor ($all.Count -eq 3 -and $all -contains 'not saved' -and $all -contains "n$([char]0xeb)w") 'the menu item opens them later, in place of an empty tab'
 Send-Command 100 250 3;$name=[Probe]::Text($h);Send-Command 100 250 1;Assert-Editor ($name -like '*new 1 *') 'an empty new 1 makes room for theirs'
 Assert-Editor ((Get-Text ([Probe]::Children($h,'Scintilla')[0])) -like 'one*' -and @([Probe]::Children($h,'ListBox')).Count -eq 1) 'with the same tab in front, and the folder'
 Send-Command 305 600;Assert-Editor ((Get-All).Count -eq 3) 'choosing it again adds nothing'
 Send-Command 1;[void][Probe]::PostMessage([Probe]::Children($h,'Scintilla')[0],258,90,1);Wait-App 250
 Close-Editor;Open-Editor three;$all=Get-All
 Assert-Editor ($all.Count -eq 4 -and $all -contains 'not saved' -and $all -contains 'Z') 'their unsaved text is remembered next to other tabs'
 Send-Command 305 600;Assert-Editor ((Get-All).Count -eq 4 -and !(Test-Path "$base\three\SwiftPad\npp-*")) 'and still not added twice, with no copies left behind';Stop-Editor
 Save-Config yes no;Open-Editor four;Assert-Editor (@([Probe]::Children($h,'ListBox')).Count -eq 0 -and (Get-All).Count -eq 3) 'a hidden folder stays hidden';Stop-Editor
 Save-Config no yes;Open-Editor five;Assert-Editor ("$(Get-All)" -eq '') 'nothing opens if Notepad++ would not either';Stop-Editor
 Save-Config yes yes;[IO.File]::WriteAllText("$npp\session.xml",'<NotepadPlus><Session activeView="0"><mainView><File filename="');Remove-Item "$npp\config.xml"
 Open-Editor six;Assert-Editor ("$(Get-All)" -eq '') 'a damaged list is harmless';Stop-Editor
}finally{Stop-Editor}
