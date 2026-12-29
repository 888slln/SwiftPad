$ErrorActionPreference="Stop"
Set-Location (Split-Path $PSScriptRoot)
$env:PATH="$PWD\target\w64devkit\bin;$env:PATH"
if(!(Test-Path target/sci.zip)){curl.exe -fsSL https://www.scintilla.org/scintilla570.zip -o target/sci.zip}
if((Get-FileHash target/sci.zip).Hash -ne '3C295E5D84694B35E5CB7094B78FAD617FCC0287390935E381EC2B66D09BB32E'){throw 'Scintilla archive hash mismatch'}
if(Test-Path target/scintilla){Remove-Item target/scintilla -Recurse -Force}
& "$env:SystemRoot\System32\tar.exe" -xf target/sci.zip -C target
if($LASTEXITCODE){throw "Archive extraction failed"}
# The changes: faster line scanning, and less memory per tab and in large files.
git apply --whitespace=nowarn --directory=target/scintilla tools/engine.patch
if($LASTEXITCODE){throw "The engine patch didn't apply"}
mingw32-make.exe -C target/scintilla/win32 -j4 ../bin/Scintilla.dll *> target/engine.log
if($LASTEXITCODE){Get-Content target/engine.log -Tail 20;throw "Build failed"}
Get-Item target/scintilla/bin/Scintilla.dll

