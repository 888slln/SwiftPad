param([ValidateSet('all','edit','files','menu','keys','outline','column','replace')][string]$Part='all')
. "$PSScriptRoot\probe.ps1"
Add-Type 'using System;using System.Runtime.InteropServices;public class Win{[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindowEx(IntPtr p,IntPtr a,string c,string t);[DllImport("user32.dll")]public static extern int GetWindowThreadProcessId(IntPtr h,out int id);[DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr h);public static IntPtr Popup(int pid,string cls){IntPtr h=IntPtr.Zero;while((h=FindWindowEx(IntPtr.Zero,h,cls,null))!=IntPtr.Zero){int id;GetWindowThreadProcessId(h,out id);if(id==pid&&IsWindowVisible(h))return h;}return IntPtr.Zero;}[DllImport("user32.dll")]public static extern int GetMenuItemCount(IntPtr m);[DllImport("user32.dll")]public static extern int GetWindowLong(IntPtr h,int i);}'
function Assert-Editor($ok,$description){if(!$ok){throw "FAILED $description"};"PASS $description"}
function Send-Action($id,$wait=130){[void][Probe]::PostMessage($h,273,$id,0);Start-Sleep -Milliseconds $wait}
function Send-Text($s){foreach($c in $s.ToCharArray()){[void][Probe]::PostMessage($script:e,258,[int]$c,1)};Start-Sleep -Milliseconds 180}
function Get-Editor {[Probe]::Children($h,'Scintilla')[0]}
function Get-Text {
 $n=[Probe]::S($script:e,2006);-join(0..($n-1)|ForEach-Object{[char]([Probe]::S($script:e,2007,$_) -band 255)})
}
function Start-Editor($files){
 $script:p=Start-Process $swift -ArgumentList $files -PassThru
 Start-Sleep -Milliseconds 700
 $script:h=[Probe]::Opened($p.Id);$script:e=Get-Editor
}
function Stop-Editor {if(!$p.HasExited){$p.Kill();$p.WaitForExit()}}
$n="`n"
if($Part -in 'all','edit'){
 $path="$work\lines-$PID.txt"
 [IO.File]::WriteAllText($path,"pear  ${n}apple${n}pear  ${n}${n}fig$n")
 Start-Editor "`"$path`""
 try{
  Send-Action 27;Assert-Editor ((Get-Text) -eq "pear  ${n}apple${n}${n}fig$n") 'remove duplicate lines without a selection'
  Send-Action 26;Assert-Editor ((Get-Text) -eq "${n}apple${n}fig${n}pear  $n") 'sort keeps the final line break'
  Send-Action 315;Send-Action 313;Assert-Editor ((Get-Text) -eq "apple${n}fig${n}pear$n") 'remove blank lines and trailing space'
  Send-Action 312;Assert-Editor ((Get-Text) -eq "pear${n}fig${n}apple$n") 'reverse lines'
  Send-Action 2176;Assert-Editor ((Get-Text) -eq "apple${n}fig${n}pear$n") 'each command is one undo step'
  [void][Probe]::S($e,2025,0);Send-Action 318
  Assert-Editor ((Get-Text) -eq "apple fig${n}pear$n") 'join the next line'
  [void][Probe]::S($e,2160,0,9);Send-Action 319
  Assert-Editor ((Get-Text) -eq "Apple Fig${n}pear$n") 'title case'
  Send-Action 344;Assert-Editor ([Probe]::S($e,2140) -eq 1) 'read-only on'
  Send-Action 26;Assert-Editor ((Get-Text) -eq "Apple Fig${n}pear$n") 'read-only blocks line commands'
  Send-Action 344
 }finally{Stop-Editor}
 $path="$work\code-$PID.rs"
 [IO.File]::WriteAllText($path,"fn a() {$n    let velocity = 1;$n}$n")
 Start-Editor "`"$path`""
 try{
  Send-Action 325;Assert-Editor ((Get-Text).StartsWith('// fn a() {')) 'comment a line'
  Send-Action 325;Assert-Editor ((Get-Text).StartsWith('fn a() {')) 'uncomment a line'
  [void][Probe]::S($e,2025,8);[void][Probe]::PostMessage($e,256,13,1);Start-Sleep -Milliseconds 200
  Assert-Editor ((Get-Text).StartsWith("fn a() {$n    $n    let")) 'auto-indent after an opening bracket'
  Send-Text 'vel';Assert-Editor ([Probe]::S($e,2102) -ne 0) 'suggestions open after three letters'
  [void][Probe]::S($e,2104);Assert-Editor ((Get-Text).StartsWith("fn a() {$n    velocity$n")) 'suggestion inserted'
  Send-Text '}';[void][Probe]::S($e,2025,7);Send-Action 334
  Assert-Editor ([Probe]::S($e,2008) -gt 8) 'go to matching bracket'
  Send-Action 422;[void][Probe]::S($e,4003,0,-1);Assert-Editor ([Probe]::S($e,2010,0) -eq 11) 'pick a language from the menu'
  Send-Action 339 400;Assert-Editor ([Win]::Popup($p.Id,'SwiftPadPopup') -ne 0) 'summary dialog'
 }finally{Stop-Editor}
}
if($Part -in 'all','files'){
 $path="$work\ansi-$PID.txt"
 [IO.File]::WriteAllBytes($path,[byte[]](99,97,102,0xe9,13,10))
 $other="$work\tail-$PID.txt";[IO.File]::WriteAllText($other,"one$n")
 Start-Editor "`"$path`" `"$other`""
 try{
  Send-Action 375;[IO.File]::AppendAllText($other,"two$n");Start-Sleep -Milliseconds 1500
  Assert-Editor ((Get-Text) -eq "one${n}two$n") 'follow file changes'
  Assert-Editor ([Probe]::S($e,2008) -eq 8) 'following stays at the end'
  Send-Action 375
  Send-Action 7 250;$e=Get-Editor
  Assert-Editor ([Probe]::S($e,2006) -eq 7) 'ANSI text is decoded for editing'
  [void][Probe]::S($e,2025,0);Send-Text 'x';Save-File $path {Send-Action 4}
  $b=[IO.File]::ReadAllBytes($path)
  Assert-Editor ($b.Count -eq 7 -and $b[4] -eq 0xe9) 'ANSI bytes survive saving'
  Send-Action 307 300;$e=Get-Editor
  Assert-Editor ((Get-Text) -eq "one${n}two$n" -and [Probe]::S($e,2008) -eq 8) 'reopen closed tab at the same place'
  Assert-Editor ((Get-Content "$env:LOCALAPPDATA\SwiftPad\recent.txt")[0] -eq $other) 'recent files saved'
  Send-Action 303 400;Assert-Editor ([Probe]::S((Get-Editor),2006) -eq 0) 'close all leaves one empty tab'
  Send-Action 350 300;Assert-Editor ([Probe]::S((Get-Editor),2006) -eq 8) 'open a recent file'
  Send-Action 374 300;Assert-Editor ([Probe]::Children($h,'Scintilla').Count -eq 2) 'document map opens'
  Send-Action 374 300;Assert-Editor ([Probe]::Children($h,'Scintilla').Count -eq 1) 'document map closes'
  Send-Action 371 300;Assert-Editor (([Win]::GetWindowLong($h,-16) -band 0x40000) -eq 0) 'full screen'
  Send-Action 371 300;Assert-Editor (([Win]::GetWindowLong($h,-16) -band 0x40000) -ne 0) 'leave full screen'
  Assert-Editor ([Probe]::PostMessage([Probe]::Window($p.Id),16,0,0) -and $p.WaitForExit(10000)) 'clean exit'
 }finally{Stop-Editor}
}
if($Part -in 'all','menu'){
 Start-Editor 'src src/io.rs src/find.rs'
 try{
  function Get-Menu {$m=[Win]::Popup($p.Id,'#32768');if($m -eq 0){0}else{[Win]::GetMenuItemCount([IntPtr][Probe]::S($m,0x1e1))}}
  $at=47+65536*14
  [void][Probe]::PostMessage($h,513,1,$at);Start-Sleep -Milliseconds 400
  $file=Get-Menu;Assert-Editor ($file -gt 15) 'File menu opens on press'
  [void][Probe]::PostMessage($h,256,0x27,0);Start-Sleep -Milliseconds 400
  $edit=Get-Menu;Assert-Editor ($edit -gt 5 -and $edit -ne $file) 'Right arrow moves to the Edit menu'
  [void][Probe]::PostMessage($h,256,0x25,0);Start-Sleep -Milliseconds 400
  Assert-Editor ((Get-Menu) -eq $file) 'Left arrow moves back'
  [void][Probe]::PostMessage($h,256,0x1b,0);Start-Sleep -Milliseconds 300
  Assert-Editor ((Get-Menu) -eq 0) 'Escape closes the menu'
  [void][Probe]::PostMessage($h,517,0,250+65536*75);Start-Sleep -Milliseconds 400
  Assert-Editor ((Get-Menu) -eq 13) 'tab shortcut menu'
  [void][Probe]::PostMessage($h,256,0x1b,0);Start-Sleep -Milliseconds 300
  $size=(Get-Item src/io.rs).Length
  Assert-Editor ([Probe]::S((Get-Editor),2006) -eq $size) 'right-click selects the tab'
  [void][Probe]::PostMessage($h,513,1,240+65536*75);Start-Sleep -Milliseconds 150
  [void][Probe]::PostMessage($h,512,1,375+65536*75);Start-Sleep -Milliseconds 250
  [void][Probe]::PostMessage($h,514,0,375+65536*75);Start-Sleep -Milliseconds 200
  Send-Action 9 250
  Assert-Editor ([Probe]::S((Get-Editor),2006) -eq (Get-Item src/find.rs).Length) 'dragged tab is now last'
 }finally{Stop-Editor}
}
if($Part -in 'all','keys'){
 # Share key state with the test window instead of sending real keystrokes.
 Add-Type 'using System;using System.Runtime.InteropServices;public class Keys{[DllImport("kernel32.dll")]static extern int GetCurrentThreadId();[DllImport("user32.dll")]static extern int GetWindowThreadProcessId(IntPtr h,out int id);[DllImport("user32.dll")]static extern bool AttachThreadInput(int a,int b,bool on);[DllImport("user32.dll")]static extern bool SetKeyboardState(byte[] k);[DllImport("user32.dll")]static extern IntPtr SetFocus(IntPtr h);[DllImport("user32.dll")]static extern bool PostMessage(IntPtr h,int m,IntPtr w,IntPtr l);public static void Press(IntPtr h,int key,bool ctrl,bool shift){int id;int t=GetWindowThreadProcessId(h,out id),me=GetCurrentThreadId();AttachThreadInput(me,t,true);try{SetFocus(h);var k=new byte[256];if(ctrl)k[17]=k[162]=128;if(shift)k[16]=k[160]=128;SetKeyboardState(k);PostMessage(h,256,(IntPtr)key,(IntPtr)1);System.Threading.Thread.Sleep(220);SetKeyboardState(new byte[256]);}finally{AttachThreadInput(me,t,false);}}}'
 $path="$work\keys-$PID.rs"
 [IO.File]::WriteAllText($path,"alpha(1);${n}beta;${n}gamma;$n")
 Start-Editor "`"$path`""
 try{
  [Keys]::Press($e,81,$true,$false);Assert-Editor ((Get-Text).StartsWith('// alpha')) 'Ctrl+Q comments'
  [Keys]::Press($e,81,$true,$false);Assert-Editor ((Get-Text).StartsWith('alpha')) 'Ctrl+Q uncomments'
  [Keys]::Press($e,40,$true,$true);Assert-Editor ((Get-Text).StartsWith("beta;${n}alpha")) 'Ctrl+Shift+Down moves the line'
  [Keys]::Press($e,38,$true,$true);Assert-Editor ((Get-Text).StartsWith("alpha(1);${n}beta")) 'Ctrl+Shift+Up moves it back'
  [Keys]::Press($e,68,$true,$false);Assert-Editor ((Get-Text).StartsWith("alpha(1);${n}alpha(1);")) 'Ctrl+D duplicates'
  [Keys]::Press($e,76,$true,$true);Assert-Editor ((Get-Text) -eq "alpha(1);${n}beta;${n}gamma;$n") 'Ctrl+Shift+L deletes a line'
  [Keys]::Press($e,74,$true,$false);Assert-Editor ((Get-Text).StartsWith("alpha(1); beta;$n")) 'Ctrl+J joins lines'
  [Keys]::Press($e,90,$true,$false);Assert-Editor ((Get-Text) -eq "alpha(1);${n}beta;${n}gamma;$n") 'Ctrl+Z undoes'
  [void][Probe]::S($e,2160,0,5);[Keys]::Press($e,85,$true,$true);Assert-Editor ((Get-Text).StartsWith('ALPHA')) 'Ctrl+Shift+U makes uppercase'
  $z=[Probe]::S($e,2374);[Keys]::Press($e,187,$true,$false);Assert-Editor ([Probe]::S($e,2374) -eq $z+1) 'Ctrl+Plus zooms in'
  [Keys]::Press($e,48,$true,$false);Assert-Editor ([Probe]::S($e,2374) -eq 0) 'Ctrl+0 resets zoom'
  Save-File $path {[Keys]::Press($e,83,$true,$false)};Assert-Editor ([IO.File]::ReadAllText($path).StartsWith('ALPHA')) 'Ctrl+S saves'
  [Keys]::Press($e,70,$true,$false);Assert-Editor ([Probe]::Children($h,'Edit').Count -eq 1) 'Ctrl+F opens Find'
  [Keys]::Press($e,27,$false,$false);Assert-Editor ([Probe]::Children($h,'Edit').Count -eq 0) 'Escape closes Find'
  [Keys]::Press($e,87,$true,$false);[Keys]::Press((Get-Editor),84,$true,$true)
  $e=Get-Editor;Assert-Editor ((Get-Text).StartsWith('ALPHA')) 'Ctrl+W then Ctrl+Shift+T reopens the tab'
 }finally{Stop-Editor}
}
function Set-Field($i,$s){$b=[Probe]::Children($h,'Edit')[$i];[void][Probe]::S($b,177,0,-1);foreach($c in $s.ToCharArray()){[void][Probe]::PostMessage($b,258,[int]$c,1)};Start-Sleep -Milliseconds 150}
function Get-Dialog {foreach($i in 1..40){$w=[Win]::Popup($p.Id,'SwiftPadPopup');if($w -ne 0){return $w};Start-Sleep -Milliseconds 100};throw 'FAILED no dialog appeared'}
function Send-Answer($id){[void][Probe]::PostMessage((Get-Dialog),273,$id,0);Start-Sleep -Milliseconds 700}
if($Part -in 'all','outline'){
 $path="$work\list-$PID.rs"
 [IO.File]::WriteAllText($path,"struct A;${n}fn one() {$n}$n"+("// note$n"*80)+"fn two() {$n}$n")
 Start-Editor "`"$path`""
 try{
  $before=@([Probe]::Children($h,'ListBox')).Count
  Send-Action 500 400;$list=@([Probe]::Children($h,'ListBox'))[-1]
  Assert-Editor (@([Probe]::Children($h,'ListBox')).Count -eq $before+1) 'function list opens'
  Assert-Editor ([Probe]::S($list,395) -eq 3) 'lists types and functions'
  Assert-Editor ([Probe]::S($list,392) -eq 0) 'marks where the caret is'
  [void][Probe]::S($list,390,2);Send-Action 501 300
  Assert-Editor ([Probe]::S($e,2166,[Probe]::S($e,2008)) -eq 83) 'click goes to the function'
  [void][Probe]::S($e,2025,0);Send-Text "fn zero() {}$n";Start-Sleep -Milliseconds 800
  Assert-Editor ([Probe]::S($list,395) -eq 4) 'list follows typing'
  Send-Action 413 700
  Assert-Editor (@([Probe]::Children($h,'ListBox')).Count -eq $before) 'explains languages without functions'
  Send-Action 500;Assert-Editor (!$p.HasExited) 'function list closes'
 }finally{Stop-Editor}
}
if($Part -in 'all','column'){
 $path="$work\column-$PID.txt"
 [IO.File]::WriteAllText($path,"aaaa`r${n}b${n}cccc$n")
 Start-Editor "`"$path`""
 try{
  [void][Probe]::S($e,2025,2);Send-Action 502
  Assert-Editor (@([Probe]::Children($h,'Edit')).Count -eq 3) 'column editor opens'
  Set-Field 0 '|';Send-Action 61 300
  Assert-Editor ((Get-Text) -eq "aa|aa`r${n}b |${n}cc|cc$n") 'text on every line, line breaks kept'
  Assert-Editor (@([Probe]::Children($h,'Edit')).Count -eq 0) 'column editor closes after use'
  Send-Action 2176;Assert-Editor ((Get-Text) -eq "aaaa`r${n}b${n}cccc$n") 'one undo step'
  [void][Probe]::S($e,2025,0);Send-Action 502;Set-Field 1 '9';Set-Field 2 '1'
  [void][Probe]::S(@([Probe]::Children($h,'Button')|Where-Object{[Win]::GetWindowLong($_,-12) -eq 69})[0],245,0);Start-Sleep -Milliseconds 150
  Send-Action 63 300
  Assert-Editor ((Get-Text) -eq "09aaaa`r${n}10b${n}11cccc$n") 'numbers with leading zeros'
  Send-Action 2176
  [void][Probe]::S($e,2590,1);[void][Probe]::S($e,2588,[Probe]::S($e,2167,2)+3)
  Send-Action 502;Set-Field 0 'X';Send-Action 61 300
  Assert-Editor ((Get-Text) -eq "aXa`r${n}bX${n}cXc$n") 'replaces a column selection'
 }finally{Stop-Editor}
}
if($Part -in 'all','replace'){
 $dir="$work\swap-$PID";[void][IO.Directory]::CreateDirectory("$dir\sub")
 $latin=[byte[]](99,97,102,0xe9,32,111,108,100)
 [IO.File]::WriteAllText("$dir\open.txt","old and old$n");[IO.File]::WriteAllText("$dir\busy.txt","old$n")
 [IO.File]::WriteAllBytes("$dir\sub\latin.txt",$latin);[IO.File]::WriteAllText("$dir\other.txt","nothing")
 # Reads without getting in the way of a file that's being replaced.
 function Read-Raw($f){
  $s=[IO.File]::Open("$dir\$f",'Open','Read','ReadWrite,Delete')
  try{$m=[IO.MemoryStream]::new();$s.CopyTo($m);,$m.ToArray()}finally{$s.Dispose()}
 }
 function Read-File($f){[Text.Encoding]::UTF8.GetString((Read-Raw $f))}
 function Read-Bytes($f){(Read-Raw $f) -join ','}
 # A busy disk can take a while, so this allows up to ten seconds.
 function Assert-Soon([scriptblock]$test,$description){
  foreach($i in 1..100){if(& $test){break};Start-Sleep -Milliseconds 100}
  $open=[Win]::Popup($p.Id,'SwiftPadPopup') -ne 0
  Assert-Editor (& $test) "$description$(if($open){' (a message is open)'})"
 }
 Start-Editor "`"$dir`" `"$dir\busy.txt`" `"$dir\open.txt`""
 try{
  Send-Action 100;[void][Probe]::PostMessage($h,0x8001,100,1);Start-Sleep -Milliseconds 300
  $e=Get-Editor;Send-Text 'mine ';Assert-Editor ((Get-Text).StartsWith('mine old')) 'one file has unsaved changes'
  Send-Action 505;Set-Field 0 'old';Set-Field 1 'new'
  Send-Action 61 900;$list=@([Probe]::Children($h,'ListBox'))[0]
  Assert-Editor ([Probe]::S($list,395) -eq 3) 'find all lists the matching files'
  Assert-Editor ((Read-File 'open.txt') -eq "old and old$n") 'finding changes nothing'
  Send-Action 63 600;Send-Answer 7
  Assert-Editor ((Read-File 'open.txt') -eq "old and old$n") 'answering No changes nothing'
  Send-Action 63 600;Send-Answer 6
  Assert-Soon {(Read-File 'open.txt') -eq "new and new$n"} 'replaces in an open file'
  Assert-Soon {(Read-Bytes 'sub\latin.txt') -eq '99,97,102,233,32,110,101,119'} 'keeps the encoding in subfolders'
  Assert-Editor ((Read-File 'busy.txt') -eq "old$n") 'leaves files with unsaved changes alone'
  Assert-Editor ((Get-Text).StartsWith('mine old')) 'unsaved text is still there'
  [void][Probe]::PostMessage($h,0x8001,100,2);Start-Sleep -Milliseconds 300;$e=Get-Editor
  Assert-Soon {(Get-Text) -eq "new and new$n"} 'open tab shows the new text'
  Send-Action 508 500;Send-Answer 6
  Assert-Soon {(Read-File 'open.txt') -eq "old and old$n"} 'undo restores the file'
  Assert-Soon {(Read-Bytes 'sub\latin.txt') -eq ($latin -join ',')} 'undo restores the exact bytes'
  Assert-Soon {(Get-Text) -eq "old and old$n"} 'open tab shows the restored text'
 }finally{Stop-Editor}
}
