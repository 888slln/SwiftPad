# CSV and TSV files in columns: where cells start, the switch, and that the text stays the same.
. "$PSScriptRoot\probe.ps1"
function Start-Table($files){
 $script:p=Start-Process $swift -ArgumentList $files -PassThru
 Wait-App 600;$script:h=[Probe]::Opened($p.Id);$script:e=Get-Editor
}
function Close-Editor{[void][Probe]::PostMessage($h,16,0,0);Assert-Editor ($p.WaitForExit(10000)) 'clean exit'}
# Where the character with this number in a line is drawn, and how much room it has.
function Get-X($line,$at){[Probe]::S($e,2164,0,[Probe]::S($e,2167,$line)+$at)}
function New-File($name,$text){$f="$work\$name";[IO.File]::WriteAllText($f,$text);$f}
$settings="$env:LOCALAPPDATA\SwiftPad\settings.txt"
try{
 $text="id,name,note`n1,`"Lamp, black`",x`n22,Pen,`"5,5`"`n"
 $csv=New-File 'table.csv' $text
 Start-Table "`"$csv`""
 $name=Get-X 0 3
 Assert-Editor ((Get-X 1 2) -eq $name -and (Get-X 2 3) -eq $name) 'the second column starts at the same place'
 Assert-Editor ((Get-X 0 8) -eq (Get-X 1 16) -and (Get-X 0 8) -eq (Get-X 2 7)) 'a comma in quotes is not a new column'
 Assert-Editor ([Probe]::S($e,2006) -eq $text.Length -and [Probe]::S($e,2159) -eq 0) 'the text is the same and nothing is unsaved'
 $end=[Probe]::S($e,2167,2)+2
 [void][Probe]::S($e,2025,$end);foreach($c in 1..9){[void][Probe]::PostMessage($e,258,51,1)};Wait-App 300
 Assert-Editor ((Get-X 0 3) -gt $name -and (Get-X 0 3) -eq (Get-X 2 12)) 'a column gets wider while you type'
 foreach($c in 1..9){Send-Key $e 8};Wait-App 300
 Assert-Editor ((Get-X 0 3) -eq $name) 'and narrower again'
 [void][Probe]::S($e,2333);Wait-App 300
 Assert-Editor ((Get-X 0 3) -gt $name -and (Get-X 0 3) -eq (Get-X 2 3)) 'columns follow the zoom'
 [void][Probe]::S($e,2334);Wait-App 300
 Send-Command 13
 Assert-Editor ((Get-X 0 3) -eq $name -and [Probe]::S($e,2269) -eq 0) 'word wrap leaves a table alone'
 Send-Command 13
 Send-Key $e 120;Wait-App 300
 Assert-Editor ((Get-X 1 2) -lt $name -and (Get-X 1 2) -lt (Get-X 2 3)) 'F9 shows the plain text'
 Assert-Editor ((Get-Content $settings) -contains 'columns=off') 'the choice is saved'
 [void][Probe]::S($e,2014)
 Close-Editor
 Assert-Editor ([IO.File]::ReadAllText($csv) -eq $text) 'the file is unchanged'
 Start-Table "`"$csv`""
 Assert-Editor ((Get-X 1 2) -lt (Get-X 2 3)) 'it stays off after a restart'
 Send-Command 378
 Assert-Editor ((Get-X 1 2) -eq (Get-X 2 3)) 'the menu turns it on again'
 Close-Editor
 $euro=New-File 'euro.csv' "Name;Preis`r`nApfel;1,50`r`n"
 $tsv=New-File 'table.tsv' "a`tb`nlonger name`tc`n"
 Start-Table "`"$euro`" `"$tsv`""
 Assert-Editor ((Get-X 0 2) -eq (Get-X 1 12)) 'tabs separate columns'
 Send-Command 377;$e=Get-Editor
 Assert-Editor ((Get-X 0 5) -eq (Get-X 1 6) -and [Probe]::S($e,2164,0,[Probe]::S($e,2167,1)+8)-(Get-X 1 7) -lt 12) 'semicolons too, and then a comma is only text'
 Close-Editor
 # The widest cell is far below the measured start.
 $row="1,2`n";$big=New-File 'big.csv' (($row*200000)+"a much wider cell,3`n")
 Start-Table "`"$big`""
 $before=Get-X 0 2
 [void][Probe]::S($e,2025,[Probe]::S($e,2006));[void][Probe]::S($e,2169);Wait-App 400
 Assert-Editor ((Get-X 0 2) -gt $before -and (Get-X 0 2) -eq (Get-X 200000 18)) 'a wide cell further down widens its column when it shows up'
 Close-Editor
 $plain=New-File 'plain.txt' "1,2`n22,3`n"
 Start-Table "`"$plain`""
 $x=Get-X 1 3;Send-Command 378
 Assert-Editor ((Get-X 1 3) -eq $x -and (Get-Content $settings) -contains 'columns=on') 'other files are left alone'
 Close-Editor
}finally{Stop-Editor}
