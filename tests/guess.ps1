# A tab without a file name gets its language from the text in it.
. "$PSScriptRoot\probe.ps1"
$bare="$work\guess-$PID";$named="$bare.txt"
# The number of the lexer: 0 none, 2 Python, 3 C and others like it, 7 SQL.
function Get-Lexer{[Probe]::S((Get-Editor),4002)}
function Set-Text($text){$e=Get-Editor;[void][Probe]::S($e,2004);foreach($c in $text.ToCharArray()){[void][Probe]::S($e,2025,[Probe]::S($e,2006));[void][Probe]::PostMessage($e,258,[int]$c,1);[void][Probe]::S($e,2006)};Wait-App 500}
function Start-It($file){$script:p=if($file){Start-Process $swift -ArgumentList "`"$file`"" -PassThru}else{Start-Process $swift -PassThru};$script:h=[Probe]::Opened($p.Id);Wait-App 500}
[IO.File]::WriteAllText("$env:LOCALAPPDATA\SwiftPad\settings.txt",'remember=on')
$sql='SELECT name FROM users WHERE id = 3'
try{
 Start-It
 Assert-Editor ((Get-Lexer) -eq 0) 'an empty tab is plain text'
 Set-Text $sql;Assert-Editor ((Get-Lexer) -eq 7) "SQL is recognized ($(Get-Lexer))"
 Set-Text 'import sys';Assert-Editor ((Get-Lexer) -eq 2) "other text in the same tab gets its own language ($(Get-Lexer))"
 Set-Text 'Dear Ann, thank you for the letter.';Assert-Editor ((Get-Lexer) -eq 0) 'and a letter none'
 Set-Text 'std::vector<int> a; std::cout << a.size();';Assert-Editor ((Get-Lexer) -eq 3) "C++ is recognized ($(Get-Lexer))"
 # It comes back after a restart, and so does a choice from the menu.
 Send-Command 1;Set-Text $sql;Send-Command 400;Assert-Editor ((Get-Lexer) -eq 0) 'the menu can turn it off'
 Set-Text "$sql AND more = 1";Assert-Editor ((Get-Lexer) -eq 0) 'and that stays'
 [void][Probe]::PostMessage($h,16,0,0);Assert-Editor ($p.WaitForExit(10000)) 'clean exit'
 Start-It;Assert-Editor ((Get-Lexer) -eq 0) 'the choice is still there after a restart'
 Send-Command 100 500 1;Assert-Editor ((Get-Lexer) -eq 3) "and the first tab is C++ again ($(Get-Lexer))"
 [void][Probe]::PostMessage($h,16,0,0);[void]$p.WaitForExit(10000)
 # Files: only the ones without a type.
 [IO.File]::WriteAllText($bare,"import os`nfor f in os.listdir('.'):`n    print(f)`n");Copy-Item $bare $named
 Start-It $bare;Assert-Editor ((Get-Lexer) -eq 2 -and [Probe]::S((Get-Editor),2159) -eq 0) 'a file without an extension is recognized and stays unchanged'
 Stop-Editor;Start-It $named;Assert-Editor ((Get-Lexer) -eq 0) 'a text file stays plain text'
}finally{Stop-Editor;Remove-Item $bare,$named -ErrorAction Ignore}
