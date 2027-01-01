# An update must not lose any text, whatever is open and whatever someone is doing.
param([ValidateSet('tabs','wait','carry')]$Part)
. "$PSScriptRoot\hub.ps1"
$files="$work\update-files-$PID";[void][IO.Directory]::CreateDirectory($files)
# Also the tabs that are behind another one.
Add-Type 'using System;using System.Collections.Generic;using System.Runtime.InteropServices;public class All{delegate bool CB(IntPtr h,IntPtr p);[DllImport("user32.dll")]static extern bool EnumChildWindows(IntPtr h,CB f,IntPtr p);[DllImport("user32.dll")]static extern int GetDlgCtrlID(IntPtr h);public static IntPtr[] Tabs(IntPtr h){var l=new List<IntPtr>();EnumChildWindows(h,(c,p)=>{if(GetDlgCtrlID(c)==99)l.Add(c);return true;},IntPtr.Zero);return l.ToArray();}}'
function Get-Tabs{[All]::Tabs($h)|Where-Object{[Probe]::S($_,2006) -gt 0}}
function Read-Text($e){$n=[Probe]::S($e,2006);$b=[byte[]]::new($n);for($i=0;$i -lt $n;$i++){$b[$i]=[Probe]::S($e,2007,$i) -band 255};[Text.Encoding]::UTF8.GetString($b)}
function Close-Message{$w=Get-Message;Send-Key $w 27;foreach($i in 1..60){if([Probe]::Popup($p.Id,'SwiftPadPopup') -ne $w){break};Start-Sleep -Milliseconds 50}}
function Send-Text($s){$e=[Probe]::Children($h,'Scintilla')[0];foreach($c in $s.ToCharArray()){[void][Probe]::PostMessage($e,258,[int]$c,1)};Wait-App 200}
function Open-File($name){[void](Start-Process $exe -ArgumentList "`"$files\$name`"" -PassThru).WaitForExit(20000);Wait-App 400}
# The program and the time stamp as they were before the update.
function Reset-It($remember='on'){if($p){Stop-Editor};Remove-Item "$state\tabs*" -Recurse -ErrorAction Ignore;Copy-Item $swift $exe -Force;[IO.File]::WriteAllText("$state\settings.txt","remember=$remember");[IO.File]::WriteAllText($stamp,$next);Start-It;if(!(Wait-For {Test-Box})){throw 'FAILED no box'}}
Set-Release "v$next"
try{
 if($Part -eq 'tabs'){
 # All kinds of tabs, each with text that isn't saved.
 Reset-It
 $row='some ordinary words in a line'+"`r`n"
 $kinds=[ordered]@{'plain.txt'=[Text.UTF8Encoding]::new($false);'bom.txt'=[Text.UTF8Encoding]::new($true);'wide.txt'=[Text.Encoding]::Unicode;'middle.txt'=[Text.UTF8Encoding]::new($false);'large.txt'=[Text.UTF8Encoding]::new($false)}
 $texts=@{'plain.txt'="eins`r`nzwei $([char]0xe4)`r`n";'bom.txt'="a $([char]0x20ac)`n";'wide.txt'="b $([char]0x4e2d)`r`n";'middle.txt'=$row*6000;'large.txt'=$row*[int](66MB/$row.Length)}
 foreach($n in $kinds.Keys){[IO.File]::WriteAllText("$files\$n",$texts[$n],$kinds[$n])}
 $was=@{};foreach($n in $kinds.Keys){$was[$n]=(Get-FileHash "$files\$n").Hash}
 Send-Text 'never saved'
 foreach($n in $kinds.Keys){Open-File $n;Send-Text "NEW $n "}
 [IO.File]::WriteAllText("$files\clean.txt",'clean');Open-File 'clean.txt'
 Send-Command 1;Send-Text 'one more'
 # Type all the time, also while the new version comes in and after that.
 [Hub]::Wait=1500;$first=$p;Push-Box;[void](Agree-It);$typed=''
 foreach($i in 1..60){$c=[char](97+$i%26);$typed+=$c;[void][Probe]::PostMessage([Probe]::Children($h,'Scintilla')[0],258,[int]$c,1);Start-Sleep -Milliseconds 100}
 Assert-Editor ((Get-Now) -eq $fresh -and !$first.HasExited) 'the restart waits while someone types'
 Assert-Editor ($first.WaitForExit(20000)) 'and happens at the next pause'
 Get-New;foreach($i in 1..50){if(@(Get-Tabs).Count -ge 8){break};Start-Sleep -Milliseconds 100}
 $short=@(Get-Tabs|Where-Object{[Probe]::S($_,2006) -lt 1000}|ForEach-Object{Read-Text $_})
 Assert-Editor (@(Get-Tabs).Count -eq 8) 'every tab is back'
 $list=@([IO.File]::ReadAllLines("$state\tabs\tabs.txt")|Where-Object{$_ -like "tab`t*"})
 Assert-Editor ("$($list|ForEach-Object{[IO.Path]::GetFileName(($_ -split "`t")[12])})".Trim() -eq "$($kinds.Keys) clean.txt" -and ($list[-1] -split "`t")[1] -eq '1') 'in the same order'
 Assert-Editor ((Read-Text (Get-Editor)) -ceq "one more$typed") 'with the same one in front'
 Assert-Editor ($short -ccontains "one more$typed") 'with every letter that was typed during the update'
 Assert-Editor ($short -ccontains 'never saved' -and $short -ccontains 'clean') 'and text that has no file'
 Assert-Editor (!($kinds.Keys|Where-Object{(Get-FileHash "$files\$_").Hash -ne $was[$_]})) 'files are not written without being asked'
 # Save them all. Each has to hold exactly the old text and the new.
 foreach($i in 2..6){Send-Command 100 250 $i;Send-Command 4;Wait-App 300}
 $wrong=@($kinds.Keys|Where-Object{$n=$_;!(Wait-For {$b=[IO.MemoryStream]::new();$t=$kinds[$n].GetPreamble()+$kinds[$n].GetBytes("NEW $n "+$texts[$n]);(Get-FileHash "$files\$n").Hash -eq (Get-FileHash -InputStream ([IO.MemoryStream]::new([byte[]]$t))).Hash})})
 Assert-Editor (!$wrong) "unsaved changes in files of every kind are complete, up to 66 MB $wrong"
 }
 if($Part -eq 'wait'){
 # A message is open when the new version is ready.
 [Hub]::Wait=1000;Reset-It;Send-Text 'text';$first=$p;Push-Box;[void](Agree-It)
 [void][Probe]::PostMessage($h,0x8001,41,0);$w=Get-Message;Start-Sleep 5
 Assert-Editor ((Get-Now) -eq $fresh -and !$first.HasExited) 'the restart waits for an open message'
 Send-Key $w 27;Assert-Editor ($first.WaitForExit(10000)) 'and comes after it'
 Get-New;Assert-Editor ((Read-Text $e) -eq 'text') 'with the text'
 # Something that can't come back was started after agreeing.
 Reset-It;Send-Text 'text';Push-Box;[void](Agree-It);Send-Command 51;[void](Wait-For {(Get-Now) -eq $fresh});Start-Sleep 5
 Assert-Editor (!$p.HasExited -and (Test-Box)) 'a macro being recorded stops the restart'
 $first=$p;Push-Box;$said=Agree-It
 Assert-Editor ($said -eq "Restart to use SwiftPad ${next}?" -and $first.WaitForExit(10000)) 'until someone agrees to that too'
 Get-New
 # The disk refuses the unsaved text.
 [Hub]::Wait=0;Reset-It;Send-Text 'precious';Wait-App 2600
 $hold=[IO.File]::Open("$state\tabs\tabs.txt",'Open','Read','None');Send-Text ' words';Push-Box;[void](Agree-It);$w=Get-Message
 Assert-Editor ([Probe]::Text($w) -eq "Couldn't store your unsaved text" -and !$p.HasExited) 'text that can not be stored stops the restart'
 Close-Message;Close-Message;Wait-App 400;$hold.Close()
 Assert-Editor (!$p.HasExited -and (Read-Text $e) -eq 'precious words') 'and the window stays open with all of it'
 $first=$p;Push-Box;[void](Agree-It);Assert-Editor ($first.WaitForExit(10000)) 'later it works'
 Get-New;Assert-Editor ((Read-Text $e) -eq 'precious words') 'without losing a word'
 }
 if($Part -eq 'carry'){
 # Tabs also come back where SwiftPad usually forgets them.
 Reset-It 'off';Send-Text 'not remembered';[IO.File]::WriteAllText("$files\two.txt",'two')
 [void][Probe]::PostMessage($h,0x8001,1,0);Wait-App 300;Send-Text 'second tab';$first=$p
 Push-Box;[void](Agree-It);Assert-Editor ($first.WaitForExit(10000)) 'with remembering off it restarts without a question'
 Get-New;$all=@(Get-Tabs|ForEach-Object{Read-Text $_})
 Assert-Editor ($all.Count -eq 2 -and $all -ccontains 'not remembered' -and $all -ccontains 'second tab') 'and all tabs are back'
 Assert-Editor (!(Get-ChildItem $state -Filter 'tabs*') -and !(Test-Path "$state\restart.txt")) 'no copies stay behind'
 [void][Probe]::PostMessage($h,16,0,0);$w=Get-Message;Assert-Editor ($w -ne 0 -and !$p.HasExited) 'closing still asks about unsaved text'
 Send-Key $w 27;Stop-Editor
 # A second window next to the main one.
 Reset-It;Send-Text 'main';$main=$p;$p=Start-Process $exe -ArgumentList '--new',"`"$files\two.txt`"" -PassThru;$h=[Probe]::Opened($p.Id);Wait-App 500
 Send-Text 'extra ';$first=$p;[void](Wait-For {Test-Box});Push-Box;[void](Agree-It)
 Assert-Editor ($first.WaitForExit(10000) -and !$main.HasExited) 'an extra window restarts on its own'
 $p=$null;[void](Wait-For {$script:p=Get-Process SwiftPad -ErrorAction Ignore|Where-Object{$_.Path -eq $exe -and $_.Id -ne $main.Id}|Select-Object -First 1;$script:p});$h=[Probe]::Opened($p.Id);Wait-App 500
 Assert-Editor ((Read-Text (Get-Editor)) -ceq 'extra two' -and [IO.File]::ReadAllText("$files\two.txt") -eq 'two') 'with its own tabs and unsaved text'
 Stop-Editor;$p=$main
 }
}finally{if($p){Stop-Editor};Start-Sleep -Milliseconds 300;Remove-Item $app,"$app-new","$app.zip",$files -Recurse -Force -ErrorAction Ignore}
