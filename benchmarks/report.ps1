# Turn benchmarks/results into the tables and charts in the docs.
$ErrorActionPreference='Stop'
Set-Location (Split-Path $PSScriptRoot)
$all=@(Import-Csv benchmarks/results/speed.csv)
$cases=[ordered]@{blank='Empty window';one='1 code file';'32'='32 MiB file';'256'='256 MiB file';'1024'='1 GiB file';folder='10,000 files';folder50000='50,000 files';folder100000='100,000 files'}
function Get-Median($case,$app,$field){
 $v=@($all|Where-Object{$_.Case -eq $case -and $_.App -eq $app}|ForEach-Object{[double]$_.$field}|Sort-Object)
 if($v.Count%2 -eq 0){throw "Expected an odd number of runs for $case $app"}
 $v[[int](($v.Count-1)/2)]
}
$data=foreach($c in $cases.Keys){
 [pscustomobject]@{Case=$c;Name=$cases[$c];Swift=Get-Median $c SwiftPad ReadyMs;Npp=Get-Median $c 'Notepad++' ReadyMs;SwiftMem=Get-Median $c SwiftPad WorkingMiB;NppMem=Get-Median $c 'Notepad++' WorkingMiB}
}
function Format-Time($ms){if($ms -ge 10000){'{0:n1} s' -f ($ms/1000)}elseif($ms -ge 1000){'{0:n2} s' -f ($ms/1000)}else{'{0:n0} ms' -f $ms}}
function Format-Ratio($x){if($x -ge 10){'{0:n0}×' -f $x}else{'{0:n1}×' -f $x}}
$table=@('| Open | SwiftPad | Notepad++ | Speedup |','|---|---:|---:|---:|')
$table+=$data|ForEach-Object{'| {0} | **{1}** | {2} | {3} |' -f $_.Name,(Format-Time $_.Swift),(Format-Time $_.Npp),(Format-Ratio ($_.Npp/$_.Swift))}
foreach($file in 'README.md','docs/benchmarks.md'){
 $text=[IO.File]::ReadAllText("$PWD/$file")
 $new=[regex]::Replace($text,'(?s)(<!-- results -->\n).*?(\n<!-- /results -->)',{param($m)$m.Groups[1].Value+"`n"+($table -join "`n")+"`n"+$m.Groups[2].Value})
 [IO.File]::WriteAllText("$PWD/$file",$new)
}
# One bar chart per topic, in a light and a dark version. Each row ends with how
# many times faster or smaller SwiftPad was.
function Write-Chart($file,$title,$note,$rows,$word,[scriptblock]$format){
 $width=860;$pad=28;$left=166;$plot=500;$top=104;$row=62;$right=$width-$pad;$height=$top+$row*$rows.Count+2
 $max=($rows|ForEach-Object{$_.a;$_.b}|Measure-Object -Maximum).Maximum
 foreach($t in @{n='light';card='#fbfaff';edge='#e6e2f6';line='#edeaf8';ink='#1c1a27';sub='#6b6780';from='#8a6bff';to='#5f3fe0';b='#b3afc4'},@{n='dark';card='#14121d';edge='#2d2942';line='#242134';ink='#f2f0fa';sub='#a09bb8';from='#7a5cf5';to='#a590ff';b='#5c5775'}){
  $s="<svg xmlns=`"http://www.w3.org/2000/svg`" width=`"$width`" height=`"$height`" viewBox=`"0 0 $width $height`" font-family=`"-apple-system,'Segoe UI',system-ui,sans-serif`" font-size=`"14`" role=`"img`" aria-label=`"$title`">`n"
  $s+="<defs><linearGradient id=`"g`" gradientUnits=`"userSpaceOnUse`" x1=`"$left`" x2=`"$($left+$plot/2)`" y1=`"0`" y2=`"0`"><stop stop-color=`"$($t.from)`"/><stop offset=`"1`" stop-color=`"$($t.to)`"/></linearGradient></defs>`n"
  $s+="<rect x=`".5`" y=`".5`" width=`"$($width-1)`" height=`"$($height-1)`" rx=`"14`" fill=`"$($t.card)`" stroke=`"$($t.edge)`"/>`n"
  $s+="<text x=`"$pad`" y=`"42`" font-size=`"21`" font-weight=`"700`" fill=`"$($t.ink)`">$title</text>`n<text x=`"$pad`" y=`"66`" fill=`"$($t.sub)`">$note</text>`n"
  $s+="<rect x=`"$($right-187)`" y=`"29`" width=`"12`" height=`"12`" rx=`"3`" fill=`"$($t.from)`"/><text x=`"$($right-169)`" y=`"40`" font-weight=`"600`" fill=`"$($t.ink)`">SwiftPad</text><rect x=`"$($right-91)`" y=`"29`" width=`"12`" height=`"12`" rx=`"3`" fill=`"$($t.b)`"/><text x=`"$right`" y=`"40`" text-anchor=`"end`" fill=`"$($t.sub)`">Notepad++</text>`n"
  $y=$top-14
  foreach($r in $rows){
   $s+="<path d=`"M$pad $($y+.5)H$right`" stroke=`"$($t.line)`"/><text x=`"$pad`" y=`"$($y+36)`" font-weight=`"600`" fill=`"$($t.ink)`">$($r.n)</text>`n"
   foreach($b in @{v=$r.a;c='url(#g)';y=$y+12;w=700;i=$t.ink},@{v=$r.b;c=$t.b;y=$y+33;w=400;i=$t.sub}){
    $w=[math]::Max(4,[math]::Round($plot*$b.v/$max,1));$k=[math]::Min(5,$w/2)
    $s+="<rect x=`"$left`" y=`"$($b.y)`" width=`"$w`" height=`"17`" rx=`"$k`" fill=`"$($b.c)`"/><text x=`"$($left+$w+9)`" y=`"$($b.y+13.5)`" font-weight=`"$($b.w)`" fill=`"$($b.i)`">$(& $format $b.v)</text>`n"
   }
   $s+="<text x=`"$right`" y=`"$($y+33)`" text-anchor=`"end`" font-size=`"23`" font-weight=`"700`" fill=`"$($t.ink)`">$(Format-Ratio ($r.b/$r.a))</text><text x=`"$right`" y=`"$($y+50)`" text-anchor=`"end`" font-size=`"12`" fill=`"$($t.sub)`">$word</text>`n"
   $y+=$row
  }
  [IO.File]::WriteAllText("$PWD/docs/images/$file-$($t.n).svg",$s+"</svg>`n")
 }
}
function Get-Rows($names,$a,$b){@($data|Where-Object Case -in $names|ForEach-Object{[pscustomobject]@{n=$_.Name;a=$_.$a;b=$_.$b}})}
$files='blank','one','32','256','1024';$folders='folder','folder50000','folder100000'
function Get-Best($rows){Format-Ratio ($rows|ForEach-Object{$_.b/$_.a}|Measure-Object -Maximum).Maximum}
$r=Get-Rows $files Swift Npp
Write-Chart 'speed-files' "Opens files up to $(Get-Best $r) faster" 'Time from launch until the whole file is loaded and ready to edit' $r 'faster' {param($v)Format-Time $v}
$r=Get-Rows $folders Swift Npp
Write-Chart 'speed-folders' "Opens huge folders up to $(Get-Best $r) faster" 'Time from launch until every file name is listed' $r 'faster' {param($v)Format-Time $v}
# Memory while idle, in use and after closing everything.
$all=@(Import-Csv benchmarks/results/memory.csv)
$cases=[ordered]@{empty='Empty window';one='1 code file';code='10 code files';tabs='100 code files';folder='10,000-file folder';log='64 MiB log';utf16='120 MiB UTF-16';large='256 MiB file'}
$data=foreach($c in $cases.Keys){
 $d=[ordered]@{Case=$c;Name=$cases[$c]}
 foreach($f in 'Idle','Use','Closed'){$d["Swift$f"]=Get-Median $c SwiftPad "${f}MiB";$d["Npp$f"]=Get-Median $c 'Notepad++' "${f}MiB"}
 [pscustomobject]$d
}
function Format-Memory($m){if($m -ge 100){'{0:n0} MiB' -f $m}else{'{0:n1} MiB' -f $m}}
function Get-Table($fields){$data|ForEach-Object{$d=$_;'| '+((@($d.Name)+($fields|ForEach-Object{Format-Memory $d.$_})) -join ' | ')+' |'}}
$use=@('| In use | SwiftPad | Notepad++ | Notepad++ uses |','|---|---:|---:|---:|')
$use+=$data|ForEach-Object{'| {0} | **{1}** | {2} | {3} as much |' -f $_.Name,(Format-Memory $_.SwiftUse),(Format-Memory $_.NppUse),(Format-Ratio ($_.NppUse/$_.SwiftUse))}
$use+='','| Idle, then after closing | SwiftPad idle | closed | Notepad++ idle | closed |','|---|---:|---:|---:|---:|'
$use+=Get-Table SwiftIdle,SwiftClosed,NppIdle,NppClosed
$text=[IO.File]::ReadAllText("$PWD/docs/benchmarks.md")
$new=[regex]::Replace($text,'(?s)(<!-- memory -->\n).*?(\n<!-- /memory -->)',{param($m)$m.Groups[1].Value+"`n"+($use -join "`n")+"`n"+$m.Groups[2].Value})
[IO.File]::WriteAllText("$PWD/docs/benchmarks.md",$new)
$r=Get-Rows ('empty','one','code','tabs','folder') SwiftUse NppUse
Write-Chart 'memory-use' "Uses up to $(Get-Best $r) less memory" 'The most memory used while typing, scrolling, searching and switching tabs' $r 'less' {param($v)Format-Memory $v}
$table
$use
'Highest while opening:'
$cases.Keys|ForEach-Object{'{0,-10} {1} and {2}' -f $_,(Format-Memory (Get-Median $_ SwiftPad OpenMiB)),(Format-Memory (Get-Median $_ 'Notepad++' OpenMiB))}
'Saving, doubling the text and undoing that, in the log:'
'SaveMiB','DoubleMiB','UndoMiB'|ForEach-Object{'{0,-10} {1} and {2}' -f $_,(Format-Memory (Get-Median log SwiftPad $_)),(Format-Memory (Get-Median log 'Notepad++' $_))}
'Idle processor use in ms per second:'
$all|Group-Object Case,App|ForEach-Object{'{0,-20} {1,6:n2}' -f $_.Name,(Get-Median $_.Group[0].Case $_.Group[0].App IdleCpuMsPerS)}
'One page of a 1 GiB file: '+(Format-Memory (Get-Median paged SwiftPad IdleMiB))
