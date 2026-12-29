# Compare this build with an older one: .\benchmarks\versions.ps1 -Old path\to\SwiftPad.exe
param([Parameter(Mandatory)][string]$Old,[int]$Rounds=7)
$Old=(Resolve-Path $Old).Path
. "$PSScriptRoot\..\tests\probe.ps1"
$dir=Join-Path $work 'folder10000'
[void][IO.Directory]::CreateDirectory($dir)
for($i=0;$i -lt 10000;$i++){$f="$dir\record-$i.txt";if(![IO.File]::Exists($f)){[IO.File]::WriteAllText($f,"Record $i")}}
$path=Join-Path $work '256.txt'
if(!(Test-Path $path)){
 $chunk=[Text.Encoding]::ASCII.GetBytes((('a'*125+"`r`n"+'x')*8192))
 $f=[IO.File]::Create($path);try{for($i=0;$i -lt 256;$i++){$f.Write($chunk,0,$chunk.Length)}}finally{$f.Dispose()}
}
$rows=foreach($t in @(@('Empty','',0,0),@('256 MiB editable',"--full `"$path`"",256MB,0),@('10,000 files',"`"$dir`"",0,10000))){
 foreach($r in 0..$Rounds){
 foreach($exe in $(if($r%2){$swift,$Old}else{$Old,$swift})){
 $v=[Probe]::Run($exe,$t[1],$t[2],$t[3])
 if($r){[pscustomobject]@{Case=$t[0];Build=$(if($exe -eq $swift){'new'}else{'old'});ReadyMs=$v[1];WorkingMiB=$v[2]}}
 }
 }
}
$rows|Group-Object Case,Build|ForEach-Object{
 $m=@($_.Group.ReadyMs|Sort-Object);$b=@($_.Group.WorkingMiB|Sort-Object);$i=[int][math]::Floor($m.Count/2)
 '{0,-26} {1,7:n1} ms  ({2:n1} to {3:n1})  {4,6:n1} MiB' -f $_.Name,$m[$i],$m[0],$m[-1],$b[$i]
}
