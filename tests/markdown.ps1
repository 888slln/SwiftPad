# Markdown with its formatting: what is hidden, what the caret shows, and that the text stays the same.
. "$PSScriptRoot\probe.ps1"
Add-Type 'using System;using System.Runtime.InteropServices;public class Hold{[DllImport("user32.dll")]static extern int GetWindowThreadProcessId(IntPtr h,out int id);[DllImport("kernel32.dll")]static extern int GetCurrentThreadId();[DllImport("user32.dll")]static extern bool AttachThreadInput(int a,int b,bool on);[DllImport("user32.dll")]static extern bool SetKeyboardState(byte[] k);
[DllImport("user32.dll")]static extern bool PostMessage(IntPtr h,int m,IntPtr w,IntPtr l);[DllImport("user32.dll")]static extern IntPtr SendMessage(IntPtr h,int m,IntPtr w,IntPtr l);
// Move the caret as a mouse button that stays down would, and return a style from before it is up.
public static long Mouse(IntPtr h,int to,int at){int id,t=GetWindowThreadProcessId(h,out id),me=GetCurrentThreadId();AttachThreadInput(me,t,true);try{var k=new byte[256];k[1]=128;SetKeyboardState(k);PostMessage(h,2025,(IntPtr)to,IntPtr.Zero);System.Threading.Thread.Sleep(900);var v=SendMessage(h,2010,(IntPtr)at,IntPtr.Zero).ToInt64();SetKeyboardState(new byte[256]);return v;}finally{AttachThreadInput(me,t,false);}}}'
function Get-Style($part,$more=0){[Probe]::S($e,2010,$text.IndexOf($part)+$more)}
function Get-Text{$n=[Probe]::S($e,2006);-join(0..$n|Where-Object{$_ -lt $n}|ForEach-Object{[char][Probe]::S($e,2007,$_,0)})}
function Move-To($at){[void][Probe]::S($e,2025,$at);Wait-App 200}
function Start-With($files){$script:p=Start-Process $swift -ArgumentList $files -PassThru;$script:h=[Probe]::Opened($p.Id);$script:e=Get-Editor;Wait-App 400}
$settings="$env:LOCALAPPDATA\SwiftPad\settings.txt"
$text="# Title`nSome **bold** and *slanted* text`n`n- item`n`n``````py`n**code**`n```````n`n---`nlast`n"
$file="$work\markdown-$PID.md";[IO.File]::WriteAllText($file,$text)
$other="$work\markdown-$PID.txt";[IO.File]::WriteAllText($other,$text)
try{
 Start-With "`"$file`""
 Assert-Editor ([Probe]::S($e,4002) -eq 98 -and (Get-Style '**') -eq 2) 'a file opens as source'
 [Probe]::Press($e,120);Wait-App 300
 Assert-Editor ((Get-Style '**') -eq 40 -and [Probe]::S($e,2491,40) -eq 0) 'F9 hides the symbols'
 Assert-Editor ((Get-Style 'Title') -eq 8 -and (Get-Style 'bold') -eq 1 -and (Get-Style 'slanted') -eq 2 -and (Get-Style '- item') -eq 42) 'and shows what they mean'
 Assert-Editor ((Get-Style '**code') -eq 48 -and (Get-Style '---') -eq 40 -and [Probe]::S($e,2046,9) -ne 0) 'code keeps its stars, and a rule is a line'
 Assert-Editor ((Get-Text) -eq $text -and [Probe]::S($e,2159) -eq 0) 'the text is the same and nothing is unsaved'
 Assert-Editor ((Get-Content $settings) -contains 'markdown=on') 'the choice is saved'
 Move-To ($text.IndexOf('bold')+2)
 Assert-Editor ((Get-Style '**') -eq 41 -and (Get-Style '*slanted') -eq 40) 'the caret shows the symbols around it'
 Move-To $text.IndexOf('last')
 Assert-Editor ((Get-Style '**') -eq 40) 'and hides them when it leaves'
 $held=[Hold]::Mouse($e,$text.IndexOf('bold')+2,$text.IndexOf('**'));Start-Sleep -Milliseconds 900
 Assert-Editor ($held -eq 40 -and (Get-Style '**') -eq 41) 'nothing moves while a mouse button is down'
 Move-To ($text.IndexOf('item')+1);[Probe]::Press($e,66,'c');Wait-App 200
 Assert-Editor ((Get-Text) -eq $text.Replace('item','**item**')) 'Ctrl+B makes a word bold'
 [Probe]::Press($e,73,'c');Wait-App 200
 Assert-Editor ((Get-Text) -eq $text.Replace('item','***item***')) 'Ctrl+I makes it italic too'
 [Probe]::Press($e,66,'c');Wait-App 200;[Probe]::Press($e,73,'c');Wait-App 200
 Assert-Editor ((Get-Text) -eq $text) 'and both take it back'
 [void][Probe]::S($e,2160,2,$text.IndexOf(' text'));[Probe]::Press($e,73,'c');Wait-App 200
 Assert-Editor ((Get-Text).StartsWith("# *Title*`n*Some **bold** and *slanted**")) 'several lines each get their own'
 while([Probe]::S($e,2174)){[void][Probe]::S($e,2176)};Wait-App 200
 Assert-Editor ((Get-Text) -eq $text) 'undo brings the text back'
 $last=$text.IndexOf('last');[void][Probe]::S($e,2025,$text.Length);foreach($c in 61,61,61){[void][Probe]::PostMessage($e,258,$c,1)};Wait-App 400
 Assert-Editor ((Get-Style 'last') -eq 8) 'a line of = makes a heading of the line above'
 [void][Probe]::S($e,2176);Wait-App 300
 Assert-Editor ((Get-Style 'last') -eq 0) 'and no longer without it'
 Send-Command 374 500
 Assert-Editor (!$p.HasExited -and (Get-Style '**') -eq 40) 'the document map leaves it alone'
 Send-Command 374
 Stop-Editor
 Start-With "`"$file`" `"$other`""
 Assert-Editor ([Probe]::S($e,2010,2) -eq 0 -and [Probe]::S($e,4002) -eq 0) 'a text file has no formatting'
 [Probe]::Press($e,120);Wait-App 200
 Assert-Editor ((Get-Content $settings) -contains 'markdown=on') 'and F9 does nothing there'
 Send-Command 377;$e=Get-Editor;Wait-App 200
 Assert-Editor ((Get-Style '**') -eq 40) 'the next start shows it formatted'
 Send-Command 514 700
 $both=[Probe]::Children($h,'Scintilla')
 Assert-Editor ($both.Count -ge 2 -and !($both|Where-Object{[Probe]::S($_,2010,$text.IndexOf('**')) -eq 40})) 'comparing shows the source'
 Send-Command 514 500;$e=Get-Editor
 $e=[Probe]::Children($h,'Scintilla')[0];if([Probe]::S($e,2010,$text.IndexOf('**')) -ne 40){Send-Command 377;$e=Get-Editor;Wait-App 200}
 Assert-Editor ((Get-Style '**') -eq 40) 'and the formatting is back afterwards'
 [Probe]::Press($e,120);Wait-App 300
 Assert-Editor ([Probe]::S($e,4002) -eq 98 -and (Get-Style '**') -eq 2 -and [Probe]::S($e,2046,9) -eq 0) 'F9 goes back to the source'
 Stop-Editor
 Assert-Editor ([IO.File]::ReadAllText($file) -eq $text) 'the file is unchanged'
}finally{Stop-Editor;Remove-Item $file,$other -ErrorAction Ignore}
