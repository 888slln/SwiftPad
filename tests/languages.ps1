# Every language colours its text as soon as it is picked or its file is opened.
. "$PSScriptRoot\probe.ps1"
function Get-Style($at){[Probe]::S($e,2010,$at)}
function Start-With($name,$text){
 $file="$work\$name";[IO.File]::WriteAllText($file,$text)
 $script:p=Start-Process $swift -ArgumentList "`"$file`"" -PassThru
 $script:h=[Probe]::Opened($p.Id);$script:e=Get-Editor;Wait-App 300
}
try{
 $names=Select-String -Path "$root\src\lang.rs" -Pattern '^    lang\("([^"]+)"'|ForEach-Object{$_.Matches[0].Groups[1].Value}
 $text="# x = 1`n[a]`n<a href=`"b`">1</a>`n+ add`nall: dep`n// note`n-- z`n`"s`" 'c' 12`n"
 Start-With "languages-$PID.txt" $text
 $bare=for($i=1;$i -lt $names.Count;$i++){
  Send-Command (400+$i) 50
  if(!@(0..($text.Length-1)|Where-Object{(Get-Style $_) -ne 0}).Count){$names[$i]}
 }
 Assert-Editor ($names.Count -ge 34 -and !$bare) "every language has colours $bare"
 Stop-Editor
 $text="# Title`nSome **bold** and *italic* text`n"
 Start-With "languages-$PID.md" $text
 Assert-Editor ((Get-Style 0) -eq 6 -and (Get-Style $text.IndexOf('Title')) -eq 6) 'a Markdown heading is coloured to its end'
 $bold=Get-Style $text.IndexOf('bold');$italic=Get-Style $text.IndexOf('italic')
 Assert-Editor ([Probe]::S($e,2483,$bold) -eq 1 -and [Probe]::S($e,2484,$italic) -eq 1) 'bold and italic look that way'
 Assert-Editor ((Get-Style $text.IndexOf('Some')) -eq 0) 'other text stays plain'
 Stop-Editor
 Start-With 'Makefile' "# note`nall: dep`n`techo hi`n"
 Assert-Editor ((Get-Style 0) -eq 1) 'a Makefile opens with colours'
 Stop-Editor
 # A language picked for a tab without a file comes back with it.
 [IO.File]::WriteAllText("$env:LOCALAPPDATA\SwiftPad\settings.txt",'remember=on')
 foreach($again in 0,1){
  $p=Start-Process $swift -PassThru;$h=[Probe]::Opened($p.Id);$e=Get-Editor;Wait-App 400
  if(!$again){Send-Command 422;foreach($c in '# a'.ToCharArray()){[void][Probe]::PostMessage($e,258,[int]$c,1)};Wait-App 300;[void][Probe]::PostMessage($h,16,0,0);[void]$p.WaitForExit(10000)}
 }
 Assert-Editor ([Probe]::S($e,2006) -eq 3 -and (Get-Style 0) -eq 1) 'a picked language is still there after a restart'
}finally{Stop-Editor}
