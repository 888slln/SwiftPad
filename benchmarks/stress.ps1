param([int]$Rounds=3)
. "$PSScriptRoot\..\tests\probe.ps1"
# Isolate a disposable portable copy for the large workspace startup probe.
$copy=Join-Path $work 'portable-stress'
if(!(Test-Path $copy)){Copy-Item (Split-Path $npp) $copy -Recurse}
$npp=Join-Path $copy 'notepad++.exe'
$dir=Join-Path $work 'folder100000'
[void][IO.Directory]::CreateDirectory($dir)
for($i=0;$i -lt 100000;$i++){
 $file=Join-Path $dir "record-$i.txt"
 if(![IO.File]::Exists($file)){[IO.File]::WriteAllText($file,"Record $i")}
}
$rows=@()
foreach($r in 0..$Rounds){
 $order=if($r%2){$swift,$npp}else{$npp,$swift}
 foreach($exe in $order){
 $sp=$exe -eq $swift
 $a=if($sp){''}else{'-multiInst -nosession -openFoldersAsWorkspace '}
 $a+='"'+$dir+'"'
 $v=[Probe]::Run($exe,$a,0,100000)
 $row=[pscustomobject]@{Case='folder100000';App=$(if($sp){'SwiftPad'}else{'Notepad++'});Round=$r;VisibleMs=[math]::Round($v[0],1);ReadyMs=[math]::Round($v[1],1);WorkingMiB=[math]::Round($v[2],1);PrivateMiB=[math]::Round($v[3],1)}
 $row|ConvertTo-Json -Compress
 if($r){$rows+=$row;$rows|Export-Csv benchmarks/results/notepadpp-100k.csv -NoTypeInformation}
 }
}
