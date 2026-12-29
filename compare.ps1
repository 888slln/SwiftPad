. .\probe.ps1
$base=(Resolve-Path target/old/SwiftPad/SwiftPad.exe).Path
$rows=@()
foreach($case in 'blank','256','folder10000','folder50000'){
 $files=0;$bytes=0;$arg=''
 if($case.StartsWith('folder')){$files=[int]$case.Substring(6);$arg='"'+$work+'\'+$case+'"'}
 if($case -eq '256'){$bytes=256MB;$arg='--full "'+$work+'\256.txt"'}
 foreach($r in 0..5){
 $order=if($r%2){$base,$swift}else{$swift,$base}
 foreach($exe in $order){
 $v=[Probe]::Run($exe,$arg,$bytes,$files)
 if($r){
 $rows+=[pscustomobject]@{Case=$case;App=$(if($exe -eq $swift){'0.2'}else{'0.1'});Round=$r;ReadyMs=[math]::Round($v[1],1);WorkingMiB=[math]::Round($v[2],1)}
 $rows|Export-Csv versions.csv -NoTypeInformation
 }
 }
 }
}
