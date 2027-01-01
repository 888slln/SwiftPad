# The offline version has no updater at all. Run it with -Exe and that version.
. "$PSScriptRoot\probe.ps1"
$text=[Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($swift))
Assert-Editor ($text.Contains('comdlg32') -and $text -notmatch '(?i)winhttp|wininet|ws2_32|api\.github|releases/') 'nothing in the program can download'
$server=[Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,0);$server.Start()
# Settings from the other version don't turn anything on.
$env:SWIFTPAD_UPDATES="http://127.0.0.1:$($server.LocalEndpoint.Port)/latest"
[IO.File]::WriteAllText("$env:LOCALAPPDATA\SwiftPad\settings.txt","remember=off`nupdates=on")
try{
 $p=Start-Process $swift -PassThru;$h=[Probe]::Opened($p.Id);$e=Get-Editor;Start-Sleep 3
 foreach($id in 398,399,112,113){Send-Command $id}
 [void][Probe]::PostMessage($h,0x113,13,0);Start-Sleep 2
 Assert-Editor (!$p.HasExited -and [Probe]::Popup($p.Id,'SwiftPadPopup') -eq 0) 'the commands for updates do nothing'
 Assert-Editor (!$server.Pending() -and !(Test-Path "$env:LOCALAPPDATA\SwiftPad\updates.txt")) 'it never asks for an update'
 $p.Refresh();$net=@($p.Modules|Where-Object ModuleName -match '^(winhttp|wininet|ws2_32|mswsock)\.dll$'|ForEach-Object ModuleName)
 Assert-Editor (!$net) "no network library is loaded $net"
 Assert-Editor (!(Get-NetTCPConnection -OwningProcess $p.Id -ErrorAction Ignore) -and !(Get-NetUDPEndpoint -OwningProcess $p.Id -ErrorAction Ignore)) 'and no connection is open'
}finally{Stop-Editor;$server.Stop()}
