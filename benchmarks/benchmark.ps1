# Measure how long programs take to open files and folders.
# Everything: .\benchmarks\benchmark.ps1
# Some cases: .\benchmarks\benchmark.ps1 -Case blank,one
param([string[]]$Case=('blank','one','32','256','1024','preview','folder','folder50000','folder100000'),[int]$Rounds=5,[string]$Out='benchmarks/results/speed.csv')
. "$PSScriptRoot\common.ps1"
function Get-Count($name){if($name -notlike 'folder*'){0}elseif($name -eq 'folder'){10000}else{[int]$name.Substring(6)}}
foreach($count in $Case|ForEach-Object{Get-Count $_}|Where-Object{$_}){
 $dir=Join-Path $work "folder$count"
 [void][IO.Directory]::CreateDirectory($dir)
 for($i=0;$i -lt $count;$i++){
  $file=Join-Path $dir "record-$i.txt"
  if(![IO.File]::Exists($file)){[IO.File]::WriteAllText($file,"Record $i")}
 }
}
$chunk=[Text.Encoding]::ASCII.GetBytes((('a'*125+"`r`n"+'x')*8192))
foreach($n in 32,256,1024){
 $file="$work\$n.txt"
 if((Test-Path $file) -and (Get-Item $file).Length -eq $n*1MB){continue}
 $f=[IO.File]::Create($file)
 try{for($i=0;$i -lt $n;$i++){$f.Write($chunk,0,$chunk.Length)}}finally{$f.Dispose()}
}
# About 60 KB of code.
$code=-join(1..1000|ForEach-Object{"function item$_(value, index) {`r`n    return value * $_ + index;`r`n}`r`n"})
[IO.File]::WriteAllText("$work\one.js",$code)
$results=@()
foreach($name in $Case){
 foreach($r in 0..$Rounds){
  foreach($exe in $(if($r%2){$swift,$npp,$classic}else{$classic,$npp,$swift})){
   $app=if($exe -eq $swift){'SwiftPad'}elseif($exe -eq $npp){'Notepad++'}else{'Notepad'}
   # Windows Notepad has no folder view and refuses files of 1 GiB. Only SwiftPad
   # has a page view.
   if($app -eq 'Notepad' -and ($name -like 'folder*' -or $name -eq '1024')){continue}
   if($app -ne 'SwiftPad' -and $name -eq 'preview'){continue}
   $a=if($app -eq 'Notepad++'){'-multiInst -nosession '}else{''}
   $bytes=0;$files=0
   switch($name){
    'blank'{}
    'one'{$a+="`"$work\one.js`"";$bytes=$code.Length}
    'preview'{$a+="`"$work\1024.txt`"";$bytes=1MB}
    {$_ -like 'folder*'}{$files=Get-Count $name;if($app -eq 'Notepad++'){$a+='-openFoldersAsWorkspace '};$a+="`"$work\folder$files`""}
    default{if($app -eq 'SwiftPad'){$a+='--full '};$a+="`"$work\$name.txt`"";$bytes=[int]$name*1MB}
   }
   if($app -eq 'SwiftPad'){Reset-Tabs}
   $v=[Probe]::Run($exe,$a,$bytes,$files)
   $row=[pscustomobject]@{Case=$name;App=$app;Round=$r;VisibleMs=[math]::Round($v[0],1);ReadyMs=[math]::Round($v[1],1);WorkingMiB=[math]::Round($v[2],1);PrivateMiB=[math]::Round($v[3],1)}
   if($r){$results+=$row;$results|Export-Csv $Out -NoTypeInformation}else{$row|ConvertTo-Json -Compress}
  }
 }
}
$results|Group-Object Case,App|ForEach-Object{
 $m=@($_.Group.ReadyMs|Sort-Object);$b=@($_.Group.WorkingMiB|Sort-Object);$i=[int][math]::Floor($m.Count/2)
 '{0,-22} {1,7:n1} ms  ({2:n1} to {3:n1})  {4,6:n1} MiB' -f $_.Name,$m[$i],$m[0],$m[-1],$b[$i]
}
