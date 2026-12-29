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
 [pscustomobject]@{Case=$c;Name=$cases[$c];Swift=Get-Median $c SwiftPad ReadyMs;Npp=Get-Median $c 'Notepad++' ReadyMs;SwiftMem=Get-Median $c SwiftPad WorkingMiB;NppMem=Get-Median $c 'Notepad++' WorkingMiB
  # Windows Notepad has no folder view and can't open the largest file.
  Pad=if($all|Where-Object{$_.Case -eq $c -and $_.App -eq 'Notepad'}){Get-Median $c Notepad ReadyMs}
  PadMem=if($all|Where-Object{$_.Case -eq $c -and $_.App -eq 'Notepad'}){Get-Median $c Notepad WorkingMiB}}
}
function Format-Time($ms){if($ms -ge 10000){'{0:n1} s' -f ($ms/1000)}elseif($ms -ge 1000){'{0:n2} s' -f ($ms/1000)}else{'{0:n0} ms' -f $ms}}
function Format-Ratio($x){if($x -ge 10){'{0:n0}×' -f $x}else{'{0:n1}×' -f $x}}
$table=@('| Open | SwiftPad | Notepad++ | Windows Notepad |','|---|---:|---:|---:|')
$table+=$data|ForEach-Object{'| {0} | **{1}** | {2} ({3}) | {4} |' -f $_.Name,(Format-Time $_.Swift),(Format-Time $_.Npp),(Format-Ratio ($_.Npp/$_.Swift)),$(if($_.Pad){"$(Format-Time $_.Pad) ($(Format-Ratio ($_.Pad/$_.Swift)))"}else{'—'})}
$sets=@('| Open | SwiftPad | Notepad++ | Windows Notepad |','|---|---:|---:|---:|')
$sets+=$data|ForEach-Object{'| {0} | {1:n0} MiB | {2:n0} MiB | {3} |' -f $_.Name,$_.SwiftMem,$_.NppMem,$(if($_.PadMem){'{0:n0} MiB' -f $_.PadMem}else{'—'})}
foreach($file in 'README.md','docs/benchmarks.md'){
 $text=[IO.File]::ReadAllText("$PWD/$file")
 $new=[regex]::Replace($text,'(?s)(<!-- results -->\n).*?(\n<!-- /results -->)',{param($m)$m.Groups[1].Value+"`n"+($table -join "`n")+"`n"+$m.Groups[2].Value})
 $new=[regex]::Replace($new,'(?s)(<!-- sets -->\n).*?(\n<!-- /sets -->)',{param($m)$m.Groups[1].Value+"`n"+($sets -join "`n")+"`n"+$m.Groups[2].Value})
 [IO.File]::WriteAllText("$PWD/$file",$new)
}
# One horizontal bar chart per topic, in a light and a dark version. Rows with a
# third value also show Windows Notepad, and an empty one is marked as not available.
function Write-Chart($file,$title,$note,$rows,$max,$step,[scriptblock]$format,[scriptblock]$tick){
 $left=122;$right=78;$width=820;$plot=$width-$left-$right;$top=84;$three=$null -ne $rows[0].PSObject.Properties['c'];$row=if($three){73}else{54}
 $height=$top+$row*$rows.Count+34
 foreach($t in @{n='light';ink='#191919';sub='#666666';grid='#e7e7e7';a='#6a4ce2';b='#8c8c8c';c='#d9822b'},@{n='dark';ink='#efefef';sub='#9c9c9c';grid='#303030';a='#9887ef';b='#777777';c='#c77a2a'}){
  $s="<svg xmlns=`"http://www.w3.org/2000/svg`" width=`"$width`" height=`"$height`" viewBox=`"0 0 $width $height`" font-family=`"-apple-system,'Segoe UI',system-ui,sans-serif`" font-size=`"13`" role=`"img`" aria-label=`"$title`">`n"
  $s+="<text x=`"0`" y=`"18`" font-size=`"17`" font-weight=`"600`" fill=`"$($t.ink)`">$title</text>`n<text x=`"0`" y=`"39`" fill=`"$($t.sub)`">$note</text>`n"
  $s+="<rect x=`"$left`" y=`"55`" width=`"11`" height=`"11`" rx=`"2`" fill=`"$($t.a)`"/><text x=`"$($left+17)`" y=`"65`" fill=`"$($t.ink)`">SwiftPad</text><rect x=`"$($left+92)`" y=`"55`" width=`"11`" height=`"11`" rx=`"2`" fill=`"$($t.b)`"/><text x=`"$($left+109)`" y=`"65`" fill=`"$($t.ink)`">Notepad++</text>`n"
  if($three){$s+="<rect x=`"$($left+196)`" y=`"55`" width=`"11`" height=`"11`" rx=`"2`" fill=`"$($t.c)`"/><text x=`"$($left+213)`" y=`"65`" fill=`"$($t.ink)`">Windows Notepad (classic)</text>`n"}
  for($v=0;$v -le $max;$v+=$step){
   $x=$left+[math]::Round($plot*$v/$max)+.5
   $s+="<line x1=`"$x`" y1=`"$top`" x2=`"$x`" y2=`"$($top+$row*$rows.Count)`" stroke=`"$($t.grid)`"/><text x=`"$x`" y=`"$($top+$row*$rows.Count+20)`" text-anchor=`"middle`" font-size=`"12`" fill=`"$($t.sub)`">$(& $tick $v)</text>`n"
  }
  $y=$top+9
  foreach($r in $rows){
   $s+="<text x=`"$($left-12)`" y=`"$($y+$(if($three){32}else{22}))`" text-anchor=`"end`" fill=`"$($t.ink)`">$($r.n)</text>`n"
   $bars=@{v=$r.a;c=$t.a;y=$y;w=600},@{v=$r.b;c=$t.b;y=$y+19;w=400}
   if($three){$bars+=@{v=$r.c;c=$t.c;y=$y+38;w=400}}
   foreach($b in $bars){
    if($null -eq $b.v){$s+="<text x=`"$($left+8)`" y=`"$($b.y+13)`" font-size=`"12`" fill=`"$($t.sub)`">Not available</text>`n";continue}
    $w=[math]::Max(2,[math]::Round($plot*$b.v/$max,1));$k=[math]::Min(4,$w/2);$l=$left+1
    $s+="<path d=`"M$l $($b.y)h$($w-$k)a$k $k 0 0 1 $k $($k)v$(17-2*$k)a$k $k 0 0 1 -$k $($k)h-$($w-$k)z`" fill=`"$($b.c)`"/><text x=`"$($l+$w+7)`" y=`"$($b.y+13)`" font-weight=`"$($b.w)`" fill=`"$($t.ink)`">$(& $format $b.v)</text>`n"
   }
   $y+=$row
  }
  [IO.File]::WriteAllText("$PWD/docs/images/$file-$($t.n).svg",$s+"</svg>`n")
 }
}
function Get-Rows($names,$a,$b,$c){@($data|Where-Object Case -in $names|ForEach-Object{$o=[ordered]@{n=$_.Name;a=$_.$a;b=$_.$b};if($c){$o.c=$_.$c};[pscustomobject]$o})}
$files='blank','one','32','256','1024';$folders='folder','folder50000','folder100000'
function Get-Top($rows,$step){[math]::Ceiling(($rows|ForEach-Object{$_.a;$_.b;$_.c}|Measure-Object -Maximum).Maximum/$step)*$step}
$r=Get-Rows $files Swift Npp Pad
Write-Chart 'speed-files' 'Opening a file for editing' 'Time from launch until the whole file is loaded and ready. Shorter is better.' $r (Get-Top $r 250) 250 {param($v)Format-Time $v} {param($v)if($v){'{0:n0} ms' -f $v}else{'0'}}
$r=Get-Rows $folders Swift Npp
Write-Chart 'speed-folders' 'Opening a folder' 'Time from launch until every file name is listed. Shorter is better.' $r (Get-Top $r 10000) 10000 {param($v)Format-Time $v} {param($v)if($v){'{0:n0} s' -f ($v/1000)}else{'0'}}
$r=Get-Rows $files SwiftMem NppMem PadMem
Write-Chart 'memory' 'Memory with a file open' 'Working set shortly after loading. Shorter is better.' $r (Get-Top $r 250) 250 {param($v)'{0:n0} MiB' -f $v} {param($v)if($v){'{0:n0} MiB' -f $v}else{'0'}}
# Memory while idle, in use and after closing everything.
$all=@(Import-Csv benchmarks/results/memory.csv)
$cases=[ordered]@{empty='Empty window';one='1 code file';code='10 code files';tabs='100 code files';folder='10,000-file folder';log='64 MiB log';utf16='120 MiB UTF-16';large='256 MiB file'}
$data=foreach($c in $cases.Keys){
 $d=[ordered]@{Case=$c;Name=$cases[$c]}
 foreach($f in 'Idle','Use','Closed'){$d["Swift$f"]=Get-Median $c SwiftPad "${f}MiB";$d["Npp$f"]=Get-Median $c 'Notepad++' "${f}MiB"
  # Windows Notepad opens one file per window and has no folder view.
  $d["Pad$f"]=if($all|Where-Object{$_.Case -eq $c -and $_.App -eq 'Notepad'}){Get-Median $c Notepad "${f}MiB"}}
 [pscustomobject]$d
}
function Format-Memory($m){if($null -eq $m){'—'}elseif($m -ge 100){'{0:n0} MiB' -f $m}else{'{0:n1} MiB' -f $m}}
function Get-Table($fields){$data|ForEach-Object{$d=$_;'| '+((@($d.Name)+($fields|ForEach-Object{Format-Memory $d.$_})) -join ' | ')+' |'}}
$use=@('| In use | SwiftPad | Notepad++ | Windows Notepad |','|---|---:|---:|---:|')+(Get-Table SwiftUse,NppUse,PadUse)
$use+='','| Idle, then after closing | SwiftPad idle | closed | Notepad++ idle | closed | Windows Notepad idle | closed |','|---|---:|---:|---:|---:|---:|---:|'
$use+=Get-Table SwiftIdle,SwiftClosed,NppIdle,NppClosed,PadIdle,PadClosed
$text=[IO.File]::ReadAllText("$PWD/docs/benchmarks.md")
$new=[regex]::Replace($text,'(?s)(<!-- memory -->\n).*?(\n<!-- /memory -->)',{param($m)$m.Groups[1].Value+"`n"+($use -join "`n")+"`n"+$m.Groups[2].Value})
[IO.File]::WriteAllText("$PWD/docs/benchmarks.md",$new)
$r=Get-Rows ('empty','one','code','tabs','folder') SwiftUse NppUse PadUse
Write-Chart 'memory-use' 'Memory in everyday use' 'The most memory used while typing, scrolling, searching and switching tabs. Shorter is better.' $r (Get-Top $r 10) 10 {param($v)Format-Memory $v} {param($v)if($v){'{0:n0} MiB' -f $v}else{'0'}}
$r=Get-Rows ('log','utf16','large') SwiftUse NppUse PadUse
Write-Chart 'memory-big' 'Memory with large files' 'The most memory used while editing, scrolling and searching. Shorter is better.' $r (Get-Top $r 100) 100 {param($v)Format-Memory $v} {param($v)if($v){'{0:n0} MiB' -f $v}else{'0'}}
$table
$use
'Highest while opening:'
$cases.Keys|ForEach-Object{'{0,-10} {1} and {2}' -f $_,(Format-Memory (Get-Median $_ SwiftPad OpenMiB)),(Format-Memory (Get-Median $_ 'Notepad++' OpenMiB))}
'Saving, doubling the text and undoing that, in the log:'
'SaveMiB','DoubleMiB','UndoMiB'|ForEach-Object{'{0,-10} {1} and {2}' -f $_,(Format-Memory (Get-Median log SwiftPad $_)),(Format-Memory (Get-Median log 'Notepad++' $_))}
'Idle processor use in ms per second:'
$all|Group-Object Case,App|ForEach-Object{'{0,-20} {1,6:n2}' -f $_.Name,(Get-Median $_.Group[0].Case $_.Group[0].App IdleCpuMsPerS)}
'One page of a 1 GiB file: '+(Format-Memory (Get-Median paged SwiftPad IdleMiB))
