# Web addresses are underlined in every file, and Ctrl+click opens them.
. "$PSScriptRoot\probe.ps1"
$file="$work\links-$PID.txt";$rows=1..400|ForEach-Object{"line $_ https://example.com/$_"}
$text="plain words`nsee http://127.0.0.1:1/a?b=c, and www.example.com.`nfile:///c:/windows/notepad.exe`n"+($rows -join "`n")
[IO.File]::WriteAllText($file,$text)
function Test-Link($part,$more=0){[Probe]::S($e,2507,15,$text.IndexOf($part)+$more) -ne 0}
# Press and release the mouse there, with or without Ctrl.
function Click-At($part,$keys=0){
 $at=$text.IndexOf($part)+2;$x=[Probe]::S($e,2164,0,$at)+2;$y=[Probe]::S($e,2165,0,$at)+4
 [void][Probe]::PostMessage($e,0x201,1+$keys,$x+65536*$y);[void][Probe]::PostMessage($e,0x202,$keys,$x+65536*$y);Wait-App 300
}
try{
 $p=Start-Process $swift -ArgumentList "`"$file`"" -PassThru;$h=[Probe]::Opened($p.Id);$e=Get-Editor;Wait-App 400
 Assert-Editor ((Test-Link 'http://127') -and (Test-Link '=c,') -and (Test-Link 'www.')) 'addresses are underlined'
 Assert-Editor (!(Test-Link 'plain') -and !(Test-Link ', and') -and !(Test-Link "com.`nfile" 3) -and !(Test-Link 'file:///')) 'and nothing else, such as the comma after one or a file on this PC'
 Assert-Editor ([Probe]::S($e,2159) -eq 0 -and [Probe]::S($e,2174) -eq 0) 'the file stays unchanged'
 Assert-Editor (!(Test-Link 'https://example.com/390')) 'only what is near the screen is looked at'
 [void][Probe]::S($e,2613,380);Wait-App 300
 Assert-Editor (Test-Link 'https://example.com/390') 'scrolling underlines the rest'
 [void][Probe]::S($e,2613,0);[void][Probe]::S($e,2025,0);Wait-App 300
 $to=$env:SWIFTPAD_LINKS;function Get-Opened{if(Test-Path $to){[IO.File]::ReadAllText($to);Remove-Item $to}}
 Click-At 'http://127';Assert-Editor (!(Get-Opened)) 'a normal click opens nothing'
 Click-At 'http://127' 8;$url=Get-Opened;Assert-Editor ($url -eq 'http://127.0.0.1:1/a?b=c') "Ctrl+click opens the address ($url)"
 Assert-Editor ([Probe]::S($e,2570) -eq 1 -and [Probe]::S($e,2650) -eq 1) 'without another caret or selected text'
 Start-Sleep -Milliseconds 600
 Click-At 'www.' 8;$url=Get-Opened;Assert-Editor ($url -eq 'https://www.example.com') "one without https too ($url)"
 [void][Probe]::S($e,2025,0);Click-At 'plain' 8;Assert-Editor (!(Get-Opened)) 'Ctrl+click on other text opens nothing'
 # Typing in front, inside and behind.
 [void][Probe]::S($e,2025,$text.IndexOf('http://127')+4);[void][Probe]::PostMessage($e,258,32,1);Wait-App 300
 Assert-Editor (!(Test-Link 'http://127')) 'a broken address loses its line'
 [void][Probe]::S($e,2176);Wait-App 300;Assert-Editor (Test-Link 'http://127') 'and gets it back with undo'
 # Nothing is left to do once the text stands still.
 Start-Sleep 2;$p.Refresh();$a=$p.TotalProcessorTime.TotalMilliseconds;Start-Sleep 3;$p.Refresh()
 Assert-Editor ($p.TotalProcessorTime.TotalMilliseconds-$a -lt 60) 'it rests when nothing changes'
}finally{Stop-Editor;Remove-Item $file -ErrorAction Ignore}
