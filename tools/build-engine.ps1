$ErrorActionPreference="Stop"
Set-Location (Split-Path $PSScriptRoot)
$env:PATH="$PWD\target\w64devkit\bin;$env:PATH"
if(!(Test-Path target/sci.zip)){curl.exe -fsSL https://www.scintilla.org/scintilla570.zip -o target/sci.zip}
if((Get-FileHash target/sci.zip).Hash -ne '3C295E5D84694B35E5CB7094B78FAD617FCC0287390935E381EC2B66D09BB32E'){throw 'Scintilla archive hash mismatch'}
& "$env:SystemRoot\System32\tar.exe" -xf target/sci.zip -C target
if($LASTEXITCODE){throw "Archive extraction failed"}
$file='target/scintilla/src/CellBuffer.cxx'
$code=Get-Content $file -Raw
$skip=@"
            // SwiftPad x64: bulk-skip bytes with neither CR nor LF. Leave the
            // last byte and Unicode line-break mode to the upstream logic.
            if (utf8LineEnds != LineEndType::Unicode) {
                while (end-ptr >= 16) {
                    const __m128i v = _mm_loadu_si128(reinterpret_cast<const __m128i *>(ptr));
                    const unsigned breaks = _mm_movemask_epi8(_mm_or_si128(
                        _mm_cmpeq_epi8(v, _mm_set1_epi8(13)),
                        _mm_cmpeq_epi8(v, _mm_set1_epi8(10))));
                    if (breaks) { ptr += __builtin_ctz(breaks); break; }
                    ptr += 16;
                }
                if (ptr == end) break;
            }
"@
$code=$code.Replace('// skip to line end',$skip)
Set-Content $file ("#include <emmintrin.h>" + [Environment]::NewLine + $code) -Encoding utf8
mingw32-make.exe -C target/scintilla/win32 -j4 ../bin/Scintilla.dll *> target/engine.log
if($LASTEXITCODE){Get-Content target/engine.log -Tail 20;throw "Build failed"}
Get-Item target/scintilla/bin/Scintilla.dll

