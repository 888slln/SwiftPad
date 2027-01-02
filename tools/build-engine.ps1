# Builds the editing engine. -Arm64 needs llvm-mingw in target/llvm.
param([switch]$Arm64)
$ErrorActionPreference="Stop"
Set-Location (Split-Path $PSScriptRoot)
$env:PATH="$PWD\target\w64devkit\bin;$PWD\target\llvm\bin;$env:PATH"
$with=@()
if($Arm64){
  if(!(Test-Path target/llvm/bin/aarch64-w64-mingw32-clang++.exe)){throw "Extract llvm-mingw to target/llvm first"}
  $with="CLANG=1","CXX=aarch64-w64-mingw32-clang++","WINDRES=aarch64-w64-mingw32-windres","STRIPOPTION=-s","CXXFLAGS=-ffp-contract=off"
}
if(!(Test-Path target/sci.zip)){curl.exe -fsSL https://www.scintilla.org/scintilla570.zip -o target/sci.zip}
if((Get-FileHash target/sci.zip).Hash -ne '3C295E5D84694B35E5CB7094B78FAD617FCC0287390935E381EC2B66D09BB32E'){throw 'Scintilla archive hash mismatch'}
if(Test-Path target/scintilla){Remove-Item target/scintilla -Recurse -Force}
& "$env:SystemRoot\System32\tar.exe" -xf target/sci.zip -C target
if($LASTEXITCODE){throw "Archive extraction failed"}
# The changes: faster line scanning, and less memory per tab and in large files.
git apply --whitespace=nowarn --directory=target/scintilla tools/engine.patch
if($LASTEXITCODE){throw "The engine patch didn't apply"}
mingw32-make.exe -C target/scintilla/win32 -j4 @with ../bin/Scintilla.dll *> target/engine.log
if($LASTEXITCODE){Get-Content target/engine.log -Tail 20;throw "Build failed"}
Get-Item target/scintilla/bin/Scintilla.dll
if(!$Arm64){return}
# Lexilla is unchanged, but there is no official build of it for Arm.
if(!(Test-Path target/lex.zip)){curl.exe -fsSL https://www.scintilla.org/lexilla560.zip -o target/lex.zip}
if((Get-FileHash target/lex.zip).Hash -ne '141F6B226E537205AE42EBBC847D912884AFF7B6DC3A0B2B63A1225348AC2FB9'){throw 'Lexilla archive hash mismatch'}
if(Test-Path target/lexilla){Remove-Item target/lexilla -Recurse -Force}
& "$env:SystemRoot\System32\tar.exe" -xf target/lex.zip -C target
if($LASTEXITCODE){throw "Archive extraction failed"}
$with=$with -notmatch '^(STRIP|CXXFLAGS)'
mingw32-make.exe -C target/lexilla/src -j8 @with "windir=$env:SystemRoot" "CXXFLAGS=-static -s" ../bin/lexilla.dll *> target/engine.log
if($LASTEXITCODE){Get-Content target/engine.log -Tail 20;throw "Build failed"}
Get-Item target/lexilla/bin/lexilla.dll

