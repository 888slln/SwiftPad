# Folders that open below their own row in the folder panel.
. "$PSScriptRoot\probe.ps1"
Add-Type 'using System;using System.Runtime.InteropServices;public class Screen{[DllImport("user32.dll")]public static extern uint GetDpiForWindow(IntPtr h);}'
$dir="$work\tree-$PID";[void][IO.Directory]::CreateDirectory("$dir\a\deep");[void][IO.Directory]::CreateDirectory("$dir\b")
foreach($f in 'a\deep\three.txt','a\two.txt','b\four.txt','one.txt'){[IO.File]::WriteAllText("$dir\$f",$f)}
function Get-Count{[Probe]::S($list,395)}
# Click in a row, this far from the left edge.
function Press-Row($row,$x,$with=513){
 $u=[Screen]::GetDpiForWindow($h)/96;$high=[Probe]::S($list,417);$at=[int]($x*$u)+65536*[int](($row+0.5)*$high)
 [void][Probe]::PostMessage($list,$with,1,$at);[void][Probe]::PostMessage($list,514,0,$at);Wait-App 400
}
function Get-Row{[Probe]::S($list,392)}
$p=Start-Process $swift -ArgumentList "`"$dir`"" -PassThru
try{
 $h=[Probe]::Opened($p.Id);Wait-App 600;$list=[Probe]::Children($h,'ListBox')[0]
 # The folder above, then a, b and one.txt.
 Assert-Editor ((Get-Count) -eq 4) 'folders are closed at first'
 Press-Row 1 60;Assert-Editor ((Get-Count) -eq 4 -and (Get-Row) -eq 1) 'a click on the name only selects it'
 Press-Row 1 8;Assert-Editor ((Get-Count) -eq 6 -and (Get-Row) -eq 1) "a click on the arrow shows what is inside ($(Get-Count))"
 Press-Row 2 22;Assert-Editor ((Get-Count) -eq 7) 'and so does the arrow of a folder inside it'
 Press-Row 3 90;Send-Command 50 500
 Assert-Editor ([Probe]::Text($h) -like '*\a\deep\three.txt*') 'a file in there opens'
 Press-Row 6 60;Send-Command 43 700
 Assert-Editor ((Get-Count) -eq 7) 'refreshing keeps the folders open'
 [IO.File]::WriteAllText("$dir\a\new.txt",'');Send-Command 43 700
 Assert-Editor ((Get-Count) -eq 8) 'and shows new files in them'
 Press-Row 3 90
 Send-Key $list 37;Wait-App 300;Assert-Editor ((Get-Row) -eq 2) 'Left goes to the folder of a file'
 Send-Key $list 37;Wait-App 300;Assert-Editor ((Get-Count) -eq 7 -and (Get-Row) -eq 2) 'then closes it'
 Send-Key $list 39;Wait-App 400;Assert-Editor ((Get-Count) -eq 8) 'Right opens it'
 Send-Key $list 39;Wait-App 300;Assert-Editor ((Get-Row) -eq 3) 'and then goes into it'
 Press-Row 1 8;Assert-Editor ((Get-Count) -eq 4) 'closing a folder takes everything in it away'
 Press-Row 1 8;Assert-Editor ((Get-Count) -eq 8) 'opened again, the one inside it is open as before'
 Press-Row 0 8;Assert-Editor ((Get-Count) -eq 8) 'the row for the folder above has no arrow'
 # Filtering finds files in open folders too.
 Send-Command 42 300;[void][Probe]::SetWindowText(@(Get-Fields)[0],'two');Wait-App 300
 Assert-Editor ((Get-Count) -eq 1) 'the filter looks in open folders'
 Send-Command 61 500;Assert-Editor ([Probe]::Text($h) -like '*\a\two.txt*') 'and opens what it finds'
 Send-Command 43 600;Press-Row 1 60;Send-Command 50 600
 Assert-Editor ((Get-Count) -ge 4 -and $p.HasExited -eq $false) 'a folder itself can still be opened'
}finally{Stop-Editor;Remove-Item -LiteralPath $dir -Recurse -Force}
