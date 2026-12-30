# The find and replace popup: searching while typing, options, all tabs and earlier texts.
. "$PSScriptRoot\probe.ps1"
Add-Type 'using System;using System.Runtime.InteropServices;
// Holds a file back for a while: a program that opens it has to wait, as on a very slow disk.
public class Hold{
 [DllImport("kernel32.dll",CharSet=CharSet.Unicode)]static extern IntPtr CreateFile(string n,uint a,int s,IntPtr p,int c,int f,IntPtr t);
 [DllImport("kernel32.dll")]static extern bool DeviceIoControl(IntPtr h,int c,IntPtr i,int n,IntPtr o,int m,IntPtr r,long[] v);
 [DllImport("kernel32.dll")]static extern bool CloseHandle(IntPtr h);
 static IntPtr file;static readonly long[] state=GC.AllocateArray<long>(4,true);
 public static void On(string f,int ms){file=CreateFile(f,0x80000000,7,IntPtr.Zero,3,0x40000000,IntPtr.Zero);DeviceIoControl(file,0x90000,IntPtr.Zero,0,IntPtr.Zero,0,IntPtr.Zero,state);System.Threading.Tasks.Task.Delay(ms).ContinueWith(t=>CloseHandle(file));}
}
public class Move{[DllImport("user32.dll")]public static extern bool SetWindowPos(IntPtr h,IntPtr a,int x,int y,int w,int t,int f);}'
function Set-Field($i,$text){[void][Probe]::SetWindowText(@(Get-Fields)[$i],$text);Wait-App 150}
function Get-Text{$e=Get-Editor;$n=[Probe]::S($e,2006);if(!$n){return ''};-join(0..($n-1)|ForEach-Object{[char]([Probe]::S($e,2007,$_) -band 255)})}
function Get-Spot{$e=Get-Editor;"$([Probe]::S($e,2143))-$([Probe]::S($e,2145))"}
function Assert-Text($text,$description){$now=Get-Text;Assert-Editor ($now -ceq $text) $(if($now -ceq $text){$description}else{"$description, but found: $([regex]::Escape($now))"})}
function Reset-Text{while([Probe]::S((Get-Editor),2174)){Send-Command 2176}}
$one="$work\one-$PID.txt";$two="$work\two-$PID.txt"
$text="old Older OLD`r`nname = value`r`nold end`r`n"
[IO.File]::WriteAllText($one,$text);[IO.File]::WriteAllText($two,"an old one`r`n")
# Earlier texts are kept with the tabs.
[IO.File]::WriteAllText("$env:LOCALAPPDATA\SwiftPad\settings.txt",'remember=on')
$p=Start-Process $swift -ArgumentList "`"$two`" `"$one`"" -PassThru
try{
 Wait-App 600;$h=[Probe]::Opened($p.Id)
 Send-Command 11;$find,$with=Get-Fields
 Set-Field 0 'o';Assert-Editor ((Get-Spot) -eq '0-1') 'the first match shows up while typing'
 Set-Field 0 'olde';Assert-Editor ((Get-Spot) -eq '4-8') 'and moves on with the next letters'
 Set-Field 0 'old';Assert-Editor ((Get-Spot) -eq '0-3') 'or back again'
 Send-Command 61;Assert-Editor ((Get-Spot) -eq '4-7') 'next'
 Send-Command 21;Send-Command 21;Assert-Editor ((Get-Spot) -eq '29-32') 'previous goes on from the end'
 Send-Command 89;Send-Command 61;Assert-Editor ((Get-Spot) -eq '29-32') 'unless that is off'
 Send-Command 89;Send-Command 61;Send-Command 68;Send-Command 61
 Assert-Editor ((Get-Spot) -eq '10-13') 'whole words'
 Send-Command 65;Assert-Editor ((Get-Spot) -eq '29-32') 'match case'
 Send-Command 65;Send-Command 68

 Set-Field 1 'new';Send-Command 86;Send-Command 63
 Assert-Text "new Newer NEW`r`nname = value`r`nnew end`r`n" 'replace all and keep the capitals'
 Send-Command 86;Reset-Text;Assert-Text $text 'one step to undo'

 Send-Command 66;Set-Field 0 '(\w+) = (\w+)';Set-Field 1 '$2 = \U$1';Send-Command 62
 Assert-Text "old Older OLD`r`nvalue = NAME`r`nold end`r`n" 'groups of a regular expression'
 Reset-Text;Set-Field 0 '\n\w';Set-Field 1 ' $&';Send-Command 63
 Assert-Text "old Older OLD `r`nname = value `r`nold end`r`n" 'patterns across lines'
 Reset-Text;Set-Field 0 '(';Send-Command 63;Assert-Text $text 'a mistake in a pattern changes nothing'
 Send-Command 80;Set-Field 0 'd\r\n';Set-Field 1 '\t';Send-Command 63
 Assert-Text "old Older OL`tname = value`r`nold en`t" 'line breaks and tabs without a pattern'
 Send-Command 80;Reset-Text;Send-Command 67

 [void][Probe]::S((Get-Editor),2160,4,20);Send-Command 11;Set-Field 0 'old';Set-Field 1 'X';Send-Command 63
 Assert-Text "old Xer X`r`nname = value`r`nold end`r`n" 'only in the selected lines'
 Send-Command 81;Send-Command 63
 Assert-Text "X Xer X`r`nname = value`r`nX end`r`n" 'everywhere again'
 Reset-Text

 Send-Command 91;$e=Get-Editor
 Assert-Editor ([Probe]::S($e,2570) -eq 4) 'selects all matches'
 Send-Command 93
 Assert-Editor ([Probe]::S($e,2046,0) -and ![Probe]::S($e,2046,1) -and [Probe]::S($e,2046,2)) 'bookmarks their lines'
 Send-Command 85
 Assert-Editor ([Probe]::Text($find) -eq 'X' -and [Probe]::Text($with) -eq 'old') 'swaps the two texts'
 Send-Command 85

 [void][Probe]::S((Get-Editor),2025,18);Set-Field 0 'ol';Assert-Editor ((Get-Spot) -eq '29-31') 'a search starts at the caret'
 [void][Probe]::S((Get-Editor),2025,0);Set-Field 0 'old';[Probe]::Press($find,9);[Probe]::Press($with,13)
 Assert-Editor ((Get-Text).StartsWith('X Older')) 'Enter in the second field replaces'
 Reset-Text;[Probe]::Press($with,13,'c');Assert-Editor ((Get-Text).StartsWith('X Xer X')) 'and with Ctrl all of them'
 Reset-Text;[Probe]::Press($find,67,'a');[Probe]::Press($find,13);$spots=Get-Spot;[Probe]::Press($find,13);$spots+=" $(Get-Spot)";[Probe]::Press($find,67,'a')
 Assert-Editor ($spots -in '0-3 29-32','29-32 0-3') 'Alt+C matches the case'
 [Probe]::Press($find,13,'a');Assert-Editor ([Probe]::S((Get-Editor),2570) -eq 4) 'Alt+Enter selects all matches'
 Send-Command 11
 Send-Command 87 400;[void][Probe]::PostMessage([Probe]::Popup($p.Id,'SwiftPadPopup'),273,7,0);Wait-App 400
 Assert-Text $text 'answering No leaves all tabs alone'
 Send-Command 87 400;[void][Probe]::PostMessage([Probe]::Popup($p.Id,'SwiftPadPopup'),273,6,0);Wait-App 400
 Assert-Text "X Xer X`r`nname = value`r`nX end`r`n" 'replaces in this tab'
 Reset-Text;[void][Probe]::PostMessage($h,0x8001,100,1);Wait-App 250
 Assert-Text "an X one`r`n" 'and in the other one'
 Reset-Text

 # The popup moves with the window and never covers the match.
 Send-Command 67;Send-Command 10;$w=[Probe]::Popup($p.Id,'SwiftPadPrompt');$a=[Probe]::Box($h);$b=[Probe]::Box($w)
 [void][Move]::SetWindowPos($h,0,$a[0]-40,$a[1]+30,0,0,0x15);Wait-App 200;$c=[Probe]::Box($w)
 Assert-Editor ("$($c[0]-$b[0]) $($c[1]-$b[1])" -eq '-40 30') 'the popup moves with the window'
 $e=Get-Editor;[void][Probe]::S($e,2025,0)
 [void][Move]::SetWindowPos($w,0,[Probe]::Box($e)[0]+20,[Probe]::Box($e)[1],0,0,0x15);[void][Probe]::PostMessage($w,0x232,0,0)
 Set-Field 0 'one';$c=[Probe]::Box($w)
 Assert-Editor ($c[1] -gt [Probe]::Box($e)[1]+[Probe]::S($e,2279)) 'and never covers the match'
 # A click on the count is a click in the field, and one next to it moves the popup.
 $f=[Probe]::Box(@(Get-Fields)[0]);$x=$f[2]+40;$y=$f[1]+8
 Assert-Editor ([Probe]::S($w,0x84,0,($y -shl 16) -bor $x) -eq 1 -and [Probe]::S($w,0x84,0,(($c[1]+10) -shl 16) -bor ($c[2]-200)) -eq 2) 'the popup is dragged by its empty parts'
 [void][Probe]::PostMessage($w,16,0,0);Wait-App 200
 Assert-Editor (![Probe]::IsWindowVisible($w)) 'its close button works'
 # Going to a line doesn't change what F3 looks for.
 Send-Command 12;Set-Field 0 '2';Send-Command 61;$line=[Probe]::S($e,2166,[Probe]::S($e,2008))
 Send-Command 10;Assert-Editor ($line -eq 1 -and [Probe]::Text(@(Get-Fields)[0]) -eq 'one') 'going to a line keeps the text to find'
 Send-Command 67

 Send-Command 11;Set-Field 0 '';[Probe]::Press($find,38);$last=[Probe]::Text($find);[Probe]::Press($find,38)
 Assert-Editor ($last -eq 'old' -and [Probe]::Text($find) -eq 'd\r\n') 'the arrow keys bring back earlier texts'
 $kept=[IO.File]::ReadAllLines("$env:LOCALAPPDATA\SwiftPad\searches.txt")
 Assert-Editor ($kept[0] -eq "find`told" -and $kept -contains "replace`tX") 'they are kept for the next start'
 # Writing them down can take a while, and nothing waits for that.
 Set-Field 0 'one';Set-Field 1 'three';$before=Get-Text;[Hold]::On("$env:LOCALAPPDATA\SwiftPad\searches.txt",4000)
 $w=[Diagnostics.Stopwatch]::StartNew();[void][Probe]::PostMessage($h,0x8001,63,0)
 while((Get-Text) -eq $before -and $w.ElapsedMilliseconds -lt 9000){Start-Sleep -Milliseconds 20}
 $took=$w.ElapsedMilliseconds;Assert-Editor ($took -lt 3000) "a slow disk does not hold up replacing ($took ms)"
 Start-Sleep -Milliseconds ([math]::Max(0,4300-$took));Wait-App 200
 Assert-Editor ([IO.File]::ReadAllLines("$env:LOCALAPPDATA\SwiftPad\searches.txt") -contains "replace`tthree") 'and the texts are written down later'
 Send-Command 94;Assert-Editor (!(Test-Path "$env:LOCALAPPDATA\SwiftPad\searches.txt")) 'and can be cleared'
 [void][Probe]::PostMessage($h,16,0,0);Assert-Editor ($p.WaitForExit(10000)) 'clean exit'
}finally{if(!$p.HasExited){$p.Kill()};Remove-Item $one,$two}
