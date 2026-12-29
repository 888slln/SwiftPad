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
Copy-Item vendor/*.dll target/release/
[void](New-Item -ItemType Directory -Force dist/SwiftPad)
$files=@(Get-Item target/release/SwiftPad.exe,vendor/*.dll,vendor/Scintilla-License.txt)
foreach($f in 'LICENSE','docs/guide.md'){if(Test-Path $f){$files+=Get-Item $f}}
foreach($file in $files){
  $to="dist/SwiftPad/$($file.Name)"
  if((Test-Path $to) -and (Get-FileHash $to).Hash -eq (Get-FileHash $file).Hash){continue}
  try{Copy-Item $file $to}catch [IO.IOException]{
    # An open SwiftPad window keeps running from the moved file.
    [void](New-Item -ItemType Directory -Force target/in-use)
    Move-Item $to "target/in-use/$([DateTime]::Now.Ticks)-$($file.Name)"
    Copy-Item $file $to
  }
}
# Zip exactly these files, whatever else is in the folder.
$stage='target/package/SwiftPad'
[void](New-Item -ItemType Directory -Force $stage)
Get-ChildItem $stage -File|Remove-Item
$files|Copy-Item -Destination $stage
Compress-Archive -Path $stage -DestinationPath dist/SwiftPad-x64.zip -Force
# The setup program carries the same files.
Remove-Item target/setup/files.bin -ErrorAction SilentlyContinue
& tools/pack.ps1 -Files $files -Out "$PSScriptRoot\target\setup\files.bin"
cargo @toolchain build --release --locked --features setup --target-dir target/setup
if($LASTEXITCODE){throw 'Building the setup program failed'}
Copy-Item target/setup/release/SwiftPad.exe dist/SwiftPad-Setup-x64.exe
