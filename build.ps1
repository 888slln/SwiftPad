param([switch]$Test)
$ErrorActionPreference="Stop"
Set-Location $PSScriptRoot
$tc="1.98.1-x86_64-pc-windows-gnu"
$env:PATH="$PSScriptRoot\target\w64devkit\bin;$env:PATH"
if(Test-Path target/w64devkit/bin/gcc.exe){
  $sysroot=rustc +$tc --print sysroot
  if($LASTEXITCODE){throw "Missing Rust toolchain $tc"}
  Copy-Item "$sysroot\lib\rustlib\x86_64-pc-windows-gnu\lib\self-contained\libgcc_eh.a" target/w64devkit/lib/
  $toolchain=@("+$tc")
}else{
  # A standard Rust installation with Visual Studio C++ build tools also works.
  $toolchain=@()
}
cargo @toolchain build --release --locked
if($LASTEXITCODE){throw 'Build failed'}
if($Test){
  cargo @toolchain test --locked
  if($LASTEXITCODE){throw 'Unit tests failed'}
}
Copy-Item vendor/*.dll,vendor/License.txt target/release/
[void](New-Item -ItemType Directory -Force dist/SwiftPad)
foreach($file in Get-Item target/release/SwiftPad.exe,vendor/*.dll,vendor/License.txt,README.md){
  $to="dist/SwiftPad/$($file.Name)"
  if((Test-Path $to) -and (Get-FileHash $to).Hash -eq (Get-FileHash $file).Hash){continue}
  try{Copy-Item $file $to}catch [IO.IOException]{
    # An open SwiftPad window keeps running from the moved file.
    [void](New-Item -ItemType Directory -Force target/in-use)
    Move-Item $to "target/in-use/$([DateTime]::Now.Ticks)-$($file.Name)"
    Copy-Item $file $to
  }
}
foreach($file in "redesign.csv","REDESIGN.md","timings.csv","BENCHMARK.md","stress.csv","versions.csv"){if(Test-Path $file){Copy-Item -LiteralPath $file -Destination dist/SwiftPad/}}
Compress-Archive -Path dist/SwiftPad -DestinationPath dist/SwiftPad-x64.zip -Force



