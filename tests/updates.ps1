# Updates, from a small server on this PC that answers like GitHub.
. "$PSScriptRoot\hub.ps1"
try{
 [IO.File]::WriteAllText("$state\settings.txt","remember=off`nupdates=off");Set-Release "v$next"
 Start-It;Start-Sleep 2
 Assert-Editor ([Hub]::Asked.Count -eq 0) 'nothing is asked when updates are off'
 Set-Release 'v0.0.1';Assert-Editor ((Ask-It) -eq 'SwiftPad is up to date') 'an older version is no update'
 Assert-Editor ([Hub]::Asked.Count -eq 1) 'and is not downloaded'
 $lines=[Hub]::Asked[0].Trim() -split "`r`n"|ForEach-Object{($_ -split ':')[0]}|Sort-Object
 Assert-Editor ("$lines" -eq 'Connection GET /latest HTTP/1.1 Host User-Agent' -and [Hub]::Asked[0] -match 'User-Agent: SwiftPad\r\n') "only its name is sent ($lines)"
 [IO.File]::WriteAllText($stamp,$next);Set-Release "v$next" ('0'*64);Assert-Editor ((Install-It) -eq "Couldn't update SwiftPad" -and (Get-Now) -eq $old) 'a file with another hash is not used'
 Assert-Editor (![Hub]::Asked[-1].Contains('Cookie')) 'cookies are not kept'
 $n=[Hub]::Asked.Count;Set-Release "v$next" $sum 'https://example.com/latest.zip'
 Assert-Editor ((Install-It) -eq "Couldn't update SwiftPad" -and [Hub]::Asked.Count -eq $n+1) 'a file from somewhere else is not downloaded'
 $good=[Hub]::Zip;[Hub]::Zip=$good[0..($good.Length/2)];[IO.File]::WriteAllBytes("$app.half",[Hub]::Zip)
 Set-Release "v$next" (Get-FileHash "$app.half").Hash;Assert-Editor ((Install-It) -eq "Couldn't update SwiftPad" -and (Get-Now) -eq $old) 'half a ZIP file changes nothing'
 [Hub]::Zip=$good;[Hub]::Code=403;Assert-Editor ((Install-It) -eq "Couldn't update SwiftPad") 'an error from the server is told'
 [Hub]::Code=200;Assert-Editor ((Get-ChildItem $app).Count -eq 3 -and !(Get-ChildItem $env:TEMP -Filter "SwiftPad-update-$($p.Id)*")) 'nothing is left behind'
 Stop-Editor
 # By itself, once a day. It only offers the new version.
 [IO.File]::WriteAllText("$state\settings.txt",'remember=on');[IO.File]::WriteAllText($stamp,$now);$n=[Hub]::Asked.Count
 Start-It;Start-Sleep 2
 Assert-Editor ([Hub]::Asked.Count -eq $n -and !(Test-Box)) 'it looks only once a day'
 Stop-Editor
 [IO.File]::SetLastWriteTimeUtc($stamp,[DateTime]::UtcNow.AddHours(-25));Start-It
 foreach($c in 'mine'.ToCharArray()){[void][Probe]::PostMessage($e,258,[int]$c,1)}
 Assert-Editor (Wait-For {Test-Box}) 'a box at the top offers a new version'
 Start-Sleep 2;Assert-Editor ([Hub]::Asked.Count -eq $n+1 -and (Get-Now) -eq $old -and !$p.HasExited -and [Probe]::Popup($p.Id,'SwiftPadPopup') -eq 0) 'and nothing is downloaded or changed until someone clicks it'
 Assert-Editor ([Probe]::S($e,2006) -eq 4) 'typing goes on as usual'
 Send-Command 399;Assert-Editor (!(Test-Box)) 'turning it off takes the box away';Send-Command 399
 [void](Wait-For {Test-Box});[void][Probe]::PostMessage($h,16,0,0);[void]$p.WaitForExit(10000);Start-It
 Assert-Editor ((Wait-For {Test-Box}) -and [Hub]::Asked.Count -eq $n+1) 'the box is there again after a restart, without asking again'
 [void][Probe]::PostMessage($h,0x8001,398,0);$w=Get-Message;$said=[Probe]::Text($w);Send-Key $w 27;Wait-App 300
 Assert-Editor ($said -eq "Update to SwiftPad ${next}?" -and (Get-Now) -eq $old -and !$p.HasExited) 'Not now changes nothing'
 # A program with another version inside than its release says.
 Set-Release 'v9.99.9';Push-Box;[void](Agree-It);$w=Get-Message;$said=[Probe]::Text($w);Send-Key $w 27;Wait-App 300
 Assert-Editor ($said -eq "Couldn't update SwiftPad" -and (Get-Now) -eq $old -and (Test-Box)) 'a wrong version is not installed'
 Stop-Editor;[IO.File]::WriteAllText($stamp,$next);Start-It;[void](Wait-For {Test-Box})
 Set-Release "v$next";$first=$p;$n=[Hub]::Asked.Count;Push-Box;$w=Get-Message;Start-Sleep 1
 Assert-Editor ([Probe]::Text($w) -eq "Update to SwiftPad ${next}?" -and [Hub]::Asked.Count -eq $n -and (Get-Now) -eq $old) 'a click asks before anything happens'
 [void](Agree-It)
 Assert-Editor ($first.WaitForExit(15000) -and (Get-Now) -eq $fresh -and (Test-Path "$app\guide.md")) 'agreeing installs all files and closes the old version'
 $p=$null;[void](Wait-For {$script:p=Get-Process SwiftPad -ErrorAction Ignore|Where-Object{$_.Path -eq $exe}|Select-Object -First 1;$p})
 $h=[Probe]::Opened($p.Id);$e=Get-Editor;Wait-App 500
 Assert-Editor ([Probe]::S($e,2006) -eq 4) 'and opens the new one with the unsaved text'
 Assert-Editor (Wait-For {!(Test-Path "$app\*.old")}) 'the old file is gone'
 Assert-Editor (!(Test-Box) -and (Ask-It) -eq 'SwiftPad is up to date') 'the new version has nothing to offer'
 Stop-Editor
 [Hub]::Stop()
 [IO.File]::WriteAllText("$state\settings.txt","remember=off`nupdates=off");Start-It
 Assert-Editor ((Ask-It) -eq "Couldn't update SwiftPad" -and !$p.HasExited) 'without a connection it says so'
}finally{if($p){Stop-Editor};Start-Sleep -Milliseconds 300;Remove-Item $app,"$app-new","$app.zip","$app.half" -Recurse -Force -ErrorAction Ignore}
