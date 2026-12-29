. "$PSScriptRoot\probe.ps1"
$dir=Join-Path $work 'folder100000'
$p=Start-Process $swift -ArgumentList ('"'+$dir+'"') -PassThru
try{
 Start-Sleep -Milliseconds 850
 $h=[Probe]::Opened($p.Id)
 if(!$h){throw "Missing window"}
 $list=[Probe]::Children($h,'ListBox')[0]
 if([Probe]::S($list,395) -ne 100001){throw "Wrong directory count"}
 foreach($i in 0,49288,99999){
 [void][Probe]::PostMessage($h,273,42,0)
 Start-Sleep -Milliseconds 140
 $field=[Probe]::Children($h,'Edit')[0]
 [void][Probe]::SetWindowText($field,"record-$i.txt")
 Start-Sleep -Milliseconds 240
 if([Probe]::S($list,395) -ne 1){throw "Bad filter result"}
 [void][Probe]::PostMessage($h,273,61,0)
 Start-Sleep -Milliseconds 220
 $editor=[Probe]::Children($h,'Scintilla')[0]
 $expected="Record $i"
 if([Probe]::S($editor,2006) -ne $expected.Length){throw "Bad length"}
 for($j=0;$j -lt $expected.Length;$j++){if([Probe]::S($editor,2007,$j) -ne [int]$expected[$j]){throw "Bad content"}}
 "PASS $i found and opened from 100,000 files"
 }
 if(![Probe]::PostMessage([Probe]::Window($p.Id),16,0,0) -or !$p.WaitForExit(10000)){throw "Clean exit failed"}
}finally{if(!$p.HasExited){$p.Kill()}}
