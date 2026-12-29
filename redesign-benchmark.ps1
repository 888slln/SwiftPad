. .\probe.ps1
$env:LOCALAPPDATA=Join-Path $work 'ui-bench-profile'
$previous=(Resolve-Path 'target/v02/SwiftPad.exe').Path
$dir=Join-Path $work 'ui-folder'
[void][IO.Directory]::CreateDirectory($dir)
for($i=0;$i -lt 10000;$i++){[IO.File]::WriteAllText("$dir\sample-$i.txt","Record $i")}
$chunk=[Text.Encoding]::ASCII.GetBytes((('a'*126+[char]13+[char]10)*8192))
$path=Join-Path $work 'ui-file.txt'
$f=[IO.File]::Create($path)
try{for($i=0;$i -lt 256;$i++){$f.Write($chunk,0,$chunk.Length)}}finally{$f.Dispose()}
$results=@()
foreach($case in 'blank','256','folder'){
 $arg='';$length=0;$files=0
 if($case -eq '256'){$length=256MB;$arg='--full "'+$path+'"'}
 if($case -eq 'folder'){$files=10000;$arg='"'+$dir+'"'}
 foreach($r in 0..5){
 $order=if($r%2){$swift,$previous}else{$previous,$swift}
 foreach($exe in $order){
 $v=[Probe]::Run($exe,$arg,$length,$files)
 if($r){
 $results+=[pscustomobject]@{Case=$case;Version=$(if($exe -eq $swift){'0.3'}else{'0.2'});Round=$r;ReadyMs=[math]::Round($v[1],1);WorkingMiB=[math]::Round($v[2],1)}
 $results|Export-Csv redesign.csv -NoTypeInformation
 }
 }
 }
}
