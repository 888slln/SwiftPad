# Find in files: encodings, options, the list of lines and going to a match.
. "$PSScriptRoot\probe.ps1"
Add-Type 'using System;using System.Runtime.InteropServices;public class Part{[DllImport("user32.dll")]public static extern int GetDlgCtrlID(IntPtr h);}'
function Assert-Editor($ok,$description){if(!$ok){throw "FAILED $description"};"PASS $description"}
function Send-Command($id){[void][Probe]::PostMessage($h,0x8001,$id,0);Start-Sleep -Milliseconds 150}
function Set-Option($id){foreach($b in [Probe]::Children($h,'Button')){if([Part]::GetDlgCtrlID($b) -eq $id){[void][Probe]::S($b,245)}}}
function Get-Rows{[Probe]::S([Probe]::Children($h,'ListBox')[0],395)}
# Wait for the list, because a busy computer takes longer.
function Test-Rows($want){foreach($i in 1..60){if((Get-Rows) -eq $want){return $true};Start-Sleep -Milliseconds 50};$false}
function Search-Folder($text,$want){
 [void][Probe]::SetWindowText([Probe]::Children($h,'Edit')[0],$text);Send-Command 61
 Test-Rows $want
}
$dir=Join-Path $work 'encodings';[void](New-Item -ItemType Directory "$dir\sub","$dir\.git" -Force)
$text="first line`r`n  Zebra été`r`nzebras and a zebra`r`n"
[IO.File]::WriteAllText("$dir\1-utf8.txt",$text)
[IO.File]::WriteAllText("$dir\2-bom.txt",$text,[Text.UTF8Encoding]::new($true))
[IO.File]::WriteAllText("$dir\3-wide.txt",$text,[Text.Encoding]::Unicode)
[IO.File]::WriteAllText("$dir\sub\4-big-endian.txt",$text,[Text.Encoding]::BigEndianUnicode)
[IO.File]::WriteAllText("$dir\sub\5-ansi.txt",$text,[Text.Encoding]::Latin1)
[IO.File]::WriteAllText("$dir\6-binary.dat","zebra`0zebra")
[IO.File]::WriteAllText("$dir\.git\config",$text)
$p=Start-Process $swift -ArgumentList "`"$dir`"" -PassThru
try{
 Start-Sleep -Milliseconds 700;$h=[Probe]::Opened($p.Id);Send-Command 48
 Assert-Editor (Search-Folder 'ZEBRA' 15) 'five encodings, two lines each, no binary file or version control'
 Set-Option 65;Assert-Editor (Search-Folder 'Zebra' 10) 'match case'
 Set-Option 65;Set-Option 68;Assert-Editor ((Search-Folder 'zebras' 10) -and (Search-Folder 'zebr' 0)) 'whole words'
 Set-Option 68;Set-Option 66;Assert-Editor (Search-Folder '^\s+z\w+ .t.$' 10) 'regular expression'
 Assert-Editor (Search-Folder '(' 10) 'a mistake in a pattern keeps the results'
 Set-Option 66;[void](Search-Folder 'ÉTÉ' 10)
 $list=[Probe]::Children($h,'ListBox')[0]
 foreach($row in 1,3,5,7,9){
  [void][Probe]::S($list,0x186,$row);Send-Command 50;Start-Sleep -Milliseconds 100
  $e=[Probe]::Children($h,'Scintilla')[0];$from=[Probe]::S($e,2143);$to=[Probe]::S($e,2145)
  Assert-Editor ([Probe]::S($e,2166,$from) -eq 1 -and $to-$from -eq 5 -and $from-[Probe]::S($e,2167,1) -eq 8) "row $row goes to the match"
 }
 Send-Command 20
 Assert-Editor (Test-Rows 10) 'F3 goes on in the file and keeps the results'
 Send-Command 43
 Assert-Editor (Test-Rows 7) 'F5 returns to the folder'
 [void][Probe]::PostMessage($h,16,0,0);Assert-Editor ($p.WaitForExit(10000)) 'clean exit'
}finally{if(!$p.HasExited){$p.Kill()};Remove-Item $dir -Recurse -Force}
