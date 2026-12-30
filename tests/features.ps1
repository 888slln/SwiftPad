param([ValidateSet('all','edit','files','menu','keys','outline','column','replace')][string]$Part='all')
. "$PSScriptRoot\probe.ps1"
Add-Type 'using System;using System.Runtime.InteropServices;public class Win{[DllImport("user32.dll")]public static extern int GetMenuItemCount(IntPtr m);[DllImport("user32.dll")]public static extern int GetWindowLong(IntPtr h,int i);}'
function Send-Text($s){foreach($c in $s.ToCharArray()){[void][Probe]::PostMessage($script:e,258,[int]$c,1)};Start-Sleep -Milliseconds 180}
function Get-Text {
 $n=[Probe]::S($script:e,2006);-join(0..($n-1)|ForEach-Object{[char]([Probe]::S($script:e,2007,$_) -band 255)})
}
function Start-Editor($files){
 $script:p=Start-Process $swift -ArgumentList $files -PassThru
 Start-Sleep -Milliseconds 700
 $script:h=[Probe]::Opened($p.Id);$script:e=Get-Editor
}
$n="`n"
if($Part -in 'all','edit'){
 $path="$work\lines-$PID.txt"
 [IO.File]::WriteAllText($path,"pear  ${n}apple${n}pear  ${n}${n}fig$n")
 Start-Editor "`"$path`""
 try{
  Send-Command 27;Assert-Editor ((Get-Text) -eq "pear  ${n}apple${n}${n}fig$n") 'remove duplicate lines without a selection'
  Send-Command 26;Assert-Editor ((Get-Text) -eq "${n}apple${n}fig${n}pear  $n") 'sort keeps the final line break'
  Send-Command 315;Send-Command 313;Assert-Editor ((Get-Text) -eq "apple${n}fig${n}pear$n") 'remove blank lines and trailing space'
  Send-Command 312;Assert-Editor ((Get-Text) -eq "pear${n}fig${n}apple$n") 'reverse lines'
  Send-Command 2176;Assert-Editor ((Get-Text) -eq "apple${n}fig${n}pear$n") 'each command is one undo step'
  [void][Probe]::S($e,2025,0);Send-Command 318
  Assert-Editor ((Get-Text) -eq "apple fig${n}pear$n") 'join the next line'
  [void][Probe]::S($e,2160,0,9);Send-Command 319
  Assert-Editor ((Get-Text) -eq "Apple Fig${n}pear$n") 'title case'
  Send-Command 344;Assert-Editor ([Probe]::S($e,2140) -eq 1) 'read-only on'
  Send-Command 26;Assert-Editor ((Get-Text) -eq "Apple Fig${n}pear$n") 'read-only blocks line commands'
  Send-Command 344
 }finally{Stop-Editor}
 $path="$work\code-$PID.rs"
 [IO.File]::WriteAllText($path,"fn a() {$n    let velocity = 1;$n}$n")
 Start-Editor "`"$path`""
 try{
  Send-Command 325;Assert-Editor ((Get-Text).StartsWith('// fn a() {')) 'comment a line'
  Send-Command 325;Assert-Editor ((Get-Text).StartsWith('fn a() {')) 'uncomment a line'
  [void][Probe]::S($e,2025,8);[void][Probe]::PostMessage($e,256,13,1);Start-Sleep -Milliseconds 200
  Assert-Editor ((Get-Text).StartsWith("fn a() {$n    $n    let")) 'auto-indent after an opening bracket'
  Send-Text 'vel';Assert-Editor ([Probe]::S($e,2102) -ne 0) 'suggestions open after three letters'
  [void][Probe]::S($e,2104);Assert-Editor ((Get-Text).StartsWith("fn a() {$n    velocity$n")) 'suggestion inserted'
  Send-Text '}';[void][Probe]::S($e,2025,7);Send-Command 334
  Assert-Editor ([Probe]::S($e,2008) -gt 8) 'go to matching bracket'
  Send-Command 422;[void][Probe]::S($e,4003,0,-1);Assert-Editor ([Probe]::S($e,2010,0) -eq 11) 'pick a language from the menu'
  Send-Command 339 400;Assert-Editor ([Probe]::Popup($p.Id,'SwiftPadPopup') -ne 0) 'summary dialog'
 }finally{Stop-Editor}
}
if($Part -in 'all','files'){
 $path="$work\ansi-$PID.txt"
 [IO.File]::WriteAllBytes($path,[byte[]](99,97,102,0xe9,13,10))
 $other="$work\tail-$PID.txt";[IO.File]::WriteAllText($other,"one$n")
 Start-Editor "`"$path`" `"$other`""
 try{
  Send-Command 375;[IO.File]::AppendAllText($other,"two$n");Start-Sleep -Milliseconds 1500
  Assert-Editor ((Get-Text) -eq "one${n}two$n") 'follow file changes'
  Assert-Editor ([Probe]::S($e,2008) -eq 8) 'following stays at the end'
  Send-Command 375
  Send-Command 7 250;$e=Get-Editor
  Assert-Editor ([Probe]::S($e,2006) -eq 7) 'ANSI text is decoded for editing'
  [void][Probe]::S($e,2025,0);Send-Text 'x';Save-File $path {Send-Command 4}
  $b=[IO.File]::ReadAllBytes($path)
  Assert-Editor ($b.Count -eq 7 -and $b[4] -eq 0xe9) 'ANSI bytes survive saving'
  Send-Command 307 300;$e=Get-Editor
  Assert-Editor ((Get-Text) -eq "one${n}two$n" -and [Probe]::S($e,2008) -eq 8) 'reopen closed tab at the same place'
  Assert-Editor ((Get-Content "$env:LOCALAPPDATA\SwiftPad\recent.txt")[0] -eq $other) 'recent files saved'
  Send-Command 303 400;Assert-Editor ([Probe]::S((Get-Editor),2006) -eq 0) 'close all leaves one empty tab'
  Send-Command 350 300;Assert-Editor ([Probe]::S((Get-Editor),2006) -eq 8) 'open a recent file'
  Send-Command 374 300;Assert-Editor ([Probe]::Children($h,'Scintilla').Count -eq 2) 'document map opens'
  Send-Command 374 300;Assert-Editor ([Probe]::Children($h,'Scintilla').Count -eq 1) 'document map closes'
  Send-Command 371 300;Assert-Editor (([Win]::GetWindowLong($h,-16) -band 0x40000) -eq 0) 'full screen'
  Send-Command 371 300;Assert-Editor (([Win]::GetWindowLong($h,-16) -band 0x40000) -ne 0) 'leave full screen'
  Assert-Editor ([Probe]::PostMessage([Probe]::Window($p.Id),16,0,0) -and $p.WaitForExit(10000)) 'clean exit'
 }finally{Stop-Editor}
}
if($Part -in 'all','menu'){
 Start-Editor 'src src/io.rs src/find.rs'
 try{
  function Get-Menu {$m=[Probe]::Popup($p.Id,'#32768');if($m -eq 0){0}else{[Win]::GetMenuItemCount([IntPtr][Probe]::S($m,0x1e1))}}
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
  Assert-Editor ((Get-Menu) -eq 14) 'tab shortcut menu'
  [void][Probe]::PostMessage($h,256,0x1b,0);Start-Sleep -Milliseconds 300
  $size=(Get-Item src/io.rs).Length
  Assert-Editor ([Probe]::S((Get-Editor),2006) -eq $size) 'right-click selects the tab'
  [void][Probe]::PostMessage($h,513,1,240+65536*75);Start-Sleep -Milliseconds 150
  [void][Probe]::PostMessage($h,512,1,375+65536*75);Start-Sleep -Milliseconds 250
  [void][Probe]::PostMessage($h,514,0,375+65536*75);Start-Sleep -Milliseconds 200
  Send-Command 9 250
  Assert-Editor ([Probe]::S((Get-Editor),2006) -eq (Get-Item src/find.rs).Length) 'dragged tab is now last'
 }finally{Stop-Editor}
}
if($Part -in 'all','keys'){
 $path="$work\keys-$PID.rs"
 [IO.File]::WriteAllText($path,"alpha(1);${n}beta;${n}gamma;$n")
 Start-Editor "`"$path`""
 try{
  [Probe]::Press($e,81,'c');Assert-Editor ((Get-Text).StartsWith('// alpha')) 'Ctrl+Q comments'
  [Probe]::Press($e,81,'c');Assert-Editor ((Get-Text).StartsWith('alpha')) 'Ctrl+Q uncomments'
  [Probe]::Press($e,40,'cs');Assert-Editor ((Get-Text).StartsWith("beta;${n}alpha")) 'Ctrl+Shift+Down moves the line'
  [Probe]::Press($e,38,'cs');Assert-Editor ((Get-Text).StartsWith("alpha(1);${n}beta")) 'Ctrl+Shift+Up moves it back'
  [Probe]::Press($e,68,'c');Assert-Editor ((Get-Text).StartsWith("alpha(1);${n}alpha(1);")) 'Ctrl+D duplicates'
  [Probe]::Press($e,76,'cs');Assert-Editor ((Get-Text) -eq "alpha(1);${n}beta;${n}gamma;$n") 'Ctrl+Shift+L deletes a line'
  [Probe]::Press($e,74,'c');Assert-Editor ((Get-Text).StartsWith("alpha(1); beta;$n")) 'Ctrl+J joins lines'
  [Probe]::Press($e,90,'c');Assert-Editor ((Get-Text) -eq "alpha(1);${n}beta;${n}gamma;$n") 'Ctrl+Z undoes'
  [void][Probe]::S($e,2160,0,5);[Probe]::Press($e,85,'cs');Assert-Editor ((Get-Text).StartsWith('ALPHA')) 'Ctrl+Shift+U makes uppercase'
  $z=[Probe]::S($e,2374);[Probe]::Press($e,187,'c');Assert-Editor ([Probe]::S($e,2374) -eq $z+1) 'Ctrl+Plus zooms in'
  [Probe]::Press($e,48,'c');Assert-Editor ([Probe]::S($e,2374) -eq 0) 'Ctrl+0 resets zoom'
  Save-File $path {[Probe]::Press($e,83,'c')};Assert-Editor ([IO.File]::ReadAllText($path).StartsWith('ALPHA')) 'Ctrl+S saves'
  [Probe]::Press($e,70,'c');Assert-Editor (@(Get-Fields).Count -eq 1) 'Ctrl+F opens Find'
  [Probe]::Press($e,27);Assert-Editor (@(Get-Fields).Count -eq 0) 'Escape closes Find'
  [Probe]::Press($e,87,'c');[Probe]::Press((Get-Editor),84,'cs')
  $e=Get-Editor;Assert-Editor ((Get-Text).StartsWith('ALPHA')) 'Ctrl+W then Ctrl+Shift+T reopens the tab'
 }finally{Stop-Editor}
}
function Set-Field($i,$s){$b=@(Get-Fields)[$i];[void][Probe]::S($b,177,0,-1);foreach($c in $s.ToCharArray()){[void][Probe]::PostMessage($b,258,[int]$c,1)};Start-Sleep -Milliseconds 150}
function Get-Dialog {foreach($i in 1..40){$w=[Probe]::Popup($p.Id,'SwiftPadPopup');if($w -ne 0){return $w};Start-Sleep -Milliseconds 100};throw 'FAILED no dialog appeared'}
function Send-Answer($id){[void][Probe]::PostMessage((Get-Dialog),273,$id,0);Start-Sleep -Milliseconds 700}
if($Part -in 'all','outline'){
 $path="$work\list-$PID.rs"
 [IO.File]::WriteAllText($path,"struct A;${n}fn one() {$n}$n"+("// note$n"*80)+"fn two() {$n}$n")
 Start-Editor "`"$path`""
 try{
  $before=@([Probe]::Children($h,'ListBox')).Count
  Send-Command 500 400;$list=@([Probe]::Children($h,'ListBox'))[-1]
  Assert-Editor (@([Probe]::Children($h,'ListBox')).Count -eq $before+1) 'function list opens'
  Assert-Editor ([Probe]::S($list,395) -eq 3) 'lists types and functions'
  Assert-Editor ([Probe]::S($list,392) -eq 0) 'marks where the caret is'
  [void][Probe]::S($list,390,2);Send-Command 501 300
  Assert-Editor ([Probe]::S($e,2166,[Probe]::S($e,2008)) -eq 83) 'click goes to the function'
  [void][Probe]::S($e,2025,0);Send-Text "fn zero() {}$n";Start-Sleep -Milliseconds 800
  Assert-Editor ([Probe]::S($list,395) -eq 4) 'list follows typing'
  Send-Command 413 700
  Assert-Editor (@([Probe]::Children($h,'ListBox')).Count -eq $before) 'explains languages without functions'
  Send-Command 500;Assert-Editor (!$p.HasExited) 'function list closes'
 }finally{Stop-Editor}
}
if($Part -in 'all','column'){
 $path="$work\column-$PID.txt"
 [IO.File]::WriteAllText($path,"aaaa`r${n}b${n}cccc$n")
 Start-Editor "`"$path`""
 try{
  [void][Probe]::S($e,2025,2);Send-Command 502
  Assert-Editor (@(Get-Fields).Count -eq 3) 'column editor opens'
  Set-Field 0 '|';Send-Command 61 300
  Assert-Editor ((Get-Text) -eq "aa|aa`r${n}b |${n}cc|cc$n") 'text on every line, line breaks kept'
  Assert-Editor (@(Get-Fields).Count -eq 0) 'column editor closes after use'
  Send-Command 2176;Assert-Editor ((Get-Text) -eq "aaaa`r${n}b${n}cccc$n") 'one undo step'
  [void][Probe]::S($e,2025,0);Send-Command 502;Set-Field 1 '9';Set-Field 2 '1'
  Send-Command 69;Send-Command 63 300
  Assert-Editor ((Get-Text) -eq "09aaaa`r${n}10b${n}11cccc$n") 'numbers with leading zeros'
  Send-Command 2176
  [void][Probe]::S($e,2590,1);[void][Probe]::S($e,2588,[Probe]::S($e,2167,2)+3)
  Send-Command 502;Set-Field 0 'X';Send-Command 61 300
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
  $open=[Probe]::Popup($p.Id,'SwiftPadPopup') -ne 0
  Assert-Editor (& $test) "$description$(if($open){' (a message is open)'})"
 }
 Start-Editor "`"$dir`" `"$dir\busy.txt`" `"$dir\open.txt`""
 try{
  Send-Command 100;[void][Probe]::PostMessage($h,0x8001,100,1);Start-Sleep -Milliseconds 300
  $e=Get-Editor;Send-Text 'mine ';Assert-Editor ((Get-Text).StartsWith('mine old')) 'one file has unsaved changes'
  Send-Command 505;Set-Field 0 'old';Set-Field 1 'new'
  Send-Command 61 900;$list=@([Probe]::Children($h,'ListBox'))[0]
  Assert-Editor ([Probe]::S($list,395) -eq 6) 'find all lists the matching lines'
  Assert-Editor ((Read-File 'open.txt') -eq "old and old$n") 'finding changes nothing'
  Send-Command 63 600;Send-Answer 7
  Assert-Editor ((Read-File 'open.txt') -eq "old and old$n") 'answering No changes nothing'
  Send-Command 63 600;Send-Answer 6
  Assert-Soon {(Read-File 'open.txt') -eq "new and new$n"} 'replaces in an open file'
  Assert-Soon {(Read-Bytes 'sub\latin.txt') -eq '99,97,102,233,32,110,101,119'} 'keeps the encoding in subfolders'
  Assert-Editor ((Read-File 'busy.txt') -eq "old$n") 'leaves files with unsaved changes alone'
  Assert-Editor ((Get-Text).StartsWith('mine old')) 'unsaved text is still there'
  [void][Probe]::PostMessage($h,0x8001,100,2);Start-Sleep -Milliseconds 300;$e=Get-Editor
  Assert-Soon {(Get-Text) -eq "new and new$n"} 'open tab shows the new text'
  Send-Command 508 500;Send-Answer 6
  Assert-Soon {(Read-File 'open.txt') -eq "old and old$n"} 'undo restores the file'
  Assert-Soon {(Read-Bytes 'sub\latin.txt') -eq ($latin -join ',')} 'undo restores the exact bytes'
  Assert-Soon {(Get-Text) -eq "old and old$n"} 'open tab shows the restored text'
 }finally{Stop-Editor}
}
