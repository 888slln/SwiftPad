# Tidy, minify and check JSON and XML.
. "$PSScriptRoot\probe.ps1"
function Assert-Editor($ok,$description){if(!$ok){throw "FAILED $description"};"PASS $description"}
function Send-Command($id){[void][Probe]::PostMessage($h,0x8001,$id,0);Start-Sleep -Milliseconds 200}
# Save the text to read it, because only the editor's own process can hand it out.
function Get-Text($path){Save-File $path {Send-Command 4};[IO.File]::ReadAllText($path)}
function Open-File($name,$text){
 $script:path="$work\$name";[IO.File]::WriteAllText($path,$text)
 $script:p=Start-Process $swift -ArgumentList "`"$path`"" -PassThru
 Start-Sleep -Milliseconds 600;$script:h=[Probe]::Opened($p.Id);$script:e=[Probe]::Children($h,'Scintilla')[0]
}
function Close-Editor{[void][Probe]::PostMessage($h,16,0,0);Assert-Editor ($p.WaitForExit(10000)) 'clean exit'}
try{
 Open-File 'messy.json' "{`"b`":1.50,`r`n`"a`":[1,2 3]}`r`n"
 Send-Command 513
 Assert-Editor ([Probe]::S($e,2166,[Probe]::S($e,2008)) -eq 1 -and [Probe]::S($e,2546,1) -eq 1) 'the message is under the line with the mistake'
 Send-Command 511
 Assert-Editor ([Probe]::S($e,2006) -eq 26) 'nothing changes while there is a mistake'
 [void][Probe]::PostMessage($e,258,44,1);Start-Sleep -Milliseconds 200
 Assert-Editor ([Probe]::S($e,2546,1) -eq 0) 'the message goes with the next change'
 Send-Command 511
 $tidy="{`r`n    `"b`": 1.50,`r`n    `"a`": [`r`n        1,`r`n        2,`r`n        3`r`n    ]`r`n}`r`n"
 Assert-Editor ((Get-Text $path) -eq $tidy) 'tidy JSON keeps numbers, order and line endings'
 Send-Command 512
 Assert-Editor ((Get-Text $path) -eq "{`"b`":1.50,`"a`":[1,2,3]}`r`n") 'minified JSON'
 [void][Probe]::S($e,2176)
 Assert-Editor ((Get-Text $path) -eq $tidy) 'one undo brings it back'
 Close-Editor
 Open-File 'wrong.json' '[1, True]'
 Send-Command 513;Send-Command 513
 Assert-Editor ([Probe]::S($e,2546,0) -eq 1 -and [Probe]::S($e,2145)-[Probe]::S($e,2143) -eq 4) 'the selected mistake is not taken for a selection'
 Close-Editor
 Open-File 'part.xml' "<a>`n  <b><c x='1'/><c/></b>`n  <d>text</d>`n</a>`n"
 [void][Probe]::S($e,2160,6,[Probe]::S($e,2136,1));Send-Command 511
 Assert-Editor ((Get-Text $path) -eq "<a>`n  <b>`n      <c x='1'/>`n      <c/>`n  </b>`n  <d>text</d>`n</a>`n") 'a selection keeps its indentation'
 [void][Probe]::S($e,2025,0);Send-Command 512
 Assert-Editor ((Get-Text $path) -eq "<a><b><c x='1'/><c/></b><d>text</d></a>`n") 'minified XML'
 Close-Editor
}finally{if(!$p.HasExited){$p.Kill()}}
