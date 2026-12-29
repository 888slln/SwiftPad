param([int]$Rounds=5)
. "$PSScriptRoot\..\tests\probe.ps1"
foreach($count in 10000,50000){
$dir=Join-Path $work "folder$count"
[void][IO.Directory]::CreateDirectory($dir)
for($i=0;$i -lt $count;$i++){
 $file=Join-Path $dir "record-$i.txt"
 if(![IO.File]::Exists($file)){[IO.File]::WriteAllText($file,"Record $i")}
}
}
$chunk=[Text.Encoding]::ASCII.GetBytes((('a'*125+"`r`n"+'x')*8192))
foreach($n in 32,256,1024){
 $f=[IO.File]::Create("$work\$n.txt")
 try{for($i=0;$i -lt $n;$i++){$f.Write($chunk,0,$chunk.Length)}}finally{$f.Dispose()}
}
$results=@()
foreach($case in 'blank','32','256','1024','folder','preview','folder50000'){
 foreach($r in 0..$Rounds){
 $order=if($r%2){$swift,$npp}else{$npp,$swift}
 foreach($exe in $order){
 $sp=$exe -eq $swift
 $a=if($sp){''}else{'-multiInst -nosession '}
 $bytes=0;$files=0
 switch($case){
 'preview'{if(!$sp){continue};$a+='"'+$work+'\256.txt"';$bytes=1MB}
 'folder'{if(!$sp){$a+='-openFoldersAsWorkspace '};$a+='"'+$work+'\folder10000"';$files=10000}
 'folder50000'{if(!$sp){$a+='-openFoldersAsWorkspace '};$a+='"'+$work+'\folder50000"';$files=50000}
 'blank'{}
 default{if($sp){$a+='--full '};$a+='"'+$work+'\'+$case+'.txt"';$bytes=[int]$case*1MB}
 }
 if(!$sp -and $case -eq 'preview'){continue}
 $v=[Probe]::Run($exe,$a,$bytes,$files)
 $row=[pscustomobject]@{Case=$case;App=$(if($sp){'SwiftPad'}else{'Notepad++'});Round=$r;VisibleMs=[math]::Round($v[0],1);ReadyMs=[math]::Round($v[1],1);WorkingMiB=[math]::Round($v[2],1);PrivateMiB=[math]::Round($v[3],1)}
 if($r){$results+=$row;$results|Export-Csv benchmarks/results/notepadpp.csv -NoTypeInformation}else{$row|ConvertTo-Json -Compress}
 }
 }
}
